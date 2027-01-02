//! Stopping and setting off so that the feet stay where they are put. The animation doesn't run by the clock: it is always at the moment at
//! which its own way has as many metres left, or behind it, as the figure's. A player who stops quicker than a person could begins late in it.
//!
//! Only for models that have `Stop`, `StopOther` (the same on the other foot) or `Start` with a way of their own, as `motion/` gives them.

use super::*;

/// How many seconds of the animation go by at most in a second of the game.
const QUICKEST: f32 = 2.6;
/// How soon it catches up with where it should be.
const CATCH: f32 = 0.045;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Now {
    clip: usize,
    setting_off: bool,
    begun: bool,
    /// Metres since it set off.
    gone: f32,
    /// Seconds in which a stop was none.
    doubt: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Steps {
    now: Option<Now>,
    at: Option<Vec3>,
    /// Metres a second, and how quickly that changes.
    speed: f32,
    gain: f32,
    /// How fast it was lately.
    top: f32,
    /// Seconds since it stood still, and how far it has gone since then.
    since: f32,
    way: f32,
    /// Where in the animation to begin.
    pub from: f32,
}
impl Steps {
    pub fn busy(&self) -> bool {
        self.now.is_some()
    }
}

/// Metres from every moment of a way to its end, or from its beginning.
fn far(path: &[Vec3], i: usize, to_end: bool) -> f32 {
    let p = if to_end { path[path.len() - 1] } else { path[0] };
    (p - path[i]).truncate().length()
}
/// The moment, from 0 to 1, at which so many metres are left, or behind.
pub fn moment(path: &[Vec3], metres: f32, to_end: bool) -> f32 {
    let last = path.len().max(2) - 1;
    for i in 0..last.min(path.len().saturating_sub(1)) {
        let (a, b) = (far(path, i, to_end), far(path, i + 1, to_end));
        let (low, high) = (a.min(b), a.max(b));
        if (low..=high).contains(&metres) && high - low > 1e-5 {
            return (i as f32 + (metres - a) / (b - a)) / last as f32;
        }
    }
    // More than it has: from its first moment on when it stops, and at its end when it has set off.
    f32::from(!to_end && metres > far(path, 0, to_end))
}

/// How far somebody still goes who gets slower like this. Between one who is braked evenly and one who loses a part of the speed each second.
fn left(speed: f32, loses: f32) -> f32 {
    speed * speed * 0.75 / loses.max(0.5)
}

impl Motion {
    /// Which animation to stop or set off with right now, and how fast it runs.
    pub(super) fn steps(&mut self, rig: &Rig, g: Going) -> Option<(Option<usize>, f32)> {
        if rig.paths.is_empty() {
            return None;
        }
        let k = g.scale.max(1e-3);
        let s = &mut self.steps;
        let first = s.at.is_none();
        let by = s.at.map_or(Vec3::ZERO, |a| g.at - a);
        s.at = Some(g.at);
        // Somebody who is put somewhere else, or only asked to walk on the spot, has no true speed.
        let true_one = Vec3::new(by.x, 0.0, by.z).length() / STEP / k;
        let speed = if (g.speed / k - true_one).abs() > 12.0 || true_one < 1e-4 && g.speed > 0.5 * k { g.speed / k } else { true_one };
        if first {
            s.speed = speed;
        }
        let was = s.speed;
        s.speed += (speed - s.speed) * 0.4;
        s.gain += ((s.speed - was) / STEP - s.gain) * 0.3;
        // What a dash leaves runs out without anybody stopping.
        let most = rig.sprint().or(rig.role(RUN)).map_or(5.0, |c| rig.clips[c].speed) * 1.1;
        s.top = s.speed.min(most).max(s.top - 4.0 * STEP);
        if s.speed < 0.3 {
            (s.since, s.way) = (0.0, 0.0);
        } else {
            s.since += STEP;
            s.way += s.speed * STEP;
        }
        if g.air.is_some() || g.act != Act::None || self.lead.is_some() {
            s.now = None;
            return None;
        }
        let (speed, gain, since, way, top) = (s.speed, s.gain, s.since, s.way, s.top);
        if let Some(mut n) = self.steps.now.take() {
            let seconds = rig.clips.get(n.clip)?.seconds;
            let path = rig.paths.get(&n.clip)?;
            if n.begun && (self.clip != Some(n.clip) || self.time >= seconds - 1e-4) {
                return None;
            }
            n.begun = true;
            let want = if n.setting_off {
                n.gone += speed * STEP;
                if gain < -6.0 || speed < 0.3 || n.gone > far(path, path.len() - 1, false) {
                    return None;
                }
                moment(path, n.gone, false)
            } else {
                // Off again: that always goes before the end of a stop.
                n.doubt = if speed > 0.8 && gain > -1.5 { n.doubt + STEP } else { 0.0 };
                if speed > 0.4 && gain > 3.0 || n.doubt > 0.08 {
                    return None;
                }
                if speed < 0.08 { 1.0 } else { moment(path, left(speed, -gain), true) }
            } * seconds;
            let rate = if !n.setting_off && speed < 0.08 { 1.0 } else { ((want - self.time) / CATCH).clamp(0.35, QUICKEST) };
            self.steps.now = Some(n);
            return Some((Some(n.clip), rate));
        }
        let goes = self.clip.filter(|_| !self.stride.back).filter(|c| Some(*c) == rig.role(WALK) || Some(*c) == rig.role(RUN) || Some(*c) == rig.sprint());
        let stands = self.clip.is_some() && self.clip == rig.role(IDLE);
        let with_way = |name: &str| rig.find(name).filter(|c| rig.paths.get(c).is_some_and(|p| p.len() > 2));
        let begin = |clip: usize, setting_off: bool, metres: f32| (Now { clip, setting_off, begun: false, gone: metres, doubt: 0.0 }, moment(&rig.paths[&clip], metres, !setting_off) * rig.clips[clip].seconds);
        let new = if goes.is_some() && top > 3.0 && speed < top * 0.82 && speed > 0.2 && gain < -6.0 {
            // On the foot that fits how the legs are right now.
            let pose = self.plain(rig, 1.0);
            let unlike = |(n, t): &(Now, f32)| {
                let to = rig.sample(n.clip, *t);
                rig.limbs.iter().flat_map(|l| l.legs.iter().flatten()).map(|b| pose[*b].turned().angle_between(to[*b].turned())).sum::<f32>()
            };
            ["Stop", "StopOther"].iter().filter_map(|n| with_way(n)).map(|c| begin(c, false, left(speed, -gain))).min_by(|a, b| unlike(a).total_cmp(&unlike(b)))
        } else if (stands || goes.is_some()) && since < 0.35 && speed > 1.8 && gain > 8.0 {
            with_way("Start").map(|c| begin(c, true, way))
        } else {
            None
        };
        let (n, from) = new?;
        (self.steps.now, self.steps.from, self.fresh) = (Some(n), from, true);
        Some((Some(n.clip), 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far the lower foot slides over the ground, in metres a second on average, and what was played.
    fn slides(rig: &Rig, speeds: impl Fn(f32) -> f32, seconds: f32, from: f32) -> (f32, Vec<String>) {
        let (mut m, mut at, mut old, mut all, mut names) = (Motion::default(), Vec3::Y, None::<[Vec3; 2]>, vec![], Vec::<String>::new());
        let legs = rig.limbs.as_ref().unwrap().legs;
        let mut pace = speeds(0.0);
        for i in 0..(seconds / STEP) as usize {
            let t = i as f32 * STEP;
            let v = speeds(t);
            at.z += v * STEP;
            pace += (v - pace) * 0.12;
            m.step(rig, None, Going { speed: pace, scale: 1.0, at, ..Default::default() });
            let pose = m.standing(rig, 1.0);
            let feet = legs.map(|l| rig.at(&pose, l[2]).transform_point3(Vec3::new(0.0, -0.08, 0.09)) + at);
            if let Some(o) = old.filter(|_| t > from) {
                let low = if feet[0].y < feet[1].y { 0 } else { 1 };
                all.push((feet[low] - o[low]).truncate().length().max((feet[low] - o[low]).z.abs()) / STEP);
            }
            old = Some(feet);
            let name = m.playing(rig).unwrap_or_default();
            if names.last().is_none_or(|n| n != name) {
                names.push(name.into());
            }
        }
        (all.iter().sum::<f32>() / all.len() as f32, names)
    }
    fn figure() -> Rig {
        std::sync::Arc::unwrap_or_clone(crate::character::Character::read("{}").unwrap().make().unwrap().rig.unwrap())
    }
    /// As the ground stops a quick player: a part of the speed each second, and evenly at the end.
    fn braked(from: f32, grip: f32, t: f32) -> f32 {
        let mut v = from;
        for _ in 0..(t / STEP) as usize {
            v = (v - v.max(2.54) * grip * STEP).max(0.0);
        }
        v
    }

    #[test]
    fn feet_stay_put_when_somebody_stops() {
        let rig = figure();
        let mut bare = rig.clone();
        bare.paths.clear();
        for (from, grip) in [(8.8, 4.0), (5.0, 4.0), (5.0, 2.0)] {
            let run = |r: &Rig| slides(r, |t| if t < 1.0 { from } else { braked(from, grip, t - 1.0) }, 3.0, 1.0);
            let ((new, names), (old, _)) = (run(&rig), run(&bare));
            println!("from {from} at {grip}: {new:.2} m/s, without its way {old:.2}: {names:?}");
            assert!(names.iter().any(|n| n.starts_with("Stop")) && names.last().unwrap() == "Idle", "{names:?}");
            assert!(new < old, "{new} {old}");
        }
    }
    #[test]
    fn setting_off_and_changing_ones_mind() {
        let rig = figure();
        let (slide, names) = slides(&rig, |t| if t < 0.5 { 0.0 } else { ((t - 0.5) * 20.0).min(7.2) }, 2.5, 0.5);
        println!("{slide:.2} {names:?}");
        assert!(names[0] == "Idle" && names.ends_with(&["Start".into(), "Sprint".into()]), "{names:?}");
        // Off again in the middle of a stop.
        let (_, names) = slides(&rig, |t| if t < 1.0 { 7.0 } else if t < 1.25 { braked(7.0, 4.0, t - 1.0) } else { (2.5 + (t - 1.25) * 30.0).min(7.0) }, 1.5, 1.0);
        assert!(!names.last().unwrap().starts_with("Stop"), "{names:?}");
    }
    #[test]
    fn ways_are_found_by_their_metres() {
        let path = [0.0, 1.0, 1.5, 1.5].map(|y| Vec3::new(0.0, y, 0.0));
        assert!((moment(&path, 1.0, true) - 0.5 / 3.0).abs() < 1e-5);
        assert!((moment(&path, 1.25, false) - 0.5).abs() < 1e-5);
        assert_eq!((moment(&path, 9.0, true), moment(&path, 9.0, false)), (0.0, 1.0));
    }
}
