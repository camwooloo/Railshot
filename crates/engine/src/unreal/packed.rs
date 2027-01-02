//! Brings in a game that Unreal has packaged: an `.exe` with its archives beside it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, RwLock};

use glam::{Mat4, Vec2, Vec3};
use image::RgbaImage;
use railshot_unreal::anim::Skeleton;
use railshot_unreal::archive::{self, program_of};
use railshot_unreal::exe::Exe;
use railshot_unreal::level::Level;
use railshot_unreal::mesh::Mesh;
use railshot_unreal::package::Version;
use railshot_unreal::project::{Place, Project};
use railshot_unreal::types::{self, Declared};
use railshot_unreal::usmap::Mappings;

use super::inside::{self, Item, Sort};
use super::make::{Painted, Solid, Source, Spare, called, make};
use super::moves::{USUAL, clip, useful};
use super::code::{self, Code};
use super::{Made, Names, Order, Progress, STOPPED as GIVEN_UP, place, sizes, turn};
use crate::import::Piece;
use crate::rig::{Bone, Clip, Place as BonePlace, Raw, Share};

/// What a game's program tells: the names and settings of its types, and the engine's version.
pub struct Known {
    pub maps: Mappings,
    pub version: Option<(u32, u32)>,
    /// The game's C++ as far as its program tells.
    pub declared: Vec<Declared>,
}

/// Makes the list of types that a `.usmap` file holds, from the game's program alone. The program isn't started.
pub fn learn(source: &Path, progress: &Progress) -> Result<Known, String> {
    progress.step("Reading the game's program");
    progress.say("Opening it", 0.0)?;
    let program = program_of(source)?;
    let wrong = |e: std::io::Error| format!("{} can't be read: {e}", program.display());
    let mut file = std::fs::File::open(&program).map_err(wrong)?;
    let size = file.metadata().map_err(wrong)?.len();
    // Large programs on slow disks take a while, so it goes piece by piece.
    let mut data = Vec::with_capacity(size as usize);
    while file.by_ref().take(8 << 20).read_to_end(&mut data).map_err(wrong)? > 0 {
        progress.say(format!("{} of {} MB", data.len() >> 20, size >> 20), 0.4 * data.len() as f32 / size.max(1) as f32)?;
    }
    let exe = Exe::new(data)?;
    progress.step("Finding its types");
    let found = types::find(&exe, &mut |p| progress.say(format!("{:.0}% of the program", p * 100.0), 0.45 + 0.55 * p))?;
    Ok(Known { maps: found.mappings, version: found.engine, declared: found.declared })
}

#[derive(serde::Serialize)]
pub struct Written {
    pub file: std::path::PathBuf,
    pub types: usize,
    pub properties: usize,
    pub unreal: Option<String>,
}

/// Writes the `.usmap` of a game, for other tools that ask for one. Beside the program if nothing else is said.
pub fn usmap(source: &Path, to: Option<&Path>, progress: &Progress) -> Result<Written, String> {
    let program = program_of(source)?;
    let known = learn(source, &progress.part(0.0, 0.95))?;
    let file = to.map_or_else(|| program.with_extension("usmap"), Into::into);
    progress.step("Saving the usmap");
    progress.say("Saving the usmap", 0.95)?;
    std::fs::write(&file, known.maps.write()).map_err(|e| format!("{} could not be written: {e}", file.display()))?;
    progress.say("Done", 1.0)?;
    Ok(Written { file, types: known.maps.structs.len(), properties: known.maps.properties(), unreal: known.version.map(|v| format!("{}.{}", v.0, v.1)) })
}

/// A whole game brings as many sounds at most. Others can be picked.
const MOST_SOUNDS: usize = 300;

/// An animation and its name.
type Move = (Place, String);

/// A game that is open.
pub struct Packed {
    project: RwLock<Project>,
    /// What is in it, for picking.
    pub items: Arc<Vec<Item>>,
    /// What of the game couldn't be read.
    pub notes: Vec<String>,
    /// The same model is often wanted several times in a row, with other materials.
    last: Option<(Place, Arc<Mesh>)>,
    skeletons: HashMap<Place, Arc<Skeleton>>,
    /// The skeleton of each model with bones that was asked for.
    bodies: HashMap<Place, Option<Place>>,
    /// Every animation that can stand alone, by its skeleton. Found when the first one is needed.
    moves: Option<HashMap<Place, Vec<Move>>>,
    /// Those that the person has picked. Characters without any get the usual ones.
    pub picked: HashMap<Place, Vec<Move>>,
    troubles: BTreeSet<String>,
}

impl Packed {
    fn new(project: Project, items: Vec<Item>) -> Self {
        Self { project: RwLock::new(project), items: Arc::new(items), notes: vec![], last: None, skeletons: HashMap::new(), bodies: HashMap::new(), moves: None, picked: HashMap::new(), troubles: BTreeSet::new() }
    }
    pub fn project(&mut self) -> Result<&mut Project, String> {
        self.project.get_mut().map_err(|_| STOPPED.into())
    }

    fn skeleton(&mut self, at: &Place) -> Result<Arc<Skeleton>, String> {
        if let Some(s) = self.skeletons.get(at) {
            return Ok(s.clone());
        }
        let g = self.project()?;
        let p = g.package(&at.path)?;
        let s = Arc::new(g.skeleton(&p, at.at)?);
        self.skeletons.insert(at.clone(), s.clone());
        Ok(s)
    }
    /// The skeleton that a model with bones stands on.
    pub fn bones_of(&mut self, mesh: &Place) -> Option<Place> {
        if let Some(s) = self.bodies.get(mesh) {
            return s.clone();
        }
        let g = self.project().ok()?;
        let s = g.package(&mesh.path).and_then(|p| g.skeleton_of(&p, mesh.at)).ok().flatten();
        self.bodies.insert(mesh.clone(), s.clone());
        s
    }
    /// The first model that stands on this skeleton.
    pub fn body_for(&mut self, skeleton: &Place) -> Option<Place> {
        let items = self.items.clone();
        items.iter().filter(|i| i.kind == Sort::Character).find(|i| self.bones_of(&i.place).as_ref() == Some(skeleton)).map(|i| i.place.clone())
    }
    /// What an animation is made for. One that only changes others can't stand alone.
    pub fn about(&mut self, animation: &Place) -> Result<Place, String> {
        let g = self.project()?;
        let p = g.package(&animation.path)?;
        let a = g.about_movement(&p, animation.at)?;
        if a.added {
            return Err("it only changes other animations a little, such as aiming higher, and Railshot can't mix such ones yet".into());
        }
        a.skeleton.ok_or_else(|| "its skeleton isn't in this game".into())
    }
    fn find_moves(&mut self, progress: &Progress) -> Result<(), String> {
        if self.moves.is_some() {
            return Ok(());
        }
        let items = self.items.clone();
        let all: Vec<&Item> = items.iter().filter(|i| i.kind == Sort::Animation).collect();
        let mut out: HashMap<Place, Vec<Move>> = HashMap::new();
        for (i, a) in all.iter().enumerate() {
            if i % 20 == 0 {
                progress.say(format!("Animation {} of {}", i + 1, all.len()), i as f32 / all.len() as f32)?;
            }
            if let Ok(s) = self.about(&a.place) {
                out.entry(s).or_default().push((a.place.clone(), a.name.clone()));
            }
        }
        self.moves = Some(out);
        Ok(())
    }
    /// The animations that a model with bones gets.
    fn clips(&mut self, mesh: &Place, raw: &Raw) -> Vec<Clip> {
        let Some(bones) = self.bones_of(mesh) else { return vec![] };
        let wanted = match self.picked.get(&bones) {
            Some(p) => p.clone(),
            None => {
                let _ = self.find_moves(&Progress::default());
                let Some(all) = self.moves.as_ref().and_then(|m| m.get(&bones)) else { return vec![] };
                let order = useful(&all.iter().map(|m| &*m.1).collect::<Vec<_>>());
                if order.len() > USUAL {
                    let note = format!("{} has {} animations, and the {USUAL} that are needed most came along. Pick others by looking inside the game", called(&mesh.path), order.len());
                    self.troubles.insert(note);
                }
                order.into_iter().take(USUAL).map(|i| all[i].clone()).collect()
            }
        };
        let Ok(s) = self.skeleton(&bones) else { return vec![] };
        let mut out = vec![];
        for (at, name) in wanted {
            let read = self.project().and_then(|g| g.package(&at.path).and_then(|p| g.movement(&p, at.at, &s)));
            match read.map(|m| clip(&name, &m, &s, raw)) {
                Ok(Some(c)) => out.push(c),
                Ok(None) => drop(self.troubles.insert(format!("The animation {name} moves none of the bones of {}", called(&mesh.path)))),
                Err(e) => drop(self.troubles.insert(format!("The animation {name}: {e}"))),
            }
        }
        out
    }
    /// A model without its animations.
    pub fn shape_alone(&mut self, mesh: &Place, bones: bool) -> Result<Solid, String> {
        let m = match &self.last {
            Some((p, m)) if p == mesh => m.clone(),
            _ => {
                let g = self.project.get_mut().map_err(|_| STOPPED)?;
                let p = g.package(&mesh.path)?;
                Arc::new(if bones { g.skeletal_mesh(&p, mesh.at) } else { g.static_mesh(&p, mesh.at) }?)
            }
        };
        self.last = Some((mesh.clone(), m.clone()));
        Ok(Solid { pieces: pieces(&m), slots: m.materials.clone(), raw: skeleton(&m) })
    }
    /// A sound as a file: its ending and its bytes.
    pub fn sound(&mut self, at: &Place) -> Result<(&'static str, Vec<u8>), String> {
        let g = self.project()?;
        let p = g.package(&at.path)?;
        Ok(g.sound(&p, at.at)?.file())
    }
}

/// What the program tells, with the usmap that the person has, if they have one.
fn known(order: &Order, progress: &Progress) -> Result<Known, String> {
    let Some(f) = &order.usmap else { return learn(&order.source, progress) };
    let data = std::fs::read(f).map_err(|e| format!("{} can't be read: {e}", f.display()))?;
    let maps = Mappings::read(&data)?;
    match learn(&order.source, progress) {
        Ok(k) => Ok(Known { maps, ..k }),
        Err(e) if e == GIVEN_UP => Err(e),
        // A program that can't be read is what people have a usmap for.
        Err(_) => Ok(Known { maps, version: None, declared: vec![] }),
    }
}

/// Whether this is about the key of a game, so that the page asks for it.
pub fn locked(e: &str) -> bool {
    [archive::NEEDS_KEY, archive::WRONG_KEY, archive::BAD_KEY].contains(&e)
}

fn open(order: &Order, maps: Mappings, version: Option<(u32, u32)>, progress: &Progress) -> Result<Project, String> {
    let (major, minor) = order.version.or(version).ok_or("Railshot can't read this game's program, as is usual for games that are protected. This page doesn't open protected games")?;
    progress.step("Opening the game's files");
    progress.say("Reading what is in them", 0.0)?;
    Project::open(&order.source, order.key.as_deref(), maps, Version(major, minor)).map_err(|e| {
        // A program that doesn't even tell its version has a protection of its own. No key is asked for then.
        if locked(&e) && version.is_none() { archive::PROTECTED.into() } else { e }
    })
}

/// What the game does, for AI tools, without bringing in its levels and models.
pub fn only_code(order: &Order, progress: &Progress) -> Result<(Code, Vec<String>), String> {
    let Known { maps, version, declared } = known(order, &progress.part(0.0, 0.3))?;
    let mut notes = vec![];
    let mut g = match open(order, maps, version, &progress.part(0.3, 0.35)) {
        Ok(g) => Some(g),
        Err(e) if e == GIVEN_UP || locked(&e) => return Err(e),
        Err(e) => {
            notes.push(format!("Only the C++ types are there, without Blueprints and tables: {e}"));
            None
        }
    };
    let game = g.as_ref().map(|g| g.game.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| order.source.file_stem().map(|s| s.to_string_lossy().into()).unwrap_or_default());
    progress.step("Blueprints and tables");
    let code = code::write(&order.root, &game, &order.source, &declared, g.as_mut(), &mut notes, &progress.part(0.35, 1.0))?;
    if code.types + code.blueprints + code.data == 0 && code.source.is_none() {
        return Err(notes.pop().unwrap_or_else(|| "this game has no Blueprints, no tables and no C++ of its own".into()));
    }
    progress.say("Done", 1.0)?;
    Ok((code, notes))
}

/// Opens a game and finds out what is in it.
pub fn look_into(order: &Order, progress: &Progress) -> Result<Packed, String> {
    let Known { maps, version, .. } = known(order, &progress.part(0.0, 0.55))?;
    let g = open(order, maps, version, &progress.part(0.55, 0.6))?;
    progress.step("Finding what is in them");
    let found = inside::list(&g, &progress.part(0.6, 1.0))?;
    let notes = found.notes(&g.game.troubles, (g.version.0, g.version.1));
    progress.log(format!("game: {}, unreal {}.{}\n{}{}", g.game.name, g.version.0, g.version.1, found.report(), notes.iter().map(|n| format!("note: {n}\n")).collect::<String>()));
    if found.items.is_empty() {
        return Err(format!("there are no models, materials, pictures, animations or sounds in this game that Railshot can read. {}", notes.join(". ")));
    }
    Ok(Packed { notes, ..Packed::new(g, found.items) })
}

/// Brings in only some things of a game, by their places in `items`.
pub fn take(g: &mut Packed, chosen: &[usize], order: &Order, progress: &Progress) -> Result<Made, String> {
    let game = g.project()?.game.name.clone();
    let mut made = Made { game: game.clone(), ..Default::default() };
    let items = g.items.clone();
    let of = |k: Sort| chosen.iter().filter_map(|i| items.get(*i)).filter(move |i| i.kind == k);
    progress.step("Animations");
    progress.say("Finding who they belong to", 0.0)?;
    let mut people: Vec<Place> = of(Sort::Character).map(|i| i.place.clone()).collect();
    (g.picked, g.troubles) = (HashMap::new(), BTreeSet::new());
    for a in of(Sort::Animation) {
        match g.about(&a.place) {
            Ok(s) => g.picked.entry(s).or_default().push((a.place.clone(), a.name.clone())),
            Err(e) => made.notes.push(format!("The animation {}: {e}", a.name)),
        }
    }
    let mut kinds: Vec<Place> = g.picked.keys().cloned().collect();
    kinds.sort();
    for s in kinds {
        if people.iter().any(|m| g.bones_of(m).as_ref() == Some(&s)) {
            continue;
        }
        match g.body_for(&s) {
            Some(m) => {
                made.notes.push(format!("The animations came with the character {}, because they need somebody to move", called(&m.path)));
                people.push(m);
            }
            None => made.notes.push(format!("No character in this game has the skeleton {}, so its animations stayed there", called(&s.path))),
        }
    }
    let spare = Spare {
        models: of(Sort::Model).map(|i| (i.place.clone(), false)).chain(people.into_iter().map(|p| (p, true))).collect(),
        materials: of(Sort::Material).map(|i| i.place.clone()).collect(),
    };
    if !spare.models.is_empty() || !spare.materials.is_empty() {
        let done = make(g, vec![], spare, made, order, &progress.part(0.05, 0.85));
        g.picked.clear();
        made = done?;
    }
    progress.step("Pictures and sounds");
    let pictures: Vec<&Item> = of(Sort::Picture).collect();
    let mut names = Names::open(&order.root, &game, "pictures");
    let folder = order.root.join("pictures");
    for (i, x) in pictures.iter().enumerate() {
        progress.say(format!("Picture {} of {}: {}", i + 1, pictures.len(), x.name), 0.85 + 0.07 * i as f32 / pictures.len() as f32)?;
        let file = folder.join(format!("{}.png", names.of(&game, &x.name, &x.id)));
        let done = g.picture(&x.place, order.picture).and_then(|p| std::fs::create_dir_all(&folder).map_err(|e| e.to_string()).and_then(|()| p.save(&file).map_err(|e| e.to_string())));
        match done {
            Ok(()) => made.pictures += 1,
            Err(e) => made.notes.push(format!("The picture {}: {e}", x.name)),
        }
    }
    names.keep(&order.root, &game, "pictures")?;
    sounds(g, &of(Sort::Sound).collect::<Vec<_>>(), &mut made, order, &progress.part(0.92, 1.0))?;
    progress.say("Done", 1.0)?;
    Ok(made)
}

fn sounds(g: &mut Packed, all: &[&Item], made: &mut Made, order: &Order, progress: &Progress) -> Result<(), String> {
    let mut names = Names::open(&order.root, &made.game, "sounds");
    let folder = order.root.join("sounds");
    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    for (i, x) in all.iter().enumerate() {
        progress.say(format!("Sound {} of {}: {}", i + 1, all.len(), x.name), i as f32 / all.len() as f32)?;
        let name = names.of(&made.game, &x.name, &x.id);
        let done = g.sound(&x.place).and_then(|(ending, data)| std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join(format!("{name}.{ending}")), data)).map_err(|e| e.to_string()));
        match done {
            Ok(()) => made.sounds += 1,
            Err(e) => *missing.entry(e).or_default() += 1,
        }
    }
    made.notes.extend(missing.into_iter().map(|(e, n)| format!("{n} sounds couldn't be read: {e}")));
    names.keep(&order.root, &made.game, "sounds")
}

pub fn bring(order: &Order, progress: &Progress) -> Result<Made, String> {
    if !order.assets.is_empty() {
        let mut g = look_into(order, &progress.part(0.0, 0.4))?;
        let chosen = inside::numbers(&g.items, &order.assets)?;
        return take(&mut g, &chosen, order, &progress.part(0.4, 1.0));
    }
    let Known { maps, version, declared } = known(order, &progress.part(0.0, 0.08))?;
    let mut g = open(order, maps, version, &progress.part(0.08, 0.1))?;
    let mut made = Made { game: g.game.name.clone(), notes: g.game.troubles.clone(), ..Default::default() };

    progress.step("Levels");
    let all = g.levels();
    let mut levels: Vec<String> = all.iter().filter(|l| order.levels.is_empty() || order.levels.iter().any(|n| called(l).eq_ignore_ascii_case(n) || l.eq_ignore_ascii_case(n))).cloned().collect();
    if levels.is_empty() {
        let names: Vec<_> = all.iter().take(40).map(|l| called(l)).collect();
        return Err(format!("there is no such level in this game. It has {}", names.join(", ")));
    }
    levels.sort();
    let mut read: Vec<(String, Level)> = vec![];
    for (i, path) in levels.iter().enumerate() {
        progress.say(format!("Reading the level {}", called(path)), 0.1 + 0.08 * i as f32 / levels.len() as f32)?;
        match g.level(path) {
            Ok(l) => read.push((path.clone(), l)),
            Err(e) => made.notes.push(e),
        }
    }

    progress.step("Blueprints and tables");
    match code::write(&order.root, &made.game, &order.source, &declared, Some(&mut g), &mut made.notes, &progress.part(0.18, 0.28)) {
        Ok(c) => made.code = Some(c),
        Err(e) if e == GIVEN_UP => return Err(e),
        Err(e) => made.notes.push(format!("The game's code wasn't written out: {e}")),
    }
    // Every model with bones that is the game's own, since characters often only appear when a level is played.
    progress.step("Characters, animations and sounds");
    let found = inside::list(&g, &progress.part(0.28, 0.32))?;
    made.notes.extend(found.notes(&g.game.troubles, (g.version.0, g.version.1)));
    let mut g = Packed::new(g, found.items);
    let items = g.items.clone();
    let of = |k: Sort| items.iter().filter(move |i| i.kind == k);
    let models = if order.levels.is_empty() { of(Sort::Character).map(|i| (i.place.clone(), true)).collect() } else { vec![] };
    g.find_moves(&progress.part(0.32, 0.35))?;
    let mut made = make(&mut g, read, Spare { models, ..Default::default() }, made, order, &progress.part(0.35, 0.95))?;
    if order.levels.is_empty() {
        progress.step("Sounds");
        let all: Vec<&Item> = of(Sort::Sound).collect();
        sounds(&mut g, &all[..all.len().min(MOST_SOUNDS)], &mut made, order, &progress.part(0.95, 1.0))?;
        if all.len() > MOST_SOUNDS {
            made.notes.push(format!("The game has {} sounds, and the first {MOST_SOUNDS} came along. Pick others by looking inside the game", all.len()));
        }
    }
    progress.say("Done", 1.0)?;
    Ok(made)
}

const STOPPED: &str = "the work was cut off";

impl Source for Packed {
    fn shape(&mut self, mesh: &Place, bones: bool) -> Result<Solid, String> {
        let mut shape = self.shape_alone(mesh, bones)?;
        if bones && !shape.raw.bones.is_empty() {
            shape.raw.clips = self.clips(mesh, &shape.raw);
        }
        Ok(shape)
    }
    fn troubles(&mut self) -> Vec<String> {
        let all = std::mem::take(&mut self.troubles);
        let more = all.len().saturating_sub(8);
        all.into_iter().take(8).chain((more > 0).then(|| format!("{more} more such notes about animations"))).collect()
    }
    fn look(&mut self, material: &Place) -> Result<Painted, String> {
        let g = self.project.get_mut().map_err(|_| STOPPED)?;
        let p = g.package(&material.path)?;
        let m = g.material(&p, material.at)?;
        let look = g.look(&m);
        Ok((m.name, look, m.both_sides))
    }
    fn picture(&self, at: &Place, most: u32) -> Result<RgbaImage, String> {
        // Finding a picture takes a moment, and unpacking it is the work that many can do at once.
        let (p, t) = {
            let mut g = self.project.write().map_err(|_| STOPPED)?;
            let p = g.package(&at.path)?;
            let t = g.texture(&p, at.at)?;
            (p, t)
        };
        let pic = self.project.read().map_err(|_| STOPPED)?.picture(&p, &t, most)?;
        RgbaImage::from_raw(pic.width, pic.height, pic.dots).ok_or_else(|| "it is damaged".into())
    }
}

/// The triangles of a model in our measures.
fn pieces(m: &Mesh) -> Vec<Piece> {
    let way = |v: &[f32]| Vec3::new(v[0], v[2], v[1]);
    let pos: Vec<Vec3> = m.positions.iter().map(|v| way(v) * 0.01).collect();
    let normal: Vec<Vec3> = m.normals.iter().map(|v| way(v).normalize_or(Vec3::Y)).collect();
    let tangent: Vec<(Vec3, bool)> = m.tangents.iter().map(|v| (way(v).normalize_or_zero(), v[3] < 0.0)).collect();
    let uv: Vec<Vec2> = m.uvs.iter().map(|v| Vec2::from(*v)).collect();
    let shares: Vec<Share> = m.weights.iter().map(|w| Share::new(w.clone())).collect();
    m.sections.iter().filter(|s| s.triangles > 0).map(|s| Piece {
        name: String::new(),
        material: s.material,
        pos: pos.clone(),
        normal: normal.clone(),
        uv: uv.clone(),
        tangent: tangent.clone(),
        indices: m.indices[s.first..s.first + s.triangles * 3].to_vec(),
        shares: shares.clone(),
    }).collect()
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

