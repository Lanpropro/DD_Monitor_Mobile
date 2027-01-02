use super::*;
use crate::audio::AudioAction as Mix;

// Reserving a second line for the controls keeps all five actions reachable on
// narrow panels. Only the list scrolls; global controls and close stay put.
fn mixer_dimensions(width: f32, height: f32, count: usize) -> (f32, bool, f32, f32) {
    let panel = (width - if width < 400. { 16. } else { 32. }).min(704.);
    let compact = panel < 560.;
    let row = if compact { 108. } else { 72. };
    let reserved = if compact { 206. } else { 170. };
    let rows = (count.max(1) as f32 * row).min((height - reserved).max(row));
    (panel, compact, row, rows)
}

impl Viewer {
    pub(super) fn mixer(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let audio = &self.wall.audio;
        let mut rooms: Vec<_> = self
            .wall
            .slots
            .iter()
            .enumerate()
            .take(self.wall.rectangles(self.wall.preset).len())
            .filter_map(|(i, p)| p.filter(|p| !p.missing).map(|room| (i, room)))
            .collect();
        rooms.sort_by_key(|(i, _)| Some(*i) != self.wall.selected);
        let (panel_width, compact, row_height, room_height) =
            mixer_dimensions(width, height, rooms.len());

        let header = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(48.))
            .pl(px(8.))
            .gap(px(8.))
            .child(icon("mixer", 22., t.accent))
            .child(t.heading("混音"))
            .child(
                follows::clipped(
                    if audio.silent {
                        "全部静音"
                    } else if self.wall.fullscreen {
                        "仅当前画面"
                    } else if audio.solo.is_some() {
                        "临时独听"
                    } else {
                        "直播墙"
                    },
                    13.,
                    t.muted,
                )
                .flex_1()
                .min_w_0(),
            )
            .child(glyph_button(
                if audio.silent { "mute" } else { "sound" },
                if audio.silent {
                    "恢复声音"
                } else {
                    "全部静音"
                },
                Action::Audio(Mix::Silence),
                audio.silent,
                t,
                cx,
            ))
            .child(glyph_button(
                "close",
                "关闭混音",
                Action::Dismiss,
                false,
                t,
                cx,
            ));
        let switch = |text: &'static str, on, action| {
            tap(
                div()
                    .flex()
                    .items_center()
                    .h(px(48.))
                    .gap(px(8.))
                    .child(label(text, 14., t.text))
                    .child(toggle(on, false, t)),
                Action::Audio(action),
                cx,
            )
        };
        let options = div()
            .flex()
            .justify_between()
            .items_center()
            .w_full()
            .px(px(8.))
            .flex_wrap()
            .child(switch("独占声音", audio.exclusive, Mix::Exclusive))
            .child(switch("声音跟随画面", audio.follow, Mix::Follow))
            .child(tap(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(48.))
                    .when(compact, |v| v.w_full().justify_between())
                    .child(label("切页", 13., t.muted))
                    .child(label(audio.page.label(), 14., t.text))
                    .child(icon("swap", 17., t.muted)),
                Action::Audio(Mix::NextPage),
                cx,
            ));
        let mut rows = div()
            .id("mixer-rows")
            .overflow_y_scroll()
            .w_full()
            .h(px(room_height))
            .rounded(px(12.))
            .bg(rgb(t.card))
            .flex()
            .flex_col();
        if rooms.is_empty() {
            rows = rows.child(label("直播墙暂无房间", 15., t.muted).h_full());
        }
        for (index, (i, room)) in rooms.into_iter().enumerate() {
            let track = audio.tracks[i];
            let selected = self.wall.selected == Some(i);
            let solo = audio.solo == Some(i);
            // Mute toggles the temporary route when solo is in effect. Master
            // silence must not make the stored per-room mute switches look off.
            let enabled = audio.solo.map_or(!track.muted, |id| id == i);
            let level = track.volume;
            let name = self.room_name(&room);
            let room_data = room.live.and_then(|id| self.follows.viewing(id));
            let name_row = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .min_w_0()
                .flex_1()
                .when_some(room_data, |v, r| v.child(self.avatar(r, 34.)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            follows::clipped(name, 15., if selected { t.accent } else { t.text })
                                .when(selected, |v| v.font_weight(FontWeight::SEMIBOLD)),
                        )
                        .child(follows::clipped(
                            format!(
                                "第 {} 格{}",
                                i + 1,
                                if room.paused {
                                    " · 已暂停"
                                } else if solo {
                                    " · 独听"
                                } else if selected {
                                    " · 当前"
                                } else {
                                    ""
                                }
                            ),
                            12.,
                            t.muted,
                        )),
                );
            let step = |glyph: &'static str, title: &'static str, next| {
                if level == next {
                    div()
                        .size(px(48.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(0.35)
                        .child(icon(glyph, 20., t.muted))
                } else {
                    glyph_button(
                        glyph,
                        title,
                        Action::Audio(Mix::Volume(i, next)),
                        false,
                        t,
                        cx,
                    )
                }
            };
            let channel = tap(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .h(px(48.))
                    .w(px(76.))
                    .child(label(track.channel.label(), 14., t.text))
                    .child(icon("swap", 15., t.muted)),
                Action::Audio(Mix::Channel(i)),
                cx,
            );
            let meter = if compact {
                (panel_width - 238.).clamp(44., 128.)
            } else {
                88.
            };
            let controls = div()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .child(step("minus", "降低音量", level.saturating_sub(10)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(5.))
                        .w(px(meter))
                        .child(label(format!("{level}%"), 14., t.text))
                        .child(
                            div()
                                .h(px(4.))
                                .w_full()
                                .rounded_full()
                                .bg(rgb(t.track))
                                .child(
                                    div()
                                        .h_full()
                                        .w(px(meter * f32::from(level) / 100.))
                                        .rounded_full()
                                        .bg(rgb(if self.wall.audible(i) {
                                            t.accent
                                        } else {
                                            t.muted
                                        })),
                                ),
                        ),
                )
                .child(step("add", "提高音量", (level + 10).min(100)))
                .child(glyph_button(
                    if enabled { "sound" } else { "mute" },
                    if enabled {
                        "本路静音"
                    } else {
                        "开启本路声音"
                    },
                    Action::Audio(Mix::Mute(i)),
                    false,
                    t,
                    cx,
                ))
                .child(glyph_button(
                    "headphones",
                    if solo { "退出独听" } else { "临时独听" },
                    Action::Audio(Mix::Solo(i)),
                    solo,
                    t,
                    cx,
                ));
            let row = div()
                .flex()
                .items_center()
                .w_full()
                .h(px(row_height))
                .flex_shrink_0()
                .px(px(if compact { 8. } else { 12. }))
                .when(index > 0, |v| v.border_t_1().border_color(rgb(t.line)))
                .when(compact, |r| r.flex_col().justify_center())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .when(compact, |v| v.w_full().h(px(48.)))
                        .when(!compact, |v| v.flex_1())
                        .child(name_row)
                        .child(channel),
                )
                .child(controls);
            rows = rows.child(row);
        }
        let panel = div()
            .w(px(panel_width))
            .p(px(if compact { 8. } else { 16. }))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(16.))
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

#[cfg(test)]
mod tests {
    use super::mixer_dimensions;

    #[test]
    fn mixer_reserves_the_toolbar_and_keeps_at_least_one_row_visible() {
        for (w, h) in [(1280., 800.), (800., 500.), (540., 360.), (360., 640.)] {
            let (panel, compact, row, rows) = mixer_dimensions(w, h, 16);
            let chrome = if compact { 178. } else { 146. };
            assert!(rows >= row && rows + chrome <= h);
            assert!(panel <= w - 16.);
            assert_eq!(compact, w < 592.);
            assert_eq!(mixer_dimensions(w, h, 0).3, row);
        }
    }
}
