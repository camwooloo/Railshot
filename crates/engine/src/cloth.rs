//! Cloth that really hangs and moves: points joined by threads, which gravity, the air and the body push around.
//!
//! Points of a cloth are joints of the figure, behind those of its bones. So the graphics card bends the shape as it bends
//! skin, and drawing, shadows and rays need to know nothing of it. Figures without cloth pay nothing.
//! What is worked out here follows only from how the figure has moved, so it is the same each time.

use crate::rig::{Figure, Going, Share};
use crate::world::STEP;
use glam::{Mat3, Mat4, Quat, Vec3, Vec4};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

/// Two points and how far they are apart at most, or at least when `push` is set.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub a: u16,
    pub b: u16,
    pub long: f32,
    /// How easily it gives way, in metres for each newton and kilogram. 0 is as hard as it gets.
    pub soft: f32,
    /// It only keeps its ends apart, as stiff cloth does where it bends.
    pub push: bool,
}
/// A part of the body: a round stick between two places, each with its own thickness and the joint that moves it.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub ends: [(u16, Vec3, f32); 2],
    /// Something that moves beside the cloth, such as a hand: it pushes cloth in towards the body, never out from behind, so nothing gets caught on it.
    pub beside: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Dot {
    pub at: Vec3,
    /// The points to its left and right, above and below. Itself where there is none.
    pub near: [u16; 4],
    /// The joints that carry it while nothing is worked out, and always where it is sewn on.
    pub share: Share,
    /// How far it may get from where those would carry it. 0 is sewn on.
    pub leash: f32,
    /// The sewn point that it hangs from, and the length of cloth between them.
    pub root: (u16, f32),
    /// The point of the cloth below it, which it stays outside of.
    pub over: Option<u16>,
    /// The point of the cloth above it, where that one is held so tightly that this one has to give way.
    pub under: Option<u16>,
    /// How much the air gets hold of it: about 4 for satin, 15 for thin silk.
    pub air: f32,
    /// How thick it is with what lies below.
    pub thick: f32,
    /// Which of the solids it can touch, one bit for each.
    pub on: u32,
}
/// The surface of a body near a place: the nearest point of it and the way out.
pub type Skin<'a> = &'a (dyn Fn(usize, Vec3) -> (Vec3, Vec3) + Sync);
#[derive(Clone, Debug, Default)]
pub struct Cloth {
    pub dots: Vec<Dot>,
    pub links: Vec<Link>,
    pub solids: Vec<Solid>,
    /// Where the ground is at rest.
    pub floor: f32,
    /// From how it lies at rest to straight, for every point.
    back: Vec<Mat3>,
}

/// A piece of cloth as it lies on the table: points in rows, which go around the body from its left to its right side.
pub struct Panel<'a> {
    pub around: usize,
    pub down: usize,
    /// Where each point begins before it falls: `u` around and `v` down, both from 0 to 1.
    pub at: &'a dyn Fn(f32, f32) -> Vec3,
    /// How wide the whole row is, and how long the cloth is there from the top, in metres.
    pub wide: &'a dyn Fn(f32) -> f32,
    pub long: &'a dyn Fn(f32, f32) -> f32,
    /// Whether its left and right sides are sewn together at this height.
    pub sewn: &'a dyn Fn(f32) -> bool,
    pub share: &'a dyn Fn(Vec3, f32) -> Vec<(u16, f32)>,
    /// How many rows are sewn to the body, at least 1.
    pub held: usize,
    /// How stiff it is where it bends, from 0 to 1.
    pub stiff: f32,
    pub air: f32,
    pub thick: f32,
    /// The point of the cloth below that it lies on.
    pub over: &'a dyn Fn(f32, f32) -> Option<u16>,
}
/// Where the points of a panel are in the whole.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub first: usize,
    pub around: usize,
    pub down: usize,
}
impl Grid {
    pub fn dot(&self, i: usize, j: usize) -> usize {
        self.first + j * self.around + i % self.around
    }
}

impl Cloth {
    /// Add a panel. All of them belong to one figure, the lowest first.
    pub fn add(&mut self, p: &Panel) -> Grid {
        let (n, rows) = (p.around, p.down + 1);
        let g = Grid { first: self.dots.len(), around: n, down: p.down };
        let (u, v) = (|i: usize| i as f32 / n as f32, |j: usize| j as f32 / p.down as f32);
        let long = |i: usize, j: usize| (p.long)(u(i), v(j));
        for j in 0..rows {
            let sewn = (p.sewn)(v(j));
            for i in 0..n {
                let at = (p.at)(u(i), v(j));
                let (left, right) = (if i > 0 || sewn { (i + n - 1) % n } else { i }, if i + 1 < n || sewn { (i + 1) % n } else { i });
                let near = [g.dot(left, j), g.dot(right, j), g.dot(i, j.max(1) - 1), g.dot(i, (j + 1).min(p.down))].map(|k| k as u16);
                let from = p.held - 1;
                self.dots.push(Dot {
                    at, near, share: Share::new((p.share)(at, v(j))), leash: if j < p.held { 0.0 } else { f32::MAX },
                    root: (g.dot(i, j.min(from)) as u16, (long(i, j) - long(i, from)).max(0.0) * 1.01),
                    over: (p.over)(u(i), v(j)), under: None,
                    air: p.air, thick: p.thick, on: u32::MAX,
                });
            }
        }
        // Rows are worked through from the top, so that one pass carries the weight all the way down.
        let bend = 2e-4 + 0.02 * (1.0 - p.stiff).powi(3);
        for j in 0..rows {
            let wide = (p.wide)(v(j)) / n as f32;
            for i in 0..n {
                let a = g.dot(i, j);
                let mut link = |b: usize, long: f32, soft: f32, push: bool| self.links.push(Link { a: a as u16, b: b as u16, long, soft, push });
                if j > 0 {
                    link(g.dot(i, j - 1), long(i, j) - long(i, j - 1), 0.0, false);
                }
                if j > 1 {
                    link(g.dot(i, j - 2), (long(i, j) - long(i, j - 2)) * 0.97, bend, true);
                }
                let round = |k: usize| i + k < n || (p.sewn)(v(j));
                if round(1) && j >= p.held {
                    link(g.dot(i + 1, j), wide, 0.0, false);
                }
                if round(2) && j >= p.held {
                    link(g.dot(i + 2, j), wide * 2.0 * (0.80 + 0.17 * p.stiff), bend * 2.0, true);
                }
                if j > 0 && round(1) {
                    let up = (p.wide)(v(j - 1)) / n as f32;
                    let tall = long(i, j) - long(i, j - 1);
                    let across = (tall * tall + (wide * 0.5 + up * 0.5).powi(2)).sqrt();
                    link(g.dot(i + 1, j - 1), across, 4e-4, false);
                    self.links.push(Link { a: g.dot(i + 1, j) as u16, b: g.dot(i, j - 1) as u16, long: across, soft: 4e-4, push: false });
                }
            }
        }
        g
    }

    /// Let it fall for so many seconds and keep how it hangs then. Its figure stands as it was built.
    pub fn drape(&mut self, joints: usize, seconds: f32) {
        self.fit(joints, 0.0, seconds, None);
    }
    /// The same after `sewing` seconds without any weight, in which seams pull its pieces together. `skin` is the body to the millimetre.
    pub fn fit(&mut self, joints: usize, sewing: f32, seconds: f32, skin: Option<Skin>) {
        self.settle();
        let still: Figure = vec![[Vec4::X, Vec4::Y, Vec4::Z]; joints];
        let mut w = State::new(self, &still, &Going::default());
        let mut steps = ((sewing + seconds) / STEP) as usize;
        while steps > 0 {
            steps -= 1;
            let sewn = steps as f32 * STEP <= seconds;
            w.weight = sewn as u8 as f32;
            // First it falls through thick air, so that nothing bounces.
            // While seams pull, nothing may swing at all, or the cloth gets into knots.
            w.calm = if !sewn { 700.0 } else if steps as f32 * STEP > 0.3 { if skin.is_some() { 9.0 } else { 4.0 } } else { 20.0 };
            w.step(self, &still, &Going { scale: 1.0, turn: Quat::IDENTITY, ..Default::default() }, false, skin);
        }
        for (d, p) in self.dots.iter_mut().zip(&w.now) {
            d.at = *p;
        }
        self.settle();
    }
    /// Work out what follows from how it lies at rest.
    pub fn settle(&mut self) {
        let at: Vec<Vec3> = self.dots.iter().map(|d| d.at).collect();
        self.back = self.dots.iter().map(|d| frame(&at, d).transpose()).collect();
    }
    /// The same in other measures. `to` only makes it larger or smaller and moves it.
    pub fn moved(mut self, to: Mat4) -> Self {
        let k = to.x_axis.truncate().length();
        for d in &mut self.dots {
            d.at = to.transform_point3(d.at);
            d.thick *= k;
            d.root.1 *= k;
            if d.leash < f32::MAX {
                d.leash *= k;
            }
        }
        for l in &mut self.links {
            l.long *= k;
        }
        for (_, at, r) in self.solids.iter_mut().flat_map(|s| &mut s.ends) {
            *at = to.transform_point3(*at);
            *r *= k;
        }
        self.floor = to.transform_point3(Vec3::Y * self.floor).y;
        self.settle();
        self
    }
    /// Where the bones alone would carry it. For figures at rest and those far away.
    pub fn carried(&self, bones: &mut Figure) {
        let all: Vec<[Vec4; 3]> = self.dots.iter().map(|d| blend(bones, &d.share)).collect();
        bones.extend(all);
    }
}

/// The rows that several joints make together.
fn blend(bones: &[[Vec4; 3]], s: &Share) -> [Vec4; 3] {
    let sum: f32 = s.parts.iter().map(|p| *p as f32).sum();
    let mut m = [Vec4::ZERO; 3];
    for (j, p) in s.joints.iter().zip(s.parts).filter(|(_, p)| *p > 0) {
        let b = &bones[*j as usize];
        for k in 0..3 {
            m[k] += b[k] * (p as f32 / sum);
        }
    }
    m
}
fn apply(m: &[Vec4; 3], p: Vec3) -> Vec3 {
    let p = p.extend(1.0);
    Vec3::new(m[0].dot(p), m[1].dot(p), m[2].dot(p))
}
/// How the cloth lies at a point: along the threads that go around, out of it, and down.
fn frame(at: &[Vec3], d: &Dot) -> Mat3 {
    let [l, r, u, b] = d.near.map(|k| at[k as usize]);
    let down = (b - u).normalize_or(Vec3::NEG_Y);
    let side = r - l;
    let side = (side - down * side.dot(down)).normalize_or(down.any_orthonormal_vector());
    Mat3::from_cols(side, down.cross(side), down)
}

/// How a cloth lies now.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Around the middle of the figure, but with the directions of the world.
    now: Vec<Vec3>,
    speed: Vec<Vec3>,
    /// What the joints were a step ago, and where the figure was.
    solids: Vec<[(Vec3, f32); 2]>,
    held: Vec<Vec3>,
    /// The same as the last step brought them, seen from the figure.
    body: (Vec<[(Vec3, f32); 2]>, Vec<Vec3>),
    last: (Vec3, Quat),
    /// Of two cloths that lie on each other, the nearest point of the other one.
    beside: Vec<u16>,
    time: f32,
    /// How thick the air is. Above the usual only while a cloth is made.
    calm: f32,
    /// How much of its weight it has: none while it is sewn.
    weight: f32,
    /// What the card needs.
    shown: Figure,
}

/// How many times each step is cut.
const CUTS: usize = 5;
/// The fastest turn that cloth feels, in radians a second.
const WHIRL: f32 = 4.5;

impl State {
    fn new(c: &Cloth, bones: &Figure, g: &Going) -> Self {
        let turn = if g.turn.length_squared() > 0.5 { g.turn } else { Quat::IDENTITY };
        let now: Vec<Vec3> = c.dots.iter().map(|d| turn * apply(&blend(bones, &d.share), d.at)).collect();
        let mut s = Self { speed: vec![Vec3::ZERO; now.len()], held: now.clone(), now, last: (g.at, turn), calm: 1.0, weight: 1.0, time: g.seed as f32 * 3.1, ..Default::default() };
        s.solids = s.solids_at(c, bones, turn);
        s.beside = vec![u16::MAX; c.dots.len()];
        for (i, o) in c.dots.iter().enumerate().filter_map(|(i, d)| Some((i, d.over?))) {
            s.beside[i] = o;
            s.beside[o as usize] = i as u16;
        }
        for (i, u) in c.dots.iter().enumerate().filter_map(|(i, d)| Some((i, d.under?))) {
            if s.beside[i] == u16::MAX {
                s.beside[i] = u;
            }
        }
        s.show(c, turn);
        s
    }
    fn solids_at(&self, c: &Cloth, bones: &Figure, turn: Quat) -> Vec<[(Vec3, f32); 2]> {
        c.solids.iter().map(|s| s.ends.map(|(j, at, r)| (turn * apply(&bones[j as usize], at), r))).collect()
    }
    fn show(&mut self, c: &Cloth, turn: Quat) {
        let back = Mat3::from_quat(turn.inverse());
        // Where the lower cloth has come through the upper one, the upper one is drawn outside of it. That changes nothing in how they move.
        let lifted: Vec<Vec3> = self.now.iter().enumerate().map(|(i, p)| {
            let o = self.beside.get(i).copied().unwrap_or(u16::MAX) as usize;
            if c.dots[i].over.is_none() || o >= self.now.len() || c.dots[i].leash == 0.0 {
                return *p;
            }
            let way = frame(&self.now, &c.dots[o]).y_axis;
            let all = c.dots[o].near.map(|k| self.now[k as usize]);
            let high = all.iter().chain([&self.now[o]]).filter(|q| q.distance_squared(*p) < 0.01).map(|q| (*q - *p).dot(way)).fold(f32::MIN, f32::max);
            let up = high + c.dots[i].thick * 0.6;
            // Where one of them is folded over, they don't face the same way.
            if up > 0.0 && up < 0.10 && frame(&self.now, &c.dots[i]).y_axis.dot(way) > 0.1 { *p + way * up } else { *p }
        }).collect();
        let now = &lifted;
        let all = &mut self.shown;
        all.clear();
        all.extend(c.dots.iter().zip(&c.back).zip(now).map(|((d, rest), p)| {
            let m = back * frame(now, d) * *rest;
            let to = back * *p - m * d.at;
            let m = m.transpose();
            [m.x_axis.extend(to.x), m.y_axis.extend(to.y), m.z_axis.extend(to.z)]
        }));
    }

    /// One step of the game. `air` is whether the figure has left the ground.
    fn step(&mut self, c: &Cloth, bones: &Figure, g: &Going, aloft: bool, skin: Option<Skin>) {
        let scale = g.scale.max(1e-3);
        let (old_at, old_turn) = self.last;
        let way = (g.at - old_at) / scale;
        let round = (g.turn * old_turn.inverse()).normalize();
        self.last = (g.at, g.turn);
        self.time += STEP;
        // After a jump to another place everything comes along at once.
        let gone = way.length() > 0.8 || round.w.abs() < 0.9;
        // The air around a body goes along with it, the more the faster it is, or every skirt would stand straight back.
        let pace = way.length() / STEP;
        let felt = if gone { 0.0 } else { (3.2 * (pace / 3.2).tanh()) / pace.max(1e-4) };
        // A turn is felt as it is, a whirl only in part: characters in games turn faster than anybody could.
        let angle = round.w.abs().min(1.0).acos() * 2.0;
        let whirl = angle / STEP;
        let slip = if gone { 1.0 } else { 1.0 - (WHIRL * (whirl / WHIRL).tanh()) / whirl.max(1e-4) };
        let (stay, turned) = (way * felt, Quat::IDENTITY.slerp(round, slip));
        for p in &mut self.now {
            *p = turned * *p - stay;
        }
        if slip > 1e-4 {
            for v in &mut self.speed {
                *v = turned * *v;
            }
        }
        // What is worked out now is seen in the next step, so the body has to be where it will be by then, or knees come through.
        let sewn: Vec<Vec3> = c.dots.iter().map(|d| if d.leash < f32::MAX { apply(&blend(bones, &d.share), d.at) } else { Vec3::ZERO }).collect();
        let body = self.solids_at(c, bones, Quat::IDENTITY);
        let soon = |now: Vec3, old: Option<Vec3>| g.turn * old.filter(|_| !gone).map_or(now, |o| now + (now - o).clamp_length_max(0.06));
        let solids: Vec<[(Vec3, f32); 2]> = body.iter().enumerate().map(|(i, s)| [0, 1].map(|e| (soon(s[e].0, self.body.0.get(i).map(|b| b[e].0)), s[e].1))).collect();
        // Everything is seen from the figure, so what it stood on goes back by as much as the cloth does.
        let from: Vec<[(Vec3, f32); 2]> = if gone { solids.clone() } else { self.solids.iter().map(|s| s.map(|(p, r)| (turned * p - stay, r))).collect() };
        let held: Vec<Vec3> = sewn.iter().enumerate().map(|(i, p)| soon(*p, self.body.1.get(i).copied())).collect();
        self.body = (body, sewn);
        if gone {
            self.held.clone_from(&held);
        } else if slip > 1e-4 {
            for p in &mut self.held {
                *p = turned * *p;
            }
        }
        let floor = if aloft { f32::MIN } else { c.floor + 0.004 };

        let t = self.time;
        let breeze = if skin.is_some() { Vec3::ZERO } else { Vec3::new(0.30, 0.02, -0.16) } * (0.5 + 0.35 * (t * 0.9).sin() + 0.25 * (t * 2.3 + 1.0).sin());
        // Which parts of the body each point can reach in this step, one bit for each.
        let wide: Vec<(Vec3, f32, f32)> = solids.iter().zip(&from).map(|(a, b)| {
            let moved = a[0].0.distance(b[0].0).max(a[1].0.distance(b[1].0));
            let middle = (a[0].0 + a[1].0) * 0.5;
            (middle, a[0].0.distance(middle) + a[0].1.max(a[1].1) + moved, moved)
        }).collect();
        let reach: Vec<u32> = c.dots.iter().zip(&self.now).zip(&self.speed).map(|((d, p), v)| {
            if d.leash == 0.0 {
                return 0;
            }
            let more = 0.03 + d.thick + v.length() * STEP;
            wide.iter().enumerate().fold(0, |bits, (k, (middle, far, moved))| {
                if d.on >> k & 1 == 0 || p.distance_squared(*middle) > (far + more) * (far + more) {
                    return bits;
                }
                let (q, r) = closest(&solids[k], *p);
                bits | ((p.distance_squared(q) < (r + more + moved).powi(2)) as u32) << k
            })
        }).collect();
        let outward: Vec<Vec3> = c.dots.iter().map(|d| frame(&self.now, d).y_axis).collect();

        // While a cloth is made, what lies behind every point is a small flat piece of the body.
        let close: Vec<(Vec3, Vec3)> = skin.map(|f| self.now.iter().enumerate().map(|(i, p)| f(i, *p)).collect()).unwrap_or_default();

        // The other cloth slides along, so look around the point that was the nearest a step ago.
        for i in 0..self.beside.len() {
            let mut best = self.beside[i];
            if best == u16::MAX {
                continue;
            }
            let p = self.now[i];
            let mut far = p.distance_squared(self.now[best as usize]);
            for _ in 0..3 {
                let from = best;
                for k in c.dots[from as usize].near {
                    let d = p.distance_squared(self.now[k as usize]);
                    if d < far {
                        (best, far) = (k, d);
                    }
                }
                if best == from {
                    break;
                }
            }
            self.beside[i] = best;
        }

        let h = STEP / CUTS as f32;
        let (still, slow) = ((-0.35 * self.calm * h).exp(), 1.0 - (-9.0 * h).exp());
        let mut old = self.now.clone();
        for cut in 1..=CUTS {
            let k = cut as f32 / CUTS as f32;
            old.copy_from_slice(&self.now);
            for (i, d) in c.dots.iter().enumerate() {
                if d.leash == 0.0 {
                    self.now[i] = (self.held[i] - stay).lerp(held[i], k);
                    continue;
                }
                let v = &mut self.speed[i];
                let wind = breeze * (1.0 + 0.5 * (t * 2.7 + self.now[i].x * 5.0 + self.now[i].y * 3.0).sin()) - *v;
                let push = wind.dot(outward[i]);
                let most = 0.5 / h;
                *v += (Vec3::NEG_Y * 9.81 * self.weight + outward[i] * push * (d.air * push.abs()).min(most) + wind * d.air * 0.05) * h;
                *v *= still;
                self.now[i] += *v * h;
            }
            let now = &mut self.now;
            for l in &c.links {
                let (a, b) = (l.a as usize, l.b as usize);
                let (wa, wb) = ((c.dots[a].leash != 0.0) as u32 as f32, (c.dots[b].leash != 0.0) as u32 as f32);
                let d = now[b] - now[a];
                let far = d.length();
                if wa + wb == 0.0 || l.push && far >= l.long || far < 1e-7 {
                    continue;
                }
                let by = d * ((far - l.long) / (far * (wa + wb + l.soft / (h * h))));
                now[a] += by * wa;
                now[b] -= by * wb;
            }
            for (i, d) in c.dots.iter().enumerate() {
                if d.leash == 0.0 {
                    continue;
                }
                let mut p = now[i];
                let root = now[d.root.0 as usize];
                let hang = p - root;
                if hang.length_squared() > d.root.1 * d.root.1 {
                    p = root + hang.normalize() * d.root.1;
                }
                if d.leash < f32::MAX {
                    let home = (self.held[i] - stay).lerp(held[i], k);
                    let off = p - home;
                    if off.length_squared() > d.leash * d.leash {
                        p = home + off.normalize() * d.leash;
                    }
                }
                if self.beside[i] != u16::MAX {
                    // Each stays on its own side of the other. Where one of them is folded over, sides mean nothing.
                    let (o, outer) = (self.beside[i] as usize, d.over.is_some());
                    let way = if outer { outward[o] } else { -outward[o] };
                    let off = p - now[o];
                    let deep = d.thick.max(c.dots[o].thick) - off.dot(way);
                    // Beyond its edge the other one is not there.
                    let edge = c.dots[o].near.contains(&(o as u16));
                    if deep > 0.0 && deep < 0.14 && off.length_squared() < 0.02 && (outer || !edge) && outward[i].dot(outward[o]) > 0.2 {
                        // They stop each other, and part slowly where they are inside each other, which gives neither any speed.
                        let nearer = -((p - old[i]) - (now[o] - old[o])).dot(way);
                        let stop = nearer.clamp(0.0, deep);
                        let part = ((deep - stop) * 0.25).min(0.0012);
                        let own = if c.dots[o].leash != 0.0 { 0.5 } else { 1.0 };
                        p += way * (stop + part) * own;
                        old[i] += way * part * own;
                        now[o] -= way * (stop + part) * (1.0 - own);
                        old[o] -= way * part * (1.0 - own);
                    }
                }
                let mut bits = reach[i];
                while bits != 0 {
                    let s = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let at = |e: usize| { let (a, b) = (from[s][e], solids[s][e]); (a.0.lerp(b.0, k), b.1) };
                    if c.solids[s].beside {
                        // What is further out than a hand stays there, and the rest gives way little by little.
                        let (q, r) = closest(&[at(0), at(1)], p);
                        let out = Vec3::new(q.x, 0.0, q.z).normalize_or_zero();
                        let room = (q - p).dot(out);
                        if room > 0.0 && p.distance_squared(q) < (r + d.thick).powi(2) {
                            p -= out * (r + d.thick - room).clamp(0.0, 0.0015);
                        }
                        continue;
                    }
                    let (q, r) = closest(&[at(0), at(1)], p);
                    let (off, r) = (p - q, r + d.thick);
                    let far = off.length_squared();
                    if far < r * r {
                        let n = off * far.max(1e-12).sqrt().recip();
                        let to = q + n * r;
                        // Skin holds on to what slides over it.
                        let skin = (solids[s][0].0 - from[s][0].0) / CUTS as f32;
                        let slid = to - old[i] - skin;
                        p = to - (slid - n * slid.dot(n)) * 0.25;
                    }
                }
                if let Some((q, n)) = close.get(i) {
                    let deep = d.thick - (p - *q).dot(*n);
                    if deep > 0.0 {
                        p += *n * deep;
                        let slid = p - old[i];
                        p -= (slid - *n * slid.dot(*n)) * 0.3;
                    }
                }
                let low = floor + d.thick * 0.5;
                if p.y < low {
                    // What lies on the ground stays there until it is pulled.
                    let slid = p - old[i];
                    p = Vec3::new(p.x - slid.x * 0.5, low, p.z - slid.z * 0.5);
                }
                now[i] = p;
            }
            for i in 0..now.len() {
                let d = &c.dots[i];
                let mut v = (now[i] - old[i]) / h;
                if d.leash != 0.0 {
                    // Threads rub against each other: neighbours end up going nearly the same way.
                    let [l, r, u, b] = d.near.map(|k| self.speed[k as usize]);
                    v += ((l + r + u + b) * 0.25 - v) * slow;
                }
                self.speed[i] = v.clamp_length_max(14.0);
            }
        }
        self.solids = solids;
        self.held = held;
        self.show(c, g.turn);
    }
}

/// A cloth on a figure. Every step is worked out on another thread while the game goes on, and is there for the next one.
#[derive(Debug, Default)]
pub struct Worn {
    state: Option<State>,
    away: Option<mpsc::Receiver<State>>,
    /// A step ago and now.
    shown: [Figure; 2],
}
/// A copy begins anew from how the cloth hangs at rest.
impl Clone for Worn {
    fn clone(&self) -> Self {
        Self::default()
    }
}
type Work = Box<dyn FnOnce() + Send>;
/// A few threads for all cloth of the game. They sleep while there is none.
fn send(work: Work) {
    static DESK: OnceLock<mpsc::Sender<Work>> = OnceLock::new();
    let desk = DESK.get_or_init(|| {
        let (to, from) = mpsc::channel::<Work>();
        let from = Arc::new(Mutex::new(from));
        let count = std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 4);
        for _ in 0..count {
            let from = from.clone();
            let _ = std::thread::Builder::new().name("cloth".into()).spawn(move || {
                loop {
                    let Ok(next) = from.lock().map(|f| f.recv()) else { return };
                    let Ok(work) = next else { return };
                    work();
                }
            });
        }
        to
    });
    let _ = desk.send(work);
}
impl Worn {
    /// One step of the game. `bones` are the joints of the figure without those of the cloth.
    pub fn step(&mut self, c: &Arc<Cloth>, bones: Figure, g: &Going) {
        if let Some(s) = self.away.take() {
            self.state = s.recv().ok();
        }
        // On the page for characters somebody can change clothes while they move.
        if self.state.as_ref().is_none_or(|s| s.now.len() != c.dots.len()) {
            let s = State::new(c, &bones, g);
            self.shown = [s.shown.clone(), s.shown.clone()];
            self.state = Some(s);
        }
        let Some(mut state) = self.state.take() else { return };
        self.shown.swap(0, 1);
        std::mem::swap(&mut self.shown[1], &mut state.shown);
        let (to, from) = mpsc::sync_channel(1);
        let (c, g) = (c.clone(), g.clone());
        send(Box::new(move || {
            state.step(&c, &bones, &g, g.air.is_some(), None);
            let _ = to.send(state);
        }));
        self.away = Some(from);
    }
    /// Add its joints behind those of the bones. `t` goes from the last step (0) to this one (1).
    pub fn show(&self, c: &Cloth, bones: &mut Figure, t: f32) {
        let [a, b] = &self.shown;
        if a.len() != c.dots.len() || b.len() != a.len() {
            return c.carried(bones);
        }
        bones.extend(a.iter().zip(b).map(|(a, b)| [a[0].lerp(b[0], t), a[1].lerp(b[1], t), a[2].lerp(b[2], t)]));
    }
}

/// The nearest place inside a stick, and how thick it is there.
fn closest(s: &[(Vec3, f32); 2], p: Vec3) -> (Vec3, f32) {
    let way = s[1].0 - s[0].0;
    let t = ((p - s[0].0).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (s[0].0 + way * t, s[0].1 + (s[1].1 - s[0].1) * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skirt around two legs, 0.9 m long.
    fn skirt(around: usize, down: usize) -> Cloth {
        let mut c = Cloth { floor: 0.0, ..Default::default() };
        c.solids.push(Solid { ends: [(0, Vec3::new(0.0, 1.05, 0.0), 0.10), (0, Vec3::new(0.0, 0.92, 0.0), 0.13)], beside: false });
        for x in [-0.08, 0.08] {
            c.solids.push(Solid { ends: [(1, Vec3::new(x, 0.9, 0.0), 0.08), (1, Vec3::new(x, 0.1, 0.0), 0.045)], beside: false });
        }
        let round = std::f32::consts::TAU;
        c.add(&Panel {
            around, down, at: &|u, v| Vec3::new((u * round).sin() * (0.13 + 0.25 * v), 1.0 - 0.85 * v, (u * round).cos() * (0.13 + 0.25 * v)),
            wide: &|v| round * (0.13 + 0.3 * v), long: &|_, v| v * 0.9, sewn: &|_| true, share: &|_, _| vec![(0, 1.0)], held: 1, stiff: 0.5, air: 4.0, thick: 0.006, over: &|_, _| None,
        });
        c.drape(2, 1.0);
        c
    }
    fn still() -> Figure {
        vec![[Vec4::X, Vec4::Y, Vec4::Z]; 2]
    }
    /// A second of walking, stopping and whirling around.
    fn dance(c: &Cloth, seconds: f32) -> State {
        let mut g = Going { scale: 1.0, turn: Quat::IDENTITY, ..Default::default() };
        let mut s = State::new(c, &still(), &g);
        for i in 0..(seconds / STEP) as usize {
            let t = i as f32 * STEP;
            g.at.z += if t < 0.5 { 4.0 * STEP } else { 0.0 };
            g.turn = Quat::from_rotation_y((t * 9.0).sin() * 2.0);
            let leg = Mat4::from_translation(Vec3::Y * 0.9) * Mat4::from_rotation_x((t * 9.0).sin() * 0.6) * Mat4::from_translation(Vec3::NEG_Y * 0.9);
            let rows = leg.transpose();
            let bones = vec![still()[0], [rows.x_axis, rows.y_axis, rows.z_axis]];
            s.step(c, &bones, &g, false, None);
        }
        s
    }

    #[test]
    fn a_skirt_stays_whole_while_its_wearer_whirls() {
        let c = skirt(48, 16);
        let s = dance(&c, 2.0);
        assert!(s.now.iter().all(|p| p.is_finite()));
        // Threads hardly give way, and nothing ends up inside the body or the ground.
        let worst = c.links.iter().filter(|l| !l.push && l.soft == 0.0).map(|l| s.now[l.a as usize].distance(s.now[l.b as usize]) / l.long).fold(0.0, f32::max);
        assert!(worst < 1.35, "{worst}");
        let deep = s.now.iter().zip(&c.dots).filter(|(_, d)| d.leash != 0.0).flat_map(|(p, _)| s.solids.iter().map(move |b| { let (q, r) = closest(b, *p); r - p.distance(q) })).fold(0.0, f32::max);
        assert!(deep < 0.02, "{deep}");
        assert!(s.now.iter().all(|p| p.y > -0.001));
    }
    #[test]
    fn it_hangs_still_and_falls_the_same_way_each_time() {
        let c = skirt(36, 12);
        assert!(c.dots.iter().zip(&skirt(36, 12).dots).all(|(a, b)| a.at == b.at));
        let (a, b) = (dance(&c, 0.5), dance(&c, 0.5));
        assert!(a.now.iter().zip(&b.now).all(|(a, b)| a == b));
        // At rest only the breeze moves it.
        let g = Going { scale: 1.0, turn: Quat::IDENTITY, ..Default::default() };
        let mut s = State::new(&c, &still(), &g);
        for _ in 0..240 {
            s.step(&c, &still(), &g, false, None);
        }
        let most = s.speed.iter().map(|v| v.length()).fold(0.0, f32::max);
        assert!(most < 0.5, "{most}");
        // Carried by its bones alone it has its shape as well.
        let mut f = still();
        c.carried(&mut f);
        assert_eq!(f.len(), 2 + c.dots.len());
    }
    /// What a skirt costs: `cargo test --profile fast -p railshot cloth_costs -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn cloth_costs() {
        for (around, down) in [(100, 54), (72, 40), (48, 26)] {
            let c = skirt(around, down);
            let t = std::time::Instant::now();
            dance(&c, 2.0);
            println!("{} points: {:.2} ms a step", c.dots.len(), t.elapsed().as_secs_f32() * 1000.0 * STEP / 2.0);
        }
    }
}
