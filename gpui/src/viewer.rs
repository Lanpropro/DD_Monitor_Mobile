use crate::preference;
use crate::{
    artwork::{icon, picture},
    layout::{cells, Rect, PRESETS},
    model::{Action, Dock, Overlay, Page, Preview, Wall, DOCKS, QUALITY, ROOMS, TAB_HEIGHT},
};
use ::jni::{jni_sig, jni_str};
use gpui::{prelude::*, *};
use gpui_mobile::android::jni;
use std::{path::PathBuf, sync::Arc, time::Duration};

#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("DDMonitorGPUI"),
    );
    jni::install_panic_hook();
    let _platform = jni::init_platform(&app);
    let shared = jni::shared_platform().expect("Android platform");
    let data_dir = app.internal_data_path();
    Application::with_platform(shared.into_rc()).run(move |cx| {
        cx.open_window(WindowOptions::default(), move |_, cx| {
            cx.new(|cx| Viewer::new(data_dir, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

// The Android platform layer does not populate GPUI's reduce_motion flag.
fn motion_enabled() -> bool {
    jni::with_env(|env| {
        let result = env
            .call_static_method(
                jni_str!("android/animation/ValueAnimator"),
                jni_str!("areAnimatorsEnabled"),
                jni_sig!("()Z"),
                &[],
            )
            .and_then(|v| v.z());
        if result.is_err() {
            env.exception_clear();
        }
        result.map_err(|e| e.to_string())
    })
    .unwrap_or(false)
}

mod design;
mod mine;
use crate::profile::Edit;
use design::*;
const PAGES: [(Page, &str, &str); 3] = [
    (Page::Wall, "直播墙", "wall"),
    (Page::Follows, "关注", "heart"),
    (Page::Mine, "我的", "person"),
];

struct Viewer {
    wall: Wall,
    last_output: String,
    data_dir: Option<PathBuf>,
    art: [Arc<RenderImage>; 4],
    visible: bool,
    idle: Option<Task<()>>,
    divider: Option<f32>,
    drag: Option<(usize, Option<usize>)>,
    animate_switch: bool,
}

impl Viewer {
    fn new(data_dir: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let mut wall = Wall::default();
        if let Some(dir) = &data_dir {
            wall.dock = preference::load(dir);
            if let Some((options, auto)) = preference::read_options(dir) {
                wall.profile.prefs = options;
                wall.auto_hide = auto;
            }
        }
        if let Some(win) = jni::platform().and_then(|p| p.primary_window()) {
            win.set_transparent(true);
        }
        let events = crate::video_bridge::connect();
        cx.spawn(async move |this, cx| {
            while let Ok((id, generation, data)) = events.recv().await {
                if this
                    .update(cx, |view, cx| {
                        if id == 0 && data == "back" {
                            view.activate(Action::Back, cx);
                        } else if view.wall.receive(id, generation, &data) {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let mut view = Self {
            last_output: String::new(),
            wall,
            data_dir,
            art: [
                picture(include_bytes!("../assets/coast.svg")),
                picture(include_bytes!("../assets/city.svg")),
                picture(include_bytes!("../assets/peaks.svg")),
                picture(include_bytes!("../assets/orbit.svg")),
            ],
            visible: true,
            idle: None,
            drag: None,
            divider: None,
            animate_switch: false,
        };
        view.wake(cx);
        view
    }

    fn wake(&mut self, cx: &mut Context<Self>) {
        self.visible = true;
        self.idle = None;
        if self.wall.auto_hide
            && self.wall.page == Page::Wall
            && self.wall.overlay.is_none()
            && self.divider.is_none()
            && self.drag.is_none()
        {
            let delay = self.wall.profile.prefs.timeout;
            self.idle = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(delay))
                    .await;
                let _ = this.update(cx, |view, cx| {
                    view.visible = false;
                    cx.notify();
                });
            }));
        }
    }

    fn activate(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.visible
            || action == Action::Back
            || matches!(action, Action::Select(i) if self.wall.slots[i].is_some())
        {
            let previous = self.wall.page;
            let old = (self.wall.profile.prefs, self.wall.auto_hide);
            self.wall.act(action);
            if old != (self.wall.profile.prefs, self.wall.auto_hide) {
                if let Some(dir) = &self.data_dir {
                    if let Err(e) =
                        preference::save_options(dir, self.wall.profile.prefs, self.wall.auto_hide)
                    {
                        log::warn!("display settings: {e}")
                    }
                }
            }
            if self.wall.page != previous {
                self.animate_switch = false;
            }
            if matches!(
                action,
                Action::HideControls
                    | Action::Profile(Edit::Sample | Edit::Light | Edit::Reduced | Edit::Labels)
            ) {
                self.animate_switch = true;
            }
            if self.animate_switch
                || (self.wall.dock == Dock::Tabs
                    && self.wall.page != previous
                    && self.wall.page != Page::Wall)
            {
                cx.set_reduce_motion(self.wall.profile.prefs.reduced || !motion_enabled());
            }
            if let (Action::Style(dock), Some(dir)) = (action, &self.data_dir) {
                if let Err(error) = preference::save(dir, dock) {
                    log::warn!("Unable to save dock style: {error}");
                }
            }
        }
        log::info!(
            "tap {action:?} page={:?} layout={} selected={:?} overlay={:?} fullscreen={}",
            self.wall.page,
            self.wall.preset,
            self.wall.selected,
            self.wall.overlay,
            self.wall.fullscreen
        );
        self.wake(cx);
        cx.notify();
    }

    fn long_press(&mut self, event: &LongPressEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.wall.page != Page::Wall || self.wall.overlay.is_some() || self.wall.fullscreen {
            return;
        }
        let size = window.viewport_size();
        let width = f32::from(size.width);
        if self.wall.preset == 2
            && (self.divider.is_some()
                || event.phase == TouchPhase::Started
                    && (f32::from(event.start_position.x) - width * self.wall.split).abs() < 22.
                    && (f32::from(event.start_position.y) - f32::from(size.height) * 0.45).abs()
                        < 80.)
        {
            window.prevent_default();
            match event.phase {
                TouchPhase::Started => {
                    self.divider = Some(self.wall.split);
                    self.wake(cx);
                }
                TouchPhase::Moved => {
                    self.wall.split = (f32::from(event.position.x) / width).clamp(0.30, 0.70)
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    if let Some(old) = self.divider.take() {
                        if event.phase == TouchPhase::Cancelled {
                            self.wall.split = old;
                        }
                        log::info!("divider {}", self.wall.split);
                    }
                    self.wake(cx);
                }
            }
            cx.notify();
            return;
        }
        let tiles = self.wall.rectangles(self.wall.preset);
        let slot = |p: Point<Pixels>| {
            if self
                .wall
                .tabs_cover_point(p.x.into(), p.y.into(), size.height.into(), self.visible)
            {
                return None;
            }
            let x = f32::from(p.x) / f32::from(size.width);
            let y = f32::from(p.y)
                / self
                    .wall
                    .content_height(f32::from(size.height), self.visible);
            tiles
                .iter()
                .position(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
        };
        match event.phase {
            TouchPhase::Started => {
                let y = f32::from(event.start_position.y);
                if self.visible && self.wall.dock != Dock::Tabs && y > f32::from(size.height) - 91.
                {
                    return;
                }
                let Some(i) = slot(event.start_position) else {
                    return;
                };
                if self.wall.slots[i].is_none() {
                    return;
                }
                window.prevent_default();
                self.drag = Some((i, Some(i)));
                self.wake(cx);
            }
            TouchPhase::Moved => {
                if let Some((_, target)) = &mut self.drag {
                    *target = slot(event.position);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if let (TouchPhase::Ended, Some((i, _)), Some(j)) =
                    (event.phase, self.drag.take(), slot(event.position))
                {
                    self.wall.swap(i, j);
                    log::info!("move {i} -> {j}");
                }
                self.wake(cx);
            }
        }
        cx.notify();
    }

    fn pages(&self) -> [(Page, &'static str, &'static str); 3] {
        let mut pages = PAGES;
        if self.wall.profile.prefs.reverse {
            pages.swap(0, 1);
        }
        pages
    }

    fn top_tabs(&self, width: f32, cx: &Context<Self>) -> Div {
        let on_wall = self.wall.page == Page::Wall;
        let theme = Theme::new(self.wall.profile.prefs.light);
        let mut tabs = at(0., 0., width, TAB_HEIGHT)
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .when(!on_wall, |e| e.bg(rgb(theme.rail)));
        for (page, title, glyph) in self.pages() {
            let active = page == self.wall.page;
            let color = if on_wall {
                WHITE
            } else if active {
                theme.text
            } else {
                theme.muted
            };
            let item = if self.wall.profile.prefs.labels {
                label(title, 15., color)
            } else {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(glyph, 21., color))
            }
            .relative()
            .w(px(104.))
            .h(px(TAB_HEIGHT))
            .when(active, |item| {
                item.font_weight(FontWeight::SEMIBOLD).child(
                    at(36., TAB_HEIGHT - 6., 32., 3.)
                        .rounded_full()
                        .bg(rgb(BLUE)),
                )
            });
            tabs = tabs.child(tap(item, Action::Page(page), cx));
        }
        at(0., 0., width, TAB_HEIGHT)
            .when(on_wall, |e| {
                e.child(at(0., 0., width, TAB_HEIGHT + 28.).bg(linear_gradient(
                    180.,
                    linear_color_stop(rgba(0x0d1117ee), 0.20),
                    linear_color_stop(rgba(0x0d111700), 1.),
                )))
            })
            .child(tap(tabs, Action::Stay, cx))
    }

    fn dock(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let bar = self.wall.dock == Dock::Bar;
        let t = Theme::new(self.wall.profile.prefs.light);
        let w = if bar { width } else { 330. };
        let mut dock = at(
            (width - w) / 2.,
            height - 91.,
            w,
            if bar { 91. } else { 56. },
        )
        .flex()
        .justify_center()
        .items_center()
        .gap(px(if bar { 18. } else { 5. }))
        .bg(if bar { rgb(t.rail) } else { rgba(0x181c23ed) })
        .when(bar, |e| e.pb(px(29.)).border_t_1())
        .when(!bar, |e| e.rounded(px(17.)).border_1())
        .border_color(rgba(0xffffff38));
        for (page, title, glyph) in self.pages() {
            let active = self.wall.page == page;
            let color = if bar {
                if active {
                    t.accent
                } else {
                    t.text
                }
            } else if active {
                0x4dd1ff
            } else {
                WHITE
            };
            let item = div()
                .w(px(if bar { 104. } else { 96. }))
                .h(px(44.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .rounded(px(9.))
                .when(active, |e| e.bg(rgba(0x00a1d62e)))
                .child(icon(glyph, 21., color))
                .when(self.wall.profile.prefs.labels, |e| {
                    e.child(label(title, 15., color))
                });
            dock = dock.child(tap(item, Action::Page(page), cx));
        }
        if bar && self.wall.page == Page::Wall {
            let name = PRESETS[self.wall.preset].0;
            let used = self.wall.slots.iter().flatten().count();
            dock = dock
                .child(tap(
                    at(16., 8., 222., 44.)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(icon("layout", 21., t.text))
                        .child(label(name, 15., t.text))
                        .child(icon("down", 14., t.muted)),
                    Action::Layouts,
                    cx,
                ))
                .child(
                    at(width - 180., 8., 155., 44.)
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.))
                        .child(div().size(px(7.)).rounded_full().bg(rgb(BLUE)))
                        .child(label(
                            format!(
                                "{used} 路画面   ·   {}",
                                if self.wall.slots.iter().flatten().any(|p| p.live.is_some()) {
                                    "试播"
                                } else {
                                    "演示"
                                }
                            ),
                            14.,
                            t.muted,
                        )),
                );
        }
        tap(dock, Action::Stay, cx)
    }

    fn drawer(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let width = (w - 60.).min(1010.);
        let cw = (width - 68.) / 4.;
        let ch = cw * 9. / 16.;
        let mut sheet = at((w - width) / 2., h - ch - 190., width, ch + 84.)
            .bg(rgba(0x1b1e24f7))
            .border_1()
            .border_color(rgba(0xffffff36))
            .rounded(px(19.))
            .occlude()
            .child(
                at(18., 8., width - 36., 40.)
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(label("我的关注", 18., WHITE).font_weight(FontWeight::SEMIBOLD))
                    .child(tap(
                        label("查看全部 ›", 15., 0x4dd1ff).h(px(48.)).px(px(10.)),
                        Action::AllFollows,
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(tap(
                        div()
                            .size(px(40.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .child(icon("close", 18., WHITE)),
                        Action::Page(Page::Wall),
                        cx,
                    )),
            );
        for i in 0..ROOMS.len() {
            sheet = sheet.child(self.room_card(i, 16. + i as f32 * (cw + 12.), 54., cw, ch, cx));
        }
        tap(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .occlude()
                .bg(rgba(0x00000040))
                .child(tap(sheet, Action::Stay, cx)),
            Action::Page(Page::Wall),
            cx,
        )
    }

    fn room_card(&self, i: usize, x: f32, y: f32, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let (name, desc) = ROOMS[i];
        let cover = at(x, y, w, h)
            .rounded(px(12.))
            .overflow_hidden()
            .child(
                img(self.art[i].clone())
                    .absolute()
                    .size_full()
                    .rounded(px(12.))
                    .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(12.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgba(0x07090d00), 0.37),
                        linear_color_stop(rgba(0x07090df0), 1.),
                    )),
            )
            .child(
                at(10., 9., 58., 23.)
                    .rounded(px(6.))
                    .bg(rgba(0x07090dad))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(5.))
                    .child(div().size(px(6.)).rounded_full().bg(rgb(0xfb7299)))
                    .child(label("演示", 12., WHITE)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(10.))
                    .left(px(12.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(2.))
                    .child(label(name, 16., WHITE).font_weight(FontWeight::SEMIBOLD))
                    .child(label(desc, 13., 0xd6dae0)),
            );
        tap(cover, Action::Room(i), cx)
    }

    fn controls(&self, p: Preview, top: f32, bottom: f32, cx: &Context<Self>) -> Div {
        let button = |name: &str, action| {
            tap(
                div()
                    .size(px(44.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .child(surface().size(px(36.)).child(icon(name, 20., WHITE))),
                action,
                cx,
            )
        };
        let row = || {
            div()
                .absolute()
                .left(px(9.))
                .right(px(9.))
                .flex()
                .items_center()
                .gap(px(6.))
        };
        let title = surface()
            .h(px(34.))
            .px(px(10.))
            .gap(px(7.))
            .bg(rgba(0x0d111796))
            .child(div().rounded_full().size(px(6.)).bg(rgb(0xfb7299)))
            .child(label(
                if p.live.is_some() { "试播" } else { "演示" },
                12.,
                WHITE,
            ));
        let room = surface()
            .h(px(34.))
            .px(px(10.))
            .bg(rgba(0x0d111796))
            .child(label(p.title(), 14., WHITE).font_weight(FontWeight::SEMIBOLD));
        let quality = surface().w(px(66.)).h(px(34.)).child(
            label(
                if p.live.is_some() {
                    self.wall.status[p.room].label().to_owned()
                } else {
                    QUALITY[p.quality].to_owned()
                },
                14.,
                WHITE,
            )
            .font_weight(FontWeight::BOLD),
        );
        let upper = row()
            .top(px(top + 5.))
            .child(title)
            .child(room)
            .child(div().flex_1())
            .child(tap(
                div().h(px(44.)).flex().items_center().child(quality),
                Action::QualityMenu,
                cx,
            ))
            .child(button("refresh", Action::Refresh))
            .child(button("close", Action::Remove));
        let comments =
            surface()
                .size(px(44.))
                .child(label("弹", 18., if p.comments { BLUE } else { WHITE }));
        let lower = row()
            .bottom(px(bottom))
            .child(button(
                if p.paused && (p.live.is_none() || self.wall.status[p.room].state == "frame") {
                    "play"
                } else {
                    "pause"
                },
                Action::Pause,
            ))
            .child(button(
                if p.audible { "sound" } else { "mute" },
                Action::Sound,
            ))
            .child(div().flex_1())
            .child(tap(comments, Action::Comments, cx))
            .child(button(
                if self.wall.fullscreen {
                    "shrink"
                } else {
                    "expand"
                },
                Action::Fullscreen,
            ));
        div().absolute().size_full().child(upper).child(lower)
    }

    fn tile(&self, i: usize, r: Rect, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let top = self.wall.tile_top_inset(r.y == 0., self.visible);
        let focus = self.wall.selected == Some(i);
        let target = self.drag.is_some_and(|(_, target)| target == Some(i));
        let controls = self.visible && focus && self.drag.is_none() && !self.wall.drawer_open();
        let mut tile = at(r.x * w + 3., r.y * h + 3., r.w * w - 6., r.h * h - 6.)
            .rounded(px(8.))
            .overflow_hidden()
            .when(!self.wall.slots[i].is_some_and(|p| p.live.is_some()), |e| {
                e.bg(rgb(0x101114))
            });
        if let Some(p) = self.wall.slots[i] {
            if p.live.is_some() {
                let hint = self.wall.status[p.room].hint();
                if !hint.is_empty() {
                    tile = tile.child(
                        div()
                            .absolute()
                            .size_full()
                            .flex()
                            .justify_center()
                            .items_center()
                            .bg(rgb(0x101114))
                            .child(label(hint, 16., MUTED)),
                    );
                }
            } else {
                tile = tile.child(
                    img(self.art[p.room].clone())
                        .absolute()
                        .size_full()
                        .rounded(px(8.))
                        .object_fit(ObjectFit::Cover),
                );
            }
            if p.comments {
                tile = tile.child(
                    div()
                        .absolute()
                        .top(px(top + 68.))
                        .right(px(30.))
                        .rounded(px(8.))
                        .px(px(10.))
                        .bg(rgba(0x10111477))
                        .child(label("这也太好看了！   ·   演示弹幕", 16., WHITE)),
                );
            }
            if p.paused {
                tile = tile.child(
                    div()
                        .absolute()
                        .size_full()
                        .flex()
                        .justify_center()
                        .items_center()
                        .rounded(px(8.))
                        .bg(rgba(0x00000044))
                        .child(
                            surface()
                                .w(px(104.))
                                .h(px(42.))
                                .gap(px(7.))
                                .child(icon("pause", 16., WHITE))
                                .child(label("已暂停", 15., WHITE)),
                        ),
                );
            }
            if controls {
                let bottom =
                    if r.y + r.h < 0.99 || self.wall.dock == Dock::Bar && !self.wall.fullscreen {
                        6.
                    } else if self.wall.fullscreen || (self.wall.dock == Dock::Tabs && r.x > 0.) {
                        33.
                    } else {
                        94.
                    };
                tile = tile.child(self.controls(p, top, bottom, cx));
                if p.live.is_none() && p.refreshes > 0 {
                    tile = tile.child(
                        div()
                            .absolute()
                            .top(px(top + 60.))
                            .left(px(10.))
                            .rounded(px(8.))
                            .px(px(8.))
                            .bg(rgba(GLASS))
                            .child(label(format!("演示刷新 · {}", p.refreshes), 12., WHITE)),
                    );
                }
            }
        }
        if target || (controls && !self.wall.fullscreen) {
            tile = tile.child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(8.))
                    .border(px(if target { 3. } else { 2. }))
                    .border_color(rgb(BLUE))
                    .when(target, |e| e.bg(rgba(0x00a1d633))),
            );
        }
        tap(tile, Action::Select(i), cx)
    }

    fn wall(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        if self.wall.fullscreen {
            return self.tile(self.wall.selected.unwrap(), cells(0)[0], width, height, cx);
        }
        let mut wall = div().size_full();
        for (i, r) in self
            .wall
            .rectangles(self.wall.preset)
            .into_iter()
            .enumerate()
        {
            wall = wall.child(self.tile(i, r, width, height, cx));
        }
        if self.wall.preset == 2 && self.visible && !self.wall.drawer_open() {
            wall = wall.child(
                at(width * self.wall.split - 2., height * 0.5 - 26., 4., 52.)
                    .bg(rgb(if self.divider.is_some() { BLUE } else { MUTED }))
                    .rounded_full(),
            );
        }
        if self.visible && !self.wall.drawer_open() && self.wall.dock != Dock::Bar {
            wall = wall.child(tap(
                at(16., height - 87., 48., 48.)
                    .bg(rgba(0x25272cf5))
                    .border_1()
                    .border_color(rgba(0xffffff40))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("layout", 23., WHITE)),
                Action::Layouts,
                cx,
            ));
        }
        wall
    }

    fn page(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        if self.wall.page == Page::Mine {
            return self.mine(w, h, cx);
        }
        let t = Theme::new(self.wall.profile.prefs.light);
        let title = PAGES.iter().find(|p| p.0 == self.wall.page).unwrap().1;
        let tabs = self.wall.dock == Dock::Tabs;
        let bottom = if tabs { 48. } else { 128. };
        let width = (w - 88.).min((h - 82. - bottom) * 16. / 9.).min(1080.);
        let x = (w - width) / 2.;
        let mut page = div().size_full().bg(rgb(t.bg));
        if !tabs {
            page = page.child(
                at(x, 22., width, 54.)
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(label(title, 20., t.text).font_weight(FontWeight::BOLD))
                    .child(label("本地演示", 14., t.muted)),
            );
        }
        if self.wall.page == Page::Follows {
            let cw = (width - 18.) / 2.;
            let ch = cw * 9. / 16.;
            for i in 0..ROOMS.len() {
                page = page.child(self.room_card(
                    i,
                    x + (i % 2) as f32 * (cw + 18.),
                    82. + (i / 2) as f32 * (ch + 16.),
                    cw,
                    ch,
                    cx,
                ));
            }
        }
        page
    }

    fn miniature(
        &self,
        preset: usize,
        width: f32,
        height: f32,
        place: bool,
        cx: &Context<Self>,
    ) -> Div {
        let mut grid = div().relative().w(px(width)).h(px(height));
        for (i, r) in self.wall.rectangles(preset).into_iter().enumerate() {
            let mut box_ = at(
                r.x * width + 2.,
                r.y * height + 2.,
                r.w * width - 4.,
                r.h * height - 4.,
            )
            .rounded(px(4.))
            .overflow_hidden()
            .bg(rgb(if place {
                BG
            } else if self.wall.preset == preset {
                BLUE
            } else {
                0x868b94
            }))
            .border_1()
            .border_color(rgba(0xffffff60))
            .flex()
            .items_center()
            .justify_center();
            if place {
                if let Some(p) = self.wall.slots[i] {
                    box_ = box_
                        .when(p.live.is_none(), |b| {
                            b.child(
                                img(self.art[p.room].clone())
                                    .absolute()
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                        })
                        .child(surface().px(px(10.)).h(px(32.)).child(label(
                            p.title(),
                            14.,
                            WHITE,
                        )));
                } else {
                    box_ = box_.child(label("空位", 15., MUTED));
                }
                box_ = tap(box_, Action::Place(i), cx);
            }
            grid = grid.child(box_);
        }
        grid
    }

    fn dialog(&self, overlay: Overlay, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let (title, body) = match overlay {
            Overlay::Layouts => {
                let cw = ((width - 110.) / 4.).min(216.);
                let ch = ((height - 180.) / 3.).min(138.);
                let mut body = div().w(px(cw * 4. + 36.)).h(px(ch * 3. + 24.)).relative();
                for (i, (title, _)) in PRESETS.iter().enumerate() {
                    let selected = self.wall.preset == i;
                    let card = at(
                        (i % 4) as f32 * (cw + 12.),
                        (i / 4) as f32 * (ch + 12.),
                        cw,
                        ch,
                    )
                    .bg(rgb(if selected { 0x233e4a } else { PANEL }))
                    .border_1()
                    .border_color(rgb(if selected { BLUE } else { 0x45484f }))
                    .rounded(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .items_center()
                    .justify_center()
                    .child(self.miniature(i, 128., (ch - 44.).min(72.), false, cx))
                    .child(label(*title, 15., WHITE));
                    body = body.child(tap(card, Action::Layout(i), cx));
                }
                ("布局预设".to_string(), body)
            }
            Overlay::Place(room) => {
                let w = (width - 100.).min((height - 180.) * 16. / 9.).min(680.);
                (
                    format!("放置「{}」", ROOMS[room].0),
                    self.miniature(self.wall.preset, w, w * 9. / 16., true, cx),
                )
            }
            Overlay::Replace { .. } | Overlay::Shrink(_) => {
                let (title, confirm) = match overlay {
                    Overlay::Replace { room, slot } => (
                        format!(
                            "用{}替换{}？",
                            ROOMS[room].0,
                            self.wall.slots[slot].unwrap().title()
                        ),
                        Action::Replace,
                    ),
                    Overlay::Shrink(preset) => {
                        let lost = self.wall.slots[cells(preset).len()..]
                            .iter()
                            .flatten()
                            .map(|p| p.title())
                            .collect::<Vec<_>>()
                            .join("、");
                        (format!("布局缩小将关闭 {lost}"), Action::Layout(preset))
                    }
                    _ => unreachable!(),
                };
                let body = div()
                    .flex()
                    .gap(px(14.))
                    .child(tap(
                        surface()
                            .w(px(156.))
                            .h(px(46.))
                            .child(label("取消", 16., WHITE)),
                        Action::Dismiss,
                        cx,
                    ))
                    .child(tap(
                        surface()
                            .w(px(156.))
                            .h(px(46.))
                            .bg(rgb(BLUE))
                            .child(label("确认", 16., WHITE)),
                        confirm,
                        cx,
                    ));

                (title, body)
            }
            Overlay::Quality => {
                let p = self.wall.slots[self.wall.selected.unwrap()].unwrap();
                let (q, choices) = if p.live.is_some() {
                    let status = &self.wall.status[p.room];
                    (status.current, status.choices.clone())
                } else {
                    (
                        p.quality,
                        QUALITY
                            .iter()
                            .enumerate()
                            .map(|(i, t)| (i, t.to_string()))
                            .collect(),
                    )
                };
                let mut body = div().flex().flex_col().gap(px(6.));
                if choices.is_empty() {
                    body = body.child(label("暂无可选档位", 15., MUTED));
                }
                for (i, title) in choices {
                    let row = surface()
                        .rounded(px(8.))
                        .w(px(256.))
                        .h(px(48.))
                        .bg(rgb(PANEL))
                        .gap(px(10.))
                        .child(label(title, 16., WHITE))
                        .when(i == q, |node| node.child(icon("check", 18., 0x48d0ff)));
                    body = body.child(tap(row, Action::Quality(i), cx));
                }
                (
                    if p.live.is_some() {
                        "实际画质".to_string()
                    } else {
                        "画质 · 演示".to_string()
                    },
                    body,
                )
            }
        };
        let head = div()
            .w_full()
            .h(px(44.))
            .flex()
            .items_center()
            .gap(px(18.))
            .justify_between()
            .child(label(title, 19., WHITE).font_weight(FontWeight::SEMIBOLD))
            .child(tap(
                surface()
                    .size(px(40.))
                    .rounded_full()
                    .child(icon("close", 18., WHITE)),
                Action::Dismiss,
                cx,
            ));
        let panel = div()
            .p(px(20.))
            .rounded(px(20.))
            .bg(rgb(BG))
            .border_1()
            .border_color(rgb(0x474b52))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(head)
            .child(body);
        tap(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00000094))
                .child(tap(panel, Action::Stay, cx)),
            Action::Dismiss,
            cx,
        )
    }
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let w = f32::from(size.width);
        let h = f32::from(size.height);
        let outputs = self.wall.outputs(w, h, window.scale_factor(), self.visible);
        let snapshot=serde_json::json!({"back":self.wall.page!=Page::Wall || self.wall.fullscreen || self.wall.overlay.is_some(),"outputs":outputs}).to_string();
        if snapshot != self.last_output {
            if let Err(e) = crate::video_bridge::apply(&snapshot) {
                log::error!("Video output: {e}");
            } else {
                self.last_output = snapshot;
            }
        }
        let body = if self.wall.page == Page::Wall || self.wall.drawer_open() {
            self.wall(w, self.wall.content_height(h, self.visible), cx)
                .into_any_element()
        } else if self.wall.dock == Dock::Tabs {
            let key = PAGES.iter().find(|p| p.0 == self.wall.page).unwrap().2;
            self.page(w, h, cx)
                .with_animation(
                    key,
                    Animation::new(Duration::from_millis(160))
                        .with_easing(|t| 1. - (1. - t).powi(3)),
                    |body, t| body.relative().left(px(16. * (1. - t))),
                )
                .into_any_element()
        } else {
            self.page(w, h, cx).into_any_element()
        };
        let long_press = cx.listener(Self::long_press);
        let events = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                    if phase.bubble() {
                        long_press(event, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .when(
                self.wall.page != Page::Wall && !self.wall.drawer_open(),
                |e| e.bg(rgb(Theme::new(self.wall.profile.prefs.light).bg)),
            )
            .font_family("Noto Sans CJK SC")
            .text_color(rgb(WHITE))
            .child(body)
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape"
                    && (v.wall.page != Page::Wall || v.wall.overlay.is_some() || v.wall.fullscreen)
                {
                    cx.stop_propagation();
                    v.activate(Action::Back, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, _, cx| view.activate(Action::Stay, cx)),
            )
            .child(events)
            .when(self.wall.drawer_open(), |root| {
                root.child(self.drawer(w, h, cx))
            })
            .when(self.wall.tabs_visible(self.visible), |root| {
                root.child(self.top_tabs(w, cx))
            })
            .when(
                self.visible && !self.wall.fullscreen && self.wall.dock != Dock::Tabs,
                |root| root.child(self.dock(w, h, cx)),
            )
            .when_some(self.wall.overlay, |root, overlay| {
                root.child(self.dialog(overlay, w, h, cx))
            })
    }
}
