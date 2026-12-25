use crate::app::DesktopManagerApp;
use crate::ui::tokens::*;
use crate::ui::{card_frame, icons, widgets};
use crate::win32::color_profile::{
    disassociate_profile, import_and_install_profile, list_monitor_profiles,
    list_system_icc_profiles, set_default_profile,
};
use eframe::egui;

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::section_header(
                ui,
                "ICC Color Profiles",
                Some("Assign calibrated color profiles per monitor via Windows Color System"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::primary_button(ui, "+ Import .icc / .icm", ACCENT_INDIGO).clicked() {
                if let Some(path) = crate::win32::pick_icc_file_dialog() {
                    match import_and_install_profile(&path) {
                        Ok(fname) => {
                            app.system_icc_profiles = list_system_icc_profiles();
                            app.notify(format!("Installed ICC profile '{}'", fname));
                        }
                        Err(e) => app.notify(e),
                    }
                }
            }
        });
    });
    ui.add_space(SPACE_4);

    if app.monitors.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label(
                egui::RichText::new("No active monitors detected.")
                    .font(font_body())
                    .color(TEXT_MUTED),
            );
        });
        return;
    }

    // Shared Monitor Selector Strip
    let meta_strings: Vec<String> = app
        .monitors
        .iter()
        .map(|m| {
            app.monitor_icc_profiles
                .get(&m.device_name)
                .and_then(|p| p.active_default.as_deref())
                .unwrap_or("Windows Default sRGB")
                .to_owned()
        })
        .collect();
    let selector_items: Vec<widgets::MonitorSelectorItem<'_>> = app
        .monitors
        .iter()
        .enumerate()
        .map(|(i, m)| widgets::MonitorSelectorItem {
            index: i + 1,
            name: &m.friendly_name,
            meta: &meta_strings[i],
            is_primary: m.is_primary,
        })
        .collect();
    widgets::monitor_selector_strip(
        ui,
        &selector_items,
        &mut app.selected_monitor_idx,
        ACCENT_INDIGO,
    );
    ui.add_space(SPACE_4);

    let idx = app.selected_monitor_idx.min(app.monitors.len() - 1);
    let mon = &app.monitors[idx];
    let mon_dev_name = mon.device_name.clone();
    let mon_friendly = mon.friendly_name.clone();
    let mon_dev_key = mon.device_key.clone();
    let mon_dev_mon_name = mon.monitor_device_name.clone();
    let profs = app
        .monitor_icc_profiles
        .get(&mon_dev_name)
        .cloned()
        .unwrap_or_default();

    // Card 1: Active Default & Associated Profiles
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            let (icon_r, _) =
                ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
            icons::paint_palette_icon(ui.painter(), icon_r, ACCENT_INDIGO);
            widgets::card_title(
                ui,
                &format!("Active Profile — {}", mon_friendly),
                None,
            );
        });
        ui.add_space(SPACE_3);

        egui::Frame::new()
            .fill(SURFACE_RECESSED)
            .stroke(egui::Stroke::NONE)
            .corner_radius(RADIUS_LG)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                if let Some(def) = &profs.active_default {
                    let meta = app
                        .system_icc_profiles
                        .iter()
                        .find(|p| p.filename.eq_ignore_ascii_case(def));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = SPACE_2;
                        ui.horizontal_wrapped(|ui| {
                            widgets::pill_badge(ui, "ACTIVE", ACCENT_GREEN);
                            if let Some(m) = meta {
                                ui.label(
                                    egui::RichText::new(&m.description)
                                        .font(font_semibold(14.0))
                                        .color(TEXT_PRIMARY),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new(def)
                                        .font(font_semibold(14.0))
                                        .color(TEXT_PRIMARY),
                                );
                            }
                        });
                        if let Some(m) = meta {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new(&m.filename)
                                        .font(font_mono_sm())
                                        .color(TEXT_MUTED),
                                );
                                widgets::pill_badge(ui, &m.color_space, ACCENT_PRIMARY);
                                widgets::pill_badge(
                                    ui,
                                    &format!("ICC v{}", m.version),
                                    TEXT_SECONDARY,
                                );
                            });
                        }
                    });
                } else {
                    ui.label(
                        egui::RichText::new(
                            "Using Windows default sRGB profile (no custom default assigned)",
                        )
                        .font(font_caption())
                        .color(TEXT_SECONDARY),
                    );
                }
            });

        if !profs.associated_profiles.is_empty() {
            ui.add_space(SPACE_4);
            ui.label(
                egui::RichText::new(format!(
                    "Associated with Monitor ({})",
                    profs.associated_profiles.len()
                ))
                .font(font_label())
                .color(TEXT_SECONDARY),
            );
            ui.add_space(SPACE_2);

            for fname in &profs.associated_profiles {
                let is_def = profs
                    .active_default
                    .as_deref()
                    .is_some_and(|d| d.eq_ignore_ascii_case(fname));
                egui::Frame::new()
                    .fill(SURFACE_RECESSED)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(RADIUS_LG)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_min_height(28.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(fname)
                                    .font(font_mono_md())
                                    .color(TEXT_PRIMARY),
                            );
                            if is_def {
                                widgets::pill_badge(ui, "DEFAULT", ACCENT_GREEN);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = SPACE_2;
                                    if widgets::danger_button(ui, "Remove").clicked() {
                                        match disassociate_profile(
                                            &profs.effective_device_key,
                                            fname,
                                        ) {
                                            Ok(()) => {
                                                let updated = list_monitor_profiles(
                                                    &mon_dev_key,
                                                    &mon_dev_mon_name,
                                                );
                                                app.monitor_icc_profiles
                                                    .insert(mon_dev_name.clone(), updated);
                                                app.notify(format!(
                                                    "Removed '{}' from {}",
                                                    fname, mon_friendly
                                                ));
                                            }
                                            Err(e) => app.notify(e),
                                        }
                                    }
                                    if !is_def
                                        && widgets::compact_primary_button(
                                            ui,
                                            "Set Default",
                                            ACCENT_INDIGO,
                                        )
                                        .clicked()
                                    {
                                        match set_default_profile(
                                            &profs.effective_device_key,
                                            fname,
                                        ) {
                                            Ok(()) => {
                                                let updated = list_monitor_profiles(
                                                    &mon_dev_key,
                                                    &mon_dev_mon_name,
                                                );
                                                app.monitor_icc_profiles
                                                    .insert(mon_dev_name.clone(), updated);
                                                app.notify(format!(
                                                    "Set default ICC profile '{}' on {}",
                                                    fname, mon_friendly
                                                ));
                                            }
                                            Err(e) => app.notify(e),
                                        }
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(SPACE_2);
            }
        }
    });

    ui.add_space(SPACE_4);

    // Card 2: System ICC Profiles Browser
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.horizontal(|ui| {
                widgets::card_title(ui, "System ICC Profiles", None);
                widgets::pill_badge(
                    ui,
                    &format!("{} installed", app.system_icc_profiles.len()),
                    TEXT_SECONDARY,
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::new()
                    .fill(SURFACE_RECESSED)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(RADIUS_MD)
                    .inner_margin(egui::Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.set_min_width(240.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_2;
                            let (sr, _) = ui.allocate_exact_size(
                                egui::vec2(14.0, 14.0),
                                egui::Sense::hover(),
                            );
                            icons::paint_search_icon(ui.painter(), sr, TEXT_MUTED);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.icc_search)
                                    .frame(false)
                                    .desired_width(176.0)
                                    .hint_text("Search profiles..."),
                            );
                            if !app.icc_search.is_empty() {
                                let (cr, cresp) = ui.allocate_exact_size(
                                    egui::vec2(18.0, 18.0),
                                    egui::Sense::click(),
                                );
                                icons::paint_win_close(
                                    ui.painter(),
                                    cr.shrink(4.0),
                                    if cresp.hovered() {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_MUTED
                                    },
                                );
                                if cresp.clicked() {
                                    app.icc_search.clear();
                                }
                            }
                        });
                    });
            });
        });
        ui.add_space(SPACE_3);

        let query = app.icc_search.trim().to_ascii_lowercase();
        let mut pending_apply: Option<(String, String)> = None;
        let mut matched_count = 0usize;

        for p in app.system_icc_profiles.iter().filter(|p| {
            query.is_empty()
                || p.description.to_ascii_lowercase().contains(&query)
                || p.filename.to_ascii_lowercase().contains(&query)
        }) {
            matched_count += 1;
            let is_def = profs
                .active_default
                .as_deref()
                .is_some_and(|d| d.eq_ignore_ascii_case(&p.filename));

            egui::Frame::new()
                .fill(if is_def {
                    ACCENT_INDIGO.linear_multiply(0.12)
                } else {
                    SURFACE_RECESSED
                })
                .stroke(egui::Stroke::NONE)
                .corner_radius(RADIUS_LG)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = SPACE_OPT_2;
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&p.description)
                                        .font(font_label())
                                        .color(TEXT_PRIMARY),
                                )
                                .on_hover_text(format!("{}", p.path.display()));
                                if is_def {
                                    widgets::pill_badge(ui, "DEFAULT", ACCENT_GREEN);
                                }
                            });
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} • {} • ICC v{}",
                                    p.filename, p.color_space, p.version
                                ))
                                .font(font_mono_sm())
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !is_def
                                && widgets::compact_secondary_button(ui, "Set as Default").clicked()
                            {
                                pending_apply = Some((p.filename.clone(), p.description.clone()));
                            }
                        });
                    });
                });
            ui.add_space(SPACE_2);
        }

        if matched_count == 0 {
            ui.vertical_centered(|ui| {
                ui.add_space(SPACE_6);
                ui.label(
                    egui::RichText::new(format!(
                        "No ICC profiles match '{}'",
                        app.icc_search.trim()
                    ))
                    .font(font_caption())
                    .color(TEXT_MUTED),
                );
                ui.add_space(SPACE_6);
            });
        }

        if let Some((filename, desc)) = pending_apply {
            match set_default_profile(&profs.effective_device_key, &filename) {
                Ok(()) => {
                    let updated = list_monitor_profiles(&mon_dev_key, &mon_dev_mon_name);
                    app.monitor_icc_profiles
                        .insert(mon_dev_name, updated);
                    app.notify(format!(
                        "Applied ICC profile '{}' to {}",
                        desc, mon_friendly
                    ));
                }
                Err(e) => app.notify(e),
            }
        }
    });
}
