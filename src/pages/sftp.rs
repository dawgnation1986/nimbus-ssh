use super::*;
use super::editor::{render_remote_editor_pane, EditorEvent};
use crate::app::*;
use crate::editor::EditorScope;
use crate::events::NoticeKind;
use crate::models::*;
use crate::ssh;
use crate::ssh::SftpCmd;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, Vec2,
};
use egui_phosphor::regular as ph;

fn soft_button_at(ui: &mut Ui, rect: Rect, icon: &str, label: &str, primary: bool, enabled: bool, salt: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(("soft_btn", salt)), Sense::click());
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter_at(rect);
    let ht = if enabled { ui.ctx().animate_bool_with_time(resp.id.with("sb_hover"), resp.hovered(), 0.10) } else { 0.0 };
    let (bg, stroke, fg) = if !enabled {
        (BG_MUTED, BORDER, TEXT_4)
    } else if primary {
        (widgets::lerp_color(BLUE, BLUE_DARK, ht), Color32::TRANSPARENT, Color32::WHITE)
    } else {
        (
            widgets::lerp_color(BG_CARD, BLUE_SOFT, ht),
            widgets::lerp_color(BORDER, BLUE_TINT, ht),
            widgets::lerp_color(TEXT_2, BLUE_DARK, ht),
        )
    };
    if primary {
        p.rect_filled(rect, CornerRadius::same(7), bg);
    } else {
        p.rect(rect, CornerRadius::same(7), bg, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    }
    let font = font_medium(12.0);
    let tw = ui.fonts(|f| f.layout_no_wrap(label.to_string(), font.clone(), fg).size().x);
    let total = tw + 20.0;
    let start_x = rect.center().x - total / 2.0;
    p.text(Pos2::new(start_x + 6.0, rect.center().y), Align2::CENTER_CENTER, icon, font_regular(14.0), fg);
    p.text(Pos2::new(start_x + 18.0, rect.center().y), Align2::LEFT_CENTER, label, font, fg);
    enabled && resp.clicked()
}

fn soft_icon_at(ui: &mut Ui, rect: Rect, icon: &str, tip: &str, primary: bool, enabled: bool, salt: &str) -> bool {
    let resp = ui.interact(rect, ui.id().with(("soft_icon", salt)), Sense::click());
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter_at(rect);
    let ht = if enabled { ui.ctx().animate_bool_with_time(resp.id.with("si_hover"), resp.hovered(), 0.10) } else { 0.0 };
    let (bg, stroke, fg) = if !enabled {
        (BG_MUTED, BORDER, TEXT_4)
    } else if primary {
        (widgets::lerp_color(BLUE, BLUE_DARK, ht), Color32::TRANSPARENT, Color32::WHITE)
    } else {
        (
            widgets::lerp_color(BG_CARD, BLUE_SOFT, ht),
            widgets::lerp_color(BORDER, BLUE_TINT, ht),
            widgets::lerp_color(TEXT_2, BLUE_DARK, ht),
        )
    };
    if primary {
        p.rect_filled(rect, CornerRadius::same(7), bg);
    } else {
        p.rect(rect, CornerRadius::same(7), bg, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    }
    p.text(rect.center(), Align2::CENTER_CENTER, icon, font_regular(15.5), fg);
    widgets::tip(&resp, tip);
    enabled && resp.clicked()
}

fn paint_breadcrumb(ui: &mut Ui, rect: Rect, path: &str) -> Option<String> {
    let p = ui.painter_at(rect);
    p.rect(rect, CornerRadius::same(8), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    let mut segs: Vec<(String, String)> = Vec::new();
    if path.starts_with('/') {
        segs.push(("根目录".into(), "/".into()));
        let mut acc = String::new();
        for part in path.split('/').filter(|s| !s.is_empty()) {
            acc.push('/');
            acc.push_str(part);
            segs.push((part.to_string(), acc.clone()));
        }
    } else {
        segs.push(("主目录".into(), "~".into()));
        let rest = path.trim_start_matches('~').trim_start_matches('/');
        let mut acc = "~".to_string();
        for part in rest.split('/').filter(|s| !s.is_empty()) {
            acc.push('/');
            acc.push_str(part);
            segs.push((part.to_string(), acc.clone()));
        }
    }
    let pad = 14.0;
    let max_w = rect.width() - 16.0;
    let sep_w = 14.0;
    // 从末尾向前挑选能放下的片段
    let mut chosen: Vec<usize> = Vec::new();
    let mut used = 0.0;
    for (i, (label, _)) in segs.iter().enumerate().rev() {
        let last = i == segs.len() - 1;
        let font = if last { font_medium(12.0) } else { font_regular(12.0) };
        let tw = ui.fonts(|f| f.layout_no_wrap(label.clone(), font, TEXT).size().x);
        let w = tw + pad;
        let extra = if chosen.is_empty() { w } else { w + sep_w };
        if used + extra > max_w && !chosen.is_empty() {
            break;
        }
        used += extra;
        chosen.push(i);
    }
    chosen.reverse();
    let truncated = chosen.first().map(|i| *i > 0).unwrap_or(false);
    let mut x = rect.left() + 8.0;
    if truncated {
        let tw = ui.fonts(|f| f.layout_no_wrap("…".into(), font_regular(12.0), TEXT_4).size().x);
        p.text(Pos2::new(x + 4.0, rect.center().y), Align2::LEFT_CENTER, "…", font_regular(12.0), TEXT_4);
        x += tw + 8.0;
        let sp = Pos2::new(x, rect.center().y);
        p.text(sp, Align2::LEFT_CENTER, ph::CARET_RIGHT, font_regular(9.0), TEXT_4);
        x += 12.0;
    }
    let mut click: Option<String> = None;
    for (pos, idx) in chosen.iter().enumerate() {
        let (label, target) = &segs[*idx];
        let last = *idx == segs.len() - 1;
        let font = if last { font_medium(12.0) } else { font_regular(12.0) };
        let tw = ui.fonts(|f| f.layout_no_wrap(label.clone(), font.clone(), TEXT).size().x);
        let w = tw + pad;
        let item_rect = Rect::from_min_size(Pos2::new(x, rect.center().y - 13.0), Vec2::new(w, 26.0));
        let resp = ui.interact(item_rect, ui.id().with(("crumb_seg", *idx, target.as_str())), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            p.rect_filled(item_rect, CornerRadius::same(6), BG_MUTED_2);
        }
        let color = if last {
            BLUE_DARK
        } else if resp.hovered() {
            TEXT
        } else {
            TEXT_2
        };
        p.text(Pos2::new(item_rect.left() + 7.0, item_rect.center().y - 0.5), Align2::LEFT_CENTER, label, font, color);
        if resp.clicked() && !last {
            click = Some(target.clone());
        }
        x += w;
        if pos + 1 < chosen.len() {
            p.text(Pos2::new(x + sep_w / 2.0, rect.center().y), Align2::CENTER_CENTER, ph::CARET_RIGHT, font_regular(9.0), TEXT_4);
            x += sep_w;
        }
    }
    click
}

impl App {
    pub fn page_sftp(&mut self, ui: &mut Ui) {
        self.sync_sftp();
        let connected: Vec<(u64, String, String, bool, Option<String>)> = self
            .sessions
            .iter()
            .filter(|s| s.is_ssh() && s.is_connected())
            .map(|s| (s.id, s.host_name.clone(), s.endpoint(), s.sftp_available, s.sftp_error.clone()))
            .collect();

        let mut open_hosts = false;
        let mut new_host = false;
        let mut refresh_clicked = false;
        let mut switch_to: Option<u64> = None;
        let current_sftp_id = self.sftp.session_id;

        page_header(ui, "文件管理", Page::Sftp.subtitle(), |ui| {
            if widgets::btn(ui, "刷新目录", Some(ph::ARROW_CLOCKWISE), BtnKind::Secondary, BtnSize::Md, current_sftp_id.is_some() && !connected.is_empty()).clicked() {
                refresh_clicked = true;
            }
            if connected.is_empty() {
                if widgets::btn(ui, "前往主机资产", Some(ph::HARD_DRIVES), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                    open_hosts = true;
                }
            } else {
                let selected_text = current_sftp_id
                    .and_then(|id| connected.iter().find(|c| c.0 == id))
                    .map(|c| format!("{} · {}", c.1, c.2))
                    .unwrap_or_else(|| "选择 SSH 会话".into());
                egui::ComboBox::from_id_salt("sftp_session_select")
                    .width(250.0)
                    .selected_text(egui::RichText::new(selected_text).font(font_regular(12.3)).color(TEXT))
                    .show_ui(ui, |ui| {
                        for (id, name, ep, ready, _) in &connected {
                            let label = format!("{}{} · {}", if *ready { "● " } else { "○ " }, name, ep);
                            if ui.selectable_label(current_sftp_id == Some(*id), label).clicked() {
                                switch_to = Some(*id);
                            }
                        }
                    });
            }
        });
        if open_hosts {
            self.navigate(Page::Hosts);
        }
        if refresh_clicked {
            self.sftp_refresh_current();
        }
        if let Some(id) = switch_to {
            if self.sftp.session_id != Some(id) {
                self.sftp = SftpState { session_id: Some(id), path: "~".into(), loading: true, ..Default::default() };
                self.sync_sftp();
            }
        }
        ui.add_space(4.0);

        if connected.is_empty() {
            let mut local = false;
            empty_card(ui, 470.0, ph::FOLDER_OPEN, "文件管理需要一个 SSH 会话", "连接任意一台 SSH 主机后，这里会自动初始化 SFTP 文件浏览器，支持浏览目录、直接编辑文本文件、上传、下载、重命名与删除文件。", |ui| {
                if widgets::btn(ui, "前往主机资产", Some(ph::ARROW_RIGHT), BtnKind::Primary, BtnSize::Md, true).clicked() {
                    open_hosts = true;
                }
                if widgets::btn(ui, "新建主机", Some(ph::PLUS), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                    new_host = true;
                }
                let _ = &mut local;
            });
            if open_hosts {
                self.navigate(Page::Hosts);
            }
            if new_host {
                self.modal = Some(Modal::HostForm(crate::modals::new_host_form(&self.data, None)));
            }
            return;
        }

        let Some(sid) = self.sftp.session_id else {
            let w = ui.available_width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 300.0), Sense::hover());
            ui.painter().rect(rect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
            let cp = ui.painter_at(rect);
            widgets::paint_spinner(&cp, Pos2::new(rect.center().x, rect.center().y - 16.0), 18.0, 3.2, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
            cp.text(Pos2::new(rect.center().x, rect.center().y + 24.0), Align2::CENTER_CENTER, "正在准备 SFTP 文件浏览器…", font_medium(13.0), TEXT_2);
            cp.text(Pos2::new(rect.center().x, rect.center().y + 46.0), Align2::CENTER_CENTER, "正在等待 SSH 会话初始化文件传输通道", font_regular(11.5), TEXT_3);
            return;
        };
        let session_info = connected.iter().find(|c| c.0 == sid).cloned();
        let sftp_ready = session_info.as_ref().map(|c| c.3).unwrap_or(false);
        let sftp_err = session_info.as_ref().and_then(|c| c.4.clone());

        let w = ui.available_width();
        let panel_h = (ui.ctx().screen_rect().height() - ui.cursor().top() - 22.0).clamp(430.0, 800.0);
        let gap = if w >= 1080.0 { 14.0 } else { 12.0 };
        let remote_tabs_count = self
            .editor
            .tabs
            .iter()
            .filter(|t| t.remote.as_ref().map(|r| r.session_id == sid).unwrap_or(false))
            .count();
        let opening_remote = self.editor.pending_open.as_ref().map(|p| p.session_id == sid).unwrap_or(false)
            || (self.editor.remote_opening.is_some() && self.editor.pending_open.is_none());
        if self.sftp.editor_open && remote_tabs_count == 0 && !opening_remote {
            self.sftp.editor_open = false;
        }
        let editor_visible = self.sftp.editor_open && (remote_tabs_count > 0 || opening_remote);
        let queue_w = if w >= 1080.0 { 330.0 } else { 286.0 };
        let right_w = if editor_visible {
            (w * 0.53).clamp(400.0, 720.0).min((w - 330.0 - gap).max(330.0)).max(330.0)
        } else {
            queue_w
        };
        let left_w = w - right_w - gap;

        let mut nav_target: Option<String> = None;
        let mut do_refresh = false;
        let mut open_mkdir = false;
        let mut open_upload = false;
        let mut download_entry: Option<RemoteEntry> = None;
        let mut rename_entry: Option<RemoteEntry> = None;
        let mut delete_entry: Option<RemoteEntry> = None;
        let mut clear_done = false;
        let mut open_downloads = false;
        let mut open_goto = false;
        let mut toggle_search = false;
        let mut close_search = false;
        let mut start_search = false;
        let mut batch_download = false;
        let mut batch_delete = false;
        let mut batch_clear = false;
        let mut switch_to_queue = false;
        let mut switch_to_editor = false;
        let mut editor_events: Vec<EditorEvent> = Vec::new();
        let mut open_editor_entry: Option<RemoteEntry> = None;
        let mut open_upload_dir = false;
        let mut open_archive = false;
        let mut open_chmod = false;
        let mut extract_target: Option<RemoteEntry> = None;
        let mut sha_targets: Vec<RemoteEntry> = Vec::new();
        let mut preview_target: Option<RemoteEntry> = None;
        let mut download_dir_target: Option<RemoteEntry> = None;
        let mut search_query_edit = self.sftp.search_query.clone();
        let mut focus_search_once = self.sftp.focus_search_once;
        self.sftp.focus_search_once = false;
        let mut checked_new = self.sftp.checked.clone();
        let path_now = if self.sftp.path.is_empty() { "~".to_string() } else { self.sftp.path.clone() };
        let entries = self.sftp.entries.clone();
        let selected = self.sftp.selected.clone();
        let loading = self.sftp.loading;
        let op_pending = self.sftp.op_pending.clone();
        let error = self.sftp.error.clone();
        let searching = self.sftp.searching;
        let search_open = self.sftp.search_open;
        let showing_search = self.sftp.search_submitted;
        let search_results = self.sftp.search_results.clone();
        let search_error = self.sftp.search_error.clone();
        let search_root = self.sftp.search_root.clone();
        let search_last = self.sftp.search_last.clone();
        let search_truncated = self.sftp.search_truncated;
        let list_busy = loading || op_pending.is_some();
        let hidden_count = entries.iter().filter(|e| e.name.starts_with('.')).count();
        let visible_entries: Vec<RemoteEntry> = if self.sftp.show_hidden {
            entries.clone()
        } else {
            entries.iter().filter(|e| !e.name.starts_with('.')).cloned().collect()
        };
        let hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        // 拖拽本地文件到窗口直接上传到当前远端目录
        let dropped_paths: Vec<std::path::PathBuf> = ui.ctx().input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped_paths.is_empty() && sftp_ready && !list_busy {
            let dir = path_now.clone();
            let mut added = 0usize;
            for p in dropped_paths {
                if p.is_dir() {
                    self.toast(NoticeKind::Info, format!("暂不支持直接拖入文件夹：{}", p.display()));
                    continue;
                }
                match self.start_upload(&dir, &p.to_string_lossy().to_string()) {
                    Ok(()) => added += 1,
                    Err(e) => self.toast(NoticeKind::Error, e),
                }
            }
            if added > 0 {
                self.toast(NoticeKind::Success, format!("已添加 {added} 个拖拽上传任务"));
            }
        }

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // ================= 左侧文件浏览器 =================
            let (card, _) = ui.allocate_exact_size(Vec2::new(left_w, panel_h), Sense::hover());
            let p = ui.painter_at(card);
            p.rect(card, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);

            // 路径栏
            let path_h = 54.0;
            let bar = Rect::from_min_size(card.min, Vec2::new(left_w, path_h));
            p.line_segment([Pos2::new(bar.left(), bar.bottom() - 0.5), Pos2::new(bar.right(), bar.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
            let up_rect = Rect::from_min_size(Pos2::new(bar.left() + 12.0, bar.center().y - 15.0), Vec2::new(30.0, 30.0));
            let ref_rect = Rect::from_center_size(Pos2::new(up_rect.right() + 18.0, bar.center().y), Vec2::new(30.0, 30.0));
            let goto_rect = Rect::from_center_size(Pos2::new(ref_rect.right() + 18.0, bar.center().y), Vec2::new(30.0, 30.0));
            let eye_rect = Rect::from_center_size(Pos2::new(goto_rect.right() + 18.0, bar.center().y), Vec2::new(30.0, 30.0));
            let search_rect_btn = Rect::from_center_size(Pos2::new(eye_rect.right() + 18.0, bar.center().y), Vec2::new(30.0, 30.0));
            let up_resp = ui.interact(up_rect, ui.id().with("sftp_up"), Sense::click());
            let ref_resp = ui.interact(ref_rect, ui.id().with("sftp_refresh_icon"), Sense::click());
            let goto_resp = ui.interact(goto_rect, ui.id().with("sftp_goto_icon"), Sense::click());
            let eye_resp = ui.interact(eye_rect, ui.id().with("sftp_toggle_hidden"), Sense::click());
            let search_resp = ui.interact(search_rect_btn, ui.id().with("sftp_toggle_search"), Sense::click());
            let mut toggle_hidden = false;
            let time_now = ui.input(|i| i.time);
            for (r, resp, icon, tip_text) in [
                (&up_rect, &up_resp, ph::ARROW_UP, "返回上级目录"),
                (&ref_rect, &ref_resp, ph::ARROW_CLOCKWISE, "刷新当前目录"),
                (&goto_rect, &goto_resp, ph::FOLDER_OPEN, "跳转到指定路径"),
            ] {
                let ht = ui.ctx().animate_bool_with_time(resp.id.with("path_btn"), resp.hovered(), 0.10);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if ht > 0.01 {
                    p.rect_filled(*r, CornerRadius::same(7), alpha(BG_MUTED, (ht * 255.0) as u8));
                }
                if *r == ref_rect && loading {
                    widgets::paint_spinner(&p, r.center(), 6.5, 2.0, BLUE, alpha(BLUE, 35), time_now);
                } else {
                    p.text(r.center(), Align2::CENTER_CENTER, icon, font_regular(16.0), widgets::lerp_color(TEXT_3, TEXT, ht));
                }
                widgets::tip(resp, tip_text);
            }
            if up_resp.clicked() {
                nav_target = Some("__PARENT__".into());
            }
            if ref_resp.clicked() && !loading {
                do_refresh = true;
            }
            if goto_resp.clicked() {
                open_goto = true;
            }
            // 显示 / 隐藏以点开头的隐藏文件
            let eye_ht = ui.ctx().animate_bool_with_time(eye_resp.id.with("path_btn"), eye_resp.hovered(), 0.10);
            if eye_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                widgets::tip(&eye_resp, if self.sftp.show_hidden { "隐藏隐藏文件" } else { "显示隐藏文件（以 . 开头）" });
            }
            if eye_ht > 0.01 || self.sftp.show_hidden {
                p.rect_filled(eye_rect, CornerRadius::same(7), if self.sftp.show_hidden { BLUE_SOFT } else { alpha(BG_MUTED, (eye_ht * 255.0) as u8) });
            }
            p.text(
                eye_rect.center(),
                Align2::CENTER_CENTER,
                if self.sftp.show_hidden { ph::EYE } else { ph::EYE_SLASH },
                font_regular(16.0),
                if self.sftp.show_hidden { BLUE_DARK } else { widgets::lerp_color(TEXT_3, TEXT, eye_ht) },
            );
            if eye_resp.clicked() {
                toggle_hidden = true;
            }
            // 递归搜索开关
            let search_ht = ui.ctx().animate_bool_with_time(search_resp.id.with("path_btn"), search_resp.hovered(), 0.10);
            if search_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                widgets::tip(&search_resp, if search_open { "关闭搜索" } else { "递归搜索当前目录下的文件名" });
            }
            if search_ht > 0.01 || search_open {
                p.rect_filled(search_rect_btn, CornerRadius::same(7), if search_open { BLUE_SOFT } else { alpha(BG_MUTED, (search_ht * 255.0) as u8) });
            }
            p.text(
                search_rect_btn.center(),
                Align2::CENTER_CENTER,
                ph::MAGNIFYING_GLASS,
                font_regular(15.5),
                if search_open { BLUE_DARK } else { widgets::lerp_color(TEXT_3, TEXT, search_ht) },
            );
            if search_resp.clicked() {
                toggle_search = true;
            }

            let actions_ready = sftp_ready && !list_busy && !searching;
            let compact_bar = left_w < 560.0;
            let (upload_rect, mkdir_rect) = if compact_bar {
                let ur = Rect::from_min_size(Pos2::new(bar.right() - 12.0 - 32.0, bar.center().y - 16.0), Vec2::new(32.0, 32.0));
                let mr = Rect::from_min_size(Pos2::new(ur.left() - 6.0 - 32.0, bar.center().y - 16.0), Vec2::new(32.0, 32.0));
                (ur, mr)
            } else {
                let ur = Rect::from_min_size(Pos2::new(bar.right() - 14.0 - 94.0, bar.center().y - 16.0), Vec2::new(94.0, 32.0));
                let mr = Rect::from_min_size(Pos2::new(ur.left() - 8.0 - 104.0, bar.center().y - 16.0), Vec2::new(104.0, 32.0));
                (ur, mr)
            };
            let upload_clicked = if compact_bar {
                soft_icon_at(ui, upload_rect, ph::UPLOAD_SIMPLE, "上传文件", true, actions_ready, "sftp_upload")
            } else {
                soft_button_at(ui, upload_rect, ph::UPLOAD_SIMPLE, "上传文件", true, actions_ready, "sftp_upload")
            };
            if upload_clicked {
                open_upload = true;
            }
            let mkdir_clicked = if compact_bar {
                soft_icon_at(ui, mkdir_rect, ph::FOLDER_PLUS, "新建文件夹", false, actions_ready, "sftp_mkdir")
            } else {
                soft_button_at(ui, mkdir_rect, ph::FOLDER_PLUS, "新建文件夹", false, actions_ready, "sftp_mkdir")
            };
            if mkdir_clicked {
                open_mkdir = true;
            }
            let crumb_rect = Rect::from_min_max(
                Pos2::new(search_rect_btn.right() + if compact_bar { 8.0 } else { 10.0 }, bar.center().y - 16.0),
                Pos2::new(mkdir_rect.left() - if compact_bar { 8.0 } else { 10.0 }, bar.center().y + 16.0),
            );
            if let Some(target) = paint_breadcrumb(ui, crumb_rect, &path_now) {
                if !loading {
                    nav_target = Some(target);
                }
            }
            if toggle_hidden {
                self.sftp.show_hidden = !self.sftp.show_hidden;
            }

            // 递归搜索栏
            let mut table_top = bar.bottom();
            if search_open {
                let srect = Rect::from_min_size(Pos2::new(card.left() + 1.0, table_top), Vec2::new(left_w - 2.0, 46.0));
                p.rect_filled(srect, CornerRadius::same(0), BLUE_SOFT_2);
                p.line_segment([Pos2::new(srect.left(), srect.bottom() - 0.5), Pos2::new(srect.right(), srect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
                let mut sui = ui.new_child(
                    UiBuilder::new()
                        .id_salt("sftp_search_bar")
                        .max_rect(srect.shrink2(Vec2::new(10.0, 7.0)))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                sui.set_clip_rect(srect);
                sui.spacing_mut().item_spacing.x = 6.0;
                let input_w = (left_w - 190.0).max(120.0);
                let resp = widgets::input(&mut sui, "sftp_search_query", &mut search_query_edit, "递归搜索当前目录下的文件名…", input_w, 30.0, Some(ph::MAGNIFYING_GLASS));
                if focus_search_once {
                    let id = sui.make_persistent_id(("nimbus_input", "sftp_search_query"));
                    sui.memory_mut(|m| m.request_focus(id));
                    focus_search_once = false;
                }
                let enter = (resp.has_focus() || resp.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if widgets::btn(&mut sui, "搜索", Some(ph::MAGNIFYING_GLASS), BtnKind::Primary, BtnSize::Sm, !searching).clicked() || enter {
                    start_search = true;
                }
                if widgets::icon_btn(&mut sui, ph::X, Some("关闭搜索")).clicked() {
                    close_search = true;
                }
                table_top = srect.bottom();
            }

            // 增强工具栏（目录上传 / 打包解压 / 校验 / 权限 / 预览）
            if sftp_ready {
                let targets: Vec<RemoteEntry> = entries
                    .iter()
                    .filter(|e| checked_new.iter().any(|p| p == &e.path) || selected.as_deref() == Some(e.path.as_str()))
                    .cloned()
                    .collect();
                let single_file = if targets.len() == 1 && !targets[0].is_dir { Some(&targets[0]) } else { None };
                let single_dir = if targets.len() == 1 && targets[0].is_dir { Some(&targets[0]) } else { None };
                let lower = single_file.map(|e| e.name.to_lowercase()).unwrap_or_default();
                let is_image = [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp"].iter().any(|x| lower.ends_with(x));
                let is_pdf = lower.ends_with(".pdf");
                let is_archive = [".tar.gz", ".tgz", ".tar", ".zip", ".tar.xz", ".tar.bz2"].iter().any(|x| lower.ends_with(x));
                let can_act = !list_busy && !searching;
                let trect = Rect::from_min_size(Pos2::new(card.left() + 1.0, table_top), Vec2::new(left_w - 2.0, 44.0));
                p.rect_filled(trect, CornerRadius::same(0), BG_CARD);
                p.line_segment([Pos2::new(trect.left(), trect.bottom() - 0.5), Pos2::new(trect.right(), trect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
                let compact_tools = left_w < 640.0;
                let specs: [(&str, &str, bool, bool); 6] = [
                    (ph::FOLDER_SIMPLE_PLUS, if compact_tools { "传目录" } else { "上传目录" }, false, can_act),
                    (ph::ARCHIVE, if compact_tools { "打包" } else { "打包 tar.gz" }, false, can_act && !targets.is_empty()),
                    (ph::FOLDER_OPEN, "解压", false, can_act && is_archive),
                    (ph::HASH, "SHA256", false, can_act && !targets.is_empty()),
                    (ph::LOCK_SIMPLE, if compact_tools { "权限" } else { "改权限" }, false, can_act && !targets.is_empty()),
                    (ph::IMAGE, if compact_tools { "预览" } else { "图片/PDF 预览" }, false, can_act && single_file.is_some() && (is_image || is_pdf)),
                ];
                let mut tx = trect.left() + 12.0;
                for (i, (icon, label, _primary, enabled)) in specs.iter().enumerate() {
                    let bw = if compact_tools { 92.0 } else if *icon == ph::IMAGE { 132.0 } else { 108.0 };
                    let brect = Rect::from_min_size(Pos2::new(tx, trect.center().y - 14.0), Vec2::new(bw, 28.0));
                    let clicked = soft_button_at(ui, brect, icon, label, false, *enabled, &format!("sftp_tool_{i}"));
                    if clicked {
                        match i {
                            0 => open_upload_dir = true,
                            1 => open_archive = true,
                            2 => extract_target = single_file.cloned(),
                            3 => sha_targets = targets.clone(),
                            4 => open_chmod = true,
                            5 => preview_target = single_file.cloned(),
                            _ => {}
                        }
                    }
                    tx += bw + 6.0;
                }
                // 右侧：下载目录按钮
                if let Some(d) = single_dir {
                    let bw = 112.0;
                    let dr = Rect::from_min_size(Pos2::new(trect.right() - 12.0 - bw, trect.center().y - 14.0), Vec2::new(bw, 28.0));
                    if soft_button_at(ui, dr, ph::DOWNLOAD_SIMPLE, "下载目录", true, can_act && !list_busy && !searching, "sftp_tool_dir") {
                        download_dir_target = Some(d.clone());
                    }
                }
                let _ = &mut download_dir_target;
                table_top = trect.bottom();
            }

            // 错误提示条
            let table_bottom = card.bottom() - 30.0;
            if let Some(err) = &error {
                let erect = Rect::from_min_size(Pos2::new(card.left() + 1.0, table_top), Vec2::new(left_w - 2.0, 40.0));
                p.rect_filled(erect, CornerRadius::same(0), RED_BG);
                p.text(Pos2::new(erect.left() + 16.0, erect.center().y), Align2::CENTER_CENTER, ph::WARNING_CIRCLE, font_regular(15.0), RED);
                let msg = crate::shell::truncate_text(ui, err, font_regular(12.0), left_w - 150.0);
                p.text(Pos2::new(erect.left() + 38.0, erect.center().y), Align2::LEFT_CENTER, msg, font_regular(12.0), RED_DARK);
                let retry = Rect::from_min_size(Pos2::new(erect.right() - 78.0, erect.center().y - 13.0), Vec2::new(64.0, 26.0));
                if soft_button_at(ui, retry, ph::ARROW_CLOCKWISE, "重试", false, true, "sftp_retry") {
                    do_refresh = true;
                }
                table_top = erect.bottom();
            }
            let _ = table_bottom;
            if let Some(op) = &op_pending {
                let orect = Rect::from_min_size(Pos2::new(card.left() + 1.0, table_top), Vec2::new(left_w - 2.0, 38.0));
                p.rect_filled(orect, CornerRadius::same(0), BG_MUTED);
                p.line_segment([Pos2::new(orect.left(), orect.bottom() - 0.5), Pos2::new(orect.right(), orect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
                widgets::paint_spinner(&p, Pos2::new(orect.left() + 24.0, orect.center().y), 7.0, 2.1, BLUE, alpha(BLUE, 38), ui.input(|i| i.time));
                let opmsg = crate::shell::truncate_text(ui, op, font_medium(12.2), left_w - 70.0);
                p.text(Pos2::new(orect.left() + 42.0, orect.center().y), Align2::LEFT_CENTER, opmsg, font_medium(12.2), TEXT_2);
                table_top = orect.bottom();
            }
            // 批量选择状态
            let checked_count = checked_new.len();
            let batch_mode = !showing_search && checked_count > 0;

            // 表头（按可用宽度隐藏次要列）
            let header_h = 34.0;
            let hrect = Rect::from_min_size(Pos2::new(card.left() + 1.0, table_top), Vec2::new(left_w - 2.0, header_h));
            p.rect_filled(hrect, CornerRadius::same(0), BG_MUTED);
            p.line_segment([Pos2::new(hrect.left(), hrect.bottom() - 0.5), Pos2::new(hrect.right(), hrect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
            let ops_w = 128.0;
            let ops_left = hrect.right() - ops_w;
            let size_right = ops_left - 10.0;
            let size_left = size_right - 72.0;
            let show_perm = left_w >= 650.0;
            let show_time = left_w >= 580.0;
            let perm_left = if show_perm { size_left - 96.0 } else { size_left };
            let time_left = if show_time { perm_left - 114.0 } else { perm_left };
            let name_right = if show_time { time_left } else if show_perm { perm_left } else { size_left };
            let hy = hrect.center().y;
            let search_name_col_w = if left_w >= 660.0 { 210.0 } else { 148.0 };
            if batch_mode {
                p.rect_filled(Rect::from_min_size(hrect.min, Vec2::new(left_w - 2.0, header_h)), CornerRadius::same(0), BLUE_SOFT_2);
                p.rect_filled(Rect::from_min_size(hrect.min, Vec2::new(2.0, header_h)), CornerRadius::same(0), BLUE);
                let total_sel: u64 = entries
                    .iter()
                    .filter(|e| checked_new.iter().any(|p| p == &e.path) && !e.is_dir)
                    .map(|e| e.size)
                    .sum();
                let sel_info = format!("已选择 {checked_count} 项 · 文件合计 {}", format_bytes(total_sel));
                let sel_msg = crate::shell::truncate_text(ui, &sel_info, font_regular(12.0), (left_w - 300.0).max(90.0));
                p.text(Pos2::new(hrect.left() + 18.0, hy), Align2::LEFT_CENTER, sel_msg, font_regular(12.0), BLUE_DARK);
                let dl_rect = Rect::from_min_size(Pos2::new(hrect.right() - 12.0 - 86.0, hy - 13.0), Vec2::new(86.0, 26.0));
                let del_rect = Rect::from_min_size(Pos2::new(dl_rect.left() - 8.0 - 86.0, hy - 13.0), Vec2::new(86.0, 26.0));
                let cancel_rect = Rect::from_min_size(Pos2::new(del_rect.left() - 8.0 - 74.0, hy - 13.0), Vec2::new(74.0, 26.0));
                if soft_button_at(ui, cancel_rect, ph::X, "取消", false, !list_busy && !searching, "sftp_batch_cancel") {
                    batch_clear = true;
                }
                if soft_button_at(ui, del_rect, ph::TRASH, "批量删除", false, !list_busy && !searching, "sftp_batch_del") {
                    batch_delete = true;
                }
                if soft_button_at(ui, dl_rect, ph::DOWNLOAD_SIMPLE, "批量下载", true, !list_busy && !searching, "sftp_batch_dl") {
                    batch_download = true;
                }
            } else if showing_search {
                p.text(Pos2::new(hrect.left() + 44.0, hy), Align2::LEFT_CENTER, "名称", font_medium(11.2), TEXT_4);
                p.text(Pos2::new(hrect.left() + search_name_col_w + 6.0, hy), Align2::LEFT_CENTER, "匹配路径", font_medium(11.2), TEXT_4);
                p.text(Pos2::new(size_right, hy), Align2::RIGHT_CENTER, "大小", font_medium(11.2), TEXT_4);
                p.text(Pos2::new(ops_left + ops_w * 0.5, hy), Align2::CENTER_CENTER, "操作", font_medium(11.2), TEXT_4);
            } else {
                // 全选复选框
                let all_checked = !visible_entries.is_empty() && visible_entries.iter().all(|e| checked_new.iter().any(|p| p == &e.path));
                let some_checked = visible_entries.iter().any(|e| checked_new.iter().any(|p| p == &e.path));
                let cb_rect = Rect::from_center_size(Pos2::new(hrect.left() + 22.0, hy), Vec2::splat(15.0));
                let cb_resp = ui.interact(cb_rect, ui.id().with("sftp_check_all"), Sense::click());
                if cb_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if all_checked {
                    p.rect_filled(cb_rect, CornerRadius::same(3), BLUE);
                    p.text(cb_rect.center(), Align2::CENTER_CENTER, ph::CHECK, font_bold(10.0), Color32::WHITE);
                } else {
                    p.rect(cb_rect, CornerRadius::same(3), BG_CARD, Stroke::new(1.0_f32, if cb_resp.hovered() { BLUE } else { BORDER_STRONG }), StrokeKind::Inside);
                    if some_checked {
                        p.rect_filled(cb_rect.shrink(3.5), CornerRadius::same(1), BLUE);
                    }
                }
                widgets::tip(&cb_resp, "全选当前目录（仅当前显示的项目）");
                if cb_resp.clicked() && !list_busy && !searching {
                    if all_checked {
                        checked_new.retain(|p| !visible_entries.iter().any(|e| &e.path == p));
                    } else {
                        for e in &visible_entries {
                            if !checked_new.iter().any(|p| p == &e.path) {
                                checked_new.push(e.path.clone());
                            }
                        }
                    }
                }
                p.text(Pos2::new(hrect.left() + 64.0, hy), Align2::LEFT_CENTER, "名称", font_medium(11.2), TEXT_4);
                p.text(Pos2::new(size_right, hy), Align2::RIGHT_CENTER, "大小", font_medium(11.2), TEXT_4);
                if show_perm {
                    p.text(Pos2::new(perm_left, hy), Align2::LEFT_CENTER, "权限", font_medium(11.2), TEXT_4);
                }
                if show_time {
                    p.text(Pos2::new(time_left, hy), Align2::LEFT_CENTER, "修改时间", font_medium(11.2), TEXT_4);
                }
                p.text(Pos2::new(ops_left + ops_w * 0.5, hy), Align2::CENTER_CENTER, "操作", font_medium(11.2), TEXT_4);
            }

            // 文件列表
            let list_rect = Rect::from_min_max(Pos2::new(card.left() + 1.0, hrect.bottom()), Pos2::new(card.right() - 1.0, card.bottom() - 30.0));
            let mut list_ui = ui.new_child(
                UiBuilder::new()
                    .id_salt("sftp_list_area")
                    .max_rect(list_rect)
                    .layout(Layout::top_down(Align::LEFT)),
            );
            list_ui.set_clip_rect(list_rect);
            let mut selected_new = selected.clone();

            if showing_search {
                if searching {
                    let lp = list_ui.painter_at(list_rect);
                    widgets::paint_spinner(&lp, Pos2::new(list_rect.center().x, list_rect.center().y - 18.0), 19.0, 3.3, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
                    lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 22.0), Align2::CENTER_CENTER, "正在递归搜索远端目录…", font_medium(13.0), TEXT_2);
                    let sub = format!("「{}」 · {}", search_last, if search_root.is_empty() { path_now.as_str() } else { search_root.as_str() });
                    let sub = crate::shell::truncate_text(ui, &sub, font_regular(11.5), left_w - 60.0);
                    lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 44.0), Align2::CENTER_CENTER, sub, font_regular(11.5), TEXT_3);
                } else if let Some(err) = &search_error {
                    let c = list_rect.center();
                    let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 46.0), Vec2::splat(40.0));
                    list_ui.painter().rect(tile, CornerRadius::same(6), RED_BG, Stroke::new(1.0_f32, alpha(RED, 70)), StrokeKind::Inside);
                    list_ui.painter().text(tile.center(), Align2::CENTER_CENTER, ph::WARNING_CIRCLE, font_regular(19.0), RED);
                    let msg = crate::shell::truncate_text(ui, err, font_regular(12.0), left_w - 60.0);
                    list_ui.painter().text(Pos2::new(c.x, c.y + 6.0), Align2::CENTER_CENTER, "搜索失败", font_medium(13.0), TEXT);
                    list_ui.painter().text(Pos2::new(c.x, c.y + 29.0), Align2::CENTER_CENTER, msg, font_regular(12.0), RED_DARK);
                    list_ui.painter().text(Pos2::new(c.x, c.y + 50.0), Align2::CENTER_CENTER, "可修改关键字后重新搜索，或关闭搜索返回目录", font_regular(11.2), TEXT_3);
                } else if search_results.is_empty() {
                    let c = list_rect.center();
                    let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 38.0), Vec2::splat(40.0));
                    list_ui.painter().rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                    list_ui.painter().text(tile.center(), Align2::CENTER_CENTER, ph::MAGNIFYING_GLASS, font_regular(19.0), TEXT_3);
                    list_ui.painter().text(Pos2::new(c.x, c.y + 8.0), Align2::CENTER_CENTER, "没有找到匹配的文件", font_medium(13.0), TEXT);
                    let sub = format!("已在 {} 下递归搜索「{}」", search_root, search_last);
                    let sub = crate::shell::truncate_text(ui, &sub, font_regular(11.6), left_w - 50.0);
                    list_ui.painter().text(Pos2::new(c.x, c.y + 31.0), Align2::CENTER_CENTER, sub, font_regular(11.6), TEXT_3);
                } else {
                    let results = search_results.clone();
                    let interaction_busy = list_busy || searching;
                    egui::ScrollArea::vertical()
                        .id_salt("sftp_search_scroll")
                        .auto_shrink([false, false])
                        .show(&mut list_ui, |ui| {
                            let row_w = ui.available_width();
                            let row_h = 42.0;
                            for entry in &results {
                                let (rrect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                                let is_sel = selected_new.as_deref() == Some(entry.path.as_str());
                                let rp = ui.painter_at(rrect);
                                if is_sel {
                                    rp.rect_filled(rrect, CornerRadius::same(0), BLUE_SOFT);
                                    let bar = Rect::from_min_size(Pos2::new(rrect.left(), rrect.top() + 8.0), Vec2::new(2.0, rrect.height() - 16.0));
                                    rp.rect_filled(bar, CornerRadius::same(1), BLUE);
                                } else if resp.hovered() {
                                    rp.rect_filled(rrect, CornerRadius::same(0), BG_MUTED);
                                }
                                rp.line_segment([Pos2::new(rrect.left() + 12.0, rrect.bottom() - 0.5), Pos2::new(rrect.right() - 12.0, rrect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));
                                let icon_at = Pos2::new(rrect.left() + 24.0, rrect.center().y);
                                if entry.is_dir {
                                    rp.text(icon_at, Align2::CENTER_CENTER, if entry.is_symlink { ph::FOLDER_SIMPLE } else { ph::FOLDER }, font_regular(16.0), BLUE);
                                } else {
                                    rp.text(icon_at, Align2::CENTER_CENTER, if entry.name.ends_with(".txt") || entry.name.ends_with(".log") || entry.name.ends_with(".md") { ph::FILE_TEXT } else { ph::FILE }, font_regular(16.0), TEXT_3);
                                }
                                let name_max = (search_name_col_w - 54.0).max(48.0);
                                let name_text = crate::shell::truncate_text(ui, &entry.name, font_medium(12.5), name_max);
                                rp.text(Pos2::new(rrect.left() + 42.0, rrect.center().y), Align2::LEFT_CENTER, name_text, font_medium(12.5), TEXT);
                                let path_x = rrect.left() + search_name_col_w + 6.0;
                                let path_max = (size_left - 14.0 - path_x).max(36.0);
                                let dir_part = {
                                    let p = entry.path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                                    if p.is_empty() { "/".to_string() } else { p.to_string() }
                                };
                                let path_text = crate::shell::truncate_text(ui, &dir_part, font_mono(10.4), path_max);
                                rp.text(Pos2::new(path_x, rrect.center().y), Align2::LEFT_CENTER, path_text, font_mono(10.4), TEXT_3);
                                let size_text = if entry.is_dir { "—".to_string() } else { format_bytes(entry.size) };
                                rp.text(Pos2::new(size_right, rrect.center().y), Align2::RIGHT_CENTER, size_text, font_mono(11.0), TEXT_3);

                                let locate_rect = Rect::from_center_size(Pos2::new(ops_left + 24.0, rrect.center().y), Vec2::splat(26.0));
                                let edit_rect = Rect::from_center_size(Pos2::new(ops_left + 60.0, rrect.center().y), Vec2::splat(26.0));
                                let dl_rect = Rect::from_center_size(Pos2::new(ops_left + 96.0, rrect.center().y), Vec2::splat(26.0));
                                let loc_resp = ui.interact(locate_rect, ui.id().with(("sftp_search_locate", entry.path.as_str())), Sense::click());
                                let ed_resp = ui.interact(edit_rect, ui.id().with(("sftp_search_edit", entry.path.as_str())), Sense::click());
                                let dl_resp = ui.interact(dl_rect, ui.id().with(("sftp_search_dl", entry.path.as_str())), Sense::click());
                                if loc_resp.hovered() {
                                    rp.rect_filled(locate_rect, CornerRadius::same(6), BG_MUTED_2);
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                rp.text(locate_rect.center(), Align2::CENTER_CENTER, ph::CROSSHAIR, font_regular(14.5), if loc_resp.hovered() { BLUE } else { TEXT_3 });
                                widgets::tip(&loc_resp, "打开所在目录");
                                if !entry.is_dir {
                                    if ed_resp.hovered() {
                                        rp.rect_filled(edit_rect, CornerRadius::same(6), BG_MUTED_2);
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    rp.text(edit_rect.center(), Align2::CENTER_CENTER, ph::CODE_SIMPLE, font_regular(14.5), if ed_resp.hovered() { BLUE } else { TEXT_3 });
                                    widgets::tip(&ed_resp, "在文件管理中直接编辑");
                                    if dl_resp.hovered() {
                                        rp.rect_filled(dl_rect, CornerRadius::same(6), BG_MUTED_2);
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    rp.text(dl_rect.center(), Align2::CENTER_CENTER, ph::DOWNLOAD_SIMPLE, font_regular(14.5), if dl_resp.hovered() { BLUE } else { TEXT_3 });
                                }
                                if !interaction_busy {
                                    if loc_resp.clicked() {
                                        let target = if entry.is_dir { entry.path.clone() } else { ssh::parent_of_remote(&entry.path) };
                                        close_search = true;
                                        nav_target = Some(target);
                                    } else if ed_resp.clicked() && !entry.is_dir {
                                        open_editor_entry = Some(entry.clone());
                                    } else if dl_resp.clicked() && !entry.is_dir {
                                        download_entry = Some(entry.clone());
                                    } else if resp.clicked() {
                                        selected_new = if is_sel { None } else { Some(entry.path.clone()) };
                                    }
                                    if resp.double_clicked() {
                                        if entry.is_dir {
                                            close_search = true;
                                            nav_target = Some(entry.path.clone());
                                        } else {
                                            open_editor_entry = Some(entry.clone());
                                        }
                                    }
                                }
                            }
                            ui.add_space(8.0);
                        });
                }
            } else if !sftp_ready && sftp_err.is_none() {
                let lp = list_ui.painter_at(list_rect);
                widgets::paint_spinner(&lp, Pos2::new(list_rect.center().x, list_rect.center().y - 18.0), 19.0, 3.3, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
                lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 22.0), Align2::CENTER_CENTER, "正在初始化 SFTP 通道…", font_medium(13.0), TEXT_2);
                lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 44.0), Align2::CENTER_CENTER, "正在打开文件传输子系统，请稍候", font_regular(11.5), TEXT_3);
            } else if visible_entries.is_empty() {
                if loading {
                    let lp = list_ui.painter_at(list_rect);
                    widgets::paint_spinner(&lp, Pos2::new(list_rect.center().x, list_rect.center().y - 18.0), 19.0, 3.3, BLUE, alpha(BLUE, 28), ui.input(|i| i.time));
                    lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 22.0), Align2::CENTER_CENTER, "正在读取目录…", font_medium(13.0), TEXT_2);
                    lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 44.0), Align2::CENTER_CENTER, &path_now, font_regular(11.5), TEXT_3);
                } else if error.is_none() {
                    let c = list_rect.center();
                    let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 34.0), Vec2::splat(40.0));
                    list_ui.painter().rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                    list_ui.painter().text(tile.center(), Align2::CENTER_CENTER, ph::FOLDER_OPEN, font_regular(19.0), TEXT_3);
                    let (empty_title, empty_hint) = if entries.is_empty() {
                        ("这个目录是空的", "可以新建文件夹，或上传本地文件到这里")
                    } else {
                        ("该目录只有隐藏文件", "点击路径栏的眼睛按钮可显示隐藏文件，或拖拽本地文件到此处上传")
                    };
                    list_ui.painter().text(Pos2::new(c.x, c.y + 10.0), Align2::CENTER_CENTER, empty_title, font_medium(13.0), TEXT);
                    list_ui.painter().text(Pos2::new(c.x, c.y + 33.0), Align2::CENTER_CENTER, empty_hint, font_regular(11.8), TEXT_3);
                }
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("sftp_file_scroll")
                    .auto_shrink([false, false])
                    .show(&mut list_ui, |ui| {
                        let row_w = ui.available_width();
                        let row_h = 42.0;
                        for entry in &visible_entries {
                            let (rrect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                            let is_sel = selected_new.as_deref() == Some(entry.path.as_str());
                            let is_checked = checked_new.iter().any(|p| p == &entry.path);
                            let rp = ui.painter_at(rrect);
                            if is_sel {
                                rp.rect_filled(rrect, CornerRadius::same(0), BLUE_SOFT);
                                let bar = Rect::from_min_size(Pos2::new(rrect.left(), rrect.top() + 8.0), Vec2::new(2.0, rrect.height() - 16.0));
                                rp.rect_filled(bar, CornerRadius::same(1), BLUE);
                            } else if resp.hovered() && !list_busy {
                                rp.rect_filled(rrect, CornerRadius::same(0), BG_MUTED);
                            }
                            rp.line_segment([Pos2::new(rrect.left() + 12.0, rrect.bottom() - 0.5), Pos2::new(rrect.right() - 12.0, rrect.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));

                            // 批量选择复选框
                            let cb_rect = Rect::from_center_size(Pos2::new(rrect.left() + 22.0, rrect.center().y), Vec2::splat(15.0));
                            let cb_resp = ui.interact(cb_rect, ui.id().with(("sftp_row_cb", entry.path.as_str())), Sense::click());
                            if cb_resp.hovered() && !list_busy {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if is_checked {
                                rp.rect_filled(cb_rect, CornerRadius::same(3), BLUE);
                                rp.text(cb_rect.center(), Align2::CENTER_CENTER, ph::CHECK, font_bold(10.0), Color32::WHITE);
                            } else {
                                rp.rect(cb_rect, CornerRadius::same(3), BG_CARD, Stroke::new(1.0_f32, if cb_resp.hovered() { BLUE } else { BORDER_STRONG }), StrokeKind::Inside);
                            }

                            // 图标
                            let icon_at = Pos2::new(rrect.left() + 48.0, rrect.center().y);
                            if entry.is_dir {
                                rp.text(icon_at, Align2::CENTER_CENTER, if entry.is_symlink { ph::FOLDER_SIMPLE } else { ph::FOLDER }, font_regular(16.5), BLUE);
                            } else {
                                rp.text(icon_at, Align2::CENTER_CENTER, if entry.name.ends_with(".txt") || entry.name.ends_with(".log") || entry.name.ends_with(".md") { ph::FILE_TEXT } else { ph::FILE }, font_regular(16.5), TEXT_3);
                            }
                            let name_x = rrect.left() + 64.0;
                            let name_max = (name_right - 14.0) - name_x;
                            let name_text = crate::shell::truncate_text(ui, &entry.name, font_medium(12.8), name_max.max(56.0));
                            rp.text(Pos2::new(name_x, rrect.center().y), Align2::LEFT_CENTER, name_text, font_medium(12.8), TEXT);
                            if entry.is_symlink {
                                rp.text(Pos2::new(name_x + name_max + 4.0, rrect.center().y), Align2::LEFT_CENTER, "↗", font_regular(11.0), TEXT_4);
                            }
                            // 大小
                            let size_text = if entry.is_dir { "—".to_string() } else { format_bytes(entry.size) };
                            rp.text(Pos2::new(size_right, rrect.center().y), Align2::RIGHT_CENTER, size_text, font_mono(11.2), TEXT_3);
                            // 权限
                            if show_perm {
                                let perm = crate::shell::truncate_text(ui, &entry.permissions, font_mono(11.0), 88.0);
                                rp.text(Pos2::new(perm_left, rrect.center().y), Align2::LEFT_CENTER, perm, font_mono(11.0), TEXT_3);
                            }
                            // 时间
                            if show_time {
                                let mtime = crate::shell::truncate_text(ui, &entry.modified_text, font_regular(11.2), 104.0);
                                rp.text(Pos2::new(time_left, rrect.center().y), Align2::LEFT_CENTER, mtime, font_regular(11.2), TEXT_3);
                            }

                            // 操作按钮
                            let ax = ops_left + 20.0;
                            let edit_rect = Rect::from_center_size(Pos2::new(ax, rrect.center().y), Vec2::splat(26.0));
                            let download_rect = Rect::from_center_size(Pos2::new(ax + 30.0, rrect.center().y), Vec2::splat(26.0));
                            let rename_rect = Rect::from_center_size(Pos2::new(ax + 60.0, rrect.center().y), Vec2::splat(26.0));
                            let delete_rect = Rect::from_center_size(Pos2::new(ax + 90.0, rrect.center().y), Vec2::splat(26.0));
                            let ed_resp = ui.interact(edit_rect, ui.id().with(("sftp_edit", entry.path.as_str())), Sense::click());
                            let dl_resp = ui.interact(download_rect, ui.id().with(("sftp_dl", entry.path.as_str())), Sense::click());
                            let rn_resp = ui.interact(rename_rect, ui.id().with(("sftp_rn", entry.path.as_str())), Sense::click());
                            let rm_resp = ui.interact(delete_rect, ui.id().with(("sftp_rm", entry.path.as_str())), Sense::click());
                            if !entry.is_dir {
                                if ed_resp.hovered() {
                                    rp.rect_filled(edit_rect, CornerRadius::same(6), BG_MUTED_2);
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                rp.text(edit_rect.center(), Align2::CENTER_CENTER, ph::CODE_SIMPLE, font_regular(14.5), if ed_resp.hovered() { BLUE } else { TEXT_3 });
                                if dl_resp.hovered() {
                                    rp.rect_filled(download_rect, CornerRadius::same(6), BG_MUTED_2);
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                rp.text(download_rect.center(), Align2::CENTER_CENTER, ph::DOWNLOAD_SIMPLE, font_regular(14.5), if dl_resp.hovered() { BLUE } else { TEXT_3 });
                            }
                            if rn_resp.hovered() {
                                rp.rect_filled(rename_rect, CornerRadius::same(6), BG_MUTED_2);
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            rp.text(rename_rect.center(), Align2::CENTER_CENTER, ph::PENCIL_SIMPLE, font_regular(14.5), if rn_resp.hovered() { TEXT } else { TEXT_3 });
                            if rm_resp.hovered() {
                                rp.rect_filled(delete_rect, CornerRadius::same(6), RED_BG);
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            rp.text(delete_rect.center(), Align2::CENTER_CENTER, ph::TRASH, font_regular(14.5), if rm_resp.hovered() { RED } else { TEXT_3 });

                            let mut handled_cb = false;
                            if cb_resp.clicked() && !list_busy {
                                if let Some(pos) = checked_new.iter().position(|p| p == &entry.path) {
                                    checked_new.remove(pos);
                                } else {
                                    checked_new.push(entry.path.clone());
                                }
                                handled_cb = true;
                            }
                            if !list_busy && !handled_cb {
                                if rm_resp.clicked() {
                                    delete_entry = Some(entry.clone());
                                } else if rn_resp.clicked() {
                                    rename_entry = Some(entry.clone());
                                } else if ed_resp.clicked() && !entry.is_dir {
                                    open_editor_entry = Some(entry.clone());
                                } else if dl_resp.clicked() && !entry.is_dir {
                                    download_entry = Some(entry.clone());
                                } else if resp.clicked() {
                                    selected_new = if is_sel { None } else { Some(entry.path.clone()) };
                                }
                                if resp.double_clicked() {
                                    if entry.is_dir {
                                        close_search = true;
                                        nav_target = Some(entry.path.clone());
                                    } else {
                                        open_editor_entry = Some(entry.clone());
                                    }
                                }
                            }
                        }
                        ui.add_space(8.0);
                    });
                if loading {
                    widgets::loading_overlay(ui, list_rect, "正在读取目录…", &path_now);
                }
            }
            // 拖拽悬停提示层
            if hovering_files && sftp_ready && !list_busy && !searching && !showing_search {
                let lp = ui.painter_at(list_rect);
                lp.rect_filled(list_rect, CornerRadius::same(0), alpha(BLUE_SOFT, 235));
                let border = list_rect.shrink(10.0);
                lp.rect(border, CornerRadius::same(6), Color32::TRANSPARENT, Stroke::new(1.5_f32, BLUE), StrokeKind::Inside);
                lp.text(Pos2::new(list_rect.center().x, list_rect.center().y - 16.0), Align2::CENTER_CENTER, ph::CLOUD_ARROW_UP, font_regular(26.0), BLUE);
                lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 20.0), Align2::CENTER_CENTER, "松开鼠标上传到当前目录", font_medium(13.5), BLUE_DARK);
                let sub = crate::shell::truncate_text(ui, &path_now, font_mono(11.2), left_w - 80.0);
                lp.text(Pos2::new(list_rect.center().x, list_rect.center().y + 42.0), Align2::CENTER_CENTER, sub, font_mono(11.2), TEXT_2);
            }
            if self.sftp.selected != selected_new {
                self.sftp.selected = selected_new.clone();
            }
            if self.sftp.checked != checked_new {
                self.sftp.checked = checked_new.clone();
            }
            if self.sftp.search_query != search_query_edit {
                self.sftp.search_query = search_query_edit.clone();
            }

            // 状态栏
            let srect = Rect::from_min_max(Pos2::new(card.left() + 1.0, card.bottom() - 30.0), Pos2::new(card.right() - 1.0, card.bottom() - 1.0));
            p.rect_filled(srect, CornerRadius { nw: 0, ne: 0, sw: 9, se: 9 }, BG_MUTED);
            p.line_segment([Pos2::new(srect.left(), srect.top() + 0.5), Pos2::new(srect.right(), srect.top() + 0.5)], Stroke::new(1.0_f32, BORDER));
            let dir_count = visible_entries.iter().filter(|e| e.is_dir).count();
            let file_count = visible_entries.len().saturating_sub(dir_count);
            let sy = srect.center().y;
            let mut info = if showing_search {
                if searching {
                    format!("正在搜索「{}」…", search_last)
                } else if search_error.is_some() {
                    format!("搜索「{}」失败", search_last)
                } else {
                    format!(
                        "搜索「{}」· {} 个匹配{}",
                        search_last,
                        search_results.len(),
                        if search_truncated { " · 结果已截断" } else { "" }
                    )
                }
            } else {
                let mut base = format!("{dir_count} 个文件夹 · {file_count} 个文件");
                if !self.sftp.show_hidden && hidden_count > 0 {
                    base.push_str(&format!(" · {hidden_count} 个隐藏"));
                }
                if !checked_new.is_empty() {
                    base.push_str(&format!("  ·  已勾选 {} 项", checked_new.len()));
                } else if let Some(sel) = &selected_new {
                    let name = sel.rsplit('/').next().unwrap_or(sel.as_str());
                    base.push_str(&format!("  ·  已选择：{name}"));
                }
                base
            };
            let right_hint = if showing_search { "双击文件夹进入 · 双击文件编辑 · 点击定位打开目录" } else { "双击文件夹进入 · 双击文件编辑 · 点击下载另存" };
            if left_w >= 640.0 {
                info = crate::shell::truncate_text(ui, &info, font_regular(11.2), left_w - 320.0);
                p.text(Pos2::new(srect.left() + 14.0, sy), Align2::LEFT_CENTER, info, font_regular(11.2), TEXT_3);
                p.text(Pos2::new(srect.right() - 14.0, sy), Align2::RIGHT_CENTER, right_hint, font_regular(11.0), TEXT_4);
            } else {
                let info = crate::shell::truncate_text(ui, &info, font_regular(11.2), left_w - 30.0);
                p.text(Pos2::new(srect.left() + 14.0, sy), Align2::LEFT_CENTER, info, font_regular(11.2), TEXT_3);
            }

            if editor_visible {
                let host_label = session_info
                    .as_ref()
                    .map(|c| format!("{} · {}", c.1, c.2))
                    .unwrap_or_else(|| format!("SSH #{sid}"));
                let (evs, toggle_queue) = render_remote_editor_pane(&mut self.editor, ui, right_w, panel_h, sid, &host_label);
                if toggle_queue {
                    switch_to_queue = true;
                }
                editor_events.extend(evs);
            } else {
                // ================= 右侧传输队列 =================
                let (qcard, _) = ui.allocate_exact_size(Vec2::new(right_w, panel_h), Sense::hover());
                let qp = ui.painter_at(qcard);
                qp.rect(qcard, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                let qh = Rect::from_min_size(qcard.min, Vec2::new(right_w, 50.0));
                qp.text(Pos2::new(qh.left() + 16.0, qh.center().y), Align2::LEFT_CENTER, "传输队列", font_medium(13.5), TEXT);
                let running_count = self.transfers.iter().filter(|t| matches!(t.state, TransferState::Running)).count();
                if running_count > 0 {
                    let label = format!("{running_count} 个进行中");
                    widgets::paint_spinner(&qp, Pos2::new(qh.left() + 92.0, qh.center().y), 4.6, 1.5, BLUE, alpha(BLUE, 45), ui.input(|i| i.time));
                    qp.text(Pos2::new(qh.left() + 102.0, qh.center().y), Align2::LEFT_CENTER, label, font_regular(11.0), TEXT_3);
                }
                let clear_rect = Rect::from_min_size(Pos2::new(qcard.right() - 14.0 - 30.0, qh.center().y - 15.0), Vec2::new(30.0, 30.0));
                let clear_resp = ui.interact(clear_rect, ui.id().with("sftp_clear_transfers"), Sense::click());
                if clear_resp.hovered() {
                    qp.rect_filled(clear_rect, CornerRadius::same(4), BG_MUTED);
                }
                qp.text(clear_rect.center(), Align2::CENTER_CENTER, ph::BROOM, font_regular(16.0), if clear_resp.hovered() { TEXT } else { TEXT_3 });
                widgets::tip(&clear_resp, "清除已结束的任务");
                if clear_resp.clicked() {
                    clear_done = true;
                }
                let folder_rect = Rect::from_min_size(Pos2::new(clear_rect.left() - 6.0 - 30.0, qh.center().y - 15.0), Vec2::new(30.0, 30.0));
                let folder_resp = ui.interact(folder_rect, ui.id().with("sftp_open_downloads"), Sense::click());
                if folder_resp.hovered() {
                    qp.rect_filled(folder_rect, CornerRadius::same(4), BG_MUTED);
                }
                qp.text(folder_rect.center(), Align2::CENTER_CENTER, ph::FOLDER_OPEN, font_regular(16.0), if folder_resp.hovered() { TEXT } else { TEXT_3 });
                widgets::tip(&folder_resp, "在系统文件管理器中打开下载目录");
                if folder_resp.clicked() {
                    open_downloads = true;
                }
                if remote_tabs_count > 0 {
                    let ed_rect = Rect::from_min_size(Pos2::new(folder_rect.left() - 6.0 - 30.0, qh.center().y - 15.0), Vec2::new(30.0, 30.0));
                    let ed_resp = ui.interact(ed_rect, ui.id().with("sftp_open_editor_panel"), Sense::click());
                    if ed_resp.hovered() {
                        qp.rect_filled(ed_rect, CornerRadius::same(4), BG_MUTED);
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    qp.text(ed_rect.center(), Align2::CENTER_CENTER, ph::CODE_SIMPLE, font_regular(16.0), if ed_resp.hovered() { BLUE_DARK } else { TEXT_3 });
                    widgets::tip(&ed_resp, &format!("返回远端文件编辑（已打开 {remote_tabs_count} 个文件）"));
                    if ed_resp.clicked() {
                        switch_to_editor = true;
                    }
                }
                qp.line_segment([Pos2::new(qh.left(), qh.bottom() - 0.5), Pos2::new(qh.right(), qh.bottom() - 0.5)], Stroke::new(1.0_f32, BORDER));

                let qlist_rect = Rect::from_min_max(Pos2::new(qcard.left() + 1.0, qh.bottom()), Pos2::new(qcard.right() - 1.0, qcard.bottom() - 1.0));
                if self.transfers.is_empty() {
                    let c = qlist_rect.center();
                    let tile = Rect::from_center_size(Pos2::new(c.x, c.y - 32.0), Vec2::splat(40.0));
                    qp.rect(tile, CornerRadius::same(6), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
                    qp.text(tile.center(), Align2::CENTER_CENTER, ph::CLOUD_ARROW_DOWN, font_regular(19.0), TEXT_3);
                    qp.text(Pos2::new(c.x, c.y + 10.0), Align2::CENTER_CENTER, "暂无传输任务", font_medium(13.2), TEXT);
                    let sub = crate::shell::truncate_text(ui, "上传与下载的文件会出现在这里", font_regular(11.5), right_w - 40.0);
                    qp.text(Pos2::new(c.x, c.y + 32.0), Align2::CENTER_CENTER, sub, font_regular(11.5), TEXT_3);
                } else {
                    let transfers = self.transfers.clone();
                    let mut q_ui = ui.new_child(
                        UiBuilder::new()
                            .id_salt("sftp_queue_area")
                            .max_rect(qlist_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    q_ui.set_clip_rect(qlist_rect);
                    egui::ScrollArea::vertical()
                        .id_salt("sftp_queue_scroll")
                        .auto_shrink([false, false])
                        .show(&mut q_ui, |ui| {
                            ui.add_space(8.0);
                            for t in &transfers {
                                let iw = ui.available_width() - 20.0;
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(iw, 94.0), Sense::hover());
                                let ip = ui.painter_at(rect);
                                let (border, state_fg, state_bg, bar_color) = match &t.state {
                                    TransferState::Running => (BLUE_TINT, BLUE_DARK, BLUE_SOFT, BLUE),
                                    TransferState::Done => (BORDER, GREEN_DARK, GREEN_BG, GREEN),
                                    TransferState::Failed(_) => (alpha(RED, 90), RED_DARK, RED_BG, RED),
                                };
                                ip.rect(rect, CornerRadius::same(8), BG_MUTED, Stroke::new(1.0_f32, border), StrokeKind::Inside);
                                let is_up = t.direction == "上传";
                                let icon = if is_up { ph::UPLOAD_SIMPLE } else { ph::DOWNLOAD_SIMPLE };
                                let icon_rect = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.top() + 10.0), Vec2::splat(26.0));
                                ip.rect_filled(icon_rect, CornerRadius::same(7), Color32::WHITE);
                                ip.text(icon_rect.center(), Align2::CENTER_CENTER, icon, font_regular(14.5), bar_color);
                                let name_text = crate::shell::truncate_text(ui, &t.name, font_medium(12.2), iw - 118.0);
                                ip.text(Pos2::new(icon_rect.right() + 8.0, icon_rect.center().y - 7.0), Align2::LEFT_CENTER, name_text, font_medium(12.2), TEXT);
                                ip.text(Pos2::new(icon_rect.right() + 8.0, icon_rect.center().y + 8.5), Align2::LEFT_CENTER, format!("{} · {}", t.direction, format_bytes(t.total)), font_regular(10.4), TEXT_3);
                                let state_label = match &t.state {
                                    TransferState::Running => "进行中",
                                    TransferState::Done => "已完成",
                                    TransferState::Failed(_) => "失败",
                                };
                                let tw = ui.fonts(|f| f.layout_no_wrap(state_label.to_string(), font_medium(10.2), state_fg).size().x);
                                let is_running = matches!(t.state, TransferState::Running);
                                let sw = tw + if is_running { 28.0 } else { 12.0 };
                                let sr = Rect::from_min_size(Pos2::new(rect.right() - 8.0 - sw, rect.top() + 12.0), Vec2::new(sw, 18.0));
                                ip.rect_filled(sr, CornerRadius::same(5), state_bg);
                                if is_running {
                                    widgets::paint_spinner(&ip, Pos2::new(sr.left() + 10.0, sr.center().y), 4.0, 1.5, state_fg, alpha(state_fg, 40), ui.input(|i| i.time));
                                    ip.text(Pos2::new(sr.left() + 18.0, sr.center().y), Align2::LEFT_CENTER, state_label, font_medium(10.2), state_fg);
                                } else {
                                    ip.text(sr.center(), Align2::CENTER_CENTER, state_label, font_medium(10.2), state_fg);
                                }
                                // 进度条（数值变化平滑过渡）
                                let bar = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.top() + 46.0), Vec2::new(iw - 20.0, 5.0));
                                ip.rect_filled(bar, CornerRadius::same(3), BG_MUTED_2);
                                let frac = if t.total > 0 { (t.done as f32 / t.total as f32).clamp(0.0, 1.0) } else if matches!(t.state, TransferState::Done) { 1.0 } else { 0.0 };
                                let disp_frac = ui.ctx().animate_value_with_time(ui.id().with(("transfer_progress", t.id)), frac, 0.20);
                                if disp_frac > 0.0 {
                                    let fill = Rect::from_min_size(bar.min, Vec2::new((bar.width() * disp_frac).clamp(2.0, bar.width()), bar.height()));
                                    ip.rect_filled(fill, CornerRadius::same(3), bar_color);
                                }
                                // 底部信息
                                let info_left = if matches!(t.state, TransferState::Running) {
                                    format!("{} / {}", format_bytes(t.done), format_bytes(t.total))
                                } else {
                                    format_bytes(t.done)
                                };
                                ip.text(Pos2::new(rect.left() + 10.0, rect.top() + 62.0), Align2::LEFT_CENTER, info_left, font_mono(10.4), TEXT_3);
                                if matches!(t.state, TransferState::Running) {
                                    ip.text(Pos2::new(rect.right() - 10.0, rect.top() + 62.0), Align2::RIGHT_CENTER, format_rate(t.speed_bps), font_mono(10.4), BLUE_DARK);
                                }
                                let detail = match &t.state {
                                    TransferState::Done => format!("已保存至 {}", t.local_path),
                                    TransferState::Failed(e) => e.clone(),
                                    TransferState::Running => format!("{}  →  {}", t.remote_path, t.local_path),
                                };
                                let detail = crate::shell::truncate_text(ui, &detail, font_regular(10.0), iw - 20.0);
                                ip.text(Pos2::new(rect.left() + 10.0, rect.top() + 78.0), Align2::LEFT_CENTER, detail, font_regular(10.0), if matches!(t.state, TransferState::Failed(_)) { RED_DARK } else { TEXT_4 });
                            }
                            ui.add_space(8.0);
                        });
                }            }
        });

        if clear_done {
            self.transfers.retain(|t| matches!(t.state, TransferState::Running));
        }
        if open_downloads {
            self.open_downloads_dir();
        }
        if switch_to_queue {
            self.sftp.editor_open = false;
        }
        if switch_to_editor {
            self.sftp.editor_open = true;
        }
        for ev in editor_events {
            match ev {
                EditorEvent::Save => {
                    self.save_active_editor_tab();
                }
                EditorEvent::CloseTab(id) => {
                    let info = self
                        .editor
                        .tabs
                        .iter()
                        .find(|t| t.id == id)
                        .map(|t| (t.name.clone(), t.modified(), t.remote.is_some()));
                    match info {
                        Some((name, true, remote)) => {
                            let message = if remote {
                                format!("「{}」有尚未保存到远端的修改，仍要关闭吗？", name)
                            } else {
                                format!("「{}」有尚未保存的修改，仍要关闭吗？", name)
                            };
                            self.modal = Some(Modal::Confirm {
                                title: "关闭未保存的文件".into(),
                                message,
                                confirm_label: "放弃修改并关闭".into(),
                                danger: true,
                                action: ConfirmAction::EditorCloseTab(id),
                            });
                        }
                        Some((_, false, _)) => {
                            self.editor.close_tab(id);
                        }
                        None => {}
                    }
                }
                EditorEvent::Toast(kind, msg) => self.toast(kind, msg),
                _ => {}
            }
        }
        if let Some(entry) = open_editor_entry {
            self.sftp_open_in_editor(sid, &entry);
        }
        if toggle_search {
            if self.sftp.search_open {
                self.sftp_close_search();
            } else {
                self.sftp.search_open = true;
                self.sftp.focus_search_once = true;
            }
        }
        if close_search {
            self.sftp_close_search();
        }
        if start_search {
            self.sftp.search_open = true;
            self.sftp.search_query = search_query_edit.clone();
            self.sftp.checked.clear();
            self.sftp_start_search();
        }
        if batch_clear {
            self.sftp.checked.clear();
        }
        if batch_download {
            let selected_entries: Vec<RemoteEntry> = entries
                .iter()
                .filter(|e| checked_new.iter().any(|p| p == &e.path))
                .cloned()
                .collect();
            let files: Vec<RemoteEntry> = selected_entries.iter().filter(|e| !e.is_dir).cloned().collect();
            let skipped = selected_entries.len().saturating_sub(files.len());
            for entry in &files {
                self.start_download(sid, entry);
            }
            self.sftp.checked.clear();
            if !files.is_empty() {
                let extra = if skipped > 0 { format!("（已跳过 {skipped} 个文件夹）") } else { String::new() };
                self.toast(NoticeKind::Info, format!("已添加 {} 个批量下载任务{extra}", files.len()));
            } else if skipped > 0 {
                self.toast(NoticeKind::Info, "仅选择了文件夹；批量下载只处理文件，请进入文件夹后选择文件");
            }
        }
        if batch_delete {
            let selected_entries: Vec<RemoteEntry> = entries
                .iter()
                .filter(|e| checked_new.iter().any(|p| p == &e.path))
                .cloned()
                .collect();
            let items: Vec<(String, bool)> = selected_entries.iter().map(|e| (e.path.clone(), e.is_dir)).collect();
            if !items.is_empty() {
                let names: Vec<String> = selected_entries.iter().take(4).map(|e| format!("{}{}", e.name, if e.is_dir { "/" } else { "" })).collect();
                let more = if selected_entries.len() > 4 { format!(" 等共 {} 项", selected_entries.len()) } else { String::new() };
                self.modal = Some(Modal::Confirm {
                    title: "批量删除远端项目".into(),
                    message: format!(
                        "确定要删除以下 {} 个远端项目吗？\n\n{}{}\n\n文件夹只会尝试删除空目录；非空目录与无权限的项目会删除失败并在完成后提示。此操作无法撤销。",
                        selected_entries.len(),
                        names.join("、"),
                        more
                    ),
                    confirm_label: format!("删除 {} 项", selected_entries.len()),
                    danger: true,
                    action: ConfirmAction::SftpDeleteMany { items },
                });
            }
        }
        if let Some(target) = nav_target {
            self.sftp_close_search();
            self.sftp_list(&target);
        } else if do_refresh {
            self.sftp_refresh_current();
        }
        if open_mkdir {
            self.modal = Some(Modal::SftpMkdir { dir: self.sftp.path.clone(), name: String::new(), error: None });
        }
        if open_upload {
            self.modal = Some(Modal::SftpUpload { remote_dir: self.sftp.path.clone(), local_path: String::new(), error: None });
        }
        if open_upload_dir {
            self.modal = Some(Modal::SftpUploadDir { local_dir: String::new(), error: None });
        }
        if open_archive {
            let base = entries
                .iter()
                .find(|e| checked_new.iter().any(|p| p == &e.path) || selected.as_deref() == Some(e.path.as_str()))
                .map(|e| e.name.clone())
                .unwrap_or_else(|| "archive".into());
            let default_name = format!("{}.tar.gz", base.trim_end_matches('/').replace(' ', "_"));
            self.modal = Some(Modal::SftpArchive { name: default_name, error: None });
        }
        if open_chmod {
            self.modal = Some(Modal::SftpChmod { mode: "644".into(), recursive: false, error: None });
        }
        if let Some(entry) = extract_target {
            if let Some(h) = self.sessions.iter().find(|s| s.id == sid).and_then(|s| s.shared.as_ref()).and_then(|sh| sh.handle()) {
                let name_l = entry.name.to_lowercase();
                let q = entry.path.replace('\'', "'\\''");
                let dir_q = self.sftp.path.replace('\'', "'\\''");
                let cmd = if name_l.ends_with(".zip") {
                    format!("unzip -o '{}' -d '{}' 2>&1", q, dir_q)
                } else {
                    format!("tar -xf '{}' -C '{}' 2>&1", q, dir_q)
                };
                ssh::run_remote_action(&self.rt.handle(), h, sid, "sftp", cmd, format!("已解压 {}", entry.name), 120, self.events_tx.clone(), self.ctx.clone());
                self.sftp.op_pending = Some(format!("正在解压 {}…", entry.name));
            }
        }
        if !sha_targets.is_empty() {
            let rid = self.log_req_seq;
            self.log_req_seq += 1;
            let paths: Vec<String> = sha_targets.iter().map(|e| e.path.clone()).collect();
            let subtitle = format!("SFTP SHA256 · {} 项", paths.len());
            if self.sftp_send(sid, SftpCmd::Sha256 { request_id: rid.clone(), paths }) {
                self.modal = Some(Modal::LogViewer { request_id: rid, title: "校验和（SHA256）".into(), subtitle, content: None, error: None });
            } else {
                self.toast(NoticeKind::Error, "SFTP 通道尚未就绪，无法计算校验和");
            }
        }
        if let Some(entry) = preview_target {
            let lower = entry.name.to_lowercase();
            if lower.ends_with(".pdf") {
                let local = self.store.downloads_dir.join(&entry.name);
                let local_str = local.to_string_lossy().to_string();
                let tid = self.next_transfer_id;
                self.next_transfer_id += 1;
                if self.sftp_send(sid, SftpCmd::Download { transfer_id: tid, remote: entry.path.clone(), local: local_str.clone(), name: entry.name.clone(), size_hint: entry.size }) {
                    self.transfers.insert(0, TransferItem {
                        id: tid, session_id: sid, name: entry.name.clone(), direction: "下载".into(),
                        local_path: local_str.clone(), remote_path: entry.path.clone(),
                        total: entry.size, done: 0, state: TransferState::Running, speed_bps: 0.0, message: "下载后自动打开 PDF...".into(),
                    });
                    self.sftp.pending_preview = Some((entry.name.clone(), local_str));
                    self.toast(NoticeKind::Info, format!("正在下载 {} 以便预览 PDF", entry.name));
                } else {
                    self.toast(NoticeKind::Error, "SFTP 通道尚未就绪，无法预览");
                }
            } else {
                let rid = self.log_req_seq;
                self.log_req_seq += 1;
                if self.sftp_send(sid, SftpCmd::Preview { request_id: rid, path: entry.path.clone() }) {
                    self.sftp.op_pending = Some(format!("正在加载预览 {}…", entry.name));
                } else {
                    self.toast(NoticeKind::Error, "SFTP 通道尚未就绪，无法预览");
                }
            }
        }
        if let Some(entry) = download_dir_target {
            let local = self.store.downloads_dir.join(&entry.name);
            let local_str = local.to_string_lossy().to_string();
            let tid = self.next_transfer_id;
            self.next_transfer_id += 1;
            if self.sftp_send(sid, SftpCmd::DownloadDir { transfer_id: tid, remote: entry.path.clone(), local: local_str.clone(), name: entry.name.clone() }) {
                self.transfers.insert(0, TransferItem {
                    id: tid, session_id: sid, name: format!("{}/", entry.name), direction: "下载".into(),
                    local_path: local_str, remote_path: entry.path.clone(),
                    total: 0, done: 0, state: TransferState::Running, speed_bps: 0.0, message: "正在递归下载目录...".into(),
                });
                self.sftp.op_pending = Some(format!("正在递归下载目录 {}…", entry.name));
            } else {
                self.toast(NoticeKind::Error, "SFTP 通道尚未就绪，无法下载目录");
            }
        }
        if open_goto {
            self.modal = Some(Modal::SftpGoto { path: self.sftp.path.clone(), error: None });
        }
        if let Some(entry) = rename_entry {
            self.modal = Some(Modal::SftpRename { old_path: entry.path, new_name: entry.name, error: None });
        }
        if let Some(entry) = delete_entry {
            let kind = if entry.is_dir { "文件夹" } else { "文件" };
            self.modal = Some(Modal::Confirm {
                title: format!("删除{kind}"),
                message: format!("确定要删除远端{kind}「{}」吗？\n\n将尝试{}「{}」。\n\n此操作无法撤销。", entry.name, if entry.is_dir { "删除空目录" } else { "永久删除文件" }, entry.path),
                confirm_label: format!("删除{kind}"),
                danger: true,
                action: ConfirmAction::SftpDelete { path: entry.path, is_dir: entry.is_dir },
            });
        }
        if let Some(entry) = download_entry {
            self.start_download(sid, &entry);
        }
    }

    fn sftp_open_in_editor(&mut self, sid: u64, entry: &RemoteEntry) {
        if entry.is_dir {
            return;
        }
        if self.editor.remote_opening.is_some() {
            self.toast(NoticeKind::Info, "正在读取另一个远端文件，请稍候再打开");
            return;
        }
        self.editor.scope = EditorScope::Remote;
        self.editor.remote_session = Some(sid);
        if !self.sftp.path.is_empty() {
            self.editor.remote_path = self.sftp.path.clone();
        }
        self.sftp.editor_open = true;
        self.editor_remote_open(sid, entry.path.clone());
    }

    fn start_download(&mut self, sid: u64, entry: &RemoteEntry) {
        if !self.sftp_send_ready(sid) {
            return;
        }
        let local = self.store.downloads_dir.join(&entry.name);
        let local_str = local.to_string_lossy().to_string();
        let tid = self.next_transfer_id;
        self.next_transfer_id += 1;
        let item = TransferItem {
            id: tid,
            session_id: sid,
            name: entry.name.clone(),
            direction: "下载".into(),
            local_path: local_str.clone(),
            remote_path: entry.path.clone(),
            total: entry.size,
            done: 0,
            state: TransferState::Running,
            speed_bps: 0.0,
            message: String::new(),
        };
        let cmd = SftpCmd::Download {
            transfer_id: tid,
            remote: entry.path.clone(),
            local: local_str,
            name: entry.name.clone(),
            size_hint: entry.size,
        };
        if self.sftp_send(sid, cmd) {
            self.transfers.insert(0, item);
            if self.transfers.len() > 30 {
                self.transfers.truncate(30);
            }
            self.toast(NoticeKind::Info, format!("已开始下载 {} 到 downloads/", entry.name));
        } else {
            self.toast(NoticeKind::Error, "SFTP 通道尚未就绪，无法下载");
        }
    }

    fn sftp_send_ready(&self, sid: u64) -> bool {
        self.sessions.iter().any(|s| s.id == sid && s.is_connected())
    }
}