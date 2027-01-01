use crate::{
    grid::{Frozen, STACKS},
    layout::{Grid, PRESETS},
    model::{Overlay, Wall},
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Serialize, Deserialize)]
pub struct Rotation {
    pub portrait: bool,
    pub locked: bool,
    pub grace: u64,
    #[serde(skip)]
    stacks: Option<[usize; 3]>,
    #[serde(default)]
    stack_top: Option<f32>,
    chosen: [Option<usize>; 2],
    memory: [Option<usize>; 2],
    // A tail slot may have traded places with an audible/selected room.
    // Undo only automatic exchanges that neither side has edited.
    home: [Option<usize>; 16],
    #[serde(skip)]
    displaced: [Option<Instant>; 16],
    #[serde(skip)]
    hidden: [bool; 16],
}
impl Default for Rotation {
    fn default() -> Self {
        Self {
            portrait: false,
            locked: false,
            grace: 10,
            stacks: None,
            stack_top: None,
            chosen: [None; 2],
            memory: [None; 2],
            home: [None; 16],
            displaced: [None; 16],
            hidden: [false; 16],
        }
    }
}
impl Rotation {
    pub fn valid(&self, count: usize, capacity: usize) -> bool {
        (1..=120).contains(&self.grace)
            && self
                .stack_top
                .is_none_or(|top| (0.25..=0.625).contains(&top))
            && self
                .chosen
                .iter()
                .chain(&self.memory)
                .flatten()
                .all(|&id| id < count)
            && self.home.iter().enumerate().all(|(i, v)| {
                v.is_none_or(|j| i >= capacity && j < capacity && !self.home[..i].contains(v))
            })
    }
    pub fn remember(&mut self, id: usize, manual: bool) {
        let i = self.portrait as usize;
        self.memory[i] = Some(id);
        self.chosen[i] = manual.then_some(id);
    }
    pub fn change_grace(&mut self) {
        self.grace = match self.grace {
            10 => 3,
            3 => 5,
            5 => 15,
            15 => 30,
            30 => 60,
            _ => 10,
        };
    }
    pub fn moved(&mut self, from: usize, to: usize) {
        self.displaced.swap(from, to);
    }
    pub fn replaced(&mut self, slot: usize) {
        self.displaced[slot] = None;
    }
    pub fn touched(&mut self, slot: usize) {
        self.home[slot] = None;
        for home in &mut self.home {
            if *home == Some(slot) {
                *home = None
            }
        }
    }
    pub fn clear_pending(&mut self) {
        self.home.fill(None);
        self.displaced.fill(None);
        self.hidden.fill(false);
    }
    pub fn pending(&self) -> usize {
        self.hidden.iter().filter(|&&v| v).count()
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.displaced
            .iter()
            .flatten()
            .min()
            .map(|t| *t + Duration::from_secs(self.grace))
    }
}
impl Wall {
    pub(crate) fn forget(&mut self, i: usize) {
        self.slots[i] = None;
        self.rotation.hidden[i] = false;
        self.rotation.displaced[i] = None;
        self.audio.clear(i);
    }

    pub fn expire(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for i in 0..16 {
            if self.rotation.displaced[i]
                .is_some_and(|t| now.duration_since(t) >= Duration::from_secs(self.rotation.grace))
            {
                self.rotation.displaced[i] = None;
                if self.rotation.hidden[i] {
                    self.forget(i);
                    changed = true;
                }
            }
        }
        if self.rotation.pending() == 0 && self.overlay == Some(Overlay::Parked) {
            self.overlay = None
        }
        changed
    }

    pub fn is_ordinary(&self, id: usize) -> bool {
        id < PRESETS.len() || self.layouts.stack_index(id).is_some()
    }

    fn ordinary_for(&self, portrait: bool) -> Vec<usize> {
        if portrait {
            self.rotation.stacks.into_iter().flatten().collect()
        } else {
            (0..PRESETS.len()).collect()
        }
    }

    pub fn ordinary_layouts(&self) -> Vec<usize> {
        self.ordinary_for(self.rotation.portrait)
    }

    pub fn sync_portrait_layouts(&mut self, width: f32, height: f32, visible: bool) {
        let portrait = if self.rotation.locked {
            self.rotation.portrait
        } else {
            height > width
        };
        if !portrait || self.fullscreen || width <= 0. || height <= 0. {
            return;
        }
        // A wall tile has a 3 px inset on all sides. The minimum grid track
        // is half a row, including on the tallest and shortest viewports.
        let top = (((width - 6.) * 9. / 16. + 6.) / self.content_height(height, visible))
            .clamp(0.25, 0.625);
        self.ensure_stacks(top);
    }

    fn ensure_stacks(&mut self, top: f32) {
        if self.rotation.stacks.is_some() && self.rotation.stack_top == Some(top) {
            return;
        }
        // Append as needed, never insert before layouts referenced by older
        // snapshots, orientation pairs, or the current selection.
        let ids = self.rotation.stacks.unwrap_or_else(|| {
            std::array::from_fn(|i| {
                (PRESETS.len()..self.layouts.len())
                    .find(|&id| self.layouts.stack_index(id) == Some(i))
                    .unwrap_or_else(|| {
                        let stack = Frozen {
                            name: STACKS[i].into(),
                            grid: Grid::portrait_stack(i + 2, top),
                            portrait: Some(true),
                        };
                        self.layouts
                            .restore(&stack, None)
                            .expect("valid portrait stack")
                    })
            })
        });
        if let Some(old) = self.rotation.stack_top.filter(|&old| old != top) {
            for (i, id) in ids.into_iter().enumerate() {
                self.layouts.fit_portrait(id, i + 2, old, top);
            }
        }
        self.rotation.stacks = Some(ids);
        self.rotation.stack_top = Some(top);
    }

    fn destination(&self, portrait: bool) -> usize {
        let d = portrait as usize;
        let count = self.capacity();
        let compatible = |&id: &usize| self.layouts.compatible(id, portrait);
        self.rotation.chosen[d]
            .filter(compatible)
            .or_else(|| self.layouts.pair(self.preset).filter(compatible))
            .or_else(|| {
                // Ignore landscape fallbacks recorded by old versions. Explicit choices
                // and custom pairs above still take precedence in either direction.
                self.rotation.memory[d]
                    .filter(compatible)
                    .filter(|&id| !portrait || self.layouts.stack_index(id).is_some())
            })
            .unwrap_or_else(|| {
                self.ordinary_for(portrait)
                    .into_iter()
                    .min_by_key(|&id| {
                        let n = self.rectangles(id).len();
                        (count.abs_diff(n), std::cmp::Reverse(n))
                    })
                    .unwrap_or(3)
            })
    }

    pub(crate) fn exchange(&mut self, a: usize, b: usize) {
        self.slots.swap(a, b);
        self.audio.force_swap(a, b);
        self.rotation.displaced.swap(a, b);
        self.rotation.hidden.swap(a, b);
        self.selected = self.selected.map(|i| {
            if i == a {
                b
            } else if i == b {
                a
            } else {
                i
            }
        });
    }

    pub fn resume_pending(&mut self, now: Instant) {
        for i in self.capacity()..16 {
            if self.slots[i].is_some() {
                self.rotation.hidden[i] = true;
                self.rotation.displaced[i].get_or_insert(now);
            }
        }
    }

    pub(crate) fn restore_visible(&mut self, n: usize) {
        for i in 0..n {
            if self.rotation.hidden[i] {
                self.rotation.hidden[i] = false;
                if let Some(p) = self.slots[i].as_mut().filter(|p| p.live.is_some()) {
                    self.generation += 1;
                    self.status[p.room] = Default::default();
                    p.refreshes = self.generation;
                }
            }
        }
    }

    pub fn rotate(&mut self, portrait: bool, now: Instant) {
        self.expire(now);
        if self.rotation.locked || self.rotation.portrait == portrait {
            return;
        }
        if portrait && self.rotation.stacks.is_none() {
            self.ensure_stacks(self.rotation.stack_top.unwrap_or(0.375));
        }
        self.rotation.memory[self.rotation.portrait as usize] = Some(self.preset);
        let next = self.destination(portrait);
        let old = self.capacity();
        let n = self.rectangles(next).len();
        self.overlay = None;
        if n < old {
            // Prefer audible, selected and live streams, then preserve slot order.
            let mut keep: Vec<_> = (0..old).filter(|&i| self.slots[i].is_some()).collect();
            keep.sort_by_key(|&i| {
                let p = self.slots[i].unwrap();
                (
                    !self.audible(i),
                    self.selected != Some(i),
                    !(p.live.is_some() && self.status[p.room].state == "frame" && !p.paused),
                    i,
                )
            });
            keep.truncate(n);
            for &i in keep.iter().filter(|&&i| i >= n) {
                let j = (0..n).find(|j| !keep.contains(j)).unwrap();
                self.rotation.touched(j);
                self.rotation.home[i] = Some(j);
                self.exchange(i, j);
            }
        } else {
            for i in old..n {
                if let Some(j) = self.rotation.home[i].take() {
                    self.exchange(i, j);
                }
            }
        }
        self.preset = next;
        self.rotation.portrait = portrait;
        self.rotation.memory[portrait as usize] = Some(next);
        self.restore_visible(n);
        self.resume_pending(now);
        if self.selected.is_some_and(|i| i >= n) {
            self.selected = self.slots[..n].iter().position(Option::is_some);
            self.fullscreen &= self.selected.is_some();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid::GridAction as G,
        model::{Action::*, Preview},
    };
    #[test]
    fn rotating_uses_desktop_stacks_and_remembers_each_direction() {
        let mut w = Wall::default();
        let now = Instant::now();
        let original = w.preset;
        let landscape = w.ordinary_layouts();
        assert_eq!(landscape, (0..PRESETS.len()).collect::<Vec<_>>());
        w.sync_portrait_layouts(800., 1280., true);
        w.rotate(true, now);
        let portrait = w.ordinary_layouts();
        assert_eq!(portrait.len(), 3);
        assert_eq!(w.preset, portrait[2]); // 6 slots is equally close to 5 and 7.
        for (i, &id) in portrait.iter().enumerate() {
            assert!(w.is_ordinary(id) && !landscape.contains(&id));
            let cells = w.rectangles(id);
            assert_eq!(cells.len(), 3 + 2 * i);
            assert_eq!(cells[0].w, 1.);
            assert!(
                (cells[0].h * w.content_height(1280., true) - 6. - 794. * 9. / 16.).abs() < 0.001
            );
            assert!(cells[1..]
                .chunks_exact(2)
                .all(|pair| { pair[0].x == 0. && pair[1].x == 0.5 && pair[0].y == pair[1].y }));
        }
        w.act(Layout(portrait[0]));
        w.rotate(false, now);
        assert_eq!((w.preset, w.ordinary_layouts()), (original, landscape));
        w.rotate(true, now);
        assert_eq!(w.preset, portrait[0]);
        assert!(w.layouts.valid());
    }

    #[test]
    fn device_resize_updates_defaults_but_preserves_adjusted_stacks_and_older_ids() {
        let mut w = Wall::default();
        let old = w.layouts.ensure_snap(crate::grid::Snap::Nine);
        w.sync_portrait_layouts(800., 1280., true);
        w.rotate(true, Instant::now());
        let ids = w.ordinary_layouts();
        let id = ids[0];
        assert!(id > old && !w.is_ordinary(old));
        let divider = w
            .layouts
            .edges(id)
            .into_iter()
            .find(|e| !e.divider.vertical)
            .unwrap()
            .divider;
        w.layouts.move_divider(id, divider, 0., 0.55);
        let customized = w.rectangles(id);
        let before = w.rectangles(ids[1]);
        let count = w.layouts.len();
        w.rotation = serde_json::from_slice(&serde_json::to_vec(&w.rotation).unwrap()).unwrap();
        w.sync_portrait_layouts(800., 1280., false);
        assert_eq!(w.rectangles(id), customized);
        assert!((w.rectangles(ids[1])[0].h * 1280. - 6. - 794. * 9. / 16.).abs() < 0.001);
        w.sync_portrait_layouts(390., 844., true);
        assert_eq!(w.ordinary_layouts(), ids);
        assert_eq!(w.layouts.len(), count);
        assert_eq!(w.rectangles(id), customized);
        assert_ne!(w.rectangles(ids[1]), before);
        assert!(w.layouts.valid());
    }

    #[test]
    fn an_automatic_landscape_fallback_is_not_a_portrait_choice() {
        for preset in [3, PRESETS.len()] {
            let mut w = Wall::default();
            w.layouts.ensure_snap(crate::grid::Snap::Aspect);
            w.act(Layout(preset));
            // Earlier versions sometimes remembered the horizontal layout for both directions.
            w.rotation.memory[1] = Some(preset);
            w.rotate(true, Instant::now());
            assert!(w.ordinary_layouts().contains(&w.preset));
            w.rotate(false, Instant::now());
            assert_eq!(w.preset, preset);
        }
    }

    #[test]
    fn rotating_a_snap_grid_uses_portrait_then_restores_spans_and_positions() {
        let now = Instant::now();
        for kind in crate::grid::Snap::ALL {
            let mut w = Wall::default();
            w.act(SnapLayout(kind));
            let id = w.preset;
            w.slots[0] = Some(Preview::new(0));
            assert!(w.place_on_grid(0, [0, 0, 2, 2]));
            let last = w.capacity() - 1;
            w.slots[last] = Some(Preview::new(1));
            let before = w.rectangles(id);
            w.rotate(true, now);
            assert_eq!(w.preset, w.ordinary_layouts()[2]);
            assert_eq!(w.rotation.pending(), 0);
            assert_eq!(w.slots[..w.capacity()].iter().flatten().count(), 2);
            w.rotate(false, now + Duration::from_secs(1));
            assert_eq!(w.preset, id);
            assert_eq!(w.rectangles(id), before);
            assert_eq!(w.slots[0].unwrap().room, 0);
            assert_eq!(w.slots[last].unwrap().room, 1);
        }
    }

    fn nine() -> Wall {
        let mut w = Wall::default();
        for a in [
            G::Open,
            G::New(3),
            G::Select(0),
            G::Select(2),
            G::Merge,
            G::Pair(5),
            G::Save,
        ] {
            w.layouts.edit(5, a);
        }
        w.act(Layout(5));
        for i in 0..9 {
            let mut p = Preview::new(i % 4);
            p.refreshes = i;
            w.slots[i] = Some(p)
        }
        w
    }
    #[test]
    fn nine_to_seven_restores_audio_positions_and_expires_once() {
        let t = Instant::now();
        let mut w = nine();
        w.selected = Some(8);
        w.audio.tracks[8].volume = 20;
        let slots = w.slots;
        let audio = w.audio.clone();
        w.rotate(true, t);
        assert_eq!((w.capacity(), w.rotation.pending()), (7, 2));
        assert!(w.selected.unwrap() < 7);
        w.rotate(false, t + Duration::from_secs(9));
        assert_eq!((w.slots, &w.audio), (slots, &audio));
        w.rotate(true, t + Duration::from_secs(9));
        w.rotate(false, t + Duration::from_secs(11));
        assert_eq!(w.slots.iter().flatten().count(), 7);
        assert_eq!(w.rotation.pending(), 0);
    }
    #[test]
    fn lock_short_grace_and_manual_edits() {
        let mut w = nine();
        let t = Instant::now();
        w.act(Orientation);
        w.rotate(true, t);
        assert_eq!(w.preset, 5);
        w.act(Orientation);
        w.act(Grace);
        assert_eq!(w.rotation.grace, 3);
        w.rotate(true, t);
        w.act(Forget(7));
        assert_eq!(w.rotation.pending(), 1);
        w.act(Select(1));
        w.act(Remove);
        w.act(Room(3));
        w.act(Place(1));
        w.rotate(false, t + Duration::from_secs(3));
        assert_eq!(w.slots[1].unwrap().room, 3);
        assert!(w.slots[7..9].iter().all(Option::is_none));
    }
    #[test]
    fn new_content_wins_and_moved_rooms_keep_their_original_deadline() {
        let mut w = nine();
        let t = Instant::now();
        w.selected = Some(8);
        w.rotate(true, t);
        w.act(Room(3));
        w.act(Place(6));
        w.act(Replace);
        w.rotate(false, t + Duration::from_secs(2));
        assert_eq!(w.slots[6].unwrap().room, 3);
        assert_eq!(w.slots[8].unwrap().refreshes, 6);
        w.swap(7, 8);
        w.selected = Some(0);
        w.rotate(true, t + Duration::from_secs(9));
        assert!(w.expire(t + Duration::from_secs(10)));
        assert_eq!(w.rotation.pending(), 0);
    }
    #[test]
    fn explicit_direction_beats_pair_and_manual_shrink_is_transactional() {
        let mut w = nine();
        let t = Instant::now();
        w.rotate(true, t);
        w.act(Layout(3));
        assert_eq!(w.overlay, Some(Overlay::Shrink(3)));
        w.act(Dismiss);
        assert_eq!(w.rotation.pending(), 2);
        w.act(Layout(3));
        w.act(Layout(3));
        w.rotate(false, t);
        w.rotate(true, t);
        assert_eq!((w.preset, w.rotation.pending()), (3, 0));
        assert_eq!(w.slots.iter().flatten().count(), 4);
    }
}
