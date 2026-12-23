use super::*;
use crate::app::*;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use egui_phosphor::regular as ph;

const HOST_SORTS: [(&str, &str); 4] = [
    ("recent", "最近使用"),
    ("name", "名称 A-Z"),
    ("group", "按分组"),
    ("address", "按地址"),
];

enum HostAction {
    Connect(String),
    Edit(String),
    Duplicate(String),
    Delete(String),
    Copy(String),
    Check(String),
    Detail(String),
    ToggleSelect(String),
}

impl App {
    pub fn page_hosts(&mut self, ui: &mut Ui) {
        let mut new_host = false;
        let mut import_ssh = false;
        let mut export_ssh = false;
        let mut toggle_batch = false;
        let total = self.data.hosts.len();

        // 清理已经不存在的选中主机
        let valid_ids: Vec<String> = self.data.hosts.iter().map(|h| h.id.clone()).collect();
        self.host_selected.retain(|id| valid_ids.contains(id));

        page_header(ui, "主机资产", Page::Hosts.subtitle(), |ui| {
            if widgets::btn(ui, "导出 SSH 配置", Some(ph::EXPORT), BtnKind::Secondary, BtnSize::Md, total > 0).clicked() {
                export_ssh = true;
            }
            if widgets::btn(ui, "导入 SSH 配置", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                import_ssh = true;
            }
            if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                new_host = true;
            }
            let batch_label = if self.host_batch_mode { "退出批量" } else { "批量管理" };
            let batch_icon = if self.host_batch_mode { ph::X } else { ph::CHECK_SQUARE };
            let batch_kind = if self.host_batch_mode { BtnKind::Primary } else { BtnKind::Secondary };
            if widgets::btn(ui, batch_label, Some(batch_icon), batch_kind, BtnSize::Md, total > 0).clicked() {
                toggle_batch = true;
            }
        });
        if toggle_batch {
            self.host_batch_mode = !self.host_batch_mode;
            self.host_selected.clear();
        }
        if new_host {
            self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
        }
        if import_ssh {
            self.modal = Some(Modal::ImportSshConfig { path: "~/.ssh/config".into(), error: None });
        }
        if export_ssh {
            self.modal = Some(Modal::ExportSshConfig { path: "~/.ssh/nimbus_config".into(), error: None, ids: Vec::new() });
        }
        ui.add_space(4.0);

        let groups = self.data.groups();
        if !groups.contains(&self.host_group_filter) && self.host_group_filter != "全部" {
            self.host_group_filter = "全部".into();
        }
        let sort_key = if HOST_SORTS.iter().any(|(k, _)| *k == self.data.settings.host_sort) {
            self.data.settings.host_sort.clone()
        } else {
            "recent".into()
        };
        let sort_label = HOST_SORTS.iter().find(|(k, _)| *k == sort_key).map(|(_, l)| *l).unwrap_or("最近使用");
        let w = ui.available_width();
        let mut sort_changed = false;
        ui.horizontal(|ui| {
            let search_w = (w * 0.38).clamp(240.0, 340.0);
            widgets::input(ui, "host_search", &mut self.host_search, "搜索主机名称、地址、用户名、分组或标签", search_w, 36.0, Some(ph::MAGNIFYING_GLASS));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::text(ui, &format!("共 {total} 台主机 · 已保存凭据仅存本机"), 11.8, TEXT_4);
                ui.add_space(8.0);
                egui::ComboBox::from_id_salt("host_sort_select")
                    .width(116.0)
                    .selected_text(egui::RichText::new(sort_label).font(font_regular(12.0)).color(TEXT))
                    .show_ui(ui, |ui| {
                        for (key, label) in HOST_SORTS {
                            if ui.selectable_value(&mut self.data.settings.host_sort, key.to_string(), label).changed() {
                                sort_changed = true;
                            }
                        }
                    });
                widgets::text(ui, "排序", 11.3, TEXT_4);
            });
        });
        if sort_changed {
            self.save();
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
            let all_count = self.data.hosts.len();
            if widgets::chip(ui, &format!("全部  {all_count}"), self.host_group_filter == "全部").clicked() {
                self.host_group_filter = "全部".into();
            }
            for g in &groups {
                let count = self.data.hosts.iter().filter(|h| &h.group == g).count();
                if widgets::chip(ui, &format!("{g}  {count}"), &self.host_group_filter == g).clicked() {
                    self.host_group_filter = g.clone();
                }
            }
        });
        ui.add_space(10.0);

        let q = self.host_search.trim().to_lowercase();
        let mut filtered: Vec<HostProfile> = self
            .data
            .hosts
            .iter()
            .filter(|h| self.host_group_filter == "全部" || h.group == self.host_group_filter)
            .filter(|h| {
                if q.is_empty() {
                    return true;
                }
                let hay = format!("{} {} {} {} {}", h.name, h.host, h.username, h.group, h.tags.join(" ")).to_lowercase();
                hay.contains(&q)
            })
            .cloned()
            .collect();
        match sort_key.as_str() {
            "name" => filtered.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.name.cmp(&b.name))),
            "group" => filtered.sort_by(|a, b| a.group.cmp(&b.group).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
            "address" => filtered.sort_by(|a, b| a.host.to_lowercase().cmp(&b.host.to_lowercase()).then(a.port.cmp(&b.port)).then(a.name.cmp(&b.name))),
            _ => filtered.sort_by(|a, b| b.last_used.unwrap_or(0).cmp(&a.last_used.unwrap_or(0)).then(a.name.cmp(&b.name))),
        }
        let filtered_ids: Vec<String> = filtered.iter().map(|h| h.id.clone()).collect();

        // ================= 批量操作面板 =================
        if self.host_batch_mode && total > 0 {
            let selected_count = self.host_selected.len();
            let mut exit_batch = false;
            let mut select_all_filtered = false;
            let mut clear_selection = false;
            let mut batch_connect = false;
            let mut batch_clone = false;
            let mut batch_group = false;
            let mut batch_tag = false;
            let mut batch_check = false;
            let mut batch_copy_cmd = false;
            let mut batch_export = false;
            let mut batch_delete = false;
            let any_selected = selected_count > 0;
            egui::Frame {
                inner_margin: egui::Margin::symmetric(14, 11),
                outer_margin: egui::Margin::ZERO,
                fill: BG_CARD,
                stroke: Stroke::new(1.0_f32, BORDER_STRONG),
                corner_radius: CornerRadius::same(6),
                shadow: egui::epaint::Shadow::NONE,
            }
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    widgets::text_medium(ui, "批量管理", 13.2, TEXT);
                    widgets::text(ui, &format!("已选 {selected_count} 台 · 当前筛选 {} 台", filtered.len()), 11.8, if any_selected { BLUE_DARK } else { TEXT_3 });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if widgets::btn(ui, "退出批量", Some(ph::X), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
                            exit_batch = true;
                        }
                        if widgets::btn(ui, "清除选择", None, BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                            clear_selection = true;
                        }
                        if widgets::btn(ui, "全选当前筛选", Some(ph::CHECK_SQUARE), BtnKind::Secondary, BtnSize::Sm, !filtered_ids.is_empty()).clicked() {
                            select_all_filtered = true;
                        }
                    });
                });
                widgets::h_line(ui);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    if widgets::btn(ui, "批量连接", Some(ph::PLUGS_CONNECTED), BtnKind::Primary, BtnSize::Sm, any_selected).clicked() {
                        batch_connect = true;
                    }
                    if widgets::btn(ui, "批量克隆", Some(ph::COPY), BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                        batch_clone = true;
                    }
                    if widgets::btn(ui, "移动分组", Some(ph::FOLDERS), BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                        batch_group = true;
                    }
                    if widgets::btn(ui, "添加标签", Some(ph::TAG), BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                        batch_tag = true;
                    }
                    if widgets::btn(ui, "连通性检测", Some(ph::PULSE), BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                        batch_check = true;
                    }
                    if widgets::btn(ui, "复制 SSH 命令", Some(ph::TERMINAL_WINDOW), BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                        batch_copy_cmd = true;
                    }
                    if widgets::btn(ui, "导出所选配置", Some(ph::EXPORT), BtnKind::Secondary, BtnSize::Sm, any_selected).clicked() {
                        batch_export = true;
                    }
                    if widgets::btn(ui, "批量删除", Some(ph::TRASH), BtnKind::Danger, BtnSize::Sm, any_selected).clicked() {
                        batch_delete = true;
                    }
                });
            });
            ui.add_space(10.0);

            let ordered_ids: Vec<String> = self
                .data
                .hosts
                .iter()
                .filter(|h| self.host_selected.contains(&h.id))
                .map(|h| h.id.clone())
                .collect();
            if exit_batch {
                self.host_batch_mode = false;
                self.host_selected.clear();
            }
            if select_all_filtered {
                for id in &filtered_ids {
                    self.host_selected.insert(id.clone());
                }
            }
            if clear_selection {
                self.host_selected.clear();
            }
            if batch_connect {
                self.batch_connect_hosts(&ordered_ids);
            }
            if batch_clone {
                self.clone_hosts(&ordered_ids);
            }
            if batch_group && !ordered_ids.is_empty() {
                self.modal = Some(Modal::HostBatchGroup { ids: ordered_ids.clone(), group: String::new(), error: None });
            }
            if batch_tag && !ordered_ids.is_empty() {
                self.modal = Some(Modal::HostBatchTag { ids: ordered_ids.clone(), tag: String::new(), error: None });
            }
            if batch_check {
                self.batch_check_hosts(&ordered_ids);
            }
            if batch_copy_cmd && !ordered_ids.is_empty() {
                let lines: Vec<String> = self
                    .data
                    .hosts
                    .iter()
                    .filter(|h| self.host_selected.contains(&h.id))
                    .map(ssh_command_line)
                    .collect();
                self.copy(&lines.join("\n"), &format!("{} 条 SSH 连接命令", lines.len()));
            }
            if batch_export && !ordered_ids.is_empty() {
                self.modal = Some(Modal::ExportSshConfig { path: "~/.ssh/nimbus_config".into(), error: None, ids: ordered_ids.clone() });
            }
            if batch_delete && !ordered_ids.is_empty() {
                let selected_hosts: Vec<&HostProfile> = self.data.hosts.iter().filter(|h| self.host_selected.contains(&h.id)).collect();
                let tunnel_count = self.data.tunnels.iter().filter(|t| self.host_selected.contains(&t.host_id)).count();
                let names: Vec<String> = selected_hosts.iter().take(6).map(|h| format!("「{}」", h.name)).collect();
                let more = if selected_hosts.len() > 6 { format!(" 等共 {} 台", selected_hosts.len()) } else { String::new() };
                let mut msg = format!("确定要删除以下 {} 台主机吗？\n\n{}{}", selected_hosts.len(), names.join("、"), more);
                if tunnel_count > 0 {
                    msg.push_str(&format!("\n\n与这些主机关联的 {tunnel_count} 条端口转发规则也会一并删除。"));
                }
                msg.push_str("\n\n此操作无法撤销。");
                self.modal = Some(Modal::Confirm {
                    title: "批量删除主机".into(),
                    message: msg,
                    confirm_label: format!("删除 {} 台主机", selected_hosts.len()),
                    danger: true,
                    action: ConfirmAction::DeleteHosts(ordered_ids.clone()),
                });
            }
        }

        if filtered.is_empty() {
            if self.data.hosts.is_empty() {
                let mut do_import = false;
                empty_card(ui, 440.0, ph::HARD_DRIVES, "还没有主机资产", "所有主机均由你自行添加；可以手动新建，也可以从 OpenSSH 的 ~/.ssh/config 导入 Host 定义。", |ui| {
                    if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                        self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
                    }
                    if widgets::btn(ui, "导入 SSH 配置", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        do_import = true;
                    }
                });
                if do_import {
                    self.modal = Some(Modal::ImportSshConfig { path: "~/.ssh/config".into(), error: None });
                }
            } else {
                let mut clear = false;
                empty_card(ui, 360.0, ph::MAGNIFYING_GLASS, "没有匹配的主机", "换个关键词，或者切换到其他分组再试试。", |ui| {
                    if widgets::btn(ui, "清除筛选条件", Some(ph::X), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        clear = true;
                    }
                });
                if clear {
                    self.host_search.clear();
                    self.host_group_filter = "全部".into();
                }
            }
            return;
        }

        let gap = 14.0;
        let card_w = (w - gap) / 2.0;
        let card_h = 158.0;
        let connecting_ids: Vec<String> = self
            .sessions
            .iter()
            .filter(|s| s.status == SessionStatus::Connecting)
            .filter_map(|s| s.profile.as_ref().map(|p| p.id.clone()))
            .collect();
        let mut action: Option<HostAction> = None;
        let mut chunk_index = 0usize;
        while chunk_index < filtered.len() {
            let end = (chunk_index + 2).min(filtered.len());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for host in &filtered[chunk_index..end] {
                    let is_connecting = connecting_ids.iter().any(|id| id == &host.id);
                    let selected = self.host_selected.contains(&host.id);
                    let check = self.host_checks.get(&host.id);
                    if let Some(act) = draw_host_card(ui, host, card_w, card_h, is_connecting, self.host_batch_mode, selected, check) {
                        action = Some(act);
                    }
                }
            });
            ui.add_space(gap);
            chunk_index = end;
        }

        match action {
            Some(HostAction::Connect(id)) => self.connect_host_by_id(&id, true),
            Some(HostAction::Edit(id)) => {
                if let Some(h) = self.data.host_by_id(&id).cloned() {
                    self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, Some(&h))));
                }
            }
            Some(HostAction::Duplicate(id)) => {
                self.clone_host_by_id(&id);
            }
            Some(HostAction::Delete(id)) => {
                if let Some(h) = self.data.host_by_id(&id).cloned() {
                    let tunnels = self.data.tunnels.iter().filter(|t| t.host_id == id).count();
                    let mut msg = format!("确定要删除主机「{}」吗？\n\n地址：{}\n分组：{}", h.name, h.endpoint(), h.group);
                    if tunnels > 0 {
                        msg.push_str(&format!("\n\n与该主机关联的 {tunnels} 条端口转发规则也会一并删除。"));
                    }
                    msg.push_str("\n\n此操作无法撤销。");
                    self.modal = Some(Modal::Confirm {
                        title: "删除主机".into(),
                        message: msg,
                        confirm_label: "删除主机".into(),
                        danger: true,
                        action: ConfirmAction::DeleteHost(id),
                    });
                }
            }
            Some(HostAction::Copy(text)) => self.copy(&text, "连接地址"),
            Some(HostAction::Check(id)) => self.check_host(&id),
            Some(HostAction::Detail(id)) => {
                if let Some(h) = self.data.host_by_id(&id).cloned() {
                    self.modal = Some(Modal::HostDetail(h));
                }
            }
            Some(HostAction::ToggleSelect(id)) => {
                if !self.host_selected.remove(&id) {
                    self.host_selected.insert(id);
                }
            }
            None => {}
        }
    }
}

fn ssh_command_line(h: &HostProfile) -> String {
    let host = h.host.trim();
    let host = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_string() };
    format!("ssh -p {} {}@{}", h.port, h.username.trim(), host)
}

#[allow(clippy::too_many_arguments)]
fn draw_host_card(
    ui: &mut Ui,
    h: &HostProfile,
    w: f32,
    height: f32,
    connecting: bool,
    batch_mode: bool,
    selected: bool,
    check: Option<&HostCheckState>,
) -> Option<HostAction> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    let p = ui.painter_at(rect);
    let hover_t = ui.ctx().animate_bool_with_time(ui.id().with(("host_card_hover", h.id.as_str())), hovered, 0.12);
    let fill = if batch_mode && selected { BLUE_SOFT_2 } else { BG_CARD };
    let stroke = if batch_mode {
        widgets::lerp_color(if selected { BLUE } else { BORDER }, if selected { BLUE } else { BORDER_STRONG }, hover_t)
    } else {
        widgets::lerp_color(if connecting { BLUE_TINT } else { BORDER }, if connecting { BLUE } else { BORDER_STRONG }, hover_t)
    };
    p.rect(rect, CornerRadius::same(6), fill, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);

    // 按钮交互区域（批量模式下隐藏单项操作，点击整卡切换选中）
    let connect_rect = Rect::from_min_size(Pos2::new(rect.right() - 14.0 - 66.0, rect.top() + 14.0), Vec2::new(66.0, 28.0));
    let edit_rect = Rect::from_center_size(Pos2::new(connect_rect.left() - 20.0, connect_rect.center().y), Vec2::splat(26.0));
    let delete_rect = Rect::from_center_size(Pos2::new(edit_rect.center().x - 28.0, connect_rect.center().y), Vec2::splat(26.0));
    let duplicate_rect = Rect::from_center_size(Pos2::new(delete_rect.center().x - 28.0, connect_rect.center().y), Vec2::splat(26.0));
    // 整卡响应必须先注册，按钮后注册才能位于命中测试的更上层
    let card_resp = ui.interact(rect, ui.id().with(("host_card", h.id.as_str())), Sense::click());
    if batch_mode && card_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    // 主机图标与名称：批量模式下图标位改为复选框
    let tile = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), Vec2::splat(30.0));
    if batch_mode {
        if selected || card_resp.hovered() {
            p.rect_filled(tile, CornerRadius::same(4), if selected { BLUE_SOFT } else { BG_MUTED });
        }
        let cb = Rect::from_center_size(tile.center(), Vec2::splat(18.0));
        if selected {
            p.rect_filled(cb, CornerRadius::same(4), BLUE);
            p.text(cb.center(), Align2::CENTER_CENTER, ph::CHECK, font_bold(11.0), Color32::WHITE);
        } else {
            p.rect(cb, CornerRadius::same(4), BG_CARD, Stroke::new(1.3_f32, if card_resp.hovered() { BLUE } else { BORDER_STRONG }), StrokeKind::Inside);
        }
    } else {
        p.rect(tile, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.text(tile.center(), Align2::CENTER_CENTER, ph::HARD_DRIVES, font_regular(15.0), TEXT_3);
    }

    let name_x = rect.left() + 54.0;
    let meta_right = if batch_mode { rect.right() - 14.0 } else { duplicate_rect.left() - 10.0 };
    let name_max = (meta_right - name_x).max(120.0);
    let name = crate::shell::truncate_text(ui, &h.name, font_medium(13.5), name_max);
    p.text(Pos2::new(name_x, rect.top() + 29.0), Align2::LEFT_CENTER, &name, font_medium(13.5), TEXT);
    let name_w = ui.fonts(|f| f.layout_no_wrap(name, font_medium(13.5), TEXT).size().x);
    let meta_text = format!("{}  /  {}", h.group, h.auth.short());
    let meta_font = font_regular(11.0);
    let meta_w = ui.fonts(|f| f.layout_no_wrap(meta_text.clone(), meta_font.clone(), TEXT_4).size().x);
    if name_x + name_w + 9.0 + meta_w <= meta_right {
        p.text(Pos2::new(name_x + name_w + 9.0, rect.top() + 29.5), Align2::LEFT_CENTER, meta_text, meta_font, TEXT_4);
    }
    if batch_mode && selected {
        p.text(Pos2::new(rect.right() - 14.0, rect.top() + 29.0), Align2::RIGHT_CENTER, "已选择", font_medium(11.0), BLUE_DARK);
    }

    // 地址与复制
    let status_w = if batch_mode { 0.0 } else { 106.0 };
    let ep_max = (w - 54.0 - 44.0 - status_w).max(60.0);
    let ep_text = crate::shell::truncate_text(ui, &h.endpoint(), font_mono(11.2), ep_max);
    p.text(Pos2::new(name_x, rect.top() + 50.0), Align2::LEFT_CENTER, &ep_text, font_mono(11.2), TEXT_2);
    let ep_w = ui.fonts(|f| f.layout_no_wrap(ep_text, font_mono(11.2), TEXT_2).size().x);
    let copy_rect = Rect::from_center_size(Pos2::new((name_x + ep_w + 14.0).min(rect.right() - 28.0 - status_w), rect.top() + 50.0), Vec2::new(24.0, 22.0));
    let copy_resp = ui.interact(copy_rect, ui.id().with(("host_copy", h.id.as_str())), Sense::click());
    if !batch_mode {
        if copy_resp.hovered() {
            p.rect_filled(copy_rect, CornerRadius::same(4), BG_MUTED_2);
        }
        p.text(copy_rect.center(), Align2::CENTER_CENTER, ph::COPY, font_regular(13.0), if copy_resp.hovered() { TEXT } else { TEXT_4 });
        widgets::tip(&copy_resp, "复制连接地址");
    }

    // 连通性状态 / 检测入口
    let mut check_clicked = false;
    if !batch_mode {
        let status_rect = Rect::from_min_size(Pos2::new(rect.right() - 15.0 - 100.0, rect.top() + 38.0), Vec2::new(100.0, 24.0));
        let check_resp = ui.interact(status_rect, ui.id().with(("host_check", h.id.as_str())), Sense::click());
        if check_resp.hovered() {
            p.rect_filled(status_rect, CornerRadius::same(4), BG_MUTED_2);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let cy = status_rect.center().y;
        match check {
            Some(HostCheckState::Checking) => {
                widgets::paint_spinner(&p, Pos2::new(status_rect.left() + 12.0, cy), 5.0, 1.7, BLUE, alpha(BLUE, 40), ui.input(|i| i.time));
                p.text(Pos2::new(status_rect.left() + 24.0, cy), Align2::LEFT_CENTER, "检测中…", font_regular(11.0), BLUE_DARK);
                widgets::tip(&check_resp, "正在检测 TCP 连通性");
            }
            Some(HostCheckState::Ok { latency_ms, at }) => {
                p.circle_filled(Pos2::new(status_rect.left() + 10.0, cy), 3.2, GREEN);
                p.text(Pos2::new(status_rect.left() + 20.0, cy), Align2::LEFT_CENTER, format!("延迟 {latency_ms} ms"), font_medium(11.0), GREEN_DARK);
                widgets::tip(&check_resp, &format!("TCP 可达 · 延迟 {latency_ms} ms · {}，点击重新检测", relative_time(*at)));
            }
            Some(HostCheckState::Failed { error, at }) => {
                p.circle_filled(Pos2::new(status_rect.left() + 10.0, cy), 3.2, RED);
                p.text(Pos2::new(status_rect.left() + 20.0, cy), Align2::LEFT_CENTER, "不可达", font_medium(11.0), RED_DARK);
                widgets::tip(&check_resp, &format!("TCP 不可达：{error} · {}，点击重新检测", relative_time(*at)));
            }
            None => {
                let color = if check_resp.hovered() { BLUE_DARK } else { TEXT_4 };
                p.text(Pos2::new(status_rect.left() + 10.0, cy), Align2::CENTER_CENTER, ph::PULSE, font_regular(13.5), color);
                p.text(Pos2::new(status_rect.left() + 24.0, cy), Align2::LEFT_CENTER, "检测连通性", font_regular(11.0), color);
                widgets::tip(&check_resp, "测试 TCP 端口连通性与握手延迟（2.5 秒超时）");
            }
        }
        if check_resp.clicked() {
            check_clicked = true;
        }
    }

    // 备注 + 详情
    let note_max = if batch_mode { w - 36.0 } else { w - 36.0 - 38.0 };
    let note_text = if h.note.trim().is_empty() { "暂无备注".to_string() } else { h.note.clone() };
    let note = crate::shell::truncate_text(ui, &note_text, font_regular(11.5), note_max.max(40.0));
    p.text(Pos2::new(rect.left() + 15.0, rect.top() + 75.0), Align2::LEFT_CENTER, note, font_regular(11.5), if h.note.trim().is_empty() { TEXT_4 } else { TEXT_3 });
    let mut detail_clicked = false;
    if !batch_mode {
        let detail_rect = Rect::from_min_size(Pos2::new(rect.right() - 15.0 - 36.0, rect.top() + 63.0), Vec2::new(36.0, 24.0));
        let detail_resp = ui.interact(detail_rect, ui.id().with(("host_detail", h.id.as_str())), Sense::click());
        if detail_resp.hovered() {
            p.rect_filled(detail_rect, CornerRadius::same(4), BG_MUTED_2);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        p.text(detail_rect.center(), Align2::CENTER_CENTER, "详情", font_medium(11.0), if detail_resp.hovered() { BLUE_DARK } else { TEXT_4 });
        widgets::tip(&detail_resp, "查看主机详情与关联信息");
        if detail_resp.clicked() {
            detail_clicked = true;
        }
    }

    // 分隔线
    p.line_segment([Pos2::new(rect.left() + 14.0, rect.top() + 92.0), Pos2::new(rect.right() - 14.0, rect.top() + 92.0)], Stroke::new(1.0_f32, BORDER));

    // 标签：纯文本，不使用灰色胶囊
    let mut tx = rect.left() + 15.0;
    let ty = rect.top() + 110.0;
    if h.tags.is_empty() {
        p.text(Pos2::new(tx, ty + 10.0), Align2::LEFT_CENTER, "无标签", font_regular(11.0), TEXT_4);
    } else {
        for tag in h.tags.iter().take(3) {
            let label = format!("#{tag}");
            let font = font_regular(11.0);
            let tw = ui.fonts(|f| f.layout_no_wrap(label.clone(), font.clone(), TEXT_3).size().x);
            if tx + tw > rect.right() - 150.0 {
                break;
            }
            p.text(Pos2::new(tx, ty + 10.0), Align2::LEFT_CENTER, label, font, TEXT_3);
            tx += tw + 9.0;
        }
    }

    // 最近使用
    let last = h.last_used.map(|t| format!("最近使用 {}", relative_time(t))).unwrap_or_else(|| "尚未连接".into());
    p.text(Pos2::new(rect.right() - 15.0, ty + 10.0), Align2::RIGHT_CENTER, last, font_regular(11.0), TEXT_4);

    if batch_mode {
        if card_resp.clicked() {
            return Some(HostAction::ToggleSelect(h.id.clone()));
        }
        return None;
    }

    let connect_resp = ui.interact(connect_rect, ui.id().with(("host_connect", h.id.as_str())), Sense::click());
    let edit_resp = ui.interact(edit_rect, ui.id().with(("host_edit", h.id.as_str())), Sense::click());
    let delete_resp = ui.interact(delete_rect, ui.id().with(("host_delete", h.id.as_str())), Sense::click());
    let duplicate_resp = ui.interact(duplicate_rect, ui.id().with(("host_dup", h.id.as_str())), Sense::click());
    for r in [&connect_resp, &edit_resp, &delete_resp, &duplicate_resp] {
        if r.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    // 连接按钮
    let cp = ui.painter_at(rect);
    let c_hover = connect_resp.hovered();
    let c_ht = ui.ctx().animate_bool_with_time(connect_resp.id.with("host_conn_hover"), c_hover, 0.10);
    if connecting {
        cp.rect(connect_rect, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        widgets::paint_spinner(&cp, Pos2::new(connect_rect.left() + 15.0, connect_rect.center().y), 5.0, 1.8, BLUE, alpha(BLUE, 45), ui.input(|i| i.time));
        cp.text(Pos2::new(connect_rect.left() + 25.0, connect_rect.center().y), Align2::LEFT_CENTER, "连接中", font_medium(11.2), BLUE_DARK);
    } else {
        cp.rect_filled(connect_rect, CornerRadius::same(4), widgets::lerp_color(BLUE, BLUE_DARK, c_ht));
        cp.text(Pos2::new(connect_rect.left() + 15.0, connect_rect.center().y), Align2::CENTER_CENTER, ph::ARROW_RIGHT, font_regular(13.0), Color32::WHITE);
        cp.text(Pos2::new(connect_rect.left() + 28.0, connect_rect.center().y), Align2::LEFT_CENTER, "连接", font_medium(12.0), Color32::WHITE);
    }

    // 编辑 / 删除 / 克隆
    let e_ht = ui.ctx().animate_bool_with_time(edit_resp.id.with("host_edit_hover"), edit_resp.hovered(), 0.10);
    if e_ht > 0.01 {
        cp.rect_filled(edit_rect, CornerRadius::same(4), alpha(BG_MUTED_2, (e_ht * 255.0) as u8));
    }
    cp.text(edit_rect.center(), Align2::CENTER_CENTER, ph::PENCIL_SIMPLE, font_regular(15.0), widgets::lerp_color(TEXT_3, TEXT, e_ht));
    widgets::tip(&edit_resp, "编辑主机");
    let d_ht = ui.ctx().animate_bool_with_time(delete_resp.id.with("host_del_hover"), delete_resp.hovered(), 0.10);
    if d_ht > 0.01 {
        cp.rect_filled(delete_rect, CornerRadius::same(4), alpha(RED_BG, (d_ht * 255.0) as u8));
    }
    cp.text(delete_rect.center(), Align2::CENTER_CENTER, ph::TRASH, font_regular(15.0), widgets::lerp_color(TEXT_3, RED, d_ht));
    widgets::tip(&delete_resp, "删除主机");
    let dup_ht = ui.ctx().animate_bool_with_time(duplicate_resp.id.with("host_dup_hover"), duplicate_resp.hovered(), 0.10);
    if dup_ht > 0.01 {
        cp.rect_filled(duplicate_rect, CornerRadius::same(4), alpha(BG_MUTED_2, (dup_ht * 255.0) as u8));
    }
    cp.text(duplicate_rect.center(), Align2::CENTER_CENTER, ph::COPY, font_regular(15.0), widgets::lerp_color(TEXT_3, TEXT, dup_ht));
    widgets::tip(&duplicate_resp, "克隆主机");

    if delete_resp.clicked() {
        Some(HostAction::Delete(h.id.clone()))
    } else if duplicate_resp.clicked() {
        Some(HostAction::Duplicate(h.id.clone()))
    } else if edit_resp.clicked() {
        Some(HostAction::Edit(h.id.clone()))
    } else if detail_clicked {
        Some(HostAction::Detail(h.id.clone()))
    } else if check_clicked {
        Some(HostAction::Check(h.id.clone()))
    } else if connect_resp.clicked() && !connecting {
        Some(HostAction::Connect(h.id.clone()))
    } else if copy_resp.clicked() {
        Some(HostAction::Copy(h.endpoint()))
    } else if card_resp.double_clicked() && !connecting {
        Some(HostAction::Connect(h.id.clone()))
    } else {
        None
    }
}