//! 主窗口左侧「正在播放」面板（从 gui/main_view.rs 拆出）。
//!
//! 包含状态行、封面/歌词/频谱视图切换、工具栏、传输控制与进度条。

use super::*;

impl MusicPlayer {
    pub(super) fn render_left_panel(
        &self,
        c: &UiColors,
        tr: &Tr,
        layout_mode: LayoutMode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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

        let dur = self.duration;
        let vol_width = layout_mode.volume_slider_width();
        let has_track = !self.title.is_empty() || self.duration > 0.0;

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
        left_panel.into_any_element()
    }
}

