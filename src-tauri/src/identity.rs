//! A stable identity for a program, and what counts as "the same app" when blocking.
//!
//! The identity is the lowercase path with the folders that change at every update
//! replaced by "*", so an app's history and block rule survive its updates. A Microsoft
//! Store app is identified by its whole package: every program inside is the same app.
//!
//! ```text
//! c:\users\me\appdata\local\discord\app-1.0.9213\discord.exe
//!   → c:\users\me\appdata\local\discord\*\discord.exe
//! c:\program files\windowsapps\spotifyab.spotifymusic_1.272.493.0_x64__zpdnekdrzrea0\spotify.exe
//!   → c:\program files\windowsapps\spotifyab.spotifymusic_*
//! ```

pub fn app_key(path: &str) -> String {
    let lower = path.to_lowercase();
    let mut segments = Vec::new();
    for segment in lower.split('\\') {
        match stable_segment(segment) {
            Segment::Package(stable) => {
                segments.push(stable);
                break; // everything inside a Store package is the same app
            }
            Segment::Plain(stable) => segments.push(stable),
        }
    }
    segments.join("\\")
}

/// Does a running program belong to a blocked app? The same program, the same Store
/// package, or another program of the same installation folder (a launcher and the
/// program it starts, an app's helpers). Folders are only shared inside Program Files
/// and AppData, where each app has its own; Windows' own folders never match.
pub fn same_app(blocked: &str, running: &str) -> bool {
    if blocked == running {
        return true;
    }
    if is_package(blocked) || is_package(running) || running.starts_with("c:\\windows\\") {
        return false;
    }
    let (Some(folder), Some(other)) = (parent(blocked), parent(running)) else {
        return false;
    };
    folder == other && is_installation_folder(folder)
}

fn is_package(key: &str) -> bool {
    key.rsplit('\\').next().is_some_and(|last| last.ends_with("_*"))
}

fn parent(key: &str) -> Option<&str> {
    key.rsplit_once('\\').map(|(folder, _)| folder)
}

/// A folder that belongs to one app: below Program Files or AppData, but not one of the
/// folders many apps share ("…\appdata\local", "…\appdata\local\programs", temporary files).
fn is_installation_folder(folder: &str) -> bool {
    if let Some((_, rest)) = folder.split_once("\\appdata\\") {
        let parts: Vec<&str> = rest.split('\\').collect();
        return !matches!(parts.as_slice(), [_] | [_, "programs"] | [_, "temp", ..]);
    }
    folder.contains("\\program files\\") || folder.contains("\\program files (x86)\\")
}

enum Segment {
    Plain(String),
    /// A Microsoft Store package folder.
    Package(String),
}

fn stable_segment(segment: &str) -> Segment {
    // Squirrel installs (Discord, Slack…): app-1.0.9213
    if segment.strip_prefix("app-").is_some_and(is_version) {
        return Segment::Plain("*".to_string());
    }
    // A bare version folder: 131.0.6778.86
    if is_version(segment) {
        return Segment::Plain("*".to_string());
    }
    // Microsoft Store packages: name_1.2.3.0_x64__publisherid
    if segment.contains("__") {
        if let Some((name, rest)) = segment.split_once('_') {
            if rest.split('_').next().is_some_and(is_version) {
                return Segment::Package(format!("{name}_*"));
            }
        }
    }
    Segment::Plain(segment.to_string())
}

/// "1.0.9213" or "131.0.6778.86": at least two dot-separated numbers.
fn is_version(text: &str) -> bool {
    let mut parts = 0;
    for part in text.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        parts += 1;
    }
    parts >= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_folders_are_replaced() {
        assert_eq!(
            app_key("C:\\Users\\Me\\AppData\\Local\\Discord\\app-1.0.9213\\Discord.exe"),
            "c:\\users\\me\\appdata\\local\\discord\\*\\discord.exe"
        );
        assert_eq!(
            app_key("C:\\Program Files\\Google\\Chrome\\Application\\131.0.6778.86\\elevation_service.exe"),
            "c:\\program files\\google\\chrome\\application\\*\\elevation_service.exe"
        );
    }

    #[test]
    fn store_apps_are_identified_by_their_package() {
        let package = "c:\\program files\\windowsapps\\spotifyab.spotifymusic_*";
        assert_eq!(
            app_key("C:\\Program Files\\WindowsApps\\SpotifyAB.SpotifyMusic_1.272.493.0_x64__zpdnekdrzrea0\\Spotify.exe"),
            package
        );
        assert_eq!(
            app_key("C:\\Program Files\\WindowsApps\\SpotifyAB.SpotifyMusic_1.272.493.0_x64__zpdnekdrzrea0\\SpotifyMigrator.exe"),
            package
        );
    }

    #[test]
    fn ordinary_paths_only_change_case() {
        assert_eq!(app_key("C:\\Program Files\\Mozilla Firefox\\firefox.exe"), "c:\\program files\\mozilla firefox\\firefox.exe");
        assert_eq!(app_key("D:\\Games\\v2\\game_1.exe"), "d:\\games\\v2\\game_1.exe");
        assert_eq!(app_key("protected"), "protected");
    }

    #[test]
    fn a_launcher_and_its_program_are_the_same_app() {
        let launcher = "c:\\program files\\blender foundation\\blender 5.3\\blender-launcher.exe";
        assert!(same_app(launcher, "c:\\program files\\blender foundation\\blender 5.3\\blender.exe"));
        assert!(!same_app(launcher, "c:\\program files\\blender foundation\\blender 4.2\\blender.exe"));
        // Portable programs elsewhere (Downloads…) only match themselves.
        assert!(!same_app("d:\\downloads\\tool.exe", "d:\\downloads\\setup.exe"));
        // Folders shared by many apps don't make them one.
        let local = "c:\\users\\me\\appdata\\local";
        assert!(same_app(&format!("{local}\\programs\\canva\\canva.exe"), &format!("{local}\\programs\\canva\\helper.exe")));
        assert!(!same_app(&format!("{local}\\programs\\a.exe"), &format!("{local}\\programs\\b.exe")));
        assert!(!same_app(&format!("{local}\\a.exe"), &format!("{local}\\b.exe")));
        assert!(!same_app(&format!("{local}\\temp\\x\\setup.exe"), &format!("{local}\\temp\\x\\other.exe")));
        assert!(!same_app("c:\\program files\\a.exe", "c:\\program files\\b.exe"));
        // Store packages match exactly (every program inside has the package key).
        let package = "c:\\program files\\windowsapps\\spotifyab.spotifymusic_*";
        assert!(same_app(package, package));
        assert!(!same_app(package, "c:\\program files\\windowsapps\\other_*"));
        assert!(!same_app("protected", "c:\\program files\\x\\y.exe"));
    }
}
