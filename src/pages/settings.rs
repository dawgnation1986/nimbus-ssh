use super::*;
use crate::app::*;
use crate::events::NoticeKind;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};
use egui_phosphor::regular as ph;

#[derive(Default)]
struct ConnOutcome {
    user_changed: bool,
    port_changed: bool,
    interval_changed: bool,
    reconnect_changed: bool,
}

fn theme_option(ui: &mut Ui, selected: bool, dark: bool, title: &str, desc: &str, w: f32, h: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let sel_t = ui.ctx().animate_bool_with_time(resp.id.with("theme_sel"), selected, 0.14);
    let hov_t = ui.ctx().animate_bool_with_time(resp.id.with("theme_hov"), resp.hovered() && !selected, 0.10);
    let p = ui.painter_at(rect);
    let mut bg = widgets::lerp_color(Color32::WHITE, BG_MUTED, hov_t);
    let mut stroke = widgets::lerp_color(BORDER, BORDER_STRONG, hov_t);
    if sel_t > 0.0 {
        bg = widgets::lerp_color(bg, BLUE_SOFT, sel_t);
        stroke = widgets::lerp_color(stroke, BLUE, sel_t);
    }
    p.rect(rect, CornerRadius::same(4), bg, Stroke::new(1.0 + 0.5 * sel_t, stroke), StrokeKind::Inside);
    // 迷你终端预览
    let mini = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.center().y - 22.0), Vec2::new(54.0, 44.0));
    let (mbg, mline, maccent) = if dark {
        (Color32::from_rgb(17, 21, 27), Color32::from_rgb(110, 119, 130), BLUE_LIGHT)
    } else {
        (Color32::WHITE, Color32::from_rgb(203, 213, 225), BLUE)
    };
    p.rect(mini, CornerRadius::same(4), mbg, Stroke::new(1.0_f32, if dark { Color32::from_rgb(48, 56, 66) } else { BORDER }), StrokeKind::Inside);
    for (i, frac) in [0.62f32, 0.42, 0.72].iter().enumerate() {
        let y = mini.top() + 11.0 + i as f32 * 8.0;
        p.line_segment([Pos2::new(mini.left() + 7.0, y), Pos2::new(mini.left() + 7.0 + (mini.width() - 14.0) * frac, y)], Stroke::new(2.0_f32, if i == 0 { maccent } else { mline }));
    }
    let cur = Rect::from_min_size(Pos2::new(mini.left() + 7.0, mini.top() + 33.0), Vec2::new(2.6, 7.0));
    p.rect_filled(cur, CornerRadius::same(1), maccent);
    p.text(Pos2::new(rect.left() + 74.0, rect.center().y - 8.5), Align2::LEFT_CENTER, title, font_medium(12.4), if selected { BLUE_DARK } else { TEXT });
    p.text(Pos2::new(rect.left() + 74.0, rect.center().y + 9.0), Align2::LEFT_CENTER, desc, font_regular(10.2), TEXT_3);
    let c = Pos2::new(rect.right() - 15.0, rect.center().y);
    p.circle_stroke(c, 7.0, Stroke::new(1.4_f32, widgets::lerp_color(BORDER_STRONG, BLUE, sel_t)));
    if sel_t > 0.0 {
        p.circle_filled(c, 3.8 * sel_t, BLUE);
    }
    resp
}

fn font_slider(ui: &mut Ui, value: &mut f32, min: f32, max: f32, step: f32, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 28.0), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let track = Rect::from_min_max(Pos2::new(rect.left() + 7.0, rect.center().y - 3.0), Pos2::new(rect.right() - 7.0, rect.center().y + 3.0));
    let frac = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let p = ui.painter();
    p.rect_filled(track, CornerRadius::same(3), BG_MUTED_2);
    let kx = track.left() + track.width() * frac;
    if kx > track.left() {
        p.rect_filled(Rect::from_min_max(track.min, Pos2::new(kx, track.bottom())), CornerRadius::same(3), BLUE);
    }
    let knob = Pos2::new(kx, rect.center().y);
    p.circle_filled(knob, 8.0, Color32::WHITE);
    p.circle_stroke(knob, 7.6, Stroke::new(2.0_f32, BLUE));
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let snapped = (((min + t * (max - min)) / step).round() * step).clamp(min, max);
            if (snapped - *value).abs() > 0.001 {
                *value = snapped;
                return true;
            }
        }
    }
    false
}

fn card_header(ui: &Ui, rect: Rect, icon: &str, title: &str, subtitle: &str, _accent: Color32, _accent_bg: Color32) {
    let p = ui.painter_at(rect);
    p.text(Pos2::new(rect.left() + 26.0, rect.top() + 28.0), Align2::CENTER_CENTER, icon, font_regular(16.0), TEXT_3);
    p.text(Pos2::new(rect.left() + 40.0, rect.top() + 27.0), Align2::LEFT_CENTER, title, font_medium(13.5), TEXT);
    p.text(Pos2::new(rect.left() + 40.0, rect.top() + 45.0), Align2::LEFT_CENTER, subtitle, font_regular(11.5), TEXT_3);
    p.line_segment([Pos2::new(rect.left() + 20.0, rect.top() + 64.0), Pos2::new(rect.right() - 20.0, rect.top() + 64.0)], Stroke::new(1.0_f32, BORDER));
}

impl App {
    pub fn page_settings(&mut self, ui: &mut Ui) {
        self.refresh_known_hosts();
        let mut reset = false;
        page_header(ui, "设置", Page::Settings.subtitle(), |ui| {
            if widgets::btn(ui, "恢复默认设置", Some(ph::ARROW_COUNTER_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                reset = true;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                widgets::icon_widget(ui, ph::CHECK, 13.0, TEXT_3);
                widgets::text(ui, "更改自动保存", 11.5, TEXT_3);
            });
        });
        if reset {
            self.data.settings = Settings::default();
            self.quick.port = self.data.settings.default_port.to_string();
            self.quick.user = self.data.settings.default_user.clone();
            ui.data_mut(|d| d.insert_temp(egui::Id::new("nimbus_settings_port_buf"), self.data.settings.default_port.to_string()));
            self.save();
            self.toast(NoticeKind::Success, "已恢复默认设置");
        }
        ui.add_space(4.0);

        let w = ui.available_width();

        // ================= 终端外观 =================
        let appearance_h = 320.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, appearance_h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        card_header(ui, rect, ph::TERMINAL_WINDOW, "终端外观", "调整主题、字号与光标闪烁，左侧实时预览", BLUE, BLUE_SOFT);

        let preview_w = ((w - 40.0) * 0.47).clamp(330.0, 520.0);
        let preview_h = 226.0;
        let preview = Rect::from_min_size(Pos2::new(rect.left() + 20.0, rect.top() + 76.0), Vec2::new(preview_w, preview_h));
        let controls_x = preview.right() + 24.0;
        let controls_w = (rect.right() - 20.0 - controls_x).max(240.0);
        let controls_rect = Rect::from_min_size(Pos2::new(controls_x, rect.top() + 74.0), Vec2::new(controls_w, 230.0));
        let mut ctl = ui.new_child(
            UiBuilder::new()
                .id_salt("settings_controls")
                .max_rect(controls_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        ctl.set_clip_rect(rect);
        widgets::text_medium(&mut ctl, "配色主题", 12.5, TEXT_2);
        ctl.add_space(5.0);
        let opt_w = ((ctl.available_width() - 10.0) / 2.0).max(120.0);
        let mut theme_changed: Option<String> = None;
        ctl.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if theme_option(ui, self.data.settings.term_theme != "dark", false, "浅色主题", "白蓝 · 默认", opt_w, 68.0).clicked() {
                theme_changed = Some("light".into());
            }
            if theme_option(ui, self.data.settings.term_theme == "dark", true, "深色主题", "深蓝 · 护眼", opt_w, 68.0).clicked() {
                theme_changed = Some("dark".into());
            }
        });
        if let Some(t) = theme_changed {
            if self.data.settings.term_theme != t {
                self.data.settings.term_theme = t;
                self.save();
            }
        }
        ctl.add_space(12.0);
        let mut size_changed = false;
        let slider_w = (ctl.available_width() - 236.0).clamp(90.0, 190.0);
        ctl.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            widgets::text_medium(ui, "终端字号", 12.5, TEXT_2);
            let minus = widgets::icon_btn_colored(ui, ph::MINUS, TEXT_2, BG_MUTED, Some("减小字号"));
            if minus.clicked() {
                self.data.settings.term_font_size = (self.data.settings.term_font_size - 0.5).clamp(12.0, 20.0);
                size_changed = true;
            }
            let mut size = self.data.settings.term_font_size;
            if font_slider(ui, &mut size, 12.0, 20.0, 0.5, slider_w) {
                self.data.settings.term_font_size = size;
                size_changed = true;
            }
            let plus = widgets::icon_btn_colored(ui, ph::PLUS, TEXT_2, BG_MUTED, Some("增大字号"));
            if plus.clicked() {
                self.data.settings.term_font_size = (self.data.settings.term_font_size + 0.5).clamp(12.0, 20.0);
                size_changed = true;
            }
            let size_text = format!("{:.1} px", self.data.settings.term_font_size);
            widgets::text_bold(ui, size_text, 12.2, BLUE_DARK);
        });
        if size_changed {
            self.save();
        }
        ctl.add_space(10.0);
        let mut blink = self.data.settings.cursor_blink;
        ctl.horizontal(|ui| {
            widgets::text_medium(ui, "光标闪烁", 12.5, TEXT_2);
            ui.add_space(4.0);
            let hint_max = (ui.available_width() - 60.0).max(60.0);
            let hint = crate::shell::truncate_text(ui, "关闭后光标常亮", font_regular(11.0), hint_max);
            widgets::text(ui, hint, 11.0, TEXT_4);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::toggle(ui, &mut blink).changed() {
                    self.data.settings.cursor_blink = blink;
                    self.save();
                }
            });
        });
        ctl.add_space(8.0);
        let status = format!(
            "当前：{}主题 · 字号 {:.1} px · 光标{}",
            if self.data.settings.term_theme == "dark" { "深色" } else { "浅色" },
            self.data.settings.term_font_size,
            if self.data.settings.cursor_blink { "闪烁" } else { "常亮" }
        );
        ctl.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            widgets::icon_widget(ui, ph::INFO, 13.5, BLUE);
            widgets::text(ui, status, 11.0, TEXT_3);
        });

        // 左侧终端主题预览（仅展示配色语义，不含虚构主机或运行数据）
        let theme = crate::terminal::terminal_theme(&self.data.settings.term_theme);
        let dark = theme.dark;
        let pp = ui.painter_at(preview);
        pp.rect(preview, CornerRadius::same(6), theme.bg, Stroke::new(1.0_f32, if dark { Color32::from_rgb(30, 41, 59) } else { BORDER }), StrokeKind::Inside);
        let head = Rect::from_min_size(preview.min, Vec2::new(preview.width(), 30.0));
        let head_bg = if dark { Color32::from_rgb(17, 25, 42) } else { BG_MUTED };
        pp.rect_filled(head, CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 }, head_bg);
        pp.line_segment([Pos2::new(preview.left(), head.bottom()), Pos2::new(preview.right(), head.bottom())], Stroke::new(1.0_f32, if dark { Color32::from_rgb(30, 41, 59) } else { BORDER }));
        for (i, c) in [RED, AMBER, GREEN].iter().enumerate() {
            pp.circle_filled(Pos2::new(preview.left() + 15.0 + i as f32 * 11.0, head.center().y), 3.2, *c);
        }
        pp.text(Pos2::new(preview.left() + 54.0, head.center().y), Align2::LEFT_CENTER, format!("终端预览 · {}主题", if dark { "深色" } else { "浅色" }), font_mono(9.8), if dark { Color32::from_rgb(100, 116, 139) } else { TEXT_4 });

        let fs = (self.data.settings.term_font_size * 0.78).clamp(10.0, 15.5);
        let line_h = (fs * 1.55).max(17.0);
        let ansi = &theme.ansi;
        let fg = theme.fg;
        let subtle = if dark { Color32::from_rgb(100, 116, 139) } else { TEXT_3 };
        let prompt_color = ansi[2];
        let path_color = ansi[4];
        let out_color = if dark { Color32::from_rgb(148, 163, 184) } else { TEXT_2 };
        let mut y = preview.top() + 49.0;
        let lx = preview.left() + 16.0;
        let draw_parts = |y: f32, parts: &[(&str, Color32, bool)]| {
            let mut x = lx;
            for (t, c, bold) in parts {
                let font = if *bold { font_mono_bold(fs) } else { font_mono(fs) };
                pp.text(Pos2::new(x, y), Align2::LEFT_CENTER, *t, font.clone(), *c);
                x += ui.fonts(|f| f.layout_no_wrap(t.to_string(), font, *c).size().x);
            }
            x
        };
        let prompt = [("~", prompt_color, true), (" $ ", subtle, false)];
        let mut line1 = Vec::from(prompt);
        line1.push(("echo \"主题预览\"", fg, false));
        draw_parts(y, &line1);
        y += line_h;
        pp.text(Pos2::new(lx, y), Align2::LEFT_CENTER, "主题预览", font_mono(fs), out_color);
        y += line_h;
        let mut line3 = Vec::from(prompt);
        line3.push(("ls", fg, false));
        draw_parts(y, &line3);
        y += line_h;
        pp.text(Pos2::new(lx, y), Align2::LEFT_CENTER, "config   keys   downloads", font_mono(fs), path_color);
        y += line_h;
        let mut line5 = Vec::from(prompt);
        line5.push(("command --status", fg, false));
        draw_parts(y, &line5);
        y += line_h;
        let x_end = draw_parts(y, &[("success", prompt_color, true), ("   ", fg, false), ("warning", ansi[3], true), ("   ", fg, false), ("error", ansi[1], true)]);
        let _ = x_end;
        y += line_h;
        if y < preview.bottom() - 10.0 {
            let x = draw_parts(y, &prompt);
            let blink_on = if self.data.settings.cursor_blink { (ui.input(|i| i.time) * 1.4) as i64 % 2 == 0 } else { true };
            if blink_on {
                let cur = Rect::from_min_size(Pos2::new(x + 1.0, y - fs * 0.62), Vec2::new(fs * 0.55, fs * 1.22));
                pp.rect_filled(cur, CornerRadius::same(2), alpha(theme.cursor, 210));
            }
        }

        ui.add_space(14.0);

        // ================= 连接与安全 + 关于 =================
        let bottom_h = 414.0;
        let stack = w < 1000.0;
        let left_w = if stack { w } else { (w * 0.64).clamp(620.0, 730.0) };
        let right_w = if stack { w } else { w - left_w - 14.0 };
        let mut copy_dir = false;
        let mut outcome = ConnOutcome::default();

        if stack {
            outcome = self.settings_connection_card(ui, left_w, bottom_h, &mut copy_dir);
            ui.add_space(14.0);
            settings_about_card(ui, right_w, bottom_h);
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                outcome = self.settings_connection_card(ui, left_w, bottom_h, &mut copy_dir);
                settings_about_card(ui, right_w, bottom_h);
            });
        }
        ui.add_space(14.0);

        // ================= 数据备份 + 主机指纹 =================
        let data_stack = w < 1000.0;
        let backup_w = if data_stack { w } else { 340.0 };
        let hosts_w = if data_stack { w } else { w - backup_w - 14.0 };
        let backup_h = 204.0;
        let known_h = 228.0;
        let mut do_export = false;
        let mut do_import = false;
        let mut forget_host: Option<String> = None;
        if data_stack {
            self.settings_backup_card(ui, backup_w, backup_h, &mut do_export, &mut do_import);
            ui.add_space(14.0);
            forget_host = self.settings_known_hosts_card(ui, hosts_w, known_h);
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                self.settings_backup_card(ui, backup_w, backup_h, &mut do_export, &mut do_import);
                forget_host = self.settings_known_hosts_card(ui, hosts_w, known_h);
            });
        }

        if copy_dir {
            let dir = self.store.dir.to_string_lossy().to_string();
            self.copy(&dir, "数据目录路径");
        }
        if do_export {
            self.export_config_backup();
        }
        if do_import {
            let path = self
                .last_backup
                .clone()
                .filter(|p| std::path::Path::new(p).is_file())
                .unwrap_or_default();
            self.modal = Some(Modal::ImportConfig { path, error: None });
        }
        if let Some(endpoint) = forget_host {
            self.modal = Some(Modal::Confirm {
                title: "移除主机指纹".into(),
                message: format!("确定要移除「{endpoint}」的信任指纹吗？\n\n下次连接该主机时将重新校验并记录新的 SHA256 指纹。"),
                confirm_label: "移除指纹".into(),
                danger: true,
                action: ConfirmAction::ForgetKnownHost(endpoint),
            });
        }
        if outcome.user_changed {
            self.quick.user = self.data.settings.default_user.clone();
        }
        if outcome.port_changed {
            self.quick.port = self.data.settings.default_port.to_string();
        }
        if outcome.interval_changed {
            self.monitor.force_refresh = true;
        }
        if outcome.reconnect_changed {
            self.toast(
                NoticeKind::Info,
                if self.data.settings.auto_reconnect { "已开启断线自动重连" } else { "已关闭断线自动重连" },
            );
        }
        if outcome.user_changed || outcome.port_changed || outcome.interval_changed || outcome.reconnect_changed {
            self.save();
        }
        if self.data.settings.cursor_blink {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(450));
        }
    }

    fn settings_connection_card(&mut self, ui: &mut Ui, card_w: f32, card_h: f32, copy_dir: &mut bool) -> ConnOutcome {
        let mut outcome = ConnOutcome::default();
        let (lrect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
        let lp = ui.painter_at(lrect);
        lp.rect(lrect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        card_header(ui, lrect, ph::SLIDERS, "连接与安全", "新建主机与连接时使用的默认参数", BLUE, BLUE_SOFT);

        let row_defs: [(&str, &str, f32); 6] = [
            ("默认用户名", "新建主机表单中自动填入的用户名", 56.0),
            ("默认端口", "新建主机与快速连接使用的 SSH 端口", 56.0),
            ("监控刷新间隔", "系统监控页自动采集远端指标的频率", 56.0),
            ("断线自动重连", "已建立的 SSH 会话意外断开后，2 秒后自动重连一次（需已保存凭据）", 56.0),
            ("主机密钥校验（TOFU）", "首次连接记录 SHA256 指纹，之后发现变化立即中止连接", 56.0),
            ("本地数据目录", "主机、设置、密钥与下载文件全部保存在这里", 66.0),
        ];
        let mut ry = lrect.top() + 64.0;
        let ctrl_w = 232.0_f32.min(card_w * 0.42);
        for (i, (label, desc, rh)) in row_defs.iter().enumerate() {
            let row_rect = Rect::from_min_size(Pos2::new(lrect.left() + 1.0, ry), Vec2::new(card_w - 2.0, *rh));
            if i > 0 {
                lp.line_segment([Pos2::new(row_rect.left() + 18.0, row_rect.top()), Pos2::new(row_rect.right() - 18.0, row_rect.top())], Stroke::new(1.0_f32, BORDER));
            }
            lp.text(Pos2::new(row_rect.left() + 20.0, ry + rh * 0.5 - 9.0), Align2::LEFT_CENTER, *label, font_medium(13.0), TEXT);
            let desc_text = if i == 5 { self.store.dir.to_string_lossy().to_string() } else { desc.to_string() };
            let desc_max = (card_w - ctrl_w - 76.0).max(120.0);
            let desc_tr = crate::shell::truncate_text(ui, &desc_text, if i == 5 { font_mono(10.8) } else { font_regular(11.2) }, desc_max);
            lp.text(
                Pos2::new(row_rect.left() + 20.0, ry + rh * 0.5 + 9.0),
                Align2::LEFT_CENTER,
                desc_tr,
                if i == 5 { font_mono(10.8) } else { font_regular(11.2) },
                if i == 5 { TEXT_2 } else { TEXT_4 },
            );
            let ctrl_rect = Rect::from_min_max(Pos2::new(row_rect.right() - 18.0 - ctrl_w, row_rect.top() + 8.0), Pos2::new(row_rect.right() - 18.0, row_rect.bottom() - 8.0));
            let mut ctrl = ui.new_child(
                UiBuilder::new()
                    .id_salt(("settings_row_ctrl", i))
                    .max_rect(ctrl_rect)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            ctrl.set_clip_rect(lrect);
            match i {
                0 => {
                    if widgets::input(&mut ctrl, "set_default_user", &mut self.data.settings.default_user, "root", 156.0, 36.0, None).changed() {
                        outcome.user_changed = true;
                    }
                }
                1 => {
                    let buf_id = egui::Id::new("nimbus_settings_port_buf");
                    let mut buf = ctrl.data(|d| d.get_temp::<String>(buf_id)).unwrap_or_else(|| self.data.settings.default_port.to_string());
                    let resp = widgets::input(&mut ctrl, "set_default_port", &mut buf, "22", 116.0, 36.0, None);
                    if resp.changed() {
                        ctrl.data_mut(|d| d.insert_temp(buf_id, buf.clone()));
                        if let Ok(port) = buf.trim().parse::<u16>() {
                            if port > 0 && port != self.data.settings.default_port {
                                self.data.settings.default_port = port;
                                outcome.port_changed = true;
                            }
                        }
                    }
                }
                2 => {
                    let mut secs = self.data.settings.monitor_interval;
                    egui::ComboBox::from_id_salt("settings_monitor_interval")
                        .width(128.0)
                        .selected_text(egui::RichText::new(format!("每 {secs} 秒")).font(font_regular(12.5)).color(TEXT))
                        .show_ui(&mut ctrl, |ui| {
                            for v in [1u64, 2, 3, 5, 10, 15, 30] {
                                ui.selectable_value(&mut secs, v, format!("每 {v} 秒"));
                            }
                        });
                    if secs != self.data.settings.monitor_interval {
                        self.data.settings.monitor_interval = secs;
                        outcome.interval_changed = true;
                    }
                }
                3 => {
                    let mut auto = self.data.settings.auto_reconnect;
                    if widgets::toggle(&mut ctrl, &mut auto).changed() {
                        self.data.settings.auto_reconnect = auto;
                        outcome.reconnect_changed = true;
                    }
                }
                4 => {
                    let (r, _) = ctrl.allocate_exact_size(Vec2::new(88.0, 28.0), Sense::hover());
                    let cp = ctrl.painter_at(r);
                    cp.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::CENTER_CENTER, ph::SHIELD_CHECK, font_regular(14.5), GREEN_DARK);
                    cp.text(Pos2::new(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, "已启用", font_regular(11.8), TEXT_2);
                }
                _ => {
                    if widgets::btn(&mut ctrl, "复制路径", Some(ph::COPY), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
                        *copy_dir = true;
                    }
                }
            }
            ry += rh;
        }
        outcome
    }

    fn settings_backup_card(&mut self, ui: &mut Ui, card_w: f32, card_h: f32, do_export: &mut bool, do_import: &mut bool) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        card_header(ui, rect, ph::UPLOAD_SIMPLE, "配置备份", "导出或恢复主机、隧道与代码片段配置", BLUE, BLUE_SOFT);
        let desc = "导出文件为可读 JSON，并自动移除所有密码与私钥口令；导入时按 ID 合并，不覆盖当前界面设置。";
        let mut dui = ui.new_child(
            UiBuilder::new()
                .id_salt("settings_backup_desc")
                .max_rect(Rect::from_min_size(Pos2::new(rect.left() + 20.0, rect.top() + 76.0), Vec2::new(card_w - 40.0, 38.0)))
                .layout(Layout::top_down(Align::LEFT)),
        );
        dui.set_clip_rect(rect);
        dui.add(egui::Label::new(egui::RichText::new(desc).font(font_regular(11.5)).color(TEXT_3)).wrap());
        let last = self
            .last_backup
            .clone()
            .unwrap_or_else(|| format!("备份目录：{}", self.store.backups_dir.to_string_lossy()));
        let last = crate::shell::truncate_text(ui, &last, font_mono(10.6), card_w - 40.0);
        p.text(Pos2::new(rect.left() + 20.0, rect.top() + 126.0), Align2::LEFT_CENTER, last, font_mono(10.6), TEXT_4);
        let btn_y = rect.bottom() - 50.0;
        let export_rect = Rect::from_min_size(Pos2::new(rect.left() + 20.0, btn_y), Vec2::new(126.0, 34.0));
        let mut ex_ui = ui.new_child(UiBuilder::new().id_salt("backup_export").max_rect(export_rect).layout(Layout::left_to_right(Align::Center)));
        if widgets::btn(&mut ex_ui, "导出配置", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Primary, BtnSize::Sm, true).clicked() {
            *do_export = true;
        }
        let import_w = (card_w - 40.0 - 126.0 - 10.0).clamp(110.0, 160.0);
        let import_rect = Rect::from_min_size(Pos2::new(export_rect.right() + 10.0, btn_y), Vec2::new(import_w, 34.0));
        let mut im_ui = ui.new_child(UiBuilder::new().id_salt("backup_import").max_rect(import_rect).layout(Layout::left_to_right(Align::Center)));
        if widgets::btn(&mut im_ui, "导入配置", Some(ph::UPLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
            *do_import = true;
        }
    }

    fn settings_known_hosts_card(&self, ui: &mut Ui, card_w: f32, card_h: f32) -> Option<String> {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        card_header(ui, rect, ph::SHIELD_CHECK, "已信任的主机指纹", "首次连接记录的 SHA256 指纹（TOFU），可随时移除并重新校验", BLUE, BLUE_SOFT);
        let entries: Vec<(String, String)> = self.known_hosts.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let mut remove: Option<String> = None;
        let list_top = rect.top() + 72.0;
        let list_bottom = rect.bottom() - 24.0;
        if entries.is_empty() {
            let c = Pos2::new(rect.center().x, (list_top + list_bottom) * 0.5);
            p.text(Pos2::new(c.x, c.y - 14.0), Align2::CENTER_CENTER, "暂无已信任主机", font_medium(12.8), TEXT_2);
            let hint = crate::shell::truncate_text(ui, "连接一台新的 SSH 主机并确认指纹后，记录会保存在 known_hosts.json", font_regular(11.2), card_w - 40.0);
            p.text(Pos2::new(c.x, c.y + 8.0), Align2::CENTER_CENTER, hint, font_regular(11.2), TEXT_4);
        } else {
            let list_rect = Rect::from_min_max(Pos2::new(rect.left() + 1.0, list_top), Pos2::new(rect.right() - 1.0, list_bottom));
            let mut list_ui = ui.new_child(
                UiBuilder::new()
                    .id_salt("settings_known_hosts_list")
                    .max_rect(list_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            list_ui.set_clip_rect(list_rect);
            egui::ScrollArea::vertical().id_salt("known_hosts_scroll").auto_shrink([false, false]).show(&mut list_ui, |ui| {
                for (endpoint, fp) in &entries {
                    let (rrect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::hover());
                    let rp = ui.painter_at(rrect);
                    rp.line_segment([Pos2::new(rrect.left() + 16.0, rrect.bottom() - 0.5), Pos2::new(rrect.right() - 16.0, rrect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
                    let ep = crate::shell::truncate_text(ui, endpoint, font_mono(11.4), rrect.width() - 80.0);
                    rp.text(Pos2::new(rrect.left() + 20.0, rrect.center().y - 8.0), Align2::LEFT_CENTER, ep, font_mono(11.4), TEXT_2);
                    let fp = crate::shell::truncate_text(ui, fp, font_mono(10.4), rrect.width() - 80.0);
                    rp.text(Pos2::new(rrect.left() + 20.0, rrect.center().y + 9.0), Align2::LEFT_CENTER, fp, font_mono(10.4), TEXT_4);
                    let del_rect = Rect::from_center_size(Pos2::new(rrect.right() - 27.0, rrect.center().y), Vec2::splat(28.0));
                    let del_resp = ui.interact(del_rect, ui.id().with(("forget_host", endpoint.as_str())), Sense::click());
                    let ht = ui.ctx().animate_bool_with_time(del_resp.id.with("forget_hover"), del_resp.hovered(), 0.10);
                    if ht > 0.01 {
                        rp.rect_filled(del_rect, CornerRadius::same(6), alpha(RED_BG, (ht * 255.0) as u8));
                    }
                    rp.text(del_rect.center(), Align2::CENTER_CENTER, ph::TRASH, font_regular(14.5), widgets::lerp_color(TEXT_4, RED, ht));
                    widgets::tip(&del_resp, "移除该主机指纹");
                    if del_resp.clicked() {
                        remove = Some(endpoint.clone());
                    }
                }
                ui.add_space(4.0);
            });
            p.text(
                Pos2::new(rect.right() - 18.0, rect.bottom() - 12.0),
                Align2::RIGHT_CENTER,
                format!("共 {} 条记录", entries.len()),
                font_regular(10.6),
                TEXT_4,
            );
        }
        remove
    }
}

fn settings_about_card(ui: &mut Ui, card_w: f32, card_h: f32) {
    let (rrect, _) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::hover());
    let rp = ui.painter_at(rrect);
    rp.rect(rrect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let logo = Rect::from_min_size(Pos2::new(rrect.left() + 20.0, rrect.top() + 18.0), Vec2::splat(38.0));
    rp.rect_filled(logo, CornerRadius::same(6), BLUE);
    rp.text(logo.center(), Align2::CENTER_CENTER, ph::TERMINAL_WINDOW, font_regular(20.0), Color32::WHITE);
    rp.text(Pos2::new(logo.right() + 11.0, rrect.top() + 28.0), Align2::LEFT_CENTER, "Nimbus SSH", font_bold(16.0), TEXT);
    rp.text(Pos2::new(logo.right() + 11.0, rrect.top() + 46.0), Align2::LEFT_CENTER, format!("v{} · SSH 桌面工作台", env!("CARGO_PKG_VERSION")), font_regular(11.3), TEXT_3);
    let ver_w = 64.0;
    let vr = Rect::from_min_size(Pos2::new(rrect.right() - 20.0 - ver_w, rrect.top() + 24.0), Vec2::new(ver_w, 22.0));
    rp.rect(vr, CornerRadius::same(3), Color32::TRANSPARENT, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    rp.text(vr.center(), Align2::CENTER_CENTER, "Rust 原生", font_regular(10.4), TEXT_3);

    let mut desc_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("about_desc")
            .max_rect(Rect::from_min_size(Pos2::new(rrect.left() + 20.0, rrect.top() + 68.0), Vec2::new(card_w - 40.0, 52.0)))
            .layout(Layout::top_down(Align::LEFT)),
    );
    desc_ui.set_clip_rect(rrect);
    desc_ui.add(
        egui::Label::new(
            egui::RichText::new("扁平化 SSH 桌面工作台，集成多会话终端、主机资产、SFTP 文件管理、端口转发、代码片段、密钥管理、主机指纹与系统监控。")
                .font(font_regular(11.6))
                .color(TEXT_3),
        )
        .wrap(),
    );
    let mut feat_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("about_feats")
            .max_rect(Rect::from_min_size(Pos2::new(rrect.left() + 20.0, rrect.top() + 122.0), Vec2::new(card_w - 40.0, 54.0)))
            .layout(Layout::top_down(Align::LEFT)),
    );
    feat_ui.set_clip_rect(rrect);
    feat_ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for f in ["多会话终端", "SFTP", "端口转发", "系统监控", "密钥管理", "命令面板"] {
            soft_tag(ui, f, TEXT_3, BLUE_SOFT);
        }
    });
    rp.line_segment([Pos2::new(rrect.left() + 20.0, rrect.top() + 184.0), Pos2::new(rrect.right() - 20.0, rrect.top() + 184.0)], Stroke::new(1.0_f32, BORDER));
    rp.text(Pos2::new(rrect.left() + 20.0, rrect.top() + 204.0), Align2::LEFT_CENTER, "快捷键", font_bold(12.8), TEXT_2);
    let shortcuts = [
        ("Ctrl K", "打开命令面板"),
        ("Ctrl Shift C", "复制终端屏幕"),
        ("Ctrl Shift V", "粘贴到终端"),
        ("Esc", "关闭弹窗或面板"),
    ];
    let mut ky = rrect.top() + 232.0;
    for (k, label) in shortcuts {
        let kw = ui.fonts(|f| f.layout_no_wrap(k.to_string(), font_mono(10.5), TEXT_2).size().x) + 14.0;
        let kr = Rect::from_min_size(Pos2::new(rrect.left() + 20.0, ky - 10.0), Vec2::new(kw, 20.0));
        rp.rect(kr, CornerRadius::same(3), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        rp.text(kr.center(), Align2::CENTER_CENTER, k, font_mono(10.2), TEXT_2);
        let label = crate::shell::truncate_text(ui, label, font_regular(11.5), card_w - 132.0);
        rp.text(Pos2::new(rrect.left() + 112.0, ky), Align2::LEFT_CENTER, label, font_regular(11.5), TEXT_3);
        ky += 24.0;
    }
    rp.line_segment([Pos2::new(rrect.left() + 20.0, rrect.bottom() - 26.0), Pos2::new(rrect.right() - 20.0, rrect.bottom() - 26.0)], Stroke::new(1.0_f32, BORDER));
    let seal = Pos2::new(rrect.left() + 27.0, rrect.bottom() - 13.0);
    rp.text(seal, Align2::CENTER_CENTER, ph::LOCK, font_regular(12.5), TEXT_4);
    let seal_text = crate::shell::truncate_text(ui, "数据仅保存在本机 · 无遥测、无云端同步", font_regular(10.6), card_w - 64.0);
    rp.text(Pos2::new(seal.x + 10.0, seal.y), Align2::LEFT_CENTER, seal_text, font_regular(10.6), TEXT_4);
}