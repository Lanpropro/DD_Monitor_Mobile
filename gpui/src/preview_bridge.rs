//! Windows preview. Only the explicit --live entry uses public network APIs.
#[path = "preview_bridge/bili.rs"]
mod bili;
#[path = "preview_bridge/live.rs"]
mod live;
#[path = "preview_bridge/mpv.rs"]
mod mpv;
use crate::{
    catalog::{self, Room},
    following::BILI,
    model::{Wall, ROOMS},
    snapshot,
};
use gpui::RenderImage;
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    sync::{Arc, LazyLock, Mutex},
};

pub fn is_live() -> bool {
    static LIVE: LazyLock<bool> =
        LazyLock::new(|| std::env::args_os().nth(1).is_some_and(|a| a == "--live"));
    *LIVE
}

type Photos = HashMap<usize, Arc<RenderImage>>;
static THUMBNAILS: LazyLock<Mutex<Photos>> = LazyLock::new(Default::default);
pub fn photo(token: usize) -> Option<Arc<RenderImage>> {
    THUMBNAILS.lock().unwrap().remove(&token)
}
pub fn frame(id: usize, generation: usize) -> Option<Arc<RenderImage>> {
    PLAYERS.with_borrow(|p| p.take(id, generation))
}
pub fn stop() {
    PLAYERS.set(Default::default());
}

type Event = (usize, usize, String);
thread_local! {
    static PLAYERS: RefCell<live::Players> = RefCell::default();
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

const TRIAL: [(usize, usize); 2] = [(21144080, 55), (23679394, 999)];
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

pub fn seed(dir: &Path, live: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    if !dir.join("follows-v1.json").try_exists()? {
        let mut data = catalog::Catalog::default();
        if live {
            for (id, alias) in TRIAL {
                data.add(
                    Room {
                        platform: BILI.into(),
                        id,
                        alias,
                        name: format!("B 站 · {alias}"),
                        ..Default::default()
                    },
                    0,
                );
            }
        } else {
            for id in FIRST..FIRST + COUNT {
                data.add(sample(id).unwrap(), 0);
            }
        }
        catalog::save(dir, &data)?;
    }
    if !dir.join("wall-v1.json").try_exists()? {
        let mut wall = Wall::default();
        for (slot, (id, _)) in TRIAL.into_iter().enumerate() {
            wall.place_live(
                wall.target(slot).unwrap(),
                if live { id } else { FIRST + slot },
            )
            .expect("empty sample wall");
        }
        if live {
            wall.audio.tracks[0].muted = true;
            wall.audio.tracks[0].volume = 30;
            wall.audio.tracks[1].volume = 30;
        }
        wall.selected = Some(0);
        snapshot::save(dir, &wall.encode()?)?;
    }
    Ok(())
}

pub fn apply(snapshot: &str) -> Result<(), String> {
    let mut data: Value = serde_json::from_str(snapshot).map_err(|err| err.to_string())?;
    if is_live() {
        return EVENTS.with_borrow(|tx| {
            PLAYERS.with_borrow_mut(|players| {
                players.apply(
                    data["outputs"].take(),
                    tx.as_ref().ok_or("preview disconnected")?,
                )
            })
        });
    }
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

fn thumbnail(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Jpeg);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(480);
    limits.max_image_height = Some(270);
    reader.limits(limits);
    let mut image = reader.decode().ok()?.into_rgba8();
    for pixel in image.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(image)])))
}

fn live_request(token: usize, req: &Value) -> Result<Value, &'static str> {
    if let Some(url) = req["url"].as_str() {
        if let Some(photo) = bili::cover(url).and_then(|b| thumbnail(&b)) {
            THUMBNAILS.lock().unwrap().insert(token, photo);
        }
        Ok(Value::Null)
    } else if let Some(ids) = req["rooms"].as_array() {
        bili::batch(
            &ids.iter()
                .filter_map(|id| id.as_u64().map(|v| v as usize))
                .collect::<Vec<_>>(),
        )
    } else if let Some(id) = req["audience"].as_u64() {
        bili::audience(id, req["uid"].as_u64().ok_or("error")?)
    } else if let Some(id) = req["room"].as_u64() {
        bili::room(id as usize).map(|r| json!(r))
    } else {
        Ok(Value::Null)
    }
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
        if is_live() {
            if let Some(tx) = EVENTS.with_borrow(Clone::clone) {
                std::thread::spawn(move || {
                    let data =
                        live_request(token as usize, &req).unwrap_or_else(|e| json!({"error":e}));
                    let _ = tx.try_send((0, token as usize, data.to_string()));
                });
            }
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
        command(r#"{"token":13,"audience":21144080,"uid":42}"#);
        assert_eq!(rx.try_recv().unwrap(), (0, 13, "null".into()));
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
        seed(&dir, false).unwrap();
        assert_eq!(catalog::load(&dir).unwrap().entries.len(), 4);
        assert_eq!(snapshot::load(&dir).unwrap().room_slot(FIRST), Some(0));
        snapshot::save(&dir, &Wall::default().encode().unwrap()).unwrap();
        catalog::save(&dir, &catalog::Catalog::default()).unwrap();
        seed(&dir, false).unwrap();
        assert!(snapshot::load(&dir).unwrap().room_slot(FIRST).is_none());
        assert!(catalog::load(&dir).unwrap().entries.is_empty());
        let live = dir.join("live");
        seed(&live, true).unwrap();
        let mut wall = snapshot::load(&live).unwrap();
        assert_eq!(wall.room_slot(55), Some(0));
        assert_eq!(wall.room_slot(999), Some(1));
        assert!(!wall.audible(0) && !wall.audible(1));
        wall.act(crate::model::Action::Remove);
        snapshot::save(&live, &wall.encode().unwrap()).unwrap();
        seed(&live, true).unwrap();
        assert!(snapshot::load(&live).unwrap().room_slot(55).is_none());
        assert_eq!(catalog::load(&live).unwrap().entries.len(), 2);
        std::fs::remove_file(live.join("wall-v1.json")).unwrap();
        std::fs::remove_file(live.join("follows-v1.json")).unwrap();
        std::fs::remove_dir(live).unwrap();
        for name in ["wall-v1.json", "follows-v1.json"] {
            std::fs::remove_file(dir.join(name)).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
