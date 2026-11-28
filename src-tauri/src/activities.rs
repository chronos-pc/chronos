//! Activities (categories): the four built in — work, social, video, other — and the
//! ones the user creates, with a name and a color. Each one says whether its time counts
//! toward the daily goal (work does not, at first). Built-in activities take their name
//! from the interface's language and their color from the color style.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// Colors offered for a new activity (they read well on every style).
pub const COLORS: [&str; 8] = ["#ff9f0a", "#ffd60a", "#30d158", "#40c8e0", "#0a84ff", "#bf5af2", "#ff375f", "#ac8e68"];
const MAX_CUSTOM: usize = 12;
const MAX_NAME: usize = 30;
pub const BUILT_IN: [&str; 4] = ["work", "social", "video", "other"];
/** Where the apps of a deleted activity go: it always exists. */
pub const FALLBACK: &str = "other";
/** Built-in activities as created: whether each counts toward the goal. */
const BUILT_IN_GOAL: [bool; 4] = [false, true, true, true];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    /// `None` for a built-in activity (named by the interface).
    pub name: Option<String>,
    /// `None` for a built-in activity (colored by the style).
    pub color: Option<String>,
    /// Its time counts toward the daily goal.
    pub in_goal: bool,
    pub builtin: bool,
}

/// What Réglages or the category sheet sends.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityInput {
    /// Missing: a new activity.
    pub id: Option<String>,
    pub name: Option<String>,
    pub color: Option<String>,
    pub in_goal: bool,
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<Activity>> {
    let mut statement = conn.prepare_cached("SELECT id, name, color, in_goal FROM categories ORDER BY position, rowid")?;
    let rows = statement.query_map([], |row| {
        let id: String = row.get(0)?;
        Ok(Activity {
            builtin: BUILT_IN.contains(&id.as_str()),
            id,
            name: row.get(1)?,
            color: row.get(2)?,
            in_goal: row.get(3)?,
        })
    })?;
    rows.collect()
}

pub fn exists(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM categories WHERE id = ?1)", [id], |row| row.get(0))
}

fn clean_name(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Donne un nom à cette activité".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("Un nom d'activité fait {MAX_NAME} caractères au plus"));
    }
    Ok(name)
}

fn clean_color(color: &str) -> Result<String, String> {
    let color = color.trim().to_ascii_lowercase();
    let valid = color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if valid { Ok(color) } else { Err("Couleur invalide".into()) }
}

/// Creates or changes an activity. Built-in ones only change whether they count toward the
/// goal. Errors are sentences for the user.
pub fn save(conn: &Connection, input: &ActivityInput, now_ms: i64) -> Result<Activity, String> {
    let sql = |error: rusqlite::Error| error.to_string();
    let existing = match &input.id {
        Some(id) => Some(list(conn).map_err(sql)?.into_iter().find(|a| &a.id == id).ok_or("Activité introuvable")?),
        None => None,
    };
    if let Some(activity) = existing.as_ref().filter(|a| a.builtin) {
        conn.execute(
            "UPDATE categories SET in_goal = ?2, updated = ?3 WHERE id = ?1",
            params![activity.id, input.in_goal, now_ms],
        )
        .map_err(sql)?;
        return Ok(Activity { in_goal: input.in_goal, ..activity.clone() });
    }
    let name = clean_name(input.name.as_deref().unwrap_or_default())?;
    let color = clean_color(input.color.as_deref().unwrap_or(COLORS[0]))?;
    let customs = list(conn).map_err(sql)?.into_iter().filter(|a| !a.builtin).collect::<Vec<_>>();
    let taken = customs.iter().any(|a| {
        Some(&a.id) != input.id.as_ref() && a.name.as_deref().is_some_and(|other| other.to_lowercase() == name.to_lowercase())
    });
    if taken {
        return Err("Une activité porte déjà ce nom".into());
    }
    let id = match &input.id {
        Some(id) => {
            conn.execute(
                "UPDATE categories SET name = ?2, color = ?3, in_goal = ?4, updated = ?5 WHERE id = ?1",
                params![id, name, color, input.in_goal, now_ms],
            )
            .map_err(sql)?;
            id.clone()
        }
        None => {
            if customs.len() >= MAX_CUSTOM {
                return Err(format!("{MAX_CUSTOM} activités personnalisées au plus"));
            }
            let id: String = conn
                .query_row("SELECT 'c' || lower(hex(randomblob(6)))", [], |row| row.get(0))
                .map_err(sql)?;
            conn.execute(
                "INSERT INTO categories (id, name, color, in_goal, position, updated)
                 VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(position), 0) + 1 FROM categories), ?5)",
                params![id, name, color, input.in_goal, now_ms],
            )
            .map_err(sql)?;
            id
        }
    };
    Ok(Activity { id, name: Some(name), color: Some(color), in_goal: input.in_goal, builtin: false })
}

/// Deletes an activity, built-in or not, except "other": its apps and websites go there.
pub fn delete(conn: &Connection, id: &str, now_ms: i64) -> Result<bool, String> {
    if id == FALLBACK {
        return Err("« Autre » reste toujours : c'est là que vont les logiciels et sites sans activité".into());
    }
    let sql = |error: rusqlite::Error| error.to_string();
    let removed = remove(conn, id).map_err(sql)?;
    if removed {
        conn.execute(
            "INSERT OR REPLACE INTO sync_deleted (kind, key, updated) VALUES ('category', ?1, ?2)",
            params![id, now_ms],
        )
        .map_err(sql)?;
    }
    Ok(removed)
}

/// Removes an activity (no trace for the sync): its apps go back to "other".
pub fn remove(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    if id == FALLBACK {
        return Ok(false);
    }
    conn.execute("UPDATE apps SET category = 'other' WHERE category = ?1", [id])?;
    Ok(conn.execute("DELETE FROM categories WHERE id = ?1", [id])? > 0)
}

/// Brings back the built-in activities deleted (as they were at first). Returns how many.
pub fn restore_built_in(conn: &Connection, now_ms: i64) -> rusqlite::Result<usize> {
    let mut restored = 0;
    for (position, (id, in_goal)) in BUILT_IN.iter().zip(BUILT_IN_GOAL).enumerate() {
        restored += conn.execute(
            "INSERT OR IGNORE INTO categories (id, in_goal, position, updated) VALUES (?1, ?2, ?3, ?4)",
            params![id, in_goal, position as i64, now_ms],
        )?;
        conn.execute("DELETE FROM sync_deleted WHERE kind = 'category' AND key = ?1", [id])?;
    }
    Ok(restored)
}

/// Modification time of an activity (0: never changed, or unknown).
pub fn updated(conn: &Connection, id: &str) -> rusqlite::Result<i64> {
    Ok(conn
        .query_row("SELECT updated FROM categories WHERE id = ?1", [id], |row| row.get(0))
        .optional()?
        .unwrap_or(0))
}

/// Writes an activity received from another PC (with its time).
pub fn put(conn: &Connection, id: &str, name: Option<&str>, color: Option<&str>, in_goal: bool, updated: i64) -> rusqlite::Result<()> {
    if let Some(position) = BUILT_IN.iter().position(|built_in| *built_in == id) {
        // Created again if it had been deleted here.
        conn.execute(
            "INSERT INTO categories (id, in_goal, position, updated) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET in_goal = excluded.in_goal, updated = excluded.updated",
            params![id, in_goal, position as i64, updated],
        )?;
        return Ok(());
    }
    conn.execute(
        "INSERT INTO categories (id, name, color, in_goal, position, updated)
         VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(position), 0) + 1 FROM categories), ?5)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name, color = excluded.color,
             in_goal = excluded.in_goal, updated = excluded.updated",
        params![id, name, color, in_goal, updated],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn input(id: Option<&str>, name: &str, color: &str, in_goal: bool) -> ActivityInput {
        ActivityInput { id: id.map(String::from), name: Some(name.into()), color: Some(color.into()), in_goal }
    }

    #[test]
    fn built_in_activities_exist_and_work_is_out_of_the_goal() {
        let conn = db::open_in_memory().unwrap();
        let all = list(&conn).unwrap();
        assert_eq!(all.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), BUILT_IN);
        assert!(!all[0].in_goal && all[1].in_goal);
        // Only the goal switch of a built-in activity changes.
        let work = save(&conn, &input(Some("work"), "Boulot", "#000000", true), 5).unwrap();
        assert!(work.in_goal && work.name.is_none());
    }

    #[test]
    fn every_activity_can_go_except_other_and_built_in_ones_come_back() {
        let conn = db::open_in_memory().unwrap();
        let site = db::ensure_site(&conn, "youtube.com", "video").unwrap();
        for id in ["work", "social", "video"] {
            assert!(delete(&conn, id, 1).unwrap());
        }
        assert!(delete(&conn, "other", 1).is_err());
        assert_eq!(list(&conn).unwrap().len(), 1);
        assert_eq!(db::apps(&conn).unwrap()[&site].category, "other");
        // A new app guessed as "work" lands in "other" while "work" is gone.
        let code = db::insert_app(
            &conn,
            &db::NewApp { path: "c:\\code.exe".into(), kind: db::APP, exe: "code.exe".into(), name: "Code".into(), category: "work", icon: None },
        )
        .unwrap();
        assert_eq!(db::apps(&conn).unwrap()[&code].category, "other");
        assert_eq!(restore_built_in(&conn, 2).unwrap(), 3);
        let all = list(&conn).unwrap();
        assert_eq!(all.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), BUILT_IN);
        assert!(!all[0].in_goal);
    }

    #[test]
    fn the_users_activities_are_checked_and_removed_cleanly() {
        let conn = db::open_in_memory().unwrap();
        let sport = save(&conn, &input(None, "  Sport   en salle ", "#30D158", true), 1).unwrap();
        assert_eq!(sport.name.as_deref(), Some("Sport en salle"));
        assert_eq!(sport.color.as_deref(), Some("#30d158"));
        assert!(save(&conn, &input(None, "sport EN salle", "#30d158", true), 2).is_err());
        assert!(save(&conn, &input(None, "Jeux", "rouge", true), 2).is_err());
        assert!(save(&conn, &input(None, "   ", "#30d158", true), 2).is_err());

        let site = db::ensure_site(&conn, "strava.com", "other").unwrap();
        db::set_category(&conn, site, &sport.id).unwrap();
        assert!(delete(&conn, &sport.id, 3).unwrap());
        assert_eq!(db::apps(&conn).unwrap()[&site].category, "other");
        assert_eq!(list(&conn).unwrap().len(), 4);
    }
}
