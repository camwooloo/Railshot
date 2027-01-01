//! Weapon particle effects: what the extractor took from the game, as it is in the files. `particles` simulates and draws it, `glows`
//! has the colors that actions put on the materials.
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::math::*;
use crate::render::gpu;
use crate::render::model::read_bone;
use crate::render::paint::Kit;
use crate::skeleton::{Bone, quat};
use bytemuck::{Pod, Zeroable};
use std::collections::BTreeMap;
use wgpu::{Buffer, BufferUsages};

/// Value that changes over time, as a ready table. `op`: 1 fixed or curve, 2 roll between two limits, 3 roll of one of the two limits,
/// 4 one value for each shot of a burst (tracers).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxCurve {
    pub op: i32,
    pub n: usize,
    pub step: usize,
    pub sub: usize,
    pub gate: i32,
    pub scale: f32,
    pub base: f32,
    pub v: Vec<f32>,
}

/// The modules of Unreal that the engine knows; the others are ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Life,
    Size,
    SizeOverLife,
    SizeScale,
    SizeBySpeed,
    Color,
    ColorOverLife,
    ColorScale,
    SkinColor,
    Place,
    Sphere,
    Cylinder,
    FxBone,
    Speed,
    VelocityOverLife,
    Acceleration,
    ConstantAcceleration,
    Drag,
    Spin,
    SpinRate,
    SpinRateOverLife,
    ModelSpin,
    ModelSpinRate,
    ModelSpinRateOverLife,
    SubImage,
    Parameters,
    Offset,
    Pivot,
    Axis,
    Orbit,
    Cone,
    OfEmitter,
    InheritVelocity,
    SubFilm,
    DirectPlace,
    AccelerationOverLife,
    Attractor,
    SpinOverLife,
    ModelSpinRateSum,
    FollowsSource,
    WorldPlace,
}

fn module(name: &str) -> Option<Does> {
    Some(match name {
        "Lifetime" | "PreciseLifetime" => Does::Life,
        "Size" => Does::Size,
        "SizeMultiplyLife" => Does::SizeOverLife,
        "SizeScale" => Does::SizeScale,
        "SizeScaleBySpeed" => Does::SizeBySpeed,
        "Color" => Does::Color,
        "ColorOverLife" => Does::ColorOverLife,
        "ColorScaleOverLife" => Does::ColorScale,
        "VariantColor" => Does::SkinColor,
        "Location" => Does::Place,
        "LocationPrimitiveSphere" => Does::Sphere,
        "LocationPrimitiveCylinder" => Does::Cylinder,
        "LocationBoneSocket" => Does::FxBone,
        "Velocity" => Does::Speed,
        "VelocityOverLifetime" => Does::VelocityOverLife,
        "VelocityCone" => Does::Cone,
        "Acceleration" => Does::Acceleration,
        "AccelerationConstant" => Does::ConstantAcceleration,
        "AccelerationDrag" => Does::Drag,
        "Rotation" => Does::Spin,
        "RotationRate" => Does::SpinRate,
        "RotationRateMultiplyLife" => Does::SpinRateOverLife,
        "MeshRotation" => Does::ModelSpin,
        "MeshRotationRate" => Does::ModelSpinRate,
        "MeshRotationRateMultiplyLife" => Does::ModelSpinRateOverLife,
        "SubUV" => Does::SubImage,
        "ParameterDynamic" => Does::Parameters,
        "CameraOffset" => Does::Offset,
        "PivotOffset" => Does::Pivot,
        "OrientationAxisLock" => Does::Axis,
        "Orbit" => Does::Orbit,
        "LocationEmitter" => Does::OfEmitter,
        "VelocityInheritParent" => Does::InheritVelocity,
        "SubUVMovie" => Does::SubFilm,
        "LocationDirect" => Does::DirectPlace,
        "AccelerationOverLifetime" => Does::AccelerationOverLife,
        "AttractorPoint" => Does::Attractor,
        "RotationOverLifetime" => Does::SpinOverLife,
        "MeshRotationRateOverLife" => Does::ModelSpinRateSum,
        "SourceMovement" => Does::FollowsSource,
        "LocationWorldOffset" => Does::WorldPlace,
        _ => return None,
    })
}

/// Number the skin's logic writes on the effect from the start of a state, or from its end ("-"), 40 per second.
#[derive(Clone, Debug, PartialEq)]
pub struct Driven {
    pub which: usize,
    pub state: String,
    pub values: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxModule {
    pub does: Does,
    pub c: Vec<FxCurve>,
    pub f: Vec<f32>,
    pub t: Vec<String>,
    pub driven: Vec<Driven>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub n: i32,
    pub min: i32,
    pub t: f32,
}

/// Messages between emitters of the same effect: one reports that a particle was born, died or came out in a burst and another releases
/// its own there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum When {
    #[default]
    Any,
    Spawns,
    Dies,
    Bumps,
    Burst,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notifies {
    pub when: When,
    pub each: i32,
    pub first: bool,
    pub last: bool,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listens {
    pub when: When,
    pub in_system: bool,
    pub slays: bool,
    pub to: bool,
    pub name: String,
    pub count: FxCurve,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxEmitter {
    pub name: String,
    /// -1: a flat particle, or a ribbon.
    pub model: i32,
    pub parts: Vec<usize>,
    pub mods: Vec<FxModule>,
    pub rate: FxCurve,
    pub rate_scale: FxCurve,
    pub burst_scale: FxCurve,
    pub bursts: Vec<Burst>,
    pub notifies: Vec<Notifies>,
    pub listens: Vec<Listens>,
    pub duration: f32,
    pub lag: f32,
    pub min_duration: f32,
    pub min_delay: f32,
    pub per_distance: f32,
    pub distance_rate: FxCurve,
    pub delay_first_only: bool,
    pub invisible: bool,
    pub no_rate: bool,
    pub model_pivot: Vec3,
    /// How the model turns to the camera, in the game's order; 20 to 22 are the old modes.
    pub faces: i32,
    pub axis_lock: i32,
    pub order: i32,
    pub faces_direction: bool,
    pub spins_on_axis: bool,
    pub laps: i32,
    pub alignment: i32,
    pub interpolate: i32,
    pub columns: i32,
    pub lines: i32,
    pub turns: i32,
    pub axis: i32,
    pub local: bool,
    pub kill_end: bool,
    pub kill_turns_off: bool,
    pub origin: Vec3,
    pub spin: Vec3,
    pub rpy: Vec3,
    pub rpy_range: FxCurve,
    pub lying_panel: bool,
    pub pivot: [f32; 2],
    /// A continuous strip through all the particles.
    pub ribbon: bool,
    /// Distance at which the texture repeats (0: once along the whole length).
    pub ribbon_step: f32,
    /// 0 facing the camera, 1 piece height, 2 world height.
    pub ribbon_axis: i32,
    /// Ribbon with a single stretch, between the two ends of a tracer.
    pub beam: bool,
    /// Above 0: paints what is inside a ball instead of its model; see `BallPaint`.
    pub ball_edge: f32,
}

impl Default for FxEmitter {
    fn default() -> Self {
        Self {
            name: String::new(),
            model: -1,
            parts: Vec::new(),
            mods: Vec::new(),
            rate: FxCurve::default(),
            rate_scale: FxCurve::default(),
            burst_scale: FxCurve::default(),
            bursts: Vec::new(),
            notifies: Vec::new(),
            listens: Vec::new(),
            duration: 1.0,
            lag: 0.0,
            min_duration: -1.0,
            min_delay: -1.0,
            per_distance: 50.0,
            distance_rate: FxCurve::default(),
            delay_first_only: false,
            invisible: false,
            no_rate: false,
            model_pivot: Vec3::default(),
            faces: -1,
            axis_lock: 0,
            order: 0,
            faces_direction: false,
            spins_on_axis: false,
            laps: 0,
            alignment: 0,
            interpolate: 0,
            columns: 1,
            lines: 1,
            turns: 0,
            axis: 0,
            local: false,
            kill_end: false,
            kill_turns_off: false,
            origin: Vec3::default(),
            spin: Vec3::default(),
            rpy: Vec3::default(),
            rpy_range: FxCurve::default(),
            lying_panel: false,
            pivot: [0.0; 2],
            ribbon: false,
            ribbon_step: 0.0,
            ribbon_axis: 0,
            beam: false,
            ball_edge: 0.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxSystem {
    pub name: String,
    pub emitters: Vec<FxEmitter>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct FxPart {
    pub mat: i32,
    pub start: i32,
    pub total: i32,
}

#[derive(Clone, Debug, Default)]
pub struct FxModel {
    /// Corners and triangles; none when it is empty.
    pub buffers: Option<(Buffer, Buffer)>,
    pub parts: Vec<FxPart>,
    /// Box around it.
    pub middle: Vec3,
    pub half: Vec3,
}

/// Size of a corner of a model.
pub const MESH_CORNER: usize = 76;

#[derive(Clone, Debug, PartialEq)]
pub struct FxPlace {
    pub action: String,
    pub point: String,
    pub system: usize,
    pub zoom: i32,
    pub error_type: i32,
    pub vanishes: i32,
    pub order: i32,
    pub group: i32,
    pub lag: f32,
    pub in_camera: bool,
    pub local: Bone,
    /// Stays as it is in the left hand.
    pub unmirrored: bool,
    pub min_error: f32,
    pub max_error: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxPoint {
    pub name: String,
    pub bone: String,
    pub local: Bone,
}

/// An endless particle stays until the action ends, even after the emitter finishes its laps (the flames of the Ayakashi inspection).
pub fn lasts(action: &str) -> bool {
    matches!(action, names::EQUIP | names::RELOAD | names::INSPECT)
}

/// On until someone turns it off.
pub fn continuous(action: &str) -> bool {
    matches!(
        action,
        names::ALWAYS | names::SIGHT | names::AIM_IDLE | names::SMOKE | names::OF_HANDS
    )
}

/// What never changes once it is read: the particles in the air keep it, also when the weapon is gone.
#[derive(Clone, Debug, Default)]
pub struct EffectFile {
    pub points: Vec<FxPoint>,
    pub models: Vec<FxModel>,
    pub systems: Vec<FxSystem>,
    pub places: Vec<FxPlace>,
}

/// The values of one module of the game, by name: numbers, or a text.
#[derive(Default)]
struct Props(BTreeMap<String, (Vec<f32>, String)>);

impl Props {
    fn read(l: &mut FileReader) -> Result<Self> {
        let mut p = Self::default();
        for _ in 0..l.count(8)? {
            let q = p.0.entry(l.text()?).or_default();
            if l.int()? == 2 {
                q.1 = l.text()?;
            } else {
                q.0 = l.list()?;
            }
        }
        Ok(p)
    }

    fn all(&self, k: &str) -> &[f32] {
        self.0.get(k).map_or(&[], |p| &p.0)
    }

    fn num(&self, k: &str, otherwise: f32) -> f32 {
        self.all(k).first().copied().unwrap_or(otherwise)
    }

    fn yes(&self, k: &str) -> bool {
        self.num(k, 0.0) > 0.0
    }

    fn txt(&self, k: &str) -> &str {
        self.0.get(k).map_or("", |p| &p.1)
    }

    fn vet(&self, k: &str) -> Vec3 {
        match *self.all(k) {
            [x, y, z, ..] => vec3(x, y, z),
            _ => Vec3::default(),
        }
    }

    fn cur(&self, k: &str) -> FxCurve {
        let [op, n, step, sub, scale, base, gate, v @ ..] = self.all(k) else {
            return FxCurve::default();
        };
        let (op, n, step, sub) = (*op as i32, *n as i32, *step as i32, *sub as i32);
        if v.is_empty()
            || n <= 0
            || step <= 0
            || sub < 0
            || n as u64 * step as u64 > v.len() as u64
            || op > 1 && i64::from(sub) * 2 > i64::from(step)
        {
            return FxCurve::default();
        }
        FxCurve {
            op,
            n: n as usize,
            step: step as usize,
            sub: sub as usize,
            gate: *gate as i32,
            scale: *scale,
            base: *base,
            v: v.to_vec(),
        }
    }

    fn when(&self, k: &str) -> When {
        let v = self.txt(k);
        match () {
            () if v.ends_with("Spawn") => When::Spawns,
            () if v.ends_with("Death") => When::Dies,
            () if v.ends_with("Collision") => When::Bumps,
            () if v.ends_with("Burst") => When::Burst,
            () => When::Any,
        }
    }

    /// Without a name, one side saves None and the other saves nothing: it is the same event.
    fn event(&self, k: &str) -> String {
        match self.txt(k) {
            "None" => String::new(),
            other => other.to_owned(),
        }
    }
}

/// Which one of them a text ends with.
fn ends(a: &str, with: &[(&str, i32)]) -> i32 {
    with.iter().find(|w| a.ends_with(w.0)).map_or(0, |w| w.1)
}

/// The place in the list, counted from 1; 0 when it is not in it.
fn among(a: &str, list: &[&str]) -> i32 {
    list.iter()
        .position(|q| *q == a)
        .map_or(0, |k| k as i32 + 1)
}

const FACING: [&str; 13] = [
    "XAxisFacing_NoUp",
    "XAxisFacing_ZUp",
    "XAxisFacing_NegativeZUp",
    "XAxisFacing_YUp",
    "XAxisFacing_NegativeYUp",
    "LockedAxis_ZAxisFacing",
    "LockedAxis_NegativeZAxisFacing",
    "LockedAxis_YAxisFacing",
    "LockedAxis_NegativeYAxisFacing",
    "VelocityAligned_ZAxisFacing",
    "VelocityAligned_NegativeZAxisFacing",
    "VelocityAligned_YAxisFacing",
    "VelocityAligned_NegativeYAxisFacing",
];
const AXES: [&str; 9] = [
    "EPAL_X",
    "EPAL_Y",
    "EPAL_Z",
    "EPAL_NEGATIVE_X",
    "EPAL_NEGATIVE_Y",
    "EPAL_NEGATIVE_Z",
    "EPAL_ROTATE_X",
    "EPAL_ROTATE_Y",
    "EPAL_ROTATE_Z",
];
const FLIPS: [&str; 7] = [
    "FlipUV",
    "FlipUOnly",
    "FlipVOnly",
    "RandomFlipUV",
    "RandomFlipUOnly",
    "RandomFlipVOnly",
    "RandomFlipUVIndependent",
];

impl FxEmitter {
    fn take(&mut self, kind: &str, p: &Props, system: &str) {
        let e = self;
        match kind {
            "ParticleModuleRequired" => {
                e.alignment = ends(
                    p.txt("ScreenAlignment"),
                    &[
                        ("Rectangle", 1),
                        ("Velocity", 2),
                        ("FacingCameraPosition", 3),
                        ("DistanceBlend", 3),
                        ("AwayFromCenter", 4),
                        ("TypeSpecific", 5),
                    ],
                );
                e.name = p.txt(names::EMITTER_NAME).to_owned();
                e.invisible = p.yes(names::DOES_NOT_DRAW);
                e.delay_first_only = p.yes("bDelayFirstLoopOnly");
                if p.yes("bEmitterDelayUseRange") {
                    e.min_delay = p.num("EmitterDelayLow", 0.0);
                }
                if p.yes("bEmitterDurationUseRange") {
                    e.min_duration = p.num("EmitterDurationLow", 0.0);
                }
                e.order = ends(
                    p.txt("SortMode"),
                    &[
                        ("NewestFirst", 1),
                        ("DistanceToView", 2),
                        ("ViewProjDepth", 2),
                    ],
                );
                e.interpolate = ends(
                    p.txt("InterpolationMethod"),
                    &[
                        ("Linear", 1),
                        ("Linear_Blend", 2),
                        ("Random", 3),
                        ("Random_Blend", 3),
                    ],
                );
                e.turns = among(p.txt("UVFlippingMode"), &FLIPS);
                e.columns = (p.num("SubImages_Horizontal", 1.0) as i32).max(1);
                e.lines = (p.num("SubImages_Vertical", 1.0) as i32).max(1);
                e.duration = p.num("EmitterDuration", 1.0);
                e.laps = p.num("EmitterLoops", 0.0) as i32;
                e.lag = p.num("EmitterDelay", 0.0);
                e.local = p.yes("bUseLocalSpace");
                e.kill_end = p.yes("bKillOnCompleted");
                e.kill_turns_off = p.yes("bKillOnDeactivate");
                e.origin = p.vet("EmitterOrigin");
                // the file stores pitch, yaw, roll
                let g = p.vet("EmitterRotation");
                e.spin = vec3(g.z, g.x, g.y);
                return;
            }
            "ParticleModuleSpawn" => {
                e.rate = p.cur("Rate");
                e.rate_scale = p.cur("RateScale");
                e.burst_scale = p.cur("BurstScale");
                for k in 0..(p.num("BurstList.n", 0.0) as i32).min(64) {
                    let b = format!("BurstList[{k}].");
                    e.bursts.push(Burst {
                        n: p.num(&(b.clone() + "Count"), 0.0) as i32,
                        min: p.num(&(b.clone() + "CountLow"), -1.0) as i32,
                        t: p.num(&(b + "Time"), 0.0),
                    });
                }
                return;
            }
            "ParticleModuleEventGenerator" => {
                for k in 0..(p.num("Events.n", 0.0) as i32).min(16) {
                    let b = format!("Events[{k}].");
                    e.notifies.push(Notifies {
                        when: p.when(&(b.clone() + "Type")),
                        each: p.num(&(b.clone() + "Frequency"), 0.0) as i32,
                        first: p.yes(&(b.clone() + "FirstTimeOnly")),
                        last: p.yes(&(b.clone() + "LastTimeOnly")),
                        name: p.event(&(b + "CustomName")),
                    });
                }
                return;
            }
            "ParticleModuleEventReceiverSpawn" | "ParticleModuleEventReceiverKillParticles" => {
                e.listens.push(Listens {
                    when: p.when("EventGeneratorType"),
                    name: p.event("EventName"),
                    in_system: p.yes("bUsePSysLocation"),
                    slays: kind.ends_with("KillParticles"),
                    to: p.yes("bStopSpawning"),
                    count: p.cur("SpawnCount"),
                });
                return;
            }
            "ParticleModuleTypeDataRibbon" => {
                e.ribbon = true;
                e.ribbon_step = p.num("TilingDistance", 0.0);
                e.ribbon_axis = ends(p.txt("RenderAxis"), &[("SourceUp", 1), ("WorldUp", 2)]);
                return;
            }
            "ParticleModuleTypeDataBeam2" => {
                e.ribbon = true;
                e.beam = true;
                e.ribbon_step = p.num("TextureTileDistance", 0.0);
                return;
            }
            "ParticleModuleTypeDataMesh" => {
                e.rpy = vec3(p.num("Roll", 0.0), p.num("Pitch", 0.0), p.num("Yaw", 0.0));
                e.rpy_range = p.cur("RollPitchYawRange");
                e.ball_edge = p.num(names::BALL_EDGE, 0.0);
                e.lying_panel = system.contains("ADS_Circle_ProjectionPannel");
                if p.yes("bCameraFacing") {
                    e.faces = (among(p.txt("CameraFacingOption"), &FACING) - 1).max(0);
                } else if e.alignment == 5 {
                    e.faces = ends(
                        p.txt("MeshAlignment"),
                        &[("WithSpin", 21), ("WithLockedAxis", 22)],
                    )
                    .max(20);
                }
                e.axis_lock = among(p.txt("AxisLockOption"), &AXES[..6]);
                e.faces_direction = p.yes("bFaceCameraDirectionRatherThanPosition");
                e.spins_on_axis = p.yes("bApplyParticleRotationAsSpin");
                return;
            }
            "ParticleModuleMeshPivotOffset" => {
                e.model_pivot = p.vet("PivotOffset");
                return;
            }
            "ParticleModuleSpawnPerUnit" => {
                e.distance_rate = p.cur("SpawnPerUnit");
                e.per_distance = p.num("UnitScalar", 50.0).max(1e-3);
                e.no_rate = p.num("bProcessSpawnRate", 1.0) <= 0.0;
                return;
            }
            _ => {}
        }
        let name = kind
            .split_once("ParticleModule")
            .map_or(kind, |(_, after)| after);
        let Some(does) = module(name.strip_suffix("_Seeded").unwrap_or(name)) else {
            return;
        };
        let mut m = FxModule {
            does,
            c: Vec::new(),
            f: Vec::new(),
            t: Vec::new(),
            driven: Vec::new(),
        };
        let cur = |k: &str| p.cur(k);
        let num = |k: &str, otherwise: f32| p.num(k, otherwise);
        match does {
            Does::Life => m.c = vec![cur("Lifetime")],
            Does::Size => m.c = vec![cur("StartSize")],
            Does::SizeOverLife => {
                m.c = vec![cur("LifeMultiplier")];
                m.f = vec![
                    num("MultiplyX", 1.0),
                    num("MultiplyY", 1.0),
                    num("MultiplyZ", 1.0),
                ];
            }
            Does::SizeScale => m.c = vec![cur("SizeScale")],
            Does::SizeBySpeed => {
                for k in ["SpeedScale", "MaxScale"] {
                    let two = p.all(k).get(..2).unwrap_or(&[0.0; 2]);
                    m.f.extend_from_slice(two);
                }
            }
            Does::Color => m.c = vec![cur("StartColor"), cur("StartAlpha")],
            Does::ColorOverLife => m.c = vec![cur("ColorOverLife"), cur("AlphaOverLife")],
            Does::ColorScale => {
                m.c = vec![cur("ColorScaleOverLife"), cur("AlphaScaleOverLife")];
                m.f = vec![num("bEmitterTime", 0.0)];
            }
            Does::SkinColor => {
                // alpha 0 = color nobody filled in the game: the emitter's stays
                m.f = p.all("BaseColor").to_vec();
                if m.f.len() < 3 || m.f.get(3) == Some(&0.0) {
                    return;
                }
            }
            Does::Place | Does::WorldPlace => m.c = vec![cur("StartLocation")],
            Does::Sphere | Does::Cylinder => {
                m.c = vec![
                    cur("StartRadius"),
                    cur("StartLocation"),
                    cur("VelocityScale"),
                    cur("StartHeight"),
                ];
                for k in [
                    "Positive_X",
                    "Negative_X",
                    "Positive_Y",
                    "Negative_Y",
                    "Positive_Z",
                    "Negative_Z",
                ] {
                    m.f.push(num(k, 1.0));
                }
                m.f.push(num("SurfaceOnly", 0.0));
                m.f.push(num("Velocity", 0.0));
                m.f.push(num("RadialVelocity", 1.0));
                let axis = p.txt("HeightAxis");
                m.f.push(if axis.ends_with("_X") {
                    0.0
                } else if axis.ends_with("_Y") {
                    1.0
                } else {
                    2.0
                });
            }
            Does::FxBone => {
                for k in 0..(num("SourceLocations.n", 0.0) as i32).min(128) {
                    let b = format!("SourceLocations[{k}].");
                    m.t.push(p.txt(&(b.clone() + "BoneSocketName")).to_owned());
                    let o = p.vet(&(b + "Offset")) + p.vet("UniversalOffset");
                    m.f.extend([o.x, o.y, o.z]);
                }
                let random = p.txt("SelectionMethod").ends_with("Random");
                m.f.push(if random { 1.0 } else { 0.0 });
                m.f.push(num("bUpdatePositionEachFrame", 0.0));
            }
            Does::Speed => {
                m.c = vec![cur("StartVelocity"), cur("StartVelocityRadial")];
                m.f = vec![num("bInWorldSpace", 0.0)];
            }
            Does::VelocityOverLife => {
                m.c = vec![cur("VelOverLife")];
                m.f = vec![num("Absolute", 0.0), num("bInWorldSpace", 0.0)];
            }
            Does::OfEmitter => {
                m.t = vec![p.txt("EmitterName").to_owned()];
                let scaled = |yes: &str, k: &str| if p.yes(yes) { num(k, 1.0) } else { 0.0 };
                m.f = vec![
                    if p.txt("SelectionMethod").ends_with("Sequential") {
                        1.0
                    } else {
                        0.0
                    },
                    scaled("InheritSourceVelocity", "InheritSourceVelocityScale"),
                    scaled("bInheritSourceRotation", "InheritSourceRotationScale"),
                ];
            }
            Does::InheritVelocity => m.c = vec![cur("Scale")],
            Does::SubFilm => {
                m.c = vec![cur("FrameRate")];
                m.f = vec![num("StartingFrame", 1.0)];
            }
            Does::DirectPlace => m.c = vec![cur("Location"), cur("LocationOffset")],
            Does::FollowsSource => m.c = vec![cur("SourceMovementScale")],
            Does::AccelerationOverLife => {
                m.c = vec![cur("AccelOverLife")];
                m.f = vec![num("bAlwaysInWorldSpace", 0.0)];
            }
            Does::Attractor => {
                m.c = vec![cur("Position"), cur("Range"), cur("Strength")];
                m.f = vec![
                    num("StrengthByDistance", 0.0),
                    num("bAffectBaseVelocity", 0.0),
                    num("bUseWorldSpacePosition", 0.0),
                ];
            }
            Does::SpinOverLife => {
                m.c = vec![cur("RotationOverLife")];
                m.f = vec![num("Scale", 1.0)];
            }
            Does::ModelSpinRateSum => {
                m.c = vec![cur("RotRate")];
                m.f = vec![num("bScaleRotRate", 0.0)];
            }
            Does::Cone => {
                m.c = vec![cur("Angle"), cur("Velocity")];
                let v = if p.0.contains_key("Direction") {
                    p.vet("Direction")
                } else {
                    up(1.0)
                };
                m.f = vec![v.x, v.y, v.z];
            }
            Does::Acceleration => {
                m.c = vec![cur("Acceleration")];
                m.f = vec![num("bAlwaysInWorldSpace", 0.0)];
            }
            Does::ConstantAcceleration => {
                let a = p.vet("Acceleration");
                m.f = vec![a.x, a.y, a.z, num("bAlwaysInWorldSpace", 0.0)];
            }
            Does::Drag => m.c = vec![cur("DragCoefficientRaw")],
            Does::Spin => m.c = vec![cur("StartRotation")],
            Does::SpinRate | Does::ModelSpinRate => m.c = vec![cur("StartRotationRate")],
            Does::SpinRateOverLife | Does::ModelSpinRateOverLife => {
                m.c = vec![cur("LifeMultiplier")];
            }
            Does::ModelSpin => {
                m.c = vec![cur("StartRotation")];
                m.f = vec![num("bInheritParent", 0.0)];
            }
            Does::SubImage => m.c = vec![cur("SubImageIndex")],
            Does::Parameters => {
                for k in 0..4 {
                    let b = format!("DynamicParams[{k}].");
                    m.c.push(cur(&(b.clone() + "ParamValue")));
                    m.f.push(num(&(b.clone() + "bUseEmitterTime"), 0.0));
                    m.f.push(num(&(b.clone() + "bSpawnTimeOnly"), 0.0));
                    let b = b + "ParamValue@";
                    for (name, x) in &p.0 {
                        if let Some(state) = name.strip_prefix(&b)
                            && !x.0.is_empty()
                        {
                            m.driven.push(Driven {
                                which: k,
                                state: state.to_owned(),
                                values: x.0.clone(),
                            });
                        }
                    }
                }
            }
            Does::Offset => {
                m.c = vec![cur("CameraOffset")];
                let how = ends(p.txt("UpdateMethod"), &[("Additive", 1), ("Scalar", 2)]);
                m.f = vec![num("bSpawnTimeOnly", 0.0), how as f32];
            }
            Does::Pivot => {
                if let [x, y, ..] = *p.all("PivotOffset") {
                    e.pivot = [x, y];
                }
                return;
            }
            Does::Axis => {
                let k = among(p.txt("LockAxisFlags"), &AXES);
                if k > 0 {
                    e.axis = k;
                }
                return;
            }
            Does::Orbit => {
                m.c = vec![
                    cur("OffsetAmount"),
                    cur("RotationAmount"),
                    cur("RotationRateAmount"),
                ];
            }
        }
        e.mods.push(m);
    }
}

fn bad() -> String {
    "bad weapon effect".into()
}

impl FxModel {
    /// Without a kit the corners are checked and then left out: enough to simulate.
    fn read(l: &mut FileReader, kit: Option<&Kit>) -> Result<Self> {
        let (nv, ni, ns) = (l.int()?, l.int()?, l.int()?);
        if nv < 0
            || ni < 0
            || ns < 0
            || nv as u64 * MESH_CORNER as u64 + ni as u64 * 4 + ns as u64 * 12 > l.left() as u64
        {
            return Err(bad());
        }
        let mut m = Self::default();
        let corners = l.bytes(nv as usize * MESH_CORNER)?;
        let far = vec3(1e9, 1e9, 1e9);
        let (mut smallest, mut largest) = (far, far * -1.0);
        for c in corners.as_chunks::<MESH_CORNER>().0 {
            let q: Vec3 = bytemuck::pod_read_unaligned(&c[..12]);
            smallest = vec3(
                smallest.x.min(q.x),
                smallest.y.min(q.y),
                smallest.z.min(q.z),
            );
            largest = vec3(largest.x.max(q.x), largest.y.max(q.y), largest.z.max(q.z));
        }
        if nv > 0 {
            m.middle = (smallest + largest) * 0.5;
            m.half = (largest - smallest) * 0.5;
        }
        let triangles: Vec<u32> = l.many(ni as usize)?;
        if triangles.iter().any(|i| *i >= nv as u32) {
            return Err(bad());
        }
        m.parts = l.many(ns as usize)?;
        if m.parts.iter().any(|p| {
            p.mat < 0 || p.start < 0 || p.total < 0 || p.start.saturating_add(p.total) > ni
        }) {
            return Err(bad());
        }
        if let Some(kit) = kit.filter(|_| nv > 0 && ni > 0) {
            let of = |name, data, usage| gpu::buffer(kit.device(), name, data, usage);
            m.buffers = Some((
                of("effect", corners, BufferUsages::VERTEX),
                of(
                    "effect: triangles",
                    bytemuck::cast_slice(&triangles),
                    BufferUsages::INDEX,
                ),
            ));
        }
        Ok(m)
    }
}

impl EffectFile {
    pub fn read(l: &mut FileReader, kit: Option<&Kit>, materials: usize) -> Result<Self> {
        let mut f = Self::default();
        for _ in 0..l.count(48)? {
            f.points.push(FxPoint {
                name: l.text()?,
                bone: l.text()?,
                local: read_bone(l)?,
            });
        }
        for _ in 0..l.count(12)? {
            f.models.push(FxModel::read(l, kit)?);
        }
        for _ in 0..l.count(8)? {
            let mut s = FxSystem {
                name: l.text()?,
                emitters: Vec::new(),
            };
            for _ in 0..l.count(12)? {
                let mut e = FxEmitter {
                    model: l.int()?,
                    ..Default::default()
                };
                if e.model < -1 || e.model >= f.models.len() as i32 {
                    return Err(bad());
                }
                for p in l.list::<i32>()? {
                    let p = usize::try_from(p).map_err(|_| bad())?;
                    if p >= materials {
                        return Err(bad());
                    }
                    e.parts.push(p);
                }
                if e.model < 0 && e.parts.len() != 1
                    || e.model >= 0 && e.parts.len() < f.models[e.model as usize].parts.len()
                {
                    return Err(bad());
                }
                for _ in 0..l.count(8)? {
                    let kind = l.text()?;
                    e.take(&kind, &Props::read(l)?, &s.name);
                }
                s.emitters.push(e);
            }
            f.systems.push(s);
        }
        for _ in 0..l.count(84)? {
            let action = l.text()?;
            let system = l.int()?;
            if system < 0 || system as usize >= f.systems.len() {
                return Err(bad());
            }
            let point = l.text()?;
            let (t, r, s): (Vec3, [f32; 4], Vec3) = (l.one()?, l.one()?, l.one()?);
            let (zoom, min_error, max_error) = (l.int()?, l.float()?, l.float()?);
            let (error_type, vanishes) = (l.int()?, l.int()?);
            f.places.push(FxPlace {
                action,
                point,
                system: system as usize,
                local: Bone {
                    r: quat(r[0], r[1], r[2], r[3]),
                    t,
                    s,
                },
                zoom,
                min_error,
                max_error,
                error_type,
                vanishes,
                unmirrored: vanishes & 32768 != 0,
                in_camera: l.flag()?,
                order: l.int()?,
                group: l.int()?,
                lag: l.float()?,
            });
        }
        Ok(f)
    }
}
