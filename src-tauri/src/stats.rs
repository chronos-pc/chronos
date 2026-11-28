//! Turns sessions into what the dashboard shows, for today, this week or this month.
//! Periods follow local time: days start at midnight, weeks on Monday.

use crate::{activities, categories, db};
use chrono::{Datelike, Days, Local, Months, NaiveDate, TimeDelta, TimeZone};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Day,
    Week,
    Month,
}

/// Minutes per activity (its id → minutes), every activity listed.
pub type CategoryMinutes = HashMap<String, f64>;

/// The activities in display order, to sum time per activity and toward the goal.
struct Activities {
    ids: Vec<String>,
    in_goal: Vec<bool>,
    other: usize,
}

impl Activities {
    fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let list = activities::list(conn)?;
        let ids: Vec<String> = list.iter().map(|a| a.id.clone()).collect();
        let other = ids.iter().position(|id| id == categories::OTHER).unwrap_or(0);
        Ok(Self { in_goal: list.iter().map(|a| a.in_goal).collect(), ids, other })
    }

    /// Position of an activity; an unknown one counts as "other".
    fn index(&self, id: &str) -> usize {
        self.ids.iter().position(|known| known == id).unwrap_or(self.other)
    }

    fn of_app(&self, apps: &HashMap<i64, db::App>, id: i64) -> usize {
        apps.get(&id).map_or(self.other, |app| self.index(&app.category))
    }

    fn minutes(&self, secs: &[i64]) -> CategoryMinutes {
        self.ids.iter().cloned().zip(secs.iter().map(|s| minutes(*s))).collect()
    }

    /// Seconds that count toward the daily goal.
    fn goal_secs(&self, secs: &[i64]) -> i64 {
        secs.iter().zip(&self.in_goal).filter(|(_, counted)| **counted).map(|(s, _)| s).sum()
    }
}

/// One bar of the rhythm chart (an hour of today, or a day of the week or month).
#[derive(Debug, Serialize)]
pub struct Bucket {
    pub minutes: f64,
    /// Category with the most time in this bar.
    pub category: Option<String>,
    /// Still to come.
    pub future: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopApp {
    pub id: i64,
    pub name: String,
    /// "app" or "site"
    pub kind: String,
    pub category: String,
    pub minutes: f64,
    /// PNG icon as a data URL.
    pub icon: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub total_minutes: f64,
    /// Same stretch of the previous period (yesterday up to the same hour…).
    pub previous_minutes: f64,
    pub by_category: CategoryMinutes,
    pub rhythm_label: String,
    pub axis: Vec<String>,
    pub rhythm: Vec<Bucket>,
    pub top: Vec<TopApp>,
    pub longest_minutes: f64,
    pub switches: u32,
    pub apps_used: u32,
    /// This week: 7 days × 24 hours, levels 0 (nothing) to 4 (busy hour).
    pub heatmap: Vec<Vec<u8>>,
    /// Daily goal set in Réglages (minutes of screen time a day), if any.
    pub goal_minutes: Option<i64>,
    /// Today's time that counts toward the goal (the activities chosen for it).
    pub goal_counted_minutes: f64,
}

/// Every app and website used in a period, for the history page.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub total_minutes: f64,
    pub items: Vec<TopApp>,
}

const TOP_APPS: usize = 5;
const WEEKDAYS: [&str; 7] = ["Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim"];

pub fn dashboard(conn: &Connection, period: Period) -> rusqlite::Result<Dashboard> {
    let now = Local::now();
    let now_ts = now.timestamp();
    let today = now.date_naive();
    let (edges, previous_start) = period_edges(period, today);
    let start = edges[0];

    let apps = db::apps(conn)?;
    let activities = Activities::load(conn)?;
    let sessions = db::sessions_between(conn, start, now_ts)?;
    let summary = summarize(&sessions, &edges, now_ts, activities.ids.len(), |id| activities.of_app(&apps, id));

    let previous_end = previous_start + (now_ts - start);
    let previous_secs: i64 = db::sessions_between(conn, previous_start, previous_end)?
        .iter()
        .map(|s| overlap(s.start, s.end, previous_start, previous_end))
        .sum();

    let rhythm = summary
        .buckets
        .iter()
        .enumerate()
        .map(|(i, secs)| {
            let total: i64 = secs.iter().sum();
            Bucket {
                minutes: minutes(total),
                category: (total > 0).then(|| activities.ids[dominant(secs)].clone()),
                future: edges[i] > now_ts,
            }
        })
        .collect();

    let top = ranked(conn, &apps, &summary.per_app, TOP_APPS);
    let (rhythm_label, axis) = labels(period, edges.len() - 1);

    Ok(Dashboard {
        total_minutes: minutes(summary.by_category.iter().sum()),
        previous_minutes: minutes(previous_secs),
        by_category: activities.minutes(&summary.by_category),
        rhythm_label,
        axis,
        rhythm,
        top,
        longest_minutes: minutes(summary.longest),
        switches: summary.switches,
        apps_used: summary.per_app.len() as u32,
        heatmap: heatmap(conn, monday(today), now_ts)?,
        goal_minutes: daily_goal(conn)?,
        goal_counted_minutes: minutes(today_goal_seconds(conn)?),
    })
}

pub fn usage(conn: &Connection, period: Period) -> rusqlite::Result<Usage> {
    let now = Local::now();
    let now_ts = now.timestamp();
    let (edges, _) = period_edges(period, now.date_naive());
    let apps = db::apps(conn)?;
    let activities = Activities::load(conn)?;
    let sessions = db::sessions_between(conn, edges[0], now_ts)?;
    let summary = summarize(&sessions, &edges, now_ts, activities.ids.len(), |id| activities.of_app(&apps, id));
    Ok(Usage {
        total_minutes: minutes(summary.by_category.iter().sum()),
        items: ranked(conn, &apps, &summary.per_app, usize::MAX),
    })
}

/// Setting: daily goal in minutes of screen time (0 or missing: none).
pub const GOAL_KEY: &str = "daily_goal_min";

pub fn daily_goal(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    Ok(Some(db::int_setting(conn, GOAL_KEY)?).filter(|goal| *goal > 0))
}

/// Seconds of screen time on a day (up to now for today).
pub fn day_seconds(conn: &Connection, day: NaiveDate) -> rusqlite::Result<i64> {
    let start = local_ts(day, 0);
    let end = day_end(day).min(Local::now().timestamp());
    if end <= start {
        return Ok(0);
    }
    Ok(db::sessions_between(conn, start, end)?
        .iter()
        .map(|s| overlap(s.start, s.end, start, end))
        .sum())
}

/// Midnight at the end of a day (unix seconds).
pub fn day_end(day: NaiveDate) -> i64 {
    local_ts(day + Days::new(1), 0)
}

/// Seconds of screen time today that count toward the goal (up to now).
pub fn today_goal_seconds(conn: &Connection) -> rusqlite::Result<i64> {
    let now = Local::now();
    let edges = [local_ts(now.date_naive(), 0), now.timestamp()];
    let apps = db::apps(conn)?;
    let activities = Activities::load(conn)?;
    let sessions = db::sessions_between(conn, edges[0], edges[1])?;
    let summary = summarize(&sessions, &edges, edges[1], activities.ids.len(), |id| activities.of_app(&apps, id));
    Ok(activities.goal_secs(&summary.by_category))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub minutes: f64,
    /// Still to come.
    pub future: bool,
    /// Under the daily goal (`None`: no goal, or the day is not over).
    pub goal_met: Option<bool>,
    /// Minutes per activity, for the bar split by color.
    pub by_category: CategoryMinutes,
}

/// "Bilan de la semaine".
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekSummary {
    /// Monday 00:00 of the week (unix seconds).
    pub start: i64,
    /// The week is over (otherwise it is the current one).
    pub finished: bool,
    pub total_minutes: f64,
    /// The previous week, over the same stretch when this one is not over.
    pub previous_minutes: f64,
    /// Per day elapsed.
    pub average_minutes: f64,
    pub days: Vec<DayTotal>,
    pub by_category: CategoryMinutes,
    pub top: Vec<TopApp>,
    pub focus_sessions: i64,
    pub focus_minutes: f64,
    pub tasks_done: i64,
    pub goal_minutes: Option<i64>,
    /// Days over that stayed under the goal.
    pub goal_days: i64,
    /// Days over, to compare `goal_days` with.
    pub days_over: i64,
    /// Something was recorded before this week: the summary can go one week back.
    pub has_earlier: bool,
}

/// Size of a step on the "Évolution" chart's time axis.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

/// Most steps sent at once (the interface asks for 1,800 at most).
pub const MAX_STEPS: u32 = 4000;

impl Unit {
    /// Start of the step `k` steps after the one holding `at` (k ≤ 0 goes back).
    fn start(self, at: chrono::DateTime<Local>, k: i64) -> i64 {
        let ts = at.timestamp();
        let today = at.date_naive();
        let shift_months = |first: NaiveDate, months: i64| {
            if months >= 0 {
                first + Months::new(months as u32)
            } else {
                first - Months::new((-months) as u32)
            }
        };
        let shift_days = |day: NaiveDate, days: i64| {
            if days >= 0 {
                day + Days::new(days as u64)
            } else {
                day - Days::new((-days) as u64)
            }
        };
        match self {
            Unit::Second => ts + k,
            Unit::Minute => ts - ts.rem_euclid(60) + k * 60,
            Unit::Hour => local_ts(today, chrono::Timelike::hour(&at)) + k * 3600,
            Unit::Day => local_ts(shift_days(today, k), 0),
            Unit::Week => local_ts(shift_days(monday(today), 7 * k), 0),
            Unit::Month => local_ts(shift_months(today.with_day(1).expect("first day"), k), 0),
            Unit::Year => local_ts(
                shift_months(NaiveDate::from_ymd_opt(today.year(), 1, 1).expect("1 January"), 12 * k),
                0,
            ),
        }
    }
}

/// One activity's seconds on each step of the chart.
#[derive(Debug, Serialize)]
pub struct ActivitySeries {
    pub id: String,
    pub seconds: Vec<i64>,
}

/// The "Évolution" chart: screen time step by step.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    /// Start of each step, then the end of the last one (unix seconds): steps + 1 values.
    pub edges: Vec<i64>,
    pub activities: Vec<ActivitySeries>,
    pub total: Vec<i64>,
    /// Without the activities left out of the daily goal.
    pub counted: Vec<i64>,
    pub now: i64,
    /// Start of the first session ever recorded: how far back the chart can go.
    pub first: Option<i64>,
    /// Something was recorded before the first step: the chart can go further back.
    pub has_earlier: bool,
}

/// `count` steps (at most `MAX_STEPS`) ending with the one holding `end`: the current
/// step when `end` is None or not past yet.
pub fn timeline(conn: &Connection, unit: Unit, end: Option<i64>, count: u32) -> rusqlite::Result<Timeline> {
    let now = Local::now();
    let at = end
        .filter(|ts| *ts < now.timestamp())
        .and_then(|ts| Local.timestamp_opt(ts, 0).earliest())
        .unwrap_or(now);
    timeline_at(conn, unit, at, count, now.timestamp())
}

fn timeline_at(conn: &Connection, unit: Unit, at: chrono::DateTime<Local>, count: u32, now_ts: i64) -> rusqlite::Result<Timeline> {
    let count = i64::from(count.clamp(1, MAX_STEPS));
    let edges: Vec<i64> = (1 - count..=1).map(|k| unit.start(at, k)).collect();
    let steps = edges.len() - 1;

    let apps = db::apps(conn)?;
    let activities = Activities::load(conn)?;
    let mut per_activity = vec![vec![0i64; steps]; activities.ids.len().max(1)];
    let until = edges[steps].min(now_ts);
    if until > edges[0] {
        for session in db::sessions_between(conn, edges[0], until)? {
            let activity = activities.of_app(&apps, session.app_id);
            // First step the session reaches, then onward while they overlap.
            let mut i = edges.partition_point(|edge| *edge <= session.start).saturating_sub(1);
            while i < steps && edges[i] < session.end.min(until) {
                per_activity[activity][i] += overlap(session.start, session.end.min(until), edges[i], edges[i + 1]);
                i += 1;
            }
        }
    }
    let total = (0..steps).map(|i| per_activity.iter().map(|series| series[i]).sum()).collect();
    let counted = (0..steps)
        .map(|i| {
            per_activity
                .iter()
                .zip(&activities.in_goal)
                .filter(|(_, counted)| **counted)
                .map(|(series, _)| series[i])
                .sum()
        })
        .collect();
    let first: Option<i64> = conn.query_row("SELECT MIN(started) FROM sessions", [], |row| row.get(0))?;
    let has_earlier = first.is_some_and(|first| first < edges[0]);
    Ok(Timeline {
        activities: activities
            .ids
            .iter()
            .cloned()
            .zip(per_activity)
            .map(|(id, seconds)| ActivitySeries { id, seconds })
            .collect(),
        edges,
        total,
        counted,
        now: now_ts,
        first,
        has_earlier,
    })
}

/// The week `weeks_ago` weeks before the current one (0: this week).
pub fn week_summary(conn: &Connection, weeks_ago: u64) -> rusqlite::Result<WeekSummary> {
    let now = Local::now();
    let now_ts = now.timestamp();
    let today = now.date_naive();
    let first = monday(today) - Days::new(7 * weeks_ago);
    let edges: Vec<i64> = (0..=7).map(|day| local_ts(first + Days::new(day), 0)).collect();
    let (start, end) = (edges[0], edges[7]);
    let finished = end <= now_ts;
    let until = now_ts.min(end);

    let apps = db::apps(conn)?;
    let activities = Activities::load(conn)?;
    let sessions = db::sessions_between(conn, start, until)?;
    let summary = summarize(&sessions, &edges, now_ts, activities.ids.len(), |id| activities.of_app(&apps, id));
    let total: i64 = summary.by_category.iter().sum();

    let previous_start = local_ts(first - Days::new(7), 0);
    let previous_end = previous_start + (until - start);
    let previous: i64 = db::sessions_between(conn, previous_start, previous_end)?
        .iter()
        .map(|s| overlap(s.start, s.end, previous_start, previous_end))
        .sum();

    let goal = daily_goal(conn)?;
    let mut goal_days = 0;
    let mut days_over = 0;
    let days = (0..7)
        .map(|day| {
            let secs: i64 = summary.buckets[day].iter().sum();
            let over = edges[day + 1] <= now_ts;
            if over {
                days_over += 1;
            }
            // Only the activities chosen for the goal count against it.
            let counted = activities.goal_secs(&summary.buckets[day]);
            let goal_met = goal.filter(|_| over).map(|goal| counted <= goal * 60);
            if goal_met == Some(true) {
                goal_days += 1;
            }
            DayTotal {
                minutes: minutes(secs),
                future: edges[day] > now_ts,
                goal_met,
                by_category: activities.minutes(&summary.buckets[day]),
            }
        })
        .collect::<Vec<_>>();
    let elapsed = days.iter().filter(|day| !day.future).count().max(1);

    let (focus_sessions, focus_secs) = db::focus_between(conn, start, until)?;
    let tasks_done: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE done >= ?1 AND done < ?2",
        [start, end],
        |row| row.get(0),
    )?;
    let has_earlier: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sessions WHERE started < ?1)",
        [start],
        |row| row.get(0),
    )?;
    Ok(WeekSummary {
        start,
        finished,
        total_minutes: minutes(total),
        previous_minutes: minutes(previous),
        average_minutes: minutes(total) / elapsed as f64,
        days,
        by_category: activities.minutes(&summary.by_category),
        top: ranked(conn, &apps, &summary.per_app, 3),
        focus_sessions,
        focus_minutes: minutes(focus_secs),
        tasks_done,
        goal_minutes: goal,
        goal_days,
        days_over,
        has_earlier,
    })
}

/// Apps and websites by time spent, most used first, with their icons.
fn ranked(
    conn: &Connection,
    apps: &HashMap<i64, db::App>,
    per_app: &HashMap<i64, i64>,
    limit: usize,
) -> Vec<TopApp> {
    let mut ranking: Vec<(i64, i64)> = per_app.iter().map(|(id, secs)| (*id, *secs)).collect();
    ranking.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    ranking
        .into_iter()
        .take(limit)
        .map(|(id, secs)| {
            let app = apps.get(&id);
            TopApp {
                id,
                name: app.map_or_else(|| "Application".to_string(), |a| a.name.clone()),
                kind: app.map_or_else(|| db::APP.to_string(), |a| a.kind.clone()),
                category: app.map_or_else(|| categories::OTHER.to_string(), |a| a.category.clone()),
                minutes: minutes(secs),
                icon: db::app_icon(conn, id).ok().flatten().map(|png| data_url(&png)),
            }
        })
        .collect()
}

/// Seconds of use split by category, by bucket and by app.
#[derive(Debug)]
struct Summary {
    by_category: Vec<i64>,
    buckets: Vec<Vec<i64>>,
    per_app: HashMap<i64, i64>,
    longest: i64,
    switches: u32,
}

/// `edges` are the bucket boundaries (n buckets ⇒ n + 1 edges); time after `now` is ignored.
fn summarize(
    sessions: &[db::Session],
    edges: &[i64],
    now: i64,
    activity_count: usize,
    category_of: impl Fn(i64) -> usize,
) -> Summary {
    let start = edges[0];
    let end = now.min(edges[edges.len() - 1]);
    let mut summary = Summary {
        by_category: vec![0; activity_count.max(1)],
        buckets: vec![vec![0; activity_count.max(1)]; edges.len() - 1],
        per_app: HashMap::new(),
        longest: 0,
        switches: 0,
    };
    let mut previous_app = None;
    for session in sessions {
        let secs = overlap(session.start, session.end, start, end);
        if secs == 0 {
            continue;
        }
        let category = category_of(session.app_id);
        summary.by_category[category] += secs;
        *summary.per_app.entry(session.app_id).or_default() += secs;
        summary.longest = summary.longest.max(secs);
        if previous_app.is_some_and(|app| app != session.app_id) {
            summary.switches += 1;
        }
        previous_app = Some(session.app_id);
        for (i, bucket) in summary.buckets.iter_mut().enumerate() {
            bucket[category] += overlap(session.start, session.end, edges[i], edges[i + 1].min(end));
        }
    }
    summary
}

/// Length of the intersection of `[a, b)` and `[c, d)`.
fn overlap(a: i64, b: i64, c: i64, d: i64) -> i64 {
    (b.min(d) - a.max(c)).max(0)
}

fn dominant(secs: &[i64]) -> usize {
    (0..secs.len()).max_by_key(|&i| (secs[i], std::cmp::Reverse(i))).unwrap_or(0)
}

fn minutes(secs: i64) -> f64 {
    secs as f64 / 60.0
}

/// Bucket edges of the current period, and the start of the previous one.
fn period_edges(period: Period, today: NaiveDate) -> (Vec<i64>, i64) {
    match period {
        Period::Day => {
            let mut edges: Vec<i64> = (0..24).map(|hour| local_ts(today, hour)).collect();
            edges.push(local_ts(today + Days::new(1), 0));
            (edges, local_ts(today - Days::new(1), 0))
        }
        Period::Week => {
            let monday = monday(today);
            let edges = (0..=7).map(|day| local_ts(monday + Days::new(day), 0)).collect();
            (edges, local_ts(monday - Days::new(7), 0))
        }
        Period::Month => {
            let first = today.with_day(1).expect("every month has a first day");
            let days = (first + Months::new(1) - first).num_days() as u64;
            let edges = (0..=days).map(|day| local_ts(first + Days::new(day), 0)).collect();
            (edges, local_ts(first - Months::new(1), 0))
        }
    }
}

fn labels(period: Period, buckets: usize) -> (String, Vec<String>) {
    let english = crate::i18n::english();
    let per_day = if english { "per day" } else { "par jour" };
    match period {
        Period::Day if english => ("per hour".into(), ["12 AM", "6 AM", "12 PM", "6 PM", "11 PM"].map(String::from).to_vec()),
        Period::Day => (
            "par heure".into(),
            ["0 h", "6 h", "12 h", "18 h", "23 h"].map(String::from).to_vec(),
        ),
        Period::Week if english => (per_day.into(), ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(String::from).to_vec()),
        Period::Week => (per_day.into(), WEEKDAYS.map(String::from).to_vec()),
        Period::Month => (
            per_day.into(),
            vec!["1".into(), "8".into(), "15".into(), "22".into(), buckets.to_string()],
        ),
    }
}

fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(u64::from(day.weekday().num_days_from_monday()))
}

/// Unix time of `hour`:00 local time on `date` (the next valid hour if a DST jump skips it).
fn local_ts(date: NaiveDate, hour: u32) -> i64 {
    let naive = date.and_hms_opt(hour, 0, 0).expect("hour below 24");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .or_else(|| Local.from_local_datetime(&(naive + TimeDelta::hours(1))).earliest())
        .map(|time| time.timestamp())
        .unwrap_or_else(|| naive.and_utc().timestamp())
}

/// Activity of this week, hour by hour.
fn heatmap(conn: &Connection, monday: NaiveDate, now: i64) -> rusqlite::Result<Vec<Vec<u8>>> {
    let start = local_ts(monday, 0);
    let end = local_ts(monday + Days::new(7), 0);
    let sessions = db::sessions_between(conn, start, now.min(end))?;
    let grid = (0..7)
        .map(|day| {
            let date = monday + Days::new(day);
            (0..24)
                .map(|hour| {
                    let from = local_ts(date, hour);
                    let to = if hour == 23 {
                        local_ts(date + Days::new(1), 0)
                    } else {
                        local_ts(date, hour + 1)
                    };
                    let secs: i64 = sessions
                        .iter()
                        .map(|s| overlap(s.start, s.end, from, to.min(now)))
                        .sum();
                    heat_level(secs)
                })
                .collect()
        })
        .collect();
    Ok(grid)
}

fn heat_level(secs: i64) -> u8 {
    match secs {
        0 => 0,
        s if s < 15 * 60 => 1,
        s if s < 30 * 60 => 2,
        s if s < 45 * 60 => 3,
        _ => 4,
    }
}

pub(crate) fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64(png))
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use db::Session;

    #[test]
    fn the_timeline_cuts_sessions_at_each_step() {
        let conn = db::open_in_memory().unwrap();
        let video = db::ensure_site(&conn, "youtube.com", "video").unwrap();
        let work = db::ensure_site(&conn, "github.com", "work").unwrap();
        let moment = Local::now();
        let now = moment.timestamp();
        let minute = now - now.rem_euclid(60);
        // 90 s of video across two minutes, then 30 s of work in the current minute.
        db::start_session(&conn, video, minute - 120 + 30, minute - 120 + 120).unwrap();
        db::start_session(&conn, work, minute, minute + 30.min(now - minute)).unwrap();
        let line = timeline_at(&conn, Unit::Minute, moment, 120, now).unwrap();
        let steps = line.total.len();
        assert_eq!(steps, 120);
        assert_eq!(line.edges.len(), 121);
        assert_eq!(line.edges[steps - 1], minute);
        assert_eq!(line.total[steps - 3], 30); // 30 s at the end of that minute…
        assert_eq!(line.total[steps - 2], 60); // …then the whole next one
        let video_series = &line.activities.iter().find(|a| a.id == "video").unwrap().seconds;
        assert_eq!(video_series[steps - 3] + video_series[steps - 2], 90);
        // Work is out of the goal: the counted series leaves it out.
        assert_eq!(line.counted[steps - 1], 0);
        assert!(!line.has_earlier);
        assert_eq!(line.first, Some(minute - 90));
    }

    #[test]
    fn the_timeline_can_end_in_the_past_but_not_in_the_future() {
        let conn = db::open_in_memory().unwrap();
        let video = db::ensure_site(&conn, "youtube.com", "video").unwrap();
        let now = Local::now().timestamp();
        let minute = now - now.rem_euclid(60);
        let at = |ts: i64| Local.timestamp_opt(ts, 0).unwrap();
        // One minute of video, ten minutes ago.
        db::start_session(&conn, video, minute - 600, minute - 540).unwrap();

        // Five steps ending with the minute that holds `end`.
        let line = timeline_at(&conn, Unit::Minute, at(minute - 541), 5, now).unwrap();
        assert_eq!(line.edges, (0..6).map(|i| minute - 840 + i * 60).collect::<Vec<_>>());
        assert_eq!(line.total, vec![0, 0, 0, 0, 60]);
        assert!(!line.has_earlier);
        // Before the session: nothing earlier. After it: the session is earlier.
        let before = timeline_at(&conn, Unit::Minute, at(minute - 601), 3, now).unwrap();
        assert_eq!(before.total, vec![0, 0, 0]);
        assert!(!before.has_earlier);
        let after = timeline_at(&conn, Unit::Minute, at(minute - 480), 1, now).unwrap();
        assert!(after.has_earlier);
        assert_eq!(after.first, Some(minute - 600));

        // A future end, or none, puts the current step last; one step at least, MAX_STEPS at most.
        assert_eq!(timeline(&conn, Unit::Minute, Some(now + 86_400), 3).unwrap().edges[2], minute);
        assert_eq!(timeline(&conn, Unit::Minute, None, 0).unwrap().total.len(), 1);
        assert_eq!(timeline(&conn, Unit::Second, None, 99_999).unwrap().total.len(), MAX_STEPS as usize);
    }

    #[test]
    fn overlap_clips_to_the_window() {
        assert_eq!(overlap(0, 10, 5, 20), 5);
        assert_eq!(overlap(0, 10, 10, 20), 0);
        assert_eq!(overlap(5, 8, 0, 20), 3);
        assert_eq!(overlap(5, 8, 9, 3), 0);
    }

    #[test]
    fn sessions_are_split_across_buckets_and_clipped_at_now() {
        let edges = [0, 3600, 7200, 10800];
        let sessions = [
            Session { app_id: 1, start: 3000, end: 4200 },
            Session { app_id: 2, start: 4200, end: 4800 },
            Session { app_id: 1, start: 9000, end: 20000 },
        ];
        let s = summarize(&sessions, &edges, 10000, 4, |id| if id == 1 { 0 } else { 1 });
        assert_eq!(s.buckets, vec![vec![600, 0, 0, 0], vec![600, 600, 0, 0], vec![1000, 0, 0, 0]]);
        assert_eq!(s.by_category, vec![2200, 600, 0, 0]);
        assert_eq!(s.per_app[&1], 2200);
        assert_eq!(s.longest, 1200);
        assert_eq!(s.switches, 2);
    }

    #[test]
    fn dominant_category_prefers_the_first_on_ties() {
        assert_eq!(dominant(&[0, 5, 5, 0]), 1);
        assert_eq!(dominant(&[0, 0, 0, 0]), 0);
    }

    #[test]
    fn periods_have_the_right_number_of_buckets() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 24).unwrap(); // a Tuesday
        assert_eq!(period_edges(Period::Day, day).0.len(), 25);
        assert_eq!(period_edges(Period::Week, day).0.len(), 8);
        assert_eq!(period_edges(Period::Month, day).0.len(), 31);
        assert_eq!(monday(day), NaiveDate::from_ymd_opt(2026, 11, 23).unwrap());
    }

    #[test]
    fn heat_levels_follow_minutes_in_the_hour() {
        assert_eq!(heat_level(0), 0);
        assert_eq!(heat_level(60), 1);
        assert_eq!(heat_level(20 * 60), 2);
        assert_eq!(heat_level(40 * 60), 3);
        assert_eq!(heat_level(3600), 4);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"hello world"), "aGVsbG8gd29ybGQ=");
    }
}
