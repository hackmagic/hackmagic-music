pub mod desktop_lyrics;
pub mod dialogs;
pub mod i18n;
pub mod layout;
pub mod lyric_download;
pub mod lyric_editor;
mod lyric_panels;
mod menus;
mod modals;
mod panels;
mod playlist_view;
pub mod responsive;
pub mod spectrum;
pub mod styles;
pub mod theme;

use crate::config::Config;
use crate::core::engine_trait::EngineType;
use crate::core::player::Player;
use crate::core::playlist::Track;
use async_channel::unbounded;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_component::scroll::ScrollableElement;
use gpui_component::slider::{Slider, SliderState, SliderValue};
use gpui_component::{h_flex, v_flex, IconName, Root};
use i18n::{Locale, Tr};
use lru::LruCache;
use responsive::{LayoutMode, ResponsiveState};
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use theme::{UiColors, LEFT_PANEL_WIDTH};

static ACTIVE_PANEL: AtomicU8 = AtomicU8::new(0);
static MINI_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Window size (px) before entering mini mode, restored on exit.
static PRE_MINI_SIZE: std::sync::Mutex<Option<(f32, f32)>> = std::sync::Mutex::new(None);
static STATUSBAR_VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static MENUBAR_VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static _MEDIA_LIB_SCANNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static FB_PENDING_DIR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
static RPC_SERVER_RUNNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static SLEEP_TIMER_ACTIVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
static ALWAYS_ON_TOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DESKTOP_LYRICS_WINDOW_OPEN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn runtime() -> &'static tokio::runtime::Runtime {
    crate::runtime()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Panel {
    Playlist,
    MediaLib,
    Search,
    FileBrowser,
    Lyrics,
    LyricEditor,
    LyricDownload,
    Equalizer,
    Settings,
    OnlineSources,
}

impl Panel {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Panel::Playlist,
            1 => Panel::FileBrowser,
            2 => Panel::MediaLib,
            3 => Panel::Search,
            4 => Panel::Lyrics,
            5 => Panel::LyricEditor,
            6 => Panel::LyricDownload,
            7 => Panel::Equalizer,
            8 => Panel::Settings,
            9 => Panel::OnlineSources,
            _ => Panel::Playlist,
        }
    }
    fn _to_u8(self) -> u8 {
        match self {
            Panel::Playlist => 0,
            Panel::FileBrowser => 1,
            Panel::MediaLib => 2,
            Panel::Search => 3,
            Panel::Lyrics => 4,
            Panel::LyricEditor => 5,
            Panel::LyricDownload => 6,
            Panel::Settings => 8,
            Panel::Equalizer => 7,
            Panel::OnlineSources => 9,
        }
    }
}

pub fn run(cx: &mut App) {
    tracing::info!("[GUI] run() entered — opening window");
    let _ = cx.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some("HackMagic Music Player".into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: gpui::Size {
                    width: px(1200.0),
                    height: px(800.0),
                },
            })),
            window_min_size: Some(gpui::Size {
                width: px(480.0),
                height: px(360.0),
            }),
            ..Default::default()
        },
        |window, cx| {
            tracing::info!("[GUI] Window callback entered — creating InputStates");
            let url_state = cx.new(|c| InputState::new(window, c));
            let global_tr = i18n::global_tr();
            let search_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_search_media));
            let editor_title_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_title));
            let editor_artist_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_artist));
            let editor_album_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_album));
            let editor_genre_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_genre));
            let editor_year_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_year));
            let editor_track_num_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_track_num));
            let editor_rating_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.ph_rating));
            let online_search_input =
                cx.new(|c| InputState::new(window, c).placeholder(global_tr.online_search_hint));
            tracing::info!("[GUI] InputStates created — creating MusicPlayer entity");
            let content = cx.new(|cx| {
                MusicPlayer::new(
                    cx,
                    url_state,
                    search_input,
                    editor_title_input,
                    editor_artist_input,
                    editor_album_input,
                    editor_genre_input,
                    editor_year_input,
                    editor_track_num_input,
                    editor_rating_input,
                    online_search_input,
                )
            });
            tracing::info!("[GUI] MusicPlayer entity created — creating Root");
            cx.new(|c| {
                let root = Root::new(content, window, c);
                tracing::info!("[GUI] Root entity created — window callback returning");
                root
            })
        },
    );
}

/// Modal dialogs shown as an overlay on top of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModalKind {
    About,
    SongInfo,
    FormatConvert,
    TrackEditor,
    SimilarTracks,
    Settings,
    Equalizer,
}

/// Copy text to the system clipboard using platform utilities (no extra deps).
fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub(crate) fn copy_text_to_clipboard(text: &str) {
    #[cfg(windows)]
    {
        use std::process::{Command, Stdio};
        let _ = Command::new("cmd")
            .args(["/c", "clip"])
            .stdin(Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                if let Some(stdin) = child.stdin.as_mut() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                child.wait()
            });
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pbcopy").arg(text).status();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xclip")
            .arg("-selection")
            .arg("clipboard")
            .arg(text)
            .status();
    }
}

/// Render a `Lyrics` object back into an LRC string so it can be saved
/// to disk or embedded into a tag. Mirrors the `[mm:ss.xx]text` format.
fn lyrics_to_lrc_string(lyrics: &crate::lyric::parser::Lyrics) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    if !lyrics.title.is_empty() {
        let _ = writeln!(out, "[ti:{}]", lyrics.title);
    }
    if !lyrics.artist.is_empty() {
        let _ = writeln!(out, "[ar:{}]", lyrics.artist);
    }
    if !lyrics.album.is_empty() {
        let _ = writeln!(out, "[al:{}]", lyrics.album);
    }
    if lyrics.offset_ms != 0 {
        let _ = writeln!(out, "[offset:{}]", lyrics.offset_ms);
    }
    for line in &lyrics.lines {
        let total_ms = line.time_ms;
        let mins = total_ms / 60_000;
        let secs = (total_ms % 60_000) / 1_000;
        let cs = (total_ms % 1_000) / 10;
        let _ = write!(out, "[{:02}:{:02}.{:02}]", mins, secs, cs);
        out.push_str(&line.text);
        out.push('\n');
    }
    out
}

/// View mode for the now-playing center area (cover / lyrics / spectrum).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NowPlayingView {
    Cover,
    Lyrics,
    Spectrum,
}

#[allow(dead_code)]
pub struct MusicPlayer {
    player: Arc<Player>,
    colours: UiColors,
    tr: &'static Tr,
    title: String,
    artist: String,
    album: String,
    position: f64,
    duration: f64,
    volume: u32,
    is_playing: bool,
    is_muted: bool,
    volume_before_mute: u32,
    is_favourite: bool,
    maximized: bool,
    volume_slider: Entity<SliderState>,
    speed_slider: Entity<SliderState>,
    responsive: ResponsiveState,
    eq_open: bool,
    lyric_visible: bool,
    media_lib_open: bool,
    lyric_state: desktop_lyrics::LyricsState,
    last_lpc_path: String,
    pending_track_path: Option<String>,
    editor_state: lyric_editor::LyricEditorState,
    /// Last format-conversion result message shown in the convert dialog.
    format_convert_status: Option<String>,
    /// Online tag search result (title, artist, album, year) waiting to be
    /// applied to the track editor inputs when the modal opens.
    pending_online_tags: Option<(String, String, String, String)>,
    show_editor: bool,
    download_state: lyric_download::LyricDownloadState,
    pending_download_rx: Option<std::sync::mpsc::Receiver<lyric_download::DownloadEvent>>,
    pending_download_tx: Option<std::sync::mpsc::Sender<lyric_download::DownloadEvent>>,
    current_track_path_for_download: String,
    /// Decoded album-art image path, refreshed on track change (None = no cover).
    album_art: Option<PathBuf>,
    /// Playlist search/filter state
    playlist_filter_text: String,
    playlist_filter_mode: PlaylistFilterMode,
    playlist_sort_field: PlaylistSortField,
    playlist_sort_asc: bool,
    playlist_view_mode: PlaylistViewMode,
    /// Playlist drag-drop reorder state
    playlist_drag_from: Option<usize>,
    playlist_drag_to: Option<usize>,
    playlist_drag_active: bool,
    /// Multi-selection for playlist delete-from-list / delete-from-disk.
    /// Empty = no selection. Maintained by render_playlist click handlers.
    playlist_selected: std::collections::HashSet<usize>,
    /// Recently played track file paths (most recent first), capped
    recent_tracks: VecDeque<String>,
    /// Media library cached data (loaded once per session, not on every render).
    media_lib_cache: Option<crate::media::MediaLib>,
    media_lib_category: MediaLibCategory,
    media_lib_selected: Option<String>,
    media_lib_search: String,
    /// Cached sidebar items (artists/albums/genres etc.) — recomputed only on category change.
    media_lib_sidebar_cache: Vec<String>,
    /// Cached list items for current selection — recomputed only on category/selection change.
    media_lib_list_cache: Vec<ViewEntry>,
    /// Tracks which (category, selected) the cache was built for.
    media_lib_cache_key: (MediaLibCategory, Option<String>),
    /// Cached total duration in seconds (recomputed when lib changes).
    media_lib_total_dur: u64,
    /// Equalizer state
    eq_enabled: bool,
    eq_sliders: Vec<Entity<SliderState>>,
    eq_preset_name: String,
    /// Current playback error message (shown in status bar / overlay)
    playback_error: Option<String>,
    settings_tab: dialogs::SettingsTab,
    /// Open URL dialog state
    url_dialog_open: bool,
    url_state: Entity<InputState>,
    /// Search panel input state (created in `run`, passed to `new`)
    search_input: Entity<InputState>,
    /// Lyrics offset in milliseconds (positive = shifted later)
    lyric_offset_ms: i64,
    /// Whether to show the lyric translation line
    lyric_show_translation: bool,
    /// Desktop lyrics overlay toggle
    desktop_lyrics_open: bool,
    /// Current modal dialog (None = no dialog open)
    modal: Option<ModalKind>,
    /// Now-playing center view (cover / lyrics / spectrum)
    now_playing_view: NowPlayingView,
    /// Track editor state (used when modal == Some(ModalKind::TrackEditor))
    editor_track_idx: Option<usize>,
    /// Scroll handle for the playlist list (drives virtual scrolling via uniform_list).
    playlist_scroll_handle: UniformListScrollHandle,
    /// Cached Config to avoid file I/O every frame in render_playlist.
    config_cache: crate::config::Config,
    /// LRU cache for extracted album art (track_path → temp_cover_path).
    cover_cache: std::sync::Mutex<LruCache<String, PathBuf>>,
    editor_title_input: Entity<InputState>,
    editor_artist_input: Entity<InputState>,
    editor_album_input: Entity<InputState>,
    editor_genre_input: Entity<InputState>,
    editor_year_input: Entity<InputState>,
    editor_track_num_input: Entity<InputState>,
    editor_rating_input: Entity<InputState>,
    /// Similar tracks results (shown when modal == Some(ModalKind::SimilarTracks))
    similar_tracks: Vec<crate::vecdb::SearchHit>,
    /// Source path for the similar tracks search
    similar_tracks_source: String,
    /// Online source search input
    online_search_input: Entity<InputState>,
    /// Currently selected online source index
    online_selected_source: usize,
    /// Online search results
    online_results: Vec<crate::source::SourceTrack>,
    /// Whether online search is in progress
    online_searching: bool,
    /// Last online search status message
    online_status: String,
    /// File browser state
    fb_current_dir: String,
    fb_entries: Vec<FsEntry>,
}

/// A single entry in the file browser.
#[derive(Clone)]
struct FsEntry {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
}

/// Filter mode for the playlist
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaylistFilterMode {
    All,
    Artist,
    Album,
    _Genre,
    Favorites,
    Recent,
}

/// Playlist column sort field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaylistSortField {
    Title,
    Artist,
    Album,
    Duration,
}

/// View mode for the playlist dock
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlaylistViewMode {
    Detail,
    Compact,
}

/// Media library browsing category
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaLibCategory {
    AllTracks,
    Artists,
    Albums,
    Genres,
    Years,
    FileTypes,
    Bitrates,
    Recent,
    Rating,
}

/// Run a blocking (Win32 modal) operation — notably `rfd` file dialogs — on a
/// separate OS thread, then deliver the result back to the GPUI main thread and
/// apply it via `apply`.
///
/// This is required because `rfd` drives its own nested Win32 message loop.
/// Invoking it synchronously inside a GPUI event handler re-enters the message
/// pump while `App` is already borrowed, which panics ("already borrowed")
/// inside the non-unwinding window procedure and aborts the process.
///
/// Two variants exist because `Context<MusicPlayer>` does not `DerefMut` to
/// `App`: in-view handlers receive `&mut Context<MusicPlayer>` (use
/// `run_blocking_dialog`), while menu callbacks receive `&mut App` (use
/// `run_blocking_dialog_app` and pass a `WeakEntity`).
fn run_blocking_dialog_app<T, F, A>(
    cx: &mut App,
    weak: &gpui::WeakEntity<MusicPlayer>,
    build: F,
    apply: A,
) where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    A: FnOnce(T, &mut MusicPlayer, &mut Context<MusicPlayer>) + 'static,
{
    let weak_clone = weak.clone();
    let (tx, rx) = unbounded::<T>();
    runtime().spawn_blocking(move || {
        let _ = tx.send_blocking(build());
    });
    cx.spawn(async move |cx| {
        // Wait for the background thread result. The `.await` yields back to
        // the GPUI executor, so by the time `update` runs we're outside any
        // outer `App::borrow_mut()` frame (e.g. render / event dispatch).
        // Without this yield, calling `weak.update` from a synchronous spawn
        // re-enters the GPUI message pump while `App` is already borrowed,
        // which panics ("RefCell already borrowed") inside the non-unwinding
        // window procedure and aborts the process.
        if let Ok(result) = rx.recv().await {
            // Yield once to ensure we don't run inside the same borrow frame.
            cx.background_executor()
                .timer(std::time::Duration::from_millis(0))
                .await;
            let _ = weak_clone.update(cx, |this, cx| apply(result, this, cx));
        }
    })
    .detach();
}

/// Typed-context variant — `Context::spawn` already provides the `WeakEntity`.
fn run_blocking_dialog<T, F, A>(cx: &mut Context<MusicPlayer>, build: F, apply: A)
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
    A: FnOnce(T, &mut MusicPlayer, &mut Context<MusicPlayer>) + 'static,
{
    let (tx, rx) = unbounded::<T>();
    runtime().spawn_blocking(move || {
        let _ = tx.send_blocking(build());
    });
    cx.spawn(async move |this, cx| {
        // Same yield-once trick as `run_blocking_dialog_app`: ensure we don't
        // run inside the same `App` borrow frame that triggered the dialog.
        if let Ok(result) = rx.recv().await {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(0))
                .await;
            let _ = this.update(cx, |this, cx| apply(result, this, cx));
        }
    })
    .detach();
}

impl MusicPlayer {
    // Many editor inputs are passed individually because they are created once
    // in the GUI entry point; grouping them would ripple through src/bin/gui.rs.
    #[allow(clippy::too_many_arguments)]
    fn new(
        cx: &mut Context<Self>,
        url_state: Entity<InputState>,
        search_input: Entity<InputState>,
        editor_title_input: Entity<InputState>,
        editor_artist_input: Entity<InputState>,
        editor_album_input: Entity<InputState>,
        editor_genre_input: Entity<InputState>,
        editor_year_input: Entity<InputState>,
        editor_track_num_input: Entity<InputState>,
        editor_rating_input: Entity<InputState>,
        online_search_input: Entity<InputState>,
    ) -> Self {
        tracing::info!("[GUI] MusicPlayer::new() entered");
        // `load_or_create`: the GUI is the second entry point that materialises
        // a default config.toml on a fresh install. Everything else uses the
        // pure-read `Config::load()`.
        let cfg = Config::load_or_create();
        tracing::info!("[GUI] Config loaded, engine={}", &cfg.play.engine);
        let engine = EngineType::try_from_str(&cfg.play.engine)
            .unwrap_or_else(|| {
                tracing::warn!(
                    "[GUI] Unknown engine '{}' in config, defaulting to BASS",
                    cfg.play.engine
                );
                EngineType::Bass
            });
        tracing::info!("[GUI] Creating Player with {:?} engine", engine);
        let player = Arc::new(Player::new(engine));

        // Engine init may fail (missing DLLs); try configured → FFmpeg → Rodio.
        tracing::info!("[GUI] Calling player.init()...");
        let player = if let Err(e) = player.init() {
            let attempted = EngineType::try_from_str(&cfg.play.engine).unwrap_or(EngineType::Bass);
            if attempted == EngineType::Bass {
                tracing::warn!("[GUI] BASS init failed ({}), trying FFmpeg", e);
                let fb1 = Arc::new(Player::new(EngineType::Ffmpeg));
                if let Err(e1) = fb1.init() {
                    tracing::warn!("[GUI] FFmpeg also failed ({e1}), trying Rodio");
                    let fb2 = Arc::new(Player::new(EngineType::Rodio));
                    if let Err(e2) = fb2.init() {
                        tracing::error!("[GUI] Fatal: no audio engine: {e2}");
                        std::process::exit(1);
                    }
                    fb2.set_volume(cfg.play.default_volume).ok();
                    tracing::info!("[GUI] Fallback Rodio engine initialized");
                    fb2
                } else {
                    fb1.set_volume(cfg.play.default_volume).ok();
                    tracing::info!("[GUI] Fallback FFmpeg engine initialized");
                    fb1
                }
            } else {
                tracing::error!("[GUI] Failed to initialize {} engine: {e}", cfg.play.engine);
                std::process::exit(1);
            }
        } else {
            player.set_volume(cfg.play.default_volume).ok();
            tracing::info!(
                "[GUI] Primary engine initialized, volume set to {}",
                cfg.play.default_volume
            );
            player
        };

        let dark = cfg.appearance.dark_mode;
        let theme_name = theme::ThemeName::from_config(&cfg.appearance.theme);
        let colours = UiColors::build(dark, &theme_name);
        let lang = i18n::Lang::from_config(&cfg.general.language);
        let tr = Locale::new(lang).tr;

        let vol = cfg.play.default_volume;
        let volume_slider = cx.new(|_cx| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(vol as f32)
        });

        let speed_val = cfg.play.speed;
        let speed_slider = cx.new(|_cx| {
            SliderState::new()
                .min(0.5)
                .max(2.0)
                .step(0.05)
                .default_value(speed_val as f32)
        });
        let _sp_slider = speed_slider.clone();
        let sp_player = player.clone();
        let _ = cx.subscribe(&speed_slider, move |_, entity, _window, cx| {
            let val = entity.read(cx).value();
            if let SliderValue::Single(v) = val {
                let _ = sp_player.set_speed(v);
            }
        });

        let _ = cx.subscribe(&volume_slider, |this, entity, _window, cx| {
            let val = entity.read(cx).value();
            if let SliderValue::Single(v) = val {
                this.volume = v as u32;
                let _ = this.player.set_volume(this.volume);
            }
        });

        if cfg.media_lib.auto_scan && !cfg.media_lib.media_dirs.is_empty() {
            let dirs = cfg.media_lib.media_dirs.clone();
            // 只在媒体库为空时自动扫描，避免每次启动都扫描大量文件导致卡顿
            tracing::info!("[GUI] Media lib auto_scan enabled, loading existing lib...");
            let existing = crate::media::MediaLib::load();
            if existing.entries.is_empty() {
                // Capture a weak handle to self so the background scan can
                // refresh `media_lib_cache` and trigger a repaint when done.
                let _weak = cx.weak_entity();
                runtime().spawn_blocking(move || {
                    let total = dirs.len();
                    for (i, dir) in dirs.iter().enumerate() {
                        tracing::info!("[MediaLib] 扫描进度: {}/{} 目录", i + 1, total);
                        match crate::media::scan_directory(dir, true, None) {
                            Ok(entries) => {
                                let mut lib = crate::media::MediaLib::load();
                                for e in entries {
                                    lib.upsert(e);
                                }
                                let _ = lib.save();
                            }
                            Err(e) => tracing::warn!("Scan failed {}: {}", dir, e),
                        }
                    }
                    tracing::info!("[MediaLib] 初始化扫描完成");
                    // Cache refresh deferred — cannot use cx in std::thread
                });
            } else {
                tracing::info!(
                    "[MediaLib] 跳过自动扫描（已有 {} 条记录）",
                    existing.entries.len()
                );
            }
        }
        tracing::info!("[GUI] Media lib check done — setting up 30fps timer");

        // ── 30fps repaint loop: drives progress bar, spectrum, and lyrics
        //    updates during playback. Player state is polled from render() now,
        //    not here; this timer only processes deferred I/O and calls notify.
        //    The loading guard skips dispatches during BASS blocking operations.
        //    Kopuz reference: audio engine runs independently, UI reads state
        //    reactively via render(), never polls from background tasks.
        let player_loading = std::sync::Arc::clone(&player.loading);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(33))
                    .await;
                // Skip updates while engine is performing a blocking operation (e.g. BASS open)
                if player_loading.load(std::sync::atomic::Ordering::SeqCst) {
                    continue;
                }
                // Process deferred track-change I/O (lyrics + cover) on background thread
                let pending_info = this
                    .update(cx, |this, _| {
                        let path = this.pending_track_path.take();
                        let show_trans = this.lyric_show_translation;
                        let pos_ms =
                            ((this.position * 1000.0) as i64 + this.lyric_offset_ms).max(0) as u64;
                        (path, show_trans, pos_ms)
                    })
                    .ok();
                if let Some((Some(ref p), show_trans, pos_ms)) = pending_info {
                    if !p.is_empty() {
                        let lyrics = Self::load_lyrics_raw(p, show_trans, pos_ms);
                        let cover = Self::do_extract_cover(p);
                        let _ = this.update(cx, |this, _| {
                            if let Some(l) = lyrics {
                                this.lyric_state.update(Some(l), pos_ms);
                            }
                            this.album_art = cover;
                        });
                    }
                }
                // Yield then notify render — render() now reads player state directly
                cx.background_executor()
                    .timer(std::time::Duration::ZERO)
                    .await;
                if this.update(cx, |_this, cx| cx.notify()).is_err() {
                    // 窗口已销毁（应用退出中）：终止轮询，属正常关停而非错误
                    tracing::debug!("[Timer] entity released, repaint loop exiting");
                    // 关停前把 vecdb 日志折叠进基础文件，避免退出后留下
                    // 未压缩的日志（数据本身不会丢，启动时会重放）。
                    if let Some(db) = crate::vecdb::try_global_db() {
                        if let Err(e) = db.flush() {
                            tracing::warn!("[GUI] vecdb flush on shutdown failed: {}", e);
                        }
                    }
                    break;
                }
            }
        })
        .detach();

        // Build the 10 EQ band sliders and wire each to the audio engine.
        // Initial values come from EqConfig (restored below via default_value).
        let eq_sliders: Vec<Entity<SliderState>> = (0..10)
            .map(|i| {
                let g = cfg.eq.gains.get(i).copied().unwrap_or(0).clamp(-12, 12) as f32;
                cx.new(|_cx| {
                    SliderState::new()
                        .min(-12.0)
                        .max(12.0)
                        .step(0.5)
                        .default_value(g)
                })
            })
            .collect();
        for (i, slider) in eq_sliders.iter().enumerate() {
            let _ = cx.subscribe(slider, move |this, entity, _window, cx| {
                if !this.eq_enabled {
                    return;
                }
                if let SliderValue::Single(v) = entity.read(cx).value() {
                    let _ = this.player.eq_set(i, v as i32);
                }
            });
        }

        // Restore EQ state from config: apply gains to player + enable engine.
        {
            let eq_cfg = &cfg.eq;
            player.eq_enable(eq_cfg.enabled);
            if eq_cfg.enabled {
                for (i, &g) in eq_cfg.gains.iter().enumerate() {
                    let _ = player.eq_set(i, g);
                }
            } else {
                for i in 0..10 {
                    let _ = player.eq_set(i, 0);
                }
            }
        }

        // Init hotkey message window so CLI commands can forward to us
        tracing::info!("[GUI] Initializing hotkey system...");
        crate::hotkey::init(player.clone());
        tracing::info!("[GUI] Hotkey system initialized — building MusicPlayer struct");

        // Initialise the local vector DB so play-time lyric indexing works
        // from the GUI (indexing is skipped gracefully if this fails).
        let vecdb_path = crate::vecdb::default_db_path();
        if let Some(parent) = std::path::Path::new(&vecdb_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = crate::vecdb::init_vecdb(&vecdb_path) {
            tracing::warn!("[GUI] vecdb init failed: {}", e);
        }

        tracing::info!("[GUI] MusicPlayer::new() returning");
        Self {
            player,
            colours,
            tr,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            position: 0.0,
            duration: 0.0,
            volume: cfg.play.default_volume,
            is_playing: false,
            is_muted: false,
            volume_before_mute: 80,
            is_favourite: false,
            maximized: false,
            volume_slider,
            speed_slider,
            responsive: ResponsiveState::new(1200.0, 800.0),
            eq_open: false,
            lyric_visible: true,
            media_lib_open: false,
            lyric_state: desktop_lyrics::LyricsState::new(),
            last_lpc_path: String::new(),
            pending_track_path: None,
            editor_state: lyric_editor::LyricEditorState::new(),
            format_convert_status: None,
            pending_online_tags: None,
            show_editor: false,
            download_state: lyric_download::LyricDownloadState::new(),
            pending_download_rx: None,
            pending_download_tx: None,
            current_track_path_for_download: String::new(),
            album_art: None,
            playlist_filter_text: String::new(),
            playlist_filter_mode: PlaylistFilterMode::All,
            playlist_sort_field: PlaylistSortField::Title,
            playlist_sort_asc: true,
            playlist_view_mode: PlaylistViewMode::Detail,
            playlist_drag_from: None,
            playlist_drag_to: None,
            playlist_drag_active: false,
            playlist_selected: std::collections::HashSet::new(),
            recent_tracks: VecDeque::new(),
            media_lib_cache: Some(crate::media::MediaLib::load()),
            media_lib_category: MediaLibCategory::AllTracks,
            media_lib_selected: None,
            media_lib_search: String::new(),
            media_lib_sidebar_cache: Vec::new(),
            media_lib_list_cache: Vec::new(),
            media_lib_cache_key: (MediaLibCategory::Rating, Some("__init__".into())),
            media_lib_total_dur: 0,
            eq_enabled: false,
            eq_sliders,
            eq_preset_name: tr.eq_custom.to_string(),
            playback_error: None,
            settings_tab: dialogs::SettingsTab::General,
            url_dialog_open: false,
            url_state,
            search_input,
            lyric_offset_ms: 0,
            lyric_show_translation: false,
            desktop_lyrics_open: false,
            modal: None,
            now_playing_view: NowPlayingView::Cover,
            editor_track_idx: None,
            editor_title_input,
            editor_artist_input,
            editor_album_input,
            editor_genre_input,
            editor_year_input,
            editor_track_num_input,
            editor_rating_input,
            similar_tracks: Vec::new(),
            similar_tracks_source: String::new(),
            online_search_input,
            // Honour `source.default` from config (previously the panel always
            // started at index 0, so the config had no effect in the GUI). Fall
            // back to 0 when the configured id is not an enabled source.
            online_selected_source: crate::source::default_selected_index(
                &cfg.source.default,
                &cfg.source.enabled,
            ),
            online_results: Vec::new(),
            online_searching: false,
            online_status: String::new(),
            fb_current_dir: std::env::current_dir()
                .map_or_else(|_| "C:\\".to_string(), |h| h.to_string_lossy().to_string()),
            fb_entries: Vec::new(),
            playlist_scroll_handle: UniformListScrollHandle::default(),
            config_cache: cfg,
            cover_cache: std::sync::Mutex::new(LruCache::new(
                std::num::NonZeroUsize::new(100).unwrap(),
            )),
        }
    }

    fn _poll_player_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.poll_player_state_inner(window, cx);
    }

    /// Window-less variant used by the 30fps repaint timer (which runs inside
    /// `this.update(cx, …)` and has no `&mut Window` handle). See the comment
    /// at the spawn site for why polling moved out of `render()`.
    fn _poll_player_state_in_render(&mut self, _cx: &mut Context<Self>) {
        // Stub — volume sync only works in the render() path that has &mut Window.
    }

    /// Shared body of `poll_player_state` and `poll_player_state_in_render`.
    /// Reads position/duration/volume/state directly from engine (atomic-fast),
    /// and track info / spectrum / peaks from the lock-free `EngineStatus` snapshot.
    fn _poll_player_state_without_window(&mut self, _cx: &mut Context<Self>) {
        self.poll_download_events();
        let snap = self.player.status.load();
        self.position = snap.position_secs;
        self.duration = snap.duration_secs;
        self.volume = snap.volume;
        self.is_playing = snap.state == crate::core::engine_trait::EngineState::Playing;
        self.is_muted = snap.volume == 0;
        // Without window, can't update slider entity — sync happens in render()
        self.sync_track_display(&snap);
    }

    fn poll_player_state_inner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.poll_download_events();
        let snap = self.player.status.load();
        self.position = snap.position_secs;
        self.duration = snap.duration_secs;
        self.volume = snap.volume;
        self.is_playing = snap.state == crate::core::engine_trait::EngineState::Playing;
        self.is_muted = snap.volume == 0;

        // Sync volume slider with external volume changes (mute, hotkeys, etc.)
        let vol = self.volume;
        self.volume_slider.update(cx, |s, cx2| {
            s.set_value(SliderValue::Single(vol as f32), window, cx2);
        });

        self.sync_track_display(&snap);

        // Auto-advance to the next track when the current one ends
        // (repeat-mode aware). The advance itself runs on a blocking thread
        // because it may decode/open the next track.
        if self.player.should_advance() {
            let p = self.player.clone();
            runtime().spawn_blocking(move || {
                let _ = p.advance_if_ended();
            });
        }
    }
    fn sync_track_display(&mut self, snap: &crate::core::engine_trait::EngineStatus) {
        if snap.current_track_index.is_some() {
            let display = if !snap.current_track_title.is_empty() {
                snap.current_track_title.clone()
            } else {
                std::path::Path::new(&snap.current_track_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            };
            let artist = if !snap.current_track_artist.is_empty() {
                snap.current_track_artist.clone()
            } else {
                self.tr.info_unknown_artist.into()
            };
            let album = if !snap.current_track_album.is_empty() {
                snap.current_track_album.clone()
            } else {
                String::new()
            };
            if self.title != display {
                self.title = display;
            }
            if self.artist != artist {
                self.artist = artist;
            }
            if self.album != album {
                self.album = album;
            }
            self.is_favourite = snap.current_track_is_favourite;

            // Auto-load lyrics when track changes
            let track_path = &snap.current_track_path;
            if *track_path != self.last_lpc_path {
                self.last_lpc_path = track_path.clone();
                self.current_track_path_for_download = track_path.clone();
                self.pending_track_path = Some(track_path.clone());
                // Track recently played (most recent first), capped at 50
                self.recent_tracks.retain(|p| p != track_path);
                self.recent_tracks.push_front(track_path.clone());
                if self.recent_tracks.len() > 50 {
                    self.recent_tracks.pop_back();
                }
            }
            // Update download state keyword from current track
            if (!snap.current_track_title.is_empty() || !snap.current_track_artist.is_empty())
                && (self.download_state.keyword.is_empty()
                    || self.download_state.track_title != snap.current_track_title)
            {
                self.download_state
                    .auto_fill(&snap.current_track_title, &snap.current_track_artist);
            }
        }

        // Apply offset delta from desktop lyrics context menu
        self.lyric_offset_ms += desktop_lyrics::take_offset_delta();

        // Handle lyric reload request from context menu
        if desktop_lyrics::should_reload() {
            self.load_lyrics_for_track(&self.current_track_path_for_download.clone());
        }

        // Update lyrics progress every frame (apply user offset adjustment)
        let lyric_ms = ((self.position * 1000.0) as i64 + self.lyric_offset_ms).max(0) as u64;
        self.lyric_state.recompute(lyric_ms);
    }

    /// Extract album art for an audio file: prefer an embedded picture, then a
    /// sidecar `cover`/`folder`/`album`/`front` image in the same directory.
    /// Embedded art is written to a temp file so it can be rendered via `gpui::img`.
    /// Results are LRU-cached by track path to avoid repeated extraction.
    fn _extract_cover(&self, file_path: &str) -> Option<PathBuf> {
        {
            let cache = self.cover_cache.lock().unwrap();
            if let Some(cached) = cache.peek(file_path) {
                return Some(cached.clone());
            }
        }
        let cover = Self::do_extract_cover(file_path);
        if let Some(ref path) = cover {
            let mut cache = self.cover_cache.lock().unwrap();
            if let Some(evicted) = cache.push(file_path.to_string(), path.clone()) {
                let _ = std::fs::remove_file(&evicted.1);
            }
        }
        cover
    }

    fn do_extract_cover(file_path: &str) -> Option<PathBuf> {
        if let Ok(pics) = crate::tag::writer::read_pictures(file_path) {
            if let Some((ext, data)) = pics.into_iter().next() {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                file_path.hash(&mut hasher);
                let hash = hasher.finish();
                let tmp = std::env::temp_dir().join(format!("hm_cover_{:016x}.{}", hash, ext));
                if std::fs::write(&tmp, &data).is_ok() {
                    return Some(tmp);
                }
            }
        }
        let path = std::path::Path::new(file_path);
        if let Some(dir) = path.parent() {
            for name in ["cover", "folder", "album", "front"] {
                for ext in ["jpg", "jpeg", "png", "bmp", "webp"] {
                    let cand = dir.join(format!("{}.{}", name, ext));
                    if cand.exists() {
                        return Some(cand);
                    }
                }
            }
        }
        None
    }

    /// Render the album-art box at the given size (real cover, or a grey placeholder).
    fn album_art_element(&self, size: gpui::Pixels, c: &UiColors) -> impl IntoElement {
        match &self.album_art {
            Some(path) => gpui::img(path.clone())
                .size(size)
                .rounded(px(16.0))
                .into_any_element(),
            None => div()
                .size(size)
                .rounded(px(16.0))
                .bg(c.panel)
                .into_any_element(),
        }
    }

    /// Search for and load lyrics for the given audio file path.
    fn load_lyrics_for_track(&mut self, audio_path: &str) {
        if audio_path.is_empty() {
            return;
        }
        let path = std::path::Path::new(audio_path);
        let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let parent = path.parent().unwrap_or(std::path::Path::new("."));

        // Search order: sibling .lrc, then lyrics/ subdirectory
        let sibling_lrc = parent.join(format!("{}.lrc", file_stem));
        let sibling_lrc_lower = parent.join(format!("{}.lrc", file_stem.to_lowercase()));

        let lyrics_dir = parent.join("lyrics");
        let lyrics_dir_lrc = lyrics_dir.join(format!("{}.lrc", file_stem));
        let lyrics_dir_lrc_lower = lyrics_dir.join(format!("{}.lrc", file_stem.to_lowercase()));

        for candidate in [
            &sibling_lrc,
            &sibling_lrc_lower,
            &lyrics_dir_lrc,
            &lyrics_dir_lrc_lower,
        ] {
            if candidate.exists() {
                match crate::lyric::load_lyric_file(candidate.to_str().unwrap_or("")) {
                    Ok(mut lyrics) => {
                        // Honour the "show translation" preference
                        lyrics.translate_mode = if self.lyric_show_translation {
                            crate::lyric::TranslateMode::Separate
                        } else {
                            crate::lyric::TranslateMode::Hidden
                        };
                        tracing::info!("[Lyric] Loaded: {:?}", candidate);
                        self.lyric_state
                            .update(Some(lyrics), (self.position * 1000.0) as u64);
                        return;
                    }
                    Err(e) => {
                        tracing::warn!("[Lyric] Parse error {}: {}", candidate.display(), e);
                    }
                }
            }
        }

        // No lyrics found — clear state
        tracing::debug!("[Lyric] No lyrics found for: {}", audio_path);
        self.lyric_state
            .update(None, (self.position * 1000.0) as u64);
    }

    /// Stateless lyrics loader for background use (no &mut self needed).
    fn load_lyrics_raw(
        audio_path: &str,
        show_translation: bool,
        _position_ms: u64,
    ) -> Option<crate::lyric::Lyrics> {
        if audio_path.is_empty() {
            return None;
        }
        let path = std::path::Path::new(audio_path);
        let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let parent = path.parent().unwrap_or(std::path::Path::new("."));
        let sibling_lrc = parent.join(format!("{}.lrc", file_stem));
        let sibling_lrc_lower = parent.join(format!("{}.lrc", file_stem.to_lowercase()));
        let lyrics_dir = parent.join("lyrics");
        let lyrics_dir_lrc = lyrics_dir.join(format!("{}.lrc", file_stem));
        let lyrics_dir_lrc_lower = lyrics_dir.join(format!("{}.lrc", file_stem.to_lowercase()));
        for candidate in [
            &sibling_lrc,
            &sibling_lrc_lower,
            &lyrics_dir_lrc,
            &lyrics_dir_lrc_lower,
        ] {
            if candidate.exists() {
                match crate::lyric::load_lyric_file(candidate.to_str().unwrap_or("")) {
                    Ok(mut lyrics) => {
                        lyrics.translate_mode = if show_translation {
                            crate::lyric::TranslateMode::Separate
                        } else {
                            crate::lyric::TranslateMode::Hidden
                        };
                        tracing::info!("[Lyric] Loaded: {:?}", candidate);
                        return Some(lyrics);
                    }
                    Err(e) => tracing::warn!("[Lyric] Parse error {}: {}", candidate.display(), e),
                }
            }
        }
        None
    }

    /// Process pending download events from background thread.
    fn poll_download_events(&mut self) {
        if let Some(rx) = &self.pending_download_rx {
            while let Ok(event) = rx.try_recv() {
                match event {
                    lyric_download::DownloadEvent::SearchComplete(results) => {
                        self.download_state.searching = false;
                        match results {
                            Ok(items) => {
                                let count = items.len();
                                self.download_state.results = items;
                                self.download_state.selected_index = None;
                                self.download_state.status =
                                    self.tr.lyd_status_found.replace("{}", &count.to_string());
                                tracing::info!("[LyricDownload] 搜索完成: {} 条结果", count);
                            }
                            Err(e) => {
                                self.download_state.status =
                                    self.tr.lyd_status_search_failed.replace("{}", &e);
                                tracing::warn!("[LyricDownload] 搜索失败: {}", e);
                            }
                        }
                    }
                    lyric_download::DownloadEvent::DownloadComplete { song_id, result } => {
                        self.download_state.downloading = false;
                        match result {
                            Ok(lrc_text) => {
                                // Determine save path
                                let save_path = self.compute_lyric_save_path();
                                match std::fs::write(&save_path, &lrc_text) {
                                    Ok(()) => {
                                        self.download_state.status = self
                                            .tr
                                            .lyd_status_downloaded
                                            .replace("{}", &save_path.display().to_string());
                                        tracing::info!(
                                            "[Lyric下载] 保存到: {}",
                                            save_path.display()
                                        );
                                        // Also update current lyrics
                                        match crate::lyric::load_lyric_file(
                                            save_path.to_str().unwrap_or_default(),
                                        ) {
                                            Ok(lyrics) => {
                                                self.lyric_state.update(
                                                    Some(lyrics),
                                                    (self.position * 1000.0) as u64,
                                                );
                                            }
                                            Err(e) => {
                                                tracing::warn!("[Lyric下载] 加载歌词失败: {}", e);
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        self.download_state.status = self
                                            .tr
                                            .lyd_status_save_failed
                                            .replace("{}", &e.to_string());
                                        tracing::error!(
                                            "[Lyric下载] 保存失败 {}: {}",
                                            save_path.display(),
                                            e
                                        );
                                    }
                                }
                            }
                            Err(e) => {
                                self.download_state.status =
                                    self.tr.lyd_status_download_failed.replace("{}", &e);
                                tracing::warn!("[Lyric下载] 下载失败: {}", e);
                            }
                        }
                        let _ = song_id;
                    }
                    lyric_download::DownloadEvent::ProgressUpdate { current, total } => {
                        self.download_state.progress = if total > 0 {
                            current as f32 / total as f32
                        } else {
                            0.0
                        };
                        self.download_state.total_tracks = total;
                        self.download_state.status = self
                            .tr
                            .lyd_status_progress
                            .replacen("{}", &current.to_string(), 1)
                            .replacen("{}", &total.to_string(), 1);
                    }
                }
            }
            // Clear channel if done
            if self
                .pending_download_rx
                .as_ref()
                .is_some_and(|rx| rx.try_recv().is_err())
            {
                // Check if we have any more events pending - if not, clear after a short check
                if !self.download_state.searching && !self.download_state.downloading {
                    self.pending_download_rx = None;
                }
            }
        }
    }

    /// Compute the save path for the lyric file.
    fn compute_lyric_save_path(&self) -> std::path::PathBuf {
        if self.current_track_path_for_download.is_empty() {
            // Fallback to lyrics directory in current dir
            return std::path::PathBuf::from("lyrics").join("downloaded.lrc");
        }

        let track_path = std::path::Path::new(&self.current_track_path_for_download);
        let file_stem = track_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown");

        if self.download_state.save_to_song_dir {
            // Save next to the audio file
            let parent = track_path.parent().unwrap_or(std::path::Path::new("."));
            parent.join(format!("{}.lrc", file_stem))
        } else {
            // Save to lyrics/ subdirectory
            let parent = track_path.parent().unwrap_or(std::path::Path::new("."));
            parent.join("lyrics").join(format!("{}.lrc", file_stem))
        }
    }
}

impl Render for MusicPlayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        tracing::info!("[GUI] render() called");
        // Poll player state directly in render (no thread contention since this
        // runs on the main thread). Heavy I/O (lyrics, cover extraction) is
        // deferred to the background timer via pending_track_path.
        self.poll_player_state_inner(window, cx);
        // Re-resolve tr on every render so language changes take effect immediately
        self.tr = crate::gui::i18n::global_tr();
        let tr = self.tr;
        // Re-resolve colours on every render so theme/dark mode changes take effect immediately
        let cfg = crate::config::Config::load();
        self.colours = UiColors::build(
            cfg.appearance.dark_mode,
            &theme::ThemeName::from_config(&cfg.appearance.theme),
        );
        self.config_cache = cfg;
        let c = &self.colours;

        // Modal dialogs take over the whole window when open.
        if let Some(kind) = self.modal {
            let c = self.colours.clone();
            return self.render_modal(kind, &c, window, cx).into_any_element();
        }
        // Open URL dialog overlay
        if self.url_dialog_open {
            return self.render_url_dialog(c, window, cx).into_any_element();
        }
        // Desktop lyrics are now rendered in a separate floating window.
        // The window is opened by the menu toggle handler, not here.

        // Update responsive state based on window size
        let window_bounds = window.bounds();
        let window_width: f32 = window_bounds.size.width.into();
        let window_height: f32 = window_bounds.size.height.into();
        self.responsive.update(window_width, window_height);
        let layout_mode = self.responsive.mode;

        // Mini mode: compact player window — mirrors original
        // skins/miniMode/miniMode01.xml (334×54):
        //   [cover 46] [prev/play/next/repeat/play_time/showPlaylist] [fav/mini]
        //   <progressBar height="2"/>
        if MINI_MODE.load(Ordering::Relaxed) {
            let play_label = if self.is_playing { "⏸" } else { "▶" };
            let player_p = self.player.clone();
            let player_n = self.player.clone();
            let player_s = self.player.clone();
            let player_rew = self.player.clone();
            let player_ff = self.player.clone();
            let player_repeat = self.player.clone();
            let pos_str_mini = format!(
                "{:02}:{:02} / {:02}:{:02}",
                (self.position as u32) / 60,
                (self.position as u32) % 60,
                (self.duration as u32) / 60,
                (self.duration as u32) % 60
            );
            let seek_pct = if self.duration > 0.0 {
                (self.position / self.duration * 100.0) as f32
            } else {
                0.0
            };
            let repeat_label_m = match self.player.repeat_mode() {
                crate::core::playlist::RepeatMode::LoopPlaylist => "🔁",
                crate::core::playlist::RepeatMode::LoopTrack => "🔂",
                crate::core::playlist::RepeatMode::PlayShuffle => "🔀",
                _ => "➡️",
            };
            let dur_m = self.duration;
            let player_seek_m = self.player.clone();

            return v_flex()
                .size_full()
                .bg(c.bg)
                .child(
                    // Top row: cover | controls | fav/mini
                    h_flex()
                        .w_full()
                        .flex_grow()
                        .items_center()
                        .px_2()
                        .gap_2()
                        // Left: small album cover (46px in original)
                        .child(self.album_art_element(px(56.0), c))
                        // Center: prev/play/next + repeat + play_time + showPlaylist
                        .child(
                            h_flex()
                                .flex_1()
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .child(
                                    Button::new("mini_prev")
                                        .label("◀")
                                        .ghost()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            let p = player_p.clone();
                                            runtime().spawn_blocking(move || {
                                                let _ = p.prev();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("mini_play")
                                        .label(play_label)
                                        .primary()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            if player_n.is_playing() || player_n.is_paused() {
                                                let p = player_n.clone();
                                                runtime().spawn_blocking(move || {
                                                    let _ = p.toggle_pause();
                                                });
                                            } else {
                                                let p = player_n.clone();
                                                let idx = p.playlist().current_index().unwrap_or(0);
                                                runtime().spawn_blocking(move || {
                                                    let _ = p.play_at_index(idx);
                                                });
                                            }
                                        }),
                                )
                                .child(
                                    Button::new("mini_next")
                                        .label("▶")
                                        .ghost()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            let p = player_s.clone();
                                            runtime().spawn_blocking(move || {
                                                let _ = p.next();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("mini_repeat")
                                        .label(repeat_label_m)
                                        .ghost()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            use crate::core::playlist::RepeatMode;
                                            let modes = [
                                                RepeatMode::PlayOrder,
                                                RepeatMode::LoopPlaylist,
                                                RepeatMode::LoopTrack,
                                                RepeatMode::PlayShuffle,
                                                RepeatMode::PlayRandom,
                                            ];
                                            let cur = player_repeat.repeat_mode();
                                            let idx =
                                                modes.iter().position(|m| *m == cur).unwrap_or(0);
                                            player_repeat
                                                .set_repeat_mode(modes[(idx + 1) % modes.len()]);
                                        }),
                                )
                                .child(layout::txt(&pos_str_mini, 10.0, c.text_dim))
                                .child(
                                    Button::new("mini_rew")
                                        .label("«")
                                        .ghost()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            let pos = player_rew.position();
                                            let p = player_rew.clone();
                                            runtime().spawn_blocking(move || {
                                                let _ = p.seek(pos.saturating_sub(
                                                    std::time::Duration::from_secs(5),
                                                ));
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("mini_ff")
                                        .label("»")
                                        .ghost()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            let dur = player_ff.duration();
                                            let pos = player_ff.position();
                                            let p = player_ff.clone();
                                            runtime().spawn_blocking(move || {
                                                let _ = p.seek(
                                                    (pos + std::time::Duration::from_secs(5)).min(dur),
                                                );
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("mini_list")
                                        .label("☰")
                                        .ghost()
                                        .compact()
                                        .on_click(|_, _, _| {
                                            ACTIVE_PANEL.store(0, Ordering::Relaxed);
                                        }),
                                ),
                        )
                        // Right: favorite + exit-mini button
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child({
                                    let p_fav = self.player.clone();
                                    Button::new("mini_fav")
                                        .label(if self.is_favourite { "♥" } else { "♡" })
                                        .ghost()
                                        .compact()
                                        .on_click(move |_, _, _| {
                                            let idx = p_fav.playlist().current_index().unwrap_or(0);
                                            p_fav.playlist_mut().toggle_favourite(idx);
                                        })
                                })
                                .child(
                                    Button::new("mini_mute")
                                        .label(if self.is_muted { "🔇" } else { "🔊" })
                                        .ghost()
                                        .compact()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.is_muted {
                                                let _ =
                                                    this.player.set_volume(this.volume_before_mute);
                                                this.is_muted = false;
                                            } else {
                                                this.volume_before_mute = this.volume;
                                                let _ = this.player.set_volume(0);
                                                this.is_muted = true;
                                            }
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("mini_exit")
                                        .label("⤢")
                                        .ghost()
                                        .compact()
                                        .on_click(|_, window, _| {
                                            MINI_MODE.store(false, Ordering::Relaxed);
                                            if let Some((w, h)) =
                                                PRE_MINI_SIZE.lock().unwrap().take()
                                            {
                                                window.resize(gpui::Size {
                                                    width: px(w),
                                                    height: px(h),
                                                });
                                            }
                                        }),
                                ),
                        ),
                )
                .child(
                    // Bottom: 2px progress bar (miniMode01.xml: <progressBar height="2"/>)
                    h_flex()
                        .id("mini-progress")
                        .w_full()
                        .h(px(3.0))
                        .cursor(gpui::CursorStyle::PointingHand)
                        .bg(c.progress_track)
                        .child(
                            div()
                                .h_full()
                                .w(DefiniteLength::Fraction(seek_pct / 100.0))
                                .bg(c.accent),
                        )
                        .on_mouse_down(gpui::MouseButton::Left, move |e, window, _cx| {
                            let win_w: f32 = window.bounds().size.width.into();
                            let mouse_x: f32 = e.position.x.into();
                            let ratio = (mouse_x / win_w).clamp(0.0, 1.0);
                            let p = player_seek_m.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.seek(std::time::Duration::from_secs_f64(dur_m * ratio as f64));
                            });
                        }),
                )
                .into_any_element();
        }

        let pos_str = format!(
            "{:02}:{:02} / {:02}:{:02}",
            (self.position as u32) / 60,
            (self.position as u32) % 60,
            (self.duration as u32) / 60,
            (self.duration as u32) % 60
        );
        let seek_pct = if self.duration > 0.0 {
            (self.position / self.duration * 100.0) as f32
        } else {
            0.0
        };
        let play_label = if self.is_playing { "⏸" } else { "▶" };

        // -- spectrum --
        const _SPECTRUM_BARS: usize = 48;

        let player_play = self.player.clone();
        let player_prev = self.player.clone();
        let player_next = self.player.clone();
        let player_stop = self.player.clone();
        let player_seek = self.player.clone();
        let player_rew = self.player.clone();
        let player_ff = self.player.clone();
        let player_repeat = self.player.clone();
        let repeat_mode_config = self.player.repeat_mode();
        let repeat_label = match repeat_mode_config {
            crate::core::playlist::RepeatMode::LoopPlaylist => "🔁",
            crate::core::playlist::RepeatMode::LoopTrack => "🔂",
            crate::core::playlist::RepeatMode::PlayShuffle => "🔀",
            _ => "➡️",
        };
        let snap = self.player.status.load();
        let raw_spec = snap.spectrum.clone();
        let raw_peaks = snap.spectrum_peaks.clone();
        let playlist_tracks = self.player.playlist().tracks().to_vec();
        let current_idx = self.player.playlist().current_index();

        // Build main layout with responsive adjustments
        let mut main_layout = v_flex().size_full().bg(c.bg);

        // Title bar - always shown
        main_layout = main_layout.child(layout::title_bar(c, tr));

        // Menu bar - only shown in BIG and NARROW modes
        if layout_mode.show_menubar() && MENUBAR_VISIBLE.load(Ordering::Relaxed) {
            main_layout = main_layout.child(self.render_menu_bar(c, tr, window, cx));
        }

        // ── Panel switching: render different content based on active panel ──
        let active_panel = Panel::from_u8(ACTIVE_PANEL.load(Ordering::Relaxed));
        match active_panel {
            Panel::MediaLib => {
                let colours = self.colours.clone();
                main_layout = main_layout.child(self.render_media_lib_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::Equalizer => {
                let colours = self.colours.clone();
                main_layout = main_layout.child(self.render_equalizer_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::Search => {
                let search_query = self.search_input.read(cx).value().to_string();
                let search_el = crate::gui::dialogs::render_search_panel(
                    tr,
                    c,
                    &search_query,
                    &self.search_input,
                    self.player.clone(),
                    window,
                    cx,
                );
                main_layout = main_layout.child(search_el);
                return main_layout.into_any_element();
            }
            Panel::FileBrowser => {
                let colours = self.colours.clone();
                main_layout = main_layout.child(self.render_file_browser(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::LyricEditor => {
                let colours = self.colours.clone();
                main_layout =
                    main_layout.child(self.render_lyric_editor_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::LyricDownload => {
                let colours = self.colours.clone();
                main_layout =
                    main_layout.child(self.render_lyric_download_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::Settings => {
                let settings_el = crate::gui::dialogs::render_settings_panel(
                    tr,
                    c,
                    self.settings_tab,
                    window,
                    cx,
                );
                main_layout = main_layout.child(settings_el);
                return main_layout.into_any_element();
            }
            Panel::OnlineSources => {
                let colours = self.colours.clone();
                main_layout =
                    main_layout.child(self.render_online_sources_panel(&colours, tr, window, cx));
                return main_layout.into_any_element();
            }
            _ => {}
        }

        // ── Main content area: left-right split matching original MusicPlayer2 ──
        // LEFT:  album art + title/artist + spectrum + lyrics + toolbar + transport + progress
        // RIGHT: playlist (search + toolbar + list) — Big mode only
        let dur = self.duration;
        let vol_width = layout_mode.volume_slider_width();
        let has_track = !self.title.is_empty() || self.duration > 0.0;

        // ── Left panel: now-playing + controls ──────────────────────────────
        let left_panel = v_flex()
            .flex_grow()
            .h_full()
            .bg(c.bg)
            // Status line: "已暂停 081 ..." + format info
            .child(
                v_flex()
                    .w_full()
                    .px_4()
                    .pt_2()
                    .gap_0()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(layout::txt(
                                if self.is_playing {
                                    tr.status_playing
                                } else if self.player.is_paused() {
                                    tr.status_paused
                                } else {
                                    tr.status_stopped
                                },
                                10.0,
                                c.text_dim,
                            ))
                            .child(layout::txt(&self.title, 10.0, c.text)),
                    )
                    .child(layout::txt(&self.format_line(), 9.0, c.text_dim)),
            )
            // Now-playing center: view switcher with pagination dots
            .child({
                let view = self.now_playing_view;
                let has_lyrics = has_track
                    && self
                        .lyric_state
                        .lyrics
                        .as_ref()
                        .is_some_and(|l| !l.lines.is_empty());
                let show_spectrum = layout_mode.show_spectrum();
                let title = self.title.clone();
                let artist = self.artist.clone();
                let raw_spec_clone = raw_spec.clone();
                let raw_peaks_clone = raw_peaks.clone();
                let weak = cx.entity().downgrade();

                let view_content: AnyElement = match view {
                    NowPlayingView::Cover => v_flex()
                        .flex_grow()
                        .items_center()
                        .justify_center()
                        .child(self.album_art_element(px(200.0), c))
                        .child(
                            v_flex()
                                .items_center()
                                .gap_1()
                                .px_4()
                                .mt_2()
                                .child(layout::txt(&title, 14.0, c.text_title))
                                .child(layout::txt(&artist, 11.0, c.text_dim)),
                        )
                        .into_any_element(),
                    NowPlayingView::Lyrics => {
                        if has_lyrics {
                            v_flex()
                                .flex_grow()
                                .items_center()
                                .justify_center()
                                .px_4()
                                .child(
                                    desktop_lyrics::render_lyrics_panel(
                                        &self.lyric_state,
                                        self.tr,
                                        c,
                                    )
                                    .into_any_element(),
                                )
                                .into_any_element()
                        } else {
                            v_flex()
                                .flex_grow()
                                .items_center()
                                .justify_center()
                                .child(layout::txt("♫", 48.0, c.text_dim))
                                .child(layout::txt(&title, 14.0, c.text_title))
                                .child(layout::txt(&artist, 11.0, c.text_dim))
                                .into_any_element()
                        }
                    }
                    NowPlayingView::Spectrum => {
                        if show_spectrum {
                            spectrum::render_strip(&raw_spec_clone, &raw_peaks_clone, 48, c)
                                .into_any_element()
                        } else {
                            v_flex()
                                .flex_grow()
                                .items_center()
                                .justify_center()
                                .child(layout::txt("Spectrum", 14.0, c.text_dim))
                                .into_any_element()
                        }
                    }
                };

                let dots = h_flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py_2()
                    .child({
                        let w = weak.clone();
                        Button::new("npv_cover")
                            .label(if view == NowPlayingView::Cover {
                                "●"
                            } else {
                                "○"
                            })
                            .ghost()
                            .compact()
                            .on_click(move |_, _, cx| {
                                let _ = w.update(cx, |s, cx| {
                                    s.now_playing_view = NowPlayingView::Cover;
                                    cx.notify();
                                });
                            })
                    })
                    .child({
                        let w = weak.clone();
                        Button::new("npv_lyrics")
                            .label(if view == NowPlayingView::Lyrics {
                                "●"
                            } else {
                                "○"
                            })
                            .ghost()
                            .compact()
                            .on_click(move |_, _, cx| {
                                let _ = w.update(cx, |s, cx| {
                                    s.now_playing_view = NowPlayingView::Lyrics;
                                    cx.notify();
                                });
                            })
                    })
                    .child({
                        Button::new("npv_spectrum")
                            .label(if view == NowPlayingView::Spectrum {
                                "●"
                            } else {
                                "○"
                            })
                            .ghost()
                            .compact()
                            .on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |s, cx| {
                                    s.now_playing_view = NowPlayingView::Spectrum;
                                    cx.notify();
                                });
                            })
                    });

                v_flex()
                    .flex_grow()
                    .w_full()
                    .child(view_content)
                    .child(dots)
                    .into_any_element()
            })
            // Toolbar icons row (matching original: playlist/settings/eq/favourite/search/translate/brightness/AB/lyrics)
            .child(
                h_flex()
                    .w_full()
                    .px_4()
                    .py_1()
                    .gap_2()
                    .items_center()
                    .child(
                        Button::new("tb_playlist")
                            .label("☰")
                            .ghost()
                            .compact()
                            .on_click(|_, _, _| {
                                ACTIVE_PANEL.store(0, Ordering::Relaxed);
                            }),
                    )
                    .child(
                        Button::new("tb_settings")
                            .label("⚙")
                            .ghost()
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.modal = Some(ModalKind::Settings);
                                cx.notify();
                            })),
                    )
                    .child(Button::new("tb_eq").label("EQ").ghost().compact().on_click(
                        cx.listener(|this, _, _, cx| {
                            this.modal = Some(ModalKind::Equalizer);
                            cx.notify();
                        }),
                    ))
                    .child({
                        let p_fav = self.player.clone();
                        Button::new("tb_fav")
                            .label(if self.is_favourite { "♥" } else { "♡" })
                            .ghost()
                            .compact()
                            .on_click(move |_, _, _| {
                                let idx = p_fav.playlist().current_index().unwrap_or(0);
                                p_fav.playlist_mut().toggle_favourite(idx);
                            })
                    })
                    .child(
                        Button::new("tb_search")
                            .icon(IconName::Search)
                            .ghost()
                            .compact()
                            .on_click(|_, _, _| {
                                ACTIVE_PANEL.store(3, Ordering::Relaxed);
                            }),
                    )
                    .child({
                        let p_ab = self.player.clone();
                        Button::new("tb_ab")
                            .label("A-B")
                            .ghost()
                            .compact()
                            .on_click(move |_, _, _| {
                                let status = p_ab.ab_status();
                                match status.mode {
                                    crate::core::player::ABRepeatMode::None => {
                                        let _ = p_ab.ab_set_a();
                                    }
                                    crate::core::player::ABRepeatMode::ASelected => {
                                        let _ = p_ab.ab_set_b();
                                    }
                                    _ => {
                                        p_ab.ab_reset();
                                    }
                                }
                            })
                    })
                    .child(
                        Button::new("tb_lyrics")
                            .label(self.tr.btn_lyrics)
                            .ghost()
                            .compact()
                            .on_click(|_, _, _| {
                                ACTIVE_PANEL.store(4, Ordering::Relaxed);
                            }),
                    )
                    .child(div().flex_grow())
                    // Volume on the right side of toolbar
                    .child(
                        Button::new("mute")
                            .label(if self.is_muted { "🔇" } else { "🔊" })
                            .ghost()
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.is_muted {
                                    let _ = this.player.set_volume(this.volume_before_mute);
                                    this.is_muted = false;
                                } else {
                                    this.volume_before_mute = this.volume;
                                    let _ = this.player.set_volume(0);
                                    this.is_muted = true;
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Slider::new(&self.volume_slider)
                            .horizontal()
                            .w(px(vol_width)),
                    ),
            )
            // Transport controls: stop / prev / rew / play / ff / next + time
            .child(
                h_flex()
                    .w_full()
                    .px_4()
                    .py_2()
                    .gap_3()
                    .items_center()
                    .justify_center()
                    .child(Button::new("stop").label("⏹").ghost().compact().on_click(
                        move |_, _, _| {
                            crate::ui_test::log_event(crate::ui_test::UiEvent::StopPressed);
                            let p = player_stop.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.stop();
                            });
                        },
                    ))
                    .child(Button::new("prev").label("⏮").ghost().compact().on_click(
                        move |_, _, _| {
                            crate::ui_test::log_event(crate::ui_test::UiEvent::PrevPressed);
                            let p = player_prev.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.prev();
                            });
                        },
                    ))
                    .child(Button::new("rew").label("⏪").ghost().compact().on_click(
                        move |_, _, _| {
                            let pos = player_rew.position();
                            crate::ui_test::log_event(crate::ui_test::UiEvent::Seek { position_ms: pos.as_millis() as u64 });
                            let p = player_rew.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.seek(pos.saturating_sub(std::time::Duration::from_secs(5)));
                            });
                        },
                    ))
                    .child(
                        Button::new("play")
                            .label(play_label)
                            .primary()
                            .compact()
                            .on_click({
                                let p = player_play.clone();
                                move |_, _, _| {
                                    if p.is_playing() || p.is_paused() {
                                        crate::ui_test::log_event(crate::ui_test::UiEvent::PausePressed);
                                        let p_pause = p.clone();
                                        runtime().spawn_blocking(move || {
                                            let _ = p_pause.toggle_pause();
                                        });
                                    } else if p.playlist().is_empty() {
                                        let p_clone = p.clone();
                                        runtime().spawn_blocking(move || {
                                            if let Some(file) = rfd::FileDialog::new()
                                                .add_filter(
                                                    i18n::global_tr().filter_audio_files,
                                                    &[
                                                        "mp3", "flac", "wav", "ogg", "aac", "m4a",
                                                        "wma", "ape", "cue",
                                                    ],
                                                )
                                                .pick_file()
                                            {
                                                let path = file.to_string_lossy().to_string();
                                                crate::ui_test::log_event(crate::ui_test::UiEvent::TrackOpened { path: path.clone() });
                                                let _ = p_clone.play_file(&path);
                                            }
                                        });
                                    } else {
                                        let idx = p.playlist().current_index().unwrap_or(0);
                                        let p2 = p.clone();
                                        crate::ui_test::log_event(crate::ui_test::UiEvent::PlayPressed);
                                        runtime().spawn_blocking(move || {
                                            let _ = p2.play_at_index(idx);
                                        });
                                    }
                                }
                            }),
                    )
                    .child(Button::new("ff").label("⏩").ghost().compact().on_click(
                        move |_, _, _| {
                            let dur = player_ff.duration();
                            let pos = player_ff.position();
                            let new_pos = (pos + std::time::Duration::from_secs(5)).min(dur);
                            crate::ui_test::log_event(crate::ui_test::UiEvent::Seek { position_ms: new_pos.as_millis() as u64 });
                            let p = player_ff.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.seek(new_pos);
                            });
                        },
                    ))
                    .child(Button::new("next").label("⏭").ghost().compact().on_click(
                        move |_, _, _| {
                            crate::ui_test::log_event(crate::ui_test::UiEvent::NextPressed);
                            let p = player_next.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.next();
                            });
                        },
                    ))
                    .child(div().w(px(1.0)).h(px(20.0)).bg(c.border))
                    .child(layout::txt(&pos_str, 11.0, c.text_dim))
                    // Repeat mode
                    .child(
                        Button::new("repeat")
                            .label(repeat_label)
                            .ghost()
                            .compact()
                            .on_click(move |_, _, _| {
                                use crate::core::playlist::RepeatMode;
                                let modes = [
                                    RepeatMode::PlayOrder,
                                    RepeatMode::LoopPlaylist,
                                    RepeatMode::LoopTrack,
                                    RepeatMode::PlayShuffle,
                                    RepeatMode::PlayRandom,
                                ];
                                let current = player_repeat.repeat_mode();
                                let idx = modes.iter().position(|m| *m == current).unwrap_or(0);
                                let next = modes[(idx + 1) % modes.len()];
                                player_repeat.set_repeat_mode(next);
                            }),
                    ),
            )
            // Progress bar (full width, click-to-seek)
            .child(
                h_flex()
                    .id("progress-bar")
                    .w_full()
                    .h(px(layout_mode.progress_bar_height()))
                    .cursor(gpui::CursorStyle::PointingHand)
                    .child(
                        h_flex().w_full().h_full().bg(c.progress_track).child(
                            div()
                                .h_full()
                                .w(DefiniteLength::Fraction(seek_pct / 100.0))
                                .bg(c.accent),
                        ),
                    )
                    .on_mouse_down(gpui::MouseButton::Left, move |e, window, _cx| {
                        let win_w: f32 = window.bounds().size.width.into();
                        let mouse_x: f32 = e.position.x.into();
                        // Progress bar spans the full window width
                        let ratio = (mouse_x / win_w).clamp(0.0, 1.0);
                        let seek_to = dur * ratio as f64;
                        let p = player_seek.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.seek(std::time::Duration::from_secs_f64(seek_to));
                        });
                    }),
            );

        // ── Right panel: playlist dock (Big mode only) ─────────────────────
        let right_panel = if layout_mode.show_right_panel() {
            Some(self.render_playlist_dock(
                &playlist_tracks,
                current_idx,
                layout_mode,
                c,
                window,
                cx,
            ))
        } else {
            None
        };

        // Assemble: left panel + optional divider + right panel
        let mut content_flex = h_flex().w_full().flex_grow();
        content_flex = content_flex.child(left_panel);
        if let Some(right) = right_panel {
            content_flex = content_flex.child(div().w(px(1.0)).h_full().bg(c.border));
            content_flex = content_flex.child(right);
        }
        main_layout = main_layout.child(content_flex);

        // Status bar - only shown in BIG mode
        if layout_mode.show_statusbar() && STATUSBAR_VISIBLE.load(Ordering::Relaxed) {
            let track_count = playlist_tracks.len();
            let total_dur = self.player.playlist().total_duration_str();
            let repeat_desc = match self.player.repeat_mode() {
                crate::core::playlist::RepeatMode::PlayOrder => tr.repeat_desc_order,
                crate::core::playlist::RepeatMode::PlayShuffle => tr.repeat_desc_shuffle,
                crate::core::playlist::RepeatMode::PlayRandom => tr.repeat_desc_random,
                crate::core::playlist::RepeatMode::LoopPlaylist => tr.repeat_desc_loop_pl,
                crate::core::playlist::RepeatMode::LoopTrack => tr.repeat_desc_loop_trk,
                crate::core::playlist::RepeatMode::PlayTrack => tr.repeat_desc_play_trk,
            };
            let engine_name = self.player.engine_name();
            let file_type = if let Some(track) = self.player.playlist().current_track() {
                if !track.file_type.is_empty() {
                    track.file_type.clone()
                } else {
                    "unknown".to_string()
                }
            } else {
                "--".to_string()
            };
            main_layout = main_layout.child(
                h_flex()
                    .items_center()
                    .w_full()
                    .h(px(theme::STATUSBAR_HEIGHT))
                    .px_3()
                    .gap_4()
                    .bg(c.statusbar_bg)
                    .child(layout::txt(
                        &tr.status_track_count
                            .replace("{}", &track_count.to_string()),
                        10.0,
                        c.text_dim,
                    ))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(&total_dur.to_string(), 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(&file_type.to_string(), 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(repeat_desc, 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(engine_name, 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(&self.format_line(), 10.0, c.text_dim))
                    .child(div().flex_grow())
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(6.0)).rounded(px(3.0)).bg(
                                if RPC_SERVER_RUNNING.load(Ordering::Relaxed) {
                                    Hsla {
                                        h: 120.0 / 360.0,
                                        s: 0.8,
                                        l: 0.45,
                                        a: 1.0,
                                    }
                                } else {
                                    Hsla {
                                        h: 0.0,
                                        s: 0.8,
                                        l: 0.45,
                                        a: 1.0,
                                    }
                                },
                            ))
                            .child(layout::txt(
                                if RPC_SERVER_RUNNING.load(Ordering::Relaxed) {
                                    tr.status_rpc_online
                                } else {
                                    tr.status_rpc_offline
                                },
                                10.0,
                                c.text_dim,
                            )),
                    ),
            );
        }

        div()
            .child(main_layout)
            .context_menu({
                let p = self.player.clone();
                let tr = self.tr;
                move |menu, _w, _cx| {
                    let p1 = p.clone();
                    let p2 = p.clone();
                    let p3 = p.clone();
                    let p4 = p.clone();
                    let p5 = p.clone();
                    let s_repeat_order = tr.repeat_order;
                    let s_repeat_random = tr.repeat_random;
                    let s_repeat_loop_pl = tr.repeat_loop_pl;
                    let s_repeat_loop_trk = tr.repeat_loop_trk;
                    let s_repeat_single = tr.repeat_single;
                    menu.item(
                        PopupMenuItem::new(tr.ctrl_toggle_play).on_click(move |_, _, _| {
                            let p = p1.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.toggle_pause();
                            });
                        }),
                    )
                    .item(PopupMenuItem::new(tr.ctrl_stop).on_click(move |_, _, _| {
                        let p = p2.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.stop();
                        });
                    }))
                    .item(PopupMenuItem::new(tr.ctrl_prev).on_click(move |_, _, _| {
                        let p = p3.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.prev();
                        });
                    }))
                    .item(PopupMenuItem::new(tr.ctrl_next).on_click(move |_, _, _| {
                        let p = p4.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.next();
                        });
                    }))
                    .separator()
                    .item(PopupMenuItem::new(s_repeat_order).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::PlayOrder);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_random).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::PlayRandom);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_loop_pl).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::LoopPlaylist);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_loop_trk).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::LoopTrack);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_single).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::PlayTrack);
                        }
                    }))
                }
            })
            .into_any_element()
    }
}

struct ViewEntry {
    file_path: String,
    title: String,
    artist: String,
    _album: String,
    duration: u64,
}

impl<'a> From<&'a crate::media::LibEntry> for ViewEntry {
    fn from(e: &'a crate::media::LibEntry) -> Self {
        Self {
            file_path: e.file_path.clone(),
            title: e.title.clone(),
            artist: e.artist.clone(),
            _album: e.album.clone(),
            duration: e.duration_secs,
        }
    }
}

/// Open a separate, floating playlist window (original "浮动播放列表").
pub fn open_floating_playlist(app: &mut App, player: Arc<Player>) {
    let _ = app.open_window(
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(i18n::global_tr().nav_playlists.into()),
                ..Default::default()
            }),
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: gpui::Size {
                    width: px(420.0),
                    height: px(720.0),
                },
            })),
            window_min_size: Some(gpui::Size {
                width: px(280.0),
                height: px(320.0),
            }),
            ..Default::default()
        },
        |window, cx| {
            let view = cx.new(|_cx| FloatingPlaylistView::new(player.clone()));
            cx.new(|cx| Root::new(view, window, cx))
        },
    );
}

/// A standalone floating playlist window: lists the current playlist and lets
/// the user jump to any track. Shares the same `Arc<Player>` as the main window.
struct FloatingPlaylistView {
    player: Arc<Player>,
}

impl FloatingPlaylistView {
    fn new(player: Arc<Player>) -> Self {
        Self { player }
    }
}

impl Render for FloatingPlaylistView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let cfg = Config::load();
        let c = UiColors::build(
            cfg.appearance.dark_mode,
            &theme::ThemeName::from_config(&cfg.appearance.theme),
        );
        let tracks = self.player.playlist().tracks().to_vec();
        let current = self.player.playlist().current_index();

        v_flex()
            .size_full()
            .bg(c.bg)
            .child(
                h_flex()
                    .items_center()
                    .w_full()
                    .px_3()
                    .py_2()
                    .bg(c.panel_alt)
                    .child(layout::txt(
                        &i18n::global_tr()
                            .pq_header_all
                            .replace("{}", &tracks.len().to_string()),
                        13.0,
                        c.text_title,
                    )),
            )
            .child(div().flex_grow().overflow_y_scrollbar().py_1().children(
                tracks.iter().enumerate().map(|(i, track)| {
                    let is_current = current == Some(i);
                    let bg = if is_current {
                        c.playlist_playing
                    } else if i % 2 == 0 {
                        c.playlist_item
                    } else {
                        c.playlist_item_hover
                    };
                    let text_color = if is_current { c.accent } else { c.text };
                    let display = if !track.title.is_empty() {
                        track.title.clone()
                    } else {
                        track.file_name.clone()
                    };
                    let dur = track.duration_str();
                    let player = self.player.clone();
                    Button::new(("fp_track", i))
                        .w_full()
                        .justify_start()
                        .px_3()
                        .h(px(30.0))
                        .ghost()
                        .bg(bg)
                        .text_color(text_color)
                        .on_click(move |_, _, _| {
                            let p = player.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.play_at_index(i);
                            });
                        })
                        .child(
                            h_flex()
                                .items_center()
                                .gap_2()
                                .w_full()
                                .child(layout::txt(&display, 12.0, text_color))
                                .child(div().flex_grow())
                                .child(layout::txt(&dur, 11.0, c.text_dim)),
                        )
                }),
            ))
    }
}

/// Toggle the main window's always-on-top ("置顶") state. Windows only —
/// we locate the main window by its title and call `SetWindowPos`.
fn toggle_always_on_top() {
    let on = !ALWAYS_ON_TOP.fetch_xor(true, Ordering::Relaxed);
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowW, SetWindowPos, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE,
        };
        let title: Vec<u16> = "HackMagic Music Player"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        if let Ok(hwnd) = unsafe { FindWindowW(None, PCWSTR::from_raw(title.as_ptr())) } {
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    if on {
                        Some(HWND_TOPMOST)
                    } else {
                        Some(HWND::default())
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE,
                );
            }
            tracing::info!("[View] Always-on-top: {}", on);
        } else {
            tracing::warn!("[View] Always-on-top: main window not found");
        }
    }
    #[cfg(not(windows))]
    {
        let _ = on;
        tracing::info!("[View] Always-on-top is only supported on Windows");
    }
}

/// A standalone floating window showing synced lyrics (desktop lyrics).
struct DesktopLyricsView {
    player: Arc<Player>,
    state: desktop_lyrics::LyricsState,
    last_track_path: String,
    locked: bool,
    double_line: bool,
    tr: &'static crate::gui::i18n::Tr,
}

impl DesktopLyricsView {
    fn new(player: Arc<Player>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let player_loading = std::sync::Arc::clone(&player.loading);
        // Start a periodic timer to repaint so lyrics update live
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(33))
                    .await;
                // Skip dispatches while engine is blocking (e.g. BASS open)
                if player_loading.load(std::sync::atomic::Ordering::SeqCst) {
                    continue;
                }
                let _ = this.update(cx, |_, _| {});
                cx.background_executor()
                    .timer(std::time::Duration::ZERO)
                    .await;
                let alive = this.update(cx, |_, cx| cx.notify()).is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
        Self {
            player,
            state: desktop_lyrics::LyricsState::new(),
            last_track_path: String::new(),
            locked: false,
            double_line: true,
            tr: crate::gui::i18n::global_tr(),
        }
    }

    fn poll(&mut self) {
        let pos = self.player.position().as_secs_f64();
        let lyric_ms = (pos * 1000.0) as u64;

        // Check if track changed
        let current_path = self
            .player
            .playlist()
            .current_track()
            .map(|t| t.file_path.clone())
            .unwrap_or_default();

        if current_path != self.last_track_path {
            self.last_track_path = current_path.clone();
            // Load lyrics for the new track
            if !current_path.is_empty() {
                let path = std::path::Path::new(&current_path);
                let file_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                let parent = path.parent().unwrap_or(std::path::Path::new("."));

                let sibling_lrc = parent.join(format!("{}.lrc", file_stem));
                if sibling_lrc.exists() {
                    match crate::lyric::load_lyric_file(sibling_lrc.to_str().unwrap_or("")) {
                        Ok(lyrics) => {
                            self.state.update(Some(lyrics), lyric_ms);
                            return;
                        }
                        Err(e) => tracing::warn!("[DesktopLyrics] Parse error: {}", e),
                    }
                }
            }
            self.state.update(None, lyric_ms);
        } else {
            self.state.recompute(lyric_ms);
        }
    }

    /// Render a single lyric line (used in locked mode).
    fn render_lyric_line(&self, c: &UiColors) -> impl IntoElement {
        if !self.state.visible || self.state.lyrics.is_none() {
            return div().into_any_element();
        }
        let lyrics = self.state.lyrics.as_ref().unwrap();
        let current_idx = self.state.current_index.unwrap_or(0);
        if current_idx >= lyrics.len() {
            return div().into_any_element();
        }
        let line = &lyrics.lines[current_idx];
        let progress = self.state.progress;
        let display_text = lyrics.display_text(line);

        v_flex()
            .items_center()
            .gap_1()
            .child(desktop_lyrics::karaoke_line(
                &display_text,
                progress,
                18.0,
                FontWeight::BOLD,
                c,
            ))
            .child(
                if self.double_line
                    && lyrics.translate_mode == crate::lyric::TranslateMode::Separate
                    && !line.translate.is_empty()
                {
                    div()
                        .text_center()
                        .text_size(px(13.0))
                        .text_color(c.text_dim)
                        .child(line.translate.clone())
                } else {
                    div()
                },
            )
            .into_any_element()
    }
}

impl Render for DesktopLyricsView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // Handle close request from context menu
        if desktop_lyrics::should_close() {
            return v_flex()
                .size_full()
                .bg(gpui::Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: 0.0,
                })
                .into_any_element();
        }

        // Poll player state
        self.poll();

        let cfg = Config::load();
        let c = UiColors::build(
            cfg.appearance.dark_mode,
            &theme::ThemeName::from_config(&cfg.appearance.theme),
        );

        // When locked, use a transparent background and render only the lyrics text
        self.locked = desktop_lyrics::is_locked();
        if self.locked {
            return v_flex()
                .size_full()
                .bg(gpui::Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: 0.0,
                })
                .child(
                    v_flex()
                        .flex_grow()
                        .justify_center()
                        .items_center()
                        .gap_1()
                        .child(self.render_lyric_line(&c)),
                )
                .into_any_element();
        }

        desktop_lyrics::render_lyrics_overlay(&self.state, self.tr, &c).into_any_element()
    }
}
