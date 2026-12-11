//! 歌词菜单：显示/隐藏、重载、复制、编辑、下载、偏移、保存、内嵌。

use super::*;

impl MusicPlayer {
    /// Lyric menu: show/hide, reload, copy, edit, download, offset, save, embed.
    pub(super) fn render_menu_lyric(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
        let s_lyric_label = tr.menu_lyric;
        let s_reload_lyric = tr.menu_reload_lyric;
        let s_copy_line = tr.menu_copy_current_line;
        let s_copy_all = tr.menu_copy_all_lyric;
        let s_edit_lyric = tr.menu_edit_lyric;
        let s_download_lyric = tr.menu_download_lyric;
        let s_batch_download = tr.menu_batch_download_lyric;
        let s_show_trans = tr.menu_show_translation;
        let s_show_desktop = tr.menu_show_desktop_lyric;
        let s_desktop_lock = tr.menu_desktop_lock;
        let s_lyric_adv = tr.menu_lyric_advance;
        let s_lyric_ret = tr.menu_lyric_retreat;
        let s_save_lyric = tr.menu_save_lyric_edit;
        let s_assoc_lyric = tr.menu_associate_lyric;
        let s_embed_lyric = tr.menu_embed_lyric;
        let lyric_visible_now = self.lyric_visible;
        let s_hide_show = if lyric_visible_now {
            tr.menu_hide_lyric.to_string()
        } else {
            tr.menu_show_lyric.to_string()
        };
        let weak = weak.clone();
        let player = self.player.clone();
        layout::menu_dropdown(s_lyric_label, IconName::BookOpen, {
            let weak = weak.clone();
            let player = player.clone();
            move |menu, _, _| {
                let _p1 = player.clone();
                let _p2 = player.clone();
                let p3 = player.clone();
                menu.item(PopupMenuItem::new(s_hide_show.to_string()).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| {
                            this.lyric_visible = !this.lyric_visible;
                            cx.notify();
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_reload_lyric).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| {
                            if let Some(track) = this.player.playlist().current_track() {
                                this.load_lyrics_for_track(&track.file_path);
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_copy_line).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, _cx| {
                            if let Some(lyrics) = &this.lyric_state.lyrics {
                                if let Some(idx) = this.lyric_state.current_index {
                                    if let Some(line) = lyrics.lines.get(idx) {
                                        copy_text_to_clipboard(&lyrics.display_text(line));
                                        tracing::info!("[Lyric] Copied current line");
                                    }
                                }
                            }
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_copy_all).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, _cx| {
                            if let Some(lyrics) = &this.lyric_state.lyrics {
                                let all: Vec<String> = lyrics
                                    .lines
                                    .iter()
                                    .map(|l| lyrics.display_text(l))
                                    .collect();
                                copy_text_to_clipboard(&all.join("\n"));
                                tracing::info!("[Lyric] Copied all lyrics");
                            }
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_edit_lyric).on_click(move |_, _, _| {
                    // Open lyric editor - would launch external editor or embedded editor
                    if let Some(track) = p3.playlist().current_track() {
                        let path = std::path::Path::new(&track.file_path);
                        if let Some(parent) = path.parent() {
                            let stem = path
                                .file_stem()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let lrc_path = parent.join(format!("{}.lrc", stem));
                            let path_str = lrc_path.to_string_lossy().to_string();
                            tracing::info!("Opening lyric editor for: {}", path_str);
                            // Would open editor window here
                            #[cfg(windows)]
                            {
                                let _ =
                                    std::process::Command::new("notepad").arg(&path_str).spawn();
                            }
                            #[cfg(not(windows))]
                            {
                                let _ = std::process::Command::new("xdg-open")
                                    .arg(&path_str)
                                    .spawn();
                            }
                        }
                    }
                }))
                .item(PopupMenuItem::new(s_download_lyric).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        let _ = weak.update(cx, |this, _cx| {
                            if let Some(track) = this.player.playlist().current_track() {
                                if !track.title.is_empty() || !track.artist.is_empty() {
                                    this.download_state.auto_fill(&track.title, &track.artist);
                                }
                            }
                            ACTIVE_PANEL.store(6, Ordering::Relaxed);
                            _cx.notify();
                        });
                    }
                }))
                .item(PopupMenuItem::new(s_batch_download).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        let _ = weak.update(cx, |this, _cx| {
                            let tracks = this.player.playlist().tracks().to_vec();
                            let total = tracks.len();
                            if total == 0 {
                                return;
                            }
                            this.download_state.total_tracks = total;
                            this.download_state.progress = 0.0;
                            this.download_state.status = this
                                .tr
                                .lyd_batch_progress
                                .replacen("{}", "0", 1)
                                .replacen("{}", &total.to_string(), 1);
                            let source = this.download_state.source.clone();
                            let include_trans = this.download_state.include_translation;
                            let _save_to_song = this.download_state.save_to_song_dir;
                            let (tx, rx) = std::sync::mpsc::channel();
                            this.pending_download_rx = Some(rx);
                            this.pending_download_tx = Some(tx.clone());
                            runtime().spawn(async move {
                                for (i, track) in tracks.iter().enumerate() {
                                    let keyword =
                                        if !track.artist.is_empty() && !track.title.is_empty() {
                                            format!("{} {}", track.artist, track.title)
                                        } else {
                                            std::path::Path::new(&track.file_path)
                                                .file_stem()
                                                .and_then(|s| s.to_str())
                                                .unwrap_or("")
                                                .to_string()
                                        };
                                    if keyword.is_empty() {
                                        continue;
                                    }
                                    if let Ok(results) =
                                        lyric_download::search_lyrics(&source, &keyword).await
                                    {
                                        if let Some(best) = results.first() {
                                            match lyric_download::download_lyric(
                                                &source,
                                                &best.id,
                                                include_trans,
                                            )
                                            .await
                                            {
                                                Ok(lrc_text) => {
                                                    // Compute save path for this track
                                                    let track_path =
                                                        std::path::Path::new(&track.file_path);
                                                    let stem = track_path
                                                        .file_stem()
                                                        .and_then(|s| s.to_str())
                                                        .unwrap_or("unknown");
                                                    let parent = track_path
                                                        .parent()
                                                        .unwrap_or(std::path::Path::new("."));
                                                    let save_path = parent
                                                        .join("lyrics")
                                                        .join(format!("{}.lrc", stem));
                                                    if let Some(parent_dir) = save_path.parent() {
                                                        let _ = std::fs::create_dir_all(parent_dir);
                                                    }
                                                    let _ = std::fs::write(&save_path, &lrc_text);
                                                }
                                                Err(e) => {
                                                    tracing::warn!(
                                                        "[BatchLyric] 下载失败 {}: {}",
                                                        keyword,
                                                        e
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    let _ =
                                        tx.send(lyric_download::DownloadEvent::ProgressUpdate {
                                            current: i + 1,
                                            total,
                                        });
                                }
                            });
                        });
                    }
                }))
                .separator()
                .item(PopupMenuItem::new(s_show_trans).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| {
                            this.lyric_show_translation = !this.lyric_show_translation;
                            if let Some(track) = this.player.playlist().current_track() {
                                this.load_lyrics_for_track(&track.file_path);
                            }
                            cx.notify();
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_show_desktop).on_click({
                    let _weak = weak.clone();
                    let player = player.clone();
                    move |_, _, cx| {
                        let already_open = DESKTOP_LYRICS_WINDOW_OPEN.load(Ordering::Relaxed);
                        if !already_open {
                            DESKTOP_LYRICS_WINDOW_OPEN.store(true, Ordering::Relaxed);
                            let player = player.clone();
                            let _ = cx.open_window(
                                WindowOptions {
                                    titlebar: Some(TitlebarOptions {
                                        title: Some("桌面歌词".into()),
                                        ..Default::default()
                                    }),
                                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                                        origin: Point::default(),
                                        size: gpui::Size {
                                            width: px(600.0),
                                            height: px(200.0),
                                        },
                                    })),
                                    window_min_size: Some(gpui::Size {
                                        width: px(300.0),
                                        height: px(80.0),
                                    }),
                                    ..Default::default()
                                },
                                |window, cx| {
                                    let view =
                                        cx.new(|cx| super::floating_views::DesktopLyricsView::new(player, window, cx));
                                    cx.new(|cx| Root::new(view, window, cx))
                                },
                            );
                        }
                    }
                }))
                .item(PopupMenuItem::new(s_desktop_lock).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, _cx| {
                            this.lyric_state.locked = !this.lyric_state.locked;
                            desktop_lyrics::set_locked(this.lyric_state.locked);
                        })
                        .ok();
                    }
                }))
                .separator()
                .item(PopupMenuItem::new(s_lyric_adv).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| {
                            this.lyric_offset_ms += 500;
                            cx.notify();
                            tracing::info!("[Lyric] offset +0.5s -> {}ms", this.lyric_offset_ms);
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_lyric_ret).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| {
                            this.lyric_offset_ms -= 500;
                            cx.notify();
                            tracing::info!("[Lyric] offset -0.5s -> {}ms", this.lyric_offset_ms);
                        })
                        .ok();
                    }
                }))
                .separator()
                .item(PopupMenuItem::new(s_save_lyric).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, _cx| {
                            // Write the in-memory lyrics back to the .lrc
                            // next to the current track.
                            if let Some(lyrics) = &this.lyric_state.lyrics.clone() {
                                if let Some(track) = this.player.playlist().current_track() {
                                    let path = std::path::Path::new(&track.file_path);
                                    let stem = path
                                        .file_stem()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_default();
                                    let parent = path.parent().unwrap_or(std::path::Path::new("."));
                                    let lrc_path = parent.join(format!("{}.lrc", stem));
                                    let lrc_text = lyrics_to_lrc_string(lyrics);
                                    match std::fs::write(&lrc_path, lrc_text.as_bytes()) {
                                        Ok(()) => {
                                            tracing::info!("[Lyric] 保存到: {}", lrc_path.display())
                                        }
                                        Err(e) => tracing::warn!("[Lyric] 保存失败: {}", e),
                                    }
                                }
                            }
                        })
                        .ok();
                    }
                }))
                .item(PopupMenuItem::new(s_assoc_lyric).on_click({
                    let weak = weak.clone();
                    move |_, _window, cx| {
                        // Pick a .lrc file, then copy/rename it next to the
                        // current track so it gets auto-loaded.
                        run_blocking_dialog_app(
                            cx,
                            &weak,
                            || {
                                rfd::FileDialog::new()
                                    .add_filter("LRC", &["lrc"])
                                    .pick_file()
                            },
                            |path, this, cx| {
                                if let Some(path) = path {
                                    if let Some(track) = this.player.playlist().current_track() {
                                        let audio = std::path::Path::new(&track.file_path);
                                        let stem = audio
                                            .file_stem()
                                            .map(|s| s.to_string_lossy().to_string())
                                            .unwrap_or_default();
                                        let parent =
                                            audio.parent().unwrap_or(std::path::Path::new("."));
                                        let dest = parent.join(format!("{}.lrc", stem));
                                        let _ = std::fs::copy(&path, &dest);
                                        this.load_lyrics_for_track(&track.file_path);
                                        tracing::info!("[Lyric] 关联本地歌词: {}", dest.display());
                                    }
                                }
                                cx.notify();
                            },
                        );
                    }
                }))
                .item(PopupMenuItem::new(s_embed_lyric).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, _cx| {
                            if let (Some(track), Some(lyrics)) = (
                                this.player.playlist().current_track(),
                                this.lyric_state.lyrics.clone(),
                            ) {
                                let lrc_text = lyrics_to_lrc_string(&lyrics);
                                match crate::tag::writer::set_tag_field(
                                    &track.file_path,
                                    "lyrics",
                                    &lrc_text,
                                ) {
                                    Ok(()) => {
                                        tracing::info!("[Lyric] 内嵌歌词成功: {}", track.file_path)
                                    }
                                    Err(e) => tracing::warn!("[Lyric] 内嵌歌词失败: {}", e),
                                }
                            }
                        })
                        .ok();
                    }
                }))
            }
        })
    }
}

