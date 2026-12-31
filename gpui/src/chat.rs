use crate::model::{Page, Wall};
use crate::placement::canonical;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

const FILE: &str = "chat-v1.json";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Panel(usize),
    Window,
    Close,
    Options,
    Snap,
    ResetWindow,
    Font,
    Bold,
    Outline,
    Shadow,
    Size,
    Opacity,
    Seconds,
    Density,
    Area,
    Scale,
    Dedup,
    Plain,
    Level,
    Medal,
    Text(usize),
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Style {
    pub font: String,
    pub size: u8,
    pub opacity: u8,
    pub density: u8,
    pub area: u8,
    pub seconds: u8,
    pub bold: bool,
    pub shadow: bool,
    pub outline: bool,
    pub scale: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            font: "sans".into(),
            size: 20,
            opacity: 90,
            density: 6,
            area: 50,
            seconds: 8,
            bold: true,
            shadow: true,
            outline: true,
            scale: true,
        }
    }
}
impl Style {
    pub fn font_name(&self) -> &'static str {
        match self.font.as_str() {
            "serif" => "衬线",
            "mono" => "等宽",
            _ => "系统",
        }
    }
    fn valid(&self) -> bool {
        matches!(self.font.as_str(), "serif" | "mono" | "sans")
            && (12..=36).contains(&self.size)
            && (25..=100).contains(&self.opacity)
            && (1..=12).contains(&self.density)
            && (20..=100).contains(&self.area)
            && (3..=60).contains(&self.seconds)
    }
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Filter {
    pub dedup: bool,
    pub plain: bool,
    pub words: String,
    pub users: String,
    pub highlights: String,
    pub level: u8,
    pub medal: u8,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            dedup: true,
            plain: false,
            words: String::new(),
            users: String::new(),
            highlights: String::new(),
            level: 0,
            medal: 0,
        }
    }
}
impl Filter {
    pub fn text(&self, i: usize) -> &str {
        match i {
            0 => &self.words,
            1 => &self.users,
            _ => &self.highlights,
        }
    }
    pub fn update(&mut self, i: usize, s: &str) {
        if s.chars().count() > 200 {
            return;
        }
        match i {
            0 => self.words = s.into(),
            1 => self.users = s.into(),
            2 => self.highlights = s.into(),
            _ => (),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub scroll: Style,
    pub list: Style,
    pub filter: Filter,
    pub panel: Panel,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            scroll: Style::default(),
            list: Style {
                size: 15,
                bold: false,
                seconds: 30,
                opacity: 90,
                density: 8,
                outline: false,
                shadow: false,
                scale: false,
                ..Default::default()
            },
            filter: Filter::default(),
            panel: Panel::default(),
        }
    }
}

fn cycle(v: &mut u8, options: &[u8]) {
    *v = options
        .iter()
        .position(|x| *x == *v)
        .map_or(options[0], |i| options[(i + 1) % options.len()])
}

impl Preferences {
    pub fn valid(&self) -> bool {
        self.scroll.valid()
            && self.list.valid()
            && self.panel.valid()
            && self.filter.level <= 60
            && self.filter.medal <= 100
            && (0..3).all(|i| self.filter.text(i).chars().count() <= 200)
    }
    pub fn load(dir: &Path) -> io::Result<Self> {
        let path = dir.join(FILE);
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let value: Self = serde_json::from_slice(&fs::read(path)?)?;
        if !value.valid() {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        Ok(value)
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::from(io::ErrorKind::InvalidData));
        }
        let file = dir.join("chat-v1.tmp");
        fs::create_dir_all(dir)?;
        fs::write(&file, serde_json::to_vec(self)?)?;
        fs::rename(file, dir.join(FILE))
    }
    pub fn edit(&mut self, edit: Edit, list: bool) {
        use Edit::*;
        let style = if list {
            &mut self.list
        } else {
            &mut self.scroll
        };
        match edit {
            Font => {
                style.font = match style.font.as_str() {
                    "sans" => "serif",
                    "serif" => "mono",
                    _ => "sans",
                }
                .into()
            }
            Bold => style.bold = !style.bold,
            Outline => style.outline = !style.outline,
            Shadow => style.shadow = !style.shadow,
            Size => cycle(&mut style.size, &[12, 15, 18, 20, 24, 28, 32]),
            Opacity => cycle(&mut style.opacity, &[40, 60, 75, 90, 100]),
            Seconds => cycle(
                &mut style.seconds,
                if list {
                    &[10, 20, 30, 45, 60]
                } else {
                    &[4, 6, 8, 10, 12, 15]
                },
            ),
            Density => cycle(&mut style.density, &[2, 4, 6, 8, 10, 12]),
            Area => cycle(&mut style.area, &[25, 50, 75, 100]),
            Scale => style.scale = !style.scale,
            Snap => self.panel.snap = !self.panel.snap,
            ResetWindow => self.panel = Default::default(),
            Dedup => self.filter.dedup = !self.filter.dedup,
            Plain => self.filter.plain = !self.filter.plain,
            Level => cycle(&mut self.filter.level, &[0, 1, 5, 10, 20, 30, 40, 50]),
            Medal => cycle(&mut self.filter.medal, &[0, 1, 5, 10, 15, 20, 25]),
            _ => (),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct Panel {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    pub snap: bool,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            x: 1.,
            y: 0.22,
            width: 328.,
            height: 366.,
            snap: true,
        }
    }
}
impl Panel {
    fn valid(&self) -> bool {
        (0.0..=1.).contains(&self.x)
            && (0.0..=1.).contains(&self.y)
            && (240.0..=600.).contains(&self.width)
            && (180.0..=720.).contains(&self.height)
    }
    pub fn rect(self, w: f32, h: f32) -> [f32; 4] {
        let width = self.width.min((w - 32.).max(1.));
        let height = self.height.min((h - 166.).max(1.));
        [
            16. + (w - 32. - width).max(0.) * self.x,
            60. + (h - 166. - height).max(0.) * self.y,
            width,
            height,
        ]
    }
    pub fn drag(
        &mut self,
        screen: [f32; 2],
        origin: [f32; 4],
        delta: [f32; 2],
        resize: bool,
        end: bool,
    ) {
        let [w, h] = screen;
        let [mut x, mut y, width, height] = origin;
        let [dx, dy] = delta;
        if resize {
            self.width = (width + dx).clamp(240., 600.).min((w - 16. - x).max(240.));
            self.height = (height + dy)
                .clamp(180., 720.)
                .min((h - 106. - y).max(180.));
        } else {
            x += dx;
            y += dy;
        }
        self.x = ((x - 16.) / (w - 32. - self.width).max(1.)).clamp(0., 1.);
        self.y = ((y - 60.) / (h - 166. - self.height).max(1.)).clamp(0., 1.);
        if end && self.snap && !resize {
            if self.x < 0.08 {
                self.x = 0.
            } else if self.x > 0.92 {
                self.x = 1.
            }
            if self.y < 0.08 {
                self.y = 0.
            } else if self.y > 0.92 {
                self.y = 1.
            }
        }
    }
}

#[derive(Deserialize)]
struct Update {
    state: String,
    messages: Vec<(String, String, bool)>,
}
pub struct Line {
    pub name: String,
    pub text: String,
    pub marked: bool,
    at: Instant,
}
#[derive(Default)]
pub struct Chat {
    pub prefs: Preferences,
    pub target: Option<usize>,
    pub tab: usize,
    pub lines: VecDeque<Line>,
    states: HashMap<usize, &'static str>,
    pub pending: Option<usize>,
    pub warning: Option<&'static str>,
}

impl Chat {
    pub fn bind(&mut self, id: Option<usize>) {
        self.target = id.map(canonical);
        self.lines.clear();
    }
    pub fn prune(&mut self, wall: &Wall) {
        self.states.retain(|id, _| wall.room_slot(*id).is_some());
        if self.target.is_some_and(|id| wall.room_slot(id).is_none()) {
            self.bind(None);
        }
    }
    pub fn visible(&self, wall: &Wall) -> Option<usize> {
        let i = wall.room_slot(self.target?)?;
        (wall.page == Page::Wall
            && i < wall.capacity()
            && (!wall.fullscreen || wall.selected == Some(i)))
        .then_some(i)
    }
    pub fn status(&self, id: usize) -> &'static str {
        self.states.get(&canonical(id)).copied().unwrap_or("未连接")
    }
    pub fn remaining(&self) -> Option<Duration> {
        self.lines.front().map(|m| {
            Duration::from_secs(self.prefs.list.seconds.into()).saturating_sub(m.at.elapsed())
        })
    }
    pub fn expire(&mut self, now: Instant) {
        let lifetime = Duration::from_secs(self.prefs.list.seconds.into());
        while self
            .lines
            .front()
            .is_some_and(|m| now.saturating_duration_since(m.at) >= lifetime)
        {
            self.lines.pop_front();
        }
    }
    pub fn receive(
        &mut self,
        wall: &Wall,
        id: usize,
        generation: usize,
        data: &str,
        now: Instant,
    ) -> bool {
        let Some(i) = wall.room_slot(id) else {
            return false;
        };
        let Some(p) = wall.slots[i] else { return false };
        if p.refreshes != generation || i >= wall.capacity() {
            return false;
        }
        let id = canonical(id);
        let Ok(update) = serde_json::from_str::<Update>(data) else {
            return false;
        };
        let state = match update.state.as_str() {
            "connected" => "已连接，等待消息",
            "live" => "已连接",
            "offline" => "网络已断开",
            "paused" => "暂挂",
            "connecting" => "连接中",
            "reconnecting" => "重连中",
            "denied" => "平台暂不允许连接",
            "disconnected" => "连接中断，请重新开启",
            "disabled" => "未连接",
            _ => return false,
        };
        self.states.insert(id, state);
        if self.target == Some(id) {
            if !matches!(update.state.as_str(), "live" | "connected") {
                self.lines.clear();
            }
            if update.state == "live" && !p.paused {
                self.expire(now);
                for (name, text, marked) in update.messages.into_iter().take(24) {
                    if self.lines.len() == 40 {
                        self.lines.pop_front();
                    }
                    self.lines.push_back(Line {
                        name,
                        text,
                        marked,
                        at: now,
                    });
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action;
    #[test]
    fn floating_source_follows_identity_and_rejects_stale_callbacks() {
        let mut w = Wall::default();
        w.act(Action::Trial(2));
        let mut c = Chat::default();
        c.bind(Some(999));
        let now = Instant::now();
        let msg = r#"{"state":"live","messages":[["a","hi",true]]}"#;
        assert!(!c.receive(&w, 999, 99, msg, now));
        for _ in 0..48 {
            assert!(c.receive(&w, 999, 1, msg, now));
        }
        assert_eq!(c.lines.len(), 40);
        assert!(c.receive(&w, 55, 2, msg, now));
        w.swap(0, 1);
        assert_eq!(c.visible(&w), Some(1));
        c.expire(now + Duration::from_secs(30));
        assert!(c.lines.is_empty());
        w.act(Action::Remove);
        c.prune(&w);
        assert!(c.target.is_none());
        assert!(!c.receive(&w, 999, 1, msg, now));
    }
    #[test]
    fn panel_stays_inside_safe_area_after_resize_drag_and_rotation() {
        let mut p = Panel::default();
        p.drag(
            [1280., 800.],
            p.rect(1280., 800.),
            [-920., 821.],
            false,
            true,
        );
        assert_eq!(p.x, 0.);
        p.drag(
            [1280., 800.],
            p.rect(1280., 800.),
            [800., 1000.],
            true,
            true,
        );
        assert!(p.valid());
        for (w, h) in [(1280., 800.), (800., 1280.), (680., 390.), (360., 680.)] {
            let [x, y, a, b] = p.rect(w, h);
            assert!(x >= 16. && y >= 60. && x + a <= w - 15.9 && y + b <= h - 105.9);
        }
    }
    #[test]
    fn settings_persist_but_messages_and_window_source_do_not() {
        let mut c = Chat::default();
        c.bind(Some(545068));
        c.prefs.edit(Edit::Opacity, true);
        c.prefs.filter.update(0, "one,two");
        let encoded = serde_json::to_string(&c.prefs).unwrap();
        assert!(!encoded.contains("545068"));
        let restored: Preferences = serde_json::from_str(&encoded).unwrap();
        assert!(restored.valid());
        assert_eq!(c.prefs, restored);
        let mut bad = restored;
        bad.panel.width = f32::NAN;
        assert!(!bad.valid());
    }
}
