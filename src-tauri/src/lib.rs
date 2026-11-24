mod categories;
mod db;
mod platform;
mod stats;
mod tracker;

use std::sync::{Arc, Mutex};
use tauri::{
    AppHandle, Manager, State, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Passed when Windows starts the app at login: stay in the tray, no window.
const START_HIDDEN_FLAG: &str = "--minimized";

struct AppState {
    db: Mutex<rusqlite::Connection>,
    status: Arc<Mutex<tracker::LiveStatus>>,
}

#[tauri::command]
fn get_dashboard(period: stats::Period, state: State<'_, AppState>) -> Result<stats::Dashboard, String> {
    let conn = state.db.lock().map_err(|_| "Base de données indisponible".to_string())?;
    stats::dashboard(&conn, period).map_err(|error| error.to_string())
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

/// Brings the main window back (from the tray, the taskbar or a second launch).
fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Development helper: `temps-ecran --dump-dashboard day|week|month` prints what the
/// dashboard would receive, using the data of the installed app.
fn dump_dashboard(period: &str) -> Result<(), Box<dyn std::error::Error>> {
    let period: stats::Period = serde_json::from_value(serde_json::Value::from(period))?;
    let db_path = std::path::PathBuf::from(std::env::var("APPDATA")?)
        .join("com.tempsecran.desktop")
        .join("usage.db");
    let conn = db::open(&db_path)?;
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
    let args: Vec<String> = std::env::args().collect();
    if cfg!(debug_assertions) {
        if let Some(i) = args.iter().position(|arg| arg == "--dump-dashboard") {
            let period = args.get(i + 1).map(String::as_str).unwrap_or("day");
            if let Err(error) = dump_dashboard(period) {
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
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Local database, in the app's own data folder.
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("usage.db");
            let conn = db::open(&db_path)?;

            // The installed app starts with Windows by default (the user can turn it off).
            if !cfg!(debug_assertions) && db::setting(&conn, "autostart_initialized")?.is_none() {
                if let Err(error) = app.autolaunch().enable() {
                    log::warn!("cannot enable start with Windows: {error}");
                }
                db::set_setting(&conn, "autostart_initialized", "1")?;
            }

            let status = Arc::new(Mutex::new(tracker::LiveStatus::starting()));
            tracker::spawn(db::open(&db_path)?, status.clone())?;
            app.manage(AppState {
                db: Mutex::new(conn),
                status,
            });

            // Tray icon: the app keeps tracking while its window is closed.
            let open = MenuItem::with_id(app, "open", "Ouvrir", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut tray = TrayIconBuilder::with_id("main-tray")
                .tooltip("Temps d'écran")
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
            get_status,
            get_autostart,
            set_autostart
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
