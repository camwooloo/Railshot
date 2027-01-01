//! Brings in a game that Unreal has packaged: an `.exe` with its archives beside it.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};
use std::sync::atomic::{AtomicUsize, Ordering};

use glam::{Mat4, Quat, Vec2, Vec3};
use image::RgbaImage;
use railshot_unreal::archive::program_of;
use railshot_unreal::exe::Exe;
use railshot_unreal::level::{Lamp as TheirLamp, LampKind, Level};
use railshot_unreal::material::Look;
use railshot_unreal::mesh::Mesh;
use railshot_unreal::package::Version;
use railshot_unreal::project::{Place, Project};
use railshot_unreal::types;
use railshot_unreal::usmap::Mappings;

use super::{Lamp, Made, Names, Order, Progress, angles, keep, light, place, sizes, turn, upright};
use crate::import::{Piece, build};
use crate::rig::{Bone, Place as BonePlace, Raw, Share};
use crate::scene::{Object, Rgb, Scene, Shape};
use crate::surface::{Channel, Recipe, Surface};

/// What a game's program tells: the names and settings of its types, and the engine's version.
pub struct Known {
    pub maps: Mappings,
    pub version: Option<(u32, u32)>,
}

/// Makes the list of types that a `.usmap` file holds, from the game's program alone. The program isn't started.
pub fn learn(source: &std::path::Path, progress: &Progress) -> Result<Known, String> {
    progress.say("Looking for the game's types in its program", 0.02)?;
    let program = program_of(source)?;
    let data = std::fs::read(&program).map_err(|e| format!("{} can't be read: {e}", program.display()))?;
    let exe = Exe::new(data)?;
    let found = types::find(&exe, &mut |_| ())?;
    Ok(Known { maps: found.mappings, version: found.engine })
}

#[derive(serde::Serialize)]
pub struct Written {
    pub file: std::path::PathBuf,
    pub types: usize,
    pub properties: usize,
    pub unreal: Option<String>,
}

/// Writes the `.usmap` of a game, for other tools that ask for one. Beside the program if nothing else is said.
pub fn usmap(source: &std::path::Path, to: Option<&std::path::Path>, progress: &Progress) -> Result<Written, String> {
    let program = program_of(source)?;
    let known = learn(source, progress)?;
    let file = to.map_or_else(|| program.with_extension("usmap"), Into::into);
    progress.say("Saving the usmap", 0.95)?;
    std::fs::write(&file, known.maps.write()).map_err(|e| format!("{} could not be written: {e}", file.display()))?;
    progress.say("Done", 1.0)?;
    Ok(Written { file, types: known.maps.structs.len(), properties: known.maps.properties(), unreal: known.version.map(|v| format!("{}.{}", v.0, v.1)) })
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

pub fn bring(order: &Order, progress: &Progress) -> Result<Made, String> {
    let known = match &order.usmap {
        Some(f) => {
            let data = std::fs::read(f).map_err(|e| format!("{} can't be read: {e}", f.display()))?;
            let version = match order.version {
                Some(v) => Some(v),
                None => learn(&order.source, progress).ok().and_then(|k| k.version),
            };
            Known { maps: Mappings::read(&data)?, version }
        }
        None => learn(&order.source, progress)?,
    };
    let (major, minor) = order.version.or(known.version).ok_or("the version of Unreal can't be told from this game. Say which one it was made with, such as 5.4")?;
    progress.say("Opening the game's files", 0.08)?;
    let mut g = Project::open(&order.source, order.key.as_deref(), known.maps, Version(major, minor))?;
    let mut made = Made { game: g.game.name.clone(), notes: g.game.troubles.clone(), ..Default::default() };
    let game = made.game.clone();

    let simple = |p: &str| p.rsplit('/').next().unwrap_or(p).trim_end_matches(".umap").to_string();
    let all = g.levels();
    let mut levels: Vec<String> = all.iter().filter(|l| order.levels.is_empty() || order.levels.iter().any(|n| simple(l).eq_ignore_ascii_case(n) || l.eq_ignore_ascii_case(n))).cloned().collect();
    if levels.is_empty() {
        let names: Vec<_> = all.iter().take(40).map(|l| simple(l)).collect();
        return Err(format!("there is no such level in this game. It has {}", names.join(", ")));
    }
    levels.sort();
    let mut read: Vec<(String, Level)> = vec![];
    for (i, path) in levels.iter().enumerate() {
        progress.say(format!("Reading the level {}", simple(path)), 0.1 + 0.1 * i as f32 / levels.len() as f32)?;
        match g.level(path) {
            Ok(l) => read.push((path.clone(), l)),
            Err(e) => made.notes.push(e),
        }
    }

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
    let mut painter = Painter { order, game: &game, names: Names::default(), done: HashMap::new(), looks: vec![], see_through: 0 };
    let mut names = Names::default();
    let mut shapes: Vec<(Wanted, String, Vec<Piece>, Vec<String>, Raw)> = vec![];
    let mut ready: HashMap<Wanted, Ready> = HashMap::new();
    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    let mut last: Option<(Place, Arc<Mesh>)> = None;
    let count = wanted.len().max(1);
    for (i, (w, times)) in wanted.into_iter().enumerate() {
        let name = simple(&w.mesh.path).trim_end_matches(".uasset").to_string();
        progress.say(format!("Model {} of {count}: {name}", i + 1), 0.2 + 0.25 * i as f32 / count as f32)?;
        let mesh = match &last {
            Some((p, m)) if *p == w.mesh => m.clone(),
            _ => {
                let p = g.package(&w.mesh.path)?;
                let m = if w.bones { g.skeletal_mesh(&p, w.mesh.at) } else { g.static_mesh(&p, w.mesh.at) };
                match m {
                    Ok(m) => Arc::new(m),
                    Err(e) => {
                        *missing.entry(format!("The model {name}: {e}")).or_default() += times;
                        continue;
                    }
                }
            }
        };
        last = Some((w.mesh.clone(), mesh.clone()));
        let source = format!("{}:{}:{:?}:{}", w.mesh.path, w.mesh.at, w.materials, w.mirrored);
        let own = names.of(&game, &name, &source);
        let (pieces, materials) = pieces(&mut g, &mut painter, &mesh, &w);
        shapes.push((w, own, pieces, materials, skeleton(&mesh)));
    }

    made.materials = painter.looks.len();
    painter.paint(&RwLock::new(&mut g), progress, &mut made.notes)?;

    // Every model gets its file. Its materials are those of the project, so that many models can share one.
    let folder = order.root.join("models");
    let total = shapes.len().max(1);
    for (i, (w, name, pieces, materials, raw)) in shapes.into_iter().enumerate() {
        progress.say(format!("Saving the model {name}"), 0.85 + 0.13 * i as f32 / total as f32)?;
        let low = pieces.iter().flat_map(|p| p.indices.iter().map(|i| p.pos[*i as usize])).fold(Vec3::INFINITY, Vec3::min);
        let high = pieces.iter().flat_map(|p| p.indices.iter().map(|i| p.pos[*i as usize])).fold(Vec3::NEG_INFINITY, Vec3::max);
        let recipes = materials.iter().map(|m| Recipe { name: m.clone(), ..Default::default() }).collect();
        let made_it = build(pieces, recipes, raw, 1.0).and_then(|(mut model, used)| {
            for p in &mut model.parts {
                p.color = None;
            }
            model.surfaces = used.iter().map(|r| Surface { shared: Some(r.name.as_str().into()), ..Default::default() }).collect();
            let own = folder.join(&name);
            if own.is_dir() && own.join("model.bin").is_file() {
                std::fs::remove_dir_all(&own).map_err(|e| format!("the older model could not be replaced: {e}"))?;
            }
            model.save(&own)?;
            Ok(model.size)
        });
        match made_it {
            Ok(size) => {
                made.models.push(name.clone());
                ready.insert(w, Ready { name, size, centre: (low + high) * 0.5 });
            }
            Err(e) => *missing.entry(format!("The model {name}: {e}")).or_default() += 1,
        }
    }

    for (path, l) in read {
        progress.say(format!("Putting the level {} together", simple(&path)), 0.99)?;
        let mut scene = Scene { name: simple(&path), ..Default::default() };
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
    made.notes.extend(missing.into_iter().take(12).map(|(m, n)| if n > 1 { format!("{m} ({n} times)") } else { m }));
    progress.say("Done", 1.0)?;
    Ok(made)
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

/// The triangles of a model in our measures, one piece for each material, and the names of those materials.
fn pieces(g: &mut Project, painter: &mut Painter, m: &Mesh, w: &Wanted) -> (Vec<Piece>, Vec<String>) {
    let side = if w.mirrored { -1.0 } else { 1.0 };
    let way = |v: &[f32]| Vec3::new(v[0] * side, v[2], v[1]);
    let pos: Vec<Vec3> = m.positions.iter().map(|v| way(v) * 0.01).collect();
    let normal: Vec<Vec3> = m.normals.iter().map(|v| way(v).normalize_or(Vec3::Y)).collect();
    let tangent: Vec<(Vec3, bool)> = m.tangents.iter().map(|v| (way(v).normalize_or_zero(), (v[3] < 0.0) != w.mirrored)).collect();
    let uv: Vec<Vec2> = m.uvs.iter().map(|v| Vec2::from(*v)).collect();
    let shares: Vec<Share> = m.weights.iter().map(|w| Share::new(w.clone())).collect();
    let (mut out, mut names, mut repeats) = (vec![], vec![], vec![]);
    for s in m.sections.iter().filter(|s| s.triangles > 0) {
        let own = m.materials.get(s.material).cloned().flatten();
        let used = w.materials.get(s.material).cloned().flatten().or(own);
        let (name, repeat) = painter.name(g, used.as_ref());
        let material = names.iter().position(|n| *n == name).unwrap_or_else(|| {
            names.push(name.clone());
            repeats.push(repeat);
            names.len() - 1
        });
        let mut indices = m.indices[s.first..s.first + s.triangles * 3].to_vec();
        if w.mirrored {
            indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        }
        let uv = match repeats[material] {
            Some(r) => uv.iter().map(|v| *v * r).collect(),
            None => uv.clone(),
        };
        out.push(Piece { name, material, pos: pos.clone(), normal: normal.clone(), uv, tangent: tangent.clone(), indices, shares: shares.clone() });
    }
    (out, names)
}

fn skeleton(m: &Mesh) -> Raw {
    let mut raw = Raw::default();
    if m.bones.is_empty() {
        return raw;
    }
    for b in &m.bones {
        raw.bones.push(Bone { name: b.name.clone(), parent: u16::try_from(b.parent).ok() });
        raw.rest.push(BonePlace::new(place(b.at), turn(b.turn), sizes(b.scale)));
    }
    let world = raw.globals();
    for (i, m) in world.iter().enumerate() {
        let back = m.inverse();
        raw.joint(i, if back.is_finite() { back } else { Mat4::IDENTITY });
    }
    raw.skin = true;
    raw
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
    fn name(&mut self, g: &mut Project, at: Option<&Place>) -> (String, Option<Vec2>) {
        if let Some(n) = self.done.get(&at.cloned()) {
            return n.clone();
        }
        let material = at.and_then(|m| {
            let p = g.package(&m.path).ok()?;
            g.material(&p, m.at).ok()
        });
        let called = material.as_ref().map_or("plain", |m| m.name.as_str()).to_string();
        let look = material.as_ref().map(|m| g.look(m)).unwrap_or_default();
        let name = self.names.of(self.game, &called, &format!("{at:?}"));
        self.see_through += look.see_through as usize;
        let repeat = look.repeat.map(|r| Vec2::new(r[0] as f32, r[1] as f32));
        self.looks.push((name.clone(), called, look, material.is_some_and(|m| m.both_sides)));
        self.done.insert(at.cloned(), (name.clone(), repeat));
        (name, repeat)
    }

    /// Unpacks the pictures, mixes them into what the engine reads, and saves them. Half of the cores work on it.
    fn paint(&self, g: &RwLock<&mut Project>, progress: &Progress, notes: &mut Vec<String>) -> Result<(), String> {
        let next = AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map_or(4, |c| c.get() / 2).clamp(1, 8).min(self.looks.len().max(1));
        let folder = self.order.root.join("materials");
        let work = || -> Result<Vec<String>, String> {
            let mut troubles = vec![];
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((name, called, look, both)) = self.looks.get(i) else { return Ok(troubles) };
                progress.say(format!("Material {} of {}: {called}", i + 1, self.looks.len()), 0.45 + 0.4 * i as f32 / self.looks.len() as f32)?;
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

fn recipe(g: &RwLock<&mut Project>, called: &str, look: &Look, both: bool, most: u32, troubles: &mut Vec<String>) -> Recipe {
    let mut seen: HashMap<Place, Option<Arc<RgbaImage>>> = HashMap::new();
    let mut open = |at: &Place| -> Option<Arc<RgbaImage>> {
        seen.entry(at.clone()).or_insert_with(|| {
            let read = || -> Result<Arc<RgbaImage>, String> {
                // Finding a picture takes a moment, and unpacking it is the work that many can do at once.
                let (p, t) = {
                    let mut g = g.write().map_err(|_| "stopped")?;
                    let p = g.package(&at.path)?;
                    let t = g.texture(&p, at.at)?;
                    (p, t)
                };
                let pic = g.read().map_err(|_| "stopped")?.picture(&p, &t, most)?;
                RgbaImage::from_raw(pic.width, pic.height, pic.dots).map(Arc::new).ok_or_else(|| "it is damaged".into())
            };
            read().map_err(|e| troubles.push(format!("The picture {}: {e}", at.path.rsplit('/').next().unwrap_or(&at.path).trim_end_matches(".uasset")))).ok()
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
