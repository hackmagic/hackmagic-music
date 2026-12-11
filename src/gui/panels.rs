//! 侧栏面板渲染：在线源 / 文件浏览器 / 媒体库 / 均衡器（从 gui/mod.rs 拆出）。
//!
//! 面板只负责 UI 组装；数据与播放逻辑仍在 MusicPlayer / Player。

use super::*;

impl MusicPlayer {
    /// Render the file browser panel for browsing the local filesystem.
    /// Render the online music sources panel: source selector, search input,
    /// results list with play buttons.
    pub(super) fn render_online_sources_panel(
        &mut self,
        c: &UiColors,
        tr: &Tr,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let player = self.player.clone();
        // Honour `[source] enabled` from config instead of always using every
        // registered source (the config previously had no effect in the GUI).
        let enabled_ids = self.config_cache.source.enabled.clone();
        let sources = crate::source::enabled_sources(&enabled_ids);
        let source_count = sources.len();

        // Clamp selected index
        if source_count > 0 && self.online_selected_source >= source_count {
            self.online_selected_source = source_count - 1;
        }

        let current_source = if source_count > 0 && self.online_selected_source < source_count {
            Some(sources[self.online_selected_source].as_ref())
        } else {
            None
        };

        v_flex()
            .flex_grow()
            .h_full()
            .bg(c.bg)
            // Header
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_4()
                    .py_2()
                    .bg(c.control_bar_bg)
                    .child(layout::txt(tr.online_sources_title, 14.0, c.text_title))
                    .child(
                        h_flex()
                            .gap_1()
                            .child(Button::new("ol_help").label("ℹ").compact().ghost().on_click(
                                cx.listener(|this, _, _w, cx| {
                                    this.online_status = this.tr.online_source_hint.to_string();
                                    cx.notify();
                                }),
                            )),
                    ),
            )
            // Source selector + search bar
            .child(
                h_flex()
                    .w_full()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .child(layout::txt(tr.online_select_source, 11.0, c.text_dim))
                    .child(
                        Button::new("ol_prev_src")
                            .label("◀")
                            .compact()
                            .ghost()
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                if source_count > 0 {
                                    this.online_selected_source =
                                        (this.online_selected_source + source_count - 1)
                                            % source_count;
                                    cx.notify();
                                }
                            })),
                    )
                    .child({
                        let label = current_source
                            .map(|s| s.display_name().to_string())
                            .unwrap_or_else(|| "--".to_string());
                        div()
                            .min_w(px(160.0))
                            .px_2()
                            .h(px(22.0))
                            .items_center()
                            .justify_center()
                            .bg(c.panel)
                            .rounded(px(4.0))
                            .child(layout::txt(&label, 12.0, c.text_title))
                    })
                    .child(
                        Button::new("ol_next_src")
                            .label("▶")
                            .compact()
                            .ghost()
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                if source_count > 0 {
                                    this.online_selected_source =
                                        (this.online_selected_source + 1) % source_count;
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        h_flex()
                            .flex_grow()
                            .h(px(24.0))
                            .bg(c.panel)
                            .rounded(px(4.0))
                            .px_2()
                            .child(Input::new(&self.online_search_input).w_full()),
                    )
                    .child(
                        Button::new("ol_search")
                            .label(tr.lyd_search)
                            .compact()
                            .primary()
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                let query = this.online_search_input.read(cx).value().to_string();
                                if query.trim().is_empty() {
                                    this.online_status =
                                        this.tr.lyd_status_enter_keyword.to_string();
                                    cx.notify();
                                    return;
                                }
                                let idx = this.online_selected_source;
                                // Flip the loading state *before* awaiting — it used
                                // to be set after `search()` returned, so the
                                // "Searching..." placeholder never appeared.
                                this.online_searching = true;
                                this.online_results = Vec::new();
                                cx.notify();
                                let enabled_ids = this.config_cache.source.enabled.clone();
                                let weak = cx.entity().downgrade();
                                cx.spawn(async move |_, cx| {
                                    let sources = crate::source::enabled_sources(&enabled_ids);
                                    if idx >= sources.len() {
                                        let _ = weak.update(cx, |this, cx| {
                                            this.online_searching = false;
                                            cx.notify();
                                        });
                                        return;
                                    }
                                    let src = sources[idx].as_ref();
                                    let result = src.search(&query).await;
                                    match result {
                                        Ok(tracks) => {
                                            let _ = weak.update(cx, |this, cx| {
                                                this.online_results = tracks;
                                                this.online_searching = false;
                                                this.online_status = this
                                                    .tr
                                                    .online_results_count
                                                    .replace("{}", &this.online_results.len().to_string());
                                                cx.notify();
                                            });
                                        }
                                        Err(e) => {
                                            let _ = weak.update(cx, |this, cx| {
                                                this.online_searching = false;
                                                this.online_results = Vec::new();
                                                this.online_status =
                                                    this.tr.online_search_error.replace("{}", &e.to_string());
                                                cx.notify();
                                            });
                                        }
                                    }
                                })
                                .detach();
                            })),
                    ),
            )
            // Status line
            .child(
                h_flex()
                    .w_full()
                    .px_4()
                    .py_0()
                    .child(layout::txt(&self.online_status, 10.0, c.text_dim)),
            )
            // Results list
            .child(
                v_flex()
                    .flex_1()
                    .w_full()
                    .overflow_y_scrollbar()
                    .children(
                        self.online_results
                            .iter()
                            .enumerate()
                            .map(|(i, track)| {
                                let is_even = i % 2 == 0;
                                let bg = if is_even {
                                    c.playlist_item
                                } else {
                                    c.playlist_item_hover
                                };
                                let title = if track.title.is_empty() {
                                    track.id.clone()
                                } else {
                                    track.title.clone()
                                };
                                let artist = if track.artist.is_empty() {
                                    String::new()
                                } else {
                                    track.artist.clone()
                                };
                                let playable = track.stream_url.is_some();
                                let p_play = player.clone();
                                let title_clone = title.clone();
                                let artist_clone = artist.clone();
                                let play_label = if playable {
                                    tr.online_play.to_string()
                                } else {
                                    "--".to_string()
                                };
                                let stream_url = track.stream_url.clone();
                                h_flex()
                                    .w_full()
                                    .min_h(px(28.0))
                                    .px_4()
                                    .gap_2()
                                    .bg(bg)
                                    .hover(|s| s.bg(c.playlist_item_selected))
                                    .items_center()
                                    .cursor(gpui::CursorStyle::PointingHand)
                                    .child(layout::txt(&title_clone, 11.0, c.text))
                                    .child(div().flex_grow())
                                    .child(layout::txt(&artist_clone, 10.0, c.text_dim))
                                    .child(
                                        Button::new(("ol_play", i as u64))
                                            .label(&play_label)
                                            .compact()
                                            .ghost()
                                            .on_click(move |_, _, _| {
                                                if playable {
                                                    if let Some(url) = &stream_url {
                                                        // Opening a remote stream does
                                                        // network I/O — never do it on
                                                        // the UI thread or the window
                                                        // freezes until it times out.
                                                        let p = p_play.clone();
                                                        let url = url.clone();
                                                        crate::runtime().spawn_blocking(move || {
                                                            if let Err(e) = p.play_file(&url) {
                                                                tracing::warn!(
                                                                    "[OnlineSources] 播放失败: {e}"
                                                                );
                                                            }
                                                        });
                                                    }
                                                }
                                            }),
                                    )
                            })
                            .collect::<Vec<_>>(),
                    )
                    .child(
                        if self.online_results.is_empty() && !self.online_searching {
                            v_flex()
                                .flex_grow()
                                .items_center()
                                .justify_center()
                                .px_4()
                                .child(layout::txt(tr.online_no_results, 12.0, c.text_dim))
                                .into_any_element()
                        } else if self.online_searching {
                            v_flex()
                                .flex_grow()
                                .items_center()
                                .justify_center()
                                .child(layout::txt(tr.online_searching, 12.0, c.text_dim))
                                .into_any_element()
                        } else {
                            div().into_any_element()
                        },
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_file_browser(
        &mut self,
        c: &UiColors,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let player = self.player.clone();

        // Check for pending directory navigation (set by click handler)
        if let Ok(mut pending) = FB_PENDING_DIR.lock() {
            if let Some(dir) = pending.take() {
                self.fb_current_dir = dir;
                self.fb_entries = Self::scan_dir(&self.fb_current_dir);
            }
        }

        // Refresh entries if empty
        if self.fb_entries.is_empty() && !self.fb_current_dir.is_empty() {
            self.fb_entries = Self::scan_dir(&self.fb_current_dir);
        }

        let dir_display = self.fb_current_dir.clone();
        let entries = self.fb_entries.clone();
        let entry_count = entries.len();

        v_flex()
            .flex_grow()
            .h_full()
            .bg(c.bg)
            .child(
                // Header bar
                h_flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_4()
                    .py_2()
                    .bg(c.control_bar_bg)
                    .child(layout::txt(self.tr.fb_title, 14.0, c.text_title))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Button::new("fb_up").label("⬆").compact().ghost().on_click(
                                cx.listener(|this, _, _w, _cx| {
                                    if let Some(parent) =
                                        std::path::Path::new(&this.fb_current_dir).parent()
                                    {
                                        this.fb_current_dir = parent.to_string_lossy().to_string();
                                        this.fb_entries = Self::scan_dir(&this.fb_current_dir);
                                    }
                                }),
                            ))
                            .child(
                                Button::new("fb_refresh")
                                    .label("⟳")
                                    .compact()
                                    .ghost()
                                    .on_click(cx.listener(|this, _, _w, _cx| {
                                        this.fb_entries = Self::scan_dir(&this.fb_current_dir);
                                    })),
                            )
                            .child(
                                Button::new("fb_open_folder")
                                    .label(self.tr.menu_open_folder)
                                    .compact()
                                    .ghost()
                                    .on_click(cx.listener(|_this, _, _w, cx| {
                                        run_blocking_dialog(
                                            cx,
                                            || rfd::FileDialog::new().pick_folder(),
                                            |folder, this, _cx| {
                                                if let Some(folder) = folder {
                                                    this.fb_current_dir =
                                                        folder.to_string_lossy().to_string();
                                                    this.fb_entries =
                                                        Self::scan_dir(&this.fb_current_dir);
                                                }
                                            },
                                        );
                                    })),
                            ),
                    ),
            )
            .child(
                // Current path
                h_flex()
                    .w_full()
                    .px_4()
                    .py_1()
                    .bg(c.panel_alt)
                    .child(layout::txt(&dir_display, 11.0, c.text_dim)),
            )
            .child(
                // File count
                h_flex().w_full().px_4().py_1().child(layout::txt(
                    &self
                        .tr
                        .fb_entry_count
                        .replace("{}", &entry_count.to_string()),
                    10.0,
                    c.text_dim,
                )),
            )
            .child(
                // File list
                v_flex().flex_grow().w_full().children({
                    let mut items: Vec<gpui::AnyElement> = Vec::new();
                    for (i, entry) in entries.iter().enumerate() {
                        let is_even = i % 2 == 0;
                        let bg = if is_even {
                            c.playlist_item
                        } else {
                            c.playlist_item_hover
                        };
                        let icon = if entry.is_dir { "📁 " } else { "🎵 " };
                        let name = format!("{}{}", icon, entry.name);
                        let size_str = if entry.is_dir {
                            String::new()
                        } else {
                            format_size(entry.size)
                        };
                        let entry_path = entry.path.clone();
                        let entry_is_dir = entry.is_dir;
                        let p = player.clone();
                        let row_path = entry_path.clone();
                        let row = h_flex()
                            .w_full()
                            .h(px(28.0))
                            .px_4()
                            .gap_2()
                            .bg(bg)
                            .hover(|s| s.bg(c.playlist_item_selected))
                            .items_center()
                            .cursor(gpui::CursorStyle::PointingHand)
                            .child(layout::txt(&name, 12.0, c.text))
                            .child(div().flex_grow())
                            .child(layout::txt(&size_str, 10.0, c.text_dim))
                            .on_mouse_down(gpui::MouseButton::Left, {
                                move |_, _, _| {
                                    if entry_is_dir {
                                        if let Ok(mut pending) = FB_PENDING_DIR.lock() {
                                            *pending = Some(row_path.clone());
                                        }
                                    } else {
                                        let p3 = p.clone();
                                        let path = row_path.clone();
                                        runtime().spawn_blocking(move || {
                                            let _ = p3.play_file(&path);
                                        });
                                    }
                                }
                            });
                        items.push(row.into_any_element());
                    }
                    items
                }),
            )
    }

    fn scan_dir(path: &str) -> Vec<FsEntry> {
        let mut entries = Vec::new();
        if let Ok(dir) = std::fs::read_dir(path) {
            for entry in dir.flatten() {
                let metadata = entry.metadata().ok();
                let file_type = entry.file_type().ok();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = file_type.is_some_and(|ft| ft.is_dir());
                let size = metadata.map_or(0, |m| m.len());
                let full_path = entry.path().to_string_lossy().to_string();
                entries.push(FsEntry {
                    name,
                    path: full_path,
                    is_dir,
                    size,
                });
            }
        }
        entries.sort_by(|a, b| {
            if a.is_dir != b.is_dir {
                b.is_dir.cmp(&a.is_dir)
            } else {
                a.name.to_lowercase().cmp(&b.name.to_lowercase())
            }
        });
        entries
    }

    /// Render the media library panel with category browsing.
    /// Recomputes sidebar/list data only on category/selection change
    /// (equivalent to MFC virtual list: data prepared once, not per-frame).
    pub(super) fn render_media_lib_panel(
        &mut self,
        c: &UiColors,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Lazy-load cache if missing; refresh once per render is cheap because
        // MediaLib::load() is just a serde_json::from_slice of a small file.
        if self.media_lib_cache.is_none() {
            self.media_lib_cache = Some(crate::media::MediaLib::load());
        }

        let cat = self.media_lib_category;
        let sel = self.media_lib_selected.clone();

        // Recompute sidebar + list only when category or selection changes.
        if self.media_lib_cache_key != (cat, sel.clone()) {
            self.media_lib_cache_key = (cat, sel.clone());
            if let Some(lib) = self.media_lib_cache.as_ref() {
                self.media_lib_total_dur = lib.entries.iter().map(|e| e.duration_secs).sum();
                const MAX_ENTRIES: usize = 500;
                let (sidebar, list): (Vec<String>, Vec<ViewEntry>) = match cat {
                    MediaLibCategory::AllTracks => (
                        Vec::new(),
                        lib.entries
                            .iter()
                            .take(MAX_ENTRIES)
                            .map(ViewEntry::from)
                            .collect(),
                    ),
                    MediaLibCategory::Artists => {
                        let artists = lib.artists();
                        let items = sel
                            .as_ref()
                            .map(|n| {
                                lib.by_artist(Some(n))
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (artists, items)
                    }
                    MediaLibCategory::Albums => {
                        let albums = lib.albums();
                        let items = sel
                            .as_ref()
                            .map(|n| {
                                lib.by_album(Some(n))
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (albums, items)
                    }
                    MediaLibCategory::Genres => {
                        let genres = lib.genres();
                        let items = sel
                            .as_ref()
                            .map(|n| {
                                lib.by_genre(n)
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (genres, items)
                    }
                    MediaLibCategory::Years => {
                        let years: Vec<String> =
                            lib.years().iter().map(|y| y.to_string()).collect();
                        let items = sel
                            .as_ref()
                            .and_then(|y_str| y_str.parse::<u32>().ok())
                            .map(|year| {
                                lib.by_year(year)
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (years, items)
                    }
                    MediaLibCategory::FileTypes => {
                        let types = lib.file_types();
                        let items = sel
                            .as_ref()
                            .map(|ext| {
                                lib.by_file_type(ext)
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (types, items)
                    }
                    MediaLibCategory::Bitrates => {
                        let bitrates = lib.bitrates();
                        let items = sel
                            .as_ref()
                            .and_then(|b| b.parse::<u32>().ok())
                            .map(|b| {
                                lib.by_bitrate(b)
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (
                            bitrates
                                .iter()
                                .map(|b| format!("{} kbps", b))
                                .collect::<Vec<_>>(),
                            items,
                        )
                    }
                    MediaLibCategory::Recent => {
                        let recent = lib.recent(50);
                        let items: Vec<String> =
                            recent.iter().map(|e| e.file_path.clone()).collect();
                        (items, Vec::new())
                    }
                    MediaLibCategory::Rating => {
                        let ratings = lib.ratings();
                        let items = sel
                            .as_ref()
                            .and_then(|r| r.parse::<u32>().ok())
                            .map(|r| {
                                lib.by_rating(r)
                                    .iter()
                                    .map(|e| ViewEntry::from(*e))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (
                            ratings
                                .iter()
                                .map(|r| self.tr.ml_stars.replace("{}", &r.to_string()))
                                .collect::<Vec<_>>(),
                            items,
                        )
                    }
                };
                self.media_lib_sidebar_cache = sidebar;
                self.media_lib_list_cache = list;
            }
        }

        // Read stats from cache (cheap: no per-entry iteration on every frame).
        let total_tracks = self
            .media_lib_cache
            .as_ref()
            .map_or(0, |lib| lib.entries.len());
        let secs = self.media_lib_total_dur;
        let total_dur = format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60);

        let sidebar_items = &self.media_lib_sidebar_cache;
        let list_items = &self.media_lib_list_cache;

        let mk_btn = |label: &'static str, id: &'static str, target: MediaLibCategory| {
            let is_active = cat == target;
            let bg = if is_active {
                c.accent
            } else {
                Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: 0.0,
                }
            };
            Button::new(id)
                .label(label)
                .compact()
                .ghost()
                .bg(bg)
                .on_click(cx.listener(move |this, _, _w, _cx| {
                    this.media_lib_category = target;
                    this.media_lib_selected = None;
                }))
        };

        let header_text = self
            .tr
            .ml_header
            .replace("{}", &total_tracks.to_string())
            .replace("{}", &total_dur);
        let show_sidebar = !matches!(cat, MediaLibCategory::AllTracks) && !sidebar_items.is_empty();

        let sidebar_el = if show_sidebar {
            div()
                .w(px(150.0))
                .h_full()
                .bg(c.panel_alt)
                .border_r(px(1.0))
                .border_color(c.border)
                .child(
                    v_flex()
                        .w_full()
                        .h_full()
                        .py_1()
                        .children(sidebar_items.iter().map(|item| {
                            let is_active = sel.as_deref() == Some(item.as_str());
                            let bg = if is_active {
                                c.accent.opacity(0.2)
                            } else {
                                Hsla {
                                    h: 0.0,
                                    s: 0.0,
                                    l: 0.0,
                                    a: 0.0,
                                }
                            };
                            div()
                                .px_3()
                                .py_1()
                                .bg(bg)
                                .text_size(px(11.0))
                                .text_color(if is_active { c.accent } else { c.text })
                                .cursor(gpui::CursorStyle::PointingHand)
                                .hover(|s| s.bg(c.playlist_item_selected))
                                .child(if item.is_empty() {
                                    self.tr.ml_unknown.to_string()
                                } else {
                                    item.clone()
                                })
                                .on_mouse_up(gpui::MouseButton::Left, {
                                    let item2 = item.clone();
                                    cx.listener(move |this, _, _w, _cx| {
                                        this.media_lib_selected = Some(item2.clone());
                                    })
                                })
                        })),
                )
        } else {
            div().w(px(0.0))
        };

        v_flex()
            .flex_grow()
            .h_full()
            .bg(c.bg)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .px_4()
                    .py_2()
                    .bg(c.control_bar_bg)
                    .child(layout::txt(&header_text, 13.0, c.text_title)),
            )
            .child(
                h_flex()
                    .w_full()
                    .px_4()
                    .py_1()
                    .gap_2()
                    .bg(c.panel_alt)
                    .border_b(px(1.0))
                    .border_color(c.border)
                    .items_center()
                    .child(mk_btn(
                        self.tr.ml_cat_all,
                        "ml_cat_all",
                        MediaLibCategory::AllTracks,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_artist,
                        "ml_cat_artist",
                        MediaLibCategory::Artists,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_album,
                        "ml_cat_album",
                        MediaLibCategory::Albums,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_genre,
                        "ml_cat_genre",
                        MediaLibCategory::Genres,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_year,
                        "ml_cat_year",
                        MediaLibCategory::Years,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_ftype,
                        "ml_cat_ftype",
                        MediaLibCategory::FileTypes,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_bitrate,
                        "ml_cat_bitrate",
                        MediaLibCategory::Bitrates,
                    ))
                    .child(mk_btn(
                        self.tr.nav_recent,
                        "ml_cat_recent",
                        MediaLibCategory::Recent,
                    ))
                    .child(mk_btn(
                        self.tr.ml_cat_rating,
                        "ml_cat_rating",
                        MediaLibCategory::Rating,
                    ))
                    .child(div().flex_grow())
                    .child(
                        Button::new("ml_refresh_btn")
                            .label(self.tr.btn_refresh)
                            .compact()
                            .ghost()
                            .on_click(cx.listener(move |_this, _e: &gpui::ClickEvent, _w, cx| {
                                let _weak = cx.entity().downgrade();
                                let (tx, rx) = async_channel::unbounded();
                                runtime().spawn_blocking(move || {
                                    let cfg = crate::config::Config::load();
                                    let mut lib = crate::media::MediaLib::load();
                                    for dir in &cfg.media_lib.media_dirs {
                                        if let Ok(entries) =
                                            crate::media::scan_directory(dir, true, None)
                                        {
                                            for e in entries {
                                                lib.upsert(e);
                                            }
                                        }
                                    }
                                    let _ = lib.save();
                                    tracing::info!("[MediaLib] 扫描完成: {} 首", lib.entries.len());
                                    let _ = tx.send_blocking(lib);
                                });
                                cx.spawn(async move |this, cx| {
                                    let lib = rx.recv().await.ok();
                                    let _ = this.update(cx, |this, cx_| {
                                        if let Some(lib) = lib {
                                            this.media_lib_cache = Some(lib);
                                            // Invalidate cached sidebar/list so they rebuild from new data.
                                            this.media_lib_cache_key =
                                                (MediaLibCategory::AllTracks, None);
                                        }
                                        cx_.notify();
                                    });
                                })
                                .detach();
                            })),
                    ),
            )
            .child(h_flex().flex_grow().w_full().child(sidebar_el).child(
                v_flex().flex_grow().h_full().bg(c.bg).children({
                    // Limit displayed tracks to avoid creating thousands of
                    // GPUI elements when the media library is large.
                    const MAX_DISPLAY: usize = 500;
                    let total = list_items.len();
                    let media_lib_player = self.player.clone();
                    let mut items: Vec<gpui::AnyElement> =
                        Vec::with_capacity(list_items.len().min(MAX_DISPLAY) + 1);
                    items.extend(list_items.iter().take(MAX_DISPLAY).enumerate().map(
                        |(i, item)| {
                            let is_even = i % 2 == 0;
                            let bg = if is_even {
                                c.playlist_item
                            } else {
                                c.playlist_item_hover
                            };
                            let title = item.title.clone();
                            let path = item.file_path.clone();
                            let dur_str =
                                format!("{:02}:{:02}", item.duration / 60, item.duration % 60);
                            let p = media_lib_player.clone();
                            h_flex()
                                .w_full()
                                .h(px(26.0))
                                .px_4()
                                .gap_3()
                                .bg(bg)
                                .hover(|s| s.bg(c.playlist_item_selected))
                                .items_center()
                                .cursor(gpui::CursorStyle::PointingHand)
                                .child(layout::txt(&title, 11.0, c.text))
                                .child(div().flex_grow())
                                .child(layout::txt(&item.artist, 10.0, c.text_dim))
                                .child(layout::txt(&dur_str, 10.0, c.text_dim))
                                .on_mouse_down(gpui::MouseButton::Left, move |_, _, _| {
                                    let p2 = p.clone();
                                    let path2 = path.clone();
                                    runtime().spawn_blocking(move || {
                                        let _ = p2.play_file(&path2);
                                    });
                                })
                                .into_any_element()
                        },
                    ));
                    if total > MAX_DISPLAY {
                        items.push(
                            div()
                                .w_full()
                                .px_4()
                                .py_2()
                                .text_size(px(11.0))
                                .text_color(c.text_dim)
                                .child(
                                    self.tr
                                        .ml_overflow
                                        .replace("{}", &(total - MAX_DISPLAY).to_string())
                                        .replace("{}", &total.to_string()),
                                )
                                .into_any_element(),
                        );
                    }
                    items
                }),
            ))
    }

    /// Render the 10-band equalizer panel.
    pub(super) fn render_equalizer_panel(
        &self,
        c: &UiColors,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        const BAND_LABELS: &[&str] = &[
            "32Hz", "64Hz", "125Hz", "250Hz", "500Hz", "1kHz", "2kHz", "4kHz", "8kHz", "16kHz",
        ];

        let caps = self.player.engine_capabilities();
        if !caps.equalizer {
            return v_flex()
                .flex_1()
                .h_full()
                .bg(c.bg)
                .justify_center()
                .items_center()
                .gap_2()
                .child(layout::txt(self.tr.menu_equalizer, 14.0, c.text_title))
                .child(
                    div().text_size(px(12.0)).text_color(c.text_dim).child(
                        self.tr
                            .eq_unsupported
                            .replacen("{}", self.tr.menu_equalizer, 1)
                            .replacen("{}", self.player.engine_name(), 1),
                    ),
                )
                .into_any_element();
        }

        // Preset definition: display name -> gains
        let presets: Vec<(&'static str, &[f32; 10])> = vec![
            (self.tr.eq_flat, &[0.0_f32; 10]),
            (
                self.tr.eq_pop,
                &[3.0, 2.0, 0.0, -1.0, -2.0, 0.0, 2.0, 3.0, 3.0, 2.0],
            ),
            (
                self.tr.eq_rock,
                &[4.0, 3.0, -1.0, -2.0, 1.0, 3.0, 4.0, 5.0, 5.0, 4.0],
            ),
            (
                self.tr.eq_classical,
                &[3.0, 2.0, 0.0, 0.0, -1.0, -1.0, 0.0, 2.0, 3.0, 4.0],
            ),
            (
                self.tr.eq_jazz,
                &[3.0, 2.0, 0.0, 2.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0],
            ),
            (
                self.tr.eq_electronic,
                &[4.0, 3.0, 1.0, 0.0, -2.0, 0.0, 2.0, 4.0, 5.0, 4.0],
            ),
            (
                self.tr.eq_bass_boost,
                &[6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ),
            (
                self.tr.eq_vocal_boost,
                &[-2.0, -1.0, 0.0, 0.0, 3.0, 4.0, 3.0, 1.0, -1.0, -2.0],
            ),
        ];

        // Header with enable toggle
        let enabled = self.eq_enabled;
        let preset_name = self.eq_preset_name.clone();

        let header = h_flex()
            .w_full()
            .px_4()
            .py_2()
            .bg(c.control_bar_bg)
            .items_center()
            .gap_4()
            .child(layout::txt(self.tr.menu_equalizer, 14.0, c.text_title))
            .child(
                Button::new("eq_enable")
                    .label(if enabled {
                        self.tr.eq_enabled
                    } else {
                        self.tr.eq_disabled
                    })
                    .compact()
                    .bg(if enabled {
                        c.accent
                    } else {
                        Hsla {
                            h: 0.0,
                            s: 0.0,
                            l: 0.0,
                            a: 0.0,
                        }
                    })
                    .ghost()
                    .on_click(cx.listener(move |this, _, _w, _cx| {
                        this.eq_enabled = !this.eq_enabled;
                        this.player.eq_enable(this.eq_enabled);
                        if this.eq_enabled {
                            for (i, slider) in this.eq_sliders.iter().enumerate() {
                                if let SliderValue::Single(v) = slider.read(_cx).value() {
                                    let _ = this.player.eq_set(i, v as i32);
                                }
                            }
                        } else {
                            for i in 0..10 {
                                let _ = this.player.eq_set(i, 0);
                            }
                        }
                        // Persist to config
                        let mut cfg = Config::load();
                        cfg.eq.enabled = this.eq_enabled;
                        if this.eq_enabled {
                            for (i, slider) in this.eq_sliders.iter().enumerate() {
                                if let SliderValue::Single(v) = slider.read(_cx).value() {
                                    cfg.eq.gains[i] = v as i32;
                                }
                            }
                        }
                        let _ = cfg.save();
                        tracing::info!("[EQ] enabled={} (persisted)", this.eq_enabled);
                    })),
            )
            .child(div().flex_grow())
            .child(layout::txt(
                &self.tr.eq_preset_label.replace("{}", &preset_name),
                11.0,
                c.text_dim,
            ))
            .child(
                Button::new("eq_save_preset")
                    .label(self.tr.btn_save)
                    .compact()
                    .ghost()
                    .on_click(cx.listener(move |this, _, _w, _cx| {
                        let gains: Vec<String> = this
                            .eq_sliders
                            .iter()
                            .map(|s| format!("{:.1}", s.read(_cx).value()))
                            .collect();
                        this.eq_preset_name = i18n::global_tr().eq_custom.to_string();
                        tracing::info!("[EQ] 保存自定义预设: gains={:?}", gains);
                    })),
            );

        // Preset list (scrollable)
        let preset_buttons: Vec<String> = presets.iter().map(|(n, _)| n.to_string()).collect();
        let presets_el = h_flex()
            .w_full()
            .px_4()
            .py_2()
            .bg(c.panel_alt)
            .border_b(px(1.0))
            .border_color(c.border)
            .items_center()
            .gap_2()
            .children(preset_buttons.iter().enumerate().map(|(pi, name)| {
                let is_active = preset_name == *name;
                let n = name.clone();
                let presets = presets.clone();
                Button::new(("eq_preset", pi as u64))
                    .label(n.clone())
                    .compact()
                    .bg(if is_active {
                        c.accent
                    } else {
                        Hsla {
                            h: 0.0,
                            s: 0.0,
                            l: 0.0,
                            a: 0.0,
                        }
                    })
                    .ghost()
                    .on_click(cx.listener(move |this, _, _w, _cx| {
                        this.eq_preset_name = n.clone();
                        if let Some((_, gains)) = presets.iter().find(|(pn, _)| *pn == n.as_str()) {
                            for (i, g) in gains.iter().enumerate() {
                                if let Some(slider) = this.eq_sliders.get(i) {
                                    slider.update(_cx, |s, cx2| {
                                        s.set_value(SliderValue::Single(*g), _w, cx2);
                                    });
                                }
                                if this.eq_enabled {
                                    let _ = this.player.eq_set(i, *g as i32);
                                }
                            }
                            // Persist preset gains
                            let mut cfg = Config::load();
                            cfg.eq.preset = n.clone();
                            for (i, g) in gains.iter().enumerate() {
                                cfg.eq.gains[i] = *g as i32;
                            }
                            let _ = cfg.save();
                        }
                    }))
            }));

        // EQ band sliders
        let sliders_row = h_flex()
            .flex_1()
            .w_full()
            .px_4()
            .py_4()
            .gap_3()
            .items_end()
            .children(self.eq_sliders.iter().enumerate().map(|(i, slider)| {
                let label = BAND_LABELS[i.min(BAND_LABELS.len() - 1)];
                let val = match slider.read(cx).value() {
                    SliderValue::Single(v) => v,
                    _ => 0.0,
                };
                div()
                    .w(px(56.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    // Value display (show actual gain value)
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c.text)
                            .child(format!("{:.0}", val)),
                    )
                    // Vertical slider
                    .child(
                        div()
                            .w(px(24.0))
                            .h(px(150.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(Slider::new(slider).vertical()),
                    )
                    // Frequency label
                    .child(div().text_size(px(10.0)).text_color(c.text).child(label))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .child("-12".to_string()),
                    )
            }));

        v_flex()
            .flex_1()
            .h_full()
            .bg(c.bg)
            .child(header)
            .child(presets_el)
            // EQ curve visualization
            .child(
                div()
                    .w_full()
                    .h(px(80.0))
                    .px_4()
                    .py_2()
                    .bg(c.panel_alt)
                    .child(
                        v_flex()
                            .w_full()
                            .h_full()
                            // Center line (0 dB reference)
                            .child(div().w_full().h(px(1.0)).bg(c.border))
                            // Bar area with positioning relative to center
                            .child(
                                h_flex()
                                    .w_full()
                                    .flex_grow()
                                    .items_center()
                                    .gap_1()
                                    .children(self.eq_sliders.iter().map(|slider| {
                                        let val = match slider.read(cx).value() {
                                            SliderValue::Single(v) => v,
                                            _ => 0.0,
                                        };
                                        let bar_h = ((val.abs()) / 12.0 * 30.0).clamp(1.0, 30.0);
                                        let is_positive = val >= 0.0;
                                        let bar_color = if is_positive {
                                            c.accent
                                        } else {
                                            Hsla {
                                                h: 0.0,
                                                s: 0.8,
                                                l: 0.5,
                                                a: 1.0,
                                            }
                                        };
                                        div()
                                            .flex_grow()
                                            .h_full()
                                            .flex_col()
                                            .justify_center()
                                            .items_center()
                                            .child(
                                                div()
                                                    .w(px(16.0))
                                                    .h(px(bar_h))
                                                    .bg(bar_color)
                                                    .rounded(px(2.0))
                                                    .mt(if is_positive {
                                                        px(0.0)
                                                    } else {
                                                        px(bar_h)
                                                    })
                                                    .mb(if is_positive {
                                                        px(bar_h)
                                                    } else {
                                                        px(0.0)
                                                    }),
                                            )
                                    })),
                            ),
                    ),
            )
            .child(sliders_row)
            .into_any_element()
    }
}

