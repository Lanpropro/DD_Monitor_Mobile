use super::*;
use crate::grid::GridAction::{self, *};

impl Viewer {
    pub(super) fn dividers(&self, w: f32, h: f32) -> Div {
        let mut handles = div().absolute().top_0().left_0();
        if self.wall.layouts.locked(self.wall.preset) {
            return handles;
        }
        for edge in self.wall.layouts.edges(self.wall.preset) {
            let d = edge.divider;
            let active = self
                .divider
                .is_some_and(|a| a.vertical == d.vertical && a.index == d.index);
            let mid = (edge.start + edge.end) / 2.;
            let span = (edge.end - edge.start) * if d.vertical { h } else { w };
            let len = (span * 0.4).min(48.);
            let handle = if d.vertical {
                at(w * edge.position - 2., h * mid - len / 2., 4., len)
            } else {
                at(w * mid - len / 2., h * edge.position - 2., len, 4.)
            };
            handles =
                handles.child(
                    handle
                        .rounded_full()
                        .bg(rgb(if active { BLUE } else { MUTED })),
                );
        }
        handles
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
        let locked = draft.locked();
        let editable = !locked && !draft.preset();
        let grid = draft.grid();
        let tiles = grid.cells();
        let selected = draft.selection();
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
            let active = selected.as_ref().map_or(
                draft.first == Some(i) || draft.second == Some(i),
                |region| region.contains(&i),
            );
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
            .bg(rgb(if active { 0x165974 } else { 0x3c4044 }))
            .when(active, |e| {
                e.border_2()
                    .border_color(rgb(if selected.is_some() { BLUE } else { 0xfb7299 }))
            })
            .child(label((i + 1).to_string(), 16., WHITE));
            preview = preview.child(if editable {
                tap(node, Action::Grid(Select(i)), cx)
            } else {
                node
            });
        }
        let line = draft.line();
        if !locked {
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
        let mut sizes = row().child(label("新建", 14., t.muted).w(px(44.)));
        for n in 2..=4 {
            sizes = sizes.child(button(
                &format!("{n} × {n}"),
                New(n),
                !draft.preset() && grid.dimensions() == (n, n),
                true,
            ));
        }
        let hint = if locked {
            "解锁后可调整布局，画面仍可正常换位"
        } else if draft.preset() {
            "复制后可合并或拆分，长按墙上分隔线可调比例"
        } else if selected.is_none() {
            "选区跨过已合并的画面，请先拆分或重选"
        } else if draft.first.is_none() {
            "点矩形的两个对角格合并，点已合并的格子拆分"
        } else if draft.can_split() {
            "点拆分恢复网格，也可以继续选择对角格"
        } else if draft.second.is_none() {
            "再点一个对角格，选中整个矩形"
        } else {
            "已选中蓝色区域，再点一次可取消"
        };
        let workbench = div()
            .w(px(left))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(sizes)
            .child(preview)
            .child(label(hint, 13., t.muted).h(px(20.)).overflow_hidden())
            .child(
                row()
                    .child(button(
                        "合并",
                        Merge,
                        false,
                        editable && draft.second.is_some() && selected.is_some(),
                    ))
                    .child(button("拆分", Split, false, editable && draft.can_split()))
                    .child(symbol(
                        "reset",
                        "重置比例",
                        Reset,
                        false,
                        !locked && line.is_some(),
                    )),
            );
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
        let adjustable = !locked && line.is_some();
        let ratio = row()
            .child(button(&line_title, NextLine, false, adjustable))
            .child(symbol("minus", "减小比例", Nudge(-1), false, adjustable))
            .child(symbol("plus", "增大比例", Nudge(1), false, adjustable));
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
            .child(
                row()
                    .child(name_row.flex_1().min_w_0())
                    .child(symbol("copy", "复制布局", Copy, false, true))
                    .child(symbol(
                        if locked { "lock" } else { "unlock" },
                        if locked {
                            "解锁比例"
                        } else {
                            "锁定比例"
                        },
                        Lock,
                        locked,
                        true,
                    )),
            )
            .child(ratio)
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
        let body_h = (height - 156.).min(if compact { 872. } else { preview_h + 152. });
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
