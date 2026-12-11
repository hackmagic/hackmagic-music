//! 设置面板分页：常规 / 外观 / 播放 / 快捷键 / 媒体库 / 歌词。
//!
//! 从 gui/dialogs.rs 拆出；入口与标签栏仍在 dialogs/mod.rs。

use super::*;

// General settings
// ---------------------------------------------------------------------------
pub(super) fn render_general_settings(
    tr: &Tr,
    c: &UiColors,
    cx: &mut Context<crate::gui::MusicPlayer>,
) -> Vec<AnyElement> {
    let cfg = crate::config::Config::load();
    vec![
        // Group 1: Application Settings
        section_title(c, tr.settings_section_app),
        setting_row(
            c,
            tr.settings_check_update,
            toggle_config(
                c,
                "gen_check_update",
                cfg.general.check_update_when_start,
                "general.check_update_when_start",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_update_source,
            dropdown_config(
                c,
                "gen_update_src",
                &cfg.general.update_source,
                &[("github", "Github"), ("gitee", "Gitee")],
                "general.update_source",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_auto_run,
            toggle_config(c, "gen_auto_run", cfg.general.auto_run, "general.auto_run", None, cx),
        ),
        setting_row(
            c,
            tr.settings_lang_label,
            dropdown_config(
                c,
                "gen_lang",
                &cfg.general.language,
                &[("", "简体中文"), ("en", "English")],
                "general.language",
                cx,
            ),
        ),
        // Group 2: Config and Data Files
        section_title(c, tr.settings_section_config_file),
        setting_row(
            c,
            tr.settings_label_portable_mode,
            toggle_config(
                c,
                "gen_portable",
                cfg.general.portable_mode,
                "general.portable_mode",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_open_config_dir,
            Button::new("gen_open_cfg")
                .label(tr.settings_btn_open)
                .compact()
                .ghost()
                .on_click(|_, _, _| {
                    let dir = crate::config::get_config_dir();
                    #[cfg(windows)]
                    {
                        let _ = std::process::Command::new("explorer")
                            .arg(dir.to_string_lossy().to_string())
                            .spawn();
                    }
                    #[cfg(not(windows))]
                    {
                        let _ = std::process::Command::new("xdg-open")
                            .arg(dir.to_string_lossy().to_string())
                            .spawn();
                    }
                })
                .into_any_element(),
        ),
        // Group 3: When Closing Window
        section_title(c, tr.settings_section_close),
        setting_row(
            c,
            tr.settings_label_minimize_to_tray,
            radio_config(
                c,
                "gen_close_min",
                cfg.general.minimize_to_notify_icon,
                tr.settings_label_minimize_to_tray,
                "general.minimize_to_notify_icon",
                "true",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_exit,
            radio_config(
                c,
                "gen_close_exit",
                !cfg.general.minimize_to_notify_icon,
                tr.settings_label_exit,
                "general.minimize_to_notify_icon",
                "false",
                cx,
            ),
        ),
        // Group 4: Download Settings
        section_title(c, tr.settings_section_download),
        setting_row(
            c,
            tr.settings_label_auto_download_lyric,
            toggle_config(
                c,
                "gen_auto_dl_lyric",
                cfg.general.auto_download_lyric,
                "general.auto_download_lyric",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_lyric_save_pos,
            dropdown_config(
                c,
                "gen_dl_lyric_pos",
                "lyrics_folder",
                &[
                    ("lyrics_folder", tr.settings_option_lyric_save_lyrics),
                    ("song_dir", tr.settings_option_lyric_save_song),
                ],
                "general.auto_download_lyric_path",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_download_trans_format,
            dropdown_config(
                c,
                "gen_dl_trans_fmt",
                "lrc",
                &[("lrc", "LRC"), ("srt", "SRT"), ("txt", "TXT")],
                "general.download_trans_format",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_auto_download_cover,
            toggle_config(
                c,
                "gen_auto_dl_cover",
                cfg.general.auto_download_album_cover,
                "general.auto_download_album_cover",
                None,
                cx,
            ),
        ),
    ]
}

// ---------------------------------------------------------------------------
// Appearance settings
// ---------------------------------------------------------------------------
pub(super) fn render_appearance_settings(
    tr: &Tr,
    c: &UiColors,
    cx: &mut Context<crate::gui::MusicPlayer>,
) -> Vec<AnyElement> {
    let cfg = crate::config::Config::load();

    vec![
        // Group 1: Visual Effects
        section_title(c, tr.settings_section_visual),
        setting_row(
            c,
            tr.settings_show_spectrum,
            toggle_config(
                c,
                "app_spectrum",
                cfg.appearance.show_spectrum,
                "appearance.show_spectrum",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_spectrum_low_center,
            toggle_config(
                c,
                "app_spec_low_mid",
                cfg.appearance.spectrum_low_freq_center,
                "appearance.spectrum_low_freq_center",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_spectrum_height,
            slider_config(
                c,
                "app_spec_h",
                cfg.appearance.spectrum_height,
                12,
                120,
                4,
                "appearance.spectrum_height",
                Some(Box::new(|v| format!("{}px", v))),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_show_cover,
            toggle_config(
                c,
                "app_show_cover",
                cfg.appearance.show_album_cover,
                "appearance.show_album_cover",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_cover_fit,
            dropdown_config(
                c,
                "app_cover_fit",
                &cfg.appearance.album_cover_fit,
                &[
                    ("cover", tr.settings_option_cover_fit),
                    ("fill", tr.settings_option_cover_fill),
                    ("contain", tr.settings_option_cover_contain),
                    ("none", tr.settings_option_cover_none),
                ],
                "appearance.album_cover_fit",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_lyric_bg,
            toggle_config(
                c,
                "app_lyric_bg",
                cfg.appearance.lyric_background,
                "appearance.lyric_background",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_rounded,
            toggle_config(c, "app_rounded", cfg.appearance.rounded_style, "appearance.rounded_style", None, cx),
        ),
        setting_row(
            c,
            tr.settings_dark_mode,
            toggle_config(
                c,
                "app_dark",
                cfg.appearance.dark_mode,
                "appearance.dark_mode",
                Some(Box::new(move |new_val, this, _window, cx| {
                    let mut new_cfg = crate::config::Config::load();
                    new_cfg.appearance.dark_mode = new_val;
                    let theme_name =
                        crate::gui::theme::ThemeName::from_config(&new_cfg.appearance.theme);
                    this.colours = crate::gui::theme::UiColors::build(new_val, &theme_name);
                    cx.notify();
                })),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_window_opacity,
            slider_config(
                c,
                "app_opacity",
                cfg.appearance.window_transparency,
                20,
                100,
                5,
                "appearance.window_transparency",
                Some(Box::new(|v| {
                    if v >= 100 {
                        tr.settings_label_opaque.to_string()
                    } else {
                        format!("{}%", v)
                    }
                })),
                cx,
            ),
        ),
        // Group 2: Background Settings
        section_title(c, tr.settings_section_background),
        setting_row(
            c,
            tr.settings_label_enable_bg,
            toggle_config(
                c,
                "app_bg_enable",
                cfg.appearance.background_transparency > 0,
                "appearance.background_enabled",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_desktop_bg,
            toggle_config(
                c,
                "app_bg_desktop",
                cfg.appearance.use_desktop_background,
                "appearance.use_desktop_background",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_bg_opacity,
            slider_config(
                c,
                "app_bg_opacity",
                cfg.appearance.background_transparency,
                10,
                100,
                5,
                "appearance.background_transparency",
                Some(Box::new(|v| format!("{}%", v))),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_bg_cover,
            toggle_config(
                c,
                "app_bg_cover",
                cfg.appearance.album_cover_as_background,
                "appearance.album_cover_as_background",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_gaussian_blur,
            toggle_config(
                c,
                "app_bg_blur",
                cfg.appearance.background_blur,
                "appearance.background_blur",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_blur_radius,
            slider_config(
                c,
                "app_bg_blur_r",
                cfg.appearance.background_blur_radius,
                1,
                50,
                1,
                "appearance.background_blur_radius",
                Some(Box::new(|v| format!("{}", v))),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_theme_label,
            dropdown_config(
                c,
                "app_theme",
                &cfg.appearance.theme,
                &[
                    ("default", tr.theme_default),
                    ("ocean", tr.theme_ocean),
                    ("forest", tr.theme_forest),
                    ("lavender", tr.theme_lavender),
                    ("sunset", tr.theme_sunset),
                    ("midnight", tr.theme_midnight),
                    ("autumn", tr.theme_autumn),
                    ("spring", tr.theme_spring),
                ],
                "appearance.theme",
                cx,
            ),
        ),
    ]
}

// ---------------------------------------------------------------------------
// Playback settings
// ---------------------------------------------------------------------------
pub(super) fn render_playback_settings(
    tr: &Tr,
    c: &UiColors,
    cx: &mut Context<crate::gui::MusicPlayer>,
) -> Vec<AnyElement> {
    let cfg = crate::config::Config::load();

    vec![
        // Group 1: Playback Options
        section_title(c, tr.settings_section_play_options),
        setting_row(
            c,
            tr.settings_label_error_stop,
            toggle_config(
                c,
                "pb_stop_err",
                cfg.play.stop_when_error,
                "play.stop_when_error",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_auto_play,
            toggle_config(
                c,
                "pb_auto_play",
                cfg.play.auto_play_when_start,
                "play.auto_play_when_start",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_taskbar_progress,
            toggle_config(
                c,
                "pb_taskbar_progress",
                cfg.play.show_taskbar_progress,
                "play.show_taskbar_progress",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_taskbar_icon,
            toggle_config(
                c,
                "pb_taskbar_icon",
                cfg.play.show_taskbar_status_icon,
                "play.show_taskbar_status_icon",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_fade,
            toggle_config(
                c,
                "pb_fade",
                cfg.play.fade_effect,
                "play.fade_effect",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_fade_time,
            slider_config(
                c,
                "pb_fade_time",
                cfg.play.fade_time,
                0,
                2000,
                50,
                "play.fade_time",
                Some(Box::new(|v| format!("{} ms", v))),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_continue_on_switch,
            toggle_config(
                c,
                "pb_continue",
                cfg.play.continue_when_switch_playlist,
                "play.continue_when_switch_playlist",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_system_media,
            toggle_config(
                c,
                "pb_sys_media",
                cfg.play.use_system_media_controls,
                "play.use_system_media_controls",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_remember_pos,
            toggle_config(
                c,
                "pb_remember_pos",
                cfg.play.remember_last_position,
                "play.remember_last_position",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_default_volume,
            slider_config(
                c,
                "pb_vol",
                cfg.play.default_volume,
                0,
                100,
                5,
                "play.default_volume",
                Some(Box::new(|v| format!("{}%", v))),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_volume_step,
            slider_config(
                c,
                "pb_vol_step",
                cfg.play.volume_step,
                1,
                10,
                1,
                "play.volume_step",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_merge_versions,
            toggle_config(
                c,
                "play_merge",
                cfg.play.merge_song_different_versions,
                "play.merge_song_different_versions",
                None,
                cx,
            ),
        ),
        // Group 2: Playback Kernel
        section_title(c, tr.settings_section_play_kernel),
        setting_row(
            c,
            tr.settings_label_kernel,
            h_flex()
                .gap_2()
                .child(radio_config(
                    c,
                    "pb_bass",
                    cfg.play.engine == "bass",
                    "BASS",
                    "play.engine",
                    "bass",
                    cx,
                ))
                .child(radio_config(
                    c,
                    "pb_mci",
                    cfg.play.engine == "mci",
                    "MCI",
                    "play.engine",
                    "mci",
                    cx,
                ))
                .child(radio_config(
                    c,
                    "pb_ffmpeg",
                    cfg.play.engine == "ffmpeg",
                    "FFMPEG",
                    "play.engine",
                    "ffmpeg",
                    cx,
                ))
                .child(radio_config(
                    c,
                    "pb_rodio",
                    cfg.play.engine == "rodio",
                    "Rodio",
                    "play.engine",
                    "rodio",
                    cx,
                ))
                .child(radio_config(
                    c,
                    "pb_symphonia",
                    cfg.play.engine == "symphonia",
                    "Symphonia",
                    "play.engine",
                    "symphonia",
                    cx,
                ))
                .into_any_element(),
        ),
        // Group 3: Playback Device
        section_title(c, tr.settings_section_play_device),
        setting_row(
            c,
            tr.settings_option_default_device,
            dropdown_config(
                c,
                "pb_device",
                &cfg.play.output_device,
                &[("", tr.settings_option_default_device)],
                "play.output_device",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_replaygain,
            dropdown_config(
                c,
                "pb_rg",
                &cfg.play.replaygain,
                &[
                    ("off", tr.settings_option_replaygain_off),
                    ("track", "Track"),
                    ("album", "Album"),
                    ("auto", tr.settings_option_replaygain_auto),
                ],
                "play.replaygain",
                cx,
            ),
        ),
    ]
}

// ---------------------------------------------------------------------------
// Hotkey settings
// ---------------------------------------------------------------------------
pub(super) fn render_hotkeys_settings(
    tr: &Tr,
    c: &UiColors,
    cx: &mut Context<crate::gui::MusicPlayer>,
) -> Vec<AnyElement> {
    let cfg = crate::config::Config::load();
    let hotkeys = [
        (tr.hotkey_play_pause, "Space"),
        (tr.hotkey_stop, "Ctrl+S"),
        (tr.hotkey_forward, "Ctrl+Shift+Right"),
        (tr.hotkey_rewind, "Ctrl+Shift+Left"),
        (tr.hotkey_prev, "Ctrl+Left"),
        (tr.hotkey_next, "Ctrl+Right"),
        (tr.hotkey_vol_up, "Ctrl+Up"),
        (tr.hotkey_vol_down, "Ctrl+Down"),
        (tr.hotkey_exit, "Alt+F4"),
        (tr.hotkey_show_hide, "Ctrl+H"),
        (tr.hotkey_desktop_lyric, "Ctrl+L"),
        (tr.hotkey_favourite, "Ctrl+D"),
    ];
    let mut children = vec![
        section_title(c, tr.settings_section_hotkeys),
        setting_row(
            c,
            tr.settings_hk_enable,
            toggle_config(
                c,
                "hk_enabled",
                cfg.hotkey.enabled,
                "hotkey.enabled",
                None,
                cx,
            ),
        ),
        section_title(c, tr.settings_label_hotkey_func_shortcut),
    ];
    // Table header
    children.push(
        h_flex()
            .w_full()
            .h(px(24.0))
            .items_center()
            .px_4()
            .child(
                div()
                    .w(px(200.0))
                    .text_size(px(11.0))
                    .text_color(c.text_title)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr.hotkey_function),
            )
            .child(
                div()
                    .flex_grow()
                    .text_size(px(11.0))
                    .text_color(c.text_title)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr.hotkey_shortcut),
            )
            .into_any_element(),
    );
    for (func, key) in &hotkeys {
        children.push(
            h_flex()
                .w_full()
                .h(px(24.0))
                .items_center()
                .px_4()
                .border_b(px(1.0))
                .border_color(c.border)
                .child(
                    div()
                        .w(px(200.0))
                        .text_size(px(12.0))
                        .text_color(c.text)
                        .child(*func),
                )
                .child(
                    div()
                        .flex_grow()
                        .text_size(px(12.0))
                        .text_color(c.accent)
                        .child(*key),
                )
                .into_any_element(),
        );
    }
    children
}

// ---------------------------------------------------------------------------
// Media library settings
// ---------------------------------------------------------------------------
pub(super) fn render_media_lib_settings(
    tr: &Tr,
    c: &UiColors,
    cx: &mut Context<crate::gui::MusicPlayer>,
) -> Vec<AnyElement> {
    let cfg = crate::config::Config::load();
    let lib = crate::media::MediaLib::load();

    let mut children = vec![
        // Group 1: Media Library Options
        section_title(c, tr.settings_section_ml_options),
        setting_row(
            c,
            tr.settings_label_disable_delete,
            toggle_config(
                c,
                "ml_no_delete",
                cfg.media_lib.disable_disk_delete,
                "media_lib.disable_disk_delete",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_merge_single,
            toggle_config(
                c,
                "ml_merge_single",
                cfg.media_lib.merge_single_category,
                "media_lib.merge_single_category",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_min_duration,
            slider_config(
                c,
                "ml_min_dur",
                cfg.media_lib.min_duration_secs as u32,
                0,
                300,
                5,
                "media_lib.min_duration_secs",
                Some(Box::new(|v| {
                    tr.settings_unit_seconds.replace("{}", &v.to_string())
                })),
                cx,
            ),
        ),
        // Group 2: Media Library Update Options
        section_title(c, tr.settings_section_ml_update),
        setting_row(
            c,
            tr.settings_label_remove_missing,
            toggle_config(
                c,
                "ml_remove_missing",
                cfg.media_lib.remove_missing_files,
                "media_lib.remove_missing_files",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_auto_scan,
            toggle_config(
                c,
                "ml_autoscan",
                cfg.media_lib.auto_scan,
                "media_lib.auto_scan",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_force_reload,
            Button::new("ml_reload")
                .label(tr.settings_btn_force_reload)
                .compact()
                .ghost()
                .on_click(|_, _, _| {
                    crate::runtime().spawn_blocking(|| {
                        let cfg = crate::config::Config::load();
                        let mut lib = crate::media::MediaLib::load();
                        for dir in &cfg.media_lib.media_dirs {
                            if let Ok(entries) = crate::media::scan_directory(dir, true, None) {
                                for e in entries {
                                    lib.upsert(e);
                                }
                            }
                        }
                        let _ = lib.save();
                    });
                })
                .into_any_element(),
        ),
        // Group 3: Media Library Directories
        section_title(c, tr.settings_section_ml_dirs),
    ];

    let entity = cx.entity().downgrade();
    for (i, dir) in cfg.media_lib.media_dirs.iter().enumerate() {
        let dir_clone = dir.clone();
        let btn_id: SharedString = format!("ml_del_{}", i).into();
        let cfg_dirs = cfg.media_lib.media_dirs.clone();
        let ent = entity.clone();
        children.push(
            h_flex()
                .w_full()
                .h(px(28.0))
                .items_center()
                .gap_2()
                .px_4()
                .child(
                    div()
                        .w(px(20.0))
                        .text_size(px(11.0))
                        .text_color(c.text_dim)
                        .child(format!("{}", i + 1)),
                )
                .child(
                    div()
                        .flex_grow()
                        .text_size(px(12.0))
                        .text_color(c.text)
                        .child(dir_clone.clone()),
                )
                .child(
                    Button::new(btn_id)
                        .label(tr.settings_btn_delete)
                        .compact()
                        .ghost()
                        .on_click(move |_, _, cx| {
                            let new_dirs: Vec<String> = cfg_dirs
                                .iter()
                                .filter(|d| **d != dir_clone)
                                .cloned()
                                .collect();
                            let _ = crate::config::Config::set(
                                "media_lib.media_dirs",
                                &new_dirs.join(","),
                            );
                            let _ = ent.update(cx, |_, cx| cx.notify());
                        })
                        .into_any_element(),
                )
                .into_any_element(),
        );
    }

    children.push(setting_row(
        c,
        tr.settings_label_add_dir,
        Button::new("ml_add")
            .label(tr.settings_btn_add)
            .compact()
            .ghost()
            .on_click({
                let ent = entity.clone();
                move |_, _, cx| {
                    crate::gui::run_blocking_dialog_app(
                        cx,
                        &ent,
                        || rfd::FileDialog::new().pick_folder(),
                        |dir, _this, cx| {
                            if let Some(dir) = dir {
                                let mut cfg = crate::config::Config::load();
                                let path = dir.to_string_lossy().to_string();
                                if !cfg.media_lib.media_dirs.iter().any(|d| d == &path) {
                                    cfg.media_lib.media_dirs.push(path);
                                    let _ = crate::config::Config::set(
                                        "media_lib.media_dirs",
                                        &cfg.media_lib.media_dirs.join(","),
                                    );
                                }
                                cx.notify();
                            }
                        },
                    );
                }
            })
            .into_any_element(),
    ));

    children.push(section_title(c, tr.settings_section_data_mgmt));
    children.push(setting_row(
        c,
        tr.settings_label_media_count,
        txt(
            &tr.settings_label_media_count
                .replace("{}", &lib.entries.len().to_string()),
            12.0,
            c.accent,
        )
        .into_any_element(),
    ));

    children
}

// ---------------------------------------------------------------------------
// Lyrics settings
// ---------------------------------------------------------------------------
pub(super) fn render_lyrics_settings(
    tr: &Tr,
    c: &UiColors,
    cx: &mut Context<crate::gui::MusicPlayer>,
) -> Vec<AnyElement> {
    let cfg = crate::config::Config::load();
    vec![
        // Group 1: Lyric Options
        section_title(c, tr.settings_section_lyric_options),
        setting_row(
            c,
            tr.settings_label_inner_lyric,
            toggle_config(
                c,
                "ly_inner",
                cfg.lyric.use_inner_lyric_first,
                "lyric.use_inner_lyric_first",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_fuzzy_match,
            toggle_config(
                c,
                "ly_fuzzy",
                cfg.lyric.fuzzy_match,
                "lyric.fuzzy_match",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.menu_show_translation,
            toggle_config(
                c,
                "ly_translate",
                cfg.lyric.show_translate,
                "lyric.show_translate",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_show_info_when_none,
            toggle_config(
                c,
                "ly_show_info",
                cfg.lyric.show_song_info_when_no_lyric,
                "lyric.show_song_info_when_no_lyric",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_lyric_folder,
            txt(".\\lyrics\\", 12.0, c.accent).into_any_element(),
        ),
        setting_row(
            c,
            tr.settings_label_lyric_adjust,
            dropdown_config(
                c,
                "ly_adjust",
                &cfg.lyric.after_adjust,
                &[
                    ("ask", tr.settings_option_adjust_ask),
                    ("auto_save", tr.settings_option_adjust_save),
                    ("discard", tr.settings_option_adjust_discard),
                ],
                "lyric.after_adjust",
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_karaoke,
            toggle_config(c, "ly_karaoke", cfg.lyric.karaoke_display, "lyric.karaoke_display", None, cx),
        ),
        setting_row(
            c,
            tr.settings_label_hide_empty,
            toggle_config(c, "ly_no_empty", cfg.lyric.hide_empty_lines, "lyric.hide_empty_lines", None, cx),
        ),
        // Group 2: Window Lyrics
        section_title(c, tr.settings_section_window_lyric),
        setting_row(
            c,
            tr.settings_label_line_spacing,
            slider_config(
                c,
                "ly_line_spacing",
                cfg.lyric.line_spacing,
                0,
                20,
                1,
                "lyric.line_spacing",
                Some(Box::new(|v| format!("{}px", v))),
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_alignment,
            dropdown_config(
                c,
                "ly_align",
                &cfg.lyric.alignment,
                &[
                    ("auto", tr.settings_option_align_auto),
                    ("left", tr.settings_option_align_left),
                    ("center", tr.settings_option_align_center),
                    ("right", tr.settings_option_align_right),
                ],
                "lyric.alignment",
                cx,
            ),
        ),
        // Group 3: Desktop Lyrics
        section_title(c, tr.settings_section_desktop_lyric),
        setting_row(
            c,
            tr.settings_label_show_desktop_lyric,
            toggle_config(c, "ly_desktop_show", cfg.desktop_lyric.show, "desktop_lyric.show", None, cx),
        ),
        setting_row(
            c,
            tr.settings_label_hide_when_none,
            toggle_config(
                c,
                "ly_desktop_hide_no",
                cfg.desktop_lyric.hide_when_no_lyric,
                "desktop_lyric.hide_when_no_lyric",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_hide_when_paused,
            toggle_config(
                c,
                "ly_desktop_hide_pause",
                cfg.desktop_lyric.hide_when_paused,
                "desktop_lyric.hide_when_paused",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_lock_desktop,
            toggle_config(
                c,
                "ly_desktop_lock",
                cfg.desktop_lyric.locked,
                "desktop_lyric.locked",
                None,
                cx,
            ),
        ),
        setting_row(
            c,
            tr.settings_label_double_line,
            toggle_config(
                c,
                "ly_desktop_double",
                cfg.desktop_lyric.double_line,
                "desktop_lyric.double_line",
                None,
                cx,
            ),
        ),
    ]
}

