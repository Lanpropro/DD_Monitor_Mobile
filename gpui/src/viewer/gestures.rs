use super::snap_drag::GridDrag;
use super::*;
use crate::audio::AudioAction;
use crate::gestures::{drop_target, Command, GestureAction, Motion, Trigger, TRIGGERS};
use crate::grid::Divider;
use std::{cell::RefCell, rc::Rc, time::Instant};

type Position = Point<Pixels>;

pub(super) const VOLUME_INSET: f32 = 20.;

#[derive(Clone, Copy)]
struct VolumeDrag {
    slot: usize,
    player: (usize, Option<usize>, usize),
    bounds: Bounds<Pixels>,
    initial: u8,
}

impl VolumeDrag {
    fn player(wall: &Wall, slot: usize) -> Option<(usize, Option<usize>, usize)> {
        wall.slots[slot].map(|p| (p.room, p.live, p.refreshes))
    }

    fn hit(wall: &Wall, bounds: Bounds<Pixels>, p: Position) -> Option<Self> {
        let slot = wall.selected?;
        if !bounds.contains(&p) || bounds.size.width <= px(VOLUME_INSET * 2.) {
            return None;
        }
        Some(Self {
            slot,
            player: Self::player(wall, slot)?,
            bounds,
            initial: wall.audio.volume(slot),
        })
    }

    fn cancel(self, wall: &mut Wall) {
        if Self::player(wall, self.slot) == Some(self.player) {
            wall.audio
                .apply(AudioAction::Volume(self.slot, self.initial), wall.selected);
        }
    }

    fn update(self, wall: &mut Wall, x: f32) -> bool {
        if Self::player(wall, self.slot) != Some(self.player) {
            return false;
        }
        if wall.selected != Some(self.slot) || wall.page != Page::Wall || wall.overlay.is_some() {
            self.cancel(wall);
            return false;
        }
        let start = f32::from(self.bounds.origin.x) + VOLUME_INSET;
        let length = f32::from(self.bounds.size.width) - 2. * VOLUME_INSET;
        let level = ((x - start) / length * 100.).clamp(0., 100.).round() as u8;
        wall.act(Action::Audio(AudioAction::Volume(self.slot, level)));
        true
    }
}

#[derive(Clone, Copy)]
enum Target {
    Slot(usize),
    Button(Action),
    Volume(VolumeDrag),
    Boundary(BorderDrag),
    Corner(usize, (bool, bool)),
}

#[derive(Clone, Copy)]
pub(super) struct BorderDrag {
    pub(super) divider: Divider,
    pub(super) slot: usize,
    pub(super) trailing: bool,
    offset: f32,
}

impl BorderDrag {
    fn new(divider: Divider, slot: usize, rect: Rect, x: f32, y: f32) -> Self {
        let (p, start, length) = if divider.vertical {
            (x, rect.x, rect.w)
        } else {
            (y, rect.y, rect.h)
        };
        let trailing = p > start + length / 2.;
        let edge = if trailing { start + length } else { start };
        Self {
            divider,
            slot,
            trailing,
            offset: p - edge,
        }
    }

    fn position(self, x: f32, y: f32) -> (f32, f32) {
        if self.divider.vertical {
            (x - self.offset, y)
        } else {
            (x, y - self.offset)
        }
    }
}

struct Press {
    target: Target,
    start: Position,
    movement: Motion,
    initial: f32,
    hold: Option<Task<()>>,
}

struct Pair {
    slot: usize,
    start: Position,
    at: Instant,
    initial: f32,
    ratio: f32,
    moved: bool,
}

struct VolumeSession {
    slot: usize,
    player: (usize, Option<usize>, usize),
    token: u32,
    fullscreen: bool,
}

impl VolumeSession {
    fn current(&self, wall: &Wall) -> bool {
        self.fullscreen == wall.fullscreen
            && wall.page == Page::Wall
            && wall.overlay.is_none()
            && wall.selected == Some(self.slot)
            && VolumeDrag::player(wall, self.slot) == Some(self.player)
    }

    fn apply(&self, wall: &mut Wall, event: &str) -> bool {
        let Some((token, step)) = event.split_once(':') else {
            return false;
        };
        if token.parse::<u32>() != Ok(self.token) || !self.current(wall) {
            return false;
        }
        let old = wall.audio.volume(self.slot);
        let level = match step {
            "up" => old.saturating_add(5).min(100),
            "down" => old.saturating_sub(5),
            _ => return false,
        };
        wall.act(Action::Audio(AudioAction::Volume(self.slot, level)));
        true
    }
}

#[derive(Default)]
pub(super) struct Interaction {
    session: Option<VolumeSession>,
    volume_timeout: Option<Task<()>>,
    volume_notice: Option<(usize, Task<()>)>,
    next_token: u32,
    buttons: Rc<RefCell<Vec<(Bounds<Pixels>, Action)>>>,
    overlays: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    volume: Rc<Cell<Option<Bounds<Pixels>>>>,
    press: Option<Press>,
    pending: Option<(usize, Position, Task<()>)>,
    pair: Option<Pair>,
    brightness: Option<f32>,
    adjustment: Option<Command>,
    feedback: Option<String>,
}

impl Interaction {
    // Fullscreen key routing outlives the transient indicator. Never reuse a
    // token across player, background, overlay or fullscreen transitions.
    pub(super) fn volume_target(&mut self, wall: &Wall, foreground: bool) -> u32 {
        let selected = wall.selected.filter(|&i| {
            foreground
                && wall.page == Page::Wall
                && wall.overlay.is_none()
                && (wall.fullscreen || self.volume_timeout.is_some())
                && wall.slots[i].is_some_and(|p| !p.missing)
        });
        let Some(slot) = selected else {
            self.session = None;
            return 0;
        };
        if let Some(session) = &self.session {
            if session.current(wall) {
                return session.token;
            }
        }
        self.next_token = self.next_token.wrapping_add(1).max(1);
        self.session = Some(VolumeSession {
            slot,
            player: VolumeDrag::player(wall, slot).unwrap(),
            token: self.next_token,
            fullscreen: wall.fullscreen,
        });
        self.next_token
    }
}

fn xy(p: Position) -> (f32, f32) {
    (p.x.into(), p.y.into())
}
fn size(window: &Window) -> (f32, f32) {
    let v = window.viewport_size();
    (v.width.into(), v.height.into())
}
const DOUBLE: Duration = Duration::from_millis(300);

impl Viewer {
    // Measure the actual control rows in the paint pass, including narrow and inset tiles.
    pub(super) fn gesture_guard(&self, action: Action, _: &Context<Self>) -> Canvas<()> {
        let buttons = self.gesture.buttons.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, _, _| buttons.borrow_mut().push((bounds, action)),
        )
        .absolute()
        .left_0()
        .top_0()
        .size_full()
    }

    pub(super) fn volume_guard(&self) -> Canvas<()> {
        let volume = self.gesture.volume.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, _, _| volume.set(Some(bounds)),
        )
        .absolute()
        .left_0()
        .top_0()
        .size_full()
    }

    pub(super) fn overlay_guard(&self) -> Canvas<()> {
        let overlays = self.gesture.overlays.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, _, _| overlays.borrow_mut().push(bounds),
        )
        .absolute()
        .left_0()
        .top_0()
        .size_full()
    }

    pub(super) fn gesture_events(&self, cx: &Context<Self>) -> impl IntoElement {
        self.gesture.overlays.borrow_mut().clear();
        self.gesture.buttons.borrow_mut().clear();
        self.gesture.volume.set(None);
        let finger = cx.listener(Self::finger);
        let pinch = cx.listener(Self::pinch);
        // Observe drags even over occluding sheets. A covered root hitbox
        // cannot distinguish leaving the window from entering a dialog.
        let moved = cx.listener(|v: &mut Viewer, e: &MouseMoveEvent, _, cx| {
            if v.button_press
                .is_some_and(|p| !p.near(e.position) || e.pressed_button != Some(MouseButton::Left))
            {
                v.cancel_button(cx);
            }
        });
        div()
            .absolute()
            .left_0()
            .top_0()
            .size_full()
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                            if phase.capture() {
                                moved(e, w, cx);
                            }
                        });
                        window.on_mouse_event(move |e: &TouchDragEvent, phase, w, cx| {
                            if phase.bubble() {
                                finger(e, w, cx);
                            }
                        });
                        window.on_mouse_event(move |e: &PinchEvent, phase, w, cx| {
                            if phase.bubble() {
                                pinch(e, w, cx);
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .when_some(self.gesture.feedback.clone(), |node, text| {
                node.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            surface()
                                .bg(rgba(0x101114df))
                                .px(px(20.))
                                .h(px(48.))
                                .child(label(text, 16., WHITE)),
                        ),
                )
            })
    }

    // Hardware mouse fallback. Claimed touches do not produce synthetic mouse clicks.
    pub(super) fn gesture_tile(&self, tile: Div, i: usize, cx: &Context<Self>) -> Div {
        tile.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |v, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                v.wall_tap(i, e.position, cx);
            }),
        )
    }

    fn left_half(&self, i: usize, x: f32, width: f32, height: f32) -> bool {
        if self.wall.fullscreen {
            return x < width / 2.;
        }
        let r = self.wall.layouts.cells_in(
            self.wall.preset,
            width,
            self.wall.content_height(height, self.visible),
        )[i];
        x < (r.x + r.w / 2.) * width
    }

    fn slot_at(&self, p: Position, window: &Window) -> Option<usize> {
        let (x, y) = xy(p);
        let (w, h) = size(window);
        if self.wall.page != Page::Wall
            || self.wall.overlay.is_some()
            || self
                .gesture
                .overlays
                .borrow()
                .iter()
                .any(|b| b.contains(&p))
            || !(0.0..w).contains(&x)
            || !(0.0..h).contains(&y)
        {
            return None;
        }
        if self.wall.fullscreen {
            return self.wall.selected;
        }
        if self.visible
            && (self.wall.tabs_cover_point(x, y, h, true)
                || self.wall.dock == Dock::Drawer
                    && (h - 91. ..h - 35.).contains(&y)
                    && ((x - w / 2.).abs() <= 165. || (16.0..64.).contains(&x)))
        {
            return None;
        }
        let (nx, ny) = (x / w, y / self.wall.content_height(h, self.visible));
        self.wall
            .layouts
            .cells_in(
                self.wall.preset,
                w,
                self.wall.content_height(h, self.visible),
            )
            .iter()
            .position(|r| nx >= r.x && nx < r.x + r.w && ny >= r.y && ny < r.y + r.h)
    }

    #[cfg(all(target_os = "windows", feature = "windows-preview"))]
    pub(super) fn accepts_mouse(&self, p: Position, window: &Window) -> bool {
        self.target_at(p, window).is_some()
    }

    fn target_at(&self, p: Position, window: &Window) -> Option<Target> {
        let i = self.slot_at(p, window)?;
        if self.wall.slots[i].is_none()
            && self
                .gesture
                .buttons
                .borrow()
                .iter()
                .any(|(b, a)| *a == Action::Select(i) && b.contains(&p))
        {
            return Some(Target::Button(Action::Select(i)));
        }
        if self.visible && Some(i) == self.wall.selected {
            if let Some(drag) = self
                .gesture
                .volume
                .get()
                .filter(|_| self.adjusting_volume(i))
                .and_then(|b| VolumeDrag::hit(&self.wall, b, p))
            {
                return Some(Target::Volume(drag));
            }
            let buttons = self.gesture.buttons.borrow();
            if let Some((_, a)) = buttons
                .iter()
                .filter(|(b, _)| b.contains(&p))
                .max_by_key(|(_, a)| *a != Action::Stay)
            {
                return Some(Target::Button(*a));
            }
        }
        if !self.wall.fullscreen {
            let (x, y) = xy(p);
            let (w, h) = size(window);
            let h = self.wall.content_height(h, self.visible);
            let layouts = &self.wall.layouts;
            if layouts.snap(self.wall.preset).is_some() && self.wall.slots[i].is_some() {
                let rect = layouts.cells_in(self.wall.preset, w, h)[i];
                if let Some(corner) = GridDrag::corner(rect, x, y, w, h) {
                    return Some(Target::Corner(i, corner));
                }
            } else if let Some(d) = layouts.divider(self.wall.preset, x, y, w, h) {
                let rect = self.wall.rectangles(self.wall.preset)[i];
                return Some(Target::Boundary(BorderDrag::new(d, i, rect, x / w, y / h)));
            }
        }
        Some(Target::Slot(i))
    }

    pub(super) fn volume_open(&self) -> bool {
        self.gesture.volume_timeout.is_some()
    }

    pub(super) fn adjusting_volume(&self, i: usize) -> bool {
        self.volume_open() && self.wall.selected == Some(i)
    }

    pub(super) fn show_volume(&self, i: usize) -> bool {
        self.adjusting_volume(i)
            || self
                .gesture
                .volume_notice
                .as_ref()
                .is_some_and(|(slot, _)| *slot == i)
            || (self.gesture.adjustment == Some(Command::Volume)
                && matches!(self.gesture.press.as_ref().map(|p| p.target), Some(Target::Slot(slot)) if slot == i))
    }

    pub(super) fn stop_volume(&mut self) {
        self.gesture.volume_timeout = None;
        self.gesture.volume_notice = None;
        if !self.wall.fullscreen || self.in_picture {
            self.gesture.session = None;
        }
    }

    fn flash_volume(&mut self, slot: usize, cx: &mut Context<Self>) {
        self.gesture.volume_notice = Some((
            slot,
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
                let _ = this.update(cx, |v, cx| {
                    v.gesture.volume_notice = None;
                    cx.notify();
                });
            }),
        ));
        cx.notify();
    }

    fn arm_volume(&mut self, cx: &mut Context<Self>) {
        self.idle = None;
        self.gesture.volume_timeout = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = this.update(cx, |v, cx| {
                if matches!(
                    v.gesture.press.as_ref().map(|p| p.target),
                    Some(Target::Volume(_))
                ) {
                    return;
                }
                v.stop_volume();
                v.wake(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn volume_key(&mut self, event: &str, cx: &mut Context<Self>) {
        let Some(session) = &self.gesture.session else {
            return;
        };
        let slot = session.slot;
        if !self.follows.foreground
            || (!self.wall.fullscreen && !self.volume_open())
            || self.in_picture
            || matches!(
                self.gesture.press.as_ref().map(|p| p.target),
                Some(Target::Volume(_))
            )
            || !session.apply(&mut self.wall, event)
        {
            return;
        }
        self.persist();
        if self.volume_open() {
            self.arm_volume(cx);
        } else {
            self.flash_volume(slot, cx);
        }
    }

    pub(super) fn cancel_contact(&mut self, cx: &mut Context<Self>) {
        let wake = self.visible || (self.divider.is_none() && self.snap_drag.is_none());
        self.cancel_gesture();
        if wake {
            self.wake(cx);
        }
        cx.notify();
    }

    pub(super) fn cancel_gesture(&mut self) {
        self.stop_volume();
        self.button_press = None;
        self.cancel_chat_drag();
        self.gesture.pending = None;
        match self.gesture.press.take() {
            Some(Press {
                target: Target::Volume(drag),
                ..
            }) => drag.cancel(&mut self.wall),
            Some(Press {
                target: Target::Slot(i),
                movement: Motion::Vertical,
                initial,
                ..
            }) if self.gesture.adjustment.is_some() => {
                let pct = (initial * 100.).round() as u8;
                match self.gesture.adjustment {
                    Some(Command::Volume) => {
                        self.wall.act(Action::Audio(AudioAction::Volume(i, pct)))
                    }
                    Some(Command::Brightness) => {
                        self.gesture.brightness = Some(initial);
                        crate::video_bridge::brightness(initial);
                    }
                    _ => (),
                }
            }
            _ => (),
        }
        self.gesture.adjustment = None;
        self.gesture.feedback = None;
        self.drag = None;
        self.snap_drag = None;
        if let Some(d) = self.divider.take() {
            self.wall
                .layouts
                .cancel_divider(self.wall.preset, d.divider);
        }
        if let Some(pair) = self.gesture.pair.take() {
            if let Some(p) = &mut self.wall.slots[pair.slot] {
                p.zoom = pair.initial;
            }
        }
    }

    fn run_command(&mut self, i: usize, command: Command, cx: &mut Context<Self>) {
        if self.wall.page != Page::Wall
            || self.wall.overlay.is_some()
            || i >= self.wall.capacity()
            || self.wall.slots[i].is_none()
        {
            return;
        }
        if command == Command::Volume {
            self.tool_notice = None;
            self.arm_volume(cx);
            return;
        }
        if command == Command::Controls && self.visible && self.wall.selected == Some(i) {
            self.visible = false;
            self.idle = None;
            cx.notify();
            return;
        }
        let action = match command {
            Command::Controls => Action::Select(i),
            Command::Fullscreen => Action::Fullscreen,
            Command::Mute => Action::Audio(AudioAction::Mute(i)),
            Command::Solo => Action::Audio(AudioAction::Solo(i)),
            Command::Mixer => Action::Audio(AudioAction::Open),
            Command::Pause => Action::Pause,
            Command::Comments => Action::Gesture(GestureAction::Comments),
            _ => {
                self.wake(cx);
                cx.notify();
                return;
            }
        };
        self.wall.selected = Some(i);
        self.visible = true;
        self.activate(action, cx);
    }

    fn wall_tap(&mut self, i: usize, p: Position, cx: &mut Context<Self>) {
        if self.wall.slots[i].is_none() {
            self.activate(
                if self.visible {
                    Action::Select(i)
                } else {
                    Action::Stay
                },
                cx,
            );
            return;
        }
        if let Some((old, q, _)) = self.gesture.pending.take() {
            if old == i && (p - q).magnitude() <= 16. {
                self.run_command(
                    i,
                    self.wall
                        .bindings
                        .get(self.wall.fullscreen, Trigger::Double),
                    cx,
                );
                return;
            }
        }
        // A hidden first tap only wakes and selects. Keep it eligible for a double tap.
        let hidden = !self.visible;
        if hidden {
            self.activate(Action::Select(i), cx);
        }
        let single = self.wall.bindings.get(self.wall.fullscreen, Trigger::Tap);
        let enabled = self
            .wall
            .bindings
            .get(self.wall.fullscreen, Trigger::Double)
            != Command::Off;
        if !enabled {
            if !hidden {
                self.run_command(i, single, cx);
            }
            return;
        }
        self.gesture.pending = Some((
            i,
            p,
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(DOUBLE).await;
                let _ = this.update(cx, |v, cx| {
                    v.gesture.pending = None;
                    if !hidden && v.gesture.press.is_none() {
                        v.run_command(i, single, cx);
                    }
                });
            }),
        ));
    }

    fn held(&mut self, cx: &mut Context<Self>) {
        let Some(press) = self.gesture.press.take() else {
            return;
        };
        self.gesture.pending = None;
        let binding = |t| self.wall.bindings.get(self.wall.fullscreen, t);
        match press.target {
            Target::Boundary(d) if binding(Trigger::Divider) == Command::Resize => {
                self.divider = Some(d);
                cx.notify();
                return;
            }
            Target::Corner(i, corner) if binding(Trigger::Divider) == Command::Resize => {
                self.snap_drag = GridDrag::new(&self.wall, i, Some(corner));
                cx.notify();
                return;
            }
            Target::Slot(i) if self.wall.slots[i].is_some() => {
                let cmd = binding(Trigger::Hold);
                if cmd == Command::Move {
                    if let Some(drag) = GridDrag::new(&self.wall, i, None) {
                        self.snap_drag = Some(drag);
                        cx.notify();
                        return;
                    }
                    self.drag = Some((i, Some(i)));
                } else {
                    self.run_command(i, cmd, cx);
                    return;
                }
            }
            Target::Button(action) => {
                let command = match action {
                    Action::Unavailable(_) => {
                        self.activate(action, cx);
                        return;
                    }
                    Action::Sound => binding(Trigger::Sound),
                    Action::Comments => binding(Trigger::Comments),
                    _ => Command::Off,
                };
                if let Some(i) = self.wall.selected {
                    self.run_command(i, command, cx);
                    return;
                }
            }
            _ => (),
        }
        self.wake(cx);
        cx.notify();
    }

    // Claim only wall contacts. This prevents GPUI from also synthesizing a tap or
    // momentum scroll on release, including the remaining finger after a pinch.
    pub(super) fn finger(
        &mut self,
        e: &TouchDragEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (w, h) = size(window);
        let (x, y) = xy(e.position);
        if self.chat_finger([w, h], [x, y], e.phase, cx) {
            window.prevent_default();
            return;
        }
        if e.phase == TouchPhase::Started {
            if self.diagnostics.touch
                && self.wall.page == Page::Wall
                && self.wall.overlay.is_none()
                && !self.wall.drawer_open()
            {
                self.touch_dot = Some((x, y));
                self.touch_timer = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(420))
                        .await;
                    let _ = this.update(cx, |v, cx| {
                        v.touch_dot = None;
                        cx.notify()
                    });
                }));
                cx.notify();
            }
            if self.wall.page == Page::Follows || self.follows.panel == Some(FollowPanel::Picker) {
                self.hold_follow_order(cx);
            }
            self.gesture.volume_notice = None;
            let target = self.target_at(e.position, window);
            if self.volume_open() && !matches!(target, Some(Target::Volume(_))) {
                self.stop_volume();
                self.wake(cx);
                cx.notify();
            }
            let Some(target) = target else { return };
            window.prevent_default();
            self.idle = None;
            if let Target::Volume(drag) = target {
                self.gesture.pending = None;
                if drag.update(&mut self.wall, x) {
                    self.gesture.press = Some(Press {
                        target,
                        start: e.position,
                        movement: Motion::Pending,
                        hold: None,
                        initial: 0.,
                    });
                }
                cx.notify();
                return;
            }
            let tuning = GestureTuning::default();
            let hold = cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(tuning.long_press_duration)
                    .await;
                let _ = this.update(cx, |v, cx| v.held(cx));
            });
            let mut initial = 0.;
            if let Target::Slot(i) = target {
                initial = match self.wall.bindings.get(
                    self.wall.fullscreen,
                    if self.left_half(i, x, w, h) {
                        Trigger::Left
                    } else {
                        Trigger::Right
                    },
                ) {
                    Command::Volume => self.wall.audio.volume(i) as f32 / 100.,
                    _ => self.gesture.brightness.unwrap_or(0.5),
                };
            }
            self.gesture.press = Some(Press {
                target,
                start: e.position,
                movement: Motion::Pending,
                hold: Some(hold),
                initial,
            });
            return;
        }
        if e.phase == TouchPhase::Cancelled {
            self.cancel_contact(cx);
            return;
        }
        let ended = e.phase == TouchPhase::Ended;
        if let Some(mut drag) = self.snap_drag.take() {
            let on_wall = self.slot_at(e.position, window).is_some();
            drag.update(
                &self.wall,
                e,
                w,
                self.wall.content_height(h, self.visible),
                on_wall,
            );
            if ended {
                if drag.commit(&mut self.wall) {
                    self.persist();
                }
                if self.visible {
                    self.wake(cx);
                }
            } else {
                self.snap_drag = Some(drag);
            }
            cx.notify();
            return;
        }
        if let Some(drag) = self.divider {
            let h = self.wall.content_height(h, self.visible);
            let (x, y) = drag.position(x / w, y / h);
            self.wall
                .layouts
                .move_divider(self.wall.preset, drag.divider, x, y);
            if ended {
                self.divider = None;
                self.persist();
                if self.visible {
                    self.wake(cx);
                }
                log::info!("divider updated");
            }
            cx.notify();
            return;
        }
        if let Some((from, _)) = self.drag {
            let target = drop_target(from, self.slot_at(e.position, window), false);
            self.drag = Some((from, target));
            if ended {
                self.drag = None;
                if let Some(to) = target {
                    self.wall.swap(from, to);
                    self.persist();
                    log::info!("move {from} -> {to}");
                }
                self.wake(cx);
            }
            cx.notify();
            return;
        }
        let Some(mut press) = self.gesture.press.take() else {
            return;
        };
        // Keep the original track while dragging, even when leaving the tile.
        if let Target::Volume(drag) = press.target {
            if drag.update(&mut self.wall, x) {
                if !ended {
                    self.gesture.press = Some(press);
                    cx.notify();
                    return;
                }
                self.persist();
            }
            self.arm_volume(cx);
            self.wake(cx);
            cx.notify();
            return;
        }
        let (sx, sy) = xy(press.start);
        press
            .movement
            .update(x - sx, y - sy, GestureTuning::default().touch_slop.into());
        if press.movement != Motion::Pending {
            self.gesture.pending = None;
            press.hold = None;
        }
        if let Target::Slot(i) = press.target {
            if press.movement == Motion::Vertical && self.wall.slots[i].is_some() {
                let height = if self.wall.fullscreen {
                    h
                } else {
                    (self.wall.layouts.cells_in(
                        self.wall.preset,
                        w,
                        self.wall.content_height(h, self.visible),
                    )[i]
                        .h
                        * self.wall.content_height(h, self.visible))
                    .max(180.)
                };
                let value = (press.initial + (sy - y) * 1.4 / height).clamp(0., 1.);
                let pct = (value * 100.).round() as u8;
                let trigger = if self.left_half(i, sx, w, h) {
                    Trigger::Left
                } else {
                    Trigger::Right
                };
                let adjustment = self.wall.bindings.get(self.wall.fullscreen, trigger);
                self.gesture.adjustment = Some(adjustment);
                match adjustment {
                    Command::Volume => {
                        self.wall.act(Action::Audio(AudioAction::Volume(i, pct)));
                    }
                    Command::Brightness => {
                        let value = value.max(0.01);
                        self.gesture.brightness = Some(value);
                        crate::video_bridge::brightness(value);
                        self.gesture.feedback = Some(format!("观看亮度  {}%", pct.max(1)));
                    }
                    _ => (),
                }
                cx.notify();
            }
        }
        if !ended {
            self.gesture.press = Some(press);
            return;
        }
        if press.movement == Motion::Pending {
            match press.target {
                Target::Slot(i) | Target::Corner(i, _) => {
                    self.wall_tap(i, e.position, cx);
                    return;
                }
                Target::Button(action) => {
                    if matches!(self.target_at(e.position,window),Some(Target::Button(a)) if a==action)
                    {
                        self.activate(action, cx);
                        return;
                    }
                }
                Target::Boundary(_) | Target::Volume(_) => (),
            }
        }
        let volume = self.gesture.adjustment.take() == Some(Command::Volume);
        if volume {
            if let Target::Slot(i) = press.target {
                self.flash_volume(i, cx);
            }
        }
        if self.gesture.feedback.take().is_some() || volume {
            self.persist();
        }
        self.wake(cx);
        cx.notify();
    }

    fn pinch(&mut self, e: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        if e.phase == TouchPhase::Started {
            if self.wall.page != Page::Wall || self.wall.overlay.is_some() {
                return;
            }
            // The Android pinch event reports the midpoint of both fingers.
            // Reject straddled tiles and secondary touches on a control.
            let target = self.gesture.press.as_ref().and_then(|p| {
                let Target::Slot(i) = p.target else {
                    return None;
                };
                let other = e.position + (e.position - p.start);
                matches!(self.target_at(other,window), Some(Target::Slot(j)) if i==j).then_some(i)
            });
            self.cancel_gesture();
            self.wake(cx);
            cx.notify();
            let Some(slot) = target else {
                return;
            };
            let Some(p) = self.wall.slots[slot] else {
                return;
            };
            if self.slot_at(e.position, window) != Some(slot) {
                return;
            }
            self.idle = None;
            self.gesture.pair = Some(Pair {
                slot,
                start: e.position,
                at: Instant::now(),
                initial: p.zoom,
                ratio: 1.,
                moved: false,
            });
            return;
        }
        let Some(mut pair) = self.gesture.pair.take() else {
            return;
        };
        pair.ratio *= 1. + e.delta;
        pair.moved |= (pair.start - e.position).magnitude() > 8. || (pair.ratio - 1.).abs() > 0.05;
        if pair.moved
            && self.wall.bindings.get(self.wall.fullscreen, Trigger::Pinch) == Command::Zoom
        {
            let zoom = crate::gestures::zoom(pair.initial, pair.ratio);
            if let Some(p) = &mut self.wall.slots[pair.slot] {
                p.zoom = zoom;
            }
            self.gesture.feedback = Some(format!("缩放  {:.0}%", zoom * 100.));
            cx.notify();
        }
        match e.phase {
            TouchPhase::Moved => self.gesture.pair = Some(pair),
            TouchPhase::Ended => {
                self.gesture.feedback = None;
                if !pair.moved && pair.at.elapsed() <= DOUBLE {
                    self.run_command(
                        pair.slot,
                        self.wall.bindings.get(self.wall.fullscreen, Trigger::Pair),
                        cx,
                    );
                } else {
                    self.persist();
                    self.wake(cx);
                    cx.notify();
                }
            }
            TouchPhase::Cancelled => {
                if let Some(p) = &mut self.wall.slots[pair.slot] {
                    p.zoom = pair.initial;
                }
                self.gesture.feedback = None;
                self.wake(cx);
                cx.notify();
            }
            _ => (),
        }
    }

    pub(super) fn gesture_panel(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let theme = Theme::new(self.wall.profile.prefs.light);
        let bindings = &self.wall.bindings;
        let state = &bindings.picker;
        let w = (width - 40.).min(560.);
        let button = |name: &str, selected: bool, a: Action| {
            tap(
                div()
                    .h(px(48.))
                    .px(px(16.))
                    .rounded(px(8.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .bg(rgb(if selected { theme.selected } else { theme.card }))
                    .child(label(
                        name.to_owned(),
                        15.,
                        if selected { theme.accent } else { theme.text },
                    )),
                a,
                cx,
            )
        };
        let section = |title: &str, detail: &str, a: Action| {
            tap(
                theme
                    .row()
                    .rounded(px(8.))
                    .child(label(title.to_owned(), 15., theme.text))
                    .child(div().flex_1())
                    .child(label(detail.to_owned(), 14., theme.muted))
                    .child(icon("right", 16., theme.muted)),
                a,
                cx,
            )
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(theme.heading(if state.comments {
                "弹幕设置"
            } else {
                "手势设置"
            }))
            .child(tap(
                surface()
                    .size(px(48.))
                    .rounded_full()
                    .bg(rgb(theme.card))
                    .child(icon("close", 18., theme.text)),
                Action::Dismiss,
                cx,
            ));
        let mut panel = div()
            .w(px(w))
            .p(px(16.))
            .rounded(px(16.))
            .bg(rgb(theme.bg))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(head);
        if state.comments {
            panel = panel.child(self.chat_settings(height, theme, cx));
        } else {
            let g = Action::Gesture;
            let tabs = div()
                .flex()
                .gap(px(8.))
                .items_center()
                .child(button("多画面", !state.full, g(GestureAction::Mode(false))))
                .child(button("单路全屏", state.full, g(GestureAction::Mode(true))))
                .child(div().flex_1())
                .child(button("恢复本模式默认", false, g(GestureAction::Reset)));
            panel = panel.child(tabs);
            let mut list = div().w_full().flex().flex_col().gap(px(4.));
            if let Some(trigger) = state.selected {
                let old = bindings.get(state.full, trigger);
                let name = TRIGGERS[trigger as usize].1;
                list = list.child(
                    theme
                        .row()
                        .rounded(px(8.))
                        .child(label(name, 15., theme.text))
                        .child(div().flex_1())
                        .child(label(format!("当前  {}", old.title()), 15., theme.muted)),
                );
                if let Some(next) = state.proposed {
                    list = list
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h(px(88.))
                                .child(label(
                                    format!("将「{}」替换为「{}」？", old.title(), next.title()),
                                    16.,
                                    theme.text,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(16.))
                                .justify_center()
                                .child(button("取消", false, g(GestureAction::Cancel)))
                                .child(button("确认替换", true, g(GestureAction::Confirm))),
                        );
                } else {
                    for &option in trigger.choices(state.full) {
                        let row = theme
                            .row()
                            .rounded(px(8.))
                            .child(label(option.title(), 15., theme.text))
                            .child(div().flex_1())
                            .when(old == option, |row| {
                                row.child(icon("check", 18., theme.accent))
                            });
                        list = list.child(tap(row, g(GestureAction::Propose(option)), cx));
                    }
                    list = list.child(button("返回", false, g(GestureAction::Cancel)));
                }
            } else {
                for (t, name) in TRIGGERS {
                    if state.full && t == Trigger::Divider {
                        continue;
                    }
                    list = list.child(section(
                        name,
                        bindings.get(state.full, t).title(),
                        g(GestureAction::Pick(t)),
                    ));
                }
            }
            let key = SharedString::from(format!(
                "gesture-{:?}-{:?}-{}",
                state.selected, state.proposed, state.full
            ));
            panel = panel.child(
                div()
                    .id(key)
                    .overflow_y_scroll()
                    .w_full()
                    .max_h(px((height - 200.).max(100.)))
                    .child(list),
            );
        }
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

#[cfg(test)]
mod tests {
    use super::{point, px, Action, AudioAction, Bounds, Pixels, VolumeDrag, Wall};

    fn track(width: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(10.), px(20.)), gpui::size(px(width), px(48.)))
    }

    #[test]
    fn border_drag_keeps_the_touched_side_and_initial_offset() {
        let mut wall = Wall::default();
        let rects = wall.rectangles(wall.preset);
        for (slot, x, y, vertical, trailing) in [
            (0, 592., 120., true, true),
            (1, 608., 120., true, false),
            (0, 100., 392., false, true),
            (3, 100., 408., false, false),
        ] {
            let d = wall.layouts.divider(wall.preset, x, y, 900., 600.).unwrap();
            let drag = super::BorderDrag::new(d, slot, rects[slot], x / 900., y / 600.);
            assert_eq!(
                (drag.slot, drag.divider.vertical, drag.trailing),
                (slot, vertical, trailing)
            );
            let (nx, ny) = drag.position(x / 900., y / 600.);
            assert!(((if vertical { nx } else { ny }) - 2. / 3.).abs() < 0.0001);
            let (nx, ny) = drag.position(x / 900. + 0.05, y / 600. + 0.05);
            assert!(((if vertical { nx } else { ny }) - 2. / 3. - 0.05).abs() < 0.0001);
            wall.layouts.move_divider(wall.preset, d, nx, ny);
            assert_ne!(wall.rectangles(wall.preset), rects);
            wall.layouts.cancel_divider(wall.preset, d);
            assert_eq!(wall.rectangles(wall.preset), rects);
        }
        assert!(wall
            .layouts
            .hit_divider(wall.preset, 300., 120., 900., 600.)
            .is_none());
        assert!(wall
            .layouts
            .hit_divider(wall.preset, 587., 120., 900., 600.)
            .is_none());
    }

    #[test]
    fn hardware_volume_is_scoped_to_the_active_player_and_session() {
        let mut wall = Wall::default();
        wall.act(Action::Trial(2));
        wall.act(Action::Select(1));
        let session = super::VolumeSession {
            slot: 1,
            player: VolumeDrag::player(&wall, 1).unwrap(),
            token: 7,
            fullscreen: false,
        };
        let other = wall.audio.tracks[0];
        wall.act(Action::Audio(AudioAction::Volume(1, 98)));
        assert!(!session.apply(&mut wall, "6:down"));
        assert!(session.apply(&mut wall, "7:up"));
        assert_eq!(wall.audio.volume(1), 100);
        assert!(session.apply(&mut wall, "7:down"));
        assert_eq!(wall.audio.volume(1), 95);
        assert!(wall.audio.tracks[1].muted);
        assert_eq!(wall.audio.tracks[0], other);
        wall.act(Action::Select(0));
        assert!(!session.apply(&mut wall, "7:up"));
        wall.act(Action::Select(1));
        wall.slots[1].as_mut().unwrap().refreshes += 1;
        assert!(!session.apply(&mut wall, "7:up"));
    }

    #[test]
    fn fullscreen_routes_without_long_press_and_releases_on_exit() {
        let mut wall = Wall::default();
        wall.act(Action::Trial(2));
        wall.act(Action::Select(1));
        let mut input = super::Interaction::default();
        assert_eq!(input.volume_target(&wall, true), 0);
        wall.act(Action::Fullscreen);
        let token = input.volume_target(&wall, true);
        assert_ne!(token, 0);
        let key = format!("{token}:down");
        let first = wall.audio.tracks[0];
        wall.act(Action::Audio(AudioAction::Volume(1, 55)));
        assert!(input.session.as_ref().unwrap().apply(&mut wall, &key));
        assert_eq!(wall.audio.volume(1), 50);
        assert_eq!(wall.audio.tracks[0], first);
        assert_eq!(input.volume_target(&wall, true), token);
        assert!(input.volume_timeout.is_none());
        assert_eq!(input.volume_target(&wall, false), 0);
        assert_ne!(input.volume_target(&wall, true), token);
        assert!(!input.session.as_ref().unwrap().apply(&mut wall, &key));
        wall.act(Action::QualityMenu);
        assert_eq!(input.volume_target(&wall, true), 0);
        wall.act(Action::Back);
        assert_ne!(input.volume_target(&wall, true), 0);
        wall.act(Action::Back);
        assert_eq!(input.volume_target(&wall, true), 0);
        assert!(input.session.is_none());
    }

    #[test]
    fn volume_track_uses_full_hit_height_and_clamps_to_desktop_track() {
        let mut wall = Wall::default();
        wall.act(Action::Trial(2));
        let hit = |x, y| VolumeDrag::hit(&wall, track(104.), point(px(x), px(y)));
        let drag = hit(10., 20.).unwrap();
        assert!(hit(113., 67.).is_some());
        assert!(hit(114., 40.).is_none());
        assert!(hit(60., 68.).is_none());
        assert!(VolumeDrag::hit(&wall, track(18.), point(px(15.), px(40.))).is_none());
        for (x, expected) in [(-90., 0), (30., 0), (62., 50), (94., 100), (300., 100)] {
            assert!(drag.update(&mut wall, x));
            assert_eq!(wall.audio.volume(0), expected);
        }
    }

    #[test]
    fn volume_drag_cancels_without_changing_mute_solo_or_a_replacement() {
        let mut wall = Wall::default();
        wall.act(Action::Trial(2));
        wall.act(Action::Select(1));
        wall.act(Action::Audio(AudioAction::Solo(0)));
        let before = wall.audio.clone();
        let drag = VolumeDrag::hit(&wall, track(104.), point(px(42.), px(30.))).unwrap();
        assert!(drag.update(&mut wall, 45.));
        assert_eq!(wall.audio.volume(1), 23);
        assert!(wall.audio.tracks[1].muted);
        assert_eq!(wall.audio.solo, Some(0));
        drag.cancel(&mut wall);
        assert_eq!(wall.audio, before);

        assert!(drag.update(&mut wall, 80.));
        wall.act(Action::Select(0));
        assert!(!drag.update(&mut wall, 70.));
        assert_eq!(wall.audio, before);
        wall.act(Action::Select(1));
        wall.slots[1].as_mut().unwrap().refreshes += 1;
        wall.act(Action::Audio(AudioAction::Volume(1, 35)));
        assert!(!drag.update(&mut wall, 80.));
        drag.cancel(&mut wall);
        assert_eq!(wall.audio.volume(1), 35);
    }
}
