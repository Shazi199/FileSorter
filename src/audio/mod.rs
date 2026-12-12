//! 播放层：应用内播放与系统默认播放器回退。

pub mod player;

pub use player::{open_with_default_app, AudioPlayer, Playback};
