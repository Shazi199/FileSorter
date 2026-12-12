//! 整理流程的集成测试：全部使用合成文件，不触碰任何真实目录。

mod common;

use std::time::Duration;

use filesorter::core::model::{ApplyMethod, TrackList};
use filesorter::core::prefix::strip_prefix;
use filesorter::core::sortinfo::{SortInfo, SORTINFO_FILE_NAME, SORTINFO_VERSION};
use filesorter::fsops::{apply_plan, scan_tracks, ApplyPhase};

use common::{cleanup, file_names, temp_dir, write_file};

/// 只认 mp3，够用即可。
fn extensions() -> Vec<String> {
    vec!["mp3".to_string()]
}

/// 扫描目录并按扫描顺序构造列表。
fn list_tracks(dir: &std::path::Path) -> TrackList {
    TrackList::new(scan_tracks(dir, &extensions()).expect("扫描目录"))
}

#[test]
fn drives_are_enumerated_with_usable_roots() {
    let drives = filesorter::fsops::list_drives();
    assert!(!drives.is_empty(), "至少应该能找到一个就绪的驱动器");
    for drive in &drives {
        assert!(drive.root.is_dir(), "{:?} 应该是可访问的目录", drive.root);
    }
    // 可移动盘排在前面
    let kinds: Vec<filesorter::fsops::DriveKind> = drives.iter().map(|drive| drive.kind).collect();
    let mut sorted = kinds.clone();
    sorted.sort_by_key(|kind| match kind {
        filesorter::fsops::DriveKind::Removable => 0,
        filesorter::fsops::DriveKind::Fixed => 1,
        filesorter::fsops::DriveKind::Other => 2,
    });
    assert_eq!(kinds, sorted, "可移动盘应当排在固定盘前面");
}

#[test]
fn scan_keeps_only_music_files() {
    let dir = temp_dir("scan");
    write_file(&dir, "a.mp3", "fake audio");
    write_file(&dir, "b.mp3", "fake audio");
    write_file(&dir, "notes.txt", "text");
    write_file(&dir, "cover.jpg", "image");

    let tracks = list_tracks(&dir);
    let mut names: Vec<String> = tracks.items.iter().map(|item| item.name.clone()).collect();
    names.sort();
    assert_eq!(names, vec!["a.mp3".to_string(), "b.mp3".to_string()]);

    cleanup(&dir);
}

#[test]
fn prefix_is_written_once_and_not_stacked() {
    let dir = temp_dir("prefix");
    write_file(&dir, "song.mp3", "fake audio");
    write_file(&dir, "other.mp3", "fake audio");

    let methods = ApplyMethod {
        reorder: false,
        timestamps: false,
        prefix: true,
    };

    let plan = list_tracks(&dir).to_plan(dir.clone(), methods);
    let report = apply_plan(&plan, &mut |_, _, _| {});
    assert!(
        report.errors.is_empty(),
        "不应出现错误：{:?}",
        report.errors
    );
    assert_eq!(report.renamed, 2);

    let names = file_names(&dir);
    assert_eq!(names.len(), 2);
    let mut bases: Vec<String> = names
        .iter()
        .map(|name| strip_prefix(name).to_string())
        .collect();
    bases.sort();
    assert_eq!(
        bases,
        vec!["other.mp3".to_string(), "song.mp3".to_string()],
        "编号前缀应该被剥离回原文件名"
    );
    assert!(names
        .iter()
        .all(|name| name.starts_with("001-") || name.starts_with("002-")));

    // 再执行一次不应该叠加前缀
    let plan = list_tracks(&dir).to_plan(dir.clone(), methods);
    apply_plan(&plan, &mut |_, _, _| {});
    let names = file_names(&dir);
    assert!(names.iter().all(|name| !name.contains("001-001-")));
    assert!(names.iter().all(|name| !name.contains("002-002-")));

    cleanup(&dir);
}

#[test]
fn timestamps_are_written_in_strictly_increasing_order() {
    let dir = temp_dir("times");
    write_file(&dir, "a.mp3", "fake audio");
    write_file(&dir, "b.mp3", "fake audio");
    write_file(&dir, "c.mp3", "fake audio");

    let methods = ApplyMethod {
        reorder: false,
        timestamps: true,
        prefix: false,
    };
    let plan = list_tracks(&dir).to_plan(dir.clone(), methods);
    let report = apply_plan(&plan, &mut |_, _, _| {});
    assert!(
        report.errors.is_empty(),
        "不应出现错误：{:?}",
        report.errors
    );
    assert_eq!(report.retimed, 3);

    let times: Vec<_> = plan
        .order
        .iter()
        .map(|name| {
            std::fs::metadata(dir.join(name))
                .expect("读取文件信息")
                .modified()
                .expect("读取修改时间")
        })
        .collect();
    for pair in times.windows(2) {
        let gap = pair[1].duration_since(pair[0]).expect("时间应当递增");
        assert!(
            gap >= Duration::from_secs(2),
            "相邻文件的时间差至少 2 秒，实际 {gap:?}"
        );
    }

    cleanup(&dir);
}

#[test]
fn marked_files_are_deleted_and_others_kept() {
    let dir = temp_dir("delete");
    write_file(&dir, "a.mp3", "fake audio");
    write_file(&dir, "b.mp3", "fake audio");

    let mut tracks = list_tracks(&dir);
    let removed = tracks.items[0].name.clone();
    tracks.toggle_deleted(0);

    let plan = tracks.to_plan(dir.clone(), ApplyMethod::default());
    let report = apply_plan(&plan, &mut |_, _, _| {});
    assert_eq!(report.deleted, 1);
    assert!(
        report.errors.is_empty(),
        "不应出现错误：{:?}",
        report.errors
    );

    let names = file_names(&dir);
    assert_eq!(names.len(), 1);
    assert_ne!(names[0], removed);

    cleanup(&dir);
}

#[test]
fn reorder_never_loses_files() {
    let dir = temp_dir("reorder");
    for name in ["a.mp3", "b.mp3", "c.mp3"] {
        write_file(&dir, name, "fake audio");
    }

    let mut tracks = list_tracks(&dir);
    tracks.items.reverse();
    let methods = ApplyMethod {
        reorder: true,
        timestamps: false,
        prefix: false,
    };
    let plan = tracks.to_plan(dir.clone(), methods);

    let mut phases = Vec::new();
    let report = apply_plan(&plan, &mut |phase, _, _| phases.push(phase));
    assert!(
        report.errors.is_empty(),
        "不应出现错误：{:?}",
        report.errors
    );
    assert!(phases.contains(&ApplyPhase::Reorder));

    let names = file_names(&dir);
    assert_eq!(names.len(), 3, "整理后文件数量不能变");
    assert!(names.contains(&"a.mp3".to_string()));
    assert!(names.contains(&"b.mp3".to_string()));
    assert!(names.contains(&"c.mp3".to_string()));
    assert!(
        !dir.join(".filesorter_tmp").exists(),
        "临时目录用完必须清理掉"
    );

    cleanup(&dir);
}

#[test]
fn sortinfo_round_trip_restores_order_and_marks() {
    let dir = temp_dir("sortinfo");
    write_file(&dir, "a.mp3", "fake audio");
    write_file(&dir, "b.mp3", "fake audio");

    let info = SortInfo {
        version: SORTINFO_VERSION,
        order: vec!["b.mp3".to_string(), "a.mp3".to_string()],
        deleted: vec!["a.mp3".to_string()],
        methods: ApplyMethod {
            reorder: true,
            timestamps: false,
            prefix: true,
        },
        extensions: extensions(),
    };
    let path = dir.join(SORTINFO_FILE_NAME);
    std::fs::write(&path, info.to_json()).expect("写入存档");

    let loaded = SortInfo::from_json(&std::fs::read_to_string(&path).expect("读取存档"))
        .expect("存档应当可以解析");
    assert_eq!(loaded, info);

    let mut tracks = list_tracks(&dir);
    tracks.apply_saved(&loaded.order, &loaded.deleted);
    assert_eq!(tracks.target_order(), vec!["b.mp3".to_string()]);
    assert_eq!(tracks.deleted_names(), vec!["a.mp3".to_string()]);

    cleanup(&dir);
}
