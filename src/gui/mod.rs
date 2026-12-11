pub mod desktop_lyrics;
pub mod dialogs;
mod floating_views;
pub mod i18n;
pub mod layout;
pub mod lyric_download;
pub mod lyric_editor;
mod lyric_panels;
mod main_view;
mod menus;
mod mini_mode;
mod modals;
mod now_playing;
mod panel_switch;
mod panels;
mod player_state;
mod playlist_view;
mod status_bar;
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

