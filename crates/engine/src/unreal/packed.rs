//! Brings in a game that Unreal has packaged: an `.exe` with its archives beside it.

use std::io::Read;
use std::path::Path;
use std::sync::{Arc, RwLock};

use glam::{Mat4, Vec2, Vec3};
use image::RgbaImage;
use railshot_unreal::archive::program_of;
use railshot_unreal::exe::Exe;
use railshot_unreal::level::Level;
use railshot_unreal::mesh::Mesh;
use railshot_unreal::package::Version;
use railshot_unreal::project::{Place, Project};
use railshot_unreal::types::{self, Declared};
use railshot_unreal::usmap::Mappings;

use super::make::{Painted, Solid, Source, called, make};
use super::code::{self, Code};
use super::{Made, Order, Progress, STOPPED as GIVEN_UP, place, sizes, turn};
use crate::import::Piece;
use crate::rig::{Bone, Place as BonePlace, Raw, Share};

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

/// More files than this aren't looked through for characters that stand in no level.
const MOST_LOOKED_THROUGH: usize = 20_000;

struct Packed {
    project: RwLock<Project>,
    /// The same model is often wanted several times in a row, with other materials.
    last: Option<(Place, Arc<Mesh>)>,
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

fn open(order: &Order, maps: Mappings, version: Option<(u32, u32)>, progress: &Progress) -> Result<Project, String> {
    let (major, minor) = order.version.or(version).ok_or("the version of Unreal can't be told from this game. Say which one it was made with, such as 5.4")?;
    progress.step("Opening the game's files");
    progress.say("Reading what is in them", 0.0)?;
    Project::open(&order.source, order.key.as_deref(), maps, Version(major, minor))
}

/// What the game does, for AI tools, without bringing in its levels and models.
pub fn only_code(order: &Order, progress: &Progress) -> Result<(Code, Vec<String>), String> {
    let Known { maps, version, declared } = known(order, &progress.part(0.0, 0.3))?;
    let mut notes = vec![];
    let mut g = match open(order, maps, version, &progress.part(0.3, 0.35)) {
        Ok(g) => Some(g),
        Err(e) if e == GIVEN_UP => return Err(e),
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

pub fn bring(order: &Order, progress: &Progress) -> Result<Made, String> {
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

    progress.step("Characters");
    let spare = if order.levels.is_empty() { characters(&mut g, &mut made, progress)? } else { vec![] };
    progress.step("Blueprints and tables");
    match code::write(&order.root, &made.game, &order.source, &declared, Some(&mut g), &mut made.notes, &progress.part(0.25, 0.35)) {
        Ok(c) => made.code = Some(c),
        Err(e) if e == GIVEN_UP => return Err(e),
        Err(e) => made.notes.push(format!("The game's code wasn't written out: {e}")),
    }
    make(&mut Packed { project: RwLock::new(g), last: None }, read, spare, made, order, &progress.part(0.35, 1.0))
}

/// Every model with bones that is the game's own, since characters often only appear when a level is played.
fn characters(g: &mut Project, made: &mut Made, progress: &Progress) -> Result<Vec<(Place, bool)>, String> {
    let own: Vec<String> = g.packages().into_iter().filter(|p| !p.starts_with("Engine/") && p.ends_with(".uasset")).collect();
    if own.len() > MOST_LOOKED_THROUGH {
        made.notes.push("The game is so large that only the characters that stand in its levels came across".into());
        return Ok(vec![]);
    }
    let mut out = vec![];
    for (i, path) in own.iter().enumerate() {
        if i % 200 == 0 {
            progress.say(format!("File {} of {}", i + 1, own.len()), 0.18 + 0.07 * i as f32 / own.len() as f32)?;
        }
        let Ok(p) = g.package(path) else { continue };
        out.extend(p.exports.iter().position(|e| p.class(e) == "SkeletalMesh").map(|at| (Place { path: path.clone(), at }, true)));
    }
    Ok(out)
}

const STOPPED: &str = "the work was cut off";

impl Source for Packed {
    fn shape(&mut self, mesh: &Place, bones: bool) -> Result<Solid, String> {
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

