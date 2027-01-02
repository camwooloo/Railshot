//! Things that come from outside: models from 3D Builds and colours from a style guide.

use crate::import;
use crate::mesh::{Mesh, Vertex, tangent_for};
use crate::rig::Rig;
use crate::scene::{Material, Rgb};
use crate::surface::{Surface, files_in, picture_sets, tidy_name};
use base64::Engine as _;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// More than this is refused, so that one wrong file can't stall the engine.
pub const MAX_TRIANGLES: usize = 4_000_000;
const MAX_FILE: u64 = 600_000_000;

#[derive(Clone)]
pub struct Model {
    /// Scaled to fit a cube of one metre, like the basic shapes.
    pub mesh: Mesh,
    /// Real size in metres.
    pub size: Vec3,
    pub parts: Vec<PartInfo>,
    /// The materials that came with it, in the order of the mesh's groups.
    pub surfaces: Vec<Surface>,
    /// Where the middle of the model was in its own measure, for building blocks.
    pub centre: Vec3,
    /// Lamps of a building block, measured from its origin on the ground.
    pub lamps: Vec<crate::kit::Lamp>,
    /// Its bones and animations, if it can move.
    pub rig: Option<Arc<Rig>>,
    /// Set when it is a drawing: flat pictures in layers. `mesh` is then only a stand-in.
    pub drawing: Option<Arc<crate::drawing::Drawing>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartInfo {
    pub name: String,
    pub material: String,
    /// Which of the engine's surfaces it is drawn with.
    pub surface: Material,
    pub color: Option<Rgb>,
    pub triangles: usize,
}

pub(crate) struct Tri {
    pub pos: [Vec3; 3],
    pub normal: [Vec3; 3],
    pub part: u32,
    /// Which way wood and the like runs. Zero leaves it to the direction of the face.
    pub grain: Vec3,
}

#[derive(Deserialize)]
struct Built {
    format: String,
    #[serde(default)]
    up: String,
    bodies: Vec<BuiltBody>,
    shapes: HashMap<String, BuiltShape>,
}
#[derive(Deserialize)]
struct BuiltBody {
    id: String,
    shape: String,
    matrix: [f32; 16],
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    material: Option<String>,
}
#[derive(Deserialize)]
struct BuiltShape {
    positions: String,
    normals: String,
    indices: String,
}

/// Pick the engine surface that looks most like a real material.
pub fn surface_for(material: &str) -> Material {
    let m = material.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| m.contains(w));
    // A coat of paint hides what is below it. The engine's ceramic has tile joints of its own, which would cross those of a model.
    if has(&["paint", "enamel", "lacquer", "powder coat", "powder-coat", "glaze"]) {
        Material::Polymer
    } else if has(&["gold", "brass", "bronze", "copper"]) {
        Material::Gold
    } else if has(&["cast iron", "wrought iron"]) {
        Material::Iron
    } else if has(&["steel", "alumin", "zinc", "titan", "chrom", "nickel", "metal", "6061", "iron"]) {
        Material::Steel
    } else if has(&["wood", "oak", "walnut", "pine", "birch", "maple", "beech", "mdf", "timber", "cork"]) {
        Material::Walnut
    } else if has(&["concrete", "granite", "stone", "brick", "marble"]) {
        Material::Stone
    } else if has(&["ceramic", "porcelain", "glass"]) {
        Material::Ceramic
    } else {
        Material::Polymer
    }
}

pub(crate) fn part_code(surface: Material, color: Option<Rgb>) -> u32 {
    let Rgb([r, g, b]) = color.unwrap_or(Rgb([150, 150, 150]));
    1 << 31 | (surface as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// Marks a triangle on a narrow outer edge. Paint wears off there first.
pub(crate) const WORN: u32 = 1 << 29;
/// The widest bevel, in the millimetres of 3D Builds, that still counts as an edge.
const WIDEST_EDGE: f32 = 32.0;

/// Which triangles lie on narrow bevels, roundings and rims that stick out.
fn outer_edges(points: &[Vec3], normals: &[Vec3], indices: &[usize]) -> Vec<bool> {
    let count = indices.len() / 3;
    let tri = |t: usize| [indices[t * 3], indices[t * 3 + 1], indices[t * 3 + 2]];
    let place = |i: usize| (points[i] * 100.0).round().to_array().map(|v| v as i64);
    let flat: Vec<Vec3> = (0..count)
        .map(|t| {
            let [a, b, c] = tri(t).map(|i| points[i]);
            (b - a).cross(c - a)
        })
        .collect();
    let face = |t: usize| flat[t].normalize_or_zero();
    let curved: Vec<bool> = (0..count).map(|t| tri(t).iter().any(|i| normals[*i].dot(face(t)) < 0.9998)).collect();
    let mut sides: HashMap<[[i64; 3]; 2], Vec<(usize, usize)>> = HashMap::new();
    for t in 0..count {
        for k in 0..3 {
            let (a, b) = (place(tri(t)[k]), place(tri(t)[(k + 1) % 3]));
            sides.entry(if a < b { [a, b] } else { [b, a] }).or_default().push((t, k));
        }
    }
    // Join the triangles that make up one flat or one rounded face.
    let mut group: Vec<usize> = (0..count).collect();
    fn top(group: &mut [usize], mut t: usize) -> usize {
        while group[t] != t {
            group[t] = group[group[t]];
            t = group[t];
        }
        t
    }
    for s in sides.values() {
        let [(a, _), (b, _)] = s[..] else { continue };
        if curved[a] == curved[b] && face(a).dot(face(b)) > if curved[a] { 0.7 } else { 0.9998 } {
            let (a, b) = (top(&mut group, a), top(&mut group, b));
            group[a] = b;
        }
    }
    let group: Vec<usize> = (0..count).map(|t| top(&mut group, t)).collect();
    // Area, length of the rim, and how much of the rim sticks out.
    let mut sums = vec![[0.0f32; 3]; count];
    for t in 0..count {
        sums[group[t]][0] += flat[t].length() * 0.5;
    }
    for s in sides.values() {
        for &(t, k) in s {
            let other = s.iter().find(|(o, _)| group[*o] != group[t]);
            if s.len() > 1 && other.is_none() {
                continue;
            }
            let (a, b) = (points[tri(t)[k]], points[tri(t)[(k + 1) % 3]]);
            let length = a.distance(b);
            sums[group[t]][1] += length;
            if let Some(&(o, j)) = other
                && face(t).dot(points[tri(o)[(j + 2) % 3]] - a) < -1e-3
            {
                sums[group[t]][2] += length;
            }
        }
    }
    group
        .iter()
        .map(|g| {
            let [area, rim, out] = sums[*g];
            area * 2.0 < rim * WIDEST_EDGE && out > rim * 0.7
        })
        .collect()
}

fn floats(text: &str) -> Result<Vec<Vec3>, String> {
    let bytes = base64::prelude::BASE64_STANDARD.decode(text).map_err(|e| format!("damaged shape data: {e}"))?;
    if bytes.len() % 12 != 0 {
        return Err("damaged shape data".into());
    }
    let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(bytes.chunks_exact(12).map(|c| Vec3::new(f(&c[0..4]), f(&c[4..8]), f(&c[8..12]))).collect())
}

/// 3D Builds measures in millimetres with Z up. The engine uses metres with Y up.
fn to_engine(z_up: bool) -> Mat4 {
    let turn = if z_up { Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2) } else { Mat4::IDENTITY };
    Mat4::from_scale(Vec3::splat(0.001)) * turn
}

impl Model {
    /// Names of the faces that it can show.
    pub fn faces(&self) -> Vec<String> {
        match &self.drawing {
            Some(d) => d.faces.clone(),
            None => self.surfaces.iter().find_map(|s| s.info.toon.as_ref().filter(|t| !t.faces.is_empty())).map_or(vec![], |t| t.faces.clone()),
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let show = |e: String| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy());
        let length = std::fs::metadata(path).map_err(|e| show(e.to_string()))?.len();
        if length > MAX_FILE {
            return Err(show("the file is larger than 600 MB".into()));
        }
        let bytes = std::fs::read(path).map_err(|e| show(e.to_string()))?;
        match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
            "json" => Self::from_built(&bytes),
            "stl" => Self::from_stl(&bytes),
            _ => Err("this kind of file can't be imported. Use .glb, .gltf, .fbx, .obj, .stl or a 3D Builds export (.json)".into()),
        }
        .map_err(show)
    }

    pub fn from_built(bytes: &[u8]) -> Result<Self, String> {
        let built: Built = serde_json::from_slice(bytes).map_err(|e| format!("not a 3D Builds export: {e}"))?;
        if built.format != "built 1" {
            return Err(format!("this 3D Builds export has a newer format ('{}') than the engine knows", built.format));
        }
        let engine = to_engine(built.up != "y");
        let mut shapes = HashMap::new();
        for (id, s) in &built.shapes {
            let indices = base64::prelude::BASE64_STANDARD.decode(&s.indices).map_err(|e| format!("damaged shape data: {e}"))?;
            let indices: Vec<usize> =
                indices.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize).collect();
            let (positions, normals) = (floats(&s.positions)?, floats(&s.normals)?);
            if positions.len() != normals.len() || indices.iter().any(|i| *i >= positions.len()) {
                return Err("damaged shape data".into());
            }
            let edges = outer_edges(&positions, &normals, &indices);
            shapes.insert(id.as_str(), (positions, normals, indices, edges));
        }
        let (mut tris, mut parts) = (vec![], vec![]);
        for b in &built.bodies {
            let (p, n, idx, edges) = shapes.get(b.shape.as_str()).ok_or("a part has no shape")?;
            let m = engine * Mat4::from_cols_array(&b.matrix);
            let nm = m.inverse().transpose();
            let material = b.material.clone().unwrap_or_default();
            let name = b.id.rsplit('#').next().unwrap_or(&b.id).to_string();
            // A body whose name says so shines, such as `glow_strip`.
            let shines = name.split('_').any(|w| w.trim_end_matches(|c: char| c.is_ascii_digit() || c == '[' || c == ']').eq_ignore_ascii_case("glow"));
            let surface = if shines { Material::Glowing } else { surface_for(&material) };
            let color = b.color.as_deref().and_then(Rgb::parse);
            let part = part_code(surface, color);
            let flipped = m.determinant() < 0.0;
            if tris.len() + idx.len() / 3 > MAX_TRIANGLES {
                return Err("the model has more than 4 million triangles".into());
            }
            tris.extend(idx.chunks_exact(3).zip(edges).map(|(t, edge)| {
                let t = if flipped { [t[0], t[2], t[1]] } else { [t[0], t[1], t[2]] };
                Tri {
                    pos: t.map(|i| m.transform_point3(p[i])),
                    normal: t.map(|i| nm.transform_vector3(n[i]).normalize_or_zero()),
                    part: if *edge && !shines { part | WORN } else { part },
                    grain: Vec3::ZERO,
                }
            }));
            parts.push(PartInfo { name, material, surface, color, triangles: idx.len() / 3 });
        }
        Self::build(tris, parts)
    }

    pub fn from_stl(bytes: &[u8]) -> Result<Self, String> {
        let engine = to_engine(true);
        let mut points: Vec<Vec3> = vec![];
        let count = bytes.get(80..84).map(|c| u32::from_le_bytes(c.try_into().unwrap()) as usize);
        if let Some(n) = count.filter(|n| n.checked_mul(50).and_then(|v| v.checked_add(84)) == Some(bytes.len())) {
            if n > MAX_TRIANGLES {
                return Err("the model has more than 4 million triangles".into());
            }
            for t in bytes[84..].chunks_exact(50) {
                let f = |i: usize| f32::from_le_bytes(t[i..i + 4].try_into().unwrap());
                points.extend((0..3).map(|v| Vec3::new(f(12 + v * 12), f(16 + v * 12), f(20 + v * 12))));
            }
        } else {
            let text = std::str::from_utf8(bytes).map_err(|_| "not an STL file")?;
            for line in text.lines() {
                if let Some(rest) = line.trim().strip_prefix("vertex") {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                    points.push(<[f32; 3]>::try_from(v).map_err(|_| "a damaged line in the STL file")?.into());
                }
            }
            if points.len() / 3 > MAX_TRIANGLES {
                return Err("the model has more than 4 million triangles".into());
            }
        }
        let part = part_code(Material::Polymer, None);
        let tris: Vec<Tri> = points
            .chunks_exact(3)
            .map(|p| {
                let pos = [0, 1, 2].map(|i| engine.transform_point3(p[i]));
                let n = (pos[1] - pos[0]).cross(pos[2] - pos[0]).normalize_or_zero();
                Tri { pos, normal: [n; 3], part, grain: Vec3::ZERO }
            })
            .collect();
        let info = PartInfo {
            name: "model".into(),
            material: String::new(),
            surface: Material::Polymer,
            color: None,
            triangles: tris.len(),
        };
        Self::build(tris, vec![info])
    }

    pub(crate) fn build(tris: Vec<Tri>, parts: Vec<PartInfo>) -> Result<Self, String> {
        Self::build_with(tris, parts, &[])
    }
    /// `more` are places of other things that belong to the model, so that its size includes them.
    pub(crate) fn build_with(mut tris: Vec<Tri>, parts: Vec<PartInfo>, more: &[Vec3]) -> Result<Self, String> {
        tris.retain(|t| {
            t.pos.iter().all(|p| p.is_finite()) && (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]).length() > 1e-12
        });
        if tris.is_empty() && more.is_empty() {
            return Err("the model has no surfaces".into());
        }
        let points = || tris.iter().flat_map(|t| t.pos).chain(more.iter().copied());
        let low = points().fold(Vec3::INFINITY, Vec3::min);
        let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
        let size = (high - low).max(Vec3::splat(0.005));
        let centre = (low + high) * 0.5;
        let mut mesh = Mesh::default();
        let mut seen: HashMap<[u32; 10], u32> = HashMap::new();
        for t in &tris {
            // Lay the texture over whichever side this face looks towards most.
            let flat = (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]).normalize_or_zero();
            let a = flat.abs();
            let axis = if a.x > a.y && a.x > a.z {
                Vec3::X * flat.x.signum()
            } else if a.y > a.z {
                Vec3::Y * flat.y.signum()
            } else {
                Vec3::Z * flat.z.signum()
            };
            let mut tangent = tangent_for(axis);
            if t.grain.dot(axis.cross(tangent)).abs() > t.grain.dot(tangent).abs() {
                tangent = axis.cross(tangent);
            }
            let bitangent = axis.cross(tangent);
            for (p, n) in t.pos.iter().zip(t.normal) {
                let n = if n == Vec3::ZERO { flat } else { n };
                let local = (*p - centre) / size;
                // Normals are stored for the scaled shape. The shader undoes the scale.
                let normal = (n * size).normalize();
                let key: [u32; 10] = [
                    local.x, local.y, local.z, normal.x, normal.y, normal.z, tangent.x, tangent.y, tangent.z,
                    f32::from_bits(t.part),
                ]
                .map(f32::to_bits);
                let index = *seen.entry(key).or_insert_with(|| {
                    mesh.vertices.push(Vertex {
                        pos: local.to_array(),
                        normal: normal.to_array(),
                        tangent: tangent.to_array(),
                        uv: [local.dot(tangent), local.dot(bitangent)],
                        part: t.part,
                    });
                    mesh.vertices.len() as u32 - 1
                });
                mesh.indices.push(index);
            }
        }
        Ok(Self { mesh, size, parts, surfaces: vec![], centre, lamps: vec![], rig: None, drawing: None })
    }

    /// Write the engine's own copy of a model with pictures: a folder with the shape and its materials.
    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let show = |e: std::io::Error| format!("the model could not be saved: {e}");
        std::fs::create_dir_all(folder).map_err(show)?;
        let names = self.surface_folders();
        let result: Vec<Result<(), String>> = std::thread::scope(|t| {
            let all: Vec<_> = self.surfaces.iter().zip(&names).filter(|(s, _)| s.shared.is_none()).map(|(s, n)| t.spawn(move || s.save(&folder.join(n)))).collect();
            all.into_iter().map(|h| h.join().unwrap_or(Err("the model could not be saved".into()))).collect()
        });
        result.into_iter().collect::<Result<(), _>>()?;
        self.save_shape(&folder.join(OWN_FILE))
    }

    fn save_shape(&self, file: &Path) -> Result<(), String> {
        let head = Head {
            size: self.size.to_array(),
            parts: self.parts.clone(),
            groups: self.mesh.groups.clone(),
            surfaces: self.surface_folders(),
            vertices: self.mesh.vertices.len(),
            indices: self.mesh.indices.len(),
            rig: self.rig.as_ref().map(|r| r.head()),
        };
        let head = serde_json::to_vec(&head).map_err(|e| e.to_string())?;
        let mut out = MAGIC.to_vec();
        out.extend((head.len() as u32).to_le_bytes());
        out.extend(head);
        out.extend_from_slice(bytemuck::cast_slice(&self.mesh.vertices));
        out.extend_from_slice(bytemuck::cast_slice(&self.mesh.indices));
        if let Some(r) = &self.rig {
            out.extend(r.bytes());
        }
        std::fs::write(file, out).map_err(|e| format!("the model could not be saved: {e}"))
    }

    fn surface_folders(&self) -> Vec<String> {
        self.surfaces.iter().enumerate().map(|(i, s)| match &s.shared {
            Some(name) => format!("{SHARED}{name}"),
            None => format!("{i}-{}", tidy_name(&s.info.about)),
        }).collect()
    }

    /// `known` gives materials that other models have loaded already.
    pub fn open(folder: &Path, known: impl Fn(&str) -> Option<Surface> + Sync) -> Result<Self, String> {
        let bytes = std::fs::read(folder.join(OWN_FILE)).map_err(|e| e.to_string())?;
        let damaged = || format!("{}: the model file is damaged. Import it again", folder.file_name().unwrap_or_default().to_string_lossy());
        let rest = bytes.strip_prefix(MAGIC).ok_or_else(damaged)?;
        let (length, rest) = rest.split_first_chunk::<4>().ok_or_else(damaged)?;
        let (head, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or_else(damaged)?;
        let mut head: Head = serde_json::from_slice(head).map_err(|_| damaged())?;
        let vertices = head.vertices.checked_mul(size_of::<Vertex>()).ok_or_else(damaged)?;
        let (vertices, rest) = rest.split_at_checked(vertices).ok_or_else(damaged)?;
        let (indices, rest) = rest.split_at_checked(head.indices.checked_mul(4).ok_or_else(damaged)?).ok_or_else(damaged)?;
        if head.indices > MAX_TRIANGLES * 3 || head.rig.is_none() && !rest.is_empty() {
            return Err(damaged());
        }
        let rig = match head.rig.take() {
            Some(h) => Some(Arc::new(Rig::read(h, rest, head.vertices).ok_or_else(damaged)?)),
            None => None,
        };
        let mesh = Mesh { vertices: bytemuck::pod_collect_to_vec(vertices), indices: bytemuck::pod_collect_to_vec(indices), groups: head.groups, ..Default::default() };
        let groups_fit = mesh.groups.iter().all(|(r, s)| r.start <= r.end && r.end as usize <= mesh.indices.len() && *s < head.surfaces.len());
        if !groups_fit || mesh.indices.iter().any(|i| *i as usize >= mesh.vertices.len()) {
            return Err(damaged());
        }
        for name in &head.surfaces {
            plain_name(name.strip_prefix(SHARED).unwrap_or(name))?;
        }
        let known = &known;
        let surfaces: Vec<Result<Surface, String>> = std::thread::scope(|t| {
            let all: Vec<_> = head.surfaces.iter().map(|n| t.spawn(move || match n.strip_prefix(SHARED) {
                Some(n) => known(n).map_or_else(|| load_shared(folder, n), Ok),
                None => Surface::load(&folder.join(n)),
            })).collect();
            all.into_iter().map(|h| h.join().unwrap_or(Err("a material could not be read".into()))).collect()
        });
        Ok(Self { mesh, size: head.size.into(), parts: head.parts, surfaces: surfaces.into_iter().collect::<Result<_, _>>()?, centre: Vec3::ZERO, lamps: vec![], rig, drawing: None })
    }
}

const OWN_FILE: &str = "model.bin";
/// Before the name of a material that isn't the model's own but one of the project.
const SHARED: char = '@';

/// A material of the project, for a model in this folder.
fn load_shared(model: &Path, name: &str) -> Result<Surface, String> {
    let project = model.parent().and_then(Path::parent).ok_or("the model isn't in a project")?;
    let mut s = Surface::load(&project.join("materials").join(name))?;
    s.shared = Some(name.into());
    Ok(s)
}

/// The project's materials that a saved model uses, from the head of its file.
pub fn shared_materials(model: &Path) -> Vec<String> {
    let read = || -> Option<Vec<String>> {
        use std::io::Read;
        let mut file = std::fs::File::open(model.join(OWN_FILE)).ok()?;
        let mut start = vec![0; MAGIC.len() + 4];
        file.read_exact(&mut start).ok()?;
        let length = u32::from_le_bytes(start.strip_prefix(MAGIC)?.try_into().ok()?);
        let mut head = vec![];
        file.take(length as u64).read_to_end(&mut head).ok()?;
        let head: Head = serde_json::from_slice(&head).ok()?;
        Some(head.surfaces.iter().filter_map(|n| n.strip_prefix(SHARED)).map(String::from).collect())
    };
    read().unwrap_or_default()
}
const MAGIC: &[u8] = b"railshot model 1\n";

#[derive(Serialize, Deserialize)]
struct Head {
    size: [f32; 3],
    parts: Vec<PartInfo>,
    groups: Vec<(std::ops::Range<u32>, usize)>,
    surfaces: Vec<String>,
    vertices: usize,
    indices: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rig: Option<crate::rig::Head>,
}

/// How to read a file from another program.
#[derive(Clone, Copy)]
pub struct Reading {
    /// Makes the model larger or smaller, for files with the wrong unit.
    pub scale: f32,
    /// Bumps were made for DirectX, as in Unreal, where green points down.
    pub normals_down: bool,
    /// Models with more triangles get simpler. Left out, this is only so for files of the kind USD, which are made for simulations and far too detailed for games.
    pub most_triangles: Option<usize>,
    /// The longest side of a picture, for files of the kind USD.
    pub most_pixels: u32,
}

impl Default for Reading {
    fn default() -> Self {
        Self { scale: 1.0, normals_down: false, most_triangles: None, most_pixels: 1024 }
    }
}

/// Imported models by name. They are files in the project's `models` folder.
#[derive(Clone, Default)]
pub struct Library {
    pub models: Vec<(String, Model)>,
    /// Materials made from pictures. They are folders in the project's `materials` folder.
    pub surfaces: Vec<(String, Surface)>,
    /// The skins that weapons among the models wear.
    pub skins: Vec<(String, Arc<crate::arms::skin::Skin>)>,
}

/// Only plain names, so a name can never point outside its folder.
pub fn plain_name(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then_some(name).ok_or_else(|| format!("'{name}' can't be used as a name. Use letters, digits, _ and - only"))
}

impl Library {
    /// The bones of the model that an object shows.
    pub fn rig(&self, o: &crate::scene::Object) -> Option<&Arc<Rig>> {
        if o.shape != crate::scene::Shape::Model {
            return None;
        }
        self.models[self.find(o.model.as_deref()?)?].1.rig.as_ref()
    }
    pub fn find(&self, name: &str) -> Option<usize> {
        self.models.iter().position(|(n, _)| n == name)
    }
    /// Whether the engine makes this model in code, which several threads can do side by side.
    pub fn is_made(name: &str) -> bool {
        name.starts_with(crate::kit::PREFIX) || name.starts_with(crate::character::PREFIX) || crate::arms::is(name)
    }
    /// Make the building blocks among these that aren't there yet, several at once, and with the project's `models` folder also its characters
    /// and weapons without a skin, as a skin brings parts of its own. What can't be made is left to `need`, which says why. Returns how many were added.
    pub fn make_blocks<'a>(&mut self, folder: Option<&Path>, names: impl Iterator<Item = &'a str>) -> usize {
        let mut wanted: Vec<&str> = vec![];
        for n in names {
            if (n.starts_with(crate::kit::PREFIX) || folder.is_some() && Self::is_made(n) && crate::arms::skin_of(n).is_none()) && self.find(n).is_none() && !wanted.contains(&n) {
                wanted.push(n);
            }
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        // Half of the cores, so that the rest of the computer stays quick.
        let workers = std::thread::available_parallelism().map_or(4, |c| c.get() / 2).clamp(1, 8).min(wanted.len());
        let mut made: Vec<(usize, Model)> = std::thread::scope(|s| {
            let all: Vec<_> = (0..workers).map(|_| s.spawn(|| {
                let mut own = vec![];
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(name) = wanted.get(i) else { return own };
                    let made = match folder {
                        Some(f) if name.starts_with(crate::character::PREFIX) => crate::character::load(f, name),
                        Some(f) if crate::arms::is(name) => crate::arms::make(name, f.parent().unwrap_or(f)),
                        _ => crate::kit::make(name),
                    };
                    own.extend(made.ok().map(|m| (i, m)));
                }
            })).collect();
            all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
        });
        made.sort_by_key(|(i, _)| *i);
        let count = made.len();
        self.models.extend(made.into_iter().map(|(i, m)| (wanted[i].to_string(), m)));
        count
    }
    /// Load a model if it isn't loaded yet, with the motions that it has been given. Returns true if the list has changed.
    pub fn need(&mut self, folder: &Path, name: &str) -> Result<bool, String> {
        let new = self.load(folder, name)?;
        if new && let (Some((_, model)), Some(root)) = (self.models.last_mut(), folder.parent()) {
            crate::motion::give::dress(root, name, model);
        }
        Ok(new)
    }
    fn load(&mut self, folder: &Path, name: &str) -> Result<bool, String> {
        if self.find(name).is_some() {
            return Ok(false);
        }
        if name.starts_with(crate::kit::PREFIX) {
            self.models.push((name.into(), crate::kit::make(name)?));
            return Ok(true);
        }
        if crate::arms::is(name) {
            let root = folder.parent().unwrap_or(folder);
            self.models.push((name.into(), crate::arms::make(name, root)?));
            // The parts that a skin adds come along with the first weapon that wears it.
            if let Some(skin) = crate::arms::skin_of(name).filter(|s| !self.skins.iter().any(|k| k.0 == **s)).map(str::to_string) {
                let s = crate::kept::load::<crate::arms::skin::Skin>(root, &skin)?;
                for i in 0..s.pieces.len() {
                    let piece = format!("{}piece-{i}/{skin}", crate::arms::PREFIX);
                    if self.find(&piece).is_none() {
                        self.models.push((piece, s.piece(i)?));
                    }
                }
                self.skins.push((skin, s));
            }
            return Ok(true);
        }
        if name.starts_with(crate::character::PREFIX) {
            self.models.push((name.into(), crate::character::load(folder, name)?));
            return Ok(true);
        }
        if name.starts_with(crate::simready::PREFIX) {
            self.models.push((name.into(), crate::simready::open(name)?));
            return Ok(true);
        }
        plain_name(name)?;
        if folder.join(name).join(OWN_FILE).is_file() {
            let known = |n: &str| self.models.iter().flat_map(|m| &m.1.surfaces).find(|s| s.shared.as_deref() == Some(n)).cloned();
            let model = Model::open(&folder.join(name), known)?;
            self.models.push((name.into(), model));
            return Ok(true);
        }
        if folder.join(name).join(crate::drawing::FILE).is_file() {
            self.models.push((name.into(), crate::drawing::open(&folder.join(name))?));
            return Ok(true);
        }
        let path = ["json", "stl"]
            .map(|e| folder.join(format!("{name}.{e}")))
            .into_iter()
            .find(|p| p.is_file())
            .ok_or_else(|| format!("there is no model called '{name}' in the models folder"))?;
        self.models.push((name.into(), Model::load(&path)?));
        Ok(true)
    }
    /// Make everything again that wears this skin, or all charms. Gives back false if there was nothing.
    pub fn remake_gear(&mut self, folder: &Path, skin: Option<&str>) -> Result<bool, String> {
        let hit = |n: &str| match skin {
            Some(s) => crate::arms::is(n) && crate::arms::skin_of(n) == Some(s),
            None => n.starts_with(&crate::arms::charm::model_name("")),
        };
        let names: Vec<String> = self.models.iter().map(|m| m.0.clone()).filter(|n| hit(n)).collect();
        if names.is_empty() {
            return Ok(false);
        }
        self.models.retain(|m| !hit(&m.0));
        self.skins.retain(|s| Some(s.0.as_str()) != skin);
        for n in names.iter().filter(|n| !n.contains("/piece-")) {
            self.need(folder, n)?;
        }
        Ok(true)
    }
    /// Load models again whose files have changed. Returns whether any of them was loaded.
    pub fn renew(&mut self, folder: &Path, names: &[String]) -> bool {
        let mine: Vec<usize> = (0..self.models.len()).filter(|i| names.contains(&self.models[*i].0)).collect();
        // Their materials may be others now too, so the old ones must not be taken again.
        for i in &mine {
            self.models[*i].1.surfaces.clear();
        }
        for i in &mine {
            // `need` doesn't find it under another name, and puts the new one at the end.
            let name = std::mem::take(&mut self.models[*i].0);
            let _ = self.need(folder, &name);
            if self.models.last().is_some_and(|m| m.0 == name) {
                self.models.swap_remove(*i);
            } else {
                self.models[*i].0 = name;
            }
        }
        !mine.is_empty()
    }
    /// Copy a file into the project and load it, replacing an older version of the same name.
    /// Returns what the person should know about how it was read.
    pub fn import(&mut self, folder: &Path, name: &str, source: &Path, how: Reading) -> Result<Vec<String>, String> {
        plain_name(name)?;
        if !(0.000_01..=100_000.0).contains(&how.scale) {
            return Err("the scale must be from 0.00001 to 100000".into());
        }
        let source = &model_in(source)?;
        let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let own = folder.join(name);
        let (model, notes) = if import::ENDINGS.contains(&ext.as_str()) {
            if std::fs::metadata(source).map_err(|e| e.to_string())?.len() > MAX_FILE {
                return Err("the file is larger than 600 MB".into());
            }
            let i = import::read(source, how)?;
            let mut model = i.model;
            model.surfaces = std::thread::scope(|t| {
                let all: Vec<_> = i.recipes.iter().map(|r| t.spawn(|| r.cook())).collect();
                all.into_iter().map(|h| h.join().map_err(|_| "a material could not be made")).collect::<Result<_, _>>()
            })?;
            // Written beside the old one first, so that a full disk never costs the old one.
            let fresh = folder.join(format!("{name}.new"));
            let _ = std::fs::remove_dir_all(&fresh);
            model.save(&fresh)?;
            if own.join(OWN_FILE).is_file() {
                std::fs::remove_dir_all(&own).map_err(|e| format!("the older model could not be replaced: {e}"))?;
            }
            std::fs::rename(&fresh, &own).map_err(|e| format!("the model could not be saved: {e}"))?;
            (model, i.notes)
        } else {
            let model = Model::load(source)?;
            let target = folder.join(format!("{name}.{ext}"));
            if source.canonicalize().ok() != target.canonicalize().ok() || !target.exists() {
                std::fs::copy(source, &target).map_err(|e| format!("the model could not be copied: {e}"))?;
            }
            if own.join(OWN_FILE).is_file() {
                std::fs::remove_dir_all(&own).map_err(|e| format!("the older model could not be replaced: {e}"))?;
            }
            (model, vec![])
        };
        for other in ["json", "stl"].iter().filter(|e| **e != ext) {
            let _ = std::fs::remove_file(folder.join(format!("{name}.{other}")));
        }
        match self.find(name) {
            Some(i) => self.models[i].1 = model,
            None => self.models.push((name.into(), model)),
        }
        Ok(notes)
    }

    /// Give an imported model the animations of another file whose bones have the same names.
    pub fn import_motion(&mut self, folder: &Path, name: &str, source: &Path, call: Option<&str>) -> Result<Vec<String>, String> {
        let model = self.find(name).map(|i| &mut self.models[i].1).ok_or_else(|| format!("there is no model called '{name}'"))?;
        let old = model.rig.clone().ok_or_else(|| format!("'{name}' has no skeleton, so it can't take over animations"))?;
        // What the project has given it stays in its own file.
        let old = old.bare.clone().unwrap_or(old);
        if std::fs::metadata(source).map_err(|e| format!("{}: {e}", source.display()))?.len() > MAX_FILE {
            return Err("the file is larger than 600 MB".into());
        }
        let raw = import::read_motion(source)?;
        let mut rig = (*old).clone();
        let mut added = vec![];
        for (i, c) in raw.clips.iter().enumerate() {
            let (mut c, fit) = rig.adopt(&raw.bones, &raw.rest, c);
            if fit < 3 && fit < old.bones.len() {
                return Err(format!("only {fit} bones of this file have the same names as those of '{name}', so its animations don't fit"));
            }
            if let Some(call) = call.map(str::trim).filter(|c| !c.is_empty()) {
                c.name = if i == 0 { call.into() } else { format!("{call} {}", i + 1) };
            }
            added.push(c.name.clone());
            rig.add(c);
        }
        rig.measure(&import::corners(&model.mesh), model.size);
        let before = model.rig.replace(Arc::new(rig));
        let own = folder.join(plain_name(name)?);
        let fresh = own.join("model.new");
        let saved = model.save_shape(&fresh).and_then(|_| std::fs::rename(&fresh, own.join(OWN_FILE)).map_err(|e| format!("the model could not be saved: {e}")));
        if let Err(e) = saved {
            model.rig = before;
            return Err(e);
        }
        Ok(added)
    }

    pub fn find_surface(&self, name: &str) -> Option<usize> {
        self.surfaces.iter().position(|(n, _)| n == name)
    }
    /// Load a material if it isn't loaded yet. Returns true if the list has changed.
    pub fn need_surface(&mut self, folder: &Path, name: &str) -> Result<bool, String> {
        if self.find_surface(name).is_some() {
            return Ok(false);
        }
        let own = folder.join(plain_name(name)?);
        if !own.join("material.json").is_file() {
            let ready = crate::materials::find(name).ok_or_else(|| format!("there is no material called '{name}'. list_materials has them all"))?;
            self.surfaces.push((name.into(), ready.make()));
            return Ok(true);
        }
        self.surfaces.push((name.into(), Surface::load(&own)?));
        Ok(true)
    }
    /// Make a material from the pictures in a folder, found by their usual names.
    pub fn import_surface(&mut self, folder: &Path, name: &str, source: &Path, change: impl FnOnce(&mut Surface), normals_down: bool) -> Result<(), String> {
        plain_name(name)?;
        if !source.is_dir() {
            return Err(format!("{} is not a folder. Give the folder that the pictures are in", source.display()));
        }
        let sets: Vec<_> = picture_sets(source).into_iter().filter(|s| s.has_color()).collect();
        let set = match &sets[..] {
            [] => return Err("no colour picture was found in that folder. Its name should end in something like _color, _diff, _albedo or _basecolor".into()),
            [one] => one,
            many => {
                let names: Vec<_> = many.iter().take(20).map(|s| s.name.as_str()).collect();
                return Err(format!("the folder holds more than one material: {}. Put each in a folder of its own", names.join(", ")));
            }
        };
        let mut made = set.recipe(normals_down)?.cook();
        change(&mut made);
        let own = folder.join(name);
        made.save(&own)?;
        let made = Surface::load(&own)?;
        match self.find_surface(name) {
            Some(i) => self.surfaces[i].1 = made,
            None => self.surfaces.push((name.into(), made)),
        }
        Ok(())
    }
}

pub fn holds_model(folder: &Path) -> bool {
    model_in(folder).is_ok()
}

/// The model in a folder, such as an unpacked download. The largest file is the most detailed one.
fn model_in(source: &Path) -> Result<PathBuf, String> {
    if !source.is_dir() {
        return Ok(source.into());
    }
    for ending in import::ENDINGS {
        let files = files_in(source).into_iter().filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)));
        if let Some(f) = files.max_by_key(|f| std::fs::metadata(f).map_or(0, |m| m.len())) {
            return Ok(f);
        }
    }
    Err("no .glb, .gltf, .fbx or .obj file was found in that folder".into())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub name: String,
    pub deep: Rgb,
    pub mid: Rgb,
    pub hot: Rgb,
}

/// The game's look, read from the style guide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    pub elements: Vec<Element>,
}

impl Default for Style {
    fn default() -> Self {
        let e = |name: &str, deep, mid, hot| Element {
            name: name.into(),
            deep: Rgb::hex(deep),
            mid: Rgb::hex(mid),
            hot: Rgb::hex(hot),
        };
        Self {
            name: "Weapon style guide".into(),
            elements: vec![
                e("fire", 0x8a1500, 0xff5a10, 0xffd48a),
                e("lightning", 0x0a3cff, 0x28b4ff, 0xd8f6ff),
                e("void", 0x3a08b8, 0xa23cff, 0xf3d8ff),
                e("ice", 0x1450c8, 0x5ab8ff, 0xe6f8ff),
                e("thread", 0x067a1c, 0x3ff05a, 0xe2ffc8),
                e("blossom", 0x8a2450, 0xff7fae, 0xffe9f1),
                e("lily", 0x6a0610, 0xff2436, 0xffd9cf),
                e("brass", 0x7a3a0c, 0xffb052, 0xfff1d6),
            ],
        }
    }
}

impl Style {
    pub fn element(&self, name: &str) -> Option<usize> {
        self.elements.iter().position(|e| e.name == name)
    }

    /// Read the `tokens.json` of a Design System artifact. An element is any three colours
    /// called `<name>-deep`, `<name>-mid` and `<name>-hot`.
    pub fn from_tokens(text: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not a tokens.json file: {e}"))?;
        let tokens = v["color"]["tokens"].as_array().ok_or("the file has no colour tokens")?;
        let theme = v["color"]["themes"][0]["id"].as_str().unwrap_or("");
        let colour = |name: &str| {
            let value = &tokens.iter().find(|t| t["name"] == name)?["value"];
            Rgb::parse(value.as_str().or_else(|| value[theme].as_str())?)
        };
        let elements: Vec<Element> = tokens
            .iter()
            .filter_map(|t| t["name"].as_str()?.strip_suffix("-mid"))
            .filter_map(|n| {
                Some(Element {
                    name: n.into(),
                    deep: colour(&format!("{n}-deep"))?,
                    mid: colour(&format!("{n}-mid"))?,
                    hot: colour(&format!("{n}-hot"))?,
                })
            })
            .take(crate::render::MAX_ELEMENTS)
            .collect();
        if elements.is_empty() {
            return Err("no elements found. Each needs three colours named like fire-deep, fire-mid and fire-hot".into());
        }
        Ok(Self { name: v["name"].as_str().unwrap_or("Style guide").into(), elements })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube_export() -> String {
        // One 20 x 40 x 60 mm wedge-shaped solid (a tetrahedron), standing on Z.
        let p: [[f32; 3]; 4] = [[0., 0., 0.], [20., 0., 0.], [0., 40., 0.], [0., 0., 60.]];
        let n = [[0f32, 0., 1.]; 4];
        let i: [u32; 12] = [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
        let enc = |b: &[u8]| base64::prelude::BASE64_STANDARD.encode(b);
        serde_json::json!({
            "format": "built 1", "up": "z",
            "bodies": [{"id": "main.part#lid", "shape": "a", "color": "#d8a93a", "material": "Gold-plated bronze",
                "matrix": [1,0,0,0, 0,1,0,0, 0,0,1,0, 100,0,0,1]}],
            "shapes": {"a": {"positions": enc(bytemuck::cast_slice(&p)), "normals": enc(bytemuck::cast_slice(&n)), "indices": enc(bytemuck::cast_slice(&i))}}
        })
        .to_string()
    }

    #[test]
    fn reads_a_3d_builds_export() {
        let m = Model::from_built(cube_export().as_bytes()).unwrap();
        assert!((m.size - Vec3::new(0.02, 0.06, 0.04)).length() < 1e-5, "height must become Y: {:?}", m.size);
        assert_eq!(m.parts[0].name, "lid");
        assert_eq!(m.parts[0].surface, Material::Gold);
        assert_eq!(m.mesh.indices.len(), 12);
    }

    #[test]
    fn finds_the_edges_that_wear() {
        // A strip 10 mm wide along the corner of two large faces, and the same corner folded inwards.
        let corner = |out: f32| {
            let quads = [[[0., -500.], [0., 0.]], [[0., 0.], [10., -10. * out]], [[10., -10. * out], [10., -500. * out]]];
            let (mut p, mut n, mut i) = (vec![], vec![], vec![]);
            for [[x0, y0], [x1, y1]] in quads {
                let q = [Vec3::new(x0, y0, 0.), Vec3::new(x1, y1, 0.), Vec3::new(x1, y1, 900.), Vec3::new(x0, y0, 900.)];
                // Seen from the outside, which is up and to the left.
                let normal = (q[2] - q[0]).cross(q[1] - q[0]).normalize();
                let k = p.len();
                p.extend(q);
                n.extend([normal; 4]);
                i.extend([0, 2, 1, 0, 3, 2].map(|v| v + k));
            }
            outer_edges(&p, &n, &i)
        };
        assert_eq!(corner(1.0), [false, false, true, true, false, false]);
        assert!(!corner(-1.0)[0] && !corner(-1.0)[4]);
    }

    #[test]
    fn paint_hides_the_metal() {
        assert_eq!(surface_for("Painted aluminum"), Material::Polymer);
        assert_eq!(surface_for("Aluminum 6061"), Material::Steel);
        assert_eq!(surface_for("Ceramic"), Material::Ceramic);
    }

    #[test]
    fn bodies_named_glow_shine() {
        let m = Model::from_built(cube_export().replace("#lid", "#glow_strip").as_bytes()).unwrap();
        assert_eq!(m.parts[0].surface, Material::Glowing);
        let m = Model::from_built(cube_export().replace("#lid", "#glowworm").as_bytes()).unwrap();
        assert_eq!(m.parts[0].surface, Material::Gold);
    }

    #[test]
    fn refuses_damaged_files() {
        assert!(Model::from_built(b"{}").is_err());
        assert!(Model::from_built(cube_export().replace("built 1", "built 9").as_bytes()).is_err());
        assert!(Model::from_stl(b"solid x\n vertex 1 2\nendsolid").is_err());
        assert!(plain_name("../secrets").is_err());
    }

    #[test]
    fn reads_style_tokens() {
        let t = r##"{"name":"Guide","color":{"themes":[{"id":"dark"}],"tokens":[
            {"name":"ink","value":"#ffffff"},
            {"name":"acid-deep","value":"#003300"},{"name":"acid-mid","value":{"dark":"#22ff22"}},{"name":"acid-hot","value":"#eeffee"}]}}"##;
        let s = Style::from_tokens(t).unwrap();
        assert_eq!(s.elements.len(), 1);
        assert_eq!(s.elements[0].mid, Rgb::hex(0x22ff22));
    }
}
