//! 独立窗口视图：浮动播放列表与桌面歌词（从 gui/mod.rs 拆出）。
//!
//! 这两个视图各自创建 gpui 窗口，与主窗口共享 Player。

use super::*;

/// Open a separate, floating playlist window (original "浮动播放列表").
pub(super) fn open_floating_playlist(app: &mut App, player: Arc<Player>) {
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
pub(super) fn toggle_always_on_top() {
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
pub(super) struct DesktopLyricsView {
    player: Arc<Player>,
    state: desktop_lyrics::LyricsState,
    last_track_path: String,
    locked: bool,
    double_line: bool,
    tr: &'static crate::gui::i18n::Tr,
}

impl DesktopLyricsView {
    pub(super) fn new(player: Arc<Player>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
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
