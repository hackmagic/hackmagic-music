//! 菜单模块：菜单栏与各下拉菜单的渲染（从 gui/mod.rs 拆出）。
//!
//! 这些函数只做 menu bar / dropdown 的 UI 组装，状态与业务逻辑仍在 MusicPlayer。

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
}

mod file_playback;
mod lyric;
mod playlist;
mod view_tools_help;

