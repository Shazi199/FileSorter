//! 文件隐藏属性设置（Windows）。

use std::io;
use std::path::Path;

use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES,
};

/// 设置或取消隐藏属性。
///
/// 读取现有属性后再修改，避免把只读、存档等其他属性覆盖掉。
pub fn set_hidden(path: &Path, hidden: bool) -> io::Result<()> {
    let text = path.to_string_lossy();
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let current = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
    if current == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    let mut attributes = current;
    if hidden {
        attributes |= FILE_ATTRIBUTE_HIDDEN.0;
    } else {
        attributes &= !FILE_ATTRIBUTE_HIDDEN.0;
    }
    unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(attributes)) }
        .map_err(|err| io::Error::other(err.to_string()))
}
