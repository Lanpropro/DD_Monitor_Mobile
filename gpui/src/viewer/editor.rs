use super::*;
use crate::grid::GridAction::{self, *};

impl Viewer {
    // Clip the desktop WallPaneBorder outline to the side being dragged.
    pub(super) fn active_edge(&self, tile: Div, slot: usize, width: f32, height: f32) -> Div {
        let Some(drag) = self.divider.filter(|drag| drag.slot == slot) else {
            return tile;
        };
        let (x, y, w, h) = if drag.divider.vertical {
            (
                if drag.trailing { width - 10. } else { 0. },
                0.,
                10.,
                height,
            )
        } else {
            (
                0.,
                if drag.trailing { height - 10. } else { 0. },
                width,
                10.,
            )
        };
        tile.child(
            at(x, y, w, h).overflow_hidden().child(
                at(-x, -y, width, height)
                    .rounded(px(10.))
                    .border(px(3.))
                    .border_color(rgb(0x38bdf8)),
            ),
        )
    }

    pub(super) fn editor(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let layouts = &self.wall.layouts;
        let draft = layouts.draft.as_ref().expect("Open creates a layout draft");
        let t = Theme::new(self.wall.profile.prefs.light);
        let button = |name: &str, action: GridAction, active: bool, enabled: bool| {
            let control = label(name.to_owned(), 15., if active { t.accent } else { t.text })
                .rounded(px(8.))
                .h(px(48.))
                .flex_1()
                .bg(rgb(if active { t.selected } else { t.card }))
                .when(active, |e| {
                    e.border_1()
                        .border_color(rgb(t.accent))
                        .font_weight(FontWeight::SEMIBOLD)
                });
            if enabled {
                tap(control, Action::Grid(action), cx)
            } else {
                control.opacity(0.46)
            }
        };
        let row = || {
            div()
                .w_full()
                .flex()
                .items_center()
                .h(px(48.))
                .gap(px(8.))
                .flex_shrink_0()
        };
        let symbol = |name, title: &'static str, action, active, enabled| {
            if enabled {
                glyph_button(name, title, Action::Grid(action), active, t, cx)
            } else {
                div()
                    .size(px(48.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(0.46)
                    .child(icon(name, 21., t.muted))
            }
        };
        let grid = draft.grid();
        let tiles = grid.cells();
        let compact = width < 736.;
        let panel_w = (width - 32.).min(920.);
        let left = if compact {
            panel_w - 40.
        } else {
            (panel_w - 64.) * 0.54
        };
        let preview_h = (left * 0.6).clamp(212., 264.);
        let mut preview = div()
            .relative()
            .w(px(left))
            .h(px(preview_h))
            .flex_shrink_0()
            .rounded(px(12.))
            .bg(rgb(0x101114));
        for (i, cell) in tiles.iter().enumerate() {
            let node = at(
                cell.x * left + 3.,
                cell.y * preview_h + 3.,
                cell.w * left - 6.,
                cell.h * preview_h - 6.,
            )
            .overflow_hidden()
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x3c4044))
            .child(label((i + 1).to_string(), 16., WHITE));
            preview = preview.child(node);
        }
        let line = draft.line();
        if grid.snap.is_none() {
            for edge in grid.edges() {
                if line.is_some_and(|l| l.divider == edge.divider) {
                    let segment = if edge.divider.vertical {
                        at(
                            left * edge.position - 1.5,
                            preview_h * edge.start,
                            3.,
                            preview_h * (edge.end - edge.start),
                        )
                    } else {
                        at(
                            left * edge.start,
                            preview_h * edge.position - 1.5,
                            left * (edge.end - edge.start),
                            3.,
                        )
                    };
                    preview = preview.child(segment.rounded_full().bg(rgb(BLUE)));
                }
            }
        }
        let workbench = div()
            .w(px(left))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(preview)
            .child(label(
                if grid.snap.is_some() {
                    "在直播墙上长按画面边角拖动缩放"
                } else {
                    "长按直播墙上的画面边缘可调整比例"
                },
                13.,
                t.muted,
            ));
        let mut other = row();
        for (title, mode) in [("通用", None), ("横屏", Some(false)), ("竖屏", Some(true))] {
            other = other.child(button(
                title,
                Direction(mode),
                draft.portrait() == mode,
                !draft.preset(),
            ));
        }
        let name = layouts.draft_name().to_owned();
        let mut name_row = row().px(px(12.)).rounded(px(8.)).bg(rgb(t.card)).child(
            label(name, 15., t.text)
                .flex_1()
                .justify_start()
                .overflow_hidden(),
        );
        if !draft.preset() {
            name_row = tap(
                name_row.child(icon("rename", 18., t.accent)),
                Action::Grid(Rename),
                cx,
            );
        }
        let line_title = line.map_or_else(
            || "无分隔线".to_string(),
            |edge| {
                format!(
                    "切换{}线  {:.0}%",
                    if edge.divider.vertical { "竖" } else { "横" },
                    edge.position * 100.
                )
            },
        );
        let adjustable = grid.snap.is_none() && line.is_some();
        let ratio = row()
            .child(button(&line_title, NextLine, false, adjustable))
            .child(symbol("minus", "减小比例", Nudge(-1), false, adjustable))
            .child(symbol("plus", "增大比例", Nudge(1), false, adjustable))
            .child(symbol("reset", "重置比例", Reset, false, adjustable));
        let pair = draft.pair();
        let adjacent = |forward: bool| {
            let n = layouts.len();
            let current = pair.unwrap_or(if forward { n - 1 } else { 0 });
            let index = (1..=n)
                .map(|k| (current + if forward { k } else { n - k }) % n)
                .find(|i| draft.can_pair(*i))
                .unwrap();
            Pair(index)
        };
        let pairing = row()
            .child(symbol(
                "back",
                "上一个配对布局",
                adjacent(false),
                false,
                true,
            ))
            .child(
                button(
                    pair.map_or("未关联", |i| layouts.name(i)),
                    Pair(pair.unwrap_or(0)),
                    pair.is_some(),
                    pair.is_some(),
                )
                .overflow_hidden(),
            )
            .child(symbol(
                "right",
                "下一个配对布局",
                adjacent(true),
                false,
                true,
            ));
        let controls = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(if compact { left } else { panel_w - left - 64. }))
            .child(row().child(name_row.flex_1().min_w_0()).child(symbol(
                "copy",
                "复制布局",
                Copy,
                false,
                true,
            )))
            .when(adjustable, |c| c.child(ratio))
            .child(label("适用方向", 13., t.muted).h(px(20.)).justify_start())
            .child(other)
            .child(
                label("旋转配对 · 点名称解除", 13., t.muted)
                    .h(px(20.))
                    .justify_start(),
            )
            .child(pairing)
            .child(
                label(
                    if pair.is_some_and(|i| layouts.pair(i).is_some_and(|old| draft.can_pair(old)))
                    {
                        "保存后将替换对方原有配对"
                    } else if layouts.save_as_new() {
                        "保存后请在布局目录选择新布局"
                    } else {
                        "调整比例不会移除房间"
                    },
                    13.,
                    t.muted,
                )
                .h(px(20.)),
            );
        let head = row()
            .justify_between()
            .child(glyph_button(
                "back",
                "取消编辑",
                Action::Layouts,
                false,
                t,
                cx,
            ))
            .child(t.heading(format!("编辑布局 · {} 格", tiles.len())))
            .child(tap(
                label(
                    if layouts.save_as_new() {
                        "另存"
                    } else {
                        "保存"
                    },
                    15.,
                    WHITE,
                )
                .h_full()
                .w(px(72.))
                .rounded(px(8.))
                .bg(rgb(0x007ba8)),
                Action::Grid(Save),
                cx,
            ));
        let content = div()
            .w_full()
            .flex()
            .when(compact, |d| d.flex_col())
            .gap(px(24.))
            .child(workbench)
            .child(controls);
        let body_h = (height - 156.).min(if compact { 872. } else { preview_h + 108. });
        let panel = div()
            .w(px(panel_w))
            .flex()
            .flex_col()
            .gap(px(16.))
            .p(px(20.))
            .rounded(px(16.))
            .bg(rgb(t.bg))
            .child(head)
            .child(
                div()
                    .id("grid-editor")
                    .w_full()
                    .h(px(body_h))
                    .overflow_y_scroll()
                    .child(content),
            );
        tap(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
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
