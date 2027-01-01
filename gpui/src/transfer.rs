//! A portable backup is a whitelist, not a copy of the database or a session.
#[path = "transfer/desktop.rs"]
mod desktop;
#[path = "transfer/merge.rs"]
mod merge;
#[cfg(test)]
#[path = "transfer/tests.rs"]
mod tests;
#[path = "transfer/transaction.rs"]
pub mod transaction;

use crate::{
    catalog::Catalog,
    chat::{Filter, Preferences},
    combinations::Combination,
    following::BILI,
    grid::{Frozen, Layouts},
    history::Visit,
    layout::PRESETS,
    model::Wall,
    monitor::Rule,
    placement::canonical,
};
pub use merge::{Changes, Plan, Report};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
pub type Result<T> = std::result::Result<T, &'static str>;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const FORMAT: &str = "DDMonitorMobile.portable";
const DESKTOP: &str = "DDMonitorCE.settings-and-follows";
const INVALID: &str = "文件字段不完整或类型不正确，未修改本机数据";
const DEFAULT: &str = "默认分组";
pub const SCOPES: [&str; 6] = [
    "本地关注、分组和主播设置",
    "直播间组合",
    "自定义布局和配对",
    "弹幕过滤",
    "观看历史和观看次数",
    "外观与弹幕样式",
];
pub const DEFAULT_SCOPES: [bool; 6] = [true, true, true, true, false, false];

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Person {
    pub platform: String,
    pub id: String,
    pub name: String,
    pub group: String,
    pub note: String,
    pub pinned: bool,
    pub special: bool,
    pub rule: Rule,
}
fn text(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn group_ok(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && text(s, 20) && !matches!(s, "全部" | "特别关注" | "经常观看")
}
fn room_number(value: &str) -> Option<usize> {
    if !value.bytes().all(|c| c.is_ascii_digit()) || value.len() > 12 {
        return None;
    }
    value.parse().ok().filter(|&v| v > 0)
}
impl Person {
    pub(crate) fn valid(&self) -> bool {
        !self.platform.is_empty()
            && self.platform.len() <= 64
            && self
                .platform
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
            && text(&self.id, 512)
            && !self.id.is_empty()
            && !self
                .id
                .chars()
                .any(|c| c.is_whitespace() || "/\\?&=#:".contains(c))
            && (self.platform != BILI
                || room_number(&self.id)
                    .is_some_and(|n| n == canonical(n) && n.to_string() == self.id))
            && text(&self.name, 128)
            && !self.name.trim().is_empty()
            && text(&self.note, 80)
            && group_ok(&self.group)
            && self.rule.play.valid()
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Roster {
    groups: Vec<String>,
    people: Vec<Person>,
}
#[derive(Serialize, Deserialize, Clone)]
struct LayoutPair {
    primary: Frozen,
    pair: Option<Frozen>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Recent {
    id: usize,
    name: String,
    time: u64,
}
#[derive(Serialize, Deserialize, Clone)]
struct Past {
    recent: Vec<Recent>,
    counts: Vec<(usize, u64)>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Appearance {
    light: bool,
    scroll: crate::chat::Style,
    list: crate::chat::Style,
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: String,
    version: u32,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    format: String,
    version: u32,
    source: String,
    generated: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    follows: Option<Roster>,
    #[serde(skip_serializing_if = "Option::is_none")]
    combinations: Option<Vec<Combination>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layouts: Option<Vec<LayoutPair>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<Filter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    history: Option<Past>,
    #[serde(skip_serializing_if = "Option::is_none")]
    appearance: Option<Appearance>,
    #[serde(skip)]
    skipped: usize,
    #[serde(skip)]
    repeated: usize,
    #[serde(skip)]
    unverified: HashSet<usize>,
}

fn plain(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(max).collect()
}

impl Backup {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err("文件超过 16 MiB，未导入");
        }
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let header: Header =
            serde_json::from_slice(bytes).map_err(|_| "文件损坏或不是 DD Monitor 备份")?;
        if !matches!(header.format.as_str(), FORMAT | DESKTOP) {
            return Err("仅支持 DD Monitor 移动端和桌面端的版本化备份");
        }
        if header.version != 1 {
            return Err("暂不支持该备份版本，请使用 v1 或升级应用");
        }
        let data: Self = if header.format == DESKTOP {
            desktop::read(bytes)?
        } else {
            serde_json::from_slice(bytes).map_err(|_| INVALID)?
        };
        data.check()?;
        Ok(data)
    }
    pub fn desktop(&self) -> bool {
        self.format == DESKTOP
    }
    pub fn available(&self) -> [bool; 6] {
        [
            self.follows.is_some(),
            self.combinations.is_some(),
            self.layouts.is_some(),
            self.filter.is_some(),
            self.history.is_some(),
            self.appearance.is_some(),
        ]
    }
    pub fn scope_counts(&self) -> [usize; 6] {
        [
            self.follows.as_ref().map_or(0, |r| r.people.len()),
            self.combinations.as_ref().map_or(0, Vec::len),
            self.layouts.as_ref().map_or(0, Vec::len),
            self.filter.is_some() as usize,
            self.history.as_ref().map_or(0, |h| h.recent.len()),
            self.appearance.is_some() as usize,
        ]
    }
    fn check(&self) -> Result<()> {
        if !self.available().contains(&true)
            || (!self.desktop()
                && (self.generated == 0 || !matches!(self.source.as_str(), "android" | "ios")))
        {
            return Err(INVALID);
        }
        if let Some(r) = &self.follows {
            let mut groups = HashSet::new();
            if r.groups.len() > 2048
                || r.people.len() > 30000
                || r.groups.first().is_none_or(|s| s != DEFAULT)
                || !r.groups.iter().all(|g| group_ok(g) && groups.insert(g))
            {
                return Err("备份中的分组名称无效或重复");
            }
            let mut keys = HashSet::new();
            if !r.people.iter().all(|p| {
                p.valid() && groups.contains(&p.group) && keys.insert((&p.platform, &p.id))
            }) {
                return Err("备份包含重复或无效的房间、分组或主播设置");
            }
        }
        if let Some(items) = &self.combinations {
            let mut ids = HashSet::new();
            if items.len() > 1024
                || !items
                    .iter()
                    .all(|s| s.id > 0 && ids.insert(s.id) && s.valid())
            {
                return Err("组合编号重复，或布局、房间与参数不匹配");
            }
        }
        if self.layouts.as_ref().is_some_and(|v| {
            v.len() > 512
                || !v
                    .iter()
                    .all(|l| l.primary.valid() && l.pair.as_ref().is_none_or(Frozen::valid))
        }) {
            return Err("自定义布局或配对无效");
        }
        let mut prefs = Preferences::default();
        if let Some(f) = &self.filter {
            prefs.filter = f.clone()
        }
        if let Some(a) = &self.appearance {
            prefs.scroll = a.scroll.clone();
            prefs.list = a.list.clone();
        }
        if !prefs.valid() {
            return Err("弹幕过滤或外观参数超出范围");
        }
        if let Some(h) = &self.history {
            let valid = |id: usize| id > 0 && id <= 999_999_999_999 && canonical(id) == id;
            let mut ids = HashSet::new();
            if h.recent.len() > crate::history::LIMIT
                || !h.recent.iter().all(|v| {
                    valid(v.id)
                        && ids.insert(v.id)
                        && text(&v.name, 128)
                        && !v.name.trim().is_empty()
                        && v.time > 0
                        && v.time <= 253_402_300_799
                })
            {
                return Err("观看历史无效");
            }
            ids.clear();
            if !h.counts.iter().all(|(id, _)| valid(*id) && ids.insert(*id)) {
                return Err("观看次数数据无效");
            }
        }
        Ok(())
    }
    fn empty() -> Self {
        Self {
            format: FORMAT.into(),
            version: 1,
            source: "android".into(),
            generated: 0,
            follows: None,
            combinations: None,
            layouts: None,
            filter: None,
            history: None,
            appearance: None,
            skipped: 0,
            repeated: 0,
            unverified: HashSet::new(),
        }
    }
    pub fn export(
        c: &Catalog,
        w: &Wall,
        chat: &Preferences,
        take: [bool; 6],
        time: u64,
    ) -> Result<Vec<u8>> {
        if !take.contains(&true) {
            return Err("请至少选择一项备份内容");
        }
        let mut b = Self::empty();
        b.generated = time;
        if take[0] {
            let mut groups = c.groups.clone();
            let mut people: Vec<_> = c
                .entries
                .iter()
                .map(|e| Person {
                    id: e.room.id.to_string(),
                    platform: e.room.platform.clone(),
                    name: plain(&e.room.name, 128),
                    group: c.groups[e.folder].clone(),
                    pinned: e.pinned,
                    special: e.special,
                    note: plain(&e.note, 80),
                    rule: e.rule,
                })
                .collect();
            for item in &c.unavailable {
                if !groups.contains(&item.group) {
                    groups.push(item.group.clone());
                }
                people.push(item.clone());
            }
            b.follows = Some(Roster { groups, people });
        }
        if take[1] {
            b.combinations = Some(c.sets.entries.clone());
        }
        if take[2] {
            let book = &w.layouts;
            let mut items = vec![];
            let defaults = Layouts::default();
            for i in 0..book.len() {
                let pair = book.pair(i);
                if pair.is_some_and(|j| j < i) {
                    continue;
                }
                if i < PRESETS.len() && pair.is_none() && book.freeze(i) == defaults.freeze(i) {
                    continue;
                }
                items.push(LayoutPair {
                    primary: book.freeze(i),
                    pair: pair.map(|j| book.freeze(j)),
                });
            }
            b.layouts = Some(items);
        }
        if take[3] {
            b.filter = Some(chat.filter.clone());
        }
        if take[4] {
            b.history = Some(Past {
                recent: c
                    .history
                    .recent
                    .iter()
                    .map(|v| Recent {
                        id: v.room.id,
                        name: plain(&v.room.name, 128),
                        time: v.time,
                    })
                    .collect(),
                counts: c
                    .entries
                    .iter()
                    .filter(|e| e.room.platform == BILI && e.visits > 0)
                    .map(|e| (e.room.id, e.visits))
                    .collect(),
            });
        }
        if take[5] {
            b.appearance = Some(Appearance {
                light: w.profile.prefs.light,
                scroll: chat.scroll.clone(),
                list: chat.list.clone(),
            });
        }
        b.check()?;
        let data = serde_json::to_vec(&b).map_err(|_| INVALID)?;
        if data.len() > MAX_BYTES {
            Err("导出超过 16 MiB，请分批选择内容")
        } else {
            Ok(data)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Export,
    Open,
    Save,
    Preview,
    Verify,
    Apply,
    Cancel,
    Choose(usize),
    Field(usize, usize),
    Back,
    Page(usize),
}
