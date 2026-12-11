//! MusicPlayer 的状态同步与歌词加载逻辑（从 gui/mod.rs 拆出）。
//!
//! 负责构造、播放器状态轮询、封面提取、歌词读取与下载事件。

use super::*;

impl MusicPlayer {
    // Many editor inputs are passed individually because they are created once
    // in the GUI entry point; grouping them would ripple through src/bin/gui.rs.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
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

    pub(super) fn poll_player_state_inner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(super) fn album_art_element(&self, size: gpui::Pixels, c: &UiColors) -> impl IntoElement {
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
    pub(super) fn load_lyrics_for_track(&mut self, audio_path: &str) {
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

