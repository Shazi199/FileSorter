//! 执行整理：调整目录顺序 → 写入编号 → 写入时间 → 删除。
//!
//! 每一步的失败都被收集进报告，尽量保证"文件不丢"：任何一步出错都会把能放回去的
//! 文件放回原处，并明确告诉用户剩下的文件在哪里。

use std::fs;
use std::fs::FileTimes;
use std::os::windows::fs::FileTimesExt;
use std::path::Path;
use std::time::SystemTime;

use crate::core::model::ApplyPlan;
use crate::core::prefix::apply_prefix;
use crate::core::times::time_sequence;
use crate::fsops::attrs::set_hidden;
use crate::fsops::drives::filesystem_of;
use crate::fsops::scan::physical_order;

/// 整理过程中的阶段，用于进度显示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyPhase {
    /// 调整目录项顺序。
    Reorder,
    /// 写入编号前缀。
    Prefix,
    /// 写入文件时间。
    Timestamps,
    /// 删除标记的文件。
    Delete,
    /// 校验整理结果。
    Verify,
}

impl ApplyPhase {
    /// 阶段的中文名称。
    pub fn label(self) -> &'static str {
        match self {
            ApplyPhase::Reorder => "调整目录顺序",
            ApplyPhase::Prefix => "写入编号",
            ApplyPhase::Timestamps => "写入文件时间",
            ApplyPhase::Delete => "删除文件",
            ApplyPhase::Verify => "校验结果",
        }
    }
}

/// 整理结果汇总。
#[derive(Debug, Clone, Default)]
pub struct ApplyReport {
    /// 参与重排的文件数。
    pub reordered: usize,
    /// 名称被改写的文件数。
    pub renamed: usize,
    /// 成功写入时间的文件数。
    pub retimed: usize,
    /// 成功删除的文件数。
    pub deleted: usize,
    /// 需要用户注意的提示。
    pub warnings: Vec<String>,
    /// 失败信息。
    pub errors: Vec<String>,
    /// 目录项物理顺序是否与目标顺序一致；None 表示没有校验。
    pub order_verified: Option<bool>,
    /// 整理后的文件名顺序。
    pub final_names: Vec<String>,
}

/// 临时目录名：位于工作目录内，保证与目标文件在同一个卷上。
pub const TEMP_DIR_NAME: &str = ".filesorter_tmp";

/// 按计划执行整理。
///
/// `progress` 的参数是 (阶段, 已完成数量, 总数量)。
pub fn apply_plan(
    plan: &ApplyPlan,
    progress: &mut dyn FnMut(ApplyPhase, usize, usize),
) -> ApplyReport {
    let mut report = ApplyReport::default();
    let dir = &plan.working_dir;

    let existing: Vec<String> = plan
        .order
        .iter()
        .filter(|name| dir.join(name).is_file())
        .cloned()
        .collect();
    let missing = plan.order.len() - existing.len();
    if missing > 0 {
        report
            .warnings
            .push(format!("有 {missing} 个文件已不存在，已跳过"));
    }

    if plan.methods.reorder {
        progress(ApplyPhase::Reorder, 0, existing.len());
        report.reordered = reorder_directory(dir, &existing, &mut report, progress);
    }

    let mut current_names = existing.clone();
    if plan.methods.prefix {
        progress(ApplyPhase::Prefix, 0, existing.len());
        current_names = write_prefixes(dir, &existing, &mut report, progress);
        report.renamed = current_names
            .iter()
            .zip(existing.iter())
            .filter(|(new, old)| new != old)
            .count();
    }

    if plan.methods.timestamps {
        progress(ApplyPhase::Timestamps, 0, current_names.len());
        report.retimed = write_timestamps(dir, &current_names, &mut report, progress);
    }

    if !plan.deleted.is_empty() {
        progress(ApplyPhase::Delete, 0, plan.deleted.len());
        for (index, name) in plan.deleted.iter().enumerate() {
            match fs::remove_file(dir.join(name)) {
                Ok(()) => report.deleted += 1,
                Err(err) => report.errors.push(format!("无法删除 {name}：{err}")),
            }
            progress(ApplyPhase::Delete, index + 1, plan.deleted.len());
        }
    }

    if plan.methods.reorder && !current_names.is_empty() {
        progress(ApplyPhase::Verify, 0, 1);
        match physical_order(dir, &current_names) {
            Ok(order) => {
                let matched = order == current_names;
                report.order_verified = Some(matched);
                if !matched {
                    report.warnings.push(
                        "目录项顺序没有按预期生效（部分文件系统会复用已删除的槽位）；                         建议改用「写入编号」或「写入文件时间」来固定顺序"
                            .to_string(),
                    );
                }
            }
            Err(err) => report.errors.push(format!("无法校验整理结果：{err}")),
        }
    }

    report.final_names = current_names;
    report
}

/// 调整目录项物理顺序：先把文件移进临时目录，再按目标顺序移回。
///
/// 原理是 FAT/exFAT 的目录项按创建顺序排列，新建的文件会追加到目录末尾；
/// 同一卷内移动文件不改变文件内容与修改时间。
fn reorder_directory(
    dir: &Path,
    names: &[String],
    report: &mut ApplyReport,
    progress: &mut dyn FnMut(ApplyPhase, usize, usize),
) -> usize {
    if let Some(fs_type) = filesystem_of(dir) {
        if fs_type.to_uppercase().starts_with("NTFS") {
            report.warnings.push(
                "该磁盘是 NTFS，文件系统不保存目录项顺序，                 「调整目录顺序」无法生效；请改用「写入编号」或「写入文件时间」"
                    .to_string(),
            );
            return 0;
        }
    }

    let temp = dir.join(TEMP_DIR_NAME);
    if temp.exists() {
        report.errors.push(format!(
            "临时目录 {TEMP_DIR_NAME} 已存在，请先把它移走再重试"
        ));
        return 0;
    }
    if let Err(err) = fs::create_dir(&temp) {
        report.errors.push(format!("无法创建临时目录：{err}"));
        return 0;
    }
    let _ = set_hidden(&temp, true);

    let mut moved: Vec<String> = Vec::new();
    for (index, name) in names.iter().enumerate() {
        match fs::rename(dir.join(name), temp.join(name)) {
            Ok(()) => moved.push(name.clone()),
            Err(err) => {
                report.errors.push(format!("无法移动 {name}：{err}"));
                break;
            }
        }
        progress(ApplyPhase::Reorder, index + 1, names.len());
    }

    if moved.len() < names.len() {
        for name in moved.iter().rev() {
            let _ = fs::rename(temp.join(name), dir.join(name));
        }
        let _ = fs::remove_dir(&temp);
        report
            .errors
            .push("调整顺序失败，已把移动过的文件放回原处".to_string());
        return 0;
    }

    let mut stuck: Vec<String> = Vec::new();
    for (index, name) in names.iter().enumerate() {
        if let Err(err) = fs::rename(temp.join(name), dir.join(name)) {
            report.errors.push(format!("无法移回 {name}：{err}"));
            stuck.push(name.clone());
        }
        progress(
            ApplyPhase::Reorder,
            names.len() + index + 1,
            names.len() * 2,
        );
    }
    let _ = fs::remove_dir(&temp);

    if !stuck.is_empty() {
        report.errors.push(format!(
            "有 {} 个文件仍留在临时目录 {TEMP_DIR_NAME} 中，请手动把它们移回工作目录",
            stuck.len()
        ));
        return 0;
    }
    names.len()
}

/// 按目标顺序写入编号前缀。
///
/// 分两段改名：先全部改成中间名，避免目标名与现有文件重名。
fn write_prefixes(
    dir: &Path,
    names: &[String],
    report: &mut ApplyReport,
    progress: &mut dyn FnMut(ApplyPhase, usize, usize),
) -> Vec<String> {
    let targets: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(index, name)| apply_prefix(name, index))
        .collect();
    let staging: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(index, name)| format!(".fs_tmp{index}_{name}"))
        .collect();

    let mut finals: Vec<Option<String>> = vec![None; names.len()];
    let mut staged: Vec<usize> = Vec::new();
    for (index, name) in names.iter().enumerate() {
        match fs::rename(dir.join(name), dir.join(&staging[index])) {
            Ok(()) => staged.push(index),
            Err(err) => report.errors.push(format!("无法重命名 {name}：{err}")),
        }
        progress(ApplyPhase::Prefix, index + 1, names.len());
    }

    for &index in &staged {
        match fs::rename(dir.join(&staging[index]), dir.join(&targets[index])) {
            Ok(()) => finals[index] = Some(targets[index].clone()),
            Err(err) => {
                report.errors.push(format!("无法写入编号：{err}"));
                let _ = fs::rename(dir.join(&staging[index]), dir.join(&names[index]));
            }
        }
        progress(ApplyPhase::Prefix, names.len() + index + 1, names.len() * 2);
    }

    names
        .iter()
        .enumerate()
        .map(|(index, name)| finals[index].clone().unwrap_or_else(|| name.clone()))
        .collect()
}

/// 按目标顺序写入递增的创建时间与修改时间。
fn write_timestamps(
    dir: &Path,
    names: &[String],
    report: &mut ApplyReport,
    progress: &mut dyn FnMut(ApplyPhase, usize, usize),
) -> usize {
    let times = time_sequence(SystemTime::now(), names.len());
    let mut written = 0;
    let mut created_unsupported = false;

    for (index, name) in names.iter().enumerate() {
        match fs::OpenOptions::new().write(true).open(dir.join(name)) {
            Err(err) => report
                .errors
                .push(format!("无法打开 {name} 设置时间：{err}")),
            Ok(file) => {
                let time = times[index];
                let with_created = FileTimes::new().set_modified(time).set_created(time);
                match file.set_times(with_created) {
                    Ok(()) => written += 1,
                    Err(_) => {
                        // exFAT 等文件系统不支持创建时间，退回到只写修改时间
                        let modified_only = FileTimes::new().set_modified(time);
                        match file.set_times(modified_only) {
                            Ok(()) => {
                                written += 1;
                                created_unsupported = true;
                            }
                            Err(err) => report
                                .errors
                                .push(format!("无法设置 {name} 的修改时间：{err}")),
                        }
                    }
                }
            }
        }
        progress(ApplyPhase::Timestamps, index + 1, names.len());
    }

    if created_unsupported {
        report
            .warnings
            .push("该文件系统不支持设置创建时间（exFAT 常见），已只写入修改时间".to_string());
    }
    written
}
