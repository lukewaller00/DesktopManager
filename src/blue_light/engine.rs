use crate::config::{BlueLightSettings, SpecialMode, TransitionSpeed};
use crate::blue_light::color_temp::build_gamma_ramp;
use crate::blue_light::solar::{
    compute_target_kelvin_and_phase, current_local_hour_and_offset, resolve_sunrise_sunset,
    SolarPhase,
};
use crate::win32::foreground::{inspect_foreground_window, ForegroundInfo};
use crate::win32::gamma::GammaManager;
use chrono::{DateTime, Duration, Local};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration as StdDuration, Instant};

#[derive(Debug, Clone)]
pub enum DisableReason {
    UserDisabled,
    ForOneHour(DateTime<Local>),
    UntilSunrise,
    FullscreenApp(String),
    ExcludedApp(String),
}

impl DisableReason {
    pub fn label(&self) -> String {
        match self {
            DisableReason::UserDisabled => "Off".to_string(),
            DisableReason::ForOneHour(until) => {
                let rem = (*until - Local::now()).num_minutes().max(0);
                format!("Paused ({}m left)", rem + 1)
            }
            DisableReason::UntilSunrise => "Paused until sunrise".to_string(),
            DisableReason::FullscreenApp(app) => format!("Paused (Fullscreen: {})", app),
            DisableReason::ExcludedApp(app) => format!("Paused (App: {})", app),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlueLightRuntimeStatus {
    pub current_kelvin: f32,
    pub target_kelvin: f32,
    pub phase: SolarPhase,
    pub effective_active: bool,
    pub disable_reason: Option<DisableReason>,
    pub sunrise_hour: f32,
    pub sunset_hour: f32,
    pub foreground: ForegroundInfo,
    pub preview_hour: Option<f32>,
    pub extended_gamma_limited: bool,
    pub extended_gamma_registry_enabled: bool,
}

impl Default for BlueLightRuntimeStatus {
    fn default() -> Self {
        Self {
            current_kelvin: 6500.0,
            target_kelvin: 6500.0,
            phase: SolarPhase::Daytime,
            effective_active: true,
            disable_reason: None,
            sunrise_hour: 6.5,
            sunset_hour: 18.5,
            foreground: ForegroundInfo::default(),
            preview_hour: None,
            extended_gamma_limited: false,
            extended_gamma_registry_enabled: false,
        }
    }
}

struct SharedEngineData {
    settings: BlueLightSettings,
    monitors: Vec<String>,
    software_brightness: HashMap<String, f32>,
    disabled_until: Option<DateTime<Local>>,
    disabled_until_sunrise: bool,
    sunrise_watch_prev_before: Option<bool>,
    preview_started: Option<Instant>,
    instant_snap: bool,
    restore_on_exit: bool,
    status: BlueLightRuntimeStatus,
}

#[derive(Clone)]
pub struct BlueLightEngine {
    shared: Arc<Mutex<SharedEngineData>>,
    stop_flag: Arc<AtomicBool>,
}

impl BlueLightEngine {
    pub fn spawn(
        initial_settings: BlueLightSettings,
        monitors: Vec<String>,
        software_brightness: HashMap<String, f32>,
        restore_on_exit: bool,
    ) -> Self {
        let shared = Arc::new(Mutex::new(SharedEngineData {
            settings: initial_settings,
            monitors,
            software_brightness,
            disabled_until: None,
            disabled_until_sunrise: false,
            sunrise_watch_prev_before: None,
            preview_started: None,
            instant_snap: true,
            restore_on_exit,
            status: BlueLightRuntimeStatus::default(),
        }));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let shared_bg = Arc::clone(&shared);
        let stop_bg = Arc::clone(&stop_flag);

        thread::Builder::new()
            .name("blue-light-gamma-engine".into())
            .spawn(move || {
                engine_loop(shared_bg, stop_bg);
            })
            .expect("spawn blue light engine");

        Self { shared, stop_flag }
    }

    pub fn update_settings(&self, settings: BlueLightSettings, instant_snap: bool) {
        if let Ok(mut g) = self.shared.lock() {
            g.settings = settings;
            if instant_snap {
                g.instant_snap = true;
            }
        }
    }

    pub fn update_monitors(&self, monitors: Vec<String>, software_brightness: HashMap<String, f32>) {
        if let Ok(mut g) = self.shared.lock() {
            g.monitors = monitors;
            g.software_brightness = software_brightness;
            g.instant_snap = true;
        }
    }

    pub fn set_software_brightness(&self, device_name: &str, brightness: f32) {
        if let Ok(mut g) = self.shared.lock() {
            g.software_brightness
                .insert(device_name.to_string(), brightness.clamp(0.15, 1.0));
            g.instant_snap = true;
        }
    }

    pub fn set_restore_on_exit(&self, restore: bool) {
        if let Ok(mut g) = self.shared.lock() {
            g.restore_on_exit = restore;
        }
    }

    pub fn toggle_enabled(&self) {
        if let Ok(mut g) = self.shared.lock() {
            g.settings.enabled = !g.settings.enabled;
            if g.settings.enabled {
                g.disabled_until = None;
                g.disabled_until_sunrise = false;
            }
            g.instant_snap = true;
        }
    }

    pub fn disable_for_one_hour(&self) {
        if let Ok(mut g) = self.shared.lock() {
            g.disabled_until = Some(Local::now() + Duration::hours(1));
            g.disabled_until_sunrise = false;
        }
    }

    pub fn disable_until_sunrise(&self) {
        if let Ok(mut g) = self.shared.lock() {
            g.disabled_until = None;
            g.disabled_until_sunrise = true;
            g.sunrise_watch_prev_before = None;
        }
    }

    pub fn clear_temporary_disables(&self) {
        if let Ok(mut g) = self.shared.lock() {
            g.settings.enabled = true;
            g.disabled_until = None;
            g.disabled_until_sunrise = false;
            g.instant_snap = true;
        }
    }

    pub fn set_special_mode(&self, mode: SpecialMode) {
        if let Ok(mut g) = self.shared.lock() {
            g.settings.special_mode = mode;
            g.instant_snap = true;
        }
    }

    pub fn start_24h_preview(&self) {
        if let Ok(mut g) = self.shared.lock() {
            g.preview_started = Some(Instant::now());
            g.instant_snap = true;
        }
    }

    pub fn stop_24h_preview(&self) {
        if let Ok(mut g) = self.shared.lock() {
            g.preview_started = None;
            g.instant_snap = true;
        }
    }

    pub fn status(&self) -> BlueLightRuntimeStatus {
        self.shared
            .lock()
            .map(|g| g.status.clone())
            .unwrap_or_default()
    }

    pub fn is_paused_temporarily(&self) -> bool {
        self.shared
            .lock()
            .map(|g| g.disabled_until.is_some() || g.disabled_until_sunrise)
            .unwrap_or(false)
    }

    pub fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

fn engine_loop(shared: Arc<Mutex<SharedEngineData>>, stop_flag: Arc<AtomicBool>) {
    let mut gamma = GammaManager::new();
    let mut current_kelvin = 6500.0f32;
    let mut last_tick = Instant::now();
    let mut last_fg_poll = Instant::now() - StdDuration::from_secs(5);
    let mut last_fg = ForegroundInfo::default();
    let mut last_applied_state: HashMap<String, (i32, i32, u8, bool)> = HashMap::new();
    let mut last_reapply = Instant::now();

    while !stop_flag.load(Ordering::SeqCst) {
        let now_inst = Instant::now();
        let dt = now_inst.duration_since(last_tick).as_secs_f32().min(2.0);
        last_tick = now_inst;

        if now_inst.duration_since(last_fg_poll) >= StdDuration::from_millis(800) {
            last_fg = inspect_foreground_window();
            last_fg_poll = now_inst;
        }

        let (date, real_hour, tz_offset) = current_local_hour_and_offset();

        let (
            settings,
            monitors,
            soft_bright,
            instant_snap,
            preview_hour,
            disable_reason,
            sunrise_hour,
            sunset_hour,
            target_kelvin,
            phase,
        ) = {
            let mut g = match shared.lock() {
                Ok(g) => g,
                Err(_) => break,
            };

            let (sunrise_h, sunset_h, _) = resolve_sunrise_sunset(&g.settings, date, tz_offset);

            // Check temporary 1-hour expiry
            if let Some(until) = g.disabled_until {
                if Local::now() >= until {
                    g.disabled_until = None;
                }
            }

            // Check disable-until-sunrise crossing
            if g.disabled_until_sunrise {
                let is_before = real_hour < sunrise_h;
                if let Some(prev_before) = g.sunrise_watch_prev_before {
                    if prev_before && !is_before {
                        g.disabled_until_sunrise = false;
                        g.sunrise_watch_prev_before = None;
                    } else {
                        g.sunrise_watch_prev_before = Some(is_before);
                    }
                } else {
                    g.sunrise_watch_prev_before = Some(is_before);
                }
            }

            // Preview mode (8 seconds = 24 hours)
            let preview_h = if let Some(started) = g.preview_started {
                let elapsed = started.elapsed().as_secs_f32();
                if elapsed >= 8.0 {
                    g.preview_started = None;
                    None
                } else {
                    Some((real_hour + (elapsed / 8.0) * 24.0).rem_euclid(24.0))
                }
            } else {
                None
            };

            let eval_hour = preview_h.unwrap_or(real_hour);
            let (tgt_k, phase) =
                compute_target_kelvin_and_phase(&g.settings, date, eval_hour, tz_offset);

            let reason = if preview_h.is_some() {
                None
            } else if !g.settings.enabled {
                Some(DisableReason::UserDisabled)
            } else if let Some(until) = g.disabled_until {
                Some(DisableReason::ForOneHour(until))
            } else if g.disabled_until_sunrise {
                Some(DisableReason::UntilSunrise)
            } else if g.settings.disable_fullscreen && last_fg.is_fullscreen {
                Some(DisableReason::FullscreenApp(
                    last_fg.exe_name.clone().unwrap_or_else(|| "Fullscreen".into()),
                ))
            } else if let Some(exe) = &last_fg.exe_name {
                if g.settings
                    .disabled_apps
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(exe))
                {
                    Some(DisableReason::ExcludedApp(exe.clone()))
                } else {
                    None
                }
            } else {
                None
            };

            let snap = g.instant_snap || preview_h.is_some();
            g.instant_snap = false;

            (
                g.settings.clone(),
                g.monitors.clone(),
                g.software_brightness.clone(),
                snap,
                preview_h,
                reason,
                sunrise_h,
                sunset_h,
                tgt_k,
                phase,
            )
        };

        let effective_active = disable_reason.is_none();
        let goal_kelvin = if effective_active {
            target_kelvin
        } else {
            6500.0
        };

        if instant_snap {
            current_kelvin = goal_kelvin;
        } else {
            let max_step = match settings.transition_speed {
                TransitionSpeed::Fast => 250.0 * dt, // ~20s full range
                TransitionSpeed::Slow => 1.5 * dt,   // ~60m full range
            };
            let diff = goal_kelvin - current_kelvin;
            if diff.abs() <= max_step {
                current_kelvin = goal_kelvin;
            } else {
                current_kelvin += diff.signum() * max_step;
            }
        }

        let force_reapply = now_inst.duration_since(last_reapply) >= StdDuration::from_secs(15);
        if force_reapply {
            last_reapply = now_inst;
        }

        for dev in &monitors {
            let excluded = settings
                .excluded_monitors
                .iter()
                .any(|m| m.eq_ignore_ascii_case(dev));
            let active_for_dev = effective_active && !excluded;
            let bright = soft_bright.get(dev).copied().unwrap_or(1.0);
            let dev_kelvin = if active_for_dev { current_kelvin } else { 6500.0 };

            let key = (
                (dev_kelvin.round() as i32),
                ((bright * 100.0).round() as i32),
                settings.special_mode as u8,
                active_for_dev,
            );

            if force_reapply || last_applied_state.get(dev) != Some(&key) {
                let baseline = gamma.get_or_capture_baseline(dev);
                let ramp = build_gamma_ramp(
                    &baseline,
                    dev_kelvin,
                    bright,
                    settings.special_mode,
                    active_for_dev,
                );
                if let Err(e) = gamma.apply_ramp(dev, &ramp) {
                    log::debug!("Gamma apply note for {}: {}", dev, e);
                }
                last_applied_state.insert(dev.clone(), key);
            }
        }

        if let Ok(mut g) = shared.lock() {
            g.status = BlueLightRuntimeStatus {
                current_kelvin,
                target_kelvin,
                phase,
                effective_active,
                disable_reason,
                sunrise_hour,
                sunset_hour,
                foreground: last_fg.clone(),
                preview_hour,
                extended_gamma_limited: gamma.extended_range_limited,
                extended_gamma_registry_enabled: gamma.extended_range_registry_enabled,
            };
        }

        thread::sleep(StdDuration::from_millis(250));
    }

    let restore = shared
        .lock()
        .map(|g| g.restore_on_exit)
        .unwrap_or(true);
    if restore {
        gamma.restore_all();
    }
}
