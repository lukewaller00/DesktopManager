use crate::app::DesktopManagerApp;
use crate::ui::{
    card_frame, icons, recessed_frame, semibold_font, widgets, ACCENT_BLUE, ACCENT_GREEN,
    ACCENT_INDIGO, BG_CARD, BG_RECESSED, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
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
            if ui
                .add(widgets::primary_button("+ Import .icc / .icm", ACCENT_INDIGO))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("ICC Color Profiles", &["icc", "icm"])
                    .pick_file()
                {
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
    ui.add_space(12.0);

    if app.monitors.is_empty() {
        card_frame().show(ui, |ui| {
            ui.label(egui::RichText::new("No active monitors detected.").color(TEXT_MUTED));
        });
        return;
    }

    // Monitor Selector Cards
    ui.horizontal_wrapped(|ui| {
        for (i, m) in app.monitors.iter().enumerate() {
            let sel = i == app.selected_monitor_idx;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(215.0, 52.0), egui::Sense::click());
            let painter = ui.painter();

            painter.rect_filled(
                rect,
                11.0,
                if sel {
                    ACCENT_INDIGO.linear_multiply(0.18)
                } else if resp.hovered() {
                    egui::Color32::from_rgb(24, 30, 44)
                } else {
                    BG_CARD
                },
            );

            let icon_r = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 22.0, rect.center().y),
                egui::vec2(20.0, 20.0),
            );
            icons::paint_display_icon(
                painter,
                icon_r,
                if sel { ACCENT_INDIGO } else { TEXT_SECONDARY },
            );

            painter.text(
                egui::pos2(rect.left() + 40.0, rect.top() + 18.0),
                egui::Align2::LEFT_CENTER,
                format!("{}. {}", i + 1, m.friendly_name),
                semibold_font(13.0),
                TEXT_PRIMARY,
            );
            painter.text(
                egui::pos2(rect.left() + 40.0, rect.top() + 35.0),
                egui::Align2::LEFT_CENTER,
                &m.device_name,
                egui::FontId::monospace(10.5),
                TEXT_MUTED,
            );

            if resp.clicked() {
                app.selected_monitor_idx = i;
            }
        }
    });
    ui.add_space(12.0);

    let idx = app.selected_monitor_idx.min(app.monitors.len() - 1);
    let mon = app.monitors[idx].clone();
    let profs = app
        .monitor_icc_profiles
        .get(&mon.device_name)
        .cloned()
        .unwrap_or_default();

    // Active Default Profile Card
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            let (icon_r, _) =
                ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
            icons::paint_palette_icon(ui.painter(), icon_r, ACCENT_INDIGO);
            widgets::card_title(
                ui,
                &format!("Active Default Profile — {}", mon.friendly_name),
                None,
            );
        });
        ui.add_space(10.0);

        if let Some(def) = &profs.active_default {
            let meta = app
                .system_icc_profiles
                .iter()
                .find(|p| p.filename.eq_ignore_ascii_case(def));
            recessed_frame().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    widgets::pill_badge(ui, "ACTIVE", ACCENT_GREEN);
                    if let Some(m) = meta {
                        ui.label(
                            egui::RichText::new(&m.description)
                                .font(semibold_font(14.0))
                                .color(TEXT_PRIMARY),
                        );
                        widgets::pill_badge(ui, &m.color_space, ACCENT_BLUE);
                        widgets::pill_badge(ui, &format!("ICC v{}", m.version), TEXT_SECONDARY);
                        ui.label(
                            egui::RichText::new(&m.filename)
                                .font(egui::FontId::monospace(11.5))
                                .color(TEXT_MUTED),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(def)
                                .font(semibold_font(14.0))
                                .color(TEXT_PRIMARY),
                        );
                    }
                });
            });
        } else {
            recessed_frame().show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        "Using Windows default sRGB profile (no custom default assigned)",
                    )
                    .size(12.5)
                    .color(TEXT_SECONDARY),
                );
            });
        }

        if !profs.associated_profiles.is_empty() {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("Associated Profiles")
                    .font(semibold_font(12.5))
                    .color(TEXT_SECONDARY),
            );
            ui.add_space(4.0);
            for fname in &profs.associated_profiles {
                let is_def = profs
                    .active_default
                    .as_deref()
                    .is_some_and(|d| d.eq_ignore_ascii_case(fname));
                egui::Frame::new()
                    .fill(BG_RECESSED)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(fname)
                                    .font(egui::FontId::monospace(12.0))
                                    .color(TEXT_PRIMARY),
                            );
                            if is_def {
                                widgets::pill_badge(ui, "DEFAULT", ACCENT_GREEN);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(widgets::secondary_button("Disassociate"))
                                        .clicked()
                                    {
                                        match disassociate_profile(
                                            &profs.effective_device_key,
                                            fname,
                                        ) {
                                            Ok(()) => {
                                                let updated = list_monitor_profiles(
                                                    &mon.device_key,
                                                    &mon.monitor_device_name,
                                                );
                                                app.monitor_icc_profiles
                                                    .insert(mon.device_name.clone(), updated);
                                                app.notify(format!(
                                                    "Removed '{}' from {}",
                                                    fname, mon.friendly_name
                                                ));
                                            }
                                            Err(e) => app.notify(e),
                                        }
                                    }
                                    if !is_def
                                        && ui
                                            .add(widgets::primary_button(
                                                "Set Default",
                                                ACCENT_INDIGO,
                                            ))
                                            .clicked()
                                    {
                                        match set_default_profile(
                                            &profs.effective_device_key,
                                            fname,
                                        ) {
                                            Ok(()) => {
                                                let updated = list_monitor_profiles(
                                                    &mon.device_key,
                                                    &mon.monitor_device_name,
                                                );
                                                app.monitor_icc_profiles
                                                    .insert(mon.device_name.clone(), updated);
                                                app.notify(format!(
                                                    "Set default ICC profile '{}' on {}",
                                                    fname, mon.friendly_name
                                                ));
                                            }
                                            Err(e) => app.notify(e),
                                        }
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
        }
    });

    ui.add_space(12.0);

    // System ICC Profiles Browser
    card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(
                ui,
                "System ICC Profiles",
                Some("Installed profiles in Windows Color Spool directory"),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::new()
                    .fill(BG_RECESSED)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (sr, _) = ui.allocate_exact_size(
                                egui::vec2(14.0, 14.0),
                                egui::Sense::hover(),
                            );
                            icons::paint_search_icon(ui.painter(), sr, TEXT_MUTED);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.icc_search)
                                    .frame(false)
                                    .desired_width(200.0)
                                    .hint_text("Search profiles..."),
                            );
                        });
                    });
            });
        });
        ui.add_space(10.0);

        let query = app.icc_search.trim().to_ascii_lowercase();
        let filtered: Vec<_> = app
            .system_icc_profiles
            .iter()
            .filter(|p| {
                query.is_empty()
                    || p.description.to_ascii_lowercase().contains(&query)
                    || p.filename.to_ascii_lowercase().contains(&query)
            })
            .cloned()
            .collect();

        for p in filtered {
            let is_def = profs
                .active_default
                .as_deref()
                .is_some_and(|d| d.eq_ignore_ascii_case(&p.filename));

            egui::Frame::new()
                .fill(if is_def {
                    ACCENT_INDIGO.linear_multiply(0.12)
                } else {
                    BG_RECESSED
                })
                .stroke(egui::Stroke::NONE)
                .corner_radius(9.0)
                .inner_margin(egui::Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&p.description)
                                        .font(semibold_font(13.0))
                                        .color(TEXT_PRIMARY),
                                )
                                .on_hover_text(format!("{}", p.path.display()));
                                if is_def {
                                    widgets::pill_badge(ui, "DEFAULT", ACCENT_GREEN);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&p.filename)
                                        .font(egui::FontId::monospace(11.0))
                                        .color(TEXT_MUTED),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "• {} • ICC v{}",
                                        p.color_space, p.version
                                    ))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !is_def
                                && ui
                                    .add(widgets::secondary_button("Set as Default"))
                                    .clicked()
                            {
                                match set_default_profile(&profs.effective_device_key, &p.filename)
                                {
                                    Ok(()) => {
                                        let updated = list_monitor_profiles(
                                            &mon.device_key,
                                            &mon.monitor_device_name,
                                        );
                                        app.monitor_icc_profiles
                                            .insert(mon.device_name.clone(), updated);
                                        app.notify(format!(
                                            "Applied ICC profile '{}' to {}",
                                            p.description, mon.friendly_name
                                        ));
                                    }
                                    Err(e) => app.notify(e),
                                }
                            }
                        });
                    });
                });
            ui.add_space(5.0);
        }
    });
}
