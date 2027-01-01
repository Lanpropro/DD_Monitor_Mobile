use super::*;
pub(super) const PAGE_BG: u32 = 0x33373b;
pub(super) const CARD: u32 = 0x3c4044;
pub(super) const PANEL: u32 = 0x303237;
pub(super) const WHITE: u32 = 0xf1f2f5;
pub(super) const MUTED: u32 = 0xbdc1ca;
pub(super) const BLUE: u32 = 0x00a1d6;
pub(super) const GLASS: u32 = 0x0d111776;

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub bg: u32,
    pub card: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub rail: u32,
    pub line: u32,
    pub selected: u32,
    pub track: u32,
}
impl Theme {
    pub fn new(light: bool) -> Self {
        if light {
            Self {
                bg: 0xeeedf4,
                card: 0xffffff,
                text: 0x20232a,
                muted: 0x565d69,
                accent: 0x007ba8,
                rail: 0xfafafe,
                line: 0xdcdce3,
                selected: 0xd8eef7,
                track: 0xc6cad1,
            }
        } else {
            Self {
                bg: PAGE_BG,
                card: CARD,
                text: WHITE,
                muted: MUTED,
                accent: 0x4bc9f4,
                rail: 0x2b2e32,
                line: 0x494c51,
                selected: 0x234452,
                track: 0x43444b,
            }
        }
    }
    pub fn row(self) -> Div {
        div()
            .flex()
            .items_center()
            .px(px(18.))
            .gap(px(12.))
            .h(px(52.))
            .w_full()
            .flex_shrink_0()
            .bg(rgb(self.card))
    }
    pub fn heading(self, text: impl Into<SharedString>) -> Div {
        label(text, 18., self.text).font_weight(FontWeight::SEMIBOLD)
    }
}
pub(super) fn at(x: f32, y: f32, w: f32, h: f32) -> Div {
    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}

pub(super) fn label(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(size))
        .text_color(rgb(color))
        .whitespace_nowrap()
        .child(text.into())
}

pub(super) fn surface() -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .bg(rgba(GLASS))
}

#[derive(Clone, Copy)]
pub(super) struct ButtonPress {
    action: Action,
    start: Point<Pixels>,
    at: Instant,
}

impl ButtonPress {
    pub(super) fn near(&self, point: Point<Pixels>) -> bool {
        (point - self.start).magnitude() <= f64::from(GestureTuning::default().touch_slop)
    }
    fn released_on(&self, action: Action, point: Point<Pixels>) -> bool {
        self.action == action && self.near(point)
    }
}

pub(super) fn tap(node: Div, action: Action, cx: &Context<Viewer>) -> Div {
    // The nested button, card and backdrop may all share the pointer. Only
    // the innermost one gets the press, and only its own release may commit.
    let node = node
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                view.idle = None;
                view.button_press = Some(ButtonPress {
                    action,
                    start: event.position,
                    at: Instant::now(),
                });
                cx.notify();
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(move |view, event: &MouseUpEvent, _, cx| {
                cx.stop_propagation();
                if let Some(press) = view.button_press.take() {
                    if press.released_on(action, event.position) {
                        view.activate(action, cx);
                    }
                    view.wake(cx);
                    cx.notify();
                }
            }),
        );
    if matches!(
        action,
        Action::Stay | Action::Dismiss | Action::Follow(F::Dismiss)
    ) {
        return node;
    }
    let viewer = cx.weak_entity();
    node.cursor_pointer().child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let Ok(Some(press)) = viewer.read_with(cx, |v, _| v.button_press) else {
                    return;
                };
                if press.action != action || !bounds.contains(&press.start) {
                    return;
                }
                // Only the visual feedback contracts, leaving the hitbox and layout intact.
                let progress = (press.at.elapsed().as_secs_f32() / 0.12).min(1.);
                let mut area = bounds;
                if !cx.reduce_motion() {
                    if progress < 1. {
                        window.request_animation_frame();
                    }
                    let inset = 0.015 * progress;
                    area.origin += point(bounds.size.width * inset, bounds.size.height * inset);
                    area.size.width *= 1. - 2. * inset;
                    area.size.height *= 1. - 2. * inset;
                }
                window.paint_quad(fill(area, rgba(0x00a1d62e)).corner_radii(px(8.)));
            },
        )
        .absolute()
        .left_0()
        .top_0()
        .size_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::{point, px, Action, ButtonPress, Instant};

    #[test]
    fn release_requires_same_action_and_no_drag() {
        let press = ButtonPress {
            action: Action::Layouts,
            start: point(px(10.), px(20.)),
            at: Instant::now(),
        };
        assert!(press.released_on(Action::Layouts, point(px(12.), px(22.))));
        assert!(!press.released_on(Action::Dismiss, press.start));
        assert!(!press.released_on(Action::Layouts, point(px(48.), px(22.))));
    }
}

pub(super) fn toggle(on: bool, animate: bool, t: Theme) -> Div {
    // Match the Qt 44 × 26 switch. The whole settings row is tappable.

    let thumb = div()
        .absolute()
        .top(px(2.))
        .size(px(18.))
        .rounded_full()
        .bg(rgb(0xffffff));
    let thumb = if animate {
        thumb
            .with_animation(
                if on { "hide-on" } else { "hide-off" },
                Animation::new(Duration::from_millis(250)),
                move |thumb, t| {
                    let u = 1. - t;
                    let progress = 1. - u * u * (1. - 1.9 * t);
                    thumb.left(px(2. + 20. * if on { progress } else { 1. - progress }))
                },
            )
            .into_any_element()
    } else {
        thumb.left(px(if on { 22. } else { 2. })).into_any_element()
    };
    div().relative().w(px(44.)).h(px(26.)).child(
        at(1., 2., 42., 22.)
            .rounded_full()
            .bg(rgb(if on { BLUE } else { t.track }))
            .child(thumb)
            .when(!on, |track| {
                track.child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded_full()
                        .border_1()
                        .border_color(rgba(0xffffff1f)),
                )
            }),
    )
}
