use eframe::egui;

// ---------------------------------------------------------------------------
// Spacing Scale (Strict 4px / 8px grid; optical 2/6 only where noted)
// ---------------------------------------------------------------------------
pub const SPACE_OPT_2: f32 = 2.0;
pub const SPACE_1: f32 = 4.0;
pub const SPACE_OPT_6: f32 = 6.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;
pub const SPACE_6: f32 = 24.0;
pub const SPACE_8: f32 = 32.0;

// ---------------------------------------------------------------------------
// Corner Radii
// ---------------------------------------------------------------------------
pub const RADIUS_XS: f32 = 4.0;
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 10.0;
pub const RADIUS_XL: f32 = 12.0;
pub const RADIUS_2XL: f32 = 16.0;
pub const RADIUS_PILL: f32 = 99.0;

// ---------------------------------------------------------------------------
// Obsidian-Graphite Layered Surface Palette (Fluent 2 Dark Native)
// ---------------------------------------------------------------------------
pub const SURFACE_SHELL: egui::Color32 = egui::Color32::from_rgb(13, 15, 20);
pub const SURFACE_RECESSED: egui::Color32 = egui::Color32::from_rgb(14, 17, 23);
pub const SURFACE_CANVAS: egui::Color32 = egui::Color32::from_rgb(17, 20, 27);
pub const SURFACE_FOOTER_STRIP: egui::Color32 = egui::Color32::from_rgb(18, 22, 30);
pub const SURFACE_TELEMETRY: egui::Color32 = egui::Color32::from_rgb(20, 24, 33);
pub const SURFACE_CARD: egui::Color32 = egui::Color32::from_rgb(23, 27, 36);
pub const SURFACE_CARD_HOVER: egui::Color32 = egui::Color32::from_rgb(29, 34, 46);
pub const SURFACE_OVERLAY: egui::Color32 = egui::Color32::from_rgb(28, 33, 45);
pub const SURFACE_CONTROL: egui::Color32 = egui::Color32::from_rgb(32, 38, 51);
pub const SURFACE_CONTROL_HOVER: egui::Color32 = egui::Color32::from_rgb(41, 48, 64);
pub const SURFACE_CONTROL_ACTIVE: egui::Color32 = egui::Color32::from_rgb(49, 58, 77);
pub const SURFACE_CONTROL_DISABLED: egui::Color32 = egui::Color32::from_rgb(24, 28, 38);

pub const SCRIM_MODAL: egui::Color32 = egui::Color32::from_rgba_premultiplied(4, 5, 8, 170);
pub const TONAL_RIM_OVERLAY: egui::Color32 = egui::Color32::from_rgba_premultiplied(10, 12, 13, 18);
pub const CLOSE_HOVER: egui::Color32 = egui::Color32::from_rgba_premultiplied(196, 55, 56, 215);

// ---------------------------------------------------------------------------
// Text & Semantic Accents
// ---------------------------------------------------------------------------
pub const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(240, 244, 250);
pub const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(156, 168, 188);
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(112, 125, 148);
pub const TEXT_DISABLED: egui::Color32 = egui::Color32::from_rgb(76, 86, 104);
pub const TEXT_ON_ACCENT: egui::Color32 = egui::Color32::from_rgb(11, 14, 20);

pub const ACCENT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(76, 194, 255);
pub const ACCENT_AMBER: egui::Color32 = egui::Color32::from_rgb(245, 166, 35);
pub const ACCENT_GREEN: egui::Color32 = egui::Color32::from_rgb(62, 207, 142);
pub const ACCENT_RED: egui::Color32 = egui::Color32::from_rgb(248, 113, 113);
pub const ACCENT_INDIGO: egui::Color32 = egui::Color32::from_rgb(129, 140, 248);

pub const PROFILE_SWATCHES: [[u8; 3]; 6] = [
    [76, 194, 255],  // Sky
    [245, 166, 35],  // Amber
    [62, 207, 142],  // Emerald
    [178, 130, 255], // Violet
    [251, 113, 133], // Rose
    [129, 140, 248], // Indigo
];

/// Returns high-contrast foreground ink (`TEXT_ON_ACCENT` or `TEXT_PRIMARY`) for any fill color.
pub fn ink_on_fill(bg: egui::Color32) -> egui::Color32 {
    let luma = 0.299 * (bg.r() as f32) + 0.587 * (bg.g() as f32) + 0.114 * (bg.b() as f32);
    if luma > 135.0 {
        TEXT_ON_ACCENT
    } else {
        TEXT_PRIMARY
    }
}

// ---------------------------------------------------------------------------
// 6-Step Semantic Typography Ramp
// ---------------------------------------------------------------------------
pub fn font_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

pub fn font_hero_mono() -> egui::FontId {
    egui::FontId::monospace(28.0)
}

pub fn font_page_title() -> egui::FontId {
    font_semibold(20.0)
}

pub fn font_card_title() -> egui::FontId {
    font_semibold(15.0)
}

pub fn font_body() -> egui::FontId {
    egui::FontId::proportional(13.0)
}

pub fn font_label() -> egui::FontId {
    font_semibold(13.0)
}

pub fn font_caption() -> egui::FontId {
    egui::FontId::proportional(12.0)
}

pub fn font_micro() -> egui::FontId {
    font_semibold(11.0)
}

pub fn font_mono_sm() -> egui::FontId {
    egui::FontId::monospace(11.0)
}

pub fn font_mono_md() -> egui::FontId {
    egui::FontId::monospace(12.0)
}

// ---------------------------------------------------------------------------
// Layout & Breakpoint Helpers
// ---------------------------------------------------------------------------
pub const BREAKPOINT_COMPACT: f32 = 1120.0;
pub const CONTENT_MAX_WIDTH: f32 = 1200.0;

pub fn is_compact(ctx: &egui::Context) -> bool {
    ctx.screen_rect().width() < BREAKPOINT_COMPACT
}

pub fn grid_gutter(ctx: &egui::Context) -> f32 {
    if is_compact(ctx) {
        SPACE_3
    } else {
        SPACE_4
    }
}
