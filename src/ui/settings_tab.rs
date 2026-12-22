use crate::app::DesktopManagerApp;
use crate::config::AppConfig;
use crate::ui::{
    card_frame, recessed_frame, semibold_font, widgets, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN,
    BG_RECESSED, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::win32::startup;
use eframe::egui;

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    widgets::section_header(
        ui,
        "Settings & Diagnostics",
        Some("Startup, system tray behavior, gamma calibration range, and live hardware telemetry"),
    );
    ui.add_space(12.0);

    // Application Behavior Card
    card_frame().show(ui, |ui| {
        widgets::card_title(
            ui,
            "Application Behavior",
            Some("Control background tray operation and Windows startup"),
        );
        ui.add_space(10.0);

        if widgets::setting_toggle_row(
            ui,
            "Minimize to System Tray on Close",
            "Keeps blue light filter transitions and tray quick-switching active when closing the window",
            &mut app.config.minimize_to_tray_on_close,
            ACCENT_BLUE,
        ) {
            app.save_config();
        }
        ui.add_space(6.0);

        if widgets::setting_toggle_row(
            ui,
            "Restore Original Monitor Gamma on Exit",
            "Resets LUT gamma ramps back to their pre-launch state when quitting completely",
            &mut app.config.restore_gamma_on_exit,
            ACCENT_BLUE,
        ) {
            app.blue_light_engine
                .set_restore_on_exit(app.config.restore_gamma_on_exit);
            app.save_config();
        }
        ui.add_space(6.0);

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
            ui.add_space(10.0);
            recessed_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("CONFIG PATH")
                            .font(semibold_font(10.5))
                            .color(TEXT_MUTED),
                    );
                    ui.label(
                        egui::RichText::new(format!("{}", cfg_path.display()))
                            .font(egui::FontId::monospace(11.5))
                            .color(TEXT_SECONDARY),
                    );
                });
            });
        }
    });

    ui.add_space(12.0);

    // Hardware & Driver Diagnostics Card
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
        ui.add_space(10.0);

        for m in &app.monitors {
            let ddc = app.ddc_states.get(&m.device_name);
            egui::Frame::new()
                .fill(BG_RECESSED)
                .stroke(egui::Stroke::NONE)
                .corner_radius(10.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}. {}", m.index, m.friendly_name))
                                .font(semibold_font(13.0))
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            egui::RichText::new(&m.device_name)
                                .font(egui::FontId::monospace(11.5))
                                .color(TEXT_MUTED),
                        );
                        widgets::pill_badge(
                            ui,
                            &format!("{}×{} @ {}Hz", m.width, m.height, m.refresh_rate),
                            ACCENT_BLUE,
                        );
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
                                    widgets::pill_badge(ui, "SOFTWARE FALLBACK", ACCENT_AMBER);
                                }
                                None => {
                                    widgets::pill_badge(ui, "PROBING...", TEXT_MUTED);
                                }
                            },
                        );
                    });
                });
            ui.add_space(5.0);
        }
    });

    ui.add_space(12.0);

    // Recent Activity Log Card
    card_frame().show(ui, |ui| {
        widgets::card_title(
            ui,
            "Recent Activity Log",
            Some("Latest hardware, profile, and blue light filter events"),
        );
        ui.add_space(8.0);
        recessed_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if app.event_log.is_empty() {
                ui.label(
                    egui::RichText::new("No events recorded yet.")
                        .font(egui::FontId::monospace(11.5))
                        .color(TEXT_MUTED),
                );
            } else {
                for line in app.event_log.iter().take(20) {
                    ui.label(
                        egui::RichText::new(line)
                            .font(egui::FontId::monospace(11.5))
                            .color(TEXT_SECONDARY),
                    );
                }
            }
        });
    });
}
