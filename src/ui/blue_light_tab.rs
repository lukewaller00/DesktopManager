use crate::app::DesktopManagerApp;
use crate::blue_light::color_temp::kelvin_to_preview_rgb_u8;
use crate::blue_light::solar::{
    compute_target_kelvin_and_phase, current_local_hour_and_offset, format_hour, CITY_PRESETS,
};
use crate::config::{ScheduleMode, SpecialMode, TransitionSpeed};
use crate::ui::tokens::*;
use crate::ui::{card_frame, icons, recessed_frame, widgets};
use eframe::egui;
use std::sync::Arc;

struct ColorTempPreset {
    name: &'static str,
    day: u32,
    sunset: u32,
    bedtime: u32,
}

const COLOR_TEMP_PRESETS: &[ColorTempPreset] = &[
    ColorTempPreset {
        name: "Recommended",
        day: 6500,
        sunset: 3400,
        bedtime: 1900,
    },
    ColorTempPreset {
        name: "Classic Warm",
        day: 6500,
        sunset: 3400,
        bedtime: 3400,
    },
    ColorTempPreset {
        name: "Reduce Eyestrain",
        day: 5500,
        sunset: 3400,
        bedtime: 2300,
    },
    ColorTempPreset {
        name: "Working Late",
        day: 6500,
        sunset: 4200,
        bedtime: 2700,
    },
    ColorTempPreset {
        name: "Far From Equator",
        day: 6500,
        sunset: 4000,
        bedtime: 1900,
    },
    ColorTempPreset {
        name: "Candlelight",
        day: 5000,
        sunset: 2700,
        bedtime: 1500,
    },
];

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    let mut changed = false;
    let mut instant = false;
    let gutter = grid_gutter(ui.ctx());
    let compact = is_compact(ui.ctx());

    // Header
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::section_header(
                ui,
                "Blue Light Filter",
                Some("Circadian color temperature curve, solar twilight timing, and app rules"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let previewing = app.blue_light_status.preview_hour.is_some();
            let accent = if previewing {
                ACCENT_GREEN
            } else {
                ACCENT_AMBER
            };
            let label = if previewing {
                "Stop 24h Preview"
            } else {
                "Preview 24h Cycle"
            };
            if widgets::icon_secondary_button(
                ui,
                label,
                accent,
                previewing.then_some(ACCENT_GREEN),
                |p, r, c| icons::paint_play_stop_icon(p, r, c, previewing),
            )
            .clicked()
            {
                if previewing {
                    app.blue_light_engine.stop_24h_preview();
                } else {
                    app.blue_light_engine.start_24h_preview();
                }
            }
        });
    });
    ui.add_space(SPACE_4);

    // Card 1: Hero Solar Curve
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_2;
            let [r, g, b] = kelvin_to_preview_rgb_u8(
                app.blue_light_status.current_kelvin,
                app.config.blue_light.special_mode,
            );
            let swatch = egui::Color32::from_rgb(r, g, b);
            let (orb_rect, _) =
                ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(orb_rect.center(), 15.0, swatch.linear_multiply(0.26));
            ui.painter().circle_filled(orb_rect.center(), 9.0, swatch);

            ui.add_space(SPACE_1);
            ui.label(
                egui::RichText::new(format!("{:.0} K", app.blue_light_status.current_kelvin))
                    .font(font_hero_mono())
                    .color(TEXT_PRIMARY),
            );
            widgets::pill_badge(ui, app.blue_light_status.phase.label(), swatch);

            if let Some(reason) = &app.blue_light_status.disable_reason {
                widgets::pill_badge(ui, &reason.label(), ACCENT_AMBER);
            } else if (app.blue_light_status.current_kelvin - app.blue_light_status.target_kelvin)
                .abs()
                > 30.0
            {
                ui.label(
                    egui::RichText::new(format!("→ {:.0} K", app.blue_light_status.target_kelvin))
                        .font(font_mono_md())
                        .color(TEXT_MUTED),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::toggle_switch(ui, &mut app.config.blue_light.enabled, ACCENT_AMBER)
                    .changed()
                {
                    if app.config.blue_light.enabled {
                        app.blue_light_engine.clear_temporary_disables();
                    }
                    changed = true;
                    instant = true;
                }
                ui.label(
                    egui::RichText::new(if app.config.blue_light.enabled {
                        "Active"
                    } else {
                        "Off"
                    })
                    .font(font_label())
                    .color(if app.config.blue_light.enabled {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    }),
                );
            });
        });

        ui.add_space(SPACE_4);
        render_solar_curve(ui, app);
        ui.add_space(SPACE_3);

        // Action Toolbar Row
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_2;
            let paused = app.blue_light_engine.is_paused_temporarily();
            if paused {
                if widgets::primary_button(ui, "Resume Filter", ACCENT_GREEN).clicked() {
                    app.blue_light_engine.clear_temporary_disables();
                    app.config.blue_light.enabled = true;
                }
            } else {
                if widgets::secondary_button(ui, "Pause 1 Hour").clicked() {
                    app.blue_light_engine.disable_for_one_hour();
                    app.notify("Blue light filter paused for 1 hour");
                }
                if widgets::secondary_button(ui, "Pause Until Sunrise").clicked() {
                    app.blue_light_engine.disable_until_sunrise();
                    app.notify("Blue light filter paused until sunrise");
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut mode = app.config.blue_light.special_mode;
                if widgets::segmented_control(
                    ui,
                    &mut mode,
                    &[
                        (SpecialMode::Normal, "Normal"),
                        (SpecialMode::Movie, "Movie"),
                        (SpecialMode::Darkroom, "Darkroom"),
                    ],
                    ACCENT_AMBER,
                ) {
                    app.config.blue_light.special_mode = mode;
                    changed = true;
                    instant = true;
                }
            });
        });

        if app.blue_light_status.extended_gamma_limited
            && !app.blue_light_status.extended_gamma_registry_enabled
        {
            ui.add_space(SPACE_3);
            recessed_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (d, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(d.center(), 3.5, ACCENT_AMBER);
                    ui.label(
                        egui::RichText::new(
                            "Windows clamped extreme gamma curves (<1900K / Darkroom) because HKLM\\...\\ICM\\GdiIcmGammaRange is not set to 256.",
                        )
                        .font(font_caption())
                        .color(ACCENT_AMBER),
                    );
                });
            });
        }
    });

    ui.add_space(SPACE_4);

    // Row 2: Color Temperatures + Schedule & Location
    widgets::two_col_grid(ui, gutter, |ui, col| {
        if col == 0 {
            card_frame().show(ui, |ui| {
                ui.set_min_height(312.0);
                widgets::card_title(
                    ui,
                    "Color Temperatures",
                    Some("Set warmth targets for daytime, sunset, and bedtime"),
                );
                ui.add_space(SPACE_3);

                // Uniform preset grid: 3×2 standard, 2×3 compact
                let cols_n = if compact { 2 } else { 3 };
                let avail_w = ui.available_width();
                let cell_w = ((avail_w - SPACE_2 * (cols_n - 1) as f32) / cols_n as f32)
                    .floor()
                    .max(96.0);
                for row in COLOR_TEMP_PRESETS.chunks(cols_n) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_2;
                        for p in row {
                            let is_match = app.config.blue_light.day_kelvin == p.day
                                && app.config.blue_light.sunset_kelvin == p.sunset
                                && app.config.blue_light.bedtime_kelvin == p.bedtime;
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(cell_w, 30.0),
                                egui::Sense::click(),
                            );
                            let bg = if is_match {
                                ACCENT_AMBER.linear_multiply(0.18)
                            } else if resp.hovered() {
                                SURFACE_CONTROL_HOVER
                            } else {
                                SURFACE_RECESSED
                            };
                            ui.painter().rect_filled(rect, RADIUS_MD, bg);
                            let fg = if is_match || resp.hovered() {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            };
                            let font = if is_match {
                                font_semibold(12.0)
                            } else {
                                font_caption()
                            };
                            let g = ui.painter().layout_no_wrap(p.name.to_owned(), font, fg);
                            ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);

                            if resp.clicked() {
                                app.config.blue_light.day_kelvin = p.day;
                                app.config.blue_light.sunset_kelvin = p.sunset;
                                app.config.blue_light.bedtime_kelvin = p.bedtime;
                                changed = true;
                                instant = true;
                            }
                        }
                    });
                    ui.add_space(SPACE_2);
                }

                ui.add_space(SPACE_2);

                if widgets::kelvin_gradient_slider(
                    ui,
                    "Daytime",
                    &mut app.config.blue_light.day_kelvin,
                ) {
                    changed = true;
                    instant = true;
                }
                ui.add_space(SPACE_2);
                if widgets::kelvin_gradient_slider(
                    ui,
                    "Sunset",
                    &mut app.config.blue_light.sunset_kelvin,
                ) {
                    changed = true;
                    instant = true;
                }
                ui.add_space(SPACE_2);
                if widgets::kelvin_gradient_slider(
                    ui,
                    "Bedtime",
                    &mut app.config.blue_light.bedtime_kelvin,
                ) {
                    changed = true;
                    instant = true;
                }

                ui.add_space(SPACE_4);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Transition Speed")
                            .font(font_label())
                            .color(TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut spd = app.config.blue_light.transition_speed;
                        if widgets::segmented_control(
                            ui,
                            &mut spd,
                            &[
                                (TransitionSpeed::Fast, TransitionSpeed::Fast.label()),
                                (TransitionSpeed::Slow, TransitionSpeed::Slow.label()),
                            ],
                            ACCENT_PRIMARY,
                        ) {
                            app.config.blue_light.transition_speed = spd;
                            changed = true;
                        }
                    });
                });
            });
        } else {
            card_frame().show(ui, |ui| {
                ui.set_min_height(312.0);
                widgets::card_title(
                    ui,
                    "Schedule & Location",
                    Some("Sync transitions with local sunrise, sunset, and wake time"),
                );
                ui.add_space(SPACE_3);

                let mut mode_tag = match app.config.blue_light.schedule_mode {
                    ScheduleMode::Solar { .. } => 0u8,
                    ScheduleMode::Manual { .. } => 1u8,
                    ScheduleMode::Fixed { .. } => 2u8,
                };

                if widgets::segmented_control(
                    ui,
                    &mut mode_tag,
                    &[(0, "Solar"), (1, "Manual"), (2, "Fixed")],
                    ACCENT_PRIMARY,
                ) {
                    app.config.blue_light.schedule_mode = match mode_tag {
                        0 => ScheduleMode::default(),
                        1 => ScheduleMode::Manual {
                            sunrise_hour: 6.5,
                            sunset_hour: 19.0,
                        },
                        _ => ScheduleMode::Fixed {
                            kelvin: app.config.blue_light.sunset_kelvin,
                        },
                    };
                    changed = true;
                    instant = true;
                }

                ui.add_space(SPACE_4);

                match &mut app.config.blue_light.schedule_mode {
                    ScheduleMode::Solar {
                        latitude,
                        longitude,
                        city_name,
                    } => {
                        ui.label(
                            egui::RichText::new("Location")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        egui::ComboBox::from_id_salt("city_preset_combo")
                            .selected_text(city_name.as_str())
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for preset in CITY_PRESETS {
                                    if ui
                                        .selectable_label(*city_name == preset.name, preset.name)
                                        .clicked()
                                    {
                                        *latitude = preset.latitude;
                                        *longitude = preset.longitude;
                                        *city_name = preset.name.to_string();
                                        changed = true;
                                        instant = true;
                                    }
                                }
                            });

                        ui.add_space(SPACE_2);
                        widgets::two_col_grid(ui, SPACE_2, |ui, col| {
                            if col == 0 {
                                egui::Frame::new()
                                    .fill(SURFACE_RECESSED)
                                    .stroke(egui::Stroke::NONE)
                                    .corner_radius(RADIUS_MD)
                                    .inner_margin(egui::Margin::symmetric(SPACE_3 as i8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("Lat")
                                                    .font(font_micro())
                                                    .color(TEXT_MUTED),
                                            );
                                            if ui
                                                .add(
                                                    egui::DragValue::new(latitude)
                                                        .range(-89.0..=89.0)
                                                        .speed(0.1),
                                                )
                                                .changed()
                                            {
                                                *city_name = "Custom Coordinates".to_string();
                                                changed = true;
                                                instant = true;
                                            }
                                        });
                                    });
                            } else {
                                egui::Frame::new()
                                    .fill(SURFACE_RECESSED)
                                    .stroke(egui::Stroke::NONE)
                                    .corner_radius(RADIUS_MD)
                                    .inner_margin(egui::Margin::symmetric(SPACE_3 as i8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("Lon")
                                                    .font(font_micro())
                                                    .color(TEXT_MUTED),
                                            );
                                            if ui
                                                .add(
                                                    egui::DragValue::new(longitude)
                                                        .range(-180.0..=180.0)
                                                        .speed(0.1),
                                                )
                                                .changed()
                                            {
                                                *city_name = "Custom Coordinates".to_string();
                                                changed = true;
                                                instant = true;
                                            }
                                        });
                                    });
                            }
                        });

                        ui.add_space(SPACE_3);
                        recessed_frame().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                widgets::pill_badge(
                                    ui,
                                    &format!(
                                        "Sunrise {}",
                                        format_hour(app.blue_light_status.sunrise_hour)
                                    ),
                                    ACCENT_PRIMARY,
                                );
                                widgets::pill_badge(
                                    ui,
                                    &format!(
                                        "Sunset {}",
                                        format_hour(app.blue_light_status.sunset_hour)
                                    ),
                                    ACCENT_AMBER,
                                );
                            });
                        });
                    }
                    ScheduleMode::Manual {
                        sunrise_hour,
                        sunset_hour,
                    } => {
                        ui.label(
                            egui::RichText::new("Sunrise Hour")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        let sr_lbl = format_hour(*sunrise_hour);
                        if widgets::modern_slider_f32(
                            ui,
                            sunrise_hour,
                            4.0..=11.0,
                            0.25,
                            ACCENT_PRIMARY,
                            &sr_lbl,
                        ) {
                            changed = true;
                            instant = true;
                        }
                        ui.add_space(SPACE_3);
                        ui.label(
                            egui::RichText::new("Sunset Hour")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        let ss_lbl = format_hour(*sunset_hour);
                        if widgets::modern_slider_f32(
                            ui,
                            sunset_hour,
                            15.0..=23.0,
                            0.25,
                            ACCENT_AMBER,
                            &ss_lbl,
                        ) {
                            changed = true;
                            instant = true;
                        }
                    }
                    ScheduleMode::Fixed { kelvin } => {
                        ui.label(
                            egui::RichText::new("Constant Color Temperature")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        if widgets::kelvin_gradient_slider(ui, "Fixed", kelvin) {
                            changed = true;
                            instant = true;
                        }
                    }
                }

                if mode_tag != 2 {
                    ui.add_space(SPACE_4);
                    ui.label(
                        egui::RichText::new("Wake Time")
                            .font(font_label())
                            .color(TEXT_SECONDARY),
                    );
                    let wake_lbl = format_hour(app.config.blue_light.wake_hour);
                    if widgets::modern_slider_f32(
                        ui,
                        &mut app.config.blue_light.wake_hour,
                        4.0..=12.0,
                        0.25,
                        ACCENT_AMBER,
                        &wake_lbl,
                    ) {
                        changed = true;
                        instant = true;
                    }
                    let bed_start = (app.config.blue_light.wake_hour - 9.0).rem_euclid(24.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Bedtime warmth begins at {} (9h before wake)",
                            format_hour(bed_start)
                        ))
                        .font(font_caption())
                        .color(TEXT_MUTED),
                    );
                }
            });
        }
    });

    ui.add_space(SPACE_4);

    // Card 3: Smart Auto-Pause & Monitor Scope
    card_frame().show(ui, |ui| {
        widgets::card_title(
            ui,
            "Auto-Pause & Monitor Scope",
            Some("Automatically suspend filtering for games, color work, or specific displays"),
        );
        ui.add_space(SPACE_4);

        widgets::two_col_grid(ui, gutter, |ui, col| {
            if col == 0 {
                widgets::eyebrow(ui, "APPLICATION RULES");
                ui.add_space(SPACE_2);

                if widgets::setting_toggle_row(
                    ui,
                    "Pause in Fullscreen Apps & Games",
                    "Restores native colors while a fullscreen window is active",
                    &mut app.config.blue_light.disable_fullscreen,
                    ACCENT_PRIMARY,
                ) {
                    changed = true;
                }

                ui.add_space(SPACE_3);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_2;
                    let input_w = (ui.available_width() - 72.0).max(120.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_excluded_app_input)
                            .desired_width(input_w)
                            .hint_text("Exclude process (e.g. photoshop.exe)"),
                    );
                    if widgets::secondary_button(ui, "Add").clicked() {
                        let trimmed = app.new_excluded_app_input.trim().to_ascii_lowercase();
                        if !trimmed.is_empty()
                            && !app
                                .config
                                .blue_light
                                .disabled_apps
                                .iter()
                                .any(|a| a == &trimmed)
                        {
                            app.config.blue_light.disabled_apps.push(trimmed);
                            app.new_excluded_app_input.clear();
                            changed = true;
                        }
                    }
                });

                if let Some(fg) = &app.blue_light_status.foreground.exe_name {
                    ui.add_space(SPACE_2);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Active: {}", fg))
                                .font(font_mono_sm())
                                .color(TEXT_MUTED),
                        );
                        if !app
                            .config
                            .blue_light
                            .disabled_apps
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(fg))
                        {
                            if widgets::ghost_button(ui, &format!("+ Exclude {}", fg)).clicked() {
                                app.config.blue_light.disabled_apps.push(fg.clone());
                                changed = true;
                            }
                        }
                    });
                }

                if !app.config.blue_light.disabled_apps.is_empty() {
                    ui.add_space(SPACE_2);
                    let mut remove_idx = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(SPACE_2, SPACE_1);
                        for (i, exe) in app.config.blue_light.disabled_apps.iter().enumerate() {
                            if removable_app_chip(ui, exe) {
                                remove_idx = Some(i);
                            }
                        }
                    });
                    if let Some(i) = remove_idx {
                        app.config.blue_light.disabled_apps.remove(i);
                        changed = true;
                    }
                }
            } else {
                widgets::eyebrow(ui, "DISPLAY SCOPE");
                ui.add_space(SPACE_2);

                for m in &app.monitors {
                    let is_excluded = app
                        .config
                        .blue_light
                        .excluded_monitors
                        .iter()
                        .any(|d| d.eq_ignore_ascii_case(&m.device_name));
                    let mut include = !is_excluded;
                    if widgets::setting_toggle_row(
                        ui,
                        &format!("{}. {}", m.index, m.friendly_name),
                        &format!("{} • {}×{}", m.device_name, m.width, m.height),
                        &mut include,
                        ACCENT_AMBER,
                    ) {
                        if include {
                            app.config
                                .blue_light
                                .excluded_monitors
                                .retain(|d| !d.eq_ignore_ascii_case(&m.device_name));
                        } else {
                            app.config
                                .blue_light
                                .excluded_monitors
                                .push(m.device_name.clone());
                        }
                        changed = true;
                        instant = true;
                    }
                    ui.add_space(SPACE_2);
                }
            }
        });
    });

    if changed {
        app.sync_blue_light_settings(instant);
    }
}

fn removable_app_chip(ui: &mut egui::Ui, exe: &str) -> bool {
    let font = font_mono_sm();
    let label = format!("{}  ×", exe);
    let galley = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), TEXT_PRIMARY);
    let desired = egui::vec2((galley.size().x + 20.0).ceil(), 26.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let bg = if resp.hovered() {
        ACCENT_RED.linear_multiply(0.18)
    } else {
        SURFACE_RECESSED
    };
    ui.painter().rect_filled(rect, RADIUS_PILL, bg);
    let fg = if resp.hovered() {
        ACCENT_RED
    } else {
        TEXT_PRIMARY
    };
    let g = ui.painter().layout_no_wrap(label, font, fg);
    ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);
    resp.clicked()
}

fn render_solar_curve(ui: &mut egui::Ui, app: &DesktopManagerApp) {
    let desired = egui::vec2(ui.available_width(), 192.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, RADIUS_XL, SURFACE_RECESSED);

    let (doy, real_hour, tz_offset) = current_local_hour_and_offset();
    // Dedicated 24px top annotation band, 24px bottom axis band, 44px left Kelvin axis
    let plot = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 44.0, rect.top() + 26.0),
        egui::pos2(rect.right() - SPACE_4, rect.bottom() - 26.0),
    );

    let hour_to_x = |h: f32| plot.left() + (h.clamp(0.0, 24.0) / 24.0) * plot.width();
    let kelvin_to_y = |k: f32| {
        let t = ((k - 1200.0) / (6500.0 - 1200.0)).clamp(0.0, 1.0);
        plot.bottom() - t * plot.height()
    };

    // Left Kelvin labels (no harsh horizontal lines)
    for ref_k in [6500u32, 3400, 1900] {
        let y = kelvin_to_y(ref_k as f32);
        painter.text(
            egui::pos2(plot.left() - SPACE_2, y),
            egui::Align2::RIGHT_CENTER,
            format!("{}K", ref_k),
            font_mono_sm(),
            TEXT_MUTED,
        );
    }

    let steps = 96usize;
    let mut pts = Vec::with_capacity(steps + 1);
    let mut cols = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let h = (i as f32 / steps as f32) * 24.0;
        let (k, _) = compute_target_kelvin_and_phase(&app.config.blue_light, doy, h, tz_offset);
        let [r, g, b] = kelvin_to_preview_rgb_u8(k, app.config.blue_light.special_mode);
        pts.push(egui::pos2(hour_to_x(h), kelvin_to_y(k)));
        cols.push(egui::Color32::from_rgb(r, g, b));
    }

    // GPU-shaded luminous area fill beneath curve
    let mut area_mesh = egui::Mesh::default();
    for i in 0..=steps {
        let c = cols[i];
        let top_col = egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 68);
        let bot_col = egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 4);
        area_mesh.vertices.push(egui::epaint::Vertex {
            pos: pts[i],
            uv: egui::epaint::WHITE_UV,
            color: top_col,
        });
        area_mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(pts[i].x, plot.bottom()),
            uv: egui::epaint::WHITE_UV,
            color: bot_col,
        });
    }
    for i in 0..steps {
        let base = (i * 2) as u32;
        area_mesh.add_triangle(base, base + 2, base + 3);
        area_mesh.add_triangle(base, base + 3, base + 1);
    }
    painter.add(egui::Shape::Mesh(Arc::new(area_mesh)));

    // Double-pass glowing curve stroke
    for i in 0..steps {
        let c = cols[i];
        let glow_c = egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 45);
        painter.line_segment([pts[i], pts[i + 1]], egui::Stroke::new(7.0_f32, glow_c));
        painter.line_segment([pts[i], pts[i + 1]], egui::Stroke::new(2.5_f32, c));
    }

    // Sunrise / Sunset markers inside dedicated top annotation band
    let sr_x = hour_to_x(app.blue_light_status.sunrise_hour);
    let ss_x = hour_to_x(app.blue_light_status.sunset_hour);
    painter.add(egui::Shape::dashed_line(
        &[egui::pos2(sr_x, plot.top()), egui::pos2(sr_x, plot.bottom())],
        egui::Stroke::new(1.0_f32, ACCENT_PRIMARY.linear_multiply(0.40)),
        4.0,
        4.0,
    ));
    painter.add(egui::Shape::dashed_line(
        &[egui::pos2(ss_x, plot.top()), egui::pos2(ss_x, plot.bottom())],
        egui::Stroke::new(1.0_f32, ACCENT_AMBER.linear_multiply(0.40)),
        4.0,
        4.0,
    ));

    let too_close = (ss_x - sr_x).abs() < 116.0;
    let sr_txt = if too_close {
        format!("↑ {}", format_hour(app.blue_light_status.sunrise_hour))
    } else {
        format!("Sunrise {}", format_hour(app.blue_light_status.sunrise_hour))
    };
    let ss_txt = if too_close {
        format!("↓ {}", format_hour(app.blue_light_status.sunset_hour))
    } else {
        format!("Sunset {}", format_hour(app.blue_light_status.sunset_hour))
    };
    painter.text(
        egui::pos2(sr_x.clamp(plot.left() + 42.0, plot.right() - 42.0), rect.top() + 8.0),
        egui::Align2::CENTER_TOP,
        sr_txt,
        font_micro(),
        ACCENT_PRIMARY,
    );
    painter.text(
        egui::pos2(ss_x.clamp(plot.left() + 42.0, plot.right() - 42.0), rect.top() + 8.0),
        egui::Align2::CENTER_TOP,
        ss_txt,
        font_micro(),
        ACCENT_AMBER,
    );

    // Bottom time-axis labels
    for h in [0, 4, 8, 12, 16, 20, 24] {
        let x = hour_to_x(h as f32);
        let txt = match h {
            0 | 24 => "12a",
            4 => "4a",
            8 => "8a",
            12 => "12p",
            16 => "4p",
            20 => "8p",
            _ => "",
        };
        painter.text(
            egui::pos2(x, rect.bottom() - 6.0),
            egui::Align2::CENTER_BOTTOM,
            txt,
            font_mono_sm(),
            TEXT_MUTED,
        );
    }

    // Live / Preview indicator orb
    let active_h = app.blue_light_status.preview_hour.unwrap_or(real_hour);
    let now_x = hour_to_x(active_h);
    let (now_k, _) = compute_target_kelvin_and_phase(&app.config.blue_light, doy, active_h, tz_offset);
    let now_y = kelvin_to_y(now_k);
    let marker_col = if app.blue_light_status.preview_hour.is_some() {
        ACCENT_GREEN
    } else if app.blue_light_status.effective_active {
        ACCENT_PRIMARY
    } else {
        ACCENT_RED
    };

    painter.line_segment(
        [egui::pos2(now_x, plot.top()), egui::pos2(now_x, plot.bottom())],
        egui::Stroke::new(1.5_f32, marker_col.linear_multiply(0.75)),
    );
    painter.circle_filled(
        egui::pos2(now_x, now_y),
        9.0,
        marker_col.linear_multiply(0.30),
    );
    painter.circle_filled(egui::pos2(now_x, now_y), 4.5, TEXT_PRIMARY);
    painter.circle_filled(egui::pos2(now_x, now_y), 2.5, marker_col);

    // Dynamic curve-anchored hover scrub tooltip (avoids colliding with top annotations)
    if let Some(hover_pos) = resp.hover_pos() {
        if plot.contains(hover_pos) {
            let h = ((hover_pos.x - plot.left()) / plot.width() * 24.0).clamp(0.0, 24.0);
            let (hk, _) =
                compute_target_kelvin_and_phase(&app.config.blue_light, doy, h, tz_offset);
            let hy = kelvin_to_y(hk);
            let hx = hour_to_x(h);

            painter.circle_filled(egui::pos2(hx, hy), 7.5, ACCENT_PRIMARY.linear_multiply(0.28));
            painter.circle_filled(egui::pos2(hx, hy), 4.0, TEXT_PRIMARY);

            let tip_txt = format!("{}  •  {:.0} K", format_hour(h), hk);
            let tip_x = hx.clamp(plot.left() + 64.0, plot.right() - 64.0);
            let tip_y = if hy - 28.0 < plot.top() + 8.0 {
                (hy + 22.0).min(plot.bottom() - 12.0)
            } else {
                hy - 22.0
            };
            let tip_r = egui::Rect::from_center_size(egui::pos2(tip_x, tip_y), egui::vec2(126.0, 22.0));
            painter.rect_filled(tip_r, RADIUS_SM, SURFACE_OVERLAY);
            painter.rect_stroke(
                tip_r,
                RADIUS_SM,
                egui::Stroke::new(1.0_f32, TONAL_RIM_OVERLAY),
                egui::StrokeKind::Inside,
            );
            painter.text(
                tip_r.center(),
                egui::Align2::CENTER_CENTER,
                tip_txt,
                font_mono_sm(),
                TEXT_PRIMARY,
            );
        }
    }
}
