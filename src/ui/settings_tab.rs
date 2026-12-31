use crate::app::DesktopManagerApp;
use crate::config::AppConfig;
use crate::ui::tokens::*;
use crate::ui::{card_frame, recessed_frame, widgets};
use crate::updater::{self, UpdateStatus};
use crate::win32::startup;
use eframe::egui;
use std::sync::Arc;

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

            // Card 0: Updates & Installation
            card_frame().show(ui, |ui| {
                let installed = updater::is_installed_mode();
                let status = app.updater.status();

                ui.horizontal(|ui| {
                    widgets::card_title(
                        ui,
                        "Updates & Installation",
                        Some("Check GitHub Releases, verify SHA-256 checksums, and upgrade in place"),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        ui.spacing_mut().item_spacing.x = SPACE_2;
                        if installed {
                            widgets::pill_badge(ui, "INSTALLED", ACCENT_GREEN);
                        } else {
                            widgets::pill_badge(ui, "PORTABLE", ACCENT_PRIMARY);
                        }
                        widgets::pill_badge(
                            ui,
                            &format!("v{}", updater::CURRENT_VERSION),
                            TEXT_SECONDARY,
                        );
                    });
                });
                ui.add_space(SPACE_3);

                if widgets::setting_toggle_row(
                    ui,
                    "Check for Updates Automatically on Launch",
                    "Runs a single lightweight HTTPS check against GitHub Releases 10 seconds after opening",
                    &mut app.config.auto_check_updates,
                    ACCENT_PRIMARY,
                ) {
                    app.save_config();
                }

                ui.add_space(SPACE_3);
                recessed_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match status {
                        UpdateStatus::Idle => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("No update check run in this session yet.")
                                        .font(font_caption())
                                        .color(TEXT_SECONDARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if widgets::compact_secondary_button(
                                            ui,
                                            "Check for Updates",
                                        )
                                        .clicked()
                                        {
                                            app.updater.check_for_updates(
                                                ui.ctx().clone(),
                                                Arc::clone(&app.window_hidden),
                                            );
                                        }
                                    },
                                );
                            });
                        }
                        UpdateStatus::Checking => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Checking GitHub Releases...")
                                        .font(font_caption())
                                        .color(ACCENT_PRIMARY),
                                );
                            });
                        }
                        UpdateStatus::UpToDate { checked_version } => {
                            ui.horizontal(|ui| {
                                widgets::pill_badge(ui, "UP TO DATE", ACCENT_GREEN);
                                ui.add_space(SPACE_2);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "You are running the latest version (v{}).",
                                        checked_version
                                    ))
                                    .font(font_caption())
                                    .color(TEXT_SECONDARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if widgets::compact_secondary_button(ui, "Check Again")
                                            .clicked()
                                        {
                                            app.updater.check_for_updates(
                                                ui.ctx().clone(),
                                                Arc::clone(&app.window_hidden),
                                            );
                                        }
                                    },
                                );
                            });
                        }
                        UpdateStatus::Available(info) => {
                            ui.horizontal(|ui| {
                                widgets::pill_badge(
                                    ui,
                                    &format!("UPDATE v{}", info.version),
                                    ACCENT_GREEN,
                                );
                                ui.add_space(SPACE_2);
                                let kind_label = match info.asset_kind {
                                    updater::ReleaseAssetKind::Installer => "Silent installer upgrade",
                                    updater::ReleaseAssetKind::PortableExe => "Portable executable swap",
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} ({:.2} MB){}",
                                        kind_label,
                                        info.asset_size as f64 / 1_048_576.0,
                                        if info.expected_sha256.is_some() {
                                            " • SHA-256 verified"
                                        } else {
                                            ""
                                        }
                                    ))
                                    .font(font_caption())
                                    .color(TEXT_SECONDARY),
                                );
                            });

                            if !info.notes.is_empty() {
                                ui.add_space(SPACE_2);
                                egui::ScrollArea::vertical()
                                    .max_height(88.0)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(&info.notes)
                                                .font(font_mono_sm())
                                                .color(TEXT_MUTED),
                                        );
                                    });
                            }

                            ui.add_space(SPACE_3);
                            ui.horizontal(|ui| {
                                if widgets::compact_primary_button(
                                    ui,
                                    "Download & Upgrade",
                                    ACCENT_GREEN,
                                )
                                .clicked()
                                {
                                    app.updater.start_download(
                                        info.clone(),
                                        ui.ctx().clone(),
                                        Arc::clone(&app.window_hidden),
                                    );
                                }
                                ui.add_space(SPACE_2);
                                if widgets::ghost_button(ui, "Release Notes").clicked() {
                                    crate::win32::open_url_in_browser(&info.release_url);
                                }
                            });
                        }
                        UpdateStatus::Downloading {
                            version,
                            downloaded,
                            total,
                        } => {
                            let frac = if total > 0 {
                                (downloaded as f32 / total as f32).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("Downloading v{}...", version))
                                        .font(font_label())
                                        .color(TEXT_PRIMARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let text = if total > 0 {
                                            format!(
                                                "{:.2} / {:.2} MB",
                                                downloaded as f64 / 1_048_576.0,
                                                total as f64 / 1_048_576.0
                                            )
                                        } else {
                                            format!("{:.2} MB", downloaded as f64 / 1_048_576.0)
                                        };
                                        ui.label(
                                            egui::RichText::new(text)
                                                .font(font_mono_sm())
                                                .color(TEXT_SECONDARY),
                                        );
                                    },
                                );
                            });
                            ui.add_space(SPACE_2);
                            let (bar_rect, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 6.0),
                                egui::Sense::hover(),
                            );
                            ui.painter()
                                .rect_filled(bar_rect, 3.0, SURFACE_CONTROL);
                            let fill_w = (bar_rect.width() * frac).max(6.0);
                            let fill_rect = egui::Rect::from_min_size(
                                bar_rect.min,
                                egui::vec2(fill_w, bar_rect.height()),
                            );
                            ui.painter().rect_filled(fill_rect, 3.0, ACCENT_PRIMARY);
                        }
                        UpdateStatus::Verifying { version } => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Verifying SHA-256 signature for v{}...",
                                    version
                                ))
                                .font(font_caption())
                                .color(ACCENT_AMBER),
                            );
                        }
                        UpdateStatus::Error(err) => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(err)
                                        .font(font_caption())
                                        .color(ACCENT_RED),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if widgets::compact_secondary_button(ui, "Retry").clicked()
                                        {
                                            app.updater.check_for_updates(
                                                ui.ctx().clone(),
                                                Arc::clone(&app.window_hidden),
                                            );
                                        }
                                    },
                                );
                            });
                        }
                    }
                });
            });

            ui.add_space(SPACE_4);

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
