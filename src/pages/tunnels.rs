use super::*;
use crate::app::*;
use crate::events::NoticeKind;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use egui_phosphor::regular as ph;

enum TunnelAction {
    Toggle(String),
    Edit(String),
    Delete(String),
}

impl App {
    pub fn page_tunnels(&mut self, ui: &mut Ui) {
        let mut new_clicked = false;
        let total = self.data.tunnels.len();
        page_header(ui, "端口转发", Page::Tunnels.subtitle(), |ui| {
            if widgets::btn(ui, "新建隧道", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                new_clicked = true;
            }
        });
        if new_clicked {
            if self.data.hosts.is_empty() {
                self.toast(NoticeKind::Info, "请先添加一台主机，再创建端口转发规则");
                self.navigate(Page::Hosts);
            } else {
                self.modal = Some(Modal::TunnelForm(crate::modals::new_tunnel_form(&self.data, None)));
            }
        }
        ui.add_space(4.0);

        let w = ui.available_width();
        let gap = 14.0;
        let card_w = (w - gap * 3.0) / 4.0;
        let running = self
            .data
            .tunnels
            .iter()
            .filter(|t| matches!(self.tunnel_runtime(&t.id).state, TunnelState::Running))
            .count();
        let active_conns: u32 = self.tunnel_runtime.values().map(|r| r.active_conns).sum();
        let total_bytes: u64 = self.tunnel_runtime.values().map(|r| r.bytes_up + r.bytes_down).sum();
        let total_conns: u64 = self.tunnel_runtime.values().map(|r| r.total_conns).sum();
        let local_rules = self.data.tunnels.iter().filter(|t| t.kind == TunnelKind::Local).count();
        let remote_rules = self.data.tunnels.iter().filter(|t| t.kind == TunnelKind::Remote).count();
        let dynamic_rules = total - local_rules - remote_rules;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            stat_card(ui, card_w, 100.0, ph::PLUGS_CONNECTED, "转发规则", &format!("{total}"), &format!("{local_rules} 本地 · {remote_rules} 远程 · {dynamic_rules} 动态"), BLUE, BLUE_SOFT);
            stat_card(ui, card_w, 100.0, ph::PLAY, "运行中隧道", &format!("{running}"), &format!("{} 条已停止", total.saturating_sub(running)), GREEN_DARK, GREEN_BG);
            stat_card(ui, card_w, 100.0, ph::USERS, "活动连接", &format!("{active_conns}"), &format!("累计 {total_conns} 次连接"), INDIGO, alpha(INDIGO, 20));
            stat_card(ui, card_w, 100.0, ph::CLOUD_ARROW_DOWN, "累计流量", &format_bytes(total_bytes), "上行 + 下行", SKY, alpha(SKY, 22));
        });
        ui.add_space(16.0);

        if self.data.tunnels.is_empty() {
            empty_card(ui, 420.0, ph::PLUGS_CONNECTED, "还没有端口转发规则", "把远端数据库、Redis 或内部 Web 服务安全映射到本机，也可以创建一个 SOCKS5 动态代理访问整个内网。", |ui| {
                if widgets::btn(ui, "新建端口转发", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                    new_clicked = true;
                }
            });
            if new_clicked && !self.data.hosts.is_empty() {
                self.modal = Some(Modal::TunnelForm(crate::modals::new_tunnel_form(&self.data, None)));
            }
            return;
        }

        let rules = self.data.tunnels.clone();
        let mut action: Option<TunnelAction> = None;
        for rule in &rules {
            if let Some(act) = self.draw_tunnel_card(ui, rule, w) {
                action = Some(act);
            }
            ui.add_space(10.0);
        }

        match action {
            Some(TunnelAction::Toggle(id)) => self.toggle_tunnel(&id),
            Some(TunnelAction::Edit(id)) => {
                if let Some(rule) = self.data.tunnels.iter().find(|t| t.id == id).cloned() {
                    self.modal = Some(Modal::TunnelForm(crate::modals::new_tunnel_form(&self.data, Some(&rule))));
                }
            }
            Some(TunnelAction::Delete(id)) => {
                if let Some(rule) = self.data.tunnels.iter().find(|t| t.id == id).cloned() {
                    let host_name = self.data.host_by_id(&rule.host_id).map(|h| h.name.clone()).unwrap_or_else(|| "已删除的主机".into());
                    let route = match rule.kind {
                        TunnelKind::Local => format!("{}:{}  →  {}:{}", rule.bind_addr, rule.local_port, rule.remote_host, rule.remote_port),
                        TunnelKind::Remote => format!("远端 {}:{}  →  本地 {}:{}", rule.bind_addr, rule.local_port, rule.remote_host, rule.remote_port),
                        TunnelKind::Dynamic => format!("{}:{}  →  SOCKS5 动态代理", rule.bind_addr, rule.local_port),
                    };
                    self.modal = Some(Modal::Confirm {
                        title: "删除端口转发".into(),
                        message: format!("确定要删除隧道「{}」吗？\n\n转发路径：{}\n经由主机：{}\n\n如果隧道正在运行，会先停止监听端口。此操作无法撤销。", rule.name, route, host_name),
                        confirm_label: "删除隧道".into(),
                        danger: true,
                        action: ConfirmAction::DeleteTunnel(id),
                    });
                }
            }
            None => {}
        }
    }

    fn draw_tunnel_card(&self, ui: &mut Ui, rule: &TunnelRule, w: f32) -> Option<TunnelAction> {
        let height = 122.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
        let hovered = ui.rect_contains_pointer(rect);
        let p = ui.painter_at(rect);
        let hover_t = ui.ctx().animate_bool_with_time(ui.id().with(("tun_card_hover", rule.id.as_str())), hovered, 0.12);
        p.rect(
            rect,
            CornerRadius::same(6),
            BG_CARD,
            Stroke::new(1.0_f32, widgets::lerp_color(BORDER, BORDER_STRONG, hover_t)),
            StrokeKind::Inside,
        );

        let rt = self.tunnel_runtime(&rule.id);
        let host = self.data.host_by_id(&rule.host_id);
        let host_name = host.map(|h| h.name.clone()).unwrap_or_else(|| "未知主机".into());
        let is_dynamic = rule.kind == TunnelKind::Dynamic;
        let is_remote = rule.kind == TunnelKind::Remote;
        let is_connecting = rt.state == TunnelState::Connecting;

        let tile = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), Vec2::splat(30.0));
        p.rect(tile, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.text(tile.center(), Align2::CENTER_CENTER, if is_dynamic { ph::GLOBE } else if is_remote { ph::ARROW_LEFT } else { ph::PLUGS_CONNECTED }, font_regular(15.0), TEXT_3);

        let x = rect.left() + 54.0;
        let right_controls = 170.0;
        let name_max = w - 54.0 - right_controls - 150.0;
        let name = crate::shell::truncate_text(ui, &rule.name, font_medium(13.5), name_max.max(100.0));
        p.text(Pos2::new(x, rect.top() + 29.0), Align2::LEFT_CENTER, &name, font_medium(13.5), TEXT);
        let name_w = ui.fonts(|f| f.layout_no_wrap(name, font_medium(13.5), TEXT).size().x);
        let kind_label = format!("{} {}", rule.kind.label(), rule.kind.flag());
        let (state_fg, state_label) = match rt.state {
            TunnelState::Running => (GREEN_DARK, "运行中"),
            TunnelState::Connecting => (AMBER_DARK, "连接中"),
            TunnelState::Error => (RED_DARK, "异常"),
            TunnelState::Stopped => (TEXT_4, "已停止"),
        };
        let suffix = if rule.auto_start { "  ·  随主机自动启动" } else { "" };
        let meta_text = format!("{}  ·  {}{}", kind_label, state_label, suffix);
        let meta_font = font_regular(11.0);
        let meta_w = ui.fonts(|f| f.layout_no_wrap(meta_text.clone(), meta_font.clone(), TEXT_3).size().x);
        let mut bx = x + name_w + 10.0;
        if bx + meta_w < rect.right() - right_controls {
            p.text(Pos2::new(bx, rect.top() + 29.5), Align2::LEFT_CENTER, format!("{}  ·  ", kind_label), meta_font.clone(), TEXT_4);
            let kind_w = ui.fonts(|f| f.layout_no_wrap(format!("{}  ·  ", kind_label), meta_font.clone(), TEXT_4).size().x);
            let state_w = if is_connecting {
                widgets::paint_spinner(&p, Pos2::new(bx + kind_w + 4.0, rect.top() + 29.5), 4.0, 1.5, state_fg, alpha(state_fg, 45), ui.input(|i| i.time));
                p.text(Pos2::new(bx + kind_w + 12.0, rect.top() + 29.5), Align2::LEFT_CENTER, state_label, meta_font.clone(), state_fg);
                ui.fonts(|f| f.layout_no_wrap(state_label.to_string(), meta_font.clone(), state_fg).size().x) + 12.0
            } else {
                p.text(Pos2::new(bx + kind_w, rect.top() + 29.5), Align2::LEFT_CENTER, state_label, meta_font.clone(), state_fg);
                ui.fonts(|f| f.layout_no_wrap(state_label.to_string(), meta_font.clone(), state_fg).size().x)
            };
            if rule.auto_start {
                p.text(Pos2::new(bx + kind_w + state_w, rect.top() + 29.5), Align2::LEFT_CENTER, suffix, meta_font, TEXT_4);
            }
            bx += meta_w;
        }
        let _ = bx;

        // 转发路径
        let route = if is_dynamic {
            format!("{}:{}  →  SOCKS5 动态代理  ·  通过 {}", rule.bind_addr, rule.local_port, host_name)
        } else if is_remote {
            format!("远端 {}:{}  →  本地 {}:{}  ·  通过 {}", rule.bind_addr, rule.local_port, rule.remote_host, rule.remote_port, host_name)
        } else {
            format!("{}:{}  →  {}:{}  ·  通过 {}", rule.bind_addr, rule.local_port, rule.remote_host, rule.remote_port, host_name)
        };
        let route = crate::shell::truncate_text(ui, &route, font_mono(11.8), w - 54.0 - 24.0);
        p.text(Pos2::new(x, rect.top() + 53.0), Align2::LEFT_CENTER, route, font_mono(11.8), TEXT_2);

        // 备注 / 说明
        let note = if !rule.note.trim().is_empty() {
            rule.note.clone()
        } else if is_dynamic {
            "在本地开启 SOCKS5 代理，浏览器或应用配置该代理后即可访问远端内网".into()
        } else if is_remote {
            "在远端服务器监听端口，把访问转发到本机服务（-R），断线后自动重连".into()
        } else {
            "把远端服务映射到本地监听端口，仅本机或指定地址可访问".into()
        };
        let note = crate::shell::truncate_text(ui, &note, font_regular(11.2), w - 54.0 - 24.0);
        p.text(Pos2::new(x, rect.top() + 73.0), Align2::LEFT_CENTER, note, font_regular(11.2), TEXT_4);

        // 运行状态行
        let info_line = match rt.state {
            TunnelState::Running => format!(
                "活动连接 {}  ·  累计连接 {}  ·  上行 {}  ·  下行 {}",
                rt.active_conns,
                rt.total_conns,
                format_bytes(rt.bytes_up),
                format_bytes(rt.bytes_down)
            ),
            TunnelState::Connecting => format!("正在通过 {} 登录并建立转发通道（断线后自动重连）...", host_name),
            TunnelState::Error => format!("错误：{}", rt.error.clone().unwrap_or_else(|| "隧道启动失败".into())),
            TunnelState::Stopped => "隧道未启动，打开右侧开关即可开始转发".into(),
        };
        let info_color = match rt.state {
            TunnelState::Running => GREEN_DARK,
            TunnelState::Connecting => AMBER_DARK,
            TunnelState::Error => RED_DARK,
            TunnelState::Stopped => TEXT_4,
        };
        let info_line = crate::shell::truncate_text(ui, &info_line, font_regular(11.2), w - 54.0 - 190.0);
        if rt.state == TunnelState::Running {
            p.circle_filled(Pos2::new(x + 3.0, rect.top() + 99.0), 3.0, GREEN);
            p.text(Pos2::new(x + 12.0, rect.top() + 99.0), Align2::LEFT_CENTER, info_line, font_regular(11.2), info_color);
        } else if is_connecting {
            widgets::paint_spinner(&p, Pos2::new(x + 5.0, rect.top() + 99.0), 5.0, 1.8, AMBER, alpha(AMBER, 40), ui.input(|i| i.time));
            p.text(Pos2::new(x + 15.0, rect.top() + 99.0), Align2::LEFT_CENTER, info_line, font_regular(11.2), info_color);
        } else {
            p.text(Pos2::new(x, rect.top() + 99.0), Align2::LEFT_CENTER, info_line, font_regular(11.2), info_color);
        }

        // 右侧操作
        let delete_rect = Rect::from_center_size(Pos2::new(rect.right() - 30.0, rect.top() + 29.0), Vec2::splat(30.0));
        let edit_rect = Rect::from_center_size(Pos2::new(delete_rect.center().x - 34.0, rect.top() + 29.0), Vec2::splat(30.0));
        let toggle_rect = Rect::from_center_size(Pos2::new(edit_rect.center().x - 44.0, rect.top() + 29.0), Vec2::new(44.0, 24.0));
        let delete_resp = ui.interact(delete_rect, ui.id().with(("tun_del", rule.id.as_str())), Sense::click());
        let edit_resp = ui.interact(edit_rect, ui.id().with(("tun_edit", rule.id.as_str())), Sense::click());
        for r in [&delete_resp, &edit_resp] {
            if r.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        let e_ht = ui.ctx().animate_bool_with_time(edit_resp.id.with("tun_edit_hover"), edit_resp.hovered(), 0.10);
        if e_ht > 0.01 {
            p.rect_filled(edit_rect, CornerRadius::same(4), alpha(BG_MUTED, (e_ht * 255.0) as u8));
        }
        p.text(edit_rect.center(), Align2::CENTER_CENTER, ph::PENCIL_SIMPLE, font_regular(15.0), widgets::lerp_color(TEXT_3, TEXT, e_ht));
        widgets::tip(&edit_resp, "编辑隧道");
        let d_ht = ui.ctx().animate_bool_with_time(delete_resp.id.with("tun_del_hover"), delete_resp.hovered(), 0.10);
        if d_ht > 0.01 {
            p.rect_filled(delete_rect, CornerRadius::same(4), alpha(RED_BG, (d_ht * 255.0) as u8));
        }
        p.text(delete_rect.center(), Align2::CENTER_CENTER, ph::TRASH, font_regular(15.0), widgets::lerp_color(TEXT_3, RED, d_ht));
        widgets::tip(&delete_resp, "删除隧道");

        // 开关（自绘，整块可点击）
        let on = matches!(rt.state, TunnelState::Running | TunnelState::Connecting);
        let big_toggle = Rect::from_min_size(Pos2::new(toggle_rect.left() - 6.0, toggle_rect.top() - 8.0), Vec2::new(52.0, 40.0));
        let big_resp = ui.interact(big_toggle, ui.id().with(("tun_toggle_big", rule.id.as_str())), Sense::click());
        if big_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let t = ui.ctx().animate_bool_with_time(ui.id().with(("tun_sw", rule.id.as_str())), on, 0.12);
        let track = widgets::lerp_color(BORDER_STRONG, BLUE, t);
        p.rect_filled(toggle_rect, CornerRadius::same(12), track);
        let cx = toggle_rect.left() + 12.0 + (toggle_rect.width() - 24.0) * t;
        p.circle_filled(Pos2::new(cx, toggle_rect.center().y), 8.0, Color32::WHITE);
        widgets::tip(&big_resp, if on { "停止隧道" } else { "启动隧道" });

        if delete_resp.clicked() {
            Some(TunnelAction::Delete(rule.id.clone()))
        } else if edit_resp.clicked() {
            Some(TunnelAction::Edit(rule.id.clone()))
        } else if big_resp.clicked() {
            Some(TunnelAction::Toggle(rule.id.clone()))
        } else {
            None
        }
    }
}