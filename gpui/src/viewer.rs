#[cfg(feature = "developer-tools")]
use crate::artwork::picture;
use crate::preference;
use crate::{
    artwork::icon,
    layout::{cells, Rect},
    model::{Action, Dock, Overlay, Page, Preview, Wall, DOCKS, QUALITY, TAB_HEIGHT},
};
#[cfg(target_os = "android")]
use ::jni::{jni_sig, jni_str};
use gpui::{prelude::*, *};
#[cfg(target_os = "android")]
use gpui_mobile::android::jni;
#[cfg(all(target_os = "windows", feature = "windows-preview"))]
pub(crate) mod desktop;
#[cfg(all(target_os = "windows", feature = "windows-preview"))]
use desktop::motion_enabled;
use std::{path::PathBuf, sync::Arc, time::Duration};

#[cfg(target_os = "android")]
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
#[cfg(target_os = "android")]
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

mod account_panel;
mod chat_panel;
mod combo_panel;
mod design;
mod follow_actions;
mod follow_panel;
mod follows;
use crate::following::{FollowAction as F, Following, Panel as FollowPanel};
use std::cell::{Cell, RefCell};
mod editor;
mod gestures;
mod mine;
mod mixer;
mod monitor_page;
mod player_controls;
mod transfer_panel;
use crate::profile::Edit;
use crate::{audio::AudioAction, gestures::GestureAction, grid::GridAction, snapshot};
use design::*;
use std::time::Instant;
const PAGES: [(Page, &str, &str); 3] = [
    (Page::Wall, "直播墙", "wall"),
    (Page::Follows, "关注", "heart"),
    (Page::Mine, "我的", "person"),
];

struct Viewer {
    #[cfg(all(target_os = "windows", feature = "windows-preview"))]
    desktop: desktop::PreviewWindow,
    wall: Wall,
    transfer: transfer_panel::Transfer,
    combos: crate::combinations::Editor,
    accounts: crate::accounts::Accounts,
    monitor: crate::monitor::Monitor,
    notice_timer: Option<Task<()>>,
    diagnostics: crate::diagnostics::Diagnostics,
    chat: crate::chat::Chat,
    chat_expiry: Option<Task<()>>,
    chat_drag: Option<chat_panel::Drag>,
    touch_dot: Option<(f32, f32)>,
    touch_timer: Option<Task<()>>,
    follows: Following,
    follow_press: Option<Task<()>>,
    photos: RefCell<follow_actions::Photos>,
    list: UniformListScrollHandle,
    button_press: Option<ButtonPress>,
    mine_scroll: mine::ProfileScroll,
    columns: Cell<usize>,
    anchor: Cell<Option<usize>>,
    last_output: String,
    in_picture: bool,
    data_dir: Option<PathBuf>,
    #[cfg(feature = "developer-tools")]
    art: [Arc<RenderImage>; 4],
    visible: bool,
    idle: Option<Task<()>>,
    divider: Option<crate::grid::Divider>,
    gesture: gestures::Interaction,
    expiry: Option<Task<()>>,
    scheduled: Option<Instant>,
    saved: std::cell::RefCell<Vec<u8>>,
    warning: std::cell::Cell<Option<&'static str>>,
    drag: Option<(usize, Option<usize>)>,
    animate_switch: bool,
}

impl Viewer {
    fn offline_preview(&self) -> bool {
        #[cfg(target_os = "windows")]
        return !crate::video_bridge::is_live();
        #[cfg(target_os = "android")]
        false
    }
    fn new(data_dir: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let mut warning = None;
        let mut wall = Wall::default();
        let data_dir = data_dir.filter(|dir| {
            if crate::transfer::transaction::recover(dir).is_err() {
                warning = Some("备份恢复未完成，已暂停本机读写。请清理空间后重启");
                false
            } else {
                for name in ["transfer-in.tmp", "transfer-out.tmp"] {
                    let _ = std::fs::remove_file(dir.join(name));
                }
                true
            }
        });
        if let Some(dir) = &data_dir {
            wall = snapshot::load(dir).unwrap_or_else(|_| {
                warning = Some("上次的直播墙无法读取，已保留原文件");
                Wall::default()
            });
            wall.dock = preference::load(dir);
            if let Some((options, auto)) = preference::read_options(dir) {
                wall.profile.prefs = options;
                wall.auto_hide = auto;
            }
        }
        #[cfg(target_os = "android")]
        if let Some(win) = jni::platform().and_then(|p| p.primary_window()) {
            win.set_transparent(true);
        }
        cx.set_reduce_motion(wall.profile.prefs.reduced || !motion_enabled());
        let events = crate::video_bridge::connect();
        let saved = wall.encode().unwrap_or_default();
        Self::apply_orientation(&wall);
        cx.spawn(async move |this, cx| {
            while let Ok((id, generation, data)) = events.recv().await {
                if this
                    .update(cx, |view, cx| {
                        #[cfg(all(target_os = "windows", feature = "windows-preview"))]
                        if view.desktop_event(id, generation, &data, cx) {
                            return;
                        }
                        if id == 0 && data == "back" {
                            view.activate(Action::Back, cx);
                        } else if id == 0 {
                            if let Some(hour) = data.strip_prefix("local-hour:") {
                                if let Ok(n) = hour.parse::<u8>() {
                                    view.monitor.hour = n;
                                }
                            } else if let Some(report) = data.strip_prefix("accounts:") {
                                view.accounts.update(report);
                            } else if let Some(report) = data.strip_prefix("import:") {
                                view.accounts.preview(report);
                            } else if let Some(result) = data.strip_prefix("transfer:") {
                                view.transfer_response(result, cx);
                            } else if let Some(report) = data.strip_prefix("diagnostics:") {
                                view.diagnostics.update(report);
                            } else if generation == combo_panel::INPUT {
                                view.combo_input(&data)
                            } else if generation == chat_panel::INPUT {
                                view.chat_input(&data);
                            } else if generation != 0 {
                                view.follow_event(generation, &data, cx);
                                if view.wall.overlay == Some(Overlay::Follow) {
                                    view.wake(cx)
                                }
                            } else if data == "picture:enter" || data == "picture:exit" {
                                view.in_picture = data == "picture:enter";
                                view.cancel_gesture();
                                if !view.in_picture {
                                    // Reapply changes such as loss of audio focus during PiP.
                                    view.last_output.clear();
                                    view.wake(cx);
                                }
                            } else if data == "foreground" {
                                view.follows.foreground = true;
                                view.verify_next();
                                if view.monitor_needed() && view.follows.pending() == 0 {
                                    view.refresh_follows()
                                } else {
                                    view.refresh_next()
                                }
                            } else if data == "background" {
                                view.button_press = None;
                                view.follows.foreground = false;
                                view.notice_timer = None;
                                view.monitor.notices.clear();
                            }
                            if data == "cancel" {
                                view.cancel_gesture();
                                view.wake(cx);
                            }
                            if data == "silence" {
                                view.wall.audio.silent = true;
                                view.persist();
                            }
                            if let Some(name) = data.strip_prefix("name:") {
                                if view.wall.overlay == Some(Overlay::Editor) {
                                    view.wall.layouts.rename(name);
                                }
                            }
                            cx.notify();
                        } else if let Some(event) = data.strip_prefix("chat:") {
                            if view
                                .chat
                                .receive(&view.wall, id, generation, event, Instant::now())
                            {
                                view.expire_chat(cx);
                                cx.notify();
                            }
                        } else if view.wall.receive(id, generation, &data) {
                            if let Some(slot) = view.wall.room_slot(id) {
                                if let Some(p) = view.wall.slots[slot] {
                                    if view.wall.status[p.room].state == "frame" {
                                        view.watch_started(id);
                                    }
                                }
                            }
                            view.check_target();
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
            #[cfg(all(target_os = "windows", feature = "windows-preview"))]
            desktop: desktop::PreviewWindow::new(cx),
            last_output: String::new(),
            in_picture: false,
            accounts: Default::default(),
            transfer: Default::default(),
            combos: Default::default(),
            monitor: Default::default(),
            notice_timer: None,
            diagnostics: Default::default(),
            chat: Self::load_chat(data_dir.as_deref()),
            chat_expiry: None,
            chat_drag: None,
            touch_dot: None,
            touch_timer: None,
            follows: Following::new(data_dir.as_deref()),
            follow_press: None,
            list: UniformListScrollHandle::new(),
            button_press: None,
            mine_scroll: Default::default(),
            columns: Cell::new(1),
            anchor: Cell::new(None),
            photos: Default::default(),
            wall,
            data_dir,
            #[cfg(feature = "developer-tools")]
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
            gesture: Default::default(),
            saved: std::cell::RefCell::new(saved),
            expiry: None,
            scheduled: None,
            warning: std::cell::Cell::new(warning),
            animate_switch: false,
        };
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(60))
                .await;
            if this
                .update(cx, |view, cx| {
                    if view.follows.foreground
                        && (view.wall.page == Page::Follows
                            || view.follows.target.is_some()
                            || view.monitor_needed())
                    {
                        if view.monitor.skip > 0 {
                            view.monitor.skip -= 1;
                        } else {
                            view.refresh_follows();
                        }
                        cx.notify()
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
        #[cfg(target_os = "windows")]
        let live_preview = crate::video_bridge::is_live();
        #[cfg(target_os = "android")]
        let live_preview = false;
        if live_preview || view.monitor_needed() {
            view.refresh_follows()
        }
        view.account_action(crate::accounts::Edit::Load);
        view.wake(cx);
        view
    }

    fn apply_orientation(w: &Wall) {
        crate::video_bridge::command(if !w.rotation.locked {
            "auto"
        } else if w.rotation.portrait {
            "portrait"
        } else {
            "landscape"
        });
    }

    fn persist(&self) {
        let Some(dir) = &self.data_dir else { return };
        let result = self.wall.encode().and_then(|bytes| {
            if self.saved.borrow().as_slice() != bytes.as_slice() {
                snapshot::save(dir, &bytes)?;
                self.saved.replace(bytes);
                self.warning.set(None);
            }
            Ok(())
        });
        if let Err(error) = result {
            log::warn!("Wall save failed: {}", error.kind());
            self.warning.set(Some("直播墙保存失败，轻触重试"));
        }
    }

    fn sync_orientation(&mut self, portrait: bool, cx: &mut Context<Self>) {
        let now = Instant::now();
        let changed = self.wall.expire(now);
        if self.wall.rotation.portrait != portrait && !self.wall.rotation.locked {
            self.cancel_gesture();
            self.wall.rotate(portrait, now);
            if self.follows.target.is_some() {
                self.follows.cancel_target();
                self.follows.message = "布局已变化，请重新选择位置".into();
                self.follows.panel = Some(FollowPanel::Error);
                self.wall.overlay = Some(Overlay::Follow);
            } else {
                self.follows.cancel_input()
            }
            log::info!(
                "rotate portrait={portrait} layout={} pending={}",
                self.wall.preset,
                self.wall.rotation.pending()
            );
            self.wake(cx);
            self.persist();
        } else if changed {
            self.persist();
        }
        let deadline = self.wall.rotation.deadline();
        if self.scheduled != deadline {
            self.scheduled = deadline;
            self.expiry = deadline.map(|t| {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(t.saturating_duration_since(Instant::now()))
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        view.scheduled = None;
                        let panel = view.wall.overlay == Some(Overlay::Parked);
                        if view.wall.expire(Instant::now()) {
                            if panel && view.wall.overlay.is_none() {
                                view.wake(cx);
                            }
                            view.persist();
                        }
                        cx.notify();
                    });
                })
            });
        }
    }

    fn wake(&mut self, cx: &mut Context<Self>) {
        self.visible = true;
        self.idle = None;
        if self.wall.auto_hide
            && self.button_press.is_none()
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

    fn cancel_button(&mut self, cx: &mut Context<Self>) {
        if self.button_press.take().is_some() {
            self.wake(cx);
            cx.notify();
        }
    }

    fn activate(&mut self, action: Action, cx: &mut Context<Self>) {
        self.button_press = None;
        if let Action::Transfer(edit) = action {
            self.edit_transfer(edit, cx);
            return;
        }
        if self.transfer.open() && self.wall.page == Page::Mine && self.wall.overlay.is_none() {
            if self.transfer.busy_file()
                && matches!(action, Action::Back | Action::Page(_) | Action::Profile(_))
            {
                return;
            }
            if action == Action::Back {
                self.edit_transfer(crate::transfer::Edit::Back, cx);
                return;
            }
            if matches!(action, Action::Profile(_) | Action::Page(_)) {
                self.transfer = Default::default();
            }
        }
        if let Action::Combination(edit) = action {
            self.edit_combo(edit, cx);
            return;
        }
        if self.wall.overlay == Some(Overlay::Combinations)
            && matches!(action, Action::Back | Action::Dismiss)
        {
            self.edit_combo(crate::combinations::Edit::Cancel, cx);
            return;
        }
        if let Action::Monitor(edit) = action {
            self.edit_monitor(edit, cx);
            cx.notify();
            return;
        }
        if let Action::Account(edit) = action {
            self.account_action(edit);
            cx.notify();
            return;
        }
        if let Action::Chat(edit) = action {
            self.edit_chat(edit, cx);
            return;
        }
        if action == Action::Gesture(GestureAction::Comments) {
            self.chat.tab = 0;
        }
        if let Action::Diagnostic(control) = action {
            if let Some(command) = self.diagnostics.control(control) {
                crate::video_bridge::command(command);
            }
            cx.notify();
            return;
        }
        if action != Action::Stay {
            self.cancel_gesture();
        }
        if self.visible
            || matches!(
                action,
                Action::Gesture(_)
                    | Action::Audio(_)
                    | Action::Fullscreen
                    | Action::Comments
                    | Action::Pause
                    | Action::Sound
                    | Action::Back
            )
            || matches!(action, Action::Select(i) if self.wall.slots[i].is_some())
        {
            let previous = self.wall.page;
            let old = (self.wall.profile.prefs, self.wall.auto_hide);
            if action == Action::RetrySave {
                self.warning.set(None);
            }
            if !self.route_follow(action) {
                self.wall.act(action)
            }
            if previous != self.wall.page && self.wall.page == Page::Follows
                || matches!(
                    action,
                    Action::Profile(Edit::Open(crate::profile::Section::Monitor) | Edit::Detail(5))
                )
            {
                self.refresh_follows()
            }
            if action == Action::Orientation {
                Self::apply_orientation(&self.wall);
            }
            if action == Action::Grid(GridAction::Rename) {
                crate::video_bridge::command(&format!("name:{}", self.wall.layouts.draft_name()));
            }
            if self.wall.overlay != Some(Overlay::Editor) {
                self.wall.layouts.draft = None;
            }
            if action != Action::Stay {
                self.persist();
            }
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
                Action::HideControls | Action::Profile(Edit::Light | Edit::Reduced | Edit::Labels)
            ) {
                self.animate_switch = true;
            }
            #[cfg(feature = "developer-tools")]
            if matches!(action, Action::Profile(Edit::Sample)) {
                self.animate_switch = true;
            }
            if self.animate_switch || self.wall.page != previous {
                cx.set_reduce_motion(self.wall.profile.prefs.reduced || !motion_enabled());
            }
            if let (Action::Style(dock), Some(dir)) = (action, &self.data_dir) {
                if let Err(error) = preference::save(dir, dock) {
                    log::warn!("Unable to save dock style: {error}");
                }
            }
        }
        let kind = match action {
            Action::Pause => "Pause",
            Action::Sound => "Sound",
            Action::Refresh => "Refresh",
            Action::Quality(_) | Action::AutoQuality => "Quality",
            Action::Remove => "Remove",
            Action::Fullscreen => "Fullscreen",
            Action::Follow(_) => "Follow",
            Action::Page(_) => "Page",
            Action::Layout(_) => "Layout",
            Action::Audio(_) => "Audio",
            _ => "Control",
        };
        if self.diagnostics.active() && action != Action::Stay {
            let slot = self.wall.selected.map_or(0, |i| i + 1);
            crate::video_bridge::command(&format!("tap:{kind}:{slot}"));
        }
        log::info!(
            "tap {kind} page={:?} layout={} selected={:?} fullscreen={}",
            self.wall.page,
            self.wall.preset,
            self.wall.selected,
            self.wall.fullscreen
        );
        self.wake(cx);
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
            .when(on_wall && width >= 700. && self.diagnostics.active(), |e| {
                e.child(self.mark_problem(width - 132., 4., cx))
            })
    }

    fn dock(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let bar = self.wall.dock == Dock::Bar;
        let narrow = bar && width < 520.;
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
        .gap(px(if narrow {
            4.
        } else if bar {
            18.
        } else {
            5.
        }))
        .bg(if bar { rgb(t.rail) } else { rgba(0x181c23ed) })
        .when(bar, |e| e.pb(px(29.)).border_t_1())
        .when(!bar, |e| e.rounded(px(17.)).border_1())
        .border_color(if bar { rgb(t.line) } else { rgba(0xffffff38) });
        for (page, title, glyph) in self.pages() {
            let active = self.wall.page == page;
            let color = if bar {
                if active {
                    t.accent
                } else {
                    t.muted
                }
            } else if active {
                0x4dd1ff
            } else {
                WHITE
            };
            let item = div()
                .w(px(if narrow {
                    (width - 114.) / 3.
                } else if bar {
                    104.
                } else {
                    96.
                }))
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .rounded(px(10.))
                .when(active, |e| e.font_weight(FontWeight::SEMIBOLD))
                .when(active && !bar, |e| e.bg(rgba(0x00a1d62e)))
                .when(active && bar, |e| e.bg(rgb(t.selected)))
                .child(icon(glyph, 21., color))
                .when(self.wall.profile.prefs.labels, |e| {
                    e.child(label(title, 15., color))
                });
            dock = dock.child(tap(item, Action::Page(page), cx));
        }
        if bar && self.wall.page == Page::Wall {
            let name = self.wall.layouts.name(self.wall.preset).to_owned();
            let used = self.wall.slots[..self.wall.capacity()]
                .iter()
                .flatten()
                .count();
            dock = dock
                .child(tap(
                    at(16., 6., ((width - 348.) / 2. - 20.).clamp(48., 222.), 48.)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(icon("layout", 21., t.text))
                        .when(width >= 600., |node| {
                            node.child(follows::clipped(name, 15., t.text).min_w_0())
                        })
                        .when(!narrow, |e| e.child(icon("down", 14., t.muted))),
                    Action::Layouts,
                    cx,
                ))
                .when(
                    width >= 720. && (!self.diagnostics.active() || width >= 1030.),
                    |d| {
                        d.child(
                            at(width - 180., 8., 155., 44.)
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(10.))
                                .child(div().size(px(7.)).rounded_full().bg(rgb(BLUE)))
                                .child(label(
                                    if used == 0 {
                                        format!("{} 个空位", self.wall.capacity())
                                    } else if self
                                        .wall
                                        .slots
                                        .iter()
                                        .flatten()
                                        .any(|p| p.live.is_some())
                                    {
                                        format!("{used} / {} 路画面", self.wall.capacity())
                                    } else {
                                        format!("{used} 路画面   ·   待替换")
                                    },
                                    14.,
                                    t.muted,
                                )),
                        )
                    },
                );
        }
        if self.diagnostics.active() && self.wall.page == Page::Wall && width >= 700. {
            dock = dock.child(self.mark_problem(
                if bar && width >= 1030. {
                    width - 304.
                } else if bar {
                    width - 130.
                } else {
                    w + 12.
                },
                if bar { 8. } else { 6. },
                cx,
            ));
        }
        tap(dock, Action::Stay, cx)
    }

    fn mark_problem(&self, x: f32, y: f32, cx: &Context<Self>) -> Div {
        tap(
            at(x, y, 108., 44.)
                .rounded(px(10.))
                .bg(rgb(0x18566b))
                .flex()
                .items_center()
                .justify_center()
                .child(self.overlay_guard())
                .child(label("●  标记问题", 14., WHITE)),
            Action::Diagnostic(crate::diagnostics::Control::Mark),
            cx,
        )
    }

    fn drawer(&self, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let width = (w - 60.).min(1010.);
        let count = if width >= 840. { 4 } else { 3 };
        let cw = (width - 32. - 12. * (count - 1) as f32) / count as f32;
        let ch = cw * 9. / 16.;
        let mut sheet = at((w - width) / 2., h - ch - 190., width, ch + 84.)
            .bg(rgb(t.rail))
            .border_1()
            .border_color(rgb(t.line))
            .rounded(px(16.))
            .occlude()
            .child(
                at(18., 8., width - 36., 40.)
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(label("我的关注", 18., t.text).font_weight(FontWeight::SEMIBOLD))
                    .child(tap(
                        label("查看全部 ›", 15., t.accent).h(px(48.)).px(px(10.)),
                        Action::AllFollows,
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(tap(
                        div()
                            .size(px(48.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .child(icon("close", 18., t.text)),
                        Action::Page(Page::Wall),
                        cx,
                    )),
            );
        let ids = self
            .follows
            .visible
            .iter()
            .copied()
            .take(count)
            .collect::<Vec<_>>();
        if ids.is_empty() {
            sheet = sheet.child(tap(
                at(16., 54., width - 32., ch)
                    .rounded(px(12.))
                    .bg(rgb(t.card))
                    .flex()
                    .justify_center()
                    .items_center()
                    .child(label("查看全部关注或添加主播 ›", 16., t.text)),
                Action::AllFollows,
                cx,
            ))
        }
        for (pos, i) in ids.into_iter().enumerate() {
            sheet = sheet.child(
                at(16. + pos as f32 * (cw + 12.), 54., cw, ch).child(self.follow_card(
                    i,
                    cw,
                    ch,
                    crate::catalog::View::Cover,
                    t,
                    cx,
                )),
            );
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

    fn tile(&self, i: usize, r: Rect, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let top = self.wall.tile_top_inset(r.y == 0., self.visible);
        let focus = self.wall.selected == Some(i);
        let target = self.drag.is_some_and(|(_, target)| target == Some(i));
        let controls = self.visible && focus && self.drag.is_none() && !self.wall.drawer_open();
        let width = r.w * w - 6.;
        let bottom = if !self.visible
            || r.y + r.h < 0.99
            || self.wall.dock == Dock::Bar && !self.wall.fullscreen
        {
            6.
        } else if self.wall.fullscreen || (self.wall.dock == Dock::Tabs && r.x > 0.) {
            33.
        } else {
            94.
        };
        let available = r.h * h - 6. - top - bottom;
        let mut tile = at(r.x * w + 3., r.y * h + 3., r.w * w - 6., r.h * h - 6.)
            .rounded(px(8.))
            .overflow_hidden()
            .when(!self.wall.slots[i].is_some_and(|p| p.live.is_some()), |e| {
                e.bg(rgb(0x101114))
            });
        if let Some(p) = self.wall.slots[i] {
            if p.missing {
                tile = tile.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(label("平台不可用", 15., MUTED)),
                );
                if controls {
                    tile = tile.child(tap(
                        surface()
                            .size(px(44.))
                            .absolute()
                            .top(px(top + 4.))
                            .right(px(4.))
                            .child(icon("close", 18., WHITE))
                            .child(self.gesture_guard(Action::Remove, cx)),
                        Action::Remove,
                        cx,
                    ));
                    let pick = Action::Follow(F::InPlace(i));
                    tile = tile.child(tap(
                        surface()
                            .absolute()
                            .left(px((r.w * w / 2. - 61.).max(0.)))
                            .top(px((r.h * h / 2. + 12.).min((r.h * h - 54.).max(0.))))
                            .w(px(118.))
                            .h(px(46.))
                            .bg(rgb(0x007ba8))
                            .child(label("替换主播", 15., WHITE))
                            .child(self.gesture_guard(pick, cx)),
                        pick,
                        cx,
                    ));
                }
            } else if p.live.is_some() {
                #[cfg(all(target_os = "windows", feature = "windows-preview"))]
                {
                    tile = self.desktop_tile(tile, p, r.w * w - 6., r.h * h - 6., controls);
                }
                if self.diagnostics.active() {
                    let stats = self.diagnostics.label(i);
                    if self.diagnostics.bounds {
                        tile = tile.border_1().border_color(rgb(0x7ee8ac));
                    }
                    if !stats.is_empty() {
                        tile = tile.child(
                            div()
                                .absolute()
                                .left(px(8.))
                                .top(px(top + if controls { 60. } else { 6. }))
                                .px(px(6.))
                                .py(px(4.))
                                .bg(rgba(0x15171ce6))
                                .rounded(px(5.))
                                .max_w(px((w * r.w - 24.).max(0.)))
                                .text_size(px(12.))
                                .child(stats),
                        );
                    }
                }
                if !self.wall.status[p.room].tile_hint(p.paused).is_empty() {
                    tile = tile
                        .child(self.playback_message(i, p, width, available, top, controls, cx));
                }
            }
            #[cfg(feature = "developer-tools")]
            if p.live.is_none() && !p.missing {
                let zoom = self.wall.video_zoom(p);
                let (iw, ih) = (r.w * w - 6., r.h * h - 6.);
                tile = tile.child(
                    img(self.art[p.room].clone())
                        .absolute()
                        .left(px((1. - zoom) * iw / 2.))
                        .top(px((1. - zoom) * ih / 2.))
                        .w(px(zoom * iw))
                        .h(px(zoom * ih))
                        .rounded(px(8.))
                        .object_fit(ObjectFit::Cover),
                );
            }
            if let Some(id) = p.live.filter(|_| {
                p.comments
                    && controls
                    && !p.paused
                    && width >= 260.
                    && available >= 180.
                    && self.wall.status[p.room].state == "frame"
            }) {
                tile = tile.child(
                    label(
                        if cfg!(target_os = "windows") {
                            "Windows 预览暂不接收弹幕".to_owned()
                        } else {
                            format!("弹幕 · {}", self.chat.status(id))
                        },
                        12.,
                        WHITE,
                    )
                    .absolute()
                    .right(px(14.))
                    .bottom(px(bottom + 58.))
                    .rounded(px(6.))
                    .bg(rgba(0x191d23b8))
                    .px(px(8.))
                    .h(px(24.)),
                );
            }
            #[cfg(feature = "developer-tools")]
            if p.comments && p.live.is_none() && !p.missing {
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
            if controls && !p.missing {
                // Keep hit targets usable even at the minimum grid spacing.
                if self.wall.status[p.room].compact_controls(width, available) {
                    let compact = tap(
                        surface()
                            .absolute()
                            .right(px(4.))
                            .top(px(top + 4.))
                            .w(px(54.))
                            .h(px(48.))
                            .bg(rgba(0x101114d9))
                            .child(label("•••", 18., WHITE))
                            .child(self.gesture_guard(Action::Compact, cx)),
                        Action::Compact,
                        cx,
                    );
                    tile = tile.child(compact);
                } else {
                    tile = tile.child(self.controls(p, width, top, bottom, cx));
                }
                #[cfg(feature = "developer-tools")]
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
        self.gesture_tile(tile, i, cx)
    }

    fn wall(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        if self.wall.fullscreen {
            return self.tile(self.wall.selected.unwrap(), cells(0)[0], width, height, cx);
        }
        let hint = self.wall.empty_hint(self.visible);
        let mut wall = div()
            .size_full()
            .when(hint.is_some(), |w| w.bg(rgb(0x24262a)));
        for (i, r) in self
            .wall
            .rectangles(self.wall.preset)
            .into_iter()
            .enumerate()
        {
            wall = wall.child(self.tile(i, r, width, height, cx));
        }
        if self.visible && !self.wall.drawer_open() {
            wall = wall.child(self.dividers(width, height));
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
        if let Some(text) = hint {
            let bottom = if self.visible {
                if self.wall.dock == Dock::Drawer {
                    150.
                } else {
                    74.
                }
            } else {
                98.
            };
            if height > bottom + 40. {
                let message = surface()
                    .h(px(48.))
                    .px(px(16.))
                    .gap(px(12.))
                    .rounded(px(12.))
                    .bg(rgb(0x25282c))
                    .child(label(text, 14., MUTED));
                let message = if self.visible {
                    tap(
                        message
                            .relative()
                            .child(div().h(px(16.)).w(px(1.)).bg(rgb(0x55595f)))
                            .child(label("输入房号或链接", 14., Theme::new(false).accent))
                            .child(icon("right", 14., Theme::new(false).accent))
                            .child(self.overlay_guard()),
                        Action::Follow(F::Prompt(crate::following::Input::Direct)),
                        cx,
                    )
                } else {
                    message
                };
                wall = wall.child(
                    at(0., height - bottom, width, 48.)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(message),
                );
            }
        }
        wall
    }

    fn miniature(
        &self,
        preset: usize,
        width: f32,
        height: f32,
        place: bool,
        cx: &Context<Self>,
    ) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let mut grid = div().relative().w(px(width)).h(px(height));
        for (i, r) in self.wall.rectangles(preset).into_iter().enumerate() {
            let mut box_ = at(
                r.x * width + 2.,
                r.y * height + 2.,
                (r.w * width - 4.).max(1.),
                (r.h * height - 4.).max(1.),
            )
            .rounded(px(4.))
            .overflow_hidden()
            .bg(rgb(if place {
                if self.wall.slots[i].is_some() {
                    t.selected
                } else {
                    t.card
                }
            } else if self.wall.preset == preset {
                if self.wall.profile.prefs.light {
                    t.accent
                } else {
                    BLUE
                }
            } else {
                0x868b94
            }))
            .border_1()
            .border_color(if place {
                rgb(if self.wall.slots[i].is_some() {
                    t.accent
                } else {
                    t.line
                })
            } else {
                rgba(0xffffff60)
            })
            .flex()
            .items_center()
            .justify_center();
            if place {
                if let Some(p) = self.wall.slots[i] {
                    let cover = p
                        .live
                        .and_then(|id| self.follows.viewing(id))
                        .and_then(|r| self.room_image(r, false));
                    #[cfg(feature = "developer-tools")]
                    let cover = if p.live.is_none() && !p.missing {
                        Some(self.art[p.room].clone())
                    } else {
                        cover
                    };
                    let text = if let Some(image) = cover {
                        box_ = box_
                            .child(
                                img(image)
                                    .absolute()
                                    .size_full()
                                    .rounded(px(4.))
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .size_full()
                                    .rounded(px(4.))
                                    .bg(rgba(0x06090d96)),
                            );
                        WHITE
                    } else {
                        t.text
                    };
                    box_ = box_.child(
                        follows::clipped(self.room_name(&p), 14., text)
                            .max_w(px((r.w * width - 16.).max(1.)))
                            .font_weight(FontWeight::SEMIBOLD),
                    );
                } else {
                    box_ = box_.child(label("空位", 14., t.muted));
                }
                box_ = tap(box_, Action::Place(i), cx);
            }
            grid = grid.child(box_);
        }
        grid
    }

    fn confirm_change(&self, confirm: Action, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        div()
            .flex()
            .gap(px(14.))
            .child(tap(
                surface()
                    .w(px(156.))
                    .h(px(48.))
                    .bg(rgb(t.card))
                    .child(label("取消", 16., t.text)),
                Action::Dismiss,
                cx,
            ))
            .child(tap(
                surface()
                    .w(px(156.))
                    .h(px(48.))
                    .bg(rgb(0x007ba8))
                    .child(label("确认", 16., WHITE)),
                confirm,
                cx,
            ))
    }
    fn dialog(&self, overlay: Overlay, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let t = Theme::new(self.wall.profile.prefs.light);
        let (title, body) = match overlay {
            Overlay::Combinations => return self.combo_dialog(width, height, cx),
            Overlay::Follow => return self.follow_panel(width, height, cx),
            Overlay::Layouts => {
                let compact = width < 610.;
                let cols = if compact { 2 } else { 4 };
                let gaps = (cols - 1) as f32 * 12.;
                let cw = ((width - 74. - gaps) / cols as f32).min(216.);
                let ch = ((height - 230.) / 3.).clamp(88., 138.);
                let count = self.wall.layouts.len();
                let bw = cw * cols as f32 + gaps;
                let button_width = |normal| if compact { (bw - 12.) / 3. } else { normal };
                let mut cards = div()
                    .w(px(bw))
                    .h(px((ch + 12.) * count.div_ceil(cols) as f32))
                    .relative();
                for i in 0..count {
                    let title = self.wall.layouts.name(i).to_owned();
                    let selected = self.wall.preset == i;
                    let card = at(
                        (i % cols) as f32 * (cw + 12.),
                        (i / cols) as f32 * (ch + 12.),
                        cw,
                        ch,
                    )
                    .bg(rgb(if selected { t.selected } else { t.card }))
                    .border_1()
                    .border_color(rgb(if selected { BLUE } else { t.line }))
                    .rounded(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .items_center()
                    .justify_center()
                    .child(self.miniature(i, 128f32.min(cw - 16.), (ch - 44.).min(72.), false, cx))
                    .child(
                        follows::clipped(
                            title,
                            if cw < 166. { 13. } else { 15. },
                            if selected { t.accent } else { t.text },
                        )
                        .max_w(px(cw - 12.))
                        .when(selected, |e| e.font_weight(FontWeight::SEMIBOLD)),
                    );
                    cards = cards.child(tap(card, Action::Layout(i), cx));
                }
                let edit = tap(
                    surface()
                        .w(px(button_width(214.)))
                        .h(px(48.))
                        .bg(rgb(t.card))
                        .gap(px(8.))
                        .when(!compact, |e| e.child(icon("layout", 18., t.accent)))
                        .child(label(
                            if compact {
                                "编辑布局"
                            } else {
                                "编辑当前布局 / 新建"
                            },
                            15.,
                            t.text,
                        )),
                    Action::Grid(GridAction::Open),
                    cx,
                );
                let body = div()
                    .w(px(bw))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("layout-catalog")
                            .w(px(bw))
                            .h(px(((ch + 12.) * 3.).min((height - 194.).max(96.))))
                            .overflow_y_scroll()
                            .child(cards),
                    )
                    .child(
                        div()
                            .flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(edit)
                            .child(tap(
                                surface()
                                    .w(px(button_width(136.)))
                                    .h(px(48.))
                                    .bg(rgb(t.card))
                                    .child(label("直播间组合", 15., t.text)),
                                Action::Combination(crate::combinations::Edit::Browse),
                                cx,
                            ))
                            .child(tap(
                                surface()
                                    .w(px(button_width(156.)))
                                    .h(px(48.))
                                    .bg(rgb(t.card))
                                    .child(label(
                                        if self.wall.layouts.locked(self.wall.preset) {
                                            if compact {
                                                "解锁"
                                            } else {
                                                "解锁分隔比例"
                                            }
                                        } else {
                                            if compact {
                                                "锁定"
                                            } else {
                                                "锁定分隔比例"
                                            }
                                        },
                                        15.,
                                        t.text,
                                    )),
                                Action::Lock,
                                cx,
                            )),
                    );
                ("布局预设与自定义".to_string(), body)
            }
            Overlay::Mixer => return self.mixer(width, height, cx),
            Overlay::Gestures => return self.gesture_panel(width, height, cx),
            Overlay::Editor => return self.editor(width, height, cx),
            Overlay::Parked => {
                let mut body = div().w(px(408.)).flex().flex_col().gap(px(6.));
                for (i, p) in self
                    .wall
                    .slots
                    .iter()
                    .enumerate()
                    .skip(self.wall.capacity())
                {
                    if let Some(p) = p {
                        body = body.child(tap(
                            surface()
                                .w_full()
                                .h(px(48.))
                                .flex_shrink_0()
                                .bg(rgb(t.card))
                                .child(label(
                                    format!("{}  ·  关闭并取消恢复", self.room_name(p)),
                                    15.,
                                    t.text,
                                )),
                            Action::Forget(i),
                            cx,
                        ));
                    }
                }
                (
                    format!("暂存画面 · 最长保留 {} 秒", self.wall.rotation.grace),
                    div().child(
                        div()
                            .id("parked")
                            .max_h(px(height - 180.))
                            .overflow_y_scroll()
                            .child(body),
                    ),
                )
            }
            Overlay::Shrink(preset) => {
                let lost = self.wall.slots[self.wall.rectangles(preset).len()..]
                    .iter()
                    .flatten()
                    .map(|p| self.room_name(p))
                    .collect::<Vec<_>>()
                    .join("、");
                (
                    format!("布局缩小将关闭 {lost}"),
                    self.confirm_change(Action::Layout(preset), cx),
                )
            }
            #[cfg(test)]
            Overlay::Place(_) | Overlay::Replace { .. } => unreachable!("model-only test overlay"),
            #[cfg(any(test, feature = "developer-tools"))]
            Overlay::ConfirmTrial(test) => {
                let count = self.wall.slots.iter().flatten().count();
                let action = if test == 0 {
                    "本地演示"
                } else {
                    "匿名试播"
                };
                (
                    format!("切换到{action}将替换当前 {count} 路画面"),
                    self.confirm_change(Action::Trial(test), cx),
                )
            }

            Overlay::Compact => self.compact_menu(height, t, cx),
            Overlay::Quality => self.quality_menu(height, t, cx),
        };
        let head = div()
            .w_full()
            .min_h(px(48.))
            .flex()
            .items_center()
            .gap(px(18.))
            .justify_between()
            .child(
                div()
                    .max_w(px(width - 150.))
                    .text_size(px(19.))
                    .text_color(rgb(t.text))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(tap(
                surface()
                    .size(px(48.))
                    .bg(rgb(t.card))
                    .rounded_full()
                    .child(icon("close", 18., t.text)),
                Action::Dismiss,
                cx,
            ));
        let panel = div()
            .p(px(20.))
            .rounded(px(16.))
            .bg(rgb(t.bg))
            .border_1()
            .border_color(rgb(t.line))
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
        if self.in_picture {
            // Android owns the selected TextureView during PiP. Do not let its
            // small window change the room grid, rotation or gesture bindings.
            let hint = self
                .wall
                .selected
                .and_then(|slot| self.wall.slots[slot])
                .map(|p| self.wall.status[p.room].hint())
                .unwrap_or_default();
            let mini = div().size_full().flex().justify_center().items_center();
            if !hint.is_empty() {
                return mini
                    .bg(rgb(0x101114))
                    .child(label(hint.to_owned(), 12., WHITE));
            }
            return mini.child(at(0., 0., 1., 1.).bg(rgb(0x101114)));
        }
        if w > 0. && h > 0. && self.follows.foreground {
            self.sync_orientation(h > w, cx);
        }
        if let Some(i) = self.follows.scroll_to.take() {
            self.anchor.set(Some(i))
        }
        self.follows.retain_wall(&self.wall);
        self.wall.sync_secondary();
        self.chat.prune(&self.wall);
        let mut outputs = self.wall.outputs(w, h, window.scale_factor(), self.visible);
        for item in &mut outputs {
            item["floating"] =
                serde_json::json!(self.chat.target.is_some_and(|id| item["chatRoom"] == id));
        }
        #[cfg(all(target_os = "windows", feature = "windows-preview"))]
        self.prune_frames(&outputs, cx);
        let snapshot=serde_json::json!({"back":self.wall.page!=Page::Wall || self.wall.fullscreen || self.wall.overlay.is_some(),"picture":self.wall.picture_target().unwrap_or_default(),"outputs":outputs,"chat":{"filter":self.chat.prefs.filter,"scroll":self.chat.prefs.scroll}}).to_string();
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
        } else if !cx.reduce_motion() {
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
        let events = self.gesture_events(cx);
        let root = div();
        #[cfg(all(target_os = "windows", feature = "windows-preview"))]
        let root = self.desktop_root(root, window, cx);
        root.relative()
            .size_full()
            .overflow_hidden()
            .when(
                self.wall.page != Page::Wall && !self.wall.drawer_open(),
                |e| e.bg(rgb(Theme::new(self.wall.profile.prefs.light).bg)),
            )
            .font_family(if cfg!(target_os = "windows") {
                "Microsoft YaHei UI"
            } else {
                "Noto Sans CJK SC"
            })
            .text_color(rgb(WHITE))
            // GPUI Mobile skips empty scenes. Keep a quad in the existing 3 dp gutter
            // so the last loading mask and auto-hidden controls are actually cleared.
            .when(self.wall.page == Page::Wall, |root| {
                root.child(at(0., 0., 1., 1.).bg(rgb(0x101114)))
            })
            .child(body)
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, _window, cx| {
                #[cfg(all(target_os = "windows", feature = "windows-preview"))]
                if v.desktop.prompt.is_some() {
                    v.prompt_key(e, _window, cx);
                    cx.stop_propagation();
                    return;
                }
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
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|v, _, _, cx| v.cancel_button(cx)),
            )
            .on_mouse_exit(cx.listener(|v, _, _, cx| v.cancel_button(cx)))
            .child(events)
            .when_some(
                self.chat
                    .visible(&self.wall)
                    .filter(|_| self.wall.overlay.is_none()),
                |root, i| root.child(self.chat_window(i, w, h, cx)),
            )
            .when(
                self.diagnostics.active() && self.wall.page == Page::Wall,
                |mut root| {
                    if let Some((x, y)) = self.touch_dot.filter(|_| self.diagnostics.touch) {
                        root = root.child(
                            at(x - 12., y - 12., 24., 24.)
                                .rounded_full()
                                .bg(rgba(0x2dc6ff90))
                                .border_1()
                                .border_color(rgb(WHITE)),
                        );
                    }
                    root
                },
            )
            .when(
                self.visible && self.wall.page == Page::Wall && !self.wall.drawer_open(),
                |root| {
                    let Some(i) = self.wall.audio.solo else {
                        return root;
                    };
                    root.child(tap(
                        at(w / 2. - 93., 62., 186., 44.)
                            .child(self.overlay_guard())
                            .rounded(px(12.))
                            .bg(rgb(PANEL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(label(format!("第 {} 格独听 · 退出", i + 1), 15., WHITE)),
                        Action::Audio(AudioAction::Solo(i)),
                        cx,
                    ))
                },
            )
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
            .when(
                self.visible && self.wall.page == Page::Wall && self.wall.rotation.pending() > 0,
                |root| {
                    root.child(tap(
                        at(w / 2. - 110., h - 152., 220., 44.)
                            .child(self.overlay_guard())
                            .rounded(px(12.))
                            .bg(rgb(PANEL))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(label(
                                format!("暂存 {} 路 · 查看或关闭", self.wall.rotation.pending()),
                                15.,
                                WHITE,
                            )),
                        Action::Parked,
                        cx,
                    ))
                },
            )
            .when(
                !self.monitor.notices.is_empty()
                    && self.wall.overlay.is_none()
                    && self.warning.get().is_none(),
                |root| root.child(self.notice(w, cx)),
            )
            .when_some(self.warning.get(), |root, message| {
                root.child(tap(
                    at(w / 2. - 175., 65., 350., 48.)
                        .child(self.overlay_guard())
                        .bg(rgb(PANEL))
                        .rounded(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(label(message, 15., WHITE)),
                    Action::RetrySave,
                    cx,
                ))
            })
            .when_some(self.wall.overlay, |root, overlay| {
                root.child(self.dialog(overlay, w, h, cx))
            })
            .map(|root| {
                #[cfg(all(target_os = "windows", feature = "windows-preview"))]
                let root = self.desktop_overlay(root, cx);
                root
            })
    }
}
