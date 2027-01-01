//! Levels: what stands where, the lights, and where the player starts.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use crate::bytes::Reader;
use crate::package::Package;
use crate::project::{Place, Project, Whole};
use crate::value::{Settings, Value};

/// Where something is, how it is turned and how large it is, in Unreal's way: centimetres, X ahead, Y to the right, Z up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: [f64; 3],
    pub turn: [f64; 4],
    pub scale: [f64; 3],
}

impl Default for Spot {
    fn default() -> Self {
        Self { at: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] }
    }
}

pub fn turned([x, y, z, w]: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross([x, y, z], v).map(|n| n * 2.0);
    let u = cross([x, y, z], t);
    [0, 1, 2].map(|i| v[i] + w * t[i] + u[i])
}

fn both(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

impl Spot {
    /// From degrees as Unreal shows them: pitch, yaw and roll.
    pub fn new(at: [f64; 3], turn: [f64; 3], scale: [f64; 3]) -> Self {
        let [(sp, cp), (sy, cy), (sr, cr)] = turn.map(|d| (d.to_radians() / 2.0).sin_cos());
        let turn = [cr * sp * sy - sr * cp * cy, -cr * sp * cy - sr * cp * sy, cr * cp * sy - sr * sp * cy, cr * cp * cy + sr * sp * sy];
        Self { at, turn, scale }
    }
    /// From a matrix whose rows are the three directions and the place.
    fn from_rows(m: &[f64]) -> Self {
        let row = |i: usize| [m[i * 4], m[i * 4 + 1], m[i * 4 + 2]];
        let mut rows = [row(0), row(1), row(2)];
        let mut scale = rows.map(|r| r.iter().map(|v| v * v).sum::<f64>().sqrt());
        let [a, b, c] = rows;
        let whole = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        if whole < 0.0 {
            scale[0] = -scale[0];
        }
        for (r, s) in rows.iter_mut().zip(scale) {
            *r = r.map(|v| if s == 0.0 { 0.0 } else { v / s });
        }
        // The same as the usual way from a matrix to a turn, with rows for columns.
        let [x, y, z] = rows;
        let trace = x[0] + y[1] + z[2];
        let turn = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4.0]
        } else if x[0] > y[1] && x[0] > z[2] {
            let s = (1.0 + x[0] - y[1] - z[2]).max(1e-12).sqrt() * 2.0;
            [s / 4.0, (x[1] + y[0]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
        } else if y[1] > z[2] {
            let s = (1.0 + y[1] - x[0] - z[2]).max(1e-12).sqrt() * 2.0;
            [(x[1] + y[0]) / s, s / 4.0, (y[2] + z[1]) / s, (z[0] - x[2]) / s]
        } else {
            let s = (1.0 + z[2] - x[0] - y[1]).max(1e-12).sqrt() * 2.0;
            [(z[0] + x[2]) / s, (y[2] + z[1]) / s, s / 4.0, (x[1] - y[0]) / s]
        };
        Self { at: row(3), turn, scale }
    }
    /// What hangs on this, seen from outside.
    pub fn carry(&self, child: &Spot) -> Spot {
        let far = turned(self.turn, [0, 1, 2].map(|i| child.at[i] * self.scale[i]));
        Spot { at: [0, 1, 2].map(|i| self.at[i] + far[i]), turn: both(self.turn, child.turn), scale: [0, 1, 2].map(|i| self.scale[i] * child.scale[i]) }
    }
}

/// A model that stands in a level.
#[derive(Clone, Debug)]
pub struct Thing {
    pub name: String,
    /// The class of the actor it belongs to, such as `StaticMeshActor` or a Blueprint's.
    pub class: String,
    pub mesh: Place,
    /// Has bones.
    pub bones: bool,
    /// Materials that take the place of the model's own, by their numbers.
    pub materials: Vec<Option<Place>>,
    pub spot: Spot,
    pub solid: bool,
    pub visible: bool,
    /// Falls and can be pushed.
    pub falls: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LampKind {
    Sun,
    Point,
    Spot,
    /// A glowing rectangle.
    Panel,
}

#[derive(Clone, Debug)]
pub struct Lamp {
    pub name: String,
    pub kind: LampKind,
    pub spot: Spot,
    /// 0 to 1, as the eye sees them.
    pub color: [f64; 3],
    /// Candela, or lux for the sun.
    pub strength: f64,
    /// How far it reaches, in centimetres.
    pub reach: f64,
    /// From one side of its cone to the other, in degrees.
    pub angle: f64,
    pub shadows: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Level {
    pub name: String,
    pub things: Vec<Thing>,
    pub lamps: Vec<Lamp>,
    /// Where the player starts.
    pub start: Option<Spot>,
    /// What didn't come along, and how often: classes of actors and components.
    pub left: BTreeMap<String, usize>,
    pub troubles: Vec<String>,
}

/// More things than this aren't read from one level.
const MOST: usize = 200_000;

/// Actors that say nothing in a game by themselves, or only hold their components.
const SILENT: [&str; 22] = [
    "WorldSettings", "LevelScriptActor", "Brush", "DefaultPhysicsVolume", "AbstractNavData", "RecastNavMesh", "NavMeshBoundsVolume", "LightmassImportanceVolume", "GameplayDebuggerPlayerManager", "GameplayDebuggerCategoryReplicator",
    "ParticleEventManager", "HUD", "Info", "WorldDataLayers", "WorldPartitionMiniMap", "GameMode", "GameModeBase", "PlayerController", "GameState", "GameStateBase", "GameSession", "InstancedPlacementPartitionActor",
];

impl Project {
    /// The levels of the game: what a person would open, without the parts that they are put together from.
    pub fn levels(&self) -> Vec<String> {
        self.game.files().filter(|f| f.ends_with(".umap") && !f.contains("/_Generated_/") && !f.starts_with("Engine/")).map(String::from).collect()
    }

    /// Reads a level with everything that is loaded along with it.
    pub fn level(&mut self, path: &str) -> Result<Level, String> {
        let mut out = Level { name: path.rsplit('/').next().unwrap_or(path).trim_end_matches(".umap").into(), ..Default::default() };
        let mut done = vec![];
        self.add_level(path, Spot::default(), &mut out, &mut done)?;
        // Large worlds are cut into squares when a game is packaged.
        let squares = format!("{}/_Generated_/", path.trim_end_matches(".umap"));
        let squares: Vec<String> = self.game.files().filter(|f| f.starts_with(&squares) && f.ends_with(".umap")).map(String::from).collect();
        for s in squares {
            if let Err(e) = self.add_level(&s, Spot::default(), &mut out, &mut done) {
                out.troubles.push(e);
            }
        }
        Ok(out)
    }

    fn add_level(&mut self, path: &str, from: Spot, out: &mut Level, done: &mut Vec<String>) -> Result<(), String> {
        if done.len() > 20_000 || done.iter().any(|d| d == path) {
            return Ok(());
        }
        done.push(path.into());
        let p = self.package(path)?;
        let top = p.exports.iter().position(|e| p.class(e) == "Level" && e.name == "PersistentLevel").ok_or_else(|| format!("{path} has no level in it"))? as i32 + 1;
        let mut reader = Parts { spots: HashMap::new(), roots: HashMap::new(), from };
        // The actor that each object belongs to.
        let actor = |mut i: i32| -> Option<usize> {
            for _ in 0..30 {
                let outer = p.export(i)?.outer;
                if outer == top {
                    return Some(i as usize - 1);
                }
                i = outer;
            }
            None
        };
        let mut actors: HashMap<usize, (String, String, bool)> = HashMap::new();
        let mut shown: HashMap<usize, bool> = HashMap::new();
        for at in 0..p.exports.len() {
            if p.exports[at].outer == top {
                let (own, base) = self.class(&p, at);
                let whole = self.whole(&p, at);
                let hidden = whole.as_ref().is_ok_and(|w| w.yes("bHidden").unwrap_or(false));
                if let Ok(w) = &whole
                    && let Some(i) = w.0[0].1.object("RootComponent").filter(|i| *i > 0)
                {
                    reader.roots.insert(at, i as usize - 1);
                }
                actors.insert(at, (own, base, hidden));
            }
        }
        for at in 0..p.exports.len() {
            let Some(owner) = actor(at as i32 + 1).filter(|o| *o != at) else { continue };
            let Some((class, of, hidden)) = actors.get(&owner).cloned() else { continue };
            // Simple stand-ins for what is far away.
            if of == "WorldPartitionHLOD" || of == "LODActor" {
                shown.insert(owner, true);
                continue;
            }
            let (own, base) = self.class(&p, at);
            if !base.ends_with("Component") {
                continue;
            }
            let whole = match self.whole(&p, at) {
                Ok(w) => w,
                Err(e) => {
                    out.troubles.push(e);
                    continue;
                }
            };
            let seen = match base.as_str() {
                "StaticMeshComponent" | "InstancedStaticMeshComponent" | "HierarchicalInstancedStaticMeshComponent" | "FoliageInstancedStaticMeshComponent" | "GrassInstancedStaticMeshComponent" | "SplineMeshComponent" | "SkeletalMeshComponent" | "PoseableMeshComponent" => {
                    let bones = !base.contains("Static") && base != "SplineMeshComponent";
                    let names: &[&str] = if bones { &["SkeletalMeshAsset", "SkinnedAsset", "SkeletalMesh"] } else { &["StaticMesh"] };
                    let mesh = names.iter().find_map(|n| whole.object(n).filter(|o| o.1 != 0)).and_then(|(p, i)| self.locate(&p, i));
                    let Some(mesh) = mesh.map(|m| Self::place(&m)) else { continue };
                    if base == "SplineMeshComponent" {
                        *out.left.entry("SplineMeshComponent (comes without its bend)".into()).or_default() += 1;
                    }
                    let spot = reader.spot(self, &p, at, owner);
                    let thing = Thing {
                        name: p.exports[owner].name.clone(),
                        class: class.clone(),
                        mesh,
                        bones,
                        materials: self.overrides(&whole),
                        spot,
                        solid: solid(&whole),
                        visible: !hidden && whole.yes("bVisible").unwrap_or(true) && !whole.yes("bHiddenInGame").unwrap_or(false),
                        falls: whole.first(|s| s.group("BodyInstance").and_then(|b| b.yes("bSimulatePhysics"))).unwrap_or(false),
                    };
                    if base.contains("Instanced") {
                        match self.instances(&p, at) {
                            Ok(all) => out.things.extend(all.iter().map(|s| Thing { spot: spot.carry(s), ..thing.clone() })),
                            Err(e) => out.troubles.push(format!("{}: {e}", p.exports[at].name)),
                        }
                    } else {
                        out.things.push(thing);
                    }
                    if out.things.len() > MOST {
                        return Err(format!("the level has more than {MOST} things in it"));
                    }
                    true
                }
                "PointLightComponent" | "SpotLightComponent" | "RectLightComponent" | "DirectionalLightComponent" => {
                    if !hidden && whole.yes("bVisible").unwrap_or(true) && whole.yes("bAffectsWorld").unwrap_or(true) {
                        out.lamps.push(lamp(&p.exports[owner].name, &base, &whole, reader.spot(self, &p, at, owner)));
                    }
                    true
                }
                _ => {
                    if class_matters(&base) {
                        *out.left.entry(own).or_default() += 1;
                    }
                    false
                }
            };
            *shown.entry(owner).or_default() |= seen;
        }
        for (at, (own, base, _)) in &actors {
            if base == "PlayerStart" {
                if out.start.is_none()
                    && let Some(root) = reader.roots.get(at).copied()
                {
                    out.start = Some(reader.spot(self, &p, root, *at));
                }
            } else if !shown.get(at).copied().unwrap_or(false) && !SILENT.contains(&base.as_str()) && !own.ends_with("Volume") && !base.ends_with("Component") && base.chars().next().is_some_and(char::is_uppercase) {
                *out.left.entry(own.clone()).or_default() += 1;
            }
        }
        self.add_others(&p, from, out, done);
        Ok(())
    }

    /// Levels that are loaded together with this one.
    fn add_others(&mut self, p: &Arc<Package>, from: Spot, out: &mut Level, done: &mut Vec<String>) {
        for at in 0..p.exports.len() {
            if !p.class(&p.exports[at]).starts_with("LevelStreaming") {
                continue;
            }
            let Ok((s, _)) = self.read(p, at) else { continue };
            let Some(path) = s.text("WorldAsset").filter(|t| !t.is_empty()) else { continue };
            let package = path.split('.').next().unwrap_or(path);
            let Some(file) = self.game.file_of(package).map(String::from) else { continue };
            let own = s.group("LevelTransform").map_or(Spot::default(), |t| Spot {
                at: t.numbers("Translation").unwrap_or_default(),
                turn: t.numbers("Rotation").unwrap_or([0.0, 0.0, 0.0, 1.0]),
                scale: t.numbers("Scale3D").unwrap_or([1.0; 3]),
            });
            if let Err(e) = self.add_level(&file, from.carry(&own), out, done) {
                out.troubles.push(e);
            }
        }
    }

    fn overrides(&mut self, whole: &Whole) -> Vec<Option<Place>> {
        let Some((p, s)) = whole.0.iter().find(|(_, s)| !s.list("OverrideMaterials").is_empty()) else { return vec![] };
        s.list("OverrideMaterials").iter().map(|v| if let Value::Object(i) = v { self.locate(p, *i).map(|f| Self::place(&f)) } else { None }).collect()
    }

    /// The places of one model that stands in many at once.
    fn instances(&mut self, p: &Arc<Package>, at: usize) -> Result<Vec<Spot>, String> {
        let (s, start) = self.read(p, at)?;
        let v = self.version;
        let exact = p.files.1 >= 1004;
        let e = &p.exports[at];
        let mut r = Reader { data: &p.data[..e.at + e.size], at: start };
        let r = &mut r;
        if r.left() == 0 {
            return Ok(vec![]);
        }
        if v.five(2) {
            for _ in 0..r.count(12)? {
                r.skip(4 + 8)?;
            }
        }
        if v.five(1) && ["bComputeBoundsOnceForGame", "bComputedBoundsOnceForGame"].iter().any(|n| s.yes(n).unwrap_or(false)) && r.flag()? {
            r.skip(56)?;
        }
        for _ in 0..r.count(3)? {
            let all = r.u8()?;
            r.skip(1)?;
            if all & 2 == 0 {
                r.skip(if v.five(5) { 32 } else { 16 })?;
            }
            if r.u8()? == 1 {
                let all = r.u8()?;
                r.skip(1 + 4)?;
                if r.count(0)? > 0 && all & 2 == 0 {
                    let size = r.count(0)?;
                    let n = r.count(size)?;
                    r.skip(size * n)?;
                }
            }
        }
        if v.five(5) && r.flag()? {
            r.skip(4)?;
        }
        r.skip(4)?;
        if v.five(5) && !r.flag()? {
            return Ok(vec![]);
        }
        let size = r.count(0)?;
        let n = r.count(size)?;
        if size != if exact { 128 } else { 64 } {
            return Err(format!("places of {size} bytes aren't known"));
        }
        (0..n).map(|_| {
            let mut m = [0.0; 16];
            for v in &mut m {
                *v = if exact { r.f64()? } else { r.f32()? as f64 };
            }
            Ok(Spot::from_rows(&m))
        }).collect()
    }
}

/// Components that a person would miss, when they don't come along.
fn class_matters(base: &str) -> bool {
    ["Particle", "Niagara", "Landscape", "Audio", "Decal", "Widget", "TextRender", "Spline", "Cable", "ChildActor", "Model", "Water", "Brush", "GeometryCollection", "Groom", "Camera"].iter().any(|w| base.starts_with(w))
        && !["BrushComponent", "LandscapeHeightfieldCollisionComponent"].contains(&base)
}

fn solid(w: &Whole) -> bool {
    let body = |s: &Settings| -> Option<bool> {
        let b = s.group("BodyInstance")?;
        if let Some(name) = b.text("CollisionProfileName") {
            return Some(!["NoCollision", "OverlapAll", "OverlapAllDynamic", "OverlapOnlyPawn", "Trigger", "UI"].contains(&name));
        }
        b.text("CollisionEnabled").map(|c| c != "NoCollision" && c != "QueryOnly")
    };
    w.first(body).unwrap_or(true)
}

fn lamp(name: &str, base: &str, w: &Whole, spot: Spot) -> Lamp {
    let kind = match base {
        "SpotLightComponent" => LampKind::Spot,
        "RectLightComponent" => LampKind::Panel,
        "DirectionalLightComponent" => LampKind::Sun,
        _ => LampKind::Point,
    };
    let mut color = w.numbers::<3>("LightColor").map_or([1.0; 3], |c| c.map(|v| v / 255.0));
    if w.yes("bUseTemperature").unwrap_or(false) {
        let warm = warmth(w.number("Temperature").unwrap_or(6500.0));
        color = [0, 1, 2].map(|i| color[i] * warm[i]);
    }
    let sun = kind == LampKind::Sun;
    let intensity = w.number("Intensity").unwrap_or(if sun { 10.0 } else { 5000.0 });
    let angle = w.number("OuterConeAngle").unwrap_or(44.0).clamp(1.0, 89.0);
    let strength = strength(kind, intensity, w.text("IntensityUnits").as_deref().unwrap_or_default(), angle);
    Lamp {
        name: name.into(),
        kind,
        spot,
        color,
        strength,
        reach: w.number("AttenuationRadius").unwrap_or(1000.0),
        angle: if kind == LampKind::Spot { angle * 2.0 } else { 160.0 },
        shadows: w.yes("CastShadows").unwrap_or(true),
    }
}

/// Candela, from a number and its unit as Unreal has them. The angle is half of a spotlight's cone, in degrees.
pub fn strength(kind: LampKind, intensity: f64, unit: &str, angle: f64) -> f64 {
    match unit {
        _ if kind == LampKind::Sun => intensity,
        "Candelas" => intensity,
        "Lumens" => intensity / match kind {
            LampKind::Spot => std::f64::consts::TAU * (1.0 - angle.to_radians().cos()),
            LampKind::Panel => std::f64::consts::PI,
            _ => 2.0 * std::f64::consts::TAU,
        },
        "EV" => 2f64.powf(intensity),
        // Plain numbers stand for hundredths of a lamp of 6.25 candela.
        _ => intensity / 625.0,
    }
}

/// The colour of something that hot, in kelvin.
pub fn warmth(k: f64) -> [f64; 3] {
    let t = k.clamp(1000.0, 15000.0) / 100.0;
    let red = if t <= 66.0 { 1.0 } else { 1.2929 * (t - 60.0).powf(-0.1332) };
    let green = if t <= 66.0 { 0.3901 * t.ln() - 0.6318 } else { 1.1299 * (t - 60.0).powf(-0.0755) };
    let blue = if t >= 66.0 { 1.0 } else if t <= 19.0 { 0.0 } else { 0.5432 * (t - 10.0).ln() - 1.1963 };
    [red, green, blue].map(|v| v.clamp(0.0, 1.0))
}

/// Works out where the parts of actors are, which hang on each other.
struct Parts {
    spots: HashMap<usize, Spot>,
    roots: HashMap<usize, usize>,
    from: Spot,
}

impl Parts {
    fn spot(&mut self, g: &mut Project, p: &Arc<Package>, at: usize, actor: usize) -> Spot {
        self.find(g, p, at, actor, 0)
    }
    fn find(&mut self, g: &mut Project, p: &Arc<Package>, at: usize, actor: usize, deep: usize) -> Spot {
        if let Some(s) = self.spots.get(&at) {
            return *s;
        }
        let Ok(w) = g.whole(p, at) else { return self.from };
        let own = Spot::new(
            w.numbers("RelativeLocation").unwrap_or_default(),
            w.numbers("RelativeRotation").unwrap_or_default(),
            w.numbers("RelativeScale3D").unwrap_or([1.0; 3]),
        );
        let root = self.roots.get(&actor).copied();
        let on = w.0[0].1.object("AttachParent").filter(|i| *i > 0).map(|i| i as usize - 1);
        // Parts that the engine itself puts together don't say that they hang on the main one.
        let on = on.or(root.filter(|r| *r != at)).filter(|o| *o != at && *o < p.exports.len() && deep < 50);
        let spot = match on {
            Some(o) => self.find(g, p, o, actor, deep + 1).carry(&own),
            None => self.from.carry(&own),
        };
        self.spots.insert(at, spot);
        spot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) {
        assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6), "{a:?} {b:?}");
    }

    #[test]
    fn turns_are_those_of_unreal() {
        // Yaw goes from X to Y, and pitch lifts the nose.
        near(turned(Spot::new([0.0; 3], [0.0, 90.0, 0.0], [1.0; 3]).turn, [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]);
        near(turned(Spot::new([0.0; 3], [90.0, 0.0, 0.0], [1.0; 3]).turn, [1.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
        // Roll tilts to the right.
        near(turned(Spot::new([0.0; 3], [0.0, 0.0, 90.0], [1.0; 3]).turn, [0.0, 1.0, 0.0]), [0.0, 0.0, -1.0]);
    }

    #[test]
    fn a_matrix_and_a_turn_say_the_same() {
        for (turn, scale) in [([10.0, 20.0, 30.0], [1.0, 2.0, 3.0]), ([80.0, 170.0, -140.0], [1.0; 3]), ([0.0, 180.0, 0.0], [2.0; 3]), ([5.0, 90.0, 180.0], [-1.0, 1.0, 1.0])] {
            let s = Spot::new([4.0, 5.0, 6.0], turn, scale);
            let mut m = [0.0; 16];
            for i in 0..3 {
                let mut v = [0.0; 3];
                v[i] = scale[i];
                m[i * 4..i * 4 + 3].copy_from_slice(&turned(s.turn, v));
            }
            m[12..15].copy_from_slice(&s.at);
            let back = Spot::from_rows(&m);
            for v in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.3, -2.0, 1.0]] {
                let of = |s: &Spot| s.carry(&Spot { at: v, ..Default::default() }).at;
                near(of(&s), of(&back));
            }
        }
    }
}
