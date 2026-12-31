pub mod blue_light_tab;
pub mod color_tab;
pub mod displays_tab;
pub mod icons;
pub mod layout_canvas;
pub mod profiles_tab;
pub mod quick_menu;
pub mod settings_tab;
pub mod tokens;
pub mod widgets;

use crate::app::{AppTab, DesktopManagerApp, ProfileEditorState};
use crate::blue_light::color_temp::kelvin_to_preview_rgb_u8;
use crate::config::SpecialMode;
use eframe::egui;
use std::sync::Arc;
use std::time::Instant;
use tokens::*;

fn load_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Proportional: prefer Segoe UI, fall back to Tahoma / Arial.
    let prop_candidates = [
        ("segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("tahoma", r"C:\Windows\Fonts\tahoma.ttf"),
        ("arial", r"C:\Windows\Fonts\arial.ttf"),
    ];
    let mut prop_primary: Option<String> = None;
    for (name, path) in prop_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            prop_primary = Some(name.to_owned());
            break;
        }
    }
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        if let Some(name) = &prop_primary {
            fam.insert(0, name.clone());
        }
    }

    // Semibold: prefer Windows 11 Segoe UI Semibold, fall back to Bold / Regular.
    let mut semibold_fam = Vec::new();
    let semi_candidates = [
        ("segoe_ui_semibold", r"C:\Windows\Fonts\seguisb.ttf"),
        ("segoe_ui_bold", r"C:\Windows\Fonts\segoeuib.ttf"),
    ];
    for (name, path) in semi_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            semibold_fam.push(name.to_owned());
            break;
        }
    }
    if let Some(name) = &prop_primary {
        if !semibold_fam.contains(name) {
            semibold_fam.push(name.clone());
        }
    }
    if semibold_fam.is_empty() {
        if let Some(default_prop) = fonts.families.get(&egui::FontFamily::Proportional) {
            semibold_fam.extend(default_prop.iter().cloned());
        }
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), semibold_fam);

    // Monospace: prefer Cascadia Mono, fall back to Consolas / proportional.
    let mono_candidates = [
        ("win_mono", r"C:\Windows\Fonts\CascadiaMono.ttf"),
        ("consolas", r"C:\Windows\Fonts\consola.ttf"),
    ];
    let mut mono_loaded = false;
    for (name, path) in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                fam.insert(0, name.to_owned());
            }
            mono_loaded = true;
            break;
        }
    }
    if !mono_loaded {
        if let Some(name) = &prop_primary {
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                fam.insert(0, name.clone());
            }
        }
    }

    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context) {
    load_system_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = SURFACE_CANVAS;
    style.visuals.window_fill = SURFACE_OVERLAY;
    style.visuals.window_corner_radius = egui::CornerRadius::same(RADIUS_XL as u8);
    style.visuals.window_stroke = egui::Stroke::NONE;
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 12],
        blur: 32,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 165),
    };
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 160),
    };
    style.visuals.extreme_bg_color = SURFACE_RECESSED;
    style.visuals.override_text_color = Some(TEXT_PRIMARY);

    style.visuals.widgets.noninteractive.bg_fill = SURFACE_CARD;
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_SECONDARY);
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(RADIUS_LG as u8);

    style.visuals.widgets.inactive.bg_fill = SURFACE_CONTROL;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(RADIUS_MD as u8);

    style.visuals.widgets.hovered.bg_fill = SURFACE_CONTROL_HOVER;
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(RADIUS_MD as u8);

    style.visuals.widgets.active.bg_fill = SURFACE_CONTROL_ACTIVE;
    style.visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(RADIUS_MD as u8);

    style.visuals.selection.bg_fill = ACCENT_PRIMARY.linear_multiply(0.20);
    style.visuals.selection.stroke = egui::Stroke::NONE;

    style.spacing.item_spacing = egui::vec2(SPACE_2, SPACE_2);
    style.spacing.button_padding = egui::vec2(SPACE_3, SPACE_OPT_6);
    style.spacing.interact_size.y = 32.0;
    style.spacing.combo_height = 240.0;
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE_CARD)
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_XL)
        .inner_margin(egui::Margin::same(SPACE_5 as i8))
}

pub fn recessed_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(SURFACE_RECESSED)
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_LG)
        .inner_margin(egui::Margin::same(SPACE_3 as i8))
}

fn handle_frameless_resize(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }

    let screen = ctx.screen_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };

    let border = 6.0;
    let left = pos.x - screen.left() <= border;
    let right = screen.right() - pos.x <= border;
    let top = pos.y - screen.top() <= border;
    let bottom = screen.bottom() - pos.y <= border;

    let (dir, cursor) = match (left, right, top, bottom) {
        (true, false, true, false) => (
            Some(egui::ResizeDirection::NorthWest),
            Some(egui::CursorIcon::ResizeNwSe),
        ),
        (false, true, true, false) => (
            Some(egui::ResizeDirection::NorthEast),
            Some(egui::CursorIcon::ResizeNeSw),
        ),
        (true, false, false, true) => (
            Some(egui::ResizeDirection::SouthWest),
            Some(egui::CursorIcon::ResizeNeSw),
        ),
        (false, true, false, true) => (
            Some(egui::ResizeDirection::SouthEast),
            Some(egui::CursorIcon::ResizeNwSe),
        ),
        (true, false, false, false) => (
            Some(egui::ResizeDirection::West),
            Some(egui::CursorIcon::ResizeWest),
        ),
        (false, true, false, false) => (
            Some(egui::ResizeDirection::East),
            Some(egui::CursorIcon::ResizeEast),
        ),
        (false, false, true, false) => (
            Some(egui::ResizeDirection::North),
            Some(egui::CursorIcon::ResizeNorth),
        ),
        (false, false, false, true) => (
            Some(egui::ResizeDirection::South),
            Some(egui::CursorIcon::ResizeSouth),
        ),
        _ => (None, None),
    };

    if let Some(c) = cursor {
        ctx.set_cursor_icon(c);
    }

    if let Some(d) = dir {
        if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
        }
    }
}

fn nav_button(
    ui: &mut egui::Ui,
    tab: AppTab,
    label: &str,
    selected: bool,
    show_badge_dot: bool,
) -> bool {
    let desired = egui::vec2(ui.available_width(), 36.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let painter = ui.painter();

    if selected {
        let fill_alpha = if resp.is_pointer_button_down_on() {
            0.20
        } else {
            0.13
        };
        painter.rect_filled(rect, RADIUS_MD, ACCENT_PRIMARY.linear_multiply(fill_alpha));
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + SPACE_1, rect.center().y - 8.0),
            egui::vec2(3.0, 16.0),
        );
        painter.rect_filled(bar, 1.5, ACCENT_PRIMARY);
    } else if resp.hovered() {
        painter.rect_filled(rect, RADIUS_MD, SURFACE_CARD_HOVER);
    }

    if resp.has_focus() {
        painter.rect_stroke(
            rect.expand(1.0),
            RADIUS_MD + 1.0,
            egui::Stroke::new(2.0_f32, ACCENT_PRIMARY.linear_multiply(0.55)),
            egui::StrokeKind::Outside,
        );
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        egui::vec2(16.0, 16.0),
    );
    let icon_col = if selected {
        ACCENT_PRIMARY
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };

    match tab {
        AppTab::Displays => icons::paint_display_icon(painter, icon_rect, icon_col),
        AppTab::BlueLight => icons::paint_sun_icon(painter, icon_rect, icon_col),
        AppTab::Color => icons::paint_palette_icon(painter, icon_rect, icon_col),
        AppTab::Profiles => icons::paint_layers_icon(painter, icon_rect, icon_col),
        AppTab::Settings => icons::paint_settings_icon(painter, icon_rect, icon_col),
    }

    let text_col = if selected || resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let font = if selected { font_label() } else { font_body() };
    let galley = painter.layout_no_wrap(label.to_owned(), font, text_col);
    painter.galley(
        egui::pos2(rect.left() + 38.0, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );

    if show_badge_dot {
        painter.circle_filled(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            4.0,
            ACCENT_GREEN,
        );
    }

    resp.clicked()
}

pub fn render_app(ctx: &egui::Context, app: &mut DesktopManagerApp) {
    handle_frameless_resize(ctx);

    let compact = is_compact(ctx);
    let sidebar_w = if compact { 208.0 } else { 232.0 };
    let max_chips = if compact { 2usize } else { 3usize };
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    // Left Navigation Sidebar (borderless Fluent 2 NavigationView)
    egui::SidePanel::left("sidebar")
        .exact_width(sidebar_w)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(SURFACE_SHELL)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin {
                    left: SPACE_3 as i8,
                    right: SPACE_3 as i8,
                    top: 0,
                    bottom: SPACE_3 as i8,
                }),
        )
        .show(ctx, |ui| {
            // Draggable 48px Brand Lockup aligned with Top Bar
            let (brand_rect, brand_resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click_and_drag());
            if brand_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if brand_resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
            }
            let logo_rect = egui::Rect::from_center_size(
                egui::pos2(brand_rect.left() + 18.0, brand_rect.center().y),
                egui::vec2(28.0, 28.0),
            );
            icons::paint_logo(ui.painter(), logo_rect);
            let title_g = ui.painter().layout_no_wrap(
                "Desktop Manager".to_owned(),
                font_semibold(14.0),
                TEXT_PRIMARY,
            );
            ui.painter().galley(
                egui::pos2(logo_rect.right() + SPACE_2, brand_rect.center().y - 13.0),
                title_g,
                TEXT_PRIMARY,
            );
            let sub_g = ui.painter().layout_no_wrap(
                "Display Studio".to_owned(),
                font_micro(),
                TEXT_MUTED,
            );
            ui.painter().galley(
                egui::pos2(logo_rect.right() + SPACE_2, brand_rect.center().y + 3.0),
                sub_g,
                TEXT_MUTED,
            );

            ui.add_space(SPACE_4);
            ui.horizontal(|ui| {
                ui.add_space(SPACE_2);
                widgets::eyebrow(ui, "WORKSPACE");
            });
            ui.add_space(SPACE_1);

            let primary_nav = [
                (AppTab::Displays, "Displays & Layout"),
                (AppTab::BlueLight, "Blue Light Filter"),
                (AppTab::Color, "Color Profiles"),
                (AppTab::Profiles, "Saved Profiles"),
            ];
            for (tab, label) in primary_nav {
                if nav_button(ui, tab, label, app.active_tab == tab, false) {
                    app.active_tab = tab;
                }
                ui.add_space(SPACE_1);
            }

            // Bottom-Anchored Footer: Settings + Elevated Live Telemetry Card
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                egui::Frame::new()
                    .fill(SURFACE_TELEMETRY)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(RADIUS_LG)
                    .inner_margin(egui::Margin::same(SPACE_3 as i8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            widgets::eyebrow(ui, "LIVE STATUS");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let [r, g, b] = kelvin_to_preview_rgb_u8(
                                        app.blue_light_status.current_kelvin,
                                        app.config.blue_light.special_mode,
                                    );
                                    let (d, _) = ui.allocate_exact_size(
                                        egui::vec2(8.0, 8.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(
                                        d.center(),
                                        3.5,
                                        egui::Color32::from_rgb(r, g, b),
                                    );
                                },
                            );
                        });
                        ui.add_space(SPACE_2);

                        let ddc_count = app.ddc_states.values().filter(|s| s.supported).count();
                        telemetry_row(ui, "Displays", &format!("{} active", app.monitors.len()));
                        telemetry_row(
                            ui,
                            "DDC/CI",
                            &format!("{}/{} ready", ddc_count, app.monitors.len()),
                        );
                        if let Some(fg) = &app.blue_light_status.foreground.exe_name {
                            telemetry_row(ui, "Focus App", fg);
                        }
                    });

                ui.add_space(SPACE_3);
                if nav_button(
                    ui,
                    AppTab::Settings,
                    "Settings",
                    app.active_tab == AppTab::Settings,
                    app.updater.is_available(),
                ) {
                    app.active_tab = AppTab::Settings;
                }
            });
        });

    // Sleek 48px Frameless Top Drag & Command Bar
    egui::TopBottomPanel::top("top_bar")
        .exact_height(48.0)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(SURFACE_SHELL)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin {
                    left: if compact { SPACE_4 as i8 } else { SPACE_6 as i8 },
                    right: SPACE_2 as i8,
                    top: 0,
                    bottom: 0,
                }),
        )
        .show(ctx, |ui| {
            let bar_rect = ui.max_rect();
            let drag_resp = ui.interact(
                bar_rect,
                egui::Id::new("top_bar_drag_area"),
                egui::Sense::click_and_drag(),
            );
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
            }

            ui.horizontal_centered(|ui| {
                // Left Zone: Compact Quick-Switch Profile Chips
                ui.spacing_mut().item_spacing.x = SPACE_2;
                if app.config.saved_profiles.is_empty() {
                    if widgets::compact_secondary_button(ui, "+ Save Profile").clicked() {
                        app.active_tab = AppTab::Profiles;
                        app.profile_editor = Some(ProfileEditorState::default());
                    }
                } else {
                    let mut apply_id: Option<String> = None;
                    let total = app.config.saved_profiles.len();
                    for p in app.config.saved_profiles.iter().take(max_chips) {
                        let is_active =
                            app.config.active_profile_id.as_deref() == Some(p.id.as_str());
                        let accent = egui::Color32::from_rgb(p.color[0], p.color[1], p.color[2]);
                        if profile_chip(ui, &p.name, accent, is_active) {
                            apply_id = Some(p.id.clone());
                        }
                    }
                    if total > max_chips {
                        let more = format!("+{}", total - max_chips);
                        if widgets::compact_secondary_button(ui, &more)
                            .on_hover_text("View all saved profiles")
                            .clicked()
                        {
                            app.active_tab = AppTab::Profiles;
                        }
                    }
                    if let Some(id) = apply_id {
                        app.apply_profile_by_id(&id);
                    }
                }

                // Right Zone: Window Controls + Refresh + Concise Blue Light Pill
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = SPACE_OPT_2;

                    let (close_rect, close_resp) =
                        ui.allocate_exact_size(egui::vec2(40.0, 32.0), egui::Sense::click());
                    if close_resp.hovered() {
                        ui.painter().rect_filled(close_rect, RADIUS_MD, CLOSE_HOVER);
                    }
                    icons::paint_win_close(
                        ui.painter(),
                        close_rect.shrink(9.0),
                        if close_resp.hovered() {
                            egui::Color32::WHITE
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    if close_resp.on_hover_text("Close").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }

                    let (max_rect, max_resp) =
                        ui.allocate_exact_size(egui::vec2(40.0, 32.0), egui::Sense::click());
                    if max_resp.hovered() {
                        ui.painter()
                            .rect_filled(max_rect, RADIUS_MD, SURFACE_CONTROL_HOVER);
                    }
                    icons::paint_win_maximize(
                        ui.painter(),
                        max_rect.shrink(9.0),
                        if max_resp.hovered() {
                            TEXT_PRIMARY
                        } else {
                            TEXT_SECONDARY
                        },
                        is_maximized,
                    );
                    if max_resp
                        .on_hover_text(if is_maximized { "Restore" } else { "Maximize" })
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }

                    let (min_rect, min_resp) =
                        ui.allocate_exact_size(egui::vec2(40.0, 32.0), egui::Sense::click());
                    if min_resp.hovered() {
                        ui.painter()
                            .rect_filled(min_rect, RADIUS_MD, SURFACE_CONTROL_HOVER);
                    }
                    icons::paint_win_minimize(
                        ui.painter(),
                        min_rect.shrink(9.0),
                        if min_resp.hovered() {
                            TEXT_PRIMARY
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    if min_resp.on_hover_text("Minimize").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }

                    ui.add_space(SPACE_3);

                    // 32×32 Refresh Button
                    let (ref_rect, ref_resp) =
                        ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::click());
                    let ref_bg = if ref_resp.is_pointer_button_down_on() {
                        SURFACE_CONTROL_ACTIVE
                    } else if ref_resp.hovered() {
                        SURFACE_CONTROL_HOVER
                    } else {
                        SURFACE_CONTROL
                    };
                    ui.painter().rect_filled(ref_rect, RADIUS_MD, ref_bg);
                    icons::paint_refresh_icon(ui.painter(), ref_rect.shrink(8.0), TEXT_PRIMARY);
                    if ref_resp
                        .on_hover_text("Refresh connected monitors & DDC/CI")
                        .clicked()
                    {
                        app.refresh_monitors();
                        app.notify("Refreshed monitor state");
                    }

                    ui.add_space(SPACE_2);

                    // Concise Blue Light Status Pill (details in hover tooltip)
                    let [r, g, b] = kelvin_to_preview_rgb_u8(
                        app.blue_light_status.current_kelvin,
                        app.config.blue_light.special_mode,
                    );
                    let swatch = egui::Color32::from_rgb(r, g, b);
                    let (short_lbl, hover_lbl) = if !app.blue_light_status.effective_active {
                        if let Some(reason) = &app.blue_light_status.disable_reason {
                            (
                                "Paused".to_string(),
                                format!("Blue Light Filter: {} — Click to resume", reason.label()),
                            )
                        } else {
                            (
                                "Off".to_string(),
                                "Blue Light Filter is Off — Click to enable".to_string(),
                            )
                        }
                    } else {
                        match app.config.blue_light.special_mode {
                            SpecialMode::Normal => (
                                format!("{:.0} K", app.blue_light_status.current_kelvin),
                                format!(
                                    "Blue Light Filter: {:.0} K ({}) — Click to toggle",
                                    app.blue_light_status.current_kelvin,
                                    app.blue_light_status.phase.label()
                                ),
                            ),
                            SpecialMode::Movie => (
                                "Movie".to_string(),
                                "Blue Light Filter: Movie Mode — Click to toggle".to_string(),
                            ),
                            SpecialMode::Darkroom => (
                                "Darkroom".to_string(),
                                "Blue Light Filter: Darkroom Mode — Click to toggle".to_string(),
                            ),
                        }
                    };

                    if status_pill(ui, &short_lbl, swatch)
                        .on_hover_text(hover_lbl)
                        .clicked()
                    {
                        if app.blue_light_engine.is_paused_temporarily() {
                            app.blue_light_engine.clear_temporary_disables();
                            app.config.blue_light.enabled = true;
                        } else {
                            app.config.blue_light.enabled = !app.config.blue_light.enabled;
                            app.blue_light_engine
                                .update_settings(app.config.blue_light.clone(), true);
                        }
                        app.save_config();
                    }
                });
            });
        });

    // Main Content Workspace (capped to CONTENT_MAX_WIDTH on ultrawide screens)
    let margin_x = if compact { SPACE_4 as i8 } else { SPACE_6 as i8 };
    let margin_y = if compact { SPACE_4 as i8 } else { SPACE_5 as i8 };
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(SURFACE_CANVAS)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin::symmetric(margin_x, margin_y)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let avail = ui.available_width();
                    let inner_w = avail.min(CONTENT_MAX_WIDTH);
                    let side_pad = ((avail - inner_w) * 0.5).max(0.0);
                    ui.horizontal_top(|ui| {
                        if side_pad > 0.0 {
                            ui.add_space(side_pad);
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(inner_w, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(inner_w);
                                match app.active_tab {
                                    AppTab::Displays => displays_tab::render(ui, app),
                                    AppTab::BlueLight => blue_light_tab::render(ui, app),
                                    AppTab::Color => color_tab::render(ui, app),
                                    AppTab::Profiles => profiles_tab::render(ui, app),
                                    AppTab::Settings => settings_tab::render(ui, app),
                                }
                                ui.add_space(SPACE_4);
                            },
                        );
                    });
                });
        });

    // Floating Bottom-Right Toast Notification
    if let Some((msg, _)) = app.toast.clone() {
        egui::Area::new(egui::Id::new("floating_toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-SPACE_6, -SPACE_6))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(SURFACE_OVERLAY)
                    .stroke(egui::Stroke::new(1.0_f32, TONAL_RIM_OVERLAY))
                    .corner_radius(RADIUS_XL)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 20,
                        spread: 0,
                        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 160),
                    })
                    .inner_margin(egui::Margin::symmetric(SPACE_4 as i8, SPACE_3 as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = SPACE_2;
                            let (d, _) = ui
                                .allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(d.center(), 4.0, ACCENT_PRIMARY);
                            ui.label(
                                egui::RichText::new(&msg)
                                    .font(font_label())
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(SPACE_1);
                            let (xr, xresp) = ui.allocate_exact_size(
                                egui::vec2(24.0, 24.0),
                                egui::Sense::click(),
                            );
                            if xresp.hovered() {
                                ui.painter()
                                    .rect_filled(xr, RADIUS_SM, SURFACE_CONTROL_HOVER);
                            }
                            icons::paint_win_close(
                                ui.painter(),
                                xr.shrink(6.0),
                                if xresp.hovered() {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                },
                            );
                            if xresp.clicked() {
                                app.toast = None;
                            }
                        });
                    });
            });
    }

    // 15-Second Safety Revert Countdown Modal (with full-viewport scrim)
    if let Some(pending) = &app.pending_revert {
        let secs_left = pending
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            .ceil() as u32;
        let summary = pending.summary.clone();
        let mut keep = false;
        let mut revert = false;

        let _ = widgets::modal_scrim(ctx, "revert_modal_scrim", false);

        egui::Window::new("Keep Display Settings?")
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
            .show(ctx, |ui| {
                ui.set_width(352.0);
                ui.horizontal(|ui| {
                    widgets::pill_badge(ui, "SAFETY CHECK", ACCENT_AMBER);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{}s", secs_left))
                                .font(font_hero_mono())
                                .color(ACCENT_AMBER),
                        );
                    });
                });
                ui.add_space(SPACE_2);
                ui.label(
                    egui::RichText::new(&summary)
                        .font(font_card_title())
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(SPACE_1);
                ui.label(
                    egui::RichText::new(
                        "Confirm these display changes look right. Reverting automatically if unanswered.",
                    )
                    .font(font_caption())
                    .color(TEXT_SECONDARY),
                );
                ui.add_space(SPACE_4);
                let progress = (secs_left as f32 / 15.0).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(progress)
                        .fill(ACCENT_AMBER)
                        .corner_radius(RADIUS_XS),
                );
                ui.add_space(SPACE_5);
                ui.horizontal(|ui| {
                    if widgets::primary_button(ui, "Keep Changes", ACCENT_GREEN).clicked() {
                        keep = true;
                    }
                    if widgets::secondary_button(ui, "Revert Now").clicked() {
                        revert = true;
                    }
                });
            });

        if keep {
            app.pending_revert = None;
            app.notify("Display changes kept");
        } else if revert {
            app.revert_pending_display_changes();
        }
    }
}

fn profile_chip(
    ui: &mut egui::Ui,
    name: &str,
    accent: egui::Color32,
    active: bool,
) -> bool {
    let font = if active {
        font_semibold(12.0)
    } else {
        font_caption()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font.clone(), TEXT_PRIMARY);
    let desired = egui::vec2((12.0 + 7.0 + 7.0 + galley.size().x + 12.0).ceil(), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let bg = if active {
        accent.linear_multiply(0.20)
    } else if resp.hovered() {
        SURFACE_CONTROL_HOVER
    } else {
        SURFACE_CONTROL
    };
    ui.painter().rect_filled(rect, RADIUS_PILL, bg);
    let dot_c = egui::pos2(rect.left() + 14.0, rect.center().y);
    ui.painter().circle_filled(dot_c, 3.5, accent);
    let fg = if active || resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    let g = ui.painter().layout_no_wrap(name.to_owned(), font, fg);
    ui.painter().galley(
        egui::pos2(dot_c.x + 10.0, rect.center().y - g.size().y * 0.5),
        g,
        fg,
    );
    resp.clicked()
}

fn status_pill(ui: &mut egui::Ui, label: &str, swatch: egui::Color32) -> egui::Response {
    let font = font_mono_md();
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), swatch);
    let desired = egui::vec2((12.0 + 8.0 + 8.0 + galley.size().x + 12.0).ceil(), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let bg = if resp.hovered() {
        SURFACE_CONTROL_HOVER
    } else {
        SURFACE_CONTROL
    };
    ui.painter().rect_filled(rect, RADIUS_PILL, bg);
    let dot_c = egui::pos2(rect.left() + 15.0, rect.center().y);
    ui.painter()
        .circle_filled(dot_c, 5.5, swatch.linear_multiply(0.24));
    ui.painter().circle_filled(dot_c, 3.5, swatch);
    ui.painter().galley(
        egui::pos2(dot_c.x + 10.0, rect.center().y - galley.size().y * 0.5),
        galley,
        TEXT_PRIMARY,
    );
    resp
}

fn telemetry_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).font(font_micro()).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value)
                    .font(font_mono_sm())
                    .color(TEXT_PRIMARY),
            );
        });
    });
}
