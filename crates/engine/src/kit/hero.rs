//! Painted heroes: figures with strong shapes of their own, sculpted in code by the scripts in `tools/heroes` and shipped inside the engine.
//!
//! Each is a folder in `hero/`: its shape with bones, and for each material three pictures. One tells the areas, which take their colours
//! from a palette, so that every hero can be worn in any colours. One holds the paint: red how light the tone is, green how warm, blue how
//! rough. The last has the fine directions in red and green, and the shade in gaps in blue.

use super::anime;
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
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Feet apart and a hand at the strap. Beside the ways to stand of `character::Stance`.
pub const STEADY: u8 = 7;

/// Parts of the palette, in the order of the pictures of areas.
pub const AREAS: [&str; 16] = ["main", "second", "lining", "scarf", "trousers", "leather", "boots", "skin", "hair", "iron", "brass", "eyes", "pupils", "flame", "lips", "core"];

/// Which hero, and the colours that differ from its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hero {
    pub name: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, Rgb>,
}
impl Default for Hero {
    fn default() -> Self {
        Self { name: HEROES[0].0.into(), colors: BTreeMap::new() }
    }
}
impl Hero {
    pub fn usual(&self) -> bool {
        *self == Self::default()
    }
}

/// The materials, each with its three pictures.
const CLOTHS: [&str; 5] = ["skin", "cloth", "leather", "metal", "glow"];
type Files = [&'static [u8]; 17];
macro_rules! files {
    ($hero:literal) => { files!($hero, "skin", "cloth", "leather", "metal", "glow") };
    ($hero:literal, $a:literal, $b:literal, $c:literal, $d:literal, $e:literal) => {
        [
            include_bytes!(concat!("hero/", $hero, "/hero.json")), include_bytes!(concat!("hero/", $hero, "/shape.glb")),
            files!($hero, $a; "-area.png"), files!($hero, $a; "-paint.jpg"), files!($hero, $a; "-fine.jpg"),
            files!($hero, $b; "-area.png"), files!($hero, $b; "-paint.jpg"), files!($hero, $b; "-fine.jpg"),
            files!($hero, $c; "-area.png"), files!($hero, $c; "-paint.jpg"), files!($hero, $c; "-fine.jpg"),
            files!($hero, $d; "-area.png"), files!($hero, $d; "-paint.jpg"), files!($hero, $d; "-fine.jpg"),
            files!($hero, $e; "-area.png"), files!($hero, $e; "-paint.jpg"), files!($hero, $e; "-fine.jpg"),
        ]
    };
    ($hero:literal, $name:literal; $end:literal) => { include_bytes!(concat!("hero/", $hero, "/", $name, $end)) };
}
const NAMES: [&str; 17] = [
    "hero.json", "shape.glb", "skin-area.png", "skin-paint.jpg", "skin-fine.jpg", "cloth-area.png", "cloth-paint.jpg", "cloth-fine.jpg", "leather-area.png", "leather-paint.jpg",
    "leather-fine.jpg", "metal-area.png", "metal-paint.jpg", "metal-fine.jpg", "glow-area.png", "glow-paint.jpg", "glow-fine.jpg",
];
/// The ones that come with the engine.
const HEROES: [(&str, Files); 1] = [("lamplighter", files!("lamplighter"))];
/// Heroes of a project: a folder for each, with the same files. One with the name of a ready one takes its place.
pub const FOLDER: &str = "heroes";

/// What `hero.json` says.
#[derive(Deserialize)]
struct Bones {
    /// Colours by the names of the areas.
    palette: BTreeMap<String, Rgb>,
    /// In metres, as it was made.
    height: f32,
    /// How it stands: a number of `character::Stance`, or `STEADY`.
    stance: u8,
    /// How much further the hands stay from the hips than those of a usual body, to the side, up and forward, and how much more the arms stand off.
    reach: [f32; 3],
    arms: f32,
    /// The box that holds every pose: from the left, below and behind to the right, above and in front.
    room: [[f32; 3]; 2],
    bones: Vec<Joint>,
    springs: Vec<Sway>,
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

pub fn character(c: &Character, project: &Path) -> Result<Model, String> {
    let name = crate::assets::plain_name(&c.hero.name)?;
    let wrong = |e: &dyn std::fmt::Display| format!("the hero {name} is damaged: {e}");
    let own = project.join(FOLDER).join(name);
    let files: Vec<Cow<[u8]>> = if own.join(NAMES[0]).is_file() {
        NAMES.iter().map(|n| std::fs::read(own.join(n)).map(Cow::Owned).map_err(|e| wrong(&format!("{n}: {e}")))).collect::<Result<_, _>>()?
    } else {
        let made = HEROES.iter().find(|h| h.0 == name).ok_or_else(|| format!("there is no hero called '{name}'. There are: {}", HEROES.iter().map(|h| h.0).collect::<Vec<_>>().join(", ")))?;
        made.1.iter().map(|f| Cow::Borrowed(*f)).collect()
    };
    let all: Bones = serde_json::from_slice(&files[0]).map_err(|e| wrong(&e))?;
    let mut palette = [Vec3::splat(0.5); AREAS.len()];
    for (name, color) in all.palette.iter().chain(&c.hero.colors) {
        let i = AREAS.iter().position(|a| a == name).ok_or_else(|| format!("heroes have no colour called '{name}'. They are: {}", AREAS.join(", ")))?;
        palette[i] = Vec3::from(color.0.map(|v| v as f32 / 255.0));
    }
    let find = |n: &str| all.bones.iter().position(|b| b.name == n).map(|i| i as u16).ok_or_else(|| wrong(&format!("no bone {n}")));
    let mut bones: Vec<(String, Option<u16>, Vec3)> = vec![];
    for b in &all.bones {
        bones.push((b.name.clone(), b.parent.as_deref().map(find).transpose()?, Vec3::from(b.at)));
    }
    let mut springs = vec![];
    for s in &all.springs {
        let list = s.bones.iter().map(|n| find(n)).collect::<Result<_, _>>()?;
        springs.push(Spring { bones: list, tip: s.tip, stiff: s.stiff, drag: s.drag, gravity: s.gravity, wind: s.wind, radius: s.radius, reach: if s.stiff < 25.0 { 0.7 } else { (16.0 / s.stiff).max(0.2) } });
    }

    let mut pieces: Vec<Piece> = vec![];
    let gltf::Gltf { document, blob } = gltf::Gltf::from_slice(&files[1]).map_err(|e| wrong(&e))?;
    let blob = blob.ok_or_else(|| wrong(&"no shapes"))?;
    for p in document.meshes().flat_map(|m| m.primitives().collect::<Vec<_>>()) {
        let name = p.material().name().unwrap_or_default().to_string();
        let material = CLOTHS.iter().position(|c| name.split('/').next() == Some(*c)).ok_or_else(|| wrong(&name))?;
        let r = p.reader(|b| (b.index() == 0).then_some(&blob[..]));
        let none = || wrong(&format!("{name} lacks something"));
        let shares = r.read_joints(0).ok_or_else(none)?.into_u16().zip(r.read_weights(0).ok_or_else(none)?.into_f32());
        pieces.push(Piece {
            pos: r.read_positions().ok_or_else(none)?.map(Vec3::from).collect(),
            normal: r.read_normals().ok_or_else(none)?.map(Vec3::from).collect(),
            tangent: r.read_tangents().ok_or_else(none)?.map(|t| (vec3(t[0], t[1], t[2]), t[3] < 0.0)).collect(),
            uv: r.read_tex_coords(0).ok_or_else(none)?.into_f32().map(Vec2::from).collect(),
            shares: shares.map(|(j, w)| Share::new(j.into_iter().zip(w).collect())).collect(),
            indices: r.read_indices().ok_or_else(none)?.into_u32().collect(),
            name,
            material,
        });
    }
    // Objects keep the size of the model they show, so it is that of a box that holds every pose: a strip without any area from corner to corner.
    let [low, high] = all.room.map(Vec3::from);
    let p = pieces.first_mut().ok_or_else(|| wrong(&"no shapes"))?;
    let n = p.pos.len() as u32;
    p.pos.extend([low, high, high]);
    p.normal.extend([Vec3::Y; 3]);
    p.tangent.extend([(Vec3::X, false); 3]);
    p.uv.extend([Vec2::ZERO; 3]);
    p.shares.extend([(); 3].map(|_| Share::new(vec![(0, 1.0)])));
    p.indices.extend([n, n + 1, n + 2]);

    let surfaces: Vec<Surface> = std::thread::scope(|s| {
        let work: Vec<_> = CLOTHS.iter().zip(files[2..].chunks_exact(3)).map(|(name, f)| s.spawn(move || paint(name, [&f[0], &f[1], &f[2]], &palette))).collect();
        work.into_iter().map(|w| w.join().unwrap_or_else(|_| Err("painting stopped".into()))).collect::<Result<_, _>>()
    }).map_err(|e| wrong(&e))?;
    let raw = Raw {
        rest: bones.iter().map(|(_, parent, at)| Place::new(*at - parent.map_or(Vec3::ZERO, |p| bones[p as usize].2), Quat::IDENTITY, Vec3::ONE)).collect(),
        joints: bones.iter().enumerate().map(|(i, b)| (i as u16, Mat4::from_translation(-b.2))).collect(),
        bones: bones.iter().map(|b| Bone { name: b.0.clone(), parent: b.1 }).collect(),
        skin: true,
        balls: balls(&bones),
        springs,
        clips: anime::movements(bones, (Vec3::from(all.reach), all.arms), all.stance),
    };
    let recipes = surfaces.iter().map(|s| Recipe { name: s.info.about.clone(), ..Default::default() }).collect();
    let scale = c.height / all.height;
    let (mut model, _) = build(pieces, recipes, raw, scale)?;
    model.centre = low.midpoint(high) * scale;
    model.surfaces = surfaces;
    Ok(model)
}

/// What the tails of a coat stay outside of.
fn balls(bones: &[(String, Option<u16>, Vec3)]) -> Vec<Ball> {
    let mut all = vec![];
    for side in ["Left", "Right"] {
        for (bone, far, radius) in [("UpperLeg", 0.10, 0.118), ("UpperLeg", 0.22, 0.112), ("UpperLeg", 0.34, 0.105), ("LowerLeg", 0.02, 0.095), ("LowerLeg", 0.14, 0.085)] {
            if let Some(i) = bones.iter().position(|b| b.0 == format!("{side}{bone}")) {
                all.push(Ball { bone: i as u16, at: [0.0, -far, 0.0], radius });
            }
        }
    }
    all
}

/// The pictures of one material in the colours of the palette.
fn paint(name: &str, files: [&[u8]; 3], palette: &[Vec3; AREAS.len()]) -> Result<Surface, String> {
    use image::ImageFormat::{Jpeg, Png};
    let read = |b: &[u8], f| image::load_from_memory_with_format(b, f).map_err(|e| e.to_string());
    let (area, coat, fine) = (read(files[0], Png)?.to_luma8(), read(files[1], Jpeg)?.to_rgb8(), read(files[2], Jpeg)?.to_rgb8());
    let (w, h) = area.dimensions();
    if coat.dimensions() != (w, h) || fine.dimensions() != (w, h) {
        return Err(format!("the pictures of {} differ in size", name));
    }
    let size = (w * h) as usize;
    let (mut color, mut shape) = (Vec::with_capacity(size * 4), Vec::with_capacity(size * 4));
    let mut light = (name == "glow").then(|| Vec::with_capacity(size * 4));
    for i in 0..size {
        let a = palette[(area.as_raw()[i] as usize).min(AREAS.len() - 1)];
        let p = &coat.as_raw()[i * 3..i * 3 + 3];
        let out = mixed(a, p[0] as f32 / 255.0, p[1] as f32 / 255.0);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        color.extend([byte(out.x), byte(out.y), byte(out.z), 255]);
        let f = &fine.as_raw()[i * 3..i * 3 + 3];
        // Only a part of the shade in gaps, because the paint already has the rest.
        shape.extend([f[0], f[1], p[2], 255 - ((255 - f[2]) as f32 * 0.30) as u8]);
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
    Ok(Surface { info, color: picture(color), fine: picture(shape), extra: light.and_then(picture) })
}

/// A colour as a painter mixes it: shade turns cool and rich, light turns warm and pale, and `warm` above one half goes towards rust, below it towards slate.
fn mixed(a: Vec3, tone: f32, warm: f32) -> Vec3 {
    let t = (tone - 0.5) * 2.0;
    let grey = a.dot(vec3(0.3, 0.6, 0.1));
    let c = if t < 0.0 {
        let deep = (a * 0.30 + vec3(0.000, 0.006, 0.022)).lerp(Vec3::splat(grey) * 0.3, 0.10);
        a.lerp(deep, (-t).min(1.0))
    } else {
        a.lerp((a * 1.45 + vec3(0.17, 0.14, 0.09)).min(Vec3::ONE), t.min(1.0))
    };
    let w = (warm - 0.5) * 2.0;
    let way = if w > 0.0 { vec3(0.62, 0.27, 0.16) } else { vec3(0.30, 0.42, 0.44) };
    // As light as it was.
    let lum = c.dot(vec3(0.3, 0.6, 0.1));
    let way = way * (lum / way.dot(vec3(0.3, 0.6, 0.1)));
    c.lerp(way, w.abs().min(1.0) * 0.8).clamp(Vec3::ZERO, Vec3::ONE)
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
        for wrong in [r#"{"look":"hero","hero":{"name":"nobody"}}"#, r##"{"look":"hero","hero":{"colors":{"wings":"#ffffff"}}}"##] {
            assert!(Character::read(wrong).and_then(|c| c.make()).is_err());
        }
    }
}
