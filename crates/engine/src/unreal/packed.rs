//! Brings in a game that Unreal has packaged: an `.exe` with its archives beside it.

use std::sync::{Arc, RwLock};

use glam::{Mat4, Vec2, Vec3};
use image::RgbaImage;
use railshot_unreal::archive::program_of;
use railshot_unreal::exe::Exe;
use railshot_unreal::level::Level;
use railshot_unreal::mesh::Mesh;
use railshot_unreal::package::Version;
use railshot_unreal::project::{Place, Project};
use railshot_unreal::types;
use railshot_unreal::usmap::Mappings;

use super::make::{Painted, Solid, Source, called, make};
use super::{Made, Order, Progress, place, sizes, turn};
use crate::import::Piece;
use crate::rig::{Bone, Place as BonePlace, Raw, Share};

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

/// More files than this aren't looked through for characters that stand in no level.
const MOST_LOOKED_THROUGH: usize = 20_000;

struct Packed {
    project: RwLock<Project>,
    /// The same model is often wanted several times in a row, with other materials.
    last: Option<(Place, Arc<Mesh>)>,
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
    
    let all = g.levels();
    let mut levels: Vec<String> = all.iter().filter(|l| order.levels.is_empty() || order.levels.iter().any(|n| called(l).eq_ignore_ascii_case(n) || l.eq_ignore_ascii_case(n))).cloned().collect();
    if levels.is_empty() {
        let names: Vec<_> = all.iter().take(40).map(|l| called(l)).collect();
        return Err(format!("there is no such level in this game. It has {}", names.join(", ")));
    }
    levels.sort();
    let mut read: Vec<(String, Level)> = vec![];
    for (i, path) in levels.iter().enumerate() {
        progress.say(format!("Reading the level {}", called(path)), 0.1 + 0.1 * i as f32 / levels.len() as f32)?;
        match g.level(path) {
            Ok(l) => read.push((path.clone(), l)),
            Err(e) => made.notes.push(e),
        }
    }

    let spare = if order.levels.is_empty() { characters(&mut g, &mut made, progress)? } else { vec![] };
    make(&mut Packed { project: RwLock::new(g), last: None }, read, spare, made, order, progress)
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
            progress.say("Looking for characters", 0.2)?;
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

