//! Reading of the .weapon files: of the common weapon and of its skins. It happens in a thread of its own.
use crate::assets::chunks::join_chunks;
use crate::assets::materials::{Texture, read_materials};
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::audio::event::{SoundEvent, read_events};
use crate::bots::pose::Additive;
use crate::files::read_whole;
use crate::math::{Vec3, dot, vec3};
use crate::render::gpu;
use crate::render::living::{Living, MARK};
use crate::render::model::{Coat, Model, Painting, read_bone};
use crate::render::paint::{read_paints, smooth_gradients};
use crate::skeleton::{Bone, Matrix, Quat, times};
use crate::weapons::effects::{EffectFile, FxPoint};
use crate::weapons::glows::WeaponEffects;
use crate::weapons::stats::{Table, WeaponStats};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use wgpu::{RenderPipeline, TextureView};

/// What an animation asks for at one moment, or a point of a curve it carries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Banner {
    pub t: f32,
    /// 1 and 2 eject a casing and the magazine, 3 to 5 show and hide pieces; from 10 on they are curves.
    pub kind: i32,
    pub valid: i32,
    pub end: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Anim {
    /// Names of its parts, and where each one begins.
    pub parts: BTreeMap<String, f32>,
    pub banners: Vec<Banner>,
    pub sounds: Vec<(f32, Arc<SoundEvent>)>,
    pub additive: Additive,
    pub dur: f32,
    /// Where time returns at the end; below 0: nowhere.
    pub repeats: f32,
    /// Blend of the montage in and out, in seconds.
    pub enters: f32,
    pub exits: f32,
    /// It starts to leave this long before the end, when that is earlier than its blend needs.
    pub leaves: f32,
    pub frames: Vec<Vec<Bone>>,
    /// Knife: the free hand, out of view, is somewhere else in the next pose; there is nothing between the two to show. 0: nowhere.
    pub jump: usize,
    /// The bones that do.
    pub jumps: Vec<bool>,
}

impl Anim {
    /// How much of it is left at this time as it leaves, 1 to 0. `least`: the shortest blend accepted.
    pub fn left(&self, t: f32, least: f32) -> f32 {
        let out = self.exits.max(least);
        if self.repeats >= 0.0 {
            1.0
        } else {
            crate::math::clamp(
                (self.dur - t - (self.leaves - out).max(0.0)) / out,
                0.0,
                1.0,
            )
        }
    }

    pub fn whole(&self) -> bool {
        self.additive == Additive::No
    }

    /// Time inside of an animation that repeats its end.
    pub fn in_loop(&self, t: f32) -> f32 {
        if self.repeats < 0.0 || t < self.dur {
            t
        } else {
            self.repeats + (t - self.repeats) % (self.dur - self.repeats).max(1e-3)
        }
    }
}

pub type Anims = BTreeMap<String, Arc<Anim>>;

/// A few poses without anything else.
#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub dur: f32,
    pub frames: Vec<Vec<Bone>>,
}

/// One line of the reticle of a scope.
pub struct Trace {
    pub mat: usize,
    /// For a screen of 1080 lines.
    pub size: [f32; 2],
    pub look: Option<RenderPipeline>,
}

/// A sight or scope, or the silencer.
pub struct Piece {
    pub silencer: bool,
    pub bone: String,
    pub scale: f32,
    pub model: Model,
    /// Open, close and idle.
    pub clips: [Clip; 3],
    /// What is around the lens: only on scopes.
    pub scope: Option<Model>,
    pub traces: Vec<Trace>,
}

/// Piece that trails the movement (KawaiiPhysics).
#[derive(Clone, Debug, Default)]
pub struct Loose {
    pub bone: String,
    pub loses: f32,
    pub recovery: f32,
    pub world_pos: f32,
    pub world_spin: f32,
    pub limit: f32,
    pub weight: f32,
}

/// Piece that spins by itself, in degrees per second.
#[derive(Clone, Debug, Default)]
pub struct Spin {
    pub bone: String,
    pub still: f32,
    pub start: f32,
    pub shooting: f32,
    pub rises: f32,
    pub loose: f32,
    pub descends: f32,
    /// -1: spins at the "shooting" speed as long as the hits keep it hot (the drill whose ice broke), around the model's X.
    pub recovery: f32,
}

/// Sight that moves during an action.
#[derive(Clone, Debug, Default)]
pub struct LiveSight {
    pub action: String,
    pub clip: Clip,
}

/// Piece the skin attaches to the weapon, such as the RGX counter.
pub struct Extra {
    pub point: String,
    /// One of several for the same place; `options` 0: it always shows.
    pub option: i32,
    pub options: i32,
    pub local: Bone,
    pub model: Model,
    pub action: String,
    pub clip: Clip,
}

/// Another weapon of a melee skin, on another place of the arms.
pub struct Other {
    pub slot: String,
    pub point: String,
    pub local: Bone,
    /// Copies the bones of the main weapon.
    pub follows: bool,
    pub model: Model,
    pub points: Vec<FxPoint>,
    pub extras: Vec<Extra>,
    pub anims: Anims,
}

/// What the weapon ejects: casing or magazine.
pub struct Ejects {
    pub point: String,
    pub min: f32,
    pub max: f32,
    pub dir: Vec3,
    pub cone_h: f32,
    pub cone_v: f32,
    pub inherits: bool,
    pub life: f32,
    pub spin: f32,
    pub model: Option<Model>,
}

#[derive(Default)]
pub struct Ammo {
    /// The second magazine. 1: always visible, 2: only while reloading.
    pub second: i32,
    pub second_model: Option<Model>,
    pub bullet: Option<Model>,
    pub shows: bool,
    pub hides_on_shot: bool,
    pub count: i32,
    pub point: String,
    pub released: [Option<Ejects>; 2],
    pub on_shot: [bool; 3],
}

#[derive(Clone, Debug)]
pub struct ActionSound {
    pub action: String,
    pub sound: Arc<SoundEvent>,
    pub lag: f32,
    /// Cut in the middle, it still plays to its end.
    pub tail: bool,
}

/// Sounds of a skin state (ORA).
#[derive(Clone, Debug, Default)]
pub struct Line {
    pub shot: Option<Arc<SoundEvent>>,
    pub actions: Vec<ActionSound>,
    pub kills: Vec<Arc<SoundEvent>>,
}

/// When an action changes a knife with two forms to the other one.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub action: String,
    pub at: f32,
}

/// Everything of one file.
#[derive(Default)]
pub struct Package {
    /// Arms (only of the common weapon), weapon and magazine.
    pub models: [Option<Model>; 3],
    pub coat: Arc<Coat>,
    /// The materials that are glass: nothing of them is drawn while the eye is at the scope.
    pub glass: Vec<bool>,
    /// Texture that shows the agent of who died (Phaseguard).
    pub portrait: Option<usize>,
    pub reflection: Option<TextureView>,
    pub pieces: Vec<Piece>,
    pub ammo: Ammo,
    /// Of each bone of the weapon, how much of it comes from the skin's attachments.
    pub attachment: Vec<f32>,
    fx: Mutex<WeaponEffects>,
    /// What these effects are made of, which never changes.
    pub effects: Arc<EffectFile>,
    /// Of the arms, the weapon and what the skin attached to it.
    pub anims: [Anims; 3],
    pub shot: [Option<Arc<SoundEvent>>; 3],
    pub kills: Vec<Arc<SoundEvent>>,
    pub of_effect: Vec<ActionSound>,
    pub voice_lines: Vec<Line>,
    pub voice: Vec<ActionSound>,
    pub joined: Option<Model>,
    pub spins: Vec<Spin>,
    pub loose: Vec<Loose>,
    pub extras: Vec<Extra>,
    pub live_sights: Vec<LiveSight>,
    pub others: Vec<Other>,
    /// Knife swings before the sequence starts over.
    pub combo: usize,
    pub turns: Vec<Turn>,
    /// The other form brings another model.
    pub reshapes: bool,
    /// Knives: how long the effect of each action lasts if nothing interrupts it.
    pub lives: BTreeMap<String, f32>,
    pub num: Arc<WeaponStats>,
}

fn check(good: bool, problem: &str) -> Result<()> {
    if good { Ok(()) } else { Err(problem.into()) }
}

fn poses(l: &mut FileReader, n: usize, bones: usize) -> Result<Vec<Vec<Bone>>> {
    (0..n)
        .map(|_| (0..bones).map(|_| read_bone(l)).collect())
        .collect()
}

fn piece(l: &mut FileReader, painting: &Painting, materials: usize) -> Result<Piece> {
    let silencer = l.int()? == 1;
    let bone = l.text()?;
    let scale = l.float()?;
    let model = Model::read(l, &painting.kit, materials)?;
    let mut clips: [Clip; 3] = Default::default();
    for c in &mut clips {
        let n = l.count(4)?;
        c.dur = l.float()?;
        c.frames = poses(l, n, model.names.len())?;
    }
    let scope = if l.flag()? {
        Some(Model::read(l, &painting.kit, materials)?)
    } else {
        None
    };
    let mut traces = Vec::new();
    for _ in 0..l.count(12)? {
        let (mat, w, h) = (l.int()?, l.float()?, l.float()?);
        let mat = usize::try_from(mat).ok().filter(|m| *m < materials);
        traces.push(Trace {
            mat: mat.ok_or("bad reticle")?,
            size: [w, h],
            look: None,
        });
    }
    Ok(Piece {
        silencer,
        bone,
        scale,
        model,
        clips,
        scope,
        traces,
    })
}

fn ammo(l: &mut FileReader, painting: &Painting, materials: usize) -> Result<Ammo> {
    let model = |l: &mut FileReader| -> Result<Option<Model>> {
        if l.flag()? {
            Model::read(l, &painting.kit, materials).map(Some)
        } else {
            Ok(None)
        }
    };
    let mut u = Ammo {
        second: l.int()?,
        second_model: model(l)?,
        point: l.text()?,
        count: l.int()?.clamp(0, 32),
        shows: l.flag()?,
        hides_on_shot: l.flag()?,
        bullet: model(l)?,
        ..Default::default()
    };
    for e in &mut u.released {
        if !l.flag()? {
            continue;
        }
        let point = l.text()?;
        let v: [f32; 10] = l.one()?;
        *e = Some(Ejects {
            point,
            min: v[0],
            max: v[1],
            dir: vec3(v[2], v[3], v[4]),
            cone_h: v[5],
            cone_v: v[6],
            inherits: v[7] > 0.0,
            life: v[8],
            spin: v[9],
            model: model(l)?,
        });
    }
    for n in &mut u.on_shot {
        *n = l.flag()?;
    }
    Ok(u)
}

fn additive(n: i32) -> Additive {
    match n {
        0 => Additive::No,
        2 => Additive::InBone,
        _ => Additive::InModel,
    }
}

/// An animation and its sounds, which the file only brings later.
struct Read {
    name: String,
    of: usize,
    anim: Anim,
    sounds: Vec<(f32, i32)>,
}

fn anim(l: &mut FileReader, bones: impl Fn(usize) -> Option<usize>) -> Result<Read> {
    let name = l.text()?;
    let of = usize::try_from(l.int()?).ok().filter(|m| *m < 3);
    let of = of.ok_or("bad animation")?;
    let mut a = Anim {
        enters: l.float()?,
        exits: l.float()?,
        ..Default::default()
    };
    for _ in 0..l.count(8)? {
        let s = l.text()?;
        a.parts.insert(s, l.float()?);
    }
    for _ in 0..l.count(16)? {
        let v = Banner {
            t: l.float()?,
            kind: l.int()?,
            valid: l.int()?,
            end: l.flag()?,
        };
        if v.kind == 13 {
            a.leaves = v.valid as f32 / 1000.0;
        } else {
            a.banners.push(v);
        }
    }
    let mut sounds = Vec::new();
    for _ in 0..l.count(8)? {
        sounds.push((l.float()?, l.int()?));
    }
    a.repeats = l.float()?;
    a.additive = additive(l.int()?);
    a.dur = l.float()?;
    let n = l.count(40)?;
    check(n > 0, "empty animation")?;
    a.frames = poses(l, n, bones(of).ok_or("bad animation")?)?;
    Ok(Read {
        name,
        of,
        anim: a,
        sounds,
    })
}

fn extra(
    l: &mut FileReader,
    painting: &Painting,
    materials: usize,
) -> Result<(String, Bone, Option<Model>)> {
    let (point, local) = (l.text()?, read_bone(l)?);
    let model = if l.flag()? {
        Some(Model::read(l, &painting.kit, materials)?)
    } else {
        None
    };
    Ok((point, local, model))
}

fn other(l: &mut FileReader, painting: &Painting, materials: usize) -> Result<Other> {
    let slot = l.text()?;
    let point = l.text()?;
    let local = read_bone(l)?;
    let follows = l.flag()?;
    let model = Model::read(l, &painting.kit, materials)?;
    let mut points = Vec::new();
    for _ in 0..l.count(48)? {
        points.push(FxPoint {
            name: l.text()?,
            bone: l.text()?,
            local: read_bone(l)?,
        });
    }
    let mut extras = Vec::new();
    for _ in 0..l.count(48)? {
        let (point, local, model) = extra(l, painting, materials)?;
        if let Some(model) = model {
            extras.push(Extra {
                point,
                option: 0,
                options: 0,
                local,
                model,
                action: String::new(),
                clip: Clip::default(),
            });
        }
    }
    let mut anims = Anims::new();
    for _ in 0..l.count(28)? {
        let name = l.text()?;
        let mut a = Anim {
            enters: l.float()?,
            exits: l.float()?,
            repeats: l.float()?,
            dur: l.float()?,
            additive: additive(l.int()?),
            ..Default::default()
        };
        let n = l.count(40)?;
        check(n > 0, "empty animation")?;
        a.frames = poses(l, n, model.names.len())?;
        anims.insert(name, Arc::new(a));
    }
    Ok(Other {
        slot,
        point,
        local,
        follows,
        model,
        points,
        extras,
        anims,
    })
}

/// "option>2/5>Point": which one of how many, and where.
fn option_of(point: &str) -> Option<(i32, i32, &str)> {
    let rest = point.strip_prefix(names::OPTION_PREFIX)?;
    let (numbers, point) = rest.rsplit_once('>')?;
    let (a, b) = numbers.split_once('/')?;
    let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (b >= 1).then_some((a, b, point))
}

/// The reflection of a common weapon: levels filtered by the extractor, six faces each.
fn reflection(l: &mut FileReader, painting: &Painting) -> Result<Option<TextureView>> {
    let bad = "bad weapon reflection";
    let n = l.count(4)?;
    if n == 0 {
        return Ok(None);
    }
    check(n == 8, bad)?;
    let mut t = Texture {
        format: 110,
        srgb: false,
        w: 128,
        h: 128,
        mips: Vec::new(),
    };
    for k in 0..n {
        let (q, side) = (l.count(2)?, 128usize >> k);
        check(q == side * side * 24, bad)?;
        t.mips.push(l.bytes(q * 2)?.to_vec());
    }
    Ok(gpu::picture(
        painting.kit.device(),
        painting.kit.queue(),
        &t,
    ))
}

impl Package {
    /// `base`: the common weapon, when this is the file of a skin.
    pub fn read(painting: &Painting, file: &Path, base: Option<&Package>) -> Result<Arc<Self>> {
        if let Some(made) = crate::make::made(file) {
            return Self::from_bytes(painting, &made?, base).map(Arc::new);
        }
        let whole = read_whole(file).map_err(|_| "could not open the weapon file")?;
        let whole = join_chunks(whole, file)?;
        Self::from_bytes(painting, &whole, base).map(Arc::new)
    }

    pub fn from_bytes(painting: &Painting, b: &[u8], base: Option<&Package>) -> Result<Self> {
        let mut l = FileReader::new(b);
        let l = &mut l;
        let mark: &[u8] = if base.is_some() { b"TRAt" } else { b"TRAm" };
        check(l.bytes(4)? == mark, "weapon file from another version")?;
        let (mut textures, mut mat) = read_materials(l)?;
        let materials = mat.len();
        let paints = read_paints(l, materials, textures.len())?;
        let mut p = Package {
            combo: 3,
            ..Default::default()
        };
        if base.is_some() {
            let k = l.int()?;
            check(k < textures.len() as i32, "bad portrait")?;
            p.portrait = usize::try_from(k).ok();
        } else {
            p.reflection = reflection(l, painting)?;
        }
        let problem = if base.is_some() {
            "not a skin file"
        } else {
            "weapon without arms"
        };
        check(l.flag()? != base.is_some(), problem)?;
        let model = |l: &mut FileReader| Model::read(l, &painting.kit, materials).map(Some);
        if base.is_none() {
            p.models[0] = model(l)?;
        }
        p.models[1] = model(l)?;
        if l.flag()? {
            p.models[2] = model(l)?;
        }
        for _ in 0..l.count(12)? {
            p.pieces.push(piece(l, painting, materials)?);
        }
        p.ammo = ammo(l, painting, materials)?;
        p.attachment = l.list()?;
        let of_weapon = p.models[1].as_ref().map(|m| m.names.len());
        check(
            p.attachment.is_empty() || Some(p.attachment.len()) == of_weapon,
            "bad skin layers",
        )?;
        let mut fx = WeaponEffects::read(l, Some(&painting.kit), materials, base.is_some())?;

        let of_arms = base.unwrap_or(&p).models[0].as_ref().map(|m| m.names.len());
        let mut read = Vec::new();
        for _ in 0..l.count(20)? {
            read.push(anim(l, |m| if m > 0 { of_weapon } else { of_arms })?);
        }
        let after = p.sounds(l, base.is_some())?;
        let events: Vec<_> = read_events(l)?.into_iter().map(Arc::new).collect();
        after.give(&mut p, &events)?;
        let mut anims: [BTreeMap<String, Anim>; 3] = Default::default();
        for mut r in read {
            for (t, s) in r.sounds {
                let e = usize::try_from(s).ok().and_then(|s| events.get(s));
                r.anim.sounds.push((t, e.ok_or("missing sound")?.clone()));
            }
            anims[r.of].insert(r.name, r.anim);
        }
        match base {
            None => {
                let mut t = Table::new();
                for _ in 0..l.count(8)? {
                    let name = l.text()?;
                    t.insert(name, l.list()?);
                }
                p.num = Arc::new(WeaponStats::assemble(&t)?);
            }
            Some(base) => p.of_skin(l, painting, materials, base.num.knife.exists, &mut fx)?,
        }
        let mut living = None;
        if l.left() > 0 && (base.is_some() || l.next_is(MARK)) {
            living = Some(Living::read(l, materials)?);
            painting.living();
        }
        {
            let arms = base.unwrap_or(&p).models[0].as_ref();
            let weapon = p.models[1].as_ref();
            let has = |m: Option<&Model>, n| m.is_some_and(|m| m.bone(n).is_some());
            let good = has(weapon, "Root")
                && (base.is_some()
                    || anims[0].contains_key(names::IDLE)
                        && has(arms, "Camera")
                        && has(arms, "R_WeaponPoint"));
            check(good, "missing bones or idle pose")?;
        }
        let knife = base.unwrap_or(&p).num.knife.exists;
        if base.is_some() && knife {
            p.rest_after_equip(&mut anims[1]);
        }
        if let Some(arms) = &base.unwrap_or(&p).models[0] {
            attach(arms, &mut anims[0], knife);
            if knife {
                find_jumps(arms, &mut anims[0]);
            }
        }
        p.anims = anims.map(|all| all.into_iter().map(|(n, a)| (n, Arc::new(a))).collect());

        // Scope glass: dark from outside; transparent while aiming.
        for (m, paint) in mat.iter_mut().zip(&paints) {
            let glass = m.name.contains("Glass");
            if glass {
                (m.color, m.normal, m.mra, m.color2) = (-1, -1, -1, -1);
                m.options &= !(32 | 64);
                m.tint = [0.015, 0.022, 0.035];
            }
            p.glass.push(glass);
            if m.mode == 0 && paint.is_some() {
                // 3: only exists with the game's program, our version cannot draw it
                m.mode = 3;
            }
        }
        smooth_gradients(&mut textures, &paints);
        let mut coat = Coat::new(painting, mat, &textures, &paints);
        coat.living = living;
        for t in p.pieces.iter_mut().flat_map(|p| &mut p.traces) {
            if let (Some(paint), Some(Some(cpu))) = (coat.paint(t.mat), paints.get(t.mat)) {
                t.look = paint.on_screen(&painting.kit, &cpu.ps.code);
            }
        }
        p.coat = Arc::new(coat);
        p.effects = fx.file.clone();
        p.fx = Mutex::new(fx);
        Ok(p)
    }

    pub fn fx(&self) -> MutexGuard<'_, WeaponEffects> {
        self.fx.lock().unwrap()
    }

    /// Which sounds belong to what.
    fn sounds(&self, l: &mut FileReader, skin: bool) -> Result<Sounds> {
        let mut s = Sounds {
            shot: l.one()?,
            kills: l.list()?,
            ..Default::default()
        };
        for _ in 0..l.count(8)? {
            s.of_effect.push(SoundPlace {
                action: l.text()?,
                sound: l.int()?,
                lag: l.float()?,
                tail: if skin { l.flag()? } else { true },
            });
        }
        let simple = |l: &mut FileReader| -> Result<SoundPlace> {
            Ok(SoundPlace {
                action: l.text()?,
                sound: l.int()?,
                lag: 0.0,
                tail: true,
            })
        };
        for _ in 0..l.count(12)? {
            let shot = l.int()?;
            let mut actions = Vec::new();
            for _ in 0..l.count(8)? {
                actions.push(simple(l)?);
            }
            s.lines.push((shot, actions, l.list()?));
        }
        for _ in 0..l.count(8)? {
            s.voice.push(simple(l)?);
        }
        Ok(s)
    }

    fn of_skin(
        &mut self,
        l: &mut FileReader,
        painting: &Painting,
        materials: usize,
        knife: bool,
        fx: &mut WeaponEffects,
    ) -> Result<()> {
        if l.flag()? {
            self.joined = Some(Model::read(l, &painting.kit, materials)?);
        }
        for _ in 0..l.count(32)? {
            self.spins.push(Spin {
                bone: l.text()?,
                still: l.float()?,
                start: l.float()?,
                shooting: l.float()?,
                rises: l.float()?,
                loose: l.float()?,
                descends: l.float()?,
                recovery: l.float()?,
            });
        }
        for _ in 0..l.count(28)? {
            self.loose.push(Loose {
                bone: l.text()?,
                loses: l.float()?,
                recovery: l.float()?,
                world_pos: l.float()?,
                world_spin: l.float()?,
                limit: l.float()?,
                weight: l.float()?,
            });
        }
        for _ in 0..l.count(48)? {
            let (mut point, local, model) = extra(l, painting, materials)?;
            let Some(model) = model else {
                if let Some(action) = point.strip_prefix(names::SIGHT_PREFIX) {
                    let dur = l.float()?;
                    let (n, bones) = (l.count(40)?, l.count(40)?);
                    self.live_sights.push(LiveSight {
                        action: action.into(),
                        clip: Clip {
                            dur,
                            frames: poses(l, n, bones)?,
                        },
                    });
                }
                continue;
            };
            let (mut option, mut options) = (0, 0);
            if point.starts_with(names::OPTION_PREFIX) {
                let (a, b, rest) = option_of(&point).ok_or("piece with a wrong option")?;
                (option, options) = (a, b);
                point = rest.to_string();
            }
            let (mut action, mut clip) = (String::new(), Clip::default());
            if let Some(a) = point.strip_prefix(names::CHARACTER_PREFIX) {
                action = a.into();
                point = "Root".into();
                clip.dur = l.float()?;
                let n = l.count(40)?;
                check(n > 0, "character without animation")?;
                clip.frames = poses(l, n, model.names.len())?;
            }
            self.extras.push(Extra {
                point,
                option,
                options,
                local,
                model,
                action,
                clip,
            });
        }
        if !knife {
            return Ok(());
        }
        self.combo = l.int()?.clamp(1, 5) as usize;
        for _ in 0..l.count(60)? {
            self.others.push(other(l, painting, materials)?);
        }
        if l.left() == 0 {
            return Ok(());
        }
        for _ in 0..l.count(8)? {
            self.turns.push(Turn {
                action: l.text()?,
                at: l.float()?,
            });
        }
        self.reshapes = l.flag()?;
        for _ in 0..l.count(8)? {
            let a = l.text()?;
            let life = l.float()?;
            self.lives.insert(a, if life > 0.0 { life } else { 1e9 });
        }
        fx.lives = !self.lives.is_empty();
        Ok(())
    }

    /// Knives whose animation program receives its idle only while playing (the whip of Gunslinger 2) have none in the file and went back
    /// to the model's straight pose, loose from the hand. The equip ends where the idle begins, so its last frame stays.
    fn rest_after_equip(&mut self, anims: &mut BTreeMap<String, Anim>) {
        let rests = |equip: &Anim| Anim {
            dur: 1.0,
            repeats: -1.0,
            frames: equip.frames.last().cloned().into_iter().collect(),
            ..Default::default()
        };
        if !anims.contains_key(names::IDLE)
            && let Some(e) = anims.get(names::EQUIP).filter(|e| e.whole())
        {
            let r = rests(e);
            anims.insert(names::IDLE.into(), r);
        }
        for o in &mut self.others {
            if !o.anims.contains_key(names::IDLE)
                && let Some(e) = o.anims.get(names::EQUIP).filter(|e| e.whole())
            {
                let r = rests(e);
                o.anims.insert(names::IDLE.into(), Arc::new(r));
            }
        }
    }
}

struct SoundPlace {
    action: String,
    sound: i32,
    lag: f32,
    tail: bool,
}

#[derive(Default)]
struct Sounds {
    shot: [i32; 3],
    kills: Vec<i32>,
    of_effect: Vec<SoundPlace>,
    lines: Vec<(i32, Vec<SoundPlace>, Vec<i32>)>,
    voice: Vec<SoundPlace>,
}

impl Sounds {
    fn give(self, p: &mut Package, events: &[Arc<SoundEvent>]) -> Result<()> {
        let one = |k: i32, problem: &str| -> Result<Arc<SoundEvent>> {
            let e = usize::try_from(k).ok().and_then(|k| events.get(k));
            e.cloned().ok_or_else(|| problem.into())
        };
        let some = |k: i32, problem: &str| -> Result<Option<Arc<SoundEvent>>> {
            if k == -1 {
                Ok(None)
            } else {
                one(k, problem).map(Some)
            }
        };
        let all = |l: Vec<SoundPlace>, problem: &str| -> Result<Vec<ActionSound>> {
            l.into_iter()
                .map(|s| {
                    Ok(ActionSound {
                        sound: one(s.sound, problem)?,
                        action: s.action,
                        lag: s.lag,
                        tail: s.tail,
                    })
                })
                .collect()
        };
        let many = |l: Vec<i32>, problem: &str| -> Result<Vec<_>> {
            l.into_iter().map(|k| one(k, problem)).collect()
        };
        p.voice = all(self.voice, "missing voice line")?;
        p.kills = many(self.kills, "missing kill sound")?;
        p.of_effect = all(self.of_effect, "missing effect sound")?;
        for (shot, actions, kills) in self.lines {
            let problem = "missing state sound";
            p.voice_lines.push(Line {
                shot: some(shot, problem)?,
                actions: all(actions, problem)?,
                kills: many(kills, problem)?,
            });
        }
        for (to, k) in p.shot.iter_mut().zip(self.shot) {
            *to = some(k, "missing shot sound")?;
        }
        Ok(())
    }
}

/// Where the weapon attaches: the hand bone (R_WeaponPoint) turns with the hand, and between two recorded frames its math leaves the curve
/// and the weapon shakes (the Operator hand turns 60 degrees in 0.02 s when releasing the bolt). The weapon's own bone (WeaponGameOverride)
/// is smooth. R_WeaponMaster, its unused child, stores the hand socket measured in it, frame by frame.
///
/// Some animations were resampled to a broken rate (the equip and the reload of the Operator, 49.7 per second), and a hand that turns fast
/// is out of place in the frames themselves: the socket shook half a centimeter over a weapon it never leaves in the others. In these the
/// socket only takes places that hold.
fn attach(arms: &Model, anims: &mut BTreeMap<String, Anim>, knife: bool) {
    let (Some(hand), Some(owner), Some(vacant)) = (
        arms.bone("R_WeaponPoint"),
        arms.bone("WeaponGameOverride"),
        arms.bone("R_WeaponMaster"),
    ) else {
        return;
    };
    if arms.parents[vacant] != owner as i32 {
        return;
    }
    let climb = |p: &[Bone], i: usize| -> (Quat, Matrix) {
        let mut r = (p[i].r, p[i].matrix());
        let mut a = arms.parents[i];
        while let Ok(k) = usize::try_from(a) {
            r = (p[k].r * r.0, times(&r.1, &p[k].matrix()));
            a = arms.parents[k];
        }
        r
    };
    for a in anims.values_mut().filter(|a| a.whole()) {
        for p in &mut a.frames {
            if p.len() != arms.parents.len() {
                continue;
            }
            let (qp, mp) = climb(p, hand);
            let (qd, md) = climb(p, owner);
            let d = [mp[12] - md[12], mp[13] - md[13], mp[14] - md[14]];
            let t: [f32; 3] = std::array::from_fn(|e| {
                let l = &md[e * 4..];
                (d[0] * l[0] + d[1] * l[1] + d[2] * l[2])
                    / (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).max(1e-6)
            });
            p[vacant] = Bone {
                r: (qd.inverse() * qp).normal(),
                t: vec3(t[0], t[1], t[2]),
                s: vec3(1.0, 1.0, 1.0),
            };
        }
        let n = a.frames.len();
        let beat = (n - 1) as f32 / a.dur.max(1e-3) / 30.0;
        if knife || n < 8 || (beat - beat.round()).abs() < 0.02 {
            continue;
        }
        // the usual place: the frame with the smallest distance to all the others
        let (mut usual, mut least) = (0, 1e30);
        for i in 0..n {
            let mut sum = 0.0;
            for p in &a.frames {
                let d = p[vacant].t - a.frames[i][vacant].t;
                sum += dot(d, d).sqrt();
            }
            if sum < least {
                (usual, least) = (i, sum);
            }
        }
        // A handoff stays in its new place (the Classic's own bone drops 2.6 cm at the end of the reload); the shake never holds one.
        const HOLDS: usize = 6;
        let mut still = a.frames[usual][vacant];
        for i in 0..n {
            let here = a.frames[i][vacant];
            let holds = i + HOLDS <= n
                && a.frames[i + 1..i + HOLDS].iter().all(|p| {
                    let d = p[vacant].t - here.t;
                    dot(d, d) < 0.1 * 0.1
                });
            if holds {
                still = here;
            }
            a.frames[i][vacant] = still;
        }
    }
}

/// Where the free hand of a knife, out of view, is suddenly somewhere else.
fn find_jumps(arms: &Model, anims: &mut BTreeMap<String, Anim>) {
    let (Some(hand), Some(arm)) = (arms.bone("L_Hand"), arms.bone("L_Clavicle")) else {
        return;
    };
    for a in anims.values_mut().filter(|a| a.whole()) {
        let mut last = Vec3::default();
        for (k, p) in a.frames.iter().enumerate() {
            let mut g = p[hand].matrix();
            let mut i = arms.parents[hand];
            while let Ok(up) = usize::try_from(i) {
                g = times(&g, &p[up].matrix());
                i = arms.parents[up];
            }
            let h = vec3(g[12], g[13], g[14]);
            let d = h - last;
            if k > 0 && dot(d, d) > 35.0 * 35.0 && last.y.abs() > last.x * 0.85 {
                a.jump = k;
                break;
            }
            last = h;
        }
        if a.jump == 0 {
            continue;
        }
        a.jumps = vec![false; arms.names.len()];
        for i in 0..a.jumps.len() {
            a.jumps[i] = i == arm || usize::try_from(arms.parents[i]).is_ok_and(|p| a.jumps[p]);
        }
    }
}
