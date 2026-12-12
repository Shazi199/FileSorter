//! 少量 Win32 调用的原生声明。
//!
//! 这里刻意不用 windows crate：它依赖的 windows-result 会无条件链接
//! api-ms-win-core-winrt-error-l1-1-0.dll —— 那是 Windows 8 才有的 WinRT API 集合，
//! 在 Windows 7 上程序会在加载阶段就失败，根本进不到 main。
//! 直接声明用到的几个 kernel32 函数，既避开这个问题，也少一个依赖。

/// 取就绪盘符的位掩码：第 i 位为 1 表示第 i 个盘符已就绪。
pub fn get_logical_drives() -> u32 {
    unsafe { GetLogicalDrives() }
}

/// 驱动器类型：可移动盘（U 盘、读卡器里的 SD 卡）。
pub const DRIVE_REMOVABLE: u32 = 2;
/// 驱动器类型：固定盘。
pub const DRIVE_FIXED: u32 = 3;

/// 取驱动器类型。
///
/// # Safety
///
/// root 必须指向合法且以 NUL 结尾的 UTF-16 路径。
pub unsafe fn get_drive_type(root: *const u16) -> u32 {
    unsafe { GetDriveTypeW(root) }
}

/// 读取卷信息。
///
/// name 是卷标缓冲区，file_system 是文件系统名缓冲区（如 FAT32、exFAT、NTFS）。
/// 返回 true 表示读取成功。
///
/// # Safety
///
/// root 必须指向合法且以 NUL 结尾的 UTF-16 路径；两个缓冲区必须有效。
pub unsafe fn get_volume_information(
    root: *const u16,
    name: &mut [u16],
    file_system: &mut [u16],
) -> bool {
    unsafe {
        GetVolumeInformationW(
            root,
            name.as_mut_ptr(),
            name.len() as u32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            file_system.as_mut_ptr(),
            file_system.len() as u32,
        ) != 0
    }
}

/// 文件属性中的隐藏位。
pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
/// GetFileAttributesW 的失败返回值。
pub const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;

/// 取文件属性；失败返回 INVALID_FILE_ATTRIBUTES。
///
/// # Safety
///
/// path 必须指向合法且以 NUL 结尾的 UTF-16 路径。
pub unsafe fn get_file_attributes(path: *const u16) -> u32 {
    unsafe { GetFileAttributesW(path) }
}

/// 设置文件属性；返回 true 表示成功。
///
/// # Safety
///
/// path 必须指向合法且以 NUL 结尾的 UTF-16 路径。
pub unsafe fn set_file_attributes(path: *const u16, attributes: u32) -> bool {
    unsafe { SetFileAttributesW(path, attributes) != 0 }
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
    fn GetVolumeInformationW(
        lpRootPathName: *const u16,
        lpVolumeNameBuffer: *mut u16,
        nVolumeNameSize: u32,
        lpVolumeSerialNumber: *mut u32,
        lpMaximumComponentLength: *mut u32,
        lpFileSystemFlags: *mut u32,
        lpFileSystemNameBuffer: *mut u16,
        nFileSystemNameSize: u32,
    ) -> i32;
    fn GetFileAttributesW(lpFileName: *const u16) -> u32;
    fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: u32) -> i32;
}
