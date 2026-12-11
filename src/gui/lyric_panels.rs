//! 歌词编辑 / 歌词下载面板渲染（从 gui/mod.rs 拆出，降低单文件体积）。
//!
//! 面板只负责 UI 组装；歌词数据读写仍走 MusicPlayer / Player。

use super::*;

impl MusicPlayer {
    /// Render the lyric editor panel.
    pub(super) fn render_lyric_editor_panel(
        &self,
        c: &UiColors,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.editor_state;
        let row_count = state.rows.len();
        let dirty_marker = if state.dirty { " *" } else { "" };

        let mut children: Vec<gpui::AnyElement> = Vec::new();

        // === Toolbar ===
        let save_label = format!("💾 {}{}", self.tr.lyr_ed_save, dirty_marker);
        let toolbar = h_flex()
            .w_full()
            .px_3()
            .py_2()
            .gap_2()
            .bg(c.control_bar_bg)
            .items_center()
            .child(
                Button::new("lyr_save")
                    .label(&save_label)
                    .compact()
                    .primary()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        if let Err(e) = this.editor_state.save() {
                            tracing::warn!("[LyricEditor] 保存失败: {}", e);
                        }
                    })),
            )
            .child(
                Button::new("lyr_save_as")
                    .label(self.tr.lyr_ed_save_as)
                    .compact()
                    .on_click(cx.listener(|_this, _, _window, cx| {
                        run_blocking_dialog(
                            cx,
                            || {
                                rfd::FileDialog::new()
                                    .set_file_name("lyric.lrc")
                                    .add_filter("LRC", &["lrc"])
                                    .save_file()
                            },
                            |path, this, cx| {
                                if let Some(path) = path {
                                    let p = path.to_string_lossy().to_string();
                                    if let Err(e) = this.editor_state.save_as(&p) {
                                        tracing::warn!("[LyricEditor] 另存为失败: {}", e);
                                    }
                                }
                                cx.notify();
                            },
                        );
                    })),
            )
            .child(
                Button::new("lyr_open")
                    .label(self.tr.lyr_ed_open)
                    .compact()
                    .on_click(cx.listener(|_this, _, _window, cx| {
                        run_blocking_dialog(
                            cx,
                            || {
                                rfd::FileDialog::new()
                                    .add_filter("LRC", &["lrc"])
                                    .pick_file()
                            },
                            |path, this, cx| {
                                if let Some(path) = path {
                                    let p = path.to_string_lossy().to_string();
                                    if let Err(e) = this.editor_state.load_from_file(&p) {
                                        tracing::warn!("[LyricEditor] 打开失败: {}", e);
                                    }
                                }
                                cx.notify();
                            },
                        );
                    })),
            )
            .child(div().w(px(1.0)).h(px(16.0)).bg(c.divider))
            .child(
                Button::new("lyr_add")
                    .label(self.tr.lyr_ed_insert)
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        let at = this
                            .editor_state
                            .selected_row
                            .unwrap_or(this.editor_state.rows.len().saturating_sub(1));
                        this.editor_state.insert_row(at);
                    })),
            )
            .child(
                Button::new("lyr_delete")
                    .label(self.tr.lyr_ed_delete)
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        if let Some(idx) = this.editor_state.selected_row {
                            this.editor_state.delete_row(idx);
                        }
                    })),
            )
            .child(div().w(px(1.0)).h(px(16.0)).bg(c.divider))
            .child(
                Button::new("lyr_back_500")
                    .label("-500ms")
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        if let Some(idx) = this.editor_state.selected_row {
                            this.editor_state.adjust_timing(idx, -500);
                        }
                    })),
            )
            .child(
                Button::new("lyr_back_100")
                    .label("-100ms")
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        if let Some(idx) = this.editor_state.selected_row {
                            this.editor_state.adjust_timing(idx, -100);
                        }
                    })),
            )
            .child(
                Button::new("lyr_fwd_100")
                    .label("+100ms")
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        if let Some(idx) = this.editor_state.selected_row {
                            this.editor_state.adjust_timing(idx, 100);
                        }
                    })),
            )
            .child(
                Button::new("lyr_fwd_500")
                    .label("+500ms")
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        if let Some(idx) = this.editor_state.selected_row {
                            this.editor_state.adjust_timing(idx, 500);
                        }
                    })),
            )
            .child(div().w(px(1.0)).h(px(16.0)).bg(c.divider))
            .child(
                Button::new("lyr_shift_all")
                    .label(self.tr.lyr_ed_shift_all)
                    .compact()
                    .on_click(cx.listener(|this, _, _window, _cx| {
                        this.editor_state.shift_all_timing(100);
                    })),
            )
            .child(div().flex_grow())
            .child(
                div().text_size(px(10.0)).text_color(c.text_dim).child(
                    self.tr
                        .lyr_ed_row_count
                        .replacen("{}", &row_count.to_string(), 1)
                        .replacen("{}", dirty_marker, 1),
                ),
            )
            .into_any_element();
        children.push(toolbar);

        // === File path display ===
        if !state.file_path.is_empty() {
            children.push(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_1()
                    .bg(c.panel_alt)
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .flex_grow()
                            .child(state.file_path.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(9.0))
                            .text_color(if state.dirty { c.accent } else { c.text_dim })
                            .child(if state.dirty {
                                format!("● {}", self.tr.lyr_ed_unsaved)
                            } else {
                                format!("✓ {}", self.tr.lyr_ed_saved)
                            }),
                    )
                    .into_any_element(),
            );
        }

        // === Lyrics list ===
        if state.rows.is_empty() {
            children.push(
                v_flex()
                    .flex_grow()
                    .size_full()
                    .justify_center()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(c.text_dim)
                            .child(self.tr.lyr_ed_empty),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c.text_dim)
                            .child(self.tr.lyr_ed_hint),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .child(self.tr.lyr_ed_tip),
                    )
                    .into_any_element(),
            );
        } else {
            let mut list = v_flex().w_full().flex_grow();

            for (i, row) in state.rows.iter().enumerate() {
                let is_selected = state.selected_row == Some(i);
                let bg = if is_selected {
                    c.playlist_item_selected
                } else if i % 2 == 0 {
                    c.panel
                } else {
                    c.panel_alt
                };

                let _row_id = format!("lyr_row_{}", i);
                list = list.child(
                    h_flex()
                        .id(("lyr_row", i as u64))
                        .w_full()
                        .px_2()
                        .py_1()
                        .gap_2()
                        .bg(bg)
                        .items_center()
                        .hover(|s| s.bg(c.playlist_item_selected.opacity(0.5)))
                        .cursor(gpui::CursorStyle::PointingHand)
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(move |this: &mut MusicPlayer, _, _, _| {
                                this.editor_state.selected_row = Some(i);
                            }),
                        )
                        .child(
                            div()
                                .w(px(28.0))
                                .text_size(px(9.0))
                                .text_color(if is_selected { c.text } else { c.text_dim })
                                .text_right()
                                .child(format!("{:03}", i + 1)),
                        )
                        .child(
                            div()
                                .w(px(78.0))
                                .text_size(px(11.0))
                                .text_color(if is_selected { c.accent } else { c.text_dim })
                                .font_family("monospace".to_string())
                                .child(row.timestamp.clone()),
                        )
                        .child(div().w(px(1.0)).h(px(16.0)).bg(c.divider))
                        .child(
                            div()
                                .flex_grow()
                                .text_size(px(12.0))
                                .text_color(c.text)
                                .child(if row.text.is_empty() {
                                    self.tr.lyr_ed_empty_line.to_string()
                                } else {
                                    row.text.clone()
                                }),
                        )
                        .child(if is_selected {
                            div()
                                .w(px(16.0))
                                .text_size(px(10.0))
                                .text_color(c.accent)
                                .child("◉")
                        } else {
                            div()
                        }),
                );
            }

            children.push(list.into_any_element());
        }

        // === Status bar ===
        let selection_info = match state.selected_row {
            Some(idx) => self
                .tr
                .lyr_ed_selected
                .replace("{}", &format!("{:03}", idx + 1)),
            None => self.tr.lyr_ed_none.to_string(),
        };
        children.push(
            h_flex()
                .w_full()
                .px_3()
                .py_1()
                .bg(c.control_bar_bg)
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c.text_dim)
                        .child(selection_info),
                )
                .child(div().flex_grow())
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c.text_dim)
                        .child(self.tr.lyr_ed_help),
                )
                .into_any_element(),
        );

        v_flex().size_full().flex_grow().bg(c.bg).children(children)
    }

    /// Render the lyric download panel with full event handling.
    pub(super) fn render_lyric_download_panel(
        &self,
        c: &UiColors,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = &self.download_state;
        let tr = self.tr;
        let mut children: Vec<gpui::AnyElement> = Vec::new();

        // === Header ===
        children.push(
            div()
                .w_full()
                .px_3()
                .py_2()
                .bg(c.control_bar_bg)
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(c.text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.lyd_title.to_string()),
                )
                .into_any_element(),
        );

        // === Search bar ===
        let searching = state.searching;
        let source_netease = state.source == "netease";
        let keyword = state.keyword.clone();

        // Note: pending_download_tx is initialized per-search inside the click handler

        children.push(
            h_flex()
                .w_full()
                .px_3()
                .py_2()
                .gap_2()
                .bg(c.panel)
                .items_center()
                .child(
                    // Source selector
                    h_flex()
                        .gap_1()
                        .child({
                            let n = tr.lyd_source_netease;
                            Button::new("src_netease")
                                .label(if source_netease { "● " } else { "○ " }.to_string() + n)
                                .compact()
                                .ghost()
                                .bg(if source_netease {
                                    c.accent
                                } else {
                                    Hsla {
                                        h: 0.0,
                                        s: 0.0,
                                        l: 0.0,
                                        a: 0.0,
                                    }
                                })
                                .on_click(cx.listener(move |this, _, _window, _cx| {
                                    this.download_state.source = "netease".to_string();
                                }))
                        })
                        .child({
                            let q = tr.lyd_source_qqmusic;
                            Button::new("src_qqmusic")
                                .label(if !source_netease { "● " } else { "○ " }.to_string() + q)
                                .compact()
                                .ghost()
                                .bg(if !source_netease {
                                    c.accent
                                } else {
                                    Hsla {
                                        h: 0.0,
                                        s: 0.0,
                                        l: 0.0,
                                        a: 0.0,
                                    }
                                })
                                .on_click(cx.listener(move |this, _, _window, _cx| {
                                    this.download_state.source = "qqmusic".to_string();
                                }))
                        }),
                )
                .child(
                    // Keyword display (shows current search term)
                    div()
                        .flex_grow()
                        .text_size(px(11.0))
                        .text_color(if keyword.is_empty() {
                            c.text_dim
                        } else {
                            c.text
                        })
                        .child(if keyword.is_empty() {
                            tr.lyd_keyword_hint.to_string()
                        } else {
                            keyword
                        }),
                )
                .child(
                    Button::new("lyd_search")
                        .label(if searching {
                            tr.lyd_searching
                        } else {
                            tr.lyd_search
                        })
                        .compact()
                        .bg(if searching {
                            c.progress_track
                        } else {
                            c.accent
                        })
                        .on_click(cx.listener(move |this, _, _window, _cx| {
                            if this.download_state.keyword.trim().is_empty() {
                                this.download_state.status =
                                    this.tr.lyd_status_enter_keyword.to_string();
                                return;
                            }
                            if this.download_state.searching {
                                return;
                            }
                            this.download_state.searching = true;
                            this.download_state.status = this.tr.lyd_status_searching.to_string();
                            this.download_state.results.clear();
                            this.download_state.selected_index = None;

                            let keyword = this.download_state.keyword.clone();
                            let source = this.download_state.source.clone();

                            // Create channel for this search
                            let (tx, rx) = std::sync::mpsc::channel();
                            this.pending_download_rx = Some(rx);
                            this.pending_download_tx = Some(tx.clone());

                            let display_kw = keyword.clone();
                            let is_qq = source == "qqmusic";

                            // Spawn background async task to perform search
                            runtime().spawn(async move {
                                let result = lyric_download::search_lyrics(&source, &keyword).await;
                                let _ =
                                    tx.send(lyric_download::DownloadEvent::SearchComplete(result));
                            });

                            tracing::info!(
                                "[LyricDownload] 开始搜索: '{}' 来自 {}",
                                display_kw,
                                if is_qq { "QQ音乐" } else { "网易云" }
                            );
                        })),
                )
                .into_any_element(),
        );

        // === Options bar ===
        let include_translation = state.include_translation;
        let save_to_song_dir = state.save_to_song_dir;
        children.push(
            h_flex()
                .w_full()
                .px_3()
                .py_1()
                .gap_3()
                .bg(c.panel_alt)
                .items_center()
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(c.text_dim)
                        .child(tr.lyd_options.to_string()),
                )
                .child(
                    Button::new("lyd_translate")
                        .label(if include_translation {
                            "✓ ".to_string() + tr.lyd_include_translation
                        } else {
                            tr.lyd_include_translation.to_string()
                        })
                        .compact()
                        .bg(if !include_translation {
                            Hsla {
                                h: 0.0,
                                s: 0.0,
                                l: 0.0,
                                a: 0.0,
                            }
                        } else {
                            c.accent
                        })
                        .ghost()
                        .on_click(cx.listener(move |this, _, _window, _cx| {
                            this.download_state.include_translation =
                                !this.download_state.include_translation;
                        })),
                )
                .child(
                    Button::new("lyd_save_loc")
                        .label(if save_to_song_dir {
                            tr.lyd_save_to_song_dir
                        } else {
                            tr.lyd_save_to_lyrics_dir
                        })
                        .compact()
                        .bg(if !save_to_song_dir {
                            Hsla {
                                h: 0.0,
                                s: 0.0,
                                l: 0.0,
                                a: 0.0,
                            }
                        } else {
                            c.accent
                        })
                        .ghost()
                        .on_click(cx.listener(move |this, _, _window, _cx| {
                            this.download_state.save_to_song_dir =
                                !this.download_state.save_to_song_dir;
                            tracing::info!(
                                "[LyricDownload] 保存位置: {}",
                                if this.download_state.save_to_song_dir {
                                    "歌曲目录"
                                } else {
                                    "歌词目录"
                                }
                            );
                        })),
                )
                .child(div().flex_grow())
                .child(div().text_size(px(9.0)).text_color(c.text_dim).child(
                    tr.lyd_source_label.replace(
                        "{}",
                        if source_netease {
                            tr.lyd_source_netease
                        } else {
                            tr.lyd_source_qqmusic
                        },
                    ),
                ))
                .into_any_element(),
        );

        // === Status bar (status message) ===
        if !state.status.is_empty() {
            children.push(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_1()
                    .bg(c.panel_alt)
                    .items_center()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c.accent)
                            .child(state.status.clone()),
                    )
                    .into_any_element(),
            );
        }

        // === Results area ===
        if state.results.is_empty() && !state.searching {
            children.push(
                v_flex()
                    .flex_grow()
                    .size_full()
                    .px_4()
                    .py_8()
                    .justify_center()
                    .items_center()
                    .gap_3()
                    .bg(c.bg)
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(c.text_dim)
                            .child(tr.lyd_empty_title),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c.text_dim)
                            .child(tr.lyd_empty_hint),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .child(tr.lyd_empty_sources),
                    )
                    .into_any_element(),
            );
        } else if state.searching {
            children.push(
                v_flex()
                    .flex_grow()
                    .size_full()
                    .px_4()
                    .py_8()
                    .justify_center()
                    .items_center()
                    .gap_2()
                    .bg(c.bg)
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(c.accent)
                            .child(tr.lyd_searching),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c.text_dim)
                            .child(tr.lyd_searching_desc),
                    )
                    .into_any_element(),
            );
        } else {
            // Results list
            let result_count = state.results.len();
            let downloading = state.downloading;
            let source = state.source.clone();
            let include_translation = state.include_translation;

            let mut list = v_flex().w_full().flex_grow();

            for (i, result) in state.results.iter().enumerate() {
                let is_selected = state.selected_index == Some(i);
                let bg = if is_selected {
                    c.playlist_item_selected
                } else if i % 2 == 0 {
                    c.panel
                } else {
                    c.panel_alt
                };

                let info_line = if !result.artist.is_empty() && !result.album.is_empty() {
                    format!("{} - {}", result.artist, result.album)
                } else if !result.artist.is_empty() {
                    result.artist.clone()
                } else if !result.album.is_empty() {
                    result.album.clone()
                } else {
                    tr.pq_unknown.to_string()
                };

                let title = result.title.clone();
                let song_id = result.id.clone();
                let src = source.clone();
                let inc_trans = include_translation;

                // Pre-clone for the download closure to avoid borrow issues
                let dl_title = title.clone();
                let dl_song_id = song_id.clone();
                let dl_src = src.clone();

                list = list.child(
                    h_flex()
                        .id(("lyr_dld_result", i as u64))
                        .w_full()
                        .px_3()
                        .py_2()
                        .gap_2()
                        .bg(bg)
                        .items_center()
                        .hover(|s| s.bg(c.playlist_item_selected.opacity(0.5)))
                        .cursor(CursorStyle::PointingHand)
                        .on_click(cx.listener(move |this, _, _window, _cx| {
                            this.download_state.selected_index = Some(i);
                            tracing::info!("[LyricDownload] 选中结果 #{}", i);
                        }))
                        .child(
                            // Index indicator
                            div()
                                .w(px(24.0))
                                .text_size(px(9.0))
                                .text_color(if is_selected { c.text } else { c.text_dim })
                                .text_right()
                                .child(format!("{:02}", i + 1)),
                        )
                        .child(
                            // Cover placeholder
                            div()
                                .w(px(32.0))
                                .h(px(32.0))
                                .rounded(px(4.0))
                                .bg(c.panel_alt)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(div().text_size(px(14.0)).text_color(c.text_dim).child("♪")),
                        )
                        .child({
                            div()
                                .flex_grow()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c.text)
                                        .child(title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(c.text_dim)
                                        .mt(px(1.0))
                                        .child(info_line),
                                )
                        })
                        .child(
                            // Download button
                            Button::new(("lyd_dld_btn", i as u64))
                                .label(if downloading && is_selected {
                                    tr.lyd_btn_downloading
                                } else {
                                    tr.lyd_btn_download
                                })
                                .compact()
                                .bg(if downloading {
                                    c.progress_track
                                } else {
                                    Hsla {
                                        h: 0.0,
                                        s: 0.0,
                                        l: 0.0,
                                        a: 0.0,
                                    }
                                })
                                .ghost()
                                .on_click(cx.listener(move |this, _, _window, _cx| {
                                    if this.download_state.downloading {
                                        return;
                                    }
                                    this.download_state.downloading = true;
                                    this.download_state.selected_index = Some(i);

                                    let display_title = dl_title.clone();
                                    let song_id_val = dl_song_id.clone();
                                    this.download_state.status = this
                                        .tr
                                        .lyd_status_downloading_track
                                        .replace("{}", &display_title);

                                    let source = dl_src.clone();
                                    let include_translation = inc_trans;
                                    let song_id = song_id_val.clone();
                                    let (tx, rx) = std::sync::mpsc::channel();
                                    this.pending_download_rx = Some(rx);
                                    this.pending_download_tx = Some(tx.clone());

                                    runtime().spawn(async move {
                                        let result = lyric_download::download_lyric(
                                            &source,
                                            &song_id,
                                            include_translation,
                                        )
                                        .await;
                                        let _ = tx.send(
                                            lyric_download::DownloadEvent::DownloadComplete {
                                                song_id,
                                                result,
                                            },
                                        );
                                    });

                                    tracing::info!(
                                        "[Lyric下载] 开始下载: {} (ID: {})",
                                        display_title,
                                        song_id_val
                                    );
                                })),
                        ),
                );
            }

            // Progress bar for batch download
            if state.total_tracks > 0 {
                let pct = (state.progress * 100.0) as u32;
                let progress_current = (state.progress * state.total_tracks as f32) as usize;
                list = list.child(
                    h_flex()
                        .w_full()
                        .px_3()
                        .py_1()
                        .bg(c.control_bar_bg)
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(80.0))
                                .text_size(px(9.0))
                                .text_color(c.text_dim)
                                .child(format!("{}/{}", progress_current, state.total_tracks)),
                        )
                        .child(
                            div()
                                .flex_grow()
                                .h(px(4.0))
                                .bg(c.progress_track)
                                .rounded(px(2.0))
                                .child(
                                    div()
                                        .h_full()
                                        .w(DefiniteLength::Fraction(state.progress.clamp(0.0, 1.0)))
                                        .bg(c.accent)
                                        .rounded(px(2.0)),
                                ),
                        )
                        .child(
                            div()
                                .w(px(36.0))
                                .text_size(px(9.0))
                                .text_color(c.text_dim)
                                .child(format!("{}%", pct)),
                        ),
                );
            }

            children.push(list.into_any_element());

            // Add a label with result count
            children.push(
                h_flex()
                    .w_full()
                    .px_3()
                    .py_1()
                    .bg(c.panel_alt)
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(9.0))
                            .text_color(c.text_dim)
                            .child(tr.lyd_status_found.replace("{}", &result_count.to_string())),
                    )
                    .child(div().flex_grow())
                    .child(
                        div()
                            .text_size(px(9.0))
                            .text_color(c.text_dim)
                            .child(tr.lyd_click_hint),
                    )
                    .into_any_element(),
            );
        }

        // === Bottom status bar ===
        let status_text = if state.results.is_empty() {
            if state.searching {
                tr.lyd_searching.to_string()
            } else {
                tr.lyd_status_ready.to_string()
            }
        } else {
            tr.lyd_results_count
                .replace("{}", &state.results.len().to_string())
        };

        children.push(
            h_flex()
                .w_full()
                .px_3()
                .py_1()
                .bg(c.control_bar_bg)
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(c.text_dim)
                        .child(status_text),
                )
                .child(div().flex_grow())
                .child({
                    let path_text = if self.current_track_path_for_download.is_empty() {
                        tr.lyd_save_path_hint.to_string()
                    } else {
                        let path_display = self.current_track_path_for_download.clone();
                        let display = if path_display.len() > 60 {
                            format!("...{}", &path_display[path_display.len() - 57..])
                        } else {
                            path_display
                        };
                        tr.lyd_save_to_path.replace("{}", &display)
                    };
                    div()
                        .text_size(px(9.0))
                        .text_color(c.text_dim)
                        .child(path_text)
                })
                .into_any_element(),
        );

        v_flex().size_full().flex_grow().bg(c.bg).children(children)
    }
}

