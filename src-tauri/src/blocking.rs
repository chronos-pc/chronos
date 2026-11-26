//! Which apps and websites are paused right now, and why.
//!
//! A rule pauses one app or website:
//! - "always": all the time;
//! - "schedule": between two times on the chosen days (a window may span midnight);
//! - "quota": once the time spent today reaches the allowed minutes, on the chosen days;
//! - "remind": never pauses; the coach suggests a break every N minutes in a row on it.
//!
//! The Focus mode pauses the target of every rule, enabled or not, until it ends.
//! Blocking stays easy to lift ("facile"): "Débloquer 5 min" snoozes one rule, even
//! during Focus, and any rule can be switched off.

use crate::installed::InstalledApp;
use crate::i18n::{clock, duration, tr};
use crate::{categories, db, identity, stats};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, TimeZone, Timelike};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const ALWAYS: &str = "always";
pub const SCHEDULE: &str = "schedule";
pub const QUOTA: &str = "quota";
pub const REMIND: &str = "remind";
/// A pause reminder comes every 5 minutes to 4 hours of use in a row.
pub const REMIND_RANGE: std::ops::RangeInclusive<i64> = 5..=240;
const MINUTES_PER_DAY: i64 = 24 * 60;
/// How long "Débloquer" lifts a block, at most.
pub const MAX_SNOOZE_MIN: i64 = 60;
/// Setting: end of the break after a Focus session on a task (unix seconds).
pub const BREAK_KEY: &str = "break_until";
/// How long a Focus session can last, at most (8 h).
pub const MAX_FOCUS_MIN: i64 = 8 * 60;

/// A rule in force right now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pause {
    pub rule_id: i64,
    pub app_id: i64,
    /// Shown to the user, e.g. "En pause jusqu'à 18 h".
    pub reason: String,
    /// When the pause ends (unix seconds), if it does.
    pub until: Option<i64>,
}

/// What the rules need to know about the present moment.
pub struct Now {
    pub time: DateTime<Local>,
    /// End of the Focus session (unix seconds, 0: none).
    pub focus_until: i64,
    /// Seconds spent today on each app or website.
    pub used_today: HashMap<i64, i64>,
}

/// The pause a rule imposes right now: its reason and end, or `None`.
pub fn evaluate(rule: &db::Rule, now: &Now) -> Option<(String, Option<i64>)> {
    let ts = now.time.timestamp();
    if rule.snooze_until > ts {
        return None;
    }
    if now.focus_until > ts {
        return Some((
            format!("{} {}", tr("Mode Focus jusqu'à", "Focus mode until"), clock(now.focus_until)),
            Some(now.focus_until),
        ));
    }
    if !rule.enabled {
        return None;
    }
    let today = now.time.date_naive();
    match rule.mode.as_str() {
        ALWAYS => Some((tr("En pause toute la journée", "Paused all day").to_string(), None)),
        SCHEDULE => {
            let minute = i64::from(now.time.hour() * 60 + now.time.minute());
            let (start, end) = (rule.start_min, rule.end_min);
            let until = if start < end {
                (on_day(rule.days, today) && start <= minute && minute < end)
                    .then(|| local_ts(today, end))
            } else if start > end {
                // Spans midnight: the evening part counts for today, the morning part for yesterday.
                if minute >= start && on_day(rule.days, today) {
                    Some(local_ts(today + Days::new(1), end))
                } else if minute < end && on_day(rule.days, today - Days::new(1)) {
                    Some(local_ts(today, end))
                } else {
                    None
                }
            } else {
                // Same start and end: the whole day.
                on_day(rule.days, today).then(|| local_ts(today + Days::new(1), 0))
            };
            until.map(|until| (format!("{} {}", tr("En pause jusqu'à", "Paused until"), clock(until)), Some(until)))
        }
        QUOTA => {
            let used = now.used_today.get(&rule.app_id).copied().unwrap_or(0);
            (on_day(rule.days, today) && used >= rule.quota_min * 60).then(|| {
                (
                    if crate::i18n::english() {
                        format!("Daily limit of {} reached", duration(rule.quota_min))
                    } else {
                        format!("Quota de {} atteint pour aujourd'hui", duration(rule.quota_min))
                    },
                    Some(local_ts(today + Days::new(1), 0)),
                )
            })
        }
        _ => None,
    }
}

/// Every pause in force right now.
pub fn current_pauses(conn: &Connection, time: DateTime<Local>) -> rusqlite::Result<Vec<Pause>> {
    let rules = db::rules(conn)?;
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let now = Now {
        time,
        focus_until: db::focus_until(conn)?,
        used_today: used_by_targets(conn, &rules, time)?,
    };
    Ok(rules
        .iter()
        .filter_map(|rule| {
            evaluate(rule, &now).map(|(reason, until)| Pause {
                rule_id: rule.id,
                app_id: rule.app_id,
                reason,
                until,
            })
        })
        .collect())
}

/// Seconds spent today on each rule's target. For a program, its launcher and helpers
/// count too (see `identity::same_app`): a quota on "Blender" includes blender.exe.
fn used_by_targets(
    conn: &Connection,
    rules: &[db::Rule],
    time: DateTime<Local>,
) -> rusqlite::Result<HashMap<i64, i64>> {
    let used = used_today(conn, time)?;
    let apps = db::apps(conn)?;
    Ok(rules
        .iter()
        .map(|rule| {
            let secs = match apps.get(&rule.app_id) {
                Some(target) if target.kind == db::APP => used
                    .iter()
                    .filter(|(id, _)| {
                        apps.get(id).is_some_and(|app| {
                            app.kind == db::APP && identity::same_app(&target.path, &app.path)
                        })
                    })
                    .map(|(_, secs)| *secs)
                    .sum(),
                _ => used.get(&rule.app_id).copied().unwrap_or(0),
            };
            (rule.app_id, secs)
        })
        .collect())
}

/// Seconds spent today on each app or website.
pub fn used_today(conn: &Connection, time: DateTime<Local>) -> rusqlite::Result<HashMap<i64, i64>> {
    let start = local_ts(time.date_naive(), 0);
    let now = time.timestamp();
    let mut used: HashMap<i64, i64> = HashMap::new();
    for session in db::sessions_between(conn, start, now)? {
        *used.entry(session.app_id).or_default() +=
            (session.end.min(now) - session.start.max(start)).max(0);
    }
    Ok(used)
}

/// This app's program, under its current and its first name (Temps d'écran).
pub const OWN_PROGRAMS: [&str; 2] = ["chronos.exe", "temps-ecran.exe"];

/// Windows' own programs (and this app) cannot be blocked: closing them would break the PC.
pub fn is_protected(app: &db::App) -> bool {
    app.kind == db::APP
        && (app.path.starts_with("c:\\windows\\")
            || app.path == "protected"
            || OWN_PROGRAMS.iter().any(|exe| app.path.ends_with(&format!("\\{exe}"))))
}

/// A rule as the interface shows it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleView {
    pub id: i64,
    pub app_id: i64,
    pub name: String,
    /// "app" or "site"
    pub kind: String,
    pub category: String,
    pub icon: Option<String>,
    pub mode: String,
    pub start_min: i64,
    pub end_min: i64,
    pub days: i64,
    pub quota_min: i64,
    pub enabled: bool,
    pub used_minutes: f64,
    /// Paused right now.
    pub active: bool,
    pub reason: Option<String>,
    pub until: Option<i64>,
    /// Lifted by the user until then (unix seconds).
    pub snoozed_until: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub rules: Vec<RuleView>,
    /// End of the Focus session, if one is running.
    pub focus_until: Option<i64>,
    /// The task worked on during this Focus session.
    pub focus_task: Option<FocusTask>,
    /// End of the break that follows a Focus session on a task.
    pub break_until: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct FocusTask {
    pub id: i64,
    pub title: String,
}

pub fn overview(conn: &Connection) -> rusqlite::Result<Overview> {
    let time = Local::now();
    let ts = time.timestamp();
    let focus_until = db::focus_until(conn)?;
    let rules = db::rules(conn)?;
    let now = Now {
        time,
        focus_until,
        used_today: used_by_targets(conn, &rules, time)?,
    };
    let apps = db::apps(conn)?;
    let rules = rules
        .into_iter()
        .filter_map(|rule| {
            let app = apps.get(&rule.app_id)?;
            let pause = evaluate(&rule, &now);
            Some(RuleView {
                id: rule.id,
                app_id: rule.app_id,
                name: app.name.clone(),
                kind: app.kind.clone(),
                category: app.category.clone(),
                icon: db::app_icon(conn, rule.app_id)
                    .ok()
                    .flatten()
                    .map(|png| stats::data_url(&png)),
                used_minutes: now.used_today.get(&rule.app_id).copied().unwrap_or(0) as f64 / 60.0,
                active: pause.is_some(),
                until: pause.as_ref().and_then(|(_, until)| *until),
                reason: pause.map(|(reason, _)| reason),
                snoozed_until: (rule.snooze_until > ts).then_some(rule.snooze_until),
                mode: rule.mode,
                start_min: rule.start_min,
                end_min: rule.end_min,
                days: rule.days,
                quota_min: rule.quota_min,
                enabled: rule.enabled,
            })
        })
        .collect();
    let focus_task = match db::focus_task(conn, ts)? {
        Some(id) if focus_until > ts => conn
            .query_row("SELECT title FROM tasks WHERE id = ?1", [id], |row| row.get(0))
            .optional()?
            .map(|title| FocusTask { id, title }),
        _ => None,
    };
    let break_until = db::int_setting(conn, BREAK_KEY)?;
    Ok(Overview {
        rules,
        focus_until: (focus_until > ts).then_some(focus_until),
        focus_task,
        break_until: (break_until > ts && focus_until <= ts).then_some(break_until),
    })
}

/// Something the user can block, in the "Ajouter" sheet.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// An app or website already seen…
    pub id: Option<i64>,
    /// …or a program installed but never opened (its stable identity).
    pub key: Option<String>,
    pub name: String,
    pub kind: String,
    pub category: String,
    pub icon: Option<String>,
    /// Time spent over the last 30 days.
    pub minutes: f64,
    pub has_rule: bool,
}

/// Apps and websites seen so far, then the other programs installed on the PC. Most used
/// first; Windows' own programs are left out.
pub fn candidates(conn: &Connection, installed: &[InstalledApp]) -> rusqlite::Result<Vec<Candidate>> {
    let now = Local::now().timestamp();
    let since = now - 30 * 24 * 3600;
    let mut used: HashMap<i64, i64> = HashMap::new();
    for session in db::sessions_between(conn, since, now)? {
        *used.entry(session.app_id).or_default() +=
            (session.end.min(now) - session.start.max(since)).max(0);
    }
    let ruled: HashSet<i64> = db::rules(conn)?.iter().map(|rule| rule.app_id).collect();
    let installed_by_key: HashMap<&str, &InstalledApp> =
        installed.iter().map(|app| (app.key.as_str(), app)).collect();
    let known = db::apps(conn)?;
    // Programs already seen: an installed program that is the same app (the same
    // program, or its launcher next to it) is already offered.
    let seen_programs: Vec<String> = known
        .values()
        .filter(|app| app.kind == db::APP)
        .map(|app| app.path.clone())
        .collect();

    let mut list: Vec<Candidate> = known
        .into_iter()
        .filter(|(_, app)| !is_protected(app))
        .map(|(id, app)| {
            // Programs seen without an icon (Store apps…) borrow the Start menu's.
            let icon = db::app_icon(conn, id)
                .ok()
                .flatten()
                .or_else(|| installed_by_key.get(app.path.as_str()).and_then(|i| i.icon.clone()))
                .map(|png| stats::data_url(&png));
            Candidate {
                id: Some(id),
                key: None,
                icon,
                minutes: used.get(&id).copied().unwrap_or(0) as f64 / 60.0,
                has_rule: ruled.contains(&id),
                name: app.name,
                kind: app.kind,
                category: app.category,
            }
        })
        .collect();
    list.extend(
        installed
            .iter()
            .filter(|app| !seen_programs.iter().any(|seen| identity::same_app(seen, &app.key)))
            .map(|app| Candidate {
                id: None,
                key: Some(app.key.clone()),
                name: app.name.clone(),
                kind: db::APP.to_string(),
                category: categories::default_category(exe_name(&app.path)).to_string(),
                icon: app.icon.as_deref().map(stats::data_url),
                minutes: 0.0,
                has_rule: false,
            }),
    );
    list.sort_by(|a, b| {
        b.minutes
            .total_cmp(&a.minutes)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(list)
}

/// What the "Ajouter" / "Modifier" sheet sends.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInput {
    /// An app or website already seen…
    pub app_id: Option<i64>,
    /// …or a program installed but never opened…
    pub app_key: Option<String>,
    /// …or a website typed by the user.
    pub domain: Option<String>,
    pub mode: String,
    #[serde(default)]
    pub start_min: i64,
    #[serde(default)]
    pub end_min: i64,
    pub days: i64,
    #[serde(default)]
    pub quota_min: i64,
}

/// Checks and stores a rule. Errors are sentences for the user.
pub fn save(conn: &Connection, input: RuleInput, installed: &[InstalledApp]) -> Result<i64, String> {
    if ![ALWAYS, SCHEDULE, QUOTA, REMIND].contains(&input.mode.as_str()) {
        return Err("Mode de blocage inconnu".into());
    }
    if !(1..=127).contains(&input.days) {
        return Err("Choisis au moins un jour".into());
    }
    let in_day = 0..MINUTES_PER_DAY;
    if input.mode == SCHEDULE && !(in_day.contains(&input.start_min) && in_day.contains(&input.end_min)) {
        return Err("Horaires invalides".into());
    }
    if input.mode == QUOTA && !(1..=MINUTES_PER_DAY).contains(&input.quota_min) {
        return Err("Choisis un quota entre 1 minute et 24 heures".into());
    }
    if input.mode == REMIND && !REMIND_RANGE.contains(&input.quota_min) {
        return Err("Choisis un rappel entre 5 minutes et 4 heures".into());
    }
    let app_id = if let Some(domain) = input.domain.as_deref() {
        let domain = categories::clean_domain(domain)
            .ok_or_else(|| "Ce n'est pas une adresse de site valide (exemple : instagram.com)".to_string())?;
        db::ensure_site(conn, &domain, categories::site_category(&domain)).map_err(|e| e.to_string())?
    } else if let Some(id) = input.app_id {
        let apps = db::apps(conn).map_err(|e| e.to_string())?;
        let app = apps.get(&id).ok_or("Élément introuvable")?;
        if is_protected(app) {
            return Err("Les programmes de Windows ne peuvent pas être bloqués".into());
        }
        id
    } else if let Some(key) = input.app_key.as_deref() {
        // A program never opened: register it now, from the Start menu's information.
        match db::find_app(conn, key).map_err(|e| e.to_string())? {
            Some((id, _)) => id,
            None => {
                let program = installed
                    .iter()
                    .find(|app| app.key == key)
                    .ok_or("Ce logiciel n'est plus installé")?;
                let exe = exe_name(&program.path).to_string();
                let new = db::NewApp {
                    path: program.key.clone(),
                    kind: db::APP,
                    category: categories::default_category(&exe),
                    exe,
                    name: program.name.clone(),
                    icon: program.icon.clone(),
                };
                if is_protected(&db::App {
                    path: new.path.clone(),
                    name: String::new(),
                    kind: db::APP.into(),
                    category: String::new(),
                }) {
                    return Err("Les programmes de Windows ne peuvent pas être bloqués".into());
                }
                db::insert_app(conn, &new).map_err(|e| e.to_string())?
            }
        }
    } else {
        return Err("Choisis un site ou un logiciel".into());
    };
    let rule = db::Rule {
        id: 0,
        app_id,
        mode: input.mode,
        start_min: input.start_min,
        end_min: input.end_min,
        days: input.days,
        quota_min: input.quota_min,
        enabled: true,
        snooze_until: 0,
    };
    db::save_rule(conn, &rule).map_err(|e| e.to_string())
}

/// "c:\…\discord\*\discord.exe" → "discord.exe"
fn exe_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn on_day(days: i64, date: NaiveDate) -> bool {
    days & (1 << date.weekday().num_days_from_monday()) != 0
}

/// Unix time of a minute of the day, in local time (the next valid time if a DST jump skips it).
fn local_ts(date: NaiveDate, minute_of_day: i64) -> i64 {
    let date = date + Days::new((minute_of_day / MINUTES_PER_DAY) as u64);
    let minute = minute_of_day % MINUTES_PER_DAY;
    let naive = date
        .and_hms_opt((minute / 60) as u32, (minute % 60) as u32, 0)
        .expect("minute within the day");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&(naive + chrono::TimeDelta::hours(1))).earliest())
        .map(|time| time.timestamp())
        .unwrap_or_else(|| naive.and_utc().timestamp())
}

/// 1764079200 → "18 h", or "18 h 30".

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-25 is a Wednesday.
    fn at(hour: u32, minute: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 11, 25, hour, minute, 0).single().unwrap()
    }

    fn now_at(hour: u32, minute: u32) -> Now {
        Now { time: at(hour, minute), focus_until: 0, used_today: HashMap::new() }
    }

    fn rule(mode: &str) -> db::Rule {
        db::Rule {
            id: 1,
            app_id: 7,
            mode: mode.into(),
            start_min: 9 * 60,
            end_min: 18 * 60,
            days: 127,
            quota_min: 30,
            enabled: true,
            snooze_until: 0,
        }
    }

    const WEDNESDAY: i64 = 4;
    const TUESDAY: i64 = 2;

    #[test]
    fn always_pauses_until_switched_off() {
        assert!(evaluate(&rule(ALWAYS), &now_at(3, 0)).is_some());
        let mut off = rule(ALWAYS);
        off.enabled = false;
        assert!(evaluate(&off, &now_at(3, 0)).is_none());
    }

    #[test]
    fn schedules_follow_hours_and_days() {
        let r = rule(SCHEDULE);
        assert!(evaluate(&r, &now_at(8, 59)).is_none());
        let (reason, until) = evaluate(&r, &now_at(9, 0)).unwrap();
        assert_eq!(reason, "En pause jusqu'à 18 h");
        assert_eq!(until, Some(at(18, 0).timestamp()));
        assert!(evaluate(&r, &now_at(18, 0)).is_none());
        let mut weekend = rule(SCHEDULE);
        weekend.days = 32 | 64; // Saturday and Sunday
        assert!(evaluate(&weekend, &now_at(10, 0)).is_none());
    }

    #[test]
    fn overnight_schedules_belong_to_the_evening_they_start() {
        let mut night = rule(SCHEDULE);
        night.start_min = 22 * 60;
        night.end_min = 7 * 60 + 30;
        night.days = WEDNESDAY;
        // Wednesday 23:00: in the window that started tonight, until Thursday 7:30.
        let (_, until) = evaluate(&night, &now_at(23, 0)).unwrap();
        assert_eq!(until, Some(at(7, 30).timestamp() + 24 * 3600));
        // Wednesday 6:00 belongs to Tuesday night, which is not chosen.
        assert!(evaluate(&night, &now_at(6, 0)).is_none());
        night.days = TUESDAY;
        assert_eq!(evaluate(&night, &now_at(6, 0)).unwrap().0, "En pause jusqu'à 7 h 30");
    }

    #[test]
    fn quotas_start_once_today_s_time_is_used() {
        let r = rule(QUOTA);
        let mut now = now_at(15, 0);
        now.used_today.insert(7, 29 * 60);
        assert!(evaluate(&r, &now).is_none());
        now.used_today.insert(7, 30 * 60);
        let (reason, until) = evaluate(&r, &now).unwrap();
        assert_eq!(reason, "Quota de 30 min atteint pour aujourd'hui");
        assert_eq!(until, Some(at(0, 0).timestamp() + 24 * 3600));
    }

    #[test]
    fn focus_pauses_everything_but_snoozes_still_win() {
        let mut off = rule(QUOTA);
        off.enabled = false;
        let mut now = now_at(15, 0);
        now.focus_until = at(16, 30).timestamp();
        assert_eq!(evaluate(&off, &now).unwrap().0, "Mode Focus jusqu'à 16 h 30");
        off.snooze_until = at(15, 5).timestamp();
        assert!(evaluate(&off, &now).is_none());
    }

    #[test]
    fn windows_programs_are_protected() {
        let app = |path: &str| db::App {
            path: path.into(),
            name: String::new(),
            kind: db::APP.into(),
            category: "other".into(),
        };
        assert!(is_protected(&app("c:\\windows\\explorer.exe")));
        assert!(is_protected(&app("c:\\users\\me\\appdata\\local\\temps ecran\\temps-ecran.exe")));
        assert!(is_protected(&app("c:\\users\\me\\appdata\\local\\chronos\\chronos.exe")));
        assert!(!is_protected(&app("c:\\users\\me\\appdata\\local\\discord\\app-1\\discord.exe")));
    }

    #[test]
    fn installed_programs_are_offered_once_then_saved_by_identity() {
        let conn = db::open(std::path::Path::new(":memory:")).unwrap();
        let folder = "c:\\program files\\blender foundation\\blender 5.3";
        db::insert_app(
            &conn,
            &db::NewApp {
                path: format!("{folder}\\blender.exe"),
                kind: db::APP,
                exe: "blender.exe".into(),
                name: "Blender".into(),
                category: categories::default_category("blender.exe"),
                icon: None,
            },
        )
        .unwrap();
        let program = |key: &str, name: &str| InstalledApp {
            key: key.into(),
            path: key.into(),
            name: name.into(),
            icon: None,
        };
        let installed = [
            // The Start menu opens Blender through its launcher: already offered as "Blender".
            program(&format!("{folder}\\blender-launcher.exe"), "Blender 5.3"),
            program("c:\\program files\\windowsapps\\spotifyab.spotifymusic_*", "Spotify"),
        ];
        let list = candidates(&conn, &installed).unwrap();
        let names: Vec<&str> = list.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Blender", "Spotify"]);
        let spotify = &list[1];
        assert_eq!((spotify.id, spotify.has_rule), (None, false));

        let input = RuleInput {
            app_id: None,
            app_key: spotify.key.clone(),
            domain: None,
            mode: ALWAYS.into(),
            start_min: 0,
            end_min: 0,
            days: 127,
            quota_min: 0,
        };
        save(&conn, input, &installed).unwrap();
        let list = candidates(&conn, &installed).unwrap();
        let spotify = list.iter().find(|c| c.name == "Spotify").unwrap();
        assert!(spotify.id.is_some() && spotify.key.is_none() && spotify.has_rule);
        assert_eq!(list.len(), 2);
    }
}
