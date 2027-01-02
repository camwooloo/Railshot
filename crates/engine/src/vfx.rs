//! Visual effects: fire, smoke, magic, explosions, weather around a thing, and so on.
//!
//! An effect is a file in the project's `effects` folder: a few layers, each of which throws many small pictures, trails
//! or bolts. Where a particle is follows from its number and the time alone. So nothing is kept or moved for each of
//! them, the graphics card works all of it out while drawing, and an effect can be shown at any moment of its life.
//! The table of settings below is the only list of them: the file format, the checks, the editor and the guide for AI
//! tools all come from it.

pub mod draw;
pub mod mini;
pub mod pictures;
pub mod ready;
pub mod show;
pub mod tools;

use crate::scene::Rgb;
use glam::{Quat, Vec3, vec3};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const MAX_LAYERS: usize = 12;
/// So many particles of one layer may be alive at once.
pub const MAX_ALIVE: f32 = 6000.0;
/// Steps along a trail or a bolt.
pub const PIECES: u32 = 16;

/// Something of which one of a few is chosen.
pub trait Chosen {
    /// Their names, and what each is.
    fn all(&self) -> &'static [(&'static str, &'static str)];
    fn now(&self) -> usize;
    fn set(&mut self, to: usize);
}

macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($one:ident $word:literal $about:literal;)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $word)] $one,)* }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$one,)*];
            const WORDS: &'static [(&'static str, &'static str)] = &[$(($word, $about),)*];
        }
        impl Chosen for $name {
            fn all(&self) -> &'static [(&'static str, &'static str)] { Self::WORDS }
            fn now(&self) -> usize { *self as usize }
            fn set(&mut self, to: usize) { *self = Self::ALL[to.min(Self::ALL.len() - 1)]; }
        }
    };
}

choices! {
    /// The small picture that every particle shows. All are painted in code, in `pictures.rs`.
    Picture {
        Soft "soft" "a round glow without an edge, for light, mist and magic";
        Spark "spark" "a hot point with a small halo";
        Smoke "smoke" "a billowing puff that takes the light of the place";
        Flame "flame" "a tongue of fire that stands on its foot";
        Ring "ring" "a thin circle, for waves";
        Star "star" "a star with five points";
        Flare "flare" "a flash with four long rays, for twinkles and hits";
        Shard "shard" "a splinter with hard edges, for stone, ice and glass";
        Leaf "leaf" "a leaf with a rib";
        Petal "petal" "the petal of a blossom";
        Rune "rune" "a magic circle with signs";
        Crescent "crescent" "the arc of a swing, for swords and claws";
        Bubble "bubble" "a bubble with a bright rim";
        Flake "flake" "a snowflake with six arms";
        Drop "drop" "a drop of water";
        Heart "heart" "a heart";
    }
}
choices! {
    Form {
        Pictures "pictures" "each particle is a picture";
        Trails "trails" "each particle draws a line behind itself, as long as trail says";
        Bolts "bolts" "each particle is a jagged line from the effect to its target, or as far as reach says, for lightning and beams";
    }
}
choices! {
    Source {
        Point "point" "one spot";
        Ball "ball" "anywhere in a ball";
        Shell "shell" "on the skin of a ball";
        Ring "ring" "on a circle on the ground";
        Disc "disc" "anywhere on a round patch of ground";
        Box "box" "anywhere in a box";
    }
}
choices! {
    Facing {
        Camera "camera" "always towards the camera";
        Flight "flight" "towards the camera, with its top where it flies, for sparks and drops";
        Upright "upright" "towards the camera but always standing, for flames";
        Flat "flat" "lying flat, for circles and waves on the ground";
        Free "free" "turning in space, for leaves and splinters";
    }
}
choices! {
    Floor {
        Ignore "ignore" "falls through it";
        Rest "rest" "stays lying on it";
        Bounce "bounce" "jumps up again";
        Vanish "vanish" "ends there";
    }
}

/// Points from left to right: when (0 is the birth of a particle and 1 its end) and how much (0 to 1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Curve(pub Vec<[f32; 2]>);

impl Curve {
    pub fn at(&self, t: f32) -> f32 {
        let p = &self.0;
        let after = p.iter().position(|q| q[0] >= t).unwrap_or(p.len());
        if after == 0 || after == p.len() {
            return p
                .get(after.min(p.len().saturating_sub(1)))
                .map_or(1.0, |q| q[1]);
        }
        let (a, b) = (p[after - 1], p[after]);
        let k = ((t - a[0]) / (b[0] - a[0]).max(1e-5)).clamp(0.0, 1.0);
        a[1] + (b[1] - a[1]) * k
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub at: f32,
    pub color: Rgb,
}

/// The colours of a particle from its birth to its end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Colours(pub Vec<Stop>);

impl Colours {
    /// In linear light.
    pub fn at(&self, t: f32) -> Vec3 {
        let p = &self.0;
        let after = p.iter().position(|q| q.at >= t).unwrap_or(p.len());
        if after == 0 || after == p.len() {
            return p
                .get(after.min(p.len().saturating_sub(1)))
                .map_or(Vec3::ONE, |q| q.color.linear());
        }
        let (a, b) = (p[after - 1], p[after]);
        a.color.linear().lerp(
            b.color.linear(),
            ((t - a.at) / (b.at - a.at).max(1e-5)).clamp(0.0, 1.0),
        )
    }
}

/// Where a setting is, for the editor.
pub enum Knob<'a> {
    Number(&'a mut f32, (f32, f32)),
    Switch(&'a mut bool),
    Choice(&'a mut dyn Chosen),
    Way(&'a mut [f32; 3], f32),
    Curve(&'a mut Curve),
    Colours(&'a mut Colours),
}

trait Setting {
    fn check(&self, range: (f32, f32)) -> Result<(), String>;
    fn describe(&self, range: (f32, f32)) -> String;
    fn knob(&mut self, range: (f32, f32)) -> Knob<'_>;
}
impl Setting for f32 {
    fn check(&self, (low, high): (f32, f32)) -> Result<(), String> {
        (low..=high)
            .contains(self)
            .then_some(())
            .ok_or_else(|| format!("must be from {low} to {high}"))
    }
    fn describe(&self, (low, high): (f32, f32)) -> String {
        format!("{low} to {high}, usually {self}")
    }
    fn knob(&mut self, range: (f32, f32)) -> Knob<'_> {
        Knob::Number(self, range)
    }
}
impl Setting for bool {
    fn check(&self, _: (f32, f32)) -> Result<(), String> {
        Ok(())
    }
    fn describe(&self, _: (f32, f32)) -> String {
        format!("true or false, usually {self}")
    }
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Switch(self)
    }
}
impl Setting for [f32; 3] {
    fn check(&self, (_, high): (f32, f32)) -> Result<(), String> {
        self.iter()
            .all(|v| v.abs() <= high)
            .then_some(())
            .ok_or_else(|| format!("must be three numbers from {} to {high}", -high))
    }
    fn describe(&self, (_, high): (f32, f32)) -> String {
        format!("[x, y, z], each from {} to {high}, usually {self:?}", -high)
    }
    fn knob(&mut self, range: (f32, f32)) -> Knob<'_> {
        Knob::Way(self, range.1)
    }
}
impl Setting for Curve {
    fn check(&self, _: (f32, f32)) -> Result<(), String> {
        let p = &self.0;
        let fits = (1..=8).contains(&p.len())
            && p.iter().flatten().all(|v| (0.0..=1.0).contains(v))
            && p.windows(2).all(|w| w[0][0] <= w[1][0]);
        fits.then_some(()).ok_or_else(|| {
            "must be 1 to 8 points [when, how much], both from 0 to 1, in order of time".into()
        })
    }
    fn describe(&self, _: (f32, f32)) -> String {
        format!(
            "1 to 8 points [when, how much], both from 0 to 1, usually {}",
            json!(self)
        )
    }
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Curve(self)
    }
}
impl Setting for Colours {
    fn check(&self, _: (f32, f32)) -> Result<(), String> {
        let p = &self.0;
        let fits = (1..=8).contains(&p.len())
            && p.iter().all(|s| (0.0..=1.0).contains(&s.at))
            && p.windows(2).all(|w| w[0].at <= w[1].at);
        fits.then_some(()).ok_or_else(|| {
            "must be 1 to 8 colours {\"at\": 0 to 1, \"color\": \"#rrggbb\"}, in order of time"
                .into()
        })
    }
    fn describe(&self, _: (f32, f32)) -> String {
        "1 to 8 colours {\"at\": 0 to 1, \"color\": \"#rrggbb\"}, in order of time".into()
    }
    fn knob(&mut self, _: (f32, f32)) -> Knob<'_> {
        Knob::Colours(self)
    }
}
macro_rules! chosen {
    ($($t:ty)*) => { $(impl Setting for $t {
        fn check(&self, _: (f32, f32)) -> Result<(), String> { Ok(()) }
        fn describe(&self, _: (f32, f32)) -> String {
            let all: Vec<String> = self.all().iter().map(|(n, about)| format!("{n} ({about})")).collect();
            format!("{}. Usually {}", all.join(", "), self.all()[self.now()].0)
        }
        fn knob(&mut self, _: (f32, f32)) -> Knob<'_> { Knob::Choice(self) }
    })* };
}
chosen!(Picture Form Source Facing Floor);

pub struct Shown<'a> {
    pub group: &'static str,
    pub name: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub knob: Knob<'a>,
}

const ANY: (f32, f32) = (0.0, 0.0);
const PART: (f32, f32) = (0.0, 1.0);

macro_rules! settings {
    ($($group:literal { $($name:ident $label:literal: $type:ty = $default:expr, $range:expr, $about:literal;)* })*) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Layer {
            pub name: String,
            /// Hidden layers stay in the file but are not drawn.
            pub on: bool,
            $($(pub $name: $type,)*)*
        }
        impl Default for Layer {
            fn default() -> Self {
                Self { name: "Layer".into(), on: true, $($($name: $default,)*)* }
            }
        }
        impl Layer {
            fn check_each(&self) -> Result<(), String> {
                $($(Setting::check(&self.$name, $range).map_err(|e| format!("{} {e}", stringify!($name)))?;)*)*
                Ok(())
            }
            pub fn all(&mut self) -> Vec<Shown<'_>> {
                vec![$($(Shown { group: $group, name: stringify!($name), label: $label, about: $about, knob: Setting::knob(&mut self.$name, $range) },)*)*]
            }
            /// Every setting in plain words, for AI tools.
            pub fn explain() -> String {
                let usual = Self::default();
                let mut t = String::new();
                $(
                    t += concat!("  ", $group, "\n");
                    $(t += &format!("    {:<12} {}. {}\n", stringify!($name), $about, Setting::describe(&usual.$name, $range));)*
                )*
                t
            }
        }
    };
}

settings! {
    "picture" {
        form "Made of": Form = Form::Pictures, ANY, "What a particle is";
        look "Picture": Picture = Picture::Soft, ANY, "The picture it shows";
        facing "Faces": Facing = Facing::Camera, ANY, "How the picture is turned";
        size "Size": f32 = 0.3, (0.005, 20.0), "Metres across, at the largest. For trails and bolts their width";
        size_mix "Size differs": f32 = 0.3, PART, "How much particles differ in size";
        grow "Size over its life": Curve = Curve(vec![[0.0, 1.0], [1.0, 1.0]]), ANY, "How large it is from birth to end, as a part of size";
        long "Length": f32 = 1.0, (0.1, 20.0), "How many times longer than wide";
        stretch "Streak": f32 = 0.0, PART, "With facing flight: longer by the way it flies in so many seconds";
        trail "Trail": f32 = 0.4, (0.02, 5.0), "For trails: how many seconds of its way the line shows";
        reach "Reach": f32 = 4.0, (0.1, 100.0), "For bolts without a target: how far they go along aim";
    }
    "amount and time" {
        rate "Each second": f32 = 20.0, (0.0, 2000.0), "How many are born each second";
        burst "At once": f32 = 0.0, (0.0, 2000.0), "How many are born together at the start, for explosions. An endless effect repeats it after every round";
        start "Begins after": f32 = 0.0, (0.0, 30.0), "Seconds after the effect starts";
        lasts "Goes on for": f32 = 0.0, (0.0, 60.0), "Seconds during which new ones are born, 0 for the whole effect";
        life "Lives for": f32 = 1.0, (0.03, 30.0), "Seconds that one particle lives";
        life_mix "Life differs": f32 = 0.3, PART, "How much shorter some live";
    }
    "where they start" {
        from "Born in": Source = Source::Point, ANY, "The place they come from";
        wide "Width": f32 = 0.5, (0.0, 100.0), "Metres across of that place";
        tall "Height": f32 = 0.5, (0.0, 100.0), "Metres of height of that place, for box, ring and disc";
        raise "Raised by": f32 = 0.0, (-20.0, 50.0), "Metres above the middle of the effect";
    }
    "movement" {
        speed "Speed": f32 = 1.0, (0.0, 100.0), "Metres a second at birth";
        speed_mix "Speed differs": f32 = 0.4, PART, "How much slower some are";
        aim "Direction": [f32; 3] = [0.0, 1.0, 0.0], (-1.0, 1.0), "Where they fly. Up is [0, 1, 0]. It turns with the effect";
        spread "Spread": f32 = 20.0, (0.0, 180.0), "Degrees that they may be off that direction. 180 is everywhere";
        outward "Outwards": f32 = 0.0, (-50.0, 50.0), "Metres a second away from the middle, below 0 towards it";
        weight "Weight": f32 = 0.0, (-3.0, 3.0), "1 falls like a stone, 0 floats, below 0 rises like hot air";
        drag "Air slows it": f32 = 0.5, (0.0, 20.0), "How quickly the air stops it. 0 is not at all";
        drift "Wind": [f32; 3] = [0.0, 0.0, 0.0], (-50.0, 50.0), "Metres a second that everything drifts";
        stir "Turbulence": f32 = 0.0, (0.0, 10.0), "Metres that whirls in the air push it about. For bolts how jagged they are";
        stir_size "Size of whirls": f32 = 1.0, (0.05, 20.0), "Metres from one whirl to the next";
        stir_speed "Speed of whirls": f32 = 1.0, (0.0, 20.0), "How fast the whirls change";
        swirl "Swirl": f32 = 0.0, (-1440.0, 1440.0), "Degrees a second around the middle of the effect";
        pull "Pull inwards": f32 = 0.0, (-5.0, 5.0), "How quickly the swirl gets narrower, below 0 wider";
        spin "Spin": f32 = 0.0, (-1440.0, 1440.0), "Degrees a second that the picture turns. Half of them turn the other way, except flat ones";
        turned "Turned anyhow": bool = true, ANY, "Each picture starts turned differently. Not for flames and hearts";
        floor "On the ground": Floor = Floor::Ignore, ANY, "What happens where the ground is";
        bounce "Bounciness": f32 = 0.45, (0.0, 0.95), "How much of its speed is left after a bounce";
        follow "Comes along": bool = false, ANY, "Particles move along with the effect. Without it they stay where they were born, so a moving effect leaves a trail";
    }
    "colour and light" {
        colors "Colours over its life": Colours = Colours(vec![Stop { at: 0.0, color: Rgb([0xff, 0xff, 0xff]) }]), ANY, "From birth to end";
        fade "Strength over its life": Curve = Curve(vec![[0.0, 0.0], [0.15, 1.0], [1.0, 0.0]]), ANY, "How clearly it is seen from birth to end";
        glow "Brightness": f32 = 1.0, (0.0, 60.0), "1 is as bright as paper in good light. Above 3 it glows, 10 is fire, 30 is lightning";
        shine "Adds light": f32 = 1.0, PART, "1 is pure light that is added to what is behind it, as for fire and magic. 0 covers what is behind it, as for smoke and leaves";
        lit "Lit by the place": f32 = 0.0, PART, "1 takes sun, shadow and lamps like a real thing, for smoke, dust and leaves. 0 shines by itself";
        color_mix "Brightness differs": f32 = 0.15, PART, "How much darker some are";
        flicker "Flicker": f32 = 0.0, PART, "How much its light trembles";
        dissolve "Tears apart": f32 = 0.0, PART, "The picture gets holes towards its end, for smoke and flames";
        soft "Soft at walls": f32 = 0.3, (0.0, 5.0), "Metres over which it fades where it meets something, so that no hard edge shows";
    }
}

fn all_of(v: f32) -> bool {
    v == 0.0
}

/// A lamp that burns as long as the effect.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Flash {
    pub color: Rgb,
    /// As for lamps: 10 is a small one.
    pub strength: f32,
    pub range: f32,
    /// Metres above the middle of the effect.
    pub height: f32,
    pub flicker: f32,
    /// Strength over the length of the effect. An endless one stays at the strength of the middle, or repeats it with its rounds if it has bursts.
    pub fade: Curve,
}

impl Default for Flash {
    fn default() -> Self {
        Self {
            color: Rgb::hex(0xff9a4a),
            strength: 10.0,
            range: 8.0,
            height: 0.3,
            flicker: 0.0,
            fade: Curve(vec![[0.0, 1.0], [1.0, 0.0]]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Effect {
    /// What it is, in one sentence.
    pub about: String,
    /// How long new particles come, and the length of a round if it is endless.
    pub seconds: f32,
    pub endless: bool,
    /// Heard when it starts.
    pub sound: String,
    pub sound_volume: f32,
    /// How much the view shakes for a player nearby.
    pub shake: f32,
    /// Degrees that the whole effect is turned around X, Y and Z. [90, 0, 0] lets a circle stand like a gate.
    pub turn: [f32; 3],
    /// How many metres above the ground it is usually placed.
    pub height: f32,
    /// It belongs to something that flies, so the preview lets it fly in a circle.
    pub flies: bool,
    pub light: Option<Flash>,
    pub layers: Vec<Layer>,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            about: String::new(),
            seconds: 2.0,
            endless: false,
            sound: String::new(),
            sound_volume: 1.0,
            shake: 0.0,
            turn: [0.0; 3],
            height: 0.0,
            flies: false,
            light: None,
            layers: vec![],
        }
    }
}

/// Particles that were born one after the other, as far as they can still be alive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// The number of the first. Every particle of a layer has its own.
    pub first: u32,
    pub count: u32,
    /// When that one was born, in seconds since the effect began.
    pub born: f32,
    pub step: f32,
}

impl Layer {
    fn check(&self) -> Result<(), String> {
        let bad = |e: String| format!("layer '{}': {e}", self.name);
        self.check_each().map_err(bad)?;
        if self.aim == [0.0; 3] {
            return Err(bad("aim must point somewhere".into()));
        }
        let n = self.most();
        if n > MAX_ALIVE {
            return Err(bad(format!(
                "{n:.0} particles would be alive at once, and {MAX_ALIVE} is the most. Lower rate, burst or life"
            )));
        }
        Ok(())
    }

    /// So many can be alive at once.
    pub fn most(&self) -> f32 {
        let while_born = if self.lasts > 0.0 {
            self.lasts.min(self.life)
        } else {
            self.life
        };
        self.rate * while_born + self.burst
    }

    /// Whether this setting does anything for a layer like this.
    pub fn uses(&self, name: &str) -> bool {
        let flat = self.form == Form::Pictures;
        match name {
            "look" | "facing" | "long" | "spin" | "turned" | "dissolve" => flat,
            "stretch" => flat && self.facing == Facing::Flight,
            "trail" => self.form == Form::Trails,
            "reach" => self.form == Form::Bolts,
            "speed" | "speed_mix" | "weight" | "drag" | "drift" | "swirl" | "pull" | "outward"
            | "floor" => self.form != Form::Bolts,
            "wide" => self.from != Source::Point,
            "tall" => matches!(self.from, Source::Ring | Source::Disc | Source::Box),
            "stir_size" | "stir_speed" => self.stir > 0.0,
            "bounce" => self.form != Form::Bolts && self.floor == Floor::Bounce,
            _ => true,
        }
    }

    /// Which particles are alive when the effect is so old. Nothing is born any more after `stopped`.
    pub fn runs(&self, e: &Effect, age: f32, stopped: f32) -> Vec<Run> {
        let mut all = vec![];
        if !self.on || age < self.start {
            return all;
        }
        let (newest, oldest) = (age.min(stopped), age - self.life);
        let lasts = if all_of(self.lasts) {
            (e.seconds - self.start).max(0.0)
        } else {
            self.lasts
        };
        let forever = e.endless && all_of(self.lasts);
        let mut stream = |from: f32, until: f32, number: u32| {
            if self.rate <= 0.0 {
                return;
            }
            let step = 1.0 / self.rate;
            let low = ((oldest - from) / step).floor().max(0.0);
            let high = ((newest.min(until) - from) / step).floor();
            // The one at the very end of the time would be one too many.
            let high = if from + high * step >= until - step * 0.01 {
                high - 1.0
            } else {
                high
            };
            if high >= low {
                all.push(Run {
                    first: number.wrapping_add(low as u32),
                    count: (high - low) as u32 + 1,
                    born: from + low * step,
                    step,
                });
            }
        };
        let round = e.seconds.max(0.05);
        // As many rounds back as somebody can still be alive from.
        let last = if e.endless {
            ((age - self.start) / round).floor().max(0.0) as u32
        } else {
            0
        };
        let back = ((self.life + lasts) / round).ceil().min(40.0) as u32;
        let rounds = last.saturating_sub(back)..=last;
        if forever {
            stream(self.start, f32::INFINITY, 0);
        } else {
            for r in rounds.clone() {
                let from = r as f32 * round + self.start;
                stream(from, from + lasts, r.wrapping_mul(7919));
            }
        }
        if self.burst >= 1.0 {
            for r in rounds {
                let born = r as f32 * round + self.start;
                if born <= newest && born >= oldest {
                    all.push(Run {
                        first: (1 << 30) + r.wrapping_mul(7919),
                        count: self.burst as u32,
                        born,
                        step: 0.0,
                    });
                }
            }
        }
        all
    }
}

/// Where a particle is, and what it looks like there. Only for small pictures, sizes and tests: the graphics card works
/// out its own in `vfx.wgsl`, in the same way.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub at: Vec3,
    /// From 0 to 1.
    pub life: f32,
    pub size: f32,
    pub turn: f32,
    pub color: Vec3,
    pub strength: f32,
    pub chance: [f32; 4],
}

/// Four numbers from 0 to 1 that only depend on these two.
pub fn chance(n: u32, seed: u32) -> [f32; 4] {
    let mut v = [
        n,
        seed,
        n ^ 0x9e37_79b9,
        seed.wrapping_add(n.wrapping_mul(31)),
    ]
    .map(|x| x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let mix = |v: &mut [u32; 4]| {
        v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[3]));
        v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
        v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
        v[3] = v[3].wrapping_add(v[1].wrapping_mul(v[2]));
    };
    mix(&mut v);
    v = v.map(|x| x ^ (x >> 16));
    mix(&mut v);
    v.map(|x| (x & 0xff_ffff) as f32 / 16_777_215.0)
}

fn around(v: Vec3, axis: Vec3, angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    v * c + axis.cross(v) * s + axis * axis.dot(v) * (1.0 - c)
}

impl Layer {
    /// The way of one particle, measured from the middle of an effect of size 1. `floor` is the height of the ground from there.
    fn way(&self, n: u32, seed: u32, rot: Quat, age: f32, born: f32, floor: f32) -> Vec3 {
        let (a, b) = (chance(n, seed), chance(n, seed ^ 0x5bd1_e995));
        let (turn, up) = (a[0] * TAU, a[1] * 2.0 - 1.0);
        let ball = vec3(
            turn.cos() * (1.0 - up * up).max(0.0).sqrt(),
            up,
            turn.sin() * (1.0 - up * up).max(0.0).sqrt(),
        );
        let half = self.wide * 0.5;
        let start = match self.from {
            Source::Point => Vec3::ZERO,
            Source::Ball => ball * half * a[2].cbrt(),
            Source::Shell => ball * half,
            Source::Ring => vec3(turn.cos() * half, up * self.tall * 0.5, turn.sin() * half),
            Source::Disc => {
                vec3(turn.cos(), 0.0, turn.sin()) * half * a[2].sqrt()
                    + Vec3::Y * up * self.tall * 0.5
            }
            Source::Box => {
                vec3(a[0] - 0.5, 0.0, a[2] - 0.5) * self.wide + Vec3::Y * up * self.tall * 0.5
            }
        };
        // Somewhere in a cone around the direction.
        let aim = Vec3::from(self.aim).normalize_or(Vec3::Y);
        let side = aim.any_orthonormal_vector();
        let (round, lean) = (
            b[0] * TAU,
            (1.0 - b[1] * (1.0 - self.spread.to_radians().cos())).clamp(-1.0, 1.0),
        );
        let dir = aim * lean
            + (side * round.cos() + aim.cross(side) * round.sin())
                * (1.0 - lean * lean).max(0.0).sqrt();
        let fast = self.speed * (1.0 - self.speed_mix * b[2]);
        let away = if self.from == Source::Point {
            dir
        } else {
            start.normalize_or(ball)
        };
        let v = rot * (dir * fast + away * self.outward);
        let start = rot * (start + Vec3::Y * self.raise);
        let (k, g) = (self.drag, Vec3::NEG_Y * 9.81 * self.weight);
        let mut o = if k < 0.01 {
            start + v * age + g * (0.5 * age * age)
        } else {
            let slowed = (1.0 - (-k * age).exp()) / k;
            start + v * slowed + g * ((age - slowed) / k)
        };
        if self.floor == Floor::Bounce {
            o.y = self.hop(start.y - floor, v.y, age) + floor;
        }
        let axis = rot * Vec3::Y;
        if self.swirl != 0.0 || self.pull != 0.0 {
            let along = axis * axis.dot(o);
            o = along
                + around(
                    (o - along) * (-self.pull * age).exp(),
                    axis,
                    self.swirl.to_radians() * age,
                );
        }
        o += Vec3::from(self.drift) * age;
        if self.stir > 0.0 {
            let (q, t) = (o / self.stir_size, (born + age) * self.stir_speed);
            let s = |v: Vec3| v.map(f32::sin);
            let n = s(vec3(q.y, q.z, q.x) * 2.1 + t * vec3(1.1, 0.9, 1.3) + vec3(0.0, 2.0, 4.0))
                + s(vec3(q.z, q.x, q.y) * 4.3 - t * vec3(1.7, 1.4, 1.9) + vec3(1.0, 5.0, 3.0))
                    * 0.6;
            o += n * self.stir * (1.0 - (-2.0 * age).exp()) * 0.6;
        }
        if matches!(self.floor, Floor::Rest | Floor::Bounce) {
            o.y = o.y.max(floor);
        }
        o
    }

    /// The height over the ground of something that jumps, without the air.
    fn hop(&self, height: f32, up: f32, age: f32) -> f32 {
        let g = 9.81 * self.weight.max(0.02);
        let (mut h, mut v, mut t) = (height.max(0.0), up, age);
        for _ in 0..5 {
            let lands = (v + (v * v + 2.0 * g * h).sqrt()) / g;
            if t < lands {
                return h + v * t - 0.5 * g * t * t;
            }
            t -= lands;
            (v, h) = ((g * lands - v) * self.bounce, 0.0);
            if v < 0.15 {
                break;
            }
        }
        0.0
    }

    /// One particle of a run, or nothing if it isn't alive.
    pub fn particle(
        &self,
        run: &Run,
        i: u32,
        age: f32,
        seed: u32,
        rot: Quat,
        floor: f32,
    ) -> Option<Particle> {
        let n = run.first.wrapping_add(i);
        let c = chance(n, seed ^ 0x2545_f491);
        let born = run.born + run.step * i as f32;
        let life = self.life * (1.0 - self.life_mix * c[0]);
        let old = age - born;
        if old < 0.0 || old > life {
            return None;
        }
        let t = old / life;
        let at = self.way(n, seed, rot, old, born, floor);
        if self.floor == Floor::Vanish && at.y < floor {
            return None;
        }
        let turn = if self.turned { c[2] * TAU } else { 0.0 }
            + self.spin.to_radians()
                * old
                * if c[3] > 0.5 || self.facing == Facing::Flat {
                    1.0
                } else {
                    -1.0
                };
        let wave =
            ((age * 23.0 + c[1] * 40.0).sin() * 0.6 + (age * 37.0 + c[2] * 40.0).sin() * 0.4) * 0.5
                + 0.5;
        Some(Particle {
            at,
            life: t,
            size: self.size * (1.0 - self.size_mix * c[1]) * self.grow.at(t),
            turn,
            color: self.colors.at(t) * self.glow * (1.0 - self.color_mix * c[3]),
            strength: self.fade.at(t) * (1.0 - self.flicker * wave),
            chance: c,
        })
    }
}

impl Effect {
    pub fn read(text: &str) -> Result<Self, String> {
        Self::from_value(serde_json::from_str(text).map_err(|e| e.to_string())?)
    }
    pub fn from_value(v: Value) -> Result<Self, String> {
        let e: Self = serde_json::from_value(v).map_err(|e| e.to_string())?;
        e.check()?;
        Ok(e)
    }

    pub fn check(&self) -> Result<(), String> {
        let within = |name: &str, v: f32, low: f32, high: f32| {
            (low..=high)
                .contains(&v)
                .then_some(())
                .ok_or_else(|| format!("{name} must be from {low} to {high}"))
        };
        within("seconds", self.seconds, 0.05, 60.0)?;
        within("sound_volume", self.sound_volume, 0.0, 4.0)?;
        within("shake", self.shake, 0.0, 3.0)?;
        within("height", self.height, 0.0, 50.0)?;
        self.turn
            .iter()
            .try_for_each(|t| within("turn", *t, -360.0, 360.0))?;
        if !self.sound.is_empty()
            && !self
                .sound
                .split('/')
                .all(|p| crate::assets::plain_name(p).is_ok())
        {
            return Err(format!("'{}' can't be the name of a sound", self.sound));
        }
        if let Some(l) = &self.light {
            within("light strength", l.strength, 0.0, 5000.0)?;
            within("light range", l.range, 0.1, 200.0)?;
            within("light height", l.height, -50.0, 50.0)?;
            within("light flicker", l.flicker, 0.0, 1.0)?;
            l.fade.check(ANY).map_err(|e| format!("light fade {e}"))?;
        }
        if self.layers.len() > MAX_LAYERS {
            return Err(format!("an effect has at most {MAX_LAYERS} layers"));
        }
        for (i, l) in self.layers.iter().enumerate() {
            l.check()?;
            if self.layers[..i].iter().any(|o| o.name == l.name) {
                return Err(format!("two layers are called '{}'", l.name));
            }
        }
        Ok(())
    }

    /// How the whole effect is turned.
    pub fn turned(&self) -> Quat {
        let [x, y, z] = self.turn.map(f32::to_radians);
        Quat::from_euler(glam::EulerRot::YXZ, y, x, z)
    }

    /// Seconds until the last particle is gone. Without the end of an endless one.
    pub fn whole(&self) -> f32 {
        let end = |l: &Layer| {
            let births = if l.rate <= 0.0 {
                0.0
            } else if all_of(l.lasts) {
                (self.seconds - l.start).max(0.0)
            } else {
                l.lasts
            };
            l.start + births + l.life
        };
        self.layers.iter().filter(|l| l.on).map(end).fold(
            if self.light.is_some() {
                self.seconds
            } else {
                0.05
            },
            f32::max,
        )
    }

    /// The longest that a particle lives.
    pub fn longest(&self) -> f32 {
        self.layers
            .iter()
            .filter(|l| l.on)
            .map(|l| l.start + l.life)
            .fold(0.0, f32::max)
    }

    pub fn needs_floor(&self) -> bool {
        self.layers.iter().any(|l| l.on && l.floor != Floor::Ignore)
    }

    /// Whether nothing of it can be seen any more.
    pub fn over(&self, age: f32, stopped: f32) -> bool {
        if self.endless {
            stopped.is_finite() && age > stopped + self.longest()
        } else {
            age > self.whole() || stopped.is_finite() && age > stopped + self.longest()
        }
    }

    /// How strongly its lamp burns.
    pub fn lamp(&self, age: f32, stopped: f32, seed: u32) -> f32 {
        let Some(l) = &self.light else { return 0.0 };
        let rounds = self.layers.iter().any(|l| l.burst >= 1.0);
        let at = if !self.endless {
            age / self.seconds
        } else if rounds {
            (age / self.seconds).fract()
        } else {
            0.5
        };
        if at > 1.0 {
            return 0.0;
        }
        let t = age + seed as f32 * 0.37;
        let wave =
            ((t * 11.0).sin() * 0.5 + (t * 17.3 + 1.0).sin() * 0.3 + (t * 31.1 + 2.0).sin() * 0.2)
                * 0.5
                + 0.5;
        // It goes out within a moment when the effect is stopped.
        l.strength
            * l.fade.at(at)
            * (1.0 - l.flicker * wave)
            * (1.0 - ((age - stopped) * 3.0).clamp(0.0, 1.0))
    }

    /// A ball around everything it can reach: its middle above the effect and its radius, for size 1.
    pub fn bounds(&self) -> (Vec3, f32) {
        let (low, high, size) = self.extent(&[0.0, 0.3, 0.65, 1.0]);
        // Only some were looked at, so a little more.
        ((low + high) * 0.5, (high - low).length() * 0.55 + size)
    }

    /// The box that its particles are in at these parts of their lives, and how far the largest reaches around itself.
    fn extent(&self, parts: &[f32]) -> (Vec3, Vec3, f32) {
        let (mut low, mut high, mut size) = (Vec3::splat(-0.05), Vec3::splat(0.05), 0.0f32);
        let turn = self.turned();
        for l in self.layers.iter().filter(|l| l.on) {
            let own = l.size
                * l.long.max(1.0)
                * if l.facing == Facing::Upright {
                    1.0
                } else {
                    0.72
                }
                + l.speed * l.stretch;
            // What lies flat reaches to the sides only.
            let flat = if l.facing == Facing::Flat && turn.is_near_identity() {
                own * vec3(1.0, 0.0, 1.0)
            } else {
                Vec3::ZERO
            };
            if flat == Vec3::ZERO {
                size = size.max(own);
            }
            if l.form == Form::Bolts {
                let to = turn * Vec3::from(l.aim).normalize_or(Vec3::Y) * l.reach;
                (low, high) = (low.min(to - l.stir), high.max(to + l.stir));
            }
            let n = 48.min(l.most().ceil() as u32).max(8);
            for i in 0..n {
                for t in parts {
                    let p = l.way(
                        i,
                        7,
                        turn,
                        l.life * t,
                        l.start,
                        if l.floor == Floor::Ignore {
                            f32::NEG_INFINITY
                        } else {
                            -1.0e3
                        },
                    );
                    // Flames stand on their place, so their middle is higher.
                    let p = if l.facing == Facing::Upright {
                        p + Vec3::Y * own * 0.5
                    } else {
                        p
                    };
                    (low, high) = (low.min(p - flat), high.max(p + flat));
                }
            }
        }
        (low, high, size)
    }

    /// What a picture of it should show: the height of its middle above the ground, and the radius around that.
    pub fn frame(&self) -> (f32, f32) {
        // Where most of it is, without the last wisps and without most of the sparks that fly away.
        let all = self.extent(&[0.05, 0.3, 0.55]);
        let main = self.without_tiny().extent(&[0.05, 0.3, 0.55]);
        let (low, high, size) = (main.0.lerp(all.0, 0.12), main.1.lerp(all.1, 0.12), main.2);
        let size = size.min((high - low).length() * 0.5 + 0.1).max(size * 0.45);
        let bottom = (low.y + self.height - size * 0.45).max(-0.1);
        let top = (high.y + size * 0.45 + self.height).clamp(bottom + 0.2, 30.0);
        let wide = (high.x.max(high.z) + size * 0.45).clamp(0.15, 16.0);
        (
            (top + bottom) * 0.5,
            ((top - bottom) * 0.5).max(wide * 0.6).max(0.15),
        )
    }
    /// The same without the layers of tiny particles, such as sparks that fly far away.
    fn without_tiny(&self) -> Effect {
        let largest = self
            .layers
            .iter()
            .filter(|l| l.on)
            .map(|l| l.size)
            .fold(0.0, f32::max);
        let mut e = self.clone();
        e.layers
            .retain(|l| l.size > largest * 0.15 || l.form == Form::Bolts);
        e
    }

    /// How much work it is for the graphics card: how many particles, and how many times they cover their own area.
    pub fn cost(&self) -> Cost {
        let mut c = Cost::default();
        let span = self.bounds().1.max(0.2);
        for l in self.layers.iter().filter(|l| l.on) {
            let n = l.most();
            c.particles += n;
            c.corners += n * if l.form == Form::Pictures {
                4.0
            } else {
                (PIECES * 2 + 2) as f32
            };
            let grow = (0..8)
                .map(|i| l.grow.at((i as f32 + 0.5) / 8.0).powi(2))
                .sum::<f32>()
                / 8.0;
            let length = match l.form {
                Form::Pictures => l.size * l.long + l.speed * l.stretch,
                Form::Trails => l.speed * l.trail.min(l.life),
                Form::Bolts => l.reach,
            };
            let all = (1.0 - l.size_mix * 0.5).powi(2) * grow;
            c.covers += n * l.size * length * all / (span * span * PI);
        }
        c
    }

    /// The file holds only what is different from the usual.
    pub fn brief(&self) -> Value {
        let less = |v: Value, usual: Value| -> Value {
            let (Value::Object(v), Value::Object(usual)) = (v, usual) else {
                return Value::Null;
            };
            Value::Object(
                v.into_iter()
                    .filter(|(k, v)| k == "name" || usual.get(k) != Some(v))
                    .collect(),
            )
        };
        let mut all = less(json!(self), json!(Self::default()));
        if let Some(l) = &self.light {
            all["light"] = less(json!(l), json!(Flash::default()));
        }
        all["layers"] = self
            .layers
            .iter()
            .map(|l| less(json!(l), json!(Layer::default())))
            .collect();
        tidy(all)
    }

    /// The file, with a line for each layer so that changes are easy to follow.
    pub fn text(&self) -> String {
        let Value::Object(mut all) = self.brief() else {
            return String::new();
        };
        let layers = all.remove("layers").unwrap_or_default();
        let mut t = String::from("{\n");
        for (k, v) in &all {
            t += &format!("  {}: {v},\n", json!(k));
        }
        let layers: Vec<String> = layers
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| format!("    {l}"))
            .collect();
        t + &format!("  \"layers\": [\n{}\n  ]\n}}\n", layers.join(",\n"))
    }

    /// Other fields on top of these. Layers are found by their names: a new name is a new layer, and `"remove": true` takes one away.
    pub fn changed(&self, changes: &Value) -> Result<Self, String> {
        let changes = changes
            .as_object()
            .ok_or("the changes must be a set of fields")?;
        let Value::Object(mut all) = json!(self) else {
            return Err("internal error".into());
        };
        for (k, v) in changes {
            match (k.as_str(), v) {
                ("layers", Value::Array(new)) => {
                    let Some(Value::Array(old)) = all.get_mut("layers") else {
                        return Err("internal error".into());
                    };
                    for l in new {
                        let name = l["name"]
                            .as_str()
                            .ok_or("every layer in the changes needs its name")?;
                        let mut l = l.as_object().cloned().unwrap_or_default();
                        let gone = l.remove("remove") == Some(json!(true));
                        let renamed = l.remove("rename");
                        let at = old.iter().position(|o| o["name"] == name);
                        match at {
                            Some(i) if gone => drop(old.remove(i)),
                            Some(i) => {
                                put(&mut old[i], &l);
                                if let Some(n) = renamed {
                                    old[i]["name"] = n;
                                }
                            }
                            None if gone => return Err(format!("there is no layer '{name}'")),
                            None => old.push(Value::Object(l)),
                        }
                    }
                }
                ("light", Value::Object(l)) => {
                    if all.get("light").is_none_or(Value::is_null) {
                        all.insert("light".into(), json!(Flash::default()));
                    }
                    put(&mut all["light"], l);
                }
                _ => drop(all.insert(k.clone(), v.clone())),
            }
        }
        Self::from_value(Value::Object(all))
    }
}

fn put(old: &mut Value, new: &Map<String, Value>) {
    for (k, v) in new {
        old[k] = v.clone();
    }
}

/// Numbers as people write them, without the digits that 32 bits leave behind.
pub fn tidy(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => {
            let short = (n.as_f64().unwrap_or(0.0) * 1.0e4).round() / 1.0e4;
            if short.fract() == 0.0 {
                json!(short as i64)
            } else {
                json!(short)
            }
        }
        Value::Array(a) => a.into_iter().map(tidy).collect(),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, tidy(v))).collect()),
        v => v,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cost {
    pub particles: f32,
    pub corners: f32,
    /// How many layers of particles lie over each other in the place that the effect fills.
    pub covers: f32,
}

impl Cost {
    /// From 0 for nothing to 1 for as much as one effect should ask.
    pub fn part(&self) -> f32 {
        (self.corners / 24_000.0 + self.covers / 30.0).min(1.5)
    }
    pub fn words(&self) -> &'static str {
        match self.part() {
            p if p < 0.15 => "very light",
            p if p < 0.4 => "light",
            p if p < 0.8 => "medium",
            _ => "heavy",
        }
    }
}

/// All effects that a project can use: its own files, and those that come with the engine.
#[derive(Clone, Debug, Default)]
pub struct Store {
    folder: PathBuf,
    own: BTreeMap<String, Arc<Effect>>,
    /// Goes up with every change.
    pub revision: u64,
    /// What each was before a change that isn't written down yet. None for one that the project didn't have.
    open: BTreeMap<String, Own>,
    past: BTreeMap<String, Vec<Own>>,
    future: BTreeMap<String, Vec<Own>>,
}

/// The project's own version of an effect, if there is one.
type Own = Option<Arc<Effect>>;

impl Store {
    pub fn open(folder: PathBuf) -> Self {
        let mut s = Self {
            folder,
            ..Default::default()
        };
        for e in s.refresh() {
            eprintln!("{e}");
        }
        s
    }
    /// Another program may have changed the files. Gives back what is wrong with those that can't be used.
    pub fn refresh(&mut self) -> Vec<String> {
        let mut wrong = vec![];
        let mut own = BTreeMap::new();
        for f in std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = f.path();
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if path.extension().is_none_or(|e| e != "json")
                || crate::assets::plain_name(&name).is_err()
            {
                continue;
            }
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|t| Effect::read(&t))
            {
                Ok(e) => {
                    // The same one stays, so that what is on the graphics card fits.
                    let same = self.own.get(&name).filter(|o| ***o == e).cloned();
                    own.insert(name, same.unwrap_or_else(|| Arc::new(e)));
                }
                Err(e) => wrong.push(format!("effects/{name}.json: {e}")),
            }
        }
        // Changes that somebody is in the middle of stay.
        for name in self.open.keys() {
            if let Some(e) = self.own.get(name) {
                own.insert(name.clone(), e.clone());
            }
        }
        if own != self.own {
            self.own = own;
            self.revision += 1;
        }
        wrong
    }

    pub fn get(&self, name: &str) -> Option<Arc<Effect>> {
        self.own.get(name).cloned().or_else(|| ready::get(name))
    }
    pub fn find(&self, name: &str) -> Result<Arc<Effect>, String> {
        self.get(name).ok_or_else(|| {
            format!(
                "there is no effect '{name}'. There are: {}",
                self.names().join(", ")
            )
        })
    }
    /// The project's own, and then the ready ones.
    pub fn names(&self) -> Vec<String> {
        let rest = ready::names()
            .filter(|n| !self.own.contains_key(*n))
            .map(str::to_string);
        self.own.keys().cloned().chain(rest).collect()
    }
    pub fn is_own(&self, name: &str) -> bool {
        self.own.contains_key(name)
    }

    /// Use it from now on, without writing it to its file yet. `commit` does that.
    pub fn edit(&mut self, name: &str, e: Effect) {
        let before = self.own.insert(name.into(), Arc::new(e));
        self.open.entry(name.into()).or_insert(before);
        self.revision += 1;
    }
    /// Write down what `edit` has changed, as one step that can be undone.
    pub fn commit(&mut self, name: &str) -> Result<(), String> {
        let Some(before) = self.open.remove(name) else {
            return Ok(());
        };
        if before == self.own.get(name).cloned() {
            return Ok(());
        }
        let past = self.past.entry(name.into()).or_default();
        past.push(before);
        if past.len() > 100 {
            past.remove(0);
        }
        self.future.remove(name);
        self.write(name)
    }
    pub fn save(&mut self, name: &str, e: Effect) -> Result<(), String> {
        e.check()?;
        crate::assets::plain_name(name)?;
        self.commit(name)?;
        self.edit(name, e);
        self.commit(name)
    }
    /// Bring the file in line with what is used. Without an own version there is no file.
    fn write(&self, name: &str) -> Result<(), String> {
        let path = self
            .folder
            .join(format!("{}.json", crate::assets::plain_name(name)?));
        let Some(e) = self.own.get(name) else {
            return if path.exists() {
                std::fs::remove_file(path).map_err(|e| e.to_string())
            } else {
                Ok(())
            };
        };
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        std::fs::write(&path, e.text()).map_err(|e| format!("the effect could not be saved: {e}"))
    }
    /// Remove the project's own one. A ready one of the same name is back then. It can be undone.
    pub fn remove(&mut self, name: &str) -> Result<(), String> {
        self.commit(name)?;
        let old = self
            .own
            .remove(name)
            .ok_or(format!("'{name}' is not an effect of this project"))?;
        self.past.entry(name.into()).or_default().push(Some(old));
        self.future.remove(name);
        self.revision += 1;
        self.write(name)
    }

    pub fn can(&self, name: &str) -> (bool, bool) {
        let any = |m: &BTreeMap<String, Vec<Own>>| m.get(name).is_some_and(|v| !v.is_empty());
        (
            any(&self.past) || self.open.contains_key(name),
            any(&self.future),
        )
    }
    /// Take the last change of this effect back, or make it again. False if there is none.
    pub fn undo(&mut self, name: &str, again: bool) -> Result<bool, String> {
        self.commit(name)?;
        let (from, to) = if again {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        let Some(new) = from.get_mut(name).and_then(Vec::pop) else {
            return Ok(false);
        };
        let old = match new {
            Some(e) => self.own.insert(name.into(), e),
            None => self.own.remove(name),
        };
        to.entry(name.into()).or_default().push(old);
        self.revision += 1;
        self.write(name)?;
        Ok(true)
    }

    pub fn free_name(&self, like: &str) -> String {
        let taken = self.names();
        std::iter::once(like.to_string())
            .chain((2..).map(|i| format!("{like}-{i}")))
            .find(|n| !taken.contains(n))
            .unwrap_or_default()
    }
}

/// The folder beside the scripts.
pub fn folder(root: &Path) -> PathBuf {
    root.join("effects")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady() -> (Effect, Layer) {
        let l = Layer {
            rate: 10.0,
            life: 2.0,
            life_mix: 0.0,
            ..Default::default()
        };
        (
            Effect {
                seconds: 3.0,
                layers: vec![l.clone()],
                ..Default::default()
            },
            l,
        )
    }

    #[test]
    fn only_those_alive_are_drawn() {
        let (e, l) = steady();
        let count = |e: &Effect, l: &Layer, age: f32, stopped: f32| {
            l.runs(e, age, stopped)
                .iter()
                .flat_map(|r| (0..r.count).map(move |i| (*r, i)))
                .filter(|(r, i)| l.particle(r, *i, age, 1, Quat::IDENTITY, 0.0).is_some())
                .count()
        };
        let never = f32::INFINITY;
        assert_eq!(count(&e, &l, 1.05, never), 11);
        assert_eq!(count(&e, &l, 2.95, never), 20);
        // Nothing new after three seconds, and nothing at all after five.
        assert_eq!(count(&e, &l, 4.0, never), 10);
        assert_eq!(count(&e, &l, 5.1, never), 0);
        assert!(e.over(5.1, never) && !e.over(4.9, never));
        // An endless one goes on, and the numbers of its particles go up.
        let on = Effect { endless: true, ..e };
        let runs = l.runs(&on, 1000.0, never);
        assert_eq!((runs.len(), runs[0].count), (1, 21));
        assert!(runs[0].first > 9900);
        assert_eq!(count(&on, &l, 1000.05, 999.0), 10);
        assert!(on.over(1003.0, 1000.0));
    }

    #[test]
    fn bursts_come_back_with_every_round() {
        let l = Layer {
            rate: 0.0,
            burst: 30.0,
            life: 0.5,
            start: 0.2,
            ..Default::default()
        };
        let e = Effect {
            seconds: 1.0,
            endless: true,
            layers: vec![l.clone()],
            ..Default::default()
        };
        assert!(l.runs(&e, 0.1, f32::INFINITY).is_empty());
        let (a, b) = (
            l.runs(&e, 0.3, f32::INFINITY),
            l.runs(&e, 5.3, f32::INFINITY),
        );
        assert_eq!((a[0].count, b[0].count), (30, 30));
        assert_ne!(a[0].first, b[0].first, "not the same picture every time");
        assert!(l.runs(&e, 0.9, f32::INFINITY).is_empty());
    }

    #[test]
    fn what_falls_stays_above_the_ground() {
        for floor in [Floor::Rest, Floor::Bounce] {
            let l = Layer {
                weight: 1.0,
                speed: 3.0,
                life: 4.0,
                floor,
                drag: 0.0,
                ..Default::default()
            };
            let all = (0..200)
                .map(|i| l.way(3, 5, Quat::IDENTITY, i as f32 * 0.02, 0.0, -1.0).y)
                .collect::<Vec<_>>();
            assert!(all.iter().all(|y| *y >= -1.0001), "{floor:?}");
            assert!(
                all.windows(2).all(|w| (w[0] - w[1]).abs() < 0.16),
                "no jumps in the way of {floor:?}"
            );
            assert!(all[199] < -0.9);
        }
    }

    #[test]
    fn a_file_holds_only_what_is_different() {
        let (mut e, _) = steady();
        e.light = Some(Flash {
            strength: 30.0,
            ..Default::default()
        });
        let v = e.brief();
        assert_eq!(
            v["layers"][0],
            json!({ "name": "Layer", "rate": 10, "life": 2, "life_mix": 0 })
        );
        assert_eq!(v["light"], json!({ "strength": 30 }));
        assert_eq!(Effect::from_value(v).unwrap(), e);
    }

    #[test]
    fn changes_find_layers_by_name() {
        let (e, _) = steady();
        let new = e.changed(&json!({ "seconds": 1, "light": { "range": 3 }, "layers": [{ "name": "Layer", "size": 2 }, { "name": "Smoke", "look": "smoke" }] })).unwrap();
        assert_eq!(
            (
                new.seconds,
                new.layers.len(),
                new.layers[0].size,
                new.layers[0].rate
            ),
            (1.0, 2, 2.0, 10.0)
        );
        assert_eq!(new.layers[1].look, Picture::Smoke);
        let less = new
            .changed(&json!({ "light": null, "layers": [{ "name": "Layer", "remove": true }] }))
            .unwrap();
        assert_eq!((less.layers.len(), less.light), (1, None));
        for bad in [
            json!({ "layers": [{ "name": "Layer", "size": -1 }] }),
            json!({ "layers": [{ "name": "Layer", "sise": 1 }] }),
            json!({ "layers": [{ "name": "Layer", "rate": 2000, "life": 30 }] }),
            json!({ "layers": [{ "name": "No", "remove": true }] }),
        ] {
            assert!(e.changed(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn own_effects_take_the_place_of_ready_ones() {
        let folder = std::env::temp_dir().join(format!("railshot-effects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut s = Store::open(folder.clone());
        let first = s.get("campfire").unwrap();
        s.save(
            "campfire",
            Effect {
                seconds: 9.0,
                ..(*first).clone()
            },
        )
        .unwrap();
        assert_eq!(
            Store::open(folder.clone()).get("campfire").unwrap().seconds,
            9.0
        );
        assert_eq!(s.names().iter().filter(|n| *n == "campfire").count(), 1);
        // Many small steps of a slider are one change.
        for i in 1..5 {
            s.edit(
                "campfire",
                Effect {
                    seconds: i as f32,
                    ..(*first).clone()
                },
            );
        }
        s.commit("campfire").unwrap();
        assert_eq!(s.get("campfire").unwrap().seconds, 4.0);
        assert!(s.undo("campfire", false).unwrap());
        assert_eq!(s.get("campfire").unwrap().seconds, 9.0);
        assert!(s.undo("campfire", false).unwrap());
        assert!(!s.is_own("campfire") && !folder.join("campfire.json").exists());
        assert!(!s.undo("campfire", false).unwrap());
        assert!(s.undo("campfire", true).unwrap() && s.undo("campfire", true).unwrap());
        assert_eq!(
            Store::open(folder.clone()).get("campfire").unwrap().seconds,
            4.0
        );
        s.remove("campfire").unwrap();
        assert_eq!(s.get("campfire").unwrap(), first);
        assert!(s.undo("campfire", false).unwrap() && s.is_own("campfire"));
        assert!(s.save("../out", Effect::default()).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
