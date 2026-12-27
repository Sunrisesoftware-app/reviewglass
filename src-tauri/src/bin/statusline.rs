//! ReviewGlass statusLine collector (rg.statusline-collector).
//!
//! Claude Code runs this with its status-line JSON on stdin. It writes the payload into
//! the spool and prints a status line. Both halves matter: `statusLine` is a
//! single-value setting, so ReviewGlass takes over the user's status line entirely, and
//! a run that prints nothing leaves the line blank.
//!
//! Three rules, in order of importance:
//!   1. Always print a line. Even with no input, no spool, and no parse.
//!   2. Always exit 0. A non-zero exit is a visible fault in someone's session for the
//!      sake of a display-only feature.
//!   3. Be fast. It runs on every assistant message, inside a 300 ms debounce.
//!
//! After the line is out and the record stored, it removes the records of sessions that
//! ended more than a day ago (`spool::SESSION_TTL`): it runs whether or not the app
//! does, so it keeps its own directory small, as the hook collector does with events.
//!
//! It is a binary rather than a shell script on purpose. The spec describes it as a
//! script, but on Windows Claude Code runs status-line commands through Git Bash when
//! installed and PowerShell otherwise, and Git Bash eats unquoted backslashes in
//! Windows paths — a fragility the spec itself warns about. A native binary invoked
//! directly has no shell in the path at all, and starts in single-digit milliseconds.
//!
//! A status line of the user's own, kept at Connect and chosen to be chained
//! (adr.rg.038), is run here with the same input, through the shell Claude Code would
//! have used, and its output is the line printed. If it fails, prints nothing or takes
//! longer than `CHAIN_TIMEOUT`, ReviewGlass's own line is printed instead.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reviewglass_lib::session::payload::{SpoolRecord, StatusLine};
use reviewglass_lib::{integration, spool};

/// How long a chained status line of the user's own may take before ReviewGlass's own
/// line stands in for it. It is there for a command that never ends, not to hurry a slow
/// one: Claude Code sets no limit of its own. At 1.5 s the user's line was lost on a clean
/// Windows without Git Bash, where PowerShell alone took 1.3-1.9 s (27.12.2026).
const CHAIN_TIMEOUT: Duration = Duration::from_secs(5);

fn main() {
    let mut raw = String::new();
    // A read failure is not fatal: it means an empty payload and a minimal line.
    let _ = io::stdin().read_to_string(&mut raw);

    // A payload that will not parse is not a reason to fail a user's session, so the
    // error is swallowed — but it is reachable, because a silent collector that has
    // stopped understanding Claude Code is exactly the failure nobody would notice.
    let status: StatusLine = match serde_json::from_str(&raw) {
        Ok(s) => s,
        Err(e) => {
            if std::env::var_os("REVIEWGLASS_DEBUG").is_some() {
                eprintln!("reviewglass-statusline: could not parse stdin: {e}");
            }
            StatusLine::default()
        }
    };
    let chained = integration::read_record().chained_command();
    // Claude Code cancels a status line that is still running when the next update comes.
    // A slow line of the user's own must not take the session's figures with it, so they
    // are stored before it is run.
    if chained.is_some() {
        store(&status);
    }
    let line = chained
        .as_deref()
        .and_then(|cmd| run_chained(cmd, &raw, CHAIN_TIMEOUT))
        .unwrap_or_else(|| render(&status));

    // With nothing to wait for, print before storing: if the write somehow blocks or
    // fails, the user still has a status line.
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();

    if chained.is_none() {
        store(&status);
    }
    if let Some(dir) = spool::sessions_dir() {
        prune(&dir, SystemTime::now());
    }
}

/// The line the user reads. Deliberately plain: it stands in for whatever they had, so
/// it shows the things a status line is for and nothing ReviewGlass is proud of.
fn render(s: &StatusLine) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(4);

    if let Some(dir) = s
        .workspace
        .as_ref()
        .and_then(|w| w.current_dir.as_deref())
        .or(s.cwd.as_deref())
    {
        let leaf = dir
            .rsplit(['/', '\\'])
            .find(|p| !p.is_empty())
            .unwrap_or(dir);
        parts.push(leaf.to_string());
    }
    if let Some(model) = s.model.as_ref().and_then(|m| m.display_name.as_deref()) {
        parts.push(model.to_string());
    }
    // Context fill is null before the first API call and again after /compact. Absent
    // means absent: no "0%" is printed for a session that has simply not started.
    if let Some(pct) = s.context_window.as_ref().and_then(|c| c.used_percentage) {
        parts.push(format!("ctx {}%", pct.round() as i64));
    }
    // The account-wide five-hour window, when this session has seen one. It is the same
    // number in every session; it is shown here because the status line is where the
    // user already looks, not as a per-session figure.
    if let Some(pct) = s
        .rate_limits
        .as_ref()
        .and_then(|r| r.five_hour.as_ref())
        .and_then(|w| w.used_percentage)
    {
        parts.push(format!("5h {}%", pct.round() as i64));
    }

    if parts.is_empty() {
        "ReviewGlass".to_string()
    } else {
        parts.join(" · ")
    }
}

/// Write the record into the spool, atomically, under the session id. Any failure is
/// silent: the panel simply does not see this session, which is a smaller harm than a
/// broken status line.
fn store(status: &StatusLine) {
    let Some(id) = status.session_id.as_deref().and_then(spool::safe_file_stem) else {
        return;
    };
    let Some(dir) = spool::sessions_dir() else {
        return;
    };
    let observed_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let record = SpoolRecord {
        observed_at_ms,
        status: status.clone(),
    };
    if let Ok(bytes) = serde_json::to_vec(&record) {
        let _ = spool::write_atomic(&dir.join(format!("{id}.json")), &bytes);
    }
}

/// The most records one run removes. A spool that grew for weeks before the prune
/// existed is emptied over a few status lines instead of holding one of them up.
const PRUNE_AT_MOST: usize = 50;

/// Remove the session records last written more than `SESSION_TTL` before `now`, and the
/// half-written ones of a killed run. Any failure is silent; the next run tries again.
fn prune(dir: &Path, now: SystemTime) {
    let (Some(cutoff), Ok(entries)) = (now.checked_sub(spool::SESSION_TTL), fs::read_dir(dir))
    else {
        return;
    };
    let old =
        |meta: io::Result<fs::Metadata>| meta.and_then(|m| m.modified()).is_ok_and(|t| t < cutoff);
    entries
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(spool::is_collector_file))
        .filter(|e| old(e.metadata()))
        .take(PRUNE_AT_MOST)
        .map(|e| e.path())
        // Asked again just before the delete: its session may have come back and written
        // a new record since the listing.
        .filter(|p| old(fs::metadata(p)))
        .for_each(|p| {
            let _ = fs::remove_file(p);
        });
}

/// The shell Claude Code runs a status line through on Windows: Git Bash when it is
/// installed (`CLAUDE_CODE_GIT_BASH_PATH`, or Git's usual place), else PowerShell.
fn shell_for(cmd: &str) -> Command {
    let bash = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            [
                r"C:\Program Files\Git\bin\bash.exe",
                r"C:\Program Files (x86)\Git\bin\bash.exe",
            ]
            .iter()
            .map(std::path::PathBuf::from)
            .find(|p| p.is_file())
        });
    let mut c = match bash {
        Some(b) => {
            let mut c = Command::new(b);
            c.arg("-c").arg(cmd);
            c
        }
        None => {
            let mut c = Command::new("powershell.exe");
            c.args(["-NoProfile", "-NonInteractive", "-Command", cmd]);
            c
        }
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console flashes up on every assistant message.
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Run the user's own status line with the payload on stdin; its output, trimmed of
/// trailing line breaks, or `None` when it fails, prints nothing or runs past `limit`.
fn run_chained(cmd: &str, payload: &str, limit: Duration) -> Option<String> {
    let mut child = shell_for(cmd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.as_bytes());
    }
    // Read on a thread of its own so a full pipe never stalls the wait.
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.read_to_string(&mut out);
        out
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = reader.join().ok()?;
                let out = out.trim_end_matches(['\r', '\n']).to_owned();
                return (status.success() && !out.trim().is_empty()).then_some(out);
            }
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The chained line runs through a real shell (Git Bash where it is installed, as on
    // the owner's machine and windows-latest, else PowerShell); both understand these. A shell can take seconds to start on a
    // loaded machine, so no test here waits on the real limit.
    const PATIENT: Duration = Duration::from_secs(120);

    #[test]
    fn a_chained_line_prints_the_users_own_output() {
        assert_eq!(
            run_chained("echo my-line", "{}", PATIENT).as_deref(),
            Some("my-line")
        );
    }

    #[test]
    fn a_chained_line_that_fails_or_prints_nothing_gives_way_to_ours() {
        assert_eq!(run_chained("exit 3", "{}", PATIENT), None);
        assert_eq!(run_chained("exit 0", "{}", PATIENT), None);
    }

    #[test]
    fn a_chained_line_that_runs_too_long_is_stopped() {
        // Left to finish, it would answer "late": no answer means it was not waited for,
        // however slowly the shell started.
        let limit = Duration::from_millis(200);
        assert_eq!(run_chained("sleep 30; echo late", "{}", limit), None);
    }

    fn parse(s: &str) -> StatusLine {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn renders_something_from_nothing() {
        assert_eq!(render(&StatusLine::default()), "ReviewGlass");
        assert_eq!(render(&parse("{}")), "ReviewGlass");
    }

    #[test]
    fn renders_only_what_is_present() {
        // No context fill and no rate limits yet: neither is invented as a zero.
        let s = parse(
            r#"{"workspace":{"current_dir":"E:\\projects\\sunrisesoftware\\reviewglass"},
                "model":{"display_name":"Opus 5"},
                "context_window":{"used_percentage":null}}"#,
        );
        assert_eq!(render(&s), "reviewglass · Opus 5");
    }

    #[test]
    fn renders_the_full_line_once_the_session_has_called() {
        let s = parse(
            r#"{"cwd":"/home/k/proj","model":{"display_name":"Opus 5"},
                "context_window":{"used_percentage":5.4},
                "rate_limits":{"five_hour":{"used_percentage":7.0}}}"#,
        );
        assert_eq!(render(&s), "proj · Opus 5 · ctx 5% · 5h 7%");
    }

    #[test]
    fn a_trailing_separator_never_appears() {
        let s = parse(r#"{"cwd":"/home/k/proj/"}"#);
        assert_eq!(render(&s), "proj");
    }

    fn prune_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("rg-prune-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn aged(dir: &Path, name: &str, now: SystemTime, ago: Duration) {
        let f = fs::File::create(dir.join(name)).unwrap();
        f.set_modified(now - ago).unwrap();
    }

    #[test]
    fn prune_removes_only_records_of_sessions_long_ended() {
        let d = prune_dir("old");
        let now = SystemTime::now();
        let hour = |h: u64| Duration::from_secs(h * 3600);
        aged(&d, "ended.json", now, hour(25));
        aged(&d, "killed.tmp4242", now, hour(25));
        aged(&d, "yesterday-evening.json", now, hour(23));
        aged(&d, "running.json", now, hour(0));
        aged(&d, "writing.tmp4243", now, hour(0));
        aged(&d, "notes.txt", now, hour(1000));
        prune(&d, now);
        let mut left: Vec<String> = fs::read_dir(&d)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "notes.txt",
                "running.json",
                "writing.tmp4243",
                "yesterday-evening.json"
            ]
        );
        // A directory that is not there is no fault.
        prune(&d.join("absent"), now);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_large_backlog_is_pruned_over_several_runs() {
        let d = prune_dir("backlog");
        let now = SystemTime::now();
        for i in 0..PRUNE_AT_MOST + 10 {
            aged(
                &d,
                &format!("{i}.json"),
                now,
                Duration::from_secs(48 * 3600),
            );
        }
        prune(&d, now);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 10);
        prune(&d, now);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&d);
    }

    /// `cargo test --release --bin reviewglass-statusline -- --ignored --nocapture`
    #[test]
    #[ignore = "bench: prints timings"]
    fn what_a_prune_adds_to_a_status_line() {
        let d = prune_dir("bench");
        let now = SystemTime::now();
        for i in 0..500 {
            aged(
                &d,
                &format!("{i}.json"),
                now,
                Duration::from_secs(48 * 3600),
            );
        }
        let timed = |what: &str| {
            let t = Instant::now();
            prune(&d, now);
            println!("{what}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
        };
        timed("500 old records, first run");
        for _ in 0..9 {
            prune(&d, now);
        }
        for i in 0..20 {
            aged(&d, &format!("live-{i}.json"), now, Duration::ZERO);
        }
        timed("20 records, nothing to remove");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn storing_without_a_session_id_is_a_no_op() {
        // No panic, no write, no complaint.
        store(&StatusLine::default());
        store(&parse(r#"{"session_id":".."}"#));
    }
}
