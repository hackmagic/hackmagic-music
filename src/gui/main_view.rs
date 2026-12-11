//! 主窗口渲染：顶栏 / 正在播放区 / 主内容 / 状态栏（从 gui/mod.rs 拆出）。
//!
//! `render()` 只负责整体骨架与状态刷新；迷你模式与「正在播放」面板分别在
//! `gui::mini_mode`、`gui::now_playing` 中实现。

use super::*;

impl Render for MusicPlayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        tracing::info!("[GUI] render() called");
        // Poll player state directly in render (no thread contention since this
        // runs on the main thread). Heavy I/O (lyrics, cover extraction) is
        // deferred to the background timer via pending_track_path.
        self.poll_player_state_inner(window, cx);
        // Re-resolve tr on every render so language changes take effect immediately
        self.tr = crate::gui::i18n::global_tr();
        let tr = self.tr;
        // Re-resolve colours on every render so theme/dark mode changes take effect immediately
        let cfg = crate::config::Config::load();
        self.colours = UiColors::build(
            cfg.appearance.dark_mode,
            &theme::ThemeName::from_config(&cfg.appearance.theme),
        );
        self.config_cache = cfg;
        let c = &self.colours;

        // Modal dialogs take over the whole window when open.
        if let Some(kind) = self.modal {
            let c = self.colours.clone();
            return self.render_modal(kind, &c, window, cx).into_any_element();
        }
        // Open URL dialog overlay
        if self.url_dialog_open {
            return self.render_url_dialog(c, window, cx).into_any_element();
        }
        // Desktop lyrics are now rendered in a separate floating window.
        // The window is opened by the menu toggle handler, not here.

        // Update responsive state based on window size
        let window_bounds = window.bounds();
        let window_width: f32 = window_bounds.size.width.into();
        let window_height: f32 = window_bounds.size.height.into();
        self.responsive.update(window_width, window_height);
        let layout_mode = self.responsive.mode;

        // Mini mode: compact player window — mirrors original
        // skins/miniMode/miniMode01.xml (334×54):
        //   [cover 46] [prev/play/next/repeat/play_time/showPlaylist] [fav/mini]
        //   <progressBar height="2"/>
        if MINI_MODE.load(Ordering::Relaxed) {
            return self.render_mini_mode(c, cx);
        }
        let playlist_tracks = self.player.playlist().tracks().to_vec();
        let current_idx = self.player.playlist().current_index();

        // Build main layout with responsive adjustments
        let mut main_layout = v_flex().size_full().bg(c.bg);

        // Title bar - always shown
        main_layout = main_layout.child(layout::title_bar(c, tr));

        // Menu bar - only shown in BIG and NARROW modes
        if layout_mode.show_menubar() && MENUBAR_VISIBLE.load(Ordering::Relaxed) {
            main_layout = main_layout.child(self.render_menu_bar(c, tr, window, cx));
        }

        // ── Panel switching: render different content based on active panel ──
        let active_panel = Panel::from_u8(ACTIVE_PANEL.load(Ordering::Relaxed));
        match active_panel {
            Panel::MediaLib => {
                let colours = self.colours.clone();
                main_layout = main_layout.child(self.render_media_lib_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::Equalizer => {
                let colours = self.colours.clone();
                main_layout = main_layout.child(self.render_equalizer_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::Search => {
                let search_query = self.search_input.read(cx).value().to_string();
                let search_el = crate::gui::dialogs::render_search_panel(
                    tr,
                    c,
                    &search_query,
                    &self.search_input,
                    self.player.clone(),
                    window,
                    cx,
                );
                main_layout = main_layout.child(search_el);
                return main_layout.into_any_element();
            }
            Panel::FileBrowser => {
                let colours = self.colours.clone();
                main_layout = main_layout.child(self.render_file_browser(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::LyricEditor => {
                let colours = self.colours.clone();
                main_layout =
                    main_layout.child(self.render_lyric_editor_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::LyricDownload => {
                let colours = self.colours.clone();
                main_layout =
                    main_layout.child(self.render_lyric_download_panel(&colours, window, cx));
                return main_layout.into_any_element();
            }
            Panel::Settings => {
                let settings_el = crate::gui::dialogs::render_settings_panel(
                    tr,
                    c,
                    self.settings_tab,
                    window,
                    cx,
                );
                main_layout = main_layout.child(settings_el);
                return main_layout.into_any_element();
            }
            Panel::OnlineSources => {
                let colours = self.colours.clone();
                main_layout =
                    main_layout.child(self.render_online_sources_panel(&colours, tr, window, cx));
                return main_layout.into_any_element();
            }
            _ => {}
        }

        // ── Main content area: left-right split matching original MusicPlayer2 ──
        // ── Left panel: now-playing + controls ──────────────────────────────
        let left_panel = self.render_left_panel(c, tr, layout_mode, cx);

        // ── Right panel: playlist dock (Big mode only) ─────────────────────
        let right_panel = if layout_mode.show_right_panel() {
            Some(self.render_playlist_dock(
                &playlist_tracks,
                current_idx,
                layout_mode,
                c,
                window,
                cx,
            ))
        } else {
            None
        };

        // Assemble: left panel + optional divider + right panel
        let mut content_flex = h_flex().w_full().flex_grow();
        content_flex = content_flex.child(left_panel);
        if let Some(right) = right_panel {
            content_flex = content_flex.child(div().w(px(1.0)).h_full().bg(c.border));
            content_flex = content_flex.child(right);
        }
        main_layout = main_layout.child(content_flex);

        // Status bar - only shown in BIG mode
        if layout_mode.show_statusbar() && STATUSBAR_VISIBLE.load(Ordering::Relaxed) {
            let track_count = playlist_tracks.len();
            let total_dur = self.player.playlist().total_duration_str();
            let repeat_desc = match self.player.repeat_mode() {
                crate::core::playlist::RepeatMode::PlayOrder => tr.repeat_desc_order,
                crate::core::playlist::RepeatMode::PlayShuffle => tr.repeat_desc_shuffle,
                crate::core::playlist::RepeatMode::PlayRandom => tr.repeat_desc_random,
                crate::core::playlist::RepeatMode::LoopPlaylist => tr.repeat_desc_loop_pl,
                crate::core::playlist::RepeatMode::LoopTrack => tr.repeat_desc_loop_trk,
                crate::core::playlist::RepeatMode::PlayTrack => tr.repeat_desc_play_trk,
            };
            let engine_name = self.player.engine_name();
            let file_type = if let Some(track) = self.player.playlist().current_track() {
                if !track.file_type.is_empty() {
                    track.file_type.clone()
                } else {
                    "unknown".to_string()
                }
            } else {
                "--".to_string()
            };
            main_layout = main_layout.child(
                h_flex()
                    .items_center()
                    .w_full()
                    .h(px(theme::STATUSBAR_HEIGHT))
                    .px_3()
                    .gap_4()
                    .bg(c.statusbar_bg)
                    .child(layout::txt(
                        &tr.status_track_count
                            .replace("{}", &track_count.to_string()),
                        10.0,
                        c.text_dim,
                    ))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(&total_dur.to_string(), 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(&file_type.to_string(), 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(repeat_desc, 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(engine_name, 10.0, c.text_dim))
                    .child(div().w(px(1.0)).h(px(12.0)).bg(c.border))
                    .child(layout::txt(&self.format_line(), 10.0, c.text_dim))
                    .child(div().flex_grow())
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(6.0)).rounded(px(3.0)).bg(
                                if RPC_SERVER_RUNNING.load(Ordering::Relaxed) {
                                    Hsla {
                                        h: 120.0 / 360.0,
                                        s: 0.8,
                                        l: 0.45,
                                        a: 1.0,
                                    }
                                } else {
                                    Hsla {
                                        h: 0.0,
                                        s: 0.8,
                                        l: 0.45,
                                        a: 1.0,
                                    }
                                },
                            ))
                            .child(layout::txt(
                                if RPC_SERVER_RUNNING.load(Ordering::Relaxed) {
                                    tr.status_rpc_online
                                } else {
                                    tr.status_rpc_offline
                                },
                                10.0,
                                c.text_dim,
                            )),
                    ),
            );
        }

        div()
            .child(main_layout)
            .context_menu({
                let p = self.player.clone();
                let tr = self.tr;
                move |menu, _w, _cx| {
                    let p1 = p.clone();
                    let p2 = p.clone();
                    let p3 = p.clone();
                    let p4 = p.clone();
                    let p5 = p.clone();
                    let s_repeat_order = tr.repeat_order;
                    let s_repeat_random = tr.repeat_random;
                    let s_repeat_loop_pl = tr.repeat_loop_pl;
                    let s_repeat_loop_trk = tr.repeat_loop_trk;
                    let s_repeat_single = tr.repeat_single;
                    menu.item(
                        PopupMenuItem::new(tr.ctrl_toggle_play).on_click(move |_, _, _| {
                            let p = p1.clone();
                            runtime().spawn_blocking(move || {
                                let _ = p.toggle_pause();
                            });
                        }),
                    )
                    .item(PopupMenuItem::new(tr.ctrl_stop).on_click(move |_, _, _| {
                        let p = p2.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.stop();
                        });
                    }))
                    .item(PopupMenuItem::new(tr.ctrl_prev).on_click(move |_, _, _| {
                        let p = p3.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.prev();
                        });
                    }))
                    .item(PopupMenuItem::new(tr.ctrl_next).on_click(move |_, _, _| {
                        let p = p4.clone();
                        runtime().spawn_blocking(move || {
                            let _ = p.next();
                        });
                    }))
                    .separator()
                    .item(PopupMenuItem::new(s_repeat_order).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::PlayOrder);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_random).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::PlayRandom);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_loop_pl).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::LoopPlaylist);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_loop_trk).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::LoopTrack);
                        }
                    }))
                    .item(PopupMenuItem::new(s_repeat_single).on_click({
                        let p = p5.clone();
                        move |_, _, _| {
                            p.set_repeat_mode(crate::core::playlist::RepeatMode::PlayTrack);
                        }
                    }))
                }
            })
            .into_any_element()
    }
}

