mod dashboard;
mod editor;
pub(crate) mod git;
mod hosts;
mod keys;
mod monitor;
mod ops;
mod settings;
mod sftp;
mod snippets;
mod terminal;
mod tunnels;

use crate::models::now_ts;
use crate::theme::*;
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2};

pub(crate) fn page_header(ui: &mut Ui, title: &str, subtitle: &str, add_right: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 50.0), Sense::hover());
    let left_rect = Rect::from_min_size(rect.min, Vec2::new((w - 380.0).max(240.0), rect.height()));
    let mut left = ui.new_child(
        UiBuilder::new()
            .id_salt("page_header_left")
            .max_rect(left_rect)
            .layout(Layout::top_down(Align::LEFT)),
    );
    left.set_clip_rect(left_rect);
    left.spacing_mut().item_spacing.y = 1.0;
    left.add(egui::Label::new(egui::RichText::new(title).font(font_bold(19.5)).color(TEXT)).selectable(false));
    left.add(egui::Label::new(egui::RichText::new(subtitle).font(font_regular(12.0)).color(TEXT_3)).selectable(false));

    let mut right = ui.new_child(
        UiBuilder::new()
            .id_salt("page_header_right")
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right.set_clip_rect(rect);
    right.spacing_mut().item_spacing.x = 8.0;
    add_right(&mut right);
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub(crate) fn format_rate(bytes_per_sec: f64) -> String {
    if bytes_per_sec <= 0.0 {
        return "0 B/s".to_string();
    }
    format!("{}/s", format_bytes(bytes_per_sec.round() as u64))
}

pub(crate) fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days} 天 {hours} 小时")
    } else if hours > 0 {
        format!("{hours} 小时 {mins} 分钟")
    } else {
        format!("{mins} 分钟")
    }
}

pub(crate) fn relative_time(ts: i64) -> String {
    let diff = now_ts() - ts;
    if diff < 60 {
        "刚刚".into()
    } else if diff < 3600 {
        format!("{} 分钟前", diff / 60)
    } else if diff < 86400 {
        format!("{} 小时前", diff / 3600)
    } else if diff < 86400 * 30 {
        format!("{} 天前", diff / 86400)
    } else {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| "很久以前".into())
    }
}

pub(crate) fn format_datetime(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

pub(crate) fn time_hm(ts: i64) -> String {
    chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_default()
}

pub(crate) fn stat_cell_content(ui: &mut Ui, width: f32, height: f32, icon: &str, label: &str, value: &str, caption: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    p.text(Pos2::new(rect.left() + 16.0, rect.top() + 19.0), Align2::CENTER_CENTER, icon, font_regular(14.0), TEXT_3);
    p.text(Pos2::new(rect.left() + 34.0, rect.top() + 19.0), Align2::LEFT_CENTER, label, font_medium(11.8), TEXT_3);
    p.text(Pos2::new(rect.left() + 16.0, rect.bottom() - 23.0), Align2::LEFT_CENTER, value, font_bold(21.0), TEXT);
    if !caption.is_empty() {
        p.text(Pos2::new(rect.right() - 16.0, rect.bottom() - 22.0), Align2::RIGHT_CENTER, caption, font_regular(10.8), TEXT_4);
    }
}

pub(crate) fn stat_card(
    ui: &mut Ui,
    width: f32,
    height: f32,
    icon: &str,
    label: &str,
    value: &str,
    caption: &str,
    _accent: Color32,
    _accent_bg: Color32,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(("stat_cell", label))
            .max_rect(rect)
            .layout(Layout::top_down(Align::LEFT)),
    );
    child.set_clip_rect(rect);
    stat_cell_content(&mut child, width, height, icon, label, value, caption);
}

pub(crate) fn soft_tag(ui: &mut Ui, label: &str, fg: Color32, _bg: Color32) {
    let font = font_regular(10.8);
    let tw = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), fg).size().x);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(tw + 14.0, 20.0), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(3), Color32::TRANSPARENT, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
}

pub(crate) fn empty_card(ui: &mut Ui, height: f32, icon: &str, title: &str, desc: &str, add_buttons: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let cx = rect.center().x;
    let cy = rect.center().y - 58.0;
    let tile = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(38.0));
    ui.painter().rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    ui.painter().text(tile.center(), Align2::CENTER_CENTER, icon, font_regular(18.0), TEXT_3);
    ui.painter().text(Pos2::new(cx, cy + 40.0), Align2::CENTER_CENTER, title, font_medium(14.5), TEXT);
    let desc_rect = Rect::from_min_size(Pos2::new(cx - (w - 100.0).min(440.0) * 0.5, cy + 56.0), Vec2::new((w - 100.0).min(440.0), 42.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("empty_desc")
            .max_rect(desc_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    child.set_clip_rect(rect);
    child.add(egui::Label::new(egui::RichText::new(desc).font(font_regular(12.2)).color(TEXT_3)).wrap());
    let btn_rect = Rect::from_center_size(Pos2::new(cx, cy + 122.0), Vec2::new((w - 80.0).min(440.0), 34.0));
    let mut btns = ui.new_child(
        UiBuilder::new()
            .id_salt("empty_btns")
            .max_rect(btn_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    btns.set_clip_rect(rect);
    btns.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add_buttons(ui);
    });
}

pub(crate) fn combo_box_ui(_ui: &mut Ui, id: &str, width: f32) -> egui::ComboBox {
    egui::ComboBox::from_id_salt(id).width(width)
}