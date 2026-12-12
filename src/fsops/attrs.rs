//! 文件隐藏属性设置（Windows）。

use std::io;
use std::path::Path;

use super::winapi;

/// 设置或取消隐藏属性。
///
/// 读取现有属性后再修改，避免把只读、存档等其他属性覆盖掉。
pub fn set_hidden(path: &Path, hidden: bool) -> io::Result<()> {
    let text = path.to_string_lossy();
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let current = unsafe { winapi::get_file_attributes(wide.as_ptr()) };
    if current == winapi::INVALID_FILE_ATTRIBUTES {
        return Err(io::Error::last_os_error());
    }
    let mut attributes = current;
    if hidden {
        attributes |= winapi::FILE_ATTRIBUTE_HIDDEN;
    } else {
        attributes &= !winapi::FILE_ATTRIBUTE_HIDDEN;
    }
    if unsafe { winapi::set_file_attributes(wide.as_ptr(), attributes) } {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
