use super::follows::clipped;
use super::*;
use crate::{
    catalog,
    combinations::{valid_name, Combination, Edit as C, Library, FIELDS},
    following::BILI,
};

mod layout;

pub(super) const INPUT: usize = 2_000_000_002;

impl Viewer {
    pub(super) fn leave_layout_combos(&mut self) {
        #[cfg(target_os = "windows")]
        self.stop_combo_name();
        self.combos = crate::combinations::Editor {
            active: self.combos.active,
            ..Default::default()
        };
    }

    pub(super) fn combo_input(&mut self, data: &str) {
        if self.wall.overlay != Some(Overlay::Combinations) {
            return;
        }
        if self.combos.from_layouts && self.combos.pending == Some(C::ChangeName) {
            if let Some(name) = data.strip_prefix("search:") {
                self.combos.set_name(name);
                return;
            }
        }
        let Some(edit) = self.combos.pending.take() else {
            return;
        };
        let Some(name) = data.strip_prefix("text:").map(str::trim) else {
            return;
        };
        if !valid_name(name) {
            self.combos.error = Some("名称需要 1 至 24 个字符");
            return;
        }
        if edit == C::ChangeName {
            self.combos.set_name(name);
        } else if let C::Rename(id) | C::Duplicate(id) = edit {
            let Some(mut item) = self.follows.data.sets.find(id).cloned() else {
                return;
            };
            if matches!(edit, C::Duplicate(_)) {
                item.id = 0
            }
            item.name = name.into();
            let mut updated = self.follows.data.sets.clone();
            let result = updated
                .save(item)
                .and_then(|key| self.store_sets(updated).map(|_| key));
            match result {
                Ok(key) => {
                    self.combos.mode = Some(C::Inspect(key));
                    self.combos.error = None
                }
                Err(e) => self.combos.error = Some(e),
            }
        }
    }

    fn store_sets(&mut self, lib: Library) -> Result<(), &'static str> {
        if self.follows.unreadable {
            return Err("本地文件不可读，请先在关注页面重试");
        }
        let dir = self.data_dir.as_deref().ok_or("缺少保存目录")?;
        let old = std::mem::replace(&mut self.follows.data.sets, lib);
        if catalog::save(dir, &self.follows.data).is_err() {
            self.follows.data.sets = old;
            return Err("组合保存失败，原数据已保留。请检查剩余空间");
        }
        self.follows.unsaved = false;
        Ok(())
    }
    pub(super) fn edit_combo(&mut self, edit: C, cx: &mut Context<Self>) {
        self.cancel_gesture();
        if self.wall.overlay != Some(Overlay::Combinations) {
            self.leave_layout_combos();
            self.combos.from_layouts = self.wall.overlay == Some(Overlay::Layouts);
        }
        self.combos.error = None;
        self.wall.overlay = Some(Overlay::Combinations);
        if let Err(message) = self.change_combo(edit) {
            self.combos.error = Some(message)
        }
        self.wake(cx);
        cx.notify();
    }
    fn change_combo(&mut self, edit: C) -> Result<(), &'static str> {
        let lib = &self.follows.data.sets;
        let missing = "未找到该组合，请重新选择";
        if !matches!(edit, C::Save | C::Options | C::Toggle(_)) {
            self.combos.overwrite = None;
        }
        match edit {
            C::Cancel if self.combos.from_layouts => {
                let browsing = self.combos.mode == Some(C::Browse);
                self.leave_layout_combos();
                if browsing {
                    self.wall.overlay = None;
                } else {
                    self.combos.from_layouts = true;
                    self.combos.mode = Some(C::Browse);
                }
            }
            C::Cancel => {
                self.combos.pending = None;
                self.combos.mode = match self.combos.mode {
                    Some(C::Delete(id) | C::Update(id)) => Some(C::Inspect(id)),
                    _ => {
                        self.wall.overlay = None;
                        None
                    }
                };
            }
            C::Inspect(id) if self.combos.from_layouts => {
                let set = lib.find(id).ok_or(missing)?;
                self.combos.mode = Some(edit);
                if set.removed(&self.wall).next().is_none() {
                    return self.change_combo(C::Apply(id));
                }
            }
            C::Browse | C::Inspect(_) | C::Delete(_) => self.combos.mode = Some(edit),
            C::ChangeName if self.combos.from_layouts => {
                #[cfg(target_os = "windows")]
                self.start_combo_name();
                #[cfg(target_os = "android")]
                {
                    self.combos.pending = Some(C::ChangeName);
                    crate::video_bridge::command(&serde_json::json!({
                        "token":INPUT,"title":"组合名称","value":self.combos.name,"limit":24,
                        "searchBounds":self.combos.name_bounds.get(),"light":self.wall.profile.prefs.light,
                        "done":true
                    }).to_string());
                }
            }
            C::Options => self.combos.expanded ^= true,
            C::Rename(id) if self.combos.from_layouts => {
                self.combos.set_name(&lib.find(id).ok_or(missing)?.name);
                self.combos.mode = Some(edit);
                #[cfg(target_os = "windows")]
                self.start_combo_name();
            }
            C::New | C::Update(_) => {
                self.combos.expanded = false;
                if let C::Update(id) = edit {
                    let s = lib.find(id).ok_or(missing)?;
                    self.combos.name = s.name.clone();
                    self.combos.fields = s.fields;
                } else {
                    self.combos.fields = [
                        true,
                        true,
                        true,
                        true,
                        true,
                        true,
                        false,
                        self.wall.layouts.pair(self.wall.preset).is_some(),
                    ];
                    self.combos.name = format!("组合 {}", lib.entries.len() + 1);
                }
                self.combos.mode = Some(edit);
                #[cfg(target_os = "windows")]
                if self.combos.from_layouts && edit == C::New {
                    self.start_combo_name();
                }
            }
            C::ChangeName | C::Rename(_) | C::Duplicate(_) => {
                let mut name = self.combos.name.clone();
                if let C::Rename(id) | C::Duplicate(id) = edit {
                    name = lib.find(id).ok_or(missing)?.name.clone();
                    if matches!(edit, C::Duplicate(_)) {
                        name = format!("{} 副本", name.chars().take(20).collect::<String>())
                    }
                }
                self.combos.pending = Some(edit);
                crate::video_bridge::command(&serde_json::json!({"token":INPUT,"title":"组合名称","hint":"输入名称","value":name,"limit":24}).to_string());
            }
            C::Toggle(i) => self.combos.fields[i] ^= true,
            C::Save => {
                let item = self.combos.save_item(lib, &self.wall)?;
                let mut updated = lib.clone();
                let key = updated.save(item)?;
                self.store_sets(updated)?;
                if !matches!(self.combos.mode, Some(C::Rename(_))) {
                    self.combos.active = Some(key);
                }
                if self.combos.from_layouts {
                    self.leave_layout_combos();
                    self.combos.from_layouts = true;
                    self.combos.mode = Some(C::Browse);
                } else {
                    self.combos.mode = Some(C::Inspect(key));
                }
            }
            C::ConfirmDelete(id) => {
                if self.combos.mode != Some(C::Delete(id)) {
                    return Err(missing);
                }
                let mut updated = lib.clone();
                updated.entries.retain(|s| s.id != id);
                self.store_sets(updated)?;
                if self.combos.active == Some(id) {
                    self.combos.active = None;
                }
                if self.combos.from_layouts {
                    self.combos.mode = Some(C::Browse)
                } else {
                    self.wall.overlay = None
                }
            }
            C::Apply(id) => {
                if self.combos.mode != Some(C::Inspect(id)) {
                    return Err(missing);
                }
                let s = lib.find(id).ok_or(missing)?;
                let next = s.prepare(&self.wall, &self.follows.data)?;
                let data = next.encode().map_err(|_| "无法生成直播墙")?;
                snapshot::save(self.data_dir.as_deref().ok_or("缺少保存目录")?, &data)
                    .map_err(|_| "存储空间不足，未切换直播墙")?;
                self.saved.replace(data);
                self.wall = next;
                for id in self.wall.slots.iter().flatten().filter_map(|p| p.live) {
                    self.follows.watching.select(&self.follows.data, id);
                }
                self.follows.clear();
                self.follows.cancel_target();
                self.combos.active = Some(id);
                self.leave_layout_combos();
                self.warning.set(None);
            }
        }
        Ok(())
    }

    fn combo_thumbnail(&self, set: &Combination, w: f32, h: f32, detail: bool, t: Theme) -> Div {
        let mut grid = div().w(px(w)).h(px(h)).relative().flex_shrink_0();
        let layout = self.combos.from_layouts && self.wall.overlay == Some(Overlay::Combinations);
        for (i, r) in set.grid.cells_in(w, h).into_iter().enumerate() {
            let s = set.slots[i].as_ref();
            let width = (w * r.w - 3.).max(1.);
            let mut tile = at(w * r.x + 1.5, h * r.y + 1.5, width, (h * r.h - 3.).max(1.))
                .overflow_hidden()
                .rounded(px(if detail { 7. } else { 3. }))
                .border_1()
                .border_color(rgb(t.line))
                .bg(rgb(if s.is_some() { t.selected } else { t.rail }))
                .flex()
                .items_center()
                .justify_center();
            if detail {
                let name = if let Some(s) = s {
                    if s.platform != BILI {
                        "平台不可用".into()
                    } else if let Some(r) = self
                        .follows
                        .lookup(s.id)
                        .or_else(|| self.follows.data.history.get(s.id))
                    {
                        if !layout {
                            if let Some(image) = self.photos.borrow_mut().get(&r.cover, false) {
                                tile = tile.child(
                                    img(image)
                                        .absolute()
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                );
                            }
                        }
                        r.name.clone()
                    } else {
                        format!("B 站 · {}", s.id)
                    }
                } else {
                    "空位".into()
                };
                let text = if layout {
                    clipped(name, 12., if s.is_some() { t.text } else { t.muted })
                } else {
                    clipped(name, 13., WHITE)
                        .bg(rgba(0x151820bc))
                        .rounded(px(6.))
                        .px(px(8.))
                        .py(px(4.))
                };
                tile = tile.child(text.max_w(px((width - 4.).max(1.))));
            } else if s.is_some() {
                tile = tile.bg(rgb(t.accent));
            }
            grid = grid.child(tile);
        }
        grid
    }
    pub(super) fn combo_card(
        &self,
        set: &Combination,
        w: f32,
        t: Theme,
        cx: &Context<Self>,
    ) -> Div {
        let count = set.slots.iter().flatten().count();
        tap(
            t.row()
                .w(px(w))
                .h(px(88.))
                .rounded(px(12.))
                .child(self.combo_thumbnail(set, 84., 54., false, t))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(6.))
                        .child(
                            clipped(set.name.clone(), 16., t.text)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(clipped(
                            format!("{} · {count} 路", set.grid.name),
                            13.,
                            t.muted,
                        )),
                )
                .child(icon("right", 14., t.muted)),
            Action::Combination(C::Inspect(set.id)),
            cx,
        )
    }
    pub(super) fn combo_list(&self, w: f32, t: Theme, cx: &Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap(px(10.)).w_full().child(tap(
            t.row()
                .rounded(px(10.))
                .child(icon("layout", 20., t.accent))
                .child(label("将当前直播墙保存为组合", 15., t.accent))
                .child(div().flex_1())
                .child(icon("right", 16., t.muted)),
            Action::Combination(C::New),
            cx,
        ));
        if self.follows.data.sets.entries.is_empty() {
            list = list.child(
                div()
                    .p(px(18.))
                    .text_size(px(15.))
                    .text_color(rgb(t.muted))
                    .child("还没有组合。先在直播墙放好房间，再保存布局和选中的播放设置。"),
            );
        }
        for set in &self.follows.data.sets.entries {
            list = list.child(self.combo_card(set, w, t, cx))
        }
        list
    }

    fn combo_options(&self, w: f32, t: Theme, cx: &Context<Self>) -> Div {
        let mut body = div().flex().flex_col().gap(px(10.));
        for row in 0..4 {
            let mut pair = div().flex().gap(px(10.));
            for i in row * 2..row * 2 + 2 {
                if i == 7 && self.wall.layouts.pair(self.wall.preset).is_none() {
                    continue;
                }
                pair = pair.child(tap(
                    t.row()
                        .when(w < 400., |r| r.px(px(8.)).gap(px(4.)))
                        .w(px((w - 10.) / 2.))
                        .rounded(px(10.))
                        .child(label(FIELDS[i], 15., t.text))
                        .child(div().flex_1())
                        .child(toggle(self.combos.fields[i], false, t)),
                    Action::Combination(C::Toggle(i)),
                    cx,
                ));
            }
            body = body.child(pair);
        }
        body
    }

    pub(super) fn combo_dialog(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let edit = &self.combos;
        let lib = &self.follows.data.sets;
        let w = (width - 84.).min(648.);
        let button = |title: &str, action: C, active: bool| {
            tap(
                label(
                    title.to_owned(),
                    14.,
                    if active { t.accent } else { t.text },
                )
                .h(px(46.))
                .px(px(15.))
                .rounded(px(10.))
                .bg(rgb(if active { t.selected } else { t.card })),
                Action::Combination(action),
                cx,
            )
        };
        let note = |text: String| {
            div()
                .text_size(px(14.))
                .text_color(rgb(t.muted))
                .p(px(8.))
                .child(text)
        };
        let mut body = div().flex().flex_col().w(px(w)).gap(px(10.));
        let mut footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.))
            .w_full();
        let title;
        match edit.mode.unwrap_or(C::Browse) {
            C::Inspect(id) => {
                let Some(set) = lib.find(id) else {
                    return self.combo_list(w, t, cx);
                };
                title = set.name.clone();
                body = body.child(self.combo_thumbnail(set, w, (w * 9. / 16.).min(286.), true, t));
                let fields = FIELDS
                    .iter()
                    .zip(set.fields)
                    .filter_map(|(name, on)| on.then_some(*name))
                    .collect::<Vec<_>>()
                    .join("、");
                body = body.child(note(format!(
                    "{}　·　{} 个房间　·　{}",
                    set.grid.name,
                    set.slots.iter().flatten().count(),
                    if fields.is_empty() {
                        "只保存房间与布局"
                    } else {
                        &fields
                    }
                )));
                let removed = set
                    .removed(&self.wall)
                    .map(|p| self.room_name(p))
                    .collect::<Vec<_>>();
                if !removed.is_empty() {
                    body = body.child(note(format!("应用后将移出　{}", removed.join("、"))))
                }
                let unavailable = set
                    .slots
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| {
                        s.as_ref()
                            .filter(|r| r.platform != BILI)
                            .map(|s| format!("第 {} 格 · {}", i + 1, s.platform))
                    })
                    .collect::<Vec<_>>();
                if !unavailable.is_empty() {
                    body = body.child(note(format!(
                        "平台暂不可用，保留位置　{}",
                        unavailable.join("、")
                    )))
                }
                if let Ok(next) = set.prepare(&self.wall, &self.follows.data) {
                    let audible = (0..next.capacity())
                        .filter(|&i| next.audible(i))
                        .map(|i| (i + 1).to_string())
                        .collect::<Vec<_>>();
                    body = body.child(note(if audible.is_empty() {
                        "应用后所有格位静音".into()
                    } else {
                        format!("应用后第 {} 格启用声音", audible.join("、"))
                    }));
                    let reconnect = next
                        .slots
                        .iter()
                        .flatten()
                        .filter(|p| {
                            p.live
                                .and_then(|id| self.wall.room_slot(id))
                                .and_then(|i| self.wall.slots[i])
                                .is_some_and(|old| p.quality != old.quality)
                        })
                        .count();
                    if reconnect > 0 {
                        body = body.child(note(format!("画质偏好改变，需重连 {reconnect} 路")))
                    }
                }
                body = body.child(note(
                    "未选参数继承主播和全局设置。未开播的房间会等待，已暂停的原房间保持暂停。"
                        .into(),
                ));
                footer = footer
                    .child(glyph_button(
                        "rename",
                        "重命名组合",
                        Action::Combination(C::Rename(id)),
                        false,
                        t,
                        cx,
                    ))
                    .child(glyph_button(
                        "copy",
                        "复制组合",
                        Action::Combination(C::Duplicate(id)),
                        false,
                        t,
                        cx,
                    ))
                    .child(glyph_button(
                        "trash",
                        "删除组合",
                        Action::Combination(C::Delete(id)),
                        false,
                        t,
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(button("用当前墙更新", C::Update(id), false))
                    .child(button("应用组合", C::Apply(id), true));
            }
            C::New | C::Update(_) => {
                let update = matches!(edit.mode, Some(C::Update(_)));
                title = if update {
                    "更新组合 · 使用当前直播墙"
                } else {
                    "保存为新组合"
                }
                .to_string();
                body = body.child(tap(
                    t.row()
                        .rounded(px(10.))
                        .child(label("名称", 15., t.muted))
                        .child(div().flex_1())
                        .child(clipped(edit.name.clone(), 16., t.accent).max_w(px(w - 128.)))
                        .child(icon("right", 16., t.muted)),
                    Action::Combination(C::ChangeName),
                    cx,
                ));
                let draft = Combination::capture(&self.wall, 0, edit.name.clone(), edit.fields);
                match draft {
                    Ok(item) => {
                        body = body.child(self.combo_thumbnail(
                            &item,
                            w,
                            (w * 9. / 16.).min(198.),
                            true,
                            t,
                        ));
                        body = body.child(note(
                            "房间、格位和分隔比例始终保存。可额外选择以下参数。".into(),
                        ));
                        body = body.child(self.combo_options(w, t, cx));
                        footer = footer.child(button("取消", C::Cancel, false)).child(button(
                            if update {
                                "确认更新"
                            } else {
                                "保存组合"
                            },
                            C::Save,
                            true,
                        ));
                    }
                    Err(e) => {
                        body = body.child(note(e.into()));
                        footer = footer.child(button("返回", C::Cancel, true));
                    }
                }
            }
            C::Delete(id) => {
                title = "删除组合？".into();
                body = body.child(note(format!(
                    "仅删除「{}」，当前直播墙、布局和关注都会保留。",
                    lib.find(id).map_or("", |s| s.name.as_str())
                )));
                footer = footer.child(button("取消", C::Cancel, false)).child(button(
                    "确认删除",
                    C::ConfirmDelete(id),
                    true,
                ));
            }
            _ => {
                title = "直播间组合".into();
                body = body.child(self.combo_list(w, t, cx));
            }
        }
        let mut panel = div()
            .w(px(w + 40.))
            .bg(rgb(t.bg))
            .rounded(px(16.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .h(px(46.))
                    .child(
                        clipped(title, 18., t.text)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(glyph_button(
                        "close",
                        "关闭组合",
                        Action::Combination(C::Cancel),
                        false,
                        t,
                        cx,
                    )),
            );
        if let Some(e) = edit.error {
            panel = panel.child(note(e.into()))
        }
        let key = match edit.mode {
            Some(C::Inspect(_)) => "set-view",
            Some(C::New | C::Update(_)) => "set-edit",
            _ => "set-list",
        };
        panel = panel
            .child(
                div()
                    .id(key)
                    .max_h(px((height
                        - 192.
                        - if edit.error.is_some() { 52. } else { 0. })
                    .max(110.)))
                    .overflow_y_scroll()
                    .child(body),
            )
            .child(footer);
        tap(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .occlude()
                .bg(rgba(0x00000097))
                .flex()
                .items_center()
                .justify_center()
                .child(tap(panel, Action::Stay, cx)),
            Action::Combination(C::Cancel),
            cx,
        )
    }
}
