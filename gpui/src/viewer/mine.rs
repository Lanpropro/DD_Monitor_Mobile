use super::*;
use crate::profile::{Section, MENU, MODULES, SETTINGS};
use Edit::*;

// GPUI drops per-element state when a tab is no longer mounted. Keep the
// navigation positions in the viewer, never in the saved user preferences.
#[derive(Default)]
pub(super) struct ProfileScroll {
    menu: ScrollHandle,
    sections: RefCell<std::collections::HashMap<SharedString, ScrollHandle>>,
    modules: [ScrollHandle; 3],
}

fn empty_link(title: &'static str, action: Action, t: Theme, cx: &Context<Viewer>) -> Div {
    tap(
        t.row()
            .rounded(px(12.))
            .hover(|style| style.bg(rgb(t.selected)))
            .child(label(title, 15., t.text))
            .child(div().flex_1())
            .child(icon("chevron", 16., t.muted)),
        action,
        cx,
    )
}

impl Viewer {
    pub(super) fn mine(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let p = &self.wall.profile;
        let t = Theme::new(p.prefs.light);
        let top = if self.wall.dock == Dock::Tabs {
            TAB_HEIGHT
        } else {
            0.
        };
        let height = h
            - top
            - match self.wall.dock {
                Dock::Tabs => 26.,
                Dock::Bar => BAR_HEIGHT + 5.,
                Dock::Drawer => 96.,
            };
        let compact = w < 640.;
        let inset = if compact { 10. } else { 24. };
        let side = if compact {
            58.
        } else {
            (w * 0.25).clamp(212., 360.)
        };
        let width = w - side;
        let mut menu = div()
            .flex()
            .flex_col()
            .w_full()
            .py(px(8.))
            .px(px(if compact { 4. } else { 8. }));
        for &(key, title, glyph) in MENU {
            if let Some(name) = match key {
                Section::History => Some("我的内容"),
                #[cfg(feature = "developer-tools")]
                Section::Tools => Some("扩展功能"),
                Section::Accounts => Some("更多服务"),
                _ => None,
            } {
                menu = menu.child(if compact {
                    div().h(px(1.)).my(px(5.)).mx(px(12.)).bg(rgb(t.line))
                } else {
                    label(name, 12., t.muted)
                        .h(px(28.))
                        .pl(px(12.))
                        .justify_start()
                        .flex_shrink_0()
                });
            }
            // Match Qt's SettingsCategoryDelegate, with a 48 px touch target.
            let active = key == p.section;
            let color = match (active, compact) {
                (true, true) => t.bg,
                (true, false) => t.accent,
                _ => t.muted,
            };
            let item = div()
                .flex()
                .items_center()
                .h(px(40.))
                .gap(px(12.))
                .px(px(10.))
                .rounded(px(8.))
                .border_1()
                .border_color(rgba(0))
                .when(active, |e| {
                    if compact {
                        e.bg(rgb(t.text))
                    } else {
                        e.bg(rgb(t.selected)).border_color(rgb(t.accent))
                    }
                })
                .when(!active, |e| e.hover(|style| style.bg(rgb(t.card))))
                .child(icon(glyph, 20., color))
                .when(compact, |e| e.px_0().justify_center())
                .when(!compact, |e| {
                    e.child(
                        label(title, 15., color)
                            .when(active, |e| e.font_weight(FontWeight::SEMIBOLD)),
                    )
                });
            menu = menu.child(
                tool(
                    div()
                        .h(px(48.))
                        .py(px(4.))
                        .px(px(3.))
                        .flex_shrink_0()
                        .child(item),
                    title,
                    Action::Profile(Open(key)),
                    cx,
                )
                .aria_selected(active),
            );
        }
        let menu_top = if compact { 0. } else { 136. };
        let sidebar = at(0., top, side, height)
            .bg(rgb(t.rail))
            .border_r_1()
            .border_color(rgb(t.line))
            .when(!compact, |e| {
                e.child(tap(
                    at(0., 0., side, 88.)
                        .flex()
                        .items_center()
                        .px(px(16.))
                        .gap(px(12.))
                        .child(
                            div()
                                .size(px(52.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(rgb(t.selected))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon("person", 26., t.accent)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap(px(4.))
                                .child(
                                    super::follows::clipped(
                                        if self.accounts.user.display.is_empty() {
                                            "游客".into()
                                        } else {
                                            self.accounts.user.display.clone()
                                        },
                                        18.,
                                        t.text,
                                    )
                                    .max_w(px(side - 96.))
                                    .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(label(
                                    if self.accounts.user.current.is_empty() {
                                        if self.offline_preview() {
                                            "离线预览 · 本地示例"
                                        } else {
                                            "本地观看 · 账号管理"
                                        }
                                    } else {
                                        "B 站 · 管理账号"
                                    },
                                    13.,
                                    t.muted,
                                )),
                        ),
                    Action::Profile(Open(Section::Accounts)),
                    cx,
                ))
                .child(
                    at(0., 88., side, 48.)
                        .flex()
                        .items_center()
                        .justify_around()
                        .border_b_1()
                        .border_color(rgb(t.line))
                        .children(
                            [
                                (
                                    self.follows.data.entries.len(),
                                    "关注",
                                    Action::Follow(F::Group(crate::catalog::Group::All)),
                                ),
                                (
                                    self.follows.data.groups.len(),
                                    "分组",
                                    Action::Profile(Open(Section::Groups)),
                                ),
                                (
                                    self.follows.data.sets.entries.len(),
                                    "组合",
                                    Action::Profile(Open(Section::Sets)),
                                ),
                            ]
                            .map(|(count, name, action)| {
                                tap(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(4.))
                                        .w(px(side / 3. - 1.))
                                        .h(px(48.))
                                        .child(
                                            label(count.to_string(), 15., t.text)
                                                .font_weight(FontWeight::SEMIBOLD),
                                        )
                                        .child(label(name, 13., t.muted)),
                                    action,
                                    cx,
                                )
                            }),
                        ),
                )
            })
            .child(
                at(0., menu_top, side, height - menu_top)
                    .id("mine-menu")
                    .track_scroll(&self.mine_scroll.menu)
                    .overflow_y_scroll()
                    .child(menu),
            );
        let title = if p.draft.is_some() {
            "编辑常用功能"
        } else if let Some(i) = p.detail {
            SETTINGS[i]
        } else {
            MENU.iter().find(|e| e.0 == p.section).map_or(
                if cfg!(feature = "developer-tools") {
                    "控件展示中心"
                } else {
                    "常用功能"
                },
                |e| e.1,
            )
        };
        let mut header = at(side, top, width, 64.)
            .flex()
            .items_center()
            .justify_center()
            .when(
                compact && p.section == Section::Home && p.draft.is_none(),
                |e| e.justify_start().pl(px(14.)),
            )
            .border_b_1()
            .border_color(rgb(t.line))
            .child(label(title, 20., t.text).font_weight(FontWeight::SEMIBOLD));
        if p.section != Section::Home || p.draft.is_some() {
            let (glyph, hint) = if p.draft.is_some() {
                ("close", "取消编辑")
            } else {
                ("back", "返回")
            };
            header = header.child(at(8., 8., 48., 48.).child(glyph_button(
                glyph,
                hint,
                Action::Back,
                false,
                t,
                cx,
            )));
        }
        if p.section == Section::Home {
            let actions = if p.draft.is_some() {
                tap(
                    label("保存", 15., t.accent)
                        .w(px(64.))
                        .h(px(48.))
                        .font_weight(FontWeight::SEMIBOLD),
                    Action::Profile(Apply),
                    cx,
                )
            } else {
                let (glyph, hint) = if p.prefs.light {
                    ("moon", "切换至深色")
                } else {
                    ("sun", "切换至浅色")
                };
                div()
                    .flex()
                    .gap(px(4.))
                    .child(glyph_button(
                        glyph,
                        hint,
                        Action::Profile(Light),
                        false,
                        t,
                        cx,
                    ))
                    .child(glyph_button(
                        "edit",
                        "编辑常用功能",
                        Action::Profile(Customize),
                        false,
                        t,
                        cx,
                    ))
            };
            header = header.child(
                at(width - inset - 100., 8., 100., 48.)
                    .flex()
                    .justify_end()
                    .child(actions),
            );
        }
        let body = self.mine_body(width - 2. * inset, t, cx);
        let id = SharedString::from(format!(
            "mine-{:?}-{:?}-{}-{:?}",
            p.section,
            p.detail,
            p.draft.is_some(),
            self.transfer.scroll_key()
        ));
        let panel = at(side + inset, top + 64., width - 2. * inset, height - 64.)
            .id(id.clone())
            .when(!self.transfer.open(), |el| {
                let mut positions = self.mine_scroll.sections.borrow_mut();
                el.track_scroll(positions.entry(id).or_default())
            })
            .overflow_y_scroll();
        let body = if let Some(detail) = p.detail.filter(|_| !cx.reduce_motion()) {
            panel.child(body.with_animation(
                ("settings-enter", detail),
                Animation::new(Duration::from_millis(150)).with_easing(|t| 1. - (1. - t).powi(3)),
                |body, t| body.relative().left(px(8. * (1. - t))),
            ))
        } else {
            panel.child(body)
        };
        div()
            .size_full()
            .bg(rgb(t.bg))
            .child(sidebar)
            .child(header)
            .child(body)
    }

    fn recent_card(
        &self,
        visit: &crate::history::Visit,
        cw: f32,
        t: Theme,
        cx: &Context<Self>,
    ) -> Div {
        use super::follows::{clipped, elapsed};
        let r = &visit.room;
        let image = self.room_image(r, false);
        let preview = div()
            .w(px(cw))
            .h(px(cw * 9. / 16.))
            .overflow_hidden()
            .rounded(px(12.))
            .bg(rgb(t.card))
            .flex()
            .items_center()
            .justify_center();
        let preview = if let Some(cover) = image {
            preview.child(
                img(cover)
                    .size_full()
                    .rounded(px(12.))
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            preview.child(self.avatar(r, 56.))
        };
        let card = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .w(px(cw))
            .flex_shrink_0()
            .items_start()
            .child(preview)
            .child(
                clipped(r.name.clone(), 15., t.text)
                    .w_full()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(clipped(format!("B 站　·　{}前", elapsed(visit.time)), 13., t.muted).w_full());
        tap(card, Action::Follow(F::Recent(r.id)), cx)
    }

    fn history_rows(&self, w: f32, t: Theme, cx: &Context<Self>) -> Div {
        use super::follows::{clipped, elapsed};
        let c = &self.follows.data;
        if self.follows.unreadable || self.follows.unsaved {
            return tap(
                t.row()
                    .child(label("本地记录读写失败，轻触重试", 14., t.accent)),
                Action::Follow(F::Retry),
                cx,
            );
        }
        let mut body = div().w_full().flex().flex_col().gap(px(9.));
        let header = t
            .row()
            .rounded(px(10.))
            .child(label("暂停记录", 15., t.text))
            .child(div().flex_1())
            .child(toggle(c.history.paused, false, t));
        body = body.child(tap(header, Action::Follow(F::PauseHistory), cx));
        if c.history.recent.is_empty() && !c.entries.iter().any(|e| e.visits > 0) {
            return body.child(empty_link(
                if c.history.paused {
                    "记录已暂停，前往关注"
                } else {
                    "暂无历史，前往关注"
                },
                Action::Page(Page::Follows),
                t,
                cx,
            ));
        }
        body = body.child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(label(
                    format!("最近 {} 个房间", c.history.recent.len()),
                    14.,
                    t.muted,
                ))
                .child(tap(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .h(px(48.))
                        .px(px(8.))
                        .child(icon("trash", 18., t.muted))
                        .child(label("清空历史", 14., t.text)),
                    Action::Follow(F::Open(FollowPanel::ClearHistory)),
                    cx,
                )),
        );
        for v in &c.history.recent {
            let r = &v.room;
            let info = div()
                .flex()
                .flex_col()
                .min_w_0()
                .flex_1()
                .gap(px(5.))
                .child(clipped(r.name.clone(), 15., t.text))
                .child(clipped(
                    format!("B 站　·　{}　·　{}", r.id, r.title),
                    13.,
                    t.muted,
                ));
            let row = t
                .row()
                .rounded(px(12.))
                .h(px(72.))
                .child(self.avatar(r, 46.))
                .child(info)
                .when(w > 390., |e| {
                    e.child(label(format!("{}前", elapsed(v.time)), 13., t.muted))
                })
                .child(icon("chevron", 16., t.muted));
            body = body.child(tap(row, Action::Follow(F::Recent(r.id)), cx));
        }
        body
    }
    fn mine_body(&self, w: f32, t: Theme, cx: &Context<Self>) -> Div {
        let p = &self.wall.profile;
        let mut body = div().flex().flex_col().w_full().py(px(16.)).gap(px(12.));
        let row = |title: &str, detail: &str, a: Action| {
            tap(
                t.row()
                    .rounded(px(12.))
                    .hover(|style| style.bg(rgb(t.selected)))
                    .child(
                        super::follows::clipped(title.to_owned(), 15., t.text)
                            .min_w_0()
                            .flex_1(),
                    )
                    .child(
                        super::follows::clipped(detail.to_owned(), 13., t.muted)
                            .max_w(px(w * 0.42)),
                    )
                    .child(icon("chevron", 16., t.muted)),
                a,
                cx,
            )
        };
        let switch = |title: &str, on: bool, a| {
            tap(
                t.row()
                    .rounded(px(12.))
                    .hover(|style| style.bg(rgb(t.selected)))
                    .child(label(title.to_owned(), 15., t.text))
                    .child(div().flex_1())
                    .child(toggle(on, self.animate_switch, t)),
                a,
                cx,
            )
        };
        let note = |text: &str| {
            div()
                .w_full()
                .p(px(18.))
                .bg(rgb(t.card))
                .rounded(px(12.))
                .text_color(rgb(t.muted))
                .text_size(px(15.))
                .child(text.to_owned())
        };
        if let Some(draft) = p.draft {
            for (i, &m) in draft.order.iter().enumerate() {
                let count = draft.limits[m];
                let step = |glyph, hint: &str, next: u8| {
                    if (1..=crate::profile::MODULE_LIMIT).contains(&next) {
                        glyph_button(
                            glyph,
                            format!("{hint}{}数量", MODULES[m]),
                            Action::Profile(SetLimit(m, next)),
                            false,
                            t,
                            cx,
                        )
                    } else {
                        div()
                            .size(px(48.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(0.4)
                            .child(icon(glyph, 18., t.muted))
                    }
                };
                let limit = div()
                    .flex()
                    .items_center()
                    .child(label("显示数量", 13., t.muted))
                    .child(step("minus", "减少", count - 1))
                    .child(label(count.to_string(), 15., t.text).w(px(32.)))
                    .child(step("plus", "增加", count + 1));
                let mut row = t
                    .row()
                    .when(w < 520., |e| e.px(px(12.)).gap(px(6.)))
                    .child(label(MODULES[m], 15., t.text))
                    .child(div().flex_1())
                    .child(if i == 0 {
                        tap(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .h(px(48.))
                                .child(icon("arrow-down", 18., t.muted))
                                .child(label("置底", 13., t.text)),
                            Action::Profile(Move(i)),
                            cx,
                        )
                    } else {
                        glyph_button(
                            "arrow-up",
                            format!("上移{}", MODULES[m]),
                            Action::Profile(Move(i)),
                            false,
                            t,
                            cx,
                        )
                    })
                    .child(tap(
                        div()
                            .w(px(52.))
                            .h(px(48.))
                            .flex()
                            .items_center()
                            .child(toggle(draft.shown[m], false, t)),
                        Action::Profile(Toggle(m)),
                        cx,
                    ));
                if w < 520. {
                    row = div()
                        .flex()
                        .flex_col()
                        .child(row)
                        .child(t.row().justify_end().child(limit));
                } else {
                    row = row.child(limit);
                }
                body = body.child(row.rounded(px(12.)).overflow_hidden().flex_shrink_0());
            }
            return body;
        }
        match p.section {
            Section::Settings => match p.detail {
                None => {
                    let icons: [&str; SETTINGS.len()] = [
                        "person",
                        "storage",
                        "playback",
                        "layout",
                        "mixer",
                        "heart",
                        "sun",
                        "filter",
                        "diagnostics",
                    ];
                    body = body.gap(px(8.));
                    let headings: [&str; crate::profile::SETTINGS_GROUPS.len()] =
                        ["账号与数据", "观看体验", "外观与维护"];
                    for (group, heading) in
                        crate::profile::SETTINGS_GROUPS.into_iter().zip(headings)
                    {
                        body = body.child(
                            label(heading, 13., t.muted)
                                .h(px(24.))
                                .pl(px(4.))
                                .flex_shrink_0()
                                .justify_start(),
                        );
                        let mut card = div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .flex_shrink_0()
                            .rounded(px(12.))
                            .overflow_hidden()
                            .bg(rgb(t.card));
                        for (row_index, i) in group.enumerate() {
                            let info = match i {
                                0 if self.accounts.user.current.is_empty() => "游客".to_owned(),
                                0 => "已选本机账号".to_owned(),
                                1 => "本机文件".to_owned(),
                                2 => self.wall.policy.mode_label().to_owned(),
                                3 => self.wall.layouts.name(self.wall.preset).to_owned(),
                                4 if self.wall.audio.silent => "全部静音".to_owned(),
                                4 if self.wall.audio.exclusive => "独占声音".to_owned(),
                                4 => "混音".to_owned(),
                                5 if self.follows.data.settings.quiet => "已设免打扰".to_owned(),
                                5 => format!("{} 位关注", self.follows.data.entries.len()),
                                6 => DOCKS
                                    .iter()
                                    .find(|d| d.0 == self.wall.dock)
                                    .unwrap()
                                    .1
                                    .to_owned(),
                                7 if p.prefs.reduced => "减少动效".to_owned(),
                                7 => "手势绑定".to_owned(),
                                8 => env!("CARGO_PKG_VERSION").to_owned(),
                                _ => unreachable!(),
                            };
                            if row_index > 0 {
                                card = card.child(
                                    div()
                                        .ml(px(if w < 360. { 40. } else { 50. }))
                                        .mr(px(18.))
                                        .h(px(1.))
                                        .flex_shrink_0()
                                        .bg(rgb(t.line)),
                                );
                            }
                            let item = t
                                .row()
                                .h(px(48.))
                                .when(w < 360., |e| e.px(px(12.)).gap(px(8.)))
                                .bg(rgba(0x00000000))
                                .hover(|style| style.bg(rgb(t.selected)))
                                .child(icon(icons[i], 20., t.muted))
                                .child(label(SETTINGS[i], 15., t.text).flex_shrink_0())
                                .child(div().flex_1())
                                .child(super::follows::clipped(info, 13., t.muted).min_w_0())
                                .child(icon("chevron", 16., t.muted));
                            card = card.child(tap(item, Action::Profile(Detail(i)), cx));
                        }
                        body = body.child(card);
                    }
                }
                Some(0) => {
                    body = body.child(self.account_panel(t, cx)).child(row(
                        "观看历史",
                        if self.follows.data.history.paused {
                            "已暂停"
                        } else {
                            "查看与清理"
                        },
                        Action::Profile(Open(Section::History)),
                    ))
                }
                Some(1) => body = body.child(self.transfer_panel(t, cx)),
                Some(2) => {
                    use crate::policy::{Edit as Device, Mode};
                    let policy = self.wall.policy;
                    body = body.child(row(
                        "设备策略",
                        policy.mode_label(),
                        Action::Policy(Device::Mode),
                    ));
                    if policy.mode == Mode::Custom {
                        body = body.child(row(
                            "小画面降档起点",
                            &format!("{} 路", policy.limit),
                            Action::Policy(Device::Limit),
                        ));
                    }
                    let quality = if self.follows.data.settings.play.quality.is_none() {
                        format!(
                            "{}。只影响新上墙的自动画质，主播和组合指定的档位优先。",
                            policy.summary()
                        )
                    } else {
                        "已指定首选画质。将下方「首选画质」切回自动即可按设备策略选档。".into()
                    };
                    body = body.child(note(&quality))
                        .child(self.play_rules(None,t,cx))
                        .child(row("全屏时其他画面",policy.secondary_label(),Action::Policy(Device::Secondary)))
                        .child(note("仅对提供高清档的自动画质房间临时降档，进出全屏时会重连。释放后重连可腾出播放器，返回直播墙时需重新加载。"))
                        .child(row("切换到其他页面",self.wall.audio.page.label(),Action::Audio(AudioAction::NextPage)))
                        .child(switch("最小化时自动画中画",p.prefs.auto_picture,Action::Profile(AutoPicture)))
                        .child(note("切页策略只在应用内生效。退到后台默认暂停。开启画中画后，在直播墙选中播放中的画面并回到系统桌面，仅保留这一路。锁屏或系统不允许时暂停。"));
                }
                Some(3) => {
                    let rotation = &self.wall.rotation;
                    body = body
                        .child(switch("锁定当前方向", rotation.locked, Action::Orientation))
                        .child(row(
                            "旋转后保留超出画面",
                            &format!("{} 秒", rotation.grace),
                            Action::Grace,
                        ))
                        .child(row(
                            "编辑布局与方向配对",
                            self.wall.layouts.name(self.wall.preset),
                            Action::Grid(GridAction::Open),
                        ))
                        .child(switch(
                            "声音跟随画面",
                            self.wall.audio.follow,
                            Action::Audio(AudioAction::Follow),
                        ))
                        .child(note(
                            "自动旋转时暂存放不下的房间，超时关闭。手动缩小布局需要确认。",
                        ));
                }
                Some(4) => {
                    body=body.child(row("弹幕样式和过滤","滚动、浮窗与过滤",Action::Gesture(GestureAction::Comments)))
                        .child(row("混音面板","音量、静音与声道",Action::Audio(AudioAction::Open)))
                        .child(switch("独占声音",self.wall.audio.exclusive,Action::Audio(AudioAction::Exclusive)))
                        .child(switch("声音跟随画面",self.wall.audio.follow,Action::Audio(AudioAction::Follow)))
                        .child(switch("全部静音",self.wall.audio.silent,Action::Audio(AudioAction::Silence)))
                        .child(note("声音跟随画面决定换位时音量、静音和声道的归属。临时独听只在本次观看生效。"));
                }
                Some(5) => {
                    let c = &self.follows.data;
                    let mut columns = t
                        .row()
                        .rounded(px(12.))
                        .child(label("封面列数", 15., t.text))
                        .child(div().flex_1());
                    for (name, n) in [("自动", 0), ("3", 3), ("4", 4), ("5", 5), ("6", 6)] {
                        columns = columns.child(
                            super::follows::button(name, F::Columns(n), c.columns == n, t, cx)
                                .min_w(px(48.)),
                        )
                    }
                    body = body
                        .child(t.heading("关注卡片"))
                        .child(
                            div()
                                .id("cover-density")
                                .overflow_x_scroll()
                                .child(columns.min_w(px(390.))),
                        )
                        .child(switch(
                            "主播头像",
                            !c.hide_avatar,
                            Action::Follow(F::Avatar),
                        ))
                        .child(switch("直播标题", c.details, Action::Follow(F::Details)))
                        .child(switch(
                            "房间号",
                            c.show_identity,
                            Action::Follow(F::Identity),
                        ))
                        .child(switch(
                            "平台图标",
                            !c.hide_platform,
                            Action::Follow(F::PlatformIcon),
                        ))
                        .child(self.monitor_page(t, cx))
                }
                Some(6) => {
                    body = body.child(switch("浅色外观", p.prefs.light, Action::Profile(Light)));
                    for (d, name, _) in DOCKS {
                        body = body.child(tap(
                            t.row()
                                .rounded(px(10.))
                                .child(label(name, 15., t.text))
                                .child(div().flex_1())
                                .when(d == self.wall.dock, |e| {
                                    e.child(icon("check", 20., t.accent))
                                }),
                            Action::Style(d),
                            cx,
                        ));
                    }
                    body = body
                        .child(switch(
                            "导航显示文字",
                            p.prefs.labels,
                            Action::Profile(Labels),
                        ))
                        .child(row(
                            "调整顺序",
                            if p.prefs.reverse {
                                "关注 · 直播墙 · 我的"
                            } else {
                                "直播墙 · 关注 · 我的"
                            },
                            Action::Profile(Order),
                        ))
                        .child(switch(
                            "闲置时收起控制条和导航",
                            self.wall.auto_hide,
                            Action::HideControls,
                        ))
                        .child(row(
                            "收起时间",
                            &format!("{} 秒", p.prefs.timeout),
                            Action::Profile(Edit::Timeout),
                        ));
                }
                Some(7) => {
                    body = body
                        .child(row(
                            "手势绑定",
                            "多画面与全屏",
                            Action::Gesture(GestureAction::Open),
                        ))
                        .child(switch(
                            "减少动效",
                            p.prefs.reduced,
                            Action::Profile(Reduced),
                        ))
                }
                Some(8) => {
                    use crate::diagnostics::Control as D;
                    let d = &self.diagnostics;
                    let a = Action::Diagnostic;
                    body = body.child(note(&format!(
                        "DD Monitor · {}　平板内部测试　　{}",
                        env!("CARGO_PKG_VERSION"),
                        d.message()
                    )));
                    if d.active() {
                        body = body
                            .child(row(
                                "标记当前时间",
                                &format!("已记录 {} 条", d.count()),
                                a(D::Mark),
                            ))
                            .child(row("停止采样", "保留本次记录", a(D::Stop)))
                            .child(switch("显示每路帧率和丢帧", d.fps, a(D::Fps)))
                            .child(switch("显示分辨率和解码类型", d.decoder, a(D::Decoder)))
                            .child(switch("显示取流和缓冲时间", d.network, a(D::Network)))
                            .child(switch("显示画面边界", d.bounds, a(D::Bounds)))
                            .child(switch("提示直播墙触摸位置", d.touch, a(D::Touch)));
                    } else if d.count() > 0 {
                        body = body
                            .child(row(
                                "预览诊断记录",
                                &format!("{} 条 · 可另存为文件", d.count()),
                                a(D::Preview),
                            ))
                            .child(row("清除本次记录", "仅清除内存中的报告", a(D::Clear)));
                    } else {
                        body=body.child(row("开始诊断","仅在本机采样",a(D::Begin)))
                            .child(note("记录播放阶段、格位和系统状态，不记录房间号、账号或弹幕。最多保留最近 2048 条。停止后可预览和另存，退出进程后清空。"));
                    }
                    #[cfg(feature = "developer-tools")]
                    {
                        body = body.child(row(
                            "控件展示中心",
                            "开发版",
                            Action::Profile(Open(Section::Gallery)),
                        ));
                    }
                }
                _ => body = body.child(note("此分类将在对应功能接入后开放设置。")),
            },
            #[cfg(feature = "developer-tools")]
            Section::Gallery => {
                let sample = Theme::new(p.bright);
                body = body
                    .child(switch(
                        "模拟浅色背景",
                        p.bright,
                        Action::Profile(SampleBackground),
                    ))
                    .child(switch("放大示例字号", p.large, Action::Profile(SampleSize)))
                    .child(switch("模拟窄屏", p.narrow, Action::Profile(SampleWidth)))
                    .child(
                        div()
                            .w(px(if p.narrow { 320. } else { w }))
                            .p(px(16.))
                            .bg(rgb(sample.rail))
                            .rounded(px(12.))
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(label(
                                "直播墙　 /　 关注　 /　 我的",
                                if p.large { 21. } else { 15. },
                                sample.text,
                            ))
                            .child(tap(
                                sample
                                    .row()
                                    .rounded(px(8.))
                                    .child(label(
                                        "示例开关",
                                        if p.large { 24. } else { 15. },
                                        sample.text,
                                    ))
                                    .child(div().flex_1())
                                    .child(toggle(p.sample, self.animate_switch, sample)),
                                Action::Profile(Sample),
                                cx,
                            ))
                            .child(tap(
                                label(
                                    if p.sample {
                                        "恢复示例"
                                    } else {
                                        "开启示例"
                                    },
                                    15.,
                                    0xffffff,
                                )
                                .rounded(px(8.))
                                .h(px(48.))
                                .bg(rgb(0x007ba8)),
                                Action::Profile(Sample),
                                cx,
                            ))
                            .child(label("禁用 · 不写入偏好", 13., sample.muted).h(px(48.))),
                    );
            }
            #[cfg(feature = "developer-tools")]
            Section::Tools => {
                body=body.child(note("匿名试播将替换当前预览墙，使用网络流量。首路默认有声，第二路静音。重启会自动恢复试播。"))
                .child(row("单路试播","B 站 · 999",Action::Trial(1)))
                .child(row("双路试播","B 站 · 999 和 55",Action::Trial(2)))
                .child(row("备用双路试播","B 站 · 7777 和 55",Action::Trial(3)))
                .child(row("恢复本地演示","停止试播",Action::Trial(0)))
                    .child(row(
                        "控件展示中心",
                        "仅开发版",
                        Action::Profile(Open(Section::Gallery)),
                    ))
                    .child(row("插件商店", "", Action::Profile(Open(Section::Store))));
            }
            Section::Home => {
                for m in p.prefs.order {
                    if !p.prefs.shown[m] {
                        continue;
                    }
                    let limit = usize::from(p.prefs.limits[m]);
                    let dest = match m {
                        0 => Action::Profile(Open(Section::History)),
                        1 => Action::Profile(Open(Section::Sets)),
                        _ => Action::Follow(F::Group(crate::catalog::Group::Frequent)),
                    };
                    body = body.child(
                        div()
                            .h(px(48.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(icon(["history", "layers", "heart"][m], 20., t.muted))
                                    .child(t.heading(MODULES[m])),
                            )
                            .child(glyph_button(
                                "chevron",
                                format!("查看全部{}", MODULES[m]),
                                dest,
                                false,
                                t,
                                cx,
                            )),
                    );
                    let mut line = div()
                        .flex()
                        .gap(px(16.))
                        .pb(px(16.))
                        .border_b_1()
                        .border_color(rgb(t.line));
                    if m == 2 {
                        let mut entries = self
                            .follows
                            .data
                            .entries
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| e.visits > 0)
                            .collect::<Vec<_>>();
                        entries.sort_by_key(|(_, e)| std::cmp::Reverse(e.visits));
                        for (i, e) in entries.iter().take(limit) {
                            let card = div()
                                .flex()
                                .flex_col()
                                .gap(px(7.))
                                .items_center()
                                .w(px((w / 5. - 14.).clamp(84., 120.)))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .relative()
                                        .size(px(56.))
                                        .child(self.avatar(&e.room, 56.))
                                        .when(
                                            e.room.live == Some(true)
                                                && !self.follows.failed.contains(&e.room.id),
                                            |d| {
                                                d.child(
                                                    div()
                                                        .absolute()
                                                        .right_0()
                                                        .bottom(px(1.))
                                                        .size(px(14.))
                                                        .rounded_full()
                                                        .border_2()
                                                        .border_color(rgb(t.bg))
                                                        .bg(rgb(0xfb7299)),
                                                )
                                            },
                                        ),
                                )
                                .child(
                                    super::follows::clipped(e.room.name.clone(), 14., t.text)
                                        .w_full()
                                        .text_center(),
                                );
                            line = line.child(tap(card, Action::Follow(F::Pick(*i)), cx));
                        }
                        if entries.is_empty() {
                            line = line.child(empty_link(
                                "暂无常看主播，前往关注",
                                Action::Page(Page::Follows),
                                t,
                                cx,
                            ))
                        }
                    } else if m == 1 {
                        let sets = &self.follows.data.sets.entries;
                        for s in sets.iter().take(limit) {
                            line =
                                line.child(self.combo_card(s, ((w - 16.) * 0.5).max(270.), t, cx));
                        }
                        if sets.is_empty() {
                            line = line.child(tap(
                                t.row()
                                    .rounded(px(12.))
                                    .child(icon("plus", 18., t.accent))
                                    .child(label("保存当前直播墙为组合", 15., t.text)),
                                Action::Combination(crate::combinations::Edit::New),
                                cx,
                            ));
                        }
                    } else {
                        let cw = ((w - 32.) / 3.).clamp(160., 320.);
                        for visit in self.follows.data.history.recent.iter().take(limit) {
                            line = line.child(self.recent_card(visit, cw, t, cx));
                        }
                        if self.follows.data.history.recent.is_empty() {
                            let (title, action) = if self.follows.data.history.paused {
                                ("记录已暂停，前往管理", dest)
                            } else {
                                ("暂无观看记录，前往关注", Action::Page(Page::Follows))
                            };
                            line = line.child(empty_link(title, action, t, cx));
                        }
                    }
                    body = body.child(
                        line.id(("mine-section", m))
                            .track_scroll(&self.mine_scroll.modules[m])
                            .overflow_x_scroll(),
                    );
                }
                if !p.prefs.shown.contains(&true) {
                    body = body.child(note("点右上角的铅笔图标，选择常用功能。"));
                }
            }
            Section::Groups => {
                body = body.child(row(
                    "管理分组",
                    "新建、查看、删除",
                    Action::Follow(F::Open(FollowPanel::Groups)),
                ));
                for (i, name) in self.follows.data.groups.iter().enumerate() {
                    let count = self
                        .follows
                        .data
                        .entries
                        .iter()
                        .filter(|e| e.folder == i)
                        .count();
                    body = body.child(row(
                        name,
                        &format!("{count} 位主播"),
                        Action::Follow(F::Group(crate::catalog::Group::Folder(i))),
                    ))
                }
            }
            Section::Monitor => body = body.child(self.monitor_page(t, cx)),
            Section::History => body = body.child(self.history_rows(w, t, cx)),
            Section::Sets => body = body.child(self.combo_list(w, t, cx)),
            #[cfg(feature = "developer-tools")]
            Section::Store => body = body.child(note("暂无适配此开发版的扩展。")),

            Section::Accounts => body = body.child(self.account_panel(t, cx)),
            Section::Sync => body = body.child(self.transfer_panel(t, cx)),
        }
        body
    }
}
