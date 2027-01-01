use super::*;
use crate::placement::canonical;

impl Viewer {
    // Both touch and mouse use these measured controls. Hit targets stay inside the tile.
    fn player_button(
        &self,
        node: Div,
        title: &'static str,
        action: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        tool(
            node.flex()
                .rounded(px(8.))
                .hover(|s| s.bg(rgba(0xffffff25)))
                .relative()
                .items_center()
                .justify_center()
                .h(px(48.))
                .flex_shrink_0()
                .child(self.gesture_guard(action, cx)),
            title,
            action,
            cx,
        )
    }

    pub(super) fn controls(
        &self,
        p: Preview,
        width: f32,
        top: f32,
        bottom: f32,
        cx: &Context<Self>,
    ) -> Div {
        let status = &self.wall.status[p.room];
        let accent = Theme::new(false).accent;
        let button = |name: &str, title, action| {
            let color = if action == Action::Comments && p.comments {
                accent
            } else {
                WHITE
            };
            self.player_button(
                div()
                    .w(px(48.))
                    .child(icon(name, 22., color))
                    .when(action == Action::Comments && p.comments, |node| {
                        node.child(at(30., 28., 13., 13.).child(icon("check", 13., accent)))
                    }),
                title,
                action,
                cx,
            )
        };
        let row = || {
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(48.))
                .px(px(8.))
                .flex()
                .items_center()
                .child(self.gesture_guard(Action::Stay, cx))
        };
        let shade = |angle| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(76.))
                .bg(linear_gradient(
                    angle,
                    linear_color_stop(rgba(0x06090dda), 0.),
                    linear_color_stop(rgba(0x06090d00), 1.),
                ))
        };
        let live = p.live.is_some() && status.state == "frame";
        let name = div()
            .flex()
            .items_center()
            .gap(px(7.))
            .pl(px(6.))
            .pr(px(8.))
            .h(px(38.))
            .min_w(px(48.))
            .max_w(px(width - 190.))
            .overflow_hidden()
            .when(live, |v| {
                v.child(
                    div()
                        .size(px(7.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(0xfb7299)),
                )
            })
            .when(width >= 408., |v| {
                if let Some(room) = p.live.and_then(|id| self.follows.viewing(id)) {
                    v.child(self.avatar(room, 28.))
                } else if self.offline_preview() {
                    v.child(label("示例", 12., MUTED))
                } else {
                    v
                }
            })
            .child(
                follows::clipped(self.room_name(&p), 15., WHITE)
                    .min_w_0()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when(p.live.is_some() && width >= 350., |v| {
                v.child(icon("right", 13., MUTED))
            });
        let upper = row().top(px(top + 4.)).child(if let Some(id) = p.live {
            self.player_button(
                div().child(name),
                "主播与关注",
                Action::Follow(F::OnWall(canonical(id))),
                cx,
            )
            .into_any_element()
        } else {
            name.into_any_element()
        });
        let q = if p.live.is_some() {
            status.label()
        } else {
            QUALITY[p.quality]
        };
        let upper = upper
            .child(div().flex_1())
            .child(
                self.player_button(
                    div().w(px(72.)).child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(64.))
                            .h(px(30.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgba(0xffffff8c))
                            .child(
                                follows::clipped(q.to_owned(), 14., WHITE)
                                    .max_w(px(60.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            ),
                    ),
                    "画质",
                    Action::QualityMenu,
                    cx,
                ),
            )
            .child(button("refresh", "刷新直播", Action::Refresh))
            .child(button("close", "移除画面", Action::Remove));
        let selected = self.wall.selected.unwrap();
        let audible = self.wall.audible(selected);
        let channel = self.wall.audio.tracks[selected].channel;
        let lower = row()
            .bottom(px(bottom))
            .child(button(
                if p.paused { "play" } else { "pause" },
                if p.paused { "播放" } else { "暂停" },
                Action::Pause,
            ))
            .child(if audible {
                use crate::audio::Channel;
                let mark = |letter, enabled| {
                    label(letter, 10., if enabled { accent } else { MUTED })
                        .font_weight(FontWeight::BOLD)
                        .w(px(7.))
                        .opacity(if enabled { 1. } else { 0.65 })
                };
                self.player_button(
                    div().w(px(48.)).child(icon("speaker", 26., WHITE)).child(
                        at(23., 0., 16., 48.)
                            .flex()
                            .items_center()
                            .child(mark("L", channel != Channel::Right))
                            .child(mark("R", channel != Channel::Left)),
                    ),
                    "静音",
                    Action::Sound,
                    cx,
                )
            } else {
                button("mute", "开启声音", Action::Sound)
            })
            .child(div().flex_1())
            .child(button(
                if p.comments {
                    "comments"
                } else {
                    "comments-off"
                },
                if p.comments {
                    "关闭弹幕"
                } else {
                    "开启弹幕"
                },
                Action::Comments,
            ))
            .when(width >= 305., |v| {
                v.child(button(
                    "filter",
                    "弹幕设置",
                    Action::Gesture(GestureAction::Comments),
                ))
            })
            .child(button(
                if self.wall.fullscreen {
                    "shrink"
                } else {
                    "expand"
                },
                if self.wall.fullscreen {
                    "退出全屏"
                } else {
                    "全屏"
                },
                Action::Fullscreen,
            ));
        div()
            .absolute()
            .size_full()
            .child(shade(180.).top(px(top)))
            .child(shade(0.).bottom(px(bottom)))
            .child(upper)
            .child(lower)
    }

    pub(super) fn playback_message(
        &self,
        i: usize,
        p: Preview,
        width: f32,
        available: f32,
        top: f32,
        controls: bool,
        cx: &Context<Self>,
    ) -> Div {
        let status = &self.wall.status[p.room];
        let compact = status.compact_controls(width, available);
        let mut body = div()
            .absolute()
            .top(px(top))
            .w_full()
            .h(px(available.max(0.)))
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .gap(px(12.));
        let action = if status.state == "waiting" {
            Some(("替换主播", Action::Follow(F::InPlace(i))))
        } else if status.manual_retry() {
            Some(("重试", Action::Refresh))
        } else {
            None
        };
        let message = status.tile_hint(p.paused);
        if width < 340. || available < 220. {
            body = body.child(
                follows::clipped(message.to_owned(), 13., MUTED).max_w(px((width
                    - if controls && compact && available < 110. {
                        126.
                    } else {
                        12.
                    })
                .max(1.))),
            );
        } else {
            body = body.child(
                div()
                    .text_size(px(15.))
                    .text_color(rgb(MUTED))
                    .max_w(px(width - 28.))
                    .text_center()
                    .child(message.to_owned()),
            );
        }
        if controls && !compact && available >= 190. {
            if let Some((title, a)) = action {
                body = body.child(
                    self.player_button(
                        div()
                            .rounded(px(10.))
                            .px(px(18.))
                            .bg(rgb(0x007ba8))
                            .gap(px(8.))
                            .when(a == Action::Refresh, |b| {
                                b.child(icon("refresh", 17., WHITE))
                            })
                            .child(label(title, 15., WHITE)),
                        title,
                        a,
                        cx,
                    ),
                );
            }
        }
        div().absolute().size_full().bg(rgb(0x101114)).child(body)
    }

    pub(super) fn compact_menu(&self, height: f32, t: Theme, cx: &Context<Self>) -> (String, Div) {
        let i = self.wall.selected.unwrap();
        let room = self.wall.slots[i].unwrap();
        let q = if room.live.is_some() {
            self.wall.status[room.room].label()
        } else {
            QUALITY[room.quality]
        };
        let mut commands = Vec::new();
        let mut command = |glyph: &'static str, title: String, action| {
            commands.push(tap(
                t.row()
                    .hover(|row| row.bg(rgb(t.selected)))
                    .child(icon(glyph, 19., t.muted))
                    .child(label(title, 15., t.text)),
                action,
                cx,
            ));
        };
        if let Some(id) = room.live {
            if self.wall.status[room.room].state == "waiting" {
                command("swap", "替换主播".into(), Action::Follow(F::InPlace(i)));
            }
            command(
                "heart",
                "主播与关注".into(),
                Action::Follow(F::OnWall(canonical(id))),
            );
        }
        command(
            "tv",
            if q == "画质" {
                "画质".into()
            } else {
                format!("画质  ·  {q}")
            },
            Action::QualityMenu,
        );
        command("refresh", "刷新".into(), Action::Refresh);
        command(
            if room.paused { "play" } else { "pause" },
            if room.paused { "播放" } else { "暂停" }.into(),
            Action::Pause,
        );
        let audible = self.wall.audible(i);
        command(
            if audible { "sound" } else { "mute" },
            if audible { "静音" } else { "开启声音" }.into(),
            Action::Sound,
        );
        command("mixer", "混音".into(), Action::Audio(AudioAction::Open));
        command(
            if room.comments {
                "comments"
            } else {
                "comments-off"
            },
            if room.comments {
                "关闭弹幕"
            } else {
                "开启弹幕"
            }
            .into(),
            Action::Comments,
        );
        command(
            "filter",
            "弹幕设置".into(),
            Action::Gesture(GestureAction::Comments),
        );
        command(
            if self.wall.fullscreen {
                "shrink"
            } else {
                "expand"
            },
            if self.wall.fullscreen {
                "退出全屏"
            } else {
                "全屏"
            }
            .into(),
            Action::Fullscreen,
        );
        command("close", "移除".into(), Action::Remove);
        let list = div().flex().flex_col().children(commands);
        (
            self.room_name(&room),
            div().child(
                div()
                    .id("compact-control-list")
                    .w(px(284.))
                    .max_h(px((height - 148.).max(100.)))
                    .overflow_y_scroll()
                    .child(list),
            ),
        )
    }

    pub(super) fn quality_menu(&self, height: f32, t: Theme, cx: &Context<Self>) -> (String, Div) {
        let p = self.wall.slots[self.wall.selected.unwrap()].unwrap();
        let (q, choices) = if p.live.is_some() {
            let status = &self.wall.status[p.room];
            (status.current, status.choices.clone())
        } else {
            (
                p.quality,
                QUALITY
                    .iter()
                    .enumerate()
                    .map(|(i, t)| (i, t.to_string()))
                    .collect(),
            )
        };
        let mut body = div().flex().flex_col().w_full();
        if p.live.is_some() {
            let note = self.wall.status[p.room].quality_note(p.quality);
            let mode = if p.automatic {
                "自动"
            } else {
                "恢复自动"
            };
            body = body
                .child(
                    div()
                        .text_color(rgb(t.muted))
                        .text_size(px(14.))
                        .px(px(8.))
                        .pb(px(8.))
                        .child(note),
                )
                .child(tap(
                    t.row().child(icon("tv", 18., t.muted)).child(label(
                        format!("{mode} · {}", self.wall.policy.mode_label()),
                        15.,
                        if p.automatic { t.accent } else { t.text },
                    )),
                    Action::AutoQuality,
                    cx,
                ));
        }
        for (i, title) in choices {
            let row = t
                .row()
                .when(i == q, |row| row.bg(rgb(t.selected)))
                .child(
                    follows::clipped(title, 15., if i == q { t.accent } else { t.text }).min_w_0(),
                )
                .child(div().flex_1())
                .when(i == q, |r| r.child(icon("check", 16., t.accent)));
            body = body.child(tap(row, Action::Quality(i), cx));
        }
        (
            "画质".into(),
            div().child(
                div()
                    .id("quality-choices")
                    .w(px(284.))
                    .max_h(px((height - 148.).max(100.)))
                    .overflow_y_scroll()
                    .child(body),
            ),
        )
    }
}
