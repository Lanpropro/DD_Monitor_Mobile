use super::follows::clipped;
use super::*;
use crate::{accounts::Edit as A, following::BILI, placement::canonical};
use serde_json::json;

impl Viewer {
    pub(super) fn account_action(&mut self, edit: A) {
        let req = match edit {
            A::Login => json!({"op":"login"}),
            A::WebExit => json!({"op":"web-exit"}),
            A::Manage => json!({"op":"manage"}),
            A::Load => json!({"op":"load"}),
            A::Read(page) => json!({"op":"read","page":page}),
            A::Home(uid) => json!({"op":"home","uid":uid}),
            A::Compose(i) => {
                let Some(p) = self.wall.slots.get(i).copied().flatten() else {
                    return;
                };
                let Some(id) = p.live else { return };
                json!({"op":"compose","source":id,"room":canonical(id),"name":self.room_name(&p),"generation":p.refreshes})
            }
            A::Import => {
                if self.follows.unreadable {
                    self.accounts.report = "本地名册读取失败，请先到关注页重试".into();
                    return;
                }
                self.accounts.apply(&mut self.follows.data);
                self.follows.filter();
                self.save_follows();
                if self.follows.unsaved {
                    self.accounts.report = "未能保存，请在关注页重试保存".into()
                }
                return;
            }
            A::Toggle(id) => {
                if let Some(page) = self.accounts.remote.as_mut() {
                    if !page.selected.remove(&id) {
                        page.selected.insert(id);
                    }
                }
                return;
            }
            A::All => {
                if let Some(page) = self.accounts.remote.as_mut() {
                    if page.selected.is_empty() {
                        page.selected.extend(
                            page.rooms
                                .iter()
                                .filter(|r| self.follows.data.index(BILI, r.id).is_none())
                                .map(|r| r.id),
                        );
                    } else {
                        page.selected.clear()
                    }
                }
                return;
            }
            A::Cancel => {
                self.accounts.remote = None;
                self.accounts.report.clear();
                return;
            }
        };
        crate::video_bridge::command(&format!("account:{req}"));
    }

    pub(super) fn account_panel(&self, t: Theme, cx: &Context<Self>) -> Div {
        let user = &self.accounts.user;
        let line = |name: &str, hint: &str, edit: A| {
            tap(
                t.row()
                    .rounded(px(10.))
                    .child(clipped(name.to_owned(), 15., t.text).flex_1().min_w_0())
                    .child(label(hint.to_owned(), 14., t.accent))
                    .child(icon("right", 16., t.muted)),
                Action::Account(edit),
                cx,
            )
        };
        let note = |text: String| {
            div()
                .text_color(rgb(t.muted))
                .text_size(px(14.))
                .p(px(9.))
                .child(text)
        };
        let mut body = div().w_full().flex().flex_col().gap(px(10.));
        if cfg!(target_os = "windows") {
            let mode = if self.offline_preview() {
                "离线预览 · 使用示例关注和画面。"
            } else {
                "B 站实播 · 游客观看，关注仅保存在本机。"
            };
            return body.child(note(format!(
                "{mode}登录、读取 B 站关注和发言请在 Android 真机上测试。"
            )));
        }
        if user.web_trial {
            if user.current.is_empty() {
                return body
                    .child(line("游客观看", "在 DD 内登录 B 站", A::Login))
                    .child(note("网页实验版 · 在哔哩哔哩官方页面登录并核对昵称后，可勾选导入关注，也可在直播墙手动发弹幕。".into()))
                    .child(note("重启 DD 后请重新核对账号。网页可能仍处于登录状态，清除后不会影响本地关注或其他应用。".into()))
                    .child(line("实验版网页登录状态", "清除", A::WebExit));
            }
            body = body
                .child(line(&user.current, "退出网页登录", A::WebExit))
                .child(note("B 站网页账号 · 只导入你选中的直播间。发言请在对应画面内长按弹幕图标，选择「发送弹幕」。".into()));
        } else {
            body = body
                .child(line(
                    if user.current.is_empty() { "游客观看" } else { &user.current },
                    "前往 B 站登录",
                    A::Login,
                ))
                .child(note("可用本机哔哩哔哩或浏览器登录。登录状态仅留在 B 站，不会自动导入 DD。看直播、读弹幕和管理本地关注均可使用游客身份。".into()));
        }
        if user.blocked {
            return body
                .child(note("无法读取本机凭据，已保留原文件。".into()))
                .child(line("重新读取本机账号", "重试", A::Load));
        }
        if user.count > 0 {
            body = body.child(line(
                "切换、设置展示身份或退出",
                &format!("{} 个本机账号", user.count),
                A::Manage,
            ));
            body = body.child(note("已有本机账号仍可用于互动和手动读取关注。切回游客可保留账号，退出会移除本机凭据，本版暂时无法重新添加。".into()));
        }
        if user.current.is_empty() {
            return body;
        }
        if !self.accounts.report.is_empty() {
            body = body.child(note(self.accounts.report.clone()))
        }
        let Some(page) = &self.accounts.remote else {
            return body.child(line("导入 B 站关注", "读取并勾选", A::Read(1)));
        };
        body = body.child(line(
            &format!("第 {} 页　·　{} 个直播间", page.page, page.rooms.len()),
            "结束导入",
            A::Cancel,
        ));
        if !page.skipped.is_empty() {
            body = body.child(note(format!(
                "未取得直播间资料，已跳过 {} 人　{}",
                page.skipped.len(),
                page.skipped.join("、")
            )));
        }
        if !page.rooms.is_empty() {
            body = body.child(line(
                "选择本页未关注的主播",
                if page.selected.is_empty() {
                    "全选"
                } else {
                    "全不选"
                },
                A::All,
            ));
        }
        if !page.selected.is_empty() {
            body = body.child(line(
                &format!("加入本地关注 · {} 人", page.selected.len()),
                "确认导入",
                A::Import,
            ));
        } else {
            if page.page > 1 {
                body = body.child(line("上一页", "读取", A::Read(page.page - 1)))
            }
            if page.next {
                body = body.child(line("下一页", "读取", A::Read(page.page + 1)))
            }
        }
        for r in &page.rooms {
            if self.follows.data.index(BILI, r.id).is_some() {
                body = body.child(
                    t.row()
                        .child(clipped(r.name.clone(), 15., t.muted).flex_1())
                        .child(label("已关注", 14., t.muted)),
                )
            } else {
                body = body.child(line(
                    &format!("{}　·　{}", r.name, r.id),
                    if page.selected.contains(&r.id) {
                        "已选中"
                    } else {
                        "选择"
                    },
                    A::Toggle(r.id),
                ))
            }
        }
        body
    }
}
