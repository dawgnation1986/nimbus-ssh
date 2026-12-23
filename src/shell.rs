use crate::app::{App, Modal, Page};
use crate::events::NoticeKind;
use crate::theme::*;
use crate::widgets;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Id, Layout, Margin, Order, Pos2, Rect,
    LayerId, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand, ResizeDirection,
};
use egui_phosphor::regular as ph;

impl App {
    pub fn titlebar(&mut self, ui: &mut Ui) {
        let rect = ui.max_rect();
        let p = ui.painter().clone();
        p.line_segment(
            [Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)],
            Stroke::new(1.0_f32, BORDER),
        );

        // 拖动区域
        let drag = ui.interact(
            Rect::from_min_max(rect.min, Pos2::new(rect.right() - 140.0, rect.bottom())),
            ui.id().with("title_drag"),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!max));
        }

        // 品牌区
        let brand_rect = Rect::from_min_size(rect.min, Vec2::new(204.0, rect.height()));
        let brand = ui.interact(brand_rect, ui.id().with("brand_click"), Sense::click());
        if brand.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let logo = Rect::from_min_size(Pos2::new(brand_rect.left() + 20.0, brand_rect.center().y - 11.0), Vec2::splat(22.0));
        p.rect_filled(logo, CornerRadius::same(5), BLUE);
        p.text(logo.center(), Align2::CENTER_CENTER, ph::TERMINAL_WINDOW, font_regular(13.5), Color32::WHITE);
        let name_x = logo.right() + 8.0;
        p.text(Pos2::new(name_x, brand_rect.center().y), Align2::LEFT_CENTER, "Nimbus", font_bold(15.0), TEXT);
        let name_w = ui.fonts(|f| f.layout_no_wrap("Nimbus".into(), font_bold(15.0), TEXT).size().x);
        p.text(Pos2::new(name_x + name_w + 6.0, brand_rect.center().y + 0.5), Align2::LEFT_CENTER, "SSH", font_regular(11.2), TEXT_3);
        if brand.clicked() {
            self.navigate(Page::Dashboard);
        }

        // 搜索 / 命令面板入口
        let search_rect = Rect::from_min_size(Pos2::new(rect.left() + 214.0, rect.center().y - 14.0), Vec2::new(296.0, 28.0));
        let search_resp = ui.interact(search_rect, ui.id().with("title_search"), Sense::click());
        if search_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let s_hover = ui.ctx().animate_bool_with_time(search_resp.id.with("title_search_h"), search_resp.hovered(), 0.10);
        p.rect(
            search_rect,
            CornerRadius::same(4),
            widgets::lerp_color(BG_MUTED, BG_MUTED_2, s_hover),
            Stroke::new(1.0_f32, widgets::lerp_color(BORDER, BORDER_STRONG, s_hover)),
            StrokeKind::Inside,
        );
        p.text(
            Pos2::new(search_rect.left() + 19.0, search_rect.center().y),
            Align2::CENTER_CENTER,
            ph::MAGNIFYING_GLASS,
            font_regular(13.5),
            TEXT_3,
        );
        p.text(
            Pos2::new(search_rect.left() + 32.0, search_rect.center().y),
            Align2::LEFT_CENTER,
            "搜索主机、页面或命令",
            font_regular(12.2),
            TEXT_3,
        );
        p.text(
            Pos2::new(search_rect.right() - 10.0, search_rect.center().y),
            Align2::RIGHT_CENTER,
            "Ctrl K",
            font_mono(10.5),
            TEXT_4,
        );
        if search_resp.clicked() {
            self.palette.open = true;
            self.palette.query.clear();
            self.palette.selected = 0;
            self.palette.focus_requested = true;
        }

        // 右侧状态 + 窗口按钮
        let controls_w = 44.0 * 3.0;
        let status_right = rect.right() - controls_w - 16.0;
        let status_text = format!("{} 台主机  ·  {} 个会话", self.data.hosts.len(), self.sessions.len());
        p.text(
            Pos2::new(status_right, rect.center().y),
            Align2::RIGHT_CENTER,
            status_text,
            font_regular(11.8),
            TEXT_3,
        );
        // 窗口按钮与状态之间的细分隔线
        p.line_segment(
            [
                Pos2::new(rect.right() - controls_w - 0.5, rect.center().y - 10.0),
                Pos2::new(rect.right() - controls_w - 0.5, rect.center().y + 10.0),
            ],
            Stroke::new(1.0_f32, BORDER),
        );

        let maxed = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        let btn_rects = [
            Rect::from_min_size(Pos2::new(rect.right() - controls_w, 0.0), Vec2::new(44.0, rect.height())),
            Rect::from_min_size(Pos2::new(rect.right() - controls_w + 44.0, 0.0), Vec2::new(44.0, rect.height())),
            Rect::from_min_size(Pos2::new(rect.right() - 44.0, 0.0), Vec2::new(44.0, rect.height())),
        ];
        for (i, r) in btn_rects.iter().enumerate() {
            let resp = ui.interact(*r, ui.id().with(("winbtn", i)), Sense::click());
            let hovered = resp.hovered();
            let ht = ui.ctx().animate_bool_with_time(resp.id.with("winbtn_hover"), hovered, 0.10);
            if ht > 0.01 {
                let bg = if i == 2 { RED_BG } else { BG_MUTED_2 };
                p.rect_filled(*r, CornerRadius::same(0), alpha(bg, (ht * 255.0) as u8));
            }
            let target = if i == 2 { RED_DARK } else { TEXT };
            let c = widgets::lerp_color(TEXT_2, target, ht);
            let center = r.center();
            match i {
                0 => {
                    p.line_segment([center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, 0.0)], Stroke::new(1.3_f32, c));
                }
                1 => {
                    let sq = Rect::from_center_size(center, Vec2::splat(9.5));
                    p.rect_stroke(sq, CornerRadius::same(1), Stroke::new(1.3_f32, c), StrokeKind::Middle);
                }
                _ => {
                    p.line_segment([center + Vec2::new(-4.5, -4.5), center + Vec2::new(4.5, 4.5)], Stroke::new(1.3_f32, c));
                    p.line_segment([center + Vec2::new(4.5, -4.5), center + Vec2::new(-4.5, 4.5)], Stroke::new(1.3_f32, c));
                }
            }
            if resp.clicked() {
                match i {
                    0 => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                    1 => ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maxed)),
                    _ => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                }
            }
        }
    }

    pub fn sidebar(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let p = ui.painter().clone();
        p.line_segment(
            [Pos2::new(full.right() - 0.5, full.top()), Pos2::new(full.right() - 0.5, full.bottom())],
            Stroke::new(1.0_f32, BORDER),
        );
        let inner = Rect::from_min_max(Pos2::new(full.left() + 12.0, full.top() + 12.0), Pos2::new(full.right() - 12.0, full.bottom() - 10.0));
        let w = inner.width();
        let mut y = inner.top();
        let mut nav_click: Option<Page> = None;
        let mut local_click = false;

        // 工作区标识：静态、克制，不使用下拉卡片或彩色底块
        let ws_rect = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(w, 40.0));
        let ws_icon = Rect::from_min_size(Pos2::new(ws_rect.left() + 4.0, ws_rect.top() + 5.0), Vec2::splat(30.0));
        p.rect(ws_icon, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.text(ws_icon.center(), Align2::CENTER_CENTER, ph::STACK, font_regular(15.0), TEXT_2);
        p.text(Pos2::new(ws_icon.right() + 9.0, ws_rect.center().y - 7.5), Align2::LEFT_CENTER, "默认工作区", font_medium(13.0), TEXT);
        p.text(Pos2::new(ws_icon.right() + 9.0, ws_rect.center().y + 8.5), Align2::LEFT_CENTER, "个人空间 / 本机配置", font_regular(10.5), TEXT_4);
        y += 40.0 + 14.0;

        let active_sessions = self.sessions.iter().filter(|s| s.status == crate::app::SessionStatus::Connected || s.status == crate::app::SessionStatus::Connecting).count();
        let running_tunnels = self.tunnel_runtime.values().filter(|r| matches!(r.state, crate::models::TunnelState::Running | crate::models::TunnelState::Connecting)).count();

        y = self.sidebar_section(ui, inner, y, "工作区");
        for page in Page::NAV_MAIN {
            let count = match page {
                Page::Terminal => if active_sessions > 0 { Some(active_sessions.to_string()) } else { None },
                Page::Hosts => if !self.data.hosts.is_empty() { Some(self.data.hosts.len().to_string()) } else { None },
                _ => None,
            };
            y = self.sidebar_item(ui, inner, y, page, count, page == self.page, &mut nav_click);
        }
        y += 14.0;
        y = self.sidebar_section(ui, inner, y, "效率工具");
        for page in Page::NAV_TOOLS {
            let count = match page {
                Page::Tunnels => if running_tunnels > 0 { Some(running_tunnels.to_string()) } else { None },
                Page::Snippets => if !self.data.snippets.is_empty() { Some(self.data.snippets.len().to_string()) } else { None },
                Page::Keys => if !self.keys.is_empty() { Some(self.keys.len().to_string()) } else { None },
                _ => None,
            };
            y = self.sidebar_item(ui, inner, y, page, count, page == self.page, &mut nav_click);
        }

        // 底部：版本、设置、本地终端入口（纯文本行）
        let version_rect = Rect::from_min_size(Pos2::new(inner.left(), inner.bottom() - 16.0), Vec2::new(w, 16.0));
        p.text(Pos2::new(version_rect.left() + 2.0, version_rect.center().y), Align2::LEFT_CENTER, format!("Nimbus SSH  v{}", env!("CARGO_PKG_VERSION")), font_regular(10.8), TEXT_4);

        let settings_y = version_rect.top() - 6.0 - 34.0;
        if self.sidebar_item_custom(ui, inner, settings_y, Page::Settings, None, self.page == Page::Settings) {
            nav_click = Some(Page::Settings);
        }

        let divider_y = settings_y - 10.0;
        p.line_segment(
            [Pos2::new(inner.left() + 2.0, divider_y), Pos2::new(inner.right() - 2.0, divider_y)],
            Stroke::new(1.0_f32, BORDER),
        );

        let local_y = divider_y - 8.0 - 34.0;
        let local_rect = Rect::from_min_size(Pos2::new(inner.left(), local_y), Vec2::new(w, 34.0));
        let local_resp = ui.interact(local_rect, ui.id().with("sidebar_local_terminal"), Sense::click());
        if local_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let lt = ui.ctx().animate_bool_with_time(local_resp.id.with("lt_hover"), local_resp.hovered(), 0.10);
        if lt > 0.01 {
            p.rect_filled(local_rect, CornerRadius::same(4), alpha(BG_MUTED, (lt * 255.0) as u8));
        }
        let lt_fg = widgets::lerp_color(TEXT_2, TEXT, lt);
        p.text(Pos2::new(local_rect.left() + 20.0, local_rect.center().y), Align2::CENTER_CENTER, ph::TERMINAL, font_regular(17.0), widgets::lerp_color(TEXT_3, TEXT_2, lt));
        p.text(Pos2::new(local_rect.left() + 37.0, local_rect.center().y - 0.5), Align2::LEFT_CENTER, "本地终端", font_regular(13.2), lt_fg);
        p.text(Pos2::new(local_rect.right() - 8.0, local_rect.center().y), Align2::RIGHT_CENTER, "本机", font_regular(10.5), TEXT_4);
        if local_resp.clicked() {
            local_click = true;
        }

        if let Some(p) = nav_click {
            self.navigate(p);
        }
        if local_click {
            self.start_local_session(None);
        }
    }

    fn sidebar_section(&self, ui: &mut Ui, inner: Rect, y: f32, label: &str) -> f32 {
        let rect = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), 20.0));
        ui.painter().text(
            Pos2::new(rect.left() + 9.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font_medium(10.8),
            TEXT_4,
        );
        rect.bottom() + 6.0
    }

    fn sidebar_item(&self, ui: &mut Ui, inner: Rect, y: f32, page: Page, count: Option<String>, active: bool, click: &mut Option<Page>) -> f32 {
        let clicked = self.sidebar_item_custom(ui, inner, y, page, count, active);
        if clicked {
            *click = Some(page);
        }
        y + 34.0 + 2.0
    }

    fn sidebar_item_custom(&self, ui: &mut Ui, inner: Rect, y: f32, page: Page, count: Option<String>, active: bool) -> bool {
        let rect = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), 34.0));
        let resp = ui.interact(rect, ui.id().with(("nav", page as u8)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let p = ui.painter();
        let act_t = ui.ctx().animate_bool_with_time(resp.id.with("nav_active"), active, 0.14);
        let hov_t = ui.ctx().animate_bool_with_time(resp.id.with("nav_hover"), resp.hovered() && !active, 0.10);
        if hov_t > 0.01 {
            p.rect_filled(rect, CornerRadius::same(4), alpha(BG_MUTED, (hov_t * 255.0) as u8));
        }
        if act_t > 0.01 {
            p.rect_filled(rect, CornerRadius::same(4), alpha(BLUE_SOFT, (act_t * 255.0) as u8));
            let bar = Rect::from_min_size(
                Pos2::new(rect.left(), rect.center().y - 8.0 * act_t),
                Vec2::new(2.0, 16.0 * act_t),
            );
            p.rect_filled(bar, CornerRadius::same(1), alpha(BLUE, (act_t * 255.0) as u8));
        }
        let fg = widgets::lerp_color(widgets::lerp_color(TEXT_2, TEXT, hov_t), BLUE_DARK, act_t);
        let icon_fg = widgets::lerp_color(widgets::lerp_color(TEXT_3, TEXT_2, hov_t), BLUE, act_t);
        p.text(Pos2::new(rect.left() + 20.0, rect.center().y), Align2::CENTER_CENTER, page.icon(), font_regular(17.0), icon_fg);
        let font = if active { font_medium(13.2) } else { font_regular(13.2) };
        p.text(Pos2::new(rect.left() + 37.0, rect.center().y - 0.5), Align2::LEFT_CENTER, page.title(), font, fg);
        if let Some(c) = count {
            p.text(
                Pos2::new(rect.right() - 10.0, rect.center().y),
                Align2::RIGHT_CENTER,
                c,
                font_regular(11.0),
                widgets::lerp_color(TEXT_4, BLUE_DARK, act_t),
            );
        }
        resp.clicked()
    }

    // ------------------------- 命令面板 -------------------------

    pub fn render_palette(&mut self, ctx: &egui::Context) {
        if !self.palette.open {
            return;
        }
        let screen = ctx.screen_rect();
        let anim = ctx.animate_bool_with_time(Id::new("nimbus_palette_anim"), true, 0.14);
        egui::Area::new(Id::new("palette_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(0), Color32::from_rgba_unmultiplied(20, 24, 28, (64.0 * anim) as u8));
                if resp.clicked() {
                    self.palette.open = false;
                }
            });
        if !self.palette.open {
            return;
        }

        // 键盘导航
        let (up, down, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });

        #[derive(Clone)]
        enum PalAct {
            Page(Page),
            Local,
            NewHost,
            NewTunnel,
            NewSnippet,
            NewKey,
            ImportSshConfig,
            ExportSshConfig,
            ExportConfig,
            ImportConfig,
            ExportTerminalLog,
            ToggleTermTheme,
            OpenDownloads,
            Broadcast,
            Host(String),
        }
        struct Item {
            icon: &'static str,
            title: String,
            subtitle: String,
            tag: &'static str,
            act: PalAct,
        }
        let q = self.palette.query.trim().to_lowercase();
        let mut items: Vec<Item> = Vec::new();
        let matches = |hay: &str| q.is_empty() || hay.to_lowercase().contains(&q);
        items.push(Item {
            icon: ph::TERMINAL,
            title: "打开本地终端".into(),
            subtitle: "无需配置，直接使用本机 Shell".into(),
            tag: "快捷操作",
            act: PalAct::Local,
        });
        items.push(Item { icon: ph::PLUS, title: "新建主机".into(), subtitle: "添加一台 SSH 服务器到资产".into(), tag: "快捷操作", act: PalAct::NewHost });
        items.push(Item { icon: ph::PLUGS_CONNECTED, title: "新建端口转发隧道".into(), subtitle: "本地转发或 SOCKS5 动态代理".into(), tag: "快捷操作", act: PalAct::NewTunnel });
        items.push(Item { icon: ph::KEY, title: "生成 SSH 密钥".into(), subtitle: "创建 Ed25519 密钥对".into(), tag: "快捷操作", act: PalAct::NewKey });
        items.push(Item {
            icon: ph::PAPER_PLANE_TILT,
            title: "广播命令到全部会话".into(),
            subtitle: "把同一条命令发送到所有已连接的 SSH 与本地会话".into(),
            tag: "快捷操作",
            act: PalAct::Broadcast,
        });
        items.push(Item {
            icon: ph::DOWNLOAD_SIMPLE,
            title: "导出当前终端日志".into(),
            subtitle: "把活动会话输出保存为纯文本到 downloads/".into(),
            tag: "快捷操作",
            act: PalAct::ExportTerminalLog,
        });
        items.push(Item {
            icon: ph::ARROW_CLOCKWISE,
            title: "切换终端配色主题".into(),
            subtitle: "在浅色主题与深色主题之间切换".into(),
            tag: "快捷操作",
            act: PalAct::ToggleTermTheme,
        });
        items.push(Item {
            icon: ph::FOLDER_OPEN,
            title: "打开下载目录".into(),
            subtitle: "在系统文件管理器中打开 SFTP 下载保存目录".into(),
            tag: "快捷操作",
            act: PalAct::OpenDownloads,
        });
        for h in &self.data.hosts {
            if matches(&format!("{} {} {} {}", h.name, h.host, h.group, h.tags.join(" "))) {
                items.push(Item {
                    icon: ph::HARD_DRIVES,
                    title: h.name.clone(),
                    subtitle: format!("{} · {}", h.endpoint(), h.group),
                    tag: "主机",
                    act: PalAct::Host(h.id.clone()),
                });
            }
        }
        for page in [
            Page::Dashboard, Page::Terminal, Page::Hosts, Page::Sftp, Page::Editor, Page::Tunnels, Page::Snippets,
            Page::Keys, Page::Services, Page::Docker, Page::Monitor, Page::Settings,
        ] {
            if matches(&format!("{} {}", page.title(), page.subtitle())) {
                items.push(Item {
                    icon: page.icon(),
                    title: format!("前往{}", page.title()),
                    subtitle: page.subtitle().to_string(),
                    tag: "页面",
                    act: PalAct::Page(page),
                });
            }
        }
        items.push(Item { icon: ph::DOWNLOAD_SIMPLE, title: "导入 SSH 配置".into(), subtitle: "从 OpenSSH config 读取 Host 定义并合并到主机资产".into(), tag: "配置", act: PalAct::ImportSshConfig });
        items.push(Item { icon: ph::EXPORT, title: "导出 OpenSSH 配置".into(), subtitle: "把主机资产写成标准 ssh_config 片段（不含密码）".into(), tag: "配置", act: PalAct::ExportSshConfig });
        items.push(Item { icon: ph::EXPORT, title: "导出配置备份".into(), subtitle: "保存脱敏 JSON 备份到数据目录 backups/".into(), tag: "配置", act: PalAct::ExportConfig });
        items.push(Item { icon: ph::UPLOAD_SIMPLE, title: "导入配置备份".into(), subtitle: "合并备份中的主机、隧道与代码片段".into(), tag: "配置", act: PalAct::ImportConfig });
        if query_nonempty(&q) {
            for s in &self.data.snippets {
                if matches(&format!("{} {} {}", s.title, s.category, s.command)) {
                    items.push(Item {
                        icon: ph::CODE,
                        title: format!("片段 · {}", s.title),
                        subtitle: s.command.lines().next().unwrap_or("").to_string(),
                        tag: "代码片段",
                        act: PalAct::NewSnippet,
                    });
                }
            }
        }
        if !q.is_empty() {
            items.retain(|it| {
                let hay = format!("{} {} {}", it.title, it.subtitle, it.tag).to_lowercase();
                hay.contains(&q) || q.chars().all(|c| hay.contains(c))
            });
        }
        items.truncate(13);
        if items.is_empty() {
            items.push(Item {
                icon: ph::MAGNIFYING_GLASS,
                title: "没有找到匹配项".into(),
                subtitle: "换个关键词试试，例如「主机」「监控」或「隧道」".into(),
                tag: "",
                act: PalAct::Page(Page::Dashboard),
            });
        }
        if up && self.palette.selected > 0 {
            self.palette.selected -= 1;
        }
        if down && self.palette.selected + 1 < items.len() {
            self.palette.selected += 1;
        }
        if self.palette.selected >= items.len() {
            self.palette.selected = 0;
        }
        let mut exec: Option<PalAct> = None;

        egui::Area::new(Id::new("palette_panel"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_TOP, [0.0, 104.0 + (1.0 - anim) * 10.0])
            .show(ctx, |ui| {
                egui::Frame {
                    inner_margin: Margin::same(0),
                    outer_margin: Margin::ZERO,
                    fill: BG_CARD,
                    stroke: Stroke::new(1.0_f32, BORDER_STRONG),
                    corner_radius: CornerRadius::same(8),
                    shadow: egui::epaint::Shadow::NONE,
                }
                .show(ui, |ui| {
                    ui.multiply_opacity(anim);
                    ui.set_width(620.0);
                    ui.set_min_width(620.0);
                    // 搜索框
                    egui::Frame::NONE
                        .inner_margin(Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(2.0);
                                let w = ui.available_width();
                                let resp = widgets::input(ui, "palette_input", &mut self.palette.query, "搜索主机、页面或操作...", w, 40.0, Some(ph::MAGNIFYING_GLASS));
                                if self.palette.focus_requested {
                                    let id = ui.make_persistent_id(("nimbus_input", "palette_input"));
                                    ui.memory_mut(|m| m.request_focus(id));
                                    self.palette.focus_requested = false;
                                    let _ = resp;
                                }
                            });
                        });
                    widgets::h_line(ui);
                    ScrollArea::vertical().max_height(396.0).show(ui, |ui| {
                        ui.add_space(6.0);
                        for (idx, it) in items.iter().enumerate() {
                            let selected = idx == self.palette.selected;
                            let row = egui::Frame::NONE
                                .inner_margin(Margin::symmetric(14, 6))
                                .show(ui, |ui| {
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 48.0), Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.hovered() && !selected {
                                        ui.painter().rect_filled(rect.expand2(Vec2::new(4.0, 0.0)), CornerRadius::same(4), BG_MUTED);
                                    }
                                    if selected {
                                        ui.painter().rect_filled(rect.expand2(Vec2::new(4.0, 0.0)), CornerRadius::same(4), BG_MUTED_2);
                                        let bar = Rect::from_min_size(Pos2::new(rect.left() + 0.0, rect.center().y - 9.0), Vec2::new(2.0, 18.0));
                                        ui.painter().rect_filled(bar, CornerRadius::same(1), BLUE);
                                    }
                                    ui.painter().text(Pos2::new(rect.left() + 20.0, rect.center().y), Align2::CENTER_CENTER, it.icon, font_regular(18.0), if selected { BLUE } else { TEXT_3 });
                                    ui.painter().text(Pos2::new(rect.left() + 42.0, rect.center().y - 8.5), Align2::LEFT_CENTER, &it.title, font_medium(13.2), if selected { TEXT } else { TEXT });
                                    let sub = truncate_text(ui, &it.subtitle, font_regular(11.5), 395.0);
                                    ui.painter().text(Pos2::new(rect.left() + 42.0, rect.center().y + 9.5), Align2::LEFT_CENTER, sub, font_regular(11.5), TEXT_3);
                                    if !it.tag.is_empty() {
                                        ui.painter().text(Pos2::new(rect.right() - 4.0, rect.center().y), Align2::RIGHT_CENTER, it.tag, font_regular(11.0), TEXT_4);
                                    }
                                    if resp.clicked() {
                                        exec = Some(it.act.clone());
                                    }
                                    resp
                                })
                                .inner;
                            let _ = row;
                        }
                        ui.add_space(6.0);
                    });
                    widgets::h_line(ui);
                    egui::Frame::NONE
                        .inner_margin(Margin::symmetric(16, 9))
                        .fill(BG_MUTED)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                widgets::key_hint(ui, "↑↓");
                                widgets::text(ui, "选择", 11.0, TEXT_3);
                                ui.add_space(6.0);
                                widgets::key_hint(ui, "Enter");
                                widgets::text(ui, "打开", 11.0, TEXT_3);
                                ui.add_space(6.0);
                                widgets::key_hint(ui, "Esc");
                                widgets::text(ui, "关闭", 11.0, TEXT_3);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    widgets::text(ui, "命令", 11.0, TEXT_4);
                                });
                            });
                        });
                    let _ = 0;
                });
            });

        if enter {
            if let Some(it) = items.get(self.palette.selected) {
                exec = Some(it.act.clone());
            }
        }
        if let Some(act) = exec {
            self.palette.open = false;
            match act {
                PalAct::Page(p) => self.navigate(p),
                PalAct::Local => self.start_local_session(None),
                PalAct::NewHost => {
                    self.page = Page::Hosts;
                    self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
                }
                PalAct::NewTunnel => {
                    self.page = Page::Tunnels;
                    self.modal = Some(Modal::TunnelForm(crate::modals::new_tunnel_form(&self.data, None)));
                }
                PalAct::NewSnippet => {
                    self.page = Page::Snippets;
                    self.modal = Some(Modal::SnippetForm(crate::modals::new_snippet_form(None)));
                }
                PalAct::NewKey => {
                    self.page = Page::Keys;
                    self.modal = Some(Modal::GenerateKey(crate::modals::new_keygen_state()));
                }
                PalAct::ImportSshConfig => {
                    self.page = Page::Hosts;
                    self.modal = Some(Modal::ImportSshConfig { path: "~/.ssh/config".into(), error: None });
                }
                PalAct::ExportConfig => self.export_config_backup(),
                PalAct::ImportConfig => {
                    let path = self
                        .last_backup
                        .clone()
                        .filter(|p| std::path::Path::new(p).is_file())
                        .unwrap_or_default();
                    self.modal = Some(Modal::ImportConfig { path, error: None });
                }
                PalAct::ExportSshConfig => {
                    self.page = Page::Hosts;
                    self.modal = Some(Modal::ExportSshConfig { path: "~/.ssh/nimbus_config".into(), error: None, ids: Vec::new() });
                }
                PalAct::ExportTerminalLog => {
                    self.export_active_session_log();
                }
                PalAct::ToggleTermTheme => {
                    let next = if self.data.settings.term_theme == "dark" { "light" } else { "dark" };
                    self.data.settings.term_theme = next.to_string();
                    self.save();
                    self.toast(NoticeKind::Success, if next == "dark" { "终端主题已切换为深色" } else { "终端主题已切换为浅色" });
                }
                PalAct::OpenDownloads => self.open_downloads_dir(),
                PalAct::Broadcast => {
                    self.modal = Some(Modal::Broadcast { command: String::new(), error: None });
                }
                PalAct::Host(id) => self.connect_host_by_id(&id, true),
            }
        }
    }

    // ------------------------- Toast -------------------------

    pub fn render_toasts(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let toasts = self.toasts.clone();
        let mut close_id: Option<u64> = None;
        let mut expire_ids: Vec<u64> = Vec::new();
        let mut close_rects: Vec<(u64, Rect)> = Vec::new();
        let pointer_pos = ctx.pointer_hover_pos();
        let screen = ctx.screen_rect();
        let right = screen.right() - 20.0;
        let mut bottom = screen.bottom() - 18.0;
        // 直接绘制到独立的 Tooltip 绘制层，不注册任何 Area/Widget，保证鼠标事件完全穿透到下层界面。
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("nimbus_toasts_paint")));
        let font = font_regular(12.8);
        let fade = |c: Color32, a: f32| {
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * a.clamp(0.0, 1.0)) as u8)
        };

        for t in toasts.iter().rev() {
            let life: f32 = match t.kind {
                NoticeKind::Error => 5.5,
                _ => 3.2,
            };
            let age = t.created.elapsed().as_secs_f32();
            if age >= life {
                expire_ids.push(t.id);
                continue;
            }
            let (accent, icon) = match t.kind {
                NoticeKind::Success => (GREEN, ph::CHECK_CIRCLE),
                NoticeKind::Info => (BLUE, ph::INFO),
                NoticeKind::Error => (RED, ph::WARNING_CIRCLE),
            };
            let anim_in = (age / 0.18).clamp(0.0, 1.0);
            let anim_out = ((life - age) / 0.35).clamp(0.0, 1.0);
            let ease = if anim_in < 1.0 { 1.0 - (1.0 - anim_in).powi(3) } else { anim_out };

            let max_text_w = 296.0;
            let mut msg = t.message.clone();
            let full_w = ctx.fonts(|f| f.layout_no_wrap(msg.clone(), font.clone(), TEXT).size().x);
            if full_w > max_text_w {
                let mut out = String::new();
                for ch in t.message.chars() {
                    let test = format!("{out}…");
                    let tw = ctx.fonts(|f| f.layout_no_wrap(test.clone(), font.clone(), TEXT).size().x);
                    if tw > max_text_w {
                        break;
                    }
                    out.push(ch);
                }
                out.push('…');
                msg = out;
            }
            let tw = ctx.fonts(|f| f.layout_no_wrap(msg.clone(), font.clone(), TEXT).size().x).min(max_text_w);
            let w = (72.0 + tw).clamp(150.0, 368.0);
            let h = 40.0;
            let rect = Rect::from_min_max(Pos2::new(right - w, bottom - h), Pos2::new(right, bottom));

            painter.rect_filled(rect, CornerRadius::same(6), fade(BG_CARD, ease));
            painter.rect(
                rect,
                CornerRadius::same(6),
                Color32::TRANSPARENT,
                Stroke::new(1.0_f32, fade(BORDER_STRONG, ease)),
                StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(rect.left() + 23.0, rect.center().y),
                Align2::CENTER_CENTER,
                icon,
                font_regular(16.0),
                fade(accent, ease),
            );
            painter.text(
                Pos2::new(rect.left() + 37.0, rect.center().y),
                Align2::LEFT_CENTER,
                &msg,
                font.clone(),
                fade(TEXT, ease),
            );
            let xr = Rect::from_center_size(Pos2::new(rect.right() - 24.0, rect.center().y), Vec2::splat(22.0));
            let hovered = pointer_pos.map(|p| xr.contains(p)).unwrap_or(false);
            if hovered {
                painter.rect_filled(xr, CornerRadius::same(4), fade(BG_MUTED_2, ease));
            }
            painter.text(
                xr.center(),
                Align2::CENTER_CENTER,
                ph::X,
                font_regular(11.5),
                fade(if hovered { TEXT } else { TEXT_4 }, ease),
            );
            close_rects.push((t.id, xr));
            bottom = rect.top() - 8.0;
        }

        let click_pos = ctx.input(|i| {
            if i.pointer.primary_clicked() {
                i.pointer.interact_pos()
            } else {
                None
            }
        });
        if let Some(pos) = click_pos {
            if let Some((id, _)) = close_rects.iter().rev().find(|(_, r)| r.contains(pos)) {
                close_id = Some(*id);
            }
        }
        if !expire_ids.is_empty() {
            self.toasts.retain(|t| !expire_ids.contains(&t.id));
        }
        if let Some(id) = close_id {
            self.toasts.retain(|t| t.id != id);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// 在非终端页面发起连接时，于窗口中央显示环形加载提示。
    pub fn render_connecting_overlay(&mut self, ctx: &egui::Context) {
        if self.page == Page::Terminal || self.modal.is_some() {
            return;
        }
        let Some(session) = self
            .sessions
            .iter()
            .find(|s| s.status == crate::app::SessionStatus::Connecting)
        else {
            return;
        };
        let title = format!("正在连接 {}", session.host_name);
        let endpoint = session.endpoint();
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("nimbus_connecting_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(0), Color32::from_rgba_unmultiplied(244, 245, 246, 150));
            });
        egui::Area::new(Id::new("nimbus_connecting_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Frame {
                    inner_margin: Margin::symmetric(24, 22),
                    outer_margin: Margin::ZERO,
                    fill: BG_CARD,
                    stroke: Stroke::new(1.0_f32, BORDER_STRONG),
                    corner_radius: CornerRadius::same(8),
                    shadow: egui::epaint::Shadow::NONE,
                }
                .show(ui, |ui| {
                    ui.set_width(340.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        widgets::spinner(ui, 30.0, BLUE);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            widgets::text_bold(ui, &title, 15.0, TEXT);
                            widgets::text(ui, &endpoint, 12.2, TEXT_3);
                            widgets::text(ui, "正在建立加密通道并校验主机指纹…", 11.2, TEXT_4);
                        });
                    });
                });
            });
    }

    pub fn render_modal(&mut self, ctx: &egui::Context) {
        if self.modal.is_none() {
            return;
        }
        let screen = ctx.screen_rect();
        let anim = ctx.animate_bool_with_time(Id::new("nimbus_modal_anim"), true, 0.15);
        egui::Area::new(Id::new("nimbus_modal_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(rect, CornerRadius::same(0), Color32::from_rgba_unmultiplied(20, 24, 28, (86.0 * anim) as u8));
            });
        self.modal_dispatch(ctx);
    }

    /// 无边框窗口的边缘 / 角落缩放热区，拖动时调用系统原生 BeginResize。
    pub fn render_resize_handles(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let screen = ctx.screen_rect();
        let e = 6.0;
        let c = 12.0;
        let w = screen.width();
        let h = screen.height();
        let mut handles: Vec<(Id, Rect, ResizeDirection, CursorIcon, bool)> = vec![
            (Id::new("resize_n"), Rect::from_min_max(Pos2::new(screen.left() + c, screen.top()), Pos2::new(screen.right() - c, screen.top() + e)), ResizeDirection::North, CursorIcon::ResizeNorth, false),
            (Id::new("resize_s"), Rect::from_min_max(Pos2::new(screen.left() + c, screen.bottom() - e), Pos2::new(screen.right() - c, screen.bottom())), ResizeDirection::South, CursorIcon::ResizeSouth, false),
            (Id::new("resize_w"), Rect::from_min_max(Pos2::new(screen.left(), screen.top() + c), Pos2::new(screen.left() + e, screen.bottom() - c)), ResizeDirection::West, CursorIcon::ResizeWest, false),
            (Id::new("resize_e"), Rect::from_min_max(Pos2::new(screen.right() - e, screen.top() + c), Pos2::new(screen.right(), screen.bottom() - c)), ResizeDirection::East, CursorIcon::ResizeEast, false),
            (Id::new("resize_nw"), Rect::from_min_max(screen.min, Pos2::new(screen.left() + c, screen.top() + c)), ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest, false),
            (Id::new("resize_ne"), Rect::from_min_max(Pos2::new(screen.right() - c, screen.top()), Pos2::new(screen.right(), screen.top() + c)), ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast, false),
            (Id::new("resize_sw"), Rect::from_min_max(Pos2::new(screen.left(), screen.bottom() - c), Pos2::new(screen.left() + c, screen.bottom())), ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest, false),
            (Id::new("resize_se"), Rect::from_min_max(Pos2::new(screen.right() - c, screen.bottom() - c), screen.max), ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast, true),
        ];
        let _ = (w, h);
        for (id, rect, dir, cursor, grip) in handles.drain(..) {
            egui::Area::new(id)
                .order(Order::Foreground)
                .fixed_pos(rect.min)
                .interactable(true)
                .show(ctx, |ui| {
                    ui.set_opacity(1.0);
                    let (r, resp) = ui.allocate_exact_size(rect.size(), Sense::drag());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(cursor);
                    }
                    if resp.hovered() && ui.input(|i| i.pointer.primary_pressed()) {
                        ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
                    }
                    if grip {
                        // 右下角扁平缩放握柄：三条斜线
                        let p = ui.painter();
                        for k in 0..3 {
                            let off = 3.0 + k as f32 * 3.2;
                            let a = Pos2::new(r.right() - off - 3.0, r.bottom() - 2.0);
                            let b = Pos2::new(r.right() - 2.0, r.bottom() - off - 3.0);
                            p.line_segment([a, b], Stroke::new(1.2_f32, alpha(TEXT_4, 150)));
                        }
                    }
                });
        }
    }
}

fn query_nonempty(q: &str) -> bool {
    !q.is_empty()
}

pub fn truncate_text(ui: &Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
    let w = ui.fonts(|f| f.layout_no_wrap(text.to_string(), font.clone(), TEXT).size().x);
    if w <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let test = format!("{out}…");
        let tw = ui.fonts(|f| f.layout_no_wrap(test.clone(), font.clone(), TEXT).size().x);
        if tw > max_w {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

pub fn truncate_text_tooltip(ui: &Ui, text: &str, font: egui::FontId, max_w: f32) -> String {
    truncate_text(ui, text, font, max_w)
}