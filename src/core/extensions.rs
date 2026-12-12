//! 音乐文件扩展名清单（纯逻辑）。

/// 内置常用音乐扩展名清单（不含点，小写）。
pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "mp3", "wav", "wma", "flac", "ogg", "oga", "aac", "m4a", "ape", "aiff", "opus", "alac",
];

/// 取出文件名的扩展名（小写，不含点）；没有扩展名时返回 None。
pub fn extension_of(name: &str) -> Option<String> {
    let (_, ext) = name.rsplit_once('.')?;
    if ext.is_empty() {
        return None;
    }
    Some(ext.to_lowercase())
}

/// 判断文件名是否命中扩展名清单（大小写不敏感）。
pub fn matches(name: &str, extensions: &[String]) -> bool {
    match extension_of(name) {
        Some(ext) => extensions.iter().any(|e| e.eq_ignore_ascii_case(&ext)),
        None => false,
    }
}

/// 规范化扩展名清单：去点、转小写、去重并排序。
pub fn normalize(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = list
        .iter()
        .map(|ext| ext.trim().trim_start_matches('.').to_lowercase())
        .filter(|ext| !ext.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// 内置清单的规范化形式。
pub fn defaults() -> Vec<String> {
    normalize(
        &DEFAULT_EXTENSIONS
            .iter()
            .map(|ext| ext.to_string())
            .collect::<Vec<String>>(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_is_lowercased() {
        assert_eq!(extension_of("Song.MP3").as_deref(), Some("mp3"));
        assert_eq!(extension_of("a.b.flac").as_deref(), Some("flac"));
        assert_eq!(extension_of("noext"), None);
        assert_eq!(extension_of("trailing."), None);
    }

    #[test]
    fn matching_ignores_case() {
        let list = defaults();
        assert!(matches("song.mp3", &list));
        assert!(matches("SONG.MP3", &list));
        assert!(!matches("notes.txt", &list));
        assert!(!matches("noext", &list));
    }

    #[test]
    fn normalize_cleans_and_dedups() {
        let list = vec![
            ".MP3".to_string(),
            "mp3".to_string(),
            " Wav ".to_string(),
            "".to_string(),
        ];
        assert_eq!(normalize(&list), vec!["mp3".to_string(), "wav".to_string()]);
    }

    #[test]
    fn defaults_contain_common_formats() {
        let list = defaults();
        for ext in ["mp3", "wav", "wma", "flac"] {
            assert!(list.iter().any(|e| e == ext), "内置清单应包含 {ext}");
        }
    }
}
