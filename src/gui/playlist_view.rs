//! 播放列表渲染：停靠区 / 列表主体（从 gui/mod.rs 拆出）。
//!
//! 只负责 UI 组装；播放与持久化逻辑仍在 Player / MusicPlayer。

use super::*;

impl MusicPlayer {
    /// One-line format/file info string shown on the now-playing screen.
    pub(super) fn format_line(&self) -> String {
        if let Some(track) = self.player.playlist().current_track() {
            let ft = if !track.file_type.is_empty() {
                track.file_type.clone()
            } else {
                "--".into()
            };
            let bit = if track.bitrate > 0 {
                format!("{} kbps", track.bitrate)
            } else {
                "--".into()
            };
            let sr = if track.sample_rate > 0 {
                format!("{} Hz", track.sample_rate)
            } else {
                "--".into()
            };
            format!("{}  ·  {}  ·  {}", ft, bit, sr)
        } else {
            String::new()
        }
    }

    /// Right-docked playlist column for Big mode. Re-uses the existing
    /// `render_playlist` (the full track list) but wraps it with a header
    /// (title + search + add button) and a fixed dock width.
    pub(super) fn render_playlist_dock(
        &self,
        tracks: &[Track],
        current_idx: Option<usize>,
        layout_mode: LayoutMode,
        c: &UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.entity().downgrade();

        v_flex()
            .w(px(theme::PLAYLIST_DOCK_WIDTH))
            .h_full()
            .bg(c.panel)
            .child(
                // Header: "播放队列" + search box + add button
                h_flex().items_center().justify_between()
                    .w_full().px_3().h(px(36.0))
                    .bg(c.panel_alt)
                    .child(layout::txt(self.tr.pq_title, 13.0, c.text_title))
                    .child(
                        h_flex().gap_1()
                            .child(Button::new("dock_search").icon(IconName::Search).ghost().compact().on_click(|_, _, _| {
                                ACTIVE_PANEL.store(3, Ordering::Relaxed);
                            }))
                            .child(Button::new("dock_add").icon(IconName::Plus).ghost().compact().on_click(cx.listener(|this, _, _window, _cx| {
                                let p = this.player.clone();
                                crate::runtime().spawn_blocking(move || {
                                    let paths = rfd::FileDialog::new()
                                        .add_filter(i18n::global_tr().filter_audio_files, &["mp3", "flac", "wav", "ogg", "aac", "m4a", "wma", "ape"])
                                        .pick_files();
                                    if let Some(paths) = paths {
                                        let mut pl = p.playlist_mut();
                                        for path in &paths {
                                            pl.add_track(crate::core::playlist::Track::new(path.to_str().unwrap_or_default()));
                                        }
                                    }
                                });
                            })))
                    )
            )
            .child(
                // Filter chips: 默认列表 / 我喜欢的音乐 / 最近播放
                h_flex().w_full().px_2().py_1().gap_1()
                    .children({
                        let total = tracks.len();
                        let fav_count = tracks.iter().filter(|t| t.is_favourite).count();
                        let recent_count = self.recent_tracks.len();
                        let cur = self.playlist_filter_mode;
                        let w = weak.clone();
                        [
                            ("chip_all", PlaylistFilterMode::All,       self.tr.pq_filter_all.replace("{}", &total.to_string()),       cur == PlaylistFilterMode::All),
                            ("chip_fav", PlaylistFilterMode::Favorites, self.tr.pq_filter_fav.replace("{}", &fav_count.to_string()),    cur == PlaylistFilterMode::Favorites),
                            ("chip_rec", PlaylistFilterMode::Recent,    self.tr.pq_filter_recent.replace("{}", &recent_count.to_string()), cur == PlaylistFilterMode::Recent),
                        ].into_iter().map(move |(id, m, label, selected)| {
                            let w = w.clone();
                            Button::new(id)
                                .label(label)
                                .compact().ghost()
                                .text_color(if selected { c.accent } else { c.text_dim })
                                .bg(if selected { c.accent.opacity(0.18) } else { Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 } })
                                .on_click(move |_, _, cx| {
                                    let _ = w.update(cx, |this, cx| {
                                        this.playlist_filter_mode = m;
                                        cx.notify();
                                    });
                                })
                        })
                    })
            )
            .child(
                // Toolbar: +添加 / ×删除 / ↕排序 / ≡列表 / ✏编辑 / ⟳
                h_flex().w_full().px_3().py_1().gap_3().items_center()
                    .child(Button::new("pl_add").label(self.tr.pq_btn_add).compact().ghost().text_size(px(10.0)).on_click({
                        let w = weak.clone();
                        let w2 = weak.clone();
                        move |_, _, cx| {
                            let _ = w.update(cx, |_this, cx| {
                                let weak_ = w2.clone();
                                run_blocking_dialog_app(cx, &weak_,
                                    || rfd::FileDialog::new()
                                        .add_filter(i18n::global_tr().filter_audio_files, &["mp3", "flac", "wav", "ogg", "aac", "m4a", "wma", "ape"])
                                        .add_filter(i18n::global_tr().nav_playlists, &["m3u", "m3u8"])
                                        .pick_file(),
                                    |file, this, cx| {
                                        if let Some(file) = file {
                                            let path = file.to_string_lossy().to_string();
                                            if path.ends_with(".m3u") || path.ends_with(".m3u8") {
                                                if let Ok(tracks) = crate::core::playlist::Playlist::import_m3u(&path) {
                                                    this.player.playlist_mut().add_tracks(tracks);
                                                }
                                            } else {
                                                let _ = this.player.play_file(&path);
                                            }
                                        }
                                        cx.notify();
                                    });
                            });
                        }
                    }))
                    .child(Button::new("pl_remove").label(self.tr.pq_btn_remove).compact().ghost().text_size(px(10.0)).on_click({
                        let w = weak.clone();
                        move |_, _, cx| {
                            let _ = w.update(cx, |this, cx| {
                                if let Some(idx) = this.player.playlist().current_index() {
                                    this.player.playlist_mut().remove(idx);
                                }
                                cx.notify();
                            });
                        }
                    }))
                    .child(Button::new("pl_sort").label(self.tr.pq_btn_sort).compact().ghost().text_size(px(10.0)).on_click({
                        let w = weak.clone();
                        move |_, _, cx| {
                            let _ = w.update(cx, |this, cx| {
                                this.player.playlist_mut().sort(crate::core::playlist::SortMode::Title, false);
                                cx.notify();
                            });
                        }
                    }))
                    .child(Button::new("pl_list").label(if self.playlist_view_mode == PlaylistViewMode::Detail { self.tr.pq_btn_compact } else { self.tr.pq_btn_detail }).compact().ghost().text_size(px(10.0)).on_click({
                        let w = weak.clone();
                        move |_, _, cx| {
                            let _ = w.update(cx, |this, cx| {
                                this.playlist_view_mode = match this.playlist_view_mode {
                                    PlaylistViewMode::Detail => PlaylistViewMode::Compact,
                                    PlaylistViewMode::Compact => PlaylistViewMode::Detail,
                                };
                                cx.notify();
                            });
                        }
                    }))
                    .child(Button::new("pl_edit").label(self.tr.pq_btn_edit).compact().ghost().text_size(px(10.0)).on_click({
                        let w = weak.clone();
                        let e_title = self.editor_title_input.clone();
                        let e_artist = self.editor_artist_input.clone();
                        let e_album = self.editor_album_input.clone();
                        let e_genre = self.editor_genre_input.clone();
                        let e_year = self.editor_year_input.clone();
                        let e_tnum = self.editor_track_num_input.clone();
                        let e_rating = self.editor_rating_input.clone();
                        move |_, window, cx| {
                            let data = w.update(cx, |this, _cx| {
                                this.player.playlist().current_index().and_then(|idx| {
                                    this.player.playlist().get(idx).map(|t| {
                                        (idx, t.title.clone(), t.artist.clone(), t.album.clone(), t.genre.clone(),
                                         if t.year > 0 { t.year.to_string() } else { String::new() },
                                         if t.track_number > 0 { t.track_number.to_string() } else { String::new() },
                                         if t.rating > 0 { t.rating.to_string() } else { String::new() })
                                    })
                                })
                            }).ok().flatten();
                            if let Some((idx, title, artist, album, genre, year, tnum, rating)) = data {
                                e_title.update(cx, |s, cx| s.set_value(&title, window, cx));
                                e_artist.update(cx, |s, cx| s.set_value(&artist, window, cx));
                                e_album.update(cx, |s, cx| s.set_value(&album, window, cx));
                                e_genre.update(cx, |s, cx| s.set_value(&genre, window, cx));
                                e_year.update(cx, |s, cx| s.set_value(&year, window, cx));
                                e_tnum.update(cx, |s, cx| s.set_value(&tnum, window, cx));
                                e_rating.update(cx, |s, cx| s.set_value(&rating, window, cx));
                                let _ = w.update(cx, |this, cx| {
                                    this.editor_track_idx = Some(idx);
                                    this.modal = Some(ModalKind::TrackEditor);
                                    cx.notify();
                                });
                            }
                        }
                    }))
                    .child(Button::new("pl_refresh").label("⟳").compact().ghost().text_size(px(10.0)).on_click(cx.listener(|this, _, _window, cx| {
                        // Re-read current playlist state
                        let tracks = this.player.playlist().clone();
                        let _ = tracks;
                        cx.notify();
                    })))
            )
            .child(
                // The actual playlist (flex_grow fills the rest)
                v_flex().flex_grow().h_full().child(
                    self.render_playlist(tracks, current_idx, layout_mode, window, cx)
                )
            )
    }

    fn _render_playlist_panel(
        &self,
        tracks: &[Track],
        _layout_mode: LayoutMode,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let c = &self.colours;
        let total = tracks.len();
        let fav_count = tracks.iter().filter(|t| t.is_favourite).count();
        let recent_count = self.recent_tracks.len();
        let cur = self.playlist_filter_mode;
        let weak = cx.entity().downgrade();

        let entries: [(
            &'static str,
            PlaylistFilterMode,
            &'static str,
            IconName,
            usize,
        ); 3] = [
            (
                "pl_default",
                PlaylistFilterMode::All,
                self.tr.default_list,
                IconName::LayoutDashboard,
                total,
            ),
            (
                "pl_fav",
                PlaylistFilterMode::Favorites,
                self.tr.nav_favorites,
                IconName::Heart,
                fav_count,
            ),
            (
                "pl_recent",
                PlaylistFilterMode::Recent,
                self.tr.nav_recent,
                IconName::Calendar,
                recent_count,
            ),
        ];

        v_flex()
            .w(px(LEFT_PANEL_WIDTH))
            .h_full()
            .bg(c.panel)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_3()
                    .h(px(36.0))
                    .bg(c.panel_alt)
                    .child(layout::txt(self.tr.nav_playlists, 13.0, c.text_title))
                    .child(
                        Button::new("pl_add")
                            .icon(IconName::Plus)
                            .compact()
                            .ghost()
                            .text_color(c.text_dim)
                            .on_click(cx.listener(|this, _, _window, _cx| {
                                let plists = this.player.list_playlists();
                                let num = plists.len() + 1;
                                let base = this.tr.pl_new_list.replace("{}", &num.to_string());
                                // Unique name: `create_playlist` now refuses to
                                // overwrite an existing playlist, so a colliding
                                // name must be resolved here instead of failing.
                                let name = this.player.unique_playlist_name(&base);
                                if let Err(e) = this.player.create_playlist(&name) {
                                    tracing::warn!("Create playlist failed: {}", e);
                                }
                            })),
                    ),
            )
            .child(v_flex().w_full().py_1().children(entries.iter().map(
                |(id, mode, name, icon, count)| {
                    let selected = cur == *mode;
                    let text_color = if selected { c.accent } else { c.text };
                    let m = *mode;
                    let w = weak.clone();
                    Button::new(*id)
                        .icon(icon.clone())
                        .label(format!("{}  ({})", name, count))
                        .w_full()
                        .justify_start()
                        .px_3()
                        .h(px(32.0))
                        .ghost()
                        .bg(if selected {
                            c.accent.opacity(0.18)
                        } else {
                            Hsla {
                                h: 0.0,
                                s: 0.0,
                                l: 0.0,
                                a: 0.0,
                            }
                        })
                        .text_color(text_color)
                        .on_click(move |_, _, cx| {
                            let _ = w.update(cx, |this, cx| {
                                this.playlist_filter_mode = m;
                                ACTIVE_PANEL.store(0, Ordering::Relaxed);
                                cx.notify();
                            });
                        })
                },
            )))
    }

    fn render_playlist(
        &self,
        tracks: &[Track],
        current_idx: Option<usize>,
        layout_mode: LayoutMode,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view = cx.entity().clone();
        let c = &self.colours;
        let player = self.player.clone();
        let filter_text = self.playlist_filter_text.clone();
        let filter_mode = self.playlist_filter_mode;

        // Filter tracks based on search text and filter mode
        let filtered_indices: Vec<usize> = tracks
            .iter()
            .enumerate()
            .filter_map(|(i, track)| {
                let matches_mode = match filter_mode {
                    PlaylistFilterMode::All => true,
                    PlaylistFilterMode::Artist => !track.artist.is_empty(),
                    PlaylistFilterMode::Album => !track.album.is_empty(),
                    PlaylistFilterMode::_Genre => !track.genre.is_empty(),
                    PlaylistFilterMode::Favorites => track.is_favourite,
                    PlaylistFilterMode::Recent => {
                        self.recent_tracks.iter().any(|p| p == &track.file_path)
                    }
                };

                if !matches_mode {
                    return None;
                }

                if filter_text.trim().is_empty() {
                    return Some(i);
                }

                let kw = filter_text.to_lowercase();
                let matches_search = track.title.to_lowercase().contains(&kw)
                    || track.artist.to_lowercase().contains(&kw)
                    || track.album.to_lowercase().contains(&kw)
                    || track.file_name.to_lowercase().contains(&kw)
                    || track.genre.to_lowercase().contains(&kw);

                if matches_search {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();

        let total_count = tracks.len();
        let filtered_count = filtered_indices.len();

        // Adjust row height and font size based on layout mode and config
        let row_height = self.config_cache.appearance.playlist_row_height as f32;
        let font_size = match layout_mode {
            LayoutMode::Big => 12.0,
            LayoutMode::Narrow => 11.0,
            LayoutMode::Small => 10.0,
        };
        let header_size = match layout_mode {
            LayoutMode::Big => 14.0,
            LayoutMode::Narrow => 13.0,
            LayoutMode::Small => 12.0,
        };

        // Header text based on filter state
        let header_text = if !filter_text.is_empty() {
            self.tr
                .pq_header_filtered
                .replace("{}", &filtered_count.to_string())
                .replace("{}", &total_count.to_string())
        } else if filter_mode == PlaylistFilterMode::All {
            self.tr
                .pq_header_all
                .replace("{}", &total_count.to_string())
        } else if filter_mode == PlaylistFilterMode::Favorites {
            self.tr
                .pq_header_fav
                .replace("{}", &filtered_count.to_string())
        } else if filter_mode == PlaylistFilterMode::Recent {
            self.tr
                .pq_header_recent
                .replace("{}", &filtered_count.to_string())
        } else {
            self.tr
                .pq_header_filtered
                .replace("{}", &filtered_count.to_string())
                .replace("{}", &total_count.to_string())
        };

        v_flex()
            .flex_grow()
            .h_full()
            .bg(c.bg)
            .child(
                v_flex()
                    .w_full()
                    .bg(c.control_bar_bg)
                    .child(
                        h_flex()
                            .items_center().justify_between()
                            .w_full()
                            .px_4().py_2()
                            .child(layout::txt(&header_text, header_size, c.text_title))
                            .child(
                                h_flex().gap_1()
                                    .child(Button::new("pl_add").icon(IconName::Plus).compact().ghost()
                                        .on_click(cx.listener(|_this, _, _window, cx| {
                                            run_blocking_dialog(cx,
                                                || -> Option<std::path::PathBuf> {
                                                    rfd::FileDialog::new()
                                        .add_filter(i18n::global_tr().filter_audio_files, &["mp3", "flac", "wav", "ogg", "aac", "m4a", "wma", "ape"])
                                                        .pick_file()
                                                },
                                                |file, this, cx| {
                                                    if let Some(file) = file {
                                                        let _ = this.player.play_file(file.to_str().unwrap_or_default());
                                                    }
                                                    cx.notify();
                                                });
                                        })))
                                    .child(Button::new("pl_import").icon(IconName::ArrowDown).compact().ghost()
                                        .on_click(cx.listener(|_this, _, _window, cx| {
                                            run_blocking_dialog(cx,
                                                || -> Option<std::path::PathBuf> {
                                                    rfd::FileDialog::new()
                                                        .add_filter(i18n::global_tr().nav_playlists, &["m3u", "m3u8", "wpl", "ttpl", "playlist"])
                                                        .pick_file()
                                                },
                                                |file, this, cx| {
                                                    if let Some(file) = file {
                                                        let path = file.to_string_lossy().to_string();
                                                        let ext = std::path::Path::new(&path).extension()
                                                            .and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                                                        if let Ok(tracks) = match ext.as_str() {
                                                            "m3u" | "m3u8" => crate::core::playlist::Playlist::import_m3u(&path).map_err(|e| e.to_string()),
                                                            "wpl" | "ttpl" | "playlist" => {
                                                                match crate::playlist_format::read_playlist(&path) {
                                                                    Ok(paths) => Ok(paths.into_iter().map(|p| crate::core::playlist::Track::new(&p)).collect()),
                                                                    Err(e) => Err(e.to_string()),
                                                                }
                                                            }
                                                            _ => Err(crate::gui::i18n::global_tr().format_unsupported.to_string()),
                                                        } {
                                                            let count = tracks.len();
                                                            this.player.playlist_mut().add_tracks(tracks);
                                                            tracing::info!("[Playlist] 导入 {} 首", count);
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                        })))
                                    .child(Button::new("pl_clear").label(self.tr.pq_clear).compact().ghost()
                                        .on_click(cx.listener(|this, _, _w, _cx| {
                                            this.player.playlist_mut().clear();
                                        })))
                            )
                    )
                    // Search and filter bar with proper Input
                    .child(
                        h_flex()
                            .w_full()
                            .px_4().py_1()
                            .gap_2()
                            .bg(c.panel_alt)
                            .items_center()
                            .child(
                                // Search input area
                                h_flex()
                                    .flex_grow()
                                    .h(px(24.0))
                                    .bg(c.bg)
                                    .rounded(px(4.0))
                                    .px_1()
                                    .items_center()
                                    .child(
                                        gpui_component::input::Input::new(&self.search_input)
                                    )
                            )
                            .child(
                                // Filter: All
                                Button::new("pl_filter_all")
                                    .label(if filter_mode == PlaylistFilterMode::All { format!("● {}", self.tr.pq_chip_all) } else { self.tr.pq_chip_all.to_string() })
                                    .compact()
                                    .bg(if filter_mode == PlaylistFilterMode::All { c.accent } else { Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 } })
                                    .ghost()
                                    .on_click(cx.listener(|this, _, _window, _cx| {
                                        this.playlist_filter_mode = PlaylistFilterMode::All;
                                    }))
                            )
                            .child(
                                // Filter: Artists
                                Button::new("pl_filter_artist")
                                    .label(if filter_mode == PlaylistFilterMode::Artist { format!("● {}", self.tr.pq_chip_artist) } else { self.tr.pq_chip_artist.to_string() })
                                    .compact()
                                    .bg(if filter_mode == PlaylistFilterMode::Artist { c.accent } else { Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 } })
                                    .ghost()
                                    .on_click(cx.listener(|this, _, _window, _cx| {
                                        this.playlist_filter_mode = PlaylistFilterMode::Artist;
                                    }))
                            )
                            .child(
                                // Filter: Album
                                Button::new("pl_filter_album")
                                    .label(if filter_mode == PlaylistFilterMode::Album { format!("● {}", self.tr.pq_chip_album) } else { self.tr.pq_chip_album.to_string() })
                                    .compact()
                                    .bg(if filter_mode == PlaylistFilterMode::Album { c.accent } else { Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 } })
                                    .ghost()
                                    .on_click(cx.listener(|this, _, _window, _cx| {
                                        this.playlist_filter_mode = PlaylistFilterMode::Album;
                                    }))
                            )
                            .child(
                                // Filter: Favorites
                                Button::new("pl_filter_fav")
                                    .label(if filter_mode == PlaylistFilterMode::Favorites { format!("♥ {}", self.tr.pq_chip_fav) } else { self.tr.pq_chip_fav.to_string() })
                                    .compact()
                                    .bg(if filter_mode == PlaylistFilterMode::Favorites { c.accent } else { Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 } })
                                    .ghost()
                                    .on_click(cx.listener(|this, _, _window, _cx| {
                                        this.playlist_filter_mode = PlaylistFilterMode::Favorites;
                                    }))
                            )
                    )
            )
            // Column headers
            .child(
                if self.playlist_view_mode == PlaylistViewMode::Detail {
                    h_flex()
                    .w_full()
                    .h(px(24.0))
                    .px_4().gap_3()
                    .bg(c.panel_alt)
                    .items_center()
                    .child(div().w(px(10.0))) // align with drag handle
                    .child(div().w(px(28.0))) // align with row index column
                    .child(
                        Button::new("sort_title")
                            .label((if self.playlist_sort_field == PlaylistSortField::Title {
                                if self.playlist_sort_asc { format!("{}{}", self.tr.pq_col_title, self.tr.pq_col_asc) } else { format!("{}{}", self.tr.pq_col_title, self.tr.pq_col_desc) }
                            } else { self.tr.pq_col_title.to_string() }).to_string())
                            .compact().ghost()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .flex_grow()
                            .on_click(cx.listener(|this, _, _window, _cx| {
                                if this.playlist_sort_field == PlaylistSortField::Title {
                                    this.playlist_sort_asc = !this.playlist_sort_asc;
                                } else {
                                    this.playlist_sort_field = PlaylistSortField::Title;
                                    this.playlist_sort_asc = true;
                                }
                                this.player.playlist_mut().sort(crate::core::playlist::SortMode::Title, !this.playlist_sort_asc);
                            }))
                    )
                    .child(
                        if matches!(layout_mode, LayoutMode::Big) {
                            Button::new("sort_artist")
                                .label((if self.playlist_sort_field == PlaylistSortField::Artist {
                                    if self.playlist_sort_asc { format!("{}{}", self.tr.pq_col_artist, self.tr.pq_col_asc) } else { format!("{}{}", self.tr.pq_col_artist, self.tr.pq_col_desc) }
                                } else { self.tr.pq_col_artist.to_string() }).to_string())
                                .compact().ghost()
                                .text_size(px(10.0))
                                .text_color(c.text_dim)
                                .w(px(80.0))
                                .on_click(cx.listener(|this, _, _window, _cx| {
                                    if this.playlist_sort_field == PlaylistSortField::Artist {
                                        this.playlist_sort_asc = !this.playlist_sort_asc;
                                    } else {
                                        this.playlist_sort_field = PlaylistSortField::Artist;
                                        this.playlist_sort_asc = true;
                                    }
                                    this.player.playlist_mut().sort(crate::core::playlist::SortMode::Artist, !this.playlist_sort_asc);
                                })).into_any_element()
                        } else {
                            div().into_any_element()
                        }
                    )
                    .child(
                        if matches!(layout_mode, LayoutMode::Big) {
                            Button::new("sort_album")
                                .label((if self.playlist_sort_field == PlaylistSortField::Album {
                                    if self.playlist_sort_asc { format!("{}{}", self.tr.pq_col_album, self.tr.pq_col_asc) } else { format!("{}{}", self.tr.pq_col_album, self.tr.pq_col_desc) }
                                } else { self.tr.pq_col_album.to_string() }).to_string())
                                .compact().ghost()
                                .text_size(px(10.0))
                                .text_color(c.text_dim)
                                .w(px(80.0))
                                .on_click(cx.listener(|this, _, _window, _cx| {
                                    if this.playlist_sort_field == PlaylistSortField::Album {
                                        this.playlist_sort_asc = !this.playlist_sort_asc;
                                    } else {
                                        this.playlist_sort_field = PlaylistSortField::Album;
                                        this.playlist_sort_asc = true;
                                    }
                                    this.player.playlist_mut().sort(crate::core::playlist::SortMode::Album, !this.playlist_sort_asc);
                                })).into_any_element()
                        } else {
                            div().into_any_element()
                        }
                    )
                    .child(
                        Button::new("sort_dur")
                            .label((if self.playlist_sort_field == PlaylistSortField::Duration {
                                if self.playlist_sort_asc { format!("{}{}", self.tr.pq_col_duration, self.tr.pq_col_asc) } else { format!("{}{}", self.tr.pq_col_duration, self.tr.pq_col_desc) }
                            } else { self.tr.pq_col_duration.to_string() }).to_string())
                            .compact().ghost()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .w(px(48.0))
                            .on_click(cx.listener(|this, _, _window, _cx| {
                                if this.playlist_sort_field == PlaylistSortField::Duration {
                                    this.playlist_sort_asc = !this.playlist_sort_asc;
                                } else {
                                    this.playlist_sort_field = PlaylistSortField::Duration;
                                    this.playlist_sort_asc = true;
                                }
                                this.player.playlist_mut().sort(crate::core::playlist::SortMode::Time, !this.playlist_sort_asc);
                            }                            ))
                    )
                } else {
                    div().h(px(0.0))
                }
            )
            .child({
                let n = filtered_count;
                let c2 = self.colours.clone();
                let cv = view.clone();
                let cp = player.clone();
                let ci = current_idx;
                let play_vm = self.playlist_view_mode;
                let da = self.playlist_drag_active;
                let dt = self.playlist_drag_to;
                let scroll_handle = self.playlist_scroll_handle.clone();
                let indices = filtered_indices;
                let tracks2 = tracks.to_vec();
                let s_play = self.tr.ctrl_play;
                let s_play_next = self.tr.menu_play_next;
                let s_remove = self.tr.menu_remove_track;
                let s_fav = self.tr.menu_favourite;
                let s_unfav = self.tr.menu_unfavourite;
                let s_clear_rating = self.tr.menu_clear_rating;
                let s_find_similar = self.tr.menu_find_similar;
                let s_r1 = self.tr.menu_rating_1;
                let s_r2 = self.tr.menu_rating_2;
                let s_r3 = self.tr.menu_rating_3;
                let s_r4 = self.tr.menu_rating_4;
                let s_r5 = self.tr.menu_rating_5;
                let s_open_location = self.tr.menu_open_file_location;
                let s_copy_path = self.tr.menu_copy_path;
                let s_properties = self.tr.menu_properties;
                let cv_for_similar = cv.clone();

                uniform_list("playlist_list", n, move |range, _window, _cx| {
                    range.map(|rel_i| {
                        let i = indices[rel_i];
                        let track = &tracks2[i];
                        let is_current = ci == Some(i);
                        let bg = if is_current { c2.playlist_playing } else if i.is_multiple_of(2) { c2.playlist_item } else { c2.playlist_item_hover };
                        let text_color = if is_current { c2.accent } else { c2.text };
                        let display_name = if !track.title.is_empty() {
                            track.title.clone()
                        } else {
                            track.file_name.clone()
                        };
                        let duration = track.duration;
                        let dur_str = format!("{:02}:{:02}", duration.as_secs() / 60, duration.as_secs() % 60);
                        let file_path = track.file_path.clone();
                        let is_fav = track.is_favourite;
                        let ctx_player = cp.clone();
                        let cv_row = cv_for_similar.clone();

                        let is_drop_target = da && dt == Some(i);
                        let row_bg = if is_drop_target {
                            c2.accent.opacity(0.3)
                        } else {
                            bg
                        };

                        h_flex()
                            .id(("track", i))
                            .items_center()
                            .w_full()
                            .h(px(row_height))
                            .px_4().gap_3()
                            .bg(row_bg)
                            .hover(|s| s.bg(if is_drop_target { c2.accent.opacity(0.4) } else { c2.playlist_item_selected }))
                            .cursor(gpui::CursorStyle::PointingHand)
                            .child(
                                div()
                                    .w(px(10.0))
                                    .h(px(row_height - 4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor(gpui::CursorStyle::PointingHand)
                                    .text_color(c2.text_dim)
                                    .text_size(px(10.0))
                                    .child("⠿")
                                    .on_mouse_down(gpui::MouseButton::Left, {
                                        let v = cv.clone();
                                        let idx = i;
                                        move |_, _, cx| {
                                            v.update(cx, |this, _cx| {
                                                this.playlist_drag_active = true;
                                                this.playlist_drag_from = Some(idx);
                                                this.playlist_drag_to = Some(idx);
                                            });
                                        }
                                    })
                                    .on_mouse_up(gpui::MouseButton::Left, {
                                        let v = cv.clone();
                                        move |_, _, cx| {
                                            v.update(cx, |this, _cx| {
                                                if this.playlist_drag_active {
                                                    if let (Some(from), Some(to)) = (this.playlist_drag_from, this.playlist_drag_to) {
                                                        if from != to {
                                                            let _ = this.player.playlist_mut().move_track(from, to);
                                                        }
                                                    }
                                                }
                                                this.playlist_drag_active = false;
                                                this.playlist_drag_from = None;
                                                this.playlist_drag_to = None;
                                            });
                                        }
                                    })
                            )
                            .child(div().w(px(28.0)).child(layout::txt(&(i + 1).to_string(), font_size, c2.text_dim)))
                            .child(h_flex().flex_grow().child(layout::txt(&display_name, font_size, text_color)))
                            .child(if matches!(layout_mode, LayoutMode::Big) {
                                div().w(px(90.0)).child(layout::txt(&track.artist, font_size, c2.text_dim)).into_any_element()
                            } else {
                                div().into_any_element()
                            })
                            .child(if matches!(layout_mode, LayoutMode::Big) {
                                div().w(px(90.0)).child(layout::txt(&track.album, font_size, c2.text_dim)).into_any_element()
                            } else {
                                div().into_any_element()
                            })
                            .child(if is_fav { layout::txt("♥", font_size, c2.accent) } else { layout::txt("", font_size, c2.text_dim) })
                            .child(if play_vm == PlaylistViewMode::Detail {
                                layout::txt(&dur_str, font_size - 1.0, c2.text_dim).into_any_element()
                            } else {
                                div().into_any_element()
                            })
                            .on_click({
                                let v = cv.clone();
                                let idx = i;
                                let p = cp.clone();
                                move |e, _, _cx| {
                                    if e.modifiers().control {
                                        v.update(_cx, |this, _| {
                                            if this.playlist_selected.contains(&idx) {
                                                this.playlist_selected.remove(&idx);
                                            } else {
                                                this.playlist_selected.insert(idx);
                                            }
                                        });
                                    } else {
                                        v.update(_cx, |this, _| {
                                            this.playlist_selected.clear();
                                            this.playlist_selected.insert(idx);
                                        });
                                        let p2 = p.clone();
                                        runtime().spawn_blocking(move || { let _ = p2.play_at_index(idx); });
                                    }
                                }
                            })
                            .on_mouse_move({
                                let v = cv.clone();
                                let idx = i;
                                move |_, _, cx| {
                                    v.update(cx, |this, _cx| {
                                        if this.playlist_drag_active && this.playlist_drag_to != Some(idx) {
                                            this.playlist_drag_to = Some(idx);
                                        }
                                    });
                                }
                            })
                            .context_menu(move |menu, _w, _cx| {
                                let p_play = ctx_player.clone();
                                let p_remove = ctx_player.clone();
                                let p_fav = ctx_player.clone();
                                let p_next = ctx_player.clone();
                                let p_r1 = ctx_player.clone();
                                let p_r2 = ctx_player.clone();
                                let p_r3 = ctx_player.clone();
                                let p_r4 = ctx_player.clone();
                                let p_r5 = ctx_player.clone();
                                let p_r0 = ctx_player.clone();
                                let fp_loc = file_path.clone();
                                let fp_copy = file_path.clone();
                                let _fp_copy2 = file_path.clone();
                                let dn = display_name.clone();
                                let fav = is_fav;
                                let idx = i;
                                let s_fav_label = if fav { s_unfav } else { s_fav };

                                menu.item(PopupMenuItem::new(s_play).on_click(move |_, _, _| {
                                    let p = p_play.clone();
                                    runtime().spawn_blocking(move || { let _ = p.play_at_index(idx); });
                                }))
                                .item(PopupMenuItem::new(s_play_next).on_click(move |_, _, _| {
                                    p_next.push_next_track(idx);
                                }))
                                .separator()
                                .item(PopupMenuItem::new(s_remove).on_click(move |_, _, _| {
                                    p_remove.playlist_mut().remove(idx);
                                }))
                                .item(PopupMenuItem::new(s_fav_label).on_click(move |_, _, _| {
                                    p_fav.playlist_mut().toggle_favourite(idx);
                                }))
                                .separator()
                                .item(PopupMenuItem::new(s_r1).on_click(move |_, _, _| {
                                    p_r1.playlist_mut().set_rating(idx, 1);
                                }))
                                .item(PopupMenuItem::new(s_r2).on_click(move |_, _, _| {
                                    p_r2.playlist_mut().set_rating(idx, 2);
                                }))
                                .item(PopupMenuItem::new(s_r3).on_click(move |_, _, _| {
                                    p_r3.playlist_mut().set_rating(idx, 3);
                                }))
                                .item(PopupMenuItem::new(s_r4).on_click(move |_, _, _| {
                                    p_r4.playlist_mut().set_rating(idx, 4);
                                }))
                                .item(PopupMenuItem::new(s_r5).on_click(move |_, _, _| {
                                    p_r5.playlist_mut().set_rating(idx, 5);
                                }))
                                .item(PopupMenuItem::new(s_clear_rating).on_click(move |_, _, _| {
                                    p_r0.playlist_mut().set_rating(idx, 0);
                                }))
                                .item(PopupMenuItem::new(s_find_similar).on_click({
                                    let p = ctx_player.clone();
                                    let fp = fp_loc.clone();
                                    let weak_sim = cv_row.clone().downgrade();
                                    let fp_build = fp.clone();
                                    move |_, _, cx| {
                                        // Similarity search decodes the whole file and runs
                                        // ONNX inference — run it off the UI thread.
                                        let p = p.clone();
                                        let fp_build = fp_build.clone();
                                        let fp_apply = fp.clone();
                                        let weak_sim = weak_sim.clone();
                                        run_blocking_dialog_app(cx, &weak_sim, move || {
                                            p.find_similar(&fp_build, 10)
                                        }, move |hits, this, _cx| {
                                            tracing::info!("[Similar] Found {} similar tracks", hits.len());
                                            this.similar_tracks = hits;
                                            this.similar_tracks_source = fp_apply;
                                            this.modal = Some(ModalKind::SimilarTracks);
                                        });
                                    }
                                }))
                                .separator()
                                .item(PopupMenuItem::new(s_open_location).on_click({
                                    let fp_loc2 = fp_loc.clone();
                                    let _dn2 = dn.clone();
                                    let _fav2 = fav;
                                    move |_, _, _| {
                                    let path = std::path::Path::new(&fp_loc2);
                                    if let Some(_parent) = path.parent() {
                                        #[cfg(windows)]
                                        {
                                            let _ = std::process::Command::new("explorer")
                                                .arg("/select,")
                                                .arg(&fp_loc2)
                                                .spawn();
                                        }
                                        #[cfg(target_os = "macos")]
                                        {
                                            let _ = std::process::Command::new("open")
                                                .arg("-R")
                                                .arg(&fp_loc2)
                                                .spawn();
                                        }
                                        #[cfg(all(not(windows), not(target_os = "macos")))]
                                        {
                                            if let Some(p) = parent.to_str() {
                                                let _ = std::process::Command::new("xdg-open")
                                                    .arg(p)
                                                    .spawn();
                                            }
                                        }
                                    }
                                }}))
                                .item(PopupMenuItem::new(s_copy_path).on_click(move |_, _, _| {
                                    copy_text_to_clipboard(&fp_copy);
                                }))
                                .item(PopupMenuItem::new(s_properties).on_click({
                                let fp_loc2 = fp_loc.clone();
                                let _idx2 = idx;
                                let dn2 = dn.clone();
                                let fav2 = fav;
                                move |_, _, _| {
                                let file_size = std::path::Path::new(&fp_loc2).metadata().ok()
                                    .map(|m| {
                                        let bytes = m.len();
                                        if bytes > 1024 * 1024 {
                                            format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
                                        } else if bytes > 1024 {
                                            format!("{:.0} KB", bytes as f64 / 1024.0)
                                        } else {
                                            format!("{} B", bytes)
                                        }
                                    }).unwrap_or_else(|| "--".to_string());
                                let mod_time = std::path::Path::new(&fp_loc2).metadata().ok()
                                    .and_then(|m| m.modified().ok())
                                    .map(|t| {
                                        let secs = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                                        let days = secs / 86400;
                                        let year = 1970 + (days / 365) as u32;
                                        let month = ((days % 365) / 30 + 1) as u32;
                                        let day = ((days % 365) % 30 + 1) as u32;
                                        format!("{}-{:02}-{:02}", year, month, day)
                                    }).unwrap_or_else(|| "--".to_string());
                                let fav_txt = if fav2 { i18n::global_tr().info_yes } else { i18n::global_tr().info_no };
                                let info = i18n::tr_fmt(
                                    i18n::global_tr().info_advanced,
                                    &[&dn2, &"", &"", &"", &fp_loc2, &"", &fav_txt, &"", &"--", &"--", &file_size, &mod_time],
                                );
                                let _ = rfd::MessageDialog::new()
                                    .set_title(s_properties)
                                    .set_description(&info)
                                    .show();
                            }}))
                            })
                            .into_any_element()
                     }).collect::<Vec<_>>()
                })
                .track_scroll(scroll_handle)
                .flex_grow()
            })
    }
}

