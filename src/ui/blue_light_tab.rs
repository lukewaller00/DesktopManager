use crate::app::DesktopManagerApp;
use crate::config::{ScheduleMode, SpecialMode, TransitionSpeed};
use crate::blue_light::color_temp::kelvin_to_preview_rgb_u8;
use crate::blue_light::solar::{
    compute_target_kelvin_and_phase, current_local_hour_and_offset, format_hour, CITY_PRESETS,
};
use crate::ui::{
    card_frame, icons, recessed_frame, semibold_font, widgets, ACCENT_AMBER, ACCENT_BLUE,
    ACCENT_GREEN, ACCENT_RED, BG_RECESSED, BG_WIDGET, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui;
use std::sync::Arc;

struct ColorTempPreset {
    name: &'static str,
    day: u32,
    sunset: u32,
    bedtime: u32,
}

const COLOR_TEMP_PRESETS: &[ColorTempPreset] = &[
    ColorTempPreset { name: "Recommended", day: 6500, sunset: 3400, bedtime: 1900 },
    ColorTempPreset { name: "Classic Warm", day: 6500, sunset: 3400, bedtime: 3400 },
    ColorTempPreset { name: "Reduce Eyestrain", day: 5500, sunset: 3400, bedtime: 2300 },
    ColorTempPreset { name: "Working Late", day: 6500, sunset: 4200, bedtime: 2700 },
    ColorTempPreset { name: "Far From Equator", day: 6500, sunset: 4000, bedtime: 1900 },
    ColorTempPreset { name: "Candlelight", day: 5000, sunset: 2700, bedtime: 1500 },
];

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    let mut changed = false;
    let mut instant = false;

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
            if preview_cycle_button(ui, previewing) {
                if previewing {
                    app.blue_light_engine.stop_24h_preview();
                } else {
                    app.blue_light_engine.start_24h_preview();
                }
            }
        });
    });
    ui.add_space(12.0);

    // 1. Hero Solar Curve Card
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            let [r, g, b] = kelvin_to_preview_rgb_u8(
                app.blue_light_status.current_kelvin,
                app.config.blue_light.special_mode,
            );
            let swatch = egui::Color32::from_rgb(r, g, b);
            let (orb_rect, _) =
                ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(orb_rect.center(), 13.0, swatch.linear_multiply(0.28));
            ui.painter().circle_filled(orb_rect.center(), 8.0, swatch);

            ui.label(
                egui::RichText::new(format!("{:.0} K", app.blue_light_status.current_kelvin))
                    .font(egui::FontId::monospace(24.0))
                    .color(TEXT_PRIMARY),
            );
            widgets::pill_badge(ui, app.blue_light_status.phase.label(), swatch);

            if let Some(reason) = &app.blue_light_status.disable_reason {
                widgets::pill_badge(ui, &reason.label(), ACCENT_AMBER);
            } else if (app.blue_light_status.current_kelvin - app.blue_light_status.target_kelvin).abs() > 30.0
            {
                ui.label(
                    egui::RichText::new(format!("→ {:.0} K", app.blue_light_status.target_kelvin))
                        .font(egui::FontId::monospace(12.5))
                        .color(TEXT_MUTED),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::toggle_switch(ui, &mut app.config.blue_light.enabled, ACCENT_AMBER).changed()
                {
                    if app.config.blue_light.enabled {
                        app.blue_light_engine.clear_temporary_disables();
                    }
                    changed = true;
                    instant = true;
                }
                ui.label(
                    egui::RichText::new(if app.config.blue_light.enabled {
                        "Filter Active"
                    } else {
                        "Filter Off"
                    })
                    .font(semibold_font(12.5))
                    .color(if app.config.blue_light.enabled {
                        TEXT_PRIMARY
                    } else {
                        TEXT_MUTED
                    }),
                );
            });
        });

        ui.add_space(12.0);
        render_solar_curve(ui, app);
        ui.add_space(12.0);

        // Toolbar: Pause Actions + Segmented Special Mode
        ui.horizontal_wrapped(|ui| {
            let paused = app.blue_light_engine.is_paused_temporarily();
            if paused {
                if ui
                    .add(widgets::primary_button("Resume Filter Now", ACCENT_GREEN))
                    .clicked()
                {
                    app.blue_light_engine.clear_temporary_disables();
                    app.config.blue_light.enabled = true;
                }
            } else {
                if ui
                    .add(widgets::secondary_button("Disable for 1 Hour"))
                    .clicked()
                {
                    app.blue_light_engine.disable_for_one_hour();
                    app.notify("Blue light filter paused for 1 hour");
                }
                if ui
                    .add(widgets::secondary_button("Disable Until Sunrise"))
                    .clicked()
                {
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
                        (SpecialMode::Normal, SpecialMode::Normal.label()),
                        (SpecialMode::Movie, SpecialMode::Movie.label()),
                        (SpecialMode::Darkroom, SpecialMode::Darkroom.label()),
                    ],
                    ACCENT_AMBER,
                ) {
                    app.config.blue_light.special_mode = mode;
                    changed = true;
                    instant = true;
                }
            });
        });

        if app.blue_light_status.extended_gamma_limited && !app.blue_light_status.extended_gamma_registry_enabled
        {
            ui.add_space(8.0);
            recessed_frame().show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Windows clamped extreme gamma curves (<1900K / Darkroom) because HKLM\\...\\ICM\\GdiIcmGammaRange is not set to 256.",
                    )
                    .size(11.5)
                    .color(ACCENT_AMBER),
                );
            });
        }
    });

    ui.add_space(12.0);

    // 2. Color Temperatures + Schedule & Location
    ui.columns(2, |cols| {
        // Left: Color Temperatures & Presets
        card_frame().show(&mut cols[0], |ui| {
            ui.set_min_height(285.0);
            widgets::card_title(
                ui,
                "Color Temperatures",
                Some("Set warmth targets for daytime, sunset, and bedtime"),
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                for p in COLOR_TEMP_PRESETS {
                    let is_match = app.config.blue_light.day_kelvin == p.day
                        && app.config.blue_light.sunset_kelvin == p.sunset
                        && app.config.blue_light.bedtime_kelvin == p.bedtime;
                    let btn = egui::Button::new(
                        egui::RichText::new(p.name)
                            .font(semibold_font(11.5))
                            .color(if is_match { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                    )
                    .fill(if is_match {
                        ACCENT_AMBER.linear_multiply(0.22)
                    } else {
                        BG_RECESSED
                    })
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(12.0)
                    .min_size(egui::vec2(0.0, 26.0));
                    if ui.add(btn).clicked() {
                        app.config.blue_light.day_kelvin = p.day;
                        app.config.blue_light.sunset_kelvin = p.sunset;
                        app.config.blue_light.bedtime_kelvin = p.bedtime;
                        changed = true;
                        instant = true;
                    }
                }
            });

            ui.add_space(14.0);

            if widgets::kelvin_gradient_slider(ui, "Daytime", &mut app.config.blue_light.day_kelvin) {
                changed = true;
                instant = true;
            }
            ui.add_space(4.0);
            if widgets::kelvin_gradient_slider(ui, "Sunset", &mut app.config.blue_light.sunset_kelvin) {
                changed = true;
                instant = true;
            }
            ui.add_space(4.0);
            if widgets::kelvin_gradient_slider(ui, "Bedtime", &mut app.config.blue_light.bedtime_kelvin)
            {
                changed = true;
                instant = true;
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Transition Speed")
                        .font(semibold_font(12.5))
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
                        ACCENT_BLUE,
                    ) {
                        app.config.blue_light.transition_speed = spd;
                        changed = true;
                    }
                });
            });
        });

        // Right: Schedule & Location
        card_frame().show(&mut cols[1], |ui| {
            ui.set_min_height(285.0);
            widgets::card_title(
                ui,
                "Schedule & Location",
                Some("Sync transitions with local sunrise, sunset, and wake time"),
            );
            ui.add_space(10.0);

            let mut mode_tag = match app.config.blue_light.schedule_mode {
                ScheduleMode::Solar { .. } => 0u8,
                ScheduleMode::Manual { .. } => 1u8,
                ScheduleMode::Fixed { .. } => 2u8,
            };

            if widgets::segmented_control(
                ui,
                &mut mode_tag,
                &[(0, "Solar"), (1, "Manual Hours"), (2, "Fixed Kelvin")],
                ACCENT_BLUE,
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

            ui.add_space(12.0);

            match &mut app.config.blue_light.schedule_mode {
                ScheduleMode::Solar {
                    latitude,
                    longitude,
                    city_name,
                } => {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Location")
                                .font(semibold_font(12.5))
                                .color(TEXT_SECONDARY),
                        );
                        egui::ComboBox::from_id_salt("city_preset_combo")
                            .selected_text(city_name.as_str())
                            .width(210.0)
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
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Lat:").size(12.0).color(TEXT_MUTED));
                        if ui
                            .add(egui::DragValue::new(latitude).range(-89.0..=89.0).speed(0.1))
                            .changed()
                        {
                            *city_name = "Custom Coordinates".to_string();
                            changed = true;
                            instant = true;
                        }
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Lon:").size(12.0).color(TEXT_MUTED));
                        if ui
                            .add(egui::DragValue::new(longitude).range(-180.0..=180.0).speed(0.1))
                            .changed()
                        {
                            *city_name = "Custom Coordinates".to_string();
                            changed = true;
                            instant = true;
                        }
                    });

                    ui.add_space(8.0);
                    recessed_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            widgets::pill_badge(
                                ui,
                                &format!("Sunrise {}", format_hour(app.blue_light_status.sunrise_hour)),
                                ACCENT_BLUE,
                            );
                            widgets::pill_badge(
                                ui,
                                &format!("Sunset {}", format_hour(app.blue_light_status.sunset_hour)),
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
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    let sr_lbl = format_hour(*sunrise_hour);
                    if widgets::modern_slider_f32(
                        ui,
                        sunrise_hour,
                        4.0..=11.0,
                        0.25,
                        ACCENT_BLUE,
                        &sr_lbl,
                    ) {
                        changed = true;
                        instant = true;
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Sunset Hour")
                            .font(semibold_font(12.5))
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
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    if widgets::kelvin_gradient_slider(ui, "Fixed", kelvin) {
                        changed = true;
                        instant = true;
                    }
                }
            }

            if mode_tag != 2 {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Wake Time")
                        .font(semibold_font(12.5))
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
                    .size(11.5)
                    .color(TEXT_MUTED),
                );
            }
        });
    });

    ui.add_space(12.0);

    // 3. Smart Auto-Pause & Per-Monitor Exclusions
    card_frame().show(ui, |ui| {
        widgets::card_title(
            ui,
            "Smart Auto-Pause & Monitor Scope",
            Some("Automatically suspend blue light filtering for games, color work, or specific displays"),
        );
        ui.add_space(10.0);

        ui.columns(2, |cols| {
            // Left: App Exclusions
            cols[0].vertical(|ui| {
                if widgets::setting_toggle_row(
                    ui,
                    "Pause in Fullscreen Apps & Games",
                    "Restores native colors while a fullscreen window is active",
                    &mut app.config.blue_light.disable_fullscreen,
                    ACCENT_BLUE,
                ) {
                    changed = true;
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_excluded_app_input)
                            .desired_width(180.0)
                            .hint_text("Exclude process (e.g. photoshop.exe)"),
                    );
                    if ui.add(widgets::secondary_button("Add")).clicked() {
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
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Active app: {}", fg))
                                .font(egui::FontId::monospace(11.5))
                                .color(TEXT_MUTED),
                        );
                        if !app
                            .config
                            .blue_light
                            .disabled_apps
                            .iter()
                            .any(|a| a.eq_ignore_ascii_case(fg))
                        {
                            if ui.small_button(format!("+ Exclude {}", fg)).clicked() {
                                app.config.blue_light.disabled_apps.push(fg.clone());
                                changed = true;
                            }
                        }
                    });
                }

                if !app.config.blue_light.disabled_apps.is_empty() {
                    ui.add_space(6.0);
                    let mut remove_idx = None;
                    ui.horizontal_wrapped(|ui| {
                        for (i, exe) in app.config.blue_light.disabled_apps.iter().enumerate() {
                            let chip = egui::Button::new(
                                egui::RichText::new(format!("{}  ×", exe))
                                    .font(egui::FontId::monospace(11.5))
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(BG_RECESSED)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(12.0);
                            if ui.add(chip).clicked() {
                                remove_idx = Some(i);
                            }
                        }
                    });
                    if let Some(i) = remove_idx {
                        app.config.blue_light.disabled_apps.remove(i);
                        changed = true;
                    }
                }
            });

            // Right: Per-monitor switches
            cols[1].vertical(|ui| {
                ui.label(
                    egui::RichText::new("Target Displays")
                        .font(semibold_font(13.0))
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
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
                    ui.add_space(4.0);
                }
            });
        });
    });

    if changed {
        app.sync_blue_light_settings(instant);
    }
}

fn preview_cycle_button(ui: &mut egui::Ui, previewing: bool) -> bool {
    let label = if previewing {
        "Stop 24h Preview"
    } else {
        "Preview 24h Cycle"
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(154.0, 32.0), egui::Sense::click());
    let painter = ui.painter();
    let accent = if previewing { ACCENT_GREEN } else { ACCENT_AMBER };
    painter.rect_filled(
        rect,
        8.0,
        if previewing {
            accent.linear_multiply(0.20)
        } else if resp.hovered() {
            egui::Color32::from_rgb(34, 42, 60)
        } else {
            BG_WIDGET
        },
    );
    let icon_r = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 17.0, rect.center().y),
        egui::vec2(12.0, 12.0),
    );
    icons::paint_play_stop_icon(painter, icon_r, accent, previewing);
    painter.text(
        egui::pos2(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        semibold_font(12.5),
        TEXT_PRIMARY,
    );
    resp.clicked()
}

fn render_solar_curve(ui: &mut egui::Ui, app: &DesktopManagerApp) {
    let desired = egui::vec2(ui.available_width(), 175.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 11.0, egui::Color32::from_rgb(12, 15, 22));

    let (date, real_hour, tz_offset) = current_local_hour_and_offset();
    let plot = rect.shrink2(egui::vec2(44.0, 24.0));

    let hour_to_x = |h: f32| plot.left() + (h.clamp(0.0, 24.0) / 24.0) * plot.width();
    let kelvin_to_y = |k: f32| {
        let t = ((k - 1200.0) / (6500.0 - 1200.0)).clamp(0.0, 1.0);
        plot.bottom() - t * plot.height()
    };

    // Subtle Kelvin reference labels (no gridlines)
    for ref_k in [6500u32, 3400, 1900] {
        let y = kelvin_to_y(ref_k as f32);
        painter.text(
            egui::pos2(plot.left() - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            format!("{}K", ref_k),
            egui::FontId::monospace(9.5),
            TEXT_MUTED,
        );
    }

    // Sample 96 points across 0..24h
    let steps = 96usize;
    let mut pts = Vec::with_capacity(steps + 1);
    let mut cols = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let h = (i as f32 / steps as f32) * 24.0;
        let (k, _) = compute_target_kelvin_and_phase(&app.config.blue_light, date, h, tz_offset);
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
        painter.line_segment([pts[i], pts[i + 1]], egui::Stroke::new(7.0, glow_c));
        painter.line_segment([pts[i], pts[i + 1]], egui::Stroke::new(2.5, c));
    }

    // Sunrise / Sunset markers
    let sr_x = hour_to_x(app.blue_light_status.sunrise_hour);
    let ss_x = hour_to_x(app.blue_light_status.sunset_hour);
    painter.add(egui::Shape::dashed_line(
        &[egui::pos2(sr_x, plot.top()), egui::pos2(sr_x, plot.bottom())],
        egui::Stroke::new(1.0, ACCENT_BLUE.linear_multiply(0.45)),
        4.0,
        4.0,
    ));
    painter.add(egui::Shape::dashed_line(
        &[egui::pos2(ss_x, plot.top()), egui::pos2(ss_x, plot.bottom())],
        egui::Stroke::new(1.0, ACCENT_AMBER.linear_multiply(0.45)),
        4.0,
        4.0,
    ));
    painter.text(
        egui::pos2(sr_x, rect.top() + 8.0),
        egui::Align2::CENTER_TOP,
        format!("Sunrise {}", format_hour(app.blue_light_status.sunrise_hour)),
        egui::FontId::proportional(10.0),
        ACCENT_BLUE,
    );
    painter.text(
        egui::pos2(ss_x, rect.top() + 8.0),
        egui::Align2::CENTER_TOP,
        format!("Sunset {}", format_hour(app.blue_light_status.sunset_hour)),
        egui::FontId::proportional(10.0),
        ACCENT_AMBER,
    );

    // Hour axis labels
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
            egui::FontId::monospace(10.0),
            TEXT_MUTED,
        );
    }

    // Live / Preview vertical marker & glowing orb
    let active_h = app.blue_light_status.preview_hour.unwrap_or(real_hour);
    let now_x = hour_to_x(active_h);
    let (now_k, _) = compute_target_kelvin_and_phase(&app.config.blue_light, date, active_h, tz_offset);
    let now_y = kelvin_to_y(now_k);
    let marker_col = if app.blue_light_status.preview_hour.is_some() {
        ACCENT_GREEN
    } else if app.blue_light_status.effective_active {
        ACCENT_BLUE
    } else {
        ACCENT_RED
    };

    painter.line_segment(
        [egui::pos2(now_x, plot.top()), egui::pos2(now_x, plot.bottom())],
        egui::Stroke::new(1.5, marker_col.linear_multiply(0.8)),
    );
    painter.circle_filled(
        egui::pos2(now_x, now_y),
        9.0,
        marker_col.linear_multiply(0.32),
    );
    painter.circle_filled(egui::pos2(now_x, now_y), 4.5, egui::Color32::WHITE);
    painter.circle_stroke(
        egui::pos2(now_x, now_y),
        4.5,
        egui::Stroke::new(1.5, marker_col),
    );

    // Interactive Hover Scrubbing Tooltip (clean dot + borderless floating pill)
    if let Some(hover_pos) = resp.hover_pos() {
        if plot.contains(hover_pos) {
            let h = ((hover_pos.x - plot.left()) / plot.width() * 24.0).clamp(0.0, 24.0);
            let (hk, _) = compute_target_kelvin_and_phase(&app.config.blue_light, date, h, tz_offset);
            let hy = kelvin_to_y(hk);
            let hx = hour_to_x(h);

            painter.circle_filled(egui::pos2(hx, hy), 7.5, ACCENT_BLUE.linear_multiply(0.28));
            painter.circle_filled(egui::pos2(hx, hy), 4.0, TEXT_PRIMARY);

            let tip_txt = format!("{}  •  {:.0} K", format_hour(h), hk);
            let tip_x = hx.clamp(rect.left() + 68.0, rect.right() - 68.0);
            let tip_r = egui::Rect::from_center_size(
                egui::pos2(tip_x, plot.top() + 12.0),
                egui::vec2(126.0, 20.0),
            );
            painter.rect_filled(tip_r, 6.0, egui::Color32::from_rgb(20, 26, 40));
            painter.text(
                tip_r.center(),
                egui::Align2::CENTER_CENTER,
                tip_txt,
                egui::FontId::monospace(10.5),
                TEXT_PRIMARY,
            );
        }
    }
}
