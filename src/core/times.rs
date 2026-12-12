//! 文件时间序列计算（纯逻辑）。

use std::time::{Duration, SystemTime};

/// 相邻文件的时间步长（秒）。
///
/// FAT32 的写时间分辨率是 2 秒，步长小于 2 秒会让相邻文件拿到相同的时间戳，
/// 因此统一按 2 秒递增。
pub const TIME_STEP_SECONDS: u64 = 2;

/// 以 base 为第一个文件的时间基准，生成 count 个严格递增的时间戳。
pub fn time_sequence(base: SystemTime, count: usize) -> Vec<SystemTime> {
    (0..count)
        .map(|i| base + Duration::from_secs(i as u64 * TIME_STEP_SECONDS))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_is_strictly_increasing() {
        let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let times = time_sequence(base, 5);
        assert_eq!(times.len(), 5);
        for pair in times.windows(2) {
            assert!(pair[1] > pair[0], "时间序列必须严格递增");
        }
    }

    #[test]
    fn step_is_two_seconds() {
        let base = SystemTime::UNIX_EPOCH;
        let times = time_sequence(base, 3);
        assert_eq!(times[0], base);
        assert_eq!(times[1], base + Duration::from_secs(2));
        assert_eq!(times[2], base + Duration::from_secs(4));
        assert_eq!(TIME_STEP_SECONDS, 2);
    }

    #[test]
    fn empty_sequence_is_empty() {
        assert!(time_sequence(SystemTime::UNIX_EPOCH, 0).is_empty());
    }
}
