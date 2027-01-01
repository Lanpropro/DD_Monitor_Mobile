use super::*;
use crate::placement::canonical;

impl Viewer {
    // Both touch and mouse use these measured controls. Hit targets stay inside the tile.
    fn player_button(&self, node: Div, action: Action, cx: &Context<Self>) -> Div {
        tap(
            // Paint the local contrast plate inside the 48 dp touch target.
            node.flex()
                .relative()
                .items_center()
                .justify_center()
                .h(px(48.))
                .flex_shrink_0()
                .child(self.gesture_guard(action, cx)),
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
        let button = |name: &str, a| {
            self.player_button(
                div().w(px(48.)).child(
                    surface()
                        .size(px(38.))
                        .rounded(px(8.))
                        .child(icon(name, 21., WHITE)),
                ),
                a,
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
            .rounded(px(8.))
            .bg(rgba(GLASS))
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
            .when(width >= 448., |v| {
                v.child(label(
                    if cfg!(target_os = "windows") {
                        "示例"
                    } else if p.live.is_some() {
                        "B 站"
                    } else {
                        "本地"
                    },
                    12.,
                    MUTED,
                ))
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
                Action::Follow(F::OnWall(canonical(id))),
                cx,
            )
        } else {
            name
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
                        surface().w(px(64.)).h(px(38.)).rounded(px(8.)).child(
                            follows::clipped(q.to_owned(), 14., WHITE)
                                .max_w(px(60.))
                                .font_weight(FontWeight::SEMIBOLD),
                        ),
                    ),
                    Action::QualityMenu,
                    cx,
                ),
            )
            .child(button("refresh", Action::Refresh))
            .child(button("close", Action::Remove));
        let audible = self.wall.audible(self.wall.selected.unwrap());
        let comments = div().w(px(48.)).child(
            surface().size(px(38.)).rounded(px(8.)).child(
                label("弹", 16., if p.comments { accent } else { WHITE })
                    .w(px(26.))
                    .h(px(22.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(if p.comments { accent } else { WHITE })),
            ),
        );
        let lower = row()
            .bottom(px(bottom))
            .child(button(
                if p.paused { "play" } else { "pause" },
                Action::Pause,
            ))
            .child(button(
                if audible { "sound" } else { "mute" },
                Action::Sound,
            ))
            .child(div().flex_1())
            .child(self.player_button(comments, Action::Comments, cx))
            .when(width >= 305., |v| {
                v.child(button("filter", Action::Gesture(GestureAction::Comments)))
            })
            .child(button(
                if self.wall.fullscreen {
                    "shrink"
                } else {
                    "expand"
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
        let mut commands = vec![
            (
                if q == "画质" {
                    "画质".into()
                } else {
                    format!("画质  ·  {q}")
                },
                Action::QualityMenu,
            ),
            ("刷新".into(), Action::Refresh),
            (
                if room.paused { "播放" } else { "暂停" }.into(),
                Action::Pause,
            ),
            (
                if self.wall.audible(i) {
                    "静音"
                } else {
                    "开启声音"
                }
                .into(),
                Action::Sound,
            ),
            ("混音".into(), Action::Audio(AudioAction::Open)),
            (
                if room.comments {
                    "关闭弹幕"
                } else {
                    "开启弹幕"
                }
                .into(),
                Action::Comments,
            ),
            ("弹幕设置".into(), Action::Gesture(GestureAction::Comments)),
            (
                if self.wall.fullscreen {
                    "退出全屏"
                } else {
                    "全屏"
                }
                .into(),
                Action::Fullscreen,
            ),
            ("移除".into(), Action::Remove),
        ];
        if let Some(id) = room.live {
            if self.wall.status[room.room].state == "waiting" {
                commands.insert(0, ("替换主播".into(), Action::Follow(F::InPlace(i))));
            }
            commands.insert(
                2,
                (
                    "主播与关注".into(),
                    Action::Follow(F::OnWall(canonical(id))),
                ),
            );
        }
        let mut list = div().flex().flex_col().gap(px(6.));
        for (name, action) in commands {
            list = list.child(tap(
                surface()
                    .w_full()
                    .h(px(48.))
                    .flex_shrink_0()
                    .bg(rgb(t.card))
                    .child(label(name, 15., t.text)),
                action,
                cx,
            ));
        }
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
        let mut body = div().flex().flex_col().gap(px(6.)).w_full();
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
                    surface()
                        .h(px(48.))
                        .flex_shrink_0()
                        .w_full()
                        .bg(rgb(t.card))
                        .child(label(
                            format!("{mode} · {}", self.wall.policy.mode_label()),
                            15.,
                            if p.automatic { t.accent } else { t.text },
                        )),
                    Action::AutoQuality,
                    cx,
                ));
        }
        for (i, title) in choices {
            let row = surface()
                .w_full()
                .h(px(48.))
                .flex_shrink_0()
                .gap(px(12.))
                .px(px(16.))
                .bg(rgb(if i == q { t.selected } else { t.card }))
                .child(
                    follows::clipped(title, 15., if i == q { t.accent } else { t.text }).min_w_0(),
                )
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
