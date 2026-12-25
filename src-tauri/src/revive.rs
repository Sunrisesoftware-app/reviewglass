//! A page whose WebView2 process died is brought back.
//!
//! The pages run in processes of their own. When a page's render process crashes or is
//! killed (out of memory, a graphics driver, a cleanup tool) its window stays on
//! screen, blank, for good: wry subscribes to nothing that would say so, and in an app
//! that runs for days the dock could be a dead rectangle until the next start. Every
//! webview's `ProcessFailed` is subscribed to here:
//!
//! - the page's render process ended: the page is loaded again after a moment;
//! - it has not answered for `HUNG_FOR` (WebView2 repeats the event every few seconds
//!   while it does not): loaded again too;
//! - the browser process, which every page shares, ended: all the webviews are closed
//!   with it and no reload can bring them back. The app starts itself again, with the
//!   strip in its corner and the glass hidden, as at every start, or says that it will
//!   not;
//! - any other process (the GPU's, a utility's): WebView2 starts it again by itself. A
//!   line, nothing more.
//!
//! No loop: a page is reloaded at most `RELOADS_MAX` times a minute and then left, and
//! the app restarts itself at most `RESTARTS_MAX` times in `RESTARTS_IN`. The restarts
//! are counted in a file, since the count must outlive the process. Every failure and
//! every step is a `webview` line in the stall log.
//!
//! What a page shows after a reload comes from the core, as at its first load: its
//! state command answers with what is so now (the drawer open, the glass shown, the
//! mode). Two things reach the pages as events alone (the finder's layout, the
//! see-through); the rider sends them again when `resends` moves.
//! What only the page knew is put right by `glass::before_reload`, and the last frame is
//! kept for it by `Engine::recycle`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use tauri::{AppHandle, Manager, WebviewWindow};

/// Between a page's death and its reload: WebView2 is still tidying up, and the other
/// pages' events about the same process arrive.
const SETTLE: Duration = Duration::from_millis(500);
/// A page is reloaded at most this often in `RELOADS_IN`; then it is left as it is.
const RELOADS_MAX: usize = 3;
const RELOADS_IN: Duration = Duration::from_secs(60);
/// A page that has not answered for this long is loaded again.
const HUNG_FOR: Duration = Duration::from_secs(10);
/// "Not answering" events further apart than this are separate hangs.
const HUNG_GAP: Duration = Duration::from_secs(30);
/// Before the app restarts itself. Windows ending the session, and the Start Menu's Stop
/// ReviewGlass, end the web processes too, a moment before the app itself.
const RESTART_WAIT: Duration = Duration::from_secs(2);
/// The app restarts itself at most this often in `RESTARTS_IN`: a browser process that
/// keeps dying would take it round for ever.
const RESTARTS_MAX: usize = 3;
const RESTARTS_IN: Duration = Duration::from_secs(30 * 60);
/// When the rider repeats the pages' events after a reload, each after the one before:
/// the page listens from some moment after its load, which nothing announces.
const RESEND_AFTER: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

/// Which of a webview's processes failed, as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    PageEnded,
    PageHung,
    BrowserEnded,
    Other,
}

/// What is done about a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Reload,
    /// Reloaded too often already: left as it is, said once.
    GiveUp,
    /// Nothing now (a reload is on its way, a hang is young, WebView2 sees to it).
    Leave,
}

/// One page's failures.
#[derive(Default)]
struct Page {
    reloads: Vec<Instant>,
    /// A reload is on its way.
    pending: bool,
    /// The first and the last event of the hang going on.
    hung: Option<(Instant, Instant)>,
    given_up: bool,
}

impl Page {
    fn failed(&mut self, what: Failure, now: Instant) -> Act {
        let dead = match what {
            Failure::PageEnded => true,
            Failure::PageHung => {
                let since = match self.hung {
                    Some((first, last)) if now.duration_since(last) < HUNG_GAP => first,
                    _ => now,
                };
                self.hung = Some((since, now));
                now.duration_since(since) >= HUNG_FOR
            }
            Failure::BrowserEnded | Failure::Other => false,
        };
        if !dead || self.pending {
            return Act::Leave;
        }
        self.reloads.retain(|t| now.duration_since(*t) < RELOADS_IN);
        if self.reloads.len() >= RELOADS_MAX {
            let said = std::mem::replace(&mut self.given_up, true);
            return if said { Act::Leave } else { Act::GiveUp };
        }
        self.reloads.push(now);
        self.pending = true;
        self.hung = None;
        self.given_up = false;
        Act::Reload
    }
}

static PAGES: Mutex<Option<HashMap<String, Page>>> = Mutex::new(None);
static RESENDS: AtomicU64 = AtomicU64::new(0);
static WATCHED: AtomicUsize = AtomicUsize::new(0);
static BROWSER_ENDED: AtomicBool = AtomicBool::new(false);

/// Moves when the pages' events are to be sent again (a page was reloaded).
pub fn resends() -> u64 {
    RESENDS.load(Ordering::Relaxed)
}

/// Watch the windows of tauri.conf.json. Call from `setup`, on the main thread.
pub fn watch_all(app: &AppHandle) {
    let windows = app.webview_windows();
    for w in windows.values() {
        watch(w);
    }
    crate::stall::note(
        "webview",
        format!(
            "watching={} of={}",
            WATCHED.load(Ordering::Relaxed),
            windows.len()
        ),
    );
}

/// Subscribe to a webview's `ProcessFailed`, for as long as it lives.
#[cfg(windows)]
pub fn watch(window: &WebviewWindow) {
    use webview2_com::ProcessFailedEventHandler;

    let app = window.app_handle().clone();
    let label = window.label().to_string();
    let asked = window.with_webview(move |pw| {
        let on_failed = {
            let label = label.clone();
            ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let (what, facts) = args.map_or((Failure::Other, String::new()), |a| read(&a));
                failed(&app, &label, what, &facts);
                Ok(())
            }))
        };
        let mut token = 0i64;
        // SAFETY: COM calls on the webview's own (main) thread, with interfaces WebView2
        // handed out; WebView2 holds the handler from here on.
        let added = unsafe {
            pw.controller()
                .CoreWebView2()
                .and_then(|core| core.add_ProcessFailed(&on_failed, &mut token))
        };
        match added {
            Ok(()) => {
                WATCHED.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => crate::stall::note(
                "webview",
                format!("page={label} not watched: {}", e.message()),
            ),
        }
    });
    if let Err(e) = asked {
        crate::stall::note(
            "webview",
            format!("page={} not watched: {e}", window.label()),
        );
    }
}

#[cfg(not(windows))]
pub fn watch(_window: &WebviewWindow) {}

/// Which process failed, and the figures for the log.
#[cfg(windows)]
fn read(
    args: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ProcessFailedEventArgs,
) -> (Failure, String) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2ProcessFailedEventArgs2, COREWEBVIEW2_PROCESS_FAILED_KIND,
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED as BROWSER_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED as RENDER_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE as RENDER_UNRESPONSIVE,
        COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED as UNKNOWN_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_REASON,
    };
    use windows::core::Interface;

    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND(UNKNOWN_EXITED.0);
    let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON(-1);
    let mut exit = 0i32;
    // SAFETY: getters of the event's own arguments, filling plain integers; the second
    // interface is missing on an old runtime, and the figures with it.
    unsafe {
        let _ = args.ProcessFailedKind(&mut kind);
        if let Ok(more) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
            let _ = more.Reason(&mut reason);
            let _ = more.ExitCode(&mut exit);
        }
    }
    let what = match kind {
        BROWSER_EXITED => Failure::BrowserEnded,
        RENDER_EXITED => Failure::PageEnded,
        RENDER_UNRESPONSIVE => Failure::PageHung,
        _ => Failure::Other,
    };
    (
        what,
        format!("kind={} reason={} exit={exit:#x}", kind.0, reason.0),
    )
}

/// A webview reported a failed process. On the main thread, inside WebView2's event: what
/// is done about it is done later, off it.
fn failed(app: &AppHandle, label: &str, what: Failure, facts: &str) {
    if crate::shutting_down() {
        return;
    }
    if what == Failure::BrowserEnded {
        // Every webview reports it; it is one event.
        if !BROWSER_ENDED.swap(true, Ordering::Relaxed) {
            crate::stall::note("webview", format!("browser process ended {facts}"));
            tauri::async_runtime::spawn(restart(app.clone()));
        }
        return;
    }
    let act = PAGES
        .lock()
        .get_or_insert_default()
        .entry(label.to_string())
        .or_default()
        .failed(what, Instant::now());
    let next = match act {
        Act::Reload => "reloading",
        Act::GiveUp => "left as it is: reloaded too often",
        Act::Leave => "nothing done",
    };
    crate::stall::note("webview", format!("page={label} {facts} -> {next}"));
    if act == Act::Reload {
        tauri::async_runtime::spawn(reload(app.clone(), label.to_string()));
    }
}

async fn reload(app: AppHandle, label: String) {
    tokio::time::sleep(SETTLE).await;
    if crate::shutting_down() {
        return;
    }
    if label == crate::glass::GLASS_LABEL {
        crate::glass::before_reload(&app);
    }
    // A window closed meanwhile (the diff window) needs nothing.
    let asked = app.get_webview_window(&label).map(|w| w.reload());
    if let Some(p) = PAGES.lock().as_mut().and_then(|m| m.get_mut(&label)) {
        p.pending = false;
    }
    if let Some(Err(e)) = asked {
        crate::stall::note("webview", format!("page={label} reload failed: {e}"));
        return;
    }
    for wait in RESEND_AFTER {
        tokio::time::sleep(wait).await;
        RESENDS.fetch_add(1, Ordering::Relaxed);
    }
}

async fn restart(app: AppHandle) {
    tokio::time::sleep(RESTART_WAIT).await;
    if crate::shutting_down() || session_ending() {
        return;
    }
    match spend_restart(restarts_path().as_deref(), now_ms()) {
        Ok(n) => {
            crate::stall::note(
                "webview",
                format!("restarting ReviewGlass ({n} of {RESTARTS_MAX})"),
            );
            app.request_restart();
        }
        Err(why) => {
            crate::stall::note("webview", format!("not restarting: {why}"));
            say_stopped(&app);
        }
    }
}

/// The windows are dead and stay so. The tray and Windows' own notifications need no
/// webview, so they can still say it, and what to do: a start alone would only bring this
/// copy forward, so it is quit first.
fn say_stopped(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id("reviewglass") {
        // At most 127 characters: Windows cuts a longer one.
        let _ = tray.set_tooltip(Some(
            "ReviewGlass's windows have stopped. Right-click, Quit ReviewGlass, then start it again.",
        ));
    }
    crate::panel::toast(
        app,
        "ReviewGlass's windows have stopped",
        "Right-click its tray icon and choose Quit ReviewGlass, then start it again from the Start Menu.",
    );
}

/// The times of the app's own restarts, epoch milliseconds. Beside the stall log, never
/// under AppData (adr.rg.019).
fn restarts_path() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".reviewglass").join("restarts.json"))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The recorded restarts that count at `now`. One from the future (the clock was set
/// back) does not: it could hold the budget for as long as the clock was wrong.
fn recent(now: u64, recorded: &[u64]) -> Vec<u64> {
    let counts = |t: &u64| {
        now.checked_sub(*t)
            .is_some_and(|age| age < RESTARTS_IN.as_millis() as u64)
    };
    recorded.iter().copied().filter(counts).collect()
}

/// Whether the budget has a restart left at `now`; if so, the record with it added.
fn with_restart(now: u64, recorded: &[u64]) -> Option<Vec<u64>> {
    let mut times = recent(now, recorded);
    (times.len() < RESTARTS_MAX).then(|| {
        times.push(now);
        times
    })
}

/// Take one restart from the budget: how many it makes, or why there is none. A restart
/// that cannot be recorded is not made, because nothing would stop the next.
fn spend_restart(path: Option<&Path>, now: u64) -> Result<usize, String> {
    let path = path.ok_or("no profile folder to count restarts in")?;
    let times = with_restart(now, &read_restarts(path)).ok_or_else(|| {
        format!(
            "restarted {RESTARTS_MAX} times in {} min already",
            RESTARTS_IN.as_secs() / 60
        )
    })?;
    let bytes = serde_json::to_vec(&times).map_err(|e| e.to_string())?;
    crate::spool::write_atomic(path, &bytes)
        .map_err(|e| format!("the restart could not be recorded: {e}"))?;
    Ok(times.len())
}

/// Missing or corrupt, the record is empty; an entry that is no time is passed over.
fn read_restarts(path: &Path) -> Vec<u64> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<serde_json::Value>>(&b).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(serde_json::Value::as_u64)
        .collect()
}

/// Windows is ending the session: nothing is started again.
fn session_ending() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
        // SAFETY: a plain state query.
        unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// A page's death followed by its reload having gone out.
    fn dies(p: &mut Page, now: Instant) -> Act {
        let act = p.failed(Failure::PageEnded, now);
        p.pending = false;
        act
    }

    #[test]
    fn a_page_that_keeps_dying_is_left_after_three_reloads_in_a_minute() {
        let (mut p, t) = (Page::default(), Instant::now());
        for i in 0..3 {
            assert_eq!(dies(&mut p, t + s(i * 5)), Act::Reload);
        }
        assert_eq!(dies(&mut p, t + s(20)), Act::GiveUp);
        assert_eq!(dies(&mut p, t + s(25)), Act::Leave, "said once");
        // The oldest reload is a minute old: one more is due.
        assert_eq!(dies(&mut p, t + s(61)), Act::Reload);
        assert_eq!(dies(&mut p, t + s(62)), Act::GiveUp);
    }

    #[test]
    fn deaths_far_apart_are_always_answered() {
        let (mut p, t) = (Page::default(), Instant::now());
        for i in 0..20 {
            assert_eq!(dies(&mut p, t + s(i * 3600)), Act::Reload);
        }
    }

    #[test]
    fn a_second_event_about_the_same_death_reloads_nothing() {
        let (mut p, t) = (Page::default(), Instant::now());
        assert_eq!(p.failed(Failure::PageEnded, t), Act::Reload);
        assert_eq!(p.failed(Failure::PageEnded, t), Act::Leave);
        assert_eq!(p.failed(Failure::PageHung, t + s(1)), Act::Leave);
        assert_eq!(p.reloads.len(), 1);
    }

    #[test]
    fn a_page_is_reloaded_for_a_lasting_hang_not_for_a_short_one() {
        let (mut p, t) = (Page::default(), Instant::now());
        assert_eq!(p.failed(Failure::PageHung, t), Act::Leave);
        assert_eq!(p.failed(Failure::PageHung, t + s(5)), Act::Leave);
        // It answered again; another short hang much later starts its own count.
        assert_eq!(p.failed(Failure::PageHung, t + s(600)), Act::Leave);
        assert_eq!(p.failed(Failure::PageHung, t + s(605)), Act::Leave);
        assert_eq!(p.failed(Failure::PageHung, t + s(610)), Act::Reload);
    }

    #[test]
    fn webview2s_own_helpers_are_left_to_webview2() {
        let (mut p, t) = (Page::default(), Instant::now());
        assert_eq!(p.failed(Failure::Other, t), Act::Leave);
        assert!(p.reloads.is_empty());
    }

    const MIN: u64 = 60_000;
    const NOW: u64 = 1_800_000_000_000;

    #[test]
    fn a_fourth_restart_in_half_an_hour_is_refused() {
        let mut recorded = Vec::new();
        for i in 0..3 {
            recorded = with_restart(NOW + i * 5 * MIN, &recorded).expect("in budget");
        }
        assert_eq!(recorded, [NOW, NOW + 5 * MIN, NOW + 10 * MIN]);
        assert_eq!(with_restart(NOW + 15 * MIN, &recorded), None);
        assert_eq!(with_restart(NOW + 30 * MIN - 1, &recorded), None);
        // The first is half an hour old: it is forgotten, and one more is due.
        assert_eq!(
            with_restart(NOW + 30 * MIN, &recorded),
            Some(vec![NOW + 5 * MIN, NOW + 10 * MIN, NOW + 30 * MIN])
        );
    }

    #[test]
    fn restarts_far_apart_or_from_the_future_do_not_count() {
        let recorded = [NOW - 300 * MIN, NOW - 90 * MIN, NOW - 31 * MIN];
        assert_eq!(with_restart(NOW, &recorded), Some(vec![NOW]));
        assert_eq!(with_restart(NOW, &[NOW + MIN; 3]), Some(vec![NOW]));
    }

    #[test]
    fn the_restart_budget_outlives_the_process_and_a_corrupt_record() {
        let d = std::env::temp_dir().join(format!("reviewglass-restarts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("restarts.json");
        // The folder and the file are made by the first restart.
        assert_eq!(spend_restart(Some(&f), NOW), Ok(1));
        assert_eq!(spend_restart(Some(&f), NOW + 1), Ok(2));
        assert_eq!(spend_restart(Some(&f), NOW + 2), Ok(3));
        assert!(spend_restart(Some(&f), NOW + 3).is_err());
        assert_eq!(read_restarts(&f), [NOW, NOW + 1, NOW + 2]);
        for corrupt in ["", "{not json", r#"{"a":1}"#] {
            std::fs::write(&f, corrupt).unwrap();
            assert_eq!(spend_restart(Some(&f), NOW), Ok(1), "{corrupt:?}");
        }
        std::fs::write(&f, format!(r#"["x", null, -4, {NOW}]"#)).unwrap();
        assert_eq!(read_restarts(&f), [NOW]);
        // Nowhere to count: no restart.
        assert!(spend_restart(None, NOW).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
