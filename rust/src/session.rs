//! One session per app process. Flutter sends intents, never frame buffers or credentials.
mod actions;
mod roster;
mod storage;
#[cfg(test)]
mod tests;
mod view;

use crate::{
    audio::AudioAction,
    catalog::{self, Room},
    chat,
    combinations::Combination,
    following::{Following, BILI},
    grid::{GridAction, Snap},
    history::frequent::now,
    model::{Action, Dock, Overlay, Page, Wall},
    preference, snapshot, transfer,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex, time::Instant};

type Result<T> = std::result::Result<T, &'static str>;
const BAD: &str = "操作参数无效，请重试";
static ACTIVE: Mutex<Option<Session>> = Mutex::new(None);

struct Session {
    wall: Wall,
    monitor: crate::monitor::Monitor,
    follows: Following,
    chat: chat::Preferences,
    root: PathBuf,
    active: Option<u64>,
    width: f32,
    height: f32,
    scale: f32,
    visible: bool,
    incoming: Option<transfer::Backup>,
    catalog_changed: bool,
    offline: bool,
}

fn parse<T: DeserializeOwned>(value: &Value) -> Result<T> {
    serde_json::from_value(value.clone()).map_err(|_| BAD)
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key].as_str().ok_or(BAD)
}
fn num(v: &Value, key: &str) -> Result<usize> {
    parse(&v[key])
}
fn check(ok: bool, msg: &'static str) -> Result<()> {
    ok.then_some(()).ok_or(msg)
}

pub(super) fn dispatch(input: &str) -> String {
    let result = (|| {
        let v: Value = serde_json::from_str(input).map_err(|_| BAD)?;
        let op = text(&v, "op")?;
        let mut active = ACTIVE.lock().map_err(|_| "本次会话已中断，请重启")?;
        if op == "open" {
            *active = Some(Session::open(&v)?);
        }
        let session = active.as_mut().ok_or("直播墙尚未就绪")?;
        session.handle(op, &v)
    })();
    result.unwrap_or_else(|e| json!({"error":e})).to_string()
}

impl Session {
    fn sync_orientation(&mut self) {
        // Flutter overlays its dock, so portrait layouts always use the full viewport.
        self.wall
            .sync_portrait_layouts(self.width, self.height, false);
        self.wall.rotate(self.height > self.width, Instant::now());
    }

    fn handle(&mut self, op: &str, v: &Value) -> Result<Value> {
        match op {
            "open" => (),
            "flush" => {
                self.save()?;
                return Ok(json!({}));
            }
            "parse" => {
                return match catalog::room_input(text(v, "input")?)
                    .ok_or("请使用房间号或直播分享链接")?
                {
                    catalog::RoomInput::Number(id) => Ok(json!({"id":id})),
                    catalog::RoomInput::Short(key) => Ok(json!({"short":key})),
                }
            }
            "export" | "previewImport" | "import" => return self.backup(op, v),
            "viewport" => {
                let (w, h, s): (f32, f32, f32) =
                    (parse(&v["w"])?, parse(&v["h"])?, parse(&v["scale"])?);
                check(w > 0. && h > 56. && s > 0., BAD)?;
                self.width = w;
                self.height = h;
                self.scale = s;
                self.visible = parse(&v["visible"])?;
                self.sync_orientation();
            }
            "tick" => {
                let expired = self.wall.expire(Instant::now());
                let f = &mut self.follows;
                if f.watching
                    .sample(&mut f.data, &self.wall, v["foreground"] == true)
                {
                    self.catalog_changed = true;
                } else if !expired {
                    return Ok(json!({}));
                }
            }
            "status" => {
                let id = num(v, "id")?;
                let event = &v["event"];
                if !self
                    .wall
                    .receive(id, num(v, "generation")?, &event.to_string())
                {
                    return Ok(json!({}));
                }
                if event["state"] == "frame" {
                    let f = &mut self.follows;
                    self.catalog_changed |= f.first_frame(id, now());
                }
            }
            "search" => self.follows.query = text(v, "value")?.to_string(),
            "place" | "batch" => self.place(op, v)?,
            "comboApply" | "comboRename" | "comboDelete" | "comboSave" => self.combo(op, v)?,
            "catalog" | "add" | "refreshRooms" | "sort" | "addGroup" | "deleteGroup"
            | "renameGroup" | "move" | "unfollow" | "reorder" | "freeze" | "note" | "special"
            | "pin" | "rule" | "settings" | "clearHistory" | "pauseHistory" => {
                self.roster(op, v)?
            }
            _ => self.action(op, v)?,
        }
        if op == "pause" || op == "comboApply" {
            for (i, p) in self
                .wall
                .slots
                .iter()
                .take(self.wall.capacity())
                .enumerate()
            {
                if op == "pause" && self.wall.selected != Some(i) {
                    continue;
                }
                if let Some(id) = p.filter(|p| !p.paused).and_then(|p| p.live) {
                    self.follows.watching.select(&self.follows.data, id);
                }
            }
        }
        self.wall.sync_secondary();
        self.follows.retain_wall(&self.wall);
        let include = self.catalog_changed || op == "open";
        let mut view = self.view(include);
        if include || op == "search" {
            self.filters(&mut view);
        }
        if !self.monitor.notices.is_empty() {
            view["notices"] = json!(std::mem::take(&mut self.monitor.notices)
                .into_iter()
                .filter_map(|(id, on)| self.follows.lookup(id).map(|r| format!(
                    "{} {}",
                    r.name,
                    if on { "开播了" } else { "已下播" }
                )))
                .collect::<Vec<_>>());
        }
        self.catalog_changed = false;
        Ok(view)
    }
}
