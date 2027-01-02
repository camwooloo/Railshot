//! A scene as a Roblox place.

use super::values::{self, color};
use super::{STUDS, Side, part, source};
use crate::assets::Library;
use crate::kit::solids::{self, Form, Solid};
use crate::scene::{LightKind, Material, Object, Rgb, Scene, Shape};
use glam::{Mat3, Quat, Vec3, vec3};
use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rbx_types::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// More parts than this for one building block are too many for what they show.
const MOST_SOLIDS: usize = 110;
/// From here on, phones and old computers get slow.
const MANY_PARTS: usize = 15_000;
const LONGEST_VALUE: usize = 150_000;
/// The side of one cell of Roblox's terrain.
const CELL: f32 = 4.0;
/// Cells along one side of the terrain. More would take very long to make.
const MOST_CELLS: usize = 1024;

#[derive(Default, Debug)]
pub struct Report {
    pub parts: usize,
    pub scripts: Vec<String>,
    pub notes: Vec<String>,
    /// Scripts that can't be read, with the line.
    pub mistakes: Vec<String>,
}

impl Report {
    fn note(&mut self, words: String) {
        if !self.notes.contains(&words) {
            self.notes.push(words);
        }
    }
}

/// What the engine's own ready-made scripts are on Roblox: the tag, and the script that looks for it.
const SAME: [(&str, &str, &str); 11] = [
    ("coin", "Coin", "coins.server"),
    ("spring", "Spring", "springs.client"),
    ("hazard", "Hazard", "hazards.server"),
    ("checkpoint", "Checkpoint", "checkpoints.server"),
    ("goal", "Goal", "goal.server"),
    ("mover", "Mover", "movers.server"),
    ("spinner", "Spinner", "spinners.client"),
    ("crumble", "Crumble", "crumble.server"),
    ("door", "Door", "doors.server"),
    ("key", "Key", "doors.server"),
    ("heart", "Heart", "hazards.server"),
];

/// Everything but the rocks and metal that Roblox draws much like this engine does.
fn material(m: Material) -> (&'static str, Rgb) {
    let c = Rgb::hex;
    match m {
        Material::Stone => ("Slate", c(0x6a6866)),
        Material::Flagstone => ("Pavement", c(0x7d7a75)),
        Material::EmberBasalt => ("CrackedLava", c(0x2c2626)),
        Material::Steel => ("Metal", c(0x9a9da1)),
        Material::Iron => ("CorrodedMetal", c(0x55524f)),
        Material::Gold => ("Foil", c(0xd6a645)),
        Material::Ceramic => ("SmoothPlastic", c(0xe6e4df)),
        Material::Walnut => ("WoodPlanks", c(0x6e4a30)),
        Material::Polymer => ("Plastic", c(0x3a3d42)),
        Material::Plain => ("SmoothPlastic", c(0xbfbfbf)),
        Material::Plaster => ("Plaster", c(0xd8d2c6)),
        Material::Glowing => ("Neon", c(0xfff2d8)),
        Material::Cobblestone => ("Cobblestone", c(0x807b74)),
        Material::Bricks => ("Brick", c(0x8f5a45)),
        Material::RoofTiles => ("ClayRoofTiles", c(0x8a4b3a)),
        Material::Grass => ("Grass", c(0x5f8a3c)),
    }
}
/// The engine's material that looks most like one of Roblox's.
pub fn material_back(name: &str) -> Material {
    match name {
        "Slate" | "Rock" | "Basalt" | "Granite" | "Limestone" | "Sandstone" | "Concrete"
        | "Salt" => Material::Stone,
        "Pavement" | "Marble" | "CeramicTiles" => Material::Flagstone,
        "CrackedLava" => Material::EmberBasalt,
        "Metal" | "DiamondPlate" => Material::Steel,
        "CorrodedMetal" => Material::Iron,
        "Foil" => Material::Gold,
        "Wood" | "WoodPlanks" => Material::Walnut,
        "Plaster" | "Sand" | "Ground" | "Mud" | "Snow" | "Asphalt" => Material::Plaster,
        "Neon" => Material::Glowing,
        "Cobblestone" | "Pebble" => Material::Cobblestone,
        "Brick" => Material::Bricks,
        "ClayRoofTiles" | "RoofShingles" => Material::RoofTiles,
        "Grass" | "LeafyGrass" => Material::Grass,
        _ => Material::Plain,
    }
}

fn to_enum(kind: &str, name: &str) -> Variant {
    Variant::Enum(Enum::from_u32(values::enum_item(kind, name).unwrap_or(0)))
}
pub fn vector(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}
pub fn frame(at: Vec3, rot: Quat) -> CFrame {
    let m = Mat3::from_quat(rot).transpose();
    CFrame::new(
        vector(at),
        Matrix3::new(vector(m.x_axis), vector(m.y_axis), vector(m.z_axis)),
    )
}

/// One part in studs, from a shape in metres.
fn solid(name: &str, s: &Solid) -> InstanceBuilder {
    let (rot, size, class) = match s.form {
        // Roblox lays its cylinders along X.
        Form::Cylinder => (
            s.rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            vec3(s.size.y, s.size.x, s.size.z),
            "Part",
        ),
        Form::Wedge => (s.rot, s.size, "WedgePart"),
        _ => (s.rot, s.size, "Part"),
    };
    let size = (size * STUDS).clamp(Vec3::splat(0.05), Vec3::splat(2048.0));
    let (stuff, _) = material(s.material);
    let stuff = if s.leaf { "LeafyGrass" } else { stuff };
    let mut b = InstanceBuilder::new(class)
        .with_name(name)
        .with_property("Anchored", true)
        .with_property("CFrame", frame(s.at * STUDS, rot))
        .with_property("Size", vector(size))
        .with_property("Color", color(s.color))
        .with_property("Material", to_enum("Material", stuff))
        .with_property("TopSurface", to_enum("SurfaceType", "Smooth"))
        .with_property("BottomSurface", to_enum("SurfaceType", "Smooth"));
    match s.form {
        Form::Cylinder => b.add_property("Shape", to_enum("PartType", "Cylinder")),
        // A ball of Roblox is always round. Anything else is a part that is drawn as an egg.
        Form::Ball if size.max_element() < size.min_element() * 1.04 => {
            b.add_property("Shape", to_enum("PartType", "Ball"))
        }
        Form::Ball => b.add_child(
            InstanceBuilder::new("SpecialMesh")
                .with_name("Mesh")
                .with_property("MeshType", to_enum("MeshType", "Sphere")),
        ),
        Form::Box if class == "Part" => b.add_property("Shape", to_enum("PartType", "Block")),
        _ => {}
    }
    if s.leaf {
        b.add_property("CanCollide", false);
    }
    b
}

fn lamp(c: Rgb, intensity: f32, range: f32, cone: Option<f32>, shadows: bool) -> InstanceBuilder {
    let mut l = InstanceBuilder::new(if cone.is_some() {
        "SpotLight"
    } else {
        "PointLight"
    })
    .with_name("Light")
    .with_property("Color", Color3::from(color(c)))
    .with_property("Brightness", (intensity / 6.0).sqrt().clamp(0.3, 10.0))
    .with_property("Range", (range * STUDS).clamp(4.0, 60.0))
    .with_property("Shadows", shadows);
    if let Some(a) = cone {
        l.add_property("Angle", a);
        l.add_property("Face", to_enum("NormalId", "Bottom"));
    }
    l
}

/// Somebody with the six parts of Roblox's simple body, held together by joints, so that scripts can walk them around.
fn person(name: &str, feet: Vec3, yaw: Quat, tall: f32, colors: [Rgb; 4]) -> InstanceBuilder {
    let [skin, hair, top, legs] = colors;
    // Roblox's own measures: 5 studs from the feet to the top of the head.
    let k = tall * STUDS / 5.0;
    // Characters look towards +Z here, and towards -Z there.
    let turn = yaw * Quat::from_rotation_y(std::f32::consts::PI);
    let (root, head) = (Ref::new(), Ref::new());
    let limb = |id: Ref, name: &str, at: Vec3, size: Vec3, c: Rgb| {
        InstanceBuilder::new("Part")
            .with_referent(id)
            .with_name(name)
            .with_property("CFrame", frame(feet * STUDS + turn * (at * k), turn))
            .with_property("Size", vector(size * k))
            .with_property("Color", color(c))
            .with_property("Material", to_enum("Material", "SmoothPlastic"))
            .with_property("TopSurface", to_enum("SurfaceType", "Smooth"))
            .with_property("BottomSurface", to_enum("SurfaceType", "Smooth"))
    };
    let parts = [
        (
            "Left Arm",
            vec3(-1.5, 3.0, 0.0),
            vec3(1.0, 2.0, 1.0),
            skin,
            "Left Shoulder",
        ),
        (
            "Right Arm",
            vec3(1.5, 3.0, 0.0),
            vec3(1.0, 2.0, 1.0),
            skin,
            "Right Shoulder",
        ),
        (
            "Left Leg",
            vec3(-0.5, 1.0, 0.0),
            vec3(1.0, 2.0, 1.0),
            legs,
            "Left Hip",
        ),
        (
            "Right Leg",
            vec3(0.5, 1.0, 0.0),
            vec3(1.0, 2.0, 1.0),
            legs,
            "Right Hip",
        ),
    ];
    let torso = Ref::new();
    let joint = |name: &str, a: Ref, b: Ref, off: Vec3| {
        InstanceBuilder::new("Motor6D")
            .with_name(name)
            .with_property("Part0", a)
            .with_property("Part1", b)
            .with_property("C0", frame(off * k, Quat::IDENTITY))
            .with_property("C1", frame(Vec3::ZERO, Quat::IDENTITY))
    };
    let middle = vec3(0.0, 3.0, 0.0);
    let mut body = limb(torso, "Torso", middle, vec3(2.0, 2.0, 1.0), top);
    let mut limbs = vec![];
    for (n, at, size, c, j) in parts {
        let id = Ref::new();
        body.add_child(joint(j, torso, id, at - middle));
        limbs.push(limb(id, n, at, size, c).with_property("CanCollide", false));
    }
    body.add_child(joint("Neck", torso, head, vec3(0.0, 1.5, 0.0)));
    let round = InstanceBuilder::new("SpecialMesh")
        .with_name("Mesh")
        .with_property("MeshType", to_enum("MeshType", "Head"))
        .with_property("Scale", Vector3::new(1.25, 1.25, 1.25));
    let face = InstanceBuilder::new("Decal")
        .with_name("face")
        .with_property("Texture", ContentId::from("rbxasset://textures/face.png"))
        .with_property("Face", to_enum("NormalId", "Front"));
    let locks = Ref::new();
    let cap = limb(
        locks,
        "Hair",
        vec3(0.0, 4.85, 0.12),
        vec3(1.3, 0.75, 1.3),
        hair,
    )
    .with_property("CanCollide", false)
    .with_property("Massless", true)
    .with_child(
        InstanceBuilder::new("SpecialMesh")
            .with_name("Mesh")
            .with_property("MeshType", to_enum("MeshType", "Sphere")),
    );
    InstanceBuilder::new("Model")
        .with_name(name)
        .with_property("PrimaryPart", root)
        .with_child(
            limb(root, "HumanoidRootPart", middle, vec3(2.0, 2.0, 1.0), skin)
                .with_property("Transparency", 1.0f32)
                .with_property("Anchored", true)
                .with_child(joint("RootJoint", root, torso, Vec3::ZERO)),
        )
        .with_child(body)
        .with_child(
            limb(head, "Head", vec3(0.0, 4.5, 0.0), vec3(2.0, 1.0, 1.0), skin)
                .with_child(round)
                .with_child(face)
                .with_child(joint("HairJoint", head, locks, vec3(0.0, 0.35, 0.12))),
        )
        .with_children(limbs)
        .with_child(cap)
        .with_child(
            InstanceBuilder::new("Humanoid")
                .with_name("Humanoid")
                .with_property("RigType", to_enum("HumanoidRigType", "R6"))
                .with_property("DisplayName", super::spoken(name)),
        )
}

/// The colours of a character: skin, hair, clothes and legs.
fn colors(root: &Path, model: &str) -> [Rgb; 4] {
    let settings = crate::character::text(&root.join("models"), model)
        .and_then(|t| crate::character::Character::read(&t));
    match settings {
        Ok(c) => [c.skin, c.hair.color, c.outfit.main, c.outfit.second],
        Err(_) => {
            let pick = model
                .bytes()
                .fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
            let of = |all: [u32; 5], k: usize| Rgb::hex(all[pick / k % 5]);
            [
                of([0xf2cfb2, 0xd9a982, 0x9c6b4a, 0x6b4632, 0xf7dcc8], 1),
                of([0x2b2320, 0x6b4428, 0xb58a4a, 0x8a3a22, 0x3d3d46], 5),
                of([0x3d6a8c, 0x8c3d3d, 0x4f7a4a, 0x7a5c99, 0xc08a3a], 25),
                of([0x2e3440, 0x4a3f35, 0x3a4a5c, 0x52525a, 0x5c4a3a], 125),
            ]
        }
    }
}

/// The building block `wedge` is one part of its own on Roblox.
fn wedge(o: &Object) -> bool {
    o.model
        .as_deref()
        .is_some_and(|m| m.starts_with("kit/wedge/"))
}

/// What stands in the scene as instances, in the measure of the scene.
fn object(
    o: &Object,
    library: &Library,
    root: &Path,
    report: &mut Report,
) -> Option<InstanceBuilder> {
    let (at, rot, size) = (o.pos(), o.quat(), o.scale());
    let (_, usual) = material(o.material);
    let simple = |form| Solid {
        form,
        at,
        rot,
        size,
        material: o.material,
        color: o.tint.unwrap_or(usual),
        leaf: false,
    };
    if o.surface.is_some() {
        report.note("Materials made of pictures have to be uploaded to Roblox first, so their objects have the closest material that Roblox has".into());
    }
    let form = match o.shape {
        Shape::None => None,
        Shape::Box => Some(Form::Box),
        Shape::Sphere | Shape::Rock => Some(Form::Ball),
        Shape::Cylinder => Some(Form::Cylinder),
        Shape::Model if wedge(o) => Some(Form::Wedge),
        Shape::Crystal | Shape::Model => None,
    };
    let mut made = if let Some(form) = form {
        report.parts += 1;
        solid(&o.name, &simple(form))
    } else if o.shape == Shape::None {
        report.parts += 1;
        // A zone or only a light.
        solid(&o.name, &simple(Form::Box))
            .with_property("Transparency", 1.0f32)
            .with_property("CanCollide", false)
    } else {
        let name = o.model.as_deref().unwrap_or_default();
        let model = library.find(name).map(|i| &library.models[i].1);
        if model.is_some_and(|m| m.drawing.is_some()) {
            report.note(format!(
                "'{}' is a flat drawing. Roblox needs its picture uploaded, so it was left out",
                o.name
            ));
            return None;
        }
        if model.is_some_and(|m| m.rig.is_some()) || name.starts_with(crate::character::PREFIX) {
            report.parts += 8;
            report.note("Characters become simple Roblox bodies in their colours. Their hair, clothes and faces can't come along".into());
            let feet = at - rot * Vec3::Y * size.y * 0.5;
            return Some(finish(
                person(&o.name, feet, rot, size.y, colors(root, name)),
                "Model",
                o,
                report,
            ));
        }
        let (pieces, lamps) = match solids::solids(name) {
            Some((all, lamps)) => {
                let m = model?;
                // From the measure of the block to where it stands, also when it was stretched.
                let k = size / m.size;
                let all = solids::fewer(all, MOST_SOLIDS).into_iter().map(|mut s| {
                    s.at = at + rot * ((s.at - m.centre) * k);
                    let turned = Mat3::from_quat(s.rot);
                    s.size *= vec3(
                        (turned.x_axis * k).length(),
                        (turned.y_axis * k).length(),
                        (turned.z_axis * k).length(),
                    );
                    s.rot = rot * s.rot;
                    s
                });
                (
                    all.collect::<Vec<_>>(),
                    lamps
                        .iter()
                        .map(|l| {
                            (
                                at + rot * ((l.at - m.centre) * k),
                                l.color,
                                l.intensity,
                                l.range,
                            )
                        })
                        .collect(),
                )
            }
            None => {
                let shape;
                let (mesh, detail) = match (o.shape, model) {
                    (Shape::Model, Some(m)) => (&m.mesh, 140),
                    (Shape::Model, None) => {
                        report.note(format!("the model of '{}' is missing", o.name));
                        return None;
                    }
                    _ => {
                        shape = crate::mesh::Mesh::of(o.shape);
                        (&shape, 60)
                    }
                };
                if o.shape == Shape::Model {
                    report.note(format!("'{name}' is an imported model. It was put together from flat parts, roughly. For the real shape, upload its file to Roblox and use the id in the object's data: {{\"roblox\": {{\"class\": \"MeshPart\", ...}}}}"));
                }
                let parts = model
                    .map(|m| m.parts.iter().map(|p| p.color).collect::<Vec<_>>())
                    .unwrap_or_default();
                let of = |part: u32| {
                    solids::painted(part).unwrap_or((
                        o.material,
                        o.tint.or(parts.first().copied().flatten()).unwrap_or(usual),
                    ))
                };
                let all = solids::from_mesh(mesh, size, detail, of)
                    .into_iter()
                    .map(|mut s| {
                        (s.at, s.rot) = (at + rot * s.at, rot * s.rot);
                        s
                    });
                (all.collect(), vec![])
            }
        };
        if pieces.is_empty() && lamps.is_empty() {
            report.note("Single tufts of grass and fern were left out. Roblox grows its own grass on terrain of the material Grass".into());
            return None;
        }
        report.parts += pieces.len();
        let mut names: BTreeMap<&str, usize> = BTreeMap::new();
        let mut group = InstanceBuilder::new("Model").with_name(&o.name);
        for s in &pieces {
            let word = if s.leaf {
                "Leaves"
            } else {
                material(s.material).0
            };
            let n = names.entry(word).or_default();
            *n += 1;
            group.add_child(physical(solid(&format!("{word}{n}"), s), o));
        }
        for (at, c, intensity, range) in lamps {
            report.parts += 1;
            let holder = Solid {
                form: Form::Box,
                at,
                rot,
                size: Vec3::splat(0.05),
                material: Material::Plain,
                color: c,
                leaf: false,
            };
            group.add_child(
                solid("Lamp", &holder)
                    .with_property("Transparency", 1.0f32)
                    .with_property("CanCollide", false)
                    .with_child(lamp(c, intensity, range, None, false)),
            );
        }
        return Some(finish(group, "Model", o, report));
    };
    made = physical(made, o);
    if let Some(l) = &o.light {
        let c = match &l.element {
            Some(_) => Rgb::hex(0xff9a4a),
            None => l.color,
        };
        made.add_child(lamp(
            c,
            l.intensity,
            l.range,
            (l.kind == LightKind::Spot).then_some(l.angle),
            l.shadows,
        ));
    }
    Some(finish(
        made,
        if wedge(o) { "WedgePart" } else { "Part" },
        o,
        report,
    ))
}

fn physical(mut b: InstanceBuilder, o: &Object) -> InstanceBuilder {
    if !o.visible {
        b.add_property("Transparency", 1.0f32);
    }
    if !o.solid {
        b.add_property("CanCollide", false);
    }
    if o.dynamic {
        b.add_property("Anchored", false);
    }
    b
}

/// Tags, attributes, effects, and what the object's data asks for.
fn finish(mut b: InstanceBuilder, class: &str, o: &Object, report: &mut Report) -> InstanceBuilder {
    let (mut tags, mut settings) = (vec![], Attributes::new());
    if let Some(script) = &o.script {
        match SAME.iter().find(|s| s.0 == script) {
            Some((_, tag, needs)) => {
                tags.push(tag.to_string());
                if !report.scripts.iter().any(|s| s == needs) {
                    report.scripts.push(needs.to_string());
                }
            }
            None => report.note(format!("the script '{script}' is one of Railshot's and can't run on Roblox. Write one with write_roblox_script, and mark the object with a tag")),
        }
    }
    for (k, v) in &o.data {
        match (k.as_str(), v) {
            ("tags", Value::String(t)) => tags.extend(t.split([',', ' ']).filter(|t| !t.is_empty()).map(String::from)),
            ("tags", Value::Array(a)) => tags.extend(a.iter().filter_map(Value::as_str).map(String::from)),
            ("roblox", Value::Object(_)) => {}
            _ => match values::attribute(v) {
                Some(a) => {
                    let (k, a) = if o.script.is_some() { translated(k, a) } else { (k.clone(), a) };
                    settings.insert(k, a);
                }
                None => report.note(format!("'{}': the setting '{k}' is no number, word, colour, yes or no or place, so Roblox can't keep it", o.name)),
            },
        }
    }
    if !tags.is_empty() {
        tags.dedup();
        b.add_property("Tags", Tags::from(tags));
    }
    if !settings.is_empty() {
        b.add_property("Attributes", settings);
    }
    if let Some(e) = &o.effect {
        let has = |w: &[&str]| w.iter().any(|w| e.contains(w));
        let kind = if has(&["fire", "torch", "candle", "flame"]) {
            "Fire"
        } else if has(&["smoke", "steam", "mist", "dust"]) {
            "Smoke"
        } else {
            "Sparkles"
        };
        // It has to sit in a part, also when the object is a group of them.
        let fx = InstanceBuilder::new(kind).with_name("Effect");
        if b_is_group(o) {
            let holder = Solid {
                form: Form::Box,
                at: o.pos() + Vec3::Y * o.effect_up,
                rot: Quat::IDENTITY,
                size: Vec3::splat(0.1),
                material: Material::Plain,
                color: Rgb([255; 3]),
                leaf: false,
            };
            b.add_child(
                solid("EffectPlace", &holder)
                    .with_property("Transparency", 1.0f32)
                    .with_property("CanCollide", false)
                    .with_child(fx),
            );
        } else {
            b.add_child(fx);
        }
    }
    if let Some(extra) = o.data.get("roblox") {
        match own(b, class, extra) {
            Ok(new) => b = new,
            Err((old, e)) => {
                b = old;
                report.note(format!("'{}': {e}", o.name));
            }
        }
    }
    b
}
/// A setting of one of Railshot's own ready-made scripts as the one of Roblox with the same work calls it, in studs.
fn translated(name: &str, v: Variant) -> (String, Variant) {
    let mut word = name.to_string();
    if let Some(c) = word.get_mut(0..1) {
        c.make_ascii_uppercase();
    }
    let v = match (name, v) {
        ("to", Variant::Vector3(v)) => {
            Variant::Vector3(Vector3::new(v.x * STUDS, v.y * STUDS, v.z * STUDS))
        }
        ("near", Variant::Float64(n)) => Variant::Float64(n * STUDS as f64),
        // Gravity of Roblox is stronger, so it takes more to get as high.
        ("power", Variant::Float64(n)) => Variant::Float64((n * 5.9).round()),
        (_, v) => v,
    };
    (word, v)
}
fn b_is_group(o: &Object) -> bool {
    matches!(o.shape, Shape::Model | Shape::Crystal) && !wedge(o)
}

/// Properties of Roblox from an object's data: `{"class": "SpawnLocation", "Transparency": 0.5, "children": [{"class": "Sparkles"}]}`.
fn own(
    mut b: InstanceBuilder,
    class: &str,
    extra: &Value,
) -> Result<InstanceBuilder, (InstanceBuilder, String)> {
    let Some(fields) = extra.as_object() else {
        return Err((b, "'roblox' in its data must be a set of fields".into()));
    };
    let mut wrong = None;
    let mut class = class.to_string();
    if let Some(c) = fields.get("class").and_then(Value::as_str) {
        if values::can_make(c) {
            b.set_class(c);
            class = c.into();
        } else {
            wrong = Some(format!("Roblox has no class '{c}' that can be made"));
        }
    }
    for (k, v) in fields {
        match k.as_str() {
            "class" => {}
            "name" => b.set_name(v.as_str().unwrap_or("Part")),
            "children" => {
                for c in v.as_array().into_iter().flatten() {
                    let kind = c["class"].as_str().unwrap_or_default();
                    if !values::can_make(kind) {
                        wrong = Some(format!(
                            "a child needs a 'class' that Roblox has, not '{kind}'"
                        ));
                        continue;
                    }
                    match own(InstanceBuilder::new(kind).with_name(kind), kind, c) {
                        Ok(c) => b.add_child(c),
                        Err((c, e)) => {
                            b.add_child(c);
                            wrong = Some(e);
                        }
                    }
                }
            }
            _ => match values::value(&class, k, v) {
                Ok(v) => b.add_property(
                    values::property(k, &class).map_or(k.as_str(), |p| p.name),
                    v,
                ),
                Err(e) => wrong = Some(e),
            },
        }
    }
    match wrong {
        Some(e) => Err((b, e)),
        None => Ok(b),
    }
}
/// Check what an object's data asks of Roblox, before it is kept.
pub fn check_data(o: &Object) -> Result<(), String> {
    let class = if b_is_group(o) { "Model" } else { "Part" };
    match o.data.get("roblox") {
        Some(extra) => own(InstanceBuilder::new(class), class, extra)
            .map(drop)
            .map_err(|e| format!("'{}': {}", o.name, e.1)),
        None => Ok(()),
    }
}

fn script(name: &str, text: String) -> Result<(Side, InstanceBuilder), String> {
    let (stem, side) = part(name)?;
    Ok((
        side,
        InstanceBuilder::new(side.class())
            .with_name(stem)
            .with_property("Source", text),
    ))
}

/// The sky, the sun and the air.
fn lighting(s: &Scene) -> InstanceBuilder {
    let e = &s.environment;
    let outdoors = e.sky_strength > 0.0;
    let mix = |c: Rgb, k: f32| Color3::from_linear(c, k);
    // Noon is when the sun stands highest. Morning comes from the east.
    let hour = if !outdoors || e.sun_strength <= 0.0 {
        0.0
    } else {
        6.0 + e.sun_height.clamp(0.0, 88.0) / 90.0 * 6.0
    };
    let hour = if outdoors && e.sun_strength < 0.5 {
        0.0
    } else {
        hour
    };
    let even = mix(
        e.ambient,
        (e.ambient_strength * 1.2 + e.bounce * 0.12 + 0.05).min(0.8),
    );
    let air = InstanceBuilder::new("Atmosphere")
        .with_name("Atmosphere")
        .with_property(
            "Density",
            (0.18 + e.haze * 0.06 + e.mist_density * 1.6).clamp(0.0, 0.7),
        )
        .with_property("Offset", 0.2f32)
        .with_property(
            "Color",
            Color3::from(color(if outdoors { e.sky_horizon } else { e.mist })),
        )
        .with_property(
            "Decay",
            Color3::from(color(if outdoors { e.sky_top } else { e.mist })),
        )
        .with_property("Haze", (e.haze * 0.8).clamp(0.0, 10.0))
        .with_property("Glare", 0.2f32);
    let grade = InstanceBuilder::new("ColorCorrectionEffect")
        .with_name("Colours")
        .with_property("Contrast", ((e.contrast - 1.0) * 0.6).clamp(-1.0, 1.0))
        .with_property("Saturation", ((e.saturation - 1.0) * 0.7).clamp(-1.0, 1.0))
        .with_property(
            "TintColor",
            Color3::new(
                1.0,
                (1.0 - e.warmth.max(0.0) * 0.06).max(0.7),
                (1.0 - e.warmth * 0.12).clamp(0.7, 1.0),
            ),
        );
    let mut l = InstanceBuilder::new("Lighting")
        .with_name("Lighting")
        .with_property(
            "Ambient",
            if outdoors {
                mix(e.sky_ground, 0.35)
            } else {
                even
            },
        )
        .with_property(
            "OutdoorAmbient",
            if outdoors {
                mix(e.sky_top, 0.5 * e.sky_strength.clamp(0.1, 1.0))
            } else {
                even
            },
        )
        .with_property(
            "Brightness",
            if outdoors {
                (e.sun_strength * 0.65).clamp(0.2, 5.0)
            } else {
                0.0
            },
        )
        .with_property("ClockTime", hour)
        .with_property("GeographicLatitude", 20.0f32)
        .with_property("GlobalShadows", true)
        .with_property("EnvironmentDiffuseScale", 1.0f32)
        .with_property("EnvironmentSpecularScale", 1.0f32)
        .with_property(
            "ExposureCompensation",
            e.exposure.max(0.01).log2().clamp(-2.0, 2.0),
        )
        .with_child(air)
        .with_child(grade)
        .with_child(
            InstanceBuilder::new("BloomEffect")
                .with_name("Bloom")
                .with_property("Intensity", (e.bloom * 2.0).clamp(0.0, 2.0))
                .with_property("Size", 24.0f32)
                .with_property("Threshold", 1.2f32),
        )
        .with_child(
            InstanceBuilder::new("SunRaysEffect")
                .with_name("SunRays")
                .with_property("Intensity", (e.shafts * 0.06).clamp(0.0, 0.3))
                .with_property("Spread", 0.6f32),
        );
    // The best light that Roblox has, by the name that this version of it knows.
    if values::enum_item("LightingStyle", "Realistic").is_some()
        && values::property("LightingStyle", "Lighting").is_some()
    {
        l.add_property("LightingStyle", to_enum("LightingStyle", "Realistic"));
    }
    l.add_property("Technology", to_enum("Technology", "Future"));
    l
}

trait Shade {
    fn from_linear(c: Rgb, k: f32) -> Color3;
}
impl Shade for Color3 {
    fn from_linear(c: Rgb, k: f32) -> Color3 {
        Color3::from(color(Rgb::from_linear(c.linear() * k)))
    }
}

/// The land as heights and kinds of ground for each cell of Roblox's terrain, and the script that makes it at the start.
fn terrain(
    s: &Scene,
    report: &mut Report,
) -> Result<Option<(InstanceBuilder, MaterialColors)>, String> {
    let Some(land) = &s.land else { return Ok(None) };
    let across = ((land.size() * STUDS / CELL).floor() as usize) / 32 * 32;
    if across > MOST_CELLS {
        return Err(format!(
            "the land is {} m wide. Roblox's terrain takes up to {} m here",
            land.size(),
            MOST_CELLS as f32 * CELL / STUDS
        ));
    }
    let kinds: Vec<(&str, Rgb)> = land
        .layers
        .iter()
        .map(|l| {
            let (name, usual) = match l.name.to_lowercase().as_str() {
                "grass" => ("Grass", Rgb::hex(0x5f8a3c)),
                "earth" => ("Ground", Rgb::hex(0x665c3b)),
                "rock" => ("Rock", Rgb::hex(0x666c6f)),
                "sand" => ("Sand", Rgb::hex(0xcdb284)),
                "snow" => ("Snow", Rgb::hex(0xeef3f8)),
                _ => match material(l.material).0 {
                    "Grass" => ("LeafyGrass", Rgb::hex(0x73844a)),
                    "Slate" => ("Slate", Rgb::hex(0x6a6866)),
                    "Cobblestone" => ("Cobblestone", Rgb::hex(0x807b74)),
                    "CrackedLava" => ("CrackedLava", Rgb::hex(0xe89c4a)),
                    _ => ("Mud", Rgb::hex(0x58462e)),
                },
            };
            (name, l.tint.unwrap_or(usual))
        })
        .collect();
    let mut paint = MaterialColors::new();
    for (name, c) in &kinds {
        if let Ok(m) = name.parse::<TerrainMaterials>() {
            paint.set_color(m, color(*c));
        }
    }
    let half = across as f32 * 0.5;
    let mut bytes = Vec::with_capacity(across * across * 3);
    let lowest = land.bounds()[0] * STUDS;
    for z in 0..across {
        for x in 0..across {
            let at = glam::vec2(x as f32 + 0.5 - half, z as f32 + 0.5 - half) * CELL / STUDS;
            let high = ((land.height(at) * STUDS - lowest) * 8.0)
                .round()
                .clamp(0.0, 65535.0) as u16;
            bytes.extend(high.to_le_bytes());
            bytes.push(land.layer_at(at) as u8);
        }
    }
    use base64::Engine as _;
    let text = base64::prelude::BASE64_STANDARD.encode(bytes);
    let names: Vec<&str> = kinds.iter().map(|k| k.0).collect();
    let mut all = InstanceBuilder::new("Script")
        .with_name("MakeTerrain")
        .with_property("Source", include_str!("terrain.luau"))
        .with_property(
            "Attributes",
            Attributes::new()
                .with("Across", across as f64)
                .with("Lowest", lowest as f64)
                .with("Kinds", names.join(",")),
        );
    for (i, piece) in text.as_bytes().chunks(LONGEST_VALUE).enumerate() {
        all.add_child(
            InstanceBuilder::new("StringValue")
                .with_name(format!("Land{}", i + 1))
                .with_property("Value", String::from_utf8_lossy(piece).into_owned()),
        );
    }
    report.note("The land is made by the script MakeTerrain when a game starts, so it isn't there yet while the place is open in Roblox Studio".into());
    Ok(Some((all, paint)))
}

/// The whole place. Its scripts come from the folder of the project.
pub fn place(scene: &Scene, library: &Library, root: &Path) -> Result<(WeakDom, Report), String> {
    let settings = scene.roblox.as_deref().cloned().unwrap_or_default();
    settings.check()?;
    let mut report = Report {
        scripts: settings.scripts.clone(),
        ..Default::default()
    };
    let mut things = vec![];
    // Objects whose name has the form Coins/Coin lie in a folder of that name.
    let mut folders: BTreeMap<String, Vec<InstanceBuilder>> = BTreeMap::new();
    let mut starts = false;
    for o in &scene.objects {
        starts |= o
            .data
            .get("roblox")
            .is_some_and(|r| r["class"] == "SpawnLocation");
        let Some(mut b) = object(o, library, root, &mut report) else {
            continue;
        };
        match o.name.split_once('/') {
            Some((folder, name)) if !folder.is_empty() && !name.is_empty() => {
                if o.data.get("roblox").is_none_or(|r| r["name"].is_null()) {
                    b.set_name(name);
                }
                folders.entry(folder.into()).or_default().push(b);
            }
            _ => things.push(b),
        }
    }
    things.extend(folders.into_iter().map(|(name, all)| {
        InstanceBuilder::new("Folder")
            .with_name(name)
            .with_children(all)
    }));
    if !starts {
        let turn = Quat::from_rotation_y(scene.spawn_yaw.to_radians());
        let at = Vec3::from(scene.spawn) * STUDS - Vec3::Y * 0.5;
        things.push(
            InstanceBuilder::new("SpawnLocation")
                .with_name("Start")
                .with_property("Anchored", true)
                .with_property("CanCollide", false)
                .with_property("Transparency", 1.0f32)
                .with_property("Size", Vector3::new(6.0, 1.0, 6.0))
                .with_property("CFrame", frame(at, turn))
                .with_property("Duration", 0i32)
                .with_property("Neutral", true),
        );
    }
    if !scene.scripts.is_empty() {
        report.note(format!(
            "the scripts of the scene ({}) are Railshot's and can't run on Roblox",
            scene.scripts.join(", ")
        ));
    }
    if !scene.cutscenes.is_empty() {
        report.note("Cutscenes don't come along".into());
    }
    if report.scripts.iter().any(|s| {
        s == "goal.server"
            || s == "checkpoints.server"
            || s == "rounds.server"
            || s == "saving.server"
            || s == "doors.server"
    }) && !report.scripts.iter().any(|s| s == "messages.client")
    {
        report.scripts.push("messages.client".into());
    }
    let mut sides: [Vec<InstanceBuilder>; 3] = Default::default();
    for name in &report.scripts {
        let text = source(root, name)?;
        if let Err(e) = super::check(name, &text) {
            report.mistakes.push(e);
        }
        let (side, b) = script(name, text)?;
        sides[side as usize].push(b);
    }
    let [mut server, client, shared] = sides;
    let mut ground = InstanceBuilder::new("Terrain")
        .with_name("Terrain")
        .with_property("Decoration", true);
    if let Some((maker, paint)) = terrain(scene, &mut report)? {
        server.push(maker);
        ground.add_property("MaterialColors", paint);
    }
    if report.parts > MANY_PARTS {
        report.note(format!("{} parts are a lot for phones. Roblox sends only what is near the player, but fewer large blocks would help", report.parts));
    }
    if report.scripts.iter().any(|s| s == "saving.server") {
        report.note("Saving works once the game is published, and in Roblox Studio only with Game Settings, Security, Enable Studio Access to API Services".into());
    }
    let service = |name: &str| InstanceBuilder::new(name).with_name(name);
    let space = service("Workspace")
        .with_property("Gravity", settings.gravity)
        .with_property("FallenPartsDestroyHeight", settings.lowest)
        .with_property("StreamingEnabled", true)
        .with_child(ground)
        .with_children(things);
    let player = service("StarterPlayer")
        .with_property("CharacterWalkSpeed", settings.walk_speed)
        .with_property("CharacterUseJumpPower", false)
        .with_property("CharacterJumpHeight", settings.jump_height)
        .with_property("CameraMaxZoomDistance", settings.camera_far)
        .with_property("CameraMinZoomDistance", settings.camera_far.min(0.5))
        .with_child(
            InstanceBuilder::new("StarterPlayerScripts")
                .with_name("StarterPlayerScripts")
                .with_children(client),
        )
        .with_child(
            InstanceBuilder::new("StarterCharacterScripts").with_name("StarterCharacterScripts"),
        );
    let game = InstanceBuilder::new("DataModel")
        .with_name("Game")
        .with_child(space)
        .with_child(
            service("Players")
                .with_property("RespawnTime", settings.respawn)
                .with_property("CharacterAutoLoads", true),
        )
        .with_child(lighting(scene))
        .with_child(service("ReplicatedStorage").with_children(shared))
        .with_child(service("ReplicatedFirst"))
        .with_child(service("ServerScriptService").with_children(server))
        .with_child(service("ServerStorage"))
        .with_child(service("StarterGui"))
        .with_child(service("StarterPack"))
        .with_child(player)
        .with_child(service("SoundService"))
        .with_child(service("Teams"));
    Ok((WeakDom::new(game), report))
}

/// The bytes of a place file. `.rbxl` is small, `.rbxlx` is text that can be read and compared.
pub fn bytes(dom: &WeakDom, text: bool) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    let all = dom.root().children();
    if text {
        rbx_xml::to_writer_default(&mut out, dom, all)
            .map_err(|e| format!("the place could not be written: {e}"))?;
    } else {
        rbx_binary::to_writer(&mut out, dom, all)
            .map_err(|e| format!("the place could not be written: {e}"))?;
    }
    Ok(out)
}
