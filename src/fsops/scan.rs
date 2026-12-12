//! 工作目录扫描。
//!
//! `read_dir` 在 Windows 上不做排序，返回的正是目录项在文件系统中的物理顺序，
//! 这也是大多数播放器实际采用的顺序。

use std::io;
use std::path::{Path, PathBuf};

use crate::core::extensions::matches;
use crate::core::model::TrackItem;

/// 扫描目录，返回按物理顺序排列的音乐文件。
pub fn scan_tracks(dir: &Path, extensions: &[String]) -> io::Result<Vec<TrackItem>> {
    let mut items = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !matches(&name, extensions) {
            continue;
        }
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        items.push(TrackItem::new(name, size));
    }
    Ok(items)
}

/// 列出子目录（物理顺序）。
pub fn scan_subdirs(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            dirs.push(entry.path());
        }
    }
    Ok(dirs)
}

/// 目录内文件的物理顺序，只保留名字在 `wanted` 中的文件。
///
/// 用于整理完成后的自检：比对目录项顺序与目标顺序是否一致。
pub fn physical_order(dir: &Path, wanted: &[String]) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if wanted.iter().any(|w| w == &name) {
            names.push(name);
        }
    }
    Ok(names)
}
