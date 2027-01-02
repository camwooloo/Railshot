//! Reads the bot file and draws the bots on the map.
use crate::assets::materials::read_materials;
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::audio::event::{Curves, SoundEvent, read_event, read_events};
use crate::bots::agents::{AgentBody, AgentPool};
use crate::bots::pose::{Additive, BotClip, BotSkeleton, Hitbox, Region};
use crate::bots::{Bot, BotGun, Bots};
use crate::math::*;
use crate::physics::collision::World;
use crate::render::air_light::{ABOVE_FEET, AirLight};
use crate::render::model::{Coat, Model, ModelFrame, Painter, Painting, Parts, read_bone};
use crate::render::occlusion::TurnedBox;
use crate::render::paint::{PaintFrame, read_paints, smooth_gradients};
use crate::render::renderer::{Camera, Light, Renderer, camera_matrix};
use crate::render::scene::Scene;
use crate::skeleton::{MAX_BONES, Matrix, times, transform_point};
use crate::weapons::clip_pose::{eye_of, play};
use crate::weapons::draw::sun_color;
use crate::weapons::hands::open_look;
use crate::weapons::particles::Particles;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use wgpu::TextureView;

pub const VERSION: &[u8; 4] = b"TRB8";
/// Seconds that the flash of a muzzle lasts.
const FLASH: f32 = 0.045;
/// Its radius in the world.
const FLASH_SIZE: f32 = 28.0;

/// Outline of every enemy; the menu turns it off and chooses the color: red, purple, yellow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotHighlight {
    pub on: bool,
    pub color: usize,
    pub width: f32,
    pub strength: f32,
    pub distant: bool,
}

impl Default for BotHighlight {
    fn default() -> Self {
        Self {
            on: true,
            color: 0,
            width: 0.75,
            strength: 1.0,
            distant: true,
        }
    }
}

/// Game colors, in linear light and 2.5 times stronger.
const COLORS: [[f32; 3]; 3] = [
    [2.5, 0.0631, 0.0],
    [0.9907, 0.0053, 1.9374],
    [2.5, 2.5, 0.0],
];

/// Of a file of the extractor.
pub fn read_clip(l: &mut FileReader, bones: usize, bodies: usize) -> Result<BotClip> {
    let additive = match l.int()? {
        0 => Additive::No,
        1 => Additive::InModel,
        _ => Additive::InBone,
    };
    let dur = l.float()?;
    let frames = l.int()?;
    let moved: Vec<u32> = l.list()?;
    if frames <= 0
        || moved.len() > bones
        || !moved.is_sorted()
        || moved.last().is_some_and(|b| *b as usize >= bones)
    {
        return Err("bad animation".into());
    }
    let mut c = BotClip {
        additive,
        dur,
        bones: moved,
        ..Default::default()
    };
    for body in &mut c.frames[..bodies] {
        for _ in 0..frames {
            let all = c.bones.iter().map(|_| read_bone(l));
            body.push(all.collect::<Result<_>>()?);
        }
    }
    Ok(c)
}

/// Magazine, sight and silencer: on a bone of the model.
struct Piece {
    model: Model,
    bone: usize,
    scale: f32,
}

struct Gun {
    model: Model,
    root: usize,
    barrel: Vec3,
    pieces: Vec<Piece>,
    /// Its own movements.
    reload: Option<BotClip>,
    shot: Option<BotClip>,
    silenced: bool,
}

/// What the file of the bots has to be drawn and heard.
pub struct BotLook {
    coat: Coat,
    /// While no agent is ready.
    body: Model,
    from: OnceLock<Vec<Option<usize>>>,
    guns: Vec<Gun>,
    /// Names of the bones of the shared body, and the one that holds the weapon.
    bones: Vec<String>,
    hand: usize,
    /// Body hit, head hit, kill.
    pub sounds: [Arc<SoundEvent>; 3],
    /// Of an enemy, in the order of `BotGun`, with the volume of each layer by distance.
    pub shot: Vec<(Arc<SoundEvent>, Curves)>,
}

/// Where a bone of the model is, in the place of the model.
fn place_of(m: &Model, bone: usize) -> Matrix {
    let mut at = m.base[bone].matrix();
    let mut up = m.parents[bone];
    while let Ok(k) = usize::try_from(up) {
        at = times(&at, &m.base[k].matrix());
        up = m.parents[k];
    }
    at
}

fn read_gun(
    l: &mut FileReader,
    painting: &Painting,
    materials: usize,
    gun: BotGun,
    skeleton: &mut BotSkeleton,
) -> Result<Gun> {
    if l.text()? != gun.name() {
        return Err("weapons out of order".into());
    }
    let read = |l: &mut FileReader| Model::read(l, &painting.kit, materials);
    let model = read(l)?;
    let mut pieces = Vec::new();
    let mut piece = |l: &mut FileReader, bone: &str, scale| -> Result<()> {
        if l.flag()? {
            let piece = read(l)?;
            pieces.extend(model.bone(bone).map(|bone| Piece {
                model: piece,
                bone,
                scale,
            }));
        }
        Ok(())
    };
    piece(l, "Magazine_Main", 1.0)?;
    for _ in 0..l.int()? {
        let bone = l.text()?;
        let scale = l.float()?;
        piece(l, &bone, scale)?;
    }
    let bones = model.names.len();
    let mut clip = || l.flag()?.then(|| read_clip(l, bones, 1)).transpose();
    let (reload, shot) = (clip()?, clip()?);
    let (from, until) = (l.float()?, l.float()?);
    if until > from {
        let name = gun.name().to_owned();
        skeleton.reload_loops.insert(name, (from, until));
    }
    let silenced = l.flag()?;
    let root = model.bone("Root").ok_or("missing bot bones")?;
    let mut barrel = model.bone("Muzzle").map_or(vec3(60.0, 0.0, 9.0), |k| {
        transform_point(Vec3::default(), &place_of(&model, k))
    });
    if silenced {
        for p in pieces.iter().filter(|p| model.names[p.bone] == "Barrel") {
            let end = vec3(p.model.largest.x * p.scale, 0.0, 0.0);
            barrel = transform_point(end, &place_of(&model, p.bone));
        }
    }
    Ok(Gun {
        model,
        root,
        barrel,
        pieces,
        reload,
        shot,
        silenced,
    })
}

impl BotLook {
    /// Can run on a thread of its own. The skeleton is for `Bots`.
    pub fn read(painting: &Painting, file: &Path) -> Result<(Self, BotSkeleton)> {
        let b = open_look(file, VERSION)?;
        Self::of(painting, &b[4..])
    }

    /// `b`: from after the version on.
    pub fn of(painting: &Painting, b: &[u8]) -> Result<(Self, BotSkeleton)> {
        let l = &mut FileReader::new(b);
        let mut s = BotSkeleton::default();
        let (mut textures, mat) = read_materials(l)?;
        let paints = read_paints(l, mat.len(), textures.len())?;
        let body = Model::read(l, &painting.kit, mat.len())?;
        if l.int()? != BotGun::all().len() as i32 {
            return Err("bad number of weapons".into());
        }
        let mut guns = Vec::new();
        for &gun in BotGun::all() {
            guns.push(read_gun(l, painting, mat.len(), gun, &mut s)?);
        }
        let n = l.count(8)?;
        if n == 0 || n > MAX_BONES {
            return Err("bad skeleton".into());
        }
        for i in 0..n {
            s.names.push(l.text()?);
            s.parents.push(l.int()?);
            if s.parents[i] >= i as i32 {
                return Err("bones out of order".into());
            }
        }
        for body in &mut s.base {
            *body = (0..n).map(|_| read_bone(l)).collect::<Result<_>>()?;
        }
        for _ in 0..l.count(36)? {
            let bone = usize::try_from(l.int()?).ok().filter(|b| *b < n);
            let region = match l.int()? {
                0 => Region::Body,
                1 => Region::Head,
                2 => Region::Leg,
                _ => return Err("bad hitbox".into()),
            };
            s.boxes.push(Hitbox {
                bone: bone.ok_or("bad hitbox")?,
                region,
                a: l.one()?,
                b: l.one()?,
                radius: l.float()?,
            });
        }
        for _ in 0..l.count(16)? {
            s.clips.push(read_clip(l, n, 2)?);
        }
        for _ in 0..l.count(8)? {
            let name = l.text()?;
            let which = usize::try_from(l.int()?).ok();
            let which = which.filter(|w| *w < s.clips.len());
            s.clip_names.insert(name, which.ok_or("bad animation")?);
        }
        for name in [
            "Idle_LB",
            "VandalIdlePose_UB",
            "RunN_LB",
            "Death_Body_Front",
        ] {
            if s.clip(name).is_none() {
                return Err(format!("missing animation {name}"));
            }
        }
        let sounds: Vec<_> = read_events(l)?.into_iter().map(Arc::new).collect();
        let sounds = sounds.try_into().map_err(|_| "missing hit sounds")?;
        let mut shot = Vec::new();
        for _ in BotGun::all() {
            if l.int()? != 1 {
                return Err("missing shot sound".into());
            }
            let e = read_event(l)?;
            let curves = e.voices.iter().map(|_| l.many(41)).collect::<Result<_>>()?;
            shot.push((Arc::new(e), curves));
        }
        let hand = s.bone("R_WeaponPoint").ok_or("missing bot bones")?;
        smooth_gradients(&mut textures, &paints);
        let look = Self {
            coat: Coat::new(painting, mat, &textures, &paints),
            body,
            from: OnceLock::new(),
            guns,
            bones: s.names.clone(),
            hand,
            sounds,
            shot,
        };
        Ok((look, s))
    }

    pub fn is_silenced(&self, g: BotGun) -> bool {
        self.guns[g as usize].silenced
    }

    /// Which bone of the shared body each one of the model copies: the one with its name.
    fn copied(&self, m: &Model) -> Vec<Option<usize>> {
        // each one has its own face: the features of the shared head, in their places, would leave the mouth open
        let mut on_head = vec![false; m.names.len()];
        for (i, p) in m.parents.iter().enumerate() {
            if let Ok(p) = usize::try_from(*p) {
                on_head[i] = on_head[p] || m.names[p] == "Head";
            }
        }
        let of = |(n, on_head): (&String, &bool)| {
            let same = || self.bones.iter().position(|b| b == n);
            (!on_head).then(same).flatten()
        };
        m.names.iter().zip(&on_head).map(of).collect()
    }

    /// The agent copies the shared body bone by bone, by name. A bone only it has, such as a strap, stays still on the one above it, and so
    /// does everything on the head.
    fn copy_pose(
        &self,
        m: &Model,
        from: &OnceLock<Vec<Option<usize>>>,
        core: &[Matrix],
    ) -> Vec<Matrix> {
        let from = from.get_or_init(|| self.copied(m));
        let mut g: Vec<Matrix> = Vec::with_capacity(from.len());
        for (i, from) in from.iter().enumerate() {
            let on = usize::try_from(m.parents[i]).map_or(&core[0], |p| &g[p]);
            let at = from.map_or_else(|| times(&m.base[i].matrix(), on), |k| core[k]);
            g.push(at);
        }
        in_place(m, &mut g);
        g
    }
}

/// From where the bones are to what the corners need.
fn in_place(m: &Model, g: &mut [Matrix]) {
    for (g, inverse) in g.iter_mut().zip(&m.inverse) {
        *g = times(inverse, g);
    }
}

/// Opaque parts first, and then the transparent ones.
fn draw_both(
    pi: &mut Painter,
    v: &mut Renderer,
    m: &Model,
    bones: &[Matrix],
    c: &Coat,
    root: &Matrix,
) {
    for translucent in [false, true] {
        let parts = Parts {
            translucent,
            ..Default::default()
        };
        pi.draw(v, m, bones, c, root, parts);
    }
}

/// The same place for every bone.
fn draw_still(pi: &mut Painter, v: &mut Renderer, m: &Model, c: &Coat, place: &Matrix) {
    draw_both(pi, v, m, &vec![*place; m.names.len().max(1)], c, place);
}

/// The weapon follows the hand by its root; the reload and the shot move its parts, and the pieces go with the bones they are on.
fn draw_gun(pi: &mut Painter, v: &mut Renderer, c: &Coat, gun: &Gun, b: &Bot, hand: &Matrix) {
    let m = &gun.model;
    let mut pose = m.base.clone();
    let mut play = |clip: &Option<BotClip>, t: f32| {
        if let Some(clip) = clip.as_ref().filter(|c| t >= 0.0 && t < c.dur) {
            play(m, clip, t, false, 1.0, &mut pose);
        }
    };
    play(&gun.shot, b.t_flash);
    if b.alive {
        play(&gun.reload, b.motion.reload);
    }
    pose[gun.root] = m.base[gun.root];
    let mut g: Vec<Matrix> = Vec::with_capacity(pose.len());
    for (b, p) in pose.iter().zip(&m.parents) {
        let on = usize::try_from(*p).map_or(hand, |p| &g[p]);
        let at = times(&b.matrix(), on);
        g.push(at);
    }
    let on_gun = |p: &Piece| {
        let mut on = g[p.bone];
        for x in &mut on[..12] {
            *x *= p.scale;
        }
        on
    };
    let places: Vec<_> = gun.pieces.iter().map(on_gun).collect();
    in_place(m, &mut g);
    draw_both(pi, v, m, &g, c, hand);
    for (p, on) in gun.pieces.iter().zip(&places) {
        draw_still(pi, v, &p.model, c, on);
    }
}

/// Whether the sun reaches a bot.
#[derive(Clone, Copy)]
struct SunSeen {
    from: Vec3,
    sun: f32,
}

/// What each bot has on.
struct Worn {
    agent: Arc<AgentBody>,
    fx: Particles,
}

/// What is around when the bots are drawn.
pub struct Around<'a> {
    pub light: &'a Light,
    pub world: &'a World,
    /// None without any.
    pub sun: Option<Vec3>,
    /// Where it would be.
    pub sun_way: Vec3,
    pub air: &'a AirLight,
    pub reflection: Option<&'a TextureView>,
    /// The map, already drawn: who is behind its walls is left out. None: a place without them.
    pub scene: Option<&'a Scene>,
    /// The device that defuses the spike, which comes from its own file; without it they keep the weapon in their hands.
    pub defuser: Option<(&'a Model, &'a Coat)>,
    /// Since the program started.
    pub now: f32,
    pub dt: f32,
}

/// Around all of a bot and of what it holds, standing or lying on the ground.
fn box_of(b: &Bot) -> TurnedBox {
    let (wide, high, middle) = if b.alive {
        (160.0, 135.0, 95.0)
    } else {
        (270.0, 270.0, 30.0)
    };
    TurnedBox {
        center: b.j.pos + up(middle),
        half: [
            vec3(wide, 0.0, 0.0),
            vec3(0.0, wide, 0.0),
            vec3(0.0, 0.0, high),
        ],
    }
}

/// What it has on goes on moving behind the walls, to come out of there as it would be.
fn wear<'a>(
    worn: &'a mut Option<Worn>,
    agent: &Arc<AgentBody>,
    alive: bool,
    bones: &[String],
    g: &[Matrix],
    dt: f32,
    eye: &Matrix,
) -> &'a mut Particles {
    if worn.as_ref().is_some_and(|w| !Arc::ptr_eq(&w.agent, agent)) {
        *worn = None;
    }
    let fx = &mut worn
        .get_or_insert_with(|| Worn {
            agent: agent.clone(),
            fx: Particles::default(),
        })
        .fx;
    // the face goes out with the character
    if !alive {
        fx.clear();
    } else if !fx.has(names::ALWAYS) {
        fx.bind(&agent.fx, &agent.coat, names::ALWAYS, false, [0.0; 3]);
    }
    let bone = |point: &str| bones.iter().position(|b| b == point).map(|i| g[i]);
    fx.step(dt, 0, &bone, eye);
    fx
}

pub struct BotRenderer {
    pub look: Arc<BotLook>,
    pub highlight: BotHighlight,
    pub agents: AgentPool,
    pi: Painter,
    /// By place in the list, after the body of the player.
    sun: Vec<Option<SunSeen>>,
    worn: Vec<Option<Worn>>,
}

impl BotRenderer {
    /// Body hit, head hit, kill.
    pub fn sounds(&self) -> &[Arc<SoundEvent>; 3] {
        &self.look.sounds
    }

    pub fn new(painting: &Arc<Painting>, look: Arc<BotLook>, agents: AgentPool) -> Self {
        Self {
            look,
            highlight: BotHighlight::default(),
            agents,
            pi: Painter::new(painting),
            sun: Vec::new(),
            worn: Vec::new(),
        }
    }

    /// `k`: how far between the last step and this one.
    pub fn draw(&mut self, v: &mut Renderer, bots: &Bots, k: f32, cam: &Camera, a: &Around) {
        let look = self.look.clone();
        let pi = &mut self.pi;
        let mut q: Box<ModelFrame> = bytemuck::zeroed_box();
        q.vp = camera_matrix(cam, v.aspect());
        q.eye[..3].copy_from_slice(&[cam.eye.x, cam.eye.y, cam.eye.z]);
        q.sun[..3].copy_from_slice(&[a.sun_way.x, a.sun_way.y, a.sun_way.z]);
        q.light[..3].copy_from_slice(&[a.light.sun, a.light.ambient, a.light.exposure]);
        let eye = eye_of(cam);
        let (cy, sy) = (cam.yaw.cos(), cam.yaw.sin());
        let mut flashes = Vec::new();
        let all = bots.list.len() + 1;
        if self.sun.len() < all {
            self.sun.resize(all, None);
            self.worn.resize_with(all, || None);
        }
        let of_player = bots.fallen.iter().map(|b| (0, b));
        for (which, b) in of_player.chain(bots.list.iter().enumerate().map(|(i, b)| (i + 1, b))) {
            let d = b.j.pos - cam.eye;
            if !b.exists || d.x * cy + d.y * sy < -250.0 {
                continue; // behind the camera
            }
            let agent = self.agents.at(b.agent);
            let wears = agent.filter(|a| !a.fx.file.places.is_empty());
            if which > 0 && a.scene.is_some_and(|s| s.hides(&box_of(b))) {
                if let Some(agent) = wears {
                    let g = bots.bones(b, k);
                    let worn = &mut self.worn[which];
                    wear(worn, agent, b.alive, &look.bones, &g, a.dt, &eye);
                }
                continue;
            }
            let chest = b.j.pos + vec3(0.0, 0.0, 130.0);
            // looking for the sun through a whole map is slow: again only after some steps
            let moved = |s: &SunSeen| dot(chest - s.from, chest - s.from) > 25.0 * 25.0;
            let seen = &mut self.sun[which];
            if seen.as_ref().is_none_or(moved) {
                let hidden = |sun| a.world.raycast(chest, chest + sun * 30000.0, false).found;
                let sun = if a.sun.is_some_and(hidden) { 0.0 } else { 1.0 };
                *seen = Some(SunSeen { from: chest, sun });
            }
            q.sun[3] = seen.map_or(1.0, |s| s.sun);
            pi.frame(v, &q);
            let (width, height) = v.size();
            let mut pf = PaintFrame {
                cam: *cam,
                aspect: v.aspect(),
                width,
                height,
                sun: a.sun_way,
                sun_color: sun_color(a.light, q.sun[3]),
                reflection: a.reflection.cloned(),
                time: a.now,
                dt: a.dt,
                ..Default::default()
            };
            pf.air(a.air.at(b.j.pos + vec3(0.0, 0.0, ABOVE_FEET)));
            pi.originals.frame(&pf);
            let p = b.j.pos;
            #[rustfmt::skip]
            let feet = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, p.x, p.y, p.z, 1.0];
            let g = bots.bones(b, k);
            let (body, coat, from) = agent.map_or((&look.body, &look.coat, &look.from), |a| {
                (&a.model, &*a.coat, &a.from)
            });
            let bones = look.copy_pose(body, from, &g);
            draw_both(pi, v, body, &bones, coat, &feet);
            let gun = &look.guns[b.gun as usize];
            let hand = times(&gun.model.inverse[gun.root], &g[look.hand]);
            if let Some((m, coat)) = a.defuser.filter(|_| b.defuses) {
                // it hangs from the hand by its root too, and never moves
                let place = times(&m.inverse[m.bone("Root").unwrap_or(0)], &g[look.hand]);
                draw_still(pi, v, m, coat, &place);
            } else {
                draw_gun(pi, v, &look.coat, gun, b, &hand);
            }
            if let Some(agent) = wears {
                let worn = &mut self.worn[which];
                let fx = wear(worn, agent, b.alive, &look.bones, &g, a.dt, &eye);
                fx.draw(v, pi, cam, &[], &mut |_, _, _| {});
            }
            let h = &self.highlight;
            if b.alive && !bots.is_mate(b) && h.on && h.strength > 0.0 {
                let [red, green, blue] = COLORS[h.color.min(2)];
                let feet = b.ant.pos.z + (b.j.pos.z - b.ant.pos.z) * k;
                q.mark[0] = [red, green, blue, h.strength];
                q.mark[1] = [h.width, if h.distant { 1.0 } else { 0.0 }, feet, 0.0];
                pi.frame(v, &q);
                pi.highlight(v, body, &bones, &coat.mat);
                // not the weapon: in the game only the material of the characters has it
            }
            if b.alive && b.t_flash < FLASH {
                let at = transform_point(gun.barrel, &hand);
                flashes.push((at, b.t_flash, b.n_shot as f32 * 2.4));
            }
        }
        for (p, t, spin) in flashes {
            let dist = length(p - cam.eye).max(30.0);
            let size = FLASH_SIZE / dist * v.aspect() / (cam.fov_h * (DEGREES / 2.0)).tan();
            q.mark[0] = [p.x, p.y, p.z, size];
            q.mark[1] = [spin, 1.0 - t / FLASH, 0.0, 1.0 / v.aspect()];
            pi.frame(v, &q);
            pi.flash(v);
        }
    }
}
