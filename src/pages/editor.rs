use super::*;
use crate::app::*;
use crate::editor::{EditorDialogMode, EditorScope, EditorState, PendingRemoteOpen, RemoteHostOption};
use crate::events::NoticeKind;
use crate::models::RemoteEntry;
use crate::ssh;
use crate::ssh::SftpCmd;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, CornerRadius, CursorIcon, FontId, Layout, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};
use egui_phosphor::regular as ph;
use std::path::PathBuf;
use std::sync::Arc;

pub enum EditorEvent {
    Dialog(EditorDialogMode, String),
    Save,
    CloseTab(u64),
    Reveal(PathBuf),
    WorkspaceChanged(String),
    Toast(NoticeKind, String),
    SwitchScope(EditorScope),
    SelectRemoteHost(u64),
    OpenHosts,
    RemoteListCurrent,
    RemoteEnterDir(String),
    RemoteUp,
    RemoteGoto,
    RemoteNewFile,
    RemoteOpenFile { session_id: u64, path: String },
}

fn file_icon(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.ends_with(".rs") {
        ph::GEAR_SIX
    } else if lower.ends_with(".md") || lower.ends_with(".txt") || lower.ends_with(".log") {
        ph::FILE_TEXT
    } else if lower.ends_with(".json") || lower.ends_with(".toml") || lower.ends_with(".yaml") || lower.ends_with(".yml") {
        ph::BRACKETS_CURLY
    } else if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".svg") || lower.ends_with(".ico") {
        ph::IMAGE
    } else if lower.ends_with(".sh") || lower.ends_with(".bat") || lower.ends_with(".ps1") {
        ph::TERMINAL_WINDOW
    } else {
        ph::FILE
    }
}

fn paint_empty_tree_actions(
    ui: &mut Ui,
    events: &mut Vec<EditorEvent>,
    clip: Rect,
    center: Pos2,
    title: &str,
    subtitle: &str,
    button_label: &str,
    icon: &str,
    tree_w: f32,
) {
    let p = ui.painter_at(clip);
    let tile = Rect::from_center_size(Pos2::new(center.x, center.y - 72.0), Vec2::splat(42.0));
    p.rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    p.text(tile.center(), Align2::CENTER_CENTER, icon, font_regular(20.0), TEXT_3);
    p.text(Pos2::new(center.x, center.y - 26.0), Align2::CENTER_CENTER, title, font_medium(13.0), TEXT);
    let sub = crate::shell::truncate_text(ui, subtitle, font_regular(11.2), (tree_w - 44.0).max(100.0));
    p.text(Pos2::new(center.x, center.y - 4.0), Align2::CENTER_CENTER, sub, font_regular(11.2), TEXT_3);
    let btn_rect = Rect::from_center_size(Pos2::new(center.x, center.y + 36.0), Vec2::new((tree_w - 48.0).clamp(110.0, 160.0), 32.0));
    let mut bui = ui.new_child(
        UiBuilder::new()
            .id_salt("ed_empty_remote_action")
            .max_rect(btn_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    bui.set_clip_rect(clip);
    if widgets::btn(&mut bui, button_label, Some(ph::ARROW_RIGHT), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
        events.push(EditorEvent::OpenHosts);
    }
}

pub fn render_editor_page(ed: &mut EditorState, ui: &mut Ui, remote_hosts: &[RemoteHostOption]) -> Vec<EditorEvent> {
    let mut events: Vec<EditorEvent> = Vec::new();
    let remote_scope = ed.scope == EditorScope::Remote;
    let active_remote_ref = ed.active_tab().and_then(|t| t.remote.clone());
    let active_is_remote = active_remote_ref.is_some();
    let active_saving = ed.active_tab().map(|t| t.saving).unwrap_or(false);
    let has_tab = ed.active_tab().is_some();
    let remote_id = ed.remote_session;
    let selected_host = remote_id.and_then(|id| remote_hosts.iter().find(|h| h.id == id).cloned());
    let host_ready = selected_host.as_ref().map(|h| h.ready).unwrap_or(false);
    let host_selected = selected_host.is_some();

    let subtitle = if remote_scope {
        "通过 SFTP 直接浏览、编辑并写回远端服务器文件"
    } else {
        "本地项目与文件，语法高亮、多标签与查找替换"
    };
    page_header(ui, "代码编辑", subtitle, |ui| {
        let save_label = if active_is_remote { "保存到远端" } else { "保存" };
        if widgets::btn(ui, save_label, Some(ph::FLOPPY_DISK), BtnKind::Primary, BtnSize::Md, has_tab && !active_saving).clicked() {
            events.push(EditorEvent::Save);
        }
        if remote_scope {
            if widgets::btn(ui, "刷新远端", Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, host_ready && !ed.remote_loading).clicked() {
                events.push(EditorEvent::RemoteListCurrent);
            }
            if widgets::btn(ui, "新建文件", Some(ph::FILE_PLUS), BtnKind::Secondary, BtnSize::Md, host_ready).clicked() {
                events.push(EditorEvent::RemoteNewFile);
            }
        } else {
            if widgets::btn(ui, "新建文件", Some(ph::FILE_PLUS), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                let base = if ed.current_dir.as_os_str().is_empty() {
                    String::new()
                } else {
                    format!("{}/", ed.current_dir.to_string_lossy().trim_end_matches(['/', '\\']))
                };
                events.push(EditorEvent::Dialog(EditorDialogMode::NewFile, base));
            }
            if widgets::btn(ui, "打开文件", Some(ph::FILE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                events.push(EditorEvent::Dialog(EditorDialogMode::OpenFile, String::new()));
            }
            let reveal_path = if active_is_remote {
                None
            } else {
                ed.active_tab().map(|t| t.path.clone()).or_else(|| {
                    if ed.current_dir.as_os_str().is_empty() { None } else { Some(ed.current_dir.clone()) }
                })
            };
            if widgets::btn(ui, "打开所在位置", Some(ph::ARROW_SQUARE_OUT), BtnKind::Secondary, BtnSize::Md, reveal_path.is_some()).clicked() {
                if let Some(p) = reveal_path {
                    events.push(EditorEvent::Reveal(p));
                }
            }
        }
    });
    ui.add_space(2.0);

    // ================= 本地 / 远程 模式切换条 =================
    let full_w = ui.available_width();
    let (sbar, _) = ui.allocate_exact_size(Vec2::new(full_w, 34.0), Sense::hover());
    let sbp = ui.painter_at(sbar);
    let seg_rect = Rect::from_min_size(Pos2::new(sbar.left(), sbar.top() + 2.0), Vec2::new(148.0, 30.0));
    sbp.rect(seg_rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let local_r = Rect::from_min_size(Pos2::new(seg_rect.left() + 2.0, seg_rect.top() + 2.0), Vec2::new(72.0, 26.0));
    let remote_r = Rect::from_min_size(Pos2::new(local_r.right(), local_r.top()), Vec2::new(72.0, 26.0));
    for (rect, label, active, scope) in [
        (local_r, "本地", !remote_scope, EditorScope::Local),
        (remote_r, "远程", remote_scope, EditorScope::Remote),
    ] {
        let resp = ui.interact(rect, ui.id().with(("ed_scope_tab", label)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let ht = ui.ctx().animate_bool_with_time(resp.id.with("scope_ht"), resp.hovered(), 0.10);
        if active {
            sbp.rect_filled(rect, CornerRadius::same(4), BLUE_SOFT);
        } else if ht > 0.01 {
            sbp.rect_filled(rect, CornerRadius::same(4), alpha(BG_MUTED, (ht * 255.0) as u8));
        }
        sbp.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            if active { font_medium(12.2) } else { font_regular(12.2) },
            if active { BLUE_DARK } else { widgets::lerp_color(TEXT_3, TEXT, ht) },
        );
        if resp.clicked() && !active {
            events.push(EditorEvent::SwitchScope(scope));
        }
    }

    let right_rect = Rect::from_min_max(Pos2::new(seg_rect.right() + 8.0, sbar.top()), Pos2::new(sbar.right(), sbar.bottom()));
    let mut rui = ui.new_child(
        UiBuilder::new()
            .id_salt("ed_scope_right")
            .max_rect(right_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    rui.set_clip_rect(right_rect);
    if remote_scope {
        if remote_hosts.is_empty() {
            widgets::text(&mut rui, "没有已连接的 SSH 主机", 11.5, TEXT_4);
        } else {
            let mut choice: Option<u64> = None;
            let selected_text = selected_host
                .as_ref()
                .map(|h| format!("{}{} · {}", if h.ready { "● " } else { "○ " }, h.name, h.endpoint))
                .unwrap_or_else(|| "选择 SSH 主机".into());
            egui::ComboBox::from_id_salt("editor_remote_host_select")
                .width(252.0)
                .selected_text(egui::RichText::new(selected_text).font(font_regular(12.0)).color(TEXT))
                .show_ui(&mut rui, |ui| {
                    for h in remote_hosts {
                        let label = format!("{}{} · {}", if h.ready { "● " } else { "○ " }, h.name, h.endpoint);
                        if ui.selectable_label(remote_id == Some(h.id), label).clicked() {
                            choice = Some(h.id);
                        }
                    }
                });
            widgets::text(&mut rui, "SSH 主机", 11.3, TEXT_4);
            if let Some(id) = choice {
                events.push(EditorEvent::SelectRemoteHost(id));
            }
        }
    } else {
        widgets::text(&mut rui, "本地工作区 · 修改后自动标记未保存", 11.3, TEXT_4);
    }
    ui.add_space(8.0);

    let w = ui.available_width();
    let panel_h = (ui.ctx().screen_rect().height() - ui.cursor().top() - 22.0).clamp(430.0, 920.0);
    let tree_w = if w >= 1120.0 { 256.0 } else { 218.0 };
    let gap = 14.0;
    let main_w = w - tree_w - gap;
    let mut need_refresh = false;
    let mut toggle_hidden = false;
    let mut go_up = false;
    let mut open_path: Option<PathBuf> = None;
    let mut tab_click: Option<u64> = None;
    let mut tab_close: Option<u64> = None;
    let mut find_toggle = false;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // ================= 左侧：资源管理器 =================
        let (tree_card, _) = ui.allocate_exact_size(Vec2::new(tree_w, panel_h), Sense::hover());
        let tp = ui.painter_at(tree_card);
        tp.rect(tree_card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let th_h = 42.0;
        let tree_title = if remote_scope { "远程资源管理器" } else { "资源管理器" };
        tp.text(Pos2::new(tree_card.left() + 14.0, tree_card.top() + th_h * 0.5), Align2::LEFT_CENTER, tree_title, font_medium(13.2), TEXT);
        let icon_sz = 26.0;
        let refresh_r = Rect::from_center_size(Pos2::new(tree_card.right() - 14.0 - icon_sz * 0.5, tree_card.top() + th_h * 0.5), Vec2::splat(icon_sz));
        let up_r = Rect::from_center_size(Pos2::new(refresh_r.left() - 3.0 - icon_sz * 0.5, refresh_r.center().y), Vec2::splat(icon_sz));
        let hidden_r = Rect::from_center_size(Pos2::new(up_r.left() - 3.0 - icon_sz * 0.5, refresh_r.center().y), Vec2::splat(icon_sz));
        let refresh_resp = ui.interact(refresh_r, ui.id().with("ed_tree_refresh"), Sense::click());
        let up_resp = ui.interact(up_r, ui.id().with("ed_tree_up"), Sense::click());
        let hidden_resp = ui.interact(hidden_r, ui.id().with("ed_tree_hidden"), Sense::click());
        let remote_parent = ssh::parent_of_remote(&ed.remote_path);
        let can_up = if remote_scope {
            host_ready
                && remote_id.is_some()
                && !ed.remote_loading
                && !ed.remote_path.is_empty()
                && remote_parent != ed.remote_path
        } else {
            ed.current_dir.parent().is_some()
        };
        let can_refresh = if remote_scope {
            host_ready && !ed.remote_loading
        } else {
            true
        };
        for (r, resp, icon, tip_text, active, enabled, busy) in [
            (&refresh_r, &refresh_resp, ph::ARROW_CLOCKWISE, "刷新目录", false, can_refresh, remote_scope && ed.remote_loading),
            (&up_r, &up_resp, ph::ARROW_UP, "上级目录", false, can_up, false),
            (&hidden_r, &hidden_resp, if ed.show_hidden { ph::EYE } else { ph::EYE_SLASH }, if ed.show_hidden { "隐藏隐藏文件" } else { "显示隐藏文件" }, ed.show_hidden, true, false),
        ] {
            if resp.hovered() && enabled {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                widgets::tip(resp, tip_text);
            }
            if active || (resp.hovered() && enabled) {
                tp.rect_filled(*r, CornerRadius::same(4), if active { BLUE_SOFT } else { BG_MUTED });
            }
            if busy {
                widgets::paint_spinner(&tp, r.center(), 6.0, 1.9, BLUE, alpha(BLUE, 35), ui.input(|i| i.time));
            } else {
                tp.text(r.center(), Align2::CENTER_CENTER, icon, font_regular(14.5), if !enabled { alpha(TEXT_4, 110) } else if active { BLUE_DARK } else if resp.hovered() { TEXT } else { TEXT_3 });
            }
        }
        if refresh_resp.clicked() && can_refresh {
            if remote_scope {
                events.push(EditorEvent::RemoteListCurrent);
            } else {
                need_refresh = true;
            }
        }
        if up_resp.clicked() && can_up {
            if remote_scope {
                events.push(EditorEvent::RemoteUp);
            } else {
                go_up = true;
            }
        }
        if hidden_resp.clicked() {
            toggle_hidden = true;
        }
        tp.line_segment([Pos2::new(tree_card.left(), tree_card.top() + th_h - 0.5), Pos2::new(tree_card.right(), tree_card.top() + th_h - 0.5)], Stroke::new(1.0_f32, BORDER));

        // 当前目录路径栏
        let path_rect = Rect::from_min_size(Pos2::new(tree_card.left() + 10.0, tree_card.top() + th_h + 8.0), Vec2::new(tree_w - 20.0, 30.0));
        tp.rect(path_rect, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let path_str = if remote_scope {
            if host_selected { ed.remote_path.clone() } else { "未连接远端主机".to_string() }
        } else if ed.current_dir.as_os_str().is_empty() {
            "未打开文件夹".to_string()
        } else {
            ed.current_dir.to_string_lossy().to_string()
        };
        let path_max = if remote_scope { tree_w - 74.0 } else { tree_w - 54.0 };
        let path_short = crate::shell::truncate_text(ui, &path_str, font_mono(10.6), path_max);
        tp.text(Pos2::new(path_rect.left() + 14.0, path_rect.center().y), Align2::CENTER_CENTER, ph::FOLDER_SIMPLE, font_regular(13.0), TEXT_3);
        tp.text(Pos2::new(path_rect.left() + 32.0, path_rect.center().y), Align2::LEFT_CENTER, path_short, font_mono(10.6), TEXT_2);
        if remote_scope && host_ready {
            let path_resp = ui.interact(path_rect, ui.id().with("ed_remote_path_goto"), Sense::click());
            if path_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                widgets::tip(&path_resp, "点击跳转到远端路径");
                tp.rect(path_rect, CornerRadius::same(4), Color32::TRANSPARENT, Stroke::new(1.0_f32, BLUE_TINT), StrokeKind::Inside);
            }
            tp.text(Pos2::new(path_rect.right() - 13.0, path_rect.center().y), Align2::CENTER_CENTER, ph::CARET_RIGHT, font_regular(11.0), if path_resp.hovered() { BLUE } else { TEXT_4 });
            if path_resp.clicked() && !ed.remote_loading {
                events.push(EditorEvent::RemoteGoto);
            }
        }

        let list_top = path_rect.bottom() + 8.0;
        let list_bottom = tree_card.bottom() - 30.0;
        let list_rect = Rect::from_min_max(Pos2::new(tree_card.left() + 1.0, list_top), Pos2::new(tree_card.right() - 1.0, list_bottom));
        let mut remote_visible_count = 0usize;

        if remote_scope {
            // ---------- 远程资源管理器列表 ----------
            if remote_hosts.is_empty() {
                paint_empty_tree_actions(
                    ui,
                    &mut events,
                    list_rect,
                    list_rect.center(),
                    "尚未连接 SSH 主机",
                    "连接任意 SSH 主机后即可浏览并编辑远端文件",
                    "前往主机资产",
                    ph::HARD_DRIVES,
                    tree_w,
                );
            } else if remote_id.is_none() || !host_selected {
                let c = list_rect.center();
                tp.text(Pos2::new(c.x, c.y - 8.0), Align2::CENTER_CENTER, "请选择一台 SSH 主机", font_medium(12.2), TEXT_2);
                tp.text(Pos2::new(c.x, c.y + 14.0), Align2::CENTER_CENTER, "在右上角选择已连接的会话", font_regular(11.0), TEXT_4);
            } else if !host_ready {
                let c = list_rect.center();
                widgets::paint_spinner(&tp, Pos2::new(c.x, c.y - 14.0), 17.0, 3.0, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
                tp.text(Pos2::new(c.x, c.y + 22.0), Align2::CENTER_CENTER, "正在初始化 SFTP 通道…", font_medium(12.8), TEXT_2);
                tp.text(Pos2::new(c.x, c.y + 44.0), Align2::CENTER_CENTER, "等待远端文件传输子系统就绪", font_regular(11.2), TEXT_3);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            } else {
                let sid = remote_id.unwrap_or(0);
                let err_h = if ed.remote_error.is_some() { 38.0 } else { 0.0 };
                let mut lui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("ed_remote_tree_list")
                        .max_rect(list_rect)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                lui.set_clip_rect(list_rect);
                if let Some(err) = ed.remote_error.clone() {
                    let er = Rect::from_min_size(list_rect.min, Vec2::new(list_rect.width(), 38.0));
                    let ep = lui.painter_at(er);
                    ep.rect_filled(er, CornerRadius::same(0), RED_BG);
                    ep.line_segment([Pos2::new(er.left(), er.bottom() - 0.5), Pos2::new(er.right(), er.bottom() - 0.5)], Stroke::new(1.0_f32, alpha(RED, 70)));
                    ep.text(Pos2::new(er.left() + 12.0, er.center().y), Align2::CENTER_CENTER, ph::WARNING_CIRCLE, font_regular(14.0), RED);
                    let msg = crate::shell::truncate_text(ui, &err, font_regular(11.2), tree_w - 100.0);
                    ep.text(Pos2::new(er.left() + 32.0, er.center().y), Align2::LEFT_CENTER, msg, font_regular(11.2), RED_DARK);
                    let retry_r = Rect::from_min_size(Pos2::new(er.right() - 58.0, er.center().y - 11.0), Vec2::new(48.0, 22.0));
                    let retry_resp = lui.interact(retry_r, ui.id().with("ed_remote_retry"), Sense::click());
                    if retry_resp.hovered() {
                        ep.rect_filled(retry_r, CornerRadius::same(3), alpha(RED, 25));
                        lui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ep.text(retry_r.center(), Align2::CENTER_CENTER, "重试", font_medium(10.6), RED_DARK);
                    if retry_resp.clicked() {
                        events.push(EditorEvent::RemoteListCurrent);
                    }
                    lui.add_space(err_h);
                }
                let entries_all: Vec<RemoteEntry> = ed.remote_entries.clone();
                let entries: Vec<RemoteEntry> = entries_all
                    .iter()
                    .filter(|e| ed.show_hidden || !e.name.starts_with('.'))
                    .cloned()
                    .collect();
                remote_visible_count = entries.len();
                let tree_area = Rect::from_min_max(Pos2::new(list_rect.left(), list_rect.top() + err_h), list_rect.max);
                if ed.remote_loading && entries.is_empty() {
                    let lp = lui.painter_at(tree_area);
                    widgets::paint_spinner(&lp, Pos2::new(tree_area.center().x, tree_area.center().y - 16.0), 17.0, 3.0, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
                    lp.text(Pos2::new(tree_area.center().x, tree_area.center().y + 22.0), Align2::CENTER_CENTER, "正在读取远端目录…", font_medium(12.8), TEXT_2);
                    let sub = crate::shell::truncate_text(ui, &ed.remote_path, font_regular(11.0), tree_w - 36.0);
                    lp.text(Pos2::new(tree_area.center().x, tree_area.center().y + 43.0), Align2::CENTER_CENTER, sub, font_regular(11.0), TEXT_3);
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                } else if entries.is_empty() && ed.remote_error.is_none() {
                    let c = tree_area.center();
                    lui.painter().text(Pos2::new(c.x, c.y - 10.0), Align2::CENTER_CENTER, "这个目录是空的", font_medium(12.2), TEXT_2);
                    lui.painter().text(Pos2::new(c.x, c.y + 12.0), Align2::CENTER_CENTER, "可在顶部点击「新建文件」", font_regular(11.0), TEXT_4);
                } else {
                    let entries_clone = entries.clone();
                    let active_ref = active_remote_ref.clone();
                    let modified_remote: Vec<(u64, String)> = ed
                        .tabs
                        .iter()
                        .filter(|t| t.modified())
                        .filter_map(|t| t.remote.as_ref().map(|r| (r.session_id, r.path.clone())))
                        .collect();
                    let interaction_ok = !ed.remote_loading && ed.remote_opening.is_none();
                    let mut click_dir: Option<String> = None;
                    let mut click_file: Option<String> = None;
                    egui::ScrollArea::vertical()
                        .id_salt("editor_remote_tree_scroll")
                        .auto_shrink([false, false])
                        .show(&mut lui, |ui| {
                            let row_h = 30.0;
                            for entry in &entries_clone {
                                let (rrect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                                let rp = ui.painter_at(rrect);
                                let is_active = active_ref
                                    .as_ref()
                                    .map(|r| r.session_id == sid && r.path == entry.path)
                                    .unwrap_or(false);
                                let is_mod = modified_remote.iter().any(|(s, p)| *s == sid && p == &entry.path);
                                if is_active {
                                    rp.rect_filled(rrect, CornerRadius::same(0), BLUE_SOFT);
                                    rp.rect_filled(Rect::from_min_size(Pos2::new(rrect.left(), rrect.top() + 6.0), Vec2::new(2.0, row_h - 12.0)), CornerRadius::same(1), BLUE);
                                } else if resp.hovered() && interaction_ok {
                                    rp.rect_filled(rrect, CornerRadius::same(0), BG_MUTED);
                                }
                                if resp.hovered() && interaction_ok {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let icon = if entry.is_dir { ph::FOLDER } else { file_icon(&entry.name) };
                                let icon_color = if entry.is_dir { BLUE } else if is_active { BLUE_DARK } else { TEXT_3 };
                                rp.text(Pos2::new(rrect.left() + 18.0, rrect.center().y), Align2::CENTER_CENTER, icon, font_regular(14.5), icon_color);
                                let name_max = (rrect.width() - 44.0 - if is_mod { 14.0 } else { 0.0 }).max(40.0);
                                let display = crate::shell::truncate_text(ui, &entry.name, font_regular(12.2), name_max);
                                rp.text(Pos2::new(rrect.left() + 34.0, rrect.center().y), Align2::LEFT_CENTER, display, font_regular(12.2), if is_active { BLUE_DARK } else { TEXT });
                                if is_mod {
                                    rp.text(Pos2::new(rrect.right() - 12.0, rrect.center().y), Align2::CENTER_CENTER, "●", font_regular(8.0), BLUE);
                                }
                                if resp.clicked() && interaction_ok {
                                    if entry.is_dir {
                                        click_dir = Some(entry.path.clone());
                                    } else {
                                        click_file = Some(entry.path.clone());
                                    }
                                }
                            }
                            ui.add_space(6.0);
                        });
                    if let Some(dir) = click_dir {
                        events.push(EditorEvent::RemoteEnterDir(dir));
                    } else if let Some(path) = click_file {
                        if let Some(id) = ed.has_remote_tab(sid, &path) {
                            ed.active_tab = Some(id);
                            ed.focus_editor_once = true;
                        } else {
                            events.push(EditorEvent::RemoteOpenFile { session_id: sid, path });
                        }
                    }
                    if ed.remote_loading {
                        widgets::loading_overlay(ui, tree_area, "正在读取远端目录…", &ed.remote_path);
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                    }
                }
            }
        } else {
            // ---------- 本地资源管理器列表 ----------
            let active_path = ed.active_tab().filter(|t| t.remote.is_none()).map(|t| t.path.clone());
            if ed.current_dir.as_os_str().is_empty() {
                let c = list_rect.center();
                let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 78.0), Vec2::splat(42.0));
                tp.rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                tp.text(tile.center(), Align2::CENTER_CENTER, ph::FOLDER_OPEN, font_regular(20.0), TEXT_3);
                tp.text(Pos2::new(c.x, c.y - 32.0), Align2::CENTER_CENTER, "尚未打开文件夹", font_medium(13.2), TEXT);
                tp.text(Pos2::new(c.x, c.y - 10.0), Align2::CENTER_CENTER, "选择一个本地文件夹作为工作区", font_regular(11.2), TEXT_3);
                let btns_rect = Rect::from_center_size(Pos2::new(c.x, c.y + 34.0), Vec2::new((tree_w - 48.0).max(120.0), 76.0));
                let mut bui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("ed_empty_actions")
                        .max_rect(btns_rect)
                        .layout(Layout::top_down(Align::Center)),
                );
                bui.set_clip_rect(tree_card);
                if widgets::btn(&mut bui, "打开文件夹", Some(ph::FOLDER_OPEN), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
                    events.push(EditorEvent::Dialog(EditorDialogMode::OpenFolder, String::new()));
                }
                bui.add_space(6.0);
                if widgets::btn(&mut bui, "打开文件", Some(ph::FILE), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
                    events.push(EditorEvent::Dialog(EditorDialogMode::OpenFile, String::new()));
                }
            } else {
                let mut lui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("ed_tree_list")
                        .max_rect(list_rect)
                        .layout(Layout::top_down(Align::LEFT)),
                );
                lui.set_clip_rect(list_rect);
                if let Some(err) = &ed.tree_error {
                    let msg = crate::shell::truncate_text(ui, err, font_regular(11.5), tree_w - 36.0);
                    lui.painter().text(Pos2::new(list_rect.left() + 14.0, list_rect.top() + 18.0), Align2::LEFT_CENTER, msg, font_regular(11.5), RED_DARK);
                } else if ed.tree_entries.is_empty() {
                    let c = list_rect.center();
                    lui.painter().text(Pos2::new(c.x, c.y - 10.0), Align2::CENTER_CENTER, "这个文件夹是空的", font_medium(12.2), TEXT_2);
                    lui.painter().text(Pos2::new(c.x, c.y + 12.0), Align2::CENTER_CENTER, "可在顶部点击「新建文件」", font_regular(11.0), TEXT_4);
                } else {
                    let entries = ed.tree_entries.clone();
                    let modified_paths: Vec<PathBuf> = ed.tabs.iter().filter(|t| t.modified() && t.remote.is_none()).map(|t| t.path.clone()).collect();
                    egui::ScrollArea::vertical()
                        .id_salt("editor_tree_scroll")
                        .auto_shrink([false, false])
                        .show(&mut lui, |ui| {
                            let row_h = 30.0;
                            for entry in &entries {
                                let (rrect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
                                let rp = ui.painter_at(rrect);
                                let is_active = !entry.is_dir && active_path.as_deref() == Some(entry.path.as_path());
                                let is_mod = modified_paths.iter().any(|p| p == &entry.path);
                                if is_active {
                                    rp.rect_filled(rrect, CornerRadius::same(0), BLUE_SOFT);
                                    rp.rect_filled(Rect::from_min_size(Pos2::new(rrect.left(), rrect.top() + 6.0), Vec2::new(2.0, row_h - 12.0)), CornerRadius::same(1), BLUE);
                                } else if resp.hovered() {
                                    rp.rect_filled(rrect, CornerRadius::same(0), BG_MUTED);
                                }
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                let icon = if entry.is_dir { ph::FOLDER } else { file_icon(&entry.name) };
                                let icon_color = if entry.is_dir { BLUE } else if is_active { BLUE_DARK } else { TEXT_3 };
                                rp.text(Pos2::new(rrect.left() + 18.0, rrect.center().y), Align2::CENTER_CENTER, icon, font_regular(14.5), icon_color);
                                let name_max = (rrect.width() - 44.0 - if is_mod { 14.0 } else { 0.0 }).max(40.0);
                                let display = crate::shell::truncate_text(ui, &entry.name, font_regular(12.2), name_max);
                                rp.text(Pos2::new(rrect.left() + 34.0, rrect.center().y), Align2::LEFT_CENTER, display, font_regular(12.2), if is_active { BLUE_DARK } else { TEXT });
                                if is_mod {
                                    rp.text(Pos2::new(rrect.right() - 12.0, rrect.center().y), Align2::CENTER_CENTER, "●", font_regular(8.0), BLUE);
                                }
                                if resp.clicked() {
                                    open_path = Some(entry.path.clone());
                                }
                            }
                            ui.add_space(6.0);
                        });
                }
            }
        }

        // 底部信息
        let fb = Rect::from_min_max(Pos2::new(tree_card.left() + 1.0, list_bottom), Pos2::new(tree_card.right() - 1.0, tree_card.bottom() - 1.0));
        tp.rect_filled(fb, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, BG_MUTED);
        tp.line_segment([Pos2::new(fb.left(), fb.top() + 0.5), Pos2::new(fb.right(), fb.top() + 0.5)], Stroke::new(1.0_f32, BORDER));
        let info = if remote_scope {
            if remote_hosts.is_empty() {
                "远程编辑 · 未连接".to_string()
            } else if !host_ready {
                "远程编辑 · 等待 SFTP 通道".to_string()
            } else if ed.remote_loading {
                "正在读取远端目录…".to_string()
            } else {
                let hidden = ed.remote_entries.iter().filter(|e| e.name.starts_with('.')).count();
                format!(
                    "远端 · {} 个项目{}",
                    remote_visible_count,
                    if !ed.show_hidden && hidden > 0 { format!(" · {hidden} 个隐藏") } else { String::new() }
                )
            }
        } else if ed.current_dir.as_os_str().is_empty() {
            "本地工作区".to_string()
        } else {
            format!("{} 个项目{}", ed.tree_entries.len(), if ed.show_hidden { " · 含隐藏文件" } else { "" })
        };
        tp.text(Pos2::new(fb.left() + 12.0, fb.center().y), Align2::LEFT_CENTER, info, font_regular(10.6), TEXT_3);

        // ================= 右侧：标签栏 + 编辑区 =================
        let (card, _) = ui.allocate_exact_size(Vec2::new(main_w, panel_h), Sense::hover());
        let p = ui.painter_at(card);
        p.rect(card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        let tab_h = 38.0;
        let tabbar = Rect::from_min_size(card.min, Vec2::new(main_w, tab_h));
        p.rect_filled(tabbar, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, BG_MUTED);
        p.line_segment([Pos2::new(tabbar.left(), tabbar.bottom() - 0.5), Pos2::new(tabbar.right(), tabbar.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
        let reopen_btn = Rect::from_center_size(Pos2::new(tabbar.right() - 50.0, tabbar.center().y), Vec2::splat(26.0));
        let reopen_resp = ui.interact(reopen_btn, ui.id().with("ed_reopen_btn"), Sense::click());
        let can_reopen = !ed.closed_tabs.is_empty();
        if reopen_resp.hovered() && can_reopen {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            widgets::tip(&reopen_resp, "重新打开最近关闭的标签（Ctrl+Shift+T）");
        }
        if reopen_resp.hovered() && can_reopen {
            p.rect_filled(reopen_btn, CornerRadius::same(4), BG_MUTED_2);
        }
        p.text(reopen_btn.center(), Align2::CENTER_CENTER, ph::ARROW_COUNTER_CLOCKWISE, font_regular(15.0), if can_reopen { if reopen_resp.hovered() { BLUE_DARK } else { TEXT_3 } } else { alpha(TEXT_4, 110) });
        if reopen_resp.clicked() && can_reopen {
            if let Some(name) = ed.reopen_closed_tab() {
                ed.focus_editor_once = true;
                events.push(EditorEvent::Toast(NoticeKind::Info, format!("已重新打开标签「{name}」")));
            }
        }
        let find_btn = Rect::from_center_size(Pos2::new(tabbar.right() - 22.0, tabbar.center().y), Vec2::splat(26.0));
        let find_resp = ui.interact(find_btn, ui.id().with("ed_find_btn"), Sense::click());
        if find_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            widgets::tip(&find_resp, "查找与替换（Ctrl+F）");
        }
        if ed.find_open || find_resp.hovered() {
            p.rect_filled(find_btn, CornerRadius::same(4), if ed.find_open { BLUE_SOFT } else { BG_MUTED_2 });
        }
        p.text(find_btn.center(), Align2::CENTER_CENTER, ph::MAGNIFYING_GLASS, font_regular(15.0), if ed.find_open { BLUE_DARK } else if find_resp.hovered() { TEXT } else { TEXT_3 });
        if find_resp.clicked() && has_tab {
            find_toggle = true;
        }
        let tabs_area = Rect::from_min_max(tabbar.min, Pos2::new(tabbar.right() - 66.0, tabbar.bottom()));
        if ed.tabs.is_empty() {
            p.text(Pos2::new(tabs_area.left() + 14.0, tabbar.center().y), Align2::LEFT_CENTER, "没有打开的文件", font_regular(11.5), TEXT_4);
        } else {
            let tabs_snapshot: Vec<(u64, String, bool, bool, bool)> = ed
                .tabs
                .iter()
                .map(|t| (t.id, t.name.clone(), t.modified(), ed.active_tab == Some(t.id), t.remote.is_some()))
                .collect();
            let mut tui = ui.new_child(
                UiBuilder::new()
                    .id_salt("ed_tab_strip")
                    .max_rect(tabs_area)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            tui.set_clip_rect(tabs_area);
            egui::ScrollArea::horizontal()
                .id_salt("ed_tab_scroll")
                .auto_shrink([false, true])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(&mut tui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (id, name, modified, active, remote) in &tabs_snapshot {
                        let name_w = ui.fonts(|f| f.layout_no_wrap(name.clone(), font_regular(12.0), TEXT).size().x);
                        let tw = (name_w + 56.0).clamp(104.0, 190.0);
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(tw, tab_h), Sense::click_and_drag());
                        let rp = ui.painter_at(r);
                        if *active {
                            rp.rect_filled(r, CornerRadius::same(0), BG_CARD);
                            rp.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.0), Vec2::new(r.width(), 2.0)), CornerRadius::same(0), BLUE);
                        } else if resp.hovered() {
                            rp.rect_filled(r, CornerRadius::same(0), alpha(BG_MUTED_2, 160));
                        }
                        rp.line_segment([Pos2::new(r.right() - 0.5, r.top() + 8.0), Pos2::new(r.right() - 0.5, r.bottom() - 8.0)], Stroke::new(1.0_f32, BORDER));
                        let icon = if *remote { ph::HARD_DRIVES } else { file_icon(name) };
                        rp.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::CENTER_CENTER, icon, font_regular(13.0), if *active { BLUE_DARK } else if *remote { BLUE } else { TEXT_3 });
                        let nm = crate::shell::truncate_text(ui, name, font_regular(12.0), tw - 54.0);
                        rp.text(Pos2::new(r.left() + 25.0, r.center().y), Align2::LEFT_CENTER, nm, font_regular(12.0), if *active { TEXT } else { TEXT_2 });
                        let close_r = Rect::from_center_size(Pos2::new(r.right() - 15.0, r.center().y), Vec2::splat(20.0));
                        let close_resp = ui.interact(close_r, ui.id().with(("ed_tab_close", *id)), Sense::click());
                        if close_resp.hovered() {
                            rp.rect_filled(close_r, CornerRadius::same(4), BG_MUTED_2);
                        }
                        if *modified && !close_resp.hovered() {
                            rp.circle_filled(close_r.center(), 3.2, BLUE);
                        } else {
                            rp.text(close_r.center(), Align2::CENTER_CENTER, ph::X, font_regular(11.0), if close_resp.hovered() { TEXT } else { TEXT_4 });
                        }
                        if close_resp.clicked() {
                            tab_close = Some(*id);
                        } else if resp.clicked() {
                            tab_click = Some(*id);
                        }
                        // 拖拽标签调整顺序
                        if resp.drag_started() {
                            ui.memory_mut(|m| m.data.insert_temp(egui::Id::new("ed_tab_drag"), *id));
                        }
                        let drag_src: Option<u64> = ui.memory(|m| m.data.get_temp(egui::Id::new("ed_tab_drag")));
                        if drag_src == Some(*id) && resp.dragged() {
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        }
                        if let Some(src) = drag_src {
                            if resp.hovered() && src != *id && ui.input(|i| i.pointer.any_released()) {
                                if let (Some(a), Some(b)) = (ed.tabs.iter().position(|t| t.id == src), ed.tabs.iter().position(|t| t.id == *id)) {
                                    let moved = ed.tabs.remove(a);
                                    ed.tabs.insert(b, moved);
                                    ui.memory_mut(|m| m.data.remove::<u64>(egui::Id::new("ed_tab_drag")));
                                }
                            }
                        }
                    }
                    if ui.input(|i| i.pointer.any_released()) {
                        ui.memory_mut(|m| m.data.remove::<u64>(egui::Id::new("ed_tab_drag")));
                    }
                });
        }

        let mut content_top = tabbar.bottom();
        if ed.find_open && has_tab {
            let fh = 42.0;
            let frect = Rect::from_min_size(Pos2::new(card.left(), content_top), Vec2::new(main_w, fh));
            p.rect_filled(frect, CornerRadius::same(0), BG_MUTED);
            p.line_segment([Pos2::new(frect.left(), frect.bottom() - 0.5), Pos2::new(frect.right(), frect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
            let mut fui = ui.new_child(
                UiBuilder::new()
                    .id_salt("ed_find_bar")
                    .max_rect(frect.shrink2(Vec2::new(10.0, 5.0)))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            fui.set_clip_rect(frect);
            fui.spacing_mut().item_spacing.x = 6.0;
            widgets::input(&mut fui, "ed_find_query", &mut ed.find_query, "查找内容", 168.0, 30.0, Some(ph::MAGNIFYING_GLASS));
            if ed.focus_find_once {
                let id = fui.make_persistent_id(("nimbus_input", "ed_find_query"));
                fui.memory_mut(|m| m.request_focus(id));
                ed.focus_find_once = false;
            }
            widgets::input(&mut fui, "ed_replace_query", &mut ed.replace_query, "替换为", 150.0, 30.0, Some(ph::ARROW_RIGHT));
            let matches = ed.count_matches();
            let label = if ed.find_query.is_empty() { "输入关键字".to_string() } else { format!("{matches} 处匹配") };
            widgets::text(&mut fui, &label, 11.2, if matches > 0 { BLUE_DARK } else { TEXT_4 });
            if widgets::btn(&mut fui, "全部替换", None, BtnKind::Secondary, BtnSize::Sm, !ed.find_query.is_empty() && matches > 0).clicked() {
                let n = ed.replace_all();
                events.push(EditorEvent::Toast(NoticeKind::Success, format!("已替换 {n} 处匹配")));
            }
            fui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_btn(ui, ph::X, Some("关闭查找栏")).clicked() {
                    ed.find_open = false;
                }
            });
            content_top = frect.bottom();
        }

        let status_h = 28.0;
        let status_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, card.bottom() - status_h), Pos2::new(card.right() - 1.0, card.bottom() - 1.0));
        let editor_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, content_top), Pos2::new(card.right() - 1.0, status_rect.top()));
        let sp = ui.painter_at(status_rect);
        sp.rect_filled(status_rect, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, BG_MUTED);
        sp.line_segment([Pos2::new(status_rect.left(), status_rect.top() + 0.5), Pos2::new(status_rect.right(), status_rect.top() + 0.5)], Stroke::new(1.0_f32, BORDER));
        let mut saving_now = false;

        if ed.tabs.is_empty() {
            let c = editor_rect.center();
            let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 76.0), Vec2::splat(44.0));
            p.rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            p.text(tile.center(), Align2::CENTER_CENTER, if remote_scope { ph::HARD_DRIVES } else { ph::CODE_SIMPLE }, font_regular(21.0), TEXT_3);
            if remote_scope {
                p.text(Pos2::new(c.x, c.y - 30.0), Align2::CENTER_CENTER, "还没有打开远端文件", font_medium(15.5), TEXT);
                p.text(Pos2::new(c.x, c.y - 6.0), Align2::CENTER_CENTER, "在左侧远程资源管理器中选择文件，直接编辑并保存回远端服务器", font_regular(12.0), TEXT_3);
                p.text(Pos2::new(c.x, c.y + 18.0), Align2::CENTER_CENTER, "通过 SFTP 浏览 / 读取 / 写回，保留语法高亮、多标签与查找替换", font_regular(11.2), TEXT_4);
                p.text(Pos2::new(c.x, c.y + 44.0), Align2::CENTER_CENTER, "Ctrl+S 保存并写回远端 · Ctrl+F 查找替换 · 点击左侧路径可跳转目录", font_regular(11.0), TEXT_4);
            } else {
                p.text(Pos2::new(c.x, c.y - 30.0), Align2::CENTER_CENTER, "还没有打开文件", font_medium(15.5), TEXT);
                p.text(Pos2::new(c.x, c.y - 6.0), Align2::CENTER_CENTER, "在左侧资源管理器中选择文件，或打开本地文件夹作为工作区", font_regular(12.0), TEXT_3);
                p.text(Pos2::new(c.x, c.y + 18.0), Align2::CENTER_CENTER, "支持 Rust / Python / JS / TS / JSON / YAML / TOML / Shell / C / C++ / Go / HTML / CSS / Markdown / SQL 语法高亮", font_regular(11.2), TEXT_4);
                p.text(Pos2::new(c.x, c.y + 44.0), Align2::CENTER_CENTER, "Ctrl+S 保存 · Ctrl+F 查找替换 · Ctrl+Shift+S 另存为 · Ctrl+Shift+E 进入编辑器", font_regular(11.0), TEXT_4);
            }
            let status_text = if remote_scope {
                if ed.remote_loading {
                    "正在读取远端目录…"
                } else if !host_ready {
                    "等待 SFTP 通道"
                } else {
                    "远程编辑 · 就绪"
                }
            } else {
                "就绪"
            };
            sp.text(Pos2::new(status_rect.left() + 12.0, status_rect.center().y), Align2::LEFT_CENTER, status_text, font_regular(10.8), TEXT_3);
        } else if let Some(pos) = ed.tabs.iter().position(|t| Some(t.id) == ed.active_tab) {
            let mut tab = ed.tabs.remove(pos);
            let lang = tab.language;
            let wrap = ed.word_wrap;
            let lines = tab.content.split('\n').count().max(1);
            let font = FontId::monospace(13.5);
            let row_h = ui.fonts(|f| f.row_height(&font)).max(16.0);
            let digits = lines.to_string().len();
            let gutter_w = 20.0 + digits as f32 * 8.0 + 8.0;
            let view_rect = editor_rect;
            saving_now = tab.saving;

            let mut vui = ui.new_child(
                UiBuilder::new()
                    .id_salt(("ed_scroll_host", tab.id))
                    .max_rect(view_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            vui.set_clip_rect(view_rect);
            let mut content_changed = false;
            let mut new_cursor: Option<(usize, usize)> = None;
            let mut cursor_char_idx: Option<usize> = None;
            let mut matched_bracket_line: Option<(char, usize)> = None;
            let goto_line_pending = ed.pending_goto_line.take();
            if goto_line_pending.is_some() {
                ed.focus_editor_once = true;
            }
            let want_focus = ed.focus_editor_once;
            ed.focus_editor_once = false;
            let before_content = tab.content.clone();

            let text_id = egui::Id::new(("editor_text", tab.id));
            egui::ScrollArea::both()
                .id_salt(("ed_scroll", tab.id))
                .auto_shrink([false, false])
                .show(&mut vui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let total_h = (row_h * lines as f32 + 16.0 + 24.0).max(view_rect.height() - 2.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let (grect, _) = ui.allocate_exact_size(Vec2::new(gutter_w, total_h), Sense::hover());
                        let gp = ui.painter_at(grect);
                        gp.rect_filled(grect, CornerRadius::same(0), BG_MUTED);
                        gp.line_segment([grect.right_top(), grect.right_bottom()], Stroke::new(1.0_f32, BORDER));
                        let active_line = tab.cursor_line.max(1);
                        for li in 0..lines {
                            let y = grect.top() + 8.0 + row_h * li as f32 + row_h * 0.5;
                            if li + 1 == active_line {
                                gp.text(Pos2::new(grect.right() - 10.0, y), Align2::RIGHT_CENTER, format!("{}", li + 1), font_mono_bold(12.0), BLUE_DARK);
                            } else {
                                gp.text(Pos2::new(grect.right() - 10.0, y), Align2::RIGHT_CENTER, format!("{}", li + 1), font_mono(12.0), TEXT_4);
                            }
                        }
                        let avail_edit_w = (view_rect.width() - gutter_w - 24.0).max(120.0);
                        let edit_w = if wrap { avail_edit_w } else { 6000.0 };
                        if ed.reset_cursor_once && want_focus && goto_line_pending.is_none() {
                            let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
                            state.store(ui.ctx(), text_id);
                            ed.reset_cursor_once = false;
                        }
                        if let Some(target_line) = goto_line_pending {
                            let total_lines = tab.content.split('\n').count().max(1);
                            let line = target_line.clamp(1, total_lines);
                            let ch_idx = crate::editor::EditorState::line_start_char_index(&tab.content, line);
                            let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(ch_idx))));
                            state.store(ui.ctx(), text_id);
                            let target_rect = Rect::from_min_size(Pos2::new(grect.right() + 12.0, grect.top() + 8.0 + row_h * (line - 1) as f32), Vec2::new(120.0, row_h));
                            ui.scroll_to_rect(target_rect, Some(Align::Center));
                            ed.reset_cursor_once = false;
                        }
                        if want_focus {
                            ui.memory_mut(|m| m.request_focus(text_id));
                        }
                        let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| -> Arc<egui::Galley> {
                            let job = crate::editor::highlight_job(text, lang, 13.5, wrap, if wrap { wrap_width } else { f32::INFINITY });
                            ui.fonts(|f| f.layout_job(job))
                        };
                        let output = egui::TextEdit::multiline(&mut tab.content)
                            .id(text_id)
                            .font(font.clone())
                            .code_editor()
                            .frame(false)
                            .margin(Margin::symmetric(12, 8))
                            .desired_width(edit_w)
                            .desired_rows(lines)
                            .lock_focus(true)
                            .layouter(&mut layouter)
                            .show(ui);
                        if output.response.changed() {
                            content_changed = true;
                        }
                        let mut final_char_idx: Option<usize> = None;
                        if let Some(cr) = output.cursor_range {
                            let char_idx = cr.primary.ccursor.index;
                            final_char_idx = Some(char_idx);
                            if content_changed {
                                // 自动缩进：回车后沿用上一行缩进，若上一行以 { 或 : 结尾再增加 4 空格
                                let after = tab.content.clone();
                                if after.len() == before_content.len() + 1 {
                                    let byte_idx = after.char_indices().nth(char_idx).map(|(i, _)| i).unwrap_or(after.len());
                                    if byte_idx > 0 && byte_idx <= after.len() && after.as_bytes()[byte_idx - 1] == b'\n' {
                                        let prev_line_start = before_content[..byte_idx - 1].rfind('\n').map(|i| i + 1).unwrap_or(0);
                                        let prev_line = &before_content[prev_line_start..byte_idx - 1];
                                        let indent: String = prev_line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                                        let trimmed = prev_line.trim_end();
                                        let extra = if trimmed.ends_with('{') || trimmed.ends_with(':') { "    " } else { "" };
                                        let insert = format!("{indent}{extra}");
                                        if !insert.is_empty() {
                                            tab.content.insert_str(byte_idx, &insert);
                                            let new_idx = char_idx + insert.chars().count();
                                            let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new_idx))));
                                            state.store(ui.ctx(), text_id);
                                            final_char_idx = Some(new_idx);
                                            ui.ctx().request_repaint();
                                        }
                                    }
                                }
                            }
                            if let Some(idx) = final_char_idx {
                                let mut line = 1usize;
                                let mut col = 1usize;
                                for (i, ch) in tab.content.chars().enumerate() {
                                    if i >= idx { break; }
                                    if ch == '\n' { line += 1; col = 1; } else { col += 1; }
                                }
                                new_cursor = Some((line, col));
                                cursor_char_idx = Some(idx);
                                if let Some((a, b)) = crate::editor::match_bracket(&tab.content, idx) {
                                    let ch = tab.content.chars().nth(a).unwrap_or(' ');
                                    let mline = tab.content.chars().take(b).filter(|c| *c == '\n').count() + 1;
                                    matched_bracket_line = Some((ch, mline));
                                }
                            }
                        }
                    });
                    ui.add_space(18.0);
                });
            if content_changed {
                tab.cursor_line = new_cursor.map(|c| c.0).unwrap_or(tab.cursor_line);
                tab.cursor_col = new_cursor.map(|c| c.1).unwrap_or(tab.cursor_col);
            } else if let Some((l, c)) = new_cursor {
                if (tab.cursor_line, tab.cursor_col) != (l, c) {
                    tab.cursor_line = l;
                    tab.cursor_col = c;
                }
            }
            // ---------- 代码补全候选（Ctrl+Space 或输入至少 2 个字符自动触发） ----------
            if let Some(cidx) = cursor_char_idx {
                let mut prefix = String::new();
                let all_chars: Vec<char> = tab.content.chars().collect();
                let upto = cidx.min(all_chars.len());
                for ch in all_chars[..upto].iter().rev() {
                    if ch.is_alphanumeric() || *ch == '_' { prefix.push(*ch); } else { break; }
                }
                prefix = prefix.chars().rev().collect();
                let ctrl_space = ui.ctx().input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Space));
                let just_typed = content_changed && ui.ctx().input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_))));
                if ctrl_space {
                    // 即使前缀为空也给出语言关键字
                    let mut items = crate::editor::completion_candidates(lang, &tab.content, if prefix.is_empty() { " " } else { &prefix });
                    if prefix.is_empty() {
                        items = crate::editor::completion_candidates(lang, "", "a").into_iter().chain(crate::editor::completion_candidates(lang, "", "s")).collect();
                        items.truncate(8);
                    }
                    ed.completion_open = !items.is_empty();
                    ed.completion_items = items;
                    ed.completion_prefix = prefix;
                    ed.completion_sel = 0;
                } else if (ed.completion_open && !prefix.is_empty() && content_changed) || (just_typed && prefix.chars().count() >= 2) {
                    let items = crate::editor::completion_candidates(lang, &tab.content, &prefix);
                    ed.completion_open = !items.is_empty();
                    ed.completion_items = items;
                    ed.completion_prefix = prefix;
                    ed.completion_sel = 0;
                } else if ed.completion_open && content_changed {
                    ed.completion_open = false;
                }
                if ed.completion_open {
                    let accept_key = ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                    let pick = ed.completion_items.get(ed.completion_sel).cloned();
                    if accept_key {
                        if let Some(word) = pick {
                            let plen = ed.completion_prefix.chars().count();
                            let start = cidx.saturating_sub(plen);
                            let mut chars: Vec<char> = tab.content.chars().collect();
                            let end = cidx.min(chars.len());
                            chars.splice(start..end, word.chars());
                            tab.content = chars.into_iter().collect();
                            let new_idx = start + word.chars().count();
                            let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new_idx))));
                            state.store(ui.ctx(), text_id);
                            ed.completion_open = false;
                            ed.focus_editor_once = true;
                            ui.ctx().request_repaint();
                        }
                    }
                }
            }
            if ed.completion_open && !ed.completion_items.is_empty() {
                let items = ed.completion_items.clone();
                let sel = ed.completion_sel;
                let prefix_len = ed.completion_prefix.chars().count();
                let base = cursor_char_idx.unwrap_or(0);
                let pop_pos = Pos2::new(editor_rect.left() + 96.0, (editor_rect.top() + 80.0 + row_h * tab.cursor_line as f32).min(editor_rect.bottom() - 200.0));
                let mut chosen: Option<String> = None;
                egui::Area::new(egui::Id::new("ed_completion_popup"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(pop_pos)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::NONE
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BLUE_TINT))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(Margin::symmetric(6, 6))
                            .show(ui, |ui| {
                                ui.set_min_width(190.0);
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (i, item) in items.iter().enumerate() {
                                    let (r, resp) = ui.allocate_exact_size(Vec2::new(190.0, 24.0), Sense::click());
                                    let rp = ui.painter_at(r);
                                    if i == sel || resp.hovered() {
                                        rp.rect_filled(r, CornerRadius::same(4), BLUE_SOFT);
                                    }
                                    rp.text(Pos2::new(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, item, font_mono(12.0), if i == sel { BLUE_DARK } else { TEXT });
                                    rp.text(Pos2::new(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, "Tab", font_regular(9.5), TEXT_4);
                                    if resp.clicked() { chosen = Some(item.clone()); }
                                }
                                ui.add_space(2.0);
                                ui.label(egui::RichText::new("Enter 采纳 · Esc 关闭 · 继续输入自动筛选").font(font_regular(9.8)).color(TEXT_4));
                            });
                    });
                if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                    ed.completion_open = false;
                }
                if let Some(word) = chosen {
                    let start = base.saturating_sub(prefix_len);
                    let mut chars: Vec<char> = tab.content.chars().collect();
                    let end = base.min(chars.len());
                    chars.splice(start..end, word.chars());
                    tab.content = chars.into_iter().collect();
                    let new_idx = start + word.chars().count();
                    let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new_idx))));
                    state.store(ui.ctx(), text_id);
                    ed.completion_open = false;
                    ed.focus_editor_once = true;
                    ui.ctx().request_repaint();
                }
            }
            ed.cursor_line = tab.cursor_line;
            ed.cursor_col = tab.cursor_col;
            let modified = tab.modified();
            let tab_remote = tab.remote.clone();
            let path_display = if let Some(r) = &tab_remote {
                format!("{}  ·  {}", r.path, r.host_label)
            } else {
                tab.path.to_string_lossy().to_string()
            };
            let name_display = tab.name.clone();
            let line_col = format!("行 {}，列 {}", tab.cursor_line, tab.cursor_col);
            let lang_label = lang.label();
            let saving = tab.saving;
            ed.tabs.insert(pos, tab);

            sp.text(Pos2::new(status_rect.left() + 12.0, status_rect.center().y), Align2::LEFT_CENTER, &line_col, font_mono(10.6), TEXT_2);
            sp.text(Pos2::new(status_rect.left() + 100.0, status_rect.center().y), Align2::LEFT_CENTER, "UTF-8  ·  LF", font_regular(10.6), TEXT_3);
            sp.text(Pos2::new(status_rect.left() + 204.0, status_rect.center().y), Align2::LEFT_CENTER, lang_label, font_regular(10.6), TEXT_3);
            if saving {
                sp.text(Pos2::new(status_rect.left() + 300.0, status_rect.center().y), Align2::LEFT_CENTER, "正在保存到远端…", font_medium(10.6), BLUE_DARK);
            } else if modified {
                sp.text(Pos2::new(status_rect.left() + 300.0, status_rect.center().y), Align2::LEFT_CENTER, "● 未保存", font_medium(10.6), BLUE_DARK);
            } else if tab_remote.is_some() {
                sp.text(Pos2::new(status_rect.left() + 300.0, status_rect.center().y), Align2::LEFT_CENTER, "已同步到远端", font_regular(10.6), TEXT_4);
            } else {
                sp.text(Pos2::new(status_rect.left() + 300.0, status_rect.center().y), Align2::LEFT_CENTER, "已保存", font_regular(10.6), TEXT_4);
            }
            if let Some((bch, bline)) = matched_bracket_line {
                sp.text(Pos2::new(status_rect.left() + 404.0, status_rect.center().y), Align2::LEFT_CENTER, format!("括号匹配 {bch} → 第 {bline} 行"), font_mono(10.2), BLUE_DARK);
            }
            let tail_budget = status_rect.width() - 148.0 - 520.0 - 10.0;
            if tail_budget >= 130.0 {
                let tail = crate::shell::truncate_text(ui, &format!("{name_display}  ·  {path_display}"), font_mono(10.0), tail_budget);
                sp.text(Pos2::new(status_rect.right() - 148.0, status_rect.center().y), Align2::RIGHT_CENTER, tail, font_mono(10.0), TEXT_4);
            }
            let wrap_r = Rect::from_min_size(Pos2::new(status_rect.right() - 138.0, status_rect.center().y - 10.0), Vec2::new(126.0, 20.0));
            let wrap_resp = ui.interact(wrap_r, ui.id().with("ed_toggle_wrap"), Sense::click());
            if wrap_resp.hovered() {
                sp.rect_filled(wrap_r, CornerRadius::same(4), BG_MUTED_2);
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            sp.text(wrap_r.center(), Align2::CENTER_CENTER, format!("自动换行：{}", if wrap { "开" } else { "关" }), font_medium(10.5), if wrap { BLUE_DARK } else { TEXT_3 });
            if wrap_resp.clicked() {
                ed.word_wrap = !ed.word_wrap;
            }
        }

        // 远端读取 / 保存遮罩
        if let Some(opening) = ed.remote_opening.clone() {
            let op = ui.painter_at(editor_rect);
            op.rect_filled(editor_rect, CornerRadius::same(0), alpha(BG_CARD, 244));
            let c = editor_rect.center();
            widgets::paint_spinner(&op, Pos2::new(c.x, c.y - 18.0), 19.0, 3.3, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
            op.text(Pos2::new(c.x, c.y + 22.0), Align2::CENTER_CENTER, "正在从远端读取文件…", font_medium(13.5), TEXT_2);
            let sub = crate::shell::truncate_text(ui, &opening, font_mono(11.0), main_w - 60.0);
            op.text(Pos2::new(c.x, c.y + 44.0), Align2::CENTER_CENTER, sub, font_mono(11.0), TEXT_3);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        } else if saving_now && !ed.tabs.is_empty() {
            let pill_w = 204.0;
            let pr = Rect::from_min_size(Pos2::new(editor_rect.right() - pill_w - 14.0, editor_rect.top() + 12.0), Vec2::new(pill_w, 30.0));
            let sp2 = ui.painter_at(editor_rect);
            sp2.rect(pr, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BLUE_TINT), StrokeKind::Inside);
            widgets::paint_spinner(&sp2, Pos2::new(pr.left() + 18.0, pr.center().y), 5.5, 1.8, BLUE, alpha(BLUE, 40), ui.input(|i| i.time));
            sp2.text(Pos2::new(pr.left() + 32.0, pr.center().y), Align2::LEFT_CENTER, "正在保存到远端…", font_medium(11.2), BLUE_DARK);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        }
    });

    // ---------- 跳转到行弹窗（Ctrl+G） ----------
    if ed.goto_open && has_tab {
        let ctx = ui.ctx().clone();
        let scr = ctx.screen_rect();
        let mut do_close = false;
        let mut do_goto: Option<usize> = None;
        egui::Area::new(egui::Id::new("ed_goto_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(scr.center().x - 170.0, 150.0))
            .show(&ctx, |ui| {
                egui::Frame::NONE
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BLUE_TINT))
                    .corner_radius(CornerRadius::same(8))
                    .shadow(egui::Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(36) })
                    .inner_margin(Margin::symmetric(14, 12))
                    .show(ui, |ui| {
                        ui.set_width(320.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("跳转到行").font(font_medium(12.5)).color(TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::icon_btn(ui, ph::X, Some("关闭")).clicked() { do_close = true; }
                            });
                        });
                        ui.add_space(6.0);
                        let resp = widgets::input(ui, "ed_goto_query", &mut ed.goto_query, "输入行号，例如 120", 300.0, 34.0, Some(ph::LIST_NUMBERS));
                        if ed.focus_goto_once {
                            let id = ui.make_persistent_id(("nimbus_input", "ed_goto_query"));
                            ui.memory_mut(|m| m.request_focus(id));
                            ed.focus_goto_once = false;
                        }
                        let enter = (resp.has_focus() || resp.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                        if esc { do_close = true; }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let can_go = ed.goto_query.trim().parse::<usize>().ok().filter(|n| *n >= 1).is_some();
                            if widgets::btn(ui, "跳转", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Sm, can_go).clicked() || (enter && can_go) {
                                do_goto = ed.goto_query.trim().parse::<usize>().ok();
                            }
                            widgets::text(ui, "范围 1 到文件总行数，Enter 确认", 10.8, TEXT_4);
                        });
                    });
            });
        if let Some(line) = do_goto {
            ed.pending_goto_line = Some(line);
            ed.goto_open = false;
            ed.focus_editor_once = true;
            ed.reset_cursor_once = false;
            let _ = line;
        } else if do_close {
            ed.goto_open = false;
        }
    }

    // ---------- 项目内搜索与替换（Ctrl+Shift+F） ----------
    if ed.project_search_open {
        let ctx = ui.ctx().clone();
        let mut open_flag = true;
        let mut do_search = false;
        let mut do_replace = false;
        let mut jump_to: Option<(PathBuf, usize)> = None;
        egui::Window::new("项目内搜索与替换")
            .id(egui::Id::new("ed_project_search_win"))
            .open(&mut open_flag)
            .default_pos(Pos2::new(240.0, 140.0))
            .default_size(Vec2::new(560.0, 400.0))
            .collapsible(false)
            .resizable(true)
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    let r1 = widgets::input(ui, "proj_search_q", &mut ed.project_search_query, "搜索内容（不区分大小写）", 190.0, 32.0, Some(ph::MAGNIFYING_GLASS));
                    widgets::input(ui, "proj_replace_q", &mut ed.project_replace_query, "替换为", 150.0, 32.0, Some(ph::ARROW_RIGHT));
                    if widgets::btn(ui, "搜索", Some(ph::MAGNIFYING_GLASS), BtnKind::Primary, BtnSize::Sm, !ed.project_search_query.trim().is_empty()).clicked() || (r1.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                        do_search = true;
                    }
                    if widgets::btn(ui, "全部替换", None, BtnKind::Secondary, BtnSize::Sm, !ed.project_search_query.trim().is_empty()).clicked() {
                        do_replace = true;
                    }
                });
                ui.add_space(4.0);
                if let Some(info) = &ed.project_search_info {
                    widgets::text(ui, info, 11.2, TEXT_3);
                } else {
                    widgets::text(ui, "在当前本地工作区中递归搜索，结果最多显示 300 条；点击结果可跳转定位。", 11.2, TEXT_4);
                }
                ui.separator();
                if ed.project_search_results.is_empty() {
                    let c = ui.available_rect_before_wrap().center();
                    ui.painter().text(c, Align2::CENTER_CENTER, "暂无搜索结果", font_regular(12.0), TEXT_4);
                } else {
                    egui::ScrollArea::vertical().id_salt("proj_search_results").auto_shrink([false, false]).show(ui, |ui| {
                        for m in ed.project_search_results.clone() {
                            let name = m.path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            let full = m.path.to_string_lossy().to_string();
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
                            let rp = ui.painter_at(r);
                            if resp.hovered() { rp.rect_filled(r, CornerRadius::same(4), BG_MUTED); }
                            rp.text(Pos2::new(r.left() + 6.0, r.top() + 12.0), Align2::LEFT_CENTER, format!("{name}:{}", m.line), font_medium(11.8), BLUE_DARK);
                            rp.text(Pos2::new(r.left() + 6.0, r.top() + 28.0), Align2::LEFT_CENTER, crate::shell::truncate_text(ui, &m.text, font_mono(11.0), (r.width() - 210.0).max(100.0)), font_mono(11.0), TEXT_2);
                            rp.text(Pos2::new(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, crate::shell::truncate_text(ui, &full, font_regular(10.2), 170.0), font_regular(10.2), TEXT_4);
                            if resp.clicked() { jump_to = Some((m.path.clone(), m.line)); }
                        }
                    });
                }
            });
        if !open_flag { ed.project_search_open = false; ed.completion_open = false; }
        if do_search {
            let (results, info) = crate::editor::project_search_files(&ed.current_dir, &ed.project_search_query);
            ed.project_search_results = results;
            ed.project_search_info = Some(info);
        }
        if do_replace {
            let q = ed.project_search_query.trim().to_string();
            let rep = ed.project_replace_query.clone();
            let (files, total) = crate::editor::project_replace_files(&ed.current_dir, &q, &rep);
            for tab in &mut ed.tabs {
                if tab.remote.is_none() && !tab.path.as_os_str().is_empty() {
                    if let Ok(new_content) = std::fs::read_to_string(&tab.path) {
                        if new_content != tab.content {
                            tab.content = new_content.clone();
                            tab.saved = new_content;
                        }
                    }
                }
            }
            let (results, info) = crate::editor::project_search_files(&ed.current_dir, &q);
            ed.project_search_results = results;
            ed.project_search_info = Some(format!("{info}（已替换 {total} 处，涉及 {files} 个文件）"));
            events.push(EditorEvent::Toast(NoticeKind::Success, format!("项目内替换完成：{total} 处 / {files} 个文件")));
        }
        if let Some((path, line)) = jump_to {
            if let Err(e) = ed.open_file(&path) {
                events.push(EditorEvent::Toast(NoticeKind::Error, e));
            } else {
                ed.pending_goto_line = Some(line);
                ed.focus_editor_once = true;
                ed.reset_cursor_once = false;
            }
        }
    }

    if !remote_scope {
        if need_refresh {
            ed.refresh_tree();
        }
        if go_up {
            if let Some(parent) = ed.current_dir.parent() {
                let p = parent.to_path_buf();
                if let Err(e) = ed.set_dir(&p) {
                    events.push(EditorEvent::Toast(NoticeKind::Error, e));
                }
            }
        }
        if let Some(p) = open_path {
            if p.is_dir() {
                if let Err(e) = ed.set_dir(&p) {
                    events.push(EditorEvent::Toast(NoticeKind::Error, e));
                }
            } else if let Err(e) = ed.open_file(&p) {
                events.push(EditorEvent::Toast(NoticeKind::Error, e));
            }
        }
    }
    if toggle_hidden {
        ed.show_hidden = !ed.show_hidden;
        if !remote_scope {
            ed.refresh_tree();
        }
    }
    if let Some(id) = tab_click {
        ed.active_tab = Some(id);
        ed.focus_editor_once = true;
    }
    if let Some(id) = tab_close {
        events.push(EditorEvent::CloseTab(id));
    }
    if find_toggle {
        ed.find_open = !ed.find_open;
        if ed.find_open {
            ed.focus_find_once = true;
        }
    }
    events
}

impl App {
    pub fn page_editor(&mut self, ui: &mut Ui) {
        self.sync_editor_remote();
        let remote_hosts: Vec<RemoteHostOption> = self
            .sessions
            .iter()
            .filter(|s| s.kind == crate::app::SessionKind::Ssh && s.status == crate::app::SessionStatus::Connected)
            .map(|s| RemoteHostOption {
                id: s.id,
                name: s.host_name.clone(),
                endpoint: s.endpoint(),
                ready: s.sftp_available,
            })
            .collect();
        let events = render_editor_page(&mut self.editor, ui, &remote_hosts);
        for ev in events {
            match ev {
                EditorEvent::Dialog(mode, path) => {
                    self.modal = Some(Modal::EditorPath { mode, path, error: None });
                }
                EditorEvent::Save => self.save_active_editor_tab(),
                EditorEvent::CloseTab(id) => {
                    let info = self.editor.tabs.iter().find(|t| t.id == id).map(|t| (t.name.clone(), t.modified()));
                    match info {
                        Some((name, true)) => {
                            let remote_note = if self.editor.tabs.iter().find(|t| t.id == id).and_then(|t| t.remote.as_ref()).is_some() {
                                "（远端文件尚未保存回服务器）"
                            } else {
                                ""
                            };
                            self.modal = Some(Modal::Confirm {
                                title: "关闭未保存的文件".into(),
                                message: format!("「{name}」有尚未保存的更改{remote_note}。\n\n关闭后这些更改将丢失，确定继续吗？"),
                                confirm_label: "放弃更改并关闭".into(),
                                danger: true,
                                action: ConfirmAction::EditorCloseTab(id),
                            });
                        }
                        Some((_, false)) => self.editor.close_tab(id),
                        None => {}
                    }
                }
                EditorEvent::Reveal(path) => self.reveal_in_file_manager(&path),
                EditorEvent::WorkspaceChanged(path) => {
                    self.data.settings.editor_workspace = path;
                    self.save();
                }
                EditorEvent::Toast(kind, msg) => self.toast(kind, msg),
                EditorEvent::SwitchScope(scope) => {
                    if self.editor.scope != scope {
                        self.editor.scope = scope;
                        match scope {
                            EditorScope::Remote => {
                                self.editor.remote_need_load = true;
                                self.editor.remote_error = None;
                                self.sync_editor_remote();
                            }
                            EditorScope::Local => {
                                self.editor.refresh_tree();
                            }
                        }
                    }
                }
                EditorEvent::SelectRemoteHost(id) => {
                    if self.editor.remote_session != Some(id) || self.editor.remote_path != "~" {
                        self.editor.remote_session = Some(id);
                        self.editor.remote_path = "~".into();
                        self.editor.remote_entries.clear();
                        self.editor.remote_loaded = false;
                        self.editor.remote_error = None;
                        self.editor.remote_loading = false;
                        self.editor.remote_need_load = true;
                        self.editor.remote_opening = None;
                        self.editor.pending_open = None;
                        self.sync_editor_remote();
                    }
                }
                EditorEvent::OpenHosts => self.navigate(Page::Hosts),
                EditorEvent::RemoteListCurrent => {
                    self.editor.remote_need_load = false;
                    let path = self.editor.remote_path.clone();
                    self.editor_remote_list(path);
                }
                EditorEvent::RemoteEnterDir(path) => {
                    self.editor.remote_need_load = false;
                    self.editor_remote_list(path);
                }
                EditorEvent::RemoteUp => {
                    let parent = ssh::parent_of_remote(&self.editor.remote_path);
                    if parent != self.editor.remote_path {
                        self.editor.remote_need_load = false;
                        self.editor_remote_list(parent);
                    }
                }
                EditorEvent::RemoteGoto => {
                    let path = if self.editor.remote_path.is_empty() { "~".to_string() } else { self.editor.remote_path.clone() };
                    self.modal = Some(Modal::RemoteGoto { path, error: None });
                }
                EditorEvent::RemoteNewFile => {
                    if self.editor.remote_session.is_none() {
                        self.toast(NoticeKind::Info, "请先选择已连接的 SSH 主机");
                    } else {
                        let dir = if self.editor.remote_path.is_empty() { "~".to_string() } else { self.editor.remote_path.clone() };
                        self.modal = Some(Modal::RemoteNewFile { dir, name: String::new(), error: None });
                    }
                }
                EditorEvent::RemoteOpenFile { session_id, path } => {
                    self.editor_remote_open(session_id, path);
                }
            }
        }
    }

    /// 确保远程模式选中的会话有效；首次就绪时自动加载远端目录。
    pub fn sync_editor_remote(&mut self) {
        if self.editor.scope != EditorScope::Remote {
            return;
        }
        let connected: Vec<(u64, bool)> = self
            .sessions
            .iter()
            .filter(|s| s.is_ssh() && s.is_connected())
            .map(|s| (s.id, s.sftp_available))
            .collect();
        if connected.is_empty() {
            self.editor.remote_session = None;
            self.editor.remote_loading = false;
            self.editor.remote_loaded = false;
            self.editor.remote_need_load = false;
            return;
        }
        let cur_valid = self.editor.remote_session.map(|id| connected.iter().any(|(sid, _)| *sid == id)).unwrap_or(false);
        if !cur_valid {
            let pick = self
                .active_connected_ssh()
                .filter(|id| connected.iter().any(|(sid, _)| sid == id))
                .unwrap_or(connected[0].0);
            self.editor.remote_session = Some(pick);
            self.editor.remote_path = "~".into();
            self.editor.remote_entries.clear();
            self.editor.remote_loaded = false;
            self.editor.remote_loading = false;
            self.editor.remote_error = None;
            self.editor.remote_need_load = true;
            self.editor.remote_opening = None;
            self.editor.pending_open = None;
        }
        let Some(id) = self.editor.remote_session else { return };
        let ready = connected.iter().find(|(sid, _)| *sid == id).map(|(_, r)| *r).unwrap_or(false);
        if !ready {
            return;
        }
        if self.editor.remote_need_load && !self.editor.remote_loading {
            self.editor.remote_need_load = false;
            let path = self.editor.remote_path.clone();
            self.editor_remote_list(path);
        }
    }

    pub fn editor_remote_list(&mut self, path: String) {
        let Some(sid) = self.editor.remote_session else { return };
        self.editor.next_remote_req += 1;
        let req = self.editor.next_remote_req;
        self.editor.remote_req = req;
        self.editor.remote_loading = true;
        self.editor.remote_error = None;
        if !self.sftp_send(sid, SftpCmd::ListRemote { request_id: req, path }) {
            self.editor.remote_loading = false;
            self.editor.remote_error = Some("SFTP 通道尚未就绪，请稍后重试".into());
        }
    }

    pub fn editor_remote_open(&mut self, session_id: u64, path: String) {
        if let Some(id) = self.editor.has_remote_tab(session_id, &path) {
            self.editor.active_tab = Some(id);
            self.editor.focus_editor_once = true;
            return;
        }
        if self.editor.pending_open.is_some() {
            return;
        }
        if !self.sessions.iter().any(|s| s.id == session_id && s.is_ssh() && s.is_connected() && s.sftp_available) {
            self.toast(NoticeKind::Error, "SSH 会话已断开或 SFTP 通道不可用");
            return;
        }
        self.editor.next_remote_req += 1;
        let req = self.editor.next_remote_req;
        self.editor.remote_opening = Some(path.clone());
        self.editor.pending_open = Some(PendingRemoteOpen { request_id: req, session_id, path: path.clone() });
        if !self.sftp_send(session_id, SftpCmd::ReadTextFile { request_id: req, path }) {
            self.editor.remote_opening = None;
            self.editor.pending_open = None;
            self.toast(NoticeKind::Error, "SFTP 通道尚未就绪，无法打开远端文件");
        }
    }

    pub fn handle_remote_dir_listing(
        &mut self,
        request_id: u64,
        session_id: u64,
        path: String,
        entries: Vec<RemoteEntry>,
        error: Option<String>,
    ) {
        if self.editor.scope != EditorScope::Remote
            || self.editor.remote_session != Some(session_id)
            || self.editor.remote_req != request_id
        {
            return;
        }
        self.editor.remote_loading = false;
        self.editor.remote_loaded = true;
        if let Some(err) = error {
            self.editor.remote_error = Some(err);
        } else {
            self.editor.remote_error = None;
            self.editor.remote_path = path;
            self.editor.remote_entries = entries;
        }
    }

    pub fn handle_remote_file_loaded(
        &mut self,
        request_id: u64,
        session_id: u64,
        path: String,
        content: Option<String>,
        error: Option<String>,
    ) {
        let Some(pending) = self.editor.pending_open.clone() else { return };
        if pending.request_id != request_id || pending.session_id != session_id {
            return;
        }
        self.editor.pending_open = None;
        self.editor.remote_opening = None;
        if let Some(err) = error {
            self.toast(NoticeKind::Error, format!("打开远端文件失败：{err}"));
            return;
        }
        let Some(content) = content else {
            self.toast(NoticeKind::Error, "远端文件内容为空，无法打开");
            return;
        };
        if let Some(id) = self.editor.has_remote_tab(session_id, &path) {
            self.editor.active_tab = Some(id);
            self.editor.focus_editor_once = true;
            return;
        }
        let host_label = self
            .sessions
            .iter()
            .find(|s| s.id == session_id)
            .map(|s| format!("{} · {}", s.host_name, s.endpoint()))
            .unwrap_or_else(|| format!("SSH #{session_id}"));
        let name = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("file").to_string();
        self.editor.open_remote_tab(session_id, host_label.clone(), path.clone(), content);
        self.add_activity("editor", "打开远端文件", &format!("{host_label} · {path}"));
        self.toast(NoticeKind::Info, format!("已从远端打开 {name}"));
    }

    pub fn handle_remote_file_saved(
        &mut self,
        request_id: u64,
        session_id: u64,
        path: String,
        created: bool,
        error: Option<String>,
    ) {
        if created {
            if let Some(err) = error {
                self.toast(NoticeKind::Error, format!("创建远端文件失败：{err}"));
                return;
            }
            if self.editor.remote_session == Some(session_id) && self.editor.scope == EditorScope::Remote {
                self.editor.remote_need_load = false;
                let cur = self.editor.remote_path.clone();
                self.editor_remote_list(cur);
            }
            self.add_activity("editor", "新建远端文件", &path);
            self.editor_remote_open(session_id, path);
            return;
        }
        let pos = self.editor.tabs.iter().position(|t| t.save_req == Some(request_id));
        if let Some(pos) = pos {
            let (display, activity_path) = {
                let tab = &mut self.editor.tabs[pos];
                tab.saving = false;
                tab.save_req = None;
                if error.is_some() {
                    tab.save_snapshot = None;
                    (tab.name.clone(), path.clone())
                } else {
                    if let Some(snap) = tab.save_snapshot.take() {
                        tab.saved = snap;
                    }
                    (tab.name.clone(), path.clone())
                }
            };
            if let Some(err) = error {
                self.toast(NoticeKind::Error, format!("保存远端文件失败：{err}"));
            } else {
                self.toast(NoticeKind::Success, format!("已保存到远端：{display}"));
                self.add_activity("editor", "保存远端文件", &activity_path);
            }
        } else if let Some(err) = error {
            self.toast(NoticeKind::Error, format!("保存远端文件失败：{err}"));
        }
    }

    pub fn save_active_editor_tab(&mut self) {
        let Some(tab_id) = self.editor.active_tab else { return };
        let Some((remote, content, saving)) = self
            .editor
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| (t.remote.clone(), t.content.clone(), t.saving))
        else {
            return;
        };
        if let Some(remote) = remote {
            if saving {
                return;
            }
            self.editor.next_remote_req += 1;
            let req = self.editor.next_remote_req;
            let path = remote.path.clone();
            let ok = self.sftp_send(
                remote.session_id,
                SftpCmd::WriteTextFile { request_id: req, path: path.clone(), content: content.clone(), create: false },
            );
            if ok {
                if let Some(tab) = self.editor.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.saving = true;
                    tab.save_req = Some(req);
                    tab.save_snapshot = Some(content);
                }
            } else {
                self.toast(NoticeKind::Error, "SSH 会话已断开或 SFTP 通道不可用，无法保存到远端");
            }
            return;
        }
        match self.editor.save_active() {
            Ok(path) => {
                let disp = path.to_string_lossy().to_string();
                self.add_activity("editor", "保存文件", &disp);
                self.save();
                self.editor.refresh_tree();
                self.toast(NoticeKind::Success, format!("已保存：{disp}"));
            }
            Err(e) => self.toast(NoticeKind::Error, e),
        }
    }

    /// 在系统文件管理器中打开路径所在位置；文件会在资源管理器中选中。
    pub fn reveal_in_file_manager(&mut self, path: &std::path::Path) {
        let path = path.to_path_buf();
        let target_dir = if path.is_dir() {
            path.clone()
        } else {
            path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| path.clone())
        };
        let disp = target_dir.to_string_lossy().to_string();
        #[cfg(target_os = "windows")]
        let spawned = if path.is_file() {
            std::process::Command::new("explorer").arg(format!("/select,{}", path.to_string_lossy())).spawn()
        } else {
            std::process::Command::new("explorer").arg(&target_dir).spawn()
        };
        #[cfg(target_os = "macos")]
        let spawned = if path.is_file() {
            std::process::Command::new("open").arg("-R").arg(&path).spawn()
        } else {
            std::process::Command::new("open").arg(&target_dir).spawn()
        };
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        let spawned = std::process::Command::new("xdg-open").arg(&target_dir).spawn();
        match spawned {
            Ok(_) => self.toast(NoticeKind::Info, format!("已打开所在位置：{disp}")),
            Err(e) => self.toast(NoticeKind::Error, format!("无法打开文件管理器：{e}（位置：{disp}）")),
        }
    }
}
/// 文件管理页右侧内嵌的远端编辑器面板：只展示属于指定 SSH 会话的远端标签。
/// 返回（编辑器事件，是否点击了“传输队列”按钮）。
pub fn render_remote_editor_pane(
    ed: &mut EditorState,
    ui: &mut Ui,
    width: f32,
    height: f32,
    session_id: u64,
    host_label: &str,
) -> (Vec<EditorEvent>, bool) {
    let mut events: Vec<EditorEvent> = Vec::new();
    let mut toggle_queue = false;

    let visible_ids: Vec<u64> = ed
        .tabs
        .iter()
        .filter(|t| t.remote.as_ref().map(|r| r.session_id == session_id).unwrap_or(false))
        .map(|t| t.id)
        .collect();
    if !visible_ids.is_empty() && !ed.active_tab.map(|id| visible_ids.contains(&id)).unwrap_or(false) {
        ed.active_tab = Some(visible_ids[0]);
    }
    let active_visible = ed.active_tab.filter(|id| visible_ids.contains(id));
    let has_tab = active_visible.is_some();
    let active_saving = active_visible
        .and_then(|id| ed.tabs.iter().find(|t| t.id == id))
        .map(|t| t.saving)
        .unwrap_or(false);

    let (card, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter_at(card);
    p.rect(card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);

    let tab_h = 40.0;
    let tabbar = Rect::from_min_size(card.min, Vec2::new(width, tab_h));
    p.rect_filled(tabbar, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, BG_MUTED);
    p.line_segment(
        [Pos2::new(tabbar.left(), tabbar.bottom() - 0.5), Pos2::new(tabbar.right(), tabbar.bottom() - 0.5)],
        Stroke::new(1.0_f32, BORDER),
    );

    // 右上角：保存 / 传输队列 / 查找
    let save_rect = Rect::from_min_size(Pos2::new(tabbar.right() - 10.0 - 62.0, tabbar.center().y - 13.0), Vec2::new(62.0, 26.0));
    let queue_rect = Rect::from_min_size(Pos2::new(save_rect.left() - 6.0 - 92.0, tabbar.center().y - 13.0), Vec2::new(92.0, 26.0));
    let find_rect = Rect::from_min_size(Pos2::new(queue_rect.left() - 6.0 - 26.0, tabbar.center().y - 13.0), Vec2::new(26.0, 26.0));
    let save_resp = ui.interact(save_rect, ui.id().with("sf_ed_save"), Sense::click());
    let queue_resp = ui.interact(queue_rect, ui.id().with("sf_ed_queue"), Sense::click());
    let find_resp = ui.interact(find_rect, ui.id().with("sf_ed_find"), Sense::click());
    let save_enabled = has_tab && !active_saving;
    if save_resp.hovered() && save_enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let s_ht = if save_enabled { ui.ctx().animate_bool_with_time(save_resp.id.with("sf_save_hover"), save_resp.hovered(), 0.10) } else { 0.0 };
    let (s_bg, s_fg) = if !save_enabled {
        (BG_MUTED_2, alpha(TEXT_4, 140))
    } else {
        (widgets::lerp_color(BLUE, BLUE_DARK, s_ht), Color32::WHITE)
    };
    p.rect_filled(save_rect, CornerRadius::same(4), s_bg);
    p.text(Pos2::new(save_rect.left() + 11.0, save_rect.center().y), Align2::CENTER_CENTER, ph::FLOPPY_DISK, font_regular(13.0), s_fg);
    p.text(Pos2::new(save_rect.left() + 22.0, save_rect.center().y), Align2::LEFT_CENTER, "保存", font_medium(11.5), s_fg);
    if save_enabled {
        widgets::tip(&save_resp, "保存并写回远端（Ctrl+S）");
    }
    if save_resp.clicked() && save_enabled {
        events.push(EditorEvent::Save);
    }

    if queue_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        p.rect_filled(queue_rect, CornerRadius::same(4), BG_MUTED_2);
    }
    let q_color = if queue_resp.hovered() { TEXT } else { TEXT_2 };
    p.text(Pos2::new(queue_rect.left() + 10.0, queue_rect.center().y), Align2::CENTER_CENTER, ph::CLOUD_ARROW_DOWN, font_regular(13.5), q_color);
    p.text(Pos2::new(queue_rect.left() + 23.0, queue_rect.center().y), Align2::LEFT_CENTER, "传输队列", font_regular(11.2), q_color);
    widgets::tip(&queue_resp, "切换到传输队列");
    if queue_resp.clicked() {
        toggle_queue = true;
    }

    if find_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        widgets::tip(&find_resp, "查找与替换（Ctrl+F）");
    }
    if ed.find_open || find_resp.hovered() {
        p.rect_filled(find_rect, CornerRadius::same(4), if ed.find_open { BLUE_SOFT } else { BG_MUTED_2 });
    }
    p.text(
        find_rect.center(),
        Align2::CENTER_CENTER,
        ph::MAGNIFYING_GLASS,
        font_regular(14.5),
        if ed.find_open { BLUE_DARK } else if find_resp.hovered() { TEXT } else { TEXT_3 },
    );
    if find_resp.clicked() && has_tab {
        ed.find_open = !ed.find_open;
        if ed.find_open {
            ed.focus_find_once = true;
        }
    }

    // 标签栏（仅显示当前 SFTP 会话的远端标签）
    let tabs_area = Rect::from_min_max(tabbar.min, Pos2::new((find_rect.left() - 6.0).max(tabbar.left() + 120.0), tabbar.bottom()));
    if visible_ids.is_empty() {
        p.text(Pos2::new(tabs_area.left() + 14.0, tabbar.center().y), Align2::LEFT_CENTER, "还没有打开文件", font_regular(11.5), TEXT_4);
    } else {
        let tabs_snapshot: Vec<(u64, String, bool, bool)> = ed
            .tabs
            .iter()
            .filter(|t| visible_ids.contains(&t.id))
            .map(|t| (t.id, t.name.clone(), t.modified(), ed.active_tab == Some(t.id)))
            .collect();
        let mut tui = ui.new_child(
            UiBuilder::new()
                .id_salt("sf_ed_tab_strip")
                .max_rect(tabs_area)
                .layout(Layout::left_to_right(Align::Center)),
        );
        tui.set_clip_rect(tabs_area);
        let mut tab_click: Option<u64> = None;
        let mut tab_close: Option<u64> = None;
        egui::ScrollArea::horizontal()
            .id_salt("sf_ed_tab_scroll")
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut tui, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (id, name, modified, active) in &tabs_snapshot {
                    let name_w = ui.fonts(|f| f.layout_no_wrap(name.clone(), font_regular(12.0), TEXT).size().x);
                    let tw = (name_w + 56.0).clamp(104.0, 180.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(tw, tab_h), Sense::click());
                    let rp = ui.painter_at(r);
                    if *active {
                        rp.rect_filled(r, CornerRadius::same(0), BG_CARD);
                        rp.rect_filled(Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 2.0), Vec2::new(r.width(), 2.0)), CornerRadius::same(0), BLUE);
                    } else if resp.hovered() {
                        rp.rect_filled(r, CornerRadius::same(0), alpha(BG_MUTED_2, 160));
                    }
                    rp.line_segment([Pos2::new(r.right() - 0.5, r.top() + 8.0), Pos2::new(r.right() - 0.5, r.bottom() - 8.0)], Stroke::new(1.0_f32, BORDER));
                    rp.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::CENTER_CENTER, ph::HARD_DRIVES, font_regular(13.0), if *active { BLUE_DARK } else { BLUE });
                    let nm = crate::shell::truncate_text(ui, name, font_regular(12.0), tw - 54.0);
                    rp.text(Pos2::new(r.left() + 25.0, r.center().y), Align2::LEFT_CENTER, nm, font_regular(12.0), if *active { TEXT } else { TEXT_2 });
                    let close_r = Rect::from_center_size(Pos2::new(r.right() - 15.0, r.center().y), Vec2::splat(20.0));
                    let close_resp = ui.interact(close_r, ui.id().with(("sf_ed_tab_close", *id)), Sense::click());
                    if close_resp.hovered() {
                        rp.rect_filled(close_r, CornerRadius::same(4), BG_MUTED_2);
                    }
                    if *modified && !close_resp.hovered() {
                        rp.circle_filled(close_r.center(), 3.2, BLUE);
                    } else {
                        rp.text(close_r.center(), Align2::CENTER_CENTER, ph::X, font_regular(11.0), if close_resp.hovered() { TEXT } else { TEXT_4 });
                    }
                    if close_resp.clicked() {
                        tab_close = Some(*id);
                    } else if resp.clicked() {
                        tab_click = Some(*id);
                    }
                }
            });
        if let Some(id) = tab_click {
            ed.active_tab = Some(id);
            ed.focus_editor_once = true;
        }
        if let Some(id) = tab_close {
            events.push(EditorEvent::CloseTab(id));
        }
    }

    let mut content_top = tabbar.bottom();
    if ed.find_open && has_tab {
        let fh = 42.0;
        let frect = Rect::from_min_size(Pos2::new(card.left(), content_top), Vec2::new(width, fh));
        p.rect_filled(frect, CornerRadius::same(0), BG_MUTED);
        p.line_segment(
            [Pos2::new(frect.left(), frect.bottom() - 0.5), Pos2::new(frect.right(), frect.bottom() - 0.5)],
            Stroke::new(1.0_f32, BORDER),
        );
        let mut fui = ui.new_child(
            UiBuilder::new()
                .id_salt("sf_ed_find_bar")
                .max_rect(frect.shrink2(Vec2::new(8.0, 5.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        fui.set_clip_rect(frect);
        fui.spacing_mut().item_spacing.x = 5.0;
        let fw = ((width - 16.0 - 150.0 - 24.0) * 0.5).clamp(70.0, 150.0);
        widgets::input(&mut fui, "sf_ed_find_query", &mut ed.find_query, "查找内容", fw, 30.0, Some(ph::MAGNIFYING_GLASS));
        if ed.focus_find_once {
            let id = fui.make_persistent_id(("nimbus_input", "sf_ed_find_query"));
            fui.memory_mut(|m| m.request_focus(id));
            ed.focus_find_once = false;
        }
        widgets::input(&mut fui, "sf_ed_replace_query", &mut ed.replace_query, "替换为", fw - 18.0, 30.0, Some(ph::ARROW_RIGHT));
        let matches = ed.count_matches();
        let label = if ed.find_query.is_empty() { "输入关键字".to_string() } else { format!("{matches} 处") };
        widgets::text(&mut fui, &label, 10.8, if matches > 0 { BLUE_DARK } else { TEXT_4 });
        if widgets::btn(&mut fui, "替换", None, BtnKind::Secondary, BtnSize::Sm, !ed.find_query.is_empty() && matches > 0).clicked() {
            let n = ed.replace_all();
            events.push(EditorEvent::Toast(NoticeKind::Success, format!("已替换 {n} 处匹配，按 Ctrl+S 保存到远端")));
        }
        fui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_btn(ui, ph::X, Some("关闭查找栏")).clicked() {
                ed.find_open = false;
            }
        });
        content_top = frect.bottom();
    }

    let status_h = 28.0;
    let status_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, card.bottom() - status_h), Pos2::new(card.right() - 1.0, card.bottom() - 1.0));
    let editor_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, content_top), Pos2::new(card.right() - 1.0, status_rect.top()));
    let sp = ui.painter_at(status_rect);
    sp.rect_filled(status_rect, CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 }, BG_MUTED);
    sp.line_segment(
        [Pos2::new(status_rect.left(), status_rect.top() + 0.5), Pos2::new(status_rect.right(), status_rect.top() + 0.5)],
        Stroke::new(1.0_f32, BORDER),
    );

    if let Some(pos) = ed.tabs.iter().position(|t| Some(t.id) == active_visible) {
        let mut tab = ed.tabs.remove(pos);
        let lang = tab.language;
        let wrap = ed.word_wrap;
        let lines = tab.content.split('\n').count().max(1);
        let font = FontId::monospace(13.5);
        let row_h = ui.fonts(|f| f.row_height(&font)).max(16.0);
        let digits = lines.to_string().len();
        let gutter_w = 20.0 + digits as f32 * 8.0 + 8.0;
        let view_rect = editor_rect;
        let saving_now = tab.saving;

        let mut vui = ui.new_child(
            UiBuilder::new()
                .id_salt(("sf_ed_scroll_host", tab.id))
                .max_rect(view_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        vui.set_clip_rect(view_rect);
        let mut content_changed = false;
        let mut new_cursor: Option<(usize, usize)> = None;
        let mut cursor_char_idx: Option<usize> = None;
        let mut matched_bracket_line: Option<(char, usize)> = None;
        let goto_line_pending = ed.pending_goto_line.take();
        if goto_line_pending.is_some() { ed.focus_editor_once = true; }
        let want_focus = ed.focus_editor_once;
        ed.focus_editor_once = false;
        let before_content = tab.content.clone();
        let text_id = egui::Id::new(("editor_text", tab.id));

        egui::ScrollArea::both()
            .id_salt(("sf_ed_scroll", tab.id))
            .auto_shrink([false, false])
            .show(&mut vui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let total_h = (row_h * lines as f32 + 16.0 + 24.0).max(view_rect.height() - 2.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (grect, _) = ui.allocate_exact_size(Vec2::new(gutter_w, total_h), Sense::hover());
                    let gp = ui.painter_at(grect);
                    gp.rect_filled(grect, CornerRadius::same(0), BG_MUTED);
                    gp.line_segment([grect.right_top(), grect.right_bottom()], Stroke::new(1.0_f32, BORDER));
                    let active_line = tab.cursor_line.max(1);
                    for li in 0..lines {
                        let y = grect.top() + 8.0 + row_h * li as f32 + row_h * 0.5;
                        if li + 1 == active_line {
                            gp.text(Pos2::new(grect.right() - 10.0, y), Align2::RIGHT_CENTER, format!("{}", li + 1), font_mono_bold(12.0), BLUE_DARK);
                        } else {
                            gp.text(Pos2::new(grect.right() - 10.0, y), Align2::RIGHT_CENTER, format!("{}", li + 1), font_mono(12.0), TEXT_4);
                        }
                    }
                    let avail_edit_w = (view_rect.width() - gutter_w - 24.0).max(120.0);
                    let edit_w = if wrap { avail_edit_w } else { 6000.0 };
                    if ed.reset_cursor_once && want_focus && goto_line_pending.is_none() {
                        let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
                        state.store(ui.ctx(), text_id);
                        ed.reset_cursor_once = false;
                    }
                    if let Some(target_line) = goto_line_pending {
                        let total_lines = tab.content.split('\n').count().max(1);
                        let line = target_line.clamp(1, total_lines);
                        let ch_idx = crate::editor::EditorState::line_start_char_index(&tab.content, line);
                        let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(ch_idx))));
                        state.store(ui.ctx(), text_id);
                        let target_rect = Rect::from_min_size(Pos2::new(grect.right() + 12.0, grect.top() + 8.0 + row_h * (line - 1) as f32), Vec2::new(120.0, row_h));
                        ui.scroll_to_rect(target_rect, Some(Align::Center));
                        ed.reset_cursor_once = false;
                    }
                    if want_focus {
                        ui.memory_mut(|m| m.request_focus(text_id));
                    }
                    let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| -> Arc<egui::Galley> {
                        let job = crate::editor::highlight_job(text, lang, 13.5, wrap, if wrap { wrap_width } else { f32::INFINITY });
                        ui.fonts(|f| f.layout_job(job))
                    };
                    let output = egui::TextEdit::multiline(&mut tab.content)
                        .id(text_id)
                        .font(font.clone())
                        .code_editor()
                        .frame(false)
                        .margin(Margin::symmetric(12, 8))
                        .desired_width(edit_w)
                        .desired_rows(lines)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);
                    if output.response.changed() {
                        content_changed = true;
                    }
                    if let Some(cr) = output.cursor_range {
                        let char_idx = cr.primary.ccursor.index;
                        let mut final_char_idx = char_idx;
                        if content_changed && tab.content.len() == before_content.len() + 1 {
                            let byte_idx = tab.content.char_indices().nth(char_idx).map(|(i, _)| i).unwrap_or(tab.content.len());
                            if byte_idx > 0 && byte_idx <= tab.content.len() && tab.content.as_bytes()[byte_idx - 1] == b'\n' {
                                let prev_line_start = before_content[..byte_idx - 1].rfind('\n').map(|i| i + 1).unwrap_or(0);
                                let prev_line = &before_content[prev_line_start..byte_idx - 1];
                                let indent: String = prev_line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                                let trimmed = prev_line.trim_end();
                                let extra = if trimmed.ends_with('{') || trimmed.ends_with(':') { "    " } else { "" };
                                let insert = format!("{indent}{extra}");
                                if !insert.is_empty() {
                                    tab.content.insert_str(byte_idx, &insert);
                                    final_char_idx = char_idx + insert.chars().count();
                                    let mut state = egui::widgets::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
                                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(final_char_idx))));
                                    state.store(ui.ctx(), text_id);
                                    ui.ctx().request_repaint();
                                }
                            }
                        }
                        let mut line = 1usize;
                        let mut col = 1usize;
                        for (i, ch) in tab.content.chars().enumerate() {
                            if i >= final_char_idx { break; }
                            if ch == '\n' { line += 1; col = 1; } else { col += 1; }
                        }
                        new_cursor = Some((line, col));
                        cursor_char_idx = Some(final_char_idx);
                        if let Some((a, b)) = crate::editor::match_bracket(&tab.content, final_char_idx) {
                            let ch = tab.content.chars().nth(a).unwrap_or(' ');
                            let mline = tab.content.chars().take(b).filter(|c| *c == '\n').count() + 1;
                            matched_bracket_line = Some((ch, mline));
                        }
                    }
                });
                ui.add_space(18.0);
            });
        let _ = cursor_char_idx;
        if content_changed {
            tab.cursor_line = new_cursor.map(|c| c.0).unwrap_or(tab.cursor_line);
            tab.cursor_col = new_cursor.map(|c| c.1).unwrap_or(tab.cursor_col);
        } else if let Some((l, c)) = new_cursor {
            if (tab.cursor_line, tab.cursor_col) != (l, c) {
                tab.cursor_line = l;
                tab.cursor_col = c;
            }
        }
        let modified = tab.modified();
        let line_col = format!("行 {}，列 {}", tab.cursor_line, tab.cursor_col);
        let lang_label = lang.label();
        let saving = tab.saving;
        ed.tabs.insert(pos, tab);

        let state_text = if saving {
            "正在保存到远端…".to_string()
        } else if modified {
            "● 未保存".to_string()
        } else {
            "已同步到远端".to_string()
        };
        let state_color = if saving || modified { BLUE_DARK } else { TEXT_4 };
        let bracket_txt = matched_bracket_line.map(|(bch, bline)| format!("  ·  括号匹配 {bch} → 第 {bline} 行")).unwrap_or_default();
        let status_line = format!("{line_col}  ·  {lang_label}  ·  {state_text}{bracket_txt}");
        let status_max = (status_rect.width() - 124.0).max(60.0);
        let status_line = crate::shell::truncate_text(ui, &status_line, font_regular(10.6), status_max);
        sp.text(Pos2::new(status_rect.left() + 12.0, status_rect.center().y), Align2::LEFT_CENTER, status_line, font_regular(10.6), if modified || saving { state_color } else { TEXT_3 });

        let wrap_r = Rect::from_min_size(Pos2::new(status_rect.right() - 106.0, status_rect.center().y - 10.0), Vec2::new(98.0, 20.0));
        let wrap_resp = ui.interact(wrap_r, ui.id().with("sf_ed_toggle_wrap"), Sense::click());
        if wrap_resp.hovered() {
            sp.rect_filled(wrap_r, CornerRadius::same(4), BG_MUTED_2);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        sp.text(wrap_r.center(), Align2::CENTER_CENTER, format!("自动换行：{}", if wrap { "开" } else { "关" }), font_medium(10.5), if wrap { BLUE_DARK } else { TEXT_3 });
        if wrap_resp.clicked() {
            ed.word_wrap = !ed.word_wrap;
        }

        if saving_now {
            let lw = ui.fonts(|f| f.layout_no_wrap("正在保存到远端…".to_string(), font_medium(11.2), BLUE_DARK).size().x);
            let pill_w = lw + 44.0;
            let pr = Rect::from_min_size(Pos2::new(editor_rect.right() - pill_w - 12.0, editor_rect.top() + 10.0), Vec2::new(pill_w, 30.0));
            let ep = ui.painter_at(editor_rect);
            ep.rect(pr, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BLUE_TINT), StrokeKind::Inside);
            widgets::paint_spinner(&ep, Pos2::new(pr.left() + 16.0, pr.center().y), 5.5, 1.8, BLUE, alpha(BLUE, 40), ui.input(|i| i.time));
            ep.text(Pos2::new(pr.left() + 30.0, pr.center().y), Align2::LEFT_CENTER, "正在保存到远端…", font_medium(11.2), BLUE_DARK);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        }
    } else {
        let c = editor_rect.center();
        let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 68.0), Vec2::splat(44.0));
        p.rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        p.text(tile.center(), Align2::CENTER_CENTER, ph::FILE_TEXT, font_regular(21.0), TEXT_3);
        p.text(Pos2::new(c.x, c.y - 22.0), Align2::CENTER_CENTER, "还没有打开远端文件", font_medium(14.5), TEXT);
        let hint = format!("双击左侧文本文件或点击行尾编辑按钮，直接在这里编辑并保存回 {}", host_label);
        let hint = crate::shell::truncate_text(ui, &hint, font_regular(11.8), (width - 48.0).max(120.0));
        p.text(Pos2::new(c.x, c.y + 2.0), Align2::CENTER_CENTER, hint, font_regular(11.8), TEXT_3);
        p.text(Pos2::new(c.x, c.y + 26.0), Align2::CENTER_CENTER, "Ctrl+S 保存到远端 · Ctrl+F 查找替换 · 右上角切换传输队列", font_regular(11.0), TEXT_4);
        let status_line = "远端编辑 · 通过 SFTP 直接读写";
        sp.text(Pos2::new(status_rect.left() + 12.0, status_rect.center().y), Align2::LEFT_CENTER, status_line, font_regular(10.6), TEXT_3);
        let wrap_r = Rect::from_min_size(Pos2::new(status_rect.right() - 106.0, status_rect.center().y - 10.0), Vec2::new(98.0, 20.0));
        let wrap_resp = ui.interact(wrap_r, ui.id().with("sf_ed_toggle_wrap"), Sense::click());
        if wrap_resp.hovered() {
            sp.rect_filled(wrap_r, CornerRadius::same(4), BG_MUTED_2);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        sp.text(wrap_r.center(), Align2::CENTER_CENTER, format!("自动换行：{}", if ed.word_wrap { "开" } else { "关" }), font_medium(10.5), if ed.word_wrap { BLUE_DARK } else { TEXT_3 });
        if wrap_resp.clicked() {
            ed.word_wrap = !ed.word_wrap;
        }
    }

    // 远端读取遮罩
    if let Some(opening) = ed.remote_opening.clone() {
        let op = ui.painter_at(editor_rect);
        op.rect_filled(editor_rect, CornerRadius::same(0), alpha(BG_CARD, 244));
        let c = editor_rect.center();
        widgets::paint_spinner(&op, Pos2::new(c.x, c.y - 18.0), 19.0, 3.3, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
        op.text(Pos2::new(c.x, c.y + 22.0), Align2::CENTER_CENTER, "正在从远端读取文件…", font_medium(13.5), TEXT_2);
        let sub = crate::shell::truncate_text(ui, &opening, font_mono(11.0), (width - 60.0).max(100.0));
        op.text(Pos2::new(c.x, c.y + 44.0), Align2::CENTER_CENTER, sub, font_mono(11.0), TEXT_3);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }

    (events, toggle_queue)
}
