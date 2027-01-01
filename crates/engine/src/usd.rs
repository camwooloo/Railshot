//! Universal Scene Description, the format of NVIDIA's SimReady assets: shapes, materials, and the joints between moving parts.
//!
//! Layers, references and variants are put together by the library `openusd`. Here the result becomes the engine's own.

use crate::import::{Parts, Piece, is_extra};
use crate::rig::{Bone, Follow, Hinge, Place, Raw, Share};
use crate::surface::{Channel, Recipe, open_picture};
use glam::{DMat4, DQuat, DVec3, EulerRot, Mat4, Quat, Vec2, Vec3};
use image::RgbaImage;
use openusd::sdf::Path as Spot;
use openusd::usd::{Prim, Stage};
use openusd::vt::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const ENDINGS: [&str; 4] = ["usd", "usda", "usdc", "usdz"];

/// Parts that hang on joints, at most. More than any robot has.
const MOST_BODIES: usize = 1000;
const MOST_PRIMS: usize = 400_000;

// Reading values, whatever exact type the file has them in

fn value(p: &Prim, name: &str) -> Option<Value> {
    p.attribute(name).get::<Value>().ok().flatten()
}
fn as_number(v: &Value) -> Option<f64> {
    Some(match v {
        Value::Bool(b) => *b as u8 as f64,
        Value::Int(i) => *i as f64,
        Value::Uint(i) => *i as f64,
        Value::Half(f) => f.to_f64(),
        Value::Float(f) => *f as f64,
        Value::Double(f) => *f,
        _ => return None,
    })
}
fn number(p: &Prim, name: &str) -> Option<f64> {
    as_number(&value(p, name)?).filter(|v| !v.is_nan())
}
fn as_three(v: &Value) -> Option<DVec3> {
    Some(match v {
        Value::Vec3h(v) => DVec3::new(v.x.to_f64(), v.y.to_f64(), v.z.to_f64()),
        Value::Vec3f(v) => DVec3::new(v.x as f64, v.y as f64, v.z as f64),
        Value::Vec3d(v) => DVec3::new(v.x, v.y, v.z),
        Value::Vec3fVec(v) => return v.first().map(|v| DVec3::new(v.x as f64, v.y as f64, v.z as f64)),
        _ => return None,
    })
}
fn three(p: &Prim, name: &str) -> Option<DVec3> {
    as_three(&value(p, name)?).filter(|v| v.is_finite())
}
fn as_turn(v: &Value) -> Option<DQuat> {
    let [w, x, y, z] = match v {
        Value::Quath(q) => [q.w.to_f64(), q.x.to_f64(), q.y.to_f64(), q.z.to_f64()],
        Value::Quatf(q) => [q.w as f64, q.x as f64, q.y as f64, q.z as f64],
        Value::Quatd(q) => [q.w, q.x, q.y, q.z],
        _ => return None,
    };
    let q = DQuat::from_xyzw(x, y, z, w);
    (q.length_squared() > 1e-12 && q.is_finite()).then(|| q.normalize())
}
fn word(p: &Prim, name: &str) -> Option<String> {
    match value(p, name)? {
        Value::Token(t) => Some(t.as_str().to_string()),
        Value::String(s) => Some(s),
        _ => None,
    }
}
fn words(v: Option<Value>) -> Vec<String> {
    match v {
        Some(Value::TokenVec(t)) => t.iter().map(|t| t.as_str().to_string()).collect(),
        Some(Value::StringVec(t)) => t,
        _ => vec![],
    }
}
fn whole(p: &Prim, name: &str) -> Vec<i32> {
    match value(p, name) {
        Some(Value::IntVec(v)) => v,
        _ => vec![],
    }
}
fn many3(v: Option<Value>) -> Vec<Vec3> {
    match v {
        Some(Value::Vec3fVec(v)) => v.iter().map(|v| Vec3::new(v.x, v.y, v.z)).collect(),
        Some(Value::Vec3dVec(v)) => v.iter().map(|v| Vec3::new(v.x as f32, v.y as f32, v.z as f32)).collect(),
        Some(Value::Vec3hVec(v)) => v.iter().map(|v| Vec3::new(v.x.to_f32(), v.y.to_f32(), v.z.to_f32())).collect(),
        _ => vec![],
    }
}
fn many2(v: Option<Value>) -> Vec<Vec2> {
    match v {
        Some(Value::Vec2fVec(v)) => v.iter().map(|v| Vec2::new(v.x, v.y)).collect(),
        Some(Value::Vec2dVec(v)) => v.iter().map(|v| Vec2::new(v.x as f32, v.y as f32)).collect(),
        Some(Value::Vec2hVec(v)) => v.iter().map(|v| Vec2::new(v.x.to_f32(), v.y.to_f32())).collect(),
        _ => vec![],
    }
}
fn has(p: &Prim, schema: &str) -> bool {
    p.api_schemas().is_ok_and(|a| a.iter().any(|s| s.as_str() == schema))
}
fn kind(p: &Prim) -> String {
    p.type_name().ok().flatten().map_or(String::new(), |t| t.as_str().to_string())
}
fn name_of(p: &Spot) -> String {
    p.name().unwrap_or("part").to_string()
}
fn targets(p: &Prim, name: &str) -> Vec<Spot> {
    p.relationship(name).forwarded_targets().unwrap_or_default()
}

/// How a prim is placed in the one above it, and whether it forgets what is above.
fn own_place(p: &Prim) -> (DMat4, bool) {
    let (mut m, mut alone) = (DMat4::IDENTITY, false);
    for op in words(value(p, "xformOpOrder")) {
        if op == "!resetXformStack!" {
            (m, alone) = (DMat4::IDENTITY, true);
            continue;
        }
        let (name, back) = op.strip_prefix("!invert!").map_or((op.as_str(), false), |n| (n, true));
        let Some(v) = value(p, name) else { continue };
        let what = name.split(':').nth(1).unwrap_or("");
        let one = match what {
            "translate" => as_three(&v).map(DMat4::from_translation),
            "scale" => as_three(&v).map(|s| DMat4::from_scale(s)),
            "orient" => as_turn(&v).map(DMat4::from_quat),
            "transform" => if let Value::Matrix4d(m) = &v { Some(DMat4::from_cols_array(&m.0)) } else { None },
            "rotateX" => as_number(&v).map(|a| DMat4::from_rotation_x(a.to_radians())),
            "rotateY" => as_number(&v).map(|a| DMat4::from_rotation_y(a.to_radians())),
            "rotateZ" => as_number(&v).map(|a| DMat4::from_rotation_z(a.to_radians())),
            _ => as_three(&v).and_then(|a| {
                let a = DVec3::new(a.x.to_radians(), a.y.to_radians(), a.z.to_radians());
                // The first letter turns first, so it stands last.
                let q = match what {
                    "rotateXYZ" => DQuat::from_euler(EulerRot::ZYX, a.z, a.y, a.x),
                    "rotateXZY" => DQuat::from_euler(EulerRot::YZX, a.y, a.z, a.x),
                    "rotateYXZ" => DQuat::from_euler(EulerRot::ZXY, a.z, a.x, a.y),
                    "rotateYZX" => DQuat::from_euler(EulerRot::XZY, a.x, a.z, a.y),
                    "rotateZXY" => DQuat::from_euler(EulerRot::YXZ, a.y, a.x, a.z),
                    "rotateZYX" => DQuat::from_euler(EulerRot::XYZ, a.x, a.y, a.z),
                    _ => return None,
                };
                Some(DMat4::from_quat(q))
            }),
        };
        if let Some(one) = one.filter(|o| o.is_finite()) {
            m *= if back && one.determinant().abs() > 1e-18 { one.inverse() } else { one };
        }
    }
    (m, alone)
}

// Materials

/// A picture that a material uses, and how.
#[derive(Clone, Debug, PartialEq)]
struct Used {
    file: PathBuf,
    channel: usize,
    /// Green is stored upside down.
    flipped: bool,
}

/// A material as the file describes it. Two that are the same become one.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    name: String,
    color: [f32; 3],
    color_picture: Option<Used>,
    roughness: f32,
    rough: Option<Used>,
    metal: f32,
    metal_picture: Option<Used>,
    normal: Option<Used>,
    bumps: f32,
    shade: Option<Used>,
    glow: [f32; 3],
    glow_picture: Option<Used>,
    opacity: f32,
    opacity_picture: Option<Used>,
    cutoff: f32,
    glass: bool,
    /// Scale, turn in degrees and offset of the pictures.
    placing: (Vec2, f32, Vec2),
}

impl Look {
    fn plain(name: &str, color: [f32; 3]) -> Self {
        Self {
            name: name.into(), color, color_picture: None, roughness: 0.5, rough: None, metal: 0.0, metal_picture: None, normal: None, bumps: 1.0, shade: None,
            glow: [0.0; 3], glow_picture: None, opacity: 1.0, opacity_picture: None, cutoff: 0.0, glass: false, placing: (Vec2::ONE, 0.0, Vec2::ZERO),
        }
    }
    fn pictures(&self) -> impl Iterator<Item = &Used> {
        [&self.color_picture, &self.rough, &self.metal_picture, &self.normal, &self.shade, &self.glow_picture, &self.opacity_picture].into_iter().flatten()
    }
}

/// Where a setting of a material comes from.
enum From {
    Value(Value),
    /// Another node, and which of its outputs.
    Node(Prim, String),
}

fn follow(stage: &Stage, p: &Prim, name: &str, depth: usize) -> Option<From> {
    let a = p.attribute(name);
    if let Some(to) = a.connections().ok().and_then(|c| c.into_iter().next()).filter(|_| depth < 12)
        && let Some((prim, out)) = to.split_property()
        && let Ok(next) = stage.prim(prim)
    {
        let out = out.to_string();
        // Groups and materials only hand on what is connected inside.
        return if kind(&next) == "Shader" { Some(From::Node(next, out)) } else { follow(stage, &next, &out, depth + 1) };
    }
    a.get::<Value>().ok().flatten().map(From::Value)
}

struct Maker<'a> {
    stage: &'a Stage,
    folder: PathBuf,
    missing: HashSet<String>,
}

impl Maker<'_> {
    /// The file of a picture, found again when only its name is right.
    fn file(&mut self, v: &Value) -> Option<PathBuf> {
        let Value::AssetPath(a) = v else { return None };
        let written = a.asset_path().replace("<UDIM>", "1001");
        if written.trim().is_empty() {
            return None;
        }
        let resolved = a.resolved_path().map(|r| PathBuf::from(r.replace("<UDIM>", "1001"))).filter(|f| f.is_file());
        // Never outside of the folder of the asset, whatever the file says.
        let inside = |f: PathBuf| f.canonicalize().ok().filter(|f| f.starts_with(&self.folder));
        let found = resolved.or_else(|| {
            let name = written.rsplit(['/', '\\']).next()?.to_lowercase();
            crate::surface::files_in(&self.folder).into_iter().find(|f| f.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == name))
        });
        let found = found.and_then(inside);
        if found.is_none() {
            self.missing.insert(written.rsplit(['/', '\\']).next().unwrap_or("").to_string());
        }
        found
    }

    /// The picture behind a node, through whatever lies between.
    fn picture(&mut self, node: &Prim, out: &str, placing: &mut Option<(Vec2, f32, Vec2)>, depth: usize) -> Option<Used> {
        if depth > 8 {
            return None;
        }
        if let Some(From::Value(v)) = follow(self.stage, node, "inputs:file", 0)
            && let Some(file) = self.file(&v)
        {
            if placing.is_none() {
                *placing = self.placing(node);
            }
            let channel = match out.rsplit(':').next().unwrap_or("") {
                "g" => 1,
                "b" => 2,
                "a" => 3,
                _ => 0,
            };
            let flipped = value(node, "inputs:scale").is_some_and(|s| if let Value::Vec4f(s) = s { s.y < 0.0 } else { false });
            return Some(Used { file, channel, flipped });
        }
        for name in node.property_names().ok()?.iter().map(|n| n.as_str().to_string()).filter(|n| n.starts_with("inputs:") && n != "inputs:st" && n != "inputs:texcoord") {
            if let Some(From::Node(next, o)) = follow(self.stage, node, &name, 0)
                && let Some(u) = self.picture(&next, &o, placing, depth + 1)
            {
                return Some(u);
            }
        }
        None
    }

    fn placing(&self, node: &Prim) -> Option<(Vec2, f32, Vec2)> {
        let From::Node(t, _) = follow(self.stage, node, "inputs:st", 0)? else { return None };
        let two = |n: &str| value(&t, n).and_then(|v| if let Value::Vec2f(v) = v { Some(Vec2::new(v.x, v.y)) } else { None });
        let (scale, turn, at) = (two("inputs:scale"), number(&t, "inputs:rotation"), two("inputs:translation"));
        (scale.is_some() || turn.is_some() || at.is_some()).then(|| (scale.unwrap_or(Vec2::ONE), turn.unwrap_or(0.0) as f32, at.unwrap_or(Vec2::ZERO)))
    }

    fn setting(&mut self, node: &Prim, names: &[&str], placing: &mut Option<(Vec2, f32, Vec2)>) -> (Option<Value>, Option<Used>) {
        for n in names {
            match follow(self.stage, node, &format!("inputs:{n}"), 0) {
                Some(From::Node(next, out)) => {
                    if let Some(u) = self.picture(&next, &out, placing, 0) {
                        return (None, Some(u));
                    }
                }
                Some(From::Value(v @ Value::AssetPath(_))) => {
                    if let Some(file) = self.file(&v) {
                        return (None, Some(Used { file, channel: 0, flipped: false }));
                    }
                }
                Some(From::Value(v)) => return (Some(v), None),
                None => {}
            }
        }
        (None, None)
    }

    /// The materials that every program can show: UsdPreviewSurface, and MaterialX with the same ideas.
    fn usual(&mut self, name: &str, node: &Prim) -> Look {
        let mut l = Look::plain(name, [0.18; 3]);
        let mut at = None;
        let rgb = |v: Option<Value>| v.as_ref().and_then(as_three).map(|v| v.as_vec3().to_array());
        let num = |v: Option<Value>| v.as_ref().and_then(as_number).map(|v| v as f32);
        let (v, p) = self.setting(node, &["diffuseColor", "base_color", "baseColor"], &mut at);
        (l.color, l.color_picture) = (rgb(v).unwrap_or(if p.is_some() { [1.0; 3] } else { l.color }), p);
        let (v, p) = self.setting(node, &["roughness", "specular_roughness"], &mut at);
        (l.roughness, l.rough) = (num(v).unwrap_or(if p.is_some() { 1.0 } else { 0.5 }), p);
        let (v, p) = self.setting(node, &["metallic", "metalness", "base_metalness"], &mut at);
        (l.metal, l.metal_picture) = (num(v).unwrap_or(p.is_some() as u8 as f32), p);
        l.normal = self.setting(node, &["normal", "geometry_normal"], &mut at).1;
        l.shade = self.setting(node, &["occlusion"], &mut at).1;
        let (v, p) = self.setting(node, &["emissiveColor", "emission_color"], &mut at);
        (l.glow, l.glow_picture) = (rgb(v).unwrap_or(if p.is_some() { [1.0; 3] } else { [0.0; 3] }), p);
        let (v, p) = self.setting(node, &["opacity", "geometry_opacity"], &mut at);
        (l.opacity, l.opacity_picture) = (num(v).unwrap_or(1.0), p);
        l.cutoff = num(self.setting(node, &["opacityThreshold"], &mut at).0).unwrap_or(0.0);
        l.glass = num(self.setting(node, &["transmission", "transmission_weight"], &mut at).0).unwrap_or(0.0) > 0.5;
        l.placing = at.unwrap_or(l.placing);
        l
    }

    /// NVIDIA's own materials, for files that have nothing else.
    fn omni(&mut self, name: &str, node: &Prim) -> Look {
        let mut l = Look::plain(name, [0.2; 3]);
        let mut at = None;
        let which = word(node, "info:mdl:sourceAsset:subIdentifier").unwrap_or_default().to_lowercase();
        let num = |m: &mut Self, n: &str| m.setting(node, &[n], &mut None).0.as_ref().and_then(as_number).map(|v| v as f32);
        let rgb = |m: &mut Self, n: &[&str]| m.setting(node, n, &mut None).0.as_ref().and_then(as_three).map(|v| v.as_vec3().to_array());
        let on = |m: &mut Self, n: &str| num(m, n).is_some_and(|v| v > 0.5);
        l.color_picture = self.setting(node, &["diffuse_texture", "albedo_texture", "base_color_texture"], &mut at).1;
        l.color = if l.color_picture.is_some() { rgb(self, &["diffuse_tint"]).unwrap_or([1.0; 3]) } else { rgb(self, &["diffuse_color_constant", "diffuse_color", "base_color", "glass_color"]).unwrap_or(l.color) };
        let packed = self.setting(node, &["ORM_texture"], &mut at).1.filter(|_| num(self, "enable_ORM_texture").is_none_or(|v| v > 0.5));
        let channel = |c: usize| packed.clone().map(|u| Used { channel: c, ..u });
        l.rough = self.setting(node, &["reflectionroughness_texture"], &mut at).1.or(channel(1));
        l.metal_picture = self.setting(node, &["metallic_texture"], &mut at).1.or(channel(2));
        l.shade = self.setting(node, &["ao_texture"], &mut at).1.or(channel(0));
        l.roughness = if l.rough.is_some() { 1.0 } else { num(self, "reflection_roughness_constant").unwrap_or(0.5) };
        l.metal = if l.metal_picture.is_some() { 1.0 } else { num(self, "metallic_constant").unwrap_or(0.0) };
        l.normal = self.setting(node, &["normalmap_texture"], &mut at).1;
        l.bumps = num(self, "bump_factor").unwrap_or(1.0);
        if on(self, "enable_emission") {
            l.glow = rgb(self, &["emissive_color"]).unwrap_or([1.0; 3]);
            l.glow_picture = self.setting(node, &["emissive_color_texture", "emissive_mask_texture"], &mut at).1;
        }
        if on(self, "enable_opacity") {
            l.opacity_picture = self.setting(node, &["opacity_texture"], &mut at).1;
            l.opacity = num(self, "opacity_constant").unwrap_or(1.0);
            l.cutoff = num(self, "opacity_threshold").unwrap_or(0.0);
        }
        l.glass = which.contains("glass");
        let two = |m: &mut Self, n: &str| m.setting(node, &[n], &mut None).0.and_then(|v| if let Value::Vec2f(v) = v { Some(Vec2::new(v.x, v.y)) } else { None });
        l.placing = (two(self, "texture_scale").unwrap_or(Vec2::ONE), num(self, "texture_rotate").unwrap_or(0.0), two(self, "texture_translate").unwrap_or(Vec2::ZERO));
        l
    }

    fn look(&mut self, spot: &Spot) -> Option<Look> {
        let m = self.stage.prim(spot.clone()).ok()?;
        let name = name_of(spot);
        let node = |out: &str| match follow(self.stage, &m, out, 0) {
            Some(From::Node(n, _)) => Some(n),
            _ => None,
        };
        let id = |n: &Prim| word(n, "info:id").unwrap_or_default();
        let own = |n: &Prim| id(n).starts_with("mdl") || value(n, "info:mdl:sourceAsset").is_some();
        let (mut common, mut mdl) = (node("outputs:surface").or_else(|| node("outputs:mtlx:surface")), node("outputs:mdl:surface"));
        if common.as_ref().is_some_and(own) {
            mdl = mdl.or(common.take());
        }
        // Some files connect nothing. Then any shader inside is the one.
        if common.is_none() && mdl.is_none() {
            let all: Vec<Prim> = m.children().ok()?.into_iter().filter(|c| kind(c) == "Shader").collect();
            common = all.iter().find(|c| id(c).contains("PreviewSurface")).cloned();
            mdl = all.into_iter().find(own);
        }
        let usual = common.map(|n| self.usual(&name, &n));
        let count = |l: &Look| l.pictures().count();
        match (usual, mdl) {
            (Some(u), Some(n)) if count(&u) == 0 => {
                let o = self.omni(&name, &n);
                Some(if count(&o) > 0 || o.glass { o } else { u })
            }
            (Some(u), _) => Some(u),
            (None, Some(n)) => Some(self.omni(&name, &n)),
            _ => None,
        }
    }
}

// Shapes

struct Joint {
    spot: Spot,
    bodies: [Option<Spot>; 2],
}

struct Walk {
    /// Everything with a shape, where it stands, the body it belongs to, and the material that it takes from above.
    shapes: Vec<(Prim, DMat4, Option<usize>, Option<Spot>)>,
    bodies: Vec<(Spot, DMat4)>,
    places: HashMap<Spot, DMat4>,
    joints: Vec<Joint>,
    skins: usize,
    copies: usize,
}

fn bound(p: &Prim, above: &Option<(Spot, bool)>) -> Option<(Spot, bool)> {
    if let Some((_, true)) = above {
        return above.clone();
    }
    for name in ["material:binding", "material:binding:full", "material:binding:preview"] {
        if let Some(t) = targets(p, name).into_iter().next() {
            let strong = p.relationship(name).metadata::<Value>("bindMaterialAs").ok().flatten();
            let strong = matches!(strong, Some(Value::Token(t)) if t.as_str() == "strongerThanDescendants");
            return Some((t, strong));
        }
    }
    above.clone()
}

fn walk(stage: &Stage) -> Result<Walk, String> {
    let mut w = Walk { shapes: vec![], bodies: vec![], places: HashMap::new(), joints: vec![], skins: 0, copies: 0 };
    let first: Vec<Prim> = match stage.default_prim().and_then(|n| stage.prim(format!("/{}", n.as_str()).as_str()).ok()).filter(|p| p.is_defined().unwrap_or(false)) {
        Some(p) => vec![p],
        None => stage.root_prims().map_err(|e| e.to_string())?.iter().filter_map(|n| stage.prim(format!("/{}", n.as_str()).as_str()).ok()).collect(),
    };
    type Open = (Prim, DMat4, Option<usize>, Option<(Spot, bool)>, bool);
    let mut open: Vec<Open> = first.into_iter().rev().map(|p| (p, DMat4::IDENTITY, None, None, true)).collect();
    let mut count = 0;
    while let Some((p, above, body, material, mut seen)) = open.pop() {
        count += 1;
        if count > MOST_PRIMS {
            return Err("the file has more than 400000 parts".into());
        }
        if !p.is_active().unwrap_or(true) || p.is_abstract().unwrap_or(false) {
            continue;
        }
        let kind = kind(&p);
        if matches!(kind.as_str(), "Material" | "Shader" | "NodeGraph" | "GeomSubset") {
            continue;
        }
        let (own, alone) = own_place(&p);
        let m = if alone { own } else { above * own };
        w.places.insert(p.path().clone(), m);
        let material = bound(&p, &material);
        let mut body = body;
        if has(&p, "PhysicsRigidBodyAPI") && number(&p, "physics:rigidBodyEnabled").is_none_or(|v| v > 0.5) {
            body = Some(w.bodies.len());
            w.bodies.push((p.path().clone(), m));
        }
        if kind.starts_with("Physics") && kind.ends_with("Joint") {
            let [a, b] = ["physics:body0", "physics:body1"].map(|n| targets(&p, n).into_iter().next());
            w.joints.push(Joint { spot: p.path().clone(), bodies: [a, b] });
            continue;
        }
        seen &= word(&p, "visibility").is_none_or(|v| v != "invisible") && word(&p, "purpose").is_none_or(|v| v != "guide" && v != "proxy") && !is_extra(&name_of(p.path()));
        match kind.as_str() {
            "Mesh" if seen => w.shapes.push((p.clone(), m, body, material.as_ref().map(|m| m.0.clone()))),
            // Simple shapes that only say where something is solid are not seen.
            "Cube" | "Sphere" | "Cylinder" | "Cone" | "Capsule" if seen && !has(&p, "PhysicsCollisionAPI") => w.shapes.push((p.clone(), m, body, material.as_ref().map(|m| m.0.clone()))),
            "SkelRoot" => w.skins += 1,
            "PointInstancer" => {
                w.copies += 1;
                continue;
            }
            _ => {}
        }
        for c in p.children().map_err(|e| e.to_string())?.into_iter().rev() {
            open.push((c, m, body, material.clone(), seen));
        }
    }
    Ok(w)
}

/// One value for each corner of each face, however the file spreads them.
struct Spread<T> {
    values: Vec<T>,
    indices: Vec<i32>,
    way: Way,
}
#[derive(Clone, Copy, PartialEq)]
enum Way {
    One,
    Face,
    Point,
    Corner,
}

impl<T: Copy> Spread<T> {
    fn read(p: &Prim, name: &str, take: impl Fn(Option<Value>) -> Vec<T>, usual: Way) -> Option<Self> {
        let values = take(value(p, name));
        if values.is_empty() {
            return None;
        }
        let way = match p.attribute(name).metadata::<Value>("interpolation").ok().flatten() {
            Some(Value::Token(t)) => match t.as_str() {
                "constant" => Way::One,
                "uniform" => Way::Face,
                "vertex" | "varying" => Way::Point,
                "faceVarying" => Way::Corner,
                _ => usual,
            },
            _ => usual,
        };
        Some(Self { values, indices: whole(p, &format!("{name}:indices")), way })
    }
    fn slot(&self, face: usize, point: usize, corner: usize) -> u32 {
        let i = match self.way {
            Way::One => 0,
            Way::Face => face,
            Way::Point => point,
            Way::Corner => corner,
        };
        if self.indices.is_empty() { i as u32 } else { self.indices.get(i).map_or(u32::MAX, |i| *i as u32) }
    }
    fn get(&self, slot: u32) -> Option<T> {
        self.values.get(slot as usize).copied()
    }
}

/// Cut a face with many corners into triangles, also when it is not round.
fn triangles(points: &[Vec3], normal: Vec3, out: &mut Vec<[usize; 3]>) {
    let n = points.len();
    let fan = |out: &mut Vec<[usize; 3]>| out.extend((1..n.saturating_sub(1)).map(|i| [0, i, i + 1]));
    if n <= 3 || n > 600 || normal == Vec3::ZERO {
        return fan(out);
    }
    let side = normal.any_orthonormal_vector();
    let up = normal.cross(side);
    let flat: Vec<Vec2> = points.iter().map(|p| Vec2::new(p.dot(side), p.dot(up))).collect();
    let area = |a: usize, b: usize, c: usize| (flat[b] - flat[a]).perp_dot(flat[c] - flat[a]);
    if (0..n).all(|i| area(i, (i + 1) % n, (i + 2) % n) >= 0.0) {
        return fan(out);
    }
    let mut left: Vec<usize> = (0..n).collect();
    while left.len() > 3 {
        let k = left.len();
        let ear = (0..k).find(|i| {
            let (a, b, c) = (left[(i + k - 1) % k], left[*i], left[(i + 1) % k]);
            area(a, b, c) > 0.0 && left.iter().all(|p| [a, b, c].contains(p) || !(area(a, b, *p) >= 0.0 && area(b, c, *p) >= 0.0 && area(c, a, *p) >= 0.0))
        });
        // Nothing fits in damaged faces. Any corner is better than a hole.
        let i = ear.unwrap_or(1);
        out.push([left[(i + k - 1) % k], left[i], left[(i + 1) % k]]);
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
}

/// The simple shapes of the format as points, faces and normals.
fn simple(p: &Prim, kind: &str) -> Option<(Vec<Vec3>, Vec<[usize; 3]>, Vec<Vec3>)> {
    let num = |n: &str, usual: f32| number(p, n).map_or(usual, |v| v as f32);
    let (mut pos, mut tris, mut normal) = (vec![], vec![], vec![]);
    if kind == "Cube" {
        let h = num("size", 2.0) * 0.5;
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let (a, from) = (n.any_orthonormal_vector(), pos.len());
            let b = n.cross(a);
            pos.extend([-a - b, a - b, a + b, b - a].map(|v| (v + n) * h));
            normal.extend([n; 4]);
            tris.extend([[from, from + 1, from + 2], [from, from + 2, from + 3]]);
        }
        return Some((pos, tris, normal));
    }
    let (r, h) = (num("radius", if kind == "Capsule" { 0.5 } else { 1.0 }), num("height", if kind == "Capsule" { 1.0 } else { 2.0 }) * 0.5);
    // The outline from below to above: how far out, how high, and where it looks.
    let round = |from: f32, to: f32, at: f32| (0..=8).map(move |i| {
        let a = (from + (to - from) * i as f32 / 8.0).to_radians();
        (a.cos() * r, at + a.sin() * r, a.cos(), a.sin())
    });
    let outline: Vec<(f32, f32, f32, f32)> = match kind {
        "Sphere" => round(-90.0, 90.0, 0.0).collect(),
        "Capsule" => round(-90.0, 0.0, -h).chain(round(0.0, 90.0, h)).collect(),
        "Cylinder" => vec![(0.0, -h, 0.0, -1.0), (r, -h, 0.0, -1.0), (r, -h, 1.0, 0.0), (r, h, 1.0, 0.0), (r, h, 0.0, 1.0), (0.0, h, 0.0, 1.0)],
        "Cone" => {
            let n = Vec2::new(2.0 * h, r).normalize_or_zero();
            vec![(0.0, -h, 0.0, -1.0), (r, -h, 0.0, -1.0), (r, -h, n.x, n.y), (0.0, h, n.x, n.y)]
        }
        _ => return None,
    };
    let axis = word(p, "axis").unwrap_or("Z".into());
    let way = |v: Vec3| match axis.as_str() {
        "X" => Vec3::new(v.z, v.x, v.y),
        "Y" => Vec3::new(v.y, v.z, v.x),
        _ => v,
    };
    const AROUND: usize = 32;
    for (out, z, nr, nz) in &outline {
        for i in 0..=AROUND {
            let (s, c) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
            pos.push(way(Vec3::new(c * out, s * out, *z)));
            normal.push(way(Vec3::new(c * nr, s * nr, *nz)));
        }
    }
    for ring in 0..outline.len() - 1 {
        for i in 0..AROUND {
            let a = ring * (AROUND + 1) + i;
            let b = a + AROUND + 1;
            tris.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
        }
    }
    Some((pos, tris, normal))
}

// Joints

/// Where a joint sits on one of its two bodies.
fn frame(stage: &Stage, w: &Walk, j: &Joint, side: usize) -> Option<DMat4> {
    let p = stage.prim(j.spot.clone()).ok()?;
    let at = three(&p, &format!("physics:localPos{side}")).unwrap_or(DVec3::ZERO);
    let turn = value(&p, &format!("physics:localRot{side}")).as_ref().and_then(as_turn).unwrap_or(DQuat::IDENTITY);
    let body = match &j.bodies[side] {
        Some(b) => *w.places.get(b)?,
        None => DMat4::IDENTITY,
    };
    // A body that is made larger has its joint further out, but the joint itself stays as it is.
    let (_, r, _) = body.to_scale_rotation_translation();
    Some(DMat4::from_rotation_translation(r * turn, body.transform_point3(at)))
}

/// Order the bodies into a tree that hangs on the joints, and give each a bone.
fn hang(stage: &Stage, w: &Walk, fix: DMat4, raw: &mut Raw, notes: &mut Vec<String>) -> Option<Vec<usize>> {
    let (n, metres) = (w.bodies.len(), fix.to_scale_rotation_translation().0.x);
    let turns = |j: &Joint| ["PhysicsRevoluteJoint", "PhysicsPrismaticJoint"].contains(&stage.prim(j.spot.clone()).map_or(String::new(), |p| kind(&p)).as_str());
    if n == 0 || n > MOST_BODIES || !w.joints.iter().any(turns) {
        return None;
    }
    // A joint may name a part inside of the body.
    let body = |s: &Option<Spot>| s.as_ref().and_then(|s| w.bodies.iter().enumerate().filter(|(_, b)| s.has_prefix(&b.0)).max_by_key(|(_, b)| b.0.prim_element_count()).map(|(i, _)| i));
    let ends: Vec<[Option<usize>; 2]> = w.joints.iter().map(|j| [body(&j.bodies[0]), body(&j.bodies[1])]).collect();
    // Begin with what is fixed to the world, then with what only carries others.
    let mut first: Vec<usize> = ends.iter().filter_map(|e| if let [None, Some(b)] | [Some(b), None] = e { Some(*b) } else { None }).collect();
    let fixed = first.clone();
    let mut rest: Vec<usize> = (0..n).filter(|i| !first.contains(i)).collect();
    rest.sort_by_key(|i| ends.iter().filter(|e| e[1] == Some(*i)).count());
    first.extend(rest);
    let mut bone_of = vec![usize::MAX; n];
    let mut world: Vec<DMat4> = vec![];
    let (mut used, mut free) = (vec![false; ends.len()], 0);
    let mut mimics: Vec<(usize, Spot, f64, f64)> = vec![];
    let mut by_spot: HashMap<Spot, usize> = HashMap::new();
    let mut names: HashMap<String, u32> = HashMap::new();
    for start in first {
        if bone_of[start] != usize::MAX {
            continue;
        }
        // The joint to the world may move as well, as on a slide.
        let to_world = fixed.contains(&start).then(|| ends.iter().position(|e| matches!(e, [None, Some(b)] | [Some(b), None] if *b == start))).flatten();
        let mut open = std::collections::VecDeque::from([(start, None::<usize>, to_world)]);
        while let Some((b, parent, joint)) = open.pop_front() {
            if bone_of[b] != usize::MAX {
                continue;
            }
            let bone = raw.bones.len();
            bone_of[b] = bone;
            let (_, r, t) = w.bodies[b].1.to_scale_rotation_translation();
            let mut place = DMat4::from_rotation_translation(r, t);
            if let Some(i) = joint {
                used[i] = true;
                let j = &w.joints[i];
                let child = if ends[i][1] == Some(b) { 1 } else { 0 };
                let p = stage.prim(j.spot.clone()).ok()?;
                let kind = kind(&p);
                if let (Some(own), Some(other)) = (frame(stage, w, j, child), frame(stage, w, j, 1 - child))
                    && turns(j)
                {
                    place = own;
                    let slides = kind == "PhysicsPrismaticJoint";
                    let axis = match word(&p, "physics:axis").as_deref() {
                        Some("Y") => DVec3::Y,
                        Some("Z") => DVec3::Z,
                        _ => DVec3::X,
                    };
                    // From the second body seen from the first, which is how the limits are meant.
                    let (one, two) = if child == 1 { (other, own) } else { (own, other) };
                    let between = one.inverse() * two;
                    let (_, turn, at) = between.to_scale_rotation_translation();
                    let now = if slides { at.dot(axis) * metres } else {
                        let along = DVec3::new(turn.x, turn.y, turn.z).dot(axis);
                        let a = (2.0 * along.atan2(turn.w)).to_degrees();
                        (a + 180.0).rem_euclid(360.0) - 180.0
                    };
                    let limit = |n: &str| number(&p, n).filter(|v| v.is_finite() && v.abs() < 1e6).map(|v| if slides { v * metres } else { v } as f32);
                    let (mut low, mut high) = (limit("physics:lowerLimit"), limit("physics:upperLimit"));
                    if let (Some(a), Some(b)) = (low, high) && a > b {
                        // Written the wrong way round means that it is held.
                        (low, high) = (Some(now as f32), Some(now as f32));
                    }
                    let given = name_of(&j.spot);
                    let count = names.entry(given.clone()).or_insert(0);
                    *count += 1;
                    for around in ["rotX", "rotY", "rotZ", "transX", "transY", "transZ"] {
                        if let Some(t) = targets(&p, &format!("physxMimicJoint:{around}:referenceJoint")).into_iter().next() {
                            let g = |n: &str| number(&p, &format!("physxMimicJoint:{around}:{n}")).unwrap_or(0.0);
                            mimics.push((raw.hinges.len(), t, -g("gearing"), -g("offset")));
                        }
                    }
                    by_spot.insert(j.spot.clone(), raw.hinges.len());
                    raw.hinges.push(Hinge {
                        bone: bone as u16,
                        name: if *count > 1 { format!("{given} {count}") } else { given },
                        slides,
                        // The first body hangs on the second here, so it goes the other way.
                        axis: (axis * if child == 1 { 1.0 } else { -1.0 }).as_vec3().to_array(),
                        rest: now as f32,
                        low,
                        high,
                        follows: None,
                    });
                } else if !["PhysicsFixedJoint", "PhysicsRevoluteJoint", "PhysicsPrismaticJoint"].contains(&kind.as_str()) {
                    free += 1;
                }
            }
            raw.bones.push(Bone { name: name_of(&w.bodies[b].0), parent: parent.map(|p| p as u16) });
            // The engine measures upwards in metres.
            let m = fix * place;
            let (_, r, t) = m.to_scale_rotation_translation();
            let m = DMat4::from_rotation_translation(r, t);
            world.push(m);
            let local = parent.map_or(m, |p| world[p].inverse() * m);
            let (_, r, t) = local.to_scale_rotation_translation();
            raw.rest.push(Place::new(t.as_vec3(), Quat::from_array(r.as_quat().to_array()).normalize(), Vec3::ONE));
            for (i, e) in ends.iter().enumerate() {
                if let [Some(x), Some(y)] = *e && x != y && !used[i] && (x == b || y == b) {
                    open.push_back((if x == b { y } else { x }, Some(bone), Some(i)));
                }
            }
        }
    }
    for (h, spot, k, more) in mimics {
        if let Some(to) = by_spot.get(&spot).filter(|t| **t != h) {
            // An angle on both sides stays one. Slides were turned into metres above.
            let (own, other) = (raw.hinges[h].slides, raw.hinges[*to].slides);
            let unit = if own { metres } else { 1.0 } / if other { metres } else { 1.0 };
            raw.hinges[h].follows = Some(Follow { hinge: *to as u16, times: (k * unit) as f32, plus: (more * if own { metres } else { 1.0 }) as f32 });
        }
    }
    let loops = (0..ends.len()).filter(|i| !used[*i] && matches!(ends[*i], [Some(a), Some(b)] if a != b) && turns(&w.joints[*i])).count();
    if loops > 0 {
        notes.push(format!("{loops} of its joints close a ring of parts. Those parts don't pull each other along"));
    }
    if free > 0 {
        notes.push(format!("{free} of its joints turn in every direction, such as balls in sockets, and stay as they are"));
    }
    Some(bone_of)
}

// The whole

pub fn read(path: &Path, most_pixels: u32, notes: &mut Vec<String>) -> Result<Parts, String> {
    let name = path.to_str().ok_or("the path has letters that can't be read")?;
    let stage = Stage::builder().open(name).map_err(|e| format!("the file can't be read: {e}"))?;
    let w = walk(&stage)?;
    if w.shapes.is_empty() {
        return Err(match stage.composition_errors().first() {
            Some(e) => format!("the file has no shapes, because something that it needs is missing: {e}"),
            None => "the file has no shapes".into(),
        });
    }
    let unit = stage.stage_metadata("metersPerUnit").ok().flatten().as_ref().and_then(as_number).filter(|v| *v > 0.0).unwrap_or(0.01);
    let z_up = matches!(stage.stage_metadata("upAxis").ok().flatten(), Some(Value::Token(t)) if t.as_str() == "Z");
    let fix = if z_up { DMat4::from_rotation_x(-90f64.to_radians()) } else { DMat4::IDENTITY } * DMat4::from_scale(DVec3::splat(unit));

    let mut raw = Raw::default();
    let bone_of = hang(&stage, &w, fix, &mut raw, notes);
    if bone_of.is_some() {
        // What belongs to no body stands still with the rest.
        let back: Vec<Mat4> = raw.globals().iter().map(|m| m.inverse()).collect();
        for (i, m) in back.into_iter().enumerate() {
            raw.joint(i, m);
        }
        let still = raw.bones.len();
        raw.bones.push(Bone { name: "still".into(), parent: None });
        raw.rest.push(Place::default());
        raw.joint(still, Mat4::IDENTITY);
    }

    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut maker = Maker { stage: &stage, folder: folder.canonicalize().map_err(|e| e.to_string())?, missing: HashSet::new() };
    let mut looks: Vec<Look> = vec![];
    let mut look_of: HashMap<Spot, usize> = HashMap::new();
    let plain = |looks: &mut Vec<Look>, l: Look| looks.iter().position(|o| *o == l).unwrap_or_else(|| {
        looks.push(l);
        looks.len() - 1
    });
    let mut pieces = vec![];
    let (mut odd, mut bare) = (0, 0);
    for (p, place, body, material) in &w.shapes {
        let m = (fix * *place).as_mat4();
        if !m.is_finite() || m.determinant() == 0.0 {
            continue;
        }
        let nm = m.inverse().transpose();
        let share = bone_of.as_ref().map(|b| Share::new(vec![(body.map_or(raw.bones.len() - 1, |i| b[i]) as u16, 1.0)]));
        let mut find = |spot: &Option<Spot>, looks: &mut Vec<Look>| -> usize {
            if let Some(s) = spot {
                if let Some(i) = look_of.get(s) {
                    return *i;
                }
                if let Some(l) = maker.look(s) {
                    let i = plain(looks, l);
                    look_of.insert(s.clone(), i);
                    return i;
                }
            }
            bare += 1;
            let c = value(p, "primvars:displayColor").as_ref().and_then(as_three).map_or([0.5; 3], |c| c.as_vec3().to_array());
            plain(looks, Look::plain("plain", c))
        };
        let kind = kind(p);
        let mirrored = m.determinant() < 0.0;
        if kind != "Mesh" {
            let Some((pos, tris, normal)) = simple(p, &kind) else { continue };
            let material = find(material, &mut looks);
            pieces.push(Piece {
                name: name_of(p.path()),
                material,
                normal: normal.iter().map(|n| nm.transform_vector3(*n).normalize_or_zero()).collect(),
                shares: share.map_or(vec![], |s| vec![s; pos.len()]),
                pos: pos.iter().map(|v| m.transform_point3(*v)).collect(),
                indices: tris.iter().flat_map(|t| if mirrored { [t[0], t[2], t[1]] } else { *t }).map(|i| i as u32).collect(),
                ..Default::default()
            });
            continue;
        }
        let points = many3(value(p, "points"));
        let (counts, corners) = (whole(p, "faceVertexCounts"), whole(p, "faceVertexIndices"));
        let sum: usize = counts.iter().map(|c| (*c).max(0) as usize).sum();
        if points.is_empty() || sum != corners.len() || corners.iter().any(|i| *i < 0 || *i as usize >= points.len()) {
            odd += 1;
            continue;
        }
        let flip = mirrored != (word(p, "orientation").as_deref() == Some("leftHanded"));
        let normals = Spread::read(p, "primvars:normals", many3, Way::One).or_else(|| Spread::read(p, "normals", many3, Way::Point));
        let flat = normals.is_none() && word(p, "subdivisionScheme").as_deref() == Some("none");
        // The set of positions in the picture that most programs write first.
        let uvs = ["primvars:st", "primvars:st0", "primvars:st_0", "primvars:UVMap", "primvars:uv", "primvars:st1", "primvars:map1"].iter().find_map(|n| Spread::read(p, n, many2, Way::Point));
        let holes: HashSet<i32> = whole(p, "holeIndices").into_iter().collect();

        // Which material each face has.
        let all = find(material, &mut looks);
        let mut face_look = vec![all; counts.len()];
        for s in p.children().unwrap_or_default().iter().filter(|c| self::kind(c) == "GeomSubset") {
            if word(s, "elementType").is_some_and(|t| t != "face") {
                continue;
            }
            if let Some((spot, _)) = bound(s, &None) {
                let i = find(&Some(spot), &mut looks);
                for f in whole(s, "indices") {
                    if let Some(l) = face_look.get_mut(f as usize) {
                        *l = i;
                    }
                }
            }
        }

        type Key = (u32, u32, u32);
        let mut parts: BTreeMap<usize, (Piece, HashMap<Key, u32>)> = BTreeMap::new();
        let (mut start, mut cut) = (0, vec![]);
        for (f, count) in counts.iter().enumerate() {
            let count = (*count).max(0) as usize;
            let own = &corners[start..start + count];
            let from = start;
            start += count;
            if count < 3 || holes.contains(&(f as i32)) {
                continue;
            }
            let around: Vec<Vec3> = own.iter().map(|i| points[*i as usize]).collect();
            let normal = (0..count).map(|i| (around[i] - around[0]).cross(around[(i + 1) % count] - around[0])).sum::<Vec3>().normalize_or_zero();
            cut.clear();
            triangles(&around, normal, &mut cut);
            let look = face_look[f];
            let (piece, known) = parts.entry(look).or_insert_with(|| (Piece { name: name_of(p.path()), material: look, ..Default::default() }, HashMap::new()));
            let (scale, turn, offset) = looks[look].placing;
            let (sin, cos) = turn.to_radians().sin_cos();
            for t in &cut {
                for i in if flip { [t[0], t[2], t[1]] } else { *t } {
                    let (point, corner) = (own[i] as usize, from + i);
                    let key = (
                        point as u32,
                        normals.as_ref().map_or(if flat { f as u32 } else { 0 }, |n| n.slot(f, point, corner)),
                        uvs.as_ref().map_or(0, |u| u.slot(f, point, corner)),
                    );
                    let index = *known.entry(key).or_insert_with(|| {
                        piece.pos.push(m.transform_point3(points[point]));
                        let facing = if flip { -normal } else { normal } * if mirrored { -1.0 } else { 1.0 };
                        if let Some(n) = &normals {
                            piece.normal.push(nm.transform_vector3(n.get(key.1).unwrap_or(normal)).normalize_or_zero());
                        } else if flat {
                            piece.normal.push(nm.transform_vector3(facing).normalize_or_zero());
                        }
                        if let Some(u) = &uvs {
                            let v = u.get(key.2).unwrap_or_default() * scale;
                            let v = Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos) + offset;
                            // Pictures count from the top here.
                            piece.uv.push(Vec2::new(v.x, 1.0 - v.y));
                        }
                        if let Some(s) = share {
                            piece.shares.push(s);
                        }
                        piece.pos.len() as u32 - 1
                    });
                    piece.indices.push(index);
                }
            }
        }
        pieces.extend(parts.into_values().map(|p| p.0));
    }

    // Large pictures take the longest, so they are read side by side, each once.
    let files: Vec<PathBuf> = looks.iter().flat_map(Look::pictures).map(|u| u.file.clone()).collect::<HashSet<_>>().into_iter().collect();
    let pictures = open_all(&files, most_pixels, &mut maker.missing);
    let recipes = looks.iter().map(|l| l.recipe(&pictures)).collect();
    let see_through: Vec<&str> = looks.iter().filter(|l| l.glass || l.opacity < 0.95 && l.opacity_picture.is_none()).map(|l| l.name.as_str()).collect();
    if !see_through.is_empty() {
        notes.push(format!("see-through parts are drawn as dark glass for now: {}", see_through.join(", ")));
    }
    if !maker.missing.is_empty() {
        let mut all: Vec<_> = maker.missing.into_iter().collect();
        all.sort();
        notes.push(format!("these pictures were not found: {}", all.join(", ")));
    }
    for (n, what) in [(odd, "shapes are damaged and left out"), (bare, "shapes have no material and are plain"), (w.skins, "bodies with skin keep their resting pose"), (w.copies, "groups of scattered copies are left out")] {
        if n > 0 {
            notes.push(format!("{n} {what}"));
        }
    }
    if !raw.hinges.is_empty() {
        let names: Vec<&str> = raw.hinges.iter().filter(|h| h.follows.is_none()).map(|h| h.name.as_str()).collect();
        let more = names.len().saturating_sub(12);
        notes.push(format!("moving parts: {}{}", names[..names.len() - more].join(", "), if more > 0 { format!(" and {more} more") } else { String::new() }));
    }
    Ok((pieces, recipes, raw))
}

fn open_all(files: &[PathBuf], most: u32, missing: &mut HashSet<String>) -> HashMap<PathBuf, Arc<RgbaImage>> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Each can take 100 MB while it is open.
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 6).min(files.len().max(1));
    let done: Vec<(usize, Result<RgbaImage, String>)> = std::thread::scope(|t| {
        let all: Vec<_> = (0..workers).map(|_| t.spawn(|| {
            let mut own = vec![];
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(f) = files.get(i) else { return own };
                own.push((i, open_picture(f).map(|p| smaller(p, most))));
            }
        })).collect();
        all.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut out = HashMap::new();
    for (i, p) in done {
        match p {
            Ok(p) => drop(out.insert(files[i].clone(), Arc::new(p))),
            Err(_) => drop(missing.insert(files[i].file_name().unwrap_or_default().to_string_lossy().into_owned())),
        }
    }
    out
}

/// A picture of one colour needs no more than a few pixels, and no picture more than what was asked for.
fn smaller(p: RgbaImage, most: u32) -> RgbaImage {
    let first = *p.get_pixel(0, 0);
    if p.width() > 4 && p.pixels().all(|q| *q == first) {
        return RgbaImage::from_pixel(4, 4, first);
    }
    let side = p.width().max(p.height());
    if side <= most {
        return p;
    }
    let fit = |v: u32| ((v as u64 * most as u64 / side as u64) as u32).max(1);
    image::imageops::thumbnail(&p, fit(p.width()), fit(p.height()))
}

impl Look {
    fn recipe(&self, all: &HashMap<PathBuf, Arc<RgbaImage>>) -> Recipe {
        let whole = |u: &Option<Used>| u.as_ref().and_then(|u| all.get(&u.file).cloned());
        let one = |u: &Option<Used>| u.as_ref().and_then(|u| Some(Channel { picture: all.get(&u.file)?.clone(), channel: u.channel, invert: false }));
        let clear = self.glass || self.opacity < 0.95 && self.opacity_picture.is_none();
        // See-through things can't be drawn yet. Dark and smooth comes closest.
        let dim = if clear { 0.25 } else { 1.0 };
        let holes = self.opacity_picture.is_some();
        Recipe {
            name: self.name.clone(),
            color: [self.color[0] * dim, self.color[1] * dim, self.color[2] * dim, 1.0],
            color_picture: whole(&self.color_picture),
            opacity: one(&self.opacity_picture),
            normal: whole(&self.normal),
            normal_down: self.normal.as_ref().is_some_and(|n| n.flipped),
            normal_strength: self.bumps,
            roughness: if clear { self.roughness.min(0.1) } else { self.roughness },
            rough_picture: one(&self.rough).filter(|_| !clear),
            metal: self.metal,
            metal_picture: one(&self.metal_picture),
            shade: one(&self.shade),
            glow: self.glow.map(|v| v.clamp(0.0, 20.0)),
            glow_picture: whole(&self.glow_picture),
            cutout: holes,
            cutoff: if self.cutoff > 0.0 { self.cutoff } else { 0.5 },
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::assets::Reading;

    /// A cupboard with a door on a hinge and a drawer that slides, in centimetres and with Z up.
    pub const CUPBOARD: &str = r#"#usda 1.0
(
    defaultPrim = "Cupboard"
    metersPerUnit = 0.01
    upAxis = "Z"
)
def Xform "Cupboard" (prepend apiSchemas = ["PhysicsArticulationRootAPI"])
{
    def Xform "Body" (prepend apiSchemas = ["PhysicsRigidBodyAPI"])
    {
        def Cube "Box" (prepend apiSchemas = ["MaterialBindingAPI"])
        {
            double size = 1
            double3 xformOp:translate = (0, 0, 50)
            double3 xformOp:scale = (80, 40, 100)
            uniform token[] xformOpOrder = ["xformOp:translate", "xformOp:scale"]
            rel material:binding = </Cupboard/Looks/Wood>
        }
    }
    def Xform "Door" (prepend apiSchemas = ["PhysicsRigidBodyAPI"])
    {
        double3 xformOp:translate = (-40, -21, 50)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        def Mesh "Board" (prepend apiSchemas = ["MaterialBindingAPI"])
        {
            int[] faceVertexCounts = [4, 4, 4, 4, 4, 4]
            int[] faceVertexIndices = [0, 1, 2, 3, 7, 6, 5, 4, 0, 4, 5, 1, 1, 5, 6, 2, 2, 6, 7, 3, 3, 7, 4, 0]
            point3f[] points = [(0, -1, -50), (80, -1, -50), (80, -1, 50), (0, -1, 50), (0, 1, -50), (80, 1, -50), (80, 1, 50), (0, 1, 50)]
            uniform token subdivisionScheme = "none"
            rel material:binding = </Cupboard/Looks/Paint>
        }
    }
    def Xform "Drawer" (prepend apiSchemas = ["PhysicsRigidBodyAPI"])
    {
        def Cube "Box"
        {
            double size = 10
            double3 xformOp:translate = (0, 0, 105)
            uniform token[] xformOpOrder = ["xformOp:translate"]
        }
    }
    def PhysicsRevoluteJoint "door_hinge"
    {
        uniform token physics:axis = "Z"
        rel physics:body0 = </Cupboard/Body>
        rel physics:body1 = </Cupboard/Door>
        point3f physics:localPos0 = (-40, -21, 50)
        point3f physics:localPos1 = (0, 0, 0)
        float physics:lowerLimit = -110
        float physics:upperLimit = 0
    }
    def PhysicsPrismaticJoint "drawer_slide"
    {
        uniform token physics:axis = "Y"
        rel physics:body0 = </Cupboard/Body>
        rel physics:body1 = </Cupboard/Drawer>
        float physics:lowerLimit = -30
        float physics:upperLimit = 0
    }
    def Scope "Looks"
    {
        def Material "Wood"
        {
            token outputs:surface.connect = </Cupboard/Looks/Wood/Shader.outputs:surface>
            def Shader "Shader"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.4, 0.2, 0.1)
                float inputs:roughness = 0.7
                token outputs:surface
            }
        }
        def Material "Paint"
        {
            token outputs:surface.connect = </Cupboard/Looks/Paint/Shader.outputs:surface>
            def Shader "Shader"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.1, 0.3, 0.8)
                float inputs:metallic = 1
                token outputs:surface
            }
        }
    }
}
"#;

    #[test]
    fn a_cupboard_opens_its_door_and_its_drawer() {
        let f = std::env::temp_dir().join(format!("railshot-usd-{}", std::process::id()));
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join("cupboard.usda"), CUPBOARD).unwrap();
        let i = crate::import::read(&f.join("cupboard.usda"), Reading::default()).unwrap();
        let _ = std::fs::remove_dir_all(f);
        // 80 cm wide, 110 high with the drawer, and 42 deep with the door.
        assert!((i.model.size - Vec3::new(0.8, 1.1, 0.42)).length() < 1e-3, "{:?}", i.model.size);
        let rig = i.model.rig.as_ref().unwrap();
        assert_eq!(rig.hinges.len(), 2, "{:?}", rig.hinges);
        let (door, drawer) = (rig.hinge("door_hinge").unwrap(), rig.hinge("drawer_slide").unwrap());
        assert!((rig.hinges[door].low.unwrap() + 110.0).abs() < 1e-3 && rig.hinges[door].high.unwrap().abs() < 1e-3);
        assert!(rig.hinges[drawer].slides && (rig.hinges[drawer].low.unwrap() + 0.3).abs() < 1e-4, "{:?}", rig.hinges[drawer]);
        // The outer edge of the door, before and after a quarter turn. It swings out to the front, which is +Z here.
        let edge = |joints: &[(&str, f32)]| {
            let figure = rig.still(None, &joints.iter().map(|j| (j.0.to_string(), j.1)).collect());
            let bone = rig.hinges[door].bone as usize;
            (0..i.model.mesh.vertices.len()).filter(|v| rig.bone_of(*v) == bone).map(|v| rig.moved(&figure, v, Vec3::from(i.model.mesh.vertices[v].pos) * i.model.size)).fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(p), a.1.max(p)))
        };
        let (shut, open) = (edge(&[]), edge(&[("door_hinge", -90.0)]));
        assert!((shut.1.x - shut.0.x - 0.8).abs() < 1e-3 && (shut.1.z - shut.0.z - 0.02).abs() < 1e-3, "{shut:?}");
        assert!((open.1.x - open.0.x - 0.02).abs() < 1e-3 && (open.1.z - open.0.z - 0.8).abs() < 1e-3, "{open:?}");
        assert!(open.1.z > shut.1.z + 0.7, "it opens to the front: {shut:?} {open:?}");
        let out = {
            let bone = rig.hinges[drawer].bone as usize;
            let v = (0..i.model.mesh.vertices.len()).find(|v| rig.bone_of(*v) == bone).unwrap();
            let at = Vec3::from(i.model.mesh.vertices[v].pos) * i.model.size;
            rig.moved(&rig.still(None, &[("drawer_slide".to_string(), -0.3)].into()), v, at) - at
        };
        assert!((out - Vec3::Z * 0.3).length() < 1e-4, "{out:?}");
        // Further than its limit it doesn't go.
        assert_eq!(edge(&[("door_hinge", -110.0)]), edge(&[("door_hinge", -170.0)]));
        assert!(i.recipes.len() >= 2);
    }

    /// `USD=file cargo test -p railshot a_real_usd -- --ignored --nocapture` tells what becomes of a file.
    #[test]
    #[ignore]
    fn a_real_usd_file() {
        for path in std::env::var("USD").unwrap().split(':') {
            let t = std::time::Instant::now();
            let i = crate::import::read(Path::new(path), Reading::default()).unwrap();
            println!("{path}\n  {:.2?}, {:?} m, {} triangles, {} materials, {} notes", t.elapsed(), i.model.size, i.model.mesh.indices.len() / 3, i.recipes.len(), i.notes.len());
            i.notes.iter().for_each(|n| println!("  note: {n}"));
            for h in i.model.rig.iter().flat_map(|r| &r.hinges) {
                let (r, m) = (i.model.rig.as_ref().unwrap(), &i.model);
                let to = if h.high.unwrap_or(1.0) - h.rest > 0.01 { h.high.unwrap_or(30.0) } else { h.low.unwrap_or(-30.0) };
                let (old, new) = (r.still(None, &Default::default()), r.still(None, &[(h.name.clone(), to)].into()));
                let far = |v: usize| { let at = Vec3::from(m.mesh.vertices[v].pos) * m.size; r.moved(&old, v, at).distance(r.moved(&new, v, at)) };
                let all: Vec<f32> = (0..m.mesh.vertices.len()).map(far).collect();
                println!("  {} {} {:?}..{:?} now {}: {} of {} corners move, up to {:.3} m", h.name, if h.slides { "slides" } else { "turns" }, h.low, h.high, h.rest, all.iter().filter(|d| **d > 1e-5).count(), all.len(), all.iter().fold(0f32, |a, b| a.max(*b)));
            }
        }
    }
}
