use crate::app::DesktopManagerApp;
use crate::config::SpecialMode;
use crate::ui::icons;
use crate::ui::tokens::*;
use crate::ui::widgets;
use eframe::egui;
use std::time::{Duration, Instant};

pub const QUICK_MENU_TITLE: &str = "Desktop Manager Quick Access";
pub const QUICK_MENU_WIDTH: f32 = 348.0;

pub struct QuickMenuState {
    pub anchor_px: (i32, i32),
    pub opened_at: Instant,
    pub saw_focus: bool,
    pub focused_once: bool,
}

impl QuickMenuState {
    pub fn new(anchor_px: (i32, i32)) -> Self {
        Self {
            anchor_px,
            opened_at: Instant::now(),
            saw_focus: false,
            focused_once: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickMenuAction {
    KeepOpen,
    Close,
    OpenMainApp,
    ExitApp,
}

pub fn estimate_height(app: &DesktopManagerApp) -> f32 {
    let base = 312.0;
    let monitors_h = app.monitors.len().max(1) as f32 * 62.0;
    let profiles_h = if app.config.saved_profiles.is_empty() {
        0.0
    } else {
        76.0
    };
    (base + monitors_h + profiles_h).clamp(320.0, 680.0)
}

pub fn render_quick_menu(
    vctx: &egui::Context,
    app: &mut DesktopManagerApp,
    state: &mut QuickMenuState,
) -> QuickMenuAction {
    let mut action = QuickMenuAction::KeepOpen;

    let paused = app.blue_light_engine.is_paused_temporarily();
    let filter_on = app.config.blue_light.enabled;
    let mode = app.config.blue_light.special_mode;

    let (badge_text, badge_color) = if !filter_on {
        ("OFF".to_string(), TEXT_MUTED)
    } else if paused {
        ("PAUSED".to_string(), ACCENT_AMBER)
    } else {
        match mode {
            SpecialMode::Movie => ("MOVIE".to_string(), ACCENT_INDIGO),
            SpecialMode::Darkroom => ("DARKROOM".to_string(), ACCENT_RED),
            SpecialMode::Normal => (
                format!("{:.0} K", app.blue_light_status.current_kelvin),
                ACCENT_AMBER,
            ),
        }
    };

    let outer = egui::Frame::new()
        .fill(SURFACE_OVERLAY)
        .stroke(egui::Stroke::new(1.0_f32, TONAL_RIM_OVERLAY))
        .inner_margin(egui::Margin {
            left: SPACE_4 as i8,
            right: SPACE_4 as i8,
            top: SPACE_4 as i8,
            bottom: SPACE_2 as i8,
        });

    let footer_frame = egui::Frame::new()
        .fill(SURFACE_FOOTER_STRIP)
        .stroke(egui::Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(SPACE_4 as i8, SPACE_3 as i8));

    let card = || {
        egui::Frame::new()
            .fill(SURFACE_CARD)
            .stroke(egui::Stroke::NONE)
            .corner_radius(RADIUS_LG)
            .inner_margin(egui::Margin::same(SPACE_3 as i8))
    };

    // Pinned footer ensures Open App and Quit App are always visible regardless of monitor/profile count.
    egui::TopBottomPanel::bottom("quick_menu_footer")
        .show_separator_line(false)
        .frame(footer_frame)
        .show(vctx, |ui| {
            ui.horizontal(|ui| {
                if widgets::compact_secondary_button(ui, "Open App").clicked() {
                    action = QuickMenuAction::OpenMainApp;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::danger_button(ui, "Quit App")
                        .on_hover_text(
                            "Restore monitor gamma and shut down Desktop Manager completely",
                        )
                        .clicked()
                    {
                        action = QuickMenuAction::ExitApp;
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(outer)
        .show(vctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                let (logo_rect, _) =
                    ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                icons::paint_logo(ui.painter(), logo_rect);
                ui.add_space(SPACE_2);
                ui.label(
                    egui::RichText::new("Quick Access")
                        .font(font_card_title())
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    widgets::pill_badge(ui, &badge_text, badge_color);
                });
            });

            ui.add_space(SPACE_3);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Blue Light Filter Card
            card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            egui::RichText::new("Blue Light Filter")
                                .font(font_semibold(13.0))
                                .color(TEXT_PRIMARY),
                        );
                        let sub = if !filter_on {
                            "Disabled — native color temperature".to_string()
                        } else if paused {
                            if let Some(r) = &app.blue_light_status.disable_reason {
                                r.label().to_string()
                            } else {
                                "Temporarily paused".to_string()
                            }
                        } else {
                            match mode {
                                SpecialMode::Movie => "Movie mode active".to_string(),
                                SpecialMode::Darkroom => "Darkroom red-shift active".to_string(),
                                SpecialMode::Normal => {
                                    format!(
                                        "Target {:.0} K ({})",
                                        app.blue_light_status.target_kelvin,
                                        app.blue_light_status.phase.label()
                                    )
                                }
                            }
                        };
                        ui.label(
                            egui::RichText::new(sub)
                                .font(font_caption())
                                .color(TEXT_SECONDARY),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut enabled = filter_on && !paused;
                        if widgets::toggle_switch(ui, &mut enabled, ACCENT_AMBER).changed() {
                            if enabled {
                                app.blue_light_engine.clear_temporary_disables();
                                app.config.blue_light.enabled = true;
                            } else {
                                app.config.blue_light.enabled = false;
                            }
                            app.sync_blue_light_settings(true);
                        }
                    });
                });

                ui.add_space(SPACE_3);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_2;
                    let pause_btn = if paused {
                        widgets::compact_primary_button(ui, "Resume", ACCENT_AMBER)
                    } else {
                        widgets::compact_secondary_button(ui, "1h Pause")
                    };
                    if pause_btn.clicked() {
                        if paused {
                            app.blue_light_engine.clear_temporary_disables();
                        } else {
                            app.blue_light_engine.disable_for_one_hour();
                        }
                    }

                    let movie_btn = if mode == SpecialMode::Movie {
                        widgets::compact_primary_button(ui, "Movie", ACCENT_INDIGO)
                    } else {
                        widgets::compact_secondary_button(ui, "Movie")
                    };
                    if movie_btn.clicked() {
                        let next = if mode == SpecialMode::Movie {
                            SpecialMode::Normal
                        } else {
                            SpecialMode::Movie
                        };
                        app.config.blue_light.special_mode = next;
                        app.sync_blue_light_settings(true);
                    }

                    let dark_btn = if mode == SpecialMode::Darkroom {
                        widgets::compact_primary_button(ui, "Darkroom", ACCENT_RED)
                    } else {
                        widgets::compact_secondary_button(ui, "Darkroom")
                    };
                    if dark_btn.clicked() {
                        let next = if mode == SpecialMode::Darkroom {
                            SpecialMode::Normal
                        } else {
                            SpecialMode::Darkroom
                        };
                        app.config.blue_light.special_mode = next;
                        app.sync_blue_light_settings(true);
                    }
                });
            });

            ui.add_space(SPACE_3);

            // Display Brightness Card
            card().show(ui, |ui| {
                ui.horizontal(|ui| {
                    widgets::eyebrow(ui, "DISPLAY BRIGHTNESS");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::ghost_button(ui, "Refresh").clicked() {
                            app.ddc_worker.refresh_all();
                        }
                    });
                });
                ui.add_space(SPACE_2);

                let monitors: Vec<(usize, String, String)> = app
                    .monitors
                    .iter()
                    .map(|m| (m.index, m.device_name.clone(), m.friendly_name.clone()))
                    .collect();

                if monitors.is_empty() {
                    ui.label(
                        egui::RichText::new("No active displays detected")
                            .font(font_caption())
                            .color(TEXT_MUTED),
                    );
                }

                for (i, (mon_idx, dev_name, friendly)) in monitors.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(SPACE_2);
                    }

                    let ddc_info = app.ddc_states.get(dev_name).map(|s| {
                        (s.supported, s.min, s.current, s.max)
                    });
                    let (ddc_supported, ddc_min, ddc_cur, ddc_max) =
                        ddc_info.unwrap_or((false, 0, 100, 100));
                    let force_soft = app
                        .config
                        .force_software_brightness
                        .get(dev_name)
                        .copied()
                        .unwrap_or(false);
                    let use_ddc = ddc_supported && !force_soft;

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}. {}", mon_idx, friendly))
                                .font(font_label())
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if use_ddc {
                                widgets::pill_badge(ui, "DDC", ACCENT_GREEN);
                            } else {
                                widgets::pill_badge(ui, "SW", ACCENT_AMBER);
                            }
                        });
                    });

                    if use_ddc {
                        let mut pct = if ddc_max > ddc_min {
                            ((ddc_cur.saturating_sub(ddc_min)) * 100) / (ddc_max - ddc_min)
                        } else {
                            ddc_cur.min(100)
                        };
                        if widgets::modern_slider_u32(ui, &mut pct, 0..=100, ACCENT_PRIMARY, "%") {
                            app.ddc_worker.set_brightness(dev_name.clone(), pct);
                            if let Some(st) = app.ddc_states.get_mut(dev_name) {
                                st.current = if st.max > st.min {
                                    st.min + ((st.max - st.min) * pct) / 100
                                } else {
                                    pct
                                };
                            }
                        }
                    } else {
                        let cur_soft = app
                            .config
                            .software_brightness_per_monitor
                            .get(dev_name)
                            .copied()
                            .unwrap_or(1.0);
                        let mut pct = (cur_soft * 100.0).round().clamp(20.0, 100.0) as u32;
                        if widgets::modern_slider_u32(ui, &mut pct, 20..=100, ACCENT_AMBER, "%") {
                            let val = (pct as f32) / 100.0;
                            app.config
                                .software_brightness_per_monitor
                                .insert(dev_name.clone(), val);
                            app.blue_light_engine
                                .set_software_brightness(dev_name, val);
                            app.save_config();
                        }
                    }
                }
            });

            // Saved Profiles Card (only when saved profiles exist)
            if !app.config.saved_profiles.is_empty() {
                ui.add_space(SPACE_3);
                let active_id = app.config.active_profile_id.clone();
                let profiles: Vec<(String, String)> = app
                    .config
                    .saved_profiles
                    .iter()
                    .map(|p| (p.id.clone(), p.name.clone()))
                    .collect();
                let mut apply_id: Option<String> = None;

                card().show(ui, |ui| {
                    widgets::eyebrow(ui, "PROFILES");
                    ui.add_space(SPACE_2);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(SPACE_2, SPACE_2);
                        for (pid, pname) in &profiles {
                            let is_active = active_id.as_deref() == Some(pid.as_str());
                            let btn = if is_active {
                                widgets::compact_primary_button(ui, pname, ACCENT_PRIMARY)
                            } else {
                                widgets::compact_secondary_button(ui, pname)
                            };
                            if btn.clicked() {
                                apply_id = Some(pid.clone());
                            }
                        }
                    });
                });

                    if let Some(id) = apply_id {
                        app.apply_profile_by_id(&id);
                    }
                }
                });
        });

    // Focus once on open so clicking outside cleanly fires focus-loss auto-dismiss.
    if !state.focused_once {
        state.focused_once = true;
        state.opened_at = Instant::now();
        vctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        crate::win32::focus_window_by_title(QUICK_MENU_TITLE);
    }

    let focused = vctx.input(|i| i.viewport().focused).unwrap_or(false);
    if focused {
        state.saw_focus = true;
    }

    if action == QuickMenuAction::KeepOpen {
        let esc = vctx.input(|i| i.key_pressed(egui::Key::Escape));
        let close_req = vctx.input(|i| i.viewport().close_requested());
        let using_ptr = vctx.is_using_pointer();

        if close_req {
            action = QuickMenuAction::Close;
        } else if !using_ptr
            && (esc
                || (state.saw_focus && !focused)
                || (!state.saw_focus
                    && state.opened_at.elapsed() > Duration::from_millis(800)
                    && !focused))
        {
            action = QuickMenuAction::Close;
        }
    }

    action
}
