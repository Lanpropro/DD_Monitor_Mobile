//! Touch equivalent of the desktop snap grid. No player moves until release.
use super::*;
use crate::grid::Snap;

#[derive(Clone, Copy)]
pub(super) struct GridDrag {
    slot: usize,
    kind: Snap,
    start: [usize; 4],
    corner: Option<(bool, bool)>,
    area: [usize; 4],
    valid: bool,
    swap: Option<usize>,
}

impl GridDrag {
    pub(super) fn corner(rect: Rect, x: f32, y: f32, w: f32, h: f32) -> Option<(bool, bool)> {
        let dx = x - rect.x * w;
        let dy = y - rect.y * h;
        let (rw, rh) = (rect.w * w, rect.h * h);
        let hit = 26f32.min(rw * 0.32).min(rh * 0.32);
        (dx.min(rw - dx) <= hit && dy.min(rh - dy) <= hit).then_some((dx > rw / 2., dy > rh / 2.))
    }

    pub(super) fn new(wall: &Wall, slot: usize, corner: Option<(bool, bool)>) -> Option<Self> {
        let kind = wall.layouts.snap(wall.preset)?;
        let start = wall.layouts.footprint(wall.preset, slot)?;
        Some(Self {
            slot,
            kind,
            start,
            corner,
            area: start,
            valid: true,
            swap: None,
        })
    }

    fn proposal(&self, dx: i32, dy: i32) -> [usize; 4] {
        let [x, y, w, h] = self.start.map(|n| n as i32);
        let n = self.kind.size() as i32;
        if let Some((right, bottom)) = self.corner {
            let max_w = if right { n - x } else { x + w };
            let max_h = if bottom { n - y } else { y + h };
            let dw = if right { dx } else { -dx };
            let dh = if bottom { dy } else { -dy };
            let (nw, nh) = if self.kind == Snap::Aspect {
                let delta = if dw.abs() > dh.abs() { dw } else { dh };
                let span = (w + delta).clamp(1, max_w.min(max_h));
                (span, span)
            } else {
                ((w + dw).clamp(1, max_w), (h + dh).clamp(1, max_h))
            };
            [
                if right { x } else { x + w - nw },
                if bottom { y } else { y + h - nh },
                nw,
                nh,
            ]
            .map(|v| v as usize)
        } else {
            [(x + dx).clamp(0, n - w), (y + dy).clamp(0, n - h), w, h].map(|v| v as usize)
        }
    }

    pub(super) fn update(
        &mut self,
        wall: &Wall,
        event: &TouchDragEvent,
        w: f32,
        h: f32,
        on_wall: bool,
    ) {
        let b = self.kind.board(w, h);
        let delta = event.position - event.start_position;
        let n = self.kind.size() as f32;
        let dx = (f32::from(delta.x) * n / (b.w * w)).round() as i32;
        let dy = (f32::from(delta.y) * n / (b.h * h)).round() as i32;
        self.area = self.proposal(dx, dy);
        self.swap = None;
        self.valid = on_wall && wall.rotation.pending() == 0;
        if !self.valid || self.start == self.area {
            return;
        }
        let [x, y, width, height] = self.area;
        for (i, p) in wall.slots.iter().enumerate() {
            if i == self.slot || p.is_none() {
                continue;
            }
            let Some([ax, ay, aw, ah]) = wall.layouts.footprint(wall.preset, i) else {
                continue;
            };
            if x < ax + aw && ax < x + width && y < ay + ah && ay < y + height {
                if self.corner.is_none() && self.area == [ax, ay, aw, ah] {
                    self.swap = Some(i);
                } else {
                    self.valid = false;
                    return;
                }
            }
        }
    }

    pub(super) fn commit(&self, wall: &mut Wall) -> bool {
        if !self.valid
            || self.area == self.start
            || wall.layouts.snap(wall.preset) != Some(self.kind)
        {
            return false;
        }
        if let Some(to) = self.swap {
            wall.swap(self.slot, to);
            return true;
        }
        wall.place_on_grid(self.slot, self.area)
    }

    pub(super) fn guide(&self, w: f32, h: f32) -> Div {
        let b = self.kind.board(w, h);
        let n = self.kind.size();
        let (dx, dy) = (w * b.w / n as f32, h * b.h / n as f32);
        let [x, y, cols, rows] = self.area;
        let color = if self.valid { 0x38bdf8 } else { 0xfb7299 };
        let text = if !self.valid {
            "无法放置".to_string()
        } else if self.swap.is_some() {
            "交换".into()
        } else if self.corner.is_some() {
            format!("{cols} × {rows}")
        } else {
            "移动".into()
        };
        let mut root = at(b.x * w, b.y * h, b.w * w, b.h * h).bg(rgba(0x080b1240));
        for j in 0..n {
            for i in 0..n {
                root = root.child(
                    at(i as f32 * dx + 3., j as f32 * dy + 3., dx - 6., dy - 6.)
                        .rounded(px(6.))
                        .border_1()
                        .border_color(rgba(0xffffff6a)),
                );
            }
        }
        root.child(
            at(
                x as f32 * dx + 3.,
                y as f32 * dy + 3.,
                cols as f32 * dx - 6.,
                rows as f32 * dy - 6.,
            )
            .rounded(px(8.))
            .border(px(3.))
            .border_color(rgb(color))
            .bg(rgba((color << 8) | 0x55))
            .flex()
            .items_center()
            .justify_center()
            .child(
                label(text, 13., WHITE)
                    .rounded(px(8.))
                    .px(px(8.))
                    .py(px(4.))
                    .bg(rgba(0x101114c0)),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{point, px, Action, GridDrag, Snap, TouchDragEvent, TouchPhase, Wall};

    #[test]
    fn preview_does_not_move_rooms_or_overwrite_occupied_cells() {
        let mut wall = Wall::default();
        wall.act(Action::Trial(2));
        wall.act(Action::SnapLayout(Snap::Sixteen));
        let old = wall.encode().unwrap();
        let mut drag = GridDrag::new(&wall, 0, Some((true, true))).unwrap();
        let movement = |x| TouchDragEvent {
            start_position: point(px(310.), px(170.)),
            position: point(px(x), px(360.)),
            phase: TouchPhase::Moved,
        };
        drag.update(&wall, &movement(622.), 1280., 744., true);
        assert!(!drag.commit(&mut wall));
        drag.update(&wall, &movement(310.), 1280., 744., false);
        assert!(!drag.commit(&mut wall));
        drag.update(&wall, &movement(310.), 1280., 744., true);
        assert!(drag.valid);
        assert_eq!(wall.encode().unwrap(), old);
        assert!(drag.commit(&mut wall));
        assert_eq!(wall.layouts.footprint(wall.preset, 0), Some([0, 0, 1, 2]));
        assert_eq!(wall.capacity(), 15);
        assert_eq!(wall.slots[1].unwrap().live, Some(55));
        assert!(wall.layouts.valid());
    }

    #[test]
    fn resize_from_either_corner_and_keep_aspect() {
        let mut wall = Wall::default();
        wall.act(Action::SnapLayout(Snap::Nine));
        let mut d = GridDrag::new(&wall, 4, Some((false, false))).unwrap();
        assert_eq!(d.proposal(-1, -1), [0, 0, 2, 2]);
        assert_eq!(d.proposal(1, 1), [1, 1, 1, 1]);
        d.corner = Some((true, true));
        assert_eq!(d.proposal(2, 0), [1, 1, 2, 1]);
        d.kind = Snap::Aspect;
        assert_eq!(d.proposal(2, 0), [1, 1, 3, 3]);
        d.corner = None;
        assert_eq!(d.proposal(-3, 2), [0, 3, 1, 1]);
    }
}
