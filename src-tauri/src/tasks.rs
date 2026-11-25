//! A to-do list: tasks to do, validated with a click once done. Stored with the rest of
//! the data, on this PC only.

use rusqlite::{Connection, params};
use serde::Serialize;

/// Longest task accepted, in characters.
pub const MAX_TITLE: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: i64,
    pub title: String,
    /// When it was added (unix seconds).
    pub created: i64,
    /// When it was validated (unix seconds); `None` while it is to do.
    pub done: Option<i64>,
}

/// Tasks to do (oldest first), then the tasks done (latest first).
pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Task>> {
    let mut statement = conn.prepare_cached(
        "SELECT id, title, created, done FROM tasks
         ORDER BY done IS NOT NULL, done DESC, created, id",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(Task {
            id: row.get(0)?,
            title: row.get(1)?,
            created: row.get(2)?,
            done: row.get(3)?,
        })
    })?;
    rows.collect()
}

/// A title as typed, spaces and line breaks tidied. Errors are sentences for the user.
pub fn clean_title(title: &str) -> Result<String, String> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err("Écris d'abord ta tâche".into());
    }
    if title.chars().count() > MAX_TITLE {
        return Err(format!("Une tâche fait {MAX_TITLE} caractères au plus"));
    }
    Ok(title)
}

pub fn add(conn: &Connection, title: &str, now: i64) -> Result<Task, String> {
    let title = clean_title(title)?;
    conn.execute(
        "INSERT INTO tasks (title, created) VALUES (?1, ?2)",
        params![title, now],
    )
    .map_err(|error| error.to_string())?;
    Ok(Task {
        id: conn.last_insert_rowid(),
        title,
        created: now,
        done: None,
    })
}

/// Validates a task, or puts it back among the tasks to do. False when it does not exist.
/// Validating it again keeps the first time.
pub fn set_done(conn: &Connection, id: i64, done: bool, now: i64) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE tasks SET done = CASE WHEN ?2 THEN COALESCE(done, ?3) END WHERE id = ?1",
        params![id, done, now],
    )?;
    Ok(changed > 0)
}

pub fn rename(conn: &Connection, id: i64, title: &str) -> Result<bool, String> {
    let title = clean_title(title)?;
    let changed = conn
        .execute("UPDATE tasks SET title = ?2 WHERE id = ?1", params![id, title])
        .map_err(|error| error.to_string())?;
    Ok(changed > 0)
}

pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute("DELETE FROM tasks WHERE id = ?1", [id])? > 0)
}

/// Removes every task done; returns how many there were.
pub fn clear_done(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM tasks WHERE done IS NOT NULL", [])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use std::path::Path;

    #[test]
    fn titles_are_tidied_and_checked() {
        assert_eq!(clean_title("  Appeler\n  le   garage ").unwrap(), "Appeler le garage");
        assert!(clean_title(" \n ").is_err());
        assert!(clean_title(&"é".repeat(MAX_TITLE)).is_ok());
        assert!(clean_title(&"é".repeat(MAX_TITLE + 1)).is_err());
    }

    #[test]
    fn tasks_go_from_to_do_to_done_and_back() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        let script = add(&conn, "Écrire le script", 100).unwrap();
        let edit = add(&conn, "Monter la vidéo", 200).unwrap();
        let music = add(&conn, "Choisir la musique", 300).unwrap();
        assert!(set_done(&conn, script.id, true, 400).unwrap());
        assert!(set_done(&conn, music.id, true, 500).unwrap());
        // Validated again: the first time stays.
        assert!(set_done(&conn, script.id, true, 900).unwrap());

        let ids = |tasks: Vec<Task>| tasks.iter().map(|task| task.id).collect::<Vec<_>>();
        // To do first, then done, latest first.
        assert_eq!(ids(list(&conn).unwrap()), [edit.id, music.id, script.id]);
        assert_eq!(list(&conn).unwrap()[2].done, Some(400));

        assert!(set_done(&conn, music.id, false, 600).unwrap());
        assert_eq!(list(&conn).unwrap()[1].done, None);
        assert!(rename(&conn, edit.id, " Monter  la vidéo de demain ").unwrap());
        assert_eq!(list(&conn).unwrap()[0].title, "Monter la vidéo de demain");
        assert!(rename(&conn, edit.id, "").is_err());

        assert_eq!(clear_done(&conn).unwrap(), 1);
        assert!(delete(&conn, music.id).unwrap());
        assert!(!delete(&conn, music.id).unwrap());
        assert!(!set_done(&conn, music.id, true, 700).unwrap());
        assert_eq!(ids(list(&conn).unwrap()), [edit.id]);
    }
}
