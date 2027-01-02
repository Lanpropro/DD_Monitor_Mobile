use super::*;
use crate::{
    audio::PageMode,
    catalog::Sort,
    model::{Page, Wall},
    placement::canonical,
    policy::Secondary,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// The daily limit follows the device's calendar (including changes in UTC offset).
fn local_day(now: u64) -> Option<i32> {
    let stamp: libc::time_t = now.try_into().ok()?;
    let mut out = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: both calls write to our own tm and we read it only on success.
    unsafe {
        #[cfg(windows)]
        if libc::localtime_s(out.as_mut_ptr(), &stamp) != 0 {
            return None;
        }
        #[cfg(not(windows))]
        if libc::localtime_r(&stamp, out.as_mut_ptr()).is_null() {
            return None;
        }
        let t = out.assume_init();
        Some((t.tm_year + 1900) * 10000 + (t.tm_mon + 1) * 100 + t.tm_mday)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Score {
    points: f64,
    updated: u64,
    day: i32,
    #[serde(skip)]
    pub(crate) displayed: f64,
}

impl Score {
    fn value(&self, now: u64) -> f64 {
        self.points * (-(now.saturating_sub(self.updated) as f64) / (7. * 86400.)).exp2()
    }
}

impl Catalog {
    pub(crate) fn refresh_scores(&mut self) {
        let now = now();
        for e in &mut self.entries {
            e.score.displayed = e.score.value(now);
        }
    }

    fn recording(&self) -> bool {
        !self.history.paused
            && (0..self.groups.len()).any(|i| self.folder_sort(i) == Sort::Frequent)
    }
}

#[derive(Default)]
struct Session {
    elapsed: Duration,
    active: bool,
}

impl Session {
    fn sample(
        &mut self,
        score: &mut Score,
        active: bool,
        elapsed: Duration,
        now: u64,
        day: i32,
    ) -> bool {
        let continuous = self.active && active;
        self.active = active;
        if !continuous || elapsed > Duration::from_secs(2) || day <= score.day {
            return false;
        }
        self.elapsed += elapsed;
        if self.elapsed < Duration::from_secs(60) {
            return false;
        }
        score.points = score.value(now) + 1.;
        score.updated = now;
        score.day = day;
        self.elapsed = Duration::ZERO;
        true
    }
}

// Only an explicit selection starts a session. Frame and reconnect events never do.
#[derive(Default)]
pub(crate) struct Watching {
    sessions: HashMap<usize, Session>,
    last: Option<Instant>,
}

impl Watching {
    pub(crate) fn select(&mut self, c: &Catalog, id: usize) {
        let id = canonical(id);
        if c.recording() && c.index(BILI, id).is_some() {
            self.sessions.entry(id).or_default();
        }
    }
    pub(crate) fn retain(&mut self, c: &Catalog, w: &Wall) {
        if self.sessions.is_empty() {
            return;
        }
        if !c.recording() {
            self.sessions.clear();
        }
        self.sessions.retain(|id, _| w.room_slot(*id).is_some());
        if self.sessions.is_empty() {
            self.last = None;
        }
    }
    pub(crate) fn pending(&self) -> bool {
        !self.sessions.is_empty()
    }
    pub(crate) fn sample(&mut self, c: &mut Catalog, w: &Wall, foreground: bool) -> bool {
        self.retain(c, w);
        if !self.pending() {
            return false;
        }
        let now = now();
        let Some(day) = local_day(now) else {
            return false;
        };
        let at = Instant::now();
        let elapsed = self
            .last
            .replace(at)
            .map_or(Duration::ZERO, |prev| at.duration_since(prev));
        let away = w.page != Page::Wall && !w.drawer_open();
        let mut changed = false;
        for (&id, session) in &mut self.sessions {
            let Some(index) = c.index(BILI, id) else {
                continue;
            };
            let active = foreground
                && (!away || !matches!(w.audio.page, PageMode::Pause | PageMode::AudioOnly))
                && w.room_slot(id).is_some_and(|i| {
                    i < w.capacity()
                        && (!w.fullscreen
                            || w.selected == Some(i)
                            || w.policy.secondary != Secondary::Pause)
                        && w.slots[i].is_some_and(|p| {
                            !p.paused
                                && p.temporary != Secondary::Stop
                                && w.status[p.room].state == "frame"
                        })
                });
            changed |= session.sample(&mut c.entries[index].score, active, elapsed, now, day);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_continuous_playback_counts_once_per_local_day() {
        let mut s = Session::default();
        let mut score = Score::default();
        let mut step =
            |active, dt, day, now| s.sample(&mut score, active, Duration::from_secs(dt), now, day);
        for _ in 0..60 {
            assert!(!step(true, 1, 1, 100))
        }
        assert!(!step(false, 1, 1, 100));
        assert!(!step(true, 1, 1, 100));
        assert!(!step(true, 30, 1, 100));
        assert!(step(true, 1, 1, 100));
        for _ in 0..120 {
            assert!(!step(true, 1, 1, 200))
        }
        for i in 1..=60 {
            assert_eq!(step(true, 1, 8, 100 + 7 * 86400), i == 60)
        }
        assert_eq!(score.points, 1.5);
        assert_eq!(score.displayed, 0.);
        assert!(local_day(now()).unwrap() > 20000101);
    }

    #[test]
    fn restore_does_not_select_and_history_controls_also_protect_scores() {
        let mut c = Catalog::default();
        c.add(
            Room {
                platform: BILI.into(),
                id: 123,
                name: "A".into(),
                ..Default::default()
            },
            0,
        );
        let mut w = Wall::default();
        w.place_live(w.target(0).unwrap(), 123).unwrap();
        let mut watch = Watching::default();
        watch.select(&c, 123);
        assert!(!watch.pending());
        c.set_sort(0, Sort::Frequent);
        assert!(!watch.sample(&mut c, &w, true));
        assert!(!watch.pending());
        watch.select(&c, 123);
        let room = w.slots[0].unwrap().room;
        w.status[room].state = "frame".into();
        watch.sample(&mut c, &w, true);
        assert!(watch.sessions[&123].active);
        w.slots[0].as_mut().unwrap().paused = true;
        watch.sample(&mut c, &w, true);
        assert!(!watch.sessions[&123].active);
        c.history.paused = true;
        watch.retain(&c, &w);
        assert!(!watch.pending());
        c.entries[0].score.points = 1.;
        c.entries[0].score.updated = now();
        c.refresh_scores();
        assert!(c.entries[0].score.displayed > 0.);
        c.clear_history();
        assert_eq!(c.entries[0].score.points, 0.);
    }
}
