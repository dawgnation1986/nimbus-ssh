use super::*;
use crate::app::*;
use crate::models::ProcessInfo;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use egui_phosphor::regular as ph;

struct MetricCard<'a> {
    icon: &'a str,
    title: &'a str,
    right_tag: String,
    accent: Color32,
    accent_bg: Color32,
    ring_progress: f32,
    ring_text: String,
    ring_sub: &'a str,
    rows: [(&'a str, String); 3],
    footer: String,
}

fn draw_metric_card(ui: &mut Ui, width: f32, height: f32, m: &MetricCard) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    // 顶部
    let _ = m.accent_bg;
    p.text(Pos2::new(rect.left() + 22.0, rect.top() + 26.0), Align2::CENTER_CENTER, m.icon, font_regular(15.0), m.accent);
    p.text(Pos2::new(rect.left() + 36.0, rect.top() + 26.0), Align2::LEFT_CENTER, m.title, font_medium(12.5), TEXT_2);
    p.text(Pos2::new(rect.right() - 14.0, rect.top() + 26.0), Align2::RIGHT_CENTER, &m.right_tag, font_regular(10.8), TEXT_4);

    // 环形指标
    let center = Pos2::new(rect.left() + 58.0, rect.top() + 98.0);
    let ring_progress = ui.ctx().animate_value_with_time(ui.id().with(("metric_ring", m.title)), m.ring_progress.clamp(0.0, 1.0), 0.30);
    widgets::paint_ring(&p, center, 35.0, 7.0, ring_progress, m.accent, BG_MUTED_2);
    p.text(Pos2::new(center.x, center.y - 6.0), Align2::CENTER_CENTER, &m.ring_text, font_bold(15.5), TEXT);
    p.text(Pos2::new(center.x, center.y + 11.0), Align2::CENTER_CENTER, m.ring_sub, font_regular(9.8), TEXT_4);

    // 右侧明细
    let rx = rect.left() + 112.0;
    let right = rect.right() - 14.0;
    let mut ry = rect.top() + 60.0;
    for (label, value) in m.rows.iter() {
        p.text(Pos2::new(rx, ry), Align2::LEFT_CENTER, *label, font_regular(11.0), TEXT_3);
        let val = crate::shell::truncate_text(ui, value, font_medium(11.8), right - rx - 58.0);
        p.text(Pos2::new(right, ry), Align2::RIGHT_CENTER, val, font_medium(11.8), TEXT);
        ry += 27.0;
    }
    p.line_segment([Pos2::new(rect.left() + 16.0, rect.bottom() - 32.0), Pos2::new(rect.right() - 16.0, rect.bottom() - 32.0)], Stroke::new(1.0_f32, BORDER));
    let foot = crate::shell::truncate_text(ui, &m.footer, font_regular(10.8), width - 32.0);
    p.text(Pos2::new(rect.left() + 16.0, rect.bottom() - 16.0), Align2::LEFT_CENTER, foot, font_regular(10.8), TEXT_4);
}

impl App {
    pub fn page_monitor(&mut self, ui: &mut Ui) {
        self.sync_monitor();
        let ssh_sessions: Vec<(u64, String, String)> = self
            .sessions
            .iter()
            .filter(|s| s.is_ssh() && s.is_connected())
            .map(|s| (s.id, s.host_name.clone(), s.endpoint()))
            .collect();
        let interval = self.data.settings.monitor_interval;

        let mut open_hosts = false;
        let mut refresh_clicked = false;
        let mut switch_to: Option<u64> = None;
        let current_id = self.monitor.session_id;
        let inflight = self.monitor.inflight;
        page_header(ui, "系统监控", Page::Monitor.subtitle(), |ui| {
            if ssh_sessions.is_empty() {
                if widgets::btn(ui, "前往主机资产", Some(ph::HARD_DRIVES), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                    open_hosts = true;
                }
            } else {
                if widgets::btn(ui, "立即刷新", Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, current_id.is_some()).clicked() {
                    refresh_clicked = true;
                }
                let selected_text = current_id
                    .and_then(|id| ssh_sessions.iter().find(|s| s.0 == id))
                    .map(|s| format!("{} · {}", s.1, s.2))
                    .unwrap_or_else(|| "选择 SSH 会话".into());
                egui::ComboBox::from_id_salt("monitor_session_select")
                    .width(240.0)
                    .selected_text(egui::RichText::new(selected_text).font(font_regular(12.3)).color(TEXT))
                    .show_ui(ui, |ui| {
                        for (id, name, ep) in &ssh_sessions {
                            if ui.selectable_label(current_id == Some(*id), format!("{name} · {ep}")).clicked() {
                                switch_to = Some(*id);
                            }
                        }
                    });
                if inflight {
                    widgets::spinner(ui, 14.0, BLUE);
                }
                widgets::text(ui, &format!("每 {} 秒刷新", interval), 11.5, TEXT_4);
            }
        });
        if open_hosts {
            self.navigate(Page::Hosts);
        }
        if let Some(id) = switch_to {
            if self.monitor.session_id != Some(id) {
                self.monitor = MonitorState { session_id: Some(id), force_refresh: true, ..Default::default() };
                self.sync_monitor();
            }
        }
        if refresh_clicked {
            self.monitor.force_refresh = true;
            self.sync_monitor();
        }
        ui.add_space(4.0);

        if ssh_sessions.is_empty() {
            let mut open_new = false;
            empty_card(ui, 470.0, ph::ACTIVITY, "连接一台主机，开始实时监控", "建立 SSH 会话后，Nimbus 会通过 /proc 采集远端 Linux 主机的 CPU、内存、磁盘、负载与网络吞吐，并绘制趋势图。", |ui| {
                if widgets::btn(ui, "前往主机资产", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                    open_hosts = true;
                }
                if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                    open_new = true;
                }
            });
            if open_hosts {
                self.navigate(Page::Hosts);
            }
            if open_new {
                self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
            }
            return;
        }

        let w = ui.available_width();
        if let Some(err) = self.monitor.error.clone() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect(rect, CornerRadius::same(6), RED_BG, Stroke::new(1.0_f32, alpha(RED, 80)), StrokeKind::Inside);
            p.text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::CENTER_CENTER, ph::WARNING_CIRCLE, font_regular(16.0), RED);
            let msg = crate::shell::truncate_text(ui, &format!("采集失败：{err}"), font_regular(12.2), w - 140.0);
            p.text(Pos2::new(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, msg, font_regular(12.2), RED_DARK);
            let btn_rect = Rect::from_min_size(Pos2::new(rect.right() - 88.0, rect.center().y - 14.0), Vec2::new(74.0, 28.0));
            let mut b = ui.new_child(egui::UiBuilder::new().id_salt("monitor_retry_btn").max_rect(btn_rect).layout(Layout::left_to_right(Align::Center)));
            if widgets::btn(&mut b, "重试", Some(ph::ARROW_CLOCKWISE), BtnKind::Primary, BtnSize::Sm, true).clicked() {
                self.monitor.force_refresh = true;
                self.sync_monitor();
            }
            ui.add_space(10.0);
        }

        let Some(stats) = self.monitor.stats.clone() else {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 320.0), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            let c = rect.center();
            widgets::paint_spinner(&p, Pos2::new(c.x, c.y - 30.0), 19.0, 3.3, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
            p.text(Pos2::new(c.x, c.y + 20.0), Align2::CENTER_CENTER, "正在采集远端系统指标…", font_medium(13.5), TEXT);
            p.text(Pos2::new(c.x, c.y + 44.0), Align2::CENTER_CENTER, "首次采样需要约 0.5 - 1 秒，之后按设定间隔自动刷新", font_regular(12.0), TEXT_3);
            return;
        };

        let cpu = stats.cpu_percent.clamp(0.0, 100.0);
        let mem_pct = if stats.mem_total > 0 { stats.mem_used as f32 / stats.mem_total as f32 } else { 0.0 };
        let disk_pct = if stats.disk_total > 0 {
            (stats.disk_used as f32 / stats.disk_total as f32 * 100.0).clamp(0.0, 100.0).min(stats.disk_percent.max(0.0))
        } else {
            stats.disk_percent.clamp(0.0, 100.0)
        };
        // ---------- 阈值告警设置 ----------
        {
            let (trect, _) = ui.allocate_exact_size(Vec2::new(w, 42.0), Sense::hover());
            let tp = ui.painter_at(trect);
            let alerts = {
                let mut v: Vec<String> = Vec::new();
                if cpu >= self.monitor.alert_cpu { v.push(format!("CPU {:.0}% ≥ {:.0}%", cpu, self.monitor.alert_cpu)); }
                if mem_pct * 100.0 >= self.monitor.alert_mem { v.push(format!("内存 {:.0}% ≥ {:.0}%", mem_pct * 100.0, self.monitor.alert_mem)); }
                if disk_pct >= self.monitor.alert_disk { v.push(format!("磁盘 {:.0}% ≥ {:.0}%", disk_pct, self.monitor.alert_disk)); }
                v
            };
            let alerting = !alerts.is_empty();
            tp.rect(trect, CornerRadius::same(6), if alerting { AMBER_BG } else { BG_CARD }, Stroke::new(1.0_f32, if alerting { alpha(AMBER, 150) } else { BORDER }), StrokeKind::Inside);
            if alerting {
                tp.text(Pos2::new(trect.left() + 14.0, trect.center().y), Align2::LEFT_CENTER, ph::WARNING, font_regular(15.0), AMBER_DARK);
                tp.text(Pos2::new(trect.left() + 36.0, trect.center().y), Align2::LEFT_CENTER, format!("资源阈值告警：{}", alerts.join(" · ")), font_medium(12.0), AMBER_DARK);
            } else {
                tp.text(Pos2::new(trect.left() + 14.0, trect.center().y), Align2::LEFT_CENTER, ph::BELL, font_regular(15.0), TEXT_3);
                tp.text(Pos2::new(trect.left() + 36.0, trect.center().y), Align2::LEFT_CENTER, "资源阈值告警：当前各项指标正常", font_regular(12.0), TEXT_3);
            }
            let mut ctl = ui.new_child(egui::UiBuilder::new().id_salt("alert_thresholds").max_rect(trect.shrink2(Vec2::new(10.0, 6.0))).layout(Layout::right_to_left(Align::Center)));
            ctl.spacing_mut().item_spacing.x = 4.0;
            ctl.label(egui::RichText::new("% 磁盘").font(font_regular(11.0)).color(TEXT_3));
            ctl.add(egui::DragValue::new(&mut self.monitor.alert_disk).range(1.0..=100.0).speed(1.0).fixed_decimals(0));
            ctl.label(egui::RichText::new("内存").font(font_regular(11.0)).color(TEXT_3));
            ctl.add(egui::DragValue::new(&mut self.monitor.alert_mem).range(1.0..=100.0).speed(1.0).fixed_decimals(0));
            ctl.label(egui::RichText::new("CPU").font(font_regular(11.0)).color(TEXT_3));
            ctl.add(egui::DragValue::new(&mut self.monitor.alert_cpu).range(1.0..=100.0).speed(1.0).fixed_decimals(0));
            ctl.label(egui::RichText::new("告警阈值：").font(font_regular(11.0)).color(TEXT_4));
        }
        ui.add_space(10.0);

        // ---------- 四个核心指标（窄窗口自动改为 2 x 2） ----------
        let gap = 14.0;
        let narrow = w < 1020.0;
        let cols = if narrow { 2usize } else { 4usize };
        let card_w = (w - gap * (cols - 1) as f32) / cols as f32;
        let card_h = 164.0;
        let load_pct = if stats.cores > 0 { stats.load1 / stats.cores as f32 } else { 0.0 };
        let cpu_card = MetricCard {
            icon: ph::CPU,
            title: "CPU 使用率",
            right_tag: format!("{} 核心", stats.cores.max(1)),
            accent: BLUE,
            accent_bg: BLUE_SOFT,
            ring_progress: cpu / 100.0,
            ring_text: format!("{:.0}%", cpu),
            ring_sub: "使用率",
            rows: [
                ("1 分钟负载", format!("{:.2}", stats.load1)),
                ("5 分钟负载", format!("{:.2}", stats.load5)),
                ("15 分钟负载", format!("{:.2}", stats.load15)),
            ],
            footer: format!("当前进程 {} · 采样自 /proc/stat", stats.processes),
        };
        let mem_card = MetricCard {
            icon: ph::MEMORY,
            title: "内存使用",
            right_tag: format!("总计 {}", format_bytes(stats.mem_total)),
            accent: SKY,
            accent_bg: alpha(SKY, 22),
            ring_progress: mem_pct,
            ring_text: format!("{:.0}%", mem_pct * 100.0),
            ring_sub: "已使用",
            rows: [
                ("已用内存", format_bytes(stats.mem_used)),
                ("可用内存", format_bytes(stats.mem_available)),
                ("交换分区", if stats.swap_total > 0 { format!("{} / {}", format_bytes(stats.swap_used), format_bytes(stats.swap_total)) } else { "未启用".into() }),
            ],
            footer: format!("内存总量 {} · 采样自 /proc/meminfo", format_bytes(stats.mem_total)),
        };
        let disk_card = MetricCard {
            icon: ph::HARD_DRIVES,
            title: "磁盘使用",
            right_tag: stats.disk_mount.clone(),
            accent: INDIGO,
            accent_bg: alpha(INDIGO, 20),
            ring_progress: disk_pct / 100.0,
            ring_text: format!("{:.0}%", disk_pct),
            ring_sub: "已使用",
            rows: [
                ("已用空间", format_bytes(stats.disk_used)),
                ("总容量", format_bytes(stats.disk_total)),
                ("剩余空间", format_bytes(stats.disk_total.saturating_sub(stats.disk_used))),
            ],
            footer: format!("根文件系统 {} · 来自 df -P", if stats.disk_mount.is_empty() { "/" } else { stats.disk_mount.as_str() }),
        };
        let load_card = MetricCard {
            icon: ph::GAUGE,
            title: "系统负载",
            right_tag: format!("{} 核心", stats.cores.max(1)),
            accent: GREEN_DARK,
            accent_bg: GREEN_BG,
            ring_progress: load_pct.clamp(0.0, 1.0),
            ring_text: format!("{:.2}", stats.load1),
            ring_sub: "1 分钟",
            rows: [
                ("5 分钟负载", format!("{:.2}", stats.load5)),
                ("15 分钟负载", format!("{:.2}", stats.load15)),
                ("运行进程", format!("{}", stats.processes)),
            ],
            footer: format!("每核心平均负载 {:.2}", load_pct),
        };
        let metric_cards = [&cpu_card, &mem_card, &disk_card, &load_card];
        for chunk in metric_cards.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for card in chunk {
                    draw_metric_card(ui, card_w, card_h, card);
                }
            });
            ui.add_space(gap);
        }

        // ---------- CPU 趋势 + 网络吞吐 ----------
        let net_w = 380.0;
        let trend_w = w - net_w - gap;
        let row2_h = 238.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            // CPU 趋势
            let (rect, _) = ui.allocate_exact_size(Vec2::new(trend_w, row2_h), Sense::hover());
            let p = ui.painter_at(rect);
            p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            p.text(Pos2::new(rect.left() + 18.0, rect.top() + 26.0), Align2::LEFT_CENTER, "CPU 使用趋势", font_medium(13.5), TEXT);
            p.text(Pos2::new(rect.left() + 18.0, rect.top() + 46.0), Align2::LEFT_CENTER, format!("最近 64 次采样 · 每 {} 秒刷新一次", interval), font_regular(11.2), TEXT_4);
            let pct_label = format!("当前 {:.1}%", cpu);
            p.text(Pos2::new(rect.right() - 18.0, rect.top() + 26.0), Align2::RIGHT_CENTER, &pct_label, font_medium(11.2), BLUE_DARK);

            let chart = Rect::from_min_max(Pos2::new(rect.left() + 48.0, rect.top() + 70.0), Pos2::new(rect.right() - 22.0, rect.bottom() - 30.0));
            let history: Vec<f32> = self.monitor.cpu_history.iter().cloned().collect();
            for i in 0..=4 {
                let y = chart.top() + chart.height() * i as f32 / 4.0;
                let label = format!("{}%", 100 - i * 25);
                p.text(Pos2::new(chart.left() - 8.0, y), Align2::RIGHT_CENTER, label, font_mono(9.8), TEXT_4);
            }
            widgets::paint_area_chart(&p, chart, &history, 100.0, BLUE, 38);
            if history.len() < 2 {
                p.text(chart.center(), Align2::CENTER_CENTER, "正在积累采样数据...", font_regular(12.0), TEXT_4);
            }
            p.text(Pos2::new(chart.left(), chart.bottom() + 16.0), Align2::LEFT_CENTER, "64 次采样前", font_regular(10.2), TEXT_4);
            p.text(Pos2::new(chart.center().x, chart.bottom() + 16.0), Align2::CENTER_CENTER, "时间", font_regular(10.2), TEXT_4);
            p.text(Pos2::new(chart.right(), chart.bottom() + 16.0), Align2::RIGHT_CENTER, "现在", font_regular(10.2), TEXT_4);

            // 网络吞吐
            let (nrect, _) = ui.allocate_exact_size(Vec2::new(net_w, row2_h), Sense::hover());
            let np = ui.painter_at(nrect);
            np.rect(nrect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            np.text(Pos2::new(nrect.left() + 18.0, nrect.top() + 26.0), Align2::LEFT_CENTER, "网络吞吐", font_medium(13.5), TEXT);
            np.text(Pos2::new(nrect.left() + 18.0, nrect.top() + 46.0), Align2::LEFT_CENTER, "实时速率 · 来自 /proc/net/dev", font_regular(11.2), TEXT_4);
            let live = Pos2::new(nrect.right() - 46.0, nrect.top() + 26.0);
            np.circle_filled(live, 3.0, GREEN);
            np.text(Pos2::new(nrect.right() - 18.0, nrect.top() + 26.0), Align2::RIGHT_CENTER, "实时", font_regular(11.0), TEXT_3);

            let rx: Vec<f32> = self.monitor.rx_history.iter().map(|v| *v as f32).collect();
            let tx: Vec<f32> = self.monitor.tx_history.iter().map(|v| *v as f32).collect();
            let max_net = rx.iter().chain(tx.iter()).cloned().fold(1024.0f32, f32::max) * 1.2;
            let rows = [
                (ph::ARROW_DOWN, BLUE, BLUE_SOFT, "下行速率", format_rate(stats.rx_rate), format!("累计接收 {}", format_bytes(stats.net_rx)), &rx, nrect.top() + 74.0),
                (ph::ARROW_UP, GREEN_DARK, GREEN_BG, "上行速率", format_rate(stats.tx_rate), format!("累计发送 {}", format_bytes(stats.net_tx)), &tx, nrect.top() + 152.0),
            ];
            for (icon, fg, _bg, label, value, total, data, y0) in rows {
                np.text(Pos2::new(nrect.left() + 24.0, y0 + 12.0), Align2::CENTER_CENTER, icon, font_regular(14.5), fg);
                np.text(Pos2::new(nrect.left() + 38.0, y0 + 6.0), Align2::LEFT_CENTER, label, font_regular(11.2), TEXT_3);
                np.text(Pos2::new(nrect.left() + 38.0, y0 + 25.0), Align2::LEFT_CENTER, value, font_bold(16.0), TEXT);
                np.text(Pos2::new(nrect.left() + 38.0, y0 + 43.0), Align2::LEFT_CENTER, total, font_regular(10.4), TEXT_4);
                let mini = Rect::from_min_max(Pos2::new(nrect.left() + 208.0, y0 + 4.0), Pos2::new(nrect.right() - 18.0, y0 + 56.0));
                widgets::paint_area_chart(&np, mini, data, max_net, fg, 30);
            }
            np.line_segment([Pos2::new(nrect.left() + 18.0, nrect.top() + 142.0), Pos2::new(nrect.right() - 18.0, nrect.top() + 142.0)], Stroke::new(1.0_f32, BORDER));
        });
        ui.add_space(gap);

        // ---------- 主机信息 ----------
        let info_h = 122.0;
        let (irect, _) = ui.allocate_exact_size(Vec2::new(w, info_h), Sense::hover());
        let ip = ui.painter_at(irect);
        ip.rect(irect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        ip.text(Pos2::new(irect.left() + 18.0, irect.top() + 24.0), Align2::LEFT_CENTER, "主机信息", font_medium(13.5), TEXT);
        let sampled = if stats.sampled_at > 0 { format_datetime(stats.sampled_at) } else { "—".into() };
        ip.text(Pos2::new(irect.right() - 18.0, irect.top() + 24.0), Align2::RIGHT_CENTER, format!("采样时间 {sampled}"), font_regular(11.0), TEXT_4);
        let session_ep = current_id
            .and_then(|id| self.sessions.iter().find(|s| s.id == id))
            .map(|s| s.endpoint())
            .unwrap_or_else(|| "SSH".into());
        let col_w = (w - 36.0) / 4.0;
        let items: [(&str, String); 8] = [
            ("主机名", if stats.hostname.is_empty() { "—".into() } else { stats.hostname.clone() }),
            ("操作系统", if stats.os_name.is_empty() { "—".into() } else { stats.os_name.clone() }),
            ("内核版本", if stats.kernel.is_empty() { "—".into() } else { stats.kernel.clone() }),
            ("运行时间", format_uptime(stats.uptime_secs)),
            ("CPU 核心", format!("{} 核", stats.cores.max(1))),
            ("进程数量", format!("{}", stats.processes)),
            ("会话地址", session_ep),
            ("数据来源", "SSH /proc 实时采集".into()),
        ];
        for (i, (label, value)) in items.iter().enumerate() {
            let col = i % 4;
            let row = i / 4;
            let x = irect.left() + 18.0 + col as f32 * col_w;
            let base_y = irect.top() + if row == 0 { 54.0 } else { 90.0 };
            ip.text(Pos2::new(x, base_y), Align2::LEFT_CENTER, *label, font_regular(10.8), TEXT_4);
            let val = crate::shell::truncate_text(ui, value, font_medium(12.2), col_w - 20.0);
            ip.text(Pos2::new(x, base_y + 16.0), Align2::LEFT_CENTER, val, font_medium(12.2), TEXT_2);
        }
        ui.add_space(gap);

        // ---------- 磁盘分区 + 网卡流量 ----------
        let sub_w = (w - gap) / 2.0;
        let sub_h = 170.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let (drect, _) = ui.allocate_exact_size(Vec2::new(sub_w, sub_h), Sense::hover());
            let dp = ui.painter_at(drect);
            dp.rect(drect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            dp.text(Pos2::new(drect.left() + 18.0, drect.top() + 24.0), Align2::LEFT_CENTER, "磁盘分区", font_medium(13.5), TEXT);
            dp.text(Pos2::new(drect.right() - 18.0, drect.top() + 24.0), Align2::RIGHT_CENTER, format!("{} 个挂载点", stats.disks.len()), font_regular(11.0), TEXT_4);
            dp.line_segment([Pos2::new(drect.left(), drect.top() + 44.0), Pos2::new(drect.right(), drect.top() + 44.0)], Stroke::new(1.0_f32, BORDER));
            if stats.disks.is_empty() {
                dp.text(Pos2::new(drect.left() + 18.0, drect.top() + 78.0), Align2::LEFT_CENTER, "远端未返回磁盘分区信息", font_regular(12.0), TEXT_3);
            } else {
                for (i, d) in stats.disks.iter().take(4).enumerate() {
                    let y = drect.top() + 62.0 + i as f32 * 25.0;
                    let col = if d.percent >= 90.0 { RED_DARK } else if d.percent >= 75.0 { AMBER_DARK } else { TEXT_2 };
                    let dev = crate::shell::truncate_text(ui, &d.device, font_mono(11.2), sub_w * 0.34);
                    dp.text(Pos2::new(drect.left() + 18.0, y), Align2::LEFT_CENTER, dev, font_mono(11.2), TEXT);
                    dp.text(Pos2::new(drect.left() + sub_w * 0.44, y), Align2::LEFT_CENTER, crate::shell::truncate_text(ui, &d.mount, font_regular(11.2), sub_w * 0.24), font_regular(11.2), TEXT_3);
                    dp.text(Pos2::new(drect.right() - 18.0, y), Align2::RIGHT_CENTER, format!("{:.0}%  ·  {} / {}", d.percent, format_bytes(d.used), format_bytes(d.total)), font_mono(10.8), col);
                }
            }

            let (nrect, _) = ui.allocate_exact_size(Vec2::new(sub_w, sub_h), Sense::hover());
            let np = ui.painter_at(nrect);
            np.rect(nrect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            np.text(Pos2::new(nrect.left() + 18.0, nrect.top() + 24.0), Align2::LEFT_CENTER, "网卡流量", font_medium(13.5), TEXT);
            np.text(Pos2::new(nrect.right() - 18.0, nrect.top() + 24.0), Align2::RIGHT_CENTER, "每接口实时速率 · /proc/net/dev", font_regular(11.0), TEXT_4);
            np.line_segment([Pos2::new(nrect.left(), nrect.top() + 44.0), Pos2::new(nrect.right(), nrect.top() + 44.0)], Stroke::new(1.0_f32, BORDER));
            if stats.nets.is_empty() {
                np.text(Pos2::new(nrect.left() + 18.0, nrect.top() + 78.0), Align2::LEFT_CENTER, "远端未返回网卡接口信息（已忽略 lo）", font_regular(12.0), TEXT_3);
            } else {
                for (i, n) in stats.nets.iter().take(4).enumerate() {
                    let y = nrect.top() + 62.0 + i as f32 * 25.0;
                    np.text(Pos2::new(nrect.left() + 18.0, y), Align2::LEFT_CENTER, crate::shell::truncate_text(ui, &n.name, font_mono(11.5), sub_w * 0.28), font_mono(11.5), TEXT);
                    np.text(Pos2::new(nrect.right() - 18.0, y), Align2::RIGHT_CENTER, format!("↓ {}   ↑ {}", format_rate(n.rx_rate), format_rate(n.tx_rate)), font_mono(11.0), TEXT_2);
                    np.text(Pos2::new(nrect.left() + sub_w * 0.52, y), Align2::LEFT_CENTER, format!("累计 ↓ {} ↑ {}", format_bytes(n.rx), format_bytes(n.tx)), font_regular(10.4), TEXT_4);
                }
            }
        });
        ui.add_space(gap);

        // ---------- 进程快照（支持搜索 / 排序 / 任意 PID） ----------
        let all_procs = self.monitor.processes.clone();
        let loaded_procs = self.monitor.processes_loaded;
        let mut kill_req: Option<(u32, String, String)> = None;
        let mut open_kill_pid = false;
        let q = self.monitor.proc_search.trim().to_lowercase();
        let mut procs: Vec<ProcessInfo> = all_procs
            .iter()
            .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.pid.to_string().contains(&q))
            .cloned()
            .collect();
        match self.monitor.proc_sort {
            1 => procs.sort_by(|a, b| b.mem.partial_cmp(&a.mem).unwrap_or(std::cmp::Ordering::Equal)),
            2 => procs.sort_by_key(|p| p.pid),
            3 => procs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            _ => procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal)),
        }
        let matched = procs.len();
        let shown: Vec<ProcessInfo> = procs.into_iter().take(12).collect();
        ui.horizontal(|ui| {
            widgets::input(ui, "proc_search", &mut self.monitor.proc_search, "搜索进程名或 PID", 240.0, 34.0, Some(ph::MAGNIFYING_GLASS));
            ui.add_space(4.0);
            for (idx, label) in ["CPU 降序", "内存降序", "PID 升序", "名称"].iter().enumerate() {
                if widgets::chip(ui, label, self.monitor.proc_sort == idx as u8).clicked() {
                    self.monitor.proc_sort = idx as u8;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::btn(ui, "按 PID 结束进程", Some(ph::PROHIBIT), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
                    open_kill_pid = true;
                }
            });
        });
        ui.add_space(8.0);
        let row_h = 28.0;
        let rows_h = if shown.is_empty() { 54.0 } else { shown.len() as f32 * row_h + if matched > shown.len() { 24.0 } else { 0.0 } };
        let pcard_h = 70.0 + 32.0 + rows_h + 10.0;
        let (prect, _) = ui.allocate_exact_size(Vec2::new(w, pcard_h), Sense::hover());
        let pp = ui.painter_at(prect);
        pp.rect(prect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        pp.text(Pos2::new(prect.left() + 18.0, prect.top() + 24.0), Align2::LEFT_CENTER, "进程快照", font_medium(13.5), TEXT);
        pp.text(Pos2::new(prect.left() + 84.0, prect.top() + 24.5), Align2::LEFT_CENTER, format!("ps 实时采集前 {} 个进程 · 匹配 {} 个 · 显示前 {} 个", all_procs.len(), matched, shown.len()), font_regular(11.2), TEXT_4);
        pp.text(Pos2::new(prect.right() - 18.0, prect.top() + 24.0), Align2::RIGHT_CENTER, "支持任意 PID 结束", font_regular(11.0), TEXT_4);
        pp.line_segment([Pos2::new(prect.left(), prect.top() + 48.0), Pos2::new(prect.right(), prect.top() + 48.0)], Stroke::new(1.0_f32, BORDER));
        let th = Rect::from_min_size(Pos2::new(prect.left() + 1.0, prect.top() + 49.0), Vec2::new(w - 2.0, 32.0));
        pp.rect_filled(th, CornerRadius::same(0), BG_MUTED);
        let hy = th.center().y;
        let cpu_x = prect.left() + (w * 0.66).max(360.0);
        let mem_x = prect.left() + (w * 0.84).max(520.0);
        pp.text(Pos2::new(th.left() + 18.0, hy), Align2::LEFT_CENTER, "PID", font_medium(11.0), TEXT_4);
        pp.text(Pos2::new(th.left() + 104.0, hy), Align2::LEFT_CENTER, "进程", font_medium(11.0), TEXT_4);
        pp.text(Pos2::new(cpu_x, hy), Align2::RIGHT_CENTER, "CPU", font_medium(11.0), TEXT_4);
        pp.text(Pos2::new(mem_x, hy), Align2::RIGHT_CENTER, "内存", font_medium(11.0), TEXT_4);
        pp.text(Pos2::new(prect.right() - 63.0, hy), Align2::CENTER_CENTER, "操作", font_medium(11.0), TEXT_4);
        if shown.is_empty() {
            let msg = if !loaded_procs { "正在采集远端进程快照…" } else if all_procs.is_empty() { "远端未返回进程列表（需要支持 ps 的 Linux 系统）" } else { "没有匹配的进程，换个关键词试试" };
            let ly = th.bottom() + 27.0;
            if !loaded_procs {
                widgets::paint_spinner(&pp, Pos2::new(prect.left() + 26.0, ly), 6.0, 1.9, BLUE, alpha(BLUE, 40), ui.input(|i| i.time));
                pp.text(Pos2::new(prect.left() + 44.0, ly), Align2::LEFT_CENTER, msg, font_regular(12.0), TEXT_3);
            } else {
                pp.text(Pos2::new(prect.left() + 18.0, ly), Align2::LEFT_CENTER, msg, font_regular(12.0), TEXT_3);
            }
        } else {
            let mut ry = th.bottom() + 1.0;
            for (i, proc) in shown.iter().enumerate() {
                let cy = ry + row_h * 0.5;
                if i % 2 == 1 {
                    pp.rect_filled(Rect::from_min_size(Pos2::new(prect.left() + 1.0, ry), Vec2::new(w - 2.0, row_h)), CornerRadius::same(0), alpha(BG_MUTED, 120));
                }
                if i > 0 {
                    pp.line_segment([Pos2::new(prect.left() + 14.0, ry), Pos2::new(prect.right() - 14.0, ry)], Stroke::new(1.0_f32, alpha(BORDER, 150)));
                }
                let cpu_color = if proc.cpu >= 50.0 { RED_DARK } else if proc.cpu >= 15.0 { AMBER_DARK } else { TEXT_2 };
                let mem_color = if proc.mem >= 30.0 { AMBER_DARK } else { TEXT_2 };
                pp.text(Pos2::new(th.left() + 18.0, cy), Align2::LEFT_CENTER, format!("{}", proc.pid), font_mono(11.2), TEXT_3);
                let pname = crate::shell::truncate_text(ui, &proc.name, font_medium(12.0), (cpu_x - th.left() - 140.0).max(120.0));
                pp.text(Pos2::new(th.left() + 104.0, cy), Align2::LEFT_CENTER, pname, font_medium(12.0), TEXT);
                pp.text(Pos2::new(cpu_x, cy), Align2::RIGHT_CENTER, format!("{:.1}%", proc.cpu), font_mono(11.5), cpu_color);
                pp.text(Pos2::new(mem_x, cy), Align2::RIGHT_CENTER, format!("{:.1}%", proc.mem), font_mono(11.5), mem_color);
                for (idx, (label, sig, x_center)) in [
                    ("结束", "TERM", prect.right() - 84.0),
                    ("强杀", "KILL", prect.right() - 36.0),
                ]
                .iter()
                .enumerate()
                {
                    let brect = Rect::from_center_size(Pos2::new(*x_center, cy), Vec2::new(42.0, 22.0));
                    let resp = ui.interact(brect, ui.id().with(("proc_kill_btn", proc.pid, idx)), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
                    }
                    let ht = ui.ctx().animate_bool_with_time(resp.id.with("pk_ht"), resp.hovered(), 0.10);
                    let bg = widgets::lerp_color(BG_CARD, RED_BG, ht);
                    let border = widgets::lerp_color(alpha(RED, 70), alpha(RED, 150), ht);
                    let fg = widgets::lerp_color(TEXT_3, RED_DARK, ht.max(0.35));
                    pp.rect(brect, CornerRadius::same(4), bg, Stroke::new(1.0_f32, border), StrokeKind::Inside);
                    pp.text(brect.center(), Align2::CENTER_CENTER, *label, font_medium(10.5), fg);
                    if resp.clicked() {
                        kill_req = Some((proc.pid, proc.name.clone(), sig.to_string()));
                    }
                }
                ry += row_h;
            }
            if matched > shown.len() {
                pp.text(Pos2::new(prect.left() + 18.0, ry + 14.0), Align2::LEFT_CENTER, format!("仅显示前 {} 个，共匹配 {} 个进程；可用搜索框缩小范围", shown.len(), matched), font_regular(10.8), TEXT_4);
            }
        }
        if open_kill_pid {
            self.modal = Some(Modal::KillPid { pid: String::new(), signal: "TERM".into(), error: None });
        }
        if let Some((pid, name, sig)) = kill_req {
            if let Some(sid) = self.monitor.session_id {
                let (title, label, msg) = if sig == "KILL" {
                    (
                        "强制结束远端进程",
                        "强制结束（SIGKILL）",
                        format!("确定要向远端进程「{name}」（PID {pid}）发送 SIGKILL 吗？\n\n进程会被内核立即终止，未保存的数据可能丢失，且无法被进程自身清理。此操作无法撤销。"),
                    )
                } else {
                    (
                        "结束远端进程",
                        "结束进程（SIGTERM）",
                        format!("确定要向远端进程「{name}」（PID {pid}）发送 SIGTERM 吗？\n\n进程会收到正常终止信号并尽量自行退出；若未退出可稍后使用「强杀」发送 SIGKILL。"),
                    )
                };
                self.modal = Some(Modal::Confirm {
                    title: title.into(),
                    message: msg,
                    confirm_label: label.into(),
                    danger: true,
                    action: ConfirmAction::KillProcess { session_id: sid, pid, name, signal: sig },
                });
            }
        }
        ui.add_space(14.0);
    }
}