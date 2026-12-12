//! 编号前缀的剥离与生成（纯逻辑）。
//!
//! 编号格式固定为三位补零加连字符，例如 `001-`、`002-`。

/// 编号位数。
pub const PREFIX_WIDTH: usize = 3;

/// 生成第 index 项（从 0 开始）的编号前缀，例如 `001-`。
pub fn format_prefix(index: usize) -> String {
    format!("{:0width$}-", index + 1, width = PREFIX_WIDTH)
}

/// 文件名是否带有本工具生成的编号前缀。
pub fn has_prefix(name: &str) -> bool {
    strip_prefix(name) != name
}

/// 剥离本工具生成的编号前缀。
///
/// 只识别恰好三位数字加连字符的前缀（`001-`）。`12-`、`2023-` 这类不匹配，
/// 原样返回，避免误伤用户自己的命名。
pub fn strip_prefix(name: &str) -> &str {
    let bytes = name.as_bytes();
    if bytes.len() > PREFIX_WIDTH
        && bytes[..PREFIX_WIDTH].iter().all(u8::is_ascii_digit)
        && bytes[PREFIX_WIDTH] == b'-'
    {
        &name[PREFIX_WIDTH + 1..]
    } else {
        name
    }
}

/// 按顺序给文件名套上编号前缀：先剥离旧前缀，再写入新前缀。
pub fn apply_prefix(name: &str, index: usize) -> String {
    let stripped = strip_prefix(name);
    let base = if stripped.is_empty() { name } else { stripped };
    format!("{}{}", format_prefix(index), base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_prefix_pads_to_three_digits() {
        assert_eq!(format_prefix(0), "001-");
        assert_eq!(format_prefix(9), "010-");
        assert_eq!(format_prefix(123), "124-");
    }

    #[test]
    fn strip_prefix_removes_three_digit_prefix() {
        assert_eq!(strip_prefix("001-song.mp3"), "song.mp3");
        assert_eq!(strip_prefix("012-中文名.mp3"), "中文名.mp3");
    }

    #[test]
    fn strip_prefix_keeps_other_names() {
        assert_eq!(strip_prefix("12-song.mp3"), "12-song.mp3");
        assert_eq!(strip_prefix("2023-song.mp3"), "2023-song.mp3");
        assert_eq!(strip_prefix("song.mp3"), "song.mp3");
        assert_eq!(strip_prefix("001.mp3"), "001.mp3");
    }

    #[test]
    fn apply_prefix_is_idempotent() {
        let once = apply_prefix("song.mp3", 0);
        assert_eq!(once, "001-song.mp3");
        let twice = apply_prefix(&once, 0);
        assert_eq!(twice, "001-song.mp3");
    }

    #[test]
    fn apply_prefix_replaces_old_number() {
        assert_eq!(apply_prefix("007-song.mp3", 2), "003-song.mp3");
    }

    #[test]
    fn apply_prefix_handles_chinese_and_empty_base() {
        assert_eq!(apply_prefix("歌.mp3", 0), "001-歌.mp3");
        assert_eq!(apply_prefix("001-", 0), "001-001-");
    }
}
