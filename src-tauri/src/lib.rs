mod blocking;
mod bridge;
mod categories;
mod db;
mod enforcer;
mod identity;
mod installed;
mod platform;
mod stats;
mod tasks;
mod tracker;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, Manager, State, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Passed when Windows starts the app at login: stay in the tray, no window.
const START_HIDDEN_FLAG: &str = "--minimized";
const DB_FILE: &str = "usage.db";
/// Setting: start with Windows was switched on once. Windows names the entry after the
/// app, so the name Chronos needed its own (the key used before was "autostart_initialized").
const AUTOSTART_SET: &str = "autostart_initialized_chronos";

/// Before the name Chronos (0.4), Windows started the app as "Temps Ecran": that entry
/// points to the old program, removed with it.
fn forget_old_autostart() {
    #[cfg(windows)]
    {
        for key in [
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ] {
            if let Ok(key) = windows_registry::CURRENT_USER.create(key) {
                let _ = key.remove_value("Temps Ecran");
            }
        }
    }
}

struct AppState {
    db: Mutex<rusqlite::Connection>,
    status: Arc<Mutex<tracker::LiveStatus>>,
    /// Programs listed in the Start menu, built in the background.
    installed: installed::SharedCache,
}

fn database<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, rusqlite::Connection>, String> {
    state.db.lock().map_err(|_| "Base de données indisponible".to_string())
}

#[tauri::command]
fn get_dashboard(period: stats::Period, state: State<'_, AppState>) -> Result<stats::Dashboard, String> {
    let conn = database(&state)?;
    stats::dashboard(&conn, period).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_usage(period: stats::Period, state: State<'_, AppState>) -> Result<stats::Usage, String> {
    let conn = database(&state)?;
    stats::usage(&conn, period).map_err(|error| error.to_string())
}

#[tauri::command]
fn set_category(id: i64, category: String, state: State<'_, AppState>) -> Result<(), String> {
    if !categories::is_valid(&category) {
        return Err(format!("Catégorie inconnue : {category}"));
    }
    let conn = database(&state)?;
    match db::set_category(&conn, id, &category) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Élément introuvable".into()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
fn get_blocking(state: State<'_, AppState>) -> Result<blocking::Overview, String> {
    let conn = database(&state)?;
    blocking::overview(&conn).map_err(|error| error.to_string())
}

/// Async: the first call may wait a few seconds for the list of installed programs, and
/// must not freeze the window meanwhile.
#[tauri::command]
async fn get_block_candidates(state: State<'_, AppState>) -> Result<Vec<blocking::Candidate>, String> {
    let cache = state.installed.clone();
    let installed = tauri::async_runtime::spawn_blocking(move || {
        installed::list(&cache, std::time::Duration::from_secs(8))
    })
    .await
    .map_err(|error| error.to_string())?;
    let conn = database(&state)?;
    blocking::candidates(&conn, &installed).map_err(|error| error.to_string())
}

#[tauri::command]
fn save_block_rule(rule: blocking::RuleInput, state: State<'_, AppState>) -> Result<i64, String> {
    let installed = installed::list(&state.installed, std::time::Duration::ZERO);
    let conn = database(&state)?;
    blocking::save(&conn, rule, &installed)
}

#[tauri::command]
fn delete_block_rule(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    match db::delete_rule(&conn, id) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Blocage introuvable".into()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
fn set_block_rule_enabled(id: i64, enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    match db::set_rule_enabled(&conn, id, enabled) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Blocage introuvable".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// "Débloquer N min": lifts one block for a while.
#[tauri::command]
fn snooze_block_rule(id: i64, minutes: i64, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    let until = tracker::unix_now() + minutes.clamp(1, blocking::MAX_SNOOZE_MIN) * 60;
    match db::snooze_rule(&conn, id, until) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Blocage introuvable".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// Starts a Focus session; returns when it ends (unix seconds).
#[tauri::command]
fn start_focus(minutes: i64, state: State<'_, AppState>) -> Result<i64, String> {
    let conn = database(&state)?;
    let until = tracker::unix_now() + minutes.clamp(1, blocking::MAX_FOCUS_MIN) * 60;
    db::set_focus_until(&conn, until).map_err(|error| error.to_string())?;
    Ok(until)
}

#[tauri::command]
fn stop_focus(state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    db::set_focus_until(&conn, 0).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_tasks(state: State<'_, AppState>) -> Result<Vec<tasks::Task>, String> {
    let conn = database(&state)?;
    tasks::list(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
fn add_task(title: String, state: State<'_, AppState>) -> Result<tasks::Task, String> {
    let conn = database(&state)?;
    tasks::add(&conn, &title, tracker::unix_now())
}

#[tauri::command]
fn set_task_done(id: i64, done: bool, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    match tasks::set_done(&conn, id, done, tracker::unix_now()) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Tâche introuvable".into()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
fn rename_task(id: i64, title: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    if tasks::rename(&conn, id, &title)? {
        Ok(())
    } else {
        Err("Tâche introuvable".into())
    }
}

#[tauri::command]
fn delete_task(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    match tasks::delete(&conn, id) {
        Ok(true) => Ok(()),
        Ok(false) => Err("Tâche introuvable".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// Removes the tasks done; returns how many.
#[tauri::command]
fn clear_done_tasks(state: State<'_, AppState>) -> Result<usize, String> {
    let conn = database(&state)?;
    tasks::clear_done(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> tracker::LiveStatus {
    state
        .status
        .lock()
        .map(|status| status.clone())
        .unwrap_or_else(|_| tracker::LiveStatus::starting())
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    !cfg!(debug_assertions) && app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("Disponible dans la version installée".into());
    }
    let manager = app.autolaunch();
    let result = if enabled { manager.enable() } else { manager.disable() };
    result.map_err(|error| error.to_string())
}

/// Brings the main window back (from the tray, the taskbar, a second launch, a block notice).
pub(crate) fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// `%APPDATA%\<identifier>`: the installed app and the development build each have theirs.
fn data_dir(identifier: &str) -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(identifier)
}

/// Development helper: `chronos --dump-dashboard day|week|month` prints what the
/// dashboard would receive.
fn dump_dashboard(db_path: &Path, period: &str) -> Result<(), Box<dyn std::error::Error>> {
    let period: stats::Period = serde_json::from_value(serde_json::Value::from(period))?;
    let conn = db::open(db_path)?;
    let mut dashboard = serde_json::to_value(stats::dashboard(&conn, period)?)?;
    // Icons are long base64 strings: show their size only.
    if let Some(top) = dashboard["top"].as_array_mut() {
        for app in top {
            if let Some(icon) = app["icon"].as_str() {
                app["icon"] = format!("<{} caractères>", icon.len()).into();
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&dashboard)?);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    let data_dir = data_dir(&context.config().identifier);
    let db_path = data_dir.join(DB_FILE);
    let args: Vec<String> = std::env::args().collect();

    // Started by Firefox for the extension: relay the tab in front, no window.
    if bridge::is_native_messaging_launch(&args) {
        let _ = std::fs::create_dir_all(&data_dir);
        if let Err(error) = bridge::serve(&db_path) {
            eprintln!("bridge: {error}");
        }
        return;
    }

    if cfg!(debug_assertions) {
        // Development helper: the programs the "Ajouter" sheet will offer.
        if args.iter().any(|arg| arg == "--list-installed") {
            let start = std::time::Instant::now();
            let apps = installed::scan();
            for app in &apps {
                let icon = app.icon.as_ref().map_or(0, Vec::len);
                println!("{:<40} icône {:>5} o  {}", app.name, icon, app.key);
            }
            println!("{} logiciels en {:?}", apps.len(), start.elapsed());
            return;
        }
        // Development helper: time how long reading an executable's name and icon takes.
        if let Some(i) = args.iter().position(|arg| arg == "--probe-app") {
            for path in &args[i + 1..] {
                let start = std::time::Instant::now();
                let name = platform::file_description(path);
                let after_name = start.elapsed();
                let icon = platform::icon_png(path, 64).map(|png| png.len());
                println!(
                    "{path}\n  nom : {name:?} ({after_name:?})\n  icône : {icon:?} octets ({:?} au total)",
                    start.elapsed()
                );
            }
            return;
        }
        if let Some(i) = args.iter().position(|arg| arg == "--dump-dashboard") {
            let period = args.get(i + 1).map(String::as_str).unwrap_or("day");
            if let Err(error) = dump_dashboard(&db_path, period) {
                eprintln!("{error}");
            }
            return;
        }
    }

    tauri::Builder::default()
        // Must come first: a second launch only brings the running app to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![START_HIDDEN_FLAG]),
        ))
        .setup(move |app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            std::fs::create_dir_all(&data_dir)?;
            let conn = db::open(&db_path)?;

            if !cfg!(debug_assertions) {
                // The installed app starts with Windows by default (the user can turn it off).
                if db::setting(&conn, AUTOSTART_SET)?.is_none() {
                    if let Err(error) = app.autolaunch().enable() {
                        log::warn!("cannot enable start with Windows: {error}");
                    }
                    db::set_setting(&conn, AUTOSTART_SET, "1")?;
                }
                forget_old_autostart();
                // Lets the Firefox extension find the bridge (development builds leave it alone).
                if let Err(error) = bridge::register(&data_dir) {
                    log::warn!("cannot register the Firefox bridge: {error}");
                }
            }

            let status = Arc::new(Mutex::new(tracker::LiveStatus::starting()));
            tracker::spawn(db::open(&db_path)?, status.clone())?;
            enforcer::spawn(db::open(&db_path)?, app.handle().clone())?;
            let installed = installed::SharedCache::default();
            installed::refresh(&installed); // ready by the time the user opens "Ajouter"
            app.manage(AppState {
                db: Mutex::new(conn),
                status,
                installed,
            });

            // Tray icon: the app keeps tracking while its window is closed.
            let open = MenuItem::with_id(app, "open", "Ouvrir", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main-tray")
                .tooltip("Chronos")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            // Started by Windows at login: stay discreetly in the tray.
            if !std::env::args().any(|arg| arg == START_HIDDEN_FLAG) {
                show_main_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window only hides it; "Quitter" in the tray menu really quits.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_dashboard,
            get_usage,
            set_category,
            get_blocking,
            get_block_candidates,
            save_block_rule,
            delete_block_rule,
            set_block_rule_enabled,
            snooze_block_rule,
            start_focus,
            stop_focus,
            get_tasks,
            add_task,
            set_task_done,
            rename_task,
            delete_task,
            clear_done_tasks,
            get_status,
            get_autostart,
            set_autostart
        ])
        .run(context)
        .expect("error while running tauri application");
}
