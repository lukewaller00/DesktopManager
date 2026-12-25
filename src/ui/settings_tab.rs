use crate::app::DesktopManagerApp;
use crate::config::AppConfig;
use crate::ui::tokens::*;
use crate::ui::{card_frame, recessed_frame, widgets};
use crate::win32::startup;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    widgets::section_header(
        ui,
        "Settings & Diagnostics",
        Some("Startup, tray behavior, gamma calibration range, and live hardware telemetry"),
    );
    ui.add_space(SPACE_4);

    // Readable-measure wrapper so toggles never drift awkwardly far from labels
    let max_measure = ui.available_width().min(960.0);
    ui.allocate_ui_with_layout(
        egui::vec2(max_measure, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(max_measure);

            // Card 1: Application Behavior
            card_frame().show(ui, |ui| {
                widgets::card_title(
                    ui,
                    "Application Behavior",
                    Some("Control background tray operation and Windows startup"),
                );
                ui.add_space(SPACE_3);

                if widgets::setting_toggle_row(
                    ui,
                    "Minimize to System Tray on Close",
                    "Keeps blue light filter transitions and tray quick-switching active when closing the window",
                    &mut app.config.minimize_to_tray_on_close,
                    ACCENT_PRIMARY,
                ) {
                    app.save_config();
                }
                ui.add_space(SPACE_2);

                if widgets::setting_toggle_row(
                    ui,
                    "Restore Original Monitor Gamma on Exit",
                    "Resets LUT gamma ramps back to their pre-launch state when quitting completely",
                    &mut app.config.restore_gamma_on_exit,
                    ACCENT_PRIMARY,
                ) {
                    app.blue_light_engine
                        .set_restore_on_exit(app.config.restore_gamma_on_exit);
                    app.save_config();
                }
                ui.add_space(SPACE_2);

                if widgets::setting_toggle_row(
                    ui,
                    "Start with Windows (Minimized to Tray)",
                    "Registers Desktop Manager under HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                    &mut app.config.start_with_windows,
                    ACCENT_GREEN,
                ) {
                    match startup::set_startup_enabled(app.config.start_with_windows) {
                        Ok(()) => {
                            app.save_config();
                            app.notify(if app.config.start_with_windows {
                                "Added to Windows startup"
                            } else {
                                "Removed from Windows startup"
                            });
                        }
                        Err(e) => {
                            app.config.start_with_windows = !app.config.start_with_windows;
                            app.notify(e);
                        }
                    }
                }

                if let Some(cfg_path) = AppConfig::config_path() {
                    ui.add_space(SPACE_3);
                    egui::Frame::new()
                        .fill(SURFACE_RECESSED)
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(RADIUS_MD)
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = SPACE_3;
                                widgets::eyebrow(ui, "CONFIG PATH");
                                let mut path_text = format!("{}", cfg_path.display());
                                ui.add(
                                    egui::TextEdit::singleline(&mut path_text)
                                        .font(font_mono_sm())
                                        .text_color(TEXT_SECONDARY)
                                        .frame(false)
                                        .desired_width(f32::INFINITY)
                                        .interactive(true),
                                );
                            });
                        });
                }
            });

            ui.add_space(SPACE_4);

            // Card 2: Hardware & Driver Diagnostics
            card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    widgets::card_title(
                        ui,
                        "Hardware & Driver Diagnostics",
                        Some("Detected display adapters, DDC/CI VCP capabilities, and ICM gamma range"),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if app.blue_light_status.extended_gamma_registry_enabled {
                            widgets::pill_badge(ui, "EXTENDED GAMMA ENABLED", ACCENT_GREEN);
                        } else {
                            widgets::pill_badge(ui, "STANDARD GAMMA RANGE", ACCENT_AMBER);
                        }
                    });
                });
                ui.add_space(SPACE_3);

                for m in &app.monitors {
                    let ddc = app.ddc_states.get(&m.device_name);
                    egui::Frame::new()
                        .fill(SURFACE_RECESSED)
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(RADIUS_LG)
                        .inner_margin(egui::Margin::symmetric(SPACE_4 as i8, SPACE_3 as i8))
                        .show(ui, |ui| {
                            // Clean two-part horizontal row (fixes right_to_left-in-wrapped bug)
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = SPACE_OPT_2;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = SPACE_2;
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{}. {}",
                                                m.index, m.friendly_name
                                            ))
                                            .font(font_label())
                                            .color(TEXT_PRIMARY),
                                        );
                                        widgets::pill_badge(
                                            ui,
                                            &format!(
                                                "{}×{} @ {}Hz",
                                                m.width, m.height, m.refresh_rate
                                            ),
                                            ACCENT_PRIMARY,
                                        );
                                    });
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} • {}",
                                            m.device_name, m.adapter_name
                                        ))
                                        .font(font_mono_sm())
                                        .color(TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| match ddc {
                                        Some(s) if s.supported => {
                                            widgets::pill_badge(
                                                ui,
                                                &format!(
                                                    "DDC/CI OK • B:{}/{} C:{}",
                                                    s.current,
                                                    s.max,
                                                    if s.contrast_supported { "OK" } else { "N/A" }
                                                ),
                                                ACCENT_GREEN,
                                            );
                                        }
                                        Some(_) => {
                                            widgets::pill_badge(
                                                ui,
                                                "SOFTWARE FALLBACK",
                                                ACCENT_AMBER,
                                            );
                                        }
                                        None => {
                                            widgets::pill_badge(ui, "PROBING...", TEXT_MUTED);
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(SPACE_2);
                }
            });

            ui.add_space(SPACE_4);

            // Card 3: Bounded Recent Activity Log
            card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    widgets::card_title(
                        ui,
                        "Recent Activity Log",
                        Some("Latest hardware, profile, and blue light filter events"),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_2;
                        if !app.event_log.is_empty() && widgets::ghost_button(ui, "Clear").clicked()
                        {
                            app.event_log.clear();
                        }
                        widgets::pill_badge(
                            ui,
                            &format!("{} events", app.event_log.len()),
                            TEXT_SECONDARY,
                        );
                    });
                });
                ui.add_space(SPACE_3);
                recessed_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .max_height(200.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if app.event_log.is_empty() {
                                ui.label(
                                    egui::RichText::new("No events recorded yet.")
                                        .font(font_mono_sm())
                                        .color(TEXT_MUTED),
                                );
                            } else {
                                ui.spacing_mut().item_spacing.y = SPACE_1;
                                for line in &app.event_log {
                                    ui.label(
                                        egui::RichText::new(line)
                                            .font(font_mono_sm())
                                            .color(TEXT_SECONDARY),
                                    );
                                }
                            }
                        });
                });
            });
        },
    );
}
