//! 文件系统操作层：驱动器枚举、目录扫描、属性设置与整理动作的执行。
//!
//! 本层只依赖标准库与少量原生 Win32 声明（见 winapi 子模块），不依赖 GUI，便于单独测试。

pub mod apply;
pub mod attrs;
pub mod drives;
pub mod scan;
pub mod winapi;

pub use apply::{apply_plan, ApplyPhase, ApplyReport, TEMP_DIR_NAME};
pub use attrs::set_hidden;
pub use drives::{drive_root_of, filesystem_of, list_drives, volume_info, Drive, DriveKind};
pub use scan::{physical_order, scan_subdirs, scan_tracks};
