pub mod brightness;
pub mod color_profile;
pub mod display;
pub mod foreground;
pub mod gamma;
pub mod startup;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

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
}
