use crate::model::{Overlay, Wall};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Serialize, Deserialize)]
pub struct Rotation {
    pub portrait: bool,
    pub locked: bool,
    pub grace: u64,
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

    fn destination(&self, portrait: bool) -> usize {
        let d = portrait as usize;
        let count = self.capacity();
        let compatible = |&id: &usize| self.layouts.compatible(id, portrait);
        self.rotation.chosen[d]
            .filter(compatible)
            .or_else(|| self.layouts.pair(self.preset).filter(compatible))
            .or_else(|| self.rotation.memory[d].filter(compatible))
            .unwrap_or_else(|| {
                (0..self.layouts.len())
                    .filter(compatible)
                    .min_by_key(|&id| {
                        let n = self.rectangles(id).len();
                        (count.abs_diff(n), std::cmp::Reverse(n))
                    })
                    .unwrap_or(3)
            })
    }

    fn exchange(&mut self, a: usize, b: usize) {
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
