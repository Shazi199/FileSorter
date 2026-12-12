//! 驱动器列表。

use eframe::egui;

use super::app::App;

/// 画出驱动器列表。
pub fn show(ui: &mut egui::Ui, app: &mut App) {
    ui.label(egui::RichText::new("① 选择驱动器").strong().size(16.0));
    ui.weak("SD 卡与 U 盘一般显示为「可移动」。");
    ui.add_space(4.0);

    if app.drives.is_empty() {
        ui.weak("没有找到可用的驱动器。");
        return;
    }

    let drives = app.drives.clone();
    let selected = app.selected_drive;
    let mut picked: Option<usize> = None;

    egui::ScrollArea::vertical()
        .id_salt("drive_list")
        .max_height(200.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                for (index, drive) in drives.iter().enumerate() {
                    let is_selected = selected == Some(index);
                    let root = drive.root.display().to_string();
                    let label = drive.label.clone();
                    let kind = drive.kind.label();

                    let response = ui
                        .horizontal(|ui| {
                            let response = ui.selectable_label(
                                is_selected,
                                egui::RichText::new(&root).strong().size(15.0),
                            );
                            if is_selected {
                                ui.label(
                                    egui::RichText::new("· 当前")
                                        .color(egui::Color32::from_rgb(20, 110, 200)),
                                );
                            }
                            if !label.is_empty() {
                                ui.label(label);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.small(kind);
                                },
                            );
                            response
                        })
                        .inner;

                    if response.clicked() && !is_selected {
                        picked = Some(index);
                    }
                }
            });
        });

    if let Some(index) = picked {
        app.select_drive(index);
    }
}
