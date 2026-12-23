use crate::app::*;
use crate::events::NoticeKind;
use crate::keys;
use crate::models::*;
use crate::pages::relative_time;
use crate::ssh::{self, SftpCmd};
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Id, Layout, Margin, Order, Stroke, Ui, Vec2,
};
use egui_phosphor::regular as ph;

pub fn new_host_form(data: &AppData, edit: Option<&HostProfile>) -> HostFormState {
    if let Some(h) = edit {
        HostFormState {
            editing_id: Some(h.id.clone()),
            name: h.name.clone(),
            group: h.group.clone(),
            host: h.host.clone(),
            port: h.port.to_string(),
            username: h.username.clone(),
            auth: h.auth.clone(),
            password: h.password.clone().unwrap_or_default(),
            key_path: h.key_path.clone().unwrap_or_default(),
            passphrase: h.passphrase.clone().unwrap_or_default(),
            remember_secret: h.remember_secret,
            tags: h.tags.join(", "),
            note: h.note.clone(),
            color: h.color.clone(),
            jump_host_id: h.jump_host_id.clone(),
            show_password: false,
            show_passphrase: false,
            error: None,
        }
    } else {
        HostFormState {
            editing_id: None,
            name: String::new(),
            group: String::new(),
            host: String::new(),
            port: data.settings.default_port.to_string(),
            username: data.settings.default_user.clone(),
            auth: AuthMethod::Password,
            password: String::new(),
            key_path: "~/.ssh/id_ed25519".into(),
            passphrase: String::new(),
            remember_secret: false,
            tags: String::new(),
            note: String::new(),
            color: "blue".into(),
            jump_host_id: String::new(),
            show_password: false,
            show_passphrase: false,
            error: None,
        }
    }
}

pub fn new_tunnel_form(data: &AppData, edit: Option<&TunnelRule>) -> TunnelFormState {
    if let Some(t) = edit {
        TunnelFormState {
            editing_id: Some(t.id.clone()),
            name: t.name.clone(),
            host_id: t.host_id.clone(),
            kind: t.kind.clone(),
            bind_addr: t.bind_addr.clone(),
            local_port: t.local_port.to_string(),
            remote_host: t.remote_host.clone(),
            remote_port: if t.remote_port == 0 { String::new() } else { t.remote_port.to_string() },
            note: t.note.clone(),
            auto_start: t.auto_start,
            error: None,
        }
    } else {
        TunnelFormState {
            editing_id: None,
            name: String::new(),
            host_id: data.hosts.first().map(|h| h.id.clone()).unwrap_or_default(),
            kind: TunnelKind::Local,
            bind_addr: "127.0.0.1".into(),
            local_port: String::new(),
            remote_host: "127.0.0.1".into(),
            remote_port: String::new(),
            note: String::new(),
            auto_start: false,
            error: None,
        }
    }
}

pub fn new_snippet_form(edit: Option<&Snippet>) -> SnippetFormState {
    if let Some(s) = edit {
        SnippetFormState {
            editing_id: Some(s.id.clone()),
            title: s.title.clone(),
            category: s.category.clone(),
            description: s.description.clone(),
            command: s.command.clone(),
            builtin: s.builtin,
            error: None,
        }
    } else {
        SnippetFormState {
            editing_id: None,
            title: String::new(),
            category: "系统巡检".into(),
            description: String::new(),
            command: String::new(),
            builtin: false,
            error: None,
        }
    }
}

pub fn new_keygen_state() -> KeyGenState {
    KeyGenState {
        name: String::new(),
        comment: String::new(),
        passphrase: String::new(),
        algorithm: "ed25519".into(),
        show_passphrase: false,
        error: None,
    }
}

pub fn modal_shell<R>(ctx: &egui::Context, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let anim = ctx.animate_bool_with_time(Id::new("nimbus_modal_anim"), true, 0.15);
    egui::Area::new(Id::new("nimbus_modal_panel"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, (1.0 - anim) * 12.0])
        .show(ctx, |ui| {
            ui.multiply_opacity(anim);
            egui::Frame {
                inner_margin: Margin::same(0),
                outer_margin: Margin::ZERO,
                fill: BG_CARD,
                stroke: Stroke::new(1.0_f32, BORDER_STRONG),
                corner_radius: CornerRadius::same(8),
                shadow: egui::epaint::Shadow::NONE,
            }
            .show(ui, |ui| {
                ui.set_width(width);
                ui.set_min_width(width);
                ui.set_max_width(width);
                add(ui)
            })
            .inner
        })
        .inner
}

fn modal_header(ui: &mut Ui, icon: &str, _icon_fg: Color32, _icon_bg: Color32, title: &str, subtitle: &str) -> bool {
    let mut close = false;
    egui::Frame::NONE
        .inner_margin(Margin::symmetric(22, 18))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::icon_widget(ui, icon, 20.0, BLUE);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    widgets::text_bold(ui, title, 16.0, TEXT);
                    widgets::text(ui, subtitle, 12.0, TEXT_3);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if widgets::icon_btn(ui, ph::X, Some("关闭")).clicked() {
                        close = true;
                    }
                });
            });
        });
    widgets::h_line(ui);
    close
}

fn error_banner(ui: &mut Ui, message: &str) {
    egui::Frame {
        inner_margin: Margin::symmetric(12, 9),
        outer_margin: Margin::ZERO,
        fill: RED_BG,
        stroke: Stroke::new(1.0_f32, alpha(RED, 80)),
        corner_radius: CornerRadius::same(4),
        shadow: egui::epaint::Shadow::NONE,
    }
    .show(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::icon_widget(ui, ph::WARNING_CIRCLE, 16.0, RED);
            ui.add(egui::Label::new(egui::RichText::new(message).font(font_regular(12.5)).color(RED_DARK)).wrap());
        });
    });
}

fn info_banner(ui: &mut Ui, icon: &str, message: &str) {
    egui::Frame {
        inner_margin: Margin::symmetric(12, 9),
        outer_margin: Margin::ZERO,
        fill: BLUE_SOFT_2,
        stroke: Stroke::new(1.0_f32, BLUE_TINT),
        corner_radius: CornerRadius::same(4),
        shadow: egui::epaint::Shadow::NONE,
    }
    .show(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::icon_widget(ui, icon, 16.0, BLUE);
            ui.add(egui::Label::new(egui::RichText::new(message).font(font_regular(12.2)).color(TEXT_2)).wrap());
        });
    });
}

fn detail_row(ui: &mut Ui, label: &str, value: &str, mono: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_sized(
            Vec2::new(78.0, 20.0),
            egui::Label::new(egui::RichText::new(label).font(font_regular(12.0)).color(TEXT_4)).selectable(false),
        );
        if mono {
            widgets::text_mono(ui, value, 12.0, TEXT_2);
        } else {
            ui.add(egui::Label::new(egui::RichText::new(value).font(font_regular(12.6)).color(TEXT_2)).wrap());
        }
    });
}

fn format_time_absolute(ts: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format("%Y-%m-%d %H:%M:%S").to_string(),
        None => "未知".to_string(),
    }
}

fn footer_frame(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    widgets::h_line(ui);
    egui::Frame {
        inner_margin: Margin::symmetric(24, 14),
        outer_margin: Margin::ZERO,
        fill: BG_MUTED,
        stroke: Stroke::NONE,
        corner_radius: CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 },
        shadow: egui::epaint::Shadow::NONE,
    }
    .show(ui, |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            add(ui);
        });
    });
}

fn field_label(ui: &mut Ui, label: &str, required: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        widgets::text_medium(ui, label, 12.2, TEXT_2);
        if required {
            widgets::text(ui, "*", 12.2, RED);
        }
    });
    ui.add_space(1.0);
}

fn field_block(ui: &mut Ui, label: &str, required: bool, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        field_label(ui, label, required);
        add(ui);
    });
}

impl App {
    pub fn modal_dispatch(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.modal.clone() else { return };
        match modal {
            Modal::HostForm(mut form) => {
                let groups = self.data.groups();
                let mut close = false;
                let mut save = false;
                modal_shell(ctx, 588.0, |ui| {
                    close = modal_header(ui, ph::HARD_DRIVES, BLUE, BLUE_SOFT, if form.editing_id.is_some() { "编辑主机" } else { "新建主机" }, "保存后即可在终端、SFTP 与监控中一键连接");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(err) = &form.error {
                            error_banner(ui, err.clone().as_str());
                        }
                        // 名称 + 分组
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let w1 = (w - 12.0) * 0.52;
                            let w2 = w - 12.0 - w1;
                            field_block(ui, "主机名称", true, |ui| {
                                widgets::input(ui, "host_name", &mut form.name, "例如：生产 Web-01", w1, 38.0, None);
                            });
                            field_block(ui, "所属分组", false, |ui| {
                                widgets::input(ui, "host_group", &mut form.group, "例如：生产环境", w2, 38.0, None);
                            });
                        });
                        if !groups.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                widgets::text(ui, "快速选择：", 11.5, TEXT_4);
                                for g in groups.iter().take(5) {
                                    if widgets::chip(ui, g, form.group == *g).clicked() {
                                        form.group = g.clone();
                                    }
                                }
                            });
                        }
                        // 地址 + 端口 + 用户
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let port_w = 86.0;
                            let user_w = 132.0;
                            let host_w = w - port_w - user_w - 20.0;
                            field_block(ui, "主机地址", true, |ui| {
                                widgets::input(ui, "host_addr", &mut form.host, "IP 或域名，例如 10.10.1.21", host_w, 38.0, Some(ph::GLOBE));
                            });
                            field_block(ui, "端口", true, |ui| {
                                widgets::input(ui, "host_port", &mut form.port, "22", port_w, 38.0, None);
                            });
                            field_block(ui, "用户名", true, |ui| {
                                widgets::input(ui, "host_user", &mut form.username, "root", user_w, 38.0, None);
                            });
                        });
                        // 认证方式
                        field_block(ui, "认证方式", false, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                let cw = (w - 12.0) / 2.0;
                                if widgets::radio_card(ui, form.auth == AuthMethod::Password, "密码认证", "使用用户名与密码登录", ph::LOCK_KEY, cw, 58.0).clicked() {
                                    form.auth = AuthMethod::Password;
                                }
                                if widgets::radio_card(ui, form.auth == AuthMethod::PrivateKey, "密钥认证", "使用 OpenSSH 私钥登录", ph::KEY, cw, 58.0).clicked() {
                                    form.auth = AuthMethod::PrivateKey;
                                }
                            });
                        });
                        match form.auth {
                            AuthMethod::Password => {
                                field_block(ui, "登录密码", false, |ui| {
                                    widgets::password_input(ui, "host_pwd", &mut form.password, "留空则在连接时询问", w, 38.0, &mut form.show_password, Some(ph::LOCK_KEY));
                                });
                                if widgets::checkbox(ui, form.remember_secret, "记住密码（仅保存在本机数据文件，权限 0600）").clicked() {
                                    form.remember_secret = !form.remember_secret;
                                }
                            }
                            AuthMethod::PrivateKey => {
                                field_block(ui, "私钥文件路径", true, |ui| {
                                    widgets::input(ui, "host_key", &mut form.key_path, "例如 ~/.ssh/id_ed25519", w, 38.0, Some(ph::FILE));
                                });
                                field_block(ui, "私钥口令（可选）", false, |ui| {
                                    widgets::password_input(ui, "host_pass", &mut form.passphrase, "私钥未加密时留空", w, 38.0, &mut form.show_passphrase, Some(ph::LOCK_KEY));
                                });
                                if widgets::checkbox(ui, form.remember_secret, "记住私钥口令（仅保存在本机）").clicked() {
                                    form.remember_secret = !form.remember_secret;
                                }
                            }
                        }
                        // 跳板机（ProxyJump）
                        field_block(ui, "跳板机（ProxyJump）", false, |ui| {
                            let candidates: Vec<HostProfile> = self
                                .data
                                .hosts
                                .iter()
                                .filter(|h| form.editing_id.as_deref() != Some(h.id.as_str()))
                                .cloned()
                                .collect();
                            let selected = if form.jump_host_id.trim().is_empty() {
                                "不使用跳板机（直连）".to_string()
                            } else {
                                candidates.iter().find(|h| h.id == form.jump_host_id).map(|h| format!("{} · {}（{}）", h.name, h.endpoint(), if h.jump_host_id.is_empty() { "直连" } else { "本身也经由跳板" })).unwrap_or_else(|| "跳板机已不存在，请重新选择".into())
                            };
                            egui::ComboBox::from_id_salt("host_jump_combo")
                                .selected_text(egui::RichText::new(selected).font(font_regular(12.5)).color(if form.jump_host_id.is_empty() { TEXT_3 } else { TEXT }))
                                .width(w)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_value(&mut form.jump_host_id, String::new(), "不使用跳板机（直连）").clicked() {
                                        form.jump_host_id.clear();
                                    }
                                    for h in &candidates {
                                        let label = format!("{} · {}（{}）", h.name, h.endpoint(), if h.jump_host_id.is_empty() { "直连" } else { "经由其他跳板" });
                                        ui.selectable_value(&mut form.jump_host_id, h.id.clone(), label);
                                    }
                                });
                            widgets::text(ui, "选择后先登录跳板机，再从跳板机转发到这台主机；支持多级跳板，但每台跳板机的登录凭据需已保存。", 11.2, TEXT_4);
                        });
                        // 标签 + 备注
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let w1 = (w - 12.0) * 0.5;
                            let w2 = w - 12.0 - w1;
                            field_block(ui, "标签", false, |ui| {
                                widgets::input(ui, "host_tags", &mut form.tags, "用逗号分隔，例如 Nginx, 主站", w1, 38.0, Some(ph::TAG));
                            });
                            field_block(ui, "备注", false, |ui| {
                                widgets::input(ui, "host_note", &mut form.note, "一句话描述这台主机", w2, 38.0, None);
                            });
                        });
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, if form.editing_id.is_some() { "保存修改" } else { "保存主机" }, Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            save = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if save {
                    match self.submit_host_form(&form) {
                        Ok(()) => self.modal = None,
                        Err(e) => {
                            form.error = Some(e);
                            self.modal = Some(Modal::HostForm(form));
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::HostForm(form));
                }
            }
            Modal::HostDetail(host) => {
                let mut close = false;
                let mut edit = false;
                let mut connect = false;
                let mut check = false;
                let check_state = self.host_checks.get(&host.id).cloned();
                let tunnel_count = self.data.tunnels.iter().filter(|t| t.host_id == host.id).count();
                let auth_text = match host.auth {
                    AuthMethod::Password => "密码认证",
                    AuthMethod::PrivateKey => "私钥认证",
                };
                let secret_saved = match host.auth {
                    AuthMethod::Password => host.password.as_deref().map(|p| !p.is_empty()).unwrap_or(false),
                    AuthMethod::PrivateKey => host.passphrase.as_deref().map(|p| !p.is_empty()).unwrap_or(false),
                };
                let tags_text = if host.tags.is_empty() {
                    "无标签".to_string()
                } else {
                    host.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join("  ")
                };
                modal_shell(ctx, 520.0, |ui| {
                    close = modal_header(ui, ph::HARD_DRIVES, BLUE, BLUE_SOFT, "主机详情", &host.endpoint());
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 9.0;
                        detail_row(ui, "主机名称", &host.name, false);
                        detail_row(ui, "所属分组", &host.group, false);
                        detail_row(ui, "连接地址", &host.endpoint(), true);
                        detail_row(ui, "跳板机", &self.data.host_by_id(&host.jump_host_id).map(|j| format!("{} · {}", j.name, j.endpoint())).unwrap_or_else(|| "直连（未配置跳板机）".into()), false);
                        detail_row(ui, "登录用户", &host.username, true);
                        detail_row(ui, "认证方式", &format!("{} · {}", auth_text, if secret_saved { "已保存凭据" } else { "未保存密码 / 口令" }), false);
                        detail_row(ui, "标签", &tags_text, false);
                        detail_row(ui, "备注", if host.note.trim().is_empty() { "暂无备注" } else { host.note.trim() }, false);
                        detail_row(ui, "关联隧道", &format!("{tunnel_count} 条端口转发规则"), false);
                        detail_row(ui, "最近使用", &host.last_used.map(|t| relative_time(t)).unwrap_or_else(|| "尚未连接".into()), false);
                        detail_row(ui, "创建时间", &format_time_absolute(host.created_at), false);
                        let check_text = match check_state {
                            Some(crate::app::HostCheckState::Checking) => "正在检测 TCP 连通性…".to_string(),
                            Some(crate::app::HostCheckState::Ok { latency_ms, at }) => format!("TCP 可达 · 延迟 {latency_ms} ms · {}", relative_time(at)),
                            Some(crate::app::HostCheckState::Failed { error, at }) => format!("不可达：{error} · {}", relative_time(at)),
                            None => "尚未检测".to_string(),
                        };
                        detail_row(ui, "连通性", &check_text, false);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "连接终端", Some(ph::TERMINAL_WINDOW), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            connect = true;
                        }
                        if widgets::btn(ui, "编辑主机", Some(ph::PENCIL_SIMPLE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            edit = true;
                        }
                        if widgets::btn(ui, "检测连通性", Some(ph::PULSE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            check = true;
                        }
                        if widgets::btn(ui, "关闭", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if connect {
                    self.modal = None;
                    self.connect_host_by_id(&host.id, true);
                } else if edit {
                    let form = crate::modals::new_host_form(&self.data, Some(&host));
                    self.modal = Some(Modal::HostForm(form));
                } else if check {
                    self.check_host(&host.id);
                    self.modal = Some(Modal::HostDetail(host));
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::HostDetail(host));
                }
            }
            Modal::HostBatchGroup { ids, mut group, mut error } => {
                let existing_groups = self.data.groups();
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 480.0, |ui| {
                    close = modal_header(ui, ph::FOLDERS, BLUE, BLUE_SOFT, "批量移动分组", &format!("将选中的 {} 台主机移动到同一个分组", ids.len()));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 11.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "目标分组", true, |ui| {
                            widgets::input(ui, "host_batch_group", &mut group, "例如：生产环境", w, 38.0, Some(ph::FOLDERS));
                        });
                        if !existing_groups.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                                widgets::text(ui, "选择已有分组：", 11.5, TEXT_4);
                                for g in existing_groups.iter().take(8) {
                                    if widgets::chip(ui, g, group.trim() == g).clicked() {
                                        group = g.clone();
                                    }
                                }
                            });
                        }
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "移动分组", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let target = group.trim().to_string();
                    if target.is_empty() {
                        error = Some("请填写目标分组名称".into());
                        self.modal = Some(Modal::HostBatchGroup { ids, group, error });
                    } else {
                        let mut changed = 0usize;
                        for h in self.data.hosts.iter_mut() {
                            if ids.iter().any(|id| id == &h.id) && h.group != target {
                                h.group = target.clone();
                                changed += 1;
                            }
                        }
                        if changed > 0 {
                            self.add_activity("host", "批量移动分组", &format!("{changed} 台主机 -> {target}"));
                            self.save();
                            self.toast(NoticeKind::Success, format!("已将 {changed} 台主机移动到「{target}」"));
                        } else {
                            self.toast(NoticeKind::Info, format!("所选主机已全部位于「{target}」，无需修改"));
                        }
                        self.host_selected.clear();
                        self.modal = None;
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::HostBatchGroup { ids, group, error });
                }
            }
            Modal::HostBatchTag { ids, mut tag, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 480.0, |ui| {
                    close = modal_header(ui, ph::TAG, BLUE, BLUE_SOFT, "批量添加标签", &format!("为选中的 {} 台主机追加标签，不会覆盖已有标签", ids.len()));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 11.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "标签内容", true, |ui| {
                            widgets::input(ui, "host_batch_tag", &mut tag, "例如：生产, web, 核心（多个标签用逗号或空格分隔）", w, 38.0, Some(ph::TAG));
                        });
                        info_banner(ui, ph::INFO, "标签会去掉开头的 # 并自动去重；批量添加完成后所选状态会清空，仍停留在批量管理面板。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "添加标签", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let parsed: Vec<String> = tag
                        .split(|c: char| c == ',' || c == '，' || c == ';' || c == '；' || c.is_whitespace())
                        .map(|t| t.trim().trim_start_matches('#').trim().to_string())
                        .filter(|t| !t.is_empty())
                        .collect();
                    let mut unique: Vec<String> = Vec::new();
                    for t in parsed {
                        if !unique.contains(&t) {
                            unique.push(t);
                        }
                    }
                    if unique.is_empty() {
                        error = Some("请填写至少一个标签".into());
                        self.modal = Some(Modal::HostBatchTag { ids, tag, error });
                    } else {
                        let mut added = 0usize;
                        let mut touched = 0usize;
                        for h in self.data.hosts.iter_mut() {
                            if !ids.iter().any(|id| id == &h.id) {
                                continue;
                            }
                            let mut any = false;
                            for t in &unique {
                                if !h.tags.iter().any(|x| x == t) {
                                    h.tags.push(t.clone());
                                    added += 1;
                                    any = true;
                                }
                            }
                            if any {
                                touched += 1;
                            }
                        }
                        if added > 0 {
                            let label_list = unique.join("、");
                            self.add_activity("host", "批量添加标签", &format!("{touched} 台主机 +{label_list}"));
                            self.save();
                            self.toast(NoticeKind::Success, format!("已为 {touched} 台主机添加 {added} 个标签：{label_list}"));
                        } else {
                            self.toast(NoticeKind::Info, "所选主机已包含这些标签，无需重复添加");
                        }
                        self.host_selected.clear();
                        self.modal = None;
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::HostBatchTag { ids, tag, error });
                }
            }
            Modal::Confirm { title, message, confirm_label, danger, action } => {
                let mut close = false;
                let mut confirm = false;
                modal_shell(ctx, 448.0, |ui| {
                    close = modal_header(
                        ui,
                        if danger { ph::WARNING_CIRCLE } else { ph::INFO },
                        if danger { RED } else { BLUE },
                        if danger { RED_BG } else { BLUE_SOFT },
                        &title,
                        "此操作需要你的确认",
                    );
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 18)).show(ui, |ui| {
                        widgets::text_wrap(ui, &message, 13.5, TEXT_2);
                    });
                    footer_frame(ui, |ui| {
                        let kind = if danger { BtnKind::DangerSolid } else { BtnKind::Primary };
                        if widgets::btn(ui, &confirm_label, Some(ph::CHECK), kind, BtnSize::Md, true).clicked() {
                            confirm = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if confirm {
                    self.execute_confirm(action);
                    self.modal = None;
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::Confirm { title, message, confirm_label, danger, action });
                }
            }
            Modal::TunnelForm(mut form) => {
                let hosts = self.data.hosts.clone();
                let mut close = false;
                let mut save = false;
                modal_shell(ctx, 568.0, |ui| {
                    close = modal_header(ui, ph::PLUGS_CONNECTED, BLUE, BLUE_SOFT, if form.editing_id.is_some() { "编辑端口转发" } else { "新建端口转发" }, "通过已保存的 SSH 主机建立加密隧道");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(err) = &form.error {
                            error_banner(ui, err.as_str());
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let w1 = (w - 12.0) * 0.5;
                            let w2 = w - 12.0 - w1;
                            field_block(ui, "隧道名称", true, |ui| {
                                widgets::input(ui, "tun_name", &mut form.name, "例如：MySQL 只读隧道", w1, 38.0, None);
                            });
                            field_block(ui, "通过哪台主机转发", true, |ui| {
                                let selected_name = hosts
                                    .iter()
                                    .find(|h| h.id == form.host_id)
                                    .map(|h| format!("{} · {}", h.name, h.endpoint()))
                                    .unwrap_or_else(|| "请选择主机".to_string());
                                egui::ComboBox::from_id_salt("tunnel_host_combo")
                                    .selected_text(egui::RichText::new(selected_name).font(font_regular(12.8)).color(if form.host_id.is_empty() { TEXT_4 } else { TEXT }))
                                    .width(w2)
                                    .show_ui(ui, |ui| {
                                        for h in &hosts {
                                            ui.selectable_value(&mut form.host_id, h.id.clone(), format!("{}  ·  {}", h.name, h.endpoint()));
                                        }
                                    });
                            });
                        });
                        field_block(ui, "转发类型", false, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                let cw = (w - 24.0) / 3.0;
                                if widgets::radio_card(ui, form.kind == TunnelKind::Local, "本地转发  -L", "远端服务映射到本地", ph::ARROW_RIGHT, cw, 58.0).clicked() {
                                    form.kind = TunnelKind::Local;
                                }
                                if widgets::radio_card(ui, form.kind == TunnelKind::Remote, "远程转发  -R", "本地服务暴露到远端", ph::ARROW_LEFT, cw, 58.0).clicked() {
                                    form.kind = TunnelKind::Remote;
                                }
                                if widgets::radio_card(ui, form.kind == TunnelKind::Dynamic, "动态代理  -D", "开启本地 SOCKS5 代理", ph::GLOBE, cw, 58.0).clicked() {
                                    form.kind = TunnelKind::Dynamic;
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let port_w = 128.0;
                            let bind_w = w - port_w - 12.0;
                            field_block(ui, if form.kind == TunnelKind::Remote { "远端监听地址（SSH 服务器侧）" } else { "本地监听地址" }, true, |ui| {
                                widgets::input(ui, "tun_bind", &mut form.bind_addr, "127.0.0.1", bind_w, 38.0, Some(ph::DESKTOP));
                            });
                            field_block(ui, if form.kind == TunnelKind::Remote { "远端监听端口" } else { "本地端口" }, true, |ui| {
                                widgets::input(ui, "tun_lport", &mut form.local_port, if form.kind == TunnelKind::Remote { "8080" } else { "13306" }, port_w, 38.0, None);
                            });
                        });
                        if form.kind == TunnelKind::Local || form.kind == TunnelKind::Remote {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                let port_w = 128.0;
                                let host_w = w - port_w - 12.0;
                                field_block(ui, if form.kind == TunnelKind::Remote { "本地目标主机" } else { "远端目标主机" }, true, |ui| {
                                    widgets::input(ui, "tun_rhost", &mut form.remote_host, if form.kind == TunnelKind::Remote { "本地服务地址，例如 127.0.0.1" } else { "例如 127.0.0.1 或 10.10.2.10" }, host_w, 38.0, Some(ph::HARD_DRIVES));
                                });
                                field_block(ui, if form.kind == TunnelKind::Remote { "本地目标端口" } else { "远端端口" }, true, |ui| {
                                    widgets::input(ui, "tun_rport", &mut form.remote_port, if form.kind == TunnelKind::Remote { "3000" } else { "3306" }, port_w, 38.0, None);
                                });
                            });
                            if form.kind == TunnelKind::Remote {
                                info_banner(ui, ph::ARROW_LEFT, "远程转发 -R：在 SSH 服务器上监听端口，把访问该端口的连接经由隧道转发到你本机运行的服务。需远端 sshd 允许 AllowTcpForwarding。");
                            }
                        } else {
                            info_banner(ui, ph::GLOBE, "SOCKS5 代理无需填写远端目标：本地应用连接后，由客户端在 SSH 主机侧动态解析并转发。");
                        }
                        field_block(ui, "备注", false, |ui| {
                            widgets::input(ui, "tun_note", &mut form.note, "这条隧道用于什么场景？", w, 38.0, None);
                        });
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, if form.editing_id.is_some() { "保存修改" } else { "创建隧道" }, Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            save = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if save {
                    match self.submit_tunnel_form(&form) {
                        Ok(()) => self.modal = None,
                        Err(e) => {
                            form.error = Some(e);
                            self.modal = Some(Modal::TunnelForm(form));
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::TunnelForm(form));
                }
            }
            Modal::SnippetForm(mut form) => {
                let mut close = false;
                let mut save = false;
                let categories = snippet_categories(&self.data);
                modal_shell(ctx, 588.0, |ui| {
                    close = modal_header(ui, ph::CODE, BLUE, BLUE_SOFT, if form.editing_id.is_some() { "编辑代码片段" } else { "新建代码片段" }, "命令会直接发送到当前终端会话中执行");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(err) = &form.error {
                            error_banner(ui, err.as_str());
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let w1 = (w - 12.0) * 0.56;
                            let w2 = w - 12.0 - w1;
                            field_block(ui, "片段标题", true, |ui| {
                                widgets::input(ui, "snip_title", &mut form.title, "例如：查看磁盘使用情况", w1, 38.0, None);
                            });
                            field_block(ui, "分类", true, |ui| {
                                widgets::input(ui, "snip_cat", &mut form.category, "系统巡检", w2, 38.0, None);
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            widgets::text(ui, "选择分类：", 11.5, TEXT_4);
                            for c in &categories {
                                if widgets::chip(ui, c, form.category == *c).clicked() {
                                    form.category = c.clone();
                                }
                            }
                        });
                        field_block(ui, "简短说明", false, |ui| {
                            widgets::input(ui, "snip_desc", &mut form.description, "这条命令用来做什么？", w, 38.0, None);
                        });
                        field_block(ui, "命令内容", true, |ui| {
                            widgets::code_area(ui, "snip_cmd", &mut form.command, "在这里输入 Shell 命令...", w, 138.0, false);
                        });
                        widgets::text(ui, "可用变量：{{host}} 主机地址 · {{user}} 用户名 · {{port}} 端口 · {{name}} 主机名称", 11.2, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, if form.editing_id.is_some() { "保存修改" } else { "保存片段" }, Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            save = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if save {
                    match self.submit_snippet_form(&form) {
                        Ok(()) => self.modal = None,
                        Err(e) => {
                            form.error = Some(e);
                            self.modal = Some(Modal::SnippetForm(form));
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SnippetForm(form));
                }
            }
            Modal::GenerateKey(mut form) => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 528.0, |ui| {
                    close = modal_header(ui, ph::KEY, BLUE, BLUE_SOFT, "生成 SSH 密钥", "选择算法并创建一对新的 SSH 密钥，用于公钥认证");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(err) = &form.error {
                            error_banner(ui, err.as_str());
                        }
                        field_block(ui, "密钥名称", true, |ui| {
                            widgets::input(ui, "kg_name", &mut form.name, "例如：nimbus_deploy（保存到应用密钥库 keys/）", w, 38.0, None);
                        });
                        field_block(ui, "密钥算法", true, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                for (val, label) in [
                                    ("ed25519", "Ed25519"),
                                    ("ecdsa-p256", "ECDSA P-256"),
                                    ("ecdsa-p384", "ECDSA P-384"),
                                    ("ecdsa-p521", "ECDSA P-521"),
                                    ("rsa-3072", "RSA 3072"),
                                    ("rsa-4096", "RSA 4096"),
                                ] {
                                    if widgets::chip(ui, label, form.algorithm == val).clicked() {
                                        form.algorithm = val.to_string();
                                    }
                                }
                            });
                            widgets::text(ui, "Ed25519 生成最快且推荐；RSA 4096 生成需要数秒，期间界面可能短暂停顿。", 11.2, TEXT_4);
                        });
                        field_block(ui, "注释（Comment）", false, |ui| {
                            widgets::input(ui, "kg_comment", &mut form.comment, "例如：deploy@nimbus · 留空则默认与名称一致", w, 38.0, None);
                        });
                        field_block(ui, "私钥口令（可选）", false, |ui| {
                            widgets::password_input(ui, "kg_pass", &mut form.passphrase, "建议设置，用于加密保存私钥", w, 38.0, &mut form.show_passphrase, Some(ph::LOCK_KEY));
                        });
                        info_banner(ui, ph::SHIELD_CHECK, "密钥对将保存在本机应用数据目录的 keys/ 中，私钥文件权限自动设为 0600，不会上传到网络。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "生成密钥", Some(ph::KEY), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.submit_keygen(&form) {
                        Ok(info) => {
                            self.modal = Some(Modal::KeyDetail(info));
                        }
                        Err(e) => {
                            form.error = Some(e);
                            self.modal = Some(Modal::GenerateKey(form));
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::GenerateKey(form));
                }
            }
            Modal::ImportKey(mut form) => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 528.0, |ui| {
                    close = modal_header(ui, ph::DOWNLOAD_SIMPLE, BLUE, BLUE_SOFT, "导入私钥", "把已有的 OpenSSH 私钥复制到 Nimbus 密钥库");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(err) = &form.error {
                            error_banner(ui, err.as_str());
                        }
                        field_block(ui, "本机私钥文件路径", true, |ui| {
                            widgets::input(ui, "ik_path", &mut form.path, "例如 ~/.ssh/id_ed25519", w, 38.0, Some(ph::FILE));
                        });
                        info_banner(ui, ph::INFO, "仅支持 OpenSSH 格式私钥。导入时会复制到应用数据目录，原文件不会被修改；同目录下的 .pub 公钥会一并复制。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "导入密钥", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.submit_import_key(&form) {
                        Ok(info) => self.modal = Some(Modal::KeyDetail(info)),
                        Err(e) => {
                            form.error = Some(e);
                            self.modal = Some(Modal::ImportKey(form));
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::ImportKey(form));
                }
            }
            Modal::KeyDetail(info) => {
                let mut close = false;
                let mut copy = false;
                let mut deploy = false;
                let _pub_key = info.public_key.clone().unwrap_or_default();
                modal_shell(ctx, 600.0, |ui| {
                    close = modal_header(ui, ph::KEY, BLUE, BLUE_SOFT, &info.name, &format!("{} 密钥 · {}", info.algorithm, if info.encrypted { "已加密" } else { "未加密" }));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            widgets::badge(ui, &info.algorithm, BLUE_DARK, BLUE_SOFT);
                            if info.encrypted {
                                widgets::badge(ui, "已加密", AMBER_DARK, AMBER_BG);
                            }
                            widgets::badge(ui, match info.source { KeySource::App => "Nimbus 密钥库", KeySource::System => "系统 ~/.ssh" }, TEXT_2, BG_MUTED_2);
                        });
                        field_block(ui, "SHA256 指纹", false, |ui| {
                            let mut fp = info.fingerprint.clone();
                            widgets::code_area(ui, "kd_fp", &mut fp, "", w, 38.0, true);
                        });
                        field_block(ui, "公钥内容（可复制到远端 ~/.ssh/authorized_keys）", false, |ui| {
                            if info.public_key.is_some() {
                                let mut pk = info.public_key.clone().unwrap_or_default();
                                widgets::code_area(ui, "kd_pub", &mut pk, "", w, 92.0, true);
                            } else {
                                widgets::text_wrap(ui, "该私钥已加密且未找到对应的 .pub 公钥文件，暂时无法展示公钥内容。", 12.5, TEXT_3);
                            }
                        });
                        ui.horizontal(|ui| {
                            widgets::text(ui, "文件位置", 12.2, TEXT_3);
                            widgets::text_mono(ui, info.path.to_string_lossy().to_string(), 12.0, TEXT_2);
                        });
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "复制公钥", Some(ph::COPY), BtnKind::Primary, BtnSize::Md, info.public_key.is_some()).clicked() {
                            copy = true;
                        }
                        if widgets::btn(ui, "部署到远端", Some(ph::UPLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Md, info.public_key.is_some()).clicked() {
                            deploy = true;
                        }
                        if widgets::btn(ui, "关闭", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if copy {
                    if let Some(pk) = &info.public_key {
                        self.copy(pk, "公钥");
                    }
                }
                if deploy {
                    let sid = self.active_connected_ssh();
                    self.modal = Some(Modal::DeployKey {
                        key_name: info.name.clone(),
                        public_key: info.public_key.clone().unwrap_or_default(),
                        session_id: sid,
                        error: None,
                    });
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::KeyDetail(info));
                }
            }
            Modal::Credential(mut state) => {
                let mut close = false;
                let mut submit = false;
                let (title, subtitle, hint, remember_label, is_new_host) = match &state.purpose {
                    CredentialPurpose::Connect { host, is_new, .. } => {
                        let is_pwd = host.auth == AuthMethod::Password;
                        (
                            if is_pwd { "输入登录密码".to_string() } else { "输入私钥口令".to_string() },
                            format!("{} · {}@{}:{}", host.name, host.username, host.host, host.port),
                            if is_pwd { "请输入 SSH 登录密码" } else { "该私钥已加密，请输入私钥口令" },
                            if is_pwd { "记住密码（仅保存在本机）" } else { "记住私钥口令（仅保存在本机）" },
                            *is_new,
                        )
                    }
                    CredentialPurpose::Reconnect { host, .. } => {
                        let is_pwd = host.auth == AuthMethod::Password;
                        (
                            format!("重新连接到 {}", host.name),
                            host.endpoint(),
                            if is_pwd { "请输入 SSH 登录密码" } else { "请输入私钥口令" },
                            if is_pwd { "记住密码（仅保存在本机）" } else { "记住私钥口令（仅保存在本机）" },
                            false,
                        )
                    }
                    CredentialPurpose::Tunnel { tunnel_id } => {
                        let rule_name = self.data.tunnels.iter().find(|t| t.id == *tunnel_id).map(|t| t.name.clone()).unwrap_or_else(|| "端口转发".into());
                        let host = self.data.tunnels.iter().find(|t| t.id == *tunnel_id).and_then(|t| self.data.host_by_id(&t.host_id));
                        let (is_pwd, sub) = match host {
                            Some(h) => (h.auth == AuthMethod::Password, format!("{} · 通过 {} 转发", rule_name, h.endpoint())),
                            None => (true, rule_name),
                        };
                        (
                            "输入隧道认证凭据".to_string(),
                            sub,
                            if is_pwd { "请输入主机登录密码" } else { "请输入私钥口令" },
                            "记住凭据（仅保存在本机）",
                            false,
                        )
                    }
                };
                modal_shell(ctx, 480.0, |ui| {
                    close = modal_header(ui, ph::SHIELD_CHECK, BLUE, BLUE_SOFT, &title, &subtitle);
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(err) = &state.error {
                            error_banner(ui, err.as_str());
                        }
                        widgets::password_input(ui, "cred_secret", &mut state.secret, hint, w, 40.0, &mut state.show, Some(ph::LOCK_KEY));
                        ui.horizontal(|ui| {
                            if widgets::checkbox(ui, state.remember, remember_label).clicked() {
                                state.remember = !state.remember;
                            }
                        });
                        if is_new_host {
                            if widgets::checkbox(ui, state.save_host, "同时保存到主机资产，方便下次一键连接").clicked() {
                                state.save_host = !state.save_host;
                            }
                        }
                        info_banner(ui, ph::LOCK, "凭据仅保存在这台设备的 Nimbus 数据目录中，不会同步或上传到任何服务器。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "连接", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.submit_credential(state.clone()) {
                        Ok(()) => {}
                        Err(e) => {
                            state.error = Some(e);
                            self.modal = Some(Modal::Credential(state));
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::Credential(state));
                }
            }
            Modal::SftpMkdir { dir, mut name, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 460.0, |ui| {
                    close = modal_header(ui, ph::FOLDER_PLUS, BLUE, BLUE_SOFT, "新建文件夹", &format!("位置：{}", dir));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "文件夹名称", true, |ui| {
                            widgets::input(ui, "sftp_mkdir_name", &mut name, "例如：backups", w, 38.0, Some(ph::FOLDER));
                        });
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "创建", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let trimmed = name.trim().to_string();
                    if trimmed.is_empty() || trimmed.contains('/') || trimmed == "." || trimmed == ".." {
                        error = Some("请输入不含斜杠的文件夹名称".into());
                        self.modal = Some(Modal::SftpMkdir { dir, name, error });
                    } else if let Some(sid) = self.sftp.session_id {
                        let path = join_path(&dir, &trimmed);
                        if self.sftp_send(sid, SftpCmd::Mkdir(path)) {
                            self.sftp.op_pending = Some(format!("正在新建文件夹 {trimmed}…"));
                            self.modal = None;
                        } else {
                            error = Some("SFTP 通道尚未就绪".into());
                            self.modal = Some(Modal::SftpMkdir { dir, name, error });
                        }
                    } else {
                        self.modal = None;
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpMkdir { dir, name, error });
                }
            }
            Modal::SftpRename { old_path, mut new_name, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 460.0, |ui| {
                    close = modal_header(ui, ph::PENCIL_SIMPLE, BLUE, BLUE_SOFT, "重命名", &format!("原名称：{}", old_path.rsplit('/').next().unwrap_or(&old_path)));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "新名称", true, |ui| {
                            widgets::input(ui, "sftp_rename_name", &mut new_name, "输入新的文件或文件夹名称", w, 38.0, None);
                        });
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "重命名", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let trimmed = new_name.trim().to_string();
                    if trimmed.is_empty() || trimmed.contains('/') || trimmed == "." || trimmed == ".." {
                        error = Some("请输入不含斜杠的新名称".into());
                        self.modal = Some(Modal::SftpRename { old_path, new_name, error });
                    } else if let Some(sid) = self.sftp.session_id {
                        let parent = ssh::parent_of_remote(&old_path);
                        let new_path = join_path(&parent, &trimmed);
                        if self.sftp_send(sid, SftpCmd::Rename { old: old_path.clone(), new: new_path }) {
                            self.sftp.op_pending = Some(format!("正在重命名为 {trimmed}…"));
                            self.modal = None;
                        } else {
                            error = Some("SFTP 通道尚未就绪".into());
                            self.modal = Some(Modal::SftpRename { old_path, new_name, error });
                        }
                    } else {
                        self.modal = None;
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpRename { old_path, new_name, error });
                }
            }
            Modal::SftpUpload { remote_dir, mut local_path, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 520.0, |ui| {
                    close = modal_header(ui, ph::UPLOAD_SIMPLE, BLUE, BLUE_SOFT, "上传本地文件", &format!("目标目录：{}", remote_dir));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "本机文件路径", true, |ui| {
                            widgets::input(ui, "sftp_upload_path", &mut local_path, "例如 /home/user/report.pdf", w, 38.0, Some(ph::FILE));
                        });
                        widgets::text(ui, "提示：也可以通过系统文件管理器复制路径后粘贴到这里。", 11.5, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "开始上传", Some(ph::UPLOAD_SIMPLE), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.start_upload(&remote_dir, &local_path) {
                        Ok(()) => self.modal = None,
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::SftpUpload { remote_dir, local_path, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpUpload { remote_dir, local_path, error });
                }
            }
            Modal::SftpGoto { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 480.0, |ui| {
                    close = modal_header(ui, ph::FOLDER_OPEN, BLUE, BLUE_SOFT, "跳转到路径", &format!("当前目录：{}", self.sftp.path));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "远程路径", true, |ui| {
                            widgets::input(ui, "sftp_goto_path", &mut path, "例如 /var/log 或 ~/projects", w, 38.0, Some(ph::FOLDER));
                        });
                        widgets::text(ui, "支持绝对路径、基于当前目录的相对路径，以及 ~ 表示的主目录。", 11.5, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "前往", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let trimmed = path.trim().to_string();
                    if trimmed.is_empty() {
                        error = Some("请输入要跳转的远程路径".into());
                        self.modal = Some(Modal::SftpGoto { path, error });
                    } else {
                        let target = if trimmed.starts_with('/') || trimmed.starts_with('~') {
                            trimmed.clone()
                        } else {
                            join_path(&self.sftp.path, &trimmed)
                        };
                        self.modal = None;
                        self.sftp_list(&target);
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpGoto { path, error });
                }
            }
            Modal::ExportSshConfig { mut path, mut error, ids } => {
                let mut close = false;
                let mut submit = false;
                let export_count = if ids.is_empty() { self.data.hosts.len() } else { self.data.hosts.iter().filter(|h| ids.iter().any(|id| id == &h.id)).count() };
                let subtitle = if ids.is_empty() {
                    "把当前主机资产写成标准 ssh_config 片段，不包含密码与私钥口令".to_string()
                } else {
                    format!("仅导出选中的 {export_count} 台主机，不包含密码与私钥口令")
                };
                modal_shell(ctx, 520.0, |ui| {
                    close = modal_header(ui, ph::EXPORT, BLUE, BLUE_SOFT, if ids.is_empty() { "导出 OpenSSH 配置" } else { "导出所选主机配置" }, &subtitle);
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "保存路径", true, |ui| {
                            widgets::input(ui, "export_ssh_path", &mut path, "例如 ~/.ssh/nimbus_config", w, 38.0, Some(ph::FILE));
                        });
                        info_banner(
                            ui,
                            ph::INFO,
                            &format!("将导出 {export_count} 台主机，包含 Host / HostName / User / Port，私钥认证主机会附带 IdentityFile。"),
                        );
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "开始导出", Some(ph::EXPORT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.export_ssh_config(&path, &ids) {
                        Ok((count, disp)) => {
                            self.modal = None;
                            self.toast(NoticeKind::Success, format!("已导出 {count} 台主机到 {disp}"));
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::ExportSshConfig { path, error, ids });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::ExportSshConfig { path, error, ids });
                }
            }
            Modal::Broadcast { mut command, mut error } => {
                let mut close = false;
                let mut submit = false;
                let connected = self.connected_session_count();
                modal_shell(ctx, 580.0, |ui| {
                    close = modal_header(ui, ph::PAPER_PLANE_TILT, BLUE, BLUE_SOFT, "广播命令", &format!("将同时发送到全部 {connected} 个已连接会话（SSH 与本地终端）"));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "命令内容", true, |ui| {
                            widgets::code_area(ui, "broadcast_cmd", &mut command, "输入要在所有已连接会话中执行的命令...", w, 130.0, false);
                        });
                        widgets::text(ui, "每个会话会独立替换变量：{{host}} 主机地址 · {{user}} 用户名 · {{port}} 端口 · {{name}} 主机名称", 11.2, TEXT_4);
                        if connected == 0 {
                            info_banner(ui, ph::WARNING_CIRCLE, "当前没有已连接的会话，请先连接主机或打开本地终端。");
                        }
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "发送到所有会话", Some(ph::PAPER_PLANE_TILT), BtnKind::Primary, BtnSize::Md, connected > 0).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.broadcast_command(&command) {
                        Ok(count) => {
                            self.modal = None;
                            self.toast(NoticeKind::Success, format!("已广播命令到 {count} 个会话"));
                            self.navigate(Page::Terminal);
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::Broadcast { command, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::Broadcast { command, error });
                }
            }
            Modal::EditorPath { mode, mut path, mut error } => {
                use crate::editor::EditorDialogMode as M;
                let (title, subtitle, label, hint, primary_label, info_text) = match mode {
                    M::OpenFile => (
                        "打开本地文件",
                        "输入或粘贴文件路径，在内置编辑器中打开（最大 4 MB 文本文件）",
                        "文件路径",
                        "例如 ~/project/src/main.rs",
                        "打开文件",
                        "打开后会出现在编辑器标签栏中，文件所在目录会保留在资源管理器；也可在资源管理器顶部直接切换到该目录。",
                    ),
                    M::OpenFolder => (
                        "打开文件夹",
                        "选择一个本地文件夹作为代码编辑器的工作区，并保存为下次启动的默认目录",
                        "文件夹路径",
                        "例如 D:\\Projects\\demo 或 ~/project",
                        "打开文件夹",
                        "资源管理器会列出该文件夹下的目录与文件；你可以点击文件打开，或使用「新建文件」在此目录下创建文件。",
                    ),
                    M::NewFile => (
                        "新建文件",
                        "在当前文件夹中创建新的空白文本文件并立即打开",
                        "文件名或完整路径",
                        "例如 notes.md 或 src/hello.rs",
                        "创建并打开",
                        "相对路径会基于当前资源管理器目录创建，缺失的中间目录会自动创建；已存在的同名文件不会被覆盖。",
                    ),
                    M::SaveAs => (
                        "另存为",
                        "将当前标签页的内容写入新的文件路径，并切换标签到新文件",
                        "保存路径",
                        "例如 ~/project/src/main_copy.rs",
                        "保存到新路径",
                        "目标文件已存在时会被覆盖；未填写扩展名时会自动追加 .txt。",
                    ),
                };
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 552.0, |ui| {
                    close = modal_header(ui, ph::CODE_SIMPLE, BLUE, BLUE_SOFT, title, subtitle);
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, label, true, |ui| {
                            widgets::input(ui, "editor_path_input", &mut path, hint, w, 38.0, Some(ph::FOLDER_OPEN));
                        });
                        info_banner(ui, ph::INFO, info_text);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, primary_label, Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let result: Result<String, String> = match mode {
                        M::OpenFile => {
                            let target = crate::editor::expand_home(&path);
                            match self.editor.open_file(&target) {
                                Ok(()) => {
                                    if let Some(parent) = target.parent() {
                                        let _ = self.editor.set_dir(parent);
                                    }
                                    self.navigate(Page::Editor);
                                    Ok("已打开文件".into())
                                }
                                Err(e) => Err(e),
                            }
                        }
                        M::OpenFolder => {
                            let target = crate::editor::expand_home(&path);
                            match self.editor.set_dir(&target) {
                                Ok(()) => {
                                    let canon = self.editor.current_dir.to_string_lossy().to_string();
                                    self.data.settings.editor_workspace = canon.clone();
                                    self.save();
                                    self.navigate(Page::Editor);
                                    Ok(format!("已打开文件夹：{canon}"))
                                }
                                Err(e) => Err(e),
                            }
                        }
                        M::NewFile => match self.editor.create_file(&path) {
                            Ok(p) => {
                                self.navigate(Page::Editor);
                                Ok(format!("已创建：{}", p.display()))
                            }
                            Err(e) => Err(e),
                        },
                        M::SaveAs => match self.editor.save_active_as(&path) {
                            Ok(p) => {
                                let disp = p.to_string_lossy().to_string();
                                self.add_activity("editor", "文件另存为", &disp);
                                self.save();
                                Ok(format!("已保存到：{disp}"))
                            }
                            Err(e) => Err(e),
                        },
                    };
                    match result {
                        Ok(msg) => {
                            self.modal = None;
                            self.toast(NoticeKind::Success, msg);
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::EditorPath { mode, path, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::EditorPath { mode, path, error });
                }
            }
            Modal::RemoteGoto { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 552.0, |ui| {
                    close = modal_header(
                        ui,
                        ph::TERMINAL_WINDOW,
                        BLUE,
                        BLUE_SOFT,
                        "跳转到远端路径",
                        "输入远端服务器上的目录路径，例如 /etc/nginx 或 ~/mcserver",
                    );
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "远端目录", true, |ui| {
                            widgets::input(ui, "remote_goto_input", &mut path, "例如 /var/log 或 ~", w, 38.0, Some(ph::FOLDER_OPEN));
                        });
                        info_banner(ui, ph::INFO, "目录会在左侧远端资源管理器中打开；相对路径基于远端用户主目录解析。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "打开目录", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let target = path.trim().to_string();
                    if target.is_empty() {
                        error = Some("请填写远端目录路径".into());
                        self.modal = Some(Modal::RemoteGoto { path, error });
                    } else if self.editor.remote_session.is_none() {
                        error = Some("当前没有可用的 SSH 会话".into());
                        self.modal = Some(Modal::RemoteGoto { path, error });
                    } else {
                        self.editor.remote_need_load = false;
                        self.editor_remote_list(target);
                        self.modal = None;
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::RemoteGoto { path, error });
                }
            }
            Modal::RemoteNewFile { dir, mut name, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 552.0, |ui| {
                    close = modal_header(
                        ui,
                        ph::FILE_PLUS,
                        BLUE,
                        BLUE_SOFT,
                        "新建远端文件",
                        "在远端目录创建新的空白文本文件，保存后会写回远端并自动打开",
                    );
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "远端目录", false, |ui| {
                            widgets::text_mono(ui, &dir, 12.2, TEXT_2);
                        });
                        field_block(ui, "文件名或相对路径", true, |ui| {
                            widgets::input(ui, "remote_newfile_input", &mut name, "例如 notes.md 或 conf/app.yml", w, 38.0, Some(ph::FILE));
                        });
                        info_banner(ui, ph::INFO, "相对路径会基于当前远端目录创建；已存在的同名文件不会被覆盖。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "创建并打开", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    let rel = name.trim().trim_start_matches('/').to_string();
                    if rel.is_empty() {
                        error = Some("请填写文件名".into());
                        self.modal = Some(Modal::RemoteNewFile { dir, name, error });
                    } else if rel.split('/').any(|p| p == "..") {
                        error = Some("文件名不能包含 ..".into());
                        self.modal = Some(Modal::RemoteNewFile { dir, name, error });
                    } else {
                        let base = dir.trim_end_matches('/');
                        let target = if base.is_empty() { format!("/{rel}") } else { format!("{base}/{rel}") };
                        let Some(sid) = self.editor.remote_session else {
                            error = Some("当前没有可用的 SSH 会话".into());
                            self.modal = Some(Modal::RemoteNewFile { dir, name, error });
                            return;
                        };
                        self.editor.next_remote_req += 1;
                        let req = self.editor.next_remote_req;
                        let ok = self.sftp_send(
                            sid,
                            SftpCmd::WriteTextFile { request_id: req, path: target.clone(), content: String::new(), create: true },
                        );
                        if ok {
                            self.modal = None;
                        } else {
                            error = Some("SFTP 通道尚未就绪，请稍后重试".into());
                            self.modal = Some(Modal::RemoteNewFile { dir, name, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::RemoteNewFile { dir, name, error });
                }
            }
            Modal::LogViewer { request_id, title, subtitle, content, error } => {
                let mut close = false;
                let mut copy = false;
                let loading = content.is_none() && error.is_none();
                modal_shell(ctx, 840.0, |ui| {
                    close = modal_header(ui, ph::TERMINAL_WINDOW, BLUE, BLUE_SOFT, &title, &subtitle);
                    egui::Frame::NONE.inner_margin(Margin::symmetric(20, 16)).show(ui, |ui| {
                        let w = ui.available_width();
                        if loading {
                            widgets::loading_block(ui, 260.0, "正在读取日志…", "通过 SSH 执行日志查询命令，请稍候");
                        } else if let Some(err) = &error {
                            error_banner(ui, err.as_str());
                            ui.add_space(10.0);
                            widgets::text_wrap(ui, "如果远端没有安装 journalctl 或当前用户无权限读取 Docker 日志，请检查目标主机环境与 SSH 用户权限。", 12.0, TEXT_3);
                        } else if let Some(text) = &content {
                            let body = egui::Frame {
                                inner_margin: Margin::same(12),
                                outer_margin: Margin::ZERO,
                                fill: BG_MUTED,
                                stroke: Stroke::new(1.0_f32, BORDER),
                                corner_radius: CornerRadius::same(6),
                                shadow: egui::epaint::Shadow::NONE,
                            }
                            .show(ui, |ui| {
                                ui.set_width(w - 24.0);
                                egui::ScrollArea::both()
                                    .id_salt(("log_viewer_scroll", request_id))
                                    .max_height(430.0)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(text.as_str())
                                                    .font(font_mono(11.4))
                                                    .color(TEXT_2),
                                            )
                                            .selectable(true)
                                            .wrap_mode(egui::TextWrapMode::Extend),
                                        );
                                    });
                            });
                            body.response.on_hover_text("可拖选文本，或点击下方按钮复制全部日志");
                        }
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "关闭", Some(ph::X), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                        if widgets::btn(ui, "复制日志", Some(ph::COPY), BtnKind::Primary, BtnSize::Md, content.is_some()).clicked() {
                            copy = true;
                        }
                    });
                });
                if copy {
                    if let Some(text) = &content {
                        self.copy(text, "日志内容");
                    }
                }
                if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::LogViewer { request_id, title, subtitle, content, error });
                }
            }
            Modal::ImportSshConfig { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 520.0, |ui| {
                    close = modal_header(ui, ph::DOWNLOAD_SIMPLE, BLUE, BLUE_SOFT, "导入 SSH 配置", "从 OpenSSH 客户端配置文件中读取 Host 定义，不会修改原文件");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "配置文件路径", true, |ui| {
                            widgets::input(ui, "import_ssh_config_path", &mut path, "~/.ssh/config", w, 38.0, Some(ph::FILE));
                        });
                        widgets::text(ui, "读取 Host / HostName / User / Port / IdentityFile 字段；含通配符的 Host 块会被忽略，重复主机将自动跳过。", 11.5, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "开始导入", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    match self.import_ssh_config(&path) {
                        Ok((added, skipped)) => {
                            self.modal = None;
                            let msg = if skipped > 0 {
                                format!("已导入 {added} 台主机，跳过 {skipped} 台重复主机")
                            } else {
                                format!("已导入 {added} 台主机")
                            };
                            self.toast(NoticeKind::Success, msg);
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::ImportSshConfig { path, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::ImportSshConfig { path, error });
                }
            }
            Modal::ImportConfig { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                let default_hint = self.store.backups_dir.join("nimbus-config-YYYYMMDD-HHMMSS.json").to_string_lossy().to_string();
                modal_shell(ctx, 540.0, |ui| {
                    close = modal_header(ui, ph::UPLOAD_SIMPLE, BLUE, BLUE_SOFT, "导入配置备份", "合并备份中的主机、隧道与代码片段，不覆盖当前界面设置");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        }
                        let w = ui.available_width();
                        field_block(ui, "备份文件路径", true, |ui| {
                            if path.is_empty() {
                                path = self.store.backups_dir.to_string_lossy().to_string();
                            }
                            widgets::input(ui, "import_config_path", &mut path, &default_hint, w, 38.0, Some(ph::FILE));
                        });
                        widgets::text(ui, "同 ID 的主机会更新地址与认证配置，并保留本机已保存的密码 / 私钥口令；备份文件不包含任何密码。", 11.5, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "导入并合并", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() {
                            submit = true;
                        }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() {
                            close = true;
                        }
                    });
                });
                if submit {
                    // 若填写的是目录，则自动选取该目录下最新的 nimbus-config-*.json 备份
                    let expanded = std::path::PathBuf::from(crate::store::shellexpand_home(path.trim()));
                    let chosen = if expanded.is_dir() {
                        std::fs::read_dir(&expanded)
                            .ok()
                            .and_then(|rd| {
                                rd.flatten()
                                    .filter(|e| {
                                        let n = e.file_name().to_string_lossy().to_string();
                                        n.starts_with("nimbus-config-") && n.ends_with(".json")
                                    })
                                    .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
                                    .map(|e| e.path().to_string_lossy().to_string())
                            })
                            .unwrap_or_else(|| path.clone())
                    } else {
                        path.clone()
                    };
                    match self.import_config_backup(&chosen) {
                        Ok((h, t, s)) => {
                            self.modal = None;
                            self.toast(NoticeKind::Success, format!("已导入配置：{h} 台主机、{t} 条隧道、{s} 个片段"));
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::ImportConfig { path, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::ImportConfig { path, error });
                }
            }
            Modal::ImportPpk { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 540.0, |ui| {
                    close = modal_header(ui, ph::DOWNLOAD_SIMPLE, BLUE, BLUE_SOFT, "导入 PuTTY .ppk 密钥", "把 PuTTY / WinSCP 使用的 PPK 私钥转换为 OpenSSH 格式并保存到密钥库");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        let w = ui.available_width();
                        field_block(ui, "PPK 文件路径", true, |ui| {
                            widgets::input(ui, "ppk_path", &mut path, "例如 C:\\Users\\you\\Documents\\mykey.ppk 或 ~/key.ppk", w, 38.0, Some(ph::FILE));
                        });
                        info_banner(ui, ph::INFO, "支持未加密的 PuTTY PPK v2 / v3（ssh-ed25519 与 ssh-rsa）。带口令的加密 PPK 请先在 PuTTYgen 中移除口令后再导入。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "转换并导入", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    if path.trim().is_empty() {
                        error = Some("请输入 PPK 文件路径".into());
                        self.modal = Some(Modal::ImportPpk { path, error });
                    } else {
                        match keys::import_ppk(&self.store.keys_dir, path.trim()) {
                            Ok(info) => {
                                self.refresh_keys();
                                self.add_activity("key", "导入 PuTTY PPK 密钥", &format!("{} · {}", info.name, info.algorithm));
                                self.save();
                                self.toast(NoticeKind::Success, format!("已从 PPK 导入密钥「{}」", info.name));
                                self.modal = Some(Modal::KeyDetail(info));
                            }
                            Err(e) => {
                                self.modal = Some(Modal::ImportPpk { path, error: Some(e) });
                            }
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::ImportPpk { path, error });
                }
            }
            Modal::DeployKey { key_name, public_key, mut session_id, mut error } => {
                let mut close = false;
                let mut submit = false;
                let ssh_sessions: Vec<(u64, String)> = self
                    .sessions
                    .iter()
                    .filter(|s| s.kind == SessionKind::Ssh && s.is_connected())
                    .map(|s| (s.id, format!("{} · {}", s.title, s.subtitle)))
                    .collect();
                modal_shell(ctx, 560.0, |ui| {
                    close = modal_header(ui, ph::UPLOAD_SIMPLE, BLUE, BLUE_SOFT, "部署公钥到远端", &format!("将「{key_name}」追加到远端 ~/.ssh/authorized_keys，并自动修复目录与文件权限"));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        field_block(ui, "目标主机（需已连接 SSH 会话）", true, |ui| {
                            let cur = session_id
                                .and_then(|id| ssh_sessions.iter().find(|(sid, _)| *sid == id).map(|(_, l)| l.clone()))
                                .unwrap_or_else(|| if ssh_sessions.is_empty() { "暂无已连接的 SSH 会话".into() } else { "选择已连接的 SSH 会话".into() });
                            egui::ComboBox::from_id_salt("deploy_key_session")
                                .selected_text(egui::RichText::new(cur).font(font_regular(12.5)).color(TEXT))
                                .width(w)
                                .show_ui(ui, |ui| {
                                    for (sid, label) in &ssh_sessions {
                                        ui.selectable_value(&mut session_id, Some(*sid), label);
                                    }
                                });
                        });
                        field_block(ui, "公钥内容", false, |ui| {
                            let mut pk = public_key.clone();
                            widgets::code_area(ui, "deploy_key_pub", &mut pk, "", w, 76.0, true);
                        });
                        if ssh_sessions.is_empty() {
                            widgets::text_wrap(ui, "请先在终端页面连接一台 SSH 主机，再回到密钥管理部署公钥。部署使用当前已登录的 SSH 会话，不会再次询问密码。", 12.0, TEXT_3);
                        } else {
                            info_banner(ui, ph::SHIELD_CHECK, "部署命令会幂等写入：若 authorized_keys 已包含同一公钥则不会重复追加。");
                        }
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "部署公钥", Some(ph::UPLOAD_SIMPLE), BtnKind::Primary, BtnSize::Md, session_id.is_some()).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let handle = session_id.and_then(|sid| {
                        self.sessions.iter().find(|s| s.id == sid && s.is_connected()).and_then(|s| s.shared.as_ref()).and_then(|sh| sh.handle())
                    });
                    match (session_id, handle) {
                        (Some(sid), Some(h)) if !public_key.trim().is_empty() => {
                            ssh::deploy_public_key(&self.rt.handle(), h, sid, key_name.clone(), public_key.clone(), self.events_tx.clone(), self.ctx.clone());
                            self.modal = None;
                        }
                        (_, None) => {
                            error = Some("所选 SSH 会话当前不可用，请确认连接仍然有效".into());
                            self.modal = Some(Modal::DeployKey { key_name, public_key, session_id, error });
                        }
                        _ => {
                            error = Some("该密钥没有可用的公钥内容".into());
                            self.modal = Some(Modal::DeployKey { key_name, public_key, session_id, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::DeployKey { key_name, public_key, session_id, error });
                }
            }
            Modal::KnownHostsImport { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 540.0, |ui| {
                    close = modal_header(ui, ph::SHIELD_CHECK, BLUE, BLUE_SOFT, "导入 known_hosts", "从 OpenSSH known_hosts 文件导入主机指纹，用于连接时校验服务器身份");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        let w = ui.available_width();
                        field_block(ui, "known_hosts 文件路径", true, |ui| {
                            widgets::input(ui, "kh_path", &mut path, "例如 ~/.ssh/known_hosts", w, 38.0, Some(ph::FILE));
                        });
                        info_banner(ui, ph::INFO, "支持 OpenSSH known_hosts 标准格式（含 [host]:port 与 SHA256 指纹）。已哈希主机名（|1|...）与证书条目会被跳过并计数。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "导入", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let keys_json = self.store.known_hosts_file.with_file_name("known_hosts_keys.json");
                    match keys::import_known_hosts_file(&self.store.known_hosts_file, &keys_json, path.trim()) {
                        Ok((n, skipped)) => {
                            self.refresh_known_hosts();
                            self.modal = None;
                            self.toast(NoticeKind::Success, format!("已导入 {n} 条 known_hosts 记录{}", if skipped > 0 { format!("，跳过 {skipped} 条不支持或已哈希的记录") } else { String::new() }));
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::KnownHostsImport { path, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::KnownHostsImport { path, error });
                }
            }
            Modal::KnownHostsExport { mut path, mut error } => {
                let mut close = false;
                let mut submit = false;
                let default_path = self.store.known_hosts_file.with_file_name("known_hosts_export").to_string_lossy().to_string();
                modal_shell(ctx, 540.0, |ui| {
                    close = modal_header(ui, ph::EXPORT, BLUE, BLUE_SOFT, "导出 known_hosts", "把 Nimbus 记录的服务器指纹导出为 OpenSSH known_hosts 格式");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        let w = ui.available_width();
                        if path.is_empty() { path = default_path.clone(); }
                        field_block(ui, "导出文件路径", true, |ui| {
                            widgets::input(ui, "kh_export_path", &mut path, &default_path, w, 38.0, Some(ph::FILE));
                        });
                        widgets::text(ui, "新版本连接过的主机已缓存服务端公钥，可导出完整 OpenSSH 记录；仅有指纹的旧记录会以注释行导出。", 11.5, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "导出", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, true).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let keys_json = self.store.known_hosts_file.with_file_name("known_hosts_keys.json");
                    match keys::export_known_hosts_file(&self.store.known_hosts_file, &keys_json, path.trim()) {
                        Ok(n) => {
                            self.modal = None;
                            self.toast(NoticeKind::Success, format!("已导出 {n} 条主机记录到 {}", path.trim()));
                        }
                        Err(e) => {
                            error = Some(e);
                            self.modal = Some(Modal::KnownHostsExport { path, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::KnownHostsExport { path, error });
                }
            }
            Modal::SftpChmod { mut mode, mut recursive, mut error } => {
                let mut close = false;
                let mut submit = false;
                let targets: Vec<String> = if !self.sftp.checked.is_empty() {
                    self.sftp.checked.clone()
                } else if let Some(sel) = &self.sftp.selected {
                    vec![sel.clone()]
                } else {
                    Vec::new()
                };
                modal_shell(ctx, 480.0, |ui| {
                    close = modal_header(ui, ph::LOCK_KEY, BLUE, BLUE_SOFT, "批量修改权限", &format!("将对 {} 个已勾选（或当前选中）的远端项目执行 chmod", targets.len()));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        ui.horizontal(|ui| {
                            widgets::text(ui, "权限模式", 12.2, TEXT_2);
                            widgets::input(ui, "chmod_mode", &mut mode, "例如 644、755、600", 160.0, 36.0, None);
                            widgets::text(ui, "八进制 rwx，例如 755 = rwxr-xr-x", 11.5, TEXT_3);
                        });
                        if widgets::checkbox(ui, recursive, "递归应用到目录下的所有子项").clicked() {
                            recursive = !recursive;
                        }
                        if targets.is_empty() {
                            error_banner(ui, "请先在文件列表中勾选文件或文件夹，或单击选中一项");
                        } else {
                            let preview: Vec<String> = targets.iter().take(6).map(|p| p.rsplit('/').next().unwrap_or(p).to_string()).collect();
                            widgets::text_wrap(ui, format!("目标：{}{}", preview.join("、"), if targets.len() > 6 { format!(" 等共 {} 项", targets.len()) } else { String::new() }), 12.0, TEXT_3);
                        }
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "应用权限", Some(ph::CHECK), BtnKind::Primary, BtnSize::Md, !targets.is_empty()).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let m = mode.trim().trim_start_matches('0');
                    match u32::from_str_radix(if m.is_empty() { "0" } else { m }, 8) {
                        Ok(bits) if !mode.trim().is_empty() && bits <= 0o7777 => {
                            if let Some(sid) = self.sftp.session_id {
                                if !self.sftp_send(sid, SftpCmd::Chmod { paths: targets, mode: bits, recursive }) {
                                    error = Some("SFTP 通道尚未就绪，请稍后重试".into());
                                    self.modal = Some(Modal::SftpChmod { mode, recursive, error });
                                } else {
                                    self.sftp.op_pending = Some("修改权限".into());
                                    self.sftp.checked.clear();
                                    self.modal = None;
                                }
                            } else {
                                error = Some("当前没有打开的 SFTP 会话".into());
                                self.modal = Some(Modal::SftpChmod { mode, recursive, error });
                            }
                        }
                        _ => {
                            error = Some("权限格式无效：请填写 3-4 位八进制数字，例如 644、755、600".into());
                            self.modal = Some(Modal::SftpChmod { mode, recursive, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpChmod { mode, recursive, error });
                }
            }
            Modal::SftpUploadDir { mut local_dir, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 540.0, |ui| {
                    close = modal_header(ui, ph::UPLOAD_SIMPLE, BLUE, BLUE_SOFT, "上传整个目录", &format!("递归上传本地文件夹到远端：{}", self.sftp.path));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        let w = ui.available_width();
                        field_block(ui, "本地文件夹路径", true, |ui| {
                            widgets::input(ui, "sftp_upload_dir", &mut local_dir, "例如 /home/user/project 或 D:\\project", w, 38.0, Some(ph::FOLDER));
                        });
                        info_banner(ui, ph::INFO, "会自动创建远端子目录并逐个上传文件；已上传一部分的同名文件支持断点续传。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "开始上传", Some(ph::UPLOAD_SIMPLE), BtnKind::Primary, BtnSize::Md, true).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let expanded = crate::editor::expand_home(local_dir.trim());
                    if !expanded.is_dir() {
                        error = Some(format!("本地文件夹不存在或不是目录：{}", expanded.display()));
                        self.modal = Some(Modal::SftpUploadDir { local_dir, error });
                    } else if let Some(sid) = self.sftp.session_id {
                        let dir_name = expanded.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "folder".into());
                        let tid = self.next_transfer_id;
                        self.next_transfer_id += 1;
                        let remote_dir = self.sftp.path.clone();
                        if self.sftp_send(sid, SftpCmd::UploadDir { transfer_id: tid, local_dir: expanded.to_string_lossy().to_string(), remote_dir: remote_dir.clone(), name: dir_name.clone() }) {
                            self.transfers.insert(0, TransferItem {
                                id: tid, session_id: sid, name: dir_name, direction: "上传".into(),
                                local_path: expanded.to_string_lossy().to_string(), remote_path: remote_dir,
                                total: 0, done: 0, state: TransferState::Running, speed_bps: 0.0, message: "正在递归上传目录...".into(),
                            });
                            self.modal = None;
                        } else {
                            error = Some("SFTP 通道尚未就绪".into());
                            self.modal = Some(Modal::SftpUploadDir { local_dir, error });
                        }
                    } else {
                        error = Some("当前没有打开的 SFTP 会话".into());
                        self.modal = Some(Modal::SftpUploadDir { local_dir, error });
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpUploadDir { local_dir, error });
                }
            }
            Modal::SftpArchive { mut name, mut error } => {
                let mut close = false;
                let mut submit = false;
                let names: Vec<String> = if !self.sftp.checked.is_empty() { self.sftp.checked.clone() } else if let Some(s) = &self.sftp.selected { vec![s.clone()] } else { Vec::new() };
                modal_shell(ctx, 500.0, |ui| {
                    close = modal_header(ui, ph::ARCHIVE, BLUE, BLUE_SOFT, "远端打包为 tar.gz", &format!("将当前目录中选中的 {} 项打包到 {}", names.len(), self.sftp.path));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 10.0;
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        let w = ui.available_width();
                        field_block(ui, "压缩包文件名", true, |ui| {
                            widgets::input(ui, "sftp_archive_name", &mut name, "例如 backup.tar.gz", w, 38.0, Some(ph::ARCHIVE));
                        });
                        widgets::text(ui, "依赖远端 tar 命令；压缩包会保存在当前远端目录。", 11.5, TEXT_4);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "开始打包", Some(ph::ARCHIVE), BtnKind::Primary, BtnSize::Md, !names.is_empty()).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let archive = name.trim().to_string();
                    let handle = self.sftp.session_id.and_then(|sid| self.sessions.iter().find(|s| s.id == sid).and_then(|s| s.shared.as_ref()).and_then(|sh| sh.handle()));
                    if archive.is_empty() || archive.contains('/') || archive.contains("..") {
                        error = Some("请填写不含路径的压缩包文件名，例如 backup.tar.gz".into());
                        self.modal = Some(Modal::SftpArchive { name, error });
                    } else if let (Some(sid), Some(h)) = (self.sftp.session_id, handle) {
                        let parent = ssh::parent_of_remote(&self.sftp.path);
                        let archive_path = if self.sftp.path == "/" { format!("/{archive}") } else { format!("{}/{}", self.sftp.path.trim_end_matches('/'), archive) };
                        let basenames: Vec<String> = names.iter().map(|p| format!("'{}'", p.rsplit('/').next().unwrap_or(p).replace('\'', "'\\''"))).collect();
                        let cmd = format!("tar -czf '{}' -C '{}' -- {} 2>&1", archive_path.replace('\'', "'\\''"), parent.replace('\'', "'\\''"), basenames.join(" "));
                        ssh::run_remote_action(&self.rt.handle(), h, sid, "sftp", cmd, format!("已打包为 {archive}"), 120, self.events_tx.clone(), self.ctx.clone());
                        self.modal = None;
                    } else {
                        error = Some("当前 SFTP 会话不可用".into());
                        self.modal = Some(Modal::SftpArchive { name, error });
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::SftpArchive { name, error });
                }
            }
            Modal::SftpPreview { name, path, texture, error } => {
                let mut close = false;
                modal_shell(ctx, 840.0, |ui| {
                    close = modal_header(ui, ph::IMAGE, BLUE, BLUE_SOFT, &format!("图片预览 · {name}"), &path);
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        if let Some(e) = &error {
                            error_banner(ui, e.as_str());
                        } else if let Some(tex) = &texture {
                            let tw = tex.size_vec2();
                            let scale = (780.0 / tw.x.max(1.0)).min(500.0 / tw.y.max(1.0)).min(1.0);
                            ui.centered_and_justified(|ui| {
                                ui.add(egui::Image::new(tex).fit_to_exact_size(tw * scale));
                            });
                            ui.add_space(6.0);
                            widgets::text(ui, &format!("原始尺寸 {} × {} 像素", tw.x as u32, tw.y as u32), 11.5, TEXT_3);
                        } else {
                            widgets::text(ui, "暂无可显示的预览内容", 12.5, TEXT_3);
                        }
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "关闭", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if close { self.modal = None; } else { self.modal = Some(Modal::SftpPreview { name, path, texture, error }); }
            }
            Modal::DockerExec { container_id, container_name, mut command, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 560.0, |ui| {
                    close = modal_header(ui, ph::TERMINAL_WINDOW, BLUE, BLUE_SOFT, "在容器内执行命令", &format!("{container_name} · docker exec {container_id}"));
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        field_block(ui, "要执行的命令（在容器内通过 /bin/sh -c 运行）", true, |ui| {
                            widgets::input(ui, "docker_exec_cmd", &mut command, "例如 ls -la /app 或 cat /etc/os-release", w, 38.0, Some(ph::TERMINAL_WINDOW));
                        });
                        info_banner(ui, ph::INFO, "适合执行一次性诊断命令；需要交互式 Shell 时请使用容器卡片上的「终端」按钮。");
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "执行", Some(ph::PLAY), BtnKind::Primary, BtnSize::Md, !command.trim().is_empty()).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let handle = self.docker.session_id.and_then(|sid| self.sessions.iter().find(|s| s.id == sid).and_then(|s| s.shared.as_ref()).and_then(|sh| sh.handle()));
                    if command.trim().is_empty() {
                        error = Some("请输入要执行的命令".into());
                        self.modal = Some(Modal::DockerExec { container_id, container_name, command, error });
                    } else if let (Some(sid), Some(h)) = (self.docker.session_id, handle) {
                        let req = self.log_req_seq;
                        self.log_req_seq += 1;
                        let cmd = format!("docker exec {} sh -c '{}' 2>&1", container_id, command.trim().replace('\'', "'\\''"));
                        ssh::fetch_command_log(&self.rt.handle(), h, req, cmd, 30, self.events_tx.clone(), self.ctx.clone());
                        self.modal = Some(Modal::LogViewer { request_id: req, title: format!("容器命令输出 · {container_name}"), subtitle: format!("$ {}", command.trim()), content: None, error: None });
                    } else {
                        error = Some("当前 Docker 会话不可用".into());
                        self.modal = Some(Modal::DockerExec { container_id, container_name, command, error });
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::DockerExec { container_id, container_name, command, error });
                }
            }
            Modal::KillPid { mut pid, mut signal, mut error } => {
                let mut close = false;
                let mut submit = false;
                modal_shell(ctx, 460.0, |ui| {
                    close = modal_header(ui, ph::PROHIBIT, RED, RED_BG, "结束指定进程", "向远端任意 PID 发送终止信号");
                    egui::Frame::NONE.inner_margin(Margin::symmetric(24, 16)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        let w = ui.available_width();
                        if let Some(e) = &error { error_banner(ui, e.as_str()); }
                        ui.horizontal(|ui| {
                            field_block(ui, "进程 PID", true, |ui| {
                                widgets::input(ui, "kill_pid", &mut pid, "例如 12345", 200.0, 38.0, None);
                            });
                            field_block(ui, "信号", true, |ui| {
                                egui::ComboBox::from_id_salt("kill_signal_combo")
                                    .selected_text(signal.clone())
                                    .width(150.0)
                                    .show_ui(ui, |ui| {
                                        for s in ["TERM", "KILL", "INT", "HUP"] {
                                            ui.selectable_value(&mut signal, s.to_string(), s);
                                        }
                                    });
                            });
                        });
                        widgets::text_wrap(ui, "TERM 为优雅终止（默认），KILL 为强制结束（进程无法清理临时文件）。请确认 PID 属于你了解的进程，误杀系统进程可能导致服务中断。", 11.8, TEXT_3);
                    });
                    footer_frame(ui, |ui| {
                        if widgets::btn(ui, "发送信号", Some(ph::PROHIBIT), BtnKind::Danger, BtnSize::Md, !pid.trim().is_empty()).clicked() { submit = true; }
                        if widgets::btn(ui, "取消", None, BtnKind::Secondary, BtnSize::Md, true).clicked() { close = true; }
                    });
                });
                if submit {
                    let parsed: Result<u32, _> = pid.trim().parse();
                    let handle = self.monitor.session_id.and_then(|sid| self.sessions.iter().find(|s| s.id == sid).and_then(|s| s.shared.as_ref()).and_then(|sh| sh.handle()));
                    match (parsed, self.monitor.session_id, handle) {
                        (Ok(p), Some(sid), Some(h)) if p > 1 => {
                            let cmd = format!("kill -{} {} 2>&1", signal, p);
                            ssh::run_remote_action(&self.rt.handle(), h, sid, "process", cmd, format!("已向进程 {p} 发送 SIG{signal}"), 8, self.events_tx.clone(), self.ctx.clone());
                            self.modal = None;
                        }
                        (Ok(_), _, _) => {
                            error = Some("不能结束 PID 0 或 1，请填写大于 1 的进程号".into());
                            self.modal = Some(Modal::KillPid { pid, signal, error });
                        }
                        _ => {
                            error = Some("PID 必须是正整数".into());
                            self.modal = Some(Modal::KillPid { pid, signal, error });
                        }
                    }
                } else if close {
                    self.modal = None;
                } else {
                    self.modal = Some(Modal::KillPid { pid, signal, error });
                }
            }
        }
    }

    // ------------------------- 提交逻辑 -------------------------

    fn submit_host_form(&mut self, form: &HostFormState) -> Result<(), String> {
        let name = form.name.trim().to_string();
        if name.is_empty() {
            return Err("请填写主机名称".into());
        }
        let host_addr = form.host.trim().to_string();
        if host_addr.is_empty() {
            return Err("请填写主机地址（IP 或域名）".into());
        }
        let port: u16 = form.port.trim().parse().map_err(|_| "端口必须是 1 - 65535 之间的数字")?;
        if port == 0 {
            return Err("端口必须在 1 - 65535 之间".into());
        }
        let username = form.username.trim().to_string();
        if username.is_empty() {
            return Err("请填写登录用户名".into());
        }
        if form.auth == AuthMethod::PrivateKey && form.key_path.trim().is_empty() {
            return Err("密钥认证需要填写私钥文件路径".into());
        }
        let jump_id = form.jump_host_id.trim().to_string();
        if !jump_id.is_empty() {
            if Some(jump_id.as_str()) == form.editing_id.as_deref() {
                return Err("不能把主机本身设置为自己的跳板机".into());
            }
            let mut cursor = jump_id.clone();
            let mut seen: Vec<String> = form.editing_id.iter().cloned().collect();
            while !cursor.is_empty() {
                if seen.contains(&cursor) {
                    return Err("跳板机配置存在循环引用，请重新选择".into());
                }
                seen.push(cursor.clone());
                let Some(j) = self.data.host_by_id(&cursor) else {
                    return Err("选择的跳板机已不存在，请重新选择".into());
                };
                cursor = j.jump_host_id.trim().to_string();
            }
        }
        let tags: Vec<String> = form
            .tags
            .split(|c| c == ',' || c == '，' || c == ';' || c == '；')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();
        let tags: Vec<String> = {
            let mut out = Vec::new();
            for t in tags {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
            out
        };
        let group = if form.group.trim().is_empty() { "未分组".to_string() } else { form.group.trim().to_string() };

        let password = if form.auth == AuthMethod::Password && form.remember_secret && !form.password.is_empty() {
            Some(form.password.clone())
        } else {
            None
        };
        let passphrase = if form.auth == AuthMethod::PrivateKey && form.remember_secret && !form.passphrase.is_empty() {
            Some(form.passphrase.clone())
        } else {
            None
        };

        if let Some(editing_id) = &form.editing_id {
            let summary = {
                let Some(h) = self.data.hosts.iter_mut().find(|h| &h.id == editing_id) else {
                    return Err("要编辑的主机已不存在".into());
                };
                h.name = name.clone();
                h.group = group;
                h.host = host_addr;
                h.port = port;
                h.username = username;
                h.auth = form.auth.clone();
                h.password = password;
                h.passphrase = passphrase;
                h.key_path = if form.auth == AuthMethod::PrivateKey { Some(form.key_path.trim().to_string()) } else { None };
                h.remember_secret = form.remember_secret;
                h.tags = tags;
                h.note = form.note.trim().to_string();
                h.jump_host_id = form.jump_host_id.trim().to_string();
                format!("{} · {}@{}:{}", h.name, h.username, h.host, h.port)
            };
            self.add_activity("host", "更新主机", &summary);
            self.toast(NoticeKind::Success, format!("已更新主机「{name}」"));
        } else {
            let now = now_ts();
            let host = HostProfile {
                id: format!("host-{}-{}", now, self.data.hosts.len() + 1),
                name: name.clone(),
                group,
                host: host_addr,
                port,
                username,
                auth: form.auth.clone(),
                password,
                key_path: if form.auth == AuthMethod::PrivateKey { Some(form.key_path.trim().to_string()) } else { None },
                passphrase,
                remember_secret: form.remember_secret,
                tags,
                note: form.note.trim().to_string(),
                color: form.color.clone(),
                last_used: None,
                created_at: now,
                jump_host_id: form.jump_host_id.trim().to_string(),
            };
            self.add_activity("host", "新增主机", &format!("{} · {}", host.name, host.endpoint()));
            self.data.hosts.push(host);
            self.toast(NoticeKind::Success, format!("已保存主机「{name}」"));
        }
        self.save();
        Ok(())
    }

    fn submit_tunnel_form(&mut self, form: &TunnelFormState) -> Result<(), String> {
        let name = form.name.trim().to_string();
        if name.is_empty() {
            return Err("请填写隧道名称".into());
        }
        if form.host_id.is_empty() || self.data.host_by_id(&form.host_id).is_none() {
            return Err("请选择一条用于转发的主机".into());
        }
        if form.kind == TunnelKind::Remote && form.host_id.is_empty() {
            return Err("远程转发需要选择一条 SSH 主机".into());
        }
        let bind_addr = if form.bind_addr.trim().is_empty() { "127.0.0.1".to_string() } else { form.bind_addr.trim().to_string() };
        let local_port: u16 = form.local_port.trim().parse().map_err(|_| "监听端口必须是 1 - 65535 之间的数字")?;
        if local_port == 0 {
            return Err("监听端口必须在 1 - 65535 之间".into());
        }
        let duplicate = self.data.tunnels.iter().any(|t| {
            Some(t.id.as_str()) != form.editing_id.as_deref()
                && t.bind_addr == bind_addr
                && t.local_port == local_port
                && (t.kind == TunnelKind::Remote) == (form.kind == TunnelKind::Remote)
                && (form.kind != TunnelKind::Remote || t.host_id == form.host_id)
        });
        if duplicate {
            return Err(if form.kind == TunnelKind::Remote {
                format!("该主机上的远端地址 {bind_addr}:{local_port} 已被另一条隧道使用")
            } else {
                format!("本地地址 {bind_addr}:{local_port} 已被另一条隧道使用")
            });
        }
        let (remote_host, remote_port) = if form.kind == TunnelKind::Local || form.kind == TunnelKind::Remote {
            let rh = form.remote_host.trim().to_string();
            if rh.is_empty() {
                return Err(if form.kind == TunnelKind::Remote { "远程转发需要填写本地目标主机".into() } else { "本地转发需要填写远端目标主机".into() });
            }
            let rp: u16 = form.remote_port.trim().parse().map_err(|_| "目标端口必须是 1 - 65535 之间的数字")?;
            if rp == 0 {
                return Err("目标端口必须在 1 - 65535 之间".into());
            }
            (rh, rp)
        } else {
            (String::new(), 0)
        };
        let note = form.note.trim().to_string();

        if let Some(editing_id) = &form.editing_id {
            let was_active = self.tunnel_ctl.contains_key(editing_id);
            if was_active {
                self.stop_tunnel(editing_id);
            }
            {
                let Some(t) = self.data.tunnels.iter_mut().find(|t| &t.id == editing_id) else {
                    return Err("要编辑的隧道已不存在".into());
                };
                t.name = name.clone();
                t.host_id = form.host_id.clone();
                t.kind = form.kind.clone();
                t.bind_addr = bind_addr.clone();
                t.local_port = local_port;
                t.remote_host = remote_host;
                t.remote_port = remote_port;
                t.note = note;
                t.auto_start = form.auto_start;
            }
            self.add_activity("tunnel", "更新端口转发", &format!("{} · {}:{}", name, bind_addr, local_port));
            self.toast(NoticeKind::Success, format!("已更新隧道「{name}」"));
        } else {
            let rule = TunnelRule {
                id: format!("tun-{}-{}", now_ts(), self.data.tunnels.len() + 1),
                name: name.clone(),
                host_id: form.host_id.clone(),
                kind: form.kind.clone(),
                bind_addr,
                local_port,
                remote_host,
                remote_port,
                note,
                auto_start: form.auto_start,
            };
            self.add_activity("tunnel", "新增端口转发", &format!("{} · {}:{}", name, rule.bind_addr, rule.local_port));
            self.data.tunnels.push(rule);
            self.toast(NoticeKind::Success, format!("已创建隧道「{name}」"));
        }
        self.save();
        Ok(())
    }

    fn submit_snippet_form(&mut self, form: &SnippetFormState) -> Result<(), String> {
        let title = form.title.trim().to_string();
        if title.is_empty() {
            return Err("请填写片段标题".into());
        }
        let category = if form.category.trim().is_empty() { "未分类".to_string() } else { form.category.trim().to_string() };
        let command = form.command.trim().to_string();
        if command.is_empty() {
            return Err("请填写要执行的命令内容".into());
        }
        if let Some(editing_id) = &form.editing_id {
            let Some(s) = self.data.snippets.iter_mut().find(|s| &s.id == editing_id) else {
                return Err("要编辑的片段已不存在".into());
            };
            s.title = title.clone();
            s.category = category;
            s.description = form.description.trim().to_string();
            s.command = command;
            self.add_activity("snippet", "更新代码片段", &title);
            self.toast(NoticeKind::Success, format!("已更新片段「{title}」"));
        } else {
            let snip = Snippet {
                id: format!("snip-{}-{}", now_ts(), self.data.snippets.len() + 1),
                title: title.clone(),
                category,
                description: form.description.trim().to_string(),
                command,
                builtin: false,
            };
            self.add_activity("snippet", "新增代码片段", &title);
            self.data.snippets.push(snip);
            self.toast(NoticeKind::Success, format!("已保存片段「{title}」"));
        }
        self.save();
        Ok(())
    }

    fn submit_keygen(&mut self, form: &KeyGenState) -> Result<KeyInfo, String> {
        let name = form.name.trim();
        if name.is_empty() {
            return Err("请填写密钥名称".into());
        }
        if !form.passphrase.is_empty() && form.passphrase.len() < 4 {
            return Err("私钥口令至少需要 4 个字符（留空表示不加密）".into());
        }
        let comment = if form.comment.trim().is_empty() { name } else { form.comment.trim() };
        let info = keys::generate_key_with(&self.store.keys_dir, name, comment, &form.passphrase, &form.algorithm)?;
        self.refresh_keys();
        self.add_activity("key", "生成 SSH 密钥", &format!("{} · {}", info.name, info.algorithm));
        self.save();
        self.toast(NoticeKind::Success, format!("已生成密钥「{}」", info.name));
        Ok(info)
    }

    fn submit_import_key(&mut self, form: &ImportKeyState) -> Result<KeyInfo, String> {
        if form.path.trim().is_empty() {
            return Err("请输入本机私钥文件路径".into());
        }
        let info = keys::import_key(&self.store.keys_dir, form.path.trim())?;
        self.refresh_keys();
        self.add_activity("key", "导入 SSH 密钥", &format!("{} · {}", info.name, info.algorithm));
        self.save();
        self.toast(NoticeKind::Success, format!("已导入密钥「{}」", info.name));
        Ok(info)
    }

    fn submit_credential(&mut self, st: CredentialState) -> Result<(), String> {
        if st.secret.is_empty() {
            return Err("请输入密码或口令".into());
        }
        match st.purpose.clone() {
            CredentialPurpose::Connect { mut host, is_new, switch_page } => {
                if st.remember {
                    match host.auth {
                        AuthMethod::Password => host.password = Some(st.secret.clone()),
                        AuthMethod::PrivateKey => host.passphrase = Some(st.secret.clone()),
                    }
                    host.remember_secret = true;
                }
                if is_new {
                    if st.save_host {
                        if host.id.trim().is_empty() {
                            host.id = format!("host-{}-{}", now_ts(), self.data.hosts.len() + 1);
                        }
                        host.created_at = now_ts();
                        if !self.data.hosts.iter().any(|h| h.id == host.id) {
                            self.add_activity("host", "新增主机", &format!("{} · {}", host.name, host.endpoint()));
                            self.data.hosts.push(host.clone());
                            self.save();
                            self.toast(NoticeKind::Success, format!("已保存主机「{}」", host.name));
                        }
                    } else {
                        host.id = String::new();
                    }
                } else if let Some(existing) = self.data.hosts.iter_mut().find(|h| h.id == host.id) {
                    existing.password = host.password.clone();
                    existing.passphrase = host.passphrase.clone();
                    existing.remember_secret = st.remember;
                    host.password = existing.password.clone();
                    host.passphrase = existing.passphrase.clone();
                    self.save();
                }
                self.modal = None;
                self.connect_profile(host, Some(st.secret.clone()), false, switch_page);
                Ok(())
            }
            CredentialPurpose::Reconnect { session_id, mut host } => {
                if st.remember {
                    match host.auth {
                        AuthMethod::Password => host.password = Some(st.secret.clone()),
                        AuthMethod::PrivateKey => host.passphrase = Some(st.secret.clone()),
                    }
                    host.remember_secret = true;
                }
                if let Some(existing) = self.data.hosts.iter_mut().find(|h| h.id == host.id) {
                    existing.password = host.password.clone();
                    existing.passphrase = host.passphrase.clone();
                    existing.remember_secret = existing.remember_secret || st.remember;
                    self.save();
                }
                self.modal = None;
                self.restart_ssh_session(session_id, host, Some(st.secret.clone()));
                Ok(())
            }
            CredentialPurpose::Tunnel { tunnel_id } => {
                let Some(rule) = self.data.tunnels.iter().find(|t| t.id == tunnel_id).cloned() else {
                    return Err("该隧道已不存在".into());
                };
                let Some(mut host) = self.data.host_by_id(&rule.host_id).cloned() else {
                    return Err("该隧道关联的主机已不存在".into());
                };
                if st.remember {
                    match host.auth {
                        AuthMethod::Password => host.password = Some(st.secret.clone()),
                        AuthMethod::PrivateKey => host.passphrase = Some(st.secret.clone()),
                    }
                    host.remember_secret = true;
                    if let Some(existing) = self.data.hosts.iter_mut().find(|h| h.id == host.id) {
                        existing.password = host.password.clone();
                        existing.passphrase = host.passphrase.clone();
                        existing.remember_secret = true;
                    }
                    self.save();
                }
                self.modal = None;
                self.launch_tunnel(rule, host, Some(st.secret.clone()));
                Ok(())
            }
        }
    }

    pub fn start_upload(&mut self, remote_dir: &str, local_path: &str) -> Result<(), String> {
        let expanded = crate::store::shellexpand_home(local_path);
        let path = std::path::Path::new(&expanded);
        let meta = std::fs::metadata(path).map_err(|_| format!("找不到本机文件：{expanded}"))?;
        if !meta.is_file() {
            return Err("所选路径不是普通文件".into());
        }
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .ok_or_else(|| "无法识别文件名".to_string())?;
        let Some(sid) = self.sftp.session_id else {
            return Err("当前没有可用的 SFTP 会话".into());
        };
        let tid = self.next_transfer_id;
        self.next_transfer_id += 1;
        let total = meta.len();
        let item = TransferItem {
            id: tid,
            session_id: sid,
            name: name.clone(),
            direction: "上传".into(),
            local_path: expanded.clone(),
            remote_path: join_path(remote_dir, &name),
            total,
            done: 0,
            state: TransferState::Running,
            speed_bps: 0.0,
            message: String::new(),
        };
        let cmd = SftpCmd::Upload {
            transfer_id: tid,
            local: expanded,
            remote_dir: remote_dir.to_string(),
            name: name.clone(),
        };
        if !self.sftp_send(sid, cmd) {
            return Err("SFTP 通道尚未就绪，请稍后重试".into());
        }
        self.transfers.insert(0, item);
        if self.transfers.len() > 30 {
            self.transfers.truncate(30);
        }
        self.toast(NoticeKind::Info, format!("已开始上传 {name}"));
        Ok(())
    }

    pub fn execute_confirm(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeleteHost(id) => {
                let name = self.data.host_by_id(&id).map(|h| h.name.clone()).unwrap_or_else(|| "主机".into());
                let related: Vec<String> = self.data.tunnels.iter().filter(|t| t.host_id == id).map(|t| t.id.clone()).collect();
                for tid in &related {
                    self.stop_tunnel(tid);
                    self.tunnel_runtime.remove(tid);
                }
                self.data.tunnels.retain(|t| t.host_id != id);
                self.data.hosts.retain(|h| h.id != id);
                self.host_selected.remove(&id);
                self.host_checks.remove(&id);
                self.save();
                self.add_activity("host", "删除主机", &name);
                self.save();
                self.toast(NoticeKind::Success, if related.is_empty() { format!("已删除主机「{name}」") } else { format!("已删除主机「{name}」及 {} 条关联隧道", related.len()) });
            }
            ConfirmAction::DeleteHosts(ids) => {
                let existing: Vec<HostProfile> = self.data.hosts.iter().filter(|h| ids.iter().any(|id| id == &h.id)).cloned().collect();
                if existing.is_empty() {
                    return;
                }
                let related: Vec<String> = self.data.tunnels.iter().filter(|t| ids.iter().any(|id| id == &t.host_id)).map(|t| t.id.clone()).collect();
                for tid in &related {
                    self.stop_tunnel(tid);
                    self.tunnel_runtime.remove(tid);
                }
                self.data.tunnels.retain(|t| !ids.iter().any(|id| id == &t.host_id));
                self.data.hosts.retain(|h| !ids.iter().any(|id| id == &h.id));
                for id in &ids {
                    self.host_selected.remove(id);
                    self.host_checks.remove(id);
                }
                if self.data.hosts.is_empty() {
                    self.host_batch_mode = false;
                }
                let count = existing.len();
                let names: Vec<String> = existing.iter().take(5).map(|h| h.name.clone()).collect();
                let more = if count > 5 { format!(" 等共 {count} 台") } else { String::new() };
                let summary = format!("{}{}", names.join("、"), more);
                self.add_activity("host", "批量删除主机", &summary);
                self.save();
                self.toast(
                    NoticeKind::Success,
                    if related.is_empty() {
                        format!("已删除 {count} 台主机")
                    } else {
                        format!("已删除 {count} 台主机及 {} 条关联隧道", related.len())
                    },
                );
            }
            ConfirmAction::DeleteTunnel(id) => {
                let name = self.data.tunnels.iter().find(|t| t.id == id).map(|t| t.name.clone()).unwrap_or_else(|| "隧道".into());
                self.stop_tunnel(&id);
                self.tunnel_runtime.remove(&id);
                self.data.tunnels.retain(|t| t.id != id);
                self.add_activity("tunnel", "删除端口转发", &name);
                self.save();
                self.toast(NoticeKind::Success, format!("已删除隧道「{name}」"));
            }
            ConfirmAction::DeleteSnippet(id) => {
                let title = self.data.snippets.iter().find(|s| s.id == id).map(|s| s.title.clone()).unwrap_or_else(|| "片段".into());
                self.data.snippets.retain(|s| s.id != id);
                self.add_activity("snippet", "删除代码片段", &title);
                self.save();
                self.toast(NoticeKind::Success, format!("已删除片段「{title}」"));
            }
            ConfirmAction::DeleteKey(name) => match keys::delete_app_key(&self.store.keys_dir, &name) {
                Ok(()) => {
                    self.refresh_keys();
                    self.add_activity("key", "删除 SSH 密钥", &name);
                    self.save();
                    self.toast(NoticeKind::Success, format!("已删除密钥「{name}」"));
                }
                Err(e) => self.toast(NoticeKind::Error, e),
            },
            ConfirmAction::ForgetKnownHost(endpoint) => self.forget_known_host(&endpoint),
            ConfirmAction::EditorCloseTab(id) => {
                self.editor.close_tab(id);
            }
            ConfirmAction::SftpDelete { path, is_dir } => {
                if let Some(sid) = self.sftp.session_id {
                    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                    if self.sftp_send(sid, SftpCmd::Delete { path, is_dir }) {
                        self.sftp.op_pending = Some(format!("正在删除 {name}…"));
                    } else {
                        self.toast(NoticeKind::Error, "SFTP 通道尚未就绪");
                    }
                }
            }
            ConfirmAction::SftpDeleteMany { items } => {
                if let Some(sid) = self.sftp.session_id {
                    let count = items.len();
                    if count == 0 {
                        return;
                    }
                    let paths: Vec<String> = items.iter().map(|(p, _)| p.clone()).collect();
                    if self.sftp_send(sid, SftpCmd::DeleteMany { items }) {
                        self.sftp.op_pending = Some(format!("正在删除 {count} 项…"));
                        self.sftp.checked.retain(|p| !paths.contains(p));
                    } else {
                        self.toast(NoticeKind::Error, "SFTP 通道尚未就绪");
                    }
                }
            }
            ConfirmAction::KillProcess { session_id, pid, name, signal } => {
                let handle = self
                    .sessions
                    .iter()
                    .find(|s| s.id == session_id)
                    .and_then(|s| s.shared.as_ref())
                    .and_then(|sh| sh.handle());
                if let Some(handle) = handle {
                    let sig = if signal == "KILL" { "KILL" } else { "TERM" };
                    ssh::kill_process(self.rt.handle(), handle, session_id, pid, sig.into(), self.events_tx.clone(), self.ctx.clone());
                    self.toast(NoticeKind::Info, format!("正在向进程 {}（PID {pid}）发送 SIG{sig}…", name));
                } else {
                    self.toast(NoticeKind::Error, "SSH 会话已断开，无法结束进程");
                }
            }
        }
    }
}

fn join_path(dir: &str, name: &str) -> String {
    if dir == "/" || dir.is_empty() {
        format!("/{name}")
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}

fn snippet_categories(data: &AppData) -> Vec<String> {
    let mut cats: Vec<String> = vec!["系统巡检".into(), "Docker".into(), "日志排查".into(), "网络诊断".into()];
    for s in &data.snippets {
        if !s.category.is_empty() && !cats.contains(&s.category) {
            cats.push(s.category.clone());
        }
    }
    cats
}