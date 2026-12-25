//! ReviewGlass core. The windows (glass, dock with its drawer, halo, finder) are
//! declared in tauri.conf.json; the Rust side owns capture, configuration, the spool
//! and git.
//! See docs/REVIEWGLASS-SPEC.md section 6 for the module contracts.

mod about;
pub mod autostart;
mod capture;
mod config;
mod diff;
mod diffwin;
mod display;
mod dock;
mod explain;
mod follow_session;
mod frame;
mod glass;
pub mod integration;
mod measure;
mod notifier;
mod panel;
mod picture;
mod probe;
mod revive;
pub mod session;
mod session_end;
pub mod spool;
mod stall;
mod tray;
pub mod usage;

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::Manager;

/// The app is on its way out. Background threads that touch windows or ask the main
/// thread for work stop when this is set: a request that reached the event loop after
/// it was destroyed aborted the app on its way out (tao: "cannot move state from
/// Destroyed", panic.log, 6.10.2026).
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

pub fn shutting_down() -> bool {
    SHUTTING_DOWN.load(Ordering::Relaxed)
}

pub fn begin_shutdown() {
    SHUTTING_DOWN.store(true, Ordering::Relaxed);
}

/// A panic leaves a trace. The release build aborts on panic (`panic = "abort"`) and its
/// stderr reaches nowhere, so without this a crash is a Windows Error Reporting line
/// with an offset and nothing else (23.9.2026). One line per panic, appended to
/// `~/.reviewglass/panic.log` — the profile root, never AppData (adr.rg.019) — with the
/// build, the thread, the place and the message; the file is rolled over at 64 KB.
fn install_panic_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".into());
        let place = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let thread = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = format!(
            "{secs} {} thread '{thread}' panicked at {place}: {msg}\n",
            glass::build_stamp()
        );
        if let Some(dir) = dirs::home_dir().map(|h| h.join(".reviewglass")) {
            let path = dir.join("panic.log");
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024) {
                let _ = std::fs::rename(&path, dir.join("panic.log.old"));
            }
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                use std::io::Write;
                let _ = f.write_all(line.as_bytes());
            }
        }
        previous(info);
    }));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// At every start (adr.rg.038): a collector in `~/.reviewglass/bin` that differs from
/// the one beside the app is replaced, so an upgrade needs no step of its own. On the
/// first start on a machine with no integration, the drawer opens on Settings, where
/// Settings > Claude Code says what Connect would do - once; after that the section
/// waits there.
fn spawn_integration_check(app: tauri::AppHandle) {
    let _ = std::thread::Builder::new()
        .name("reviewglass-integration".into())
        .spawn(move || {
            if let Err(e) = integration::refresh_collectors(true) {
                stall::note("integration", format!("refresh failed: {e}"));
            }
            let store = app.state::<config::Store>();
            if store.get().integration.offered {
                return;
            }
            let _ = store.update(|c| c.integration.offered = true);
            if !integration::state().connected {
                let _ = store.update(|c| c.dock.drawer_tab = "settings".into());
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || dock::open_drawer(&handle));
            }
        });
}

/// Alt+F4, or the cross on a window in Alt+Tab, asks a window to close, and Tauri then
/// destroys it. These four are created once: a destroyed glass or dock was gone until
/// the app was restarted, with every button for it doing nothing. The glass hides, as Esc
/// does; an open drawer closes; the rest stay as they are.
fn keep_windows(app: &tauri::AppHandle) {
    for label in [
        glass::GLASS_LABEL,
        dock::DOCK_LABEL,
        glass::HALO_LABEL,
        glass::FINDER_LABEL,
    ] {
        let Some(w) = app.get_webview_window(label) else {
            continue;
        };
        let handle = app.clone();
        w.on_window_event(move |e| {
            let tauri::WindowEvent::CloseRequested { api, .. } = e else {
                return;
            };
            if shutting_down() {
                return;
            }
            api.prevent_close();
            if label == glass::GLASS_LABEL {
                glass::hide_glass(&handle);
            } else if label == dock::DOCK_LABEL && handle.state::<dock::DockState>().is_open() {
                dock::set_drawer(&handle, false);
            }
        });
    }
}

pub fn run() {
    install_panic_log();
    let context = tauri::generate_context!();
    // The same directory Tauri's app_config_dir resolves to (the config directory and
    // the bundle identifier), computed here because the state is managed before the
    // app exists: see below.
    let config_dir = dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(&context.config().identifier);
    let store = config::Store::open(&config_dir);
    let engine = capture::Engine::new();
    glass::prime(&engine, &store);
    tauri::Builder::default()
        // Every piece of state is managed on the builder, before any window exists.
        // Tauri creates the windows declared in tauri.conf.json before `setup` runs,
        // and creating a WebView2 pumps messages while it waits: a page that is
        // already loaded can have its commands served in that gap. State managed in
        // `setup` was then missing, and a command reaching it through `app.state()`
        // panicked the app on start (23.9.2026: 5 of 5 warm launches, "state()
        // called before manage() for config::Store").
        .manage(store)
        .manage(engine)
        .manage(panel::PanelState::new())
        .manage(diff::DiffState::new())
        .manage(follow_session::FollowSessionState::new())
        .manage(frame::FrameState::new())
        .manage(dock::DockState::new())
        .manage(explain::ExplainState::new())
        // A second launch brings the running copy's dock forward instead of starting
        // another that would fight it for the config file and the capture. The dock is
        // the fixed point (adr.rg.018): nothing else appears until it is asked — the
        // first dock build showed the glass and the panel here, and the owner saw a
        // panel land in the middle of the screen at every click on the shortcut.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            // On its way out, no window is touched any more.
            if !shutting_down() {
                tray::show_dock_window(app);
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            if let Some(w) = app.get_webview_window(glass::GLASS_LABEL) {
                if let Err(e) = glass::exclude_from_capture(&w) {
                    eprintln!("reviewglass: {e}");
                }
                // The attached diff window follows the glass (adr.rg.034), driven by the
                // glass's own moves and resizes, never by a poll. These run on the main
                // thread, so the window calls in follow_glass do not wait on it.
                let handle = app.handle().clone();
                w.on_window_event(move |e| {
                    if matches!(
                        e,
                        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)
                    ) && !shutting_down()
                    {
                        diffwin::follow_glass(&handle);
                    }
                });
            }
            keep_windows(app.handle());
            revive::watch_all(app.handle());
            session_end::install();
            tray::install(app.handle())?;
            glass::prepare_overlays(app.handle());
            glass::restore(app.handle());
            dock::prepare(app.handle());
            display::install(app.handle());
            if let Err(e) = glass::register_hotkeys(app.handle()) {
                eprintln!("reviewglass: hotkeys not registered: {e}");
            }
            autostart::note_start();
            let store = app.state::<config::Store>();
            if !store.dropped().is_empty() {
                let names = store.dropped().join(",");
                stall::note("config", format!("unreadable, now at defaults: {names}"));
            }
            panel::spawn_usage_loop(app.handle().clone());
            spawn_integration_check(app.handle().clone());
            glass::spawn_lens_rider(app.handle().clone());
            diff::spawn_diff_loop(app.handle().clone());
            follow_session::spawn(app.handle().clone());
            frame::spawn(app.handle().clone());
            stall::spawn(app.handle().clone());
            Ok(())
        })
        .on_menu_event(|app, event| glass::on_menu(app, event.id().as_ref()))
        .invoke_handler(tauri::generate_handler![
            glass::glass_state,
            glass::glass_set_view,
            glass::glass_save_size,
            glass::glass_set_frozen,
            glass::glass_set_lens,
            glass::glass_set_halo,
            glass::glass_set_see_through,
            glass::glass_set_fit_max,
            glass::glass_set_pane_lock,
            glass::glass_set_pane_fit,
            glass::glass_ui_scale_menu,
            glass::glass_menu,
            glass::glass_set_hovered,
            glass::glass_scroll,
            glass::glass_save_position,
            glass::glass_set_pinned,
            glass::glass_set_picture,
            glass::glass_hide,
            glass::app_quit,
            glass::glass_frame,
            dock::dock_snap,
            dock::dock_activate,
            dock::dock_menu,
            dock::dock_state,
            dock::dock_drawer,
            dock::dock_set_tab,
            dock::dock_drawer_resized,
            follow_session::follow_session_state,
            follow_session::follow_session_set,
            glass::hotkey_set_toggle,
            glass::follow_log_set,
            glass::glass_log,
            panel::panel_usage,
            panel::panel_show,
            panel::alerts_get,
            panel::alerts_set,
            panel::alerts_test,
            diff::panel_diffs,
            picture::dock_picture,
            picture::picture_show,
            frame::frame_state,
            frame::frame_release,
            frame::frame_step,
            diffwin::diffwin_toggle,
            diffwin::diffwin_is_open,
            diffwin::diffwin_dropped,
            diffwin::diffwin_attach,
            diffwin::diffwin_attached,
            glass::glass_set_shape,
            diff::file::panel_file_view,
            diff::worktree::panel_worktree,
            explain::explain_settings,
            explain::explain_set,
            explain::explain_key_set,
            explain::explain_key_clear,
            explain::explain_reset_confirmation,
            explain::explain_check_local,
            explain::explain_run,
            explain::explain_cancel,
            about::app_about,
            autostart::autostart_state,
            autostart::autostart_set,
            autostart::autostart_open_windows_settings,
            integration::integration_state,
            integration::integration_connect,
            integration::integration_disconnect,
            about::about_open_releases,
            stall::stall_note,
            stall::stall_log_state,
            stall::stall_log_show,
            probe::probe_state,
            probe::probe_set,
            probe::probe_show,
        ])
        .build(context)
        .expect("error while building ReviewGlass")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { .. } = event {
                begin_shutdown();
            }
            if let tauri::RunEvent::Exit = event {
                begin_shutdown();
                app.state::<capture::Engine>().stop();
            }
        });
}
