pub mod blue_light_tab;
pub mod color_tab;
pub mod displays_tab;
pub mod icons;
pub mod layout_canvas;
pub mod profiles_tab;
pub mod settings_tab;
pub mod widgets;

use crate::app::{AppTab, DesktopManagerApp};
use crate::blue_light::color_temp::kelvin_to_preview_rgb_u8;
use eframe::egui;
use std::sync::Arc;
use std::time::Instant;

pub const BG_BASE: egui::Color32 = egui::Color32::from_rgb(9, 11, 16);
pub const BG_SIDEBAR: egui::Color32 = egui::Color32::from_rgb(13, 16, 23);
pub const BG_CARD: egui::Color32 = egui::Color32::from_rgb(18, 22, 32);
pub const BG_RECESSED: egui::Color32 = egui::Color32::from_rgb(13, 16, 24);
pub const BG_WIDGET: egui::Color32 = egui::Color32::from_rgb(25, 31, 45);

pub const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(241, 245, 249);
pub const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(100, 116, 139);

pub const ACCENT_BLUE: egui::Color32 = egui::Color32::from_rgb(56, 189, 248);
pub const ACCENT_INDIGO: egui::Color32 = egui::Color32::from_rgb(99, 102, 241);
pub const ACCENT_AMBER: egui::Color32 = egui::Color32::from_rgb(245, 158, 11);
pub const ACCENT_GREEN: egui::Color32 = egui::Color32::from_rgb(52, 211, 153);
pub const ACCENT_RED: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);

pub fn semibold_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

fn load_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let mut has_regular = false;
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            fam.insert(0, "segoe_ui".to_owned());
        }
        has_regular = true;
    }

    let mut has_bold = false;
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
        fonts.font_data.insert(
            "segoe_ui_bold".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        has_bold = true;
    }

    let mut semibold_fam = Vec::new();
    if has_bold {
        semibold_fam.push("segoe_ui_bold".to_owned());
    }
    if has_regular {
        semibold_fam.push("segoe_ui".to_owned());
    }
    if let Some(default_prop) = fonts.families.get(&egui::FontFamily::Proportional) {
        for f in default_prop {
            if !semibold_fam.contains(f) {
                semibold_fam.push(f.clone());
            }
        }
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), semibold_fam);

    let mono_path = if std::path::Path::new(r"C:\Windows\Fonts\CascadiaMono.ttf").exists() {
        Some(r"C:\Windows\Fonts\CascadiaMono.ttf")
    } else if std::path::Path::new(r"C:\Windows\Fonts\consola.ttf").exists() {
        Some(r"C:\Windows\Fonts\consola.ttf")
    } else {
        None
    };

    if let Some(path) = mono_path {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "win_mono".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                fam.insert(0, "win_mono".to_owned());
            }
        }
    }

    ctx.set_fonts(fonts);
}

pub fn apply_theme(ctx: &egui::Context) {
    load_system_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG_BASE;
    style.visuals.window_fill = BG_CARD;
    style.visuals.window_corner_radius = egui::CornerRadius::same(14);
    style.visuals.window_stroke = egui::Stroke::NONE;
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 150),
    };
    style.visuals.extreme_bg_color = BG_RECESSED;
    style.visuals.override_text_color = Some(TEXT_PRIMARY);

    style.visuals.widgets.noninteractive.bg_fill = BG_CARD;
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT_SECONDARY);
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(10);

    style.visuals.widgets.inactive.bg_fill = BG_WIDGET;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);

    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(34, 42, 60);
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(8);

    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(30, 58, 104);
    style.visuals.widgets.active.bg_stroke = egui::Stroke::NONE;
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(8);

    style.visuals.selection.bg_fill = ACCENT_BLUE.linear_multiply(0.24);
    style.visuals.selection.stroke = egui::Stroke::NONE;

    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 28.0;
    ctx.set_style(style);
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(egui::Stroke::NONE)
        .corner_radius(14.0)
        .inner_margin(egui::Margin::same(18))
}

pub fn recessed_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_RECESSED)
        .stroke(egui::Stroke::NONE)
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(12))
}

fn handle_frameless_resize(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }

    let screen = ctx.screen_rect();
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
    let Some(pos) = pointer_pos else {
        return;
    };

    let border = 6.0;
    let left = pos.x - screen.left() <= border;
    let right = screen.right() - pos.x <= border;
    let top = pos.y - screen.top() <= border;
    let bottom = screen.bottom() - pos.y <= border;

    let (dir, cursor) = match (left, right, top, bottom) {
        (true, false, true, false) => (Some(egui::ResizeDirection::NorthWest), Some(egui::CursorIcon::ResizeNwSe)),
        (false, true, true, false) => (Some(egui::ResizeDirection::NorthEast), Some(egui::CursorIcon::ResizeNeSw)),
        (true, false, false, true) => (Some(egui::ResizeDirection::SouthWest), Some(egui::CursorIcon::ResizeNeSw)),
        (false, true, false, true) => (Some(egui::ResizeDirection::SouthEast), Some(egui::CursorIcon::ResizeNwSe)),
        (true, false, false, false) => (Some(egui::ResizeDirection::West), Some(egui::CursorIcon::ResizeWest)),
        (false, true, false, false) => (Some(egui::ResizeDirection::East), Some(egui::CursorIcon::ResizeEast)),
        (false, false, true, false) => (Some(egui::ResizeDirection::North), Some(egui::CursorIcon::ResizeNorth)),
        (false, false, false, true) => (Some(egui::ResizeDirection::South), Some(egui::CursorIcon::ResizeSouth)),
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
    accent: egui::Color32,
) -> bool {
    let desired = egui::vec2(ui.available_width(), 40.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let painter = ui.painter();

    if selected {
        painter.rect_filled(rect, 9.0, accent.linear_multiply(0.14));
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 3.0, rect.top() + 10.0),
            egui::vec2(3.0, rect.height() - 20.0),
        );
        painter.rect_filled(bar, 1.5, accent);
    } else if resp.hovered() {
        painter.rect_filled(rect, 9.0, egui::Color32::from_rgb(21, 26, 37));
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        egui::vec2(16.0, 16.0),
    );
    let fg = if selected {
        accent
    } else if resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };

    match tab {
        AppTab::Displays => icons::paint_display_icon(painter, icon_rect, fg),
        AppTab::BlueLight => icons::paint_sun_icon(painter, icon_rect, fg),
        AppTab::Color => icons::paint_palette_icon(painter, icon_rect, fg),
        AppTab::Profiles => icons::paint_layers_icon(painter, icon_rect, fg),
        AppTab::Settings => icons::paint_settings_icon(painter, icon_rect, fg),
    }

    let text_col = if selected || resp.hovered() {
        TEXT_PRIMARY
    } else {
        TEXT_SECONDARY
    };
    painter.text(
        egui::pos2(rect.left() + 42.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        if selected {
            semibold_font(13.5)
        } else {
            egui::FontId::proportional(13.5)
        },
        text_col,
    );

    resp.clicked()
}

pub fn render_app(ctx: &egui::Context, app: &mut DesktopManagerApp) {
    handle_frameless_resize(ctx);

    // Left Navigation Sidebar (borderless, no separator line)
    egui::SidePanel::left("sidebar")
        .exact_width(232.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(BG_SIDEBAR)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin::symmetric(14, 16)),
        )
        .show(ctx, |ui| {
            // App Brand Header
            ui.horizontal(|ui| {
                let (logo_rect, _) =
                    ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                icons::paint_logo(ui.painter(), logo_rect);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(
                        egui::RichText::new("Desktop Manager")
                            .font(semibold_font(14.5))
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        egui::RichText::new("Display & Color Studio")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });
            });

            ui.add_space(20.0);
            ui.label(
                egui::RichText::new("WORKSPACE")
                    .font(semibold_font(10.0))
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);

            let nav_items = [
                (AppTab::Displays, "Displays & Layout", ACCENT_BLUE),
                (AppTab::BlueLight, "Blue Light Filter", ACCENT_AMBER),
                (AppTab::Color, "Color Profiles", ACCENT_INDIGO),
                (AppTab::Profiles, "Saved Profiles", ACCENT_GREEN),
                (AppTab::Settings, "Settings", ACCENT_BLUE),
            ];

            for (tab, label, accent) in nav_items {
                if nav_button(ui, tab, label, app.active_tab == tab, accent) {
                    app.active_tab = tab;
                }
                ui.add_space(2.0);
            }

            // Bottom Live Telemetry Card
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                recessed_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("LIVE TELEMETRY")
                                .font(semibold_font(10.0))
                                .color(TEXT_MUTED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let [r, g, b] = kelvin_to_preview_rgb_u8(
                                app.blue_light_status.current_kelvin,
                                app.config.blue_light.special_mode,
                            );
                            let (dot_r, _) =
                                ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot_r.center(),
                                4.0,
                                egui::Color32::from_rgb(r, g, b),
                            );
                        });
                    });
                    ui.add_space(6.0);

                    let ddc_count = app.ddc_states.values().filter(|s| s.supported).count();
                    telemetry_row(ui, "Displays", &format!("{} active", app.monitors.len()));
                    telemetry_row(
                        ui,
                        "DDC/CI",
                        &format!("{}/{} ready", ddc_count, app.monitors.len()),
                    );
                    telemetry_row(
                        ui,
                        "Color Temp",
                        &format!("{:.0} K", app.blue_light_status.current_kelvin),
                    );
                    if let Some(fg) = &app.blue_light_status.foreground.exe_name {
                        telemetry_row(ui, "Focus App", fg);
                    }
                });
            });
        });

    // Sleek 42px Frameless Top Drag-Bar & Quick-Switch Bar (no separator line)
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    egui::TopBottomPanel::top("top_bar")
        .exact_height(42.0)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(BG_SIDEBAR)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin {
                    left: 18,
                    right: 6,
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
                ui.label(
                    egui::RichText::new("QUICK SWITCH")
                        .font(semibold_font(10.0))
                        .color(TEXT_MUTED),
                );

                if app.config.saved_profiles.is_empty() {
                    ui.label(
                        egui::RichText::new("No saved profiles yet")
                            .color(TEXT_MUTED)
                            .italics()
                            .size(11.5),
                    );
                } else {
                    let profiles = app.config.saved_profiles.clone();
                    for p in &profiles {
                        let is_active =
                            app.config.active_profile_id.as_deref() == Some(p.id.as_str());
                        let accent = egui::Color32::from_rgb(p.color[0], p.color[1], p.color[2]);
                        let btn = egui::Button::new(
                            egui::RichText::new(format!("●  {}", p.name))
                                .font(if is_active {
                                    semibold_font(11.5)
                                } else {
                                    egui::FontId::proportional(11.5)
                                })
                                .color(if is_active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if is_active {
                            accent.linear_multiply(0.24)
                        } else {
                            BG_WIDGET
                        })
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(13.0)
                        .min_size(egui::vec2(0.0, 26.0));

                        if ui.add(btn).clicked() {
                            app.apply_profile_by_id(&p.id);
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;

                    // Minimal Window Controls: Close, Maximize/Restore, Minimize
                    let (close_rect, close_resp) =
                        ui.allocate_exact_size(egui::vec2(38.0, 32.0), egui::Sense::click());
                    if close_resp.hovered() {
                        ui.painter().rect_filled(
                            close_rect,
                            7.0,
                            ACCENT_RED.linear_multiply(0.28),
                        );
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
                        ui.allocate_exact_size(egui::vec2(38.0, 32.0), egui::Sense::click());
                    if max_resp.hovered() {
                        ui.painter()
                            .rect_filled(max_rect, 7.0, egui::Color32::from_rgb(28, 35, 50));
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
                        ui.allocate_exact_size(egui::vec2(38.0, 32.0), egui::Sense::click());
                    if min_resp.hovered() {
                        ui.painter()
                            .rect_filled(min_rect, 7.0, egui::Color32::from_rgb(28, 35, 50));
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

                    ui.add_space(10.0);

                    // Refresh Button with painted vector icon
                    let (ref_rect, ref_resp) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
                    ui.painter().rect_filled(
                        ref_rect,
                        8.0,
                        if ref_resp.hovered() {
                            egui::Color32::from_rgb(34, 42, 60)
                        } else {
                            BG_WIDGET
                        },
                    );
                    icons::paint_refresh_icon(
                        ui.painter(),
                        ref_rect.shrink(6.0),
                        TEXT_PRIMARY,
                    );
                    if ref_resp
                        .on_hover_text("Refresh connected monitors & DDC/CI")
                        .clicked()
                    {
                        app.refresh_monitors();
                        app.notify("Refreshed monitor state");
                    }

                    ui.add_space(6.0);

                    // Live Blue Light Status Pill
                    let [r, g, b] = kelvin_to_preview_rgb_u8(
                        app.blue_light_status.current_kelvin,
                        app.config.blue_light.special_mode,
                    );
                    let swatch = egui::Color32::from_rgb(r, g, b);
                    let label = if !app.blue_light_status.effective_active {
                        if let Some(reason) = &app.blue_light_status.disable_reason {
                            format!("Blue Light • {}", reason.label())
                        } else {
                            "Blue Light • Off".to_string()
                        }
                    } else {
                        match app.config.blue_light.special_mode {
                            crate::config::SpecialMode::Normal => format!(
                                "Blue Light • {:.0} K ({})",
                                app.blue_light_status.current_kelvin,
                                app.blue_light_status.phase.label()
                            ),
                            crate::config::SpecialMode::Movie => "Blue Light • Movie Mode".to_string(),
                            crate::config::SpecialMode::Darkroom => "Blue Light • Darkroom".to_string(),
                        }
                    };
                    let pill = egui::Button::new(
                        egui::RichText::new(format!("●  {}", label))
                            .font(semibold_font(11.5))
                            .color(swatch),
                    )
                    .fill(BG_WIDGET)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(14.0)
                    .min_size(egui::vec2(0.0, 28.0));

                    if ui
                        .add(pill)
                        .on_hover_text("Click to toggle blue light filter")
                        .clicked()
                    {
                        if app.blue_light_engine.is_paused_temporarily() {
                            app.blue_light_engine.clear_temporary_disables();
                            app.config.blue_light.enabled = true;
                        } else {
                            app.config.blue_light.enabled = !app.config.blue_light.enabled;
                            app.blue_light_engine.update_settings(app.config.blue_light.clone(), true);
                        }
                        app.save_config();
                    }
                });
            });
        });

    // Main Content Panel
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(BG_BASE)
                .stroke(egui::Stroke::NONE)
                .inner_margin(egui::Margin::symmetric(24, 20)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match app.active_tab {
                    AppTab::Displays => displays_tab::render(ui, app),
                    AppTab::BlueLight => blue_light_tab::render(ui, app),
                    AppTab::Color => color_tab::render(ui, app),
                    AppTab::Profiles => profiles_tab::render(ui, app),
                    AppTab::Settings => settings_tab::render(ui, app),
                });
        });

    // Floating Bottom-Right Toast Notification (borderless)
    if let Some((msg, _)) = app.toast.clone() {
        egui::Area::new(egui::Id::new("floating_toast"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-22.0, -22.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(22, 28, 42))
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(12.0)
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                    })
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (d, _) = ui
                                .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(d.center(), 4.0, ACCENT_BLUE);
                            ui.label(
                                egui::RichText::new(&msg)
                                    .font(semibold_font(12.5))
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(6.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("×").size(14.0).color(TEXT_SECONDARY),
                                    )
                                    .fill(egui::Color32::TRANSPARENT)
                                    .stroke(egui::Stroke::NONE),
                                )
                                .clicked()
                            {
                                app.toast = None;
                            }
                        });
                    });
            });
    }

    // 15-Second Safety Revert Countdown Modal (borderless)
    if let Some(pending) = &app.pending_revert {
        let secs_left = pending
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            .ceil() as u32;
        let summary = pending.summary.clone();
        let mut keep = false;
        let mut revert = false;

        egui::Window::new("Keep Display Settings?")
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
                        color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 190),
                    })
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.set_min_width(380.0);
                ui.horizontal(|ui| {
                    widgets::pill_badge(ui, "SAFETY CHECK", ACCENT_AMBER);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!("{}s", secs_left))
                                .font(egui::FontId::monospace(18.0))
                                .color(ACCENT_AMBER),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(&summary)
                        .font(semibold_font(16.0))
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    egui::RichText::new(
                        "Confirm these display changes look right. Reverting automatically if unanswered.",
                    )
                    .size(12.5)
                    .color(TEXT_SECONDARY),
                );
                ui.add_space(12.0);
                let progress = (secs_left as f32 / 15.0).clamp(0.0, 1.0);
                ui.add(
                    egui::ProgressBar::new(progress)
                        .fill(ACCENT_AMBER)
                        .corner_radius(4.0),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(widgets::primary_button("Keep Changes", ACCENT_GREEN))
                        .clicked()
                    {
                        keep = true;
                    }
                    if ui.add(widgets::secondary_button("Revert Now")).clicked() {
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

fn telemetry_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(11.5).color(TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value)
                    .font(egui::FontId::monospace(11.5))
                    .color(TEXT_PRIMARY),
            );
        });
    });
}
