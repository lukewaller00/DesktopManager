use crate::win32::to_wide_null;
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "DesktopManager";

pub fn is_startup_enabled() -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey)
            .is_err()
        {
            return false;
        }
        let res = RegQueryValueExW(hkey, PCWSTR(val.as_ptr()), None, None, None, None);
        let _ = RegCloseKey(hkey);
        res.is_ok()
    }
}

pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    let subkey = to_wide_null(RUN_SUBKEY);
    let val = to_wide_null(VALUE_NAME);
    unsafe {
        let mut hkey = Default::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| format!("Failed opening Run registry key: {}", e))?;

        let res = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed getting current exe path: {}", e))?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            let wide = to_wide_null(&cmd);
            let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val.as_ptr()), 0, REG_SZ, Some(bytes))
                .ok()
                .map_err(|e| format!("Failed setting Run registry value: {}", e))
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val.as_ptr()));
            Ok(())
        };

        let _ = RegCloseKey(hkey);
        res
    }
}
