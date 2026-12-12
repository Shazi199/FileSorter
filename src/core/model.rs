//! 整理功能涉及的核心数据模型：曲目条目、整理方式、执行计划。
//!
//! 本模块只包含纯数据与纯计算，不依赖 GUI，也不做任何 IO。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 列表中的一首音乐文件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackItem {
    /// 文件名，不含路径。
    pub name: String,
    /// 文件大小（字节）。
    pub size: u64,
    /// 是否被标记为待删除。
    ///
    /// 删除采用标记式：列表里只打标记，真正删除发生在用户确认「应用到磁盘」之后。
    pub marked_deleted: bool,
}

impl TrackItem {
    /// 构造一个未标记删除的曲目。
    pub fn new(name: impl Into<String>, size: u64) -> Self {
        Self {
            name: name.into(),
            size,
            marked_deleted: false,
        }
    }
}

/// 启用哪些整理方式。
///
/// 三种方式可以同时启用，执行顺序固定为：修改创建顺序 → 增加编号 → 修改时间 → 删除。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApplyMethod {
    /// 修改创建顺序：靠调整目录项物理顺序实现，仅对 FAT/exFAT 有效。
    pub reorder: bool,
    /// 修改文件时间：依次写入递增的创建时间与修改时间。
    pub timestamps: bool,
    /// 增加编号前缀：按目标顺序加上 `001-` 这样的前缀。
    pub prefix: bool,
}

impl ApplyMethod {
    /// 是否一个方式都没有启用。
    pub fn is_empty(&self) -> bool {
        !self.reorder && !self.timestamps && !self.prefix
    }
}

/// 一次「应用到磁盘」的完整计划。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyPlan {
    /// 工作目录，所有文件操作都在这里进行。
    pub working_dir: PathBuf,
    /// 目标顺序（文件名，按期望播放顺序排列）。
    pub order: Vec<String>,
    /// 待删除的文件名。
    pub deleted: Vec<String>,
    /// 启用的整理方式。
    pub methods: ApplyMethod,
}

/// 曲目列表：按用户期望的顺序排列。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackList {
    /// 列表项，顺序即当前顺序。
    pub items: Vec<TrackItem>,
}

impl TrackList {
    /// 用给定条目构造列表。
    pub fn new(items: Vec<TrackItem>) -> Self {
        Self { items }
    }

    /// 列表长度。
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 列表是否为空。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 上移一项；已在首位或越界时返回 false。
    pub fn move_up(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.items.len() {
            return false;
        }
        self.items.swap(index - 1, index);
        true
    }

    /// 下移一项；已在末位或越界时返回 false。
    pub fn move_down(&mut self, index: usize) -> bool {
        if index + 1 >= self.items.len() {
            return false;
        }
        self.items.swap(index, index + 1);
        true
    }

    /// 移到顶部。
    pub fn move_to_top(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.items.len() {
            return false;
        }
        let item = self.items.remove(index);
        self.items.insert(0, item);
        true
    }

    /// 移到底部。
    pub fn move_to_bottom(&mut self, index: usize) -> bool {
        if index >= self.items.len() || index + 1 == self.items.len() {
            return false;
        }
        let item = self.items.remove(index);
        self.items.push(item);
        true
    }

    /// 切换删除标记，返回切换后的状态。
    pub fn toggle_deleted(&mut self, index: usize) -> bool {
        match self.items.get_mut(index) {
            Some(item) => {
                item.marked_deleted = !item.marked_deleted;
                item.marked_deleted
            }
            None => false,
        }
    }

    /// 目标顺序：未标记删除的曲目文件名，按当前顺序排列。
    pub fn target_order(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| !item.marked_deleted)
            .map(|item| item.name.clone())
            .collect()
    }

    /// 待删除的文件名。
    pub fn deleted_names(&self) -> Vec<String> {
        self.items
            .iter()
            .filter(|item| item.marked_deleted)
            .map(|item| item.name.clone())
            .collect()
    }

    /// 按存档里的顺序与删除标记恢复列表。
    ///
    /// 存档里没有的文件按原来的相对顺序接在后面。
    pub fn apply_saved(&mut self, order: &[String], deleted: &[String]) {
        let mut remaining = std::mem::take(&mut self.items);
        let mut ordered = Vec::with_capacity(remaining.len());
        for name in order {
            if let Some(position) = remaining.iter().position(|item| &item.name == name) {
                ordered.push(remaining.remove(position));
            }
        }
        ordered.append(&mut remaining);
        self.items = ordered;

        for item in &mut self.items {
            if deleted.iter().any(|name| name == &item.name) {
                item.marked_deleted = true;
            }
        }
    }

    /// 生成执行计划。
    pub fn to_plan(&self, working_dir: PathBuf, methods: ApplyMethod) -> ApplyPlan {
        ApplyPlan {
            working_dir,
            order: self.target_order(),
            deleted: self.deleted_names(),
            methods,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> TrackList {
        TrackList::new(vec![
            TrackItem::new("a.mp3", 10),
            TrackItem::new("b.mp3", 20),
            TrackItem::new("c.mp3", 30),
        ])
    }

    #[test]
    fn move_operations_change_order() {
        let mut tracks = list();
        assert!(tracks.move_up(2));
        assert_eq!(tracks.items[1].name, "c.mp3");
        assert!(tracks.move_down(1));
        assert_eq!(tracks.items[2].name, "c.mp3");
        assert!(tracks.move_to_top(2));
        assert_eq!(tracks.items[0].name, "c.mp3");
        assert!(tracks.move_to_bottom(0));
        assert_eq!(tracks.items[2].name, "c.mp3");
    }

    #[test]
    fn move_operations_reject_out_of_range() {
        let mut tracks = list();
        assert!(!tracks.move_up(0));
        assert!(!tracks.move_down(2));
        assert!(!tracks.move_to_top(3));
        assert!(!tracks.move_to_bottom(3));
        assert_eq!(tracks.items.len(), 3);
    }

    #[test]
    fn deleted_items_are_excluded_from_target_order() {
        let mut tracks = list();
        assert!(tracks.toggle_deleted(1));
        assert_eq!(tracks.target_order(), vec!["a.mp3", "c.mp3"]);
        assert_eq!(tracks.deleted_names(), vec!["b.mp3"]);
        assert!(!tracks.toggle_deleted(1));
        assert_eq!(tracks.target_order(), vec!["a.mp3", "b.mp3", "c.mp3"]);
    }

    #[test]
    fn plan_keeps_order_and_deletions() {
        let mut tracks = list();
        tracks.toggle_deleted(0);
        let plan = tracks.to_plan(
            PathBuf::from("E:\\music"),
            ApplyMethod {
                reorder: true,
                timestamps: false,
                prefix: true,
            },
        );
        assert_eq!(plan.order, vec!["b.mp3", "c.mp3"]);
        assert_eq!(plan.deleted, vec!["a.mp3"]);
        assert_eq!(plan.working_dir, PathBuf::from("E:\\music"));
        assert!(plan.methods.reorder);
        assert!(!plan.methods.timestamps);
        assert!(plan.methods.prefix);
    }

    #[test]
    fn saved_state_restores_order_and_marks() {
        let mut tracks = list();
        tracks.apply_saved(
            &["c.mp3".to_string(), "a.mp3".to_string()],
            &["b.mp3".to_string()],
        );
        assert_eq!(
            tracks
                .items
                .iter()
                .map(|i| i.name.as_str())
                .collect::<Vec<_>>(),
            vec!["c.mp3", "a.mp3", "b.mp3"]
        );
        assert!(tracks.items[2].marked_deleted);
        assert_eq!(tracks.target_order(), vec!["c.mp3", "a.mp3"]);
    }

    #[test]
    fn empty_method_set_is_detected() {
        assert!(ApplyMethod::default().is_empty());
        assert!(!ApplyMethod {
            reorder: true,
            ..Default::default()
        }
        .is_empty());
    }
}
