//! Puts on what was cut and sewn in `tailor`: the pieces are laid around her, their seams pull them together, and then the cloth falls.
//! That happens on the body as it was drawn, once for each outfit. Every build and height gets the same folds in its own measures.

use super::*;
use crate::cloth::{Cloth, Dot, Link, Solid};
use crate::rig::Share;
use crate::surface::Fabric;
use crate::tailor::cut::{self, Cut, Net};
use crate::tailor::{Garment, Kind, On, Pattern, Stuff};
use std::sync::{Arc, Mutex};

/// The legs part here.
const CROTCH: f32 = 0.80;
const SHOULDER: f32 = 1.26;

/// The body as the cloth feels it, where it was drawn: round shapes with the bones that move them.
enum Part {
    /// Upright: height, middle, half width and half depth.
    Column(Vec<[f32; 5]>),
    Cone([(Vec3, f32); 2]),
}
/// Numbers of the parts: trunk, legs, neck, then four for each arm and one for each foot.
const LEFT_LEG: usize = 1;
const RIGHT_LEG: usize = 2;
const NECK_PART: usize = 3;
const ARMS_FROM: usize = 4;
const FEET: usize = 14;

struct Body {
    parts: Vec<Part>,
    bones: Vec<[u16; 7]>,
    trunk: [u16; 5],
}

impl Part {
    fn row(rows: &[[f32; 5]], y: f32) -> [f32; 5] {
        let i = rows.partition_point(|r| r[0] < y).clamp(1, rows.len() - 1);
        let (a, b) = (rows[i - 1], rows[i]);
        let t = ((y - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
        std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
    }
    /// How far outside a place is, and the way out. Nothing where the part doesn't reach.
    fn near(&self, p: Vec3) -> Option<(f32, Vec3)> {
        match self {
            Self::Column(rows) => {
                if p.y < rows[0][0] || p.y > rows[rows.len() - 1][0] {
                    return None;
                }
                let f = |y: f32| {
                    let [_, x, z, rx, rz] = Self::row(rows, y);
                    let (dx, dz) = ((p.x - x) / rx, (p.z - z) / rz);
                    ((dx * dx + dz * dz).sqrt().max(1e-3), dx / rx, dz / rz)
                };
                let (l, gx, gz) = f(p.y);
                let slope = (f(p.y + 0.006).0 - f(p.y - 0.006).0) / 0.012;
                let n = vec3(gx / l, slope, gz / l);
                let k = n.length().max(1e-3);
                Some(((l - 1.0) / k, n / k))
            }
            Self::Cone([(a, ra), (b, rb)]) => {
                let way = *b - *a;
                let t = ((p - *a).dot(way) / way.length_squared()).clamp(0.0, 1.0);
                let off = p - (*a + way * t);
                let far = off.length().max(1e-5);
                Some((far - (ra + (rb - ra) * t), off / far))
            }
        }
    }
}

impl Body {
    fn new(d: &Doll) -> Self {
        let f = |n: &str| d.find(n);
        let mut trunk: Vec<[f32; 5]> = vec![[CROTCH - 0.005, 0.0, -0.002, 0.139, 0.085], [0.83, 0.0, -0.003, 0.139, 0.090], [0.88, 0.0, -0.004, 0.139, 0.104]];
        trunk.extend((0..=42).map(|i| { let y = 0.93 + i as f32 * 0.01; let [x, z, m] = torso(y); [y, 0.0, m, x, z] }));
        let mut parts = vec![Part::Column(trunk)];
        for s in [1.0, -1.0] {
            let rows = [
                (0.045, -0.010, 0.009, 0.029, 0.038), (0.13, -0.012, 0.008, 0.029, 0.034), (0.20, -0.011, 0.008, 0.035, 0.041), (0.28, -0.009, 0.007, 0.042, 0.050), (0.38, -0.006, 0.006, 0.045, 0.054), (0.44, 0.003, 0.005, 0.044, 0.050),
                (0.485, 0.008, 0.005, 0.046, 0.052), (0.53, 0.007, 0.004, 0.047, 0.053), (0.60, 0.004, 0.003, 0.053, 0.059), (0.72, 0.002, 0.0, 0.062, 0.071), (0.815, -0.002, -0.004, 0.067, 0.083), (0.87, -0.004, -0.007, 0.066, 0.088),
            ];
            parts.push(Part::Column(rows.iter().map(|(y, z, x, rx, rz)| [*y, s * (0.077 + x), *z, *rx, *rz]).collect()));
        }
        parts.push(Part::Cone([(vec3(0.0, 1.33, -0.014), 0.050), (vec3(0.0, 1.42, -0.010), 0.043)]));
        for s in [1.0, -1.0] {
            let line = [(vec3(s * 0.108, 1.293, -0.011), 0.042), (arm(s, 0.012), 0.0435), (arm(s, 0.13), 0.0350), (arm(s, 0.25), 0.0292), (arm(s, 0.445), 0.0205), (arm(s, 0.60), 0.0240)];
            // The shoulder and the upper arm are one part, so that there are four.
            parts.push(Part::Cone([line[0], line[1]]));
            parts.extend(line[1..].windows(2).map(|w| Part::Cone([w[0], w[1]])));
        }
        for s in [1.0, -1.0] {
            parts.push(Part::Cone([(vec3(s * 0.085, 0.045, -0.035), 0.042), (vec3(s * 0.092, 0.024, 0.135), 0.026)]));
        }
        let side = |s: &str| ["Shoulder", "UpperArm", "LowerArm", "UpperLeg", "LowerLeg", "Foot", "Toes"].map(|n| f(&format!("{s}{n}")));
        Self { parts, bones: vec![side("Left"), side("Right")], trunk: [f("Hips"), f("Spine"), f("Chest"), f("Neck"), f("Hips")] }
    }
    /// The nearest surface: how far outside, the way out, and which part.
    fn near(&self, p: Vec3, skip: u32) -> (f32, Vec3, usize) {
        let mut best = (f32::MAX, Vec3::Y, 0);
        for (i, q) in self.parts.iter().enumerate().filter(|(i, _)| skip >> i & 1 == 0) {
            if let Some((far, n)) = q.near(p) && far < best.0 {
                best = (far, n, i);
            }
        }
        best
    }
    /// The bones of a part at a place beside it.
    fn bones_at(&self, part: usize, p: Vec3, out: &mut Weights, k: f32) {
        let mut add = |b: u16, w: f32| if w > 0.0 { match out.iter_mut().find(|o| o.0 == b) { Some(o) => o.1 += w * k, None => out.push((b, w * k)) } };
        let [hips, spine, chest, neck, _] = self.trunk;
        match part {
            0 => {
                let (c, h) = (smooth(1.085, 1.165, p.y), smooth(1.075, 1.020, p.y));
                let side = smooth(-0.05, 0.05, p.x);
                let low = h * smooth(0.95, 0.83, p.y) * 0.75;
                add(chest, c); add(spine, (1.0 - c) * (1.0 - h)); add(hips, (1.0 - c) * h - low);
                add(self.bones[0][3], low * side); add(self.bones[1][3], low * (1.0 - side));
            }
            LEFT_LEG | RIGHT_LEG => {
                let [_, _, _, thigh, shin, foot, _] = self.bones[part - LEFT_LEG];
                let (h, s, f) = (smooth(0.84, 0.92, p.y) * 0.6, smooth(0.535, 0.435, p.y), smooth(0.14, 0.06, p.y) * 0.7);
                add(hips, h); add(thigh, (1.0 - h) * (1.0 - s)); add(shin, s * (1.0 - f)); add(foot, s * f);
            }
            NECK_PART => { let k = smooth(1.335, 1.385, p.y); add(neck, k); add(chest, 1.0 - k); }
            _ if part >= FEET => { let [.., foot, toes] = self.bones[part - FEET]; let k = smooth(0.06, 0.10, p.z); add(foot, 1.0 - k); add(toes, k); }
            _ => {
                let s = if part < ARMS_FROM + 5 { 0 } else { 1 };
                let [shoulder, upper, lower, ..] = self.bones[s];
                let sign = [1.0, -1.0][s];
                let far = (p - arm(sign, 0.0)).dot(vec3(sign * ARM.x, ARM.y, 0.0));
                let (c, sh, lo) = (smooth(-0.010, -0.060, far) * 0.6, smooth(0.050, -0.020, far), smooth(0.200, 0.300, far));
                add(chest, c); add(shoulder, (1.0 - c) * sh); add(upper, (1.0 - c) * (1.0 - sh) * (1.0 - lo)); add(lower, lo);
            }
        }
    }
    /// What carries a place beside the body.
    fn carry(&self, p: Vec3, skip: u32) -> Weights {
        let least = self.near(p, skip).0;
        let mut all = vec![];
        for (i, q) in self.parts.iter().enumerate().filter(|(i, _)| skip >> i & 1 == 0) {
            if let Some((far, _)) = q.near(p) {
                let w = (-(far - least) / 0.012).exp();
                if w > 0.02 {
                    self.bones_at(i, p, &mut all, w);
                }
            }
        }
        all
    }
}

/// How long the way around the body is for the cloth at every centimetre of height, or of an arm.
struct Rings {
    torso: Vec<f32>,
    arm: Vec<f32>,
    leg: Vec<f32>,
}
fn girth(x: f32, z: f32) -> f32 {
    // Ramanujan's rule for the way around an ellipse.
    PI * (3.0 * (x + z) - ((3.0 * x + z) * (x + 3.0 * z)).sqrt())
}
/// The trunk below its narrow top, where cloth starts as a wide ring.
fn trunk(y: f32) -> [f32; 3] {
    let y = y.min(SHOULDER);
    if y > 0.93 { torso(y) } else { [0.139, 0.118 - 0.033 * smooth(0.93, 0.80, y), -0.003] }
}
fn arm_radius(far: f32) -> f32 {
    curve(&[(0.0, 0.0435), (0.13, 0.0350), (0.25, 0.0295), (0.45, 0.0215)], far)
}
impl Rings {
    fn new() -> Self {
        Self { torso: vec![0.0; 160], arm: vec![0.0; 90], leg: vec![0.0; 100] }
    }
    fn at(all: &[f32], y: f32) -> f32 {
        let t = (y * 100.0).clamp(0.0, all.len() as f32 - 1.001);
        let i = t as usize;
        all[i] + (all[i + 1] - all[i]) * t.fract()
    }
    /// Make room for one more layer, `out` metres from the body.
    fn widen(&mut self, cuts: &[Cut], layer: u8, out: f32) {
        let mine = || cuts.iter().filter(move |c| c.layer == layer);
        let sum = |on: &dyn Fn(&Cut) -> bool, y: f32| mine().filter(|c| on(c)).filter_map(|c| c.row(y)).map(|(l, h)| h - l).sum::<f32>();
        let soft = |all: Vec<f32>| -> Vec<f32> { (0..all.len()).map(|i| { let (a, b) = (i.saturating_sub(4), (i + 5).min(all.len())); all[a..b].iter().sum::<f32>() / (b - a) as f32 }).collect() };
        let torso = soft((0..self.torso.len()).map(|i| {
            let y = i as f32 * 0.01;
            let [x, z, _] = trunk(y);
            let wide = sum(&|c| c.spread > 359.0 && (c.on == On::Torso || c.on == On::Legs && y >= CROTCH), y);
            let part = mine().filter(|c| c.on == On::Torso && c.spread <= 359.0).filter_map(|c| c.row(y).map(|(l, h)| (h - l) * 360.0 / c.spread)).fold(0.0, f32::max);
            girth(x + out, z + out).max(wide).max(part)
        }).collect());
        let arm = soft((0..self.arm.len()).map(|i| {
            let far = i as f32 * 0.01 - 0.15;
            ((arm_radius(far) + out) * TAU).max(sum(&|c| c.on == On::Arms && !c.right, -far))
        }).collect());
        let leg = soft((0..self.leg.len()).map(|i| {
            let y = i as f32 * 0.01;
            let r = curve(&[(0.05, 0.036), (0.38, 0.050), (0.60, 0.056), (0.81, 0.076)], y);
            ((r + out) * TAU).max(sum(&|c| c.on == On::Legs && !c.right, y))
        }).collect());
        // What hangs lowest in the middle of a round hem goes straight down from where the cloth is wide.
        let hang = |mut all: Vec<f32>, down: bool| -> Vec<f32> {
            let n = all.len();
            for i in 1..n {
                let (i, from) = if down { (n - 1 - i, n - i) } else { (i, i - 1) };
                all[i] = all[i].max(all[from] - 0.008);
            }
            all
        };
        let (torso, arm, leg) = (hang(torso, true), hang(arm, false), hang(leg, true));
        for (to, new) in [(&mut self.torso, torso), (&mut self.arm, arm), (&mut self.leg, leg)] {
            for (a, b) in to.iter_mut().zip(new) {
                *a = (*a + 0.012 * TAU).max(b);
            }
        }
    }
    /// Where a place of a piece begins. x goes towards her left on the trunk, to the front on her arms and outwards on her legs.
    fn place(&self, c: &Cut, p: Vec2) -> Vec3 {
        let s = if c.right { -1.0 } else { 1.0 };
        let way = if c.turn.abs() <= 90.0 { 1.0 } else { -1.0 };
        let turn = c.turn.to_radians();
        let on_trunk = || {
            let round = Self::at(&self.torso, p.y);
            let [x, z, m] = trunk(p.y);
            let k = round / girth(x, z);
            let a = turn + way * p.x / round * TAU;
            vec3(a.sin() * x * k, p.y, m + a.cos() * z * k)
        };
        match c.on {
            On::Torso => on_trunk(),
            On::Legs if p.y >= CROTCH => on_trunk(),
            On::Legs => {
                let (l, h) = c.row(p.y).unwrap_or((p.x - 0.01, p.x + 0.01));
                // From the inside of the leg to its outside.
                let t = ((p.x - l) / (h - l).max(1e-4)).clamp(0.0, 1.0);
                let t = if c.right { t } else { 1.0 - t };
                let a = (t - 0.5) * PI * if c.right { -1.0 } else { 1.0 };
                let r = Self::at(&self.leg, p.y) / TAU;
                // The side of the outline with the larger x is the outer one on her left, and the lower one on her right.
                let x = s * 0.080 - a.sin() * r;
                vec3(x, p.y, -0.002 + way * a.cos() * r)
            }
            On::Arms => {
                let far = -p.y;
                let round = Self::at(&self.arm, far + 0.15);
                let a = s * turn + s * p.x / round * TAU;
                let out = vec3(s * 0.8192, 0.5736, 0.0);
                arm(s, far) + (out * a.cos() + Vec3::Z * a.sin()) * (round / TAU)
            }
        }
    }
}

/// An outfit that hangs on the body as it was drawn.
pub struct Hung {
    nets: Vec<Net>,
    /// The first point of each garment.
    firsts: Vec<usize>,
    cloth: Cloth,
    /// The links of the flat cloth, each as long as it was cut.
    far: Vec<f32>,
    pub facts: Facts,
}
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub points: usize,
    pub free: usize,
    pub seams: Vec<(String, f32, f32)>,
    /// How many of a hundred threads are stretched by more than 4 of a hundred, by piece.
    pub tight: Vec<(String, f32)>,
    pub lowest: Vec<(String, f32)>,
    /// How far the worst point lies inside the body.
    pub deep: f32,
}
use std::collections::BTreeMap;

/// Which solids of the moving body a point touches. They stand in this order in `solids`.
const ALL_BUT_SLEEVES: u32 = 0xfff | 0b11 << 16;
fn touches(c: &Cut) -> u32 {
    match c.on {
        On::Torso => ALL_BUT_SLEEVES,
        // Each leg of trousers only knows its own leg, and the trunk.
        On::Legs => 0b11 | if c.right { 0b111 << 7 } else { 0b111 << 2 },
        On::Arms => if c.right { 0b11 << 14 } else { 0b11 << 12 },
    }
}

/// Lay out, sew and let fall. The same outfit is only worked out once.
pub(super) fn fall(d: &Doll, worn: &[(String, Garment)]) -> Result<Arc<Hung>, String> {
    static KEPT: Mutex<Vec<(String, Arc<Hung>)>> = Mutex::new(vec![]);
    // Another colour hangs in the same folds.
    let mut plain = worn.to_vec();
    for f in plain.iter_mut().flat_map(|w| w.1.fabrics.values_mut()) {
        (f.color, f.second) = (crate::scene::Rgb([0; 3]), crate::scene::Rgb([0; 3]));
    }
    let key = serde_json::to_string(&plain).map_err(|e| e.to_string())?;
    if let Some(h) = KEPT.lock().map_err(|e| e.to_string())?.iter().find(|k| k.0 == key) {
        return Ok(h.1.clone());
    }
    let made = Arc::new(fit(d, worn, 0.9, 2.2)?);
    let mut all = KEPT.lock().map_err(|e| e.to_string())?;
    if all.len() >= 24 {
        all.remove(0);
    }
    all.push((key, made.clone()));
    Ok(made)
}
/// The same without a figure, for what there is to say about it.
pub fn laid(worn: &[(String, Garment)]) -> Result<Arc<Hung>, String> {
    let mut d = Doll::new();
    skeleton(&mut d);
    fall(&d, worn)
}
fn fit(d: &Doll, worn: &[(String, Garment)], sewing: f32, seconds: f32) -> Result<Hung, String> {
    let body = Body::new(d);
    let mut rings = Rings::new();
    let (mut nets, mut firsts, mut cloth, mut far, mut skips, mut ranks) = (vec![], vec![], Cloth::default(), vec![], vec![], vec![]);
    let (mut facts, mut rank) = (Facts::default(), 0u8);
    for (name, g) in worn {
        let say = |e: String| format!("the garment '{name}': {e}");
        let cuts = cut::pieces(g).map_err(say)?;
        let most = cuts.iter().map(|c| c.layer).max().unwrap_or(0);
        // Every layer begins outside of the one below it.
        let rooms: Vec<Rings> = (0..=most).map(|l| {
            rings.widen(&cuts, l, 0.012 + 0.012 * (rank + l) as f32);
            Rings { torso: rings.torso.clone(), arm: rings.arm.clone(), leg: rings.leg.clone() }
        }).collect();
        let net = cut::sew(g, cuts, &|c, p| rooms[c.layer as usize].place(c, p)).map_err(say)?;
        let first = cloth.dots.len();
        add(&mut cloth, &mut far, &mut skips, &mut ranks, g, &net, rank, &body).map_err(say)?;
        facts.seams.extend(net.seams.iter().cloned());
        firsts.push(first);
        nets.push(net);
        rank += most + 1;
    }
    if cloth.dots.len() > 9000 {
        return Err(format!("everything together has {} points, and 9000 is the limit. Raise 'fine' in the garments", cloth.dots.len()));
    }
    tuck(&mut cloth, &ranks, &skips, &body);
    lie_over(&mut cloth, &ranks);
    hang_from(&mut cloth);
    let skin = |i: usize, p: Vec3| { let (far, n, _) = body.near(p, skips[i]); (p - n * far, n) };
    cloth.fit(d.bones.len(), sewing, seconds, Some(&skin));
    neighbours(&mut cloth, &nets, &firsts);

    // What lies close to the body is carried by its bones from now on, which costs nothing. The rest stays free.
    let mut free = vec![f32::MAX; cloth.dots.len()];
    let mut sides: Vec<Vec<usize>> = vec![vec![]; cloth.dots.len()];
    for l in cloth.links.iter().filter(|l| !l.push) {
        sides[l.a as usize].push(l.b as usize);
        sides[l.b as usize].push(l.a as usize);
    }
    for (net, first) in nets.iter().zip(&firsts) {
        for (c, _, id) in &net.corners {
            let (c, i) = (&net.cuts[*c], first + *id as usize);
            let (p, thick) = (cloth.dots[i].at, cloth.dots[i].thick);
            let (out, n, part) = body.near(p, skips[i]);
            let room = (out - thick - 0.004).max(0.0);
            let leash = if c.loose {
                if n.y > 0.55 && room < 0.004 && part != 0 || p.y > 1.30 && room < 0.004 { 0.0 } else { f32::MAX }
            } else {
                let low = if c.on == On::Torso { smooth(0.955, 0.86, p.y) } else { 0.0 };
                let l = room * 1.2 + low * 0.5;
                if l > 0.16 { f32::MAX } else { l }
            };
            free[i] = free[i].min(leash);
        }
    }
    let held: Vec<bool> = cloth.dots.iter().map(|d| d.leash == 0.0).collect();
    for i in 0..free.len() {
        if held[i] { free[i] = 0.0; }
    }
    // No hard border between what is held and what hangs.
    for _ in 0..3 {
        let old = free.clone();
        for i in 0..free.len() {
            if let Some(least) = sides[i].iter().map(|k| old[*k]).reduce(f32::min) && old[i] > 0.0 {
                free[i] = old[i].min(least + 0.03 + 0.5 * smooth(0.95, 0.85, cloth.dots[i].at.y));
                if free[i] > 0.3 { free[i] = old[i]; }
            }
        }
    }
    let mut carry: Vec<Weights> = cloth.dots.iter().zip(&skips).map(|(d, skip)| body.carry(d.at, *skip)).collect();
    for round in 0..14 {
        let old = carry.clone();
        for i in 0..carry.len() {
            // What lies on the body moves exactly as the skin does, as near as one can get.
            if sides[i].is_empty() || round > 1 && free[i] < 0.01 { continue; }
            let k = 0.5 / sides[i].len() as f32;
            let mut all: Weights = old[i].iter().map(|w| (w.0, w.1 * 0.5)).collect();
            for (b, w) in sides[i].iter().flat_map(|s| &old[*s]) {
                match all.iter_mut().find(|o| o.0 == *b) { Some(o) => o.1 += w * k, None => all.push((*b, w * k)) }
            }
            carry[i] = all;
        }
    }
    for ((d, free), who) in cloth.dots.iter_mut().zip(&free).zip(carry) {
        (d.leash, d.share) = (*free, Share::new(who));
    }

    facts.points = cloth.dots.len();
    facts.free = free.iter().filter(|f| **f > 0.0).count();
    facts.deep = cloth.dots.iter().zip(&skips).map(|(d, s)| -body.near(d.at, *s).0).fold(0.0, f32::max);
    for (net, first) in nets.iter().zip(&firsts) {
        let mut all: BTreeMap<&str, (usize, usize, f32)> = BTreeMap::new();
        for t in &net.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (net.corners[a as usize], net.corners[b as usize]);
                let long = a.1.distance(b.1);
                let now = cloth.dots[first + a.2 as usize].at.distance(cloth.dots[first + b.2 as usize].at);
                let e = all.entry(&net.cuts[a.0].name).or_insert((0, 0, f32::MAX));
                e.0 += 1;
                e.1 += (now > long * 1.08 + 0.0005) as usize;
                e.2 = e.2.min(cloth.dots[first + a.2 as usize].at.y);
            }
        }
        for (n, (sum, tight, low)) in all {
            facts.tight.push((n.into(), tight as f32 / sum as f32 * 100.0));
            facts.lowest.push((n.into(), low));
        }
    }
    let thin = |n: usize, c: &Cut| worn[n].1.stuff(c.fabric.as_deref()).kind == Kind::Chiffon;
    let gone = tucked_in(&mut cloth, &nets, &firsts, &ranks, &thin, &|i, p| { let (out, n, _) = body.near(p, skips[i]); p - n * (out - 0.0015) });
    for (net, first) in nets.iter_mut().zip(&firsts) {
        let id: Vec<usize> = net.corners.iter().map(|c| first + c.2 as usize).collect();
        net.triangles.retain(|t| !t.iter().all(|k| gone[id[*k as usize]]));
    }
    Ok(Hung { nets, firsts, cloth, far, facts })
}

/// One garment becomes points and threads.
#[allow(clippy::too_many_arguments)]
fn add(cloth: &mut Cloth, far: &mut Vec<f32>, skips: &mut Vec<u32>, ranks: &mut Vec<u8>, g: &Garment, net: &Net, rank: u8, body: &Body) -> Result<(), String> {
    let first = cloth.dots.len();
    let n = net.points.len();
    let stuff: Vec<Stuff> = net.cuts.iter().map(|c| g.stuff(c.fabric.as_deref())).collect();
    // Each point belongs to one piece or, at a seam, to several.
    let (mut on, mut skip, mut low, mut high, mut nature) = (vec![0u32; n], vec![u32::MAX; n], vec![u8::MAX; n], vec![0u8; n], vec![[0.0f32; 4]; n]);
    for (c, _, id) in &net.corners {
        let (cut, i) = (&net.cuts[*c], *id as usize);
        on[i] |= touches(cut);
        // Trousers only know their own leg, and sleeves are not pushed aside by legs.
        skip[i] &= if cut.line.iter().all(|p| p.y < 1.13) && cut.on == On::Torso { 0x3ff0 } else if cut.on == On::Legs { if cut.right { 1 << LEFT_LEG } else { 1 << RIGHT_LEG } } else { 0 };
        (low[i], high[i]) = (low[i].min(cut.layer), high[i].max(cut.layer));
        let [stiff, air, thick] = stuff[*c].nature();
        for (a, b) in nature[i].iter_mut().zip([stiff, air, thick, 1.0]) { *a += b; }
    }
    for i in 0..n {
        let [_, air, thick, k] = nature[i];
        cloth.dots.push(Dot {
            at: net.points[i], near: [(first + i) as u16; 4], share: Share::new(vec![(0, 1.0)]), leash: f32::MAX, root: ((first + i) as u16, f32::MAX),
            over: None, under: None, air: air / k, thick: thick / k + 0.006 * (rank + low[i]) as f32, on: on[i],
        });
        skips.push(skip[i]);
        // Where two layers are sewn together neither lies on the other.
        ranks.push(if low[i] == high[i] { rank + low[i] } else { u8::MAX });
    }
    // Threads along every side of a triangle, and stiff ones across every fold.
    struct Side { long: f32, flaps: Vec<(u32, f32, f32)>, stiff: f32, sewn: bool }
    let mut sides: BTreeMap<(u32, u32), Side> = BTreeMap::new();
    for t in &net.triangles {
        for k in 0..3 {
            let [a, b, c] = [0, 1, 2].map(|j| net.corners[t[(k + j) % 3] as usize]);
            if a.2 == b.2 { continue; }
            let long = a.1.distance(b.1);
            // The third corner, as far along this side and as far from it as it is on the table.
            let (a, b) = if a.2 < b.2 { (a, b) } else { (b, a) };
            let way = (b.1 - a.1) / long.max(1e-6);
            let flap = (c.2, (c.1 - a.1).dot(way) / long.max(1e-6), (c.1 - a.1).perp_dot(way).abs());
            let e = sides.entry((a.2, b.2)).or_insert(Side { long, flaps: vec![], stiff: nature[a.2 as usize][0] / nature[a.2 as usize][3], sewn: false });
            e.sewn |= !e.flaps.is_empty() && (e.long - long).abs() > 1e-5;
            e.long = e.long.min(long);
            e.flaps.push(flap);
        }
    }
    let mut links = vec![];
    for ((a, b), s) in &sides {
        links.push(Link { a: *a as u16, b: *b as u16, long: s.long, soft: 0.0, push: false });
        if let [p, q] = s.flaps[..] && p.0 != q.0 {
            let long = (((p.1 - q.1) * s.long).powi(2) + (p.2 + q.2).powi(2)).sqrt();
            let bend = (4e-6 + 3.5e-4 * (1.0 - s.stiff).powi(3)) * if s.sewn { 4.0 } else { 1.0 };
            links.push(Link { a: p.0 as u16, b: q.0 as u16, long: long * (0.93 + 0.05 * s.stiff), soft: bend, push: true });
        }
    }
    // From the top down, so that one pass carries the weight.
    links.sort_by(|x, y| { let h = |l: &Link| net.points[l.a as usize].y + net.points[l.b as usize].y; h(y).total_cmp(&h(x)).then(x.a.cmp(&y.a)).then(x.b.cmp(&y.b)) });
    for mut l in links {
        (l.a, l.b) = (l.a + first as u16, l.b + first as u16);
        far.push(l.long);
        cloth.links.push(l);
    }
    // What is held lies on the body from the start.
    for words in cut::both(g, &g.hold) {
        for (c, e) in cut::find(&net.cuts, g, &words).map_err(|e| format!("hold: {e}"))? {
            for k in net.row(c, e) {
                let i = net.corners[*k as usize].2 as usize;
                let dot = &mut cloth.dots[first + i];
                let (out, n, _) = body.near(dot.at, skips[first + i]);
                dot.at -= n * (out - dot.thick - 0.001);
                dot.leash = 0.0;
            }
        }
    }
    for p in &g.pins {
        let c = cut::piece(&net.cuts, &p.on).map_err(|e| format!("pins: {e}"))?;
        for at in &p.at {
            let near = net.corners.iter().filter(|k| k.0 == c).min_by(|a, b| a.1.distance(Vec2::from(*at)).total_cmp(&b.1.distance(Vec2::from(*at))));
            if let Some(k) = near {
                let dot = &mut cloth.dots[first + k.2 as usize];
                let (out, n, _) = body.near(dot.at, skips[first + k.2 as usize]);
                dot.at -= n * (out - dot.thick - 0.001);
                dot.leash = 0.0;
            }
        }
    }
    neighbours_of(cloth, net, first);
    Ok(())
}
/// The four points beside each one, by the directions in which they lie around the body now.
fn neighbours(cloth: &mut Cloth, nets: &[Net], firsts: &[usize]) {
    for (net, first) in nets.iter().zip(firsts) {
        neighbours_of(cloth, net, *first);
    }
}
fn neighbours_of(cloth: &mut Cloth, net: &Net, first: usize) {
    let n = net.points.len();
    let (mut out, mut all) = (vec![Vec3::ZERO; n], vec![vec![]; n]);
    for t in &net.triangles {
        let id = t.map(|k| net.corners[k as usize].2 as usize);
        let p = id.map(|i| cloth.dots[first + i].at);
        let flat = (p[1] - p[0]).cross(p[2] - p[0]);
        for k in 0..3 {
            out[id[k]] += flat;
            for j in [id[(k + 1) % 3], id[(k + 2) % 3]] {
                if j != id[k] && !all[id[k]].contains(&j) { all[id[k]].push(j); }
            }
        }
    }
    for i in 0..n {
        let n = out[i].normalize_or(Vec3::Z);
        let down = (Vec3::NEG_Y + n * n.y).try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
        let side = n.cross(down);
        let at = cloth.dots[first + i].at;
        let pick = |way: Vec3| {
            let best = all[i].iter().map(|j| ((cloth.dots[first + *j].at - at).normalize_or_zero().dot(way), *j)).max_by(|a, b| a.0.total_cmp(&b.0));
            best.filter(|b| b.0 > 0.55).map_or(i, |b| b.1)
        };
        let near = [pick(-side), pick(side), pick(-down), pick(down)];
        cloth.dots[first + i].near = near.map(|j| (first + j) as u16);
    }
}
/// What has something tied over it begins right on the body there, so that a shirt ends up inside of a waistband.
fn tuck(cloth: &mut Cloth, ranks: &[u8], skips: &[u32], body: &Body) {
    let tied: Vec<(Vec3, u8, u32)> = cloth.dots.iter().zip(ranks).filter(|(d, r)| d.leash == 0.0 && **r != u8::MAX).map(|(d, r)| (d.at, *r, d.on)).collect();
    for (i, d) in cloth.dots.iter_mut().enumerate().filter(|(i, d)| d.leash != 0.0 && ranks[*i] != u8::MAX) {
        let way = |p: Vec3| vec2(p.x, p.z).normalize_or_zero();
        if tied.iter().any(|(at, r, on)| *r > ranks[i] && on & d.on & 0b11 != 0 && (at.y - d.at.y).abs() < 0.022 && way(*at).dot(way(d.at)) > 0.94) {
            let (out, n, _) = body.near(d.at, skips[i]);
            d.at -= n * (out - d.thick);
        }
    }
}
/// What ends inside of something that is tied over it, as a shirt in a skirt, is held there and not drawn. Nobody sees it, and it would only get in the way.
fn tucked_in(cloth: &mut Cloth, nets: &[Net], firsts: &[usize], ranks: &[u8], thin: &dyn Fn(usize, &Cut) -> bool, onto: &dyn Fn(usize, Vec3) -> Vec3) -> Vec<bool> {
    let n = cloth.dots.len();
    let mut loose = vec![false; n];
    let mut tied = vec![false; n];
    for (n, (net, first)) in nets.iter().zip(firsts).enumerate() {
        for (c, _, id) in &net.corners { loose[first + *id as usize] |= net.cuts[*c].loose || thin(n, &net.cuts[*c]); }
    }
    for i in 0..n { tied[i] = cloth.dots[i].leash == 0.0 && cloth.dots[i].root.0 as usize == i; }
    // For every layer and each of 24 directions: where it is tied, and how far down it reaches.
    let side = |p: Vec3| ((p.x.atan2(p.z) / TAU + 1.0) * 24.0) as usize % 24;
    let most = ranks.iter().copied().filter(|r| *r != u8::MAX).max().unwrap_or(0) as usize;
    let mut reach = vec![[(f32::MIN, f32::MAX); 24]; most + 1];
    for i in (0..n).filter(|&i| !loose[i] && ranks[i] != u8::MAX && cloth.dots[i].on & 0b11 == 0b11) {
        let p = cloth.dots[i].at;
        for k in [23, 0, 1] {
            let e = &mut reach[ranks[i] as usize][(side(p) + k) % 24];
            if tied[i] && p.y > 0.95 && p.y < 1.15 { e.0 = e.0.max(p.y); }
            e.1 = e.1.min(p.y);
        }
    }
    // What belongs to one garment is not tucked into itself: the lower front of a coat stays, however long the upper one is. Only a belt presses it down.
    let whose = |i: usize| firsts.iter().rposition(|f| i >= *f);
    let owner: Vec<Option<usize>> = (0..=most).map(|r| (0..n).find(|&i| ranks[i] as usize == r).and_then(whose)).collect();
    let below = |i: usize, by: f32, more: f32, belts: bool| {
        let p = cloth.dots[i].at;
        ranks[i] != u8::MAX && cloth.dots[i].on & 0b11 == 0b11 && (ranks[i] as usize + 1..=most).any(|r| {
            let (top, low) = reach[r][side(p)];
            (owner[r] != whose(i) || belts && top - low < 0.12) && p.y < top - by && p.y > low + more
        })
    };
    let gone: Vec<bool> = (0..n).map(|i| below(i, 0.030, 0.02, false)).collect();
    // The last of it that is drawn lies on the body, so that it goes in behind the edge.
    let inside: Vec<bool> = (0..n).map(|i| below(i, -0.010, -0.006, true)).collect();
    for i in 0..n {
        let d = &mut cloth.dots[i];
        if inside[i] { d.at = onto(i, d.at); }
        if inside[i] { (d.leash, d.over, d.under) = (0.0, None, None); }
        if d.over.is_some_and(|o| inside[o as usize]) { d.over = None; }
    }
    gone
}
/// The point below each one that lies on another layer.
fn lie_over(cloth: &mut Cloth, ranks: &[u8]) {
    let at: Vec<(Vec3, u32)> = cloth.dots.iter().map(|d| (d.at, d.on)).collect();
    for i in 0..at.len() {
        if ranks[i] == u8::MAX || ranks[i] == 0 { continue; }
        let found = (0..at.len()).filter(|&j| ranks[j] < ranks[i] && at[j].1 & at[i].1 != 0 && at[j].0.distance_squared(at[i].0) < 0.0225).max_by(|&a, &b| {
            let score = |j: usize| ranks[j] as f32 * 0.01 - at[j].0.distance(at[i].0);
            score(a).total_cmp(&score(b))
        });
        cloth.dots[i].over = found.map(|j| j as u16);
    }
    for i in 0..at.len() {
        if ranks[i] == u8::MAX || cloth.dots[i].over.is_some() { continue; }
        let found = (0..at.len()).filter(|&j| ranks[j] != u8::MAX && ranks[j] > ranks[i] && at[j].1 & at[i].1 != 0 && at[j].0.distance_squared(at[i].0) < 0.01).min_by(|&a, &b| at[a].0.distance_squared(at[i].0).total_cmp(&at[b].0.distance_squared(at[i].0)));
        cloth.dots[i].under = found.map(|j| j as u16);
    }
}

/// Put it on this figure: `place` says where a place on the body has gone to, and how much of an arm it is.
pub(super) fn hang(d: &mut Doll, h: &Hung, worn: &[(String, Garment)], surfaces: &mut Vec<Surface>, place: &dyn Fn(Vec3, f32) -> Vec3) -> Result<Cloth, String> {
    let mut c = h.cloth.clone();
    let is_arm: Vec<bool> = d.bones.iter().map(|b| ["UpperArm", "LowerArm", "Hand", "Fingers", "Grip"].iter().any(|n| b.0.ends_with(n))).collect();
    let old: Vec<Vec3> = c.dots.iter().map(|d| d.at).collect();
    for dot in &mut c.dots {
        let arm: f32 = dot.share.joints.iter().zip(&dot.share.parts).filter(|(b, p)| **p > 0 && is_arm[**b as usize]).map(|(_, w)| *w as f32 / 255.0).sum();
        dot.at = place(dot.at, arm.min(1.0));
    }
    for (l, far) in c.links.iter_mut().zip(&h.far) {
        let (a, b) = (l.a as usize, l.b as usize);
        let k = (c.dots[a].at.distance(c.dots[b].at) / old[a].distance(old[b]).max(1e-4)).clamp(0.7, 1.5);
        l.long = far * k;
        // Where it was sewn too tight it stays as it is, or it would pull for ever.
        if !l.push { l.long = l.long.max(c.dots[a].at.distance(c.dots[b].at) * 0.97); }
    }
    hang_from(&mut c);
    c.solids = solids(d, &|p| place(p, 0.0));
    c.settle();

    let bones = d.bones.len();
    let skin = d.pieces[SKIN].pos.len();
    // What lies close and hides everything below it, with its layer, and where each piece of cloth stands among the corners.
    let mut covers: Vec<(u8, Vec3, Vec3, bool)> = vec![];
    let mut ranges: Vec<(usize, std::ops::Range<usize>, u8)> = vec![];
    let mut rank = 1;
    for (n, (net, (name, g))) in h.nets.iter().zip(worn).enumerate() {
        let first = h.firsts[n];
        let normals = {
            let mut all = vec![Vec3::ZERO; net.points.len()];
            for t in &net.triangles {
                let id = t.map(|k| net.corners[k as usize].2 as usize);
                let p = id.map(|i| c.dots[first + i].at);
                for i in id { all[i] += (p[1] - p[0]).cross(p[2] - p[0]); }
            }
            all.iter().map(|n| n.normalize_or(Vec3::Z)).collect::<Vec<_>>()
        };
        let look = Drawn { c: &c, net, first, normals: &normals, bones };
        // One material for each cloth that is used.
        let mut made: BTreeMap<String, usize> = BTreeMap::new();
        let mut need = |d: &mut Doll, f: Option<&str>| {
            let f = f.map(String::from).or(g.fabrics.keys().next().cloned()).unwrap_or_default();
            *made.entry(f.clone()).or_insert_with(|| {
                let name = format!("{name} {f}");
                let material = d.pieces.len();
                d.pieces.push(super::Piece { name: name.clone(), material, ..Default::default() });
                surfaces.push(paint(&name, &g.fabrics.get(&f).cloned().unwrap_or_default()));
                material
            })
        };
        for (k, cut) in net.cuts.iter().enumerate() {
            let to = need(d, cut.fabric.as_deref());
            let stuff = g.stuff(cut.fabric.as_deref());
            let from = d.pieces[to].pos.len();
            look.cloth(&mut d.pieces[to], k, &stuff);
            ranges.push((to, from..d.pieces[to].pos.len(), rank + cut.layer));
            if stuff.kind != Kind::Chiffon && !cut.loose {
                covers.extend(look.covers(k).into_iter().map(|(p, n, still)| (rank + cut.layer, p, n, still)));
            }
        }
        for b in &g.bands {
            let to = need(d, Some(&b.fabric));
            let repeat = g.stuff(Some(&b.fabric)).width();
            for words in cut::both(g, &b.along) {
                for (k, e) in cut::find(&net.cuts, g, &words).map_err(|e| format!("the garment '{name}': bands: {e}"))? {
                    let from = d.pieces[to].pos.len();
                    look.band(&mut d.pieces[to], k, net.cuts[k].line_of(e), b.wide, repeat);
                    ranges.push((to, from..d.pieces[to].pos.len(), rank + net.cuts[k].layer));
                }
            }
        }
        for (i, b) in g.buttons.iter().enumerate() {
            let material = d.pieces.len();
            d.pieces.push(super::Piece { name: format!("{name} buttons {}", i + 1), material, ..Default::default() });
            let on = cut::piece(&net.cuts, &b.on).map_err(|e| format!("the garment '{name}': buttons: {e}"))?;
            for at in &b.at {
                if let Some(s) = look.at(on, Vec2::from(*at)) {
                    button(d, material, &s, b.size);
                }
            }
            surfaces.push(shell(b.color));
            ranges.push((material, 0..d.pieces[material].pos.len(), rank + net.cuts[on].layer));
        }
        rank += net.cuts.iter().map(|c| c.layer).max().unwrap_or(0) + 1;
    }
    hide(&mut d.pieces[SKIN], 0..skin, 0, &covers);
    let slip = d.pieces[SILK].pos.len();
    hide(&mut d.pieces[SILK], 0..slip, 0, &covers);
    for (piece, range, rank) in ranges {
        hide(&mut d.pieces[piece], range, rank, &covers);
    }
    Ok(c)
}

/// From where each free point hangs, and how much cloth there is between.
fn hang_from(c: &mut Cloth) {
    let n = c.dots.len();
    let mut sides: Vec<Vec<(usize, f32)>> = vec![vec![]; n];
    for l in c.links.iter().filter(|l| !l.push) {
        sides[l.a as usize].push((l.b as usize, l.long));
        sides[l.b as usize].push((l.a as usize, l.long));
    }
    let mut best: Vec<(f32, usize)> = (0..n).map(|i| if c.dots[i].leash == 0.0 { (0.0, i) } else { (f32::MAX, i) }).collect();
    let mut open: std::collections::BTreeSet<(u32, usize)> = (0..n).filter(|i| best[*i].0 == 0.0).map(|i| (0, i)).collect();
    while let Some((far, i)) = open.pop_first() {
        // Micrometres, which can be put in order.
        if (best[i].0 * 1e6) as u32 != far { continue; }
        for (j, long) in &sides[i] {
            let new = best[i].0 + long;
            if new < best[*j].0 {
                best[*j] = (new, best[i].1);
                open.insert(((new * 1e6) as u32, *j));
            }
        }
    }
    for (d, (far, root)) in c.dots.iter_mut().zip(best) {
        d.root = (root as u16, if far < f32::MAX { far * 1.01 } else { f32::MAX });
    }
}

/// The moving body, as the cloth meets it in a game. Sleeves and everything else touch different arms, see `touches`.
fn solids(d: &Doll, place: &dyn Fn(Vec3) -> Vec3) -> Vec<Solid> {
    let f = |n: &str| d.find(n);
    let at = |b: u16| d.place(b);
    let (hips, spine, chest) = (f("Hips"), f("Spine"), f("Chest"));
    let solid = |a: (u16, Vec3, f32), b: (u16, Vec3, f32), beside: bool| Solid { ends: [a, b], beside };
    let mut all = vec![];
    for s in [-1.0, 1.0] {
        all.push(solid((hips, place(vec3(s * 0.034, 1.040, -0.001)), 0.076), (hips, place(vec3(s * 0.042, 0.955, -0.005)), 0.098), false));
    }
    let sides = ["Left", "Right"].map(|side| ["UpperLeg", "LowerLeg", "Foot", "Toes", "UpperArm", "LowerArm", "Hand", "Fingers"].map(|n| f(&format!("{side}{n}"))));
    // 2 to 4 her left leg, 5 and 6 her left hand, 7 to 9 and 10 and 11 the same on her right.
    for [thigh, shin, foot, toes, _, lower, hand, fingers] in sides {
        all.push(solid((thigh, at(thigh), 0.091), (thigh, at(shin), 0.060), false));
        all.push(solid((shin, at(shin), 0.060), (shin, at(foot), 0.042), false));
        all.push(solid((foot, at(foot) - Vec3::Y * 0.040, 0.044), (toes, at(toes) + vec3(0.0, 0.004, 0.045), 0.030), false));
        all.push(solid((lower, at(lower), 0.036), (lower, at(hand), 0.028), true));
        all.push(solid((hand, at(hand), 0.030), (fingers, at(fingers), 0.026), true));
    }
    // 12 to 15: the arms, for sleeves alone.
    for [.., upper, lower, hand, _] in sides {
        all.push(solid((upper, at(upper), 0.041), (upper, at(lower), 0.029), false));
        all.push(solid((lower, at(lower), 0.029), (lower, at(hand), 0.021), false));
    }
    // 16 and 17: the back, for capes.
    for s in [-1.0, 1.0] {
        all.push(solid((spine, place(vec3(s * 0.030, 1.060, -0.001)), 0.082), (chest, place(vec3(s * 0.055, 1.235, -0.004)), 0.090), false));
    }
    all
}

/// What the eye sees of a garment.
struct Drawn<'a> {
    c: &'a Cloth,
    net: &'a Net,
    first: usize,
    normals: &'a [Vec3],
    bones: usize,
}
struct Spot {
    at: Vec3,
    out: Vec3,
    who: Weights,
}
impl Drawn<'_> {
    /// Between three points, on the round shape that they and the directions of the cloth there make.
    fn spot(&self, all: &[(usize, f32)]) -> Spot {
        let p = |i: usize| self.c.dots[self.first + i].at;
        let flat: Vec3 = all.iter().map(|(i, w)| p(*i) * *w).sum();
        let round: Vec3 = all.iter().map(|(i, w)| { let n = self.normals[*i]; (flat - n * (flat - p(*i)).dot(n)) * *w }).sum();
        let out = all.iter().map(|(i, w)| self.normals[*i] * *w).sum::<Vec3>().normalize_or(Vec3::Z);
        Spot { at: flat.lerp(round, 0.5), out, who: all.iter().map(|(i, w)| ((self.bones + self.first + i) as u16, *w)).collect() }
    }
    fn cloth(&self, to: &mut super::Piece, cut: usize, stuff: &Stuff) {
        let turn = Vec2::from_angle(self.net.cuts[cut].grain.to_radians());
        // The picture has its top at the top of the cloth.
        let uv = |p: Vec2| { let p = turn.rotate(p); vec2(p.x, -p.y) / stuff.width() };
        let mut known: HashMap<(u32, u32), u32> = HashMap::new();
        for t in self.net.triangles.iter().filter(|t| self.net.corners[t[0] as usize].0 == cut) {
            let mut corner = |a: u32, b: u32| {
                *known.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let (p, q) = (self.net.corners[a as usize], self.net.corners[b as usize]);
                    let s = if p.2 == q.2 { self.spot(&[(p.2 as usize, 1.0)]) } else { self.spot(&[(p.2 as usize, 0.5), (q.2 as usize, 0.5)]) };
                    put(to, &s, uv((p.1 + q.1) * 0.5))
                })
            };
            let [a, b, c] = t.map(|k| corner(k, k));
            let [d, e, f] = [corner(t[0], t[1]), corner(t[1], t[2]), corner(t[2], t[0])];
            to.indices.extend([a, d, f, d, b, e, f, e, c, d, e, f]);
        }
    }
    /// The place of a piece as it is now.
    fn at(&self, cut: usize, p: Vec2) -> Option<Spot> {
        let mut best: Option<(f32, [f32; 3], [u32; 3])> = None;
        for t in self.net.triangles.iter().filter(|t| self.net.corners[t[0] as usize].0 == cut) {
            let [a, b, c] = t.map(|k| self.net.corners[k as usize].1);
            let all = (b - a).perp_dot(c - a);
            let w = [(b - p).perp_dot(c - p) / all, (c - p).perp_dot(a - p) / all, (a - p).perp_dot(b - p) / all];
            let least = w.iter().copied().fold(f32::MAX, f32::min);
            if best.as_ref().is_none_or(|b| least > b.0) {
                best = Some((least, w, *t));
            }
            if least >= 0.0 { break; }
        }
        let (least, w, t) = best?;
        if least < -0.6 { return None; }
        let w = w.map(|v| v.max(0.0));
        let sum: f32 = w.iter().sum();
        let mut all: Vec<(usize, f32)> = vec![];
        for (k, w) in t.iter().zip(w) {
            let id = self.net.corners[*k as usize].2 as usize;
            match all.iter_mut().find(|a| a.0 == id) { Some(a) => a.1 += w / sum, None => all.push((id, w / sum)) }
        }
        Some(self.spot(&all))
    }
    fn band(&self, to: &mut super::Piece, cut: usize, line: &[Vec2], wide: f32, repeat: f32) {
        let long = cut::length(line);
        let steps = (long / 0.010).ceil().max(2.0) as usize;
        // To the inside of the piece, whichever way its outline runs.
        let outline = &self.net.cuts[cut].line;
        let turn = (0..outline.len()).map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()])).sum::<f32>().signum();
        const ROWS: usize = 4;
        let mut all: Vec<Option<u32>> = vec![];
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let e = (0.006 / long).min(0.25);
            let way = (cut::along(line, (t + e).min(1.0)) - cut::along(line, (t - e).max(0.0))).normalize_or(Vec2::X);
            let p = cut::along(line, t);
            for j in 0..=ROWS {
                let v = j as f32 / ROWS as f32;
                // A little over the edge, and round at both sides.
                let q = p + way.perp() * turn * (v * wide - 0.0012);
                let high = 0.0018 + 0.0012 * (v * PI).sin();
                all.push(self.at(cut, q).map(|mut s| {
                    s.at += s.out * high;
                    put(to, &s, vec2(t * (long / repeat).round().max(1.0), v))
                }));
            }
        }
        let w = ROWS + 1;
        for i in 0..steps {
            for j in 0..ROWS {
                let [Some(a), Some(b), Some(c), Some(d)] = [i * w + j, (i + 1) * w + j, (i + 1) * w + j + 1, i * w + j + 1].map(|k| all[k]) else { continue };
                for mut t in [[a, b, c], [a, c, d]] {
                    let [p, q, r] = t.map(|k| to.pos[k as usize]);
                    if (q - p).cross(r - p).dot(to.normal[t[0] as usize]) < 0.0 { t.swap(1, 2); }
                    to.indices.extend(t);
                }
            }
        }
    }
    /// Where nothing below it can be seen: cloth that lies close and is not near its own edge. Also whether it stays there so well that other cloth below it is not seen either.
    fn covers(&self, cut: usize) -> Vec<(Vec3, Vec3, bool)> {
        let rim: Vec<Vec2> = {
            // Edges that no other triangle of this layer shares are open, or a seam with the layer below would have holes beside it.
            let mut count: HashMap<(u32, u32), (u32, Vec2, usize)> = HashMap::new();
            for t in &self.net.triangles {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (p, q) = (self.net.corners[a as usize], self.net.corners[b as usize]);
                    let e = count.entry((p.2.min(q.2), p.2.max(q.2))).or_insert((0, Vec2::ZERO, usize::MAX));
                    e.0 += (self.net.cuts[p.0].layer >= self.net.cuts[cut].layer) as u32;
                    if p.0 == cut { (e.1, e.2) = ((p.1 + q.1) * 0.5, cut); }
                }
            }
            count.values().filter(|e| e.0 == 1 && e.2 == cut).map(|e| e.1).collect()
        };
        self.net.corners.iter().filter(|k| k.0 == cut && rim.iter().all(|r| r.distance(k.1) > 0.045)).filter_map(|k| {
            let d = &self.c.dots[self.first + k.2 as usize];
            (d.leash < 0.05).then(|| (d.at, self.normals[k.2 as usize], d.leash < 0.02))
        }).collect()
    }
}
fn put(to: &mut super::Piece, s: &Spot, uv: Vec2) -> u32 {
    to.pos.push(s.at);
    to.normal.push(s.out);
    to.uv.push(uv);
    to.shares.push(Share::new(s.who.clone()));
    to.pos.len() as u32 - 1
}
fn button(d: &mut Doll, to: usize, s: &Spot, size: f32) {
    let x = s.out.any_orthonormal_vector();
    let z = s.out.cross(x);
    let rings = [(0.0, 0.10), (0.30, 0.10), (0.62, 0.13), (0.78, 0.26), (0.94, 0.20), (1.0, 0.02)];
    let who = s.who.clone();
    d.net(to, 18, rings.len() - 1, true, |i, j| {
        let (sin, cos) = (-(i as f32) / 18.0 * TAU).sin_cos();
        let (r, h) = rings[j];
        Knot { at: s.at + (x * sin + z * cos) * r * size * 0.5 + s.out * (0.0022 + h * size * 0.5), uv: vec2(0.5 + sin * r * 0.5, 0.5 + cos * r * 0.5), who: who.clone() }
    }, move |n, _| n);
}
/// Skin and cloth that is covered completely is left out, so that it can't come through.
fn hide(p: &mut super::Piece, range: std::ops::Range<usize>, rank: u8, covers: &[(u8, Vec3, Vec3, bool)]) {
    const CELL: f32 = 0.05;
    let cell = |q: Vec3| (q / CELL).floor().as_ivec3();
    let mut grid: HashMap<glam::IVec3, Vec<(Vec3, Vec3)>> = HashMap::new();
    for c in covers.iter().filter(|c| c.0 > rank && (c.3 || rank == 0)) {
        grid.entry(cell(c.1)).or_default().push((c.1, c.2));
    }
    if grid.is_empty() {
        return;
    }
    // Cloth can lie a little further out than what is tied over it.
    let low = if rank == 0 { -0.004 } else { -0.020 };
    let hidden: Vec<bool> = range.clone().map(|i| {
        let (q, n) = (p.pos[i], p.normal[i]);
        let c = cell(q);
        (0..27).filter_map(|k| grid.get(&(c + glam::IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1)))).flatten().any(|(at, out)| {
            let off = *at - q;
            // Right above it, and no further than such cloth lies away.
            let up = off.dot(*out);
            (low..0.045).contains(&up) && (off - *out * up).length() < 0.022 && n.dot(*out) > 0.3
        })
    }).collect();
    let all = std::mem::take(&mut p.indices);
    p.indices = all.chunks_exact(3).filter(|t| !t.iter().all(|k| range.contains(&(*k as usize)) && hidden[*k as usize - range.start])).flatten().copied().collect();
}

/// What she wears below: a plain slip that lies on the body.
pub(super) fn slip(d: &mut Doll) {
    let [hips, spine, chest] = ["Hips", "Spine", "Chest"].map(|n| d.find(n));
    d.net(SILK, 72, 30, true, |i, j| {
        let (u, t) = (i as f32 / 72.0, j as f32 / 30.0);
        let a = u * TAU;
        let top = 1.232 - 0.020 * smooth(0.2, -0.9, a.cos());
        let y = top + (0.985 - top) * t;
        let (c, h) = (smooth(1.085, 1.165, y), smooth(1.075, 1.020, y));
        Knot { at: on_torso(a, y, 0.0016), uv: vec2(u * 3.0, t), who: vec![(chest, c), (spine, (1.0 - c) * (1.0 - h)), (hips, (1.0 - c) * h)] }
    }, |n, _| n);
}

// Pictures of cloth

impl Stuff {
    /// Metres that its picture covers.
    fn width(&self) -> f32 {
        if self.pattern == Pattern::Plain && !matches!(self.kind, Kind::Knit | Kind::Denim | Kind::Leather) { if self.kind == Kind::Brocade { self.repeat.max(0.1) } else { 0.25 } } else if self.pattern == Pattern::Plain { 0.12 } else { self.repeat }
    }
}
fn shell(c: crate::scene::Rgb) -> Surface {
    let n = hex(u32::from_be_bytes([0, c.0[0], c.0[1], c.0[2]]));
    let mut f = even(64);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        // Two holes, and light that gathers around them.
        let hole = [-0.13f32, 0.13].iter().map(|x| p.distance(vec2(0.5 + x, 0.5))).fold(f32::MAX, f32::min);
        (o[2], o[3]) = (0.35, smooth(0.045, 0.085, hole) * 0.85 + 0.15);
    });
    let mut color = Canvas::new(64, n);
    color.all(|p| { let hole = [-0.13f32, 0.13].iter().map(|x| p.distance(vec2(0.5 + x, 0.5))).fold(f32::MAX, f32::min); (n * 0.15, smooth(0.075, 0.050, hole)) });
    Surface { info: Info { about: "Buttons".into(), tile: 1.0, ..Default::default() }, color: Some(color.picture()), fine: Some(f.picture()), ..Default::default() }
}
fn paint(name: &str, s: &Stuff) -> Surface {
    let number = |c: crate::scene::Rgb| hex(u32::from_be_bytes([0, c.0[0], c.0[1], c.0[2]]));
    let (main, second) = (number(s.color), number(s.second));
    let wide = s.width();
    // How much of the second colour is at a place. It repeats both ways.
    let line = |x: f32, from: f32, to: f32, soft: f32| smooth(from - soft, from + soft, x) * smooth(to + soft, to - soft, x);
    let pattern = |p: Vec2| -> f32 {
        let (x, y) = (p.x.rem_euclid(1.0), p.y.rem_euclid(1.0));
        match if s.kind == Kind::Brocade && s.pattern == Pattern::Plain { Pattern::Leaves } else { s.pattern } {
            Pattern::Plain => 0.0,
            Pattern::Stripes => line(x, 0.25, 0.75, 0.004),
            Pattern::Bands => line(y, 0.25, 0.75, 0.004),
            Pattern::Checks => (line(x, 0.25, 0.75, 0.004) + line(y, 0.25, 0.75, 0.004)) * 0.5,
            Pattern::Tartan => {
                let t = |v: f32| (line(v, 0.05, 0.38, 0.003) * 0.55).max(line(v, 0.46, 0.49, 0.003)).max(line(v, 0.68, 0.71, 0.003)).max(line(v, 0.76, 0.79, 0.003));
                // Where two lines cross, the twill lets through half of each.
                let (a, b) = (t(x), t(y));
                (a + b) * 0.62
            }
            Pattern::Dots => {
                let q = vec2((x * 2.0).fract() - 0.5, (y * 2.0).fract() - 0.5);
                let shifted = ((x * 2.0) as i32 + (y * 2.0) as i32) % 2 == 0;
                if shifted { smooth(0.235, 0.215, q.length()) } else { 0.0 }
            }
            Pattern::Leaves => smooth(0.002, -0.002, gown::twigs(p)),
            Pattern::Diamonds => {
                let d = ((x - 0.5).abs() + (y - 0.5).abs() - 0.5).abs();
                smooth(0.030, 0.022, d).max(smooth(0.055, 0.045, 0.5 - ((x - 0.5).abs() - 0.5).abs().max(((y - 0.5).abs() - 0.5).abs()) - 0.44 + 0.0))
            }
        }
    };
    let rich = s.pattern != Pattern::Plain || matches!(s.kind, Kind::Brocade | Kind::Knit | Kind::Denim | Kind::Leather);
    let size = if rich { 512 } else { 64 };
    let woven = s.kind == Kind::Brocade;
    // How high the threads of thick cloth stand, for its light and its shade.
    let relief = |p: Vec2| -> f32 {
        match s.kind {
            Kind::Knit => { let q = (p.x * (wide / 0.006).round()).rem_euclid(1.0) - 0.5; 1.0 - (q * 2.0).powi(2) * 0.9 + 0.10 * ((p.y * (wide / 0.005).round() + q.abs() * 1.2) * TAU).sin() }
            Kind::Denim => 0.5 + 0.5 * ((p.x * (wide / 0.0022).round() + p.y * (wide / 0.0022).round()) * TAU).sin(),
            Kind::Leather => {
                // Grain: the borders between cells of chance that close at the edges.
                let n = (wide / 0.006).round();
                let q = p * n;
                let (mut a, mut b) = (9.0f32, 9.0f32);
                for j in -1..=1 { for i in -1..=1 {
                    let c = q.floor() + vec2(i as f32, j as f32);
                    let w = c.rem_euclid(Vec2::splat(n));
                    let k = (w.x as i32) * 7919 + (w.y as i32) * 104_729;
                    let d = q.distance(c + vec2(luck(k), luck(k + 31)));
                    if d < a { (a, b) = (d, a); } else { b = b.min(d); }
                } }
                smooth(0.02, 0.28, b - a)
            }
            _ => 0.0,
        }
    };
    let mut c = Canvas::new(size, main);
    c.all(|p| {
        let k = pattern(p) * if woven { 0.88 } else { 1.0 };
        let shade = match s.kind { Kind::Knit => 0.80 + 0.20 * relief(p), Kind::Denim => 0.86 + 0.24 * relief(p), Kind::Leather => 0.90 + 0.10 * relief(p), _ => 1.0 };
        (main.lerp(second, k.clamp(0.0, 1.0)) * shade, 1.0)
    });
    if s.kind == Kind::Chiffon {
        c.change(Vec2::ZERO, Vec2::ONE, |_, o| o[3] = 0.5);
    }
    let mut f = even(size);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let e = 0.0015;
        let h = |p: Vec2| if woven { pattern(p) * 0.35 } else { relief(p) * match s.kind { Kind::Knit => 0.7, Kind::Leather => 0.30, _ => 0.22 } };
        if rich && !matches!(s.kind, Kind::Cotton | Kind::Satin | Kind::Silk | Kind::Chiffon) {
            (o[0], o[1]) = (0.5 - 0.45 * (h(p + Vec2::X * e) - h(p - Vec2::X * e)), 0.5 - 0.45 * (h(p + Vec2::Y * e) - h(p - Vec2::Y * e)));
        }
        o[2] = if woven { pattern(p) } else { 0.0 };
        o[3] = if s.kind == Kind::Knit { 0.70 + 0.30 * relief(p).clamp(0.0, 1.0) } else { 1.0 };
    });
    let mut e = Canvas::new(if woven { size } else { 16 }, Vec3::ZERO);
    e.change(Vec2::ZERO, Vec2::ONE, |p, o| o[3] = if woven { pattern(p) * 0.55 } else { 0.0 });
    let fabric = |shine: f32, across: f32, along: f32, sheen: f32, through: f32, threads: f32| Fabric { shine, across, along, sheen, through, threads: threads * wide, ..Default::default() };
    let fabric = match s.kind {
        Kind::Satin => fabric(1.0, 0.52, 0.27, 0.10, 0.05, 4200.0),
        Kind::Silk => fabric(0.60, 0.60, 0.40, 0.14, 0.20, 3800.0),
        Kind::Chiffon => Fabric { sheer: 0.80, ..fabric(0.35, 0.62, 0.45, 0.12, 0.60, 3200.0) },
        Kind::Brocade => fabric(0.85, 0.58, 0.36, 0.15, 0.05, 3000.0),
        Kind::Velvet => Fabric { second: (main * 0.5 + 0.5 * main.max_element()).to_array(), two: 0.35, ..fabric(0.10, 0.90, 0.90, 0.85, 0.0, 0.0) },
        Kind::Cotton => fabric(0.06, 0.95, 0.95, 0.10, 0.14, 2400.0),
        Kind::Linen => fabric(0.10, 0.90, 0.85, 0.08, 0.16, 1300.0),
        Kind::Wool => fabric(0.03, 1.0, 1.0, 0.30, 0.0, 1100.0),
        Kind::Denim => fabric(0.08, 0.92, 0.88, 0.06, 0.0, 0.0),
        Kind::Leather => fabric(0.75, 0.42, 0.42, 0.04, 0.0, 0.0),
        Kind::Knit => fabric(0.04, 1.0, 1.0, 0.22, 0.05, 0.0),
    };
    Surface {
        info: Info { about: name.into(), tile: 1.0, normal_strength: if rich { 1.0 } else { 0.0 }, fabric: Some(fabric), ..Default::default() },
        color: Some(c.picture()), fine: Some(f.picture()), extra: Some(e.picture()), ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tailor;

    #[test]
    fn ready_garments_fall_well() {
        let mut d = Doll::new();
        skeleton(&mut d);
        std::thread::scope(|s| {
            for (name, text) in tailor::READY {
                let d = &d;
                s.spawn(move || {
                    let g = Garment::read(text).unwrap_or_else(|e| panic!("{name}: {e}"));
                    let t = std::time::Instant::now();
                    let h = fit(d, &[(name.to_string(), g)], 0.9, 2.2).unwrap_or_else(|e| panic!("{e}"));
                    println!("{name}: {:.1} s {:?}", t.elapsed().as_secs_f32(), h.facts);
                });
            }
        });
    }
}
