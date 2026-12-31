use crate::model::Wall;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PageMode {
    Keep,
    AudioOnly,
    Pause,
}

impl PageMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Keep => "继续播放",
            Self::AudioOnly => "仅保留声音",
            Self::Pause => "暂停",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stereo,
    Left,
    Right,
}

impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo => "双声道",
            Self::Left => "左声道",
            Self::Right => "右声道",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub volume: u8,
    pub muted: bool,
    pub channel: Channel,
}
impl Default for Track {
    fn default() -> Self {
        Self {
            volume: 100,
            muted: true,
            channel: Channel::Stereo,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Audio {
    pub tracks: [Track; 16],
    pub page: PageMode,
    pub follow: bool,
    pub exclusive: bool,
    pub silent: bool,
    // Temporary listening is an override, never a change to the saved mix.
    #[serde(skip)]
    pub solo: Option<usize>,
}
impl Default for Audio {
    fn default() -> Self {
        let mut tracks = [Track::default(); 16];
        tracks[0].muted = false;
        Self {
            tracks,
            page: PageMode::Keep,
            follow: true,
            exclusive: true,
            silent: false,
            solo: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AudioAction {
    Open,
    NextPage,
    Follow,
    Exclusive,
    Silence,
    Volume(usize, u8),
    Mute(usize),
    Channel(usize),
    Solo(usize),
}

impl Audio {
    pub fn valid(&self) -> bool {
        self.tracks.iter().all(|t| t.volume <= 100)
            && (!self.exclusive || self.tracks.iter().filter(|t| !t.muted).count() <= 1)
    }
    pub fn volume(&self, i: usize) -> u8 {
        self.tracks[i].volume
    }
    #[cfg(any(test, feature = "developer-tools"))]
    pub fn reset_tracks(&mut self) {
        self.solo = None;
        self.tracks = Self::default().tracks;
    }
    pub fn clear(&mut self, slot: usize) {
        self.tracks[slot] = Track::default();
        if self.solo == Some(slot) {
            self.solo = None;
        }
    }
    pub fn truncate(&mut self, n: usize) {
        for i in n..self.tracks.len() {
            self.clear(i);
        }
    }
    fn move_solo(&mut self, a: usize, b: usize) {
        self.solo = self.solo.map(|i| {
            if i == a {
                b
            } else if i == b {
                a
            } else {
                i
            }
        });
    }
    pub fn force_swap(&mut self, a: usize, b: usize) {
        self.tracks.swap(a, b);
        self.move_solo(a, b);
    }
    pub fn swap(&mut self, a: usize, b: usize) {
        if self.follow {
            self.force_swap(a, b);
        } else {
            self.move_solo(a, b);
        }
    }
    pub(crate) fn mute_others(&mut self, keep: usize) {
        for (i, track) in self.tracks.iter_mut().enumerate() {
            if i != keep {
                track.muted = true;
            }
        }
    }
    pub fn apply(&mut self, action: AudioAction, selected: Option<usize>) {
        match action {
            AudioAction::Open => (),
            AudioAction::NextPage => {
                self.page = match self.page {
                    PageMode::Keep => PageMode::AudioOnly,
                    PageMode::AudioOnly => PageMode::Pause,
                    PageMode::Pause => PageMode::Keep,
                }
            }
            AudioAction::Follow => self.follow = !self.follow,
            AudioAction::Exclusive => {
                self.exclusive = !self.exclusive;
                if self.exclusive {
                    let keep = selected
                        .filter(|&i| !self.tracks[i].muted)
                        .or_else(|| self.tracks.iter().position(|t| !t.muted));
                    if let Some(i) = keep {
                        self.mute_others(i);
                    }
                }
            }
            AudioAction::Silence => self.silent = !self.silent,
            AudioAction::Volume(i, v) => self.tracks[i].volume = v.min(100),
            AudioAction::Mute(i) => {
                let mute = self
                    .solo
                    .take()
                    .map_or(!self.tracks[i].muted, |target| target == i);
                self.tracks[i].muted = mute;
                if !mute && self.exclusive {
                    self.mute_others(i);
                }
            }
            AudioAction::Channel(i) => {
                self.tracks[i].channel = match self.tracks[i].channel {
                    Channel::Stereo => Channel::Left,
                    Channel::Left => Channel::Right,
                    Channel::Right => Channel::Stereo,
                }
            }
            AudioAction::Solo(i) => self.solo = (self.solo != Some(i)).then_some(i),
        }
    }
}

impl Wall {
    pub fn audible(&self, i: usize) -> bool {
        let a = &self.audio;
        if a.silent || self.slots[i].is_none_or(|p| p.missing) || a.volume(i) == 0 {
            return false;
        }
        if self.fullscreen {
            return self.selected == Some(i) && (a.solo == Some(i) || !a.tracks[i].muted);
        }
        i < self.rectangles(self.preset).len()
            && a.solo.map_or(!a.tracks[i].muted, |target| target == i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Action;
    use AudioAction::*;

    fn mixed() -> Wall {
        let mut wall = Wall::default();
        for a in [
            Action::Trial(2),
            Action::Audio(Exclusive),
            Action::Audio(Volume(1, 20)),
            Action::Audio(Mute(1)),
            Action::Audio(AudioAction::Channel(1)),
        ] {
            wall.act(a);
        }
        wall
    }

    #[test]
    fn swapping_moves_level_mute_and_channel_only_with_follow_enabled() {
        for follow in [false, true] {
            let mut w = mixed();
            w.audio.follow = follow;
            w.act(Action::Audio(Mute(1)));
            let before = w.audio.tracks;
            w.swap(0, 1);
            assert_eq!(w.slots[1].unwrap().live, Some(999));
            assert_eq!(w.audio.tracks[1], before[if follow { 0 } else { 1 }]);
            assert_eq!(w.audio.tracks[0], before[if follow { 1 } else { 0 }]);
            assert_eq!(w.audible(1), follow);
        }
    }

    #[test]
    fn exclusive_and_temporary_solo_do_not_overwrite_levels() {
        let mut w = mixed();
        assert!(w.audible(0) && w.audible(1));
        w.act(Action::Audio(Exclusive));
        assert!(w.audible(0) && !w.audible(1));
        w.act(Action::Audio(Mute(1)));
        assert!(!w.audible(0) && w.audible(1));
        let base = w.audio.tracks;
        w.act(Action::Audio(Solo(0)));
        assert!(w.audible(0) && !w.audible(1));
        w.act(Action::Select(1));
        w.act(Action::Fullscreen);
        assert!(!w.audible(0) && w.audible(1));
        w.act(Action::Back);
        assert!(w.audible(0) && !w.audible(1));
        w.act(Action::Audio(Silence));
        assert!(!w.audible(0) && !w.audible(1));
        w.act(Action::Audio(Silence));
        w.act(Action::Audio(Solo(0)));
        assert_eq!(w.audio.tracks, base);
        assert_eq!(w.audio.volume(1), 20);
        assert!(!w.audible(0) && w.audible(1));
    }

    #[test]
    fn solo_moves_with_the_room_exits_on_removal_and_is_not_saved() {
        let mut w = mixed();
        w.act(Action::Audio(Follow));
        w.act(Action::Audio(Solo(0)));
        w.swap(0, 1);
        assert_eq!(w.audio.solo, Some(1));
        let saved = serde_json::to_string(&w.audio).unwrap();
        let restored: Audio = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.solo, None);
        assert_eq!(restored.tracks, w.audio.tracks);
        w.act(Action::Remove);
        assert_eq!(w.audio.solo, None);
        w.audio.tracks[0].volume = 101;
        assert!(!w.audio.valid());
    }
}
