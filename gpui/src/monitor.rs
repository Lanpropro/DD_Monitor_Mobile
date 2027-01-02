use crate::{
    audio::{Channel, Track},
    catalog::{Catalog, Entry},
    following::BILI,
    model::{Preview, Wall},
    placement::canonical,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Fit {
    #[default]
    Contain,
    Cover,
    Stretch,
}
impl Fit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Contain => "完整画面",
            Self::Cover => "铺满裁切",
            Self::Stretch => "拉伸",
        }
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Play {
    pub quality: Option<usize>,
    pub volume: Option<u8>,
    pub muted: Option<bool>,
    pub comments: Option<bool>,
    pub channel: Option<Channel>,
    pub fit: Option<Fit>,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub start: bool,
    pub end: bool,
    pub play: Play,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub play: Play,
    pub quiet: bool,
    pub from: u8,
    pub to: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            play: Play::default(),
            quiet: false,
            from: 23,
            to: 8,
        }
    }
}
impl Settings {
    pub fn valid(self) -> bool {
        self.from < 24 && self.to < 24 && self.play.valid()
    }
    pub fn silenced(self, hour: u8) -> bool {
        self.quiet
            && if self.from < self.to {
                (self.from..self.to).contains(&hour)
            } else {
                hour >= self.from || hour < self.to
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Quality,
    Volume,
    Muted,
    Comments,
    Channel,
    Fit,
}
pub const FIELDS: [(Field, &str); 6] = [
    (Field::Quality, "首选画质"),
    (Field::Volume, "音量"),
    (Field::Muted, "静音"),
    (Field::Channel, "声道"),
    (Field::Comments, "滚动弹幕"),
    (Field::Fit, "视频比例"),
];

fn next<T: Copy + PartialEq>(current: Option<T>, values: &[T]) -> Option<T> {
    match current {
        None => values.first().copied(),
        Some(n) => values
            .iter()
            .position(|x| *x == n)
            .and_then(|i| values.get(i + 1))
            .copied(),
    }
}
impl Play {
    pub fn valid(self) -> bool {
        self.volume.is_none_or(|v| v <= 100)
            && self.quality.is_none_or(|q| (1..=100000).contains(&q))
    }
    pub fn take_field(&mut self, other: Self, field: Field) {
        match field {
            Field::Volume => self.volume = other.volume,
            Field::Muted => self.muted = other.muted,
            Field::Quality => self.quality = other.quality,
            Field::Channel => self.channel = other.channel,
            Field::Comments => self.comments = other.comments,
            Field::Fit => self.fit = other.fit,
        }
    }
    pub fn change(&mut self, field: Field) {
        match field {
            Field::Quality => self.quality = next(self.quality, &[150, 250, 400, 10000, 15000]),
            Field::Volume => {
                self.volume = next(self.volume, &[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100])
            }
            Field::Muted => self.muted = next(self.muted, &[true, false]),
            Field::Comments => self.comments = next(self.comments, &[true, false]),
            Field::Channel => {
                self.channel = next(
                    self.channel,
                    &[Channel::Stereo, Channel::Left, Channel::Right],
                )
            }
            Field::Fit => self.fit = next(self.fit, &[Fit::Contain, Fit::Cover, Fit::Stretch]),
        }
    }
    pub fn value(self, field: Field, global: bool) -> String {
        let on = |v| {
            if v {
                "开启".to_owned()
            } else {
                "关闭".to_owned()
            }
        };
        let v = match field {
            Field::Quality => self.quality.map(|q| {
                match q {
                    150 => "高清",
                    250 => "超清",
                    400 => "蓝光",
                    10000 => "原画",
                    15000 => "2K",
                    _ => return q.to_string(),
                }
                .into()
            }),
            Field::Volume => self.volume.map(|v| format!("{v}%")),
            Field::Muted => self.muted.map(on),
            Field::Comments => self.comments.map(on),
            Field::Channel => self.channel.map(|v| v.label().into()),
            Field::Fit => self.fit.map(|v| v.label().into()),
        };
        v.unwrap_or_else(|| {
            if global {
                match field {
                    Field::Quality => "超清",
                    Field::Volume => "100%",
                    Field::Muted => "沿用格位",
                    Field::Comments => "关闭",
                    Field::Channel => "双声道",
                    Field::Fit => "完整画面",
                }
                .into()
            } else {
                "继承全局".into()
            }
        })
    }
    pub fn overlay(self, other: Self) -> Self {
        Self {
            quality: other.quality.or(self.quality),
            volume: other.volume.or(self.volume),
            muted: other.muted.or(self.muted),
            channel: other.channel.or(self.channel),
            comments: other.comments.or(self.comments),
            fit: other.fit.or(self.fit),
        }
    }
    pub fn assign(self, p: &mut Preview, track: &mut Track) {
        if let Some(v) = self.quality {
            p.quality = v;
            p.automatic = false;
        }
        if let Some(v) = self.volume {
            track.volume = v
        }
        if let Some(v) = self.muted {
            track.muted = v
        }
        if let Some(v) = self.channel {
            track.channel = v
        }
        if let Some(v) = self.comments {
            p.comments = v
        }
        if let Some(v) = self.fit {
            p.fit = v
        }
    }
}

impl Catalog {
    pub fn defaults(&self, id: usize) -> Play {
        self.index(BILI, canonical(id))
            .map_or(self.settings.play, |i| {
                self.settings.play.overlay(self.entries[i].rule.play)
            })
    }
    pub fn apply_defaults(&self, wall: &mut Wall, since: usize) {
        let mut audible = None;
        let rects = wall.rectangles(wall.preset);
        let count = wall.slots[..rects.len()]
            .iter()
            .flatten()
            .filter(|p| p.live.is_some())
            .count();
        for (i, slot) in wall.slots.iter_mut().enumerate() {
            let Some(p) = slot.as_mut().filter(|p| p.refreshes > since) else {
                continue;
            };
            let Some(id) = p.live else { continue };
            let play = self.defaults(id);
            if let Some(r) = rects.get(i) {
                p.quality = wall.policy.quality(count, r.w * r.h);
            }
            play.assign(p, &mut wall.audio.tracks[i]);
            if play.muted == Some(false) {
                audible.get_or_insert(i);
            }
        }
        if wall.audio.exclusive {
            if let Some(i) = audible {
                wall.audio.mute_others(i)
            }
        }
    }
    pub fn monitoring(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.room.platform == BILI && (e.rule.start || e.rule.end))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Prepare,
    Toggle(usize, bool),
    Set(Option<usize>, Field),
    Reset(Option<usize>),
    Quiet,
    From,
    To,
    Scope,
    Filter,
    Page(usize),
    Batch(bool, bool),
    Notice,
    Dismiss,
    Account(usize),
}

#[derive(Default)]
pub struct Monitor {
    pub batch: Vec<usize>,
    pub scope: usize,
    pub filter: usize,
    pub page: usize,
    pub hour: u8,
    pub skip: u8,
    failures: u8,
    last: HashMap<usize, (bool, u64)>,
    pub notices: Vec<(usize, bool)>,
}

impl Monitor {
    pub fn scope_name(&self, c: &Catalog) -> String {
        match self.scope {
            0 => "全部关注".into(),
            1 => "特别关注".into(),
            n => c
                .groups
                .get(n - 2)
                .cloned()
                .unwrap_or_else(|| "全部关注".into()),
        }
    }
    pub fn matches(&self, e: &Entry, failed: bool) -> bool {
        let scope = match self.scope {
            0 => true,
            1 => e.special,
            n => e.folder == n - 2,
        };
        scope
            && e.room.platform == BILI
            && match self.filter {
                1 => e.rule.start || e.rule.end,
                2 => !failed && e.room.live == Some(true),
                3 => !failed && e.room.live == Some(false),
                4 => failed || e.room.live.is_none(),
                _ => true,
            }
    }
    pub fn record(&mut self, e: &Entry, settings: Settings, foreground: bool) {
        let r = &e.room;
        if !foreground || !(e.rule.start || e.rule.end) {
            self.last.remove(&r.id);
            return;
        }
        let Some(now) = r.live else { return };
        let Some((previous, started)) = self.last.insert(r.id, (now, r.started)) else {
            return;
        };
        if previous == now && (!now || r.started == 0 || started == 0 || r.started <= started) {
            return;
        }
        self.notices.retain(|&(id, _)| id != r.id);
        if (if now { e.rule.start } else { e.rule.end }) && !settings.silenced(self.hour) {
            if self.notices.len() == 12 {
                self.notices.remove(0);
            }
            self.notices.push((r.id, now));
        }
    }
    pub fn forget(&mut self, id: usize) {
        self.last.remove(&id);
        self.notices.retain(|x| x.0 != id);
    }
    pub fn completed(&mut self, all_failed: bool) {
        self.failures = if all_failed {
            (self.failures + 1).min(3)
        } else {
            0
        };
        self.skip = (1 << self.failures) - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Room;
    fn catalogue() -> Catalog {
        let mut c = Catalog::default();
        c.add(
            Room {
                platform: BILI.into(),
                id: 1001,
                uid: 222,
                name: "主播".into(),
                ..Default::default()
            },
            0,
        );
        c.entries[0].rule = Rule {
            start: true,
            end: true,
            play: Default::default(),
        };
        c
    }
    #[test]
    fn unknown_and_duplicate_states_never_end_a_live_session() {
        let mut c = catalogue();
        let mut m = Monitor::default();
        let e = &mut c.entries[0];
        for (status, started, count) in [
            (None, 0, 0),
            (Some(false), 0, 0),
            (Some(true), 12, 1),
            (Some(true), 12, 1),
            (None, 0, 1),
            (Some(true), 12, 1),
        ] {
            e.room.live = status;
            e.room.started = started;
            m.record(e, c.settings, true);
            assert_eq!(m.notices.len(), count);
        }
        assert_eq!(m.notices.pop(), Some((1001, true)));
        e.room.live = Some(false);
        m.record(e, c.settings, true);
        assert_eq!(m.notices.pop(), Some((1001, false)));
        e.room.live = Some(true);
        m.record(e, c.settings, false);
        m.record(e, c.settings, true);
        assert!(m.notices.is_empty());
        m.completed(true);
        assert_eq!(m.skip, 1);
        m.completed(true);
        assert_eq!(m.skip, 3);
        m.completed(false);
        assert_eq!(m.skip, 0);
    }
    #[test]
    fn quiet_hours_wrap_midnight_and_do_not_defer_events() {
        let mut c = catalogue();
        c.settings.quiet = true;
        assert!(c.settings.silenced(23) && c.settings.silenced(5));
        assert!(!c.settings.silenced(8));
        let mut m = Monitor::default();
        let e = &mut c.entries[0];
        e.room.live = Some(false);
        m.record(e, c.settings, true);
        e.room.live = Some(true);
        e.room.started = 125;
        m.record(e, c.settings, true);
        m.hour = 12;
        m.record(e, c.settings, true);
        assert!(m.notices.is_empty());
        e.room.started = 300;
        m.record(e, c.settings, true);
        assert_eq!(m.notices.pop(), Some((1001, true)));
        e.rule.end = false;
        e.room.live = Some(false);
        m.record(e, c.settings, true);
        assert!(m.notices.is_empty());
    }
    #[test]
    fn count_applies_to_the_final_batch_and_explicit_rules_win() {
        let mut c = catalogue();
        c.entries[0].rule.play.quality = Some(400);
        let mut w = Wall::default();
        w.commit_plan(&w.plan(&[1001, 1002, 1003, 1004])).unwrap();
        c.apply_defaults(&mut w, 0);
        assert_eq!(w.slots[0].unwrap().quality, 400);
        assert!(!w.slots[0].unwrap().automatic);
        for p in w.slots[1..4].iter().flatten() {
            assert!(p.automatic);
            assert_eq!(p.quality, 150);
        }
        let mut single = Wall::default();
        single.policy.mode = crate::policy::Mode::Data;
        c.settings.play.quality = Some(250);
        single.place_live(single.target(0).unwrap(), 1002).unwrap();
        c.apply_defaults(&mut single, 0);
        assert_eq!(single.slots[0].unwrap().quality, 250);
        assert!(!single.slots[0].unwrap().automatic);
    }

    #[test]
    fn defaults_and_explicit_zero_apply_only_to_new_sessions() {
        let mut c = catalogue();
        c.settings.play = Play {
            volume: Some(80),
            quality: Some(400),
            comments: Some(true),
            ..Default::default()
        };
        let mut wall = Wall::default();
        wall.place_live(wall.target(0).unwrap(), 2000).unwrap();
        c.apply_defaults(&mut wall, 0);
        assert_eq!(wall.audio.volume(0), 80);
        let generation = wall.generation;
        c.entries[0].rule.play = Play {
            volume: Some(0),
            comments: Some(false),
            muted: Some(false),
            fit: Some(Fit::Cover),
            ..Default::default()
        };
        wall.place_live(wall.target(1).unwrap(), 1001).unwrap();
        c.apply_defaults(&mut wall, generation);
        assert!(wall.audio.valid() && wall.audio.tracks[0].muted);
        assert_eq!(wall.audio.volume(1), 0);
        assert_eq!(wall.slots[1].unwrap().quality, 400);
        assert!(!wall.slots[1].unwrap().comments);
        assert!(wall.slots[0].unwrap().comments);
        assert_eq!(wall.outputs(1280., 800., 2., true)[1]["fit"], "Cover");
        assert_eq!(wall.slots[0].unwrap().refreshes, generation);
        assert_eq!(wall.slots[0].unwrap().fit, Fit::Contain);
        let roundtrip =
            serde_json::from_slice::<Catalog>(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert!(roundtrip.settings.valid() && roundtrip.entries[0].rule.play.valid());
        assert_eq!(roundtrip.defaults(1001).volume, Some(0));
    }
    #[test]
    fn scope_filter_does_not_include_other_groups() {
        let mut c = catalogue();
        let mut m = Monitor {
            scope: 1,
            ..Default::default()
        };
        assert!(!m.matches(&c.entries[0], false));
        c.entries[0].special = true;
        assert!(m.matches(&c.entries[0], false));
        m.scope = 2;
        assert!(m.matches(&c.entries[0], false));
        m.filter = 4;
        assert!(m.matches(&c.entries[0], true));
        m.filter = 2;
        assert!(!m.matches(&c.entries[0], true));
        m.forget(1001);
    }
}
