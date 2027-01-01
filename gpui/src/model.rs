use crate::{
    audio::{Audio, AudioAction},
    gestures::{Bindings, GestureAction},
    grid::{GridAction, Layouts},
    profile::{Edit, Profile, Section},
    rotation::Rotation,
};

#[cfg(any(
    test,
    feature = "developer-tools",
    all(target_os = "windows", feature = "windows-preview")
))]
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

pub const BAR_HEIGHT: f32 = 56.;
pub const TAB_HEIGHT: f32 = 52.;
pub const DOCKS: [(Dock, &str, &str); 3] = [
    (
        Dock::Bar,
        "贴底工具栏",
        "底栏独占一行，左侧切换布局。点关注进入独立页面。",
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
    Combinations,
    Follow,
    Mixer,
    Editor,
    Gestures,
    Parked,
    Compact,
    Layouts,
    Shrink(usize),
    #[cfg(any(test, feature = "developer-tools"))]
    ConfirmTrial(usize),
    #[cfg(test)]
    Place(usize),
    #[cfg(test)]
    Replace {
        room: usize,
        slot: usize,
    },
    Quality,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Transfer(crate::transfer::Edit),
    Combination(crate::combinations::Edit),
    Monitor(crate::monitor::Edit),
    Account(crate::accounts::Edit),
    Chat(crate::chat::Edit),
    Diagnostic(crate::diagnostics::Control),
    Follow(crate::following::FollowAction),
    Audio(AudioAction),
    Gesture(GestureAction),
    Grid(GridAction),
    Orientation,
    Grace,
    LayoutGroup(bool),
    SnapLayout(crate::grid::Snap),
    Parked,
    Compact,
    Forget(usize),
    RetrySave,
    Page(Page),
    Style(Dock),
    Profile(Edit),
    Policy(crate::policy::Edit),
    Back,
    AllFollows,
    #[cfg(any(test, feature = "developer-tools"))]
    Trial(usize),
    Layouts,
    Layout(usize),
    #[cfg(test)]
    Room(usize),
    Place(usize),
    #[cfg(test)]
    Replace,
    Select(usize),
    QualityMenu,
    AutoQuality,
    Quality(usize),
    Refresh,
    Pause,
    Sound,
    Comments,
    Fullscreen,
    Remove,
    HideControls,
    Unavailable(&'static str),
    Dismiss,
    Stay,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    // Artwork index for samples, stable status index for live sessions.
    pub room: usize,
    pub live: Option<usize>,
    pub missing: bool,
    pub paused: bool,
    pub zoom: f32,
    pub fit: crate::monitor::Fit,
    pub comments: bool,
    pub quality: usize,
    pub automatic: bool,
    pub temporary: crate::policy::Secondary,
    pub refreshes: usize,
}

impl Preview {
    pub(crate) fn new(room: usize) -> Self {
        Self {
            room,
            live: None,
            missing: false,
            paused: false,
            zoom: 1.,
            fit: Default::default(),
            comments: false,
            quality: 1,
            automatic: true,
            temporary: Default::default(),
            refreshes: 0,
        }
    }
}

impl Preview {
    pub fn title(&self) -> &'static str {
        match self.live {
            Some(_) => "B 站直播",
            None if self.missing => "平台不可用",
            #[cfg(any(test, feature = "developer-tools"))]
            None => ROOMS[self.room].0,
            #[cfg(not(any(test, feature = "developer-tools")))]
            None => "空位",
        }
    }
}
#[derive(Clone)]
pub struct Wall {
    pub status: [crate::playback::Status; 16],
    pub(crate) generation: usize,
    pub page: Page,
    pub profile: Profile,
    pub all_follows: bool,
    pub dock: Dock,
    pub overlay: Option<Overlay>,
    pub preset: usize,
    pub custom_tab: bool,
    pub layouts: Layouts,
    pub rotation: Rotation,
    pub audio: Audio,
    pub policy: crate::policy::Policy,
    pub bindings: Bindings,
    pub slots: [Option<Preview>; 16],
    pub selected: Option<usize>,
    pub fullscreen: bool,
    pub auto_hide: bool,
}

impl Default for Wall {
    fn default() -> Self {
        Self {
            page: Page::Wall,
            generation: 0,
            status: Default::default(),
            profile: Profile::default(),
            all_follows: false,
            overlay: None,
            dock: Dock::Bar,
            preset: 10,
            custom_tab: false,
            layouts: Default::default(),
            rotation: Default::default(),
            audio: Default::default(),
            policy: Default::default(),
            bindings: Default::default(),
            slots: [None; 16],
            selected: None,
            fullscreen: false,
            auto_hide: true,
        }
    }
}

impl Wall {
    pub fn rectangles(&self, preset: usize) -> Vec<crate::layout::Rect> {
        self.layouts.cells(preset)
    }
    pub fn capacity(&self) -> usize {
        self.rectangles(self.preset).len()
    }
    pub(crate) fn place_on_grid(&mut self, slot: usize, cells: [usize; 4]) -> bool {
        if self.rotation.pending() > 0 || self.slots.get(slot).is_none_or(Option::is_none) {
            return false;
        }
        let occupied = self.slots.map(|p| p.is_some());
        let Some(swaps) = self.layouts.place_snap(self.preset, slot, cells, occupied) else {
            return false;
        };
        for (a, b) in swaps {
            self.rotation.touched(a);
            self.rotation.touched(b);
            self.exchange(a, b);
        }
        true
    }

    pub fn content_height(&self, h: f32, visible: bool) -> f32 {
        if visible && self.dock == Dock::Bar && !self.fullscreen {
            h - BAR_HEIGHT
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

    #[cfg(test)]
    fn place(&mut self, room: usize, slot: usize) {
        self.rotation.touched(slot);
        self.rotation.replaced(slot);
        if self.slots[slot].is_some() {
            self.audio.clear(slot);
        }
        self.slots[slot] = Some(Preview::new(room));
        self.selected = Some(slot);
        self.page = Page::Wall;
        self.overlay = None;
    }

    pub fn swap(&mut self, from: usize, to: usize) {
        if from < self.capacity()
            && to < self.capacity()
            && from != to
            && self.slots[from].is_some()
            && !self.fullscreen
        {
            self.rotation.touched(from);
            self.rotation.touched(to);
            self.rotation.moved(from, to);
            self.audio.swap(from, to);
            self.slots.swap(from, to);
            self.selected = Some(to);
        }
    }

    pub fn act(&mut self, action: Action) {
        if self.overlay == Some(Overlay::Compact) && action != Action::Stay {
            self.overlay = None;
            if action == Action::Back {
                return;
            }
        }
        match action {
            Action::Audio(a) => {
                if a == AudioAction::Open {
                    self.overlay = Some(Overlay::Mixer)
                } else {
                    self.audio.apply(a, self.selected)
                }
            }
            Action::Gesture(a) => {
                self.bindings.act(a, self.fullscreen);
                self.overlay = Some(Overlay::Gestures);
            }
            Action::Grid(a) => {
                if a != GridAction::Open && self.layouts.draft.is_none() {
                    return;
                }
                self.overlay = Some(if let Some(id) = self.layouts.edit(self.preset, a) {
                    self.custom_tab = !self.is_ordinary(id);
                    Overlay::Layouts
                } else {
                    Overlay::Editor
                });
            }
            Action::Orientation => self.rotation.locked = !self.rotation.locked,
            Action::LayoutGroup(custom) => {
                self.custom_tab = custom;
                self.overlay = Some(Overlay::Layouts);
            }
            Action::SnapLayout(kind) => {
                let preset = self.layouts.ensure_snap(kind);
                self.act(Action::Layout(preset));
            }
            Action::Grace => self.rotation.change_grace(),
            Action::Parked => self.overlay = Some(Overlay::Parked),
            Action::Compact => {
                if self.selected.is_some() {
                    self.overlay = Some(Overlay::Compact)
                }
            }
            Action::Forget(i) => {
                if i >= self.capacity() && i < self.slots.len() {
                    self.forget(i);
                    if self.rotation.pending() == 0 {
                        self.overlay = None
                    }
                }
            }
            Action::Transfer(_)
            | Action::Combination(_)
            | Action::Monitor(_)
            | Action::Account(_)
            | Action::Chat(_)
            | Action::Diagnostic(_)
            | Action::RetrySave
            | Action::Follow(_) => (),
            #[cfg(any(test, feature = "developer-tools"))]
            Action::Trial(test) => {
                if self.slots.iter().any(Option::is_some)
                    && self.overlay != Some(Overlay::ConfirmTrial(test))
                {
                    self.overlay = Some(Overlay::ConfirmTrial(test));
                    return;
                }
                let count = test.min(2);
                self.slots = [None; 16];
                self.audio.reset_tracks();
                self.rotation.clear_pending();
                self.status = Default::default();
                self.preset = match count {
                    1 => 0,
                    2 => 2,
                    _ => 3,
                };
                self.rotation.remember(self.preset, false);
                for i in 0..if count == 0 { 4 } else { count } {
                    let mut p = Preview::new(i);
                    if count > 0 {
                        self.generation += 1;
                        p.live = Some([if test == 3 { 7777 } else { 999 }, 55][i]);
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
            Action::Policy(edit) => self.policy.change(edit),
            Action::AutoQuality => self.use_device_quality(),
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
            Action::Layouts => self.act(Action::LayoutGroup(!self.is_ordinary(self.preset))),
            Action::Layout(preset) => {
                let n = self.rectangles(preset).len();
                if self.slots[n..].iter().any(Option::is_some)
                    && self.overlay != Some(Overlay::Shrink(preset))
                {
                    self.overlay = Some(Overlay::Shrink(preset));
                    return;
                }
                self.expire(std::time::Instant::now());
                self.restore_visible(n);
                self.rotation.clear_pending();
                self.rotation.remember(preset, true);
                self.preset = preset;
                self.slots[n..].fill(None);
                self.audio.truncate(n);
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
            #[cfg(test)]
            Action::Room(room) => self.overlay = Some(Overlay::Place(room)),
            #[cfg(not(test))]
            Action::Place(_) => (),
            #[cfg(test)]
            Action::Place(slot) => {
                if let Some(Overlay::Place(room)) = self.overlay {
                    if self.slots[slot].is_some() {
                        self.overlay = Some(Overlay::Replace { room, slot });
                    } else {
                        self.place(room, slot);
                    }
                }
            }
            #[cfg(test)]
            Action::Replace => {
                if let Some(Overlay::Replace { room, slot }) = self.overlay {
                    self.place(room, slot);
                }
            }
            Action::HideControls => self.auto_hide = !self.auto_hide,
            Action::Dismiss => self.overlay = None,
            Action::Stay | Action::Unavailable(_) => (),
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
                    Action::Sound => self.audio.apply(AudioAction::Mute(i), self.selected),
                    Action::QualityMenu => self.overlay = Some(Overlay::Quality),
                    Action::Quality(q) => {
                        p.quality = q;
                        p.automatic = false;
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
                        self.rotation.touched(i);
                        self.forget(i);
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
    fn first_launch_uses_the_corner_layout_until_changed() {
        let mut w = Wall::default();
        assert_eq!(w.capacity(), 6);
        let main = w.rectangles(w.preset)[0];
        assert_eq!((main.x, main.y, main.w, main.h), (0., 0., 2. / 3., 2. / 3.));
        assert!(w.slots.iter().all(Option::is_none));
        w.act(Layout(3));
        assert_eq!(w.preset, 3);
    }

    #[test]
    fn changing_snap_grids_waits_before_discarding_rooms_and_reopens_the_custom_tab() {
        use crate::grid::Snap;
        let mut w = Wall::default();
        w.act(Trial(2));
        w.act(SnapLayout(Snap::Sixteen));
        w.swap(1, 15);
        let last = w.slots[15].unwrap();
        w.act(Layouts);
        assert!(w.custom_tab);
        w.act(SnapLayout(Snap::Nine));
        let nine = w.layouts.find_snap(Snap::Nine).unwrap();
        assert_eq!(w.overlay, Some(Overlay::Shrink(nine)));
        w.act(Back);
        assert_eq!(w.capacity(), 16);
        assert_eq!(w.slots[15].unwrap().live, last.live);
        w.act(SnapLayout(Snap::Nine));
        w.act(Layout(nine));
        assert_eq!(w.capacity(), 9);
        assert!(w.slots[15].is_none());
        assert!(w.slots[0].is_some());
        w.act(LayoutGroup(false));
        assert!(!w.custom_tab);
        assert_eq!(w.preset, nine);
    }

    #[test]
    fn trial_never_displaces_existing_rooms_without_confirmation() {
        let mut w = Wall::default();
        w.act(Trial(2));
        w.act(Page(super::Page::Mine));
        let before = w.encode().unwrap();
        w.act(Trial(0));
        assert_eq!(w.overlay, Some(Overlay::ConfirmTrial(0)));
        assert_eq!(w.encode().unwrap(), before);
        w.act(Back);
        assert!(w.overlay.is_none());
        assert_eq!(w.encode().unwrap(), before);
        w.act(Trial(0));
        w.act(Trial(3));
        assert_eq!(w.encode().unwrap(), before);
        w.act(Trial(3));
        assert_eq!(w.page, super::Page::Wall);
        assert_eq!(w.slots[0].unwrap().live, Some(7777));
        assert!(w.overlay.is_none());
    }

    #[test]
    fn compact_controls_are_scoped_to_the_selected_tile() {
        let mut w = Wall::default();
        w.act(Trial(2));
        w.act(Select(1));
        w.act(Compact);
        w.act(Pause);
        assert_eq!(w.overlay, None);
        assert!(!w.slots[0].unwrap().paused && w.slots[1].unwrap().paused);
        w.act(Compact);
        w.act(Back);
        assert_eq!(w.overlay, None);
        w.act(Compact);
        w.act(Remove);
        assert_eq!((w.overlay, w.selected), (None, None));
    }
    #[test]
    fn switching_quality_and_dragging_preserve_the_other_preview() {
        let mut w = Wall::default();
        w.act(Trial(0));
        let other = w.slots[1];
        for action in [Pause, Comments, QualityMenu, Quality(0), Refresh] {
            w.act(action);
        }
        let a = w.slots[0].unwrap();
        assert!(a.paused && a.comments && w.audible(0));
        assert_eq!((QUALITY[a.quality], a.refreshes), ("原画", 1));
        w.swap(0, 1);
        assert_eq!(
            (w.slots[0], w.slots[1], w.selected),
            (other, Some(a), Some(1))
        );
        w.act(Select(0));
        w.act(Sound);
        assert!(w.audible(0) && !w.audible(1));
    }

    #[test]
    fn empty_slot_follows_and_replacement_require_separate_taps() {
        let mut w = Wall::default();
        w.act(Trial(0));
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
        assert_eq!(w.overlay, Some(Overlay::Shrink(0)));
        w.act(Layout(0));
        assert!(w.slots[1..].iter().all(Option::is_none));
        assert_eq!(w.selected, Some(0));
    }

    #[test]
    fn only_a_visible_toolbar_reserves_wall_space() {
        let mut w = Wall::default();
        w.act(Trial(0));
        assert_eq!(w.dock, Dock::Bar);
        assert_eq!(w.content_height(800., true), 744.);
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
        w.act(Trial(0));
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
        w.act(Trial(0));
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
        w.act(Trial(0));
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
        w.act(Trial(0));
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
