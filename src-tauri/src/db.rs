//! Local SQLite storage: one row per app or website, one row per continuous stretch
//! of use, the block rules and the user's tasks. Nothing else: no window titles, no page
//! addresses, no keystrokes.

use crate::identity;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

pub const APP: &str = "app";
pub const SITE: &str = "site";

pub struct App {
    /// Lowercase executable path, or `site:<domain>`.
    pub path: String,
    pub name: String,
    /// "app" or "site"
    pub kind: String,
    pub category: String,
}

/// A block rule on one app or website (see `blocking.rs` for what the modes mean).
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: i64,
    pub app_id: i64,
    /// "always", "schedule" or "quota"
    pub mode: String,
    /// Schedule, in minutes after midnight. `end < start` spans midnight.
    pub start_min: i64,
    pub end_min: i64,
    /// More slots of the same schedule (the first one is `start_min`–`end_min`).
    pub more_slots: Vec<Slot>,
    /// Days the rule applies: Monday = 1, Tuesday = 2, … Sunday = 64.
    pub days: i64,
    /// Quota: minutes allowed per day.
    pub quota_min: i64,
    pub enabled: bool,
    /// The user lifted the block until then (unix seconds)…
    pub snooze_until: i64,
    /// …starting then: on a rule with a wait, an unblock starts once the wait is over.
    pub snooze_from: i64,
    /// Minutes to wait before an unblock or a switch-off takes effect: 0, 1, 5 or 10.
    pub unlock_wait_min: i64,
    /// A switch-off asked on a rule with a wait happens then (unix seconds, 0: none).
    pub disable_at: i64,
    /// A lower level asked: the wait becomes `wait_lower_to` at `wait_lower_at` (0: none).
    pub wait_lower_to: i64,
    pub wait_lower_at: i64,
}

impl Rule {
    /// Every slot of its schedule: the first one, then the others.
    pub fn slots(&self) -> impl Iterator<Item = Slot> + '_ {
        std::iter::once(Slot { start_min: self.start_min, end_min: self.end_min })
            .chain(self.more_slots.iter().copied())
    }
}

/// A time slot of a schedule, in minutes after midnight (`end < start` spans midnight,
/// `end == start` is the whole day).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub start_min: i64,
    pub end_min: i64,
}

/// How the extra slots are stored and synced: "540-720,780-1080".
pub fn slots_to_text(slots: &[Slot]) -> String {
    slots.iter().map(|slot| format!("{}-{}", slot.start_min, slot.end_min)).collect::<Vec<_>>().join(",")
}

/// The slots of a stored text; anything malformed or outside the day is left out.
pub fn slots_from_text(text: &str) -> Vec<Slot> {
    text.split(',')
        .filter_map(|pair| {
            let (start, end) = pair.trim().split_once('-')?;
            let slot = Slot { start_min: start.parse().ok()?, end_min: end.parse().ok()? };
            ((0..1440).contains(&slot.start_min) && (0..1440).contains(&slot.end_min)).then_some(slot)
        })
        .collect()
}

/// A continuous stretch of use of one app, in unix seconds (`end` excluded).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Session {
    pub app_id: i64,
    pub start: i64,
    pub end: i64,
}

/// What the browser extension last reported about the tab in front.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserTab {
    /// Website domain; `None` for browser pages (new tab, settings) and private windows.
    pub domain: Option<String>,
    /// The tab is playing sound (a video, music).
    pub audible: bool,
    /// Unix seconds of the last report.
    pub updated: i64,
}

const SCHEMA_VERSION: i64 = 12;

const SCHEMA_V1: &str = "
    CREATE TABLE IF NOT EXISTS apps (
        id       INTEGER PRIMARY KEY,
        path     TEXT NOT NULL UNIQUE,  -- lowercase executable path, or site:<domain>
        exe      TEXT NOT NULL,         -- file name, e.g. code.exe ('' for websites)
        name     TEXT NOT NULL,         -- display name
        category TEXT NOT NULL,         -- work | social | video | other
        icon     BLOB                   -- PNG
    );
    CREATE TABLE IF NOT EXISTS sessions (
        id      INTEGER PRIMARY KEY,
        app_id  INTEGER NOT NULL REFERENCES apps(id),
        started INTEGER NOT NULL,       -- unix seconds
        ended   INTEGER NOT NULL        -- unix seconds, excluded
    );
    CREATE INDEX IF NOT EXISTS sessions_by_end ON sessions(ended);
    CREATE TABLE IF NOT EXISTS settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );";

const SCHEMA_V2: &str = "
    ALTER TABLE apps ADD COLUMN kind TEXT NOT NULL DEFAULT 'app';  -- app | site
    CREATE TABLE IF NOT EXISTS browser_tabs (
        browser TEXT PRIMARY KEY,       -- e.g. firefox
        domain  TEXT,
        audible INTEGER NOT NULL DEFAULT 0,
        updated INTEGER NOT NULL
    );";

const SCHEMA_V3: &str = "
    CREATE TABLE IF NOT EXISTS block_rules (
        id           INTEGER PRIMARY KEY,
        app_id       INTEGER NOT NULL UNIQUE REFERENCES apps(id),
        mode         TEXT NOT NULL,                 -- always | schedule | quota
        start_min    INTEGER NOT NULL DEFAULT 0,    -- schedule start, minutes after midnight
        end_min      INTEGER NOT NULL DEFAULT 0,    -- schedule end (excluded), may be past midnight
        days         INTEGER NOT NULL DEFAULT 127,  -- Monday = 1 … Sunday = 64
        quota_min    INTEGER NOT NULL DEFAULT 0,    -- quota: minutes allowed per day
        enabled      INTEGER NOT NULL DEFAULT 1,
        snooze_until INTEGER NOT NULL DEFAULT 0     -- block lifted by the user until then
    );";

const SCHEMA_V5: &str = "
    CREATE TABLE IF NOT EXISTS tasks (
        id      INTEGER PRIMARY KEY,
        title   TEXT NOT NULL,
        created INTEGER NOT NULL,       -- unix seconds
        done    INTEGER                 -- unix seconds when validated, NULL while to do
    );";

const SCHEMA_V6: &str = "
    CREATE TABLE IF NOT EXISTS focus_sessions (
        id          INTEGER PRIMARY KEY,
        started     INTEGER NOT NULL,   -- unix seconds
        planned_end INTEGER NOT NULL,
        ended       INTEGER,            -- NULL while running
        task_id     INTEGER             -- the task worked on, if any (kept if it is deleted)
    );";

/// Online sync (see sync.rs): tasks get a global id, tasks, rules and the daily goal get
/// a modification time (unix milliseconds) kept by triggers, and deletions leave a trace.
/// The triggers leave alone a change that sets `updated` itself (one received from
/// another PC). Other PCs' daily totals are kept in `remote_usage`.
const SCHEMA_V7: &str = "
    ALTER TABLE tasks ADD COLUMN uid TEXT;
    ALTER TABLE tasks ADD COLUMN updated INTEGER NOT NULL DEFAULT 0;
    UPDATE tasks SET uid = lower(hex(randomblob(16))),
        updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER);
    CREATE UNIQUE INDEX IF NOT EXISTS tasks_by_uid ON tasks(uid);
    ALTER TABLE block_rules ADD COLUMN updated INTEGER NOT NULL DEFAULT 0;
    UPDATE block_rules SET updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER);
    CREATE TABLE IF NOT EXISTS sync_deleted (
        kind    TEXT NOT NULL,          -- task | rule
        key     TEXT NOT NULL,          -- task uid, or the rule's target (apps.path)
        updated INTEGER NOT NULL,       -- unix milliseconds
        PRIMARY KEY (kind, key)
    );
    CREATE TABLE IF NOT EXISTS remote_usage (
        device  TEXT NOT NULL,          -- another PC of the same account
        day     TEXT NOT NULL,          -- YYYY-MM-DD, that PC's local date
        name    TEXT NOT NULL,          -- that PC's name
        seconds INTEGER NOT NULL,
        updated INTEGER NOT NULL,
        PRIMARY KEY (device, day)
    );
    CREATE TRIGGER IF NOT EXISTS tasks_added AFTER INSERT ON tasks WHEN NEW.uid IS NULL
    BEGIN
        UPDATE tasks SET uid = lower(hex(randomblob(16))),
            updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE id = NEW.id;
    END;
    CREATE TRIGGER IF NOT EXISTS tasks_changed AFTER UPDATE OF title, done ON tasks
    WHEN NEW.updated = OLD.updated
    BEGIN
        UPDATE tasks SET updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE id = NEW.id;
    END;
    CREATE TRIGGER IF NOT EXISTS tasks_deleted AFTER DELETE ON tasks WHEN OLD.uid IS NOT NULL
    BEGIN
        INSERT OR REPLACE INTO sync_deleted (kind, key, updated)
        VALUES ('task', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER IF NOT EXISTS rules_added AFTER INSERT ON block_rules WHEN NEW.updated = 0
    BEGIN
        UPDATE block_rules SET updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE id = NEW.id;
        DELETE FROM sync_deleted WHERE kind = 'rule' AND key = (SELECT path FROM apps WHERE id = NEW.app_id);
    END;
    CREATE TRIGGER IF NOT EXISTS rules_changed
    AFTER UPDATE OF mode, start_min, end_min, days, quota_min, enabled ON block_rules
    WHEN NEW.updated = OLD.updated
    BEGIN
        UPDATE block_rules SET updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE id = NEW.id;
    END;
    CREATE TRIGGER IF NOT EXISTS rules_deleted AFTER DELETE ON block_rules
    BEGIN
        INSERT OR REPLACE INTO sync_deleted (kind, key, updated)
        SELECT 'rule', path, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        FROM apps WHERE id = OLD.app_id;
    END;
    CREATE TRIGGER IF NOT EXISTS goal_added AFTER INSERT ON settings WHEN NEW.key = 'daily_goal_min'
    BEGIN
        INSERT OR REPLACE INTO settings (key, value)
        VALUES ('daily_goal_min:updated', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER IF NOT EXISTS goal_changed AFTER UPDATE OF value ON settings
    WHEN NEW.key = 'daily_goal_min' AND NEW.value <> OLD.value
    BEGIN
        INSERT OR REPLACE INTO settings (key, value)
        VALUES ('daily_goal_min:updated', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;";

/// The goal's change time without INSERT OR REPLACE: inside a trigger SQLite applies the
/// conflict rule of the statement that fired it instead (ABORT for the upsert of
/// `set_setting`), so from the second change on the goal could not be saved ("UNIQUE
/// constraint failed: settings.key").
const SCHEMA_V9: &str = "
    DROP TRIGGER IF EXISTS goal_added;
    DROP TRIGGER IF EXISTS goal_changed;
    CREATE TRIGGER goal_added AFTER INSERT ON settings WHEN NEW.key = 'daily_goal_min'
    BEGIN
        UPDATE settings SET value = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE key = 'daily_goal_min:updated';
        INSERT INTO settings (key, value)
        SELECT 'daily_goal_min:updated', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE NOT EXISTS (SELECT 1 FROM settings WHERE key = 'daily_goal_min:updated');
    END;
    CREATE TRIGGER goal_changed AFTER UPDATE OF value ON settings
    WHEN NEW.key = 'daily_goal_min' AND NEW.value <> OLD.value
    BEGIN
        UPDATE settings SET value = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE key = 'daily_goal_min:updated';
        INSERT INTO settings (key, value)
        SELECT 'daily_goal_min:updated', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE NOT EXISTS (SELECT 1 FROM settings WHERE key = 'daily_goal_min:updated');
    END;";

/// A wait before a block can be lifted, chosen per rule (0, 1, 5 or 10 minutes): an
/// unblock then starts later (`snooze_from`), a switch-off happens later (`disable_at`).
const SCHEMA_V10: &str = "
    ALTER TABLE block_rules ADD COLUMN unlock_wait_min INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE block_rules ADD COLUMN snooze_from INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE block_rules ADD COLUMN disable_at INTEGER NOT NULL DEFAULT 0;
    DROP TRIGGER IF EXISTS rules_changed;
    CREATE TRIGGER rules_changed
    AFTER UPDATE OF mode, start_min, end_min, days, quota_min, enabled, unlock_wait_min ON block_rules
    WHEN NEW.updated = OLD.updated
    BEGIN
        UPDATE block_rules SET updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE id = NEW.id;
    END;";

/// A blocking level lowered while the rule is on takes effect later.
const SCHEMA_V11: &str = "
    ALTER TABLE block_rules ADD COLUMN wait_lower_to INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE block_rules ADD COLUMN wait_lower_at INTEGER NOT NULL DEFAULT 0;";

/// More time slots per schedule rule ("540-720,780-1080"; the first stays in start_min and
/// end_min), synced like the rest of the rule.
const SCHEMA_V12: &str = "
    ALTER TABLE block_rules ADD COLUMN more_slots TEXT NOT NULL DEFAULT '';
    DROP TRIGGER IF EXISTS rules_changed;
    CREATE TRIGGER rules_changed
    AFTER UPDATE OF mode, start_min, end_min, more_slots, days, quota_min, enabled, unlock_wait_min ON block_rules
    WHEN NEW.updated = OLD.updated
    BEGIN
        UPDATE block_rules SET updated = CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
        WHERE id = NEW.id;
    END;";

/// Activities (see activities.rs): the four built in, work out of the daily goal.
const SCHEMA_V8: &str = "
    CREATE TABLE IF NOT EXISTS categories (
        id       TEXT PRIMARY KEY,      -- work | social | video | other | c<hex> (the user's)
        name     TEXT,                  -- NULL for built-in ones (named by the interface)
        color    TEXT,                  -- #rrggbb, NULL for built-in ones (colored by the style)
        in_goal  INTEGER NOT NULL DEFAULT 1,
        position INTEGER NOT NULL,
        updated  INTEGER NOT NULL DEFAULT 0  -- unix milliseconds, 0: never changed
    );
    INSERT OR IGNORE INTO categories (id, in_goal, position)
    VALUES ('work', 0, 0), ('social', 1, 1), ('video', 1, 2), ('other', 1, 3);";

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    let _mode: String =
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    // IMMEDIATE: the app and the Firefox bridge can open the database at the same moment.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 1 {
        tx.execute_batch(SCHEMA_V1)?;
    }
    if version < 2 {
        tx.execute_batch(SCHEMA_V2)?;
        clean_app_names(&tx)?;
    }
    if version < 3 {
        tx.execute_batch(SCHEMA_V3)?;
    }
    if version < 4 {
        rekey_apps(&tx)?;
    }
    if version < 5 {
        tx.execute_batch(SCHEMA_V5)?;
    }
    if version < 6 {
        tx.execute_batch(SCHEMA_V6)?;
    }
    if version < 7 {
        tx.execute_batch(SCHEMA_V7)?;
    }
    if version < 8 {
        tx.execute_batch(SCHEMA_V8)?;
    }
    if version < 9 {
        tx.execute_batch(SCHEMA_V9)?;
    }
    if version < 10 {
        tx.execute_batch(SCHEMA_V10)?;
    }
    if version < 11 {
        tx.execute_batch(SCHEMA_V11)?;
    }
    if version < 12 {
        tx.execute_batch(SCHEMA_V12)?;
    }
    if version < SCHEMA_VERSION {
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    tx.commit()
}

/// Version 0.3.1 identifies programs with `identity::app_key` (version folders replaced by
/// "*"): convert the paths stored before, and merge a program seen before and after an
/// update into one, with one history and one block rule.
/// A fresh database in memory, for the tests of other modules.
#[cfg(test)]
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    migrate(&mut conn)?;
    Ok(conn)
}

fn rekey_apps(conn: &Connection) -> rusqlite::Result<()> {
    let rows: Vec<(i64, String)> = {
        let mut statement = conn.prepare("SELECT id, path FROM apps WHERE kind = 'app' ORDER BY id")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut keepers: HashMap<String, i64> = HashMap::new();
    for (id, path) in rows {
        let key = identity::app_key(&path);
        match keepers.get(&key) {
            None => {
                if key != path {
                    conn.execute("UPDATE apps SET path = ?2 WHERE id = ?1", params![id, key])?;
                }
                keepers.insert(key, id);
            }
            Some(&keeper) => {
                conn.execute("UPDATE sessions SET app_id = ?2 WHERE app_id = ?1", params![id, keeper])?;
                conn.execute(
                    "UPDATE OR IGNORE block_rules SET app_id = ?2 WHERE app_id = ?1",
                    params![id, keeper],
                )?;
                conn.execute("DELETE FROM block_rules WHERE app_id = ?1", [id])?;
                conn.execute("DELETE FROM apps WHERE id = ?1", [id])?;
            }
        }
    }
    Ok(())
}

/// Version 0.1 could keep garbage after a NUL in names read from executables
/// ("Spotify\08\0FileV…"): keep the part before it.
fn clean_app_names(conn: &Connection) -> rusqlite::Result<()> {
    let fixes: Vec<(i64, String)> = {
        let mut statement = conn.prepare("SELECT id, name FROM apps")?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        rows.filter_map(Result::ok)
            .filter(|(_, name)| name.contains('\0'))
            .map(|(id, name)| (id, name.split('\0').next().unwrap_or_default().trim().to_string()))
            .collect()
    };
    for (id, name) in fixes {
        conn.execute("UPDATE apps SET name = ?2 WHERE id = ?1", params![id, name])?;
    }
    Ok(())
}

pub fn find_app(conn: &Connection, path: &str) -> rusqlite::Result<Option<(i64, String)>> {
    conn.query_row(
        "SELECT id, name FROM apps WHERE path = ?1",
        [path],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

/// An app or website seen for the first time.
pub struct NewApp {
    pub path: String,
    pub kind: &'static str,
    pub exe: String,
    pub name: String,
    pub category: &'static str,
    pub icon: Option<Vec<u8>>,
}

/// A new app or website; an activity the user deleted becomes "other".
pub fn insert_app(conn: &Connection, app: &NewApp) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO apps (path, kind, exe, name, category, icon)
         VALUES (?1, ?2, ?3, ?4,
                 CASE WHEN EXISTS (SELECT 1 FROM categories WHERE id = ?5) THEN ?5 ELSE 'other' END, ?6)",
        params![app.path, app.kind, app.exe, app.name, app.category, app.icon],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn apps(conn: &Connection) -> rusqlite::Result<HashMap<i64, App>> {
    let mut statement = conn.prepare_cached("SELECT id, path, name, kind, category FROM apps")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            App {
                path: row.get(1)?,
                name: row.get(2)?,
                kind: row.get(3)?,
                category: row.get(4)?,
            },
        ))
    })?;
    rows.collect()
}

/// The `apps` row of a website, created if it was never visited.
pub fn ensure_site(conn: &Connection, domain: &str, category: &'static str) -> rusqlite::Result<i64> {
    let path = format!("site:{domain}");
    if let Some((id, _)) = find_app(conn, &path)? {
        return Ok(id);
    }
    insert_app(
        conn,
        &NewApp {
            path,
            kind: SITE,
            exe: String::new(),
            name: domain.to_string(),
            category,
            icon: None,
        },
    )
}

const RULE_COLUMNS: &str =
    "id, app_id, mode, start_min, end_min, days, quota_min, enabled, snooze_until, snooze_from, unlock_wait_min, disable_at, \
     wait_lower_to, wait_lower_at, more_slots";

fn rule_from_row(row: &rusqlite::Row) -> rusqlite::Result<Rule> {
    Ok(Rule {
        id: row.get(0)?,
        app_id: row.get(1)?,
        mode: row.get(2)?,
        start_min: row.get(3)?,
        end_min: row.get(4)?,
        more_slots: slots_from_text(&row.get::<_, String>(14)?),
        days: row.get(5)?,
        quota_min: row.get(6)?,
        enabled: row.get(7)?,
        snooze_until: row.get(8)?,
        snooze_from: row.get(9)?,
        unlock_wait_min: row.get(10)?,
        disable_at: row.get(11)?,
        wait_lower_to: row.get(12)?,
        wait_lower_at: row.get(13)?,
    })
}

pub fn rules(conn: &Connection) -> rusqlite::Result<Vec<Rule>> {
    let mut statement = conn.prepare_cached(&format!("SELECT {RULE_COLUMNS} FROM block_rules ORDER BY id"))?;
    let rows = statement.query_map([], rule_from_row)?;
    rows.collect()
}

/// The rule of a website, if it has one.
pub fn rule_for_site(conn: &Connection, domain: &str) -> rusqlite::Result<Option<Rule>> {
    conn.query_row(
        &format!("SELECT {RULE_COLUMNS} FROM block_rules WHERE app_id = (SELECT id FROM apps WHERE path = ?1)"),
        [format!("site:{domain}")],
        rule_from_row,
    )
    .optional()
}

/// Creates the rule of an app or website, or replaces its settings. Returns its id.
pub fn save_rule(conn: &Connection, rule: &Rule) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO block_rules (app_id, mode, start_min, end_min, days, quota_min, enabled, unlock_wait_min, more_slots)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(app_id) DO UPDATE SET
             mode = excluded.mode, start_min = excluded.start_min, end_min = excluded.end_min,
             more_slots = excluded.more_slots, days = excluded.days, quota_min = excluded.quota_min, enabled = excluded.enabled,
             unlock_wait_min = excluded.unlock_wait_min,
             snooze_until = 0, snooze_from = 0, disable_at = 0, wait_lower_at = 0",
        params![
            rule.app_id,
            rule.mode,
            rule.start_min,
            rule.end_min,
            rule.days,
            rule.quota_min,
            rule.enabled,
            rule.unlock_wait_min,
            slots_to_text(&rule.more_slots)
        ],
    )?;
    conn.query_row(
        "SELECT id FROM block_rules WHERE app_id = ?1",
        [rule.app_id],
        |row| row.get(0),
    )
}

pub fn delete_rule(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM block_rules WHERE id = ?1", [id])? > 0)
}

/// Switches a rule on or off at once (and forgets any unblock or switch-off on its way).
pub fn set_rule_enabled(conn: &Connection, id: i64, enabled: bool) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE block_rules SET enabled = ?2, snooze_until = 0, snooze_from = 0, disable_at = 0, wait_lower_at = 0
         WHERE id = ?1",
        params![id, enabled],
    )?;
    Ok(changed > 0)
}

/// Lifts a block from `from` to `until` (unix seconds).
pub fn snooze_rule(conn: &Connection, id: i64, from: i64, until: i64) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE block_rules SET snooze_from = ?2, snooze_until = ?3 WHERE id = ?1",
        params![id, from, until],
    )?;
    Ok(changed > 0)
}

/// A switch-off that waits: the rule stays on until `at` (unix seconds).
pub fn set_disable_at(conn: &Connection, id: i64, at: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute("UPDATE block_rules SET disable_at = ?2 WHERE id = ?1", params![id, at])? > 0)
}

/// A lower level on its way: the wait becomes `to` at `at` (`at` 0 cancels it).
pub fn set_wait_lower(conn: &Connection, id: i64, to: i64, at: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE block_rules SET wait_lower_to = ?2, wait_lower_at = ?3 WHERE id = ?1",
        params![id, to, at],
    )? > 0)
}

/// Lower levels whose wait is over become real. Returns how many.
pub fn finish_lowerings(conn: &Connection, now: i64) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE block_rules SET unlock_wait_min = wait_lower_to, wait_lower_at = 0
         WHERE wait_lower_at > 0 AND wait_lower_at <= ?1",
        [now],
    )
}

/// Switches off for good the rules whose wait is over. Returns how many.
pub fn finish_disables(conn: &Connection, now: i64) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE block_rules SET enabled = 0, disable_at = 0, snooze_from = 0, snooze_until = 0
         WHERE disable_at > 0 AND disable_at <= ?1",
        [now],
    )
}

const FOCUS_KEY: &str = "focus_until";

/// End of the Focus session in unix seconds (0: none).
pub fn focus_until(conn: &Connection) -> rusqlite::Result<i64> {
    Ok(setting(conn, FOCUS_KEY)?
        .and_then(|value| value.parse().ok())
        .unwrap_or(0))
}

pub fn set_focus_until(conn: &Connection, until: i64) -> rusqlite::Result<()> {
    set_setting(conn, FOCUS_KEY, &until.to_string())
}

/// A setting holding a number (0 when missing or unreadable).
pub fn int_setting(conn: &Connection, key: &str) -> rusqlite::Result<i64> {
    Ok(setting(conn, key)?.and_then(|value| value.parse().ok()).unwrap_or(0))
}

pub fn set_int_setting(conn: &Connection, key: &str, value: i64) -> rusqlite::Result<()> {
    set_setting(conn, key, &value.to_string())
}

/// Starts logging a Focus session; a session still running is closed first.
pub fn start_focus_session(conn: &Connection, now: i64, planned_end: i64, task_id: Option<i64>) -> rusqlite::Result<i64> {
    end_focus_session(conn, now)?;
    conn.execute(
        "INSERT INTO focus_sessions (started, planned_end, task_id) VALUES (?1, ?2, ?3)",
        params![now, planned_end, task_id],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Closes the running Focus session at `at` (stopped early) or at its planned end.
pub fn end_focus_session(conn: &Connection, at: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE focus_sessions SET ended = MIN(planned_end, MAX(started, ?1)) WHERE ended IS NULL",
        [at],
    )?;
    Ok(())
}

/// The task of the running Focus session, if any.
pub fn focus_task(conn: &Connection, now: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT task_id FROM focus_sessions WHERE ended IS NULL AND planned_end > ?1
         ORDER BY id DESC LIMIT 1",
        [now],
        |row| row.get(0),
    )
    .optional()
    .map(Option::flatten)
}

/// Focus sessions overlapping [from, to): (count, seconds focused).
pub fn focus_between(conn: &Connection, from: i64, to: i64) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(MIN(COALESCE(ended, planned_end), ?2) - MAX(started, ?1)), 0)
         FROM focus_sessions WHERE started < ?2 AND COALESCE(ended, planned_end) > ?1",
        params![from, to],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

pub fn app_icon(conn: &Connection, id: i64) -> rusqlite::Result<Option<Vec<u8>>> {
    conn.query_row("SELECT icon FROM apps WHERE id = ?1", [id], |row| row.get(0))
        .optional()
        .map(Option::flatten)
}

/// Returns false when no app has this id.
pub fn set_category(conn: &Connection, id: i64, category: &str) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE apps SET category = ?2 WHERE id = ?1",
        params![id, category],
    )?;
    Ok(changed > 0)
}

pub fn start_session(conn: &Connection, app_id: i64, start: i64, end: i64) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO sessions (app_id, started, ended) VALUES (?1, ?2, ?3)",
        params![app_id, start, end],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn extend_session(conn: &Connection, id: i64, end: i64) -> rusqlite::Result<()> {
    conn.execute("UPDATE sessions SET ended = ?2 WHERE id = ?1", params![id, end])?;
    Ok(())
}

/// Sessions that overlap `[from, to)`, oldest first.
pub fn sessions_between(conn: &Connection, from: i64, to: i64) -> rusqlite::Result<Vec<Session>> {
    let mut statement = conn.prepare_cached(
        "SELECT app_id, started, ended FROM sessions
         WHERE ended > ?1 AND started < ?2
         ORDER BY started",
    )?;
    let rows = statement.query_map(params![from, to], |row| {
        Ok(Session {
            app_id: row.get(0)?,
            start: row.get(1)?,
            end: row.get(2)?,
        })
    })?;
    rows.collect()
}

pub fn browser_tab(conn: &Connection, browser: &str) -> rusqlite::Result<Option<BrowserTab>> {
    conn.query_row(
        "SELECT domain, audible, updated FROM browser_tabs WHERE browser = ?1",
        [browser],
        |row| {
            Ok(BrowserTab {
                domain: row.get(0)?,
                audible: row.get(1)?,
                updated: row.get(2)?,
            })
        },
    )
    .optional()
}

pub fn set_browser_tab(conn: &Connection, browser: &str, tab: &BrowserTab) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO browser_tabs (browser, domain, audible, updated) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(browser) DO UPDATE
         SET domain = excluded.domain, audible = excluded.audible, updated = excluded.updated",
        params![browser, tab.domain, tab.audible, tab.updated],
    )?;
    Ok(())
}

pub fn clear_browser_tab(conn: &Connection, browser: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM browser_tabs WHERE browser = ?1", [browser])?;
    Ok(())
}

pub fn setting(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| row.get(0))
        .optional()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_goal_can_change_again_and_again() {
        let conn = open_in_memory().unwrap();
        for minutes in [240, 270, 540, 540, 120] {
            set_int_setting(&conn, "daily_goal_min", minutes).unwrap();
        }
        assert_eq!(int_setting(&conn, "daily_goal_min").unwrap(), 120);
        let changed: i64 = setting(&conn, "daily_goal_min:updated").unwrap().unwrap().parse().unwrap();
        assert!(changed > 1_700_000_000_000, "change time in milliseconds: {changed}");
    }

    fn memory_db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn
    }

    #[test]
    fn migrations_create_the_latest_schema_and_are_idempotent() {
        let mut conn = memory_db();
        migrate(&mut conn).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn apps_keep_their_kind_and_category() {
        let conn = memory_db();
        let id = insert_app(
            &conn,
            &NewApp {
                path: "site:youtube.com".into(),
                kind: SITE,
                exe: String::new(),
                name: "youtube.com".into(),
                category: "video",
                icon: None,
            },
        )
        .unwrap();
        assert!(set_category(&conn, id, "work").unwrap());
        assert!(!set_category(&conn, id + 1, "work").unwrap());
        let apps = apps(&conn).unwrap();
        assert_eq!(apps[&id].kind, SITE);
        assert_eq!(apps[&id].category, "work");
    }

    #[test]
    fn a_program_seen_before_and_after_an_update_becomes_one() {
        let conn = memory_db();
        let app = |version: &str| NewApp {
            path: format!("c:\\users\\me\\appdata\\local\\discord\\app-{version}\\discord.exe"),
            kind: APP,
            exe: "discord.exe".into(),
            name: "Discord".into(),
            category: "social",
            icon: None,
        };
        let old = insert_app(&conn, &app("1.0.1")).unwrap();
        let new = insert_app(&conn, &app("1.0.2")).unwrap();
        start_session(&conn, old, 0, 100).unwrap();
        start_session(&conn, new, 200, 250).unwrap();
        let rule = Rule {
            id: 0,
            app_id: new,
            mode: "always".into(),
            start_min: 0,
            end_min: 0,
            more_slots: Vec::new(),
            days: 127,
            quota_min: 0,
            enabled: true,
            snooze_until: 0,
            snooze_from: 0,
            unlock_wait_min: 0,
            disable_at: 0,
            wait_lower_to: 0,
            wait_lower_at: 0,
        };
        save_rule(&conn, &rule).unwrap();

        rekey_apps(&conn).unwrap();

        let apps = apps(&conn).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[&old].path, "c:\\users\\me\\appdata\\local\\discord\\*\\discord.exe");
        let sessions = sessions_between(&conn, 0, 1000).unwrap();
        assert!(sessions.iter().all(|s| s.app_id == old));
        assert_eq!(sessions.len(), 2);
        assert_eq!(rules(&conn).unwrap()[0].app_id, old);
    }

    #[test]
    fn names_with_garbage_after_a_nul_are_cleaned() {
        let conn = memory_db();
        let id = insert_app(
            &conn,
            &NewApp {
                path: "c:\\spotify.exe".into(),
                kind: APP,
                exe: "spotify.exe".into(),
                name: "Spotify\u{0}8\u{0}FileV".into(),
                category: "other",
                icon: None,
            },
        )
        .unwrap();
        clean_app_names(&conn).unwrap();
        assert_eq!(apps(&conn).unwrap()[&id].name, "Spotify");
    }

    #[test]
    fn rules_are_saved_once_per_target_and_snoozed_by_domain() {
        let conn = memory_db();
        let site = ensure_site(&conn, "tiktok.com", "social").unwrap();
        assert_eq!(ensure_site(&conn, "tiktok.com", "social").unwrap(), site);
        let mut rule = Rule {
            id: 0,
            app_id: site,
            mode: "always".into(),
            start_min: 0,
            end_min: 0,
            more_slots: Vec::new(),
            days: 127,
            quota_min: 0,
            enabled: true,
            snooze_until: 0,
            snooze_from: 0,
            unlock_wait_min: 0,
            disable_at: 0,
            wait_lower_to: 0,
            wait_lower_at: 0,
        };
        let id = save_rule(&conn, &rule).unwrap();
        rule.mode = "quota".into();
        rule.quota_min = 30;
        // Same target: the rule is updated, not duplicated.
        assert_eq!(save_rule(&conn, &rule).unwrap(), id);
        let found = rule_for_site(&conn, "tiktok.com").unwrap().unwrap();
        assert!(snooze_rule(&conn, found.id, 900, 1000).unwrap());
        let saved = &rules(&conn).unwrap()[0];
        assert_eq!((saved.mode.as_str(), saved.quota_min, saved.snooze_from, saved.snooze_until), ("quota", 30, 900, 1000));
        assert!(rule_for_site(&conn, "youtube.com").unwrap().is_none());
        assert!(set_disable_at(&conn, id, 50).unwrap());
        assert_eq!(finish_disables(&conn, 49).unwrap(), 0);
        assert_eq!(finish_disables(&conn, 50).unwrap(), 1);
        assert!(!rules(&conn).unwrap()[0].enabled);
        assert!(set_rule_enabled(&conn, id, true).unwrap());
        assert!(set_rule_enabled(&conn, id, false).unwrap());
        assert!(!rules(&conn).unwrap()[0].enabled);
        assert!(delete_rule(&conn, id).unwrap());
        assert!(rules(&conn).unwrap().is_empty());
        set_focus_until(&conn, 42).unwrap();
        assert_eq!(focus_until(&conn).unwrap(), 42);
    }

    #[test]
    fn browser_tab_is_replaced_then_cleared() {
        let conn = memory_db();
        let tab = BrowserTab {
            domain: Some("tiktok.com".into()),
            audible: true,
            updated: 10,
        };
        set_browser_tab(&conn, "firefox", &tab).unwrap();
        let newer = BrowserTab { domain: None, audible: false, updated: 20 };
        set_browser_tab(&conn, "firefox", &newer).unwrap();
        assert_eq!(browser_tab(&conn, "firefox").unwrap(), Some(newer));
        clear_browser_tab(&conn, "firefox").unwrap();
        assert_eq!(browser_tab(&conn, "firefox").unwrap(), None);
    }
}
