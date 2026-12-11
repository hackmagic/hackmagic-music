//! 文件菜单与播放菜单。

use super::*;

impl MusicPlayer {
    /// File menu: open file/folder/URL/playlist, save as new playlist, exit.
    pub(super) fn render_menu_file(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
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
    pub(super) fn render_menu_playback(&self, tr: &Tr) -> impl IntoElement {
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
}

