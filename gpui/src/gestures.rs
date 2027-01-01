//! The two gesture maps are durable. Picker state and physical contacts are not.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trigger {
    Tap,
    Double,
    Hold,
    Left,
    Right,
    Pinch,
    Pair,
    Sound,
    Comments,
    Divider,
}

pub const TRIGGERS: [(Trigger, &str); 10] = [
    (Trigger::Tap, "轻触画面"),
    (Trigger::Double, "双击画面"),
    (Trigger::Hold, "长按画面"),
    (Trigger::Left, "左半屏上下滑"),
    (Trigger::Right, "右半屏上下滑"),
    (Trigger::Pinch, "双指缩放"),
    (Trigger::Pair, "双指轻点"),
    (Trigger::Sound, "长按声音"),
    (Trigger::Comments, "长按弹幕"),
    (Trigger::Divider, "长按相邻画面边缘"),
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    Off,
    Controls,
    Fullscreen,
    Move,
    Brightness,
    Volume,
    Zoom,
    Mute,
    Solo,
    Mixer,
    Comments,
    Resize,
    Pause,
}

impl Command {
    pub fn title(self) -> &'static str {
        match self {
            Self::Off => "不绑定",
            Self::Controls => "显示或隐藏控件",
            Self::Fullscreen => "切换全屏",
            Self::Move => "拖动换位",
            Self::Brightness => "观看亮度",
            Self::Volume => "本路音量",
            Self::Zoom => "缩放与裁切",
            Self::Mute => "静音切换",
            Self::Solo => "临时独听",
            Self::Mixer => "混音面板",
            Self::Comments => "弹幕设置",
            Self::Resize => "调整比例",
            Self::Pause => "暂停或播放",
        }
    }
}

impl Trigger {
    pub fn choices(self, full: bool) -> &'static [Command] {
        use Command::*;
        match self {
            Self::Left | Self::Right => &[Brightness, Volume, Off],
            Self::Pinch => &[Zoom, Off],
            Self::Divider => {
                if full {
                    &[Off]
                } else {
                    &[Resize, Off]
                }
            }
            Self::Hold if !full => &[Move, Solo, Pause, Mute, Mixer, Off],
            Self::Sound => &[Volume, Mixer, Comments, Solo, Mute, Off],
            Self::Comments => &[Mixer, Comments, Solo, Mute, Off],
            Self::Tap => &[Controls, Pause, Fullscreen, Mute, Solo],
            _ => &[Fullscreen, Controls, Pause, Mute, Solo, Mixer, Off],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GestureAction {
    Open,
    Mode(bool),
    Pick(Trigger),
    Propose(Command),
    Confirm,
    Reset,
    Cancel,
    Comments,
}

type Map = [Command; TRIGGERS.len()];

fn defaults(full: bool) -> Map {
    use Command::*;
    if full {
        [
            Controls, Fullscreen, Off, Brightness, Volume, Zoom, Mute, Volume, Comments, Off,
        ]
    } else {
        [
            Controls, Fullscreen, Move, Volume, Volume, Off, Solo, Volume, Comments, Resize,
        ]
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picker {
    pub full: bool,
    pub selected: Option<Trigger>,
    pub proposed: Option<Command>,
    pub comments: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bindings {
    modes: [Map; 2],
    #[serde(skip)]
    pub picker: Picker,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            modes: [defaults(false), defaults(true)],
            picker: Picker::default(),
        }
    }
}

impl Bindings {
    // Upgrade only entire legacy default maps. A user-edited mode stays intact.
    pub(crate) fn upgrade_volume_defaults(&mut self) {
        for full in [false, true] {
            let mut old = defaults(full);
            old[Trigger::Sound as usize] = Command::Mixer;
            if !full {
                old[Trigger::Left as usize] = Command::Off;
                old[Trigger::Right as usize] = Command::Off;
            }
            if self.modes[full as usize] == old {
                self.modes[full as usize] = defaults(full);
            }
        }
    }

    pub fn get(&self, full: bool, trigger: Trigger) -> Command {
        self.modes[full as usize][trigger as usize]
    }

    pub fn valid(&self) -> bool {
        [false, true].into_iter().all(|full| {
            TRIGGERS
                .iter()
                .all(|&(t, _)| t.choices(full).contains(&self.get(full, t)))
        })
    }

    pub fn act(&mut self, action: GestureAction, fullscreen: bool) {
        use GestureAction::*;
        let full = self.picker.full;
        match action {
            Open | Comments => {
                self.picker = Picker {
                    full: fullscreen,
                    comments: action == Comments,
                    ..Picker::default()
                }
            }
            Mode(full) => {
                self.picker = Picker {
                    full,
                    ..Picker::default()
                }
            }
            Pick(t) => {
                self.picker.selected = Some(t);
                self.picker.proposed = None;
            }
            Propose(c) => {
                let Some(t) = self.picker.selected else {
                    return;
                };
                if !t.choices(full).contains(&c) {
                    return;
                }
                if self.get(full, t) == c {
                    self.act(Cancel, fullscreen);
                } else {
                    self.picker.proposed = Some(c);
                }
            }
            Confirm => {
                if let (Some(t), Some(c)) = (self.picker.selected, self.picker.proposed) {
                    self.modes[full as usize][t as usize] = c;
                    self.act(Cancel, fullscreen);
                }
            }
            Reset => {
                self.modes[full as usize] = defaults(full);
                self.act(Cancel, fullscreen);
            }
            Cancel => {
                self.picker.selected = None;
                self.picker.proposed = None;
            }
        }
    }
}

pub fn zoom(initial: f32, ratio: f32) -> f32 {
    if ratio.is_finite() && ratio > 0. {
        (initial * ratio).clamp(1., 3.)
    } else {
        initial
    }
}

pub fn drop_target(from: usize, target: Option<usize>, cancelled: bool) -> Option<usize> {
    target.filter(|&to| to != from && !cancelled)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Pending,
    Vertical,
    Ignored,
}

impl Motion {
    // Direction is decided only once, when the finger crosses the touch slop.
    pub fn update(&mut self, dx: f32, dy: f32, slop: f32) {
        if *self == Self::Pending && dx.hypot(dy) > slop {
            *self = if dx.abs() < dy.abs() {
                Self::Vertical
            } else {
                Self::Ignored
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_validation_and_mode_local_confirmation() {
        let mut b = Bindings::default();
        assert!(b.valid());
        assert_eq!(b.get(false, Trigger::Hold), Command::Move);
        assert_eq!(b.get(true, Trigger::Right), Command::Volume);
        for t in [Trigger::Left, Trigger::Right, Trigger::Sound] {
            assert_eq!(b.get(false, t), Command::Volume);
        }
        assert_eq!(b.get(true, Trigger::Sound), Command::Volume);
        assert_eq!(b.get(false, Trigger::Pair), Command::Solo);
        assert_eq!(b.get(true, Trigger::Pair), Command::Mute);
        b.act(GestureAction::Open, false);
        b.act(GestureAction::Pick(Trigger::Double), false);
        b.act(GestureAction::Propose(Command::Pause), false);
        assert_eq!(b.get(false, Trigger::Double), Command::Fullscreen);
        let saved = serde_json::to_string(&b).unwrap();
        assert_eq!(
            serde_json::from_str::<Bindings>(&saved).unwrap(),
            Bindings::default()
        );
        b.act(GestureAction::Cancel, false);
        b.act(GestureAction::Confirm, false);
        assert_eq!(b, Bindings::default());
        b.act(GestureAction::Pick(Trigger::Double), false);
        b.act(GestureAction::Propose(Command::Pause), false);
        b.act(GestureAction::Confirm, false);
        assert_eq!(b.get(false, Trigger::Double), Command::Pause);
        assert_eq!(b.get(true, Trigger::Double), Command::Fullscreen);
        b.act(GestureAction::Mode(true), false);
        b.act(GestureAction::Reset, false);
        assert_eq!(b.get(false, Trigger::Double), Command::Pause);
        b.act(GestureAction::Mode(false), false);
        b.act(GestureAction::Reset, false);
        assert_eq!(b, Bindings::default());
    }

    #[test]
    fn only_unmodified_legacy_modes_get_the_new_volume_controls() {
        let mut b = Bindings::default();
        b.modes[0][Trigger::Sound as usize] = Command::Mixer;
        b.modes[0][Trigger::Left as usize] = Command::Off;
        b.modes[0][Trigger::Right as usize] = Command::Off;
        b.modes[1][Trigger::Sound as usize] = Command::Mixer;
        b.modes[1][Trigger::Double as usize] = Command::Pause;
        b.upgrade_volume_defaults();
        assert_eq!(b.modes[0], defaults(false));
        assert_eq!(b.get(true, Trigger::Sound), Command::Mixer);
        assert_eq!(b.get(true, Trigger::Double), Command::Pause);
    }

    #[test]
    fn reject_incompatible_assignment_and_damaged_storage() {
        let mut b = Bindings::default();
        b.act(GestureAction::Open, true);
        b.act(GestureAction::Pick(Trigger::Hold), true);
        b.act(GestureAction::Propose(Command::Move), true);
        b.act(GestureAction::Confirm, true);
        assert!(b.valid());
        b.modes[1][Trigger::Hold as usize] = Command::Move;
        assert!(!b.valid());
    }

    #[test]
    fn pinch_is_opt_in_on_the_wall_and_crop_stays_inside_the_source() {
        let mut b = Bindings::default();
        assert_eq!(b.get(false, Trigger::Pinch), Command::Off);
        assert_eq!(b.get(true, Trigger::Pinch), Command::Zoom);
        b.act(GestureAction::Pick(Trigger::Pinch), false);
        b.act(GestureAction::Propose(Command::Zoom), false);
        b.act(GestureAction::Confirm, false);
        assert_eq!(b.get(false, Trigger::Pinch), Command::Zoom);
        assert_eq!(zoom(1., 0.6), 1.);
        assert_eq!(zoom(1., 1.5), 1.5);
        assert_eq!(zoom(2., 4.), 3.);
        assert_eq!(zoom(1.5, f32::NAN), 1.5);
    }

    #[test]
    fn swipe_cancels_hold_and_drop_requires_a_different_valid_slot() {
        let mut motion = Motion::Pending;
        motion.update(2., 4., 8.);
        assert_eq!(motion, Motion::Pending);
        motion.update(8., 12., 8.);
        assert_eq!(motion, Motion::Vertical);
        motion.update(0., 0., 8.);
        assert_eq!(motion, Motion::Vertical);
        assert_eq!(drop_target(0, Some(2), false), Some(2));
        assert_eq!(drop_target(0, Some(0), false), None);
        assert_eq!(drop_target(0, None, false), None);
        assert_eq!(drop_target(0, Some(1), true), None);
    }
}
