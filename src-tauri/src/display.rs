//! The screens changed under the windows: a monitor unplugged, plugged in or asleep,
//! another resolution or scaling, the taskbar moved.
//!
//! tao tells its windows of a new scaling and nothing else, so the dock's window is
//! subclassed for WM_DISPLAYCHANGE and for the work area's WM_SETTINGCHANGE. A change
//! arrives as a burst, and Windows moves windows about in the middle of it; nothing is
//! done until `QUIET` has passed without one. Then the screens are compared with what they
//! were, and only if they differ (`settle`):
//!
//! - **the dock** goes to its corner, on the screen the user last left it on if that one
//!   is there, else on the nearest;
//! - **the glass** stays where the user left it whenever that place can still be reached.
//!   Only when it cannot is it moved: to the nearest place where it is whole. It is
//!   never centred and never resized, and that place is not stored: when the screen comes
//!   back, so does the glass (a laptop back in its dock, a monitor that slept overnight).
//!   "Lock here" (adr.rg.030) needs no rule of its own;
//! - **the diff window** follows the glass while attached, and is treated as the glass is
//!   while free.
//!
//! The pages answer every move of their window by reporting it, as they do after a drag:
//! the dock's corner is worked out anew, the glass's place is stored. A move Windows or
//! this module made is not the user's, so those reports are held back while a change is
//! settling (`changing`), and a place this module chose is known as such afterwards.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use parking_lot::Mutex;
use tauri::{AppHandle, Manager};

/// The screens are taken as settled after this long without a change. Longer than the
/// pages wait before they report a move (400 ms).
const QUIET: Duration = Duration::from_millis(900);
/// A window can be reached while this much of it, each way, is on a work area (all of
/// it, for a window smaller than that).
const GRASP: i32 = 96;

/// A rectangle by its edges, physical pixels of the virtual desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub l: i32,
    pub t: i32,
    pub r: i32,
    pub b: i32,
}

impl Area {
    pub fn new((x, y): (i32, i32), (w, h): (u32, u32)) -> Self {
        Self {
            l: x,
            t: y,
            r: x + w as i32,
            b: y + h as i32,
        }
    }
    pub fn w(self) -> i32 {
        self.r - self.l
    }
    pub fn h(self) -> i32 {
        self.b - self.t
    }
    fn at(self, (x, y): (i32, i32)) -> Self {
        Self {
            l: x,
            t: y,
            r: x + self.w(),
            b: y + self.h(),
        }
    }
    /// The gap to `o` along both axes, squared; 0 when they touch or overlap.
    fn distance(self, o: Area) -> i64 {
        let gap = |lo: i32, hi: i32, olo: i32, ohi: i32| (olo - hi).max(lo - ohi).max(0) as i64;
        let (dx, dy) = (gap(self.l, self.r, o.l, o.r), gap(self.t, self.b, o.t, o.b));
        dx * dx + dy * dy
    }
}

/// One monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub bounds: Area,
    /// Less the taskbar.
    pub work: Area,
    pub scale: f64,
}

/// A length in logical pixels on a screen of `scale`, in physical ones. At 100 % the
/// same number.
pub fn px(logical: u32, scale: f64) -> u32 {
    (logical as f64 * scale).round() as u32
}

/// The other way: what a physical length on a screen of `scale` is in logical pixels.
pub fn logical(physical: u32, scale: f64) -> u32 {
    (physical as f64 / scale).round() as u32
}

/// The scale of the screen a window is on, or the nearest to it.
pub fn scale_at(w: Area, screens: &[Screen]) -> f64 {
    screens
        .iter()
        .min_by_key(|s| w.distance(s.bounds))
        .map_or(1.0, |s| s.scale)
}

/// Enough of the window is on some work area to be seen and taken hold of.
fn reachable(w: Area, screens: &[Screen]) -> bool {
    screens.iter().any(|s| {
        let across = w.r.min(s.work.r) - w.l.max(s.work.l);
        let down = w.b.min(s.work.b) - w.t.max(s.work.t);
        across >= w.w().min(GRASP) && down >= w.h().min(GRASP)
    })
}

/// The nearest place where a window is whole: moved onto the nearest work area, never
/// resized. Larger than the work area, it starts at its top-left corner.
fn onto_nearest(w: Area, screens: &[Screen]) -> Option<(i32, i32)> {
    let work = screens
        .iter()
        .map(|s| s.work)
        .min_by_key(|a| w.distance(*a))?;
    Some((
        w.l.min(work.r - w.w()).max(work.l),
        w.t.min(work.b - w.h()).max(work.t),
    ))
}

/// Where a window belongs: `home`, the place the user left it, whenever that can be
/// reached; else where it is now, if that can; else the nearest place that can. The
/// answer is where it is now when it is to stay.
pub fn place_for(now: Area, home: Option<(i32, i32)>, screens: &[Screen]) -> (i32, i32) {
    let wanted = home.map_or(now, |h| now.at(h));
    if reachable(wanted, screens) {
        (wanted.l, wanted.t)
    } else if reachable(now, screens) {
        (now.l, now.t)
    } else {
        onto_nearest(wanted, screens).unwrap_or((now.l, now.t))
    }
}

/// The screen the dock belongs on: the one the user left it on (`home`, by its bounds),
/// else one in the same place with another resolution, else the nearest to the dock.
pub fn dock_screen(home: Option<Area>, now: Area, screens: &[Screen]) -> Option<Screen> {
    let by = |same: &dyn Fn(Area, Area) -> bool| {
        home.and_then(|h| screens.iter().find(|s| same(s.bounds, h)))
    };
    by(&|a, b| a == b)
        .or_else(|| by(&|a, b| (a.l, a.t) == (b.l, b.t)))
        .or_else(|| screens.iter().min_by_key(|s| now.distance(s.bounds)))
        .copied()
}

/// The same screens, in whatever order Windows lists them.
fn same(a: &[Screen], b: &[Screen]) -> bool {
    a.len() == b.len() && a.iter().all(|s| b.contains(s))
}

pub fn screens(app: &AppHandle) -> Vec<Screen> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let work = m.work_area();
            Screen {
                bounds: Area::new(
                    (m.position().x, m.position().y),
                    (m.size().width, m.size().height),
                ),
                work: Area::new(
                    (work.position.x, work.position.y),
                    (work.size.width, work.size.height),
                ),
                scale: m.scale_factor(),
            }
        })
        .collect()
}

static SIGNAL: OnceLock<Sender<()>> = OnceLock::new();
static CHANGING: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<Vec<Screen>> = Mutex::new(Vec::new());

/// A change of the screens is settling: a window that moves now was not moved by the
/// user.
pub fn changing() -> bool {
    CHANGING.load(Ordering::Relaxed)
}

fn signal() {
    if let Some(tx) = SIGNAL.get() {
        let _ = tx.send(());
    }
}

/// Watch the screens. Call from `setup` (the main thread), after the windows are placed.
pub fn install(app: &AppHandle) {
    *LAST.lock() = screens(app);
    let (tx, rx) = channel();
    if SIGNAL.set(tx).is_err() {
        return;
    }
    let handle = app.clone();
    let spawned = thread::Builder::new()
        .name("reviewglass-display".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                while let Ok(()) = rx.recv_timeout(QUIET) {}
                if crate::shutting_down() {
                    return;
                }
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || settle(&app));
            }
        });
    if let Err(e) = spawned {
        crate::stall::note("display", format!("not watched: {e}"));
        return;
    }
    for label in [crate::dock::DOCK_LABEL, crate::glass::GLASS_LABEL] {
        if let Some(w) = app.get_webview_window(label) {
            // A new scaling also reaches a window that is dragged to another monitor:
            // the screens are the same then, and nothing is held back for it.
            w.on_window_event(|e| {
                if matches!(e, tauri::WindowEvent::ScaleFactorChanged { .. }) {
                    signal();
                }
            });
        }
    }
    #[cfg(windows)]
    if let Some(Ok(h)) = app
        .get_webview_window(crate::dock::DOCK_LABEL)
        .map(|w| w.hwnd())
    {
        if !imp::subclass(windows::Win32::Foundation::HWND(h.0)) {
            crate::stall::note("display", "not watched: no subclass");
        }
    }
}

/// The screens have been quiet for `QUIET`. On the main thread, which owns the windows:
/// nothing else moves them meanwhile.
fn settle(app: &AppHandle) {
    CHANGING.store(false, Ordering::Relaxed);
    if crate::shutting_down() {
        return;
    }
    let now = screens(app);
    // No screen at all: they are asleep or being switched, and more is to come.
    if now.is_empty() {
        return;
    }
    let before = std::mem::replace(&mut *LAST.lock(), now.clone());
    if same(&before, &now) {
        // Nothing changed after all: what the pages reported meanwhile was the user's.
        crate::dock::report_held_back(app);
        crate::glass::report_held_back(app);
        return;
    }
    let dock = crate::dock::screens_changed(app, &now);
    let glass = crate::glass::screens_changed(app, &now);
    let diff = crate::diffwin::screens_changed(app, &now);
    let list: Vec<String> = now
        .iter()
        .map(|s| {
            format!(
                "{}x{}@{},{}/{:.0}%",
                s.bounds.w(),
                s.bounds.h(),
                s.bounds.l,
                s.bounds.t,
                s.scale * 100.0
            )
        })
        .collect();
    crate::stall::note(
        "display",
        format!(
            "screens={} moved: dock={} glass={} diff={}",
            list.join(" "),
            dock as u8,
            glass as u8,
            diff as u8
        ),
    );
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::Ordering;

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETWORKAREA, WM_DISPLAYCHANGE, WM_SETTINGCHANGE,
    };

    const SUBCLASS_ID: usize = 0x5247_4453; // "RGDS"

    unsafe extern "system" fn on_message(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if msg == WM_DISPLAYCHANGE
            || (msg == WM_SETTINGCHANGE && wparam.0 == SPI_SETWORKAREA.0 as usize)
        {
            super::CHANGING.store(true, Ordering::Relaxed);
            super::signal();
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    /// On the thread that owns the window.
    pub fn subclass(hwnd: HWND) -> bool {
        // SAFETY: a live window of this thread, and a procedure that lives as long as the
        // process.
        unsafe { SetWindowSubclass(hwnd, Some(on_message), SUBCLASS_ID, 0).as_bool() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen with a 48 px taskbar at the bottom.
    fn screen(l: i32, t: i32, w: i32, h: i32) -> Screen {
        Screen {
            bounds: Area {
                l,
                t,
                r: l + w,
                b: t + h,
            },
            work: Area {
                l,
                t,
                r: l + w,
                b: t + h - 48,
            },
            scale: 1.0,
        }
    }

    fn laptop() -> Screen {
        screen(0, 0, 1920, 1200)
    }

    fn external() -> Screen {
        screen(1920, 0, 2560, 1440)
    }

    fn window(x: i32, y: i32) -> Area {
        Area::new((x, y), (900, 340))
    }

    #[test]
    fn a_window_whose_place_is_there_is_not_moved() {
        let both = [laptop(), external()];
        for at in [(100, 100), (2500, 700), (1500, 300)] {
            assert_eq!(place_for(window(at.0, at.1), Some(at), &both), at);
            assert_eq!(place_for(window(at.0, at.1), None, &both), at);
        }
        // Hanging off the edges, but enough of it to take hold of.
        for at in [(-800, 100), (4380, 500), (300, 1050)] {
            assert_eq!(place_for(window(at.0, at.1), Some(at), &both), at);
        }
    }

    #[test]
    fn a_monitor_removed_takes_only_its_own_windows_along() {
        let left = [laptop()];
        assert_eq!(
            place_for(window(100, 100), Some((100, 100)), &left),
            (100, 100)
        );
        // To the nearest edge, at its own height.
        assert_eq!(
            place_for(window(2500, 300), Some((2500, 300)), &left),
            (1020, 300)
        );
        // Lower than the laptop's work area ends.
        assert_eq!(
            place_for(window(2500, 1090), Some((2500, 1090)), &left),
            (1020, 1152 - 340)
        );
    }

    #[test]
    fn a_monitor_that_comes_back_brings_the_window_home() {
        let home = Some((2500, 300));
        let both = [laptop(), external()];
        assert_eq!(place_for(window(1020, 300), home, &both), (2500, 300));
        // While it is away, a window Windows itself moved to a good place stays there.
        assert_eq!(place_for(window(400, 200), home, &[laptop()]), (400, 200));
    }

    #[test]
    fn a_smaller_resolution_moves_what_fell_off() {
        let small = [screen(0, 0, 1280, 720)];
        let at = |x, y| place_for(window(x, y), Some((x, y)), &small);
        assert_eq!(at(200, 100), (200, 100));
        assert_eq!(at(1100, 100), (1100, 100), "180 px of it is on screen");
        assert_eq!(at(1250, 100), (380, 100));
        assert_eq!(at(1500, 900), (380, 672 - 340));
        // Larger than the screen: its top-left corner, never cut.
        let wide = Area::new((3000, 50), (2000, 900));
        assert_eq!(place_for(wide, None, &small), (0, 0));
    }

    #[test]
    fn a_new_scaling_or_taskbar_is_a_change_that_moves_nothing_in_reach() {
        let before = [laptop(), external()];
        let mut scaled = before;
        scaled[0].scale = 1.5;
        assert!(!same(&before, &scaled));
        let mut bar_on_top = before;
        bar_on_top[0].work = Area {
            l: 0,
            t: 48,
            r: 1920,
            b: 1200,
        };
        assert!(!same(&before, &bar_on_top));
        for now in [scaled, bar_on_top] {
            assert_eq!(place_for(window(100, 10), Some((100, 10)), &now), (100, 10));
        }
        // Listed in another order they are the same screens.
        assert!(same(&before, &[external(), laptop()]));
        assert!(!same(&before, &[laptop()]));
    }

    #[test]
    fn a_small_window_must_be_whole_to_count_as_reachable() {
        let small = Area::new((1900, 100), (60, 60));
        assert_eq!(place_for(small, None, &[laptop()]), (1860, 100));
    }

    #[test]
    fn a_length_grows_with_the_scaling_and_comes_back() {
        let at = |scale| px(470, scale);
        assert_eq!((at(1.0), at(1.25), at(1.5), at(2.0)), (470, 588, 705, 940));
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for l in [44, 300, 470, 641, 1303] {
                assert_eq!(logical(px(l, scale), scale), l, "{l} at {scale}");
            }
        }
        let mut dense = external();
        dense.scale = 1.5;
        assert_eq!(scale_at(window(100, 100), &[laptop(), dense]), 1.0);
        assert_eq!(scale_at(window(2500, 100), &[laptop(), dense]), 1.5);
        assert_eq!(scale_at(window(0, 0), &[]), 1.0);
    }

    #[test]
    fn without_a_screen_nothing_moves() {
        assert_eq!(place_for(window(5, 6), Some((7, 8)), &[]), (5, 6));
        assert_eq!(dock_screen(None, window(5, 6), &[]), None);
    }

    #[test]
    fn the_dock_goes_home_or_to_the_nearest_screen() {
        let (home, now) = (Some(external().bounds), window(1960, 8));
        let both = [laptop(), external()];
        assert_eq!(dock_screen(home, now, &both), Some(external()));
        // Unplugged; and back, with the dock waiting on the laptop.
        assert_eq!(dock_screen(home, now, &[laptop()]), Some(laptop()));
        assert_eq!(
            dock_screen(home, window(8, 8), &both),
            Some(external()),
            "back where the user had it"
        );
        // The same screen at another resolution.
        let resized = screen(1920, 0, 1920, 1080);
        assert_eq!(
            dock_screen(home, window(8, 8), &[laptop(), resized]),
            Some(resized)
        );
        // Never told where: the nearest.
        assert_eq!(dock_screen(None, window(3000, 9), &both), Some(external()));
    }
}
