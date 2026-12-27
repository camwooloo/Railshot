//! Things that come from outside: models from 3D Builds and colours from a style guide.

use crate::mesh::{Mesh, Vertex, tangent_for};
use crate::scene::{Material, Rgb};
use base64::Engine as _;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// More than this is refused, so that one wrong file can't stall the engine.
const MAX_TRIANGLES: usize = 4_000_000;
const MAX_FILE: u64 = 600_000_000;

#[derive(Clone)]
pub struct Model {
    /// Scaled to fit a cube of one metre, like the basic shapes.
    pub mesh: Mesh,
    /// Real size in metres.
    pub size: Vec3,
    pub parts: Vec<PartInfo>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PartInfo {
    pub name: String,
    pub material: String,
    /// Which of the engine's surfaces it is drawn with.
    pub surface: Material,
    pub color: Option<Rgb>,
    pub triangles: usize,
}

struct Tri {
    pos: [Vec3; 3],
    normal: [Vec3; 3],
    part: u32,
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
    if has(&["gold", "brass", "bronze", "copper"]) {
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

fn part_code(surface: Material, color: Option<Rgb>) -> u32 {
    let Rgb([r, g, b]) = color.unwrap_or(Rgb([150, 150, 150]));
    1 << 31 | (surface as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32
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
            _ => Err("only 3D Builds exports (.json) and .stl files can be imported in this version".into()),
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
            shapes.insert(id.as_str(), (positions, normals, indices));
        }
        let (mut tris, mut parts) = (vec![], vec![]);
        for b in &built.bodies {
            let (p, n, idx) = shapes.get(b.shape.as_str()).ok_or("a part has no shape")?;
            let m = engine * Mat4::from_cols_array(&b.matrix);
            let nm = m.inverse().transpose();
            let material = b.material.clone().unwrap_or_default();
            let surface = surface_for(&material);
            let color = b.color.as_deref().and_then(Rgb::parse);
            let part = part_code(surface, color);
            let flipped = m.determinant() < 0.0;
            if tris.len() + idx.len() / 3 > MAX_TRIANGLES {
                return Err("the model has more than 4 million triangles".into());
            }
            tris.extend(idx.chunks_exact(3).map(|t| {
                let t = if flipped { [t[0], t[2], t[1]] } else { [t[0], t[1], t[2]] };
                Tri {
                    pos: t.map(|i| m.transform_point3(p[i])),
                    normal: t.map(|i| nm.transform_vector3(n[i]).normalize_or_zero()),
                    part,
                }
            }));
            let name = b.id.rsplit('#').next().unwrap_or(&b.id).to_string();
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
                Tri { pos, normal: [n; 3], part }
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

    fn build(mut tris: Vec<Tri>, parts: Vec<PartInfo>) -> Result<Self, String> {
        tris.retain(|t| {
            t.pos.iter().all(|p| p.is_finite()) && (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]).length() > 1e-12
        });
        if tris.is_empty() {
            return Err("the model has no surfaces".into());
        }
        let points = || tris.iter().flat_map(|t| t.pos);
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
            let tangent = tangent_for(axis);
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
        Ok(Self { mesh, size, parts })
    }
}

/// Imported models by name. They are files in the project's `models` folder.
#[derive(Clone, Default)]
pub struct Library {
    pub models: Vec<(String, Model)>,
}

/// Only plain names, so a name can never point outside its folder.
pub fn plain_name(name: &str) -> Result<&str, String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then_some(name).ok_or_else(|| format!("'{name}' can't be used as a name. Use letters, digits, _ and - only"))
}

impl Library {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.models.iter().position(|(n, _)| n == name)
    }
    /// Load a model if it isn't loaded yet. Returns true if the list has changed.
    pub fn need(&mut self, folder: &Path, name: &str) -> Result<bool, String> {
        if self.find(name).is_some() {
            return Ok(false);
        }
        plain_name(name)?;
        let path = ["json", "stl"]
            .map(|e| folder.join(format!("{name}.{e}")))
            .into_iter()
            .find(|p| p.is_file())
            .ok_or_else(|| format!("there is no model called '{name}' in the models folder"))?;
        self.models.push((name.into(), Model::load(&path)?));
        Ok(true)
    }
    /// Copy a file into the project and load it, replacing an older version of the same name.
    pub fn import(&mut self, folder: &Path, name: &str, source: &Path) -> Result<(), String> {
        plain_name(name)?;
        let model = Model::load(source)?;
        let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let target = folder.join(format!("{name}.{ext}"));
        if source.canonicalize().ok() != target.canonicalize().ok() || !target.exists() {
            std::fs::copy(source, &target).map_err(|e| format!("the model could not be copied: {e}"))?;
        }
        for other in ["json", "stl"].iter().filter(|e| **e != ext) {
            let _ = std::fs::remove_file(folder.join(format!("{name}.{other}")));
        }
        match self.find(name) {
            Some(i) => self.models[i].1 = model,
            None => self.models.push((name.into(), model)),
        }
        Ok(())
    }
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
