use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

impl Orientation {
    pub fn label(self) -> &'static str {
        match self {
            Orientation::Landscape => "Landscape (0°)",
            Orientation::Portrait => "Portrait (90°)",
            Orientation::LandscapeFlipped => "Landscape Flipped (180°)",
            Orientation::PortraitFlipped => "Portrait Flipped (270°)",
        }
    }

    pub fn is_portrait(self) -> bool {
        matches!(self, Orientation::Portrait | Orientation::PortraitFlipped)
    }

    pub fn to_dm_orientation(self) -> u32 {
        match self {
            Orientation::Landscape => 0,
            Orientation::Portrait => 1,
            Orientation::LandscapeFlipped => 2,
            Orientation::PortraitFlipped => 3,
        }
    }

    pub fn from_dm_orientation(val: u32) -> Self {
        match val {
            1 => Orientation::Portrait,
            2 => Orientation::LandscapeFlipped,
            3 => Orientation::PortraitFlipped,
            _ => Orientation::Landscape,
        }
    }

    pub fn all() -> [Orientation; 4] {
        [
            Orientation::Landscape,
            Orientation::Portrait,
            Orientation::LandscapeFlipped,
            Orientation::PortraitFlipped,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MonitorSnapshot {
    pub device_name: String,
    pub friendly_name: String,
    pub device_key: String,
    pub monitor_id: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub orientation: Orientation,
    pub is_primary: bool,
    pub ddc_brightness: Option<u32>,
    pub ddc_contrast: Option<u32>,
    #[serde(default = "default_software_brightness")]
    pub software_brightness: f32,
    pub icc_profile: Option<String>,
}

fn default_software_brightness() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ScheduleMode {
    Solar {
        latitude: f64,
        longitude: f64,
        city_name: String,
    },
    Manual {
        sunrise_hour: f32,
        sunset_hour: f32,
    },
    Fixed {
        kelvin: u32,
    },
}

impl Default for ScheduleMode {
    fn default() -> Self {
        ScheduleMode::Solar {
            latitude: 40.7128,
            longitude: -74.0060,
            city_name: "New York, US".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TransitionSpeed {
    #[default]
    Fast,
    Slow,
}

impl TransitionSpeed {
    pub fn label(self) -> &'static str {
        match self {
            TransitionSpeed::Fast => "Fast (20s)",
            TransitionSpeed::Slow => "Slow (60m)",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SpecialMode {
    #[default]
    Normal,
    Movie,
    Darkroom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlueLightSettings {
    pub enabled: bool,
    pub day_kelvin: u32,
    pub sunset_kelvin: u32,
    pub bedtime_kelvin: u32,
    pub schedule_mode: ScheduleMode,
    pub wake_hour: f32,
    pub transition_speed: TransitionSpeed,
    pub special_mode: SpecialMode,
    pub disable_fullscreen: bool,
    pub disabled_apps: Vec<String>,
    pub excluded_monitors: Vec<String>,
}

impl Default for BlueLightSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            day_kelvin: 6500,
            sunset_kelvin: 3400,
            bedtime_kelvin: 1900,
            schedule_mode: ScheduleMode::default(),
            wake_hour: 7.5,
            transition_speed: TransitionSpeed::Fast,
            special_mode: SpecialMode::Normal,
            disable_fullscreen: true,
            disabled_apps: Vec::new(),
            excluded_monitors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: [u8; 3],
    pub include_layout: bool,
    pub include_mode: bool,
    pub include_brightness: bool,
    #[serde(alias = "include_flux")]
    pub include_blue_light: bool,
    pub include_icc: bool,
    pub monitors: Vec<MonitorSnapshot>,
    #[serde(alias = "flux")]
    pub blue_light: Option<BlueLightSettings>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppConfig {
    #[serde(alias = "flux")]
    pub blue_light: BlueLightSettings,
    pub saved_profiles: Vec<SavedProfile>,
    pub active_profile_id: Option<String>,
    pub minimize_to_tray_on_close: bool,
    pub restore_gamma_on_exit: bool,
    pub start_with_windows: bool,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub software_brightness_per_monitor: std::collections::HashMap<String, f32>,
    #[serde(default)]
    pub force_software_brightness: std::collections::HashMap<String, bool>,
}

fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            blue_light: BlueLightSettings::default(),
            saved_profiles: Vec::new(),
            active_profile_id: None,
            minimize_to_tray_on_close: true,
            restore_gamma_on_exit: true,
            start_with_windows: false,
            auto_check_updates: true,
            software_brightness_per_monitor: std::collections::HashMap::new(),
            force_software_brightness: std::collections::HashMap::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|base| {
            PathBuf::from(base)
                .join("DesktopManager")
                .join("DesktopManager")
                .join("config")
                .join("config.json")
        })
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(data) => serde_json::from_str(&data).unwrap_or_else(|e| {
                #[cfg(debug_assertions)]
                eprintln!("Failed to parse config at {:?}: {}, using defaults", path, e);
                let _ = e;
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path().ok_or_else(|| "Could not determine config directory".to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {}", e))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {}", e))?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, json).map_err(|e| format!("Failed to write temp config: {}", e))?;
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp_path, &path).map_err(|e| format!("Failed to finalize config write: {}", e))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_json() {
        let mut cfg = AppConfig::default();
        cfg.blue_light.day_kelvin = 6000;
        cfg.blue_light.sunset_kelvin = 3200;
        cfg.blue_light.bedtime_kelvin = 1800;
        cfg.blue_light.disabled_apps = vec!["photoshop.exe".to_string()];
        cfg.saved_profiles.push(SavedProfile {
            id: "work".to_string(),
            name: "Work".to_string(),
            description: "Triple display work setup".to_string(),
            color: [56, 189, 248],
            include_layout: true,
            include_mode: true,
            include_brightness: true,
            include_blue_light: true,
            include_icc: false,
            monitors: vec![MonitorSnapshot {
                device_name: r"\\.\DISPLAY1".to_string(),
                friendly_name: "Primary".to_string(),
                device_key: "key".to_string(),
                monitor_id: "id".to_string(),
                x: 0,
                y: 0,
                width: 2560,
                height: 1440,
                refresh_rate: 144,
                orientation: Orientation::Landscape,
                is_primary: true,
                ddc_brightness: Some(80),
                ddc_contrast: Some(75),
                software_brightness: 1.0,
                icc_profile: Some("sRGB.icm".to_string()),
            }],
            blue_light: Some(cfg.blue_light.clone()),
        });

        let json = serde_json::to_string(&cfg).expect("serialize");
        let decoded: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(cfg, decoded);
    }
}
