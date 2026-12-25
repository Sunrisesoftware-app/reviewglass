//! Follow chooses the session (adr.rg.022): while the glass is shown in Follow, the
//! Code pane under the cursor is identified through UI Automation, by the title on its
//! header row, and the session with that title becomes the choice that filters the
//! Diff tab. The Diff tab follows the eye.
//!
//! What is read, and nothing more: the element under the cursor and its ancestors up
//! to the enclosing Code pane (class name and bounding rectangle), and the names of
//! elements at a few points on that pane's header row until one is named
//! "<title>, rename session". Nothing below the header row is read; nothing is written
//! into the desktop app; nothing is kept but the current pane's rectangle and title.
//!
//! A session the desktop app has opened in a window of its own has no pane and no
//! header button: there the window's page is named with the session's title, and that
//! name is the title. Only a window of the desktop app's own process counts, so a
//! browser tab of the same name never does.
//!
//! A read happens only when the cursor leaves the pane it was last found in (or its
//! window changes), plus a re-check every few seconds; between reads the loop costs a
//! cursor query and a rectangle test. Never in Lens or Still, never while the glass is
//! hidden, never with the switch off — and not while a click has locked the glass to a
//! pane (adr.rg.026): then the locked pane's session is the choice (`announce`), and
//! the cursor wandering over another pane changes nothing.

use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::capture::{cursor_pos, Engine, Mode};
use crate::config::Store;
use crate::panel::PanelState;

/// Event to the dock when the pane under Follow names another session.
pub const EVENT: &str = "follow:session";
/// How often the loop looks at the cursor.
const POLL: Duration = Duration::from_millis(300);
/// A pane that still holds the cursor is read again after this: a session renamed, or
/// panes resized under a still cursor.
const RECHECK: Duration = Duration::from_secs(4);
/// The header button's name ends with this; the title is what comes before it.
const RENAME_SUFFIX: &str = ", rename session";
/// The class token the desktop app gives each Code pane.
const PANE_CLASS: &str = "dframe-pane";
/// The page name of the desktop app's main window, which holds panes, not one session.
const MAIN_WINDOW_PAGE: &str = "Claude";
/// The main window's page name since the app named its active session there (read
/// 30.9.2026: "<session title> - Claude Code"). A session in a window of its own is
/// named by its title alone.
const MAIN_WINDOW_PAGE_SUFFIX: &str = " - Claude Code";
/// The desktop app's executable.
const CLAUDE_EXE: &str = "claude.exe";
/// Ancestors walked from the element under the cursor before giving up.
const MAX_DEPTH: usize = 40;
/// The header row: the pane's top this many pixels. Its button sat 13–37 px under the
/// pane's top on 27.9.2026.
const HEADER_BAND: i32 = 48;
/// Elements visited looking for the header's button through the tree before giving up.
const HEADER_WALK_MAX: usize = 200;
/// A point that is not in a Code pane (the sidebar, another app) is not asked again
/// until the cursor has moved this far from it, or `MISS_HOLD` has passed: outside the
/// panes the loop would otherwise read every poll.
const MISS_RADIUS: i32 = 40;
const MISS_HOLD: Duration = Duration::from_millis(1500);

/// What Follow last saw: the title on the pane's header, and the session it matched.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FollowSaw {
    pub title: String,
    /// The matched session; `None` when no session in the table has this title.
    pub session_id: Option<String>,
    /// The session's name as the table shows it, when matched.
    pub name: Option<String>,
    /// The matched session is in the live table. A session found only by its title in
    /// the transcripts of the last days (adr.rg.031) is not: it waits on a timer, or
    /// has ended, and its pane is still on the screen.
    pub live: bool,
}

/// The loop's state, for the page: the last sighting and how the reads went.
#[derive(Default)]
pub struct FollowSessionState {
    inner: Mutex<Status>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Status {
    /// The switch (config `glass.follow_session`).
    pub on: bool,
    /// Follow is running now: the glass is shown, in Follow, not held.
    pub active: bool,
    pub saw: Option<FollowSaw>,
    /// UI Automation reads made since start, and the last one's duration: the cost the
    /// decision says is measured.
    pub reads: u64,
    pub last_read_ms: Option<f64>,
    /// Why no read is possible, when UI Automation itself could not be started.
    pub unavailable: Option<String>,
}

impl FollowSessionState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// The title on a pane header button's name: what comes before ", rename session".
pub fn title_from_name(name: &str) -> Option<&str> {
    let t = name.strip_suffix(RENAME_SUFFIX)?.trim();
    (!t.is_empty()).then_some(t)
}

/// The session title a page's name gives, for a session in a window of its own: the
/// name itself, unless it is empty or the main window's - "Claude", or the active
/// session's title with " - Claude Code" after it. Taking the main window's page for a
/// session's own window locked the glass to the whole window at a click in the sidebar
/// (the owner's report of 30.9.2026: the glass spread over the whole screen).
pub fn title_from_page(name: &str) -> Option<&str> {
    let t = name.trim();
    (!t.is_empty() && t != MAIN_WINDOW_PAGE && !t.ends_with(MAIN_WINDOW_PAGE_SUFFIX)).then_some(t)
}

/// Whether a process image is the desktop app's: its file name is claude.exe.
pub fn is_claude_image(path: &str) -> bool {
    path.rsplit(['\\', '/'])
        .next()
        .is_some_and(|f| f.eq_ignore_ascii_case(CLAUDE_EXE))
}

/// Whether an element's class names a Code pane: one of its space-separated tokens is
/// exactly the pane class.
/// The conversation's scroll area in a session's page (adr.rg.036), by its class.
pub fn is_scroll_area(class: &str) -> bool {
    let tokens: Vec<&str> = class.split_whitespace().collect();
    ["overflow-y-auto", "[contain:strict]"]
        .iter()
        .all(|m| tokens.contains(m))
}

/// The message column as a frame: the messages' span clamped to the page, from the
/// page's top to its bottom; `None` when it is (nearly) the page's own width.
pub fn column_frame(
    (l, r): (i32, i32),
    (pl, pt, pr, pb): (i32, i32, i32, i32),
) -> Option<(i32, i32, i32, i32)> {
    const SLACK: i32 = 40;
    let (l, r) = (l.max(pl), r.min(pr));
    (r > l && (pr - pl) - (r - l) > SLACK).then_some((l, pt, r, pb))
}

pub fn is_pane_class(class: &str) -> bool {
    class.split_whitespace().any(|t| t == PANE_CLASS)
}

/// Points on a pane's header row, most likely first: the header's button sat 24 px
/// under the pane's top and 30 % in from its left on 20.9.2026. Every point is inside
/// the pane, at most 40 px from its top: nothing below the header row is ever asked.
pub fn header_points(left: i32, top: i32, right: i32, bottom: i32) -> Vec<(i32, i32)> {
    let w = (right - left).max(0);
    let mut out = Vec::new();
    for dy in [24, 16, 32, 40] {
        let y = top + dy;
        if y >= bottom {
            continue;
        }
        for fx in [0.30, 0.20, 0.45, 0.10, 0.60] {
            out.push((left + (w as f64 * fx) as i32, y));
        }
    }
    out
}

/// The session with this title: an exact match first, then one that differs only in
/// case. Titles are the transcript's `custom-title`, the same text the header shows.
pub fn match_title(title: &str, sessions: &[(String, Option<String>)]) -> Option<(String, String)> {
    let named = sessions
        .iter()
        .filter_map(|(id, n)| n.as_deref().map(|n| (id, n)));
    let exact = named.clone().find(|(_, n)| n.trim() == title);
    exact
        .or_else(|| {
            named
                .clone()
                .find(|(_, n)| n.trim().eq_ignore_ascii_case(title))
        })
        .map(|(id, n)| (id.clone(), n.to_string()))
}

/// Where the last read found no pane.
#[derive(Clone, Copy, Debug)]
struct Miss {
    at: (i32, i32),
    root: isize,
    when: Instant,
}

impl Miss {
    /// Still too close, in time and place, to the point that found nothing.
    fn holds(&self, (x, y): (i32, i32), root: isize, now: Instant) -> bool {
        root == self.root
            && (x - self.at.0).abs() <= MISS_RADIUS
            && (y - self.at.1).abs() <= MISS_RADIUS
            && now.duration_since(self.when) < MISS_HOLD
    }
}

/// The pane the cursor was last found in.
#[derive(Clone, Debug)]
struct Known {
    rect: (i32, i32, i32, i32),
    root: isize,
    at: Instant,
}

impl Known {
    /// No read is needed: the cursor is still in this pane's rectangle, over the same
    /// window, and the re-check is not due.
    fn holds(&self, (x, y): (i32, i32), root: isize, now: Instant) -> bool {
        let (l, t, r, b) = self.rect;
        root == self.root
            && x >= l
            && x < r
            && y >= t
            && y < b
            && now.duration_since(self.at) < RECHECK
    }
}

#[cfg(windows)]
pub(crate) mod uia {
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use parking_lot::Mutex;
    use windows::core::{Interface, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, POINT};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker,
        UIA_DocumentControlTypeId,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT,
    };

    use super::{
        column_frame, header_points, is_claude_image, is_pane_class, is_scroll_area,
        title_from_name, title_from_page, HEADER_BAND, HEADER_WALK_MAX, MAX_DEPTH,
    };

    /// A UI Automation client, on the thread that made it.
    pub struct Reader {
        uia: IUIAutomation,
        walker: IUIAutomationTreeWalker,
        /// The raw view: a pane's neighbours are its siblings there (the pane host, and
        /// the resize handles between panes, appear in it only).
        raw: IUIAutomationTreeWalker,
    }

    impl Reader {
        pub fn new() -> Result<Self, String> {
            // SAFETY: COM is initialised once on this thread (a thread of its own) for
            // the multithreaded apartment, which a UI Automation client may use; the
            // instance and the walker are used only on this thread.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED)
                    .ok()
                    .map_err(|e| format!("COM could not start: {e}"))?;
                let uia: IUIAutomation =
                    CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| format!("UI Automation is not available: {e}"))?;
                let walker = uia
                    .ControlViewWalker()
                    .map_err(|e| format!("UI Automation has no tree walker: {e}"))?;
                let raw = uia
                    .RawViewWalker()
                    .map_err(|e| format!("UI Automation has no tree walker: {e}"))?;
                Ok(Self { uia, walker, raw })
            }
        }

        pub fn at(&self, x: i32, y: i32) -> Option<IUIAutomationElement> {
            // SAFETY: a read-only query of the element at a screen point.
            unsafe { self.uia.ElementFromPoint(POINT { x, y }).ok() }
        }

        /// The session under (x, y): the rectangle it holds (left, top, right, bottom)
        /// and its title. In the main window, the Code pane and the title on its header
        /// row; in a session's own window, the page and its name. `None` when the point
        /// is in neither, or the header names no session.
        pub fn pane_at(&self, x: i32, y: i32) -> Option<((i32, i32, i32, i32), String)> {
            let mut el = self.at(x, y)?;
            let mut rect = None;
            let mut page = None;
            for _ in 0..MAX_DEPTH {
                // SAFETY: read-only properties of an element this thread holds.
                let class = unsafe { el.CurrentClassName() }.ok()?.to_string();
                if is_pane_class(&class) {
                    let r = unsafe { el.CurrentBoundingRectangle() }.ok()?;
                    rect = Some((r.left, r.top, r.right, r.bottom));
                    break;
                }
                // SAFETY: as above.
                if unsafe { el.CurrentControlType() }.ok() == Some(UIA_DocumentControlTypeId) {
                    let name = unsafe { el.CurrentName() }.ok()?.to_string();
                    if let Some(t) = title_from_page(&name) {
                        let r = unsafe { el.CurrentBoundingRectangle() }.ok()?;
                        page = Some(((r.left, r.top, r.right, r.bottom), t.to_string()));
                    }
                    // The page is the top of the web content: no pane above it.
                    break;
                }
                el = unsafe { self.walker.GetParentElement(&el) }.ok()?;
                if el.as_raw().is_null() {
                    return None;
                }
            }
            let Some((l, t, r, b)) = rect else {
                return page.filter(|((l, t, r, b), _)| r > l && b > t);
            };
            if r <= l || b <= t {
                return None;
            }
            self.header_title((l, t, r, b))
                .map(|title| ((l, t, r, b), title))
        }

        /// The session title on a pane's header row: the names of elements at a few
        /// points on it, until one is "<title>, rename session". Nothing below the
        /// header row is asked.
        pub fn header_title(&self, (l, t, r, b): (i32, i32, i32, i32)) -> Option<String> {
            for (px, py) in header_points(l, t, r, b) {
                let Some(e) = self.at(px, py) else {
                    continue;
                };
                // SAFETY: a read-only property of an element this thread holds.
                let Ok(name) = (unsafe { e.CurrentName() }) else {
                    continue;
                };
                if let Some(title) = title_from_name(&name.to_string()) {
                    return Some(title.to_string());
                }
            }
            None
        }

        /// What a click at (x, y) locks the glass to (adr.rg.026): the Code pane there,
        /// or the page of a session in a window of its own — the element itself, so its
        /// rectangle can be read again as the window moves, with its rectangle now and
        /// the session's title when one is found. `None` anywhere else in the app (the
        /// sidebar, a resize handle between panes, the main window's page).
        pub fn lock_at(&self, x: i32, y: i32) -> Option<Locked> {
            let mut el = self.at(x, y)?;
            for _ in 0..MAX_DEPTH {
                // SAFETY: read-only properties of an element this thread holds.
                let class = unsafe { el.CurrentClassName() }.ok()?.to_string();
                if is_pane_class(&class) {
                    let rect = rect_of(&el)?;
                    let title = self
                        .header_title(rect)
                        .or_else(|| self.header_title_in_tree(&el, rect));
                    return Some(Locked {
                        element: el,
                        rect,
                        title,
                        own_window: false,
                        column: None,
                    });
                }
                // SAFETY: as above.
                if unsafe { el.CurrentControlType() }.ok() == Some(UIA_DocumentControlTypeId) {
                    let name = unsafe { el.CurrentName() }.ok()?.to_string();
                    let title = title_from_page(&name)?.to_string();
                    let page = rect_of(&el)?;
                    // A session window is read by its message column (adr.rg.036).
                    let column = self.conversation_in(&el, page);
                    let rect = column
                        .as_ref()
                        .and_then(|c| self.column_rect(c, page))
                        .unwrap_or(page);
                    return Some(Locked {
                        element: el,
                        rect,
                        title: Some(title),
                        own_window: true,
                        column,
                    });
                }
                el = unsafe { self.walker.GetParentElement(&el) }.ok()?;
                if el.as_raw().is_null() {
                    return None;
                }
            }
            None
        }
    }

    impl Reader {
        /// The session title on a pane's header row, read through the tree rather than
        /// by points — for a header that lies under the glass (adr.rg.027). Only
        /// elements within the header row (the pane's top 48 px) are named; a subtree
        /// that starts below it is never entered.
        pub fn header_title_in_tree(
            &self,
            pane: &IUIAutomationElement,
            (_, top, _, _): (i32, i32, i32, i32),
        ) -> Option<String> {
            let band = top + HEADER_BAND;
            let mut queue = std::collections::VecDeque::from([pane.clone()]);
            let mut visited = 0;
            while let Some(el) = queue.pop_front() {
                // SAFETY: tree navigation and read-only properties of elements this
                // thread holds.
                let mut child = unsafe { self.raw.GetFirstChildElement(&el) }.ok();
                while let Some(c) = child.take().filter(|c| !c.as_raw().is_null()) {
                    visited += 1;
                    if visited > HEADER_WALK_MAX {
                        return None;
                    }
                    let next = unsafe { self.raw.GetNextSiblingElement(&c) }.ok();
                    let Some((_, t, _, b)) = rect_of(&c) else {
                        child = next;
                        continue;
                    };
                    if t < band {
                        if b <= band {
                            let name = unsafe { c.CurrentName() }.ok().map(|n| n.to_string());
                            if let Some(title) = name.as_deref().and_then(title_from_name) {
                                return Some(title.to_string());
                            }
                        }
                        queue.push_back(c);
                    }
                    child = next;
                }
            }
            None
        }

        /// The Code pane beside `pane`: the next one to the right (`forward`) or to
        /// the left, found among its siblings in the raw view — the resize handles
        /// between panes are skipped. Not by a point beside it: the glass may be lying
        /// there (adr.rg.027). `None` at the end of the row, and for a session's own
        /// window, which has no neighbours.
        pub fn neighbour(
            &self,
            pane: &IUIAutomationElement,
            forward: bool,
        ) -> Option<IUIAutomationElement> {
            let mut el = pane.clone();
            for _ in 0..16 {
                // SAFETY: tree navigation from an element this thread holds.
                el = unsafe {
                    if forward {
                        self.raw.GetNextSiblingElement(&el)
                    } else {
                        self.raw.GetPreviousSiblingElement(&el)
                    }
                }
                .ok()?;
                if el.as_raw().is_null() {
                    return None;
                }
                // SAFETY: a read-only property of an element this thread holds.
                let class = unsafe { el.CurrentClassName() }.ok()?.to_string();
                if is_pane_class(&class) {
                    return Some(el);
                }
            }
            None
        }
    }

    /// A pane (or a session's own page) the glass is locked to.
    pub struct Locked {
        pub element: IUIAutomationElement,
        /// (left, top, right, bottom) when read.
        pub rect: (i32, i32, i32, i32),
        pub title: Option<String>,
        /// A session in a window of its own: the page is the frame.
        pub own_window: bool,
        /// In a session's own window, its conversation's scroll area: the message
        /// column is read from it at every reread (adr.rg.036).
        pub column: Option<IUIAutomationElement>,
    }

    /// Elements looked at to find the conversation, and messages looked at for the
    /// column.
    const CONVERSATION_WALK_MAX: usize = 400;
    const MESSAGES_MAX: usize = 60;
    /// Children of the scroll area looked at to find the list among them: a few in every
    /// layout seen. A layout that puts the messages there directly must not cost one
    /// cross-process read per message at every reread.
    const AREA_CHILDREN_MAX: usize = 60;

    impl Reader {
        /// The conversation's scroll area in a session's page: the widest element whose
        /// class marks it as the scrolling, contained message area. Walked breadth
        /// first, a bounded number of elements, never below one outside the page.
        pub fn conversation_in(
            &self,
            page: &IUIAutomationElement,
            (pl, _, pr, _): (i32, i32, i32, i32),
        ) -> Option<IUIAutomationElement> {
            let mut best: Option<(i32, IUIAutomationElement)> = None;
            let mut queue = std::collections::VecDeque::from([page.clone()]);
            let mut visited = 0;
            while let Some(el) = queue.pop_front() {
                // SAFETY: tree navigation and read-only properties of elements this
                // thread holds.
                let mut child = unsafe { self.walker.GetFirstChildElement(&el) }.ok();
                while let Some(c) = child.take().filter(|c| !c.as_raw().is_null()) {
                    visited += 1;
                    if visited > CONVERSATION_WALK_MAX {
                        return best.map(|(_, e)| e);
                    }
                    let next = unsafe { self.walker.GetNextSiblingElement(&c) }.ok();
                    if let Some((l, _, r, _)) = rect_of(&c) {
                        if r > pl && l < pr {
                            let class = unsafe { c.CurrentClassName() }
                                .map(|b| b.to_string())
                                .unwrap_or_default();
                            if is_scroll_area(&class) {
                                if best.as_ref().is_none_or(|(w, _)| r - l > *w) {
                                    best = Some((r - l, c.clone()));
                                }
                            } else {
                                queue.push_back(c);
                            }
                        }
                    }
                    child = next;
                }
            }
            best.map(|(_, e)| e)
        }

        /// The message column in a session's page, as a frame: the horizontal span of
        /// the messages shown in the scroll area, from the page's top to its bottom.
        /// `None` when no message is shown, or the column is (nearly) the page.
        pub fn column_rect(
            &self,
            area: &IUIAutomationElement,
            page: (i32, i32, i32, i32),
        ) -> Option<(i32, i32, i32, i32)> {
            let (al, at, ar, ab) = rect_of(area)?;
            // The list: the child taller than the area it scrolls in; else the area.
            let mut list = None;
            // SAFETY: tree navigation and read-only properties of elements this thread
            // holds.
            let mut c = unsafe { self.walker.GetFirstChildElement(area) }.ok();
            for _ in 0..AREA_CHILDREN_MAX {
                let Some(e) = c.take().filter(|e| !e.as_raw().is_null()) else {
                    break;
                };
                if rect_of(&e).is_some_and(|(_, t, _, b)| b - t > ab - at) {
                    list = Some(e);
                    break;
                }
                c = unsafe { self.walker.GetNextSiblingElement(&e) }.ok();
            }
            let list = list.unwrap_or_else(|| area.clone());
            let mut span: Option<(i32, i32)> = None;
            let mut m = unsafe { self.walker.GetFirstChildElement(&list) }.ok();
            let mut seen = 0;
            while let Some(e) = m.take().filter(|e| !e.as_raw().is_null()) {
                seen += 1;
                if seen > MESSAGES_MAX {
                    break;
                }
                if let Some((l, t, r, b)) = rect_of(&e) {
                    if b > at && t < ab && r > al && l < ar {
                        span = Some(span.map_or((l, r), |(sl, sr)| (sl.min(l), sr.max(r))));
                    }
                }
                m = unsafe { self.walker.GetNextSiblingElement(&e) }.ok();
            }
            column_frame(span?, page)
        }
    }

    /// An element's rectangle now; `None` when it is gone or has no area (a pane
    /// closed, a window minimised).
    pub fn rect_of(el: &IUIAutomationElement) -> Option<(i32, i32, i32, i32)> {
        // SAFETY: a read-only property of an element this thread holds.
        let r = unsafe { el.CurrentBoundingRectangle() }.ok()?;
        (r.right > r.left && r.bottom > r.top).then_some((r.left, r.top, r.right, r.bottom))
    }

    /// A session window's page, whether its conversation area was found, and the
    /// column read from it (diagnostics).
    #[cfg(test)]
    pub type SessionColumn = ((i32, i32, i32, i32), bool, Option<(i32, i32, i32, i32)>);

    impl Reader {
        /// Diagnostics: a session window's page, by its top-level window handle (not by
        /// a point, so a window in front does not matter), whether its conversation area
        /// is found, and the column read from it. For the ignored live test only.
        #[cfg(test)]
        pub fn session_window_column(&self, hwnd: isize) -> Option<SessionColumn> {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::System::Variant::VARIANT;
            use windows::Win32::UI::Accessibility::{
                TreeScope_Descendants, UIA_ControlTypePropertyId,
            };
            // SAFETY: read-only queries of a window this test names.
            unsafe {
                let top = self.uia.ElementFromHandle(HWND(hwnd as _)).ok()?;
                let cond = self
                    .uia
                    .CreatePropertyCondition(
                        UIA_ControlTypePropertyId,
                        &VARIANT::from(UIA_DocumentControlTypeId.0),
                    )
                    .ok()?;
                let page_el = top.FindFirst(TreeScope_Descendants, &cond).ok()?;
                let page = rect_of(&page_el)?;
                let area = self.conversation_in(&page_el, page);
                let column = area.as_ref().and_then(|c| self.column_rect(c, page));
                Some((page, area.is_some(), column))
            }
        }

        /// Diagnostics: the chain of (control type id, class, name) from the element at
        /// (x, y) upwards, truncated. For the ignored live test only.
        #[cfg(test)]
        pub fn chain(&self, x: i32, y: i32, depth: usize) -> Vec<String> {
            let mut out = Vec::new();
            let Some(mut el) = self.at(x, y) else {
                return out;
            };
            for _ in 0..depth {
                // SAFETY: read-only properties of an element this thread holds.
                let (ct, class, name) = unsafe {
                    (
                        el.CurrentControlType().map(|c| c.0).unwrap_or(0),
                        el.CurrentClassName()
                            .map(|b| b.to_string())
                            .unwrap_or_default(),
                        el.CurrentName().map(|b| b.to_string()).unwrap_or_default(),
                    )
                };
                let cut = |s: &str, n: usize| s.chars().take(n).collect::<String>();
                let rect = rect_of(&el)
                    .map(|(l, t, r, b)| format!(" [{l},{t} {}x{}]", r - l, b - t))
                    .unwrap_or_default();
                out.push(format!(
                    "{ct}<{}>'{}'{rect}",
                    cut(&class, 60),
                    cut(&name, 40)
                ));
                match unsafe { self.walker.GetParentElement(&el) } {
                    Ok(p) if !p.as_raw().is_null() => el = p,
                    _ => break,
                }
            }
            out
        }
    }

    /// The top-level window under a point, and whose it is.
    #[derive(Clone, Copy, Debug)]
    pub struct Root {
        pub hwnd: isize,
        pub pid: u32,
        /// One of ReviewGlass's own windows (the glass, the dock).
        pub own: bool,
        /// A window of the desktop app's process: the only windows ever read.
        pub claude: bool,
    }

    /// How long an answer about a process id stands. Windows gives an ended process's id
    /// to a new one: over days of uptime a restarted Claude app could get an id
    /// remembered as another program's, and no click would lock to it again.
    const PID_ANSWER_STANDS: Duration = Duration::from_secs(30);

    /// The remembered answer for `pid`, while it stands.
    pub(super) fn remembered(
        map: &HashMap<u32, (bool, Instant)>,
        pid: u32,
        now: Instant,
    ) -> Option<bool> {
        map.get(&pid)
            .filter(|(_, at)| now.saturating_duration_since(*at) < PID_ANSWER_STANDS)
            .map(|(claude, _)| *claude)
    }

    /// Whether a process is the desktop app, by its image's file name; remembered per
    /// process id for a while, so a window check costs a query per process now and then.
    pub fn is_claude_pid(pid: u32) -> bool {
        static SEEN: Mutex<Option<HashMap<u32, (bool, Instant)>>> = Mutex::new(None);
        let mut seen = SEEN.lock();
        let map = seen.get_or_insert_with(HashMap::new);
        let now = Instant::now();
        if let Some(c) = remembered(map, pid, now) {
            return c;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: a limited query handle, closed before return; the buffer and its
        // length are valid for the call.
        let claude = unsafe {
            match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(h) => {
                    let ok = QueryFullProcessImageNameW(
                        h,
                        PROCESS_NAME_WIN32,
                        PWSTR(buf.as_mut_ptr()),
                        &mut len,
                    )
                    .is_ok();
                    let _ = CloseHandle(h);
                    ok && is_claude_image(&String::from_utf16_lossy(&buf[..len as usize]))
                }
                Err(_) => false,
            }
        };
        if map.len() > 256 {
            map.clear();
        }
        map.insert(pid, (claude, now));
        claude
    }

    pub fn root_at(x: i32, y: i32) -> Root {
        // SAFETY: plain window queries with a point and a handle they returned.
        let (hwnd, pid) = unsafe {
            let w = WindowFromPoint(POINT { x, y });
            let root = GetAncestor(w, GA_ROOT);
            let mut pid = 0u32;
            GetWindowThreadProcessId(root, Some(&mut pid));
            (root.0 as isize, pid)
        };
        let own = pid == std::process::id();
        Root {
            hwnd,
            pid,
            own,
            claude: !own && pid != 0 && is_claude_pid(pid),
        }
    }
}

/// Start the loop. Called once from setup.
pub fn spawn(app: AppHandle) {
    thread::Builder::new()
        .name("reviewglass-follow-session".into())
        .spawn(move || run(app))
        .expect("follow-session thread");
}

#[cfg(not(windows))]
fn run(_app: AppHandle) {}

#[cfg(windows)]
fn run(app: AppHandle) {
    let mut reader: Option<uia::Reader> = None;
    let mut known: Option<Known> = None;
    let mut missed: Option<Miss> = None;
    let mut told: Option<FollowSaw> = None;
    loop {
        if crate::shutting_down() {
            return;
        }
        thread::sleep(POLL);
        let on = app.state::<Store>().get().glass.follow_session;
        let engine = app.state::<Engine>();
        let active =
            on && engine.is_enabled() && engine.mode() == Mode::Follow && !engine.is_held();
        let state = app.state::<FollowSessionState>();
        {
            let mut s = state.inner.lock();
            s.on = on;
            s.active = active;
        }
        if !active {
            // Follow stopped: the next start chooses afresh, from the pane under it.
            known = None;
            missed = None;
            told = None;
            continue;
        }
        if engine.frame().is_some() {
            // A click locked the glass to a pane: that pane's session is the choice
            // (crate::frame announces it), wherever the cursor wanders.
            known = None;
            missed = None;
            told = None;
            continue;
        }
        let (x, y) = cursor_pos();
        let at = uia::root_at(x, y);
        if at.own {
            // Over the glass or the dock: Follow holds, and so does the choice.
            continue;
        }
        if !at.claude {
            // Another application: nothing is read, and the choice stays.
            known = None;
            continue;
        }
        let root = at.hwnd;
        let now = Instant::now();
        if known.as_ref().is_some_and(|k| k.holds((x, y), root, now))
            || missed.is_some_and(|m| m.holds((x, y), root, now))
        {
            continue;
        }
        if reader.is_none() {
            match uia::Reader::new() {
                Ok(r) => reader = Some(r),
                Err(e) => {
                    state.inner.lock().unavailable = Some(e);
                    thread::sleep(Duration::from_secs(10));
                    continue;
                }
            }
        }
        let Some(r) = reader.as_ref() else { continue };
        let t0 = Instant::now();
        let found = r.pane_at(x, y);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        {
            let mut s = state.inner.lock();
            s.reads += 1;
            s.last_read_ms = Some(ms);
        }
        crate::measure::log(|| format!("follow-session read {ms:.1} ms {}", found.is_some() as u8));
        let Some((rect, title)) = found else {
            // Not a Code pane, or a header with no session (or Chromium's accessibility
            // tree still waking: the first reads after it is asked for find nothing): the
            // choice stays as it is.
            known = None;
            missed = Some(Miss {
                at: (x, y),
                root,
                when: now,
            });
            continue;
        };
        missed = None;
        known = Some(Known {
            rect,
            root,
            at: now,
        });
        let saw = sighting(&app, title, told.as_ref());
        if told.as_ref() != Some(&saw) {
            state.inner.lock().saw = Some(saw.clone());
            let _ = app.emit(EVENT, saw.clone());
            told = Some(saw);
        }
    }
}

/// The session a pane's title names: a live one from the Sessions table, else the
/// newest session of the last days with that title in its transcript. One that only
/// waits on a timer writes nothing for hours and has left the table, but its pane - and
/// its title - are still on the screen (the owner's finding of 28.9.2026, adr.rg.031).
/// The transcripts are looked at only for a title `last` did not already answer, so a
/// pane read every few hundred milliseconds does not list them each time.
fn sighting(app: &AppHandle, title: String, last: Option<&FollowSaw>) -> FollowSaw {
    let sessions = app.state::<PanelState>().session_names();
    if let Some((id, name)) = match_title(&title, &sessions) {
        return FollowSaw {
            title,
            session_id: Some(id),
            name: Some(name),
            live: true,
        };
    }
    if let Some(l) = last.filter(|l| l.title == title && !l.live) {
        return l.clone();
    }
    let found = crate::session::transcript::find_by_title(&title);
    FollowSaw {
        session_id: found.as_ref().map(|f| f.session_id.clone()),
        name: found.and_then(|f| f.title),
        title,
        live: false,
    }
}

/// A pane locked by a click names its session (adr.rg.026): matched to the Sessions
/// table and sent to the dock as Follow's choice, as a sighting of Follow's own is.
pub fn announce(app: &AppHandle, title: String) {
    if !app.state::<Store>().get().glass.follow_session {
        return;
    }
    let last = app.state::<FollowSessionState>().inner.lock().saw.clone();
    let saw = sighting(app, title, last.as_ref());
    // Always in the stall log: a lock whose pane names no known session is the case the
    // diff window cannot follow, and the line says which title it was.
    crate::stall::note(
        "lock",
        format!(
            "title={:?} session={} live={}",
            saw.title,
            saw.session_id
                .as_deref()
                .map_or("none".into(), |s| s.chars().take(8).collect::<String>()),
            saw.live
        ),
    );
    app.state::<FollowSessionState>().inner.lock().saw = Some(saw.clone());
    // Every window: the dock's tabs and the diff window (adr.rg.028) follow it.
    let _ = app.emit(EVENT, saw);
}

// ---- commands -------------------------------------------------------------

/// The switch, and what Follow last saw: for the Sessions tab on mount.
#[tauri::command]
pub fn follow_session_state(state: State<FollowSessionState>, store: State<Store>) -> Status {
    let mut s = state.inner.lock().clone();
    s.on = store.get().glass.follow_session;
    s
}

/// Turn "Follow chooses the session" on or off.
#[tauri::command]
pub fn follow_session_set(
    store: State<Store>,
    state: State<FollowSessionState>,
    on: bool,
) -> Status {
    let _ = store.update(|c| c.glass.follow_session = on);
    let mut s = state.inner.lock();
    s.on = on;
    if !on {
        s.saw = None;
    }
    s.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_what_precedes_the_rename_suffix() {
        assert_eq!(
            title_from_name("Projektin tilan tarkistus, rename session"),
            Some("Projektin tilan tarkistus")
        );
        // A title with commas of its own keeps them.
        assert_eq!(
            title_from_name("Fix a, b and c, rename session"),
            Some("Fix a, b and c")
        );
        assert_eq!(title_from_name("reviewglass, atlas"), None);
        assert_eq!(title_from_name(", rename session"), None);
        assert_eq!(title_from_name("Rename session"), None);
    }

    #[test]
    fn a_page_name_is_a_title_unless_it_is_the_main_window() {
        assert_eq!(
            title_from_page(" Tilastosilta Projektin tilanteen tarkistus "),
            Some("Tilastosilta Projektin tilanteen tarkistus")
        );
        assert_eq!(title_from_page("Claude"), None);
        assert_eq!(title_from_page("  "), None);
        // The main window's page as the app names it since late September 2026.
        assert_eq!(
            title_from_page("Arki-sovelluksen kehitys ja tietosuoja - Claude Code"),
            None
        );
        assert_eq!(
            title_from_page("Review Glass performance ja dokumentaatio"),
            Some("Review Glass performance ja dokumentaatio")
        );
    }

    #[test]
    fn only_the_desktop_apps_image_is_claude() {
        assert!(is_claude_image(
            r"C:\Program Files\WindowsApps\Claude_1.0_x64__pzs8sxrjxfjjc\app\claude.exe"
        ));
        assert!(is_claude_image("C:/x/Claude.EXE"));
        assert!(!is_claude_image(
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        ));
        assert!(!is_claude_image(r"C:\tools\not-claude.exe"));
        assert!(!is_claude_image(""));
    }

    #[test]
    fn the_pane_class_is_a_whole_token() {
        assert!(is_pane_class(
            "dframe-pane dframe-pane-primary min-w-0 relative flex flex-col"
        ));
        assert!(is_pane_class("dframe-pane-extra dframe-pane"));
        assert!(!is_pane_class("dframe-pane-extra min-w-0"));
        assert!(!is_pane_class("dframe-content"));
        assert!(!is_pane_class(""));
    }

    #[test]
    fn header_points_stay_on_the_header_row_inside_the_pane() {
        // The pane measured on 20.9.2026.
        let pts = header_points(1409, 128, 1957, 1363);
        assert_eq!(pts[0], (1409 + 164, 152));
        assert_eq!(pts.len(), 20);
        assert!(pts
            .iter()
            .all(|&(x, y)| (1409..1957).contains(&x) && (144..=168).contains(&y)));
        // A pane shorter than the header row asks nothing below its bottom.
        assert!(header_points(0, 0, 100, 20).iter().all(|&(_, y)| y < 20));
    }

    #[test]
    fn titles_match_exactly_then_by_case_and_unnamed_sessions_never() {
        let sessions = vec![
            (
                "a".to_string(),
                Some("Projektin tilan tarkistus".to_string()),
            ),
            ("b".to_string(), None),
            ("c".to_string(), Some("Suno v6 korjaukset".to_string())),
        ];
        assert_eq!(
            match_title("Projektin tilan tarkistus", &sessions),
            Some(("a".into(), "Projektin tilan tarkistus".into()))
        );
        assert_eq!(
            match_title("suno V6 korjaukset", &sessions),
            Some(("c".into(), "Suno v6 korjaukset".into()))
        );
        assert_eq!(match_title("Something else", &sessions), None);
        assert_eq!(match_title("", &sessions), None);
    }

    /// Diagnostic against the real desktop app, not part of the suite: reads the Code
    /// pane at points across the screen (or at `RG_PANE_AT="x,y;x,y"`) and prints the
    /// titles found and how long each read took. Read-only; the cursor is not moved.
    ///
    ///   cargo test live_pane_titles -- --ignored --nocapture
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn live_pane_titles() {
        let r = uia::Reader::new().expect("UI Automation");
        let points: Vec<(i32, i32)> = match std::env::var("RG_PANE_AT") {
            Ok(s) => s
                .split(';')
                .filter_map(|p| {
                    let (x, y) = p.split_once(',')?;
                    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
                })
                .collect(),
            Err(_) => (0..9)
                .map(|k| (200 + k * 280, 700))
                .chain(std::iter::once(cursor_pos()))
                .collect(),
        };
        for (x, y) in points {
            let t0 = Instant::now();
            let found = r.pane_at(x, y);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            let at = uia::root_at(x, y);
            println!(
                "({x},{y}) {ms:7.1} ms root={:#x} own={} claude={} -> {found:?}",
                at.hwnd, at.own, at.claude
            );
            if std::env::var("RG_PANE_CHAIN").is_ok() {
                for c in r.chain(x, y, 24) {
                    println!("      {c}");
                }
            }
        }
    }

    /// A session window's message column, by the window's handle in RG_SESSION_HWND
    /// (decimal). Read-only: `cargo test --lib live_session_column -- --ignored
    /// --nocapture`.
    #[cfg(windows)]
    #[test]
    #[ignore = "diagnostic: reads a session window on this machine"]
    fn live_session_column() {
        let r = uia::Reader::new().expect("UI Automation");
        let hwnd: isize = std::env::var("RG_SESSION_HWND")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .expect("RG_SESSION_HWND");
        let t0 = Instant::now();
        let got = r.session_window_column(hwnd);
        println!(
            "session window {hwnd}: {got:?} in {:.1} ms",
            t0.elapsed().as_secs_f64() * 1000.0
        );
    }

    #[test]
    fn the_message_column_is_the_frame_only_when_narrower_than_the_page() {
        // Measured 12.11.2026: a 1584 px page, messages in a 928 px column.
        let page = (408, 25, 1992, 725);
        assert_eq!(column_frame((736, 1664), page), Some((736, 25, 1664, 725)));
        // A 518 px page whose messages fill it less their padding: the page.
        assert_eq!(column_frame((1124, 1614), (1106, 25, 1624, 725)), None);
        // A span reaching past the page is clamped to it.
        assert_eq!(column_frame((300, 900), page), Some((408, 25, 900, 725)));
        assert!(is_scroll_area(
            "h-full overflow-y-auto overflow-x-hidden [contain:strict] [scrollbar-gutter:stable]"
        ));
        assert!(!is_scroll_area("h-full overflow-y-auto"));
    }

    #[cfg(windows)]
    #[test]
    fn a_process_id_is_asked_about_again_after_a_while() {
        let now = Instant::now();
        let map = std::collections::HashMap::from([(7u32, (false, now))]);
        assert_eq!(uia::remembered(&map, 7, now), Some(false));
        assert_eq!(uia::remembered(&map, 8, now), None);
        // The id may be another process's by now.
        assert_eq!(
            uia::remembered(&map, 7, now + Duration::from_secs(60)),
            None
        );
    }

    #[test]
    fn a_miss_holds_near_its_point_for_a_while_only() {
        let now = Instant::now();
        let m = Miss {
            at: (500, 500),
            root: 3,
            when: now,
        };
        assert!(m.holds((520, 480), 3, now));
        assert!(!m.holds((560, 500), 3, now), "moved away");
        assert!(!m.holds((500, 500), 4, now), "another window");
        assert!(!m.holds((500, 500), 3, now + MISS_HOLD), "hold over");
    }

    #[test]
    fn a_known_pane_holds_until_the_cursor_leaves_it_or_the_recheck_is_due() {
        let now = Instant::now();
        let k = Known {
            rect: (100, 100, 500, 900),
            root: 7,
            at: now,
        };
        assert!(k.holds((300, 400), 7, now));
        assert!(!k.holds((600, 400), 7, now), "left the pane");
        assert!(!k.holds((300, 400), 8, now), "another window on top");
        assert!(!k.holds((300, 400), 7, now + RECHECK), "re-check due");
    }
}
