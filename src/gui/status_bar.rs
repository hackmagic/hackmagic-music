//! 主窗口底部状态栏（从 gui/main_view.rs 拆出）。

use super::*;

impl MusicPlayer {
    pub(super) fn render_status_bar(
        &self,
        c: &UiColors,
        tr: &Tr,
        track_count: usize,
    ) -> AnyElement {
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
            )
            .into_any_element()
    }
}
