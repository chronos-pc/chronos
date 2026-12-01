//! Online sync, the local half. The interface (src/lib/sync.ts) logs in, encrypts and
//! talks to the server; here the database is read into records and records from other
//! PCs are merged in, the most recent change winning (`updated`, unix milliseconds).
//!
//! Records: a task (`task`, its uid), a rule (`rule`, its target: `apps.path`), the
//! daily goal (`setting`), an activity (`category`, its id), and each PC's daily screen
//! time (`usage`, "<device>:<day>").

use crate::{activities, categories, db, stats, tracker};
use chrono::{Days, Local};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DEVICE_KEY: &str = "device_id";
const GOAL_UPDATED: &str = "daily_goal_min:updated";
/// Days of screen time each PC shares.
const USAGE_DAYS: u64 = 14;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub kind: String,
    pub key: String,
    /// Unix milliseconds of the change.
    pub updated: i64,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub value: Value,
}

/// What changed locally after a merge, so the interface can refresh.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    pub tasks: usize,
    pub rules: usize,
    pub goal: bool,
    /// Records older than the local version: the interface sends the local one again.
    pub older: Vec<String>,
}

/// This PC's id among the account's PCs (random, created once).
pub fn device_id(conn: &Connection) -> rusqlite::Result<String> {
    if let Some(id) = db::setting(conn, DEVICE_KEY)? {
        return Ok(id);
    }
    let id: String = conn.query_row("SELECT lower(hex(randomblob(8)))", [], |row| row.get(0))?;
    db::set_setting(conn, DEVICE_KEY, &id)?;
    Ok(id)
}

pub fn device_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Ce PC".into())
}

fn now_ms() -> i64 {
    tracker::unix_now() * 1000
}

/// Everything this PC shares, deletions included.
pub fn export(conn: &Connection) -> rusqlite::Result<Vec<Record>> {
    let mut records = Vec::new();
    let mut tasks = conn.prepare("SELECT uid, title, created, done, updated FROM tasks WHERE uid IS NOT NULL")?;
    for row in tasks.query_map([], |row| {
        Ok(Record {
            kind: "task".into(),
            key: row.get(0)?,
            value: json!({ "title": row.get::<_, String>(1)?, "created": row.get::<_, i64>(2)?, "done": row.get::<_, Option<i64>>(3)? }),
            updated: row.get(4)?,
            deleted: false,
        })
    })? {
        records.push(row?);
    }

    let mut rules = conn.prepare(
        "SELECT a.path, a.name, a.kind, a.category, a.exe, r.mode, r.start_min, r.end_min, r.days,
                r.quota_min, r.enabled, r.updated, r.unlock_wait_min, r.more_slots
         FROM block_rules r JOIN apps a ON a.id = r.app_id",
    )?;
    for row in rules.query_map([], |row| {
        Ok(Record {
            kind: "rule".into(),
            key: row.get(0)?,
            value: json!({
                "name": row.get::<_, String>(1)?,
                "kind": row.get::<_, String>(2)?,
                "category": row.get::<_, String>(3)?,
                "exe": row.get::<_, String>(4)?,
                "mode": row.get::<_, String>(5)?,
                "startMin": row.get::<_, i64>(6)?,
                "endMin": row.get::<_, i64>(7)?,
                "days": row.get::<_, i64>(8)?,
                "quotaMin": row.get::<_, i64>(9)?,
                "enabled": row.get::<_, bool>(10)?,
                "unlockWait": row.get::<_, i64>(12)?,
                "moreSlots": row.get::<_, String>(13)?,
            }),
            updated: row.get(11)?,
            deleted: false,
        })
    })? {
        records.push(row?);
    }

    let mut categories = conn.prepare("SELECT id, name, color, in_goal, updated FROM categories WHERE updated > 0")?;
    for row in categories.query_map([], |row| {
        Ok(Record {
            kind: "category".into(),
            key: row.get(0)?,
            value: json!({
                "name": row.get::<_, Option<String>>(1)?,
                "color": row.get::<_, Option<String>>(2)?,
                "inGoal": row.get::<_, bool>(3)?,
            }),
            updated: row.get(4)?,
            deleted: false,
        })
    })? {
        records.push(row?);
    }

    let mut deleted = conn.prepare("SELECT kind, key, updated FROM sync_deleted")?;
    for row in deleted.query_map([], |row| {
        Ok(Record { kind: row.get(0)?, key: row.get(1)?, updated: row.get(2)?, deleted: true, value: Value::Null })
    })? {
        records.push(row?);
    }

    let goal_updated = db::int_setting(conn, GOAL_UPDATED)?;
    if goal_updated > 0 {
        records.push(Record {
            kind: "setting".into(),
            key: stats::GOAL_KEY.into(),
            updated: goal_updated,
            deleted: false,
            value: json!({ "value": db::int_setting(conn, stats::GOAL_KEY)? }),
        });
    }

    let device = device_id(conn)?;
    let name = device_name();
    let today = Local::now().date_naive();
    for days_ago in 0..USAGE_DAYS {
        let day = today - Days::new(days_ago);
        let seconds = stats::day_seconds(conn, day)?;
        if seconds == 0 {
            continue;
        }
        // A day over changes no more; today's total is shared every 5 minutes at most.
        let updated = if days_ago == 0 { now_ms() / 300_000 * 300_000 } else { stats::day_end(day) * 1000 };
        records.push(Record {
            kind: "usage".into(),
            key: format!("{device}:{}", day.format("%Y-%m-%d")),
            updated,
            deleted: false,
            value: json!({ "name": name, "seconds": seconds }),
        });
    }
    Ok(records)
}

/// Merges records received from the server: a record wins if it is more recent than the
/// local version.
pub fn apply(conn: &Connection, records: &[Record]) -> rusqlite::Result<Applied> {
    let mut applied = Applied::default();
    let own_device = device_id(conn)?;
    let tx = conn.unchecked_transaction()?;
    for record in records {
        let won = match record.kind.as_str() {
            "task" => apply_task(&tx, record)?,
            "rule" => apply_rule(&tx, record)?,
            "category" => apply_category(&tx, record)?,
            "setting" if record.key == stats::GOAL_KEY => apply_goal(&tx, record)?,
            "usage" => {
                apply_usage(&tx, record, &own_device)?;
                Merge::Skipped
            }
            _ => Merge::Skipped,
        };
        match won {
            Merge::Applied => match record.kind.as_str() {
                "task" => applied.tasks += 1,
                "rule" | "category" => applied.rules += 1,
                _ => applied.goal = true,
            },
            Merge::Older => applied.older.push(format!("{}:{}", record.kind, record.key)),
            Merge::Skipped => {}
        }
    }
    tx.commit()?;
    Ok(applied)
}

enum Merge {
    Applied,
    /// The local version is more recent.
    Older,
    Skipped,
}

fn local_version(conn: &Connection, kind: &str, key: &str, live: Option<i64>) -> rusqlite::Result<i64> {
    let gone: Option<i64> = conn
        .query_row("SELECT updated FROM sync_deleted WHERE kind = ?1 AND key = ?2", [kind, key], |row| row.get(0))
        .optional()?;
    Ok(live.unwrap_or(0).max(gone.unwrap_or(0)))
}

fn apply_task(conn: &Connection, record: &Record) -> rusqlite::Result<Merge> {
    let local: Option<(i64, i64)> = conn
        .query_row("SELECT id, updated FROM tasks WHERE uid = ?1", [&record.key], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let version = local_version(conn, "task", &record.key, local.map(|(_, updated)| updated))?;
    if record.updated < version {
        return Ok(Merge::Older);
    }
    if record.updated == version {
        return Ok(Merge::Skipped);
    }
    if record.deleted {
        if let Some((id, _)) = local {
            conn.execute("DELETE FROM tasks WHERE id = ?1", [id])?;
        }
        conn.execute(
            "INSERT OR REPLACE INTO sync_deleted (kind, key, updated) VALUES ('task', ?1, ?2)",
            params![record.key, record.updated],
        )?;
        return Ok(Merge::Applied);
    }
    let title = record.value["title"].as_str().unwrap_or_default();
    let created = record.value["created"].as_i64().unwrap_or(record.updated / 1000);
    let done = record.value["done"].as_i64();
    match local {
        Some((id, _)) => conn.execute(
            "UPDATE tasks SET title = ?2, done = ?3, updated = ?4 WHERE id = ?1",
            params![id, title, done, record.updated],
        )?,
        None => conn.execute(
            "INSERT INTO tasks (title, created, done, uid, updated) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![title, created, done, record.key, record.updated],
        )?,
    };
    conn.execute("DELETE FROM sync_deleted WHERE kind = 'task' AND key = ?1", [&record.key])?;
    Ok(Merge::Applied)
}

fn apply_rule(conn: &Connection, record: &Record) -> rusqlite::Result<Merge> {
    let app: Option<i64> = conn
        .query_row("SELECT id FROM apps WHERE path = ?1", [&record.key], |row| row.get(0))
        .optional()?;
    let local: Option<(i64, i64)> = match app {
        Some(app) => conn
            .query_row("SELECT id, updated FROM block_rules WHERE app_id = ?1", [app], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?,
        None => None,
    };
    let version = local_version(conn, "rule", &record.key, local.map(|(_, updated)| updated))?;
    if record.updated < version {
        return Ok(Merge::Older);
    }
    if record.updated == version {
        return Ok(Merge::Skipped);
    }
    if record.deleted {
        if let Some((id, _)) = local {
            conn.execute("DELETE FROM block_rules WHERE id = ?1", [id])?;
        }
        conn.execute(
            "INSERT OR REPLACE INTO sync_deleted (kind, key, updated) VALUES ('rule', ?1, ?2)",
            params![record.key, record.updated],
        )?;
        return Ok(Merge::Applied);
    }
    let value = &record.value;
    let text = |name: &str| value[name].as_str().unwrap_or_default().to_string();
    let number = |name: &str| value[name].as_i64().unwrap_or(0);
    let app = match app {
        Some(app) => app,
        // A rule made on another PC for something never seen here.
        None => {
            let site = record.key.starts_with("site:");
            let category = categories::valid_or_other(&text("category"));
            db::insert_app(
                conn,
                &db::NewApp {
                    path: record.key.clone(),
                    kind: if site { db::SITE } else { db::APP },
                    exe: if site { String::new() } else { text("exe") },
                    name: text("name"),
                    category,
                    icon: None,
                },
            )?
        }
    };
    conn.execute(
        "INSERT INTO block_rules (app_id, mode, start_min, end_min, days, quota_min, enabled, updated, unlock_wait_min,
                                  more_slots)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(app_id) DO UPDATE SET
             mode = excluded.mode, start_min = excluded.start_min, end_min = excluded.end_min,
             more_slots = excluded.more_slots,
             days = excluded.days, quota_min = excluded.quota_min, enabled = excluded.enabled,
             updated = excluded.updated, unlock_wait_min = excluded.unlock_wait_min",
        params![
            app,
            text("mode"),
            number("startMin"),
            number("endMin"),
            number("days"),
            number("quotaMin"),
            value["enabled"].as_bool().unwrap_or(true),
            record.updated,
            number("unlockWait"),
            db::slots_to_text(&db::slots_from_text(&text("moreSlots")))
        ],
    )?;
    conn.execute("DELETE FROM sync_deleted WHERE kind = 'rule' AND key = ?1", [&record.key])?;
    Ok(Merge::Applied)
}

fn apply_category(conn: &Connection, record: &Record) -> rusqlite::Result<Merge> {
    let version = local_version(conn, "category", &record.key, Some(activities::updated(conn, &record.key)?))?;
    if record.updated < version {
        return Ok(Merge::Older);
    }
    if record.updated == version {
        return Ok(Merge::Skipped);
    }
    if record.deleted {
        activities::remove(conn, &record.key)?;
        conn.execute(
            "INSERT OR REPLACE INTO sync_deleted (kind, key, updated) VALUES ('category', ?1, ?2)",
            params![record.key, record.updated],
        )?;
        return Ok(Merge::Applied);
    }
    let value = &record.value;
    activities::put(
        conn,
        &record.key,
        value["name"].as_str(),
        value["color"].as_str(),
        value["inGoal"].as_bool().unwrap_or(true),
        record.updated,
    )?;
    conn.execute("DELETE FROM sync_deleted WHERE kind = 'category' AND key = ?1", [&record.key])?;
    Ok(Merge::Applied)
}

fn apply_goal(conn: &Connection, record: &Record) -> rusqlite::Result<Merge> {
    let version = db::int_setting(conn, GOAL_UPDATED)?;
    if record.updated < version {
        return Ok(Merge::Older);
    }
    if record.updated == version {
        return Ok(Merge::Skipped);
    }
    let goal = record.value["value"].as_i64().unwrap_or(0).clamp(0, 24 * 60);
    db::set_int_setting(conn, stats::GOAL_KEY, goal)?;
    // After the value: the trigger stamped the time of now, the record's time is the right one.
    db::set_int_setting(conn, GOAL_UPDATED, record.updated)?;
    Ok(Merge::Applied)
}

fn apply_usage(conn: &Connection, record: &Record, own_device: &str) -> rusqlite::Result<()> {
    let Some((device, day)) = record.key.split_once(':') else { return Ok(()) };
    if device == own_device {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO remote_usage (device, day, name, seconds, updated) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(device, day) DO UPDATE SET name = excluded.name, seconds = excluded.seconds,
             updated = excluded.updated
         WHERE excluded.updated >= remote_usage.updated",
        params![
            device,
            day,
            record.value["name"].as_str().unwrap_or("Un autre PC"),
            record.value["seconds"].as_i64().unwrap_or(0),
            record.updated
        ],
    )?;
    Ok(())
}

/// The account's PCs and their screen time, for Réglages → Compte.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub name: String,
    pub this_pc: bool,
    pub today_minutes: f64,
    pub week_minutes: f64,
    /// Last news from that PC (unix seconds); `None` for this one.
    pub last_seen: Option<i64>,
}

pub fn devices(conn: &Connection) -> rusqlite::Result<Vec<Device>> {
    let today = Local::now().date_naive();
    let week: Vec<String> = (0..7)
        .map(|days| (today - Days::new(days)).format("%Y-%m-%d").to_string())
        .collect();
    let mut list = vec![Device {
        name: device_name(),
        this_pc: true,
        today_minutes: stats::day_seconds(conn, today)? as f64 / 60.0,
        week_minutes: (0..7)
            .map(|days| stats::day_seconds(conn, today - Days::new(days)))
            .sum::<rusqlite::Result<i64>>()? as f64
            / 60.0,
        last_seen: None,
    }];
    let mut devices: Vec<(String, f64, f64, i64)> = Vec::new();
    let mut by_device = conn.prepare("SELECT DISTINCT device FROM remote_usage")?;
    let ids: Vec<String> = by_device.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
    for id in ids {
        let mut name = String::new();
        let (mut today_secs, mut week_secs, mut seen) = (0, 0, 0);
        let mut days = conn.prepare("SELECT name, day, seconds, updated FROM remote_usage WHERE device = ?1")?;
        for row in days.query_map([&id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?))
        })? {
            let (row_name, day, seconds, updated) = row?;
            if updated >= seen {
                seen = updated;
                name = row_name;
            }
            if day == week[0] {
                today_secs += seconds;
            }
            if week.contains(&day) {
                week_secs += seconds;
            }
        }
        devices.push((name, today_secs as f64 / 60.0, week_secs as f64 / 60.0, seen / 1000));
    }
    devices.sort_by(|a, b| b.3.cmp(&a.3));
    list.extend(devices.into_iter().map(|(name, today_minutes, week_minutes, seen)| Device {
        name,
        this_pc: false,
        today_minutes,
        week_minutes,
        last_seen: Some(seen),
    }));
    Ok(list)
}

/// Logging out forgets the other PCs' figures (they belong to the account).
pub fn forget_remote(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM remote_usage", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks;

    fn record<'a>(records: &'a [Record], kind: &str) -> Vec<&'a Record> {
        records.iter().filter(|record| record.kind == kind).collect()
    }

    #[test]
    fn local_changes_are_stamped_and_deletions_remembered() {
        let conn = db::open_in_memory().unwrap();
        let task = tasks::add(&conn, "Monter la vidéo", 1_000).unwrap();
        let exported = export(&conn).unwrap();
        let first = record(&exported, "task")[0].clone();
        assert!(first.updated > 0 && first.key.len() == 32);
        assert_eq!(first.value["title"], "Monter la vidéo");

        tasks::delete(&conn, task.id).unwrap();
        let exported = export(&conn).unwrap();
        let gone = record(&exported, "task");
        assert_eq!(gone.len(), 1);
        assert!(gone[0].deleted && gone[0].key == first.key);
    }

    #[test]
    fn the_most_recent_change_wins_on_both_pcs() {
        let here = db::open_in_memory().unwrap();
        let there = db::open_in_memory().unwrap();
        tasks::add(&here, "Écrire le script", 1_000).unwrap();
        db::set_int_setting(&here, stats::GOAL_KEY, 180).unwrap();
        let site = db::ensure_site(&here, "tiktok.com", "social").unwrap();
        db::save_rule(
            &here,
            &db::Rule {
                id: 0,
                app_id: site,
                mode: "quota".into(),
                start_min: 0,
                end_min: 0,
                more_slots: Vec::new(),
                days: 127,
                quota_min: 30,
                enabled: true,
                snooze_until: 0,
                snooze_from: 0,
                unlock_wait_min: 0,
                disable_at: 0,
                wait_lower_to: 0,
                wait_lower_at: 0,
            },
        )
        .unwrap();

        // Everything reaches the other PC…
        let sent = export(&here).unwrap();
        let applied = apply(&there, &sent).unwrap();
        assert_eq!((applied.tasks, applied.rules, applied.goal), (1, 1, true));
        assert_eq!(tasks::list(&there).unwrap()[0].title, "Écrire le script");
        assert_eq!(db::int_setting(&there, stats::GOAL_KEY).unwrap(), 180);
        assert_eq!(db::rules(&there).unwrap()[0].quota_min, 30);
        // …and coming back changes nothing (no echo).
        let echo = apply(&here, &export(&there).unwrap()).unwrap();
        assert_eq!((echo.tasks, echo.rules, echo.goal), (0, 0, false));

        // An older version loses, and is reported to be sent again.
        let mut stale = record(&sent, "task")[0].clone();
        stale.updated -= 10_000;
        stale.value["title"] = json!("Ancien titre");
        let result = apply(&there, &[stale]).unwrap();
        assert_eq!(result.older.len(), 1);
        assert_eq!(tasks::list(&there).unwrap()[0].title, "Écrire le script");

        // A deletion made later wins.
        let mut deletion = record(&sent, "rule")[0].clone();
        deletion.updated += 10_000;
        deletion.deleted = true;
        apply(&there, &[deletion]).unwrap();
        assert!(db::rules(&there).unwrap().is_empty());
    }

    #[test]
    fn other_pcs_screen_time_is_kept_apart() {
        let conn = db::open_in_memory().unwrap();
        let today = Local::now().format("%Y-%m-%d").to_string();
        let usage = |seconds: i64, updated: i64| Record {
            kind: "usage".into(),
            key: format!("abc123:{today}"),
            updated,
            deleted: false,
            value: json!({ "name": "PC-SALON", "seconds": seconds }),
        };
        apply(&conn, &[usage(3_600, 2_000), usage(60, 1_000)]).unwrap();
        let devices = devices(&conn).unwrap();
        assert_eq!(devices.len(), 2);
        assert!(devices[0].this_pc);
        assert_eq!(devices[1].name, "PC-SALON");
        assert_eq!(devices[1].today_minutes, 60.0);
    }
}
