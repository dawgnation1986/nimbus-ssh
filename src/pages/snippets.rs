use super::*;
use crate::app::*;
use crate::events::NoticeKind;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use egui_phosphor::regular as ph;

enum SnippetAction {
    Send(String),
    Copy(String),
    Edit(String),
    Delete(String),
}

impl App {
    pub fn page_snippets(&mut self, ui: &mut Ui) {
        let mut new_clicked = false;
        let mut broadcast_clicked = false;
        page_header(ui, "代码片段", Page::Snippets.subtitle(), |ui| {
            if widgets::btn(ui, "广播命令", Some(ph::PAPER_PLANE_TILT), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                broadcast_clicked = true;
            }
            if widgets::btn(ui, "新建片段", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                new_clicked = true;
            }
        });
        if broadcast_clicked {
            self.modal = Some(Modal::Broadcast { command: String::new(), error: None });
        }
        if new_clicked {
            self.modal = Some(Modal::SnippetForm(crate::modals::new_snippet_form(None)));
        }
        ui.add_space(4.0);

        let mut categories: Vec<String> = Vec::new();
        for s in &self.data.snippets {
            if !s.category.is_empty() && !categories.contains(&s.category) {
                categories.push(s.category.clone());
            }
        }
        if self.snippet_category != "全部" && !categories.contains(&self.snippet_category) {
            self.snippet_category = "全部".into();
        }
        let total = self.data.snippets.len();
        let w = ui.available_width();
        ui.horizontal(|ui| {
            widgets::input(ui, "snippet_search", &mut self.snippet_search, "搜索片段标题、分类或命令内容", 320.0, 36.0, Some(ph::MAGNIFYING_GLASS));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active_ok = self
                    .active_session
                    .and_then(|id| self.sessions.iter().find(|s| s.id == id))
                    .map(|s| s.is_connected())
                    .unwrap_or(false);
                if active_ok {
                    let name = self
                        .active_session
                        .and_then(|id| self.sessions.iter().find(|s| s.id == id))
                        .map(|s| s.title.clone())
                        .unwrap_or_default();
                    widgets::text(ui, &format!("当前会话：{name}"), 11.8, TEXT_3);
                    widgets::dot(ui, GREEN, 6.0);
                } else {
                    widgets::text(ui, "当前没有可发送的已连接会话", 11.8, TEXT_4);
                    widgets::dot(ui, TEXT_4, 6.0);
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
            if widgets::chip(ui, &format!("全部  {total}"), self.snippet_category == "全部").clicked() {
                self.snippet_category = "全部".into();
            }
            for c in &categories {
                let count = self.data.snippets.iter().filter(|s| &s.category == c).count();
                if widgets::chip(ui, &format!("{c}  {count}"), &self.snippet_category == c).clicked() {
                    self.snippet_category = c.clone();
                }
            }
        });
        ui.add_space(10.0);

        let q = self.snippet_search.trim().to_lowercase();
        let filtered: Vec<Snippet> = self
            .data
            .snippets
            .iter()
            .filter(|s| self.snippet_category == "全部" || s.category == self.snippet_category)
            .filter(|s| {
                if q.is_empty() {
                    return true;
                }
                format!("{} {} {} {}", s.title, s.category, s.description, s.command).to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        if filtered.is_empty() {
            if self.data.snippets.is_empty() {
                empty_card(ui, 420.0, ph::CODE, "还没有代码片段", "把常用的运维命令保存成片段，支持 {{host}}、{{user}}、{{port}} 等变量自动替换，一键发送到当前终端。", |ui| {
                    if widgets::btn(ui, "新建代码片段", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                        self.modal = Some(Modal::SnippetForm(crate::modals::new_snippet_form(None)));
                    }
                });
            } else {
                let mut clear = false;
                empty_card(ui, 340.0, ph::MAGNIFYING_GLASS, "没有匹配的代码片段", "换个关键词，或切换到其他分类看看。", |ui| {
                    if widgets::btn(ui, "清除筛选条件", Some(ph::X), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        clear = true;
                    }
                });
                if clear {
                    self.snippet_search.clear();
                    self.snippet_category = "全部".into();
                }
            }
            return;
        }

        let can_send = self
            .active_session
            .and_then(|id| self.sessions.iter().find(|s| s.id == id))
            .map(|s| s.is_connected())
            .unwrap_or(false);

        let gap = 14.0;
        let card_w = (w - gap) / 2.0;
        let card_h = 210.0;
        let mut action: Option<SnippetAction> = None;
        let mut idx = 0usize;
        while idx < filtered.len() {
            let end = (idx + 2).min(filtered.len());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for snip in &filtered[idx..end] {
                    if let Some(act) = draw_snippet_card(ui, snip, card_w, card_h, can_send) {
                        action = Some(act);
                    }
                }
            });
            ui.add_space(gap);
            idx = end;
        }

        match action {
            Some(SnippetAction::Send(id)) => {
                if let Some(snip) = self.data.snippets.iter().find(|s| s.id == id).cloned() {
                    if self.send_to_active_terminal(&snip.command) {
                        self.toast(NoticeKind::Success, format!("已发送「{}」到当前终端会话", snip.title));
                    }
                }
            }
            Some(SnippetAction::Copy(id)) => {
                let cmd = self.data.snippets.iter().find(|s| s.id == id).map(|s| s.command.clone());
                if let Some(cmd) = cmd {
                    self.copy(&cmd, "命令内容");
                }
            }
            Some(SnippetAction::Edit(id)) => {
                if let Some(snip) = self.data.snippets.iter().find(|s| s.id == id).cloned() {
                    self.modal = Some(Modal::SnippetForm(crate::modals::new_snippet_form(Some(&snip))));
                }
            }
            Some(SnippetAction::Delete(id)) => {
                if let Some(snip) = self.data.snippets.iter().find(|s| s.id == id).cloned() {
                    let extra = if snip.builtin { "\n\n这是内置示例片段，删除后不会自动恢复。" } else { "" };
                    self.modal = Some(Modal::Confirm {
                        title: "删除代码片段".into(),
                        message: format!("确定要删除片段「{}」吗？{}\n\n此操作无法撤销。", snip.title, extra),
                        confirm_label: "删除片段".into(),
                        danger: true,
                        action: ConfirmAction::DeleteSnippet(id),
                    });
                }
            }
            None => {}
        }
    }
}

fn draw_snippet_card(ui: &mut Ui, s: &Snippet, w: f32, height: f32, can_send: bool) -> Option<SnippetAction> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        CornerRadius::same(6),
        BG_CARD,
        Stroke::new(if hovered { 1.2 } else { 1.0_f32 }, if hovered { BORDER_STRONG } else { BORDER }),
        StrokeKind::Inside,
    );

    // 顶部分类与操作：分类与来源以纯文本显示
    let ty = rect.top() + 24.0;
    let cat = if s.builtin { format!("{}  ·  内置", s.category) } else { s.category.clone() };
    let cat = crate::shell::truncate_text(ui, &cat, font_regular(11.0), w - 100.0);
    p.text(Pos2::new(rect.left() + 16.0, ty), Align2::LEFT_CENTER, cat, font_regular(11.0), TEXT_3);

    let delete_rect = Rect::from_center_size(Pos2::new(rect.right() - 30.0, ty), Vec2::splat(28.0));
    let edit_rect = Rect::from_center_size(Pos2::new(delete_rect.center().x - 32.0, ty), Vec2::splat(28.0));
    let delete_resp = ui.interact(delete_rect, ui.id().with(("snip_del", s.id.as_str())), Sense::click());
    let edit_resp = ui.interact(edit_rect, ui.id().with(("snip_edit", s.id.as_str())), Sense::click());
    for r in [&edit_resp, &delete_resp] {
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }
    if edit_resp.hovered() {
        p.rect_filled(edit_rect, CornerRadius::same(4), BG_MUTED_2);
    }
    p.text(edit_rect.center(), Align2::CENTER_CENTER, ph::PENCIL_SIMPLE, font_regular(15.0), if edit_resp.hovered() { TEXT } else { TEXT_3 });
    widgets::tip(&edit_resp, "编辑片段");
    if delete_resp.hovered() {
        p.rect_filled(delete_rect, CornerRadius::same(4), RED_BG);
    }
    p.text(delete_rect.center(), Align2::CENTER_CENTER, ph::TRASH, font_regular(15.0), if delete_resp.hovered() { RED } else { TEXT_3 });
    widgets::tip(&delete_resp, "删除片段");

    // 标题与说明
    let title = crate::shell::truncate_text(ui, &s.title, font_medium(13.5), w - 32.0);
    p.text(Pos2::new(rect.left() + 16.0, rect.top() + 48.0), Align2::LEFT_CENTER, title, font_medium(13.5), TEXT);
    let desc = if s.description.trim().is_empty() { "暂无说明".to_string() } else { s.description.clone() };
    let desc = crate::shell::truncate_text(ui, &desc, font_regular(11.5), w - 32.0);
    p.text(
        Pos2::new(rect.left() + 16.0, rect.top() + 68.0),
        Align2::LEFT_CENTER,
        desc,
        font_regular(11.5),
        if s.description.trim().is_empty() { TEXT_4 } else { TEXT_3 },
    );

    // 命令预览
    let code_rect = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.top() + 84.0), Vec2::new(w - 32.0, 60.0));
    p.rect(code_rect, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let inner_w = code_rect.width() - 20.0;
    let mut lines: Vec<String> = s.command.lines().take(2).map(|l| crate::shell::truncate_text(ui, l, font_mono(11.5), inner_w)).collect();
    if lines.is_empty() {
        lines.push(String::new());
    }
    if lines.len() == 1 && s.command.lines().count() == 1 && !s.command.contains('\n') && s.command.len() > 44 {
        // 单行太长时已在 truncate_text 中截断
    }
    let mut ly = code_rect.top() + 16.0;
    for (i, line) in lines.iter().enumerate() {
        let (fg, prefix) = if i == 0 { (TEXT_2, "$ ") } else { (TEXT_3, "  ") };
        p.text(Pos2::new(code_rect.left() + 11.0, ly), Align2::LEFT_CENTER, format!("{prefix}{line}"), font_mono(11.5), fg);
        ly += 20.0;
    }
    let total_lines = s.command.lines().count();
    if total_lines > lines.len() {
        p.text(Pos2::new(code_rect.right() - 8.0, code_rect.bottom() - 11.0), Align2::RIGHT_CENTER, format!("+{} 行", total_lines - lines.len()), font_medium(9.8), TEXT_4);
    }

    // 底部按钮
    let btn_y = rect.top() + 156.0;
    let send_rect = Rect::from_min_size(Pos2::new(rect.left() + 16.0, btn_y), Vec2::new(136.0, 32.0));
    let copy_rect = Rect::from_min_size(Pos2::new(send_rect.right() + 8.0, btn_y), Vec2::new(68.0, 32.0));
    let send_resp = ui.interact(send_rect, ui.id().with(("snip_send", s.id.as_str())), Sense::click());
    let copy_resp = ui.interact(copy_rect, ui.id().with(("snip_copy", s.id.as_str())), Sense::click());
    if can_send {
        if send_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        p.rect_filled(send_rect, CornerRadius::same(4), if send_resp.hovered() { BLUE_DARK } else { BLUE });
        p.text(Pos2::new(send_rect.left() + 14.0, send_rect.center().y), Align2::CENTER_CENTER, ph::ARROW_RIGHT, font_regular(13.5), Color32::WHITE);
        p.text(Pos2::new(send_rect.left() + 28.0, send_rect.center().y), Align2::LEFT_CENTER, "发送到当前会话", font_medium(12.0), Color32::WHITE);
        widgets::tip(&send_resp, "把命令发送到当前终端会话并回车执行");
    } else {
        p.rect(send_rect, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.text(Pos2::new(send_rect.left() + 14.0, send_rect.center().y), Align2::CENTER_CENTER, ph::TERMINAL, font_regular(13.5), TEXT_4);
        p.text(Pos2::new(send_rect.left() + 28.0, send_rect.center().y), Align2::LEFT_CENTER, "发送到当前会话", font_medium(12.0), TEXT_4);
        widgets::tip(&send_resp, "当前没有已连接的终端会话，先去打开或连接一个会话");
    }
    if copy_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    p.rect(
        copy_rect,
        CornerRadius::same(4),
        if copy_resp.hovered() { BG_MUTED } else { BG_CARD },
        Stroke::new(1.0_f32, if copy_resp.hovered() { BORDER_STRONG } else { BORDER }),
        StrokeKind::Inside,
    );
    p.text(Pos2::new(copy_rect.left() + 14.0, copy_rect.center().y), Align2::CENTER_CENTER, ph::COPY, font_regular(13.5), if copy_resp.hovered() { TEXT } else { TEXT_3 });
    p.text(Pos2::new(copy_rect.left() + 27.0, copy_rect.center().y), Align2::LEFT_CENTER, "复制", font_medium(12.0), if copy_resp.hovered() { TEXT } else { TEXT_2 });

    // 变量提示
    if s.command.contains("{{") {
        let hint = "支持变量替换";
        let hw = ui.fonts(|f| f.layout_no_wrap(hint.to_string(), font_regular(10.5), BLUE_DARK).size().x) + 36.0;
        let hr = Rect::from_min_size(Pos2::new(rect.right() - 16.0 - hw, btn_y + 6.0), Vec2::new(hw, 20.0));
        p.text(Pos2::new(hr.left() + 2.0, hr.center().y), Align2::LEFT_CENTER, ph::CODE, font_regular(12.5), TEXT_4);
        p.text(Pos2::new(hr.left() + 18.0, hr.center().y), Align2::LEFT_CENTER, hint, font_regular(10.5), TEXT_3);
    } else if can_send {
        p.text(Pos2::new(rect.right() - 16.0, btn_y + 16.0), Align2::RIGHT_CENTER, "发送后自动回车", font_regular(10.5), TEXT_4);
    }

    if delete_resp.clicked() {
        Some(SnippetAction::Delete(s.id.clone()))
    } else if edit_resp.clicked() {
        Some(SnippetAction::Edit(s.id.clone()))
    } else if copy_resp.clicked() {
        Some(SnippetAction::Copy(s.id.clone()))
    } else if send_resp.clicked() && can_send {
        Some(SnippetAction::Send(s.id.clone()))
    } else {
        None
    }
}