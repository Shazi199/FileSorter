//! 曲目列表：按期望顺序排列，每行带操作按钮。

use eframe::egui;

use super::app::App;

/// 行内操作。
enum RowAction {
    MoveTop(usize),
    MoveUp(usize),
    MoveDown(usize),
    MoveBottom(usize),
    ToggleDelete(usize),
    TogglePlay(usize),
}

/// 画出曲目列表。
pub fn show(ui: &mut egui::Ui, app: &mut App) {
    ui.label(
        egui::RichText::new("④ 调整顺序与要保留的文件")
            .strong()
            .size(16.0),
    );
    ui.add_space(4.0);

    if app.tracks.is_empty() {
        ui.add_space(10.0);
        ui.label("这个目录里没有找到音乐文件。");
        ui.weak("可以在上方「文件类型」里增删要整理的扩展名，然后点「刷新」。");
        return;
    }

    let busy = app.busy;
    let playing = app.player.current().map(str::to_string);
    let mut actions: Vec<RowAction> = Vec::new();

    egui::ScrollArea::vertical()
        .id_salt("track_list")
        .show(ui, |ui| {
            // 文件名列随窗口宽度自适应：窗口变窄时先压缩文件名，
            // 保证右侧「置顶/上移/…/删除」按钮不会被裁掉。
            let name_width = (ui.available_width() - 460.0).clamp(140.0, 340.0);

            // 用 Grid 做表格：各列宽度自动对齐，单元格内容左对齐
            egui::Grid::new("track_grid").num_columns(4).show(ui, |ui| {
                ui.label(egui::RichText::new("序号").strong());
                ui.label(egui::RichText::new("文件名").strong());
                ui.label(egui::RichText::new("大小").strong());
                ui.label(egui::RichText::new("操作").strong());
                ui.end_row();

                for (index, item) in app.tracks.items.iter().enumerate() {
                    let name = item.name.clone();
                    let marked = item.marked_deleted;
                    let size = item.size;
                    let is_playing = playing.as_deref() == Some(name.as_str());

                    ui.label(format!("{}", index + 1));
                    let text = if marked {
                        egui::RichText::new(&name)
                            .strikethrough()
                            .color(egui::Color32::from_rgb(190, 40, 40))
                    } else {
                        egui::RichText::new(&name)
                    };
                    // add_sized 会把内容居中，这里用固定宽度的容器保证左对齐
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(0))
                        .show(ui, |ui| {
                            ui.set_width(name_width);
                            ui.add(
                                egui::Label::new(text)
                                    .truncate()
                                    .sense(egui::Sense::hover()),
                            )
                            .on_hover_text(name.clone());
                        });
                    ui.label(format_size(size));

                    ui.horizontal(|ui| {
                        let button = |ui: &mut egui::Ui, label: &str| {
                            ui.add_enabled(
                                !busy,
                                egui::Button::new(egui::RichText::new(label).small()),
                            )
                            .clicked()
                        };

                        if button(ui, "置顶") {
                            actions.push(RowAction::MoveTop(index));
                        }
                        if button(ui, "上移") {
                            actions.push(RowAction::MoveUp(index));
                        }
                        if button(ui, "下移") {
                            actions.push(RowAction::MoveDown(index));
                        }
                        if button(ui, "置底") {
                            actions.push(RowAction::MoveBottom(index));
                        }
                        if button(ui, if is_playing { "停止" } else { "播放" }) {
                            actions.push(RowAction::TogglePlay(index));
                        }
                        let delete_label = if marked { "撤销" } else { "删除" };
                        if button(ui, delete_label) {
                            actions.push(RowAction::ToggleDelete(index));
                        }
                    });
                    ui.end_row();
                }
            });
        });

    let mut changed = false;
    for action in actions {
        match action {
            RowAction::MoveTop(index) => changed |= app.tracks.move_to_top(index),
            RowAction::MoveUp(index) => changed |= app.tracks.move_up(index),
            RowAction::MoveDown(index) => changed |= app.tracks.move_down(index),
            RowAction::MoveBottom(index) => changed |= app.tracks.move_to_bottom(index),
            RowAction::ToggleDelete(index) => {
                app.tracks.toggle_deleted(index);
                changed = true;
            }
            RowAction::TogglePlay(index) => app.toggle_playback(index),
        }
    }
    if changed {
        app.mark_dirty();
    }
}

/// 把字节数显示成便于阅读的形式。
fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit + 1 < UNITS.len() {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}
