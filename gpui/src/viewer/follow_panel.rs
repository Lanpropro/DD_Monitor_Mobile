use super::follows::{button, clipped, elapsed, identity, state};
use super::*;
use crate::{
    catalog::{Group, Sort, Status},
    following::{Input, Panel},
    placement::Destination as Dest,
};

impl Viewer {
    pub(super) fn follow_panel(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let f = &self.follows;
        let c = &f.data;
        let p = f.panel.unwrap_or(Panel::Error);
        let width = (w - 42.).min(match p {
            Panel::Picker => 510.,
            Panel::Place => 714.,
            Panel::Filters => 622.,
            _ => 536.,
        });
        let inner = width - 40.;
        let mut body = div().w_full().flex().flex_col().gap(px(10.));
        let row = || {
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_shrink_0()
        };
        let mut footer = row().justify_end();
        let glyph = |name, title: &'static str, action, selected| {
            glyph_button(name, title, Action::Follow(action), selected, t, cx)
        };
        let b = |title: &str, action, selected| button(title.to_owned(), action, selected, t, cx);
        let group_row = |i: usize, action, selected| {
            tap(
                t.row()
                    .rounded(px(9.))
                    .child(icon("folder", 18., t.muted))
                    .child(label(c.groups[i].clone(), 15., t.text))
                    .child(div().flex_1())
                    .child(label(
                        format!("{}", c.entries.iter().filter(|e| e.folder == i).count()),
                        13.,
                        t.muted,
                    ))
                    .when(selected, |r| r.child(icon("check", 18., t.accent))),
                Action::Follow(action),
                cx,
            )
        };
        let card = |r: &crate::catalog::Room| {
            let info = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(clipped(r.name.clone(), 18., t.text).font_weight(FontWeight::SEMIBOLD))
                .child(clipped(
                    format!("{}   ·   {}", identity(r), state(r).0),
                    14.,
                    t.muted,
                ))
                .child(clipped(r.title.clone(), 14., t.muted));
            row().h(px(96.)).child(self.avatar(r, 68.)).child(info)
        };
        let mut title = String::new();
        let mut x = (w - width) / 2.;
        let mut top = None;
        let max_h = (h - 68.).max(260.);
        let mut viewport = (max_h - 162.).min(480.);
        match p {
            Panel::Picker => {
                if let Some(target) = f.target {
                    let i = target.slot;
                    let original = self.wall.slots[i]
                        .as_ref()
                        .map(|p| self.room_name(p))
                        .unwrap_or("空位".into());
                    title = format!("第 {} 格  ·  {}", i + 1, original);
                    let rect = self.wall.rectangles(self.wall.preset)[i];
                    let hwall = self.wall.content_height(h, true);
                    x = (w * (rect.x + rect.w * 0.5) - width / 2.)
                        .clamp(12., (w - width - 12.).max(12.));
                    viewport = viewport.min(380.);
                    top = Some(
                        (hwall * (rect.y + rect.h * 0.5) - (viewport + 162.) / 2.)
                            .clamp(12., (h - viewport - 174.).max(12.)),
                    );
                }
                let search = if f.picker_query.is_empty() {
                    "搜索主播、房号或拼音".into()
                } else {
                    f.picker_query.clone()
                };
                body = body.child(
                    row()
                        .child(tap(
                            div()
                                .h(px(46.))
                                .flex_1()
                                .min_w_0()
                                .px(px(14.))
                                .bg(rgb(t.card))
                                .rounded(px(10.))
                                .flex()
                                .items_center()
                                .gap(px(9.))
                                .child(icon("search", 18., t.muted))
                                .child(clipped(search, 14., t.muted)),
                            Action::Follow(F::Prompt(Input::PickerSearch)),
                            cx,
                        ))
                        .child(b("只看直播中", F::PickerLive, c.picker_live)),
                );
                let ids = f.picker(&self.wall);
                if ids.is_empty() {
                    body = body.child(
                        label(
                            if c.entries.is_empty() {
                                "还没有本地关注，可直接输入房间号"
                            } else {
                                "没有可选主播，已隐藏墙上房间"
                            },
                            15.,
                            t.muted,
                        )
                        .h(px(86.)),
                    );
                } else {
                    // Keep a stable row height while thumbnails arrive, even with many folders.
                    let count = ids.len();
                    let list = uniform_list(
                        "in-place",
                        count,
                        cx.processor(move |v, range: std::ops::Range<usize>, _, cx| {
                            range
                                .map(|n| {
                                    let i = ids[n];
                                    let e = &v.follows.data.entries[i];
                                    let r = &e.room;
                                    let info = div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(3.))
                                        .child(clipped(r.name.clone(), 15., t.text))
                                        .child(clipped(
                                            format!(
                                                "{}  ·  {}",
                                                v.follows.data.groups[e.folder],
                                                identity(r)
                                            ),
                                            12.,
                                            t.muted,
                                        ));
                                    div().h(px(72.)).w_full().child(tap(
                                        t.row()
                                            .h(px(64.))
                                            .rounded(px(10.))
                                            .child(v.avatar(r, 42.))
                                            .child(info)
                                            .child(label(
                                                state(r).0,
                                                13.,
                                                if r.live == Some(true) {
                                                    t.accent
                                                } else {
                                                    t.muted
                                                },
                                            )),
                                        Action::Follow(F::Pick(i)),
                                        cx,
                                    ))
                                })
                                .collect()
                        }),
                    )
                    .w_full()
                    .h(px((count as f32 * 72.).min(viewport - 56.)));
                    body = body.child(list)
                }
                footer = footer
                    .child(b("房号或链接", F::Prompt(Input::Direct), false))
                    .child(b("完整关注页 ›", F::Full, true))
            }
            Panel::Candidate => {
                let r = f.candidate.as_ref().unwrap();
                title = if f.direct {
                    if f.target.is_some() {
                        "确认放入直播墙"
                    } else {
                        "核对直播间"
                    }
                } else {
                    "添加本地关注"
                }
                .into();
                body = body.child(card(r));
                if !f.direct {
                    body = body.child(
                        row()
                            .child(label("目标分组", 14., t.muted))
                            .child(div().flex_1())
                            .child(b("新建分组", F::Prompt(Input::Folder), false)),
                    );
                    for i in 0..c.groups.len() {
                        body = body.child(group_row(i, F::Folder(i), i == f.folder))
                    }
                }
                footer = footer.child(b("取消", F::Dismiss, false)).child(b(
                    if f.direct {
                        if f.target.is_some() {
                            "放入此格"
                        } else {
                            "选位观看"
                        }
                    } else {
                        "确认关注"
                    },
                    F::Confirm,
                    true,
                ))
            }
            Panel::Details(i) => {
                let e = &c.entries[i];
                let r = &e.room;
                title = if f.message.starts_with("已在") {
                    "已在关注中 · 原记录"
                } else {
                    "主播详情"
                }
                .into();
                body = body
                    .child(card(r))
                    .child(
                        label(
                            format!(
                                "{}  ·  观看 {} 次  ·  {}前更新",
                                c.groups[e.folder],
                                e.visits,
                                elapsed(r.updated)
                            ),
                            14.,
                            t.muted,
                        )
                        .justify_start(),
                    )
                    .child(tap(
                        t.row()
                            .rounded(px(9.))
                            .child(label("备注", 14., t.text))
                            .child(div().flex_1())
                            .child(
                                clipped(
                                    if e.note.is_empty() {
                                        "添加备注".into()
                                    } else {
                                        e.note.clone()
                                    },
                                    14.,
                                    t.muted,
                                )
                                .max_w(px(inner - 130.)),
                            )
                            .child(icon("right", 14., t.muted)),
                        Action::Follow(F::Prompt(Input::Note(i))),
                        cx,
                    ))
                    .child(
                        row()
                            .child(glyph(
                                if e.special { "heart-on" } else { "heart" },
                                if e.special {
                                    "取消特别关注"
                                } else {
                                    "特别关注"
                                },
                                F::Special(i),
                                e.special,
                            ))
                            .child(glyph(
                                "pin",
                                if e.pinned { "取消置顶" } else { "置顶" },
                                F::Pin(i),
                                e.pinned,
                            ))
                            .child(glyph(
                                "monitor",
                                "主播监控设置",
                                F::Open(Panel::Monitor(i)),
                                e.rule.start || e.rule.end,
                            ))
                            .child(glyph("folder", "移动分组", F::MoveOne(i), false)),
                    );
                if r.platform == crate::following::BILI && r.uid > 0 {
                    body = body.child(tap(
                        t.row()
                            .rounded(px(9.))
                            .child(label("打开主播主页", 15., t.text))
                            .child(div().flex_1())
                            .child(label("哔哩哔哩", 14., t.accent))
                            .child(icon("external_link", 16., t.muted)),
                        Action::Account(crate::accounts::Edit::Home(r.uid)),
                        cx,
                    ));
                }
                if r.live == Some(true) && r.started > 0 {
                    body = body.child(
                        label(format!("已直播 {}", elapsed(r.started)), 14., t.muted)
                            .justify_start(),
                    )
                }
                if f.failed.contains(&r.id) {
                    body = body.child(label("刷新失败，以上为上次成功获取的信息", 13., t.muted))
                }
                footer = footer.child(b("移除关注", F::RemoveOne(i), false)).child(b(
                    "选位观看",
                    F::Pick(i),
                    true,
                ))
            }
            Panel::Filters => {
                title = "筛选与显示".into();
                let mut r = row()
                    .flex_wrap()
                    .child(label("状态", 14., t.muted).w(px(56.)));
                for (name, s) in [
                    ("全部", Status::All),
                    ("直播中", Status::Live),
                    ("未开播", Status::Offline),
                    ("未知", Status::Unknown),
                ] {
                    r = r.child(b(name, F::Status(s), s == c.status))
                }
                body = body.child(r).child(
                    row()
                        .child(label("平台", 14., t.muted).w(px(56.)))
                        .child(b("全部平台", F::Platform(false), c.platform.is_empty()))
                        .child(b("B 站", F::Platform(true), !c.platform.is_empty())),
                );
                let mut order = row()
                    .flex_wrap()
                    .child(label("排序", 14., t.muted).w(px(56.)));
                for (name, s) in [
                    ("添加", Sort::Added),
                    ("名称", Sort::Name),
                    ("开播", Sort::Started),
                    ("时长", Sort::Duration),
                    ("频率", Sort::Frequency),
                ] {
                    order = order.child(b(name, F::Sort(s), s == c.sort))
                }
                body = body
                    .child(order)
                    .child(
                        row()
                            .child(label("列数", 14., t.muted).w(px(56.)))
                            .child(glyph("minus", "减少列数", F::Columns(-1), false))
                            .child(
                                label(
                                    if c.columns == 0 {
                                        "自动".into()
                                    } else {
                                        format!("{} 列", c.columns)
                                    },
                                    15.,
                                    t.text,
                                )
                                .w(px(60.)),
                            )
                            .child(glyph("plus", "增加列数", F::Columns(1), false))
                            .when(inner >= 480., |v| {
                                v.child(label("按可用宽度调整，列表固定单列", 13., t.muted))
                            }),
                    )
                    .child(
                        row()
                            .child(label("信息", 14., t.muted).w(px(56.)))
                            .child(glyph(
                                "eye",
                                if c.details {
                                    "隐藏详细信息"
                                } else {
                                    "显示详细信息"
                                },
                                F::Details,
                                c.details,
                            ))
                            .child(tap(
                                label(
                                    if c.details {
                                        "显示详细信息"
                                    } else {
                                        "仅显示摘要"
                                    },
                                    14.,
                                    t.text,
                                )
                                .h(px(48.)),
                                Action::Follow(F::Details),
                                cx,
                            )),
                    );
                footer = footer
                    .child(glyph("reset", "清除筛选", F::Reset, false))
                    .child(b("完成", F::Dismiss, true))
            }
            Panel::Groups | Panel::Move => {
                title = if p == Panel::Move {
                    "移动到分组"
                } else {
                    "主播分组"
                }
                .into();
                if p == Panel::Groups {
                    body = body.child(
                        row()
                            .child(b("全部", F::Group(Group::All), c.group == Group::All))
                            .child(b(
                                "特别关注",
                                F::Group(Group::Special),
                                c.group == Group::Special,
                            ))
                            .child(b(
                                "经常观看",
                                F::Group(Group::Frequent),
                                c.group == Group::Frequent,
                            )),
                    )
                }
                for i in 0..c.groups.len() {
                    let group = Group::Folder(i);
                    let mut strip = row().child(
                        group_row(
                            i,
                            if p == Panel::Move {
                                F::Folder(i)
                            } else {
                                F::Group(group)
                            },
                            p == Panel::Groups && c.group == group,
                        )
                        .w(px(if i == 0 || p == Panel::Move {
                            inner
                        } else {
                            inner - 56.
                        })),
                    );
                    if i != 0 && p == Panel::Groups {
                        strip = strip.child(glyph(
                            "trash",
                            "删除分组",
                            F::Open(Panel::Delete(i)),
                            false,
                        ))
                    }
                    body = body.child(strip)
                }
                footer = footer.child(glyph("plus", "新建分组", F::Prompt(Input::Folder), true))
            }
            Panel::Place => {
                let r = f.candidate.as_ref().unwrap();
                title = format!("放置「{}」", r.name);
                let width = inner.min(viewport * 16. / 9.);
                body = body.items_center().child(self.miniature(
                    self.wall.preset,
                    width,
                    width * 9. / 16.,
                    true,
                    cx,
                ));
            }
            Panel::Replace(target) => {
                title = format!("替换第 {} 格？", target.slot + 1);
                let old = self.wall.slots[target.slot]
                    .as_ref()
                    .map(|p| self.room_name(p))
                    .unwrap_or_default();
                body = body
                    .child(label(format!("原画面 · {old}"), 15., t.muted).justify_start())
                    .child(card(f.candidate.as_ref().unwrap()));
                footer = footer.child(b("取消", F::Dismiss, false)).child(b(
                    "确认替换",
                    F::Confirm,
                    true,
                ))
            }
            Panel::Assign(pos) => {
                let r = &c.entries[f.selected[pos]].room;
                title = format!("为「{}」指定替换位置", r.name);
                let width = inner.min((viewport - 48.) * 16. / 9.);
                body = body.items_center().child(self.miniature(
                    self.wall.preset,
                    width,
                    width * 9. / 16.,
                    true,
                    cx,
                ));
                let hint = if f.message.is_empty() {
                    "只可选择已有画面的格位，返回预览后再确认"
                } else {
                    f.message.as_str()
                };
                body = body.child(label(hint.to_owned(), 14., t.muted))
            }
            Panel::Batch => {
                let plan = f.plan.as_ref().unwrap();
                title = "批量上墙预览".into();
                for (pos, &(_, d)) in plan.rows.iter().enumerate() {
                    let room = &c.entries[f.selected[pos]].room;
                    let dest = match d {
                        Dest::Empty(n) => format!("第 {} 格", n + 1),
                        Dest::Existing(n) if n >= self.wall.capacity() => "旋转暂存中".into(),
                        Dest::Existing(n) => format!("已在第 {} 格", n + 1),
                        Dest::Duplicate => "重复选择".into(),
                        Dest::Full => "空位不足 · 指定替换".into(),
                        Dest::Replace(n) => format!(
                            "替换第 {} 格 · {}",
                            n + 1,
                            self.wall.slots[n]
                                .as_ref()
                                .map(|p| self.room_name(p))
                                .unwrap_or_default()
                        ),
                        Dest::Invalid => "暂不支持".into(),
                    };
                    let mut r = row().child(
                        clipped(format!("{}. {}", pos + 1, room.name), 15., t.text).flex_1(),
                    );
                    if d == Dest::Full {
                        r = r.child(b(&dest, F::Open(Panel::Assign(pos)), true))
                    } else if let Dest::Existing(n) = d {
                        if n < self.wall.capacity() {
                            r = r.child(b(&dest, F::Find(n), true))
                        } else {
                            r = r.child(label(dest, 14., t.muted))
                        }
                    } else {
                        r = r.child(label(
                            dest,
                            14.,
                            if matches!(d, Dest::Empty(_)) {
                                t.accent
                            } else {
                                0xed9662
                            },
                        ))
                    }
                    body = body.child(r.child(b("移出", F::Omit(pos), false)));
                }
                footer = footer.child(b("改选", F::Dismiss, false)).child(b(
                    "调整布局",
                    F::Layout,
                    false,
                ));
                if plan.ready() {
                    footer = footer.child(b(
                        if plan.rows.iter().any(|(_, d)| matches!(d, Dest::Replace(_))) {
                            "确认替换并上墙"
                        } else {
                            "确认上墙"
                        },
                        F::Confirm,
                        true,
                    ))
                }
            }
            Panel::Monitor(i) => {
                let e = &c.entries[i];
                title = format!("{} · 主播设置", e.room.name);
                body = body.child(self.play_rules(Some(i), t, cx));
                footer = footer
                    .child(b("主播详情", F::Open(Panel::Details(i)), false))
                    .child(b("完成", F::Dismiss, true));
            }
            Panel::MonitorBatch => {
                title = format!("批量设置 {} 位主播的提醒", self.monitor.batch.len());
                body=body.child(div().text_size(px(14.)).text_color(rgb(t.muted)).child("以下名单在打开时已固定。选择下方选项会替换这些主播的提醒设置，播放偏好不受影响。"));
                for &i in &self.monitor.batch {
                    let e = &c.entries[i];
                    body = body.child(
                        clipped(
                            format!("{}　·　{}", e.room.name, c.groups[e.folder]),
                            15.,
                            t.text,
                        )
                        .h(px(30.)),
                    );
                }
                for (name, start, end) in [
                    ("全关", false, false),
                    ("仅开播", true, false),
                    ("仅下播", false, true),
                    ("开播与下播", true, true),
                ] {
                    footer = footer.child(tap(
                        label(name, 14., t.accent)
                            .h(px(48.))
                            .px(px(12.))
                            .bg(rgb(t.selected))
                            .rounded(px(10.)),
                        Action::Monitor(crate::monitor::Edit::Batch(start, end)),
                        cx,
                    ));
                }
            }
            Panel::ClearHistory => {
                title = "清空观看历史？".into();
                body=body.child(div().text_size(px(15.)).text_color(rgb(t.text)).p(px(12.)).child("将清空本地最近观看、经常观看和主播观看次数。保留关注、分组、组合及当前正在播放的房间。"));
                footer = footer.child(b("取消", F::Dismiss, false)).child(b(
                    "确认清空",
                    F::ClearHistory,
                    true,
                ));
            }
            Panel::Remove | Panel::Delete(_) => {
                let (desc, action) = if let Panel::Delete(i) = p {
                    title = format!("删除「{}」？", c.groups[i]);
                    ("组内主播将移至默认分组。", F::CommitDelete(i))
                } else {
                    title = format!("移除 {} 位本地关注？", f.selected.len());
                    ("已在播放的房间将保留，平台关注不受影响。", F::CommitRemove)
                };
                body = body.child(label(desc, 15., t.muted).h(px(42.)));
                footer = footer
                    .child(b("取消", F::Dismiss, false))
                    .child(b("确认", action, true));
            }
            Panel::Error | Panel::RetryRoom => {
                title = "请重新操作".into();
                body = body.child(label(f.message.clone(), 15., t.text).h(px(54.)));
                if p == Panel::RetryRoom {
                    footer = footer.child(b("重新输入", F::Retry, true))
                }
            }
            Panel::Loading => {
                title = "正在获取房间资料".into();
                body = body.child(label("正在核对 B 站房间号与主播信息…", 15., t.muted).h(px(54.)));
                footer = footer.child(b("取消解析", F::Dismiss, false))
            }
            Panel::Locate(i) => {
                title = if i >= self.wall.capacity() {
                    "该房间正在旋转暂存中".into()
                } else {
                    format!("该房间已在第 {} 格", i + 1)
                };
                if i < self.wall.capacity() {
                    footer = footer.child(b("定位到原格", F::Find(i), true))
                }
            }
        }
        let header = row()
            .h(px(48.))
            .child(
                clipped(title, 18., t.text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .flex_1(),
            )
            .child(glyph("close", "关闭", F::Dismiss, false));
        let scroll = div()
            .id(match p {
                Panel::Monitor(_) => "monitor-rules",
                Panel::MonitorBatch => "monitor-batch",
                Panel::Picker => "follow-picker",
                Panel::Batch => "batch-list",
                Panel::Groups | Panel::Move => "group-list",
                _ => "follow-dialog-body",
            })
            .max_h(px(viewport))
            .overflow_y_scroll()
            .child(body);
        let panel = div()
            .w(px(width))
            .bg(rgb(t.bg))
            .p(px(20.))
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(t.line))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(header)
            .child(scroll)
            .child(footer)
            .when_some(top, |a, y| a.absolute().left(px(x)).top(px(y)));
        tap(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .occlude()
                .bg(rgba(0x00000098))
                .flex()
                .items_center()
                .justify_center()
                .child(tap(panel, Action::Stay, cx)),
            Action::Follow(F::Dismiss),
            cx,
        )
    }
}
