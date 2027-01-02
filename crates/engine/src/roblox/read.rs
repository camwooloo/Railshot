//! A Roblox place as a scene: its parts become objects and its scripts files, so that an old game can go on here.

use super::write::material_back;
use super::{Place, STUDS, Side, values};
use crate::scene::{Light, LightKind, Object, Rgb, Scene, Shape};
use glam::{EulerRot, Mat3, Quat, Vec3, vec3};
use rbx_dom_weak::{Instance, WeakDom};
use rbx_types::{Ref, Variant};
use serde_json::{Map, Value, json};
use std::path::Path;

const MOST_OBJECTS: usize = 20_000;

pub struct Found {
    pub scene: Scene,
    /// The scripts by their new names.
    pub scripts: Vec<(String, String)>,
    pub notes: Vec<String>,
}

fn word(name: &str) -> String {
    let w: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let w = w.trim_matches('-').to_string();
    if w.is_empty() {
        "script".into()
    } else {
        w.chars().take(50).collect()
    }
}

struct Reader<'a> {
    dom: &'a WeakDom,
    out: Found,
    next: u32,
    skipped: std::collections::BTreeMap<String, usize>,
}

fn get<'a>(i: &'a Instance, name: &str) -> Option<&'a Variant> {
    i.properties
        .iter()
        .find(|(k, _)| k.as_str() == name)
        .map(|(_, v)| v)
}
fn text(i: &Instance, name: &str) -> String {
    match get(i, name) {
        Some(Variant::String(s)) => s.clone(),
        _ => String::new(),
    }
}
fn yes(i: &Instance, name: &str, usual: bool) -> bool {
    match get(i, name) {
        Some(Variant::Bool(b)) => *b,
        _ => usual,
    }
}
fn number(i: &Instance, name: &str, usual: f32) -> f32 {
    match get(i, name) {
        Some(Variant::Float32(n)) => *n,
        Some(Variant::Float64(n)) => *n as f32,
        Some(Variant::Int32(n)) => *n as f32,
        _ => usual,
    }
}
fn item(i: &Instance, name: &str, kind: &str) -> String {
    let n = match get(i, name) {
        Some(Variant::Enum(e)) => e.to_u32(),
        Some(Variant::EnumItem(e)) => e.value,
        _ => return String::new(),
    };
    values::known()
        .enums
        .get(kind)
        .and_then(|e| e.items.iter().find(|(_, v)| **v == n))
        .map(|(k, _)| k.to_string())
        .unwrap_or_default()
}
fn frame(i: &Instance) -> Option<(Vec3, Quat)> {
    let Some(Variant::CFrame(c)) = get(i, "CFrame") else {
        return None;
    };
    let (p, o) = (c.position, c.orientation);
    let m = Mat3::from_cols(
        vec3(o.x.x, o.x.y, o.x.z),
        vec3(o.y.x, o.y.y, o.y.z),
        vec3(o.z.x, o.z.y, o.z.z),
    )
    .transpose();
    Some((vec3(p.x, p.y, p.z) / STUDS, Quat::from_mat3(&m).normalize()))
}
fn rgb(i: &Instance, name: &str) -> Option<Rgb> {
    match get(i, name)? {
        Variant::Color3uint8(c) => Some(Rgb([c.r, c.g, c.b])),
        Variant::Color3(c) => Some(Rgb(
            [c.r, c.g, c.b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        )),
        Variant::BrickColor(b) => {
            let c = b.to_color3uint8();
            Some(Rgb([c.r, c.g, c.b]))
        }
        _ => None,
    }
}

/// Tags and attributes, as `data` of an object keeps them.
fn data(i: &Instance) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(Variant::Tags(t)) = get(i, "Tags") {
        let all: Vec<&str> = t.iter().collect();
        if !all.is_empty() {
            out.insert("tags".into(), json!(all.join(" ")));
        }
    }
    if let Some(Variant::Attributes(a)) = get(i, "Attributes") {
        for (k, v) in a.iter() {
            let v = match v {
                Variant::Bool(b) => json!(b),
                Variant::String(s) => json!(s),
                Variant::BinaryString(s) => json!(String::from_utf8_lossy(s.as_ref())),
                Variant::Float64(n) => json!(n),
                Variant::Float32(n) => json!(n),
                Variant::Int32(n) => json!(n),
                Variant::Vector3(v) => json!([v.x, v.y, v.z]),
                Variant::Color3(c) => json!(format!(
                    "#{:02x}{:02x}{:02x}",
                    (c.r * 255.0).round() as u8,
                    (c.g * 255.0).round() as u8,
                    (c.b * 255.0).round() as u8
                )),
                _ => continue,
            };
            out.insert(k.to_string(), v);
        }
    }
    out
}

impl Reader<'_> {
    fn note(&mut self, words: String) {
        if !self.out.notes.contains(&words) {
            self.out.notes.push(words);
        }
    }
    fn children(&self, i: &Instance) -> Vec<Ref> {
        i.children().to_vec()
    }

    /// Everything below this, with what it takes over from the models around it.
    fn walk(&mut self, r: Ref, folder: &str, given: &Map<String, Value>) {
        let Some(i) = self.dom.get_by_ref(r) else {
            return;
        };
        let class = i.class.as_str();
        if values::is_a(class, "LuaSourceContainer") {
            self.script(i);
            return;
        }
        if values::is_a(class, "BasePart") && class != "Terrain" {
            self.part(i, folder, given);
            for c in self.children(i) {
                let Some(child) = self.dom.get_by_ref(c) else {
                    continue;
                };
                let inside = child.class.as_str();
                if values::is_a(inside, "LuaSourceContainer")
                    || values::is_a(inside, "BasePart")
                    || inside == "Model"
                    || inside == "Folder"
                {
                    self.walk(c, folder, &Map::new());
                }
            }
            return;
        }
        match class {
            "Model" | "Folder" | "Workspace" | "WorldModel" | "Actor" | "Tool" => {
                let mine = data(i);
                if let Some(human) = i
                    .children()
                    .iter()
                    .filter_map(|c| self.dom.get_by_ref(*c))
                    .find(|c| c.class.as_str() == "Humanoid")
                {
                    let _ = human;
                    self.note(format!(
                        "'{}' is a character. It came along as its parts, without joints",
                        i.name
                    ));
                }
                let folder = if class == "Workspace" {
                    String::new()
                } else {
                    i.name.replace('/', "-")
                };
                for c in self.children(i) {
                    self.walk(c, &folder, &mine);
                }
            }
            "Terrain" => {
                if get(i, "SmoothGrid").is_some_and(|v| matches!(v, Variant::BinaryString(b) if AsRef::<[u8]>::as_ref(b).len() > 16)) {
                    self.note("The terrain can't come along. Make land on the Land page and it becomes terrain again".into());
                }
            }
            "Camera" => {}
            _ => *self.skipped.entry(class.to_string()).or_default() += 1,
        }
    }

    fn part(&mut self, i: &Instance, folder: &str, given: &Map<String, Value>) {
        let Some((at, mut rot)) = frame(i) else {
            return;
        };
        if self.out.scene.objects.len() >= MOST_OBJECTS {
            return self.note(format!("only the first {MOST_OBJECTS} parts came along"));
        }
        let Some(Variant::Vector3(s)) = get(i, "Size").or_else(|| get(i, "size")) else {
            return;
        };
        let mut size = vec3(s.x, s.y, s.z) / STUDS;
        let class = i.class.as_str();
        let mut o = Object {
            id: self.next,
            name: if folder.is_empty() {
                i.name.replace('/', "-")
            } else {
                format!("{folder}/{}", i.name.replace('/', "-"))
            },
            ..Default::default()
        };
        self.next += 1;
        let mesh = i
            .children()
            .iter()
            .filter_map(|c| self.dom.get_by_ref(*c))
            .find(|c| c.class.as_str() == "SpecialMesh")
            .map(|m| item(m, "MeshType", "MeshType"))
            .unwrap_or_default();
        o.shape = match (item(i, "Shape", "PartType").as_str(), class, mesh.as_str()) {
            ("Ball", ..) | (_, _, "Sphere") => Shape::Sphere,
            ("Cylinder", ..) | (_, _, "Cylinder") => {
                // Roblox lays them along X.
                rot *= Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
                size = vec3(size.y, size.x, size.z);
                Shape::Cylinder
            }
            ("Wedge", ..) | (_, "WedgePart", _) => {
                o.model = Some(super::run::WEDGE.into());
                Shape::Model
            }
            _ => Shape::Box,
        };
        if matches!(
            class,
            "MeshPart" | "UnionOperation" | "CornerWedgePart" | "TrussPart"
        ) || o.shape == Shape::Box && matches!(mesh.as_str(), "FileMesh" | "Head")
        {
            self.note("Meshes, unions and trusses came along as boxes of their size, because their shapes are on Roblox's servers".into());
        }
        o.material = material_back(&item(i, "Material", "Material"));
        o.tint = rgb(i, "Color")
            .or_else(|| rgb(i, "Color3uint8"))
            .or_else(|| rgb(i, "BrickColor"));
        o.position = at.to_array();
        let (y, x, z) = rot.to_euler(EulerRot::YXZ);
        o.rotation = [x, y, z].map(|a| (a.to_degrees() * 1000.0).round() / 1000.0);
        o.size = size.max(Vec3::splat(0.01)).to_array();
        o.solid = yes(i, "CanCollide", true);
        o.dynamic = !yes(i, "Anchored", false);
        let clear = number(i, "Transparency", 0.0);
        o.visible = clear < 0.99;
        let mut all = given.clone();
        all.extend(data(i));
        let mut extra = Map::new();
        if (0.01..0.99).contains(&clear) {
            extra.insert("Transparency".into(), json!(clear));
        }
        if class == "SpawnLocation" {
            extra.insert("class".into(), json!("SpawnLocation"));
            self.out.scene.spawn = (at + Vec3::Y * (size.y * 0.5 + 0.05)).to_array();
            let ahead = rot * Vec3::NEG_Z;
            self.out.scene.spawn_yaw = (-ahead.x).atan2(-ahead.z).to_degrees();
        }
        if !extra.is_empty() {
            all.insert("roblox".into(), Value::Object(extra));
        }
        o.data = all.into_iter().collect();
        for c in i.children().iter().filter_map(|c| self.dom.get_by_ref(*c)) {
            if matches!(
                c.class.as_str(),
                "PointLight" | "SpotLight" | "SurfaceLight"
            ) {
                let spot = c.class.as_str() != "PointLight";
                o.light = Some(Light {
                    kind: if spot {
                        LightKind::Spot
                    } else {
                        LightKind::Point
                    },
                    color: rgb(c, "Color").unwrap_or(Rgb([255; 3])),
                    intensity: number(c, "Brightness", 1.0).powi(2) * 6.0,
                    range: number(c, "Range", 8.0) / STUDS,
                    ..Default::default()
                });
            } else if !values::is_a(c.class.as_str(), "LuaSourceContainer")
                && !values::is_a(c.class.as_str(), "BasePart")
                && !matches!(
                    c.class.as_str(),
                    "SpecialMesh"
                        | "Weld"
                        | "WeldConstraint"
                        | "Attachment"
                        | "TouchTransmitter"
                        | "Model"
                        | "Folder"
                )
            {
                *self
                    .skipped
                    .entry(c.class.as_str().to_string())
                    .or_default() += 1;
            }
        }
        self.out.scene.objects.push(o);
    }

    fn script(&mut self, i: &Instance) {
        let source = text(i, "Source");
        let side = match (
            i.class.as_str(),
            item(i, "RunContext", "RunContext").as_str(),
        ) {
            ("ModuleScript", _) => Side::Module,
            ("LocalScript", _) | (_, "Client") => Side::Client,
            _ => Side::Server,
        };
        if source.trim().is_empty() {
            return;
        }
        // Where it was matters to scripts that say script.Parent.
        if source.contains("script.Parent") {
            self.note(format!("'{}' uses script.Parent. Scripts stand in ServerScriptService, StarterPlayerScripts or ReplicatedStorage now, so give its part a tag and find it with CollectionService", i.name));
        }
        let base = word(&i.name);
        let name = std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base}-{n}")))
            .map(|n| format!("{n}.{}", side.word()))
            .find(|n| !self.out.scripts.iter().any(|s| s.0.eq_ignore_ascii_case(n)));
        if let Some(name) = name {
            self.out.scripts.push((name, source));
        }
    }
}

/// Read a place or model file: `.rbxl`, `.rbxm`, `.rbxlx` or `.rbxmx`.
pub fn read(path: &Path) -> Result<Found, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dom = if bytes.starts_with(b"<roblox!") {
        rbx_binary::from_reader(&bytes[..])
            .map_err(|e| format!("this is no Roblox file that can be read: {e}"))?
    } else if bytes.starts_with(b"<roblox")
        || bytes.starts_with(b"<?xml")
        || bytes.starts_with(b"\xef\xbb\xbf<roblox")
    {
        rbx_xml::from_reader_default(&bytes[..])
            .map_err(|e| format!("this is no Roblox file that can be read: {e}"))?
    } else {
        return Err(
            "this is no Roblox file. It has to be an .rbxl, .rbxlx, .rbxm or .rbxmx".into(),
        );
    };
    let name = path.file_stem().map_or("Roblox game".into(), |n| {
        super::spoken(&n.to_string_lossy())
    });
    let scene = Scene {
        name,
        objects: vec![],
        scripts: vec![],
        ..Default::default()
    };
    let mut r = Reader {
        dom: &dom,
        out: Found {
            scene,
            scripts: vec![],
            notes: vec![],
        },
        next: 1,
        skipped: Default::default(),
    };
    let mut place = Place::default();
    for top in dom.root().children() {
        let Some(i) = dom.get_by_ref(*top) else {
            continue;
        };
        match i.class.as_str() {
            "Workspace" => {
                place.gravity = number(i, "Gravity", place.gravity).clamp(1.0, 1000.0);
                place.lowest = number(i, "FallenPartsDestroyHeight", place.lowest).clamp(-50_000.0, 0.0);
                r.walk(*top, "", &Map::new());
            }
            "StarterPlayer" => {
                place.walk_speed = number(i, "CharacterWalkSpeed", place.walk_speed).clamp(0.0, 500.0);
                place.jump_height = if yes(i, "CharacterUseJumpPower", false) { (number(i, "CharacterJumpPower", 50.0).powi(2) / (2.0 * place.gravity)).clamp(0.0, 300.0) } else { number(i, "CharacterJumpHeight", place.jump_height).clamp(0.0, 300.0) };
                place.camera_far = number(i, "CameraMaxZoomDistance", place.camera_far).clamp(0.5, 2000.0);
            }
            "Players" => place.respawn = number(i, "RespawnTime", place.respawn).clamp(0.0, 60.0),
            "StarterGui" if !i.children().is_empty() => r.note("What was made by hand in StarterGui can't come along. Make it in a .client script with Instance.new".into()),
            _ => {}
        }
        // Scripts anywhere else. Parts that wait in storage would only be in the way.
        if i.class.as_str() != "Workspace" {
            if values::is_a(i.class.as_str(), "LuaSourceContainer") {
                r.script(i);
            } else if values::is_a(i.class.as_str(), "BasePart")
                || matches!(i.class.as_str(), "Model" | "Folder")
            {
                // A model file has no Workspace.
                r.walk(*top, "", &Map::new());
            } else {
                let mut stored = false;
                for d in dom.descendants_of(*top) {
                    if values::is_a(d.class.as_str(), "LuaSourceContainer") {
                        r.script(d);
                    }
                    stored |= values::is_a(d.class.as_str(), "BasePart");
                }
                if stored {
                    r.note(format!("Parts in {} didn't come along. Put them into Workspace first if the game needs them", i.name));
                }
            }
        }
    }
    let skipped: Vec<String> = r
        .skipped
        .iter()
        .map(|(k, n)| format!("{k} ({n})"))
        .collect();
    if !skipped.is_empty() {
        r.note(format!("left out: {}", skipped.join(", ")));
    }
    let mut out = r.out;
    place.scripts = out.scripts.iter().map(|s| s.0.clone()).collect();
    out.scene.roblox = Some(Box::new(place));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roblox::run::tests::floor;
    use crate::roblox::write;

    #[test]
    fn a_place_comes_back_as_it_was() {
        let mut s = floor();
        s.objects.push(Object {
            id: 2,
            name: "Stage/Post".into(),
            shape: Shape::Cylinder,
            position: [1.0, 2.0, -4.0],
            rotation: [0.0, 30.0, 20.0],
            size: [0.5, 3.0, 0.5],
            tint: Some(Rgb([200, 30, 40])),
            data: [
                ("tags".to_string(), json!("Hazard")),
                ("Damage".to_string(), json!(20.0)),
            ]
            .into(),
            ..Default::default()
        });
        s.spawn = [3.0, 0.1, 5.0];
        s.spawn_yaw = 90.0;
        let place = s.roblox.as_mut().unwrap();
        (place.walk_speed, place.scripts) = (
            20.0,
            vec!["hazards.server".into(), "messages.client".into()],
        );
        let root = std::env::temp_dir().join(format!("railshot-read-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (dom, _) = write::place(&s, &Default::default(), &root).unwrap();
        for ending in ["rbxl", "rbxlx"] {
            let path = root.join(format!("my-place.{ending}"));
            std::fs::write(&path, write::bytes(&dom, ending == "rbxlx").unwrap()).unwrap();
            let f = read(&path).unwrap();
            let post = f
                .scene
                .objects
                .iter()
                .find(|o| o.name == "Stage/Post")
                .unwrap();
            let was = &s.objects[1];
            assert_eq!((post.shape, post.tint), (Shape::Cylinder, was.tint));
            assert!(
                post.pos().distance(was.pos()) < 0.01
                    && post.scale().distance(was.scale()) < 0.01
                    && (post.quat() * Vec3::Y).dot(was.quat() * Vec3::Y) > 0.999
            );
            assert_eq!(post.data["tags"], "Hazard");
            assert_eq!(post.data["Damage"], 20.0);
            let p = f.scene.roblox.as_ref().unwrap();
            assert_eq!((p.walk_speed, p.scripts.len()), (20.0, 2));
            assert!(
                (f.scene.spawn_yaw - 90.0).abs() < 0.1
                    && Vec3::from(f.scene.spawn).distance(vec3(3.0, 0.1, 5.0)) < 0.4,
                "{:?} {}",
                f.scene.spawn,
                f.scene.spawn_yaw
            );
            f.scene.check().unwrap();
        }
        assert!(read(&root.join("none.rbxl")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
