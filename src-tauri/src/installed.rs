//! Programs installed on the PC, as the Start menu lists them (desktop programs and
//! Microsoft Store apps), so the user can block one before ever opening it.
//! Building the list takes a second or two (icons): it is cached and refreshed in the
//! background.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct InstalledApp {
    /// Stable identity (see `identity::app_key`).
    pub key: String,
    /// Full path of the program.
    pub path: String,
    pub name: String,
    /// PNG icon, as the Start menu shows it.
    pub icon: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Cache {
    apps: Vec<InstalledApp>,
    built: Option<Instant>,
    building: bool,
}

pub type SharedCache = Arc<Mutex<Cache>>;

/// The list is rebuilt when older than this (programs installed in the meantime).
const MAX_AGE: Duration = Duration::from_secs(10 * 60);

/// Starts building the list in the background when it is missing or old.
pub fn refresh(cache: &SharedCache) {
    let Ok(mut state) = cache.lock() else {
        return;
    };
    let fresh = state.built.is_some_and(|built| built.elapsed() < MAX_AGE);
    if fresh || state.building {
        return;
    }
    state.building = true;
    let cache = Arc::clone(cache);
    std::thread::spawn(move || {
        let apps = scan();
        if let Ok(mut state) = cache.lock() {
            state.apps = apps;
            state.built = Some(Instant::now());
            state.building = false;
        }
    });
}

/// The current list, waiting up to `timeout` for the very first one.
pub fn list(cache: &SharedCache, timeout: Duration) -> Vec<InstalledApp> {
    refresh(cache);
    let start = Instant::now();
    loop {
        match cache.lock() {
            Ok(state) if state.built.is_some() || start.elapsed() >= timeout => {
                return state.apps.clone();
            }
            Ok(_) => {}
            Err(_) => return Vec::new(),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub use imp::scan;

#[cfg(windows)]
mod imp {
    use super::InstalledApp;
    use crate::identity;
    use std::collections::HashSet;
    use std::ffi::c_void;
    use std::path::Path;
    use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
    use windows::Win32::Graphics::Gdi::DeleteObject;
    use windows::Win32::Storage::EnhancedStorage::{
        PKEY_AppUserModel_ID, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath,
    };
    use windows::Win32::Storage::Packaging::Appx::{
        GetPackagePathByFullName, GetPackagesByPackageFamily,
    };
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx,
    };
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
        IShellItemImageFactory, KF_FLAG_DEFAULT, SHGetKnownFolderItem, SIGDN_NORMALDISPLAY,
        SIIGBF, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    };
    use windows::core::{HSTRING, Interface, PWSTR};

    const ICON_SIZE: i32 = 64;

    /// Reads the Start menu's "All apps" list.
    pub fn scan() -> Vec<InstalledApp> {
        // Shell objects want a single-threaded COM apartment: use a thread of our own.
        std::thread::spawn(scan_on_this_thread)
            .join()
            .unwrap_or_default()
    }

    fn scan_on_this_thread() -> Vec<InstalledApp> {
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let apps = read_apps_folder().unwrap_or_default();
        if initialized {
            unsafe { CoUninitialize() };
        }
        apps
    }

    fn read_apps_folder() -> windows::core::Result<Vec<InstalledApp>> {
        let folder: IShellItem =
            unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)? };
        let items: IEnumShellItems =
            unsafe { folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)? };
        let mut apps = Vec::new();
        let mut seen = HashSet::new();
        loop {
            let mut batch = [None];
            let mut fetched = 0u32;
            unsafe { items.Next(&mut batch, Some(&mut fetched))? };
            if fetched == 0 {
                break;
            }
            let Some(item) = batch[0].take() else { break };
            if let Some(app) = read_item(&item) {
                if seen.insert(app.key.clone()) {
                    apps.push(app);
                }
            }
        }
        Ok(apps)
    }

    fn read_item(item: &IShellItem) -> Option<InstalledApp> {
        let name = text(unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }.ok()?)?;
        let details: IShellItem2 = item.cast().ok()?;
        let property = |key: &PROPERTYKEY| unsafe { details.GetString(key) }.ok().and_then(text);
        let path = match property(&PKEY_Link_TargetParsingPath) {
            Some(target) if target.to_lowercase().ends_with(".exe") => {
                let args = property(&PKEY_Link_Arguments).unwrap_or_default();
                squirrel_program(&target, &args).unwrap_or(target)
            }
            Some(_) => return None, // a document, a folder or a web link
            None => store_program(&property(&PKEY_AppUserModel_ID)?)?,
        };
        if !worth_listing(&name, &path) {
            return None;
        }
        let icon = shell_icon(item).or_else(|| crate::platform::icon_png(&path, ICON_SIZE as u32));
        Some(InstalledApp {
            key: identity::app_key(&path),
            path,
            name,
            icon,
        })
    }

    /// Takes a string allocated by the shell, and frees it.
    fn text(value: PWSTR) -> Option<String> {
        if value.is_null() {
            return None;
        }
        let text = unsafe { value.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(value.0 as *const c_void)) };
        text.map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    }

    /// Leaves out uninstallers, Windows' own programs, removed programs and this app.
    fn worth_listing(name: &str, path: &str) -> bool {
        let name = name.to_lowercase();
        let lower = path.to_lowercase();
        let file = lower.rsplit('\\').next().unwrap_or("");
        let removed = !lower.contains("\\windowsapps\\") && !Path::new(path).exists();
        !(removed
            || lower.starts_with("c:\\windows\\")
            || file.starts_with("unins")
            || file.contains("uninstall")
            || name.contains("uninstall")
            || name.contains("désinstall")
            || name.contains("desinstall")
            || crate::blocking::OWN_PROGRAMS.contains(&file))
    }

    /// Squirrel apps (Discord, Slack…) start through `Update.exe --processStart Discord.exe`:
    /// the real program sits in the newest `app-x.y.z` folder next to Update.exe.
    fn squirrel_program(target: &str, args: &str) -> Option<String> {
        let target = Path::new(target);
        if !target
            .file_name()?
            .to_string_lossy()
            .eq_ignore_ascii_case("update.exe")
        {
            return None;
        }
        let mut words = args.split_whitespace();
        let program = loop {
            if words.next()?.eq_ignore_ascii_case("--processStart") {
                break words.next()?.trim_matches('"').to_string();
            }
        };
        let newest = std::fs::read_dir(target.parent()?)
            .ok()?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|dir| {
                dir.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("app-"))
                    && dir.join(&program).exists()
            })
            .max_by_key(|dir| version_numbers(dir))?;
        Some(newest.join(&program).to_string_lossy().into_owned())
    }

    fn version_numbers(dir: &Path) -> Vec<u32> {
        dir.file_name()
            .map(|name| {
                name.to_string_lossy()
                    .trim_start_matches("app-")
                    .split('.')
                    .filter_map(|part| part.parse().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Microsoft Store app "Family!AppId": the package folder, then the program its
    /// manifest declares for that app.
    fn store_program(aumid: &str) -> Option<String> {
        let (family, app_id) = aumid.split_once('!')?;
        let root = package_root(family)?;
        let manifest = std::fs::read_to_string(Path::new(&root).join("AppxManifest.xml")).ok()?;
        let executable = manifest_executable(&manifest, app_id)?;
        Some(Path::new(&root).join(executable).to_string_lossy().into_owned())
    }

    fn package_root(family: &str) -> Option<String> {
        let family = HSTRING::from(family);
        let (mut count, mut length) = (0u32, 0u32);
        unsafe {
            let _ = GetPackagesByPackageFamily(&family, &mut count, None, &mut length, None);
        }
        if count == 0 {
            return None;
        }
        let mut names = vec![PWSTR::null(); count as usize];
        let mut buffer = vec![0u16; length as usize];
        let status = unsafe {
            GetPackagesByPackageFamily(
                &family,
                &mut count,
                Some(names.as_mut_ptr()),
                &mut length,
                Some(PWSTR(buffer.as_mut_ptr())),
            )
        };
        if status.0 != 0 || count == 0 {
            return None;
        }
        // Usually one version per user; the newest comes last.
        let full_name = HSTRING::from(unsafe { names[count as usize - 1].to_string() }.ok()?);
        let mut path_length = 0u32;
        unsafe {
            let _ = GetPackagePathByFullName(&full_name, &mut path_length, None);
        }
        let mut path = vec![0u16; path_length as usize];
        let status = unsafe {
            GetPackagePathByFullName(&full_name, &mut path_length, Some(PWSTR(path.as_mut_ptr())))
        };
        if status.0 != 0 {
            return None;
        }
        let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
        Some(String::from_utf16_lossy(&path[..end]))
    }

    /// The `Executable` of `<Application Id="app_id" …>` in an AppxManifest.xml.
    pub(super) fn manifest_executable(manifest: &str, app_id: &str) -> Option<String> {
        let mut rest = manifest;
        while let Some(at) = rest.find("<Application") {
            rest = &rest[at + "<Application".len()..];
            // "<Applications>" is the list, not an app.
            if !rest.starts_with(|c: char| c.is_whitespace()) {
                continue;
            }
            let tag = rest.split('>').next().unwrap_or("");
            if attribute(tag, "Id").as_deref() == Some(app_id) {
                return attribute(tag, "Executable")
                    .filter(|exe| exe.to_lowercase().ends_with(".exe") && !exe.contains('$'));
            }
        }
        None
    }

    fn attribute(tag: &str, name: &str) -> Option<String> {
        let needle = format!("{name}=\"");
        let mut from = 0;
        while let Some(found) = tag[from..].find(&needle) {
            let at = from + found;
            if at == 0 || tag[..at].ends_with(|c: char| c.is_whitespace()) {
                return tag[at + needle.len()..].split('"').next().map(str::to_string);
            }
            from = at + needle.len();
        }
        None
    }

    /// The icon the Start menu shows, Store apps included.
    fn shell_icon(item: &IShellItem) -> Option<Vec<u8>> {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let flags = SIIGBF(SIIGBF_ICONONLY.0 | SIIGBF_BIGGERSIZEOK.0);
        let size = SIZE {
            cx: ICON_SIZE,
            cy: ICON_SIZE,
        };
        let bitmap = unsafe { factory.GetImage(size, flags) }.ok()?;
        let png = crate::platform::bitmap_png(bitmap);
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
        png
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn finds_the_program_of_a_store_app() {
            let manifest = r#"<Package><Applications>
                <Application Id="Other" Executable="other.exe"/>
                <Application
                    Id="App" Executable="app\Claude.exe" EntryPoint="Windows.FullTrustApplication">
                </Application></Applications></Package>"#;
            assert_eq!(manifest_executable(manifest, "App").as_deref(), Some("app\\Claude.exe"));
            assert_eq!(manifest_executable(manifest, "Missing"), None);
        }

        #[test]
        fn leaves_out_uninstallers_and_windows() {
            assert!(!worth_listing("Désinstaller Truc", "C:\\Program Files\\Truc\\unins000.exe"));
            assert!(!worth_listing("Paramètres", "C:\\Windows\\ImmersiveControlPanel\\SystemSettings.exe"));
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::InstalledApp;

    pub fn scan() -> Vec<InstalledApp> {
        Vec::new()
    }
}
