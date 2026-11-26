//! Windows queries used by the tracker: which app is in front, whether the user
//! is there, and an app's name and icon. Other systems get inert stubs.

/// The application that owns the window in front.
#[derive(Debug, Clone)]
pub struct ForegroundApp {
    pub pid: u32,
    /// Full path of the executable. `None` when Windows refuses access
    /// (apps running as administrator).
    pub path: Option<String>,
    /// A hidden window can hold the focus (e.g. right after launch); the user
    /// then sees another app.
    pub visible: bool,
}

pub use imp::*;

#[cfg(windows)]
mod imp {
    use super::ForegroundApp;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
        GetObjectW, HBITMAP, ReleaseDC,
    };
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::Win32::System::Power::{
        CallNtPowerInformation, ES_DISPLAY_REQUIRED, SystemExecutionState,
    };
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
        QueryFullProcessImageNameW, TerminateProcess,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, EnumChildWindows, EnumWindows, GetForegroundWindow, GetIconInfo,
        GetWindowThreadProcessId, HICON, ICONINFO, IsWindowVisible, PostMessageW,
        SPI_GETSCREENSAVERRUNNING, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        WM_CLOSE,
    };
    use windows::core::{BOOL, PCWSTR, PWSTR};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn foreground_app() -> Option<ForegroundApp> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return None;
        }
        let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
        let mut pid = window_pid(hwnd)?;
        let mut path = process_path(pid);
        // Store apps live inside ApplicationFrameHost.exe: the real app owns a child window.
        let hosted = path
            .as_deref()
            .is_some_and(|p| p.to_ascii_lowercase().ends_with("\\applicationframehost.exe"));
        if hosted {
            if let Some(child) = hosted_app_pid(hwnd, pid) {
                pid = child;
                path = process_path(pid);
            }
        }
        Some(ForegroundApp { pid, path, visible })
    }

    fn window_pid(hwnd: HWND) -> Option<u32> {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        (pid != 0).then_some(pid)
    }

    /// Running processes: process id and executable file name.
    pub fn processes() -> Vec<(u32, String)> {
        let mut list = Vec::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return list;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                let name = &entry.szExeFile;
                let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                list.push((entry.th32ProcessID, String::from_utf16_lossy(&name[..len])));
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        list
    }

    /// Executable names of this process's parent, grandparent… (`generations` at most),
    /// lowercase: tells which browser started the bridge.
    pub fn ancestor_exes(generations: usize) -> Vec<String> {
        let mut parents = std::collections::HashMap::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return Vec::new();
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
            while more {
                let name = &entry.szExeFile;
                let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                let exe = String::from_utf16_lossy(&name[..len]).to_lowercase();
                parents.insert(entry.th32ProcessID, (entry.th32ParentProcessID, exe));
                more = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        let mut names = Vec::new();
        let mut pid = std::process::id();
        for _ in 0..generations {
            let Some((parent, _)) = parents.get(&pid) else { break };
            let Some((_, exe)) = parents.get(parent) else { break };
            names.push(exe.clone());
            pid = *parent;
        }
        names
    }

    /// Asks every visible window of a process to close, like clicking its close button.
    pub fn close_windows(pid: u32) {
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let target = lparam.0 as u32;
            let mut pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid == target && IsWindowVisible(hwnd).as_bool() {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            BOOL(1) // keep going: a process can have several windows
        }
        unsafe {
            let _ = EnumWindows(Some(visit), LPARAM(pid as isize));
        }
    }

    /// Stops a process for good. Returns false if Windows refused.
    pub fn terminate(pid: u32) -> bool {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
                return false;
            };
            let done = TerminateProcess(handle, 1).is_ok();
            let _ = CloseHandle(handle);
            done
        }
    }

    pub fn process_path(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            let result = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(handle);
            result.ok()?;
            Some(String::from_utf16_lossy(&buffer[..len as usize]))
        }
    }

    fn hosted_app_pid(hwnd: HWND, host_pid: u32) -> Option<u32> {
        struct Search {
            host: u32,
            found: u32,
        }
        unsafe extern "system" fn visit(child: HWND, lparam: LPARAM) -> BOOL {
            let search = unsafe { &mut *(lparam.0 as *mut Search) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(child, Some(&mut pid)) };
            if pid != 0 && pid != search.host {
                search.found = pid;
                return BOOL(0); // stop
            }
            BOOL(1)
        }
        let mut search = Search { host: host_pid, found: 0 };
        unsafe {
            let _ = EnumChildWindows(
                Some(hwnd),
                Some(visit),
                LPARAM(&mut search as *mut Search as isize),
            );
        }
        (search.found != 0).then_some(search.found)
    }

    /// Seconds since the last keyboard or mouse input, anywhere on the PC.
    pub fn idle_seconds() -> u64 {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        unsafe {
            if !GetLastInputInfo(&mut info).as_bool() {
                return 0;
            }
            u64::from(GetTickCount().wrapping_sub(info.dwTime) / 1000)
        }
    }

    /// True while an app keeps the screen awake (a video playing, a presentation…).
    pub fn display_required() -> bool {
        let mut state = 0u32;
        let status = unsafe {
            CallNtPowerInformation(
                SystemExecutionState,
                None,
                0,
                Some(&mut state as *mut u32 as *mut c_void),
                size_of::<u32>() as u32,
            )
        };
        status.0 >= 0 && state & ES_DISPLAY_REQUIRED.0 != 0
    }

    pub fn screensaver_running() -> bool {
        let mut running = BOOL(0);
        let result = unsafe {
            SystemParametersInfoW(
                SPI_GETSCREENSAVERRUNNING,
                0,
                Some(&mut running as *mut BOOL as *mut c_void),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        result.is_ok() && running.as_bool()
    }

    /// Human name of an executable, from its version info ("Visual Studio Code").
    pub fn file_description(path: &str) -> Option<String> {
        let path = wide(path);
        unsafe {
            let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
            if size == 0 {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, data.as_mut_ptr() as *mut c_void)
                .ok()?;
            let block = data.as_ptr() as *const c_void;
            let mut value: *mut c_void = std::ptr::null_mut();
            let mut len = 0u32;

            // Languages declared by the file, then English as a fallback.
            let mut languages: Vec<(u16, u16)> = Vec::new();
            let key = wide("\\VarFileInfo\\Translation");
            if VerQueryValueW(block, PCWSTR(key.as_ptr()), &mut value, &mut len).as_bool()
                && !value.is_null()
            {
                let pairs = std::slice::from_raw_parts(value as *const u16, (len / 2) as usize);
                languages.extend(pairs.chunks_exact(2).map(|pair| (pair[0], pair[1])));
            }
            languages.extend([(0x0409, 0x04b0), (0x0409, 0x04e4)]);

            for field in ["FileDescription", "ProductName"] {
                for (language, codepage) in &languages {
                    let key = wide(&format!(
                        "\\StringFileInfo\\{language:04x}{codepage:04x}\\{field}"
                    ));
                    if VerQueryValueW(block, PCWSTR(key.as_ptr()), &mut value, &mut len).as_bool()
                        && !value.is_null()
                        && len > 1
                    {
                        let text = std::slice::from_raw_parts(value as *const u16, len as usize);
                        let text = String::from_utf16_lossy(text);
                        // Some files report a length past the end of the text: stop at the
                        // first NUL ("Spotify\08\0FileV…" must read "Spotify").
                        let text = text.split('\0').next().unwrap_or_default().trim();
                        if !text.is_empty() {
                            return Some(text.to_string());
                        }
                    }
                }
            }
            None
        }
    }

    /// The app's icon as a square PNG, read from its executable.
    pub fn icon_png(path: &str, size: u32) -> Option<Vec<u8>> {
        let path = wide(path);
        let mut icon = HICON::default();
        unsafe {
            SHDefExtractIconW(PCWSTR(path.as_ptr()), 0, 0, Some(&mut icon), None, size)
                .ok()
                .ok()?;
        }
        if icon.0.is_null() {
            return None;
        }
        let pixels = icon_pixels(icon);
        unsafe {
            let _ = DestroyIcon(icon);
        }
        let (width, height, rgba) = pixels?;
        encode_png(width, height, &rgba)
    }

    fn icon_pixels(icon: HICON) -> Option<(u32, u32, Vec<u8>)> {
        let mut info = ICONINFO::default();
        unsafe { GetIconInfo(icon, &mut info).ok()? };
        let pixels = read_icon(&info);
        unsafe {
            if !info.hbmColor.0.is_null() {
                let _ = DeleteObject(info.hbmColor.into());
            }
            if !info.hbmMask.0.is_null() {
                let _ = DeleteObject(info.hbmMask.into());
            }
        }
        pixels
    }

    fn read_icon(info: &ICONINFO) -> Option<(u32, u32, Vec<u8>)> {
        if info.hbmColor.0.is_null() {
            return None; // monochrome icon
        }
        let mut bitmap = BITMAP::default();
        let read = unsafe {
            GetObjectW(
                info.hbmColor.into(),
                size_of::<BITMAP>() as i32,
                Some(&mut bitmap as *mut BITMAP as *mut c_void),
            )
        };
        if read == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
            return None;
        }
        let (width, height) = (bitmap.bmWidth, bitmap.bmHeight);
        let mut rgba = bitmap_bgra(info.hbmColor, width, height)?;
        // Old icons have no alpha channel: their transparency lives in the mask.
        let has_alpha = rgba.chunks_exact(4).any(|pixel| pixel[3] != 0);
        let mask = if has_alpha {
            None
        } else {
            bitmap_bgra(info.hbmMask, width, height)
        };
        for (i, pixel) in rgba.chunks_exact_mut(4).enumerate() {
            pixel.swap(0, 2); // BGRA → RGBA
            if !has_alpha {
                pixel[3] = match &mask {
                    Some(mask) if mask[i * 4] != 0 => 0,
                    _ => 255,
                };
            }
        }
        Some((width as u32, height as u32, rgba))
    }

    /// Reads a bitmap as 32-bit, top-down BGRA.
    fn bitmap_bgra(bitmap: HBITMAP, width: i32, height: i32) -> Option<Vec<u8>> {
        if bitmap.0.is_null() {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        unsafe {
            let dc = GetDC(None);
            let lines = GetDIBits(
                dc,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr() as *mut c_void),
                &mut info,
                DIB_RGB_COLORS,
            );
            ReleaseDC(None, dc);
            (lines != 0).then_some(pixels)
        }
    }

    /// A bitmap from the shell (32-bit, premultiplied alpha) as a PNG.
    pub fn bitmap_png(bitmap: HBITMAP) -> Option<Vec<u8>> {
        let mut info = BITMAP::default();
        let read = unsafe {
            GetObjectW(
                bitmap.into(),
                size_of::<BITMAP>() as i32,
                Some(&mut info as *mut BITMAP as *mut c_void),
            )
        };
        if read == 0 || info.bmWidth <= 0 || info.bmHeight == 0 {
            return None;
        }
        let (width, height) = (info.bmWidth, info.bmHeight.abs());
        let mut pixels = bitmap_bgra(bitmap, width, height)?;
        let has_alpha = pixels.chunks_exact(4).any(|pixel| pixel[3] != 0);
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2); // BGRA → RGBA
            if !has_alpha {
                pixel[3] = 255;
                continue;
            }
            let alpha = u32::from(pixel[3]);
            if alpha > 0 && alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        encode_png(width as u32, height as u32, &pixels)
    }

    pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
        writer.finish().ok()?;
        Some(out)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::ForegroundApp;

    pub fn foreground_app() -> Option<ForegroundApp> {
        None
    }
    pub fn idle_seconds() -> u64 {
        0
    }
    pub fn display_required() -> bool {
        false
    }
    pub fn screensaver_running() -> bool {
        false
    }
    pub fn file_description(_path: &str) -> Option<String> {
        None
    }
    pub fn icon_png(_path: &str, _size: u32) -> Option<Vec<u8>> {
        None
    }
    pub fn processes() -> Vec<(u32, String)> {
        Vec::new()
    }
    pub fn ancestor_exes(_generations: usize) -> Vec<String> {
        Vec::new()
    }
    pub fn process_path(_pid: u32) -> Option<String> {
        None
    }
    pub fn close_windows(_pid: u32) {}
    pub fn terminate(_pid: u32) -> bool {
        false
    }
}
