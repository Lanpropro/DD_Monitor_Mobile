//! Single-line editor for the Android text requests in the Windows preview.
use super::*;
use serde::Deserialize;
use std::ops::Range;

#[derive(Deserialize)]
pub(in crate::viewer) struct Prompt {
    #[serde(skip)]
    pub(super) inline: bool,
    token: Option<usize>,
    title: String,
    #[serde(default)]
    hint: String,
    #[serde(default)]
    value: String,
    limit: usize,
    #[serde(skip)]
    selected: Range<usize>,
    #[serde(skip)]
    marked: Option<Range<usize>>,
}

impl Prompt {
    pub(super) fn open(data: &str) -> Option<Self> {
        let mut input: Self = serde_json::from_str(data).ok()?;
        if input.title == "B 站直播间" && !video_bridge::is_live() {
            input.hint = "离线示例房号 1001 至 1004".into();
        }
        input.selected = 0..input.len();
        Some(input)
    }
    fn display(&self) -> String {
        let cursor = self.byte(self.selected.end);
        let start = self.value[..cursor]
            .char_indices()
            .rev()
            .nth(18)
            .map_or(0, |(i, _)| i);
        format!("{}│{}", &self.value[start..cursor], &self.value[cursor..])
    }
    fn len(&self) -> usize {
        self.value.encode_utf16().count()
    }
    // GPUI input ranges are UTF-16 offsets. Never split a surrogate pair.
    fn byte(&self, offset: usize) -> usize {
        let mut at = 0;
        for (i, c) in self.value.char_indices() {
            at += c.len_utf16();
            if at > offset {
                return i;
            }
        }
        self.value.len()
    }
    fn replace(&mut self, range: Option<Range<usize>>, text: &str) {
        let r = range
            .or(self.marked.take())
            .unwrap_or_else(|| self.selected.clone());
        let start = self.byte(r.start);
        let end = self.byte(r.end).max(start);
        let available = self
            .limit
            .saturating_sub(self.value.chars().count() - self.value[start..end].chars().count());
        let inserted: String = text
            .chars()
            .filter(|c| !c.is_control())
            .take(available)
            .collect();
        let cursor = self.value[..start].encode_utf16().count() + inserted.encode_utf16().count();
        self.value.replace_range(start..end, &inserted);
        self.selected = cursor..cursor;
    }
}

impl Viewer {
    pub(in crate::viewer) fn search_active(&self) -> bool {
        self.desktop
            .prompt
            .as_ref()
            .is_some_and(|p| p.inline && p.token.is_none())
    }

    pub(in crate::viewer) fn start_combo_name(&mut self) {
        self.start_inline(self.combos.name.clone(), Some(combo_panel::INPUT), 24);
    }

    pub(in crate::viewer) fn stop_combo_name(&mut self) {
        if self
            .desktop
            .prompt
            .as_ref()
            .is_some_and(|p| p.inline && p.token == Some(combo_panel::INPUT))
        {
            self.desktop.prompt = None;
        }
    }

    pub(in crate::viewer) fn start_search(&mut self) {
        self.start_inline(self.follows.query.clone(), None, 80);
    }

    fn start_inline(&mut self, value: String, token: Option<usize>, limit: usize) {
        if self.desktop.prompt.is_some() {
            return;
        }
        let end = value.encode_utf16().count();
        self.desktop.prompt = Some(Prompt {
            inline: true,
            token,
            title: String::new(),
            hint: String::new(),
            value,
            limit,
            selected: if token.is_some() { 0..end } else { end..end },
            marked: None,
        });
    }

    fn sync_inline(&mut self) {
        if let Some(p) = self
            .desktop
            .prompt
            .as_ref()
            .filter(|p| p.inline && p.marked.is_none())
        {
            if p.token == Some(combo_panel::INPUT) {
                self.combos.set_name(&p.value);
            } else if self.follows.query != p.value {
                self.follows.query.clone_from(&p.value);
                self.refilter();
            }
        }
    }

    pub(in crate::viewer) fn search_field(&self, field: Div, t: Theme, cx: &Context<Self>) -> Div {
        self.inline_field(field, None, t, cx)
    }

    pub(in crate::viewer) fn inline_field(
        &self,
        field: Div,
        token: Option<usize>,
        t: Theme,
        cx: &Context<Self>,
    ) -> Div {
        let Some(p) = self
            .desktop
            .prompt
            .as_ref()
            .filter(|p| p.inline && p.token == token)
        else {
            return field;
        };
        let focus = self.desktop.focus.clone();
        let entity = cx.entity();
        div()
            .relative()
            .min_w_0()
            .flex_1()
            .flex()
            .items_center()
            .h(px(44.))
            .child(
                follows::clipped(p.display(), 14., t.text)
                    .when(!p.selected.is_empty(), |n| n.bg(rgb(t.selected))),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, w, cx| {
                        w.handle_input(&focus, ElementInputHandler::new(b, entity), cx)
                    },
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down_out(cx.listener(|v, _, _, cx| {
                if v.desktop.prompt.as_ref().is_some_and(|p| p.inline) {
                    v.finish_prompt(true, cx)
                }
            }))
    }

    fn finish_prompt(&mut self, accept: bool, cx: &mut Context<Self>) {
        let Some(input) = self.desktop.prompt.take() else {
            return;
        };
        if input.inline {
            cx.notify();
            return;
        }
        if let Some(token) = input.token {
            video_bridge::reply(
                token,
                if accept {
                    format!("text:{}", input.value)
                } else {
                    "cancel".into()
                },
            );
        } else if accept {
            video_bridge::reply(0, format!("name:{}", input.value));
        }
        cx.notify()
    }

    pub(in crate::viewer) fn prompt_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(input) = &mut self.desktop.prompt else {
            return;
        };
        let k = e.keystroke.key.as_str();
        if input.marked.is_some() {
            return;
        }
        match k {
            "escape" | "enter" => {
                let combo = input.inline && input.token == Some(combo_panel::INPUT);
                self.finish_prompt(k == "enter", cx);
                if combo {
                    use crate::combinations::Edit;
                    self.edit_combo(
                        if k == "enter" {
                            Edit::Save
                        } else {
                            Edit::Cancel
                        },
                        cx,
                    );
                }
                return;
            }
            "a" if e.keystroke.modifiers.control => input.selected = 0..input.len(),
            "v" if e.keystroke.modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    input.replace(None, &text);
                }
            }
            "backspace" | "delete" => {
                if input.selected.is_empty() {
                    if k == "backspace" {
                        input.selected.start = input.selected.start.saturating_sub(1);
                    } else if let Some(c) =
                        input.value[input.byte(input.selected.end)..].chars().next()
                    {
                        input.selected.end += c.len_utf16();
                    }
                }
                input.replace(None, "");
            }
            "home" | "end" | "left" | "right" => {
                let caret = match k {
                    "home" => 0,
                    "end" => input.len(),
                    "left" => input.value[..input.byte(input.selected.start.saturating_sub(1))]
                        .encode_utf16()
                        .count(),
                    _ => {
                        input.selected.end
                            + input.value[input.byte(input.selected.end)..]
                                .chars()
                                .next()
                                .map_or(0, char::len_utf16)
                    }
                };
                input.selected = caret..caret;
            }
            _ => return,
        }
        self.sync_inline();
        w.notify_text_input_changed(&self.desktop.focus);
        cx.notify();
    }

    pub(super) fn prompt_overlay(&self, p: &Prompt, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let focus = self.desktop.focus.clone();
        let entity = cx.entity();
        let action = |title: &'static str, accept: bool| {
            label(title, 15., if accept { WHITE } else { t.text })
                .w(px(86.))
                .h(px(48.))
                .rounded(px(8.))
                .bg(rgb(if accept { 0x007da8 } else { t.bg }))
                .cursor_pointer()
                .id(if accept {
                    "prompt-confirm"
                } else {
                    "prompt-cancel"
                })
                .active(|s| s.opacity(0.76))
                .on_click(cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.finish_prompt(accept, cx)
                }))
        };
        let text = p.display();
        div()
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .occlude()
            .bg(rgba(0x00000078))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(13.))
                    .rounded(px(14.))
                    .bg(rgb(t.card))
                    .p(px(20.))
                    .w(px(440.))
                    .max_w(relative(0.92))
                    .child(label(p.title.clone(), 17., t.text))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .items_center()
                            .h(px(46.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .bg(rgb(t.bg))
                            .border_1()
                            .border_color(rgb(t.accent))
                            .child(
                                follows::clipped(text, 16., t.text)
                                    .when(!p.selected.is_empty(), |n| n.bg(rgb(t.selected))),
                            )
                            .child(
                                canvas(
                                    |_, _, _| (),
                                    move |b, _, w, cx| {
                                        w.handle_input(
                                            &focus,
                                            ElementInputHandler::new(b, entity),
                                            cx,
                                        )
                                    },
                                )
                                .absolute()
                                .size_full(),
                            ),
                    )
                    .child(follows::clipped(
                        if p.hint.is_empty() {
                            "Enter 确定，Esc 取消".into()
                        } else {
                            p.hint.clone()
                        },
                        13.,
                        t.muted,
                    ))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(action("取消", false))
                            .child(action("确定", true)),
                    ),
            )
    }
}

impl EntityInputHandler for Viewer {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let input = self.desktop.prompt.as_ref()?;
        input
            .value
            .get(input.byte(r.start)..input.byte(r.end))
            .map(str::to_string)
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.desktop.prompt.as_ref()?.selected.clone(),
            reversed: false,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.desktop.prompt.as_ref()?.marked.clone()
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = &mut self.desktop.prompt {
            input.marked = None;
            self.sync_inline();
            cx.notify()
        }
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(input) = &mut self.desktop.prompt {
            input.replace(r, s);
            self.sync_inline();
            w.notify_text_input_changed(&self.desktop.focus);
            cx.notify();
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(input) = &mut self.desktop.prompt {
            let start = r
                .as_ref()
                .or(input.marked.as_ref())
                .unwrap_or(&input.selected)
                .start;
            input.replace(r, s);
            let end = input.selected.end;
            input.marked = (start < end).then_some(start..end);
            if let Some(sel) = sel {
                input.selected = (start + sel.start).min(end)..(start + sel.end).min(end);
            }
            w.notify_text_input_changed(&self.desktop.focus);
            cx.notify()
        }
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        b: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(b)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Prompt;

    #[test]
    fn text_requests_use_utf16_and_enforce_limits() {
        let mut p = Prompt::open(r#"{"title":"搜索","value":"标题","token":5,"limit":3}"#).unwrap();
        p.replace(None, "海🌊岸外");
        assert_eq!(p.value, "海🌊岸");
        p.marked = Some(1..3);
        p.replace(None, "边\n");
        assert_eq!(p.value, "海边岸");
        assert_eq!(p.selected, 2..2);
    }
}
