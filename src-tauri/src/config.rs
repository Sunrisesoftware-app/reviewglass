//! Config store (rg.config-store).
//!
//! JSON under the user profile, written atomically, containing no secrets. A corrupt
//! file resets to defaults with a visible notice rather than failing to start. A file
//! that is JSON but holds a value of the wrong type loses that one setting, never the
//! others (adr.rg.011's rule for Claude Code's data, held to our own).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub use crate::dock::DockConfig;
pub use crate::explain::ExplainConfig;
pub use crate::notifier::AlertConfig;

/// The live diff's settings (rg.diff-service).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiffConfig {
    /// File-name patterns whose contents are never read or shown; `*` matches any run
    /// of characters. Spec 6.3's list by default.
    pub denylist: Vec<String>,
}

impl Default for DiffConfig {
    fn default() -> Self {
        Self {
            denylist: crate::diff::DEFAULT_DENYLIST
                .iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlassConfig {
    /// Outer position of the glass window in physical pixels (virtual desktop).
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// Inner size of the glass window in physical pixels.
    pub width: u32,
    pub height: u32,
    pub zoom: f32,
    pub frozen: bool,
    /// Lens mode: the window rides on the cursor.
    pub lens: bool,
    /// The lens has its own, smaller size, remembered separately from the parked glass.
    pub lens_width: u32,
    pub lens_height: u32,
    /// Origin of the frozen source rectangle, kept only while `frozen`.
    pub frozen_x: i32,
    pub frozen_y: i32,
    /// Shown on screen right now. Not restored at start since adr.rg.018: the glass
    /// starts hidden and the dock shows it.
    pub visible: bool,
    /// The cursor halo in Follow mode: a ring around the pointer so the eye, on the
    /// glass, still knows where the hand is.
    pub halo: bool,
    /// Scale of the glass's own chrome (title bar text and buttons). The glass exists
    /// because things are too small to read; its own bar must not be one of them.
    pub ui_scale: f32,
    /// Pane lock (adr.rg.017): in Follow the picture holds the column under the
    /// cursor horizontally and follows it vertically only; the finder frames it.
    pub pane_lock: bool,
    /// Fit: the glass's width follows the pane at the current zoom. The width the fit
    /// chooses is never stored in `width`, which stays the user's own.
    pub pane_fit: bool,
    /// Follow chooses the session (adr.rg.022): the Code pane under the cursor, by the
    /// title on its header, becomes the session the Diff tab shows.
    pub follow_session: bool,
    /// Locked here (adr.rg.030): the user pressed "Lock here" on the glass's bar, and
    /// the glass keeps its place and its size until they unlock it - no centring on a
    /// pane lock, no Fit width, no drag. Kept across restarts with `x`, `y`, `width` and
    /// `height`, so the glass opens where it was locked.
    pub pinned: bool,
    /// See-through (adr.rg.035): in Follow, while the pointer is over the picture, the
    /// screen behind shows through it, so a control under the glass is found by sight.
    pub see_through: bool,
    /// How much shows through then, in percent (25-75).
    pub see_through_pct: u8,
    /// The widest glass Fit makes, in percent of the screen's width (adr.rg.036): a
    /// column times the zoom wider than this is read by following the pointer along
    /// it. 100: no limit.
    pub fit_max_pct: u8,
}

/// The widest glass's bounds (adr.rg.036).
pub const FIT_MAX_MIN: u8 = 40;
pub const FIT_MAX_MAX: u8 = 100;

/// The see-through level's bounds (adr.rg.035).
pub const SEE_THROUGH_MIN: u8 = 25;
pub const SEE_THROUGH_MAX: u8 = 75;

impl Default for GlassConfig {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: 900,
            height: 340,
            zoom: 2.0,
            frozen: false,
            lens: false,
            lens_width: 736,
            lens_height: 442,
            frozen_x: 0,
            frozen_y: 0,
            visible: false,
            halo: true,
            ui_scale: 1.0,
            pane_lock: true,
            pane_fit: true,
            follow_session: true,
            pinned: false,
            see_through: true,
            see_through_pct: 45,
            fit_max_pct: 60,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub toggle_glass: String,
    pub toggle_freeze: String,
    pub toggle_lens: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle_glass: "Ctrl+Alt+G".into(),
            toggle_freeze: "Ctrl+Alt+F".into(),
            toggle_lens: "Ctrl+Alt+L".into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub glass: GlassConfig,
    pub dock: DockConfig,
    pub hotkeys: Hotkeys,
    pub alerts: AlertConfig,
    pub diff: DiffConfig,
    /// Novice mode (P6): off by default, no backend chosen (spec 6.3).
    pub explain: ExplainConfig,
    /// Where the user last put the diff window (adr.rg.028).
    pub diff_window: crate::diffwin::DiffWindowConfig,
    /// The Claude Code integration's first-start offer (adr.rg.038).
    pub integration: IntegrationConfig,
}

/// Whether the first start has shown Settings > Claude Code already. The integration's
/// own state is read from the files it concerns, never stored here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationConfig {
    pub offered: bool,
}

impl Config {
    /// The config a file holds, and the settings in it that could not be read, by name
    /// ("glass.zoom"): those are the defaults. An error is a file that is not JSON, or
    /// holds something other than an object.
    fn read(bytes: &[u8]) -> Result<(Self, Vec<String>), serde_json::Error> {
        let file: Map<String, Value> = serde_json::from_slice(bytes)?;
        let mut dropped = Vec::new();
        let config = Self {
            glass: section(&file, "glass", &mut dropped),
            dock: section(&file, "dock", &mut dropped),
            hotkeys: section(&file, "hotkeys", &mut dropped),
            alerts: section(&file, "alerts", &mut dropped),
            diff: section(&file, "diff", &mut dropped),
            explain: section(&file, "explain", &mut dropped),
            diff_window: section(&file, "diff_window", &mut dropped),
            integration: section(&file, "integration", &mut dropped),
        };
        Ok((config, dropped))
    }
}

/// One section of the file. Whole when every field fits; else field by field onto the
/// defaults, so a value of the wrong type costs that field alone. A name the section
/// does not have (a newer or an older version's) is no error and is passed over.
fn section<T>(file: &Map<String, Value>, name: &str, dropped: &mut Vec<String>) -> T
where
    T: Default + Serialize + DeserializeOwned,
{
    let Some(value) = file.get(name) else {
        return T::default();
    };
    // Only an object is a section: serde would read a list as its fields in order.
    let Value::Object(fields) = value else {
        dropped.push(name.to_string());
        return T::default();
    };
    if let Ok(whole) = T::deserialize(value) {
        return whole;
    }
    let Ok(mut kept) = serde_json::to_value(T::default()) else {
        dropped.push(name.to_string());
        return T::default();
    };
    for (key, v) in fields {
        let before = kept.get(key).cloned();
        kept[key.as_str()] = v.clone();
        if T::deserialize(&kept).is_err() {
            dropped.push(format!("{name}.{key}"));
            // Known to the section, or it could not have failed.
            if let Some(b) = before {
                kept[key.as_str()] = b;
            }
        }
    }
    T::deserialize(&kept).unwrap_or_default()
}

/// What happened when the file was loaded, for the panel to show once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoadOutcome {
    Loaded,
    /// No file yet: defaults, nothing to say.
    Fresh,
    /// The file could not be parsed; it was kept beside as `.bak` and defaults apply.
    ResetCorrupt,
}

pub struct Store {
    path: PathBuf,
    config: Mutex<Config>,
    /// Whether the file holds the config as it is; held while the file is written.
    /// Commands on the main thread and background threads both save, through one
    /// temporary file: two at once could rename a half-written one into place, or leave
    /// the older snapshot on disk. Taken before `config`, and by `update` alone.
    saved: Mutex<bool>,
    outcome: LoadOutcome,
    /// The settings in the file that could not be read, by name.
    dropped: Vec<String>,
}

impl Store {
    /// Load from `dir/config.json`, creating the directory on first save.
    pub fn open(dir: &Path) -> Self {
        let path = dir.join("config.json");
        let mut dropped = Vec::new();
        let (mut config, outcome) = match fs::read(&path) {
            Ok(bytes) => match Config::read(&bytes) {
                Ok((c, d)) => {
                    dropped = d;
                    (c, LoadOutcome::Loaded)
                }
                Err(_) => {
                    let _ = fs::rename(&path, path.with_extension("json.bak"));
                    (Config::default(), LoadOutcome::ResetCorrupt)
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                (Config::default(), LoadOutcome::Fresh)
            }
            // Unreadable for another reason: run on defaults, do not overwrite until a
            // save is asked for.
            Err(_) => (Config::default(), LoadOutcome::ResetCorrupt),
        };
        // Every start begins with the glass hidden (adr.rg.018), whatever the run before
        // left in the file. In memory only: a second launch opens the config too, and
        // must not write beside the copy that runs.
        config.glass.visible = false;
        Self {
            path,
            config: Mutex::new(config),
            saved: Mutex::new(false),
            outcome,
            dropped,
        }
    }

    /// The settings in the file that were of the wrong type and are at their defaults,
    /// for the log: names, never values.
    pub fn dropped(&self) -> &[String] {
        &self.dropped
    }

    pub fn outcome(&self) -> LoadOutcome {
        self.outcome
    }

    pub fn get(&self) -> Config {
        self.config.lock().clone()
    }

    /// Apply a change and persist it. The write is atomic: temp file plus rename. A
    /// change that changes nothing (the glass reports its zoom on every layout) writes
    /// nothing.
    pub fn update(&self, f: impl FnOnce(&mut Config)) -> io::Result<()> {
        let mut saved = self.saved.lock();
        let snapshot = {
            let mut c = self.config.lock();
            let before = c.clone();
            f(&mut c);
            if *saved && *c == before {
                return Ok(());
            }
            c.clone()
        };
        *saved = false;
        write_atomic(&self.path, &snapshot)?;
        *saved = true;
        Ok(())
    }
}

fn write_atomic(path: &Path, config: &Config) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_vec_pretty(config).map_err(io::Error::other)?;
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("reviewglass-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn fresh_store_is_defaults_and_persists() {
        let d = tmpdir("fresh");
        let s = Store::open(&d);
        assert_eq!(s.outcome(), LoadOutcome::Fresh);
        assert_eq!(s.get(), Config::default());
        s.update(|c| c.glass.zoom = 3.0).unwrap();
        let s2 = Store::open(&d);
        assert_eq!(s2.outcome(), LoadOutcome::Loaded);
        assert_eq!(s2.get().glass.zoom, 3.0);
        assert!(!d.join("config.json.tmp").exists());
    }

    /// Two threads saving at once shared one temporary file: a half-written config
    /// could be renamed into place, and the next start reset every setting.
    #[test]
    fn saves_from_several_threads_leave_the_newest_config_whole() {
        let d = tmpdir("threads");
        let s = Store::open(&d);
        std::thread::scope(|t| {
            for k in 0..4 {
                let s = &s;
                t.spawn(move || {
                    for i in 0..25 {
                        s.update(|c| {
                            c.glass.frozen_x += 1;
                            c.dock.drawer_tab = "x".repeat(k * 400 + i);
                        })
                        .unwrap();
                    }
                });
            }
        });
        let again = Store::open(&d);
        assert_eq!(again.outcome(), LoadOutcome::Loaded);
        assert_eq!(again.get(), s.get());
        assert_eq!(again.get().glass.frozen_x, 100);
    }

    #[test]
    fn a_change_that_changes_nothing_writes_nothing() {
        let d = tmpdir("same");
        let s = Store::open(&d);
        s.update(|c| c.glass.zoom = 3.0).unwrap();
        fs::remove_file(d.join("config.json")).unwrap();
        s.update(|c| c.glass.zoom = 3.0).unwrap();
        assert!(!d.join("config.json").exists());
        s.update(|c| c.glass.zoom = 2.5).unwrap();
        assert!(d.join("config.json").exists());
    }

    #[test]
    fn corrupt_file_resets_to_defaults_and_is_kept_beside() {
        let d = tmpdir("corrupt");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("config.json"), b"{ not json").unwrap();
        let s = Store::open(&d);
        assert_eq!(s.outcome(), LoadOutcome::ResetCorrupt);
        assert_eq!(s.get(), Config::default());
        assert!(d.join("config.json.bak").exists());
    }

    #[test]
    fn a_file_cut_short_or_not_an_object_is_corrupt() {
        for (i, body) in [r#"{"glass":{"zoom":2.5,"wid"#, "", "[]", "null", "3"]
            .iter()
            .enumerate()
        {
            let d = tmpdir(&format!("cut-{i}"));
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("config.json"), body).unwrap();
            let s = Store::open(&d);
            assert_eq!(s.outcome(), LoadOutcome::ResetCorrupt, "{body}");
            assert_eq!(s.get(), Config::default());
            assert_eq!(
                fs::read_to_string(d.join("config.json.bak")).unwrap(),
                *body
            );
        }
    }

    /// A config with every section away from its defaults.
    fn all_changed() -> Config {
        let mut c = Config::default();
        c.glass.zoom = 3.0;
        c.glass.x = Some(-1200);
        c.glass.pinned = true;
        c.dock.corner = crate::dock::Corner::BottomRight;
        c.dock.drawer_width = 900;
        c.hotkeys.toggle_glass = "Ctrl+Alt+H".into();
        c.alerts.thresholds = vec![50.0];
        c.diff.denylist = vec!["*.secret".into()];
        c.explain.local_port = 8080;
        c.diff_window.side = Some(crate::diffwin::Side::Left);
        c.integration.offered = true;
        c
    }

    #[test]
    fn a_value_of_the_wrong_type_costs_that_setting_alone() {
        let d = tmpdir("lenient");
        fs::create_dir_all(&d).unwrap();
        let mut file = serde_json::to_value(all_changed()).unwrap();
        file["glass"]["zoom"] = "three".into();
        file["glass"]["see_through_pct"] = 300.into(); // past a u8
        file["dock"]["corner"] = "middle".into();
        file["alerts"]["thresholds"] = 75.into();
        file["glass"]["future"] = 1.into();
        file["newer_section"] = true.into();
        fs::write(d.join("config.json"), file.to_string()).unwrap();

        let s = Store::open(&d);
        assert_eq!(s.outcome(), LoadOutcome::Loaded);
        assert_eq!(
            s.dropped(),
            [
                "glass.zoom",
                "glass.see_through_pct",
                "dock.corner",
                "alerts.thresholds"
            ]
        );
        let mut want = all_changed();
        want.glass.zoom = GlassConfig::default().zoom;
        want.glass.see_through_pct = GlassConfig::default().see_through_pct;
        want.dock.corner = Default::default();
        want.alerts.thresholds = AlertConfig::default().thresholds;
        assert_eq!(s.get(), want);
        assert!(!d.join("config.json.bak").exists());
        // The next save writes what is in effect.
        s.update(|c| c.glass.halo = false).unwrap();
        let again = Store::open(&d);
        assert!(again.dropped().is_empty());
        assert_eq!(again.get(), s.get());
    }

    #[test]
    fn a_section_that_is_no_section_is_its_defaults() {
        let d = tmpdir("section");
        fs::create_dir_all(&d).unwrap();
        let mut file = serde_json::to_value(all_changed()).unwrap();
        file["glass"] = serde_json::json!([1, 2, 3]);
        file["hotkeys"] = Value::Null;
        fs::write(d.join("config.json"), file.to_string()).unwrap();
        let s = Store::open(&d);
        assert_eq!(s.dropped(), ["glass", "hotkeys"]);
        let want = Config {
            glass: GlassConfig::default(),
            hotkeys: Hotkeys::default(),
            ..all_changed()
        };
        assert_eq!(s.get(), want);
    }

    #[test]
    fn a_whole_config_is_read_as_it_was_written() {
        let bytes = serde_json::to_vec(&all_changed()).unwrap();
        let (c, dropped) = Config::read(&bytes).unwrap();
        assert_eq!(c, all_changed());
        assert!(dropped.is_empty());
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let d = tmpdir("partial");
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("config.json"),
            br#"{"glass":{"zoom":2.5,"future":1}}"#,
        )
        .unwrap();
        let s = Store::open(&d);
        assert_eq!(s.outcome(), LoadOutcome::Loaded);
        assert_eq!(s.get().glass.zoom, 2.5);
        assert_eq!(s.get().glass.width, 900);
        assert_eq!(s.get().hotkeys, Hotkeys::default());
        // A config from before "Lock here": the glass is not locked in place.
        assert!(!s.get().glass.pinned);
    }

    /// The Follow recorder's switch was a stored setting for one evening (f701514), and
    /// the recorder itself is gone: a file that still carries it, of whatever type,
    /// loads with every other setting intact, and the next save drops it.
    #[test]
    fn a_config_that_still_carries_the_follow_recorder_loads() {
        for old in ["true", "false", r#""on""#, "null"] {
            let d = tmpdir("follow-log");
            fs::create_dir_all(&d).unwrap();
            fs::write(
                d.join("config.json"),
                format!(r#"{{"glass":{{"zoom":2.5,"follow_log":{old},"halo":false}}}}"#),
            )
            .unwrap();
            let s = Store::open(&d);
            assert_eq!(s.outcome(), LoadOutcome::Loaded, "follow_log: {old}");
            assert_eq!(s.get().glass.zoom, 2.5);
            assert!(!s.get().glass.halo);
            s.update(|_| {}).unwrap();
            let saved = fs::read_to_string(d.join("config.json")).unwrap();
            assert!(!saved.contains("follow_log"));
        }
    }

    #[test]
    fn a_glass_locked_here_stays_locked_across_a_restart() {
        let d = tmpdir("pinned");
        let s = Store::open(&d);
        s.update(|c| {
            c.glass.pinned = true;
            c.glass.x = Some(-1200);
            c.glass.y = Some(300);
        })
        .unwrap();
        let again = Store::open(&d);
        let g = again.get().glass;
        assert!(g.pinned);
        assert_eq!((g.x, g.y), (Some(-1200), Some(300)));
    }
}
