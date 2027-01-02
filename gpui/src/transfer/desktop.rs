use super::*;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Input {
    follows: Follows,
    #[serde(default)]
    settings: Settings,
}
#[derive(Default, Deserialize)]
struct Settings {
    #[serde(default)]
    streamer_defaults: HashMap<String, Overrides>,
}
#[derive(Default, Deserialize)]
struct Overrides {
    volume: Option<u8>,
    playback: Option<Value>,
    windows_live_notice: Option<bool>,
    monitor_live: Option<bool>,
}
#[derive(Deserialize)]
struct Follows {
    rooms: Vec<String>,
    #[serde(default)]
    pinned: Vec<String>,
    #[serde(default)]
    platform_rooms: HashMap<String, Metadata>,
    #[serde(default)]
    custom_order: Vec<String>,
    #[serde(default)]
    follow_folders: Vec<Folder>,
}
#[derive(Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    platform: String,
    #[serde(default)]
    uname: String,
    #[serde(default)]
    resolved_room_id: String,
}
#[derive(Deserialize)]
struct Folder {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    rooms: Vec<String>,
}

fn quality(value: &Value) -> Result<Option<usize>> {
    if let Some(q) = value.get("qn").and_then(Value::as_i64) {
        return match q {
            -1 => Ok(None),
            1..=100000 => Ok(Some(q as usize)),
            _ => Err(INVALID),
        };
    }
    // CE's numeric preferences are target heights. Do not reinterpret a
    // height as qn, or an unsupported preference as the highest tier.
    Ok(match value.as_u64().ok_or(INVALID)? {
        2160 => Some(20000),
        1440 => Some(15000),
        1080 => Some(400),
        720 => Some(250),
        480 => Some(150),
        360 => Some(80),
        0 | 540 => None,
        _ => return Err(INVALID),
    })
}

pub(super) fn read(bytes: &[u8]) -> Result<Backup> {
    let Input {
        follows: f,
        settings,
    } = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let mut data = Backup {
        format: DESKTOP.into(),
        source: "desktop".into(),
        ..Backup::empty()
    };
    let ids = f.rooms.iter().collect::<HashSet<_>>();
    let mut roster = Roster {
        groups: vec![DEFAULT.into()],
        people: Vec::new(),
    };
    let mut folders = HashMap::new();
    let mut group_ids = HashSet::new();
    for folder in f.follow_folders {
        if folder.id.trim().is_empty() || !group_ids.insert(folder.id) {
            return Err("桌面分组编号为空或重复");
        }
        let name = match folder.kind.as_str() {
            "unclassified" => DEFAULT.to_string(),
            "smart" => {
                data.skipped += 1;
                continue;
            }
            "normal" => {
                let name = folder.name.trim();
                if !group_ok(name) {
                    data.skipped += 1;
                    continue;
                }
                if !roster.groups.iter().any(|g| g == name) {
                    roster.groups.push(name.into());
                }
                name.to_owned()
            }
            _ => return Err("无法识别的桌面分组类型"),
        };
        for id in folder.rooms {
            if ids.contains(&id) {
                if let Some(prev) = folders.insert(id, name.clone()) {
                    if prev != name {
                        return Err("同一主播属于多个普通分组，请先在桌面整理");
                    }
                }
            }
        }
    }
    let pinned = f.pinned.into_iter().collect::<HashSet<_>>();
    let mut ordered = HashSet::new();
    let mut seen = HashSet::new();
    data.repeated = f.rooms.len() - ids.len();
    let empty = Metadata::default();
    for key in f.custom_order.iter().chain(&f.rooms) {
        if !ids.contains(key) || !ordered.insert(key) {
            continue;
        }
        let info = f.platform_rooms.get(key).unwrap_or(&empty);
        let (prefix, value) = key.split_once(':').unwrap_or(("", key));
        if !prefix.is_empty() && !info.platform.is_empty() && prefix != info.platform {
            return Err("房间与平台标识不一致");
        }
        let platform = if !prefix.is_empty() {
            prefix
        } else if !info.platform.is_empty() {
            &info.platform
        } else {
            BILI
        };
        let mut verify = None;
        let id = if platform == BILI {
            let source = room_number(value).ok_or("桌面 B 站房间号无效")?;
            let resolved = if !info.resolved_room_id.is_empty() {
                room_number(&info.resolved_room_id).ok_or("桌面房间的规范编号无效")?
            } else {
                source
            };
            let id = canonical(resolved);
            if info.resolved_room_id.is_empty() && id == source {
                verify = Some(id);
            } else {
                data.unverified.remove(&id);
            }
            id.to_string()
        } else {
            value.to_string()
        };
        if !seen.insert((platform, id.clone())) {
            data.repeated += 1;
            continue;
        }
        if let Some(id) = verify {
            data.unverified.insert(id);
        }
        let mut rule = Rule::default();
        if let Some(row) = settings.streamer_defaults.get(key) {
            rule.play.volume = row.volume;
            if let Some(q) = &row.playback {
                rule.play.quality = quality(q)?;
                if rule.play.quality.is_none() {
                    data.skipped += 1
                }
            }
            rule.start = row.windows_live_notice == Some(true) && row.monitor_live != Some(false);
        }
        let mut name = plain(info.uname.trim(), 128);
        if name.is_empty() {
            name = if platform == BILI {
                format!("B 站 · {id}")
            } else {
                plain(&format!("{platform} · {id}"), 128)
            }
        }
        roster.people.push(Person {
            platform: platform.into(),
            id,
            name,
            rule,
            note: String::new(),
            pinned: pinned.contains(key),
            special: false,
            group: folders.get(key).cloned().unwrap_or_else(|| DEFAULT.into()),
        });
    }
    data.follows = Some(roster);
    Ok(data)
}
