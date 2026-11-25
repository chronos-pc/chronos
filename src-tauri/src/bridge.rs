//! Bridge with the Firefox extension (native messaging).
//!
//! Firefox starts this same executable as `temps-ecran.exe <manifest> <extension id>`
//! and exchanges JSON messages over stdin/stdout, each prefixed by its length.
//! The bridge writes the tab in front into the database, where the tracker reads it.

use crate::{categories, db, tracker};
use serde::Deserialize;
use serde_json::json;
use std::error::Error;
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;

/// Name the extension connects to (`browser.runtime.connectNative`).
pub const HOST_NAME: &str = "com.tempsecran.bridge";
/// Only this extension may start the bridge.
pub const EXTENSION_ID: &str = "temps-ecran@tempsecran";
const BROWSER: &str = "firefox";
/// Firefox caps messages to a native app at 1 MB; ours are tiny.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize)]
struct TabMessage {
    domain: Option<String>,
    #[serde(default)]
    audible: bool,
}

/// Firefox passes the manifest path, then the extension id.
pub fn is_native_messaging_launch(args: &[String]) -> bool {
    args.iter().skip(1).any(|arg| arg == EXTENSION_ID)
}

/// Runs until Firefox closes the connection (browser closed, extension disabled).
pub fn serve(db_path: &Path) -> Result<(), Box<dyn Error>> {
    let conn = db::open(db_path)?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    write_message(
        &mut output,
        &json!({ "ok": true, "version": env!("CARGO_PKG_VERSION") }),
    )?;
    let result = relay(&conn, &mut input);
    // The tab is no longer known: the tracker falls back to counting the browser itself.
    db::clear_browser_tab(&conn, BROWSER)?;
    result
}

fn relay(conn: &rusqlite::Connection, input: &mut impl Read) -> Result<(), Box<dyn Error>> {
    while let Some(bytes) = read_message(input)? {
        let Ok(message) = serde_json::from_slice::<TabMessage>(&bytes) else {
            continue; // unknown message: ignore it rather than stop counting
        };
        let tab = db::BrowserTab {
            domain: message.domain.as_deref().and_then(categories::clean_domain),
            audible: message.audible,
            updated: tracker::unix_now(),
        };
        db::set_browser_tab(conn, BROWSER, &tab)?;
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
        "description": "Temps d'écran : temps passé par site",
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
    fn relay_stores_the_last_tab_and_skips_bad_messages() {
        let conn = db::open(Path::new(":memory:")).unwrap();
        let mut stream = frame(r#"{"domain":"WWW.TikTok.com","audible":true}"#);
        stream.extend(frame("not json"));
        stream.extend(frame(r#"{"domain":"youtube.com"}"#));
        relay(&conn, &mut stream.as_slice()).unwrap();
        let tab = db::browser_tab(&conn, BROWSER).unwrap().unwrap();
        assert_eq!(tab.domain.as_deref(), Some("youtube.com"));
        assert!(!tab.audible);
    }

    #[test]
    fn recognizes_launches_by_firefox() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(is_native_messaging_launch(&args(&["app.exe", "C:\\m.json", EXTENSION_ID])));
        assert!(!is_native_messaging_launch(&args(&["app.exe", "--minimized"])));
    }
}
