use eframe::egui;

pub fn paint_logo(painter: &egui::Painter, rect: egui::Rect) {
    let c = rect.center();
    let s = rect.width().min(rect.height());

    // Rounded glass badge background
    painter.rect_filled(rect, 9.0, egui::Color32::from_rgb(22, 30, 46));
    painter.rect_stroke(
        rect,
        9.0,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(56, 189, 248).linear_multiply(0.5)),
        egui::StrokeKind::Inside,
    );

    // Horizon sun glow inside mini screen
    let sun_c = egui::pos2(c.x, c.y - s * 0.04);
    painter.circle_filled(
        sun_c,
        s * 0.24,
        egui::Color32::from_rgba_unmultiplied(245, 158, 11, 45),
    );
    painter.circle_filled(sun_c, s * 0.14, egui::Color32::from_rgb(245, 158, 11));

    // Mini monitor frame
    let mon = egui::Rect::from_center_size(
        egui::pos2(c.x, c.y - s * 0.06),
        egui::vec2(s * 0.62, s * 0.44),
    );
    painter.rect_stroke(
        mon,
        3.0,
        egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(56, 189, 248)),
        egui::StrokeKind::Inside,
    );
    // Stand neck & base
    painter.line_segment(
        [
            egui::pos2(c.x, mon.bottom()),
            egui::pos2(c.x, mon.bottom() + s * 0.11),
        ],
        egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
    painter.line_segment(
        [
            egui::pos2(c.x - s * 0.18, mon.bottom() + s * 0.12),
            egui::pos2(c.x + s * 0.18, mon.bottom() + s * 0.12),
        ],
        egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(148, 163, 184)),
    );
}

pub fn paint_display_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let screen = egui::Rect::from_center_size(
        egui::pos2(c.x, c.y - s * 0.10),
        egui::vec2(s * 0.80, s * 0.56),
    );
    painter.rect_stroke(screen, 2.5, egui::Stroke::new(1.6_f32, color), egui::StrokeKind::Inside);
    painter.line_segment(
        [
            egui::pos2(c.x, screen.bottom()),
            egui::pos2(c.x, screen.bottom() + s * 0.14),
        ],
        egui::Stroke::new(1.6_f32, color),
    );
    painter.line_segment(
        [
            egui::pos2(c.x - s * 0.24, screen.bottom() + s * 0.15),
            egui::pos2(c.x + s * 0.24, screen.bottom() + s * 0.15),
        ],
        egui::Stroke::new(1.6_f32, color),
    );
}

pub fn paint_sun_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    painter.circle_stroke(c, r * 0.38, egui::Stroke::new(1.6_f32, color));
    for i in 0..8 {
        let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
        let p0 = c + egui::vec2(ang.cos(), ang.sin()) * (r * 0.58);
        let p1 = c + egui::vec2(ang.cos(), ang.sin()) * (r * 0.84);
        painter.line_segment([p0, p1], egui::Stroke::new(1.5_f32, color));
    }
}

pub fn paint_palette_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.34;
    let d = r * 0.45;
    let c1 = c + egui::vec2(0.0, -d * 0.85);
    let c2 = c + egui::vec2(-d * 0.85, d * 0.55);
    let c3 = c + egui::vec2(d * 0.85, d * 0.55);
    painter.circle_stroke(c1, r * 0.72, egui::Stroke::new(1.5_f32, color));
    painter.circle_stroke(c2, r * 0.72, egui::Stroke::new(1.5_f32, color));
    painter.circle_stroke(c3, r * 0.72, egui::Stroke::new(1.5_f32, color));
}

pub fn paint_layers_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let w = rect.width() * 0.40;
    let h = rect.height() * 0.18;
    let stroke = egui::Stroke::new(1.5_f32, color);

    // Top diamond
    let top = vec![
        egui::pos2(c.x, c.y - h * 1.9),
        egui::pos2(c.x + w, c.y - h * 0.7),
        egui::pos2(c.x, c.y + h * 0.5),
        egui::pos2(c.x - w, c.y - h * 0.7),
    ];
    painter.add(egui::Shape::closed_line(top, stroke));

    // Middle chevron
    painter.line_segment(
        [
            egui::pos2(c.x - w, c.y + h * 0.35),
            egui::pos2(c.x, c.y + h * 1.35),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(c.x, c.y + h * 1.35),
            egui::pos2(c.x + w, c.y + h * 0.35),
        ],
        stroke,
    );

    // Bottom chevron
    painter.line_segment(
        [
            egui::pos2(c.x - w, c.y + h * 1.25),
            egui::pos2(c.x, c.y + h * 2.25),
        ],
        stroke,
    );
    painter.line_segment(
        [
            egui::pos2(c.x, c.y + h * 2.25),
            egui::pos2(c.x + w, c.y + h * 1.25),
        ],
        stroke,
    );
}

pub fn paint_settings_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = egui::Stroke::new(1.5_f32, color);
    for (i, knob_x) in [-0.15f32, 0.18, -0.05].iter().enumerate() {
        let y = c.y + (i as f32 - 1.0) * s * 0.25;
        let x0 = c.x - s * 0.36;
        let x1 = c.x + s * 0.36;
        let kx = c.x + knob_x * s;
        let kr = s * 0.095;
        painter.line_segment([egui::pos2(x0, y), egui::pos2(kx - kr, y)], stroke);
        painter.line_segment([egui::pos2(kx + kr, y), egui::pos2(x1, y)], stroke);
        painter.circle_stroke(egui::pos2(kx, y), kr, stroke);
    }
}

pub fn paint_refresh_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.36;
    let stroke = egui::Stroke::new(1.6_f32, color);
    let steps = 16;
    let start = -0.35f32;
    let end = std::f32::consts::TAU * 0.78;
    let pts: Vec<egui::Pos2> = (0..=steps)
        .map(|i| {
            let a = start + (end - start) * (i as f32 / steps as f32);
            c + egui::vec2(a.cos(), a.sin()) * r
        })
        .collect();
    painter.add(egui::Shape::line(pts.clone(), stroke));
    if let Some(&tip) = pts.first() {
        painter.line_segment([tip, tip + egui::vec2(-3.5, -2.5)], stroke);
        painter.line_segment([tip, tip + egui::vec2(-2.5, 3.5)], stroke);
    }
}

pub fn paint_star_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: egui::Color32,
    filled: bool,
) {
    let c = rect.center();
    let outer = rect.width().min(rect.height()) * 0.45;
    let inner = outer * 0.44;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::PI / 5.0);
        let r = if i % 2 == 0 { outer } else { inner };
        pts.push(c + egui::vec2(ang.cos(), ang.sin()) * r);
    }
    if filled {
        painter.add(egui::Shape::convex_polygon(
            pts,
            color,
            egui::Stroke::NONE,
        ));
    } else {
        painter.add(egui::Shape::closed_line(
            pts,
            egui::Stroke::new(1.3_f32, color),
        ));
    }
}

pub fn paint_search_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.28;
    let lens = c - egui::vec2(r * 0.35, r * 0.35);
    painter.circle_stroke(lens, r, egui::Stroke::new(1.5_f32, color));
    let h0 = lens + egui::vec2(r * 0.72, r * 0.72);
    let h1 = lens + egui::vec2(r * 1.55, r * 1.55);
    painter.line_segment([h0, h1], egui::Stroke::new(1.7_f32, color));
}

pub fn paint_play_stop_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: egui::Color32,
    playing: bool,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.34;
    if playing {
        let box_r = egui::Rect::from_center_size(c, egui::vec2(r * 1.5, r * 1.5));
        painter.rect_filled(box_r, 1.5, color);
    } else {
        let pts = vec![
            egui::pos2(c.x - r * 0.65, c.y - r * 0.9),
            egui::pos2(c.x + r * 0.95, c.y),
            egui::pos2(c.x - r * 0.65, c.y + r * 0.9),
        ];
        painter.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    }
}

pub fn paint_identify_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let r = egui::Rect::from_center_size(c, egui::vec2(s * 0.72, s * 0.56));
    painter.rect_stroke(r, 2.5, egui::Stroke::new(1.5_f32, color), egui::StrokeKind::Inside);
    painter.text(
        c,
        egui::Align2::CENTER_CENTER,
        "#",
        egui::FontId::proportional(s * 0.42),
        color,
    );
}

pub fn paint_align_icon(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = egui::Stroke::new(1.5_f32, color);
    let left = egui::Rect::from_center_size(
        egui::pos2(c.x - s * 0.20, c.y),
        egui::vec2(s * 0.32, s * 0.44),
    );
    let right = egui::Rect::from_center_size(
        egui::pos2(c.x + s * 0.20, c.y),
        egui::vec2(s * 0.32, s * 0.34),
    );
    painter.rect_stroke(left, 2.0, stroke, egui::StrokeKind::Inside);
    painter.rect_stroke(right, 2.0, stroke, egui::StrokeKind::Inside);
}

pub fn paint_win_minimize(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let hw = rect.width() * 0.28;
    painter.line_segment(
        [egui::pos2(c.x - hw, c.y + 0.5), egui::pos2(c.x + hw, c.y + 0.5)],
        egui::Stroke::new(1.3_f32, color),
    );
}

pub fn paint_win_maximize(
    painter: &egui::Painter,
    rect: egui::Rect,
    color: egui::Color32,
    maximized: bool,
) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.46;
    let stroke = egui::Stroke::new(1.2_f32, color);
    if maximized {
        let back = egui::Rect::from_center_size(
            c + egui::vec2(1.5, -1.5),
            egui::vec2(s * 0.85, s * 0.85),
        );
        let front = egui::Rect::from_center_size(
            c + egui::vec2(-1.2, 1.2),
            egui::vec2(s * 0.85, s * 0.85),
        );
        painter.line_segment([back.left_top(), back.right_top()], stroke);
        painter.line_segment([back.right_top(), back.right_bottom()], stroke);
        painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Inside);
    } else {
        let box_r = egui::Rect::from_center_size(c, egui::vec2(s, s));
        painter.rect_stroke(box_r, 1.0, stroke, egui::StrokeKind::Inside);
    }
}

pub fn paint_win_close(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.25;
    let stroke = egui::Stroke::new(1.35_f32, color);
    painter.line_segment([egui::pos2(c.x - r, c.y - r), egui::pos2(c.x + r, c.y + r)], stroke);
    painter.line_segment([egui::pos2(c.x + r, c.y - r), egui::pos2(c.x - r, c.y + r)], stroke);
}
