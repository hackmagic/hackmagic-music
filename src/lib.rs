//! HackMagic Music Player - Core library
//! Shared between CLI (`hm`) and GUI (`hm-gui`) binaries.

#![recursion_limit = "1024"]

pub mod ai;
pub mod audio_common;

use std::sync::OnceLock;

/// Global Tokio runtime shared across the entire application.
///
/// All blocking CLI/daemon paths call `block_on` on this instance instead of
/// creating a fresh `Runtime` per operation: a new runtime spawns its own worker
/// threads and I/O driver, which is pure overhead when the call is short-lived.
pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Runtime::new().unwrap_or_else(|e| {
            // 创建 runtime 失败基本等于系统资源耗尽，没有可恢复路径；
            // 记录错误后直接终止，避免在半初始化状态下继续运行。
            tracing::error!("Failed to create Tokio runtime: {e}");
            std::process::abort()
        })
    })
}
pub mod bass;
pub mod charset;
pub mod cli;
pub mod color;
pub mod commands;
pub mod config;
pub mod core;
pub mod error;
pub mod ffmpeg_engine;
#[cfg(target_os = "windows")]
pub mod mci_engine;
pub mod rodio_engine;
pub mod rodio_common;
pub mod symphonia_engine;
pub mod lyric;
pub mod lastfm;
pub mod media;
pub mod online;
pub mod playlist_format;
pub mod cuesheet;
pub mod multi_version;
pub mod osu;
pub mod hotkey;
pub mod rpc;
pub mod util;
pub mod tag;
pub mod vecdb;
pub mod play_stats;
pub mod source;
pub mod smtc;
#[cfg(target_os = "windows")]
pub mod tray;
pub mod gui;
pub mod ui_test;