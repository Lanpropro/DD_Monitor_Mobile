use pinyin::ToPinyin;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::HashSet,
    fs,
    io::{self, Write},
    path::Path,
};

const FILE: &str = "follows-v1.json";
const MAX_ROOM: usize = 999_999_999_999;
const DEFAULT_GROUP: &str = "默认分组";

#[derive(Debug, PartialEq)]
pub enum RoomInput<'a> {
    Number(usize),
    Short(&'a str),
}

// A share caption may contain numbers unrelated to the room. Accept one explicit
// link, strip its tracking parameters and never forward the original input.
pub fn room_input(text: &str) -> Option<RoomInput<'_>> {
    let text = text.trim();
    if text.is_empty() || text.len() > 4096 {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    // Count bare domains as well as addresses with a scheme.
    if lower.matches("b23.tv/").count() + lower.matches("bilibili.com/").count() > 1 {
        return None;
    }
    let mut links = lower.match_indices("://");
    let link = if let Some((pos, _)) = links.next() {
        if links.next().is_some() {
            return None;
        }
        let prefix = lower[..pos]
            .strip_suffix("https")
            .or_else(|| lower[..pos].strip_suffix("http"))?;
        if prefix.ends_with(|c: char| {
            c.is_ascii_alphanumeric()
                || matches!(
                    c,
                    ':' | '/' | '=' | '@' | '?' | '.' | '%' | '\\' | '+' | '-'
                )
        }) {
            return None;
        }
        text[prefix.len()..]
            .split(|c: char| c.is_whitespace() || "，。！；、）】》」〉”’'\"<>,;)]".contains(c))
            .next()?
    } else {
        text
    };
    let clean = link.split(['?', '#']).next()?;
    let path = clean.split_once("://").map_or(clean, |(_, path)| path);
    if let Some((host, key)) = path.split_once('/') {
        if host.eq_ignore_ascii_case("b23.tv") {
            let key = key.trim_end_matches('/');
            if (1..=32).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Some(RoomInput::Short(key));
            }
            return None;
        }
    }
    if clean != link && !path.contains('/') {
        return None;
    }
    parse_room(clean).map(RoomInput::Number)
}

// Parse only the ID. No link supplied by the user or a redirect is opened directly.
pub fn parse_room(text: &str) -> Option<usize> {
    let text = text.trim().to_ascii_lowercase();
    let number = if text.bytes().all(|b| b.is_ascii_digit()) {
        text.as_str()
    } else {
        let url = text
            .strip_prefix("https://")
            .or_else(|| text.strip_prefix("http://"))
            .unwrap_or(&text);
        let (host, path) = url.split_once('/')?;
        let path = path.split(['?', '#']).next()?.trim_end_matches('/');
        match host {
            "live.bilibili.com" | "m.live.bilibili.com" => path
                .strip_prefix("blanc/")
                .or_else(|| path.strip_prefix("h5/"))
                .unwrap_or(path),
            "m.bilibili.com" => path.strip_prefix("live/")?,
            _ => return None,
        }
    };
    if !(1..=12).contains(&number.len()) || !number.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    number.parse().ok().filter(|id| *id > 0)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub platform: String,
    pub id: usize,
    pub alias: usize,
    pub uid: usize,
    pub name: String,
    pub title: String,
    pub avatar: String,
    pub cover: String,
    pub live: Option<bool>,
    pub started: u64,
    pub updated: u64,
}

impl Room {
    pub(crate) fn valid(&self) -> bool {
        (1..=MAX_ROOM).contains(&self.id)
            && self.alias <= MAX_ROOM
            && !self.platform.trim().is_empty()
            && !self.name.trim().is_empty()
    }

    pub(crate) fn clean_images(&mut self) {
        for url in [&mut self.avatar, &mut self.cover] {
            if let Some(pos) = url.find(['?', '#']) {
                url.truncate(pos);
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub room: Room,
    pub folder: usize,
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rank: Option<usize>,
    pub special: bool,
    pub note: String,
    pub visits: u64,
    #[serde(default)]
    pub(crate) score: crate::history::frequent::Score,
    #[serde(default)]
    pub rule: crate::monitor::Rule,
    // Derived only when the record changes. No transliteration on scroll or per keystroke.
    #[serde(skip)]
    search: String,
}

impl Entry {
    fn reindex(&mut self) {
        self.room.clean_images();
        self.search.clear();
        for field in [&self.room.name, &self.note, &self.room.title] {
            let mut initials = String::new();
            for ch in field.chars() {
                if let Some(py) = ch.to_pinyin() {
                    let plain = py.plain();
                    self.search.push_str(plain);
                    if let Some(first) = plain.chars().next() {
                        initials.push(first);
                    }
                } else if ch.is_alphanumeric() {
                    self.search.push(ch.to_ascii_lowercase());
                    initials.push(ch.to_ascii_lowercase());
                }
            }
            self.search.push('\n');
            self.search.push_str(&initials);
            self.search.push('\n');
            self.search.push_str(&field.to_lowercase());
            self.search.push('\n');
        }
        self.search.push_str(&self.room.id.to_string());
        if self.room.alias != 0 {
            self.search.push('\n');
            self.search.push_str(&self.room.alias.to_string());
        }
    }

    pub fn matches(&self, query: &str) -> bool {
        self.search.contains(&query.trim().to_lowercase())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    Cover,
    Compact,
    Avatar,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Group {
    All,
    Folder(usize),
    Special,
    Frequent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    All,
    Live,
    Offline,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Custom,
    Live,
    Frequent,
    Offline,
    Imported,
    // Older rosters stored a single sort for every folder.
    Added,
    Name,
    Started,
    Duration,
    Frequency,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Catalog {
    version: u32,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub history: crate::history::History,
    #[serde(default)]
    pub settings: crate::monitor::Settings,
    #[serde(default)]
    pub sets: crate::combinations::Library,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unavailable: Vec<crate::transfer::Person>,
    pub groups: Vec<String>,
    pub view: View,
    pub columns: usize,
    pub details: bool,
    #[serde(default)]
    pub hide_avatar: bool,
    #[serde(default)]
    pub show_identity: bool,
    pub group: Group,
    pub status: Status,
    pub sort: Sort,
    #[serde(default)]
    folder_sort: std::collections::BTreeMap<String, Sort>,
    #[serde(default)]
    pub hide_platform: bool,
    pub platform: String,
    pub picker_live: bool,
}

impl Default for Catalog {
    fn default() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
            history: Default::default(),
            settings: Default::default(),
            sets: Default::default(),
            unavailable: Vec::new(),
            groups: vec![DEFAULT_GROUP.to_owned()],
            view: View::Cover,
            columns: 0,
            details: true,
            hide_avatar: false,
            show_identity: false,
            group: Group::All,
            status: Status::All,
            sort: Sort::Custom,
            folder_sort: Default::default(),
            hide_platform: false,
            platform: String::new(),
            picker_live: false,
        }
    }
}

impl Catalog {
    pub fn index(&self, platform: &str, id: usize) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.room.platform == platform && e.room.id == id)
    }

    // The bool indicates a new record. An existing canonical ID never moves on import.
    pub fn add(&mut self, room: Room, folder: usize) -> Option<(usize, bool)> {
        if !room.valid() || folder >= self.groups.len() {
            return None;
        }
        if let Some(index) = self.index(&room.platform, room.id) {
            return Some((index, false));
        }
        Some((self.append(room, folder), true))
    }

    // Bulk imports check all names and keys and build their own index before insertion.
    pub(crate) fn append(&mut self, room: Room, folder: usize) -> usize {
        let mut entry = Entry {
            room,
            folder,
            special: false,
            pinned: false,
            rank: None,
            note: String::new(),
            visits: 0,
            score: Default::default(),
            rule: Default::default(),
            search: String::new(),
        };
        entry.reindex();
        self.entries.push(entry);
        self.entries.len() - 1
    }

    pub fn refresh(&mut self, mut room: Room) -> bool {
        let Some(index) = self.index(&room.platform, room.id) else {
            return false;
        };
        let entry = &mut self.entries[index];
        if !room.valid()
            || room.updated < entry.room.updated
            || (entry.room.uid != 0 && entry.room.uid != room.uid)
        {
            return false;
        }
        if room.alias == 0 {
            room.alias = entry.room.alias;
        }
        if room.avatar.is_empty() {
            room.avatar.clone_from(&entry.room.avatar);
        }
        if room.cover.is_empty() {
            room.cover.clone_from(&entry.room.cover);
        }
        entry.room = room;
        entry.reindex();
        true
    }

    pub fn add_group(&mut self, name: &str) -> Option<usize> {
        let name = name.trim();
        if !(1..=20).contains(&name.chars().count())
            || self.groups.iter().any(|g| g == name)
            || matches!(name, "全部" | "经常观看" | "特别关注")
        {
            return None;
        }
        self.groups.push(name.to_owned());
        Some(self.groups.len() - 1)
    }

    pub fn rename_group(&mut self, folder: usize, name: &str) -> bool {
        let name = name.trim();
        if folder == 0
            || folder >= self.groups.len()
            || !(1..=20).contains(&name.chars().count())
            || self
                .groups
                .iter()
                .enumerate()
                .any(|(i, n)| i != folder && n == name)
            || matches!(name, "全部" | "特别关注" | "经常观看")
        {
            return false;
        }
        let old = std::mem::replace(&mut self.groups[folder], name.to_owned());
        if let Some(sort) = self.folder_sort.remove(&old) {
            self.folder_sort.insert(name.to_owned(), sort);
        }
        true
    }

    pub fn delete_group(&mut self, folder: usize) -> bool {
        if folder == 0 || folder >= self.groups.len() {
            return false;
        }
        let remap = |old: usize| {
            if old == folder {
                0
            } else {
                old - usize::from(old > folder)
            }
        };
        for entry in &mut self.entries {
            if entry.folder == folder {
                entry.rank = None;
            }
            entry.folder = remap(entry.folder);
        }
        if let Group::Folder(id) = self.group {
            self.group = Group::Folder(remap(id));
        }
        self.folder_sort.remove(&self.groups.remove(folder));
        true
    }

    pub fn move_to(&mut self, indices: &[usize], folder: usize) -> bool {
        if folder >= self.groups.len() || indices.iter().any(|&i| i >= self.entries.len()) {
            return false;
        }
        for &i in indices {
            if self.entries[i].folder != folder {
                self.entries[i].rank = None;
            }
            self.entries[i].folder = folder;
        }
        true
    }

    pub fn remove(&mut self, indices: &[usize]) {
        let mut selected = indices.to_vec();
        selected.sort_unstable();
        selected.dedup();
        for i in selected.into_iter().rev() {
            if i < self.entries.len() {
                self.entries.remove(i);
            }
        }
    }

    pub fn set_note(&mut self, index: usize, text: &str) {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.note = text.trim().chars().take(80).collect();
            entry.reindex();
        }
    }

    pub fn visit(&mut self, platform: &str, id: usize) {
        if let Some(index) = self.index(platform, id) {
            let entry = &mut self.entries[index];
            entry.visits = entry.visits.saturating_add(1);
        }
    }

    pub fn has_platform_filter(&self) -> bool {
        !self.platform.is_empty()
            || self.entries.first().is_some_and(|first| {
                self.entries
                    .iter()
                    .any(|e| e.room.platform != first.room.platform)
            })
    }

    pub fn filtered(&self, query: &str) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        let mut indices: Vec<_> = (0..self.entries.len())
            .filter(|&i| {
                let e = &self.entries[i];
                let group_ok = match self.group {
                    Group::All => true,
                    Group::Folder(folder) => e.folder == folder,
                    Group::Special => e.special,
                    Group::Frequent => e.visits > 0,
                };
                let status_ok = match self.status {
                    Status::All => true,
                    Status::Live => e.room.live == Some(true),
                    Status::Offline => e.room.live == Some(false),
                    Status::Unknown => e.room.live.is_none(),
                };
                group_ok
                    && status_ok
                    && (self.platform.is_empty() || e.room.platform == self.platform)
                    && e.search.contains(&query)
            })
            .collect();
        indices.sort_by_key(|&i| self.entries[i].folder);
        for group in indices.chunk_by_mut(|&a, &b| self.entries[a].folder == self.entries[b].folder)
        {
            self.order_group(group);
        }
        indices
    }

    pub fn folder_sort(&self, folder: usize) -> Sort {
        self.folder_sort
            .get(&self.groups[folder])
            .copied()
            .unwrap_or(self.sort)
    }

    pub fn set_sort(&mut self, folder: usize, sort: Sort) {
        self.folder_sort.insert(self.groups[folder].clone(), sort);
    }

    fn order_group(&self, ids: &mut [usize]) {
        let Some(&first) = ids.first() else { return };
        let entry = |i: usize| &self.entries[i];
        let mode = self.folder_sort(entry(first).folder);
        // Import order is the immutable entry index. Ties in other modes follow custom order.
        ids.sort_by_key(|&i| (!entry(i).pinned, entry(i).rank.unwrap_or(usize::MAX), i));
        let start = ids.partition_point(|&i| entry(i).pinned);
        let rest = &mut ids[start..];
        match mode {
            Sort::Custom => (),
            Sort::Imported => rest.sort_unstable(),
            Sort::Live => rest.sort_by_key(|&i| entry(i).room.live != Some(true)),
            Sort::Offline => rest.sort_by_key(|&i| entry(i).room.live != Some(false)),
            Sort::Frequent => rest.sort_by(|&a, &b| {
                let (a, b) = (entry(a), entry(b));
                (a.room.live != Some(true))
                    .cmp(&(b.room.live != Some(true)))
                    .then_with(|| b.score.displayed.total_cmp(&a.score.displayed))
            }),
            Sort::Added => rest.sort_by_key(|&i| Reverse(i)),
            Sort::Name => rest.sort_by_cached_key(|&i| entry(i).room.name.to_lowercase()),
            Sort::Frequency => rest.sort_by_key(|&i| Reverse(entry(i).visits)),
            Sort::Started | Sort::Duration => rest.sort_by_key(|&i| {
                let room = &entry(i).room;
                if room.live != Some(true) || room.started == 0 {
                    (true, 0)
                } else if mode == Sort::Started {
                    (false, u64::MAX - room.started)
                } else {
                    (false, room.started)
                }
            }),
        }
    }

    pub fn can_reorder(&self, from: usize, to: usize) -> bool {
        matches!((self.entries.get(from),self.entries.get(to)),(Some(a),Some(b)) if a.folder==b.folder && a.pinned==b.pinned)
    }

    // Include hidden members so a drag in filtered results never drops the other ranks.
    pub fn fix_order(&mut self, folder: usize, movement: Option<(usize, usize)>) {
        let mut ids: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| (e.folder == folder).then_some(i))
            .collect();
        self.order_group(&mut ids);
        if let Some((from, to)) = movement {
            if from == to || !self.can_reorder(from, to) || self.entries[from].folder != folder {
                return;
            }
            let a = ids.iter().position(|&i| i == from).unwrap();
            let b = ids.iter().position(|&i| i == to).unwrap();
            ids.remove(a);
            ids.insert(b, from);
        }
        for (rank, i) in ids.into_iter().enumerate() {
            self.entries[i].rank = Some(rank);
        }
        self.set_sort(folder, Sort::Custom);
    }

    pub(crate) fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        let mut names = HashSet::new();
        self.version == 1
            && self.history.valid()
            && self.settings.valid()
            && self.sets.valid()
            && self
                .unavailable
                .iter()
                .all(|p| p.platform != crate::following::BILI && p.valid())
            && self.columns <= 12
            && self
                .groups
                .first()
                .is_some_and(|name| name == DEFAULT_GROUP)
            && self.groups.iter().all(|name| {
                (1..=20).contains(&name.trim().chars().count()) && names.insert(name.trim())
            })
            && !matches!(self.group, Group::Folder(i) if i >= self.groups.len())
            && self.entries.iter().all(|entry| {
                entry.room.valid()
                    && entry.rule.play.valid()
                    && entry.folder < self.groups.len()
                    && entry.note.chars().count() <= 80
                    && keys.insert((&entry.room.platform, entry.room.id))
            })
    }
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid local follows")
}

pub fn load(dir: &Path) -> io::Result<Catalog> {
    let path = dir.join(FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Catalog::default()),
        Err(e) => return Err(e),
    };
    match serde_json::from_slice::<Catalog>(&bytes) {
        Ok(mut catalog) if catalog.valid() => {
            for entry in &mut catalog.entries {
                entry.reindex();
            }
            for v in &mut catalog.history.recent {
                v.room.clean_images()
            }
            // Preserve the old newest-first display as the starting manual order.
            if catalog.sort == Sort::Added {
                let len = catalog.entries.len();
                for (i, e) in catalog.entries.iter_mut().enumerate() {
                    e.rank.get_or_insert(len - 1 - i);
                }
                catalog.sort = Sort::Custom;
            }
            catalog.refresh_scores();
            Ok(catalog)
        }
        _ => {
            let backup = dir.join("follows-v1.rejected");
            if !backup.exists() {
                fs::copy(path, backup)?;
            }
            Err(invalid())
        }
    }
}

pub fn save(dir: &Path, catalog: &Catalog) -> io::Result<()> {
    if !catalog.valid() {
        return Err(invalid());
    }
    fs::create_dir_all(dir)?;
    let pending = dir.join("follows-v1.tmp");
    let mut file = fs::File::create(&pending)?;
    file.write_all(&serde_json::to_vec(catalog)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(pending, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: usize) -> Room {
        Room {
            platform: "bilibili".to_owned(),
            id,
            name: "海岸放映室".to_owned(),
            title: "日落时分".to_owned(),
            updated: 100,
            ..Room::default()
        }
    }

    #[test]
    fn only_accepts_numeric_rooms_or_explicit_live_links() {
        for text in [
            " 00055 ",
            "live.bilibili.com/55",
            "https://live.bilibili.com/blanc/55/?from=share#test",
            "HTTP://M.LIVE.BILIBILI.COM/55",
            "https://m.bilibili.com/live/55",
        ] {
            assert_eq!(parse_room(text), Some(55), "{text}");
        }
        assert_eq!(parse_room("999999999999"), Some(MAX_ROOM));
        for text in [
            "",
            "0",
            "-55",
            "+55",
            "1234567890123",
            "55abc",
            "https://live.bilibili.com.example.org/55",
            "https://live.bilibili.com@other.host/55",
            "https://live.bilibili.com/55/66",
            "https://www.bilibili.com/video/55",
            "https://b23.tv/abc",
        ] {
            assert_eq!(parse_room(text), None, "{text}");
        }
    }

    #[test]
    fn share_caption_ignores_titles_tracking_and_arbitrary_hosts() {
        use RoomInput::*;
        for input in [
            "【今晚 8 点】来直播间看！https://live.bilibili.com/55?share_id=123",
            "直播中：HTTP://M.BILIBILI.COM/live/55，快来围观",
            "https://live.bilibili.com/h5/55/。\n",
            "55",
            "live.bilibili.com/55#view",
        ] {
            assert_eq!(room_input(input), Some(Number(55)), "{input}");
        }
        for input in [
            "分享 https://b23.tv/AbC123?source=app",
            "B23.tv/AbC123",
            "【现场】https://b23.tv/AbC123",
        ] {
            assert_eq!(room_input(input), Some(Short("AbC123")));
        }
        for input in [
            "0",
            "来 55 看直播",
            "55?x",
            "https://b23.tv/AbC.123",
            "https://b23.tv/a/b",
            "https://b23.tv/test%2Ffoo",
            "javascript:https://b23.tv/test",
            "live.bilibili.com/55 https://b23.tv/test",
            "https://b23.tv/test b23.tv/other",
            "https://b23.tv@another.example/abc",
            "ftp://live.bilibili.com/55",
            "https://www.bilibili.com/video/abc",
            "https://other.example/?to=https://live.bilibili.com/55",
            "myschemehttps://b23.tv/Abc",
            "https://live.bilibili.com/55 https://b23.tv/abc",
            "https://b23.tv/123456789012345678901234567890123",
        ] {
            assert!(room_input(input).is_none(), "{input}");
        }
    }

    #[test]
    fn canonical_duplicate_keeps_folder_while_other_platform_is_distinct() {
        let mut c = Catalog::default();
        let g = c.add_group(" 朋友 ").unwrap();
        assert!(c.add_group("朋友").is_none());
        let mut r = room(21144080);
        r.alias = 55;
        assert_eq!(c.add(r.clone(), g), Some((0, true)));
        assert_eq!(c.add(room(r.id), 0), Some((0, false)));
        r.platform = "other".into();
        assert_eq!(c.add(r, 0), Some((1, true)));
        assert_eq!(c.entries[0].folder, g);
        assert_eq!(c.filtered("海岸"), vec![1, 0]);
        c.platform = "bilibili".into();
        c.group = Group::Folder(g);
        c.set_note(0, "星空");
        for view in [View::Cover, View::Compact, View::Avatar, View::List] {
            c.view = view;
            for q in [
                "海岸", "haian", "HAFYS", "星空", "xk", "日落", "riluo", "55", "21144080",
            ] {
                assert_eq!(c.filtered(q), vec![0], "{q}");
            }
        }
        c.set_note(0, "");
        assert!(c.filtered("星空").is_empty());
    }

    #[test]
    fn unknown_stays_separate_and_failed_or_stale_refresh_preserves_last_result() {
        let mut c = Catalog::default();
        c.add(room(1), 0);
        let mut r = room(2);
        r.live = Some(false);
        r.alias = 77;
        c.add(r.clone(), 0);
        c.status = Status::Unknown;
        assert_eq!(c.filtered(""), vec![0]);
        c.status = Status::Offline;
        assert_eq!(c.filtered(""), vec![1]);
        let mut newer = r.clone();
        newer.name = "新名字".into();
        newer.live = Some(true);
        newer.updated = 101;
        newer.alias = 0;
        assert!(c.refresh(newer));
        assert!(!c.refresh(r.clone()));
        r.updated = 102;
        r.name.clear();
        assert!(!c.refresh(r));
        assert_eq!(c.entries[1].room.updated, 101);
        assert!(c.entries[1].matches("77"));
        c.status = Status::Live;
        assert_eq!(c.filtered("新名字"), vec![1]);
        assert!(c.filtered("海岸").is_empty());
    }

    #[test]
    fn status_batch_preserves_images_and_checks_streamer_identity() {
        let mut c = Catalog::default();
        let mut original = room(42);
        original.uid = 100;
        original.avatar = "face.jpg".into();
        original.cover = "cover.jpg".into();
        c.add(original, 0);
        let mut update = room(42);
        update.live = Some(true);
        update.uid = 101;
        assert!(!c.refresh(update.clone()));
        update.uid = 100;
        update.avatar.clear();
        update.cover.clear();
        assert!(c.refresh(update));
        let r = &c.entries[0].room;
        assert_eq!(r.live, Some(true));
        assert_eq!(r.avatar, "face.jpg");
        assert_eq!(r.cover, "cover.jpg");
    }

    #[test]
    fn filters_overlap_without_copying_members_and_bulk_edits_are_stable() {
        let mut c = Catalog::default();
        let a = c.add_group("甲").unwrap();
        let b = c.add_group("乙").unwrap();
        for id in 1..=3 {
            c.add(room(id), a);
        }
        c.entries[1].special = true;
        c.visit("bilibili", 2);
        assert!(!c.move_to(&[1, 3], b));
        assert_eq!(c.entries[1].folder, a);
        assert!(c.move_to(&[1], b));
        for g in [Group::Special, Group::Frequent, Group::Folder(b)] {
            c.group = g;
            assert_eq!(c.filtered(""), vec![1]);
        }
        assert!(c.delete_group(a));
        assert_eq!(c.entries[1].folder, 1);
        assert_eq!(c.entries[0].folder, 0);
        assert_eq!(c.group, Group::Folder(1));
        assert!(!c.delete_group(0));
        c.remove(&[2, 0, 2]);
        assert_eq!(c.entries.len(), 1);
        assert_eq!(c.entries[0].room.id, 2);
    }

    #[test]
    fn desktop_folder_modes_drag_and_freeze_are_independent() {
        let mut c = Catalog::default();
        let other = c.add_group("游戏").unwrap();
        for id in 1..=5 {
            c.add(room(id), if id == 5 { other } else { 0 });
        }
        for (e, (name, live, visits)) in c.entries.iter_mut().zip([
            ("B", Some(false), 8),
            ("D", Some(true), 1),
            ("C", Some(true), 2),
            ("A", None, 0),
        ]) {
            e.room.name = name.into();
            e.room.live = live;
            e.score.displayed = visits as f64;
            e.visits = 10 - visits;
        }
        c.set_sort(other, Sort::Name);
        for (mode, expected) in [
            (Sort::Live, [1, 2, 0, 3, 4]),
            (Sort::Frequent, [2, 1, 0, 3, 4]),
            (Sort::Offline, [0, 1, 2, 3, 4]),
            (Sort::Name, [3, 0, 2, 1, 4]),
        ] {
            c.set_sort(0, mode);
            assert_eq!(c.filtered(""), expected);
        }
        c.fix_order(0, None);
        c.fix_order(0, Some((3, 2)));
        assert_eq!(c.filtered(""), [0, 2, 3, 1, 4]);
        c.set_sort(0, Sort::Imported);
        assert_eq!(c.filtered(""), [0, 1, 2, 3, 4]);
        c.set_sort(0, Sort::Custom);
        c.entries[1].pinned = true;
        c.fix_order(0, Some((3, 1)));
        c.fix_order(0, Some((0, 4)));
        assert_eq!(c.filtered(""), [1, 0, 2, 3, 4]);
        assert_eq!(c.folder_sort(other), Sort::Name);
        let restored: Catalog = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(restored.filtered(""), c.filtered(""));
        c.delete_group(other);
        let recreated = c.add_group("游戏").unwrap();
        assert_eq!(c.folder_sort(recreated), Sort::Custom);
    }
    #[test]
    fn sorting_orders_live_starts_duration_and_visits_without_rearranging_records() {
        let mut c = Catalog::default();
        for (id, name, start) in [(1, "B", 10), (2, "C", 20), (3, "A", 0)] {
            let mut r = room(id);
            r.name = name.into();
            r.started = start;
            r.live = Some(start > 0);
            c.add(r, 0);
        }
        c.visit("bilibili", 3);
        c.visit("bilibili", 2);
        c.visit("bilibili", 3);
        for (sort, indices) in [
            (Sort::Name, [2, 0, 1]),
            (Sort::Started, [1, 0, 2]),
            (Sort::Duration, [0, 1, 2]),
            (Sort::Frequency, [2, 1, 0]),
        ] {
            c.sort = sort;
            assert_eq!(c.filtered(""), indices);
            assert_eq!(c.entries[0].room.id, 1);
        }
        c.entries[0].pinned = true;
        assert_eq!(c.filtered(""), vec![0, 2, 1]);
    }

    #[test]
    fn reads_05_roster_and_preserves_membership_after_next_save() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("ddm-upgrade-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let path = dir.join(FILE);
        // Use the 0.5 schema verbatim. Do not create this fixture with the current serializer.
        let old = r#"{
            "version":1,"groups":["默认分组","赛场"],"view":"List","columns":3,
            "details":true,"group":{"Folder":1},"status":"Live","sort":"Frequency",
            "platform":"bilibili","picker_live":true,"entries":[{
                "room":{"platform":"bilibili","id":123,"alias":0,"uid":456,
                        "name":"海岸","title":"日落","avatar":"","cover":"",
                        "live":true,"started":1,"updated":2},
                "folder":1,"pinned":true,"special":true,"note":"星空","visits":7
            }]
        }"#;
        fs::write(&path, old)?;
        let original = load(&dir)?;
        assert_eq!(fs::read_to_string(&path)?, old);
        save(&dir, &original)?;
        let upgraded = load(&dir)?;
        for c in [&original, &upgraded] {
            assert_eq!(c.filtered("xingkong"), vec![0]);
            assert_eq!(c.group, Group::Folder(1));
            assert_eq!(c.groups[1], "赛场");
            assert_eq!(c.view, View::List);
            assert!(c.picker_live && c.details && c.columns == 3);
            assert!(!c.hide_avatar && !c.show_identity);
            let e = &c.entries[0];
            assert!(e.special && e.pinned && e.folder == 1 && e.visits == 7);
            assert_eq!(e.rule, Default::default());
            assert!(c.history.recent.is_empty() && c.sets.entries.is_empty());
            assert!(c.unavailable.is_empty());
        }
        fs::remove_file(path)?;
        fs::remove_dir(dir)
    }

    #[test]
    fn validates_and_recovers_only_committed_follows() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("ddm-catalog-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let mut c = load(&dir)?;
        let mut r = room(77);
        r.avatar = "https://example.test/avatar?token=test".into();
        c.add(r, 0);
        c.set_note(0, "星空");
        c.picker_live = true;
        c.view = View::List;
        c.sort = Sort::Added;
        save(&dir, &c)?;
        let path = dir.join(FILE);
        let bytes = fs::read_to_string(&path)?;
        assert!(!bytes.contains("token") && !bytes.contains("xingkong"));
        fs::write(dir.join("follows-v1.tmp"), "{")?;
        let mut after = load(&dir)?;
        assert_eq!(after.folder_sort(0), Sort::Custom);
        assert_eq!(after.entries[0].rank, Some(0));
        assert!(after.picker_live && after.view == View::List);
        assert_eq!(after.filtered("xingkong"), vec![0]);
        after.entries.push(after.entries[0].clone());
        assert!(save(&dir, &after).is_err());
        assert_eq!(fs::read_to_string(&path)?, bytes);
        fs::write(&path, "broken")?;
        assert!(load(&dir).is_err());
        save(&dir, &c)?;
        assert_eq!(fs::read(dir.join("follows-v1.rejected"))?, b"broken");
        fs::remove_file(dir.join("follows-v1.rejected"))?;
        fs::remove_file(path)?;
        fs::remove_dir(dir)
    }
}
