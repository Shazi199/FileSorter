//! 整理方式开关、文件类型设置、执行按钮与确认弹窗。

use eframe::egui;

use crate::core::extensions;

use super::app::App;

/// 画出工具条：整理方式开关、文件类型设置与执行按钮。
pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let methods_before = app.methods;

    egui::Frame::new()
        .fill(egui::Color32::from_rgb(250, 251, 252))
        .inner_margin(egui::Margin::same(8))
        .corner_radius(4.0)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("③ 整理方式").strong().size(16.0));
                ui.checkbox(&mut app.methods.reorder, "调整目录顺序");
                ui.checkbox(&mut app.methods.prefix, "写入编号");
                ui.checkbox(&mut app.methods.timestamps, "写入文件时间");
            });
            ui.horizontal(|ui| {
                let can_apply = !app.busy
                    && !app.methods.is_empty()
                    && !app.tracks.is_empty()
                    && !app.working_dir.as_os_str().is_empty();
                let button =
                    egui::Button::new(egui::RichText::new("应用到磁盘").strong().size(16.0));
                if ui.add_enabled(can_apply, button).clicked() {
                    app.confirm_open = true;
                }
                if app.busy {
                    ui.weak("正在处理，请稍候…");
                } else {
                    ui.weak("整理会真正改动磁盘上的文件，执行前会再确认一次。");
                }
            });
        });

    if app.methods != methods_before {
        app.mark_dirty();
    }

    egui::CollapsingHeader::new("文件类型（要整理的扩展名）")
        .default_open(false)
        .show(ui, |ui| {
            ui.weak("只会整理这些扩展名的文件，例如 mp3、wav。");
            ui.add_space(4.0);

            let current = app.extensions.clone();
            let mut removed: Option<String> = None;
            ui.horizontal_wrapped(|ui| {
                for ext in &current {
                    ui.horizontal(|ui| {
                        ui.label(ext.clone());
                        if ui.small_button("×").clicked() {
                            removed = Some(ext.clone());
                        }
                    });
                }
            });
            if let Some(ext) = removed {
                app.extensions.retain(|item| item != &ext);
                app.mark_dirty();
            }

            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut app.extension_input);
                if ui.button("添加").clicked() {
                    let input = app.extension_input.trim().to_string();
                    if !input.is_empty() {
                        let mut list = app.extensions.clone();
                        list.push(input);
                        app.extensions = extensions::normalize(&list);
                        app.extension_input.clear();
                        app.mark_dirty();
                    }
                }
            });
        });
}

/// 画出执行前的二次确认弹窗。
pub fn show_confirm(ctx: &egui::Context, app: &mut App) {
    if !app.confirm_open {
        return;
    }

    let working_dir = app.working_dir.display().to_string();
    let order_count = app.tracks.target_order().len();
    let deleted = app.tracks.deleted_names();
    let deleted_count = deleted.len();
    let methods = app.methods;
    let mut confirmed = false;
    let mut cancelled = false;
    let mut open = true;

    egui::Window::new("确认执行整理")
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(format!("工作目录：{working_dir}"));
            ui.label(format!("将整理 {order_count} 个文件"));
            ui.label(format!("整理方式：{}", describe(methods)));
            if deleted_count > 0 {
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("下面 {deleted_count} 个文件将被永久删除："))
                        .color(egui::Color32::from_rgb(190, 40, 40)),
                );
                egui::ScrollArea::vertical()
                    .id_salt("confirm_deleted_list")
                    .max_height(160.0)
                    .show(ui, |ui| {
                        for name in &deleted {
                            ui.label(name.clone());
                        }
                    });
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("确认执行").clicked() {
                    confirmed = true;
                }
                if ui.button("取消").clicked() {
                    cancelled = true;
                }
            });
        });

    if confirmed {
        app.start_apply();
    } else if cancelled || !open {
        app.confirm_open = false;
    }
}

/// 把整理方式描述成一句话。
fn describe(methods: crate::core::model::ApplyMethod) -> String {
    let mut parts = Vec::new();
    if methods.reorder {
        parts.push("调整目录顺序");
    }
    if methods.prefix {
        parts.push("写入编号");
    }
    if methods.timestamps {
        parts.push("写入文件时间");
    }
    if parts.is_empty() {
        "（没有勾选任何方式）".to_string()
    } else {
        parts.join("、")
    }
}
