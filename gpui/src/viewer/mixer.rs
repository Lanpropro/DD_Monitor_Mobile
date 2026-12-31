use super::*;
use crate::audio::AudioAction as Mix;

impl Viewer {
    pub(super) fn mixer(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let audio = &self.wall.audio;
        let panel_width = (width - 32.).min(704.);
        let mut rooms: Vec<_> = self
            .wall
            .slots
            .iter()
            .enumerate()
            .take(self.wall.rectangles(self.wall.preset).len())
            .filter_map(|(i, p)| p.filter(|p| !p.missing).map(|room| (i, room)))
            .collect();
        rooms.sort_by_key(|(i, _)| Some(*i) != self.wall.selected);

        let chip = |title: &str, w: f32, on: bool, action: Mix| {
            tap(
                surface()
                    .w(px(w))
                    .h(px(44.))
                    .bg(rgb(if on { t.selected } else { t.rail }))
                    .child(label(
                        title.to_owned(),
                        14.,
                        if on { t.accent } else { t.text },
                    )),
                Action::Audio(action),
                cx,
            )
        };
        let header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(44.))
            .gap(px(12.))
            .child(t.heading("混音"))
            .child(label(
                if self.wall.fullscreen {
                    "全屏仅输出当前房间"
                } else if audio.solo.is_some() {
                    "临时独听中"
                } else {
                    "直播墙"
                },
                14.,
                t.muted,
            ))
            .child(div().flex_1())
            .child(tap(
                surface()
                    .size(px(44.))
                    .rounded_full()
                    .bg(rgb(t.card))
                    .child(icon("close", 18., t.text)),
                Action::Dismiss,
                cx,
            ));
        let options = div()
            .flex()
            .w_full()
            .gap(px(8.))
            .flex_wrap()
            .child(chip("独占声音", 96., audio.exclusive, Mix::Exclusive))
            .child(chip("声音跟随画面", 120., audio.follow, Mix::Follow))
            .child(chip(
                if audio.silent {
                    "恢复声音"
                } else {
                    "全部静音"
                },
                96.,
                audio.silent,
                Mix::Silence,
            ))
            .child(chip(
                &format!("切页 · {}", audio.page.label()),
                148.,
                false,
                Mix::NextPage,
            ));
        let row_height = if panel_width < 560. { 110. } else { 64. };
        let room_height = (rooms.len().max(1) as f32 * row_height)
            .min((height - if panel_width < 540. { 252. } else { 200. }).max(80.));
        let mut rows = div()
            .id("mixer-rows")
            .overflow_y_scroll()
            .w_full()
            .h(px(room_height))
            .flex()
            .flex_col();
        if rooms.is_empty() {
            rows = rows.child(label("直播墙暂无房间", 15., t.muted).h_full());
        }
        for (i, room) in rooms {
            let track = audio.tracks[i];
            let selected = self.wall.selected == Some(i);
            let level = track.volume;
            let controls = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(chip(
                    "−",
                    44.,
                    false,
                    Mix::Volume(i, level.saturating_sub(10)),
                ))
                .child(label(format!("{level}%"), 15., t.text).w(px(48.)))
                .child(chip("+", 44., false, Mix::Volume(i, (level + 10).min(100))))
                .child(chip(track.channel.label(), 76., false, Mix::Channel(i)))
                .child(chip(
                    if track.muted { "已静音" } else { "有声" },
                    72.,
                    track.muted,
                    Mix::Mute(i),
                ))
                .child(chip(
                    if audio.solo == Some(i) {
                        "退出独听"
                    } else {
                        "独听"
                    },
                    84.,
                    audio.solo == Some(i),
                    Mix::Solo(i),
                ));
            let row = div()
                .flex()
                .items_center()
                .w_full()
                .h(px(row_height))
                .flex_shrink_0()
                .gap(px(6.))
                .px(px(12.))
                .bg(rgb(t.card))
                .border_b_1()
                .border_color(rgb(t.line))
                .when(panel_width < 560., |r| r.flex_col().justify_center())
                .child(
                    label(
                        format!("{} · {}", i + 1, self.room_name(&room)),
                        15.,
                        if selected { t.accent } else { t.text },
                    )
                    .justify_start()
                    .min_w_0()
                    .overflow_hidden()
                    .when(panel_width >= 560., |v| v.flex_1()),
                )
                .child(controls);
            rows = rows.child(row);
        }

        let panel = div()
            .w(px(panel_width))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(20.))
            .bg(rgb(t.bg))
            .border_1()
            .border_color(rgb(t.line))
            .child(header)
            .child(options)
            .child(rows);
        tap(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00000094))
                .child(tap(panel, Action::Stay, cx)),
            Action::Dismiss,
            cx,
        )
    }
}
