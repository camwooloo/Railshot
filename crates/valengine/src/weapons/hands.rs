//! First person arms of an agent: only the look. The weapon file's arms give the bones, the animations and the place of the weapon; these
//! copy them by name, as the agents of the game copy the hidden body they all share.
use crate::assets::materials::read_materials;
use crate::assets::reader::{FileReader, Result};
use crate::files::read_whole;
use crate::math::{Vec3, clamp, cross, dot, length, vec3};
use crate::render::model::{Coat, Model, Painting, read_bone};
use crate::render::paint::{read_paints, smooth_gradients};
use crate::skeleton::{
    Bone, IDENTITY, Matrix, Quat, is_mirrored, quat, rigid_inverse, spin_of, times,
};
use crate::weapons::glows::WeaponEffects;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const VERSION: &[u8; 4] = b"TRH4";

/// Held in another place than the model's.
#[derive(Clone, Debug, PartialEq)]
pub struct Still {
    pub bone: Option<usize>,
    pub at: Bone,
}

/// Repeated for good, added to the pose.
#[derive(Clone, Debug, PartialEq)]
pub struct Idle {
    pub duration: f32,
    pub bone: Option<usize>,
    pub added: Vec<Bone>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    pub bone: Option<usize>,
    /// False: trails the movement, as the loose parts of the weapons.
    pub hangs: bool,
    pub n: [f32; 14],
}

/// Turns around Z as much as the source left its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Driven {
    pub bone: Option<usize>,
    pub source: Option<usize>,
    pub times: f32,
}

/// What moves by itself on the arms, whatever the weapon is doing. There is no bone when this model does not have it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnMoves {
    pub still: Vec<Still>,
    pub idle: Vec<Idle>,
    pub loose: Vec<Loose>,
    pub driven: Vec<Driven>,
}

/// Model of an agent with its materials: the arms here, the whole body for the bots.
pub struct Hands {
    pub model: Model,
    pub coat: Arc<Coat>,
    pub own: OwnMoves,
    pub fx: WeaponEffects,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub file: String,
}

pub fn load_agents(folder: &Path) -> Vec<Agent> {
    let text = std::fs::read(folder.join("list.txt")).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .split('\n')
        .filter_map(|l| l.strip_suffix('\r').unwrap_or(l).split_once('\t'))
        .map(|(name, file)| Agent {
            name: name.into(),
            file: file.into(),
        })
        .collect()
}

pub fn hands_file(folder: &Path, file: &str) -> PathBuf {
    folder.join(format!("{file}.hands"))
}

/// The bytes of a file with a look, after its version was checked.
pub fn open_look(file: &Path, version: &[u8; 4]) -> Result<Vec<u8>> {
    let b = read_whole(file).map_err(|_| "could not open the agent file")?;
    if b.get(..4).ok_or("truncated file")? != version {
        return Err("agent file from another version".into());
    }
    Ok(b)
}

/// Model and materials, from after the version on.
pub fn read_look(l: &mut FileReader, painting: &Painting) -> Result<(Model, Arc<Coat>)> {
    let (mut textures, mut mat) = read_materials(l)?;
    let paints = read_paints(l, mat.len(), textures.len())?;
    let model = Model::read(l, &painting.kit, mat.len())?;
    for (m, p) in mat.iter_mut().zip(&paints) {
        if m.mode == 0 && p.is_some() {
            // drawn only by the game's program, as in the weapons
            m.mode = 3;
        }
    }
    smooth_gradients(&mut textures, &paints);
    let coat = Coat::new(painting, mat, &textures, &paints);
    Ok((model, Arc::new(coat)))
}

pub fn read_hands(painting: &Painting, file: &Path) -> Result<Arc<Hands>> {
    let b = open_look(file, VERSION)?;
    hands_of(painting, &b[4..]).map(Arc::new)
}

/// `b`: from after the version on.
pub fn hands_of(painting: &Painting, b: &[u8]) -> Result<Hands> {
    let l = &mut FileReader::new(b);
    let (model, coat) = read_look(l, painting)?;
    let mut own = OwnMoves::default();
    let bone = |l: &mut FileReader| -> Result<Option<usize>> { Ok(model.bone(&l.text()?)) };
    for _ in 0..l.count(44)? {
        own.still.push(Still {
            bone: bone(l)?,
            at: read_bone(l)?,
        });
    }
    for _ in 0..l.count(12)? {
        let duration = l.float()?;
        let (frames, bones) = (l.count(40)?, l.count(4)?);
        for _ in 0..bones {
            let q = Idle {
                duration,
                bone: bone(l)?,
                added: (0..frames).map(|_| read_bone(l)).collect::<Result<_>>()?,
            };
            if duration > 0.0 && frames > 1 {
                own.idle.push(q);
            }
        }
    }
    for _ in 0..l.count(40)? {
        let bone = bone(l)?;
        let hangs = l.int()? == 1;
        let mut n = [0.0; 14];
        for x in &mut n[..if hangs { 14 } else { 8 }] {
            *x = l.float()?;
        }
        own.loose.push(Loose { bone, hangs, n });
    }
    for _ in 0..l.count(12)? {
        own.driven.push(Driven {
            bone: bone(l)?,
            source: bone(l)?,
            times: l.float()?,
        });
    }
    let fx = WeaponEffects::read(l, Some(&painting.kit), coat.mat.len(), false)?;
    Ok(Hands {
        model,
        coat,
        own,
        fx,
    })
}

const DEGREES: f32 = 180.0 / std::f32::consts::PI;
const GRAVITY: f32 = 980.0;

fn spin(v: Vec3, m: &Matrix) -> Vec3 {
    vec3(
        v.x * m[0] + v.y * m[4] + v.z * m[8],
        v.x * m[1] + v.y * m[5] + v.z * m[9],
        v.x * m[2] + v.y * m[6] + v.z * m[10],
    )
}

fn turned(v: Vec3, r: Quat) -> Vec3 {
    let b = Bone {
        r,
        t: Vec3::default(),
        s: vec3(1.0, 1.0, 1.0),
    };
    spin(v, &b.matrix())
}

/// Rotation as a vector: its axis times its angle.
fn vector_of(mut q: Quat) -> Vec3 {
    if q.w < 0.0 {
        q = quat(-q.x, -q.y, -q.z, -q.w);
    }
    let v = vec3(q.x, q.y, q.z);
    let s = length(v);
    if s < 1e-6 {
        v * 2.0
    } else {
        v * (2.0 * s.atan2(q.w) / s)
    }
}

fn of_vector(v: Vec3) -> Quat {
    let a = length(v);
    let f = if a < 1e-6 { 0.5 } else { (a / 2.0).sin() / a };
    quat(v.x * f, v.y * f, v.z * f, (a / 2.0).cos()).normal()
}

fn turn_to(bone: &mut Matrix, r: Quat) {
    let m = *bone;
    let side = |k: usize| length(vec3(m[k], m[k + 1], m[k + 2]));
    *bone = Bone {
        r,
        t: vec3(m[12], m[13], m[14]),
        s: vec3(side(0), side(4), side(8)),
    }
    .matrix();
}

#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    /// Hanging: where it points, in arms space, and how fast it turns, in radians per second.
    turn: Quat,
    speed: Vec3,
    /// The bone that holds it, and its speed.
    at: Vec3,
    going: Vec3,
    tip: Vec3,
    before: Vec3,
    began: bool,
}

impl Swing {
    /// Straps and flaps, with the math of KawaiiPhysics, as the loose parts of the weapons: these bones end in nothing, so the tip is a made
    /// up point.
    fn trail(&mut self, l: &Loose, bone: &mut Matrix, walks: &Matrix, dt: f32) {
        let [
            loses,
            recovery,
            world_pos,
            world_spin,
            limit,
            weight,
            far,
            plane,
            ..,
        ] = l.n;
        let rest = spin_of(bone);
        let at = vec3(bone[12], bone[13], bone[14]);
        let reach = turned(vec3(far, 0.0, 0.0), rest);
        if !self.began {
            self.tip = at + reach;
            self.before = self.tip;
        }
        let n = dt * 60.0;
        if dt > 0.0 {
            let was = self.tip;
            let going = (self.tip - self.before) * (1.0 - loses).powf(n);
            self.before = was;
            let mut went = vec3(walks[12], walks[13], walks[14]);
            if length(went) > 300.0 {
                went = Vec3::default();
            }
            self.tip = was + going + went * (1.0 - world_pos);
            if (walks[0] + walks[5] + walks[10] - 1.0) / 2.0 > (10.0 / DEGREES * n.max(1.0)).cos() {
                self.tip = self.tip + (spin(was, walks) - was) * (1.0 - world_spin);
            }
            self.tip = self.tip + (at + reach - self.tip) * (1.0 - (1.0 - recovery).powf(n));
            if plane > 0.0 {
                let axis = |k| if plane == k { 1.0 } else { 0.0 };
                let across = turned(vec3(axis(1.0), axis(2.0), axis(3.0)), rest);
                self.tip = self.tip - across * dot(self.tip - at, across);
            }
        }
        let d = self.tip - at;
        if length(d) < 1e-4 || length(reach) < 1e-4 {
            return;
        }
        let (a, b) = (reach * (1.0 / length(reach)), d * (1.0 / length(d)));
        let c = cross(a, b);
        let mut turn = vector_of(quat(c.x, c.y, c.z, 1.0 + dot(a, b)).normal());
        let angle = length(turn) * DEGREES;
        if limit > 0.0 && angle > limit {
            turn = turn * (limit / angle);
        }
        self.tip = at + turned(reach, of_vector(turn));
        turn_to(bone, of_vector(turn * clamp(weight, 0.0, 1.0)) * rest);
    }

    /// Keys and charms: a weight held by the bone, which gravity pulls and the arm drags, within the angles the game gives. Assumption: the
    /// program's solver is in code; here it is the usual pendulum, without the springs of some pieces, too weak to matter beside gravity.
    fn hang(&mut self, l: &Loose, bone: &mut Matrix, world: &Matrix, dt: f32) {
        let [
            wx,
            wy,
            wz,
            ix,
            iy,
            iz,
            x0,
            y0,
            z0,
            x1,
            y1,
            z1,
            gravity,
            loses,
        ] = l.n;
        let rest = spin_of(bone);
        let at = vec3(bone[12], bone[13], bone[14]);
        let weight = vec3(wx, wy, wz);
        if !self.began {
            self.turn = rest;
            self.speed = Vec3::default();
            self.at = at;
            self.going = Vec3::default();
        }
        if dt > 0.0 {
            // the arm's own movement, not the player's: the game simulates these in the space of the arms
            let going = (at - self.at) * (1.0 / dt);
            let mut pull = (self.going - going) * (1.0 / dt);
            let f = length(pull);
            if f > 5000.0 {
                pull = pull * (5000.0 / f);
            }
            self.at = at;
            self.going = going;
            pull = pull + vec3(world[2], world[6], world[10]) * (-GRAVITY * gravity);
            let steps = ((dt * 120.0).ceil() as i32).max(1);
            let h = dt / steps as f32;
            for _ in 0..steps {
                // everything in the piece's own axes, where the box is aligned
                let g = turned(pull, self.turn.inverse());
                let t = cross(weight, g);
                let push = vec3(
                    t.x / (ix + wy * wy + wz * wz),
                    t.y / (iy + wx * wx + wz * wz),
                    t.z / (iz + wx * wx + wy * wy),
                );
                self.speed = (self.speed + turned(push, self.turn) * h) * (1.0 - loses).powf(h);
                self.turn = (of_vector(self.speed * h) * self.turn).normal();
                let away = vector_of(rest.inverse() * self.turn) * DEGREES;
                let kept = vec3(
                    clamp(away.x, x0, x1),
                    clamp(away.y, y0, y1),
                    clamp(away.z, z0, z1),
                );
                if length(kept - away) < 1e-3 {
                    continue;
                }
                self.turn = rest * of_vector(kept * (1.0 / DEGREES));
                // it stops against the limit
                let mut v = turned(self.speed, rest.inverse());
                if (kept.x - away.x) * v.x < 0.0 {
                    v.x = 0.0;
                }
                if (kept.y - away.y) * v.y < 0.0 {
                    v.y = 0.0;
                }
                if (kept.z - away.z) * v.z < 0.0 {
                    v.z = 0.0;
                }
                self.speed = turned(v, rest);
            }
        }
        turn_to(bone, self.turn);
    }
}

/// Places the bones of the hands from the ones of the arms, both in arms space. A bone only the agent has goes with the one above it, plus
/// what moves by itself.
pub struct HandsPose {
    swings: Vec<Swing>,
    local: Vec<Bone>,
    previous: Matrix,
    time: f32,
    hands: Option<Arc<Hands>>,
    /// Which arms the bones were looked up in.
    arms: usize,
    from: Vec<Option<usize>>,
    bones: Vec<Matrix>,
}

impl Default for HandsPose {
    fn default() -> Self {
        Self {
            swings: Vec::new(),
            local: Vec::new(),
            previous: IDENTITY,
            time: 0.0,
            hands: None,
            arms: 0,
            from: Vec::new(),
            bones: Vec::new(),
        }
    }
}

impl HandsPose {
    pub fn now(&self) -> &[Matrix] {
        &self.bones
    }

    /// `now` is of these hands.
    pub fn holds(&self, hands: &Arc<Hands>) -> bool {
        self.hands.as_ref().is_some_and(|h| Arc::ptr_eq(h, hands))
    }

    /// `world`: from arms space to the map; `dt`: since the last call, 0 keeps everything as it was.
    pub fn of(
        &mut self,
        hands: &Arc<Hands>,
        arms: &Model,
        posed: &[Matrix],
        world: &Matrix,
        dt: f32,
    ) -> &[Matrix] {
        let m = &hands.model;
        let own = &hands.own;
        let these = std::ptr::from_ref(arms).addr();
        if !self.holds(hands) || self.arms != these {
            self.hands = Some(hands.clone());
            self.arms = these;
            self.from = m.names.iter().map(|n| arms.bone(n)).collect();
            self.bones = vec![IDENTITY; self.from.len()];
            self.swings = vec![Swing::default(); own.loose.len()];
            self.previous = *world;
        }
        if is_mirrored(&self.previous) != is_mirrored(world) {
            // it went to the other hand
            self.previous = *world;
        }
        let walks = times(&self.previous, &rigid_inverse(world));
        if dt > 0.0 {
            self.previous = *world;
        }
        let dt = dt.min(0.1);
        self.time += dt;
        let local = &mut self.local;
        local.clone_from(&m.base);
        for s in &own.still {
            if let Some(b) = s.bone {
                local[b] = s.at;
            }
        }
        for q in &own.idle {
            let Some(b) = q.bone else { continue };
            let at = self.time % q.duration / q.duration * (q.added.len() - 1) as f32;
            let f = (at as usize).min(q.added.len() - 2);
            let a = q.added[f].mix(&q.added[f + 1], at - f as f32);
            let b = &mut local[b];
            *b = Bone {
                r: (a.r * b.r).normal(),
                t: b.t + a.t,
                s: vec3(
                    b.s.x * (1.0 + a.s.x),
                    b.s.y * (1.0 + a.s.y),
                    b.s.z * (1.0 + a.s.z),
                ),
            };
        }
        for q in &own.driven {
            let (Some(b), Some(from)) = (q.bone, q.source.and_then(|s| self.from[s])) else {
                continue;
            };
            let Ok(above) = usize::try_from(arms.parents[from]) else {
                continue;
            };
            let now = spin_of(&posed[above]).inverse() * spin_of(&posed[from]);
            let left = Bone {
                r: now * arms.base[from].r.inverse(),
                t: Vec3::default(),
                s: vec3(1.0, 1.0, 1.0),
            }
            .matrix();
            let turn = of_vector(vec3(0.0, 0.0, left[1].atan2(left[0]) * q.times));
            local[b].r = (turn * local[b].r).normal();
        }
        for i in 0..self.bones.len() {
            self.bones[i] = match (self.from[i], usize::try_from(m.parents[i])) {
                (Some(from), _) => posed[from],
                (None, Err(_)) => local[i].matrix(),
                (None, Ok(p)) => times(&local[i].matrix(), &self.bones[p]),
            };
            for (s, l) in self.swings.iter_mut().zip(&own.loose) {
                if l.bone != Some(i) {
                    continue;
                }
                if l.hangs {
                    s.hang(l, &mut self.bones[i], world, dt);
                } else {
                    s.trail(l, &mut self.bones[i], &walks, dt);
                }
                s.began = true;
            }
        }
        &self.bones
    }
}
