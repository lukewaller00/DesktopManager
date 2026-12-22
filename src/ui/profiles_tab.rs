use crate::app::{DesktopManagerApp, ProfileEditorState};
use crate::config::SavedProfile;
use crate::ui::{
    card_frame, icons, recessed_frame, semibold_font, widgets, ACCENT_BLUE, ACCENT_GREEN,
    ACCENT_RED, BG_CARD, TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui;

const PROFILE_SWATCHES: [[u8; 3]; 6] = [
    [56, 189, 248],  // Sky Blue
    [245, 158, 11],  // Amber
    [52, 211, 153],  // Emerald
    [168, 85, 247],  // Violet
    [244, 63, 94],   // Rose
    [99, 102, 241],  // Indigo
];

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::section_header(
                ui,
                "Saved Profiles",
                Some("Capture display layout, Hz, brightness, blue light filter, and ICC settings for 1-click switching"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(widgets::primary_button("+ Capture Current Setup", ACCENT_BLUE))
                .clicked()
            {
                app.profile_editor = Some(ProfileEditorState::default());
            }
        });
    });
    ui.add_space(12.0);

    if app.config.saved_profiles.is_empty() {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                let (ir, _) =
                    ui.allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::hover());
                icons::paint_layers_icon(ui.painter(), ir, ACCENT_BLUE);
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("No saved profiles yet")
                        .font(semibold_font(16.0))
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    egui::RichText::new(
                        "Save presets like Gaming (165Hz), Color-Accurate Work, or Late Night Movie.",
                    )
                    .size(12.5)
                    .color(TEXT_SECONDARY),
                );
                ui.add_space(14.0);
                if ui
                    .add(widgets::primary_button("+ Capture Current Setup", ACCENT_BLUE))
                    .clicked()
                {
                    app.profile_editor = Some(ProfileEditorState::default());
                }
                ui.add_space(24.0);
            });
        });
    } else {
        let profiles = app.config.saved_profiles.clone();
        let mut action_apply: Option<String> = None;
        let mut action_update: Option<String> = None;
        let mut action_duplicate: Option<String> = None;
        let mut action_delete: Option<String> = None;
        let mut action_edit: Option<SavedProfile> = None;

        for pair in profiles.chunks(2) {
            ui.columns(2, |cols| {
                for (col_idx, p) in pair.iter().enumerate() {
                    let is_active =
                        app.config.active_profile_id.as_deref() == Some(p.id.as_str());
                    let accent = egui::Color32::from_rgb(p.color[0], p.color[1], p.color[2]);

                    let frame = egui::Frame::new()
                        .fill(if is_active {
                            accent.linear_multiply(0.10)
                        } else {
                            BG_CARD
                        })
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(14.0)
                        .inner_margin(egui::Margin::same(16));

                    frame.show(&mut cols[col_idx], |ui| {
                        ui.horizontal(|ui| {
                            let (bar_rect, _) = ui.allocate_exact_size(
                                egui::vec2(5.0, 40.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(bar_rect, 2.5, accent);

                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&p.name)
                                            .font(semibold_font(15.5))
                                            .color(TEXT_PRIMARY),
                                    );
                                    if is_active {
                                        widgets::pill_badge(ui, "ACTIVE", accent);
                                    }
                                });
                                if !p.description.is_empty() {
                                    ui.label(
                                        egui::RichText::new(&p.description)
                                            .size(12.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                }
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(widgets::primary_button("Apply", accent))
                                        .clicked()
                                    {
                                        action_apply = Some(p.id.clone());
                                    }
                                },
                            );
                        });

                        ui.add_space(10.0);

                        // Capability pills
                        ui.horizontal_wrapped(|ui| {
                            widgets::pill_badge(
                                ui,
                                &format!("{} MONITORS", p.monitors.len()),
                                TEXT_SECONDARY,
                            );
                            if p.include_layout {
                                widgets::pill_badge(ui, "LAYOUT", ACCENT_BLUE);
                            }
                            if p.include_mode {
                                widgets::pill_badge(ui, "RES / HZ", ACCENT_BLUE);
                            }
                            if p.include_brightness {
                                widgets::pill_badge(ui, "BRIGHTNESS", ACCENT_GREEN);
                            }
                            if p.include_blue_light {
                                widgets::pill_badge(
                                    ui,
                                    "BLUE LIGHT",
                                    egui::Color32::from_rgb(245, 158, 11),
                                );
                            }
                            if p.include_icc {
                                widgets::pill_badge(
                                    ui,
                                    "ICC",
                                    egui::Color32::from_rgb(168, 85, 247),
                                );
                            }
                        });

                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if ui.add(widgets::secondary_button("Update")).clicked() {
                                action_update = Some(p.id.clone());
                            }
                            if ui.add(widgets::secondary_button("Edit")).clicked() {
                                action_edit = Some(p.clone());
                            }
                            if ui.add(widgets::secondary_button("Copy")).clicked() {
                                action_duplicate = Some(p.id.clone());
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let del_btn = egui::Button::new(
                                        egui::RichText::new("Delete")
                                            .font(semibold_font(12.0))
                                            .color(ACCENT_RED),
                                    )
                                    .fill(ACCENT_RED.linear_multiply(0.14))
                                    .stroke(egui::Stroke::NONE)
                                    .corner_radius(8.0)
                                    .min_size(egui::vec2(0.0, 30.0));
                                    if ui.add(del_btn).clicked() {
                                        action_delete = Some(p.id.clone());
                                    }
                                },
                            );
                        });
                    });
                }
            });
            ui.add_space(10.0);
        }

        if let Some(id) = action_apply {
            app.apply_profile_by_id(&id);
        }
        if let Some(id) = action_update {
            let snaps = app.capture_current_monitor_snapshots();
            let bl_snap = app.config.blue_light.clone();
            if let Some(target) = app.config.saved_profiles.iter_mut().find(|p| p.id == id) {
                target.monitors = snaps;
                target.blue_light = Some(bl_snap);
                let name = target.name.clone();
                app.save_config();
                app.notify(format!("Updated profile '{}' from current state", name));
            }
        }
        if let Some(id) = action_duplicate {
            if let Some(orig) = app.config.saved_profiles.iter().find(|p| p.id == id).cloned() {
                let mut copy = orig;
                copy.id = format!("prof_{}", chrono::Local::now().timestamp_millis());
                copy.name = format!("{} (Copy)", copy.name);
                app.config.saved_profiles.push(copy);
                app.save_config();
                app.notify("Duplicated profile");
            }
        }
        if let Some(id) = action_delete {
            app.config.saved_profiles.retain(|p| p.id != id);
            if app.config.active_profile_id.as_deref() == Some(id.as_str()) {
                app.config.active_profile_id = None;
            }
            app.save_config();
            app.notify("Deleted profile");
        }
        if let Some(p) = action_edit {
            app.profile_editor = Some(ProfileEditorState {
                editing_id: Some(p.id),
                name: p.name,
                description: p.description,
                color: p.color,
                include_layout: p.include_layout,
                include_mode: p.include_mode,
                include_brightness: p.include_brightness,
                include_blue_light: p.include_blue_light,
                include_icc: p.include_icc,
            });
        }
    }

    // Modernized Profile Capture / Edit Modal
    let mut close_modal = false;
    let mut save_modal = false;
    if let Some(ed) = &mut app.profile_editor {
        let title = if ed.editing_id.is_some() {
            "Edit Saved Profile"
        } else {
            "Capture Current Setup"
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(
                egui::Frame::new()
                    .fill(BG_CARD)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(16.0)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 14],
                        blur: 32,
                        spread: 0,
                        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 180),
                    })
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_min_width(390.0);
                ui.label(
                    egui::RichText::new(title)
                        .font(semibold_font(17.0))
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(10.0);

                ui.label(
                    egui::RichText::new("Profile Name")
                        .font(semibold_font(12.0))
                        .color(TEXT_SECONDARY),
                );
                ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(f32::INFINITY));
                ui.add_space(6.0);

                ui.label(
                    egui::RichText::new("Description (optional)")
                        .font(semibold_font(12.0))
                        .color(TEXT_SECONDARY),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut ed.description).desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);

                ui.label(
                    egui::RichText::new("Accent Color")
                        .font(semibold_font(12.0))
                        .color(TEXT_SECONDARY),
                );
                ui.horizontal(|ui| {
                    for swatch in PROFILE_SWATCHES {
                        let col = egui::Color32::from_rgb(swatch[0], swatch[1], swatch[2]);
                        let selected = ed.color == swatch;
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
                        ui.painter().circle_filled(rect.center(), 10.0, col);
                        if selected {
                            ui.painter().circle_stroke(
                                rect.center(),
                                12.5,
                                egui::Stroke::new(2.0, egui::Color32::WHITE),
                            );
                        }
                        if resp.clicked() {
                            ed.color = swatch;
                        }
                    }
                });

                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("Included Settings")
                        .font(semibold_font(12.5))
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(4.0);

                recessed_frame().show(ui, |ui| {
                    let accent = egui::Color32::from_rgb(ed.color[0], ed.color[1], ed.color[2]);
                    modal_toggle_line(ui, "Monitor placement & primary display", &mut ed.include_layout, accent);
                    modal_toggle_line(ui, "Resolution, refresh rate (Hz) & orientation", &mut ed.include_mode, accent);
                    modal_toggle_line(ui, "Brightness & contrast (DDC/CI / software)", &mut ed.include_brightness, accent);
                    modal_toggle_line(ui, "Blue light filter schedule & temperatures", &mut ed.include_blue_light, accent);
                    modal_toggle_line(ui, "ICC color profile per monitor", &mut ed.include_icc, accent);
                });

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(widgets::primary_button("Save Profile", ACCENT_BLUE))
                        .clicked()
                    {
                        save_modal = true;
                    }
                    if ui.add(widgets::secondary_button("Cancel")).clicked() {
                        close_modal = true;
                    }
                });
            });
    }

    if save_modal {
        if let Some(ed) = app.profile_editor.take() {
            let name = if ed.name.trim().is_empty() {
                "Untitled Profile".to_string()
            } else {
                ed.name.trim().to_string()
            };
            if let Some(edit_id) = ed.editing_id {
                if let Some(existing) = app
                    .config
                    .saved_profiles
                    .iter_mut()
                    .find(|p| p.id == edit_id)
                {
                    existing.name = name.clone();
                    existing.description = ed.description;
                    existing.color = ed.color;
                    existing.include_layout = ed.include_layout;
                    existing.include_mode = ed.include_mode;
                    existing.include_brightness = ed.include_brightness;
                    existing.include_blue_light = ed.include_blue_light;
                    existing.include_icc = ed.include_icc;
                }
                app.save_config();
                app.notify(format!("Updated profile '{}'", name));
            } else {
                let id = format!("prof_{}", chrono::Local::now().timestamp_millis());
                let new_prof = SavedProfile {
                    id: id.clone(),
                    name: name.clone(),
                    description: ed.description,
                    color: ed.color,
                    include_layout: ed.include_layout,
                    include_mode: ed.include_mode,
                    include_brightness: ed.include_brightness,
                    include_blue_light: ed.include_blue_light,
                    include_icc: ed.include_icc,
                    monitors: app.capture_current_monitor_snapshots(),
                    blue_light: Some(app.config.blue_light.clone()),
                };
                app.config.saved_profiles.push(new_prof);
                app.config.active_profile_id = Some(id);
                app.save_config();
                app.notify(format!("Saved profile '{}'", name));
            }
        }
    } else if close_modal {
        app.profile_editor = None;
    }
}

fn modal_toggle_line(ui: &mut egui::Ui, label: &str, val: &mut bool, accent: egui::Color32) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(12.5).color(TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::toggle_switch(ui, val, accent);
        });
    });
    ui.add_space(2.0);
}
