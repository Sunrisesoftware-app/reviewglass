//! The dock (rg.dock-window, adr.rg.018): the control panel and the fixed point. A
//! strip snapped to a screen corner, present at every start while the glass starts
//! hidden, from which the glass is switched on in a mode and off again. The Rust side
//! owns the corner, the snapping and the activation; the strip itself is the page.
//!
//! The panel is the dock's drawer, in this same window (adr.rg.020): closed, the
//! window is the strip; open, it grows to the drawer's remembered size, below the
//! strip in a top corner and above it in a bottom one, snapped to the same corner.
//! One window that grows, so nothing has to follow anything. The size is the owner's
//! to set, by dragging the drawer's free corner (adr.rg.021).
//!
//! Every size here is in logical pixels, the remembered drawer's too, and becomes
//! physical by the scaling of the screen the dock is on (`Ground`): the strip and its
//! buttons are as large to the eye at 200 % as at 100 %, and a drawer keeps its size to
//! the eye when the scaling changes. A config from before held physical pixels: the same
//! number at 100 %, a larger drawer than it was elsewhere, no larger than fits.

use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};

use crate::capture::{Engine, Mode};
use crate::config::Store;
use crate::display::{self, logical, px, Area, Screen};
use crate::glass::{self, GLASS_LABEL};

pub const DOCK_LABEL: &str = "dock";
/// Menu id: the glass on or off, as the RG mark and the hotkey do.
pub const M_TOGGLE: &str = "dock-toggle";
/// Gap between the dock and the screen's edges.
const DOCK_MARGIN: i32 = 8;
/// The strip: the dock closed.
pub const STRIP_WIDTH: u32 = 470;
pub const STRIP_HEIGHT: u32 = 44;
/// The drawer's least size: wide enough for a diff's file list and hunk side by side,
/// tall enough for a table. The size it is dragged to is remembered (adr.rg.021).
pub const DRAWER_MIN_WIDTH: u32 = 640;
pub const DRAWER_MIN_HEIGHT: u32 = 300;
/// Event to the dock page when the drawer's state changed from outside it.
pub const STATE_EVENT: &str = "dock:state";

/// The screen corner the dock sits in. Dragging it anywhere snaps it to the nearest
/// corner, so a corner is the only position it can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    pub corner: Corner,
    /// The drawer's size, logical pixels: the open window's width, and its height
    /// below (or above) the strip. Set by dragging the drawer's free corner
    /// (adr.rg.021) and remembered here; never smaller than the minimums.
    pub drawer_width: u32,
    pub drawer_height: u32,
    /// The tab the drawer opens on: the last one used.
    pub drawer_tab: String,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            corner: Corner::TopLeft,
            drawer_width: 640,
            drawer_height: 620,
            drawer_tab: "sessions".into(),
        }
    }
}

/// The drawer's open state. Not a setting: every start begins with the strip alone.
#[derive(Default)]
pub struct DockState {
    open: AtomicBool,
}

impl DockState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }
}

/// What the dock page renders: the drawer's state and the corner it hangs from,
/// which decides whether the strip is the drawer's top row or its bottom one.
#[derive(Clone, Debug, Serialize)]
pub struct DockView {
    pub open: bool,
    pub corner: Corner,
    pub drawer_width: u32,
    pub drawer_height: u32,
    pub drawer_tab: String,
}

fn view_of(app: &AppHandle) -> DockView {
    let cfg = app.state::<Store>().get().dock;
    DockView {
        open: app.state::<DockState>().is_open(),
        corner: cfg.corner,
        drawer_width: cfg.drawer_width,
        drawer_height: cfg.drawer_height,
        drawer_tab: cfg.drawer_tab,
    }
}

/// The screen the dock stands on: its work area and its scaling. All of the dock's
/// geometry is worked out on one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ground {
    work: Area,
    scale: f64,
}

impl Ground {
    /// The strip, closed.
    fn strip(self) -> PhysicalSize<u32> {
        PhysicalSize::new(px(STRIP_WIDTH, self.scale), px(STRIP_HEIGHT, self.scale))
    }

    /// The smallest open window: what a drawer needs, or what there is on a screen too
    /// small for that.
    fn least(self) -> PhysicalSize<u32> {
        let most = self.most();
        PhysicalSize::new(
            px(DRAWER_MIN_WIDTH, self.scale).min(most.width),
            px(STRIP_HEIGHT + DRAWER_MIN_HEIGHT, self.scale).min(most.height),
        )
    }

    /// The largest open window: the work area less the margins.
    fn most(self) -> PhysicalSize<u32> {
        let margins = 2 * self.margin();
        PhysicalSize::new(
            (self.work.w() - margins).max(DRAWER_MIN_WIDTH as i32) as u32,
            (self.work.h() - margins).max((STRIP_HEIGHT + DRAWER_MIN_HEIGHT) as i32) as u32,
        )
    }

    /// The open window: the remembered size, between the two.
    fn open(self, cfg: &DockConfig) -> PhysicalSize<u32> {
        let (least, most) = (self.least(), self.most());
        let height = STRIP_HEIGHT.saturating_add(cfg.drawer_height);
        PhysicalSize::new(
            px(cfg.drawer_width, self.scale).clamp(least.width, most.width),
            px(height, self.scale).clamp(least.height, most.height),
        )
    }

    fn size(self, open: bool, cfg: &DockConfig) -> PhysicalSize<u32> {
        if open {
            self.open(cfg)
        } else {
            self.strip()
        }
    }

    /// What to remember of an open window of `size`: the drawer's width and height.
    /// Nothing when it is the size the remembered one gives here (cut to a small
    /// screen, or scaled by Windows with a pixel of rounding): nobody chose that.
    fn remembered(self, size: PhysicalSize<u32>, cfg: &DockConfig) -> Option<(u32, u32)> {
        let given = self.open(cfg);
        let rounding = if self.scale == 1.0 { 0 } else { 1 };
        if size.width.abs_diff(given.width) <= rounding
            && size.height.abs_diff(given.height) <= rounding
        {
            return None;
        }
        Some((
            logical(size.width, self.scale).max(DRAWER_MIN_WIDTH),
            logical(size.height, self.scale)
                .saturating_sub(STRIP_HEIGHT)
                .max(DRAWER_MIN_HEIGHT),
        ))
    }

    fn margin(self) -> i32 {
        px(DOCK_MARGIN as u32, self.scale) as i32
    }

    /// Where a window of `size` sits in a corner.
    fn place(self, corner: Corner, size: PhysicalSize<u32>) -> (i32, i32) {
        let margin = self.margin();
        let left = self.work.l + margin;
        let top = self.work.t + margin;
        let right = self.work.r - size.width as i32 - margin;
        let bottom = self.work.b - size.height as i32 - margin;
        match corner {
            Corner::TopLeft => (left, top),
            Corner::TopRight => (right, top),
            Corner::BottomLeft => (left, bottom),
            Corner::BottomRight => (right, bottom),
        }
    }
}

/// The corner of `work` a window at `now` is nearest to. A drawer cut to the work area
/// spans it from margin to margin and is centred on it, to a pixel: that says nothing of
/// the side, and the corner it was in (`held`) stands.
fn corner_at(work: Area, now: Area, held: Corner) -> Corner {
    let far = |centre: i32, middle: i32, was: bool| match centre - middle {
        -1..=1 => was,
        d => d > 0,
    };
    let right = far(
        now.l + now.w() / 2,
        work.l + work.w() / 2,
        matches!(held, Corner::TopRight | Corner::BottomRight),
    );
    let bottom = far(
        now.t + now.h() / 2,
        work.t + work.h() / 2,
        matches!(held, Corner::BottomLeft | Corner::BottomRight),
    );
    match (right, bottom) {
        (false, false) => Corner::TopLeft,
        (true, false) => Corner::TopRight,
        (false, true) => Corner::BottomLeft,
        (true, true) => Corner::BottomRight,
    }
}

/// The screen the dock is on now (the primary one if none).
fn ground(w: &WebviewWindow) -> Option<Ground> {
    let m = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten())?;
    let area = m.work_area();
    Some(Ground {
        work: Area::new(
            (area.position.x, area.position.y),
            (area.size.width, area.size.height),
        ),
        scale: m.scale_factor(),
    })
}

/// The screen the open drawer's limits were last set for.
static LIMITED_FOR: Mutex<Option<Ground>> = Mutex::new(None);

/// How far the open drawer can be dragged on this screen.
fn limit(w: &WebviewWindow, g: Ground) {
    *LIMITED_FOR.lock() = Some(g);
    let _ = w.set_min_size(Some(g.least()));
    let _ = w.set_max_size(Some(g.most()));
}

/// An open drawer dragged to another screen: its limits and its remembered size there.
/// Whether it had come to another. On the way Windows scales it and holds it to the
/// limits of the screen it left, in physical pixels (from 200 % to 100 %, twice the
/// least width): a size nobody chose, and not one to remember.
fn arrived(w: &WebviewWindow, g: Ground, cfg: &DockConfig) -> bool {
    let limited_for = *LIMITED_FOR.lock();
    if limited_for == Some(g) {
        return false;
    }
    limit(w, g);
    let _ = w.set_size(g.open(cfg));
    true
}

/// Open or close the drawer: resize the one window and put it back in its corner, so
/// the strip stays where it was and the drawer unfolds away from the screen's edge.
/// Reached from the strip's button, the tray, the glass's menu and its bar. Open, the
/// window can be sized by hand from its free corner (adr.rg.021), between the
/// minimums and the work area; closed, the strip cannot be resized at all.
pub fn set_drawer(app: &AppHandle, open: bool) {
    let Some(w) = app.get_webview_window(DOCK_LABEL) else {
        return;
    };
    let cfg = app.state::<Store>().get().dock;
    app.state::<DockState>().open.store(open, Ordering::Relaxed);
    let Some(g) = ground(&w) else {
        return;
    };
    let size = g.size(open, &cfg);
    if !open {
        // The limits come off before the window shrinks to the strip.
        let _ = w.set_resizable(false);
        let _ = w.set_min_size(None::<PhysicalSize<u32>>);
        let _ = w.set_max_size(None::<PhysicalSize<u32>>);
    }
    // Position first, from the size the window is about to have, so a bottom-corner
    // drawer never spends a frame hanging below the screen; then again after the
    // resize, for the corner the window is actually on.
    place_with(app, cfg.corner, size);
    let _ = w.set_size(size);
    place_with(app, cfg.corner, size);
    if open {
        let _ = w.set_resizable(true);
        limit(&w, g);
    }
    let _ = w.show();
    if open {
        let _ = w.set_focus();
    }
    let _ = app.emit_to(DOCK_LABEL, STATE_EVENT, view_of(app));
}

/// After a resize by hand (adr.rg.021): remember the size the window ended with and
/// put it back in its corner, so the snapped corner is where it was. Nothing to do
/// while the drawer is closed (the strip's own resize on close arrives here too).
#[tauri::command]
pub fn dock_drawer_resized(app: AppHandle, store: State<Store>) -> DockView {
    if display::changing() {
        // Windows resized it, not the user.
        HELD_BACK.store(true, Ordering::Relaxed);
        return view_of(&app);
    }
    if app.state::<DockState>().is_open() {
        let now = app
            .get_webview_window(DOCK_LABEL)
            .and_then(|w| Some((w.outer_size().ok()?, ground(&w)?, w)));
        if let Some((size, g, w)) = now {
            let cfg = store.get().dock;
            if !arrived(&w, g, &cfg) {
                if let Some((width, height)) = g.remembered(size, &cfg) {
                    let _ = store.update(|c| {
                        c.dock.drawer_width = width;
                        c.dock.drawer_height = height;
                    });
                }
            }
            place(&app, cfg.corner);
        }
    }
    view_of(&app)
}

/// Bring the dock forward with its drawer open. The one entry for every "show the
/// panel" control outside the dock.
pub fn open_drawer(app: &AppHandle) {
    set_drawer(app, true);
}

#[tauri::command]
pub fn dock_state(app: AppHandle) -> DockView {
    view_of(&app)
}

#[tauri::command]
pub fn dock_drawer(app: AppHandle, open: bool) -> DockView {
    set_drawer(&app, open);
    view_of(&app)
}

/// Remember the tab the drawer is on, so it opens there next time.
#[tauri::command]
pub fn dock_set_tab(store: State<Store>, tab: String) {
    let _ = store.update(|c| c.dock.drawer_tab = tab);
}

/// Put the dock in its corner, where the user left it.
///
/// The dock is not excluded from capture (adr.rg.025): a screenshot tool sees the strip
/// and the drawer like any window, so the Diff tab can be shown to someone. Only the
/// glass, the halo and the finder stay hidden from capture — the glass must never
/// capture itself — and Follow does not read while the pointer is on the dock.
pub fn prepare(app: &AppHandle) {
    let Some(w) = app.get_webview_window(DOCK_LABEL) else {
        return;
    };
    let cfg = app.state::<Store>().get().dock;
    // Every start begins with the strip alone, whatever size the window was declared
    // with.
    if let Some(g) = ground(&w) {
        let _ = w.set_size(g.strip());
    }
    place(app, cfg.corner);
    remember_screen(app);
}

/// Where the user has the dock, across changes of the screens (`display`).
struct Whereabouts {
    /// The screen the user left it on, by its bounds.
    home: Option<Area>,
    /// The screen it was put on because that one was gone.
    put_on: Option<Area>,
}

static WHEREABOUTS: Mutex<Whereabouts> = Mutex::new(Whereabouts {
    home: None,
    put_on: None,
});
/// The page reported a move or a resize while the screens were changing.
static HELD_BACK: AtomicBool = AtomicBool::new(false);

/// The dock is where the user has it. Not learned from the screen it was put on for want
/// of its own: every move of the window is reported, that one too.
fn remember_screen(app: &AppHandle) {
    let on = app
        .get_webview_window(DOCK_LABEL)
        .and_then(|w| w.current_monitor().ok().flatten())
        .map(|m| {
            Area::new(
                (m.position().x, m.position().y),
                (m.size().width, m.size().height),
            )
        });
    let mut at = WHEREABOUTS.lock();
    if on.is_some() && on != at.put_on {
        *at = Whereabouts {
            home: on,
            put_on: None,
        };
    }
}

/// The screens are what they were after all: the report held back was a drag's.
pub fn report_held_back(app: &AppHandle) {
    if HELD_BACK.swap(false, Ordering::Relaxed) {
        dock_snap(app.clone(), app.state());
        dock_drawer_resized(app.clone(), app.state());
    }
}

/// The screens changed (`display`): the dock in its corner of the screen it belongs on,
/// at its size by that screen's scaling, an open drawer no larger than fits there.
/// Whether it moved.
pub fn screens_changed(app: &AppHandle, screens: &[Screen]) -> bool {
    HELD_BACK.store(false, Ordering::Relaxed);
    let Some(w) = app.get_webview_window(DOCK_LABEL) else {
        return false;
    };
    let (Ok(at), Ok(size)) = (w.outer_position(), w.outer_size()) else {
        return false;
    };
    let cfg = app.state::<Store>().get().dock;
    let open = app.state::<DockState>().is_open();
    let now = Area::new((at.x, at.y), (size.width, size.height));
    let screen = {
        let mut dock = WHEREABOUTS.lock();
        let Some(s) = display::dock_screen(dock.home, now, screens) else {
            return false;
        };
        dock.put_on = (dock.home != Some(s.bounds)).then_some(s.bounds);
        s
    };
    let g = Ground {
        work: screen.work,
        scale: screen.scale,
    };
    let put = |size: PhysicalSize<u32>| {
        let (x, y) = g.place(cfg.corner, size);
        let to = PhysicalPosition::new(x, y);
        if w.outer_position().ok() != Some(to) {
            let _ = w.set_position(to);
        }
    };
    // There first: a screen with another scaling resizes the window as it arrives.
    let wanted = g.size(open, &cfg);
    put(wanted);
    if open {
        limit(&w, g);
    }
    if w.outer_size().ok() != Some(wanted) {
        let _ = w.set_size(wanted);
    }
    put(w.outer_size().unwrap_or(wanted));
    w.outer_position().ok() != Some(at)
}

/// Move the dock to `corner` of the monitor it is on (the primary one if none), at
/// the size it has now.
fn place(app: &AppHandle, corner: Corner) {
    let Some(w) = app.get_webview_window(DOCK_LABEL) else {
        return;
    };
    if let Ok(size) = w.outer_size() {
        place_with(app, corner, size);
    }
}

/// Move the dock to `corner` as if it were `size`: the drawer's unfold computes the
/// position from the size it is about to have.
fn place_with(app: &AppHandle, corner: Corner, size: PhysicalSize<u32>) {
    let Some(w) = app.get_webview_window(DOCK_LABEL) else {
        return;
    };
    if let Some(g) = ground(&w) {
        let (x, y) = g.place(corner, size);
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

/// After a drag: snap to the nearest corner of the monitor the dock is on, and
/// remember it.
#[tauri::command]
pub fn dock_snap(app: AppHandle, store: State<Store>) -> Corner {
    if display::changing() {
        // Windows moved it, not the user: the corner stands.
        HELD_BACK.store(true, Ordering::Relaxed);
        return store.get().dock.corner;
    }
    let held = store.get().dock.corner;
    let corner = app
        .get_webview_window(DOCK_LABEL)
        .and_then(|w| {
            let g = ground(&w)?;
            let (at, size) = (w.outer_position().ok()?, w.outer_size().ok()?);
            let now = Area::new((at.x, at.y), (size.width, size.height));
            Some(corner_at(g.work, now, held))
        })
        .unwrap_or(held);
    let _ = store.update(|c| c.dock.corner = corner);
    place(&app, corner);
    remember_screen(&app);
    if app.state::<DockState>().is_open() {
        // Dragged to another screen, its limits and its size there are others too.
        if let Some(w) = app.get_webview_window(DOCK_LABEL) {
            if ground(&w).is_some_and(|g| arrived(&w, g, &store.get().dock)) {
                place(&app, corner);
            }
        }
    }
    // The corner decides which way the drawer unfolds: the page re-lays itself out.
    let _ = app.emit_to(DOCK_LABEL, STATE_EVENT, view_of(&app));
    corner
}

/// Switch the glass on in a mode ("follow", "lens", "still"), on as it last was
/// ("last" — the RG mark and the hotkey), or off ("off"). The glass belongs to the
/// dock: this is the one place it is switched on from, and the same control switches
/// it off.
#[tauri::command]
pub fn dock_activate(app: AppHandle, engine: State<Engine>, store: State<Store>, mode: String) {
    match mode.as_str() {
        "off" => {
            glass::hide_glass(&app);
            return;
        }
        "follow" | "lens" | "still" | "last" => {}
        _ => return,
    }
    if let Some(w) = app.get_webview_window(GLASS_LABEL) {
        let _ = w.show();
    }
    engine.set_enabled(true);
    let _ = store.update(|c| c.glass.visible = true);
    match mode.as_str() {
        "last" => {}
        "lens" => glass::set_lens_inner(&app, &engine, true),
        "still" => {
            if engine.mode() == Mode::Lens {
                glass::set_lens_inner(&app, &engine, false);
            }
            glass::set_frozen_inner(&app, &engine, true);
        }
        _ => {
            if engine.mode() == Mode::Lens {
                glass::set_lens_inner(&app, &engine, false);
            } else {
                glass::set_frozen_inner(&app, &engine, false);
            }
        }
    }
    glass::broadcast_state(&app, &engine, &store);
}

/// The dock's right-click menu: the panel, and the real quit.
#[tauri::command]
pub fn dock_menu(app: AppHandle, store: State<Store>) -> Result<(), String> {
    let visible = store.get().glass.visible;
    let hotkey = store.get().hotkeys.toggle_glass;
    let toggle = if visible {
        format!("Glass off\t{hotkey}")
    } else {
        format!("Glass on\t{hotkey}")
    };
    let menu = Menu::with_items(
        &app,
        &[
            &MenuItem::with_id(&app, M_TOGGLE, toggle, true, None::<&str>)
                .map_err(|e| e.to_string())?,
            &MenuItem::with_id(
                &app,
                glass::M_PANEL,
                "Open the drawer: sessions, diff and settings",
                true,
                None::<&str>,
            )
            .map_err(|e| e.to_string())?,
            &PredefinedMenuItem::separator(&app).map_err(|e| e.to_string())?,
            &MenuItem::with_id(&app, glass::M_QUIT, "Quit ReviewGlass", true, None::<&str>)
                .map_err(|e| e.to_string())?,
        ],
    )
    .map_err(|e| e.to_string())?;
    if let Some(w) = app.get_webview_window(DOCK_LABEL) {
        // The dock's menu holds the glass like the glass's own: a lens riding at the
        // cursor would otherwise ride over the menu.
        glass::popup_held(&app.state::<Engine>(), &menu, &w).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Area = Area {
        l: 1920,
        t: 0,
        r: 4480,
        b: 1392,
    };

    fn at(scale: f64) -> Ground {
        Ground { work: WORK, scale }
    }

    fn drawer(width: u32, height: u32) -> DockConfig {
        DockConfig {
            drawer_width: width,
            drawer_height: height,
            ..DockConfig::default()
        }
    }

    fn wh(s: PhysicalSize<u32>) -> (u32, u32) {
        (s.width, s.height)
    }

    /// To the pixel what it was when every size was physical.
    #[test]
    fn at_100_percent_every_size_and_place_is_the_number_itself() {
        let g = at(1.0);
        assert_eq!(wh(g.strip()), (470, 44));
        assert_eq!(wh(g.least()), (640, 344));
        assert_eq!(wh(g.most()), (2544, 1376));
        assert_eq!(wh(g.open(&DockConfig::default())), (640, 664));
        assert_eq!(wh(g.open(&drawer(1111, 777))), (1111, 821));
        assert_eq!(wh(g.open(&drawer(100, 100))), (640, 344));
        assert_eq!(wh(g.open(&drawer(9000, 9000))), (2544, 1376));
        let place = |c| g.place(c, g.strip());
        assert_eq!(place(Corner::TopLeft), (1928, 8));
        assert_eq!(place(Corner::TopRight), (4480 - 470 - 8, 8));
        assert_eq!(place(Corner::BottomLeft), (1928, 1392 - 44 - 8));
        assert_eq!(place(Corner::BottomRight), (4480 - 470 - 8, 1392 - 44 - 8));
    }

    /// 1920x1080 at 150 %: the default drawer is taller than fits, and opening it in a
    /// bottom corner must not send the dock to the top one.
    #[test]
    fn a_drawer_as_large_as_the_screen_keeps_its_corner() {
        use Corner::*;
        let all = [TopLeft, TopRight, BottomLeft, BottomRight];
        for (r, b) in [(1920, 1008), (1921, 1009)] {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let work = Area { l: 0, t: 0, r, b };
                let g = Ground { work, scale };
                for cfg in [DockConfig::default(), drawer(9000, 9000)] {
                    for (corner, open) in all.iter().flat_map(|c| [(*c, false), (*c, true)]) {
                        let size = g.size(open, &cfg);
                        let now = Area::new(g.place(corner, size), (size.width, size.height));
                        assert_eq!(corner_at(work, now, corner), corner, "{scale} {size:?}");
                    }
                }
            }
        }
        // Dragged, it is the nearest corner, whichever it came from.
        let work = at(1.0).work;
        let dragged = Area::new((3900, 1000), (470, 44));
        assert_eq!(corner_at(work, dragged, TopLeft), BottomRight);
    }

    #[test]
    fn the_strip_and_the_drawer_grow_with_the_scaling() {
        let cfg = DockConfig::default();
        let sizes = |s| (wh(at(s).strip()), wh(at(s).least()), wh(at(s).open(&cfg)));
        assert_eq!(sizes(1.25), ((588, 55), (800, 430), (800, 830)));
        assert_eq!(sizes(1.5), ((705, 66), (960, 516), (960, 996)));
        assert_eq!(sizes(2.0), ((940, 88), (1280, 688), (1280, 1328)));
        assert_eq!(
            at(2.0).place(Corner::BottomRight, at(2.0).strip()),
            (4480 - 940 - 16, 1392 - 88 - 16)
        );
    }

    #[test]
    fn a_drawer_dragged_to_a_size_is_that_size_again_at_every_scaling() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let g = at(scale);
            let dragged = PhysicalSize::new(1501, 1101);
            let (w, h) = g
                .remembered(dragged, &DockConfig::default())
                .expect("a size the user chose");
            let again = g.open(&drawer(w, h));
            assert!(
                again.width.abs_diff(1501) <= 1 && again.height.abs_diff(1101) <= 1,
                "{again:?} at {scale}"
            );
            // Reopened, it is not taken for a new choice: no drift.
            assert_eq!(g.remembered(again, &drawer(w, h)), None);
        }
        // At 100 % a single pixel is a choice.
        let one_more = PhysicalSize::new(641, 664);
        assert_eq!(
            at(1.0).remembered(one_more, &DockConfig::default()),
            Some((641, 620))
        );
    }

    #[test]
    fn a_drawer_cut_to_a_small_screen_is_not_remembered_so() {
        let cfg = drawer(1400, 1300);
        assert_eq!(wh(at(1.0).open(&cfg)), (1400, 1344));
        let small = Ground {
            work: Area {
                l: 0,
                t: 0,
                r: 1280,
                b: 672,
            },
            scale: 1.0,
        };
        assert_eq!(wh(small.open(&cfg)), (1264, 656));
        assert_eq!(small.remembered(small.open(&cfg), &cfg), None);
        // A screen too small for the least drawer at its scaling: what there is, and
        // the limits still agree.
        let dense = Ground {
            scale: 2.0,
            ..small
        };
        assert_eq!(wh(dense.open(&cfg)), (1248, 640));
        assert_eq!(wh(dense.least()), (1248, 640));
    }

    /// A drawer stored in physical pixels by an earlier version: the same at 100 %, and
    /// elsewhere larger than it was but on the screen.
    #[test]
    fn a_size_from_an_older_config_gives_a_drawer_that_fits() {
        let old = drawer(960, 930); // the default as an earlier version had it at 150 %
        assert_eq!(wh(at(1.0).open(&old)), (960, 974));
        for scale in [1.25, 1.5, 2.0] {
            let (got, most) = (at(scale).open(&old), at(scale).most());
            assert!(got.width >= 960 && got.width <= most.width);
            assert!(got.height >= 974 && got.height <= most.height);
        }
    }
}
