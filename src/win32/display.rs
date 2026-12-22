use crate::config::{DisplayMode, Orientation};
use crate::win32::{to_wide_null, utf16_to_string};
use std::collections::{BTreeSet, HashMap};
use windows::core::PCWSTR;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
    DISPLAYCONFIG_SOURCE_DEVICE_NAME, DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{BOOL, POINTL, WIN32_ERROR};
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsExW, CDS_NORESET,
    CDS_SET_PRIMARY, CDS_TYPE, CDS_UPDATEREGISTRY, DEVMODEW, DEVMODE_DISPLAY_ORIENTATION,
    DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE,
    DISP_CHANGE, DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, DM_DISPLAYORIENTATION, DM_PELSHEIGHT,
    DM_PELSWIDTH, DM_POSITION, ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_FLAGS,
    ENUM_DISPLAY_SETTINGS_MODE,
};

#[derive(Debug, Clone)]
pub struct MonitorInfo {
    pub index: usize,
    pub device_name: String,        // e.g. \\.\DISPLAY1
    pub monitor_device_name: String, // e.g. \\.\DISPLAY1\Monitor0
    pub friendly_name: String,      // EDID friendly name or fallback
    pub adapter_name: String,       // GPU name
    pub device_key: String,         // Registry DeviceKey for WCS
    pub monitor_id: String,         // Hardware ID
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub orientation: Orientation,
    pub is_primary: bool,
    pub supported_modes: Vec<DisplayMode>,
}

#[derive(Debug, Clone)]
pub struct MonitorChange {
    pub device_name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub orientation: Orientation,
    pub is_primary: bool,
}

#[derive(Debug, Clone)]
pub struct DisplaySnapshot {
    pub changes: Vec<MonitorChange>,
}

impl DisplaySnapshot {
    pub fn from_monitors(monitors: &[MonitorInfo]) -> Self {
        Self {
            changes: monitors
                .iter()
                .map(|m| MonitorChange {
                    device_name: m.device_name.clone(),
                    x: m.x,
                    y: m.y,
                    width: m.width,
                    height: m.height,
                    refresh_rate: m.refresh_rate,
                    orientation: m.orientation,
                    is_primary: m.is_primary,
                })
                .collect(),
        }
    }
}

fn query_edid_friendly_names() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut num_paths = 0u32;
    let mut num_modes = 0u32;
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut num_paths, &mut num_modes)
            != WIN32_ERROR(0)
        {
            return map;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); num_paths as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); num_modes as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut num_paths,
            paths.as_mut_ptr(),
            &mut num_modes,
            modes.as_mut_ptr(),
            None,
        ) != WIN32_ERROR(0)
        {
            return map;
        }
        paths.truncate(num_paths as usize);

        for path in &paths {
            let mut src_name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: path.sourceInfo.adapterId,
                    id: path.sourceInfo.id,
                },
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&mut src_name.header) != 0 {
                continue;
            }
            let gdi_name = utf16_to_string(&src_name.viewGdiDeviceName);
            if gdi_name.is_empty() {
                continue;
            }

            let mut tgt_name = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: std::mem::size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                ..Default::default()
            };
            if DisplayConfigGetDeviceInfo(&mut tgt_name.header) != 0 {
                continue;
            }
            let friendly = utf16_to_string(&tgt_name.monitorFriendlyDeviceName);
            if !friendly.trim().is_empty() {
                map.insert(gdi_name, friendly.trim().to_string());
            }
        }
    }
    map
}

pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    let friendly_map = query_edid_friendly_names();
    let mut monitors = Vec::new();
    let mut dev_idx = 0u32;

    loop {
        let mut adapter = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let ok: BOOL = unsafe { EnumDisplayDevicesW(PCWSTR::null(), dev_idx, &mut adapter, 0) };
        if !ok.as_bool() {
            break;
        }
        dev_idx += 1;

        if (adapter.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) == 0 {
            continue;
        }

        let device_name = utf16_to_string(&adapter.DeviceName);
        let adapter_name = utf16_to_string(&adapter.DeviceString);
        let is_primary = (adapter.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0;

        let device_wide = to_wide_null(&device_name);
        let mut mon_dev = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let has_mon = unsafe {
            EnumDisplayDevicesW(PCWSTR(device_wide.as_ptr()), 0, &mut mon_dev, 0).as_bool()
        };

        let (monitor_device_name, device_key, monitor_id, fallback_name) = if has_mon {
            (
                utf16_to_string(&mon_dev.DeviceName),
                utf16_to_string(&mon_dev.DeviceKey),
                utf16_to_string(&mon_dev.DeviceID),
                utf16_to_string(&mon_dev.DeviceString),
            )
        } else {
            (
                device_name.clone(),
                utf16_to_string(&adapter.DeviceKey),
                utf16_to_string(&adapter.DeviceID),
                "Generic Monitor".to_string(),
            )
        };

        let friendly_name = friendly_map
            .get(&device_name)
            .cloned()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if fallback_name.is_empty() {
                    device_name.clone()
                } else {
                    fallback_name
                }
            });

        let mut cur_dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let cur_ok = unsafe {
            EnumDisplaySettingsExW(
                PCWSTR(device_wide.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut cur_dm,
                ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
            .as_bool()
        };
        if !cur_ok {
            continue;
        }

        let pos = unsafe { cur_dm.Anonymous1.Anonymous2.dmPosition };
        let dm_orientation = unsafe { cur_dm.Anonymous1.Anonymous2.dmDisplayOrientation.0 };
        let orientation = Orientation::from_dm_orientation(dm_orientation);

        let mut mode_set: BTreeSet<(u32, u32, u32)> = BTreeSet::new();
        let mut max_bpp = 32u32;
        let mut all_raw_modes = Vec::new();
        let mut mode_idx = 0u32;
        loop {
            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            let ok = unsafe {
                EnumDisplaySettingsExW(
                    PCWSTR(device_wide.as_ptr()),
                    ENUM_DISPLAY_SETTINGS_MODE(mode_idx),
                    &mut dm,
                    ENUM_DISPLAY_SETTINGS_FLAGS(0),
                )
                .as_bool()
            };
            if !ok {
                break;
            }
            mode_idx += 1;
            if dm.dmBitsPerPel >= 24 && dm.dmPelsWidth > 0 && dm.dmPelsHeight > 0 {
                max_bpp = max_bpp.max(dm.dmBitsPerPel);
                all_raw_modes.push((
                    dm.dmBitsPerPel,
                    dm.dmPelsWidth,
                    dm.dmPelsHeight,
                    dm.dmDisplayFrequency,
                ));
            }
        }
        for (bpp, w, h, hz) in all_raw_modes {
            if bpp == max_bpp || bpp >= 32 {
                // Normalize mode dimensions to landscape base so user sees consistent modes,
                // or keep natural orientation if portrait. Wait: EnumDisplaySettingsExW returns
                // current orientation's dimensions or landscape dimensions depending on driver.
                // Usually Windows returns modes matching current orientation or base orientation;
                // store raw (w, h, hz) and handle orientation swap cleanly on apply.
                mode_set.insert((w, h, hz));
            }
        }
        // Ensure current mode is always present
        mode_set.insert((cur_dm.dmPelsWidth, cur_dm.dmPelsHeight, cur_dm.dmDisplayFrequency));

        let mut supported_modes: Vec<DisplayMode> = mode_set
            .into_iter()
            .map(|(width, height, refresh_rate)| DisplayMode {
                width,
                height,
                refresh_rate,
            })
            .collect();

        supported_modes.sort_by(|a, b| {
            let area_a = (a.width as u64) * (a.height as u64);
            let area_b = (b.width as u64) * (b.height as u64);
            area_b
                .cmp(&area_a)
                .then_with(|| b.width.cmp(&a.width))
                .then_with(|| b.refresh_rate.cmp(&a.refresh_rate))
        });

        monitors.push(MonitorInfo {
            index: monitors.len() + 1,
            device_name,
            monitor_device_name,
            friendly_name,
            adapter_name,
            device_key,
            monitor_id,
            x: pos.x,
            y: pos.y,
            width: cur_dm.dmPelsWidth,
            height: cur_dm.dmPelsHeight,
            refresh_rate: cur_dm.dmDisplayFrequency,
            orientation,
            is_primary,
            supported_modes,
        });
    }

    monitors
}

pub fn normalize_primary_origin(changes: &mut [MonitorChange]) {
    if let Some(primary) = changes.iter().find(|c| c.is_primary) {
        let ox = primary.x;
        let oy = primary.y;
        if ox != 0 || oy != 0 {
            for c in changes.iter_mut() {
                c.x -= ox;
                c.y -= oy;
            }
        }
    } else if let Some(first) = changes.first_mut() {
        first.is_primary = true;
        let ox = first.x;
        let oy = first.y;
        for c in changes.iter_mut() {
            c.x -= ox;
            c.y -= oy;
        }
    }
}

fn disp_change_err(code: DISP_CHANGE) -> String {
    match code.0 {
        0 => "Success".to_string(),
        1 => "Restart required".to_string(),
        -1 => "Display change failed (DISP_CHANGE_FAILED)".to_string(),
        -2 => "Unsupported graphics mode (DISP_CHANGE_BADMODE)".to_string(),
        -3 => "Unable to write settings to registry (DISP_CHANGE_NOTUPDATED)".to_string(),
        -4 => "Invalid flags (DISP_CHANGE_BADFLAGS)".to_string(),
        -5 => "Invalid parameter (DISP_CHANGE_BADPARAM)".to_string(),
        -6 => "DualView conflict (DISP_CHANGE_BADDUALVIEW)".to_string(),
        other => format!("Display change error code {}", other),
    }
}

pub fn apply_display_changes(raw_changes: &[MonitorChange]) -> Result<(), String> {
    if raw_changes.is_empty() {
        return Ok(());
    }
    let mut changes = raw_changes.to_vec();
    normalize_primary_origin(&mut changes);

    for change in &changes {
        let dev_wide = to_wide_null(&change.device_name);
        let mut dm = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let ok = unsafe {
            EnumDisplaySettingsExW(
                PCWSTR(dev_wide.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
                ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
            .as_bool()
        };
        if !ok {
            return Err(format!(
                "Failed to read current display settings for {}",
                change.device_name
            ));
        }

        let cur_orient = unsafe {
            Orientation::from_dm_orientation(dm.Anonymous1.Anonymous2.dmDisplayOrientation.0)
        };
        let mut target_w = change.width;
        let mut target_h = change.height;
        // If orientation changed between landscape and portrait and caller passed
        // unswapped dimensions matching old orientation, ensure aspect matches target orientation:
        if cur_orient.is_portrait() != change.orientation.is_portrait() {
            if change.orientation.is_portrait() && target_w > target_h {
                std::mem::swap(&mut target_w, &mut target_h);
            } else if !change.orientation.is_portrait() && target_h > target_w {
                std::mem::swap(&mut target_w, &mut target_h);
            }
        }

        dm.Anonymous1.Anonymous2.dmPosition = POINTL {
            x: change.x,
            y: change.y,
        };
        dm.Anonymous1.Anonymous2.dmDisplayOrientation =
            DEVMODE_DISPLAY_ORIENTATION(change.orientation.to_dm_orientation());
        dm.dmPelsWidth = target_w;
        dm.dmPelsHeight = target_h;
        dm.dmDisplayFrequency = change.refresh_rate;
        dm.dmFields =
            DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION;

        let mut flags = CDS_UPDATEREGISTRY | CDS_NORESET;
        if change.is_primary {
            flags |= CDS_SET_PRIMARY;
        }

        let res = unsafe {
            ChangeDisplaySettingsExW(
                PCWSTR(dev_wide.as_ptr()),
                Some(&dm),
                None,
                flags,
                None,
            )
        };
        if res != DISP_CHANGE_SUCCESSFUL {
            // Abort staged changes by resetting
            unsafe {
                ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None);
            }
            return Err(format!(
                "Failed staging {} ({}x{} @{}Hz): {}",
                change.device_name,
                target_w,
                target_h,
                change.refresh_rate,
                disp_change_err(res)
            ));
        }
    }

    let commit_res = unsafe {
        ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None)
    };
    if commit_res != DISP_CHANGE_SUCCESSFUL {
        return Err(format!(
            "Failed committing display layout: {}",
            disp_change_err(commit_res)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win32::color_profile::list_monitor_profiles;

    #[test]
    fn read_only_hardware_enumeration_smoke() {
        let monitors = enumerate_monitors();
        assert!(!monitors.is_empty(), "Expected at least one active monitor");
        for m in &monitors {
            assert!(m.width > 0 && m.height > 0);
            assert!(m.refresh_rate > 0);
            assert!(!m.supported_modes.is_empty());
            let wcs = list_monitor_profiles(&m.device_key, &m.monitor_device_name);
            println!(
                "Monitor {}: {} ({}) {}x{} @{}Hz pos=({},{}) primary={} modes={} wcs_default={:?}",
                m.index,
                m.friendly_name,
                m.device_name,
                m.width,
                m.height,
                m.refresh_rate,
                m.x,
                m.y,
                m.is_primary,
                m.supported_modes.len(),
                wcs.active_default
            );
        }
    }
}
