//! `.sortinfo` 存档：记录当前排序与设置。
//!
//! 存档在用户每次改动后自动写盘，不需要任何用户操作；文件位于工作目录下，
//! 并设置隐藏属性，播放器与资源管理器默认看不到它。

use serde::{Deserialize, Serialize};

use super::model::ApplyMethod;

/// 存档格式版本。版本不匹配时直接忽略存档，避免误读旧数据。
pub const SORTINFO_VERSION: u32 = 1;

/// 存档文件名（位于工作目录下）。
pub const SORTINFO_FILE_NAME: &str = ".sortinfo";

/// 排序与设置的存档内容。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortInfo {
    /// 格式版本。
    #[serde(default)]
    pub version: u32,
    /// 目标顺序（文件名）。
    #[serde(default)]
    pub order: Vec<String>,
    /// 标记为待删除的文件名。
    #[serde(default)]
    pub deleted: Vec<String>,
    /// 启用的整理方式。
    #[serde(default)]
    pub methods: ApplyMethod,
    /// 扩展名清单。
    #[serde(default)]
    pub extensions: Vec<String>,
}

impl SortInfo {
    /// 序列化为 JSON 文本。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// 解析 JSON 文本；格式错误或版本不匹配时返回 None（降级为忽略存档）。
    pub fn from_json(text: &str) -> Option<Self> {
        let info: SortInfo = serde_json::from_str(text).ok()?;
        if info.version != SORTINFO_VERSION {
            return None;
        }
        Some(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SortInfo {
        SortInfo {
            version: SORTINFO_VERSION,
            order: vec!["a.mp3".to_string(), "b.mp3".to_string()],
            deleted: vec!["c.mp3".to_string()],
            methods: ApplyMethod {
                reorder: true,
                timestamps: false,
                prefix: true,
            },
            extensions: vec!["mp3".to_string()],
        }
    }

    #[test]
    fn json_round_trip_keeps_content() {
        let text = sample().to_json();
        assert_eq!(SortInfo::from_json(&text), Some(sample()));
    }

    #[test]
    fn json_handles_tricky_file_names() {
        let mut info = sample();
        info.order = vec!["中文 名.mp3".to_string(), "a\\b\"c.mp3".to_string()];
        let text = info.to_json();
        assert_eq!(SortInfo::from_json(&text), Some(info));
    }

    #[test]
    fn broken_json_is_ignored() {
        assert_eq!(SortInfo::from_json("not json"), None);
        assert_eq!(SortInfo::from_json(""), None);
    }

    #[test]
    fn version_mismatch_is_ignored() {
        let mut info = sample();
        info.version = SORTINFO_VERSION + 1;
        assert_eq!(SortInfo::from_json(&info.to_json()), None);
    }
}
