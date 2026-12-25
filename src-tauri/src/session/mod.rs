//! Session source (rg.session-source): the boundary where the two Claude Code surfaces
//! are reconciled into one list of sessions.
//!
//! v1 ships both implementations, not one plus a fallback (adr.rg.003). statusLine runs
//! in the terminal CLI only, so `ClaudeStatusLineSource` reaches CLI sessions through
//! the spool, and `ClaudeTranscriptSource` reads the JSONL under `~/.claude/projects/`,
//! which is the only channel reaching a Desktop session at all — and the only place
//! `entrypoint` says which surface a session lives on.
//!
//! Consumers see one `Vec<SessionSnapshot>` and never learn which channel a session came
//! down. That is the whole point of the boundary: a Codex adapter, or a Claude Code that
//! starts running statusLine on Desktop, changes this module and nothing else.

pub mod payload;
pub mod snapshot;
pub mod transcript;

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use snapshot::{Origin, SessionSnapshot, Surface};

use crate::spool;
use payload::SpoolRecord;

/// How long after its last write a session is still considered live.
///
/// Claude Code writes no close record on either channel, so age is the only signal a
/// session ended. Ten minutes is long enough that a session sitting idle while its user
/// thinks does not vanish from the panel, and short enough that yesterday's work does
/// not crowd it.
pub const LIVE_TTL: Duration = Duration::from_secs(10 * 60);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Everything one read of both channels found, including what it could not read.
#[derive(Debug, Default)]
pub struct Reading {
    pub sessions: Vec<SessionSnapshot>,
    /// True once the collector has ever written a session record. The panel needs this
    /// to tell "no CLI session is running" from "the collector is not installed" — two
    /// empty tables with entirely different remedies.
    pub collector_installed: bool,
    /// Session files that could not be parsed on this pass. Reported rather than hidden:
    /// a session the panel silently drops looks identical to a session that ended. A
    /// file last written before `LIVE_TTL` is an ended session's and is not counted.
    pub unreadable: usize,
}

/// Read both channels and reconcile them.
pub fn read_all() -> Reading {
    read_in(
        spool::sessions_dir().as_deref(),
        transcript::projects_dir().as_deref(),
    )
}

/// `read_all` over given directories.
fn read_in(spool_sessions: Option<&Path>, projects: Option<&Path>) -> Reading {
    let mut reading = Reading::default();

    let mut from_status: HashMap<String, SessionSnapshot> = HashMap::new();
    let cutoff = now_ms().saturating_sub(LIVE_TTL.as_millis() as u64);

    if let Some(dir) = spool_sessions {
        if let Ok(entries) = fs::read_dir(dir) {
            reading.collector_installed = true;
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                // The collector writes the file after it takes `observed_at_ms`, so a
                // file last written before the cutoff holds an observation from before
                // it too. The time comes with the listing: an ended session's record
                // costs no open and no parse.
                let written = entry
                    .metadata()
                    .ok()
                    .as_ref()
                    .and_then(transcript::modified_ms);
                if written.is_some_and(|w| w < cutoff) {
                    continue;
                }
                match read_spool_record(&path) {
                    Some(record) => {
                        if record.observed_at_ms < cutoff {
                            continue;
                        }
                        let Some(id) = record.status.session_id.clone() else {
                            continue;
                        };
                        let snap = SessionSnapshot::from_status_line(
                            id.clone(),
                            record.observed_at_ms,
                            &record.status,
                        );
                        // Two records for one id should not happen; if it does, the
                        // newer observation is the one worth keeping.
                        from_status
                            .entry(id)
                            .and_modify(|existing| {
                                if snap.observed_at_ms > existing.observed_at_ms {
                                    *existing = snap.clone();
                                }
                            })
                            .or_insert(snap);
                    }
                    None => reading.unreadable += 1,
                }
            }
        }
    }

    let mut from_transcript: HashMap<String, SessionSnapshot> = projects
        .map(|p| transcript::recent(p, LIVE_TTL))
        .unwrap_or_default()
        .into_iter()
        .map(|f| {
            let s = f.into_snapshot();
            (s.session_id.clone(), s)
        })
        .collect();

    let mut ids: Vec<String> = from_status.keys().cloned().collect();
    for id in from_transcript.keys() {
        if !from_status.contains_key(id) {
            ids.push(id.clone());
        }
    }

    for id in ids {
        let Some(mut s) =
            SessionSnapshot::merge(from_status.remove(&id), from_transcript.remove(&id))
        else {
            continue;
        };
        // A session can be reporting statusLine while its transcript sits outside the
        // window the scan covers — the scan is for finding sessions, and this one was
        // already found. Its payload names its own transcript, so the surface is read
        // straight from the file rather than left unknown for want of a scan hit.
        if s.surface == Surface::Unknown {
            if let Some(path) = s.transcript_path.clone() {
                if let Some(facts) = transcript::read_facts(std::path::Path::new(&path)) {
                    s.surface = facts.surface;
                    s.cwd = s.cwd.or(facts.cwd);
                    s.version = s.version.or(facts.version);
                }
            }
        }
        reading.sessions.push(s);
    }
    // Busiest first: the panel's question is "which session is eating my limit", and the
    // answer should not need sorting by hand.
    reading
        .sessions
        .sort_by_key(|s| std::cmp::Reverse(s.observed_at_ms));
    reading
}

/// Read one spool record, retrying once. A file caught mid-rename is the normal case,
/// not an error: the collector writes atomically, so the retry sees the finished file.
fn read_spool_record(path: &std::path::Path) -> Option<SpoolRecord> {
    for attempt in 0..2 {
        if let Ok(bytes) = fs::read(path) {
            if let Ok(record) = serde_json::from_slice::<SpoolRecord>(&bytes) {
                return Some(record);
            }
        }
        if attempt == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn ttl_is_long_enough_to_survive_thinking_and_short_enough_to_forget_yesterday() {
        assert!(LIVE_TTL >= Duration::from_secs(5 * 60));
        assert!(LIVE_TTL <= Duration::from_secs(30 * 60));
    }

    /// Prints what both channels see on this machine right now. Ignored by default
    /// because it asserts nothing about a machine it cannot control; run it with
    /// `cargo test -- --ignored --nocapture live_reading` when the panel looks wrong and
    /// you need to know whether the fault is in the reading or in the rendering.
    #[test]
    #[ignore = "diagnostic: reads this machine's real sessions"]
    fn live_reading() {
        read_all();
        let t = std::time::Instant::now();
        let r = read_all();
        println!(
            "second pass {:.1} ms; collector_installed={} unreadable={} sessions={}",
            t.elapsed().as_secs_f64() * 1000.0,
            r.collector_installed,
            r.unreadable,
            r.sessions.len()
        );
        for s in &r.sessions {
            println!(
                "  {:8} {:?} {:?} model={:?} cost={:?} ctx={:?} quota={}",
                &s.session_id[..s.session_id.len().min(8)],
                s.surface,
                s.origin,
                s.model_name.as_deref().unwrap_or("-"),
                s.cost_usd,
                s.context_used_pct,
                s.rate_limits.is_some()
            );
        }
    }

    /// A spool and a projects directory of a test's own.
    fn dirs_for(tag: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("rg-read-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (spool, projects) = (root.join("sessions"), root.join("projects"));
        fs::create_dir_all(&spool).unwrap();
        fs::create_dir_all(projects.join("E--p")).unwrap();
        (spool, projects)
    }

    /// A session record as the collector writes it, observed and last written `ago`.
    fn record(spool: &Path, id: &str, ago: Duration) -> PathBuf {
        let at = SystemTime::now() - ago;
        let ms = at.duration_since(UNIX_EPOCH).unwrap().as_millis();
        let p = spool.join(format!("{id}.json"));
        fs::write(
            &p,
            format!(
                r#"{{"observed_at_ms":{ms},"status":{{"session_id":"{id}","cwd":"E:/p","version":"2.1.268","model":{{"id":"m","display_name":"Opus"}},"cost":{{"total_cost_usd":1.5}},"context_window":{{"used_percentage":5}},"rate_limits":{{"five_hour":{{"used_percentage":7.0,"resets_at":1789147800}}}}}}}}"#
            ),
        )
        .unwrap();
        touch(&p, at);
        p
    }

    fn touch(p: &Path, at: SystemTime) {
        fs::File::options()
            .write(true)
            .open(p)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }

    #[test]
    fn only_a_record_written_within_the_ttl_is_opened() {
        let (spool, projects) = dirs_for("ttl");
        let min = |m: u64| Duration::from_secs(m * 60);
        record(&spool, "live", min(9));
        record(&spool, "ended", min(11));
        // A recent file with an old observation: the observation still decides.
        let p = record(&spool, "old-observation", min(11));
        touch(&p, SystemTime::now());
        // Unreadable: the old one is never opened, the recent one is reported.
        let p = spool.join("old-garbage.json");
        fs::write(&p, "not json").unwrap();
        touch(&p, SystemTime::now() - min(11));
        fs::write(spool.join("new-garbage.json"), "not json").unwrap();

        let r = read_in(Some(&spool), Some(&projects));
        let ids: Vec<&str> = r.sessions.iter().map(|s| s.session_id.as_str()).collect();
        assert_eq!(ids, ["live"]);
        assert!(r.sessions[0].rate_limits.is_some());
        assert_eq!(r.unreadable, 1);
        let _ = fs::remove_dir_all(spool.parent().unwrap());
    }

    /// "No CLI session is running" and "the collector is not installed" stay apart when
    /// every record has been pruned.
    #[test]
    fn an_emptied_spool_is_still_an_installed_collector() {
        let (spool, projects) = dirs_for("empty");
        let r = read_in(Some(&spool), Some(&projects));
        assert!(r.collector_installed && r.sessions.is_empty());
        let r = read_in(Some(&spool.join("absent")), Some(&projects));
        assert!(!r.collector_installed);
        let _ = fs::remove_dir_all(spool.parent().unwrap());
    }

    /// What one two-second pass costs after weeks of use: 500 old records, 5 live ones,
    /// and 5 live transcripts of a megabyte. Ignored: it asserts nothing about time.
    /// `cargo test --release --lib -- --ignored --nocapture one_pass_after_weeks`
    #[test]
    #[ignore = "bench: prints timings"]
    fn one_pass_after_weeks() {
        let (spool, projects) = dirs_for("bench");
        for i in 0..500 {
            record(&spool, &format!("old-{i}"), Duration::from_secs(48 * 3600));
        }
        for i in 0..5 {
            record(&spool, &format!("live-{i}"), Duration::from_secs(5));
            let line = format!(
                r#"{{"type":"assistant","sessionId":"live-{i}","entrypoint":"cli","cwd":"E:/p","message":{{"content":"{}"}}}}"#,
                "x".repeat(1500)
            );
            let body = format!("{line}\n").repeat((1 << 20) / line.len());
            fs::write(projects.join("E--p").join(format!("live-{i}.jsonl")), body).unwrap();
        }
        let mut ms = Vec::new();
        for _ in 0..31 {
            let t = std::time::Instant::now();
            let r = read_in(Some(&spool), Some(&projects));
            ms.push(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(r.sessions.len(), 5);
        }
        let first = ms.remove(0);
        ms.sort_by(f64::total_cmp);
        println!(
            "one pass: first {first:.2} ms, median {:.2} ms, worst {:.2} ms",
            ms[15], ms[29]
        );
        let _ = fs::remove_dir_all(spool.parent().unwrap());
    }

    #[test]
    fn reading_both_channels_never_panics_on_a_machine_with_neither() {
        // The fresh-install path: no spool, possibly no ~/.claude at all.
        let r = read_all();
        assert!(r.sessions.len() < 10_000);
    }
}
