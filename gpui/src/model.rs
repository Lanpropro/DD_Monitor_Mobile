use crate::{
    layout::cells,
    profile::{Edit, Profile, Section},
};

pub const ROOMS: [(&str, &str); 4] = [
    ("海岸放映室", "日落时分 · 灯塔与潮汐"),
    ("夜行电台", "霓虹都市 · 深夜漫游"),
    ("山野频道", "雪线之上 · 穿过云海"),
    ("深空观测站", "星球轨道 · 蓝色时刻"),
];
pub const QUALITY: [&str; 3] = ["原画", "720P", "480P"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dock {
    Bar,
    Drawer,
    Tabs,
}

pub const TAB_HEIGHT: f32 = 52.;
pub const DOCKS: [(Dock, &str, &str); 3] = [
    (
        Dock::Bar,
        "贴底工具栏",
        "底栏独占一行，显示布局和画面数量。点关注进入独立页面。",
    ),
    (
        Dock::Drawer,
        "关注抽屉",
        "导航浮在画面上。点关注展开封面，选台时保留直播墙。",
    ),
    (
        Dock::Tabs,
        "顶部页签",
        "顶部轻触切页，关注独立显示。观看时不挤占画面。",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Wall,
    Follows,
    Mine,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overlay {
    Layouts,
    Shrink(usize),
    Place(usize),
    Replace { room: usize, slot: usize },
    Quality,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Page(Page),
    Style(Dock),
    Profile(Edit),
    Back,
    AllFollows,
    Trial(usize),
    Layouts,
    Layout(usize),
    Room(usize),
    Place(usize),
    Replace,
    Select(usize),
    QualityMenu,
    Quality(usize),
    Refresh,
    Pause,
    Sound,
    Comments,
    Fullscreen,
    Remove,
    HideControls,
    Dismiss,
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub room: usize,
    pub live: Option<usize>,
    pub paused: bool,
    pub audible: bool,
    pub comments: bool,
    pub quality: usize,
    pub refreshes: usize,
}

impl Preview {
    fn new(room: usize) -> Self {
        Self {
            room,
            live: None,
            paused: false,
            audible: false,
            comments: false,
            quality: 1,
            refreshes: 0,
        }
    }
}

impl Preview {
    pub fn title(&self) -> &'static str {
        match self.live {
            Some(999) => "B 站 · 999",
            Some(_) => "B 站 · 55",
            None => ROOMS[self.room].0,
        }
    }
}
pub struct Wall {
    pub status: [crate::playback::Status; 2],
    generation: usize,
    pub page: Page,
    pub profile: Profile,
    pub all_follows: bool,
    pub dock: Dock,
    pub overlay: Option<Overlay>,
    pub preset: usize,
    pub split: f32,
    pub slots: [Option<Preview>; 9],
    pub selected: Option<usize>,
    pub fullscreen: bool,
    pub auto_hide: bool,
}

impl Default for Wall {
    fn default() -> Self {
        let mut slots = [None; 9];
        for (i, slot) in slots.iter_mut().take(ROOMS.len()).enumerate() {
            *slot = Some(Preview::new(i));
        }
        slots[0].as_mut().unwrap().audible = true;
        Self {
            page: Page::Wall,
            generation: 0,
            status: Default::default(),
            profile: Profile::default(),
            all_follows: false,
            overlay: None,
            dock: Dock::Bar,
            preset: 3,
            split: 0.5,
            slots,
            selected: Some(0),
            fullscreen: false,
            auto_hide: true,
        }
    }
}

impl Wall {
    pub fn rectangles(&self, preset: usize) -> Vec<crate::layout::Rect> {
        let mut r = cells(preset);
        if preset == 2 {
            r[0].w = self.split;
            r[1].x = self.split;
            r[1].w = 1. - self.split;
        }
        r
    }
    pub fn content_height(&self, h: f32, visible: bool) -> f32 {
        if visible && self.dock == Dock::Bar && !self.fullscreen {
            h - 91.
        } else {
            h
        }
    }

    pub fn tabs_visible(&self, visible: bool) -> bool {
        self.dock == Dock::Tabs && !self.fullscreen && (self.page != Page::Wall || visible)
    }

    pub fn tile_top_inset(&self, first_row: bool, visible: bool) -> f32 {
        if first_row && self.tabs_visible(visible) {
            TAB_HEIGHT
        } else {
            0.
        }
    }

    pub fn tabs_cover_point(&self, x: f32, y: f32, height: f32, visible: bool) -> bool {
        self.tabs_visible(visible)
            && (y < TAB_HEIGHT
                || ((16.0..64.0).contains(&x) && (height - 87.0..height - 39.0).contains(&y)))
    }

    pub fn drawer_open(&self) -> bool {
        self.page == Page::Follows && self.dock == Dock::Drawer && !self.all_follows
    }

    fn place(&mut self, room: usize, slot: usize) {
        self.slots[slot] = Some(Preview::new(room));
        self.selected = Some(slot);
        self.page = Page::Wall;
        self.overlay = None;
    }

    pub fn swap(&mut self, from: usize, to: usize) {
        if self.slots[from].is_some() && !self.fullscreen {
            self.slots.swap(from, to);
            self.selected = Some(to);
        }
    }

    pub fn act(&mut self, action: Action) {
        match action {
            Action::Trial(count) => {
                self.slots = [None; 9];
                self.status = Default::default();
                self.preset = match count {
                    1 => 0,
                    2 => 2,
                    _ => 3,
                };
                for i in 0..if count == 0 { 4 } else { count } {
                    let mut p = Preview::new(i);
                    p.audible = i == 0;
                    if count > 0 {
                        self.generation += 1;
                        p.live = Some([999, 55][i]);
                        p.quality = 250;
                        p.refreshes = self.generation;
                    }
                    self.slots[i] = Some(p);
                }
                self.selected = Some(0);
                self.page = Page::Wall;
                self.fullscreen = false;
                self.overlay = None;
            }
            Action::Profile(edit) => self.profile.edit(edit),
            Action::AllFollows => self.all_follows = true,
            Action::Back => {
                if self.overlay.take().is_some() {
                    return;
                }
                if self.fullscreen {
                    self.fullscreen = false;
                } else if self.page == Page::Mine
                    && (self.profile.section != Section::Home || self.profile.draft.is_some())
                {
                    self.profile.edit(Edit::Back);
                } else {
                    self.page = Page::Wall;
                    self.all_follows = false;
                }
            }
            Action::Page(page) => {
                self.page = if page == Page::Follows && self.drawer_open() {
                    Page::Wall
                } else {
                    page
                };
                self.all_follows = false;
            }
            Action::Style(dock) => {
                self.dock = dock;
            }
            Action::Layouts => self.overlay = Some(Overlay::Layouts),
            Action::Layout(preset) => {
                let n = cells(preset).len();
                if self.slots[n..].iter().flatten().any(|p| p.live.is_some())
                    && self.overlay != Some(Overlay::Shrink(preset))
                {
                    self.overlay = Some(Overlay::Shrink(preset));
                    return;
                }
                self.preset = preset;
                self.slots[n..].fill(None);
                if self.selected.is_some_and(|i| i >= n) {
                    self.selected = self.slots.iter().position(Option::is_some);
                }
                self.overlay = None;
            }
            Action::Select(slot) => {
                if self.slots[slot].is_some() {
                    self.selected = Some(slot);
                } else {
                    self.page = Page::Follows;
                }
            }
            Action::Room(room) => self.overlay = Some(Overlay::Place(room)),
            Action::Place(slot) => {
                if let Some(Overlay::Place(room)) = self.overlay {
                    if self.slots[slot].is_some() {
                        self.overlay = Some(Overlay::Replace { room, slot });
                    } else {
                        self.place(room, slot);
                    }
                }
            }
            Action::Replace => {
                if let Some(Overlay::Replace { room, slot }) = self.overlay {
                    self.place(room, slot);
                }
            }
            Action::HideControls => self.auto_hide = !self.auto_hide,
            Action::Dismiss => self.overlay = None,
            Action::Stay => (),
            control => {
                let Some(i) = self.selected else { return };
                let Some(p) = self.slots[i].as_mut() else {
                    return;
                };
                if p.live.is_some() && matches!(control, Action::Quality(_) | Action::Refresh) {
                    self.generation += 1;
                    self.status[p.room] = Default::default();
                    p.refreshes = self.generation;
                }
                match control {
                    Action::Pause => p.paused = !p.paused,
                    Action::Sound => {
                        let enable = !p.audible;
                        for preview in self.slots.iter_mut().flatten() {
                            preview.audible = false;
                        }
                        self.slots[i].as_mut().unwrap().audible = enable;
                    }
                    Action::QualityMenu => self.overlay = Some(Overlay::Quality),
                    Action::Quality(q) => {
                        p.quality = q;
                        self.overlay = None;
                    }
                    Action::Refresh => {
                        if p.live.is_none() {
                            p.refreshes += 1
                        }
                    }
                    Action::Comments => p.comments = !p.comments,
                    Action::Fullscreen => self.fullscreen = !self.fullscreen,
                    Action::Remove => {
                        self.slots[i] = None;
                        self.selected = None;
                        self.fullscreen = false;
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;

    #[test]
    fn switching_quality_and_dragging_preserve_the_other_preview() {
        let mut w = Wall::default();
        let other = w.slots[1];
        for action in [Pause, Comments, QualityMenu, Quality(0), Refresh] {
            w.act(action);
        }
        let a = w.slots[0].unwrap();
        assert!(a.paused && a.comments && a.audible);
        assert_eq!((QUALITY[a.quality], a.refreshes), ("原画", 1));
        w.swap(0, 1);
        assert_eq!(
            (w.slots[0], w.slots[1], w.selected),
            (other, Some(a), Some(1))
        );
        w.act(Select(0));
        w.act(Sound);
        assert!(w.slots[0].unwrap().audible && !w.slots[1].unwrap().audible);
    }

    #[test]
    fn empty_slot_follows_and_replacement_require_separate_taps() {
        let mut w = Wall::default();
        w.act(Layouts);
        w.act(Layout(5));
        w.act(Select(8));
        assert_eq!(w.page, super::Page::Follows);
        w.act(Room(2));
        w.act(Place(8));
        assert_eq!(w.selected, Some(8));
        w.act(Page(super::Page::Follows));
        w.act(Room(1));
        w.act(Place(8));
        w.act(Dismiss);
        assert_eq!(w.slots[8].unwrap().room, 2);
        w.act(Room(1));
        w.act(Place(8));
        w.act(Replace);
        assert_eq!(w.slots[8].unwrap().room, 1);
        assert_eq!(w.page, super::Page::Wall);
        w.swap(8, 6);
        assert!(w.slots[8].is_none());
        w.act(Layout(0));
        assert!(w.slots[1..].iter().all(Option::is_none));
        assert_eq!(w.selected, Some(0));
    }

    #[test]
    fn only_a_visible_toolbar_reserves_wall_space() {
        let mut w = Wall::default();
        assert_eq!(w.dock, Dock::Bar);
        assert_eq!(w.content_height(800., true), 709.);
        assert_eq!(w.content_height(800., false), 800.);
        w.act(Fullscreen);
        assert_eq!(w.content_height(800., true), 800.);
        w.act(Fullscreen);
        w.act(Style(Dock::Drawer));
        assert_eq!(w.content_height(800., true), 800.);
    }

    #[test]
    fn dock_switch_preserves_the_wall_and_drawer_toggles_in_place() {
        let mut w = Wall::default();
        let before = w.slots;
        assert_eq!(
            DOCKS.map(|entry| entry.0),
            [Dock::Bar, Dock::Drawer, Dock::Tabs]
        );
        for (dock, _, _) in DOCKS {
            w.act(Page(super::Page::Mine));
            w.act(Profile(Edit::Detail(6)));
            w.act(Style(dock));
            assert_eq!(w.page, super::Page::Mine);
            assert_eq!(w.profile.detail, Some(6));
            w.act(Page(super::Page::Follows));
            assert_eq!(w.drawer_open(), dock == Dock::Drawer);
            w.act(Page(super::Page::Follows));
            assert_eq!(w.page == super::Page::Wall, dock == Dock::Drawer);
        }
        assert_eq!(w.slots, before);
    }

    #[test]
    fn top_tabs_keep_the_wall_and_selection_across_rapid_page_changes() {
        use super::Page::{Follows, Mine, Wall as Live};
        let mut w = Wall::default();
        for action in [Layout(5), Select(2), Pause, Sound, Comments, Quality(0)] {
            w.act(action);
        }
        let before = w.slots;
        assert!(!w.tabs_visible(true));
        w.act(Style(Dock::Tabs));
        for page in [Follows, Mine, Follows, Live] {
            w.act(Page(page));
            assert_eq!(w.page, page);
            assert!(w.tabs_visible(true));
            assert_eq!(w.tabs_visible(false), page != Live);
            assert!(!w.drawer_open());
            assert_eq!((w.preset, w.selected, w.slots), (5, Some(2), before));
        }
        for visible in [true, false] {
            assert_eq!(w.content_height(800., visible), 800.);
            assert_eq!(
                w.tile_top_inset(true, visible),
                if visible { 52. } else { 0. }
            );
            assert_eq!(w.tile_top_inset(false, visible), 0.);
        }
        w.act(Fullscreen);
        assert!(!w.tabs_visible(true));
        assert_eq!(w.tile_top_inset(true, true), 0.);
        w.act(Fullscreen);
        assert!(w.tabs_visible(true));
        w.act(Select(8));
        assert_eq!(w.page, Follows);
        w.act(Room(1));
        w.act(Place(8));
        assert_eq!((w.page, w.selected, w.dock), (Live, Some(8), Dock::Tabs));
    }

    #[test]
    fn dragging_skips_visible_page_tabs_and_layout_button_but_keeps_the_bottom_row() {
        let mut w = Wall::default();
        w.act(Style(Dock::Tabs));
        for (x, y) in [(484., 26.), (40., 737.)] {
            assert!(w.tabs_cover_point(x, y, 800., true));
            assert!(!w.tabs_cover_point(x, y, 800., false));
        }
        assert!(!w.tabs_cover_point(484., TAB_HEIGHT, 800., true));
        assert!(!w.tabs_cover_point(700., 737., 800., true));
        w.act(Fullscreen);
        assert!(!w.tabs_cover_point(484., 26., 800., true));
    }

    #[test]
    fn remove_in_fullscreen_and_restore_settings() {
        let mut w = Wall::default();
        w.act(Fullscreen);
        w.act(Remove);
        assert!(!w.fullscreen && w.selected.is_none() && w.slots[0].is_none());
        w.act(Page(super::Page::Mine));
        w.act(Profile(Edit::Detail(2)));
        w.act(Back);
        assert_eq!(w.profile.section, Section::Settings);
        w.act(Back);
        assert_eq!(w.profile.section, Section::Home);
        w.act(Back);
        assert_eq!(w.page, super::Page::Wall);
        w.act(HideControls);
        w.act(Stay);
        assert!(!w.auto_hide);
    }
}
