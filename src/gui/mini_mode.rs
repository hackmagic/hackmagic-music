//! 迷你模式渲染：紧凑播放器窗口（从 gui/main_view.rs 拆出）。
//!
//! 对应 miniMode01.xml 的 334×54 布局：[封面] [上一首/播放/下一首/循环/时间/列表] [收藏/静音/还原]。

use super::*;

impl MusicPlayer {
    pub(super) fn render_mini_mode(&self, c: &UiColors, cx: &mut Context<Self>) -> AnyElement {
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

        v_flex()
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
            .into_any_element()
    }
}

