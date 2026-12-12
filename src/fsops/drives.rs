//! 驱动器枚举与卷信息读取（Windows）。

use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

/// 驱动器类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveKind {
    /// 可移动磁盘：U 盘、读卡器里的 SD 卡。
    Removable,
    /// 固定磁盘。
    Fixed,
    /// 其他类型：光驱、网络盘等。
    Other,
}

impl DriveKind {
    /// 界面上展示的中文名称。
    pub fn label(self) -> &'static str {
        match self {
            DriveKind::Removable => "可移动",
            DriveKind::Fixed => "固定",
            DriveKind::Other => "其他",
        }
    }
}

/// 一个就绪的驱动器。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drive {
    /// 盘符根目录，例如 `E:\`。
    pub root: PathBuf,
    /// 卷标；读取失败时为空。
    pub label: String,
    /// 驱动器类型。
    pub kind: DriveKind,
}

/// 把字符串转成以 NUL 结尾的 UTF-16 缓冲。
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 去掉 UTF-16 缓冲末尾的 NUL 并转成字符串。
fn trim_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// 枚举所有就绪的驱动器，可移动盘排在最前面。
pub fn list_drives() -> Vec<Drive> {
    let mask = unsafe { GetLogicalDrives() };
    let mut drives = Vec::new();
    for index in 0..26u32 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = (b'A' + index as u8) as char;
        let root = PathBuf::from(format!("{letter}:\\"));
        if !root.is_dir() {
            continue;
        }
        let label = volume_info(&root).map(|(name, _)| name).unwrap_or_default();
        drives.push(Drive {
            kind: drive_kind(&root),
            root,
            label,
        });
    }
    drives.sort_by_key(|drive| match drive.kind {
        DriveKind::Removable => 0,
        DriveKind::Fixed => 1,
        DriveKind::Other => 2,
    });
    drives
}

/// 判断驱动器类型。
fn drive_kind(root: &Path) -> DriveKind {
    let path = wide(&root.to_string_lossy());
    match unsafe { GetDriveTypeW(PCWSTR(path.as_ptr())) } {
        DRIVE_REMOVABLE => DriveKind::Removable,
        DRIVE_FIXED => DriveKind::Fixed,
        _ => DriveKind::Other,
    }
}

/// 读取卷信息：返回 (卷标, 文件系统名)，例如 ("MUSIC", "exFAT")。
pub fn volume_info(root: &Path) -> Option<(String, String)> {
    let path = wide(&root.to_string_lossy());
    let mut name = [0u16; 261];
    let mut fs_name = [0u16; 64];
    let result = unsafe {
        GetVolumeInformationW(
            PCWSTR(path.as_ptr()),
            Some(&mut name),
            None,
            None,
            None,
            Some(&mut fs_name),
        )
    };
    if result.is_err() {
        return None;
    }
    Some((trim_wide(&name), trim_wide(&fs_name)))
}

/// 取路径所在卷的根目录，例如 `E:\`；不是盘符路径时返回 None。
pub fn drive_root_of(path: &Path) -> Option<PathBuf> {
    let text = path.to_string_lossy();
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        Some(PathBuf::from(format!("{}\\", &text[..2])))
    } else {
        None
    }
}

/// 读取路径所在卷的文件系统名，例如 FAT32、exFAT、NTFS。
pub fn filesystem_of(path: &Path) -> Option<String> {
    let root = drive_root_of(path)?;
    volume_info(&root).map(|(_, fs_name)| fs_name)
}
