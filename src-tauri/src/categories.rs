//! First guess of an app's category and display name, from its executable name.
//! The user will be able to change categories later.

pub const WORK: &str = "work";
pub const SOCIAL: &str = "social";
pub const VIDEO: &str = "video";
pub const OTHER: &str = "other";

/// Display order. A category's position here is its index in per-category arrays.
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

/// Index of a category in `ALL` (unknown values count as "other").
pub fn index(category: &str) -> usize {
    ALL.iter().position(|c| *c == category).unwrap_or(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_categories_case_insensitively() {
        assert_eq!(default_category("Code.exe"), WORK);
        assert_eq!(default_category("Discord.exe"), SOCIAL);
        assert_eq!(default_category("vlc.exe"), VIDEO);
        assert_eq!(default_category("firefox.exe"), OTHER);
        assert_eq!(index(SOCIAL), 1);
        assert_eq!(index("unknown"), 3);
    }
}
