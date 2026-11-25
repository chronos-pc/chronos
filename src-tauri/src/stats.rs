//! Turns sessions into what the dashboard shows, for today, this week or this month.
//! Periods follow local time: days start at midnight, weeks on Monday.

use crate::{categories, db};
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

#[derive(Debug, Default, Serialize)]
pub struct CategoryMinutes {
    pub work: f64,
    pub social: f64,
    pub video: f64,
    pub other: f64,
}

/// One bar of the rhythm chart (an hour of today, or a day of the week or month).
#[derive(Debug, Serialize)]
pub struct Bucket {
    pub minutes: f64,
    /// Category with the most time in this bar.
    pub category: Option<&'static str>,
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
    let sessions = db::sessions_between(conn, start, now_ts)?;
    let summary = summarize(&sessions, &edges, now_ts, |id| category_index(&apps, id));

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
                category: (total > 0).then(|| categories::ALL[dominant(secs)]),
                future: edges[i] > now_ts,
            }
        })
        .collect();

    let top = ranked(conn, &apps, &summary.per_app, TOP_APPS);
    let [work, social, video, other] = summary.by_category.map(minutes);
    let (rhythm_label, axis) = labels(period, edges.len() - 1);

    Ok(Dashboard {
        total_minutes: minutes(summary.by_category.iter().sum()),
        previous_minutes: minutes(previous_secs),
        by_category: CategoryMinutes { work, social, video, other },
        rhythm_label,
        axis,
        rhythm,
        top,
        longest_minutes: minutes(summary.longest),
        switches: summary.switches,
        apps_used: summary.per_app.len() as u32,
        heatmap: heatmap(conn, monday(today), now_ts)?,
    })
}

pub fn usage(conn: &Connection, period: Period) -> rusqlite::Result<Usage> {
    let now = Local::now();
    let now_ts = now.timestamp();
    let (edges, _) = period_edges(period, now.date_naive());
    let apps = db::apps(conn)?;
    let sessions = db::sessions_between(conn, edges[0], now_ts)?;
    let summary = summarize(&sessions, &edges, now_ts, |id| category_index(&apps, id));
    Ok(Usage {
        total_minutes: minutes(summary.by_category.iter().sum()),
        items: ranked(conn, &apps, &summary.per_app, usize::MAX),
    })
}

fn category_index(apps: &HashMap<i64, db::App>, id: i64) -> usize {
    apps.get(&id)
        .map(|app| categories::index(&app.category))
        .unwrap_or(3)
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
    by_category: [i64; 4],
    buckets: Vec<[i64; 4]>,
    per_app: HashMap<i64, i64>,
    longest: i64,
    switches: u32,
}

/// `edges` are the bucket boundaries (n buckets ⇒ n + 1 edges); time after `now` is ignored.
fn summarize(
    sessions: &[db::Session],
    edges: &[i64],
    now: i64,
    category_of: impl Fn(i64) -> usize,
) -> Summary {
    let start = edges[0];
    let end = now.min(edges[edges.len() - 1]);
    let mut summary = Summary {
        by_category: [0; 4],
        buckets: vec![[0; 4]; edges.len() - 1],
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

fn dominant(secs: &[i64; 4]) -> usize {
    (0..4).max_by_key(|&i| (secs[i], std::cmp::Reverse(i))).unwrap_or(3)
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
    match period {
        Period::Day => (
            "par heure".into(),
            ["0 h", "6 h", "12 h", "18 h", "23 h"].map(String::from).to_vec(),
        ),
        Period::Week => ("par jour".into(), WEEKDAYS.map(String::from).to_vec()),
        Period::Month => (
            "par jour".into(),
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
        let s = summarize(&sessions, &edges, 10000, |id| if id == 1 { 0 } else { 1 });
        assert_eq!(s.buckets, vec![[600, 0, 0, 0], [600, 600, 0, 0], [1000, 0, 0, 0]]);
        assert_eq!(s.by_category, [2200, 600, 0, 0]);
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
