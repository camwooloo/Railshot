//! A small photo studio for one model: a round floor, soft light and a camera that turns around it.

use crate::doc::Doc;
use crate::look::{Environment, Tone};
use crate::render::View;
use crate::motion::{give, make::Made};
use crate::rig::{Face, Figure, Going, Motion, Rig};
use crate::scene::{Light, Material, Object, Rgb, Scene, Shape};
use crate::world::STEP;
use glam::{Mat4, Quat, Vec3, vec3};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Revisions of the stage are never those of a scene.
const OWN: u64 = 1 << 63;
const FOV: f32 = 30.0;

/// Where the camera looks, as parts of the height of the model: how high, and how much of it is seen.
#[derive(Clone, Copy, PartialEq)]
pub struct Shot {
    pub at: f32,
    pub tall: f32,
}
pub const WHOLE: Shot = Shot { at: 0.49, tall: 1.34 };
/// The same with room for the buttons below it.
pub const OPEN: Shot = Shot { at: 0.42, tall: 1.56 };

/// What is around an effect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Back {
    #[default]
    Studio,
    Night,
    Day,
}

pub struct Stage {
    pub scene: Scene,
    pub revision: u64,
    model: String,
    dark: bool,
    assets: u64,
    /// The animation that plays instead of standing.
    pub clip: Option<String>,
    /// The face that it makes.
    pub face: Option<u8>,
    motion: Motion,
    late: f32,
    /// Where the key light stands, in degrees around the model.
    pub sun: f32,
    /// Turn slowly by itself, until somebody takes hold of it.
    pub turning: bool,
    /// Light from all sides, for what is looked at from behind too.
    pub even: bool,
    size: Vec3,
    /// How far to the right of the middle the model is seen, as a part of the height of the picture.
    pub beside: f32,
    /// How far above the middle, in the same way.
    pub above: f32,
    /// The height and the radius that the camera shows of an effect.
    framed: (f32, f32),
    now: Camera,
    goal: Camera,
    /// Where the joints of the model should be. Left out, they are as it was made.
    pub joints: BTreeMap<String, f32>,
    /// Where they are, on their way there.
    bent: Vec<f32>,
    /// They have moved since the last picture.
    stirred: bool,
    /// What plays on it right now.
    pub effects: Vec<crate::vfx::draw::Item>,
    /// A weapon in the player's hands, in place of everything else.
    pub hands: Option<crate::arms::show::Show>,
    /// How much nearer that is than in a game.
    pub near: f32,
    pub trial: Option<Trial>,
}

/// A motion that is being looked at. The figure goes its way over a floor with a line for every metre, and the camera goes along.
pub struct Trial {
    rig: Arc<Rig>,
    clip: usize,
    path: Vec<Vec3>,
    speed: f32,
    pub seconds: f32,
    pub repeats: bool,
    pub time: f32,
    pub playing: bool,
    pub pace: f32,
    /// How often it has gone round.
    rounds: u32,
    /// Where the lines of the floor are laid out from.
    laid: Vec3,
}
impl Trial {
    /// Where the figure is, and how it is turned.
    fn place(&self) -> (Vec3, f32) {
        if self.path.len() > 1 {
            let x = (self.time / self.seconds).clamp(0.0, 1.0) * (self.path.len() - 1) as f32;
            let p = self.path[x as usize].lerp(self.path[(x as usize + 1).min(self.path.len() - 1)], x.fract());
            return (vec3(p.x, 0.0, p.y), p.z);
        }
        (Vec3::Z * self.speed * (self.time + self.rounds as f32 * self.seconds), 0.0)
    }
}
/// Lines on the floor to each side.
const LINES: i32 = 14;

#[derive(Clone, Copy)]
struct Camera {
    yaw: f32,
    pitch: f32,
    far: f32,
    at: Vec3,
}

impl Camera {
    fn view(&self, beside: f32, above: f32) -> View {
        let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch);
        let eye = self.at + rot * vec3(beside * -2.0 * (FOV.to_radians() * 0.5).tan(), 0.0, 1.0) * self.far;
        // Looking a little lower leaves what stands there higher in the picture.
        let rot = rot * Quat::from_rotation_x(-(above * 2.0 * (FOV.to_radians() * 0.5).tan()).atan());
        View { eye: eye.with_y(eye.y.max(0.03)), rot, fov: FOV.to_radians() }
    }
}

impl Default for Stage {
    fn default() -> Self {
        let camera = Camera { yaw: 0.35, pitch: -0.08, far: 4.0, at: Vec3::Y };
        Self {
            scene: Scene::default(),
            revision: OWN,
            model: String::new(),
            dark: false,
            assets: 0,
            clip: None,
            face: None,
            motion: Motion::default(),
            late: 0.0,
            sun: 40.0,
            turning: false,
            even: false,
            size: Vec3::ONE,
            beside: 0.0,
            above: 0.0,
            framed: (0.0, 0.0),
            now: camera,
            goal: camera,
            joints: BTreeMap::new(),
            bent: vec![],
            stirred: false,
            effects: vec![],
            hands: None,
            near: 1.0,
            trial: None,
        }
    }
}

impl Stage {
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Look at a motion on a figure. One that is already played goes on from where it is.
    pub fn show_motion(&mut self, doc: &mut Doc, model: &str, made: &Made, dark: bool) -> Result<(), String> {
        let old = self.trial.take();
        self.show(doc, model, dark)?;
        let m = &doc.library.models[doc.library.find(model).ok_or("the model is missing")?].1;
        let rig = give::taught(m, std::iter::once(("Trial", made)))?;
        let clip = rig.find("Trial").ok_or("the motion is missing")?;
        let (seconds, speed) = (rig.clips[clip].seconds, if made.repeats { rig.clips[clip].speed } else { 0.0 });
        let path = rig.paths.get(&clip).cloned().unwrap_or_default();
        let (time, playing, pace, rounds) = old.as_ref().map_or((0.0, true, 1.0, 0), |o| (o.time.min(seconds), o.playing, o.pace, o.rounds));
        let first = old.is_none();
        self.trial = Some(Trial { rig: Arc::new(rig), clip, path, speed, seconds, repeats: made.repeats, time, playing, pace, rounds: if speed > 0.0 { rounds } else { 0 }, laid: Vec3::ZERO });
        if first {
            self.motion = Motion::default();
        }
        self.lay();
        self.follow();
        Ok(())
    }
    pub fn end_motion(&mut self) {
        if self.trial.take().is_some() {
            self.anew();
            (self.goal.at, self.now.at) = (Vec3::Y * self.goal.at.y, Vec3::Y * self.now.at.y);
        }
    }
    /// Go to a moment of the motion.
    pub fn seek(&mut self, time: f32) {
        if let Some(t) = &mut self.trial {
            t.time = time.clamp(0.0, t.seconds);
        }
        self.follow();
    }
    /// A floor with lines around the figure.
    fn lay(&mut self) {
        let Some(t) = &mut self.trial else { return };
        let (at, k) = (t.place().0, self.size.y / 1.75);
        // Every fifth line has another colour, so they are moved by five.
        let step = k.max(0.2).log2().round().exp2();
        t.laid = (at / (5.0 * step)).round() * 5.0 * step;
        let long = LINES as f32 * 2.0 * step;
        let floor = Object { id: 2, name: "Floor".into(), shape: Shape::Box, material: Material::Plain, tint: Some(Rgb::hex(if self.dark { 0x4a494b } else { 0xe9e6e2 })), size: [long * 3.0, 0.1, long * 3.0], position: (t.laid - Vec3::Y * 0.05).to_array(), ..Default::default() };
        let mut all: Vec<Object> = self.scene.objects.iter().filter(|o| o.id == 1 || o.id == 4).cloned().collect();
        all.push(floor);
        for i in -LINES..=LINES {
            for along in [false, true] {
                let (far, strong) = (i as f32 * step, i % 5 == 0);
                let wide = if strong { 0.022 } else { 0.01 } * step;
                let color = match (strong, self.dark) { (true, _) => 0xe0913c, (_, true) => 0x6b696c, _ => 0xc4c0bb };
                all.push(Object {
                    id: 100 + (i + LINES) as u32 * 2 + along as u32,
                    name: "Line".into(),
                    shape: Shape::Box,
                    material: Material::Plain,
                    tint: Some(Rgb::hex(color)),
                    size: if along { [wide, 0.004, long] } else { [long, 0.004, wide] },
                    position: (t.laid + if along { vec3(far, 0.001, 0.0) } else { vec3(0.0, 0.001, far) }).to_array(),
                    ..Default::default()
                });
            }
        }
        self.scene.objects = all;
        self.revision += 1;
    }
    /// The figure, its light and the camera are where the motion is.
    fn follow(&mut self) {
        let Some(t) = &self.trial else { return };
        let (at, turn) = t.place();
        let far = (at - t.laid).abs().max_element();
        if far > LINES as f32 * 0.4 * (self.size.y / 1.75).max(0.2) {
            self.lay();
        }
        let half = self.size.y * 0.5;
        for o in &mut self.scene.objects {
            if o.id == 1 {
                let old = (o.position, o.rotation);
                (o.position, o.rotation) = ([at.x, half, at.z], [0.0, turn.to_degrees(), 0.0]);
                if old != (o.position, o.rotation) {
                    self.revision += 1;
                }
            } else if o.id == 4 {
                let wide = self.size.x.max(self.size.z).max(half);
                let by = Quat::from_rotation_y((self.sun + 180.0).to_radians()) * vec3(0.0, self.size.y * 1.1, wide * 1.6 + 0.6);
                o.position = (at + by).to_array();
            }
        }
        for c in [&mut self.goal, &mut self.now] {
            (c.at.x, c.at.z) = (at.x, at.z);
        }
    }
    /// Look at it from this side: 0 is the front.
    pub fn from_side(&mut self, yaw: f32) {
        self.goal.yaw = yaw;
    }

    /// Put a model on the stage. Nothing is built again when it stands there already.
    pub fn show(&mut self, doc: &mut Doc, model: &str, dark: bool) -> Result<(), String> {
        let same = self.model == model && self.assets == doc.assets_revision && self.dark == dark;
        if same {
            return Ok(());
        }
        let new = std::rc::Rc::make_mut(&mut doc.library).need(&doc.root.join("models"), model)?;
        doc.assets_revision += new as u64;
        let size = doc.library.find(model).map(|i| doc.library.models[i].1.size).ok_or("the model is missing")?;
        if self.model != model {
            (self.motion, self.clip, self.face) = (Motion::default(), None, None);
            self.joints.clear();
            self.bent.clear();
        }
        (self.model, self.dark, self.assets, self.size) = (model.into(), dark, doc.assets_revision, size);
        self.effects.clear();
        self.build();
        Ok(())
    }

    /// Everything that stands here, and the light on it.
    pub fn build(&mut self) {
        let size = self.size;
        let wide = size.x.max(size.z).max(size.y * 0.5);
        let back = Rgb::hex(if self.dark { 0x403f40 } else { 0xcfccc8 });
        let model = Object { id: 1, name: "Model".into(), shape: Shape::Model, model: Some(self.model.clone()), size: size.to_array(), position: [0.0, size.y * 0.5, 0.0], ..Default::default() };
        let step = (wide * 0.03).clamp(0.02, 0.3);
        // Around the disc there is only the backdrop, without a horizon.
        let disc = Object {
            id: 2,
            name: "Disc".into(),
            shape: Shape::Cylinder,
            material: Material::Plain,
            tint: Some(Rgb::hex(if self.dark { 0x565456 } else { 0xf4f2ef })),
            size: [wide * 1.45, step, wide * 1.45],
            position: [0.0, step * -0.5, 0.0],
            ..Default::default()
        };
        // A warm light from behind, as in the pictures of the program.
        let rim = Object {
            id: 4,
            name: "Rim".into(),
            shape: Shape::None,
            position: (Quat::from_rotation_y((self.sun + 180.0).to_radians()) * Vec3::new(0.0, size.y * 1.1, wide * 1.6 + 0.6)).to_array(),
            light: Some(Light { color: Rgb::hex(0xffb27a), intensity: 0.9 * wide.max(0.5).powi(2), range: wide * 6.0 + 3.0, bounce: false, ..Default::default() }),
            ..Default::default()
        };
        self.scene.objects = vec![model, disc, rim];
        self.scene.environment = Environment {
            sky_strength: if self.dark { 0.9 } else { 0.95 },
            sky_top: back,
            sky_horizon: back,
            sky_ground: back,
            sun_strength: if self.dark { 3.2 } else { 2.8 },
            sun_color: Rgb::hex(0xfff3e6),
            sun_turn: self.sun + 180.0,
            sun_height: 42.0,
            sun_softness: 2.0,
            haze: 0.0,
            mist_density: 0.0,
            dust: 0.0,
            adapt: 0.0,
            weathering: 0.0,
            ambient: Rgb::hex(0xfff8f0),
            ambient_strength: if self.even { if self.dark { 1.1 } else { 0.35 } } else { 0.0 },
            figure_light: if self.dark { 0.6 } else { 0.4 },
            tone: Tone::Neutral,
            vignette: if self.dark { 0.35 } else { 0.1 },
            bloom: 0.12,
            ..Default::default()
        };
        self.revision += 1;
    }

    /// Show a weapon in the player's hands.
    pub fn present(&mut self, show: crate::arms::show::Show) {
        self.scene = show.scene().clone();
        self.model.clear();
        self.hands = Some(show);
        self.revision += 1;
    }
    /// What comes next gets a fresh view.
    pub fn anew(&mut self) {
        self.model.clear();
    }
    /// Make room for an effect of this size, on a round floor. `flying` leaves room for its way around.
    pub fn show_effect(&mut self, e: &crate::vfx::Effect, back: Back, flying: bool) {
        let (high, mut radius) = e.frame();
        if flying {
            radius = (radius + crate::vfx::tools::ROUND) * 0.8;
        }
        // A taller list of layers leaves less room.
        let key = format!("effect {} {flying} {:.0}", back as u8, self.above * 40.0);
        let near = |a: f32, b: f32| (a - b).abs() < 0.3 * b.abs().max(0.05);
        // Small changes don't move the camera.
        if self.model == key && near(self.framed.1, radius) && (self.framed.0 - high).abs() < radius * 0.3 {
            return;
        }
        self.framed = (high, radius);
        let top = high + radius;
        (self.motion, self.clip, self.face, self.turning) = (Motion::default(), None, None, false);
        (self.model, self.assets) = (key, 0);
        // The camera frames a box that the effect fits into.
        self.size = vec3(radius * 1.4, top, radius * 1.4);
        let wide = radius.max(e.height) * if back == Back::Studio { 5.0 } else { 400.0 };
        let floor = Object {
            id: 2,
            name: "Floor".into(),
            shape: Shape::Cylinder,
            material: if back == Back::Studio { Material::Plaster } else { Material::Flagstone },
            tint: Some(Rgb::hex(if back == Back::Studio { 0x4c4b4f } else { 0x75726b })),
            size: [wide.min(300.0), 0.1, wide.min(300.0)],
            position: [0.0, -0.05, 0.0],
            ..Default::default()
        };
        self.scene.objects = vec![floor];
        let dark = Rgb::hex(0x2b2a2e);
        let usual = Environment { haze: 0.0, mist_density: 0.0, dust: 0.0, adapt: 0.0, weathering: 0.0, bloom: 0.18, tone: Tone::Film, ..Default::default() };
        self.scene.environment = match back {
            Back::Studio => Environment {
                sky_strength: 0.8, sky_top: dark, sky_horizon: dark, sky_ground: dark,
                sun_strength: 1.8, sun_color: Rgb::hex(0xfff3e6), sun_turn: 220.0, sun_height: 50.0, sun_softness: 2.0, ambient_strength: 0.35, vignette: 0.25, ..usual
            },
            Back::Night => Environment {
                sky_strength: 0.35, sky_top: Rgb::hex(0x0a1024), sky_horizon: Rgb::hex(0x1b2440), sky_ground: Rgb::hex(0x0b0e18), stars: 0.7,
                sun_strength: 0.35, sun_color: Rgb::hex(0xa8c0ff), sun_turn: 200.0, sun_height: 40.0, ambient_strength: 0.25, vignette: 0.3, ..usual
            },
            Back::Day => Environment {
                sky_strength: 1.0, sky_top: Rgb::hex(0x4f8fd8), sky_horizon: Rgb::hex(0xbfdcf2), sky_ground: Rgb::hex(0x9a9a92), clouds: 0.4,
                sun_strength: 3.2, sun_color: Rgb::hex(0xfff0d8), sun_turn: 220.0, sun_height: 48.0, ambient_strength: 0.6, vignette: 0.1, ..usual
            },
        };
        self.revision += 1;
        (self.goal.yaw, self.goal.pitch) = (0.35, if flying { -0.3 } else { -0.16 });
        self.goal.at = Vec3::Y * high;
        self.goal.far = radius * 1.2 / (1.0 - self.above * 2.0).max(0.4) / (FOV.to_radians() * 0.5).tan();
    }

    // The camera

    fn place(&self, s: Shot) -> Camera {
        let tall = self.size.y.max(self.size.x.max(self.size.z) * if s == OPEN { 1.1 } else if s == WHOLE { 0.88 } else { 0.0 });
        let far = tall * s.tall * 0.5 / (FOV.to_radians() * 0.5).tan() + if s.tall > 1.3 { self.size.x.max(self.size.z) * 0.35 } else { 0.0 };
        Camera { at: Vec3::Y * self.size.y * s.at, far, ..self.goal }
    }
    pub fn aim(&mut self, s: Shot) {
        self.goal = self.place(s);
    }
    /// See the whole model from any side, in a part of the picture that is so wide and so tall, both measured in heights of the picture.
    pub fn fit(&mut self, wide: f32, tall: f32) {
        let round = 0.5 * self.size.x.hypot(self.size.z);
        let need = (round / wide).max((self.size.y * 0.5 + round * 0.25) / tall);
        self.goal.at = Vec3::Y * self.size.y * 0.46;
        self.goal.far = need / (FOV.to_radians() * 0.5).tan() + round * 0.6;
    }
    pub fn face_front(&mut self) {
        // A charm hangs on a weapon with its face to the side.
        let yaw = if crate::arms::charm::is(&self.model) { 1.25 } else { 0.35 };
        (self.goal.yaw, self.goal.pitch) = (yaw, self.down() - 0.01);
        // The short way round.
        self.now.yaw = self.goal.yaw + (self.now.yaw - self.goal.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    }
    /// Go there at once.
    pub fn jump(&mut self) {
        self.now = self.goal;
    }
    pub fn orbit(&mut self, right: f32, down: f32) {
        self.goal.yaw -= right;
        self.goal.pitch = (self.goal.pitch - down).clamp(-1.4, 0.25);
    }
    pub fn closer(&mut self, by: f32) {
        let tall = self.size.max_element();
        self.goal.far = (self.goal.far * (-by).exp()).clamp(tall * 0.2, tall * 12.0);
    }
    pub fn lift(&mut self, up: f32) {
        self.goal.at.y = (self.goal.at.y + up * self.goal.far).clamp(0.0, self.size.y);
    }
    pub fn view(&self) -> View {
        if let Some(s) = &self.hands {
            return s.view(self.beside, self.above, self.near);
        }
        self.now.view(self.beside, self.above)
    }
    /// Flat things are seen from above, tall ones from the front.
    fn down(&self) -> f32 {
        let flat = 1.0 - (self.size.y / self.size.x.max(self.size.z) / 0.6).min(1.0);
        -0.05 - 0.55 * flat
    }
    /// From the front, without moving the camera of the person.
    pub fn still(&self, s: Shot) -> View {
        Camera { yaw: 0.3, pitch: self.down(), ..self.place(s) }.view(0.0, 0.0)
    }
    /// The camera has arrived.
    pub fn rests(&self) -> bool {
        (self.now.yaw - self.goal.yaw).abs() + (self.now.pitch - self.goal.pitch).abs() < 0.01 && self.now.at.distance(self.goal.at) < 0.01 * self.size.y && (self.now.far / self.goal.far - 1.0).abs() < 0.01
    }

    pub fn moving(&self) -> bool {
        self.motion.playing_any() || self.stirred
    }
    /// Nothing but the studio.
    pub fn clear(&mut self, dark: bool) {
        if self.model == " " && self.dark == dark {
            return;
        }
        (self.model, self.dark, self.size) = (" ".into(), dark, Vec3::ONE);
        self.effects.clear();
        self.joints.clear();
        self.bent.clear();
        self.build();
        self.scene.objects.remove(0);
    }
    /// Where each joint is right now, in the order of the rig.
    pub fn bent(&self) -> &[f32] {
        &self.bent
    }
    /// Move the joints to their places at once.
    pub fn settle(&mut self, doc: &Doc) {
        if let Some(rig) = doc.library.find(&self.model).and_then(|i| doc.library.models[i].1.rig.as_ref()) {
            self.bent = rig.joints(&self.joints);
            self.stirred = true;
        }
    }
    /// The bones of the model where they stand on the stage.
    pub fn bones(&self, rig: &crate::rig::Rig) -> Vec<Mat4> {
        let mut pose = rig.rest.clone();
        rig.bend(&mut pose, &self.bent);
        let up = Mat4::from_translation(Vec3::Y * self.size.y * 0.5);
        rig.globals(&pose).into_iter().map(|m| up * m).collect()
    }
    pub fn step(&mut self, dt: f32, doc: &Doc) {
        if self.turning {
            self.goal.yaw += dt * 0.35;
        }
        let k = 1.0 - (-dt * 11.0).exp();
        let (n, g) = (&mut self.now, self.goal);
        n.yaw += (g.yaw - n.yaw) * k;
        n.pitch += (g.pitch - n.pitch) * k;
        n.far += (g.far - n.far) * k;
        n.at += (g.at - n.at) * k;
        if let Some(t) = &mut self.trial {
            self.late = (self.late + dt).min(0.1);
            while self.late >= STEP {
                self.late -= STEP;
                if t.playing {
                    t.time += STEP * t.pace;
                    if t.time >= t.seconds {
                        t.time = if t.repeats { t.time % t.seconds } else { 0.0 };
                        t.rounds += 1;
                        if !t.repeats {
                            self.motion = Motion::default();
                        }
                    }
                }
                let (at, turn) = t.place();
                let going = Going { scale: self.size.y / t.rig.height.max(0.01), at: at + Vec3::Y * self.size.y * 0.5, turn: Quat::from_rotation_y(turn), seed: 1, ..Default::default() };
                self.motion.face = self.face;
                self.motion.show(&t.rig, t.clip, t.time);
                self.motion.step(&t.rig, None, going);
            }
            return self.follow();
        }
        let Some(rig) = doc.library.find(&self.model).and_then(|i| doc.library.models[i].1.rig.as_ref()) else { return };
        self.stirred = false;
        if !rig.hinges.is_empty() {
            let goal = rig.joints(&self.joints);
            if self.bent.len() != goal.len() {
                (self.bent, self.stirred) = (rig.joints(&BTreeMap::new()), true);
            }
            // Quick enough to stay with the mouse, and soft enough to look like a thing with weight.
            let k = 1.0 - (-dt * 22.0).exp();
            for ((now, to), h) in self.bent.iter_mut().zip(goal).zip(&rig.hinges) {
                if *now != to {
                    let near = if h.slides { 2e-4 } else { 0.05 };
                    *now = if (*now - to).abs() < near { to } else { *now + (to - *now) * k };
                    self.stirred = true;
                }
            }
        }
        self.motion.fit(rig);
        self.motion.face = self.face;
        self.late = (self.late + dt).min(0.1);
        while self.late >= STEP {
            self.late -= STEP;
            let going = Going { scale: self.size.y / rig.height.max(0.01), at: Vec3::Y * self.size.y * 0.5, turn: Quat::IDENTITY, seed: 1, ..Default::default() };
            self.motion.step(rig, self.clip.as_deref(), going);
        }
    }
    /// How the model stands at this moment.
    pub fn figures(&self, doc: &Doc) -> HashMap<u32, (Figure, Face)> {
        let rig = self.trial.as_ref().map(|t| &t.rig).or_else(|| doc.library.find(&self.model).and_then(|i| doc.library.models[i].1.rig.as_ref()));
        let Some(rig) = rig.filter(|_| self.moving() || !self.bent.is_empty()) else { return HashMap::new() };
        // The animations may have changed since the last step, which begins anew then.
        let plays = self.motion.fits(rig) && (self.trial.is_some() || self.motion.playing_any());
        let mut pose = if plays { self.motion.pose(rig, self.late / STEP) } else { rig.rest.clone() };
        let pulled = !self.bent.is_empty() && self.bent.len() == rig.hinges.len();
        if pulled {
            rig.bend(&mut pose, &self.bent);
        }
        let face = Face { shown: self.motion.shown_face(&rig.moods), wanted: self.motion.face };
        let figure = if plays && !pulled { self.motion.figure(rig, self.late / STEP) } else { rig.figure(&pose) };
        HashMap::from([(1, (figure, face))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_motion_can_be_taken_back_while_its_figure_is_on_the_stage() {
        let root = std::env::temp_dir().join(format!("railshot-take-back-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut doc = Doc::open(&root, None).unwrap();
        let (mut stage, who) = (Stage::default(), format!("{}anime-heroine", crate::kit::PREFIX));
        let made = give::make(&root, "trial", &crate::motion::make::Recipe::plain("Vault")).unwrap();
        stage.show_motion(&mut doc, &who, &made, false).unwrap();
        for has in [Some("Vault"), None, Some("Vault"), None] {
            crate::motion::tools::hand(&mut doc, give::EVERYBODY, "Leapfrog", has).unwrap();
            stage.show_motion(&mut doc, &who, &made, false).unwrap();
            stage.figures(&doc);
            stage.step(0.05, &doc);
            assert_eq!(stage.figures(&doc).len(), 1);
        }
        std::fs::remove_dir_all(&root).ok();
    }
    #[test]
    fn a_figure_can_lose_animations_between_two_pictures() {
        let root = std::env::temp_dir().join(format!("railshot-stage-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut doc = Doc::open(&root, None).unwrap();
        let (mut stage, who) = (Stage::default(), format!("{}anime-heroine", crate::kit::PREFIX));
        let made = give::make(&root, "trial", &crate::motion::make::Recipe::plain("Vault")).unwrap();
        stage.show_motion(&mut doc, &who, &made, false).unwrap();
        stage.step(0.05, &doc);
        assert_eq!(stage.figures(&doc).len(), 1);
        // The motion goes away before the next step, and with it the last animation.
        stage.trial = None;
        assert!(stage.motion.playing_any());
        assert_eq!(stage.figures(&doc).len(), 1);
        stage.step(0.05, &doc);
        assert_eq!(stage.figures(&doc).len(), 1);
        std::fs::remove_dir_all(&root).ok();
    }
}
