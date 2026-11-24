//! Background loop: every second, note which app is in front and extend its session.

use crate::{categories, db, platform};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// No keyboard or mouse input for this long means the user has left…
const IDLE_AFTER_SECS: u64 = 3 * 60;
/// …unless an app keeps the screen awake (a video), up to this long.
const IDLE_WITH_VIDEO_MAX_SECS: u64 = 4 * 60 * 60;
/// How often the running session is written to disk.
const SAVE_EVERY_SECS: i64 = 5;
/// A pause longer than this (sleep, hibernation) starts a new session.
const MAX_GAP_SECS: i64 = 3;
const ICON_SIZE: u32 = 64;
/// Identity used for apps whose path Windows hides (run as administrator).
const PROTECTED_KEY: &str = "protected";

/// What the tracker sees right now, for the live indicator.
#[derive(Debug, Clone, Serialize)]
pub struct LiveStatus {
    /// "starting", "active", "idle" or "locked"
    pub state: &'static str,
    /// Name of the app being counted, if any.
    pub app: Option<String>,
}

impl LiveStatus {
    pub fn starting() -> Self {
        Self {
            state: "starting",
            app: None,
        }
    }
}

enum Seen {
    /// An app is in front and the user is there.
    App { key: String, path: Option<String> },
    /// This app's own window is in front: not counted.
    Own,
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
        let update = match observe(own_pid) {
            Seen::App { key, path } => match resolve_app(&conn, &mut known, &key, path.as_deref()) {
                Some((app, name)) => {
                    track(&conn, &mut running, app, now);
                    Some(("active", Some(name)))
                }
                None => {
                    stop(&conn, &mut running);
                    Some(("active", None))
                }
            },
            Seen::Own => {
                stop(&conn, &mut running);
                Some(("active", None))
            }
            Seen::Nothing => None,
            Seen::Idle => {
                stop(&conn, &mut running);
                Some(("idle", None))
            }
            Seen::Locked => {
                stop(&conn, &mut running);
                Some(("locked", None))
            }
        };
        if let Some((state, app)) = update {
            if let Ok(mut live) = status.lock() {
                live.state = state;
                live.app = app;
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn observe(own_pid: u32) -> Seen {
    if platform::screensaver_running() {
        return Seen::Idle;
    }
    let idle = platform::idle_seconds();
    let watching = idle < IDLE_WITH_VIDEO_MAX_SECS && platform::display_required();
    if idle >= IDLE_AFTER_SECS && !watching {
        return Seen::Idle;
    }
    let Some(front) = platform::foreground_app() else {
        return Seen::Nothing;
    };
    if front.pid == own_pid {
        // Our window hidden in the tray can still hold the focus: the user sees something else.
        return if front.visible { Seen::Own } else { Seen::Nothing };
    }
    let key = match &front.path {
        Some(path) => path.to_lowercase(),
        None => PROTECTED_KEY.to_string(),
    };
    if key.ends_with("\\lockapp.exe") {
        return Seen::Locked;
    }
    Seen::App {
        key,
        path: front.path,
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

fn resolve_app(
    conn: &Connection,
    known: &mut HashMap<String, (i64, String)>,
    key: &str,
    path: Option<&str>,
) -> Option<(i64, String)> {
    if let Some(found) = known.get(key) {
        return Some(found.clone());
    }
    let found = match db::find_app(conn, key) {
        Ok(Some(found)) => found,
        Ok(None) => register_app(conn, key, path)?,
        Err(error) => {
            log::warn!("cannot look up an app: {error}");
            return None;
        }
    };
    known.insert(key.to_string(), found.clone());
    Some(found)
}

/// First time an app is seen: name, category and icon, stored once.
fn register_app(conn: &Connection, key: &str, path: Option<&str>) -> Option<(i64, String)> {
    let exe = path
        .and_then(|p| Path::new(p).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = categories::display_name_override(&exe)
        .map(str::to_string)
        .or_else(|| path.and_then(platform::file_description))
        .or_else(|| (!exe.is_empty()).then(|| pretty_name(&exe)))
        .unwrap_or_else(|| "Application protégée".to_string());
    let category = categories::default_category(&exe);
    let icon = path.and_then(|p| platform::icon_png(p, ICON_SIZE));
    match db::insert_app(conn, key, &exe, &name, category, icon.as_deref()) {
        Ok(id) => Some((id, name)),
        Err(error) => {
            log::warn!("cannot register {exe}: {error}");
            None
        }
    }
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
}
