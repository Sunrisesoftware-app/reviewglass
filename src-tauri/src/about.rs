//! About (adr.rg.037): which ReviewGlass this is, and where newer ones are.
//!
//! ReviewGlass never asks the network for a version. Settings > About shows the version
//! and the build, and a button opens the releases page in the default browser: the
//! browser fetches, the app does not. The page is a fixed address; nothing the page or a
//! file says can change where the button goes.
//!
//! The same section opens the two licence files of the package, ReviewGlass's own and
//! the third-party notices. The installer puts them beside the app; a build from source
//! has them there too, because Tauri's build copies the bundle's resources to `target`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where releases are published (adr.rg.037). Fixed here, never taken from input.
pub const RELEASES_URL: &str = "https://github.com/Sunrisesoftware-app/reviewglass/releases";

#[derive(Serialize)]
pub struct About {
    /// The version, as the three manifests carry it (`scripts/check-version.mjs`).
    pub version: &'static str,
    /// The commit the build was made from; a trailing `+` means uncommitted changes.
    pub commit: &'static str,
    pub releases_url: &'static str,
}

pub fn about() -> About {
    About {
        version: env!("CARGO_PKG_VERSION"),
        commit: env!("RG_BUILD_COMMIT"),
        releases_url: RELEASES_URL,
    }
}

#[tauri::command]
pub fn app_about() -> About {
    about()
}

/// Open the releases page in the default browser. Only this address, ever.
#[tauri::command]
pub fn about_open_releases() -> Result<(), String> {
    open_in_browser(RELEASES_URL)
}

/// The licence files the package carries. The page says which one, never where it is.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LicenceFile {
    Own,
    ThirdParty,
}

impl LicenceFile {
    /// The name in the install folder, as `bundle.resources` in tauri.conf.json gives it.
    /// `.txt`, so that Windows opens it without asking with what.
    fn name(self) -> &'static str {
        match self {
            LicenceFile::Own => "LICENSE.txt",
            LicenceFile::ThirdParty => "THIRD-PARTY-NOTICES.txt",
        }
    }

    /// The file in `dir`, or, in words, that it is not there and where to read it.
    fn in_dir(self, dir: &Path) -> Result<PathBuf, String> {
        let path = dir.join(self.name());
        if path.is_file() {
            Ok(path)
        } else {
            Err(format!(
                "{} is not beside this ReviewGlass ({}). The project's page on GitHub has it.",
                self.name(),
                dir.display()
            ))
        }
    }
}

/// Open one of the two licence files in the program Windows opens text files with.
/// `async`: the shell can take its time, and the main thread draws the windows.
#[tauri::command]
pub async fn about_open_licence(which: LicenceFile) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("this ReviewGlass's own path is unknown: {e}"))?;
    let path = which.in_dir(exe.parent().unwrap_or(Path::new("")))?;
    shell_open(path.as_os_str(), which.name())
}

pub(crate) fn open_in_browser(url: &str) -> Result<(), String> {
    shell_open(url.as_ref(), "the browser")
}

/// Hand a fixed address or a file of the package to Windows. `what` names it in the
/// error; nothing the page sends may reach `target`.
#[cfg(windows)]
fn shell_open(target: &std::ffi::OsStr, what: &str) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let target = HSTRING::from(target);
    // SAFETY: every pointer is a valid null-terminated wide string that outlives the
    // call; a null window and a null directory are allowed.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute reports success as a value over 32.
    if r.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!(
            "{what} could not be opened (code {})",
            r.0 as isize
        ))
    }
}

#[cfg(not(windows))]
fn shell_open(_target: &std::ffi::OsStr, what: &str) -> Result<(), String> {
    Err(format!("opening {what} is Windows-only in this build"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_releases_page_is_the_project_s_own_over_https() {
        assert!(RELEASES_URL.starts_with("https://github.com/Sunrisesoftware-app/reviewglass/"));
        assert!(RELEASES_URL.ends_with("/releases"));
    }

    #[test]
    fn about_carries_the_crate_version() {
        let a = about();
        assert_eq!(a.version, env!("CARGO_PKG_VERSION"));
        assert!(!a.version.is_empty());
    }

    /// The names here, the names the bundle gives the files, and the files themselves.
    #[test]
    fn the_licence_files_are_the_bundle_s_resources() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let conf: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("tauri.conf.json")).unwrap())
                .unwrap();
        let resources = conf["bundle"]["resources"].as_object().unwrap();
        for file in [LicenceFile::Own, LicenceFile::ThirdParty] {
            let (source, _) = resources
                .iter()
                .find(|(_, to)| to.as_str() == Some(file.name()))
                .unwrap_or_else(|| panic!("{} is not in the bundle", file.name()));
            assert!(root.join(source).is_file(), "{source} does not exist");
        }
    }

    #[test]
    fn a_missing_licence_file_is_named_with_its_place() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let e = LicenceFile::ThirdParty.in_dir(&dir).unwrap_err();
        assert!(e.contains("THIRD-PARTY-NOTICES.txt"));
        assert!(e.contains(&dir.display().to_string()));
    }

    #[test]
    fn the_page_names_a_licence_file_and_cannot_send_a_path() {
        let ok = |s: &str| serde_json::from_str::<LicenceFile>(s).is_ok();
        assert!(ok("\"own\"") && ok("\"third-party\""));
        assert!(!ok("\"C:/Windows/notepad.exe\""));
    }
}
