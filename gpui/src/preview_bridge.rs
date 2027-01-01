//! Offline Windows counterpart of the Android activity. Never opens a URL,
//! reads device data, or submits a message. Only fixture IDs resolve here.
use crate::{
    catalog::{self, Room},
    following::BILI,
    model::{Wall, ROOMS},
    snapshot,
};
use serde_json::{json, Value};
use std::{cell::RefCell, path::Path};

type Event = (usize, usize, String);
thread_local! {
    static EVENTS: RefCell<Option<async_channel::Sender<Event>>> = const {RefCell::new(None)};
}
pub fn connect() -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    EVENTS.set(Some(tx));
    rx
}
pub fn reply(token: usize, message: String) {
    EVENTS.with_borrow(|tx| {
        if let Some(tx) = tx {
            let _ = tx.try_send((0, token, message));
        }
    });
}

pub const FIRST: usize = 1001;
const COUNT: usize = ROOMS.len();
fn sample(id: usize) -> Option<Room> {
    let index = id.checked_sub(FIRST)?;
    let &(name, title) = ROOMS.get(index)?;
    Some(Room {
        platform: BILI.into(),
        id,
        uid: id,
        name: name.into(),
        title: title.into(),
        live: Some(true),
        ..Room::default()
    })
}

pub fn seed(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    if !dir.join("follows-v1.json").try_exists()? {
        let mut data = catalog::Catalog::default();
        for id in FIRST..FIRST + COUNT {
            data.add(sample(id).unwrap(), 0);
        }
        catalog::save(dir, &data)?;
    }
    if !dir.join("wall-v1.json").try_exists()? {
        let mut wall = Wall::default();
        for slot in 0..2 {
            wall.place_live(wall.target(slot).unwrap(), FIRST + slot)
                .expect("empty sample wall");
        }
        wall.selected = Some(0);
        snapshot::save(dir, &wall.encode()?)?;
    }
    Ok(())
}

pub fn apply(snapshot: &str) -> Result<(), String> {
    let data: Value = serde_json::from_str(snapshot).map_err(|err| err.to_string())?;
    for item in data["outputs"].as_array().into_iter().flatten() {
        let (Some(id), Some(generation)) = (item["id"].as_u64(), item["generation"].as_u64())
        else {
            continue;
        };
        let frame = json!({"state":"frame","current":item["qn"],"qualities":{"150":"高清","250":"超清","400":"蓝光"}});
        EVENTS.with_borrow(|tx| {
            if let Some(tx) = tx {
                let _ = tx.try_send((id as usize, generation as usize, frame.to_string()));
            }
        });
    }
    Ok(())
}

pub fn command(value: &str) {
    if value.starts_with("backup:") {
        reply(0, "transfer:文件导入导出请在 Android 真机上测试".into());
    } else if value.starts_with("account:") && !value.contains("\"load\"") {
        reply(0, "desktop:账号或外部链接请在 Android 真机上测试".into());
    } else if let Some(name) = value.strip_prefix("name:") {
        reply(
            0,
            format!(
                "input:{}",
                json!({"title":"布局名称","value":name,"limit":24})
            ),
        );
    } else if let Ok(req) = serde_json::from_str::<Value>(value) {
        let Some(token) = req["token"].as_u64() else {
            return;
        };
        if req["title"].is_string() {
            reply(0, format!("input:{value}"));
            return;
        }
        let data = if let Some(ids) = req["rooms"].as_array() {
            Value::Object(
                ids.iter()
                    .filter_map(|id| {
                        let id = id.as_u64()? as usize;
                        Some((id.to_string(), json!(sample(id)?)))
                    })
                    .collect(),
            )
        } else {
            json!(req["room"].as_u64().and_then(|id| sample(id as usize)))
        };
        reply(token as usize, data.to_string())
    }
}

pub fn brightness(_: f32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixtures_only_and_request_token_preserved() {
        let rx = connect();
        command(r#"{"token":11,"rooms":[1001,1003,99]}"#);
        let (_, token, result) = rx.try_recv().unwrap();
        assert_eq!(token, 11);
        let rows: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(rows.as_object().unwrap().len(), 2);
        assert_eq!(rows["1001"]["id"], 1001);
        command(r#"{"token":12,"room":55}"#);
        assert_eq!(rx.try_recv().unwrap(), (0, 12, "null".into()));
        command(r#"account:{"op":"compose"}"#);
        assert!(rx.try_recv().unwrap().2.starts_with("desktop:"));
    }

    #[test]
    fn sample_output_routes_quality_to_the_current_generation() {
        let rx = connect();
        apply(r#"{"outputs":[{"id":1002,"generation":7,"qn":400},{}]}"#).unwrap();
        let (id, generation, payload) = rx.try_recv().unwrap();
        assert_eq!((id, generation), (1002, 7));
        let status: Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(status["state"], "frame");
        assert_eq!(status["current"], 400);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn initial_wall_and_catalog_do_not_overwrite_edits() {
        let dir = std::env::temp_dir().join(format!(
            "dd-preview-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        seed(&dir).unwrap();
        assert_eq!(catalog::load(&dir).unwrap().entries.len(), 4);
        assert_eq!(snapshot::load(&dir).unwrap().room_slot(FIRST), Some(0));
        snapshot::save(&dir, &Wall::default().encode().unwrap()).unwrap();
        catalog::save(&dir, &catalog::Catalog::default()).unwrap();
        seed(&dir).unwrap();
        assert!(snapshot::load(&dir).unwrap().room_slot(FIRST).is_none());
        assert!(catalog::load(&dir).unwrap().entries.is_empty());
        for name in ["wall-v1.json", "follows-v1.json"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
