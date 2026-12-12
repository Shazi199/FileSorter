//! 文件整理规则：纯数据与纯逻辑，不触碰 GUI 状态。

pub mod extensions;
pub mod model;
pub mod prefix;
pub mod rule;
pub mod sortinfo;
pub mod times;

pub use extensions::DEFAULT_EXTENSIONS;
pub use model::{ApplyMethod, ApplyPlan, TrackItem, TrackList};
pub use prefix::{apply_prefix, format_prefix, strip_prefix};
pub use rule::{Rule, RuleAction, RuleSet};
pub use sortinfo::{SortInfo, SORTINFO_FILE_NAME, SORTINFO_VERSION};
pub use times::{time_sequence, TIME_STEP_SECONDS};
