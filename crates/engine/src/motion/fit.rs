//! Gives a motion to another body. Every bone ends up pointing where it points in the motion, steps are as long as the legs allow, and what
//! stands on the ground in the motion stands on the ground here, whatever the two bodies look like.

use crate::limbs::{Limbs, reach, set_turn, turn_of};
use crate::rig::{Bone, Clip, Place, RATE, Rig};
use glam::{Mat4, Quat, Vec3};

/// A body that motions are made for.
#[derive(Clone, Debug)]
pub struct Body {
    pub bones: Vec<Bone>,
    pub rest: Vec<Place>,
    limbs: Limbs,
    /// Where every bone is at rest.
    at: Vec<Mat4>,
    /// Its ankle, the ball of its foot and its heel, for both feet, with the ground at 0.
    feet: [Foot; 2],
    floor: f32,
    /// From the measure of the file to metres doesn't matter, because everything counts in lengths of legs.
    leg: f32,
}

/// How somebody holds themselves beyond what the motion says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Manner {
    /// Radians that the upper body leans ahead.
    pub lean: f32,
    /// Metres that the hips are lower and the feet further apart, for the body of the motion.
    pub low: f32,
    pub wide: f32,
}

/// A foot at rest, seen from the ankle.
#[derive(Clone, Copy, Debug)]
struct Foot {
    ball: Vec3,
    heel: Vec3,
}

fn place(m: &Mat4) -> Vec3 {
    m.w_axis.truncate()
}

fn feet(limbs: &Limbs, at: &[Mat4], floor: f32) -> [Foot; 2] {
    [0, 1].map(|s| {
        let ankle = place(&at[limbs.legs[s][2]]);
        let high = ankle.y - floor;
        let ball = limbs.toes[s].map_or(ankle + Vec3::Z * high * 1.3, |t| place(&at[t]));
        Foot { ball: Vec3::new(ball.x - ankle.x, -high, ball.z - ankle.z), heel: Vec3::new(0.0, -high, -high * 0.45) }
    })
}
fn leg(limbs: &Limbs, at: &[Mat4]) -> f32 {
    let [a, b, c] = limbs.legs[0].map(|b| place(&at[b]));
    a.distance(b) + b.distance(c)
}

impl Body {
    pub fn new(bones: Vec<Bone>, rest: Vec<Place>) -> Option<Self> {
        let limbs = Limbs::find(&bones)?;
        let at = all(&bones, &rest);
        // The soles are a little below the joints of the toes.
        let low = |s: usize| limbs.toes[s].map_or(f32::MAX, |t| place(&at[t]).y);
        let ankles = place(&at[limbs.legs[0][2]]).y.min(place(&at[limbs.legs[1][2]]).y);
        let leg = leg(&limbs, &at);
        let toes = low(0).min(low(1));
        let floor = if toes < f32::MAX && toes < ankles { toes - leg * 0.028 } else { ankles - leg * 0.1 };
        // Whoever stands on 0 knows better.
        let floor = if floor.abs() < leg * 0.06 { 0.0 } else { floor };
        Some(Self { feet: feet(&limbs, &at, floor), bones, rest, limbs, at, floor, leg })
    }

    /// Where every joint is in a pose, with the ground at 0.
    pub fn joints(&self, pose: &[Place]) -> Vec<Vec3> {
        all(&self.bones, pose).iter().map(|m| place(m) - Vec3::Y * self.floor).collect()
    }

    /// How high the sole of a foot is above the ground.
    pub fn sole(&self, pose: &[Place], foot: usize) -> f32 {
        let now = all(&self.bones, pose);
        let s = (self.limbs.legs[1][2] == foot) as usize;
        let turn = turn_of(&now[foot]) * turn_of(&self.at[foot]).inverse();
        (turn * self.feet[s].ball).y.min((turn * self.feet[s].heel).y) + place(&now[foot]).y - self.floor
    }
}

fn all(bones: &[Bone], pose: &[Place]) -> Vec<Mat4> {
    let mut all: Vec<Mat4> = Vec::with_capacity(bones.len());
    for (b, p) in bones.iter().zip(pose) {
        let own = p.matrix();
        all.push(b.parent.map_or(own, |i| all[i as usize] * own));
    }
    all
}

/// What a bone of the figure follows.
#[derive(Clone, Copy, Debug)]
enum Follow {
    /// Stays as it is in its parent.
    Rest,
    /// Turns as far as one bone does, after the same correction.
    One(usize, Quat),
    /// Between two bones, so far on the way from the first to the second.
    Two(usize, usize, f32),
    /// A finger bends by so many parts of what these two bones do between them.
    Finger(usize, usize, f32),
}

/// How one figure follows one body. Worked out once for all motions.
pub struct Fit<'a> {
    body: &'a Body,
    rig: &'a Rig,
    limbs: &'a Limbs,
    follow: Vec<Follow>,
    /// How much of a lean each bone takes part in.
    leans: Vec<f32>,
    at: Vec<Mat4>,
    turns: Vec<Quat>,
    feet: [Foot; 2],
    floor: f32,
    size: f32,
}

/// From a bone up to another one, without the second.
fn way(bones: &[Bone], mut from: usize, to: usize) -> Vec<usize> {
    let mut all = vec![];
    while from != to {
        all.push(from);
        let Some(p) = bones[from].parent else { break };
        from = p as usize;
    }
    all.reverse();
    all
}

impl<'a> Fit<'a> {
    /// Nothing for figures without two arms and two legs.
    pub fn new(body: &'a Body, rig: &'a Rig) -> Option<Self> {
        let limbs = rig.limbs.as_ref()?;
        let at = rig.globals(&rig.rest);
        let (a, b) = (&body.limbs, limbs);
        let mut follow = vec![Follow::Rest; rig.bones.len()];
        let mut line = |from: usize, to: usize, x: usize, y: usize, whole: bool| {
            let chain = way(&rig.bones, to, from);
            let n = chain.len() as f32;
            for (i, c) in chain.into_iter().enumerate() {
                let k = (i + 1) as f32 / n;
                follow[c] = if k > 0.999 || !whole { Follow::One(y, Quat::IDENTITY) } else { Follow::Two(x, y, k) };
            }
        };
        line(b.hips, b.chest, a.hips, a.chest, true);
        line(b.chest, b.head, a.chest, a.head, true);
        follow[b.hips] = Follow::One(a.hips, Quat::IDENTITY);
        // A bone points at the next one. What differs at rest, such as arms that hang or are held out, is taken out first.
        let point = |at: &[Mat4], i: usize, j: usize| (place(&at[j]) - place(&at[i])).normalize_or(Vec3::NEG_Y);
        let to = |x: [usize; 2], y: [usize; 2]| Quat::from_rotation_arc(point(&at, y[0], y[1]), point(&body.at, x[0], x[1]));
        for s in 0..2 {
            let (x, y) = (a.arms[s], b.arms[s]);
            for c in way(&rig.bones, y[0], b.chest).into_iter().filter(|c| *c != y[0]) {
                let theirs = way(&body.bones, x[0], a.chest);
                follow[c] = if theirs.len() > 1 { Follow::One(theirs[0], Quat::IDENTITY) } else { Follow::One(a.chest, Quat::IDENTITY) };
            }
            follow[y[0]] = Follow::One(x[0], to([x[0], x[1]], [y[0], y[1]]));
            let fore = to([x[1], x[2]], [y[1], y[2]]);
            follow[y[1]] = Follow::One(x[1], fore);
            follow[y[2]] = Follow::One(x[2], fore);
            let (x, y) = (a.legs[s], b.legs[s]);
            follow[y[0]] = Follow::One(x[0], to([x[0], x[1]], [y[0], y[1]]));
            follow[y[1]] = Follow::One(x[1], to([x[1], x[2]], [y[1], y[2]]));
            follow[y[2]] = Follow::One(x[2], Quat::IDENTITY);
            if let (Some(t), Some(u)) = (a.toes[s], b.toes[s]) {
                follow[u] = Follow::One(t, Quat::IDENTITY);
            }
            fingers(body, rig, (a.arms[s][2], b.arms[s][2]), &at, &mut follow);
        }
        let floor = -rig.height * 0.5;
        let mut leans = vec![0.0; rig.bones.len()];
        let back = way(&rig.bones, b.chest, b.hips);
        for (i, bone) in back.iter().enumerate() {
            leans[*bone] = 0.35 + 0.65 * (i + 1) as f32 / back.len() as f32;
        }
        leans[b.hips] = 0.35;
        for arm in b.arms {
            way(&rig.bones, arm[2], b.chest).into_iter().for_each(|a| leans[a] = 1.0);
        }
        for h in way(&rig.bones, b.head, b.chest) {
            leans[h] = if h == b.head { 0.25 } else { 0.6 };
        }
        Some(Self { leans, size: leg(limbs, &at) / body.leg, feet: feet(limbs, &at, floor), turns: at.iter().map(turn_of).collect(), body, rig, limbs, follow, at, floor })
    }

    /// How much larger the figure is than the body of the motion, by the length of their legs.
    pub fn size(&self) -> f32 {
        self.size
    }

    pub fn clip(&self, c: &Clip, manner: Manner) -> Clip {
        let n = self.body.bones.len();
        let frames = c.places.len() / n;
        let count = (c.seconds * RATE).round().max(1.0) as usize;
        let mut places = Vec::with_capacity((count + 1) * self.rig.bones.len());
        let poses: Vec<Vec<Place>> = (0..=count).map(|i| {
            let at = i as f32 / count as f32 * (frames - 1) as f32;
            let (k, t) = ((at as usize).min(frames - 1), at.fract());
            let (a, b) = (&c.places[k * n..][..n], &c.places[(k + 1).min(frames - 1) * n..][..n]);
            a.iter().zip(b).map(|(a, b)| {
                let (x, y) = (a.turned(), b.turned());
                Place::new(a.at.lerp(b.at, t), x.lerp(if x.dot(y) < 0.0 { -y } else { y }, t), a.size)
            }).collect()
        }).collect();
        let mut made: Vec<(Vec<Place>, [(Vec3, Quat); 2])> = poses.iter().map(|p| self.pose(p, manner)).collect();
        // Where a leg is too short the hips come down, and they begin to do so a little before.
        let short: Vec<f32> = made.iter().map(|(p, f)| self.short(p, f)).collect();
        let wide = 4i32;
        for (i, (pose, feet)) in made.iter_mut().enumerate() {
            let around = |j: i32| short[(i as i32 + j).clamp(0, count as i32) as usize];
            let (mut sum, mut all) = (0.0, 0.0);
            for j in -wide..=wide {
                let most = (-1..=1).map(|k| around(j + k)).fold(0.0, f32::max);
                let w = (-(j * j) as f32 / 6.0).exp();
                (sum, all) = (sum + most * w, all + w);
            }
            self.set_feet(pose, feet, (sum / all).max(0.0));
            places.append(pose);
        }
        Clip { name: c.name.clone(), seconds: c.seconds, speed: c.speed, places }
    }

    /// One moment, and where the ankles belong.
    fn pose(&self, theirs: &[Place], manner: Manner) -> (Vec<Place>, [(Vec3, Quat); 2]) {
        let (body, rig) = (self.body, self.rig);
        let now = all(&body.bones, theirs);
        // How far every bone is turned away from its rest.
        let far: Vec<Quat> = now.iter().zip(&body.at).map(|(n, r)| turn_of(n) * turn_of(r).inverse()).collect();
        let mut pose = rig.rest.clone();
        let hips = self.limbs.hips;
        let rest = place(&self.at[hips]);
        let (was, is) = (place(&body.at[body.limbs.hips]), place(&now[body.limbs.hips]));
        let to = Vec3::new(rest.x + (is.x - was.x) * self.size, rest.y + (is.y - was.y - manner.low) * self.size, rest.z + (is.z - was.z) * self.size);
        for (b, f) in self.follow.iter().enumerate() {
            let turn = match *f {
                Follow::Rest => continue,
                Follow::One(i, first) => far[i] * first,
                Follow::Two(i, j, k) => far[i].slerp(far[j], k),
                Follow::Finger(i, j, k) => {
                    let bend = (far[i].inverse() * far[j]).normalize();
                    let bend = if bend.w < 0.0 { -bend } else { bend };
                    let parent = rig.bones[b].parent.unwrap_or(0) as usize;
                    let own = turn_of(&rig.at(&pose, parent)) * self.turns[parent].inverse();
                    own * Quat::from_scaled_axis(bend.to_scaled_axis() * k)
                }
            };
            // Leaning bends the back bit by bit. The head looks where it did, and the arms go along.
            let ahead = far[body.limbs.hips] * Vec3::X;
            let ahead = Vec3::new(ahead.x, 0.0, ahead.z).normalize_or(Vec3::X);
            let turn = Quat::from_axis_angle(ahead, manner.lean * self.leans[b]) * turn;
            set_turn(rig, &mut pose, b, turn * self.turns[b]);
            if b == hips {
                pose[b].at = rig.above(&pose, b).inverse().transform_point3(to);
            }
        }
        // A foot goes where the ball of their foot is, and as high as their sole is above the ground.
        let feet = [0, 1].map(|s| {
            let (x, y) = (body.limbs.legs[s][2], self.limbs.legs[s][2]);
            let (turn, old, new) = (far[x], body.feet[s], self.feet[s]);
            let ankle = place(&now[x]);
            let height = (turn * old.ball).y.min((turn * old.heel).y) + ankle.y - body.floor;
            let ball = ankle + turn * old.ball;
            let rest = place(&body.at[x]) + old.ball;
            let own = place(&self.at[y]) + new.ball;
            let low = (turn * new.ball).y.min((turn * new.heel).y);
            let out = far[body.limbs.hips] * Vec3::X * if s == 0 { manner.wide } else { -manner.wide } * 0.5;
            let at = Vec3::new(own.x + (ball.x + out.x - rest.x) * self.size, 0.0, own.z + (ball.z + out.z - rest.z) * self.size) - turn * new.ball;
            (Vec3::new(at.x, self.floor + height * self.size - low, at.z), turn * self.turns[y])
        });
        (pose, feet)
    }

    /// How far the hips have to come down until both feet are where they belong.
    fn short(&self, pose: &[Place], feet: &[(Vec3, Quat); 2]) -> f32 {
        let g = self.rig.globals(pose);
        (0..2).map(|s| {
            let [a, b, c] = self.limbs.legs[s].map(|b| place(&self.at[b]));
            let long = (a.distance(b) + b.distance(c)) * 0.998;
            let d = place(&g[self.limbs.legs[s][0]]) - feet[s].0;
            let flat = d.x * d.x + d.z * d.z;
            (d.y - (long * long - flat).max(0.0).sqrt()).max(0.0)
        }).fold(0.0, f32::max)
    }

    fn set_feet(&self, pose: &mut [Place], feet: &[(Vec3, Quat); 2], down: f32) {
        let hips = self.limbs.hips;
        let by = self.rig.above(pose, hips).inverse().transform_vector3(Vec3::NEG_Y * down);
        pose[hips].at += by;
        for s in 0..2 {
            let leg = self.limbs.legs[s];
            let toes = self.limbs.toes[s].map(|t| turn_of(&self.rig.at(pose, t)));
            let (to, turn) = feet[s];
            reach(self.rig, pose, leg, to, turn * self.turns[leg[2]].inverse() * Vec3::Z);
            set_turn(self.rig, pose, leg[2], turn);
            if let (Some(t), Some(q)) = (self.limbs.toes[s], toes) {
                set_turn(self.rig, pose, t, q);
            }
        }
    }
}

/// Fingers: with the same ones each follows its own. Otherwise all bend as the middle finger does.
fn fingers(body: &Body, rig: &Rig, (theirs, own): (usize, usize), _at: &[Mat4], follow: &mut [Follow]) {
    let below = |bones: &[Bone], hand: usize| -> Vec<(usize, usize)> {
        let mut all: Vec<(usize, usize)> = vec![];
        for (i, b) in bones.iter().enumerate() {
            let Some(p) = b.parent.map(|p| p as usize) else { continue };
            if p == hand {
                all.push((i, 1));
            } else if let Some(d) = all.iter().find(|a| a.0 == p).map(|a| a.1) {
                all.push((i, d + 1));
            }
        }
        all
    };
    let kind = |name: &str| {
        let n = name.to_lowercase();
        ["thumb", "index", "middle", "ring", "little", "pinky"].iter().position(|w| n.contains(w)).map(|k| k.min(4))
    };
    let all = below(&body.bones, theirs);
    let of = |k: usize, depth: usize| all.iter().filter(|(i, _)| kind(&body.bones[*i].name) == Some(k)).filter(|a| a.1 <= depth).max_by_key(|a| a.1).map(|a| a.0);
    for (b, depth) in below(&rig.bones, own) {
        let name = rig.bones[b].name.to_lowercase();
        let (finger, whole) = match kind(&name) {
            Some(k) => (k, false),
            None if name.contains("finger") || name.contains("grip") => (2, true),
            None => continue,
        };
        // Two bones for three: the second one bends for the last two.
        let (from, to, k) = if whole { if depth == 1 { (theirs, of(finger, 1), 1.0) } else { (of(finger, 1).unwrap_or(theirs), of(finger, 2), 1.25) } } else {
            (if depth == 1 { theirs } else { of(finger, depth - 1).unwrap_or(theirs) }, of(finger, depth), 1.0)
        };
        if let Some(to) = to.filter(|t| *t != from) {
            follow[b] = Follow::Finger(from, to, k);
        }
    }
}
