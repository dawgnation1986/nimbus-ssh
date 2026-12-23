use super::*;
use crate::app::*;
use crate::ssh;
use crate::events::NoticeKind;
use crate::remote_ops::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};
use egui_phosphor::regular as ph;

#[derive(Clone, Copy, PartialEq)]
enum MiniStyle {
    Neutral,
    Primary,
    Danger,
}

fn mini_btn(ui: &mut Ui, rect: Rect, label: &str, enabled: bool, style: MiniStyle, salt: impl std::hash::Hash) -> bool {
    let resp = ui.interact(rect, ui.id().with(salt), Sense::click());
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter_at(rect);
    let ht = if enabled { ui.ctx().animate_bool_with_time(resp.id.with("mini_ht"), resp.hovered(), 0.10) } else { 0.0 };
    let (bg, border, fg) = if !enabled {
        (BG_MUTED, BORDER, alpha(TEXT_4, 150))
    } else {
        match style {
            MiniStyle::Primary => (
                widgets::lerp_color(BLUE, BLUE_DARK, ht),
                Color32::TRANSPARENT,
                Color32::WHITE,
            ),
            MiniStyle::Danger => (
                widgets::lerp_color(BG_CARD, RED_BG, ht),
                widgets::lerp_color(alpha(RED, 80), alpha(RED, 150), ht),
                widgets::lerp_color(TEXT_2, RED_DARK, ht.max(0.35)),
            ),
            MiniStyle::Neutral => (
                widgets::lerp_color(BG_CARD, BG_MUTED, ht),
                widgets::lerp_color(BORDER, BORDER_STRONG, ht),
                widgets::lerp_color(TEXT_2, TEXT, ht),
            ),
        }
    };
    if style == MiniStyle::Primary && enabled {
        p.rect_filled(rect, CornerRadius::same(5), bg);
    } else {
        p.rect(rect, CornerRadius::same(5), bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
    }
    p.text(rect.center(), Align2::CENTER_CENTER, label, font_medium(11.2), fg);
    enabled && resp.clicked()
}

fn ops_loading_card(ui: &mut Ui, height: f32, title: &str, subtitle: &str) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let c = rect.center();
    widgets::paint_spinner(&p, Pos2::new(c.x, c.y - 16.0), 19.0, 3.4, BLUE, alpha(BLUE, 30), ui.input(|i| i.time));
    p.text(Pos2::new(c.x, c.y + 24.0), Align2::CENTER_CENTER, title, font_medium(13.5), TEXT_2);
    if !subtitle.is_empty() {
        p.text(Pos2::new(c.x, c.y + 46.0), Align2::CENTER_CENTER, subtitle, font_regular(11.8), TEXT_3);
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

fn ops_error_card(ui: &mut Ui, title: &str, message: &str, hint: &str, retry_label: &str) -> bool {
    let mut retry = false;
    let w = ui.available_width();
    egui::Frame {
        inner_margin: egui::Margin::symmetric(24, 20),
        outer_margin: egui::Margin::ZERO,
        fill: BG_CARD,
        stroke: Stroke::new(1.0_f32, BORDER),
        corner_radius: CornerRadius::same(6),
        shadow: egui::epaint::Shadow::NONE,
    }
    .show(ui, |ui| {
        ui.set_width((w - 50.0).max(260.0));
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| {
            widgets::icon_widget(ui, ph::WARNING_CIRCLE, 18.0, RED);
            ui.add_space(4.0);
            widgets::text_bold(ui, title, 14.5, TEXT);
        });
        egui::Frame {
            inner_margin: egui::Margin::symmetric(12, 10),
            outer_margin: egui::Margin::ZERO,
            fill: RED_BG,
            stroke: Stroke::new(1.0_f32, alpha(RED, 70)),
            corner_radius: CornerRadius::same(4),
            shadow: egui::epaint::Shadow::NONE,
        }
        .show(ui, |ui| {
            ui.set_width((w - 78.0).max(220.0));
            ui.add(egui::Label::new(egui::RichText::new(message).font(font_mono(11.6)).color(RED_DARK)).wrap());
        });
        if !hint.is_empty() {
            widgets::text_wrap(ui, hint, 12.0, TEXT_3);
        }
        ui.add_space(2.0);
        if widgets::btn(ui, retry_label, Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
            retry = true;
        }
    });
    retry
}

fn auto_selected_session(app: &App, current: Option<u64>) -> Option<u64> {
    let alive = |id: u64| app.sessions.iter().any(|s| s.id == id && s.is_ssh() && s.is_connected());
    current.filter(|id| alive(*id)).or_else(|| app.active_connected_ssh())
}

impl App {
    // ------------------------- 服务管理 -------------------------

    pub fn sync_services(&mut self) {
        let chosen = auto_selected_session(self, self.services.session_id);
        if chosen != self.services.session_id {
            self.services = ServicesState { session_id: chosen, ..Default::default() };
        }
        let Some(id) = self.services.session_id else { return };
        if self.services.loaded || self.services.loading {
            return;
        }
        let Some(handle) = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.shared.as_ref())
            .and_then(|sh| sh.handle())
        else {
            return;
        };
        self.services.loading = true;
        self.services.error = None;
        ssh::fetch_services(self.rt.handle(), handle, id, self.events_tx.clone(), self.ctx.clone());
    }

    pub fn open_service_logs(&mut self, session_id: u64, unit: String) {
        let Some(handle) = self
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .and_then(|s| s.shared.as_ref())
            .and_then(|sh| sh.handle())
        else {
            self.toast(NoticeKind::Error, "SSH 会话已断开，无法读取服务日志");
            return;
        };
        self.log_req_seq += 1;
        let req = self.log_req_seq;
        self.modal = Some(Modal::LogViewer {
            request_id: req,
            title: format!("服务日志 · {unit}"),
            subtitle: "journalctl 最近 160 行 · 通过 SSH 实时读取".into(),
            content: None,
            error: None,
        });
        ssh::fetch_service_logs(self.rt.handle(), handle, req, unit, self.events_tx.clone(), self.ctx.clone());
    }

    pub fn page_services(&mut self, ui: &mut Ui) {
        self.sync_services();
        let ssh_sessions: Vec<(u64, String, String)> = self
            .sessions
            .iter()
            .filter(|s| s.is_ssh() && s.is_connected())
            .map(|s| (s.id, s.host_name.clone(), s.endpoint()))
            .collect();
        let current_id = self.services.session_id;
        let loading = self.services.loading;

        let mut open_hosts = false;
        let mut refresh_clicked = false;
        let mut switch_to: Option<u64> = None;
        page_header(ui, "服务管理", Page::Services.subtitle(), |ui| {
            if ssh_sessions.is_empty() {
                if widgets::btn(ui, "前往主机资产", Some(ph::HARD_DRIVES), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                    open_hosts = true;
                }
            } else {
                if widgets::btn(ui, "刷新列表", Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, current_id.is_some() && !loading).clicked() {
                    refresh_clicked = true;
                }
                let selected_text = current_id
                    .and_then(|id| ssh_sessions.iter().find(|s| s.0 == id))
                    .map(|s| format!("{} · {}", s.1, s.2))
                    .unwrap_or_else(|| "选择 SSH 会话".into());
                egui::ComboBox::from_id_salt("services_session_select")
                    .width(240.0)
                    .selected_text(egui::RichText::new(selected_text).font(font_regular(12.3)).color(TEXT))
                    .show_ui(ui, |ui| {
                        for (id, name, ep) in &ssh_sessions {
                            if ui.selectable_label(current_id == Some(*id), format!("{name} · {ep}")).clicked() {
                                switch_to = Some(*id);
                            }
                        }
                    });
                if loading {
                    widgets::spinner(ui, 14.0, BLUE);
                }
            }
        });
        if open_hosts {
            self.navigate(Page::Hosts);
        }
        if refresh_clicked {
            self.services.loaded = false;
            self.services.loading = false;
            self.services.error = None;
            self.services.pending = None;
            self.sync_services();
        }
        if let Some(id) = switch_to {
            if self.services.session_id != Some(id) {
                self.services = ServicesState { session_id: Some(id), ..Default::default() };
                self.sync_services();
            }
        }
        ui.add_space(4.0);

        if ssh_sessions.is_empty() {
            let mut open_new = false;
            empty_card(
                ui,
                470.0,
                ph::LIST_CHECKS,
                "连接一台主机，管理 systemd 服务",
                "建立 SSH 会话后，可查看远端 systemd 服务列表、启动、停止、重启并读取 journalctl 日志。目标主机需要使用 systemd，且当前 SSH 用户具备管理权限。",
                |ui| {
                    if widgets::btn(ui, "前往主机资产", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                        open_hosts = true;
                    }
                    if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        open_new = true;
                    }
                },
            );
            if open_hosts {
                self.navigate(Page::Hosts);
            }
            if open_new {
                self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
            }
            return;
        }

        let session_ep = current_id
            .and_then(|id| ssh_sessions.iter().find(|s| s.0 == id))
            .map(|s| s.2.clone())
            .unwrap_or_default();

        if !self.services.loaded {
            if let Some(err) = self.services.error.clone() {
                let friendly = friendly_systemd_error(&err);
                let retry = ops_error_card(
                    ui,
                    "无法读取远端 systemd 服务",
                    &friendly,
                    "服务管理依赖远端 systemctl 与 journalctl；容器环境可能需要 systemd 镜像，普通 VPS 请确认以 systemd 引导且当前 SSH 用户可以执行 systemctl。",
                    "重试读取",
                );
                if retry {
                    self.services.loaded = false;
                    self.services.loading = false;
                    self.services.error = None;
                    self.sync_services();
                }
            } else {
                ops_loading_card(ui, 420.0, "正在读取 systemd 服务列表…", &format!("通过 SSH 在远端执行 systemctl list-units · {session_ep}"));
            }
            return;
        }

        let items = self.services.items.clone();
        let total = items.len();
        let running = items.iter().filter(|s| s.is_running()).count();
        let failed = items.iter().filter(|s| s.is_failed()).count();
        let stopped = total.saturating_sub(running + failed);
        let filter = match self.services.filter.as_str() {
            "running" | "failed" | "stopped" => self.services.filter.clone(),
            _ => "all".to_string(),
        };
        if self.services.filter != filter {
            self.services.filter = filter.clone();
        }

        ui.horizontal(|ui| {
            widgets::input(ui, "services_search", &mut self.services.search, "搜索服务名称或描述", 310.0, 36.0, Some(ph::MAGNIFYING_GLASS));
            ui.add_space(4.0);
            for (key, label, count) in [
                ("all", "全部", total),
                ("running", "运行中", running),
                ("failed", "失败", failed),
                ("stopped", "已停止", stopped),
            ] {
                if widgets::chip(ui, &format!("{label}  {count}"), filter == key).clicked() {
                    self.services.filter = key.into();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::text(ui, "systemctl list-units", 11.2, TEXT_4);
            });
        });
        ui.add_space(10.0);

        let q = self.services.search.trim().to_lowercase();
        let filtered: Vec<ServiceInfo> = items
            .iter()
            .filter(|s| match filter.as_str() {
                "running" => s.is_running(),
                "failed" => s.is_failed(),
                "stopped" => !s.is_running() && !s.is_failed(),
                _ => true,
            })
            .filter(|s| q.is_empty() || format!("{} {} {}", s.unit, s.description, s.active).to_lowercase().contains(&q))
            .cloned()
            .collect();

        if filtered.is_empty() {
            let mut clear = false;
            empty_card(
                ui,
                320.0,
                if total == 0 { ph::LIST_CHECKS } else { ph::MAGNIFYING_GLASS },
                if total == 0 { "远端没有返回 systemd 服务" } else { "没有匹配的服务" },
                if total == 0 { "systemctl 返回了空列表；请确认目标主机使用 systemd 引导。" } else { "换个关键词，或切换状态筛选查看其他服务。" },
                |ui| {
                    if widgets::btn(ui, "清除筛选条件", Some(ph::X), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        clear = true;
                    }
                },
            );
            if clear {
                self.services.search.clear();
                self.services.filter = "all".into();
            }
            return;
        }

        let w = ui.available_width();
        let panel_h = (ui.ctx().screen_rect().height() - ui.cursor().top() - 24.0).clamp(420.0, 920.0);
        let card_top = ui.cursor().top();
        let (card, _) = ui.allocate_exact_size(Vec2::new(w, panel_h), Sense::hover());
        let p = ui.painter_at(card);
        p.rect(card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let head_h = 34.0;
        let foot_h = 30.0;
        let head = Rect::from_min_size(card.min, Vec2::new(w, head_h));
        p.rect_filled(head, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, BG_MUTED);
        p.line_segment([Pos2::new(head.left(), head.bottom() - 0.5), Pos2::new(head.right(), head.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));

        let actions_w = 4.0 * 52.0 + 3.0 * 6.0;
        let actions_left = card.right() - 16.0 - actions_w;
        let status_right = actions_left - 16.0;
        let status_left = status_right - 86.0;
        p.text(Pos2::new(head.left() + 18.0, head.center().y), Align2::LEFT_CENTER, "服务", font_medium(11.0), TEXT_4);
        p.text(Pos2::new((status_left + status_right) * 0.5, head.center().y), Align2::CENTER_CENTER, "状态", font_medium(11.0), TEXT_4);
        p.text(Pos2::new(actions_left + actions_w * 0.5, head.center().y), Align2::CENTER_CENTER, "操作", font_medium(11.0), TEXT_4);

        let list_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, head.bottom()), Pos2::new(card.right() - 1.0, card.bottom() - foot_h));
        let mut list_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("services_list_area")
                .max_rect(list_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        list_ui.set_clip_rect(list_rect);
        let pending = self.services.pending.clone();
        let mut action: Option<(String, String)> = None;
        let mut log_req: Option<String> = None;
        let row_h = 52.0;
        let view_h = list_rect.height();

        egui::ScrollArea::vertical()
            .id_salt("services_scroll")
            .auto_shrink([false, false])
            .show(&mut list_ui, |ui| {
                for (idx, s) in filtered.iter().enumerate() {
                    let (rrect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
                    let rp = ui.painter_at(rrect);
                    if idx % 2 == 1 {
                        rp.rect_filled(rrect, CornerRadius::same(0), alpha(BG_MUTED, 130));
                    }
                    if idx > 0 {
                        rp.line_segment(
                            [Pos2::new(rrect.left() + 14.0, rrect.top()), Pos2::new(rrect.right() - 14.0, rrect.top())],
                            Stroke::new(1.0_f32, alpha(BORDER, 160)),
                        );
                    }
                    let (badge_text, badge_fg, badge_bg) = s.badge();
                    let this_pending = pending.as_ref().map(|v| v.ends_with(&format!(":{s}", s = s.unit))).unwrap_or(false);
                    if this_pending {
                        widgets::paint_spinner(
                            &rp,
                            Pos2::new(status_left - 10.0, rrect.center().y),
                            6.0,
                            2.0,
                            BLUE,
                            alpha(BLUE, 35),
                            ui.input(|i| i.time),
                        );
                    }
                    let unit_max = (status_left - 16.0 - (rrect.left() + 18.0)).max(120.0);
                    let unit_text = crate::shell::truncate_text(ui, &s.unit, font_medium(12.6), unit_max);
                    rp.text(Pos2::new(rrect.left() + 18.0, rrect.center().y - 9.0), Align2::LEFT_CENTER, unit_text, font_medium(12.6), TEXT);
                    let desc = if s.description.is_empty() { "（无描述）".to_string() } else { s.description.clone() };
                    let desc_text = crate::shell::truncate_text(ui, &desc, font_regular(11.0), unit_max);
                    rp.text(Pos2::new(rrect.left() + 18.0, rrect.center().y + 9.5), Align2::LEFT_CENTER, desc_text, font_regular(11.0), TEXT_3);

                    let badge_rect = Rect::from_center_size(Pos2::new((status_left + status_right) * 0.5, rrect.center().y), Vec2::new(72.0, 22.0));
                    rp.rect_filled(badge_rect, CornerRadius::same(4), badge_bg);
                    rp.text(badge_rect.center(), Align2::CENTER_CENTER, badge_text, font_medium(10.8), badge_fg);

                    // 操作按钮：日志 / 启动 / 停止 / 重启（从左到右）
                    let labels = ["日志", "启动", "停止", "重启"];
                    for (i, label) in labels.iter().enumerate() {
                        let rect = Rect::from_center_size(
                            Pos2::new(actions_left + 26.0 + i as f32 * 58.0, rrect.center().y),
                            Vec2::new(52.0, 26.0),
                        );
                        let (enabled, style) = match i {
                            0 => (pending.is_none(), MiniStyle::Neutral),
                            1 => (pending.is_none() && !s.is_running(), MiniStyle::Neutral),
                            2 => (pending.is_none() && (s.is_running() || s.is_active()), MiniStyle::Danger),
                            3 => (pending.is_none() && (s.is_running() || s.is_active() || s.is_failed()), MiniStyle::Neutral),
                            _ => (false, MiniStyle::Neutral),
                        };
                        if mini_btn(ui, rect, label, enabled, style, ("svc_btn", s.unit.as_str(), i)) {
                            match i {
                                0 => log_req = Some(s.unit.clone()),
                                1 => action = Some(("start".into(), s.unit.clone())),
                                2 => action = Some(("stop".into(), s.unit.clone())),
                                3 => action = Some(("restart".into(), s.unit.clone())),
                                _ => {}
                            }
                        }
                    }
                }
                ui.add_space(6.0);
            });

        // 滚动条提示（列表超过一屏时）
        let content_h = filtered.len() as f32 * row_h;
        if content_h > view_h {
            let frac = (view_h / content_h).clamp(0.05, 1.0);
            let bar_h = (view_h * frac).max(28.0);
            ui.put(Rect::from_min_size(Pos2::new(card.right() - 5.0, list_rect.top() + 2.0), Vec2::new(3.0, bar_h)), egui::Label::new(""));
        }
        let _ = card_top;

        let foot = Rect::from_min_max(Pos2::new(card.left() + 1.0, card.bottom() - foot_h), Pos2::new(card.right() - 1.0, card.bottom() - 1.0));
        p.rect_filled(foot, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, BG_MUTED);
        p.line_segment([Pos2::new(foot.left(), foot.top() + 0.5), Pos2::new(foot.right(), foot.top() + 0.5)], Stroke::new(1.0_f32, BORDER));
        p.text(
            Pos2::new(foot.left() + 14.0, foot.center().y),
            Align2::LEFT_CENTER,
            format!("共 {total} 个服务 · 显示 {} 个", filtered.len()),
            font_regular(11.0),
            TEXT_3,
        );
        p.text(
            Pos2::new(foot.right() - 14.0, foot.center().y),
            Align2::RIGHT_CENTER,
            "控制服务需要 root 或 polkit 授权",
            font_regular(10.8),
            TEXT_4,
        );

        if let Some(unit) = log_req {
            if let Some(sid) = self.services.session_id {
                self.open_service_logs(sid, unit);
            }
        }
        if let Some((verb, unit)) = action {
            let Some(sid) = self.services.session_id else { return };
            let Some(handle) = self
                .sessions
                .iter()
                .find(|s| s.id == sid)
                .and_then(|s| s.shared.as_ref())
                .and_then(|sh| sh.handle())
            else {
                self.toast(NoticeKind::Error, "SSH 会话已断开");
                return;
            };
            let label = match verb.as_str() {
                "start" => "启动",
                "stop" => "停止",
                "restart" => "重启",
                _ => "操作",
            };
            self.services.pending = Some(format!("{verb}:{unit}"));
            self.toast(NoticeKind::Info, format!("正在{label}服务 {unit}…"));
            ssh::service_action(self.rt.handle(), handle, sid, unit, verb, self.events_tx.clone(), self.ctx.clone());
        }
    }

    // ------------------------- Docker 容器 -------------------------

    pub fn sync_docker(&mut self) {
        let chosen = auto_selected_session(self, self.docker.session_id);
        if chosen != self.docker.session_id {
            self.docker = DockerState { session_id: chosen, ..Default::default() };
        }
        let Some(id) = self.docker.session_id else { return };
        if self.docker.loaded || self.docker.loading {
            return;
        }
        let Some(handle) = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.shared.as_ref())
            .and_then(|sh| sh.handle())
        else {
            return;
        };
        self.docker.loading = true;
        self.docker.error = None;
        ssh::fetch_docker(self.rt.handle(), handle, id, self.events_tx.clone(), self.ctx.clone());
    }

    pub fn open_docker_logs(&mut self, session_id: u64, container_id: String, container_name: String) {
        let Some(handle) = self
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .and_then(|s| s.shared.as_ref())
            .and_then(|sh| sh.handle())
        else {
            self.toast(NoticeKind::Error, "SSH 会话已断开，无法读取容器日志");
            return;
        };
        self.log_req_seq += 1;
        let req = self.log_req_seq;
        self.modal = Some(Modal::LogViewer {
            request_id: req,
            title: format!("容器日志 · {container_name}"),
            subtitle: "docker logs 最近 200 行 · 通过 SSH 实时读取".into(),
            content: None,
            error: None,
        });
        ssh::fetch_docker_logs(self.rt.handle(), handle, req, container_id, self.events_tx.clone(), self.ctx.clone());
    }

    pub fn page_docker(&mut self, ui: &mut Ui) {
        self.sync_docker();
        let ssh_sessions: Vec<(u64, String, String)> = self
            .sessions
            .iter()
            .filter(|s| s.is_ssh() && s.is_connected())
            .map(|s| (s.id, s.host_name.clone(), s.endpoint()))
            .collect();
        let current_id = self.docker.session_id;
        let loading = self.docker.loading;

        let mut open_hosts = false;
        let mut refresh_clicked = false;
        let mut switch_to: Option<u64> = None;
        page_header(ui, "Docker 容器", Page::Docker.subtitle(), |ui| {
            if ssh_sessions.is_empty() {
                if widgets::btn(ui, "前往主机资产", Some(ph::HARD_DRIVES), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                    open_hosts = true;
                }
            } else {
                if widgets::btn(ui, "刷新列表", Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, current_id.is_some() && !loading).clicked() {
                    refresh_clicked = true;
                }
                let selected_text = current_id
                    .and_then(|id| ssh_sessions.iter().find(|s| s.0 == id))
                    .map(|s| format!("{} · {}", s.1, s.2))
                    .unwrap_or_else(|| "选择 SSH 会话".into());
                egui::ComboBox::from_id_salt("docker_session_select")
                    .width(240.0)
                    .selected_text(egui::RichText::new(selected_text).font(font_regular(12.3)).color(TEXT))
                    .show_ui(ui, |ui| {
                        for (id, name, ep) in &ssh_sessions {
                            if ui.selectable_label(current_id == Some(*id), format!("{name} · {ep}")).clicked() {
                                switch_to = Some(*id);
                            }
                        }
                    });
                if loading {
                    widgets::spinner(ui, 14.0, BLUE);
                }
            }
        });
        if open_hosts {
            self.navigate(Page::Hosts);
        }
        if refresh_clicked {
            self.docker.loaded = false;
            self.docker.loading = false;
            self.docker.error = None;
            self.docker.pending = None;
            self.sync_docker();
        }
        if let Some(id) = switch_to {
            if self.docker.session_id != Some(id) {
                self.docker = DockerState { session_id: Some(id), ..Default::default() };
                self.sync_docker();
            }
        }
        ui.add_space(4.0);

        if ssh_sessions.is_empty() {
            let mut open_new = false;
            empty_card(
                ui,
                470.0,
                ph::SHIPPING_CONTAINER,
                "连接一台主机，管理 Docker 容器",
                "建立 SSH 会话后，可查看远端 Docker 容器列表、启动、停止、重启并读取容器日志。目标主机需要安装 Docker 且当前 SSH 用户可访问 Docker daemon。",
                |ui| {
                    if widgets::btn(ui, "前往主机资产", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                        open_hosts = true;
                    }
                    if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        open_new = true;
                    }
                },
            );
            if open_hosts {
                self.navigate(Page::Hosts);
            }
            if open_new {
                self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
            }
            return;
        }

        let session_ep = current_id
            .and_then(|id| ssh_sessions.iter().find(|s| s.0 == id))
            .map(|s| s.2.clone())
            .unwrap_or_default();

        if !self.docker.loaded {
            if let Some(err) = self.docker.error.clone() {
                let friendly = friendly_docker_error(&err);
                let retry = ops_error_card(
                    ui,
                    "无法读取远端 Docker 容器",
                    &friendly,
                    "容器管理通过 SSH 执行 docker ps；请确认目标主机已安装 Docker、docker 服务正在运行，并且当前 SSH 用户有权限访问 Docker daemon。",
                    "重试读取",
                );
                if retry {
                    self.docker.loaded = false;
                    self.docker.loading = false;
                    self.docker.error = None;
                    self.sync_docker();
                }
            } else {
                ops_loading_card(ui, 420.0, "正在读取 Docker 容器列表…", &format!("通过 SSH 在远端执行 docker ps -a · {session_ep}"));
            }
            return;
        }

        let items = self.docker.items.clone();
        let total = items.len();
        let running = items.iter().filter(|c| c.is_running()).count();
        let paused = items.iter().filter(|c| c.state.eq_ignore_ascii_case("paused")).count();
        let stopped = total.saturating_sub(running + paused);
        let filter = match self.docker.filter.as_str() {
            "running" | "paused" | "stopped" => self.docker.filter.clone(),
            _ => "all".to_string(),
        };
        if self.docker.filter != filter {
            self.docker.filter = filter.clone();
        }

        ui.horizontal(|ui| {
            widgets::input(ui, "docker_search", &mut self.docker.search, "搜索容器名称、镜像、状态或 ID", 310.0, 36.0, Some(ph::MAGNIFYING_GLASS));
            ui.add_space(4.0);
            for (key, label, count) in [
                ("all", "全部", total),
                ("running", "运行中", running),
                ("paused", "已暂停", paused),
                ("stopped", "已停止", stopped),
            ] {
                if widgets::chip(ui, &format!("{label}  {count}"), filter == key).clicked() {
                    self.docker.filter = key.into();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::text(ui, "docker ps -a", 11.2, TEXT_4);
            });
        });
        ui.add_space(10.0);

        let q = self.docker.search.trim().to_lowercase();
        let filtered: Vec<DockerContainer> = items
            .iter()
            .filter(|c| match filter.as_str() {
                "running" => c.is_running(),
                "paused" => c.state.eq_ignore_ascii_case("paused"),
                "stopped" => !c.is_running() && !c.state.eq_ignore_ascii_case("paused"),
                _ => true,
            })
            .filter(|c| q.is_empty() || format!("{} {} {} {} {}", c.name, c.image, c.status, c.state, c.id).to_lowercase().contains(&q))
            .cloned()
            .collect();

        if filtered.is_empty() {
            let mut clear = false;
            let mut do_refresh = false;
            empty_card(
                ui,
                320.0,
                if total == 0 { ph::SHIPPING_CONTAINER } else { ph::MAGNIFYING_GLASS },
                if total == 0 { "当前主机没有 Docker 容器" } else { "没有匹配的容器" },
                if total == 0 { "远端 docker ps -a 返回了空列表；新建或启动容器后刷新即可看到。" } else { "换个关键词，或切换状态筛选查看其他容器。" },
                |ui| {
                    if total == 0 {
                        if widgets::btn(ui, "刷新列表", Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            do_refresh = true;
                        }
                    } else if widgets::btn(ui, "清除筛选条件", Some(ph::X), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        clear = true;
                    }
                },
            );
            if clear {
                self.docker.search.clear();
                self.docker.filter = "all".into();
            }
            if do_refresh {
                self.docker.loaded = false;
                self.docker.loading = false;
                self.docker.error = None;
                self.sync_docker();
            }
            return;
        }

        let w = ui.available_width();
        let panel_h = (ui.ctx().screen_rect().height() - ui.cursor().top() - 24.0).clamp(420.0, 920.0);
        let (card, _) = ui.allocate_exact_size(Vec2::new(w, panel_h), Sense::hover());
        let p = ui.painter_at(card);
        p.rect(card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let head_h = 34.0;
        let foot_h = 30.0;
        let head = Rect::from_min_size(card.min, Vec2::new(w, head_h));
        p.rect_filled(head, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, BG_MUTED);
        p.line_segment([Pos2::new(head.left(), head.bottom() - 0.5), Pos2::new(head.right(), head.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));

        let actions_w = 4.0 * 52.0 + 3.0 * 6.0;
        let actions_left = card.right() - 16.0 - actions_w;
        let status_right = actions_left - 16.0;
        let status_left = status_right - 150.0;
        p.text(Pos2::new(head.left() + 18.0, head.center().y), Align2::LEFT_CENTER, "容器", font_medium(11.0), TEXT_4);
        p.text(Pos2::new((status_left + status_right) * 0.5, head.center().y), Align2::CENTER_CENTER, "状态", font_medium(11.0), TEXT_4);
        p.text(Pos2::new(actions_left + actions_w * 0.5, head.center().y), Align2::CENTER_CENTER, "操作", font_medium(11.0), TEXT_4);

        let list_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, head.bottom()), Pos2::new(card.right() - 1.0, card.bottom() - foot_h));
        let mut list_ui = ui.new_child(
            UiBuilder::new()
                .id_salt("docker_list_area")
                .max_rect(list_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        list_ui.set_clip_rect(list_rect);
        let pending = self.docker.pending.clone();
        let mut action: Option<(String, String, String)> = None;
        let mut log_req: Option<(String, String)> = None;
        let row_h = 56.0;

        egui::ScrollArea::vertical()
            .id_salt("docker_scroll")
            .auto_shrink([false, false])
            .show(&mut list_ui, |ui| {
                for (idx, c) in filtered.iter().enumerate() {
                    let (rrect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::hover());
                    let rp = ui.painter_at(rrect);
                    if idx % 2 == 1 {
                        rp.rect_filled(rrect, CornerRadius::same(0), alpha(BG_MUTED, 130));
                    }
                    if idx > 0 {
                        rp.line_segment(
                            [Pos2::new(rrect.left() + 14.0, rrect.top()), Pos2::new(rrect.right() - 14.0, rrect.top())],
                            Stroke::new(1.0_f32, alpha(BORDER, 160)),
                        );
                    }
                    let (badge_text, badge_fg, badge_bg) = c.badge();
                    let this_pending = pending.as_ref().map(|v| v.ends_with(&format!(":{}", c.name))).unwrap_or(false);
                    if this_pending {
                        widgets::paint_spinner(
                            &rp,
                            Pos2::new(status_left - 10.0, rrect.center().y),
                            6.0,
                            2.0,
                            BLUE,
                            alpha(BLUE, 35),
                            ui.input(|i| i.time),
                        );
                    }
                    let left_max = (status_left - 14.0 - (rrect.left() + 18.0)).max(140.0);
                    rp.text(Pos2::new(rrect.left() + 28.0, rrect.center().y), Align2::CENTER_CENTER, ph::CUBE, font_regular(14.0), BLUE);
                    let name = crate::shell::truncate_text(ui, &c.name, font_medium(12.6), left_max - 16.0);
                    rp.text(Pos2::new(rrect.left() + 42.0, rrect.center().y - 9.0), Align2::LEFT_CENTER, name, font_medium(12.6), TEXT);
                    let sub = format!("{}  ·  {}", c.image, c.short_id());
                    let sub = crate::shell::truncate_text(ui, &sub, font_regular(10.8), left_max - 16.0);
                    rp.text(Pos2::new(rrect.left() + 42.0, rrect.center().y + 10.0), Align2::LEFT_CENTER, sub, font_regular(10.8), TEXT_3);

                    let cx = (status_left + status_right) * 0.5;
                    let badge_rect = Rect::from_center_size(Pos2::new(cx, rrect.center().y - 9.0), Vec2::new(72.0, 22.0));
                    rp.rect_filled(badge_rect, CornerRadius::same(4), badge_bg);
                    rp.text(badge_rect.center(), Align2::CENTER_CENTER, badge_text, font_medium(10.8), badge_fg);
                    let st = crate::shell::truncate_text(ui, &c.status, font_regular(10.2), 142.0);
                    rp.text(Pos2::new(cx, rrect.center().y + 12.0), Align2::CENTER_CENTER, st, font_regular(10.2), TEXT_4);

                    let labels = ["日志", "启动", "停止", "重启"];
                    for (i, label) in labels.iter().enumerate() {
                        let rect = Rect::from_center_size(
                            Pos2::new(actions_left + 26.0 + i as f32 * 58.0, rrect.center().y),
                            Vec2::new(52.0, 26.0),
                        );
                        let (enabled, style) = match i {
                            0 => (pending.is_none(), MiniStyle::Neutral),
                            1 => (pending.is_none() && !c.is_running() && !c.state.eq_ignore_ascii_case("paused"), MiniStyle::Neutral),
                            2 => (pending.is_none() && (c.is_running() || c.state.eq_ignore_ascii_case("paused")), MiniStyle::Danger),
                            3 => (pending.is_none(), MiniStyle::Neutral),
                            _ => (false, MiniStyle::Neutral),
                        };
                        if mini_btn(ui, rect, label, enabled, style, ("docker_btn", c.name.as_str(), i)) {
                            match i {
                                0 => log_req = Some((c.id.clone(), c.name.clone())),
                                1 => action = Some(("start".into(), c.id.clone(), c.name.clone())),
                                2 => action = Some(("stop".into(), c.id.clone(), c.name.clone())),
                                3 => action = Some(("restart".into(), c.id.clone(), c.name.clone())),
                                _ => {}
                            }
                        }
                    }
                }
                ui.add_space(6.0);
            });

        let foot = Rect::from_min_max(Pos2::new(card.left() + 1.0, card.bottom() - foot_h), Pos2::new(card.right() - 1.0, card.bottom() - 1.0));
        p.rect_filled(foot, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, BG_MUTED);
        p.line_segment([Pos2::new(foot.left(), foot.top() + 0.5), Pos2::new(foot.right(), foot.top() + 0.5)], Stroke::new(1.0_f32, BORDER));
        p.text(
            Pos2::new(foot.left() + 14.0, foot.center().y),
            Align2::LEFT_CENTER,
            format!("共 {total} 个容器 · 显示 {} 个", filtered.len()),
            font_regular(11.0),
            TEXT_3,
        );
        p.text(
            Pos2::new(foot.right() - 14.0, foot.center().y),
            Align2::RIGHT_CENTER,
            "容器控制需要访问 Docker daemon 的权限",
            font_regular(10.8),
            TEXT_4,
        );

        if let Some((cid, name)) = log_req {
            if let Some(sid) = self.docker.session_id {
                self.open_docker_logs(sid, cid, name);
            }
        }
        if let Some((verb, cid, name)) = action {
            let Some(sid) = self.docker.session_id else { return };
            let Some(handle) = self
                .sessions
                .iter()
                .find(|s| s.id == sid)
                .and_then(|s| s.shared.as_ref())
                .and_then(|sh| sh.handle())
            else {
                self.toast(NoticeKind::Error, "SSH 会话已断开");
                return;
            };
            let label = match verb.as_str() {
                "start" => "启动",
                "stop" => "停止",
                "restart" => "重启",
                _ => "操作",
            };
            self.docker.pending = Some(format!("{verb}:{name}"));
            self.toast(NoticeKind::Info, format!("正在{label}容器 {name}…"));
            ssh::docker_action(self.rt.handle(), handle, sid, cid, name, verb, self.events_tx.clone(), self.ctx.clone());
        }
    }
}