use crate::config::{AppConfig, MonitorSnapshot, Orientation, SavedProfile, SpecialMode};
use crate::blue_light::engine::{BlueLightEngine, BlueLightRuntimeStatus};
use crate::tray::{TrayCommand, TrayManager};
use crate::win32::brightness::{BrightnessWorker, DdcState};
use crate::win32::color_profile::{
    list_monitor_profiles, list_system_icc_profiles, pick_effective_device_key,
    set_default_profile, IccMetadata, MonitorColorProfiles,
};
use crate::win32::display::{
    apply_display_changes, enumerate_monitors, DisplaySnapshot, MonitorChange, MonitorInfo,
};
use crate::win32::startup;
use eframe::egui;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Displays,
    BlueLight,
    Color,
    Profiles,
    Settings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorDraft {
    pub device_name: String,
    pub friendly_name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub orientation: Orientation,
    pub is_primary: bool,
}

impl MonitorDraft {
    pub fn from_info(m: &MonitorInfo) -> Self {
        Self {
            device_name: m.device_name.clone(),
            friendly_name: m.friendly_name.clone(),
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
            refresh_rate: m.refresh_rate,
            orientation: m.orientation,
            is_primary: m.is_primary,
        }
    }

    pub fn to_change(&self) -> MonitorChange {
        MonitorChange {
            device_name: self.device_name.clone(),
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
            refresh_rate: self.refresh_rate,
            orientation: self.orientation,
            is_primary: self.is_primary,
        }
    }

    pub fn supported_resolutions(&self, info: &MonitorInfo) -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = Vec::new();
        for mode in &info.supported_modes {
            if !out.contains(&(mode.width, mode.height)) {
                out.push((mode.width, mode.height));
            }
        }
        out
    }

    pub fn supported_hz_for_res(&self, info: &MonitorInfo, w: u32, h: u32) -> Vec<u32> {
        let mut out: Vec<u32> = info
            .supported_modes
            .iter()
            .filter(|m| {
                (m.width == w && m.height == h) || (m.width == h && m.height == w)
            })
            .map(|m| m.refresh_rate)
            .collect();
        out.sort_by(|a, b| b.cmp(a));
        out.dedup();
        if out.is_empty() {
            out.push(self.refresh_rate);
        }
        out
    }
}

pub struct PendingDisplayRevert {
    pub previous: DisplaySnapshot,
    pub expires_at: Instant,
    pub summary: String,
}

#[derive(Debug, Clone)]
pub struct ProfileEditorState {
    pub editing_id: Option<String>,
    pub name: String,
    pub description: String,
    pub color: [u8; 3],
    pub include_layout: bool,
    pub include_mode: bool,
    pub include_brightness: bool,
    pub include_blue_light: bool,
    pub include_icc: bool,
}

impl Default for ProfileEditorState {
    fn default() -> Self {
        Self {
            editing_id: None,
            name: "New Profile".to_string(),
            description: String::new(),
            color: [56, 189, 248],
            include_layout: true,
            include_mode: true,
            include_brightness: true,
            include_blue_light: true,
            include_icc: true,
        }
    }
}

pub struct SharedTrayBridge {
    pub config: AppConfig,
    pub monitors: Vec<MonitorInfo>,
    pub exit_requested: bool,
    pub dirty_from_tray: bool,
    pub last_tray_message: Option<String>,
}

pub struct DesktopManagerApp {
    pub active_tab: AppTab,
    pub config: AppConfig,
    pub monitors: Vec<MonitorInfo>,
    pub drafts: Vec<MonitorDraft>,
    pub selected_monitor_idx: usize,
    pub ddc_worker: BrightnessWorker,
    pub ddc_states: HashMap<String, DdcState>,
    pub blue_light_engine: BlueLightEngine,
    pub blue_light_status: BlueLightRuntimeStatus,
    pub system_icc_profiles: Vec<IccMetadata>,
    pub monitor_icc_profiles: HashMap<String, MonitorColorProfiles>,
    pub icc_search: String,
    pub pending_revert: Option<PendingDisplayRevert>,
    pub identify_until: Option<Instant>,
    pub profile_editor: Option<ProfileEditorState>,
    pub new_excluded_app_input: String,
    pub sync_brightness_value: u32,
    pub toast: Option<(String, Instant)>,
    pub event_log: Vec<String>,
    pub tray: Option<TrayManager>,
    pub bridge: Arc<Mutex<SharedTrayBridge>>,
    pub shutdown_clean: Arc<AtomicBool>,
    pub window_hidden: Arc<AtomicBool>,
    pub start_minimized: bool,
    pub applied_initial_minimize: bool,
    pub last_tray_menu_signature: (usize, Option<String>, bool, bool, SpecialMode),
    pub last_ddc_version: u64,
    pub last_tray_tooltip: String,
    pub startup_trim_at: Option<Instant>,
}

impl DesktopManagerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, start_minimized: bool) -> Self {
        crate::ui::apply_theme(&cc.egui_ctx);

        let mut config = AppConfig::load();
        config.start_with_windows = startup::is_startup_enabled();

        let monitors = enumerate_monitors();
        let drafts: Vec<MonitorDraft> = monitors.iter().map(MonitorDraft::from_info).collect();

        let mut soft_map = HashMap::new();
        for m in &monitors {
            let val = config
                .software_brightness_per_monitor
                .get(&m.device_name)
                .copied()
                .unwrap_or(1.0);
            soft_map.insert(m.device_name.clone(), val);
        }

        let monitor_names: Vec<String> = monitors.iter().map(|m| m.device_name.clone()).collect();
        let ddc_worker = BrightnessWorker::spawn();
        let blue_light_engine = BlueLightEngine::spawn(
            config.blue_light.clone(),
            monitor_names,
            soft_map,
            config.restore_gamma_on_exit,
        );

        let system_icc_profiles = list_system_icc_profiles();
        let mut monitor_icc_profiles = HashMap::new();
        for m in &monitors {
            monitor_icc_profiles.insert(
                m.device_name.clone(),
                list_monitor_profiles(&m.device_key, &m.monitor_device_name),
            );
        }

        let bridge = Arc::new(Mutex::new(SharedTrayBridge {
            config: config.clone(),
            monitors: monitors.clone(),
            exit_requested: false,
            dirty_from_tray: false,
            last_tray_message: None,
        }));

        let bridge_bg = Arc::clone(&bridge);
        let bl_bg = blue_light_engine.clone();
        let ddc_bg = ddc_worker.clone();
        let shutdown_clean = Arc::new(AtomicBool::new(false));
        let window_hidden = Arc::new(AtomicBool::new(start_minimized));
        let shutdown_bg = Arc::clone(&shutdown_clean);

        let on_tray_cmd: Arc<dyn Fn(TrayCommand) + Send + Sync> = Arc::new(move |cmd| {
            handle_tray_command(cmd, &bridge_bg, &bl_bg, &ddc_bg, &shutdown_bg);
        });

        let tray = match TrayManager::new(
            &config,
            false,
            cc.egui_ctx.clone(),
            Arc::clone(&window_hidden),
            on_tray_cmd,
        ) {
            Ok(t) => Some(t),
            Err(e) => {
                #[cfg(debug_assertions)]
                eprintln!("Tray initialization failed: {}", e);
                let _ = e;
                None
            }
        };

        let mut app = Self {
            active_tab: AppTab::Displays,
            last_tray_menu_signature: (
                config.saved_profiles.len(),
                config.active_profile_id.clone(),
                config.blue_light.enabled,
                false,
                config.blue_light.special_mode,
            ),
            config,
            monitors,
            drafts,
            selected_monitor_idx: 0,
            ddc_worker,
            ddc_states: HashMap::new(),
            blue_light_engine,
            blue_light_status: BlueLightRuntimeStatus::default(),
            system_icc_profiles,
            monitor_icc_profiles,
            icc_search: String::new(),
            pending_revert: None,
            identify_until: None,
            profile_editor: None,
            new_excluded_app_input: String::new(),
            sync_brightness_value: 80,
            toast: None,
            event_log: Vec::new(),
            tray,
            bridge,
            shutdown_clean,
            window_hidden,
            start_minimized,
            applied_initial_minimize: false,
            last_ddc_version: u64::MAX,
            last_tray_tooltip: String::new(),
            startup_trim_at: Some(Instant::now() + Duration::from_secs(2)),
        };

        app.log_event(format!(
            "Detected {} active monitor(s)",
            app.monitors.len()
        ));
        app
    }

    pub fn log_event(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        let ts = crate::win32::format_hms_now();
        self.event_log.insert(0, format!("[{}] {}", ts, m));
        if self.event_log.len() > 80 {
            self.event_log.truncate(80);
        }
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        self.log_event(m.clone());
        self.toast = Some((m, Instant::now() + Duration::from_secs(4)));
    }

    pub fn save_config(&mut self) {
        if let Ok(mut b) = self.bridge.lock() {
            b.config = self.config.clone();
            b.monitors = self.monitors.clone();
        }
        if let Err(e) = self.config.save() {
            self.notify(format!("Config save warning: {}", e));
        }
        self.refresh_tray_menu_if_needed();
    }

    pub fn refresh_monitors(&mut self) {
        self.monitors = enumerate_monitors();
        self.drafts = self.monitors.iter().map(MonitorDraft::from_info).collect();
        if self.selected_monitor_idx >= self.monitors.len() {
            self.selected_monitor_idx = 0;
        }
        self.ddc_worker.refresh_all();
        self.system_icc_profiles = list_system_icc_profiles();
        self.monitor_icc_profiles.clear();
        let mut soft_map = HashMap::new();
        let mut names = Vec::new();
        for m in &self.monitors {
            self.monitor_icc_profiles.insert(
                m.device_name.clone(),
                list_monitor_profiles(&m.device_key, &m.monitor_device_name),
            );
            let sb = self
                .config
                .software_brightness_per_monitor
                .get(&m.device_name)
                .copied()
                .unwrap_or(1.0);
            soft_map.insert(m.device_name.clone(), sb);
            names.push(m.device_name.clone());
        }
        self.blue_light_engine.update_monitors(names, soft_map);
        if let Ok(mut b) = self.bridge.lock() {
            b.monitors = self.monitors.clone();
        }
        self.log_event(format!("Refreshed monitors ({} found)", self.monitors.len()));
    }

    pub fn has_unsaved_display_changes(&self) -> bool {
        if self.drafts.len() != self.monitors.len() {
            return false;
        }
        self.drafts.iter().zip(self.monitors.iter()).any(|(d, m)| {
            d.x != m.x
                || d.y != m.y
                || d.width != m.width
                || d.height != m.height
                || d.refresh_rate != m.refresh_rate
                || d.orientation != m.orientation
                || d.is_primary != m.is_primary
        })
    }

    pub fn reset_drafts(&mut self) {
        self.drafts = self.monitors.iter().map(MonitorDraft::from_info).collect();
    }

    pub fn apply_draft_changes(&mut self) {
        if self.drafts.is_empty() {
            return;
        }
        let previous = DisplaySnapshot::from_monitors(&self.monitors);
        let changes: Vec<MonitorChange> = self.drafts.iter().map(MonitorDraft::to_change).collect();
        match apply_display_changes(&changes) {
            Ok(()) => {
                self.refresh_monitors();
                self.pending_revert = Some(PendingDisplayRevert {
                    previous,
                    expires_at: Instant::now() + Duration::from_secs(15),
                    summary: "Display configuration updated".to_string(),
                });
                self.log_event("Applied display layout/mode changes (15s safety revert active)");
            }
            Err(e) => {
                self.notify(format!("Display apply failed: {}", e));
            }
        }
    }

    pub fn revert_pending_display_changes(&mut self) {
        if let Some(pending) = self.pending_revert.take() {
            match apply_display_changes(&pending.previous.changes) {
                Ok(()) => {
                    self.refresh_monitors();
                    self.notify("Reverted display settings to previous configuration");
                }
                Err(e) => {
                    self.notify(format!("Failed reverting display settings: {}", e));
                }
            }
        }
    }

    pub fn capture_current_monitor_snapshots(&self) -> Vec<MonitorSnapshot> {
        self.monitors
            .iter()
            .map(|m| {
                let ddc = self.ddc_states.get(&m.device_name);
                let ddc_brightness = ddc.filter(|s| s.supported).map(|s| {
                    if s.max > s.min {
                        ((s.current.saturating_sub(s.min)) * 100) / (s.max - s.min)
                    } else {
                        s.current
                    }
                });
                let ddc_contrast = ddc.filter(|s| s.contrast_supported).map(|s| {
                    if s.contrast_max > s.contrast_min {
                        ((s.contrast_current.saturating_sub(s.contrast_min)) * 100)
                            / (s.contrast_max - s.contrast_min)
                    } else {
                        s.contrast_current
                    }
                });
                let software_brightness = self
                    .config
                    .software_brightness_per_monitor
                    .get(&m.device_name)
                    .copied()
                    .unwrap_or(1.0);
                let icc_profile = self
                    .monitor_icc_profiles
                    .get(&m.device_name)
                    .and_then(|p| p.active_default.clone());

                MonitorSnapshot {
                    device_name: m.device_name.clone(),
                    friendly_name: m.friendly_name.clone(),
                    device_key: m.device_key.clone(),
                    monitor_id: m.monitor_id.clone(),
                    x: m.x,
                    y: m.y,
                    width: m.width,
                    height: m.height,
                    refresh_rate: m.refresh_rate,
                    orientation: m.orientation,
                    is_primary: m.is_primary,
                    ddc_brightness,
                    ddc_contrast,
                    software_brightness,
                    icc_profile,
                }
            })
            .collect()
    }

    pub fn apply_profile_by_id(&mut self, profile_id: &str) {
        let Some(profile) = self
            .config
            .saved_profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
        else {
            return;
        };

        let result = execute_apply_profile(
            &profile,
            &self.monitors,
            &mut self.config,
            &self.blue_light_engine,
            &self.ddc_worker,
        );

        match result {
            Ok(summary) => {
                if profile.include_layout || profile.include_mode || profile.include_icc {
                    self.refresh_monitors();
                }
                self.save_config();
                self.notify(summary);
            }
            Err(e) => {
                self.notify(format!("Profile '{}' error: {}", profile.name, e));
            }
        }
    }

    pub fn sync_blue_light_settings(&mut self, instant: bool) {
        self.blue_light_engine.update_settings(self.config.blue_light.clone(), instant);
        self.save_config();
    }

    fn refresh_tray_menu_if_needed(&mut self) {
        let paused = self.blue_light_engine.is_paused_temporarily();
        let sig = (
            self.config.saved_profiles.len(),
            self.config.active_profile_id.clone(),
            self.config.blue_light.enabled,
            paused,
            self.config.blue_light.special_mode,
        );
        if sig != self.last_tray_menu_signature {
            if let Some(tray) = &self.tray {
                tray.rebuild_menu(&self.config, paused);
            }
            self.last_tray_menu_signature = sig;
        }
    }

    fn sync_from_tray_bridge(&mut self, ctx: &egui::Context) {
        let (dirty, exit_req, msg, new_cfg) = {
            let mut b = match self.bridge.lock() {
                Ok(b) => b,
                Err(_) => return,
            };
            let dirty = b.dirty_from_tray;
            let exit_req = b.exit_requested;
            let msg = b.last_tray_message.take();
            let new_cfg = if dirty {
                b.dirty_from_tray = false;
                Some(b.config.clone())
            } else {
                None
            };
            (dirty, exit_req, msg, new_cfg)
        };

        if dirty {
            if let Some(cfg) = new_cfg {
                self.config = cfg;
            }
            self.refresh_monitors();
        }
        if let Some(m) = msg {
            self.notify(m);
        }
        if exit_req {
            self.shutdown_clean.store(true, Ordering::SeqCst);
            self.blue_light_engine.shutdown();
            self.ddc_worker.shutdown();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn render_identify_viewports(&mut self, ctx: &egui::Context) {
        let Some(until) = self.identify_until else {
            return;
        };
        if Instant::now() >= until {
            self.identify_until = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));

        let ppp = ctx.pixels_per_point().max(1.0);
        for m in &self.monitors {
            let id = egui::ViewportId::from_hash_of(format!("identify_{}", m.device_name));
            let w_pts = 260.0;
            let h_pts = 150.0;
            let center_x_pts = (m.x as f32 + m.width as f32 * 0.5) / ppp - w_pts * 0.5;
            let center_y_pts = (m.y as f32 + m.height as f32 * 0.5) / ppp - h_pts * 0.5;

            let builder = egui::ViewportBuilder::default()
                .with_title(format!("Monitor {}", m.index))
                .with_inner_size([w_pts, h_pts])
                .with_position([center_x_pts, center_y_pts])
                .with_decorations(false)
                .with_always_on_top()
                .with_taskbar(false)
                .with_resizable(false);

            let idx = m.index;
            let name = m.friendly_name.clone();
            let spec = format!("{}x{} @ {} Hz", m.width, m.height, m.refresh_rate);
            ctx.show_viewport_deferred(id, builder, move |vctx, _class| {
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(egui::Color32::from_rgb(17, 20, 28))
                            .stroke(egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(56, 189, 248)))
                            .corner_radius(14.0),
                    )
                    .show(vctx, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(format!("{}", idx))
                                    .size(52.0)
                                    .strong()
                                    .color(egui::Color32::from_rgb(56, 189, 248)),
                            );
                            ui.label(
                                egui::RichText::new(&name)
                                    .size(15.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            );
                            ui.label(
                                egui::RichText::new(&spec)
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(160, 174, 192)),
                            );
                        });
                    });
            });
        }
    }
}

impl eframe::App for DesktopManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.start_minimized && !self.applied_initial_minimize {
            self.applied_initial_minimize = true;
            self.window_hidden.store(true, Ordering::SeqCst);
            self.startup_trim_at = None;
            crate::win32::trim_working_set();
            return;
        }

        if let Some(trim_at) = self.startup_trim_at {
            if Instant::now() >= trim_at {
                self.startup_trim_at = None;
                crate::win32::trim_working_set();
            }
        }

        // Intercept close button to minimize to system tray if configured
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.config.minimize_to_tray_on_close && !self.shutdown_clean.load(Ordering::SeqCst) {
                self.window_hidden.store(true, Ordering::SeqCst);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                crate::win32::trim_working_set();
                return;
            } else {
                self.blue_light_engine.shutdown();
                self.ddc_worker.shutdown();
            }
        }

        if self.window_hidden.load(Ordering::SeqCst) {
            self.sync_from_tray_bridge(ctx);
            return;
        }

        self.sync_from_tray_bridge(ctx);
        let ddc_ver = self.ddc_worker.version();
        if ddc_ver != self.last_ddc_version {
            self.ddc_states = self.ddc_worker.snapshot();
            self.last_ddc_version = ddc_ver;
        }
        self.blue_light_status = self.blue_light_engine.status();
        self.refresh_tray_menu_if_needed();

        if let Some(tray) = &self.tray {
            let state_str = if let Some(r) = &self.blue_light_status.disable_reason {
                r.label()
            } else {
                match self.config.blue_light.special_mode {
                    SpecialMode::Normal => {
                        format!("{:.0}K", self.blue_light_status.current_kelvin)
                    }
                    SpecialMode::Movie => "Movie Mode".to_string(),
                    SpecialMode::Darkroom => "Darkroom".to_string(),
                }
            };
            let tip = format!("Desktop Manager — Blue Light Filter: {}", state_str);
            if tip != self.last_tray_tooltip {
                tray.update_tooltip(&tip);
                self.last_tray_tooltip = tip;
            }
        }

        // Check 15-second safety revert expiration
        if let Some(pending) = &self.pending_revert {
            if Instant::now() >= pending.expires_at {
                self.revert_pending_display_changes();
            }
        }

        // Clear expired toast
        if let Some((_, until)) = &self.toast {
            if Instant::now() >= *until {
                self.toast = None;
            }
        }

        self.render_identify_viewports(ctx);
        crate::ui::render_app(ctx, self);

        let needs_fast_tick = self.pending_revert.is_some()
            || self.identify_until.is_some()
            || self.blue_light_status.preview_hour.is_some()
            || (self.blue_light_status.current_kelvin - self.blue_light_status.target_kelvin)
                .abs()
                > 1.0
            || self.toast.is_some()
            || self.startup_trim_at.is_some();

        if needs_fast_tick {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else {
            ctx.request_repaint_after(Duration::from_millis(2000));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.blue_light_engine.shutdown();
        self.ddc_worker.shutdown();
        let _ = self.config.save();
    }
}

pub fn execute_apply_profile(
    profile: &SavedProfile,
    live_monitors: &[MonitorInfo],
    config: &mut AppConfig,
    blue_light_engine: &BlueLightEngine,
    ddc_worker: &BrightnessWorker,
) -> Result<String, String> {
    if profile.include_layout || profile.include_mode {
        let mut changes = Vec::new();
        for live in live_monitors {
            if let Some(snap) = profile
                .monitors
                .iter()
                .find(|s| s.device_name == live.device_name || (!s.monitor_id.is_empty() && s.monitor_id == live.monitor_id))
            {
                changes.push(MonitorChange {
                    device_name: live.device_name.clone(),
                    x: if profile.include_layout { snap.x } else { live.x },
                    y: if profile.include_layout { snap.y } else { live.y },
                    width: if profile.include_mode { snap.width } else { live.width },
                    height: if profile.include_mode { snap.height } else { live.height },
                    refresh_rate: if profile.include_mode {
                        snap.refresh_rate
                    } else {
                        live.refresh_rate
                    },
                    orientation: if profile.include_mode {
                        snap.orientation
                    } else {
                        live.orientation
                    },
                    is_primary: if profile.include_layout {
                        snap.is_primary
                    } else {
                        live.is_primary
                    },
                });
            } else {
                changes.push(MonitorChange {
                    device_name: live.device_name.clone(),
                    x: live.x,
                    y: live.y,
                    width: live.width,
                    height: live.height,
                    refresh_rate: live.refresh_rate,
                    orientation: live.orientation,
                    is_primary: live.is_primary,
                });
            }
        }
        apply_display_changes(&changes)?;
    }

    if profile.include_brightness {
        for live in live_monitors {
            if let Some(snap) = profile
                .monitors
                .iter()
                .find(|s| s.device_name == live.device_name || (!s.monitor_id.is_empty() && s.monitor_id == live.monitor_id))
            {
                if let Some(b) = snap.ddc_brightness {
                    ddc_worker.set_brightness(live.device_name.clone(), b);
                }
                if let Some(c) = snap.ddc_contrast {
                    ddc_worker.set_contrast(live.device_name.clone(), c);
                }
                config
                    .software_brightness_per_monitor
                    .insert(live.device_name.clone(), snap.software_brightness);
                blue_light_engine.set_software_brightness(&live.device_name, snap.software_brightness);
            }
        }
    }

    if profile.include_blue_light {
        if let Some(bl) = &profile.blue_light {
            config.blue_light = bl.clone();
            blue_light_engine.update_settings(bl.clone(), true);
        }
    }

    if profile.include_icc {
        for live in live_monitors {
            if let Some(snap) = profile
                .monitors
                .iter()
                .find(|s| s.device_name == live.device_name || (!s.monitor_id.is_empty() && s.monitor_id == live.monitor_id))
            {
                if let Some(icc) = &snap.icc_profile {
                    let key = pick_effective_device_key(&live.device_key, &live.monitor_device_name);
                    let _ = set_default_profile(&key, icc);
                }
            }
        }
    }

    config.active_profile_id = Some(profile.id.clone());
    Ok(format!("Applied profile '{}'", profile.name))
}

fn handle_tray_command(
    cmd: TrayCommand,
    bridge: &Arc<Mutex<SharedTrayBridge>>,
    blue_light: &BlueLightEngine,
    ddc: &BrightnessWorker,
    shutdown_clean: &Arc<AtomicBool>,
) {
    let mut b = match bridge.lock() {
        Ok(b) => b,
        Err(_) => return,
    };

    match cmd {
        TrayCommand::ShowWindow => {}
        TrayCommand::ToggleBlueLight => {
            if blue_light.is_paused_temporarily() {
                blue_light.clear_temporary_disables();
                b.config.blue_light.enabled = true;
            } else {
                blue_light.toggle_enabled();
                b.config.blue_light.enabled = !b.config.blue_light.enabled;
            }
            b.dirty_from_tray = true;
            let _ = b.config.save();
        }
        TrayCommand::DisableOneHour => {
            blue_light.disable_for_one_hour();
            b.last_tray_message = Some("Blue light filter paused for 1 hour".to_string());
            b.dirty_from_tray = true;
        }
        TrayCommand::DisableUntilSunrise => {
            blue_light.disable_until_sunrise();
            b.last_tray_message = Some("Blue light filter paused until sunrise".to_string());
            b.dirty_from_tray = true;
        }
        TrayCommand::ToggleMovieMode => {
            let next = if b.config.blue_light.special_mode == SpecialMode::Movie {
                SpecialMode::Normal
            } else {
                SpecialMode::Movie
            };
            b.config.blue_light.special_mode = next;
            blue_light.set_special_mode(next);
            b.dirty_from_tray = true;
            let _ = b.config.save();
        }
        TrayCommand::ToggleDarkroomMode => {
            let next = if b.config.blue_light.special_mode == SpecialMode::Darkroom {
                SpecialMode::Normal
            } else {
                SpecialMode::Darkroom
            };
            b.config.blue_light.special_mode = next;
            blue_light.set_special_mode(next);
            b.dirty_from_tray = true;
            let _ = b.config.save();
        }
        TrayCommand::ApplyProfile(id) => {
            if let Some(profile) = b
                .config
                .saved_profiles
                .iter()
                .find(|p| p.id == id)
                .cloned()
            {
                let monitors = b.monitors.clone();
                match execute_apply_profile(&profile, &monitors, &mut b.config, blue_light, ddc) {
                    Ok(msg) => {
                        b.last_tray_message = Some(msg);
                        b.dirty_from_tray = true;
                        let _ = b.config.save();
                    }
                    Err(e) => {
                        b.last_tray_message = Some(format!("Tray profile error: {}", e));
                    }
                }
            }
        }
        TrayCommand::ExitApp => {
            shutdown_clean.store(true, Ordering::SeqCst);
            b.exit_requested = true;
        }
    }
}
