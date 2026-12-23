use super::*;
use crate::app::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};
use egui_phosphor::regular as ph;

fn status_color(status: SessionStatus) -> Color32 {
    match status {
        SessionStatus::Connected => GREEN,
        SessionStatus::Connecting => AMBER,
        SessionStatus::Disconnected => TEXT_4,
        SessionStatus::Error => RED,
    }
}

fn status_label(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Connected => "已连接",
        SessionStatus::Connecting => "连接中",
        SessionStatus::Disconnected => "已断开",
        SessionStatus::Error => "连接失败",
    }
}

fn toolbar_button(ui: &mut Ui, icon: &str, label: &str, enabled: bool, danger: bool) -> bool {
    let font = font_medium(12.0);
    let tw = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), TEXT).size().x);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw + 30.0, 28.0), Sense::click());
    if !enabled {
        let p = ui.painter();
        p.text(Pos2::new(rect.left() + 11.0, rect.center().y), Align2::CENTER_CENTER, icon, font_regular(14.0), TEXT_4);
        p.text(Pos2::new(rect.left() + 23.0, rect.center().y), Align2::LEFT_CENTER, label, font, TEXT_4);
        return false;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let ht = ui.ctx().animate_bool_with_time(resp.id.with("tb_hover"), resp.hovered(), 0.10);
    let p = ui.painter();
    if ht > 0.01 {
        let bg = if danger { RED_BG } else { BG_MUTED };
        p.rect_filled(rect, CornerRadius::same(6), alpha(bg, (ht * 255.0) as u8));
    }
    let target = if danger { RED_DARK } else { TEXT };
    let fg = widgets::lerp_color(TEXT_2, target, ht);
    let icon_fg = if danger { widgets::lerp_color(fg, RED, ht) } else { fg };
    p.text(Pos2::new(rect.left() + 11.0, rect.center().y), Align2::CENTER_CENTER, icon, font_regular(14.0), icon_fg);
    p.text(Pos2::new(rect.left() + 23.0, rect.center().y), Align2::LEFT_CENTER, label, font_medium(12.0), fg);
    resp.clicked()
}

impl App {
    pub fn page_terminal(&mut self, ui: &mut Ui) {
        let mut new_local = false;
        let mut open_hosts = false;
        page_header(ui, "终端会话", Page::Terminal.subtitle(), |ui| {
            if widgets::btn(ui, "打开主机资产", Some(ph::HARD_DRIVES), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                open_hosts = true;
            }
            if widgets::btn(ui, "新建本地终端", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                new_local = true;
            }
        });
        if open_hosts {
            self.navigate(Page::Hosts);
        }
        if new_local {
            self.start_local_session(None);
        }
        ui.add_space(6.0);

        let full_w = ui.available_width();
        let full_h = ui.available_height().max(420.0);
        let card_h = (full_h - 6.0).max(380.0);
        let (card, _) = ui.allocate_exact_size(Vec2::new(full_w, card_h), Sense::hover());
        let bgp = ui.painter_at(card);
        bgp.rect(card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);

        if self.sessions.is_empty() {
            self.terminal_empty_state(ui, card);
            return;
        }

        // ---------- 会话标签栏 ----------
        let tabs_h = 46.0;
        let strip = Rect::from_min_size(card.min, Vec2::new(card.width(), tabs_h));
        let p = ui.painter_at(strip);
        p.rect_filled(strip, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, BG_MUTED_2);
        p.line_segment([Pos2::new(strip.left(), strip.bottom() - 0.5), Pos2::new(strip.right(), strip.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));

        let tabs: Vec<(u64, String, SessionStatus, bool)> = self
            .sessions
            .iter()
            .map(|s| (s.id, s.title.clone(), s.status, s.kind == SessionKind::Local))
            .collect();
        let active_before = self.resolve_active_session();
        let mut tab_click: Option<u64> = None;
        let mut tab_close: Option<u64> = None;

        // 右侧新增按钮
        let plus_rect = Rect::from_min_size(Pos2::new(strip.right() - 44.0, strip.top() + 8.0), Vec2::new(30.0, 30.0));
        let plus_resp = ui.interact(plus_rect, ui.id().with("term_plus_tab"), Sense::click());
        if plus_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let pp = ui.painter_at(strip);
        if plus_resp.hovered() {
            pp.rect_filled(plus_rect, CornerRadius::same(4), BG_MUTED);
        }
        pp.text(plus_rect.center(), Align2::CENTER_CENTER, ph::PLUS, font_regular(15.5), if plus_resp.hovered() { TEXT } else { TEXT_3 });
        widgets::tip(&plus_resp, "打开主机资产并新建连接");

        let scroll_rect = Rect::from_min_max(Pos2::new(strip.left() + 6.0, strip.top()), Pos2::new(strip.right() - 50.0, strip.bottom()));
        let mut tabs_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("term_tabs_area")
                .max_rect(scroll_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        tabs_ui.set_clip_rect(scroll_rect);
        egui::ScrollArea::horizontal()
            .id_salt("term_tabs_scroll")
            .auto_shrink([false, false])
            .show(&mut tabs_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(2.0);
                    for (id, title, status, is_local) in &tabs {
                        let active = Some(*id) == active_before;
                        let tab_w = if tabs.len() > 6 { 152.0 } else { 178.0 };
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_w, tabs_h - 1.0), Sense::click());
                        let tp = ui.painter_at(rect);
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if active {
                            tp.rect_filled(rect, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, BG_CARD);
                            tp.line_segment([Pos2::new(rect.left() + 10.0, rect.bottom() - 1.5), Pos2::new(rect.right() - 10.0, rect.bottom() - 1.5)], Stroke::new(2.4_f32, BLUE));
                        } else if resp.hovered() {
                            tp.rect_filled(rect.shrink2(Vec2::new(2.0, 6.0)), CornerRadius::same(4), BG_MUTED);
                        }
                        let dot = Pos2::new(rect.left() + 17.0, rect.center().y);
                        if *status == SessionStatus::Connecting {
                            widgets::paint_spinner(&tp, dot, 5.0, 1.8, AMBER, alpha(AMBER, 45), ui.input(|i| i.time));
                        } else {
                            tp.circle_filled(dot, 3.6, status_color(*status));
                        }
                        let icon_color = if active { BLUE } else { TEXT_3 };
                        tp.text(Pos2::new(rect.left() + 29.0, rect.center().y), Align2::CENTER_CENTER, if *is_local { ph::DESKTOP } else { ph::TERMINAL_WINDOW }, font_regular(14.0), icon_color);
                        let title_max = tab_w - 29.0 - 34.0;
                        let title_text = crate::shell::truncate_text(ui, title, if active { font_medium(12.6) } else { font_regular(12.6) }, title_max);
                        tp.text(
                            Pos2::new(rect.left() + 48.0, rect.center().y - 0.5),
                            Align2::LEFT_CENTER,
                            title_text,
                            if active { font_medium(12.6) } else { font_regular(12.6) },
                            if active { TEXT } else { TEXT_2 },
                        );
                        let close_rect = Rect::from_center_size(Pos2::new(rect.right() - 17.0, rect.center().y), Vec2::splat(22.0));
                        let close_resp = ui.interact(close_rect, ui.id().with(("term_tab_close", *id)), Sense::click());
                        if close_resp.hovered() {
                            tp.circle_filled(close_rect.center(), 10.0, BG_MUTED_2);
                        }
                        tp.text(close_rect.center(), Align2::CENTER_CENTER, ph::X, font_regular(11.5), if close_resp.hovered() { TEXT } else { TEXT_4 });
                        widgets::tip(&close_resp, "关闭会话");
                        if close_resp.clicked() {
                            tab_close = Some(*id);
                        } else if resp.clicked() {
                            tab_click = Some(*id);
                        }
                    }
                });
            });
        if plus_resp.clicked() {
            self.navigate(Page::Hosts);
        }
        if let Some(id) = tab_close {
            self.close_session(id);
            if self.sessions.is_empty() {
                return;
            }
        }
        if let Some(id) = tab_click {
            self.active_session = Some(id);
            self.focus_terminal_once = true;
        }

        let Some(active_id) = self.resolve_active_session() else { return };
        if self.active_session != Some(active_id) {
            self.active_session = Some(active_id);
        }
        if self.sessions.iter().all(|s| s.id != active_id) {
            return;
        }
        let (status, error_msg, is_ssh, sftp_ready, latency, endpoint, host_name) = {
            let s = self.sessions.iter().find(|s| s.id == active_id).unwrap();
            (s.status, s.error.clone(), s.is_ssh(), s.sftp_available, s.latency_ms, s.endpoint(), s.host_name.clone())
        };

        // ---------- 工具栏 ----------
        let toolbar_rect = Rect::from_min_size(Pos2::new(card.left(), strip.bottom()), Vec2::new(card.width(), 42.0));
        let tp = ui.painter_at(toolbar_rect);
        tp.line_segment([Pos2::new(toolbar_rect.left(), toolbar_rect.bottom() - 0.5), Pos2::new(toolbar_rect.right(), toolbar_rect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
        let mut x = toolbar_rect.left() + 16.0;
        let cy = toolbar_rect.center().y;
        if status == SessionStatus::Connecting {
            widgets::paint_spinner(&tp, Pos2::new(x + 4.0, cy), 5.6, 1.9, BLUE, alpha(BLUE, 40), ui.input(|i| i.time));
        } else {
            tp.circle_filled(Pos2::new(x + 4.0, cy), 4.0, status_color(status));
        }
        tp.text(Pos2::new(x + 14.0, cy), Align2::LEFT_CENTER, status_label(status), font_medium(12.3), match status {
            SessionStatus::Connected => GREEN_DARK,
            SessionStatus::Connecting => AMBER_DARK,
            SessionStatus::Error => RED_DARK,
            SessionStatus::Disconnected => TEXT_3,
        });
        x += 66.0;
        tp.line_segment([Pos2::new(x, cy - 9.0), Pos2::new(x, cy + 9.0)], Stroke::new(1.0_f32, BORDER));
        x += 14.0;
        let ep_max = (toolbar_rect.width() - 760.0).clamp(60.0, 260.0);
        let ep = crate::shell::truncate_text(ui, &endpoint, font_mono(12.0), ep_max);
        tp.text(Pos2::new(x, cy), Align2::LEFT_CENTER, ep.clone(), font_mono(12.0), TEXT_2);
        let ep_w = ui.fonts(|f| f.layout_no_wrap(ep.clone(), font_mono(12.0), TEXT_2).size().x);
        x += ep_w + 10.0;
        if is_ssh {
            if let Some(ms) = latency {
                tp.text(Pos2::new(x, cy), Align2::LEFT_CENTER, format!("{ms} ms"), font_mono(10.5), TEXT_3);
            }
        } else {
            tp.text(Pos2::new(x, cy), Align2::LEFT_CENTER, "本地 PTY", font_regular(10.8), TEXT_3);
        }

        let connected = status == SessionStatus::Connected;
        let btns_rect = Rect::from_min_max(Pos2::new(toolbar_rect.right() - 580.0, toolbar_rect.top() + 7.0), Pos2::new(toolbar_rect.right() - 8.0, toolbar_rect.bottom() - 7.0));
        let mut btns_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("term_toolbar_btns")
                .max_rect(btns_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        btns_ui.set_clip_rect(toolbar_rect);
        btns_ui.spacing_mut().item_spacing.x = 2.0;
        let mut act_copy = false;
        let mut act_paste = false;
        let mut act_clear = false;
        let mut act_sftp = false;
        let mut act_reconnect = false;
        let mut act_disconnect = false;
        let mut act_split = false;
        let mut act_split_dir = false;
        let mut act_search = false;
        if toolbar_button(&mut btns_ui, ph::POWER, "断开", connected, true) {
            act_disconnect = true;
        }
        if toolbar_button(&mut btns_ui, ph::ARROW_CLOCKWISE, "重连", true, false) {
            act_reconnect = true;
        }
        if is_ssh && toolbar_button(&mut btns_ui, ph::FOLDER_OPEN, "文件管理", connected, false) {
            act_sftp = true;
        }
        if toolbar_button(&mut btns_ui, ph::BROOM, "清屏", connected, false) {
            act_clear = true;
        }
        if toolbar_button(&mut btns_ui, ph::CLIPBOARD, "粘贴", connected, false) {
            act_paste = true;
        }
        if toolbar_button(&mut btns_ui, ph::COPY, "复制屏幕", connected, false) {
            act_copy = true;
        }
        if toolbar_button(&mut btns_ui, ph::MAGNIFYING_GLASS, "搜索", true, false) {
            act_search = true;
        }
        if self.term_split && toolbar_button(&mut btns_ui, if self.term_split_dir == 0 { ph::ARROWS_DOWN_UP } else { ph::ARROWS_LEFT_RIGHT }, if self.term_split_dir == 0 { "上下分屏" } else { "左右分屏" }, true, false) {
            act_split_dir = true;
        }
        if toolbar_button(&mut btns_ui, if self.term_split { ph::SQUARE_SPLIT_HORIZONTAL } else { ph::SQUARE_SPLIT_HORIZONTAL }, if self.term_split { "取消分屏" } else { "分屏" }, self.sessions.len() > 1 || self.term_split, false) {
            act_split = true;
        }
        if act_split {
            self.term_split = !self.term_split;
            if self.term_split {
                if self.term_secondary.filter(|id| *id != active_id && self.sessions.iter().any(|s| s.id == *id)).is_none() {
                    self.term_secondary = self.sessions.iter().find(|s| s.id != active_id).map(|s| s.id);
                }
                if self.term_secondary.is_none() {
                    self.toast(crate::events::NoticeKind::Info, "再打开一个会话后即可分屏对照");
                }
            }
        }
        if act_split_dir {
            self.term_split_dir = if self.term_split_dir == 0 { 1 } else { 0 };
        }
        if act_search {
            self.term_search_open = !self.term_search_open;
        }

        let mut retry_clicked = false;
        if act_disconnect {
            if let Some(s) = self.sessions.iter_mut().find(|s| s.id == active_id) {
                s.disconnect();
            }
            self.toast(crate::events::NoticeKind::Info, format!("已断开「{}」", host_name));
        }
        if act_reconnect {
            self.reconnect_session(active_id);
        }
        if act_sftp {
            let start_path = if self.sftp.session_id == Some(active_id) && !self.sftp.path.is_empty() {
                self.sftp.path.clone()
            } else {
                "~".to_string()
            };
            self.sftp = SftpState { session_id: Some(active_id), path: start_path.clone(), loading: true, ..Default::default() };
            self.navigate(Page::Sftp);
            self.sftp_list(&start_path);
        }
        if act_clear {
            if let Some(s) = self.sessions.iter_mut().find(|s| s.id == active_id) {
                s.send_input(b"clear\r");
                s.terminal.scroll_to_bottom();
            }
        }
        if act_paste {
            self.paste_to_active();
        }
        if act_copy {
            let text = self
                .sessions
                .iter()
                .find(|s| s.id == active_id)
                .map(|s| s.terminal.visible_text())
                .unwrap_or_default();
            if text.trim().is_empty() {
                self.toast(crate::events::NoticeKind::Info, "当前屏幕没有可复制的内容");
            } else {
                self.copy(&text, "终端内容");
            }
        }

        // ---------- 状态横幅 ----------
        let status_now = self.sessions.iter().find(|s| s.id == active_id).map(|s| s.status).unwrap_or(status);
        let error_now = self.sessions.iter().find(|s| s.id == active_id).and_then(|s| s.error.clone());
        let sftp_ready_now = self.sessions.iter().find(|s| s.id == active_id).map(|s| s.sftp_available).unwrap_or(sftp_ready);
        let _ = (error_msg, sftp_ready, sftp_ready_now);
        let mut banner_h = 0.0;
        let mut content_top = toolbar_rect.bottom();
        if status_now == SessionStatus::Connecting {
            banner_h = 42.0;
        } else if status_now == SessionStatus::Error {
            banner_h = 46.0;
        } else if status_now == SessionStatus::Disconnected {
            banner_h = 40.0;
        }
        if banner_h > 0.0 {
            let brect = Rect::from_min_size(Pos2::new(card.left(), content_top), Vec2::new(card.width(), banner_h));
            let bp = ui.painter_at(brect);
            let (bg, border, fg, icon, text) = match status_now {
                SessionStatus::Connecting => (BG_MUTED, BORDER, TEXT_2, ph::CIRCLE_NOTCH, format!("正在建立安全连接，请稍候 · {}", endpoint)),
                SessionStatus::Error => (RED_BG, alpha(RED, 80), RED_DARK, ph::WARNING_CIRCLE, format!("连接失败：{}", error_now.unwrap_or_else(|| "未知错误".into()))),
                _ => (BG_MUTED, BORDER, TEXT_3, ph::INFO, "会话已断开，可点击「重连」重新建立连接".to_string()),
            };
            bp.rect_filled(brect, CornerRadius::same(0), bg);
            bp.line_segment([Pos2::new(brect.left(), brect.bottom() - 0.5), Pos2::new(brect.right(), brect.bottom() - 0.5)], Stroke::new(1.0_f32, border));
            if status_now == SessionStatus::Connecting {
                widgets::paint_spinner(&bp, Pos2::new(brect.left() + 24.0, brect.center().y), 7.0, 2.1, BLUE, alpha(BLUE, 40), ui.input(|i| i.time));
            } else {
                bp.text(Pos2::new(brect.left() + 22.0, brect.center().y), Align2::CENTER_CENTER, icon, font_regular(17.0), fg);
            }
            let max_text_w = brect.width() - (if status_now == SessionStatus::Error { 130.0 } else { 74.0 });
            let text = crate::shell::truncate_text(ui, &text, font_medium(12.4), max_text_w);
            bp.text(Pos2::new(brect.left() + 40.0, brect.center().y), Align2::LEFT_CENTER, text, font_medium(12.4), fg);
            if status_now == SessionStatus::Error {
                let btn_rect = Rect::from_min_size(Pos2::new(brect.right() - 92.0, brect.center().y - 14.0), Vec2::new(76.0, 28.0));
                let mut b = ui.new_child(UiBuilder::new().id_salt("term_retry_btn").max_rect(btn_rect).layout(Layout::left_to_right(Align::Center)));
                if widgets::btn(&mut b, "重试", Some(ph::ARROW_CLOCKWISE), BtnKind::Primary, BtnSize::Sm, true).clicked() {
                    retry_clicked = true;
                }
            }
            content_top = brect.bottom();
        }
        if retry_clicked {
            self.reconnect_session(active_id);
        }

        // ---------- 终端主体 ----------
        let status_h = 28.0;
        let mut term_rect = Rect::from_min_max(
            Pos2::new(card.left() + 1.0, content_top),
            Pos2::new(card.right() - 1.0, card.bottom() - status_h),
        );
        let mut term_cols: u16 = 118;
        let mut term_rows: u16 = 28;
        let mut scrollback = 0usize;
        let mut screen_empty = false;
        let mut copy_from_term: Option<String> = None;
        let mut want_paste = false;
        let can_input = self.palette.open == false && self.modal.is_none() && !retry_clicked;

        // 终端搜索栏
        if self.term_search_open && term_rect.height() > 90.0 {
            let srect = Rect::from_min_size(term_rect.min, Vec2::new(term_rect.width(), 40.0));
            let sp = ui.painter_at(srect);
            sp.rect_filled(srect, CornerRadius::same(0), BG_MUTED);
            sp.line_segment([Pos2::new(srect.left(), srect.bottom() - 0.5), Pos2::new(srect.right(), srect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
            let mut sui = ui.new_child(
                UiBuilder::new()
                    .id_salt("term_search_bar")
                    .max_rect(srect.shrink2(Vec2::new(10.0, 5.0)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            sui.set_clip_rect(srect);
            sui.spacing_mut().item_spacing.x = 6.0;
            widgets::input(&mut sui, "term_search_query", &mut self.term_search_query, "在当前终端输出（含回滚缓冲）中搜索…", 300.0, 30.0, Some(ph::MAGNIFYING_GLASS));
            let q = self.term_search_query.trim().to_lowercase();
            let plain = self.sessions.iter().find(|s| s.id == active_id).map(|s| crate::terminal::strip_ansi(&s.transcript)).unwrap_or_default();
            let matches: Vec<usize> = if q.is_empty() {
                Vec::new()
            } else {
                plain.lines().enumerate().filter(|(_, l)| l.to_lowercase().contains(&q)).map(|(i, _)| i).collect()
            };
            let total_matches = matches.len();
            let total_lines = plain.lines().count();
            let label = if q.is_empty() { "输入关键字后回车定位".to_string() } else if total_matches == 0 { "没有匹配".to_string() } else { format!("第 {} / {} 处匹配", self.term_search_idx.min(total_matches.saturating_sub(1)) + 1, total_matches) };
            widgets::text(&mut sui, &label, 11.2, if total_matches > 0 { BLUE_DARK } else { TEXT_4 });
            let mut jump: Option<usize> = None;
            let enter = sui.input(|i| i.key_pressed(egui::Key::Enter));
            let shift = sui.input(|i| i.modifiers.shift);
            if enter && total_matches > 0 {
                if shift { self.term_search_idx = if self.term_search_idx == 0 { total_matches - 1 } else { self.term_search_idx - 1 }; } else { self.term_search_idx = (self.term_search_idx + 1) % total_matches; }
                jump = Some(self.term_search_idx);
            }
            if widgets::btn(&mut sui, "上一个", Some(ph::ARROW_UP), BtnKind::Secondary, BtnSize::Sm, total_matches > 0).clicked() {
                self.term_search_idx = if self.term_search_idx == 0 { total_matches.saturating_sub(1) } else { self.term_search_idx - 1 };
                jump = Some(self.term_search_idx);
            }
            if widgets::btn(&mut sui, "下一个", Some(ph::ARROW_DOWN), BtnKind::Secondary, BtnSize::Sm, total_matches > 0).clicked() {
                self.term_search_idx = if total_matches == 0 { 0 } else { (self.term_search_idx + 1) % total_matches };
                jump = Some(self.term_search_idx);
            }
            sui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_btn(ui, ph::X, Some("关闭搜索（Ctrl+F）")).clicked() {
                    self.term_search_open = false;
                }
            });
            if let Some(idx) = jump {
                if let Some(&line_no) = matches.get(idx) {
                    let offset = total_lines.saturating_sub(1).saturating_sub(line_no);
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == active_id) {
                        let max_sb = 3000usize;
                        let off = offset.min(max_sb);
                        s.terminal.parser.set_scrollback(off);
                        s.terminal.scrollback = if s.terminal.parser.screen().scrollback() == 0 { 0 } else { off };
                        s.terminal.scrollback = s.terminal.parser.screen().scrollback();
                        self.toast(crate::events::NoticeKind::Info, format!("已定位到第 {} 行匹配", line_no + 1));
                    }
                }
            }
            term_rect = Rect::from_min_max(Pos2::new(term_rect.left(), srect.bottom()), term_rect.max);
        }

        let request_focus_main = self.focus_terminal_once;
        self.focus_terminal_once = false;
        if self.term_split && term_rect.height() > 90.0 {
            let secondary_id = self.term_secondary.filter(|id| *id != active_id && self.sessions.iter().any(|s| s.id == *id))
                .or_else(|| self.sessions.iter().find(|s| s.id != active_id).map(|s| s.id))
                .unwrap_or(active_id);
            self.term_secondary = Some(secondary_id);
            let gap = 2.0;
            let (rect_a, rect_b, div) = if self.term_split_dir == 0 {
                let half = (term_rect.width() - gap) / 2.0;
                (
                    Rect::from_min_max(term_rect.min, Pos2::new(term_rect.left() + half, term_rect.bottom())),
                    Rect::from_min_max(Pos2::new(term_rect.left() + half + gap, term_rect.top()), term_rect.max),
                    Rect::from_min_size(Pos2::new(term_rect.left() + half, term_rect.top()), Vec2::new(gap, term_rect.height())),
                )
            } else {
                let half = (term_rect.height() - gap) / 2.0;
                (
                    Rect::from_min_max(term_rect.min, Pos2::new(term_rect.right(), term_rect.top() + half)),
                    Rect::from_min_max(Pos2::new(term_rect.left(), term_rect.top() + half + gap), term_rect.max),
                    Rect::from_min_size(Pos2::new(term_rect.left(), term_rect.top() + half), Vec2::new(term_rect.width(), gap)),
                )
            };
            ui.painter_at(term_rect).rect_filled(div, CornerRadius::same(0), BORDER_STRONG);
            // 分屏标题条
            for (r, sid, label) in [(&rect_a, active_id, "主视图"), (&rect_b, secondary_id, "分屏视图")] {
                let tag = Rect::from_min_size(Pos2::new(r.left() + 8.0, r.bottom() - 24.0), Vec2::new(120.0, 20.0));
                ui.painter_at(*r).rect_filled(tag, CornerRadius::same(4), alpha(BG_CARD, 220));
                let title = self.sessions.iter().find(|s| s.id == sid).map(|s| s.title.clone()).unwrap_or_else(|| "会话".into());
                ui.painter_at(*r).text(Pos2::new(tag.left() + 6.0, tag.center().y), Align2::LEFT_CENTER, format!("{label} · {title}"), font_regular(10.2), TEXT_3);
            }
            let out_a = self.render_term_pane(ui, rect_a.shrink2(Vec2::new(0.0, 0.0)), active_id, 0, request_focus_main, can_input);
            let out_b = self.render_term_pane(ui, rect_b, secondary_id, 1, false, can_input);
            term_cols = out_a.cols;
            term_rows = out_a.rows;
            scrollback = out_a.scrollback;
            screen_empty = out_a.screen_empty;
            if out_a.clicked && active_id == secondary_id { self.focus_terminal_once = true; }
            if out_b.clicked && secondary_id != active_id {
                self.active_session = Some(secondary_id);
                self.focus_terminal_once = true;
            }
            for (o, sid) in [(out_a, active_id), (out_b, secondary_id)] {
                if sid == active_id {
                    if let Some(t) = o.copy { copy_from_term = Some(t); }
                    if o.paste { want_paste = true; }
                }
            }
        } else {
            let out = self.render_term_pane(ui, term_rect, active_id, 0, request_focus_main, can_input);
            term_cols = out.cols;
            term_rows = out.rows;
            scrollback = out.scrollback;
            screen_empty = out.screen_empty;
            copy_from_term = out.copy;
            want_paste = out.paste;
        }
        if let Some(text) = copy_from_term {
            if text.trim().is_empty() {
                self.toast(crate::events::NoticeKind::Info, "当前屏幕没有可复制的内容");
            } else {
                self.copy(&text, "终端内容");
            }
        }
        if want_paste {
            self.paste_to_active();
        }

        // 覆盖层：连接中 / 失败 / 断开且屏幕为空
        let status_after = self.sessions.iter().find(|s| s.id == active_id).map(|s| s.status).unwrap_or(status_now);
        if term_rect.height() > 80.0 {
            let ep = self.sessions.iter().find(|s| s.id == active_id).map(|s| s.endpoint()).unwrap_or_default();
            let overlay = if status_after == SessionStatus::Connecting {
                Some((format!("正在连接 {host_name}"), ep.clone(), "正在协商加密算法并校验主机指纹，请稍候…".to_string(), false))
            } else if status_after == SessionStatus::Error {
                Some(("连接失败".to_string(), "请检查主机地址、端口、用户名与认证凭据".to_string(), "可修改主机配置或点击「重试」重新连接".to_string(), true))
            } else if status_after == SessionStatus::Disconnected && screen_empty {
                Some(("会话已断开".to_string(), "点击上方「重连」恢复终端会话".to_string(), String::new(), false))
            } else {
                None
            };
            if let Some((title, sub, hint_text, is_err)) = overlay {
                let op = ui.painter_at(term_rect);
                let c = term_rect.center();
                let card_w = 404.0_f32.min(term_rect.width() - 40.0);
                let card_h = if hint_text.is_empty() { 174.0 } else { 196.0 };
                let panel = Rect::from_center_size(c, Vec2::new(card_w, card_h));
                op.rect(panel, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                let spinner_y = panel.top() + 58.0;
                if status_after == SessionStatus::Connecting {
                    widgets::paint_spinner(&op, Pos2::new(c.x, spinner_y), 20.0, 3.4, BLUE, alpha(BLUE, 26), ui.input(|i| i.time));
                } else {
                    op.text(Pos2::new(c.x, spinner_y), Align2::CENTER_CENTER, if is_err { ph::WARNING_CIRCLE } else { ph::TERMINAL_WINDOW }, font_regular(28.0), if is_err { RED } else { TEXT_3 });
                }
                op.text(Pos2::new(c.x, panel.top() + 102.0), Align2::CENTER_CENTER, title, font_medium(15.0), TEXT);
                let sub_disp = crate::shell::truncate_text(ui, &sub, font_regular(12.2), card_w - 48.0);
                op.text(Pos2::new(c.x, panel.top() + 128.0), Align2::CENTER_CENTER, sub_disp, font_regular(12.2), TEXT_3);
                if !hint_text.is_empty() {
                    op.text(Pos2::new(c.x, panel.top() + 152.0), Align2::CENTER_CENTER, hint_text, font_regular(11.4), TEXT_4);
                }
            }
        }

        // ---------- 底部状态栏 ----------
        let srect = Rect::from_min_max(Pos2::new(card.left() + 1.0, card.bottom() - status_h), Pos2::new(card.right() - 1.0, card.bottom() - 1.0));
        let sp = ui.painter_at(srect);
        sp.rect_filled(srect, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, BG_MUTED);
        sp.line_segment([Pos2::new(srect.left(), srect.top() + 0.5), Pos2::new(srect.right(), srect.top() + 0.5)], Stroke::new(1.0_f32, BORDER));
        let sy = srect.center().y;
        let left_info = format!("{} 列 · {} 行 · VT100 · 256 色 · 字号 {:.0}", term_cols, term_rows, self.data.settings.term_font_size);
        sp.text(Pos2::new(srect.left() + 14.0, sy), Align2::LEFT_CENTER, left_info, font_mono(10.8), TEXT_3);
        if is_ssh {
            let lat = latency.map(|ms| format!("延迟 {ms} ms")).unwrap_or_else(|| "延迟测量中".into());
            sp.text(Pos2::new(srect.left() + 16.0 + 270.0, sy), Align2::LEFT_CENTER, lat, font_regular(10.8), TEXT_4);
        }
        // 导出日志按钮固定在状态栏最右侧
        let log_rect = Rect::from_min_size(Pos2::new(srect.right() - 14.0 - 70.0, sy - 10.0), Vec2::new(70.0, 20.0));
        let log_resp = ui.interact(log_rect, ui.id().with("term_export_log"), Sense::click());
        if log_resp.hovered() {
            sp.rect_filled(log_rect, CornerRadius::same(4), BG_MUTED_2);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        sp.text(log_rect.center(), Align2::CENTER_CENTER, "导出日志", font_medium(10.8), if log_resp.hovered() { BLUE_DARK } else { TEXT_2 });
        widgets::tip(&log_resp, "导出当前会话输出到 downloads/ 目录（纯文本，已去除 ANSI 控制符）");
        let act_export_log = log_resp.clicked();
        if scrollback > 0 {
            let btn_rect = Rect::from_min_size(Pos2::new(log_rect.left() - 10.0 - 78.0, sy - 10.0), Vec2::new(78.0, 20.0));
            let btn_resp = ui.interact(btn_rect, ui.id().with("term_scroll_bottom"), Sense::click());
            if btn_resp.hovered() {
                sp.rect_filled(btn_rect, CornerRadius::same(4), BG_MUTED_2);
            }
            sp.text(Pos2::new(btn_rect.left() + 4.0, sy), Align2::LEFT_CENTER, "回到底部", font_medium(10.8), BLUE_DARK);
            sp.text(Pos2::new(btn_rect.right() - 6.0, sy), Align2::RIGHT_CENTER, "↓", font_regular(11.0), BLUE_DARK);
            sp.text(Pos2::new(btn_rect.left() - 10.0, sy), Align2::RIGHT_CENTER, format!("已回滚 {scrollback} 行"), font_regular(10.8), AMBER_DARK);
            if btn_resp.clicked() {
                if let Some(s) = self.sessions.iter_mut().find(|s| s.id == active_id) {
                    s.terminal.scroll_to_bottom();
                }
                self.focus_terminal_once = true;
            }
        } else {
            let hint_max = (srect.width() - 460.0).max(80.0);
            let hint = crate::shell::truncate_text(ui, "点击终端输入 · Ctrl+Shift+C / V 复制粘贴 · Ctrl+Tab 切换会话", font_regular(10.6), hint_max);
            sp.text(Pos2::new(log_rect.left() - 10.0, sy), Align2::RIGHT_CENTER, hint, font_regular(10.6), TEXT_4);
        }
        if act_export_log {
            self.export_active_session_log();
        }
    }

    fn resolve_active_session(&self) -> Option<u64> {
        if let Some(id) = self.active_session {
            if self.sessions.iter().any(|s| s.id == id) {
                return Some(id);
            }
        }
        self.sessions.last().map(|s| s.id)
    }

    fn terminal_empty_state(&mut self, ui: &mut Ui, card: Rect) {
        let p = ui.painter_at(card);
        let c = card.center();
        // 单色描边图标，不使用大块蓝底插画
        let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 74.0), Vec2::splat(44.0));
        p.rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.text(tile.center(), Align2::CENTER_CENTER, ">_", font_mono_bold(16.0), TEXT_3);

        p.text(Pos2::new(c.x, c.y - 16.0), Align2::CENTER_CENTER, "还没有终端会话", font_medium(15.5), TEXT);
        p.text(Pos2::new(c.x, c.y + 9.0), Align2::CENTER_CENTER, "打开一个本地终端，或从主机资产连接远程服务器开始工作", font_regular(12.2), TEXT_3);
        let btns_rect = Rect::from_center_size(Pos2::new(c.x, c.y + 56.0), Vec2::new(360.0, 40.0));
        let mut btns = ui.new_child(
            UiBuilder::new()
                .id_salt("term_empty_btns")
                .max_rect(btns_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        btns.set_clip_rect(card);
        btns.spacing_mut().item_spacing.x = 10.0;
        if widgets::btn(&mut btns, "打开本地终端", Some(ph::TERMINAL), BtnKind::Primary, BtnSize::Md, true).clicked() {
            self.start_local_session(None);
        }
        if widgets::btn(&mut btns, "从主机资产连接", Some(ph::HARD_DRIVES), BtnKind::Secondary, BtnSize::Md, true).clicked() {
            self.navigate(Page::Hosts);
        }
        let hint_y = c.y + 124.0;
        p.text(Pos2::new(c.x, hint_y), Align2::CENTER_CENTER, "支持多标签会话 · 本地 Shell 与 SSH 统一管理 · 每个会话独立 VT100 终端", font_regular(11.5), TEXT_4);
    }
}
struct TermPaneOutcome {
    cols: u16,
    rows: u16,
    scrollback: usize,
    screen_empty: bool,
    copy: Option<String>,
    paste: bool,
    clicked: bool,
}

impl App {
    #[allow(clippy::too_many_arguments)]
    fn render_term_pane(&mut self, ui: &mut Ui, rect: Rect, sid: u64, pane_idx: u8, request_focus: bool, can_input: bool) -> TermPaneOutcome {
        let mut out = TermPaneOutcome { cols: 118, rows: 28, scrollback: 0, screen_empty: false, copy: None, paste: false, clicked: false };
        if rect.height() <= 40.0 {
            return out;
        }
        let Some(pos) = self.sessions.iter().position(|s| s.id == sid) else { return out };
        let settings = self.data.settings.clone();
        let theme = crate::terminal::terminal_theme(&settings.term_theme);
        let cursor_on = if settings.cursor_blink {
            ((ui.input(|i| i.time) * 1.4) as i64) % 2 == 0
        } else {
            true
        };
        let mut term_ui = ui.new_child(
            UiBuilder::new()
                .id_salt(("terminal_host", sid, pane_idx))
                .max_rect(rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        term_ui.set_clip_rect(rect);
        let session = &mut self.sessions[pos];
        let result = crate::terminal::render_terminal(
            &mut term_ui,
            ("terminal_view", sid, pane_idx),
            &mut session.terminal,
            &theme,
            settings.term_font_size,
            cursor_on,
        );
        out.cols = result.cols;
        out.rows = result.rows;
        out.scrollback = session.terminal.scrollback;
        out.screen_empty = session.terminal.visible_text().trim().is_empty();
        if let Some((cols, rows)) = result.size_changed {
            if session.status == SessionStatus::Connected {
                session.send_resize(cols, rows);
            }
        }
        if request_focus {
            term_ui.memory_mut(|m| m.request_focus(result.response.id));
        }
        if result.response.clicked() {
            out.clicked = true;
            term_ui.memory_mut(|m| m.request_focus(result.response.id));
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        let has_focus = term_ui.memory(|m| m.has_focus(result.response.id));
        if can_input && has_focus && session.status == SessionStatus::Connected {
            let (copy_sc, paste_sc) = ui.ctx().input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::C),
                    i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::V),
                )
            });
            if copy_sc {
                out.copy = Some(session.terminal.visible_text());
            } else if paste_sc {
                out.paste = true;
            } else {
                let bytes = crate::terminal::terminal_input_from_events(ui.ctx());
                if !bytes.is_empty() {
                    session.send_input(&bytes);
                }
            }
        }
        out
    }
}
