use crate::blue_light::color_temp::build_gamma_ramp;
use crate::blue_light::solar::{
    compute_target_kelvin_and_phase, current_local_hour_and_offset, resolve_sunrise_sunset,
    SolarPhase,
};
use crate::config::{BlueLightSettings, SpecialMode, TransitionSpeed};
use crate::win32::foreground::{inspect_foreground_window, ForegroundInfo};
use crate::win32::gamma::GammaManager;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration as StdDuration, Instant};

#[derive(Debug, Clone)]
pub enum DisableReason {
    UserDisabled,
    ForOneHour(Instant),
    UntilSunrise,
    FullscreenApp(String),
    ExcludedApp(String),
}

impl DisableReason {
    pub fn label(&self) -> String {
        match self {
            DisableReason::UserDisabled => "Off".to_string(),
            DisableReason::ForOneHour(until) => {
                let rem_secs = until.saturating_duration_since(Instant::now()).as_secs();
                format!("Paused ({}m left)", (rem_secs / 60) + 1)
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
    data_version: u64,
    disabled_until: Option<Instant>,
    disabled_until_sunrise: bool,
    sunrise_watch_prev_before: Option<bool>,
    preview_started: Option<Instant>,
    instant_snap: bool,
    restore_on_exit: bool,
    status: BlueLightRuntimeStatus,
}

#[derive(Clone)]
pub struct BlueLightEngine {
    shared: Arc<(Mutex<SharedEngineData>, Condvar)>,
    stop_flag: Arc<AtomicBool>,
}

impl BlueLightEngine {
    pub fn spawn(
        initial_settings: BlueLightSettings,
        monitors: Vec<String>,
        software_brightness: HashMap<String, f32>,
        restore_on_exit: bool,
    ) -> Self {
        let shared = Arc::new((
            Mutex::new(SharedEngineData {
                settings: initial_settings,
                monitors,
                software_brightness,
                data_version: 1,
                disabled_until: None,
                disabled_until_sunrise: false,
                sunrise_watch_prev_before: None,
                preview_started: None,
                instant_snap: true,
                restore_on_exit,
                status: BlueLightRuntimeStatus::default(),
            }),
            Condvar::new(),
        ));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let shared_bg = Arc::clone(&shared);
        let stop_bg = Arc::clone(&stop_flag);

        thread::Builder::new()
            .name("blue-light-engine".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                engine_loop(shared_bg, stop_bg);
            })
            .expect("spawn blue light engine");

        Self { shared, stop_flag }
    }

    pub fn update_settings(&self, settings: BlueLightSettings, instant_snap: bool) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.settings = settings;
            g.data_version = g.data_version.wrapping_add(1);
            if instant_snap {
                g.instant_snap = true;
            }
            self.shared.1.notify_one();
        }
    }

    pub fn update_monitors(&self, monitors: Vec<String>, software_brightness: HashMap<String, f32>) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.monitors = monitors;
            g.software_brightness = software_brightness;
            g.data_version = g.data_version.wrapping_add(1);
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn set_software_brightness(&self, device_name: &str, brightness: f32) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.software_brightness
                .insert(device_name.to_string(), brightness.clamp(0.15, 1.0));
            g.data_version = g.data_version.wrapping_add(1);
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn set_restore_on_exit(&self, restore: bool) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.restore_on_exit = restore;
        }
    }

    pub fn toggle_enabled(&self) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.settings.enabled = !g.settings.enabled;
            if g.settings.enabled {
                g.disabled_until = None;
                g.disabled_until_sunrise = false;
            }
            g.data_version = g.data_version.wrapping_add(1);
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn disable_for_one_hour(&self) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.disabled_until = Some(Instant::now() + StdDuration::from_secs(3600));
            g.disabled_until_sunrise = false;
            self.shared.1.notify_one();
        }
    }

    pub fn disable_until_sunrise(&self) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.disabled_until = None;
            g.disabled_until_sunrise = true;
            g.sunrise_watch_prev_before = None;
            self.shared.1.notify_one();
        }
    }

    pub fn clear_temporary_disables(&self) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.settings.enabled = true;
            g.disabled_until = None;
            g.disabled_until_sunrise = false;
            g.data_version = g.data_version.wrapping_add(1);
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn set_special_mode(&self, mode: SpecialMode) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.settings.special_mode = mode;
            g.data_version = g.data_version.wrapping_add(1);
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn start_24h_preview(&self) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.preview_started = Some(Instant::now());
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn stop_24h_preview(&self) {
        if let Ok(mut g) = self.shared.0.lock() {
            g.preview_started = None;
            g.instant_snap = true;
            self.shared.1.notify_one();
        }
    }

    pub fn status(&self) -> BlueLightRuntimeStatus {
        self.shared
            .0
            .lock()
            .map(|g| g.status.clone())
            .unwrap_or_default()
    }

    pub fn is_paused_temporarily(&self) -> bool {
        self.shared
            .0
            .lock()
            .map(|g| g.disabled_until.is_some() || g.disabled_until_sunrise)
            .unwrap_or(false)
    }

    pub fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.shared.1.notify_one();
    }
}

fn engine_loop(
    shared: Arc<(Mutex<SharedEngineData>, Condvar)>,
    stop_flag: Arc<AtomicBool>,
) {
    let mut gamma = GammaManager::new();
    let mut current_kelvin = 6500.0f32;
    let mut last_tick = Instant::now();
    let mut last_fg_poll = Instant::now() - StdDuration::from_secs(5);
    let mut last_fg = ForegroundInfo::default();
    let mut last_applied_state: HashMap<String, (i32, i32, u8, bool)> = HashMap::new();
    let mut last_reapply = Instant::now();

    let mut cached_version = 0u64;
    let mut cached_settings = BlueLightSettings::default();
    let mut cached_monitors: Vec<String> = Vec::new();
    let mut cached_soft_bright: HashMap<String, f32> = HashMap::new();

    while !stop_flag.load(Ordering::SeqCst) {
        let now_inst = Instant::now();
        let dt = now_inst.duration_since(last_tick).as_secs_f32().min(2.0);
        last_tick = now_inst;

        if now_inst.duration_since(last_fg_poll) >= StdDuration::from_millis(1000) {
            last_fg = inspect_foreground_window();
            last_fg_poll = now_inst;
        }

        let (doy, real_hour, tz_offset) = current_local_hour_and_offset();

        let (
            instant_snap,
            preview_hour,
            disable_reason,
            sunrise_hour,
            sunset_hour,
            target_kelvin,
            phase,
        ) = {
            let mut g = match shared.0.lock() {
                Ok(g) => g,
                Err(_) => break,
            };

            if g.data_version != cached_version {
                cached_settings = g.settings.clone();
                cached_monitors = g.monitors.clone();
                cached_soft_bright = g.software_brightness.clone();
                cached_version = g.data_version;
            }

            let (sunrise_h, sunset_h, _) =
                resolve_sunrise_sunset(&cached_settings, doy, tz_offset);

            if let Some(until) = g.disabled_until {
                if Instant::now() >= until {
                    g.disabled_until = None;
                }
            }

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
                compute_target_kelvin_and_phase(&cached_settings, doy, eval_hour, tz_offset);

            let reason = if preview_h.is_some() {
                None
            } else if !cached_settings.enabled {
                Some(DisableReason::UserDisabled)
            } else if let Some(until) = g.disabled_until {
                Some(DisableReason::ForOneHour(until))
            } else if g.disabled_until_sunrise {
                Some(DisableReason::UntilSunrise)
            } else if cached_settings.disable_fullscreen && last_fg.is_fullscreen {
                Some(DisableReason::FullscreenApp(
                    last_fg
                        .exe_name
                        .clone()
                        .unwrap_or_else(|| "Fullscreen".into()),
                ))
            } else if let Some(exe) = &last_fg.exe_name {
                if cached_settings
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

            (snap, preview_h, reason, sunrise_h, sunset_h, tgt_k, phase)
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
            let max_step = match cached_settings.transition_speed {
                TransitionSpeed::Fast => 250.0 * dt,
                TransitionSpeed::Slow => 1.5 * dt,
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

        for dev in &cached_monitors {
            let excluded = cached_settings
                .excluded_monitors
                .iter()
                .any(|m| m.eq_ignore_ascii_case(dev));
            let active_for_dev = effective_active && !excluded;
            let bright = cached_soft_bright.get(dev).copied().unwrap_or(1.0);
            let dev_kelvin = if active_for_dev { current_kelvin } else { 6500.0 };

            let key = (
                dev_kelvin.round() as i32,
                (bright * 100.0).round() as i32,
                cached_settings.special_mode as u8,
                active_for_dev,
            );

            if force_reapply || last_applied_state.get(dev) != Some(&key) {
                let baseline = gamma.get_or_capture_baseline(dev);
                let ramp = build_gamma_ramp(
                    &baseline,
                    dev_kelvin,
                    bright,
                    cached_settings.special_mode,
                    active_for_dev,
                );
                if let Err(e) = gamma.apply_ramp(dev, &ramp) {
                    #[cfg(debug_assertions)]
                    eprintln!("Gamma apply note for {}: {}", dev, e);
                    let _ = e;
                }
                last_applied_state.insert(dev.clone(), key);
            }
        }

        let transitioning = (goal_kelvin - current_kelvin).abs() > 0.5 || preview_hour.is_some();
        let sleep_dur = if transitioning {
            StdDuration::from_millis(100)
        } else {
            StdDuration::from_millis(1000)
        };

        if let Ok(g) = shared.0.lock() {
            // Update shared status before sleeping
            let mut g = g;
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
            if !stop_flag.load(Ordering::SeqCst) {
                let _ = shared.1.wait_timeout(g, sleep_dur);
            }
        }
    }

    let restore = shared.0.lock().map(|g| g.restore_on_exit).unwrap_or(true);
    if restore {
        gamma.restore_all();
    }
}
