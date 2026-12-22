use crate::config::{AppConfig, SpecialMode};
use egui::ViewportCommand;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone)]
pub enum TrayCommand {
    ShowWindow,
    ToggleBlueLight,
    DisableOneHour,
    DisableUntilSunrise,
    ToggleMovieMode,
    ToggleDarkroomMode,
    ApplyProfile(String),
    ExitApp,
}

pub fn create_procedural_icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let cx = s * 0.5;
    let cy = s * 0.45;

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            let in_bezel = fx >= 2.0 && fx <= s - 2.0 && fy >= 3.0 && fy <= s - 6.0;
            let in_screen = fx >= 4.0 && fx <= s - 4.0 && fy >= 5.0 && fy <= s - 8.0;
            let in_stand_neck = (fx - cx).abs() <= 2.2 && fy > s - 6.0 && fy <= s - 3.0;
            let in_stand_base = (fx - cx).abs() <= 6.5 && fy > s - 3.5 && fy <= s - 1.5;

            if in_screen {
                let dx = fx - cx;
                let dy = fy - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < s * 0.22 {
                    rgba[idx] = 245;
                    rgba[idx + 1] = 178;
                    rgba[idx + 2] = 48;
                    rgba[idx + 3] = 255;
                } else if fy > cy + 1.0 {
                    rgba[idx] = 224;
                    rgba[idx + 1] = 112;
                    rgba[idx + 2] = 36;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 32;
                    rgba[idx + 1] = 104;
                    rgba[idx + 2] = 188;
                    rgba[idx + 3] = 255;
                }
            } else if in_bezel || in_stand_neck || in_stand_base {
                rgba[idx] = 215;
                rgba[idx + 1] = 222;
                rgba[idx + 2] = 235;
                rgba[idx + 3] = 255;
            } else {
                rgba[idx + 3] = 0;
            }
        }
    }
    rgba
}

pub fn load_eframe_icon() -> egui::IconData {
    let size = 32;
    egui::IconData {
        rgba: create_procedural_icon_rgba(size),
        width: size,
        height: size,
    }
}

struct MenuIds {
    open: MenuId,
    blue_light_toggle: MenuId,
    blue_light_1h: MenuId,
    blue_light_sunrise: MenuId,
    blue_light_movie: MenuId,
    blue_light_darkroom: MenuId,
    exit: MenuId,
    profiles: HashMap<MenuId, String>,
}

pub struct TrayManager {
    _tray_icon: TrayIcon,
    ids: Arc<Mutex<MenuIds>>,
}

impl TrayManager {
    pub fn new(
        config: &AppConfig,
        filter_paused_temp: bool,
        egui_ctx: egui::Context,
        on_command: Arc<dyn Fn(TrayCommand) + Send + Sync>,
    ) -> Result<Self, String> {
        let icon = Icon::from_rgba(create_procedural_icon_rgba(32), 32, 32)
            .map_err(|e| format!("Failed creating tray icon: {}", e))?;

        let (menu, ids) = build_menu(config, filter_paused_temp);
        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Desktop Manager — Display & Blue Light Control")
            .with_icon(icon)
            .build()
            .map_err(|e| format!("Failed building tray icon: {}", e))?;

        let ids_arc = Arc::new(Mutex::new(ids));
        let ids_bg = Arc::clone(&ids_arc);

        std::thread::Builder::new()
            .name("tray-event-listener".into())
            .spawn(move || {
                let menu_rx = MenuEvent::receiver();
                let tray_rx = TrayIconEvent::receiver();
                loop {
                    while let Ok(ev) = menu_rx.try_recv() {
                        let cmd = {
                            let guard = ids_bg.lock().unwrap();
                            if ev.id == guard.open {
                                Some(TrayCommand::ShowWindow)
                            } else if ev.id == guard.blue_light_toggle {
                                Some(TrayCommand::ToggleBlueLight)
                            } else if ev.id == guard.blue_light_1h {
                                Some(TrayCommand::DisableOneHour)
                            } else if ev.id == guard.blue_light_sunrise {
                                Some(TrayCommand::DisableUntilSunrise)
                            } else if ev.id == guard.blue_light_movie {
                                Some(TrayCommand::ToggleMovieMode)
                            } else if ev.id == guard.blue_light_darkroom {
                                Some(TrayCommand::ToggleDarkroomMode)
                            } else if ev.id == guard.exit {
                                Some(TrayCommand::ExitApp)
                            } else {
                                guard
                                    .profiles
                                    .get(&ev.id)
                                    .cloned()
                                    .map(TrayCommand::ApplyProfile)
                            }
                        };
                        if let Some(c) = cmd {
                            dispatch_cmd(c, &egui_ctx, &on_command);
                        }
                    }

                    while let Ok(ev) = tray_rx.try_recv() {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                        | TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        } = ev
                        {
                            dispatch_cmd(TrayCommand::ShowWindow, &egui_ctx, &on_command);
                        }
                    }

                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            })
            .map_err(|e| format!("Failed spawning tray listener: {}", e))?;

        Ok(Self {
            _tray_icon: tray_icon,
            ids: ids_arc,
        })
    }

    pub fn rebuild_menu(&self, config: &AppConfig, filter_paused_temp: bool) {
        let (menu, new_ids) = build_menu(config, filter_paused_temp);
        if let Ok(mut g) = self.ids.lock() {
            *g = new_ids;
        }
        self._tray_icon.set_menu(Some(Box::new(menu)));
    }

    pub fn update_tooltip(&self, text: &str) {
        let _ = self._tray_icon.set_tooltip(Some(text));
    }
}

fn dispatch_cmd(
    cmd: TrayCommand,
    ctx: &egui::Context,
    on_command: &Arc<dyn Fn(TrayCommand) + Send + Sync>,
) {
    match &cmd {
        TrayCommand::ShowWindow => {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        TrayCommand::ExitApp => {
            on_command(cmd);
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Close);
            ctx.request_repaint();
            return;
        }
        _ => {}
    }
    on_command(cmd);
    ctx.request_repaint();
}

fn build_menu(config: &AppConfig, filter_paused_temp: bool) -> (Menu, MenuIds) {
    let menu = Menu::new();
    let open_item = MenuItem::new("Open Desktop Manager", true, None);
    let _ = menu.append(&open_item);
    let _ = menu.append(&PredefinedMenuItem::separator());

    let profile_sub = Submenu::new("Quick Switch Profile", true);
    let mut profiles_map = HashMap::new();
    if config.saved_profiles.is_empty() {
        let empty_item = MenuItem::new("(No saved profiles yet)", false, None);
        let _ = profile_sub.append(&empty_item);
    } else {
        for p in &config.saved_profiles {
            let is_active = config.active_profile_id.as_deref() == Some(p.id.as_str());
            let item = CheckMenuItem::new(&p.name, true, is_active, None);
            profiles_map.insert(item.id().clone(), p.id.clone());
            let _ = profile_sub.append(&item);
        }
    }
    let _ = menu.append(&profile_sub);
    let _ = menu.append(&PredefinedMenuItem::separator());

    let filter_label = if !config.blue_light.enabled {
        "Enable Blue Light Filter"
    } else if filter_paused_temp {
        "Resume Blue Light Filter (Clear Pause)"
    } else {
        "Disable Blue Light Filter"
    };
    let blue_light_toggle = MenuItem::new(filter_label, true, None);
    let blue_light_1h = MenuItem::new("Disable for 1 Hour", true, None);
    let blue_light_sunrise = MenuItem::new("Disable Until Sunrise", true, None);
    let blue_light_movie = CheckMenuItem::new(
        "Movie Mode",
        true,
        config.blue_light.special_mode == SpecialMode::Movie,
        None,
    );
    let blue_light_darkroom = CheckMenuItem::new(
        "Darkroom Mode",
        true,
        config.blue_light.special_mode == SpecialMode::Darkroom,
        None,
    );

    let _ = menu.append(&blue_light_toggle);
    let _ = menu.append(&blue_light_1h);
    let _ = menu.append(&blue_light_sunrise);
    let _ = menu.append(&blue_light_movie);
    let _ = menu.append(&blue_light_darkroom);
    let _ = menu.append(&PredefinedMenuItem::separator());

    let exit_item = MenuItem::new("Exit (Restore Gamma)", true, None);
    let _ = menu.append(&exit_item);

    let ids = MenuIds {
        open: open_item.id().clone(),
        blue_light_toggle: blue_light_toggle.id().clone(),
        blue_light_1h: blue_light_1h.id().clone(),
        blue_light_sunrise: blue_light_sunrise.id().clone(),
        blue_light_movie: blue_light_movie.id().clone(),
        blue_light_darkroom: blue_light_darkroom.id().clone(),
        exit: exit_item.id().clone(),
        profiles: profiles_map,
    };

    (menu, ids)
}
