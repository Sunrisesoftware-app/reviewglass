//! File spool (rg.spool): the whole inter-process boundary.
//!
//! The collectors write here and the app reads. Plain files under the user profile —
//! no network listener, no localhost port, no IPC socket (adr.rg.004). N writers, one
//! reader, no locking: session records are replaced whole by an atomic rename, and
//! change events are separate files named so two writers cannot collide.
//!
//! This module is shared by the app and by the collector binaries, so both agree on
//! where the spool is without either configuring the other.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a change event stays in `spool/events` when no app reads it: the hook
/// prunes anything older on every run, and the app picks up what is younger when it
/// starts (adr.rg.024), so an edit made in the hour before the start is not lost. An
/// hour is short enough that a spool nobody reads stays a handful of files.
pub const EVENT_TTL: Duration = Duration::from_secs(60 * 60);

/// How long a session record stays in `spool/sessions` after its last write. The app
/// shows a session for ten minutes after that (`session::LIVE_TTL`), so nothing reads a
/// record this old; a session that goes on after a longer pause writes its record whole
/// again on its next status line. The statusLine collector prunes on every run.
pub const SESSION_TTL: Duration = Duration::from_secs(24 * 60 * 60);

/// Whether a file name in the spool is one a collector writes: a finished `.json`, or
/// the `.tmp<pid>` that `write_atomic` leaves when the process is killed before the
/// rename. A prune touches nothing else.
pub fn is_collector_file(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((_, "json")) => true,
        Some((_, ext)) => ext
            .strip_prefix("tmp")
            .is_some_and(|pid| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// `~/.reviewglass/spool`: under the profile root, beside the collectors' binaries,
/// and deliberately **not** under AppData.
///
/// The Claude desktop app is a packaged (MSIX) application, and Windows virtualises
/// AppData for a packaged process and every child it starts: a directory such a
/// process creates under `%APPDATA%` lands in
/// `%LOCALAPPDATA%\Packages\Claude_…\LocalCache\Roaming` instead, visible only to
/// processes with the same package identity. The Desktop Code tab's sessions, and the
/// collectors they run, are such children; the app launched from its shortcut is not.
/// With the spool under AppData the two never met (measured 18.9.2026: a Desktop
/// session's hook events sat in the package cache while the app read an empty real
/// `Roaming`). The profile root is not virtualised — `~/.claude` proves it daily.
pub fn dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".reviewglass").join("spool"))
}

pub fn sessions_dir() -> Option<PathBuf> {
    dir().map(|d| d.join("sessions"))
}

pub fn events_dir() -> Option<PathBuf> {
    dir().map(|d| d.join("events"))
}

/// Replace a file's contents in one step: write a temp file beside it, then rename.
/// A reader either sees the old file or the new one, never a half-written one — which
/// is what lets the watcher run without locking.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // The pid keeps two collectors writing the same session (which should not happen,
    // but costs nothing to survive) from sharing a temp file.
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// A session id as it arrives from Claude Code, reduced to something safe to use as a
/// file name. Returns `None` for an id with no usable characters at all, so a garbled
/// payload cannot write to a path of its choosing.
pub fn safe_file_stem(id: &str) -> Option<String> {
    let s: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(128)
        .collect();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_stem_keeps_uuids_and_refuses_paths() {
        assert_eq!(
            safe_file_stem("b99e7a1f-b52d-42f8-b3db-7858547ccca7").as_deref(),
            Some("b99e7a1f-b52d-42f8-b3db-7858547ccca7")
        );
        assert_eq!(
            safe_file_stem("../../etc/passwd").as_deref(),
            Some("etcpasswd")
        );
        assert_eq!(safe_file_stem("..").as_deref(), None);
        assert_eq!(safe_file_stem("").as_deref(), None);
    }

    #[test]
    fn only_a_collectors_own_files_are_known_as_such() {
        assert!(is_collector_file("b99e7a1f-b52d.json"));
        assert!(is_collector_file("b99e7a1f-b52d.tmp4242"));
        for other in ["notes.txt", "json", "a.tmp", "a.tmpfile", "a.json.bak"] {
            assert!(!is_collector_file(other), "{other}");
        }
    }

    #[test]
    fn atomic_write_leaves_no_temp_behind() {
        let d = std::env::temp_dir().join(format!("reviewglass-spool-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let f = d.join("a.json");
        write_atomic(&f, b"{\"a\":1}").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "{\"a\":1}");
        write_atomic(&f, b"{\"a\":2}").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "{\"a\":2}");
        let strays: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains("tmp"))
            .collect();
        assert!(strays.is_empty(), "temp files left behind: {strays:?}");
        let _ = fs::remove_dir_all(&d);
    }
}
