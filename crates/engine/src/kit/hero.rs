//! Painted heroes: figures with strong shapes of their own, sculpted in code by the scripts in `tools/heroes` and shipped inside the engine.
//!
//! Each is a folder in `hero/`: its shape with bones, and for each material three pictures. One tells the areas, which take their colours
//! from a palette, so that every hero can be worn in any colours. One holds the paint: how light the tone is, and below it, in half the size,
//! how warm and how rough. The last has the fine directions, one below the other, and the shade in gaps in half the size.

use crate::assets::Model;
use crate::character::Character;
use crate::import::{Piece, build};
use crate::rig::{Ball, Bone, Place, Raw, Share, Spring};
use crate::scene::Rgb;
use crate::surface::{Info, Recipe, Surface, Toon, ToonKind};
use glam::*;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Parts of the palette, in the order of the pictures of areas.
pub const AREAS: [&str; 16] = ["main", "second", "lining", "scarf", "trousers", "leather", "boots", "skin", "hair", "iron", "brass", "eyes", "pupils", "flame", "lips", "core"];

/// Which hero, what it takes from others, how it is built, and the colours that differ from its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hero {
    /// Whose body and clothes.
    pub name: String,
    /// Whose head. Left out, it is that of `name`, and so with the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// Whose hat, or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hat: Option<String>,
    /// What is carried on the back, or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<String>,
    /// Who it moves like.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moves: Option<String>,
    #[serde(skip_serializing_if = "Build::usual")]
    pub build: Build,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, Rgb>,
}
impl Default for Hero {
    fn default() -> Self {
        Self { name: HEROES[0].0.into(), head: None, hat: None, back: None, moves: None, build: Build::default(), colors: BTreeMap::new() }
    }
}
impl Hero {
    pub fn usual(&self) -> bool {
        *self == Self::default()
    }
}

/// How the body differs from the way the hero was made: 1 is as made, 1.2 a fifth more. The height of the whole figure stays what was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Build {
    /// How long the legs are.
    pub legs: f32,
    /// How long the arms are.
    pub arms: f32,
    /// How broad the shoulders are.
    pub shoulders: f32,
    /// How stout the body and the limbs are.
    pub bulk: f32,
    pub head: f32,
    pub hands: f32,
}
impl Default for Build {
    fn default() -> Self {
        Self { legs: 1.0, arms: 1.0, shoulders: 1.0, bulk: 1.0, head: 1.0, hands: 1.0 }
    }
}
impl Build {
    fn usual(&self) -> bool {
        *self == Self::default()
    }
    pub fn all(&self) -> [(&'static str, f32); 6] {
        [("legs", self.legs), ("arms", self.arms), ("shoulders", self.shoulders), ("bulk", self.bulk), ("head", self.head), ("hands", self.hands)]
    }
    /// How one bone stretches what hangs on it. `along` is the way the arm points.
    fn stretch(&self, bone: &str, parent: Option<&str>, along: Vec3) -> Mat3 {
        let plain = bone.trim_start_matches("Left").trim_start_matches("Right");
        let wide = self.bulk * self.shoulders;
        match plain {
            "Hips" => Mat3::from_diagonal(vec3(self.bulk, 1.0, self.bulk)),
            "Spine" => Mat3::from_diagonal(vec3(self.bulk * self.shoulders.sqrt(), 1.0, self.bulk)),
            "Chest" | "Shoulder" => Mat3::from_diagonal(vec3(wide, 1.0, self.bulk)),
            "Neck" => Mat3::from_diagonal(vec3(self.head, 1.0, self.head)),
            "Head" => Mat3::from_diagonal(Vec3::splat(self.head)),
            "UpperLeg" | "LowerLeg" => Mat3::from_diagonal(vec3(self.bulk, self.legs, self.bulk)),
            "Foot" | "Toes" => Mat3::IDENTITY,
            "UpperArm" | "LowerArm" => {
                let d = along.normalize_or(Vec3::NEG_Y);
                Mat3::from_diagonal(Vec3::splat(self.bulk)) + Mat3::from_cols(d * d.x, d * d.y, d * d.z) * (self.arms - self.bulk)
            }
            "Hand" | "Fingers" | "Grip" => Mat3::from_diagonal(Vec3::splat(self.hands)),
            // Tails of coats and skirts go with the legs, the rest with what they hang on.
            _ if parent == Some("Hips") => Mat3::from_diagonal(vec3(self.bulk, self.legs, self.bulk)),
            _ => Mat3::ZERO,
        }
    }
}

/// The materials, each with its three pictures.
const CLOTHS: [&str; 5] = ["skin", "cloth", "leather", "metal", "glow"];
pub type Files = [&'static [u8]; 18];
macro_rules! files {
    ($hero:literal) => { files!($hero, "skin", "cloth", "leather", "metal", "glow") };
    ($hero:literal, $a:literal, $b:literal, $c:literal, $d:literal, $e:literal) => {
        [
            include_bytes!(concat!("hero/", $hero, "/hero.json")), include_bytes!(concat!("hero/", $hero, "/shape.glb")), include_bytes!(concat!("hero/", $hero, "/moves.glb")),
            files!($hero, $a; "-area.webp"), files!($hero, $a; "-paint.webp"), files!($hero, $a; "-fine.webp"),
            files!($hero, $b; "-area.webp"), files!($hero, $b; "-paint.webp"), files!($hero, $b; "-fine.webp"),
            files!($hero, $c; "-area.webp"), files!($hero, $c; "-paint.webp"), files!($hero, $c; "-fine.webp"),
            files!($hero, $d; "-area.webp"), files!($hero, $d; "-paint.webp"), files!($hero, $d; "-fine.webp"),
            files!($hero, $e; "-area.webp"), files!($hero, $e; "-paint.webp"), files!($hero, $e; "-fine.webp"),
        ]
    };
    ($hero:literal, $name:literal; $end:literal) => { include_bytes!(concat!("hero/", $hero, "/", $name, $end)) };
}
const NAMES: [&str; 18] = [
    "hero.json", "shape.glb", "moves.glb", "skin-area.webp", "skin-paint.webp", "skin-fine.webp", "cloth-area.webp", "cloth-paint.webp", "cloth-fine.webp", "leather-area.webp", "leather-paint.webp",
    "leather-fine.webp", "metal-area.webp", "metal-paint.webp", "metal-fine.webp", "glow-area.webp", "glow-paint.webp", "glow-fine.webp",
];
/// The ones that come with the engine.
pub static HEROES: [(&str, Files); 6] = [
    ("lamplighter", files!("lamplighter")),
    ("beekeeper", files!("beekeeper")),
    ("bellfounder", files!("bellfounder")),
    ("ratcatcher", files!("ratcatcher")),
    ("tailor", files!("tailor")),
    ("kite-flyer", files!("kite-flyer")),
];
/// Heroes of a project: a folder for each, with the same files. One with the name of a ready one takes its place.
pub const FOLDER: &str = "heroes";

/// Every hero there is for this project.
pub fn names(project: &Path) -> Vec<String> {
    let own = std::fs::read_dir(project.join(FOLDER)).into_iter().flatten().flatten().filter(|d| d.path().join(NAMES[0]).is_file()).filter_map(|d| d.file_name().into_string().ok());
    let mut all: Vec<String> = HEROES.iter().map(|h| h.0.to_string()).chain(own).collect();
    all.sort();
    all.dedup();
    all
}
/// The colours a hero was painted in.
pub fn palette(name: &str, project: &Path) -> BTreeMap<String, Rgb> {
    Made::read(name, project).map(|m| m.all.palette).unwrap_or_default()
}

/// What `hero.json` says.
#[derive(Deserialize)]
struct Bones {
    /// Colours by the names of the areas.
    palette: BTreeMap<String, Rgb>,
    /// In metres, as it was made.
    height: f32,
    /// How heavy it moves: 1 for a big man, 0 for no weight at all.
    heft: f32,
    /// The box that holds every pose: from the left, below and behind to the right, above and in front.
    room: [[f32; 3]; 2],
    bones: Vec<Joint>,
    springs: Vec<Sway>,
    /// How thick the legs are beside those of the lamplighter, for what hangs around them.
    girth: f32,
    /// Which parts belong to the head, the hat and the back. All others are the body with its clothes.
    slots: BTreeMap<String, Vec<String>>,
    /// Where a hat sits: its middle, and half of the width and of the depth of the head there.
    crown: Crown,
    /// The place on the back where something carried begins.
    rest: [f32; 3],
}
#[derive(Deserialize)]
struct Crown {
    at: [f32; 3],
    size: [f32; 2],
}
#[derive(Deserialize)]
struct Joint {
    name: String,
    parent: Option<String>,
    at: [f32; 3],
}
#[derive(Deserialize)]
struct Sway {
    bones: Vec<String>,
    tip: [f32; 3],
    stiff: f32,
    drag: f32,
    gravity: f32,
    wind: f32,
    radius: f32,
}

/// One hero as it was made: its files, and what the first of them says.
struct Made {
    name: String,
    files: Vec<Cow<'static, [u8]>>,
    all: Bones,
}
impl Made {
    fn read(name: &str, project: &Path) -> Result<Self, String> {
        let name = crate::assets::plain_name(name)?.to_string();
        let own = project.join(FOLDER).join(&name);
        let files: Vec<Cow<[u8]>> = if own.join(NAMES[0]).is_file() {
            NAMES.iter().map(|n| std::fs::read(own.join(n)).map(Cow::Owned).map_err(|e| format!("the hero {name} is damaged: {n}: {e}"))).collect::<Result<_, _>>()?
        } else {
            let made = HEROES.iter().find(|h| h.0 == name).ok_or_else(|| format!("there is no hero called '{name}'. There are: {}", HEROES.iter().map(|h| h.0).collect::<Vec<_>>().join(", ")))?;
            made.1.iter().map(|f| Cow::Borrowed(*f)).collect()
        };
        let all = serde_json::from_slice(&files[0]).map_err(|e| format!("the hero {name} is damaged: {e}"))?;
        Ok(Self { name, files, all })
    }
    fn bone(&self, name: &str) -> Option<&Joint> {
        self.all.bones.iter().find(|b| b.name == name)
    }
    fn at(&self, name: &str) -> Result<Vec3, String> {
        self.bone(name).map(|b| Vec3::from(b.at)).ok_or_else(|| format!("the hero {} is damaged: no bone {name}", self.name))
    }
}

/// How what hangs on one bone gets from where it was made to where it is worn.
#[derive(Clone, Copy)]
struct Fit {
    bone: u16,
    from: Vec3,
    to: Vec3,
    turn: Mat3,
}
impl Fit {
    fn place(&self, p: Vec3) -> Vec3 {
        self.to + self.turn * (p - self.from)
    }
}
const SLOTS: [&str; 4] = ["body", "head", "hat", "back"];

/// Directions that are kept as short whole numbers, or as they are.
fn whole_numbers(p: &gltf::Primitive, what: &gltf::Semantic, blob: &[u8]) -> Option<Vec<Vec4>> {
    use gltf::accessor::{DataType as T, util::Iter};
    let a = p.get(what)?;
    let get = |b: gltf::Buffer| (b.index() == 0).then_some(blob);
    Some(match (a.data_type(), a.dimensions()) {
        (T::I16, gltf::accessor::Dimensions::Vec3) => Iter::<[i16; 3]>::new(a, get)?.map(|v| (I16Vec3::from(v).as_vec3() / 32767.0).extend(0.0)).collect(),
        (T::I8, gltf::accessor::Dimensions::Vec4) => Iter::<[i8; 4]>::new(a, get)?.map(|v| I8Vec4::from(v).as_vec4() / 127.0).collect(),
        (T::F32, gltf::accessor::Dimensions::Vec3) => Iter::<[f32; 3]>::new(a, get)?.map(|v| Vec3::from(v).extend(0.0)).collect(),
        (T::F32, gltf::accessor::Dimensions::Vec4) => Iter::<[f32; 4]>::new(a, get)?.map(Vec4::from).collect(),
        _ => return None,
    })
}

pub fn character(c: &Character, project: &Path) -> Result<Model, String> {
    let want = &c.hero;
    for (what, v) in want.build.all() {
        if !(0.6..=1.6).contains(&v) {
            return Err(format!("{what} in the build of a hero goes from 0.6 to 1.6, not {v}"));
        }
    }
    // Everybody who gives something, each read once.
    let mut made: Vec<Made> = vec![];
    let mut who = |name: &str| -> Result<usize, String> {
        if let Some(i) = made.iter().position(|m| m.name == name) {
            return Ok(i);
        }
        made.push(Made::read(name, project)?);
        Ok(made.len() - 1)
    };
    let other = |o: &Option<String>| o.as_deref().filter(|n| !n.is_empty()).unwrap_or(&want.name).to_string();
    let (body, head, moves) = (who(&want.name)?, who(&other(&want.head))?, who(&other(&want.moves))?);
    let mut maybe = |o: &Option<String>| match other(o).as_str() { "none" => Ok(None), n => who(n).map(Some) };
    let givers = [Some(body), Some(head), maybe(&want.hat)?, maybe(&want.back)?];
    let damaged = |m: &Made, e: &dyn std::fmt::Display| format!("the hero {} is damaged: {e}", m.name);

    // The bones of the body, stretched as wanted.
    let base = &made[body];
    let along = base.at("LeftLowerArm")? - base.at("LeftUpperArm")?;
    let mut bones: Vec<(String, Option<u16>, Vec3)> = vec![];
    let mut turns: Vec<Mat3> = vec![];
    for b in &base.all.bones {
        let parent = match &b.parent {
            Some(p) => Some(bones.iter().position(|o| o.0 == *p).ok_or_else(|| damaged(base, &format!("no bone {p}")))?),
            None => None,
        };
        let at = parent.map_or(Vec3::from(b.at), |p| bones[p].2 + turns[p] * (Vec3::from(b.at) - Vec3::from(base.all.bones[p].at)));
        let mut turn = want.build.stretch(&b.name, b.parent.as_deref(), if b.name.starts_with("Left") { along } else { along * vec3(-1.0, 1.0, 1.0) });
        if turn == Mat3::ZERO {
            turn = parent.map_or(Mat3::IDENTITY, |p| turns[p]);
        }
        bones.push((b.name.clone(), parent.map(|p| p as u16), at));
        turns.push(turn);
    }
    // Longer legs lift everything else, the feet stay on the ground.
    let find = |bones: &[(String, Option<u16>, Vec3)], n: &str| bones.iter().position(|b| b.0 == n);
    let foot = find(&bones, "LeftFoot").ok_or_else(|| damaged(base, &"no feet"))?;
    let up = base.all.bones[foot].at[1] - bones[foot].2.y;
    bones.iter_mut().for_each(|b| b.2.y += up);
    let (neck, chest) = (find(&bones, "Head").ok_or_else(|| damaged(base, &"no head"))?, find(&bones, "Chest").ok_or_else(|| damaged(base, &"no chest"))?);
    let taller = bones[neck].2.y - base.all.bones[neck].at[1];

    let (mut pieces, mut owners): (Vec<Piece>, Vec<(usize, usize)>) = (vec![], vec![]);
    let mut springs = vec![];
    for (slot, giver) in givers.iter().enumerate() {
        let Some(giver) = *giver else { continue };
        let m = &made[giver];
        // How each bone of the giver becomes one of the wearer.
        let whole = match SLOTS[slot] {
            "hat" => {
                let (theirs, mine, h) = (&m.all.crown, &made[head].all.crown, made[head].at("Head")?);
                let (x, z) = (mine.size[0] / theirs.size[0], mine.size[1] / theirs.size[1]);
                Some(Fit { bone: neck as u16, from: theirs.at.into(), to: bones[neck].2 + turns[neck] * (Vec3::from(mine.at) - h), turn: turns[neck] * Mat3::from_diagonal(vec3(x, (x + z) * 0.5, z)) })
            }
            "back" => Some(Fit { bone: chest as u16, from: m.all.rest.into(), to: bones[chest].2 + turns[chest] * (Vec3::from(base.all.rest) - Vec3::from(base.all.bones[chest].at)), turn: Mat3::IDENTITY }),
            _ => None,
        };
        let mut fits: Vec<Option<Fit>> = vec![None; m.all.bones.len()];
        let mut fit = |j: usize, bones: &mut Vec<(String, Option<u16>, Vec3)>| -> Result<Fit, String> {
            // From the bone up to one that the wearer has, and down again.
            let mut way = vec![j];
            while fits[way[way.len() - 1]].is_none() {
                let b = &m.all.bones[way[way.len() - 1]];
                let known = bones.iter().position(|o| o.0 == b.name);
                if let Some(i) = known {
                    fits[way[way.len() - 1]] = Some(whole.map_or(Fit { bone: i as u16, from: b.at.into(), to: bones[i].2, turn: turns[i.min(turns.len() - 1)] }, |w| Fit { bone: i as u16, ..w }));
                } else {
                    let p = b.parent.as_ref().and_then(|p| m.all.bones.iter().position(|o| o.name == *p)).ok_or_else(|| damaged(m, &format!("no bone above {}", b.name)))?;
                    way.push(p);
                }
            }
            for k in (0..way.len() - 1).rev() {
                let (above, b) = (fits[way[k + 1]].unwrap(), &m.all.bones[way[k]]);
                bones.push((b.name.clone(), Some(above.bone), above.place(b.at.into())));
                fits[way[k]] = Some(Fit { bone: bones.len() as u16 - 1, ..above });
            }
            Ok(fits[j].unwrap())
        };
        // Chains of the body are there already, and those that nothing hangs on any more go below.
        let gltf::Gltf { document, blob } = super::packed::open(&m.files[1]).map_err(|e| damaged(m, &e))?;
        let blob = blob.ok_or_else(|| damaged(m, &"no shapes"))?;
        let mut used = vec![false; m.all.bones.len()];
        for p in document.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()) {
            let name = p.material().name().unwrap_or_default().to_string();
            let (cloth, part) = name.split_once('/').unwrap_or((&name, ""));
            let mine = m.all.slots.iter().find(|(_, l)| l.iter().any(|n| n == part)).map_or("body", |(s, _)| s);
            if mine != SLOTS[slot] {
                continue;
            }
            let cloth = CLOTHS.iter().position(|c| cloth == *c).ok_or_else(|| damaged(m, &name))?;
            let material = owners.iter().position(|o| *o == (giver, cloth)).unwrap_or_else(|| {
                owners.push((giver, cloth));
                owners.len() - 1
            });
            let r = p.reader(|b| (b.index() == 0).then_some(&blob[..]));
            let none = || damaged(m, &format!("{name} lacks something"));
            let (joints, weights) = (r.read_joints(0).ok_or_else(none)?.into_u16(), r.read_weights(0).ok_or_else(none)?.into_f32());
            let (at, out, side) = (r.read_positions().ok_or_else(none)?, whole_numbers(&p, &gltf::Semantic::Normals, &blob).ok_or_else(none)?, whole_numbers(&p, &gltf::Semantic::Tangents, &blob).ok_or_else(none)?);
            let mut piece = Piece {
                pos: vec![], normal: vec![], tangent: vec![], shares: vec![],
                uv: r.read_tex_coords(0).ok_or_else(none)?.into_f32().map(Vec2::from).collect(),
                indices: r.read_indices().ok_or_else(none)?.into_u32().collect(),
                name,
                material,
            };
            for ((((p, n), t), j), w) in at.zip(out).zip(side).zip(joints).zip(weights) {
                let (p, n, side, mut q, mut a, mut total, mut share) = (Vec3::from(p), n.truncate(), t.truncate(), Vec3::ZERO, Mat3::ZERO, 0.0, vec![]);
                for (j, w) in j.into_iter().zip(w).filter(|(_, w)| *w > 0.0) {
                    let j = j as usize;
                    if j >= used.len() {
                        return Err(damaged(m, &"a bone too many"));
                    }
                    used[j] = true;
                    let f = fit(j, &mut bones)?;
                    q += f.place(p) * w;
                    a += f.turn * w;
                    total += w;
                    share.push((f.bone, w));
                }
                let a = a * (1.0 / total.max(1e-6));
                let n = (a.inverse().transpose() * n).normalize_or(n);
                let side = a * side;
                piece.pos.push(q / total.max(1e-6));
                piece.normal.push(n);
                piece.tangent.push(((side - n * side.dot(n)).normalize_or(n.any_orthonormal_vector()), t.w < 0.0));
                piece.shares.push(Share::new(share));
            }
            pieces.push(piece);
        }
        for s in &m.all.springs {
            let list: Vec<usize> = s.bones.iter().filter_map(|n| m.all.bones.iter().position(|b| b.name == *n)).collect();
            if !list.iter().any(|j| used[*j]) {
                continue;
            }
            let last = *list.last().unwrap_or(&0);
            let tip = fit(last, &mut bones)?.turn * Vec3::from(s.tip);
            let list = list.into_iter().map(|j| Ok(fit(j, &mut bones)?.bone)).collect::<Result<_, String>>()?;
            springs.push(Spring { bones: list, tip: tip.into(), stiff: s.stiff, drag: s.drag, gravity: s.gravity, wind: s.wind, radius: s.radius, reach: if s.stiff < 25.0 { 0.7 } else { (16.0 / s.stiff).max(0.2) } });
        }
    }
    // Objects keep the size of the model they show, so it is that of a box that holds every pose: a strip without any area from corner to corner.
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    for g in givers.iter().flatten() {
        let [a, b] = made[*g].all.room.map(Vec3::from);
        (low, high) = (low.min(a), high.max(b));
    }
    high.y += taller.max(0.0);
    let p = pieces.first_mut().ok_or_else(|| damaged(&made[body], &"no shapes"))?;
    let n = p.pos.len() as u32;
    p.pos.extend([low, high, high]);
    p.normal.extend([Vec3::Y; 3]);
    p.tangent.extend([(Vec3::X, false); 3]);
    p.uv.extend([Vec2::ZERO; 3]);
    p.shares.extend([(); 3].map(|_| Share::new(vec![(0, 1.0)])));
    p.indices.extend([n, n + 1, n + 2]);

    // Each keeps the colours of whom it comes from, except for those that were asked for.
    let mut palettes = vec![];
    for m in &made {
        let mut palette = [Vec3::splat(0.5); AREAS.len()];
        for (name, color) in m.all.palette.iter().chain(&want.colors) {
            let i = AREAS.iter().position(|a| a == name).ok_or_else(|| format!("heroes have no colour called '{name}'. They are: {}", AREAS.join(", ")))?;
            palette[i] = Vec3::from(color.0.map(|v| v as f32 / 255.0));
        }
        palettes.push(palette);
    }
    let surfaces: Vec<Surface> = std::thread::scope(|s| {
        let work: Vec<_> = owners.iter().map(|&(g, cloth)| {
            let (f, palette) = (&made[g].files[3 + cloth * 3..6 + cloth * 3], &palettes[g]);
            s.spawn(move || paint(CLOTHS[cloth], [&f[0], &f[1], &f[2]], palette))
        }).collect();
        work.into_iter().map(|w| w.join().unwrap_or_else(|_| Err("painting stopped".into()))).collect::<Result<_, _>>()
    })?;
    let base = &made[body].all;
    let raw = Raw {
        rest: bones.iter().map(|(_, parent, at)| Place::new(*at - parent.map_or(Vec3::ZERO, |p| bones[p as usize].2), Quat::IDENTITY, Vec3::ONE)).collect(),
        joints: bones.iter().enumerate().map(|(i, b)| (i as u16, Mat4::from_translation(-b.2))).collect(),
        bones: bones.iter().map(|b| Bone { name: b.0.clone(), parent: b.1 }).collect(),
        skin: true,
        balls: balls(&bones, base.girth * want.build.bulk, want.build.legs),
        springs,
        hinges: vec![],
        cloth: None,
        clips: super::moves::read(&made[moves].files[2], &bones).map_err(|e| damaged(&made[moves], &e))?,
    };
    let recipes = surfaces.iter().map(|s| Recipe { name: s.info.about.clone(), ..Default::default() }).collect();
    let scale = c.height / (base.height + taller);
    let (mut model, _) = build(pieces, recipes, raw, scale)?;
    if let Some(rig) = model.rig.as_mut().and_then(Arc::get_mut) {
        rig.heft = made[moves].all.heft;
    }
    model.centre = low.midpoint(high) * scale;
    model.surfaces = surfaces;
    Ok(model)
}

/// What the tails of a coat stay outside of.
fn balls(bones: &[(String, Option<u16>, Vec3)], girth: f32, legs: f32) -> Vec<Ball> {
    let mut all = vec![];
    for side in ["Left", "Right"] {
        for (bone, far, radius) in [("UpperLeg", 0.10, 0.118), ("UpperLeg", 0.22, 0.112), ("UpperLeg", 0.34, 0.105), ("LowerLeg", 0.02, 0.095), ("LowerLeg", 0.14, 0.085)] {
            if let Some(i) = bones.iter().position(|b| b.0 == format!("{side}{bone}")) {
                all.push(Ball { bone: i as u16, at: [0.0, -far * legs, 0.0], radius: radius * girth });
            }
        }
    }
    all
}

/// What lies in half the size at this corner of a picture, in full size: a square as wide as the picture, soft in between.
fn wide(from: &image::GrayImage, left: u32, top: u32) -> Vec<u8> {
    let (w, n) = (from.width() as usize, from.width() as usize / 2);
    let row = |y: usize| &from.as_raw()[(top as usize + y.min(n - 1)) * w + left as usize..][..n];
    let mut all = Vec::with_capacity(w * w);
    for y in 0..w {
        // Three parts of the nearest and one of the next, in both directions.
        let (near, next) = (row(y / 2), row(if y % 2 == 1 { y / 2 + 1 } else { (y / 2).saturating_sub(1) }));
        let at = |x: usize| near[x] as u32 * 3 + next[x] as u32;
        for x in 0..n {
            let here = at(x) * 3 + 8;
            all.push(((here + at(x.saturating_sub(1))) >> 4) as u8);
            all.push(((here + at((x + 1).min(n - 1))) >> 4) as u8);
        }
    }
    all
}

/// The pictures of one material in the colours of the palette.
fn paint(name: &str, files: [&[u8]; 3], palette: &[Vec3; AREAS.len()]) -> Result<Surface, String> {
    // Side by side, because unpacking them takes most of the time that a hero needs to load. Grey pictures have the same in all three colours.
    let read = |b: &[u8]| -> Result<image::GrayImage, String> {
        let p = image::load_from_memory_with_format(b, image::ImageFormat::WebP).map_err(|e| e.to_string())?.into_rgb8();
        let (w, h) = p.dimensions();
        image::GrayImage::from_raw(w, h, p.as_raw().chunks_exact(3).map(|c| c[1]).collect()).ok_or_else(|| "a picture is damaged".into())
    };
    let [area, coat, fine] = std::thread::scope(|s| files.map(|f| s.spawn(move || read(f))).map(|t| t.join().unwrap_or_else(|_| Err("a picture is damaged".into()))));
    let (area, coat, fine) = (area?, coat?, fine?);
    let (w, h) = area.dimensions();
    if w != h || w % 2 != 0 || coat.dimensions() != (w, h + h / 2) || fine.dimensions() != (w, h * 2 + h / 2) {
        return Err(format!("the pictures of {} differ in size", name));
    }
    let (warm, rough, gaps) = (wide(&coat, 0, h), wide(&coat, w / 2, h), wide(&fine, 0, h * 2));
    let (tone, right, up) = (coat.as_raw(), fine.as_raw(), &fine.as_raw()[(w * h) as usize..]);
    let size = (w * h) as usize;
    let (mut color, mut shape) = (Vec::with_capacity(size * 4), Vec::with_capacity(size * 4));
    let mut light = (name == "glow").then(|| Vec::with_capacity(size * 4));
    // Every tone of a colour is mixed once.
    let mixes: Vec<OnceCell<Vec<[Vec3; 3]>>> = vec![OnceCell::new(); AREAS.len()];
    for i in 0..size {
        let n = (area.as_raw()[i] as usize).min(AREAS.len() - 1);
        let tones = mixes[n].get_or_init(|| (0..=255).map(|t| toned(palette[n], t as f32 / 255.0)).collect());
        let out = weathered(&tones[tone[i] as usize], warm[i] as f32 / 255.0);
        let byte = |v: f32| (v * 255.0 + 0.5) as u8;
        color.extend([byte(out.x), byte(out.y), byte(out.z), 255]);
        // Only a part of the shade in gaps, because the paint already has the rest.
        shape.extend([right[i], up[i], rough[i], 255 - ((255 - gaps[i]) as f32 * 0.30) as u8]);
        if let Some(l) = &mut light {
            l.extend([byte(out.x), byte(out.y), byte(out.z), 0]);
        }
    }
    let picture = |v: Vec<u8>| RgbaImage::from_raw(w, h, v).map(Arc::new);
    let (kind, toon) = match name {
        "skin" => (ToonKind::Skin, Toon { shade: [0.66, 0.48, 0.48], soft: 0.22, edge: 0.06, real: 0.85, rim: 0.55, shine: 0.0, line_width: 0.0, ..Default::default() }),
        "metal" => (ToonKind::Metal, Toon { shade: [0.50, 0.50, 0.60], soft: 0.20, edge: 0.05, real: 0.75, rim: 0.5, shine: 0.55, line_width: 0.0, ..Default::default() }),
        "leather" => (ToonKind::Cloth, Toon { shade: [0.50, 0.47, 0.58], soft: 0.20, edge: 0.05, real: 0.85, rim: 0.5, shine: 0.45, line_width: 0.0, ..Default::default() }),
        _ => (ToonKind::Cloth, Toon { shade: [0.50, 0.50, 0.64], soft: 0.20, edge: 0.05, real: 0.85, rim: 0.6, shine: 0.0, line_width: 0.0, threads: 1100.0, ..Default::default() }),
    };
    let glow = if light.is_some() { 1.5 } else { 0.0 };
    let info = Info { about: name.into(), tile: 1.0, normal_strength: 1.0, glow, toon: Some(Toon { kind, ..toon }), ..Default::default() };
    Ok(Surface { info, color: picture(color), fine: picture(shape), extra: light.and_then(picture), shared: None })
}

/// A colour as a painter mixes it: shade turns cool and rich, light turns warm and pale. With it come slate and rust that are as light as it is.
fn toned(a: Vec3, tone: f32) -> [Vec3; 3] {
    let t = (tone - 0.5) * 2.0;
    let light = vec3(0.3, 0.6, 0.1);
    let c = if t < 0.0 {
        let deep = (a * 0.30 + vec3(0.000, 0.006, 0.022)).lerp(Vec3::splat(a.dot(light)) * 0.3, 0.10);
        a.lerp(deep, (-t).min(1.0))
    } else {
        a.lerp((a * 1.45 + vec3(0.17, 0.14, 0.09)).min(Vec3::ONE), t.min(1.0))
    };
    let lum = c.dot(light);
    let as_light = |way: Vec3| way * (lum / way.dot(light));
    [c, as_light(vec3(0.30, 0.42, 0.44)), as_light(vec3(0.62, 0.27, 0.16))]
}
/// `warm` above one half goes towards rust, below it towards slate.
fn weathered([c, slate, rust]: &[Vec3; 3], warm: f32) -> Vec3 {
    let w = (warm - 0.5) * 2.0;
    c.lerp(if w > 0.0 { *rust } else { *slate }, w.abs().min(1.0) * 0.8).clamp(Vec3::ZERO, Vec3::ONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heroes_can_be_made_in_any_colours() {
        for (name, _) in &HEROES {
            let m = Character::read(&format!(r##"{{"look":"hero","height":1.95,"hero":{{"name":"{}","colors":{{"main":"#802020"}}}}}}"##, name)).unwrap().make().unwrap();
            assert!(m.mesh.indices.len() / 3 < 150_000, "{} triangles", m.mesh.indices.len() / 3);
            assert!((m.centre.y - m.size.y * 0.5).abs() < 0.01);
            let rig = m.rig.as_ref().unwrap();
            for clip in ["Idle", "Walk", "Run", "Jump", "Fall", "Strike"] {
                assert!(rig.clips.iter().any(|c| c.name == clip), "{clip}");
            }
        }
        for wrong in [r#"{"look":"hero","hero":{"name":"nobody"}}"#, r#"{"look":"hero","hero":{"build":{"legs":9}}}"#, r##"{"look":"hero","hero":{"colors":{"wings":"#ffffff"}}}"##] {
            assert!(Character::read(wrong).and_then(|c| c.make()).is_err());
        }
    }

    #[test]
    fn heroes_can_be_mixed_and_stretched() {
        let make = |hero: &str| Character::read(&format!(r#"{{"look":"hero","height":1.9,"hero":{hero}}}"#)).unwrap().make().unwrap();
        let at = |m: &Model, b: &str| {
            let r = m.rig.as_ref().unwrap();
            let pose = crate::rig::Motion::default().standing(r, 1.0);
            r.at(&pose, r.bones.iter().position(|x| x.name == b).unwrap_or_else(|| panic!("{b}"))).w_axis.truncate()
        };
        let plain = make(r#"{"name":"lamplighter"}"#);
        // The hat brings its veil along, and the hive its place on the back, without what was there before.
        let mixed = make(r#"{"name":"lamplighter","head":"beekeeper","hat":"beekeeper","back":"beekeeper","moves":"beekeeper"}"#);
        assert!(at(&mixed, "VeilBack1").y > at(&mixed, "Head").y && at(&mixed, "VeilBack1").z < -0.1);
        let bare = make(r#"{"name":"beekeeper","hat":"none","back":"none"}"#);
        assert!(bare.mesh.indices.len() < make(r#"{"name":"beekeeper"}"#).mesh.indices.len());
        // Longer legs in the same height: the hips are higher, the feet are where they were.
        let long = make(r#"{"name":"lamplighter","build":{"legs":1.2,"shoulders":0.85,"bulk":0.8}}"#);
        assert!(at(&long, "Hips").y > at(&plain, "Hips").y + 0.02);
        assert!((at(&long, "LeftFoot").y - at(&plain, "LeftFoot").y).abs() < 0.04);
        assert!(at(&long, "LeftUpperArm").x < at(&plain, "LeftUpperArm").x - 0.01);
    }
}
