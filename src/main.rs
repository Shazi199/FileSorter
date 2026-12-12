// FileSorter 桌面应用入口：创建主窗口，并把控制权交给 ui::App。
// 发布版在 Windows 下隐藏控制台窗口。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 760.0])
            .with_min_inner_size([1020.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "FileSorter",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            apply_chinese_font(&cc.egui_ctx);
            Ok(Box::new(filesorter::ui::App::new()))
        }),
    )
}

/// 固定浅色主题并放大字号，保证界面清晰易读。
///
/// 目标用户是没有软件知识的普通用户，egui 默认深色主题下灰色文字的对比度太低。
fn apply_theme(ctx: &eframe::egui::Context) {
    use eframe::egui;

    ctx.set_theme(egui::ThemePreference::Light);
    ctx.style_mut_of(egui::Theme::Light, tune_style);
    ctx.style_mut_of(egui::Theme::Dark, tune_style);
}

/// 注册中文字体。
///
/// egui 0.29 自带的字体不含汉字（自动读取系统字体是 egui 0.31 才有的能力），
/// 这里从系统字体目录里挑一个中文 TTF 注册成后备字体。
/// Windows 7 自带黑体、楷体、仿宋，正常都能找到。
fn apply_chinese_font(ctx: &eframe::egui::Context) {
    use eframe::egui;
    use std::path::PathBuf;

    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let candidates = [
        "simhei.ttf",
        "STXIHEI.TTF",
        "simkai.ttf",
        "simfang.ttf",
        "Deng.ttf",
    ];
    let Some(file) = candidates
        .iter()
        .map(|name| PathBuf::from(&windir).join("Fonts").join(name))
        .find(|path| path.is_file())
    else {
        // 找不到中文字体时保持默认字体，界面文字会显示为方块，但程序仍可运行。
        return;
    };
    let Ok(bytes) = std::fs::read(&file) else {
        return;
    };

    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("chinese".to_owned(), egui::FontData::from_owned(bytes));
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("chinese".to_owned());
    ctx.set_fonts(fonts);
}

/// 调整间距与字号。
fn tune_style(style: &mut eframe::egui::Style) {
    use eframe::egui;

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(15.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(15.0));
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
    style
        .text_styles
        .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
}
