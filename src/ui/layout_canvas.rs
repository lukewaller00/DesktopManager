use crate::app::MonitorDraft;
use crate::ui::{
    icons, semibold_font, widgets, ACCENT_AMBER, ACCENT_BLUE, ACCENT_GREEN, ACCENT_RED, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use eframe::egui;

/// Magnetic snapping in pixel coordinates against all other monitor edges and corners,
/// plus optional snapped alignment guide coordinates `(guide_x, guide_y)`.
pub fn snap_monitor_with_guides(
    idx: usize,
    proposed_x: i32,
    proposed_y: i32,
    drafts: &[MonitorDraft],
    snap_threshold_px: i32,
) -> (i32, i32, Option<i32>, Option<i32>) {
    let w = drafts[idx].width as i32;
    let h = drafts[idx].height as i32;

    let mut best_dx: Option<(i32, i32)> = None; // (delta, guide_x)
    let mut best_dy: Option<(i32, i32)> = None; // (delta, guide_y)

    for (j, other) in drafts.iter().enumerate() {
        if j == idx {
            continue;
        }
        let ow = other.width as i32;
        let oh = other.height as i32;

        let x_candidates = [
            (other.x - proposed_x, other.x),
            ((other.x + ow) - proposed_x, other.x + ow),
            (other.x - (proposed_x + w), other.x),
            ((other.x + ow) - (proposed_x + w), other.x + ow),
        ];
        for (dx, gx) in x_candidates {
            if dx.abs() <= snap_threshold_px {
                if best_dx.map_or(true, |(b, _)| dx.abs() < b.abs()) {
                    best_dx = Some((dx, gx));
                }
            }
        }

        let y_candidates = [
            (other.y - proposed_y, other.y),
            ((other.y + oh) - proposed_y, other.y + oh),
            (other.y - (proposed_y + h), other.y),
            ((other.y + oh) - (proposed_y + h), other.y + oh),
        ];
        for (dy, gy) in y_candidates {
            if dy.abs() <= snap_threshold_px {
                if best_dy.map_or(true, |(b, _)| dy.abs() < b.abs()) {
                    best_dy = Some((dy, gy));
                }
            }
        }
    }

    (
        proposed_x + best_dx.map_or(0, |(d, _)| d),
        proposed_y + best_dy.map_or(0, |(d, _)| d),
        best_dx.map(|(_, gx)| gx),
        best_dy.map(|(_, gy)| gy),
    )
}

/// Magnetic snapping in pixel coordinates against all other monitor edges and corners.
#[allow(dead_code)]
pub fn snap_monitor_position(
    idx: usize,
    proposed_x: i32,
    proposed_y: i32,
    drafts: &[MonitorDraft],
    snap_threshold_px: i32,
) -> (i32, i32) {
    let (sx, sy, _, _) =
        snap_monitor_with_guides(idx, proposed_x, proposed_y, drafts, snap_threshold_px);
    (sx, sy)
}

pub fn detect_layout_issues(drafts: &[MonitorDraft]) -> (bool, bool) {
    if drafts.len() <= 1 {
        return (false, false);
    }
    let mut has_overlap = false;
    for i in 0..drafts.len() {
        for j in (i + 1)..drafts.len() {
            let a = &drafts[i];
            let b = &drafts[j];
            let ox = a.x < b.x + b.width as i32 && a.x + a.width as i32 > b.x;
            let oy = a.y < b.y + b.height as i32 && a.y + a.height as i32 > b.y;
            if ox && oy {
                has_overlap = true;
            }
        }
    }

    let mut visited = vec![false; drafts.len()];
    let mut stack = vec![0usize];
    visited[0] = true;
    while let Some(u) = stack.pop() {
        for v in 0..drafts.len() {
            if visited[v] {
                continue;
            }
            if rects_touch_or_overlap(&drafts[u], &drafts[v]) {
                visited[v] = true;
                stack.push(v);
            }
        }
    }
    let has_gap = visited.iter().any(|&v| !v);
    (has_overlap, has_gap)
}

fn rects_touch_or_overlap(a: &MonitorDraft, b: &MonitorDraft) -> bool {
    let ax1 = a.x;
    let ay1 = a.y;
    let ax2 = a.x + a.width as i32;
    let ay2 = a.y + a.height as i32;
    let bx1 = b.x;
    let by1 = b.y;
    let bx2 = b.x + b.width as i32;
    let by2 = b.y + b.height as i32;

    let horiz_touch = (ax2 == bx1 || bx2 == ax1) && (ay1 < by2 && ay2 > by1);
    let vert_touch = (ay2 == by1 || by2 == ay1) && (ax1 < bx2 && ax2 > bx1);
    let overlap = ax1 < bx2 && ax2 > bx1 && ay1 < by2 && ay2 > by1;
    horiz_touch || vert_touch || overlap
}

pub fn auto_align_monitors(drafts: &mut [MonitorDraft]) {
    if drafts.is_empty() {
        return;
    }
    let mut order: Vec<usize> = (0..drafts.len()).collect();
    order.sort_by_key(|&i| drafts[i].x);

    let max_h = drafts.iter().map(|d| d.height as i32).max().unwrap_or(1080);
    let mut cursor_x = 0i32;
    for idx in order {
        let h = drafts[idx].height as i32;
        drafts[idx].x = cursor_x;
        drafts[idx].y = (max_h - h) / 2;
        cursor_x += drafts[idx].width as i32;
    }

    if let Some(p) = drafts.iter().position(|d| d.is_primary) {
        let ox = drafts[p].x;
        let oy = drafts[p].y;
        for d in drafts.iter_mut() {
            d.x -= ox;
            d.y -= oy;
        }
    }
}

pub fn render_layout_canvas(
    ui: &mut egui::Ui,
    drafts: &mut [MonitorDraft],
    selected_idx: &mut usize,
) {
    let state_id = ui.make_persistent_id("monitor_layout_canvas_state_v2");
    let mut canvas_state = ui
        .ctx()
        .data_mut(|d| {
            d.get_temp::<(Option<usize>, (i32, i32), egui::Vec2, Option<i32>, Option<i32>)>(
                state_id,
            )
        })
        .unwrap_or((None, (0, 0), egui::Vec2::ZERO, None, None));

    let desired_size = egui::vec2(ui.available_width(), 295.0);
    let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    // Deep recessed studio stage background (borderless)
    painter.rect_filled(rect, 11.0, egui::Color32::from_rgb(12, 15, 22));

    if drafts.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No active monitors detected",
            egui::FontId::proportional(14.0),
            TEXT_MUTED,
        );
        return;
    }

    let mut min_x = drafts.iter().map(|d| d.x).min().unwrap_or(0) as f32;
    let mut min_y = drafts.iter().map(|d| d.y).min().unwrap_or(0) as f32;
    let mut max_x = drafts.iter().map(|d| d.x + d.width as i32).max().unwrap_or(1920) as f32;
    let mut max_y = drafts.iter().map(|d| d.y + d.height as i32).max().unwrap_or(1080) as f32;

    let pad_px = 680.0;
    min_x -= pad_px;
    min_y -= pad_px;
    max_x += pad_px;
    max_y += pad_px;

    let world_w = (max_x - min_x).max(1920.0);
    let world_h = (max_y - min_y).max(1080.0);
    let inner = rect.shrink2(egui::vec2(24.0, 28.0));
    let scale = (inner.width() / world_w).min(inner.height() / world_h);
    let world_cx = (min_x + max_x) * 0.5;
    let world_cy = (min_y + max_y) * 0.5;

    let to_screen = |wx: f32, wy: f32| -> egui::Pos2 {
        egui::pos2(
            inner.center().x + (wx - world_cx) * scale,
            inner.center().y + (wy - world_cy) * scale,
        )
    };

    // Subtle precision dot grid
    let grid_step = 28.0;
    let mut gx = rect.left() + 18.0;
    while gx < rect.right() - 10.0 {
        let mut gy = rect.top() + 18.0;
        while gy < rect.bottom() - 28.0 {
            painter.circle_filled(
                egui::pos2(gx, gy),
                1.0,
                egui::Color32::from_rgb(24, 30, 44),
            );
            gy += grid_step;
        }
        gx += grid_step;
    }

    let mon_rects: Vec<egui::Rect> = drafts
        .iter()
        .map(|d| {
            let tl = to_screen(d.x as f32, d.y as f32);
            let br = to_screen((d.x + d.width as i32) as f32, (d.y + d.height as i32) as f32);
            egui::Rect::from_min_max(tl, br)
        })
        .collect();

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(idx) = mon_rects.iter().rposition(|r| r.contains(pos)) {
                *selected_idx = idx;
                canvas_state = (
                    Some(idx),
                    (drafts[idx].x, drafts[idx].y),
                    egui::Vec2::ZERO,
                    None,
                    None,
                );
            }
        }
    } else if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(idx) = mon_rects.iter().rposition(|r| r.contains(pos)) {
                *selected_idx = idx;
            }
        }
    }

    if response.dragged() {
        if let Some(idx) = canvas_state.0 {
            canvas_state.2 += response.drag_delta();
            let raw_x = canvas_state.1 .0 + (canvas_state.2.x / scale).round() as i32;
            let raw_y = canvas_state.1 .1 + (canvas_state.2.y / scale).round() as i32;
            let snap_px = (18.0 / scale).round() as i32;
            let (sx, sy, gx, gy) =
                snap_monitor_with_guides(idx, raw_x, raw_y, drafts, snap_px.max(80));
            drafts[idx].x = sx;
            drafts[idx].y = sy;
            canvas_state.3 = gx;
            canvas_state.4 = gy;
        }
    }

    if response.drag_stopped() {
        canvas_state.0 = None;
        canvas_state.3 = None;
        canvas_state.4 = None;
    }

    let is_dragging_idx = canvas_state.0;
    let active_guide_x = canvas_state.3;
    let active_guide_y = canvas_state.4;
    ui.ctx().data_mut(|d| d.insert_temp(state_id, canvas_state));

    // Recompute rects after drag
    let mon_rects: Vec<egui::Rect> = drafts
        .iter()
        .map(|d| {
            let tl = to_screen(d.x as f32, d.y as f32);
            let br = to_screen((d.x + d.width as i32) as f32, (d.y + d.height as i32) as f32);
            egui::Rect::from_min_max(tl, br)
        })
        .collect();

    // Draw magnetic snap alignment guides while dragging
    if is_dragging_idx.is_some() {
        if let Some(gx) = active_guide_x {
            let sx = to_screen(gx as f32, 0.0).x;
            painter.add(egui::Shape::dashed_line(
                &[
                    egui::pos2(sx, rect.top() + 8.0),
                    egui::pos2(sx, rect.bottom() - 30.0),
                ],
                egui::Stroke::new(1.0, ACCENT_BLUE.linear_multiply(0.45)),
                5.0,
                4.0,
            ));
        }
        if let Some(gy) = active_guide_y {
            let sy = to_screen(0.0, gy as f32).y;
            painter.add(egui::Shape::dashed_line(
                &[
                    egui::pos2(rect.left() + 8.0, sy),
                    egui::pos2(rect.right() - 8.0, sy),
                ],
                egui::Stroke::new(1.0, ACCENT_BLUE.linear_multiply(0.45)),
                5.0,
                4.0,
            ));
        }
    }

    let (has_overlap, has_gap) = detect_layout_issues(drafts);

    let mut draw_order: Vec<usize> = (0..drafts.len()).collect();
    if *selected_idx < drafts.len() {
        draw_order.retain(|&i| i != *selected_idx);
        draw_order.push(*selected_idx);
    }

    for i in draw_order {
        let d = &drafts[i];
        let r = mon_rects[i];
        let is_sel = i == *selected_idx;

        // Soft drop shadow & selected glow
        if is_sel {
            painter.rect_filled(r.expand(3.0), 10.0, ACCENT_BLUE.linear_multiply(0.16));
        }

        // Sleek borderless tonal vertical gradient fill
        let inner_r = r.shrink(1.0);
        if is_sel {
            widgets::paint_vertical_gradient(
                &painter,
                inner_r,
                egui::Color32::from_rgb(31, 45, 70),
                egui::Color32::from_rgb(19, 25, 38),
            );
            let rim = if has_overlap {
                ACCENT_RED.linear_multiply(0.65)
            } else {
                ACCENT_BLUE.linear_multiply(0.55)
            };
            painter.rect_stroke(r, 7.0, egui::Stroke::new(1.2, rim), egui::StrokeKind::Inside);
        } else {
            widgets::paint_vertical_gradient(
                &painter,
                inner_r,
                egui::Color32::from_rgb(24, 30, 44),
                egui::Color32::from_rgb(17, 21, 31),
            );
        }

        // Minimalist monitor stand pedestal below the screen if space permits
        if r.width() > 50.0 {
            let stand_col = if is_sel {
                ACCENT_BLUE.linear_multiply(0.55)
            } else {
                egui::Color32::from_rgb(54, 64, 86)
            };
            let cx = r.center().x;
            painter.line_segment(
                [egui::pos2(cx, r.bottom()), egui::pos2(cx, r.bottom() + 6.0)],
                egui::Stroke::new(2.0, stand_col),
            );
            painter.line_segment(
                [
                    egui::pos2(cx - 12.0, r.bottom() + 6.5),
                    egui::pos2(cx + 12.0, r.bottom() + 6.5),
                ],
                egui::Stroke::new(2.0, stand_col),
            );
        }

        // Index pill badge
        let badge_pos = r.left_top() + egui::vec2(14.0, 14.0);
        painter.circle_filled(
            badge_pos,
            9.0,
            if is_sel {
                ACCENT_BLUE
            } else {
                egui::Color32::from_rgb(52, 62, 84)
            },
        );
        painter.text(
            badge_pos,
            egui::Align2::CENTER_CENTER,
            format!("{}", i + 1),
            semibold_font(11.0),
            if is_sel {
                egui::Color32::from_rgb(10, 15, 24)
            } else {
                TEXT_PRIMARY
            },
        );

        // Primary star badge
        if d.is_primary && r.width() > 60.0 {
            let star_rect = egui::Rect::from_center_size(
                r.right_top() + egui::vec2(-14.0, 14.0),
                egui::vec2(11.0, 11.0),
            );
            icons::paint_star_icon(&painter, star_rect, ACCENT_AMBER, true);
        }

        if r.width() > 75.0 && r.height() > 48.0 {
            painter.text(
                r.center() - egui::vec2(0.0, 7.0),
                egui::Align2::CENTER_CENTER,
                &d.friendly_name,
                semibold_font(13.0),
                TEXT_PRIMARY,
            );
            painter.text(
                r.center() + egui::vec2(0.0, 10.0),
                egui::Align2::CENTER_CENTER,
                format!("{}×{}  •  {} Hz", d.width, d.height, d.refresh_rate),
                egui::FontId::monospace(10.5),
                TEXT_SECONDARY,
            );
        }

        // Floating coordinate readout when dragging this monitor
        if is_dragging_idx == Some(i) {
            let coord_text = format!("X: {}  Y: {}", d.x, d.y);
            let pill_r = egui::Rect::from_center_size(
                egui::pos2(r.center().x, (r.top() - 14.0).max(rect.top() + 12.0)),
                egui::vec2(110.0, 18.0),
            );
            painter.rect_filled(pill_r, 6.0, egui::Color32::from_rgb(18, 26, 42));
            painter.text(
                pill_r.center(),
                egui::Align2::CENTER_CENTER,
                coord_text,
                egui::FontId::monospace(10.5),
                ACCENT_BLUE,
            );
        }
    }

    // Bottom status bar inside stage
    let (status_text, status_col) = if has_overlap {
        (
            "Overlap detected — drag monitors apart or click Auto-Align",
            ACCENT_RED,
        )
    } else if has_gap {
        (
            "Gap detected between displays — snap edges flush or click Auto-Align",
            ACCENT_AMBER,
        )
    } else {
        (
            "All edges aligned • Drag any monitor to rearrange screen boundaries",
            ACCENT_GREEN,
        )
    };

    let dot_c = rect.left_bottom() + egui::vec2(16.0, -14.0);
    painter.circle_filled(dot_c, 3.5, status_col);
    painter.text(
        dot_c + egui::vec2(9.0, 0.0),
        egui::Align2::LEFT_CENTER,
        status_text,
        egui::FontId::proportional(11.5),
        if has_overlap || has_gap {
            status_col
        } else {
            TEXT_SECONDARY
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Orientation;

    fn mk_draft(name: &str, x: i32, y: i32, w: u32, h: u32, primary: bool) -> MonitorDraft {
        MonitorDraft {
            device_name: name.into(),
            friendly_name: name.into(),
            x,
            y,
            width: w,
            height: h,
            refresh_rate: 60,
            orientation: Orientation::Landscape,
            is_primary: primary,
        }
    }

    #[test]
    fn magnetic_snap_aligns_edges_cleanly() {
        let drafts = vec![
            mk_draft("M1", 0, 0, 1920, 1080, true),
            mk_draft("M2", 1960, 25, 1920, 1080, false),
        ];
        let (sx, sy) = snap_monitor_position(1, 1960, 25, &drafts, 80);
        assert_eq!((sx, sy), (1920, 0));
    }

    #[test]
    fn auto_align_eliminates_gaps_and_overlaps() {
        let mut drafts = vec![
            mk_draft("M1", 0, 0, 2560, 1440, true),
            mk_draft("M2", 5000, 400, 1920, 1080, false),
            mk_draft("M3", -2500, -300, 1920, 1080, false),
        ];
        auto_align_monitors(&mut drafts);
        let (overlap, gap) = detect_layout_issues(&drafts);
        assert!(!overlap && !gap);
        assert_eq!((drafts[0].x, drafts[0].y), (0, 0));
    }
}
