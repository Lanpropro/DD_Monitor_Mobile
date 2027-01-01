use super::*;
use crate::catalog::{Group, Room, Sort, Status, View};
use crate::following::{Input, Panel};
pub(super) struct CoverGrid {
    pub(super) state: ListState,
    first: RefCell<Vec<usize>>,
    layout: Cell<(usize, f32)>,
    groups: ScrollHandle,
    #[cfg(target_os = "android")]
    pub(super) search_bounds: std::rc::Rc<Cell<[f32; 4]>>,
}

impl CoverGrid {
    pub(super) fn new() -> Self {
        Self {
            state: ListState::new(0, ListAlignment::Top, px(240.)),
            first: Default::default(),
            layout: Default::default(),
            groups: ScrollHandle::new(),
            #[cfg(target_os = "android")]
            search_bounds: Default::default(),
        }
    }
}

fn cover_columns(width: f32, preferred: usize) -> usize {
    let max = ((width + 12.) / 198.).floor().max(1.) as usize;
    if preferred == 0 { 4 } else { preferred }.min(max)
}

#[cfg(test)]
mod tests {
    use super::cover_columns;
    #[test]
    fn cover_density_is_independent_of_result_count() {
        assert_eq!(cover_columns(1232., 0), 4);
        assert_eq!(cover_columns(1232., 5), 5);
        assert_eq!(cover_columns(1232., 6), 6);
        assert_eq!(cover_columns(740., 5), 3);
        assert_eq!(cover_columns(320., 0), 1);
    }
}

pub(super) fn button(
    title: impl Into<SharedString>,
    action: F,
    active: bool,
    t: Theme,
    cx: &Context<Viewer>,
) -> Div {
    tap(
        label(title, 14., if active { t.accent } else { t.text })
            .px(px(14.))
            .h(px(48.))
            .rounded(px(8.))
            .flex_shrink_0()
            .bg(rgb(if active { t.selected } else { t.card })),
        Action::Follow(action),
        cx,
    )
}
pub(super) fn clipped(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .child(text.into())
}
pub(super) fn identity(r: &Room) -> String {
    format!(
        "{} · {}",
        if r.platform == "bilibili" {
            "B 站"
        } else {
            r.platform.as_str()
        },
        r.id
    )
}
pub(super) fn state(r: &Room) -> (&'static str, u32) {
    match r.live {
        Some(true) => ("直播中", 0xfb7299),
        Some(false) => ("未开播", 0xaaaaaf),
        None => ("状态未知", 0xffb766),
    }
}
pub(super) fn elapsed(since: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let min = now.saturating_sub(since) / 60;
    if since == 0 {
        "未知".into()
    } else if min == 0 {
        "不到 1 分钟".into()
    } else if min >= 1440 {
        format!("{} 天", min / 1440)
    } else if min < 60 {
        format!("{min} 分钟")
    } else if min % 60 == 0 {
        format!("{} 小时", min / 60)
    } else {
        format!("{} 小时 {} 分", min / 60, min % 60)
    }
}
impl Viewer {
    pub(super) fn refilter(&mut self) {
        self.follows.filter();
        self.anchor.set(None);
        self.list.state.scroll_to(ListOffset::default())
    }
    pub(super) fn remember_anchor(&self) {
        let row = self.list.state.logical_scroll_top().item_ix;
        self.anchor.set(self.list.first.borrow().get(row).copied());
    }
    pub(super) fn refresh_order(&mut self) {
        self.remember_anchor();
        let new = self.follows.data.filtered(&self.follows.query);
        if self.follows.visible != new {
            self.follows.visible = new
        } else {
            self.anchor.set(None)
        }
    }
    pub(super) fn room_image(&self, r: &Room, avatar: bool) -> Option<Arc<RenderImage>> {
        #[cfg(target_os = "windows")]
        if self.offline_preview() {
            return (crate::video_bridge::FIRST
                ..crate::video_bridge::FIRST + crate::model::ROOMS.len())
                .contains(&r.id)
                .then(|| self.desktop.art(r.id));
        }
        self.photos
            .borrow_mut()
            .get(if avatar { &r.avatar } else { &r.cover }, avatar)
    }
    pub(super) fn avatar(&self, r: &Room, side: f32) -> Div {
        let face = self.room_image(r, true);
        let circle = div()
            .size(px(side))
            .flex_shrink_0()
            .overflow_hidden()
            .rounded_full()
            .bg(rgb(0x285368))
            .flex()
            .items_center()
            .justify_center();
        match face {
            Some(image) => circle.child(
                img(image)
                    .size_full()
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            ),
            None => circle.child(label(
                r.name.chars().take(1).collect::<String>(),
                side * 0.4,
                WHITE,
            )),
        }
    }
    pub(super) fn follow_card(
        &self,
        i: usize,
        w: f32,
        h: f32,
        view: View,
        t: Theme,
        cx: &Context<Self>,
    ) -> Div {
        let f = &self.follows;
        let e = &f.data.entries[i];
        let r = &e.room;
        let active = f.selected.iter().position(|v| *v == i);
        let on_wall = (r.platform == crate::following::BILI)
            .then(|| self.wall.room_slot(r.id))
            .flatten();
        let (status, dot) = state(r);
        let title = format!(
            "{}{}{}",
            if e.special { "★ " } else { "" },
            if e.pinned { "↑ " } else { "" },
            r.name
        );
        let more = if e.note.is_empty() {
            r.title.clone()
        } else {
            format!("{} · {}", e.note, r.title)
        };
        let side = if view == View::Avatar {
            (h - 86.).clamp(40., 82.)
        } else {
            46.
        };
        let mut tag = if let Some(slot) = on_wall {
            if slot >= self.wall.capacity() {
                "暂存中".into()
            } else if w < 215. && view == View::Cover {
                format!("第 {} 格", slot + 1)
            } else {
                format!("{} · 第 {} 格", status, slot + 1)
            }
        } else {
            status.to_string()
        };
        if f.failed.contains(&r.id) {
            tag = format!("上次 · {status}")
        }
        let badge = |fg: u32| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().size(px(7.)).rounded_full().bg(rgb(dot)))
                .child(label(tag.clone(), 12., fg))
        };
        let mut card = div()
            .relative()
            .w(px(w))
            .h(px(h))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(t.card));
        if view == View::Cover {
            card = card.bg(rgb(0x1b2630));
            let photo = self.room_image(r, false);
            let photo_available = photo.is_some();
            if let Some(photo) = photo {
                card = card.child(
                    img(photo)
                        .absolute()
                        .size_full()
                        .rounded(px(12.))
                        .object_fit(ObjectFit::Cover),
                )
            } else {
                card = card.child(
                    div()
                        .absolute()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(h >= 120. && !f.data.hide_avatar, |node| {
                            node.child(self.avatar(r, (h * 0.38).clamp(34., 82.)))
                        }),
                )
            }
            let mut caption = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .child(clipped(title, 17., WHITE).font_weight(FontWeight::SEMIBOLD));
            if f.data.details && (!f.data.show_identity || h >= 120.) && !more.is_empty() {
                caption = caption.child(clipped(more, 13., 0xdedfe2))
            }
            if f.data.show_identity {
                caption = caption.child(clipped(identity(r), 12., 0xdedfe2))
            }
            let bottom = div()
                .absolute()
                .bottom(px(if h < 125. { 5. } else { 13. }))
                .left(px(14.))
                .right(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(!f.data.hide_avatar && photo_available, |row| {
                    row.child(self.avatar(r, if w < 260. { 28. } else { 38. }))
                })
                .child(caption);
            card = card
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(12.))
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(rgba(0x07090d00), 0.26),
                            linear_color_stop(rgba(0x05070bf5), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(10.))
                        .top(px(10.))
                        .px(px(9.))
                        .h(px(26.))
                        .rounded(px(4.))
                        .bg(rgba(0x07090dc7))
                        .flex()
                        .gap(px(10.))
                        .items_center()
                        .child(badge(WHITE)),
                )
                .child(bottom);
        } else if view == View::Avatar {
            card = card
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(4.))
                .child(self.avatar(r, side))
                .child(clipped(title, 15., t.text).max_w(px(w - 12.)))
                .child(badge(t.muted))
                .child(label(
                    if f.data.details {
                        identity(r)
                    } else {
                        "B 站".into()
                    },
                    12.,
                    t.muted,
                ));
        } else {
            let mut words = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(clipped(title, 15., t.text).font_weight(FontWeight::SEMIBOLD));
            if f.data.details {
                words = words.child(clipped(more, 13., t.muted))
            }
            let small = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(badge(t.muted))
                .child(label(identity(r), 12., t.muted));
            let mut small = Some(small);
            if view == View::Compact {
                words = words.child(small.take().unwrap())
            }
            card = card
                .flex()
                .items_center()
                .gap(px(12.))
                .pl(px(12.))
                .pr(px(52.))
                .child(self.avatar(r, side))
                .child(words);
            if view == View::List {
                card = card
                    .child(clipped(f.data.groups[e.folder].clone(), 13., t.muted).max_w(px(120.)))
                    .child(small.unwrap());
            }
        }
        let action = if f.multi {
            F::Pick(i)
        } else {
            F::Open(Panel::Details(i))
        };
        let menu = tool(
            div()
                .absolute()
                .right_0()
                .top_0()
                .size(px(48.))
                .flex()
                .justify_center()
                .items_center()
                .child(
                    surface()
                        .rounded(px(4.))
                        .w(px(34.))
                        .h(px(28.))
                        .bg(if active.is_some() {
                            rgba(0x00a1d6ff)
                        } else {
                            rgba(0x111723b8)
                        })
                        .when(!f.multi, |b| b.child(icon("more", 20., WHITE)))
                        .when(f.multi, |b| match active {
                            Some(n) => b.child(label((n + 1).to_string(), 14., WHITE)),
                            None => b.child(
                                div()
                                    .size(px(15.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(rgb(WHITE)),
                            ),
                        }),
                ),
            if f.multi {
                "选择主播"
            } else {
                "主播详情"
            },
            Action::Follow(action),
            cx,
        );
        let hold = cx.listener(move |v, e: &LongPressEvent, win, cx| {
            if v.wall.page == Page::Follows
                && v.wall.overlay.is_none()
                && v.follows.target.is_none()
                && e.phase == TouchPhase::Started
            {
                win.prevent_default();
                cx.stop_propagation();
                v.activate(Action::Follow(F::Hold(i)), cx);
            }
        });
        let listener = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let clip = window.content_mask().bounds;
                window.on_mouse_event(move |e: &LongPressEvent, phase, w, cx| {
                    if phase.bubble()
                        && bounds.contains(&e.start_position)
                        && clip.contains(&e.start_position)
                    {
                        hold(e, w, cx)
                    }
                });
            },
        )
        .absolute()
        .size_full()
        .top_0()
        .left_0();
        tap(
            card.child(listener)
                .when(cfg!(target_os = "windows") && f.target.is_none(), |card| {
                    card.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |v, _, _, cx| {
                            cx.stop_propagation();
                            v.activate(Action::Follow(F::Hold(i)), cx);
                        }),
                    )
                })
                .when(f.target.is_none(), |c| c.child(menu))
                .when(active.is_some(), |c| c.border_2().border_color(rgb(BLUE))),
            Action::Follow(F::Pick(i)),
            cx,
        )
    }

    fn inline_filters(&self, t: Theme, cx: &Context<Self>) -> impl IntoElement {
        let c = &self.follows.data;
        let row = |id: &'static str, title: &'static str| {
            div()
                .id(id)
                .w_full()
                .h(px(48.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .overflow_x_scroll()
                .child(label(title, 14., t.muted).w(px(76.)).flex_shrink_0())
        };
        let option = |name: &'static str, action, active| {
            tap(
                div()
                    .flex_shrink_0()
                    .h(px(48.))
                    .flex()
                    .items_center()
                    .child(
                        label(name, 14., if active { t.accent } else { t.text })
                            .min_w(px(48.))
                            .px(px(12.))
                            .h(px(32.))
                            .rounded(px(4.))
                            .when(active, |b| b.bg(rgb(t.selected)))
                            .hover(|s| s.bg(rgba(0x00a1d61a))),
                    ),
                Action::Follow(action),
                cx,
            )
        };
        let mut status = row("follow-state", "直播状态");
        for (name, s) in [
            ("全部", Status::All),
            ("直播中", Status::Live),
            ("未开播", Status::Offline),
            ("未知", Status::Unknown),
        ] {
            status = status.child(option(name, F::Status(s), c.status == s));
        }
        if !c.platform.is_empty()
            || c.entries
                .iter()
                .any(|e| e.room.platform != crate::following::BILI)
        {
            status = status
                .child(option(
                    "全部平台",
                    F::Platform(false),
                    c.platform.is_empty(),
                ))
                .child(option("B 站", F::Platform(true), !c.platform.is_empty()));
        }
        let mut order = row("follow-sort", "排序方式");
        for (name, s) in [
            ("默认", Sort::Added),
            ("名称", Sort::Name),
            ("开播时间", Sort::Started),
            ("直播时长", Sort::Duration),
            ("观看频率", Sort::Frequency),
        ] {
            order = order.child(option(name, F::Sort(s), c.sort == s));
        }
        let mut columns = row("follow-columns", "显示列数");
        for (name, n) in [("自动", 0), ("3", 3), ("4", 4), ("5", 5), ("6", 6)] {
            columns = columns.child(option(name, F::Columns(n), c.columns == n));
        }
        let info = row("follow-info", "显示内容")
            .child(option("主播头像", F::Avatar, !c.hide_avatar))
            .child(option("直播标题", F::Details, c.details))
            .child(option("房间号", F::Identity, c.show_identity));
        div()
            .id("follow-options")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .bg(rgb(t.card))
            .rounded(px(8.))
            .child(
                status
                    .child(div().flex_1())
                    .child(option("重置筛选", F::Reset, false)),
            )
            .child(order)
            .child(columns)
            .child(info)
    }
    pub(super) fn page(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        if self.wall.page == Page::Mine {
            return self.mine(w, h, cx);
        }
        let t = Theme::new(self.wall.profile.prefs.light);
        let f = &self.follows;
        let c = &f.data;
        let top = if self.wall.dock == Dock::Tabs {
            60.
        } else {
            16.
        };
        let bottom = match self.wall.dock {
            Dock::Tabs => 40.,
            Dock::Bar => BAR_HEIGHT + 11.,
            Dock::Drawer => 102.,
        };
        let narrow = w < 740.;
        let warning = f.unreadable || f.unsaved || !f.failed.is_empty();
        let filtered = c.status != Status::All || c.group != Group::All || !c.platform.is_empty();
        let has_info = warning || f.target.is_some() || !f.message.is_empty() || f.pending() != 0;
        let filters_top = top + if narrow { 108. } else { 54. };
        let expanded = if f.filters_open {
            (h - filters_top - bottom - 190.).clamp(96., 192.)
        } else {
            0.
        };
        let info_top = filters_top + 48. + expanded;
        let y = info_top + if has_info { 54. } else { 14. };
        let height = (h - y - bottom - if f.multi { 65. } else { 0. }).max(80.);
        let width = w - if w >= 880. { 48. } else { 32. };
        let pad = (w - width) * 0.5;
        let mut header = at(pad, top, width, 50.)
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                label("关注", 20., t.text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_shrink_0(),
            )
            .child(
                label(
                    if filtered || !f.query.is_empty() {
                        format!("{} / {}", f.visible.len(), c.entries.len())
                    } else {
                        c.entries.len().to_string()
                    },
                    15.,
                    t.muted,
                )
                .justify_start()
                .flex_shrink_0()
                .w(px(24. + 17. * c.entries.len().to_string().len() as f32)),
            );
        let placeholder = if w >= 760. {
            "搜索主播、房号或拼音"
        } else {
            "搜索主播"
        };
        let text = if f.query.is_empty() {
            placeholder.to_owned()
        } else {
            f.query.clone()
        };
        let field = clipped(text, 14., if f.query.is_empty() { t.muted } else { t.text })
            .min_w_0()
            .flex_1();
        #[cfg(target_os = "windows")]
        let field = self.search_field(field, t, cx);
        #[cfg(target_os = "android")]
        let field = {
            let bounds = self.list.search_bounds.clone();
            field
                .relative()
                .h(px(44.))
                .justify_center()
                .flex()
                .flex_col()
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
        #[cfg(target_os = "windows")]
        let editing = self.search_active();
        #[cfg(target_os = "android")]
        let editing = f
            .requests
            .values()
            .any(|r| matches!(r, crate::following::Request::Text(Input::Search)));
        let live = c.status == Status::Live;
        let live_toggle = tap(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(7.))
                .h(px(48.))
                .px(px(6.))
                .child(
                    div()
                        .size(px(18.))
                        .border_1()
                        .rounded(px(4.))
                        .border_color(rgb(if live { t.accent } else { t.muted }))
                        .when(live, |b| {
                            b.bg(rgb(t.selected)).child(icon("check", 16., t.accent))
                        }),
                )
                .child(label("直播中", 14., t.text)),
            Action::Follow(F::Status(if live { Status::All } else { Status::Live })),
            cx,
        );
        header = header.child(tap(
            div()
                .h(px(48.))
                .pl(px(15.))
                .pr(px(if f.query.is_empty() && cfg!(target_os = "android") {
                    48.
                } else {
                    0.
                }))
                .max_w(px(390.))
                .min_w_0()
                .overflow_hidden()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(0.))
                .rounded(px(12.))
                .bg(rgb(t.rail))
                .child(div().mr(px(10.)).child(icon(
                    "search",
                    18.,
                    if editing { t.accent } else { t.muted },
                )))
                .child(field)
                .when(!f.query.is_empty(), |row| {
                    row.child(tap(
                        div()
                            .size(px(48.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                surface()
                                    .size(px(22.))
                                    .rounded_full()
                                    .bg(rgb(t.track))
                                    .child(icon("close", 14., t.text)),
                            ),
                        Action::Follow(F::ClearSearch),
                        cx,
                    ))
                }),
            Action::Follow(F::Prompt(Input::Search)),
            cx,
        ));
        let search_row = if narrow {
            let actions = at(pad, top + 54., width, 48.)
                .flex()
                .items_center()
                .justify_end()
                .gap(px(2.));
            Some(std::mem::replace(&mut header, actions))
        } else {
            None
        };
        header = header
            .child(live_toggle)
            .when(narrow || width >= 746., |row| row.child(div().flex_1()))
            .child(glyph_button(
                "refresh",
                "刷新关注",
                Action::Follow(F::Refresh),
                f.pending() != 0,
                t,
                cx,
            ));
        if let Some(target) = f.target {
            header = header.child(button(
                format!("第 {} 格 · 取消选人", target.slot + 1),
                F::CancelTarget,
                true,
                t,
                cx,
            ))
        } else if f.multi {
            header = header.child(glyph_button(
                "multiselect",
                "退出多选",
                Action::Follow(F::Clear),
                true,
                t,
                cx,
            ));
        } else {
            header = header
                .child(glyph_button(
                    "multiselect",
                    "多选",
                    Action::Follow(F::Manage),
                    false,
                    t,
                    cx,
                ))
                .child(div().w(px(1.)).h(px(20.)).bg(rgb(t.line)))
                .child(glyph_button(
                    "import_follows",
                    "导入关注",
                    Action::Follow(F::Import),
                    false,
                    t,
                    cx,
                ))
                .child(glyph_button(
                    "add",
                    "添加关注",
                    Action::Follow(F::Add),
                    true,
                    t,
                    cx,
                ));
        }
        let mut tabs = div()
            .id("follow-tabs")
            .flex_1()
            .min_w_0()
            .h(px(48.))
            .flex()
            .items_center()
            .track_scroll(&self.list.groups)
            .overflow_x_scroll();
        let groups = [(Group::All, "全部"), (Group::Special, "特别关注")]
            .into_iter()
            .chain(
                c.groups
                    .iter()
                    .enumerate()
                    .map(|(i, name)| (Group::Folder(i), name.as_str())),
            )
            .chain([(Group::Frequent, "经常观看")]);
        for (g, name) in groups {
            let active = c.group == g;
            let tab = label(
                name.to_owned(),
                14.,
                if active { t.accent } else { t.muted },
            )
            .px(px(13.))
            .flex_shrink_0()
            .h(px(48.))
            .relative()
            .when(active, |tab| {
                tab.font_weight(FontWeight::SEMIBOLD).child(
                    div()
                        .absolute()
                        .bottom(px(2.))
                        .w(px(24.))
                        .h(px(3.))
                        .rounded_full()
                        .bg(rgb(t.accent)),
                )
            });
            tabs = tabs.child(tap(tab, Action::Follow(F::Group(g)), cx));
        }
        let filters = at(pad, filters_top, width, 48.)
            .flex()
            .items_center()
            .child(tabs)
            .child(glyph_button(
                "filter",
                "筛选与显示",
                Action::Follow(F::ToggleFilters),
                f.filters_open
                    || c.status != Status::All
                    || !c.platform.is_empty()
                    || c.sort != Sort::Added,
                t,
                cx,
            ));
        let mut info = at(pad, info_top, width, 48.)
            .flex()
            .items_center()
            .gap(px(12.));
        let msg = if f.unreadable {
            "无法读取本地关注，已保留原文件".into()
        } else if f.unsaved {
            "关注保存失败，请重试".into()
        } else if !f.message.is_empty() {
            f.message.clone()
        } else if f.pending() != 0 {
            format!("正在刷新 · 剩余 {} 位", f.pending())
        } else if !f.failed.is_empty() {
            format!("{} 位刷新失败，保留上次状态", f.failed.len())
        } else {
            "点选主播直接放入目标格".into()
        };
        info = info.child(
            clipped(
                msg,
                13.,
                if warning {
                    if self.wall.profile.prefs.light {
                        0x9e4d1e
                    } else {
                        0xffb57a
                    }
                } else {
                    t.muted
                },
            )
            .min_w_0(),
        );
        if warning {
            info = info.child(button("重试", F::Retry, true, t, cx))
        }
        let mut page = div()
            .size_full()
            .bg(rgb(t.bg))
            .children(search_row)
            .child(header)
            .child(filters)
            .when(f.filters_open, |page| {
                page.child(
                    at(pad, filters_top + 48., width, expanded).child(self.inline_filters(t, cx)),
                )
            })
            .when(has_info, |page| page.child(info));
        let ids = if f.target.is_some() {
            f.visible
                .iter()
                .copied()
                .filter(|&i| f.available(&self.wall, i))
                .collect::<Vec<_>>()
        } else {
            f.visible.clone()
        };
        if ids.is_empty() {
            let empty = c.entries.is_empty();
            page = page.child(
                at(pad, y, width, height)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(if height < 200. { 8. } else { 16. }))
                    .when(height >= 175., |e| e.child(icon("heart", 38., t.muted)))
                    .child(t.heading(if empty {
                        "还没有关注的主播"
                    } else {
                        "没有符合条件的主播"
                    }))
                    .child(label(
                        if empty {
                            "用 B 站房间号或直播间链接添加，关注仅保存在本机"
                        } else {
                            if f.target.is_some() {
                                "选位时会隐藏已在墙上的主播"
                            } else {
                                "试试其他关键词或分组"
                            }
                        },
                        14.,
                        t.muted,
                    ))
                    .child(if empty {
                        button("添加关注", F::Add, true, t, cx)
                    } else {
                        if f.query.is_empty() {
                            button("重置全部筛选", F::Reset, true, t, cx)
                        } else {
                            button("清除搜索", F::ClearSearch, true, t, cx)
                        }
                    }),
            );
        } else {
            let cols = cover_columns(width, c.columns);
            let cw = (width + 12.) / cols as f32 - 12.;
            let ch = cw * 9. / 16.;
            let rows = f.cover_rows(&ids, cols);
            let first: Vec<_> = rows.iter().map(|row| row.ids[0]).collect();
            let state = &self.list.state;
            if self.list.layout.get() != (cols, width) || *self.list.first.borrow() != first {
                if self.list.layout.get().1 != width && self.anchor.get().is_none() {
                    self.remember_anchor()
                }
                self.list.layout.set((cols, width));
                self.list.first.replace(first);
                state.reset(rows.len());
            }
            if let Some(i) = self.anchor.take() {
                if let Some(item_ix) = rows.iter().position(|row| row.ids.contains(&i)) {
                    state.scroll_to(ListOffset {
                        item_ix,
                        offset_in_item: px(0.),
                    });
                }
            }
            let covers = list(
                state.clone(),
                cx.processor(move |v, n: usize, _, cx| {
                    let cover = &rows[n];
                    let mut line = div().w(px(width)).h(px(ch + 12.)).flex().gap(px(12.));
                    for &i in &cover.ids {
                        line = line.child(v.follow_card(i, cw, ch, View::Cover, t, cx));
                    }
                    let mut row = div().w(px(width)).flex().flex_col();
                    if let Some(heading) = &cover.heading {
                        row = row.child(
                            label(heading.clone(), 14., t.text)
                                .w_full()
                                .justify_start()
                                .px(px(10.))
                                .h(px(30.))
                                .mb(px(6.))
                                .bg(rgb(t.rail))
                                .rounded(px(4.)),
                        );
                    }
                    row.child(line).into_any_element()
                }),
            )
            .size_full();
            page = page.child(at(pad, y, width, height).overflow_hidden().child(covers))
        }
        if f.multi {
            let mut bar = at(pad, h - bottom - 56., width, 54.)
                .flex()
                .items_center()
                .gap(px(10.))
                .child(t.heading(format!("已选 {} 位", f.selected.len())))
                .child(div().flex_1());
            if !f.selected.is_empty() {
                bar = bar
                    .child(glyph_button(
                        "trash",
                        "移除所选关注",
                        Action::Follow(F::Open(Panel::Remove)),
                        false,
                        t,
                        cx,
                    ))
                    .child(glyph_button(
                        "folder",
                        "移至分组",
                        Action::Follow(F::Open(Panel::Move)),
                        false,
                        t,
                        cx,
                    ))
                    .child(button("预览上墙", F::Preview, true, t, cx))
            }
            page = page.child(bar)
        }
        page
    }
}
