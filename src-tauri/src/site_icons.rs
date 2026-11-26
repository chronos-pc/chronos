//! Website logos. Firefox only tells the app a domain, so the logo is fetched once per
//! website from the website itself: its home page declares its icons (`<link rel="icon">`,
//! `apple-touch-icon`), with `/apple-touch-icon.png` and `/favicon.ico` as fallbacks.
//! No cookies and no third-party service: the request goes only to the site the user
//! already visits. The image becomes a square tile stored like an app icon (`apps.icon`).
//! Réglages can switch it off (setting `site_icons` = "off"), which also forgets the logos.

use crate::db;
use rusqlite::{Connection, params};
use std::collections::HashSet;
use std::time::Duration;

/// Setting: "off" when the user does not want logos downloaded.
pub const SETTING: &str = "site_icons";
/// Side of the stored tile, in pixels (shown at 40 px, so sharp up to 240 % zoom).
pub const TILE: u32 = 96;
/// Images smaller than this are kept only when nothing better was found.
const GOOD_ENOUGH: u32 = 64;
/// Requests per website at most (home page included).
const MAX_REQUESTS: usize = 6;
const HTML_LIMIT: usize = 512 * 1024;
const IMAGE_LIMIT: usize = 1024 * 1024;

/// Windows' image decoder is a COM object: threads that fetch logos call this first.
pub use platform::init_com;

pub fn enabled(conn: &Connection) -> bool {
    !matches!(db::setting(conn, SETTING).ok().flatten().as_deref(), Some("off"))
}

/// Switching off forgets the logos already downloaded: websites get their glyph back.
pub fn set_enabled(conn: &Connection, enabled: bool) -> rusqlite::Result<()> {
    db::set_setting(conn, SETTING, if enabled { "on" } else { "off" })?;
    if !enabled {
        conn.execute("UPDATE apps SET icon = NULL WHERE kind = ?1", [db::SITE])?;
    }
    Ok(())
}

/// Websites still without a logo.
fn missing(conn: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    let mut statement =
        conn.prepare("SELECT id, path FROM apps WHERE kind = ?1 AND icon IS NULL ORDER BY id")?;
    let rows = statement.query_map([db::SITE], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
    Ok(rows
        .filter_map(Result::ok)
        .filter_map(|(id, path)| Some((id, path.strip_prefix("site:")?.to_string())))
        .filter(|(_, domain)| is_public(domain))
        .collect())
}

/// Background thread: looks for websites without a logo every 20 s. A website whose logo
/// cannot be found is tried again at the next launch only.
pub fn spawn(conn: Connection) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("site-icons".into())
        .spawn(move || run(conn))
        .map(|_| ())
}

fn run(conn: Connection) {
    platform::init_com();
    let mut tried = HashSet::new();
    let mut was_enabled = true;
    loop {
        let on = enabled(&conn);
        if on && !was_enabled {
            tried.clear(); // switched back on: the logos forgotten come back
        }
        was_enabled = on;
        if on {
            for (id, domain) in missing(&conn).unwrap_or_default() {
                if !tried.insert(id) {
                    continue;
                }
                if let Some(png) = fetch(&domain) {
                    if enabled(&conn) {
                        let _ = conn.execute(
                            "UPDATE apps SET icon = ?1 WHERE id = ?2 AND icon IS NULL",
                            params![png, id],
                        );
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_secs(20));
    }
}

/// The website's logo as a PNG tile, or `None` when none could be read.
pub fn fetch(domain: &str) -> Option<Vec<u8>> {
    // Development: CHRONOS_ICON_TRACE=1 prints every request.
    let tracing = cfg!(debug_assertions) && std::env::var_os("CHRONOS_ICON_TRACE").is_some();
    let trace = |text: String| {
        if tracing {
            eprintln!("  {text}");
        }
    };
    let session = platform::Session::open()?;
    let mut candidates = Vec::new();
    let mut base = format!("https://{domain}/");
    match session.get(&base, HTML_LIMIT) {
        Some(page) => {
            trace(format!("page {} → {} {}, {} o", base, page.url, page.status, page.body.len()));
            if page.status_ok() {
                base = page.url.clone();
                candidates = page_icons(&String::from_utf8_lossy(&page.body), &base);
                candidates.truncate(MAX_REQUESTS - 3); // leaves room for the fallbacks
            }
        }
        None => trace(format!("page {base} : pas de réponse")),
    }
    let origin = origin(&base)?.to_string();
    for path in ["/apple-touch-icon.png", "/favicon.ico"] {
        candidates.push(format!("{origin}{path}"));
    }
    dedup(&mut candidates);

    let mut best: Option<platform::Picture> = None;
    for url in candidates.iter().take(MAX_REQUESTS - 1) {
        let Some(response) = session.get(url, IMAGE_LIMIT) else {
            trace(format!("{url} : pas de réponse"));
            continue;
        };
        trace(format!("{url} : {} {}, {} o", response.status, response.content_type, response.body.len()));
        if !response.status_ok() || response.content_type.contains("svg") || response.content_type.contains("html") {
            continue;
        }
        let Some(picture) = platform::Picture::decode(&response.body) else {
            trace("    illisible".into());
            continue;
        };
        let side = picture.side();
        trace(format!("    {side} px"));
        if side >= GOOD_ENOUGH {
            return picture.tile(TILE);
        }
        if best.as_ref().is_none_or(|kept| side > kept.side()) {
            best = Some(picture);
        }
    }
    best.filter(|picture| picture.side() >= 16)?.tile(TILE)
}

/// A domain worth asking: has a dot, is not an address on the local network.
fn is_public(domain: &str) -> bool {
    let local = ["localhost", ".local", ".lan", ".home", ".internal", ".localhost", ".test"];
    domain.contains('.')
        && !domain.chars().all(|c| c.is_ascii_digit() || c == '.')
        && !domain.contains(':')
        && !local.iter().any(|end| domain == end.trim_start_matches('.') || domain.ends_with(end))
}

/// One `<link>` of the page that declares an icon.
#[derive(Debug, PartialEq)]
struct IconLink {
    url: String,
    /// Largest side declared by `sizes`, 0 when unknown.
    size: u32,
}

/// Icons declared by a page, best first (largest), SVG and inline images left out
/// because Windows cannot draw them.
fn page_icons(html: &str, base: &str) -> Vec<String> {
    let mut links: Vec<IconLink> = Vec::new();
    for tag in tags(html, "link") {
        let attribute = |name: &str| attribute(tag, name);
        let rel = attribute("rel").unwrap_or_default().to_ascii_lowercase();
        let touch = rel.split_whitespace().any(|token| token.starts_with("apple-touch-icon"));
        // GitHub and a few others also offer a large "fluid-icon".
        let fluid = rel.split_whitespace().any(|token| token == "fluid-icon");
        if !touch && !fluid && !rel.split_whitespace().any(|token| token == "icon") {
            continue;
        }
        let Some(href) = attribute("href") else { continue };
        let kind = attribute("type").unwrap_or_default().to_ascii_lowercase();
        let path = href.split(['?', '#']).next().unwrap_or_default().to_ascii_lowercase();
        if kind.contains("svg") || path.ends_with(".svg") || href.trim_start().starts_with("data:") {
            continue;
        }
        let Some(url) = resolve(base, &href) else { continue };
        let declared = attribute("sizes").map(|sizes| largest_size(&sizes)).unwrap_or(0);
        // Without sizes: an apple-touch-icon is 180 px by convention, a fluid-icon 512.
        let size = match declared {
            0 if touch => 180,
            0 if fluid => 512,
            _ => declared,
        };
        links.push(IconLink { url, size });
    }
    // Stable sort: equal sizes keep the page's order.
    links.sort_by(|a, b| b.size.min(512).cmp(&a.size.min(512)));
    links.into_iter().map(|link| link.url).collect()
}

fn largest_size(sizes: &str) -> u32 {
    sizes
        .split_whitespace()
        .filter_map(|size| {
            let (width, height) = size.to_ascii_lowercase().split_once('x').map(|(w, h)| (w.to_string(), h.to_string()))?;
            Some(width.parse::<u32>().ok()?.max(height.parse::<u32>().ok()?))
        })
        .max()
        .unwrap_or(0)
}

/// The inside of every `<name …>` tag, case-insensitive.
fn tags<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let lower = html.to_ascii_lowercase();
    let opening = format!("<{name}");
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find(&opening).map(|i| from + i) {
        let inside = start + opening.len();
        let Some(end) = lower[inside..].find('>').map(|i| inside + i) else { break };
        let next = lower.as_bytes().get(inside).copied().unwrap_or(b'>');
        if next.is_ascii_whitespace() || next == b'/' {
            found.push(&html[inside..end]);
        }
        from = end;
    }
    found
}

/// An attribute's value inside a tag (quoted or not), entities `&amp;` decoded.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' {
            i += 1;
        }
        let key = &tag[start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = "";
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                let open = i + 1;
                let close = tag[open..].bytes().position(|b| b == quote).map_or(tag.len(), |p| open + p);
                value = &tag[open..close];
                i = (close + 1).min(tag.len());
            } else {
                let open = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = &tag[open..i];
            }
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(value.trim().replace("&amp;", "&"));
        }
        if key.is_empty() {
            i += 1; // stray character
        }
    }
    None
}

/// `https://host[:port]` of an address.
fn origin(url: &str) -> Option<&str> {
    let scheme_end = url.find("://")? + 3;
    let end = url[scheme_end..].find(['/', '?', '#']).map_or(url.len(), |i| scheme_end + i);
    Some(&url[..end])
}

/// Turns a link of the page into a full address (only http and https).
fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(href.to_string());
    }
    if href.is_empty() {
        return None;
    }
    if let Some(colon) = href.find(':') {
        if colon < href.find(['/', '?', '#']).unwrap_or(usize::MAX) {
            return None; // another scheme (data:, javascript:…)
        }
    }
    if let Some(rest) = href.strip_prefix("//") {
        let scheme = &base[..base.find("://")?];
        return Some(format!("{scheme}://{rest}"));
    }
    let origin = origin(base)?;
    if href.starts_with('/') {
        return Some(format!("{origin}{href}"));
    }
    let path = &base[origin.len()..];
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let folder = &path[..path.rfind('/').map_or(0, |i| i + 1)];
    let folder = if folder.is_empty() { "/" } else { folder };
    Some(format!("{origin}{folder}{href}"))
}

fn dedup(urls: &mut Vec<String>) {
    let mut seen = HashSet::new();
    urls.retain(|url| seen.insert(url.clone()));
}

#[cfg(windows)]
mod platform {
    //! Downloads with WinINet and image decoding with WIC: both come with Windows.

    use std::ffi::c_void;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPRGBA, IWICBitmapSource, IWICImagingFactory, IWICPalette,
        WICBitmapDitherTypeNone, WICBitmapInterpolationModeHighQualityCubic, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::Networking::WinInet::{
        HTTP_QUERY_CONTENT_TYPE, HTTP_QUERY_FLAG_NUMBER, HTTP_QUERY_STATUS_CODE, HttpQueryInfoW,
        INTERNET_FLAG_NO_CACHE_WRITE, INTERNET_FLAG_NO_COOKIES, INTERNET_FLAG_NO_UI, INTERNET_FLAG_RELOAD,
        INTERNET_OPEN_TYPE_PRECONFIG, INTERNET_OPTION_CONNECT_TIMEOUT, INTERNET_OPTION_RECEIVE_TIMEOUT,
        INTERNET_OPTION_SEND_TIMEOUT, INTERNET_OPTION_URL, InternetCloseHandle, InternetOpenUrlW,
        InternetOpenW, InternetQueryOptionW, InternetReadFile, InternetSetOptionW,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::core::{HSTRING, Interface, PCWSTR};

    /// Browsers' user agent: some websites answer unknown programs with an error page.
    const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0";
    const TIMEOUT_MS: u32 = 8000;

    pub fn init_com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = InternetCloseHandle(self.0);
            }
        }
    }

    pub struct Response {
        /// Address after redirections.
        pub url: String,
        pub status: u32,
        pub content_type: String,
        pub body: Vec<u8>,
    }

    pub struct Session(Handle);

    impl Session {
        pub fn open() -> Option<Self> {
            let handle = unsafe {
                InternetOpenW(&HSTRING::from(USER_AGENT), INTERNET_OPEN_TYPE_PRECONFIG.0, PCWSTR::null(), PCWSTR::null(), 0)
            };
            if handle.is_null() {
                return None;
            }
            for option in [INTERNET_OPTION_CONNECT_TIMEOUT, INTERNET_OPTION_SEND_TIMEOUT, INTERNET_OPTION_RECEIVE_TIMEOUT] {
                unsafe {
                    let _ = InternetSetOptionW(
                        Some(handle),
                        option,
                        Some(&TIMEOUT_MS as *const u32 as *const c_void),
                        size_of::<u32>() as u32,
                    );
                }
            }
            Some(Self(Handle(handle)))
        }

        /// GET without cookies nor cache, redirections followed, `limit` bytes at most.
        pub fn get(&self, url: &str, limit: usize) -> Option<Response> {
            let flags = INTERNET_FLAG_NO_COOKIES | INTERNET_FLAG_NO_CACHE_WRITE | INTERNET_FLAG_NO_UI | INTERNET_FLAG_RELOAD;
            let request = unsafe { InternetOpenUrlW(self.0.0, &HSTRING::from(url), None, flags, None) };
            if request.is_null() {
                return None;
            }
            let request = Handle(request);

            let mut status = 0u32;
            let mut length = size_of::<u32>() as u32;
            unsafe {
                HttpQueryInfoW(
                    request.0,
                    HTTP_QUERY_STATUS_CODE | HTTP_QUERY_FLAG_NUMBER,
                    Some(&mut status as *mut u32 as *mut c_void),
                    &mut length,
                    None,
                )
                .ok()?;
            }
            let content_type = query_text(|buffer, length| unsafe {
                HttpQueryInfoW(request.0, HTTP_QUERY_CONTENT_TYPE, Some(buffer), length, None)
            })
            .unwrap_or_default()
            .to_ascii_lowercase();
            let final_url = query_text(|buffer, length| unsafe {
                InternetQueryOptionW(Some(request.0), INTERNET_OPTION_URL, Some(buffer), length)
            })
            .unwrap_or_else(|| url.to_string());

            let mut body = Vec::new();
            let mut chunk = vec![0u8; 16 * 1024];
            while body.len() < limit {
                let mut read = 0u32;
                unsafe {
                    InternetReadFile(request.0, chunk.as_mut_ptr() as *mut c_void, chunk.len() as u32, &mut read).ok()?;
                }
                if read == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..read as usize]);
            }
            body.truncate(limit);
            Some(Response {
                url: final_url,
                status,
                content_type,
                body,
            })
        }
    }

    /// Reads a text answer of WinINet (UTF-16). The length it returns counts bytes for
    /// some queries and characters for others: the text ends at the first NUL either way.
    fn query_text(query: impl Fn(*mut c_void, *mut u32) -> windows::core::Result<()>) -> Option<String> {
        let mut buffer = vec![0u16; 2048];
        let mut length = ((buffer.len() - 1) * 2) as u32;
        query(buffer.as_mut_ptr() as *mut c_void, &mut length).ok()?;
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    /// A decoded image (its largest frame for icons with several sizes), held in memory as
    /// premultiplied RGBA: scaling then blending stay free of dark fringes. Decoders read
    /// their stream lazily (an icon's frames share it), so the pixels are copied once.
    pub struct Picture {
        factory: IWICImagingFactory,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
    }

    fn copy_pixels(source: &IWICBitmapSource, width: u32, height: u32) -> Option<Vec<u8>> {
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe { source.CopyPixels(std::ptr::null(), width * 4, &mut pixels).ok()? };
        Some(pixels)
    }

    impl Picture {
        pub fn decode(bytes: &[u8]) -> Option<Self> {
            unsafe {
                let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
                let stream = factory.CreateStream().ok()?;
                stream.InitializeFromMemory(bytes).ok()?;
                let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
                let mut best = None;
                let mut best_side = 0;
                for index in 0..decoder.GetFrameCount().ok()?.min(32) {
                    let Ok(frame) = decoder.GetFrame(index) else { continue };
                    let (mut width, mut height) = (0, 0);
                    if frame.GetSize(&mut width, &mut height).is_err() || width == 0 || height == 0 {
                        continue;
                    }
                    if width.max(height) > best_side {
                        best_side = width.max(height);
                        best = Some((index, width, height));
                    }
                }
                let (index, width, height) = best?;
                if width > 2048 || height > 2048 {
                    return None;
                }
                let frame = decoder.GetFrame(index).ok()?;
                let converter = factory.CreateFormatConverter().ok()?;
                converter
                    .Initialize(
                        &frame,
                        &GUID_WICPixelFormat32bppPRGBA,
                        WICBitmapDitherTypeNone,
                        None::<&IWICPalette>,
                        0.0,
                        WICBitmapPaletteTypeCustom,
                    )
                    .ok()?;
                let pixels = copy_pixels(&converter.cast().ok()?, width, height)?;
                Some(Self { factory, pixels, width, height })
            }
        }

        pub fn side(&self) -> u32 {
            self.width.max(self.height)
        }

        fn scaled(&self, width: u32, height: u32) -> Option<Vec<u8>> {
            if (width, height) == (self.width, self.height) {
                return Some(self.pixels.clone());
            }
            unsafe {
                let bitmap = self
                    .factory
                    .CreateBitmapFromMemory(self.width, self.height, &GUID_WICPixelFormat32bppPRGBA, self.width * 4, &self.pixels)
                    .ok()?;
                let scaler = self.factory.CreateBitmapScaler().ok()?;
                scaler.Initialize(&bitmap, width, height, WICBitmapInterpolationModeHighQualityCubic).ok()?;
                copy_pixels(&scaler.cast().ok()?, width, height)
            }
        }

        /// A square, opaque tile: an icon drawn to the edges (opaque corners, like
        /// apple-touch-icons) fills it; any other logo sits in the middle of a white tile.
        pub fn tile(&self, side: u32) -> Option<Vec<u8>> {
            let original = &self.pixels;
            let (w, h) = (self.width as usize, self.height as usize);
            let alpha = |x: usize, y: usize| original[(y * w + x) * 4 + 3];
            let full_bleed = self.width == self.height
                && self.width >= 48
                && [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|&(x, y)| alpha(x, y) >= 250);

            let inner = if full_bleed { side } else { side * 64 / 100 };
            let scale = inner as f32 / self.side() as f32;
            let width = ((self.width as f32 * scale).round() as u32).clamp(1, side);
            let height = ((self.height as f32 * scale).round() as u32).clamp(1, side);
            let logo = self.scaled(width, height)?;

            let (left, top) = ((side - width) / 2, (side - height) / 2);
            let mut tile = vec![255u8; (side * side * 4) as usize];
            for y in 0..height {
                for x in 0..width {
                    let from = ((y * width + x) * 4) as usize;
                    let to = (((top + y) * side + left + x) * 4) as usize;
                    let transparency = 255 - u32::from(logo[from + 3]);
                    for channel in 0..3 {
                        // Premultiplied color over white.
                        let value = u32::from(logo[from + channel]) + (255 * transparency + 127) / 255;
                        tile[to + channel] = value.min(255) as u8;
                    }
                }
            }
            crate::platform::encode_png(side, side, &tile)
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn init_com() {}
    pub struct Response {
        pub url: String,
        pub status: u32,
        pub content_type: String,
        pub body: Vec<u8>,
    }
    pub struct Session;
    impl Session {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn get(&self, _url: &str, _limit: usize) -> Option<Response> {
            None
        }
    }
    pub struct Picture;
    impl Picture {
        pub fn decode(_bytes: &[u8]) -> Option<Self> {
            None
        }
        pub fn side(&self) -> u32 {
            0
        }
        pub fn tile(&self, _side: u32) -> Option<Vec<u8>> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r##"<!doctype html><html><head>
        <LINK REL="shortcut icon" href="/favicon.ico">
        <link rel=icon type="image/png" sizes="32x32" href="https://cdn.example.com/f32.png">
        <link rel="icon" sizes="192x192 64x64" href="img/f192.png?v=2&amp;x=1">
        <link rel="apple-touch-icon" href="//static.example.com/touch.png">
        <link rel="mask-icon" href="/mask.svg" color="#000">
        <link rel="icon" type="image/svg+xml" href="/icon.svg">
        <link rel="icon" href="data:image/png;base64,AAAA">
        <link rel="stylesheet" href="/style.css">
        <linkx rel="icon" href="/nope.png">
        </head></html>"##;

    #[test]
    fn icons_of_a_page_largest_first_without_svg_or_inline_images() {
        assert_eq!(
            page_icons(PAGE, "https://www.example.com/fr/accueil?ref=1"),
            vec![
                "https://www.example.com/fr/img/f192.png?v=2&x=1",
                "https://static.example.com/touch.png",
                "https://cdn.example.com/f32.png",
                "https://www.example.com/favicon.ico",
            ]
        );
    }

    #[test]
    fn links_resolve_against_the_page() {
        let base = "https://example.com/a/b.html";
        assert_eq!(resolve(base, "/x.png").as_deref(), Some("https://example.com/x.png"));
        assert_eq!(resolve(base, "x.png").as_deref(), Some("https://example.com/a/x.png"));
        assert_eq!(resolve("https://example.com", "x.png").as_deref(), Some("https://example.com/x.png"));
        assert_eq!(resolve(base, "//cdn.net/x.png").as_deref(), Some("https://cdn.net/x.png"));
        assert_eq!(resolve(base, "HTTP://other.org/x.png").as_deref(), Some("HTTP://other.org/x.png"));
        assert_eq!(resolve(base, "javascript:alert(1)"), None);
        assert_eq!(origin("https://example.com:8443/a?b"), Some("https://example.com:8443"));
    }

    #[test]
    fn only_public_websites_are_asked() {
        assert!(is_public("youtube.com"));
        assert!(is_public("fr.wikipedia.org"));
        assert!(!is_public("localhost"));
        assert!(!is_public("192.168.1.1"));
        assert!(!is_public("nas.local"));
        assert!(!is_public("router"));
        assert!(!is_public("app.localhost"));
    }

    #[test]
    fn switching_off_forgets_the_logos_of_websites_only() {
        let conn = db::open_in_memory().unwrap();
        let site = db::ensure_site(&conn, "example.com", "other").unwrap();
        conn.execute("UPDATE apps SET icon = x'01' WHERE id = ?1", [site]).unwrap();
        assert!(enabled(&conn));
        assert_eq!(missing(&conn).unwrap(), vec![]);
        set_enabled(&conn, false).unwrap();
        assert!(!enabled(&conn));
        assert_eq!(missing(&conn).unwrap(), vec![(site, "example.com".to_string())]);
        set_enabled(&conn, true).unwrap();
        assert!(enabled(&conn));
    }
}

impl platform::Response {
    fn status_ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}
