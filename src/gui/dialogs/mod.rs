//! GPUI-based dialog panels: Settings, About, Search.
//! Replaces the legacy bevy-ECS settings.rs.

use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_component::{h_flex, v_flex};

use crate::gui::i18n::Tr;
use crate::gui::layout::txt;
use crate::gui::theme::UiColors;
use gpui_component::scroll::ScrollableElement;


mod search;
mod settings;

use settings::*;

pub use search::render_search_panel;

/// Settings dialog tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Playback,
    Hotkeys,
    MediaLib,
    Lyrics,
}

/// Render the settings panel with tab navigation.
pub fn render_settings_panel(
    tr: &Tr,
    c: &UiColors,
    active_tab: SettingsTab,
    _window: &mut Window,
    cx: &mut Context<super::MusicPlayer>,
) -> impl IntoElement {
    let entity = cx.entity().downgrade();

    let build_tab_btn = |label: &'static str, id: &'static str, tab: SettingsTab| {
        let is_active = active_tab == tab;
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
        let text_color = if is_active { c.bg } else { c.text };
        let entity_clone = entity.clone();
        Button::new(id)
            .label(label)
            .ghost()
            .px_3()
            .py_1()
            .text_size(px(11.0))
            .text_color(text_color)
            .bg(bg)
            .on_click(move |_, _, cx| {
                let _ = entity_clone.update(cx, |this, _cx| {
                    this.settings_tab = tab;
                });
            })
    };

    let content: Vec<AnyElement> = match active_tab {
        SettingsTab::Lyrics => render_lyrics_settings(tr, c, cx),
        SettingsTab::Appearance => render_appearance_settings(tr, c, cx),
        SettingsTab::General => render_general_settings(tr, c, cx),
        SettingsTab::Playback => render_playback_settings(tr, c, cx),
        SettingsTab::MediaLib => render_media_lib_settings(tr, c, cx),
        SettingsTab::Hotkeys => render_hotkeys_settings(tr, c, cx),
    };

    v_flex()
        .flex_grow()
        .h_full()
        .bg(c.bg)
        // Title bar
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .w_full()
                .px_4()
                .py_2()
                .bg(c.control_bar_bg)
                .child(txt(tr.settings_title, 14.0, c.text_title)),
        )
        // Tab bar
        .child(
            h_flex()
                .w_full()
                .px_4()
                .py_1()
                .gap_1()
                .bg(c.panel_alt)
                .border_b(px(1.0))
                .border_color(c.border)
                .items_center()
                .child(build_tab_btn(
                    tr.settings_tab_lyrics,
                    "set_tab_lyrics",
                    SettingsTab::Lyrics,
                ))
                .child(build_tab_btn(
                    tr.settings_tab_appearance,
                    "set_tab_appearance",
                    SettingsTab::Appearance,
                ))
                .child(build_tab_btn(
                    tr.settings_tab_general,
                    "set_tab_general",
                    SettingsTab::General,
                ))
                .child(build_tab_btn(
                    tr.settings_tab_playback,
                    "set_tab_playback",
                    SettingsTab::Playback,
                ))
                .child(build_tab_btn(
                    tr.settings_tab_media_lib,
                    "set_tab_medialib",
                    SettingsTab::MediaLib,
                ))
                .child(build_tab_btn(
                    tr.settings_tab_hotkeys,
                    "set_tab_hotkeys",
                    SettingsTab::Hotkeys,
                )),
        )
        // Content (scrollable)
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .p_4()
                .gap_2()
                .overflow_y_scrollbar()
                .children(content),
        )
        // Bottom button bar
        .child(
            h_flex()
                .w_full()
                .justify_end()
                .px_4()
                .py_2()
                .gap_2()
                .border_t(px(1.0))
                .border_color(c.border)
                .child({
                    let e = entity.clone();
                    Button::new("btn_ok")
                        .label(tr.settings_btn_ok)
                        .compact()
                        .on_click(move |_, _, cx| {
                            let _ = e.update(cx, |this, cx| {
                                this.modal = None;
                                super::ACTIVE_PANEL.store(0, std::sync::atomic::Ordering::Relaxed);
                                cx.notify();
                            });
                        })
                })
                .child({
                    let e = entity.clone();
                    Button::new("btn_cancel")
                        .label(tr.settings_btn_cancel)
                        .compact()
                        .ghost()
                        .on_click(move |_, _, cx| {
                            let _ = e.update(cx, |this, cx| {
                                this.modal = None;
                                super::ACTIVE_PANEL.store(0, std::sync::atomic::Ordering::Relaxed);
                                cx.notify();
                            });
                        })
                })
                .child({
                    let e = entity.clone();
                    Button::new("btn_apply")
                        .label(tr.settings_btn_apply)
                        .compact()
                        .ghost()
                        .on_click(move |_, _, cx| {
                            // Settings already take effect immediately; just refresh the view.
                            let _ = e.update(cx, |_, cx| cx.notify());
                        })
                }),
        )
}

fn section_title(c: &UiColors, label: &str) -> AnyElement {
    div()
        .w_full()
        .mt_2()
        .text_size(px(13.0))
        .text_color(c.text_title)
        .font_weight(FontWeight::SEMIBOLD)
        .child(label.to_string())
        .into_any_element()
}

fn setting_row(c: &UiColors, label: &str, control: AnyElement) -> AnyElement {
    h_flex()
        .w_full()
        .min_h(px(28.0))
        .items_center()
        .gap_3()
        .child(
            div()
                .w(px(160.0))
                .flex_shrink_0()
                .text_size(px(11.0))
                .text_color(c.text)
                .child(label.to_string()),
        )
        .child(control)
        .into_any_element()
}

/// Callback invoked when a settings toggle changes.
type ToggleCallback = Box<
    dyn Fn(bool, &mut super::MusicPlayer, &mut Window, &mut Context<super::MusicPlayer>) + 'static,
>;

/// Callback that formats a numeric setting value for display.
type LabelFn = Box<dyn Fn(u32) -> String + 'static>;

/// Create a toggle button that reads/writes a boolean config key.
#[allow(clippy::too_many_arguments)]
fn toggle_config(
    c: &UiColors,
    id: &'static str,
    enabled: bool,
    config_key: &'static str,
    on_toggled: Option<ToggleCallback>,
    cx: &mut Context<super::MusicPlayer>,
) -> AnyElement {
    let entity = cx.entity().downgrade();
    let bg = if enabled {
        c.accent.opacity(0.15)
    } else {
        Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.0,
        }
    };
    let border_color = if enabled { c.accent } else { c.border };
    Button::new(id)
        .label(if enabled { "✓" } else { "✖" })
        .compact()
        .ghost()
        .text_size(px(11.0))
        .h(px(20.0))
        .min_w(px(28.0))
        .bg(bg)
        .border_1()
        .border_color(border_color)
        .rounded(px(4.0))
        .on_click(move |_, _window, cx| {
            let new_val = !enabled;
            let _ = crate::config::Config::set(config_key, if new_val { "true" } else { "false" });
            if let Some(ref callback) = on_toggled {
                let _ = entity.update(cx, |this, cx| {
                    (callback)(new_val, this, _window, cx);
                });
            } else {
                let _ = entity.update(cx, |_, cx| {
                    cx.notify();
                });
            }
        })
        .into_any_element()
}

/// A horizontal slider that reads/writes a numeric config key.
#[allow(clippy::too_many_arguments)]
fn slider_config(
    c: &UiColors,
    id: &'static str,
    value: u32,
    min: u32,
    max: u32,
    step: u32,
    config_key: &'static str,
    label_fn: Option<LabelFn>,
    cx: &mut Context<super::MusicPlayer>,
) -> AnyElement {
    let display = if let Some(ref f) = label_fn {
        f(value)
    } else {
        value.to_string()
    };
    // Guard against a stale config value outside [min, max] (u32 underflow /
    // division by zero when computing the fill width).
    let v = value.clamp(min, max);
    let fill_width = if max > min {
        (v - min) as f32 / (max - min) as f32 * 120.0
    } else {
        0.0
    };
    let entity = cx.entity().downgrade();
    h_flex()
        .items_center()
        .gap_2()
        .child({
            let e = entity.clone();
            let key = config_key;
            let k2 = key;
            Button::new((id, 0u64))
                .label("−")
                .compact()
                .ghost()
                .on_click(move |_, _, cx| {
                    let new_val = value.saturating_sub(step).max(min);
                    let _ = crate::config::Config::set(k2, &new_val.to_string());
                    let _ = e.update(cx, |_, cx| cx.notify());
                })
        })
        .child(
            div()
                .w(px(120.0))
                .h(px(6.0))
                .rounded(px(3.0))
                .bg(c.border)
                .child(
                    div()
                        .h(px(6.0))
                        .rounded(px(3.0))
                        .bg(c.accent)
                        .w(px(fill_width)),
                ),
        )
        .child({
            let e = entity.clone();
            let key = config_key;
            Button::new((id, 1u64))
                .label("+")
                .compact()
                .ghost()
                .on_click(move |_, _, cx| {
                    let new_val = (value + step).min(max);
                    let _ = crate::config::Config::set(key, &new_val.to_string());
                    let _ = e.update(cx, |_, cx| cx.notify());
                })
        })
        .child(
            div()
                .text_size(px(11.0))
                .text_color(c.text_dim)
                .child(display),
        )
        .into_any_element()
}

/// A radio button group item that writes a string config value.
fn radio_config(
    c: &UiColors,
    id: &'static str,
    selected: bool,
    label: &'static str,
    config_key: &'static str,
    config_value: &'static str,
    cx: &mut Context<super::MusicPlayer>,
) -> AnyElement {
    let entity = cx.entity().downgrade();
    Button::new(id)
        .label(if selected { "●" } else { "○" })
        .compact()
        .ghost()
        .on_click(move |_, _, cx| {
            let _ = crate::config::Config::set(config_key, config_value);
            let _ = entity.update(cx, |_, cx| cx.notify());
        })
        .child(txt(
            label,
            12.0,
            if selected { c.text_title } else { c.text },
        ))
        .into_any_element()
}

/// A dropdown selector that reads/writes a string config key.
fn dropdown_config(
    _c: &UiColors,
    _id: &'static str,
    current: &str,
    options: &[(&'static str, &'static str)],
    config_key: &'static str,
    cx: &mut Context<super::MusicPlayer>,
) -> AnyElement {
    let entity = cx.entity().downgrade();
    let current_label = options
        .iter()
        .find(|(v, _)| *v == current)
        .map(|(_, l)| l.to_string())
        .unwrap_or_else(|| current.to_string());
    let entity_clone = entity.clone();
    let key = config_key.to_string();
    let current_owned = current.to_string();
    let options_owned: Vec<(String, String)> = options
        .iter()
        .map(|(v, l)| (v.to_string(), l.to_string()))
        .collect();
    let btn_id: SharedString = format!("dd_{}", config_key).into();
    Button::new(btn_id)
        .label(current_label)
        .compact()
        .ghost()
        .bg(Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.1,
            a: 0.5,
        })
        .on_click(move |_, _, cx| {
            let current_idx = options_owned
                .iter()
                .position(|(v, _)| *v == current_owned)
                .unwrap_or(0);
            let next_idx = (current_idx + 1) % options_owned.len();
            let new_val = options_owned[next_idx].0.clone();
            let _ = crate::config::Config::set(&key, &new_val);
            // For language switching, update the global language atom
            if key == "general.language" {
                let lang = match new_val.as_str() {
                    "en" => crate::gui::i18n::Lang::EnUs,
                    _ => crate::gui::i18n::Lang::ZhCn,
                };
                crate::gui::i18n::set_global_lang(lang);
            }
            let _ = entity_clone.update(cx, |_, cx| cx.notify());
        })
        .into_any_element()
}


/// Render the about dialog.
pub fn render_about_dialog(tr: &Tr, c: &UiColors) -> impl IntoElement {
    v_flex()
        .items_center()
        .justify_center()
        .flex_grow()
        .h_full()
        .bg(c.bg)
        .gap_3()
        .child(
            div()
                .w(px(64.0))
                .h(px(64.0))
                .rounded(px(16.0))
                .bg(c.accent)
                .flex()
                .items_center()
                .justify_center()
                .child(txt("♪", 28.0, gpui::white())),
        )
        .child(txt("HackMagic Music Player", 18.0, c.text_title))
        .child(txt(tr.about_version, 12.0, c.text_dim))
        .child(txt(tr.about_tagline, 11.0, c.text_dim))
        .child(
            div()
                .mt_4()
                .text_size(px(11.0))
                .text_color(c.text_dim)
                .child(tr.about_original),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(c.text_dim)
                .child(tr.about_platforms),
        )
        .child(
            div()
                .mt_4()
                .text_size(px(10.0))
                .text_color(c.text_dim)
                .child(tr.about_copyright),
        )
}

