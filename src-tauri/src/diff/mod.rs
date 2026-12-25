//! Diff service (rg.diff-service): a `ChangeEvent` in, a `DiffView` out.
//!
//! Runs `git diff` scoped to the changed path, in the repository that contains it.
//! Nothing is written anywhere: git is asked what changed, and the answer is handed to
//! the panel as the unified text git printed, plus the counts. Rendering is the
//! frontend's, with an existing library (spec 6.2); this module parses nothing but
//! `--numstat`.
//!
//! Contract (spec 6.3):
//!   - debounce rapid successive edits to one file — the loop coalesces every event
//!     for a path into one diff per tick;
//!   - a file outside a git repository is reported as such, never as a failure;
//!   - a path matching the secret-file denylist is never handed to git at all.
//!
//! Where git has no baseline — a file outside any repository, or one not yet tracked —
//! the baseline is the file as it was at the previous edit ReviewGlass saw, kept in
//! memory for the files in the list, so a file being written from nothing shows what
//! each edit brought (the owner's wish, 20.9.2026: to watch a script come into being).
//! The first sighting shows the whole file as new. Nothing is written for this either.
//!
//! Every view also carries the lines the latest edit brought (`fresh`), measured
//! against the working copy ReviewGlass remembered from the previous edit — for tracked
//! files too, so the latest edit stands out from older uncommitted work in the HEAD
//! diff (the owner's wish, 23.9.2026: see the new code in a colour of its own). It is
//! ReviewGlass's mark on its own view; the files are only read.
//!
//! The loop runs on its own thread (as the usage loop does, adr.rg.016): edits happen
//! whether or not the panel is open, and the Diff tab shows what accumulated.
//!
//! The list is kept by session, as the desktop app keeps its "Edited N files" card
//! (adr.rg.024): each session's newest edits up to a cap of its own, so a busy session
//! cannot push a quiet one's work out; the edits of the hour before the app started are
//! picked up from the spool; and an agent's own working files — its scratchpad, its
//! memory — are marked as set aside, so the panel can keep them out of the way.

pub mod events;
pub mod file;
pub mod worktree;

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::session::transcript;
use crate::spool;
use events::ChangeEvent;

/// How often the events directory is read. A tick is also the debounce window: every
/// event for one path within it becomes a single `git diff`.
const TICK: Duration = Duration::from_millis(300);
/// Views kept for one session, newest first, one per path — its project files and its
/// set-aside files each up to this many. A single list of thirty across every session
/// lost a file nine minutes after its edit, with four sessions writing (27.9.2026).
const KEEP_PER_SESSION: usize = 100;
/// Views kept in all, newest first.
const KEEP_TOTAL: usize = 400;
/// Remembered working copies in all, in bytes. Past it, the oldest views' copies are
/// dropped: their next edit is measured as a first sighting again, nothing worse.
const SNAPSHOT_BUDGET: usize = 64 * 1024 * 1024;
/// Event sent to the dock (the drawer's host) when the list changed.
pub const UPDATE_EVENT: &str = "diff:update";
/// A file larger than this is not shown line by line: neither as a new file's diff
/// nor in the whole-file view (P4b). A tracked file's diff longer than this is not shown
/// either: the drawer asks for every listed diff at once, and draws the chosen one
/// whole.
pub(crate) const MAX_SHOWN_BYTES: u64 = 512 * 1024;

/// File-name patterns never handed to git (spec 6.3): the edit still shows in the
/// list, as denied, so the user knows the agent touched it — without its contents.
pub const DEFAULT_DENYLIST: &[&str] = &[".env*", "*.pem", "*.key", "id_*", "*.tfvars"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiffStatus {
    /// Tracked, and different from HEAD.
    Changed,
    /// Tracked, and identical to HEAD after the edit (a write of the same content, or
    /// an edit undone).
    Unchanged,
    /// Inside a repository but not tracked: shown as an addition of the whole file.
    Untracked,
    /// Not inside a git repository at all.
    NotInRepo,
    /// The file name matches the secret-file denylist; git was not asked.
    Denied,
    /// The path no longer exists (deleted, or a path git cannot see).
    Missing,
    /// A new file, or a tracked file's diff, too large to show line by line.
    TooLarge,
    /// Git says the content is binary.
    Binary,
    /// Git could not be run, or answered with an error; `reason` says what.
    GitFailed,
}

/// What a diff is measured against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Baseline {
    /// git HEAD: everything changed since the last commit.
    Head,
    /// The file as it was at the previous edit ReviewGlass saw: what the latest edit
    /// did, where git has no baseline.
    LastEdit,
    /// Nothing to compare with yet: the whole file, shown as new.
    WholeFile,
}

/// What the panel renders for one path. Optional fields are absent when the status
/// says why: a denied or missing file has no text and no counts.
#[derive(Debug, Clone, Serialize)]
pub struct DiffView {
    /// The path as the hook reported it.
    pub path: String,
    /// The path relative to the repository root, or the file name outside one.
    pub display_path: String,
    /// Where the file lives, for the list: the project's folder and the file's folder
    /// inside it ("fysiologia-tutkimus/src"), or outside a repository the last two
    /// folders of its path. A worktree is named by the repository it belongs to.
    pub place: String,
    /// An agent's own working file — under its temp scratchpad (`%TEMP%\claude`) or
    /// under `~/.claude` (memory, plans, settings) — rather than the project's.
    pub aside: bool,
    pub repo_root: Option<String>,
    pub status: DiffStatus,
    /// What the diff is against; absent when there is no diff.
    pub baseline: Option<Baseline>,
    /// The unified diff as git printed it (or as synthesised for a new file).
    pub unified: Option<String>,
    pub added: Option<u64>,
    pub removed: Option<u64>,
    /// The lines the latest edit brought, 1-based in the working copy, ascending: the
    /// lines inserted since the copy ReviewGlass remembered from the previous edit, or
    /// at the first sighting every line the diff adds.
    pub fresh: Vec<u32>,
    /// Whether `fresh` is measured against the previous edit (true) or is the first
    /// sighting's every added line (false).
    pub fresh_from_previous: bool,
    /// When the edit happened (the hook's clock), epoch ms.
    pub at_ms: u64,
    pub session_id: Option<String>,
    pub tool: Option<String>,
    /// Why there is nothing to show, in the user's terms, when there is nothing.
    pub reason: Option<String>,
}

/// The diff loop's state: the latest views, newest first.
pub struct DiffState {
    views: Mutex<Vec<DiffView>>,
    /// The working copy at the previous edit, for every listed file that could be read
    /// as text within the cap: the baseline where git has none, and the measure of
    /// what the latest edit brought everywhere. Dropped with the view.
    snapshots: Mutex<HashMap<String, String>>,
    /// A name for each listed session, found from its first edit (`label_for`): what
    /// the list shows when the session is no longer among the live ones.
    labels: Mutex<HashMap<String, String>>,
    /// Events from before this are stale: the app's start less the hour the hook keeps
    /// them.
    since_ms: u64,
    /// The event files already read (they stay in the spool for the hook's hour).
    seen: Mutex<HashSet<String>>,
    unreadable: Mutex<usize>,
    /// The last project's uncommitted changes shown for a session with no recent edits
    /// (adr.rg.031): the whole-file view is offered on them too.
    worktree: Mutex<Vec<DiffView>>,
    /// The last uncommitted changes read for each session shown, and what they were read
    /// from: nothing is diffed again while that is the same.
    worktree_kept: Mutex<Vec<Arc<worktree::Kept>>>,
}

impl Default for DiffState {
    fn default() -> Self {
        Self::new()
    }
}

impl DiffState {
    pub fn new() -> Self {
        Self {
            views: Mutex::new(Vec::new()),
            snapshots: Mutex::new(HashMap::new()),
            labels: Mutex::new(HashMap::new()),
            since_ms: now_ms().saturating_sub(spool::EVENT_TTL.as_millis() as u64),
            seen: Mutex::new(HashSet::new()),
            unreadable: Mutex::new(0),
            worktree: Mutex::new(Vec::new()),
            worktree_kept: Mutex::new(Vec::new()),
        }
    }

    /// One pass: consume the events, one diff per distinct path (the debounce), the
    /// results to the front of the list. Returns whether anything changed.
    pub fn tick(&self, denylist: &[String]) -> bool {
        let Some(dir) = spool::events_dir() else {
            return false;
        };
        let batch = events::take(&dir, self.since_ms, &mut self.seen.lock());
        *self.unreadable.lock() = batch.unreadable;
        if batch.events.is_empty() {
            return false;
        }
        self.absorb(batch.events, denylist);
        true
    }

    /// One batch of events into the list: the last event per path wins (it carries the
    /// latest tool and time, and one diff answers for the whole burst), and the working
    /// copy is remembered for the next edit.
    pub fn absorb(&self, events: Vec<ChangeEvent>, denylist: &[String]) {
        self.absorb_with(events, |ev, previous| diff_for_with(ev, denylist, previous));
    }

    /// `absorb`, with the diff of one event as a parameter. No lock is held while a diff
    /// runs or a transcript is read: git takes tens of milliseconds a call, most of a
    /// second on a busy machine, and a batch is five calls for every file edited in the
    /// hour before the start. The panel's commands wait on these locks.
    fn absorb_with(
        &self,
        events: Vec<ChangeEvent>,
        mut diff: impl FnMut(&ChangeEvent, Option<&str>) -> (DiffView, Option<String>),
    ) {
        let mut latest: HashMap<String, ChangeEvent> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for ev in events {
            let Some(p) = ev.file_path.clone() else {
                continue;
            };
            if !latest.contains_key(&p) {
                order.push(p.clone());
            }
            latest.insert(p, ev);
        }
        // A name for each session met for the first time: it may mean reading a
        // transcript's tail.
        for ev in latest.values() {
            let Some(id) = &ev.session_id else { continue };
            let known = self.labels.lock().contains_key(id);
            if !known {
                if let Some(l) = label_for(ev) {
                    self.labels.lock().insert(id.clone(), l);
                }
            }
        }
        let mut done = Vec::with_capacity(order.len());
        for p in order {
            let ev = latest.remove(&p).expect("just inserted");
            // Copied out: only this thread changes it, but the panel reads beside it.
            let previous = self.snapshots.lock().get(&p).cloned();
            let (view, text) = diff(&ev, previous.as_deref());
            done.push((p, view, text));
        }
        let mut views = self.views.lock();
        let mut snapshots = self.snapshots.lock();
        for (p, view, text) in done {
            match text {
                Some(t) => {
                    snapshots.insert(p, t);
                }
                None => {
                    snapshots.remove(&p);
                }
            }
            views.retain(|v| v.path != view.path);
            views.insert(0, view);
        }
        trim(&mut views);
        snapshots.retain(|p, _| views.iter().any(|v| &v.path == p));
        within_budget(&views, &mut snapshots, SNAPSHOT_BUDGET);
        self.labels
            .lock()
            .retain(|id, _| views.iter().any(|v| v.session_id.as_ref() == Some(id)));
    }

    pub fn views(&self) -> Vec<DiffView> {
        self.views.lock().clone()
    }

    /// Keep the uncommitted changes last shown, replacing the ones before.
    pub fn keep_worktree(&self, views: Vec<DiffView>) {
        *self.worktree.lock() = views;
    }

    /// A view the tab may open as a whole file: an edit's, else one of the uncommitted
    /// changes last shown.
    pub fn offered(&self, path: &str) -> Option<DiffView> {
        self.views
            .lock()
            .iter()
            .chain(self.worktree.lock().iter())
            .find(|v| v.path == path)
            .cloned()
    }

    /// The name found for a session from its edits, if any.
    fn label(&self, id: &str) -> Option<String> {
        self.labels.lock().get(id).cloned()
    }
}

/// Keep the newest views: for each session up to `KEEP_PER_SESSION` project files and
/// as many set-aside files, and `KEEP_TOTAL` in all, so a busy session cannot push a
/// quiet one's edits out of the list, nor an agent's scratch files its own project's.
fn trim(views: &mut Vec<DiffView>) {
    let mut per: HashMap<(Option<String>, bool), usize> = HashMap::new();
    let mut kept = 0;
    views.retain(|v| {
        let n = per.entry((v.session_id.clone(), v.aside)).or_default();
        let keep = *n < KEEP_PER_SESSION && kept < KEEP_TOTAL;
        if keep {
            *n += 1;
            kept += 1;
        }
        keep
    });
}

/// Hold the remembered working copies to `budget` bytes, the newest views' first.
fn within_budget(views: &[DiffView], snapshots: &mut HashMap<String, String>, budget: usize) {
    let mut used = 0usize;
    for v in views {
        let Some(len) = snapshots.get(&v.path).map(String::len) else {
            continue;
        };
        if used + len > budget {
            snapshots.remove(&v.path);
        } else {
            used += len;
        }
    }
}

/// A session's name as far as its edit can tell: the title the desktop app shows,
/// already seen or read from the transcript's tail — the parent's, when the edit was a
/// subagent's — or else the name of the folder the session works in. Session state
/// only; the conversation is never read (`transcript::read_facts`).
fn label_for(ev: &ChangeEvent) -> Option<String> {
    if let Some(t) = ev.session_id.as_deref().and_then(transcript::known_title) {
        return Some(t);
    }
    if let Some(tp) = ev.transcript_path.as_deref().map(Path::new) {
        let mut candidates = vec![tp.to_path_buf()];
        // `<project>/<session>/subagents/agent-….jsonl` → `<project>/<session>.jsonl`.
        if tp
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n == "subagents")
        {
            if let Some(session_dir) = tp.parent().and_then(Path::parent) {
                candidates.push(session_dir.with_extension("jsonl"));
            }
        }
        for c in candidates {
            if let Some(t) = transcript::read_facts(&c).and_then(|f| f.title) {
                return Some(t);
            }
        }
    }
    ev.cwd
        .as_deref()
        .map(Path::new)
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned())
}

/// Start the diff loop. Called once from setup.
pub fn spawn_diff_loop(app: AppHandle) {
    thread::Builder::new()
        .name("reviewglass-diff".into())
        .spawn(move || loop {
            if crate::shutting_down() {
                return;
            }
            let denylist = app.state::<crate::config::Store>().get().diff.denylist;
            if app.state::<DiffState>().tick(&denylist) {
                let _ = app.emit_to(crate::dock::DOCK_LABEL, UPDATE_EVENT, ());
            }
            thread::sleep(TICK);
        })
        .expect("diff loop thread");
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The view for one event with nothing remembered: the denylist first, then git. The
/// loop goes through `diff_for_with`; this is the tests' shorthand.
#[cfg(test)]
pub fn diff_for(ev: &ChangeEvent, denylist: &[String]) -> DiffView {
    diff_for_with(ev, denylist, None).0
}

/// The view for one event, with `previous` the working copy at the previous edit when
/// one is remembered: the baseline where git has none, and the measure of the fresh
/// lines everywhere. The second value is the working copy now, for the caller to
/// remember, when it could be read as text within the cap.
pub fn diff_for_with(
    ev: &ChangeEvent,
    denylist: &[String],
    previous: Option<&str>,
) -> (DiffView, Option<String>) {
    let path_s = ev.file_path.clone().unwrap_or_default();
    let path = Path::new(&path_s);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path_s.clone());
    let mut view = DiffView {
        path: path_s.clone(),
        display_path: file_name.clone(),
        place: place_outside(path),
        aside: is_aside(&path_s),
        repo_root: None,
        status: DiffStatus::GitFailed,
        baseline: None,
        unified: None,
        added: None,
        removed: None,
        fresh: Vec::new(),
        fresh_from_previous: false,
        at_ms: ev.ts,
        session_id: ev.session_id.clone(),
        tool: ev.tool.clone(),
        reason: None,
    };
    if denied_by(&file_name, denylist) {
        view.status = DiffStatus::Denied;
        view.reason = Some("matches the secret-file denylist; its contents are never read".into());
        return (view, None);
    }
    let Some(parent) = path.parent().filter(|p| p.is_dir()) else {
        view.status = DiffStatus::Missing;
        view.reason = Some("the file's directory does not exist".into());
        return (view, None);
    };
    // One call for both: the working tree's root, and the repository's own git
    // directory (shared by all its worktrees; relative to `parent` when git says so).
    let located = git(
        parent,
        &["rev-parse", "--show-toplevel", "--git-common-dir"],
    );
    let (root, common) = match located {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            let mut lines = text
                .lines()
                .map(|l| PathBuf::from(l.trim().replace('/', "\\")));
            let root = lines.next().unwrap_or_default();
            let common = lines.next().map(|c| parent.join(c));
            (root, common)
        }
        Ok(_) => {
            view.status = DiffStatus::NotInRepo;
            return no_baseline(view, path, previous);
        }
        Err(e) => {
            view.status = DiffStatus::GitFailed;
            view.reason = Some(format!("git could not be run: {e}"));
            return (view, None);
        }
    };
    view.repo_root = Some(root.display().to_string());
    let rel = relative(&root, path).unwrap_or_else(|| file_name.clone());
    view.display_path = rel.clone();
    view.place = place_in_repo(&project_name(&root, common.as_deref()), &rel);
    let rel_git = rel.replace('\\', "/");

    let tracked = match git(&root, &["ls-files", "--error-unmatch", "--", &rel_git]) {
        Ok(o) => o.status.success(),
        // Not an answer: a git that did not reply says nothing about the file.
        Err(e) => {
            view.status = DiffStatus::GitFailed;
            view.reason = Some(format!("git could not be run: {e}"));
            return (view, None);
        }
    };
    let has_head = git(&root, &["rev-parse", "--verify", "-q", "HEAD"])
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !tracked || !has_head {
        view.status = DiffStatus::Untracked;
        return no_baseline(view, path, previous);
    }
    if !path.exists() {
        view.status = DiffStatus::Missing;
        view.reason = Some("the file no longer exists".into());
        return (view, None);
    }
    let numstat = git(&root, &["diff", "HEAD", "--numstat", "--", &rel_git]);
    let unified = git(
        &root,
        &[
            "diff",
            "HEAD",
            "--no-color",
            "--no-ext-diff",
            "--",
            &rel_git,
        ],
    );
    match (numstat, unified) {
        (Ok(n), Ok(u)) if n.status.success() && u.status.success() => {
            let text = String::from_utf8_lossy(&u.stdout).into_owned();
            match parse_numstat(&String::from_utf8_lossy(&n.stdout)) {
                Some(NumStat::Binary) => {
                    view.status = DiffStatus::Binary;
                    view.reason = Some("git reports binary content".into());
                }
                Some(NumStat::Lines(a, r)) if text.len() as u64 > MAX_SHOWN_BYTES => {
                    view.status = DiffStatus::TooLarge;
                    view.reason = Some(format!(
                        "a diff of {} KB (+{a} \u{2212}{r}); too large to show line by line",
                        text.len() / 1024
                    ));
                }
                Some(NumStat::Lines(a, r)) => {
                    view.status = DiffStatus::Changed;
                    view.baseline = Some(Baseline::Head);
                    view.added = Some(a);
                    view.removed = Some(r);
                    view.unified = Some(text);
                }
                None => {
                    view.status = DiffStatus::Unchanged;
                    view.baseline = Some(Baseline::Head);
                    view.reason = Some("identical to the last commit".into());
                }
            }
        }
        (Ok(n), _) | (_, Ok(n)) => {
            view.status = DiffStatus::GitFailed;
            view.reason = Some(String::from_utf8_lossy(&n.stderr).trim().to_string());
        }
        (Err(e), _) => {
            view.status = DiffStatus::GitFailed;
            view.reason = Some(format!("git could not be run: {e}"));
        }
    }
    if view.status == DiffStatus::TooLarge {
        // Nothing to mark; the copy is still remembered, for the edit after this one.
        return (view, read_text(path).ok());
    }
    if !matches!(view.status, DiffStatus::Changed | DiffStatus::Unchanged) {
        return (view, None);
    }
    // The fresh lines: against the remembered copy, or at the first sighting every line
    // the HEAD diff adds. A file too large or unreadable as text keeps the first-sighting
    // measure every time, and nothing is remembered for it.
    let text = read_text(path).ok();
    match (previous, &text) {
        (Some(prev), Some(now)) => {
            view.fresh = fresh_lines(prev, now);
            view.fresh_from_previous = true;
        }
        _ => {
            view.fresh = view
                .unified
                .as_deref()
                .map(|u| file::marks(u).added)
                .unwrap_or_default();
        }
    }
    (view, text)
}

/// The working copy as text: within the cap, not binary. The error is the status and
/// the reason to show when it cannot be.
pub(crate) fn read_text(path: &Path) -> Result<String, (DiffStatus, String)> {
    let meta = std::fs::metadata(path)
        .map_err(|_| (DiffStatus::Missing, "the file no longer exists".to_string()))?;
    if meta.len() > MAX_SHOWN_BYTES {
        return Err((
            DiffStatus::TooLarge,
            format!(
                "a file of {} KB; too large to show line by line",
                meta.len() / 1024
            ),
        ));
    }
    let bytes = std::fs::read(path).map_err(|_| {
        (
            DiffStatus::Missing,
            "the file could not be read".to_string(),
        )
    })?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Err((DiffStatus::Binary, "binary content".to_string()));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A file git has no baseline for (outside a repository, or not yet tracked; the
/// status is already set). The working copy is read — within the cap, text only — and
/// shown against the previous edit's copy when one is remembered, else as the addition
/// it is, synthesised in unified form so the renderer needs no second path. Returns
/// the text read, for the caller to remember.
fn no_baseline(
    mut view: DiffView,
    path: &Path,
    previous: Option<&str>,
) -> (DiffView, Option<String>) {
    let text = match read_text(path) {
        Ok(t) => t,
        Err((status, reason)) => {
            view.status = status;
            view.reason = Some(reason);
            return (view, None);
        }
    };
    let rel = view.display_path.replace('\\', "/");
    match previous {
        Some(prev) if prev == text => {
            view.baseline = Some(Baseline::LastEdit);
            view.fresh_from_previous = true;
            view.reason = Some("no change since the previous edit".into());
        }
        Some(prev) => {
            let d = delta(prev, &text, &rel);
            view.baseline = Some(Baseline::LastEdit);
            view.added = Some(d.added);
            view.removed = Some(d.removed);
            view.unified = Some(d.unified);
            view.fresh = d.fresh;
            view.fresh_from_previous = true;
        }
        None => {
            let lines: Vec<&str> = text.lines().collect();
            let mut unified = format!(
                "--- /dev/null\n+++ b/{rel}\n@@ -0,0 +1,{} @@\n",
                lines.len()
            );
            for l in &lines {
                unified.push('+');
                unified.push_str(l);
                unified.push('\n');
            }
            view.baseline = Some(Baseline::WholeFile);
            view.added = Some(lines.len() as u64);
            view.removed = Some(0);
            view.unified = Some(unified);
            view.fresh = (1..=lines.len() as u32).collect();
        }
    }
    (view, Some(text))
}

/// A line diff gives up refining after this and settles for a coarser answer: the
/// loop must not stall on a pathological file.
const DIFF_TIMEOUT: Duration = Duration::from_millis(250);

/// Two texts compared line by line, by content: line endings normalised, so a CRLF
/// file diffs as its lines, not as its terminators.
fn line_diff<'a>(old: &'a str, new: &'a str) -> TextDiff<'a, 'a, str> {
    TextDiff::configure()
        .timeout(DIFF_TIMEOUT)
        .diff_lines(old, new)
}

/// What one working copy did to the previous one.
struct Delta {
    /// In git's unified form, three lines of context.
    unified: String,
    added: u64,
    removed: u64,
    /// The inserted lines, 1-based in `new`.
    fresh: Vec<u32>,
}

fn delta(old: &str, new: &str, rel: &str) -> Delta {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    let diff = line_diff(&old, &new);
    let (mut added, mut removed) = (0u64, 0u64);
    let mut fresh = Vec::new();
    for c in diff.iter_all_changes() {
        match c.tag() {
            ChangeTag::Insert => {
                added += 1;
                if let Some(i) = c.new_index() {
                    fresh.push(i as u32 + 1);
                }
            }
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }
    let unified = diff
        .unified_diff()
        .context_radius(3)
        .header(&format!("a/{rel}"), &format!("b/{rel}"))
        .to_string();
    Delta {
        unified,
        added,
        removed,
        fresh,
    }
}

/// The lines `new` has that `old` did not, 1-based in `new`: what an edit brought.
pub fn fresh_lines(old: &str, new: &str) -> Vec<u32> {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    line_diff(&old, &new)
        .iter_all_changes()
        .filter(|c| c.tag() == ChangeTag::Insert)
        .filter_map(|c| c.new_index().map(|i| i as u32 + 1))
        .collect()
}

enum NumStat {
    Lines(u64, u64),
    Binary,
}

/// One line of `--numstat`: `added<TAB>removed<TAB>path`, with `-` for binary. `None`
/// when git printed nothing (no difference).
fn parse_numstat(out: &str) -> Option<NumStat> {
    let line = out.lines().find(|l| !l.trim().is_empty())?;
    let mut parts = line.split('\t');
    let a = parts.next()?.trim();
    let r = parts.next()?.trim();
    if a == "-" || r == "-" {
        return Some(NumStat::Binary);
    }
    Some(NumStat::Lines(a.parse().ok()?, r.parse().ok()?))
}

/// The file name against the denylist: `*` matches anything, the rest is literal,
/// case-insensitive (Windows). A pattern without `*` must match the whole name.
pub fn denied_by(file_name: &str, patterns: &[String]) -> bool {
    let name = file_name.to_ascii_lowercase();
    patterns
        .iter()
        .any(|p| glob_match(&p.to_ascii_lowercase(), &name))
}

fn glob_match(pattern: &str, name: &str) -> bool {
    fn go(p: &[u8], n: &[u8]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some(b'*') => (0..=n.len()).any(|i| go(&p[1..], &n[i..])),
            Some(c) => n.first() == Some(c) && go(&p[1..], &n[1..]),
        }
    }
    go(pattern.as_bytes(), name.as_bytes())
}

/// The project a repository is, by name: the folder holding its git directory, so every
/// worktree of one repository answers with the repository's name — a worktree's own
/// folder is named after its branch. The working tree's folder when git's directory is
/// not a plain `.git` (a submodule's, a bare layout).
fn project_name(root: &Path, common: Option<&Path>) -> String {
    let from_common = common
        .map(|c| PathBuf::from(canonical(c)))
        .filter(|c| {
            c.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(".git"))
        })
        .and_then(|c| c.parent().and_then(Path::file_name).map(|n| n.to_owned()));
    from_common
        .or_else(|| root.file_name().map(|n| n.to_owned()))
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Where a file in a repository lives: the project and the folder inside it.
fn place_in_repo(project: &str, rel: &str) -> String {
    match rel.replace('\\', "/").rsplit_once('/') {
        Some((dir, _)) if !project.is_empty() => format!("{project}/{dir}"),
        Some((dir, _)) => dir.to_string(),
        None => project.to_string(),
    }
}

/// Where a file outside any repository lives: the last two folders of its path.
fn place_outside(path: &Path) -> String {
    let folders: Vec<String> = path
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| match c {
                    Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    folders[folders.len().saturating_sub(2)..].join("/")
}

/// The folders whose files are an agent's own work rather than the project's: its temp
/// scratchpad and everything under `~/.claude`. Canonical, lower-case, backslashed.
fn aside_roots() -> &'static [String] {
    static ROOTS: OnceLock<Vec<String>> = OnceLock::new();
    ROOTS.get_or_init(|| {
        let mut roots = vec![std::env::temp_dir().join("claude")];
        if let Some(home) = dirs::home_dir() {
            roots.push(home.join(".claude"));
        }
        roots
            .iter()
            .map(|r| canonical(r).trim_end_matches('\\').to_lowercase())
            .collect()
    })
}

fn is_aside(path: &str) -> bool {
    is_aside_under(path, aside_roots())
}

/// Whether `path` lies under one of `roots` (as `aside_roots` gives them).
fn is_aside_under(path: &str, roots: &[String]) -> bool {
    let p = path.replace('/', "\\").to_lowercase();
    roots
        .iter()
        .any(|r| p.len() > r.len() && p.starts_with(r.as_str()) && p.as_bytes()[r.len()] == b'\\')
}

/// `path` relative to `root`, comparing case-insensitively as Windows does. Both are
/// canonicalised first where they exist: a path can arrive in 8.3 short form
/// (`RUNNER~1`) while git answers in the long form, and the two must still meet.
fn relative(root: &Path, path: &Path) -> Option<String> {
    let r = canonical(root);
    let p = canonical(path);
    strip_root(&r, &p)
}

/// `path` below `root`, both canonical. The two may share no prefix at all (a junction,
/// a substituted drive), so the cut may fall inside a letter of `path`: `get`, never a
/// slice, or a folder named with an "ä" ends the app.
fn strip_root(root: &str, path: &str) -> Option<String> {
    let head = path.get(..root.len())?;
    let rest = path.get(root.len()..)?.strip_prefix('\\')?;
    (head.eq_ignore_ascii_case(root) && !rest.is_empty()).then(|| rest.to_string())
}

/// The canonical form of a path when it exists (long names, no `\?\` prefix,
/// backslashes), or the path as given, normalised the same way, when it does not.
fn canonical(path: &Path) -> String {
    let s = std::fs::canonicalize(path)
        .map(|c| c.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned());
    // canonicalize answers in the verbatim form (`\\?\C:\…`); a hook reports `C:\…`.
    let s = match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_string(),
        _ => s,
    };
    s.replace('/', "\\")
}

/// How long one git call may take. Far past a slow answer on a busy machine; a call that
/// reaches it (a network drive gone, a helper waiting for something) will not answer.
const GIT_TIMEOUT: Duration = Duration::from_secs(30);

/// Run git in `dir` without a console window: this is a GUI process, and a bare
/// `Command` would flash one per call.
///
/// A read surface, so two of git's own habits are off: `GIT_OPTIONAL_LOCKS=0` keeps
/// `status` and `diff` from taking `index.lock` to refresh the index, which would write
/// into the repository and could fail an agent's own git command at that moment; and no
/// file-system monitor daemon is started, which would outlive the call.
fn git(dir: &Path, args: &[&str]) -> std::io::Result<Output> {
    let mut cmd = Command::new("git");
    cmd.args(["-c", "core.fsmonitor=false", "-C"])
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    output_within(cmd, GIT_TIMEOUT)
}

/// `Command::output` with a time limit: past it the process is ended and the answer is
/// `TimedOut`. The pipes are read on threads of their own, so a full one never stalls
/// the child, and a grandchild that keeps one open never holds the caller.
fn output_within(mut cmd: Command, limit: Duration) -> std::io::Result<Output> {
    fn drain<R: Read + Send + 'static>(from: Option<R>) -> mpsc::Receiver<Vec<u8>> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut r) = from {
                let _ = r.read_to_end(&mut buf);
            }
            let _ = tx.send(buf);
        });
        rx
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + limit;
    let left = || deadline.saturating_duration_since(Instant::now());
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let read = out
        .recv_timeout(left())
        .and_then(|o| err.recv_timeout(left()).map(|e| (o, e)));
    if let Ok((stdout, stderr)) = read {
        // Both pipes are closed: the process is on its way out.
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            if left().is_zero() {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }
    let _ = child.kill();
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        format!("no answer in {} s", limit.as_secs()),
    ))
}

// ---- commands -------------------------------------------------------------

/// One session the listed edits came from, for the list's group header.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DiffSession {
    /// Absent for edits whose hook payload named no session.
    pub id: Option<String>,
    /// Its name: the one the Sessions tab shows while it runs, else the title or folder
    /// found from its edits; absent when there is neither.
    pub name: Option<String>,
    /// Still running, as the Sessions tab counts it.
    pub live: bool,
}

/// What the Diff tab shows: the views, the sessions they came from, and the two facts
/// that explain an empty list.
#[derive(Debug, Clone, Serialize)]
pub struct DiffTab {
    /// Newest first. Empty until an agent edits something (in the hour before the start
    /// or since).
    pub views: Vec<DiffView>,
    /// Each session with a listed edit once, the one with the newest edit first.
    pub sessions: Vec<DiffSession>,
    /// True once the hook collector has ever run (its events directory exists). False
    /// is a different empty list: the hook is not installed, and no edit will show.
    pub hook_installed: bool,
    /// Event files that could not be read on the last pass.
    pub unreadable: usize,
}

/// The sessions of `views`, newest edit first, named from `live` (the running
/// sessions' ids and names) or else by `label`.
fn sessions_of(
    views: &[DiffView],
    live: &HashMap<String, Option<String>>,
    label: impl Fn(&str) -> Option<String>,
) -> Vec<DiffSession> {
    let mut out: Vec<DiffSession> = Vec::new();
    for v in views {
        if out.iter().any(|s| s.id == v.session_id) {
            continue;
        }
        let (name, running) = match v.session_id.as_deref() {
            Some(id) => match live.get(id) {
                Some(n) => (n.clone().or_else(|| label(id)), true),
                None => (label(id), false),
            },
            None => (None, false),
        };
        out.push(DiffSession {
            id: v.session_id.clone(),
            name,
            live: running,
        });
    }
    out
}

/// Off the main thread (`async`): it takes the diff loop's locks and hands over every
/// listed diff's text.
#[tauri::command]
pub async fn panel_diffs(
    state: State<'_, DiffState>,
    panel: State<'_, crate::panel::PanelState>,
) -> Result<DiffTab, String> {
    Ok(crate::stall::timed(
        "panel_diffs",
        || {
            let views = state.views();
            let live: HashMap<String, Option<String>> = panel.session_names().into_iter().collect();
            DiffTab {
                sessions: sessions_of(&views, &live, |id| state.label(id)),
                views,
                hook_installed: spool::events_dir().is_some_and(|d| d.is_dir()),
                unreadable: *state.unreadable.lock(),
            }
        },
        |t| {
            let bytes: usize = t
                .views
                .iter()
                .map(|v| v.unified.as_ref().map_or(0, String::len))
                .sum();
            format!("views={} diff_bytes={bytes}", t.views.len())
        },
    ))
}

/// Test helpers shared by this module's and `file`'s tests.
#[cfg(test)]
pub(crate) mod testutil {
    use super::*;
    use std::fs;

    pub(crate) fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// A throwaway repository with one committed file. Skips (returns None) where git
    /// is not on the PATH, so the suite still runs on a machine without it.
    pub(crate) fn repo(tag: &str) -> Option<PathBuf> {
        let d = std::env::temp_dir().join(format!("reviewglass-diff-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).ok()?;
        if !git(&d, &["init", "-q", "."]).ok()?.status.success() {
            return None;
        }
        fs::write(d.join("a.txt"), "one\ntwo\nthree\n").ok()?;
        git(&d, &["add", "a.txt"]).ok()?;
        let c = git(
            &d,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "-m",
                "init",
            ],
        )
        .ok()?;
        c.status.success().then_some(d)
    }

    pub(crate) fn event(path: &Path) -> ChangeEvent {
        ChangeEvent {
            ts: 5,
            session_id: Some("s".into()),
            tool: Some("Edit".into()),
            file_path: Some(path.display().to_string()),
            ..ChangeEvent::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::{event, repo, strings};
    use super::*;
    use std::fs;

    /// The panel's commands take these locks. Held across a batch of git calls, they
    /// froze whoever asked for as long as the batch took.
    #[test]
    fn no_lock_is_held_while_a_diff_runs() {
        let s = DiffState::new();
        let mut asked = 0;
        for _ in 0..2 {
            s.absorb_with(
                vec![
                    event(Path::new("E:\\p\\a.rs")),
                    event(Path::new("E:\\p\\b.rs")),
                ],
                |ev, previous| {
                    asked += 1;
                    assert!(s.views.try_lock().is_some());
                    assert!(s.snapshots.try_lock().is_some());
                    assert!(s.labels.try_lock().is_some());
                    assert_eq!(previous.is_some(), asked > 2, "the last copy is handed on");
                    let (view, _) = diff_for_with(ev, &strings(&["*"]), None);
                    (view, Some("text".into()))
                },
            );
        }
        assert_eq!(asked, 4);
        assert_eq!(s.views().len(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn a_command_that_does_not_end_is_given_up_on() {
        let mut cmd = Command::new("cmd");
        // The grandchild keeps the pipes open after the child is ended.
        cmd.args(["/C", "ping -n 15 127.0.0.1"]);
        let t0 = Instant::now();
        let e = output_within(cmd, Duration::from_millis(300)).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        assert!(t0.elapsed() < Duration::from_secs(10));
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "echo out& echo err 1>&2& exit 3"]);
        let o = output_within(cmd, Duration::from_secs(60)).unwrap();
        assert_eq!(o.status.code(), Some(3));
        assert!(String::from_utf8_lossy(&o.stdout).starts_with("out"));
        assert!(String::from_utf8_lossy(&o.stderr).starts_with("err"));
    }

    #[test]
    fn a_root_that_is_no_prefix_is_no_root_whatever_the_letters() {
        assert_eq!(
            strip_root("C:\\Repo", "c:\\repo\\src\\a.rs").as_deref(),
            Some("src\\a.rs")
        );
        assert_eq!(strip_root("C:\\repo", "C:\\repository\\a.rs"), None);
        assert_eq!(strip_root("C:\\repo", "C:\\repo"), None);
        // The cut falls inside an "ä".
        assert_eq!(strip_root("C:\\repo", "E:\\tyäää\\a.rs"), None);
    }

    #[test]
    fn the_denylist_matches_names_not_paths() {
        let d = strings(DEFAULT_DENYLIST);
        for name in [
            ".env",
            ".env.local",
            "server.pem",
            "host.key",
            "id_rsa",
            "prod.tfvars",
            "ID_ED25519",
        ] {
            assert!(denied_by(name, &d), "{name} should be denied");
        }
        for name in [
            "env.rs",
            "keys.rs",
            "identity.rs",
            "main.tf",
            "pemdas.py",
            "README.md",
        ] {
            assert!(!denied_by(name, &d), "{name} should pass");
        }
    }

    #[test]
    fn numstat_is_read_and_binary_is_told_apart() {
        assert!(matches!(
            parse_numstat("3\t1\tsrc/a.rs\n"),
            Some(NumStat::Lines(3, 1))
        ));
        assert!(matches!(
            parse_numstat("-\t-\tlogo.png\n"),
            Some(NumStat::Binary)
        ));
        assert!(parse_numstat("").is_none());
        assert!(parse_numstat("\n").is_none());
    }

    #[test]
    fn relative_paths_ignore_case_and_slashes() {
        let root = Path::new("E:\\Proj\\Repo");
        assert_eq!(
            relative(root, Path::new("e:/proj/repo/src/a.rs")).as_deref(),
            Some("src\\a.rs")
        );
        assert_eq!(relative(root, Path::new("E:\\Other\\a.rs")), None);
        assert_eq!(relative(root, Path::new("E:\\Proj\\Repo")), None);
    }

    #[test]
    fn a_tracked_edit_is_a_changed_view_with_counts() {
        let Some(d) = repo("tracked") else { return };
        let f = d.join("a.txt");
        fs::write(&f, "one\n2\nthree\nfour\n").unwrap();
        let v = diff_for(&event(&f), &strings(DEFAULT_DENYLIST));
        assert_eq!(v.status, DiffStatus::Changed, "{:?}", v.reason);
        assert_eq!((v.added, v.removed), (Some(2), Some(1)));
        assert_eq!(v.display_path, "a.txt");
        let u = v.unified.unwrap();
        assert!(
            u.contains("-two") && u.contains("+2") && u.contains("+four"),
            "{u}"
        );
        assert!(v.repo_root.is_some());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_tracked_files_diff_past_the_cap_is_named_not_shown() {
        let Some(root) = repo("big-diff") else { return };
        let f = root.join("a.txt");
        // One line per number: a rewrite of the file is a diff of it twice over.
        let lines = |tag: &str| -> String {
            (0..20_000)
                .map(|i| format!("{tag} line {i} of a file\n"))
                .collect()
        };
        fs::write(&f, lines("new")).unwrap();
        let g = |args: &[&str]| assert!(git(&root, args).unwrap().status.success());
        g(&["add", "a.txt"]);
        let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
        g(&[&who[..], &["commit", "-q", "-m", "big"]].concat());
        fs::write(&f, lines("other")).unwrap();
        let (v, text) = diff_for_with(&event(&f), &[], None);
        assert_eq!(v.status, DiffStatus::TooLarge);
        assert!(v.unified.is_none() && v.fresh.is_empty());
        let why = v.reason.unwrap();
        assert!(why.contains("+20000") && why.contains("too large"), "{why}");
        assert_eq!(text.is_some(), read_text(&f).is_ok());
        // A small edit of the same file is shown as ever.
        fs::write(&f, lines("new") + "one more\n").unwrap();
        let v = diff_for(&event(&f), &[]);
        assert_eq!(v.status, DiffStatus::Changed);
        assert_eq!((v.added, v.removed), (Some(1), Some(0)));
    }

    #[test]
    fn a_new_file_is_shown_as_an_addition() {
        let Some(d) = repo("new") else { return };
        fs::create_dir_all(d.join("src")).unwrap();
        let f = d.join("src").join("b.rs");
        fs::write(&f, "fn main() {}\n// two\n").unwrap();
        let v = diff_for(&event(&f), &[]);
        assert_eq!(v.status, DiffStatus::Untracked);
        assert_eq!((v.added, v.removed), (Some(2), Some(0)));
        assert_eq!(v.display_path, "src\\b.rs");
        let u = v.unified.unwrap();
        assert!(
            u.starts_with(
                "--- /dev/null\n+++ b/src/b.rs\n@@ -0,0 +1,2 @@\n+fn main() {}\n+// two\n"
            ),
            "{u}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unchanged_missing_denied_binary_and_outside() {
        let Some(d) = repo("cases") else { return };
        let deny = strings(DEFAULT_DENYLIST);
        // Written back identical.
        let v = diff_for(&event(&d.join("a.txt")), &deny);
        assert_eq!(v.status, DiffStatus::Unchanged);
        // Deleted after the edit.
        let gone = d.join("gone.txt");
        let v = diff_for(&event(&gone), &deny);
        assert_eq!(v.status, DiffStatus::Missing);
        // Denied before git is asked, even though the file exists.
        let env = d.join(".env");
        fs::write(&env, "SECRET=1\n").unwrap();
        let v = diff_for(&event(&env), &deny);
        assert_eq!(v.status, DiffStatus::Denied);
        assert!(v.unified.is_none() && v.added.is_none());
        // A new binary file.
        let bin = d.join("blob.bin");
        fs::write(&bin, [0u8, 1, 2, 0, 3]).unwrap();
        let v = diff_for(&event(&bin), &deny);
        assert_eq!(v.status, DiffStatus::Binary);
        // Outside any repository.
        let out = std::env::temp_dir().join(format!("reviewglass-outside-{}", std::process::id()));
        fs::create_dir_all(&out).unwrap();
        let loose = out.join("loose.txt");
        fs::write(&loose, "x\n").unwrap();
        let v = diff_for(&event(&loose), &deny);
        assert!(
            matches!(v.status, DiffStatus::NotInRepo),
            "a temp dir inside a repository would break this test: {:?} {:?}",
            v.status,
            v.reason
        );
        let _ = fs::remove_dir_all(&out);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn outside_a_repository_the_previous_edit_is_the_baseline() {
        let deny = strings(DEFAULT_DENYLIST);
        let out = std::env::temp_dir().join(format!("reviewglass-baseline-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        fs::create_dir_all(&out).unwrap();
        let f = out.join("phase1.py");
        // First sighting: the whole file, new to us.
        fs::write(&f, "import os\nprint(1)\n").unwrap();
        let (v, text) = diff_for_with(&event(&f), &deny, None);
        assert_eq!(v.status, DiffStatus::NotInRepo, "{:?}", v.reason);
        assert_eq!(v.baseline, Some(Baseline::WholeFile));
        assert_eq!((v.added, v.removed), (Some(2), Some(0)));
        assert!(v.unified.as_deref().unwrap().starts_with(
            "--- /dev/null\n+++ b/phase1.py\n@@ -0,0 +1,2 @@\n+import os\n+print(1)\n"
        ));
        assert_eq!(text.as_deref(), Some("import os\nprint(1)\n"));
        // The next edit: what it brought, against the remembered copy.
        fs::write(&f, "import os\nimport sys\nprint(2)\n").unwrap();
        let (v, text) = diff_for_with(&event(&f), &deny, Some("import os\nprint(1)\n"));
        assert_eq!(v.status, DiffStatus::NotInRepo);
        assert_eq!(v.baseline, Some(Baseline::LastEdit));
        assert_eq!((v.added, v.removed), (Some(2), Some(1)));
        let u = v.unified.unwrap();
        assert!(
            u.starts_with("--- a/phase1.py\n+++ b/phase1.py\n@@ "),
            "{u}"
        );
        assert!(
            u.contains("+import sys\n") && u.contains("-print(1)\n") && u.contains("+print(2)\n"),
            "{u}"
        );
        assert_eq!(text.as_deref(), Some("import os\nimport sys\nprint(2)\n"));
        // Written back identical: nothing to show, and the reason says so.
        let (v, _) = diff_for_with(&event(&f), &deny, Some("import os\nimport sys\nprint(2)\n"));
        assert_eq!(v.baseline, Some(Baseline::LastEdit));
        assert!(v.unified.is_none() && v.added.is_none());
        assert_eq!(
            v.reason.as_deref(),
            Some("no change since the previous edit")
        );
        let _ = fs::remove_dir_all(&out);
    }

    #[test]
    fn an_untracked_files_second_edit_is_measured_from_its_first() {
        let Some(d) = repo("untracked-twice") else {
            return;
        };
        let f = d.join("new.rs");
        fs::write(&f, "fn a() {}\n").unwrap();
        let (v, text) = diff_for_with(&event(&f), &[], None);
        assert_eq!(
            (v.status, v.baseline),
            (DiffStatus::Untracked, Some(Baseline::WholeFile))
        );
        fs::write(&f, "fn a() {}\nfn b() {}\n").unwrap();
        let (v, _) = diff_for_with(&event(&f), &[], text.as_deref());
        assert_eq!(
            (v.status, v.baseline),
            (DiffStatus::Untracked, Some(Baseline::LastEdit))
        );
        assert_eq!((v.added, v.removed), (Some(1), Some(0)));
        assert!(v.unified.unwrap().contains("+fn b() {}\n"));
        // A tracked file is measured from HEAD; its working copy is still remembered,
        // for the next edit's fresh lines.
        let (v, text) = diff_for_with(&event(&d.join("a.txt")), &[], None);
        assert_eq!(v.baseline, Some(Baseline::Head));
        assert_eq!(text.as_deref(), Some("one\ntwo\nthree\n"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_state_remembers_a_file_git_cannot_diff_between_edits() {
        let out = std::env::temp_dir().join(format!("reviewglass-absorb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        fs::create_dir_all(&out).unwrap();
        let f = out.join("loose.txt");
        fs::write(&f, "one\n").unwrap();
        let s = DiffState::new();
        s.absorb(vec![event(&f)], &[]);
        assert_eq!(s.views()[0].baseline, Some(Baseline::WholeFile));
        assert_eq!(
            s.snapshots
                .lock()
                .get(&f.display().to_string())
                .map(String::as_str),
            Some("one\n")
        );
        fs::write(&f, "one\ntwo\n").unwrap();
        // A burst: two events for the path, the last wins, one diff.
        s.absorb(vec![event(&f), event(&f)], &[]);
        let views = s.views();
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].baseline, Some(Baseline::LastEdit));
        assert_eq!((views[0].added, views[0].removed), (Some(1), Some(0)));
        let _ = fs::remove_dir_all(&out);
    }

    #[test]
    fn fresh_lines_are_the_inserted_lines_by_content_not_line_ending() {
        assert_eq!(fresh_lines("a\nb\nc\n", "a\nx\nb\nc\ny\n"), vec![2, 5]);
        // A changed line is new; a removed one is not counted.
        assert_eq!(fresh_lines("a\nb\nc\n", "a\nB\n"), vec![2]);
        // The same lines with CRLF endings bring nothing.
        assert!(fresh_lines("a\r\nb\r\n", "a\nb\n").is_empty());
        assert_eq!(fresh_lines("", "one\ntwo\n"), vec![1, 2]);
    }

    #[test]
    fn a_tracked_files_latest_edit_stands_out_from_older_uncommitted_work() {
        let Some(d) = repo("fresh") else { return };
        let f = d.join("a.txt");
        // First edit: line 2 changed. First sighting: every added line is fresh.
        fs::write(&f, "one\n2\nthree\n").unwrap();
        let (v, text) = diff_for_with(&event(&f), &[], None);
        assert_eq!(v.status, DiffStatus::Changed, "{:?}", v.reason);
        assert_eq!(v.fresh, vec![2]);
        assert!(!v.fresh_from_previous);
        assert_eq!(text.as_deref(), Some("one\n2\nthree\n"));
        // Second edit: a line appended. The HEAD diff has both changes; only the
        // appended line is fresh.
        fs::write(&f, "one\n2\nthree\nfour\n").unwrap();
        let (v, text) = diff_for_with(&event(&f), &[], text.as_deref());
        assert_eq!((v.added, v.removed), (Some(2), Some(1)));
        assert_eq!(v.fresh, vec![4]);
        assert!(v.fresh_from_previous);
        // Written back as committed: unchanged against HEAD, and nothing fresh.
        fs::write(&f, "one\ntwo\nthree\n").unwrap();
        let (v, _) = diff_for_with(&event(&f), &[], text.as_deref());
        assert_eq!(v.status, DiffStatus::Unchanged);
        assert_eq!(v.fresh, vec![2]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn outside_a_repository_the_fresh_lines_follow_the_baseline() {
        let out = std::env::temp_dir().join(format!("reviewglass-freshout-{}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        fs::create_dir_all(&out).unwrap();
        let f = out.join("clean.py");
        fs::write(&f, "import os\nprint(1)\n").unwrap();
        let (v, text) = diff_for_with(&event(&f), &[], None);
        assert_eq!(v.baseline, Some(Baseline::WholeFile));
        assert_eq!(v.fresh, vec![1, 2]);
        assert!(!v.fresh_from_previous);
        fs::write(&f, "import os\nimport sys\nprint(2)\n").unwrap();
        let (v, _) = diff_for_with(&event(&f), &[], text.as_deref());
        assert_eq!(v.baseline, Some(Baseline::LastEdit));
        assert_eq!(v.fresh, vec![2, 3]);
        assert!(v.fresh_from_previous);
        let _ = fs::remove_dir_all(&out);
    }

    #[test]
    fn the_state_remembers_a_tracked_file_between_edits() {
        let Some(d) = repo("fresh-state") else { return };
        let f = d.join("a.txt");
        fs::write(&f, "one\n2\nthree\n").unwrap();
        let s = DiffState::new();
        s.absorb(vec![event(&f)], &[]);
        assert_eq!(s.views()[0].fresh, vec![2]);
        fs::write(&f, "zero\none\n2\nthree\n").unwrap();
        s.absorb(vec![event(&f)], &[]);
        let v = &s.views()[0];
        assert_eq!(v.baseline, Some(Baseline::Head));
        assert_eq!(v.fresh, vec![1]);
        assert!(v.fresh_from_previous);
        let _ = fs::remove_dir_all(&d);
    }

    /// A view with only what the list logic reads.
    fn stub(path: &str, session: Option<&str>, aside: bool) -> DiffView {
        DiffView {
            path: path.into(),
            display_path: path.into(),
            place: String::new(),
            aside,
            repo_root: None,
            status: DiffStatus::NotInRepo,
            baseline: None,
            unified: None,
            added: None,
            removed: None,
            fresh: Vec::new(),
            fresh_from_previous: false,
            at_ms: 0,
            session_id: session.map(str::to_string),
            tool: None,
            reason: None,
        }
    }

    #[test]
    fn a_busy_session_cannot_push_a_quiet_ones_edits_out() {
        // Newest first: the quiet session's one edit is the oldest of them all.
        let mut views: Vec<DiffView> = (0..KEEP_PER_SESSION + 40)
            .map(|i| stub(&format!("busy{i}"), Some("busy"), false))
            .collect();
        // The busy session's scratch files have slots of their own.
        views.extend((0..10).map(|i| stub(&format!("scratch{i}"), Some("busy"), true)));
        views.push(stub("lukitus.ts", Some("quiet"), false));
        trim(&mut views);
        let count = |sess: &str, aside: bool| {
            views
                .iter()
                .filter(|v| v.session_id.as_deref() == Some(sess) && v.aside == aside)
                .count()
        };
        assert_eq!(count("busy", false), KEEP_PER_SESSION);
        assert_eq!(count("busy", true), 10);
        assert_eq!(count("quiet", false), 1, "the quiet session's file stays");
        // The newest of the busy session's are the ones kept.
        assert_eq!(views[0].path, "busy0");

        // And a total cap over every session.
        let mut many: Vec<DiffView> = (0..KEEP_TOTAL + 50)
            .map(|i| stub(&format!("f{i}"), Some(&format!("s{}", i % 20)), false))
            .collect();
        trim(&mut many);
        assert_eq!(many.len(), KEEP_TOTAL);
        assert_eq!(many[0].path, "f0");
    }

    #[test]
    fn remembered_copies_stay_within_their_budget_newest_first() {
        let views = vec![
            stub("a", None, false),
            stub("b", None, false),
            stub("c", None, false),
        ];
        let mut snaps: HashMap<String, String> = ["a", "b", "c"]
            .iter()
            .map(|p| (p.to_string(), "x".repeat(40)))
            .collect();
        within_budget(&views, &mut snaps, 100);
        let mut kept: Vec<&str> = snaps.keys().map(String::as_str).collect();
        kept.sort();
        assert_eq!(kept, ["a", "b"], "the oldest view's copy goes");
    }

    #[test]
    fn an_agents_own_files_are_set_aside_and_the_projects_are_not() {
        let roots = [
            r"c:\users\k\appdata\local\temp\claude".to_string(),
            r"c:\users\k\.claude".to_string(),
        ];
        let aside = |p: &str| is_aside_under(p, &roots);
        assert!(aside(
            r"C:\Users\K\AppData\Local\Temp\claude\E--p\1234\scratchpad\g\TULOS.md"
        ));
        assert!(aside("C:/Users/K/.claude/projects/p/memory/MEMORY.md"));
        assert!(!aside(
            r"E:\projects\sunrisesoftware\fysiologia-tutkimus\src\lukitus.ts"
        ));
        // A sibling that only starts with the same letters is not under the root.
        assert!(!aside(r"C:\Users\K\.claude-backup\x.md"));
        assert!(!aside(r"C:\Users\K\AppData\Local\Temp\claude"));
        // The real roots are canonical and lower-case.
        assert!(aside_roots()
            .iter()
            .all(|r| *r == r.to_lowercase() && !r.starts_with(r"\\?\")));
    }

    #[test]
    fn a_files_place_names_its_project_and_folder() {
        assert_eq!(
            place_in_repo("fysiologia-tutkimus", r"src\lukitus.ts"),
            "fysiologia-tutkimus/src"
        );
        assert_eq!(place_in_repo("reviewglass", "README.md"), "reviewglass");
        assert_eq!(place_in_repo("", "a/b/c.rs"), "a/b");
        assert_eq!(
            place_outside(Path::new(r"C:\Users\K\reviewglass-live\clean.py")),
            "K/reviewglass-live"
        );
        assert_eq!(place_outside(Path::new(r"C:\x.txt")), "");
    }

    #[test]
    fn a_worktree_is_named_by_its_repository() {
        let Some(d) = repo("place") else { return };
        let wt = d.with_file_name(format!("{}-wt", d.file_name().unwrap().to_string_lossy()));
        let _ = fs::remove_dir_all(&wt);
        let wt_s = wt.display().to_string();
        let added = git(&d, &["worktree", "add", "-q", "-b", "wt-branch", &wt_s]);
        if !added.map(|o| o.status.success()).unwrap_or(false) {
            let _ = fs::remove_dir_all(&d);
            return;
        }
        fs::create_dir_all(wt.join("src")).unwrap();
        let f = wt.join("src").join("new.rs");
        fs::write(&f, "fn main() {}\n").unwrap();
        let (v, _) = diff_for_with(&event(&f), &[], None);
        let repo_name = d.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(v.place, format!("{repo_name}/src"));
        assert_eq!(v.display_path, r"src\new.rs");
        // The main working tree names itself the same way.
        let (v, _) = diff_for_with(&event(&d.join("a.txt")), &[], None);
        assert_eq!(v.place, repo_name);
        let _ = git(&d, &["worktree", "remove", "--force", &wt_s]);
        let _ = fs::remove_dir_all(&wt);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sessions_are_listed_once_newest_edit_first_named_live_or_by_label() {
        let views = vec![
            stub("a", Some("s2"), false),
            stub("b", Some("s1"), false),
            stub("c", Some("s2"), true),
            stub("d", None, false),
            stub("e", Some("s3"), false),
        ];
        let live: HashMap<String, Option<String>> = [
            ("s1".to_string(), Some("Atlas: huone".to_string())),
            ("s2".to_string(), None),
        ]
        .into_iter()
        .collect();
        let label = |id: &str| (id != "s1").then(|| format!("folder-{id}"));
        let got = sessions_of(&views, &live, label);
        let session = |id: Option<&str>, name: Option<&str>, live: bool| DiffSession {
            id: id.map(str::to_string),
            name: name.map(str::to_string),
            live,
        };
        let want = vec![
            session(Some("s2"), Some("folder-s2"), true),
            session(Some("s1"), Some("Atlas: huone"), true),
            session(None, None, false),
            session(Some("s3"), Some("folder-s3"), false),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn a_session_is_named_from_its_transcript_or_else_its_folder() {
        let d = std::env::temp_dir().join(format!("reviewglass-label-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sess-9").join("subagents")).unwrap();
        fs::write(
            d.join("sess-9.jsonl"),
            "{\"type\":\"custom-title\",\"customTitle\":\"Diff by session\",\"sessionId\":\"sess-9\"}\n",
        )
        .unwrap();
        let agent = d.join("sess-9").join("subagents").join("agent-1.jsonl");
        fs::write(&agent, "{\"isSidechain\":true}\n").unwrap();
        // A subagent's edit: its own transcript has no title, the parent's has.
        let ev = ChangeEvent {
            session_id: Some("sess-9-label-test".into()),
            transcript_path: Some(agent.display().to_string()),
            cwd: Some(r"E:\projects\x\my-folder".into()),
            ..ChangeEvent::default()
        };
        assert_eq!(label_for(&ev).as_deref(), Some("Diff by session"));
        // No transcript to read: the folder's name.
        let ev = ChangeEvent {
            session_id: Some("sess-unknown-label-test".into()),
            cwd: Some(r"E:\projects\x\my-folder".into()),
            ..ChangeEvent::default()
        };
        assert_eq!(label_for(&ev).as_deref(), Some("my-folder"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_state_starts_with_the_hour_the_hook_keeps() {
        let s = DiffState::new();
        assert!(s.views().is_empty());
        let hour_ago = now_ms() - spool::EVENT_TTL.as_millis() as u64;
        assert!(s.since_ms <= hour_ago && s.since_ms + 5_000 > hour_ago);
    }
}
