//! The frame (adr.rg.026): inside the Claude app the glass takes its frame from the app.
//!
//! While the glass is shown in Follow with the column lock on, a left click inside a
//! window of the desktop app locks the glass to the pane under the click: the Code
//! pane's rectangle as UI Automation reports it, or the page of a session in a window of
//! its own. The engine then keeps Follow's box inside that frame (`Engine::set_frame`),
//! the finder draws the frame on screen, and the locked pane's session becomes the
//! Diff tab's choice. A click on another pane moves the lock; the glass's bar releases
//! it; it ends by itself when the pane is gone.
//!
//! The click is observed, never intercepted: the primary button's state is polled —
//! nothing is hooked, a click is never swallowed, delayed or recorded — and a click
//! outside the app's windows does nothing. What is read through UI Automation is what
//! adr.rg.022 reads: the element at the click and its ancestors up to the pane (class
//! names and rectangles), and the names on the pane's header row.
//!
//! While locked, the pane's rectangle is read again twice a second (the element is
//! kept, so a moved or resized window moves the frame), and the windows above the app's
//! are looked at four times a second: a visible window of another application over the
//! box holds the glass on its last picture, and the bar says whose it is. A session
//! popped out of the app into a window of its own counts as such a window when it stands
//! in front of the locked one, though the process is the same (`stands_apart`).
//!
//! Ctrl+Alt+arrows (and the arrows while the glass has focus) move the lock to the
//! neighbouring pane (`step`, adr.rg.027). Neighbours are the pane's siblings in the UI
//! Automation tree: a point beside the pane may lie under the glass. Where the glass
//! goes when a pane is locked is the glass page's (it centres on the screen at Fit's
//! width); this loop does not move the glass.

use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::capture::{cursor_pos, Engine, Mode, PaneFrame, SourceRect};
use crate::config::Store;

/// Event to the glass when the frame's status changes.
pub const EVENT: &str = "frame:status";
/// How often the button is looked at: a click lasts 50–150 ms.
const TICK: Duration = Duration::from_millis(20);
/// The extra rest per tick while the frame has nothing to watch.
const IDLE: Duration = Duration::from_millis(180);
/// How often a locked pane's rectangle is read again.
const REREAD: Duration = Duration::from_millis(500);
/// How often the windows in front are looked at.
const COVER_CHECK: Duration = Duration::from_millis(250);
/// A note on the bar (no pane at the click, the pane gone) fades after this.
const NOTE_FOR: Duration = Duration::from_secs(6);
/// The first read of a new point can answer with a coarser container than the element
/// under it (measured 27.9.2026); a second read a moment later is exact.
const RETRY_AFTER: Duration = Duration::from_millis(40);
/// The Claude app's other windows are not looked at for this long after a lock: the
/// click that locks is seen before Windows has brought the clicked window to the front,
/// and the session window it came from must not release the lock it has just lost.
const SETTLE: Duration = Duration::from_millis(500);

/// What the glass's bar says about the frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FrameStatus {
    /// A pane is locked.
    pub locked: bool,
    /// The locked pane's session title, when its header (or its window) names one.
    pub title: Option<String>,
    /// The locked pane is a session in a window of its own.
    pub own_window: bool,
    /// Whose window covers the box, when one does.
    pub covered_by: Option<String>,
    /// The cursor is over the Claude app with nothing locked: a click would lock.
    pub in_app: bool,
    /// Why the last click locked nothing, or why the lock ended, in the user's terms.
    pub note: Option<String>,
}

#[derive(Default)]
pub struct FrameState {
    status: Mutex<FrameStatus>,
    /// Set by the bar's release button; the loop lets go on its next tick.
    release: Mutex<bool>,
    /// A step asked for by a key: to the right (`true`) or to the left.
    step: Mutex<Option<bool>>,
    /// The locked pane's neighbouring pane (the next, or the previous for the last in
    /// its row): where the diff window first opens (adr.rg.028). None with no lock.
    neighbour: Mutex<Option<(i32, i32, i32, i32)>>,
}

/// The locked pane's neighbour, `(left, top, right, bottom)`, if a pane is locked and has
/// one.
pub fn neighbour(app: &AppHandle) -> Option<(i32, i32, i32, i32)> {
    *app.state::<FrameState>().neighbour.lock()
}

/// Move the lock to the neighbouring pane (a hotkey or the glass's arrow keys).
pub fn step(app: &AppHandle, forward: bool) {
    *app.state::<FrameState>().step.lock() = Some(forward);
}

impl FrameState {
    pub fn new() -> Self {
        Self::default()
    }
}

fn frame_of((l, t, r, b): (i32, i32, i32, i32)) -> PaneFrame {
    PaneFrame {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

/// Whether two rectangles share any area: `a` as (left, top, right, bottom), `b` the
/// engine's source rectangle.
fn overlaps((l, t, r, b): (i32, i32, i32, i32), s: SourceRect) -> bool {
    l < s.x + s.w as i32 && s.x < r && t < s.y + s.h as i32 && s.y < b
}

/// Start the loop. Called once from setup.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("reviewglass-frame".into())
        .spawn(move || run(app))
        .expect("frame thread");
}

#[cfg(not(windows))]
fn run(_app: AppHandle) {}

#[cfg(windows)]
fn run(app: AppHandle) {
    use crate::follow_session::uia;

    let mut reader: Option<uia::Reader> = None;
    let mut lock: Option<Lock> = None;
    let mut was_down = false;
    let mut cover_at = Instant::now();
    // Since when a window has covered the box, for the stall log.
    let mut covered_since: Option<Instant> = None;
    let mut told = FrameStatus::default();
    let mut note_at = Instant::now();

    let tell = |status: &FrameStatus, told: &mut FrameStatus| {
        if status != told {
            *app.state::<FrameState>().status.lock() = status.clone();
            let _ = app.emit_to(crate::glass::GLASS_LABEL, EVENT, status.clone());
            *told = status.clone();
        }
    };

    loop {
        if crate::shutting_down() {
            return;
        }
        thread::sleep(TICK);
        let engine = app.state::<Engine>();
        let cfg = app.state::<Store>().get().glass;
        let active = engine.is_enabled() && engine.mode() == Mode::Follow && cfg.pane_lock;
        let released = std::mem::take(&mut *app.state::<FrameState>().release.lock());
        let mut status = told.clone();
        if status.note.is_some() && note_at.elapsed() >= NOTE_FOR {
            status.note = None;
        }

        if !active || released {
            if lock.take().is_some() || engine.frame().is_some() {
                engine.set_frame(None);
            }
            *app.state::<FrameState>().neighbour.lock() = None;
            engine.set_in_app(false);
            was_down = false;
            status = FrameStatus::default();
            tell(&status, &mut told);
            // Nothing to watch: the glass is hidden, or not in Follow with the lock on.
            thread::sleep(IDLE);
            continue;
        }

        let (x, y) = cursor_pos();
        let under = crate::stall::uia("root_at", || uia::root_at(x, y));
        engine.set_in_app(lock.is_none() && under.claude);
        status.in_app = lock.is_none() && under.claude;

        // A press of the primary button over the app: lock to the pane there.
        let down = primary_down();
        if down && !was_down && under.claude {
            if reader.is_none() {
                match uia::Reader::new() {
                    Ok(r) => reader = Some(r),
                    Err(e) => status.note = Some(e),
                }
            }
            if let Some(r) = reader.as_ref() {
                let found = r.lock_at(x, y).or_else(|| {
                    thread::sleep(RETRY_AFTER);
                    r.lock_at(x, y)
                });
                // A page in the window that holds the locked pane is that window's own
                // page (its sidebar, its title bar), never a session's window of its
                // own: the lock stays on the pane.
                let found = found.filter(|p| {
                    !(p.own_window
                        && lock
                            .as_ref()
                            .is_some_and(|l| l.root == under.hwnd && !l.pane.own_window))
                });
                match found {
                    Some(pane) => {
                        let same = lock.as_ref().is_some_and(|l| l.pane.rect == pane.rect);
                        if !same {
                            lock = Some(lock_to(&app, r, pane, under.hwnd, under.pid, &mut status));
                            cover_at = Instant::now() - COVER_CHECK;
                        }
                    }
                    None if lock.is_none() => {
                        status.note = Some("No Code pane at the click: click inside a pane to lock the glass to it".into());
                        note_at = Instant::now();
                    }
                    // Already locked, and the click was elsewhere in the app (the
                    // sidebar, a handle): the lock stays.
                    None => {}
                }
            }
        }
        was_down = down;

        // A step to the neighbouring pane, by a key. Taken out before the `if let`: a
        // guard in its condition lives to the end of its body, and the body reads the
        // Claude app through UI Automation while a second press of the key waits for
        // this lock on the main thread.
        let step = app.state::<FrameState>().step.lock().take();
        if let Some(forward) = step {
            match (lock.as_ref(), reader.as_ref()) {
                (Some(l), Some(r)) => {
                    let next = r.neighbour(&l.pane.element, forward).and_then(|el| {
                        let rect = uia::rect_of(&el)?;
                        let title = r.header_title_in_tree(&el, rect);
                        Some(uia::Locked {
                            element: el,
                            rect,
                            title,
                            own_window: false,
                            column: None,
                        })
                    });
                    match next {
                        Some(pane) => {
                            let (root, pid) = (l.root, l.claude_pid);
                            lock = Some(lock_to(&app, r, pane, root, pid, &mut status));
                            cover_at = Instant::now() - COVER_CHECK;
                        }
                        None => {
                            status.note = Some(
                                if forward {
                                    "No pane further right"
                                } else {
                                    "No pane further left"
                                }
                                .into(),
                            );
                            note_at = Instant::now();
                        }
                    }
                }
                _ => {
                    status.note =
                        Some("Click a pane first: the arrows move the lock from there".into());
                    note_at = Instant::now();
                }
            }
        }

        if let Some(l) = lock.as_mut() {
            // The pane again: the window may have moved, the pane changed width.
            if l.read_at.elapsed() >= REREAD {
                l.read_at = Instant::now();
                let read = crate::stall::uia("rect_of", || {
                    let page = uia::rect_of(&l.pane.element)?;
                    // A session window: its message column again (adr.rg.036).
                    let column = match (l.pane.column.as_ref(), reader.as_ref()) {
                        (Some(c), Some(r)) => r.column_rect(c, page),
                        _ => None,
                    };
                    Some(column.unwrap_or(page))
                });
                match read {
                    Some(rect) => {
                        if rect != l.pane.rect {
                            l.pane.rect = rect;
                            engine.set_frame(Some(frame_of(rect)));
                        }
                        if let Some(r) = reader.as_ref() {
                            let n = crate::stall::uia("neighbour", || neighbour_of(r, &l.pane));
                            *app.state::<FrameState>().neighbour.lock() = n;
                        }
                    }
                    None => {
                        lock = None;
                        engine.set_frame(None);
                        *app.state::<FrameState>().neighbour.lock() = None;
                        status = FrameStatus {
                            note: Some(
                                "The locked pane is gone; click a pane to lock the glass again"
                                    .into(),
                            ),
                            ..FrameStatus::default()
                        };
                        note_at = Instant::now();
                        tell(&status, &mut told);
                        continue;
                    }
                }
            }
            // A window of another application, or a session popped out of this one,
            // brought to the front over the locked pane's window - or that window
            // minimised - ends the reading of the pane (adr.rg.033): the glass
            // lets go and reads what is in front, and a click on a pane locks again.
            let front = crate::stall::uia("front", || in_front(l.root, l.claude_pid, l.settled()));
            if let Some(name) = front {
                crate::stall::note("released", format!("front={name:?}"));
                lock = None;
                engine.set_frame(None);
                engine.set_covered(false);
                covered_since = None;
                *app.state::<FrameState>().neighbour.lock() = None;
                status = FrameStatus {
                    note: Some(format!(
                        "Released: {name} came to the front. Click a pane to lock the glass again"
                    )),
                    ..FrameStatus::default()
                };
                note_at = Instant::now();
                tell(&status, &mut told);
                continue;
            }
            // The windows in front.
            if cover_at.elapsed() >= COVER_CHECK {
                cover_at = Instant::now();
                let by = crate::stall::uia("covering", || {
                    covering(l.root, l.claude_pid, l.settled(), engine.source())
                });
                match (&by, covered_since) {
                    (Some(name), None) => {
                        covered_since = Some(Instant::now());
                        crate::stall::note("covered", format!("on by={name:?}"));
                    }
                    (None, Some(t)) => {
                        covered_since = None;
                        crate::stall::note(
                            "covered",
                            format!("off after_ms={}", t.elapsed().as_millis()),
                        );
                    }
                    _ => {}
                }
                engine.set_covered(by.is_some());
                status.covered_by = by;
            }
        }
        tell(&status, &mut told);
    }
}

/// Lock to `pane`: the engine's frame, the session's choice and the bar's status.
#[cfg(windows)]
fn lock_to(
    app: &AppHandle,
    r: &crate::follow_session::uia::Reader,
    pane: crate::follow_session::uia::Locked,
    root: isize,
    claude_pid: u32,
    status: &mut FrameStatus,
) -> Lock {
    let engine = app.state::<Engine>();
    engine.set_frame(Some(frame_of(pane.rect)));
    engine.set_covered(false);
    match pane.title.clone() {
        Some(t) => crate::follow_session::announce(app, t),
        // No title read from the pane's header: the session's choice cannot follow the
        // lock, and the stall log says so (12.11.2026).
        None => crate::stall::note("lock", format!("title=none rect={:?}", pane.rect)),
    }
    *status = FrameStatus {
        locked: true,
        title: pane.title.clone(),
        own_window: pane.own_window,
        ..FrameStatus::default()
    };
    *app.state::<FrameState>().neighbour.lock() = neighbour_of(r, &pane);
    Lock {
        pane,
        root,
        claude_pid,
        read_at: Instant::now(),
        locked_at: Instant::now(),
    }
}

/// The neighbour of a locked pane: the next Code pane, or the previous one for the last
/// in its row; none for a session in a window of its own.
#[cfg(windows)]
fn neighbour_of(
    r: &crate::follow_session::uia::Reader,
    pane: &crate::follow_session::uia::Locked,
) -> Option<(i32, i32, i32, i32)> {
    if pane.own_window {
        return None;
    }
    r.neighbour(&pane.element, true)
        .or_else(|| r.neighbour(&pane.element, false))
        .and_then(|e| crate::follow_session::uia::rect_of(&e))
}

/// A pane the glass is locked to.
#[cfg(windows)]
struct Lock {
    pane: crate::follow_session::uia::Locked,
    root: isize,
    claude_pid: u32,
    read_at: Instant,
    locked_at: Instant,
}

#[cfg(windows)]
impl Lock {
    fn settled(&self) -> bool {
        self.locked_at.elapsed() >= SETTLE
    }
}

/// What decides whether a window can stand in front of the locked pane.
#[derive(Clone, Copy, Debug)]
struct Standing {
    pid: u32,
    /// It is the window that holds the locked pane.
    locked: bool,
    /// Another window owns it: a dialog, a file picker.
    owned: bool,
    /// It has a window's caption style (WS_CAPTION). The app's main window has it though
    /// it draws its own title bar (measured 25.12.2026: style 0x14c70000, no owner); a
    /// bare popup - a menu, a tooltip - does not.
    captioned: bool,
    /// A tool window: a floating helper, never in the taskbar.
    tool: bool,
}

/// Whether `w` is a window of its own beside the one that holds the locked pane - the
/// only kind that releases the lock or holds the picture (adr.rg.033). Any window of
/// another application is. Of the Claude app's, only a real second window is - a session
/// popped out, or the main window in front of one - and only once the lock has settled:
/// its menus, tooltips and dialogs belong to the pane being read.
fn stands_apart(w: Standing, own_pid: u32, claude_pid: u32, settled: bool) -> bool {
    if w.pid == 0 || w.pid == own_pid || w.locked {
        return false;
    }
    w.pid != claude_pid || (settled && w.captioned && !w.owned && !w.tool)
}

/// What Windows says of `h`, for `stands_apart`.
#[cfg(windows)]
fn standing(h: windows::Win32::Foundation::HWND, root: isize) -> Standing {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindow, GetWindowLongW, GetWindowThreadProcessId, GWL_EXSTYLE, GWL_STYLE, GW_OWNER,
        WS_CAPTION, WS_EX_TOOLWINDOW,
    };
    // SAFETY: plain window queries on a handle the system returned.
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        Standing {
            pid,
            locked: h.0 as isize == root,
            owned: GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()),
            captioned: style & WS_CAPTION.0 == WS_CAPTION.0,
            tool: ex & WS_EX_TOOLWINDOW.0 != 0,
        }
    }
}

/// The primary mouse button is down (the physical right button when the user has
/// swapped them).
#[cfg(windows)]
fn primary_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    // SAFETY: plain state queries.
    unsafe {
        let vk = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
            VK_RBUTTON
        } else {
            VK_LBUTTON
        };
        (GetAsyncKeyState(vk.0 as i32) as u16) & 0x8000 != 0
    }
}

/// The window that is in the foreground and overlaps the Claude app's window `root`, by
/// name - another application's, or a second window of the Claude app (a session popped
/// out) - or `root` minimised. What ends the reading of a pane (adr.rg.033, as amended
/// 8.10.2026: the owner's words were "covers Claude", and an Explorer window over the
/// next pane did not release a lock held on this one). ReviewGlass's own windows, `root`
/// with its menus and dialogs, and the shell's - the taskbar, the desktop, the start
/// menu - never do: a click on the glass's bar, in another pane or on the taskbar on the
/// way to another window is not another window coming to the front.
#[cfg(windows)]
fn in_front(root: isize, claude_pid: u32, settled: bool) -> Option<String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetForegroundWindow, GetWindowRect, IsIconic, GA_ROOT,
    };
    // SAFETY: window queries on handles the system returned, with buffers and sizes
    // valid for each call.
    unsafe {
        if IsIconic(HWND(root as *mut _)).as_bool() {
            return Some("the minimised Claude app".into());
        }
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return None;
        }
        let top = GetAncestor(fg, GA_ROOT);
        if !stands_apart(standing(top, root), std::process::id(), claude_pid, settled) {
            return None;
        }
        let mut cls = [0u16; 64];
        let n = windows::Win32::UI::WindowsAndMessaging::GetClassNameW(top, &mut cls);
        if is_shell_class(&String::from_utf16_lossy(&cls[..n.max(0) as usize])) {
            return None;
        }
        let bounds = |h: HWND| {
            let mut rect = RECT::default();
            let got = DwmGetWindowAttribute(
                h,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&mut rect as *mut RECT).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
                || GetWindowRect(h, &mut rect).is_ok();
            got.then_some(rect)
        };
        let (Some(front), Some(app)) = (bounds(top), bounds(HWND(root as *mut _))) else {
            return None;
        };
        let app = SourceRect {
            x: app.left,
            y: app.top,
            w: (app.right - app.left).max(0) as u32,
            h: (app.bottom - app.top).max(0) as u32,
        };
        overlaps((front.left, front.top, front.right, front.bottom), app).then(|| window_name(top))
    }
}

/// The shell's own windows: the taskbars, the desktop, the start menu and search, task
/// view. Passing through them on the way to a window is not that window coming to the
/// front.
fn is_shell_class(class: &str) -> bool {
    matches!(
        class,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Progman"
            | "WorkerW"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "NotifyIconOverflowWindow"
    )
}

/// A window's title, or what it is when it has none (`untitled_name`).
#[cfg(windows)]
fn window_name(h: windows::Win32::Foundation::HWND) -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowTextW};
    // SAFETY: plain queries with buffers valid for each call.
    unsafe {
        let mut buf = [0u16; 128];
        let n = GetWindowTextW(h, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n.max(0) as usize])
            .trim()
            .to_string();
        if !title.is_empty() {
            return title;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls);
        let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        untitled_name(&class).into()
    }
}

/// The first window above `root` in the z-order that covers `src`: visible, not
/// minimised, not cloaked, not click-through, and one that `stands_apart`: another
/// application's, or a second window of the Claude app. Its title, or what it is when it
/// has none. The app itself minimised counts as covered.
#[cfg(windows)]
fn covering(root: isize, claude_pid: u32, settled: bool, src: SourceRect) -> Option<String> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, GWL_EXSTYLE,
        GW_HWNDPREV, WS_EX_TRANSPARENT,
    };

    let own = std::process::id();
    // SAFETY: window queries on handles the system returned, with buffers and sizes
    // valid for each call.
    unsafe {
        let locked = root;
        let root = HWND(root as *mut _);
        if IsIconic(root).as_bool() {
            return Some("the app is minimised".into());
        }
        let mut h = GetWindow(root, GW_HWNDPREV).unwrap_or_default();
        for _ in 0..512 {
            if h.is_invalid() {
                break;
            }
            let next = GetWindow(h, GW_HWNDPREV).unwrap_or_default();
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(
                h,
                DWMWA_CLOAKED,
                (&mut cloaked as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            let candidate = IsWindowVisible(h).as_bool()
                && !IsIconic(h).as_bool()
                && cloaked == 0
                && ex & WS_EX_TRANSPARENT.0 == 0
                && stands_apart(standing(h, locked), own, claude_pid, settled);
            if candidate {
                let mut r = RECT::default();
                let got = DwmGetWindowAttribute(
                    h,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&mut r as *mut RECT).cast(),
                    std::mem::size_of::<RECT>() as u32,
                )
                .is_ok()
                    || GetWindowRect(h, &mut r).is_ok();
                if got && overlaps((r.left, r.top, r.right, r.bottom), src) {
                    return Some(window_name(h));
                }
            }
            h = next;
        }
    }
    None
}

/// What the bar calls a covering window that has no title: the taskbar by its class
/// (measured 28.9.2026: `Shell_TrayWnd`, untitled), anything else as a window.
fn untitled_name(class: &str) -> &'static str {
    match class {
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => "the taskbar",
        _ => "another window",
    }
}

// ---- commands -------------------------------------------------------------

/// The frame's status, for the glass's bar on mount.
#[tauri::command]
pub fn frame_state(state: State<FrameState>) -> FrameStatus {
    state.status.lock().clone()
}

/// Release the lock (the bar's button). The next click on a pane locks again.
#[tauri::command]
pub fn frame_release(state: State<FrameState>) {
    *state.release.lock() = true;
}

/// Move the lock to the neighbouring pane: the glass's own arrow keys.
#[tauri::command]
pub fn frame_step(app: AppHandle, forward: bool) {
    step(&app, forward);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_on_the_way_to_a_window_is_not_a_window_in_front() {
        assert!(is_shell_class("Shell_TrayWnd"));
        assert!(is_shell_class("Windows.UI.Core.CoreWindow"));
        assert!(!is_shell_class("CabinetWClass")); // File Explorer
        assert!(!is_shell_class("XLMAIN")); // Excel
    }

    #[test]
    fn a_popped_out_session_stands_in_front_like_another_application() {
        const OWN: u32 = 1;
        const CLAUDE: u32 = 2;
        let apart = |w, settled| stands_apart(w, OWN, CLAUDE, settled);
        let popped_out = Standing {
            pid: CLAUDE,
            locked: false,
            owned: false,
            captioned: true,
            tool: false,
        };
        assert!(apart(popped_out, true));
        // The click that moved the lock off it is seen before the clicked window is in
        // front: for a moment it still is, and the fresh lock must survive that.
        assert!(!apart(popped_out, false));

        // The locked pane's own window, and what belongs to it.
        let is_not = |w| assert!(!apart(w, true), "{w:?}");
        is_not(Standing {
            locked: true,
            ..popped_out
        });
        is_not(Standing {
            owned: true,
            ..popped_out
        });
        is_not(Standing {
            captioned: false,
            ..popped_out
        });
        is_not(Standing {
            tool: true,
            ..popped_out
        });
        // ReviewGlass's own windows, and a window already gone.
        is_not(Standing {
            pid: OWN,
            ..popped_out
        });
        is_not(Standing {
            pid: 0,
            ..popped_out
        });

        // Another application's window, whatever its kind and at once: as before.
        for settled in [true, false] {
            assert!(apart(
                Standing {
                    pid: 3,
                    locked: false,
                    owned: true,
                    captioned: false,
                    tool: true,
                },
                settled
            ));
        }
    }

    #[test]
    fn a_window_covers_the_box_only_where_they_share_area() {
        let src = SourceRect {
            x: 1000,
            y: 500,
            w: 264,
            h: 120,
        };
        assert!(overlaps((1200, 550, 1300, 560), src));
        // Touching edges are not covering.
        assert!(!overlaps((1264, 500, 1400, 620), src));
        assert!(!overlaps((0, 0, 1000, 500), src));
        // A window around the whole box covers it.
        assert!(overlaps((0, 0, 2560, 1392), src));
    }

    #[test]
    fn a_status_change_is_a_change_and_a_repeat_is_not() {
        let a = FrameStatus {
            locked: true,
            title: Some("Atlas".into()),
            ..FrameStatus::default()
        };
        let mut b = a.clone();
        assert_eq!(a, b);
        b.covered_by = Some("Downloads".into());
        assert_ne!(a, b);
    }

    /// What a click would lock at the points in RG_PANE_AT ("x,y;x,y"), and whether a
    /// box there is covered. Read-only, no mouse: run with `cargo test --lib live_lock
    /// -- --ignored --nocapture` when the frame locks to the wrong thing.
    #[cfg(windows)]
    #[test]
    #[ignore = "diagnostic: reads this machine's Claude windows"]
    fn live_lock() {
        use crate::follow_session::uia;
        let points = std::env::var("RG_PANE_AT").unwrap_or_else(|_| "1200,700".into());
        let r = uia::Reader::new().expect("UI Automation");
        for p in points.split(';') {
            let mut it = p.split(',').map(|v| v.trim().parse::<i32>().unwrap_or(0));
            let (x, y) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
            let root = uia::root_at(x, y);
            let t0 = Instant::now();
            let found = r.lock_at(x, y).or_else(|| {
                thread::sleep(RETRY_AFTER);
                r.lock_at(x, y)
            });
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            match found {
                Some(l) => {
                    println!(
                        "({x},{y}) claude={} locks {:?} title={:?} own_window={} column={} in {ms:.1} ms",
                        root.claude, l.rect, l.title, l.own_window, l.column.is_some()
                    );
                    let t1 = Instant::now();
                    let right = r.neighbour(&l.element, true).and_then(|e| uia::rect_of(&e));
                    let left = r
                        .neighbour(&l.element, false)
                        .and_then(|e| uia::rect_of(&e));
                    println!(
                        "   neighbours: left={left:?} right={right:?} in {:.1} ms",
                        t1.elapsed().as_secs_f64() * 1000.0
                    );
                    if !l.own_window {
                        let t2 = Instant::now();
                        let title = r.header_title_in_tree(&l.element, l.rect);
                        println!(
                            "   title through the tree: {title:?} in {:.1} ms",
                            t2.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                }
                None => println!(
                    "({x},{y}) claude={} locks nothing ({ms:.1} ms)",
                    root.claude
                ),
            }
            if root.claude {
                let src = SourceRect {
                    x: x - 132,
                    y: y - 60,
                    w: 264,
                    h: 120,
                };
                println!("   covered: {:?}", covering(root.hwnd, root.pid, true, src));
            }
        }
    }

    #[test]
    fn an_untitled_covering_window_is_named_by_what_it_is() {
        assert_eq!(untitled_name("Shell_TrayWnd"), "the taskbar");
        assert_eq!(untitled_name("Shell_SecondaryTrayWnd"), "the taskbar");
        assert_eq!(untitled_name("Chrome_WidgetWin_1"), "another window");
    }

    #[test]
    fn a_pane_rectangle_becomes_the_engines_frame() {
        assert_eq!(
            frame_of((409, 175, 937, 1305)),
            PaneFrame {
                left: 409,
                top: 175,
                right: 937,
                bottom: 1305
            }
        );
    }
}
