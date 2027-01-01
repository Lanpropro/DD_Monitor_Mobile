use crate::{
    catalog::{self, Catalog, Group, Room, Sort, Status},
    model::Wall,
    placement::{canonical, Plan, Target},
};
use std::collections::{HashMap, HashSet, VecDeque};

pub const BILI: &str = "bilibili";
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Search,
    PickerSearch,
    Room,
    Direct,
    Folder,
    Note(usize),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Panel {
    Picker,
    Loading,
    Candidate,
    Details(usize),
    Monitor(usize),
    MonitorBatch,
    Place,
    Replace(Target),
    Batch,
    Assign(usize),
    Groups,
    Move,
    Remove,
    Delete(usize),
    Error,
    RetryRoom,
    Locate(usize),
    ClearHistory,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FollowAction {
    Recent(usize),
    OnWall(usize),
    PauseHistory,
    ClearHistory,
    Add,
    Import,
    ToggleFilters,
    WatchCandidate,
    Open(Panel),
    Prompt(Input),
    Refresh,
    Retry,
    Reset,
    ClearSearch,
    Group(Group),
    Status(Status),
    ToggleSort(usize),
    Sort(usize, Sort),
    Freeze(usize),
    Platform(Option<usize>),
    ClearFilters,
    PlatformIcon,
    Display,
    Columns(usize),
    Avatar,
    Identity,
    Details,
    Folder(usize),
    Special(usize),
    Pin(usize),
    Manage,
    Pick(usize),
    InPlace(usize),
    PickerLive,
    Full,
    CancelTarget,
    Place(usize),
    Confirm,
    Preview,
    Omit(usize),
    Clear,
    Find(usize),
    Layout,
    MoveOne(usize),
    RemoveOne(usize),
    CommitRemove,
    CommitDelete(usize),
    Dismiss,
}
pub enum Request {
    Text(Input),
    Lookup(usize, bool),
    Short(bool),
    Refresh(Vec<usize>),
    History(usize),
    VerifyImport(Vec<usize>),
}
#[derive(Debug, PartialEq)]
pub struct CoverRow {
    pub heading: Option<String>,
    pub ids: Vec<usize>,
}

#[derive(Default)]
pub struct Following {
    pub data: Catalog,
    pub query: String,
    pub picker_query: String,
    held_picker: Option<Vec<usize>>,
    pub visible: Vec<usize>,
    pub filters_open: bool,
    pub sort_open: Option<usize>,
    pub multi: bool,
    pub selected: Vec<usize>,
    pub panel: Option<Panel>,
    pub target: Option<Target>,
    pub candidate: Option<Room>,
    pub direct: bool,
    pub folder: usize,
    pub plan: Option<Plan>,
    pub scroll_to: Option<usize>,
    pub message: String,
    pub failed: HashSet<usize>,
    pub requests: HashMap<usize, Request>,
    pub queued: VecDeque<usize>,
    pub visited: HashSet<usize>,
    pub(crate) watching: crate::history::frequent::Watching,
    // Room cards resolved for a temporary watch are not a persisted follow.
    transient: HashMap<usize, Room>,
    pub foreground: bool,
    pub unreadable: bool,
    pub unsaved: bool,
    token: usize,
}
impl Following {
    pub fn new(dir: Option<&std::path::Path>) -> Self {
        let mut state = Self {
            foreground: true,
            ..Self::default()
        };
        if let Some(dir) = dir {
            match catalog::load(dir) {
                Ok(data) => state.data = data,
                Err(_) => {
                    state.unreadable = true;
                    state.message = "关注文件读取失败，原文件已保留。请重试".into()
                }
            }
        }
        state.filter();
        state
    }
    pub fn save(&mut self, dir: Option<&std::path::Path>) {
        if self.unreadable {
            return;
        }
        self.unsaved = dir.is_none_or(|d| catalog::save(d, &self.data).is_err());
        if self.unsaved {
            self.message = "保存失败，请检查可用空间后重试".into()
        }
    }
    pub fn request(&mut self, kind: Request) -> usize {
        self.token = self.token % 2_000_000_000 + 1;
        self.requests.insert(self.token, kind);
        self.token
    }
    // Preserve catalog order inside each folder, including pinned entries.
    pub fn cover_rows(&self, ids: &[usize], columns: usize) -> Vec<CoverRow> {
        let mut groups = vec![Vec::new(); self.data.groups.len()];
        for &id in ids {
            groups[self.data.entries[id].folder].push(id);
        }
        let mut rows = Vec::new();
        for (folder, group) in groups.into_iter().enumerate() {
            for (n, row) in group.chunks(columns).enumerate() {
                rows.push(CoverRow {
                    heading: (n == 0)
                        .then(|| format!("{}  ·  {}", self.data.groups[folder], group.len())),
                    ids: row.to_vec(),
                });
            }
        }
        rows
    }
    pub fn filter(&mut self) {
        self.visible = self.data.filtered(&self.query)
    }
    pub fn clear_search(&mut self) {
        self.query.clear();
        self.filter()
    }
    pub fn clear_filters(&mut self) {
        self.data.status = Status::All;
        self.data.platform.clear();
    }
    pub fn reset(&mut self) {
        self.data.group = Group::All;
        self.clear_filters();
        self.clear_search()
    }
    pub fn locate(&mut self, i: usize) {
        if !self.visible.contains(&i) {
            self.reset()
        }
        self.scroll_to = Some(i)
    }
    pub fn cancel_input(&mut self) {
        self.release_picker();
        self.requests.retain(|_, r| {
            !matches!(
                r,
                Request::Lookup(..) | Request::Short(_) | Request::Text(_)
            )
        });
        self.candidate = None;
        self.direct = false;
        self.plan = None;
        self.panel = None;
    }
    pub fn cancel_target(&mut self) {
        self.cancel_input();
        self.target = None;
        self.picker_query.clear()
    }
    pub fn toggle(&mut self, i: usize) {
        if i >= self.data.entries.len() {
            return;
        }
        if let Some(n) = self.selected.iter().position(|v| *v == i) {
            self.selected.remove(n);
        } else {
            self.selected.push(i)
        }
    }
    pub fn clear(&mut self) {
        self.selected.clear();
        self.multi = false;
    }
    pub fn plan(&mut self, wall: &Wall) {
        let ids: Vec<_> = self
            .selected
            .iter()
            .map(|&i| {
                let r = &self.data.entries[i].room;
                if r.platform == BILI {
                    r.id
                } else {
                    0
                }
            })
            .collect();
        self.plan = Some(wall.plan(&ids))
    }
    pub fn available(&self, wall: &Wall, i: usize) -> bool {
        let r = &self.data.entries[i].room;
        r.platform == BILI && wall.room_slot(r.id).is_none()
    }
    pub fn hold_picker(&mut self, wall: &Wall) {
        if self.panel == Some(Panel::Picker) {
            self.held_picker = Some(self.picker(wall));
        }
    }
    pub fn release_picker(&mut self) {
        self.held_picker = None;
    }
    pub fn picker(&self, wall: &Wall) -> Vec<usize> {
        if let Some(ids) = &self.held_picker {
            return ids.clone();
        }
        let mut ids: Vec<_> = self
            .data
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                (self.available(wall, i)
                    && (!self.data.picker_live || e.room.live == Some(true))
                    && e.matches(&self.picker_query))
                .then_some(i)
            })
            .collect();
        ids.sort_by_key(|&i| {
            let e = &self.data.entries[i];
            (e.folder, !e.special, e.room.live != Some(true))
        });
        ids
    }
    pub fn target_valid(&self, wall: &Wall) -> bool {
        let Some(t) = self.target else { return true };
        wall.in_place(t.slot) == Some(t)
    }
    pub fn original(&self, wall: &Wall) -> Option<usize> {
        self.target
            .and_then(|t| wall.slots[t.slot]?.live)
            .map(canonical)
    }
    pub fn lookup(&self, id: usize) -> Option<&Room> {
        self.data
            .index(BILI, canonical(id))
            .map(|i| &self.data.entries[i].room)
    }
    pub fn viewing(&self, id: usize) -> Option<&Room> {
        let id = canonical(id);
        self.lookup(id)
            .or_else(|| self.transient.get(&id))
            .or_else(|| self.data.history.get(id))
    }
    pub fn remember_direct(&mut self, room: Room) {
        if room.platform == BILI && room.valid() && self.lookup(room.id).is_none() {
            self.transient.insert(room.id, room);
        }
    }
    pub fn retain_wall(&mut self, wall: &Wall) {
        self.watching.retain(&self.data, wall);
        self.visited.retain(|id| wall.room_slot(*id).is_some());
        self.transient.retain(|id, _| wall.room_slot(*id).is_some());
    }
    pub fn first_frame(&mut self, id: usize, time: u64) -> bool {
        let id = canonical(id);
        if self.unreadable || !self.visited.insert(id) || !self.data.record(id, time) {
            return false;
        }
        if let Some(room) = self.transient.get(&id) {
            self.data.history.update(room.clone());
        }
        true
    }
    pub fn queue_refresh(&mut self) {
        if self.pending() != 0 {
            return;
        }
        self.queued = self
            .data
            .entries
            .iter()
            .filter_map(|e| (e.room.platform == BILI).then_some(e.room.id))
            .collect()
    }
    pub fn pending(&self) -> usize {
        self.queued.len()
            + self
                .requests
                .values()
                .map(|r| match r {
                    Request::Refresh(ids) => ids.len(),
                    _ => 0,
                })
                .sum::<usize>()
    }
    pub fn next_refresh(&mut self) -> Option<(usize, Vec<usize>)> {
        if !self.foreground || self.queued.is_empty() || self.pending() != self.queued.len() {
            return None;
        }
        let ids: Vec<_> = self.queued.drain(..self.queued.len().min(50)).collect();
        Some((self.request(Request::Refresh(ids.clone())), ids))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_watch_keeps_verified_title_without_following_or_forcing_history() {
        let mut f = Following::new(None);
        let mut wall = Wall::default();
        let room = Room {
            id: 121,
            uid: 300,
            platform: BILI.into(),
            name: "临时主播".into(),
            ..Default::default()
        };
        wall.place_live(wall.target(1).unwrap(), room.id).unwrap();
        f.remember_direct(room.clone());
        f.retain_wall(&wall);
        assert_eq!(f.viewing(121), Some(&room));
        assert!(f.lookup(121).is_none() && f.data.history.recent.is_empty());
        assert!(f.first_frame(121, 100));
        assert_eq!(f.data.history.get(121), Some(&room));
        f.data.clear_history();
        wall.swap(1, 2);
        f.retain_wall(&wall);
        assert_eq!(f.viewing(121), Some(&room));
        f.data.history.paused = true;
        assert!(!f.first_frame(121, 101));
        f.retain_wall(&Wall::default());
        assert!(f.viewing(121).is_none());
        assert!(f.visited.is_empty() && f.data.entries.is_empty());
    }
    #[test]
    fn first_frame_tracks_a_continuous_session_only_once() {
        let mut f = Following::new(None);
        assert!(f.first_frame(55, 9));
        assert!(!f.first_frame(canonical(55), 10));
        f.data.clear_history();
        assert!(!f.first_frame(55, 12));
        f.visited.clear();
        assert!(f.first_frame(55, 14));
        f.data.history.paused = true;
        assert!(!f.first_frame(100, 15));
        f.data.history.paused = false;
        assert!(!f.first_frame(100, 16));
        assert_eq!(f.data.history.recent.len(), 1);
    }
    fn sample() -> Following {
        let mut f = Following::new(None);
        for id in [1, 2, 3] {
            f.data
                .add(
                    Room {
                        platform: BILI.into(),
                        id,
                        name: format!("主播{id}"),
                        live: Some(id != 3),
                        ..Room::default()
                    },
                    0,
                )
                .unwrap();
        }
        f.filter();
        f
    }
    #[test]
    fn covers_keep_folder_order_and_skip_empty_groups() {
        let mut f = sample();
        f.data.add_group("空组").unwrap();
        let games = f.data.add_group("游戏").unwrap();
        f.data.move_to(&[1], games);
        let rows = f.cover_rows(&[1, 2, 0], 1);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].ids, [2]);
        assert_eq!(rows[1].ids, [0]);
        assert!(rows[0].heading.is_some() && rows[1].heading.is_none());
        assert_eq!(rows[2].heading.as_deref(), Some("游戏  ·  1"));
        f.data.status = Status::Live;
        f.data.group = Group::Folder(games);
        f.query = "主播".into();
        f.filter();
        assert_eq!(f.cover_rows(&f.visible, 4), rows[2..]);
        assert!(f.cover_rows(&[], 4).is_empty());
    }
    #[test]
    fn clear_filters_keeps_search_group_and_sort() {
        let mut f = sample();
        f.data.group = Group::Folder(0);
        f.data.set_sort(0, Sort::Offline);
        f.query = "主播".into();
        f.data.platform = BILI.into();
        f.data.status = Status::Live;
        f.clear_filters();
        f.filter();
        assert_eq!(f.visible, [2, 0, 1]);
        assert_eq!(f.data.group, Group::Folder(0));
        assert_eq!(f.query, "主播");
    }
    #[test]
    fn clearing_search_keeps_other_filters_and_batch_order() {
        let mut f = sample();
        f.toggle(1);
        f.data.group = Group::Folder(0);
        f.data.platform = BILI.to_owned();
        f.data.status = Status::Live;
        f.query = "找不到".into();
        f.filter();
        assert!(f.visible.is_empty());
        f.clear_search();
        assert_eq!(f.visible.len(), 2);
        assert_eq!(f.selected, [1]);
        assert_eq!(f.data.status, Status::Live);
        assert_eq!(f.data.platform, BILI);
        assert_eq!(f.data.group, Group::Folder(0));
    }
    #[test]
    fn selection_and_query_independent_of_view_and_sort() {
        let mut f = sample();
        f.toggle(1);
        f.toggle(2);
        f.toggle(0);
        f.toggle(2);
        f.toggle(2);
        f.query = "zb".into();
        use crate::catalog::View;
        for v in [View::List, View::Avatar, View::Compact, View::Cover] {
            f.data.view = v;
            f.filter();
            assert_eq!(f.selected, [1, 0, 2]);
            assert_eq!(f.visible.len(), 3);
        }
        f.plan(&Wall::default());
        assert_eq!(
            f.plan.unwrap().rows.iter().map(|r| r.0).collect::<Vec<_>>(),
            [2, 1, 3]
        );
    }
    #[test]
    fn live_refresh_does_not_move_a_pressed_picker_row() {
        let mut f = sample();
        let w = Wall::default();
        f.panel = Some(Panel::Picker);
        f.data.picker_live = true;
        f.hold_picker(&w);
        let mut room = f.data.entries[0].room.clone();
        room.live = Some(false);
        assert!(f.data.refresh(room));
        assert_eq!(f.picker(&w), [0, 1]);
        f.release_picker();
        assert_eq!(f.picker(&w), [1]);
        f.hold_picker(&w);
        f.cancel_target();
        f.data.picker_live = false;
        assert_eq!(f.picker(&w), [1, 0, 2]);
    }

    #[test]
    fn picker_filters_occupied_and_cancel_ignores_late_reply() {
        let mut w = Wall::default();
        let mut f = sample();
        w.place_live(w.target(0).unwrap(), 1).unwrap();
        f.target = w.in_place(1);
        f.data.picker_live = true;
        assert_eq!(f.picker(&w), [1]);
        let token = f.request(Request::Lookup(99, true));
        let share = f.request(Request::Short(true));
        f.queue_refresh();
        f.cancel_target();
        f.foreground = false;
        assert!(f.next_refresh().is_none());
        f.foreground = true;
        assert!(!f.requests.contains_key(&token));
        assert!(!f.requests.contains_key(&share));
        assert!(f.target.is_none());
        assert!(w.slots[1].is_none());
        assert_eq!(f.next_refresh().unwrap().1, [1, 2, 3]);
        assert!(f.next_refresh().is_none());
    }

    #[test]
    fn large_catalog_refresh_is_serial_and_coalesces_repeated_requests() {
        let mut f = sample();
        f.queued.extend(1..=51);
        let (token, first) = f.next_refresh().unwrap();
        assert_eq!(first.len(), 50);
        f.queue_refresh();
        assert!(f.next_refresh().is_none());
        assert_eq!(f.pending(), 51);
        f.requests.remove(&token);
        assert_eq!(f.next_refresh().unwrap().1, [51]);
    }
}
