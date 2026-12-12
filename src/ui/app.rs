//! 主窗口：状态机、后台任务与整体布局。

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::audio::{AudioPlayer, Playback};
use crate::core::extensions;
use crate::core::model::{ApplyMethod, TrackItem, TrackList};
use crate::core::sortinfo::{SortInfo, SORTINFO_FILE_NAME, SORTINFO_VERSION};
use crate::fsops::{self, apply_plan, ApplyPhase, ApplyReport, Drive, DriveKind};

use super::{browser, drives, methods, tracks};

/// 后台任务发回主线程的事件。
pub enum UiEvent {
    /// 驱动器列表已就绪。
    Drives(Vec<Drive>),
    /// 目录扫描完成。
    ScanDone {
        dir: PathBuf,
        tracks: Vec<TrackItem>,
        subdirs: Vec<PathBuf>,
    },
    /// 整理进度。
    Progress {
        phase: ApplyPhase,
        done: usize,
        total: usize,
    },
    /// 整理结束。
    ApplyDone(ApplyReport),
    /// 后台任务失败。
    Failed(String),
}

/// `.sortinfo` 的防抖写入间隔。
const SORTINFO_DEBOUNCE: Duration = Duration::from_millis(500);

/// 主窗口状态。
pub struct App {
    /// 驱动器列表。
    pub drives: Vec<Drive>,
    /// 当前选中的驱动器下标。
    pub selected_drive: Option<usize>,
    /// 当前工作目录。
    pub working_dir: PathBuf,
    /// 工作目录下的子目录。
    pub subdirs: Vec<PathBuf>,
    /// 曲目列表。
    pub tracks: TrackList,
    /// 启用的整理方式。
    pub methods: ApplyMethod,
    /// 要整理的文件扩展名清单。
    pub extensions: Vec<String>,
    /// 新增扩展名用的输入框。
    pub extension_input: String,
    /// 状态栏提示。
    pub status: String,
    /// 播放器。
    pub player: AudioPlayer,
    /// 后台任务的事件通道。
    sender: Sender<UiEvent>,
    receiver: Option<Receiver<UiEvent>>,
    /// 是否正在执行后台任务（扫描或整理）。
    pub busy: bool,
    /// 当前整理阶段。
    pub phase: Option<ApplyPhase>,
    /// 当前阶段已完成的数量。
    pub progress_done: usize,
    /// 当前阶段的总数量。
    pub progress_total: usize,
    /// 确认弹窗是否打开。
    pub confirm_open: bool,
    /// 上一次整理的结果。
    pub last_report: Option<ApplyReport>,
    /// 整理后重新扫描时跳过旧存档的恢复。
    skip_restore: bool,
    /// 整理后重新扫描完成后需要重写存档。
    pending_rewrite: bool,
    /// 是否需要写 `.sortinfo`。
    sortinfo_dirty: bool,
    /// `.sortinfo` 的写入时刻。
    sortinfo_deadline: Option<Instant>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    /// 构造主窗口状态，并开始枚举驱动器。
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        let worker = sender.clone();
        thread::spawn(move || {
            let drives = fsops::list_drives();
            let _ = worker.send(UiEvent::Drives(drives));
        });

        Self {
            drives: Vec::new(),
            selected_drive: None,
            working_dir: PathBuf::new(),
            subdirs: Vec::new(),
            tracks: TrackList::default(),
            // 文档要求：默认使用修改创建顺序的方式。
            methods: ApplyMethod {
                reorder: true,
                timestamps: false,
                prefix: false,
            },
            extensions: extensions::defaults(),
            extension_input: String::new(),
            status: "正在枚举驱动器…".to_string(),
            player: AudioPlayer::new(),
            sender,
            receiver: Some(receiver),
            busy: true,
            phase: None,
            progress_done: 0,
            progress_total: 0,
            confirm_open: false,
            last_report: None,
            skip_restore: false,
            pending_rewrite: false,
            sortinfo_dirty: false,
            sortinfo_deadline: None,
        }
    }

    /// 处理后台任务发来的事件。
    fn poll_events(&mut self) {
        let Some(receiver) = self.receiver.take() else {
            return;
        };
        let mut events = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            events.push(event);
        }
        self.receiver = Some(receiver);

        for event in events {
            match event {
                UiEvent::Drives(drives) => {
                    self.busy = false;
                    self.drives = drives;
                    if self.drives.is_empty() {
                        self.status = "没有找到可用的驱动器".to_string();
                    } else {
                        let target = self
                            .drives
                            .iter()
                            .position(|drive| drive.kind == DriveKind::Removable)
                            .unwrap_or(0);
                        self.select_drive(target);
                    }
                }
                UiEvent::ScanDone {
                    dir,
                    tracks,
                    subdirs,
                } => {
                    self.busy = false;
                    if dir == self.working_dir {
                        self.tracks = TrackList::new(tracks);
                        self.subdirs = subdirs;
                        if self.skip_restore {
                            // 整理后的重新扫描：结果已经是最新状态，不用旧存档覆盖。
                            self.skip_restore = false;
                            self.status = format!("整理完成，共 {} 个音乐文件", self.tracks.len());
                        } else {
                            self.restore_sortinfo();
                            if self.status.starts_with("正在读取") {
                                self.status = format!("共 {} 个音乐文件", self.tracks.len());
                            }
                        }
                        if self.pending_rewrite {
                            self.pending_rewrite = false;
                            self.mark_dirty();
                        }
                    }
                }
                UiEvent::Progress { phase, done, total } => {
                    self.phase = Some(phase);
                    self.progress_done = done;
                    self.progress_total = total;
                }
                UiEvent::ApplyDone(report) => {
                    self.busy = false;
                    self.phase = None;
                    self.status = summarize(&report);
                    self.last_report = Some(report);
                    // 文件名可能变了、删掉的文件也没了：重新扫描并重写存档。
                    self.skip_restore = true;
                    self.pending_rewrite = true;
                    self.scan_current_dir();
                }
                UiEvent::Failed(message) => {
                    self.busy = false;
                    self.phase = None;
                    self.status = message;
                }
            }
        }
    }

    /// 选择驱动器，并把工作目录设为它的根目录。
    pub fn select_drive(&mut self, index: usize) {
        let Some(drive) = self.drives.get(index).cloned() else {
            return;
        };
        self.selected_drive = Some(index);
        self.set_working_dir(drive.root);
    }

    /// 切换工作目录并重新扫描。
    pub fn set_working_dir(&mut self, dir: PathBuf) {
        self.working_dir = dir;
        self.tracks = TrackList::default();
        self.subdirs.clear();
        self.scan_current_dir();
    }

    /// 后台扫描当前工作目录。
    pub fn scan_current_dir(&mut self) {
        if self.working_dir.as_os_str().is_empty() {
            return;
        }
        let dir = self.working_dir.clone();
        let extensions = self.extensions.clone();
        let sender = self.sender.clone();
        self.busy = true;
        self.status = format!("正在读取 {} …", dir.display());
        thread::spawn(move || {
            let scanned = fsops::scan_tracks(&dir, &extensions)
                .map_err(|err| err.to_string())
                .and_then(|tracks| {
                    fsops::scan_subdirs(&dir)
                        .map_err(|err| err.to_string())
                        .map(|subdirs| (tracks, subdirs))
                });
            match scanned {
                Ok((tracks, subdirs)) => {
                    let _ = sender.send(UiEvent::ScanDone {
                        dir,
                        tracks,
                        subdirs,
                    });
                }
                Err(err) => {
                    let _ = sender.send(UiEvent::Failed(format!(
                        "无法读取 {}：{err}",
                        dir.display()
                    )));
                }
            }
        });
    }

    /// 读取工作目录下的 `.sortinfo`，恢复顺序、删除标记与设置。
    fn restore_sortinfo(&mut self) {
        let path = self.working_dir.join(SORTINFO_FILE_NAME);
        let Ok(text) = fs::read_to_string(path) else {
            return;
        };
        let Some(info) = SortInfo::from_json(&text) else {
            return;
        };
        self.tracks.apply_saved(&info.order, &info.deleted);
        self.methods = info.methods;
        if !info.extensions.is_empty() {
            self.extensions = info.extensions.clone();
        }
        self.status = format!("已恢复上次的排序进度，共 {} 个文件", self.tracks.len());
    }

    /// 标记需要写 `.sortinfo`（500 毫秒防抖）。
    pub fn mark_dirty(&mut self) {
        self.sortinfo_dirty = true;
        self.sortinfo_deadline = Some(Instant::now() + SORTINFO_DEBOUNCE);
    }

    /// 到期就把当前状态写进 `.sortinfo`。
    fn tick_sortinfo(&mut self) {
        if !self.sortinfo_dirty {
            return;
        }
        let Some(deadline) = self.sortinfo_deadline else {
            return;
        };
        if Instant::now() < deadline {
            return;
        }
        self.sortinfo_dirty = false;
        self.sortinfo_deadline = None;
        self.write_sortinfo();
    }

    /// 把当前顺序与设置写入工作目录下的 `.sortinfo`。
    fn write_sortinfo(&mut self) {
        if self.working_dir.as_os_str().is_empty() {
            return;
        }
        let info = SortInfo {
            version: SORTINFO_VERSION,
            order: self.tracks.target_order(),
            deleted: self.tracks.deleted_names(),
            methods: self.methods,
            extensions: self.extensions.clone(),
        };
        let path = self.working_dir.join(SORTINFO_FILE_NAME);
        if let Err(err) = fs::write(&path, info.to_json()) {
            self.status = format!("无法保存排序进度：{err}");
            return;
        }
        let _ = fsops::set_hidden(&path, true);
    }

    /// 开始执行整理（在后台线程里跑）。
    pub fn start_apply(&mut self) {
        if self.busy {
            return;
        }
        let plan = self.tracks.to_plan(self.working_dir.clone(), self.methods);
        let sender = self.sender.clone();
        self.busy = true;
        self.confirm_open = false;
        self.phase = Some(ApplyPhase::Reorder);
        self.progress_done = 0;
        self.progress_total = 0;
        thread::spawn(move || {
            let progress_sender = sender.clone();
            let mut progress = |phase: ApplyPhase, done: usize, total: usize| {
                let _ = progress_sender.send(UiEvent::Progress { phase, done, total });
            };
            let report = apply_plan(&plan, &mut progress);
            let _ = sender.send(UiEvent::ApplyDone(report));
        });
    }

    /// 播放或停止某个文件。
    pub fn toggle_playback(&mut self, index: usize) {
        let Some(name) = self.tracks.items.get(index).map(|item| item.name.clone()) else {
            return;
        };
        let path = self.working_dir.join(name);
        match self.player.toggle(&path) {
            Ok(Playback::Playing(name)) => self.status = format!("正在播放 {name}"),
            Ok(Playback::OpenedExternally(name)) => {
                self.status = format!("{name} 无法在应用内播放，已用系统默认程序打开")
            }
            Ok(Playback::Stopped) => self.status = "已停止播放".to_string(),
            Err(err) => self.status = format!("播放失败：{err}"),
        }
    }
}

impl eframe::App for App {
    /// eframe 默认用深色清屏，浅色主题下会变成"黑底黑字"。
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.window_fill().to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();
        self.tick_sortinfo();

        egui::CentralPanel::default().show(ctx, |ui| self.layout(ui));
    }
}

/// 状态栏：显示当前提示与整理进度。
fn status_bar(ui: &mut egui::Ui, status: &str, phase: Option<(&'static str, usize, usize)>) {
    ui.horizontal(|ui| {
        ui.label(status);
        if let Some((label, done, total)) = phase {
            let fraction = if total > 0 {
                done as f32 / total as f32
            } else {
                0.0
            };
            ui.add(egui::ProgressBar::new(fraction).show_percentage());
            ui.label(format!("{label} {done}/{total}"));
        }
    });
}

/// 把整理结果汇总成一句状态提示。
fn summarize(report: &ApplyReport) -> String {
    let mut parts = Vec::new();
    if report.reordered > 0 {
        parts.push(format!("重排 {} 个", report.reordered));
    }
    if report.renamed > 0 {
        parts.push(format!("编号 {} 个", report.renamed));
    }
    if report.retimed > 0 {
        parts.push(format!("改时间 {} 个", report.retimed));
    }
    if report.deleted > 0 {
        parts.push(format!("删除 {} 个", report.deleted));
    }

    let mut text = if parts.is_empty() {
        "没有需要整理的文件".to_string()
    } else {
        parts.join("，")
    };
    match report.order_verified {
        Some(true) => text.push_str("；目录顺序已校验通过"),
        Some(false) => text.push_str("；目录顺序没有生效，请改用编号或时间"),
        None => {}
    }
    if !report.warnings.is_empty() {
        text.push_str(&format!("；{} 条提示", report.warnings.len()));
    }
    if !report.errors.is_empty() {
        text.push_str(&format!("；{} 处失败", report.errors.len()));
    }
    text
}

impl App {
    /// 界面布局：左侧驱动器与工作目录，右侧整理方式与曲目列表，底部状态栏。
    fn layout(&mut self, ui: &mut egui::Ui) {
        let status = self.status.clone();
        let phase = self
            .phase
            .map(|phase| (phase.label(), self.progress_done, self.progress_total));
        let border = ui.style().visuals.widgets.noninteractive.bg_stroke;
        let sidebar_fill = egui::Color32::from_rgb(233, 237, 242);
        let card_fill = egui::Color32::from_rgb(250, 251, 252);

        // 左右两块区域自己算矩形：egui 0.38 的面板不会收缩父区域，兄弟面板会重叠。
        let available = ui.available_rect_before_wrap();
        let sidebar_width = 320.0_f32.min(available.width() * 0.4);
        let gap = 8.0;
        let sidebar_rect =
            egui::Rect::from_min_size(available.min, egui::vec2(sidebar_width, available.height()));
        let main_rect = egui::Rect::from_min_max(
            egui::pos2(sidebar_rect.max.x + gap, available.min.y),
            available.max,
        );

        // 左侧：驱动器与工作目录
        let mut sidebar_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("sidebar")
                .max_rect(sidebar_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        egui::Frame::default()
            .fill(sidebar_fill)
            .inner_margin(10.0)
            .rounding(6.0)
            .stroke(border)
            .show(&mut sidebar_ui, |ui| {
                drives::show(ui, self);
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                browser::show(ui, self);
            });

        // 右侧：整理方式与曲目列表
        let mut main_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("main")
                .max_rect(main_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        methods::show(&mut main_ui, self);

        // 状态栏固定贴在底部，曲目列表占中间剩下的区域
        // （不能用 bottom_up 布局：它会把光标推到最底部，后面的内容会画到窗口外）
        let status_height = 34.0;
        let status_rect = egui::Rect::from_min_size(
            egui::pos2(main_rect.min.x, main_rect.max.y - status_height),
            egui::vec2(main_rect.width(), status_height),
        );
        let tracks_top = (main_ui.min_rect().max.y + 4.0).min(status_rect.min.y - 4.0);
        let tracks_rect = egui::Rect::from_min_max(
            egui::pos2(main_rect.min.x, tracks_top),
            egui::pos2(main_rect.max.x, status_rect.min.y - 4.0),
        );

        let mut tracks_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("track_area")
                .max_rect(tracks_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        tracks::show(&mut tracks_ui, self);

        let mut status_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("status_area")
                .max_rect(status_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        egui::Frame::default()
            .fill(card_fill)
            .inner_margin(6.0)
            .rounding(4.0)
            .show(&mut status_ui, |ui| status_bar(ui, &status, phase));

        methods::show_confirm(ui.ctx(), self);
    }
}
