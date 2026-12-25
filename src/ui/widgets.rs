use crate::blue_light::color_temp::kelvin_to_preview_rgb_u8;
use crate::config::SpecialMode;
use crate::ui::icons;
use crate::ui::tokens::*;
use eframe::egui;
use std::ops::RangeInclusive;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// GPU Mesh Gradient Helpers
// ---------------------------------------------------------------------------
pub fn paint_vertical_gradient(
    painter: &egui::Painter,
    rect: egui::Rect,
    top_col: egui::Color32,
    bottom_col: egui::Color32,
) {
    let mut mesh = egui::Mesh::default();
    mesh.vertices.extend_from_slice(&[
        egui::epaint::Vertex {
            pos: rect.left_top(),
            uv: egui::epaint::WHITE_UV,
            color: top_col,
        },
        egui::epaint::Vertex {
            pos: rect.right_top(),
            uv: egui::epaint::WHITE_UV,
            color: top_col,
        },
        egui::epaint::Vertex {
            pos: rect.right_bottom(),
            uv: egui::epaint::WHITE_UV,
            color: bottom_col,
        },
        egui::epaint::Vertex {
            pos: rect.left_bottom(),
            uv: egui::epaint::WHITE_UV,
            color: bottom_col,
        },
    ]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::Mesh(Arc::new(mesh)));
}

pub fn paint_kelvin_spectrum_bar(painter: &egui::Painter, rect: egui::Rect) {
    let r = rect.height() * 0.5;
    let [lr, lg, lb] = kelvin_to_preview_rgb_u8(1200.0, SpecialMode::Normal);
    let [rr, rg, rb] = kelvin_to_preview_rgb_u8(6500.0, SpecialMode::Normal);
    let left_col = egui::Color32::from_rgb(lr, lg, lb);
    let right_col = egui::Color32::from_rgb(rr, rg, rb);

    // Smooth rounded pill end caps
    painter.circle_filled(egui::pos2(rect.left() + r, rect.center().y), r, left_col);
    painter.circle_filled(egui::pos2(rect.right() - r, rect.center().y), r, right_col);

    // Gradient mesh filling between cap centers
    let inner = egui::Rect::from_min_max(
        egui::pos2(rect.left() + r, rect.top()),
        egui::pos2(rect.right() - r, rect.bottom()),
    );
    if inner.width() <= 0.0 {
        return;
    }

    let segments = 24usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let x = egui::lerp(inner.left()..=inner.right(), t);
        let k = 1200.0 + t * (6500.0 - 1200.0);
        let [cr, cg, cb] = kelvin_to_preview_rgb_u8(k, SpecialMode::Normal);
        let col = egui::Color32::from_rgb(cr, cg, cb);
        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(x, inner.top()),
            uv: egui::epaint::WHITE_UV,
            color: col,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(x, inner.bottom()),
            uv: egui::epaint::WHITE_UV,
            color: col,
        });
    }
    for i in 0..segments {
        let base = (i * 2) as u32;
        mesh.add_triangle(base, base + 2, base + 3);
        mesh.add_triangle(base, base + 3, base + 1);
    }
    painter.add(egui::Shape::Mesh(Arc::new(mesh)));
}

// ---------------------------------------------------------------------------
// Typography, Headers & Badges
// ---------------------------------------------------------------------------
pub fn section_header(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .font(font_page_title())
            .color(TEXT_PRIMARY),
    );
    if let Some(sub) = subtitle {
        ui.add_space(SPACE_OPT_2);
        ui.label(
            egui::RichText::new(sub)
                .font(font_caption())
                .color(TEXT_SECONDARY),
        );
    }
}

pub fn card_title(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .font(font_card_title())
            .color(TEXT_PRIMARY),
    );
    if let Some(sub) = subtitle {
        ui.label(
            egui::RichText::new(sub)
                .font(font_caption())
                .color(TEXT_MUTED),
        );
    }
}

pub fn eyebrow(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(font_micro())
            .color(TEXT_MUTED),
    );
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(color.linear_multiply(0.15))
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_PILL)
        .inner_margin(egui::Margin::symmetric(SPACE_2 as i8, 3))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .font(font_micro())
                    .color(color),
            );
        });
}

// ---------------------------------------------------------------------------
// Layout Helpers
// ---------------------------------------------------------------------------
pub fn two_col_grid(
    ui: &mut egui::Ui,
    gutter: f32,
    mut col: impl FnMut(&mut egui::Ui, usize),
) {
    let total = ui.available_width();
    let col_w = ((total - gutter) * 0.5).floor().max(120.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(
            egui::vec2(col_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(col_w);
                col(ui, 0);
            },
        );
        ui.add_space(gutter);
        ui.allocate_ui_with_layout(
            egui::vec2(col_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(col_w);
                col(ui, 1);
            },
        );
    });
}

pub struct MonitorSelectorItem<'a> {
    pub index: usize,
    pub name: &'a str,
    pub meta: &'a str,
    pub is_primary: bool,
}

pub fn monitor_selector_strip(
    ui: &mut egui::Ui,
    items: &[MonitorSelectorItem<'_>],
    selected_idx: &mut usize,
    accent: egui::Color32,
) {
    if items.is_empty() {
        return;
    }
    let gap = SPACE_3;
    let avail = ui.available_width();
    let count = items.len() as f32;
    let fit_w = ((avail - gap * (count - 1.0)) / count).floor();
    let card_w = fit_w.clamp(208.0, 290.0);
    let card_h = 60.0;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
        for (i, item) in items.iter().enumerate() {
            let sel = i == *selected_idx;
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click());
            let painter = ui.painter();

            let bg = if sel {
                accent.linear_multiply(0.14)
            } else if resp.hovered() {
                SURFACE_CARD_HOVER
            } else {
                SURFACE_CARD
            };
            painter.rect_filled(rect, RADIUS_LG, bg);

            if sel {
                let bar = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 3.0, rect.top() + 12.0),
                    egui::vec2(3.0, rect.height() - 24.0),
                );
                painter.rect_filled(bar, 1.5, accent);
            }

            if resp.has_focus() {
                painter.rect_stroke(
                    rect.expand(1.0),
                    RADIUS_LG + 1.0,
                    egui::Stroke::new(2.0_f32, accent.linear_multiply(0.55)),
                    egui::StrokeKind::Outside,
                );
            }

            // 36×36 icon well
            let well = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 28.0, rect.center().y),
                egui::vec2(36.0, 36.0),
            );
            painter.rect_filled(
                well,
                RADIUS_MD,
                if sel {
                    accent.linear_multiply(0.18)
                } else {
                    SURFACE_RECESSED
                },
            );
            icons::paint_display_icon(
                painter,
                well.shrink(7.0),
                if sel { accent } else { TEXT_SECONDARY },
            );

            // Title + meta
            let text_left = well.right() + SPACE_3;
            let right_pad = if item.is_primary { 28.0 } else { 12.0 };
            let max_text_w = (rect.right() - text_left - right_pad).max(40.0);

            let title = format!("{}. {}", item.index, item.name);
            let title_galley = painter.layout(
                title,
                font_label(),
                TEXT_PRIMARY,
                max_text_w,
            );
            let title_pos = egui::pos2(text_left, rect.top() + 13.0);
            painter.galley(title_pos, title_galley, TEXT_PRIMARY);

            let meta_galley = painter.layout(
                item.meta.to_owned(),
                font_mono_sm(),
                TEXT_SECONDARY,
                max_text_w,
            );
            let meta_pos = egui::pos2(text_left, rect.top() + 33.0);
            painter.galley(meta_pos, meta_galley, TEXT_SECONDARY);

            if item.is_primary {
                let star_r = egui::Rect::from_center_size(
                    egui::pos2(rect.right() - 16.0, rect.top() + 18.0),
                    egui::vec2(12.0, 12.0),
                );
                icons::paint_star_icon(painter, star_r, ACCENT_AMBER, true);
            }

            if resp.clicked() {
                *selected_idx = i;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// State-Aware Buttons (Galley-Measured Widths, Fluent 2 Hover/Press/Focus)
// ---------------------------------------------------------------------------
pub enum ButtonVariant {
    Primary(egui::Color32),
    Secondary,
    Ghost,
    Danger,
}

pub fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    variant: ButtonVariant,
    height: f32,
    pad_x: f32,
    enabled: bool,
) -> egui::Response {
    let font = if height <= 28.0 {
        font_semibold(12.0)
    } else {
        font_label()
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), TEXT_PRIMARY);
    let desired = egui::vec2((galley.size().x + pad_x * 2.0).ceil(), height);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    if ui.is_rect_visible(rect) {
        let (fill, text_col) = if !enabled {
            match variant {
                ButtonVariant::Ghost => (egui::Color32::TRANSPARENT, TEXT_DISABLED),
                _ => (SURFACE_CONTROL_DISABLED, TEXT_DISABLED),
            }
        } else {
            let hovered = resp.hovered();
            let pressed = resp.is_pointer_button_down_on();
            match variant {
                ButtonVariant::Primary(accent) => {
                    let f = if pressed {
                        accent.lerp_to_gamma(egui::Color32::BLACK, 0.14)
                    } else if hovered {
                        accent.lerp_to_gamma(egui::Color32::WHITE, 0.14)
                    } else {
                        accent
                    };
                    (f, ink_on_fill(accent))
                }
                ButtonVariant::Secondary => {
                    let f = if pressed {
                        SURFACE_CONTROL_ACTIVE
                    } else if hovered {
                        SURFACE_CONTROL_HOVER
                    } else {
                        SURFACE_CONTROL
                    };
                    (f, TEXT_PRIMARY)
                }
                ButtonVariant::Ghost => {
                    if pressed {
                        (SURFACE_CONTROL_HOVER, TEXT_PRIMARY)
                    } else if hovered {
                        (SURFACE_CONTROL, TEXT_PRIMARY)
                    } else {
                        (egui::Color32::TRANSPARENT, TEXT_SECONDARY)
                    }
                }
                ButtonVariant::Danger => {
                    let alpha = if pressed {
                        0.32
                    } else if hovered {
                        0.24
                    } else {
                        0.14
                    };
                    (ACCENT_RED.linear_multiply(alpha), ACCENT_RED)
                }
            }
        };

        let painter = ui.painter();
        if fill != egui::Color32::TRANSPARENT {
            painter.rect_filled(rect, RADIUS_MD, fill);
        }
        if resp.has_focus() {
            painter.rect_stroke(
                rect.expand(1.0),
                RADIUS_MD + 1.0,
                egui::Stroke::new(2.0_f32, ACCENT_PRIMARY.linear_multiply(0.55)),
                egui::StrokeKind::Outside,
            );
        }
        let text_pos = rect.center() - galley.size() * 0.5;
        let galley_colored = ui.painter().layout_no_wrap(label.to_owned(), font, text_col);
        painter.galley(text_pos, galley_colored, text_col);
    }

    resp
}

pub fn primary_button(ui: &mut egui::Ui, label: &str, accent: egui::Color32) -> egui::Response {
    action_button(ui, label, ButtonVariant::Primary(accent), 32.0, 14.0, true)
}

pub fn compact_primary_button(
    ui: &mut egui::Ui,
    label: &str,
    accent: egui::Color32,
) -> egui::Response {
    action_button(ui, label, ButtonVariant::Primary(accent), 28.0, 12.0, true)
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    action_button(ui, label, ButtonVariant::Secondary, 32.0, 14.0, true)
}

pub fn compact_secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    action_button(ui, label, ButtonVariant::Secondary, 28.0, 12.0, true)
}

pub fn ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    action_button(ui, label, ButtonVariant::Ghost, 28.0, 10.0, true)
}

pub fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    action_button(ui, label, ButtonVariant::Danger, 28.0, 12.0, true)
}

pub fn icon_secondary_button(
    ui: &mut egui::Ui,
    label: &str,
    icon_color: egui::Color32,
    tint_active: Option<egui::Color32>,
    paint_icon: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) -> egui::Response {
    let font = font_label();
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), TEXT_PRIMARY);
    let icon_sz = 14.0;
    let desired = egui::vec2((12.0 + icon_sz + SPACE_2 + galley.size().x + 12.0).ceil(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());

    if ui.is_rect_visible(rect) {
        let bg = if let Some(accent) = tint_active {
            if resp.hovered() {
                accent.linear_multiply(0.28)
            } else {
                accent.linear_multiply(0.18)
            }
        } else if resp.is_pointer_button_down_on() {
            SURFACE_CONTROL_ACTIVE
        } else if resp.hovered() {
            SURFACE_CONTROL_HOVER
        } else {
            SURFACE_CONTROL
        };

        let painter = ui.painter();
        painter.rect_filled(rect, RADIUS_MD, bg);
        if resp.has_focus() {
            painter.rect_stroke(
                rect.expand(1.0),
                RADIUS_MD + 1.0,
                egui::Stroke::new(2.0_f32, ACCENT_PRIMARY.linear_multiply(0.55)),
                egui::StrokeKind::Outside,
            );
        }
        let icon_r = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 12.0 + icon_sz * 0.5, rect.center().y),
            egui::vec2(icon_sz, icon_sz),
        );
        paint_icon(painter, icon_r, icon_color);
        let text_pos = egui::pos2(
            icon_r.right() + SPACE_2,
            rect.center().y - galley.size().y * 0.5,
        );
        painter.galley(text_pos, galley, TEXT_PRIMARY);
    }

    resp
}

// ---------------------------------------------------------------------------
// Toggle Switch (40×20px Fluent 2 High-Contrast)
// ---------------------------------------------------------------------------
pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, accent: egui::Color32) -> egui::Response {
    let desired_size = egui::vec2(40.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let painter = ui.painter();

        let off_bg = if response.hovered() {
            SURFACE_CONTROL_HOVER
        } else {
            SURFACE_CONTROL
        };
        let on_bg = if response.hovered() {
            accent.lerp_to_gamma(egui::Color32::WHITE, 0.12)
        } else {
            accent
        };
        let track_col = off_bg.lerp_to_gamma(on_bg, how_on);

        if *on && response.hovered() {
            painter.rect_filled(rect.expand(2.0), 12.0, accent.linear_multiply(0.20));
        }
        painter.rect_filled(rect, 10.0, track_col);

        if response.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                12.0,
                egui::Stroke::new(2.0_f32, accent.linear_multiply(0.55)),
                egui::StrokeKind::Outside,
            );
        }

        let r = 7.0;
        let x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), how_on);
        let center = egui::pos2(x, rect.center().y);
        let off_thumb = if response.hovered() {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        let thumb_col = off_thumb.lerp_to_gamma(ink_on_fill(accent), how_on);
        painter.circle_filled(center, r, thumb_col);
    }

    response
}

pub fn setting_toggle_row(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    val: &mut bool,
    accent: egui::Color32,
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(SURFACE_RECESSED)
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_LG)
        .inner_margin(egui::Margin::symmetric(SPACE_4 as i8, SPACE_3 as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_OPT_2;
                    ui.label(
                        egui::RichText::new(title)
                            .font(font_label())
                            .color(TEXT_PRIMARY),
                    );
                    if !subtitle.is_empty() {
                        ui.label(
                            egui::RichText::new(subtitle)
                                .font(font_caption())
                                .color(TEXT_SECONDARY),
                        );
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if toggle_switch(ui, val, accent).changed() {
                        changed = true;
                    }
                });
            });
        });
    changed
}

// ---------------------------------------------------------------------------
// Sliders (Fluent 2 Filled Track + Colored Core Thumb)
// ---------------------------------------------------------------------------
pub fn modern_slider_u32(
    ui: &mut egui::Ui,
    val: &mut u32,
    range: RangeInclusive<u32>,
    accent: egui::Color32,
    suffix: &str,
) -> bool {
    let min = *range.start() as f32;
    let max = *range.end() as f32;
    let mut f = *val as f32;
    let text = format!("{}{}", *val, suffix);
    let changed = modern_slider_core(ui, &mut f, min..=max, accent, &text);
    if changed {
        *val = f.round().clamp(min, max) as u32;
    }
    changed
}

pub fn modern_slider_f32(
    ui: &mut egui::Ui,
    val: &mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    accent: egui::Color32,
    readout: &str,
) -> bool {
    let mut f = *val;
    let changed = modern_slider_core(ui, &mut f, range.clone(), accent, readout);
    if changed {
        if step > 0.0 {
            f = (f / step).round() * step;
        }
        *val = f.clamp(*range.start(), *range.end());
    }
    changed
}

fn modern_slider_core(
    ui: &mut egui::Ui,
    val: &mut f32,
    range: RangeInclusive<f32>,
    accent: egui::Color32,
    readout: &str,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-5);
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_2;
        let readout_w = 56.0;
        let track_w = (ui.available_width() - readout_w - SPACE_2).max(80.0);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(track_w, 28.0), egui::Sense::click_and_drag());

        let track_rect =
            egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width() - 14.0, 6.0));

        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let norm = ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                let next = min + norm * span;
                if (next - *val).abs() > 1e-4 {
                    *val = next;
                    changed = true;
                }
            }
        }

        if ui.is_rect_visible(rect) {
            let norm = ((*val - min) / span).clamp(0.0, 1.0);
            let knob_x = egui::lerp(track_rect.left()..=track_rect.right(), norm);
            let painter = ui.painter();

            painter.rect_filled(track_rect, 3.0, SURFACE_CONTROL);

            if norm > 0.005 {
                let fill_rect = egui::Rect::from_min_max(
                    track_rect.left_top(),
                    egui::pos2(knob_x, track_rect.bottom()),
                );
                painter.rect_filled(fill_rect, 3.0, accent);
            }

            let knob_pos = egui::pos2(knob_x, track_rect.center().y);
            let active = resp.hovered() || resp.dragged();
            if active {
                painter.circle_filled(knob_pos, 11.0, accent.linear_multiply(0.24));
            }
            painter.circle_filled(knob_pos, 7.0, TEXT_PRIMARY);
            painter.circle_filled(knob_pos, if active { 4.0 } else { 3.0 }, accent);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(readout)
                    .font(font_mono_md())
                    .color(TEXT_PRIMARY),
            );
        });
    });

    changed
}

pub fn kelvin_gradient_slider(ui: &mut egui::Ui, label: &str, val: &mut u32) -> bool {
    let min = 1200.0f32;
    let max = 6500.0f32;
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_2;
        ui.allocate_ui_with_layout(
            egui::vec2(68.0, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(font_semibold(12.0))
                        .color(TEXT_SECONDARY),
                );
            },
        );

        let [r, g, b] = kelvin_to_preview_rgb_u8(*val as f32, SpecialMode::Normal);
        let orb_col = egui::Color32::from_rgb(r, g, b);
        let (orb_rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(orb_rect.center(), 7.5, orb_col.linear_multiply(0.28));
        ui.painter().circle_filled(orb_rect.center(), 4.5, orb_col);

        let readout_w = 56.0;
        let track_w = (ui.available_width() - readout_w - SPACE_2).max(80.0);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(track_w, 28.0), egui::Sense::click_and_drag());
        let track_rect =
            egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width() - 16.0, 8.0));

        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let norm = ((pos.x - track_rect.left()) / track_rect.width()).clamp(0.0, 1.0);
                let next = ((min + norm * (max - min)) / 50.0).round() as u32 * 50;
                let clamped = next.clamp(1200, 6500);
                if clamped != *val {
                    *val = clamped;
                    changed = true;
                }
            }
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            paint_kelvin_spectrum_bar(painter, track_rect);

            let norm = ((*val as f32 - min) / (max - min)).clamp(0.0, 1.0);
            let knob_x = egui::lerp(track_rect.left()..=track_rect.right(), norm);
            let knob_pos = egui::pos2(knob_x, track_rect.center().y);

            if resp.hovered() || resp.dragged() {
                painter.circle_filled(knob_pos, 12.0, orb_col.linear_multiply(0.30));
            }
            painter.circle_filled(knob_pos, 8.0, TEXT_PRIMARY);
            painter.circle_filled(knob_pos, 4.0, orb_col);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{} K", *val))
                    .font(font_mono_md())
                    .color(TEXT_PRIMARY),
            );
        });
    });

    changed
}

// ---------------------------------------------------------------------------
// Segmented Control
// ---------------------------------------------------------------------------
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
    accent: egui::Color32,
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(SURFACE_RECESSED)
        .stroke(egui::Stroke::NONE)
        .corner_radius(RADIUS_LG)
        .inner_margin(egui::Margin::same(SPACE_1 as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_1;
                for &(val, label) in options {
                    let active = *current == val;
                    let font = if active {
                        font_semibold(12.0)
                    } else {
                        font_caption()
                    };
                    let galley = ui
                        .painter()
                        .layout_no_wrap(label.to_owned(), font.clone(), TEXT_PRIMARY);
                    let desired = egui::vec2((galley.size().x + 24.0).ceil(), 28.0);
                    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
                    let bg = if active {
                        accent.linear_multiply(0.22)
                    } else if resp.hovered() {
                        SURFACE_CONTROL.linear_multiply(0.65)
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    if bg != egui::Color32::TRANSPARENT {
                        ui.painter().rect_filled(rect, RADIUS_SM, bg);
                    }
                    let fg = if active || resp.hovered() {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    };
                    let g = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
                    ui.painter().galley(rect.center() - g.size() * 0.5, g, fg);

                    if resp.clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

// ---------------------------------------------------------------------------
// Modal Backdrop Scrim
// ---------------------------------------------------------------------------
pub fn modal_scrim(ctx: &egui::Context, id_salt: &str, dismiss_on_click: bool) -> bool {
    let screen = ctx.screen_rect();
    let mut dismissed = false;
    egui::Area::new(egui::Id::new(id_salt))
        .fixed_pos(egui::Pos2::ZERO)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0.0, SCRIM_MODAL);
            if dismiss_on_click && resp.clicked() {
                dismissed = true;
            }
        });
    dismissed
}
