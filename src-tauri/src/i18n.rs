//! The interface language (French or English) for the texts made here: notifications,
//! block reasons, chart labels and the tray menu. Error messages stay in French: the
//! interface translates them (src/lib/locales/en.ts).

use crate::db;
use chrono::{Local, TimeZone, Timelike};
use rusqlite::Connection;
use std::sync::atomic::{AtomicBool, Ordering};

/// Setting: "fr" or "en", chosen in Réglages.
pub const SETTING: &str = "language";

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

/// Reads the language chosen (the bridge, a separate process, calls it now and then).
pub fn load(conn: &Connection) {
    let english = db::setting(conn, SETTING).ok().flatten().as_deref() == Some("en");
    ENGLISH.store(english, Ordering::Relaxed);
}

pub fn set(conn: &Connection, lang: &str) -> rusqlite::Result<()> {
    let lang = if lang == "en" { "en" } else { "fr" };
    db::set_setting(conn, SETTING, lang)?;
    ENGLISH.store(lang == "en", Ordering::Relaxed);
    Ok(())
}

/// The French or the English text.
pub fn tr<'a>(french: &'a str, english: &'a str) -> &'a str {
    if self::english() { english } else { french }
}

/// A time of day: "18 h", "18 h 30" / "6 PM", "6:30 PM".
pub fn clock(ts: i64) -> String {
    let Some(time) = Local.timestamp_opt(ts, 0).single() else { return String::new() };
    let (hour, minute) = (time.hour(), time.minute());
    if english() {
        let (h12, half) = ((hour + 11) % 12 + 1, if hour < 12 { "AM" } else { "PM" });
        if minute == 0 { format!("{h12} {half}") } else { format!("{h12}:{minute:02} {half}") }
    } else if minute == 0 {
        format!("{hour} h")
    } else {
        format!("{hour} h {minute:02}")
    }
}

/// A length of time: "25 min", "1 h", "1 h 05" / "25 min", "1h", "1h 05".
pub fn duration(minutes: i64) -> String {
    duration_in(minutes, english())
}

fn duration_in(minutes: i64, english: bool) -> String {
    let minutes = minutes.max(0);
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) if english => format!("{h}h"),
        (h, m) if english => format!("{h}h {m:02}"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The language is global: tests use the pure functions and never change it.
    #[test]
    fn durations_read_naturally_in_both_languages() {
        assert_eq!(duration_in(25, false), "25 min");
        assert_eq!(duration_in(65, false), "1 h 05");
        assert_eq!(duration_in(120, false), "2 h");
        assert_eq!(duration_in(65, true), "1h 05");
        assert_eq!(duration_in(-3, true), "0 min");
    }
}
