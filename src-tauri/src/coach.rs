//! The coach: a thread that turns what happens into gentle notifications.
//! - daily goal: a word 15 minutes before it, and once it is reached;
//! - pause reminders ("remind" rules): after N minutes in a row on an app or website;
//! - Focus on a task: when the session ends (validate the task, take a 5-minute break),
//!   then when the break ends;
//! - the weekly summary, from Sunday 19:00 (or at the next chance).

use crate::notices::{self, Notice};
use crate::tracker::LiveStatus;
use crate::i18n::{duration, english, tr};
use crate::{blocking, db, identity, stats, tasks, tracker};
use chrono::{Datelike, Days, Local, Timelike, Weekday};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const TICK: Duration = Duration::from_secs(5);
/// Leaving an app for longer than this starts its count again.
const AWAY_RESETS_SECS: i64 = 120;
/// "Dans 10 min" on a reminder.
const REMIND_LATER_SECS: i64 = 10 * 60;
/// The heads-up before the daily goal.
const GOAL_WARNING_MIN: i64 = 15;
/// Pomodoro: work, then break.
pub const FOCUS_TASK_MIN: i64 = 25;
pub const BREAK_MIN: i64 = 5;

const FOCUS_ANNOUNCED: &str = "focus_announced";
const BREAK_ANNOUNCED: &str = "break_announced";
const BREAK_TASK: &str = "break_task";
const GOAL_NOTIFIED: &str = "goal_notified";
const WEEK_NOTIFIED: &str = "week_notified";

/// "Dans 10 min" pressed on a reminder: rule id → until when it keeps quiet.
#[derive(Default)]
pub struct CoachState {
    remind_later: Mutex<HashMap<i64, i64>>,
}

/// Time in a row on a reminder's target.
struct Streak {
    secs: i64,
    last_seen: i64,
    /// Next reminder once `secs` reaches this.
    next: i64,
}

pub fn spawn(conn: Connection, app: AppHandle, status: Arc<Mutex<LiveStatus>>) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("coach".into())
        .spawn(move || run(conn, app, status))
        .map(|_| ())
}

fn run(conn: Connection, app: AppHandle, status: Arc<Mutex<LiveStatus>>) {
    let mut streaks: HashMap<i64, Streak> = HashMap::new();
    let mut last = tracker::unix_now();
    loop {
        std::thread::sleep(TICK);
        let now = tracker::unix_now();
        // A long gap (sleep, hibernation) is not time spent on anything.
        let elapsed = (now - last).clamp(0, 30);
        last = now;
        let front = status.lock().ok().and_then(|live| live.app_id);
        for result in [
            focus_and_break(&conn, &app, now),
            daily_goal(&conn, &app),
            reminders(&conn, &app, &mut streaks, front, now, elapsed),
            weekly_summary(&conn, &app),
        ] {
            if let Err(error) = result {
                log::warn!("coach: {error}");
            }
        }
        notices::flush(&app);
    }
}

fn focus_and_break(conn: &Connection, app: &AppHandle, now: i64) -> rusqlite::Result<()> {
    let focus_until = db::focus_until(conn)?;
    if focus_until > 0 && focus_until <= now && db::int_setting(conn, FOCUS_ANNOUNCED)? != focus_until {
        db::set_int_setting(conn, FOCUS_ANNOUNCED, focus_until)?;
        let session: Option<(i64, Option<i64>)> = conn
            .query_row(
                "SELECT started, task_id FROM focus_sessions WHERE planned_end = ?1 ORDER BY id DESC LIMIT 1",
                [focus_until],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        db::end_focus_session(conn, focus_until)?;
        let _ = app.emit("focus-changed", ());
        let minutes = session.map_or(0, |(started, _)| (focus_until - started) / 60);
        let task = session
            .and_then(|(_, task)| task)
            .and_then(|id| task_title(conn, id).ok().flatten().map(|title| (id, title)));
        let notice = match task {
            Some((id, title)) => Notice::new(
                "focus",
                "bolt",
                tr("Session Focus terminée", "Focus session over"),
                if english() { format!("“{title}”: is it done?") } else { format!("« {title} » : c'est fait ?") },
            )
            .action(format!("task-done:{id}"), tr("Valider la tâche", "Mark as done"))
            .action(format!("break:{id}"), format!("{} {BREAK_MIN} min", tr("Pause", "Break")))
            .timeout(0),
            None => Notice::new(
                "focus",
                "bolt",
                tr("Session Focus terminée", "Focus session over"),
                if english() {
                    format!("{} of focus. Well done!", duration(minutes))
                } else {
                    format!("{} de concentration. Bien joué !", duration(minutes))
                },
            )
            .action("dismiss", "OK"),
        };
        notices::post(app, notice.sound("success"));
    }

    let break_until = db::int_setting(conn, blocking::BREAK_KEY)?;
    if break_until > 0 && break_until <= now && db::int_setting(conn, BREAK_ANNOUNCED)? != break_until {
        db::set_int_setting(conn, BREAK_ANNOUNCED, break_until)?;
        let _ = app.emit("focus-changed", ());
        let task = db::int_setting(conn, BREAK_TASK)?;
        let title = task_title(conn, task)?;
        let body = match (&title, english()) {
            (Some(title), true) => format!("Back to “{title}”?"),
            (Some(title), false) => format!("On repart sur « {title} » ?"),
            (None, true) => "Ready to start again?".to_string(),
            (None, false) => "On repart ?".to_string(),
        };
        let resume = if title.is_some() { format!("focus:{task}") } else { "focus:0".to_string() };
        notices::post(
            app,
            Notice::new("focus", "coffee", tr("Pause terminée", "Break over"), body)
                .action(resume, format!("{} {FOCUS_TASK_MIN} min", tr("Reprendre", "Resume")))
                .action("dismiss", tr("Plus tard", "Later"))
                .timeout(0),
        );
    }
    Ok(())
}

fn task_title(conn: &Connection, id: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT title FROM tasks WHERE id = ?1 AND done IS NULL", [id], |row| row.get(0))
        .optional()
}

fn daily_goal(conn: &Connection, app: &AppHandle) -> rusqlite::Result<()> {
    let Some(goal) = stats::daily_goal(conn)? else { return Ok(()) };
    // Only the activities chosen for the goal count (work does not, at first).
    let used = stats::today_goal_seconds(conn)? / 60;
    let today = Local::now().format("%Y-%m-%d").to_string();
    let notified = db::setting(conn, GOAL_NOTIFIED)?.unwrap_or_default();
    let level = notified
        .strip_prefix(&format!("{today}:"))
        .and_then(|level| level.parse::<u8>().ok())
        .unwrap_or(0);
    let notice = if used >= goal && level < 2 {
        db::set_setting(conn, GOAL_NOTIFIED, &format!("{today}:2"))?;
        Notice::new(
            "goal",
            "target",
            tr("Objectif du jour atteint", "Daily goal reached"),
            if english() {
                format!("{} of screen time today. How about a real break?", duration(used))
            } else {
                format!("{} d'écran aujourd'hui. Et si tu faisais une vraie pause ?", duration(used))
            },
        )
        .action("dismiss", "OK")
        .timeout(20)
    } else if goal > 2 * GOAL_WARNING_MIN && used >= goal - GOAL_WARNING_MIN && used < goal && level < 1 {
        db::set_setting(conn, GOAL_NOTIFIED, &format!("{today}:1"))?;
        Notice::new(
            "goal",
            "target",
            if english() {
                format!("{} left before your goal", duration(goal - used))
            } else {
                format!("Plus que {} avant ton objectif", duration(goal - used))
            },
            if english() {
                format!("Daily goal: {} of screen time.", duration(goal))
            } else {
                format!("Objectif du jour : {} d'écran.", duration(goal))
            },
        )
        .action("dismiss", "OK")
    } else {
        return Ok(());
    };
    notices::post(app, notice);
    Ok(())
}

fn reminders(
    conn: &Connection,
    app: &AppHandle,
    streaks: &mut HashMap<i64, Streak>,
    front: Option<i64>,
    now: i64,
    elapsed: i64,
) -> rusqlite::Result<()> {
    let rules: Vec<db::Rule> = db::rules(conn)?
        .into_iter()
        .filter(|rule| rule.mode == blocking::REMIND && rule.enabled && rule.snooze_until <= now)
        .collect();
    streaks.retain(|id, _| rules.iter().any(|rule| rule.id == *id));
    if rules.is_empty() {
        return Ok(());
    }
    let apps = db::apps(conn)?;
    let today_bit = 1 << Local::now().weekday().num_days_from_monday();
    let front_app = front.and_then(|id| apps.get(&id));
    for rule in &rules {
        let every = rule.quota_min * 60;
        let streak = streaks.entry(rule.id).or_insert(Streak {
            secs: 0,
            last_seen: now,
            next: every,
        });
        let Some(target) = apps.get(&rule.app_id) else { continue };
        let on_target = match front_app {
            Some(current) if target.kind == db::APP && current.kind == db::APP => {
                identity::same_app(&target.path, &current.path)
            }
            _ => front == Some(rule.app_id),
        };
        if !on_target {
            if now - streak.last_seen > AWAY_RESETS_SECS {
                *streak = Streak { secs: 0, last_seen: now, next: every };
            }
            continue;
        }
        streak.secs += elapsed;
        streak.last_seen = now;
        if rule.days & today_bit == 0 || streak.secs < streak.next {
            continue;
        }
        if let Ok(mut later) = app.state::<CoachState>().remind_later.lock() {
            if later.get(&rule.id).is_some_and(|until| *until > now) {
                continue; // "Dans 10 min" was pressed
            }
            later.remove(&rule.id);
        }
        while streak.next <= streak.secs {
            streak.next += every;
        }
        let image = db::app_icon(conn, rule.app_id).ok().flatten().map(|png| stats::data_url(&png));
        notices::post(
            app,
            Notice::new(
                format!("remind:{}", rule.id),
                "coffee",
                format!("{} {} {}", duration(streak.secs / 60), tr("sur", "on"), target.name),
                tr(
                    "Ça fait un moment. Une petite pause pour tes yeux ?",
                    "It's been a while. A short break for your eyes?",
                ),
            )
            .image(image)
            .action("dismiss", "OK")
            .action(format!("later:{}", rule.id), tr("Dans 10 min", "In 10 min")),
        );
    }
    Ok(())
}

fn weekly_summary(conn: &Connection, app: &AppHandle) -> rusqlite::Result<()> {
    let now = Local::now();
    let today = now.date_naive();
    let monday = today - Days::new(u64::from(today.weekday().num_days_from_monday()));
    // From Sunday 19:00 the current week is ready; before, the previous one is.
    let (week, weeks_ago) = if today.weekday() == Weekday::Sun && now.hour() >= 19 {
        (monday, 0)
    } else {
        (monday - Days::new(7), 1)
    };
    let key = week.format("%Y-%m-%d").to_string();
    if db::setting(conn, WEEK_NOTIFIED)?.as_deref() == Some(key.as_str()) {
        return Ok(());
    }
    let summary = stats::week_summary(conn, weeks_ago)?;
    db::set_setting(conn, WEEK_NOTIFIED, &key)?;
    // Nothing recorded (first days of use): nothing to tell.
    if summary.total_minutes < 60.0 {
        return Ok(());
    }
    let average = duration(summary.average_minutes.round() as i64);
    let mut body = if english() { format!("{average} a day on average") } else { format!("{average} par jour en moyenne") };
    if summary.previous_minutes >= 60.0 {
        let change = (summary.total_minutes - summary.previous_minutes) / summary.previous_minutes * 100.0;
        let versus = if english() {
            format!(", {change:+.0}% compared with the week before")
        } else {
            format!(", {change:+.0} % par rapport à la semaine d'avant")
        };
        body.push_str(&versus.replace('-', "−"));
    }
    body.push('.');
    notices::post(
        app,
        Notice::new("week", "chart", tr("Ton bilan de la semaine est prêt", "Your weekly summary is ready"), body)
            .action(format!("summary:{weeks_ago}"), tr("Voir le bilan", "See the summary"))
            .action("dismiss", tr("Plus tard", "Later"))
            .timeout(30),
    );
    Ok(())
}

/// A button of a card was pressed. Errors are sentences for the user.
pub fn handle_action(app: &AppHandle, conn: &Connection, action: &str) -> Result<(), String> {
    let (verb, arg) = action.split_once(':').unwrap_or((action, ""));
    let id: i64 = arg.parse().unwrap_or(0);
    let now = tracker::unix_now();
    match verb {
        "dismiss" => {}
        "open" => crate::show_main_window(app),
        "summary" => {
            crate::show_main_window(app);
            let _ = app.emit("open-summary", id.max(0));
        }
        "task-done" => {
            tasks::set_done(conn, id, true, now).map_err(|e| e.to_string())?;
            let _ = app.emit("tasks-changed", ());
            notices::post(
                app,
                Notice::new(
                    "focus",
                    "check",
                    tr("Tâche validée", "Task done"),
                    if english() {
                        format!("A {BREAK_MIN}-minute break before what's next?")
                    } else {
                        format!("Une pause de {BREAK_MIN} min avant la suite ?")
                    },
                )
                .action(format!("break:{id}"), format!("{} {BREAK_MIN} min", tr("Pause", "Break")))
                .action("dismiss", tr("Non merci", "No thanks"))
                    .sound("check"),
            );
        }
        "break" => start_break(conn, id, now).map_err(|e| e.to_string())?,
        "update" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = crate::updates::install(&app).await {
                    log::warn!("update install: {error}");
                }
            });
        }
        "focus" => {
            start_focus(conn, FOCUS_TASK_MIN, (id > 0).then_some(id), now).map_err(|e| e.to_string())?;
        }
        "later" => {
            if let Ok(mut map) = app.state::<CoachState>().remind_later.lock() {
                map.insert(id, now + REMIND_LATER_SECS);
            }
        }
        _ => return Err("Action inconnue".into()),
    }
    let _ = app.emit("focus-changed", ());
    Ok(())
}

/// Starts a Focus session (on a task or not); returns its end.
pub fn start_focus(conn: &Connection, minutes: i64, task: Option<i64>, now: i64) -> rusqlite::Result<i64> {
    let until = now + minutes.clamp(1, blocking::MAX_FOCUS_MIN) * 60;
    db::start_focus_session(conn, now, until, task)?;
    db::set_focus_until(conn, until)?;
    db::set_int_setting(conn, blocking::BREAK_KEY, 0)?;
    Ok(until)
}

/// Stops the Focus session early: no "terminée" card.
pub fn stop_focus(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    let until = db::focus_until(conn)?;
    db::set_int_setting(conn, FOCUS_ANNOUNCED, until)?;
    db::end_focus_session(conn, now)?;
    db::set_focus_until(conn, 0)?;
    db::set_int_setting(conn, blocking::BREAK_KEY, 0)
}

fn start_break(conn: &Connection, task: i64, now: i64) -> rusqlite::Result<()> {
    db::set_int_setting(conn, BREAK_TASK, task)?;
    db::set_int_setting(conn, blocking::BREAK_KEY, now + BREAK_MIN * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_sessions_are_logged_and_stopped_early() {
        let conn = db::open_in_memory().unwrap();
        let task = tasks::add(&conn, "Monter la vidéo", 0).unwrap().id;
        let until = start_focus(&conn, 25, Some(task), 1_000).unwrap();
        assert_eq!(until, 1_000 + 25 * 60);
        assert_eq!(db::focus_task(&conn, 1_100).unwrap(), Some(task));
        stop_focus(&conn, 1_600).unwrap();
        assert_eq!(db::focus_until(&conn).unwrap(), 0);
        assert_eq!(db::focus_task(&conn, 1_700).unwrap(), None);
        assert_eq!(db::focus_between(&conn, 0, 10_000).unwrap(), (1, 600));
        // A new session closes one left open.
        start_focus(&conn, 25, None, 2_000).unwrap();
        start_focus(&conn, 25, None, 2_300).unwrap();
        assert_eq!(db::focus_between(&conn, 0, 2_301).unwrap(), (3, 600 + 300 + 1));
    }
}
