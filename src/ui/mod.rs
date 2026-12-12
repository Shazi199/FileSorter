//! eframe 窗口与交互状态。
//!
//! 界面按职责拆成四块：
//! - `drives`：驱动器列表；
//! - `browser`：工作目录导航；
//! - `tracks`：曲目列表与行内操作；
//! - `methods`：整理方式开关、执行按钮与确认弹窗。

pub mod app;
pub mod browser;
pub mod drives;
pub mod methods;
pub mod tracks;

pub use app::App;
