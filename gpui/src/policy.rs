use crate::model::Wall;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    Quality,
    #[default]
    Balanced,
    Smooth,
    Data,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Secondary {
    #[default]
    Keep,
    Lower,
    Pause,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Policy {
    pub mode: Mode,
    pub secondary: Secondary,
    pub limit: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            mode: Mode::Balanced,
            secondary: Secondary::Keep,
            limit: 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Mode,
    Secondary,
    Limit,
}

impl Policy {
    pub fn valid(self) -> bool {
        (2..=9).contains(&self.limit)
    }
    pub fn change(&mut self, edit: Edit) {
        match edit {
            Edit::Mode => {
                self.mode = match self.mode {
                    Mode::Balanced => Mode::Smooth,
                    Mode::Smooth => Mode::Data,
                    Mode::Data => Mode::Quality,
                    Mode::Quality => Mode::Custom,
                    Mode::Custom => Mode::Balanced,
                }
            }
            Edit::Secondary => {
                self.secondary = match self.secondary {
                    Secondary::Keep => Secondary::Lower,
                    Secondary::Lower => Secondary::Pause,
                    Secondary::Pause => Secondary::Stop,
                    Secondary::Stop => Secondary::Keep,
                }
            }
            Edit::Limit => self.limit = if self.limit == 9 { 2 } else { self.limit + 1 },
        }
    }
    pub fn mode_label(self) -> &'static str {
        match self.mode {
            Mode::Quality => "画质优先",
            Mode::Balanced => "均衡",
            Mode::Smooth => "流畅优先",
            Mode::Data => "节省流量",
            Mode::Custom => "自定义",
        }
    }
    pub fn summary(self) -> &'static str {
        match self.mode {
            Mode::Quality => "新画面优先请求蓝光",
            Mode::Balanced => "优先超清，四路起小画面请求高清",
            Mode::Smooth => "单路超清，多路新增画面请求高清",
            Mode::Data => "新画面统一请求高清",
            Mode::Custom => "达到设定路数后，新增小画面请求高清，其余请求超清",
        }
    }
    pub fn secondary_label(self) -> &'static str {
        match self.secondary {
            Secondary::Keep => "保持播放",
            Secondary::Lower => "临时请求高清",
            Secondary::Pause => "临时暂停",
            Secondary::Stop => "释放后重连",
        }
    }

    // Only for new rooms without an explicit room/global/combination quality.
    // Never renegotiate other sessions when a tile moves or a neighbour opens.
    pub fn quality(self, count: usize, area: f32) -> usize {
        let small = area <= 0.25 + f32::EPSILON;
        match self.mode {
            Mode::Quality => 400,
            Mode::Balanced if count >= 4 && small => 150,
            Mode::Smooth if count >= 2 => 150,
            Mode::Data => 150,
            Mode::Custom if count >= self.limit && small => 150,
            _ => 250,
        }
    }
}

impl Wall {
    pub fn use_device_quality(&mut self) {
        let Some(i) = self.selected else { return };
        let rects = self.rectangles(self.preset);
        let Some(r) = rects.get(i) else { return };
        let count = self.slots[..rects.len()]
            .iter()
            .flatten()
            .filter(|p| p.live.is_some())
            .count();
        let Some(p) = self.slots[i].as_mut().filter(|p| p.live.is_some()) else {
            return;
        };
        let qn = self.policy.quality(count, r.w * r.h);
        if p.quality != qn {
            self.generation += 1;
            p.refreshes = self.generation;
            p.quality = qn;
            self.status[p.room] = Default::default();
        }
        p.automatic = true;
        self.overlay = None;
    }

    // A generation belongs to one request, not to the position on the wall.
    // Never store these temporary fullscreen changes as a room preference.
    pub fn sync_secondary(&mut self) {
        let capacity = self.capacity();
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Some(p) = slot.as_mut().filter(|p| p.live.is_some()) else {
                continue;
            };
            let hidden = self.fullscreen && self.selected != Some(i) && i < capacity;
            let state = match self.policy.secondary {
                Secondary::Stop if hidden => Secondary::Stop,
                Secondary::Lower
                    if hidden
                        && p.automatic
                        && p.quality > 150
                        && !p.paused
                        && (p.temporary == Secondary::Lower || self.status[p.room].can_lower()) =>
                {
                    Secondary::Lower
                }
                _ => Secondary::Keep,
            };
            if p.temporary == state {
                continue;
            }
            p.temporary = state;
            self.generation += 1;
            p.refreshes = self.generation;
            self.status[p.room] = Default::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action::*;

    #[test]
    fn device_modes_respect_size_and_threshold() {
        let mut p = super::Policy::default();
        assert_eq!(p.quality(3, 0.2), 250);
        assert_eq!(p.quality(4, 0.25), 150);
        assert_eq!(p.quality(4, 0.6), 250);
        p.change(Edit::Mode);
        assert_eq!((p.quality(1, 1.), p.quality(2, 0.5)), (250, 150));
        p.change(Edit::Mode);
        assert_eq!(p.quality(1, 1.), 150);
        p.change(Edit::Mode);
        assert_eq!(p.quality(7, 0.1), 400);
        p.change(Edit::Mode);
        p.change(Edit::Limit);
        assert_eq!((p.quality(4, 0.2), p.quality(5, 0.2)), (250, 150));
        for _ in 0..12 {
            p.change(Edit::Limit);
            assert!(p.valid());
        }
    }

    #[test]
    fn fullscreen_changes_only_hidden_outputs_and_ignores_stale_events() {
        for mode in [
            Secondary::Keep,
            Secondary::Pause,
            Secondary::Stop,
            Secondary::Lower,
        ] {
            let mut w = Wall::default();
            w.policy.secondary = mode;
            w.act(Trial(2));
            assert!(w.receive(
                55,
                2,
                r#"{"state":"frame","current":250,"qualities":{"150":"高清","250":"超清"}}"#
            ));
            let before = w.outputs(1280., 800., 2., true);
            let saved = w.encode().unwrap();
            w.act(Fullscreen);
            w.sync_secondary();
            let generation = w.generation;
            w.sync_secondary();
            assert_eq!(w.generation, generation);
            let during = w.outputs(1280., 800., 2., true);
            assert_eq!(during[0]["generation"], before[0]["generation"]);
            assert_eq!(w.encode().unwrap(), saved);
            if mode == Secondary::Stop {
                assert_eq!(during.len(), 1);
            } else {
                assert_eq!(during[1]["pagePause"], mode == Secondary::Pause);
                assert_eq!(
                    during[1]["qn"],
                    if mode == Secondary::Lower { 150 } else { 250 }
                );
                assert_eq!(during[1]["audible"], false);
            }
            w.act(Back);
            w.sync_secondary();
            let after = w.outputs(1280., 800., 2., true);
            assert_eq!(after[0], before[0]);
            assert_eq!(after[1]["qn"], 250);
            assert_eq!(after[1]["volume"], before[1]["volume"]);
            if matches!(mode, Secondary::Stop | Secondary::Lower) {
                assert!(!w.receive(55, 2, r#"{"state":"frame"}"#));
                assert!(!w.receive(55, generation, r#"{"state":"frame"}"#));
            } else {
                assert_eq!(after, before);
            }
        }
    }

    #[test]
    fn no_switch_when_room_lacks_a_lower_option_or_is_already_low() {
        let mut w = Wall::default();
        w.act(Trial(2));
        w.policy.secondary = Secondary::Lower;
        w.act(Fullscreen);
        for event in [
            r#"{"state":"waiting"}"#,
            r#"{"state":"frame","current":250,"qualities":{"250":"超清","400":"蓝光"}}"#,
            r#"{"state":"frame","current":150,"qualities":{"150":"高清","250":"超清"}}"#,
        ] {
            assert!(w.receive(55, 2, event));
            w.sync_secondary();
            assert_eq!(w.generation, 2);
        }
    }

    #[test]
    fn resume_auto_renegotiates_only_a_changed_quality_and_keeps_pause() {
        let mut w = Wall::default();
        w.act(Trial(2));
        w.act(Pause);
        w.act(Quality(400));
        let generation = w.generation;
        w.act(QualityMenu);
        w.act(AutoQuality);
        assert!(w.overlay.is_none());
        let p = w.slots[0].unwrap();
        assert!(p.automatic && p.paused);
        assert_eq!((p.quality, p.refreshes), (250, generation + 1));
        assert_eq!(w.slots[1].unwrap().refreshes, 2);
        w.act(AutoQuality);
        assert_eq!(w.generation, generation + 1);
    }

    #[test]
    fn manual_quality_and_pause_survive_fullscreen_and_repeated_taps() {
        let mut w = Wall::default();
        w.policy.secondary = Secondary::Lower;
        w.act(Trial(2));
        w.act(Select(1));
        w.act(Quality(400));
        w.act(Select(0));
        w.act(Fullscreen);
        let before = w.slots;
        w.sync_secondary();
        assert_eq!(w.slots, before);
        assert_eq!(w.outputs(1280., 800., 2., true)[1]["qn"], 400);
        w.act(Back);
        w.act(Select(1));
        w.act(Pause);
        w.act(Select(0));
        w.policy.secondary = Secondary::Stop;
        w.act(Fullscreen);
        w.sync_secondary();
        w.act(Fullscreen);
        w.sync_secondary();
        assert_eq!(w.outputs(1280., 800., 2., true)[1]["paused"], true);
    }
}
