use super::*;
use crate::catalog::{Group, Room, Sort, Status, View};
use crate::following::{Input, Panel};
mod press;

fn platform_icon(platform: &str) -> Arc<RenderImage> {
    use std::sync::LazyLock;
    static BILI: LazyLock<Arc<RenderImage>> = LazyLock::new(|| {
        let mut pixels = image::load_from_memory_with_format(
            include_bytes!("../../assets/desktop/bilibili.ico"),
            image::ImageFormat::Ico,
        )
        .expect("desktop Bilibili icon")
        .into_rgba8();
        for p in pixels.pixels_mut() {
            p.0.swap(0, 2);
        }
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
    });
    static GENERIC: LazyLock<Arc<RenderImage>> = LazyLock::new(|| {
        crate::artwork::picture(include_bytes!("../../assets/desktop/generic.svg"))
    });
    if platform == crate::following::BILI {
        BILI.clone()
    } else {
        GENERIC.clone()
    }
}

pub(super) struct CoverGrid {
    pub(super) press: press::Press,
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
            press: Default::default(),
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
    fn desktop_platform_icons_load_and_are_reused() {
        let icon = super::platform_icon("bilibili");
        assert!(std::sync::Arc::ptr_eq(
            &icon,
            &super::platform_icon("bilibili")
        ));
        assert!(!std::sync::Arc::ptr_eq(
            &icon,
            &super::platform_icon("other")
        ));
    }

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
        if self.list.press.active() {
            return;
        }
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
                .child(caption)
                .when(!f.data.hide_platform, |row| {
                    row.child(
                        div()
                            .size(px(21.))
                            .flex_shrink_0()
                            .self_end()
                            .child(img(platform_icon(&r.platform)).size(px(21.))),
                    )
                });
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
                    label(
                        tag.clone(),
                        12.,
                        if r.live == Some(true) {
                            0x3a0d1c
                        } else {
                            WHITE
                        },
                    )
                    .absolute()
                    .left(px(10.))
                    .top(px(10.))
                    .px(px(6.))
                    .h(px(21.))
                    .rounded(px(4.))
                    .font_weight(if r.live == Some(true) {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .bg(if r.live == Some(true) {
                        rgba(0xfb7299ff)
                    } else if self.wall.profile.prefs.light {
                        rgba(0x10141cc7)
                    } else {
                        rgba(0x83839148)
                    }),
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
        let card = if f.multi {
            card.child(
                div()
                    .absolute()
                    .right(px(10.))
                    .top(px(10.))
                    .size(px(22.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(WHITE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if active.is_some() {
                        rgba(0x00a1d6ff)
                    } else {
                        rgba(0x10141caa)
                    })
                    .when_some(active, |b, n| {
                        b.child(label((n + 1).to_string(), 13., WHITE))
                    }),
            )
            .when(active.is_some(), |b| b.border_2().border_color(rgb(BLUE)))
        } else if f.target.is_none() {
            self.list.press.card(i, card, t).on_mouse_down(
                MouseButton::Right,
                cx.listener(move |v, _, _, cx| {
                    cx.stop_propagation();
                    v.activate(Action::Follow(F::Open(Panel::Details(i))), cx);
                }),
            )
        } else {
            card
        };
        tap(card, Action::Follow(F::Pick(i)), cx)
    }

    fn group_heading(&self, folder: usize, heading: &str, t: Theme, cx: &Context<Self>) -> Div {
        let modes = [
            (Sort::Custom, "自定义顺序"),
            (Sort::Live, "开播优先"),
            (Sort::Frequent, "常看优先"),
            (Sort::Offline, "未开播优先"),
            (Sort::Imported, "导入顺序"),
            (Sort::Name, "主播名称"),
        ];
        let mode = self.follows.data.folder_sort(folder);
        let name = modes
            .iter()
            .find(|(m, _)| *m == mode)
            .map(|(_, name)| *name)
            .unwrap_or("原有顺序");
        let open = self.follows.sort_open == Some(folder);
        let bar = div()
            .flex()
            .items_center()
            .w_full()
            .h(px(36.))
            .px(px(10.))
            .bg(rgb(t.rail))
            .rounded(px(4.))
            .child(clipped(heading.to_owned(), 14., t.text).flex_1().min_w_0())
            .child(label(
                format!("排序 · {name}"),
                13.,
                if open { t.accent } else { t.muted },
            ))
            .child(icon("down", 15., t.muted));
        let mut section = div().w_full().flex().flex_col().child(tap(
            div().w_full().h(px(48.)).flex().items_center().child(bar),
            Action::Follow(F::ToggleSort(folder)),
            cx,
        ));
        if open {
            let mut options = div().w_full().flex().flex_wrap().gap(px(5.)).pb(px(6.));
            for (m, title) in modes {
                options = options.child(button(title, F::Sort(folder, m), mode == m, t, cx));
            }
            section = section
                .child(options.child(button("固定当前显示顺序", F::Freeze(folder), false, t, cx)))
                .child(
                    label("长按松开看更多，拖动调整组内顺序", 13., t.muted)
                        .justify_start()
                        .pb(px(8.)),
                );
        }
        section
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
        let option = |name: &str, action, active| {
            tap(
                div()
                    .flex_shrink_0()
                    .h(px(48.))
                    .flex()
                    .items_center()
                    .child(
                        label(name.to_owned(), 14., if active { t.accent } else { t.text })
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
        let mut filters = div()
            .w_full()
            .flex()
            .flex_col()
            .bg(rgb(t.card))
            .rounded(px(8.))
            .child(
                status
                    .child(div().flex_1())
                    .child(option("重置筛选", F::ClearFilters, false)),
            );
        if c.has_platform_filter() {
            let mut platforms = row("follow-platform", "直播平台").child(option(
                "全部平台",
                F::Platform(None),
                c.platform.is_empty(),
            ));
            let mut seen = std::collections::HashSet::new();
            for (i, e) in c.entries.iter().enumerate() {
                let platform = &e.room.platform;
                if seen.insert(platform) {
                    let title = if platform == crate::following::BILI {
                        "B 站"
                    } else {
                        platform.as_str()
                    };
                    platforms = platforms.child(option(
                        title,
                        F::Platform(Some(i)),
                        c.platform == *platform,
                    ));
                }
            }
            filters = filters.child(platforms);
        }
        filters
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
            if c.has_platform_filter() {
                96.
            } else {
                48.
            }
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
            );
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
            .child(tool(
                div()
                    .flex()
                    .items_center()
                    .h(px(48.))
                    .px(px(9.))
                    .gap(px(5.))
                    .flex_shrink_0()
                    .min_w(px(48.))
                    .justify_center()
                    .child(icon("folder", 18., t.accent))
                    .when(width >= 500., |b| b.child(label("新建分组", 14., t.accent))),
                "新建分组",
                Action::Follow(F::Prompt(Input::Folder)),
                cx,
            ))
            .when(f.target.is_none() && !f.multi, |bar| {
                bar.child(glyph_button(
                    "settings",
                    "关注卡片设置",
                    Action::Follow(F::Display),
                    false,
                    t,
                    cx,
                ))
            })
            .child(glyph_button(
                "filter",
                "筛选",
                Action::Follow(F::ToggleFilters),
                f.filters_open || c.status != Status::All || !c.platform.is_empty(),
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
            .child(self.list.press.events(cx))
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
            let empty_group =
                matches!(c.group,Group::Folder(g) if !c.entries.iter().any(|e|e.folder==g));
            let empty = c.entries.is_empty() || empty_group;
            page = page.child(
                at(pad, y, width, height)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(if height < 200. { 8. } else { 16. }))
                    .when(height >= 175., |e| e.child(icon("heart", 38., t.muted)))
                    .child(t.heading(if empty_group {
                        "这个分组还没有主播"
                    } else if empty {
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
                        let folder = v.follows.data.entries[cover.ids[0]].folder;
                        row = row.child(v.group_heading(folder, heading, t, cx));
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
