//! Small things that hang on a weapon and swing with it. One is a file `charms/NAME.json`: a few solids in the paints and patterns of
//! `living.rs`, in centimetres, hanging below where its cord is tied. `ready/gun.luau` lets it swing.

use super::{
    PREFIX,
    skin::{PLAIN, SHAPES, shape},
    turn,
};
use crate::assets::{Model, WORN};
use crate::kept::Kept;
use crate::kit::{Maker, finish};
use crate::living::{Coat, Layer, PAINTS, Paint, wear};
use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MAX_SOLIDS: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Solid {
    pub shape: String,
    pub paint: String,
    /// Where its middle is: to the right, up and to the front, as one looks at the charm. Up is below 0, as it hangs.
    pub at: [f32; 3],
    /// Wide, high and deep.
    pub size: [f32; 3],
    pub turn: [f32; 3],
    /// The same once more on the other side.
    pub mirror: bool,
}
impl Default for Solid {
    fn default() -> Self {
        Self {
            shape: "orb".into(),
            paint: "main".into(),
            at: [0.0, -1.5, 0.0],
            size: [1.0; 3],
            turn: [0.0; 3],
            mirror: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Charm {
    pub about: String,
    pub paints: BTreeMap<String, Paint>,
    pub layers: Vec<Layer>,
    /// How long the cord is.
    pub cord: f32,
    pub solids: Vec<Solid>,
}
impl Default for Charm {
    fn default() -> Self {
        Self {
            about: String::new(),
            paints: BTreeMap::new(),
            layers: vec![],
            cord: 1.6,
            solids: vec![],
        }
    }
}

const READY: [(&str, &str); 8] = [
    ("little-ghost", include_str!("charms/little-ghost.json")),
    ("sleepy-cat", include_str!("charms/sleepy-cat.json")),
    ("tin-rocket", include_str!("charms/tin-rocket.json")),
    ("toadstool", include_str!("charms/toadstool.json")),
    ("lucky-die", include_str!("charms/lucky-die.json")),
    ("moon-lantern", include_str!("charms/moon-lantern.json")),
    ("star-jar", include_str!("charms/star-jar.json")),
    ("tea-robot", include_str!("charms/tea-robot.json")),
];

impl Kept for Charm {
    const FOLDER: &'static str = "charms";
    const ONE: &'static str = "charm";
    fn ready() -> &'static [(&'static str, &'static str)] {
        &READY
    }
    fn check(&self) -> Result<(), String> {
        self.coat().check()?;
        if !(0.3..=6.0).contains(&self.cord) {
            return Err("cord goes from 0.3 to 6 cm".into());
        }
        if self.solids.len() > MAX_SOLIDS {
            return Err(format!("there can be {MAX_SOLIDS} solids at most"));
        }
        for (i, s) in self.solids.iter().enumerate() {
            if !SHAPES.iter().any(|k| k.0 == s.shape) {
                return Err(format!(
                    "solid {i}: there is no shape '{}'. There are: {}",
                    s.shape,
                    SHAPES.map(|s| s.0).join(", ")
                ));
            }
            if !PAINTS.iter().any(|k| k.0 == s.paint) {
                return Err(format!(
                    "solid {i}: there is no paint '{}'. There are: {}",
                    s.paint,
                    PAINTS.map(|s| s.0).join(", ")
                ));
            }
            if s.size.iter().any(|v| !(0.03..=8.0).contains(v))
                || s.at.iter().any(|v| !(-10.0..=10.0).contains(v))
                || s.turn.iter().any(|v| !v.is_finite())
            {
                return Err(format!(
                    "solid {i}: size goes from 0.03 to 8 cm, and at from -10 to 10"
                ));
            }
        }
        Ok(())
    }
}

pub const MODEL: &str = "charm";
pub fn model_name(charm: &str) -> String {
    format!("{PREFIX}{MODEL}/{charm}")
}

pub fn is(model: &str) -> bool {
    model
        .strip_prefix(PREFIX)
        .and_then(|m| m.strip_prefix(MODEL))
        .is_some_and(|m| m.starts_with('/'))
}

impl Charm {
    fn coat(&self) -> Coat {
        Coat {
            paints: self.paints.clone(),
            layers: self.layers.clone(),
        }
    }
    pub fn make(&self) -> Result<Model, String> {
        let coat = Arc::new(self.coat());
        let mut m = Maker::new(5, 1);
        let paint =
            |m: &mut Maker, slot: usize| m.paint(crate::scene::Material::Polymer, PLAIN[slot]);
        // The front of it looks to the left side of the weapon, which is the one that the player sees.
        m.turned(Vec3::ZERO, turn(), |m| {
            m.turned(
                Vec3::ZERO,
                Quat::from_rotation_y(std::f32::consts::PI),
                |m| {
                    m.scaled(Vec3::ZERO, Vec3::splat(0.01), |m| {
                        paint(m, 2);
                        m.lump(Vec3::ZERO, Vec3::splat(0.17), 2, 0.0, false);
                        paint(m, 3);
                        m.bar(Vec3::ZERO, Vec3::NEG_Y * self.cord, 0.05, 8);
                        paint(m, 4);
                        m.lathe_at(
                            Vec3::NEG_Y * (self.cord * 0.55 + 0.12),
                            &[(0.06, 0.0), (0.15, 0.06), (0.15, 0.2), (0.06, 0.26)],
                            14,
                        );
                        paint(m, 2);
                        m.lathe_at(
                            Vec3::NEG_Y * (self.cord + 0.1),
                            &[
                                (0.0, 0.0),
                                (0.2, 0.0),
                                (0.22, 0.06),
                                (0.16, 0.2),
                                (0.06, 0.24),
                            ],
                            16,
                        );
                        m.wears = true;
                        for s in &self.solids {
                            paint(m, PAINTS.iter().position(|p| p.0 == s.paint).unwrap_or(0));
                            let t = Vec3::from(s.turn) * std::f32::consts::PI / 180.0;
                            for way in if s.mirror {
                                &[1.0f32, -1.0][..]
                            } else {
                                &[1.0][..]
                            } {
                                let at = Vec3::from(s.at) * Vec3::new(*way, 1.0, 1.0)
                                    - Vec3::Y * self.cord;
                                let rot =
                                    Quat::from_euler(EulerRot::YXZ, t.y * way, t.x, t.z * way);
                                m.turned(at, rot, |m| {
                                    m.turned(Vec3::NEG_Y * s.size[1] * 0.5, Quat::IDENTITY, |m| {
                                        shape(m, &s.shape, s.size.into())
                                    })
                                });
                            }
                        }
                    })
                },
            )
        });
        for t in &mut m.tris {
            let slot = PLAIN
                .iter()
                .position(|c| *c == t.part & 0xff_ffff)
                .unwrap_or(0);
            t.part = coat.code(slot) | t.part & WORN;
        }
        let mut model = finish(m, "charm")?;
        let (c, h) = (model.centre, model.size * 0.5);
        wear(
            &mut model,
            &coat,
            [c.z - h.z, c.z + h.z, c.y - h.y, c.y + h.y],
        );
        Ok(model)
    }
    pub fn facts(&self) -> Value {
        json!({ "about": self.about, "solids": self.solids.len() })
    }
}

pub fn guide() -> String {
    format!(
        "A charm is a file charms/NAME.json: a few solids in centimetres that hang on a weapon and swing with it. write_skin with \"kind\": \"charm\" makes one, change_skin changes parts of it,
and preview_skin shows it from two sides, all with that kind. To hang it on a weapon: {{\"op\": \"weapons\", \"list\": [{{\"name\": \"rifle\", \"charm\": \"little-ghost\"}}]}}.
  {{\"about\": \"what it is\", \"cord\": 1.6, \"paints\": {{..}}, \"layers\": [..], \"solids\": [
    {{\"shape\": \"orb\", \"paint\": \"main\", \"at\": [0, -1.2, 0], \"size\": [2.2, 2.2, 2], \"turn\": [0, 0, 0], \"mirror\": false}}, ..]}}
  solids       up to {MAX_SOLIDS}. at is the middle: to the right, up and to the front, with 0 at the end of the cord, so up is below 0. size is wide, high and deep.
               turn is in degrees around the axes to the right, up and to the front. mirror makes it once more on the other side, for eyes, ears and arms.
               A charm is about 2 to 4 cm large. Let solids run into each other, and give a face large eyes, as it is seen small
  shapes       {}
{}",
        SHAPES.map(|s| format!("{} ({})", s.0, s.1)).join(", "), Coat::explain()
    )
}
