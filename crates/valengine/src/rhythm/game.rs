//! Judges the shots of the rhythm mode. Knows nothing about the weapon or the image: it receives the time of the song and the point of
//! the video each bullet hit.
use crate::rhythm::beatmap::{Beatmap, Orb, OrbType};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Judgement {
    #[default]
    None,
    Perfect,
    Ok,
    Miss,
}

pub const PERFECT_POINTS: i32 = 300;
pub const OK_POINTS: i32 = 100;
pub const VIDEO_ASPECT: f32 = 16.0 / 9.0;

/// A shot covers the hold until a little after the next one is due.
const SHOT_SLACK: f64 = 1.6;
const MIN_COVER: f64 = 0.12;
/// Fraction of the hold to score and to be perfect.
const ENOUGH_HOLD: f64 = 0.5;
const FULL_HOLD: f64 = 0.9;

#[derive(Clone, Copy, Debug, Default)]
pub struct OrbState {
    /// Of the hit that starts the orb.
    pub first: Judgement,
    /// None: still open.
    pub result: Judgement,
    /// The song started after it.
    pub skipped: bool,
    pub hit_at: f64,
    pub done_at: f64,
    /// Seconds of the hold already covered by shots.
    pub held: f64,
    pub covered_until: f64,
    pub points: i32,
}

impl OrbState {
    pub fn holding(&self) -> bool {
        self.first != Judgement::None && self.result == Judgement::None
    }

    fn cover(&mut self, o: &Orb, time: f64, cover: f64) {
        let end = self.hit_at + f64::from(o.hold / 1000.0);
        self.held += ((time + cover).min(end) - time.max(self.covered_until)).max(0.0);
        self.covered_until = time + cover;
    }
}

#[derive(Clone, Debug, Default)]
pub struct RhythmGame {
    map: Beatmap,
    states: Vec<OrbState>,
    /// Points of a perfect game up to now.
    possible: i32,
    pub score: i32,
    pub combo: i32,
    pub best_combo: i32,
}

impl RhythmGame {
    pub fn start(&mut self, map: &Beatmap, from: f64) {
        *self = Self {
            states: map
                .orbs
                .iter()
                .map(|o| OrbState {
                    skipped: o.time < from,
                    ..Default::default()
                })
                .collect(),
            map: map.clone(),
            ..Default::default()
        };
    }

    pub fn states(&self) -> &[OrbState] {
        &self.states
    }

    pub fn accuracy(&self) -> f32 {
        if self.possible != 0 {
            self.score as f32 / self.possible as f32
        } else {
            1.0
        }
    }

    pub fn is_inside(map: &Beatmap, o: &Orb, x: f32, y: f32) -> bool {
        let (dx, dy) = ((x - o.x) * VIDEO_ASPECT, y - o.y);
        dx * dx + dy * dy <= map.size * map.size
    }

    fn finish(&mut self, i: usize, result: Judgement, points: i32, time: f64) {
        let s = &mut self.states[i];
        s.result = result;
        s.points = points;
        s.done_at = time;
        self.score += points;
        self.possible += if self.map.orbs[i].kind == OrbType::Hold {
            2 * PERFECT_POINTS
        } else {
            PERFECT_POINTS
        };
        self.combo = if result == Judgement::Miss {
            0
        } else {
            self.combo + 1
        };
        self.best_combo = self.best_combo.max(self.combo);
    }

    /// Closes the orbs whose time passed.
    pub fn update(&mut self, time: f64) {
        for i in 0..self.states.len() {
            let (o, s) = (self.map.orbs[i], self.states[i]);
            if s.skipped || s.result != Judgement::None {
                continue;
            }
            if o.time - f64::from(self.map.approach / 1000.0) > time {
                break;
            }
            if !s.holding() {
                if time > o.time + f64::from(self.map.late / 1000.0) {
                    self.finish(i, Judgement::Miss, 0, time);
                }
                continue;
            }
            let lasts = f64::from(o.hold / 1000.0);
            if time < s.hit_at + lasts {
                continue;
            }
            let kept = (s.held / lasts).min(1.0);
            let perfect = s.first == Judgement::Perfect;
            let base = if perfect { PERFECT_POINTS } else { OK_POINTS };
            if kept < ENOUGH_HOLD {
                self.finish(i, Judgement::Miss, 0, time);
                continue;
            }
            let full = kept >= FULL_HOLD;
            let result = if perfect && full {
                Judgement::Perfect
            } else {
                Judgement::Ok
            };
            let more = if full { 1.0 } else { kept } * f64::from(base);
            self.finish(i, result, base + more.round() as i32, time);
        }
    }

    /// One bullet. `interval`: seconds between two shots of the weapon. Returns the judgement of an orb this bullet started, and
    /// whether it touched any.
    pub fn shoot(&mut self, time: f64, x: f32, y: f32, interval: f64) -> (Judgement, bool) {
        let size = self.map.size;
        self.shoot_at(
            time,
            |o| {
                let (dx, dy) = ((x - o.x) * VIDEO_ASPECT, y - o.y);
                dx * dx + dy * dy <= size * size
            },
            interval,
        )
    }

    /// The same for who aims at orbs in space: `touches` says whether the bullet goes through an orb.
    pub fn shoot_at(
        &mut self,
        time: f64,
        mut touches: impl FnMut(&Orb) -> bool,
        interval: f64,
    ) -> (Judgement, bool) {
        let cover = (interval * SHOT_SLACK).max(MIN_COVER);
        // an orb being held keeps the bullet; otherwise it goes to the oldest orb under it
        for (s, o) in self.states.iter_mut().zip(&self.map.orbs) {
            if s.holding() && touches(o) {
                s.cover(o, time, cover);
                return (Judgement::None, true);
            }
        }
        for i in 0..self.states.len() {
            let (o, s) = (self.map.orbs[i], &mut self.states[i]);
            if o.time - f64::from(self.map.approach / 1000.0) > time {
                break;
            }
            if s.skipped
                || s.result != Judgement::None
                || s.holding()
                || time > o.time + f64::from(self.map.late / 1000.0)
                || !touches(&o)
            {
                continue;
            }
            let perfect = (time - o.time).abs() <= f64::from(self.map.perfect / 1000.0);
            let first = if perfect {
                Judgement::Perfect
            } else {
                Judgement::Ok
            };
            s.first = first;
            s.hit_at = time;
            if o.kind == OrbType::Hold {
                s.cover(&o, time, cover);
            } else {
                let points = if perfect { PERFECT_POINTS } else { OK_POINTS };
                self.finish(i, first, points, time);
            }
            return (first, true);
        }
        (Judgement::None, false)
    }

    pub fn count(&self, j: Judgement) -> usize {
        self.states.iter().filter(|s| s.result == j).count()
    }
}

/// Time of the song between two readings of the video: advances with the frames and is pulled softly to the video.
#[derive(Clone, Copy, Debug)]
pub struct SongClock {
    pub time: f64,
    started: f64,
    /// The video was asked to play and did not move yet.
    waits: bool,
}

impl Default for SongClock {
    fn default() -> Self {
        Self::from(0.0)
    }
}

impl SongClock {
    /// Starts again from there.
    pub fn from(from: f64) -> Self {
        Self {
            time: from,
            started: from,
            waits: true,
        }
    }

    pub fn update(&mut self, dt: f64, video_time: f64, rate: f64) {
        if self.waits {
            if (video_time - self.started).abs() >= 0.001 {
                self.waits = false;
                self.time = video_time;
            }
            return;
        }
        let next = self.time + dt * rate;
        let error = video_time - next;
        self.time = if error.abs() > 0.12 {
            video_time
        } else {
            self.time.max(next + error * (dt * 3.0).min(1.0))
        };
    }
}
