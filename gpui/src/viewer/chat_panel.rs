use super::follows::clipped;
use super::*;
use crate::chat::{Chat, Edit as C, Panel, Preferences};
use crate::placement::canonical;

pub(super) const INPUT: usize = 2_000_000_001;
pub(super) struct Drag {
    start: [f32; 2],
    panel: Panel,
    resize: bool,
}

impl Viewer {
    pub(super) fn load_chat(dir: Option<&std::path::Path>) -> Chat {
        let mut chat = Chat::default();
        if let Some(dir) = dir {
            match Preferences::load(dir) {
                Ok(prefs) => chat.prefs = prefs,
                Err(_) => chat.warning = Some("无法读取弹幕设置，原文件已保留"),
            }
        }
        chat
    }
    fn save_chat(&mut self) {
        if let Some(dir) = &self.data_dir {
            if self.chat.warning == Some("无法读取弹幕设置，原文件已保留") {
                return;
            }
            self.chat.warning = self
                .chat
                .prefs
                .save(dir)
                .err()
                .map(|_| "未能保存弹幕偏好，请重试");
        }
    }
    pub(super) fn expire_chat(&mut self, cx: &mut Context<Self>) {
        self.chat_expiry = self.chat.remaining().map(|d| {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(d + Duration::from_millis(20))
                    .await;
                let _ = this.update(cx, |v, cx| {
                    v.chat.expire(Instant::now());
                    v.expire_chat(cx);
                    cx.notify()
                });
            })
        });
    }
    pub(super) fn chat_input(&mut self, data: &str) {
        if let Some(i) = self.chat.pending.take() {
            if let Some(s) = data.strip_prefix("text:") {
                self.chat.prefs.filter.update(i, s);
                self.chat.lines.clear();
                self.save_chat();
            }
        }
    }
    pub(super) fn edit_chat(&mut self, edit: C, cx: &mut Context<Self>) {
        let live = self
            .wall
            .selected
            .and_then(|i| self.wall.slots[i])
            .and_then(|p| p.live)
            .map(canonical);
        match edit {
            C::Panel(i) => self.chat.tab = i,
            C::Window => {
                if live.is_some() {
                    self.chat
                        .bind(if self.chat.target == live { None } else { live });
                    self.wall.overlay = None;
                    self.wake(cx)
                }
            }
            C::Close => self.chat.bind(None),
            C::Options => {
                if let Some(i) = self.chat.visible(&self.wall) {
                    self.wall.selected = Some(i);
                    self.activate(Action::Gesture(GestureAction::Comments), cx);
                    self.chat.tab = 1;
                }
            }
            C::Text(i) => {
                self.chat.pending = Some(i);
                let title = ["屏蔽关键词", "屏蔽用户", "高亮用户"][i];
                let hint = if i == 0 {
                    "多个关键词用逗号分隔"
                } else {
                    "输入昵称或 UID，多个用逗号分隔"
                };
                crate::video_bridge::command(&serde_json::json!({
                    "token":INPUT,"title":title,"hint":hint,"value":self.chat.prefs.filter.text(i),
                    "limit":200,"submit":"保存"
                }).to_string());
            }
            other => {
                self.chat.prefs.edit(other, self.chat.tab == 1);
                if self.chat.tab == 2 {
                    self.chat.lines.clear();
                }
                self.chat.expire(Instant::now());
                self.expire_chat(cx);
                self.save_chat();
            }
        }
        cx.notify();
    }
    pub(super) fn chat_settings(&self, h: f32, t: Theme, cx: &Context<Self>) -> Div {
        let tab = self.chat.tab;
        let panel = |i| Action::Chat(C::Panel(i));
        let mut tabs = div().flex().w_full().gap(px(8.));
        for (i, name) in ["本路", "浮窗", "过滤", "滚动"].into_iter().enumerate() {
            tabs = tabs.child(tap(
                label(name, 15., if i == tab { t.accent } else { t.text })
                    .h(px(44.))
                    .flex_1()
                    .rounded(px(10.))
                    .bg(rgb(if i == tab { t.selected } else { t.card })),
                panel(i),
                cx,
            ));
        }
        let row = |name: &str, value: &str, action: Action| {
            tap(
                t.row()
                    .rounded(px(8.))
                    .child(label(name.to_owned(), 15., t.text))
                    .child(div().flex_1())
                    .child(clipped(value.to_owned(), 14., t.accent).max_w(px(240.)))
                    .child(icon("right", 15., t.muted)),
                action,
                cx,
            )
        };
        let switch = |title: &str, on: bool, a| {
            tap(
                t.row()
                    .rounded(px(8.))
                    .child(label(title.to_owned(), 15., t.text))
                    .child(div().flex_1())
                    .child(toggle(on, false, t)),
                a,
                cx,
            )
        };
        let note = |text: &str| {
            div()
                .p(px(10.))
                .text_size(px(14.))
                .text_color(rgb(t.muted))
                .child(text.to_owned())
        };
        let a = Action::Chat;
        let mut list = div().w_full().flex().flex_col().gap(px(8.));
        let p = self.wall.selected.and_then(|i| self.wall.slots[i]);
        let id = p.and_then(|p| p.live).map(canonical);
        if tab == 0 {
            if let Some(p) = p.filter(|_| self.wall.page == Page::Wall) {
                let status = id.map_or("本地", |id| self.chat.status(id));
                list = list
                    .child(note(&format!("{}　·　{status}", self.room_name(&p))))
                    .child(switch("画面内滚动", p.comments, Action::Comments));
                if let Some(id) = id {
                    let title = if self.chat.target.is_some() && self.chat.target != Some(id) {
                        "把浮窗切换至本路"
                    } else {
                        "本路弹幕浮窗"
                    };
                    list = list.child(switch(title, self.chat.target == Some(id), a(C::Window)));
                    if let Some(slot) = self.wall.selected {
                        let user = &self.accounts.user.current;
                        list = list.child(row(
                            if user.is_empty() {
                                "去 B 站发言"
                            } else {
                                "发送弹幕"
                            },
                            if user.is_empty() {
                                "客户端或网页"
                            } else {
                                user
                            },
                            Action::Account(crate::accounts::Edit::Compose(slot)),
                        ));
                    }
                }
            } else {
                list = list.child(note(
                    "在直播墙长按弹幕图标选择本路显示方式。这里调整所有房间的默认样式和过滤。",
                ));
            }
            list = list
                .child(row("滚动弹幕样式", "字号、速度、范围", panel(3)))
                .child(row("浮窗样式", "透明度、停留和吸附", panel(1)))
                .child(row("过滤", "关键词、用户和等级", panel(2)));
        } else if tab == 2 {
            let f = &self.chat.prefs.filter;
            list = list
                .child(switch("10 秒内重复消息只显示一次", f.dedup, a(C::Dedup)))
                .child(switch("只显示文字消息", f.plain, a(C::Plain)));
            for (i, title) in ["屏蔽关键词", "屏蔽用户", "高亮用户"]
                .into_iter()
                .enumerate()
            {
                let text = f.text(i);
                list = list.child(row(
                    title,
                    if text.is_empty() { "未设置" } else { text },
                    a(C::Text(i)),
                ));
            }
            let level = |n: u8| {
                if n == 0 {
                    "不限".to_string()
                } else {
                    format!("{n} 级及以上")
                }
            };
            list=list.child(row("最低用户等级",&level(f.level),a(C::Level)))
                .child(row("最低粉丝牌等级",&level(f.medal),a(C::Medal)))
                .child(note("过滤作用于滚动和浮窗。游客可能仅能看到昵称缩写，缺失等级或用户标识时不按该字段过滤。"));
        } else {
            let floating = tab == 1;
            let s = if floating {
                &self.chat.prefs.list
            } else {
                &self.chat.prefs.scroll
            };
            list = list
                .child(row("字体", s.font_name(), a(C::Font)))
                .child(row("字号", &s.size.to_string(), a(C::Size)))
                .child(row(
                    if floating {
                        "背景透明度"
                    } else {
                        "文字不透明度"
                    },
                    &format!("{}%", if floating { 100 - s.opacity } else { s.opacity }),
                    a(C::Opacity),
                ))
                .child(row(
                    if floating {
                        "消息停留"
                    } else {
                        "滚动速度"
                    },
                    &format!("{} 秒{}", s.seconds, if floating { "" } else { "/屏" }),
                    a(C::Seconds),
                ))
                .child(row(
                    "显示密度",
                    &format!("最多 {} 行", s.density),
                    a(C::Density),
                ))
                .child(switch("粗体", s.bold, a(C::Bold)))
                .child(switch("跟随区域缩放", s.scale, a(C::Scale)));
            if floating {
                list=list.child(switch("吸附屏幕边缘",self.chat.prefs.panel.snap,a(C::Snap)))
                    .child(row("恢复浮窗位置和大小","默认",a(C::ResetWindow)))
                    .child(note("拖动标题移动，拖动右下角调整大小。点击标题旁的更多按钮可以更改来源和样式。"));
            } else {
                list = list
                    .child(row(
                        "画面显示区域",
                        &format!("上方 {}%", s.area),
                        a(C::Area),
                    ))
                    .child(switch("文字描边", s.outline, a(C::Outline)))
                    .child(switch("文字阴影", s.shadow, a(C::Shadow)));
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .w_full()
            .child(tabs)
            .when_some(self.chat.warning, |el, s| el.child(note(s)))
            .child(
                div()
                    .id(SharedString::from(format!("chat-settings-{tab}")))
                    .overflow_y_scroll()
                    .max_h(px((h - 212.).max(100.)))
                    .child(list),
            )
    }

    pub(super) fn cancel_chat_drag(&mut self) {
        if let Some(d) = self.chat_drag.take() {
            self.chat.prefs.panel = d.panel;
        }
    }
    pub(super) fn chat_finger(
        &mut self,
        screen: [f32; 2],
        at: [f32; 2],
        phase: TouchPhase,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.wall.overlay.is_some() || self.chat.visible(&self.wall).is_none() {
            self.cancel_chat_drag();
            return false;
        }
        let [w, h] = screen;
        let panel = self.chat.prefs.panel;
        let [x, y, a, b] = panel.rect(w, h);
        let (dx, dy) = (at[0] - x, at[1] - y);
        match phase {
            TouchPhase::Started => {
                if !(0.0..a).contains(&dx) || !(0.0..b).contains(&dy) {
                    return false;
                }
                let resize = dy >= b - 44. && dx >= a - 44.;
                if resize || dy < 48. && dx < a - 96. {
                    self.chat_drag = Some(Drag {
                        start: at,
                        panel,
                        resize,
                    });
                    return true;
                }
                false
            }
            TouchPhase::Cancelled => {
                let dragged = self.chat_drag.is_some();
                self.cancel_chat_drag();
                cx.notify();
                dragged
            }
            _ => {
                let Some(d) = self.chat_drag.as_ref() else {
                    return false;
                };
                let end = phase == TouchPhase::Ended;
                self.chat.prefs.panel.drag(
                    screen,
                    d.panel.rect(w, h),
                    [at[0] - d.start[0], at[1] - d.start[1]],
                    d.resize,
                    end,
                );
                if end {
                    self.chat_drag = None;
                    self.save_chat();
                }
                cx.notify();
                true
            }
        }
    }
    pub(super) fn chat_window(&self, i: usize, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let [x, y, a, b] = self.chat.prefs.panel.rect(w, h);
        let s = &self.chat.prefs.list;
        let p = self.wall.slots[i].unwrap();
        let status = self.chat.status(p.live.unwrap());
        let size = s.size as f32
            * if s.scale {
                (a / 328.).clamp(0.8, 1.3)
            } else {
                1.
            };
        let font = match s.font.as_str() {
            "serif" => "Noto Serif CJK SC",
            "mono" => "monospace",
            _ => "Noto Sans CJK SC",
        };
        let mut content = at(12., 54., a - 24., b - 106.)
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_end()
            .gap(px(7.));
        let limit = usize::min(
            s.density.into(),
            ((b - 106.) / (size + 11.)).max(1.) as usize,
        );
        for m in self.chat.lines.iter().rev().take(limit).rev() {
            content = content.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .flex_shrink_0()
                    .text_size(px(size))
                    .font_family(font)
                    .when(s.bold, |e| e.font_weight(FontWeight::BOLD))
                    .child(
                        clipped(
                            if m.name.is_empty() {
                                "观众".into()
                            } else {
                                m.name.clone()
                            },
                            size,
                            if m.marked { 0xffd16a } else { 0x51d4ff },
                        )
                        .max_w(px(a * 0.3)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(if m.marked { 0xffd16a } else { WHITE }))
                            .child(m.text.clone()),
                    ),
            );
        }
        if self.chat.lines.is_empty() {
            content = content
                .justify_center()
                .items_center()
                .child(label(status, 14., MUTED));
        }
        let action = |left: f32, name, title: &'static str, c| {
            tool(
                at(left, 0., 48., 48.)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(name, 20., WHITE)),
                title,
                Action::Chat(c),
                cx,
            )
        };
        tap(
            at(x, y, a, b)
                .occlude()
                .rounded(px(15.))
                .overflow_hidden()
                .bg(rgba(0x15182000 | ((s.opacity as u32) * 255 / 100)))
                .border_1()
                .border_color(rgba(0xffffff28))
                .child(self.overlay_guard())
                .child(
                    at(14., 0., a - 110., 48.)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().size(px(8.)).rounded_full().bg(rgb(BLUE)))
                        .child(
                            clipped(self.room_name(&p), 15., WHITE)
                                .font_weight(FontWeight::SEMIBOLD),
                        ),
                )
                .child(action(a - 96., "more", "弹幕设置", C::Options))
                .child(action(a - 48., "close", "关闭弹幕浮窗", C::Close))
                .child(content)
                .child(tap(
                    at(10., b - 48., a - 58., 44.)
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(10.))
                        .bg(rgba(0x00000042))
                        .child(
                            clipped(
                                format!(
                                    "第 {} 格　·　{}",
                                    i + 1,
                                    if self.accounts.user.current.is_empty() {
                                        "去 B 站发言".into()
                                    } else {
                                        format!("{} 说点什么…", self.accounts.user.current)
                                    }
                                ),
                                14.,
                                WHITE,
                            )
                            .max_w(px(a - 75.)),
                        ),
                    Action::Account(crate::accounts::Edit::Compose(i)),
                    cx,
                ))
                .child(
                    at(a - 44., b - 44., 44., 44.)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("resize", 16., MUTED)),
                ),
            Action::Stay,
            cx,
        )
    }
}
