use crate::win32::{to_wide_null, utf16_to_string};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::UI::ColorSystem::{
    InstallColorProfileW, WcsAssociateColorProfileWithDevice,
    WcsDisassociateColorProfileFromDevice, WcsEnumColorProfiles, WcsEnumColorProfilesSize,
    WcsGetDefaultColorProfile, WcsGetDefaultColorProfileSize, WcsSetDefaultColorProfile,
    WcsSetUsePerUserProfiles, CPST_NONE, CPT_ICC, ENUMTYPEW,
    WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
};

const CLASS_MONITOR: u32 = u32::from_be_bytes(*b"mntr");

#[derive(Debug, Clone)]
pub struct IccMetadata {
    pub filename: String,
    pub path: PathBuf,
    pub description: String,
    pub color_space: String,
    pub version: String,
}

#[derive(Debug, Clone, Default)]
pub struct MonitorColorProfiles {
    pub active_default: Option<String>,
    pub associated_profiles: Vec<String>,
    pub effective_device_key: String,
}

pub fn system_color_dir() -> PathBuf {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
    PathBuf::from(windir)
        .join("System32")
        .join("spool")
        .join("drivers")
        .join("color")
}

pub fn list_system_icc_profiles() -> Vec<IccMetadata> {
    let dir = system_color_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        if matches!(ext.as_deref(), Some("icc") | Some("icm")) {
            list.push(parse_icc_metadata(&path));
        }
    }
    list.sort_by(|a, b| a.description.to_lowercase().cmp(&b.description.to_lowercase()));
    list
}

pub fn parse_icc_metadata(path: &Path) -> IccMetadata {
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown.icc")
        .to_string();

    let fallback = IccMetadata {
        filename: filename.clone(),
        path: path.to_path_buf(),
        description: filename.clone(),
        color_space: "RGB".to_string(),
        version: "?".to_string(),
    };

    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(_) => return fallback,
    };

    let mut header = [0u8; 132];
    if file.read_exact(&mut header).is_err() {
        return fallback;
    }

    let major = header[8];
    let minor = (header[9] >> 4) & 0x0f;
    let version = format!("{}.{}", major, minor);
    let color_space = String::from_utf8_lossy(&header[16..20]).trim().to_string();

    let tag_count = u32::from_be_bytes([header[128], header[129], header[130], header[131]]) as usize;
    let clamped_tags = tag_count.min(256);
    let mut table = vec![0u8; clamped_tags * 12];
    if file.read_exact(&mut table).is_err() {
        return fallback;
    }

    let mut description = None;

    for i in 0..clamped_tags {
        let off = i * 12;
        let sig = &table[off..off + 4];
        if sig == b"desc" {
            let tag_offset = u32::from_be_bytes([
                table[off + 4],
                table[off + 5],
                table[off + 6],
                table[off + 7],
            ]) as u64;
            let tag_size = u32::from_be_bytes([
                table[off + 8],
                table[off + 9],
                table[off + 10],
                table[off + 11],
            ]) as usize;
            let read_len = tag_size.min(4096);
            if read_len >= 12 && file.seek(SeekFrom::Start(tag_offset)).is_ok() {
                let mut tag = vec![0u8; read_len];
                if file.read_exact(&mut tag).is_ok() {
                    if &tag[0..4] == b"desc" && tag.len() >= 12 {
                        let ascii_len =
                            u32::from_be_bytes([tag[8], tag[9], tag[10], tag[11]]) as usize;
                        let end = (12 + ascii_len).min(tag.len());
                        if end > 12 {
                            let s = String::from_utf8_lossy(&tag[12..end])
                                .trim_matches('\0')
                                .trim()
                                .to_string();
                            if !s.is_empty() {
                                description = Some(s);
                            }
                        }
                    } else if &tag[0..4] == b"mluc" && tag.len() >= 28 {
                        let record_len =
                            u32::from_be_bytes([tag[20], tag[21], tag[22], tag[23]]) as usize;
                        let str_off =
                            u32::from_be_bytes([tag[24], tag[25], tag[26], tag[27]]) as usize;
                        if str_off + record_len <= tag.len() && record_len >= 2 {
                            let u16_chars: Vec<u16> = tag[str_off..str_off + record_len]
                                .chunks_exact(2)
                                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                                .collect();
                            let s = String::from_utf16_lossy(&u16_chars)
                                .trim_matches('\0')
                                .trim()
                                .to_string();
                            if !s.is_empty() {
                                description = Some(s);
                            }
                        }
                    }
                }
            }
            break;
        }
    }

    IccMetadata {
        filename: filename.clone(),
        path: path.to_path_buf(),
        description: description.unwrap_or(filename),
        color_space: if color_space.is_empty() {
            "RGB".to_string()
        } else {
            color_space
        },
        version,
    }
}

fn wcs_get_default_for_key(device_key: &str) -> Option<String> {
    if device_key.is_empty() {
        return None;
    }
    let key_wide = to_wide_null(device_key);
    let mut size = 0u32;
    let ok = unsafe {
        WcsGetDefaultColorProfileSize(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(key_wide.as_ptr()),
            CPT_ICC,
            CPST_NONE,
            0,
            &mut size,
        )
    };
    if !ok.as_bool() || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize / 2) + 2];
    let ok = unsafe {
        WcsGetDefaultColorProfile(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(key_wide.as_ptr()),
            CPT_ICC,
            CPST_NONE,
            0,
            size,
            windows::core::PWSTR(buf.as_mut_ptr()),
        )
    };
    if ok.as_bool() {
        let s = utf16_to_string(&buf);
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    } else {
        None
    }
}

fn wcs_enum_for_key(device_key: &str) -> Vec<String> {
    if device_key.is_empty() {
        return Vec::new();
    }
    let key_wide = to_wide_null(device_key);
    let mut enum_type = ENUMTYPEW {
        dwSize: std::mem::size_of::<ENUMTYPEW>() as u32,
        dwVersion: 0x0300,
        dwFields: 0x0000_0008, // ET_DEVICENAME
        pDeviceName: PCWSTR(key_wide.as_ptr()),
        ..Default::default()
    };
    let mut size = 0u32;
    let mut num_profiles = 0u32;
    let _ = unsafe {
        WcsEnumColorProfilesSize(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            &mut enum_type,
            &mut size,
        )
    };
    if size == 0 {
        return Vec::new();
    }
    let mut byte_buf = vec![0u8; size as usize];
    let ok = unsafe {
        WcsEnumColorProfiles(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            &enum_type,
            &mut byte_buf,
            Some(&mut num_profiles),
        )
    };
    if !ok.as_bool() {
        return Vec::new();
    }

    let buf: Vec<u16> = byte_buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();

    // Multi-string (double null terminated)
    let mut results = Vec::new();
    let mut start = 0usize;
    while start < buf.len() {
        let len = buf[start..].iter().position(|&c| c == 0).unwrap_or(0);
        if len == 0 {
            break;
        }
        let s = String::from_utf16_lossy(&buf[start..start + len]);
        if !s.is_empty() {
            results.push(s);
        }
        start += len + 1;
    }
    results
}

pub fn pick_effective_device_key(device_key: &str, monitor_device_name: &str) -> String {
    if !device_key.is_empty()
        && (wcs_get_default_for_key(device_key).is_some() || !wcs_enum_for_key(device_key).is_empty())
    {
        return device_key.to_string();
    }
    if !monitor_device_name.is_empty()
        && (wcs_get_default_for_key(monitor_device_name).is_some()
            || !wcs_enum_for_key(monitor_device_name).is_empty())
    {
        return monitor_device_name.to_string();
    }
    if !device_key.is_empty() {
        device_key.to_string()
    } else {
        monitor_device_name.to_string()
    }
}

pub fn list_monitor_profiles(
    device_key: &str,
    monitor_device_name: &str,
) -> MonitorColorProfiles {
    let effective = pick_effective_device_key(device_key, monitor_device_name);
    let active_default = wcs_get_default_for_key(&effective);
    let associated_profiles = wcs_enum_for_key(&effective);
    MonitorColorProfiles {
        active_default,
        associated_profiles,
        effective_device_key: effective,
    }
}

pub fn set_default_profile(device_key: &str, profile_filename: &str) -> Result<(), String> {
    if device_key.is_empty() {
        return Err("Missing monitor WCS device key".to_string());
    }
    let key_wide = to_wide_null(device_key);
    let prof_wide = to_wide_null(profile_filename);

    unsafe {
        let _ = WcsSetUsePerUserProfiles(PCWSTR(key_wide.as_ptr()), CLASS_MONITOR, true);
        let assoc_ok = WcsAssociateColorProfileWithDevice(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(prof_wide.as_ptr()),
            PCWSTR(key_wide.as_ptr()),
        );
        if !assoc_ok.as_bool() {
            // May already be associated; continue to set default and check that result
            #[cfg(debug_assertions)]
            eprintln!("WcsAssociateColorProfileWithDevice returned false (possibly already associated)");
        }
        let def_ok = WcsSetDefaultColorProfile(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(key_wide.as_ptr()),
            CPT_ICC,
            CPST_NONE,
            0,
            PCWSTR(prof_wide.as_ptr()),
        );
        if !def_ok.as_bool() {
            return Err(format!(
                "Windows failed to set default ICC profile '{}' for device",
                profile_filename
            ));
        }
    }
    Ok(())
}

pub fn disassociate_profile(device_key: &str, profile_filename: &str) -> Result<(), String> {
    if device_key.is_empty() {
        return Err("Missing monitor WCS device key".to_string());
    }
    let key_wide = to_wide_null(device_key);
    let prof_wide = to_wide_null(profile_filename);
    let ok = unsafe {
        WcsDisassociateColorProfileFromDevice(
            WCS_PROFILE_MANAGEMENT_SCOPE_CURRENT_USER,
            PCWSTR(prof_wide.as_ptr()),
            PCWSTR(key_wide.as_ptr()),
        )
    };
    if ok.as_bool() {
        Ok(())
    } else {
        Err(format!(
            "Failed to disassociate profile '{}'",
            profile_filename
        ))
    }
}

pub fn import_and_install_profile(path: &Path) -> Result<String, String> {
    let path_str = path
        .to_str()
        .ok_or_else(|| "Invalid non-UTF8 path".to_string())?;
    let path_wide = to_wide_null(path_str);
    let ok = unsafe { InstallColorProfileW(PCWSTR::null(), PCWSTR(path_wide.as_ptr())) };
    if !ok.as_bool() {
        return Err(format!(
            "InstallColorProfileW failed for {}",
            path.display()
        ));
    }
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("profile.icc")
        .to_string();
    Ok(fname)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_system_icc_profiles_smoke() {
        let profiles = list_system_icc_profiles();
        assert!(!profiles.is_empty(), "Expected at least one system ICC profile");
        for p in profiles.iter().take(5) {
            assert!(!p.description.is_empty());
            assert!(!p.color_space.is_empty());
        }
    }
}
