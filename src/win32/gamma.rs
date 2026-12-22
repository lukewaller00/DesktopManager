use crate::win32::to_wide_null;
use std::collections::HashMap;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    REG_VALUE_TYPE,
};
use windows::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};

#[repr(C)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GammaRamp {
    pub red: [u16; 256],
    pub green: [u16; 256],
    pub blue: [u16; 256],
}

impl GammaRamp {
    pub fn identity() -> Self {
        let mut arr = [0u16; 256];
        for (i, v) in arr.iter_mut().enumerate() {
            *v = (i as u32 * 257) as u16;
        }
        Self {
            red: arr,
            green: arr,
            blue: arr,
        }
    }

    pub fn lerp(&self, other: &Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mut out = self.clone();
        for i in 0..256 {
            out.red[i] = lerp_u16(self.red[i], other.red[i], t);
            out.green[i] = lerp_u16(self.green[i], other.green[i], t);
            out.blue[i] = lerp_u16(self.blue[i], other.blue[i], t);
        }
        out
    }
}

fn lerp_u16(a: u16, b: u16, t: f32) -> u16 {
    let val = (a as f32) + ((b as f32) - (a as f32)) * t;
    val.round().clamp(0.0, 65535.0) as u16
}

#[derive(Default)]
pub struct GammaManager {
    baselines: HashMap<String, GammaRamp>,
    pub extended_range_limited: bool,
    pub extended_range_registry_enabled: bool,
}

impl GammaManager {
    pub fn new() -> Self {
        Self {
            baselines: HashMap::new(),
            extended_range_limited: false,
            extended_range_registry_enabled: check_gdi_icm_gamma_range(),
        }
    }

    pub fn get_or_capture_baseline(&mut self, device_name: &str) -> GammaRamp {
        if let Some(ramp) = self.baselines.get(device_name) {
            return ramp.clone();
        }
        let ramp = read_device_gamma_ramp(device_name).unwrap_or_else(GammaRamp::identity);
        self.baselines.insert(device_name.to_string(), ramp.clone());
        ramp
    }

    pub fn apply_ramp(&mut self, device_name: &str, ramp: &GammaRamp) -> Result<(), String> {
        let baseline = self.get_or_capture_baseline(device_name);
        if try_set_gamma_ramp(device_name, ramp) {
            return Ok(());
        }

        // Windows restricts steep gamma deviations unless GdiIcmGammaRange=256 is set.
        // Binary search the closest accepted blend toward baseline so extreme warmth/Darkroom still degrades gracefully.
        self.extended_range_limited = true;
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        let mut best_ramp = baseline.clone();
        let mut found = false;

        for _ in 0..8 {
            let mid = 0.5 * (lo + hi);
            let candidate = baseline.lerp(ramp, mid);
            if try_set_gamma_ramp(device_name, &candidate) {
                best_ramp = candidate;
                found = true;
                lo = mid;
            } else {
                hi = mid;
            }
        }

        if found {
            let _ = try_set_gamma_ramp(device_name, &best_ramp);
            Ok(())
        } else {
            Err(format!("SetDeviceGammaRamp rejected ramp on {}", device_name))
        }
    }

    pub fn restore_all(&self) {
        for (dev, baseline) in &self.baselines {
            let _ = try_set_gamma_ramp(dev, baseline);
        }
    }
}

pub fn read_device_gamma_ramp(device_name: &str) -> Option<GammaRamp> {
    let driver = to_wide_null("DISPLAY");
    let dev = to_wide_null(device_name);
    let hdc = unsafe {
        CreateDCW(
            PCWSTR(driver.as_ptr()),
            PCWSTR(dev.as_ptr()),
            PCWSTR::null(),
            None,
        )
    };
    if hdc.is_invalid() {
        return None;
    }
    let mut ramp = GammaRamp::identity();
    let ok = unsafe { GetDeviceGammaRamp(hdc, &mut ramp as *mut GammaRamp as *mut _) };
    unsafe {
        let _ = DeleteDC(hdc);
    }
    if ok.as_bool() {
        Some(ramp)
    } else {
        None
    }
}

fn try_set_gamma_ramp(device_name: &str, ramp: &GammaRamp) -> bool {
    let driver = to_wide_null("DISPLAY");
    let dev = to_wide_null(device_name);
    let hdc = unsafe {
        CreateDCW(
            PCWSTR(driver.as_ptr()),
            PCWSTR(dev.as_ptr()),
            PCWSTR::null(),
            None,
        )
    };
    if hdc.is_invalid() {
        return false;
    }
    let ok = unsafe { SetDeviceGammaRamp(hdc, ramp as *const GammaRamp as *const _) };
    unsafe {
        let _ = DeleteDC(hdc);
    }
    ok.as_bool()
}

pub fn check_gdi_icm_gamma_range() -> bool {
    let subkey = to_wide_null(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM");
    let val_name = to_wide_null("GdiIcmGammaRange");
    unsafe {
        let mut hkey = Default::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut data = 0u32;
        let mut data_len = std::mem::size_of::<u32>() as u32;
        let mut reg_type = REG_VALUE_TYPE::default();
        let res = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(&mut data as *mut u32 as *mut u8),
            Some(&mut data_len),
        );
        let _ = RegCloseKey(hkey);
        res.is_ok() && reg_type == REG_DWORD && data >= 256
    }
}
