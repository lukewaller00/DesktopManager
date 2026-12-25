use crate::app::DesktopManagerApp;
use crate::config::Orientation;
use crate::ui::layout_canvas::{auto_align_monitors, render_layout_canvas};
use crate::ui::tokens::*;
use crate::ui::{card_frame, icons, recessed_frame, widgets};
use eframe::egui;
use std::time::{Duration, Instant};

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    let gutter = grid_gutter(ui.ctx());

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
            ui.spacing_mut().item_spacing.x = SPACE_2;
            if widgets::icon_secondary_button(ui, "Auto-Align", ACCENT_PRIMARY, None, |p, r, c| {
                icons::paint_align_icon(p, r, c)
            })
            .clicked()
            {
                auto_align_monitors(&mut app.drafts);
            }
            if widgets::icon_secondary_button(
                ui,
                "Identify Monitors",
                ACCENT_PRIMARY,
                None,
                |p, r, c| icons::paint_identify_icon(p, r, c),
            )
            .clicked()
            {
                app.identify_until = Some(Instant::now() + Duration::from_secs(3));
            }
        });
    });
    ui.add_space(SPACE_4);

    // Card 1: Arrangement Stage
    card_frame().show(ui, |ui| {
        render_layout_canvas(ui, &mut app.drafts, &mut app.selected_monitor_idx);
        ui.add_space(SPACE_3);

        let dirty = app.has_unsaved_display_changes();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE_2;
            if dirty {
                if widgets::primary_button(ui, "Apply Layout & Mode", ACCENT_PRIMARY).clicked() {
                    app.apply_draft_changes();
                }
                if widgets::secondary_button(ui, "Reset").clicked() {
                    app.reset_drafts();
                }
                widgets::pill_badge(ui, "UNSAVED • 15S SAFETY REVERT", ACCENT_AMBER);
            } else {
                let (d, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(d.center(), 3.5, ACCENT_GREEN);
                ui.label(
                    egui::RichText::new("All display geometry and modes are synced")
                        .font(font_caption())
                        .color(TEXT_MUTED),
                );
            }
        });
    });

    ui.add_space(SPACE_4);

    if app.monitors.is_empty() || app.drafts.is_empty() {
        return;
    }

    // Shared Monitor Selector Strip
    let meta_strings: Vec<String> = app
        .drafts
        .iter()
        .map(|d| format!("{}×{} • {} Hz", d.width, d.height, d.refresh_rate))
        .collect();
    let selector_items: Vec<widgets::MonitorSelectorItem<'_>> = app
        .drafts
        .iter()
        .enumerate()
        .map(|(i, d)| widgets::MonitorSelectorItem {
            index: i + 1,
            name: &d.friendly_name,
            meta: &meta_strings[i],
            is_primary: d.is_primary,
        })
        .collect();
    widgets::monitor_selector_strip(
        ui,
        &selector_items,
        &mut app.selected_monitor_idx,
        ACCENT_PRIMARY,
    );

    ui.add_space(SPACE_4);

    let idx = app.selected_monitor_idx.min(app.drafts.len() - 1);
    let dev_name = app.monitors[idx].device_name.clone();
    let ddc_opt = app.ddc_states.get(&dev_name);
    let ddc_supported = ddc_opt.is_some_and(|s| s.supported);
    let ddc_min = ddc_opt.map_or(0, |s| s.min);
    let ddc_cur = ddc_opt.map_or(0, |s| s.current);
    let ddc_max = ddc_opt.map_or(100, |s| s.max);
    let ddc_c_supported = ddc_opt.is_some_and(|s| s.contrast_supported);
    let ddc_c_min = ddc_opt.map_or(0, |s| s.contrast_min);
    let ddc_c_cur = ddc_opt.map_or(0, |s| s.contrast_current);
    let ddc_c_max = ddc_opt.map_or(100, |s| s.contrast_max);
    let ddc_last_err = ddc_opt
        .and_then(|s| s.last_error.as_deref())
        .map(str::to_owned);

    // 2-Column Inspector with explicit 16px (12px compact) gutter
    widgets::two_col_grid(ui, gutter, |ui, col| {
        if col == 0 {
            // Left Card: Display Mode & Geometry
            card_frame().show(ui, |ui| {
                ui.set_min_height(280.0);
                let info = &app.monitors[idx];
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
                        } else if widgets::compact_secondary_button(ui, "Set Primary").clicked() {
                            for (i, d) in app.drafts.iter_mut().enumerate() {
                                d.is_primary = i == idx;
                            }
                        }
                    });
                });
                ui.add_space(SPACE_4);

                let draft = &mut app.drafts[idx];
                let resolutions = draft.supported_resolutions(info);
                let max_area = resolutions
                    .iter()
                    .map(|&(w, h)| (w as u64) * (h as u64))
                    .max()
                    .unwrap_or(0);
                let combo_w = (ui.available_width() - 120.0).max(150.0);

                egui::Grid::new("mon_mode_grid")
                    .num_columns(2)
                    .min_col_width(104.0)
                    .spacing([SPACE_4, SPACE_3])
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Resolution")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        let cur_res_label = format!("{} × {}", draft.width, draft.height);
                        egui::ComboBox::from_id_salt("res_combo")
                            .selected_text(cur_res_label)
                            .width(combo_w)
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
                                        let valid_hz = draft.supported_hz_for_res(info, w, h);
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
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        let valid_hz = draft.supported_hz_for_res(info, draft.width, draft.height);
                        egui::ComboBox::from_id_salt("hz_combo")
                            .selected_text(format!("{} Hz", draft.refresh_rate))
                            .width(combo_w)
                            .show_ui(ui, |ui| {
                                for &hz in &valid_hz {
                                    if ui
                                        .selectable_label(
                                            draft.refresh_rate == hz,
                                            format!("{} Hz", hz),
                                        )
                                        .clicked()
                                    {
                                        draft.refresh_rate = hz;
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label(
                            egui::RichText::new("Orientation")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        egui::ComboBox::from_id_salt("orient_combo")
                            .selected_text(draft.orientation.label())
                            .width(combo_w)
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
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        egui::Frame::new()
                            .fill(SURFACE_RECESSED)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(RADIUS_SM)
                            .inner_margin(egui::Margin::symmetric(SPACE_3 as i8, 6))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "X: {} px   Y: {} px",
                                        draft.x, draft.y
                                    ))
                                    .font(font_mono_md())
                                    .color(TEXT_PRIMARY),
                                );
                            });
                        ui.end_row();
                    });
            });
        } else {
            // Right Card: Brightness & Contrast
            card_frame().show(ui, |ui| {
                ui.set_min_height(280.0);
                ui.horizontal(|ui| {
                    widgets::card_title(
                        ui,
                        "Brightness & Contrast",
                        Some("DDC/CI hardware or software gamma"),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if ddc_supported {
                            widgets::pill_badge(ui, "DDC/CI", ACCENT_GREEN);
                        } else {
                            widgets::pill_badge(ui, "SOFTWARE", ACCENT_AMBER);
                        }
                    });
                });
                ui.add_space(SPACE_4);

                let force_soft = app
                    .config
                    .force_software_brightness
                    .get(&dev_name)
                    .copied()
                    .unwrap_or(false);

                if ddc_supported && !force_soft {
                    let mut pct = if ddc_max > ddc_min {
                        ((ddc_cur.saturating_sub(ddc_min)) * 100) / (ddc_max - ddc_min)
                    } else {
                        ddc_cur
                    };
                    ui.label(
                        egui::RichText::new("Hardware Brightness")
                            .font(font_label())
                            .color(TEXT_SECONDARY),
                    );
                    if widgets::modern_slider_u32(ui, &mut pct, 0..=100, ACCENT_PRIMARY, "%") {
                        app.ddc_worker.set_brightness(dev_name.clone(), pct);
                    }

                    if ddc_c_supported {
                        ui.add_space(SPACE_3);
                        let mut cpct = if ddc_c_max > ddc_c_min {
                            ((ddc_c_cur.saturating_sub(ddc_c_min)) * 100) / (ddc_c_max - ddc_c_min)
                        } else {
                            ddc_c_cur
                        };
                        ui.label(
                            egui::RichText::new("Hardware Contrast")
                                .font(font_label())
                                .color(TEXT_SECONDARY),
                        );
                        if widgets::modern_slider_u32(ui, &mut cpct, 0..=100, ACCENT_PRIMARY, "%") {
                            app.ddc_worker.set_contrast(dev_name.clone(), cpct);
                        }
                    }
                } else {
                    let cur_soft = app
                        .config
                        .software_brightness_per_monitor
                        .get(&dev_name)
                        .copied()
                        .unwrap_or(1.0);
                    let mut pct = (cur_soft * 100.0).round() as u32;
                    ui.label(
                        egui::RichText::new("Software Gamma Brightness")
                            .font(font_label())
                            .color(TEXT_SECONDARY),
                    );
                    if widgets::modern_slider_u32(ui, &mut pct, 20..=100, ACCENT_AMBER, "%") {
                        let val = (pct as f32) / 100.0;
                        app.config
                            .software_brightness_per_monitor
                            .insert(dev_name.clone(), val);
                        app.blue_light_engine
                            .set_software_brightness(&dev_name, val);
                        app.save_config();
                    }
                    if let Some(err) = &ddc_last_err {
                        ui.label(
                            egui::RichText::new(err)
                                .font(font_caption())
                                .color(TEXT_MUTED),
                        );
                    }
                }

                if ddc_supported {
                    ui.add_space(SPACE_3);
                    let mut fsoft = force_soft;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_2;
                        if widgets::toggle_switch(ui, &mut fsoft, ACCENT_AMBER).changed() {
                            app.config
                                .force_software_brightness
                                .insert(dev_name.clone(), fsoft);
                            app.save_config();
                        }
                        ui.label(
                            egui::RichText::new("Use software gamma dimming instead of DDC/CI")
                                .font(font_caption())
                                .color(TEXT_SECONDARY),
                        );
                    });
                }

                ui.add_space(SPACE_4);
                recessed_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Sync All Displays")
                                .font(font_semibold(12.0))
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::compact_primary_button(ui, "Apply All", ACCENT_PRIMARY)
                                .clicked()
                            {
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
                                        app.blue_light_engine
                                            .set_software_brightness(&m.device_name, val);
                                    }
                                }
                                app.save_config();
                                app.notify(format!("Synced all monitors to {}% brightness", pct));
                            }
                        });
                    });
                    ui.add_space(SPACE_2);
                    widgets::modern_slider_u32(
                        ui,
                        &mut app.sync_brightness_value,
                        20..=100,
                        ACCENT_PRIMARY,
                        "%",
                    );
                });
            });
        }
    });
}
