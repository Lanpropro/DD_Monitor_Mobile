use super::*;
pub(super) const BG: u32 = 0x222428;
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

pub(super) fn tap(node: Div, action: Action, cx: &Context<Viewer>) -> Div {
    node.on_mouse_down(
        MouseButton::Left,
        cx.listener(move |view, _, _, cx| {
            cx.stop_propagation();
            view.activate(action, cx);
        }),
    )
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
