//! 应用内播放：单实例播放，不支持的格式回退系统默认播放器。
//!
//! Win7 兼容分支用 rodio 0.19（rodio 0.21 依赖了新版 rustc 才有的"不可达变体"写法，
//! 在 Rust 1.77 上编不过）。

use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::process::Command;

use rodio::{Decoder, OutputStream, Sink};

/// 当前的播放状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Playback {
    /// 正在应用内播放。
    Playing(String),
    /// 该格式无法解码，已用系统默认程序打开（无法再停止）。
    OpenedExternally(String),
    /// 已停止。
    Stopped,
}

/// 单实例播放器：播放新文件时会自动停掉上一个。
pub struct AudioPlayer {
    /// 输出流，必须比播放队列活得久，否则声音会中断。
    stream: Option<OutputStream>,
    /// rodio 播放队列。
    player: Option<Sink>,
    /// 当前播放的文件名。
    current: Option<String>,
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioPlayer {
    /// 构造一个尚未播放任何文件的播放器。
    pub fn new() -> Self {
        Self {
            stream: None,
            player: None,
            current: None,
        }
    }

    /// 播放或停止指定文件。
    ///
    /// 正在播放同一个文件时停止它；播放别的文件时先停掉当前播放。
    /// 格式无法解码时回退到系统默认程序。
    pub fn toggle(&mut self, path: &Path) -> Result<Playback, String> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        if self.current.as_deref() == Some(name.as_str()) {
            self.stop();
            return Ok(Playback::Stopped);
        }
        self.stop();

        match self.play_inner(path) {
            Ok(()) => {
                self.current = Some(name.clone());
                Ok(Playback::Playing(name))
            }
            Err(decode_error) => {
                open_with_default_app(path).map_err(|open_error| {
                    format!("无法播放（{decode_error}），用系统播放器打开也失败了：{open_error}")
                })?;
                Ok(Playback::OpenedExternally(name))
            }
        }
    }

    /// 停止播放。
    pub fn stop(&mut self) {
        if let Some(player) = &self.player {
            player.stop();
        }
        self.player = None;
        self.stream = None;
        self.current = None;
    }

    /// 当前正在播放的文件名。
    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// 真正开始播放：打开音频设备并解码文件。
    fn play_inner(&mut self, path: &Path) -> Result<(), String> {
        let file = File::open(path).map_err(|err| err.to_string())?;
        let decoder = Decoder::new(BufReader::new(file)).map_err(|err| err.to_string())?;
        let (stream, handle) = OutputStream::try_default().map_err(|err| err.to_string())?;
        let sink = Sink::try_new(&handle).map_err(|err| err.to_string())?;
        sink.append(decoder);
        self.stream = Some(stream);
        self.player = Some(sink);
        Ok(())
    }
}

/// 用系统默认程序打开文件（用于无法解码的格式）。
pub fn open_with_default_app(path: &Path) -> Result<(), String> {
    Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}
