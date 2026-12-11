//! 主窗口渲染：顶栏 / 正在播放区 / 主内容 / 状态栏（从 gui/mod.rs 拆出）。
//!
//! 这是 impl Render for MusicPlayer 的唯一实现；内部仍是一个大函数，
//! 后续可按「顶栏 / 播放区 / 状态栏」继续拆分。

use super::*;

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

