//! Local SQLite storage: one row per app or website, one row per continuous stretch
//! of use. Nothing else is stored: no window titles, no page addresses, no keystrokes.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

pub const APP: &str = "app";
pub const SITE: &str = "site";

pub struct App {
    pub name: String,
    /// "app" or "site"
    pub kind: String,
    pub category: String,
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

const SCHEMA_VERSION: i64 = 2;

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
    if version < SCHEMA_VERSION {
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    tx.commit()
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

pub fn insert_app(conn: &Connection, app: &NewApp) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO apps (path, kind, exe, name, category, icon) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![app.path, app.kind, app.exe, app.name, app.category, app.icon],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn apps(conn: &Connection) -> rusqlite::Result<HashMap<i64, App>> {
    let mut statement = conn.prepare_cached("SELECT id, name, kind, category FROM apps")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            App {
                name: row.get(1)?,
                kind: row.get(2)?,
                category: row.get(3)?,
            },
        ))
    })?;
    rows.collect()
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
