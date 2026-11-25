//! Bridge with the Firefox extension (native messaging).
//!
//! Firefox starts this same executable as `chronos.exe <manifest> <extension id>`
//! and exchanges JSON messages over stdin/stdout, each prefixed by its length.
//!
//! From the extension:
//! - `{type: "tab", domain, audible}`: the tab in front (written to the database, where
//!   the tracker reads it). Version 0.2 of the extension sent the same without `type`.
//! - `{type: "snooze", domain, minutes}`: "Débloquer" clicked on the pause page.
//!
//! To the extension:
//! - `{ok, version}` once;
//! - `{type: "blocked", sites: [{domain, reason, until}]}` whenever the paused sites change.

use crate::{blocking, categories, db, tracker};
use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::error::Error;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// Name the extension connects to (`browser.runtime.connectNative`). Like the extension id,
/// it keeps the app's first name (Temps d'écran) so installed extensions keep working.
pub const HOST_NAME: &str = "com.tempsecran.bridge";
/// Only this extension may start the bridge.
pub const EXTENSION_ID: &str = "temps-ecran@tempsecran";
const BROWSER: &str = "firefox";
/// Firefox caps messages to a native app at 1 MB; ours are tiny.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
/// How often the paused sites are checked (schedules start, quotas run out…).
const CHECK_EVERY: Duration = Duration::from_secs(2);
const DEFAULT_SNOOZE_MIN: i64 = 5;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Incoming {
    Tab {
        domain: Option<String>,
        #[serde(default)]
        audible: bool,
    },
    Snooze {
        domain: String,
        #[serde(default = "default_snooze")]
        minutes: i64,
    },
}

fn default_snooze() -> i64 {
    DEFAULT_SNOOZE_MIN
}

/// What version 0.2 of the extension sends (no `type`).
#[derive(Debug, Deserialize)]
struct LegacyTab {
    domain: Option<String>,
    #[serde(default)]
    audible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct SitePause {
    domain: String,
    reason: String,
    until: Option<i64>,
}

enum Signal {
    /// A block was lifted: tell the extension right away.
    Changed,
    /// Firefox closed the connection.
    Closed,
}

/// Firefox passes the manifest path, then the extension id.
pub fn is_native_messaging_launch(args: &[String]) -> bool {
    args.iter().skip(1).any(|arg| arg == EXTENSION_ID)
}

/// Runs until Firefox closes the connection (browser closed, extension disabled).
pub fn serve(db_path: &Path) -> Result<(), Box<dyn Error>> {
    let conn = db::open(db_path)?;
    let mut output = io::stdout().lock();
    write_message(
        &mut output,
        &json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }),
    )?;

    // Reading Firefox's messages blocks, so it gets its own thread (and connection).
    let (signals, wake) = mpsc::channel();
    let reader_path: PathBuf = db_path.to_path_buf();
    std::thread::spawn(move || {
        let result = db::open(&reader_path).map_err(|e| e.to_string()).and_then(|conn| {
            let changed = signals.clone();
            relay(&conn, &mut io::stdin().lock(), || {
                let _ = changed.send(Signal::Changed);
            })
            .map_err(|e| e.to_string())
        });
        if let Err(error) = result {
            eprintln!("bridge: {error}");
        }
        let _ = signals.send(Signal::Closed);
    });

    let mut sent: Option<Vec<SitePause>> = None;
    loop {
        let sites = site_pauses(&conn)?;
        if sent.as_ref() != Some(&sites) {
            write_message(&mut output, &json!({ "type": "blocked", "sites": sites }))?;
            sent = Some(sites);
        }
        match wake.recv_timeout(CHECK_EVERY) {
            Ok(Signal::Changed) | Err(RecvTimeoutError::Timeout) => {}
            Ok(Signal::Closed) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    // The tab is no longer known: the tracker falls back to counting the browser itself.
    db::clear_browser_tab(&conn, BROWSER)?;
    Ok(())
}

/// Websites paused right now.
fn site_pauses(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<SitePause>> {
    let pauses = blocking::current_pauses(conn, Local::now())?;
    if pauses.is_empty() {
        return Ok(Vec::new());
    }
    let apps = db::apps(conn)?;
    let mut sites: Vec<SitePause> = pauses
        .into_iter()
        .filter_map(|pause| {
            let domain = apps.get(&pause.app_id)?.path.strip_prefix("site:")?.to_string();
            Some(SitePause {
                domain,
                reason: pause.reason,
                until: pause.until,
            })
        })
        .collect();
    sites.sort_by(|a, b| a.domain.cmp(&b.domain));
    Ok(sites)
}

/// Handles the extension's messages until the pipe closes. `on_change` is called when
/// the paused sites may have changed.
fn relay(
    conn: &rusqlite::Connection,
    input: &mut impl Read,
    mut on_change: impl FnMut(),
) -> Result<(), Box<dyn Error>> {
    while let Some(bytes) = read_message(input)? {
        let message = match serde_json::from_slice::<Incoming>(&bytes) {
            Ok(message) => message,
            Err(_) => match serde_json::from_slice::<LegacyTab>(&bytes) {
                Ok(tab) => Incoming::Tab {
                    domain: tab.domain,
                    audible: tab.audible,
                },
                Err(_) => continue, // unknown message: ignore it rather than stop counting
            },
        };
        match message {
            Incoming::Tab { domain, audible } => {
                let tab = db::BrowserTab {
                    domain: domain.as_deref().and_then(categories::clean_domain),
                    audible,
                    updated: tracker::unix_now(),
                };
                db::set_browser_tab(conn, BROWSER, &tab)?;
            }
            Incoming::Snooze { domain, minutes } => {
                if let Some(domain) = categories::clean_domain(&domain) {
                    let minutes = minutes.clamp(1, blocking::MAX_SNOOZE_MIN);
                    db::snooze_site(conn, &domain, tracker::unix_now() + minutes * 60)?;
                    on_change();
                }
            }
        }
    }
    Ok(())
}

/// Reads one message; `None` once the other side has closed the pipe.
fn read_message(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut length = [0u8; 4];
    match input.read_exact(&mut length) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let length = u32::from_ne_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(ErrorKind::InvalidData, "message too large"));
    }
    let mut message = vec![0u8; length];
    input.read_exact(&mut message)?;
    Ok(Some(message))
}

fn write_message(output: &mut impl Write, value: &serde_json::Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    output.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    output.write_all(&bytes)?;
    output.flush()
}

/// Tells Firefox where the bridge is: a manifest file next to the database, and a
/// registry key pointing to it. Rewritten at every launch so it follows the app if it moves.
pub fn register(data_dir: &Path) -> Result<(), Box<dyn Error>> {
    let manifest_path = data_dir.join("firefox-bridge.json");
    let manifest = json!({
        "name": HOST_NAME,
        "description": "Chronos : temps passé par site",
        "path": std::env::current_exe()?,
        "type": "stdio",
        "allowed_extensions": [EXTENSION_ID],
    });
    std::fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest)?)?;
    #[cfg(windows)]
    {
        let key = windows_registry::CURRENT_USER
            .create(format!("Software\\Mozilla\\NativeMessagingHosts\\{HOST_NAME}"))?;
        key.set_string("", manifest_path.to_string_lossy())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(json: &str) -> Vec<u8> {
        let mut bytes = (json.len() as u32).to_ne_bytes().to_vec();
        bytes.extend_from_slice(json.as_bytes());
        bytes
    }

    #[test]
    fn messages_round_trip_through_the_framing() {
        let mut buffer = Vec::new();
        write_message(&mut buffer, &json!({ "ok": true })).unwrap();
        let mut reader = buffer.as_slice();
        assert_eq!(read_message(&mut reader).unwrap().unwrap(), br#"{"ok":true}"#);
        assert_eq!(read_message(&mut reader).unwrap(), None);
    }

    #[test]
    fn oversized_messages_are_refused() {
        let mut bytes = ((MAX_MESSAGE_BYTES + 1) as u32).to_ne_bytes().to_vec();
        bytes.extend_from_slice(b"{}");
        assert!(read_message(&mut bytes.as_slice()).is_err());
    }

    #[test]
    fn tabs_are_stored_whatever_the_extension_version() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        let mut stream = frame(r#"{"type":"tab","domain":"WWW.TikTok.com","audible":true}"#);
        stream.extend(frame("not json"));
        stream.extend(frame(r#"{"domain":"youtube.com"}"#)); // version 0.2
        relay(&conn, &mut stream.as_slice(), || {}).unwrap();
        let tab = db::browser_tab(&conn, BROWSER).unwrap().unwrap();
        assert_eq!(tab.domain.as_deref(), Some("youtube.com"));
        assert!(!tab.audible);
    }

    #[test]
    fn snoozing_a_site_lifts_its_pause() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        let site = db::ensure_site(&conn, "instagram.com", "social").unwrap();
        db::save_rule(
            &conn,
            &db::Rule {
                id: 0,
                app_id: site,
                mode: blocking::ALWAYS.into(),
                start_min: 0,
                end_min: 0,
                days: 127,
                quota_min: 0,
                enabled: true,
                snooze_until: 0,
            },
        )
        .unwrap();
        assert_eq!(site_pauses(&conn).unwrap().len(), 1);
        let mut changes = 0;
        let stream = frame(r#"{"type":"snooze","domain":"instagram.com","minutes":5}"#);
        relay(&conn, &mut stream.as_slice(), || changes += 1).unwrap();
        assert_eq!(changes, 1);
        assert!(site_pauses(&conn).unwrap().is_empty());
    }

    #[test]
    fn recognizes_launches_by_firefox() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(is_native_messaging_launch(&args(&["app.exe", "C:\\m.json", EXTENSION_ID])));
        assert!(!is_native_messaging_launch(&args(&["app.exe", "--minimized"])));
    }
}
