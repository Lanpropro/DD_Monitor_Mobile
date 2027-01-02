use super::follows::clipped;
use super::*;
use crate::{
    following::BILI,
    monitor::{Edit as M, Play, FIELDS},
};

const FILTERS: [&str; 5] = ["全部状态", "已监控", "直播中", "未开播", "待核实"];
const LIMIT: usize = 24;

impl Viewer {
    pub(super) fn monitor_needed(&self) -> bool {
        self.follows.data.monitoring()
            || self.wall.page == Page::Mine
                && (self.wall.profile.section == crate::profile::Section::Monitor
                    || self.wall.profile.detail == Some(5))
    }
    pub(super) fn schedule_notice(&mut self, cx: &mut Context<Self>) {
        if self.monitor.notices.is_empty() || self.notice_timer.is_some() {
            return;
        }
        self.notice_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(8)).await;
            let _ = this.update(cx, |v, cx| {
                v.notice_timer = None;
                v.edit_monitor(M::Dismiss, cx);
                cx.notify();
            });
        }));
    }
    pub(super) fn notice(&self, w: f32, cx: &Context<Self>) -> Div {
        let (id, on) = self.monitor.notices[0];
        let name = self
            .follows
            .lookup(id)
            .map(|r| r.name.as_str())
            .unwrap_or("主播");
        let width = 410f32.min(w - 32.);
        at((w - width) / 2., 66., width, 52.)
            .occlude()
            .bg(rgb(PANEL))
            .rounded(px(14.))
            .child(self.overlay_guard())
            .flex()
            .items_center()
            .child(tap(
                div()
                    .pl(px(16.))
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(12.))
                    .items_center()
                    .child(label(if on { "开播" } else { "下播" }, 14., BLUE))
                    .child(clipped(name.to_string(), 15., WHITE).flex_1())
                    .child(label("查看", 14., BLUE)),
                Action::Monitor(M::Notice),
                cx,
            ))
            .child(tap(
                surface().size(px(48.)).child(icon("close", 17., WHITE)),
                Action::Monitor(M::Dismiss),
                cx,
            ))
    }
    fn monitor_indices(&self) -> Vec<usize> {
        self.follows
            .data
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                self.monitor
                    .matches(e, self.follows.failed.contains(&e.room.id))
                    .then_some(i)
            })
            .collect()
    }
    pub(super) fn edit_monitor(&mut self, edit: M, cx: &mut Context<Self>) {
        if matches!(edit, M::Notice | M::Dismiss) {
            self.notice_timer = None;
            if !self.monitor.notices.is_empty() {
                let (id, _) = self.monitor.notices.remove(0);
                if edit == M::Notice {
                    self.follows.clear();
                    self.follows.cancel_target();
                    if let Some(i) = self.follows.data.index(BILI, id) {
                        self.follow_action(F::Pick(i));
                        self.wake(cx);
                    }
                }
            }
            self.schedule_notice(cx);
            return;
        }
        if self.follows.unreadable || self.follows.unsaved {
            self.follow_action(F::Retry);
            return;
        }
        let was = self.follows.data.monitoring();
        let mut changed = Vec::new();
        match edit {
            M::Scope => {
                self.monitor.scope =
                    (self.monitor.scope + 1) % (self.follows.data.groups.len() + 2);
                self.monitor.page = 0;
                return;
            }
            M::Filter => {
                self.monitor.filter = (self.monitor.filter + 1) % FILTERS.len();
                self.monitor.page = 0;
                return;
            }
            M::Page(i) => {
                self.monitor.page = i;
                return;
            }
            M::Quiet => self.follows.data.settings.quiet ^= true,
            M::From => {
                let s = &mut self.follows.data.settings;
                s.from = (s.from + 1) % 24
            }
            M::To => {
                let s = &mut self.follows.data.settings;
                s.to = (s.to + 1) % 24
            }
            M::Account(id) => {
                crate::video_bridge::command(&format!(
                    "account:{}",
                    serde_json::json!({"op":"prefer","room":id})
                ));
                return;
            }
            M::Set(index, field) => {
                if let Some(i) = index {
                    self.follows.data.entries[i].rule.play.change(field)
                } else {
                    self.follows.data.settings.play.change(field)
                }
            }
            M::Reset(index) => {
                if let Some(i) = index {
                    self.follows.data.entries[i].rule.play = Play::default();
                } else {
                    self.follows.data.settings.play = Play::default();
                }
            }
            M::Toggle(i, start) => {
                let rule = &mut self.follows.data.entries[i].rule;
                if start {
                    rule.start ^= true
                } else {
                    rule.end ^= true
                }
                changed.push(i);
            }
            M::Batch(start, end) => {
                if !matches!(self.follows.panel, Some(FollowPanel::MonitorBatch)) {
                    return;
                }
                changed = std::mem::take(&mut self.monitor.batch);
                for &i in &changed {
                    let rule = &mut self.follows.data.entries[i].rule;
                    rule.start = start;
                    rule.end = end;
                }
                self.follow_action(F::Dismiss);
            }
            M::Prepare => {
                self.monitor.batch = self.monitor_indices();
                if !self.monitor.batch.is_empty() {
                    self.follow_action(F::Open(FollowPanel::MonitorBatch))
                }
                return;
            }
            M::Notice | M::Dismiss => unreachable!(),
        }
        for i in changed {
            let e = &self.follows.data.entries[i];
            self.monitor.forget(e.room.id);
            self.monitor.record(e, self.follows.data.settings, true);
        }
        self.save_follows();
        if !was && self.follows.data.monitoring() {
            self.refresh_follows()
        }
    }
    fn mon_row(&self, name: &str, value: &str, action: M, t: Theme, cx: &Context<Self>) -> Div {
        tap(
            t.row()
                .rounded(px(9.))
                .child(clipped(name.to_owned(), 15., t.text).flex_1())
                .child(clipped(value.to_owned(), 14., t.accent).max_w(px(200.)))
                .child(icon("right", 15., t.muted)),
            Action::Monitor(action),
            cx,
        )
    }
    pub(super) fn play_rules(&self, index: Option<usize>, t: Theme, cx: &Context<Self>) -> Div {
        let c = &self.follows.data;
        let play = index.map_or(c.settings.play, |i| c.entries[i].rule.play);
        let mut list = div().flex().flex_col().w_full().gap(px(7.));
        if let Some(i) = index {
            let e = &c.entries[i];
            for (name, start, on) in [
                ("开播提醒", true, e.rule.start),
                ("下播提醒", false, e.rule.end),
            ] {
                list = list.child(tap(
                    t.row()
                        .rounded(px(9.))
                        .child(label(name, 15., t.text))
                        .child(div().flex_1())
                        .child(toggle(on, false, t)),
                    Action::Monitor(M::Toggle(i, start)),
                    cx,
                ))
            }
        }
        list = list.child(
            div()
                .px(px(10.))
                .py(px(6.))
                .text_color(rgb(t.muted))
                .text_size(px(14.))
                .child("轻触轮换，下次上墙生效。独占开启时只保留一路声音，实际画质由直播源决定。"),
        );
        for (field, name) in FIELDS {
            let value = if index.is_none()
                && field == crate::monitor::Field::Quality
                && play.quality.is_none()
            {
                format!("自动 · {}", self.wall.policy.mode_label())
            } else {
                play.value(field, index.is_none())
            };
            list = list.child(self.mon_row(name, &value, M::Set(index, field), t, cx));
        }
        if let Some(i) = index.filter(|_| self.accounts.user.count > 0) {
            list = list.child(self.mon_row(
                "首选发言身份",
                "查看或选择",
                M::Account(c.entries[i].room.id),
                t,
                cx,
            ));
        }
        if play != Play::default() {
            list = list.child(self.mon_row(
                "重置播放参数",
                if index.is_some() {
                    "全部继承全局"
                } else {
                    "恢复默认"
                },
                M::Reset(index),
                t,
                cx,
            ));
        }
        if self.follows.unsaved {
            list = list.child(tap(
                t.row().child(label("未能保存，点此重试", 14., t.accent)),
                Action::Follow(F::Retry),
                cx,
            ))
        }
        list
    }

    pub(super) fn monitor_page(&self, t: Theme, cx: &Context<Self>) -> Div {
        let f = &self.follows;
        let c = &f.data;
        let s = c.settings;
        let scope = self.monitor.scope_name(c);
        let ids = self.monitor_indices();
        let count = ids.len();
        let pages = count.div_ceil(LIMIT).max(1);
        let page = self.monitor.page.min(pages - 1);
        let mut body = div().flex().flex_col().w_full().gap(px(9.));
        if f.unreadable || f.unsaved {
            return body.child(tap(
                t.row().child(label("名册读写失败，请重试", 15., t.accent)),
                Action::Follow(F::Retry),
                cx,
            ));
        }
        body=body.child(div().text_size(px(14.)).text_color(rgb(t.muted)).p(px(8.)).child(
            "仅在应用前台监控，每分钟检查。网络异常时延长间隔。提醒不会替换画面，等待格开播后仍会自动播放。"))
            .child(self.mon_row("监控范围",&scope,M::Scope,t,cx))
            .child(self.mon_row("状态筛选",FILTERS[self.monitor.filter],M::Filter,t,cx))
            .child(tap(t.row().rounded(px(9.)).child(label("免打扰",15.,t.text)).child(div().flex_1()).child(toggle(s.quiet,false,t)),Action::Monitor(M::Quiet),cx));
        if s.quiet {
            let suffix = if s.from == s.to {
                " · 全天"
            } else if s.from > s.to {
                " · 次日"
            } else {
                ""
            };
            body = body
                .child(self.mon_row("开始时间", &format!("{:02}:00", s.from), M::From, t, cx))
                .child(self.mon_row("结束时间", &format!("{:02}:00{suffix}", s.to), M::To, t, cx));
        }
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(t.heading(format!("主播　{count}")))
                .child(tap(
                    label(
                        if f.pending() > 0 {
                            "正在刷新…"
                        } else {
                            "刷新状态"
                        },
                        14.,
                        t.accent,
                    )
                    .h(px(44.))
                    .w(px(108.)),
                    Action::Follow(F::Refresh),
                    cx,
                )),
        );
        if count == 0 {
            return body.child(tap(
                t.row()
                    .rounded(px(10.))
                    .child(label("没有匹配的主播，前往关注 ›", 15., t.accent)),
                Action::Page(Page::Follows),
                cx,
            ));
        }
        body = body.child(self.mon_row(
            "批量设置提醒",
            &format!("预览 {count} 人"),
            M::Prepare,
            t,
            cx,
        ));
        if page > 0 {
            body = body.child(self.mon_row(
                "上一页",
                &format!("{} / {pages}", page + 1),
                M::Page(page - 1),
                t,
                cx,
            ))
        }
        for &i in ids.iter().skip(page * LIMIT).take(LIMIT) {
            let e = &c.entries[i];
            let status = if f.failed.contains(&e.room.id) {
                "刷新失败"
            } else {
                super::follows::state(&e.room).0
            };
            let mode = match (e.rule.start, e.rule.end) {
                (true, true) => "开播与下播",
                (true, false) => "开播提醒",
                (false, true) => "下播提醒",
                _ => "不提醒",
            };
            let info = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(clipped(e.room.name.clone(), 15., t.text))
                .child(clipped(
                    format!("{} · {status}", c.groups[e.folder]),
                    13.,
                    t.muted,
                ));
            let row = t
                .row()
                .rounded(px(11.))
                .h(px(68.))
                .child(self.avatar(&e.room, 44.))
                .child(info)
                .child(label(
                    mode,
                    14.,
                    if e.rule.start || e.rule.end {
                        t.accent
                    } else {
                        t.muted
                    },
                ))
                .child(icon("right", 16., t.muted));
            body = body.child(tap(
                row,
                Action::Follow(F::Open(FollowPanel::Monitor(i))),
                cx,
            ));
        }
        if page + 1 < pages {
            body = body.child(self.mon_row(
                "下一页",
                &format!("{} / {pages}", page + 1),
                M::Page(page + 1),
                t,
                cx,
            ))
        }
        body
    }
}
