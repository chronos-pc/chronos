//! Closes the apps that are paused: first politely (like clicking their close button),
//! then for good after a short grace period. The user is told why, and can lift the
//! block for a few minutes from the notice.

use crate::{blocking, db, stats};
use chrono::Local;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const CHECK_EVERY: Duration = Duration::from_secs(2);
/// Time given to an app to close itself before it is stopped.
const GRACE: Duration = Duration::from_secs(5);
/// One notice per rule at most this often, if an app keeps coming back.
const NOTICE_EVERY: Duration = Duration::from_secs(60);

/// Sent to the interface when a paused app was closed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBlocked {
    pub rule_id: i64,
    pub name: String,
    pub category: String,
    pub icon: Option<String>,
    pub reason: String,
    pub until: Option<i64>,
    /// Minutes to wait before "Débloquer" takes effect.
    pub wait_min: i64,
    /// An unblock asked, starting then (unix seconds).
    pub unlock_at: Option<i64>,
}

pub fn spawn(conn: Connection, app: AppHandle) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("enforcer".into())
        .spawn(move || run(conn, app))?;
    Ok(())
}

fn run(conn: Connection, app: AppHandle) {
    let own_pid = std::process::id();
    // When each paused process was first asked to close.
    let mut closing: HashMap<u32, Instant> = HashMap::new();
    let mut noticed: HashMap<i64, Instant> = HashMap::new();
    loop {
        // Rules switched off with a wait: off for real once it is over.
        if let Err(error) = blocking::settle(&conn, Local::now().timestamp()) {
            log::warn!("cannot finish the switch-offs: {error}");
        }
        if let Err(error) = enforce(&conn, &app, own_pid, &mut closing, &mut noticed) {
            log::warn!("cannot apply the blocks: {error}");
        }
        std::thread::sleep(CHECK_EVERY);
    }
}

fn enforce(
    conn: &Connection,
    app: &AppHandle,
    own_pid: u32,
    closing: &mut HashMap<u32, Instant>,
    noticed: &mut HashMap<i64, Instant>,
) -> rusqlite::Result<()> {
    let pauses = blocking::current_pauses(conn, Local::now())?;
    if pauses.is_empty() {
        closing.clear();
        return Ok(());
    }
    let apps = db::apps(conn)?;
    let targets: Vec<(&blocking::Pause, &db::App)> = pauses
        .iter()
        .filter_map(|pause| {
            let target = apps.get(&pause.app_id)?;
            (target.kind == db::APP && !blocking::is_protected(target)).then_some((pause, target))
        })
        .collect();
    if targets.is_empty() {
        closing.clear();
        return Ok(());
    }

    let mut still_running = HashSet::new();
    for (pid, _) in crate::platform::processes() {
        if pid == own_pid {
            continue;
        }
        // The program, its launcher or helpers, or anything in the same Store package.
        let Some(running) = crate::platform::process_path(pid).map(|path| crate::identity::app_key(&path))
        else {
            continue;
        };
        let Some((pause, target)) = targets
            .iter()
            .find(|(_, target)| crate::identity::same_app(&target.path, &running))
        else {
            continue;
        };
        still_running.insert(pid);
        match closing.get(&pid) {
            None => {
                crate::platform::close_windows(pid);
                closing.insert(pid, Instant::now());
                notify(conn, app, pause, target, noticed);
            }
            Some(asked) if asked.elapsed() >= GRACE => {
                crate::platform::terminate(pid);
            }
            Some(_) => {}
        }
    }
    closing.retain(|pid, _| still_running.contains(pid));
    Ok(())
}

/// Brings the window forward with a notice saying what was paused and why.
fn notify(
    conn: &Connection,
    app: &AppHandle,
    pause: &blocking::Pause,
    target: &db::App,
    noticed: &mut HashMap<i64, Instant>,
) {
    if noticed
        .get(&pause.rule_id)
        .is_some_and(|last| last.elapsed() < NOTICE_EVERY)
    {
        return;
    }
    noticed.insert(pause.rule_id, Instant::now());
    let notice = AppBlocked {
        rule_id: pause.rule_id,
        name: target.name.clone(),
        category: target.category.clone(),
        icon: db::app_icon(conn, pause.app_id)
            .ok()
            .flatten()
            .map(|png| stats::data_url(&png)),
        reason: pause.reason.clone(),
        until: pause.until,
        wait_min: pause.wait_min,
        unlock_at: pause.unlock_at,
    };
    crate::show_main_window(app);
    if let Err(error) = app.emit("app-blocked", notice) {
        log::warn!("cannot show the block notice: {error}");
    }
}
