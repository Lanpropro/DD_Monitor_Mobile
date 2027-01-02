use crate::{
    audio::PageMode,
    gestures::{Command, Trigger},
    layout::cells,
    model::{Page, Wall},
    policy::Secondary,
};
use serde_json::{json, Value};

#[derive(Clone, Default, Debug)]
pub struct Status {
    pub state: String,
    pub current: usize,
    pub aspect: f32,
    pub choices: Vec<(usize, String)>,
}
impl Status {
    pub fn can_lower(&self) -> bool {
        self.state == "frame" && self.current > 150 && self.choices.iter().any(|(id, _)| *id == 150)
    }
    pub fn label(&self) -> &str {
        self.choices
            .iter()
            .find(|q| q.0 == self.current)
            .map_or("画质", |q| q.1.as_str())
    }
    // Leave automatic retry and network recovery to the Android session.
    pub fn manual_retry(&self) -> bool {
        matches!(
            self.state.as_str(),
            "error" | "decoder" | "denied" | "unavailable"
        )
    }
    pub fn compact_controls(&self, width: f32, height: f32) -> bool {
        // Two 48 dp rows, plus a readable centre and space for the wait action.
        width < 280. || height < if self.state == "waiting" { 190. } else { 146. }
    }

    pub fn quality_note(&self, requested: usize) -> String {
        if self.current == 0 || self.choices.is_empty() {
            return match self.state.as_str() {
                "waiting" => "开播后可选择画质",
                "offline" => "联网后可选择画质",
                "error" | "decoder" | "denied" | "unavailable" => "刷新画面后再查看可用画质",
                _ => "正在获取可用画质",
            }
            .to_owned();
        }
        if requested == self.current {
            return format!("当前播放 · {}", self.label());
        }
        let target = self
            .choices
            .iter()
            .find(|(v, _)| *v == requested)
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| {
                crate::monitor::Play {
                    quality: Some(requested),
                    ..Default::default()
                }
                .value(crate::monitor::Field::Quality, false)
            });
        format!("请求 {target}  ·  实际 {}", self.label())
    }

    // Only one centred message fits in a tile. Recovery waits for explicit play.
    pub fn tile_hint(&self, paused: bool) -> &str {
        if paused {
            ""
        } else {
            self.hint()
        }
    }
    pub fn hint(&self) -> &str {
        match self.state.as_str() {
            "frame" => "",
            "waiting" => "尚未开播 · 等待中",
            "loading" => "视频加载中",
            "offline" => "网络已断开 · 联网后继续",
            "retry" => "连接中断 · 正在重连",
            "denied" => "平台暂时限制访问",
            "unavailable" => "暂无可用的直播源",
            "decoder" => "解码失败，试试降低画质或减少路数",
            "error" => "连接失败",
            _ => "正在获取直播源",
        }
    }
}

impl Wall {
    pub fn video_zoom(&self, p: crate::model::Preview) -> f32 {
        if self.fullscreen || self.bindings.get(false, Trigger::Pinch) == Command::Zoom {
            p.zoom
        } else {
            1.
        }
    }

    pub fn receive(&mut self, id: usize, generation: usize, data: &str) -> bool {
        let Some(p) = self.slots.iter().take(self.capacity()).flatten().find(|p| {
            p.live == Some(id) && p.refreshes == generation && p.temporary != Secondary::Stop
        }) else {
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
            aspect: event["aspect"]
                .as_f64()
                .filter(|a| a.is_finite() && *a > 0.)
                .unwrap_or_default() as f32,
            current: event["current"].as_u64().unwrap_or(0) as usize,
            choices,
        };
        true
    }

    // The operating system may keep one explicitly selected, visible stream.
    // This never changes the wall selection or any user's pause/mix preferences.
    pub fn picture_target(&self) -> Option<usize> {
        if !self.profile.prefs.auto_picture || self.page != Page::Wall || self.overlay.is_some() {
            return None;
        }
        let slot = self.selected.filter(|i| *i < self.capacity())?;
        let p = self.slots[slot]?;
        let id = p.live?;
        (!p.paused && self.status[p.room].state == "frame").then_some(id)
    }

    pub fn outputs(&self, w: f32, h: f32, scale: f32, visible: bool) -> Vec<Value> {
        self.outputs_in(w, self.content_height(h, visible), scale, visible)
    }

    pub(crate) fn outputs_in(&self, w: f32, height: f32, scale: f32, visible: bool) -> Vec<Value> {
        let rects = self.layouts.cells_in(self.preset, w, height);
        // The drawer overlays the live wall. Only a full page switch invokes the page policy.
        let away = self.page != Page::Wall && !self.drawer_open();
        let px = |v: f32| (scale * v).round() as i32;
        self.slots
            .iter()
            .zip(rects)
            .enumerate()
            .filter_map(|(i, (p, rect))| {
                let p = p.as_ref()?;
                let id = p.live?;
                if p.temporary == Secondary::Stop {
                    return None;
                }
                let hidden = self.fullscreen && self.selected != Some(i);
                let show = !away && !hidden;
                let pause = (away && self.audio.page == PageMode::Pause)
                    || (hidden && self.policy.secondary == Secondary::Pause);
                let request = if p.temporary == Secondary::Lower { 150 } else { p.quality };
                let r = if self.fullscreen { cells(0)[0] } else { rect };
                let track = self.audio.tracks[i];
                Some(json!({
                    "id":id, "room":id, "slot":i+1, "chatRoom":crate::placement::canonical(id), "comments":p.comments, "generation":p.refreshes, "qn":request,
                    "paused":p.paused, "pagePause":pause,
                    "audioOnly":away && self.audio.page == PageMode::AudioOnly,
                    "audible":self.audible(i), "volume":track.volume, "channel":track.channel,
                    "chatInset":if p.comments && self.selected==Some(i) && visible {px(52.+self.tile_top_inset(r.y==0.,visible))}else{0},
                    "zoom":self.video_zoom(*p), "fit":p.fit,
                    "x":px(r.x*w+3.), "y":px(r.y*height+3.),
                    "w":if show {px(r.w*w-6.)} else {0}, "h":if show {px(r.h*height-6.)} else {0},
                }))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action::*;
    #[test]
    fn aspect_grid_keeps_spanning_video_at_sixteen_by_nine() {
        let mut wall = Wall::default();
        wall.act(Trial(2));
        wall.act(SnapLayout(crate::grid::Snap::Aspect));
        assert!(wall.place_on_grid(1, [1, 0, 2, 2]));
        for (w, h) in [(1280., 800.), (800., 1280.)] {
            for visible in [true, false] {
                let outputs = wall.outputs(w, h, 1., visible);
                assert_eq!(outputs.len(), 2);
                for o in outputs {
                    let width = o["w"].as_i64().unwrap();
                    let height = o["h"].as_i64().unwrap();
                    assert!((width * 9 - height * 16).abs() <= 13);
                }
            }
        }
    }

    #[test]
    fn small_tiles_retain_waiting_room_controls_in_the_compact_menu() {
        let mut s = Status::default();
        assert!(s.compact_controls(260., 290.));
        assert!(s.compact_controls(500., 110.));
        assert!(!s.compact_controls(320., 154.));
        s.state = "waiting".into();
        assert!(s.compact_controls(320., 154.));
        assert!(!s.compact_controls(390., 192.));
    }

    #[test]
    fn retry_and_quality_feedback_are_specific_to_this_stream() {
        let mut s = Status::default();
        for state in [
            "checking", "loading", "retry", "offline", "waiting", "frame",
        ] {
            s.state = state.into();
            assert!(!s.manual_retry());
        }
        for state in ["error", "decoder", "denied", "unavailable"] {
            s.state = state.into();
            assert!(s.manual_retry());
            assert!(!s.hint().contains("登录"));
            assert!(s.tile_hint(true).is_empty());
        }
        s.state = "waiting".into();
        assert!(s.quality_note(250).contains("开播"));
        let mut wall = Wall::default();
        wall.act(Trial(2));
        let first = wall.slots[0].unwrap();
        assert!(wall.receive(
            999,
            first.refreshes,
            r#"{"state":"frame","aspect":1.75,"current":150,"qualities":{"150":"高清","400":"蓝光"}}"#
        ));
        let actual = &wall.status[first.room];
        assert_eq!(actual.aspect, 1.75);
        assert_eq!(actual.label(), "高清");
        assert_eq!(actual.quality_note(250), "请求 超清  ·  实际 高清");
        assert_eq!(actual.quality_note(150), "当前播放 · 高清");
        assert_eq!(actual.choices.len(), 2);
        let untouched = wall.outputs(800., 500., 1., true)[1].clone();
        wall.act(Refresh);
        assert!(!wall.receive(999, first.refreshes, r#"{"state":"error"}"#));
        assert_eq!(wall.outputs(800., 500., 1., true)[1], untouched);
        assert_eq!(wall.status[first.room].current, 0);
        assert_eq!(wall.status[first.room].aspect, 0.);
    }
    #[test]
    fn a_manual_pause_does_not_overlap_a_pending_reconnect() {
        let mut status = Status {
            state: "retry".into(),
            ..Default::default()
        };
        assert_eq!(status.tile_hint(true), "");
        assert!(!status.tile_hint(false).is_empty());
        status.state = "frame".into();
        assert!(status.tile_hint(false).is_empty());
    }

    #[test]
    fn system_picture_requires_opt_in_and_follows_exactly_one_visible_ready_selection() {
        let mut w = Wall::default();
        w.act(Trial(2));
        for (id, slot) in [(999, 0), (55, 1)] {
            let p = w.slots[slot].unwrap();
            assert!(w.receive(id, p.refreshes, r#"{"state":"frame"}"#));
        }
        assert_eq!(w.picture_target(), None);
        w.act(Profile(crate::profile::Edit::AutoPicture));
        assert_eq!(w.picture_target(), Some(999));
        w.act(Select(1));
        assert_eq!(w.picture_target(), Some(55));
        w.swap(1, 0);
        assert_eq!(w.picture_target(), Some(55));
        w.act(Fullscreen);
        assert_eq!(w.picture_target(), Some(55));
        w.act(Pause);
        assert_eq!(w.picture_target(), None);
        w.act(Pause);
        w.act(Fullscreen);
        w.act(QualityMenu);
        assert_eq!(w.picture_target(), None);
        w.act(Dismiss);
        w.act(Page(crate::model::Page::Mine));
        assert_eq!(w.picture_target(), None);
        w.act(Page(crate::model::Page::Wall));
        let p = w.slots[0].unwrap();
        assert!(w.receive(55, p.refreshes, r#"{"state":"waiting"}"#));
        assert_eq!(w.picture_target(), None);
        w.act(Remove);
        assert_eq!(w.picture_target(), None);
    }

    #[test]
    fn chat_follows_room_across_slots_without_starting_a_new_player() {
        let mut w = Wall::default();
        w.act(Trial(3));
        w.act(Comments);
        let before = w.outputs(1280., 800., 2., true);
        assert_eq!(before[0]["chatRoom"], 545068);
        assert_eq!(before[0]["comments"], true);
        assert_eq!(before[1]["comments"], false);
        assert_eq!(before[0]["chatInset"], 104);
        w.swap(0, 1);
        let after = w.outputs(1280., 800., 2., false);
        assert_eq!(after[0]["chatRoom"], 21144080);
        assert_eq!(after[1]["generation"], before[0]["generation"]);
        assert_eq!(after[1]["comments"], true);
        assert_eq!(after[1]["chatInset"], 0);
    }

    #[test]
    fn only_confirmed_end_displays_waiting() {
        let mut w = Wall::default();
        w.act(Trial(2));
        let p = w.slots[0].unwrap();
        let outputs = w.outputs(1280., 800., 2., true);
        for state in [
            "offline",
            "retry",
            "denied",
            "decoder",
            "unavailable",
            "error",
            "waiting",
        ] {
            assert!(w.receive(
                p.live.unwrap(),
                p.refreshes,
                &json!({"state":state}).to_string()
            ));
            let hint = w.status[p.room].hint();
            assert_eq!(hint.contains("尚未开播"), state == "waiting");
            assert!(!hint.contains("正在获取"));
            assert_eq!(outputs, w.outputs(1280., 800., 2., true));
        }
    }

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
        let d = w.layouts.divider(2, 500., 300., 1000., 600.).unwrap();
        w.layouts.move_divider(2, d, 0.6, 0.5);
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
    fn multi_tile_crop_only_applies_when_bound() {
        use crate::gestures::GestureAction;
        let mut w = Wall::default();
        w.act(Trial(2));
        w.slots[0].as_mut().unwrap().zoom = 1.5;
        assert_eq!(w.outputs(1280., 800., 2., true)[0]["zoom"], 1.);
        w.act(Fullscreen);
        assert_eq!(w.outputs(1280., 800., 2., true)[0]["zoom"], 1.5);
        w.act(Back);
        for action in [
            GestureAction::Open,
            GestureAction::Pick(Trigger::Pinch),
            GestureAction::Propose(Command::Zoom),
            GestureAction::Confirm,
        ] {
            w.bindings.act(action, false);
        }
        assert_eq!(w.outputs(1280., 800., 2., true)[0]["zoom"], 1.5);
        assert_eq!(w.outputs(1280., 800., 2., true)[1]["zoom"], 1.);
    }
    #[test]
    fn page_policy_suppresses_video_or_pauses_without_changing_user_intent() {
        use crate::audio::AudioAction;
        let mut w = Wall::default();
        w.act(Trial(2));
        w.act(Pause);
        w.act(Audio(AudioAction::Volume(0, 20)));
        w.act(Audio(AudioAction::Channel(0)));
        let before = w.outputs(1280., 800., 2., true);
        assert_eq!(before[0]["volume"], 20);
        assert_eq!(before[0]["channel"], "left");
        for (only, pause) in [(false, false), (true, false), (false, true)] {
            w.act(Page(super::Page::Mine));
            let away = w.outputs(1280., 800., 2., true);
            for (i, item) in away.iter().enumerate() {
                assert_eq!(item["audioOnly"], only);
                assert_eq!(item["pagePause"], pause);
                assert_eq!(item["paused"], i == 0);
                assert_eq!(item["w"], 0);
                assert_eq!(item["generation"], before[i]["generation"]);
            }
            w.act(Page(super::Page::Wall));
            assert_eq!(before, w.outputs(1280., 800., 2., true));
            w.act(Audio(AudioAction::NextPage));
        }
    }
    #[test]
    fn parked_stream_rejects_callbacks_until_a_fresh_generation() {
        let mut w = Wall::default();
        w.act(Trial(2));
        use crate::grid::GridAction as G;
        for a in [G::Open, G::Pair(0), G::Save] {
            w.layouts.edit(2, a);
        }
        let t = std::time::Instant::now();
        let late = r#"{"state":"frame"}"#;
        w.rotate(true, t);
        assert_eq!(w.outputs(800., 1280., 2., true).len(), 1);
        assert!(!w.receive(55, 2, late));
        w.rotate(false, t);
        assert!(!w.receive(55, 2, late));
        assert!(w.receive(55, 3, late));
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
