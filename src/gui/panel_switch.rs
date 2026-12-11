//! 面板切换：根据 ACTIVE_PANEL 渲染媒体库/均衡器/搜索/文件浏览器/歌词编辑/歌词下载/设置/在线源。

use super::*;

impl MusicPlayer {
    pub(super) fn render_active_panel(
        &mut self,
        tr: &Tr,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let active_panel = Panel::from_u8(ACTIVE_PANEL.load(Ordering::Relaxed));
        match active_panel {
            Panel::MediaLib => {
                let colours = self.colours.clone();
                Some(self.render_media_lib_panel(&colours, window, cx).into_any_element())
            }
            Panel::Equalizer => {
                let colours = self.colours.clone();
                Some(self.render_equalizer_panel(&colours, window, cx).into_any_element())
            }
            Panel::Search => {
                let search_query = self.search_input.read(cx).value().to_string();
                let c = &self.colours;
                Some(
                    crate::gui::dialogs::render_search_panel(
                        tr,
                        c,
                        &search_query,
                        &self.search_input,
                        self.player.clone(),
                        window,
                        cx,
                    )
                    .into_any_element(),
                )
            }
            Panel::FileBrowser => {
                let colours = self.colours.clone();
                Some(self.render_file_browser(&colours, window, cx).into_any_element())
            }
            Panel::LyricEditor => {
                let colours = self.colours.clone();
                Some(
                    self.render_lyric_editor_panel(&colours, window, cx)
                        .into_any_element(),
                )
            }
            Panel::LyricDownload => {
                let colours = self.colours.clone();
                Some(
                    self.render_lyric_download_panel(&colours, window, cx)
                        .into_any_element(),
                )
            }
            Panel::Settings => {
                let c = &self.colours;
                Some(
                    crate::gui::dialogs::render_settings_panel(
                        tr,
                        c,
                        self.settings_tab,
                        window,
                        cx,
                    )
                    .into_any_element(),
                )
            }
            Panel::OnlineSources => {
                let colours = self.colours.clone();
                Some(
                    self.render_online_sources_panel(&colours, tr, window, cx)
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }
}

