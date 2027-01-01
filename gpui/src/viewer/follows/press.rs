use super::*;

type PointPx = Point<Pixels>;

#[derive(Default)]
pub(in crate::viewer) struct Press {
    cards: std::rc::Rc<RefCell<Vec<(usize, Bounds<Pixels>)>>>,
    source: Option<(usize, PointPx)>,
    moved: bool,
    target: Option<usize>,
    #[cfg(target_os = "windows")]
    pending: Option<Task<()>>,
}

impl Press {
    pub(super) fn active(&self) -> bool {
        self.source.is_some()
    }
    pub(in crate::viewer) fn cancel(&mut self) -> bool {
        #[cfg(target_os = "windows")]
        {
            self.pending = None;
        }
        self.target = None;
        self.source.take().is_some()
    }
    fn hit(&self, p: PointPx) -> Option<usize> {
        self.cards
            .borrow()
            .iter()
            .find(|(_, b)| b.contains(&p))
            .map(|(i, _)| *i)
    }

    pub(super) fn card(&self, i: usize, node: Div, t: Theme) -> Div {
        let cards = self.cards.clone();
        node.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, w, _| {
                    cards
                        .borrow_mut()
                        .push((i, bounds.intersect(&w.content_mask().bounds)));
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .when(self.source.is_some_and(|(n, _)| n == i), |b| {
            b.border_2().border_color(rgb(t.accent)).opacity(0.78)
        })
        .when(self.target == Some(i), |b| {
            b.border_2().border_color(rgb(t.accent)).child(
                label("移到这里", 13., WHITE)
                    .absolute()
                    .top(px(10.))
                    .right(px(10.))
                    .px(px(8.))
                    .h(px(24.))
                    .rounded(px(4.))
                    .bg(rgb(0x007ba8)),
            )
        })
    }

    pub(super) fn events(&self, cx: &Context<Viewer>) -> Canvas<()> {
        self.cards.borrow_mut().clear();
        let touch = cx.listener(|v: &mut Viewer, e: &LongPressEvent, w, cx| {
            if e.phase == TouchPhase::Started {
                v.begin_cover_press(e.start_position, cx);
            }
            if v.list.press.source.is_some() {
                w.prevent_default();
                cx.stop_propagation();
                v.update_cover_press(e.position, e.phase, cx);
            }
        });
        #[cfg(target_os = "windows")]
        let down = cx.listener(|v: &mut Viewer, e: &MouseDownEvent, _, cx| {
            if e.button != MouseButton::Left
                || v.list.press.hit(e.position).is_none()
                || !v.can_press_cover()
            {
                return;
            }
            let start = e.position;
            v.list.press.source = None;
            v.list.press.pending = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(GestureTuning::default().long_press_duration)
                    .await;
                let _ = this.update(cx, |v, cx| {
                    if v.button_press.is_some_and(|p| p.near(start)) {
                        v.begin_cover_press(start, cx);
                    }
                });
            }));
        });
        #[cfg(target_os = "windows")]
        let moved = cx.listener(|v: &mut Viewer, e: &MouseMoveEvent, _, cx| {
            let phase = if e.pressed_button == Some(MouseButton::Left) {
                TouchPhase::Moved
            } else {
                TouchPhase::Cancelled
            };
            v.update_cover_press(e.position, phase, cx);
        });
        #[cfg(target_os = "windows")]
        let up = cx.listener(|v: &mut Viewer, e: &MouseUpEvent, _, cx| {
            if e.button == MouseButton::Left {
                v.list.press.pending = None;
                if v.list.press.source.is_some() {
                    cx.stop_propagation();
                    v.update_cover_press(e.position, TouchPhase::Ended, cx);
                }
            }
        });
        canvas(
            |_, _, _| (),
            move |_, _, w, _| {
                w.on_mouse_event(move |e: &LongPressEvent, phase, w, cx| {
                    if phase.capture() {
                        touch(e, w, cx)
                    }
                });
                #[cfg(target_os = "windows")]
                {
                    w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                        if phase.capture() {
                            down(e, w, cx)
                        }
                    });
                    w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                        if phase.capture() {
                            moved(e, w, cx)
                        }
                    });
                    w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                        if phase.capture() {
                            up(e, w, cx)
                        }
                    });
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

impl Viewer {
    fn can_press_cover(&self) -> bool {
        self.wall.page == Page::Follows
            && self.wall.overlay.is_none()
            && !self.follows.multi
            && self.follows.target.is_none()
    }
    fn begin_cover_press(&mut self, start: PointPx, cx: &mut Context<Self>) {
        if !self.can_press_cover() {
            return;
        }
        let p = &mut self.list.press;
        let Some(i) = p.hit(start) else { return };
        self.button_press = None;
        p.source = Some((i, start));
        p.moved = false;
        p.target = None;
        cx.notify();
    }
    fn update_cover_press(&mut self, pos: PointPx, phase: TouchPhase, cx: &mut Context<Self>) {
        let Some((i, start)) = self.list.press.source else {
            return;
        };
        let cancel = phase == TouchPhase::Cancelled || !self.can_press_cover();
        let p = &mut self.list.press;
        p.moved |= (pos - start).magnitude() > f64::from(GestureTuning::default().touch_slop);
        p.target = p
            .hit(pos)
            .filter(|&j| p.moved && i != j && self.follows.data.can_reorder(i, j));
        if cancel || phase == TouchPhase::Ended {
            p.source = None;
            let target = p.target.take();
            if !cancel {
                if !p.moved && p.hit(pos) == Some(i) {
                    self.activate(Action::Follow(F::Open(Panel::Details(i))), cx);
                } else if let Some(j) = target {
                    let folder = self.follows.data.entries[i].folder;
                    self.follows.data.fix_order(folder, Some((i, j)));
                    self.follows.filter();
                    self.save_follows();
                }
            }
        }
        cx.notify();
    }
}
