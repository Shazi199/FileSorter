//! 工作目录导航：当前路径、上级目录与子目录。

use eframe::egui;

use super::app::App;

/// 画出工作目录导航。
pub fn show(ui: &mut egui::Ui, app: &mut App) {
    ui.label(egui::RichText::new("② 选择工作目录").strong().size(16.0));
    ui.add_space(4.0);

    if app.working_dir.as_os_str().is_empty() {
        ui.weak("请先在上方选择驱动器。");
        return;
    }

    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .inner_margin(egui::Margin::same(6))
        .corner_radius(4.0)
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(app.working_dir.to_string_lossy().to_string()).monospace(),
                )
                .wrap(),
            );
        });

    ui.add_space(6.0);

    let parent = app
        .working_dir
        .parent()
        .filter(|parent| parent.as_os_str() != app.working_dir.as_os_str())
        .map(|parent| parent.to_path_buf());

    ui.horizontal(|ui| {
        if let Some(parent) = &parent {
            if ui.button("上级目录").clicked() {
                app.set_working_dir(parent.clone());
            }
        }
        if ui.button("刷新").clicked() {
            app.scan_current_dir();
        }
    });

    ui.add_space(6.0);
    ui.label(egui::RichText::new("子目录").strong().size(15.0));

    let subdirs = app.subdirs.clone();
    let mut picked: Option<std::path::PathBuf> = None;
    egui::ScrollArea::vertical()
        .id_salt("subdir_list")
        .show(ui, |ui| {
            ui.vertical(|ui| {
                if subdirs.is_empty() {
                    ui.weak("这个目录下没有子目录。");
                }
                for dir in &subdirs {
                    let name = dir
                        .file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| dir.to_string_lossy().to_string());
                    if ui.link(name).clicked() {
                        picked = Some(dir.clone());
                    }
                }
            });
        });

    if let Some(dir) = picked {
        app.set_working_dir(dir);
    }
}
