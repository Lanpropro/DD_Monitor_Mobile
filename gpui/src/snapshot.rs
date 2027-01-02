use crate::{
    audio::Audio,
    gestures::Bindings,
    grid::Layouts,
    model::{Preview, Wall, QUALITY},
    placement::{canonical, valid_id},
    rotation::Rotation,
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path, time::Instant};

const FILE: &str = "wall-v1.json";
#[derive(Serialize, Deserialize)]
enum Room {
    Missing,
    Bilibili(usize),
    Sample(usize),
}
#[derive(Serialize, Deserialize)]
struct Entry {
    room: Room,
    quality: usize,
    #[serde(default)]
    automatic: bool,
    comments: bool,
    #[serde(default)]
    fit: crate::monitor::Fit,
}
#[derive(Serialize, Deserialize)]
struct Snapshot {
    version: u32,
    preset: usize,
    selected: Option<usize>,
    slots: [Option<Entry>; 16],
    layouts: Layouts,
    rotation: Rotation,
    audio: Audio,
    bindings: Bindings,
    #[serde(default)]
    volume_gestures: bool,
    #[serde(default)]
    policy: crate::policy::Policy,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid wall snapshot")
}

impl Wall {
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let slots = self.slots.map(|p| {
            p.map(|p| Entry {
                room: match p.live {
                    None if p.missing => Room::Missing,
                    None => Room::Sample(p.room),
                    Some(id) => Room::Bilibili(canonical(id)),
                },
                quality: p.quality,
                automatic: p.automatic,
                comments: p.comments,
                fit: p.fit,
            })
        });
        let data = Snapshot {
            version: 1,
            preset: self.preset,
            selected: self.selected,
            slots,
            layouts: self.layouts.clone(),
            rotation: self.rotation.clone(),
            audio: self.audio.clone(),
            bindings: self.bindings.clone(),
            volume_gestures: true,
            policy: self.policy,
        };
        Ok(serde_json::to_vec(&data)?)
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let data: Snapshot = serde_json::from_slice(bytes)?;
        if data.version != 1
            || !data.layouts.valid()
            || data.preset >= data.layouts.len()
            || !data.audio.valid()
            || !data.bindings.valid()
            || !data.policy.valid()
        {
            return Err(invalid());
        }
        let capacity = data.layouts.cells(data.preset).len();
        if !data.rotation.valid(data.layouts.len(), capacity)
            || data
                .selected
                .is_some_and(|i| i >= capacity || data.slots[i].is_none())
        {
            return Err(invalid());
        }
        let mut wall = Self {
            preset: data.preset,
            selected: data.selected,
            layouts: data.layouts,
            rotation: data.rotation,
            audio: data.audio,
            bindings: data.bindings,
            policy: data.policy,
            ..Default::default()
        };
        if !data.volume_gestures {
            wall.bindings.upgrade_volume_defaults();
        }
        for (i, entry) in data.slots.into_iter().enumerate() {
            let Some(e) = entry else { continue };
            let mut p = match e.room {
                Room::Missing => Preview {
                    missing: true,
                    ..Preview::new(0)
                },
                Room::Sample(room) if room < 4 && e.quality < QUALITY.len() => {
                    if !cfg!(feature = "developer-tools") {
                        // A previous developer wall can mix sample cells and real rooms.
                        if wall.selected == Some(i) {
                            wall.selected = None;
                        }
                        wall.rotation.touched(i);
                        wall.audio.clear(i);
                        continue;
                    }
                    Preview::new(room)
                }
                Room::Bilibili(id) if (1..=100000).contains(&e.quality) => {
                    if !valid_id(id) || id != canonical(id) || wall.room_slot(id).is_some() {
                        return Err(invalid());
                    }
                    wall.generation += 1;
                    Preview {
                        live: Some(id),
                        refreshes: wall.generation,
                        ..Preview::new(i)
                    }
                }
                _ => return Err(invalid()),
            };
            p.comments = e.comments;
            p.fit = e.fit;
            p.quality = e.quality;
            p.automatic = e.automatic;
            wall.slots[i] = Some(p);
        }
        wall.resume_pending(Instant::now());
        Ok(wall)
    }
}

pub fn load(dir: &Path) -> io::Result<Wall> {
    let path = dir.join(FILE);
    match fs::read(&path) {
        Ok(data) => match Wall::decode(&data) {
            Ok(w) => Ok(w),
            Err(e) => {
                let backup = dir.join("wall-v1.rejected");
                if !backup.exists() {
                    fs::copy(path, backup)?;
                }
                Err(e)
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Wall::default()),
        Err(e) => Err(e),
    }
}

pub fn save(dir: &Path, data: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let pending = dir.join("wall-v1.tmp");
    fs::write(&pending, data)?;
    fs::rename(pending, dir.join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::{AudioAction as A, Channel},
        model::Action::*,
    };
    #[test]
    fn fullscreen_swipes_restore_independently_of_wall_bindings() {
        use crate::gestures::{Command::*, GestureAction::*, Trigger};
        let mut w = Wall::default();
        let wall = w.bindings.clone();
        for (side, command) in [(Trigger::Left, Volume), (Trigger::Right, Brightness)] {
            for edit in [Open, Mode(true), Pick(side), Propose(command), Confirm] {
                w.act(Gesture(edit));
            }
            w = Wall::decode(&w.encode().unwrap()).unwrap();
            assert_eq!(w.bindings.get(true, Trigger::Left), Volume);
            assert_eq!(
                w.bindings.get(true, Trigger::Right),
                if side == Trigger::Left {
                    Volume
                } else {
                    Brightness
                }
            );
            assert_eq!(w.bindings.get(false, side), wall.get(false, side));
        }
        w.act(Gesture(Mode(true)));
        w.act(Gesture(Reset));
        assert_eq!(w.bindings.get(true, Trigger::Left), Brightness);
        assert_eq!(w.bindings.get(true, Trigger::Right), Volume);
    }

    #[test]
    fn upgrade_skips_only_sample_cells_and_their_pending_state() {
        let mut wall = Wall::default();
        wall.act(Trial(0));
        wall.slots[1] = Some(Preview {
            live: Some(21144080),
            quality: 250,
            ..Preview::new(1)
        });
        wall.act(Audio(A::Volume(1, 35)));
        wall.selected = Some(0);
        let upgraded = Wall::decode(&wall.encode().unwrap()).unwrap();
        assert_eq!(
            upgraded.selected,
            cfg!(feature = "developer-tools").then_some(0)
        );
        assert_eq!(
            upgraded.slots[2].is_some(),
            cfg!(feature = "developer-tools")
        );
        assert_eq!(upgraded.slots[1].unwrap().live, Some(21144080));
        assert_eq!(upgraded.audio.volume(1), 35);
        assert_eq!(upgraded.preset, wall.preset);
        wall.preset = 2;
        wall.selected = Some(1);
        let narrow = Wall::decode(&wall.encode().unwrap()).unwrap();
        assert_eq!(
            narrow.rotation.pending(),
            if cfg!(feature = "developer-tools") {
                2
            } else {
                0
            }
        );
        assert_eq!(narrow.selected, Some(1));
    }
    #[test]
    fn cold_start_with_empty_waiting_and_playing_cells() {
        let mut w = Wall::default();
        assert!(w.slots.iter().all(Option::is_none));
        w.act(Trial(2));
        w.act(Layout(3));
        w.swap(1, 3);
        w.act(Audio(A::Exclusive));
        w.act(Sound);
        w.act(Audio(A::Volume(3, 20)));
        w.act(Audio(A::Channel(3)));
        w.act(Audio(A::Solo(0)));
        w.act(Pause);
        assert!(w.receive(999, 1, r#"{"state":"waiting"}"#));
        let bytes = w.encode().unwrap();
        let json = std::str::from_utf8(&bytes).unwrap();
        for runtime in [
            "http",
            "refreshes",
            "waiting",
            "solo",
            "displaced",
            "paused",
            "zoom",
        ] {
            assert!(!json.contains(runtime), "{runtime}");
        }
        assert!(json.contains("21144080") && json.contains("23679394"));
        let w = Wall::decode(&bytes).unwrap();
        assert_eq!(w.selected, Some(3));
        assert!(w.slots[1..3].iter().all(Option::is_none));
        assert!(w.audio.solo.is_none());
        assert_eq!(w.audio.tracks[3].channel, Channel::Left);
        assert_eq!(w.status[0].state, "");
        let out = w.outputs(1280., 800., 2., true);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1]["volume"], 20);
        assert_eq!(out[1]["paused"], false);
    }
    #[test]
    fn custom_grid_restores_sixteen_distinct_room_ids_without_reusing_status() {
        use crate::grid::GridAction;
        let mut w = Wall::default();
        w.layouts.edit(w.preset, GridAction::New(4));
        let grid = w.layouts.edit(w.preset, GridAction::Save).unwrap();
        w.act(Layout(grid));
        let ids: Vec<_> = (0..16).map(|i| i32::MAX as usize + i + 1).collect();
        w.commit_plan(&w.plan(&ids)).unwrap();
        w.swap(0, 15);
        w.act(Quality(400));
        let data = w.encode().unwrap();
        let mut restored = Wall::decode(&data).unwrap();
        assert_eq!(restored.encode().unwrap(), data);
        for slot in 0..16 {
            let preview = restored.slots[slot].unwrap();
            let id = preview.live.unwrap();
            assert_eq!(restored.room_slot(id), Some(slot));
            assert_eq!(restored.status[preview.room].state, "");
            assert!(restored.receive(id, preview.refreshes, r#"{"state":"frame"}"#));
        }
        assert_eq!(restored.slots[15].unwrap().live, Some(ids[0]));
        assert_eq!(restored.slots[15].unwrap().quality, 400);
        assert!(restored.status.iter().all(|s| s.state == "frame"));
    }
    #[test]
    fn old_walls_preserve_the_requested_quality_as_an_explicit_value() {
        let mut w = Wall::default();
        w.act(Trial(2));
        w.policy.mode = crate::policy::Mode::Data;
        w.audio.tracks[0].volume = 20;
        w.audio.tracks[1].muted = true;
        w.slots[0].as_mut().unwrap().fit = crate::monitor::Fit::Cover;
        let mut old: serde_json::Value = serde_json::from_slice(&w.encode().unwrap()).unwrap();
        old.as_object_mut().unwrap().remove("policy");
        for p in old["slots"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter_map(serde_json::Value::as_object_mut)
        {
            p.remove("automatic");
            p.remove("fit");
        }
        let migrated = Wall::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(migrated.policy, Default::default());
        assert_eq!(migrated.audio, w.audio);
        assert_eq!(migrated.slots[0].unwrap().fit, crate::monitor::Fit::Contain);
        assert_eq!(migrated.outputs(1280., 800., 2., true).len(), 2);
        assert!(!migrated.slots[0].unwrap().automatic);
        assert_eq!(migrated.slots[0].unwrap().quality, 250);
        let restored = Wall::decode(&w.encode().unwrap()).unwrap();
        assert_eq!(restored.policy.mode, crate::policy::Mode::Data);
        assert_eq!(restored.slots[0].unwrap().fit, crate::monitor::Fit::Cover);
        assert!(restored.slots[0].unwrap().automatic);
    }

    #[test]
    fn invalid_snapshot_never_installs_partial_state() {
        let mut w = Wall::default();
        w.act(Trial(3));
        let baseline: serde_json::Value = serde_json::from_slice(&w.encode().unwrap()).unwrap();
        for pointer in [
            "/version",
            "/policy/limit",
            "/preset",
            "/selected",
            "/slots/0/room/Bilibili",
            "/audio/tracks/0/volume",
            "/rotation/grace",
        ] {
            let mut data = baseline.clone();
            *data.pointer_mut(pointer).unwrap() = 999.into();
            assert!(
                Wall::decode(&serde_json::to_vec(&data).unwrap()).is_err(),
                "{pointer}"
            );
        }
        let mut duplicate = baseline.clone();
        duplicate["slots"][1] = baseline["slots"][0].clone();
        assert!(Wall::decode(&serde_json::to_vec(&duplicate).unwrap()).is_err());
    }
    #[test]
    fn recovers_only_committed_snapshot_and_preserves_bad_input() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("wall-04-{}", std::process::id()));
        let mut w = Wall::default();
        assert_eq!(load(&dir)?.capacity(), 6);
        w.act(Trial(2));
        save(&dir, &w.encode()?)?;
        fs::write(dir.join("wall-v1.tmp"), "{")?;
        assert_eq!(load(&dir)?.preset, 2);
        fs::write(dir.join(FILE), "broken")?;
        assert!(load(&dir).is_err());
        save(&dir, &w.encode()?)?;
        assert_eq!(fs::read(dir.join("wall-v1.rejected"))?, b"broken");
        fs::remove_file(dir.join("wall-v1.rejected"))?;
        fs::remove_file(dir.join(FILE))?;
        fs::remove_dir(dir)
    }
}
