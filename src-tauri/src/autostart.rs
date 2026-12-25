//! Start with Windows: a toggle in Settings, off until the user turns it on.
//!
//! The mechanism is the per-user Run key, one value named `ReviewGlass` holding the
//! quoted path of the running exe and `--autostart`. The registry is the truth: the
//! state is read from it whenever Settings asks and is never mirrored into the config
//! file, so a value changed elsewhere (another copy, Task Manager, the uninstaller) is
//! shown as it is. Windows keeps the user's own switch for each entry beside it, in
//! `StartupApproved\Run`; ReviewGlass reads that and never writes it.
//!
//! `--autostart` changes nothing about the start: every start shows the dock and the
//! tray alone (adr.rg.018). It only marks the start in the stall log.
//!
//! Uninstall: Tauri's NSIS template deletes a Run value of the product's name itself,
//! except with /UPDATE. Its installer also offers to uninstall an older version first
//! without /UPDATE, so `remove_at` leaves a marker that `restore_at` reads within the
//! hour, the same way the integration's connection survives an upgrade (adr.rg.038).
//!
//! The registry is behind `RunKey`, so a test never touches the real one.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::integration;

/// The argument Windows starts ReviewGlass with.
pub const FLAG: &str = "--autostart";
/// Windows documents 260 characters as the longest command a Run value may hold.
const MAX_COMMAND: usize = 260;
/// Windows' own page of startup apps. Fixed here, never taken from input.
const STARTUP_APPS_URI: &str = "ms-settings:startupapps";

// ---- the pure parts ----------------------------------------------------------------

/// The Run value for `exe`: quoted, since an unquoted path with a space is ambiguous.
fn command_for(exe: &Path) -> Result<String, String> {
    let command = format!("\"{}\" {FLAG}", exe.display());
    if command.encode_utf16().count() > MAX_COMMAND {
        return Err(format!(
            "the path of this ReviewGlass is too long for Windows to start it ({MAX_COMMAND} characters at most): {}",
            exe.display()
        ));
    }
    Ok(command)
}

/// The program a Run value starts: what is in the leading quotes; without quotes, up to
/// the first `.exe` that ends a word, else the first word.
fn program_of(command: &str) -> &str {
    let c = command.trim();
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().unwrap_or(rest);
    }
    // ASCII lowering keeps every byte offset.
    let lower = c.to_ascii_lowercase();
    for (at, ext) in lower.match_indices(".exe") {
        let end = at + ext.len();
        if c[end..].chars().next().is_none_or(char::is_whitespace) {
            return &c[..end];
        }
    }
    c.split_whitespace().next().unwrap_or("")
}

/// The same file by its name, as Windows compares names: either slash, any case.
fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| {
        let p = p.replace('/', "\\");
        p.strip_prefix(r"\\?\").unwrap_or(&p).to_lowercase()
    };
    norm(a) == norm(b)
}

/// Whether `StartupApproved\Run` says the user switched the entry off in Windows: the
/// first byte is odd. No value, or an empty one, means Windows was never told.
fn switched_off(approved: Option<&[u8]>) -> bool {
    approved.and_then(|b| b.first()).is_some_and(|b| b % 2 == 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// No Run value.
    Off,
    /// Windows starts this copy.
    On,
    /// The Run value names another ReviewGlass than the running one.
    OtherCopy,
    /// This copy is registered, and the user has switched it off in Windows.
    OffInWindows,
}

/// What Settings shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Autostart {
    pub kind: Kind,
    /// The program the Run value names, when there is one.
    pub path: Option<String>,
    /// That program is a file on disk.
    pub path_exists: bool,
    /// Switched off in Windows; for another copy too, where `kind` says the copy.
    pub off_in_windows: bool,
}

fn classify(
    command: Option<&str>,
    approved: Option<&[u8]>,
    this_exe: &Path,
    exists: impl Fn(&Path) -> bool,
) -> Autostart {
    let Some(command) = command else {
        return Autostart {
            kind: Kind::Off,
            path: None,
            path_exists: false,
            off_in_windows: false,
        };
    };
    let program = program_of(command);
    let off_in_windows = switched_off(approved);
    Autostart {
        kind: if !same_path(program, &this_exe.to_string_lossy()) {
            Kind::OtherCopy
        } else if off_in_windows {
            Kind::OffInWindows
        } else {
            Kind::On
        },
        path: Some(program.to_owned()),
        path_exists: exists(Path::new(program)),
        off_in_windows,
    }
}

// ---- the registry, behind a seam -----------------------------------------------------

trait RunKey {
    fn command(&self) -> Result<Option<String>, String>;
    fn set_command(&self, command: &str) -> Result<(), String>;
    /// Remove the value; one already absent is not an error.
    fn clear(&self) -> Result<(), String>;
    /// The bytes of the entry in `StartupApproved\Run`. Read only.
    fn approved(&self) -> Option<Vec<u8>>;
}

/// The signed-in user's real Run key.
struct Hkcu;

#[cfg(windows)]
mod registry {
    use std::ffi::c_void;

    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{
        ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, WIN32_ERROR,
    };
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_ROUTINE_FLAGS,
        REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
    };

    const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    const APPROVED: PCWSTR =
        w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
    /// The product name: Tauri's uninstaller deletes the Run value of this name.
    const NAME: PCWSTR = w!("ReviewGlass");

    fn failed(what: &str, e: WIN32_ERROR) -> String {
        format!("{what}: {}", e.to_hresult().message())
    }

    fn read(key: PCWSTR, kind: REG_ROUTINE_FLAGS) -> Result<Option<Vec<u8>>, WIN32_ERROR> {
        let mut buf = vec![0u8; 1024];
        loop {
            let mut len = buf.len() as u32;
            // SAFETY: the key and the name are static null-terminated strings, and `len`
            // is the size of the live buffer the pointer names.
            let r = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    key,
                    NAME,
                    kind,
                    None,
                    Some(buf.as_mut_ptr().cast::<c_void>()),
                    Some(&mut len),
                )
            };
            match r {
                ERROR_SUCCESS => {
                    buf.truncate(len as usize);
                    return Ok(Some(buf));
                }
                ERROR_FILE_NOT_FOUND => return Ok(None),
                // The size it reports can be short of what it needs next, so at least double.
                ERROR_MORE_DATA => buf.resize((len as usize).max(buf.len() * 2), 0),
                e => return Err(e),
            }
        }
    }

    impl super::RunKey for super::Hkcu {
        fn command(&self) -> Result<Option<String>, String> {
            // RRF_RT_REG_SZ also takes a REG_EXPAND_SZ, expanded.
            let bytes = read(RUN, RRF_RT_REG_SZ)
                .map_err(|e| failed("Windows' startup list could not be read", e))?;
            Ok(bytes.map(|b| {
                let wide: Vec<u16> = b
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .take_while(|c| *c != 0)
                    .collect();
                String::from_utf16_lossy(&wide)
            }))
        }

        fn set_command(&self, command: &str) -> Result<(), String> {
            let value = HSTRING::from(command);
            // The size in bytes, with the terminating null an HSTRING always has.
            let bytes = (value.len() + 1) * 2;
            // SAFETY: `value` outlives the call and is `bytes` long with its null; the
            // key and the name are static null-terminated strings.
            let r = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    NAME,
                    REG_SZ.0,
                    Some(PCWSTR(value.as_ptr()).0.cast::<c_void>()),
                    bytes as u32,
                )
            };
            match r {
                ERROR_SUCCESS => Ok(()),
                e => Err(failed("Windows' startup list could not be changed", e)),
            }
        }

        fn clear(&self) -> Result<(), String> {
            // SAFETY: the key and the name are static null-terminated strings.
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) } {
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
                e => Err(failed("Windows' startup list could not be changed", e)),
            }
        }

        fn approved(&self) -> Option<Vec<u8>> {
            // A value of another type is no answer, not a failure (adr.rg.011's rule).
            read(APPROVED, RRF_RT_REG_BINARY).ok().flatten()
        }
    }
}

#[cfg(not(windows))]
impl RunKey for Hkcu {
    fn command(&self) -> Result<Option<String>, String> {
        Err("starting with the system is Windows-only in this build".into())
    }
    fn set_command(&self, _command: &str) -> Result<(), String> {
        Err("starting with the system is Windows-only in this build".into())
    }
    fn clear(&self) -> Result<(), String> {
        Err("starting with the system is Windows-only in this build".into())
    }
    fn approved(&self) -> Option<Vec<u8>> {
        None
    }
}

// ---- the toggle ------------------------------------------------------------------------

fn this_exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("this ReviewGlass's own path is unknown: {e}"))
}

fn state_at(key: &impl RunKey, exe: &Path) -> Result<Autostart, String> {
    let command = key.command()?;
    Ok(classify(
        command.as_deref(),
        key.approved().as_deref(),
        exe,
        Path::is_file,
    ))
}

/// Turn it on for `exe` (over another copy's entry too) or off, and read back what the
/// registry now says.
fn set_at(key: &impl RunKey, exe: &Path, on: bool) -> Result<Autostart, String> {
    if on {
        key.set_command(&command_for(exe)?)?;
    } else {
        key.clear()?;
    }
    state_at(key, exe)
}

// ---- uninstall and upgrade ---------------------------------------------------------------

/// What the uninstaller leaves, so an upgrade that uninstalls first keeps the choice.
#[derive(Debug, Serialize, Deserialize)]
struct Marker {
    at: u64,
    command: String,
    /// The value named the copy being uninstalled, so the new copy takes its place.
    this_copy: bool,
}

fn marker_path() -> Result<PathBuf, String> {
    integration::home_dir()
        .map(|d| d.join("autostart-restore.json"))
        .ok_or_else(|| "no home folder".into())
}

/// Take the Run value away, leaving the marker first.
fn remove_at(key: &impl RunKey, exe: &Path, marker: &Path, now: u64) -> Result<(), String> {
    let _ = fs::remove_file(marker);
    let Some(command) = key.command()? else {
        return Ok(());
    };
    let left = Marker {
        at: now,
        this_copy: same_path(program_of(&command), &exe.to_string_lossy()),
        command,
    };
    let bytes = serde_json::to_vec_pretty(&left).unwrap_or_default();
    let written = integration::write_atomic(marker, &bytes).map_err(|e| format!("marker: {e}"));
    // The value goes even when the marker could not be written: an uninstall comes first.
    key.clear().and(written)
}

/// Put back a value taken away within the hour. A value made since then stands.
fn restore_at(key: &impl RunKey, exe: &Path, marker: &Path, now: u64) -> Result<bool, String> {
    let Ok(bytes) = fs::read(marker) else {
        return Ok(false);
    };
    let _ = fs::remove_file(marker);
    let Ok(left) = serde_json::from_slice::<Marker>(&bytes) else {
        return Ok(false);
    };
    if now.saturating_sub(left.at) > integration::RECONNECT_WITHIN_S || key.command()?.is_some() {
        return Ok(false);
    }
    let command = if left.this_copy {
        command_for(exe)?
    } else {
        left.command
    };
    key.set_command(&command)?;
    Ok(true)
}

/// Part of `reviewglass.exe --remove-integration`. Only reports: an uninstall must not
/// stop on it.
pub fn remove_from_command_line() {
    let done =
        this_exe().and_then(|exe| remove_at(&Hkcu, &exe, &marker_path()?, integration::now_s()));
    if let Err(e) = done {
        eprintln!("reviewglass: autostart: {e}");
    }
}

/// Part of `reviewglass.exe --restore-integration`, the installer's last step.
pub fn restore_from_command_line() {
    let done =
        this_exe().and_then(|exe| restore_at(&Hkcu, &exe, &marker_path()?, integration::now_s()));
    if let Err(e) = done {
        eprintln!("reviewglass: autostart: {e}");
    }
}

/// A start Windows made at sign-in leaves a line in the stall log, so a slow or missing
/// one can be found by its clock. Called in `setup`, which a second instance never reaches.
pub fn note_start() {
    if std::env::args().any(|a| a == FLAG) {
        crate::stall::note("start", "by=windows-sign-in");
    }
}

// ---- commands --------------------------------------------------------------------------

#[tauri::command]
pub async fn autostart_state() -> Result<Autostart, String> {
    state_at(&Hkcu, &this_exe()?)
}

#[tauri::command]
pub async fn autostart_set(on: bool) -> Result<Autostart, String> {
    set_at(&Hkcu, &this_exe()?, on)
}

/// Open Windows' own Startup apps page. Only this address, ever.
#[tauri::command]
pub async fn autostart_open_windows_settings() -> Result<(), String> {
    crate::about::open_in_browser(STARTUP_APPS_URI)
        .map_err(|_| "Windows' Startup apps page could not be opened".into())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const EXE: &str = r"C:\Users\u\AppData\Local\ReviewGlass\reviewglass.exe";
    const OTHER: &str = r"E:\src tree\target\release\reviewglass.exe";

    #[derive(Default)]
    struct Fake {
        command: RefCell<Option<String>>,
        approved: Option<Vec<u8>>,
    }

    impl RunKey for Fake {
        fn command(&self) -> Result<Option<String>, String> {
            Ok(self.command.borrow().clone())
        }
        fn set_command(&self, command: &str) -> Result<(), String> {
            *self.command.borrow_mut() = Some(command.into());
            Ok(())
        }
        fn clear(&self) -> Result<(), String> {
            *self.command.borrow_mut() = None;
            Ok(())
        }
        fn approved(&self) -> Option<Vec<u8>> {
            self.approved.clone()
        }
    }

    fn kind(command: Option<&str>, approved: Option<&[u8]>) -> Kind {
        classify(command, approved, Path::new(EXE), |_| true).kind
    }

    fn temp_marker(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rg-autostart-{tag}-{}.json", std::process::id()))
    }

    #[test]
    fn the_command_is_quoted_carries_the_flag_and_reads_back_as_the_same_path() {
        let c = command_for(Path::new(OTHER)).unwrap();
        assert_eq!(
            c,
            "\"E:\\src tree\\target\\release\\reviewglass.exe\" --autostart"
        );
        assert_eq!(program_of(&c), OTHER);
    }

    #[test]
    fn a_command_windows_would_not_run_is_refused() {
        // Two quotes, a space and the flag take 14 of the 260.
        let fits = "a".repeat(MAX_COMMAND - 14);
        assert!(command_for(Path::new(&fits)).is_ok());
        assert!(command_for(Path::new(&format!("{fits}a"))).is_err());
    }

    #[test]
    fn a_value_written_by_hand_is_read_without_quotes_too() {
        assert_eq!(program_of(&format!("{OTHER} --autostart")), OTHER);
        assert_eq!(program_of(OTHER), OTHER);
        assert_eq!(program_of(r"C:\a.exe.d\rg.EXE -x"), r"C:\a.exe.d\rg.EXE");
        assert_eq!(program_of("rg --x"), "rg");
        assert_eq!(
            program_of(r#""C:\open quote\rg.exe"#),
            r"C:\open quote\rg.exe"
        );
        assert_eq!(program_of("  "), "");
    }

    #[test]
    fn paths_compare_as_windows_names_do() {
        assert!(same_path(EXE, &EXE.to_uppercase()));
        assert!(same_path(EXE, &EXE.replace('\\', "/")));
        assert!(same_path(EXE, &format!(r"\\?\{EXE}")));
        assert!(!same_path(EXE, OTHER));
    }

    #[test]
    fn startup_approved_is_off_when_its_first_byte_is_odd() {
        for on in [&[2u8, 0, 0, 0][..], &[6], &[0], &[]] {
            assert!(!switched_off(Some(on)), "{on:?}");
        }
        for off in [&[3u8, 0, 0, 0, 9, 9][..], &[7], &[1]] {
            assert!(switched_off(Some(off)), "{off:?}");
        }
        assert!(!switched_off(None));
    }

    #[test]
    fn every_state_is_told_apart() {
        let ours = command_for(Path::new(EXE)).unwrap();
        let other = command_for(Path::new(OTHER)).unwrap();
        assert_eq!(kind(None, None), Kind::Off);
        // Windows keeps its switch after the value is gone; off is still just off.
        assert_eq!(kind(None, Some(&[3])), Kind::Off);
        assert_eq!(kind(Some(&ours), None), Kind::On);
        assert_eq!(kind(Some(&ours), Some(&[2])), Kind::On);
        assert_eq!(kind(Some(&ours), Some(&[3])), Kind::OffInWindows);
        // Without the flag it still starts this copy.
        assert_eq!(kind(Some(EXE), None), Kind::On);
        assert_eq!(kind(Some(&other), None), Kind::OtherCopy);
        // A value that names nothing is not this copy.
        assert_eq!(kind(Some(""), None), Kind::OtherCopy);
    }

    #[test]
    fn another_copy_says_its_path_whether_it_is_there_and_windows_switch() {
        let other = command_for(Path::new(OTHER)).unwrap();
        let s = classify(Some(&other), Some(&[3]), Path::new(EXE), |_| false);
        assert_eq!(
            s,
            Autostart {
                kind: Kind::OtherCopy,
                path: Some(OTHER.into()),
                path_exists: false,
                off_in_windows: true,
            }
        );
    }

    #[test]
    fn the_toggle_writes_takes_over_and_clears() {
        let key = Fake::default();
        let exe = Path::new(EXE);
        assert_eq!(state_at(&key, exe).unwrap().kind, Kind::Off);
        assert_eq!(set_at(&key, Path::new(OTHER), true).unwrap().kind, Kind::On);
        assert_eq!(state_at(&key, exe).unwrap().kind, Kind::OtherCopy);
        assert_eq!(set_at(&key, exe, true).unwrap().kind, Kind::On);
        assert_eq!(set_at(&key, exe, false).unwrap().kind, Kind::Off);
        assert_eq!(set_at(&key, exe, false).unwrap().kind, Kind::Off);
    }

    #[test]
    fn turning_it_on_does_not_hide_that_windows_has_it_off() {
        let key = Fake {
            approved: Some(vec![3, 0, 0, 0]),
            ..Fake::default()
        };
        let s = set_at(&key, Path::new(EXE), true).unwrap();
        assert_eq!(s.kind, Kind::OffInWindows);
    }

    #[test]
    fn an_upgrade_that_uninstalls_first_keeps_the_choice_and_an_uninstall_does_not() {
        let key = Fake::default();
        let m = temp_marker("upgrade");
        let (old, new) = (Path::new(EXE), Path::new(r"D:\Apps\RG\reviewglass.exe"));
        set_at(&key, old, true).unwrap();

        // The new installer ten minutes later, into another folder.
        remove_at(&key, old, &m, 1_000).unwrap();
        assert_eq!(state_at(&key, old).unwrap().kind, Kind::Off);
        assert!(restore_at(&key, new, &m, 1_600).unwrap());
        assert_eq!(state_at(&key, new).unwrap().kind, Kind::On);
        assert!(!m.exists());

        // Two hours later it is a new install: off.
        remove_at(&key, new, &m, 10_000).unwrap();
        assert!(!restore_at(&key, new, &m, 17_200).unwrap());
        assert_eq!(state_at(&key, new).unwrap().kind, Kind::Off);
        assert!(!m.exists());

        // Off before the upgrade: no marker, and off after it.
        remove_at(&key, new, &m, 20_000).unwrap();
        assert!(!m.exists());
        assert!(!restore_at(&key, new, &m, 20_001).unwrap());
    }

    #[test]
    fn an_upgrade_leaves_another_copys_entry_and_one_made_since_alone() {
        let key = Fake::default();
        let m = temp_marker("other");
        let exe = Path::new(EXE);
        set_at(&key, Path::new(OTHER), true).unwrap();
        remove_at(&key, exe, &m, 1_000).unwrap();
        assert!(restore_at(&key, exe, &m, 1_001).unwrap());
        assert_eq!(state_at(&key, exe).unwrap().path.as_deref(), Some(OTHER));

        remove_at(&key, exe, &m, 2_000).unwrap();
        set_at(&key, exe, true).unwrap();
        assert!(!restore_at(&key, exe, &m, 2_001).unwrap());
        assert_eq!(state_at(&key, exe).unwrap().kind, Kind::On);
        assert!(!m.exists());
    }
}
