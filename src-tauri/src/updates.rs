//! Updates of the app itself (tauri-plugin-updater).
//!
//! Chronos reads `latest.json` on the project's release page: the newest version, its
//! installer's address and signature. Every installer is signed with the project's private
//! key (kept off the repository); the public key is in tauri.conf.json, so a file not signed
//! by that key is refused. Installing runs the NSIS installer in passive mode, which
//! replaces the app and starts it again (keeping `--minimized` when it had it).
//!
//! When: a minute after launch, then every day. With "Installer automatiquement" (on by
//! default) the update found at launch installs right away (Chronos starts with Windows, so
//! the PC updates when the user logs in); otherwise, or when found later in the day, a
//! notification card offers it.

use crate::notices::{self, Notice};
use crate::{db, i18n::tr, i18n::english};
use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// The release page's `latest.json`. None until the project has its public page.
pub const ENDPOINT: Option<&str> = Some("https://github.com/chronos-pc/chronos/releases/latest/download/latest.json");
/// Setting: "off" when the user installs updates by hand.
const AUTO_KEY: &str = "auto_update";
const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);

/// The update found by the last check, ready to install.
#[derive(Default)]
pub struct UpdateState {
    found: Mutex<Option<Update>>,
}

/// For Réglages.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    /// A release page is set: updates can be checked.
    pub configured: bool,
    pub auto: bool,
    /// Version found by the last check, if newer.
    pub available: Option<String>,
    pub notes: Option<String>,
}

/// Where to look: the release page, or in development builds `CHRONOS_UPDATE_URL`.
fn endpoint() -> Option<String> {
    if cfg!(debug_assertions) {
        if let Ok(url) = std::env::var("CHRONOS_UPDATE_URL") {
            return Some(url);
        }
    }
    ENDPOINT.map(String::from)
}

pub fn auto(conn: &rusqlite::Connection) -> bool {
    db::setting(conn, AUTO_KEY).ok().flatten().as_deref() != Some("off")
}

pub fn set_auto(conn: &rusqlite::Connection, on: bool) -> rusqlite::Result<()> {
    db::set_setting(conn, AUTO_KEY, if on { "on" } else { "off" })
}

pub fn info(app: &AppHandle, auto: bool) -> UpdateInfo {
    let found = app.state::<UpdateState>().found.lock().ok().and_then(|found| {
        found.as_ref().map(|update| (update.version.clone(), update.body.clone()))
    });
    UpdateInfo {
        current: app.package_info().version.to_string(),
        configured: endpoint().is_some(),
        auto,
        available: found.as_ref().map(|(version, _)| version.clone()),
        notes: found.and_then(|(_, notes)| notes),
    }
}

/// Asks the release page; keeps a newer version for `install`. Errors are sentences.
pub async fn check(app: &AppHandle) -> Result<Option<String>, String> {
    let Some(url) = endpoint() else { return Ok(None) };
    let url = url.parse().map_err(|_| "Adresse de mise à jour invalide".to_string())?;
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .and_then(|builder| builder.timeout(Duration::from_secs(30)).build())
        .map_err(|error| error.to_string())?;
    let update = updater.check().await.map_err(|error| {
        log::warn!("update check: {error}");
        "Impossible de vérifier les mises à jour pour le moment".to_string()
    })?;
    let version = update.as_ref().map(|update| update.version.clone());
    if let Ok(mut found) = app.state::<UpdateState>().found.lock() {
        *found = update;
    }
    Ok(version)
}

/// Downloads the update found, checks its signature, and installs it: the app closes, the
/// installer replaces it and starts it again. In development builds with
/// `CHRONOS_UPDATE_DRY_RUN`, stops after the signature check.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update = app.state::<UpdateState>().found.lock().ok().and_then(|found| found.clone());
    let update = match update {
        Some(update) => update,
        None => {
            check(app).await?;
            app.state::<UpdateState>()
                .found
                .lock()
                .ok()
                .and_then(|found| found.clone())
                .ok_or_else(|| "Chronos est déjà à jour".to_string())?
        }
    };
    let bytes = update.download(|_, _| {}, || {}).await.map_err(|error| {
        log::warn!("update download: {error}");
        "Le téléchargement de la mise à jour a échoué (fichier refusé ou connexion coupée)".to_string()
    })?;
    log::info!("update {} downloaded ({} bytes), signature verified", update.version, bytes.len());
    if cfg!(debug_assertions) && std::env::var_os("CHRONOS_UPDATE_DRY_RUN").is_some() {
        return Ok(());
    }
    // On Windows this starts the installer and ends this process.
    update.install(bytes).map_err(|error| error.to_string())
}

/// A card offering the update found.
fn offer(app: &AppHandle, version: &str) {
    let title = if english() { format!("Chronos {version} is available") } else { format!("Chronos {version} est disponible") };
    notices::post(
        app,
        Notice::new("update", "check", title, tr("Une nouvelle version est prête. L'installation prend quelques secondes.", "A new version is ready. Installing takes a few seconds."))
            .action("update", tr("Installer", "Install"))
            .action("dismiss", tr("Plus tard", "Later"))
            .timeout(0),
    );
}

/// The background checks (only when a release page is set).
pub fn spawn(app: AppHandle) {
    if endpoint().is_none() {
        return;
    }
    // Development tests (CHRONOS_UPDATE_URL) do not wait a minute.
    let first_delay = if cfg!(debug_assertions) && std::env::var_os("CHRONOS_UPDATE_URL").is_some() {
        Duration::from_secs(5)
    } else {
        FIRST_CHECK
    };
    tauri::async_runtime::spawn(async move {
        tokio_sleep(first_delay).await;
        let mut first = true;
        loop {
            match check(&app).await {
                Ok(Some(version)) => {
                    let auto = app.state::<crate::AppState>().db.lock().map(|conn| auto(&conn)).unwrap_or(true);
                    let dry_run = cfg!(debug_assertions) && std::env::var_os("CHRONOS_UPDATE_DRY_RUN").is_some();
                    log::info!("update {version} available (auto: {auto})");
                    if (first && auto) || dry_run {
                        if let Err(error) = install(&app).await {
                            log::warn!("update install: {error}");
                            offer(&app, &version);
                        }
                    } else {
                        offer(&app, &version);
                    }
                }
                Ok(None) => log::info!("Chronos is up to date"),
                Err(error) => log::warn!("{error}"),
            }
            first = false;
            tokio_sleep(CHECK_EVERY).await;
        }
    });
}

async fn tokio_sleep(duration: Duration) {
    // The async runtime of Tauri is Tokio, but without its timer exposed: sleep on a thread.
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(duration)).await;
}
