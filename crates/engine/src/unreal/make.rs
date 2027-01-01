//! Turns what was read of an Unreal game or project into the files of a Railshot project.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::{Quat, Vec2, Vec3};
use image::RgbaImage;
use railshot_unreal::level::{Lamp as TheirLamp, LampKind, Level};
use railshot_unreal::material::Look;
use railshot_unreal::project::Place;

use super::{Lamp, Made, Names, Order, Progress, angles, keep, light, place, sizes, turn, upright};
use crate::assets::Model;
use crate::import::{Piece, build};
use crate::rig::Raw;
use crate::scene::{Object, Rgb, Scene, Shape};
use crate::surface::{Channel, Recipe, Surface};

/// A model in our measures. The `material` of its pieces is a place in `slots`.
pub struct Solid {
    pub pieces: Vec<Piece>,
    pub slots: Vec<Option<Place>>,
    pub raw: Raw,
}

/// A material's name, what it looks like, and whether it is seen from both sides.
pub type Painted = (String, Look, bool);

/// Where models, materials and pictures come from.
pub trait Source: Sync {
    fn shape(&mut self, mesh: &Place, bones: bool) -> Result<Solid, String>;
    fn look(&mut self, material: &Place) -> Result<Painted, String>;
    /// Several threads ask for these at once.
    fn picture(&self, at: &Place, most: u32) -> Result<RgbaImage, String>;
    /// What of the models' animations couldn't come along.
    fn troubles(&mut self) -> Vec<String> {
        vec![]
    }
}

/// What is wanted beside the levels.
#[derive(Default)]
pub struct Spare {
    /// Models that stand in no level, and whether each has bones.
    pub models: Vec<(Place, bool)>,
    /// Materials that no model may wear.
    pub materials: Vec<Place>,
}

/// The last part of a path, without its ending.
pub fn called(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split('.').next().unwrap_or(name).to_string()
}

/// A model as it is needed: with these materials, and mirrored or not.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Wanted {
    mesh: Place,
    bones: bool,
    materials: Vec<Option<Place>>,
    mirrored: bool,
}

struct Ready {
    name: String,
    size: Vec3,
    /// Where its middle is, seen from its own origin.
    centre: Vec3,
}

pub fn make(g: &mut dyn Source, mut read: Vec<(String, Level)>, spare: Spare, mut made: Made, order: &Order, progress: &Progress) -> Result<Made, String> {
    let game = made.game.clone();
    // Which models are needed, and with which materials.
    let want = |t: &railshot_unreal::level::Thing| {
        let (_, _, mirrored) = upright(Quat::IDENTITY, sizes(t.spot.scale));
        let materials = if t.materials.iter().all(Option::is_none) { vec![] } else { t.materials.clone() };
        Wanted { mesh: t.mesh.clone(), bones: t.bones, materials, mirrored }
    };
    let mut wanted: BTreeMap<Wanted, usize> = BTreeMap::new();
    for l in read.iter_mut() {
        // Railshot has a sky of its own, and a dome around everything would hide it.
        l.1.things.retain(|t| !sky(&t.class) && !sky(&t.mesh.path) && !sky(&t.name));
    }
    for t in read.iter().flat_map(|l| &l.1.things).filter(|t| t.visible || t.solid) {
        *wanted.entry(want(t)).or_default() += 1;
    }
    // Characters often only come into a level when it is played.
    for (mesh, bones) in spare.models {
        if !wanted.keys().any(|w| w.mesh == mesh) {
            wanted.insert(Wanted { mesh, bones, materials: vec![], mirrored: false }, 1);
        }
    }
    let mut painter = Painter { order, game: &game, names: Names::open(&order.root, &game, "materials"), done: HashMap::new(), looks: vec![], see_through: 0 };
    let mut names = Names::open(&order.root, &game, "models");
    let mut shapes: Vec<(Wanted, String, Vec<Piece>, Vec<String>, Raw)> = vec![];
    let mut ready: HashMap<Wanted, Ready> = HashMap::new();
    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    let count = wanted.len().max(1);
    progress.step("Models");
    for (i, (w, times)) in wanted.into_iter().enumerate() {
        let name = called(&w.mesh.path).trim_end_matches(".uasset").to_string();
        progress.say(format!("Model {} of {count}: {name}", i + 1), 0.3 * i as f32 / count as f32)?;
        let shape = match g.shape(&w.mesh, w.bones) {
            Ok(s) => s,
            Err(e) => {
                *missing.entry(format!("The model {name}: {e}")).or_default() += times;
                continue;
            }
        };
        let source = format!("{}:{}:{:?}:{}", w.mesh.path, w.mesh.at, w.materials, w.mirrored);
        let own = names.of(&game, &name, &source);
        let (pieces, materials, raw) = dress(g, &mut painter, shape, &w);
        shapes.push((w, own, pieces, materials, raw));
    }

    for m in &spare.materials {
        painter.name(g, Some(m));
    }
    painter.names.keep(&order.root, &game, "materials")?;
    names.keep(&order.root, &game, "models")?;
    made.materials = painter.looks.len();
    progress.step("Materials");
    painter.paint(&*g, progress, &mut made.notes)?;

    // Every model gets its file. Its materials are those of the project, so that many models can share one.
    let folder = order.root.join("models");
    let total = shapes.len().max(1);
    progress.step("Saving the models");
    for (i, (w, name, pieces, materials, raw)) in shapes.into_iter().enumerate() {
        progress.say(format!("Saving the model {name}"), 0.8 + 0.17 * i as f32 / total as f32)?;
        let low = pieces.iter().flat_map(|p| p.indices.iter().map(|i| p.pos[*i as usize])).fold(Vec3::INFINITY, Vec3::min);
        let high = pieces.iter().flat_map(|p| p.indices.iter().map(|i| p.pos[*i as usize])).fold(Vec3::NEG_INFINITY, Vec3::max);
        let recipes = materials.iter().map(|m| Recipe { name: m.clone(), ..Default::default() }).collect();
        let made_it = build(pieces, recipes, raw, 1.0).and_then(|(mut model, used)| {
            for p in &mut model.parts {
                p.color = None;
            }
            let moves = model.rig.as_ref().map_or(0, |r| r.names().len());
            model.surfaces = used.iter().map(|r| Surface { shared: Some(r.name.as_str().into()), ..Default::default() }).collect();
            let own = folder.join(&name);
            if own.is_dir() && own.join("model.bin").is_file() {
                // Animations that it was given earlier stay.
                if let (Some(rig), Ok(old)) = (&mut model.rig, Model::open(&own, |_| Some(Surface::default())))
                    && let Some(old) = &old.rig
                {
                    Arc::make_mut(rig).keep_clips(old);
                }
                std::fs::remove_dir_all(&own).map_err(|e| format!("the older model could not be replaced: {e}"))?;
            }
            model.save(&own)?;
            Ok((model.size, moves))
        });
        match made_it {
            Ok((size, moves)) => {
                made.movements += moves;
                made.models.push(name.clone());
                made.names.entry(w.mesh.path.clone()).or_default().push(name.clone());
                ready.insert(w, Ready { name, size, centre: (low + high) * 0.5 });
            }
            Err(e) => *missing.entry(format!("The model {name}: {e}")).or_default() += 1,
        }
    }

    progress.step("Putting the levels together");
    for (path, l) in read {
        progress.say(format!("Putting the level {} together", called(&path)), 0.99)?;
        let mut scene = Scene { name: called(&path), ..Default::default() };
        let mut bounds = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for t in l.things.iter().filter(|t| t.visible || t.solid) {
            let Some(r) = ready.get(&want(t)) else { continue };
            let (own, size, _) = upright(turn(t.spot.turn), sizes(t.spot.scale));
            let at = place(t.spot.at) + own * (size * r.centre);
            let whole = (r.size * size).clamp(Vec3::splat(0.005), Vec3::splat(super::FAR));
            if !at.is_finite() || at.abs().max_element() > super::FAR {
                *missing.entry("Things that are more than 9.9 km from the middle".into()).or_default() += 1;
                continue;
            }
            bounds = (bounds.0.min(at), bounds.1.max(at));
            scene.add(Object {
                name: t.name.clone(),
                shape: Shape::Model,
                model: Some(r.name.clone()),
                position: at.to_array(),
                rotation: angles(own),
                size: whole.to_array(),
                solid: t.solid,
                visible: t.visible,
                dynamic: t.falls,
                ..Default::default()
            });
            made.objects += 1;
        }
        let lamps = l.lamps.iter().map(lamp).collect();
        made.lights += light(&mut scene, lamps, &mut made.notes);
        match l.start {
            Some(s) => {
                // The start point stands in the middle of the player, who is 1.76 m high in Unreal.
                let at = place(s.at) - Vec3::Y * 0.9;
                let ahead = turn(s.turn) * Vec3::X;
                scene.spawn = at.clamp(Vec3::splat(-super::FAR), Vec3::splat(super::FAR)).to_array();
                scene.spawn_yaw = (-ahead.x).atan2(-ahead.z).to_degrees();
            }
            None if bounds.0.is_finite() => scene.spawn = ((bounds.0 + bounds.1) * 0.5).with_y(bounds.1.y + 1.0).to_array(),
            None => {}
        }
        made.notes.extend(l.troubles.into_iter().take(5));
        if !l.left.is_empty() {
            let mut left: Vec<_> = l.left.into_iter().collect();
            left.sort_by_key(|l| std::cmp::Reverse(l.1));
            let more = left.len().saturating_sub(12);
            let text: Vec<_> = left.iter().take(12).map(|(n, c)| if *c > 1 { format!("{c} × {n}") } else { n.clone() }).collect();
            made.notes.push(format!("{}: these parts of the level don't come across: {}{}", scene.name, text.join(", "), if more > 0 { format!(" and {more} more kinds") } else { String::new() }));
        }
        made.scenes.push(keep(&order.root, &super::file_name(&game, &scene.name.clone()), &scene)?);
    }
    if painter.see_through > 0 {
        made.notes.push(format!("{} see-through materials are cut out or dark panes here, since Railshot draws no glass yet", painter.see_through));
    }
    made.notes.extend(g.troubles());
    made.notes.extend(missing.into_iter().take(12).map(|(m, n)| if n > 1 { format!("{m} ({n} times)") } else { m }));
    progress.say("Done", 1.0)?;
    Ok(made)
}

/// A model ready to be drawn, without saving anything.
pub fn show(g: &mut dyn Source, shape: Solid, picture: u32) -> Result<Model, String> {
    let order = Order { picture, ..Order::new(Default::default(), Default::default()) };
    let mut painter = Painter { order: &order, game: "", names: Names::default(), done: HashMap::new(), looks: vec![], see_through: 0 };
    let plain = Wanted { mesh: Place { path: String::new(), at: 0 }, bones: false, materials: vec![], mirrored: false };
    let (pieces, materials, raw) = dress(g, &mut painter, shape, &plain);
    let recipes = materials.iter().map(|m| Recipe { name: m.clone(), ..Default::default() }).collect();
    let (mut model, used) = build(pieces, recipes, raw, 1.0)?;
    for p in &mut model.parts {
        p.color = None;
    }
    let g = &*g;
    let cook = |name: &str| match painter.looks.iter().find(|l| l.0 == name) {
        Some((_, called, look, both)) => recipe(g, called, look, *both, picture, &mut vec![]).cook(),
        None => Surface::default(),
    };
    model.surfaces = std::thread::scope(|t| {
        let all: Vec<_> = used.iter().map(|r| t.spawn(|| cook(&r.name))).collect();
        all.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    Ok(model)
}

/// Whether this is the dome that many Unreal levels draw their sky on.
fn sky(name: &str) -> bool {
    let n: String = name.rsplit('/').next().unwrap_or(name).chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_lowercase();
    ["skysphere", "skydome", "skybox"].iter().any(|s| n.contains(s))
}

fn lamp(l: &TheirLamp) -> Lamp {
    Lamp {
        name: l.name.clone(),
        sun: l.kind == LampKind::Sun,
        cone: matches!(l.kind, LampKind::Spot | LampKind::Panel),
        at: place(l.spot.at),
        way: turn(l.spot.turn) * Vec3::X,
        color: Rgb(l.color.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)),
        strength: l.strength as f32,
        reach: l.reach as f32 * 0.01,
        angle: l.angle as f32,
        shadows: l.shadows,
    }
}

/// Gives a model the materials that are wanted, and mirrors it if it has to be.
fn dress(g: &mut dyn Source, painter: &mut Painter, shape: Solid, w: &Wanted) -> (Vec<Piece>, Vec<String>, Raw) {
    let (mut out, mut names, mut repeats) = (vec![], vec![], vec![]);
    for mut p in shape.pieces {
        let own = shape.slots.get(p.material).cloned().flatten();
        let used = w.materials.get(p.material).cloned().flatten().or(own);
        let (name, repeat) = painter.name(g, used.as_ref());
        p.material = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name.clone());
            repeats.push(repeat);
            names.len() - 1
        });
        p.name = name;
        if let Some(r) = repeats[p.material] {
            p.uv.iter_mut().for_each(|v| *v *= r);
        }
        if w.mirrored {
            p.pos.iter_mut().chain(&mut p.normal).for_each(|v| v.x = -v.x);
            for t in &mut p.tangent {
                *t = (Vec3::new(-t.0.x, t.0.y, t.0.z), !t.1);
            }
            p.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            // Its bones would all have to be turned around too. Mirrored characters are rare enough to stand still.
            p.shares.clear();
        }
        out.push(p);
    }
    (out, names, if w.mirrored { Raw::default() } else { shape.raw })
}

/// Makes the project's materials, each only once.
struct Painter<'a> {
    order: &'a Order,
    game: &'a str,
    names: Names,
    done: HashMap<Option<Place>, (String, Option<Vec2>)>,
    looks: Vec<(String, String, Look, bool)>,
    see_through: usize,
}

impl Painter<'_> {
    fn name(&mut self, g: &mut dyn Source, at: Option<&Place>) -> (String, Option<Vec2>) {
        if let Some(n) = self.done.get(&at.cloned()) {
            return n.clone();
        }
        let (called, look, both) = at.and_then(|m| g.look(m).ok()).unwrap_or_else(|| ("plain".into(), Look::default(), false));
        let name = self.names.of(self.game, &called, &format!("{at:?}"));
        self.see_through += look.see_through as usize;
        let repeat = look.repeat.map(|r| Vec2::new(r[0] as f32, r[1] as f32));
        self.looks.push((name.clone(), called, look, both));
        self.done.insert(at.cloned(), (name.clone(), repeat));
        (name, repeat)
    }

    /// Unpacks the pictures, mixes them into what the engine reads, and saves them. Half of the cores work on it.
    fn paint(&self, g: &dyn Source, progress: &Progress, notes: &mut Vec<String>) -> Result<(), String> {
        let next = AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map_or(4, |c| c.get() / 2).clamp(1, 8).min(self.looks.len().max(1));
        let folder = self.order.root.join("materials");
        let work = || -> Result<Vec<String>, String> {
            let mut troubles = vec![];
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((name, called, look, both)) = self.looks.get(i) else { return Ok(troubles) };
                progress.say(format!("Material {} of {}: {called}", i + 1, self.looks.len()), 0.3 + 0.5 * i as f32 / self.looks.len() as f32)?;
                let mut s = recipe(g, called, look, *both, self.order.picture, &mut troubles).cook();
                s.info.about = called.clone();
                s.save(&folder.join(name))?;
            }
        };
        let all: Vec<Result<Vec<String>, String>> = std::thread::scope(|t| {
            let all: Vec<_> = (0..workers).map(|_| t.spawn(work)).collect();
            all.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a material could not be made".into()))).collect()
        });
        let mut troubles = vec![];
        for a in all {
            troubles.extend(a?);
        }
        troubles.sort();
        troubles.dedup();
        let more = troubles.len().saturating_sub(5);
        notes.extend(troubles.into_iter().take(5));
        if more > 0 {
            notes.push(format!("{more} more pictures could not be read"));
        }
        Ok(())
    }
}

fn recipe(g: &dyn Source, called: &str, look: &Look, both: bool, most: u32, troubles: &mut Vec<String>) -> Recipe {
    let mut seen: HashMap<Place, Option<Arc<RgbaImage>>> = HashMap::new();
    let mut open = |at: &Place| -> Option<Arc<RgbaImage>> {
        seen.entry(at.clone()).or_insert_with(|| {
            g.picture(at, most).map(Arc::new).map_err(|e| troubles.push(format!("The picture {}: {e}", at.path.rsplit('/').next().unwrap_or(&at.path).trim_end_matches(".uasset")))).ok()
        }).clone()
    };
    let color = open_maybe(&look.color_picture, &mut open);
    let mut r = Recipe { name: called.into(), normal: open_maybe(&look.bumps, &mut open), normal_down: true, glow_picture: open_maybe(&look.glow_picture, &mut open), ..Default::default() };
    let [cr, cg, cb] = look.color.unwrap_or(if color.is_some() { [1.0; 3] } else { [0.5; 3] }).map(|v| v.clamp(0.0, 1.0) as f32);
    r.color = [cr, cg, cb, 1.0];
    r.color_picture = color;
    let mut channel = |c: &Option<railshot_unreal::material::Channel>| -> Option<Channel> {
        let c = c.as_ref()?;
        Some(Channel { picture: open(&c.picture)?, channel: c.channel, invert: c.less })
    };
    r.rough_picture = channel(&look.rough_picture);
    r.metal_picture = channel(&look.metal_picture);
    r.shade = channel(&look.shade);
    r.opacity = channel(&look.opacity);
    r.roughness = if r.rough_picture.is_some() { 1.0 } else { look.rough.unwrap_or(0.6) as f32 };
    r.metal = if r.metal_picture.is_some() { 1.0 } else { look.metal.unwrap_or(0.0) as f32 };
    if look.see_through && r.opacity.is_none() {
        // Without real glass, dark panes that shine come closest.
        r.color = [cr * 0.04, cg * 0.04, cb * 0.04, 1.0];
        r.color_picture = None;
        r.roughness = r.roughness.min(0.08);
    }
    r.glow = look.glow.map(|v| v as f32);
    // Alpha often holds something else when a material isn't cut out.
    r.cutout = look.cut.is_some() || look.see_through && r.opacity.is_some();
    r.cutoff = look.cut.unwrap_or(0.5) as f32;
    if !r.cutout && both {
        // Only what is cut out is seen from both sides.
        r.cutout = true;
        r.opacity = r.color_picture.is_some().then(|| Channel { picture: Arc::new(RgbaImage::from_pixel(4, 4, image::Rgba([255; 4]))), channel: 0, invert: false });
    }
    r
}

fn open_maybe(at: &Option<Place>, open: &mut impl FnMut(&Place) -> Option<Arc<RgbaImage>>) -> Option<Arc<RgbaImage>> {
    at.as_ref().and_then(open)
}
