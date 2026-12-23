use super::*;
use crate::app::*;
use crate::models::*;
use crate::theme::*;
use crate::widgets::{self, BtnKind, BtnSize};
use eframe::egui::{
    Align2, CornerRadius, CursorIcon, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use egui_phosphor::regular as ph;

enum KeyAction {
    Detail(KeyInfo),
    CopyPub(String),
    Delete(String, String),
}

impl App {
    pub fn page_keys(&mut self, ui: &mut Ui) {
        let mut gen_clicked = false;
        let mut import_clicked = false;
        let mut ppk_clicked = false;
        page_header(ui, "密钥管理", Page::Keys.subtitle(), |ui| {
            if widgets::btn(ui, "导入私钥", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                import_clicked = true;
            }
            if widgets::btn(ui, "导入 .ppk", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                ppk_clicked = true;
            }
            if widgets::btn(ui, "生成密钥", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                gen_clicked = true;
            }
        });
        if gen_clicked {
            self.modal = Some(Modal::GenerateKey(crate::modals::new_keygen_state()));
        }
        if import_clicked {
            self.modal = Some(Modal::ImportKey(ImportKeyState { path: String::new(), error: None }));
        }
        if ppk_clicked {
            self.modal = Some(Modal::ImportPpk { path: String::new(), error: None });
        }
        ui.add_space(4.0);

        let w = ui.available_width();
        // 本机存储提示：中性边框 + 单行说明，不使用彩色横幅
        let (brect, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::hover());
        let bp = ui.painter_at(brect);
        bp.rect(brect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        bp.text(Pos2::new(brect.left() + 26.0, brect.center().y), Align2::CENTER_CENTER, ph::SHIELD_CHECK, font_regular(17.0), TEXT_3);
        bp.text(Pos2::new(brect.left() + 40.0, brect.center().y - 9.5), Align2::LEFT_CENTER, "密钥只保存在本机", font_medium(12.5), TEXT);
        let dir_text = self.store.keys_dir.to_string_lossy().to_string();
        let detail = format!("应用密钥库：{}  ·  私钥文件权限 0600，不会上传。把公钥复制到远端 ~/.ssh/authorized_keys 即可免密登录。", dir_text);
        let detail = crate::shell::truncate_text(ui, &detail, font_regular(11.2), w - 62.0);
        bp.text(Pos2::new(brect.left() + 40.0, brect.center().y + 9.5), Align2::LEFT_CENTER, detail, font_regular(11.2), TEXT_3);
        ui.add_space(10.0);
        // known_hosts 导入 / 导出
        let kh_count = self.known_hosts.len();
        let (krect, _) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::hover());
        let kp = ui.painter_at(krect);
        kp.rect(krect, CornerRadius::same(6), BG_CARD, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
        kp.text(Pos2::new(krect.left() + 16.0, krect.center().y), Align2::LEFT_CENTER, ph::CLOCK_COUNTER_CLOCKWISE, font_regular(15.0), TEXT_3);
        kp.text(Pos2::new(krect.left() + 40.0, krect.center().y), Align2::LEFT_CENTER, format!("known_hosts 主机指纹：{kh_count} 条"), font_medium(12.5), TEXT);
        let mut kh_import = false;
        let mut kh_export = false;
        ui.scope_builder(egui::UiBuilder::new().max_rect(krect.shrink2(Vec2::new(10.0, 6.0))), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::btn(ui, "导出 known_hosts", Some(ph::EXPORT), BtnKind::Secondary, BtnSize::Sm, kh_count > 0).clicked() {
                    kh_export = true;
                }
                if widgets::btn(ui, "导入 known_hosts", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Sm, true).clicked() {
                    kh_import = true;
                }
            });
        });
        if kh_import {
            self.modal = Some(Modal::KnownHostsImport { path: String::new(), error: None });
        }
        if kh_export {
            self.modal = Some(Modal::KnownHostsExport { path: String::new(), error: None });
        }
        ui.add_space(14.0);

        // 密钥均保存在应用密钥库中，由用户生成或显式导入
        let keys = self.keys.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            widgets::text_medium(ui, "应用密钥库", 13.5, TEXT);
            widgets::text(ui, &format!("{} 把", keys.len()), 11.5, TEXT_4);
            ui.add_space(4.0);
            widgets::text(ui, "仅显示由 Nimbus 生成或导入的密钥", 11.2, TEXT_4);
        });
        ui.add_space(10.0);

        let filtered: Vec<KeyInfo> = keys;

        if filtered.is_empty() {
            if self.keys.is_empty() {
                let mut open_gen = false;
                let mut open_import = false;
                empty_card(ui, 410.0, ph::KEY, "还没有可用的 SSH 密钥", "生成一对新的 Ed25519 密钥，或者把已有的 ~/.ssh 私钥导入 Nimbus 密钥库，随后即可在新建主机时选择密钥认证。", |ui| {
                    if widgets::btn(ui, "生成密钥", Some(ph::PLUS), BtnKind::Primary, BtnSize::Md, true).clicked() {
                        open_gen = true;
                    }
                    if widgets::btn(ui, "导入私钥", Some(ph::DOWNLOAD_SIMPLE), BtnKind::Secondary, BtnSize::Md, true).clicked() {
                        open_import = true;
                    }
                });
                if open_gen {
                    self.modal = Some(Modal::GenerateKey(crate::modals::new_keygen_state()));
                }
                if open_import {
                    self.modal = Some(Modal::ImportKey(ImportKeyState { path: String::new(), error: None }));
                }
            } else {
                empty_card(ui, 280.0, ph::KEY, "当前筛选下没有密钥", "切换到其他来源查看本机密钥。", |_ui| {});
            }
            return;
        }

        let gap = 14.0;
        let card_w = (w - gap) / 2.0;
        let card_h = 164.0;
        let mut action: Option<KeyAction> = None;
        let mut idx = 0usize;
        while idx < filtered.len() {
            let end = (idx + 2).min(filtered.len());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for key in &filtered[idx..end] {
                    if let Some(act) = draw_key_card(ui, key, card_w, card_h) {
                        action = Some(act);
                    }
                }
            });
            ui.add_space(gap);
            idx = end;
        }

        match action {
            Some(KeyAction::Detail(info)) => self.modal = Some(Modal::KeyDetail(info)),
            Some(KeyAction::CopyPub(pk)) => self.copy(&pk, "公钥"),
            Some(KeyAction::Delete(name, path)) => {
                self.modal = Some(Modal::Confirm {
                    title: "删除 SSH 密钥".into(),
                    message: format!("确定要从 Nimbus 密钥库删除「{name}」吗？\n\n将永久删除私钥文件：\n{path}\n\n此操作无法撤销，使用该密钥的主机将无法继续登录。"),
                    confirm_label: "删除密钥".into(),
                    danger: true,
                    action: ConfirmAction::DeleteKey(name),
                });
            }
            None => {}
        }
    }
}

fn draw_key_card(ui: &mut Ui, k: &KeyInfo, w: f32, height: f32) -> Option<KeyAction> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    let p = ui.painter_at(rect);
    p.rect(
        rect,
        CornerRadius::same(6),
        BG_CARD,
        Stroke::new(if hovered { 1.2 } else { 1.0_f32 }, if hovered { BORDER_STRONG } else { BORDER }),
        StrokeKind::Inside,
    );
    let is_app = matches!(k.source, KeySource::App);
    let tile = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), Vec2::splat(30.0));
    p.rect(tile, CornerRadius::same(4), BG_MUTED, Stroke::new(1.0_f32, BORDER), StrokeKind::Inside);
    p.text(tile.center(), Align2::CENTER_CENTER, ph::KEY, font_regular(15.0), TEXT_3);

    let x = rect.left() + 54.0;
    let max_x = rect.right() - 16.0;
    let name = crate::shell::truncate_text(ui, &k.name, font_medium(13.5), (max_x - x - 170.0).max(110.0));
    p.text(Pos2::new(x, rect.top() + 28.0), Align2::LEFT_CENTER, &name, font_medium(13.5), TEXT);
    let name_w = ui.fonts(|f| f.layout_no_wrap(name, font_medium(13.5), TEXT).size().x);
    let mut meta = k.algorithm.clone();
    if k.encrypted {
        meta.push_str(" · 已加密");
    }
    meta.push_str(if is_app { " · 应用密钥库" } else { " · 系统 ~/.ssh" });
    let meta_font = font_regular(11.0);
    let meta_w = ui.fonts(|f| f.layout_no_wrap(meta.clone(), meta_font.clone(), TEXT_3).size().x);
    if x + name_w + 10.0 + meta_w <= max_x {
        p.text(Pos2::new(x + name_w + 10.0, rect.top() + 28.5), Align2::LEFT_CENTER, meta, meta_font, TEXT_3);
    }

    // 指纹
    let fp = crate::shell::truncate_text(ui, &k.fingerprint, font_mono(11.0), w - 54.0 - 24.0);
    p.text(Pos2::new(x, rect.top() + 51.0), Align2::LEFT_CENTER, fp, font_mono(11.0), TEXT_2);

    // 注释与时间
    let comment = if k.comment.trim().is_empty() { "无注释".to_string() } else { k.comment.clone() };
    let comment = crate::shell::truncate_text(ui, &comment, font_regular(11.8), w - 200.0);
    p.text(Pos2::new(rect.left() + 15.0, rect.top() + 76.0), Align2::LEFT_CENTER, comment, font_regular(11.5), if k.comment.trim().is_empty() { TEXT_4 } else { TEXT_3 });
    let modified = k.modified.map(|t| format!("更新于 {}", relative_time(t))).unwrap_or_else(|| "内置文件".into());
    p.text(Pos2::new(rect.right() - 15.0, rect.top() + 76.0), Align2::RIGHT_CENTER, modified, font_regular(11.0), TEXT_4);
    p.line_segment([Pos2::new(rect.left() + 14.0, rect.top() + 94.0), Pos2::new(rect.right() - 14.0, rect.top() + 94.0)], Stroke::new(1.0_f32, BORDER));

    // 底部操作
    let btn_y = rect.top() + 105.0;
    let detail_rect = Rect::from_min_size(Pos2::new(rect.left() + 16.0, btn_y), Vec2::new(92.0, 32.0));
    let copy_rect = Rect::from_min_size(Pos2::new(detail_rect.right() + 8.0, btn_y), Vec2::new(90.0, 32.0));
    let detail_resp = ui.interact(detail_rect, ui.id().with(("key_detail", k.name.as_str(), is_app)), Sense::click());
    let copy_resp = ui.interact(copy_rect, ui.id().with(("key_copy", k.name.as_str(), is_app)), Sense::click());
    let can_copy = k.public_key.is_some();
    if detail_resp.hovered() || (copy_resp.hovered() && can_copy) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    p.rect(
        detail_rect,
        CornerRadius::same(4),
        if detail_resp.hovered() { BG_MUTED } else { BG_CARD },
        Stroke::new(1.0_f32, if detail_resp.hovered() { BLUE_TINT } else { BORDER }),
        StrokeKind::Inside,
    );
    let dfg = if detail_resp.hovered() { BLUE_DARK } else { TEXT_2 };
    p.text(Pos2::new(detail_rect.left() + 14.0, detail_rect.center().y), Align2::CENTER_CENTER, ph::INFO, font_regular(13.5), dfg);
    p.text(Pos2::new(detail_rect.left() + 27.0, detail_rect.center().y), Align2::LEFT_CENTER, "查看详情", font_medium(11.8), dfg);

    let (cbg, cstroke, cfg) = if !can_copy {
        (BG_MUTED, BORDER, TEXT_4)
    } else if copy_resp.hovered() {
        (BLUE_SOFT, BLUE_TINT, BLUE_DARK)
    } else {
        (BG_CARD, BORDER, TEXT_2)
    };
    p.rect(copy_rect, CornerRadius::same(4), cbg, Stroke::new(1.0_f32, cstroke), StrokeKind::Inside);
    p.text(Pos2::new(copy_rect.left() + 12.0, copy_rect.center().y), Align2::CENTER_CENTER, ph::COPY, font_regular(13.5), cfg);
    p.text(Pos2::new(copy_rect.left() + 25.0, copy_rect.center().y), Align2::LEFT_CENTER, "复制公钥", font_medium(11.8), cfg);
    if can_copy {
        widgets::tip(&copy_resp, "复制公钥内容，粘贴到远端 authorized_keys");
    } else {
        widgets::tip(&copy_resp, "未找到对应的公钥文件");
    }

    // 右侧删除 / 只读
    let right_y = btn_y + 16.0;
    if is_app {
        let del_rect = Rect::from_center_size(Pos2::new(rect.right() - 30.0, right_y), Vec2::splat(28.0));
        let del_resp = ui.interact(del_rect, ui.id().with(("key_del", k.name.as_str())), Sense::click());
        if del_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            p.rect_filled(del_rect, CornerRadius::same(4), RED_BG);
        }
        p.text(del_rect.center(), Align2::CENTER_CENTER, ph::TRASH, font_regular(15.5), if del_resp.hovered() { RED } else { TEXT_3 });
        widgets::tip(&del_resp, "从密钥库删除");
        if del_resp.clicked() {
            return Some(KeyAction::Delete(k.name.clone(), k.path.to_string_lossy().to_string()));
        }
    } else {
        let lr = Rect::from_min_size(Pos2::new(rect.right() - 66.0, right_y - 10.0), Vec2::new(56.0, 20.0));
        p.text(Pos2::new(lr.right(), lr.center().y), Align2::RIGHT_CENTER, "系统文件 · 只读", font_regular(10.5), TEXT_4);
    }

    if detail_resp.clicked() {
        Some(KeyAction::Detail(k.clone()))
    } else if copy_resp.clicked() && can_copy {
        k.public_key.clone().map(KeyAction::CopyPub)
    } else {
        None
    }
}