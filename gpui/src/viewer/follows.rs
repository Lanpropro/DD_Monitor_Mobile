use super::*;
use crate::catalog::{Group, Room, Status, View};
use crate::following::{Input, Panel};
use std::ops::Range;

#[cfg(test)]
mod tests {
    use super::{cover_width, View};
    #[test]
    fn small_tablet_roster_fits_two_rows_and_respects_explicit_columns() {
        let w = cover_width(View::Cover, 0, 4, 1232., 528.);
        assert_eq!(w, 908.);
        assert_eq!((w - 12.) * 9. / 16. + 24., 528.);
        assert_eq!(cover_width(View::Cover, 4, 4, 1232., 528.), 1232.);
        assert_eq!(cover_width(View::List, 0, 4, 1232., 528.), 1232.);
        assert_eq!(cover_width(View::Cover, 0, 7, 1232., 528.), 1232.);
        assert_eq!(cover_width(View::Cover, 0, 2, 1232., 528.), 1232.);
        assert_eq!(cover_width(View::Cover, 0, 4, 680., 528.), 680.);
    }
}

fn cover_width(view: View, columns: usize, total: usize, width: f32, height: f32) -> f32 {
    if view != View::Cover || columns != 0 || !(3..=4).contains(&total) || width < 720. {
        return width;
    }
    // Two rows, each with a 12 px trailing gap, and one column gap.
    ((height - 24.) * 16. / 9. + 12.).clamp(720., width.min(1100.))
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
        self.list.scroll_to_item_strict(0, ScrollStrategy::Top)
    }
    pub(super) fn remember_anchor(&self) {
        let handle = self.list.0.borrow();
        if let Some(size) = handle.last_item_size {
            let height = f32::from(size.item.height).max(1.);
            let offset = -f32::from(handle.base_handle.offset().y);
            let index = (offset.max(0.) / height).floor() as usize * self.columns.get();
            self.anchor.set(self.follows.visible.get(index).copied());
        }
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
                        .when(h >= 120., |node| {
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
            if f.data.details && h > 112. && !more.is_empty() {
                caption = caption.child(clipped(more, 13., 0xdedfe2))
            }
            let bottom = div()
                .absolute()
                .bottom(px(13.))
                .left(px(14.))
                .right(px(14.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(w >= 260. && h >= 135. && photo_available, |row| {
                    row.child(self.avatar(r, 38.))
                })
                .child(caption)
                .when(w >= 360. && f.data.details, |row| {
                    row.child(label(identity(r), 12., 0xdedfe2))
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
                    div()
                        .absolute()
                        .left(px(10.))
                        .top(px(10.))
                        .px(px(9.))
                        .h(px(26.))
                        .rounded(px(7.))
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
        let bottom = if self.wall.dock == Dock::Tabs {
            40.
        } else {
            102.
        };
        let narrow = w < 600.;
        let warning = f.unreadable || f.unsaved || !f.failed.is_empty();
        let filtered = c.status != Status::All || c.group != Group::All || !c.platform.is_empty();
        let has_info = warning || f.target.is_some() || !f.message.is_empty() || f.pending() != 0;
        let filters_top = top + if narrow { 108. } else { 54. };
        let info_top = filters_top + 48.;
        let y = info_top + if has_info { 54. } else { 14. };
        let height = (h - y - bottom - if f.multi { 65. } else { 0. }).max(80.);
        let available = w - if w >= 880. { 48. } else { 32. };
        // Refresh progress and multi-select must not move the toolbar or change columns.
        let width = cover_width(
            c.view,
            c.columns,
            c.entries.len(),
            available,
            h - info_top - 14. - bottom,
        );
        let pad = (w - width) * 0.5;
        let wide = width >= 824.;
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
                .mr(px(6.)),
            );
        let search = if f.query.is_empty() {
            if w >= 760. {
                "搜索主播、房号或拼音"
            } else {
                "搜索主播"
            }
            .into()
        } else {
            f.query.clone()
        };
        header = header
            .child(tap(
                div()
                    .h(px(48.))
                    .pl(px(15.))
                    .pr(px(if f.query.is_empty() { 12. } else { 0. }))
                    .max_w(px(390.))
                    .min_w_0()
                    .overflow_hidden()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .rounded(px(12.))
                    .bg(rgb(t.rail))
                    .child(icon("search", 18., t.muted))
                    .child(
                        clipped(
                            search,
                            14.,
                            if f.query.is_empty() { t.muted } else { t.text },
                        )
                        .min_w_0()
                        .flex_1(),
                    )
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
            ))
            .when(width >= 746., |row| row.child(div().flex_1()))
            .child(glyph_button(
                "refresh",
                "刷新关注",
                Action::Follow(F::Refresh),
                f.pending() != 0,
                t,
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
                    "filter_all",
                    "直接观看",
                    Action::Follow(F::Prompt(Input::Direct)),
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
        let mut filters = at(pad, filters_top, width, 48.)
            .flex()
            .items_center()
            .gap(px(if width < 430. { 2. } else { 8. }));
        let name = match c.group {
            Group::All => "全部分组",
            Group::Special => "特别关注",
            Group::Frequent => "经常观看",
            Group::Folder(i) => c.groups[i].as_str(),
        };
        if width < 430. {
            filters = filters.child(glyph_button(
                "folder",
                name.to_owned(),
                Action::Follow(F::Open(Panel::Groups)),
                c.group != Group::All,
                t,
                cx,
            ));
        } else {
            filters = filters.child(tap(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(48.))
                    .pr(px(8.))
                    .child(icon(
                        "folder",
                        19.,
                        if c.group == Group::All {
                            t.muted
                        } else {
                            t.accent
                        },
                    ))
                    .child(
                        clipped(
                            name.to_string(),
                            14.,
                            if c.group == Group::All {
                                t.text
                            } else {
                                t.accent
                            },
                        )
                        .max_w(px(if narrow {
                            60.
                        } else if wide {
                            104.
                        } else {
                            88.
                        })),
                    )
                    .child(icon("down", 14., t.muted)),
                Action::Follow(F::Open(Panel::Groups)),
                cx,
            ));
        }

        if wide {
            let mut statuses = div().flex().items_center().gap(px(4.));
            for (s, title) in [
                (Status::All, "全部"),
                (Status::Live, "直播中"),
                (Status::Offline, "未开播"),
                (Status::Unknown, "未知"),
            ] {
                let active = s == c.status;
                let tab = label(title, 14., if active { t.accent } else { t.muted })
                    .px(px(13.))
                    .min_w(px(54.))
                    .h(px(48.))
                    .relative()
                    .when(active, |v| {
                        v.font_weight(FontWeight::SEMIBOLD).child(
                            div()
                                .absolute()
                                .bottom(px(2.))
                                .w(px(24.))
                                .h(px(3.))
                                .rounded_full()
                                .bg(rgb(t.accent)),
                        )
                    });
                statuses = statuses.child(tap(tab, Action::Follow(F::Status(s)), cx));
            }
            filters = filters.child(statuses);
        }
        filters = filters
            .child(glyph_button(
                "filter",
                "筛选与排序",
                Action::Follow(F::Open(Panel::Filters)),
                !c.platform.is_empty() || (!wide && c.status != Status::All),
                t,
                cx,
            ))
            .child(div().flex_1())
            .when(filtered && width >= 530., |row| {
                row.child(glyph_button(
                    "reset",
                    "重置全部筛选",
                    Action::Follow(F::Reset),
                    false,
                    t,
                    cx,
                ))
            });
        let mut views = div().flex().items_center();
        for (v, name, title) in [
            (View::Cover, "cards", "大卡片"),
            (View::Compact, "plugins", "紧凑"),
            (View::Avatar, "person", "头像"),
            (View::List, "list", "列表"),
        ] {
            views = views.child(glyph_button(
                name,
                title,
                Action::Follow(F::View(v)),
                v == c.view,
                t,
                cx,
            ));
        }
        filters = filters.child(views);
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
            // Keep the grid aligned with the toolbar at every column count.
            let (ideal, min) = match c.view {
                View::Cover => (485., 235.),
                View::Compact => (337., 305.),
                View::Avatar => (163., 150.),
                View::List => (w, w),
            };
            let cols = if c.view == View::List {
                1
            } else if c.columns == 0 {
                let minimum = if c.view == View::Cover && width >= 640. {
                    2.
                } else {
                    1.
                };
                (width / ideal).round().max(minimum) as usize
            } else {
                c.columns.min((width / min).floor().max(1.) as usize)
            };
            let gap = 12.;
            let cw = (width + gap) / cols as f32 - gap;
            let ch = match c.view {
                View::Cover => cw * 9. / 16.,
                View::Compact => 100.,
                View::Avatar => 166.,
                View::List => 76.,
            };
            if self.columns.get() != cols && self.anchor.get().is_none() {
                self.remember_anchor()
            }
            self.columns.set(cols);
            if let Some(i) = self.anchor.take() {
                if let Some(n) = ids.iter().position(|x| *x == i) {
                    self.list
                        .scroll_to_item_strict(n / cols, ScrollStrategy::Top)
                }
            }
            let view = c.view;
            let list = uniform_list(
                "following-list",
                ids.len().div_ceil(cols),
                cx.processor(move |v, range: Range<usize>, _, cx| {
                    range
                        .map(|row| {
                            let mut line = div().w(px(width)).h(px(ch + gap)).flex().gap(px(gap));
                            for &i in ids.iter().skip(row * cols).take(cols) {
                                line = line.child(v.follow_card(i, cw, ch, view, t, cx))
                            }
                            line
                        })
                        .collect()
                }),
            )
            .track_scroll(&self.list)
            .size_full();
            page = page.child(
                at((w - width) * 0.5, y, width, height)
                    .overflow_hidden()
                    .child(list),
            )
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
