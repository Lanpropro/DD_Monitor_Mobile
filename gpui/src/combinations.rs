use crate::{
    audio::Track,
    catalog::Catalog,
    following::BILI,
    grid::Frozen,
    model::{Page, Preview, Wall},
    monitor::Play,
    placement::canonical,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const FIELDS: [&str; 8] = [
    "音量",
    "静音",
    "声道",
    "首选画质",
    "滚动弹幕",
    "视频比例",
    "手势缩放",
    "方向配对",
];
pub type Fields = [bool; 8];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub platform: String,
    pub id: usize,
    pub play: Play,
    pub scale: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combination {
    pub id: u64,
    pub name: String,
    pub grid: Frozen,
    pub pair: Option<Frozen>,
    pub fields: Fields,
    pub slots: Vec<Option<Source>>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Library {
    pub entries: Vec<Combination>,
    next: u64,
}

pub fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 24 && !name.chars().any(char::is_control)
}

impl Library {
    pub fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        self.entries
            .iter()
            .all(|s| s.id > 0 && s.id <= self.next && keys.insert(s.id) && s.valid())
    }
    pub fn find(&self, id: u64) -> Option<&Combination> {
        self.entries.iter().find(|e| e.id == id)
    }
    pub fn save(&mut self, mut item: Combination) -> Result<u64, &'static str> {
        if !item.valid() {
            return Err("组合数据不完整，请检查名称和直播墙");
        }
        if item.id == 0 {
            self.next = self.next.checked_add(1).ok_or("无法再添加组合")?;
            item.id = self.next;
            self.entries.insert(0, item);
            Ok(self.next)
        } else {
            let old = self
                .entries
                .iter_mut()
                .find(|s| s.id == item.id)
                .ok_or("组合已删除")?;
            *old = item;
            Ok(old.id)
        }
    }
}
impl Combination {
    pub fn capture(w: &Wall, id: u64, name: String, fields: Fields) -> Result<Self, &'static str> {
        if w.rotation.pending() > 0 {
            return Err("请先处理旋转暂存中的房间");
        }
        let mut slots = Vec::new();
        for (i, slot) in w.slots.iter().take(w.capacity()).enumerate() {
            let Some(p) = slot else {
                slots.push(None);
                continue;
            };
            let room = p.live.ok_or("请先移除演示或不可用的格位")?;
            let t = w.audio.tracks[i];
            slots.push(Some(Source {
                platform: BILI.into(),
                id: canonical(room),
                play: Play {
                    volume: fields[0].then_some(t.volume),
                    muted: fields[1].then_some(t.muted),
                    channel: fields[2].then_some(t.channel),
                    quality: fields[3].then_some(p.quality),
                    comments: fields[4].then_some(p.comments),
                    fit: fields[5].then_some(p.fit),
                },
                scale: fields[6].then_some(p.zoom),
            }));
        }
        let mut fields = fields;
        fields[7] &= w.layouts.pair(w.preset).is_some();
        let pair = w
            .layouts
            .pair(w.preset)
            .filter(|_| fields[7])
            .map(|i| w.layouts.freeze(i));
        Ok(Self {
            id,
            name,
            grid: w.layouts.freeze(w.preset),
            pair,
            fields,
            slots,
        })
    }
    pub fn valid(&self) -> bool {
        if !valid_name(&self.name)
            || self.fields[7] != self.pair.is_some()
            || !self.grid.valid()
            || self.pair.as_ref().is_some_and(|v| !v.valid())
            || self.slots.len() != self.grid.cells().len()
        {
            return false;
        }
        let mut keys = HashSet::new();
        self.slots.iter().flatten().all(|s| {
            let p = s.play;
            let actual = [
                p.volume.is_some(),
                p.muted.is_some(),
                p.channel.is_some(),
                p.quality.is_some(),
                p.comments.is_some(),
                p.fit.is_some(),
                s.scale.is_some(),
            ];
            !s.platform.is_empty()
                && s.platform.len() <= 64
                && s.platform
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
                && (1..=999999999999).contains(&s.id)
                && (s.platform != BILI || canonical(s.id) == s.id)
                && keys.insert((&s.platform, s.id))
                && p.valid()
                && self.fields[..7] == actual
                && s.scale.is_none_or(|scale| (1.0..=3.0).contains(&scale))
        })
    }

    pub fn removed<'a>(&'a self, wall: &'a Wall) -> impl Iterator<Item = &'a Preview> {
        wall.slots
            .iter()
            .flatten()
            .filter(|p| p.live.is_none_or(|id| !self.includes(id)))
    }

    pub fn includes(&self, id: usize) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|s| s.platform == BILI && s.id == canonical(id))
    }

    // Prepare an entire new mapping before publishing it. Unchanged rooms keep their
    // original Android session/generation through swaps, including cyclic permutations.
    pub fn prepare(&self, w: &Wall, c: &Catalog) -> Result<Wall, &'static str> {
        if !self.valid() {
            return Err("组合的布局、房间或参数无效");
        }
        let mut next = w.clone();
        let preset = next
            .layouts
            .restore(&self.grid, self.pair.as_ref())
            .ok_or("组合布局不可用")?;
        if !next.layouts.valid() {
            return Err("无法恢复方向配对");
        }
        next.preset = preset;
        next.rotation.clear_pending();
        next.rotation.remember(preset, true);
        next.page = Page::Wall;
        next.all_follows = false;
        next.overlay = None;
        next.fullscreen = false;
        next.slots = [None; 16];
        next.status = Default::default();
        next.audio.solo = None;
        next.audio.tracks = [Track::default(); 16];
        let mut first = true;
        let mut preferred = None;
        let count = self
            .slots
            .iter()
            .flatten()
            .filter(|s| s.platform == BILI)
            .count();
        let rects = next.rectangles(preset);
        for (i, source) in self.slots.iter().enumerate() {
            let Some(s) = source else { continue };
            if s.platform != BILI {
                next.slots[i] = Some(Preview {
                    missing: true,
                    ..Preview::new(0)
                });
                continue;
            }
            let play = c.defaults(s.id).overlay(s.play);
            let mut p = Preview {
                live: Some(s.id),
                quality: w.policy.quality(count, rects[i].w * rects[i].h),
                zoom: s.scale.unwrap_or(1.),
                ..Preview::new(i)
            };
            let track = &mut next.audio.tracks[i];
            track.muted = !first;
            first = false;
            play.assign(&mut p, track);
            if play.muted == Some(false) {
                preferred.get_or_insert(i);
            }
            if let Some(j) = w.room_slot(s.id).filter(|j| *j < w.capacity()) {
                let old = w.slots[j].unwrap();
                p.live = old.live;
                p.paused = old.paused;
                if p.quality == old.quality {
                    p.refreshes = old.refreshes;
                    next.status[i] = w.status[old.room].clone();
                }
            }
            if p.refreshes == 0 {
                next.generation += 1;
                p.refreshes = next.generation;
            }
            next.slots[i] = Some(p);
        }
        next.selected = next
            .slots
            .iter()
            .position(|p| p.is_some_and(|p| p.live.is_some()))
            .or_else(|| next.slots.iter().position(Option::is_some));
        if next.audio.exclusive {
            if let Some(i) = preferred.or_else(|| next.audio.tracks.iter().position(|t| !t.muted)) {
                next.audio.mute_others(i)
            }
        }
        if !next.audio.valid() {
            return Err("声音设置无效");
        }
        Ok(next)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Browse,
    New,
    Inspect(u64),
    Update(u64),
    ChangeName,
    Options,
    Toggle(usize),
    Save,
    Rename(u64),
    Duplicate(u64),
    Delete(u64),
    ConfirmDelete(u64),
    Apply(u64),
    Cancel,
}
#[derive(Default)]
pub struct Editor {
    pub mode: Option<Edit>,
    pub pending: Option<Edit>,
    pub fields: Fields,
    pub name: String,
    pub error: Option<&'static str>,
    pub from_layouts: bool,
    pub expanded: bool,
    pub active: Option<u64>,
    pub overwrite: Option<u64>,
    #[cfg(target_os = "android")]
    pub name_bounds: std::rc::Rc<std::cell::Cell<[f32; 4]>>,
}

impl Editor {
    pub fn set_name(&mut self, name: &str) {
        self.error = None;
        self.overwrite = None;
        self.name = name.into();
    }

    pub fn save_item(&mut self, lib: &Library, wall: &Wall) -> Result<Combination, &'static str> {
        let name = self.name.trim();
        if !valid_name(name) {
            return Err("名称需要 1 至 24 个字符");
        }
        let mut matching = lib.entries.iter().filter(|s| s.name == name);
        let target = matching.next().map(|s| s.id);
        let id = match self.mode {
            Some(Edit::New) if self.from_layouts => match target {
                None => 0,
                Some(_) if matching.next().is_some() => {
                    return Err("已有多个同名组合，请在对应卡片上更新")
                }
                Some(key) if self.overwrite != Some(key) => {
                    self.overwrite = Some(key);
                    return Err("已有同名组合，再次确认将用当前画面覆盖。");
                }
                Some(key) => key,
            },
            Some(Edit::New) => 0,
            Some(Edit::Rename(id) | Edit::Update(id)) => {
                if self.from_layouts && target.is_some_and(|other| other != id) {
                    return Err("已有同名组合");
                }
                if self.mode == Some(Edit::Rename(id)) {
                    let mut item = lib.find(id).ok_or("组合已删除")?.clone();
                    item.name = name.to_owned();
                    return Ok(item);
                }
                id
            }
            _ => return Err("请先选择要保存的组合"),
        };
        Combination::capture(wall, id, name.to_owned(), self.fields)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::Channel, model::Action, monitor::Fit};
    fn wall() -> Wall {
        let mut w = Wall::default();
        w.act(Action::Layout(6));
        w.place_live(w.target(0).unwrap(), 1101).unwrap();
        w.place_live(w.target(2).unwrap(), 1102).unwrap();
        w.slots[0].as_mut().unwrap().comments = true;
        w.slots[2].as_mut().unwrap().zoom = 1.8;
        w.audio.tracks[2] = Track {
            volume: 0,
            muted: true,
            channel: Channel::Right,
        };
        w.status[0].state = "frame".into();
        w
    }
    #[test]
    fn empty_template_reuses_layout_and_warns_before_removing_rooms() {
        let empty = Wall::default();
        let item = Combination::capture(&empty, 0, "空墙".into(), [true; 8]).unwrap();
        assert!(item.valid());
        let original = wall();
        assert_eq!(item.removed(&original).count(), 2);
        let restored = item.prepare(&original, &Catalog::default()).unwrap();
        assert_eq!(restored.selected, None);
        assert_eq!(restored.capacity(), empty.capacity());
        assert_eq!(item.removed(&restored).count(), 0);
        assert!(restored.slots.iter().all(Option::is_none));
        assert!(restored.encode().is_ok());
    }

    #[test]
    fn layout_combo_name_conflicts_require_confirmation_and_rename_keeps_slots() {
        let mut w = wall();
        let mut lib = Library::default();
        let original = Combination::capture(&w, 0, "比赛".into(), [true; 8]).unwrap();
        assert_eq!(original.removed(&w).count(), 0);
        let id = lib.save(original.clone()).unwrap();
        let mut editor = Editor {
            mode: Some(Edit::New),
            from_layouts: true,
            ..Default::default()
        };
        editor.set_name(" 比赛 ");
        w.swap(0, 1);
        assert!(editor.save_item(&lib, &w).is_err());
        assert_eq!(editor.overwrite, Some(id));
        editor.set_name("双路");
        assert_eq!(editor.overwrite, None);
        assert_eq!(editor.save_item(&lib, &w).unwrap().id, 0);
        editor.set_name("比赛");
        assert!(editor.save_item(&lib, &w).is_err());
        let updated = editor.save_item(&lib, &w).unwrap();
        assert_eq!(updated.id, id);
        assert!(updated.slots[0].is_none());
        editor.mode = Some(Edit::Rename(id));
        editor.set_name("复盘");
        let renamed = editor.save_item(&lib, &w).unwrap();
        assert_eq!(renamed.slots, original.slots);
        assert_eq!(renamed.name, "复盘");
    }

    #[test]
    fn combination_quality_is_explicit_only_when_saved() {
        let mut w = wall();
        let c = Catalog::default();
        w.policy.mode = crate::policy::Mode::Data;
        let mut fields = [false; 8];
        for saved in [false, true] {
            fields[3] = saved;
            let set = Combination::capture(&w, 0, "双路".into(), fields).unwrap();
            let after = set.prepare(&w, &c).unwrap();
            let room = after.slots[0].unwrap();
            assert_eq!(room.quality, if saved { 250 } else { 150 });
            assert_eq!(room.automatic, !saved);
            assert_eq!(room.refreshes == w.slots[0].unwrap().refreshes, saved);
        }
    }

    #[test]
    fn cyclic_rebind_preserves_generations_and_non_selected_fields_inherit() {
        let mut w = wall();
        let mut c = Catalog::default();
        let fields = [true, true, false, true, true, false, true, false];
        let item = Combination::capture(&w, 0, "双路".into(), fields).unwrap();
        c.settings.play = Play {
            volume: Some(80),
            channel: Some(Channel::Left),
            fit: Some(Fit::Cover),
            ..Default::default()
        };
        w.swap(0, 2);
        let before = w.encode().unwrap();
        let next = item.prepare(&w, &c).unwrap();
        assert_eq!(w.encode().unwrap(), before);
        assert_eq!(next.generation, w.generation);
        assert_eq!(
            next.slots[0].unwrap().refreshes,
            w.slots[2].unwrap().refreshes
        );
        assert_eq!(next.status[0].state, "frame");
        assert_eq!(next.slots[2].unwrap().zoom, 1.8);
        assert!(next.slots[1].is_none());
        assert!(next.slots[0].unwrap().comments);
        assert_eq!(
            next.audio.tracks[2],
            Track {
                volume: 0,
                muted: true,
                channel: Channel::Left
            }
        );
        assert_eq!(next.slots[2].unwrap().fit, Fit::Cover);
        assert!(item.includes(1101));
    }
    #[test]
    fn custom_ratio_is_frozen_and_restoration_does_not_overwrite_other_layouts() {
        let mut w = wall();
        let d = w.layouts.divider(6, 600., 100., 900., 600.).unwrap();
        w.layouts.move_divider(6, d, 0.77, 0.5);
        let item = Combination::capture(&w, 0, "主格".into(), [true; 8]).unwrap();
        let mut fresh = Wall::default();
        let old = fresh.layouts.freeze(6);
        let c = Catalog::default();
        fresh = item.prepare(&fresh, &c).unwrap();
        assert_eq!(fresh.rectangles(fresh.preset), w.rectangles(6));
        assert_eq!(fresh.layouts.freeze(6), old);
        assert_eq!(
            fresh.layouts.len(),
            item.prepare(&fresh, &c).unwrap().layouts.len()
        );
        assert!(fresh.layouts.valid());
        let mut lib = Library::default();
        lib.save(item.clone()).unwrap();
        lib.save(item).unwrap();
        assert!(lib.valid());
        assert_eq!(lib.find(2).unwrap().name, "主格");
    }
    #[test]
    fn missing_adapter_is_inert_and_invalid_layout_rejected_before_apply() {
        let w = wall();
        let mut item = Combination::capture(&w, 0, "备用".into(), [true; 8]).unwrap();
        let c = Catalog::default();
        item.slots[0].as_mut().unwrap().platform = "unsupported".into();
        let next = item.prepare(&w, &c).unwrap();
        assert_eq!(next.outputs(1280., 800., 2., true).len(), 1);
        assert!(next.slots[0].unwrap().missing && next.in_place(0).is_some());
        assert_eq!(next.slots[2].unwrap().live, Some(1102));
        item.slots[1] = item.slots[2].clone();
        assert!(item.prepare(&w, &c).is_err());
        item.slots.clear();
        assert!(item.prepare(&w, &c).is_err());
        assert_eq!(w.slots[0].unwrap().live, Some(1101));
    }
    #[test]
    fn persisted_sets_keep_pairs_masks_and_ids_and_invalid_changes_do_not_overwrite(
    ) -> std::io::Result<()> {
        use crate::{catalog, grid::GridAction::*};
        let dir = std::env::temp_dir().join(format!("ddm-sets-{}", std::process::id()));
        let mut w = wall();
        w.layouts.edit(6, New(2));
        w.layouts.edit(6, Direction(Some(true)));
        w.layouts.edit(6, Pair(6));
        let partner = w.layouts.edit(6, Save).unwrap();
        let item = Combination::capture(&w, 0, "双向".into(), [true; 8]).unwrap();
        assert_eq!(item.pair, Some(w.layouts.freeze(partner)));
        let mut c = Catalog::default();
        let key = c.sets.save(item.clone()).unwrap();
        catalog::save(&dir, &c)?;
        let mut restored = catalog::load(&dir)?;
        let set = restored.sets.find(key).unwrap();
        let after = set.prepare(&Wall::default(), &restored).unwrap();
        let paired = after.layouts.pair(after.preset).unwrap();
        assert_eq!(after.layouts.pair(paired), Some(after.preset));
        assert_eq!(after.layouts.freeze(paired), item.pair.unwrap());
        let again = set.prepare(&after, &restored).unwrap();
        assert_eq!(again.layouts.len(), after.layouts.len());
        restored.sets.entries[0].pair = None;
        assert!(catalog::save(&dir, &restored).is_err());
        let mut edited = catalog::load(&dir)?;
        assert!(edited.sets.entries[0].pair.is_some());
        edited.sets.entries.clear();
        let second = Combination::capture(&w, 0, "仅位置".into(), [false; 8]).unwrap();
        assert!(!second.fields[7] && second.pair.is_none());
        assert!(edited.sets.save(second).unwrap() > key);
        std::fs::remove_file(dir.join("follows-v1.json"))?;
        std::fs::remove_dir(dir)
    }

    #[test]
    fn inherited_sound_respects_silent_mode_and_exclusive_track() {
        let w = wall();
        let mut item = Combination::capture(&w, 0, "声音".into(), [true; 8]).unwrap();
        assert!(!item.fields[7]);
        for s in item.slots.iter_mut().flatten() {
            s.play.volume = Some(80);
            s.play.muted = Some(false);
        }
        let c = Catalog::default();
        let mut prepared = item.prepare(&w, &c).unwrap();
        assert!(prepared.audible(0) && !prepared.audible(2));
        prepared.audio.silent = true;
        prepared = item.prepare(&prepared, &c).unwrap();
        assert!(!prepared.audible(0) && !prepared.audible(2));
        prepared.audio.silent = false;
        prepared.audio.exclusive = false;
        prepared = item.prepare(&prepared, &c).unwrap();
        assert!(prepared.audible(0) && prepared.audible(2));
    }

    #[test]
    fn quality_change_replaces_only_one_session_and_does_not_keep_solo_override() {
        let mut w = wall();
        let item = Combination::capture(&w, 0, "搭配".into(), [true; 8]).unwrap();
        w.act(Action::Quality(150));
        w.audio.solo = Some(2);
        let next = item.prepare(&w, &Catalog::default()).unwrap();
        assert_eq!(next.generation, w.generation + 1);
        assert_eq!(
            next.slots[0].unwrap().refreshes,
            w.slots[0].unwrap().refreshes
        );
        assert_eq!(next.slots[2].unwrap().quality, 250);
        assert!(next.audio.solo.is_none());
    }
}
