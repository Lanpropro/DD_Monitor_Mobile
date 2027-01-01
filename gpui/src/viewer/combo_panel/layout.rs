//! Desktop-style room snapshots embedded in the layout picker.
use super::*;

fn button(title: &'static str, edit: C, primary: bool, t: Theme, cx: &Context<Viewer>) -> Div {
    tap(
        label(title, 14., if primary { WHITE } else { t.text })
            .h(px(44.))
            .px(px(11.))
            .rounded(px(9.))
            .flex_shrink_0()
            .when(primary, |b| b.bg(rgb(BLUE)))
            .when(!primary, |b| b.hover(|s| s.bg(rgb(t.selected)))),
        Action::Combination(edit),
        cx,
    )
}

impl Viewer {
    fn combo_name_row(&self, width: f32, t: Theme, cx: &Context<Self>) -> Div {
        let edit = &self.combos;
        let caption = if edit.overwrite.is_some() {
            "确认覆盖"
        } else if matches!(edit.mode, Some(C::Update(_))) {
            "确认更新"
        } else {
            "保存"
        };
        let field = clipped(edit.name.clone(), 14., t.text).min_w_0().flex_1();
        #[cfg(target_os = "windows")]
        let field = self.inline_field(field, Some(INPUT), t, cx);
        #[cfg(target_os = "android")]
        let field = {
            let bounds = edit.name_bounds.clone();
            field
                .relative()
                .h(px(42.))
                .flex()
                .flex_col()
                .justify_center()
                .child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| {
                            bounds.set(
                                [b.origin.x, b.origin.y, b.size.width, b.size.height]
                                    .map(|n| f32::from(n) * w.scale_factor()),
                            );
                        },
                    )
                    .absolute()
                    .size_full(),
                )
        };
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .w_full()
            .flex_shrink_0()
            .when(width >= 400., |r| r.child(label("组合名称", 14., t.text)))
            .child(tap(
                div()
                    .h(px(44.))
                    .flex_1()
                    .min_w_0()
                    .px(px(9.))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .bg(rgb(t.rail))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(t.accent))
                    .child(field),
                Action::Combination(C::ChangeName),
                cx,
            ))
            .child(button(caption, C::Save, true, t, cx))
            .child(button("取消", C::Cancel, false, t, cx))
    }

    fn layout_combo_card(&self, set: &Combination, w: f32, t: Theme, cx: &Context<Self>) -> Div {
        let id = set.id;
        let active = self.combos.active == Some(id);
        let current = active
            && Combination::capture(&self.wall, id, set.name.clone(), set.fields)
                .is_ok_and(|captured| captured == *set);
        let mut head = div().flex().items_center().w_full().child(
            clipped(set.name.clone(), 15., t.text)
                .font_weight(FontWeight::SEMIBOLD)
                .flex_1()
                .min_w_0(),
        );
        if active {
            head = head.child(label(
                if current { "当前" } else { "已调整" },
                12.,
                t.accent,
            ));
        }
        let confirming = matches!(self.combos.mode, Some(C::Delete(i) | C::Inspect(i)) if i == id);
        if !confirming {
            head = head
                .child(glyph_button(
                    "rename",
                    "重命名组合",
                    Action::Combination(C::Rename(id)),
                    false,
                    t,
                    cx,
                ))
                .child(glyph_button(
                    "close",
                    "删除组合",
                    Action::Combination(C::Delete(id)),
                    false,
                    t,
                    cx,
                ));
        }
        let card = div()
            .w(px(w))
            .p(px(10.))
            .bg(rgb(t.card))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(if current { t.accent } else { t.line }))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(head.h(px(48.)));
        let inner = w - 22.;
        let h = (inner * 0.60).min(150.);
        if confirming {
            let (message, title, action) = if self.combos.mode == Some(C::Delete(id)) {
                (
                    "删除此组合？当前播放保持不变。".to_string(),
                    "确认删除",
                    C::ConfirmDelete(id),
                )
            } else {
                let removed = set
                    .removed(&self.wall)
                    .map(|p| self.room_name(p))
                    .collect::<Vec<_>>();
                (
                    format!("应用后将移出 {}", removed.join("、")),
                    "应用组合",
                    C::Apply(id),
                )
            };
            return card
                .child(
                    div()
                        .id(("removed-rooms", id as usize))
                        .h(px(h))
                        .overflow_y_scroll()
                        .text_size(px(14.))
                        .text_color(rgb(t.text))
                        .child(message),
                )
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .gap(px(6.))
                        .child(button(title, action, true, t, cx))
                        .child(button("取消", C::Cancel, false, t, cx)),
                );
        }
        let count = set.slots.iter().flatten().count();
        let thumbnail = self
            .combo_thumbnail(set, inner, h, true, t)
            .rounded(px(8.))
            .bg(rgb(t.rail));
        tap(
            card.child(thumbnail).child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .child(
                        clipped(
                            format!("{} · {count} 个直播间", set.grid.name),
                            13.,
                            t.muted,
                        )
                        .min_w_0()
                        .flex_1(),
                    )
                    .child(button("更新", C::Update(id), false, t, cx)),
            ),
            Action::Combination(C::Inspect(id)),
            cx,
        )
    }

    pub(in crate::viewer) fn layout_combos(
        &self,
        width: f32,
        height: f32,
        cx: &Context<Self>,
    ) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let edit = &self.combos;
        let form = matches!(edit.mode, Some(C::New | C::Update(_) | C::Rename(_)));
        let options = form && !matches!(edit.mode, Some(C::Rename(_)));
        let mut panel = div()
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .gap(px(8.));
        let mut content = div().flex().flex_col().gap(px(8.)).w_full();
        if form {
            panel = panel.child(self.combo_name_row(width, t, cx));
        } else {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .flex_shrink_0()
                    .child(
                        clipped("保存布局、主播位置和每格声音", 13., t.muted)
                            .flex_1()
                            .min_w_0(),
                    )
                    .child(button("保存当前组合…", C::New, true, t, cx)),
            );
        }
        if let Some(error) = edit.error {
            content = content.child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(t.accent))
                    .child(error),
            );
        }
        if options {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .child(
                        clipped("房间、格位与分隔比例始终保存", 13., t.muted)
                            .min_w_0()
                            .flex_1(),
                    )
                    .child(button(
                        if edit.expanded {
                            "收起选项"
                        } else {
                            "更多选项"
                        },
                        C::Options,
                        false,
                        t,
                        cx,
                    )),
            );
            if edit.expanded {
                content = content.child(self.combo_options(width, t, cx));
            }
        }
        let sets = &self.follows.data.sets.entries;
        let columns = if width >= 490. { 2 } else { 1 };
        let card_width = ((width + 10.) / columns as f32 - 10.).min(310.);
        if sets.is_empty() && !form {
            content = content
                .child(label("尚未保存直播间组合", 15., t.muted).h(px((height - 60.).max(48.))));
        }
        for row in sets.chunks(columns) {
            let mut line = div()
                .flex()
                .justify_center()
                .gap(px(10.))
                .w_full()
                .flex_shrink_0();
            for item in row {
                let card = self.layout_combo_card(item, card_width, t, cx);
                line = line.child(card);
            }
            content = content.child(line);
        }
        panel.child(
            div()
                .id(if form {
                    "layout-combo-form"
                } else {
                    "layout-combo-grid"
                })
                .flex_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .child(content),
        )
    }
}
