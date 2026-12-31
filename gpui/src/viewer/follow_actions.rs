use super::*;
use crate::{
    catalog::{self, Group, Room},
    following::{FollowAction as F, Input, Panel, Request, BILI},
    placement::{canonical, Target},
};
use serde_json::{json, Value};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Photos {
    store: VecDeque<(String, bool, Option<Arc<RenderImage>>)>,
    loading: Vec<(usize, String, bool)>,
    next: usize,
}
impl Photos {
    pub(super) fn get(&mut self, url: &str, avatar: bool) -> Option<Arc<RenderImage>> {
        if url.is_empty() {
            return None;
        }
        if let Some(i) = self
            .store
            .iter()
            .position(|(u, a, _)| u == url && *a == avatar)
        {
            let item = self.store.remove(i)?;
            let v = item.2.clone();
            self.store.push_back(item);
            return v;
        }
        if self.loading.len() < 16
            && !self
                .loading
                .iter()
                .any(|(_, u, a)| u == url && *a == avatar)
        {
            self.next = self.next % 100_000_000 + 1;
            // Leave a separate range for editor and chat input replies.
            let token = 2_001_000_000 + self.next;
            self.loading.push((token, url.to_string(), avatar));
            crate::video_bridge::command(
                &json!({"token":token,"url":url,"avatar":avatar}).to_string(),
            );
        }
        None
    }
    fn receive(&mut self, token: usize, data: &str, cx: &mut Context<Viewer>) {
        let Some(i) = self.loading.iter().position(|(n, _, _)| *n == token) else {
            return;
        };
        let (_, url, avatar) = self.loading.swap_remove(i);
        let value: Value = serde_json::from_str(data).unwrap_or_default();
        let (w, h) = if avatar { (120, 120) } else { (480, 270) };
        let photo = value["path"].as_str().and_then(|path| {
            let path = std::path::Path::new(path);
            if path.parent()?.file_name()? != "bili-thumbnails"
                || path.extension()? != "bgra"
                || path.metadata().ok()?.len() != (w * h * 4) as u64
            {
                return None;
            }
            let buf = image::RgbaImage::from_raw(w, h, std::fs::read(path).ok()?)?;
            Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])))
        });
        if self.store.len() >= 64 {
            if let Some((_, _, Some(image))) = self.store.pop_front() {
                cx.drop_image(image, None)
            }
        }
        self.store.push_back((url, avatar, photo));
    }
}

impl Viewer {
    pub(super) fn room_name(&self, p: &Preview) -> String {
        match p.live {
            None => p.title().to_string(),
            Some(id) => self
                .follows
                .lookup(id)
                .or_else(|| self.follows.data.history.get(canonical(id)))
                .map(|r| r.name.clone())
                .unwrap_or_else(|| format!("B 站 · {id}")),
        }
    }
    pub(super) fn save_follows(&mut self) {
        self.follows.save(self.data_dir.as_deref())
    }
    pub(super) fn watch_started(&mut self, id: usize) {
        let id = canonical(id);
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if self.follows.first_frame(id, time) {
            if self.follows.lookup(id).is_none() {
                let token = self.follows.request(Request::History(id));
                crate::video_bridge::command(&json!({"room":id,"token":token}).to_string());
            }
            self.save_follows();
            if self.follow_press.is_none() {
                self.refresh_order()
            }
        }
    }
    fn show_follow(&mut self, panel: Panel) {
        self.follows.panel = Some(panel);
        self.wall.overlay = Some(Overlay::Follow)
    }
    fn close_follow(&mut self) {
        self.wall.overlay = None;
        self.follows.cancel_input()
    }
    fn fail_follow(&mut self, message: &str) {
        self.follows.message = message.into();
        self.show_follow(Panel::Error);
    }
    fn resolve(&mut self, id: usize, direct: bool) {
        self.follows.direct = direct;
        let token = self.follows.request(Request::Lookup(id, direct));
        self.show_follow(Panel::Loading);
        crate::video_bridge::command(&json!({"room":id,"token":token}).to_string());
    }
    // Unclaimed GPUI touches turn into taps on release. Keep row identities
    // stable through tap/long-press recognition without blocking status updates.
    pub(super) fn hold_follow_order(&mut self, cx: &mut Context<Self>) {
        self.follows.hold_picker(&self.wall);
        self.follow_press = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(GestureTuning::default().long_press_duration + Duration::from_millis(100))
                .await;
            let _ = this.update(cx, |v, cx| {
                v.follow_press = None;
                v.follows.release_picker();
                if v.follows.pending() == 0 {
                    v.refresh_order();
                }
                cx.notify();
            });
        }));
    }
    pub(super) fn refresh_follows(&mut self) {
        self.follows.queue_refresh();
        self.photos
            .borrow_mut()
            .store
            .retain(|(_, _, p)| p.is_some());
        self.refresh_next()
    }
    pub(super) fn refresh_next(&mut self) {
        if let Some((token, ids)) = self.follows.next_refresh() {
            crate::video_bridge::command("local-hour");
            crate::video_bridge::command(&json!({"rooms":ids,"token":token}).to_string())
        }
    }
    pub(super) fn check_target(&mut self) {
        if !self.follows.target_valid(&self.wall) {
            self.follows.cancel_target();
            self.fail_follow("原位置或开播状态已变化，请重新选择")
        }
    }
    fn prompt_follow(&mut self, input: Input) {
        let (title, hint, value, submit, limit) = match input {
            Input::Search => (
                "搜索关注",
                "昵称、备注、标题、房号或拼音",
                self.follows.query.clone(),
                "搜索",
                80,
            ),
            Input::PickerSearch => (
                "搜索主播",
                "昵称、备注、标题、房号或拼音",
                self.follows.picker_query.clone(),
                "搜索",
                80,
            ),
            Input::Room | Input::Direct => (
                "B 站直播间",
                "输入房间号或直播间链接",
                String::new(),
                "解析",
                512,
            ),
            Input::Folder => ("新建分组", "输入分组名称", String::new(), "创建", 20),
            Input::Note(i) => (
                "主播备注",
                "留空可删除备注",
                self.follows.data.entries[i].note.clone(),
                "保存",
                80,
            ),
        };
        let token = self.follows.request(Request::Text(input));
        crate::video_bridge::command(&json!({"token":token,"title":title,"hint":hint,"value":value,"submit":submit,"limit":limit}).to_string())
    }
    fn text_follow(&mut self, input: Input, value: &str) {
        match input {
            Input::Room | Input::Direct => {
                self.follows.direct = input == Input::Direct;
                if let Some(id) = catalog::parse_room(value) {
                    self.resolve(id, self.follows.direct)
                } else {
                    self.follows.message =
                        "请输入 B 站房间号或 live.bilibili.com 直播间链接".into();
                    self.show_follow(Panel::RetryRoom)
                }
                return;
            }
            Input::Search => {
                self.follows.query = value.into();
                self.refilter()
            }
            Input::PickerSearch => {
                self.follows.release_picker();
                self.follows.picker_query = value.into()
            }
            Input::Note(i) => {
                self.follows.data.set_note(i, value);
                self.follows.filter()
            }
            Input::Folder => {
                let Some(group) = self.follows.data.add_group(value) else {
                    self.fail_follow("分组名不能为空或与已有分组重名");
                    return;
                };
                if self.follows.panel == Some(Panel::Candidate) {
                    self.follows.folder = group
                } else if self.follows.panel != Some(Panel::Move) {
                    self.follows.data.group = Group::Folder(group);
                    self.refilter();
                    self.close_follow()
                }
            }
        }
        self.save_follows()
    }
    pub(super) fn follow_event(&mut self, token: usize, data: &str, cx: &mut Context<Self>) {
        if token > 2_000_000_000 {
            self.photos.borrow_mut().receive(token, data, cx);
            return;
        }
        let Some(request) = self.follows.requests.remove(&token) else {
            return;
        };
        if let Request::Text(input) = request {
            if let Some(text) = data.strip_prefix("text:") {
                self.text_follow(input, text)
            }
            return;
        }
        let denied = data == r#"{"error":"denied"}"#;
        match request {
            Request::Refresh(ids) => {
                let mut rooms =
                    serde_json::from_str::<std::collections::HashMap<usize, Room>>(data)
                        .unwrap_or_default();
                for id in ids {
                    let room = rooms
                        .remove(&id)
                        .filter(|r| r.platform == BILI && r.id == id);
                    let live = room.as_ref().is_some_and(|r| r.live == Some(true));
                    if room.is_some_and(|r| self.follows.data.refresh(r)) {
                        self.follows.failed.remove(&id);
                        let c = &self.follows.data;
                        if let Some(i) = c.index(BILI, id) {
                            self.monitor
                                .record(&c.entries[i], c.settings, self.follows.foreground);
                        }
                        if live && self.follows.original(&self.wall) == Some(id) {
                            self.follows.cancel_target();
                            self.fail_follow("原主播已开播，已保留该画面")
                        }
                    } else if self.follows.lookup(id).is_some() {
                        self.follows.failed.insert(id);
                        if denied {
                            self.follows.message = "暂时无法访问平台，请检查网络或稍后重试".into()
                        }
                    }
                }
                self.schedule_notice(cx);
                self.refresh_next();
                if self.follows.pending() == 0 {
                    self.monitor.completed(
                        self.follows
                            .data
                            .entries
                            .iter()
                            .filter(|e| e.room.platform == BILI)
                            .all(|e| self.follows.failed.contains(&e.room.id)),
                    );
                    // Publish a new order once for the whole pass, never per network reply.
                    if self.follow_press.is_none() {
                        self.refresh_order();
                    }
                    self.save_follows()
                }
            }
            Request::History(id) => {
                if let Ok(r) = serde_json::from_str::<Room>(data) {
                    if r.id == id && self.follows.data.history.update(r) {
                        self.save_follows()
                    }
                }
            }
            Request::Lookup(requested, direct) => {
                let room = serde_json::from_str::<Room>(data)
                    .ok()
                    .filter(|r| r.id > 0 && r.platform == BILI);
                if self.follows.panel != Some(Panel::Loading) {
                    return;
                }
                let Some(room) = room.filter(|r| r.id == requested || r.alias == requested) else {
                    self.follows.message = if denied {
                        "网络访问被拒绝，请检查系统权限后重试"
                    } else {
                        "无法获取房间资料，请检查房号和网络后重试"
                    }
                    .into();
                    self.show_follow(Panel::RetryRoom);
                    return;
                };
                if let Some(index) = self.follows.data.index(BILI, room.id) {
                    if !self.follows.data.refresh(room.clone()) {
                        self.fail_follow("房间归属或资料已变化，请刷新后重试");
                        return;
                    }
                    self.follows.failed.remove(&room.id);
                    self.save_follows();
                    if !direct {
                        self.close_follow();
                        self.follows.filter();
                        self.follows.locate(index);
                        self.follows.message = "已在关注中，已定位到原记录".into();
                        self.show_follow(Panel::Details(index));
                        return;
                    }
                }
                if direct {
                    if let Some(slot) = self.wall.room_slot(room.id) {
                        self.show_follow(Panel::Locate(slot));
                        return;
                    }
                }
                self.follows.candidate = Some(room);
                self.show_follow(Panel::Candidate)
            }
            Request::VerifyImport(ids) => self.import_ids(token, ids, data),
            Request::Text(_) => unreachable!(),
        }
    }

    fn placed(&mut self, result: Result<(), &'static str>) {
        match result {
            Ok(()) => {
                self.follows.clear();
                self.follows.cancel_target();
                self.follows.message.clear()
            }
            Err(e) => {
                self.follows.cancel_target();
                self.fail_follow(e)
            }
        }
    }
    fn place_here(&mut self, target: Target, id: usize) {
        let previous = self.wall.generation;
        let result = self.wall.place_live(target, id);
        if result.is_ok() {
            self.follows.data.apply_defaults(&mut self.wall, previous)
        }
        self.placed(result)
    }
    fn choose_room(&mut self, i: usize) {
        if i >= self.follows.data.entries.len() {
            return;
        }
        if self.follows.multi {
            self.follows.toggle(i);
            return;
        }
        let r = &self.follows.data.entries[i].room;
        if r.platform != BILI {
            self.fail_follow("此平台尚未接入移动端");
            return;
        }
        if let Some(slot) = self.wall.room_slot(r.id) {
            self.show_follow(Panel::Locate(slot));
            return;
        }
        if let Some(target) = self.follows.target {
            self.place_here(target, r.id)
        } else {
            self.follows.candidate = Some(r.clone());
            self.show_follow(Panel::Place)
        }
    }
    fn confirm_follow(&mut self) {
        match self.follows.panel {
            Some(Panel::Candidate) => {
                let Some(r) = self.follows.candidate.take() else {
                    return;
                };
                if self.follows.direct {
                    if let Some(target) = self.follows.target {
                        self.place_here(target, r.id)
                    } else {
                        self.fail_follow("目标已变化，请重新选择")
                    }
                } else if let Some((i, added)) = self.follows.data.add(r, self.follows.folder) {
                    self.close_follow();
                    self.follows.filter();
                    self.follows.locate(i);
                    self.follows.message = if added {
                        "已添加到本地关注"
                    } else {
                        "已在关注中"
                    }
                    .into();
                    self.save_follows();
                }
            }
            Some(Panel::Replace(target)) => {
                if let Some(r) = self.follows.candidate.take() {
                    self.place_here(target, r.id)
                }
            }
            Some(Panel::Batch) => {
                if let Some(plan) = self.follows.plan.take() {
                    let previous = self.wall.generation;
                    let result = self.wall.commit_plan(&plan);
                    if result.is_ok() {
                        self.follows.data.apply_defaults(&mut self.wall, previous)
                    }
                    self.placed(result)
                }
            }
            _ => (),
        }
    }

    pub(super) fn follow_action(&mut self, action: F) {
        if !matches!(action, F::Retry | F::Dismiss) {
            self.follows.message.clear()
        }
        let mut filter = false;
        let mut save = false;
        match action {
            F::Recent(id) => {
                self.follows.cancel_target();
                self.follows.clear();
                if let Some(i) = self.follows.data.index(BILI, id) {
                    self.choose_room(i);
                } else if let Some(slot) = self.wall.room_slot(id) {
                    self.show_follow(Panel::Locate(slot));
                } else if let Some(room) = self.follows.data.history.get(id).cloned() {
                    self.follows.candidate = Some(room);
                    self.show_follow(Panel::Place)
                }
            }
            F::PauseHistory => {
                self.follows.data.history.paused = !self.follows.data.history.paused;
                save = true
            }
            F::ClearHistory => {
                self.follows.data.clear_history();
                self.follows
                    .requests
                    .retain(|_, r| !matches!(r, Request::History(_)));
                self.close_follow();
                filter = true
            }
            F::Add if self.follows.unreadable => {
                self.fail_follow("无法读取本地关注，已保留原文件，请先重试")
            }
            F::Add => {
                self.follows.folder = match self.follows.data.group {
                    Group::Folder(i) => i,
                    _ => 0,
                };
                self.prompt_follow(Input::Room)
            }
            F::Prompt(input) => self.prompt_follow(input),
            F::Refresh => self.refresh_follows(),
            F::Retry => {
                if self.follows.unreadable {
                    self.follows = crate::following::Following::new(self.data_dir.as_deref())
                } else if self.follows.unsaved {
                    self.follows.message.clear();
                    self.save_follows()
                } else if self.follows.panel == Some(Panel::RetryRoom) {
                    let direct = self.follows.direct;
                    self.close_follow();
                    if direct {
                        self.show_follow(Panel::Picker);
                        self.prompt_follow(Input::Direct)
                    } else {
                        self.prompt_follow(Input::Room)
                    }
                } else {
                    self.follows.message.clear();
                    self.refresh_follows()
                }
            }
            F::Reset => {
                self.follows.reset();
                filter = true
            }
            F::Group(g) => {
                if self.wall.page == Page::Mine {
                    self.follows.reset();
                    self.wall.page = Page::Follows;
                    self.wall.all_follows = true;
                }
                self.follows.data.group = g;
                filter = true;
                self.close_follow()
            }
            F::Status(s) => {
                self.follows.data.status = s;
                filter = true
            }
            F::Sort(s) => {
                self.follows.data.sort = s;
                filter = true
            }
            F::Platform(bili) => {
                self.follows.data.platform = if bili {
                    BILI.to_string()
                } else {
                    String::new()
                };
                filter = true
            }
            F::View(v) => {
                self.remember_anchor();
                self.follows.data.view = v;
                save = true
            }
            F::Columns(delta) => {
                self.remember_anchor();
                let n = self.follows.data.columns as i32;
                self.follows.data.columns = (n + delta).clamp(0, 8) as usize;
                save = true
            }
            F::Details => {
                self.follows.data.details = !self.follows.data.details;
                save = true
            }
            F::Special(i) => {
                let e = &mut self.follows.data.entries[i];
                e.special = !e.special;
                self.follows.filter();
                save = true
            }
            F::Pin(i) => {
                let e = &mut self.follows.data.entries[i];
                e.pinned = !e.pinned;
                self.follows.filter();
                save = true
            }
            F::Folder(group) => {
                if self.follows.panel == Some(Panel::Candidate) {
                    self.follows.folder = group
                } else {
                    self.follows.data.move_to(&self.follows.selected, group);
                    self.follows.clear();
                    self.close_follow();
                    self.follows.filter();
                    save = true
                }
            }
            F::Open(p) => self.show_follow(p),
            F::Manage => {
                self.follows.multi = true;
                self.wall.all_follows = true
            }
            F::Hold(i) => {
                self.follows.multi = true;
                self.wall.all_follows = true;
                self.follows.toggle(i)
            }
            F::Clear => self.follows.clear(),
            F::Pick(i) => self.choose_room(i),
            F::InPlace(slot) => {
                if let Some(target) = self.wall.in_place(slot) {
                    self.follows.clear();
                    self.follows.target = Some(target);
                    self.follows.picker_query.clear();
                    self.show_follow(Panel::Picker);
                    self.refresh_follows()
                }
            }
            F::PickerLive => {
                self.follows.release_picker();
                self.follows.data.picker_live = !self.follows.data.picker_live;
                save = true
            }
            F::Full => {
                self.close_follow();
                self.wall.page = Page::Follows;
                self.wall.all_follows = true;
            }
            F::CancelTarget => {
                self.follows.cancel_target();
                self.wall.overlay = None;
                self.wall.page = Page::Wall
            }
            F::Place(slot) => {
                if let Some(Panel::Assign(pos)) = self.follows.panel {
                    if let Some(plan) = self.follows.plan.as_mut() {
                        match plan.assign(&self.wall, pos, slot) {
                            Ok(()) => self.show_follow(Panel::Batch),
                            Err(e) => self.follows.message = e.into(),
                        }
                    }
                    return;
                }
                if let (Some(t), Some(r)) =
                    (self.wall.target(slot), self.follows.candidate.as_ref())
                {
                    if self.wall.slots[slot].is_some() {
                        self.show_follow(Panel::Replace(t))
                    } else {
                        self.place_here(t, r.id)
                    }
                }
            }
            F::Find(slot) => {
                self.follows.clear();
                self.wall.page = Page::Wall;
                self.wall.selected = Some(slot);
                self.wall.fullscreen = false;
                self.wall.overlay = None;
                self.follows.cancel_target()
            }
            F::Confirm => self.confirm_follow(),
            F::Preview => {
                self.follows.plan(&self.wall);
                self.show_follow(Panel::Batch)
            }
            F::Omit(n) => {
                if n >= self.follows.selected.len() {
                    return;
                }
                self.follows.selected.remove(n);
                if self.follows.selected.is_empty() {
                    self.close_follow()
                } else {
                    self.follows.plan(&self.wall)
                }
            }
            F::Layout => {
                self.close_follow();
                self.wall.act(Action::Layouts)
            }
            F::MoveOne(i) | F::RemoveOne(i) => {
                self.follows.selected = vec![i];
                self.show_follow(if action == F::MoveOne(i) {
                    Panel::Move
                } else {
                    Panel::Remove
                })
            }
            F::CommitRemove => {
                for &i in &self.follows.selected {
                    if let Some(e) = self.follows.data.entries.get(i) {
                        self.monitor.forget(e.room.id)
                    }
                }
                self.follows.data.remove(&self.follows.selected);
                self.follows
                    .queued
                    .retain(|id| self.follows.data.index(BILI, *id).is_some());
                self.follows
                    .failed
                    .retain(|id| self.follows.data.index(BILI, *id).is_some());
                self.close_follow();
                self.follows.clear();
                self.follows.filter();
                save = true
            }
            F::CommitDelete(i) => {
                self.follows.data.delete_group(i);
                self.monitor.scope = 0;
                self.monitor.page = 0;
                self.follows.filter();
                self.close_follow();
                save = true
            }
            F::Dismiss => {
                if matches!(self.follows.panel, Some(Panel::Assign(_))) {
                    self.follows.message.clear();
                    self.show_follow(Panel::Batch);
                    return;
                }
                if !self.follows.multi {
                    self.follows.selected.clear()
                }
                let inline = self.wall.page == Page::Wall && self.follows.target.is_some();
                let picker = self.follows.panel == Some(Panel::Picker);
                self.close_follow();
                if inline && !picker {
                    self.show_follow(Panel::Picker)
                } else if picker {
                    self.follows.cancel_target()
                }
            }
        }
        if filter {
            self.refilter();
            save = true
        }
        if save {
            self.save_follows()
        }
    }
    pub(super) fn route_follow(&mut self, action: Action) -> bool {
        match action {
            Action::Follow(f) => self.follow_action(f),
            Action::Place(slot) if self.wall.overlay == Some(Overlay::Follow) => {
                self.follow_action(F::Place(slot))
            }
            Action::Select(i) if self.wall.slots[i].is_none() => self.follow_action(F::InPlace(i)),
            Action::Dismiss | Action::Back if self.wall.overlay == Some(Overlay::Follow) => {
                self.follow_action(F::Dismiss)
            }
            Action::Back
                if self.wall.overlay.is_none()
                    && self.wall.page == Page::Follows
                    && self.follows.multi =>
            {
                self.follow_action(F::Clear)
            }
            Action::Back if self.wall.overlay.is_none() && self.follows.target.is_some() => {
                self.follow_action(F::CancelTarget)
            }
            #[cfg(feature = "developer-tools")]
            Action::Trial(_) => return self.route_follow(Action::Page(Page::Wall)),
            Action::Page(_) => {
                self.follows.cancel_target();
                self.follows.clear();
                self.follows.message.clear();
                self.follows.filter();
                return false;
            }
            _ => return false,
        }
        true
    }
}
