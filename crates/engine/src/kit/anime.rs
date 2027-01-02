//! Anime characters made entirely in code: face, hair in separate locks, clothes, skeleton and animations.
//! Everything is in metres. The character stands on the ground at the origin and looks towards +Z, so her left is +X.

use super::brush::{Canvas, cloud, curve, hex, luck, smooth, through};
use super::*;
use crate::character::{Character, towards};
use crate::import::{Piece, build};
use crate::rig::{Ball, Bone, Clip, Place, RATE, Raw, Share, Spring};
use crate::surface::{Info, Recipe, Surface, Toon, ToonKind};
use glam::Mat3;
use std::collections::HashMap;

pub const BLOCKS: &[Block] = &[Block {
    name: "anime-heroine",
    theme: "anime",
    about: "Detailed anime wanderer for dark fantasy, 1.75 m, in ink lines and hard shade: big locks of hair, torn half cape and skirts that sway, plate armour on one arm and the shins, a face that blinks, and animations for standing, walking, running, jumping and waving, and the poses Ready, Glance, Crossed and Kneel. Variant 1 has long ash white hair with ember tips, 2 dark blue hair in a ponytail, 3 short copper hair, 4 long black hair. Use as the player's body, or as a person",
    make: heroine,
}];

pub struct Look {
    pub hair: u32,
    pub tips: u32,
    /// 0 long, 1 ponytail, 2 short, 3 bob, 4 bun, 5 braid, 6 two tails.
    pub style: u8,
    pub skin: u32,
    pub eyes: [u32; 3],
    pub lash: u32,
    pub coat: u32,
    pub hem: u32,
    pub trim: u32,
    pub lining: u32,
    pub scarf: u32,
    pub legs: u32,
    pub boots: u32,
    /// Colour of the drawn lines in the hair, if it isn't taken from the hair.
    pub lines: Option<u32>,
    pub length: f32,
    pub fringe: f32,
    /// One that stands up on top.
    pub curl: bool,
    /// Width, chin, nose and mouth. From here on 0.5 is the usual.
    pub face: [f32; 4],
    /// Length, jaw, brows, and how stern they are.
    pub features: [f32; 4],
    /// 0 young, 1 old.
    pub age: f32,
    /// In the order of `Mark`, and of `EyeShape`.
    pub mark: u8,
    pub eye_shape: u8,
    /// Size, tilt, how open, and lashes.
    pub eye: [f32; 4],
    /// Wound around the neck.
    pub cowl: bool,
    /// Half a cape in the colour of the scarf.
    pub cape: bool,
    /// 0 none, 1 a crown of thorns, 2 one that is also a mask over her left eye, 3 a high crown of braided thorns, 4 a feathered mask around both eyes.
    pub crown: u8,
    /// In the order of `Top`.
    pub top: u8,
    /// Of the jacket, from above the waist to over the hips.
    pub reach: f32,
    /// In the order of `Waist`.
    pub waist: u8,
    /// 0 torn skirts, 1 a long coat that is open in front, 2 a closed robe.
    pub cut: u8,
    /// 0 slim, 1 broad.
    pub build: f32,
    /// Size of the head for the body.
    pub head: f32,
    /// In the order of `Stance`.
    pub stance: u8,
    /// Three feathers and a stone in her hair.
    pub pin: bool,
    pub torn: f32,
    /// 0 none, 1 one arm and the shins, 2 both arms.
    pub armour: u8,
    /// Which of `parts::SETS`.
    pub plates: u8,
    pub metal: u32,
    pub inlay: u32,
    pub height: f32,
}

pub const PLAIN: Look = Look {
    hair: 0xc4c2d0,
    tips: 0xe0703c,
    style: 0,
    skin: 0xfbe2d4,
    eyes: [0x6e2408, 0xe07a1e, 0xffd27a],
    lash: 0x2a1c22,
    coat: 0x34323e,
    hem: 0xded5c8,
    trim: 0xb98d50,
    lining: 0x4a1a22,
    scarf: 0xa3262c,
    legs: 0x2c2a34,
    boots: 0x3a2c2a,
    lines: None,
    length: 0.5,
    fringe: 0.5,
    curl: true,
    face: [0.5; 4],
    features: [0.5; 4],
    age: 0.0,
    mark: 0,
    eye_shape: 0,
    eye: [0.5; 4],
    cowl: true,
    cape: true,
    crown: 0,
    top: 0,
    reach: 0.4,
    waist: 0,
    cut: 0,
    build: 0.5,
    head: 0.5,
    stance: 0,
    pin: false,
    torn: 0.5,
    armour: 1,
    plates: 0,
    metal: 0x686672,
    inlay: 0xb98d50,
    height: 1.75,
};
const LOOKS: [Look; 4] = [
    Look {
        hair: 0xc4c2d0,
        tips: 0xe0703c,
        style: 0,
        skin: 0xfbe2d4,
        eyes: [0x6e2408, 0xe07a1e, 0xffd27a],
        lash: 0x2a1c22,
        coat: 0x34323e,
        hem: 0xded5c8,
        trim: 0xb98d50,
        inlay: 0xb98d50,
        lining: 0x4a1a22,
        scarf: 0xa3262c,
        legs: 0x2c2a34,
        boots: 0x3a2c2a,
        ..PLAIN
    },
    Look {
        hair: 0x34497e,
        tips: 0x5e9cc4,
        style: 1,
        skin: 0xf8dccb,
        eyes: [0x1b3f6f, 0x3f9bd0, 0xb0efff],
        lash: 0x141a2e,
        coat: 0x2c3448,
        hem: 0x8d9ab8,
        trim: 0xa8a6b0,
        inlay: 0xa8a6b0,
        lining: 0x1e2438,
        scarf: 0x2f4a86,
        legs: 0x262a36,
        boots: 0x2e2a30,
        ..PLAIN
    },
    Look {
        hair: 0xb4532e,
        tips: 0xe09a56,
        style: 2,
        skin: 0xfbdcc8,
        eyes: [0x1c4a34, 0x4a9a66, 0xc6f0b0],
        lash: 0x35160f,
        coat: 0x40352e,
        hem: 0xb8a582,
        trim: 0xb98d50,
        inlay: 0xb98d50,
        lining: 0x2e2620,
        scarf: 0x3f5a44,
        legs: 0x342c2a,
        boots: 0x4a3324,
        ..PLAIN
    },
    Look {
        hair: 0x2c2833,
        tips: 0x6a2a48,
        style: 0,
        skin: 0xf2d3c2,
        eyes: [0x4a0f2a, 0xc23a5c, 0xffb0c0],
        lash: 0x120e16,
        coat: 0x26222c,
        hem: 0x7a2030,
        trim: 0xb8b0b8,
        inlay: 0xb8b0b8,
        lining: 0x18141c,
        scarf: 0x3a3244,
        legs: 0x201c26,
        boots: 0x1f1c22,
        ..PLAIN
    },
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
const STEEL: usize = 10;
const GEM: usize = 11;
const COUNT: usize = 12;

const CHIN: f32 = 1.40;
const HEAD: f32 = 0.24;
/// The ball that hair lies around.
const SKULL: Vec3 = vec3(0.0, 1.533, -0.012);
const SKULL_SIZE: Vec3 = vec3(0.0905, 0.121, 0.109);
const CROWN: Vec3 = vec3(0.012, 1.651, -0.03);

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
        let names = [
            "Face", "Skin", "Neck", "Hair", "Coat", "Lining", "Scarf", "Trousers", "Boots", "Gold",
            "Steel", "Gem",
        ];
        let pieces = (0..COUNT)
            .map(|i| Piece {
                name: names[i].into(),
                material: i,
                ..Default::default()
            })
            .collect();
        Self {
            pieces,
            bones: vec![],
            springs: vec![],
        }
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
    fn chain(
        &mut self,
        name: &str,
        parent: u16,
        points: &[Vec3],
        [stiff, drag, gravity, wind, radius]: [f32; 5],
    ) -> Vec<u16> {
        let mut last = parent;
        let mut all = vec![];
        for (i, p) in points[..points.len() - 1].iter().enumerate() {
            last = self.bone(&format!("{name}{}", i + 1), Some(last), *p);
            all.push(last);
        }
        let tip = points[points.len() - 1] - points[points.len() - 2];
        // What is held firmly also bends less.
        let reach = if stiff < 25.0 {
            1.1
        } else {
            (13.0 / stiff).max(0.16)
        };
        self.springs.push(Spring {
            bones: all.clone(),
            tip: tip.to_array(),
            stiff,
            drag,
            gravity,
            wind,
            radius,
            reach,
        });
        all
    }

    /// A net of `nu` by `nv` points. `round` joins its left and right sides. `turn` changes the directions that light sees.
    /// It looks towards the side from which u goes right and v goes down.
    fn net(
        &mut self,
        surface: usize,
        nu: usize,
        nv: usize,
        round: bool,
        f: impl Fn(usize, usize) -> Knot,
        turn: impl Fn(Vec3, Vec3) -> Vec3,
    ) {
        self.net_of(|_, _| Some(surface), nu, nv, round, f, turn);
    }
    fn net_of(
        &mut self,
        which: impl Fn(usize, usize) -> Option<usize>,
        nu: usize,
        nv: usize,
        round: bool,
        f: impl Fn(usize, usize) -> Knot,
        turn: impl Fn(Vec3, Vec3) -> Vec3,
    ) {
        let knots: Vec<Knot> = (0..=nv)
            .flat_map(|j| (0..=nu).map(move |i| (i, j)))
            .map(|(i, j)| f(i, j))
            .collect();
        let w = nu + 1;
        let at = |i: usize, j: usize| knots[j * w + i].at;
        let normal = |i: usize, j: usize| {
            let (l, r) = if round {
                ((i + nu - 1) % nu, (i + 1) % nu)
            } else {
                (i.max(1) - 1, (i + 1).min(nu))
            };
            let slope = |j: usize| {
                (at(r, j) - at(l, j)).cross(at(i, j.max(1) - 1) - at(i, (j + 1).min(nv)))
            };
            let own = slope(j);
            if own.length() > 1e-10 {
                return own.normalize();
            }
            // Where everything meets in a point: what lies around it.
            let near = if j == 0 {
                1
            } else if j == nv {
                nv - 1
            } else {
                j
            };
            (0..nu)
                .map(|k| {
                    let (l, r) = if round {
                        ((k + nu - 1) % nu, (k + 1) % nu)
                    } else {
                        (k.max(1) - 1, (k + 1).min(nu))
                    };
                    (at(r, near) - at(l, near))
                        .cross(at(k, near.max(1) - 1) - at(k, (near + 1).min(nv)))
                        .normalize_or_zero()
                })
                .sum::<Vec3>()
                .normalize_or(Vec3::Y)
        };
        let normals: Vec<Vec3> = (0..=nv)
            .flat_map(|j| (0..=nu).map(move |i| (i, j)))
            .map(|(i, j)| turn(normal(i, j), at(i, j)).normalize_or(Vec3::Y))
            .collect();
        let mut own: Vec<HashMap<usize, u32>> = (0..COUNT).map(|_| HashMap::new()).collect();
        for j in 0..nv {
            for i in 0..nu {
                let Some(s) = which(i, j) else { continue };
                let piece = &mut self.pieces[s];
                let [a, b, c, d] = [
                    j * w + i,
                    j * w + i + 1,
                    (j + 1) * w + i + 1,
                    (j + 1) * w + i,
                ]
                .map(|k| {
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
    fn limb(
        &mut self,
        surface: usize,
        rings: &[Ring],
        sides: usize,
        side: Vec3,
        folds: impl Fn(f32, f32) -> f32,
    ) {
        let n = rings.len() - 1;
        let steps = n * 4;
        let mids: Vec<Vec3> = rings.iter().map(|r| r.at).collect();
        let sizes: Vec<Vec2> = rings.iter().map(|r| r.size).collect();
        let point = |i: usize, j: usize| {
            let t = j as f32 / steps as f32;
            let (at, size) = (through(&mids, t), through(&sizes, t).max(Vec2::splat(1e-4)));
            let way = (through(&mids, (t + 0.01).min(1.0)) - through(&mids, (t - 0.01).max(0.0)))
                .normalize_or(Vec3::NEG_Y);
            let x = (side - way * side.dot(way)).normalize();
            let z = way.cross(x);
            let u = i as f32 / sides as f32;
            let a = u * TAU;
            let k = 1.0 + folds(u, t);
            let (s, c) = a.sin_cos();
            let r = |v: f32| v.signum() * v.abs().powf(0.92);
            let l = t * n as f32;
            let (p, f) = ((l as usize).min(n - 1), l - (l as usize).min(n - 1) as f32);
            let mut who: Weights = rings[p]
                .who
                .iter()
                .map(|w| (w.0, w.1 * (1.0 - f)))
                .collect();
            for (b, w) in &rings[p + 1].who {
                match who.iter_mut().find(|o| o.0 == *b) {
                    Some(o) => o.1 += w * f,
                    None => who.push((*b, w * f)),
                }
            }
            Knot {
                at: at + x * r(s) * size.x * k + z * r(c) * size.y * k,
                uv: vec2(u, t),
                who,
            }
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
        // Small ones need fewer corners.
        let (nu, nv) = if size.max_element() < 0.009 {
            (8, 4)
        } else {
            (12, 7)
        };
        self.net(
            surface,
            nu,
            nv,
            true,
            |i, j| {
                let (a, h) = (i as f32 / nu as f32 * TAU, j as f32 / nv as f32 * PI);
                let d = vec3(a.sin() * h.sin(), h.cos(), a.cos() * h.sin());
                Knot {
                    at: at + turn * (d * size),
                    uv: vec2(i as f32 / nu as f32, j as f32 / nv as f32),
                    who: vec![(bone, 1.0)],
                }
            },
            |n, _| n,
        );
    }
    /// A round cord through points.
    fn cord(
        &mut self,
        surface: usize,
        points: &[Vec3],
        radius: f32,
        who: impl Fn(Vec3) -> Weights,
    ) {
        let steps = points.len() * if points.len() > 12 { 1 } else { 4 };
        let mut side = Vec3::ZERO;
        let frames: Vec<(Vec3, Vec3, Vec3)> = (0..=steps)
            .map(|j| {
                let t = j as f32 / steps as f32;
                let way = (through(points, (t + 0.01).min(1.0))
                    - through(points, (t - 0.01).max(0.0)))
                .normalize_or(Vec3::Y);
                side = (if side == Vec3::ZERO {
                    way.any_orthonormal_vector()
                } else {
                    side - way * side.dot(way)
                })
                .normalize();
                (through(points, t), side, side.cross(way))
            })
            .collect();
        let sides = if radius < 0.002 { 4 } else { 8 };
        self.net(
            surface,
            sides,
            steps,
            true,
            |i, j| {
                let (at, x, z) = frames[j];
                let a = i as f32 / sides as f32 * TAU;
                Knot {
                    at: at + (x * a.sin() + z * a.cos()) * radius,
                    uv: vec2(i as f32 / sides as f32, j as f32 / steps as f32),
                    who: who(at),
                }
            },
            |n, _| n,
        );
    }
}

struct Ring {
    at: Vec3,
    size: Vec2,
    who: Weights,
}
fn ring_at(at: Vec3, x: f32, z: f32, who: &[(u16, f32)]) -> Ring {
    Ring {
        at,
        size: vec2(x, z),
        who: who.to_vec(),
    }
}

/// A character from the settings that people and AI tools choose.
pub fn character(c: &Character) -> Result<Model, String> {
    let number = |c: Rgb| u32::from_be_bytes([0, c.0[0], c.0[1], c.0[2]]);
    let (eye, main) = (c.eyes.color, c.outfit.main);
    make(&Look {
        hair: number(c.hair.color),
        tips: number(
            c.hair
                .tips
                .unwrap_or(towards(c.hair.color, [255.0; 3], 0.12)),
        ),
        lines: c.hair.lines.map(number),
        style: c.hair.style as u8,
        length: c.hair.length,
        fringe: c.hair.fringe,
        curl: c.hair.curl,
        pin: c.hair.pin,
        skin: number(c.skin),
        eyes: [
            number(towards(eye, [20.0, 0.0, 10.0], 0.62)),
            number(eye),
            number(towards(eye, [255.0, 250.0, 215.0], 0.55)),
        ],
        face: [c.face.width, c.face.chin, c.face.nose, c.face.mouth],
        features: [c.face.length, c.face.jaw, c.face.brows, c.face.mood],
        age: c.face.age,
        mark: c.face.mark as u8,
        eye_shape: c.eyes.shape as u8,
        eye: [c.eyes.size, c.eyes.tilt, c.eyes.open, c.eyes.lashes],
        coat: number(main),
        hem: number(c.outfit.second),
        trim: number(c.outfit.accent),
        lining: number(c.lining()),
        // Without a scarf, this colour is still that of the cape and the lower skirt.
        scarf: number(c.scarf().unwrap_or(c.lining())),
        cowl: c.scarf().is_some(),
        cape: c.outfit.cape,
        crown: c.outfit.crown as u8,
        top: c.outfit.top as u8,
        reach: c.outfit.length,
        waist: c.outfit.waist as u8,
        cut: c.outfit.cut as u8,
        build: c.build,
        head: c.head,
        stance: c.stance as u8,
        torn: c.outfit.torn,
        legs: number(towards(main, [0.0; 3], 0.16)),
        armour: c.armour.amount as u8,
        plates: c.armour.style as u8,
        metal: number(c.armour.metal),
        inlay: number(c.trims()),
        height: c.height,
        ..PLAIN
    })
}

fn heroine(m: &mut Maker) {
    match make(&LOOKS[(m.variant as usize - 1) % LOOKS.len()]) {
        Ok(model) => m.whole = Some(model),
        Err(e) => unreachable!("the heroine can't be built: {e}"),
    }
}

/// The whole character: shape, pictures, bones and animations.
pub fn make(look: &Look) -> Result<Model, String> {
    let scale = look.height / PLAIN.height;
    let mut d = Doll::new();
    skeleton(&mut d);
    head(&mut d);
    let fringe = hair(&mut d, look);
    clothes(&mut d, look);
    armour(&mut d, look);
    // Round stones have the upper half of their picture, leaves the lower one.
    d.move_picture(GEM, 0, |uv| {
        if uv.y > LEAF * 0.5 {
            vec2(uv.x, 0.5 + 0.5 * (uv.y - LEAF).clamp(0.02, 0.98))
        } else {
            vec2(uv.x, uv.y.clamp(0.0, 1.0) * 0.48)
        }
    });
    let surfaces = paint_all(look, &d, fringe);
    stretch(&mut d, look);
    let raw = Raw {
        rest: d
            .bones
            .iter()
            .map(|(_, parent, at)| {
                Place::new(
                    *at - parent.map_or(Vec3::ZERO, |p| d.place(p)),
                    Quat::IDENTITY,
                    Vec3::ONE,
                )
            })
            .collect(),
        joints: d
            .bones
            .iter()
            .enumerate()
            .map(|(i, b)| (i as u16, Mat4::from_translation(-b.2)))
            .collect(),
        bones: d
            .bones
            .iter()
            .map(|b| Bone {
                name: b.0.clone(),
                parent: b.1,
            })
            .collect(),
        clips: animations(&d, look),
        skin: true,
        balls: balls(&d, look),
        springs: std::mem::take(&mut d.springs),
    };
    let recipes = surfaces
        .iter()
        .map(|s| Recipe {
            name: s.info.about.clone(),
            ..Default::default()
        })
        .collect();
    // Objects keep the size of the model they show. So it follows the height alone, never the hair or the clothes:
    // a strip without any area reaches from corner to corner of a box that holds every character.
    let (low, high) = (vec3(-0.54, 0.0, -0.52), vec3(0.54, 2.12, 0.34));
    debug_assert!(
        d.pieces
            .iter()
            .flat_map(|p| &p.pos)
            .all(|p| p.cmpge(low - 0.001).all() && p.cmple(high + 0.001).all()),
        "a character is larger than its box"
    );
    let hips = d.find("Hips");
    d.net(
        SKIN,
        1,
        1,
        false,
        |i, _| Knot {
            at: if i == 0 { low } else { high },
            uv: Vec2::splat(0.5),
            who: vec![(hips, 1.0)],
        },
        |_, _| Vec3::Y,
    );
    let p = &mut d.pieces[SKIN];
    let n = p.pos.len() as u32;
    p.indices.extend([n - 4, n - 3, n - 2]);
    let centre = low.midpoint(high);
    let (mut model, _) = build(d.pieces, recipes, raw, scale)?;
    model.centre = centre * scale;
    model.surfaces = surfaces;
    // Short looks that suit the way somebody stands: lowered lids for all, and one or two of their own.
    if let Some(rig) = model.rig.as_mut().and_then(std::sync::Arc::get_mut) {
        rig.moods = [&[1, 1, 3][..], &[1], &[5, 7], &[1, 6], &[1, 3], &[1, 5, 4]]
            [look.stance as usize % 6]
            .to_vec();
    }
    Ok(model)
}

// Skeleton

fn skeleton(d: &mut Doll) {
    let hips = d.bone("Hips", None, vec3(0.0, 0.93, 0.0));
    let spine = d.bone("Spine", Some(hips), vec3(0.0, 1.03, 0.0));
    let chest = d.bone("Chest", Some(spine), vec3(0.0, 1.14, -0.005));
    let neck = d.bone("Neck", Some(chest), vec3(0.0, 1.335, -0.014));
    d.bone("Head", Some(neck), vec3(0.0, 1.41, -0.006));
    for (s, side) in [(1.0, "Left"), (-1.0, "Right")] {
        let shoulder = d.bone(
            &format!("{side}Shoulder"),
            Some(chest),
            vec3(s * 0.035, 1.305, -0.01),
        );
        let mut last = d.bone(&format!("{side}UpperArm"), Some(shoulder), arm(s, 0.0));
        last = d.bone(&format!("{side}LowerArm"), Some(last), arm(s, 0.25));
        last = d.bone(&format!("{side}Hand"), Some(last), arm(s, 0.475));
        last = d.bone(&format!("{side}Fingers"), Some(last), arm(s, 0.548));
        // The outer half of the fingers, so that a hand can close.
        d.bone(&format!("{side}Grip"), Some(last), arm(s, 0.584));
        let leg = d.bone(
            &format!("{side}UpperLeg"),
            Some(hips),
            vec3(s * 0.076, 0.90, 0.0),
        );
        let shin = d.bone(
            &format!("{side}LowerLeg"),
            Some(leg),
            vec3(s * 0.082, 0.485, 0.004),
        );
        let foot = d.bone(
            &format!("{side}Foot"),
            Some(shin),
            vec3(s * 0.085, 0.085, -0.014),
        );
        d.bone(
            &format!("{side}Toes"),
            Some(foot),
            vec3(s * 0.09, 0.025, 0.085),
        );
    }
}

/// Along the arm, `far` metres from the shoulder joint. It hangs away from the body at rest.
const ARM: Vec3 = vec3(0.5736, -0.8192, 0.0);
fn arm(s: f32, far: f32) -> Vec3 {
    vec3(s * (0.142 + ARM.x * far), 1.292 + ARM.y * far, -0.012)
}

fn balls(d: &Doll, look: &Look) -> Vec<Ball> {
    let b = |name: &str, at: Vec3, radius: f32| Ball {
        bone: d.find(name),
        at: at.to_array(),
        radius,
    };
    let mut all = vec![
        b("Head", vec3(0.0, 0.112, -0.006), 0.092),
        b("Chest", vec3(0.0, 0.10, 0.0), 0.105),
        b("Chest", vec3(0.075, 0.12, -0.005), 0.085),
        b("Chest", vec3(-0.075, 0.12, -0.005), 0.085),
        b("Chest", vec3(0.0, 0.0, 0.0), 0.10),
        b("Spine", vec3(0.0, 0.0, 0.0), 0.10),
        b("Hips", vec3(0.0, 0.0, -0.01), 0.125),
    ];
    for side in ["Left", "Right"] {
        for k in [0.08, 0.18, 0.28, 0.38] {
            all.push(b(
                &format!("{side}UpperLeg"),
                Vec3::NEG_Y * k,
                0.085 - k * 0.04,
            ));
        }
        for k in [0.05, 0.16] {
            all.push(b(&format!("{side}LowerLeg"), Vec3::NEG_Y * k, 0.07));
        }
        // With the cape that lies on it.
        let thick = if side == "Left" && look.cape {
            0.084
        } else {
            0.066
        };
        all.push(b(&format!("{side}UpperArm"), Vec3::ZERO, thick));
    }
    all
}

// Head

/// Shape of the head, by height from the chin: half width, front, back, and how square it is.
fn head_ring(h: f32) -> [f32; 4] {
    [
        curve(
            &[
                (0.0, 0.0),
                (0.012, 0.0140),
                (0.04, 0.0285),
                (0.10, 0.0435),
                (0.18, 0.0565),
                (0.28, 0.0668),
                (0.40, 0.0735),
                (0.55, 0.0785),
                (0.70, 0.0825),
                (0.82, 0.073),
                (0.92, 0.050),
                (0.975, 0.027),
                (1.0, 0.0),
            ],
            h,
        ),
        curve(
            &[
                (0.0, 0.058),
                (0.012, 0.0665),
                (0.05, 0.0715),
                (0.10, 0.0705),
                (0.145, 0.0700),
                (0.175, 0.0735),
                (0.21, 0.0745),
                (0.27, 0.0785),
                (0.34, 0.0785),
                (0.41, 0.0770),
                (0.50, 0.0815),
                (0.60, 0.0860),
                (0.70, 0.0855),
                (0.80, 0.0765),
                (0.90, 0.0550),
                (0.97, 0.026),
                (1.0, -0.012),
            ],
            h,
        ),
        curve(
            &[
                (0.0, 0.050),
                (0.012, 0.030),
                (0.05, 0.006),
                (0.12, -0.026),
                (0.20, -0.056),
                (0.30, -0.085),
                (0.45, -0.108),
                (0.60, -0.113),
                (0.75, -0.104),
                (0.88, -0.076),
                (0.97, -0.040),
                (1.0, -0.012),
            ],
            h,
        ),
        curve(
            &[
                (0.0, 2.0),
                (0.10, 2.05),
                (0.22, 2.30),
                (0.42, 2.50),
                (0.6, 2.35),
                (1.0, 2.0),
            ],
            h,
        ),
    ]
}

/// A point of the head: `a` goes around it from the front, `h` up from the chin.
/// The lower face is shorter than on a real person: heights above the chin as drawn, turned into those on the head, and back.
const EYES_AT: f32 = 0.1008;
const SHORT: f32 = 0.85;
fn shorter(y: f32) -> f32 {
    if y < EYES_AT {
        EYES_AT - (EYES_AT - y) * SHORT
    } else {
        y
    }
}
fn longer(y: f32) -> f32 {
    if y < EYES_AT {
        EYES_AT - (EYES_AT - y) / SHORT
    } else {
        y
    }
}
fn head_at(a: f32, h: f32) -> Vec3 {
    let [w, front, back, square] = head_ring(h);
    let middle = (front * 0.42 + back * 0.58).min(curve(
        &[(0.0, 0.05), (0.2, 0.012), (0.4, -0.012), (1.0, -0.012)],
        h,
    ));
    let bend = |v: f32| v.signum() * v.abs().powf(2.0 / square);
    let (s, c) = a.sin_cos();
    let mut p = vec3(
        w * bend(s),
        CHIN + shorter(h * HEAD),
        if c > 0.0 {
            middle + (front - middle) * bend(c)
        } else {
            middle + (middle - back) * bend(c)
        },
    );
    if c > 0.0 {
        // Metres above the chin, as drawn. Every part is a soft hill or hollow.
        let (x, y) = (p.x.abs(), h * HEAD);
        let hill = |at: Vec2, wide: f32, high: f32| {
            (-((x - at.x) / wide).powi(2) - ((y - at.y) / high).powi(2)).exp()
        };
        // The nose: a slim bridge, a small tip that points up a little, and its wings.
        let long = curve(
            &[
                (0.0530, 0.0),
                (0.0590, 0.42),
                (0.0650, 0.88),
                (0.0700, 0.96),
                (0.0790, 0.72),
                (0.0880, 0.40),
                (0.0980, 0.22),
                (0.1100, 0.10),
                (0.1250, 0.0),
            ],
            y,
        );
        let wide = curve(
            &[
                (0.060, 0.0066),
                (0.068, 0.0060),
                (0.080, 0.0048),
                (0.100, 0.0062),
                (0.120, 0.010),
            ],
            y,
        );
        p.z += 0.0112 * long * (-(x / wide).powi(2)).exp()
            + 0.0026 * hill(vec2(0.0072, 0.0615), 0.0036, 0.0036);
        // Eyes lie in hollows below the brow, above full cheeks.
        p.z += 0.0024 * hill(vec2(0.028, 0.1200), 0.026, 0.0080)
            - 0.0052 * hill(vec2(0.034, 0.0985), 0.021, 0.0135)
            + 0.0026 * hill(vec2(0.043, 0.0740), 0.020, 0.0150);
        // Lips with a line between them, and the dip above the chin.
        p.z += 0.0024 * hill(vec2(0.0, 0.0435), 0.0125, 0.0030)
            + 0.0030 * hill(vec2(0.0, 0.0365), 0.0105, 0.0034)
            - 0.0016 * hill(vec2(0.0, 0.0403), 0.0130, 0.0011)
            - 0.0022 * hill(vec2(0.0, 0.0275), 0.0150, 0.0045)
            - 0.0010 * hill(vec2(0.0, 0.0510), 0.0025, 0.0050);
    }
    p
}

/// The part of the face that has a picture, in metres.
const FACE_WIDE: f32 = 0.20;
const FACE_LOW: f32 = CHIN - 0.008;

fn head(d: &mut Doll) {
    let (nu, nv) = (96, 74);
    let bone = d.find("Head");
    // More points at the front, where the nose is.
    let angle = |i: usize| {
        let u = i as f32 / nu as f32 * TAU;
        PI + u + 0.5 * u.sin()
    };
    let height = |j: usize| {
        let t = 1.0 - j as f32 / nv as f32;
        0.5 - 0.5 * (t * PI).cos() * (1.0 - 0.35 * (t * PI).sin())
    };
    let on_face = |i: usize, j: usize| {
        [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
            .iter()
            .all(|(i, j)| {
                let p = head_at(angle(*i), height(*j));
                angle(*i).cos() > 0.12
                    && p.x.abs() < FACE_WIDE * 0.5
                    && p.y > FACE_LOW
                    && p.y < FACE_LOW + FACE_WIDE
            })
    };
    let calm = |n: Vec3, p: Vec3| {
        // Light sees a much simpler head than there is, so that its shade stays clean.
        let ball =
            ((p - vec3(0.0, 1.505, -0.03)) / vec3(0.088, 0.135, 0.105).powf(2.0)).normalize();
        n.lerp(ball, 0.70)
    };
    d.net_of(
        |i, j| Some(if on_face(i, j) { FACE } else { SKIN }),
        nu,
        nv,
        true,
        |i, j| {
            let p = head_at(angle(i), height(j));
            Knot {
                at: p,
                uv: vec2(p.x / FACE_WIDE + 0.5, 1.0 - (p.y - FACE_LOW) / FACE_WIDE),
                who: vec![(bone, 1.0)],
            }
        },
        calm,
    );
    for s in [-1.0, 1.0] {
        // Ears: a rim around a hollow.
        d.net(
            SKIN,
            16,
            10,
            true,
            |i, j| {
                let (a, t) = (i as f32 / 16.0 * TAU, j as f32 / 10.0);
                let r = (t * PI).sin().max(0.0).powf(0.7);
                let hollow = 0.6 * smooth(0.45, 0.0, t);
                let y = a.sin() * r * 0.029 * if a.sin() > 0.0 { 1.0 } else { 0.92 };
                let z = a.cos() * r * 0.0165 * (1.0 + 0.25 * a.sin());
                let out = 0.012 * (0.5 - t) * (1.0 - hollow * (1.0 - r).max(0.0) * 2.0);
                Knot {
                    at: vec3(
                        s * (0.0815 + out - z * 0.25),
                        1.497 + y,
                        -0.018 + s * z * s - y * 0.12,
                    ),
                    uv: vec2(0.5, 0.5),
                    who: vec![(bone, 1.0)],
                }
            },
            |n, _| n,
        );
    }
    if let Some(p) = d.pieces.get_mut(SKIN) {
        mend(p);
    }
    let (chest, neck) = (d.find("Chest"), d.find("Neck"));
    let r = |y: f32, z: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(0.0, y, z), x, dz, w);
    d.limb(
        NECK,
        &[
            r(1.47, -0.022, 0.040, 0.042, &[(bone, 1.0)]),
            r(1.43, -0.020, 0.0405, 0.043, &[(bone, 0.8), (neck, 0.2)]),
            r(1.39, -0.016, 0.040, 0.041, &[(bone, 0.3), (neck, 0.7)]),
            r(1.35, -0.014, 0.043, 0.042, &[(neck, 0.8), (chest, 0.2)]),
            r(1.32, -0.012, 0.060, 0.050, &[(chest, 1.0)]),
            r(1.29, -0.010, 0.10, 0.06, &[(chest, 1.0)]),
        ],
        24,
        Vec3::X,
        |_, _| 0.0,
    );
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
    /// Broad locks lie around the head and body like a sheet around a ball of this size.
    bend: f32,
    /// How much of the way to the colour of the tips it goes.
    tint: f32,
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
            let t = if i == 0 {
                t.min(1.0)
            } else if i + 2 == self.points.len() {
                t.max(0.0)
            } else {
                t.clamp(0.0, 1.0)
            };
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
        (
            best,
            vec![
                (self.bones[i.min(last) as usize], 1.0 - f),
                (self.bones[(i + 1.0).min(last) as usize], f),
            ],
        )
    }
}

fn lock(d: &mut Doll, l: &Lock, who: &dyn Fn(Vec3) -> Weights) {
    let n = l.rows;
    let u0 = luck(l.seed);
    let out = |p: Vec3| {
        let c = if p.y > SKULL.y {
            SKULL
        } else {
            vec3(0.0, p.y, -0.02 - (SKULL.y - p.y).min(0.3) * 0.08)
        };
        (p - c).normalize_or(Vec3::Z)
    };
    let frames: Vec<(Vec3, Vec3, Vec3, f32, f32)> = (0..=n)
        .map(|j| {
            let t = j as f32 / n as f32;
            let way = (through(l.path, (t + 0.02).min(1.0)) - through(l.path, (t - 0.02).max(0.0)))
                .normalize_or(Vec3::NEG_Y);
            let mut p = through(l.path, t);
            let o = out(p);
            let side = way.cross(o).normalize_or(Vec3::X);
            p += side * (t * 7.0 + l.seed as f32).sin() * l.twist * t * t;
            let up = side.cross(way);
            // A long blade: widest before its middle, then ever narrower to a sharp tip.
            let w = smooth(-0.12, l.root, t)
                * (1.0 - t.powf(1.6)).max(0.0).powf(0.95)
                * (1.0 + 0.10 * (t * 9.0 + l.seed as f32).sin());
            (
                p,
                side,
                up,
                l.wide * 0.5 * w,
                l.thick * w.sqrt().min(1.0) * if t > 0.9 { (1.0 - t) / 0.1 } else { 1.0 },
            )
        })
        .collect();
    let sides = l.sides;
    d.net(
        HAIR,
        sides,
        n,
        true,
        |i, j| {
            let (p, side, up, w, h) = frames[j];
            let u = i as f32 / sides as f32;
            let (s, c) = (u * TAU).sin_cos();
            // Rounded above with a hint of a ridge, flatter below.
            let high = if c > 0.0 {
                c * (0.62 + 0.38 * c * c)
            } else {
                c * 0.35
            };
            let round = (s * w).powi(2) / (2.0 * l.bend);
            Knot {
                at: p - side * s * w + up * (high * h - round),
                uv: vec2(
                    ((u0 * 8.0).floor() + 0.5 + 0.47 * s) / 8.0,
                    j as f32 / n as f32 * l.tint,
                ),
                who: who(p),
            }
        },
        |n, p| {
            // Half the shape of the whole head, so that light falls on it as on one mass and not on noodles.
            n.lerp(out(p), 0.38)
        },
    );
}

/// Fine strands that leave a broad lock halfway down and end beside its tip, so that it doesn't end in one blunt blade.
fn wisps(d: &mut Doll, l: &Lock, who: &dyn Fn(Vec3) -> Weights) {
    for (k, s) in [1.0f32, -1.0].into_iter().enumerate() {
        let r = |n: i32| luck(l.seed * 13 + k as i32 * 7 + n * 211);
        let (from, to) = (0.42 + 0.16 * r(1), 0.88 + 0.12 * r(2));
        let path: Vec<Vec3> = (0..=5)
            .map(|i| {
                let u = i as f32 / 5.0;
                let t = from + (to - from) * u;
                let p = through(l.path, t);
                let way = (through(l.path, (t + 0.03).min(1.0)) - through(l.path, t - 0.03))
                    .normalize_or(Vec3::NEG_Y);
                let out = (p - vec3(0.0, p.y.min(SKULL.y), -0.02)).normalize_or(Vec3::Z);
                p + way.cross(out).normalize_or(Vec3::X)
                    * s
                    * l.wide
                    * (0.16 + (0.20 + 0.22 * r(3)) * u * u)
                    + out * l.thick * (0.30 - 1.3 * smooth(0.45, 0.0, u))
            })
            .collect();
        lock(
            d,
            &Lock {
                path: &path,
                wide: 0.008 + 0.007 * r(4),
                thick: 0.0045,
                root: 0.25,
                twist: 0.0,
                bend: 1.0,
                tint: l.tint,
                seed: l.seed + 300 + k as i32,
                rows: 12,
                sides: 4,
            },
            who,
        );
    }
}

/// Where hair lies: `a` degrees around the head from the front, `s` metres along it from the crown, `out` above the skull.
/// All locks lie on this one smooth shape, so together they are a single rounded mass.
fn mantle(a: f32, s: f32, out: f32) -> Vec3 {
    const OVER: f32 = 0.172;
    const PART: f32 = -13.0;
    // Combed away from a parting on her right.
    let a = a + (a - PART) * 0.42 * smooth(0.05, 0.20, s) * smooth(95.0, 35.0, a.abs());
    // In front it follows the head down to the cheeks, elsewhere it hangs free from the ears.
    let end = -34.0 + 24.0 * smooth(60.0, 105.0, a.abs());
    let up = 90.0 - s / OVER * 90.0;
    let full = 0.010 + 0.017 * smooth(0.0, 0.09, s) + 0.006 * (-((s - 0.13) / 0.05).powi(2)).exp();
    let p = scalp(a, up.max(end), full + out);
    let rest = ((end - up) / 90.0 * OVER).max(0.0);
    let d = vec3(a.to_radians().sin(), 0.0, a.to_radians().cos());
    let mut p = p - Vec3::Y * rest
        + d * (0.020 * (rest / 0.10).min(1.0) * (1.0 - 0.5 * smooth(0.1, 0.5, rest))
            + 0.03 * smooth(0.35, 0.8, rest));
    if a.abs() > 90.0 {
        // Behind the shoulders and down the back.
        let k = smooth(1.46, 1.34, p.y);
        // Fullest in the middle, and close to the body at the sides: a rounded mass and not a sheet.
        p.z += ((-0.100 - out - 0.085 * (1.0 - d.x * d.x).max(0.0).sqrt()).min(p.z) - p.z) * k;
    }
    p
}

/// One lock of the mass: from `a0` to `a1` degrees around the head and `long` metres from the crown. Down to `split` it touches its neighbours.
struct Strand {
    a0: f32,
    a1: f32,
    long: f32,
    split: f32,
    lift: f32,
    curl: f32,
    flick: f32,
    rows: usize,
    seed: i32,
}

impl Strand {
    fn at(&self, u: f32, t: f32, above: bool) -> Vec3 {
        let s = t * self.long;
        let x = ((s - self.split) / (self.long - self.split)).clamp(0.0, 1.0);
        // From full width to a sharp tip in one even curve.
        let w = (1.0 - x.powf(1.7)).max(0.0);
        // Long ones swing in an S on their way down.
        let wave = if self.long > 0.45 {
            13.0 * (x * 5.0 + self.seed as f32 * 1.7).sin() * x
        } else {
            0.0
        };
        let a = (self.a0 + self.a1) * 0.5
            + u * (self.a1 - self.a0) * 0.5 * w * 1.03
            + self.curl * x * x
            + wave;
        // And they spread to both sides.
        let a = if self.long > 0.45 && a.abs() > 90.0 {
            let b = a.rem_euclid(360.0) - 180.0;
            180.0 + b * (1.0 + 0.45 * x)
        } else {
            a
        };
        // Long locks get thicker on their way down, so that light and shade fall between them.
        let full = if self.long > 0.45 {
            0.0115 + 0.0130 * smooth(0.18, 0.42, s)
        } else {
            0.0115
        };
        let deep = full * smooth(0.03, 0.17, s) * (0.35 + 0.65 * w);
        let round = (1.0 - u * u).max(0.0).powf(0.55);
        // Every layer begins in the same place at the crown.
        let lift = if self.lift > 0.0 {
            self.lift * smooth(0.05, 0.16, s) - 0.004 * smooth(0.10, 0.03, s)
        } else {
            self.lift
        };
        let out = lift
            + if above {
                deep * round
            } else {
                -0.0020 * w * round
            };
        mantle(a, s, out + self.flick * x * x)
    }
}

fn strand(d: &mut Doll, l: &Strand, tint: f32, who: &dyn Fn(f32, Vec3) -> Weights) {
    let column = l.seed.rem_euclid(8) as f32;
    for above in [true, false] {
        let nu = if above { 10 } else { 4 };
        d.net(
            HAIR,
            nu,
            l.rows,
            false,
            |i, j| {
                // Rows lie closer together towards the tip.
                let t = j as f32 / l.rows as f32;
                let t = t + 0.10 * (t * PI).sin();
                let u = i as f32 / nu as f32 * 2.0 - 1.0;
                let u = if above { u } else { -u };
                // More points near the edges, where it curves most.
                let u = u * (1.35 - 0.35 * u * u);
                let p = l.at(u, t, above);
                Knot {
                    at: p,
                    uv: vec2((column + 0.5 + 0.47 * u) / 8.0, t * tint),
                    who: who(t, p),
                }
            },
            |n, p| {
                let c = if p.y > SKULL.y {
                    SKULL
                } else {
                    vec3(0.0, p.y, -0.02)
                };
                // Light falls on the head as on one mass, and lower down more on every lock by itself.
                n.lerp(
                    (p - c).normalize_or(Vec3::Z),
                    0.12 + 0.18 * smooth(1.30, 1.50, p.y),
                )
            },
        );
    }
}

/// Hair that is wound around itself at the back of the head.
fn bun(d: &mut Doll, knot: Vec3, next: &mut dyn FnMut() -> i32, who: &dyn Fn(Vec3) -> Weights) {
    let middle = knot + vec3(0.0, 0.012, -0.030);
    for k in 0..5 {
        let turn = k as f32 * 1.26;
        // Loops of a ball of wool, each tilted another way.
        let tilt = Quat::from_rotation_z(turn) * Quat::from_rotation_y(0.75);
        let path: Vec<Vec3> = (0..=9)
            .map(|i| {
                let a = i as f32 / 9.0 * 5.4;
                middle
                    + tilt
                        * vec3(a.sin() * 0.040, a.cos() * 0.036, 0.010 * (a * 0.5).sin())
                        * (1.0 - 0.02 * i as f32)
            })
            .collect();
        lock(
            d,
            &Lock {
                path: &path,
                wide: 0.046,
                thick: 0.017,
                root: 0.10,
                twist: 0.0,
                bend: 1.0,
                tint: 0.7,
                seed: next(),
                rows: 30,
                sides: 10,
            },
            who,
        );
    }
    for (x, y) in [(0.030, 0.050), (-0.034, 0.030), (0.010, -0.050)] {
        let path = [
            middle,
            middle + vec3(x, y, -0.020),
            middle + vec3(x * 2.0, y * 1.5, -0.034),
            middle + vec3(x * 2.6, y * 1.5 - 0.020, -0.050),
        ];
        lock(
            d,
            &Lock {
                path: &path,
                wide: 0.012,
                thick: 0.005,
                root: 0.2,
                twist: 0.0,
                bend: 1.0,
                tint: 1.0,
                seed: next(),
                rows: 12,
                sides: 6,
            },
            who,
        );
    }
}

/// Three strands over and under each other, tied near their end.
fn braid(d: &mut Doll, look: &Look, bone: u16, knot: Vec3, next: &mut dyn FnMut() -> i32) {
    let long = 0.50 + 0.36 * look.length;
    let middle = |t: f32| {
        knot + vec3(
            0.030 * (t * 3.0).sin() * t,
            0.012 * (1.0 - t) - long * t,
            -0.030 - 0.060 * smooth(0.0, 0.35, t) + 0.020 * t,
        )
    };
    let joints: Vec<Vec3> = (0..=6).map(|i| middle(i as f32 / 6.0)).collect();
    let bones = d.chain("HairBraid_", bone, &joints, [22.0, 4.5, 1.0, 0.4, 0.030]);
    let tress = Tress {
        bones,
        points: joints,
    };
    let who = |p: Vec3| -> Weights {
        let (_, mut w) = tress.at(p);
        let sum: f32 = w.iter().map(|w| w.1).sum();
        w.push((bone, (1.0 - sum).max(0.0)));
        w
    };
    const END: f32 = 0.86;
    let turns = 4.5 + 3.0 * look.length;
    for k in 0..3 {
        let path: Vec<Vec3> = (0..=40)
            .map(|i| {
                let t = i as f32 / 40.0 * END;
                let a = t / END * turns * PI + k as f32 * TAU / 3.0;
                let wide = 0.030 * (1.0 - 0.45 * t) * smooth(-0.10, 0.10, t);
                middle(t) + vec3(a.sin() * wide, 0.0, (a * 2.0).sin() * wide * 0.55)
            })
            .collect();
        // Each keeps its width to the end, where the tie holds it.
        lock(
            d,
            &Lock {
                path: &path,
                wide: 0.050,
                thick: 0.017,
                root: 0.04,
                twist: 0.0,
                bend: 1.0,
                tint: 0.95,
                seed: next(),
                rows: 64,
                sides: 8,
            },
            &who,
        );
    }
    let at = middle(END * 0.90);
    let ring: Vec<Vec3> = (0..=10)
        .map(|i| {
            let (a, b) = (i as f32 / 10.0 * TAU).sin_cos();
            at + vec3(a * 0.0165, 0.0, b * 0.0150)
        })
        .collect();
    d.cord(GOLD, &ring, 0.0055, &who);
    for k in 0..5 {
        let a = k as f32 * 1.26;
        let path = [
            at + Vec3::Y * 0.030,
            at,
            at + vec3(a.sin() * 0.022, -0.050, a.cos() * 0.018),
            at + vec3(
                a.sin() * 0.012,
                -0.120 - 0.02 * luck(k + 77),
                a.cos() * 0.010,
            ),
        ];
        lock(
            d,
            &Lock {
                path: &path,
                wide: 0.030,
                thick: 0.011,
                root: 0.45,
                twist: 0.0,
                bend: 1.0,
                tint: 1.0,
                seed: next(),
                rows: 14,
                sides: 7,
            },
            &who,
        );
    }
}

/// A high tail on each side of the head, tied with rings.
fn two_tails(
    d: &mut Doll,
    look: &Look,
    hung: &Hung,
    next: &mut dyn FnMut() -> i32,
    whole: &dyn Fn(Vec3) -> Weights,
) {
    for s in [1.0f32, -1.0] {
        let knot = scalp(s * 118.0, 30.0, 0.026);
        // From the parting at the back and from the front to the tie.
        for i in 0..12 {
            let seed = next();
            let turn = s * (62.0 + (i as f32 + 0.5) / 12.0 * 122.0);
            let low = if turn.abs() > 105.0 { -40.0 } else { -10.0 };
            let half = (turn + s * 118.0) * 0.5;
            let path = [
                scalp(turn, low, 0.001),
                scalp(turn + (half - turn) * 0.4, low * 0.4 + 8.0, 0.009),
                scalp(half, 24.0, 0.013),
                knot + vec3(0.0, 0.004, 0.0),
            ];
            lock(
                d,
                &Lock {
                    path: &path,
                    wide: 0.050,
                    thick: 0.010,
                    root: 0.1,
                    twist: 0.0,
                    bend: 0.12,
                    tint: 0.5,
                    seed,
                    rows: 14,
                    sides: 10,
                },
                whole,
            );
            // And from the crown down.
            let path = [
                CROWN + vec3(s * 0.004, 0.0, 0.03 - i as f32 * 0.011),
                scalp(turn, 62.0, 0.010),
                scalp((turn + half) * 0.5, 42.0, 0.013),
                knot,
            ];
            if i % 2 == 0 {
                lock(
                    d,
                    &Lock {
                        path: &path,
                        wide: 0.052,
                        thick: 0.010,
                        root: 0.1,
                        twist: 0.0,
                        bend: 0.12,
                        tint: 0.5,
                        seed: seed + 60,
                        rows: 12,
                        sides: 10,
                    },
                    whole,
                );
            }
        }
        for i in 0..4 {
            let seed = next();
            let a = i as f32 * 1.6;
            let end = 0.40 + 0.42 * look.length + 0.20 * luck(seed);
            // Every lock curls up in its own way at the end.
            let tip = 0.02 + 0.13 * luck(seed + 9);
            let path: Vec<Vec3> = (0..=8)
                .map(|k| {
                    let t = k as f32 / 8.0;
                    let c = through(
                        &[
                            knot,
                            knot + vec3(s * 0.050, 0.030, -0.014),
                            knot + vec3(s * 0.115, -0.030, -0.030),
                            knot + vec3(s * 0.165, -end * 0.26, -0.070),
                            knot + vec3(s * 0.100, -end * 0.52, -0.085),
                            knot + vec3(s * 0.065, -end * 0.74, -0.050),
                            knot + vec3(s * (0.130 + tip * 0.3), -end * 0.94, -0.060),
                            knot + vec3(s * (0.170 + tip), -end * (0.98 - tip * 0.3), -0.080),
                            knot + vec3(s * (0.160 + tip * 1.4), -end * (0.90 - tip), -0.070),
                        ],
                        t,
                    );
                    let swell = 0.15 + 0.95 * (t * PI * 0.66).sin();
                    c + vec3(a.sin(), 0.0, a.cos()) * 0.026 * swell
                })
                .collect();
            hung(
                d,
                [0.10, 1.0],
                format!("HairTwin{}{i}_", if s > 0.0 { 'L' } else { 'R' }),
                path,
                2,
                [24.0, 4.3, 0.5, 0.55, 0.022],
                [0.072, 0.019, 0.28, 0.0],
                seed,
            );
        }
        let out = (knot - SKULL).normalize();
        let x = out.cross(Vec3::Y).normalize();
        let y = x.cross(out);
        let ring: Vec<Vec3> = (0..=10)
            .map(|i| {
                let (a, b) = (i as f32 / 10.0 * TAU).sin_cos();
                knot + out * 0.010 + (x * a + y * b) * 0.021
            })
            .collect();
        d.cord(GOLD, &ring, 0.0060, whole);
    }
}
/// Makes a lock that hangs on bones of its own: bend and tint, name, path, where it hangs free, how it swings, and its size.
type Hung<'a> = dyn Fn(&mut Doll, [f32; 2], String, Vec<Vec3>, usize, [f32; 5], [f32; 4], i32) + 'a;

/// Returns the triangles that throw the painted shade on the forehead.
fn hair(d: &mut Doll, look: &Look) -> std::ops::Range<usize> {
    let bone = d.find("Head");
    let whole = move |_: Vec3| vec![(bone, 1.0)];
    let short = look.style == 2;
    let bob = look.style == 3;
    // Combed to the back of the head, or to its sides.
    let tail = matches!(look.style, 1 | 4 | 5);
    let twin = look.style == 6;
    // The band of these reaches down to the brow.
    let combed = matches!(look.crown, 1 | 2);

    // What lies below everything, so that no skin shows between the locks.
    d.net(
        HAIR,
        36,
        15,
        true,
        |i, j| {
            let turn = 180.0 + i as f32 / 36.0 * 360.0;
            // It slopes up in front of the ears, so that it never ends in an edge on the cheek.
            let front = smooth(-0.15, 0.85, turn.to_radians().cos());
            let low = -48.0 + 86.0 * front;
            let up = 90.0 - (90.0 - low) * (j as f32 / 15.0);
            Knot {
                at: scalp(turn, up, 0.003 - 0.006 * (j as f32 / 15.0).powi(4)),
                uv: vec2(i as f32 / 36.0 * 3.0, j as f32 / 15.0 * 0.55),
                who: vec![(bone, 1.0)],
            }
        },
        |n, _| n,
    );
    // Its inside, which shows beside the neck.
    d.net(
        HAIR,
        32,
        6,
        true,
        |i, j| {
            let turn = 180.0 - i as f32 / 32.0 * 360.0;
            let front = smooth(-0.15, 0.85, turn.to_radians().cos());
            let up = 90.0 - (138.0 - 86.0 * front) * (j as f32 / 6.0);
            Knot {
                at: scalp(turn, up, -0.004 * (j as f32 / 6.0)),
                uv: vec2(i as f32 / 32.0 * 2.0, 0.05),
                who: vec![(bone, 1.0)],
            }
        },
        |n, _| n,
    );

    // Every large lock that hangs down has bones of its own, so it swings as one shape.
    let hung = |d: &mut Doll,
                [bend, tint]: [f32; 2],
                name: String,
                path: Vec<Vec3>,
                from: usize,
                how: [f32; 5],
                l: [f32; 4],
                seed: i32| {
        let joints: Vec<Vec3> = path[from..]
            .iter()
            .step_by(2)
            .copied()
            .chain(
                (path.len() - from)
                    .is_multiple_of(2)
                    .then(|| path[path.len() - 1]),
            )
            .collect();
        let bones = d.chain(&name, bone, &joints, how);
        let tress = Tress {
            bones,
            points: joints,
        };
        let who = move |p: Vec3| -> Weights {
            let (_, mut w) = tress.at(p);
            let sum: f32 = w.iter().map(|w| w.1).sum();
            w.push((bone, (1.0 - sum).max(0.0)));
            w
        };
        let [wide, thick, root, twist] = l;
        let l = Lock {
            path: &path,
            wide,
            thick,
            root,
            twist,
            bend,
            tint,
            seed,
            rows: 38,
            sides: if wide > 0.05 { 12 } else { 8 },
        };
        lock(d, &l, &who);
        if wide > 0.09 {
            wisps(d, &l, &who);
        }
    };
    let loose = [24.0, 4.3, 0.5, 0.55, 0.022];
    let mut seed = 40;
    let mut next = || {
        seed += 1;
        seed
    };
    if twin {
        two_tails(d, look, &hung, &mut next, &whole);
    } else if !tail {
        // The mane: a layer of long locks below, a shorter one above it.
        let low = if short {
            1.33 - (look.length - 0.5) * 0.12
        } else {
            0.86 - (look.length - 0.5) * 0.56
        };
        let open = !short && !bob;
        for (layer, count) in [(0, 7), (1, 5), (2, if open { 6 } else { 0 })] {
            for i in 0..count {
                let s = next();
                let r = |n: i32| luck(s * 17 + n * 401);
                // Uneven widths that still meet.
                let edge = |i: usize| {
                    104.0
                        + 152.0
                            * (i as f32
                                + if i == 0 || i == count {
                                    0.0
                                } else {
                                    (luck(i as i32 * 57 + layer * 311) - 0.5) * 0.5
                                })
                            / count as f32
                };
                let long = if bob {
                    0.325 + 0.012 * r(1) - 0.030 * layer as f32 + (look.length - 0.5) * 0.10
                } else if short {
                    0.30 + 0.05 * r(1) - 0.05 * layer as f32
                } else {
                    (1.52 - low) + 0.18 - 0.16 * r(1) - 0.21 * layer as f32
                        + if layer == 2 { 0.16 * r(9) } else { 0.0 }
                };
                let split = if bob {
                    long * 0.86
                } else if short {
                    0.17
                } else {
                    (0.24 + 0.16 * r(2)).min(long * 0.6)
                };
                let l = Strand {
                    a0: edge(i),
                    a1: edge(i + 1),
                    long,
                    split,
                    lift: layer as f32 * if open { 0.017 } else { 0.010 },
                    curl: (r(3) - 0.5) * if short || bob { 16.0 } else { 38.0 },
                    flick: if bob {
                        -0.016
                    } else if short {
                        0.030
                    } else {
                        0.045 + 0.055 * r(4)
                    },
                    rows: if short || bob { 20 } else { 30 },
                    seed: s,
                };
                let from = 0.20f32;
                let steps = (((long - from) / 0.115).ceil() as usize).max(2);
                let joints: Vec<Vec3> = (0..=steps)
                    .map(|k| {
                        l.at(
                            0.0,
                            (from + (long - from) * k as f32 / steps as f32) / long,
                            true,
                        )
                    })
                    .collect();
                let bones = d.chain(&format!("HairBack{layer}{i}_"), bone, &joints, loose);
                let tress = Tress {
                    bones,
                    points: joints,
                };
                let who = |_: f32, p: Vec3| {
                    let (_, mut w) = tress.at(p);
                    let sum: f32 = w.iter().map(|w| w.1).sum();
                    w.push((bone, (1.0 - sum).max(0.0)));
                    w
                };
                strand(d, &l, 1.0, &who);
                // A thin one that leaves the lock below it, and swings along with it.
                if open && layer > 0 && i % 2 == 0 {
                    let at = l.a0 + (l.a1 - l.a0) * (0.25 + 0.5 * r(6));
                    let thin = Strand {
                        a0: at,
                        a1: at + 5.5,
                        long: long * (0.90 + 0.16 * r(7)),
                        split: long * 0.45,
                        lift: l.lift + 0.021,
                        curl: l.curl + 24.0 * (r(8) - 0.5),
                        flick: l.flick + 0.030,
                        rows: 20,
                        seed: s + 500,
                    };
                    strand(d, &thin, 1.0, &who);
                }
            }
        }
    } else {
        let knot = vec3(0.0, 1.605, -0.135);
        for i in 0..22 {
            let s = next();
            let turn = 62.0 + (i as f32 + 0.5) / 22.0 * 236.0;
            let side = turn.to_radians().sin();
            let low = if turn.to_radians().cos() < -0.2 {
                -40.0
            } else {
                -12.0 + 10.0 * luck(s)
            };
            let path = [
                scalp(turn, low, 0.001),
                scalp(turn + side * 14.0, low * 0.4 + 12.0, 0.008),
                scalp(180.0 - side * 32.0, 34.0, 0.010),
                knot + vec3(side * 0.014, 0.0, 0.012),
            ];
            lock(
                d,
                &Lock {
                    path: &path,
                    wide: 0.054,
                    thick: 0.010,
                    root: 0.1,
                    twist: 0.0,
                    bend: 0.12,
                    tint: 0.5,
                    seed: s,
                    rows: 14,
                    sides: 10,
                },
                &whole,
            );
        }
        match look.style {
            4 => bun(d, knot, &mut next, &whole),
            5 => braid(d, look, bone, knot, &mut next),
            _ => {}
        }
        for i in 0..if look.style == 1 { 7 } else { 0 } {
            let s = next();
            let a = i as f32 * 2.4;
            let r = 0.055 * ((i as f32 + 0.5) / 7.0).sqrt();
            let end = (0.66 + 0.34 * luck(s + 4))
                * (0.70 + 0.60 * look.length).min(1.0 + 0.2 * (look.length - 0.5));
            let path: Vec<Vec3> = (0..=8)
                .map(|k| {
                    let t = k as f32 / 8.0;
                    let c = through(
                        &[
                            knot,
                            knot + vec3(0.0, 0.036, -0.060),
                            knot + vec3(0.0, -0.02, -0.150),
                            knot + vec3(0.0, -0.17, -0.190),
                            knot + vec3(0.0, -0.36, -0.160),
                            knot + vec3(0.0, -0.55, -0.150),
                            knot + vec3(0.0, -0.78, -0.220),
                        ],
                        t * end,
                    );
                    let swell = 0.15 + 1.25 * (t * PI * 0.62).sin();
                    c + vec3(
                        a.sin() * r * swell * 1.35 + 0.05 * (t * 4.5 + a).sin() * t,
                        0.0,
                        a.cos() * r * swell,
                    )
                })
                .collect();
            hung(
                d,
                [0.10, 1.0],
                format!("HairTail{i}_"),
                path,
                2,
                loose,
                [0.100 + 0.030 * luck(s), 0.020, 0.25, 0.0],
                s,
            );
        }
        let ring: Vec<Vec3> = (0..=10)
            .map(|i| {
                let a = i as f32 / 10.0 * TAU;
                knot + vec3(a.sin() * 0.026, a.cos() * 0.023, -0.006)
            })
            .collect();
        d.cord(GOLD, &ring, 0.0065, whole);
    }
    // Over the ears, and long ones beside the face.
    let side_low = if short {
        1.40
    } else if bob {
        1.395
    } else if look.style == 4 {
        1.36
    } else if look.style == 5 {
        1.30
    } else if twin {
        1.24
    } else {
        1.13 - (look.length - 0.5) * 0.30
    };
    for s in [-1.0, 1.0f32] {
        for (k, turn, end, wide, flick) in [
            (1, 77.0, side_low - 0.03 * s, 0.084, 0.030),
            (2, 68.0, side_low + 0.12, 0.032, 0.050),
        ] {
            // Short hair is complete without them.
            if short || bob || look.style == 4 && k == 2 {
                continue;
            }
            let seed = next();
            let p = scalp(s * turn, -4.0, 0.013);
            let top = CROWN + vec3(s * 0.012, 0.0, 0.034);
            let mut path = vec![
                top,
                scalp(s * (turn - 10.0), 58.0, 0.012),
                scalp(s * (turn - 2.0), 26.0, 0.015),
                p,
            ];
            for i in 1..=5 {
                let t = i as f32 / 5.0;
                let out = 0.026 * (t * PI * 0.95).sin() + flick * t.powi(3);
                let y = p.y + (end - p.y) * t;
                // Long ones fall over the collar and lie on the chest, not in the shoulder.
                let over = if k == 1 || k == 2 {
                    smooth(1.45, 1.35, y)
                } else {
                    0.0
                };
                let free = vec3(
                    p.x + s * out,
                    y,
                    p.z + 0.024 * (t * PI * 1.3).sin() + 0.012 * t,
                );
                let curl = 0.020 * (t * PI * 2.1 + if s < 0.0 { 0.5 } else { 0.0 }).sin() * t;
                path.push(free.lerp(
                    vec3(
                        s * (0.098 + 0.010 * (t * 5.0).sin()) + curl,
                        y,
                        0.122 - 0.10 * (1.33 - y).max(0.0) + 0.10 * (1.20 - y).max(0.0),
                    ),
                    over,
                ));
            }
            hung(
                d,
                if k < 2 {
                    [0.10, 0.62 + 0.26 * k as f32]
                } else {
                    [1.0, 0.6]
                },
                format!("HairSide{}{k}_", if s < 0.0 { 'R' } else { 'L' }),
                path,
                3,
                [40.0, 4.5, 0.8, 0.7, 0.012],
                [wide, 0.021, 0.28, 0.0],
                seed,
            );
        }
    }
    // The fringe: a few large blades, parted to her right, that sweep over the brow.
    let from = d.pieces[HAIR].indices.len();
    // How many degrees the lock beside each cheek sweeps in towards the chin.
    const CHEEK: f32 = 46.0;
    let locks: [(f32, f32, f32, f32, f32); 20] = [
        // From and to (degrees), how long, how far its tip turns aside (degrees) and lifts. First those below, which close the gaps.
        (-40.0, -22.0, 0.196, 4.0, -0.004),
        (-22.0, -5.0, 0.182, 3.0, -0.004),
        (-5.0, 12.0, 0.184, -3.0, -0.004),
        (10.0, 30.0, 0.186, -4.0, -0.004),
        (-112.0, -88.0, 0.310, 6.0, 0.016),
        (-92.0, -65.0, 0.248, CHEEK, -0.008),
        (-65.0, -45.0, 0.250, 9.0, 0.010),
        (-45.0, -28.0, 0.200, 3.0, 0.008),
        (-28.0, -14.0, 0.184, 8.0, 0.008),
        (-14.0, 4.0, 0.188, 8.0, 0.010),
        (4.0, 19.0, 0.180, -4.0, 0.008),
        (19.0, 40.0, 0.190, -4.0, 0.008),
        (40.0, 63.0, 0.246, -10.0, 0.010),
        (63.0, 92.0, 0.252, -CHEEK, -0.008),
        (88.0, 112.0, 0.310, -6.0, 0.016),
        // Fine strands that lie over them and cross their edges.
        (-34.0, -30.0, 0.206, 5.0, 0.012),
        (-17.0, -13.5, 0.190, 12.0, 0.012),
        (1.0, 4.0, 0.196, 8.0, 0.012),
        (17.0, 21.0, 0.190, -11.0, 0.012),
        (50.0, 55.0, 0.275, -14.0, 0.014),
    ];
    for (i, (a0, a1, long, curl, flick)) in locks.into_iter().enumerate() {
        let s = next();
        let lift = if i < 4 {
            -0.007
        } else if i < 15 {
            0.0
        } else {
            0.0105
        };
        let middle = (a0 + a1) * 0.5;
        // Below a crown the hair of the brow is swept back instead, see below.
        if combed && middle.abs() < 52.0 {
            continue;
        }
        let long = long + (look.fringe - 0.5) * 0.07;
        let l = Strand {
            a0,
            a1,
            long,
            split: long
                * if curl.abs() == CHEEK {
                    0.36
                } else {
                    0.60 + 0.10 * luck(s)
                },
            lift: if curl.abs() == CHEEK { 0.006 } else { lift },
            curl,
            flick,
            rows: if i < 15 { 22 } else { 16 },
            seed: s,
        };
        let own = d.chain(
            &format!("HairFront{s}_"),
            bone,
            &[l.at(0.0, 0.62, true), l.at(0.0, 1.0, true)],
            [170.0, 9.0, 0.6, 0.7, 0.008],
        )[0];
        strand(d, &l, 0.55, &|t, _| {
            let w = smooth(0.55, 1.0, t) * 0.8;
            vec![(own, w), (bone, 1.0 - w)]
        });
    }
    let to = d.pieces[HAIR].indices.len();
    if combed {
        // From behind the band up and over the head, in high, full waves.
        for (i, t) in [
            -62.0f32, -47.0, -33.0, -18.0, -5.0, 9.0, 21.0, 35.0, 49.0, 62.0,
        ]
        .into_iter()
        .enumerate()
        {
            let s = next();
            let high = if i % 2 == 0 { 0.010 } else { 0.0 } + 0.006 * luck(s);
            let path = [
                scalp(t, 22.0, 0.006),
                scalp(t * 0.97, 36.0, 0.030 + high),
                scalp(t * 0.85, 58.0, 0.044 + high),
                scalp(t * 0.6, 82.0, 0.044 + high),
                scalp(180.0 - t * 0.6, 66.0, 0.036),
                scalp(180.0 - t * 0.7, 40.0, 0.022),
                scalp(180.0 - t * 0.7, 14.0, 0.026),
            ];
            lock(
                d,
                &Lock {
                    path: &path,
                    wide: 0.036,
                    thick: 0.021,
                    root: 0.16,
                    twist: 0.0,
                    bend: 1.0,
                    tint: 0.55,
                    seed: s + i as i32,
                    rows: 26,
                    sides: 12,
                },
                &whole,
            );
        }
        // A knot of three loops behind.
        for k in [-1.0f32, 0.15, 1.0] {
            let s = next();
            let top = CROWN + vec3(k * 0.034, 0.104 - 0.026 * k.abs(), -0.030);
            let path = [
                scalp(180.0 - k * 16.0, 62.0, 0.026),
                top + vec3(-k * 0.020, -0.012, -0.018),
                top,
                top + vec3(k * 0.034, -0.016, 0.006),
                scalp(180.0 - k * 52.0, 58.0, 0.030),
                scalp(180.0 - k * 56.0, 34.0, 0.024),
            ];
            lock(
                d,
                &Lock {
                    path: &path,
                    wide: 0.024,
                    thick: 0.011,
                    root: 0.10,
                    twist: 0.0,
                    bend: 1.0,
                    tint: 0.7,
                    seed: s,
                    rows: 26,
                    sides: 8,
                },
                &whole,
            );
        }
        return from..d.pieces[HAIR].indices.len();
    }
    if !look.curl {
        return from..to;
    }
    // One that stands up.
    let c = CROWN + vec3(0.0, 0.004, 0.012);
    let path = [
        c,
        c + vec3(-0.006, 0.032, 0.004),
        c + vec3(0.012, 0.056, 0.012),
        c + vec3(0.046, 0.050, 0.020),
        c + vec3(0.064, 0.030, 0.024),
    ];
    lock(
        d,
        &Lock {
            path: &path,
            wide: 0.014,
            thick: 0.005,
            root: 0.3,
            twist: 0.0,
            bend: 1.0,
            tint: 0.55,
            seed: 5,
            rows: 14,
            sides: 6,
        },
        &whole,
    );
    from..to
}

// Clothes

fn clothes(d: &mut Doll, look: &Look) {
    let f = |n: &str| d.find(n);
    let (hips, spine, chest, neck, head) =
        (f("Hips"), f("Spine"), f("Chest"), f("Neck"), f("Head"));
    let r = |y: f32, z: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(0.0, y, z), x, dz, w);

    // Coat, above the belt.
    d.limb(
        COAT,
        &[
            r(1.352, -0.014, 0.048, 0.046, &[(chest, 0.7), (neck, 0.3)]),
            r(1.335, -0.014, 0.078, 0.056, &[(chest, 1.0)]),
            r(1.313, -0.013, 0.122, 0.068, &[(chest, 1.0)]),
            r(1.278, -0.008, 0.152, 0.083, &[(chest, 1.0)]),
            r(1.235, 0.000, 0.149, 0.099, &[(chest, 1.0)]),
            r(1.185, 0.004, 0.138, 0.107, &[(chest, 1.0)]),
            r(1.130, 0.001, 0.121, 0.094, &[(chest, 0.6), (spine, 0.4)]),
            r(1.080, 0.000, 0.108, 0.084, &[(spine, 1.0)]),
            r(1.035, 0.000, 0.108, 0.085, &[(spine, 0.5), (hips, 0.5)]),
        ],
        48,
        Vec3::X,
        |u, t| 0.010 * smooth(0.55, 0.95, t) * (u * TAU * 11.0 + (t * 9.0).sin()).sin(),
    );
    // Each part has its own place in the picture of the coat.
    d.move_picture(COAT, 0, |uv| vec2(uv.x, uv.y * 0.25));
    // Hips below it.
    d.limb(
        LEGS,
        &[
            r(1.03, 0.0, 0.104, 0.082, &[(hips, 1.0)]),
            r(0.97, -0.004, 0.124, 0.099, &[(hips, 1.0)]),
            r(0.91, -0.006, 0.132, 0.104, &[(hips, 1.0)]),
            r(0.86, -0.004, 0.105, 0.088, &[(hips, 1.0)]),
            r(0.835, 0.0, 0.03, 0.05, &[(hips, 1.0)]),
        ],
        32,
        Vec3::X,
        |_, _| 0.0,
    );

    skirt(d, hips, look);
    // Belt with a buckle.
    d.limb(
        BOOTS,
        &[
            r(1.066, 0.0, 0.106, 0.083, &[(spine, 0.6), (hips, 0.4)]),
            r(1.064, 0.0, 0.1145, 0.0915, &[(spine, 0.6), (hips, 0.4)]),
            r(1.046, 0.0, 0.1155, 0.0925, &[(hips, 0.7), (spine, 0.3)]),
            r(1.028, 0.0, 0.1155, 0.0925, &[(hips, 1.0)]),
            r(1.026, 0.0, 0.108, 0.084, &[(hips, 1.0)]),
        ],
        40,
        Vec3::X,
        |_, _| 0.0,
    );
    let square = |c: Vec3, x: f32, y: f32| {
        [
            vec3(-x, y, 0.0),
            vec3(0.0, y * 1.06, 0.001),
            vec3(x, y, 0.0),
            vec3(x * 1.05, 0.0, 0.0),
            vec3(x, -y, 0.0),
            vec3(0.0, -y * 1.06, 0.001),
            vec3(-x, -y, 0.0),
            vec3(-x * 1.05, 0.0, 0.0),
            vec3(-x, y, 0.0),
        ]
        .map(|p| p + c)
    };
    if look.top == 2 || look.top != 1 && look.waist != 2 {
        part(
            d,
            parts::BUCKLE,
            vec3(0.0, 1.046, 0.0935),
            Quat::IDENTITY,
            false,
            &[(hips, 1.0)],
        );
    }
    // A pouch on her right side.
    let at = vec3(-0.100, 0.978, -0.066);
    let out = Quat::from_rotation_y(-2.2);
    if look.armour > 0 {
        part(
            d,
            parts::SETS[look.plates as usize].pouch,
            at - out * Vec3::Z * 0.016,
            out,
            false,
            &[(hips, 1.0)],
        );
    } else {
        d.net(
            BOOTS,
            24,
            12,
            true,
            |i, j| {
                let (a, h) = (i as f32 / 24.0 * TAU, j as f32 / 12.0 * PI);
                let b = |v: f32, p: f32| v.signum() * v.abs().powf(p);
                let q = vec3(
                    b(a.sin(), 0.45) * b(h.sin(), 0.35) * 0.042,
                    b(h.cos(), 0.5) * 0.038,
                    b(a.cos(), 0.5) * b(h.sin(), 0.35) * 0.018,
                );
                Knot {
                    at: at + out * q,
                    uv: vec2(i as f32 / 24.0, j as f32 / 12.0),
                    who: vec![(hips, 1.0)],
                }
            },
            |n, _| n,
        );
        d.bead(
            GOLD,
            at + out * vec3(0.0, -0.004, 0.019),
            vec3(0.006, 0.006, 0.004),
            out,
            hips,
        );
    }
    // A stone set in dark metal below the collar.
    if look.top == 0 || look.top == 3 {
        d.bead(
            STEEL,
            vec3(0.0, 1.196, 0.1055),
            vec3(0.015, 0.024, 0.008),
            Quat::IDENTITY,
            chest,
        );
        d.bead(
            GEM,
            vec3(0.0, 1.196, 0.1115),
            vec3(0.008, 0.015, 0.006),
            Quat::IDENTITY,
            chest,
        );
    }
    match look.top {
        0 => jacket(d, look, [chest, spine, hips]),
        1 => wrap(d, [chest, spine]),
        2 => breastplate(d, [chest, spine]),
        _ => {}
    }
    if look.top == 1 || look.top != 2 && look.waist == 2 {
        sash(d, [spine, hips]);
    }
    fittings(d, look, [chest, spine, neck]);
    if look.cut == 2 {
        // A long panel in front of the robe.
        let line = |t: f32| vec3(0.0, 1.040 - 0.70 * t, 0.100 + 0.135 * t.powf(0.6));
        ribbon(
            d,
            "Panel",
            hips,
            &line,
            &|t| 0.056 + 0.020 * t,
            [SCARF, LINING],
            Vec3::Z,
            0.0,
        );
    }

    // A fine chain that hangs across the hips, and earrings.
    let links = |d: &mut Doll, points: &[Vec3], count: usize, bone: u16| {
        d.cord(GOLD, points, 0.0011, move |_| vec![(bone, 1.0)]);
        for i in 1..count {
            let p = through(points, i as f32 / count as f32);
            let big = i % 4 == 2;
            d.bead(
                if big { GEM } else { GOLD },
                p,
                if big {
                    vec3(0.0044, 0.0068, 0.0036)
                } else {
                    Vec3::splat(0.0027)
                },
                Quat::IDENTITY,
                bone,
            );
        }
    };
    links(
        d,
        &[
            vec3(-0.128, 1.028, 0.022),
            vec3(-0.096, 0.990, 0.088),
            vec3(-0.030, 0.966, 0.128),
            vec3(0.030, 0.966, 0.128),
            vec3(0.096, 0.990, 0.088),
            vec3(0.128, 1.028, 0.022),
        ],
        28,
        hips,
    );
    for s in [-1.0, 1.0] {
        let at = vec3(s * 0.0835, 1.468, -0.010);
        d.bead(GOLD, at, Vec3::splat(0.0036), Quat::IDENTITY, head);
        d.cord(
            GOLD,
            &[at, at - Vec3::Y * 0.007, at - Vec3::Y * 0.014],
            0.0008,
            move |_| vec![(head, 1.0)],
        );
        d.bead(
            GEM,
            at - Vec3::Y * 0.021,
            vec3(0.0044, 0.0080, 0.0044),
            Quat::IDENTITY,
            head,
        );
        d.bead(
            STEEL,
            at - Vec3::Y * 0.038,
            vec3(0.0020, 0.0120, 0.0020),
            Quat::IDENTITY,
            head,
        );
    }

    for (s, side) in [(1.0, "Left"), (-1.0, "Right")] {
        let f = |n: &str| d.find(&format!("{side}{n}"));
        let (shoulder, upper, lower, hand, fingers, grip) = (
            f("Shoulder"),
            f("UpperArm"),
            f("LowerArm"),
            f("Hand"),
            f("Fingers"),
            f("Grip"),
        );
        let (thigh, shin, foot, toes) = (f("UpperLeg"), f("LowerLeg"), f("Foot"), f("Toes"));
        let a = |far: f32| arm(s, far);
        let w = |far: f32, x: f32, z: f32, w: &[(u16, f32)]| ring_at(a(far), x, z, w);
        // Sleeve, wider at the shoulder and with folds at the elbow.
        let from = d.pieces[COAT].uv.len();
        d.limb(
            COAT,
            &[
                ring_at(
                    vec3(s * 0.085, 1.292, -0.010),
                    0.030,
                    0.040,
                    &[(chest, 0.6), (shoulder, 0.4)],
                ),
                ring_at(
                    vec3(s * 0.118, 1.298, -0.011),
                    0.050,
                    0.055,
                    &[(chest, 0.3), (shoulder, 0.5), (upper, 0.2)],
                ),
                w(0.018, 0.056, 0.059, &[(shoulder, 0.35), (upper, 0.65)]),
                w(0.055, 0.053, 0.055, &[(upper, 1.0)]),
                w(0.13, 0.044, 0.047, &[(upper, 1.0)]),
                w(0.205, 0.040, 0.043, &[(upper, 0.9), (lower, 0.1)]),
                w(0.25, 0.040, 0.042, &[(upper, 0.5), (lower, 0.5)]),
                w(0.295, 0.040, 0.042, &[(upper, 0.1), (lower, 0.9)]),
                w(0.37, 0.039, 0.041, &[(lower, 1.0)]),
                w(0.42, 0.041, 0.043, &[(lower, 1.0)]),
            ],
            28,
            Vec3::X,
            move |u, t| {
                let elbow = (-((t - 0.67) / 0.14).powi(2)).exp();
                0.055 * elbow * ((t * 78.0) + (u * TAU + 1.0).sin() * 2.2).sin()
                    + 0.022 * smooth(0.15, 0.3, t) * (u * TAU * 5.0 + t * 7.0).sin()
            },
        );
        d.move_picture(COAT, from, |uv| vec2(uv.x, 0.25 + uv.y * 0.249));
        let outside = (vec3(s * -ARM.y, ARM.x, 0.0) * 0.55 + Vec3::Z * 0.83).normalize();
        let wide = |far: f32| {
            curve(
                &[
                    (0.018, 0.0575),
                    (0.055, 0.054),
                    (0.13, 0.0455),
                    (0.205, 0.0415),
                    (0.37, 0.040),
                    (0.42, 0.042),
                ],
                far,
            )
        };
        let seam: Vec<Vec3> = (0..=14)
            .map(|i| {
                let far = 0.03 + 0.36 * i as f32 / 14.0;
                a(far) + outside * (wide(far) + 0.0004)
            })
            .collect();
        let from = d.pieces[COAT].uv.len();
        d.cord(COAT, &seam, 0.0022, move |p| {
            let k = smooth(0.19, 0.31, (p.x.abs() - 0.13) / ARM.x.abs().max(0.2));
            vec![(upper, 1.0 - k), (lower, k)]
        });
        d.move_picture(COAT, from, |uv| vec2(uv.x * 0.2, 0.485));
        // Turned-back cuff with a gold edge. The other arm wears plates.
        if s > 0.0 {
            d.limb(
                LINING,
                &[
                    w(0.458, 0.030, 0.032, &[(lower, 1.0)]),
                    w(0.460, 0.042, 0.044, &[(lower, 1.0)]),
                    w(0.440, 0.0435, 0.0455, &[(lower, 1.0)]),
                    w(0.405, 0.0435, 0.0455, &[(lower, 1.0)]),
                    w(0.388, 0.046, 0.048, &[(lower, 1.0)]),
                    w(0.386, 0.040, 0.042, &[(lower, 1.0)]),
                ],
                28,
                Vec3::X,
                |_, _| 0.0,
            );
            for (far, x) in [(0.390, 0.0468), (0.456, 0.0432)] {
                let x_way = (Vec3::X - ARM * vec3(s, 1.0, 1.0) * s * ARM.x).normalize();
                let ring: Vec<Vec3> = (0..=16)
                    .map(|i| {
                        let q = i as f32 / 16.0 * TAU;
                        a(far) + x_way * q.sin() * x + Vec3::Z * q.cos() * (x + 0.002)
                    })
                    .collect();
                d.cord(GOLD, &ring, 0.0019, move |_| vec![(lower, 1.0)]);
            }
        }
        make_hand(d, s, [lower, hand, fingers, grip], look.armour > 0);

        // Legs and boots.
        let v = |y: f32, z: f32, dx: f32, x: f32, dz: f32, w: &[(u16, f32)]| {
            ring_at(vec3(s * (0.077 + dx), y, z), x, dz, w)
        };
        d.limb(
            LEGS,
            &[
                v(
                    0.95,
                    -0.004,
                    -0.016,
                    0.050,
                    0.080,
                    &[(hips, 0.9), (thigh, 0.1)],
                ),
                v(
                    0.90,
                    -0.005,
                    -0.010,
                    0.066,
                    0.086,
                    &[(hips, 0.5), (thigh, 0.5)],
                ),
                v(
                    0.83,
                    -0.002,
                    -0.004,
                    0.069,
                    0.083,
                    &[(hips, 0.1), (thigh, 0.9)],
                ),
                v(0.72, 0.002, 0.0, 0.062, 0.072, &[(thigh, 1.0)]),
                v(0.60, 0.004, 0.003, 0.053, 0.060, &[(thigh, 1.0)]),
                v(
                    0.53,
                    0.007,
                    0.004,
                    0.048,
                    0.054,
                    &[(thigh, 0.8), (shin, 0.2)],
                ),
                v(
                    0.485,
                    0.008,
                    0.005,
                    0.047,
                    0.053,
                    &[(thigh, 0.5), (shin, 0.5)],
                ),
                v(
                    0.44,
                    0.003,
                    0.005,
                    0.046,
                    0.051,
                    &[(thigh, 0.1), (shin, 0.9)],
                ),
                v(0.38, -0.004, 0.006, 0.044, 0.049, &[(shin, 1.0)]),
            ],
            28,
            Vec3::X,
            move |u, t| 0.012 * smooth(0.55, 0.9, t) * ((t * 60.0) + (u * TAU).sin() * 2.0).sin(),
        );
        d.limb(
            BOOTS,
            &[
                v(0.412, -0.004, 0.006, 0.042, 0.047, &[(shin, 1.0)]),
                v(0.416, -0.004, 0.006, 0.058, 0.063, &[(shin, 1.0)]),
                v(0.395, -0.005, 0.006, 0.0585, 0.0635, &[(shin, 1.0)]),
                v(0.355, -0.006, 0.006, 0.054, 0.0600, &[(shin, 1.0)]),
                v(0.28, -0.009, 0.007, 0.050, 0.057, &[(shin, 1.0)]),
                v(0.20, -0.011, 0.008, 0.043, 0.048, &[(shin, 1.0)]),
                v(
                    0.13,
                    -0.012,
                    0.008,
                    0.038,
                    0.043,
                    &[(shin, 0.9), (foot, 0.1)],
                ),
                v(
                    0.085,
                    -0.010,
                    0.009,
                    0.038,
                    0.047,
                    &[(shin, 0.4), (foot, 0.6)],
                ),
                v(0.05, -0.006, 0.010, 0.038, 0.050, &[(foot, 1.0)]),
            ],
            32,
            Vec3::X,
            |u, t| {
                0.030
                    * (-((t - 0.78) / 0.10).powi(2)).exp()
                    * (t * 95.0 + (u * TAU).cos() * 1.6).sin()
            },
        );
        // The foot from heel to toe, and a sole below it.
        let q = |z: f32, y: f32, x: f32, h: f32, w: &[(u16, f32)]| {
            ring_at(vec3(s * (0.087 + 0.02 * z.max(0.0)), y, z), x, h, w)
        };
        d.limb(
            BOOTS,
            &[
                q(-0.066, 0.046, 0.006, 0.010, &[(foot, 1.0)]),
                q(-0.058, 0.048, 0.026, 0.034, &[(foot, 1.0)]),
                q(-0.030, 0.054, 0.035, 0.044, &[(foot, 1.0)]),
                q(0.020, 0.054, 0.036, 0.043, &[(foot, 1.0)]),
                q(0.065, 0.043, 0.039, 0.030, &[(foot, 0.7), (toes, 0.3)]),
                q(0.105, 0.036, 0.040, 0.0235, &[(toes, 1.0)]),
                q(0.140, 0.033, 0.034, 0.019, &[(toes, 1.0)]),
                q(0.160, 0.030, 0.018, 0.012, &[(toes, 1.0)]),
                q(0.166, 0.028, 0.004, 0.004, &[(toes, 1.0)]),
            ],
            24,
            Vec3::X,
            |_, _| 0.0,
        );
        d.net(
            LEGS,
            32,
            6,
            true,
            |i, j| {
                let c = (i as f32 / 32.0 * TAU).sin_cos();
                let z = 0.050 + c.1 * 0.122;
                let wide = curve(
                    &[
                        (-0.072, 0.024),
                        (-0.03, 0.036),
                        (0.02, 0.034),
                        (0.09, 0.044),
                        (0.15, 0.036),
                        (0.172, 0.02),
                    ],
                    z,
                );
                let (k, y) = [
                    (0.0, 0.020),
                    (0.94, 0.020),
                    (1.0, 0.018),
                    (1.0, 0.006),
                    (0.96, 0.0),
                    (0.5, 0.0),
                    (0.0, 0.0),
                ][j];
                let heel = if z < -0.004 {
                    0.0
                } else if z < 0.03 {
                    0.010 * smooth(-0.004, 0.006, z)
                } else {
                    0.010 * smooth(0.07, 0.03, z)
                };
                let y = if j >= 3 { y + heel } else { y + 0.002 };
                Knot {
                    at: vec3(
                        s * (0.087 + 0.02 * z.max(0.0)) + c.0 * wide * k,
                        y,
                        0.050 + c.1 * 0.122 * k,
                    ),
                    uv: vec2(0.5, 0.98),
                    who: if z > 0.07 {
                        vec![(toes, 1.0)]
                    } else {
                        vec![(foot, 1.0)]
                    },
                }
            },
            |n, _| n,
        );
        // A cuff that is folded over at the top, lower at the sides, with a trimmed edge.
        let cuff = |a: f32, t: f32, more: f32| {
            let y = 0.424
                - (0.052 + 0.020 * a.cos().max(0.0).powi(4) + 0.012 * (-a.cos()).max(0.0)) * t;
            let r = 0.0600 + 0.0125 * (t * 2.6).min(1.0) + 0.0040 * t + more;
            vec3(s * 0.083 + a.sin() * r, y, -0.0045 + a.cos() * (r + 0.0050))
        };
        // Plates leave no room for it.
        let cuffed = look.armour == 0;
        for inside in [false, true].into_iter().filter(|_| cuffed) {
            d.net(
                BOOTS,
                36,
                5,
                true,
                |i, j| {
                    let u = i as f32 / 36.0;
                    let a = PI + if inside { 1.0 - u } else { u } * TAU;
                    Knot {
                        at: cuff(a, j as f32 / 5.0, if inside { -0.0040 } else { 0.0 }),
                        uv: vec2(u, 0.02 + 0.10 * j as f32 / 5.0),
                        who: vec![(shin, 1.0)],
                    }
                },
                |n, _| n,
            );
        }
        if cuffed {
            let rim: Vec<Vec3> = (0..=36)
                .map(|i| cuff(i as f32 / 36.0 * TAU, 1.0, -0.001))
                .collect();
            d.cord(GOLD, &rim, 0.0018, move |_| vec![(shin, 1.0)]);
        }
        // A cap of metal over the toes, and a seam down the outside of the leg.
        let from = d.pieces[STEEL].uv.len();
        if look.armour > 0 {
            d.limb(
                STEEL,
                &[
                    q(0.098, 0.040, 0.0415, 0.0240, &[(toes, 1.0)]),
                    q(0.100, 0.040, 0.0440, 0.0265, &[(toes, 1.0)]),
                    q(0.125, 0.0375, 0.0410, 0.0240, &[(toes, 1.0)]),
                    q(0.146, 0.034, 0.0335, 0.0195, &[(toes, 1.0)]),
                    q(0.164, 0.030, 0.0190, 0.0125, &[(toes, 1.0)]),
                    q(0.171, 0.028, 0.0040, 0.0040, &[(toes, 1.0)]),
                ],
                24,
                Vec3::X,
                |_, _| 0.0,
            );
        }
        d.move_picture(STEEL, from, plain);
        let seam: Vec<Vec3> = (0..=12)
            .map(|i| {
                let y = 0.88 - 0.42 * i as f32 / 12.0;
                vec3(
                    s * (0.077
                        + curve(
                            &[
                                (0.46, 0.0525),
                                (0.60, 0.0570),
                                (0.72, 0.0625),
                                (0.83, 0.0665),
                                (0.90, 0.0570),
                            ],
                            y,
                        )),
                    y,
                    0.004,
                )
            })
            .collect();
        d.cord(LEGS, &seam, 0.0022, move |p| {
            let k = smooth(0.53, 0.46, p.y);
            let h = smooth(0.83, 0.92, p.y) * 0.5;
            vec![(thigh, (1.0 - k) * (1.0 - h)), (shin, k), (hips, h)]
        });
        // Without plates the boots are laced in front.
        if look.armour == 0 {
            for i in 0..6 {
                let y = 0.335 - 0.028 * i as f32;
                let front = |y: f32| {
                    -0.0085
                        + curve(
                            &[(0.13, 0.045), (0.20, 0.050), (0.28, 0.0590), (0.36, 0.0620)],
                            y,
                        )
                };
                for k in [1.0f32, -1.0] {
                    d.cord(
                        LINING,
                        &[
                            vec3(s * 0.084 - k * 0.014, y, front(y) - 0.0010),
                            vec3(s * 0.084, y - 0.012, front(y - 0.012) + 0.0022),
                            vec3(s * 0.084 + k * 0.014, y - 0.024, front(y - 0.024) - 0.0010),
                        ],
                        0.0016,
                        move |_| vec![(shin, 1.0)],
                    );
                    d.bead(
                        GOLD,
                        vec3(s * 0.084 + k * 0.0150, y, front(y) - 0.0012),
                        vec3(0.0030, 0.0030, 0.0018),
                        Quat::IDENTITY,
                        shin,
                    );
                }
            }
        }
        // Straps with buckles.
        for (y, z, x, dz) in [
            (0.335, -0.0065, 0.0535, 0.0595),
            (0.165, -0.0115, 0.0405, 0.0455),
        ] {
            let x0 = 0.084;
            d.limb(
                LINING,
                &[
                    (0.009, 0.96),
                    (0.0088, 1.045),
                    (0.0, 1.05),
                    (-0.0088, 1.045),
                    (-0.009, 0.96),
                ]
                .map(|(dy, k)| ring_at(vec3(s * x0, y + dy, z), x * k, dz * k, &[(shin, 1.0)])),
                28,
                Vec3::X,
                |_, _| 0.0,
            );
            d.cord(
                GOLD,
                &square(
                    vec3(s * (x0 + 0.012), y, z + dz * 1.05 + 0.0005),
                    0.0085,
                    0.0095,
                ),
                0.0016,
                move |_| vec![(shin, 1.0)],
            );
        }
    }
    scarf(d, look, [chest, neck, head]);
    if look.crown == 3 {
        part(
            d,
            parts::THORNED_CROWN,
            SKULL + vec3(0.0, 0.020, 0.0),
            Quat::IDENTITY,
            false,
            &[(head, 1.0)],
        );
    } else if look.crown == 4 {
        part(
            d,
            parts::RAVEN_MASK,
            SKULL,
            Quat::IDENTITY,
            false,
            &[(head, 1.0)],
        );
    } else if look.crown > 0 {
        crown(d, look, head);
    } else if look.pin {
        pin(d, head);
    }
    if !look.cowl {
        collar(d, [chest, neck]);
    }
    for s in [SKIN, LEGS, LINING] {
        mend(&mut d.pieces[s]);
    }
}

/// The shape of the chest and waist by height: half width, half depth and middle.
fn torso(y: f32) -> [f32; 3] {
    [
        curve(
            &[
                (0.930, 0.140),
                (0.980, 0.128),
                (1.030, 0.110),
                (1.080, 0.108),
                (1.130, 0.121),
                (1.185, 0.138),
                (1.235, 0.149),
                (1.278, 0.152),
                (1.313, 0.122),
                (1.335, 0.078),
                (1.352, 0.050),
            ],
            y,
        ),
        curve(
            &[
                (0.930, 0.118),
                (0.980, 0.106),
                (1.030, 0.088),
                (1.080, 0.084),
                (1.130, 0.094),
                (1.185, 0.107),
                (1.235, 0.099),
                (1.278, 0.083),
                (1.313, 0.068),
                (1.335, 0.056),
                (1.352, 0.047),
            ],
            y,
        ),
        curve(
            &[
                (1.130, 0.001),
                (1.185, 0.004),
                (1.235, 0.0),
                (1.278, -0.008),
                (1.313, -0.013),
                (1.352, -0.014),
            ],
            y,
        ),
    ]
}
fn on_torso(a: f32, y: f32, out: f32) -> Vec3 {
    let [x, z, m] = torso(y);
    vec3(a.sin() * (x + out), y, m + a.cos() * (z + out))
}

/// A band of leather with a thickness along a line: `line` gives its middle, the way out of the body and the way across.
fn strap(
    d: &mut Doll,
    wide: f32,
    rows: usize,
    line: &dyn Fn(f32) -> (Vec3, Vec3, Vec3),
    who: &dyn Fn(f32) -> Weights,
) {
    // Around it: outside, edge, inside, edge.
    let ring = [
        (-1.0, 0.0),
        (-0.92, 1.0),
        (0.0, 1.25),
        (0.92, 1.0),
        (1.0, 0.0),
    ];
    d.net(
        BOOTS,
        4,
        rows,
        false,
        |i, j| {
            let t = j as f32 / rows as f32;
            let (p, out, across) = line(t);
            let (x, h) = ring[i];
            Knot {
                at: p + across * x * wide * 0.5 + out * h * 0.0042,
                uv: vec2(0.10 + 0.8 * i as f32 / 4.0, t),
                who: who(t),
            }
        },
        |n, _| n,
    );
}

/// Things that stand off the cloth: a harness with buckles, rivets, raised seams, and plates on the collar.
fn fittings(d: &mut Doll, look: &Look, [chest, spine, neck]: [u16; 3]) {
    let who = move |y: f32| -> Weights {
        let k = smooth(1.20, 1.08, y);
        vec![(chest, 1.0 - k), (spine, k)]
    };
    let harness = look.top == 0 || look.top == 3;
    for s in [1.0f32, -1.0].into_iter().filter(|_| harness) {
        // From the shoulder over the jacket down into the corset.
        let line = move |t: f32| {
            let y = 1.326 - 0.246 * t;
            let a = s * (0.98 - 0.42 * smooth(0.0, 0.6, t));
            let out = 0.0195 - 0.012 * smooth(0.72, 1.0, t);
            let p = on_torso(a, y, out);
            let across = (on_torso(a + 0.05, y, out) - on_torso(a - 0.05, y, out)).normalize();
            let way = (on_torso(a, y - 0.01, out) - on_torso(a, y + 0.01, out)).normalize();
            (
                p,
                way.cross(across).normalize()
                    * if way.cross(across).dot(p - vec3(0.0, p.y, 0.0)) < 0.0 {
                        -1.0
                    } else {
                        1.0
                    },
                across,
            )
        };
        strap(d, 0.019, 18, &line, &|t| who(1.326 - 0.246 * t));
        let (p, out, across) = line(0.46);
        let up = out.cross(across).normalize();
        let frame: Vec<Vec3> = [
            (-1.0, 1.0),
            (1.0, 1.0),
            (1.0, -1.0),
            (-1.0, -1.0),
            (-1.0, 1.0),
        ]
        .map(|(x, y): (f32, f32)| p + out * 0.0055 + across * x * 0.0145 + up * y * 0.0120)
        .to_vec();
        d.cord(GOLD, &frame, 0.0022, move |p| who(p.y));
        d.cord(
            GOLD,
            &[p + out * 0.0070 - up * 0.011, p + out * 0.0080 + up * 0.012],
            0.0015,
            move |p| who(p.y),
        );
        for t in [0.18, 0.66, 0.78] {
            let (p, out, _) = line(t);
            d.bead(
                GOLD,
                p + out * 0.0050,
                Vec3::splat(0.0032),
                Quat::IDENTITY,
                chest,
            );
        }
    }
    // The corset has a rolled edge above and below.
    for (y, r) in [(1.128, 0.0034), (1.070, 0.0030)]
        .into_iter()
        .filter(|_| harness && look.waist == 0)
    {
        let ring: Vec<Vec3> = (0..=48)
            .map(|i| {
                on_torso(
                    i as f32 / 48.0 * TAU,
                    y + 0.004 * (i as f32 / 48.0 * TAU).cos(),
                    0.0075,
                )
            })
            .collect();
        d.cord(BOOTS, &ring, r, move |p| who(p.y));
    }
    // Two plates of metal on a high collar.
    if !look.cowl {
        for s in [1.0f32, -1.0] {
            let at = |u: f32, t: f32, more: f32| {
                let a = s * (0.52 + 0.95 * u);
                let r = curve(
                    &[(0.0, 0.0600), (0.25, 0.0490), (0.60, 0.0455), (1.0, 0.0530)],
                    t,
                ) + 0.0040
                    + more;
                vec3(a.sin() * r, 1.336 + 0.050 * t, -0.0145 + a.cos() * r)
            };
            let from = d.pieces[STEEL].uv.len();
            d.net(
                STEEL,
                12,
                6,
                false,
                |i, j| {
                    let (u, v) = (i as f32 / 12.0, j as f32 / 6.0);
                    let u = if s < 0.0 { 1.0 - u } else { u };
                    // Pointed towards the front.
                    let t = 0.50 + (0.5 - v) * 0.86 * smooth(-0.15, 0.45, u);
                    Knot {
                        at: at(u, t, 0.0012 * (v * PI).sin()),
                        uv: vec2(u, v),
                        who: vec![(neck, 0.7), (chest, 0.3)],
                    }
                },
                |n, _| n,
            );
            d.move_picture(STEEL, from, plain);
            let rim: Vec<Vec3> = (0..=24)
                .map(|i| {
                    let k = i as f32 / 12.0;
                    let (u, v) = if k <= 1.0 {
                        (1.0 - k, 0.0)
                    } else {
                        (k - 1.0, 1.0)
                    };
                    at(u, 0.50 + (0.5 - v) * 0.86 * smooth(-0.15, 0.45, u), 0.0006)
                })
                .collect();
            d.cord(GOLD, &rim, 0.0014, move |_| vec![(neck, 0.7), (chest, 0.3)]);
        }
    }
}

/// A strip of cloth that hangs from `parent` and swings: its middle line, half its width, the cloth on both sides, and where it faces.
fn ribbon(
    d: &mut Doll,
    name: &str,
    parent: u16,
    line: &dyn Fn(f32) -> Vec3,
    wide: &dyn Fn(f32) -> f32,
    cloth: [usize; 2],
    face: Vec3,
    pointed: f32,
) {
    let points: Vec<Vec3> = [0.06, 0.36, 0.68, 1.0].map(line).to_vec();
    let bones = d.chain(
        &format!("{name}_"),
        parent,
        &points,
        [30.0, 4.5, 1.2, 1.0, 0.014],
    );
    for behind in [false, true] {
        d.net(
            cloth[behind as usize],
            8,
            24,
            false,
            |i, j| {
                let (u, t) = (i as f32 / 4.0 - 1.0, j as f32 / 24.0);
                let u = if behind { -u } else { u };
                let way = (line((t + 0.02).min(1.0)) - line((t - 0.02).max(0.0))).normalize();
                let side = way.cross(-face).normalize();
                let out = way.cross(side);
                // The end comes to a point, or is cut straight.
                let t2 = t * (1.0 - pointed * 0.16 * u.abs());
                let fold = 0.006 * (u * 5.0 + t * 2.0).sin() * smooth(0.05, 0.6, t);
                let at = line(t2)
                    + side * u * wide(t)
                    + out * (fold + 0.010 * (1.0 - u * u) - if behind { 0.0022 } else { 0.0 });
                let x = ((t - 0.06) / 0.31).clamp(0.0, 2.999);
                let (n, f) = (x as usize, smooth(0.0, 1.0, x.fract()));
                let own = smooth(0.0, 0.10, t);
                Knot {
                    at,
                    uv: vec2(0.5 + u * 0.12, 0.04 + t * 0.50),
                    who: vec![
                        (parent, 1.0 - own),
                        (bones[n], own * (1.0 - f)),
                        (bones[(n + 1).min(2)], own * f),
                    ],
                }
            },
            |n, _| n,
        );
    }
}

/// Two panels that cross in front, each with a broad band along its edge.
fn wrap(d: &mut Doll, [chest, spine]: [u16; 2]) {
    let who = move |y: f32| -> Weights {
        let k = smooth(1.22, 1.10, y) * 0.7;
        vec![(chest, 1.0 - k), (spine, k)]
    };
    let y = |t: f32| 1.345 - 0.250 * t;
    // Where a panel begins in front: beside the neck above, on the other side below.
    let edge = |t: f32| 0.62 - 1.35 * t.powf(1.15);
    for (s, lift) in [(-1.0f32, 0.009), (1.0, 0.0145)] {
        let fold = |v: f32, t: f32| {
            0.0042 * ((v * 9.0 - t * 7.0) * 2.0).sin() * smooth(0.1, 0.6, t) * smooth(0.0, 0.12, v)
                + 0.0025 * (v * 31.0 + t * 9.0).sin() * smooth(0.3, 0.9, t)
        };
        let at = |v: f32, t: f32, more: f32| {
            let a = edge(t) + (PI + 0.05 - edge(t)) * v;
            on_torso(s * a, y(t), lift + fold(v, t) + more)
        };
        for back in [false, true] {
            d.net(
                if back { LINING } else { COAT },
                36,
                13,
                false,
                |i, j| {
                    let (v, t) = (i as f32 / 36.0, j as f32 / 13.0);
                    let v = if back != (s < 0.0) { 1.0 - v } else { v };
                    Knot {
                        at: at(v, t, if back { -0.0040 } else { 0.0 }),
                        uv: if back {
                            vec2(v, t * 0.4)
                        } else {
                            vec2(v, 0.474 + 0.020 * t)
                        },
                        who: who(y(t)),
                    }
                },
                |n, _| n,
            );
        }
        // The band: thicker than the cloth, in the second colour of the scarf.
        let band = |v: f32, t: f32, more: f32| {
            let a = edge(t) - 0.02 + 0.24 * v;
            on_torso(s * a, y(t), lift + 0.0045 + 0.0020 * (v * PI).sin() + more)
        };
        d.net(
            SCARF,
            5,
            18,
            false,
            |i, j| {
                let (v, t) = (i as f32 / 5.0, j as f32 / 18.0);
                let v = if s < 0.0 { 1.0 - v } else { v };
                Knot {
                    at: band(v, t, 0.0),
                    uv: vec2(0.12 + v * 0.05, 0.08 + t * 0.30),
                    who: who(y(t)),
                }
            },
            |n, _| n,
        );
        for v in [0.0, 1.0] {
            let line: Vec<Vec3> = (0..=18)
                .map(|i| band(v, i as f32 / 18.0, -0.0005))
                .collect();
            d.cord(GOLD, &line, 0.0016, move |p| who(p.y));
        }
    }
}

/// A wide sash in folds that run around the waist, with a knot and two ends.
fn sash(d: &mut Doll, [spine, hips]: [u16; 2]) {
    d.net(
        SCARF,
        56,
        12,
        true,
        |i, j| {
            let (a, t) = (PI + i as f32 / 56.0 * TAU, j as f32 / 12.0);
            let y = 1.152 - 0.122 * t + 0.006 * (a * 1.0 + 0.6).sin();
            let fold = 0.0046 * (t * 21.0 + (a * 2.0).sin() * 1.1).sin();
            let round = 0.0165 * (t * PI).sin().max(0.0).powf(0.35);
            Knot {
                at: on_torso(
                    a,
                    y,
                    0.006 + round + fold * smooth(0.0, 0.1, t) * smooth(1.0, 0.9, t),
                ),
                uv: vec2(i as f32 / 56.0 * 2.0, 0.05 + t * 0.25),
                who: vec![(spine, 1.0 - 0.6 * t), (hips, 0.6 * t)],
            }
        },
        |n, _| n,
    );
    let cord: Vec<Vec3> = (0..=48)
        .map(|i| {
            let a = i as f32 / 48.0 * TAU;
            on_torso(a, 1.092 + 0.005 * a.sin(), 0.0250)
        })
        .collect();
    d.cord(GOLD, &cord, 0.0034, move |_| {
        vec![(spine, 0.7), (hips, 0.3)]
    });
    let knot = on_torso(0.42, 1.090, 0.026);
    for (dx, dy, x, y) in [
        (0.0, 0.0, 0.015, 0.018),
        (-0.020, 0.006, 0.020, 0.012),
        (0.020, 0.004, 0.020, 0.012),
    ] {
        d.bead(
            SCARF,
            knot + vec3(dx, dy, -dx * 0.4),
            vec3(x, y, 0.012),
            Quat::from_rotation_z(dx * 14.0),
            spine,
        );
    }
    for (k, x, long) in [(0, 0.012, 0.46), (1, -0.018, 0.36)] {
        let line =
            move |t: f32| knot + vec3(x + x * 1.6 * t, -long * t, 0.006 + 0.075 * t.powf(0.7));
        ribbon(
            d,
            &format!("Sash{k}"),
            hips,
            &line,
            &|t| 0.013 + 0.016 * smooth(0.0, 0.5, t),
            [SCARF, LINING],
            vec3(0.38, 0.0, 0.92),
            1.0,
        );
    }
}

/// A breastplate with a ridge, cut out at the neck and arms, and two plates that slide over each other below it.
fn breastplate(d: &mut Doll, [chest, spine]: [u16; 2]) {
    let side = |a: f32| (a + PI).rem_euclid(TAU) - PI;
    let top = |a: f32| {
        let a = side(a);
        1.326 - 0.034 * a.cos().max(0.0) - 0.088 * (-((a.abs() - 1.57) / 0.42).powi(2)).exp()
    };
    let low = |a: f32| {
        let a = side(a);
        1.122 - 0.030 * (1.0 - a.abs() / 0.60).max(0.0)
    };
    let shell = |a: f32, t: f32, more: f32| {
        let y = top(a) + (low(a) - top(a)) * t;
        let b = side(a);
        let front = b.cos().max(0.0);
        // Full at the chest, close at the waist, with a sharp ridge down the middle.
        let out = 0.0135
            + 0.012 * front * (-((y - 1.215) / 0.050).powi(2)).exp()
            + 0.0075 * (1.0 - b.abs() / 0.16).max(0.0) * smooth(0.0, 0.25, t)
            + 0.004 * smooth(0.90, 1.0, t);
        on_torso(a, y, out + more)
    };
    let who = move |y: f32| -> Weights {
        let k = smooth(1.17, 1.09, y) * 0.6;
        vec![(chest, 1.0 - k), (spine, k)]
    };
    for back in [false, true] {
        d.net(
            STEEL,
            80,
            14,
            true,
            |i, j| {
                let (u, t) = (i as f32 / 80.0, j as f32 / 14.0);
                let a = PI + if back { 1.0 - u } else { u } * TAU;
                let p = shell(a, t, if back { -0.0045 } else { 0.0 });
                Knot {
                    at: p,
                    uv: vec2(u * 2.0, t * 0.499),
                    who: who(p.y),
                }
            },
            |n, _| n,
        );
    }
    for (t, r) in [(0.0, 0.0034), (1.0, 0.0030)] {
        let rim: Vec<Vec3> = (0..=80)
            .map(|i| shell(i as f32 / 80.0 * TAU, t, -0.0010))
            .collect();
        d.cord(GOLD, &rim, r, move |p| who(p.y));
    }
    // Raised lines that follow the form of the chest, and a stone at their meeting point.
    for s in [1.0f32, -1.0] {
        for (from, to, sag) in [(1.06, 0.05, 0.60), (0.95, 0.05, 0.86)] {
            let line: Vec<Vec3> = (0..=16)
                .map(|i| {
                    let k = i as f32 / 16.0;
                    shell(
                        s * (from + (to - from) * k),
                        0.30 + (sag - 0.30) * k.powf(1.6),
                        0.0006,
                    )
                })
                .collect();
            d.cord(GOLD, &line, 0.0016, move |p| who(p.y));
        }
    }
    let at = shell(0.0, 0.46, 0.001);
    d.bead(
        STEEL,
        at,
        vec3(0.0150, 0.0230, 0.0070),
        Quat::IDENTITY,
        chest,
    );
    d.bead(
        GOLD,
        at + Vec3::Z * 0.0020,
        vec3(0.0115, 0.0185, 0.0065),
        Quat::IDENTITY,
        chest,
    );
    d.bead(
        GEM,
        at + Vec3::Z * 0.0045,
        vec3(0.0080, 0.0145, 0.0062),
        Quat::IDENTITY,
        chest,
    );
    for (k, y0) in [(0, 1.118), (1, 1.086)] {
        let ring = |a: f32, t: f32| {
            on_torso(
                a,
                y0 - 0.042 * t - 0.018 * (1.0 - side(a).abs() / 0.6).max(0.0),
                0.0085 - k as f32 * 0.0015 + 0.0050 * t,
            )
        };
        d.net(
            STEEL,
            56,
            4,
            true,
            |i, j| {
                let (u, t) = (i as f32 / 56.0, j as f32 / 4.0);
                Knot {
                    at: ring(PI + u * TAU, t),
                    uv: vec2(u * 2.0, 0.1 + t * 0.39),
                    who: vec![(spine, 1.0)],
                }
            },
            |n, _| n,
        );
        let rim: Vec<Vec3> = (0..=56).map(|i| ring(i as f32 / 56.0 * TAU, 1.0)).collect();
        d.cord(GOLD, &rim, 0.0018, move |_| vec![(spine, 1.0)]);
    }
}

/// A short jacket that is open in front, over the shirt: cloth with two sides, a piped edge, folded lapels and buttons below it.
fn jacket(d: &mut Doll, look: &Look, [chest, spine, hips]: [u16; 3]) {
    // Around the body: half width, half depth and middle by height, a little further out than the shirt.
    let body = torso;
    let at = |a: f32, y: f32, out: f32| on_torso(a, y, out);
    // The front edges run apart downwards, and the hem is higher in front.
    let gap = |t: f32| 0.34 + 0.16 * t + 0.30 * smooth(0.65, 1.0, t);
    let low = curve(&[(0.0, 1.170), (0.4, 1.128), (1.0, 0.955)], look.reach);
    let hem = |a: f32| low + 0.022 * a.cos();
    // A long one goes over the belt and widens over the hips.
    let over = |y: f32| 0.0125 + 0.012 * smooth(1.12, 1.07, y) + 0.016 * smooth(1.06, 0.95, y);
    let place = |u: f32, t: f32| {
        let a = gap(t) + (TAU - 2.0 * gap(t)) * u;
        (a, 1.342 + (hem(a) - 1.342) * t)
    };
    let fold = |u: f32, t: f32| {
        let pulls = (u * 34.0 + 2.2 * (t * 3.0 + u * 11.0).sin()).sin();
        0.0050 * pulls * smooth(0.25, 0.95, t)
            + 0.0030 * (u * 71.0 + t * 6.0).sin() * smooth(0.5, 1.0, t)
            + 0.007 * smooth(0.55, 1.0, t)
    };
    let who = move |y: f32| -> Weights {
        let k = smooth(1.20, 1.10, y) * 0.5;
        let h = smooth(1.09, 1.00, y);
        vec![
            (chest, (1.0 - k) * (1.0 - h)),
            (spine, k * (1.0 - h)),
            (hips, h),
        ]
    };
    for back in [false, true] {
        d.net(
            if back { LINING } else { COAT },
            72,
            12,
            false,
            |i, j| {
                let (u, t) = (i as f32 / 72.0, j as f32 / 12.0);
                let u = if back { 1.0 - u } else { u };
                let (a, y) = place(u, t);
                Knot {
                    at: at(a, y, over(y) + fold(u, t) - if back { 0.0065 } else { 0.0 }),
                    uv: if back {
                        vec2(u * 3.0, t * 0.6)
                    } else {
                        vec2(u * 2.0, 0.474 + 0.020 * t)
                    },
                    who: who(y),
                }
            },
            |n, _| n,
        );
    }
    // One piped edge: down the front, around the hem and up again.
    let mut edge: Vec<Vec3> = vec![];
    let mut add = |u: f32, t: f32| {
        let (a, y) = place(u, t);
        edge.push(at(a, y, over(y) - 0.0020 + fold(u, t)));
    };
    for i in 0..14 {
        add(0.0, i as f32 / 14.0);
    }
    for i in 0..=72 {
        add(i as f32 / 72.0, 1.0);
    }
    for i in (0..14).rev() {
        add(1.0, i as f32 / 14.0);
    }
    d.cord(GOLD, &edge, 0.0030, move |p| who(p.y));
    // Lapels: folded back from the edge, wide at the chest and pointed below, with a thickness of their own.
    for s in [1.0f32, -1.0] {
        let flap = |v: f32, t: f32, lift: f32| {
            let t0 = 0.05 + 0.62 * t;
            let wide = 0.34 * smooth(0.0, 0.42, t) * smooth(1.0, 0.50, t) + 0.05 * (1.0 - t);
            let a = gap(t0) - 0.02 + wide * v;
            let y = 1.342 + (hem(a) - 1.342) * t0 + 0.020 * v * smooth(0.25, 0.5, t);
            at(s * a, y, 0.0175 + 0.0060 * (v * PI).sin() + lift)
        };
        for back in [false, true] {
            d.net(
                if back { COAT } else { SCARF },
                8,
                14,
                false,
                |i, j| {
                    let (v, t) = (i as f32 / 8.0, j as f32 / 14.0);
                    let v = if back != (s < 0.0) { 1.0 - v } else { v };
                    let p = flap(v, t, if back { -0.0030 } else { 0.0 });
                    Knot {
                        at: p,
                        uv: if back {
                            vec2(v, 0.48)
                        } else {
                            vec2(0.10 + v * 0.10, 0.10 + t * 0.25)
                        },
                        who: who(p.y),
                    }
                },
                |n, _| n,
            );
        }
        let rim: Vec<Vec3> = (0..=20)
            .map(|i| flap(1.0, i as f32 / 20.0, -0.0010))
            .collect();
        d.cord(GOLD, &rim, 0.0013, move |p| who(p.y));
    }
    // Buttons of the shirt.
    for y in [1.262, 1.232, 1.158, 1.128] {
        let [_, z, m] = body(y);
        d.bead(
            GOLD,
            vec3(0.0, y, m + z + 0.0015),
            vec3(0.0042, 0.0042, 0.0022),
            Quat::IDENTITY,
            chest,
        );
    }
}

/// How far a torn edge reaches, from 0 at its deepest tear to 1 at the ends of its longest rags. `x` counts rags.
fn torn(x: f32, seed: i32) -> f32 {
    let (i, f) = (x.floor() as i32, x.fract());
    let r = |k: i32| luck(i * 53 + k * 1009 + seed * 7001);
    let top = 0.25 + 0.5 * r(1);
    let rag = if f < top {
        f / top
    } else {
        (1.0 - f) / (1.0 - top)
    };
    let small = ((x * 6.3 + seed as f32).sin() * 0.5 + (x * 17.0).sin() * 0.3) * 0.07;
    (rag.powf(0.8) * (0.45 + 0.55 * r(2)) + small).clamp(0.0, 1.0)
}
/// Tears in old cloth that is made of `nu` by `nv` cells: long, pointed openings between two columns.
struct Tears {
    nu: usize,
    /// The column of cells that opens, its first and last row, and half its width across the cloth.
    all: Vec<(usize, usize, usize, f32)>,
}
impl Tears {
    fn new(nu: usize, nv: usize, count: usize, seed: i32) -> Self {
        let all = (0..count)
            .map(|k| {
                let r = |n: i32| luck(k as i32 * 31 + n * 977 + seed * 4409);
                let from = (nv as f32 * (0.36 + 0.30 * r(2))) as usize;
                let rows = 3 + (nv as f32 * 0.22 * r(3)) as usize;
                // Spread over the cloth, so that no two of them meet.
                (
                    ((k as f32 + 0.25 + 0.5 * r(1)) / count as f32 * nu as f32) as usize,
                    from,
                    (from + rows).min(nv - 1),
                    0.008 + 0.012 * r(4),
                )
            })
            .collect();
        Self { nu, all }
    }
    /// Is this cell gone?
    fn open(&self, i: usize, j: usize) -> bool {
        self.all
            .iter()
            .any(|(c, a, b, _)| i == *c && (*a..*b).contains(&j))
    }
    /// Where a corner lies across the cloth, from 0 to 1. Those beside a tear give way to both sides.
    fn across(&self, i: usize, j: usize) -> f32 {
        let step = 1.0 / self.nu as f32;
        let mut u = i as f32 * step;
        for (c, a, b, wide) in &self.all {
            if !(*a..=*b).contains(&j) {
                continue;
            }
            let half = wide * ((j - a) as f32 / (b - a) as f32 * PI).sin();
            let (side, far) = if i <= *c {
                (-1.0, c - i)
            } else {
                (1.0, i - c - 1)
            };
            if far < 8 {
                u += side * (half - step * 0.5) * 0.62f32.powi(far as i32);
            }
        }
        u.clamp(0.0, 1.0)
    }
}

/// What hangs from the belt: the torn overskirt, short in front on her left and long on her right and behind, a long coat, or a robe.
fn skirt(d: &mut Doll, hips: u16, look: &Look) {
    // How far it is open in front. A robe laps over there.
    let open = [0.24, 0.30, -0.10][look.cut as usize];
    let chains = 9;
    let wide = [vec2(1.0, 1.0), vec2(1.12, 1.08), vec2(1.42, 1.12)][look.cut as usize];
    // A robe widens early, so that the knees have room in it.
    let early = if look.cut == 2 { 0.50 } else { 0.85 };
    let size = |t: f32| {
        vec2(
            0.110 + 0.165 * wide.x * t.powf(early),
            0.088 + 0.170 * wide.y * t.powf(0.85),
        )
    };
    let low = |a: f32| match look.cut {
        0 => 0.56 - 0.13 * (0.5 - 0.5 * a.cos()) + 0.09 * a.sin(),
        1 => 0.30 - 0.07 * (0.5 - 0.5 * a.cos()),
        _ => 0.115 - 0.015 * (0.5 - 0.5 * a.cos()),
    };
    let long_one = look.cut > 0;
    let thighs = [d.find("LeftUpperLeg"), d.find("RightUpperLeg")];
    let line = |a: f32, t: f32| {
        let s = size(t);
        vec3(
            a.sin() * s.x,
            1.050 + (low(a) - 1.050) * t,
            a.cos() * s.y - 0.02 * t,
        )
    };
    let turn = |k: usize| open + 0.12 + (TAU - 2.0 * open - 0.24) * k as f32 / (chains - 1) as f32;
    let all: Vec<Vec<u16>> = (0..chains)
        .map(|k| {
            let points: Vec<Vec3> = [0.10, 0.40, 0.70, 1.0].map(|t| line(turn(k), t)).to_vec();
            d.chain(
                &format!("Coat{k}_"),
                hips,
                &points,
                if look.cut == 2 {
                    [20.0, 5.0, 1.2, 1.0, 0.050]
                } else {
                    [50.0, 5.0, 1.5, 1.2, 0.018]
                },
            )
        })
        .collect();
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
                let (j, g) = (
                    (x as usize).min(2),
                    smooth(0.0, 1.0, x - (x as usize).min(2) as f32),
                );
                w.push((chain[j], share * (1.0 - g)));
                w.push((chain[(j + 1).min(2)], share * g));
            }
        }
        let sum: f32 = w.iter().map(|w| w.1).sum();
        w.push((hips, (1.0 - sum).max(0.0)));
        if look.cut == 2 {
            // A closed robe goes along with the thighs at its sides, so that no knee comes through.
            let k = 0.75
                * a.sin().abs().sqrt()
                * smooth(0.08, 0.30, t)
                * (1.0 - 0.45 * smooth(0.55, 1.0, t));
            w.iter_mut().for_each(|w| w.1 *= 1.0 - k);
            w.push((thighs[(a.sin() < 0.0) as usize], k));
        }
        w
    };
    let (nu, nv) = (128, 15);
    // Two layers: a pale one over a longer dark one.
    for (surface, inside, seed, long, from) in [
        (COAT, 0.0, 3, 1.0, 0.0),
        (SCARF, 0.007, 8, if long_one { 1.0 } else { 1.10 }, 0.0),
    ] {
        let tears = Tears::new(
            nu,
            nv,
            if look.torn < 0.45 {
                0
            } else {
                (look.torn * 7.0) as usize
            },
            seed,
        );
        for back in [false, true] {
            let place = |i: usize, j: usize| {
                let u = tears.across(if back { nu - i } else { i }, j);
                let reach = long
                    * (1.0
                        - if long_one { 0.34 } else { 0.60 }
                            * look.torn
                            * (1.0 - torn(u * 21.0, seed)));
                (u, from + (reach - from) * j as f32 / nv as f32)
            };
            let which = |i: usize, j: usize| {
                (!tears.open(if back { nu - 1 - i } else { i }, j)).then_some(if back {
                    LINING
                } else {
                    surface
                })
            };
            d.net_of(
                which,
                nu,
                nv,
                false,
                |i, j| {
                    let (u, t) = place(i, j);
                    let gap = open * (1.0 - 0.35 * (1.0 - t));
                    let a = gap + (TAU - 2.0 * gap) * u;
                    // The side that lies on top where a robe laps over.
                    let lap = if look.cut == 2 {
                        0.008 * smooth(0.06, 0.0, u)
                    } else {
                        0.0
                    };
                    let fold = skirt_fold(u, t.min(1.0))
                        * if look.cut == 2 { 0.046 } else { 0.036 }
                        * smooth(-0.12, 0.75, t);
                    let at = line(a, t)
                        + vec3(a.sin(), 0.12, a.cos())
                            * (fold + lap - inside - if back { 0.0030 } else { 0.0 });
                    Knot {
                        at,
                        uv: if surface == COAT && !back {
                            vec2(u, 0.501 + 0.498 * t.min(1.0))
                        } else {
                            vec2(u * 3.0, t * 0.7)
                        },
                        who: who(a, t.min(1.0)),
                    }
                },
                |n, _| n,
            );
        }
    }
}

/// Folds of the skirt, from -1 to 1. The paint follows them too.
fn skirt_fold(u: f32, t: f32) -> f32 {
    // Uneven widths, but never back again, or a fold would turn into a loop.
    let x = u * 11.0 + 0.36 * (u * 19.0).sin() + 0.14 * (t * 3.0 + u * 9.0).sin();
    let v = (x * TAU).sin();
    // Round ridges and narrow, deep valleys, and small gathers right below the belt.
    (v - 0.35 * v * v + 0.10) * (0.75 + 0.25 * (u * 40.0).sin())
        + 0.22 * (x * TAU * 3.0).sin() * smooth(0.45, 0.05, t)
}

fn make_hand(d: &mut Doll, s: f32, [lower, hand, fingers, grip]: [u16; 4], glove: bool) {
    // Down the arm, towards the back of the hand, and towards the thumb.
    let down = vec3(s * ARM.x, ARM.y, 0.0);
    let back = vec3(s * -ARM.y, ARM.x, 0.0);
    let thumb = Vec3::Z;
    let wrist = arm(s, 0.462);
    let p = |along: f32, out: f32, front: f32| wrist + down * along + back * out + thumb * front;
    let ring = |c: Vec3, thick: f32, wide: f32, w: &[(u16, f32)]| Ring {
        at: c,
        size: vec2(thick, wide),
        who: w.to_vec(),
    };
    d.limb(
        SKIN,
        &[
            ring(p(-0.03, 0.0, 0.0), 0.018, 0.022, &[(lower, 1.0)]),
            ring(
                p(0.005, 0.0, 0.0),
                0.0165,
                0.0215,
                &[(lower, 0.4), (hand, 0.6)],
            ),
            ring(p(0.030, 0.001, 0.001), 0.0150, 0.0265, &[(hand, 1.0)]),
            ring(p(0.058, 0.001, 0.001), 0.0130, 0.0310, &[(hand, 1.0)]),
            ring(p(0.078, 0.0, 0.0), 0.0108, 0.0318, &[(hand, 1.0)]),
            ring(p(0.088, -0.001, 0.0), 0.0070, 0.0285, &[(hand, 1.0)]),
            ring(p(0.092, -0.002, 0.0), 0.001, 0.012, &[(hand, 1.0)]),
        ],
        20,
        back,
        |_, _| 0.0,
    );
    for (k, long) in [0.071, 0.079, 0.074, 0.058].into_iter().enumerate() {
        let z = 0.0245 - k as f32 * 0.0163;
        // The little finger curls most, the pointing finger hardly at all, and they stand a little apart.
        let curl = 0.14 + k as f32 * 0.15;
        let apart = [0.17, 0.03, -0.09, -0.22][k];
        let mut at = p(0.080 - (k as f32 - 1.0).abs() * 0.004, 0.0, z);
        let mut a = 0.10f32;
        let mut rings = vec![ring(at, 0.0082, 0.0080, &[(hand, 1.0)])];
        d.bead(
            SKIN,
            at + down * 0.006 + back * 0.0048,
            vec3(0.0066, 0.0085, 0.0050),
            Quat::from_rotation_z(s * 0.61),
            hand,
        );
        for (i, (part, r)) in [
            (0.24, 0.0076),
            (0.20, 0.0068),
            (0.10, 0.0074),
            (0.20, 0.0061),
            (0.14, 0.0057),
            (0.08, 0.0040),
            (0.035, 0.0010),
        ]
        .into_iter()
        .enumerate()
        {
            a += curl * [0.6, 0.3, 0.9, 0.2, 0.7, 0.1, 0.1][i];
            at += (down * a.cos() - back * a.sin() + thumb * apart * a.cos()) * long * part * 1.0;
            let who: &[(u16, f32)] = match i {
                0 => &[(hand, 0.5), (fingers, 0.5)],
                1 => &[(fingers, 1.0)],
                2 => &[(fingers, 0.5), (grip, 0.5)],
                _ => &[(grip, 1.0)],
            };
            rings.push(ring(at, r, r * 0.96, who));
        }
        d.limb(SKIN, &rings, 10, back, |_, _| 0.0);
        // A nail on the back of the last joint.
        let way = (down * a.cos() - back * a.sin()).normalize();
        let up = (back * a.cos() + down * a.sin()).normalize();
        let turn = Quat::from_mat3(&Mat3::from_cols(way.cross(up).normalize(), way, up));
        d.bead(
            SKIN,
            at - way * long * 0.105 + up * 0.0047,
            vec3(0.0036, 0.0056, 0.0012),
            turn,
            grip,
        );
    }
    if glove {
        // Fingerless, of leather, with a rolled edge at the knuckles and a strap at the wrist.
        d.limb(
            BOOTS,
            &[
                ring(
                    p(-0.012, 0.0, 0.0),
                    0.0190,
                    0.0240,
                    &[(lower, 0.6), (hand, 0.4)],
                ),
                ring(
                    p(0.006, 0.0, 0.0),
                    0.0188,
                    0.0238,
                    &[(lower, 0.4), (hand, 0.6)],
                ),
                ring(p(0.030, 0.001, 0.001), 0.0176, 0.0290, &[(hand, 1.0)]),
                ring(p(0.058, 0.001, 0.001), 0.0156, 0.0334, &[(hand, 1.0)]),
                ring(p(0.074, 0.0, 0.0), 0.0138, 0.0344, &[(hand, 1.0)]),
                ring(p(0.077, 0.0, 0.0), 0.0142, 0.0348, &[(hand, 1.0)]),
                ring(p(0.079, 0.0, 0.0), 0.0104, 0.0316, &[(hand, 1.0)]),
            ],
            24,
            back,
            |u, t| 0.03 * ((u * TAU * 4.0).cos() * smooth(0.5, 0.95, t)),
        );
        let around = |along: f32, thick: f32, wide: f32| -> Vec<Vec3> {
            (0..=20)
                .map(|i| {
                    let (a, b) = (i as f32 / 20.0 * TAU).sin_cos();
                    p(along, a * thick, b * wide)
                })
                .collect()
        };
        d.cord(LINING, &around(0.075, 0.0150, 0.0356), 0.0016, move |_| {
            vec![(hand, 1.0)]
        });
        d.cord(LINING, &around(0.010, 0.0196, 0.0250), 0.0026, move |_| {
            vec![(lower, 0.3), (hand, 0.7)]
        });
        for z in [0.018, 0.002, -0.014] {
            d.bead(
                GOLD,
                p(0.064, 0.0156, z),
                Vec3::splat(0.0027),
                Quat::IDENTITY,
                hand,
            );
        }
    }
    let mut at = p(0.018, -0.004, 0.018);
    let mut rings = vec![ring(at, 0.0095, 0.0110, &[(hand, 1.0)])];
    for (step, r) in [
        (vec3(0.019, -0.007, 0.014), 0.0112),
        (vec3(0.018, -0.005, 0.012), 0.0084),
        (vec3(0.016, -0.003, 0.006), 0.0082),
        (vec3(0.013, -0.002, 0.001), 0.0068),
        (vec3(0.006, -0.001, 0.0), 0.0042),
        (vec3(0.0025, 0.0, 0.0), 0.0008),
    ] {
        at += down * step.x + back * step.y + thumb * step.z;
        rings.push(ring(at, r, r, &[(hand, 1.0)]));
    }
    d.limb(SKIN, &rings, 10, back, |_, _| 0.0);
}

/// Three feathers of gold that lie back over the hair from a stone above her left ear.
fn pin(d: &mut Doll, head: u16) {
    let at = scalp(66.0, 24.0, 0.022);
    let out = (at - SKULL).normalize();
    let back = (vec3(-0.25, 0.30, -1.0) - out * out.dot(vec3(-0.25, 0.30, -1.0))).normalize();
    for (k, long) in [(-1.0f32, 0.030), (0.0, 0.040), (1.0, 0.032)] {
        let way = Quat::from_axis_angle(out, k * 0.42) * back;
        let turn = Quat::from_mat3(&Mat3::from_cols(way.cross(out).normalize(), way, out));
        let middle = at + way * long + out * (0.002 - k.abs() * 0.0015);
        d.bead(GOLD, middle, vec3(0.0072, long, 0.0016), turn, head);
        d.cord(
            STEEL,
            &[
                at + out * 0.003,
                middle + out * 0.0022,
                middle + way * long * 0.9 + out * 0.0008,
            ],
            0.0008,
            move |_| vec![(head, 1.0)],
        );
    }
    let turn = Quat::from_rotation_arc(Vec3::Z, out);
    d.bead(STEEL, at, vec3(0.0115, 0.0115, 0.005), turn, head);
    d.bead(
        GEM,
        at + out * 0.004,
        vec3(0.0075, 0.0075, 0.005),
        turn,
        head,
    );
}

/// A band of dark metal around the brow with points and long, uneven thorns. As a mask it also covers her left eye with shards of light.
fn crown(d: &mut Doll, look: &Look, head: u16) {
    let mask = look.crown == 2;
    let whole = [(head, 1.0)];
    // Close to the skin in front, and over the hair at the sides.
    let on = |turn: f32, up: f32, more: f32| {
        scalp(
            turn,
            up,
            0.007 + 0.028 * smooth(24.0, 78.0, turn.abs()) + 0.013 * smooth(4.0, 28.0, up) + more,
        )
    };
    let tooth = |x: f32| 1.0 - (x.rem_euclid(1.0) * 2.0 - 1.0).abs();
    let over_eye = |t: f32| {
        if mask {
            smooth(3.0, 12.0, t) * smooth(66.0, 46.0, t)
        } else {
            0.0
        }
    };
    // The mask is one large shape: it frames her right eye from above, and reaches down between the eyes.
    let frame = |t: f32| {
        if mask {
            11.0 * smooth(70.0, 20.0, t.abs())
                + 17.0 * (1.0 - (t - 1.0).abs() / 13.0).max(0.0).powf(1.4)
        } else {
            0.0
        }
    };
    let low = |t: f32| {
        5.0 - frame(t)
            - 13.0 * (1.0 - t.abs() / 9.0).max(0.0)
            - 5.0 * smooth(40.0, 95.0, t.abs())
            - over_eye(t) * (26.0 + 20.0 * tooth(t / 27.0 + 0.28).powi(3))
    };
    let high = |t: f32| if mask { 17.0 * smooth(75.0, 10.0, t.abs()) } else { 0.0 } + 21.0 + 13.0 * (1.0 - t.abs() / 11.0).max(0.0) + 9.0 * tooth(t / 17.0 + 0.5).powi(3) + 5.0 * smooth(30.0, 80.0, t.abs());
    const WIDE: f32 = 104.0;
    let from = d.pieces[STEEL].uv.len();
    for back in [false, true] {
        d.net(
            STEEL,
            120,
            10,
            false,
            |i, j| {
                let u = i as f32 / 120.0;
                let t = (if back { 1.0 - u } else { u } * 2.0 - 1.0) * WIDE;
                let v = j as f32 / 10.0;
                // Narrow at both ends.
                let thin = smooth(1.0, 0.75, (t / WIDE).abs()).max(0.12);
                let (top, bottom) = (high(t), low(t));
                let up = (top + bottom) * 0.5 + (0.5 - v) * (top - bottom) * thin;
                let ridge = 0.0030 * (-((v - 0.42) / 0.10).powi(2)).exp();
                Knot {
                    at: on(t, up, if back { -0.0025 } else { ridge }),
                    uv: vec2(u * 2.0, v * 0.5),
                    who: whole.to_vec(),
                }
            },
            |n, _| n,
        );
    }
    for edge in [&low as &dyn Fn(f32) -> f32, &high]
        .into_iter()
        .take(if mask { 0 } else { 2 })
    {
        let line: Vec<Vec3> = (0..=90)
            .map(|i| {
                let t = (i as f32 / 45.0 - 1.0) * WIDE * 0.80;
                on(t, edge(t), 0.0)
            })
            .collect();
        d.cord(GOLD, &line, 0.0010, move |_| whole.to_vec());
    }
    // The thorns: long ones that rise from the temples and lean back, with small ones along them.
    for (s, k) in [(1.0f32, 1.0), (-1.0, 0.82)] {
        for (turn, up, long, way, bend, wide) in [
            (
                62.0,
                22.0,
                0.250,
                vec3(0.56, 0.86, -0.10),
                vec3(-0.050, 0.030, -0.020),
                0.0165,
            ),
            (
                78.0,
                16.0,
                0.170,
                vec3(0.84, 0.52, -0.22),
                vec3(0.010, 0.055, -0.020),
                0.0125,
            ),
            (
                44.0,
                27.0,
                0.120,
                vec3(0.30, 0.95, 0.04),
                vec3(-0.016, 0.0, -0.012),
                0.0100,
            ),
            (
                90.0,
                6.0,
                0.095,
                vec3(0.94, 0.02, -0.36),
                vec3(0.0, 0.026, -0.016),
                0.0085,
            ),
        ]
        .into_iter()
        .take(if mask { 0 } else { 4 })
        {
            let mirror = vec3(s, 1.0, 1.0);
            let (way, bend) = (way.normalize() * mirror, bend * mirror);
            let foot = on(s * turn, up, -0.002) - way * 0.012;
            let at = |t: f32| foot + (way * long * t + bend * t * t) * k;
            let rings: Vec<Ring> = [
                (0.0, 0.8),
                (0.12, 1.0),
                (0.35, 0.66),
                (0.65, 0.34),
                (0.88, 0.13),
                (1.0, 0.02),
            ]
            .map(|(t, w): (f32, f32)| ring_at(at(t), wide * w, wide * w * 0.34 + 0.0003, &whole))
            .into();
            let from = d.pieces[STEEL].uv.len();
            d.limb(STEEL, &rings, 8, Vec3::X, |_, _| 0.0);
            for (t, size, side) in [
                (0.26, 0.036, 1.0f32),
                (0.46, 0.028, -1.0),
                (0.62, 0.020, 1.0),
            ] {
                if long < 0.15 {
                    continue;
                }
                let across = way.cross(Vec3::Z).normalize() * side;
                let way = (way * 0.75 + across * 0.66).normalize();
                let rings: Vec<Ring> = [(-0.15, 1.0), (0.4, 0.55), (1.0, 0.03)]
                    .map(|(t2, w): (f32, f32)| {
                        ring_at(at(t) + way * size * k * t2, 0.0052 * w, 0.0024 * w, &whole)
                    })
                    .into();
                d.limb(STEEL, &rings, 6, Vec3::Z.cross(way), |_, _| 0.0);
            }
            d.move_picture(STEEL, from, plain);
        }
    }
    if mask {
        // Wings: thin, sharp blades in layers that sweep out and up from the brow, long ones behind and short ones in front.
        for (s, k) in [(1.0f32, 1.0f32), (-1.0, 0.88)] {
            for (turn, up, long, way, bend, wide, over) in [
                (
                    74.0,
                    12.0,
                    0.290,
                    vec3(0.62, 0.74, -0.24),
                    vec3(0.030, 0.100, -0.030),
                    0.040,
                    0.000,
                ),
                (
                    64.0,
                    20.0,
                    0.235,
                    vec3(0.46, 0.88, -0.10),
                    vec3(0.050, 0.055, -0.020),
                    0.036,
                    0.003,
                ),
                (
                    82.0,
                    2.0,
                    0.205,
                    vec3(0.86, 0.42, -0.28),
                    vec3(0.020, 0.090, -0.020),
                    0.034,
                    0.003,
                ),
                (
                    52.0,
                    27.0,
                    0.155,
                    vec3(0.30, 0.95, 0.02),
                    vec3(0.045, 0.020, -0.010),
                    0.030,
                    0.006,
                ),
                (
                    86.0,
                    -9.0,
                    0.140,
                    vec3(0.94, 0.08, -0.30),
                    vec3(0.010, 0.070, -0.016),
                    0.028,
                    0.006,
                ),
                (
                    70.0,
                    -20.0,
                    0.100,
                    vec3(0.62, -0.72, 0.08),
                    vec3(0.030, 0.012, -0.020),
                    0.022,
                    0.004,
                ),
                (
                    40.0,
                    30.0,
                    0.090,
                    vec3(0.16, 0.98, 0.10),
                    vec3(0.030, 0.0, 0.0),
                    0.024,
                    0.008,
                ),
            ] {
                let mirror = vec3(s, 1.0, 1.0);
                let (way, bend) = (way.normalize() * mirror, bend * mirror);
                let foot = on(s * turn, up, over - 0.001) - way * 0.030;
                let line = |t: f32| foot + (way * long * t + bend * t * t) * k;
                let out = (foot - SKULL).normalize();
                for back in [false, true] {
                    d.net(
                        STEEL,
                        6,
                        14,
                        false,
                        |i, j| {
                            let (u, t) = (i as f32 / 3.0 - 1.0, j as f32 / 14.0);
                            let u = if back { u } else { -u };
                            let along = (line(t + 0.02) - line(t - 0.02)).normalize();
                            let across = along.cross(out).normalize();
                            let face = across.cross(along).normalize();
                            // One edge is straight, the other a long curve with two notches like a torn feather.
                            let notch = 1.0
                                - 0.34
                                    * [0.46f32, 0.70]
                                        .iter()
                                        .map(|c| (1.0 - ((t - c) / 0.055).abs()).max(0.0))
                                        .fold(0.0, f32::max)
                                    * smooth(0.0, 1.0, u * s);
                            let w = wide
                                * k
                                * (0.55 + 0.45 * smooth(0.0, 0.22, t))
                                * (1.0 - t.powf(1.35)).max(0.0)
                                * notch;
                            let ridge = 0.0055 * (1.0 - u.abs()) * (1.0 - t) + 0.0006;
                            Knot {
                                at: line(t)
                                    + across * u * w
                                    + face * if back { -0.0008 } else { ridge },
                                uv: vec2(0.5 + u * 0.5, t),
                                who: whole.to_vec(),
                            }
                        },
                        |n, _| n,
                    );
                }
            }
        }
        d.move_picture(STEEL, from, plain);
    }
    // Shards of light, set like the feathers of a wing.
    let shard = |d: &mut Doll, a: Vec3, b: Vec3, wide: f32| {
        let (middle, way) = ((a + b) * 0.5, b - a);
        let out = (middle - SKULL).normalize();
        let y = way.normalize();
        let x = y.cross(out).normalize();
        // Pointed at both ends, widest above the middle.
        d.net(
            GEM,
            4,
            9,
            false,
            |i, j| {
                let (u, t) = (i as f32 / 2.0 - 1.0, j as f32 / 9.0);
                let w = wide * (t.powf(0.80) * PI).sin().max(0.0).powf(0.85);
                Knot {
                    at: b - way * t + x * u * w + out * 0.0016 * (1.0 - u * u) * (t * PI).sin(),
                    uv: vec2(u * 0.5 + 0.5, LEAF + 1.0 - t),
                    who: whole.to_vec(),
                }
            },
            |n, _| n,
        );
    };
    if mask {
        let place = |angle: f32, far: f32| {
            let a = angle.to_radians();
            on(16.0 + a.sin() * far * 1.15, -27.0 + a.cos() * far, 0.0035)
        };
        for (count, from, to, near, far, wide) in [
            (4, 4.0, 74.0, 6.0, 22.0, 0.0062),
            (6, -8.0, 72.0, 18.0, 41.0, 0.0078),
            (6, 0.0, 60.0, 36.0, 60.0, 0.0092),
        ] {
            for i in 0..count {
                let angle = from + (to - from) * i as f32 / (count - 1) as f32;
                // The upper row reaches onto the band at the temple.
                let far = far - 5.0 * ((i as f32 / (count - 1) as f32 - 0.55) * 2.0).powi(2);
                shard(d, place(angle, near), place(angle, far), wide);
            }
        }
    } else {
        for (turn, low, top, wide) in [
            (0.0, 3.0, 22.0, 0.0050),
            (9.0, 8.0, 20.0, 0.0030),
            (-9.0, 8.0, 20.0, 0.0030),
            (17.0, 9.0, 18.0, 0.0024),
            (-17.0, 9.0, 18.0, 0.0024),
        ] {
            shard(d, on(turn, low, 0.0035), on(turn * 1.25, top, 0.0035), wide);
        }
    }
}

/// A high collar with points, and a stone at the throat from which thorns spread.
fn collar(d: &mut Doll, [chest, neck]: [u16; 2]) {
    let shape = |a: f32, t: f32, more: f32| {
        let front = a.cos().max(0.0);
        let point = 0.013 * (1.0 - ((a / TAU * 14.0).rem_euclid(1.0) * 2.0 - 1.0).abs()).powi(2);
        let y = 1.336 + (1.386 + point - 0.010 * front.powi(3) - 1.336) * t;
        let r = curve(
            &[(0.0, 0.0600), (0.25, 0.0490), (0.60, 0.0455), (1.0, 0.0530)],
            t,
        ) + more;
        vec3(a.sin() * r, y, -0.0145 + a.cos() * (r + 0.001))
    };
    let from = d.pieces[COAT].uv.len();
    for back in [false, true] {
        d.net(
            COAT,
            84,
            8,
            true,
            |i, j| {
                let u = i as f32 / 84.0;
                let t = j as f32 / 8.0;
                let a = PI + if back { 1.0 - u } else { u } * TAU;
                Knot {
                    at: shape(a, 1.0 - t, if back { -0.0022 } else { 0.0 }),
                    uv: vec2(u, 0.02 + 0.12 * t),
                    who: vec![(neck, 1.0 - 0.6 * t), (chest, 0.6 * t)],
                }
            },
            |n, _| n,
        );
    }
    d.move_picture(COAT, from, |uv| vec2(uv.x, uv.y * 0.25));
    let who = move |_: Vec3| vec![(neck, 0.7), (chest, 0.3)];
    let edge: Vec<Vec3> = (0..=84)
        .map(|i| shape(i as f32 / 84.0 * TAU, 1.0, 0.0))
        .collect();
    d.cord(GOLD, &edge, 0.0011, who);
    for (a, t) in [(0.62, 0.95), (0.80, 0.55), (0.70, 0.14)] {
        for s in [-1.0, 1.0f32] {
            let line: Vec<Vec3> = (0..=8)
                .map(|i| {
                    let k = i as f32 / 8.0;
                    shape(s * a * (0.12 + 0.88 * k), 0.5 + (t - 0.5) * k, 0.0008)
                })
                .collect();
            d.cord(GOLD, &line, 0.0012, who);
        }
    }
    let at = shape(0.0, 0.48, 0.0);
    d.bead(
        STEEL,
        at,
        vec3(0.0135, 0.0205, 0.0060),
        Quat::IDENTITY,
        neck,
    );
    d.bead(
        GOLD,
        at + Vec3::Z * 0.0020,
        vec3(0.0108, 0.0172, 0.0055),
        Quat::IDENTITY,
        neck,
    );
    d.bead(
        GEM,
        at + Vec3::Z * 0.0040,
        vec3(0.0080, 0.0138, 0.0055),
        Quat::IDENTITY,
        neck,
    );
}

/// A cowl around the neck, and a torn half cape that hangs from her left shoulder.
fn scarf(d: &mut Doll, look: &Look, [chest, neck, head]: [u16; 3]) {
    for (k, y, wide, deep, fat, high) in [
        (0, 1.338, 0.100, 0.090, 0.024, 0.024),
        (1, 1.366, 0.079, 0.074, 0.020, 0.020),
    ]
    .into_iter()
    .filter(|_| look.cowl)
    {
        let n = 56;
        d.net(
            SCARF,
            16,
            n,
            true,
            |i, j| {
                let (a, q) = (i as f32 / 16.0 * TAU, j as f32 / n as f32 * TAU);
                let q2 = q + k as f32 * 2.0;
                let lump = 1.0
                    + 0.12 * (q2 * 5.0).sin()
                    + 0.08 * (q2 * 11.0 + a * 2.0).sin()
                    + 0.12 * (a * 3.0 + q2 * 4.0).sin();
                let c = vec3(
                    q.sin() * wide,
                    y - 0.022 * q.cos() + 0.006 * (q2 * 3.0).sin(),
                    q.cos() * deep - 0.006,
                );
                let out = vec3(q.sin(), 0.0, q.cos());
                let at = c - out * a.sin() * fat * lump + Vec3::Y * a.cos() * high * lump;
                Knot {
                    at,
                    uv: vec2(i as f32 / 16.0, j as f32 / n as f32 * 0.76),
                    who: if k == 0 {
                        vec![(chest, 0.8), (neck, 0.2)]
                    } else {
                        vec![(chest, 0.45), (neck, 0.45), (head, 0.10)]
                    },
                }
            },
            |n, _| n,
        );
    }
    if look.cape {
        cape(d, look, chest);
        streamers(d, look, chest);
    }
    if !look.cowl && !look.cape {
        return;
    }
    // The clasp that holds it.
    let at = vec3(0.078, 1.312, 0.092);
    let turn = Quat::from_rotation_y(0.5);
    part(d, parts::BROOCH, at, turn, false, &[(chest, 1.0)]);
}

/// From the front of her left shoulder around to the middle of her back.
/// Long torn strips that stream from her back in the wind. The more worn the clothes, the more there are.
fn streamers(d: &mut Doll, look: &Look, chest: u16) {
    let count = (look.torn * 5.5) as usize;
    let list = [
        (0.075, 1.27, 0.30, -0.30, 0.62, 0.046),
        (-0.075, 1.25, -0.27, -0.27, 0.70, 0.040),
        (0.025, 1.20, 0.13, -0.33, 0.86, 0.052),
        (0.105, 1.18, 0.36, -0.20, 0.80, 0.034),
        (-0.050, 1.16, -0.35, -0.22, 0.88, 0.036),
    ];
    for (k, &(x, y, out, back, long, wide)) in list.iter().take(count).enumerate() {
        let k = k as f32;
        let root = vec3(x, y, -0.105);
        // An S that swings out, sinks and lifts again at its end.
        let line = |t: f32| {
            root + vec3(
                out * smooth(0.0, 1.1, t) * 1.1,
                -long * (t - 0.22 * t * t * t),
                back * (t * 1.15).clamp(0.0, 1.0).powf(0.8),
            ) + vec3(0.030, 0.0, 0.018) * (t * 6.0 + k * 1.7).sin() * t
        };
        let points: Vec<Vec3> = [0.10, 0.30, 0.50, 0.75, 1.0].map(line).to_vec();
        let bones = d.chain(
            &format!("Rag{k}_"),
            chest,
            &points,
            [11.0, 3.0, 0.35, 2.2, 0.012],
        );
        for behind in [false, true] {
            let (nu, nv) = (4, 28);
            d.net(
                if behind { LINING } else { SCARF },
                nu,
                nv,
                false,
                |i, j| {
                    let (u, t) = (i as f32 / nu as f32 * 2.0 - 1.0, j as f32 / nv as f32);
                    // The outside looks back, away from her.
                    let u = if behind { u } else { -u };
                    let way = (line(t + 0.01) - line(t - 0.01)).normalize();
                    let twist = 0.5 * (t * 5.0 + k).sin() + 0.25 * k;
                    // Seen from behind u goes to her left.
                    let side =
                        Quat::from_axis_angle(way, twist) * way.cross(Vec3::NEG_Z).normalize();
                    let face = side.cross(way);
                    let w = wide
                        * (0.55 + 0.45 * smooth(0.0, 0.3, t))
                        * (1.0 - t.powf(2.2)).max(0.0)
                        * (1.0
                            - 0.30
                                * torn(t * 7.0 + u.signum() * 1.3 + 2.0 + k * 3.1, 33 + k as i32)
                                * u.abs());
                    let bend = face * (1.0 - u * u) * w * 0.35;
                    let x = ((t - 0.10) / 0.225).clamp(0.0, 3.0);
                    let (n, f) = (
                        (x as usize).min(2),
                        smooth(0.0, 1.0, x - (x as usize).min(2) as f32),
                    );
                    let own = smooth(0.0, 0.12, t);
                    let at = line(t) + side * u * w + bend
                        - if behind { face * 0.0016 } else { Vec3::ZERO };
                    Knot {
                        at,
                        uv: vec2(0.3 * k + u * wide * 2.2, t * 0.75),
                        who: vec![
                            (chest, 1.0 - own),
                            (bones[n], own * (1.0 - f)),
                            (bones[n + 1], own * f),
                        ],
                    }
                },
                |n, _| n,
            );
        }
    }
}

fn cape(d: &mut Doll, look: &Look, chest: u16) {
    let columns = 5;
    let line = |u: f32, t: f32| {
        // Around the shoulders at the top, wider and further behind her below.
        let a = 0.62 + 2.95 * u;
        let top = vec3(
            a.sin() * 0.150,
            1.338 - 0.030 * (a.sin()).max(0.0),
            a.cos() * 0.088 - 0.010,
        );
        let over = smooth(0.0, 0.16, t);
        let long = 0.44 + 0.62 * smooth(0.0, 0.75, u);
        let spread = vec3(
            a.sin() * (0.055 * over + 0.070 * t + 0.115 * t * t),
            -long * t,
            a.cos() * (0.040 * over + 0.05 * t)
                - (0.235 * t * t + 0.045 * smooth(0.25, 0.6, t)) * smooth(0.1, 0.8, u),
        );
        // It lies over the round of the shoulder before it falls.
        let round = (-((t - 0.09) / 0.09).powi(2)).exp() * a.sin().max(0.0).powi(2);
        // The lower part is caught by the wind: it swings to one side, and the ends curl up.
        let wind = smooth(0.42, 1.0, t);
        let curl = vec3(
            0.075 * (u * 8.0 + t * 3.0).sin() + 0.030,
            0.17 * wind * (0.6 + 0.4 * (u * 13.0).sin()),
            -0.050,
        ) * wind
            * smooth(0.05, 0.35, u);
        top + spread + curl + Vec3::X * 0.030 * over * (1.0 - u) + vec3(0.034, 0.056, 0.0) * round
    };
    let all: Vec<Vec<u16>> = (0..columns)
        .map(|k| {
            let u = 0.08 + 0.84 * k as f32 / (columns - 1) as f32;
            let points: Vec<Vec3> = [0.22, 0.42, 0.62, 0.82, 1.0].map(|t| line(u, t)).to_vec();
            d.chain(
                &format!("Cape{k}_"),
                chest,
                &points,
                [16.0, 3.6, 0.7, 1.4, 0.022],
            )
        })
        .collect();
    let who = |u: f32, t: f32| -> Weights {
        let k = ((u - 0.08) / 0.84 * (columns - 1) as f32).clamp(0.0, columns as f32 - 1.001);
        let (i, f) = (k as usize, k.fract());
        let x = ((t - 0.22) / 0.20 - 0.5).max(-0.5);
        let own = smooth(-0.5, 0.0, x);
        let j = (x.max(0.0) as usize).min(3);
        let g = smooth(0.0, 1.0, x.max(0.0) - j as f32);
        let mut w: Weights = vec![];
        for (chain, share) in [(&all[i], 1.0 - f), (&all[i + 1], f)] {
            w.push((chain[j], share * own * (1.0 - g)));
            w.push((chain[(j + 1).min(3)], share * own * g));
        }
        w.push((chest, 1.0 - own));
        w
    };
    let (nu, nv) = (100, 20);
    let tears = Tears::new(nu, nv, (look.torn * 9.0) as usize, 17);
    for back in [false, true] {
        let place = |i: usize, j: usize| {
            let u = tears.across(if back { nu - i } else { i }, j);
            // A few large rags, not many small ones.
            (
                u,
                (1.0 - 0.80 * look.torn * (1.0 - torn(u * 4.7 + 0.4, 21))) * j as f32 / nv as f32,
            )
        };
        d.net_of(
            |i, j| {
                (!tears.open(if back { nu - 1 - i } else { i }, j)).then_some(if back {
                    LINING
                } else {
                    SCARF
                })
            },
            nu,
            nv,
            false,
            |i, j| {
                let (u, t) = place(i, j);
                // Broad, deep folds that wander a little, with finer ones between them.
                let fold = ((u * 20.0 + 1.1 * (t * 4.0 + u * 3.0).sin()).sin()
                    * (0.020 + 0.034 * t)
                    + (u * 47.0 + 1.0).sin() * 0.005)
                    * smooth(0.04, 0.45, t);
                let a = 0.62 + 2.95 * u;
                let out = vec3(a.sin(), 0.1, a.cos());
                Knot {
                    at: line(u, t) + out * (fold + 0.008 - if back { 0.0035 } else { 0.0 }),
                    uv: vec2(u * 2.0, t * 0.75),
                    who: who(u, t),
                }
            },
            |n, _| n,
        );
    }
}

/// Added to the height in the picture of stones: this one is a leaf of light with a dark rim.
const LEAF: f32 = 10.0;

/// Hang a part from `parts.rs` on the figure, in its own colours.
/// `mirror` makes a right one from a left one.
fn part(d: &mut Doll, file: &[u8], at: Vec3, turn: Quat, mirror: bool, who: &[(u16, f32)]) {
    let side = vec3(if mirror { -1.0 } else { 1.0 }, 1.0, 1.0);
    let bodies = parts::read(file).unwrap_or_else(|e| unreachable!("{e}"));
    for b in bodies {
        let (surface, uv) = match b.material.as_str() {
            "trim" => (GOLD, vec2(0.5, 0.5)),
            "gem" => (GEM, vec2(0.5, 0.6)),
            "glow" => (GEM, vec2(0.5, LEAF + 0.5)),
            // Straps and bags, in the leather of the belt.
            "cloth" => (BOOTS, vec2(0.3, 0.3)),
            _ => (STEEL, plain(vec2(0.5, 0.5))),
        };
        let p = &mut d.pieces[surface];
        let first = p.pos.len() as u32;
        for (q, n) in b.pos.iter().zip(&b.normal) {
            p.pos.push(at + turn * (*q * side));
            p.normal.push(turn * (*n * side));
            // A little of the picture, so that metal isn't quite even.
            p.uv.push(
                uv + vec2(q.x, q.y)
                    * if surface == STEEL {
                        0.25
                    } else if surface == BOOTS {
                        1.2
                    } else {
                        0.0
                    },
            );
            p.shares.push(Share::new(who.to_vec()));
        }
        p.indices.extend(
            b.indices
                .chunks_exact(3)
                .flat_map(|t| {
                    if mirror {
                        [t[0], t[2], t[1]]
                    } else {
                        [t[0], t[1], t[2]]
                    }
                })
                .map(|i| first + i),
        );
    }
}

/// The part of the picture of steel that has no ornaments.
fn plain(uv: Vec2) -> Vec2 {
    vec2(uv.x * 0.18 + 0.02, 0.035 + uv.y * 0.10)
}

/// A stone in a steel setting, with three long thorns that sweep out, up and back from it.
fn spray(d: &mut Doll, at: Vec3, s: f32, who: &[(u16, f32)]) {
    let out = vec3(s * 0.72, 0.62, 0.10).normalize();
    for (k, long, way) in [
        (0, 0.205, vec3(s * 0.86, 0.36, -0.36)),
        (1, 0.135, vec3(s * 0.60, 0.74, -0.30)),
        (2, 0.105, vec3(s * 0.92, 0.02, -0.38)),
    ] {
        let way = way.normalize();
        let bend = Vec3::Y * if k == 2 { -0.020 } else { 0.030 };
        let rings: Vec<Ring> = [
            (0.0, 0.0150),
            (0.18, 0.0135),
            (0.42, 0.0092),
            (0.70, 0.0052),
            (1.0, 0.0006),
        ]
        .map(|(t, r): (f32, f32)| {
            let r = r * if k == 0 { 1.0 } else { 0.78 };
            ring_at(at + way * long * t + bend * t * t, r, r * 0.72, who)
        })
        .into();
        let from = d.pieces[STEEL].uv.len();
        d.limb(STEEL, &rings, 6, Vec3::Z, |_, _| 0.0);
        d.move_picture(STEEL, from, plain);
    }
    let turn = Quat::from_rotation_arc(Vec3::Z, out);
    let bone = who[0].0;
    d.bead(STEEL, at, vec3(0.030, 0.034, 0.016), turn, bone);
    d.bead(
        GOLD,
        at + out * 0.006,
        vec3(0.0175, 0.0225, 0.012),
        turn,
        bone,
    );
    d.bead(
        GEM,
        at + out * 0.010,
        vec3(0.0120, 0.0170, 0.012),
        turn,
        bone,
    );
}

/// Dark plates over her right arm, and on both shins.
fn armour(d: &mut Doll, look: &Look) {
    let set = &parts::SETS[look.plates as usize];
    // A cape covers the left shoulder, so there is no plate below it.
    for (s, side, plates) in [(-1.0, "Right", true), (1.0f32, "Left", !look.cape)]
        .into_iter()
        .take(look.armour as usize)
    {
        let [shoulder, upper, lower] =
            ["Shoulder", "UpperArm", "LowerArm"].map(|n| d.find(&format!("{side}{n}")));
        if plates {
            part(
                d,
                set.shoulder,
                arm(s, 0.0),
                Quat::IDENTITY,
                s < 0.0,
                &[(shoulder, 0.55), (upper, 0.45)],
            );
        }
        // The arm is spread a little at rest.
        part(
            d,
            set.forearm,
            arm(s, 0.25),
            Quat::from_rotation_z(s * 0.6109),
            s < 0.0,
            &[(lower, 1.0)],
        );
    }
    // Over the cape as well.
    if look.armour > 0 && look.cape && look.plates == 0 {
        let shoulder = d.find("LeftShoulder");
        let chest = d.find("Chest");
        spray(
            d,
            vec3(0.186, 1.352, -0.010),
            1.0,
            &[(chest, 0.7), (shoulder, 0.3)],
        );
    }
    // Shins and knees.
    for (s, side) in [(1.0, "Left"), (-1.0, "Right")]
        .into_iter()
        .filter(|_| look.armour > 0)
    {
        let (thigh, shin) = (
            d.find(&format!("{side}UpperLeg")),
            d.find(&format!("{side}LowerLeg")),
        );
        part(
            d,
            set.shin,
            vec3(s * 0.083, 0.485, 0.004),
            Quat::IDENTITY,
            s < 0.0,
            &[(shin, 1.0)],
        );
        // Bands around the thigh.
        for y in [0.70, 0.66] {
            d.limb(
                BOOTS,
                &[
                    (0.008, 0.96),
                    (0.0078, 1.05),
                    (-0.0078, 1.05),
                    (-0.008, 0.96),
                ]
                .map(|(dy, k)| {
                    ring_at(
                        vec3(s * 0.078, y + dy, 0.003),
                        (0.0600 - (0.72 - y) * 0.08) * k,
                        (0.0690 - (0.72 - y) * 0.1) * k,
                        &[(thigh, 1.0)],
                    )
                }),
                28,
                Vec3::X,
                |_, _| 0.0,
            );
        }
    }
    if look.top == 1 || look.top == 2 || look.waist != 0 {
        return;
    }
    // A corset with laces.
    let (chest, spine, hips) = (d.find("Chest"), d.find("Spine"), d.find("Hips"));
    let r = |y: f32, z: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(0.0, y, z), x, dz, w);
    d.limb(
        BOOTS,
        &[
            r(1.146, 0.001, 0.118, 0.092, &[(chest, 0.7), (spine, 0.3)]),
            r(1.144, 0.001, 0.129, 0.1015, &[(chest, 0.7), (spine, 0.3)]),
            r(1.115, 0.001, 0.1225, 0.0965, &[(chest, 0.4), (spine, 0.6)]),
            r(1.080, 0.0, 0.1130, 0.0890, &[(spine, 1.0)]),
            r(1.050, 0.0, 0.1130, 0.0895, &[(spine, 0.6), (hips, 0.4)]),
            r(1.045, 0.0, 0.100, 0.080, &[(spine, 0.5), (hips, 0.5)]),
        ],
        48,
        Vec3::X,
        |_, _| 0.0,
    );
    for i in 0..4 {
        let y = 1.132 - i as f32 * 0.018;
        let z = 0.1015 - i as f32 * 0.0034;
        for (a, b) in [(-1.0, 1.0), (1.0, -1.0f32)] {
            d.cord(
                GOLD,
                &[
                    vec3(a * 0.013, y, z),
                    vec3(0.0, y - 0.008, z + 0.002),
                    vec3(b * 0.013, y - 0.016, z - 0.002),
                ],
                0.0013,
                move |_| vec![(spine, 0.6), (chest, 0.4)],
            );
        }
        for a in [-1.0, 1.0] {
            d.bead(
                GOLD,
                vec3(a * 0.0145, y, z),
                vec3(0.0032, 0.0032, 0.002),
                Quat::IDENTITY,
                spine,
            );
        }
    }
}

/// Longer legs and a smaller head than she was drawn with: closer to the proportions of a heroic figure.
fn stretch(d: &mut Doll, look: &Look) {
    let [wide, chin, nose, _] = look.face.map(|v| v - 0.5);
    // Even a round chin comes to a point.
    let chin = chin + 0.12;
    let [long, jaw, _, _] = look.features.map(|v| v - 0.5);
    for i in [FACE, SKIN] {
        for p in d.pieces[i].pos.iter_mut().filter(|p| p.y > CHIN - 0.004) {
            let up = p.y - CHIN;
            // A strong jaw is broad below the ears and square towards the chin. Cheeks sink a little with age.
            p.x *= 1.0 + jaw * 0.11 * smooth(0.008, 0.040, up) * smooth(0.066, 0.034, up)
                - 0.05 * look.age * (-((up - 0.052) / 0.020).powi(2)).exp();
            // Drawn faces are short below the eyes, with a small nose and mouth that sit high. The cheeks beside them stay full.
            if up < EYES_AT {
                let q = ((EYES_AT - up) / EYES_AT).min(1.0);
                let (hill, middle) = ((q * PI).sin().powi(2), smooth(0.036, 0.014, p.x.abs()));
                p.y += (0.11 * q + 0.085 * hill * middle) * EYES_AT;
                p.x *= 1.0 + 0.05 * hill;
            }
            // A long face is longer below the eyes.
            if up < EYES_AT {
                p.y -= long * 0.26 * (EYES_AT - up);
            }
            // A pointed chin is slim and long, a round one full and short.
            p.x *=
                1.0 - chin * 0.32 * smooth(0.085, 0.030, up) * smooth(-0.004, 0.006, up).max(0.4);
            p.y -= chin * 0.010 * smooth(0.055, 0.0, up);
            if i == FACE {
                p.z += nose
                    * 0.011
                    * (-(p.x / 0.0075).powi(2) - ((up - 0.0700) / 0.0135).powi(2)).exp();
            }
        }
    }
    const LEGS: f32 = 1.165;
    // Drawn figures are slim beside their heads.
    let build = look.build - 0.5 - 0.22;
    let head_size = 1.02 + (look.head - 0.5) * 0.30;
    // The chin sits close above the collar.
    let drop = 0.016 + 0.018 * look.head;
    let grown = (0.93 - 0.10) * (LEGS - 1.0);
    let tall = |y: f32| {
        if y < 0.10 {
            y
        } else if y < 0.93 {
            0.10 + (y - 0.10) * LEGS
        } else {
            y + grown
        }
    };
    // Hair goes from the size of the head to that of the body along its whole length. Any quicker and every lock gets a kink.
    let small = |mut p: Vec3, hair: bool| {
        // The eyes sit low in the head, near its middle.
        const BROW: f32 = CHIN + 0.118;
        if p.y > BROW {
            p.y = BROW + (p.y - BROW) * 0.93;
        }
        let k = 1.0
            + (head_size - 1.0)
                * if hair {
                    smooth(1.00, 1.50, p.y)
                } else {
                    smooth(1.36, 1.42, p.y)
                };
        let across = k * (1.0 + wide * 0.24 * smooth(1.39, 1.45, p.y));
        // Broad shoulders and a strong chest, or slim ones.
        let body = if hair {
            smooth(1.50, 1.00, p.y) * 0.5
        } else {
            smooth(1.42, 1.33, p.y)
        } * build;
        let across = across * (1.0 + body * (0.10 + 0.24 * smooth(0.98, 1.26, p.y)));
        let k = k * (1.0 + body * 0.22);
        vec3(
            p.x * across,
            if p.y > 1.40 {
                1.40 + (p.y - 1.40) * head_size
            } else {
                p.y
            } - drop
                * if hair {
                    smooth(1.00, 1.50, p.y)
                } else {
                    smooth(1.36, 1.44, p.y)
                },
            -0.01 + (p.z + 0.01) * k,
        )
    };
    let is_arm: Vec<bool> = d
        .bones
        .iter()
        .map(|b| {
            ["UpperArm", "LowerArm", "Hand", "Fingers", "Grip"]
                .iter()
                .any(|n| b.0.ends_with(n))
        })
        .collect();
    let new = |p: Vec3, arm: f32, hair: bool| {
        let q = small(p, hair);
        vec3(
            q.x * (1.0 - arm) + (p.x + p.x.signum() * 0.16 * 0.34 * build) * arm,
            tall(q.y) * (1.0 - arm) + (q.y + grown) * arm,
            q.z,
        )
    };
    for (i, piece) in d.pieces.iter_mut().enumerate() {
        for (p, s) in piece.pos.iter_mut().zip(&piece.shares) {
            let arm: f32 = s
                .joints
                .iter()
                .zip(&s.parts)
                .filter(|(b, _)| is_arm[**b as usize])
                .map(|(_, w)| *w as f32 / 255.0)
                .sum();
            *p = new(*p, arm.min(1.0), i == HAIR);
        }
    }
    for (b, arm) in d.bones.iter_mut().zip(&is_arm) {
        b.2 = new(b.2, *arm as u8 as f32, b.0.starts_with("Hair"));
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
        self.turn(
            &format!("{side}UpperArm"),
            Quat::from_rotation_x(-swing) * Quat::from_rotation_z(s * (out - 0.61)),
        );
        self.turn(
            &format!("{side}LowerArm"),
            Quat::from_rotation_x(-elbow) * Quat::from_rotation_y(-s * 0.15),
        );
        // The wrist hangs a little inwards and back.
        self.turn(
            &format!("{side}Hand"),
            Quat::from_rotation_z(s * -0.16) * Quat::from_rotation_x(0.14),
        );
        self.close(s, 0.0);
    }
    /// Close a hand: 0 hangs loosely, 1 is a fist, and below 0 it is spread flat.
    fn close(&mut self, s: f32, k: f32) {
        let side = if s > 0.0 { "Left" } else { "Right" };
        self.turn(
            &format!("{side}Fingers"),
            Quat::from_rotation_z(s * -(0.26 + 1.20 * k)),
        );
        self.turn(
            &format!("{side}Grip"),
            Quat::from_rotation_z(s * -(0.22 + 1.45 * k)),
        );
    }
    /// `thigh` forward, `knee` bent, `toes` up.
    fn leg(&mut self, s: f32, thigh: f32, knee: f32, toes: f32, out: f32) {
        let side = if s > 0.0 { "Left" } else { "Right" };
        self.turn(
            &format!("{side}UpperLeg"),
            Quat::from_rotation_x(-thigh) * Quat::from_rotation_z(s * out),
        );
        self.turn(&format!("{side}LowerLeg"), Quat::from_rotation_x(knee));
        self.turn(
            &format!("{side}Foot"),
            Quat::from_rotation_x(-toes) * Quat::from_rotation_y(s * 0.12),
        );
        // The front of the foot stays flat when the heel lifts.
        self.turn(
            &format!("{side}Toes"),
            Quat::from_rotation_x(toes.min(0.0) * 0.7),
        );
    }
    fn all(&self) -> Vec<Mat4> {
        let mut all: Vec<Mat4> = vec![];
        for (b, p) in self.doll.bones.iter().zip(&self.places) {
            let own = p.matrix();
            all.push(b.1.map_or(own, |i| all[i as usize] * own));
        }
        all
    }
    /// Put a hand somewhere, given beside the hips. The elbow goes towards `elbow`, the fingers towards `fingers`.
    fn put_hand(&mut self, s: f32, at: Vec3, elbow: Vec3, fingers: Vec3) {
        let side = if s > 0.0 { "Left" } else { "Right" };
        let [upper, lower, hand] = ["UpperArm", "LowerArm", "Hand"]
            .map(|n| self.doll.find(&format!("{side}{n}")) as usize);
        let all = self.all();
        let hips = self.doll.find("Hips") as usize;
        let to = all[hips].transform_point3(at - self.doll.bones[hips].2);
        let from = all[upper].w_axis.truncate();
        let bones = [upper, lower, hand].map(|i| self.doll.bones[i].2);
        let (a, b) = (bones[0].distance(bones[1]), bones[1].distance(bones[2]));
        let far = from
            .distance(to)
            .clamp((a - b).abs() + 0.01, (a + b) * 0.995);
        let way = (to - from).normalize();
        let x = (a * a - b * b + far * far) / (2.0 * far);
        let out = (elbow - way * elbow.dot(way)).normalize();
        let bend = from + way * x + out * (a * a - x * x).max(0.0).sqrt();
        let turn = |i: usize| all[i].to_scale_rotation_translation().1;
        let above = turn(self.doll.bones[upper].1.unwrap() as usize);
        let rest = (bones[1] - bones[0]).normalize();
        let towards = |now: Quat, rest: Vec3, wanted: Vec3| {
            Quat::from_rotation_arc((now * rest).normalize(), wanted.normalize()) * now
        };
        let one = towards(above, rest, bend - from);
        let two = towards(one, (bones[2] - bones[1]).normalize(), to - bend);
        let three = towards(two, rest, fingers);
        self.places[upper].turn = (above.inverse() * one).normalize().to_array();
        self.places[lower].turn = (one.inverse() * two).normalize().to_array();
        self.places[hand].turn = (two.inverse() * three).normalize().to_array();
        self.close(s, 0.0);
    }
    /// Move the whole figure so that the lowest foot is this far above the ground.
    fn stand(&mut self, lift: f32) {
        let all = self.all();
        let low = ["Left", "Right"]
            .iter()
            .flat_map(|s| {
                let at = |bone: &str, p: Vec3| {
                    all[self.doll.find(&format!("{s}{bone}")) as usize]
                        .transform_point3(p)
                        .y
                };
                [
                    at("Foot", vec3(0.0, -0.085, -0.055)),
                    at("Foot", vec3(0.0, -0.085, 0.09)).max(at("Toes", vec3(0.0, -0.025, 0.0))),
                    at("Toes", vec3(0.0, -0.025, 0.075)),
                ]
            })
            .fold(f32::MAX, f32::min);
        self.places[0].at.y += lift - low;
    }
}

fn animations(d: &Doll, look: &Look) -> Vec<Clip> {
    let stance = look.stance;
    // Hands behind the back would come through whatever hangs there.
    let covered = look.cape || look.style == 0 && look.length > 0.25 || look.style == 5;
    let clip = |name: &str, seconds: f32, f: &dyn Fn(&mut Pose, f32)| {
        let frames = (seconds * RATE).round() as usize;
        let places = (0..=frames)
            .flat_map(|i| {
                let places = d
                    .bones
                    .iter()
                    .map(|(_, parent, at)| {
                        Place::new(
                            *at - parent.map_or(Vec3::ZERO, |p| d.place(p)),
                            Quat::IDENTITY,
                            Vec3::ONE,
                        )
                    })
                    .collect();
                let mut p = Pose { doll: d, places };
                f(&mut p, i as f32 / frames as f32);
                p.places
            })
            .collect();
        Clip {
            name: name.into(),
            seconds,
            speed: 0.0,
            places,
        }
    };
    let bump = |x: f32, at: f32, wide: f32| {
        let d = (x - at + PI).rem_euclid(TAU) - PI;
        (-(d / wide).powi(2)).exp()
    };
    // Standing at ease, with the weight on one leg.
    let ease = move |p: &mut Pose, t: f32| {
        let (b, slow) = ((t * TAU * 2.0).sin(), (t * TAU).sin());
        // One hip high, the shoulders the other way, and the head level again.
        p.places[0].at.x += 0.034 + 0.004 * slow;
        p.tilt("Hips", -0.03, -0.10, 0.085);
        p.tilt("Spine", 0.03, 0.04, -0.075);
        p.tilt("Chest", -0.045 - 0.014 * b, 0.07, -0.075);
        // A glance to one side and back, once in a while.
        let look = bump(t * TAU, 1.7, 0.7) - 0.7 * bump(t * TAU, 4.5, 0.55);
        p.tilt("Neck", 0.04, 0.04 + 0.12 * look, 0.035);
        p.tilt("Head", 0.015 + 0.012 * b, 0.16 * look, 0.060 + 0.012 * slow);
        for s in [1.0, -1.0] {
            let name = if s > 0.0 {
                "LeftShoulder"
            } else {
                "RightShoulder"
            };
            p.tilt(name, 0.0, 0.0, s * (0.012 * b - 0.02));
            p.arm(
                s,
                -0.04 + 0.012 * b,
                0.21,
                if s > 0.0 { 0.44 } else { 0.34 },
            );
        }
        p.leg(1.0, -0.03, 0.02, 0.0, -0.115);
        p.leg(-1.0, 0.24, 0.30, 0.03, 0.185);
        p.turn(
            "RightUpperLeg",
            Quat::from_rotation_x(-0.24)
                * Quat::from_rotation_z(-0.185)
                * Quat::from_rotation_y(-0.35),
        );
        p.stand(0.0);
        // The plated hand rests on her hip.
        p.put_hand(
            -1.0,
            vec3(-0.172, 1.030, 0.040),
            vec3(-1.0, 0.1, -0.75),
            vec3(0.36, -0.42, 0.83),
        );
    };
    // The other ways to stand. All breathe, and shift a little so that nobody looks frozen.
    let own = move |p: &mut Pose, t: f32| {
        let (b, slow) = ((t * TAU * 2.0).sin(), (t * TAU).sin());
        // A look to one side and back, once in a while.
        let look = bump(t * TAU, 1.9, 0.75) - 0.8 * bump(t * TAU, 4.6, 0.6);
        match stance {
            1 => {
                p.tilt("Hips", -0.05, 0.10, 0.012 * slow);
                p.tilt("Spine", -0.02, -0.03, -0.010 * slow);
                p.tilt("Chest", -0.10 - 0.014 * b, -0.05, 0.0);
                p.tilt("Neck", 0.02, 0.10 * look, 0.0);
                p.tilt("Head", -0.03, 0.16 * look - 0.03, 0.0);
                for s in [1.0, -1.0] {
                    p.arm(s, -0.4, 0.3, 0.5);
                }
                p.leg(1.0, 0.03, 0.02, 0.0, 0.06);
                p.leg(-1.0, 0.10, 0.05, 0.0, 0.10);
                p.stand(0.0);
                if covered {
                    // One hand on the buckle, the other arm at rest.
                    p.arm(1.0, 0.02 + 0.010 * b, 0.24, 0.30);
                    p.put_hand(
                        -1.0,
                        vec3(-0.035, 1.075 + 0.003 * b, 0.150),
                        vec3(-1.0, -0.1, -0.25),
                        vec3(0.95, 0.05, 0.10),
                    );
                    p.close(-1.0, 0.25);
                } else {
                    p.put_hand(
                        1.0,
                        vec3(0.020, 1.000, -0.165),
                        vec3(1.0, 0.0, -0.9),
                        vec3(-0.85, -0.45, -0.1),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.030, 0.985, -0.180),
                        vec3(-1.0, 0.0, -0.9),
                        vec3(0.85, -0.45, -0.1),
                    );
                }
            }
            2 => {
                p.tilt("Hips", 0.10, -0.55, 0.0);
                p.tilt("Spine", 0.07, 0.10, 0.03);
                p.tilt("Chest", 0.06 + 0.014 * b, 0.12, 0.04);
                p.tilt("Neck", -0.06, 0.16 + 0.20 * look, 0.0);
                p.tilt("Head", -0.10, 0.16 + 0.26 * look, -0.05);
                p.leg(1.0, 0.52, 0.50, 0.02, 0.08);
                p.leg(-1.0, -0.12, 0.36, 0.20, 0.16);
                p.places[0].at.z -= 0.02;
                p.stand(0.0);
                p.put_hand(
                    1.0,
                    vec3(0.200, 1.020 + 0.004 * b, 0.200),
                    vec3(0.8, -0.5, -0.4),
                    vec3(0.10, -0.25, 0.95),
                );
                p.put_hand(
                    -1.0,
                    vec3(-0.245, 0.960 + 0.004 * b, 0.060),
                    vec3(-0.8, 0.0, -0.8),
                    vec3(0.10, -0.60, 0.80),
                );
            }
            3 => {
                p.places[0].at.x -= 0.022;
                p.tilt("Hips", 0.02, 0.08, -0.060);
                p.tilt("Spine", 0.14, -0.02, 0.045);
                p.tilt("Chest", 0.16 + 0.020 * b, -0.03, 0.055);
                p.tilt("Neck", 0.12, 0.05 * look, 0.02);
                p.tilt("Head", 0.16 + 0.014 * b, 0.06 * look + 0.06, 0.07);
                p.arm(1.0, 0.10, 0.20, 0.16);
                p.arm(-1.0, 0.14 + 0.01 * slow, 0.20, 0.14);
                p.leg(-1.0, -0.02, 0.06, 0.0, 0.085);
                p.leg(1.0, 0.16, 0.26, 0.04, 0.02);
                p.stand(0.0);
                // Holding the arm that hurts.
                p.put_hand(
                    1.0,
                    vec3(-0.150, 1.165, 0.095),
                    vec3(0.8, -1.0, 0.2),
                    vec3(-1.0, 0.15, -0.10),
                );
            }
            4 => {
                p.places[0].at.x += 0.020;
                p.tilt("Hips", -0.02, -0.16, 0.050);
                p.tilt("Spine", 0.0, 0.06, -0.045);
                p.tilt("Chest", -0.05 - 0.012 * b, 0.08, -0.030);
                p.tilt("Neck", 0.05, 0.05, -0.03);
                p.tilt(
                    "Head",
                    0.07 + 0.010 * b,
                    0.05 + 0.06 * look,
                    -0.10 - 0.01 * slow,
                );
                p.leg(1.0, -0.02, 0.02, 0.0, -0.075);
                p.leg(-1.0, 0.13, 0.20, 0.02, 0.0);
                p.stand(0.0);
                p.put_hand(
                    1.0,
                    vec3(0.018, 1.010 + 0.003 * b, 0.165),
                    vec3(1.0, -0.2, -0.45),
                    vec3(-0.34, -0.93, 0.12),
                );
                p.put_hand(
                    -1.0,
                    vec3(-0.022, 0.992 + 0.003 * b, 0.185),
                    vec3(-1.0, -0.2, -0.45),
                    vec3(0.30, -0.94, 0.14),
                );
            }
            5 => {
                p.tilt("Hips", -0.06, 0.12, 0.020 * slow);
                p.tilt("Spine", 0.0, -0.05, -0.02 * slow);
                p.tilt("Chest", -0.07 - 0.014 * b, -0.05, 0.02);
                p.tilt("Neck", 0.02, -0.02 + 0.08 * look, 0.03);
                p.tilt("Head", -0.05, 0.14 * look, 0.09);
                p.leg(1.0, 0.10, 0.06, 0.0, 0.20);
                p.leg(-1.0, 0.02, 0.05, 0.0, 0.21);
                p.stand(0.0);
                p.put_hand(
                    1.0,
                    vec3(0.132, 1.046, 0.066),
                    vec3(1.0, 0.1, -0.45),
                    vec3(-0.35, -0.90, 0.10),
                );
                p.put_hand(
                    -1.0,
                    vec3(-0.132, 1.046, 0.066),
                    vec3(-1.0, 0.1, -0.45),
                    vec3(0.35, -0.90, 0.10),
                );
            }
            _ => ease(p, t),
        }
    };
    // How that shows while walking: bent forward, head up, and arms away from the body.
    let [bent, chin, wide] = [
        [0.0, 0.0, 0.0],
        [-0.07, -0.03, 0.0],
        [0.09, -0.08, 0.10],
        [0.17, 0.10, -0.03],
        [-0.04, 0.02, -0.05],
        [-0.04, -0.04, 0.12],
    ][stance.min(5) as usize];
    let step = move |p: &mut Pose, t: f32, run: bool| {
        let a = t * TAU;
        let k = if run { 1.0 } else { 0.0 };
        let mix = |walk: f32, fast: f32| walk + (fast - walk) * k;
        p.places[0].at.x += mix(0.012, 0.006) * a.sin();
        p.tilt(
            "Hips",
            mix(0.03, 0.34),
            mix(-0.10, -0.16) * a.cos(),
            mix(0.035, 0.03) * a.sin(),
        );
        p.tilt(
            "Spine",
            mix(0.02, 0.10),
            mix(0.07, 0.14) * a.cos(),
            mix(-0.02, -0.02) * a.sin(),
        );
        p.tilt(
            "Chest",
            mix(0.01 + bent, 0.05),
            mix(0.11, 0.20) * a.cos(),
            mix(-0.015, -0.01) * a.sin(),
        );
        p.tilt("Neck", mix(-0.02, -0.20), mix(-0.04, -0.09) * a.cos(), 0.0);
        p.tilt(
            "Head",
            mix(-0.02 + chin, -0.20) + 0.012 * (2.0 * a).cos(),
            mix(-0.04, -0.09) * a.cos(),
            0.0,
        );
        for (s, a) in [(1.0, a), (-1.0, a + PI)] {
            let thigh = mix(0.06 + 0.42 * a.cos(), 0.40 + 0.86 * a.cos());
            let knee = mix(
                0.06 + 0.95 * bump(a, 1.36 * PI, 0.9) + 0.16 * bump(a, 0.22 * PI, 0.6),
                0.22 + 1.80 * bump(a, 1.42 * PI, 1.05) + 0.25 * bump(a, 0.3 * PI, 0.6),
            );
            let toes = mix(
                0.24 * bump(a, 0.0, 0.5) - 0.42 * bump(a, 1.05 * PI, 0.65),
                0.18 * bump(a, 0.0, 0.7) - 0.60 * bump(a, 1.05 * PI, 0.8),
            );
            p.leg(s, thigh, knee, toes, 0.02);
            let swing = -a.cos();
            p.arm(
                s,
                mix(0.05 + 0.40 * swing, -0.40 + 0.50 * swing),
                mix(0.25 + wide, 0.46),
                mix(0.30 + 0.16 * swing, 0.70 + 0.25 * swing),
            );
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
    // Movements for games: a few strong poses, and how to get from one to the next. They begin and end standing.
    // How: 0 evenly, 1 ever faster into the pose, 2 fast at first and then slowing down.
    type Key<'a> = (f32, u8, &'a dyn Fn(&mut Pose));
    let keys = |p: &mut Pose, t: f32, list: &[Key]| {
        let i = list
            .iter()
            .rposition(|k| k.0 <= t)
            .unwrap_or(0)
            .min(list.len() - 2);
        let (from, to) = (&list[i], &list[i + 1]);
        let x = ((t - from.0) / (to.0 - from.0)).clamp(0.0, 1.0);
        let x = match to.1 {
            1 => x * x * x,
            2 => 1.0 - (1.0 - x).powi(3),
            _ => x * x * (3.0 - 2.0 * x),
        };
        let mut a = Pose {
            doll: d,
            places: p.places.clone(),
        };
        let mut b = Pose {
            doll: d,
            places: p.places.clone(),
        };
        (from.2)(&mut a);
        (to.2)(&mut b);
        for (o, (a, b)) in p.places.iter_mut().zip(a.places.iter().zip(&b.places)) {
            o.at = a.at.lerp(b.at, x);
            o.turn = Quat::from_array(a.turn)
                .slerp(Quat::from_array(b.turn), x)
                .normalize()
                .to_array();
        }
    };
    let rest = |p: &mut Pose| own(p, 0.0);
    // Turned by `yaw`, bent forward by `bend`, with the head kept towards the front.
    let trunk = |p: &mut Pose, yaw: f32, bend: f32, side: f32| {
        p.tilt("Hips", bend * 0.35, yaw * 0.50, side * 0.4);
        p.tilt("Spine", bend * 0.35, yaw * 0.30, side * 0.3);
        p.tilt("Chest", bend * 0.30, yaw * 0.45, side * 0.3);
        p.tilt("Neck", -bend * 0.30, -yaw * 0.45, -side * 0.3);
        p.tilt("Head", -bend * 0.35, -yaw * 0.60, -side * 0.4);
    };
    // A quick blow with the right arm, out of the hip.
    let strike = |p: &mut Pose, t: f32| {
        keys(
            p,
            t,
            &[
                (0.0, 0, &rest),
                (0.24, 2, &|p| {
                    trunk(p, -0.95, 0.10, -0.06);
                    p.places[0].at.z -= 0.07;
                    p.leg(1.0, 0.42, 0.40, 0.0, 0.06);
                    p.leg(-1.0, 0.02, 0.62, 0.35, 0.16);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(0.10, 1.27, 0.36),
                        vec3(0.9, -0.8, 0.0),
                        vec3(-0.3, 0.5, 0.8),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.30, 1.22, -0.20),
                        vec3(-0.6, 0.2, -1.0),
                        vec3(0.2, 0.35, 0.9),
                    );
                    for s in [1.0, -1.0] {
                        p.close(s, 1.0);
                    }
                }),
                (0.40, 1, &|p| {
                    trunk(p, 0.85, 0.30, 0.08);
                    p.places[0].at.z += 0.16;
                    p.leg(1.0, 0.86, 0.80, 0.0, 0.05);
                    p.leg(-1.0, -0.52, 0.16, -0.38, 0.10);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(0.26, 1.08, -0.10),
                        vec3(0.7, 0.0, -1.0),
                        vec3(0.0, -0.3, 0.9),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.02, 1.30, 0.56),
                        vec3(-1.0, 0.1, 0.0),
                        vec3(0.25, 0.10, 1.0),
                    );
                    for s in [1.0, -1.0] {
                        p.close(s, 1.0);
                    }
                }),
                (0.58, 2, &|p| {
                    trunk(p, 1.15, 0.36, 0.12);
                    p.places[0].at.z += 0.17;
                    p.leg(1.0, 0.92, 0.88, 0.0, 0.05);
                    p.leg(-1.0, -0.50, 0.24, -0.42, 0.10);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(0.28, 1.05, -0.12),
                        vec3(0.7, 0.0, -1.0),
                        vec3(0.0, -0.5, 0.8),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(0.26, 1.10, 0.42),
                        vec3(-0.8, 0.4, 0.4),
                        vec3(0.8, -0.35, 0.4),
                    );
                    for s in [1.0, -1.0] {
                        p.close(s, 1.0);
                    }
                }),
                (1.0, 0, &rest),
            ],
        )
    };
    // Both hands high over the head, a moment of stillness, and then down with the whole weight.
    let smash = |p: &mut Pose, t: f32| {
        let high = |p: &mut Pose, more: f32| {
            trunk(p, -0.35, -0.48 - 0.10 * more, 0.0);
            p.places[0].at.z -= 0.05 + 0.02 * more;
            p.leg(1.0, 0.75 + 0.12 * more, 0.95, 0.15, 0.06);
            p.leg(-1.0, -0.10, 0.30, 0.22, 0.12);
            p.stand(0.0);
            p.put_hand(
                1.0,
                vec3(0.06, 1.74, -0.06 - 0.05 * more),
                vec3(1.0, 0.2, 0.6),
                vec3(-0.2, 0.7, -0.7),
            );
            p.put_hand(
                -1.0,
                vec3(-0.06, 1.76, -0.08 - 0.05 * more),
                vec3(-1.0, 0.2, 0.6),
                vec3(0.2, 0.7, -0.7),
            );
            for s in [1.0, -1.0] {
                p.close(s, 0.9);
            }
        };
        let down = |p: &mut Pose, more: f32| {
            trunk(p, 0.20, 1.35 + 0.12 * more, 0.0);
            p.places[0].at.z += 0.20;
            // The hips are bent forward too, so both legs reach that much further ahead.
            p.leg(1.0, 1.52 + 0.05 * more, 1.36 + 0.08 * more, 0.20, 0.12);
            p.leg(-1.0, 0.02, 0.62 + 0.06 * more, -0.10, 0.16);
            p.stand(0.0);
            p.put_hand(
                1.0,
                vec3(0.07, 0.98, 0.60),
                vec3(1.0, 0.3, 0.0),
                vec3(-0.1, -0.5, 0.85),
            );
            p.put_hand(
                -1.0,
                vec3(-0.05, 0.96, 0.60),
                vec3(-1.0, 0.3, 0.0),
                vec3(0.1, -0.5, 0.85),
            );
            for s in [1.0, -1.0] {
                p.close(s, 0.9);
            }
        };
        keys(
            p,
            t,
            &[
                (0.0, 0, &rest),
                (0.30, 2, &|p| high(p, 0.0)),
                (0.42, 0, &|p| high(p, 1.0)),
                (0.53, 1, &|p| down(p, 0.0)),
                (0.72, 2, &|p| down(p, 1.0)),
                (1.0, 0, &rest),
            ],
        );
    };
    // A leap back that lands low, with one hand by the ground.
    let dodge = |p: &mut Pose, t: f32| {
        keys(
            p,
            t,
            &[
                (0.0, 0, &rest),
                (0.14, 2, &|p| {
                    trunk(p, 0.0, 0.55, 0.0);
                    p.leg(1.0, 0.95, 1.35, 0.35, 0.08);
                    p.leg(-1.0, 0.85, 1.30, 0.35, 0.10);
                    p.stand(0.0);
                    p.arm(1.0, -0.6, 0.45, 0.5);
                    p.arm(-1.0, -0.6, 0.45, 0.5);
                }),
                (0.40, 2, &|p| {
                    trunk(p, 0.25, 0.10, 0.0);
                    p.places[0].at.z -= 0.16;
                    p.leg(1.0, 0.95, 0.60, -0.35, 0.10);
                    p.leg(-1.0, 0.45, 0.95, -0.45, 0.14);
                    p.stand(0.24);
                    p.arm(1.0, 0.95, 1.00, 0.5);
                    p.arm(-1.0, 0.30, 1.25, 0.6);
                }),
                (0.62, 1, &|p| {
                    trunk(p, 0.45, 0.85, -0.10);
                    p.places[0].at.z -= 0.14;
                    p.leg(1.0, 1.55, 1.75, 0.10, 0.26);
                    p.leg(-1.0, 0.05, 1.05, -0.35, 0.42);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(0.30, 0.80, 0.34),
                        vec3(1.0, 0.2, -0.3),
                        vec3(0.0, -0.9, 0.3),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.46, 1.16, -0.16),
                        vec3(-0.5, 0.4, -1.0),
                        vec3(-0.7, 0.1, -0.5),
                    );
                }),
                (0.74, 2, &|p| {
                    trunk(p, 0.45, 0.92, -0.10);
                    p.places[0].at.z -= 0.14;
                    p.leg(1.0, 1.60, 1.84, 0.10, 0.26);
                    p.leg(-1.0, 0.05, 1.12, -0.35, 0.42);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(0.30, 0.78, 0.34),
                        vec3(1.0, 0.2, -0.3),
                        vec3(0.0, -0.9, 0.3),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.46, 1.14, -0.18),
                        vec3(-0.5, 0.4, -1.0),
                        vec3(-0.7, 0.1, -0.5),
                    );
                }),
                (1.0, 0, &rest),
            ],
        )
    };
    // Struck in the chest: thrown back at once, and slowly up again.
    let reel = |p: &mut Pose, more: f32| {
        trunk(p, 0.55, -0.62 * more, 0.14);
        p.tilt("Head", -0.34 * more, 0.30, -0.16);
        p.places[0].at.z -= 0.12 * more;
        p.leg(1.0, 0.55 * more, 0.42, -0.10, 0.08);
        p.leg(-1.0, -0.42 * more, 0.50, 0.30, 0.16);
        p.stand(0.0);
        p.arm(1.0, 0.75 * more, 0.75, 0.65);
        p.arm(-1.0, 0.55 * more, 0.95, 0.75);
    };
    let hurt = |p: &mut Pose, t: f32| {
        keys(
            p,
            t,
            &[
                (0.0, 0, &rest),
                (0.16, 2, &|p| reel(p, 1.0)),
                (0.48, 0, &|p| {
                    trunk(p, 0.20, 0.62, 0.05);
                    p.leg(1.0, 0.45, 0.62, 0.05, 0.08);
                    p.leg(-1.0, -0.15, 0.50, 0.15, 0.14);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(0.02, 1.16, 0.18),
                        vec3(1.0, -0.5, 0.2),
                        vec3(-0.9, 0.2, -0.1),
                    );
                    p.arm(-1.0, 0.25, 0.35, 0.45);
                }),
                (1.0, 0, &rest),
            ],
        )
    };
    // Thrown back, onto the knees, and down on the front. A script holds the last pose.
    let defeat = |p: &mut Pose, t: f32| {
        let lie = |p: &mut Pose, up: f32| {
            p.tilt("Hips", 1.50, 0.16, 0.05);
            p.tilt("Spine", 0.02 - 0.25 * up, 0.03, 0.0);
            p.tilt("Chest", 0.0 - 0.20 * up, 0.0, 0.05);
            p.tilt("Neck", -0.10, 0.30, 0.0);
            p.tilt("Head", -0.12, 0.75, 0.0);
            p.leg(1.0, 0.02, 0.14 + 0.5 * up, -0.95, 0.10);
            p.leg(-1.0, 0.24, 0.46 + 0.5 * up, -0.95, 0.20);
            p.arm(1.0, 2.35, 0.75, 0.75);
            p.arm(-1.0, 0.30, 0.55, 0.20);
            p.places[0].at.y = 0.150 + 0.10 * up;
            p.places[0].at.z += 0.42;
        };
        keys(
            p,
            t,
            &[
                (0.0, 0, &rest),
                (0.13, 2, &|p| reel(p, 0.9)),
                (0.42, 1, &|p| {
                    trunk(p, 0.12, 0.50, 0.06);
                    p.tilt("Head", 0.35, 0.05, 0.05);
                    p.leg(1.0, 0.10, 1.62, -0.75, 0.10);
                    p.leg(-1.0, 0.02, 1.56, -0.75, 0.14);
                    p.stand(0.0);
                    p.arm(1.0, 0.10, 0.22, 0.15);
                    p.arm(-1.0, 0.12, 0.24, 0.18);
                }),
                (0.56, 0, &|p| {
                    trunk(p, 0.14, 0.75, 0.08);
                    p.tilt("Head", 0.45, 0.05, 0.08);
                    p.leg(1.0, 0.16, 1.66, -0.75, 0.10);
                    p.leg(-1.0, 0.08, 1.60, -0.75, 0.14);
                    p.stand(0.0);
                    p.arm(1.0, 0.22, 0.24, 0.20);
                    p.arm(-1.0, 0.20, 0.24, 0.20);
                }),
                (0.80, 1, &|p| lie(p, 0.0)),
                (0.86, 2, &|p| lie(p, 0.22)),
                (0.93, 1, &|p| lie(p, 0.0)),
                (1.0, 0, &|p| lie(p, 0.0)),
            ],
        );
    };
    // Something is gathered by the hip, lifted high, and sent forward with both hands.
    let cast = |p: &mut Pose, t: f32| {
        let send = |p: &mut Pose, more: f32| {
            trunk(p, 0.10, 0.34 + 0.05 * more, 0.0);
            p.places[0].at.z += 0.13;
            p.leg(1.0, 0.82 + 0.04 * more, 0.78 + 0.05 * more, 0.0, 0.06);
            p.leg(-1.0, -0.46, 0.16, -0.30, 0.12);
            p.stand(0.0);
            p.put_hand(
                1.0,
                vec3(0.10, 1.29, 0.56),
                vec3(1.0, -0.4, 0.0),
                vec3(-0.15, 0.85, 0.45),
            );
            p.put_hand(
                -1.0,
                vec3(-0.10, 1.29, 0.56),
                vec3(-1.0, -0.4, 0.0),
                vec3(0.15, 0.85, 0.45),
            );
            for s in [1.0, -1.0] {
                p.close(s, -0.20);
            }
        };
        keys(
            p,
            t,
            &[
                (0.0, 0, &rest),
                (0.26, 2, &|p| {
                    trunk(p, -0.70, 0.42, -0.06);
                    p.leg(1.0, 0.62, 0.80, 0.0, 0.08);
                    p.leg(-1.0, 0.20, 0.85, 0.30, 0.20);
                    p.stand(0.0);
                    p.put_hand(
                        1.0,
                        vec3(-0.06, 1.16, 0.26),
                        vec3(0.8, -0.5, 0.3),
                        vec3(-0.9, -0.1, 0.2),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.16, 0.98, 0.22),
                        vec3(-0.9, 0.2, -0.6),
                        vec3(0.8, 0.1, 0.5),
                    );
                }),
                (0.48, 0, &|p| {
                    trunk(p, 0.0, -0.42, 0.0);
                    p.leg(1.0, 0.06, 0.04, -0.35, 0.05);
                    p.leg(-1.0, -0.06, 0.06, -0.35, 0.07);
                    p.stand(0.03);
                    p.put_hand(
                        1.0,
                        vec3(0.34, 1.62, 0.06),
                        vec3(1.0, -0.2, -0.3),
                        vec3(0.35, 0.9, 0.1),
                    );
                    p.put_hand(
                        -1.0,
                        vec3(-0.34, 1.62, 0.06),
                        vec3(-1.0, -0.2, -0.3),
                        vec3(-0.35, 0.9, 0.1),
                    );
                    for s in [1.0, -1.0] {
                        p.close(s, -0.25);
                    }
                }),
                (0.60, 1, &|p| send(p, 0.0)),
                (0.80, 2, &|p| send(p, 1.0)),
                (1.0, 0, &rest),
            ],
        );
    };
    vec![
        clip("Strike", 0.72, &strike),
        clip("Smash", 1.35, &smash),
        clip("Dodge", 0.80, &dodge),
        clip("Hurt", 0.75, &hurt),
        clip("Defeat", 1.70, &defeat),
        clip("Cast", 1.40, &cast),
        clip("Idle", if stance == 0 { 6.0 } else { 8.0 }, &own),
        clip("Walk", 1.06, &|p, t| step(p, t, false)),
        clip("Run", 0.58, &|p, t| step(p, t, true)),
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
            p.turn(
                "RightUpperArm",
                Quat::from_rotation_x(-0.03 - 0.45 * up) * Quat::from_rotation_z(0.34 - 0.75 * up),
            );
            p.turn(
                "RightLowerArm",
                (Quat::from_rotation_x(-0.34)).slerp(Quat::from_rotation_z(-2.0 + 0.30 * wag), up),
            );
            p.turn("RightHand", Quat::from_rotation_z(0.08 - 0.25 * wag));
            p.turn("RightFingers", Quat::from_rotation_z(-0.35 * up));
            p.tilt("Head", 0.0, -0.06 * up, 0.10 * up);
        }),
        // Poses for scenes and scripts. They breathe, and go on for as long as they are wanted.
        clip("Ready", 3.0, &|p, t| {
            let b = (t * TAU).sin();
            // Low and side on, one foot far ahead, the open hand in front.
            p.tilt("Hips", 0.16, -0.62, 0.0);
            p.tilt("Spine", 0.10, 0.14, 0.0);
            p.tilt("Chest", 0.10 + 0.012 * b, 0.20, 0.03);
            p.tilt("Neck", -0.12, 0.16, 0.0);
            p.tilt("Head", -0.16, 0.14, -0.04);
            p.leg(1.0, 1.11 + 0.015 * b, 1.20 + 0.02 * b, 0.25, 0.10);
            p.leg(-1.0, -0.29 + 0.01 * b, 0.27 + 0.01 * b, 0.33, 0.16);
            p.places[0].at.z -= 0.06;
            p.stand(0.0);
            p.put_hand(
                1.0,
                vec3(0.16, 1.26 + 0.006 * b, 0.42),
                vec3(0.7, -0.8, 0.0),
                vec3(-0.25, 0.75, 0.6),
            );
            p.put_hand(
                -1.0,
                vec3(-0.20, 1.12 + 0.006 * b, 0.02),
                vec3(-0.6, 0.0, -1.0),
                vec3(0.35, 0.10, 0.9),
            );
            p.close(1.0, 0.25);
            p.close(-1.0, 0.85);
        }),
        clip("Glance", 5.0, &|p, t| {
            let (b, slow) = ((t * TAU * 2.0).sin(), (t * TAU).sin());
            // Half turned away, with a look back over her left shoulder.
            p.places[0].at.x -= 0.030;
            p.tilt("Hips", -0.02, -1.55, -0.080);
            p.tilt("Spine", 0.02, 0.10, 0.06);
            p.tilt("Chest", -0.03 - 0.012 * b, 0.26, 0.07);
            p.tilt("Neck", 0.02, 0.40, -0.02);
            p.tilt("Head", 0.05 + 0.010 * b, 0.46 + 0.02 * slow, -0.07);
            p.arm(1.0, -0.10 + 0.01 * b, 0.24, 0.30);
            p.arm(-1.0, 0.06 + 0.01 * b, 0.24, 0.36);
            p.leg(-1.0, -0.02, 0.02, 0.0, 0.10);
            p.leg(1.0, 0.20, 0.28, 0.04, -0.02);
            p.stand(0.0);
        }),
        clip("Crossed", 5.0, &|p, t| {
            ease(p, t);
            let b = (t * TAU * 2.0).sin() * 0.003;
            p.put_hand(
                1.0,
                vec3(-0.115, 1.235 + b, 0.150),
                vec3(1.0, -0.6, 0.35),
                vec3(-1.0, 0.25, -0.25),
            );
            p.put_hand(
                -1.0,
                vec3(0.105, 1.195 + b, 0.185),
                vec3(-1.0, -0.6, 0.35),
                vec3(1.0, 0.10, -0.35),
            );
        }),
        clip("Kneel", 5.0, &|p, t| {
            let b = (t * TAU * 2.0).sin();
            p.tilt("Hips", 0.06, 0.0, 0.0);
            p.tilt("Chest", 0.10 - 0.012 * b, 0.0, 0.0);
            p.tilt("Head", 0.20 + 0.008 * b, 0.0, 0.0);
            p.leg(1.0, 1.50, 1.56, 0.0, 0.10);
            p.leg(-1.0, 0.10, 1.66, -0.55, 0.06);
            p.stand(0.0);
            p.put_hand(
                1.0,
                vec3(0.12, 1.07, 0.34),
                vec3(0.9, -0.2, -0.3),
                vec3(-0.35, -0.25, 1.0),
            );
            p.arm(-1.0, 0.10, 0.30, 0.25);
        }),
    ]
}

// Pictures

fn paint(name: &str, color: &Canvas, fine: &Canvas, normal: f32, toon: Toon) -> Surface {
    let info = Info {
        about: name.into(),
        tile: 1.0,
        normal_strength: normal,
        toon: Some(toon),
        ..Default::default()
    };
    Surface {
        info,
        color: Some(color.picture()),
        fine: Some(fine.picture()),
        extra: None,
        living: None,
    }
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
/// How far a point is from a thorny scroll that repeats with every whole `x` and fills 0 to 1 in `y`.
fn scroll(p: Vec2) -> f32 {
    let x = p.x.rem_euclid(1.0);
    let ring = |c: Vec2, r: f32, open: f32| {
        let q = vec2((x - c.x + 0.5).rem_euclid(1.0) - 0.5, p.y - c.y);
        if (q.y.atan2(q.x) - open).cos() > 0.75 {
            1.0
        } else {
            (q.length() - r).abs()
        }
    };
    let leaf = |c: Vec2| {
        let q = vec2((x - c.x + 0.5).rem_euclid(1.0) - 0.5, p.y - c.y).abs();
        ((q.x / 0.05).sqrt() + (q.y / 0.17).sqrt() - 1.0).max(0.0) * 0.06
    };
    let wave = (p.y - 0.5 - 0.30 * (x * TAU).sin()).abs() * 0.55;
    wave.min(ring(vec2(0.25, 0.46), 0.15, 2.4))
        .min(ring(vec2(0.25, 0.46), 0.06, 0.4))
        .min(ring(vec2(0.75, 0.54), 0.15, -0.8))
        .min(ring(vec2(0.75, 0.54), 0.06, 3.5))
        .min(leaf(vec2(0.0, 0.5)))
        .min(leaf(vec2(0.5, 0.5)))
}
/// A border with this scroll between two lines, in thread that is worn away here and there. `y` goes from 0 to 1 across it.
fn border(p: Vec2, y: f32, seed: i32) -> f32 {
    if !(0.0..=1.0).contains(&y) {
        return 0.0;
    }
    let lines = smooth(0.050, 0.030, (y - 0.06).abs()).max(smooth(0.050, 0.030, (y - 0.94).abs()));
    let inner = smooth(0.034, 0.018, scroll(vec2(p.x, (y - 0.16) / 0.68)))
        * smooth(0.13, 0.17, y)
        * smooth(0.87, 0.83, y);
    lines.max(inner) * smooth(0.22, 0.40, cloud(vec2(p.x * 1.7, y * 2.0), seed))
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

fn paint_all(look: &Look, d: &Doll, fringe: std::ops::Range<usize>) -> Vec<Surface> {
    let skin = hex(look.skin);
    let skin_toon = Toon {
        kind: ToonKind::Skin,
        shade: [0.95, 0.76, 0.68],
        edge: 0.10,
        soft: 0.05,
        line: [0.10, 0.030, 0.026],
        line_width: 0.8,
        rim: 0.45,
        real: 0.25,
        ..Default::default()
    };
    let cloth = |shade: [f32; 3]| Toon {
        shade,
        soft: 0.045,
        shine: 0.0,
        line: [0.012, 0.008, 0.012],
        line_width: 0.95,
        rim: 0.55,
        real: 0.45,
        threads: 900.0,
        folds: 14.0,
        ..Default::default()
    };
    let names = FACES.map(String::from).to_vec();
    let (face, face_fine) = paint_face(look, d, fringe);
    let mut all = vec![paint(
        "Face",
        &face,
        &face_fine,
        0.0,
        Toon {
            kind: ToonKind::Face,
            line_width: 0.0,
            faces: names,
            ..skin_toon.clone()
        },
    )];

    let flat = Canvas::new(64, skin);
    all.push(paint("Skin", &flat, &even(64), 0.0, skin_toon.clone()));
    let mut under = even(256);
    under.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[3] = 0.35 + 0.65 * smooth(0.45, 0.72, p.y)
    });
    all.push(paint("Neck", &flat, &under, 0.0, skin_toon));

    // Hair: strands of many widths along the picture's height.
    let (root, tip) = (hex(look.hair), hex(look.tips));
    let strands = |x: f32, y: f32| {
        let bend = 0.010 * (y * 5.0).sin();
        0.62 * around(x + bend, 26, 1)
            + 0.26 * around(x + bend * 0.6, 90, 2)
            + 0.12 * around(x, 320, 3)
    };
    // A few long lines that a pen would draw, each only part of the way.
    let pen = |x: f32, y: f32| {
        let q = x + 0.010 * (y * 5.0).sin();
        (0..6)
            .map(|k| {
                let r = |n: i32| luck(k * 41 + n * 613);
                let (at, from, long) = (
                    (k as f32 + 0.8 * r(1)) / 6.0,
                    r(2) * 0.55,
                    0.25 + 0.5 * r(3),
                );
                let t = (y - from) / long;
                let d = ((q - at + 0.5).rem_euclid(1.0) - 0.5).abs();
                if (0.0..1.0).contains(&t) {
                    smooth(0.0052, 0.0022, d / (4.0 * t * (1.0 - t)).max(0.02).sqrt())
                } else {
                    0.0
                }
            })
            .fold(0.0, f32::max)
    };
    let mut c = Canvas::new(1024, root);
    c.all(|p| {
        let s = strands(p.x, p.y);
        let base = mix(
            root,
            tip,
            smooth(0.66, 1.05, p.y + 0.22 * (around(p.x, 60, 5) - 0.5)),
        );
        let light = 0.96 + 0.05 * (s - 0.5) + 0.04 * smooth(0.0, 0.5, p.y);
        // Bundles of very fine lines between them.
        let q = p.x + 0.010 * (p.y * 5.0).sin();
        let bunch = smooth(0.50, 0.75, around(q, 22, 11))
            * smooth(
                0.35,
                0.65,
                around(q * 1.0 + 0.3, 9, 12) + 0.3 * (p.y * 7.0 + q * 40.0).sin(),
            );
        let fine = smooth(0.62, 0.80, around(q, 190, 13)) * bunch * 0.14;
        // Deeper towards the parting.
        let deep = mix(base, base * vec3(0.72, 0.68, 0.80), smooth(0.26, 0.0, p.y));
        // Every lock has one of eight columns, and gets darker where it meets the next.
        let edge = ((p.x * 8.0).fract() - 0.5).abs() * 2.0;
        let deep = mix(
            deep,
            base * vec3(0.66, 0.58, 0.68),
            smooth(0.62, 1.0, edge) * 0.60 * smooth(0.0, 0.12, p.y),
        );
        // Broad areas of shade with a clean edge, as a painter lays them in. Light hair needs them most.
        let pale = smooth(0.25, 0.75, base.dot(vec3(0.3, 0.6, 0.1)));
        let mass = 0.70 * around(q, 5, 21)
            + 0.30 * around(q + 0.4, 11, 22)
            + 0.08 * (p.y * 6.0 + 9.0 * around(q, 5, 23)).sin();
        let deep = mix(
            deep,
            base * mix(vec3(0.70, 0.60, 0.72), vec3(0.70, 0.66, 0.74), pale),
            smooth(0.44, 0.78, mass) * (0.30 + 0.25 * pale),
        );
        (
            mix(
                mix(deep * light, base * vec3(0.56, 0.42, 0.50), fine),
                look.lines.map_or(base * vec3(0.50, 0.40, 0.50), hex),
                pen(p.x, p.y) * 0.40,
            ),
            1.0,
        )
    });
    let mut f = even(1024);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let e = 0.0012;
        let slope = (strands(p.x - e, p.y) - strands(p.x + e, p.y)) * 2.2;
        *o = [
            0.5 + slope.clamp(-0.4, 0.4),
            0.5,
            (0.45 * around(p.x, 26, 7) + 0.55 * strands(p.x, p.y)).clamp(0.0, 1.0),
            1.0 - 0.05 * smooth(0.36, 0.2, strands(p.x, p.y)) - 0.10 * smooth(0.12, 0.0, p.y),
        ];
    });
    let dark = root * root * vec3(0.20, 0.16, 0.24);
    all.push(paint(
        "Hair",
        &c,
        &f,
        0.05,
        Toon {
            kind: ToonKind::Hair,
            shade: if root.element_sum() > 1.4 {
                [0.80, 0.77, 0.84]
            } else {
                [0.62, 0.56, 0.68]
            },
            edge: 0.16,
            soft: 0.16,
            line: look
                .lines
                .map_or(
                    if root.element_sum() > 1.4 {
                        root * vec3(0.42, 0.34, 0.40)
                    } else {
                        (dark * 0.30).min(Vec3::splat(0.05))
                    },
                    |l| hex(l) * 0.5,
                )
                .to_array(),
            line_width: 0.55,
            shine: 0.45,
            shine_place: -0.10,
            rim: 0.6,
            real: 0.12,
            threads: 700.0,
            folds: 0.0,
            faces: vec![],
        },
    ));

    all.push(paint_coat(look, cloth([0.56, 0.52, 0.74])));

    // The lining: a dark cloth with small stars.
    let base = hex(look.lining);
    let mut c = Canvas::new(1024, base);
    c.all(|p| {
        let g = vec2(p.x * 24.0, p.y * 16.0);
        let shift = if (g.y.floor() as i32) % 2 == 0 {
            0.5
        } else {
            0.0
        };
        let q = vec2((g.x + shift).fract() - 0.5, g.y.fract() - 0.5);
        let star = (q.x.abs().sqrt() + q.y.abs().sqrt()).powi(2);
        (
            mix(
                base * (0.94 + 0.10 * cloud(p * 300.0, 3)),
                hex(look.trim),
                smooth(0.13, 0.09, star) * 0.55,
            ),
            1.0,
        )
    });
    all.push(paint(
        "Lining",
        &c,
        &even(64),
        0.0,
        cloth([0.50, 0.46, 0.68]),
    ));

    // The scarf: a soft weave with stripes near its ends.
    let base = hex(look.scarf);
    let mut c = Canvas::new(1024, base);
    let mut f = even(1024);
    c.all(|p| {
        let old = smooth(0.35, 0.8, cloud(p * vec2(5.0, 6.0), 8)) * 0.22;
        let mut c = base * (0.97 + 0.05 * (cloud(p * 500.0, 7) - 0.5) - old);
        // Broad folds that hang from the shoulder: a crisp edge towards the light, and shade that runs out on the other side.
        for k in 0..13 {
            let r = |n: i32| luck(k * 97 + n * 613);
            let (at, from, long) = (
                (k as f32 + 0.8 * r(1)) / 13.0,
                0.02 + 0.16 * r(2),
                0.40 + 0.34 * r(3),
            );
            let t = (p.y - from) / long;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let d = (p.x - at - (r(4) - 0.5) * 0.09 * t * t - 0.006 * (t * 7.0 + k as f32).sin()
                + 0.5)
                .rem_euclid(1.0)
                - 0.5;
            let wide = (0.018 + 0.022 * r(5)) * (t.powf(0.6) * PI).sin();
            let shade = smooth(-0.0012, 0.0012, d) * smooth(wide, wide * 0.35, d);
            let light = smooth(-wide * 0.6 - 0.001, -0.001, d)
                * smooth(0.0012, -0.0012, d)
                * smooth(0.0, 0.004, wide);
            c = mix(
                mix(c, base * vec3(0.62, 0.50, 0.62), shade * 0.55),
                base * 1.15 + 0.008,
                light * 0.35,
            );
        }
        // Lines along the folds as a pen would draw them, thick in the middle and gone at both ends.
        for k in 0..26 {
            let r = |n: i32| luck(k * 53 + n * 389);
            let (at, from, long) = (
                (k as f32 + r(1)) / 26.0,
                0.04 + 0.45 * r(2),
                0.12 + 0.30 * r(3),
            );
            let t = (p.y - from) / long;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let d = ((p.x - at - 0.012 * (p.y * 14.0 + r(4) * 6.0).sin() + 0.5).rem_euclid(1.0)
                - 0.5)
                .abs();
            c = mix(
                c,
                base * vec3(0.52, 0.42, 0.52),
                smooth(1.0, 0.5, d / (0.0018 * (t * PI).sin()).max(0.0001)) * 0.45,
            );
        }
        c = mix(
            c,
            hex(look.trim),
            border(vec2(p.x * 11.0, p.y), (p.y - 0.455) / 0.075, 41) * 0.85,
        );
        // Dust and soot gather towards the torn edge.
        (
            mix(
                c,
                base * vec3(0.34, 0.26, 0.30),
                smooth(
                    0.42,
                    0.78,
                    p.y + 0.16 * (cloud(p * vec2(12.0, 5.0), 9) - 0.5),
                ) * 0.75,
            ),
            1.0,
        )
    });
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[3] = 0.86 + 0.14 * smooth(0.2, 0.7, cloud(vec2(p.x * 6.0, p.y * 26.0), 12));
    });
    all.push(paint("Scarf", &c, &f, 0.5, cloth([0.60, 0.42, 0.58])));

    let base = hex(look.legs);
    let mut c = Canvas::new(1024, base);
    c.all(|p| {
        let seam = smooth(0.004, 0.002, (p.x - 0.25).abs().min((p.x - 0.75).abs()));
        let twill = (((p.x * 260.0 + p.y * 300.0) * PI).sin() * 0.5 + 0.5) * 0.07;
        let c = base * (0.94 + twill + 0.10 * (cloud(p * vec2(8.0, 12.0), 4) - 0.5));
        (
            if p.y > 0.955 {
                hex(0x2a211e)
            } else {
                mix(c, base * 0.62, seam * 0.8)
            },
            1.0,
        )
    });
    all.push(paint(
        "Trousers",
        &c,
        &even(64),
        0.0,
        cloth([0.52, 0.47, 0.68]),
    ));

    // Leather with worn edges and stitches.
    let base = hex(look.boots);
    let mut c = Canvas::new(1024, base);
    let mut f = even(1024);
    c.all(|p| {
        let grain = cloud(p * 90.0, 6) * 0.6 + cloud(p * 220.0, 7) * 0.4;
        let worn = smooth(0.62, 0.85, cloud(p * vec2(7.0, 9.0), 9)) * 0.35;
        let stitch = [0.10, 0.90]
            .iter()
            .map(|x| smooth(0.0035, 0.002, (p.x - x).abs()))
            .fold(0.0, f32::max)
            * smooth(0.40, 0.44, ((p.y * 60.0).fract() - 0.5).abs() + 0.2);
        (
            mix(
                mix(base * (0.86 + 0.22 * grain), base * 1.45 + 0.05, worn),
                hex(look.trim),
                stitch * 0.7,
            ),
            1.0,
        )
    });
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        // Fine grain, and creases where the ankle bends.
        let h = |p: Vec2| {
            cloud(p * 220.0, 7) * 0.5
                + cloud(p * 90.0, 6) * 0.6
                + 0.9 * (cloud(p * vec2(10.0, 46.0), 21) - 0.5).abs()
        };
        let e = 0.0012;
        o[0] = (0.5 + (h(p - vec2(e, 0.0)) - h(p + vec2(e, 0.0))) * 0.9).clamp(0.0, 1.0);
        o[1] = (0.5 + (h(p - vec2(0.0, e)) - h(p + vec2(0.0, e))) * 0.9).clamp(0.0, 1.0);
        o[2] = 0.32 + 0.35 * cloud(p * 60.0, 6);
    });
    all.push(paint(
        "Boots",
        &c,
        &f,
        0.6,
        Toon {
            shine: 0.55,
            threads: 0.0,
            folds: 7.0,
            ..cloth([0.50, 0.40, 0.56])
        },
    ));

    let base = hex(look.trim);
    let mut c = Canvas::new(256, base);
    c.all(|p| (base * (0.93 + 0.12 * cloud(p * 40.0, 2)), 1.0));
    let mut f = even(256);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[2] = 0.20 + 0.22 * cloud(p * 30.0, 5)
    });
    all.push(paint(
        "Gold",
        &c,
        &f,
        0.0,
        Toon {
            kind: ToonKind::Metal,
            shade: [0.55, 0.40, 0.40],
            shine: 0.6,
            line_width: 0.8,
            line: [0.03, 0.012, 0.01],
            rim: 0.2,
            real: 0.5,
            ..Default::default()
        },
    ));

    // Calm dark plates: one slow change from light to dark, a worn rim, and a single inlaid line that follows it.
    let base = hex(look.metal);
    let mut c = Canvas::new(1024, base);
    c.all(|p| {
        let v = (p.y * 2.0).fract();
        let x = (p.x - 0.5).abs();
        let own = base
            * (0.96 + 0.05 * cloud(p * vec2(160.0, 7.0), 32))
            * (1.12 - 0.42 * smooth(0.30, 0.0, v) - 0.22 * smooth(0.10, 0.45, x));
        let rim = smooth(0.90, 0.97, v + 0.03 * cloud(p * vec2(30.0, 9.0), 31));
        let y = v - 0.78 + 0.16 * (x * PI).sin();
        let steel = mix(own, base * 1.5 + 0.05, rim * 0.55);
        (
            mix(
                mix(steel, base * 0.30, smooth(0.030, 0.024, y.abs())),
                hex(look.inlay),
                smooth(0.015, 0.010, y.abs()),
            ),
            1.0,
        )
    });
    let mut f = even(1024);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[2] = 0.36 + 0.14 * cloud(p * 26.0, 34)
    });
    all.push(paint(
        "Steel",
        &c,
        &f,
        0.0,
        Toon {
            kind: ToonKind::Metal,
            shade: [0.62, 0.56, 0.72],
            shine: 0.55,
            line_width: 1.2,
            line: [0.008, 0.007, 0.012],
            rim: 0.4,
            real: 0.55,
            ..Default::default()
        },
    ));
    // How far a place on a leaf is from its rim.
    let leaf = |p: Vec2| {
        (1.0 - (p.x * 2.0 - 1.0).abs()) * smooth(0.0, 0.16, p.y - 0.5) * smooth(1.0, 0.86, p.y)
    };
    let mut c = Canvas::new(128, Vec3::ONE);
    c.all(|p| {
        (
            if p.y > 0.5 {
                mix(
                    hex(look.eyes[0]) * 0.10,
                    hex(look.eyes[1]) * 0.35,
                    smooth(0.16, 0.60, leaf(p)),
                )
            } else {
                mix(
                    hex(look.eyes[0]) * 0.5,
                    hex(look.eyes[1]) * 0.7,
                    smooth(0.05, 0.45, p.y),
                )
            },
            1.0,
        )
    });
    let mut gem = paint(
        "Gem",
        &c,
        &even(128),
        0.0,
        Toon {
            kind: ToonKind::Metal,
            shade: [0.9, 0.7, 0.6],
            shine: 1.0,
            line_width: 0.8,
            line: [0.05, 0.01, 0.01],
            real: 0.0,
            ..Default::default()
        },
    );
    // It shines in its own colour.
    let own = hex(look.eyes[1]);
    let own = own.powf(2.4) / own.max_element().max(0.01).powf(1.4);
    let mut light = Canvas::new(128, own);
    // The heart of a leaf is nearly white, its rim deep in colour.
    light.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let k = leaf(p);
        let c = if p.y > 0.5 {
            mix(
                own * smooth(0.10, 0.30, k),
                mix(own, Vec3::splat(own.max_element()), 0.40) * 1.4,
                smooth(0.28, 0.62, k),
            )
        } else {
            own
        };
        // The last value says that it isn't metal.
        *o = [c.x, c.y, c.z, 0.0];
    });
    gem.extra = Some(light.picture());
    gem.info.glow = 1.3;
    all.push(gem);
    all
}

fn paint_coat(look: &Look, toon: Toon) -> Surface {
    let (coat, hem, trim, lining) = (
        hex(look.coat),
        hex(look.hem),
        hex(look.trim),
        hex(look.lining),
    );
    let base = if look.top == 3 { hem } else { coat };
    let mut c = Canvas::new(2048, base);
    let mut f = even(2048);
    let line = |x: f32, at: f32, half: f32| smooth(half + 0.0012, half, (x - at).abs());
    c.all(|p| {
        let weave =
            0.975 + 0.05 * cloud(p * 700.0, 1) + 0.04 * (cloud(p * vec2(30.0, 24.0), 2) - 0.5);
        if p.y < 0.25 {
            // The upper part, with its front in the middle of u = 0.
            let (x, t) = ((p.x - 0.5).abs(), p.y * 4.0);
            let front = 0.5 - x;
            let mut c = base * weave;
            // The shirt that shows in front, with soft folds that run from the stone and the buttons to the sides.
            let shirt = smooth(0.150, 0.146, front) * smooth(0.10, 0.16, t);
            let pull = [1.0f32, -1.0]
                .iter()
                .map(|s| {
                    // Fine creases that run down and up from the middle, each only for a part of the way.
                    let q = t * 9.0 + s * front * 21.0 + 0.4 * (front * 40.0).sin();
                    let own = luck(
                        q.floor() as i32 * 29 + if (p.x > 0.5) == (*s > 0.0) { 7 } else { 13 },
                    );
                    let far = front / 0.145;
                    smooth(0.10, 0.015, (q.fract() - 0.5).abs())
                        * smooth(0.45, 0.60, own)
                        * smooth(0.10, 0.25, far)
                        * smooth(0.45 + 0.6 * own, 0.25 + 0.5 * own, far)
                })
                .fold(0.0, f32::max);
            let linen =
                hem * weave * (1.0 - 0.30 * pull) * (1.0 - 0.12 * smooth(0.095, 0.145, front));
            // Woven scrolls that are only a little lighter than the cloth.
            let row = t * 6.0;
            let near = scroll(vec2(
                p.x * 13.0 + (row.floor() as i32 & 1) as f32 * 0.5,
                row.fract(),
            ));
            c = mix(
                c,
                base * 1.35,
                smooth(0.045, 0.020, near) * 0.25 * smooth(0.10, 0.2, t),
            );
            // Creases that a pen would draw, towards the arms and the waist.
            for k in 0..18 {
                let r = |n: i32| luck(k * 83 + n * 331);
                let (at, y, long) = (0.13 + 0.16 * r(1), 0.40 + 0.55 * r(2), 0.03 + 0.05 * r(3));
                let q = (x - (0.5 - at)) / long;
                if q.abs() < 1.0 {
                    c = mix(
                        c,
                        base * 0.35,
                        smooth(
                            1.0,
                            0.5,
                            (t - y - 0.10 * q * (r(4) - 0.3) - 0.03 * q * q).abs()
                                / (0.0085 * (1.0 - q * q)).max(0.0002),
                        ) * 0.85,
                    );
                }
            }
            c = mix(c, linen, shirt);
            c = mix(
                c,
                hem * vec3(0.50, 0.42, 0.44),
                (line(front, 0.011, 0.0008) + line(front, 0.0, 0.0006)).min(1.0) * 0.8 * shirt,
            );
            // One thorny gold line that sweeps from the stone up to the shoulders.
            for (at, way, reach) in [(0.50, -1.5, 0.108)] {
                let far = front / reach;
                let y = at + way * 0.16 * far.powf(1.6) + 0.012 * (far * 9.0).sin();
                let thorn = 0.0011 * (1.0 - (far * 3.0).fract()) + 0.0008;
                c = mix(
                    c,
                    trim,
                    smooth(thorn + 0.001, thorn, (t - y).abs() * 0.25)
                        * smooth(1.0, 0.96, far)
                        * 0.95
                        * (1.0 - shirt),
                );
            }
            // Fine quilting between the gold lines, and stitches beside the seams.
            let g = vec2(
                (front * 62.0 + t * 26.0).fract() - 0.5,
                (front * 62.0 - t * 26.0).fract() - 0.5,
            )
            .abs();
            c = mix(
                c,
                base * 0.62,
                smooth(0.055, 0.025, g.x.min(g.y))
                    * smooth(0.120, 0.124, front)
                    * smooth(0.52, 0.56, t)
                    * 0.25,
            );
            c = mix(
                c,
                trim * 0.8,
                0.0 * line(front, 0.106, 0.0007)
                    * smooth(0.45, 0.50, ((t * 46.0).fract() - 0.5).abs() + 0.25)
                    * smooth(0.10, 0.14, t),
            );
            c = mix(
                c,
                base * 0.70,
                (line(x, 0.25, 0.0007)
                    + line(x, 0.0, 0.0007)
                    + line(x, 0.12, 0.0007) * smooth(0.3, 0.4, t))
                .min(1.0)
                    * 0.8,
            );
            // The yoke over the shoulders, with a stitched edge.
            let yoke = t - 0.42 - 0.05 * (x * 30.0).cos();
            c = mix(
                c,
                trim,
                line(yoke * 0.25, 0.0, 0.0016) * smooth(0.112, 0.116, front) * 0.9,
            );
            (c, 1.0)
        } else if p.y < 0.5 {
            let t = (p.y - 0.25) * 4.0;
            let mut c = mix(base, base * 0.8, smooth(0.55, 1.0, t)) * weave;
            c = mix(c, base * 0.68, line(p.x, 0.5, 0.0012) * 0.7);
            // A band around the upper arm.
            let y = (t - 0.345) / 0.115;
            c = mix(c, lining, smooth(0.0, 0.03, y) * smooth(1.0, 0.97, y));
            c = mix(c, trim, border(vec2(p.x * 7.0, t), y, 43));
            // Creases that a pen would draw at the elbow, and seams.
            for k in 0..14 {
                let r = |n: i32| luck(k * 71 + n * 277);
                let (at, y, long) = (r(1), 0.52 + 0.36 * r(2), 0.05 + 0.10 * r(3));
                let q = ((p.x - at + 0.5).rem_euclid(1.0) - 0.5) / long;
                if q.abs() < 1.0 {
                    c = mix(
                        c,
                        base * 0.45,
                        smooth(
                            1.0,
                            0.5,
                            (t - y - 0.03 * q * q - 0.012 * q).abs()
                                / (0.0075 * (1.0 - q * q)).max(0.0002),
                        ) * 0.85,
                    );
                }
            }
            (c, 1.0)
        } else {
            let (u, t) = (p.x, (p.y - 0.5) * 2.0);
            let mut c = hem * weave * (1.0 - 0.10 * cloud(vec2(u * 24.0, t * 4.0), 3));
            // Pen lines along the folds, and dirt that climbs up from the torn edge.
            let k = u * 15.0 + 0.30 * (u * 31.0).sin() + 0.25 * (t * 5.0 + u * 7.0).sin();
            let own = luck(k.floor() as i32 * 17 + 5);
            let d = (k.fract() - 0.5).abs() / 15.0;
            c = mix(
                c,
                trim * 0.9,
                border(vec2(u * 26.0, t), (t - 0.15) / 0.10, 47) * 0.9,
            );
            let long = smooth(0.02, 0.10, t) * smooth(0.45 + 0.5 * own, 0.25 + 0.5 * own, t);
            c = mix(
                c,
                hem * vec3(0.40, 0.34, 0.38),
                smooth(0.0011, 0.0004, d) * long * 0.8,
            );
            // Clothes in good order have a broad band along the hem.
            if look.torn < 0.35 {
                c = mix(
                    c,
                    lining,
                    smooth(0.845, 0.850, t) * smooth(0.965, 0.960, t) * 0.92,
                );
                c = mix(c, trim, border(vec2(u * 34.0, t), (t - 0.85) / 0.11, 49));
            }
            c = mix(
                c,
                hem * vec3(0.46, 0.38, 0.36),
                (0.25 + look.torn).min(1.0)
                    * smooth(
                        0.45,
                        1.05,
                        t + 0.35 * (cloud(vec2(u * 40.0, t * 5.0), 6) - 0.5),
                    )
                    * 0.8,
            );
            (c, 1.0)
        }
    });
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        o[3] = if p.y < 0.5 {
            1.0
        } else {
            // The valleys between folds are always in the shade.
            let t = (p.y - 0.5) * 2.0;
            1.0 - 0.52 * smooth(-0.05, -0.95, skirt_fold(p.x, t)) * smooth(0.02, 0.25, t)
        };
    });
    paint("Coat", &c, &f, 0.0, toon)
}

/// Faces in the picture of the face, three by three.
const FACES: [&str; 9] = [
    "open",
    "half",
    "closed",
    "smile",
    "happy",
    "angry",
    "sad",
    "surprised",
    "shout",
];
const SIDE: usize = 3;

fn paint_face(look: &Look, d: &Doll, fringe: std::ops::Range<usize>) -> (Canvas, Canvas) {
    let skin = hex(look.skin);
    let mut c = Canvas::new(1024 * SIDE, skin);
    for frame in 0..FACES.len() {
        paint_expression(&mut c, look, frame);
    }

    // Shade that the fringe throws on the forehead.
    let mut one = Canvas::new(512, Vec3::ZERO);
    let hair = &d.pieces[HAIR];
    for t in hair.indices[fringe].chunks_exact(3) {
        let p = [t[0], t[1], t[2]].map(|i| hair.pos[i as usize]);
        if p.iter().any(|p| p.z < 0.0) {
            continue;
        }
        one.triangle(
            p.map(|p| {
                vec2(
                    (p.x - 0.0025) / FACE_WIDE + 0.5,
                    1.0 - (p.y - 0.0075 - FACE_LOW) / FACE_WIDE,
                )
            }),
            0.0,
        );
    }
    let shade = one.softened(2);
    let n = one.size;
    let mut fine = even(1024);
    fine.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let q = (p * SIDE as f32).fract() * n as f32;
        o[3] = 0.62 + 0.38 * shade[(q.y as usize).min(n - 1) * n + (q.x as usize).min(n - 1)];
        // Where the irises are, and how high up in them, for light of their own.
        let cell = (p * SIDE as f32)
            .floor()
            .min(Vec2::splat(SIDE as f32 - 1.0));
        let frame = cell.y as usize * SIDE + cell.x as usize;
        let (middle, size, lid) = iris(look, frame);
        if lid > 0.0 {
            let q = p * SIDE as f32 - cell;
            let at = vec2(
                ((q.x - 0.5) * FACE_WIDE).abs() - middle.x,
                longer((1.0 - q.y) * FACE_WIDE + FACE_LOW - CHIN) - middle.y,
            ) / size;
            let inside = smooth(1.05, 0.90, at.length()) * smooth(lid + 0.05, lid - 0.12, at.y);
            o[0] = 0.5 + 0.5 * inside;
            o[1] = (0.5 + 0.5 * at.y).clamp(0.0, 1.0);
        }
    });
    (c, fine)
}

/// The middle and the half size of the irises in one of `FACES`, and how far up in them the lid is, from -1 to 1. 0 or less is a closed eye.
fn iris(look: &Look, frame: usize) -> (Vec2, Vec2, f32) {
    let open = [1.0, 0.66, 0.0, 0.0, 0.94, 0.84, 0.74, 1.12, 0.96][frame];
    let big = 1.0 + (look.eye[0] - 0.5) * 0.36;
    let wide_open = 1.0 + (look.eye[2] - 0.5) * 1.05;
    let size = vec2(0.0100, 0.0132) * big * if frame == 7 { 0.84 } else { 1.0 };
    let lid = (0.0090 * wide_open * open - 0.0104 * (1.0 - open)) * big - 0.0014;
    (
        vec2(0.0354, 0.0976),
        size,
        if open < 0.6 {
            0.0
        } else {
            (lid / size.y).clamp(0.05, 1.2)
        },
    )
}

/// One of `FACES`. Places are in metres: to her left, and up from the chin.
fn paint_expression(c: &mut Canvas, look: &Look, frame: usize) {
    let part = 1.0 / SIDE as f32;
    let corner = vec2((frame % SIDE) as f32, (frame / SIDE) as f32) * part;
    let at = move |x: f32, y: f32| {
        corner
            + vec2(
                x / FACE_WIDE + 0.5,
                1.0 - (shorter(y) + CHIN - FACE_LOW) / FACE_WIDE,
            ) * part
    };
    let back = move |p: Vec2| {
        let q = (p - corner) * SIDE as f32;
        vec2(
            (q.x - 0.5) * FACE_WIDE,
            longer((1.0 - q.y) * FACE_WIDE + FACE_LOW - CHIN),
        )
    };
    let unit = part / FACE_WIDE;
    let skin = hex(look.skin);
    let lash = hex(look.lash);
    let warm = vec3(0.90, 0.50, 0.44);
    let window = |low: Vec2, high: Vec2| (at(low.x, high.y), at(high.x, low.y));
    let open = [1.0, 0.66, 0.0, 0.0, 0.94, 0.84, 0.74, 1.12, 0.96][frame];
    let smile = frame == 3;
    // How far the inner and the outer end of the brows move up.
    let brows = [
        [0.0; 2],
        [0.0; 2],
        [0.0; 2],
        [0.0025; 2],
        [0.0022, 0.0018],
        [-0.0052, 0.0016],
        [0.0046, -0.0036],
        [0.0058, 0.0052],
        [-0.0046, 0.0026],
    ][frame];

    // Cheeks, and warmth on the nose and the chin.
    for (x, y, wide, high, k) in [
        (0.047, 0.071, 0.019, 0.0105, 0.05),
        (-0.047, 0.071, 0.019, 0.0105, 0.05),
        (0.0, 0.066, 0.008, 0.006, 0.05),
        (0.0, 0.010, 0.018, 0.010, 0.05),
    ] {
        let (l, h) = window(
            vec2(x - wide * 2.0, y - high * 2.0),
            vec2(x + wide * 2.0, y + high * 2.0),
        );
        c.layer(l, h, |p| {
            let q = (back(p) - vec2(x, y)) / vec2(wide, high);
            (
                warm,
                (-q.length_squared() * 1.3).exp() * k * if smile { 1.4 } else { 1.0 },
            )
        });
    }

    const EYE: Vec2 = vec2(0.0360, 0.0962);
    let [size, tilt, wide_open, lashes] = look.eye.map(|v| v - 0.5);
    let big = 1.0 + size * 0.36;
    let half = 0.0228 * big;
    let slant = move |u: f32| u * tilt * 0.0130;
    let thick = 1.0 + lashes * 0.9;
    // A heavy, nearly straight upper lid that cuts off the top of the iris and comes down to a sharp outer corner.
    let upper = |u: f32| {
        curve(
            &[
                (-1.0, -0.0012),
                (-0.86, 0.0036),
                (-0.50, 0.0071),
                (-0.05, 0.0089),
                (0.40, 0.0086),
                (0.75, 0.0068),
                (1.0, 0.0044),
            ],
            u,
        ) * big
            * (1.0 + wide_open * 1.05)
            + slant(u)
    };
    let lower = |u: f32| {
        curve(
            &[
                (-1.0, -0.0040),
                (-0.78, -0.0074),
                (-0.25, -0.0092),
                (0.25, -0.0086),
                (0.70, -0.0050),
                (1.0, 0.0030),
            ],
            u,
        ) * big
            * (1.0 + wide_open * 0.45)
            + slant(u)
    };
    // Round, sharp and soft eyes differ in how high they open and where their outer corner lies.
    let shape = look.eye_shape;
    let upper = move |u: f32| {
        upper(u)
            + [
                0.0,
                0.0040 * (1.0 - u * u),
                0.0034 * u - 0.0012 * (1.0 - u * u),
                -0.0030 * u + 0.0010 * (1.0 - u * u),
            ][shape as usize]
    };
    let lower = move |u: f32| {
        lower(u)
            + [
                0.0,
                -0.0012 * (1.0 - u * u),
                0.0030 * u + 0.0008 * (1.0 - u * u),
                -0.0030 * u,
            ][shape as usize]
    };
    let lid = move |u: f32| {
        if smile {
            -0.0035 + 0.0095 * (1.0 - u * u) + slant(u)
        } else {
            lower(u) * (1.0 - open) + upper(u) * open + (1.0 - open) * 0.0012
        }
    };
    for s in [-1.0, 1.0f32] {
        let e = move |u: f32, y: f32| at(s * (EYE.x + u * half), EYE.y + y);
        // A breath of colour around the eye.
        let (l, h) = window(
            vec2(s * EYE.x - 0.029, EYE.y - 0.022),
            vec2(s * EYE.x + 0.029, EYE.y + 0.029),
        );
        c.layer(l, h, |p| {
            let q = back(p) - vec2(s * EYE.x, EYE.y);
            let u = q.x * s / half;
            let top = (-((q.y - lid(u.clamp(-1.0, 1.0)) - 0.002) / 0.0042).powi(2)).exp()
                * smooth(1.35, 0.7, u.abs());
            (
                vec3(0.90, 0.50, 0.47),
                top * (0.26 + 0.14 * smooth(0.0, 1.0, u)),
            )
        });
        if open > 0.0 {
            let iris = vec2(s * (EYE.x - 0.0006), EYE.y + 0.0014);
            let size = vec2(0.0100, 0.0132) * big * if frame == 7 { 0.84 } else { 1.0 };
            let [dark, mid, bright] = look.eyes.map(hex);
            let edge = 0.6 / (c.size as f32 * unit);
            c.layer(l, h, |p| {
                let w = back(p);
                let q = w - vec2(s * EYE.x, EYE.y);
                let u = q.x * s / half;
                if u.abs() > 1.0 {
                    return (Vec3::ZERO, 0.0);
                }
                let (top, low) = (lid(u), lower(u));
                let inside = smooth(-edge, edge, (top - q.y).min(q.y - low));
                let below = top - q.y;
                let mut col = mix(
                    vec3(0.93, 0.90, 0.93),
                    vec3(0.88, 0.76, 0.77),
                    smooth(0.70, 1.0, u.abs()) * 0.6,
                );
                let r = (w - iris) / size;
                let far = r.length();
                if far < 1.06 {
                    let a = r.y.atan2(r.x);
                    let down = (0.5 - r.y * 0.5).clamp(0.0, 1.0);
                    let mut i = if down < 0.5 {
                        mix(dark * 0.75, mid, smooth(0.22, 0.62, down))
                    } else {
                        mix(mid, bright, smooth(0.50, 0.98, down))
                    };
                    let fibre =
                        around(a / TAU + 0.5, 46, 3) * 0.6 + around(a / TAU + 0.5, 110, 4) * 0.4;
                    i = mix(
                        i,
                        bright,
                        smooth(0.50, 0.80, fibre)
                            * smooth(0.35, 0.60, far)
                            * smooth(0.98, 0.72, far)
                            * (0.06 + 0.26 * down),
                    );
                    i = mix(
                        i,
                        dark * 0.8,
                        smooth(0.50, 0.25, fibre) * smooth(0.38, 0.7, far) * 0.14,
                    );
                    // Light that gathers at the bottom.
                    let glow =
                        (-((r - vec2(0.0, -0.58)) / vec2(0.52, 0.24)).length_squared()).exp();
                    i = mix(i, mix(bright, Vec3::ONE, 0.45), glow * 0.75);
                    // A narrow pupil in a ring of light, and short rays around it.
                    let slim = (r / vec2(0.52, 1.25)).length();
                    i = mix(i, mix(mid, bright, 0.7), smooth(0.66, 0.46, slim) * 0.55);
                    i = mix(
                        i,
                        dark * 0.7,
                        smooth(0.62, 0.40, fibre)
                            * smooth(0.34, 0.42, slim)
                            * smooth(0.80, 0.50, slim)
                            * 0.22,
                    );
                    i = mix(i, dark * 0.35, smooth(0.41, 0.36, slim));
                    i = mix(i, mix(dark, mid, 0.35) * 0.75, smooth(0.88, 0.97, far));
                    col = mix(col, i, smooth(1.0 + 0.03, 1.0 - 0.03, far));
                }
                // The upper lid throws its shade on the eye.
                col = mix(
                    col,
                    col * vec3(0.52, 0.50, 0.70),
                    smooth(0.0056, 0.0022, below) * 0.70,
                );
                // Lights, on the same side in both eyes.
                let spot = |x: f32, y: f32, a: f32, b: f32| {
                    smooth(1.08, 0.92, ((r - vec2(x, y)) / vec2(a, b)).length())
                };
                col = mix(
                    col,
                    Vec3::ONE,
                    spot(-0.38, 0.26, 0.15, 0.16)
                        .max(spot(0.42, -0.42, 0.11, 0.10))
                        .max(spot(-0.12, 0.05, 0.06, 0.06) * 0.8)
                        * smooth(0.0010, 0.0022, below),
                );
                (col, inside)
            });
        }
        // Lashes: a thick line with a wing and a few points.
        let end = if smile {
            -0.0010
        } else {
            0.0016 * (0.35 + 0.65 * open) - 0.0022 * (1.0 - open)
        };
        let mut line: Vec<(Vec2, f32)> = (0..=36)
            .map(|i| {
                let u = -1.0 + i as f32 / 18.0;
                (
                    e(u, lid(u) + 0.0003),
                    curve(
                        &[
                            (-1.0, 0.00012),
                            (-0.6, 0.00090),
                            (0.0, 0.00165),
                            (0.5, 0.00230),
                            (0.8, 0.00330),
                            (1.0, 0.00410),
                        ],
                        u,
                    ) * unit
                        * thick,
                )
            })
            .collect();
        line.push((
            e(1.16, lid(1.0) + end * 0.8 + 0.0006 * open),
            0.00200 * unit,
        ));
        line.push((
            e(1.46, lid(1.0) + end * 1.5 + 0.0022 * open),
            0.00008 * unit,
        ));
        c.stroke(&line, lash, 1.0);
        for (u, x, y, w) in [(0.90, 0.26, 0.0034, 0.00070)] {
            let y = if smile {
                y * 0.5
            } else {
                y * (2.0 * open - 1.0).clamp(-0.7, 1.0)
            };
            c.sweep(
                &[
                    e(u, lid(u)),
                    e(u + x * 0.45, lid(u) + y * 0.42),
                    e(u + x, lid(u.min(1.0)) + y),
                ],
                |t| w * (1.0 - t) * unit * thick,
                lash,
                1.0,
            );
        }
        // A warm edge where the line meets the skin.
        let glow: Vec<(Vec2, f32)> = (4..=30)
            .map(|i| {
                let u = -1.0 + i as f32 / 18.0;
                (e(u, lid(u) + 0.0016), 0.00022 * unit)
            })
            .collect();
        c.stroke(&glow, vec3(0.72, 0.26, 0.24), 0.35);
        if open > 0.0 {
            // The crease above, and the lower lid.
            let crease: Vec<(Vec2, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    let u = -0.72 + 1.62 * t;
                    (
                        e(u, lid(u) + 0.0054 + 0.0004 * t),
                        0.00026 * (t * PI).sin().max(0.05) * unit,
                    )
                })
                .collect();
            c.stroke(&crease, vec3(0.58, 0.27, 0.25), 0.85);
            let low: Vec<(Vec2, f32)> = (0..=20)
                .map(|i| {
                    let t = i as f32 / 20.0;
                    let u = 0.30 + 0.70 * t;
                    (e(u, lower(u) - 0.0002), (0.00006 + 0.00060 * t) * unit)
                })
                .collect();
            c.stroke(&low, mix(lash, vec3(0.62, 0.24, 0.24), 0.45), 0.85);
            for u in [0.78] {
                c.sweep(
                    &[
                        e(u, lower(u)),
                        e(u + 0.05, lower(u) - 0.0008),
                        e(u + 0.12, lower(u) - 0.0014),
                    ],
                    |t| 0.00030 * (1.0 - t) * unit,
                    lash,
                    0.8,
                );
            }
        }
        // The brow.
        let brow = [
            (0.0135, 0.1108),
            (0.027, 0.1146),
            (0.043, 0.1172),
            (0.0610, 0.1160),
        ]
        .map(|(x, y)| {
            let k = (x - 0.0125) / 0.045;
            at(
                s * x,
                y + brows[0]
                    + (brows[1] - brows[0]) * k
                    + (look.features[3] - 0.5) * (-0.0075 + 0.0110 * k),
            )
        });
        let color = mix(hex(look.hair) * 0.55, lash, 0.65);
        c.sweep(
            &brow,
            |t| {
                (0.00135
                    * (0.45 + 1.1 * look.features[2] + 1.2 * (look.features[2] - 0.5).max(0.0))
                    * smooth(-0.12, 0.25, t)
                    * (1.0 - 0.85 * t.powf(1.8))
                    + 0.00008)
                    * unit
            },
            color,
            0.95,
        );
    }

    // Lines that come with age: beside the nose and mouth, below the eyes and on the brow.
    if look.age > 0.05 {
        let ink = vec3(0.62, 0.34, 0.30);
        for s in [-1.0, 1.0f32] {
            for (line, thick) in [
                (
                    [(0.0120, 0.0640), (0.0170, 0.0560), (0.0190, 0.0460)],
                    0.00050,
                ),
                (
                    [(0.0190, 0.0830), (0.0310, 0.0795), (0.0450, 0.0830)],
                    0.00036,
                ),
                (
                    [(0.0610, 0.0980), (0.0660, 0.1000), (0.0700, 0.1030)],
                    0.00034,
                ),
                (
                    [(0.0610, 0.0940), (0.0665, 0.0930), (0.0705, 0.0925)],
                    0.00032,
                ),
                (
                    [(0.0040, 0.1130), (0.0046, 0.1170), (0.0040, 0.1210)],
                    0.00034,
                ),
            ] {
                c.sweep(
                    &line.map(|(x, y)| at(s * x, y)),
                    |t| thick * (0.4 + look.age) * (t * PI).sin() * unit,
                    ink,
                    0.25 + 0.55 * look.age,
                );
            }
        }
    }
    match look.mark {
        1 => {
            // A scar over her left brow and eye, pale with a reddish edge.
            let line = [
                (0.0300, 0.1270),
                (0.0345, 0.1130),
                (0.0360, 0.0990),
                (0.0420, 0.0800),
                (0.0440, 0.0660),
            ]
            .map(|(x, y)| at(x, y));
            c.sweep(
                &line,
                |t| 0.00150 * (t * PI).sin().powf(0.6) * unit,
                vec3(0.74, 0.36, 0.34),
                0.75,
            );
            c.sweep(
                &line,
                |t| 0.00075 * (t * PI).sin().powf(0.6) * unit,
                mix(skin, Vec3::ONE, 0.35),
                0.90,
            );
        }
        2 => {
            for i in 0..34 {
                let r = |n: i32| luck(i * 31 + n * 457);
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let (x, y) = (
                    side * (0.004 + 0.052 * r(1)),
                    0.068 + 0.016 * r(2) - 0.004 * r(1),
                );
                let size = 0.00055 + 0.00050 * r(3);
                c.sweep(
                    &[at(x - 0.0002, y), at(x, y), at(x + 0.0002, y)],
                    |_| size * unit,
                    mix(skin, vec3(0.62, 0.30, 0.18), 0.75),
                    0.45 + 0.3 * r(4),
                );
            }
        }
        3 => {
            for s in [-1.0, 1.0f32] {
                for (y, long) in [(0.0745, 0.030), (0.0675, 0.021)] {
                    c.sweep(
                        &[
                            at(s * 0.0250, y),
                            at(s * (0.0250 + long * 0.5), y - 0.0016),
                            at(s * (0.0250 + long), y + 0.0010),
                        ],
                        |t| 0.0021 * (1.0 - 0.75 * t) * smooth(0.0, 0.08, t) * unit,
                        hex(look.trim),
                        0.92,
                    );
                }
            }
        }
        4 => c.sweep(
            &[at(0.0415, 0.0722), at(0.0417, 0.0722), at(0.0419, 0.0722)],
            |_| 0.00085 * unit,
            vec3(0.16, 0.08, 0.07),
            0.9,
        ),
        _ => {}
    }

    // Warm, soft shade that shows the form: beside the bridge of the nose, below its tip, in the corners of the eyes, below the lip and along the jaw.
    let under = vec3(0.86, 0.50, 0.46);
    for (x, y, wide, high, k) in [
        (0.0125, 0.1040, 0.0060, 0.0100, 0.26),
        (0.0085, 0.0830, 0.0035, 0.0110, 0.13),
        (0.0, 0.0545, 0.0080, 0.0034, 0.22),
        (0.0, 0.0300, 0.0100, 0.0028, 0.24),
        (0.0, 0.0500, 0.0022, 0.0042, 0.14),
        (0.0105, 0.0405, 0.0030, 0.0030, 0.16),
        (0.0590, 0.0560, 0.0130, 0.0260, 0.24),
        (0.0420, 0.0200, 0.0150, 0.0160, 0.24),
    ] {
        for s in if x > 0.0 {
            &[-1.0, 1.0f32][..]
        } else {
            &[1.0][..]
        } {
            let o = vec2(s * x, y);
            let (l, h) = window(o - vec2(wide, high) * 2.2, o + vec2(wide, high) * 2.2);
            c.layer(l, h, |p| {
                (
                    under,
                    (-((back(p) - o) / vec2(wide, high)).length_squared() * 1.2).exp() * k * 0.40,
                )
            });
        }
    }
    // The nose: a small shade under its tip, a light on it.
    c.sweep(
        &[at(-0.0030, 0.0592), at(0.0002, 0.0578), at(0.0034, 0.0592)],
        |t| 0.00060 * (t * PI).sin() * unit,
        under * 0.85,
        0.95,
    );
    c.sweep(
        &[at(0.0036, 0.0600), at(0.0044, 0.0625), at(0.0034, 0.0655)],
        |t| 0.00030 * (1.0 - t) * unit,
        under,
        0.55,
    );
    let (l, h) = window(vec2(-0.004, 0.062), vec2(0.004, 0.072));
    c.layer(l, h, |p| {
        let q = (back(p) - vec2(-0.0006, 0.0668)) / vec2(0.0011, 0.0016);
        (Vec3::ONE, (-q.length_squared() * 1.6).exp() * 0.65)
    });

    // The mouth.
    let m = 0.72 + 0.56 * look.face[3];
    let at = move |x: f32, y: f32| at(x * m, y);
    let back = move |p: Vec2| {
        let q = back(p);
        vec2(q.x / m, q.y)
    };
    let lip = vec3(0.90, 0.50, 0.49);
    let ink = vec3(0.50, 0.17, 0.17);
    let y = 0.0405;
    let (l, h) = window(vec2(-0.013 * m, y - 0.012), vec2(0.013 * m, y + 0.008));
    c.layer(l, h, |p| {
        let q = (back(p) - vec2(0.0, y - 0.0028)) / vec2(0.0068, 0.0026);
        (lip, (-q.length_squared().powi(2)).exp() * 0.20)
    });
    // Open mouths of a frightened or shouting face: half width, and how far up and down.
    let gape = match frame {
        7 => Some((0.0046, 0.0022, -0.0082)),
        8 => Some((0.0104, 0.0040, -0.0128)),
        _ => None,
    };
    if let Some((wide, up, down)) = gape {
        let (l, h) = window(vec2(-0.016 * m, y - 0.017), vec2(0.016 * m, y + 0.008));
        let edge = |u: f32, k: f32| k * (1.0 - u.abs().powf(2.4)).max(0.0).sqrt();
        c.layer(l, h, |p| {
            let q = back(p) - vec2(0.0, y);
            let u = q.x / wide;
            let (top, low) = (edge(u, up), edge(u, down));
            let inside = if u.abs() < 1.0 {
                smooth(-0.00012, 0.00012, (top - q.y).min(q.y - low))
            } else {
                0.0
            };
            let tongue = smooth(
                1.05,
                0.95,
                ((q - vec2(0.0, down * 0.98)) / vec2(wide * 0.66, down.abs() * 0.42)).length(),
            );
            let teeth = if frame == 8 {
                smooth(-0.0021, -0.0017, q.y - top)
            } else {
                0.0
            };
            (
                mix(
                    mix(vec3(0.42, 0.09, 0.12), vec3(0.88, 0.42, 0.42), tongue),
                    Vec3::ONE * 0.96,
                    teeth,
                ),
                inside,
            )
        });
        for k in [up, down] {
            let line: Vec<(Vec2, f32)> = (0..=24)
                .map(|i| {
                    let u = -1.0 + i as f32 / 12.0;
                    (
                        at(u * wide, y + edge(u, k)),
                        (0.00018 + 0.00020 * (1.0 - u * u)) * unit,
                    )
                })
                .collect();
            c.stroke(&line, ink, 0.95);
        }
    } else if frame == 5 || frame == 6 {
        // Corners that point down.
        let k = if frame == 5 { 0.0022 } else { 0.0016 };
        let wide = if frame == 5 { 0.0092 } else { 0.0072 };
        c.sweep(
            &[
                at(-wide, y - k),
                at(-wide * 0.5, y + 0.0002),
                at(0.0, y + 0.0007),
                at(wide * 0.5, y + 0.0002),
                at(wide, y - k),
            ],
            |t| (0.00028 + 0.00034 * (t * PI).sin()) * unit,
            ink,
            0.95,
        );
    } else if smile || frame == 4 {
        c.layer(l, h, |p| {
            let q = back(p) - vec2(0.0, y);
            let u = q.x / 0.0100;
            let (top, low) = (
                0.0010 * u * u + 0.0004,
                -0.0070 * (1.0 - u * u).max(0.0).sqrt() + 0.0012 * u * u,
            );
            let e = 0.00012;
            let inside = if u.abs() < 1.0 {
                smooth(-e, e, (top - q.y).min(q.y - low))
            } else {
                0.0
            };
            let tongue = smooth(
                1.05,
                0.95,
                ((q - vec2(0.0, -0.0066)) / vec2(0.0058, 0.0034)).length(),
            );
            let teeth = smooth(-0.0013, -0.0010, q.y - top);
            (
                mix(
                    mix(vec3(0.55, 0.13, 0.16), vec3(0.93, 0.47, 0.47), tongue),
                    Vec3::ONE * 0.98,
                    teeth,
                ),
                inside,
            )
        });
        c.sweep(
            &[
                at(-0.0112, y + 0.0021),
                at(-0.006, y + 0.0006),
                at(0.0, y + 0.0004),
                at(0.006, y + 0.0006),
                at(0.0112, y + 0.0021),
            ],
            |t| (0.00022 + 0.00020 * (t * PI).sin()) * unit,
            ink,
            1.0,
        );
        c.sweep(
            &[
                at(-0.0100, y + 0.0012),
                at(-0.0062, y - 0.0046),
                at(0.0, y - 0.0069),
                at(0.0062, y - 0.0046),
                at(0.0100, y + 0.0012),
            ],
            |_| 0.00020 * unit,
            ink,
            0.8,
        );
    } else {
        c.sweep(
            &[
                at(-0.0066, y - 0.0002),
                at(-0.0036, y),
                at(0.0, y + 0.0002),
                at(0.0036, y),
                at(0.0066, y - 0.0002),
            ],
            |t| (0.00012 + 0.00030 * (t * PI).sin()) * unit,
            ink,
            0.80,
        );
    }
    c.sweep(
        &[
            at(-0.0032, y - 0.0079),
            at(0.0, y - 0.0086),
            at(0.0032, y - 0.0079),
        ],
        |t| 0.00034 * (t * PI).sin() * unit,
        mix(skin, under, 0.8),
        0.8,
    );
}
