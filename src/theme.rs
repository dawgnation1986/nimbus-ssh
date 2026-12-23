use eframe::egui::{self, Color32, FontFamily, FontId, Margin, Stroke, Vec2};
use std::sync::Arc;

pub const BG_APP: Color32 = Color32::from_rgb(244, 245, 246);
pub const BG_CARD: Color32 = Color32::from_rgb(255, 255, 255);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(255, 255, 255);
pub const BG_MUTED: Color32 = Color32::from_rgb(247, 248, 249);
pub const BG_MUTED_2: Color32 = Color32::from_rgb(238, 240, 242);
pub const BLUE_SOFT: Color32 = Color32::from_rgb(236, 242, 248);
pub const BLUE_SOFT_2: Color32 = Color32::from_rgb(245, 248, 251);
pub const BLUE_TINT: Color32 = Color32::from_rgb(213, 227, 241);
pub const BORDER: Color32 = Color32::from_rgb(228, 231, 234);
pub const BORDER_STRONG: Color32 = Color32::from_rgb(203, 208, 214);
pub const TEXT: Color32 = Color32::from_rgb(24, 28, 33);
pub const TEXT_2: Color32 = Color32::from_rgb(74, 82, 92);
pub const TEXT_3: Color32 = Color32::from_rgb(108, 117, 127);
pub const TEXT_4: Color32 = Color32::from_rgb(150, 158, 167);
pub const BLUE: Color32 = Color32::from_rgb(31, 95, 173);
pub const BLUE_DARK: Color32 = Color32::from_rgb(22, 73, 138);
pub const BLUE_LIGHT: Color32 = Color32::from_rgb(91, 134, 184);
pub const BLUE_PALE: Color32 = Color32::from_rgb(160, 188, 218);
pub const SKY: Color32 = Color32::from_rgb(47, 104, 138);
pub const INDIGO: Color32 = Color32::from_rgb(72, 81, 112);
pub const GREEN: Color32 = Color32::from_rgb(46, 125, 91);
pub const GREEN_DARK: Color32 = Color32::from_rgb(39, 105, 77);
pub const GREEN_BG: Color32 = Color32::from_rgb(235, 243, 239);
pub const AMBER: Color32 = Color32::from_rgb(180, 124, 31);
pub const AMBER_DARK: Color32 = Color32::from_rgb(138, 93, 22);
pub const AMBER_BG: Color32 = Color32::from_rgb(248, 242, 230);
pub const RED: Color32 = Color32::from_rgb(181, 71, 61);
pub const RED_DARK: Color32 = Color32::from_rgb(148, 51, 43);
pub const RED_BG: Color32 = Color32::from_rgb(249, 236, 234);
pub const VIOLET: Color32 = Color32::from_rgb(98, 85, 116);

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("medium")))
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("bold")))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn font_mono_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(Arc::from("mono_bold")))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "sc_regular".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansSC-Regular.otf"))),
    );
    fonts.font_data.insert(
        "sc_medium".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansSC-Medium.otf"))),
    );
    fonts.font_data.insert(
        "sc_bold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansSC-Bold.otf"))),
    );
    fonts.font_data.insert(
        "phosphor".into(),
        Arc::new(egui_phosphor::Variant::Regular.font_data()),
    );
    fonts.font_data.insert(
        "jetbrains".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "jetbrains_bold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf"))),
    );
    fonts.font_data.insert(
        "jetbrains_italic".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Italic.ttf"))),
    );
    fonts.font_data.insert(
        "jetbrains_bold_italic".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-BoldItalic.ttf"))),
    );

    fonts.families.insert(
        FontFamily::Proportional,
        vec!["sc_regular".into(), "phosphor".into(), "sc_medium".into(), "sc_bold".into()],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from("medium")),
        vec!["sc_medium".into(), "phosphor".into(), "sc_regular".into(), "sc_bold".into()],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from("bold")),
        vec!["sc_bold".into(), "phosphor".into(), "sc_medium".into(), "sc_regular".into()],
    );
    fonts.families.insert(
        FontFamily::Monospace,
        vec!["jetbrains".into(), "sc_regular".into(), "phosphor".into()],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from("mono_bold")),
        vec!["jetbrains_bold".into(), "jetbrains".into(), "sc_medium".into()],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from("mono_italic")),
        vec!["jetbrains_italic".into(), "jetbrains".into(), "sc_regular".into()],
    );
    fonts.families.insert(
        FontFamily::Name(Arc::from("mono_bold_italic")),
        vec!["jetbrains_bold_italic".into(), "jetbrains_bold".into(), "jetbrains".into(), "sc_regular".into()],
    );

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.panel_fill = BG_APP;
    style.visuals.window_fill = BG_CARD;
    style.visuals.extreme_bg_color = Color32::WHITE;
    style.visuals.faint_bg_color = BG_MUTED;
    style.visuals.code_bg_color = BG_MUTED;
    style.visuals.window_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.window_corner_radius = egui::CornerRadius::same(6);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(4);
    // 扁平风格：不使用投影，仅依靠 1px 边框与层级背景区分区域
    style.visuals.popup_shadow = egui::Shadow::NONE;
    style.visuals.window_shadow = egui::Shadow::NONE;
    style.visuals.selection.bg_fill = BLUE_TINT;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, BLUE);
    style.visuals.hyperlink_color = BLUE;
    style.visuals.widgets.noninteractive.bg_fill = BG_CARD;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(4);
    style.visuals.widgets.inactive.bg_fill = BG_CARD;
    style.visuals.widgets.inactive.weak_bg_fill = BG_CARD;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_2);
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(4);
    style.visuals.widgets.hovered.bg_fill = BG_MUTED;
    style.visuals.widgets.hovered.weak_bg_fill = BG_MUTED;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(4);
    style.visuals.widgets.active.bg_fill = BLUE_SOFT;
    style.visuals.widgets.active.weak_bg_fill = BLUE_SOFT;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, BLUE);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, BLUE_DARK);
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(4);
    style.visuals.widgets.open.bg_fill = BLUE_SOFT;
    style.visuals.widgets.open.weak_bg_fill = BLUE_SOFT;
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);

    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.interact_size = Vec2::new(34.0, 34.0);
    style.spacing.window_margin = Margin::same(0);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.indent = 18.0;
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.floating_width = 5.0;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    style.spacing.scroll.foreground_color = false;

    style.text_styles.insert(egui::TextStyle::Body, font_regular(13.5));
    style.text_styles.insert(egui::TextStyle::Button, font_medium(13.0));
    style.text_styles.insert(egui::TextStyle::Small, font_regular(12.0));
    style.text_styles.insert(egui::TextStyle::Monospace, font_mono(13.0));
    style.text_styles.insert(
        egui::TextStyle::Heading,
        font_bold(20.0),
    );

    ctx.set_style(style);
}

pub fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}