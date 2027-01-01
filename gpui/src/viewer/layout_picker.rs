//! The dock popup mirrors Qt LayoutPicker. Only its content changes between tabs.
use super::*;
use crate::grid::Snap;

struct PickerSize {
    width: f32,
    body: f32,
    bottom: f32,
}

impl PickerSize {
    fn new(w: f32, h: f32, dock: Dock) -> Self {
        let bottom = if dock == Dock::Bar {
            BAR_HEIGHT + 8.
        } else {
            94.
        };
        Self {
            width: (w - 24.).min(568.),
            body: (h - bottom - 132.).clamp(96., 380.),
            bottom,
        }
    }
}

impl Viewer {
    pub(super) fn layout_picker(
        &self,
        w: f32,
        h: f32,
        combinations: bool,
        cx: &Context<Self>,
    ) -> Div {
        let mut t = Theme::new(self.wall.profile.prefs.light);
        if !self.wall.profile.prefs.light {
            t.bg = 0x222529;
            t.card = 0x303338;
            t.line = 0x3c4045;
        }
        let size = PickerSize::new(w, h, self.wall.dock);
        let width = size.width - 32.;
        let custom = self.wall.custom_tab;
        let current = self.wall.layouts.name(self.wall.preset);
        let title = div()
            .w_full()
            .flex()
            .flex_shrink_0()
            .h(px(48.))
            .gap(px(10.))
            .items_center()
            .child(t.heading("布局预设"))
            .child(div().flex_1())
            .child(follows::clipped(format!("当前 · {current}"), 13., t.muted).min_w_0())
            .when(!combinations && width >= 420., |row| {
                row.child(tool(
                    label("修改布局", 14., t.text)
                        .h(px(44.))
                        .px(px(8.))
                        .rounded(px(8.))
                        .hover(|e| e.bg(rgb(t.card))),
                    "修改当前布局",
                    Action::Grid(GridAction::Open),
                    cx,
                ))
            })
            .child(glyph_button(
                "close",
                "关闭布局",
                Action::Dismiss,
                false,
                t,
                cx,
            ));

        let mut tabs = div()
            .w_full()
            .h(px(46.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .p(px(3.))
            .rounded_full()
            .bg(rgb(if self.wall.profile.prefs.light {
                t.line
            } else {
                0x191c20
            }));
        for (name, active, action) in [
            (
                "普通布局",
                !combinations && !custom,
                Action::LayoutGroup(false),
            ),
            (
                "自定义布局",
                !combinations && custom,
                Action::LayoutGroup(true),
            ),
            (
                "直播间组合",
                combinations,
                Action::Combination(crate::combinations::Edit::Browse),
            ),
        ] {
            let tab = label(
                name,
                if width < 380. { 13. } else { 15. },
                if active { t.accent } else { t.muted },
            )
            .flex_1()
            .h_full()
            .rounded_full()
            .when(active, |e| {
                e.bg(rgb(t.selected)).font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |e| e.hover(|v| v.bg(rgb(t.card))));
            tabs = tabs.child(tap(tab, if active { Action::Stay } else { action }, cx));
        }

        let mut height = size.body;
        let content =
            if combinations {
                self.layout_combos(width, height, cx).into_any_element()
            } else {
                let layouts = &self.wall.layouts;
                let mut groups = Vec::new();
                let item = |i: usize| (layouts.name(i).to_owned(), Action::Layout(i), Some(i));
                if custom {
                    let kinds = Snap::ALL.map(|k| {
                        (
                            k.name().to_owned(),
                            Action::SnapLayout(k),
                            layouts.find_snap(k),
                        )
                    });
                    groups.push(("", kinds.to_vec()));
                    let saved: Vec<_> = (0..layouts.len())
                        .filter(|&id| {
                            !self.wall.is_ordinary(id)
                                && !Snap::ALL.iter().any(|&k| layouts.find_snap(k) == Some(id))
                        })
                        .map(item)
                        .collect();
                    if !saved.is_empty() {
                        groups.push(("已保存", saved));
                    }
                } else {
                    let ids = self.wall.ordinary_layouts();
                    if self.wall.rotation.portrait {
                        groups.push(("竖屏", ids.into_iter().map(item).collect()));
                    } else {
                        groups.push(("均分", ids.iter().take(6).copied().map(item).collect()));
                        groups.push(("大带小", ids.into_iter().skip(6).map(item).collect()));
                    }
                }

                let mut board = div().relative().w(px(width)).flex_shrink_0();
                let mut top = 0.;
                let cols = if width < 400. && !custom && !self.wall.rotation.portrait {
                    2
                } else {
                    3
                };
                let gap = 8.;
                let cw = (width - gap * (cols - 1) as f32) / cols as f32;
                for (group, cards) in groups {
                    if !group.is_empty() {
                        board =
                            board.child(at(0., top, width, 28.).flex().items_center().child(
                                label(group, 13., t.muted).font_weight(FontWeight::SEMIBOLD),
                            ));
                        top += 28.;
                    }
                    let count = cards.len();
                    let tall = group == "竖屏";
                    let ch = if tall {
                        146.
                    } else if custom {
                        94.
                    } else {
                        74.
                    };
                    for (j, (title, action, id)) in cards.into_iter().enumerate() {
                        let active = id == Some(self.wall.preset);
                        let kind = match action {
                            Action::SnapLayout(k) => Some(k),
                            _ => id.and_then(|i| layouts.snap(i)),
                        };
                        let rects = match id {
                            Some(i) => self.wall.rectangles(i),
                            None => crate::layout::Grid::square(kind.unwrap().size()).cells(),
                        };
                        let preview = layout_icon(&rects, kind, tall, cw);
                        let caption = if cw < 122. {
                            title.replace("主画面 + ", "主 + ")
                        } else {
                            title.clone()
                        };
                        let node = at(
                            (j % cols) as f32 * (cw + gap),
                            top + (j / cols) as f32 * (ch + gap),
                            cw,
                            ch,
                        )
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(3.))
                        .rounded(px(10.))
                        .bg(rgb(if active { t.selected } else { t.card }))
                        .border_1()
                        .border_color(rgb(if active { t.accent } else { t.line }))
                        .hover(|e| e.border_color(rgb(t.accent)))
                        .child(preview)
                        .child(
                            follows::clipped(
                                caption,
                                if cw < 122. { 12. } else { 13. },
                                if active { t.accent } else { t.text },
                            )
                            .line_height(px(18.))
                            .max_w(px(cw - 10.)),
                        );
                        board = board.child(tool(node, title, action, cx).aria_selected(active));
                    }
                    top += count.div_ceil(cols) as f32 * (ch + gap);
                    if group.is_empty() {
                        let hint = "长按画面拖动换位，长按边角拖动缩放";
                        board = board.child(
                            at(0., top, width, 32.)
                                .flex()
                                .items_center()
                                .child(label(hint, 13., t.muted)),
                        );
                        top += 36.;
                    }
                }
                if width < 420. {
                    board = board.child(tap(
                        at(0., top, width, 44.)
                            .flex()
                            .items_center()
                            .justify_end()
                            .child(label("修改当前布局", 14., t.accent)),
                        Action::Grid(GridAction::Open),
                        cx,
                    ));
                    top += 44.;
                }
                height = height.min(top);
                div()
                    .id(if custom {
                        "custom-layouts"
                    } else {
                        "ordinary-layouts"
                    })
                    .w(px(width))
                    .h(px(height))
                    .overflow_y_scroll()
                    .child(board.h(px(top)))
                    .into_any_element()
            };
        let ph = height + 120.;
        let panel = at(12., h - size.bottom - ph, size.width, ph)
            .occlude()
            .bg(rgb(t.bg))
            .rounded(px(15.))
            .border_1()
            .border_color(rgb(t.line))
            .shadow_lg()
            .px(px(15.))
            .pt(px(4.))
            .pb(px(12.))
            .gap(px(4.))
            .flex()
            .flex_col()
            .child(title)
            .child(tabs)
            .child(
                div()
                    .w(px(width))
                    .h(px(height))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(content),
            );
        tap(
            at(0., 0., w, h)
                .occlude()
                .bg(rgba(0x00000026))
                .child(tap(panel, Action::Stay, cx)),
            Action::Dismiss,
            cx,
        )
    }
}

// Qt layouts.thumbnail: dark surround, neutral cells, a blue main picture.
fn layout_icon(rects: &[Rect], kind: Option<Snap>, tall: bool, cw: f32) -> Div {
    let w = (cw - 12.).min(if tall {
        62.
    } else if kind.is_some() {
        98.
    } else {
        78.
    });
    let h = if tall { 108. } else { w * 0.55 };
    let mut tile = div()
        .relative()
        .w(px(w))
        .h(px(h))
        .rounded(px(6.))
        .bg(rgb(0x191b1e));
    let unit = rects.iter().map(|r| r.w * r.h).fold(1f32, f32::min);
    for r in rects {
        let big = if tall {
            r.w > 0.99
        } else {
            r.w * r.h > unit * 1.35
        };
        tile = tile.child(
            at(
                3. + r.x * (w - 6.) + 1.25,
                3. + r.y * (h - 6.) + 1.25,
                (r.w * (w - 6.) - 2.5).max(1.),
                (r.h * (h - 6.) - 2.5).max(1.),
            )
            .rounded(px(2.5))
            .bg(rgb(if big { 0x58bade } else { 0xa4a7ac })),
        );
    }
    if kind == Some(Snap::Aspect) {
        tile = tile.child(
            at((w - 38.) / 2., (h - 18.) / 2., 38., 18.)
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x155872))
                .rounded(px(4.))
                .child(label("16:9", 11., WHITE)),
        );
    }
    tile
}
