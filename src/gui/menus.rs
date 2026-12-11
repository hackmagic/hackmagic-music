//! 菜单栏与下拉菜单渲染（从 gui/mod.rs 拆出，降低单文件体积）。
//!
//! 这些方法只负责 menu bar / dropdown 的 UI 组装，状态与业务逻辑仍留在 MusicPlayer。

use super::*;

impl MusicPlayer {
    pub(super) fn render_menu_bar(
        &self,
        c: &UiColors,
        tr: &Tr,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Weak handle to self so menu callbacks (which only receive &mut App)
        // can rebuild colors and request a repaint after toggling theme/dark mode.
        tracing::trace!("[GUI] render_menu_bar: start");
        let weak = _cx.entity().downgrade();
        tracing::trace!("[GUI] render_menu_bar: weak created");
        let weak_file = weak.clone();
        let weak_playlist = weak.clone();
        let weak_lyric = weak.clone();

        h_flex()
            .items_center()
            .w_full()
            .h(px(theme::MENUBAR_HEIGHT))
            .px_2()
            .gap_1()
            .bg(c.control_bar_bg)
            // File menu
            .child(self.render_menu_file(tr, &weak_file))
            // Playback menu
            .child(self.render_menu_playback(tr))
            // Playlist menu
            .child(self.render_menu_playlist(tr, &weak_playlist))
            // Lyric menu
            .child(self.render_menu_lyric(tr, &weak_lyric))
            // View menu
            .child(self.render_menu_view(tr, &weak))
            // Tools menu
            .child(self.render_menu_tools(tr, &weak))
            // Help menu
            .child(self.render_menu_help(tr, &weak))
    }

    /// File menu: open file/folder/URL/playlist, save as new playlist, exit.
    fn render_menu_file(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
        let s_file = tr.menu_file;
        let s_open_file = tr.menu_open_file;
        let s_open_folder = tr.menu_open_folder;
        let s_save_as_new = tr.menu_save_as_new;
        let s_exit = tr.menu_exit;
        let weak_file = weak.clone();
        let s_open_url = tr.menu_open_url;
        let s_open_playlist = tr.menu_open_playlist;
        layout::menu_dropdown(s_file, IconName::Folder, move |menu, _w, _cx| {
            let weak = weak_file.clone();
            menu.item(PopupMenuItem::new(s_open_file).on_click({
                let weak_ = weak.clone();
                move |_, _, cx| {
                    run_blocking_dialog_app(
                        cx,
                        &weak_,
                        || {
                            rfd::FileDialog::new()
                                .add_filter(
                                    i18n::global_tr().filter_audio_files,
                                    &[
                                        "mp3", "flac", "wav", "ogg", "aac", "m4a", "wma", "ape",
                                        "cue",
                                    ],
                                )
                                .pick_file()
                        },
                        |file, this, cx| {
                            if let Some(file) = file {
                                let _ = this.player.play_file(file.to_str().unwrap_or_default());
                            }
                            cx.notify();
                        },
                    );
                }
            }))
            .item(PopupMenuItem::new(s_open_folder).on_click({
                let weak_ = weak.clone();
                move |_, _, cx| {
                    run_blocking_dialog_app(
                        cx,
                        &weak_,
                        || rfd::FileDialog::new().pick_folder(),
                        |folder, this, cx| {
                            if let Some(folder) = folder {
                                let dir = folder.to_str().unwrap_or_default();
                                match crate::media::scan_directory(dir, true, None) {
                                    Ok(entries) => {
                                        let mut pl = this.player.playlist_mut();
                                        let first_idx = pl.len();
                                        for e in &entries {
                                            pl.add_track(crate::core::playlist::Track::new(
                                                &e.file_path,
                                            ));
                                        }
                                        drop(pl);
                                        let mut lib = crate::media::MediaLib::load();
                                        for e in &entries {
                                            lib.upsert(e.clone());
                                        }
                                        let _ = lib.save();
                                        this.media_lib_cache = Some(lib);
                                        this.media_lib_cache_key =
                                            (MediaLibCategory::AllTracks, None);
                                        if !entries.is_empty() {
                                            let p = this.player.clone();
                                            runtime().spawn_blocking(move || {
                                                let _ = p.play_at_index(first_idx);
                                            });
                                        }
                                        tracing::info!(
                                            "[Menu] Loaded {} tracks from folder",
                                            entries.len()
                                        );
                                    }
                                    Err(e) => tracing::warn!("Scan folder failed: {}", e),
                                }
                            }
                            cx.notify();
                        },
                    );
                }
            }))
            .item(PopupMenuItem::new(s_open_url).on_click({
                let weak = weak.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.url_dialog_open = true;
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_open_playlist).on_click({
                let weak = weak.clone();
                move |_, _, cx| {
                    run_blocking_dialog_app(
                        cx,
                        &weak,
                        || {
                            rfd::FileDialog::new()
                                .add_filter(
                                    i18n::global_tr().nav_playlists,
                                    &["m3u", "m3u8", "wpl", "ttpl", "playlist"],
                                )
                                .pick_file()
                        },
                        |file, this, cx| {
                            if let Some(file) = file {
                                let path = file.to_string_lossy().to_string();
                                let ext = std::path::Path::new(&path)
                                    .extension()
                                    .and_then(|e| e.to_str())
                                    .unwrap_or("")
                                    .to_lowercase();
                                let result: Result<Vec<crate::core::playlist::Track>, String> =
                                    match ext.as_str() {
                                        "m3u" | "m3u8" => {
                                            crate::core::playlist::Playlist::import_m3u(&path)
                                                .map_err(|e| e.to_string())
                                        }
                                        "wpl" | "ttpl" | "playlist" => {
                                            match crate::playlist_format::read_playlist(&path) {
                                                Ok(paths) => Ok(paths
                                                    .into_iter()
                                                    .map(|p| crate::core::playlist::Track::new(&p))
                                                    .collect()),
                                                Err(e) => Err(e.to_string()),
                                            }
                                        }
                                        _ => Err(crate::gui::i18n::global_tr()
                                            .format_unsupported
                                            .to_string()),
                                    };
                                match result {
                                    Ok(tracks) => {
                                        let mut pl = this.player.playlist_mut();
                                        pl.clear();
                                        pl.add_tracks(tracks);
                                        let p = this.player.clone();
                                        runtime().spawn_blocking(move || {
                                            let _ = p.play_at_index(0);
                                        });
                                        tracing::info!("[Menu] Loaded playlist: {}", path);
                                    }
                                    Err(e) => {
                                        tracing::error!("[Menu] Failed to load playlist: {}", e)
                                    }
                                }
                            }
                            cx.notify();
                        },
                    );
                }
            }))
            .separator()
            .item(PopupMenuItem::new(s_save_as_new).on_click({
                let weak = weak.clone();
                move |_, _, cx| {
                    run_blocking_dialog_app(
                        cx,
                        &weak,
                        || {
                            rfd::FileDialog::new()
                                .add_filter(i18n::global_tr().filter_playlists, &["m3u", "m3u8"])
                                .set_file_name("playlist.m3u")
                                .save_file()
                        },
                        |file, this, cx| {
                            if let Some(file) = file {
                                let path = file.to_string_lossy().to_string();
                                match this.player.playlist_mut().export_m3u(&path, true) {
                                    Ok(()) => tracing::info!("[Menu] 另存为新播放列表: {}", path),
                                    Err(e) => tracing::error!("[Menu] 保存失败: {}", e),
                                }
                            }
                            cx.notify();
                        },
                    );
                }
            }))
            .separator()
            .item(PopupMenuItem::new(s_exit).on_click(|_, _, _| std::process::exit(0)))
        })
    }

    /// Playback menu: play/pause, stop, prev/next, rewind/forward, speed, pitch, A-B repeat.
    fn render_menu_playback(&self, tr: &Tr) -> impl IntoElement {
        let s_playback = tr.menu_playback;
        let player = self.player.clone();
        let tr = self.tr;
        layout::menu_dropdown(s_playback, IconName::ChevronRight, move |menu, _w, _cx| {
            let p1 = player.clone();
            let p2 = player.clone();
            let p3 = player.clone();
            let p4 = player.clone();
            let p5 = player.clone();
            let p6 = player.clone();
            let p7 = player.clone();
            let p8 = player.clone();
            let p9 = player.clone();
            let p10 = player.clone();
            let p11 = player.clone();
            let p12 = player.clone();
            let p13 = player.clone();
            let p14 = player.clone();
            let s_toggle = tr.ctrl_toggle_play;
            let s_stop = tr.ctrl_stop;
            let s_prev = tr.ctrl_prev;
            let s_next = tr.ctrl_next;
            let s_rewind5 = tr.menu_rewind_5s;
            let s_forward5 = tr.menu_forward_5s;
            let s_speed_up = tr.menu_speed_up;
            let s_slow_down = tr.menu_slow_down;
            let s_orig_speed = tr.menu_original_speed;
            let s_pitch_up = tr.menu_pitch_up;
            let s_pitch_down = tr.menu_pitch_down;
            let s_orig_pitch = tr.menu_original_pitch;
            let s_ab_a = tr.menu_ab_set_a;
            let s_ab_b = tr.menu_ab_set_b;
            let s_ab_cont = tr.menu_ab_continue;
            let s_ab_clear = tr.menu_ab_clear;
            menu.item(PopupMenuItem::new(s_toggle).on_click(move |_, _, _| {
                let p = p1.clone();
                runtime().spawn_blocking(move || {
                    let _ = p.toggle_pause();
                });
            }))
            .item(PopupMenuItem::new(s_stop).on_click(move |_, _, _| {
                let p = p2.clone();
                runtime().spawn_blocking(move || {
                    let _ = p.stop();
                });
            }))
            .item(PopupMenuItem::new(s_prev).on_click(move |_, _, _| {
                let p = p3.clone();
                runtime().spawn_blocking(move || {
                    let _ = p.prev();
                });
            }))
            .item(PopupMenuItem::new(s_next).on_click(move |_, _, _| {
                let p = p4.clone();
                runtime().spawn_blocking(move || {
                    let _ = p.next();
                });
            }))
            .separator()
            .item(PopupMenuItem::new(s_rewind5).on_click({
                let p = p14.clone();
                move |_, _, _| {
                    let pos = p.position();
                    let p_seek = p.clone();
                    runtime().spawn_blocking(move || {
                        let _ = p_seek.seek(std::time::Duration::from_secs_f64(
                            (pos.as_secs_f64() - 5.0).max(0.0),
                        ));
                    });
                }
            }))
            .item(PopupMenuItem::new(s_forward5).on_click(move |_, _, _| {
                let pos = p14.position();
                let p = p14.clone();
                runtime().spawn_blocking(move || {
                    let _ = p.seek(std::time::Duration::from_secs_f64(pos.as_secs_f64() + 5.0));
                });
            }))
            .separator()
            .item(PopupMenuItem::new(s_speed_up).on_click(move |_, _, _| {
                let _ = p5.speed_up();
            }))
            .item(PopupMenuItem::new(s_slow_down).on_click(move |_, _, _| {
                let _ = p6.speed_down();
            }))
            .item(PopupMenuItem::new(s_orig_speed).on_click(move |_, _, _| {
                let _ = p7.set_speed(1.0);
            }))
            .separator()
            .item(PopupMenuItem::new(s_pitch_up).on_click(move |_, _, _| {
                let _ = p8.pitch_up();
            }))
            .item(PopupMenuItem::new(s_pitch_down).on_click(move |_, _, _| {
                let _ = p9.pitch_down();
            }))
            .item(PopupMenuItem::new(s_orig_pitch).on_click(move |_, _, _| {
                let _ = p10.set_pitch(0);
            }))
            .separator()
            .item(PopupMenuItem::new(s_ab_a).on_click(move |_, _, _| {
                let _ = p11.ab_set_a();
            }))
            .item(PopupMenuItem::new(s_ab_b).on_click(move |_, _, _| {
                let _ = p12.ab_set_b();
            }))
            .item(PopupMenuItem::new(s_ab_cont).on_click({
                let p = p13.clone();
                move |_, _, _| {
                    let _ = p.ab_continue();
                }
            }))
            .item(PopupMenuItem::new(s_ab_clear).on_click(move |_, _, _| {
                p13.ab_reset();
            }))
        })
    }

    /// Playlist menu: add files/folder/library/URL, remove, repair, save, sort.
    fn render_menu_playlist(
        &self,
        tr: &Tr,
        weak: &gpui::WeakEntity<MusicPlayer>,
    ) -> impl IntoElement {
        let s_playlist = tr.menu_playlist;
        let player = self.player.clone();
        let weak_playlist = weak.clone();
        let tr = self.tr;
        layout::menu_dropdown(s_playlist, IconName::SquareTerminal, move |menu, _, _| {
            let s_add_file = tr.menu_add_file;
            let s_add_folder = tr.menu_add_folder;
            let s_add_from_lib = tr.menu_add_from_lib;
            let s_add_url = tr.menu_add_url;
            let s_remove_sel = tr.menu_remove_selected;
            let s_delete_disk = tr.menu_delete_from_disk;
            let s_clear_list = tr.menu_clear_list;
            let s_remove_dups = tr.menu_remove_duplicates;
            let s_remove_invalid = tr.menu_remove_invalid;
            let s_repair_paths = tr.menu_repair_paths;
            let s_save_pl = tr.menu_save_playlist;
            let s_save_as_new = tr.menu_save_as_new;
            let s_sort = tr.menu_sort;
            let s_sort_artist = tr.menu_sort_artist;
            let s_sort_album = tr.menu_sort_album;
            let s_sort_duration = tr.menu_sort_duration;
            let s_sort_filename = tr.menu_sort_filename;
            let s_sort_random = tr.menu_sort_random;
            let s_sort_reverse = tr.menu_sort_reverse;
            menu.item(PopupMenuItem::new(s_add_file).on_click({
                let weak = weak_playlist.clone();
                move |_, _, cx| {
                    run_blocking_dialog_app(
                        cx,
                        &weak,
                        || {
                            rfd::FileDialog::new()
                                .add_filter(
                                    i18n::global_tr().filter_audio_files,
                                    &["mp3", "flac", "wav", "ogg", "aac", "m4a", "wma", "ape"],
                                )
                                .pick_files()
                        },
                        |paths, this, cx| {
                            if let Some(paths) = paths {
                                let mut pl = this.player.playlist_mut();
                                for path in &paths {
                                    pl.add_track(crate::core::playlist::Track::new(
                                        path.to_str().unwrap_or_default(),
                                    ));
                                }
                            }
                            cx.notify();
                        },
                    );
                }
            }))
            .item(PopupMenuItem::new(s_add_folder).on_click({
                let weak = weak_playlist.clone();
                move |_, _, cx| {
                    run_blocking_dialog_app(
                        cx,
                        &weak,
                        || rfd::FileDialog::new().pick_folder(),
                        |folder, this, cx| {
                            if let Some(folder) = folder {
                                if let Ok(entries) = crate::media::scan_directory(
                                    folder.to_str().unwrap_or_default(),
                                    true,
                                    None,
                                ) {
                                    let mut pl = this.player.playlist_mut();
                                    for e in entries {
                                        pl.add_track(crate::core::playlist::Track::new(
                                            &e.file_path,
                                        ));
                                    }
                                }
                            }
                            cx.notify();
                        },
                    );
                }
            }))
            .item(PopupMenuItem::new(s_add_from_lib).on_click({
                let p = player.clone();
                move |_, _, _| {
                    let lib = crate::media::MediaLib::load();
                    let count = lib.entries.len();
                    let mut pl = p.playlist_mut();
                    for e in &lib.entries {
                        pl.add_track(crate::core::playlist::Track::new(&e.file_path));
                    }
                    tracing::info!("[Playlist] 从媒体库添加 {} 首", count);
                }
            }))
            .item(PopupMenuItem::new(s_add_url).on_click({
                let weak = weak_playlist.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.url_dialog_open = true;
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_remove_sel).on_click({
                let weak = weak_playlist.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        if this.playlist_selected.is_empty() {
                            tracing::info!("[Playlist] 删除选中: 无选中项");
                            return;
                        }
                        // Collect selected indices descending so removal
                        // doesn't shift the indices still to remove.
                        let mut indices: Vec<usize> =
                            this.playlist_selected.iter().copied().collect();
                        indices.sort_unstable_by(|a, b| b.cmp(a));
                        let mut pl = this.player.playlist_mut();
                        for idx in &indices {
                            pl.remove(*idx);
                        }
                        let removed = indices.len();
                        this.playlist_selected.clear();
                        tracing::info!("[Playlist] 删除选中 {} 首", removed);
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_delete_disk).on_click({
                let weak = weak_playlist.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        if this.playlist_selected.is_empty() {
                            tracing::info!("[Playlist] 从磁盘删除: 无选中项");
                            return;
                        }
                        let indices: Vec<usize> = {
                            let mut v: Vec<usize> =
                                this.playlist_selected.iter().copied().collect();
                            v.sort_unstable_by(|a, b| b.cmp(a));
                            v
                        };
                        let mut pl = this.player.playlist_mut();
                        let mut deleted = 0usize;
                        let mut failed = 0usize;
                        for idx in &indices {
                            if let Some(track) = pl.get(*idx) {
                                let path = track.file_path.clone();
                                match std::fs::remove_file(&path) {
                                    Ok(()) => {
                                        pl.remove(*idx);
                                        deleted += 1;
                                    }
                                    Err(e) => {
                                        tracing::warn!("[Playlist] 从磁盘删除失败 {}: {}", path, e);
                                        failed += 1;
                                    }
                                }
                            }
                        }
                        this.playlist_selected.clear();
                        tracing::info!("[Playlist] 从磁盘删除: {} 成功, {} 失败", deleted, failed);
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_clear_list).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut().clear();
                }
            }))
            .separator()
            .item(PopupMenuItem::new(s_remove_dups).on_click({
                let p = player.clone();
                move |_, _, _| {
                    let removed = p.playlist_mut().dedup();
                    tracing::info!("Removed {} duplicate tracks", removed);
                }
            }))
            .item(PopupMenuItem::new(s_remove_invalid).on_click({
                let p = player.clone();
                move |_, _, _| {
                    let removed = p.playlist_mut().clean();
                    tracing::info!("Removed {} missing tracks", removed);
                }
            }))
            .item(PopupMenuItem::new(s_repair_paths).on_click({
                let weak = weak_playlist.clone();
                let player = player.clone();
                move |_, _, cx| {
                    let player_build = player.clone();
                    run_blocking_dialog_app(
                        cx,
                        &weak,
                        move || {
                            let pl = player_build.playlist();
                            let missing: Vec<(usize, String)> = (0..pl.len())
                                .filter_map(|i| {
                                    pl.get(i)
                                        .filter(|t| !std::path::Path::new(&t.file_path).exists())
                                        .map(|t| {
                                            let name = if !t.title.is_empty() {
                                                t.title.clone()
                                            } else {
                                                t.file_name.clone()
                                            };
                                            (i, name)
                                        })
                                })
                                .collect();
                            drop(pl);
                            let mut replacements = Vec::new();
                            for (i, name) in missing {
                                if let Some(new_path) = rfd::FileDialog::new()
                                    .set_title(
                                        i18n::global_tr().pl_repair_title.replace("{}", &name),
                                    )
                                    .pick_file()
                                {
                                    replacements.push((i, new_path.to_string_lossy().to_string()));
                                }
                            }
                            replacements
                        },
                        |replacements, this, _cx| {
                            let count = replacements.len();
                            for (i, new_path) in replacements {
                                if let Some(track) = this.player.playlist_mut().get_mut(i) {
                                    track.file_path = new_path;
                                }
                            }
                            if count > 0 {
                                tracing::info!("[修复] 已修复 {} 个曲目路径", count);
                            }
                        },
                    );
                }
            }))
            .separator()
            .item(PopupMenuItem::new(s_save_pl).on_click({
                let p = player.clone();
                move |_, _, _| {
                    if let Err(e) = p.save_current_playlist() {
                        tracing::warn!("Save playlist failed: {}", e);
                    }
                }
            }))
            .item(PopupMenuItem::new(s_save_as_new).on_click({
                let p = player.clone();
                move |_, _, _| {
                    let name = p.active_playlist_name();
                    let base = i18n::global_tr().pl_copy_suffix.replace("{}", &name);
                    // `copy_playlist`, not create+switch+save: the latter would
                    // materialise an *empty* copy and then load it back, so the
                    // "copy" came out empty. `unique_playlist_name` keeps a
                    // second "Save as new" from failing on the name collision.
                    let new_name = p.unique_playlist_name(&base);
                    if let Err(e) = p.copy_playlist(&new_name) {
                        tracing::warn!("Save playlist as new failed: {}", e);
                    }
                }
            }))
            .separator()
            // Sort submenu
            .item(PopupMenuItem::new(s_sort).on_click({
                let p = player.clone();
                move |_, _, _| {
                    // Default sort by title ascending
                    p.playlist_mut()
                        .sort(crate::core::playlist::SortMode::Title, false);
                    tracing::info!("Playlist sorted by title");
                }
            }))
            .item(PopupMenuItem::new(s_sort_artist).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut()
                        .sort(crate::core::playlist::SortMode::Artist, false);
                    tracing::info!("Playlist sorted by artist");
                }
            }))
            .item(PopupMenuItem::new(s_sort_album).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut()
                        .sort(crate::core::playlist::SortMode::Album, false);
                    tracing::info!("Playlist sorted by album");
                }
            }))
            .item(PopupMenuItem::new(s_sort_duration).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut()
                        .sort(crate::core::playlist::SortMode::Time, false);
                    tracing::info!("Playlist sorted by duration");
                }
            }))
            .item(PopupMenuItem::new(s_sort_filename).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut()
                        .sort(crate::core::playlist::SortMode::FileName, false);
                    tracing::info!("Playlist sorted by filename");
                }
            }))
            .item(PopupMenuItem::new(s_sort_random).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut()
                        .sort(crate::core::playlist::SortMode::Random, false);
                    tracing::info!("Playlist shuffled");
                }
            }))
            .item(PopupMenuItem::new(s_sort_reverse).on_click({
                let p = player.clone();
                move |_, _, _| {
                    p.playlist_mut().reverse();
                    tracing::info!("Playlist reversed");
                }
            }))
        })
    }

    /// Lyric menu: show/hide, reload, copy, edit, download, offset, save, embed.
    fn render_menu_lyric(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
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

    /// View menu: panels, mini mode, fullscreen, dark/light theme, always-on-top.
    fn render_menu_view(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
        let s_view_label = tr.menu_view;
        let s_toggle_playlist = tr.menu_toggle_playlist;
        let s_float_playlist = tr.menu_float_playlist;
        let s_toggle_menubar = tr.menu_toggle_menubar;
        let s_toggle_statusbar = tr.menu_toggle_statusbar;
        let s_mini_mode = tr.menu_mini_mode;
        let s_fullscreen = tr.menu_fullscreen;
        let s_toggle_dark = tr.menu_toggle_dark_mode;
        let s_toggle_light = tr.menu_toggle_light_mode;
        let s_always_on_top = tr.menu_always_on_top;
        let weak = weak.clone();
        let pl = self.player.clone();
        layout::menu_dropdown(
            s_view_label,
            IconName::LayoutDashboard,
            move |menu, _, _| {
                let cfg = crate::config::Config::load();
                let dark = cfg.appearance.dark_mode;
                menu.item(PopupMenuItem::new(s_toggle_playlist).on_click(|_, _, _| {
                    ACTIVE_PANEL.store(0, Ordering::Relaxed);
                }))
                .item(PopupMenuItem::new(s_float_playlist).on_click({
                    let pl = pl.clone();
                    move |_, _, cx| {
                        super::floating_views::open_floating_playlist(cx, pl.clone());
                    }
                }))
                .item(PopupMenuItem::new(s_toggle_menubar).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        MENUBAR_VISIBLE.fetch_xor(true, Ordering::Relaxed);
                        weak.update(cx, |_, cx| cx.notify()).ok();
                    }
                }))
                .item(PopupMenuItem::new(s_toggle_statusbar).on_click({
                    let weak = weak.clone();
                    move |_, _, cx| {
                        STATUSBAR_VISIBLE.fetch_xor(true, Ordering::Relaxed);
                        weak.update(cx, |_, cx| cx.notify()).ok();
                    }
                }))
                .separator()
                .item(PopupMenuItem::new(s_mini_mode).on_click(|_, window, _| {
                    let is_mini = MINI_MODE.fetch_xor(true, Ordering::Relaxed);
                    if is_mini {
                        // Leaving mini mode: restore the pre-mini window size
                        // instead of a hard-coded default.
                        let saved = PRE_MINI_SIZE.lock().unwrap().take();
                        let (w, h) = saved.unwrap_or((1200.0, 800.0));
                        window.resize(gpui::Size {
                            width: px(w),
                            height: px(h),
                        });
                    } else {
                        // Entering mini mode: remember the current size.
                        let b = window.bounds();
                        let w: f32 = b.size.width.into();
                        let h: f32 = b.size.height.into();
                        *PRE_MINI_SIZE.lock().unwrap() = Some((w, h));
                        window.resize(gpui::Size {
                            width: px(340.0),
                            height: px(520.0),
                        });
                    }
                }))
                .item(PopupMenuItem::new(s_fullscreen).on_click(|_, window, _| {
                    window.toggle_fullscreen();
                }))
                .separator()
                .item(
                    PopupMenuItem::new(if dark { s_toggle_light } else { s_toggle_dark }).on_click(
                        {
                            let weak = weak.clone();
                            move |_, _, cx| {
                                let mut cfg = crate::config::Config::load();
                                cfg.appearance.dark_mode = !cfg.appearance.dark_mode;
                                let _ = cfg.save();
                                let d = cfg.appearance.dark_mode;
                                let theme = theme::ThemeName::from_config(&cfg.appearance.theme);
                                weak.update(cx, |this, cx| {
                                    this.colours = UiColors::build(d, &theme);
                                    cx.notify();
                                })
                                .ok();
                            }
                        },
                    ),
                )
                .item(PopupMenuItem::new(s_always_on_top).on_click(|_, _, _| {
                    super::floating_views::toggle_always_on_top();
                }))
            },
        )
    }

    /// Tools menu: media library, find, browse, song info, equalizer, sleep timer, settings.
    fn render_menu_tools(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
        let s_tools_label = tr.menu_tools;
        let s_media_lib = tr.media_lib_title;
        let s_find = tr.menu_find;
        let s_equalizer = tr.menu_equalizer;
        let s_settings = tr.menu_settings;
        let s_browse_dir = tr.menu_browse_dir;
        let s_song_info = tr.menu_song_info;
        let s_format_convert = tr.menu_format_convert;
        let s_online_tags = tr.menu_online_tags;
        let s_to_simplified = tr.menu_to_simplified;
        let s_to_traditional = tr.menu_to_traditional;
        let s_online_sources = tr.online_sources_title;
        let s_timer_shutdown = tr.menu_timer_shutdown;
        let weak_tools = weak.clone();
        let player_sleep = self.player.clone();
        layout::menu_dropdown(s_tools_label, IconName::Settings, move |menu, _, _| {
            menu.item(PopupMenuItem::new(s_media_lib).on_click(|_, _, _| {
                ACTIVE_PANEL.store(2, Ordering::Relaxed);
            }))
            .item(PopupMenuItem::new(s_find).on_click(|_, _, _| {
                ACTIVE_PANEL.store(3, Ordering::Relaxed);
            }))
            .item(PopupMenuItem::new(s_online_sources).on_click(|_, _, _| {
                ACTIVE_PANEL.store(9, Ordering::Relaxed);
            }))
            .item(PopupMenuItem::new(s_browse_dir).on_click(|_, _, _| {
                ACTIVE_PANEL.store(1, Ordering::Relaxed);
            }))
            .item(PopupMenuItem::new(s_song_info).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.modal = Some(ModalKind::SongInfo);
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_equalizer).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.modal = Some(ModalKind::Equalizer);
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_format_convert).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.modal = Some(ModalKind::FormatConvert);
                        cx.notify();
                    })
                    .ok();
                }
            }))
            .item(PopupMenuItem::new(s_online_tags).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    let weak = weak.clone();
                    let current = weak
                        .update(cx, |this, _cx| {
                            this.player.playlist().current_index().and_then(|i| {
                                this.player
                                    .playlist()
                                    .get(i)
                                    .map(|t| (i, t.title.clone(), t.artist.clone()))
                            })
                        })
                        .ok()
                        .flatten();
                    let Some((idx, title, artist)) = current else {
                        return;
                    };
                    if title.trim().is_empty() && artist.trim().is_empty() {
                        tracing::info!("[OnlineTags] 当前曲目缺少标题/艺术家，跳过查询");
                        return;
                    }
                    let weak_task = weak.clone();
                    cx.spawn(async move |cx| {
                        match crate::online::musicbrainz_search(&title, &artist).await {
                            Ok(results) if !results.is_empty() => {
                                let best = &results[0];
                                let fill = (
                                    best.title.clone(),
                                    best.artist.clone(),
                                    best.album.clone(),
                                    best.year.clone(),
                                );
                                tracing::info!(
                                    "[OnlineTags] 匹配: {} - {} ({})",
                                    best.artist,
                                    best.title,
                                    best.album
                                );
                                let _ = weak_task.update(cx, |this, cx| {
                                    this.pending_online_tags = Some(fill);
                                    this.editor_track_idx = Some(idx);
                                    this.modal = Some(ModalKind::TrackEditor);
                                    cx.notify();
                                });
                            }
                            _ => tracing::info!("[OnlineTags] MusicBrainz 未找到匹配"),
                        }
                    })
                    .detach();
                }
            }))
            .separator()
            .item(PopupMenuItem::new(s_to_simplified).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(lyrics) = this.lyric_state.lyrics.clone() {
                            let converted = crate::lyric::lyrics_to_simplified(&lyrics);
                            this.lyric_state
                                .update(Some(converted), (this.position * 1000.0) as u64);
                            tracing::info!("[Lyric] 歌词已转为简体");
                            cx.notify();
                        }
                    });
                }
            }))
            .item(PopupMenuItem::new(s_to_traditional).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(lyrics) = this.lyric_state.lyrics.clone() {
                            let converted = crate::lyric::lyrics_to_traditional(&lyrics);
                            this.lyric_state
                                .update(Some(converted), (this.position * 1000.0) as u64);
                            tracing::info!("[Lyric] 歌词已转为繁体");
                            cx.notify();
                        }
                    });
                }
            }))
            .item(PopupMenuItem::new(s_timer_shutdown).on_click({
                let p = player_sleep.clone();
                move |_, _, _| {
                    if SLEEP_TIMER_ACTIVE.load(Ordering::Relaxed) {
                        SLEEP_TIMER_ACTIVE.store(false, Ordering::Relaxed);
                    } else {
                        SLEEP_TIMER_ACTIVE.store(true, Ordering::Relaxed);
                        let p = p.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_secs(3600));
                            if SLEEP_TIMER_ACTIVE.load(Ordering::Relaxed) {
                                let _ = p.stop();
                            }
                            SLEEP_TIMER_ACTIVE.store(false, Ordering::Relaxed);
                        });
                    }
                }
            }))
            .separator()
            .item(PopupMenuItem::new(s_settings).on_click({
                let weak = weak_tools.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.modal = Some(ModalKind::Settings);
                        cx.notify();
                    })
                    .ok();
                }
            }))
        })
    }

    /// Help menu: online wiki, check updates, about dialog.
    fn render_menu_help(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
        let s_help_label = tr.menu_help;
        let s_help_content = tr.menu_help_content;
        let s_about = tr.menu_about;
        let s_online_help = tr.menu_online_help;
        let s_check_update = tr.menu_check_update;
        let weak_help = weak.clone();
        layout::menu_dropdown(s_help_label, IconName::Info, move |menu, _, _| {
            menu.item(PopupMenuItem::new(s_help_content).on_click(|_, _, _| {
                #[cfg(windows)]
                let _ = std::process::Command::new("cmd")
                    .args([
                        "/c",
                        "start",
                        "https://github.com/zhongyang219/MusicPlayer2/wiki",
                    ])
                    .spawn();
                #[cfg(target_os = "macos")]
                let _ = std::process::Command::new("open")
                    .arg("https://github.com/zhongyang219/MusicPlayer2/wiki")
                    .spawn();
                #[cfg(all(not(windows), not(target_os = "macos")))]
                let _ = std::process::Command::new("xdg-open")
                    .arg("https://github.com/zhongyang219/MusicPlayer2/wiki")
                    .spawn();
            }))
            .item(PopupMenuItem::new(s_online_help).on_click(|_, _, _| {
                #[cfg(windows)]
                let _ = std::process::Command::new("cmd")
                    .args([
                        "/c",
                        "start",
                        "https://github.com/zhongyang219/MusicPlayer2",
                    ])
                    .spawn();
                #[cfg(not(windows))]
                let _ = std::process::Command::new("xdg-open")
                    .arg("https://github.com/zhongyang219/MusicPlayer2")
                    .spawn();
            }))
            .item(PopupMenuItem::new(s_check_update).on_click(|_, _, _| {
                crate::commands::system::check_update_background();
            }))
            .separator()
            .item(PopupMenuItem::new(s_about).on_click({
                let weak = weak_help.clone();
                move |_, _, cx| {
                    weak.update(cx, |this, cx| {
                        this.modal = Some(ModalKind::About);
                        cx.notify();
                    })
                    .ok();
                }
            }))
        })
    }
}

