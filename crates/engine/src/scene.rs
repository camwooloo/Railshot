//! The scene: plain data that the editor, the game and AI tools all work on.

use crate::assets::plain_name;
use crate::land::Land;
pub use crate::look::Environment;
use glam::{EulerRot, Quat, Vec3};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// A colour, written in files as "#rrggbb" like everywhere else on a computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    pub const fn hex(v: u32) -> Self {
        Self([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }
    pub fn from_linear(c: Vec3) -> Self {
        let f = |v: f32| if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        Self([c.x, c.y, c.z].map(|v| (f(v.max(0.0)).clamp(0.0, 1.0) * 255.0).round() as u8))
    }
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim().strip_prefix('#')?;
        (t.len() == 6 && t.is_ascii()).then(|| u32::from_str_radix(t, 16).ok().map(Self::hex))?
    }
    /// The amount of light, as the renderer needs it.
    pub fn linear(self) -> Vec3 {
        let f = |c: u8| {
            let c = c as f32 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        Vec3::new(f(self.0[0]), f(self.0[1]), f(self.0[2]))
    }
}
impl std::fmt::Display for Rgb {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [r, g, b] = self.0;
        write!(f, "#{r:02x}{g:02x}{b:02x}")
    }
}
impl Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Rgb::parse(&text).ok_or_else(|| D::Error::custom(format!("'{text}' is not a colour like #ff5a10")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Nothing to draw. Used for lights.
    None,
    Box,
    Sphere,
    Cylinder,
    Crystal,
    Rock,
    /// An imported model, named by the object's `model`.
    Model,
}

impl Shape {
    pub const ALL: [Shape; 6] =
        [Shape::Box, Shape::Sphere, Shape::Cylinder, Shape::Crystal, Shape::Rock, Shape::None];
    pub fn label(self) -> &'static str {
        match self {
            Shape::None => "None",
            Shape::Box => "Box",
            Shape::Sphere => "Sphere",
            Shape::Cylinder => "Cylinder",
            Shape::Crystal => "Crystal",
            Shape::Rock => "Rock",
            Shape::Model => "Model",
        }
    }
}

/// The order matches the texture layers in `bake.wgsl` and the table in `render.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    Stone,
    Flagstone,
    EmberBasalt,
    Steel,
    Iron,
    Gold,
    Ceramic,
    Walnut,
    Polymer,
    /// Only a colour.
    Plain,
    Plaster,
    /// Shines in its own colour, for lamps and screens.
    Glowing,
    Cobblestone,
    Bricks,
    RoofTiles,
    Grass,
}

impl Material {
    pub const ALL: [Material; 16] = [
        Material::Stone,
        Material::Flagstone,
        Material::EmberBasalt,
        Material::Steel,
        Material::Iron,
        Material::Gold,
        Material::Ceramic,
        Material::Walnut,
        Material::Polymer,
        Material::Plain,
        Material::Plaster,
        Material::Glowing,
        Material::Cobblestone,
        Material::Bricks,
        Material::RoofTiles,
        Material::Grass,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Material::Stone => "Dark stone",
            Material::Flagstone => "Flagstone",
            Material::EmberBasalt => "Ember basalt",
            Material::Steel => "Worn steel",
            Material::Iron => "Dark iron",
            Material::Gold => "Aged gold",
            Material::Ceramic => "Ceramic plate",
            Material::Walnut => "Walnut",
            Material::Polymer => "Polymer",
            Material::Plain => "Plain",
            Material::Plaster => "Plaster",
            Material::Glowing => "Glowing",
            Material::Cobblestone => "Cobblestone",
            Material::Bricks => "Bricks",
            Material::RoofTiles => "Roof tiles",
            Material::Grass => "Grass",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightKind {
    Point,
    /// Shines along the object's own "down" direction.
    Spot,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Light {
    pub kind: LightKind,
    pub color: Rgb,
    /// Takes its colour from this element of the style guide instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    pub intensity: f32,
    /// Metres.
    pub range: f32,
    /// Full cone angle in degrees, spots only.
    pub angle: f32,
    /// Only the first spot light with shadows casts them in this version.
    pub shadows: bool,
    /// Its light bounces from walls and floors. Off suits short flashes and lamps that fly around: working out bounced light takes a while.
    #[serde(skip_serializing_if = "is_true")]
    pub bounce: bool,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            kind: LightKind::Point,
            color: Rgb::hex(0xfff2e0),
            element: None,
            intensity: 12.0,
            range: 8.0,
            angle: 80.0,
            shadows: false,
            bounce: true,
        }
    }
}

/// How the surface of one thing differs from its material. Nothing given leaves it as the material is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Finish {
    /// 0 is a mirror, 1 is chalk.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roughness: Option<f32>,
    /// 0 is no metal, 1 is bare metal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metal: Option<f32>,
    /// A layer of clear lacquer on top, as on cars.
    #[serde(skip_serializing_if = "is_none")]
    pub clearcoat: f32,
    /// Soft light along the edges, as on velvet.
    #[serde(skip_serializing_if = "is_none")]
    pub sheen: f32,
    /// Light goes in and comes out again, as in wax, skin, jade and leaves.
    #[serde(skip_serializing_if = "is_none")]
    pub subsurface: f32,
    /// Colours that change with the angle, as on soap bubbles and beetles.
    #[serde(skip_serializing_if = "is_none")]
    pub iridescence: f32,
}

fn is_none(v: &f32) -> bool {
    *v == 0.0
}

impl Finish {
    pub fn check(&self) -> Result<(), String> {
        let all = [("roughness", self.roughness.unwrap_or(0.0)), ("metal", self.metal.unwrap_or(0.0)), ("clearcoat", self.clearcoat), ("sheen", self.sheen), ("subsurface", self.subsurface), ("iridescence", self.iridescence)];
        all.iter().find(|(_, v)| !(0.0..=1.0).contains(v)).map_or(Ok(()), |(n, _)| Err(format!("{n} in finish must be from 0 to 1")))
    }

    /// In one number for the graphics card, above the two lowest bits. `finish_of` in `scene.wgsl` reads it.
    pub fn packed(&self) -> u32 {
        let part = |v: f32, most: f32| (v.clamp(0.0, 1.0) * most).round() as u32;
        let own = |v: Option<f32>, most: f32| v.map_or(0, |v| 1 + part(v, most));
        own(self.roughness, 126.0) << 2 | own(self.metal, 30.0) << 9 | part(self.clearcoat, 31.0) << 14 | part(self.sheen, 15.0) << 19 | part(self.subsurface, 31.0) << 23 | part(self.iridescence, 15.0) << 28
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Object {
    pub id: u32,
    pub name: String,
    pub shape: Shape,
    /// Name of an imported model, when the shape is `model`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub material: Material,
    /// Which of the model's animations plays. Left out, the engine picks one that fits how it moves. `none` keeps it still.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
    /// How its moving parts stand, by the name of the joint: degrees, or metres for what slides. Left out, each is as it was made.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub joints: BTreeMap<String, f32>,
    /// A material made from pictures, by its name in the `materials` folder. It takes the place of `material`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    /// Recolours the material.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<Rgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish: Option<Finish>,
    /// Centre, in metres. Y is up.
    pub position: [f32; 3],
    /// Degrees around X, Y and Z, applied as yaw (Y), pitch (X), roll (Z).
    pub rotation: [f32; 3],
    /// Full size in metres.
    pub size: [f32; 3],
    /// Strength of the glow in ember basalt and glowing.
    pub glow: f32,
    /// Which element of the style guide glows: fire, lightning, void, ice and so on.
    pub element: String,
    /// Blocks the player and other objects.
    pub solid: bool,
    /// Falls and can be pushed while playing.
    pub dynamic: bool,
    /// Can't be picked by clicking in the view.
    pub locked: bool,
    /// False for things that only do something, such as an invisible wall.
    #[serde(skip_serializing_if = "is_true")]
    pub visible: bool,
    /// False for things that leave no shadow, such as a bar over somebody's head.
    #[serde(skip_serializing_if = "is_true")]
    pub shadow: bool,
    /// Name of a script in the `scripts` folder that runs for this object while playing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// What its script starts with in `self.data`: settings by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub data: BTreeMap<String, serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<Light>,
    /// Only in a running game: too far away from the player to be drawn, to be solid or to run its script.
    #[serde(skip)]
    pub asleep: bool,
    /// Name of a visual effect that plays here: fire, smoke, magic. One of the `effects` folder or one that comes with the engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// How large it is. 1 is the size it was made in.
    #[serde(skip_serializing_if = "is_one")]
    pub effect_size: f32,
    /// Metres from the middle of the object up to the effect.
    #[serde(skip_serializing_if = "is_zero")]
    pub effect_up: f32,
    /// Changes its hue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect_color: Option<Rgb>,
}

fn no() -> bool {
    false
}
fn is_true(v: &bool) -> bool {
    *v
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Default for Object {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Object".into(),
            shape: Shape::Box,
            model: None,
            animation: None,
            joints: BTreeMap::new(),
            material: Material::Steel,
            surface: None,
            tint: None,
            finish: None,
            position: [0.0; 3],
            rotation: [0.0; 3],
            size: [1.0; 3],
            glow: 1.0,
            element: "fire".into(),
            solid: true,
            dynamic: false,
            locked: false,
            visible: true,
            shadow: true,
            script: None,
            data: BTreeMap::new(),
            light: None,
            asleep: false,
            effect: None,
            effect_size: 1.0,
            effect_up: 0.0,
            effect_color: None,
        }
    }
}

impl Object {
    pub fn pos(&self) -> Vec3 {
        Vec3::from(self.position)
    }
    pub fn quat(&self) -> Quat {
        let [x, y, z] = self.rotation.map(f32::to_radians);
        Quat::from_euler(EulerRot::YXZ, y, x, z)
    }
    pub fn scale(&self) -> Vec3 {
        Vec3::from(self.size)
    }
}

/// How the player is seen and moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerKind {
    /// The view is the player's own eyes.
    FirstPerson,
    /// The camera follows behind the shoulder, and the mouse turns it.
    ThirdPerson,
    /// The camera looks down from above. The player turns to where they walk.
    TopDown,
    /// The camera looks from the side. The player moves left, right and up only.
    SideView,
    /// No player and a camera that stands still, for puzzle or strategy games made with scripts.
    None,
}

impl PlayerKind {
    pub const ALL: [PlayerKind; 5] =
        [PlayerKind::FirstPerson, PlayerKind::ThirdPerson, PlayerKind::TopDown, PlayerKind::SideView, PlayerKind::None];
    pub fn label(self) -> &'static str {
        match self {
            PlayerKind::FirstPerson => "First person",
            PlayerKind::ThirdPerson => "Third person",
            PlayerKind::TopDown => "Top-down",
            PlayerKind::SideView => "Side view",
            PlayerKind::None => "No player",
        }
    }
    /// Whether the mouse turns the view. In the other kinds it stays a pointer.
    pub fn mouse_look(self) -> bool {
        matches!(self, PlayerKind::FirstPerson | PlayerKind::ThirdPerson)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlayerSettings {
    pub kind: PlayerKind,
    /// Metres a second.
    pub walk_speed: f32,
    pub run_speed: f32,
    /// Metres. 0 means no jumping.
    pub jump_height: f32,
    pub gravity: f32,
    pub height: f32,
    /// How far the camera is from the player. Not used in first person.
    pub camera_distance: f32,
    /// Top-down only: 90 looks straight down.
    pub camera_tilt: f32,
    /// Vertical field of view in degrees.
    pub fov: f32,
    /// How many times in a row the player can jump. 2 is a double jump.
    pub jumps: u32,
    /// How much the player can steer in the air. 1 is as much as on the ground.
    pub air_control: f32,
    /// Bobbing, dipping on landing, leaning and widening the view when running, from 0 (perfectly still) to 2.
    pub camera_motion: f32,
    /// What the built-in walking figure wears, from 1 to 8.
    pub outfit: u32,
    /// The id of an object that shows the player instead of the walking figure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<u32>,
    /// Dashes, slides, jumps off walls and the like. Nothing for a player who only walks, runs and jumps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agile: Option<Box<Agile>>,
}

/// One setting of fast movement: its name in files, its words in the editor, what it does, its range, and its unit.
pub struct AgileSetting {
    pub name: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// The editor's bar goes from the first to the second number, and files up to the third.
    pub range: (f32, f32, f32),
    pub unit: &'static str,
    pub of: fn(&mut Agile) -> &mut f32,
}

macro_rules! agile {
    ($($name:ident $usual:literal ($low:literal, $high:literal, $most:literal) $unit:literal $label:literal $about:literal;)*) => {
        /// What a player can do who moves fast.
        #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Agile { $(pub $name: f32),* }
        impl Default for Agile {
            fn default() -> Self {
                Self { $($name: $usual),* }
            }
        }
        pub const AGILE: &[AgileSetting] = &[$(AgileSetting { name: stringify!($name), label: $label, about: $about, range: ($low, $high, $most), unit: $unit, of: |a| &mut a.$name }),*];
    };
}

agile! {
    stamina 3.0 (0.0, 8.0, 50.0) "" "Stamina" "How many bars there are. A dash, an air dash, a jump out of a dash and a second jump in the air cost one, later wall jumps and dives half. 0 makes everything free";
    stamina_back 4.5 (0.5, 15.0, 120.0) " s" "Stamina back" "Seconds until one bar is back";
    dash 10.0 (0.0, 20.0, 100.0) " m" "Dash" "How far a dash along the ground goes. 0 for none";
    dash_seconds 0.68 (0.1, 1.5, 5.0) " s" "Dash takes" "How long a dash takes. Shorter is faster";
    air_dash 8.0 (0.0, 20.0, 100.0) " m" "Dash in the air" "How far it goes. A fifth of its speed is left at the end. 0 for none";
    air_dash_seconds 0.47 (0.1, 1.5, 5.0) " s" "Dash in the air takes" "How long it takes";
    air_dashes 1.0 (0.0, 5.0, 100.0) "" "Dashes in the air" "How many until the player lands again";
    dash_jump 2.87 (0.0, 8.0, 50.0) " m" "Jump out of a dash" "How high it goes for whoever presses jump around the middle of a dash, from 44 to 81 percent of it. Earlier or later is a slow, usual jump. 0 for none";
    dash_jump_speed 20.6 (0.0, 40.0, 100.0) " m/s" "Dash jump speed" "How fast that jump goes ahead";
    slide_from 8.9 (0.0, 20.0, 100.0) " m/s" "Slides from" "Whoever crouches at this speed slides, and on a hill at any speed. Just above running, so on the flat it takes a dash. 0 for none";
    slide_seconds 0.6 (0.0, 5.0, 60.0) " s" "Slides freely" "How long a slide on the flat hardly gets slower. Out of a dash it is longer";
    slide_drag 3.2 (0.0, 15.0, 100.0) "/s" "Slide slows" "How quickly a slide on the flat gets slower after that, as a part of its speed";
    slide_hill 21.6 (0.0, 60.0, 200.0) " m/s²" "Hills push" "How much a steep hill speeds up a slide. Gentle ones push less";
    crouch_speed 4.75 (0.0, 10.0, 100.0) " m/s" "Crouches" "How fast the player walks while crouching";
    wall_jump 4.4 (0.0, 10.0, 50.0) " m" "Wall jump" "How high a jump off a wall goes. Right after another one it is much lower, and as high as ever after a second and a quarter. 0 for none";
    wall_push 7.9 (0.0, 20.0, 100.0) " m/s" "Wall push" "How fast it goes away from the wall";
    wall_slide 15.2 (0.0, 20.0, 100.0) " m/s" "Slides down walls" "How fast a player falls who pushes against a wall. 0 falls as usual";
    wall_run 0.0 (0.0, 5.0, 60.0) " s" "Runs along walls" "How long a player runs along a wall who comes beside it fast in the air. Once for each wall until the next landing. 0 for none";
    mantle 3.4 (0.0, 6.0, 20.0) " m" "Climbs ledges" "How far above the feet an edge can be that the player climbs over with jump held. 0 for none";
    mantle_slide 13.97 (0.0, 30.0, 100.0) " m/s" "Slide off a ledge" "How fast a slide starts when crouch is held at the top of a climb, or pressed right after it. 0 for none";
    dive 12.7 (0.0, 60.0, 200.0) " m/s" "Dive" "How fast the player goes down after crouch was pressed twice in the air. 0 for none";
    roll 0.0 (0.0, 40.0, 200.0) " m/s" "Rolls from" "Whoever lands this fast with crouch held rolls, and turns the fall into speed. 0 for none";
    glide 0.0 (0.0, 10.0, 100.0) " m/s" "Glides" "How fast a player sinks who holds jump while falling. 0 for none";
    grip 4.0 (0.5, 15.0, 100.0) "" "Grip" "How quickly the player gets to full speed, stops, and gets back to running after a dash. Lower keeps speed longer";
    air_steer 2.0 (0.0, 20.0, 100.0) " m/s" "Steers in the air" "How much speed steering gives in the air. Turning while steering to that side goes round a corner without losing speed. Counts instead of the usual setting";
    top_speed 38.0 (5.0, 80.0, 200.0) " m/s" "Top speed" "Nobody gets faster than this along the ground";
}

impl Agile {
    fn check(&self) -> Result<(), String> {
        let mut own = *self;
        for s in AGILE {
            let low = if s.range.0 == 0.0 { 0.0 } else { s.range.0.min(0.1) };
            if !(low..=s.range.2).contains(&*(s.of)(&mut own)) {
                return Err(format!("{} of the player's agile setting must be from {low} to {}", s.name, s.range.2));
            }
        }
        Ok(())
    }
}

impl PlayerSettings {
    /// Switch fast movement on or off. What is still usual for walking changes to what fits fast movement, and back.
    pub fn quicken(&mut self, on: bool) {
        if on == self.agile.is_some() {
            return;
        }
        let usual = Self::default();
        let quick = Self { walk_speed: 8.8, run_speed: 8.8, jump_height: 1.43, gravity: 20.3, jumps: 2, camera_distance: 3.43, fov: 59.0, ..usual.clone() };
        let (from, to) = if on { (&usual, &quick) } else { (&quick, &usual) };
        let third = self.kind == PlayerKind::ThirdPerson;
        let all: [(&mut f32, f32, f32, bool); 6] = [
            (&mut self.walk_speed, from.walk_speed, to.walk_speed, true),
            (&mut self.run_speed, from.run_speed, to.run_speed, true),
            (&mut self.jump_height, from.jump_height, to.jump_height, true),
            (&mut self.gravity, from.gravity, to.gravity, true),
            (&mut self.camera_distance, from.camera_distance, to.camera_distance, third),
            (&mut self.fov, from.fov, to.fov, third),
        ];
        for (own, a, b, _) in all.into_iter().filter(|a| a.3) {
            if *own == a {
                *own = b;
            }
        }
        if self.jumps == from.jumps {
            self.jumps = to.jumps;
        }
        self.agile = on.then(Box::default);
    }
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            kind: PlayerKind::FirstPerson,
            walk_speed: 5.0,
            run_speed: 7.8,
            jump_height: 1.1,
            gravity: 17.0,
            height: 1.8,
            camera_distance: 4.5,
            camera_tilt: 60.0,
            fov: 72.0,
            jumps: 1,
            air_control: 0.35,
            camera_motion: 1.0,
            outfit: 1,
            body: None,
            agile: None,
        }
    }
}

/// Sounds that a scene makes by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SoundSettings {
    /// Of everything together, from 0 to 2.
    pub volume: f32,
    /// Steps, jumps and landings of the player, by what they stand on.
    pub movement: bool,
    /// Loose objects that fall or bump into something.
    pub impacts: bool,
    /// What can always be heard: the name of an endless sound, "auto" for one that fits the weather, or "none".
    pub ambience: String,
    /// The name of a piece from the studio, or of a sound file. "none" for no music.
    #[serde(skip_serializing_if = "no_music")]
    pub music: String,
    #[serde(skip_serializing_if = "whole")]
    pub music_volume: f32,
}

fn no_music(name: &str) -> bool {
    name.is_empty() || name == "none"
}
fn whole(v: &f32) -> bool {
    *v == 1.0
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self { volume: 1.0, movement: true, impacts: true, ambience: "auto".into(), music: "none".into(), music_volume: 1.0 }
    }
}

/// The menus and displays of a scene, by the names of files in the project's `menus` folder or of ready-made ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MenuSettings {
    /// What is there from the start, such as a title screen and a health bar.
    pub show: Vec<String>,
    /// What Escape and Start open. "none" for nothing.
    pub pause: String,
    /// The theme of every screen that doesn't choose one.
    pub theme: String,
}

impl Default for MenuSettings {
    fn default() -> Self {
        Self { show: vec![], pause: "pause".into(), theme: "clean".into() }
    }
}

impl MenuSettings {
    fn check(&self) -> Result<(), String> {
        if self.show.len() > 20 {
            return Err("a scene can show 20 screens from the start at most".into());
        }
        self.show.iter().chain([&self.pause]).try_for_each(|n| plain_name(n).map(drop))?;
        let known = crate::menu::theme::find(&self.theme).is_some();
        known.then_some(()).ok_or_else(|| format!("there is no theme '{}' for menus. There are: {}", self.theme, crate::menu::theme::names()))
    }
}

fn usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scene {
    pub name: String,
    /// Where the player's feet start, and the direction they face in degrees.
    pub spawn: [f32; 3],
    pub spawn_yaw: f32,
    #[serde(skip_serializing_if = "usual")]
    pub player: PlayerSettings,
    #[serde(skip_serializing_if = "usual")]
    pub sound: SoundSettings,
    #[serde(skip_serializing_if = "usual")]
    pub menus: MenuSettings,
    /// Feet of characters fit stairs and slopes. Scenes from before this stay as they were.
    #[serde(default = "no", skip_serializing_if = "std::ops::Not::not")]
    pub feet: bool,
    /// Scripts that run for the whole scene, not for one object.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<String>,
    pub environment: Environment,
    /// Ground that can be sculpted. Its shape lies beside the scene's file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<Land>,
    /// While playing, things further away than this many metres are put aside until somebody comes near. 0 keeps everything.
    #[serde(skip_serializing_if = "usual")]
    pub load_distance: f32,
    pub objects: Vec<Object>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cutscenes: Vec<crate::cutscene::Cutscene>,
    /// Set when the scene is a Roblox game: its Roblox scripts and the settings that only count there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roblox: Option<Box<crate::roblox::Place>>,
    /// Set when the game of the scene is a tactical shooter, which Play opens then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shooter: Option<Box<crate::shooter::Rules>>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            name: "Untitled".into(),
            spawn: [0.0, 0.05, 0.0],
            spawn_yaw: 0.0,
            player: PlayerSettings::default(),
            sound: SoundSettings::default(),
            menus: MenuSettings::default(),
            feet: true,
            scripts: vec![],
            environment: Environment::default(),
            land: None,
            load_distance: 0.0,
            objects: vec![],
            cutscenes: vec![],
            roblox: None,
            shooter: None,
        }
    }
}

const LIMIT: f32 = 10_000.0;

impl Scene {
    pub fn get(&self, id: u32) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Object> {
        self.objects.iter_mut().find(|o| o.id == id)
    }
    pub fn next_id(&self) -> u32 {
        self.objects.iter().map(|o| o.id).max().unwrap_or(0) + 1
    }
    pub fn add(&mut self, mut object: Object) -> u32 {
        object.id = self.next_id();
        let id = object.id;
        self.objects.push(object);
        id
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut scene: Scene =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(l) = &mut scene.land {
            l.load_beside(path)?;
        }
        scene.check()?;
        Ok(scene)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = match &self.land {
            Some(l) => serde_json::to_string_pretty(&Scene { land: Some(l.save_beside(path)?), ..self.clone() }),
            None => serde_json::to_string_pretty(self),
        }
        .map_err(|e| e.to_string())?;
        // Write beside the file first, so a crash never leaves half a scene.
        let temp = path.with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&temp, text)
            .and_then(|_| std::fs::rename(&temp, path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if self.land.is_none() {
            // Left over from before the land was removed.
            let _ = std::fs::remove_file(path.with_extension("land"));
        }
        Ok(())
    }
    /// Refuse values that would break physics or drawing.
    pub fn check(&self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        for o in &self.objects {
            if !ids.insert(o.id) {
                return Err(format!("two objects have the id {}", o.id));
            }
            check_object(o)?;
        }
        self.environment.check()?;
        if let Some(l) = &self.land {
            l.check()?;
        }
        if self.load_distance != 0.0 && !(40.0..=LIMIT).contains(&self.load_distance) {
            return Err("the load distance must be 0 for everything at once, or from 40 to 10000 m".into());
        }
        self.menus.check()?;
        if let Some(r) = &self.roblox {
            r.check()?;
        }
        if let Some(s) = &self.shooter {
            s.check()?;
        }
        if !self.spawn.iter().chain(&[self.spawn_yaw])
            .all(|v| v.is_finite() && v.abs() <= LIMIT)
        {
            return Err("the start point holds a number that is out of range".into());
        }
        let p = &self.player;
        let within = |name: &str, v: f32, low: f32, high: f32| {
            (low..=high).contains(&v).then_some(()).ok_or_else(|| format!("the player's {name} must be from {low} to {high}"))
        };
        within("walk_speed", p.walk_speed, 0.0, 200.0)?;
        within("run_speed", p.run_speed, 0.0, 200.0)?;
        within("jump_height", p.jump_height, 0.0, 100.0)?;
        within("gravity", p.gravity, 0.1, 200.0)?;
        within("height", p.height, 0.2, 20.0)?;
        within("camera_distance", p.camera_distance, 0.5, 500.0)?;
        within("camera_tilt", p.camera_tilt, 10.0, 90.0)?;
        within("fov", p.fov, 10.0, 130.0)?;
        within("jumps", p.jumps as f32, 0.0, 100.0)?;
        within("outfit", p.outfit as f32, 1.0, crate::kit::MAX_VARIANT as f32)?;
        within("air_control", p.air_control, 0.0, 1.0)?;
        within("camera_motion", p.camera_motion, 0.0, 2.0)?;
        if let Some(a) = &p.agile {
            a.check()?;
        }
        if !(0.0..=2.0).contains(&self.sound.volume) {
            return Err("the sound's volume must be from 0 to 2".into());
        }
        for s in &self.scripts {
            plain_name(s)?;
        }
        for (i, c) in self.cutscenes.iter().enumerate() {
            c.check()?;
            if self.cutscenes[..i].iter().any(|d| d.name == c.name) {
                return Err(format!("two cutscenes have the name '{}'", c.name));
            }
        }
        Ok(())
    }
}

pub fn check_object(o: &Object) -> Result<(), String> {
    if o.data.contains_key("roblox") {
        crate::roblox::write::check_data(o)?;
    }
    let ok = |v: &f32| v.is_finite() && v.abs() <= LIMIT;
    if !o.position.iter().chain(&o.rotation).chain(&[o.glow]).all(ok) {
        return Err(format!("'{}' has a number that is out of range", o.name));
    }
    if !o.size.iter().all(|v| ok(v) && *v >= 0.005) {
        return Err(format!("'{}': every size must be at least 0.005 m", o.name));
    }
    for name in [&o.script, &o.surface, &o.effect].into_iter().flatten() {
        plain_name(name)?;
    }
    if let Some(f) = &o.finish {
        f.check().map_err(|e| format!("'{}': {e}", o.name))?;
    }
    if !(0.02..=50.0).contains(&o.effect_size) || !ok(&o.effect_up) {
        return Err(format!("'{}': effect_size must be from 0.02 to 50", o.name));
    }
    if let Some(l) = &o.light {
        if !(0.0..=LIMIT).contains(&l.intensity)
            || !(0.1..=1000.0).contains(&l.range)
            || !(5.0..=160.0).contains(&l.angle)
        {
            return Err(format!(
                "'{}': the light needs a positive strength, a range of 0.1 to 1000 m and an angle of 5 to 160 degrees",
                o.name
            ));
        }
    }
    Ok(())
}

/// The first room: dark stone, one nearly white lamp, and fire as the only element.
pub fn default_room() -> Scene {
    use Material::*;
    let mut s = Scene {
        name: "The first room".into(),
        spawn: [0.0, 0.05, 5.6],
        spawn_yaw: 0.0,
        ..Default::default()
    };
    let obj = |name: &str, shape, material, position, size| Object {
        name: name.into(),
        shape,
        material,
        position,
        size,
        ..Default::default()
    };
    let turn = |mut o: Object, rotation| {
        o.rotation = rotation;
        o
    };
    let shell = |mut o: Object| {
        o.locked = true;
        o
    };
    let loose = |mut o: Object| {
        o.dynamic = true;
        o
    };
    let glow = |mut o: Object, g| {
        o.glow = g;
        o
    };

    // The room, 14 by 16 metres and 5 high.
    s.add(shell(obj("Floor", Shape::Box, Flagstone, [0.0, -0.25, 0.0], [14.0, 0.5, 16.0])));
    s.add(shell(obj("Ceiling", Shape::Box, Stone, [0.0, 5.25, 0.0], [14.0, 0.5, 16.0])));
    s.add(shell(obj("Wall north", Shape::Box, Stone, [0.0, 2.5, -8.25], [15.0, 5.0, 0.5])));
    s.add(shell(obj("Wall south", Shape::Box, Stone, [0.0, 2.5, 8.25], [15.0, 5.0, 0.5])));
    s.add(shell(obj("Wall west", Shape::Box, Stone, [-7.25, 2.5, 0.0], [0.5, 5.0, 16.0])));
    s.add(shell(obj("Wall east", Shape::Box, Stone, [7.25, 2.5, 0.0], [0.5, 5.0, 16.0])));

    for (i, (x, z)) in [(-4.6, -4.6), (4.6, -4.6), (-4.6, 3.4), (4.6, 3.4)].into_iter().enumerate() {
        let n = i + 1;
        s.add(obj(&format!("Column {n} base"), Shape::Box, Iron, [x, 0.2, z], [1.15, 0.4, 1.15]));
        s.add(obj(&format!("Column {n}"), Shape::Cylinder, Stone, [x, 2.5, z], [0.8, 4.3, 0.8]));
        s.add(obj(&format!("Column {n} collar"), Shape::Cylinder, Gold, [x, 0.47, z], [0.92, 0.14, 0.92]));
        s.add(obj(&format!("Column {n} top"), Shape::Box, Iron, [x, 4.8, z], [1.15, 0.4, 1.15]));
    }
    for (i, z) in [-4.6, 3.4].into_iter().enumerate() {
        s.add(obj(&format!("Beam {}", i + 1), Shape::Box, Iron, [0.0, 4.82, z], [14.0, 0.3, 0.5]));
    }

    // The heart of the room: old stone that fire has broken into.
    s.add(obj("Plinth step", Shape::Box, Flagstone, [0.0, 0.1, -2.2], [3.4, 0.2, 3.4]));
    s.add(obj("Plinth", Shape::Box, Stone, [0.0, 0.47, -2.2], [2.0, 0.54, 2.0]));
    s.add(obj("Plinth rim", Shape::Box, Gold, [0.0, 0.64, -2.2], [2.06, 0.05, 2.06]));
    s.add(turn(
        glow(obj("Ember heart", Shape::Crystal, EmberBasalt, [0.0, 2.05, -2.2], [0.95, 2.3, 0.95]), 1.0),
        [6.0, 20.0, -5.0],
    ));
    for (i, (p, z, r)) in [
        ([0.85, 1.35, -1.9], 0.26, [20.0, 40.0, 10.0]),
        ([-0.8, 1.7, -2.5], 0.20, [70.0, 10.0, 30.0]),
        ([0.65, 2.65, -2.6], 0.16, [10.0, 80.0, 50.0]),
        ([-0.62, 2.45, -1.75], 0.13, [40.0, 20.0, 80.0]),
        ([-0.45, 1.05, -1.5], 0.15, [15.0, 60.0, 25.0]),
    ]
    .into_iter()
    .enumerate()
    {
        s.add(turn(
            glow(obj(&format!("Ember shard {}", i + 1), Shape::Rock, EmberBasalt, p, [z * 1.5, z, z]), 0.7),
            r,
        ));
    }
    let mut ember = obj("Ember light", Shape::None, Stone, [0.0, 1.7, -2.2], [0.3; 3]);
    ember.solid = false;
    ember.light = Some(Light {
        element: Some("fire".into()),
        intensity: 9.0,
        range: 8.0,
        ..Default::default()
    });
    s.add(ember);

    // The main lamp. Nearly white, so materials keep their own colour.
    let mut lamp = turn(
        obj("Main lamp", Shape::Cylinder, Iron, [2.6, 4.55, 2.2], [0.5, 0.35, 0.5]),
        [35.0, 32.0, 0.0],
    );
    lamp.solid = false;
    lamp.light = Some(Light {
        kind: LightKind::Spot,
        color: Rgb::hex(0xfff2e0),
        element: None,
        intensity: 120.0,
        range: 18.0,
        angle: 116.0,
        shadows: true,
        bounce: true,
    });
    s.add(lamp);
    let mut fill = obj("Cool fill", Shape::None, Stone, [-3.4, 3.7, 4.8], [0.3; 3]);
    fill.solid = false;
    fill.light = Some(Light {
        color: Rgb::hex(0x9fb6d8),
        intensity: 7.0,
        range: 14.0,
        ..Default::default()
    });
    s.add(fill);
    let mut soft = obj("Soft light", Shape::None, Stone, [0.8, 3.6, -5.4], [0.3; 3]);
    soft.solid = false;
    soft.light = Some(Light { color: Rgb::hex(0xfff2e0), intensity: 8.0, range: 11.0, ..Default::default() });
    s.add(soft);

    // Things to walk around, climb and push.
    s.add(loose(obj("Steel crate", Shape::Box, Steel, [3.5, 0.5, 0.6], [1.0; 3])));
    s.add(loose(turn(obj("Steel crate small", Shape::Box, Steel, [3.4, 1.3, 0.7], [0.6; 3]), [0.0, 24.0, 0.0])));
    s.add(loose(turn(obj("Ceramic case", Shape::Box, Ceramic, [2.2, 0.35, 1.3], [1.3, 0.7, 0.7]), [0.0, -18.0, 0.0])));
    s.add(loose(obj("Gold sphere", Shape::Sphere, Gold, [-2.7, 1.16, 1.2], [0.42; 3])));
    s.add(loose(obj("Iron drum", Shape::Cylinder, Iron, [-5.6, 0.55, -1.2], [0.75, 1.1, 0.75])));
    s.add(loose(obj("Iron drum 2", Shape::Cylinder, Steel, [-5.5, 0.55, -2.2], [0.75, 1.1, 0.75])));

    s.add(obj("Bench top", Shape::Box, Walnut, [-3.0, 0.89, 1.2], [2.4, 0.12, 0.9]));
    for (i, x) in [-4.0, -2.0].into_iter().enumerate() {
        s.add(obj(&format!("Bench leg {}", i + 1), Shape::Box, Iron, [x, 0.415, 1.2], [0.12, 0.83, 0.8]));
    }
    for i in 0..4 {
        let h = 0.2 * (i + 1) as f32;
        let z = 5.6 + 0.42 * i as f32;
        s.add(obj(&format!("Step {}", i + 1), Shape::Box, Flagstone, [-5.4, h * 0.5, z], [2.4, h, 0.42]));
    }
    s.add(obj("Ledge", Shape::Box, Flagstone, [-5.4, 0.4, 7.45], [2.4, 0.8, 1.1]));
    for (i, (x, z, r)) in [(5.9, -6.9, 0.9), (5.1, -7.3, 0.5), (6.3, -6.0, 0.45), (-6.2, -6.8, 0.7)].into_iter().enumerate() {
        s.add(turn(
            obj(&format!("Rubble {}", i + 1), Shape::Rock, Stone, [x, r * 0.32, z], [r * 1.3, r * 0.9, r]),
            [10.0 * i as f32, 70.0 * i as f32, 0.0],
        ));
    }

    // A sword on the north wall, built from the same parts as everything else.
    let tilt = 14.0;
    s.add(shellless(turn(glow(obj("Sword blade", Shape::Box, EmberBasalt, [0.35, 3.02, -7.92], [2.3, 0.15, 0.035]), 1.0), [0.0, 0.0, tilt])));
    s.add(shellless(turn(obj("Sword guard", Shape::Cylinder, Gold, [-0.79, 2.735, -7.92], [0.26, 0.04, 0.26]), [0.0, 0.0, tilt + 90.0])));
    s.add(shellless(turn(obj("Sword grip", Shape::Box, Walnut, [-1.15, 2.645, -7.92], [0.68, 0.09, 0.055]), [0.0, 0.0, tilt])));
    s
}

fn shellless(mut o: Object) -> Object {
    o.solid = false;
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_movement_brings_its_speeds_along_and_takes_them_back() {
        let mut p = PlayerSettings { kind: PlayerKind::ThirdPerson, jump_height: 3.0, ..Default::default() };
        let before = p.clone();
        p.quicken(true);
        assert!(p.agile.is_some() && p.run_speed == 8.8 && p.jumps == 2 && p.jump_height == 3.0, "{p:?}");
        let on = p.clone();
        p.quicken(true);
        assert_eq!(p, on);
        p.quicken(false);
        assert_eq!(p, before);
    }

    #[test]
    fn default_room_is_valid_and_survives_saving() {
        let room = default_room();
        room.check().unwrap();
        let text = serde_json::to_string(&room).unwrap();
        assert_eq!(serde_json::from_str::<Scene>(&text).unwrap(), room);
    }

    #[test]
    fn colours_read_and_write() {
        assert_eq!(Rgb::parse("#ff5a10").unwrap().to_string(), "#ff5a10");
        assert!(Rgb::parse("ff5a10").is_none() && Rgb::parse("#ff5a1").is_none() && Rgb::parse("#ééé").is_none());
    }

    #[test]
    fn bad_numbers_are_refused() {
        let mut o = Object::default();
        o.size[0] = 0.0;
        assert!(check_object(&o).is_err());
        let mut o = Object::default();
        o.position[1] = f32::NAN;
        assert!(check_object(&o).is_err());
    }
}
