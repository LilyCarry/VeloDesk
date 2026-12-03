use egui::{Color32, Context, CornerRadius, FontId, Frame, Margin, Stroke, TextStyle, Visuals};

/// UU Remote inspired Light Mode + Dark Session HUD palette.
pub const BG_CANVAS: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xF9);
pub const BG_CARD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const BG_CARD_SUBTLE: Color32 = Color32::from_rgb(0xF8, 0xFA, 0xFC);
pub const BORDER_LIGHT: Color32 = Color32::from_rgb(0xE2, 0xE8, 0xF0);

pub const UU_BLUE: Color32 = Color32::from_rgb(0x29, 0x79, 0xFF);
pub const UU_BLUE_HOVER: Color32 = Color32::from_rgb(0x1D, 0x64, 0xE0);
pub const UU_BLUE_SOFT: Color32 = Color32::from_rgb(0xE8, 0xF1, 0xFF);
pub const UU_BLUE_DARK: Color32 = Color32::from_rgb(0x15, 0x4B, 0xB8);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0x1A, 0x1D, 0x24);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x64, 0x74, 0x8B);

pub const STATUS_ONLINE: Color32 = Color32::from_rgb(0x10, 0xB9, 0x81);
pub const STATUS_AMBER: Color32 = Color32::from_rgb(0xF5, 0x9E, 0x0B);
pub const STATUS_DANGER: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);

/// Dark Charcoal Control HUD & Video Viewport colors.
pub const SESSION_BG: Color32 = Color32::from_rgb(0x0B, 0x0E, 0x14);
pub const HUD_BG: Color32 = Color32::from_rgb(0x1E, 0x20, 0x25);
pub const HUD_CARD: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x35);
pub const HUD_BORDER: Color32 = Color32::from_rgb(0x3A, 0x3F, 0x4B);
pub const HUD_TEXT: Color32 = Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const HUD_MUTED: Color32 = Color32::from_rgb(0x94, 0xA3, 0xB8);

pub fn apply_light_theme(ctx: &Context) {
    let mut visuals = Visuals::light();
    visuals.window_fill = BG_CARD;
    visuals.panel_fill = BG_CANVAS;
    visuals.faint_bg_color = BG_CARD_SUBTLE;
    visuals.extreme_bg_color = Color32::WHITE;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = UU_BLUE;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.hyperlink_color = UU_BLUE;

    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.weak_bg_fill = BG_CARD_SUBTLE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0xF1, 0xF5, 0xF9);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0xF1, 0xF5, 0xF9);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = UU_BLUE_SOFT;
    visuals.widgets.hovered.weak_bg_fill = UU_BLUE_SOFT;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, UU_BLUE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, UU_BLUE_DARK);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = UU_BLUE;
    visuals.widgets.active.weak_bg_fill = UU_BLUE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, UU_BLUE_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_LIGHT);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(20.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(14.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.5));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
    style.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
    ctx.set_style(style);
}

pub fn apply_session_dark_theme(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = HUD_BG;
    visuals.panel_fill = SESSION_BG;
    visuals.faint_bg_color = HUD_CARD;
    visuals.extreme_bg_color = Color32::from_rgb(0x11, 0x13, 0x18);
    visuals.override_text_color = Some(HUD_TEXT);
    visuals.selection.bg_fill = UU_BLUE;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

    visuals.widgets.noninteractive.bg_fill = HUD_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, HUD_BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, HUD_TEXT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = HUD_CARD;
    visuals.widgets.inactive.weak_bg_fill = HUD_CARD;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, HUD_BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, HUD_TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x36, 0x3B, 0x47);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x36, 0x3B, 0x47);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, UU_BLUE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = UU_BLUE;
    visuals.widgets.active.weak_bg_fill = UU_BLUE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, UU_BLUE_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0_f32, HUD_BORDER);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    ctx.set_style(style);
}

pub fn card_frame() -> Frame {
    Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_LIGHT))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn hud_bar_frame() -> Frame {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(0x1E, 0x20, 0x25, 242))
        .stroke(Stroke::new(1.0_f32, HUD_BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 6))
}

pub fn primary_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(UU_BLUE)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
}

pub fn danger_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(STATUS_DANGER)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
}

pub fn soft_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(label).color(UU_BLUE_DARK).strong())
        .fill(UU_BLUE_SOFT)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xBF, 0xDB, 0xFE)))
        .corner_radius(CornerRadius::same(8))
}
