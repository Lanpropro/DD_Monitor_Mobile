#[path = "history/frequent.rs"]
pub(crate) mod frequent;
use crate::{
    catalog::{Catalog, Room},
    following::BILI,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const LIMIT: usize = 200;

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct History {
    pub paused: bool,
    pub recent: Vec<Visit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Visit {
    pub room: Room,
    pub time: u64,
}

impl History {
    pub fn valid(&self) -> bool {
        let mut keys = HashSet::new();
        self.recent.len() <= LIMIT
            && self.recent.iter().all(|v| {
                v.room.platform == BILI && v.room.valid() && v.time > 0 && keys.insert(v.room.id)
            })
    }
    pub fn get(&self, id: usize) -> Option<&Room> {
        self.recent
            .iter()
            .find(|v| v.room.id == id)
            .map(|v| &v.room)
    }
    pub fn update(&mut self, mut room: Room) -> bool {
        let Some(v) = self.recent.iter_mut().find(|v| v.room.id == room.id) else {
            return false;
        };
        if !room.valid()
            || room.platform != BILI
            || (v.room.uid != 0 && v.room.uid != room.uid)
            || room.updated < v.room.updated
        {
            return false;
        }
        room.clean_images();
        v.room = room;
        true
    }
}

impl Catalog {
    // The caller gates this on the first decoded frame for a continuous wall session.
    pub fn record(&mut self, id: usize, time: u64) -> bool {
        if self.history.paused {
            return false;
        }
        let room = self
            .index(BILI, id)
            .map(|i| self.entries[i].room.clone())
            .or_else(|| self.history.get(id).cloned())
            .unwrap_or_else(|| Room {
                platform: BILI.into(),
                id,
                name: format!("B 站 · {id}"),
                ..Default::default()
            });
        if !room.valid() || time == 0 {
            return false;
        }
        self.visit(BILI, id);
        self.history.recent.retain(|v| v.room.id != id);
        self.history.recent.insert(0, Visit { room, time });
        self.history.recent.truncate(LIMIT);
        true
    }

    pub fn clear_history(&mut self) {
        self.history.recent.clear();
        for entry in &mut self.entries {
            entry.visits = 0;
            entry.score = Default::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrading_preserves_follows_and_adds_empty_history() {
        let mut c = Catalog::default();
        c.add(
            Room {
                platform: BILI.into(),
                id: 123,
                name: "A".into(),
                ..Default::default()
            },
            0,
        );
        c.visit(BILI, 123);
        let mut json = serde_json::to_value(c).unwrap();
        json.as_object_mut().unwrap().remove("history");
        let upgraded: Catalog = serde_json::from_value(json).unwrap();
        assert_eq!(upgraded.entries[0].visits, 1);
        assert!(upgraded.history.recent.is_empty() && upgraded.history.valid());
    }
    #[test]
    fn recording_pauses_and_clear_cannot_be_undone_by_late_metadata() {
        let mut c = Catalog::default();
        let mut r = Room {
            platform: BILI.into(),
            id: 25,
            name: "A".into(),
            uid: 24,
            ..Default::default()
        };
        c.add(r.clone(), 0);
        assert!(c.record(25, 2));
        c.history.paused = true;
        assert!(!c.record(26, 3));
        assert!(!c.record(25, 3));
        assert_eq!(c.entries[0].visits, 1);
        c.history.paused = false;
        c.record(26, 4);
        c.record(25, 5);
        r.uid = 50;
        assert!(!c.history.update(r.clone()));
        assert_eq!(c.history.recent.len(), 2);
        assert_eq!(c.history.recent[0].time, 5);
        c.clear_history();
        assert_eq!(c.entries[0].visits, 0);
        assert!(!c.history.update(r));
        assert!(c.history.recent.is_empty());
    }
    #[test]
    fn bounded_history_survives_unfollow_and_drops_private_image_queries() {
        let mut c = Catalog::default();
        for i in 1..=LIMIT + 2 {
            c.record(i, 123);
        }
        assert_eq!(c.history.recent.len(), LIMIT);
        assert!(c.history.get(2).is_none());
        let r = Room {
            platform: BILI.into(),
            id: 3,
            uid: 99,
            name: "B".into(),
            cover: "https://example/a?x".into(),
            ..Default::default()
        };
        c.add(r.clone(), 0);
        assert!(c.history.update(r));
        c.remove(&[0]);
        assert_eq!(c.history.get(3).unwrap().cover, "https://example/a");
        assert!(c.history.valid());
    }
}
