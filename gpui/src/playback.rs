use crate::{
    layout::cells,
    model::{Page, Wall},
};
use serde_json::{json, Value};

#[derive(Default, Debug)]
pub struct Status {
    pub state: String,
    pub current: usize,
    pub choices: Vec<(usize, String)>,
}
impl Status {
    pub fn label(&self) -> &str {
        self.choices
            .iter()
            .find(|q| q.0 == self.current)
            .map_or("画质", |q| q.1.as_str())
    }
    pub fn hint(&self) -> &str {
        match self.state.as_str() {
            "frame" => "",
            "waiting" => "尚未开播 · 等待中",
            "loading" => "视频加载中",
            "error" => "连接失败 · 点刷新重试",
            _ => "正在获取直播源",
        }
    }
}

impl Wall {
    pub fn receive(&mut self, id: usize, generation: usize, data: &str) -> bool {
        let Some(p) = self
            .slots
            .iter()
            .flatten()
            .find(|p| p.live == Some(id) && p.refreshes == generation)
        else {
            return false;
        };
        let Ok(event) = serde_json::from_str::<Value>(data) else {
            return false;
        };
        let Some(state) = event["state"].as_str() else {
            return false;
        };
        let mut choices = Vec::new();
        if let Some(map) = event["qualities"].as_object() {
            for (key, value) in map {
                if let (Ok(n), Some(label)) = (key.parse::<usize>(), value.as_str()) {
                    choices.push((n, label.to_owned()));
                }
            }
        }
        choices.sort_by_key(|v| std::cmp::Reverse(v.0));
        self.status[p.room] = Status {
            state: state.into(),
            current: event["current"].as_u64().unwrap_or(0) as usize,
            choices,
        };
        true
    }

    pub fn outputs(&self, w: f32, h: f32, scale: f32, visible: bool) -> Vec<Value> {
        let rects = self.rectangles(self.preset);
        let height = self.content_height(h, visible);
        self.slots.iter().enumerate().filter_map(|(i,p)|{
            let p=p.as_ref()?;
            let id=p.live?;
            let show=(self.page==Page::Wall||self.drawer_open()) && (!self.fullscreen||self.selected==Some(i));
            let r=if self.fullscreen{cells(0)[0]}else{rects[i]};
            let px=|v:f32| (scale*v).round() as i32;
            Some(json!({"id":id,"room":id,"generation":p.refreshes,"qn":p.quality,"paused":p.paused,"audible":p.audible,
                "x":px(r.x*w+3.),"y":px(r.y*height+3.),"w":if show{px(r.w*w-6.)}else{0},"h":if show{px(r.h*height-6.)}else{0}}))
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action::*;
    #[test]
    fn back_closes_overlays_and_fullscreen_without_dropping_playback() {
        let mut w = Wall::default();
        w.act(Trial(2));
        let before = w.outputs(1280., 800., 2., true);
        w.act(Fullscreen);
        w.act(QualityMenu);
        w.act(Back);
        assert!(w.fullscreen && w.overlay.is_none());
        w.act(Back);
        assert!(!w.fullscreen);
        assert_eq!(before, w.outputs(1280., 800., 2., true));
        w.act(Refresh);
        assert_ne!(before[0], w.outputs(1280., 800., 2., true)[0]);
        assert_eq!(before[1], w.outputs(1280., 800., 2., true)[1]);
    }
    #[test]
    fn divider_preserves_sessions_and_shrink_requires_confirmation() {
        let mut w = Wall::default();
        w.act(Trial(2));
        let slots = w.slots;
        w.split = 0.6;
        let out = w.outputs(1000., 600., 2., true);
        assert_eq!(out[0]["w"], 1188);
        assert_eq!(out[1]["x"], 1206);
        w.act(Layout(0));
        assert_eq!(w.slots, slots);
        w.act(Dismiss);
        assert_eq!(w.preset, 2);
        w.act(Layout(0));
        w.act(Layout(0));
        assert!(w.slots[1].is_none());
    }
    #[test]
    fn two_streams_reject_stale_events_and_follow_rooms() {
        let mut w = Wall::default();
        assert!(w.outputs(1280., 800., 2., true).is_empty());
        w.act(Trial(2));
        let before = w.outputs(1280., 800., 2., true);
        let generation = before[0]["generation"].as_u64().unwrap() as usize;
        assert_eq!(before[0]["w"], 1268);
        assert_eq!(before[1]["x"], 1286);
        let reply = r#"{"state":"frame","current":250,"qualities":{"250":"超清","400":"蓝光"}}"#;
        assert!(w.receive(999, generation, reply));
        assert_eq!(w.status[0].label(), "超清");
        assert_eq!(w.status[0].choices[0].0, 400);
        w.act(Pause);
        w.act(Quality(400));
        assert!(!w.receive(999, generation, reply));
        assert_eq!(before[1], w.outputs(1280., 800., 2., true)[1]);
        w.swap(0, 1);
        let after = w.outputs(1280., 800., 2., true);
        assert_eq!(after[1]["id"], 999);
        assert_eq!(after[1]["paused"], true);
        assert_eq!(after[1]["audible"], true);
        assert_eq!(after[1]["qn"], 400);
        w.act(Fullscreen);
        assert_eq!(w.outputs(1280., 800., 2., true)[0]["w"], 0);
        assert_eq!(w.outputs(1280., 800., 2., true)[1]["w"], 2548);
        w.act(Remove);
        assert_eq!(w.outputs(1280., 800., 2., true).len(), 1);
        assert!(!w.receive(999, generation + 1, reply));
        w.act(Trial(1));
        assert!(!w.receive(999, generation, reply));
        assert_eq!(w.outputs(1280., 800., 2., true).len(), 1);
    }
}
