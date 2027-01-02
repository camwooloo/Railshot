//! What is seen and heard of the spike: the model on the ground with its lights, the effects while it charges and when it explodes, and the
//! device in the hands of whoever defuses it. Everything comes from `Spike.spike`.
use crate::assets::materials::read_materials;
use crate::assets::reader::{FileReader, Result};
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent, read_event};
use crate::bots::draw::read_clip;
use crate::bots::pose::BotClip;
use crate::math::*;
use crate::render::model::{Coat, Model, ModelFrame, Painter, Painting, Parts, read_bone};
use crate::render::paint::{MARK_HANDS, MARK_WEAPON, PaintFrame, read_paints, smooth_gradients};
use crate::render::renderer::{Camera, Light, Renderer, camera_matrix};
use crate::skeleton::{Bone, IDENTITY, Matrix, mirrored, times};
use crate::spike::{BombSite, Spike, SpikeSpot, SpikeState};
use crate::weapons::clip_pose::{eye_of, placed, play};
use crate::weapons::draw::sun_color;
use crate::weapons::glows::WeaponEffects;
use crate::weapons::hands::{Hands, HandsPose, open_look};
use crate::weapons::particles::Particles;
use crate::weapons::pose::in_socket;
use crate::weapons::weapon::{ARMS_EYE, WEAPON_FOV};
use std::mem::replace;
use std::path::Path;
use std::sync::Arc;
use wgpu::TextureView;

pub const VERSION: &[u8; 4] = b"TRS2";
/// Of the model, in PlantedBomb.
const SCALE: f32 = 1.25;
/// How much of the defuse the model loses per second, once stopped.
const LETS_GO: f32 = 5.0;
/// From the eyes to the image of who was killed by it: a choice of the original.
const EYES: f32 = 35.0;
/// How fast the pulse of the model runs, over the time between two beeps.
const FULL_TURN: f32 = 1.5;

/// FXC_Bomb_Ticking_Effects: seconds since it was planted, and the effect that takes the place of the one before.
const STAGES: [(f32, &str); 7] = [
    (2.0, "on"),
    (25.0, "stage.1"),
    (35.0, "stage.2"),
    (38.0, "stage.3"),
    (39.5, "stage.4"),
    (41.0, "stage.5"),
    (43.6, "stage.6"),
];

// the sounds, in the order of the file
const BEEP: usize = 0;
const LONG_BEEP: usize = 1;
const STAGE_1: usize = 2;
const CHARGE: usize = 7;
const EXPLOSION: usize = 8;
const RING: usize = 9;
const DEFUSE_START: usize = 10;
const SHUT_DOWN: usize = 11;
const KILLS_PLAYER: usize = 12;
const KILLS_BOT: usize = 13;
const SOUNDS: usize = 14;

/// Who hears it.
#[derive(Clone, Copy)]
pub struct Ear<'a> {
    pub at: Vec3,
    /// Of a place, from -1 (left) to 1 (right).
    pub side: &'a dyn Fn(Vec3) -> f32,
    /// Of the frame.
    pub dt: f32,
}

impl Ear<'_> {
    pub(crate) fn distance(&self, from: Vec3) -> f32 {
        let d = from - self.at;
        dot(d, d).sqrt()
    }
}

/// What is around when it is drawn.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub cam: &'a Camera,
    pub light: &'a Light,
    pub air: Vec3,
    pub sun_visible: f32,
    pub sun: Vec3,
    pub reflection: Option<&'a TextureView>,
    /// Since the program started.
    pub now: f32,
    /// 0 while it is stopped.
    pub dt: f32,
    pub left_handed: bool,
}

impl Frame<'_> {
    /// Tells the painter about it. `lens`: the camera it is drawn with. `fov`: 0 for the one of the eye.
    pub(crate) fn begin(&self, v: &mut Renderer, pi: &mut Painter, lens: &Camera, fov: f32) {
        let mut q: Box<ModelFrame> = bytemuck::zeroed_box();
        let (eye, sun) = (self.cam.eye, self.sun);
        q.vp = camera_matrix(lens, v.aspect());
        q.eye[..3].copy_from_slice(&[eye.x, eye.y, eye.z]);
        q.sun[..3].copy_from_slice(&[sun.x, sun.y, sun.z]);
        let l = self.light;
        q.light[..3].copy_from_slice(&[l.sun * self.sun_visible, l.ambient, l.exposure]);
        pi.frame(v, &q);
        let (width, height) = v.size();
        let mut p = PaintFrame {
            cam: *self.cam,
            fov,
            aspect: v.aspect(),
            width,
            height,
            sun,
            sun_color: sun_color(l, self.sun_visible),
            reflection: self.reflection.cloned(),
            time: self.now,
            dt: self.dt,
            ..Default::default()
        };
        p.air(self.air);
        pi.originals.frame(&p);
    }

    /// Over the world, with the lens of the weapons.
    pub(crate) fn begin_hands(&self, v: &mut Renderer, pi: &mut Painter) {
        v.clear_depth();
        let lens = Camera {
            fov_h: WEAPON_FOV,
            ..*self.cam
        };
        self.begin(v, pi, &lens, WEAPON_FOV);
    }

    /// From what the hand holds to the world.
    pub(crate) fn in_hand(&self) -> Matrix {
        let eye = eye_of(self.cam);
        if self.left_handed {
            mirrored(&eye)
        } else {
            eye
        }
    }

    /// From arms space to the world.
    pub(crate) fn body(&self) -> Matrix {
        times(&at_place(vec3(0.0, 0.0, -ARMS_EYE)), &self.in_hand())
    }
}

/// What is already drawn, for the transparent things that read it.
pub(crate) fn show_behind(v: &mut Renderer, pi: &mut Painter) {
    let scene = v.copy_scene();
    pi.originals.scene(Some(scene));
    let depth = v.copy_depth();
    pi.originals.depth(Some(depth));
}

pub(crate) fn hide_behind(pi: &mut Painter) {
    pi.originals.depth(None);
    pi.originals.scene(None);
}

pub(crate) const fn at_place(p: Vec3) -> Matrix {
    let mut m = IDENTITY;
    (m[12], m[13], m[14]) = (p.x, p.y, p.z);
    m
}

/// Bones from their places to what the corners of the model need, all of them moved by `on`.
pub(crate) fn skinned(m: &Model, places: &[Matrix], on: &Matrix) -> Vec<Matrix> {
    let of = |(inverse, place)| times(&times(inverse, place), on);
    m.inverse.iter().zip(places).map(of).collect()
}

/// On the ground.
struct Mark {
    model: Option<Model>,
    at: Bone,
}

struct Sound {
    event: Arc<SoundEvent>,
    curves: Curves,
}

/// What the file has.
pub struct SpikeLook {
    coat: Arc<Coat>,
    planted: Model,
    mine: Model,
    theirs: Model,
    screen: Option<Model>,
    arms: Model,
    idle: BotClip,
    pulse: BotClip,
    opens: BotClip,
    half: BotClip,
    whole: BotClip,
    closes: BotClip,
    start: BotClip,
    hold: BotClip,
    stop: BotClip,
    ring: Mark,
    cracks: Mark,
    pub sites: Vec<BombSite>,
    /// Which material each one wears: normal, defusing and defused.
    looks: [Vec<i32>; 3],
    screen_at: Bone,
    screen_mat: usize,
    /// The numbers of its material, from the start to the end of the defuse.
    screen_steps: Vec<Vec<f32>>,
    fx: WeaponEffects,
    sounds: Vec<Sound>,
}

impl SpikeLook {
    /// Can run on a thread of its own.
    pub fn read(painting: &Painting, file: &Path) -> Result<Self> {
        let b = open_look(file, VERSION)?;
        Self::of(painting, &b[4..])
    }

    /// `b`: from after the version on.
    pub fn of(painting: &Painting, b: &[u8]) -> Result<Self> {
        let l = &mut FileReader::new(b);
        let (mut textures, mut mat) = read_materials(l)?;
        let materials = mat.len();
        let paints = read_paints(l, materials, textures.len())?;
        let model = |l: &mut FileReader| Model::read(l, &painting.kit, materials);
        let material = |l: &mut FileReader| {
            let m = usize::try_from(l.int()?).ok().filter(|m| *m < materials);
            m.ok_or_else(|| "bad material of the spike".to_string())
        };
        let planted = model(l)?;
        let bones = planted.names.len();
        let mut clip = || read_clip(l, bones, 1);
        let [idle, pulse, opens, half, whole, closes] =
            [clip()?, clip()?, clip()?, clip()?, clip()?, clip()?];
        let (core, defusing, defused) = (material(l)?, material(l)?, material(l)?);
        let mut mark = || {
            let model = if l.flag()? { Some(model(l)?) } else { None };
            let at = read_bone(l)?;
            Ok::<_, String>(Mark { model, at })
        };
        let (ring, cracks) = (mark()?, mark()?);
        let mut sites = Vec::new();
        for _ in 0..l.count(32)? {
            sites.push(BombSite {
                map: l.text()?,
                name: l.text()?,
                from: l.one()?,
                to: l.one()?,
            });
        }
        let (mine, theirs) = (model(l)?, model(l)?);
        let screen = if l.flag()? { Some(model(l)?) } else { None };
        let screen_at = read_bone(l)?;
        let screen_mat = material(l)?;
        let (steps, numbers) = (l.int()?, l.int()?);
        if !(0..=1000).contains(&steps) || !(0..=4096).contains(&numbers) {
            return Err("bad screen of the defuser".into());
        }
        let steps = (0..steps).map(|_| l.many(numbers as usize));
        let screen_steps = steps.collect::<Result<_>>()?;
        let arms = Model::only_bones(l, &painting.kit)?;
        let bones = arms.names.len();
        let mut clip = || read_clip(l, bones, 1);
        let (start, hold, stop) = (clip()?, clip()?, clip()?);
        let fx = WeaponEffects::read(l, Some(&painting.kit), materials, false)?;
        if l.int()? != SOUNDS as i32 {
            return Err("missing sounds of the spike".into());
        }
        let mut sounds = Vec::new();
        for _ in 0..SOUNDS {
            let mut e = read_event(l)?;
            let mut curves = Curves::new();
            for s in &mut e.voices {
                (s.quieter, s.louder) = (l.float()?, l.float()?);
                curves.push(l.many(41)?);
            }
            sounds.push(Sound {
                event: Arc::new(e),
                curves,
            });
        }
        for (m, p) in mat.iter_mut().zip(&paints) {
            if m.mode == 0 && p.is_some() {
                m.mode = 3;
            }
        }
        let looks = [core, defusing, defused].map(|now| {
            let mut all: Vec<i32> = (0..materials as i32).collect();
            all[core] = now as i32;
            all
        });
        smooth_gradients(&mut textures, &paints);
        Ok(Self {
            coat: Arc::new(Coat::new(painting, mat, &textures, &paints)),
            planted,
            mine,
            theirs,
            screen,
            arms,
            idle,
            pulse,
            opens,
            half,
            whole,
            closes,
            start,
            hold,
            stop,
            ring,
            cracks,
            sites,
            looks,
            screen_at,
            screen_mat,
            screen_steps,
            fx,
            sounds,
        })
    }

    /// As the others see it.
    pub fn defuser(&self) -> (&Model, &Coat) {
        (&self.theirs, &self.coat)
    }

    pub fn sites(&self, map: &str) -> Vec<BombSite> {
        let here = self.sites.iter().filter(|s| s.map == map);
        here.cloned().collect()
    }
}

pub struct SpikeView {
    pub look: Arc<SpikeLook>,
    pi: Painter,
    fx: Particles,
    in_hands: Particles,
    hands_pose: HandsPose,
    shown: bool,
    sounding: bool,
    red: bool,
    pos: Vec3,
    yaw: f32,
    state: SpikeState,
    left: f32,
    defused: f32,
    idle: f32,
    pulse: f32,
    every: f32,
    since_end: f32,
    beeps: i32,
    stage: Option<usize>,
    holder: i32,
    long_beep: bool,
    /// The effect of the last one.
    beep: String,
    /// Of this frame, in the world.
    bones: Vec<Matrix>,
    skin: Vec<Matrix>,
    ground: Matrix,
}

fn scaled() -> Matrix {
    let mut m = IDENTITY;
    (m[0], m[5], m[10]) = (SCALE, SCALE, SCALE);
    m
}

impl SpikeView {
    pub fn new(painting: &Arc<Painting>, look: Arc<SpikeLook>) -> Self {
        let mut fx = Particles::default();
        fx.prepare(&look.fx, &look.coat);
        Self {
            look,
            pi: Painter::new(painting),
            fx,
            in_hands: Particles::default(),
            hands_pose: HandsPose::default(),
            bones: Vec::new(),
            skin: Vec::new(),
            ground: IDENTITY,
            shown: false,
            sounding: false,
            red: false,
            pos: Vec3::default(),
            yaw: 0.0,
            state: SpikeState::Planted,
            left: 0.0,
            defused: 0.0,
            idle: 0.0,
            pulse: 0.0,
            every: 1.0,
            since_end: 0.0,
            beeps: 0,
            stage: None,
            holder: Spike::NOBODY,
            long_beep: false,
            beep: String::new(),
        }
    }

    /// Everything from the start.
    fn again(&mut self) {
        self.fx.clear();
        self.in_hands.clear();
        self.state = SpikeState::Planted;
        (self.idle, self.pulse) = (0.0, 0.0);
        (self.since_end, self.defused) = (0.0, 0.0);
        self.every = 1.0;
        self.beeps = 0;
        self.stage = None;
        self.holder = Spike::NOBODY;
        (self.long_beep, self.red) = (false, false);
        self.beep.clear();
    }

    fn turn_off(&mut self) {
        if let Some(k) = self.stage {
            self.fx.turn_off(STAGES[k].1);
        }
        if !self.beep.is_empty() {
            self.fx.turn_off(&self.beep);
        }
    }

    fn quiet(&mut self, sound: &mut dyn Speaker) {
        if !replace(&mut self.sounding, false) {
            return;
        }
        for k in (STAGE_1..=CHARGE).chain([LONG_BEEP]) {
            sound.stop(&self.look.sounds[k].event);
        }
    }

    fn effect(&mut self, action: &str) {
        let d = &self.look;
        self.fx.bind(&d.fx, &d.coat, action, false, [0.0; 3]);
    }

    /// Only the model: the editor.
    pub fn show(&mut self, at: &SpikeSpot) {
        if !self.shown || self.state != SpikeState::Planted || self.beeps != 0 {
            self.again();
        }
        self.shown = true;
        self.pos = at.pos;
        self.yaw = at.yaw;
    }

    /// The explosion did; the middle of each one.
    pub fn kills(&mut self, sound: &mut dyn Speaker, ear: &Ear, bots: &[Vec3]) {
        if bots.is_empty() {
            return;
        }
        let d = &self.look;
        for &at in bots {
            let place = at_place(at);
            self.fx.release(&d.fx, &d.coat, "kills", &place, -1, false);
        }
        let s = &d.sounds[KILLS_BOT];
        let (dist, side) = (ear.distance(self.pos), (ear.side)(self.pos));
        sound.play_distant(&s.event, &s.curves, dist, side, &Muffle::default());
    }

    pub fn kills_player(&mut self, sound: &mut dyn Speaker) {
        self.effect("killed");
        sound.play(&self.look.sounds[KILLS_PLAYER].event, 0.0, false);
    }

    /// Once per frame. `runs`: false while its time stands still (countdown and menus), when it makes no sound.
    pub fn update(
        &mut self,
        spike: Option<&Spike>,
        runs: bool,
        sound: &mut dyn Speaker,
        ear: &Ear,
    ) {
        let Some(s) = spike else {
            if replace(&mut self.shown, false) {
                self.quiet(sound);
                self.again();
            }
            return;
        };
        let look = self.look.clone();
        let sounds = &look.sounds;
        let planted = s.state() == SpikeState::Planted;
        // another round
        let back = self.state != SpikeState::Planted && planted;
        if !self.shown || s.left() > self.left + 0.01 || back {
            self.quiet(sound);
            for k in [EXPLOSION, RING] {
                sound.stop(&sounds[k].event);
            }
            self.again();
            self.stage = STAGES.iter().rposition(|k| s.elapsed() > k.0 + 1.0);
            // what charges it goes on for as long as it takes; the light of when it turns on does not
            if let Some(k) = self.stage.filter(|k| *k > 0) {
                self.effect(STAGES[k].1);
            }
        }
        self.shown = true;
        self.pos = s.pos();
        self.yaw = s.yaw();
        self.left = s.left();
        if runs {
            let now = s.progress() / Spike::DEFUSE;
            self.defused = now.max(self.defused - ear.dt * LETS_GO);
        }
        self.red = s.holder() != Spike::NOBODY;
        self.every = Spike::EVERY[s.pace()];
        let (dist, side) = (ear.distance(self.pos), (ear.side)(self.pos));
        let once = |sound: &mut dyn Speaker, which: usize| {
            let s = &sounds[which];
            sound.play_distant(&s.event, &s.curves, dist, side, &Muffle::default());
        };
        let followed = |sound: &mut dyn Speaker, which: usize, from: f32| {
            let s = &sounds[which];
            sound.play_followed(&s.event, &s.curves, dist, side, from, 0);
        };
        if !runs || s.state() == SpikeState::Defused {
            self.quiet(sound);
        } else if planted && s.beeps() > 0 && !replace(&mut self.sounding, true) {
            // they are all of a single sound, which starts when it is planted
            for k in STAGE_1..=CHARGE {
                followed(sound, k, s.elapsed());
            }
            if self.long_beep {
                followed(sound, LONG_BEEP, Spike::LONG_BEEP - self.left);
            }
        }
        if self.sounding {
            for k in (STAGE_1..=CHARGE).chain([LONG_BEEP]) {
                let s = &sounds[k];
                sound.follow(&s.event, &s.curves, dist, side, 0);
            }
        }
        if !runs {
            return;
        }
        if planted {
            let before = self.stage;
            let next = |k: Option<usize>| k.map_or(0, |k| k + 1);
            while STAGES
                .get(next(self.stage))
                .is_some_and(|k| s.elapsed() >= k.0)
            {
                self.stage = Some(next(self.stage));
            }
            if self.stage != before
                && let Some(now) = self.stage
            {
                if let Some(k) = before {
                    self.fx.turn_off(STAGES[k].1);
                }
                self.effect(STAGES[now].1);
            }
            if s.beeps() != replace(&mut self.beeps, s.beeps()) {
                once(sound, BEEP);
                if !self.beep.is_empty() {
                    self.fx.turn_off(&self.beep);
                }
                let color = if self.red { "beepred" } else { "beep" };
                self.beep = format!("{color}.{}", s.pace());
                let d = &self.look;
                self.fx.bind(&d.fx, &d.coat, &self.beep, false, [0.0; 3]);
            }
            if self.left <= Spike::LONG_BEEP && !replace(&mut self.long_beep, true) {
                followed(sound, LONG_BEEP, 0.0);
            }
        }
        let holder = s.holder();
        if holder != replace(&mut self.holder, holder) && holder != Spike::NOBODY && planted {
            once(sound, DEFUSE_START);
        }
        if s.state() == replace(&mut self.state, s.state()) {
            return;
        }
        self.turn_off();
        match self.state {
            SpikeState::Planted => {}
            SpikeState::Defused => {
                self.effect("defused");
                once(sound, SHUT_DOWN);
            }
            SpikeState::Exploded => {
                sound.stop(&sounds[LONG_BEEP].event);
                self.effect("explosion");
                once(sound, EXPLOSION);
                // the ring is heard from the edge of the explosion, which comes to whoever hears it
                followed(sound, RING, 0.0);
                let ring = &sounds[RING];
                let dist = (dist - s.blast()).max(0.0);
                sound.follow(&ring.event, &ring.curves, dist, side, 0);
            }
        }
    }

    /// The states of its animation: opens when planted, turns to each half of the defuse as it goes and closes at the end.
    fn pose(&self) -> Vec<Bone> {
        let d = &*self.look;
        let m = &d.planted;
        // a clip leaves out the bones that stay as in the model: over another one, those have to go back
        let over = |c: &BotClip, weight: f32, pose: &mut [Bone]| {
            let mut whole = m.base.clone();
            play(m, c, self.idle, true, 1.0, &mut whole);
            for (to, whole) in pose.iter_mut().zip(&whole) {
                *to = to.mix(whole, weight);
            }
        };
        let mut r = m.base.clone();
        if self.state == SpikeState::Defused {
            play(m, &d.closes, self.since_end, false, 1.0, &mut r);
            return r;
        }
        let opened = Spike::FUSE - self.left;
        if self.left > 0.0 && opened < d.opens.dur && self.defused <= 0.0 {
            play(m, &d.opens, opened, false, 1.0, &mut r);
        } else if self.defused < 0.5 {
            play(m, &d.idle, self.idle, true, 1.0, &mut r);
            if self.defused > 0.0 {
                over(&d.half, self.defused * 2.0, &mut r);
            }
        } else {
            play(m, &d.half, self.idle, true, 1.0, &mut r);
            over(&d.whole, self.defused * 2.0 - 1.0, &mut r);
        }
        play(m, &d.pulse, self.pulse, true, 1.0, &mut r);
        r
    }

    /// First, before the glass of the map.
    pub fn draw_solid(&mut self, v: &mut Renderer, f: &Frame) {
        if !self.shown {
            return;
        }
        let look = self.look.clone();
        f.begin(v, &mut self.pi, f.cam, 0.0);
        self.pi.originals.mark = 0;
        self.idle += f.dt;
        self.pulse += f.dt * FULL_TURN / self.every;
        self.since_end = if self.state == SpikeState::Planted {
            0.0
        } else {
            self.since_end + f.dt
        };
        let m = &look.planted;
        let (c, s, p) = (self.yaw.cos(), self.yaw.sin(), self.pos);
        #[rustfmt::skip]
        let ground = [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, p.x, p.y, p.z, 1.0];
        self.ground = ground;
        let world = times(&scaled(), &ground);
        let places = placed(m, &self.pose());
        self.bones = places.iter().map(|g| times(g, &world)).collect();
        self.skin = (m.inverse.iter().zip(&self.bones))
            .map(|(i, g)| times(i, g))
            .collect();
        self.draw_model(v, &look, false);
    }

    fn draw_model(&mut self, v: &mut Renderer, d: &SpikeLook, translucent: bool) {
        // nothing is left of it after the explosion
        if self.state == SpikeState::Exploded {
            return;
        }
        let swap = match self.state {
            SpikeState::Defused => &d.looks[2],
            _ if self.red => &d.looks[1],
            _ => &d.looks[0],
        };
        let parts = Parts {
            translucent,
            swap: Some(swap),
            ..Default::default()
        };
        let world = times(&scaled(), &self.ground);
        self.pi
            .draw(v, &d.planted, &self.skin, &d.coat, &world, parts);
        if !translucent {
            return;
        }
        for mark in [&d.cracks, &d.ring] {
            if let Some(m) = &mark.model {
                let at = times(&mark.at.matrix(), &self.ground);
                let parts = Parts {
                    translucent,
                    ..Default::default()
                };
                self.pi.draw(v, m, &[at], &d.coat, &at, parts);
            }
        }
    }

    /// Then its lights and effects.
    pub fn draw(&mut self, v: &mut Renderer, f: &Frame) {
        if !self.shown || self.bones.is_empty() {
            return;
        }
        let look = self.look.clone();
        f.begin(v, &mut self.pi, f.cam, 0.0);
        self.pi.originals.mark = 0;
        let m = &look.planted;
        let eye = eye_of(f.cam);
        let (ground, bones) = (self.ground, &self.bones);
        let find = |point: &str| {
            if point == "Eyes" {
                return Some(times(&at_place(vec3(EYES, 0.0, 0.0)), &eye));
            }
            let bone = if point == "Ground" {
                None
            } else {
                m.bone(point)
            };
            Some(bone.map_or(ground, |b| bones[b]))
        };
        self.fx.step(f.dt, 0, &find, &eye);
        show_behind(v, &mut self.pi);
        self.draw_model(v, &look, true);
        let pi = &mut self.pi;
        self.fx.warm(v, pi);
        self.fx.draw(v, pi, f.cam, &[], &mut |_, _, _| {});
        hide_behind(pi);
    }

    /// How long letting go of it takes.
    pub const LEAVES: f32 = 0.2;

    /// The hands of the player on it. `t`: seconds since it began; `leaves`: seconds since it let go. `progress`: of the defuse.
    pub fn draw_hands(
        &mut self,
        v: &mut Renderer,
        f: &Frame,
        hands: &Arc<Hands>,
        t: f32,
        leaves: Option<f32>,
        progress: f32,
    ) {
        let look = self.look.clone();
        let d = &*look;
        let pi = &mut self.pi;
        f.begin_hands(v, pi);
        let m = &d.arms;
        let mut pose = m.base.clone();
        match leaves {
            Some(leaves) => play(m, &d.stop, leaves, false, 1.0, &mut pose),
            None if t < d.start.dur => play(m, &d.start, t, false, 1.0, &mut pose),
            None => play(m, &d.hold, t - d.start.dur, true, 1.0, &mut pose),
        }
        let arms = placed(m, &pose);
        // held as any weapon: see `Weapon::draw`
        let hand = m.bone("R_WeaponMaster").or_else(|| m.bone("R_WeaponPoint"));
        let Some(hand) = hand else { return };
        let mut socket = arms[hand];
        for line in socket.chunks_exact_mut(4).take(3) {
            let [x, y, z] = [line[0], line[1], line[2]];
            let e = 1.0 / (x * x + y * y + z * z).sqrt().max(1e-3);
            line[..3].iter_mut().for_each(|x| *x *= e);
        }
        let body = f.body();
        let device = times(&times(&in_socket(), &socket), &body);
        let g = self.hands_pose.of(hands, m, &arms, &body, f.dt);
        let of_hands = skinned(&hands.model, g, &body);
        let mine = &d.mine;
        let of_device = skinned(mine, &placed(mine, &mine.base), &device);
        let of_screen = times(&d.screen_at.matrix(), &device);
        if let Some(last) = d.screen_steps.len().checked_sub(1)
            && let Some(p) = d.coat.paint(d.screen_mat)
        {
            let at = (progress / Spike::DEFUSE).max(0.0) * last as f32;
            let now = &d.screen_steps[last.min(at as usize)];
            p.change(&pi.painting.kit, 0, Some(now));
        }
        if leaves.is_none() && !self.in_hands.has("defusing") {
            self.in_hands
                .bind(&d.fx, &d.coat, "defusing", false, [0.0; 3]);
        }
        if leaves.is_some() {
            self.in_hands.turn_off("defusing");
        }
        let eye = eye_of(f.cam);
        self.in_hands.step(f.dt, 0, &|_| Some(device), &eye);
        for translucent in [false, true] {
            if translucent {
                show_behind(v, pi);
            }
            let parts = Parts {
                translucent,
                ..Default::default()
            };
            pi.originals.mark = MARK_HANDS;
            pi.draw(v, &hands.model, &of_hands, &hands.coat, &body, parts);
            pi.originals.mark = MARK_WEAPON;
            pi.draw(v, mine, &of_device, &d.coat, &device, parts);
            if let Some(s) = &d.screen {
                pi.draw(v, s, &[of_screen], &d.coat, &of_screen, parts);
            }
        }
        self.in_hands.draw(v, pi, f.cam, &[], &mut |_, _, _| {});
        hide_behind(pi);
    }

    pub fn lower_hands(&mut self) {
        self.in_hands.clear();
    }
}
