use super::*;
use crate::app::*;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use chrono::Datelike;
use eframe::egui::{
    self, Align, Align2, CornerRadius, CursorIcon, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2,
};
use egui_phosphor::regular as ph;

#[derive(Default)]
struct DashActions {
    connect_id: Option<String>,
    edit_id: Option<String>,
    new_host: bool,
    show_all_hosts: bool,
}

impl App {
    pub fn page_dashboard(&mut self, ui: &mut Ui) {
        let mut new_host = false;
        let now = chrono::Local::now();
        let weekday = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"]
            [now.weekday().num_days_from_monday() as usize];
        let date_text = format!("{}月{}日 · {}", now.month(), now.day(), weekday);
        page_header(ui, "工作台", Page::Dashboard.subtitle(), |ui| {
            ui.add_space(4.0);
            widgets::icon_widget(ui, ph::CALENDAR_BLANK, 14.0, TEXT_3);
            widgets::text(ui, date_text.clone(), 12.0, TEXT_3);
            ui.add_space(10.0);
            if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                new_host = true;
            }
        });
        if new_host {
            self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
        }
        ui.add_space(6.0);

        self.dashboard_hero(ui);
        ui.add_space(14.0);
        self.dashboard_stats(ui);
        ui.add_space(14.0);
        self.dashboard_bottom(ui);
    }

    fn dashboard_hero(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let hero_h = 152.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, hero_h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);

        let show_side = w >= 960.0;
        let side_w = 282.0;
        let left_w = if show_side { w - 40.0 - side_w - 28.0 } else { w - 40.0 };
        let left_rect = Rect::from_min_size(Pos2::new(rect.left() + 20.0, rect.top() + 14.0), Vec2::new(left_w, hero_h - 26.0));
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt("hero_left")
                .max_rect(left_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        child.set_clip_rect(rect);
        child.spacing_mut().item_spacing.y = 0.0;

        // 标题行：纯文本小标题，不使用彩色胶囊
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            widgets::icon_widget(ui, ph::LIGHTNING, 13.0, BLUE);
            widgets::text_medium(ui, "快速连接", 12.5, TEXT);
            ui.add_space(4.0);
            widgets::text(ui, "直接连接远程主机，会话不会自动保存", 11.0, TEXT_4);
        });
        child.add_space(11.0);

        let gap = 8.0;
        let port_w = 64.0;
        let user_w = 108.0;
        let auth_w = 88.0;
        let btn_w = 86.0;
        let host_w = (left_w - port_w - user_w - auth_w - btn_w - gap * 4.0).max(140.0);
        let input_h = 34.0;

        // 字段标签
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (label, fw) in [("主机地址", host_w), ("端口", port_w), ("用户名", user_w), ("认证方式", auth_w)] {
                let (r, _) = ui.allocate_exact_size(Vec2::new(fw, 16.0), Sense::hover());
                ui.painter().text(Pos2::new(r.left() + 1.0, r.center().y), Align2::LEFT_CENTER, label, font_regular(11.0), TEXT_3);
            }
        });
        child.add_space(5.0);

        let mut connect_now = false;
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            widgets::input(ui, "quick_host", &mut self.quick.host, "主机地址或 IP", host_w, input_h, None);
            widgets::input(ui, "quick_port", &mut self.quick.port, "22", port_w, input_h, None);
            widgets::input(ui, "quick_user", &mut self.quick.user, "用户名", user_w, input_h, None);
            egui::ComboBox::from_id_salt("quick_auth_combo")
                .width(auth_w)
                .height(200.0)
                .selected_text(egui::RichText::new(self.quick.auth.short()).font(font_regular(12.5)).color(TEXT))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.quick.auth, AuthMethod::Password, "密码认证");
                    ui.selectable_value(&mut self.quick.auth, AuthMethod::PrivateKey, "密钥认证");
                });
            if widgets::btn_sized(ui, "连接", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true, btn_w).clicked() {
                connect_now = true;
            }
        });
        child.add_space(12.0);
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            widgets::icon_widget(ui, ph::SHIELD_CHECK, 12.5, TEXT_3);
            widgets::text(ui, "首次连接记录主机指纹，凭据仅保存在本机", 11.0, TEXT_3);
            ui.add_space(4.0);
            widgets::text(ui, "·", 11.0, TEXT_4);
            widgets::text(ui, "Ctrl K 打开命令面板", 11.0, TEXT_4);
        });
        let enter = child.input(|i| i.key_pressed(egui::Key::Enter));
        if connect_now || (enter && !self.quick.host.trim().is_empty()) {
            self.quick_connect();
        }

        if show_side {
            // 右侧连接说明：纯文本层级，不使用嵌套卡片和图标色块
            let divider_x = rect.right() - 20.0 - side_w - 14.0;
            p.line_segment(
                [Pos2::new(divider_x, rect.top() + 18.0), Pos2::new(divider_x, rect.bottom() - 18.0)],
                Stroke::new(1.0_f32, BORDER),
            );
            let sx = divider_x + 18.0;
            p.text(Pos2::new(sx, rect.top() + 30.0), Align2::LEFT_CENTER, "连接流程", font_medium(11.0), TEXT_4);
            p.text(Pos2::new(sx, rect.top() + 58.0), Align2::LEFT_CENTER, "本机  →  SSH 加密通道  →  远程主机", font_medium(12.2), TEXT_2);
            p.text(Pos2::new(sx, rect.top() + 82.0), Align2::LEFT_CENTER, "SSH-2 密钥交换与主机指纹校验", font_regular(11.0), TEXT_3);
            p.line_segment(
                [Pos2::new(sx, rect.top() + 100.0), Pos2::new(rect.right() - 20.0, rect.top() + 100.0)],
                Stroke::new(1.0_f32, BORDER),
            );
            p.text(Pos2::new(sx, rect.top() + 116.0), Align2::LEFT_CENTER, "凭据不会离开本机，终端与 SFTP 共用同一会话", font_regular(11.0), TEXT_4);
        }
    }

    fn quick_connect(&mut self) {
        let host_addr = self.quick.host.trim().to_string();
        if host_addr.is_empty() {
            self.toast(crate::events::NoticeKind::Error, "请输入主机地址");
            return;
        }
        let port: u16 = self.quick.port.trim().parse().unwrap_or(0);
        if port == 0 {
            self.toast(crate::events::NoticeKind::Error, "端口必须是 1 - 65535 之间的数字");
            return;
        }
        let username = self.quick.user.trim().to_string();
        if username.is_empty() {
            self.toast(crate::events::NoticeKind::Error, "请输入登录用户名");
            return;
        }
        if let Some(existing) = self
            .data
            .hosts
            .iter()
            .find(|h| h.host == host_addr && h.port == port && h.username == username)
            .cloned()
        {
            self.connect_profile(existing, None, false, true);
            return;
        }
        let profile = HostProfile {
            id: String::new(),
            name: host_addr.clone(),
            group: "未分组".into(),
            host: host_addr,
            port,
            username,
            auth: self.quick.auth.clone(),
            password: None,
            key_path: if self.quick.auth == AuthMethod::PrivateKey { Some("~/.ssh/id_ed25519".into()) } else { None },
            passphrase: None,
            remember_secret: false,
            tags: Vec::new(),
            note: String::new(),
            color: "blue".into(),
            last_used: None,
            created_at: now_ts(),
            jump_host_id: String::new(),
        };
        self.connect_profile(profile, None, true, true);
    }

    fn dashboard_stats(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let active = self.sessions.iter().filter(|s| s.status == SessionStatus::Connected || s.status == SessionStatus::Connecting).count();
        let running = self
            .tunnel_runtime
            .values()
            .filter(|r| matches!(r.state, TunnelState::Running | TunnelState::Connecting))
            .count();
        let groups = self.data.groups().len();
        let tunnel_total = self.data.tunnels.len();
        let snippet_total = self.data.snippets.len();
        let local_count = self.sessions.iter().filter(|s| s.kind == SessionKind::Local).count();
        let ssh_count = self.sessions.iter().filter(|s| s.kind == SessionKind::Ssh).count();

        let h = 70.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
        ui.painter().rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let cell_w = w / 4.0;
        let cells = [
            (ph::HARD_DRIVES, "主机资产", format!("{}", self.data.hosts.len()), format!("{} 个分组", groups)),
            (ph::TERMINAL_WINDOW, "活跃会话", format!("{active}"), format!("{} SSH / {} 本地", ssh_count, local_count)),
            (ph::PLUGS_CONNECTED, "端口转发", format!("{running} / {tunnel_total}"), "运行中 / 全部".to_string()),
            (ph::CODE, "代码片段", format!("{snippet_total}"), "已保存命令".to_string()),
        ];
        for (i, (icon, label, value, caption)) in cells.iter().enumerate() {
            let cell = Rect::from_min_size(Pos2::new(rect.left() + cell_w * i as f32, rect.top()), Vec2::new(cell_w, h));
            if i > 0 {
                ui.painter().line_segment(
                    [Pos2::new(cell.left(), cell.top() + 14.0), Pos2::new(cell.left(), cell.bottom() - 14.0)],
                    Stroke::new(1.0_f32, BORDER),
                );
            }
            let mut child = ui.new_child(
                UiBuilder::new()
                    .id_salt(("dash_stat", i))
                    .max_rect(cell)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            child.set_clip_rect(cell);
            stat_cell_content(&mut child, cell_w, h, icon, label, value, caption);
        }
    }

    fn dashboard_bottom(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let gap = 14.0;
        let split = w >= 1020.0;
        let right_w = 344.0;
        let left_w = if split { w - right_w - gap } else { w };
        let mut act = DashActions::default();

        if split {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                self.dash_hosts_card(ui, left_w, &mut act);
                self.dash_activity_card(ui, right_w);
            });
        } else {
            self.dash_hosts_card(ui, left_w, &mut act);
            ui.add_space(gap);
            self.dash_activity_card(ui, w);
        }

        if act.show_all_hosts {
            self.navigate(Page::Hosts);
        } else if let Some(id) = act.connect_id {
            self.connect_host_by_id(&id, true);
        } else if let Some(id) = act.edit_id {
            if let Some(host) = self.data.host_by_id(&id).cloned() {
                self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, Some(&host))));
            }
        } else if act.new_host {
            self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
        }
    }

    fn dash_hosts_card(&self, ui: &mut Ui, width: f32, act: &mut DashActions) {
        egui::Frame {
            inner_margin: Margin::same(0),
            outer_margin: Margin::ZERO,
            fill: BG_CARD,
            stroke: Stroke::new(1.0_f32, BORDER),
            corner_radius: CornerRadius::same(6),
            shadow: egui::epaint::Shadow::NONE,
        }
        .show(ui, |ui| {
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(width);
                ui.set_min_width(width);
                let header_h = 44.0;
                let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, header_h), Sense::hover());
                ui.painter().text(
                    Pos2::new(hrect.left() + 16.0, hrect.center().y),
                    Align2::LEFT_CENTER,
                    "主机资产",
                    font_medium(13.5),
                    TEXT,
                );
                let all_rect = Rect::from_min_size(Pos2::new(hrect.right() - 96.0, hrect.center().y - 14.0), Vec2::new(82.0, 28.0));
                let all_resp = ui.interact(all_rect, ui.id().with("dash_all_hosts"), Sense::click());
                let all_ht = ui.ctx().animate_bool_with_time(all_resp.id.with("dash_all_hover"), all_resp.hovered(), 0.10);
                if all_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                ui.painter().text(
                    Pos2::new(all_rect.right() - 14.0, all_rect.center().y),
                    Align2::RIGHT_CENTER,
                    "全部主机",
                    font_regular(12.0),
                    widgets::lerp_color(TEXT_3, BLUE, all_ht),
                );
                ui.painter().text(
                    Pos2::new(all_rect.right() - 2.0, all_rect.center().y),
                    Align2::RIGHT_CENTER,
                    ph::ARROW_RIGHT,
                    font_regular(11.5),
                    widgets::lerp_color(TEXT_4, BLUE, all_ht),
                );
                if all_resp.clicked() {
                    act.show_all_hosts = true;
                }
                widgets::h_line(ui);

                let mut hosts = self.data.hosts.clone();
                hosts.sort_by(|a, b| b.last_used.unwrap_or(0).cmp(&a.last_used.unwrap_or(0)).then(b.created_at.cmp(&a.created_at)));
                hosts.truncate(5);

                if hosts.is_empty() {
                    let (erect, _) = ui.allocate_exact_size(Vec2::new(width, 286.0), Sense::hover());
                    let cx = erect.center().x;
                    let cy = erect.center().y;
                    let tile = Rect::from_center_size(Pos2::new(cx, cy - 44.0), Vec2::splat(38.0));
                    ui.painter().rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                    ui.painter().text(tile.center(), Align2::CENTER_CENTER, ph::HARD_DRIVES, font_regular(18.0), TEXT_3);
                    ui.painter().text(Pos2::new(cx, cy - 2.0), Align2::CENTER_CENTER, "还没有保存主机", font_medium(13.2), TEXT);
                    ui.painter().text(Pos2::new(cx, cy + 19.0), Align2::CENTER_CENTER, "新建主机资产，或在上方快速连接后保存配置", font_regular(11.8), TEXT_3);
                    let btn_rect = Rect::from_center_size(Pos2::new(cx, cy + 56.0), Vec2::new(108.0, 32.0));
                    let mut b = ui.new_child(UiBuilder::new().id_salt("dash_empty_btn").max_rect(btn_rect).layout(Layout::left_to_right(Align::Center)));
                    if widgets::btn(&mut b, "新建主机", Some(ph::PLUS), BtnKind::Primary, BtnSize::Sm, true).clicked() {
                        act.new_host = true;
                    }
                } else {
                    let name_x = 42.0;
                    let addr_x = (width * 0.34).clamp(196.0, 252.0);
                    let group_x = (addr_x + 162.0).min(width - 326.0).max(addr_x + 118.0);
                    let cols_h = 30.0;
                    let (crect, _) = ui.allocate_exact_size(Vec2::new(width, cols_h), Sense::hover());
                    let cp = ui.painter();
                    let y = crect.center().y;
                    cp.text(Pos2::new(crect.left() + name_x, y), Align2::LEFT_CENTER, "主机", font_regular(11.0), TEXT_4);
                    cp.text(Pos2::new(crect.left() + addr_x, y), Align2::LEFT_CENTER, "地址", font_regular(11.0), TEXT_4);
                    cp.text(Pos2::new(crect.left() + group_x, y), Align2::LEFT_CENTER, "分组", font_regular(11.0), TEXT_4);
                    let recent_x = group_x + 92.0;
                    if width >= 660.0 {
                        cp.text(Pos2::new(crect.left() + recent_x, y), Align2::LEFT_CENTER, "最近使用", font_regular(11.0), TEXT_4);
                    }
                    cp.text(Pos2::new(crect.right() - 14.0, y), Align2::RIGHT_CENTER, "操作", font_regular(11.0), TEXT_4);

                    let row_h = 46.0;
                    for (i, h) in hosts.iter().enumerate() {
                        let (rrect, _) = ui.allocate_exact_size(Vec2::new(width, row_h), Sense::hover());
                        let p = ui.painter_at(rrect);
                        let hovered = ui.rect_contains_pointer(rrect);
                        let connect_rect = Rect::from_min_size(Pos2::new(rrect.right() - 92.0, rrect.center().y - 13.0), Vec2::new(52.0, 26.0));
                        let edit_rect = Rect::from_min_size(Pos2::new(rrect.right() - 34.0, rrect.center().y - 13.0), Vec2::new(26.0, 26.0));
                        let row_resp = ui.interact(rrect, ui.id().with(("dash_row", h.id.as_str())), Sense::click());
                        let c_resp = ui.interact(connect_rect, ui.id().with(("dash_conn", h.id.as_str())), Sense::click());
                        let e_resp = ui.interact(edit_rect, ui.id().with(("dash_edit", h.id.as_str())), Sense::click());
                        if c_resp.hovered() || e_resp.hovered() || row_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let ht = ui.ctx().animate_bool_with_time(row_resp.id.with("dash_row_hover"), hovered && !c_resp.hovered() && !e_resp.hovered(), 0.08);
                        if ht > 0.01 {
                            p.rect_filled(rrect, CornerRadius::same(0), alpha(BG_MUTED, (ht * 255.0) as u8));
                        }
                        if i > 0 {
                            p.line_segment([Pos2::new(rrect.left() + 16.0, rrect.top()), Pos2::new(rrect.right() - 16.0, rrect.top())], Stroke::new(1.0_f32, BORDER));
                        }
                        p.text(Pos2::new(rrect.left() + 24.0, rrect.center().y), Align2::CENTER_CENTER, ph::HARD_DRIVES, font_regular(15.0), TEXT_3);
                        let name = crate::shell::truncate_text(ui, &h.name, font_medium(12.8), (addr_x - name_x - 12.0).max(60.0));
                        p.text(Pos2::new(rrect.left() + name_x, rrect.center().y - 7.5), Align2::LEFT_CENTER, name, font_medium(12.8), TEXT);
                        let auth_label = if h.auth == AuthMethod::PrivateKey { "密钥登录" } else { "密码登录" };
                        p.text(Pos2::new(rrect.left() + name_x, rrect.center().y + 8.5), Align2::LEFT_CENTER, auth_label, font_regular(10.8), TEXT_4);
                        let ep_max = (group_x - addr_x - 12.0).max(70.0);
                        let endpoint = crate::shell::truncate_text(ui, &h.endpoint(), font_mono(11.0), ep_max);
                        p.text(Pos2::new(rrect.left() + addr_x, rrect.center().y), Align2::LEFT_CENTER, endpoint, font_mono(11.0), TEXT_2);
                        // 分组以纯文本显示，不使用灰色胶囊
                        let g_max = if width >= 660.0 {
                            (recent_x - group_x - 10.0).max(52.0)
                        } else {
                            (connect_rect.left() - 10.0 - (rrect.left() + group_x)).max(48.0)
                        };
                        let g_label = crate::shell::truncate_text(ui, &h.group, font_regular(11.2), g_max);
                        p.text(Pos2::new(rrect.left() + group_x, rrect.center().y), Align2::LEFT_CENTER, g_label, font_regular(11.2), TEXT_3);
                        if width >= 660.0 {
                            let last = h.last_used.map(relative_time).unwrap_or_else(|| "尚未连接".into());
                            let last_max = (connect_rect.left() - 10.0 - (rrect.left() + recent_x)).max(48.0);
                            let last = crate::shell::truncate_text(ui, &last, font_regular(11.2), last_max);
                            p.text(Pos2::new(rrect.left() + recent_x, rrect.center().y), Align2::LEFT_CENTER, last, font_regular(11.2), TEXT_3);
                        }

                        let c_ht = ui.ctx().animate_bool_with_time(c_resp.id.with("dash_conn_hover"), c_resp.hovered(), 0.10);
                        p.rect(
                            connect_rect,
                            CornerRadius::same(4),
                            widgets::lerp_color(BG_CARD, BG_MUTED, c_ht),
                            Stroke::new(1.0_f32, widgets::lerp_color(BORDER, BORDER_STRONG, c_ht)),
                            StrokeKind::Inside,
                        );
                        p.text(connect_rect.center(), Align2::CENTER_CENTER, "连接", font_medium(11.5), BLUE_DARK);
                        let e_ht = ui.ctx().animate_bool_with_time(e_resp.id.with("dash_edit_hover"), e_resp.hovered(), 0.10);
                        if e_ht > 0.01 {
                            p.rect_filled(edit_rect, CornerRadius::same(4), alpha(BG_MUTED_2, (e_ht * 255.0) as u8));
                        }
                        p.text(edit_rect.center(), Align2::CENTER_CENTER, ph::PENCIL_SIMPLE, font_regular(14.5), widgets::lerp_color(TEXT_3, TEXT, e_ht));

                        if e_resp.clicked() {
                            act.edit_id = Some(h.id.clone());
                        } else if c_resp.clicked() || row_resp.clicked() {
                            act.connect_id = Some(h.id.clone());
                        }
                    }
                    if hosts.len() < 5 {
                        let rest = (5 - hosts.len()) as f32 * row_h;
                        ui.add_space(rest);
                    }
                }
            });
        });
    }

    fn dash_activity_card(&self, ui: &mut Ui, width: f32) {
        egui::Frame {
            inner_margin: Margin::same(0),
            outer_margin: Margin::ZERO,
            fill: BG_CARD,
            stroke: Stroke::new(1.0_f32, BORDER),
            corner_radius: CornerRadius::same(6),
            shadow: egui::epaint::Shadow::NONE,
        }
        .show(ui, |ui| {
            ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(width);
                ui.set_min_width(width);
                let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::hover());
                ui.painter().text(Pos2::new(hrect.left() + 16.0, hrect.center().y), Align2::LEFT_CENTER, "最近动态", font_medium(13.5), TEXT);
                let acts: Vec<Activity> = self.data.activities.iter().take(8).cloned().collect();
                if !acts.is_empty() {
                    ui.painter().text(
                        Pos2::new(hrect.right() - 16.0, hrect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("共 {} 条", self.data.activities.len()),
                        font_regular(11.0),
                        TEXT_4,
                    );
                }
                widgets::h_line(ui);
                if acts.is_empty() {
                    let (erect, _) = ui.allocate_exact_size(Vec2::new(width, 286.0), Sense::hover());
                    let cx = erect.center().x;
                    let cy = erect.center().y;
                    ui.painter().text(Pos2::new(cx, cy - 32.0), Align2::CENTER_CENTER, ph::CLOCK_COUNTER_CLOCKWISE, font_regular(24.0), TEXT_4);
                    ui.painter().text(Pos2::new(cx, cy + 2.0), Align2::CENTER_CENTER, "暂无动态", font_medium(12.8), TEXT_2);
                    ui.painter().text(Pos2::new(cx, cy + 24.0), Align2::CENTER_CENTER, "创建主机、建立连接、启动隧道或生成密钥后", font_regular(11.0), TEXT_4);
                    ui.painter().text(Pos2::new(cx, cy + 41.0), Align2::CENTER_CENTER, "真实操作记录会显示在这里", font_regular(11.0), TEXT_4);
                } else {
                    ScrollArea::vertical().max_height(286.0).id_salt("dash_activity_scroll").show(ui, |ui| {
                        for (i, a) in acts.iter().enumerate() {
                            let (rrect, _) = ui.allocate_exact_size(Vec2::new(width, 50.0), Sense::hover());
                            let p = ui.painter_at(rrect);
                            let (icon, fg) = match a.kind.as_str() {
                                "connect" => (ph::TERMINAL_WINDOW, BLUE),
                                "host" => (ph::HARD_DRIVES, GREEN_DARK),
                                "tunnel" => (ph::PLUGS_CONNECTED, INDIGO),
                                "snippet" => (ph::CODE, AMBER_DARK),
                                "key" => (ph::KEY, VIOLET),
                                "hostkey" => (ph::SHIELD_CHECK, BLUE),
                                "config" => (ph::UPLOAD_SIMPLE, BLUE),
                                _ => (ph::INFO, BLUE),
                            };
                            if i > 0 {
                                p.line_segment([Pos2::new(rrect.left() + 46.0, rrect.top()), Pos2::new(rrect.right() - 16.0, rrect.top())], Stroke::new(1.0_f32, BORDER));
                            }
                            p.text(Pos2::new(rrect.left() + 28.0, rrect.center().y), Align2::CENTER_CENTER, icon, font_regular(15.5), fg);
                            let text_max = (width - 56.0 - 48.0).max(80.0);
                            let title = crate::shell::truncate_text(ui, &a.title, font_medium(12.4), text_max);
                            p.text(Pos2::new(rrect.left() + 46.0, rrect.center().y - 8.0), Align2::LEFT_CENTER, title, font_medium(12.4), TEXT);
                            let detail = crate::shell::truncate_text(ui, &a.detail, font_regular(10.8), text_max);
                            p.text(Pos2::new(rrect.left() + 46.0, rrect.center().y + 8.5), Align2::LEFT_CENTER, detail, font_regular(10.8), TEXT_3);
                            p.text(Pos2::new(rrect.right() - 14.0, rrect.center().y - 8.0), Align2::RIGHT_CENTER, time_hm(a.time), font_regular(10.5), TEXT_4);
                        }
                        ui.add_space(4.0);
                    });
                }
            });
        });
    }
}
