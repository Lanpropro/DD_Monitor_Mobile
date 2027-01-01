//! Only request a count for the visible selection. No rank list or disk cache.
use super::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub(super) const TOKEN: usize = 2_000_000_003;

#[derive(Default)]
pub(super) struct Audience {
    // (canonical room, anchor) -> last request, displayed count
    rooms: HashMap<(usize, usize), (Instant, Option<String>)>,
}

impl Audience {
    fn due(&mut self, key: (usize, usize), now: Instant) -> bool {
        if self
            .rooms
            .get(&key)
            .is_some_and(|(at, _)| now.duration_since(*at) < Duration::from_secs(60))
        {
            return false;
        }
        self.rooms.insert(key, (now, None));
        true
    }

    pub(super) fn refresh(&mut self, room: &crate::catalog::Room, wall: &Wall) {
        if room.uid == 0 || !self.due((room.id, room.uid), Instant::now()) {
            return;
        }
        self.rooms
            .retain(|&(id, _), _| wall.room_slot(id).is_some());
        crate::video_bridge::command(
            &json!({"token":TOKEN, "audience":room.id, "uid":room.uid}).to_string(),
        );
    }

    pub(super) fn receive(&mut self, data: &str) {
        let Ok(v) = serde_json::from_str::<Value>(data) else {
            return;
        };
        if let (Some(id), Some(uid), Some(value)) = (
            v["room"].as_u64(),
            v["uid"].as_u64(),
            v["onlineNumText"].as_str(),
        ) {
            if let Some((_, number)) = self.rooms.get_mut(&(id as usize, uid as usize)) {
                *number = Some(value.to_string());
            }
        }
    }

    pub(super) fn label(&self, room: &crate::catalog::Room) -> &str {
        self.rooms
            .get(&(room.id, room.uid))
            .and_then(|(_, v)| v.as_deref())
            .unwrap_or("—")
    }
}

#[cfg(test)]
mod tests {
    use super::{Audience, Duration, Instant};
    #[test]
    fn count_is_throttled_per_room_and_never_reassigned() {
        let mut audience = Audience::default();
        let now = Instant::now();
        let room = crate::catalog::Room {
            id: 5,
            uid: 12,
            ..Default::default()
        };
        assert!(audience.due((5, 12), now));
        assert!(!audience.due((5, 12), now + Duration::from_secs(59)));
        audience.receive(r#"{"room":5,"uid":22,"onlineNumText":"33"}"#);
        audience.receive(r#"{"room":5,"uid":12,"online":1555}"#);
        assert_eq!(audience.label(&room), "—");
        audience.receive(r#"{"room":5,"uid":12,"onlineNumText":"98"}"#);
        assert_eq!(audience.label(&room), "98");
        assert!(audience.due((5, 12), now + Duration::from_secs(60)));
        audience.receive(r#"{"error":"unavailable"}"#);
        assert_eq!(audience.label(&room), "—");
    }
}
