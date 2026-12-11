//! 弹窗渲染：歌曲信息 / 格式转换 / URL 输入（从 gui/mod.rs 拆出）。
//!
//! 只负责 UI 组装；状态与业务逻辑仍在 MusicPlayer。

use super::*;

impl MusicPlayer {
    /// Render a modal dialog overlay (About / Song Info / Format Convert).
    pub(super) fn render_modal(
        &mut self,
        kind: ModalKind,
        c: &UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let close_btn = Button::new("modal_close")
            .label(self.tr.ctrl_stop)
            .ghost()
            .on_click(cx.listener(|this, _, _window, _cx| {
                this.modal = None;
            }));

        let card = match kind {
            ModalKind::About => v_flex()
                .w(px(420.0))
                .max_h(px(520.0))
                .rounded(px(12.0))
                .bg(c.bg)
                .p_6()
                .gap_4()
                .child(dialogs::render_about_dialog(self.tr, c))
                .child(h_flex().w_full().justify_end().child(close_btn))
                .into_any_element(),
            ModalKind::SongInfo => {
                let info = self.song_info_text();
                v_flex()
                    .w(px(460.0))
                    .max_h(px(560.0))
                    .rounded(px(12.0))
                    .bg(c.bg)
                    .p_6()
                    .gap_3()
                    .child(layout::txt(self.tr.menu_song_info, 16.0, c.text_title))
                    .child(div().w_full().h(px(1.0)).bg(c.divider))
                    .child(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .children(info.iter().map(|(k, v)| {
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .child(
                                        div().w(px(96.0)).child(layout::txt(k, 11.0, c.text_dim)),
                                    )
                                    .child(layout::txt(v, 12.0, c.text))
                            })),
                    )
                    .child(h_flex().w_full().justify_end().child(close_btn))
                    .into_any_element()
            }
            ModalKind::FormatConvert => self.render_format_convert_card(c, cx),
            ModalKind::TrackEditor => {
                let weak = cx.entity().downgrade();
                let weak_save = weak.clone();
                // Apply a pending online-tag fill (title/artist/album/year)
                // to the editor inputs before rendering them.
                if let Some((t, a, al, y)) = self.pending_online_tags.take() {
                    self.editor_title_input
                        .update(cx, |s, cx| s.set_value(&t, window, cx));
                    self.editor_artist_input
                        .update(cx, |s, cx| s.set_value(&a, window, cx));
                    self.editor_album_input
                        .update(cx, |s, cx| s.set_value(&al, window, cx));
                    if !y.is_empty() {
                        self.editor_year_input
                            .update(cx, |s, cx| s.set_value(&y, window, cx));
                    }
                }
                v_flex()
                    .w(px(400.0))
                    .max_h(px(520.0))
                    .rounded(px(12.0))
                    .bg(c.bg)
                    .p_6()
                    .gap_3()
                    .child(layout::txt(self.tr.ed_title, 16.0, c.text_title))
                    .child(div().w_full().h(px(1.0)).bg(c.divider))
                    .child(self.render_editor_field(
                        self.tr.ed_label_title,
                        &self.editor_title_input,
                        c,
                    ))
                    .child(self.render_editor_field(
                        self.tr.ed_label_artist,
                        &self.editor_artist_input,
                        c,
                    ))
                    .child(self.render_editor_field(
                        self.tr.ed_label_album,
                        &self.editor_album_input,
                        c,
                    ))
                    .child(self.render_editor_field(
                        self.tr.ed_label_genre,
                        &self.editor_genre_input,
                        c,
                    ))
                    .child(self.render_editor_field(
                        self.tr.ed_label_year,
                        &self.editor_year_input,
                        c,
                    ))
                    .child(self.render_editor_field(
                        self.tr.ed_label_track_num,
                        &self.editor_track_num_input,
                        c,
                    ))
                    .child(self.render_editor_field(
                        self.tr.ed_label_rating,
                        &self.editor_rating_input,
                        c,
                    ))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap_2()
                            .child(close_btn)
                            .child(
                                Button::new("editor_save")
                                    .label(self.tr.ed_btn_save)
                                    .on_click(move |_, _, cx| {
                                        let _ = weak_save.update(cx, |this, cx| {
                                            if let Some(idx) = this.editor_track_idx {
                                                let title = this
                                                    .editor_title_input
                                                    .read(cx)
                                                    .value()
                                                    .to_string();
                                                let artist = this
                                                    .editor_artist_input
                                                    .read(cx)
                                                    .value()
                                                    .to_string();
                                                let album = this
                                                    .editor_album_input
                                                    .read(cx)
                                                    .value()
                                                    .to_string();
                                                let genre = this
                                                    .editor_genre_input
                                                    .read(cx)
                                                    .value()
                                                    .to_string();
                                                let year: u32 = this
                                                    .editor_year_input
                                                    .read(cx)
                                                    .value()
                                                    .parse()
                                                    .unwrap_or(0);
                                                let track_num: u32 = this
                                                    .editor_track_num_input
                                                    .read(cx)
                                                    .value()
                                                    .parse()
                                                    .unwrap_or(0);
                                                let rating: u32 = this
                                                    .editor_rating_input
                                                    .read(cx)
                                                    .value()
                                                    .parse()
                                                    .unwrap_or(0);
                                                if let Some(track) =
                                                    this.player.playlist_mut().get_mut(idx)
                                                {
                                                    track.title = title;
                                                    track.artist = artist;
                                                    track.album = album;
                                                    track.genre = genre;
                                                    track.year = year;
                                                    track.track_number = track_num;
                                                    track.rating = rating.min(5);
                                                }
                                                this.modal = None;
                                            }
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    .into_any_element()
            }
            ModalKind::SimilarTracks => {
                let hits = &self.similar_tracks;
                let source = &self.similar_tracks_source;
                let source_name = std::path::Path::new(source)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(self.tr.pq_unknown);
                let close_btn2 = Button::new("modal_close2")
                    .label(self.tr.ctrl_stop)
                    .ghost()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        this.modal = None;
                    }));
                v_flex()
                    .w(px(500.0))
                    .max_h(px(560.0))
                    .rounded(px(12.0))
                    .bg(c.bg)
                    .p_6()
                    .gap_3()
                    .child(layout::txt(
                        &self.tr.similar_tracks_title.replace("{}", source_name),
                        16.0,
                        c.text_title,
                    ))
                    .child(div().w_full().h(px(1.0)).bg(c.divider))
                    .child(if hits.is_empty() {
                        v_flex()
                            .child(layout::txt(self.tr.similar_tracks_empty, 12.0, c.text_dim))
                            .into_any_element()
                    } else {
                        v_flex()
                            .w_full()
                            .gap_1()
                            .children(hits.iter().enumerate().map(|(i, hit)| {
                                let hit_name = std::path::Path::new(&hit.path)
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(&hit.path);
                                let dist_str = format!("{:.3}", hit.distance);
                                let p = self.player.clone();
                                let hit_path = hit.path.clone();
                                let bg = if i % 2 == 0 {
                                    c.playlist_item
                                } else {
                                    c.playlist_item_hover
                                };
                                h_flex()
                                    .w_full()
                                    .h(px(28.0))
                                    .px_3()
                                    .gap_2()
                                    .rounded(px(4.0))
                                    .bg(bg)
                                    .hover(|s| s.bg(c.playlist_item_selected))
                                    .items_center()
                                    .cursor(gpui::CursorStyle::PointingHand)
                                    .child(layout::txt(&(i + 1).to_string(), 11.0, c.text_dim))
                                    .child(
                                        div()
                                            .flex_grow()
                                            .child(layout::txt(hit_name, 12.0, c.text)),
                                    )
                                    .child(layout::txt(&dist_str, 10.0, c.text_dim))
                                    .on_mouse_down(gpui::MouseButton::Left, move |_, _, _| {
                                        let p2 = p.clone();
                                        let path2 = hit_path.clone();
                                        crate::runtime().spawn_blocking(move || {
                                            let _ = p2.play_file(&path2);
                                        });
                                    })
                                    .into_any_element()
                            }))
                            .into_any_element()
                    })
                    .child(h_flex().w_full().justify_end().child(close_btn2))
                    .into_any_element()
            }
            ModalKind::Settings => v_flex()
                .w(px(640.0))
                .h(px(560.0))
                .rounded(px(12.0))
                .bg(c.bg)
                .overflow_hidden()
                .child(dialogs::render_settings_panel(
                    self.tr,
                    c,
                    self.settings_tab,
                    window,
                    cx,
                ))
                .into_any_element(),
            ModalKind::Equalizer => v_flex()
                .w(px(580.0))
                .max_h(px(560.0))
                .rounded(px(12.0))
                .bg(c.bg)
                .overflow_hidden()
                .child(self.render_equalizer_panel(c, window, cx))
                .into_any_element(),
        };

        div()
            .size_full()
            .bg(gpui::black().opacity(0.45))
            .flex()
            .items_center()
            .justify_center()
            .child(card)
    }

    /// Build a key/value list describing the currently playing track.
    fn song_info_text(&self) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        if let Some(track) = self.player.playlist().current_track() {
            rows.push((
                self.tr.info_key_title.into(),
                if track.title.is_empty() {
                    track.file_name.clone()
                } else {
                    track.title.clone()
                },
            ));
            rows.push((self.tr.info_key_artist.into(), track.artist.clone()));
            rows.push((self.tr.info_key_album.into(), track.album.clone()));
            let d = track.duration;
            rows.push((
                self.tr.info_key_duration.into(),
                format!("{:02}:{:02}", d.as_secs() / 60, d.as_secs() % 60),
            ));
            rows.push((self.tr.info_key_type.into(), track.file_type.clone()));
            rows.push((
                self.tr.info_key_bitrate.into(),
                if track.bitrate > 0 {
                    format!("{} kbps", track.bitrate)
                } else {
                    "--".into()
                },
            ));
            rows.push((
                self.tr.info_key_sample_rate.into(),
                if track.sample_rate > 0 {
                    format!("{} Hz", track.sample_rate)
                } else {
                    "--".into()
                },
            ));
            rows.push((
                self.tr.info_key_channels.into(),
                if track.channels > 0 {
                    format!("{}", track.channels)
                } else {
                    "--".into()
                },
            ));
            rows.push((
                self.tr.info_key_favourite.into(),
                if track.is_favourite {
                    self.tr.info_yes.into()
                } else {
                    self.tr.info_no.into()
                },
            ));
            rows.push((self.tr.info_key_path.into(), track.file_path.clone()));
        } else {
            rows.push((self.tr.info_hint.into(), self.tr.info_no_track.into()));
        }
        rows
    }

    /// Render a labeled input row for the track editor modal.
    fn render_editor_field(
        &self,
        label: &str,
        input: &Entity<InputState>,
        c: &UiColors,
    ) -> impl IntoElement {
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(
                div()
                    .w(px(64.0))
                    .child(layout::txt(label, 11.0, c.text_dim)),
            )
            .child(
                h_flex()
                    .flex_grow()
                    .h(px(28.0))
                    .bg(c.bg)
                    .rounded(px(4.0))
                    .px_2()
                    .items_center()
                    .child(Input::new(input)),
            )
    }

    /// Render the format-conversion modal card. Picking a target format opens a
    /// file picker and converts via the bundled ffmpeg (if available).
    fn render_format_convert_card(&self, c: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let close_btn = Button::new("fc_close2")
            .label(self.tr.fmt_convert_close)
            .ghost()
            .on_click(cx.listener(|this, _, _window, _cx| {
                this.modal = None;
            }));

        let formats: [(&'static str, &'static str); 6] = [
            ("fc_mp3", "mp3"),
            ("fc_flac", "flac"),
            ("fc_wav", "wav"),
            ("fc_ogg", "ogg"),
            ("fc_aac", "aac"),
            ("fc_m4a", "m4a"),
        ];
        let fmt_btns: Vec<AnyElement> = formats
            .iter()
            .map(|(id, fmt)| {
                let fmt = *fmt;
                Button::new(*id)
                    .label(self.tr.fmt_convert_to.replace("{}", fmt))
                    .compact()
                    .ghost()
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        let weak = cx.entity().downgrade();
                        let tr = this.tr;
                        let fmt = fmt;
                        run_blocking_dialog_app(
                            cx,
                            &weak,
                            || {
                                rfd::FileDialog::new()
                                    .add_filter(
                                        i18n::global_tr().filter_audio_files,
                                        &["mp3", "flac", "wav", "ogg", "aac", "m4a", "wma", "ape"],
                                    )
                                    .pick_file()
                            },
                            move |file, _this, cx| {
                                if let Some(file) = file {
                                    let src = file.to_string_lossy().to_string();
                                    let dst = std::path::Path::new(&src)
                                        .with_extension(fmt)
                                        .to_string_lossy()
                                        .to_string();
                                    // Run the conversion off the UI thread and report
                                    // the result back into the dialog.
                                    cx.spawn(async move |weak_view, cx| {
                                        let src_clone = src.clone();
                                        let dst_clone = dst.clone();
                                        let result = tokio::task::spawn_blocking(move || {
                                            std::process::Command::new("ffmpeg")
                                                .args(["-y", "-i", &src_clone, &dst_clone])
                                                .status()
                                        })
                                        .await;
                                        let msg = match result {
                                            Ok(Ok(status)) if status.success() => {
                                                tracing::info!(
                                                    "[Convert] 转换成功: {} -> {}",
                                                    src,
                                                    dst
                                                );
                                                tr.fmt_convert_done.replace("{}", &dst)
                                            }
                                            Ok(Ok(status)) => {
                                                tracing::error!(
                                                    "[Convert] ffmpeg 退出码: {:?}",
                                                    status.code()
                                                );
                                                tr.fmt_convert_failed_code
                                                    .replace("{}", &format!("{:?}", status.code()))
                                            }
                                            Ok(Err(e)) => {
                                                tracing::error!("[Convert] 转换失败: {}", e);
                                                tr.fmt_convert_failed.replace("{}", &e.to_string())
                                            }
                                            Err(e) => {
                                                tracing::error!("[Convert] 转换任务异常: {}", e);
                                                tr.fmt_convert_error.replace("{}", &e.to_string())
                                            }
                                        };
                                        let _ = weak_view.update(cx, |this, cx| {
                                            this.format_convert_status = Some(msg);
                                            cx.notify();
                                        });
                                    })
                                    .detach();
                                }
                                cx.notify();
                            },
                        );
                    }))
                    .into_any_element()
            })
            .collect();

        v_flex()
            .w(px(440.0))
            .max_h(px(520.0))
            .rounded(px(12.0))
            .bg(c.bg)
            .p_6()
            .gap_3()
            .child(layout::txt(self.tr.menu_format_convert, 16.0, c.text_title))
            .child(layout::txt(self.tr.fmt_convert_hint, 11.0, c.text_dim))
            .child(div().w_full().h(px(1.0)).bg(c.divider))
            .child(v_flex().w_full().gap_2().children(fmt_btns))
            .child(if let Some(status) = &self.format_convert_status {
                layout::txt(status, 11.0, c.text_dim).into_any_element()
            } else {
                div().into_any_element()
            })
            .child(h_flex().w_full().justify_end().child(close_btn))
            .into_any_element()
    }

    /// Render the "Open URL" dialog overlay. Shows a text input where the
    /// user can paste a URL (e.g. an http stream or podcast), then opens it
    /// via the player's `play_file` method (which delegates to the engine).
    pub(super) fn render_url_dialog(
        &self,
        c: &UiColors,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let close_btn = Button::new("url_close")
            .label(self.tr.fmt_convert_close)
            .ghost()
            .on_click(cx.listener(|this, _, _window, _cx| {
                this.url_dialog_open = false;
            }));

        v_flex()
            .size_full()
            .justify_center()
            .items_center()
            .bg(gpui::Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: 0.4,
            })
            .child(
                v_flex()
                    .w(px(440.0))
                    .rounded(px(12.0))
                    .bg(c.bg)
                    .p_6()
                    .gap_4()
                    .child(layout::txt(self.tr.url_title, 16.0, c.text_title))
                    .child(layout::txt(self.tr.url_hint, 11.0, c.text_dim))
                    .child(
                        div()
                            .w_full()
                            .h(px(32.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(c.border)
                            .bg(c.panel)
                            .px_3()
                            .child(gpui_component::input::Input::new(&self.url_state).w_full()),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap_2()
                            .child(close_btn)
                            .child(
                                Button::new("url_play")
                                    .label(self.tr.ctrl_play)
                                    .primary()
                                    .on_click(cx.listener(|this, _, _window, _cx| {
                                        let url = this.url_state.read(_cx).value().to_string();
                                        if !url.is_empty() {
                                            let _ = this.player.play_file(&url);
                                            tracing::info!("[URL] 播放网络流: {}", url);
                                        }
                                        this.url_dialog_open = false;
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}

