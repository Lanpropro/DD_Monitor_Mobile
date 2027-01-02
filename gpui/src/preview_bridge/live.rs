//! One client per room and generation. Geometry and mixer changes only
//! replace the desired output, never the decoder. No pixel queue.
use super::{bili, mpv::Player, Event};
use async_channel::Sender;
use gpui::RenderImage;
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Output {
    id: usize,
    generation: usize,
    qn: usize,
    paused: bool,
    page_pause: bool,
    pub audio_only: bool,
    pub audible: bool,
    pub volume: u8,
    pub channel: crate::audio::Channel,
    w: i32,
    h: i32,
}
impl Output {
    pub fn paused(self) -> bool {
        self.paused || self.page_pause
    }
    fn same_session(self, other: Self) -> bool {
        (self.id, self.generation, self.qn) == (other.id, other.generation, other.qn)
    }

    // Preserve display aspect. Bound the CPU upload size for this preview,
    // including portrait rooms, independently of the requested stream quality.
    fn size(self, (w, h): (u32, u32)) -> Option<(u32, u32)> {
        if self.w <= 0 || self.h <= 0 || w == 0 || h == 0 {
            return None;
        }
        let edge = if self.w.max(self.h) > 1100 { 960 } else { 512 };
        let scale = edge.min(w.max(h)) as f32 / w.max(h) as f32;
        Some((
            ((w as f32 * scale).round() as u32).max(1),
            ((h as f32 * scale).round() as u32).max(1),
        ))
    }
}

#[derive(Default)]
struct Shared {
    wanted: Option<Output>,
    latest: Option<Arc<RenderImage>>,
}
struct Session(Arc<Mutex<Shared>>);
impl Drop for Session {
    fn drop(&mut self) {
        self.0.lock().unwrap().wanted = None;
    }
}
#[derive(Default)]
pub(super) struct Players(HashMap<usize, Session>);

impl Players {
    pub fn apply(&mut self, values: serde_json::Value, tx: &Sender<Event>) -> Result<(), String> {
        let outputs: Vec<Output> = serde_json::from_value(values).map_err(|e| e.to_string())?;
        self.0.retain(|id, s| {
            let mut state = s.0.lock().unwrap();
            let Some(next) = outputs
                .iter()
                .find(|o| o.id == *id && state.wanted.is_some_and(|old| old.same_session(**o)))
            else {
                return false;
            };
            state.wanted = Some(*next);
            true
        });
        for o in outputs {
            self.0.entry(o.id).or_insert_with(|| {
                let shared = Arc::new(Mutex::new(Shared {
                    wanted: Some(o),
                    latest: None,
                }));
                let worker = Worker {
                    initial: o,
                    shared: shared.clone(),
                    tx: tx.clone(),
                };
                std::thread::spawn(move || worker.run());
                Session(shared)
            });
        }
        Ok(())
    }

    pub fn take(&self, id: usize, generation: usize) -> Option<Arc<RenderImage>> {
        let mut data = self.0.get(&id)?.0.lock().unwrap();
        if data.wanted?.generation != generation {
            return None;
        }
        data.latest.take()
    }
}

struct Worker {
    initial: Output,
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Event>,
}
impl Worker {
    fn wanted(&self) -> Option<Output> {
        self.shared.lock().unwrap().wanted
    }
    fn send(&self, text: String) {
        if self.wanted().is_some() {
            let _ = self
                .tx
                .try_send((self.initial.id, self.initial.generation, text));
        }
    }
    fn status(&self, state: &str) {
        self.send(json!({"state":state}).to_string())
    }

    fn run(&self) {
        let mut retries = 0;
        // Release the source on pause. Reconnect at the live edge on resume.
        'session: while let Some(desired) = self.wanted() {
            if desired.paused() {
                std::thread::sleep(Duration::from_millis(60));
                continue;
            }
            let result = bili::resolve(self.initial.id, self.initial.qn);
            let mut error = match result {
                Ok(source) => {
                    self.status("loading");
                    let mut failure = "unavailable";
                    for url in source.urls.iter().take(3) {
                        if self.wanted().is_none() {
                            return;
                        }
                        match self.play(url, &source) {
                            Ok(()) => return,
                            Err("paused") => continue 'session,
                            Err("decoder") => {
                                failure = "decoder";
                                break;
                            }
                            Err(e) => failure = e,
                        }
                    }
                    failure
                }
                Err(e) => e,
            };
            let delay = match error {
                "waiting" => 60,
                "error" if retries < 2 => {
                    retries += 1;
                    error = "retry";
                    retries * 2
                }
                _ => {
                    self.status(error);
                    return;
                }
            };
            self.status(error);
            for _ in 0..delay * 4 {
                if self.wanted().is_none() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }

    fn play(&self, url: &str, source: &bili::Source) -> Result<(), &'static str> {
        let player = Player::open(url)?;
        let mut applied = None;
        let mut dimensions = (0, 0);
        let mut reported_size = None;
        let mut last_size = None;
        let mut last = Instant::now();
        while let Some(o) = self.wanted() {
            if o.paused() {
                player.controls(applied.as_ref(), &o)?;
                return Err("paused");
            }
            if applied != Some(o) {
                player.controls(applied.as_ref(), &o)?;
                applied = Some(o);
            }
            let changed = player.poll(if o.audio_only { 0.04 } else { 0.01 })?;
            if o.audio_only {
                if changed {
                    player.skip()
                }
                last = Instant::now();
                continue;
            }
            if last.elapsed() > Duration::from_secs(15) {
                return Err("error");
            }
            if !changed {
                continue;
            }
            if last_size.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(1))
                || dimensions == (0, 0)
            {
                last_size = Some(Instant::now());
                dimensions = player.size();
            }
            if dimensions == (0, 0) {
                continue;
            }
            last = Instant::now();
            let Some((w, h)) = o.size(dimensions) else {
                player.skip();
                continue;
            };
            if self.shared.lock().unwrap().latest.is_some() {
                player.skip();
                continue;
            }
            let image = player.draw(w, h)?;
            let frame = Arc::new(RenderImage::new(vec![image::Frame::new(image)]));
            self.shared.lock().unwrap().latest = Some(frame);
            self.send("pixels".into());
            if reported_size != Some(dimensions) {
                reported_size = Some(dimensions);
                self.send(
                    json!({"state":"frame","current":source.current,"qualities":source.qualities,
                        "aspect": dimensions.0 as f32 / dimensions.1 as f32})
                    .to_string(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_frames_and_removed_sessions_do_not_reach_the_wall() {
        let mut wall = crate::model::Wall::default();
        wall.place_live(wall.target(0).unwrap(), 55).unwrap();
        let o: Output =
            serde_json::from_value(wall.outputs(800., 600., 1., true)[0].clone()).unwrap();
        let pending = Arc::new(Mutex::new(Shared {
            wanted: Some(o),
            latest: Some(Arc::new(RenderImage::new(vec![image::Frame::new(
                image::RgbaImage::new(4, 4),
            )]))),
        }));
        let mut players = Players::default();
        players.0.insert(o.id, Session(pending.clone()));
        assert!(players.take(o.id, o.generation + 1).is_none());
        assert!(players.take(o.id, o.generation).is_some());
        let (tx, _) = async_channel::unbounded();
        players.apply(json!([]), &tx).unwrap();
        assert!(pending.lock().unwrap().wanted.is_none());
    }

    #[test]
    fn geometry_and_volume_do_not_restart_a_session() {
        let mut wall = crate::model::Wall::default();
        wall.place_live(wall.target(0).unwrap(), 55).unwrap();
        let output = |wall: &crate::model::Wall| {
            serde_json::from_value::<Output>(wall.outputs(1280., 800., 1., true)[0].clone())
                .unwrap()
        };
        let a = output(&wall);
        wall.act(crate::model::Action::Fullscreen);
        wall.act(crate::model::Action::Sound);
        wall.act(crate::model::Action::Pause);
        let b = output(&wall);
        assert!(b.paused() && a.same_session(b) && a.audible != b.audible);
        assert_eq!(a.size((1920, 1080)), Some((512, 288)));
        assert_eq!(b.size((1080, 1920)), Some((540, 960)));
        assert_eq!(b.size((0, 0)), None);
        wall.page = crate::model::Page::Follows;
        wall.audio.page = crate::audio::PageMode::AudioOnly;
        let hidden = output(&wall);
        assert!(hidden.audio_only && hidden.size((1280, 720)).is_none());
        wall.page = crate::model::Page::Wall;
        wall.act(crate::model::Action::Refresh);
        assert!(!a.same_session(output(&wall)));
    }
}
