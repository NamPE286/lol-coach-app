use crate::models::{ItemSnapshot, LolWindowInfo};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{PhysicalPosition, PhysicalSize, Position, Size, WebviewWindow};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetWindowLongPtrW, SetWindowPos,
    GWL_EXSTYLE, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Parses LoL `Config/game.cfg` WindowMode value:
/// 0 = Fullscreen Exclusive, 1 = Windowed, 2 = Borderless
pub fn parse_game_cfg_window_mode(content: &str) -> Option<&'static str> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("WindowMode=") {
            let val = rest.trim();
            return match val {
                "0" => Some("fullscreen_exclusive"),
                "1" => Some("windowed"),
                "2" => Some("borderless"),
                _ => None,
            };
        }
    }
    None
}

fn find_game_cfg_from_exe(exe_path: &Path) -> Option<PathBuf> {
    // Typical path: ...\League of Legends\Game\League of Legends.exe -> ...\League of Legends\Config\game.cfg
    let game_dir = exe_path.parent()?;
    let root_dir = game_dir.parent().unwrap_or(game_dir);
    let candidate = root_dir.join("Config").join("game.cfg");
    if candidate.exists() {
        return Some(candidate);
    }
    let alt = game_dir.join("Config").join("game.cfg");
    if alt.exists() {
        return Some(alt);
    }
    None
}

fn read_lol_window_mode(hwnd: HWND, client_w: u32, client_h: u32) -> String {
    // 1. Try reading game.cfg from the running LoL process directory
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    if pid != 0 {
        if let Ok(proc_handle) =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        {
            let mut buf = vec![0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = unsafe {
                QueryFullProcessImageNameW(
                    proc_handle,
                    PROCESS_NAME_FORMAT(0),
                    PWSTR(buf.as_mut_ptr()),
                    &mut size,
                )
                .is_ok()
            };
            let _ = unsafe { CloseHandle(proc_handle) };
            if ok && size > 0 {
                let path_str = String::from_utf16_lossy(&buf[..size as usize]);
                if let Some(cfg_path) = find_game_cfg_from_exe(Path::new(&path_str)) {
                    if let Ok(cfg_text) = fs::read_to_string(cfg_path) {
                        if let Some(mode) = parse_game_cfg_window_mode(&cfg_text) {
                            return mode.to_string();
                        }
                    }
                }
            }
        }
    }

    // 2. Fallback common Riot install locations
    for fallback in [
        r"C:\Riot Games\League of Legends\Config\game.cfg",
        r"D:\Riot Games\League of Legends\Config\game.cfg",
    ] {
        if let Ok(cfg_text) = fs::read_to_string(fallback) {
            if let Some(mode) = parse_game_cfg_window_mode(&cfg_text) {
                return mode.to_string();
            }
        }
    }

    // 3. Heuristic comparing LoL window size vs monitor size
    unsafe {
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO::default();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let mon_w = (mi.rcMonitor.right - mi.rcMonitor.left).max(0) as u32;
            let mon_h = (mi.rcMonitor.bottom - mi.rcMonitor.top).max(0) as u32;
            if mon_w > 0 && client_w >= mon_w && client_h >= mon_h {
                return "borderless".to_string();
            }
            return "windowed".to_string();
        }
    }

    "unknown".to_string()
}

pub fn is_lol_foreground() -> bool {
    unsafe {
        let class_w = to_wide_null("RiotWindowClass");
        let mut hwnd = FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR::null()).unwrap_or_default();
        if hwnd.0.is_null() {
            let title_w = to_wide_null("League of Legends (TM) Client");
            hwnd = FindWindowW(PCWSTR::null(), PCWSTR(title_w.as_ptr())).unwrap_or_default();
        }
        if hwnd.0.is_null() {
            return false;
        }
        GetForegroundWindow() == hwnd
    }
}

pub fn detect_lol_window() -> LolWindowInfo {
    unsafe {
        let class_w = to_wide_null("RiotWindowClass");
        let mut hwnd = FindWindowW(PCWSTR(class_w.as_ptr()), PCWSTR::null()).unwrap_or_default();
        if hwnd.0.is_null() {
            let title_w = to_wide_null("League of Legends (TM) Client");
            hwnd = FindWindowW(PCWSTR::null(), PCWSTR(title_w.as_ptr())).unwrap_or_default();
        }

        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
            return LolWindowInfo {
                found: false,
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                window_mode: "unknown".to_string(),
                is_minimized: false,
            };
        }

        let is_minimized = IsIconic(hwnd).as_bool();
        let mut client_rect = RECT::default();
        let mut pt = POINT { x: 0, y: 0 };
        let (x, y, width, height) = if GetClientRect(hwnd, &mut client_rect).is_ok()
            && ClientToScreen(hwnd, &mut pt).as_bool()
            && client_rect.right > 0
            && client_rect.bottom > 0
        {
            (
                pt.x,
                pt.y,
                client_rect.right as u32,
                client_rect.bottom as u32,
            )
        } else {
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            (
                wr.left,
                wr.top,
                (wr.right - wr.left).max(0) as u32,
                (wr.bottom - wr.top).max(0) as u32,
            )
        };

        let window_mode = read_lol_window_mode(hwnd, width, height);

        LolWindowInfo {
            found: true,
            x,
            y,
            width,
            height,
            window_mode,
            is_minimized,
        }
    }
}

/// Computes a TAB-safe left-gutter overlay rect inside the LoL window.
/// LoL scales its centered TAB scoreboard proportionally to screen height (~1.04 * lh wide),
/// so placing the overlay strictly left of `(lw - 1.04 * lh) / 2` guarantees zero overlap
/// with the TAB scoreboard while fitting both Build Path (6 major items) and Top 3 Quests.
pub fn compute_overlay_rect(lol: &LolWindowInfo) -> (i32, i32, u32, u32) {
    let lw = lol.width.max(1024) as f64;
    let lh = lol.height.max(600) as f64;
    let pad_x = (lw * 0.008).round().clamp(8.0, 20.0);
    let tab_width_est = lh * 1.04;
    let left_gutter = ((lw - tab_width_est) / 2.0).max(0.0);
    let gap_before_tab = 12.0;
    let w = (left_gutter - pad_x - gap_before_tab)
        .clamp(240.0, 430.0)
        .round() as u32;
    let h = (lh * 0.56).round().clamp(380.0, 600.0) as u32;
    let x = lol.x + pad_x as i32;
    let y = lol.y + (lh * 0.13).round() as i32;
    (x, y, w, h)
}

pub fn apply_overlay_win32_style(overlay: &WebviewWindow, locked: bool, show: bool) {
    let _ = overlay.set_ignore_cursor_events(locked);
    let _ = overlay.set_always_on_top(true);

    if let Ok(raw_hwnd) = overlay.hwnd() {
        let hwnd = HWND(raw_hwnd.0 as _);
        unsafe {
            let prev_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let mut next_ex = prev_ex | (WS_EX_TOOLWINDOW.0 as isize);
            if locked {
                next_ex |= (WS_EX_TRANSPARENT.0 as isize) | (WS_EX_NOACTIVATE.0 as isize);
            } else {
                // Allow native drag & click interaction in Move Mode
                next_ex &= !((WS_EX_TRANSPARENT.0 as isize) | (WS_EX_NOACTIVATE.0 as isize));
            }
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);

            let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            if show {
                flags |= SWP_SHOWWINDOW;
            }
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
    }

    if show {
        let _ = overlay.show();
        if let Ok(raw_hwnd) = overlay.hwnd() {
            let hwnd = HWND(raw_hwnd.0 as _);
            unsafe {
                let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
                if locked {
                    flags |= SWP_NOACTIVATE;
                }
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
            }
        }
    }
}

pub fn position_overlay_for_lol(
    overlay: &WebviewWindow,
    lol: &LolWindowInfo,
    locked: bool,
    custom_pos_set: bool,
    show: bool,
) {
    if locked
        && !custom_pos_set
        && lol.found
        && !lol.is_minimized
        && lol.width >= 640
        && lol.height >= 480
    {
        let (x, y, w, h) = compute_overlay_rect(lol);
        let _ = overlay.set_size(Size::Physical(PhysicalSize::new(w, h)));
        let _ = overlay.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
    apply_overlay_win32_style(overlay, locked, show);
}

/// Parses `locale:` from Riot YAML files while ignoring `default_locale:` and `available_locales:`.
pub fn parse_riot_locale_yaml(content: &str) -> Option<&'static str> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("locale:") {
            let clean = rest
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_lowercase();
            if clean.starts_with("vi") {
                return Some("vi");
            }
            if clean.starts_with("en") {
                return Some("en");
            }
        }
    }
    None
}

pub fn extract_install_path_from_product_settings(content: &str) -> Option<PathBuf> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("product_install_full_path:") {
            let clean = rest.trim().trim_matches('"').trim_matches('\'').trim();
            if !clean.is_empty() {
                return Some(PathBuf::from(clean));
            }
        }
    }
    None
}

pub fn detect_language_from_items(items: &[ItemSnapshot]) -> Option<&'static str> {
    if items.is_empty() {
        return None;
    }
    if items
        .iter()
        .any(|it| it.name.chars().any(|c| !c.is_ascii()))
    {
        return Some("vi");
    }
    if items.iter().any(|it| it.name.len() >= 4 && it.name.is_ascii()) {
        return Some("en");
    }
    None
}

pub fn detect_lol_game_language() -> String {
    let product_settings_path =
        r"C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml";
    if let Ok(ps_content) = fs::read_to_string(product_settings_path) {
        if let Some(install_dir) = extract_install_path_from_product_settings(&ps_content) {
            let client_cfg = install_dir.join("Config").join("LeagueClientSettings.yaml");
            if let Ok(cfg_text) = fs::read_to_string(client_cfg) {
                if let Some(lang) = parse_riot_locale_yaml(&cfg_text) {
                    return lang.to_string();
                }
            }
        }
        if let Some(lang) = parse_riot_locale_yaml(&ps_content) {
            return lang.to_string();
        }
    }

    for fallback in [
        r"C:\Riot Games\League of Legends\Config\LeagueClientSettings.yaml",
        r"D:\Riot Games\League of Legends\Config\LeagueClientSettings.yaml",
    ] {
        if let Ok(cfg_text) = fs::read_to_string(fallback) {
            if let Some(lang) = parse_riot_locale_yaml(&cfg_text) {
                return lang.to_string();
            }
        }
    }

    "en".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_game_cfg_window_mode() {
        let cfg0 = "[General]\nWidth=1920\nHeight=1080\nWindowMode=0\n";
        assert_eq!(
            parse_game_cfg_window_mode(cfg0),
            Some("fullscreen_exclusive")
        );

        let cfg1 = "[General]\nWindowMode=1\n";
        assert_eq!(parse_game_cfg_window_mode(cfg1), Some("windowed"));

        let cfg2 = "[General]\nWindowMode=2\n";
        assert_eq!(parse_game_cfg_window_mode(cfg2), Some("borderless"));
    }

    #[test]
    fn test_compute_overlay_rect_1080p_and_1440p_and_offset() {
        let win_1080 = LolWindowInfo {
            found: true,
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            window_mode: "borderless".into(),
            is_minimized: false,
        };
        let (x1, y1, w1, h1) = compute_overlay_rect(&win_1080);
        assert_eq!((x1, y1, w1, h1), (15, 140, 371, 600));
        assert!(x1 + w1 as i32 <= 398);

        let win_1440_second_mon = LolWindowInfo {
            found: true,
            x: 1920,
            y: 120,
            width: 2560,
            height: 1440,
            window_mode: "windowed".into(),
            is_minimized: false,
        };
        let (x2, y2, w2, h2) = compute_overlay_rect(&win_1440_second_mon);
        assert_eq!((x2, y2, w2, h2), (1940, 307, 430, 600));
        assert!((x2 - 1920) + w2 as i32 <= 531);

        let win_720 = LolWindowInfo {
            found: true,
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
            window_mode: "windowed".into(),
            is_minimized: false,
        };
        let (x3, y3, w3, h3) = compute_overlay_rect(&win_720);
        assert_eq!((x3, y3, w3, h3), (10, 94, 244, 403));
        assert!(x3 + w3 as i32 <= 265);

        let win_1200 = LolWindowInfo {
            found: true,
            x: 0,
            y: 0,
            width: 1920,
            height: 1200,
            window_mode: "borderless".into(),
            is_minimized: false,
        };
        let (x4, y4, w4, h4) = compute_overlay_rect(&win_1200);
        assert_eq!((x4, y4, w4, h4), (15, 156, 309, 600));
        assert!(x4 + w4 as i32 <= 336);
    }

    #[test]
    fn test_parse_riot_locale_yaml_ignores_default_locale() {
        let yaml = r#"
locale_data:
    available_locales:
    - "vi_VN"
    default_locale: "vi_VN"
product_install_full_path: "D:/Riot Games/League of Legends"
settings:
    locale: "en_US"
"#;
        assert_eq!(parse_riot_locale_yaml(yaml), Some("en"));
        assert_eq!(
            extract_install_path_from_product_settings(yaml),
            Some(PathBuf::from("D:/Riot Games/League of Legends"))
        );
    }

    #[test]
    fn test_detect_language_from_items() {
        let vi_items = vec![ItemSnapshot {
            id: 1055,
            name: "Kiếm Doran".into(),
        }];
        assert_eq!(detect_language_from_items(&vi_items), Some("vi"));

        let en_items = vec![ItemSnapshot {
            id: 6631,
            name: "Stridebreaker".into(),
        }];
        assert_eq!(detect_language_from_items(&en_items), Some("en"));
    }
}
