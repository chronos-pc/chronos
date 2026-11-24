//! Local SQLite storage: one row per app, one row per continuous stretch of use.
//! Nothing else is stored: no window titles, no keystrokes.

use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

pub struct App {
    pub name: String,
    pub category: String,
}

/// A continuous stretch of use of one app, in unix seconds (`end` excluded).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Session {
    pub app_id: i64,
    pub start: i64,
    pub end: i64,
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    let _mode: String =
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 1 {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS apps (
                 id       INTEGER PRIMARY KEY,
                 path     TEXT NOT NULL UNIQUE,  -- lowercase executable path, identifies the app
                 exe      TEXT NOT NULL,         -- file name, e.g. code.exe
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
             );
             PRAGMA user_version = 1;
             COMMIT;",
        )?;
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

pub fn insert_app(
    conn: &Connection,
    path: &str,
    exe: &str,
    name: &str,
    category: &str,
    icon: Option<&[u8]>,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO apps (path, exe, name, category, icon) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![path, exe, name, category, icon],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn apps(conn: &Connection) -> rusqlite::Result<HashMap<i64, App>> {
    let mut statement = conn.prepare_cached("SELECT id, name, category FROM apps")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            App {
                name: row.get(1)?,
                category: row.get(2)?,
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
