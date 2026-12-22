use crate::config::SpecialMode;
use crate::blue_light::color_temp::kelvin_to_preview_rgb_u8;
use crate::ui::{semibold_font, BG_RECESSED, BG_WIDGET, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY};
use eframe::egui;
use std::ops::RangeInclusive;
use std::sync::Arc;

pub fn paint_vertical_gradient(
    painter: &egui::Painter,
    rect: egui::Rect,
    top_col: egui::Color32,
    bottom_col: egui::Color32,
) {
    let mut mesh = egui::Mesh::default();
    let v0 = egui::epaint::Vertex {
        pos: rect.left_top(),
        uv: egui::epaint::WHITE_UV,
        color: top_col,
    };
    let v1 = egui::epaint::Vertex {
        pos: rect.right_top(),
        uv: egui::epaint::WHITE_UV,
        color: top_col,
    };
    let v2 = egui::epaint::Vertex {
        pos: rect.right_bottom(),
        uv: egui::epaint::WHITE_UV,
        color: bottom_col,
    };
    let v3 = egui::epaint::Vertex {
        pos: rect.left_bottom(),
        uv: egui::epaint::WHITE_UV,
        color: bottom_col,
    };
    mesh.vertices.extend_from_slice(&[v0, v1, v2, v3]);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::Mesh(Arc::new(mesh)));
}

pub fn paint_kelvin_spectrum_bar(painter: &egui::Painter, rect: egui::Rect) {
    let segments = 24usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=segments {
        let t = i as f32 / segments as f32;
        let x = egui::lerp(rect.left()..=rect.right(), t);
        let k = 1200.0 + t * (6500.0 - 1200.0);
        let [r, g, b] = kelvin_to_preview_rgb_u8(k, SpecialMode::Normal);
        let col = egui::Color32::from_rgb(r, g, b);
        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(x, rect.top()),
            uv: egui::epaint::WHITE_UV,
            color: col,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: egui::pos2(x, rect.bottom()),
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

pub fn pill_badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    let fill = color.linear_multiply(0.16);
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(9.0)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .font(semibold_font(10.5))
                    .color(color),
            );
        });
}

pub fn section_header(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .font(semibold_font(20.0))
            .color(TEXT_PRIMARY),
    );
    if let Some(sub) = subtitle {
        ui.label(
            egui::RichText::new(sub)
                .size(12.5)
                .color(TEXT_SECONDARY),
        );
    }
}

pub fn card_title(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>) {
    ui.label(
        egui::RichText::new(title)
            .font(semibold_font(14.5))
            .color(TEXT_PRIMARY),
    );
    if let Some(sub) = subtitle {
        ui.label(egui::RichText::new(sub).size(11.5).color(TEXT_MUTED));
    }
}

pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, accent: egui::Color32) -> egui::Response {
    let desired_size = egui::vec2(42.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let painter = ui.painter();

        let off_bg = egui::Color32::from_rgb(30, 36, 50);
        let track_col = off_bg.lerp_to_gamma(accent, how_on);

        if *on {
            painter.rect_filled(
                rect.expand(2.0),
                13.0,
                accent.linear_multiply(0.22),
            );
        }

        painter.rect_filled(rect, 11.0, track_col);

        let r = 7.5;
        let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), how_on);
        let center = egui::pos2(x, rect.center().y);
        painter.circle_filled(
            center + egui::vec2(0.0, 1.0),
            r,
            egui::Color32::from_rgba_unmultiplied(0, 0, 0, 70),
        );
        painter.circle_filled(center, r, egui::Color32::from_rgb(241, 245, 249));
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
        .fill(BG_RECESSED)
        .stroke(egui::Stroke::NONE)
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .font(semibold_font(13.0))
                            .color(TEXT_PRIMARY),
                    );
                    if !subtitle.is_empty() {
                        ui.label(
                            egui::RichText::new(subtitle)
                                .size(11.5)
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
        let readout_w = 64.0;
        let track_w = (ui.available_width() - readout_w - 8.0).max(80.0);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(track_w, 24.0), egui::Sense::click_and_drag());

        let track_rect = egui::Rect::from_center_size(
            rect.center(),
            egui::vec2(rect.width() - 16.0, 6.0),
        );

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

            // Base recessed track
            painter.rect_filled(track_rect, 3.0, egui::Color32::from_rgb(28, 34, 48));

            // Active filled bar
            if norm > 0.005 {
                let fill_rect = egui::Rect::from_min_max(
                    track_rect.left_top(),
                    egui::pos2(knob_x, track_rect.bottom()),
                );
                painter.rect_filled(fill_rect, 3.0, accent);
            }

            let knob_pos = egui::pos2(knob_x, track_rect.center().y);
            if resp.hovered() || resp.dragged() {
                painter.circle_filled(knob_pos, 11.0, accent.linear_multiply(0.28));
            }
            painter.circle_filled(
                knob_pos,
                7.0,
                egui::Color32::from_rgb(235, 240, 248),
            );
            painter.circle_stroke(knob_pos, 7.0, egui::Stroke::new(1.2, accent));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(readout)
                    .font(egui::FontId::monospace(12.5))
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
        ui.allocate_ui_with_layout(
            egui::vec2(66.0, 24.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(semibold_font(12.5))
                        .color(TEXT_SECONDARY),
                );
            },
        );

        let [r, g, b] = kelvin_to_preview_rgb_u8(*val as f32, SpecialMode::Normal);
        let orb_col = egui::Color32::from_rgb(r, g, b);
        let (orb_rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(orb_rect.center(), 7.5, orb_col.linear_multiply(0.32));
        ui.painter().circle_filled(orb_rect.center(), 5.0, orb_col);

        let readout_w = 56.0;
        let track_w = (ui.available_width() - readout_w - 8.0).max(80.0);
        let (rect, resp) =
            ui.allocate_exact_size(egui::vec2(track_w, 24.0), egui::Sense::click_and_drag());
        let track_rect = egui::Rect::from_center_size(
            rect.center(),
            egui::vec2(rect.width() - 16.0, 8.0),
        );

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
                painter.circle_filled(knob_pos, 11.5, orb_col.linear_multiply(0.35));
            }
            painter.circle_filled(knob_pos, 7.0, egui::Color32::from_rgb(235, 240, 248));
            painter.circle_stroke(knob_pos, 7.0, egui::Stroke::new(1.2, orb_col));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("{} K", *val))
                    .font(egui::FontId::monospace(12.0))
                    .color(TEXT_PRIMARY),
            );
        });
    });

    changed
}

pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
    accent: egui::Color32,
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(BG_RECESSED)
        .stroke(egui::Stroke::NONE)
        .corner_radius(9.0)
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for &(val, label) in options {
                    let active = *current == val;
                    let btn = egui::Button::new(
                        egui::RichText::new(label)
                            .font(semibold_font(12.0))
                            .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                    )
                    .fill(if active {
                        accent.linear_multiply(0.24)
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(7.0)
                    .min_size(egui::vec2(0.0, 26.0));

                    if ui.add(btn).clicked() && !active {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

pub fn primary_button(text: &str, accent: egui::Color32) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .font(semibold_font(12.5))
            .color(egui::Color32::WHITE),
    )
    .fill(accent.linear_multiply(0.65))
    .stroke(egui::Stroke::NONE)
    .corner_radius(8.0)
    .min_size(egui::vec2(0.0, 32.0))
}

pub fn secondary_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(
        egui::RichText::new(text)
            .font(semibold_font(12.5))
            .color(TEXT_PRIMARY),
    )
    .fill(BG_WIDGET)
    .stroke(egui::Stroke::NONE)
    .corner_radius(8.0)
    .min_size(egui::vec2(0.0, 32.0))
}
