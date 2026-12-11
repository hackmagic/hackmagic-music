//! 播放列表菜单：添加、移除、修复、保存、排序。

use super::*;

impl MusicPlayer {
    /// Playlist menu: add files/folder/library/URL, remove, repair, save, sort.
    pub(super) fn render_menu_playlist(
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
}

