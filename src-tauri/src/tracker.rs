//! Background loop: every second, note which app (or which website, when the browser
//! extension tells us) is in front, and extend its session.

use crate::{categories, db, identity, platform};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// No keyboard or mouse input for this long means the user has left…
const IDLE_AFTER_SECS: u64 = 3 * 60;
/// …unless a video plays (screen kept awake, or a tab playing sound), up to this long.
const IDLE_WITH_VIDEO_MAX_SECS: u64 = 4 * 60 * 60;
/// How often the running session is written to disk.
const SAVE_EVERY_SECS: i64 = 5;
/// A pause longer than this (sleep, hibernation) starts a new session.
const MAX_GAP_SECS: i64 = 3;
/// The extension reports every 5 s: older news means it is gone.
const TAB_FRESH_SECS: i64 = 15;
const ICON_SIZE: u32 = 64;
/// Identity used for apps whose path Windows hides (run as administrator).
const PROTECTED_KEY: &str = "protected";

/// What the tracker sees right now, for the live indicator.
#[derive(Debug, Clone, Serialize)]
pub struct LiveStatus {
    /// "starting", "active", "idle" or "locked"
    pub state: &'static str,
    /// Name of the app or website being counted, if any.
    pub app: Option<String>,
    /// Its id in `apps` (for the coach's pause reminders).
    #[serde(skip)]
    pub app_id: Option<i64>,
}

impl LiveStatus {
    pub fn starting() -> Self {
        Self {
            state: "starting",
            app: None,
            app_id: None,
        }
    }
}

enum Seen {
    /// An app is in front and the user is there.
    App { key: String, path: Option<String> },
    /// A website is in front of the browser and the user is there.
    Site { domain: String },
    /// This app's own window is in front: not counted.
    Own,
    /// The taskbar, the desktop, Alt+Tab… with no big app under it: not counted.
    Shell,
    /// No window in front for a moment (switching windows): keep things as they are.
    Nothing,
    Idle,
    Locked,
}

struct Running {
    session: i64,
    app: i64,
    end: i64,
    saved_end: i64,
}

pub fn spawn(conn: Connection, status: Arc<Mutex<LiveStatus>>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("tracker".into())
        .spawn(move || run(conn, status))?;
    Ok(())
}

fn run(conn: Connection, status: Arc<Mutex<LiveStatus>>) {
    let own_pid = std::process::id();
    let mut known: HashMap<String, (i64, String)> = HashMap::new();
    let mut running: Option<Running> = None;
    loop {
        let now = unix_now();
        let counted = match observe(&conn, own_pid, now) {
            Seen::App { key, path } => Some(resolve_app(&conn, &mut known, &key, path.as_deref())),
            Seen::Site { domain } => Some(resolve_site(&conn, &mut known, &domain)),
            Seen::Own | Seen::Shell => Some(None),
            Seen::Nothing => None,
            Seen::Idle => {
                stop(&conn, &mut running);
                set_status(&status, "idle", None);
                None
            }
            Seen::Locked => {
                stop(&conn, &mut running);
                set_status(&status, "locked", None);
                None
            }
        };
        match counted {
            Some(Some((app, name))) => {
                track(&conn, &mut running, app, now);
                set_status(&status, "active", Some((app, name)));
            }
            Some(None) => {
                stop(&conn, &mut running);
                set_status(&status, "active", None);
            }
            None => {}
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn set_status(status: &Mutex<LiveStatus>, state: &'static str, app: Option<(i64, String)>) {
    if let Ok(mut live) = status.lock() {
        live.state = state;
        live.app_id = app.as_ref().map(|(id, _)| *id);
        live.app = app.map(|(_, name)| name);
    }
}

fn observe(conn: &Connection, own_pid: u32, now: i64) -> Seen {
    if platform::screensaver_running() {
        return Seen::Idle;
    }
    let Some(front) = platform::foreground_app() else {
        return Seen::Nothing;
    };
    // Stable across updates: "…\discord\app-1.0.9213\discord.exe" → "…\discord\*\discord.exe"
    let key = match &front.path {
        Some(path) => identity::app_key(path),
        None => PROTECTED_KEY.to_string(),
    };
    if key.ends_with("\\lockapp.exe") {
        return Seen::Locked;
    }
    // In a browser with our extension: which website is in front, and does it play sound?
    let exe = Path::new(&key)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tab = categories::browser_of(&exe)
        .and_then(|browser| db::browser_tab(conn, browser).ok().flatten())
        .filter(|tab| now - tab.updated <= TAB_FRESH_SECS);

    let idle = platform::idle_seconds();
    let playing = tab.as_ref().is_some_and(|tab| tab.audible) || platform::display_required();
    if idle >= IDLE_AFTER_SECS && !(idle < IDLE_WITH_VIDEO_MAX_SECS && playing) {
        return Seen::Idle;
    }
    if front.shell {
        return Seen::Shell;
    }
    if front.pid == own_pid {
        // Our window hidden in the tray can still hold the focus: the user sees something else.
        return if front.visible { Seen::Own } else { Seen::Nothing };
    }
    match tab.and_then(|tab| tab.domain) {
        Some(domain) => Seen::Site { domain },
        None => Seen::App {
            key,
            path: front.path,
        },
    }
}

/// Extends the running session, or closes it and opens a new one.
fn track(conn: &Connection, running: &mut Option<Running>, app: i64, now: i64) {
    if let Some(current) = running.as_mut() {
        if current.app == app && now <= current.end + MAX_GAP_SECS {
            current.end = now + 1;
            if current.end - current.saved_end >= SAVE_EVERY_SECS {
                save(conn, current);
            }
            return;
        }
    }
    stop(conn, running);
    match db::start_session(conn, app, now, now + 1) {
        Ok(session) => {
            *running = Some(Running {
                session,
                app,
                end: now + 1,
                saved_end: now + 1,
            })
        }
        Err(error) => log::warn!("cannot start a session: {error}"),
    }
}

fn save(conn: &Connection, current: &mut Running) {
    match db::extend_session(conn, current.session, current.end) {
        Ok(()) => current.saved_end = current.end,
        Err(error) => log::warn!("cannot save the session: {error}"),
    }
}

fn stop(conn: &Connection, running: &mut Option<Running>) {
    if let Some(mut current) = running.take() {
        if current.end != current.saved_end {
            save(conn, &mut current);
        }
    }
}

/// Finds an app or site by key, registering it the first time it is seen.
fn resolve(
    conn: &Connection,
    known: &mut HashMap<String, (i64, String)>,
    key: &str,
    register: impl FnOnce() -> Option<db::NewApp>,
) -> Option<(i64, String)> {
    if let Some(found) = known.get(key) {
        return Some(found.clone());
    }
    let found = match db::find_app(conn, key) {
        Ok(Some(found)) => found,
        Ok(None) => {
            let new = register()?;
            match db::insert_app(conn, &new) {
                Ok(id) => (id, new.name),
                Err(error) => {
                    log::warn!("cannot register {key}: {error}");
                    return None;
                }
            }
        }
        Err(error) => {
            log::warn!("cannot look up {key}: {error}");
            return None;
        }
    };
    known.insert(key.to_string(), found.clone());
    Some(found)
}

fn resolve_app(
    conn: &Connection,
    known: &mut HashMap<String, (i64, String)>,
    key: &str,
    path: Option<&str>,
) -> Option<(i64, String)> {
    resolve(conn, known, key, || {
        // First time this app is seen: name, category and icon, stored once.
        let exe = path
            .and_then(|p| Path::new(p).file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = categories::display_name_override(&exe)
            .map(str::to_string)
            .or_else(|| path.and_then(platform::file_description))
            .or_else(|| (!exe.is_empty()).then(|| pretty_name(&exe)))
            .unwrap_or_else(|| "Application protégée".to_string());
        Some(db::NewApp {
            path: key.to_string(),
            kind: db::APP,
            category: categories::default_category(&exe),
            icon: path.and_then(|p| platform::icon_png(p, ICON_SIZE)),
            exe,
            name,
        })
    })
}

fn resolve_site(
    conn: &Connection,
    known: &mut HashMap<String, (i64, String)>,
    domain: &str,
) -> Option<(i64, String)> {
    let key = format!("site:{domain}");
    resolve(conn, known, &key, || {
        Some(db::NewApp {
            path: key.clone(),
            kind: db::SITE,
            exe: String::new(),
            name: domain.to_string(),
            category: categories::site_category(domain),
            icon: None,
        })
    })
}

/// "notepad.exe" → "Notepad"
fn pretty_name(exe: &str) -> String {
    let stem = Path::new(exe)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| exe.to_string());
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => stem,
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_names_capitalize_the_file_stem() {
        assert_eq!(pretty_name("notepad.exe"), "Notepad");
        assert_eq!(pretty_name("Code.EXE"), "Code");
    }

    #[test]
    fn sites_are_registered_once_with_their_category() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        let mut known = HashMap::new();
        let (first, name) = resolve_site(&conn, &mut known, "tiktok.com").unwrap();
        known.clear(); // force a lookup in the database
        let (second, _) = resolve_site(&conn, &mut known, "tiktok.com").unwrap();
        assert_eq!(first, second);
        assert_eq!(name, "tiktok.com");
        let apps = db::apps(&conn).unwrap();
        assert_eq!(apps[&first].kind, db::SITE);
        assert_eq!(apps[&first].category, categories::SOCIAL);
    }
}
