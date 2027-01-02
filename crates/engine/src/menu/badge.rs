//! Badges, ranks and emblems: layers of bevelled metal, gems and glass that come together on a timeline.
//!
//! A badge is a file in the project's `badges` folder (`badges/NAME.json`), drawn in a field that goes from -100 to 100
//! both ways. Its layers are worked out once, on another thread while a game runs. After that a badge is a handful of
//! textured shapes, and one that rests costs as much as a picture.

pub mod bake;
pub mod guide;
pub mod play;
pub mod shape;
pub mod tools;

use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

const MOST: usize = 60;

fn usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

macro_rules! words {
    ($(#[$about:meta])* $name:ident: $($(#[$note:meta])* $v:ident = $text:literal),+ $(,)?) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$note])* $v),+ }
        impl $name {
            /// All of them with the words for people.
            pub const ALL: &'static [(Self, &'static str)] = &[$((Self::$v, $text)),+];
        }
    };
}

words!(
    /// How light lies on a surface.
    Finish:
    #[default]
    Metal = "Metal",
    Brushed = "Brushed",
    Smooth = "Enamel",
    Gem = "Cut gem",
    Glass = "Glass",
    Flat = "Flat",
);

words!(
    /// What a layer or the whole badge does.
    What:
    /// Pieces close together.
    #[default]
    Join = "Close together",
    Appear = "Fade in",
    /// Comes from `x`, `y`, `turn` and `size` to its place.
    Arrive = "Fly in",
    Flash = "Flash",
    Glow = "Glow",
    Rings = "Rings",
    Sparks = "Sparks",
    /// A light runs along the edge.
    Trace = "Edge light",
    Shine = "Shine across",
    Shake = "Shake",
    Sound = "Sound",
    /// Pieces fly apart and are gone.
    Shatter = "Break apart",
);

impl What {
    /// It decides where a layer is, and what it is like before.
    pub fn places(self) -> bool {
        matches!(
            self,
            Self::Join | Self::Appear | Self::Arrive | Self::Shatter
        )
    }
}

words!(
    /// A ready timeline.
    Style:
    #[default]
    Assemble = "Assemble",
    Pop = "Pop",
    Grand = "Grand",
    Calm = "Calm",
);

words!(
    Cut:
    #[default]
    Halves = "Left and right",
    Stacked = "Top and bottom",
    Quarters = "Quarters",
    Shards = "Shards",
);

words!(
    Ease:
    Even = "Even",
    Start = "Slow start",
    #[default]
    End = "Slow end",
    Both = "Slow both ends",
    /// Waits, then shuts with force.
    Snap = "Snap",
    /// Goes a little too far and comes back.
    Spring = "Spring",
    Bounce = "Bounce",
);

impl Ease {
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Even => t,
            Self::Start => t * t * t,
            Self::End => 1.0 - (1.0 - t).powi(3),
            Self::Both => t * t * (3.0 - 2.0 * t),
            Self::Snap => {
                // A breath outwards first.
                if t < 0.35 {
                    -0.12 * (t / 0.35 * std::f32::consts::PI).sin()
                } else {
                    ((t - 0.35) / 0.65).powi(4)
                }
            }
            Self::Spring => 1.0 - (-6.5 * t).exp() * (t * 11.0).cos() * (1.0 - t),
            Self::Bounce => {
                let b = |t: f32| 7.5625 * t * t;
                if t < 0.3636 {
                    b(t)
                } else if t < 0.7273 {
                    b(t - 0.5455) + 0.75
                } else if t < 0.9091 {
                    b(t - 0.8182) + 0.9375
                } else {
                    b(t - 0.9545) + 0.984_375
                }
            }
        }
    }
}

/// One shape of a badge. Later ones are in front.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub id: String,
    /// One of `shape::NAMES`, a filled icon as "icon:crown", or "path".
    pub shape: String,
    /// For the shape "path": an outline as in SVG files, in the units of the badge.
    #[serde(skip_serializing_if = "usual")]
    pub path: String,
    #[serde(skip_serializing_if = "usual")]
    pub x: f32,
    #[serde(skip_serializing_if = "usual")]
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(skip_serializing_if = "usual")]
    pub turn: f32,
    /// Corners of a star or polygon, and teeth of a gear.
    #[serde(skip_serializing_if = "usual")]
    pub points: u32,
    /// How deep the sides of a star go in, from 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<f32>,
    /// Round corners.
    #[serde(skip_serializing_if = "usual")]
    pub round: f32,
    /// Sides curve inwards below 0 and outwards above 0.
    #[serde(skip_serializing_if = "usual")]
    pub bend: f32,
    /// Only a frame of this width.
    #[serde(skip_serializing_if = "usual")]
    pub hollow: f32,

    /// So many of them: around a circle with this radius over `spread` degrees, or in a row `apart` from each other.
    #[serde(skip_serializing_if = "usual")]
    pub copies: u32,
    #[serde(skip_serializing_if = "usual")]
    pub around: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread: Option<f32>,
    /// Where the middle of the arc is, in degrees from the top.
    #[serde(skip_serializing_if = "usual")]
    pub start: f32,
    #[serde(skip_serializing_if = "usual")]
    pub apart: f32,
    /// The same on the other side, as for wings.
    #[serde(skip_serializing_if = "usual")]
    pub mirror: bool,

    pub material: String,
    /// A colour of its own in place of that of the material.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    #[serde(skip_serializing_if = "usual")]
    pub finish: Finish,
    /// How wide the slope at the edge is.
    pub depth: f32,
    /// The slope goes down instead of up.
    #[serde(skip_serializing_if = "usual")]
    pub sunk: bool,
    /// The left half darker and the right half lighter, like a folded plate. From 0 to 1.
    #[serde(skip_serializing_if = "usual")]
    pub fold: f32,
    /// Brighter above 1, darker below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bright: Option<f32>,
    /// The bright line at the edge.
    pub edge: f32,
    #[serde(skip_serializing_if = "usual")]
    pub shadow: f32,
    #[serde(skip_serializing_if = "usual")]
    pub glow: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub solid: Option<f32>,
    #[serde(skip_serializing_if = "usual")]
    pub hidden: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            id: String::new(),
            shape: "hexagon".into(),
            path: String::new(),
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
            turn: 0.0,
            points: 0,
            inner: None,
            round: 0.0,
            bend: 0.0,
            hollow: 0.0,
            copies: 0,
            around: 0.0,
            spread: None,
            start: 0.0,
            apart: 0.0,
            mirror: false,
            material: "gold".into(),
            color: None,
            finish: Finish::Metal,
            depth: 8.0,
            sunk: false,
            fold: 0.0,
            bright: None,
            edge: 1.2,
            shadow: 0.0,
            glow: 0.0,
            solid: None,
            hidden: false,
        }
    }
}

/// Something that happens on the timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Move {
    /// Nothing for the whole badge.
    #[serde(skip_serializing_if = "usual")]
    pub layer: String,
    #[serde(rename = "do")]
    pub what: What,
    /// When it starts and how long it takes, in seconds.
    pub at: f32,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub long: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ease: Option<Ease>,
    #[serde(skip_serializing_if = "usual")]
    pub cut: Cut,
    /// How far pieces, rings and sparks go.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub far: Option<f32>,
    /// How many shards, rings or sparks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// Where something comes from.
    #[serde(skip_serializing_if = "usual")]
    pub x: f32,
    #[serde(skip_serializing_if = "usual")]
    pub y: f32,
    #[serde(skip_serializing_if = "usual")]
    pub turn: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    /// How much can be seen before, from 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<f32>,
    /// How strong a flash, glow, shine or shake is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// Sparks gather instead of flying away.
    #[serde(skip_serializing_if = "usual")]
    pub inwards: bool,
    /// Comes again after so many seconds, for as long as the badge is there.
    #[serde(skip_serializing_if = "usual")]
    pub again: f32,
    /// The name of a sound.
    #[serde(skip_serializing_if = "usual")]
    pub sound: String,
}

impl Default for Move {
    fn default() -> Self {
        Self {
            layer: String::new(),
            what: What::Join,
            at: 0.0,
            long: None,
            ease: None,
            cut: Cut::Halves,
            far: None,
            count: None,
            x: 0.0,
            y: 0.0,
            turn: 0.0,
            size: None,
            before: None,
            power: None,
            color: None,
            inwards: false,
            again: 0.0,
            sound: String::new(),
        }
    }
}

impl Move {
    pub fn long(&self) -> f32 {
        self.long.unwrap_or(match self.what {
            What::Join => 0.45,
            What::Appear => 0.3,
            What::Arrive => 0.5,
            What::Flash => 0.5,
            What::Glow => 1.2,
            What::Rings => 0.9,
            What::Sparks => 0.9,
            What::Trace => 1.1,
            What::Shine => 0.7,
            What::Shake => 0.35,
            What::Sound => 0.1,
            What::Shatter => 0.7,
        })
    }
    pub fn end(&self) -> f32 {
        self.at + self.long()
    }
    pub fn ease(&self) -> Ease {
        self.ease.unwrap_or(match self.what {
            What::Join => Ease::Snap,
            What::Arrive => Ease::Spring,
            What::Trace | What::Shine => Ease::Both,
            _ => Ease::End,
        })
    }
    pub fn far(&self) -> f32 {
        self.far.unwrap_or(match self.what {
            What::Join => 16.0,
            What::Shatter => 70.0,
            What::Rings => 24.0,
            What::Shake => 5.0,
            _ => 55.0,
        })
    }
    pub fn count(&self) -> u32 {
        self.count.unwrap_or(match self.what {
            What::Rings => 2,
            What::Sparks => 10,
            _ => 7,
        })
    }
    pub fn before(&self) -> f32 {
        self.before
            .unwrap_or(if self.what == What::Join { 0.4 } else { 0.0 })
    }
    pub fn power(&self) -> f32 {
        self.power.unwrap_or(1.0)
    }
    /// How far it is at a time, from 0 to 1. Nothing before, after and between two rounds.
    pub fn part(&self, t: f32) -> Option<f32> {
        let long = self.long().max(0.001);
        let mut t = t - self.at;
        if t < 0.0 {
            return None;
        }
        if self.again > 0.0 && !self.what.places() {
            t %= self.again.max(long);
        }
        (t < long).then_some(t / long)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Badge {
    /// What it is for, in a few words.
    #[serde(skip_serializing_if = "usual")]
    pub about: String,
    /// From the back to the front.
    pub layers: Vec<Layer>,
    #[serde(skip_serializing_if = "usual")]
    pub moves: Vec<Move>,
}

impl Badge {
    pub fn get(&self, id: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
    /// When everything that happens once is over.
    pub fn length(&self) -> f32 {
        self.moves
            .iter()
            .filter(|m| m.again == 0.0 || m.what.places())
            .map(Move::end)
            .fold(0.0, f32::max)
    }
    /// Something moves at this time.
    pub fn busy(&self, t: f32) -> bool {
        t < self.length()
            || self
                .moves
                .iter()
                .any(|m| m.again > 0.0 && m.part(t).is_some())
    }
    /// In how many seconds something moves again, after a time at which nothing does.
    pub fn next(&self, t: f32) -> Option<f32> {
        if self.busy(t) {
            return None;
        }
        self.moves
            .iter()
            .filter(|m| m.again > 0.0 && !m.what.places())
            .map(|m| {
                if t < m.at {
                    m.at - t
                } else {
                    let round = m.again.max(m.long());
                    round - (t - m.at) % round
                }
            })
            .min_by(f32::total_cmp)
    }
    /// Give it a whole timeline that fits its layers: what lies flat comes first, then frames close, then the rest arrives.
    pub fn animate(&mut self, style: Style) {
        self.moves.clear();
        let area = |l: &Layer| l.w * l.h;
        let Some(big) = self
            .layers
            .iter()
            .filter(|l| !l.hidden)
            .max_by(|a, b| area(a).total_cmp(&area(b)))
            .map(|l| l.id.clone())
        else {
            return;
        };
        let most = self.get(&big).map_or(1.0, area);
        let add = |all: &mut Vec<Move>, layer: &str, what: What, at: f32, f: &dyn Fn(&mut Move)| {
            let mut m = Move {
                layer: layer.into(),
                what,
                at: (at * 100.0).round() / 100.0,
                ..Default::default()
            };
            f(&mut m);
            all.push(m);
        };
        let mut all = vec![];
        let hit = match style {
            Style::Assemble | Style::Grand => 0.55,
            Style::Pop => 0.3,
            Style::Calm => 0.8,
        };
        let (mut frames, mut late) = (0, 0);
        for l in self.layers.iter().filter(|l| !l.hidden) {
            let large = area(l) > most * 0.3;
            match style {
                Style::Calm => {
                    add(&mut all, &l.id, What::Appear, late as f32 * 0.09, &|m| {
                        m.long = Some(0.6)
                    });
                    late += 1;
                }
                Style::Pop => {
                    add(&mut all, &l.id, What::Arrive, late as f32 * 0.06, &|m| {
                        m.size = Some(0.0)
                    });
                    late += 1;
                }
                _ if l.finish == Finish::Glass && large => {
                    add(&mut all, &l.id, What::Appear, 0.0, &|m| {
                        m.before = Some(0.3)
                    })
                }
                _ if large && frames < 3 => {
                    let cut = Cut::ALL[if style == Style::Grand {
                        [2, 3, 0][frames]
                    } else {
                        [0, 1, 2][frames]
                    }]
                    .0;
                    add(&mut all, &l.id, What::Join, 0.1, &|m| m.cut = cut);
                    frames += 1;
                }
                _ => {
                    let turn = if late % 2 == 0 { 0.0 } else { 90.0 };
                    add(
                        &mut all,
                        &l.id,
                        What::Arrive,
                        hit + 0.05 + late as f32 * 0.09,
                        &|m| (m.size, m.turn) = (Some(0.2), turn),
                    );
                    late += 1;
                }
            }
        }
        let strong = match style {
            Style::Grand => 1.3,
            Style::Calm => 0.4,
            _ => 0.9,
        };
        if style != Style::Calm {
            add(&mut all, "", What::Flash, hit, &|m| m.power = Some(strong));
            add(&mut all, "", What::Rings, hit, &|m| {
                m.count = (style == Style::Grand).then_some(3)
            });
            add(&mut all, "", What::Sparks, hit, &|m| {
                m.count = Some(if style == Style::Grand { 18 } else { 9 })
            });
        }
        add(&mut all, "", What::Glow, hit, &|m| m.power = Some(strong));
        if style == Style::Grand {
            add(&mut all, "", What::Shake, hit, &|_| {});
        }
        add(&mut all, "", What::Sound, hit, &|m| {
            m.sound = if style == Style::Grand {
                "level-up"
            } else {
                "ui-confirm"
            }
            .into()
        });
        add(&mut all, "", What::Trace, hit + 0.3, &|_| {});
        add(&mut all, "", What::Shine, hit + 0.8, &|_| {});
        self.moves = all;
    }
    pub fn free_id(&self, like: &str) -> String {
        let base = like
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end_matches('-');
        let base = if base.is_empty() { "layer" } else { base };
        std::iter::once(base.to_string())
            .chain((2..).map(|i| format!("{base}-{i}")))
            .find(|n| self.get(n).is_none())
            .unwrap_or_default()
    }
    /// Sounds that start after `from` and up to `to`.
    pub fn sounds(&self, from: f32, to: f32) -> Vec<String> {
        self.moves
            .iter()
            .filter(|m| m.what == What::Sound && !m.sound.is_empty() && m.at > from && m.at <= to)
            .map(|m| m.sound.clone())
            .collect()
    }

    pub fn check(&self) -> Result<(), String> {
        if self.layers.len() > MOST || self.moves.len() > MOST * 2 {
            return Err(format!(
                "a badge can have {MOST} layers and {} moves at most",
                MOST * 2
            ));
        }
        let mut seen = std::collections::HashSet::new();
        for l in &self.layers {
            let bad = |why: &str| Err(format!("layer '{}': {why}", l.id));
            if l.id.is_empty() || l.id.len() > 64 {
                return Err("every layer needs an id of up to 64 letters".into());
            }
            if !seen.insert(&l.id) {
                return bad("there are two with this id");
            }
            let all = [
                l.x,
                l.y,
                l.w,
                l.h,
                l.turn,
                l.inner.unwrap_or(0.0),
                l.round,
                l.bend,
                l.hollow,
                l.around,
                l.spread.unwrap_or(0.0),
                l.start,
                l.apart,
                l.depth,
                l.fold,
                l.bright.unwrap_or(1.0),
                l.edge,
                l.shadow,
                l.glow,
                l.solid.unwrap_or(1.0),
            ];
            if all.iter().any(|v| !v.is_finite() || v.abs() > 1000.0) {
                return bad("it has a number that is out of range");
            }
            if l.w < 1.0 || l.h < 1.0 || l.w > 400.0 || l.h > 400.0 {
                return bad("w and h go from 1 to 400");
            }
            if [
                l.round,
                l.hollow,
                l.around,
                l.depth,
                l.edge,
                l.shadow,
                l.glow,
                l.fold,
                l.bright.unwrap_or(1.0),
            ]
            .iter()
            .any(|v| *v < 0.0)
            {
                return bad(
                    "round, hollow, around, depth, edge, shadow, glow, fold and bright can't be below 0",
                );
            }
            if l.bend.abs() > 1.0
                || !(0.0..=1.0).contains(&l.solid.unwrap_or(1.0))
                || !(0.0..=1.0).contains(&l.inner.unwrap_or(0.5))
            {
                return bad("bend goes from -1 to 1, solid and inner from 0 to 1");
            }
            if l.copies > 64 || l.points > 64 {
                return bad("there are too many copies or points");
            }
            if bake::material(&l.material).is_none() {
                return bad(&format!(
                    "there is no material '{}'. There are: {}",
                    l.material,
                    bake::MATERIALS.map(|m| m.0).join(", ")
                ));
            }
            shape::check(l).or_else(|e| bad(&e))?;
        }
        for (i, m) in self.moves.iter().enumerate() {
            let bad = |why: &str| Err(format!("move {}: {why}", i + 1));
            if !m.layer.is_empty() && self.get(&m.layer).is_none() {
                return bad(&format!("there is no layer '{}'", m.layer));
            }
            let all = [
                m.at,
                m.long(),
                m.far(),
                m.x,
                m.y,
                m.turn,
                m.size.unwrap_or(1.0),
                m.before(),
                m.power(),
                m.again,
            ];
            if all.iter().any(|v| !v.is_finite() || v.abs() > 2000.0)
                || m.at < 0.0
                || m.at > 60.0
                || !(0.01..=60.0).contains(&m.long())
                || m.again < 0.0
                || m.far() < 0.0
                || m.size.is_some_and(|s| !(0.0..=10.0).contains(&s))
            {
                return bad("it has a number that is out of range");
            }
            if m.count() > 60
                || m.count() < 1
                || !(0.0..=1.0).contains(&m.before())
                || !(0.0..=3.0).contains(&m.power())
            {
                return bad("count goes from 1 to 60, before from 0 to 1 and power from 0 to 3");
            }
        }
        Ok(())
    }
}

pub struct Ready {
    pub name: &'static str,
    source: &'static str,
}
macro_rules! ready {
    ($($name:literal),* $(,)?) => { &[$(Ready { name: $name, source: include_str!(concat!("badge/ready/", $name, ".json")) }),*] };
}
/// Badges that come with the engine, the ranks from the lowest to the highest first.
pub const READY: &[Ready] = ready!(
    "rank-iron",
    "rank-bronze",
    "rank-silver",
    "rank-gold",
    "rank-emerald",
    "rank-sapphire",
    "rank-amethyst",
    "rank-ruby",
    "rank-diamond",
    "rank-legend",
    "medal",
    "level-star",
    "guardian",
    "first-win",
    "crowned",
    "tally-1",
    "tally-2",
    "tally-3",
    "tally-4",
    "tally-5",
    "tally-last",
    "tally-head",
    "orrery-1",
    "orrery-2",
    "orrery-3",
    "orrery-4",
    "orrery-5",
    "orrery-last",
    "orrery-head",
    "ember-1",
    "ember-2",
    "ember-3",
    "ember-4",
    "ember-5",
    "ember-last",
    "ember-head",
    "paper-1",
    "paper-2",
    "paper-3",
    "paper-4",
    "paper-5",
    "paper-last",
    "paper-head"
);

impl Ready {
    pub fn badge(&self) -> Result<Badge, String> {
        serde_json::from_str(self.source).map_err(|e| format!("{}: {e}", self.name))
    }
}

pub fn read(v: &Value) -> Result<Badge, String> {
    let b: Badge =
        serde_json::from_value(v.clone()).map_err(|e| format!("the badge can't be read: {e}"))?;
    b.check()?;
    Ok(b)
}
pub fn own(folder: &Path) -> Vec<String> {
    super::own(folder)
}
/// Every badge that a menu of this project can show: the ready ones in their order, then its own.
pub fn names(folder: &Path) -> Vec<String> {
    let mine = own(folder);
    READY
        .iter()
        .map(|r| r.name.to_string())
        .chain(
            mine.into_iter()
                .filter(|n| !READY.iter().any(|r| r.name == n)),
        )
        .collect()
}
pub fn load(folder: &Path, name: &str) -> Result<Badge, String> {
    let file = folder.join(format!("{}.json", crate::assets::plain_name(name)?));
    match (
        std::fs::read_to_string(&file),
        READY.iter().find(|r| r.name == name),
    ) {
        (Ok(text), _) => {
            let b: Badge =
                serde_json::from_str(&text).map_err(|e| format!("badges/{name}.json: {e}"))?;
            b.check().map_err(|e| format!("badges/{name}.json: {e}"))?;
            Ok(b)
        }
        (_, Some(r)) => r.badge(),
        _ => Err(format!(
            "there is no badge '{name}'. There are: {}",
            names(folder).join(", ")
        )),
    }
}
pub fn save(folder: &Path, name: &str, b: &Badge) -> Result<(), String> {
    b.check()?;
    super::write(folder, name, json!(b))?;
    play::forget();
    Ok(())
}

/// Change a badge by a list of steps, as AI tools do. Nothing is changed if one of them fails.
pub fn change(old: &Badge, ops: &Value) -> Result<Badge, String> {
    let ops = ops.as_array().ok_or("'changes' must be a list")?;
    let mut b = old.clone();
    for (i, op) in ops.iter().enumerate() {
        step(&mut b, op).map_err(|e| format!("change {}: {e}", i + 1))?;
    }
    b.check()?;
    Ok(b)
}

fn step(b: &mut Badge, op: &Value) -> Result<(), String> {
    let find = |b: &Badge| {
        let id = op["id"].as_str().ok_or("'id' is needed")?;
        b.layers.iter().position(|l| l.id == id).ok_or_else(|| {
            format!(
                "there is no layer '{id}'. There are: {}",
                b.layers
                    .iter()
                    .map(|l| l.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
    };
    let number = |b: &Badge| {
        op["index"]
            .as_u64()
            .map(|i| i as usize)
            .filter(|i| *i < b.moves.len())
            .ok_or(format!(
                "'index' must be the place of a move, from 0 to {}",
                b.moves.len().saturating_sub(1)
            ))
    };
    match op["op"].as_str().unwrap_or("") {
        "about" => b.about = op["about"].as_str().unwrap_or("").into(),
        "add" => {
            let mut l: Layer = super::patch(&Layer::default(), &op["layer"], "layer")?;
            if l.id.is_empty() {
                l.id = b.free_id(l.shape.rsplit(':').next().unwrap_or("layer"));
            }
            let place = match op["before"].as_str() {
                Some(n) => b
                    .layers
                    .iter()
                    .position(|l| l.id == n)
                    .ok_or(format!("there is no layer '{n}'"))?,
                None => b.layers.len(),
            };
            b.layers.insert(place, l);
        }
        "update" => {
            let i = find(b)?;
            let old = b.layers[i].id.clone();
            b.layers[i] = super::patch(&b.layers[i], &op["set"], "set")?;
            let new = b.layers[i].id.clone();
            b.moves
                .iter_mut()
                .filter(|m| m.layer == old)
                .for_each(|m| m.layer = new.clone());
        }
        "update_all" => {
            // One change for every layer, such as another material for the whole badge.
            for l in &mut b.layers {
                *l = super::patch(l, &op["set"], "set")?;
            }
        }
        "recolor" => {
            let (from, to) = (
                op["from"]
                    .as_str()
                    .ok_or("'from' is needed: the name of a material")?,
                op["to"]
                    .as_str()
                    .ok_or("'to' is needed: the name of a material")?,
            );
            b.layers
                .iter_mut()
                .filter(|l| l.material == from)
                .for_each(|l| l.material = to.into());
        }
        "delete" => {
            let i = find(b)?;
            let gone = b.layers.remove(i).id;
            b.moves.retain(|m| m.layer != gone);
        }
        "order" => {
            let i = find(b)?;
            let to = op["to"]
                .as_u64()
                .ok_or("'to' must be the new place, counted from 0 at the back")?
                as usize;
            let l = b.layers.remove(i);
            b.layers.insert(to.min(b.layers.len()), l);
        }
        "add_move" => b
            .moves
            .push(super::patch(&Move::default(), &op["move"], "move")?),
        "update_move" => {
            let i = number(b)?;
            b.moves[i] = super::patch(&b.moves[i], &op["set"], "set")?;
        }
        "delete_move" => {
            let i = number(b)?;
            b.moves.remove(i);
        }
        "animate" => b.animate(
            serde_json::from_value(op["style"].clone())
                .map_err(|_| "'style' must be assemble, pop, grand or calm")?,
        ),
        "moves" => {
            b.moves =
                serde_json::from_value(op["moves"].clone()).map_err(|e| format!("'moves': {e}"))?
        }
        o => {
            return Err(format!(
                "'{o}' is no change. There are: about, add, update, update_all, recolor, delete, order, add_move, update_move, delete_move, moves, animate"
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_badges_are_whole_and_changes_work() {
        for r in READY {
            let b = r.badge().unwrap();
            b.check().unwrap_or_else(|e| panic!("{}: {e}", r.name));
            assert!(
                b.layers.len() > 2 && (1.0..6.0).contains(&b.length()),
                "{} {}",
                r.name,
                b.length()
            );
            assert_eq!(
                read(&super::super::tidy(json!(b))).unwrap().layers.len(),
                b.layers.len()
            );
        }
        let b = READY[3].badge().unwrap();
        let first = b.layers[0].id.clone();
        let n = change(&b, &json!([{ "op": "add", "layer": { "id": "mine", "shape": "star", "points": 6 } }, { "op": "update", "id": first, "set": { "id": "back", "w": 150 } }, { "op": "recolor", "from": "gold", "to": "ruby" }, { "op": "add_move", "move": { "layer": "mine", "do": "shine", "at": 2, "again": 4 } }])).unwrap();
        assert!(
            n.get("mine").is_some()
                && n.get("back").unwrap().w == 150.0
                && n.layers
                    .iter()
                    .all(|l| l.id == "mine" || l.material != "gold")
        );
        assert!(!n.busy(60.5 * 4.0) || n.moves.last().unwrap().part(6.1).is_some());
        for (s, _) in Style::ALL {
            let n = change(&b, &json!([{ "op": "animate", "style": s }])).unwrap();
            assert!(n.moves.len() > b.layers.len() && n.length() < 4.0);
        }
        assert!(
            change(
                &b,
                &json!([{ "op": "add", "layer": { "material": "cheese" } }])
            )
            .unwrap_err()
            .contains("there is no material")
        );
        assert!(
            change(
                &b,
                &json!([{ "op": "add_move", "move": { "layer": "nobody" } }])
            )
            .is_err()
        );
        let gone = change(&n, &json!([{ "op": "delete", "id": "mine" }])).unwrap();
        assert_eq!(gone.moves.len(), b.moves.len());
    }

    #[test]
    fn moves_start_and_end_where_they_should() {
        for (e, _) in Ease::ALL {
            assert!(
                e.at(0.0).abs() < 0.01 && (e.at(1.0) - 1.0).abs() < 0.01,
                "{e:?}"
            );
        }
    }
}
