//! FileSorter 核心库：文件整理规则与界面层共享的类型。
//!
//! 项目是本地桌面 GUI 应用（egui/eframe），代码分四层：
//! - `core`：排序、编号、时间等纯逻辑，不依赖 GUI 与 IO，便于单测；
//! - `fsops`：驱动器枚举、目录扫描与整理动作的文件系统实现；
//! - `audio`：应用内播放与系统播放器回退；
//! - `ui`：eframe 窗口、面板与交互状态。

pub mod audio;
pub mod core;
pub mod fsops;
pub mod ui;
