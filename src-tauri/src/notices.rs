//! Chronos's own notifications: a small card in the corner of the screen, above the
//! taskbar, drawn by the interface (window "notice-<id>", `Notice.svelte`). It never takes
//! the focus from the app in front, and waits while a full-screen app runs (a film, a game,
//! a presentation). One card at a time; the others wait their turn. Each card gets a fresh
//! window, destroyed when it goes, so nothing of a card can stay on screen; its page is
//! transparent from the first frame (index.html).

use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};

/// Window of the card `id`.
fn label(id: u64) -> String {
    format!("notice-{id}")
}
/// Cards are closed from here when the page could not do it: a card that closes by itself,
/// this long after its time; one never laid out by its page; one never answered.
const OVERDUE: Duration = Duration::from_secs(20);
const NEVER_SHOWN: Duration = Duration::from_secs(15);
const UNANSWERED: Duration = Duration::from_secs(30 * 60);

/// The card on screen: created at `at`, then shown at `at` once laid out.
#[derive(Clone, Copy)]
struct Since {
    id: u64,
    at: Instant,
    shown: bool,
}
/// Width of the card's window, shadow included (logical pixels).
const WIDTH: f64 = 404.0;
/// Space between the window and the screen's edges (physical pixels at 100 %).
const MARGIN: f64 = 8.0;
/// Cards waiting while one is shown or the user is busy: older ones are dropped.
const QUEUE_MAX: usize = 4;

#[derive(Debug, Clone, Serialize)]
pub struct NoticeAction {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: u64,
    /// Interface icon shown when there is no image ("bolt", "target", "coffee"…).
    pub glyph: &'static str,
    pub title: String,
    pub body: String,
    /// Icon of the app or website concerned (data URL).
    pub image: Option<String>,
    /// The first one is the main button.
    pub actions: Vec<NoticeAction>,
    /// Interface sound played when the card appears.
    pub sound: &'static str,
    /// Seconds before the card hides by itself (0: until the user answers).
    pub timeout: u32,
    /// Same key: a newer card replaces the one waiting (e.g. two reminders for one app).
    #[serde(skip)]
    pub key: String,
}

impl Notice {
    pub fn new(key: impl Into<String>, glyph: &'static str, title: impl Into<String>, body: impl Into<String>) -> Self {
        Self {
            id: 0,
            glyph,
            title: title.into(),
            body: body.into(),
            image: None,
            actions: Vec::new(),
            sound: "notice",
            timeout: 12,
            key: key.into(),
        }
    }

    pub fn action(mut self, id: impl Into<String>, label: impl Into<String>) -> Self {
        self.actions.push(NoticeAction {
            id: id.into(),
            label: label.into(),
        });
        self
    }

    pub fn image(mut self, image: Option<String>) -> Self {
        self.image = image;
        self
    }

    pub fn sound(mut self, sound: &'static str) -> Self {
        self.sound = sound;
        self
    }

    pub fn timeout(mut self, seconds: u32) -> Self {
        self.timeout = seconds;
        self
    }
}

#[derive(Default)]
pub struct Notices {
    current: Mutex<Option<Notice>>,
    queue: Mutex<VecDeque<Notice>>,
    next_id: AtomicU64,
    /// When the card on screen was created, then shown.
    since: Mutex<Option<Since>>,
}

/// Queues a card; it appears as soon as nothing else is shown and the user is not busy.
pub fn post(app: &AppHandle, mut notice: Notice) {
    let notices = app.state::<Notices>();
    notice.id = notices.next_id.fetch_add(1, Ordering::Relaxed) + 1;
    if let Ok(mut queue) = notices.queue.lock() {
        queue.retain(|waiting| waiting.key != notice.key);
        queue.push_back(notice);
        while queue.len() > QUEUE_MAX {
            queue.pop_front();
        }
    }
    flush(app);
}

/// Shows the next card if the screen is free. Called again regularly by the coach.
pub fn flush(app: &AppHandle) {
    let notices = app.state::<Notices>();
    let Ok(mut current) = notices.current.lock() else { return };
    if let Some(notice) = current.as_ref() {
        let since = notices.since.lock().ok().and_then(|since| *since);
        let limit = |since: Since| match (since.shown, notice.timeout) {
            (false, _) => NEVER_SHOWN,
            (true, 0) => UNANSWERED,
            (true, seconds) => Duration::from_secs(u64::from(seconds)) + OVERDUE,
        };
        if since.is_some_and(|since| since.id == notice.id && since.at.elapsed() > limit(since)) {
            let id = notice.id;
            drop(current);
            log::warn!("notice {id} closed from Rust (its page did not)");
            dismiss(app, id, false);
        }
        return;
    }
    if !platform::accepts_notifications() {
        return;
    }
    let Some(next) = notices.queue.lock().ok().and_then(|mut queue| queue.pop_front()) else {
        return;
    };
    *current = Some(next.clone());
    drop(current);
    if let Err(error) = present(app, &next) {
        log::warn!("cannot show a notice: {error}");
        if let Ok(mut current) = notices.current.lock() {
            *current = None;
        }
    }
}

/// The card on screen (asked by the notice window when it loads).
pub fn current(app: &AppHandle) -> Option<Notice> {
    app.state::<Notices>().current.lock().ok()?.clone()
}

/// Closes the card `id` (answered, closed, or timed out), then shows the next one.
/// `give_back`: a click may have given the card the focus; hand it back to the app the
/// user was in (Windows would give it to the taskbar).
pub fn dismiss(app: &AppHandle, id: u64, give_back: bool) {
    let notices = app.state::<Notices>();
    if let Ok(mut current) = notices.current.lock() {
        if current.as_ref().is_some_and(|notice| notice.id == id) {
            *current = None;
            if let Ok(mut since) = notices.since.lock() {
                *since = None;
            }
        }
    }
    if let Some(window) = app.get_webview_window(&label(id)) {
        if give_back {
            platform::give_focus_back(&window);
        }
        let _ = window.destroy();
    }
    flush(app);
}

/// Creates the card's window, hidden: it appears once the page, which asks for the card
/// itself when loaded (`get_notice`), has laid it out.
fn present(app: &AppHandle, notice: &Notice) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, label(notice.id), WebviewUrl::App("index.html#notice".into()))
        .title("Chronos")
        .inner_size(WIDTH, 140.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .additional_browser_args(crate::BROWSER_ARGS)
        .build()?;
    if let Ok(mut since) = app.state::<Notices>().since.lock() {
        *since = Some(Since { id: notice.id, at: Instant::now(), shown: false });
    }
    Ok(())
}

/// The page measured its card: size the window to it and show it in the corner.
pub fn layout(app: &AppHandle, id: u64, height: f64) -> tauri::Result<()> {
    if current(app).is_none_or(|notice| notice.id != id) {
        return Ok(());
    }
    let Some(window) = app.get_webview_window(&label(id)) else { return Ok(()) };
    let height = height.clamp(60.0, 400.0);
    window.set_size(LogicalSize::new(WIDTH, height))?;
    let monitor = window.primary_monitor()?.or(window.current_monitor()?);
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let (width, height) = ((WIDTH * scale).round() as i32, (height * scale).round() as i32);
        let margin = (MARGIN * scale).round() as i32;
        let x = area.position.x + area.size.width as i32 - width - margin;
        let y = area.position.y + area.size.height as i32 - height - margin;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    platform::show_without_focus(&window);
    if let Ok(mut since) = app.state::<Notices>().since.lock() {
        *since = Some(Since { id, at: Instant::now(), shown: true });
    }
    log::info!("notice {id} shown ({height} px high)");
    Ok(())
}

#[cfg(windows)]
mod platform {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_QUIET_TIME, SHQueryUserNotificationState};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, HWND_TOPMOST, SW_SHOWNOACTIVATE,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    /// False while a full-screen app, a presentation, or the lock screen is up. Windows
    /// only tells when the full-screen app has the focus: a film stays on screen when the
    /// taskbar takes it, so look at the screen too.
    pub fn accepts_notifications() -> bool {
        let free = match unsafe { SHQueryUserNotificationState() } {
            Ok(state) => state == QUNS_ACCEPTS_NOTIFICATIONS || state == QUNS_QUIET_TIME,
            Err(_) => true,
        };
        free && !crate::platform::fullscreen_app_shown()
    }

    /// If the card has the focus (a click can give it), give it to the app under it.
    pub fn give_focus_back(window: &tauri::WebviewWindow) {
        let Ok(hwnd) = window.hwnd() else { return };
        unsafe {
            if GetForegroundWindow() != HWND(hwnd.0) {
                return;
            }
            if let Some(app) = crate::platform::top_app_window() {
                let _ = SetForegroundWindow(app);
            }
        }
    }

    /// Shows the window above the others without taking the keyboard focus.
    pub fn show_without_focus(window: &tauri::WebviewWindow) {
        let Ok(hwnd) = window.hwnd() else {
            let _ = window.show();
            return;
        };
        let hwnd = HWND(hwnd.0);
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn accepts_notifications() -> bool {
        true
    }
    pub fn give_focus_back(_window: &tauri::WebviewWindow) {}
    pub fn show_without_focus(window: &tauri::WebviewWindow) {
        let _ = window.show();
    }
}
