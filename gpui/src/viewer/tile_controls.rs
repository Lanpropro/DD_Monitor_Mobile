//! The selected tile's overlay. The visible plates sit inside larger touch targets.
use super::gestures::VOLUME_INSET;
use super::*;
use crate::placement::canonical;

const DISABLED: u32 = 0xa7afb9;
const EMOJI: &str = "移动端暂未接入表情";
const GIFT: &str = "移动端暂未接入礼物";
const RECORD: &str = "移动端暂未接入录制";
const PREVIEW: &str = "Windows 预览暂不支持发送弹幕";
const EDGE: f32 = 6.;
const GAP: f32 = 8.;
const BUTTON: f32 = 48.;
const REC: f32 = 48.;

struct BottomBar {
    left: f32,
    right: f32,
    composer: f32,
    extras: bool,
}

impl BottomBar {
    fn new(width: f32) -> Self {
        // Give up the secondary tools before compressing the playback controls.
        let inner = width - 2. * (EDGE + GAP);
        let base = 5. * BUTTON;
        let min_input = BUTTON;
        let extras = inner >= base + min_input + 2. * BUTTON + REC;
        let right = 3. * BUTTON + if extras { REC } else { 0. };
        let left = 2. * BUTTON;
        let room = inner - left - right;
        Self {
            left,
            right,
            composer: if room >= min_input {
                room.min(520.)
            } else {
                0.
            },
            extras,
        }
    }
}

fn elapsed(start: u64, now: u64) -> String {
    if start == 0 || start > now {
        return "LIVE".into();
    }
    let s = now - start;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

fn compose_action(slot: usize, can_compose: bool) -> Action {
    if can_compose {
        Action::Account(crate::accounts::Edit::Compose(slot))
    } else if cfg!(target_os = "windows") {
        Action::Unavailable(PREVIEW)
    } else {
        Action::Unavailable("示例画面不能发送弹幕")
    }
}

// Keep the controls on the image when a wider video is letterboxed. If there is
// too little room for both rows, retain the full tile's existing hit areas.
fn video_edges(height: f32, image_height: f32, top: f32, bottom: f32) -> (f32, f32) {
    let inset = (height - image_height) / 2.;
    if height - top.max(inset) - bottom.max(inset) < 146. {
        (top, bottom)
    } else {
        (top.max(inset), bottom.max(inset))
    }
}

fn plate(width: f32) -> Div {
    surface().w(px(width)).h(px(26.)).rounded(px(8.))
}

impl Viewer {
    pub(super) fn show_tool_notice(&mut self, message: &'static str, cx: &mut Context<Self>) {
        self.tool_notice = Some((
            message,
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1900))
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.tool_notice = None;
                    cx.notify();
                });
            }),
        ));
    }

    pub(super) fn update_live_info(&mut self, p: Preview, width: f32, cx: &mut Context<Self>) {
        if !self.follows.foreground
            || self.wall.overlay.is_some()
            || self.offline_preview()
            || self.wall.status[p.room].state != "frame"
            || width < 176. + 164.
        {
            return;
        }
        let Some(room) = p.live.and_then(|id| self.follows.viewing(id)) else {
            return;
        };
        if !p.paused && width >= 176. + 235. {
            self.audience.refresh(room, &self.wall);
        }
        if self.live_clock.is_none() && room.started > 0 {
            self.live_clock = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let _ = this.update(cx, |view, cx| {
                    view.live_clock = None;
                    cx.notify();
                });
            }));
        }
    }

    fn info_rail(&self, p: Preview, width: f32) -> Div {
        let room = p.live.and_then(|id| self.follows.viewing(id));
        let sample = self.offline_preview() || p.live.is_none();
        let status = &self.wall.status[p.room].state;
        let live = !sample && status == "frame";
        let time = if sample {
            "示例".to_owned()
        } else if live {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            elapsed(room.map_or(0, |r| r.started), now)
        } else if status == "waiting" {
            "未开播".to_owned()
        } else {
            String::new()
        };
        let title = room.map_or("", |r| r.title.trim());
        let show_title = width >= 310. && !title.is_empty();
        let show_time = !time.is_empty() && (sample || width >= 164.);
        let show_people = live && width >= 235.;
        let people = room.map_or("—", |r| self.audience.label(r)).to_owned();
        let remaining =
            width - 36. - if show_time { 80. } else { 0. } - if show_people { 74. } else { 0. };
        div()
            .flex()
            .items_center()
            .max_w(px(width))
            .h(px(24.))
            .rounded_full()
            .bg(rgba(GLASS))
            .overflow_hidden()
            .px(px(9.))
            .gap(px(6.))
            .child(
                div()
                    .size(px(8.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(rgb(if live { 0xfb7299 } else { MUTED })),
            )
            .when(show_time, |v| {
                v.child(label(time, 13., WHITE).flex_shrink_0())
            })
            .when(show_people, |v| {
                v.child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(3.))
                        .child(icon("audience", 14., WHITE))
                        .child(follows::clipped(people, 13., WHITE).max_w(px(52.))),
                )
            })
            .child(
                follows::clipped(self.room_name(&p), 13., WHITE)
                    .flex_shrink_0()
                    .max_w(px(if show_title {
                        (remaining / 2.).max(48.)
                    } else {
                        remaining.max(32.)
                    })),
            )
            .when(show_title, |v| {
                v.child(follows::clipped(format!("· {title}"), 13., 0xabb1bb).min_w_0())
            })
    }

    fn top_controls(&self, p: Preview, width: f32, top: f32, cx: &Context<Self>) -> Div {
        let info = self.info_rail(p, width - 176.).relative().top(px(-4.));
        let name = if let Some(id) = p.live {
            self.player_button(
                div().child(info),
                "主播与关注",
                Action::Follow(F::OnWall(canonical(id))),
                cx,
            )
            .into_any_element()
        } else {
            info.into_any_element()
        };
        let quality = if p.live.is_some() {
            self.wall.status[p.room].label()
        } else {
            QUALITY[p.quality]
        };
        let upper = |node: Div, w: f32, title, action| {
            self.player_button(
                div().w(px(w)).child(node.relative().top(px(-4.))),
                title,
                action,
                cx,
            )
        };
        at(0., top, width, BUTTON)
            .flex()
            .items_center()
            .pl(px(10.))
            .child(name)
            .child(div().flex_1())
            .child(upper(
                plate(56.).child(
                    follows::clipped(quality.to_owned(), 13., WHITE)
                        .max_w(px(52.))
                        .font_weight(FontWeight::SEMIBOLD),
                ),
                64.,
                "画质",
                Action::QualityMenu,
            ))
            .child(upper(
                plate(26.).child(icon("refresh", 16., WHITE)),
                BUTTON,
                "刷新直播",
                Action::Refresh,
            ))
            .child(upper(
                plate(26.).child(icon("close", 13., WHITE)),
                BUTTON,
                "移除画面",
                Action::Remove,
            ))
    }

    // Mirror ddm/playback_volume_feedback.py, including its video backing,
    // frame, icon/text positions and 64 x 2 level bar.
    pub(super) fn volume_popup(&self, slot: usize, width: f32, height: f32) -> Div {
        let level = self.wall.audio.volume(slot);
        let scale = (width / 104.).min(height / 46.).clamp(0., 1.);
        let glyph = if self.wall.audible(slot) {
            "sound"
        } else {
            "mute"
        };
        let track = 104. - 2. * VOLUME_INSET;
        let badge = div()
            .relative()
            .w(px(104. * scale))
            .h(px(46. * scale))
            .rounded(px(9. * scale))
            .bg(rgba(GLASS))
            .border_1()
            .border_color(rgba(0xffffff34))
            .child(
                at(18. * scale, 8. * scale, 23. * scale, 23. * scale).child(icon(
                    glyph,
                    23. * scale,
                    0xffffff,
                )),
            )
            .child(
                at(47. * scale, 4. * scale, 52. * scale, 31. * scale)
                    .flex()
                    .items_center()
                    .child(
                        label(format!("{level}%"), 18. * scale, 0xffffff)
                            .font_weight(FontWeight::MEDIUM),
                    ),
            )
            .child(
                at(VOLUME_INSET * scale, 35. * scale, track * scale, 2. * scale)
                    .rounded_full()
                    .bg(rgba(0xffffff3c)),
            )
            .when(level > 0, |v| {
                v.child(
                    at(
                        VOLUME_INSET * scale,
                        35. * scale,
                        track * scale * level as f32 / 100.,
                        2. * scale,
                    )
                    .rounded_full()
                    .bg(rgb(0xffffff)),
                )
            })
            .when(self.adjusting_volume(slot), |v| {
                v.cursor_pointer().child(self.volume_guard())
            });
        div()
            .absolute()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(badge)
    }

    fn audio_controls(&self, p: Preview, slot: usize, bar: &BottomBar, cx: &Context<Self>) -> Div {
        use crate::audio::Channel;
        let audible = self.wall.audible(slot);
        let channel = self.wall.audio.tracks[slot].channel;
        let sound = if audible {
            let mark = |letter, enabled| {
                label(letter, 10., if enabled { BLUE } else { MUTED })
                    .font_weight(FontWeight::BOLD)
                    .w(px(7.))
                    .opacity(if enabled { 1. } else { 0.65 })
            };
            div()
                .relative()
                .size(px(26.))
                .child(icon("speaker", 26., WHITE))
                .child(
                    at(12., 0., 16., 26.)
                        .flex()
                        .items_center()
                        .child(mark("L", channel != Channel::Right))
                        .child(mark("R", channel != Channel::Left)),
                )
        } else {
            div().child(icon("mute", 24., MUTED))
        };
        let sound = if self.adjusting_volume(slot) {
            div()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .bg(rgb(BLUE))
                .child(icon(if audible { "speaker" } else { "mute" }, 24., WHITE))
        } else {
            sound
        };
        let button = |node, title, action| self.bottom_button(node, BUTTON, title, action, cx);
        self.bottom_group(bar.left, cx)
            .child(button(
                div().child(icon(if p.paused { "play" } else { "pause" }, 24., WHITE)),
                if p.paused { "播放" } else { "暂停" },
                Action::Pause,
            ))
            .child(button(
                sound,
                if audible { "静音" } else { "开启声音" },
                Action::Sound,
            ))
    }

    fn bottom_button(
        &self,
        node: Div,
        width: f32,
        title: &'static str,
        action: Action,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        self.player_button(
            div().w(px(width)).child(node.relative().top(px(6.))),
            title,
            action,
            cx,
        )
    }

    fn bottom_group(&self, width: f32, cx: &Context<Self>) -> Div {
        div()
            .relative()
            .w(px(width))
            .h(px(BUTTON))
            .flex()
            .items_center()
            .flex_shrink_0()
            .child(at(0., 17., width, 26.).rounded(px(9.)).bg(rgba(GLASS)))
            .child(self.gesture_guard(Action::Stay, cx))
    }

    fn composer(&self, p: Preview, slot: usize, bar: &BottomBar, cx: &Context<Self>) -> Div {
        let action = compose_action(slot, cfg!(target_os = "android") && p.live.is_some());
        let enabled = !matches!(action, Action::Unavailable(_));
        let color = if enabled { WHITE } else { DISABLED };
        let text = match action {
            Action::Unavailable(message) => message,
            _ if self.accounts.user.current.is_empty() => "去 B 站发言",
            _ => "输入弹幕，使用键盘发送",
        };
        let field = bar.composer - if bar.extras { 2. * BUTTON } else { 0. };
        let placeholder = if field < 56. {
            "弹幕"
        } else {
            "输入弹幕"
        };
        let button = |node, w, title, action| self.bottom_button(node, w, title, action, cx);
        self.bottom_group(bar.composer, cx)
            .child(button(
                follows::clipped(placeholder, if field < 76. { 12. } else { 13. }, color)
                    .w(px(field))
                    .pl(px(if field < 76. { 5. } else { 10. })),
                field,
                text,
                action,
            ))
            .when(bar.extras, |v| {
                v.child(button(
                    div().child(icon("emoji", 24., DISABLED)),
                    BUTTON,
                    EMOJI,
                    Action::Unavailable(EMOJI),
                ))
                .child(button(
                    div().child(icon("gift", 24., DISABLED)),
                    BUTTON,
                    GIFT,
                    Action::Unavailable(GIFT),
                ))
            })
    }

    fn viewing_controls(&self, p: Preview, bar: &BottomBar, cx: &Context<Self>) -> Div {
        let button = |node, w, title, action| self.bottom_button(node, w, title, action, cx);
        let comments = label("弹", 14., if p.comments { WHITE } else { MUTED })
            .font_weight(FontWeight::BOLD)
            .size(px(24.))
            .when(p.comments, |v| {
                v.child(at(16., 13., 12., 12.).child(icon("check", 12., BLUE)))
            });
        let fullscreen = self.wall.fullscreen;
        self.bottom_group(bar.right, cx)
            .child(button(
                comments,
                BUTTON,
                if p.comments {
                    "关闭弹幕"
                } else {
                    "开启弹幕"
                },
                Action::Comments,
            ))
            .child(button(
                div().child(icon("settings", 18., WHITE)),
                BUTTON,
                "弹幕设置",
                Action::Gesture(GestureAction::Comments),
            ))
            .when(bar.extras, |v| {
                v.child(button(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .child(div().rounded_full().size(px(6.)).bg(rgb(DISABLED)))
                        .child(label("REC", 13., DISABLED).font_weight(FontWeight::SEMIBOLD)),
                    REC,
                    RECORD,
                    Action::Unavailable(RECORD),
                ))
            })
            .child(button(
                div().child(icon(
                    if fullscreen { "shrink" } else { "expand" },
                    17.,
                    WHITE,
                )),
                BUTTON,
                if fullscreen { "退出全屏" } else { "全屏" },
                Action::Fullscreen,
            ))
    }

    pub(super) fn controls(
        &self,
        p: Preview,
        width: f32,
        height: f32,
        top: f32,
        bottom: f32,
        cx: &Context<Self>,
    ) -> Div {
        let slot = self.wall.selected.unwrap();
        let bar = BottomBar::new(width);
        let aspect = self.wall.status[p.room].aspect;
        let (top, bottom) = if p.fit == crate::monitor::Fit::Contain && aspect > 0. {
            video_edges(
                height,
                width / aspect * self.wall.video_zoom(p),
                top,
                bottom,
            )
        } else {
            (top, bottom)
        };
        let lower = div()
            .absolute()
            .left(px(EDGE))
            .right(px(EDGE))
            .bottom(px(bottom))
            .h(px(BUTTON))
            .flex()
            .items_center()
            .justify_between()
            .child(self.audio_controls(p, slot, &bar, cx))
            .when(bar.composer > 0., |v| {
                v.child(self.composer(p, slot, &bar, cx))
            })
            .child(self.viewing_controls(p, &bar, cx));
        let overlay = div().absolute().size_full();
        #[cfg(target_os = "android")]
        let overlay = overlay.when_some(
            p.live.filter(|_| {
                p.comments
                    && !p.paused
                    && height - top - bottom >= 180.
                    && self.wall.status[p.room].state == "frame"
            }),
            |v, id| {
                let status = self.chat.status(id);
                v.when(!status.starts_with("已连接"), |v| {
                    v.child(
                        label(format!("弹幕 · {status}"), 12., WHITE)
                            .absolute()
                            .right(px(14.))
                            .bottom(px(bottom + 54.))
                            .rounded(px(6.))
                            .bg(rgba(0x191d23b8))
                            .px(px(8.))
                            .h(px(24.)),
                    )
                })
            },
        );
        overlay
            .child(self.top_controls(p, width, top, cx))
            .child(lower)
            .when_some(self.tool_notice.as_ref(), |v, (reason, _)| {
                v.child(
                    at(0., (height - 36.) / 2., width, 36.)
                        .flex()
                        .justify_center()
                        .child(
                            label(*reason, 13., WHITE)
                                .px(px(12.))
                                .rounded(px(9.))
                                .bg(rgba(0x101114e8)),
                        ),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{compose_action, elapsed, video_edges, Action, BottomBar, BUTTON, EDGE, GAP};

    #[test]
    fn video_insets_preserve_safe_areas_and_room_for_buttons() {
        assert_eq!(video_edges(800., 720., 0., 0.), (40., 40.));
        assert_eq!(video_edges(800., 720., 56., 94.), (56., 94.));
        assert_eq!(video_edges(800., 900., 0., 33.), (0., 33.));
        assert_eq!(video_edges(256., 138., 0., 0.), (0., 0.));
    }

    #[test]
    fn player_groups_fit_from_small_tiles_through_fullscreen() {
        for w in 280..=1600 {
            let b = BottomBar::new(w as f32);
            assert!(b.left + b.right + b.composer + 2. * (EDGE + GAP) <= w as f32);
            assert_eq!(b.left, 2. * BUTTON);
            assert!(b.composer == 0. || b.composer >= BUTTON);
            if b.extras {
                assert!(b.composer >= 3. * BUTTON);
            }
        }
        assert!(!BottomBar::new(320.).extras);
        assert!(BottomBar::new(634.).extras);
        assert_eq!(BottomBar::new(1200.).composer, 520.);
    }

    #[test]
    fn broadcast_clock_uses_elapsed_time_and_does_not_invent_a_start() {
        assert_eq!(elapsed(123, 123 + 17297), "4:48:17");
        assert_eq!(elapsed(1, 90002), "25:00:01");
        assert_eq!(elapsed(0, 90000), "LIVE");
        assert_eq!(elapsed(90000, 1), "LIVE");
    }

    #[test]
    fn composer_only_opens_an_editor_or_displays_a_notice() {
        assert_eq!(
            compose_action(4, true),
            Action::Account(crate::accounts::Edit::Compose(4))
        );
        assert!(matches!(compose_action(4, false), Action::Unavailable(_)));
    }
}
