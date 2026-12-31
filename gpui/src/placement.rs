use crate::model::{Page, Preview, Wall};
use std::collections::HashSet;

// Trial buttons still issue these short numbers. Other inputs are resolved by
// the Bilibili adapter before placement. Only canonical IDs go into snapshots.
pub fn canonical(id: usize) -> usize {
    match id {
        999 => 23679394,
        55 => 21144080,
        7777 => 545068,
        _ => id,
    }
}

pub(crate) fn valid_id(id: usize) -> bool {
    // Zero is reserved for host commands, and the Android bridge uses jlong.
    id > 0 && id <= i64::MAX as usize
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub slot: usize,
    preset: usize,
    occupant: Option<Preview>,
    waiting: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Destination {
    Empty(usize),
    Replace(usize),
    Existing(usize),
    Duplicate,
    Full,
    Invalid,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    preset: usize,
    replacements: Vec<(usize, Target)>,
    pub rows: Vec<(usize, Destination)>,
}

impl Plan {
    pub fn assign(&mut self, wall: &Wall, row: usize, slot: usize) -> Result<(), &'static str> {
        if !matches!(self.rows.get(row), Some((_, Destination::Full))) {
            return Err("只能为没有空位的房间指定替换");
        }
        let target = wall
            .target(slot)
            .filter(|t| t.preset == self.preset)
            .ok_or("直播墙已变化，请重新预览")?;
        let old = target.occupant.ok_or("请选择已有画面的格位")?;
        if self.replacements.iter().any(|(_, t)| t.slot == slot) {
            return Err("这个格位已经指定给其他房间");
        }
        if old.live.is_some_and(|old| {
            self.rows
                .iter()
                .any(|&(id, _)| canonical(id) == canonical(old))
        }) {
            return Err("不能替换本次已选择的房间");
        }
        self.replacements.push((row, target));
        self.rows[row].1 = Destination::Replace(slot);
        Ok(())
    }

    pub fn ready(&self) -> bool {
        !self.rows.is_empty()
            && self.rows.iter().enumerate().all(|(row, (_, d))| match *d {
                Destination::Empty(_) => true,
                Destination::Replace(slot) => self
                    .replacements
                    .iter()
                    .any(|(i, t)| *i == row && t.slot == slot),
                _ => false,
            })
    }
}

impl Wall {
    // Include temporarily parked streams. They can return on rotation.
    pub fn room_slot(&self, id: usize) -> Option<usize> {
        let id = canonical(id);
        self.slots
            .iter()
            .position(|p| p.and_then(|p| p.live).map(canonical) == Some(id))
    }

    pub fn target(&self, slot: usize) -> Option<Target> {
        if slot >= self.capacity() {
            return None;
        }
        let occupant = self.slots[slot];
        Some(Target {
            slot,
            preset: self.preset,
            occupant,
            waiting: occupant.is_some_and(|p| {
                p.missing || (p.live.is_some() && self.status[p.room].state == "waiting")
            }),
        })
    }

    pub fn in_place(&self, slot: usize) -> Option<Target> {
        self.target(slot)
            .filter(|t| t.occupant.is_none() || t.waiting)
    }

    // Occupied targets from the thumbnail picker require explicit UI confirmation.
    // Recheck the original target even if the lookup completed after a wall update.
    pub fn place_live(&mut self, target: Target, id: usize) -> Result<(), &'static str> {
        if self.target(target.slot) != Some(target) {
            return Err("原位置或开播状态已变化，请重新选择");
        }
        if !valid_id(id) {
            return Err("房间号无效");
        }
        if self.room_slot(id).is_some() {
            return Err("该房间已在直播墙上");
        }
        self.insert_live(target.slot, canonical(id));
        self.show_wall(target.slot);
        Ok(())
    }

    pub fn plan(&self, ids: &[usize]) -> Plan {
        let mut empty = (0..self.capacity()).filter(|&i| self.slots[i].is_none());
        let mut seen = HashSet::new();
        let rows = ids
            .iter()
            .map(|&id| {
                let dest = if !valid_id(id) {
                    Destination::Invalid
                } else if !seen.insert(canonical(id)) {
                    Destination::Duplicate
                } else if let Some(i) = self.room_slot(id) {
                    Destination::Existing(i)
                } else {
                    empty.next().map_or(Destination::Full, Destination::Empty)
                };
                (id, dest)
            })
            .collect();
        Plan {
            preset: self.preset,
            replacements: Vec::new(),
            rows,
        }
    }

    pub fn commit_plan(&mut self, plan: &Plan) -> Result<(), &'static str> {
        if !plan.ready() {
            return Err("请移除冲突房间或选择更大的布局");
        }
        let ids: Vec<_> = plan.rows.iter().map(|&(id, _)| id).collect();
        let mut current = self.plan(&ids);
        // Replay explicit assignments against the current occupants, then compare
        // generations and waiting state before changing even the first empty tile.
        for &(row, target) in &plan.replacements {
            current
                .assign(self, row, target.slot)
                .map_err(|_| "直播墙已变化，请重新预览")?;
        }
        if &current != plan {
            return Err("直播墙已变化，请重新预览");
        }
        let mut first = None;
        for &(id, dest) in &plan.rows {
            let (Destination::Empty(slot) | Destination::Replace(slot)) = dest else {
                unreachable!()
            };
            self.insert_live(slot, canonical(id));
            first.get_or_insert(slot);
        }
        self.show_wall(first.expect("a ready plan is non-empty"));
        Ok(())
    }

    fn show_wall(&mut self, selected: usize) {
        self.page = Page::Wall;
        self.all_follows = false;
        self.overlay = None;
        self.fullscreen = false;
        self.selected = Some(selected);
    }

    fn insert_live(&mut self, slot: usize, id: usize) {
        self.rotation.touched(slot);
        self.rotation.replaced(slot);
        if self.slots[slot].is_some() {
            if self.audio.follow {
                let muted = self.audio.tracks[slot].muted;
                self.audio.clear(slot);
                self.audio.tracks[slot].muted = muted;
            } else if self.audio.solo == Some(slot) {
                self.audio.solo = None;
            }
        } else if self.slots.iter().all(Option::is_none) {
            // The initial audible track belongs to the first room, even in a non-first tile.
            self.audio.force_swap(0, slot);
        }
        // Status follows the session through swaps. Reuse only an unreferenced
        // status slot, including the one just freed by a replacement.
        self.slots[slot] = None;
        let index = (0..self.status.len())
            .find(|&i| {
                !self
                    .slots
                    .iter()
                    .flatten()
                    .any(|p| p.live.is_some() && p.room == i)
            })
            .expect("a free tile always has a free status slot");
        self.status[index] = Default::default();
        self.generation += 1;
        self.slots[slot] = Some(Preview {
            live: Some(id),
            refreshes: self.generation,
            quality: 250,
            ..Preview::new(index)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action;
    use Destination::*;

    #[test]
    fn waiting_target_expires_when_the_stream_starts_or_moves() {
        let mut w = Wall::default();
        w.act(Action::Trial(2));
        assert!(w.in_place(0).is_none());
        assert!(w.receive(999, 1, r#"{"state":"waiting"}"#));
        let target = w.in_place(0).unwrap();
        let before = w.outputs(1280., 800., 2., true);
        assert!(w.receive(999, 1, r#"{"state":"loading"}"#));
        assert!(w.place_live(target, 15).is_err());
        assert!(w.receive(999, 1, r#"{"state":"frame"}"#));
        assert!(w.place_live(target, 15).is_err());
        assert_eq!(before, w.outputs(1280., 800., 2., true));
        let confirmed = w.target(0).unwrap();
        w.swap(0, 1);
        let moved = w.slots;
        assert!(w.place_live(confirmed, 15).is_err());
        assert_eq!(w.slots, moved);
        let confirmed = w.target(1).unwrap();
        w.act(Action::Refresh);
        assert!(w.place_live(confirmed, 15).is_err());
        assert!(!w.receive(999, 1, r#"{"state":"waiting"}"#));
    }

    #[test]
    fn one_slot_commit_keeps_other_players_and_ignores_stale_events() {
        let mut w = Wall::default();
        w.act(Action::Trial(2));
        w.act(Action::Layout(3));
        let untouched = w.outputs(1280., 800., 2., true)[1].clone();
        assert!(w.receive(999, 1, r#"{"state":"waiting"}"#));
        let target = w.in_place(0).unwrap();
        assert!(w.place_live(target, canonical(55)).is_err());
        w.place_live(target, 42).unwrap();
        assert!(w.audible(0));
        assert_eq!(w.selected, Some(0));
        assert_eq!(w.status[w.slots[0].unwrap().room].state, "");
        assert!(!w.receive(999, 1, r#"{"state":"frame"}"#));
        assert_eq!(w.outputs(1280., 800., 2., true)[1], untouched);
        let empty = w.in_place(3).unwrap();
        w.act(Action::Layout(5));
        assert!(w.place_live(empty, 9).is_err());
        let empty = w.in_place(3).unwrap();
        w.place_live(empty, 9).unwrap();
        assert_eq!(w.room_slot(9), Some(3));
        assert!(w.place_live(empty, 10).is_err());
    }

    #[test]
    fn batch_reports_conflicts_and_commits_in_selection_order_or_not_at_all() {
        let mut w = Wall::default();
        w.act(Action::Trial(2));
        w.act(Action::Layout(3));
        w.swap(1, 2);
        let before = w.slots;
        let conflict = w.plan(&[83, 21144080, 41]);
        assert_eq!(
            conflict.rows,
            [(83, Empty(1)), (21144080, Existing(2)), (41, Empty(3))]
        );
        assert!(!conflict.ready());
        assert!(w.commit_plan(&conflict).is_err());
        let overflow = w.plan(&[83, 41, 56, 41, 0]);
        assert_eq!(
            overflow.rows[2..],
            [(56, Full), (41, Duplicate), (0, Invalid)]
        );
        assert!(w.commit_plan(&overflow).is_err());
        assert_eq!(w.slots, before);
        let ready = w.plan(&[83, 41]);
        assert!(ready.ready());
        w.swap(2, 3);
        let moved = w.slots;
        assert!(w.commit_plan(&ready).is_err());
        assert_eq!(w.slots, moved);
        let updated = w.plan(&[41, 83]);
        w.commit_plan(&updated).unwrap();
        assert_eq!(w.room_slot(41), Some(1));
        assert_eq!(w.room_slot(83), Some(2));
        assert_eq!(w.room_slot(55), Some(3));
        assert_eq!(w.selected, Some(1));
        assert_eq!(w.page, Page::Wall);
        assert!(w.commit_plan(&updated).is_err());
    }

    #[test]
    fn first_live_room_uses_the_initial_audio_and_status_follows_swaps() {
        let mut w = Wall::default();
        w.place_live(w.in_place(3).unwrap(), 50001).unwrap();
        assert!(w.audible(3));
        w.commit_plan(&w.plan(&[50002, 50003, 50004])).unwrap();
        w.swap(0, 3);
        assert!(w.receive(50001, 1, r#"{"state":"frame"}"#));
        assert!(w.audible(0));
        let session = w.slots[0].unwrap().room;
        assert_eq!(w.status[session].state, "frame");
        w.place_live(w.target(3).unwrap(), 50005).unwrap();
        assert_eq!(w.status[session].state, "frame");
        assert_eq!(w.outputs(1280., 800., 2., true).len(), 4);
        w.place_live(w.target(3).unwrap(), 50002).unwrap();
        assert!(!w.receive(50002, 2, r#"{"state":"frame"}"#));
    }

    #[test]
    fn overflow_requires_explicit_distinct_occupied_targets() {
        let mut w = Wall::default();
        w.act(Action::Trial(2));
        w.act(Action::Layout(3));
        let before = w.slots;
        let mut conflict = w.plan(&[83, 41, 21144080, 56]);
        assert!(conflict.assign(&w, 3, 1).is_err());
        let mut plan = w.plan(&[83, 41, 56, 98]);
        assert!(plan.assign(&w, 0, 1).is_err());
        assert!(plan.assign(&w, 2, 2).is_err());
        assert!(plan.assign(&w, 2, 4).is_err());
        plan.assign(&w, 3, 0).unwrap();
        assert!(!plan.ready());
        assert!(plan.assign(&w, 2, 0).is_err());
        assert!(w.commit_plan(&plan).is_err());
        plan.assign(&w, 2, 1).unwrap();
        assert_eq!(plan.rows[2..], [(56, Replace(1)), (98, Replace(0))]);
        assert!(plan.ready());
        assert_eq!(w.slots, before);
        w.commit_plan(&plan).unwrap();
        assert_eq!(w.selected, Some(2));
        assert_eq!(
            [0, 1, 2, 3].map(|i| w.slots[i].unwrap().live.unwrap()),
            [98, 56, 83, 41]
        );
    }

    #[test]
    fn stale_replacement_cancels_the_entire_batch_including_empty_slots() {
        let mut w = Wall::default();
        w.act(Action::Trial(2));
        w.act(Action::Layout(3));
        for action in [Action::Refresh, Action::Remove] {
            let mut plan = w.plan(&[83, 41, 56]);
            plan.assign(&w, 2, 0).unwrap();
            w.act(action);
            let before = w.outputs(1280., 800., 2., true);
            assert!(w.commit_plan(&plan).is_err());
            assert_eq!(w.outputs(1280., 800., 2., true), before);
            assert!(w.slots[2..4].iter().all(Option::is_none));
        }
        let mut plan = w.plan(&[83, 41, 56, 98]);
        plan.assign(&w, 3, 1).unwrap();
        w.place_live(w.target(1).unwrap(), 72).unwrap();
        let before = w.slots;
        assert!(w.commit_plan(&plan).is_err());
        assert_eq!(w.slots, before);
    }
}
