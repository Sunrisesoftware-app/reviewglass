//! Glass window (rg.glass-window), Rust side: the commands the magnifier frontend
//! calls, the global hotkeys, self-exclusion from capture, and persistence of
//! geometry, zoom and freeze state through the config store.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::menu::{CheckMenuItem, ContextMenu, Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE};

use crate::capture::{cursor_pos, Engine, Mode};
use crate::config::{LoadOutcome, Store};

pub const GLASS_LABEL: &str = "glass";
pub const HALO_LABEL: &str = "halo";
pub const FINDER_LABEL: &str = "finder";
/// The bar sizes offered.
const UI_SCALES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
/// Event sent to the glass when freeze/zoom changes from outside the webview.
pub const STATE_EVENT: &str = "glass:state";
/// Event asking the glass to step its zoom (the webview owns the zoom value, since it
/// is tied to the canvas size it reports).
pub const ZOOM_EVENT: &str = "glass:zoom";
/// Event to the glass: centre on the screen now (the menu's "Centre on the screen").
pub const CENTRE_EVENT: &str = "glass:centre";
/// Event sent to the glass when the pane under the cursor changed (adr.rg.017).
pub const PANE_EVENT: &str = "glass:pane";
/// The last pane sequence the glass was told about; see `glass_frame`.
static PANE_TOLD: AtomicU64 = AtomicU64::new(0);
/// The last view the measurement log recorded (size, zoom bits, derived).
static VIEW_LOGGED: parking_lot::Mutex<Option<(u32, u32, u32, bool)>> =
    parking_lot::Mutex::new(None);

#[derive(Clone, Serialize)]
pub struct GlassState {
    /// Shown on screen. Since adr.rg.018 this is the dock's state, not a setting: the
    /// glass starts hidden at every start.
    pub visible: bool,
    pub zoom: f32,
    pub frozen: bool,
    pub lens: bool,
    pub halo: bool,
    pub ui_scale: f32,
    pub pane_lock: bool,
    pub pane_fit: bool,
    /// Locked here (adr.rg.030): the glass keeps its place and size.
    pub pinned: bool,
    /// See-through under the pointer (adr.rg.035), and how much, in percent.
    pub see_through: bool,
    pub see_through_pct: u8,
    /// The widest glass Fit makes, percent of the screen width (adr.rg.036).
    pub fit_max_pct: u8,
    /// Width of the pane under the cursor in source pixels; absent when none is found
    /// or the lock is off.
    pub pane_width: Option<u32>,
    /// "0.1.0 c4c4521", with a "+" after the hash when the tree had uncommitted
    /// changes: which build is being looked at, so a test never assumes the wrong one.
    pub build: String,
    /// The global shortcut that switches the glass on and off, as configured — so the
    /// dock can say it. A shortcut nobody was told about is not a feature.
    pub hotkey_toggle: String,
    /// The Follow measurement recorder (temporary tooling, session 3): recording now,
    /// the file being written or the last one, when it started (unix seconds) and
    /// how many lines it has.
    pub follow_log: bool,
    pub follow_log_path: Option<String>,
    pub follow_log_since: Option<u64>,
    pub follow_log_lines: u64,
    pub config: LoadOutcome,
}

/// The version and the commit the binary was built from (see build.rs).
pub fn build_stamp() -> String {
    format!("{} {}", env!("CARGO_PKG_VERSION"), env!("RG_BUILD_COMMIT"))
}

/// Payload of `PANE_EVENT`.
#[derive(Clone, Serialize)]
pub struct PaneState {
    pub width: Option<u32>,
}

fn state_of(engine: &Engine, store: &Store) -> GlassState {
    let mode = engine.mode();
    let g = store.get().glass;
    GlassState {
        visible: g.visible,
        zoom: engine.zoom(),
        frozen: mode == Mode::Frozen,
        lens: mode == Mode::Lens,
        halo: g.halo,
        ui_scale: g.ui_scale,
        pane_lock: g.pane_lock,
        pane_fit: g.pane_fit,
        pinned: g.pinned,
        see_through: g.see_through,
        see_through_pct: g.see_through_pct,
        fit_max_pct: g.fit_max_pct,
        pane_width: engine.pane().map(|p| p.width()),
        build: build_stamp(),
        hotkey_toggle: store.get().hotkeys.toggle_glass.clone(),
        follow_log: crate::measure::is_on(),
        follow_log_path: crate::measure::path().map(|p| p.display().to_string()),
        follow_log_since: crate::measure::since(),
        follow_log_lines: crate::measure::lines(),
        config: store.outcome(),
    }
}

/// The header line of the measurement log: the build and the settings that shape Fit.
fn log_header(cfg: &crate::config::GlassConfig) -> String {
    format!(
        "build {}; zoom={} pane_lock={} pane_fit={} glass={}x{} lens={}x{}",
        build_stamp(),
        cfg.zoom,
        cfg.pane_lock as u8,
        cfg.pane_fit as u8,
        cfg.width,
        cfg.height,
        cfg.lens_width,
        cfg.lens_height
    )
}

/// Exclude the glass from every screen-capture path so it never captures itself.
/// Without this the magnifier shows itself inside itself, recursively.
pub fn exclude_from_capture(window: &WebviewWindow) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    // SAFETY: hwnd is a live window handle owned by this process.
    unsafe {
        SetWindowDisplayAffinity(HWND(hwnd.0), WDA_EXCLUDEFROMCAPTURE)
            .map_err(|e| format!("SetWindowDisplayAffinity failed: {e}"))
    }
}

/// Cut the glass's window to the glass and the tab below its bottom-right corner, so
/// the strip beside the tab takes no click and shows nothing: the tab is outside the
/// glass, the rest of the strip is not there. No tab (the lens): the whole window.
#[cfg(windows)]
fn shape(window: &WebviewWindow, tab_w: u32, tab_h: u32) -> Result<(), String> {
    use windows::Win32::Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR,
    };
    let hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let (w, h) = (size.width as i32, size.height as i32);
    let (tw, th) = (tab_w as i32, tab_h as i32);
    // SAFETY: GDI regions created here; the combined one is handed to the system by
    // SetWindowRgn (which owns it afterwards), the tab's own is deleted.
    unsafe {
        if th <= 0 || tw <= 0 || th >= h {
            SetWindowRgn(HWND(hwnd.0), None, true);
            return Ok(());
        }
        let body = CreateRectRgn(0, 0, w, h - th);
        let tab = CreateRectRgn((w - tw).max(0), h - th, w, h);
        CombineRgn(Some(body), Some(body), Some(tab), RGN_OR);
        let _ = DeleteObject(tab.into());
        SetWindowRgn(HWND(hwnd.0), Some(body), true);
    }
    Ok(())
}

/// The height of the strip the tab hangs in below the glass, physical px (0: no tab):
/// an attached diff window (adr.rg.034) shares the glass's body, not the strip.
static TAB_H: AtomicU32 = AtomicU32::new(0);

pub fn tab_height() -> u32 {
    TAB_H.load(Ordering::Relaxed)
}

/// The glass page's tab (adr.rg.027), in physical pixels, after every layout: cut into
/// the window's shape.
#[tauri::command]
pub fn glass_set_shape(app: AppHandle, tab_w: u32, tab_h: u32) {
    TAB_H.store(if tab_w > 0 { tab_h } else { 0 }, Ordering::Relaxed);
    #[cfg(windows)]
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        if let Err(e) = shape(&w, tab_w, tab_h) {
            eprintln!("reviewglass: glass shape: {e}");
        }
    }
    crate::diffwin::follow_glass(&app);
}

/// The engine as every start has it, before any window exists: off, in the saved mode.
/// Tauri's pages can ask for the state before `setup` runs; a page that was told "shown",
/// left in the file by the run before, polled for frames at the full rate behind a hidden
/// window until the glass was next switched on (stall.log 23.11.2026, 17:03-17:12: 1370
/// polls a minute, no frame). The config opens with the glass hidden (`Store::open`).
pub fn prime(engine: &Engine, store: &Store) {
    let cfg = store.get().glass;
    engine.set_view(cfg.width, cfg.height, cfg.zoom);
    engine.set_pane_lock(cfg.pane_lock);
    if cfg.lens {
        engine.set_mode(Mode::Lens);
    } else if cfg.frozen {
        // A restored still has no pixels in hand until one frame arrives; the engine
        // lets exactly one through and then holds (see Engine::freeze_at).
        engine.freeze_at(cfg.frozen_x, cfg.frozen_y);
    }
}

/// Restore the glass's geometry from the config store at startup; the mode is in place
/// already (`prime`). The glass itself starts hidden: the dock is what shows it
/// (adr.rg.018).
pub fn restore(app: &AppHandle) {
    let store = app.state::<Store>();
    let engine = app.state::<Engine>();
    let cfg = store.get().glass;
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        let _ = w.set_size(PhysicalSize::new(cfg.width, cfg.height));
        if let (Some(x), Some(y)) = (cfg.x, cfg.y) {
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        let _ = w.hide();
        // The monitor it was on may be gone since.
        screens_changed(app, &crate::display::screens(app));
    }
    if cfg.lens {
        set_lens_inner(app, &engine, true);
    }
}

/// Where the glass was put because the user's own place could not be reached. The page
/// reports that move like any other; it is not stored over theirs.
static PUT: parking_lot::Mutex<Option<(i32, i32)>> = parking_lot::Mutex::new(None);
/// The page reported a move while the screens were changing.
static HELD_BACK: AtomicBool = AtomicBool::new(false);

/// The screens changed (`display`): the glass where the user left it if that can be
/// reached, else brought to the nearest place that can, at the size it has. Whether it
/// moved. The Lens rides the cursor and is wherever that is.
pub fn screens_changed(app: &AppHandle, screens: &[crate::display::Screen]) -> bool {
    HELD_BACK.store(false, Ordering::Relaxed);
    if app.state::<Engine>().mode() == Mode::Lens {
        return false;
    }
    let Some(w) = app.get_webview_window(GLASS_LABEL) else {
        return false;
    };
    let (Ok(at), Ok(size)) = (w.outer_position(), w.outer_size()) else {
        return false;
    };
    let cfg = app.state::<Store>().get().glass;
    let home = cfg.x.zip(cfg.y);
    let now = crate::display::Area::new((at.x, at.y), (size.width, size.height));
    let to = crate::display::place_for(now, home, screens);
    *PUT.lock() = (home != Some(to)).then_some(to);
    let moves = to != (at.x, at.y);
    if moves {
        let _ = w.set_position(PhysicalPosition::new(to.0, to.1));
    }
    moves
}

/// The screens are what they were after all: the report held back was a drag's.
pub fn report_held_back(app: &AppHandle) {
    if !HELD_BACK.swap(false, Ordering::Relaxed) || app.state::<Engine>().mode() == Mode::Lens {
        return;
    }
    let at = app
        .get_webview_window(GLASS_LABEL)
        .and_then(|w| w.outer_position().ok());
    if let Some(p) = at {
        glass_save_position(app.state(), p.x, p.y);
    }
}

/// Change the glass on/off shortcut at runtime: parse it, drop every registered
/// shortcut, register the new set, and only then store it. A combination that cannot
/// be parsed or is taken by another application is reported and nothing changes.
#[tauri::command]
pub fn hotkey_set_toggle(
    app: AppHandle,
    store: State<Store>,
    shortcut: String,
) -> Result<String, String> {
    let wanted = shortcut.trim().to_string();
    let parsed: Shortcut = wanted.parse().map_err(|e| format!("not a shortcut: {e}"))?;
    let previous = store.get().hotkeys.toggle_glass;
    let _ = store.update(|c| c.hotkeys.toggle_glass = wanted.clone());
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if let Err(e) = register_hotkeys(&app) {
        // Back to the previous set, which did register.
        let _ = store.update(|c| c.hotkeys.toggle_glass = previous);
        let _ = gs.unregister_all();
        let _ = register_hotkeys(&app);
        return Err(format!("could not register {}: {e}", parsed.into_string()));
    }
    let engine = app.state::<Engine>();
    broadcast_state(&app, &engine, &store);
    Ok(wanted)
}

pub fn register_hotkeys(app: &AppHandle) -> Result<(), String> {
    let hk = app.state::<Store>().get().hotkeys;
    let toggle_glass: Shortcut = hk.toggle_glass.parse().map_err(|e| format!("{e}"))?;
    let toggle_freeze: Shortcut = hk.toggle_freeze.parse().map_err(|e| format!("{e}"))?;
    let toggle_lens: Shortcut = hk.toggle_lens.parse().map_err(|e| format!("{e}"))?;
    let gs = app.global_shortcut();
    gs.on_shortcut(toggle_glass, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            toggle_visible(app);
        }
    })
    .map_err(|e| e.to_string())?;
    gs.on_shortcut(toggle_freeze, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            let engine = app.state::<Engine>();
            let frozen = engine.mode() != Mode::Frozen;
            set_frozen_inner(app, &engine, frozen);
        }
    })
    .map_err(|e| e.to_string())?;
    // The lens is click-through, so its own controls cannot switch it off: the hotkey
    // (and the tray) are the way out, and the glass says so while it is on.
    gs.on_shortcut(toggle_lens, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            let engine = app.state::<Engine>();
            let lens = engine.mode() != Mode::Lens;
            set_lens_inner(app, &engine, lens);
        }
    })
    .map_err(|e| e.to_string())?;
    // Ctrl+Alt+Left/Right move the lock to the neighbouring pane (adr.rg.027). Taken by
    // another application, they fail alone: the glass's own arrow keys still work.
    for (code, forward) in [(Code::ArrowLeft, false), (Code::ArrowRight, true)] {
        let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
        let registered = gs.on_shortcut(shortcut, move |app, _, ev| {
            if ev.state == ShortcutState::Pressed {
                crate::frame::step(app, forward);
            }
        });
        if let Err(e) = registered {
            eprintln!("reviewglass: Ctrl+Alt+arrow not registered: {e}");
        }
    }
    // Ctrl+Alt+D opens and closes the diff window (adr.rg.028); alone if taken.
    let diff = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyD);
    if let Err(e) = gs.on_shortcut(diff, |app, _, ev| {
        if ev.state == ShortcutState::Pressed {
            crate::diffwin::toggle_later(app);
        }
    }) {
        eprintln!("reviewglass: Ctrl+Alt+D not registered: {e}");
    }
    Ok(())
}

fn toggle_visible(app: &AppHandle) {
    let Some(w) = app.get_webview_window(GLASS_LABEL) else {
        return;
    };
    let visible = w.is_visible().unwrap_or(true);
    let _ = if visible { w.hide() } else { w.show() };
    let engine = app.state::<Engine>();
    engine.set_enabled(!visible);
    let store = app.state::<Store>();
    let _ = store.update(|c| c.glass.visible = !visible);
    broadcast_state(app, &engine, &store);
}

/// Hide the glass and stop its capture. The dock, the hotkey and the tray bring it
/// back.
pub fn hide_glass(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        let _ = w.hide();
    }
    let engine = app.state::<Engine>();
    engine.set_enabled(false);
    let store = app.state::<Store>();
    let _ = store.update(|c| c.glass.visible = false);
    broadcast_state(app, &engine, &store);
}

/// The glass page's process died and the page is about to load again: what only the page
/// knew is put right first. The zoom it starts from must be the user's, not one Fit had
/// lowered (it would be stored as the setting); the pointer may have left while nobody
/// told; and the column is told again, so Fit applies as it did.
pub fn before_reload(app: &AppHandle) {
    let engine = app.state::<Engine>();
    engine.reset_page(app.state::<Store>().get().glass.zoom);
    PANE_TOLD.store(u64::MAX, Ordering::Relaxed);
}

/// Tell every window the glass's state: the glass redraws its bar, the dock lights
/// the right button.
pub fn broadcast_state(app: &AppHandle, engine: &Engine, store: &Store) {
    let _ = app.emit(STATE_EVENT, state_of(engine, store));
}

pub fn set_frozen_inner(app: &AppHandle, engine: &Engine, frozen: bool) {
    // Freezing from the lens keeps the lens's size and position: the still is what the
    // lens was showing, and the user is about to drag it somewhere to keep it.
    let was_lens = engine.mode() == Mode::Lens;
    if was_lens {
        let store = app.state::<Store>();
        let lens_size = (store.get().glass.lens_width, store.get().glass.lens_height);
        let pos = app
            .get_webview_window(GLASS_LABEL)
            .and_then(|w| w.outer_position().ok());
        let _ = store.update(|c| {
            c.glass.width = lens_size.0;
            c.glass.height = lens_size.1;
            if let Some(p) = pos {
                c.glass.x = Some(p.x);
                c.glass.y = Some(p.y);
            }
        });
    }
    engine.set_mode(if frozen { Mode::Frozen } else { Mode::Follow });
    let src = engine.source();
    let store = app.state::<Store>();
    let _ = store.update(|c| {
        c.glass.frozen = frozen;
        c.glass.lens = false;
        c.glass.frozen_x = src.x;
        c.glass.frozen_y = src.y;
    });
    broadcast_state(app, engine, &store);
}

/// Enter or leave lens mode. In the lens the window rides on the cursor at its own,
/// smaller size. It is NOT click-through: the cursor is always over it, so a
/// right-click opens the glass menu and a double-click freezes what is under it —
/// which is the reading-then-parking workflow the lens exists for. Leaving restores the
/// parked size where the lens last was.
pub fn set_lens_inner(app: &AppHandle, engine: &Engine, lens: bool) {
    let store = app.state::<Store>();
    let cfg = store.get().glass;
    let Some(w) = app.get_webview_window(GLASS_LABEL) else {
        return;
    };
    // Mode first, size second: the resize event the glass reports lands in the slot of
    // the mode that is current when it arrives.
    if lens {
        engine.set_mode(Mode::Lens);
        let _ = w.set_size(PhysicalSize::new(cfg.lens_width, cfg.lens_height));
    } else {
        engine.set_mode(Mode::Follow);
        let _ = w.set_size(PhysicalSize::new(cfg.width, cfg.height));
        if let Ok(p) = w.outer_position() {
            let _ = store.update(|c| {
                c.glass.x = Some(p.x);
                c.glass.y = Some(p.y);
            });
        }
    }
    let _ = store.update(|c| {
        c.glass.lens = lens;
        if lens {
            c.glass.frozen = false;
        }
    });
    broadcast_state(app, engine, &store);
}

/// Ride the cursor on a thread of its own, at a rate the webview's frame poll cannot
/// match. Moving a window from the poll made it step at 30 Hz with setTimeout jitter on
/// top; this runs at ~120 Hz and only touches a window when its target changed.
///
/// Two riders share the thread: the lens (the glass itself, in Lens mode) and the halo
/// (the ring around the pointer, in Follow mode). At most one is riding at a time. The
/// finder (adr.rg.017) sits on the engine's source rectangle rather than the cursor,
/// and moves only when that rectangle does. With a pane locked by a click (adr.rg.026)
/// the finder covers the pane instead and draws the frame, with the box inside it
/// (`finder:layout`).
/// The glass's picture in its window, physical px (x, y, w, h), as the page last
/// reported it: the area that lets the mouse through in Follow (adr.rg.033).
static PICTURE: parking_lot::Mutex<Option<(i32, i32, u32, u32)>> = parking_lot::Mutex::new(None);

/// Off the main thread (`async`): it takes a lock a background thread also takes, and a
/// synchronous command waiting on a lock blocks every window's event loop.
#[tauri::command]
pub async fn glass_set_picture(x: i32, y: i32, w: u32, h: u32) {
    *PICTURE.lock() = Some((x, y, w, h));
}

/// Whether the cursor at `(cx, cy)` is over the picture of a glass whose window's inner
/// top-left is `origin`.
fn over_picture((cx, cy): (i32, i32), origin: (i32, i32), pic: (i32, i32, u32, u32)) -> bool {
    let (x, y, w, h) = pic;
    let (l, t) = (origin.0 + x, origin.1 + y);
    cx >= l && cx < l + w as i32 && cy >= t && cy < t + h as i32
}

pub fn spawn_lens_rider(app: AppHandle) {
    thread::Builder::new()
        .name("reviewglass-rider".into())
        .spawn(move || {
            let mut halo_shown = false;
            let mut finder_shown = false;
            let mut finder_rect: Option<crate::capture::SourceRect> = None;
            let mut finder_layout: Option<FinderLayout> = None;
            // The glass's picture lets the mouse through (adr.rg.033), as last set.
            let mut through = false;
            // The pages' events as last repeated for a reloaded page (`revive`).
            let mut resent = 0;
            loop {
                if crate::shutting_down() {
                    return;
                }
                let engine = app.state::<Engine>();
                let mode = engine.mode();
                let enabled = engine.is_enabled();
                let cfg = app.state::<Store>().get().glass;
                let following = enabled && mode == Mode::Follow;
                let resends = crate::revive::resends();
                if resends != resent {
                    resent = resends;
                    finder_layout = None;
                    let _ = app.emit_to(HALO_LABEL, HALO_SHOWN_EVENT, halo_shown);
                    let _ = app.emit_to(GLASS_LABEL, THROUGH_EVENT, through);
                }
                // Reaching for the dock is not reading: while the cursor is over it,
                // Follow holds (see Engine::set_over_dock).
                let over_dock = following
                    && app
                        .get_webview_window(crate::dock::DOCK_LABEL)
                        .and_then(|d| {
                            let p = d.outer_position().ok()?;
                            let s = d.outer_size().ok()?;
                            let (cx, cy) = cursor_pos();
                            Some(
                                cx >= p.x
                                    && cx < p.x + s.width as i32
                                    && cy >= p.y
                                    && cy < p.y + s.height as i32,
                            )
                        })
                        .unwrap_or(false);
                engine.set_over_dock(over_dock);
                let halo_wanted = following && cfg.halo;
                let finder_wanted = following && cfg.pane_lock && engine.pane().is_some();

                let riding = if mode == Mode::Lens && enabled {
                    Some(GLASS_LABEL)
                } else if halo_wanted {
                    Some(HALO_LABEL)
                } else {
                    None
                };

                if let Some(halo) = app.get_webview_window(HALO_LABEL) {
                    if halo_wanted != halo_shown {
                        let _ = if halo_wanted {
                            halo.show()
                        } else {
                            halo.hide()
                        };
                        // The ring breathes only while it is shown: a hidden webview
                        // still ran its animation at the display's rate (measured
                        // 28.9.2026: ~70 ms of CPU a second across the halo's page, the
                        // GPU process and the browser process, with the glass hidden).
                        let _ = app.emit_to(HALO_LABEL, HALO_SHOWN_EVENT, halo_wanted);
                        halo_shown = halo_wanted;
                    }
                }

                if let Some(finder) = app.get_webview_window(FINDER_LABEL) {
                    if finder_wanted {
                        let src = engine.source();
                        let (rect, layout) = finder_placement(
                            if following { engine.frame() } else { None },
                            src,
                            engine.is_covered(),
                        );
                        if finder_rect != Some(rect) {
                            let _ = finder.set_position(PhysicalPosition::new(rect.x, rect.y));
                            let _ = finder.set_size(PhysicalSize::new(rect.w, rect.h));
                            finder_rect = Some(rect);
                        }
                        if finder_layout != Some(layout) {
                            let _ = app.emit_to(FINDER_LABEL, FINDER_LAYOUT_EVENT, layout);
                            finder_layout = Some(layout);
                        }
                    }
                    if finder_wanted != finder_shown {
                        let _ = if finder_wanted {
                            finder.show()
                        } else {
                            finder.hide()
                        };
                        finder_shown = finder_wanted;
                    }
                }

                // In Follow the picture lets the mouse through, so the window behind it can
                // be clicked, scrolled and dragged from; the bar and the tab still take
                // the pointer, and that is where the source holds (adr.rg.033). Still keeps a
                // picture that is grabbed, and Lens rides the cursor as before.
                //
                // The rectangle is copied out before the window is asked for its place:
                // a window's getters wait for the main thread, and the main thread sets
                // the rectangle through `glass_set_picture`. Holding the lock across the
                // call deadlocked the two - the app hung on the owner's first afternoon
                // with it (stall.log 8.10.2026 16:05: "main ms=>10000" on every probe).
                let pic = *PICTURE.lock();
                let want_through = following
                    && !engine.is_held()
                    && match (pic, app.get_webview_window(GLASS_LABEL)) {
                        (Some(pic), Some(g)) => g
                            .inner_position()
                            .map(|p| over_picture(cursor_pos(), (p.x, p.y), pic))
                            .unwrap_or(false),
                        _ => false,
                    };
                if want_through != through {
                    if let Some(g) = app.get_webview_window(GLASS_LABEL) {
                        if g.set_ignore_cursor_events(want_through).is_ok() {
                            through = want_through;
                            // The page shows the screen through the picture while the
                            // pointer is over it (adr.rg.035).
                            let _ = app.emit_to(GLASS_LABEL, THROUGH_EVENT, through);
                        }
                    }
                }

                // A menu open over the glass holds the rider too: the menu pops at the
                // cursor and a lens that kept riding would carry the picture out from
                // under it while the user reaches for an item.
                let paused = riding == Some(GLASS_LABEL) && engine.is_held();
                if let Some(label) = riding.filter(|_| !paused) {
                    if let Some(w) = app.get_webview_window(label) {
                        let (cx, cy) = cursor_pos();
                        if let Ok(size) = w.outer_size() {
                            let target = PhysicalPosition::new(
                                cx - (size.width / 2) as i32,
                                cy - (size.height / 2) as i32,
                            );
                            if w.outer_position().ok() != Some(target) {
                                let _ = w.set_position(target);
                            }
                        }
                    }
                    thread::sleep(Duration::from_millis(8));
                } else if paused {
                    // Riding again the moment the menu closes.
                    thread::sleep(Duration::from_millis(8));
                } else if finder_wanted || following {
                    // The source rectangle changes at the frame poll's rate at most, and
                    // the picture's click-through follows the pointer as quickly.
                    thread::sleep(Duration::from_millis(33));
                } else {
                    thread::sleep(Duration::from_millis(100));
                }
            }
        })
        .expect("rider thread");
}

/// Event to the glass page: the pointer is over the picture, which lets the mouse
/// through (adr.rg.033) and lets the screen show through (adr.rg.035).
pub const THROUGH_EVENT: &str = "glass:through";

/// Event to the halo page: whether it is shown (it animates only then).
pub const HALO_SHOWN_EVENT: &str = "halo:shown";

/// Event to the finder page: what to draw in its window.
pub const FINDER_LAYOUT_EVENT: &str = "finder:layout";

/// What the finder draws: the box (the glass's source rectangle) at an offset inside
/// the finder's window, and whether the window is a locked frame around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct FinderLayout {
    /// The window is a pane locked by a click (adr.rg.026), drawn as the frame.
    pub framed: bool,
    /// A window of another application covers the box: the glass is holding.
    pub covered: bool,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Where the finder goes and what it draws. Without a frame the window is the box, as
/// adr.rg.017 had it; with one the window is the pane and the box sits inside it.
fn finder_placement(
    frame: Option<crate::capture::PaneFrame>,
    src: crate::capture::SourceRect,
    covered: bool,
) -> (crate::capture::SourceRect, FinderLayout) {
    match frame {
        Some(f) => (
            crate::capture::SourceRect {
                x: f.left,
                y: f.top,
                w: f.width().max(1) as u32,
                h: f.height().max(1) as u32,
            },
            FinderLayout {
                framed: true,
                covered,
                x: src.x - f.left,
                y: src.y - f.top,
                w: src.w,
                h: src.h,
            },
        ),
        None => (
            src,
            FinderLayout {
                framed: false,
                covered: false,
                x: 0,
                y: 0,
                w: src.w,
                h: src.h,
            },
        ),
    }
}

/// The halo and the finder must never land in the picture, and must never take a
/// click.
pub fn prepare_overlays(app: &AppHandle) {
    for label in [HALO_LABEL, FINDER_LABEL] {
        if let Some(w) = app.get_webview_window(label) {
            if let Err(e) = exclude_from_capture(&w) {
                eprintln!("reviewglass: {label} {e}");
            }
            let _ = w.set_ignore_cursor_events(true);
        }
    }
}

// ---- context menu ---------------------------------------------------------

const M_FREEZE: &str = "glass-freeze";
const M_LENS: &str = "glass-lens";
const M_ZOOM_IN: &str = "glass-zoom-in";
const M_ZOOM_OUT: &str = "glass-zoom-out";
const M_HIDE: &str = "glass-hide";
const M_CENTRE: &str = "glass-centre";
pub const M_PANEL: &str = "glass-panel";
pub const M_QUIT: &str = "glass-quit";
/// Bar-size menu items carry their scale after this prefix ("glass-ui-1.25").
const M_UI_PREFIX: &str = "glass-ui-";

/// Pop a menu over the glass and hold the engine while it is open: the picture and
/// the source rectangle stay as they were at the right-click, the lens does not ride
/// (see `Engine::hold`). `popup` blocks until the menu closes on Windows — a pick or a
/// dismissal alike — and a pick is delivered to `on_menu` through the event loop
/// afterwards, inside the grace the release grants.
pub fn popup_held(
    engine: &Engine,
    menu: &Menu<tauri::Wry>,
    window: &WebviewWindow,
) -> tauri::Result<()> {
    engine.hold();
    let shown = menu.popup(window.as_ref().window());
    engine.release();
    shown
}

/// Build and pop the glass's right-click menu at the cursor. Every entry mirrors a
/// control on the bar or a hotkey; the menu exists so the same actions are one click
/// away when the bar is dim, the lens is riding, or the user simply reaches for the
/// right button first. While it is open the picture holds, so "Freeze this picture"
/// keeps the picture that was right-clicked on — never the menu itself.
pub fn popup_menu(app: &AppHandle, engine: &Engine) -> tauri::Result<()> {
    let mode = engine.mode();
    let freeze_label = if mode == Mode::Frozen {
        "Resume live view\tF"
    } else {
        "Freeze this picture\tF"
    };
    let lens_label = if mode == Mode::Lens {
        "Leave lens\tL"
    } else {
        "Lens: ride on the cursor\tL"
    };
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, M_FREEZE, freeze_label, true, None::<&str>)?,
            &MenuItem::with_id(app, M_LENS, lens_label, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(
                app,
                M_ZOOM_IN,
                "Zoom in\t+",
                mode != Mode::Frozen,
                None::<&str>,
            )?,
            &MenuItem::with_id(
                app,
                M_ZOOM_OUT,
                "Zoom out\t−",
                mode != Mode::Frozen,
                None::<&str>,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(
                app,
                M_CENTRE,
                if app.state::<Store>().get().glass.pinned {
                    "Centre on the screen (unlock first)"
                } else {
                    "Centre on the screen"
                },
                mode != Mode::Lens && !app.state::<Store>().get().glass.pinned,
                None::<&str>,
            )?,
            &MenuItem::with_id(
                app,
                M_PANEL,
                "Sessions, diff and settings",
                true,
                None::<&str>,
            )?,
            &MenuItem::with_id(app, M_HIDE, "Hide glass\tEsc", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, M_QUIT, "Quit ReviewGlass", true, None::<&str>)?,
        ],
    )?;
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        popup_held(engine, &menu, &w)?;
    }
    Ok(())
}

/// Pop a menu of bar sizes at the cursor, the current one checked. A blind cycle
/// through five steps meant four more clicks to come back from the largest; a menu
/// shows every size at once and takes one.
pub fn popup_ui_scale_menu(app: &AppHandle) -> tauri::Result<()> {
    let current = app.state::<Store>().get().glass.ui_scale;
    let mut items: Vec<CheckMenuItem<tauri::Wry>> = Vec::new();
    for s in UI_SCALES {
        items.push(CheckMenuItem::with_id(
            app,
            format!("{M_UI_PREFIX}{s}"),
            format!("Bar size {} %", (s * 100.0).round()),
            true,
            (s - current).abs() < 0.01,
            None::<&str>,
        )?);
    }
    let refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> =
        items.iter().map(|i| i as _).collect();
    let menu = Menu::with_items(app, &refs)?;
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        popup_held(&app.state::<Engine>(), &menu, &w)?;
    }
    Ok(())
}

/// Handle a pick from the glass menu. Wired in lib.rs; ids that are not ours fall
/// through untouched so the tray's own handler still sees its events.
pub fn on_menu(app: &AppHandle, id: &str) {
    let engine = app.state::<Engine>();
    if let Some(scale) = id.strip_prefix(M_UI_PREFIX) {
        if let Ok(s) = scale.parse::<f32>() {
            let store = app.state::<Store>();
            let _ = store.update(|c| c.glass.ui_scale = s);
            broadcast_state(app, &engine, &store);
        }
        return;
    }
    match id {
        crate::dock::M_TOGGLE => toggle_visible(app),
        M_FREEZE => {
            let frozen = engine.mode() != Mode::Frozen;
            set_frozen_inner(app, &engine, frozen);
        }
        M_LENS => {
            let lens = engine.mode() != Mode::Lens;
            set_lens_inner(app, &engine, lens);
        }
        M_ZOOM_IN | M_ZOOM_OUT => {
            let step = if id == M_ZOOM_IN { 0.25 } else { -0.25 };
            let _ = app.emit_to(GLASS_LABEL, ZOOM_EVENT, step);
        }
        M_HIDE => glass_hide(app.clone()),
        M_CENTRE => {
            let _ = app.emit_to(GLASS_LABEL, CENTRE_EVENT, ());
        }
        M_PANEL => crate::dock::open_drawer(app),
        M_QUIT => crate::tray::quit_app(app),
        _ => {}
    }
}

// ---- commands -------------------------------------------------------------

#[tauri::command]
pub fn glass_state(engine: State<Engine>, store: State<Store>) -> GlassState {
    state_of(&engine, &store)
}

/// The glass reports its inner size (physical px) and wanted zoom; the clamped zoom
/// comes back and is persisted — unless it is `derived`, a zoom the fit lowered so a
/// wide column fits the screen. The user's own zoom stays the setting; the derived one
/// is in effect only while that column is.
#[tauri::command]
pub fn glass_set_view(
    engine: State<Engine>,
    store: State<Store>,
    width_px: u32,
    height_px: u32,
    zoom: f32,
    derived: bool,
) -> f32 {
    let zoom = engine.set_view(width_px, height_px, zoom);
    if crate::measure::is_on() {
        // Reported on every relayout; only a change is worth a line.
        let now = (width_px, height_px, zoom.to_bits(), derived);
        if VIEW_LOGGED.lock().replace(now) != Some(now) {
            crate::measure::log(|| {
                format!(
                    "view {width_px}x{height_px} zoom={zoom} derived={}",
                    derived as u8
                )
            });
        }
    }
    if !derived {
        let _ = store.update(|c| c.glass.zoom = zoom);
    }
    zoom
}

/// The window's inner size, reported by the glass when it changes. Stored under the
/// current mode's slot: the parked glass and the lens keep separate sizes. While Fit
/// is on in Follow, the width is the pane's choice, not the user's, and is not stored
/// (a derived value must never be written back as the setting it came from).
#[tauri::command]
pub fn glass_save_size(engine: State<Engine>, store: State<Store>, width: u32, height: u32) {
    let mode = engine.mode();
    let _ = store.update(|c| {
        if mode == Mode::Lens {
            c.glass.lens_width = width;
            c.glass.lens_height = height;
        } else {
            if !(mode == Mode::Follow && c.glass.pane_fit && c.glass.pane_lock) {
                c.glass.width = width;
            }
            c.glass.height = height;
        }
    });
}

/// Pane lock on or off (adr.rg.017). Off forgets the pane at once, so the picture
/// returns to following the cursor in both axes on the next tick.
#[tauri::command]
pub fn glass_set_pane_lock(app: AppHandle, engine: State<Engine>, store: State<Store>, lock: bool) {
    engine.set_pane_lock(lock);
    let _ = store.update(|c| c.glass.pane_lock = lock);
    if !lock {
        restore_own_width(&app, &store);
    }
    broadcast_state(&app, &engine, &store);
}

/// Fit on or off. Off restores the user's own width; on lets the glass react to the
/// next pane event.
#[tauri::command]
pub fn glass_set_pane_fit(app: AppHandle, engine: State<Engine>, store: State<Store>, fit: bool) {
    crate::measure::log(|| format!("fit-toggle {}", fit as u8));
    let _ = store.update(|c| c.glass.pane_fit = fit);
    if !fit {
        restore_own_width(&app, &store);
    }
    broadcast_state(&app, &engine, &store);
}

/// Put the parked glass back at its remembered width, keeping the current height.
fn restore_own_width(app: &AppHandle, store: &Store) {
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        if let Ok(size) = w.inner_size() {
            let own = store.get().glass.width;
            if size.width != own {
                let _ = w.set_size(PhysicalSize::new(own, size.height));
            }
        }
    }
}

/// Record or stop the Follow measurement log (Settings tab). Recording starts a new
/// file named by the local time; the answer is the state, with the file's path.
#[tauri::command]
pub fn follow_log_set(
    app: AppHandle,
    engine: State<Engine>,
    store: State<Store>,
    on: bool,
) -> Result<GlassState, String> {
    if on {
        let cfg = store.get().glass;
        crate::measure::start(&log_header(&cfg))?;
    } else {
        crate::measure::stop();
    }
    broadcast_state(&app, &engine, &store);
    Ok(state_of(&engine, &store))
}

/// A line from the glass page for the measurement log: Fit's decisions and resizes,
/// stamped with the same clock as the engine's lines.
#[tauri::command]
pub fn glass_log(line: String) {
    crate::measure::log(|| line);
}

#[tauri::command]
pub fn glass_set_frozen(app: AppHandle, engine: State<Engine>, frozen: bool) {
    set_frozen_inner(&app, &engine, frozen);
}

#[tauri::command]
pub fn glass_set_lens(app: AppHandle, engine: State<Engine>, lens: bool) {
    set_lens_inner(&app, &engine, lens);
}

#[tauri::command]
pub fn glass_set_halo(store: State<Store>, halo: bool) {
    let _ = store.update(|c| c.glass.halo = halo);
}

/// The widest glass Fit makes, in percent of the screen width (adr.rg.036), held to
/// its bounds. Every window hears it: the glass fits again, Settings shows it.
#[tauri::command]
pub fn glass_set_fit_max(app: AppHandle, engine: State<Engine>, store: State<Store>, pct: u8) {
    let _ = store.update(|c| {
        c.glass.fit_max_pct = pct.clamp(crate::config::FIT_MAX_MIN, crate::config::FIT_MAX_MAX)
    });
    broadcast_state(&app, &engine, &store);
}

/// See-through under the pointer (adr.rg.035): on or off, and how much (percent,
/// held to its bounds). Every window hears the new state: the bar's button and the
/// Settings tab.
#[tauri::command]
pub fn glass_set_see_through(
    app: AppHandle,
    engine: State<Engine>,
    store: State<Store>,
    on: Option<bool>,
    pct: Option<u8>,
) {
    let _ = store.update(|c| {
        if let Some(on) = on {
            c.glass.see_through = on;
        }
        if let Some(p) = pct {
            c.glass.see_through_pct = p.clamp(
                crate::config::SEE_THROUGH_MIN,
                crate::config::SEE_THROUGH_MAX,
            );
        }
    });
    broadcast_state(&app, &engine, &store);
}

/// Open the bar-size menu (the Aa button).
#[tauri::command]
pub fn glass_ui_scale_menu(app: AppHandle) -> Result<(), String> {
    popup_ui_scale_menu(&app).map_err(|e| e.to_string())
}

/// The pointer entered or left the glass. While following, the source holds still so
/// reaching for a control does not swap the picture for "what is under the glass".
#[tauri::command]
pub fn glass_set_hovered(engine: State<Engine>, hovered: bool) {
    engine.set_hovered(hovered);
}

#[tauri::command]
pub fn glass_scroll(engine: State<Engine>, store: State<Store>, dx: i32, dy: i32) {
    engine.scroll(dx, dy);
    let src = engine.source();
    let _ = store.update(|c| {
        c.glass.frozen_x = src.x;
        c.glass.frozen_y = src.y;
    });
}

/// Hide the glass. The dock, the hotkey and the tray bring it back; the capture stops
/// meanwhile.
#[tauri::command]
pub fn glass_hide(app: AppHandle) {
    hide_glass(&app);
}

/// Quit ReviewGlass entirely. Distinct from hiding: the hotkey does not bring it back.
#[tauri::command]
pub fn app_quit(app: AppHandle) {
    crate::tray::quit_app(&app);
}

/// "Lock here" and its unlock (adr.rg.030). Locking stores the place and the size the
/// glass has at that moment as the user's own, Fit's width included: locking is the
/// user adopting it, so a restart opens the glass exactly as it was locked.
#[tauri::command]
pub fn glass_set_pinned(
    store: State<Store>,
    pinned: bool,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    let _ = store.update(|c| {
        c.glass.pinned = pinned;
        if pinned {
            c.glass.x = Some(x);
            c.glass.y = Some(y);
            c.glass.width = width;
            c.glass.height = height;
        }
    });
}

#[tauri::command]
pub fn glass_save_position(store: State<Store>, x: i32, y: i32) {
    if crate::display::changing() {
        HELD_BACK.store(true, Ordering::Relaxed);
        return;
    }
    {
        let mut put = PUT.lock();
        if *put == Some((x, y)) {
            return;
        }
        *put = None;
    }
    let _ = store.update(|c| {
        c.glass.x = Some(x);
        c.glass.y = Some(y);
    });
}

/// Poll for a frame newer than `since`. Response layout, little-endian:
/// `[seq: u64][width: u32][height: u32][rgba bytes]`. When nothing is newer the
/// header carries the current seq with width = height = 0 and no pixels. A capture
/// error is reported as a string so the glass can show its error state.
#[tauri::command]
pub fn glass_menu(app: AppHandle, engine: State<Engine>) -> Result<(), String> {
    popup_menu(&app, &engine).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn glass_frame(app: AppHandle, engine: State<Engine>, since: u64) -> Result<Response, String> {
    crate::stall::command(
        "glass_frame",
        || frame_for(&app, &engine, since),
        |r| match r {
            Ok(b) => format!("bytes={}", b.len()),
            Err(_) => "error".into(),
        },
    )
    .map(Response::new)
}

/// The frame poll's body, on the main thread like every synchronous command: the
/// response bytes as `glass_frame` documents them.
fn frame_for(app: &AppHandle, engine: &Engine, since: u64) -> Result<Vec<u8>, String> {
    engine.tick().map_err(|e| e.to_string())?;
    // The pane is read on the frame poll, which is where the glass already listens;
    // one event per change, not one per frame.
    let pane_seq = engine.pane_seq();
    if PANE_TOLD.swap(pane_seq, Ordering::Relaxed) != pane_seq {
        crate::measure::log(|| {
            let width = engine
                .pane()
                .map(|p| p.width().to_string())
                .unwrap_or_else(|| "none".into());
            format!("pane-event width={width}")
        });
        let _ = app.emit_to(
            GLASS_LABEL,
            PANE_EVENT,
            PaneState {
                width: engine.pane().map(|p| p.width()),
            },
        );
    }
    if !engine.is_enabled() {
        let mut idle = Vec::with_capacity(16);
        idle.extend_from_slice(&since.to_le_bytes());
        idle.extend_from_slice(&0u32.to_le_bytes());
        idle.extend_from_slice(&0u32.to_le_bytes());
        return Ok(idle);
    }
    let mut out = Vec::with_capacity(16);
    match engine.frame_since(since) {
        Some((seq, w, h, rgba)) => {
            out.reserve(rgba.len());
            out.extend_from_slice(&seq.to_le_bytes());
            out.extend_from_slice(&w.to_le_bytes());
            out.extend_from_slice(&h.to_le_bytes());
            out.extend_from_slice(&rgba);
            engine.recycle(rgba);
        }
        None => {
            out.extend_from_slice(&since.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_lets_the_mouse_through_only_inside_it() {
        // A glass at (100, 50) whose picture starts 40 px down, 600 by 300.
        let pic = (0, 40, 600, 300);
        assert!(over_picture((100, 90), (100, 50), pic));
        assert!(over_picture((699, 389), (100, 50), pic));
        // The bar above the picture takes the pointer.
        assert!(!over_picture((300, 70), (100, 50), pic));
        // Outside the glass.
        assert!(!over_picture((700, 200), (100, 50), pic));
        assert!(!over_picture((300, 390), (100, 50), pic));
    }
    use crate::capture::{PaneFrame, SourceRect};

    #[test]
    fn before_any_window_the_glass_is_hidden_and_in_its_saved_mode() {
        let d = std::env::temp_dir().join(format!("reviewglass-prime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        // The run before ended with a still on screen.
        Store::open(&d)
            .update(|c| {
                c.glass.visible = true;
                c.glass.frozen = true;
                c.glass.zoom = 3.0;
            })
            .unwrap();
        let (engine, store) = (Engine::new(), Store::open(&d));
        prime(&engine, &store);
        let s = state_of(&engine, &store);
        assert!(!s.visible && !engine.is_enabled());
        assert!(s.frozen);
        assert_eq!(s.zoom, 3.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_finder_is_the_box_alone_or_the_frame_with_the_box_inside() {
        let src = SourceRect {
            x: 1068,
            y: 540,
            w: 264,
            h: 120,
        };
        let (rect, layout) = finder_placement(None, src, false);
        assert_eq!(rect, src);
        assert!(!layout.framed);
        assert_eq!((layout.x, layout.y), (0, 0));

        let f = PaneFrame {
            left: 936,
            top: 175,
            right: 1465,
            bottom: 1305,
        };
        let (rect, layout) = finder_placement(Some(f), src, true);
        assert_eq!(
            rect,
            SourceRect {
                x: 936,
                y: 175,
                w: 529,
                h: 1130
            }
        );
        assert!(layout.framed && layout.covered);
        assert_eq!(
            (layout.x, layout.y, layout.w, layout.h),
            (132, 365, 264, 120)
        );
    }
}
