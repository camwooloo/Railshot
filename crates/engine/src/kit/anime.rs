//! Anime characters made entirely in code: face, hair in separate locks, clothes, skeleton and animations.
//! Everything is in metres. The character stands on the ground at the origin and looks towards +Z, so her left is +X.

use super::brush::{Canvas, cloud, curve, hex, luck, smooth, through};
use super::*;
use std::collections::HashMap;
use crate::import::{Piece, build};
use crate::rig::{Ball, Bone, Clip, Place, RATE, Raw, Share, Spring};
use crate::surface::{Info, Recipe, Surface, Toon, ToonKind};

pub const BLOCKS: &[Block] = &[
    Block { name: "anime-heroine", theme: "anime", about: "Detailed anime character, 1.65 m, with hair and clothes that sway, a face that blinks, and animations for standing, walking, running, jumping and waving. Variant 1 has long silver hair, 2 dark blue hair in a ponytail, 3 short copper hair, 4 long black hair. Use as the player's body, or as a person", make: heroine },
];

struct Look {
    hair: u32,
    tips: u32,
    /// 0 long, 1 ponytail, 2 short.
    style: u8,
    skin: u32,
    eyes: [u32; 3],
    lash: u32,
    coat: u32,
    hem: u32,
    trim: u32,
    lining: u32,
    scarf: u32,
    legs: u32,
    boots: u32,
}

const LOOKS: [Look; 4] = [
    Look { hair: 0xb9b6df, tips: 0xe3a9cf, style: 0, skin: 0xfde3d3, eyes: [0x1b3f8f, 0x2f9be0, 0x9ff2ff], lash: 0x3a2a4a, coat: 0xd6d2e2, hem: 0x8fa4dc, trim: 0xe2b04a, lining: 0x3a4a8c, scarf: 0xc8354c, legs: 0x343a5c, boots: 0x5b3a33 },
    Look { hair: 0x3f5fa8, tips: 0x58b8d8, style: 1, skin: 0xfbdcc8, eyes: [0x7a2f10, 0xe88a26, 0xffe28a], lash: 0x1c2440, coat: 0x2c3558, hem: 0x46558f, trim: 0xd9b25c, lining: 0xb23a48, scarf: 0xf0e6d6, legs: 0xe6e2ea, boots: 0x33302f },
    Look { hair: 0xd9713c, tips: 0xf2a65a, style: 2, skin: 0xffe0cb, eyes: [0x155a3c, 0x33b56e, 0xc6ffb0], lash: 0x4a2018, coat: 0x4c7a5e, hem: 0x2f5a4c, trim: 0xf0d48a, lining: 0xefe2c4, scarf: 0xf2c14e, legs: 0x4a3a34, boots: 0x7a4a2c },
    Look { hair: 0x3a3646, tips: 0x7a3a5c, style: 0, skin: 0xf2cfb8, eyes: [0x5a1030, 0xd83a62, 0xffb0c0], lash: 0x17131c, coat: 0x8a2438, hem: 0x5c1830, trim: 0xe8c070, lining: 0x241c2c, scarf: 0x2f2a3a, legs: 0x26222e, boots: 0x1f1c22 },
];

// Surfaces, in the order in which they are drawn.
const FACE: usize = 0;
const SKIN: usize = 1;
const NECK: usize = 2;
const HAIR: usize = 3;
const COAT: usize = 4;
const LINING: usize = 5;
const SCARF: usize = 6;
const LEGS: usize = 7;
const BOOTS: usize = 8;
const GOLD: usize = 9;
const PETAL: usize = 10;
const COUNT: usize = 11;

const CHIN: f32 = 1.40;
const HEAD: f32 = 0.24;
/// The ball that hair lies around.
const SKULL: Vec3 = vec3(0.0, 1.533, -0.012);
const SKULL_SIZE: Vec3 = vec3(0.096, 0.123, 0.114);
const CROWN: Vec3 = vec3(0.012, 1.655, -0.03);

type Weights = Vec<(u16, f32)>;

/// One point of a net, before it becomes a corner.
struct Knot {
    at: Vec3,
    uv: Vec2,
    who: Weights,
}

struct Doll {
    pieces: Vec<Piece>,
    bones: Vec<(String, Option<u16>, Vec3)>,
    springs: Vec<Spring>,
}

impl Doll {
    fn new() -> Self {
        let names = ["Face", "Skin", "Neck", "Hair", "Coat", "Lining", "Scarf", "Trousers", "Boots", "Gold", "Petals"];
        let pieces = (0..COUNT).map(|i| Piece { name: names[i].into(), material: i, ..Default::default() }).collect();
        Self { pieces, bones: vec![], springs: vec![] }
    }
    fn bone(&mut self, name: &str, parent: Option<u16>, at: Vec3) -> u16 {
        self.bones.push((name.into(), parent, at));
        self.bones.len() as u16 - 1
    }
    fn find(&self, name: &str) -> u16 {
        self.bones.iter().position(|b| b.0 == name).unwrap_or(0) as u16
    }
    fn place(&self, bone: u16) -> Vec3 {
        self.bones[bone as usize].2
    }
    /// A row of bones that swings by itself. The last point is where it ends.
    fn chain(&mut self, name: &str, parent: u16, points: &[Vec3], [stiff, drag, gravity, wind, radius]: [f32; 5]) -> Vec<u16> {
        let mut last = parent;
        let mut all = vec![];
        for (i, p) in points[..points.len() - 1].iter().enumerate() {
            last = self.bone(&format!("{name}{}", i + 1), Some(last), *p);
            all.push(last);
        }
        let tip = points[points.len() - 1] - points[points.len() - 2];
        // What is held firmly also bends less.
        let reach = (13.0 / stiff).clamp(0.16, 0.62);
        self.springs.push(Spring { bones: all.clone(), tip: tip.to_array(), stiff, drag, gravity, wind, radius, reach });
        all
    }

    /// A net of `nu` by `nv` points. `round` joins its left and right sides. `turn` changes the directions that light sees.
    /// It looks towards the side from which u goes right and v goes down.
    fn net(&mut self, surface: usize, nu: usize, nv: usize, round: bool, f: impl Fn(usize, usize) -> Knot, turn: impl Fn(Vec3, Vec3) -> Vec3) {
        self.net_of(|_, _| Some(surface), nu, nv, round, f, turn);
    }
    fn net_of(&mut self, which: impl Fn(usize, usize) -> Option<usize>, nu: usize, nv: usize, round: bool, f: impl Fn(usize, usize) -> Knot, turn: impl Fn(Vec3, Vec3) -> Vec3) {
        let knots: Vec<Knot> = (0..=nv).flat_map(|j| (0..=nu).map(move |i| (i, j))).map(|(i, j)| f(i, j)).collect();
        let w = nu + 1;
        let at = |i: usize, j: usize| knots[j * w + i].at;
        let normal = |i: usize, j: usize| {
            let (l, r) = if round { ((i + nu - 1) % nu, (i + 1) % nu) } else { (i.max(1) - 1, (i + 1).min(nu)) };
            let slope = |j: usize| (at(r, j) - at(l, j)).cross(at(i, j.max(1) - 1) - at(i, (j + 1).min(nv)));
            let own = slope(j);
            if own.length() > 1e-10 {
                return own.normalize();
            }
            // Where everything meets in a point: what lies around it.
            let near = if j == 0 { 1 } else if j == nv { nv - 1 } else { j };
            (0..nu).map(|k| {
                let (l, r) = if round { ((k + nu - 1) % nu, (k + 1) % nu) } else { (k.max(1) - 1, (k + 1).min(nu)) };
                (at(r, near) - at(l, near)).cross(at(k, near.max(1) - 1) - at(k, (near + 1).min(nv))).normalize_or_zero()
            }).sum::<Vec3>().normalize_or(Vec3::Y)
        };
        let normals: Vec<Vec3> = (0..=nv).flat_map(|j| (0..=nu).map(move |i| (i, j))).map(|(i, j)| turn(normal(i, j), at(i, j)).normalize_or(Vec3::Y)).collect();
        let mut own: Vec<HashMap<usize, u32>> = (0..COUNT).map(|_| HashMap::new()).collect();
        for j in 0..nv {
            for i in 0..nu {
                let Some(s) = which(i, j) else { continue };
                let piece = &mut self.pieces[s];
                let [a, b, c, d] = [j * w + i, j * w + i + 1, (j + 1) * w + i + 1, (j + 1) * w + i].map(|k| {
                    *own[s].entry(k).or_insert_with(|| {
                        let q = &knots[k];
                        piece.pos.push(q.at);
                        piece.normal.push(normals[k]);
                        piece.uv.push(q.uv);
                        piece.shares.push(Share::new(q.who.clone()));
                        piece.pos.len() as u32 - 1
                    })
                });
                for t in [[a, d, c], [a, c, b]] {
                    let p = t.map(|k| piece.pos[k as usize]);
                    if (p[1] - p[0]).cross(p[2] - p[0]).length() > 1e-10 {
                        piece.indices.extend(t);
                    }
                }
            }
        }
    }

    /// A limb or sleeve: rings around a line, each with its middle, half width along `side`, half depth, and bones.
    fn limb(&mut self, surface: usize, rings: &[Ring], sides: usize, side: Vec3, folds: impl Fn(f32, f32) -> f32) {
        let n = rings.len() - 1;
        let steps = n * 4;
        let mids: Vec<Vec3> = rings.iter().map(|r| r.at).collect();
        let sizes: Vec<Vec2> = rings.iter().map(|r| r.size).collect();
        let point = |i: usize, j: usize| {
            let t = j as f32 / steps as f32;
            let (at, size) = (through(&mids, t), through(&sizes, t).max(Vec2::splat(1e-4)));
            let way = (through(&mids, (t + 0.01).min(1.0)) - through(&mids, (t - 0.01).max(0.0))).normalize_or(Vec3::NEG_Y);
            let x = (side - way * side.dot(way)).normalize();
            let z = way.cross(x);
            let u = i as f32 / sides as f32;
            let a = u * TAU;
            let k = 1.0 + folds(u, t);
            let (s, c) = a.sin_cos();
            let r = |v: f32| v.signum() * v.abs().powf(0.92);
            let l = t * n as f32;
            let (p, f) = ((l as usize).min(n - 1), l - (l as usize).min(n - 1) as f32);
            let mut who: Weights = rings[p].who.iter().map(|w| (w.0, w.1 * (1.0 - f))).collect();
            for (b, w) in &rings[p + 1].who {
                match who.iter_mut().find(|o| o.0 == *b) {
                    Some(o) => o.1 += w * f,
                    None => who.push((*b, w * f)),
                }
            }
            Knot { at: at + x * r(s) * size.x * k + z * r(c) * size.y * k, uv: vec2(u, t), who }
        };
        self.net(surface, sides, steps, true, point, |n, _| n);
    }

    fn move_picture(&mut self, surface: usize, from: usize, f: impl Fn(Vec2) -> Vec2) {
        for uv in &mut self.pieces[surface].uv[from..] {
            *uv = f(*uv);
        }
    }

    /// A small round thing that hangs on one bone.
    fn bead(&mut self, surface: usize, at: Vec3, size: Vec3, turn: Quat, bone: u16) {
        self.net(surface, 12, 7, true, |i, j| {
            let (a, h) = (i as f32 / 12.0 * TAU, j as f32 / 7.0 * PI);
            let d = vec3(a.sin() * h.sin(), h.cos(), a.cos() * h.sin());
            Knot { at: at + turn * (d * size), uv: vec2(i as f32 / 12.0, j as f32 / 7.0), who: vec![(bone, 1.0)] }
        }, |n, _| n);
    }
    /// A round cord through points.
    fn cord(&mut self, surface: usize, points: &[Vec3], radius: f32, who: impl Fn(Vec3) -> Weights) {
        let steps = points.len() * 5;
        let mut side = Vec3::ZERO;
        let frames: Vec<(Vec3, Vec3, Vec3)> = (0..=steps).map(|j| {
            let t = j as f32 / steps as f32;
            let way = (through(points, (t + 0.01).min(1.0)) - through(points, (t - 0.01).max(0.0))).normalize_or(Vec3::Y);
            side = (if side == Vec3::ZERO { way.any_orthonormal_vector() } else { side - way * side.dot(way) }).normalize();
            (through(points, t), side, side.cross(way))
        }).collect();
        self.net(surface, 8, steps, true, |i, j| {
            let (at, x, z) = frames[j];
            let a = i as f32 / 8.0 * TAU;
            Knot { at: at + (x * a.sin() + z * a.cos()) * radius, uv: vec2(i as f32 / 8.0, j as f32 / steps as f32), who: who(at) }
        }, |n, _| n);
    }
}

struct Ring {
    at: Vec3,
    size: Vec2,
    who: Weights,
}
fn ring_at(at: Vec3, x: f32, z: f32, who: &[(u16, f32)]) -> Ring {
    Ring { at, size: vec2(x, z), who: who.to_vec() }
}

fn heroine(m: &mut Maker) {
    let look = &LOOKS[(m.variant as usize - 1) % LOOKS.len()];
    let mut d = Doll::new();
    skeleton(&mut d);
    head(&mut d);
    let fringe = hair(&mut d, look);
    clothes(&mut d);
    let surfaces = paint_all(look, &d, fringe);
    let raw = Raw {
        rest: d.bones.iter().map(|(_, parent, at)| Place::new(*at - parent.map_or(Vec3::ZERO, |p| d.place(p)), Quat::IDENTITY, Vec3::ONE)).collect(),
        joints: d.bones.iter().enumerate().map(|(i, b)| (i as u16, Mat4::from_translation(-b.2))).collect(),
        bones: d.bones.iter().map(|b| Bone { name: b.0.clone(), parent: b.1 }).collect(),
        clips: animations(&d),
        skin: true,
        balls: balls(&d),
        springs: std::mem::take(&mut d.springs),
    };
    let recipes = surfaces.iter().map(|s| Recipe { name: s.info.about.clone(), ..Default::default() }).collect();
    let all = || d.pieces.iter().flat_map(|p| &p.pos);
    let centre = all().fold(Vec3::INFINITY, |a, p| a.min(*p)).midpoint(all().fold(Vec3::NEG_INFINITY, |a, p| a.max(*p)));
    match build(d.pieces, recipes, raw, 1.0) {
        Ok((mut model, _)) => {
            model.centre = centre;
            model.surfaces = surfaces;
            m.whole = Some(model);
        }
        Err(e) => unreachable!("the heroine can't be built: {e}"),
    }
}

// Skeleton

fn skeleton(d: &mut Doll) {
    let hips = d.bone("Hips", None, vec3(0.0, 0.93, 0.0));
    let spine = d.bone("Spine", Some(hips), vec3(0.0, 1.03, 0.0));
    let chest = d.bone("Chest", Some(spine), vec3(0.0, 1.14, -0.005));
    let neck = d.bone("Neck", Some(chest), vec3(0.0, 1.335, -0.014));
    d.bone("Head", Some(neck), vec3(0.0, 1.41, -0.006));
    for (s, side) in [(1.0, "Left"), (-1.0, "Right")] {
        let shoulder = d.bone(&format!("{side}Shoulder"), Some(chest), vec3(s * 0.035, 1.305, -0.01));
        let mut last = d.bone(&format!("{side}UpperArm"), Some(shoulder), arm(s, 0.0));
        last = d.bone(&format!("{side}LowerArm"), Some(last), arm(s, 0.25));
        last = d.bone(&format!("{side}Hand"), Some(last), arm(s, 0.475));
        d.bone(&format!("{side}Fingers"), Some(last), arm(s, 0.555));
        let leg = d.bone(&format!("{side}UpperLeg"), Some(hips), vec3(s * 0.076, 0.90, 0.0));
        let shin = d.bone(&format!("{side}LowerLeg"), Some(leg), vec3(s * 0.082, 0.485, 0.004));
        let foot = d.bone(&format!("{side}Foot"), Some(shin), vec3(s * 0.085, 0.085, -0.014));
        d.bone(&format!("{side}Toes"), Some(foot), vec3(s * 0.09, 0.025, 0.085));
    }
}

/// Along the arm, `far` metres from the shoulder joint. It hangs away from the body at rest.
const ARM: Vec3 = vec3(0.5736, -0.8192, 0.0);
fn arm(s: f32, far: f32) -> Vec3 {
    vec3(s * (0.142 + ARM.x * far), 1.292 + ARM.y * far, -0.012)
}

fn balls(d: &Doll) -> Vec<Ball> {
    let b = |name: &str, at: Vec3, radius: f32| Ball { bone: d.find(name), at: at.to_array(), radius };
    let mut all = vec![
        b("Head", SKULL - d.place(d.find("Head")), 0.098),
        b("Chest", vec3(0.0, 0.10, 0.0), 0.105), b("Chest", vec3(0.075, 0.12, -0.005), 0.085), b("Chest", vec3(-0.075, 0.12, -0.005), 0.085),
        b("Chest", vec3(0.0, 0.0, 0.0), 0.10), b("Spine", vec3(0.0, 0.0, 0.0), 0.10), b("Hips", vec3(0.0, 0.0, -0.01), 0.125),
    ];
    for side in ["Left", "Right"] {
        for k in [0.08, 0.18, 0.28, 0.38] {
            all.push(b(&format!("{side}UpperLeg"), Vec3::NEG_Y * k, 0.085 - k * 0.04));
        }
        for k in [0.05, 0.16] {
            all.push(b(&format!("{side}LowerLeg"), Vec3::NEG_Y * k, 0.07));
        }
        all.push(b(&format!("{side}UpperArm"), Vec3::ZERO, 0.062));
    }
    all
}

// Head

/// Shape of the head, by height from the chin: half width, front, back, and how square it is.
fn head_ring(h: f32) -> [f32; 4] {
    [
        curve(&[(0.0, 0.0), (0.012, 0.0105), (0.04, 0.0212), (0.10, 0.0362), (0.18, 0.0540), (0.28, 0.0700), (0.40, 0.0785), (0.55, 0.0825), (0.70, 0.0825), (0.82, 0.073), (0.92, 0.050), (0.975, 0.027), (1.0, 0.0)], h),
        curve(&[(0.0, 0.058), (0.012, 0.0665), (0.05, 0.0715), (0.10, 0.0705), (0.145, 0.0700), (0.175, 0.0735), (0.21, 0.0745), (0.27, 0.0785), (0.34, 0.0785), (0.41, 0.0770), (0.50, 0.0815), (0.60, 0.0860), (0.70, 0.0855), (0.80, 0.0765), (0.90, 0.0550), (0.97, 0.026), (1.0, -0.012)], h),
        curve(&[(0.0, 0.050), (0.012, 0.030), (0.05, 0.006), (0.12, -0.026), (0.20, -0.056), (0.30, -0.085), (0.45, -0.108), (0.60, -0.113), (0.75, -0.104), (0.88, -0.076), (0.97, -0.040), (1.0, -0.012)], h),
        curve(&[(0.0, 2.0), (0.10, 1.85), (0.30, 2.05), (0.5, 2.2), (1.0, 2.0)], h),
    ]
}

/// A point of the head: `a` goes around it from the front, `h` up from the chin.
/// The lower face is shorter than on a real person: heights above the chin as drawn, turned into those on the head, and back.
const EYES_AT: f32 = 0.1008;
const SHORT: f32 = 0.83;
fn shorter(y: f32) -> f32 {
    if y < EYES_AT { EYES_AT - (EYES_AT - y) * SHORT } else { y }
}
fn longer(y: f32) -> f32 {
    if y < EYES_AT { EYES_AT - (EYES_AT - y) / SHORT } else { y }
}
fn head_at(a: f32, h: f32) -> Vec3 {
    let [w, front, back, square] = head_ring(h);
    let middle = (front * 0.42 + back * 0.58).min(curve(&[(0.0, 0.05), (0.2, 0.012), (0.4, -0.012), (1.0, -0.012)], h));
    let bend = |v: f32| v.signum() * v.abs().powf(2.0 / square);
    let (s, c) = a.sin_cos();
    let mut p = vec3(w * bend(s), CHIN + shorter(h * HEAD), if c > 0.0 { middle + (front - middle) * bend(c) } else { middle + (middle - back) * bend(c) });
    if c > 0.0 {
        // The nose: a small, soft tip.
        let long = curve(&[(0.225, 0.0), (0.25, 0.45), (0.272, 1.0), (0.30, 0.86), (0.36, 0.42), (0.44, 0.10), (0.50, 0.0)], h);
        let wide = curve(&[(0.24, 0.0075), (0.30, 0.0062), (0.42, 0.006)], h);
        p.z += 0.0145 * long * (-(p.x / wide).powi(2)).exp();
        // Eyes lie a little deeper, and lips stand out.
        let eye = ((p.x.abs() - 0.036) / 0.021).powi(2) + ((h - 0.415) / 0.06).powi(2);
        p.z -= 0.0035 * (-eye).exp();
        let lips = (p.x / 0.013).powi(2);
        p.z += 0.0022 * (-lips).exp() * ((-((h - 0.187) / 0.010).powi(2)).exp() + (-((h - 0.163) / 0.011).powi(2)).exp());
    }
    p
}

/// The part of the face that has a picture, in metres.
const FACE_WIDE: f32 = 0.17;
const FACE_LOW: f32 = CHIN - 0.008;

fn head(d: &mut Doll) {
    let (nu, nv) = (96, 76);
    let bone = d.find("Head");
    // More points at the front, where the nose is.
    let angle = |i: usize| { let u = i as f32 / nu as f32 * TAU; PI + u + 0.5 * u.sin() };
    let height = |j: usize| { let t = 1.0 - j as f32 / nv as f32; 0.5 - 0.5 * (t * PI).cos() * (1.0 - 0.35 * (t * PI).sin()) };
    let on_face = |i: usize, j: usize| {
        [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].iter().all(|(i, j)| {
            let p = head_at(angle(*i), height(*j));
            angle(*i).cos() > 0.12 && p.x.abs() < FACE_WIDE * 0.5 && p.y > FACE_LOW && p.y < FACE_LOW + FACE_WIDE
        })
    };
    let calm = |n: Vec3, p: Vec3| {
        // Light sees a much simpler head than there is, so that its shade stays clean.
        let ball = ((p - vec3(0.0, 1.505, -0.03)) / vec3(0.088, 0.135, 0.105).powf(2.0)).normalize();
        n.lerp(ball, 0.82)
    };
    d.net_of(|i, j| Some(if on_face(i, j) { FACE } else { SKIN }), nu, nv, true, |i, j| {
        let p = head_at(angle(i), height(j));
        Knot { at: p, uv: vec2(p.x / FACE_WIDE + 0.5, 1.0 - (p.y - FACE_LOW) / FACE_WIDE), who: vec![(bone, 1.0)] }
    }, calm);
    for s in [-1.0, 1.0] {
        // Ears: a rim around a hollow.
        d.net(SKIN, 16, 10, true, |i, j| {
            let (a, t) = (i as f32 / 16.0 * TAU, j as f32 / 10.0);
            let r = (t * PI).sin().max(0.0).powf(0.7);
            let hollow = 0.6 * smooth(0.45, 0.0, t);
            let y = a.sin() * r * 0.029 * if a.sin() > 0.0 { 1.0 } else { 0.92 };
            let z = a.cos() * r * 0.0165 * (1.0 + 0.25 * a.sin());
            let out = 0.012 * (0.5 - t) * (1.0 - hollow * (1.0 - r).max(0.0) * 2.0);
            Knot { at: vec3(s * (0.0815 + out - z * 0.25), 1.497 + y, -0.018 + s * z * s - y * 0.12), uv: vec2(0.5, 0.5), who: vec![(bone, 1.0)] }
        }, |n, _| n);
    }
    if let Some(p) = d.pieces.get_mut(SKIN) {
        mend(p);
    }
    let (chest, neck) = (d.find("Chest"), d.find("Neck"));
    let r = |y: f32, z: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(0.0, y, z), x, dz, w);
    d.limb(NECK, &[
        r(1.47, -0.022, 0.040, 0.042, &[(bone, 1.0)]), r(1.43, -0.020, 0.0405, 0.043, &[(bone, 0.8), (neck, 0.2)]), r(1.39, -0.016, 0.040, 0.041, &[(bone, 0.3), (neck, 0.7)]),
        r(1.35, -0.014, 0.043, 0.042, &[(neck, 0.8), (chest, 0.2)]), r(1.32, -0.012, 0.060, 0.050, &[(chest, 1.0)]), r(1.29, -0.010, 0.10, 0.06, &[(chest, 1.0)]),
    ], 24, Vec3::X, |_, _| 0.0);
}

/// Turn triangles so that they agree with the directions of their corners.
fn mend(p: &mut Piece) {
    for t in p.indices.chunks_exact_mut(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
        let flat = (p.pos[b] - p.pos[a]).cross(p.pos[c] - p.pos[a]);
        if flat.dot(p.normal[a] + p.normal[b] + p.normal[c]) < 0.0 {
            t.swap(1, 2);
        }
    }
}

// Hair

/// Around the head: `turn` in degrees from the front towards her left, `up` in degrees from the middle, `out` metres above the skull.
fn scalp(turn: f32, up: f32, out: f32) -> Vec3 {
    let (t, u) = (turn.to_radians(), up.to_radians());
    let dir = vec3(t.sin() * u.cos(), u.sin(), t.cos() * u.cos());
    SKULL + dir * (SKULL_SIZE + Vec3::splat(out))
}

struct Lock<'a> {
    path: &'a [Vec3],
    wide: f32,
    thick: f32,
    /// How far along it is widest, and how pointed it gets.
    root: f32,
    /// Curls the ends, in metres.
    twist: f32,
    seed: i32,
    rows: usize,
    sides: usize,
}

/// Bones that carry hair, with the height at which each begins.
struct Tress {
    bones: Vec<u16>,
    points: Vec<Vec3>,
}

impl Tress {
    /// Which bones move a point `along` this tress, measured by the nearest place on it.
    fn at(&self, p: Vec3) -> (f32, Vec<(u16, f32)>) {
        let (mut best, mut place) = (f32::MAX, 0.0);
        for (i, w) in self.points.windows(2).enumerate() {
            let ab = w[1] - w[0];
            let t = (p - w[0]).dot(ab) / ab.length_squared();
            let t = if i == 0 { t.min(1.0) } else if i + 2 == self.points.len() { t.max(0.0) } else { t.clamp(0.0, 1.0) };
            let near = p.distance(w[0] + ab * t.clamp(0.0, 1.0));
            if near < best {
                (best, place) = (near, i as f32 + t);
            }
        }
        // Halfway along a bone it is moved by that bone alone.
        let x = place - 0.5;
        if x <= -0.5 {
            return (best, vec![(self.bones[0], 0.0)]);
        }
        let i = x.floor();
        let f = smooth(0.0, 1.0, x - i);
        let last = self.bones.len() as f32 - 1.0;
        if i < 0.0 {
            // The part before the first bone stays with the head.
            return (best, vec![(self.bones[0], smooth(-0.5, 0.5, x))]);
        }
        (best, vec![(self.bones[i.min(last) as usize], 1.0 - f), (self.bones[(i + 1.0).min(last) as usize], f)])
    }
}

fn lock(d: &mut Doll, l: &Lock, who: &dyn Fn(Vec3) -> Weights) {
    let n = l.rows;
    let u0 = luck(l.seed);
    let du = (l.wide / 0.16).clamp(0.02, 0.35);
    let out = |p: Vec3| {
        let c = if p.y > SKULL.y { SKULL } else { vec3(0.0, p.y, -0.02 - (SKULL.y - p.y).min(0.3) * 0.08) };
        (p - c).normalize_or(Vec3::Z)
    };
    let frames: Vec<(Vec3, Vec3, Vec3, f32, f32)> = (0..=n).map(|j| {
        let t = j as f32 / n as f32;
        let way = (through(l.path, (t + 0.02).min(1.0)) - through(l.path, (t - 0.02).max(0.0))).normalize_or(Vec3::NEG_Y);
        let mut p = through(l.path, t);
        let o = out(p);
        let side = way.cross(o).normalize_or(Vec3::X);
        p += side * (t * 7.0 + l.seed as f32).sin() * l.twist * t * t;
        let up = side.cross(way);
        let w = smooth(-0.12, l.root, t) * (1.0 - smooth(0.45, 1.25, t)).max(0.0) * if t > 0.72 { ((1.0 - t) / 0.28).powf(0.75) } else { 1.0 };
        (p, side, up, l.wide * 0.5 * w, l.thick * w.sqrt().min(1.0) * if t > 0.9 { (1.0 - t) / 0.1 } else { 1.0 })
    }).collect();
    let sides = l.sides;
    d.net(HAIR, sides, n, true, |i, j| {
        let (p, side, up, w, h) = frames[j];
        let u = i as f32 / sides as f32;
        let (s, c) = (u * TAU).sin_cos();
        // Rounded above with a hint of a ridge, flatter below.
        let high = if c > 0.0 { c * (0.75 + 0.25 * c) } else { c * 0.45 };
        Knot { at: p - side * s * w + up * high * h, uv: vec2(u0 + u * du * 2.0, j as f32 / n as f32), who: who(p) }
    }, |n, p| {
        // Half the shape of the whole head, so that light falls on it as on one mass and not on noodles.
        n.lerp(out(p), 0.66)
    });
}

/// Returns the triangles that throw the painted shade on the forehead.
fn hair(d: &mut Doll, look: &Look) -> std::ops::Range<usize> {
    let bone = d.find("Head");
    let whole = move |_: Vec3| vec![(bone, 1.0)];
    let short = look.style == 2;
    let tail = look.style == 1;

    // What lies below everything, so that no skin shows between the locks.
    d.net(HAIR, 48, 22, true, |i, j| {
        let turn = 180.0 + i as f32 / 48.0 * 360.0;
        let front = smooth(0.35, 0.92, turn.to_radians().cos());
        let low = -48.0 + 86.0 * front;
        let up = 90.0 - (90.0 - low) * (j as f32 / 22.0);
        Knot { at: scalp(turn, up, 0.003 - 0.006 * (j as f32 / 22.0).powi(4)), uv: vec2(i as f32 / 48.0 * 3.0, j as f32 / 22.0 * 0.55), who: vec![(bone, 1.0)] }
    }, |n, _| n);

    // Its inside, which shows beside the neck.
    d.net(HAIR, 32, 12, true, |i, j| {
        let turn = 180.0 - i as f32 / 32.0 * 360.0;
        let front = smooth(0.35, 0.92, turn.to_radians().cos());
        let up = 90.0 - (138.0 - 86.0 * front) * (j as f32 / 12.0);
        Knot { at: scalp(turn, up, -0.004 * (j as f32 / 12.0)), uv: vec2(i as f32 / 32.0 * 2.0, 0.05), who: vec![(bone, 1.0)] }
    }, |n, _| n);

    // Bones for what hangs down.
    let mut tresses: Vec<Tress> = vec![];
    let add = |tresses: &mut Vec<Tress>, d: &mut Doll, name: &str, points: Vec<Vec3>, how: [f32; 5]| {
        let bones = d.chain(name, bone, &points, how);
        tresses.push(Tress { bones, points });
    };
    let hang = |turn: f32, end: f32, count: usize, flare: f32| -> Vec<Vec3> {
        let top = scalp(turn, -8.0, 0.012);
        (0..=count).map(|i| {
            let t = i as f32 / count as f32;
            let y = top.y + (end - top.y) * t;
            let spread = 1.0 + flare * t;
            vec3(top.x * spread, y, top.z * spread - 0.035 * (t * PI).sin() * 0.4)
        }).collect()
    };
    let length = if short { 1.36 } else { 0.98 };
    if !tail {
        for turn in [-172.0, -144.0, -114.0, 114.0, 144.0, 172.0f32] {
            add(&mut tresses, d, &format!("HairBack{}_", if turn < 0.0 { 'R' } else { 'L' }.to_string() + &(turn.abs() as i32).to_string()),
                hang(turn, length + 0.04 * luck(turn as i32), if short { 2 } else { 5 }, 0.25), [70.0, 5.0, 1.2, 1.1, 0.02]);
        }
    }
    let knot = vec3(0.0, 1.605, -0.135);
    let tail_path = [knot, knot + vec3(0.0, 0.028, -0.055), knot + vec3(0.0, -0.03, -0.125), knot + vec3(0.0, -0.15, -0.155), knot + vec3(0.0, -0.29, -0.150), knot + vec3(0.0, -0.43, -0.125), knot + vec3(0.0, -0.56, -0.115)];
    if tail {
        add(&mut tresses, d, "HairTail", tail_path[1..].to_vec(), [55.0, 4.5, 1.5, 1.2, 0.03]);
    }
    let side_low = if short { 1.42 } else { 1.22 };
    for s in [-1.0, 1.0f32] {
        let p = scalp(s * 66.0, 4.0, 0.010);
        let points: Vec<Vec3> = (0..=3).map(|i| { let t = i as f32 / 3.0; vec3(p.x + s * 0.012 * (t * 3.0).sin(), p.y + (side_low - p.y) * t, p.z + 0.018 * t) }).collect();
        add(&mut tresses, d, if s < 0.0 { "HairSideR" } else { "HairSideL" }, points, [80.0, 5.0, 1.2, 0.9, 0.012]);
    }
    let fringe_bones = tresses.len();
    for (name, turn) in [("HairFrontR", -34.0), ("HairFront", 0.0), ("HairFrontL", 34.0)] {
        add(&mut tresses, d, name, vec![scalp(turn, 40.0, 0.012), scalp(turn, 16.0, 0.018), scalp(turn, -2.0, 0.020)], [170.0, 9.0, 0.6, 0.7, 0.008]);
    }
    let (hanging, front) = tresses.split_at(fringe_bones);
    let carried = |set: &'static str| {
        let all: Vec<&Tress> = if set == "front" { front.iter().collect() } else { hanging.iter().collect() };
        move |p: Vec3| -> Weights {
            let mut near: Vec<(f32, Weights)> = all.iter().map(|t| t.at(p)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let [a, b] = [&near[0], &near[1.min(near.len() - 1)]];
            let k = b.0 / (a.0 + b.0 + 1e-5);
            let mut all: Weights = vec![];
            for (share, set) in [(k, &a.1), (1.0 - k, &b.1)] {
                for (bone, w) in set {
                    all.push((*bone, w * share));
                }
            }
            let sum: f32 = all.iter().map(|w| w.1).sum();
            all.push((bone, (1.0 - sum).max(0.0)));
            // The smallest share is dropped, so the head comes first where it matters.
            all
        }
    };

    let fall = |turn: f32, end: f32, out: f32, lean: f32, seed: i32| -> Vec<Vec3> {
        // From the crown over the head, then straight down with a slow wave.
        let start = CROWN + vec3(turn.to_radians().sin() * 0.02, 0.0, turn.to_radians().cos() * 0.02);
        let mut p = vec![start, scalp(turn, 62.0, out), scalp(turn, 34.0, out + 0.002), scalp(turn, 6.0, out + 0.003)];
        let edge = scalp(turn + lean * 0.2, -14.0, out + 0.003);
        p.push(edge);
        let steps = ((edge.y - end) / 0.075).ceil().max(1.0) as i32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let y = edge.y + (end - edge.y) * t;
            let neck = (-((y - 1.37) / 0.06).powi(2)).exp() * 0.012;
            let r = 1.0 + 0.30 * t + 0.10 * (t * 5.0 + luck(seed) * 6.0).sin() * t;
            let a = (turn + lean * t).to_radians();
            let flat = vec2(edge.x, edge.z).length();
            // It lies on the back, which is flatter than the head.
            p.push(vec3(a.sin() * flat * r * (1.0 + 0.15 * t), y, a.cos() * (flat * r - neck) * (1.0 + 0.02 * t) - 0.008 * t));
        }
        p
    };
    let mut seed = 10;
    let mut next = || { seed += 1; seed };

    // The long mass at the back, in layers.
    if !tail {
        for (layer, count) in [(0, 17), (1, 19), (2, 15)] {
            for i in 0..count {
                let s = next();
                let turn = 84.0 + (i as f32 + 0.5 + (luck(s) - 0.5) * 0.7) / count as f32 * 192.0;
                let end = length + 0.02 + 0.11 * luck(s + 900) + layer as f32 * if short { 0.02 } else { 0.10 };
                let path = fall(turn, end, 0.004 + layer as f32 * 0.006, (luck(s + 50) - 0.5) * 16.0, s);
                lock(d, &Lock { path: &path, wide: 0.046 + 0.018 * luck(s + 7), thick: 0.0095, root: 0.16, twist: 0.018, seed: s, rows: if short { 16 } else { 26 }, sides: 8 }, &carried("hanging"));
            }
        }
    } else {
        // Combed back to the knot.
        for i in 0..30 {
            let s = next();
            let turn = 62.0 + (i as f32 + 0.5) / 30.0 * 236.0;
            let side = turn.to_radians().sin();
            let low = if turn.to_radians().cos() < -0.2 { -40.0 } else { -12.0 + 10.0 * luck(s) };
            let path = [scalp(turn, low, 0.001), scalp(turn + side * 14.0, low * 0.4 + 12.0, 0.006), scalp(180.0 - side * 32.0, 34.0, 0.008), knot + vec3(side * 0.014, 0.0, 0.012)];
            lock(d, &Lock { path: &path, wide: 0.040, thick: 0.007, root: 0.1, twist: 0.0, seed: s, rows: 14, sides: 8 }, &whole);
        }
        for i in 0..34 {
            let s = next();
            let a = i as f32 * 2.4;
            let r = 0.030 * ((i as f32 + 0.5) / 34.0).sqrt();
            let end = 0.72 + 0.28 * luck(s + 4);
            let path: Vec<Vec3> = (0..=9).map(|k| {
                let t = k as f32 / 9.0;
                let swell = (t * PI * 0.9).sin() * 1.5 + 0.25;
                through(&tail_path, t * end) + vec3(a.sin() * r * swell, a.cos() * r * 0.4, a.cos() * r * swell)
            }).collect();
            lock(d, &Lock { path: &path, wide: 0.036, thick: 0.009, root: 0.12, twist: 0.022, seed: s, rows: 24, sides: 8 }, &carried("hanging"));
        }
        for k in 0..2 {
            let y = k as f32 * 0.011;
            let ring: Vec<Vec3> = (0..=10).map(|i| { let a = i as f32 / 10.0 * TAU; knot + vec3(a.sin() * 0.023, a.cos() * 0.020 + y, -0.006 - y * 0.8) }).collect();
            d.cord(SCARF, &ring, 0.0065, whole);
        }
    }
    // Over the top and down to the ears.
    if !tail {
        for i in 0..20 {
            let s = next();
            let turn = 58.0 + (i as f32 + 0.5 + (luck(s) - 0.5) * 0.6) / 20.0 * 244.0;
            let end = 1.46 - 0.10 * luck(s + 3);
            lock(d, &Lock { path: &fall(turn, end, 0.021, (luck(s + 9) - 0.5) * 14.0, s), wide: 0.050, thick: 0.009, root: 0.2, twist: 0.012, seed: s, rows: 18, sides: 8 }, &carried("hanging"));
        }
    }
    // Beside the face, in front of the ears.
    for s in [-1.0, 1.0f32] {
        for (k, turn, end, wide) in [(0, 50.0, side_low + 0.02, 0.024), (1, 60.0, side_low - 0.03, 0.032), (2, 71.0, side_low + 0.05, 0.034), (3, 82.0, side_low + 0.09, 0.036), (4, 55.0, side_low + 0.13, 0.017)] {
            let seed = next();
            let p = scalp(s * turn, -6.0, 0.010);
            let start = CROWN + vec3(s * 0.012, 0.0, 0.034);
            let mut path = vec![start, scalp(s * (turn - 12.0), 58.0, 0.016), scalp(s * (turn - 2.0), 28.0, 0.017), p];
            for i in 1..=4 {
                let t = i as f32 / 4.0;
                path.push(vec3(p.x * (1.0 - 0.10 * t) + s * 0.010 * (t * 4.0 + k as f32).sin(), p.y + (end - p.y) * t, p.z + 0.020 * t - 0.010 * (t * PI).sin()));
            }
            lock(d, &Lock { path: &path, wide, thick: 0.008, root: 0.2, twist: 0.010, seed, rows: 24, sides: 8 }, &carried("hanging"));
        }
    }
    // The fringe, parted a little to her right.
    let from = d.pieces[HAIR].indices.len();
    let locks: [(f32, f32, f32, f32); 15] = [
        // From where, to where (degrees), down to (degrees), width.
        (-46.0, -58.0, -16.0, 0.026), (-38.0, -47.0, -9.0, 0.030), (-30.0, -37.0, 0.0, 0.030), (-22.0, -27.0, 4.0, 0.030), (-15.0, -16.0, 1.0, 0.026),
        (-9.0, -5.0, 6.0, 0.024), (-6.0, 5.0, -1.0, 0.026), (-3.0, 14.0, 5.0, 0.030), (4.0, 23.0, 1.0, 0.030), (12.0, 32.0, 4.0, 0.030), (22.0, 41.0, -3.0, 0.030),
        (32.0, 50.0, -10.0, 0.028), (42.0, 59.0, -18.0, 0.024), (-26.0, -21.0, 9.0, 0.022), (16.0, 28.0, 10.0, 0.022),
    ];
    for (i, (a, b, low, wide)) in locks.into_iter().enumerate() {
        let s = next();
        let high = if i >= 13 { 0.006 } else { 0.0 };
        let start = CROWN + vec3(a * 0.0006 - 0.01, 0.0, 0.03);
        let path = [start, scalp(a * 0.8, 64.0, 0.017 + high), scalp(a, 44.0, 0.022 + high), scalp(a + (b - a) * 0.5, 24.0, 0.024 + high), scalp(b, low + 4.0, 0.018 + high), scalp(b + (b - a) * 0.25, low - 7.0, 0.012 + high)];
        lock(d, &Lock { path: &path, wide: wide * 1.12, thick: 0.0075, root: 0.25, twist: 0.004, seed: s, rows: 20, sides: 8 }, &carried("front"));
    }
    let to = d.pieces[HAIR].indices.len();
    // Single strands that have come loose.
    for i in 0..58 {
        let s = next();
        let turn = i as f32 / 58.0 * 360.0 + 9.0 * luck(s);
        let ahead = turn.to_radians().cos();
        if ahead > 0.55 {
            let b = if turn > 180.0 { turn - 360.0 } else { turn };
            let low = 8.0 - 22.0 * luck(s + 2);
            let path = [scalp(b * 0.5, 66.0, 0.020), scalp(b * 0.8, 40.0, 0.028), scalp(b, 18.0, 0.030), scalp(b * 1.15 + 6.0 * (luck(s + 5) - 0.5), low, 0.021)];
            lock(d, &Lock { path: &path, wide: 0.0032, thick: 0.0012, root: 0.2, twist: 0.006, seed: s, rows: 14, sides: 4 }, &carried("front"));
        } else if !tail {
            let end = if short { 1.40 } else { 1.05 } + 0.3 * luck(s + 1) * if short { 0.2 } else { 1.0 };
            lock(d, &Lock { path: &fall(turn, end, 0.027, 20.0 * (luck(s + 3) - 0.5), s), wide: 0.0042, thick: 0.0016, root: 0.2, twist: 0.03, seed: s, rows: 20, sides: 4 }, &carried("hanging"));
        }
    }
    // Two that stand up.
    for (seed, reach) in [(5, 1.0), (6, 0.66)] {
        let c = CROWN + vec3(0.0, 0.004, 0.012);
        let path = [c, c + vec3(0.006, 0.030, 0.006) * reach, c + vec3(0.030, 0.046, 0.018) * reach, c + vec3(0.062, 0.030, 0.026) * reach, c + vec3(0.075, 0.010, 0.030) * reach];
        lock(d, &Lock { path: &path, wide: 0.011 * reach, thick: 0.004, root: 0.3, twist: 0.0, seed, rows: 14, sides: 6 }, &whole);
    }
    // A flower with a ribbon above her left ear.
    let at = scalp(62.0, 22.0, 0.037);
    let look_out = Quat::from_rotation_arc(Vec3::Y, (at - SKULL).normalize());
    for ring in 0..2 {
        for i in 0..5 {
            let a = (i as f32 + ring as f32 * 0.5) / 5.0 * TAU;
            let (reach, lift) = if ring == 0 { (0.021, 0.0) } else { (0.013, 0.004) };
            d.net(PETAL, 8, 6, true, |i, j| {
                let (b, h) = (i as f32 / 8.0 * TAU, j as f32 / 6.0 * PI);
                let p = vec3(b.sin() * h.sin() * 0.55, h.cos() * 0.13, b.cos() * h.sin() * 0.62 + 0.55);
                let cup = p.z * p.z * 0.30;
                let p = Quat::from_rotation_y(a) * (vec3(p.x, p.y + cup, p.z) * reach);
                Knot { at: at + look_out * (p + Vec3::Y * lift), uv: vec2(0.5, (p.length() / 0.026).min(1.0)), who: vec![(bone, 1.0)] }
            }, |n, _| n);
        }
    }
    d.bead(GOLD, at + look_out * vec3(0.0, 0.007, 0.0), Vec3::splat(0.0052), Quat::IDENTITY, bone);
    from..to
}

// Clothes

fn clothes(d: &mut Doll) {
    let f = |n: &str| d.find(n);
    let (hips, spine, chest, neck, head) = (f("Hips"), f("Spine"), f("Chest"), f("Neck"), f("Head"));
    let r = |y: f32, z: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(0.0, y, z), x, dz, w);

    // Coat, above the belt.
    d.limb(COAT, &[
        r(1.352, -0.014, 0.048, 0.046, &[(chest, 0.7), (neck, 0.3)]), r(1.335, -0.014, 0.078, 0.056, &[(chest, 1.0)]), r(1.313, -0.013, 0.122, 0.068, &[(chest, 1.0)]),
        r(1.278, -0.008, 0.152, 0.083, &[(chest, 1.0)]), r(1.235, 0.000, 0.149, 0.099, &[(chest, 1.0)]), r(1.185, 0.004, 0.138, 0.107, &[(chest, 1.0)]),
        r(1.130, 0.001, 0.121, 0.094, &[(chest, 0.6), (spine, 0.4)]), r(1.080, 0.000, 0.108, 0.084, &[(spine, 1.0)]), r(1.035, 0.000, 0.108, 0.085, &[(spine, 0.5), (hips, 0.5)]),
    ], 48, Vec3::X, |u, t| 0.010 * smooth(0.55, 0.95, t) * (u * TAU * 11.0 + (t * 9.0).sin()).sin());
    // Each part has its own place in the picture of the coat.
    d.move_picture(COAT, 0, |uv| vec2(uv.x, uv.y * 0.25));
    // Hips below it.
    d.limb(LEGS, &[
        r(1.03, 0.0, 0.104, 0.082, &[(hips, 1.0)]), r(0.97, -0.004, 0.124, 0.099, &[(hips, 1.0)]), r(0.91, -0.006, 0.132, 0.104, &[(hips, 1.0)]), r(0.86, -0.004, 0.105, 0.088, &[(hips, 1.0)]), r(0.835, 0.0, 0.03, 0.05, &[(hips, 1.0)]),
    ], 32, Vec3::X, |_, _| 0.0);

    skirt(d, hips);
    // Belt with a buckle.
    d.limb(BOOTS, &[r(1.066, 0.0, 0.106, 0.083, &[(spine, 0.6), (hips, 0.4)]), r(1.064, 0.0, 0.1145, 0.0915, &[(spine, 0.6), (hips, 0.4)]), r(1.046, 0.0, 0.1155, 0.0925, &[(hips, 0.7), (spine, 0.3)]), r(1.028, 0.0, 0.1155, 0.0925, &[(hips, 1.0)]), r(1.026, 0.0, 0.108, 0.084, &[(hips, 1.0)])], 40, Vec3::X, |_, _| 0.0);
    let square = |c: Vec3, x: f32, y: f32| [vec3(-x, y, 0.0), vec3(0.0, y * 1.06, 0.001), vec3(x, y, 0.0), vec3(x * 1.05, 0.0, 0.0), vec3(x, -y, 0.0), vec3(0.0, -y * 1.06, 0.001), vec3(-x, -y, 0.0), vec3(-x * 1.05, 0.0, 0.0), vec3(-x, y, 0.0)].map(|p| p + c);
    d.cord(GOLD, &square(vec3(0.0, 1.046, 0.0965), 0.024, 0.020), 0.0036, move |_| vec![(hips, 1.0)]);
    d.cord(GOLD, &[vec3(-0.002, 1.046, 0.098), vec3(0.012, 1.046, 0.100), vec3(0.025, 1.046, 0.097)], 0.0024, move |_| vec![(hips, 1.0)]);
    // A pouch on her right side.
    let at = vec3(-0.116, 0.985, 0.030);
    let out = Quat::from_rotation_y(-1.25);
    d.net(BOOTS, 24, 12, true, |i, j| {
        let (a, h) = (i as f32 / 24.0 * TAU, j as f32 / 12.0 * PI);
        let b = |v: f32, p: f32| v.signum() * v.abs().powf(p);
        let q = vec3(b(a.sin(), 0.45) * b(h.sin(), 0.35) * 0.042, b(h.cos(), 0.5) * 0.038, b(a.cos(), 0.5) * b(h.sin(), 0.35) * 0.018);
        Knot { at: at + out * q, uv: vec2(i as f32 / 24.0, j as f32 / 12.0), who: vec![(hips, 1.0)] }
    }, |n, _| n);
    d.bead(GOLD, at + out * vec3(0.0, -0.004, 0.019), vec3(0.006, 0.006, 0.004), out, hips);
    // Two rows of buttons with cords between them.
    for (i, y) in [1.225, 1.175, 1.125, 1.080].into_iter().enumerate() {
        let zs = [0.1065, 0.1125, 0.0965, 0.0855][i];
        let x = [0.040, 0.037, 0.031, 0.027][i];
        for s in [-1.0, 1.0] {
            d.bead(GOLD, vec3(s * x, y, zs), vec3(0.0070, 0.0070, 0.0040), Quat::IDENTITY, if i < 3 { chest } else { spine });
        }
        let b = if i < 3 { chest } else { spine };
        d.cord(GOLD, &[vec3(-x, y, zs + 0.002), vec3(-x * 0.4, y - 0.005, zs + 0.0065), vec3(x * 0.4, y - 0.005, zs + 0.0065), vec3(x, y, zs + 0.002)], 0.0013, move |_| vec![(b, 1.0)]);
    }

    for (s, side) in [(1.0, "Left"), (-1.0, "Right")] {
        let f = |n: &str| d.find(&format!("{side}{n}"));
        let (shoulder, upper, lower, hand, fingers) = (f("Shoulder"), f("UpperArm"), f("LowerArm"), f("Hand"), f("Fingers"));
        let (thigh, shin, foot, toes) = (f("UpperLeg"), f("LowerLeg"), f("Foot"), f("Toes"));
        let a = |far: f32| arm(s, far);
        let w = |far: f32, x: f32, z: f32, w: &[(u16, f32)]| ring_at(a(far), x, z, w);
        // Sleeve, wider at the shoulder and with folds at the elbow.
        let from = d.pieces[COAT].uv.len();
        d.limb(COAT, &[
            ring_at(vec3(s * 0.085, 1.292, -0.010), 0.030, 0.040, &[(chest, 0.6), (shoulder, 0.4)]), ring_at(vec3(s * 0.118, 1.298, -0.011), 0.050, 0.055, &[(chest, 0.3), (shoulder, 0.5), (upper, 0.2)]),
            w(0.018, 0.056, 0.059, &[(shoulder, 0.35), (upper, 0.65)]), w(0.055, 0.053, 0.055, &[(upper, 1.0)]), w(0.13, 0.044, 0.047, &[(upper, 1.0)]), w(0.205, 0.040, 0.043, &[(upper, 0.9), (lower, 0.1)]),
            w(0.25, 0.040, 0.042, &[(upper, 0.5), (lower, 0.5)]), w(0.295, 0.040, 0.042, &[(upper, 0.1), (lower, 0.9)]), w(0.37, 0.039, 0.041, &[(lower, 1.0)]), w(0.42, 0.041, 0.043, &[(lower, 1.0)]),
        ], 28, Vec3::X, move |u, t| {
            let elbow = (-((t - 0.67) / 0.14).powi(2)).exp();
            0.055 * elbow * ((t * 78.0) + (u * TAU + 1.0).sin() * 2.2).sin() + 0.022 * smooth(0.15, 0.3, t) * (u * TAU * 5.0 + t * 7.0).sin()
        });
        d.move_picture(COAT, from, |uv| vec2(uv.x, 0.25 + uv.y * 0.249));
        // Turned-back cuff with a gold edge.
        d.limb(LINING, &[w(0.458, 0.030, 0.032, &[(lower, 1.0)]), w(0.460, 0.049, 0.051, &[(lower, 1.0)]), w(0.440, 0.050, 0.052, &[(lower, 1.0)]), w(0.405, 0.049, 0.051, &[(lower, 1.0)]), w(0.388, 0.052, 0.054, &[(lower, 1.0)]), w(0.386, 0.040, 0.042, &[(lower, 1.0)])], 28, Vec3::X, |_, _| 0.0);
        for (far, x) in [(0.390, 0.0530), (0.456, 0.0505)] {
            let x_way = (Vec3::X - ARM * vec3(s, 1.0, 1.0) * s * ARM.x).normalize();
            let ring: Vec<Vec3> = (0..=16).map(|i| { let q = i as f32 / 16.0 * TAU; a(far) + x_way * q.sin() * x + Vec3::Z * q.cos() * (x + 0.002) }).collect();
            d.cord(GOLD, &ring, 0.0019, move |_| vec![(lower, 1.0)]);
        }
        make_hand(d, s, [lower, hand, fingers]);

        // Legs and boots.
        let v = |y: f32, z: f32, dx: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(s * (0.077 + dx), y, z), x, dz, w);
        d.limb(LEGS, &[
            v(0.95, -0.004, -0.016, 0.050, 0.080, &[(hips, 0.9), (thigh, 0.1)]), v(0.90, -0.005, -0.010, 0.066, 0.086, &[(hips, 0.5), (thigh, 0.5)]), v(0.83, -0.002, -0.004, 0.069, 0.083, &[(hips, 0.1), (thigh, 0.9)]), v(0.72, 0.002, 0.0, 0.062, 0.072, &[(thigh, 1.0)]),
            v(0.60, 0.004, 0.003, 0.053, 0.060, &[(thigh, 1.0)]), v(0.53, 0.007, 0.004, 0.048, 0.054, &[(thigh, 0.8), (shin, 0.2)]), v(0.485, 0.008, 0.005, 0.047, 0.053, &[(thigh, 0.5), (shin, 0.5)]), v(0.44, 0.003, 0.005, 0.046, 0.051, &[(thigh, 0.1), (shin, 0.9)]), v(0.38, -0.004, 0.006, 0.044, 0.049, &[(shin, 1.0)]),
        ], 28, Vec3::X, move |u, t| 0.012 * smooth(0.55, 0.9, t) * ((t * 60.0) + (u * TAU).sin() * 2.0).sin());
        d.limb(BOOTS, &[
            v(0.412, -0.004, 0.006, 0.042, 0.047, &[(shin, 1.0)]), v(0.416, -0.004, 0.006, 0.058, 0.063, &[(shin, 1.0)]), v(0.395, -0.005, 0.006, 0.0585, 0.0635, &[(shin, 1.0)]), v(0.355, -0.006, 0.006, 0.054, 0.0600, &[(shin, 1.0)]), v(0.28, -0.009, 0.007, 0.050, 0.057, &[(shin, 1.0)]),
            v(0.20, -0.011, 0.008, 0.043, 0.048, &[(shin, 1.0)]), v(0.13, -0.012, 0.008, 0.038, 0.043, &[(shin, 0.9), (foot, 0.1)]), v(0.085, -0.010, 0.009, 0.038, 0.047, &[(shin, 0.4), (foot, 0.6)]), v(0.05, -0.006, 0.010, 0.038, 0.050, &[(foot, 1.0)]),
        ], 32, Vec3::X, |u, t| 0.030 * (-((t - 0.78) / 0.10).powi(2)).exp() * (t * 95.0 + (u * TAU).cos() * 1.6).sin());
        // The foot from heel to toe, and a sole below it.
        let q = |z: f32, y: f32, x: f32, h: f32, w: &[(u16, f32)]| ring_at(vec3(s * (0.087 + 0.02 * z.max(0.0)), y, z), x, h, w);
        d.limb(BOOTS, &[
            q(-0.066, 0.046, 0.006, 0.010, &[(foot, 1.0)]), q(-0.058, 0.048, 0.026, 0.034, &[(foot, 1.0)]), q(-0.030, 0.054, 0.035, 0.044, &[(foot, 1.0)]), q(0.020, 0.054, 0.036, 0.043, &[(foot, 1.0)]), q(0.065, 0.043, 0.039, 0.030, &[(foot, 0.7), (toes, 0.3)]),
            q(0.105, 0.036, 0.040, 0.0235, &[(toes, 1.0)]), q(0.140, 0.033, 0.034, 0.019, &[(toes, 1.0)]), q(0.160, 0.030, 0.018, 0.012, &[(toes, 1.0)]), q(0.166, 0.028, 0.004, 0.004, &[(toes, 1.0)]),
        ], 24, Vec3::X, |_, _| 0.0);
        d.net(LEGS, 32, 6, true, |i, j| {
            let c = (i as f32 / 32.0 * TAU).sin_cos();
            let z = 0.050 + c.1 * 0.122;
            let wide = curve(&[(-0.072, 0.024), (-0.03, 0.036), (0.02, 0.034), (0.09, 0.044), (0.15, 0.036), (0.172, 0.02)], z);
            let (k, y) = [(0.0, 0.020), (0.94, 0.020), (1.0, 0.018), (1.0, 0.006), (0.96, 0.0), (0.5, 0.0), (0.0, 0.0)][j];
            let heel = if z < -0.004 { 0.0 } else if z < 0.03 { 0.010 * smooth(-0.004, 0.006, z) } else { 0.010 * smooth(0.07, 0.03, z) };
            let y = if j >= 3 { y + heel } else { y + 0.002 };
            Knot { at: vec3(s * (0.087 + 0.02 * z.max(0.0)) + c.0 * wide * k, y, 0.050 + c.1 * 0.122 * k), uv: vec2(0.5, 0.98), who: if z > 0.07 { vec![(toes, 1.0)] } else { vec![(foot, 1.0)] } }
        }, |n, _| n);
        // Straps with buckles.
        for (y, z, x, dz) in [(0.335, -0.0065, 0.0535, 0.0595), (0.165, -0.0115, 0.0405, 0.0455)] {
            let x0 = 0.084;
            d.limb(LINING, &[(0.009, 0.96), (0.0088, 1.045), (0.0, 1.05), (-0.0088, 1.045), (-0.009, 0.96)].map(|(dy, k)| ring_at(vec3(s * x0, y + dy, z), x * k, dz * k, &[(shin, 1.0)])), 28, Vec3::X, |_, _| 0.0);
            d.cord(GOLD, &square(vec3(s * (x0 + 0.012), y, z + dz * 1.05 + 0.0005), 0.0085, 0.0095), 0.0016, move |_| vec![(shin, 1.0)]);
        }
    }
    scarf(d, [chest, neck, head]);
    for s in [SKIN, LEGS, LINING] {
        mend(&mut d.pieces[s]);
    }
}

fn skirt(d: &mut Doll, hips: u16) {
    const OPEN: f32 = 0.30;
    let chains = 9;
    let size = |t: f32| vec2(0.110 + 0.150 * t.powf(0.85), 0.088 + 0.150 * t.powf(0.85));
    let low = |a: f32| 0.50 - 0.05 * (0.5 - 0.5 * a.cos());
    let line = |a: f32, t: f32| {
        let s = size(t);
        vec3(a.sin() * s.x, 1.050 + (low(a) - 1.050) * t, a.cos() * s.y - 0.01 * t)
    };
    let turn = |k: usize| OPEN + 0.12 + (TAU - 2.0 * OPEN - 0.24) * k as f32 / (chains - 1) as f32;
    let all: Vec<Vec<u16>> = (0..chains).map(|k| {
        let points: Vec<Vec3> = [0.10, 0.40, 0.70, 1.0].map(|t| line(turn(k), t)).to_vec();
        d.chain(&format!("Coat{k}_"), hips, &points, [60.0, 6.0, 1.5, 0.8, 0.018])
    }).collect();
    let who = |a: f32, t: f32| -> Weights {
        let k = ((a - turn(0)) / (turn(1) - turn(0))).clamp(0.0, chains as f32 - 1.001);
        let (i, f) = (k as usize, k.fract());
        let x = (t - 0.10) / 0.30 - 0.5;
        let mut w: Weights = vec![];
        for (chain, share) in [(&all[i], 1.0 - f), (&all[i + 1], f)] {
            if x < 0.0 {
                let own = smooth(-0.5, 0.0, x);
                w.push((chain[0], share * own));
            } else {
                let (j, g) = ((x as usize).min(2), smooth(0.0, 1.0, x - (x as usize).min(2) as f32));
                w.push((chain[j], share * (1.0 - g)));
                w.push((chain[(j + 1).min(2)], share * g));
            }
        }
        let sum: f32 = w.iter().map(|w| w.1).sum();
        w.push((hips, (1.0 - sum).max(0.0)));
        w
    };
    let point = |u: f32, t: f32, inside: f32| {
        let a = OPEN * (1.0 - 0.35 * (1.0 - t)) + (TAU - 2.0 * OPEN * (1.0 - 0.35 * (1.0 - t))) * u;
        let p = line(a, t);
        let fold = skirt_fold(u, t) * 0.026 * smooth(0.0, 0.7, t);
        let out = vec3(a.sin(), 0.12, a.cos());
        (a, p + out * (fold - inside))
    };
    let (nu, nv) = (132, 26);
    d.net(COAT, nu, nv, false, |i, j| {
        let (u, t) = (i as f32 / nu as f32, j as f32 / nv as f32);
        let (a, at) = point(u, t, 0.0);
        Knot { at, uv: vec2(u, 0.501 + 0.498 * t), who: who(a, t) }
    }, |n, _| n);
    // The inside, seen where it opens.
    d.net(LINING, nu, nv, false, |i, j| {
        let (u, t) = (1.0 - i as f32 / nu as f32, j as f32 / nv as f32);
        let (a, at) = point(u, t, 0.0045);
        Knot { at, uv: vec2(u, t), who: who(a, t) }
    }, |n, _| n);
    // Gold along the hem and both front edges.
    let mut edge: Vec<(f32, f32)> = (0..=8).map(|j| (0.0, 0.08 + 0.92 * j as f32 / 8.0)).collect();
    edge.extend((1..44).map(|i| (i as f32 / 44.0, 1.0)));
    edge.extend((0..=8).rev().map(|j| (1.0, 0.08 + 0.92 * j as f32 / 8.0)));
    let steps = edge.len() * 4;
    let along = |j: usize| { let e: Vec<Vec2> = edge.iter().map(|e| vec2(e.0, e.1)).collect(); through(&e, j as f32 / steps as f32) };
    let spine: Vec<(Vec3, Weights)> = (0..=steps).map(|j| { let e = along(j); let (a, p) = point(e.x.clamp(0.0, 1.0), e.y.min(1.0), 0.002); (p, who(a, e.y.min(1.0))) }).collect();
    d.net(GOLD, 6, steps, true, |i, j| {
        let (p, w) = &spine[j];
        let way = (spine[(j + 1).min(steps)].0 - spine[j.max(1) - 1].0).normalize_or(Vec3::X);
        let x = way.any_orthonormal_vector();
        let x = (vec3(p.x, 0.0, p.z).normalize_or(x) - way * way.dot(vec3(p.x, 0.0, p.z).normalize_or(x))).normalize_or(x);
        let a = i as f32 / 6.0 * TAU;
        Knot { at: *p + (x * a.sin() + x.cross(way) * a.cos()) * 0.0030, uv: vec2(0.5, 0.5), who: w.clone() }
    }, |n, _| n);
}

/// Folds of the skirt, from -1 to 1. The paint follows them too.
fn skirt_fold(u: f32, t: f32) -> f32 {
    let x = u * 13.0 + 0.5 * (u * 21.0).sin() + 0.12 * (t * 4.0).sin();
    let v = (x * TAU).sin();
    v * (1.0 - 0.25 * v) * (0.7 + 0.3 * (u * 40.0).sin())
}

fn make_hand(d: &mut Doll, s: f32, [lower, hand, fingers]: [u16; 3]) {
    // Down the arm, towards the back of the hand, and towards the thumb.
    let down = vec3(s * ARM.x, ARM.y, 0.0);
    let back = vec3(s * -ARM.y, ARM.x, 0.0);
    let thumb = Vec3::Z;
    let wrist = arm(s, 0.462);
    let p = |along: f32, out: f32, front: f32| wrist + down * along + back * out + thumb * front;
    let ring = |c: Vec3, thick: f32, wide: f32, w: &[(u16, f32)]| Ring { at: c, size: vec2(thick, wide), who: w.to_vec() };
    d.limb(SKIN, &[
        ring(p(-0.03, 0.0, 0.0), 0.018, 0.022, &[(lower, 1.0)]), ring(p(0.005, 0.0, 0.0), 0.0165, 0.0215, &[(lower, 0.4), (hand, 0.6)]), ring(p(0.030, 0.001, 0.001), 0.0165, 0.029, &[(hand, 1.0)]),
        ring(p(0.060, 0.001, 0.002), 0.0145, 0.0345, &[(hand, 1.0)]), ring(p(0.085, 0.0, 0.002), 0.0115, 0.0345, &[(hand, 1.0)]), ring(p(0.096, -0.002, 0.002), 0.006, 0.028, &[(hand, 1.0)]), ring(p(0.099, -0.002, 0.002), 0.001, 0.010, &[(hand, 1.0)]),
    ], 20, back, |_, _| 0.0);
    for (k, long) in [0.066, 0.073, 0.068, 0.053].into_iter().enumerate() {
        let z = 0.027 - k as f32 * 0.0168;
        let curl = 0.30 + k as f32 * 0.09;
        let mut at = p(0.080 - (k as f32 - 1.0).abs() * 0.004, 0.0, z);
        let mut a = 0.10f32;
        let mut rings = vec![ring(at, 0.0088, 0.0088, &[(hand, 1.0)])];
        for (i, (part, r)) in [(0.24, 0.0088), (0.20, 0.0083), (0.10, 0.0087), (0.20, 0.0077), (0.14, 0.0074), (0.08, 0.0050), (0.035, 0.0010)].into_iter().enumerate() {
            a += curl * [0.6, 0.3, 0.9, 0.2, 0.7, 0.1, 0.1][i];
            at += (down * a.cos() - back * a.sin() + thumb * -0.02 * k as f32) * long * part * 1.0;
            let near = [(hand, 0.5), (fingers, 0.5)];
            rings.push(ring(at, r, r * 0.96, if i == 0 { &near } else { &near[1..] }));
        }
        let rings: Vec<Ring> = rings.into_iter().map(|mut r| { for w in &mut r.who { if w.0 == u16::MAX { w.0 = fingers; } } r }).collect();
        d.limb(SKIN, &rings, 10, back, |_, _| 0.0);
    }
    let mut at = p(0.018, -0.004, 0.018);
    let mut rings = vec![ring(at, 0.010, 0.012, &[(hand, 1.0)])];
    for (step, r) in [(vec3(0.022, -0.006, 0.013), 0.0125), (vec3(0.022, -0.004, 0.009), 0.0098), (vec3(0.018, -0.003, 0.003), 0.0092), (vec3(0.013, -0.003, -0.001), 0.0078), (vec3(0.006, -0.002, -0.001), 0.0045), (vec3(0.0025, 0.0, 0.0), 0.0008)] {
        at += down * step.x + back * step.y + thumb * step.z;
        rings.push(ring(at, r, r, &[(hand, 1.0)]));
    }
    d.limb(SKIN, &rings, 10, back, |_, _| 0.0);
}

fn scarf(d: &mut Doll, [chest, neck, head]: [u16; 3]) {
    // Two loose loops around the neck.
    for (k, y, wide, deep, fat, high) in [(0, 1.352, 0.098, 0.090, 0.030, 0.026), (1, 1.388, 0.080, 0.076, 0.026, 0.022)] {
        let n = 64;
        d.net(SCARF, 16, n, true, |i, j| {
            let (a, q) = (i as f32 / 16.0 * TAU, j as f32 / n as f32 * TAU);
            let q2 = q + k as f32 * 2.0;
            let lump = 1.0 + 0.10 * (q2 * 5.0).sin() + 0.06 * (q2 * 11.0 + a * 2.0).sin() + 0.10 * (a * 3.0 + q2 * 4.0).sin();
            let c = vec3(q.sin() * wide, y - 0.020 * q.cos() + 0.005 * (q2 * 3.0).sin(), q.cos() * deep - 0.006);
            let out = vec3(q.sin(), 0.0, q.cos());
            let at = c - out * a.sin() * fat * lump + Vec3::Y * a.cos() * high * lump;
            Knot { at, uv: vec2(i as f32 / 16.0, j as f32 / n as f32 * 0.76), who: if k == 0 { vec![(chest, 0.75), (neck, 0.25)] } else { vec![(chest, 0.35), (neck, 0.5), (head, 0.15)] } }
        }, |n, _| n);
    }
    // Two long ends that fly behind her.
    for (k, x, long) in [(0, 0.055, 0.86), (1, -0.040, 0.70)] {
        let path: Vec<Vec3> = (0..=6).map(|i| {
            let t = i as f32 / 6.0;
            vec3(x + (x * 1.7 + 0.02) * t, 1.352 - long * t * (0.72 + 0.14 * t), -0.098 - 0.20 * t.powf(0.8) - 0.03 * (t * PI).sin())
        }).collect();
        let bones = d.chain(if k == 0 { "ScarfL" } else { "ScarfR" }, chest, &path, [16.0, 3.0, 2.0, 3.0, 0.02]);
        let tress = Tress { bones, points: path.clone() };
        let (nu, nv) = (10, 40);
        d.net(SCARF, nu * 2, nv, true, |i, j| {
            let t = j as f32 / nv as f32;
            let p = through(&path, t);
            // Around both sides of a thin cloth.
            let u = if i <= nu { i as f32 / nu as f32 } else { 2.0 - i as f32 / nu as f32 };
            let face = if i == 0 || i == nu || i == nu * 2 { 0.0 } else if i < nu { 1.0 } else { -1.0 };
            let half = 0.030 + 0.034 * smooth(0.0, 0.35, t);
            let ripple = ((u * 9.0 + t * 5.0).sin() * 0.010 + (u * 5.0 - t * 8.0).sin() * 0.007) * smooth(0.0, 0.3, t) + (1.0 - smooth(0.0, 0.25, t)) * (u * PI).sin() * -0.012;
            let way = (through(&path, (t + 0.02).min(1.0)) - through(&path, (t - 0.02).max(0.0))).normalize();
            let side = (Vec3::X - way * way.x).normalize();
            let up = side.cross(way);
            let at = p + side * (0.5 - u) * 2.0 * half + up * (ripple + face * 0.0022);
            let (_, mut who) = tress.at(p);
            let sum: f32 = who.iter().map(|w| w.1).sum();
            who.push((chest, (1.0 - sum).max(0.0)));
            Knot { at, uv: vec2(u, t), who }
        }, |n, _| n);
        // Tassels.
        for i in 0..11 {
            let u = (i as f32 + 0.5) / 11.0;
            let way = (path[6] - path[5]).normalize();
            let side = (Vec3::X - way * way.x).normalize();
            let half = 0.064;
            let from = path[6] + side * (0.5 - u) * 2.0 * half + side.cross(way) * (((u * 9.0 + 5.0).sin() * 0.010) + (u * 5.0 - 8.0).sin() * 0.007);
            let last = tress.bones[tress.bones.len() - 1];
            d.cord(SCARF, &[from - way * 0.004, from + way * 0.018, from + way * 0.036 + side * 0.004 * (i as f32).sin()], 0.0032, move |_| vec![(last, 1.0)]);
        }
    }
}

// Animations

/// Changes to the resting pose. At rest all bones look the same way as the whole figure.
struct Pose<'a> {
    doll: &'a Doll,
    places: Vec<Place>,
}

impl Pose<'_> {
    fn turn(&mut self, name: &str, q: Quat) {
        let i = self.doll.find(name) as usize;
        self.places[i].turn = q.to_array();
    }
    fn tilt(&mut self, name: &str, x: f32, y: f32, z: f32) {
        self.turn(name, Quat::from_euler(glam::EulerRot::YXZ, y, x, z));
    }
    fn arm(&mut self, s: f32, swing: f32, out: f32, elbow: f32) {
        let side = if s > 0.0 { "Left" } else { "Right" };
        self.turn(&format!("{side}UpperArm"), Quat::from_rotation_x(-swing) * Quat::from_rotation_z(s * (out - 0.61)));
        self.turn(&format!("{side}LowerArm"), Quat::from_rotation_x(-elbow) * Quat::from_rotation_y(-s * 0.15));
        self.turn(&format!("{side}Hand"), Quat::from_rotation_z(s * -0.08));
    }
    /// `thigh` forward, `knee` bent, `toes` up.
    fn leg(&mut self, s: f32, thigh: f32, knee: f32, toes: f32, out: f32) {
        let side = if s > 0.0 { "Left" } else { "Right" };
        self.turn(&format!("{side}UpperLeg"), Quat::from_rotation_x(-thigh) * Quat::from_rotation_z(s * out));
        self.turn(&format!("{side}LowerLeg"), Quat::from_rotation_x(knee));
        self.turn(&format!("{side}Foot"), Quat::from_rotation_x(-toes) * Quat::from_rotation_y(s * 0.12));
        // The front of the foot stays flat when the heel lifts.
        self.turn(&format!("{side}Toes"), Quat::from_rotation_x(toes.min(0.0) * 0.7));
    }
    /// Move the whole figure so that the lowest foot is this far above the ground.
    fn stand(&mut self, lift: f32) {
        let mut all: Vec<Mat4> = vec![];
        for (b, p) in self.doll.bones.iter().zip(&self.places) {
            let own = p.matrix();
            all.push(b.1.map_or(own, |i| all[i as usize] * own));
        }
        let low = ["Left", "Right"].iter().flat_map(|s| {
            let at = |bone: &str, p: Vec3| all[self.doll.find(&format!("{s}{bone}")) as usize].transform_point3(p).y;
            [at("Foot", vec3(0.0, -0.085, -0.055)), at("Foot", vec3(0.0, -0.085, 0.09)).max(at("Toes", vec3(0.0, -0.025, 0.0))), at("Toes", vec3(0.0, -0.025, 0.075))]
        }).fold(f32::MAX, f32::min);
        self.places[0].at.y += lift - low;
    }
}

fn animations(d: &Doll) -> Vec<Clip> {
    let clip = |name: &str, seconds: f32, f: &dyn Fn(&mut Pose, f32)| {
        let frames = (seconds * RATE).round() as usize;
        let places = (0..=frames).flat_map(|i| {
            let places = d.bones.iter().map(|(_, parent, at)| Place::new(*at - parent.map_or(Vec3::ZERO, |p| d.place(p)), Quat::IDENTITY, Vec3::ONE)).collect();
            let mut p = Pose { doll: d, places };
            f(&mut p, i as f32 / frames as f32);
            p.places
        }).collect();
        Clip { name: name.into(), seconds, speed: 0.0, places }
    };
    let bump = |x: f32, at: f32, wide: f32| { let d = (x - at + PI).rem_euclid(TAU) - PI; (-(d / wide).powi(2)).exp() };
    // Standing at ease, with the weight on one leg.
    let ease = move |p: &mut Pose, t: f32| {
        let (b, slow) = ((t * TAU * 2.0).sin(), (t * TAU).sin());
        p.places[0].at.x += 0.012 + 0.004 * slow;
        p.tilt("Hips", 0.0, 0.06, -0.030);
        p.tilt("Spine", 0.02, -0.03, 0.022);
        p.tilt("Chest", -0.035 - 0.014 * b, -0.04, 0.022);
        p.tilt("Neck", 0.03, 0.02 * slow, -0.01);
        p.tilt("Head", 0.012 * b, 0.05 * slow, -0.028 + 0.012 * slow);
        for s in [1.0, -1.0] {
            let name = if s > 0.0 { "LeftShoulder" } else { "RightShoulder" };
            p.tilt(name, 0.0, 0.0, s * (0.012 * b - 0.02));
            p.arm(s, 0.03 + 0.012 * b, 0.27, if s > 0.0 { 0.26 } else { 0.34 });
        }
        p.leg(1.0, 0.0, 0.03, 0.03, 0.055);
        p.leg(-1.0, 0.09, 0.17, 0.08, 0.06);
        p.stand(0.0);
    };
    let step = move |p: &mut Pose, t: f32, run: bool| {
        let a = t * TAU;
        let k = if run { 1.0 } else { 0.0 };
        let mix = |walk: f32, fast: f32| walk + (fast - walk) * k;
        p.places[0].at.x += mix(0.012, 0.006) * a.sin();
        p.tilt("Hips", mix(0.02, 0.14), mix(-0.10, -0.16) * a.cos(), mix(0.035, 0.03) * a.sin());
        p.tilt("Spine", mix(0.02, 0.06), mix(0.07, 0.14) * a.cos(), mix(-0.02, -0.02) * a.sin());
        p.tilt("Chest", mix(0.01, 0.05), mix(0.11, 0.20) * a.cos(), mix(-0.015, -0.01) * a.sin());
        p.tilt("Neck", mix(-0.02, -0.12), mix(-0.04, -0.09) * a.cos(), 0.0);
        p.tilt("Head", mix(-0.02, -0.10) + 0.012 * (2.0 * a).cos(), mix(-0.04, -0.09) * a.cos(), 0.0);
        for (s, a) in [(1.0, a), (-1.0, a + PI)] {
            let thigh = mix(0.06 + 0.42 * a.cos(), 0.30 + 0.72 * a.cos());
            let knee = mix(0.06 + 0.95 * bump(a, 1.36 * PI, 0.9) + 0.16 * bump(a, 0.22 * PI, 0.6), 0.22 + 1.65 * bump(a, 1.42 * PI, 1.05) + 0.25 * bump(a, 0.3 * PI, 0.6));
            let toes = mix(0.24 * bump(a, 0.0, 0.5) - 0.42 * bump(a, 1.05 * PI, 0.65), 0.18 * bump(a, 0.0, 0.7) - 0.60 * bump(a, 1.05 * PI, 0.8));
            p.leg(s, thigh, knee, toes, 0.02);
            let swing = -a.cos();
            p.arm(s, mix(0.05 + 0.40 * swing, 0.05 + 0.75 * swing), mix(0.25, 0.32), mix(0.30 + 0.16 * swing, 1.45 + 0.25 * swing));
        }
        // While running both feet leave the ground twice.
        p.stand(k * 0.055 * bump(2.0 * a, 1.55 * PI, 1.2));
    };
    let rise = move |p: &mut Pose, t: f32| {
        let up = smooth(0.0, 0.35, t);
        p.tilt("Hips", 0.05, 0.0, 0.0);
        p.tilt("Chest", -0.10 * up, 0.0, 0.0);
        p.tilt("Head", -0.12 * up, 0.0, 0.0);
        p.arm(1.0, 0.5 * up, 0.30 + 0.55 * up, 0.8);
        p.arm(-1.0, 0.3 * up, 0.30 + 0.60 * up, 0.7);
        p.leg(1.0, 0.95 * up, 1.35 * up + 0.1, -0.35 * up, 0.05);
        p.leg(-1.0, 0.05, 0.45 * up + 0.1, -0.5 * up, 0.05);
    };
    vec![
        clip("Idle", 6.0, &ease),
        clip("Walk", 1.06, &|p, t| step(p, t, false)),
        clip("Run", 0.66, &|p, t| step(p, t, true)),
        clip("Jump", 0.6, &rise),
        clip("Fall", 1.2, &|p, t| {
            let w = (t * TAU).sin();
            p.tilt("Hips", 0.08, 0.0, 0.03 * w);
            p.tilt("Chest", 0.04, 0.0, 0.0);
            p.tilt("Head", 0.16, 0.0, 0.0);
            p.arm(1.0, 0.15 + 0.08 * w, 1.15 + 0.06 * w, 0.55);
            p.arm(-1.0, 0.10 - 0.08 * w, 1.20 - 0.06 * w, 0.50);
            p.leg(1.0, 0.55 + 0.05 * w, 0.85, -0.40, 0.06);
            p.leg(-1.0, 0.10 - 0.05 * w, 0.50, -0.45, 0.06);
        }),
        clip("Wave", 2.4, &|p, t| {
            ease(p, t * 0.4);
            let up = smooth(0.0, 0.18, t) * smooth(1.0, 0.82, t);
            let wag = (t * TAU * 4.0).sin() * smooth(0.12, 0.25, t) * smooth(0.88, 0.75, t);
            p.turn("RightUpperArm", Quat::from_rotation_x(-0.03 - 0.45 * up) * Quat::from_rotation_z(0.34 - 0.75 * up));
            p.turn("RightLowerArm", (Quat::from_rotation_x(-0.34)).slerp(Quat::from_rotation_z(-2.0 + 0.30 * wag), up));
            p.turn("RightHand", Quat::from_rotation_z(0.08 - 0.25 * wag));
            p.turn("RightFingers", Quat::from_rotation_z(-0.35 * up));
            p.tilt("Head", 0.0, -0.06 * up, 0.10 * up);
        }),
    ]
}

// Pictures

fn paint(name: &str, color: &Canvas, fine: &Canvas, normal: f32, toon: Toon) -> Surface {
    let info = Info { about: name.into(), tile: 1.0, normal_strength: normal, toon: Some(toon), ..Default::default() };
    Surface { info, color: Some(color.picture()), fine: Some(fine.picture()), extra: None }
}
/// Level, matt and without any shade.
fn even(size: usize) -> Canvas {
    let mut c = Canvas::new(size, vec3(0.5, 0.5, 1.0));
    c.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 1.0);
    c
}
/// Chance that closes in a ring of `n` steps.
fn around(x: f32, n: i32, seed: i32) -> f32 {
    let x = x.rem_euclid(1.0) * n as f32;
    let (i, f) = (x as i32, x.fract());
    let f = f * f * (3.0 - 2.0 * f);
    let at = |k: i32| luck((k % n).wrapping_mul(7919).wrapping_add(seed * 104_729));
    at(i) * (1.0 - f) + at(i + 1) * f
}
fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn paint_all(look: &Look, d: &Doll, fringe: std::ops::Range<usize>) -> Vec<Surface> {
    let skin = hex(look.skin);
    let skin_toon = Toon { kind: ToonKind::Skin, shade: [0.80, 0.52, 0.50], edge: 0.08, soft: 0.05, line: [0.16, 0.045, 0.035], line_width: 0.6, rim: 0.3, real: 0.6, ..Default::default() };
    let cloth = |shade: [f32; 3]| Toon { shade, shine: 0.0, line_width: 0.7, rim: 0.35, real: 0.85, threads: 900.0, ..Default::default() };
    let names = ["open", "half", "closed", "smile"].map(String::from).to_vec();
    let (face, face_fine) = paint_face(look, d, fringe);
    let mut all = vec![paint("Face", &face, &face_fine, 0.0, Toon { kind: ToonKind::Face, line_width: 0.0, faces: names, ..skin_toon.clone() })];

    let flat = Canvas::new(64, skin);
    all.push(paint("Skin", &flat, &even(64), 0.0, skin_toon.clone()));
    let mut under = even(256);
    under.change(Vec2::ZERO, Vec2::ONE, |p, o| o[3] = 0.35 + 0.65 * smooth(0.45, 0.72, p.y));
    all.push(paint("Neck", &flat, &under, 0.0, skin_toon));

    // Hair: strands of many widths along the picture's height.
    let (root, tip) = (hex(look.hair), hex(look.tips));
    let strands = |x: f32, y: f32| {
        let bend = 0.004 * (y * 7.0).sin();
        0.40 * around(x + bend, 34, 1) + 0.33 * around(x + bend * 0.6, 113, 2) + 0.27 * around(x, 320, 3)
    };
    let mut c = Canvas::new(1024, root);
    c.all(|p| {
        let s = strands(p.x, p.y);
        let base = mix(root, tip, smooth(0.62, 1.12, p.y + 0.22 * (around(p.x, 60, 5) - 0.5)));
        let line = smooth(0.34, 0.18, s);
        let light = 0.90 + 0.24 * (s - 0.5) + 0.07 * smooth(0.0, 0.5, p.y);
        (mix(base * light, base * vec3(0.62, 0.56, 0.72), line * 0.62), 1.0)
    });
    let mut f = even(1024);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let e = 0.0012;
        let slope = (strands(p.x - e, p.y) - strands(p.x + e, p.y)) * 2.2;
        *o = [0.5 + slope.clamp(-0.4, 0.4), 0.5, (0.45 * around(p.x, 26, 7) + 0.55 * strands(p.x, p.y)).clamp(0.0, 1.0), 1.0 - 0.22 * smooth(0.36, 0.2, strands(p.x, p.y)) - 0.10 * smooth(0.12, 0.0, p.y)];
    });
    let dark = root * root * vec3(0.20, 0.16, 0.24);
    all.push(paint("Hair", &c, &f, 0.16, Toon { kind: ToonKind::Hair, shade: [0.56, 0.47, 0.70], edge: 0.02, soft: 0.05, line: mix(dark, root * root * 0.5, 0.55).to_array(), line_width: 0.55, shine: 0.75, shine_place: -0.10, rim: 0.5, real: 0.8, threads: 1500.0, faces: vec![] }));

    all.push(paint_coat(look, cloth([0.56, 0.52, 0.74])));

    // The lining: a dark cloth with small stars.
    let base = hex(look.lining);
    let mut c = Canvas::new(1024, base);
    c.all(|p| {
        let g = vec2(p.x * 24.0, p.y * 16.0);
        let shift = if (g.y.floor() as i32) % 2 == 0 { 0.5 } else { 0.0 };
        let q = vec2((g.x + shift).fract() - 0.5, g.y.fract() - 0.5);
        let star = (q.x.abs().sqrt() + q.y.abs().sqrt()).powi(2);
        (mix(base * (0.94 + 0.10 * cloud(p * 300.0, 3)), hex(look.trim), smooth(0.13, 0.09, star) * 0.55), 1.0)
    });
    all.push(paint("Lining", &c, &even(64), 0.0, cloth([0.50, 0.46, 0.68])));

    // The scarf: a soft weave with stripes near its ends.
    let base = hex(look.scarf);
    let mut c = Canvas::new(1024, base);
    let mut f = even(1024);
    c.all(|p| {
        let knit = ((p.x * 150.0 + (p.y * 420.0).sin() * 0.5) * PI).sin() * 0.5 + 0.5;
        let stripe = [0.80, 0.84, 0.92].iter().map(|y| smooth(0.010, 0.007, (p.y - y).abs())).fold(0.0, f32::max);
        let zig = (p.y - 0.88 + 0.012 * ((p.x * 14.0).fract() * 2.0 - 1.0).abs() - 0.006).abs();
        let c = base * (0.91 + 0.12 * knit + 0.08 * (cloud(vec2(p.x * 9.0, p.y * 14.0), 8) - 0.5));
        (mix(c, mix(hex(look.trim), Vec3::ONE, 0.35), stripe.max(smooth(0.005, 0.003, zig)) * 0.9), 1.0)
    });
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[0] = 0.5 + 0.20 * ((p.x * 150.0 + (p.y * 420.0).sin() * 0.5) * PI).cos();
        o[3] = 0.86 + 0.14 * smooth(0.2, 0.7, cloud(vec2(p.x * 6.0, p.y * 26.0), 12));
    });
    all.push(paint("Scarf", &c, &f, 0.5, cloth([0.60, 0.42, 0.58])));

    let base = hex(look.legs);
    let mut c = Canvas::new(1024, base);
    c.all(|p| {
        let seam = smooth(0.004, 0.002, (p.x - 0.25).abs().min((p.x - 0.75).abs()));
        let twill = (((p.x * 260.0 + p.y * 300.0) * PI).sin() * 0.5 + 0.5) * 0.07;
        let c = base * (0.94 + twill + 0.10 * (cloud(p * vec2(8.0, 12.0), 4) - 0.5));
        (if p.y > 0.955 { hex(0x2a211e) } else { mix(c, base * 0.62, seam * 0.8) }, 1.0)
    });
    all.push(paint("Trousers", &c, &even(64), 0.0, cloth([0.52, 0.47, 0.68])));

    // Leather with worn edges and stitches.
    let base = hex(look.boots);
    let mut c = Canvas::new(1024, base);
    let mut f = even(1024);
    c.all(|p| {
        let grain = cloud(p * 90.0, 6) * 0.6 + cloud(p * 220.0, 7) * 0.4;
        let worn = smooth(0.62, 0.85, cloud(p * vec2(7.0, 9.0), 9)) * 0.35;
        let stitch = [0.10, 0.90].iter().map(|x| smooth(0.0035, 0.002, (p.x - x).abs())).fold(0.0, f32::max) * smooth(0.40, 0.44, ((p.y * 60.0).fract() - 0.5).abs() + 0.2);
        (mix(mix(base * (0.86 + 0.22 * grain), base * 1.45 + 0.05, worn), hex(look.trim), stitch * 0.7), 1.0)
    });
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        // Fine grain, and creases where the ankle bends.
        let h = |p: Vec2| cloud(p * 220.0, 7) * 0.5 + cloud(p * 90.0, 6) * 0.6 + 0.9 * (cloud(p * vec2(10.0, 46.0), 21) - 0.5).abs();
        let e = 0.0012;
        o[0] = (0.5 + (h(p - vec2(e, 0.0)) - h(p + vec2(e, 0.0))) * 0.9).clamp(0.0, 1.0);
        o[1] = (0.5 + (h(p - vec2(0.0, e)) - h(p + vec2(0.0, e))) * 0.9).clamp(0.0, 1.0);
        o[2] = 0.32 + 0.35 * cloud(p * 60.0, 6);
    });
    all.push(paint("Boots", &c, &f, 0.6, Toon { shine: 0.55, threads: 0.0, ..cloth([0.50, 0.40, 0.56]) }));

    let base = hex(look.trim);
    let mut c = Canvas::new(256, base);
    c.all(|p| (base * (0.93 + 0.12 * cloud(p * 40.0, 2)), 1.0));
    let mut f = even(256);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| o[2] = 0.20 + 0.22 * cloud(p * 30.0, 5));
    all.push(paint("Gold", &c, &f, 0.0, Toon { kind: ToonKind::Metal, shade: [0.62, 0.42, 0.40], shine: 0.9, line_width: 0.5, line: [0.10, 0.035, 0.02], rim: 0.2, real: 0.9, ..Default::default() }));

    let mut c = Canvas::new(256, Vec3::ONE);
    c.all(|p| (mix(hex(0xe0507a), hex(0xfff2f6), smooth(0.05, 0.75, p.y)), 1.0));
    all.push(paint("Petals", &c, &even(64), 0.0, cloth([0.86, 0.60, 0.72])));
    all
}

fn paint_coat(look: &Look, toon: Toon) -> Surface {
    let (base, hem, trim, lining) = (hex(look.coat), hex(look.hem), hex(look.trim), hex(look.lining));
    let mut c = Canvas::new(2048, base);
    let mut f = even(2048);
    let line = |x: f32, at: f32, half: f32| smooth(half + 0.0012, half, (x - at).abs());
    c.all(|p| {
        let weave = 0.975 + 0.05 * cloud(p * 700.0, 1) + 0.04 * (cloud(p * vec2(30.0, 24.0), 2) - 0.5);
        if p.y < 0.25 {
            // The upper part, with its front in the middle of u = 0.
            let (x, t) = ((p.x - 0.5).abs(), p.y * 4.0);
            let front = 0.5 - x;
            let mut c = base * weave;
            c = mix(c, hem, smooth(0.112, 0.110, front) * 0.55 * smooth(0.10, 0.2, t));
            c = mix(c, trim, line(front, 0.112, 0.0022) * smooth(0.10, 0.14, t));
            c = mix(c, base * 0.60, line(front, 0.0, 0.0009));
            c = mix(c, base * 0.70, (line(x, 0.25, 0.0007) + line(x, 0.0, 0.0007) + line(x, 0.12, 0.0007) * smooth(0.3, 0.4, t)).min(1.0) * 0.8);
            // The yoke over the shoulders, with a stitched edge.
            let yoke = t - 0.42 - 0.05 * (x * 30.0).cos();
            c = mix(c, trim, line(yoke * 0.25, 0.0, 0.0016) * smooth(0.112, 0.116, front) * 0.9);
            (c, 1.0)
        } else if p.y < 0.5 {
            let t = (p.y - 0.25) * 4.0;
            let mut c = mix(base, mix(base, hem, 0.5), smooth(0.55, 1.0, t)) * weave;
            c = mix(c, base * 0.68, line(p.x, 0.5, 0.0012) * 0.7);
            // A band around the upper arm.
            let band = smooth(0.034, 0.032, (t - 0.40).abs());
            c = mix(c, lining, band);
            let q = vec2((p.x * 12.0).fract() - 0.5, (t - 0.40) * 14.0);
            c = mix(c, trim, band * smooth(0.30, 0.26, q.x.abs() + q.y.abs()));
            c = mix(c, trim, line((t - 0.40).abs() * 0.25, 0.0085, 0.0011));
            (c, 1.0)
        } else {
            let (u, t) = (p.x, (p.y - 0.5) * 2.0);
            let mut c = mix(base, hem, smooth(0.30, 1.0, t + 0.10 * (cloud(vec2(u * 30.0, t * 3.0), 3) - 0.5))) * weave;
            // Embroidery above the hem: two lines, a row of diamonds, and stems with leaves that climb up.
            c = mix(c, trim, line(t * 0.5, 0.475, 0.0022).max(line(t * 0.5, 0.418, 0.0013)));
            let q = vec2((u * 40.0).fract() - 0.5, (t - 0.893) * 17.0);
            let diamond = q.x.abs() + q.y.abs();
            c = mix(c, trim, smooth(0.42, 0.39, diamond) * (1.0 - smooth(0.27, 0.24, diamond)) + smooth(0.13, 0.10, diamond));
            let k = u * 13.0;
            let x = (k.fract() - 0.5) / 13.0;
            let y = 0.83 - t;
            if y > 0.0 && y < 0.36 {
                let stem = 0.007 * (y * 26.0).sin();
                let mut gold = smooth(0.0016, 0.0008, (x - stem).abs()) * smooth(0.36, 0.30, y);
                for i in 1..6 {
                    let at = i as f32 * 0.055;
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let size = 1.0 - at * 1.6;
                    let v = vec2((x - 0.007 * (at * 26.0f32).sin()) * side - 0.0075 * size, (y - at - 0.012) * 0.55);
                    let v = Vec2::from_angle(-0.9).rotate(v);
                    gold = gold.max(smooth(1.0, 0.85, (v / (vec2(0.0075, 0.0030) * size)).length()));
                }
                c = mix(c, trim, gold * 0.85);
            }
            (c, 1.0)
        }
    });
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[3] = if p.y < 0.5 { 1.0 } else {
            // The valleys between folds are always in the shade.
            let t = (p.y - 0.5) * 2.0;
            1.0 - 0.42 * smooth(-0.35, -0.85, skirt_fold(p.x, t)) * smooth(0.05, 0.35, t)
        };
    });
    paint("Coat", &c, &f, 0.0, toon)
}

fn paint_face(look: &Look, d: &Doll, fringe: std::ops::Range<usize>) -> (Canvas, Canvas) {
    let skin = hex(look.skin);
    let mut c = Canvas::new(2048, skin);
    for frame in 0..4usize {
        paint_expression(&mut c, look, frame);
    }

    // Shade that the fringe throws on the forehead.
    let mut one = Canvas::new(512, Vec3::ZERO);
    let hair = &d.pieces[HAIR];
    for t in hair.indices[fringe].chunks_exact(3) {
        let p = [t[0], t[1], t[2]].map(|i| hair.pos[i as usize]);
        if p.iter().any(|p| p.z < 0.02) {
            continue;
        }
        one.triangle(p.map(|p| vec2((p.x - 0.0025) / FACE_WIDE + 0.5, 1.0 - (p.y - 0.0075 - FACE_LOW) / FACE_WIDE)), 0.0);
    }
    let shade = one.softened(2);
    let n = one.size;
    let mut fine = even(1024);
    fine.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let q = (p * 2.0).fract() * n as f32;
        o[3] = 0.25 + 0.75 * shade[(q.y as usize).min(n - 1) * n + (q.x as usize).min(n - 1)];
    });
    (c, fine)
}

/// 0 open, 1 half closed, 2 closed, 3 a smile with closed eyes. Places are in metres: to her left, and up from the chin.
fn paint_expression(c: &mut Canvas, look: &Look, frame: usize) {
    let corner = vec2((frame & 1) as f32, (frame >> 1) as f32) * 0.5;
    let at = move |x: f32, y: f32| corner + vec2(x / FACE_WIDE + 0.5, 1.0 - (shorter(y) + CHIN - FACE_LOW) / FACE_WIDE) * 0.5;
    let back = move |p: Vec2| { let q = (p - corner) * 2.0; vec2((q.x - 0.5) * FACE_WIDE, longer((1.0 - q.y) * FACE_WIDE + FACE_LOW - CHIN)) };
    let unit = 0.5 / FACE_WIDE;
    let skin = hex(look.skin);
    let lash = hex(look.lash);
    let warm = vec3(0.93, 0.42, 0.40);
    let window = |low: Vec2, high: Vec2| (at(low.x, high.y), at(high.x, low.y));
    let open = [1.0, 0.42, 0.0, 0.0][frame];
    let smile = frame == 3;

    // Cheeks, and warmth on the nose and the chin.
    for (x, y, wide, high, k) in [(0.047, 0.071, 0.019, 0.0105, 0.34), (-0.047, 0.071, 0.019, 0.0105, 0.34), (0.0, 0.066, 0.008, 0.006, 0.16), (0.0, 0.010, 0.018, 0.010, 0.10)] {
        let (l, h) = window(vec2(x - wide * 2.0, y - high * 2.0), vec2(x + wide * 2.0, y + high * 2.0));
        c.layer(l, h, |p| { let q = (back(p) - vec2(x, y)) / vec2(wide, high); (warm, (-q.length_squared() * 1.3).exp() * k * if smile { 1.4 } else { 1.0 }) });
    }
    for s in [-1.0, 1.0f32] {
        for i in 0..3 {
            let x = s * 0.044 + (i as f32 - 1.0) * 0.0042;
            c.stroke(&[(at(x + 0.0011, 0.0745), 0.00016 * unit), (at(x - 0.0011, 0.0700), 0.00030 * unit)], vec3(0.86, 0.34, 0.34), 0.42);
        }
    }

    const EYE: Vec2 = vec2(0.0352, 0.0962);
    const HALF: f32 = 0.0208;
    let upper = |u: f32| curve(&[(-1.0, -0.0020), (-0.82, 0.0045), (-0.45, 0.0103), (0.0, 0.0126), (0.45, 0.0117), (0.82, 0.0070), (1.0, 0.0022)], u) * 1.46;
    let lower = |u: f32| curve(&[(-1.0, -0.0040), (-0.7, -0.0084), (-0.2, -0.0112), (0.3, -0.0112), (0.75, -0.0066), (1.0, 0.0008)], u) * 1.44;
    let lid = move |u: f32| if smile { -0.0035 + 0.0095 * (1.0 - u * u) } else { lower(u) * (1.0 - open) + upper(u) * open + (1.0 - open) * 0.0012 };
    for s in [-1.0, 1.0f32] {
        let e = move |u: f32, y: f32| at(s * (EYE.x + u * HALF), EYE.y + y);
        // A breath of colour around the eye.
        let (l, h) = window(vec2(s * EYE.x - 0.029, EYE.y - 0.022), vec2(s * EYE.x + 0.029, EYE.y + 0.029));
        c.layer(l, h, |p| {
            let q = back(p) - vec2(s * EYE.x, EYE.y);
            let u = q.x * s / HALF;
            let top = (-((q.y - lid(u.clamp(-1.0, 1.0)) - 0.002) / 0.0042).powi(2)).exp() * smooth(1.35, 0.7, u.abs());
            (vec3(0.90, 0.50, 0.47), top * (0.26 + 0.14 * smooth(0.0, 1.0, u)))
        });
        if open > 0.0 {
            let iris = vec2(s * (EYE.x - 0.0012), EYE.y + 0.0004);
            let size = vec2(0.0136, 0.0178);
            let [dark, mid, bright] = look.eyes.map(hex);
            let edge = 0.6 / (c.size as f32 * unit);
            c.layer(l, h, |p| {
                let w = back(p);
                let q = w - vec2(s * EYE.x, EYE.y);
                let u = q.x * s / HALF;
                if u.abs() > 1.0 {
                    return (Vec3::ZERO, 0.0);
                }
                let (top, low) = (lid(u), lower(u));
                let inside = smooth(-edge, edge, (top - q.y).min(q.y - low));
                let below = top - q.y;
                let mut col = mix(vec3(0.985, 0.975, 0.985), vec3(0.90, 0.80, 0.84), smooth(0.65, 1.0, u.abs()) * 0.8);
                let r = (w - iris) / size;
                let far = r.length();
                if far < 1.06 {
                    let a = r.y.atan2(r.x);
                    let down = (0.5 - r.y * 0.5).clamp(0.0, 1.0);
                    let mut i = if down < 0.5 { mix(dark, mid, smooth(0.10, 0.52, down)) } else { mix(mid, bright, smooth(0.50, 0.98, down)) };
                    let fibre = around(a / TAU + 0.5, 46, 3) * 0.6 + around(a / TAU + 0.5, 110, 4) * 0.4;
                    i = mix(i, bright, smooth(0.50, 0.80, fibre) * smooth(0.35, 0.60, far) * smooth(0.98, 0.72, far) * (0.18 + 0.50 * down));
                    i = mix(i, dark * 0.8, smooth(0.50, 0.25, fibre) * smooth(0.38, 0.7, far) * 0.32);
                    // Light that gathers at the bottom.
                    let glow = (-((r - vec2(0.0, -0.58)) / vec2(0.52, 0.24)).length_squared()).exp();
                    i = mix(i, mix(bright, Vec3::ONE, 0.45), glow * 0.75);
                    i = mix(i, dark * 0.45, smooth(0.41, 0.37, (r / vec2(0.92, 1.05)).length()));
                    i = mix(i, dark * 0.55, smooth(0.84, 0.94, far));
                    col = mix(col, i, smooth(1.0 + 0.03, 1.0 - 0.03, far));
                }
                // The upper lid throws its shade on the eye.
                col = mix(col, col * vec3(0.52, 0.50, 0.70), smooth(0.0062, 0.0030, below) * 0.80);
                // Lights, on the same side in both eyes.
                let spot = |x: f32, y: f32, a: f32, b: f32| smooth(1.08, 0.92, ((r - vec2(x, y)) / vec2(a, b)).length());
                col = mix(col, Vec3::ONE, spot(-0.36, 0.40, 0.27, 0.235).max(spot(0.40, -0.40, 0.125, 0.115)).max(spot(-0.04, 0.66, 0.08, 0.07) * 0.8) * smooth(0.0010, 0.0022, below));
                (col, inside)
            });
        }
        // Lashes: a thick line with a wing and a few points.
        let end = if smile { -0.0010 } else { 0.0034 * (0.35 + 0.65 * open) - 0.0022 * (1.0 - open) };
        let mut line: Vec<(Vec2, f32)> = (0..=36).map(|i| {
            let u = -1.0 + i as f32 / 18.0;
            (e(u, lid(u) + 0.0003), curve(&[(-1.0, 0.00030), (-0.6, 0.00090), (0.0, 0.00135), (0.6, 0.00175), (1.0, 0.00170)], u) * unit)
        }).collect();
        line.push((e(1.13, lid(1.0) + end * 0.55), 0.00085 * unit));
        line.push((e(1.27, lid(1.0) + end), 0.00008 * unit));
        c.stroke(&line, lash, 1.0);
        for (u, x, y, w) in [(0.50, 0.17, 0.0036, 0.00062), (0.70, 0.22, 0.0036, 0.00070), (0.88, 0.25, 0.0030, 0.00066), (-0.62, -0.10, 0.0021, 0.00036)] {
            let y = if smile { y * 0.5 } else { y * (2.0 * open - 1.0).clamp(-0.7, 1.0) };
            c.sweep(&[e(u, lid(u)), e(u + x * 0.45, lid(u) + y * 0.42), e(u + x, lid(u.min(1.0)) + y)], |t| w * (1.0 - t) * unit, lash, 1.0);
        }
        // A warm edge where the line meets the skin.
        let glow: Vec<(Vec2, f32)> = (4..=30).map(|i| { let u = -1.0 + i as f32 / 18.0; (e(u, lid(u) + 0.0016), 0.00022 * unit) }).collect();
        c.stroke(&glow, vec3(0.72, 0.26, 0.24), 0.35);
        if open > 0.0 {
            // The crease above, and the lower lid.
            let crease: Vec<(Vec2, f32)> = (0..=20).map(|i| { let t = i as f32 / 20.0; let u = -0.72 + 1.62 * t; (e(u, lid(u) + 0.0036 + 0.0004 * t), 0.00034 * (t * PI).sin().max(0.05) * unit) }).collect();
            c.stroke(&crease, vec3(0.58, 0.27, 0.25), 0.85);
            let low: Vec<(Vec2, f32)> = (0..=20).map(|i| { let t = i as f32 / 20.0; let u = -0.45 + 1.45 * t; (e(u, lower(u) - 0.0002), (0.00016 + 0.00036 * t) * unit) }).collect();
            c.stroke(&low, mix(lash, vec3(0.62, 0.24, 0.24), 0.45), 0.85);
            for u in [0.55, 0.74] {
                c.sweep(&[e(u, lower(u)), e(u + 0.05, lower(u) - 0.0008), e(u + 0.12, lower(u) - 0.0014)], |t| 0.00030 * (1.0 - t) * unit, lash, 0.8);
            }
        }
        // The brow.
        let up = if smile { 0.0025 } else { 0.0 };
        let brow = [(0.0165, 0.1262), (0.028, 0.1305), (0.041, 0.1318), (0.0555, 0.1255)].map(|(x, y)| at(s * x, y + up));
        let color = mix(hex(look.hair) * 0.55, lash, 0.35);
        c.sweep(&brow, |t| (0.00135 * smooth(-0.12, 0.25, t) * (1.0 - 0.85 * t.powf(1.8)) + 0.00008) * unit, color, 0.95);
    }

    // The nose: a small shade under its tip, a light on it.
    let under = vec3(0.86, 0.50, 0.46);
    c.sweep(&[at(-0.0030, 0.0592), at(0.0002, 0.0578), at(0.0034, 0.0592)], |t| 0.00042 * (t * PI).sin() * unit, under, 0.85);
    c.sweep(&[at(0.0036, 0.0600), at(0.0044, 0.0625), at(0.0034, 0.0655)], |t| 0.00030 * (1.0 - t) * unit, under, 0.55);
    let (l, h) = window(vec2(-0.004, 0.062), vec2(0.004, 0.072));
    c.layer(l, h, |p| { let q = (back(p) - vec2(-0.0006, 0.0668)) / vec2(0.0011, 0.0016); (Vec3::ONE, (-q.length_squared() * 1.6).exp() * 0.65) });

    // The mouth.
    let lip = vec3(0.90, 0.50, 0.49);
    let ink = vec3(0.50, 0.17, 0.17);
    let y = 0.0405;
    let (l, h) = window(vec2(-0.013, y - 0.012), vec2(0.013, y + 0.008));
    c.layer(l, h, |p| { let q = (back(p) - vec2(0.0, y - 0.0028)) / vec2(0.0068, 0.0026); (lip, (-q.length_squared().powi(2)).exp() * 0.42) });
    if smile {
        c.layer(l, h, |p| {
            let q = back(p) - vec2(0.0, y);
            let u = q.x / 0.0100;
            let (top, low) = (0.0010 * u * u + 0.0004, -0.0070 * (1.0 - u * u).max(0.0).sqrt() + 0.0012 * u * u);
            let e = 0.00012;
            let inside = if u.abs() < 1.0 { smooth(-e, e, (top - q.y).min(q.y - low)) } else { 0.0 };
            let tongue = smooth(1.05, 0.95, ((q - vec2(0.0, -0.0066)) / vec2(0.0058, 0.0034)).length());
            let teeth = smooth(-0.0013, -0.0010, q.y - top);
            (mix(mix(vec3(0.55, 0.13, 0.16), vec3(0.93, 0.47, 0.47), tongue), Vec3::ONE * 0.98, teeth), inside)
        });
        c.sweep(&[at(-0.0112, y + 0.0021), at(-0.006, y + 0.0006), at(0.0, y + 0.0004), at(0.006, y + 0.0006), at(0.0112, y + 0.0021)], |t| (0.00022 + 0.00020 * (t * PI).sin()) * unit, ink, 1.0);
        c.sweep(&[at(-0.0100, y + 0.0012), at(-0.0062, y - 0.0046), at(0.0, y - 0.0069), at(0.0062, y - 0.0046), at(0.0100, y + 0.0012)], |_| 0.00020 * unit, ink, 0.8);
    } else {
        c.sweep(&[at(-0.0098, y + 0.0013), at(-0.0052, y - 0.0002), at(-0.0014, y + 0.0003), at(0.0, y - 0.0002), at(0.0014, y + 0.0003), at(0.0052, y - 0.0002), at(0.0098, y + 0.0013)],
            |t| (0.00020 + 0.00026 * ((t * TAU * 1.5).cos().abs() * 0.4 + 0.6) * (t * PI).sin()) * unit, ink, 0.95);
        for s in [-1.0, 1.0] {
            c.sweep(&[at(s * 0.0092, y + 0.0009), at(s * 0.0104, y + 0.0014), at(s * 0.0110, y + 0.0024)], |t| 0.00036 * (1.0 - t) * unit, ink, 0.8);
        }
    }
    c.sweep(&[at(-0.0032, y - 0.0079), at(0.0, y - 0.0086), at(0.0032, y - 0.0079)], |t| 0.00034 * (t * PI).sin() * unit, mix(skin, under, 0.8), 0.8);
}
