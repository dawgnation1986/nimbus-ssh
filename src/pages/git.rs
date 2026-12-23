use super::*;
use crate::app::*;
use crate::events::NoticeKind;
use crate::models::*;
use crate::remote_ops::GitSnapshot;
use crate::ssh;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{self, Color32, CornerRadius, Sense, Stroke, StrokeKind, Ui, Vec2};
use egui_phosphor::regular as ph;

fn git_card(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
        ui.set_width(width);
        widgets::card(12).show(ui, |ui| {
            ui.set_width((width - 24.0).max(40.0));
            add(ui);
        });
    });
}

#[derive(Default)]
pub struct GitState {
    pub session_id: Option<u64>,
    pub repo_path: String,
    pub snapshot: Option<GitSnapshot>,
    pub loading: bool,
    pub error: Option<String>,
    pub pending: Option<String>,
    pub commit_message: String,
    pub diff_req: Option<u64>,
    pub diff_path: Option<String>,
    pub diff_content: Option<String>,
    pub diff_loading: bool,
    pub diff_error: Option<String>,
    pub selected_file: Option<String>,
    pub force_refresh: bool,
}

pub fn open_local_with_default_app(path: &str) {
    if path.trim().is_empty() { return; }
    let p = std::path::Path::new(path);
    if !p.exists() { return; }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", path]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

impl App {
    pub fn sync_git(&mut self) {
        if self.git.session_id.is_none() {
            let picked = self
                .active_session
                .filter(|id| self.sessions.iter().any(|s| s.id == *id && s.is_connected() && s.kind == SessionKind::Ssh))
                .or_else(|| self.sessions.iter().find(|s| s.is_connected() && s.kind == SessionKind::Ssh).map(|s| s.id));
            if let Some(sid) = picked {
                self.git.session_id = Some(sid);
                self.git.snapshot = None;
            }
        }
        let Some(sid) = self.git.session_id else { return };
        let Some(session) = self.sessions.iter().find(|s| s.id == sid && s.is_connected() && s.kind == SessionKind::Ssh) else { return };
        if self.git.loading { return; }
        if !self.git.force_refresh && (self.git.snapshot.is_some() || self.git.error.is_some()) { return; }
        let handle = match session.shared.as_ref().and_then(|s| s.handle.lock().unwrap().clone()) {
            Some(h) => h,
            None => return,
        };
        self.git.loading = true;
        self.git.force_refresh = false;
        self.git.error = None;
        let repo = if self.git.repo_path.trim().is_empty() { "~".to_string() } else { self.git.repo_path.trim().to_string() };
        ssh::fetch_git_status(&self.rt.handle(), handle, sid, repo, self.events_tx.clone(), self.ctx.clone());
    }

    pub fn refresh_git(&mut self) {
        self.git.force_refresh = true;
        self.sync_git();
    }

    fn git_handle(&self) -> Option<(u64, ssh::SshHandle)> {
        let sid = self.git.session_id?;
        let session = self.sessions.iter().find(|s| s.id == sid && s.is_connected() && s.kind == SessionKind::Ssh)?;
        let h = session.shared.as_ref()?.handle.lock().unwrap().clone()?;
        Some((sid, h))
    }

    fn git_run(&mut self, verb: &str, arg: &str, label: &str) {
        let Some((sid, handle)) = self.git_handle() else {
            self.toast(NoticeKind::Error, "请先连接一台 SSH 主机");
            return;
        };
        let repo = if self.git.repo_path.trim().is_empty() { "~".to_string() } else { self.git.repo_path.trim().to_string() };
        self.git.pending = Some(label.to_string());
        self.git.error = None;
        ssh::git_action(&self.rt.handle(), handle, sid, repo, verb.to_string(), arg.to_string(), self.events_tx.clone(), self.ctx.clone());
    }

    fn git_open_diff(&mut self, path: &str, staged: bool, untracked: bool) {
        let Some((sid, handle)) = self.git_handle() else { return };
        let repo = if self.git.repo_path.trim().is_empty() { "~".to_string() } else { self.git.repo_path.trim().to_string() };
        let req = self.log_req_seq;
        self.log_req_seq += 1;
        self.git.diff_req = Some(req);
        self.git.diff_path = Some(path.to_string());
        self.git.diff_loading = true;
        self.git.diff_error = None;
        self.git.diff_content = None;
        ssh::fetch_git_diff(&self.rt.handle(), handle, req, sid, repo, path.to_string(), staged, untracked, self.events_tx.clone(), self.ctx.clone());
    }

    pub fn page_git(&mut self, ui: &mut Ui) {
        self.sync_git();
        page_header(ui, "Git 面板", Page::Git.subtitle(), |ui| {
            if widgets::btn(ui, "刷新状态", Some(ph::ARROWS_CLOCKWISE), BtnKind::Secondary, BtnSize::Sm, !self.git.loading).clicked() {
                self.refresh_git();
            }
        });
        ui.add_space(4.0);

        // 会话与仓库路径
        let ssh_sessions: Vec<(u64, String)> = self
            .sessions
            .iter()
            .filter(|s| s.kind == SessionKind::Ssh && s.is_connected())
            .map(|s| (s.id, s.title.clone()))
            .collect();
        let mut need_refresh = false;
        let card = git_card(ui, ui.available_width(), |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("目标主机").font(font_medium(12.0)).color(TEXT_2));
                let cur_text = self
                    .git
                    .session_id
                    .and_then(|id| ssh_sessions.iter().find(|(sid, _)| *sid == id).map(|(_, l)| l.clone()))
                    .unwrap_or_else(|| {
                        if self.git.session_id.is_some() { "会话已断开".into() } else { "选择已连接的 SSH 会话".into() }
                    });
                egui::ComboBox::from_id_salt("git_session_combo")
                    .width(230.0)
                    .selected_text(cur_text)
                    .show_ui(ui, |ui| {
                        for (sid, label) in &ssh_sessions {
                            if ui.selectable_label(self.git.session_id == Some(*sid), label).clicked() {
                                self.git.session_id = Some(*sid);
                                self.git.snapshot = None;
                                self.git.error = None;
                                self.git.selected_file = None;
                                self.git.diff_path = None;
                                self.git.diff_content = None;
                                need_refresh = true;
                            }
                        }
                    });
                ui.add_space(8.0);
                ui.label(egui::RichText::new("仓库路径").font(font_medium(12.0)).color(TEXT_2));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.git.repo_path)
                        .desired_width(300.0)
                        .hint_text("留空使用远端主目录，例如 /srv/app")
                        .font(font_mono(12.0))
                        .margin(egui::Margin::symmetric(10, 7)),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.git.snapshot = None;
                    self.git.error = None;
                    need_refresh = true;
                }
                if widgets::btn(ui, "读取仓库", Some(ph::FOLDER_OPEN), BtnKind::Primary, BtnSize::Sm, self.git.session_id.is_some() && !self.git.loading).clicked() {
                    self.git.snapshot = None;
                    self.git.error = None;
                    self.git.selected_file = None;
                    self.git.diff_path = None;
                    self.git.diff_content = None;
                    need_refresh = true;
                }
                if self.git.session_id.is_none() && ssh_sessions.is_empty() {
                    ui.label(egui::RichText::new("请先在终端连接一台 SSH 主机").font(font_regular(11.5)).color(TEXT_3));
                }
            });
        });
        let _ = card;
        if need_refresh {
            self.git.loading = false;
            self.refresh_git();
        }
        ui.add_space(12.0);

        if self.git.session_id.is_none() {
            empty_card(ui, 380.0, ph::GIT_BRANCH, "尚未选择 Git 主机", "连接 SSH 主机并打开本页面后，可查看远端仓库的分支、工作区变更、提交记录，并执行暂存、提交、拉取与推送。", |ui| {
                if widgets::btn(ui, "前往终端会话", Some(ph::TERMINAL_WINDOW), BtnKind::Primary, BtnSize::Md, true).clicked() {
                    self.navigate(Page::Terminal);
                }
            });
            return;
        }

        if let Some(err) = &self.git.error {
            let err = err.clone();
            ui.label(egui::RichText::new(&err).font(font_regular(12.0)).color(RED_DARK));
            ui.add_space(8.0);
        }
        if self.git.loading && self.git.snapshot.is_none() {
            git_card(ui, ui.available_width(), |ui| {
                ui.horizontal(|ui| {
                    widgets::spinner(ui, 14.0, BLUE);
                    ui.label(egui::RichText::new("正在读取远端 Git 仓库状态...").font(font_regular(12.0)).color(TEXT_3));
                });
            });
            return;
        }
        let Some(snap) = self.git.snapshot.clone() else {
            return;
        };

        let w = ui.available_width();
        let gap = 14.0;
        let cw = (w - gap * 3.0) / 4.0;
        let root_short = {
            let chars: Vec<char> = snap.root.chars().collect();
            if chars.len() > 13 { format!("…{}", chars[chars.len() - 11..].iter().collect::<String>()) } else { snap.root.clone() }
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            stat_card(ui, cw, 92.0, ph::GIT_BRANCH, "当前分支", if snap.branch.is_empty() { "-" } else { &snap.branch }, &format!("领先 {} · 落后 {}", if snap.ahead.is_empty() { "0" } else { &snap.ahead }, if snap.behind.is_empty() { "0" } else { &snap.behind }), BLUE, BLUE_SOFT);
            stat_card(ui, cw, 92.0, ph::PENCIL_SIMPLE, "工作区变更", &format!("{}", snap.files.len()), &format!("{} 已暂存", snap.files.iter().filter(|f| f.staged).count()), AMBER, AMBER_BG);
            stat_card(ui, cw, 92.0, ph::CLOCK_COUNTER_CLOCKWISE, "最近提交", &format!("{}", snap.commits.len()), "最近 15 条记录", INDIGO, alpha(INDIGO, 20));
            stat_card(ui, cw, 92.0, ph::FOLDER_OPEN, "仓库根目录", &root_short, "git rev-parse --show-toplevel", GREEN_DARK, GREEN_BG);
        });
        ui.add_space(14.0);

        let left_w = (w * 0.38).clamp(320.0, 480.0);
        let right_w = w - left_w - 14.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            // 左列：变更文件 + 提交
            ui.vertical(|ui| {
                ui.set_width(left_w);
                let files = snap.files.clone();
                git_card(ui, left_w, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("工作区变更").font(font_bold(13.5)).color(TEXT));
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(format!("{} 项", files.len())).font(font_regular(11.5)).color(TEXT_3));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::btn(ui, "暂存全部", Some(ph::PLUS), BtnKind::Secondary, BtnSize::Sm, !files.is_empty() && self.git.pending.is_none()).clicked() {
                                self.git_run("stage_all", "", "暂存全部");
                            }
                        });
                    });
                    ui.add_space(6.0);
                    if files.is_empty() {
                        ui.label(egui::RichText::new("工作区干净，没有待提交的更改").font(font_regular(12.0)).color(TEXT_3));
                    } else {
                        egui::ScrollArea::vertical().id_salt("git_files_scroll").max_height(270.0).show(ui, |ui| {
                            let mut stage_click: Option<(String, bool)> = None;
                            let mut diff_click: Option<(String, bool, bool)> = None;
                            for f in &files {
                                let selected = self.git.selected_file.as_deref() == Some(f.path.as_str());
                                let (row_rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                                if selected {
                                    ui.painter().rect_filled(row_rect, CornerRadius::same(4), BLUE_SOFT);
                                } else if resp.hovered() {
                                    ui.painter().rect_filled(row_rect, CornerRadius::same(4), BG_MUTED);
                                }
                                let badge_color = if f.untracked { AMBER_DARK } else if f.status.contains("删除") { RED_DARK } else if f.staged { GREEN_DARK } else { BLUE_DARK };
                                let badge = f.status.chars().next().unwrap_or('M').to_string();
                                ui.painter().text(row_rect.left_center() + Vec2::new(12.0, 0.0), egui::Align2::LEFT_CENTER, badge, font_medium(11.0), badge_color);
                                let path_txt = crate::shell::truncate_text(ui, &f.path, font_mono(11.5), left_w - 140.0);
                                ui.painter().text(row_rect.left_center() + Vec2::new(34.0, 0.0), egui::Align2::LEFT_CENTER, path_txt, font_mono(11.5), TEXT);
                                let stag_rect = egui::Rect::from_center_size(row_rect.right_center() - Vec2::new(22.0, 0.0), Vec2::new(36.0, 22.0));
                                let stag_resp = ui.interact(stag_rect, ui.id().with(("git_stage", f.path.as_str())), Sense::click());
                                let (icon, tip) = if f.staged { (if f.untracked { ph::PLUS } else { ph::MINUS }, if f.untracked { "取消暂存" } else { "取消暂存" }) } else { (ph::PLUS, "暂存") };
                                let hov = stag_resp.hovered();
                                ui.painter().rect_filled(stag_rect, CornerRadius::same(4), if hov { BG_MUTED } else { Color32::TRANSPARENT });
                                ui.painter().text(stag_rect.center(), egui::Align2::CENTER_CENTER, icon, font_regular(12.0), TEXT_2);
                                widgets::tip(&stag_resp, tip);
                                if stag_resp.clicked() { stage_click = Some((f.path.clone(), f.staged)); }
                                if resp.clicked() && stage_click.is_none() { diff_click = Some((f.path.clone(), f.staged, f.untracked)); }
                            }
                            if let Some((p, staged)) = stage_click {
                                if staged { self.git_run("unstage", &p, "取消暂存"); } else { self.git_run("stage", &p, "暂存文件"); }
                            } else if let Some((p, staged, untracked)) = diff_click {
                                self.git.selected_file = Some(p.clone());
                                self.git_open_diff(&p, staged, untracked);
                            }
                        });
                    }
                });
                ui.add_space(12.0);
                git_card(ui, left_w, |ui| {
                    ui.label(egui::RichText::new("提交更改").font(font_bold(13.5)).color(TEXT));
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut self.git.commit_message)
                            .desired_rows(2)
                            .desired_width(left_w - 32.0)
                            .hint_text("提交说明，例如：feat: 更新部署脚本")
                            .font(font_regular(12.0))
                            .margin(egui::Margin::symmetric(10, 8)),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let can_commit = !self.git.commit_message.trim().is_empty() && snap.files.iter().any(|f| f.staged) && self.git.pending.is_none();
                        if widgets::btn(ui, "提交", Some(ph::CHECK), BtnKind::Primary, BtnSize::Sm, can_commit).clicked() {
                            let msg = self.git.commit_message.trim().to_string();
                            self.git_run("commit", &msg, "提交");
                            self.git.commit_message.clear();
                        }
                        if widgets::btn(ui, "拉取", Some(ph::ARROW_DOWN), BtnKind::Secondary, BtnSize::Sm, self.git.pending.is_none()).clicked() {
                            self.git_run("pull", "", "拉取");
                        }
                        if widgets::btn(ui, "推送", Some(ph::ARROW_UP), BtnKind::Secondary, BtnSize::Sm, self.git.pending.is_none()).clicked() {
                            self.git_run("push", "", "推送");
                        }
                        if let Some(p) = &self.git.pending {
                            ui.add_space(4.0);
                            widgets::spinner(ui, 12.0, BLUE);
                            ui.label(egui::RichText::new(format!("{p}中...")).font(font_regular(11.5)).color(TEXT_3));
                        }
                    });
                    if !self.git.commit_message.trim().is_empty() && !snap.files.iter().any(|f| f.staged) {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("请先暂存至少一个变更文件后再提交").font(font_regular(11.0)).color(AMBER_DARK));
                    }
                });
                ui.add_space(12.0);
                git_card(ui, left_w, |ui| {
                    ui.label(egui::RichText::new("最近提交").font(font_bold(13.5)).color(TEXT));
                    ui.add_space(6.0);
                    if snap.commits.is_empty() {
                        ui.label(egui::RichText::new("暂无提交记录（可能尚未初始化提交）").font(font_regular(12.0)).color(TEXT_3));
                    } else {
                        for c in &snap.commits {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(&c.hash).font(font_mono(11.5)).color(BLUE_DARK));
                                let subj = crate::shell::truncate_text(ui, &c.subject, font_regular(12.0), left_w - 130.0);
                                ui.label(egui::RichText::new(subj).font(font_regular(12.0)).color(TEXT));
                            });
                            ui.label(egui::RichText::new(format!("{} · {}", c.author, c.when)).font(font_regular(10.8)).color(TEXT_4));
                            ui.add_space(4.0);
                        }
                    }
                });
            });
            // 右列：差异 + 文件列表
            ui.vertical(|ui| {
                ui.set_width(right_w);
                git_card(ui, right_w, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("差异预览").font(font_bold(13.5)).color(TEXT));
                        if let Some(p) = &self.git.diff_path {
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(crate::shell::truncate_text(ui, p, font_mono(11.5), right_w - 260.0)).font(font_mono(11.5)).color(TEXT_3));
                        }
                        if self.git.diff_loading {
                            ui.add_space(4.0);
                            widgets::spinner(ui, 12.0, BLUE);
                        }
                    });
                    ui.add_space(6.0);
                    if let Some(err) = &self.git.diff_error {
                        ui.label(egui::RichText::new(err).font(font_regular(12.0)).color(RED_DARK));
                    } else if let Some(content) = &self.git.diff_content {
                        let lines: Vec<&str> = content.lines().collect();
                        egui::ScrollArea::both().id_salt("git_diff_scroll").max_height(420.0).show(ui, |ui| {
                            for line in lines {
                                let color = if line.starts_with('+') && !line.starts_with("+++") {
                                    GREEN_DARK
                                } else if line.starts_with('-') && !line.starts_with("---") {
                                    RED_DARK
                                } else if line.starts_with("@@") {
                                    BLUE_DARK
                                } else {
                                    TEXT_2
                                };
                                let bg = if line.starts_with('+') && !line.starts_with("+++") {
                                    alpha(GREEN_BG, 110)
                                } else if line.starts_with('-') && !line.starts_with("---") {
                                    alpha(RED_BG, 110)
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let (r, _) = ui.allocate_exact_size(Vec2::new(right_w - 36.0, 18.0), Sense::hover());
                                if bg != Color32::TRANSPARENT {
                                    ui.painter().rect_filled(r, CornerRadius::same(0), bg);
                                }
                                ui.painter().text(r.left_center() + Vec2::new(4.0, 0.0), egui::Align2::LEFT_CENTER, line, font_mono(11.2), color);
                            }
                        });
                    } else if let Some(p) = &self.git.selected_file {
                        ui.label(egui::RichText::new(format!("点击左侧文件「{p}」查看差异")).font(font_regular(12.0)).color(TEXT_3));
                    } else {
                        ui.label(egui::RichText::new("在左侧选择任意变更文件，即可查看 git diff 差异内容").font(font_regular(12.0)).color(TEXT_3));
                    }
                });
            });
        });
    }
}
