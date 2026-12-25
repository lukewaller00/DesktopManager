use crate::app::{DesktopManagerApp, ProfileEditorState};
use crate::config::SavedProfile;
use crate::ui::tokens::*;
use crate::ui::{card_frame, icons, recessed_frame, widgets};
use eframe::egui;

pub fn render(ui: &mut egui::Ui, app: &mut DesktopManagerApp) {
    let gutter = grid_gutter(ui.ctx());

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            widgets::section_header(
                ui,
                "Saved Profiles",
                Some("Capture display layout, Hz, brightness, blue light filter, and ICC settings for 1-click switching"),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::primary_button(ui, "+ Capture Current Setup", ACCENT_PRIMARY).clicked() {
                app.profile_editor = Some(ProfileEditorState::default());
            }
        });
    });
    ui.add_space(SPACE_4);

    if app.config.saved_profiles.is_empty() {
        card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(SPACE_8);
                let (ir, _) =
                    ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                icons::paint_layers_icon(ui.painter(), ir, ACCENT_PRIMARY);
                ui.add_space(SPACE_3);
                ui.label(
                    egui::RichText::new("No saved profiles yet")
                        .font(font_card_title())
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(SPACE_1);
                ui.label(
                    egui::RichText::new(
                        "Save presets like Gaming (165Hz), Color-Accurate Work, or Late Night Movie.",
                    )
                    .font(font_body())
                    .color(TEXT_SECONDARY),
                );
                ui.add_space(SPACE_4);
                if widgets::primary_button(ui, "+ Capture Current Setup", ACCENT_PRIMARY).clicked()
                {
                    app.profile_editor = Some(ProfileEditorState::default());
                }
                ui.add_space(SPACE_8);
            });
        });
    } else {
        let mut action_apply: Option<String> = None;
        let mut action_update: Option<String> = None;
        let mut action_duplicate: Option<String> = None;
        let mut action_delete: Option<String> = None;
        let mut action_edit: Option<SavedProfile> = None;

        let active_id = app.config.active_profile_id.as_deref().map(str::to_owned);
        for pair in app.config.saved_profiles.chunks(2) {
            widgets::two_col_grid(ui, gutter, |ui, col| {
                if col == 0 {
                    render_profile_card(
                        ui,
                        &pair[0],
                        active_id.as_deref() == Some(pair[0].id.as_str()),
                        &mut action_apply,
                        &mut action_update,
                        &mut action_duplicate,
                        &mut action_delete,
                        &mut action_edit,
                    );
                } else if let Some(p) = pair.get(1) {
                    render_profile_card(
                        ui,
                        p,
                        active_id.as_deref() == Some(p.id.as_str()),
                        &mut action_apply,
                        &mut action_update,
                        &mut action_duplicate,
                        &mut action_delete,
                        &mut action_edit,
                    );
                }
            });
            ui.add_space(SPACE_4);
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
                copy.id = format!("prof_{}", crate::win32::unix_millis_now());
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

    // Capture / Edit Profile Modal with full-viewport backdrop scrim
    let mut close_modal = false;
    let mut save_modal = false;
    if app.profile_editor.is_some() {
        if widgets::modal_scrim(ui.ctx(), "profile_editor_scrim", true) {
            close_modal = true;
        }
    }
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
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(
                egui::Frame::new()
                    .fill(SURFACE_OVERLAY)
                    .stroke(egui::Stroke::new(1.0_f32, TONAL_RIM_OVERLAY))
                    .corner_radius(RADIUS_2XL)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 16],
                        blur: 36,
                        spread: 0,
                        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 190),
                    })
                    .inner_margin(egui::Margin::same(SPACE_6 as i8)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_width(372.0);
                ui.label(
                    egui::RichText::new(title)
                        .font(font_semibold(18.0))
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(SPACE_4);

                ui.label(
                    egui::RichText::new("Profile Name")
                        .font(font_caption())
                        .color(TEXT_SECONDARY),
                );
                ui.add(egui::TextEdit::singleline(&mut ed.name).desired_width(f32::INFINITY));
                ui.add_space(SPACE_3);

                ui.label(
                    egui::RichText::new("Description (optional)")
                        .font(font_caption())
                        .color(TEXT_SECONDARY),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut ed.description).desired_width(f32::INFINITY),
                );
                ui.add_space(SPACE_4);

                ui.label(
                    egui::RichText::new("Accent Color")
                        .font(font_caption())
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(SPACE_1);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_2;
                    for swatch in PROFILE_SWATCHES {
                        let col = egui::Color32::from_rgb(swatch[0], swatch[1], swatch[2]);
                        let selected = ed.color == swatch;
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
                        // Tonal halo ring when selected (zero harsh white stroke)
                        if selected {
                            ui.painter()
                                .circle_filled(rect.center(), 13.0, col.linear_multiply(0.55));
                            ui.painter()
                                .circle_filled(rect.center(), 11.0, SURFACE_OVERLAY);
                        } else if resp.hovered() {
                            ui.painter()
                                .circle_filled(rect.center(), 12.0, col.linear_multiply(0.28));
                        }
                        ui.painter().circle_filled(rect.center(), 9.0, col);
                        if resp.clicked() {
                            ed.color = swatch;
                        }
                    }
                });

                ui.add_space(SPACE_4);
                ui.label(
                    egui::RichText::new("Included Settings")
                        .font(font_label())
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(SPACE_1);

                recessed_frame().show(ui, |ui| {
                    let accent = egui::Color32::from_rgb(ed.color[0], ed.color[1], ed.color[2]);
                    modal_toggle_line(
                        ui,
                        "Monitor placement & primary display",
                        &mut ed.include_layout,
                        accent,
                    );
                    modal_toggle_line(
                        ui,
                        "Resolution, refresh rate (Hz) & orientation",
                        &mut ed.include_mode,
                        accent,
                    );
                    modal_toggle_line(
                        ui,
                        "Brightness & contrast (DDC/CI / software)",
                        &mut ed.include_brightness,
                        accent,
                    );
                    modal_toggle_line(
                        ui,
                        "Blue light filter schedule & temperatures",
                        &mut ed.include_blue_light,
                        accent,
                    );
                    modal_toggle_line(
                        ui,
                        "ICC color profile per monitor",
                        &mut ed.include_icc,
                        accent,
                    );
                });

                ui.add_space(SPACE_5);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_2;
                    if widgets::primary_button(ui, "Save Profile", ACCENT_PRIMARY).clicked() {
                        save_modal = true;
                    }
                    if widgets::secondary_button(ui, "Cancel").clicked() {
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
                let id = format!("prof_{}", crate::win32::unix_millis_now());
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

#[allow(clippy::too_many_arguments)]
fn render_profile_card(
    ui: &mut egui::Ui,
    p: &SavedProfile,
    is_active: bool,
    action_apply: &mut Option<String>,
    action_update: &mut Option<String>,
    action_duplicate: &mut Option<String>,
    action_delete: &mut Option<String>,
    action_edit: &mut Option<SavedProfile>,
) {
    let accent = egui::Color32::from_rgb(p.color[0], p.color[1], p.color[2]);
    let fill = if is_active {
        SURFACE_CARD.lerp_to_gamma(accent, 0.08)
    } else {
        SURFACE_CARD
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_XL)
        .inner_margin(egui::Margin::same(SPACE_5 as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (bar_rect, _) =
                    ui.allocate_exact_size(egui::vec2(4.0, 36.0), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, 2.0, accent);

                ui.add_space(SPACE_1);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_OPT_2;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(&p.name)
                                .font(font_card_title())
                                .color(TEXT_PRIMARY),
                        );
                        if is_active {
                            widgets::pill_badge(ui, "ACTIVE", accent);
                        }
                    });
                    if !p.description.is_empty() {
                        ui.label(
                            egui::RichText::new(&p.description)
                                .font(font_caption())
                                .color(TEXT_SECONDARY),
                        );
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::primary_button(ui, "Apply", accent).clicked() {
                        *action_apply = Some(p.id.clone());
                    }
                });
            });

            ui.add_space(SPACE_3);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(SPACE_1, SPACE_1);
                widgets::pill_badge(
                    ui,
                    &format!("{} MONITORS", p.monitors.len()),
                    TEXT_SECONDARY,
                );
                if p.include_layout {
                    widgets::pill_badge(ui, "LAYOUT", ACCENT_PRIMARY);
                }
                if p.include_mode {
                    widgets::pill_badge(ui, "RES / HZ", ACCENT_PRIMARY);
                }
                if p.include_brightness {
                    widgets::pill_badge(ui, "BRIGHTNESS", ACCENT_GREEN);
                }
                if p.include_blue_light {
                    widgets::pill_badge(ui, "BLUE LIGHT", ACCENT_AMBER);
                }
                if p.include_icc {
                    widgets::pill_badge(ui, "ICC", ACCENT_INDIGO);
                }
            });

            ui.add_space(SPACE_4);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_2;
                if widgets::compact_secondary_button(ui, "Update").clicked() {
                    *action_update = Some(p.id.clone());
                }
                if widgets::compact_secondary_button(ui, "Edit").clicked() {
                    *action_edit = Some(p.clone());
                }
                if widgets::compact_secondary_button(ui, "Copy").clicked() {
                    *action_duplicate = Some(p.id.clone());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::danger_button(ui, "Delete").clicked() {
                        *action_delete = Some(p.id.clone());
                    }
                });
            });
        });
}

fn modal_toggle_line(ui: &mut egui::Ui, label: &str, val: &mut bool, accent: egui::Color32) {
    ui.horizontal(|ui| {
        ui.set_min_height(30.0);
        ui.label(egui::RichText::new(label).font(font_body()).color(TEXT_PRIMARY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            widgets::toggle_switch(ui, val, accent);
        });
    });
    ui.add_space(SPACE_1);
}
