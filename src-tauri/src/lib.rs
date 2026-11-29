mod activities;
mod blocking;
mod bridge;
mod categories;
mod coach;
mod db;
mod i18n;
mod enforcer;
mod identity;
mod installed;
mod notices;
mod platform;
mod site_icons;
mod stats;
mod sync;
mod tasks;
mod tracker;
mod updates;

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
/// WebView2 options, the same for every window (Windows requires it): Tauri's defaults,
/// plus sounds allowed without a click (the notification card plays one when it appears).
pub(crate) const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";
/// Setting: start with Windows was switched on once. Windows names the entry after the
/// app, so the name Chronos needed its own (the key used before was "autostart_initialized").
/// Setting: "0" when the user switched off "Lancer avec Windows" (on otherwise).
const AUTOSTART_WANTED: &str = "autostart_wanted";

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

pub(crate) struct AppState {
    pub(crate) db: Mutex<rusqlite::Connection>,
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
    let conn = database(&state)?;
    if !activities::exists(&conn, &category).map_err(|error| error.to_string())? {
        return Err(format!("Activité inconnue : {category}"));
    }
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
    blocking::delete(&conn, id, tracker::unix_now())
}

#[tauri::command]
/// Returns when a switch-off that waits will happen (unix seconds).
fn set_block_rule_enabled(id: i64, enabled: bool, state: State<'_, AppState>) -> Result<Option<i64>, String> {
    let conn = database(&state)?;
    blocking::switch(&conn, id, enabled, tracker::unix_now())
}

/// "Débloquer N min": lifts one block for a while, once the rule's wait is over.
#[tauri::command]
fn snooze_block_rule(id: i64, minutes: i64, state: State<'_, AppState>) -> Result<blocking::Unlock, String> {
    let conn = database(&state)?;
    let rule = db::rules(&conn)
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|rule| rule.id == id)
        .ok_or("Blocage introuvable")?;
    blocking::ask_unlock(&conn, &rule, minutes, tracker::unix_now()).map_err(|error| error.to_string())
}

/// Starts a Focus session, on a task or not; returns when it ends (unix seconds).
#[tauri::command]
fn start_focus(minutes: i64, task_id: Option<i64>, state: State<'_, AppState>) -> Result<i64, String> {
    let conn = database(&state)?;
    coach::start_focus(&conn, minutes, task_id, tracker::unix_now()).map_err(|error| error.to_string())
}

#[tauri::command]
fn stop_focus(state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    coach::stop_focus(&conn, tracker::unix_now()).map_err(|error| error.to_string())
}

/// "Évolution": `count` steps of screen time (unit) ending with the one holding `end` (now when null).
#[tauri::command]
fn get_timeline(unit: stats::Unit, end: Option<i64>, count: u32, state: State<'_, AppState>) -> Result<stats::Timeline, String> {
    let conn = database(&state)?;
    stats::timeline(&conn, unit, end, count).map_err(|error| error.to_string())
}

/// "Bilan de la semaine": 0 for this week, 1 for the previous one…
#[tauri::command]
fn get_week_summary(weeks_ago: u64, state: State<'_, AppState>) -> Result<stats::WeekSummary, String> {
    let conn = database(&state)?;
    stats::week_summary(&conn, weeks_ago.min(520)).map_err(|error| error.to_string())
}

/// Daily goal in minutes (0: none).
#[tauri::command]
fn get_goal(state: State<'_, AppState>) -> Result<i64, String> {
    let conn = database(&state)?;
    db::int_setting(&conn, stats::GOAL_KEY).map_err(|error| error.to_string())
}

#[tauri::command]
fn set_goal(minutes: i64, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    db::set_int_setting(&conn, stats::GOAL_KEY, minutes.clamp(0, 24 * 60)).map_err(|error| error.to_string())
}

/// Activities (categories): the four built in and the user's.
#[tauri::command]
fn get_activities(state: State<'_, AppState>) -> Result<Vec<activities::Activity>, String> {
    let conn = database(&state)?;
    activities::list(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
fn save_activity(activity: activities::ActivityInput, state: State<'_, AppState>) -> Result<activities::Activity, String> {
    let conn = database(&state)?;
    activities::save(&conn, &activity, tracker::unix_now() * 1000)
}

/// Brings back the built-in activities deleted; returns how many.
#[tauri::command]
fn restore_activities(state: State<'_, AppState>) -> Result<usize, String> {
    let conn = database(&state)?;
    activities::restore_built_in(&conn, tracker::unix_now() * 1000).map_err(|error| error.to_string())
}

/// Its apps and websites go back to "other".
#[tauri::command]
fn delete_activity(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    activities::delete(&conn, &id, tracker::unix_now() * 1000).map(|_| ())
}

/// Online sync (the interface encrypts and talks to the server: src/lib/sync.ts).
#[tauri::command]
fn sync_export(state: State<'_, AppState>) -> Result<Vec<sync::Record>, String> {
    let conn = database(&state)?;
    sync::export(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
fn sync_apply(records: Vec<sync::Record>, state: State<'_, AppState>) -> Result<sync::Applied, String> {
    let conn = database(&state)?;
    sync::apply(&conn, &records).map_err(|error| error.to_string())
}

#[tauri::command]
fn sync_devices(state: State<'_, AppState>) -> Result<Vec<sync::Device>, String> {
    let conn = database(&state)?;
    sync::devices(&conn).map_err(|error| error.to_string())
}

#[tauri::command]
fn sync_forget(state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    sync::forget_remote(&conn).map_err(|error| error.to_string())
}

/// "Navigateurs" in Réglages: which extensions talk to the app.
#[tauri::command]
fn get_browsers(state: State<'_, AppState>) -> Result<Vec<bridge::BrowserLink>, String> {
    let conn = database(&state)?;
    bridge::browser_links(&conn).map_err(|error| error.to_string())
}

/// Opens the folder of the extension to load in a browser ("firefox" or "chromium").
/// The installer ships both folders; development builds use the project's.
#[tauri::command]
fn open_extension_folder(kind: String, app: AppHandle) -> Result<(), String> {
    let folder = match kind.as_str() {
        "firefox" => "firefox",
        "chromium" => "chromium",
        _ => return Err("Navigateur inconnu".into()),
    };
    let shipped = app
        .path()
        .resource_dir()
        .map(|dir| dir.join("extensions").join(folder))
        .ok()
        .filter(|path| path.join("manifest.json").exists());
    let path = match shipped {
        Some(path) => path,
        None if cfg!(debug_assertions) => Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("extension").join(folder),
        None => return Err("Dossier de l'extension introuvable".into()),
    };
    std::process::Command::new("explorer")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

// The notification card (window "notice"). Async: they may create or move a window.
#[tauri::command]
async fn get_notice(app: AppHandle) -> Option<notices::Notice> {
    notices::current(&app)
}

#[tauri::command]
async fn notice_layout(id: u64, height: f64, app: AppHandle) -> Result<(), String> {
    notices::layout(&app, id, height).map_err(|error| error.to_string())
}

#[tauri::command]
async fn notice_dismiss(id: u64, app: AppHandle) {
    notices::dismiss(&app, id, true);
}

#[tauri::command]
async fn notice_action(id: u64, action: String, app: AppHandle) -> Result<(), String> {
    // Answers that open the main window keep the focus for it.
    let opens = matches!(action.split(':').next(), Some("open" | "summary"));
    notices::dismiss(&app, id, !opens);
    let state = app.state::<AppState>();
    let conn = state.db.lock().map_err(|_| "Base de données indisponible".to_string())?;
    coach::handle_action(&app, &conn, &action)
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
fn set_autostart(app: AppHandle, enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("Disponible dans la version installée".into());
    }
    let manager = app.autolaunch();
    let result = if enabled { manager.enable() } else { manager.disable() };
    result.map_err(|error| error.to_string())?;
    let conn = database(&state)?;
    db::set_setting(&conn, AUTOSTART_WANTED, if enabled { "1" } else { "0" }).map_err(|error| error.to_string())
}

/// Windows' start-up entry of the app (whatever Task Manager says about it).
fn has_startup_entry(name: &str) -> bool {
    #[cfg(windows)]
    {
        windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Run")
            .and_then(|key| key.get_string(name))
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        true
    }
}

/// Website logos downloaded from the websites themselves (on unless switched off).
#[tauri::command]
fn get_site_icons(state: State<'_, AppState>) -> Result<bool, String> {
    let conn = database(&state)?;
    Ok(site_icons::enabled(&conn))
}

#[tauri::command]
fn set_site_icons(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    site_icons::set_enabled(&conn, enabled).map_err(|error| error.to_string())
}

/// The tray menu, in the interface's language.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", i18n::tr("Ouvrir", "Open"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", i18n::tr("Quitter", "Quit"), true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

/// Réglages → Mises à jour.
#[tauri::command]
fn get_update_info(app: AppHandle, state: State<'_, AppState>) -> Result<updates::UpdateInfo, String> {
    let auto = updates::auto(&*database(&state)?);
    Ok(updates::info(&app, auto))
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<updates::UpdateInfo, String> {
    updates::check(&app).await?;
    let auto = updates::auto(&*app.state::<AppState>().db.lock().map_err(|_| "Base de données indisponible".to_string())?);
    Ok(updates::info(&app, auto))
}

/// Downloads, checks and installs: the app closes and starts again in its new version.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    updates::install(&app).await
}

#[tauri::command]
fn set_auto_update(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    updates::set_auto(&*database(&state)?, enabled).map_err(|error| error.to_string())
}

/// Réglages → Langue: the notifications, block reasons and tray menu follow.
#[tauri::command]
fn set_language(lang: String, app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let conn = database(&state)?;
    i18n::set(&conn, &lang).map_err(|error| error.to_string())?;
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_menu(tray_menu(&app).ok());
    }
    Ok(())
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
        if let Err(error) = bridge::serve(&db_path, bridge::launching_browser(&args)) {
            eprintln!("bridge: {error}");
        }
        return;
    }

    if cfg!(debug_assertions) {
        // Development helper: what the tracker and the cards see on screen right now.
        if args.iter().any(|arg| arg == "--probe-screen") {
            println!("{}", platform::describe_screen());
            return;
        }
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
        // Development helpers for scripts/test-sync.ts: the sync's database half, on any file.
        if let Some(i) = args.iter().position(|arg| arg == "--sync-export") {
            let Some(path) = args.get(i + 1) else { return };
            match db::open(Path::new(path)).and_then(|conn| sync::export(&conn)) {
                Ok(records) => println!("{}", serde_json::to_string(&records).unwrap_or_default()),
                Err(error) => eprintln!("{error}"),
            }
            return;
        }
        if let Some(i) = args.iter().position(|arg| arg == "--sync-apply") {
            let (Some(path), Some(file)) = (args.get(i + 1), args.get(i + 2)) else { return };
            let records: Vec<sync::Record> = match std::fs::read_to_string(file).map(|json| serde_json::from_str(&json)) {
                Ok(Ok(records)) => records,
                _ => {
                    eprintln!("enregistrements illisibles");
                    return;
                }
            };
            match db::open(Path::new(path)).and_then(|conn| sync::apply(&conn, &records)) {
                Ok(applied) => println!("{}", serde_json::to_string(&applied).unwrap_or_default()),
                Err(error) => eprintln!("{error}"),
            }
            return;
        }
        // Development helper: download websites' logos as PNG tiles into a folder.
        if let Some(i) = args.iter().position(|arg| arg == "--fetch-icon") {
            let Some(folder) = args.get(i + 1) else { return };
            site_icons::init_com();
            for domain in &args[i + 2..] {
                let start = std::time::Instant::now();
                match site_icons::fetch(domain) {
                    Some(png) => {
                        let path = Path::new(folder).join(format!("{domain}.png"));
                        let saved = std::fs::write(&path, &png).is_ok();
                        println!("{domain:<24} {:>6} o  {:?}  {}", png.len(), start.elapsed(), if saved { "enregistré" } else { "non enregistré" });
                    }
                    None => println!("{domain:<24} aucun logo  {:?}", start.elapsed()),
                }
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
        .manage(notices::Notices::default())
        .manage(updates::UpdateState::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(coach::CoachState::default())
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
            i18n::load(&conn);

            if !cfg!(debug_assertions) {
                // The installed app starts with Windows unless the user turned it off.
                // Installing a version by hand removes the entry (Tauri's installer keeps it
                // only for updates made from the app): put it back.
                let wanted = db::setting(&conn, AUTOSTART_WANTED)?.is_none_or(|value| value != "0");
                if wanted && !has_startup_entry(&app.package_info().name) {
                    if let Err(error) = app.autolaunch().enable() {
                        log::warn!("cannot enable start with Windows: {error}");
                    }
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
            site_icons::spawn(db::open(&db_path)?)?;
            coach::spawn(db::open(&db_path)?, app.handle().clone(), status.clone())?;
            let installed = installed::SharedCache::default();
            installed::refresh(&installed); // ready by the time the user opens "Ajouter"
            app.manage(AppState {
                db: Mutex::new(conn),
                status,
                installed,
            });
            updates::spawn(app.handle().clone());
            if cfg!(debug_assertions) && std::env::var_os("CHRONOS_DEMO_NOTICES").is_some() {
                // Development test: two cards in a row, each closing by itself.
                let app = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                    for (n, glyph) in [(1, "target"), (2, "coffee")] {
                        let card = notices::Notice::new(format!("demo-{n}"), glyph, format!("Carte d'essai {n}"), "Se ferme seule.");
                        notices::post(&app, card.action("dismiss", "OK").timeout(5));
                    }
                });
            }

            // Tray icon: the app keeps tracking while its window is closed.
            let menu = tray_menu(app.handle())?;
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
            set_autostart,
            get_site_icons,
            set_site_icons,
            get_week_summary,
            get_timeline,
            get_goal,
            set_goal,
            get_notice,
            notice_layout,
            notice_dismiss,
            notice_action,
            get_browsers,
            open_extension_folder,
            sync_export,
            sync_apply,
            sync_devices,
            sync_forget,
            get_activities,
            save_activity,
            delete_activity,
            restore_activities,
            set_language,
            get_update_info,
            check_update,
            install_update,
            set_auto_update
        ])
        .run(context)
        .expect("error while running tauri application");
}
