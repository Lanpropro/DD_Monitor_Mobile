use super::follows::clipped;
use super::*;
use crate::transfer::{
    transaction, Backup, Changes, Edit as T, Report, Result as TransferResult, DEFAULT_SCOPES,
    SCOPES,
};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

const PAGE: usize = 10;
const IN: &str = "transfer-in.tmp";
const OUT: &str = "transfer-out.tmp";

#[derive(Default, Copy, Clone, PartialEq, Debug)]
pub(super) enum Step {
    #[default]
    Home,
    Export,
    Scopes,
    Review,
    Verifying,
    Opening,
    Saving,
}

#[derive(Default)]
pub(super) struct Transfer {
    step: Step,
    incoming: Option<Backup>,
    choices: Changes,
    report: Option<Report>,
    message: String,
    page: usize,
    read: Option<Task<()>>,
    numbers: Vec<usize>,
    token: Option<usize>,
    next: usize,
}
impl Transfer {
    pub fn open(&self) -> bool {
        self.step != Step::Home
    }
    pub fn busy_file(&self) -> bool {
        matches!(self.step, Step::Opening | Step::Saving)
    }
    pub fn scroll_key(&self) -> (Step, usize) {
        (self.step, self.page)
    }
    fn reset(&mut self, message: &str) {
        *self = Self {
            message: message.into(),
            ..Default::default()
        };
    }
}

impl Viewer {
    pub(super) fn transfer_response(&mut self, s: &str, cx: &mut Context<Self>) {
        let Some(dir) = self.data_dir.clone() else {
            return;
        };
        if s != "preview" {
            if matches!(self.transfer.step, Step::Saving | Step::Opening) {
                self.transfer.reset(s);
            }
            return;
        }
        let file = dir.join(IN);
        if self.transfer.step != Step::Opening {
            let _ = fs::remove_file(file);
            return;
        }
        let task = cx.background_executor().spawn(async move {
            let bytes = fs::read(&file);
            let _ = fs::remove_file(file);
            Backup::read(&bytes.map_err(|_| "无法读取本机临时文件")?)
        });
        self.transfer.read = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |v, cx| {
                let state = &mut v.transfer;
                if state.step != Step::Opening {
                    return;
                }
                match result {
                    Ok(data) => {
                        let available = data.available();
                        state.choices.scopes =
                            std::array::from_fn(|i| DEFAULT_SCOPES[i] && available[i]);
                        state.numbers = data.verify_numbers(&v.follows.data);
                        state.incoming = Some(data);
                        state.step = Step::Scopes;
                    }
                    Err(e) => state.reset(e),
                }
                cx.notify();
            });
        }));
    }
    pub(super) fn verify_next(&mut self) {
        let s = &mut self.transfer;
        if s.step != Step::Verifying || s.token.is_some() || !self.follows.foreground {
            return;
        }
        let ids = s
            .numbers
            .iter()
            .skip(s.next)
            .take(50)
            .copied()
            .collect::<Vec<_>>();
        if ids.is_empty() {
            s.step = Step::Scopes;
            if let Err(message) = self.change_transfer(T::Preview) {
                self.transfer.message = message.into();
            }
            return;
        }
        let token = self
            .follows
            .request(crate::following::Request::VerifyImport(ids.clone()));
        s.token = Some(token);
        crate::video_bridge::command(
            &serde_json::json!({"token":token,"identities":ids}).to_string(),
        );
    }

    pub(super) fn import_ids(&mut self, token: usize, ids: Vec<usize>, json: &str) {
        let s = &mut self.transfer;
        if s.step != Step::Verifying || s.token != Some(token) {
            return;
        }
        s.token = None;
        let Ok(found) = serde_json::from_str::<std::collections::HashMap<usize, usize>>(json)
        else {
            s.step = Step::Scopes;
            s.message = "核验中断，可重试。直接预览将跳过未核验的房间".into();
            return;
        };
        for raw in &ids {
            if let Some(&id) = found.get(raw).filter(|id| **id > 0) {
                s.choices.verified.insert(*raw, id);
            }
        }
        s.next += ids.len();
        self.verify_next();
    }

    pub(super) fn edit_transfer(&mut self, action: T, cx: &mut Context<Self>) {
        if let Err(e) = self.change_transfer(action) {
            self.transfer.message = e.into();
        }
        cx.notify();
    }
    fn change_transfer(&mut self, action: T) -> TransferResult<()> {
        let state = &mut self.transfer;
        state.message.clear();
        if action == T::Cancel || action == T::Back && state.step != Step::Review {
            state.reset("");
            return Ok(());
        }
        let dir = self.data_dir.as_deref().ok_or("本机数据目录不可用")?;
        match action {
            T::Open | T::Export if state.step == Step::Home => {
                if self.follows.unreadable || self.follows.unsaved {
                    return Err("请先在关注页恢复或保存本机数据");
                }
                if action == T::Open {
                    state.step = Step::Opening;
                    crate::video_bridge::command("backup:open");
                } else {
                    state.choices.scopes = DEFAULT_SCOPES;
                    state.step = Step::Export;
                }
            }
            T::Verify
                if state.step == Step::Scopes
                    && state.choices.scopes[0]
                    && !state.numbers.is_empty() =>
            {
                state.step = Step::Verifying;
                state.next = 0;
                state.choices.verified.clear();
                state.choices.chosen.clear();
                self.verify_next();
            }
            T::Back if state.step == Step::Review => {
                state.step = Step::Scopes;
                state.report = None;
                state.page = 0;
            }
            T::Choose(i)
                if i < SCOPES.len() && matches!(state.step, Step::Export | Step::Scopes) =>
            {
                if state.incoming.as_ref().is_none_or(|b| b.available()[i]) {
                    state.choices.scopes[i] ^= true;
                    if i == 0 {
                        state.choices.chosen.clear();
                    }
                }
            }
            T::Save if state.step == Step::Export => {
                if self.follows.unreadable
                    || self.follows.unsaved
                    || state.choices.scopes[2] && self.warning.get().is_some()
                    || (state.choices.scopes[3] || state.choices.scopes[5])
                        && self.chat.warning.is_some()
                {
                    return Err("所选项目未正常读取或保存，请先重试");
                }
                let time = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let bytes = Backup::export(
                    &self.follows.data,
                    &self.wall,
                    &self.chat.prefs,
                    state.choices.scopes,
                    time,
                )?;
                fs::write(dir.join(OUT), bytes).map_err(|_| "临时文件写入失败，请检查存储空间")?;
                state.step = Step::Saving;
                crate::video_bridge::command("backup:save");
            }
            T::Preview | T::Apply
                if (action == T::Preview && state.step == Step::Scopes)
                    || (action == T::Apply && state.step == Step::Review) =>
            {
                if self.follows.unreadable || self.follows.unsaved {
                    return Err("名册尚未正常保存，暂不导入");
                }
                if state.choices.scopes[2] && self.warning.get().is_some()
                    || (state.choices.scopes[3] || state.choices.scopes[5])
                        && self.chat.warning.is_some()
                {
                    return Err("所选项目读取或保存失败，请先在本机重试");
                }
                let backup = state.incoming.as_ref().ok_or("请重新选择备份文件")?;
                let plan = backup.plan(
                    &self.follows.data,
                    &self.wall,
                    &self.chat.prefs,
                    &state.choices,
                )?;
                if action == T::Preview || state.report.as_ref() != Some(&plan.report) {
                    if action == T::Apply {
                        state.message = "本机数据已有变化，请重新核对".into();
                    }
                    state.page = 0;
                    state.report = Some(plan.report);
                    state.step = Step::Review;
                    return Ok(());
                }
                if let Err(e) = transaction::commit(
                    dir,
                    &plan,
                    &self.wall,
                    &self.chat.prefs,
                    state.choices.scopes,
                ) {
                    if dir.join("import-v1.rollback").exists() {
                        self.data_dir = None;
                        self.warning
                            .set(Some("恢复未完成，已暂停本机读写。请清理空间后重启"));
                    }
                    return Err(e);
                }
                self.follows.data = plan.catalog;
                self.follows.clear();
                self.follows.filter();
                let layouts_changed = self.wall.layouts != plan.layouts;
                self.wall.layouts = plan.layouts;
                self.wall.profile.prefs.light = plan.light;
                self.chat.prefs = plan.chat;
                if layouts_changed {
                    if let Ok(bytes) = self.wall.encode() {
                        self.saved.replace(bytes);
                    }
                }
                let r = plan.report;
                let count = state.choices.chosen.len();
                let refresh = state.choices.scopes[0] && r.added > 0;
                state.reset(&format!(
                    "导入完成　新增关注 {} · 组合 {} · 布局 {} · 更新偏好 {} · 仅保留 {} · 跳过 {}",
                    r.added, r.sets, r.layouts, count, r.unavailable, r.skipped
                ));
                if refresh {
                    self.refresh_follows();
                }
            }
            T::Field(id, index) if state.step == Step::Review => {
                if !state.choices.chosen.remove(&(id, index)) {
                    state.choices.chosen.insert((id, index));
                }
            }
            T::Page(page) if state.step == Step::Review => {
                if state
                    .report
                    .as_ref()
                    .is_some_and(|r| page * PAGE < r.rows.len())
                {
                    state.page = page
                }
            }
            _ => (),
        }
        Ok(())
    }

    pub(super) fn transfer_panel(&self, t: Theme, cx: &Context<Self>) -> Div {
        let s = &self.transfer;
        let c = &self.follows.data;
        let mut body = div().flex().flex_col().w_full().gap(px(10.));
        let note = |text: String| {
            div()
                .p(px(13.))
                .w_full()
                .rounded(px(10.))
                .bg(rgb(t.card))
                .text_color(rgb(t.muted))
                .text_size(px(14.))
                .child(text)
        };
        let button = |name: &str, action: T, active: bool| {
            tap(
                label(name.to_owned(), 15., if active { t.accent } else { t.text })
                    .px(px(18.))
                    .h(px(46.))
                    .rounded(px(9.))
                    .bg(rgb(if active { t.selected } else { t.card })),
                Action::Transfer(action),
                cx,
            )
        };
        let line = || {
            div()
                .flex()
                .w_full()
                .items_center()
                .gap(px(10.))
                .flex_wrap()
        };
        let choice = |name: String, action: T, on: bool| {
            tap(
                t.row()
                    .rounded(px(10.))
                    .child(clipped(name, 15., t.text).flex_1())
                    .child(toggle(on, false, t)),
                Action::Transfer(action),
                cx,
            )
        };
        if !s.message.is_empty() {
            body = body.child(note(s.message.clone()));
        }
        match s.step {
            Step::Home => {
                body=body.child(t.heading("本机备份"))
                    .child(note(format!("{} 位关注　·　{} 个分组　·　{} 个组合　·　{} 条历史",c.entries.len(),c.groups.len(),c.sets.entries.len(),c.history.recent.len())))
                    .child(line().child(button("导出备份",T::Export,true)).child(button("从文件导入",T::Open,false)))
                    .child(t.heading("支持的文件"))
                    .child(note("移动端 v1 可按需迁移关注、主播设置、布局、组合和弹幕过滤。历史和外观需单独选入。".into()))
                    .child(note("桌面版 v1 可导入关注、分组、置顶，以及可对应的开播提醒、画质和音量。保留本机分组和顺序，新增主播追加，不改变平台关注。".into()))
                    .child(note("仅使用你选择的文件。备份为明文 JSON，请妥善保管。账号、发言身份、临时播放地址、缓存和设备设置不随文件迁移。".into()));
                if !c.unavailable.is_empty() {
                    body=body.child(t.heading("暂未适配的平台"))
                        .child(note(format!("已保留 {} 条记录，可随关注再次导出。不会请求这些平台，也不会自动安装扩展。",c.unavailable.len())));
                }
            }
            Step::Verifying => {
                body = body
                    .child(t.heading("核验 B 站房间号"))
                    .child(note(format!(
                        "已查询 {} / {}。退出或取消后不再查询，也不会导入。",
                        s.next,
                        s.numbers.len()
                    )))
                    .child(line().child(button("取消", T::Cancel, false)));
            }
            Step::Opening | Step::Saving => {
                body = body.child(note(
                    if s.step == Step::Opening {
                        "正在读取所选备份…"
                    } else {
                        "正在保存所选备份…"
                    }
                    .into(),
                ))
            }
            Step::Export | Step::Scopes => {
                let export = s.step == Step::Export;
                let input = s.incoming.as_ref();
                let title = if export {
                    "选择导出内容"
                } else if input.is_some_and(Backup::desktop) {
                    "桌面备份 v1 · 选择导入内容"
                } else {
                    "移动备份 v1 · 选择导入内容"
                };
                body = body.child(t.heading(title));
                let counts = input.map(Backup::scope_counts);
                for (i, title) in SCOPES.iter().enumerate() {
                    if input.is_some_and(|b| !b.available()[i]) {
                        continue;
                    }
                    let text = if let Some(n) = counts.filter(|_| matches!(i, 0 | 1 | 2 | 4)) {
                        format!("{title}　·　{}", n[i])
                    } else {
                        title.to_string()
                    };
                    body = body.child(choice(text, T::Choose(i), s.choices.scopes[i]));
                }
                body=body.child(note(if export{
                    "备份可包含主播信息、备注和屏蔽词。请把文件保存在可信位置。"
                }else{
                    "下一步先预览。组合和布局只添加到目录，不改变正在播放的画面。选中的弹幕过滤和外观会替换对应设置。"
                }.into()));
                let mut actions = line().child(button("取消", T::Cancel, false));
                if export {
                    actions = actions.child(button("选择保存位置", T::Save, true));
                } else if !s.numbers.is_empty() && s.choices.scopes[0] {
                    body=body.child(note(format!("有 {} 个编号需确认。核验时只向 B 站匿名查询这些房间号，短号和长号会合并。未核实项会跳过。",s.numbers.len())));
                    actions = actions
                        .child(button("仅预览已核实项", T::Preview, false))
                        .child(button("核验并预览", T::Verify, true));
                } else {
                    actions = actions.child(button("预览差异", T::Preview, true));
                }
                body = body.child(actions);
            }
            Step::Review => {
                let Some(r) = &s.report else {
                    return body;
                };
                body=body.child(t.heading("确认导入"))
                    .child(note(format!("新增关注 {}　分组 {}　组合 {}　布局 {}　重复 {}　冲突 {}　仅保留 {}　跳过 {}",r.added,r.groups,r.sets,r.layouts,r.repeated,r.conflicts,r.unavailable,r.skipped)))
                    .child(note("已关注主播保留本机分组和顺序。差异按「本机 → 文件」列出，打开对应开关才会替换。".into()));
                if r.unresolved > 0 {
                    body = body.child(note(format!(
                        "有 {} 个 B 站房间号未核实，本次会跳过。可返回重试。",
                        r.unresolved
                    )));
                }
                if r.skipped > r.unresolved {
                    body=body.child(note("已跳过无法映射的分组、画质或未关注房间的计次。桌面快捷键、录制和账号设置不会导入。".into()));
                }
                let pages = r.rows.len().div_ceil(PAGE);
                let mut buttons = line()
                    .child(button("返回", T::Back, false))
                    .child(button("取消", T::Cancel, false))
                    .child(div().flex_1())
                    .child(button("确认导入", T::Apply, true));
                if pages > 1 {
                    if s.page > 0 {
                        buttons = buttons.child(button("上一页", T::Page(s.page - 1), false));
                    }
                    buttons =
                        buttons.child(label(format!("{}/{}", s.page + 1, pages), 14., t.muted));
                    if s.page + 1 < pages {
                        buttons = buttons.child(button("下一页", T::Page(s.page + 1), false));
                    }
                }
                body = body.child(buttons);
                for row in r.rows.iter().skip(s.page * PAGE).take(PAGE) {
                    body = body.child(
                        div()
                            .flex()
                            .flex_col()
                            .py(px(8.))
                            .gap(px(5.))
                            .w_full()
                            .child(clipped(row.title.clone(), 16., t.text))
                            .child(clipped(row.detail.clone(), 14., t.muted)),
                    );
                    for field in &row.fields {
                        let name = |v: &str| {
                            if v.is_empty() {
                                "无".to_string()
                            } else {
                                v.to_owned()
                            }
                        };
                        body = body.child(choice(
                            format!(
                                "{}　{} → {}",
                                field.label,
                                name(&field.current),
                                name(&field.incoming)
                            ),
                            T::Field(field.key.0, field.key.1),
                            s.choices.chosen.contains(&field.key),
                        ));
                    }
                }
            }
        }
        body
    }
}
