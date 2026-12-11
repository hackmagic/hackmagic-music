//! 视图 / 工具 / 帮助菜单。

use super::*;

impl MusicPlayer {
    /// View menu: panels, mini mode, fullscreen, dark/light theme, always-on-top.
    pub(super) fn render_menu_view(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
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
    pub(super) fn render_menu_tools(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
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
    pub(super) fn render_menu_help(&self, tr: &Tr, weak: &gpui::WeakEntity<MusicPlayer>) -> impl IntoElement {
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

