//! Weapons shown in the player's hands on a small stage of their own, at any moment of what a skin does. The game itself runs there with the
//! script `gun`, so that what is seen here is what players will see. The page Weapons and the AI tools use it.

use super::skin::{self, Skin};
use crate::doc::Doc;
use crate::editor::stage::Back;
use crate::look::{Environment, Tone};
use crate::play::Play;
use crate::player::Input;
use crate::render::View;
use crate::scene::{Material, Object, Rgb, Scene, Shape};
use crate::world::STEP;
use glam::Quat;
use serde_json::{Value, json};

/// What is in the hands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub weapon: String,
    /// A skin, or the number of a finish.
    pub skin: String,
    /// Empty for none.
    pub charm: String,
}

pub struct Show {
    pub held: Held,
    pub back: Back,
    pub moment: String,
    /// Seconds since the moment began.
    pub clock: f32,
    /// Goes up whenever something moves.
    pub changes: u64,
    scene: Scene,
    play: Play,
}

/// So that two of them never look the same.
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 32);

fn stage(back: Back) -> Scene {
    let mut s = Scene { name: "Weapons".into(), spawn: [0.0, 0.05, 0.0], ..Default::default() };
    let (floor, wall) = match back {
        Back::Studio => (0x4a4d52, 0x3a3d42),
        Back::Night => (0x3c4250, 0x2c3140),
        Back::Day => (0x8c918f, 0x9aa3a8),
    };
    let block = |id: u32, name: &str, tint: u32, size: [f32; 3], position: [f32; 3]| Object { id, name: name.into(), shape: Shape::Box, material: Material::Plaster, tint: Some(Rgb::hex(tint)), size, position, locked: true, ..Default::default() };
    s.objects = vec![block(1, "Floor", floor, [80.0, 1.0, 80.0], [0.0, -0.5, 0.0]), block(2, "Wall", wall, [80.0, 14.0, 0.5], [0.0, 6.0, -12.0])];
    let usual = Environment { haze: 0.0, mist_density: 0.0, dust: 0.0, adapt: 0.0, weathering: 0.0, bloom: 0.16, tone: Tone::Film, sun_softness: 2.0, ..Default::default() };
    s.environment = match back {
        Back::Studio => Environment {
            sky_strength: 0.9, sky_top: Rgb::hex(0x8a93a0), sky_horizon: Rgb::hex(0x6c7480), sky_ground: Rgb::hex(0x3c3f46),
            sun_strength: 3.0, sun_color: Rgb::hex(0xfff1e0), sun_turn: 205.0, sun_height: 40.0, ambient_strength: 0.9, vignette: 0.2, ..usual
        },
        Back::Night => Environment {
            sky_strength: 0.4, sky_top: Rgb::hex(0x0a1024), sky_horizon: Rgb::hex(0x24304e), sky_ground: Rgb::hex(0x0b0e18), stars: 0.7,
            sun_strength: 0.6, sun_color: Rgb::hex(0xa8c0ff), sun_turn: 205.0, sun_height: 40.0, ambient_strength: 0.5, vignette: 0.3, ..usual
        },
        Back::Day => Environment {
            sky_strength: 1.0, sky_top: Rgb::hex(0x4f8fd8), sky_horizon: Rgb::hex(0xbfdcf2), sky_ground: Rgb::hex(0x9a9a92), clouds: 0.4,
            sun_strength: 3.4, sun_color: Rgb::hex(0xfff0d8), sun_turn: 205.0, sun_height: 42.0, ambient_strength: 0.8, vignette: 0.1, ..usual
        },
    };
    s
}

impl Show {
    /// The change `weapons` for what is shown.
    fn op(held: &Held, seconds: f32) -> Value {
        let mut one = json!({ "name": held.weapon, "reload": seconds });
        match held.skin.parse::<u32>() {
            Ok(f) => one["finish"] = json!(f),
            Err(_) => one["skin"] = json!(held.skin),
        }
        json!({ "op": "weapons", "list": [one], "charm": held.charm, "endless": true, "banner": "none" })
    }

    pub fn new(doc: &mut Doc, held: Held, moment: &str, back: Back) -> Result<Self, String> {
        let skin = doc.skins.get(&held.skin).filter(|_| held.skin.parse::<u32>().is_err());
        let op = Self::op(&held, skin.as_ref().map_or(2.3, |s| skin::length(s, "reload")));
        doc.load_for(std::slice::from_ref(&op))?;
        let mut scene = stage(back);
        super::change(&mut scene, &op, &doc.library)?;
        let play = Self::start(doc, &scene, moment);
        Ok(Self { held, back, moment: moment.into(), clock: 0.0, changes: NEXT.fetch_add(1 << 32, std::sync::atomic::Ordering::Relaxed), scene, play })
    }

    fn start(doc: &Doc, scene: &Scene, moment: &str) -> Play {
        let mut play = Play::after(Default::default(), scene, doc.library.clone(), &doc.scripts());
        // Taking it out is what every game begins with. For the others it is there already.
        if moment != "draw" {
            for _ in 0..3 {
                play.update(STEP, Input::default());
            }
            play.send("try_moment", moment);
        }
        play.game_mut().world.sounds.clear();
        play
    }

    /// The moments of the skin have changed, and nothing about how it looks.
    pub fn retune(&mut self, doc: &Doc, skin: &Skin) {
        for o in &mut self.scene.objects {
            if let Some(w) = o.data.get_mut("weapons") {
                w[0]["show"] = skin::for_script(skin);
                w[0]["reload"] = json!(skin::length(skin, "reload"));
            }
        }
        self.begin(doc, &self.moment.clone(), self.clock);
    }

    /// Parts of the skin that turn or float all the time stand still from the next moment on.
    pub fn keep_still(&mut self) {
        for p in self.scene.objects.iter_mut().filter_map(|o| o.data.get_mut("weapons")).filter_map(|w| w.get_mut(0)?.get_mut("pieces")?.as_array_mut()).flatten() {
            (p["spin"], p["hover"]) = (json!(0), json!(0));
        }
    }

    /// Show this moment from its start, and go on to this second of it.
    pub fn begin(&mut self, doc: &Doc, moment: &str, at: f32) {
        self.play = Self::start(doc, &self.scene, moment);
        (self.moment, self.clock) = (moment.into(), 0.0);
        self.go_on(at);
    }

    /// Gives back what can be heard on the way there.
    pub fn go_to(&mut self, doc: &Doc, at: f32) -> Vec<(String, f32)> {
        if at < self.clock {
            self.begin(doc, &self.moment.clone(), at);
            return vec![];
        }
        self.go_on(at - self.clock)
    }

    /// Time goes on. Gives back what can be heard meanwhile.
    pub fn go_on(&mut self, seconds: f32) -> Vec<(String, f32)> {
        let mut left = seconds.clamp(0.0, 30.0);
        while left > 1e-5 {
            let dt = left.min(STEP * 4.0);
            self.play.update(dt, Input::default());
            left -= dt;
        }
        self.clock += seconds.max(0.0);
        self.changes += 1;
        std::mem::take(&mut self.play.game_mut().world.sounds).into_iter().filter(|s| matches!(s.how, crate::world::How::Once)).map(|s| (s.name, s.volume)).collect()
    }

    /// Holds an action, such as `secondary` to aim, until the next moment begins.
    pub fn press(&mut self, action: &str) {
        let key = match action { "secondary" => "mouse2", other => other };
        self.play.game_mut().world.input.press(key, true);
    }
    /// The moment once more from its start, and everything else goes on.
    pub fn again(&mut self, moment: &str) {
        self.play.send("try_moment", moment);
        self.clock = 0.0;
        self.play.game_mut().world.sounds.clear();
    }
    pub fn play(&self) -> &Play {
        &self.play
    }
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    pub fn effects(&self) -> Vec<crate::vfx::draw::Item> {
        self.play.effects()
    }
    /// What the player sees, moved to the right and up by parts of the height of the picture, and `closer` above 1 for details.
    pub fn view(&self, beside: f32, above: f32, closer: f32) -> View {
        let v = self.play.view();
        let fov = 2.0 * ((v.fov * 0.5).tan() / closer.max(0.2)).atan();
        let wide = 2.0 * (fov * 0.5).tan();
        // Details are where the weapon is: below the middle and to the right.
        let to = (1.0 - 1.0 / closer.max(1.0)) * 0.45;
        let (yaw, pitch) = ((beside * wide).atan() - to * 0.5, -(above * wide).atan() - to);
        View { rot: v.rot * Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch), fov, ..v }
    }
    /// The same hands seen from somewhere else: so many degrees to the right of the player's eye and above it, looking at what is held.
    pub fn around(&self, to_right: f32, above: f32, closer: f32) -> View {
        let v = self.play.view();
        let middle = v.eye + v.rot * glam::vec3(0.05, -0.1, -0.42);
        let rot = v.rot * Quat::from_rotation_y(to_right.to_radians()) * Quat::from_rotation_x(-above.to_radians());
        View { eye: middle + rot * glam::Vec3::Z * 0.8 / closer.max(0.2), rot, fov: 50f32.to_radians(), ..v }
    }
    /// What goes wrong in it, such as an effect that doesn't exist.
    pub fn problems(&self) -> Vec<String> {
        let g = self.play.game();
        g.log.lines.iter().map(|l| l.1.clone()).filter(|t| t.contains("error")).collect()
    }
}
