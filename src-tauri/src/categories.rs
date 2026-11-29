//! First guess of the category of an app (from its executable name) or of a website
//! (from its domain), and display names for parts of Windows. The user can change
//! any category from the interface.

pub const WORK: &str = "work";
pub const SOCIAL: &str = "social";
pub const VIDEO: &str = "video";
pub const OTHER: &str = "other";

/// The built-in activities, in display order (the user's own come after: activities.rs).
pub const ALL: [&str; 4] = [WORK, SOCIAL, VIDEO, OTHER];

const WORK_APPS: &[&str] = &[
    // Code and terminals
    "code.exe", "cursor.exe", "windsurf.exe", "zed.exe", "devenv.exe", "idea64.exe",
    "pycharm64.exe", "webstorm64.exe", "rider64.exe", "clion64.exe", "sublime_text.exe",
    "notepad++.exe", "notepad.exe", "windowsterminal.exe", "wt.exe", "powershell.exe",
    "pwsh.exe", "cmd.exe", "mintty.exe",
    // Office, notes and meetings
    "winword.exe", "excel.exe", "powerpnt.exe", "onenote.exe", "outlook.exe", "olk.exe",
    "ms-teams.exe", "teams.exe", "slack.exe", "zoom.exe", "notion.exe", "obsidian.exe",
    "acrobat.exe", "claude.exe", "chatgpt.exe",
    // Design, video and audio creation
    "figma.exe", "blender.exe", "photoshop.exe", "illustrator.exe", "indesign.exe",
    "lightroom.exe", "afterfx.exe", "adobe premiere pro.exe", "resolve.exe", "capcut.exe",
    "obs64.exe", "audacity.exe", "fl64.exe", "reaper.exe", "krita.exe", "gimp-2.10.exe",
    "inkscape.exe",
];

const SOCIAL_APPS: &[&str] = &[
    "discord.exe", "whatsapp.exe", "whatsapp.root.exe", "telegram.exe", "signal.exe",
    "messenger.exe", "instagram.exe", "tiktok.exe", "snapchat.exe", "skype.exe",
];

const VIDEO_APPS: &[&str] = &[
    "vlc.exe", "mpc-hc64.exe", "mpc-be64.exe", "mpv.exe", "potplayermini64.exe",
    "netflix.exe", "primevideo.exe", "disneyplus.exe", "plex.exe", "kodi.exe", "twitch.exe",
];

// Websites match their domain and every subdomain (youtube.com covers music.youtube.com).
const WORK_SITES: &[&str] = &[
    "github.com", "gitlab.com", "stackoverflow.com", "notion.so", "notion.com", "figma.com",
    "docs.google.com", "drive.google.com", "mail.google.com", "calendar.google.com",
    "meet.google.com", "gemini.google.com", "outlook.live.com", "outlook.office.com",
    "office.com", "teams.microsoft.com", "claude.ai", "chatgpt.com", "chat.mistral.ai",
    "canva.com", "trello.com", "slack.com", "miro.com", "linear.app", "asana.com",
    "clickup.com", "dropbox.com", "wetransfer.com", "deepl.com", "elevenlabs.io",
    "capcut.com", "overleaf.com",
];

const SOCIAL_SITES: &[&str] = &[
    "tiktok.com", "instagram.com", "facebook.com", "x.com", "twitter.com", "reddit.com",
    "snapchat.com", "pinterest.com", "threads.net", "threads.com", "bsky.app",
    "linkedin.com", "discord.com", "whatsapp.com", "messenger.com", "telegram.org",
    "tumblr.com", "mastodon.social",
];

const VIDEO_SITES: &[&str] = &[
    "youtube.com", "youtu.be", "twitch.tv", "kick.com", "netflix.com", "primevideo.com",
    "disneyplus.com", "crunchyroll.com", "vimeo.com", "dailymotion.com", "canalplus.com",
    "france.tv", "arte.tv", "molotov.tv", "max.com", "spotify.com", "deezer.com",
];

/// Browsers whose extension can report the website in front: program → name used by the
/// bridge. Opera and Opera GX share opera.exe.
const BROWSERS: &[(&str, &str)] = &[
    ("firefox.exe", "firefox"),
    ("chrome.exe", "chrome"),
    ("msedge.exe", "edge"),
    ("brave.exe", "brave"),
    ("opera.exe", "opera"),
];

pub fn default_category(exe: &str) -> &'static str {
    let exe = exe.to_ascii_lowercase();
    let exe = exe.as_str();
    if WORK_APPS.contains(&exe) {
        WORK
    } else if SOCIAL_APPS.contains(&exe) {
        SOCIAL
    } else if VIDEO_APPS.contains(&exe) {
        VIDEO
    } else {
        OTHER
    }
}

pub fn site_category(domain: &str) -> &'static str {
    let matches = |sites: &[&str]| {
        sites
            .iter()
            .any(|site| domain == *site || domain.ends_with(&format!(".{site}")))
    };
    if matches(WORK_SITES) {
        WORK
    } else if matches(SOCIAL_SITES) {
        SOCIAL
    } else if matches(VIDEO_SITES) {
        VIDEO
    } else {
        OTHER
    }
}

/// "firefox.exe" → Some("firefox") when a browser extension can tell which site is in front.
pub fn browser_of(exe: &str) -> Option<&'static str> {
    let exe = exe.to_ascii_lowercase();
    BROWSERS
        .iter()
        .find(|(name, _)| *name == exe)
        .map(|(_, browser)| *browser)
}

/// Normalizes a domain sent by the extension ("WWW.YouTube.com." → "youtube.com").
/// Anything that does not look like a domain is refused.
pub fn clean_domain(raw: &str) -> Option<String> {
    let domain = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    let domain = domain
        .strip_prefix("www.")
        .or_else(|| domain.strip_prefix("m."))
        .unwrap_or(&domain)
        .to_string();
    let valid = !domain.is_empty()
        && domain.len() <= 253
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.starts_with('-')
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    valid.then_some(domain)
}

/// A category received from elsewhere (another PC), or "other" if unknown.
pub fn valid_or_other(category: &str) -> &'static str {
    ALL.iter().find(|known| **known == category).copied().unwrap_or(OTHER)
}

/// Clearer names for parts of Windows whose own names are cryptic.
pub fn display_name_override(exe: &str) -> Option<&'static str> {
    match exe.to_ascii_lowercase().as_str() {
        "explorer.exe" => Some("Explorateur de fichiers"),
        "applicationframehost.exe" => Some("Application Windows"),
        "searchhost.exe" | "searchapp.exe" => Some("Recherche Windows"),
        "startmenuexperiencehost.exe" | "shellexperiencehost.exe" | "shellhost.exe" => {
            Some("Menu Démarrer")
        }
        "systemsettings.exe" => Some("Paramètres"),
        "taskmgr.exe" => Some("Gestionnaire des tâches"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_app_categories_case_insensitively() {
        assert_eq!(default_category("Code.exe"), WORK);
        assert_eq!(default_category("Discord.exe"), SOCIAL);
        assert_eq!(default_category("vlc.exe"), VIDEO);
        assert_eq!(default_category("firefox.exe"), OTHER);
    }

    #[test]
    fn guesses_site_categories_with_subdomains() {
        assert_eq!(site_category("youtube.com"), VIDEO);
        assert_eq!(site_category("music.youtube.com"), VIDEO);
        assert_eq!(site_category("tiktok.com"), SOCIAL);
        assert_eq!(site_category("docs.google.com"), WORK);
        assert_eq!(site_category("google.com"), OTHER);
        // "notyoutube.com" must not pass for youtube.com
        assert_eq!(site_category("notyoutube.com"), OTHER);
    }

    #[test]
    fn cleans_domains_and_refuses_garbage() {
        assert_eq!(clean_domain("WWW.YouTube.com.").as_deref(), Some("youtube.com"));
        assert_eq!(clean_domain("m.facebook.com").as_deref(), Some("facebook.com"));
        assert_eq!(clean_domain("localhost"), None);
        assert_eq!(clean_domain("exa mple.com"), None);
        assert_eq!(clean_domain("javascript:alert(1)"), None);
        assert_eq!(clean_domain(""), None);
    }

    #[test]
    fn knows_which_browsers_report_sites() {
        assert_eq!(browser_of("Firefox.EXE"), Some("firefox"));
        assert_eq!(browser_of("chrome.exe"), Some("chrome"));
        assert_eq!(browser_of("msedge.exe"), Some("edge"));
        assert_eq!(browser_of("brave.exe"), Some("brave"));
        assert_eq!(browser_of("Opera.exe"), Some("opera")); // Opera GX too
        assert_eq!(browser_of("vivaldi.exe"), None);
    }
}
