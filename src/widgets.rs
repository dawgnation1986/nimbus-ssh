use crate::theme::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Label, Margin, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2,
};
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

pub fn card(padding: i8) -> egui::Frame {
    egui::Frame {
        inner_margin: Margin::same(padding),
        outer_margin: Margin::ZERO,
        fill: BG_CARD,
        stroke: Stroke::new(1.0_f32, BORDER),
        corner_radius: CornerRadius::same(6),
        shadow: egui::epaint::Shadow::NONE,
    }
}

pub fn flat_card(padding: i8) -> egui::Frame {
    egui::Frame {
        inner_margin: Margin::same(padding),
        outer_margin: Margin::ZERO,
        fill: BG_CARD,
        stroke: Stroke::new(1.0_f32, BORDER),
        corner_radius: CornerRadius::same(6),
        shadow: egui::epaint::Shadow::NONE,
    }
}

pub fn text(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(s.into()).font(font_regular(size)).color(color)).wrap_mode(egui::TextWrapMode::Extend))
}

pub fn text_medium(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(s.into()).font(font_medium(size)).color(color)).wrap_mode(egui::TextWrapMode::Extend))
}

pub fn text_bold(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(s.into()).font(font_bold(size)).color(color)).wrap_mode(egui::TextWrapMode::Extend))
}

pub fn text_wrap(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(s.into()).font(font_regular(size)).color(color)).wrap())
}

pub fn text_mono(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(s.into()).font(font_mono(size)).color(color)).wrap_mode(egui::TextWrapMode::Extend))
}

pub fn tip(response: &Response, text: &str) {
    let text = text.to_string();
    response.clone().on_hover_ui(|ui| {
        ui.set_max_width(280.0);
        ui.add(
            Label::new(RichText::new(text).font(font_regular(12.0)).color(TEXT)).wrap(),
        );
    });
}

pub fn icon_widget(ui: &mut Ui, glyph: &str, size: f32, color: Color32) -> Response {
    ui.add(Label::new(RichText::new(glyph).font(font_regular(size)).color(color)).wrap_mode(egui::TextWrapMode::Extend))
}

pub fn icon_tile(ui: &mut Ui, glyph: &str, size: f32, fg: Color32, bg: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(4), bg, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, glyph, font_regular(size * 0.52), fg);
    response
}

#[derive(Copy, Clone, PartialEq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Soft,
    Ghost,
    Danger,
    DangerSolid,
}

#[derive(Copy, Clone, PartialEq)]
pub enum BtnSize {
    Sm,
    Md,
    Lg,
}

impl BtnSize {
    pub fn height(self) -> f32 {
        match self {
            BtnSize::Sm => 28.0,
            BtnSize::Md => 34.0,
            BtnSize::Lg => 38.0,
        }
    }
    pub fn font_size(self) -> f32 {
        match self {
            BtnSize::Sm => 12.0,
            BtnSize::Md => 13.0,
            BtnSize::Lg => 13.5,
        }
    }
    pub fn icon_size(self) -> f32 {
        match self {
            BtnSize::Sm => 13.5,
            BtnSize::Md => 15.0,
            BtnSize::Lg => 16.0,
        }
    }
    pub fn pad_x(self) -> f32 {
        match self {
            BtnSize::Sm => 10.0,
            BtnSize::Md => 12.0,
            BtnSize::Lg => 16.0,
        }
    }
}

fn measure_btn(ui: &Ui, label: &str, icon: Option<&str>, size: BtnSize) -> f32 {
    let font = font_medium(size.font_size());
    let text_w = if label.is_empty() {
        0.0
    } else {
        ui.fonts(|f| f.layout_no_wrap(label.to_string(), font, TEXT).size().x)
    };
    let icon_w = if icon.is_some() { size.icon_size() + if label.is_empty() { 0.0 } else { 5.0 } } else { 0.0 };
    text_w + icon_w + size.pad_x() * 2.0
}

pub fn btn(ui: &mut Ui, label: &str, icon: Option<&str>, kind: BtnKind, size: BtnSize, enabled: bool) -> Response {
    let width = measure_btn(ui, label, icon, size);
    btn_sized(ui, label, icon, kind, size, enabled, width)
}

pub fn btn_sized(
    ui: &mut Ui,
    label: &str,
    icon: Option<&str>,
    kind: BtnKind,
    size: BtnSize,
    enabled: bool,
    width: f32,
) -> Response {
    let h = size.height();
    let w = width.max(h);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, h), sense);
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();

    let (mut bg, mut fg, mut stroke_col) = match kind {
        BtnKind::Primary => (BLUE, Color32::WHITE, Color32::TRANSPARENT),
        BtnKind::Secondary => (Color32::WHITE, TEXT, BORDER),
        BtnKind::Soft => (BLUE_SOFT, BLUE_DARK, BLUE_TINT),
        BtnKind::Ghost => (Color32::TRANSPARENT, TEXT_2, Color32::TRANSPARENT),
        BtnKind::Danger => (Color32::WHITE, RED_DARK, alpha(RED, 90)),
        BtnKind::DangerSolid => (RED, Color32::WHITE, Color32::TRANSPARENT),
    };
    // 扁平按钮的短促悬停过渡（约 100ms）
    let hover_t = if enabled {
        ui.ctx().animate_bool_with_time(response.id.with("btn_hover"), hovered && !pressed, 0.10)
    } else {
        0.0
    };
    if hover_t > 0.0 {
        let (hbg, hfg, hstroke) = match kind {
            BtnKind::Primary | BtnKind::DangerSolid => (BLUE_DARK, Color32::WHITE, Color32::TRANSPARENT),
            BtnKind::Secondary => (BG_MUTED, TEXT, BORDER_STRONG),
            BtnKind::Soft => (BLUE_TINT, BLUE_DARK, BLUE_LIGHT),
            BtnKind::Ghost => (BG_MUTED, TEXT, Color32::TRANSPARENT),
            BtnKind::Danger => (RED_BG, RED_DARK, alpha(RED, 150)),
        };
        bg = lerp_color(bg, hbg, hover_t);
        fg = lerp_color(fg, hfg, hover_t);
        stroke_col = lerp_color(stroke_col, hstroke, hover_t);
    }
    if pressed {
        match kind {
            BtnKind::Primary => bg = Color32::from_rgb(18, 60, 114),
            BtnKind::Secondary | BtnKind::Ghost => bg = BG_MUTED_2,
            BtnKind::Soft => bg = BLUE_TINT,
            BtnKind::Danger => bg = RED_BG,
            BtnKind::DangerSolid => bg = RED_DARK,
        }
    }
    if !enabled {
        bg = match kind {
            BtnKind::Primary | BtnKind::DangerSolid => lerp_color(BLUE, Color32::WHITE, 0.55),
            BtnKind::Secondary | BtnKind::Danger => BG_MUTED,
            BtnKind::Soft => BLUE_SOFT,
            BtnKind::Ghost => Color32::TRANSPARENT,
        };
        fg = match kind {
            BtnKind::Primary | BtnKind::DangerSolid => Color32::from_rgb(244, 246, 248),
            _ => TEXT_4,
        };
        stroke_col = if kind == BtnKind::Secondary || kind == BtnKind::Danger { BORDER } else { Color32::TRANSPARENT };
    }

    let p = ui.painter();
    let corner = CornerRadius::same(4);
    if bg != Color32::TRANSPARENT || stroke_col != Color32::TRANSPARENT {
        p.rect(rect, corner, bg, Stroke::new(1.0_f32, stroke_col), StrokeKind::Inside);
    }

    let font = font_medium(size.font_size());
    let text_w = if label.is_empty() {
        0.0
    } else {
        ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), fg).size().x)
    };
    let icon_w = if icon.is_some() { size.icon_size() + if label.is_empty() { 0.0 } else { 5.0 } } else { 0.0 };
    let total = text_w + icon_w;
    let mut x = rect.center().x - total * 0.5;
    let cy = rect.center().y - if pressed { 0.5 } else { 0.0 };
    if let Some(ic) = icon {
        p.text(Pos2::new(x + size.icon_size() * 0.5, cy), Align2::CENTER_CENTER, ic, font_regular(size.icon_size()), fg);
        x += size.icon_size() + 5.0;
    }
    if !label.is_empty() {
        p.text(Pos2::new(x, cy), Align2::LEFT_CENTER, label, font, fg);
    }
    response
}

pub fn icon_btn(ui: &mut Ui, glyph: &str, tooltip: Option<&str>) -> Response {
    icon_btn_colored(ui, glyph, TEXT_3, BG_MUTED, tooltip)
}

pub fn icon_btn_colored(ui: &mut Ui, glyph: &str, color: Color32, hover_bg: Color32, tooltip: Option<&str>) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let t = ui.ctx().animate_bool_with_time(response.id.with("icon_hover"), hovered, 0.10);
    if t > 0.01 {
        ui.painter().rect_filled(rect, CornerRadius::same(4), alpha(hover_bg, (t * 255.0) as u8));
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        font_regular(16.0),
        lerp_color(color, TEXT, t),
    );
    if let Some(t) = tooltip {
        tip(&response, t);
    }
    response
}

pub fn badge(ui: &mut Ui, label: &str, fg: Color32, bg: Color32) -> Response {
    let font = font_medium(10.8);
    let text_w = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), fg).size().x);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(text_w + 12.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(3), bg, Stroke::new(1.0_f32, alpha(fg, 38)), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    response
}

pub fn dot(ui: &mut Ui, color: Color32, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size + 2.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), size * 0.5, color);
    response
}

pub fn chip(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let font = if selected { font_medium(12.8) } else { font_regular(12.8) };
    let text_w = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), TEXT).size().x);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(text_w + 18.0, 32.0), Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let sel_t = ui.ctx().animate_bool_with_time(response.id.with("chip_sel"), selected, 0.14);
    let hov_t = ui.ctx().animate_bool_with_time(response.id.with("chip_hov"), response.hovered() && !selected, 0.10);
    let fg = lerp_color(lerp_color(TEXT_3, TEXT, hov_t), TEXT, sel_t);
    let p = ui.painter();
    p.text(Pos2::new(rect.center().x, rect.center().y - 1.0), Align2::CENTER_CENTER, label, font, fg);
    // 底部细线作为选中指示，不使用胶囊按钮
    let line_w = (rect.width() - 18.0) * sel_t;
    if line_w > 0.5 {
        let x0 = rect.center().x - line_w * 0.5;
        let y = rect.bottom() - 1.5;
        p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + line_w, y)], Stroke::new(2.0_f32, BLUE));
    }
    response
}

pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.12);
    let track = lerp_color(BORDER_STRONG, BLUE, t);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), track);
    let cx = rect.left() + 10.0 + (rect.width() - 20.0) * t;
    p.circle_filled(Pos2::new(cx, rect.center().y), 7.0, Color32::WHITE);
    response
}

pub fn input(
    ui: &mut Ui,
    id_salt: impl Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    height: f32,
    icon: Option<&str>,
) -> Response {
    let id = ui.make_persistent_id(("nimbus_input", id_salt));
    let w = width.max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    let hovered = ui.rect_contains_pointer(rect);
    let stroke = if focused {
        Stroke::new(1.5_f32, BLUE)
    } else if hovered {
        Stroke::new(1.0_f32, BORDER_STRONG)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    let mut left_pad = 11.0;
    let mut right_pad = 10.0;
    {
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(4), Color32::WHITE, stroke, StrokeKind::Inside);
        if let Some(ic) = icon {
            p.text(
                Pos2::new(rect.left() + 19.0, rect.center().y),
                Align2::CENTER_CENTER,
                ic,
                font_regular(15.0),
                if focused { BLUE } else { TEXT_4 },
            );
            left_pad = 32.0;
        }
    }
    let _ = &mut right_pad;
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + left_pad, rect.top() + 1.0),
        Pos2::new(rect.right() - right_pad, rect.bottom() - 1.0),
    );
    let hint_text = RichText::new(hint).font(font_regular(13.0)).color(TEXT_4);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id.with("child"))
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.add_sized(
        [inner.width(), inner.height()],
        TextEdit::singleline(value)
            .id(id)
            .frame(false)
            .margin(Margin::symmetric(0, 0))
            .font(font_regular(13.0))
            .text_color(TEXT)
            .hint_text(hint_text)
            .vertical_align(egui::Align::Center)
            .desired_width(f32::INFINITY),
    )
}

pub fn password_input(
    ui: &mut Ui,
    id_salt: impl Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    height: f32,
    show: &mut bool,
    icon: Option<&str>,
) -> Response {
    let id = ui.make_persistent_id(("nimbus_pwd", id_salt));
    let visible_id = id.with("eye");
    let w = width.max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    let hovered = ui.rect_contains_pointer(rect);
    let stroke = if focused {
        Stroke::new(1.5_f32, BLUE)
    } else if hovered {
        Stroke::new(1.0_f32, BORDER_STRONG)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    let mut left_pad = 11.0;
    {
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(4), Color32::WHITE, stroke, StrokeKind::Inside);
        if let Some(ic) = icon {
            p.text(
                Pos2::new(rect.left() + 19.0, rect.center().y),
                Align2::CENTER_CENTER,
                ic,
                font_regular(15.0),
                if focused { BLUE } else { TEXT_4 },
            );
            left_pad = 32.0;
        }
    }
    let eye_rect = Rect::from_min_max(
        Pos2::new(rect.right() - 34.0, rect.top() + 3.0),
        Pos2::new(rect.right() - 4.0, rect.bottom() - 3.0),
    );
    let eye_resp = ui.interact(eye_rect, visible_id, Sense::click());
    if eye_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if eye_resp.clicked() {
        *show = !*show;
    }
    let eye_glyph = if *show { egui_phosphor::regular::EYE_SLASH } else { egui_phosphor::regular::EYE };
    ui.painter().text(
        eye_rect.center(),
        Align2::CENTER_CENTER,
        eye_glyph,
        font_regular(17.0),
        if eye_resp.hovered() { TEXT } else { TEXT_4 },
    );
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + left_pad, rect.top() + 1.0),
        Pos2::new(rect.right() - 38.0, rect.bottom() - 1.0),
    );
    let hint_text = RichText::new(hint).font(font_regular(13.0)).color(TEXT_4);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id.with("child"))
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.add_sized(
        [inner.width(), inner.height()],
        TextEdit::singleline(value)
            .id(id)
            .password(!*show)
            .frame(false)
            .margin(Margin::symmetric(0, 0))
            .font(font_regular(13.0))
            .text_color(TEXT)
            .hint_text(hint_text)
            .vertical_align(egui::Align::Center)
            .desired_width(f32::INFINITY),
    )
}

pub fn text_area(
    ui: &mut Ui,
    id_salt: impl Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    height: f32,
) -> Response {
    let id = ui.make_persistent_id(("nimbus_area", id_salt));
    let w = width.max(60.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    let hovered = ui.rect_contains_pointer(rect);
    let stroke = if focused {
        Stroke::new(1.5_f32, BLUE)
    } else if hovered {
        Stroke::new(1.0_f32, BORDER_STRONG)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(4), Color32::WHITE, stroke, StrokeKind::Inside);
    let inner = rect.shrink2(Vec2::new(10.0, 8.0));
    let hint_text = RichText::new(hint).font(font_regular(13.0)).color(TEXT_4);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id.with("child"))
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    child.add_sized(
        [inner.width(), inner.height()],
        TextEdit::multiline(value)
            .id(id)
            .frame(false)
            .margin(Margin::symmetric(0, 0))
            .font(font_regular(13.0))
            .text_color(TEXT)
            .hint_text(hint_text)
            .desired_width(f32::INFINITY),
    )
}

pub fn progress_bar(ui: &mut Ui, width: f32, height: f32, frac: f32, color: Color32, bg: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same((height * 0.5) as u8), bg);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let w = (rect.width() * f).max(height.min(rect.width()));
        let fill = Rect::from_min_size(rect.min, Vec2::new(w, rect.height()));
        p.rect_filled(fill, CornerRadius::same((height * 0.5) as u8), color);
    }
    response
}

pub fn paint_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    thickness: f32,
    progress: f32,
    color: Color32,
    track: Color32,
) {
    painter.circle_stroke(center, radius, Stroke::new(thickness, track));
    let f = progress.clamp(0.0, 1.0);
    if f <= 0.001 {
        return;
    }
    let segments = 72usize;
    let end = ((segments as f32) * f).ceil().max(1.0) as usize;
    let mut pts = Vec::with_capacity(end + 1);
    for i in 0..=end {
        let t = (i as f32 / segments as f32).min(f);
        let a = -std::f32::consts::FRAC_PI_2 + t * std::f32::consts::TAU;
        pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
    }
    painter.add(Shape::line(pts.clone(), Stroke::new(thickness, color)));
    painter.circle_filled(*pts.first().unwrap(), thickness * 0.5, color);
    painter.circle_filled(*pts.last().unwrap(), thickness * 0.5, color);
}

pub fn paint_sparkline(painter: &egui::Painter, rect: Rect, values: &[f32], color: Color32) {
    if values.len() < 2 {
        return;
    }
    let max = values.iter().cloned().fold(f32::NEG_INFINITY, f32::max).max(0.001);
    let min = values.iter().cloned().fold(f32::INFINITY, f32::min).min(max - 0.001).max(0.0);
    let range = (max - min).max(0.001);
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32;
            let y = rect.bottom() - ((*v - min) / range) * (rect.height() - 4.0) - 2.0;
            Pos2::new(x, y)
        })
        .collect();
    for i in 0..pts.len() - 1 {
        let x0 = pts[i].x;
        let x1 = pts[i + 1].x;
        let quad = vec![
            Pos2::new(x0, rect.bottom()),
            pts[i],
            pts[i + 1],
            Pos2::new(x1, rect.bottom()),
        ];
        painter.add(Shape::convex_polygon(quad, alpha(color, 22), Stroke::NONE));
    }
    painter.add(Shape::line(pts.clone(), Stroke::new(1.8_f32, color)));
    painter.circle_filled(*pts.last().unwrap(), 2.8, color);
    painter.circle_filled(*pts.last().unwrap(), 1.3, Color32::WHITE);
}

pub fn paint_area_chart(
    painter: &egui::Painter,
    rect: Rect,
    values: &[f32],
    max_value: f32,
    color: Color32,
    fill_alpha: u8,
) {
    let grid = Color32::from_rgb(237, 239, 241);
    for i in 0..=4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, grid),
        );
    }
    let max_v = max_value.max(0.001);
    if values.is_empty() {
        return;
    }
    let n = values.len();
    let x_at = |i: usize| -> f32 {
        if n == 1 {
            rect.right()
        } else {
            rect.left() + rect.width() * i as f32 / (n - 1) as f32
        }
    };
    let y_at = |v: f32| -> f32 { rect.bottom() - (v.clamp(0.0, max_v) / max_v) * rect.height() };
    let mut pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| Pos2::new(x_at(i), y_at(*v)))
        .collect();
    if n == 1 {
        pts.insert(0, Pos2::new(rect.left(), y_at(values[0])));
    }
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let b = pts[i + 1];
        let poly = vec![
            Pos2::new(a.x, rect.bottom()),
            a,
            b,
            Pos2::new(b.x, rect.bottom()),
        ];
        painter.add(Shape::convex_polygon(poly, alpha(color, fill_alpha), Stroke::NONE));
    }
    painter.add(Shape::line(pts.clone(), Stroke::new(2.0_f32, color)));
    if let Some(last) = pts.last() {
        painter.circle_filled(*last, 5.0, alpha(color, 60));
        painter.circle_filled(*last, 3.0, color);
        painter.circle_filled(*last, 1.2, Color32::WHITE);
    }
}

pub fn h_line(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.left(), rect.center().y), Pos2::new(rect.right(), rect.center().y)],
        Stroke::new(1.0_f32, BORDER),
    );
}

pub fn vsync_spacer(ui: &mut Ui, h: f32) {
    ui.add_space(h);
}

pub fn key_hint(ui: &mut Ui, label: &str) {
    let font = font_medium(10.5);
    let tw = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), TEXT_3).size().x);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(tw + 12.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(3), Color32::TRANSPARENT, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    p.text(rect.center(), Align2::CENTER_CENTER, label, font, TEXT_3);
}

pub fn f32_id(s: &str) -> Arc<str> {
    Arc::from(s)
}

pub fn _font_size(sz: f32) -> FontId {
    font_regular(sz)
}
pub fn checkbox(ui: &mut Ui, checked: bool, label: &str) -> Response {
    let font = font_regular(12.5);
    let tw = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), TEXT_2).size().x);
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(tw + 26.0, 24.0), Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if response.clicked() {
        response.mark_changed();
    }
    let box_rect = Rect::from_center_size(Pos2::new(rect.left() + 9.0, rect.center().y), Vec2::splat(17.0));
    let p = ui.painter();
    if checked {
        p.rect_filled(box_rect, CornerRadius::same(3), BLUE);
        p.text(box_rect.center(), Align2::CENTER_CENTER, egui_phosphor::regular::CHECK, font_bold(11.0), Color32::WHITE);
    } else {
        p.rect(box_rect, CornerRadius::same(3), Color32::WHITE, Stroke::new(1.2_f32, BORDER_STRONG), StrokeKind::Inside);
    }
    p.text(Pos2::new(rect.left() + 24.0, rect.center().y - 0.5), Align2::LEFT_CENTER, label, font, TEXT_2);
    response
}

pub fn radio_card(
    ui: &mut Ui,
    selected: bool,
    title: &str,
    subtitle: &str,
    icon: &str,
    width: f32,
    height: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let (bg, stroke, fg) = if selected {
        (BLUE_SOFT, BLUE, BLUE_DARK)
    } else if response.hovered() {
        (BG_MUTED, BORDER_STRONG, TEXT)
    } else {
        (Color32::WHITE, BORDER, TEXT)
    };
    p.rect(rect, CornerRadius::same(4), bg, Stroke::new(if selected { 1.5 } else { 1.0_f32 }, stroke), StrokeKind::Inside);
    p.text(Pos2::new(rect.left() + 22.0, rect.center().y - 6.0), Align2::CENTER_CENTER, icon, font_regular(18.0), if selected { BLUE } else { TEXT_3 });
    p.text(Pos2::new(rect.left() + 40.0, rect.center().y - 8.0), Align2::LEFT_CENTER, title, font_medium(13.2), fg);
    p.text(Pos2::new(rect.left() + 40.0, rect.center().y + 9.0), Align2::LEFT_CENTER, subtitle, font_regular(11.0), TEXT_3);
    // 单选圆点
    let c = Pos2::new(rect.right() - 18.0, rect.center().y);
    p.circle_stroke(c, 7.0, Stroke::new(1.4_f32, if selected { BLUE } else { BORDER_STRONG }));
    if selected {
        p.circle_filled(c, 3.8, BLUE);
    }
    response
}

pub fn code_area(
    ui: &mut Ui,
    id_salt: impl Hash,
    value: &mut String,
    hint: &str,
    width: f32,
    height: f32,
    read_only: bool,
) -> Response {
    let id = ui.make_persistent_id(("nimbus_code", id_salt));
    let w = width.max(60.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let focused = !read_only && ui.memory(|m| m.has_focus(id));
    let hovered = ui.rect_contains_pointer(rect);
    let stroke = if focused {
        Stroke::new(1.5_f32, BLUE)
    } else if hovered && !read_only {
        Stroke::new(1.0_f32, BORDER_STRONG)
    } else {
        Stroke::new(1.0_f32, BORDER)
    };
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(4), BG_MUTED, stroke, StrokeKind::Inside);
    let inner = rect.shrink2(Vec2::new(11.0, 9.0));
    let hint_text = RichText::new(hint).font(font_mono(12.0)).color(TEXT_4);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id.with("child"))
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    child.add_sized(
        [inner.width(), inner.height()],
        TextEdit::multiline(value)
            .id(id)
            .frame(false)
            .interactive(!read_only)
            .margin(Margin::symmetric(0, 0))
            .font(font_mono(12.5))
            .text_color(TEXT)
            .hint_text(hint_text)
            .desired_width(f32::INFINITY),
    )
}

// ------------------------- 加载动画 -------------------------

/// 绘制一个平滑旋转的环形加载指示器（白色轨道 + 蓝色渐变弧线）。
pub fn paint_spinner(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    thickness: f32,
    color: Color32,
    track: Color32,
    time: f64,
) {
    painter.circle_stroke(center, radius, Stroke::new(thickness, track));
    let rot = (time as f32 * 4.6) % std::f32::consts::TAU;
    let span = std::f32::consts::PI * 1.45;
    let segments = 44usize;
    for i in 0..segments {
        let t0 = i as f32 / segments as f32;
        let t1 = (i + 1) as f32 / segments as f32;
        let a0 = rot + t0 * span;
        let a1 = rot + t1 * span;
        let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
        let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
        let a = (45.0 + 210.0 * t1).clamp(0.0, 255.0) as u8;
        painter.line_segment([p0, p1], Stroke::new(thickness, alpha(color, a)));
    }
    let head_a = rot + span;
    let head = Pos2::new(center.x + head_a.cos() * radius, center.y + head_a.sin() * radius);
    painter.circle_filled(head, thickness * 0.5, color);
    let tail = Pos2::new(center.x + rot.cos() * radius, center.y + rot.sin() * radius);
    painter.circle_filled(tail, thickness * 0.5, alpha(color, 50));
}

/// 在布局中分配一个固定尺寸的环形加载指示器，并持续请求重绘。
pub fn spinner(ui: &mut Ui, size: f32, color: Color32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = (size * 0.5 - (size * 0.10).clamp(1.8, 3.2)).max(4.0);
    let thickness = (size * 0.095).clamp(1.8, 3.4);
    let time = ui.input(|i| i.time);
    paint_spinner(ui.painter(), rect.center(), radius, thickness, color, alpha(color, 30), time);
    ui.ctx().request_repaint_after(Duration::from_millis(16));
    response
}

/// 横向排列的「加载中」文字与环形指示器，用于工具栏、卡片与状态条。
pub fn loading_inline(ui: &mut Ui, label: &str, size: f32, color: Color32) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        spinner(ui, size, color);
        ui.add(Label::new(RichText::new(label).font(font_medium(12.0)).color(color)).wrap_mode(egui::TextWrapMode::Extend));
    })
    .response
}

/// 在指定矩形区域绘制半透明白色加载遮罩与居中环形动画，不负责分配布局。
/// 调用方应在加载期间忽略列表 / 按钮交互。
pub fn loading_overlay(ui: &Ui, rect: Rect, title: &str, subtitle: &str) {
    let painter = ui.painter();
    let clip = ui.clip_rect().intersect(rect);
    let painter = painter.with_clip_rect(clip);
    painter.rect_filled(rect, CornerRadius::same(0), BG_CARD);
    let time = ui.input(|i| i.time);
    let cy = rect.center().y - if subtitle.is_empty() { 0.0 } else { 10.0 };
    let center = Pos2::new(rect.center().x, cy - 10.0);
    paint_spinner(&painter, center, 18.0, 3.2, BLUE, alpha(BLUE, 28), time);
    painter.text(Pos2::new(rect.center().x, cy + 26.0), Align2::CENTER_CENTER, title, font_medium(13.0), TEXT_2);
    if !subtitle.is_empty() {
        painter.text(Pos2::new(rect.center().x, cy + 47.0), Align2::CENTER_CENTER, subtitle, font_regular(11.5), TEXT_3);
    }
    ui.ctx().request_repaint_after(Duration::from_millis(16));
}

/// 居中大号加载块，用于整页等待状态。
pub fn loading_block(ui: &mut Ui, height: f32, title: &str, subtitle: &str) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let time = ui.input(|i| i.time);
    let center = Pos2::new(rect.center().x, rect.center().y - 18.0);
    paint_spinner(ui.painter(), center, 20.0, 3.4, BLUE, alpha(BLUE, 28), time);
    ui.painter().text(Pos2::new(center.x, center.y + 40.0), Align2::CENTER_CENTER, title, font_medium(14.0), TEXT_2);
    if !subtitle.is_empty() {
        ui.painter().text(Pos2::new(center.x, center.y + 62.0), Align2::CENTER_CENTER, subtitle, font_regular(12.0), TEXT_3);
    }
    ui.ctx().request_repaint_after(Duration::from_millis(16));
}
