//! 搜索面板：输入框 + 结果列表。
//!
//! 从 gui/dialogs.rs 拆出。

use super::*;

/// Render the search panel with an editable search input field.
pub fn render_search_panel(
    tr: &Tr,
    c: &UiColors,
    query: &str,
    search_input: &Entity<InputState>,
    player: std::sync::Arc<crate::core::player::Player>,
    _window: &mut Window,
    _cx: &mut Context<crate::gui::MusicPlayer>,
) -> impl IntoElement {
    let results = if query.trim().is_empty() {
        vec![]
    } else {
        let lib = crate::media::MediaLib::load();
        lib.search(query)
            .iter()
            .map(|e| SearchResult {
                title: e.title.clone(),
                artist: e.artist.clone(),
                _album: e.album.clone(),
                path: e.file_path.clone(),
            })
            .collect()
    };

    v_flex()
        .flex_grow()
        .h_full()
        .bg(c.bg)
        // Header with search input
        .child(
            h_flex()
                .items_center()
                .w_full()
                .px_4()
                .py_2()
                .bg(c.control_bar_bg)
                .gap_2()
                .child(txt(tr.menu_find, 14.0, c.text_title))
                .child(
                    h_flex()
                        .flex_grow()
                        .h(px(24.0))
                        .bg(c.panel)
                        .rounded(px(4.0))
                        .px_2()
                        .child(Input::new(search_input).w_full()),
                )
                .child(txt(&format!("{}", results.len()), 11.0, c.text_dim)),
        )
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .children(results.iter().enumerate().map(|(i, r)| {
                    let is_even = i % 2 == 0;
                    let bg = if is_even {
                        c.playlist_item
                    } else {
                        c.playlist_item_hover
                    };
                    let title = if r.title.is_empty() {
                        r.path.clone()
                    } else {
                        r.title.clone()
                    };
                    let path = r.path.clone();
                    let p_click = player.clone();
                    let p_menu = player.clone();
                    h_flex()
                        .w_full()
                        .h(px(28.0))
                        .px_4()
                        .gap_3()
                        .bg(bg)
                        .hover(|s| s.bg(c.playlist_item_selected))
                        .items_center()
                        .cursor(gpui::CursorStyle::PointingHand)
                        .child(txt(&title, 11.0, c.text))
                        .child(div().flex_grow())
                        .child(txt(&r.artist, 10.0, c.text_dim))
                        .on_mouse_up(gpui::MouseButton::Left, {
                            let path2 = path.clone();
                            move |_, _, _| {
                                let p2 = p_click.clone();
                                let path3 = path2.clone();
                                crate::runtime().spawn_blocking(move || {
                                    let _ = p2.play_file(&path3);
                                });
                            }
                        })
                        .context_menu({
                            let s_play = tr.ctrl_toggle_play;
                            let s_add = tr.menu_add_to_playlist;
                            let s_open = tr.menu_open_file_location;
                            let s_copy = tr.menu_copy_path;
                            move |menu, _w, _cx| {
                                let p_play = path.clone();
                                let p_open = path.clone();
                                let p_add = path.clone();
                                let p_copy = path.clone();
                                let p_play2 = p_menu.clone();
                                let p_menu_add = p_menu.clone();
                                menu.item(PopupMenuItem::new(s_play).on_click(move |_, _, _| {
                                    let p = p_play2.clone();
                                    let path = p_play.clone();
                                    crate::runtime().spawn_blocking(move || {
                                        let _ = p.play_file(&path);
                                    });
                                }))
                                .item(PopupMenuItem::new(s_add).on_click(move |_, _, _| {
                                    let p = p_menu_add.clone();
                                    let path = p_add.clone();
                                    let mut pl = p.playlist_mut();
                                    pl.add_track(crate::core::playlist::Track::new(&path));
                                }))
                                .separator()
                                .item(PopupMenuItem::new(s_open).on_click(move |_, _, _| {
                                    let path = std::path::Path::new(&p_open);
                                    if let Some(_parent) = path.parent() {
                                        #[cfg(windows)]
                                        {
                                            let _ = std::process::Command::new("explorer")
                                                .arg("/select,")
                                                .arg(&p_open)
                                                .spawn();
                                        }
                                        #[cfg(not(windows))]
                                        {
                                            let _ = std::process::Command::new("xdg-open")
                                                .arg(&p_open)
                                                .spawn();
                                        }
                                    }
                                    tracing::info!("[Search] 打开文件位置: {}", p_open);
                                }))
                                .item(
                                    PopupMenuItem::new(s_copy).on_click(move |_, _, _| {
                                        crate::gui::copy_text_to_clipboard(&p_copy);
                                    }),
                                )
                            }
                        })
                })),
        )
}

struct SearchResult {
    title: String,
    artist: String,
    _album: String,
    path: String,
}

