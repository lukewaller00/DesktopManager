use crate::app::DesktopManagerApp;
use crate::config::Orientation;
use crate::ui::layout_canvas::{auto_align_monitors, render_layout_canvas};
use crate::ui::{
    card_frame, icons, recessed_frame, semibold_font, widgets, ACCENT_AMBER, ACCENT_BLUE,
    ACCENT_GREEN, BG_RECESSED, BG_WIDGET, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui;
use std::time::{Duration, Instant};

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    // Page Header
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::section_header(
                ui,
                "Displays & Layout",
                Some("Arrange physical screens, refresh rates, and hardware brightness"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_action_button(ui, "Auto-Align", |p, r, c| icons::paint_align_icon(p, r, c)) {
                auto_align_monitors(&mut app.drafts);
            }
            if icon_action_button(ui, "Identify Monitors", |p, r, c| {
                icons::paint_identify_icon(p, r, c)
            }) {
                app.identify_until = Some(Instant::now() + Duration::from_secs(3));
            }
        });
    });
    ui.add_space(12.0);

    // Studio Layout Canvas Card
    card_frame().show(ui, |ui| {
        render_layout_canvas(ui, &mut app.drafts, &mut app.selected_monitor_idx);
        ui.add_space(12.0);

        let dirty = app.has_unsaved_display_changes();
        ui.horizontal(|ui| {
            if dirty {
                if ui
                    .add(widgets::primary_button("Apply Layout & Mode Changes", ACCENT_BLUE))
                    .clicked()
                {
                    app.apply_draft_changes();
                }
                if ui.add(widgets::secondary_button("Reset Unsaved")).clicked() {
                    app.reset_drafts();
                }
                ui.add_space(4.0);
                widgets::pill_badge(ui, "UNSAVED CHANGES • 15S REVERT SAFETY", ACCENT_AMBER);
            } else {
                ui.add_enabled(false, widgets::secondary_button("Layout Up to Date"));
                ui.label(
                    egui::RichText::new("No pending geometry or mode edits")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            }
        });
    });

    ui.add_space(14.0);

    if app.monitors.is_empty() || app.drafts.is_empty() {
        return;
    }

    // Modern Monitor Selector Strip
    ui.horizontal_wrapped(|ui| {
        for (i, d) in app.drafts.iter().enumerate() {
            let sel = i == app.selected_monitor_idx;
            let card_w = 215.0;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(card_w, 56.0), egui::Sense::click());
            let painter = ui.painter();

            let bg = if sel {
                ACCENT_BLUE.linear_multiply(0.16)
            } else if resp.hovered() {
                egui::Color32::from_rgb(24, 30, 44)
            } else {
                crate::ui::BG_CARD
            };

            painter.rect_filled(rect, 11.0, bg);

            // Mini display silhouette
            let icon_r = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 24.0, rect.center().y),
                egui::vec2(22.0, 22.0),
            );
            icons::paint_display_icon(
                painter,
                icon_r,
                if sel { ACCENT_BLUE } else { TEXT_SECONDARY },
            );

            // Title + Primary star
            painter.text(
                egui::pos2(rect.left() + 44.0, rect.top() + 19.0),
                egui::Align2::LEFT_CENTER,
                format!("{}. {}", i + 1, d.friendly_name),
                semibold_font(13.0),
                TEXT_PRIMARY,
            );
            painter.text(
                egui::pos2(rect.left() + 44.0, rect.top() + 37.0),
                egui::Align2::LEFT_CENTER,
                format!("{}×{} • {} Hz", d.width, d.height, d.refresh_rate),
                egui::FontId::monospace(11.0),
                TEXT_SECONDARY,
            );

            if d.is_primary {
                let star_r = egui::Rect::from_center_size(
                    egui::pos2(rect.right() - 16.0, rect.top() + 17.0),
                    egui::vec2(11.0, 11.0),
                );
                icons::paint_star_icon(painter, star_r, ACCENT_AMBER, true);
            }

            if resp.clicked() {
                app.selected_monitor_idx = i;
            }
        }
    });

    ui.add_space(12.0);

    let idx = app.selected_monitor_idx.min(app.drafts.len() - 1);
    let info = app.monitors[idx].clone();
    let ddc = app.ddc_states.get(&info.device_name).cloned().unwrap_or_default();

    // Selected Monitor Inspector + Brightness & Contrast Card
    ui.columns(2, |cols| {
        // Left Column: Display Mode & Geometry
        card_frame().show(&mut cols[0], |ui| {
            ui.set_min_height(265.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    widgets::card_title(
                        ui,
                        &format!("Monitor {} — {}", idx + 1, info.friendly_name),
                        Some(&format!("{} • {}", info.device_name, info.adapter_name)),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if app.drafts[idx].is_primary {
                        widgets::pill_badge(ui, "PRIMARY", ACCENT_AMBER);
                    }
                });
            });
            ui.add_space(12.0);

            let draft = &mut app.drafts[idx];
            let resolutions = draft.supported_resolutions(&info);
            let max_area = resolutions
                .iter()
                .map(|&(w, h)| (w as u64) * (h as u64))
                .max()
                .unwrap_or(0);

            egui::Grid::new("mon_mode_grid")
                .num_columns(2)
                .spacing([18.0, 12.0])
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Resolution")
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    let cur_res_label = format!("{} × {}", draft.width, draft.height);
                    egui::ComboBox::from_id_salt("res_combo")
                        .selected_text(cur_res_label)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for &(w, h) in &resolutions {
                                let is_native = (w as u64) * (h as u64) == max_area;
                                let text = if is_native {
                                    format!("{} × {}  (Native)", w, h)
                                } else {
                                    format!("{} × {}", w, h)
                                };
                                let selected = draft.width == w && draft.height == h;
                                if ui.selectable_label(selected, text).clicked() {
                                    draft.width = w;
                                    draft.height = h;
                                    let valid_hz = draft.supported_hz_for_res(&info, w, h);
                                    if !valid_hz.contains(&draft.refresh_rate) {
                                        if let Some(&best) = valid_hz.first() {
                                            draft.refresh_rate = best;
                                        }
                                    }
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(
                        egui::RichText::new("Refresh Rate")
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    let valid_hz = draft.supported_hz_for_res(&info, draft.width, draft.height);
                    egui::ComboBox::from_id_salt("hz_combo")
                        .selected_text(format!("{} Hz", draft.refresh_rate))
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for &hz in &valid_hz {
                                if ui
                                    .selectable_label(draft.refresh_rate == hz, format!("{} Hz", hz))
                                    .clicked()
                                {
                                    draft.refresh_rate = hz;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(
                        egui::RichText::new("Orientation")
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    egui::ComboBox::from_id_salt("orient_combo")
                        .selected_text(draft.orientation.label())
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for orient in Orientation::all() {
                                if ui
                                    .selectable_label(draft.orientation == orient, orient.label())
                                    .clicked()
                                {
                                    if draft.orientation.is_portrait() != orient.is_portrait() {
                                        std::mem::swap(&mut draft.width, &mut draft.height);
                                    }
                                    draft.orientation = orient;
                                }
                            }
                        });
                    ui.end_row();

                    ui.label(
                        egui::RichText::new("Coordinates")
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    egui::Frame::new()
                        .fill(BG_RECESSED)
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(7.0)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("X: {} px   Y: {} px", draft.x, draft.y))
                                    .font(egui::FontId::monospace(12.0))
                                    .color(TEXT_PRIMARY),
                            );
                        });
                    ui.end_row();
                });

            ui.add_space(14.0);
            if !app.drafts[idx].is_primary {
                if ui
                    .add(widgets::secondary_button("Set as Primary Display"))
                    .clicked()
                {
                    for (i, d) in app.drafts.iter_mut().enumerate() {
                        d.is_primary = i == idx;
                    }
                }
            }
        });

        // Right Column: Brightness & Contrast
        card_frame().show(&mut cols[1], |ui| {
            ui.set_min_height(265.0);
            ui.horizontal(|ui| {
                widgets::card_title(
                    ui,
                    "Brightness & Contrast",
                    Some("Hardware DDC/CI or software gamma dimming"),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if ddc.supported {
                        widgets::pill_badge(ui, "DDC/CI HARDWARE", ACCENT_GREEN);
                    } else {
                        widgets::pill_badge(ui, "SOFTWARE GAMMA", ACCENT_AMBER);
                    }
                });
            });
            ui.add_space(12.0);

            let force_soft = app
                .config
                .force_software_brightness
                .get(&info.device_name)
                .copied()
                .unwrap_or(false);

            if ddc.supported && !force_soft {
                let mut pct = if ddc.max > ddc.min {
                    ((ddc.current.saturating_sub(ddc.min)) * 100) / (ddc.max - ddc.min)
                } else {
                    ddc.current
                };
                ui.label(
                    egui::RichText::new("Hardware Brightness")
                        .font(semibold_font(12.5))
                        .color(TEXT_SECONDARY),
                );
                if widgets::modern_slider_u32(ui, &mut pct, 0..=100, ACCENT_BLUE, "%") {
                    app.ddc_worker
                        .set_brightness(info.device_name.clone(), pct);
                }

                if ddc.contrast_supported {
                    ui.add_space(8.0);
                    let mut cpct = if ddc.contrast_max > ddc.contrast_min {
                        ((ddc.contrast_current.saturating_sub(ddc.contrast_min)) * 100)
                            / (ddc.contrast_max - ddc.contrast_min)
                    } else {
                        ddc.contrast_current
                    };
                    ui.label(
                        egui::RichText::new("Hardware Contrast")
                            .font(semibold_font(12.5))
                            .color(TEXT_SECONDARY),
                    );
                    if widgets::modern_slider_u32(ui, &mut cpct, 0..=100, ACCENT_BLUE, "%") {
                        app.ddc_worker
                            .set_contrast(info.device_name.clone(), cpct);
                    }
                }
            } else {
                let cur_soft = app
                    .config
                    .software_brightness_per_monitor
                    .get(&info.device_name)
                    .copied()
                    .unwrap_or(1.0);
                let mut pct = (cur_soft * 100.0).round() as u32;
                ui.label(
                    egui::RichText::new("Software Gamma Brightness")
                        .font(semibold_font(12.5))
                        .color(TEXT_SECONDARY),
                );
                if widgets::modern_slider_u32(ui, &mut pct, 20..=100, ACCENT_AMBER, "%") {
                    let val = (pct as f32) / 100.0;
                    app.config
                        .software_brightness_per_monitor
                        .insert(info.device_name.clone(), val);
                    app.blue_light_engine
                        .set_software_brightness(&info.device_name, val);
                    app.save_config();
                }
                if let Some(err) = &ddc.last_error {
                    ui.label(egui::RichText::new(err).size(11.0).color(TEXT_MUTED));
                }
            }

            if ddc.supported {
                ui.add_space(8.0);
                let mut fsoft = force_soft;
                ui.horizontal(|ui| {
                    if widgets::toggle_switch(ui, &mut fsoft, ACCENT_AMBER).changed() {
                        app.config
                            .force_software_brightness
                            .insert(info.device_name.clone(), fsoft);
                        app.save_config();
                    }
                    ui.label(
                        egui::RichText::new("Use software gamma dimming instead of DDC/CI")
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                    );
                });
            }

            ui.add_space(12.0);
            recessed_frame().show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Sync Brightness Across All Displays")
                        .font(semibold_font(12.5))
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui(egui::vec2((ui.available_width() - 96.0).max(120.0), 26.0), |ui| {
                        widgets::modern_slider_u32(
                            ui,
                            &mut app.sync_brightness_value,
                            20..=100,
                            ACCENT_BLUE,
                            "%",
                        );
                    });
                    if ui.add(widgets::primary_button("Apply All", ACCENT_BLUE)).clicked() {
                        let pct = app.sync_brightness_value;
                        for m in &app.monitors {
                            let supports_ddc = app
                                .ddc_states
                                .get(&m.device_name)
                                .is_some_and(|s| s.supported);
                            let fsoft = app
                                .config
                                .force_software_brightness
                                .get(&m.device_name)
                                .copied()
                                .unwrap_or(false);
                            if supports_ddc && !fsoft {
                                app.ddc_worker.set_brightness(m.device_name.clone(), pct);
                            } else {
                                let val = (pct as f32) / 100.0;
                                app.config
                                    .software_brightness_per_monitor
                                    .insert(m.device_name.clone(), val);
                                app.blue_light_engine.set_software_brightness(&m.device_name, val);
                            }
                        }
                        app.save_config();
                        app.notify(format!("Synced all monitors to {}% brightness", pct));
                    }
                });
            });
        });
    });
}

fn icon_action_button(
    ui: &mut egui::Ui,
    label: &str,
    paint_icon: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) -> bool {
    let text_w = label.len() as f32 * 7.2 + 38.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(text_w, 32.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        8.0,
        if resp.hovered() {
            egui::Color32::from_rgb(34, 42, 60)
        } else {
            BG_WIDGET
        },
    );
    let icon_r = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 16.0, rect.center().y),
        egui::vec2(15.0, 15.0),
    );
    paint_icon(painter, icon_r, ACCENT_BLUE);
    painter.text(
        egui::pos2(rect.left() + 29.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        semibold_font(12.5),
        TEXT_PRIMARY,
    );
    resp.clicked()
}
