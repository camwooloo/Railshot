//! The abilities of an agent, without video or sound. Each agent has its own rules on top of this; the application only knows the kit:
//! it hands in the keys, moves the player with what the kit asks for and plays the events by their names, which are the ones in the
//! file of the agent (tools/extractor/Weapons/Weapon.Abilities.cs of the original).
pub mod jett;
pub mod own;
pub mod own_view;
pub mod view;

use crate::math::*;
use crate::physics::collision::World;
use crate::player::movement::{Command, Player};

/// Places in `Kit::slots`, by the keys of the game.
pub const C: usize = 0;
pub const Q: usize = 1;
pub const E: usize = 2;
pub const X: usize = 3;
pub const ABILITIES: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AbilitySlot {
    pub charges: i32,
    pub most: i32,
    /// Can be used now, or is being used.
    pub ready: bool,
    /// What is in the hands.
    pub held: bool,
    /// Seconds until there is one again; 0: it doesn't come back with time.
    pub wait: f32,
}

#[derive(Clone, Debug)]
pub struct AbilityInput {
    pub down: [bool; ABILITIES],
    pub clicked: [bool; ABILITIES],
    /// The two buttons of the mouse.
    pub fire: bool,
    pub burst: bool,
    /// A weapon was asked for.
    pub leaves: bool,
    /// Some life is missing.
    pub hurt: bool,
    pub eye: Vec3,
    pub look: Vec3,
    /// What the feet were asked to do.
    pub moves: Command,
}

impl Default for AbilityInput {
    fn default() -> Self {
        Self {
            down: [false; ABILITIES],
            clicked: [false; ABILITIES],
            fire: false,
            burst: false,
            leaves: false,
            hurt: true,
            eye: Vec3::default(),
            look: vec3(1.0, 0.0, 0.0),
            moves: Command::default(),
        }
    }
}

// Projectile_Wushu_4_SmokeZone: opens, stays and closes.
const RADIUS: f32 = 335.0;
const LASTS: f32 = 2.5;
const OPENS: f32 = 0.6;
const CLOSES: f32 = 0.5;

/// What sight does not go through, and bullets do.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmokeCloud {
    pub id: i32,
    pub center: Vec3,
    pub age: f32,
    /// Not the one of the game: see `own`.
    pub own: bool,
}

impl SmokeCloud {
    const OWN_RADIUS: f32 = 370.0;
    const OWN_LASTS: f32 = 9.0;
    const OWN_OPENS: f32 = 0.45;
    const OWN_CLOSES: f32 = 0.9;

    pub fn radius(&self) -> f32 {
        if self.own {
            // it bursts open and then still grows a little
            let t = (self.age / Self::OWN_OPENS).min(1.0);
            let opens = 1.0 - (1.0 - t).powi(3);
            let closes = ((self.age - Self::OWN_LASTS) / Self::OWN_CLOSES).clamp(0.0, 1.0);
            return Self::OWN_RADIUS * opens * (1.0 - closes * closes);
        }
        if self.age >= LASTS {
            let t = (self.age - LASTS) / CLOSES;
            return RADIUS
                * if t < 0.7 {
                    1.0
                } else {
                    ((0.78 - t) / 0.08).clamp(0.0, 1.0)
                };
        }
        let t = self.age / OPENS;
        RADIUS
            * if t >= 1.0 {
                1.0
            } else if t < 0.17931 {
                curve_piece(t, (0.0, 0.0, 1.4857), (0.17931, 0.28, 0.0))
            } else if t < 0.35 {
                curve_piece(t, (0.17931, 0.28, 0.0), (0.35, 0.2, 0.0))
            } else if t < 0.8 {
                0.2
            } else {
                curve_piece(t, (0.8, 0.2, 0.0), (1.0, 1.0, 0.0))
            }
    }
    /// Seconds until it starts to vanish.
    pub fn left(&self) -> f32 {
        let lasts = if self.own { Self::OWN_LASTS } else { LASTS };
        (lasts - self.age).max(0.0)
    }
    pub fn gone(&self) -> bool {
        let whole = if self.own {
            Self::OWN_LASTS + Self::OWN_CLOSES
        } else {
            LASTS + CLOSES
        };
        self.age >= whole
    }
}

/// Something thrown that is still in the air.
#[derive(Clone, Copy, Debug, Default)]
pub struct Thrown {
    pub id: i32,
    pub pos: Vec3,
    pub before: Vec3,
    pub vel: Vec3,
    pub age: f32,
    /// How much it has been turning; from 1 on it sounds the same.
    pub yawing: f32,
    pub pitching: f32,
}

/// Shots of an ability that hits as a bullet does.
#[derive(Clone, Copy, Debug)]
pub struct AbilityShot {
    pub count: i32,
    /// Degrees.
    pub spread: f32,
    pub from: Vec3,
    pub dir: Vec3,
    /// Which of what is held left first: the hands may already have something else.
    pub first: i32,
}

/// An explosion, which hurts less the further away somebody is, and nobody behind a wall.
#[derive(Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub radius: f32,
    /// In its middle.
    pub most: f32,
}

impl Blast {
    pub fn damage(&self, away: f32) -> f32 {
        let t = (away / self.radius).clamp(0.0, 1.0);
        self.most * (1.0 - t * t).max(0.0)
    }
}

#[derive(Clone, Debug)]
pub struct AbilityEvent {
    pub name: &'static str,
    /// Of the thing it is about.
    pub id: i32,
    pub at: Vec3,
    /// Of its sounds.
    pub strength: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Points {
    pub now: i32,
    pub most: i32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Kills {
    pub now: i32,
    pub needed: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Timer {
    pub left: f32,
    /// 0: none.
    pub whole: f32,
}

/// What every agent has, to be shown and heard.
#[derive(Clone, Debug)]
pub struct Kit {
    /// Nothing is spent. In a match it always is, and only the round and the kills give it back.
    pub endless: bool,
    pub slots: [AbilitySlot; ABILITIES],
    pub ultimate: Points,
    /// Of the ability that comes back with kills.
    pub recharge: Kills,
    /// Of the bar over the abilities.
    pub timer: Timer,
    /// From 0, looking straight ahead, to 1, turning: the air sounds different.
    pub turning: f32,
    /// Of what is in the hands; -1: nothing that is counted.
    pub ammo: i32,
    pub magazine: i32,
    pub clouds: Vec<SmokeCloud>,
    pub thrown: Vec<Thrown>,
    /// Whoever reads them empties the list.
    pub events: Vec<AbilityEvent>,
    /// The same.
    pub shots: Vec<AbilityShot>,
    pub blasts: Vec<Blast>,
    /// Of what is thrown, the one that will explode.
    pub charge: Option<i32>,
    /// Life to be given to the player.
    pub heals: f32,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            endless: false,
            slots: Default::default(),
            ultimate: Points::default(),
            recharge: Kills::default(),
            timer: Timer::default(),
            turning: 0.0,
            ammo: -1,
            magazine: 0,
            clouds: Vec::new(),
            thrown: Vec::new(),
            events: Vec::new(),
            shots: Vec::new(),
            blasts: Vec::new(),
            charge: None,
            heals: 0.0,
        }
    }
}

impl Kit {
    fn say_of(&mut self, name: &'static str, id: i32, at: Vec3, strength: f32) {
        self.events.push(AbilityEvent {
            name,
            id,
            at,
            strength,
        });
    }
    fn say(&mut self, name: &'static str) {
        self.say_of(name, 0, Vec3::default(), 1.0);
    }
}

pub trait AbilityKit: Send {
    fn kit(&self) -> &Kit;
    fn kit_mut(&mut self) -> &mut Kit;
    /// Of what is seen and heard of it.
    fn file(&self) -> &'static str;
    /// Another round: everything is back.
    fn refill(&mut self);
    /// The player died: what was in the hands is lost.
    fn drop_all(&mut self);
    /// Before a step of the movement: what the abilities do to it. It changes nothing, because the camera asks for it between two steps.
    fn push(&self, c: &mut Command, player: &Player, world: &World, dt: f32);
    /// After it.
    fn step(&mut self, input: &AbilityInput, player: &Player, world: &World, dt: f32);
    fn killed(&mut self, by_ability: bool);
    /// The weapon is away.
    fn takes_hands(&self) -> bool;
    /// And cannot be asked for.
    fn blocks_weapons(&self) -> bool;
    /// Of the speed, while it takes the hands.
    fn weapon_factor(&self) -> f32 {
        1.0
    }
}

/// By the name of its file; `None`: none yet. `own`: everybody has the one that isn't the game's.
pub fn kit_of(agent: &str, own: bool) -> Option<Box<dyn AbilityKit>> {
    if own {
        return Some(Box::new(own::Own::default()));
    }
    (agent == "Wushu").then(|| Box::new(jett::Jett::default()) as _)
}

/// A piece of a curve of the game: two points, each with its time, its value and its slope.
pub fn curve_piece(t: f32, a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    let ((t0, v0, s0), (t1, v1, s1)) = (a, b);
    let d = t1 - t0;
    let u = ((t - t0) / d).clamp(0.0, 1.0);
    let u2 = u * u;
    let u3 = u2 * u;
    (2.0 * u3 - 3.0 * u2 + 1.0) * v0
        + (u3 - 2.0 * u2 + u) * d * s0
        + (3.0 * u2 - 2.0 * u3) * v1
        + (u3 - u2) * d * s1
}
