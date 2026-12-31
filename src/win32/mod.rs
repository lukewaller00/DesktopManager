pub mod brightness;
pub mod color_profile;
pub mod display;
pub mod foreground;
pub mod gamma;
pub mod startup;

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, POINT, RECT,
    WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    CreateEventW, CreateMutexW, GetCurrentProcess, OpenEventW, ResetEvent, SetEvent,
    SetProcessWorkingSetSize, WaitForSingleObject, EVENT_MODIFY_STATE,
};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, PostMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, SM_CXSCREEN,
    SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_RESTORE,
    SW_SHOW, SW_SHOWNA, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

static SAVED_WINDOW_POS: Mutex<Option<(i32, i32)>> = Mutex::new(None);
const QUIT_EVENT_NAME: &str = "Local\\DesktopManager_QuitEvent_v1";

pub struct QuitEventGuard(HANDLE);

impl QuitEventGuard {
    pub fn create() -> Option<Self> {
        let name = to_wide_null(QUIT_EVENT_NAME);
        unsafe {
            let handle = CreateEventW(None, true, false, PCWSTR(name.as_ptr())).ok()?;
            let _ = ResetEvent(handle);
            Some(Self(handle))
        }
    }

    pub fn is_signaled(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for QuitEventGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn signal_running_instance_to_quit() -> bool {
    let name = to_wide_null(QUIT_EVENT_NAME);
    let opened = unsafe { OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(name.as_ptr())).ok() };
    let Some(handle) = opened else {
        return false;
    };
    unsafe {
        let _ = SetEvent(handle);
        let _ = CloseHandle(handle);
    }

    let hwnd = find_existing_main_window();
    if hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(hwnd as *mut c_void),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }

    for _ in 0..80 {
        if SingleInstanceGuard::acquire().is_some() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    true
}

pub fn open_url_in_browser(url: &str) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    pub fn acquire() -> Option<Self> {
        let name = to_wide_null("Local\\DesktopManager_SingleInstance_v1");
        unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                None
            } else {
                Some(Self(handle))
            }
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub fn find_existing_main_window() -> isize {
    let title = to_wide_null("Desktop Manager");
    unsafe {
        FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr()))
            .map(|h| h.0 as isize)
            .unwrap_or(0)
    }
}

pub fn hide_window_to_tray(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() && rect.left > -20000 && rect.top > -20000 {
            if let Ok(mut g) = SAVED_WINDOW_POS.lock() {
                *g = Some((rect.left, rect.top));
            }
        }

        let cloak: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            &cloak as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let _ = ShowWindow(hwnd, SW_HIDE);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next_ex =
            (ex | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize)
                & !(WS_EX_APPWINDOW.0 as isize);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);
        let _ = SetWindowPos(
            hwnd,
            None,
            -32000,
            -32000,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        // Window style is switched off-screen so WS_VISIBLE stays 1 when ShowWindow(SW_SHOWNA) runs.
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        // Re-assert cloaked + toolwindow state after ShowWindow in case Windows/winit adjusted flags.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            &cloak as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

pub fn show_window_from_tray(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        let mut rect = RECT::default();
        let have_rect = GetWindowRect(hwnd, &mut rect).is_ok();
        let saved = SAVED_WINDOW_POS.lock().ok().and_then(|g| *g);
        let (x, y) = if let Some((sx, sy)) = saved {
            if sx > -20000 && sy > -20000 {
                (sx, sy)
            } else {
                center_on_primary(rect, have_rect)
            }
        } else if have_rect && rect.left > -20000 && rect.top > -20000 {
            (rect.left, rect.top)
        } else {
            center_on_primary(rect, have_rect)
        };

        let _ = ShowWindow(hwnd, SW_HIDE);
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next_ex = (ex & !(WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_NOACTIVATE.0 as isize))
            | WS_EX_APPWINDOW.0 as isize;
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_ex);
        let _ = SetWindowPos(
            hwnd,
            None,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
        );
        let cloak: u32 = 0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            &cloak as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn center_on_primary(rect: RECT, have_rect: bool) -> (i32, i32) {
    let w = if have_rect {
        (rect.right - rect.left).max(1240)
    } else {
        1240
    };
    let h = if have_rect {
        (rect.bottom - rect.top).max(820)
    } else {
        820
    };
    let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(w);
    let sh = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(h);
    (((sw - w) / 2).max(0), ((sh - h) / 2).max(0))
}

pub fn uncloak_window(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    let cloak: u32 = 0;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            &cloak as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

pub fn ensure_hidden_toolwindow(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let has_tool = (ex & WS_EX_TOOLWINDOW.0 as isize) != 0;
        let has_app = (ex & WS_EX_APPWINDOW.0 as isize) != 0;
        if !has_tool || has_app {
            hide_window_to_tray(hwnd_raw);
        }
    }
}

pub fn focus_window_by_title(title: &str) {
    let wide = to_wide_null(title);
    unsafe {
        if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) {
            if !hwnd.0.is_null() {
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

pub fn clamp_flyout_rect(
    anchor_x: i32,
    anchor_y: i32,
    width_px: i32,
    height_px: i32,
    work_left: i32,
    work_top: i32,
    work_right: i32,
    work_bottom: i32,
) -> (i32, i32) {
    const MARGIN: i32 = 12;
    let min_x = work_left + MARGIN;
    let max_x = (work_right - width_px - MARGIN).max(min_x);
    let min_y = work_top + MARGIN;
    let max_y = (work_bottom - height_px - MARGIN).max(min_y);
    let x = (anchor_x - width_px / 2).clamp(min_x, max_x);
    let y = (anchor_y - height_px - MARGIN).clamp(min_y, max_y);
    (x, y)
}

pub fn compute_flyout_position(
    anchor_x: i32,
    anchor_y: i32,
    width_px: i32,
    height_px: i32,
) -> (i32, i32) {
    unsafe {
        let hmon = MonitorFromPoint(
            POINT {
                x: anchor_x,
                y: anchor_y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let w = info.rcWork;
            return clamp_flyout_rect(
                anchor_x, anchor_y, width_px, height_px, w.left, w.top, w.right, w.bottom,
            );
        }
        let sw = GetSystemMetrics(SM_CXSCREEN).max(width_px + 24);
        let sh = GetSystemMetrics(SM_CYSCREEN).max(height_px + 72);
        clamp_flyout_rect(anchor_x, anchor_y, width_px, height_px, 0, 0, sw, sh - 48)
    }
}

pub fn primary_tray_anchor() -> (i32, i32) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            let w = info.rcWork;
            return (w.right - 24, w.bottom);
        }
        let sw = GetSystemMetrics(SM_CXSCREEN).max(200);
        let sh = GetSystemMetrics(SM_CYSCREEN).max(200);
        (sw - 24, sh - 48)
    }
}

pub fn is_window_hidden_to_tray(hwnd_raw: isize) -> bool {
    if hwnd_raw == 0 {
        return false;
    }
    let hwnd = HWND(hwnd_raw as *mut c_void);
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() && rect.left <= -20000 {
            return true;
        }
        (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW.0 as isize) != 0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LocalTimeInfo {
    pub day_of_year: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub tz_offset_seconds: i32,
}

pub fn utf16_to_string(slice: &[u16]) -> String {
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len])
}

pub fn to_wide_null(s: &str) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn day_of_year(year: u16, month: u8, day: u8) -> u16 {
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let days_before_month: [u16; 12] = if leap {
        [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335]
    } else {
        [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334]
    };
    let idx = (month.clamp(1, 12) - 1) as usize;
    days_before_month[idx] + day.max(1) as u16
}

pub fn local_time_info() -> LocalTimeInfo {
    let st = unsafe { GetLocalTime() };
    let mut tzi = TIME_ZONE_INFORMATION::default();
    let tz_id = unsafe { GetTimeZoneInformation(&mut tzi) };
    let extra_bias = match tz_id {
        1 => tzi.StandardBias, // TIME_ZONE_ID_STANDARD
        2 => tzi.DaylightBias, // TIME_ZONE_ID_DAYLIGHT
        _ => 0,
    };
    // Win32 bias satisfies UTC = local + bias (minutes), so local_minus_utc = -bias * 60.
    let tz_offset_seconds = -(tzi.Bias + extra_bias) * 60;
    LocalTimeInfo {
        day_of_year: day_of_year(st.wYear, st.wMonth as u8, st.wDay as u8),
        hour: st.wHour,
        minute: st.wMinute,
        second: st.wSecond,
        tz_offset_seconds,
    }
}

pub fn format_hms_now() -> String {
    let t = local_time_info();
    format!("{:02}:{:02}:{:02}", t.hour, t.minute, t.second)
}

pub fn unix_millis_now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn pick_icc_file_dialog() -> Option<PathBuf> {
    let filter: Vec<u16> = "ICC Color Profiles\0*.icc;*.icm\0All Files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = to_wide_null("Import ICC Color Profile");
    let mut file_buf = vec![0u16; 1024];

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok.as_bool() {
        let path_str = utf16_to_string(&file_buf);
        if !path_str.is_empty() {
            return Some(PathBuf::from(path_str));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_of_year_leap_and_common() {
        assert_eq!(day_of_year(2026, 1, 1), 1);
        assert_eq!(day_of_year(2026, 3, 20), 79);
        assert_eq!(day_of_year(2024, 3, 20), 80); // leap year
        assert_eq!(day_of_year(2024, 12, 31), 366);
        assert_eq!(day_of_year(2026, 12, 31), 365);
    }

    #[test]
    fn local_time_info_valid_bounds() {
        let info = local_time_info();
        assert!((1..=366).contains(&info.day_of_year));
        assert!(info.hour < 24 && info.minute < 60 && info.second < 60);
        assert!(info.tz_offset_seconds.abs() <= 14 * 3600);
    }

    #[test]
    fn clamp_flyout_rect_stays_inside_work_area() {
        // Bottom-right taskbar anchor on 1920x1080 (work bottom = 1032)
        let (x, y) = clamp_flyout_rect(1800, 1032, 348, 360, 0, 0, 1920, 1032);
        assert_eq!((x, y), (1560, 660));

        // Top taskbar anchor clamps below work_top + 12
        let (x2, y2) = clamp_flyout_rect(100, 20, 348, 360, 0, 48, 1920, 1080);
        assert_eq!((x2, y2), (12, 60));

        // Negative secondary monitor coordinates (left of primary)
        let (x3, y3) = clamp_flyout_rect(-180, 1032, 348, 360, -1920, 0, 0, 1032);
        assert_eq!((x3, y3), (-360, 660));
    }
}
