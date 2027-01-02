//! Surfaces that move and shine by themselves, for skins of weapons and for charms: the colours of the parts, and patterns laid over them.
//!
//! The graphics card works the patterns out from the place and the time alone, in `shaders/living.wgsl`, which has the same list of kinds.
//! It is a shader of its own that is only made when such a thing is there, so everything else stays as quick as before.

use crate::assets::{Model, WORN};
use crate::scene::{Material, Rgb};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MAX_LAYERS: usize = 4;
/// So many numbers in fours go to the graphics card.
pub const SIZE: usize = 10 + MAX_LAYERS * 5;

/// The parts that have a colour of their own, in the order of their numbers.
pub const PAINTS: [(&str, &str); 6] = [
    ("main", "the large shells"),
    ("second", "the grip, the stock and smaller shells"),
    ("metal", "barrel, bolts and frames"),
    ("dark", "what lies deeper: rubber, seams and frames"),
    ("accent", "small coloured pieces"),
    ("glow", "what shines"),
];
/// What keeps its own colour.
pub const KEPT: u32 = 7;

/// Every pattern with what it looks like.
pub const KINDS: [(&str, &str); 16] = [
    ("flow", "warped clouds that drift, as of ink, lava or smoke"),
    (
        "veins",
        "thin cracks along which light beats from the grip to the muzzle",
    ),
    (
        "stars",
        "points of light that lie below the surface and shift with the view",
    ),
    (
        "plates",
        "six-sided tiles with lit gaps, lighting up in waves",
    ),
    (
        "shift",
        "two colours that change with the angle one looks from, as on a beetle or oil",
    ),
    (
        "wave",
        "a band of light that runs from the grip to the muzzle",
    ),
    (
        "circuit",
        "straight lines and rings with sparks running along them",
    ),
    ("fire", "flames that climb from below"),
    (
        "crystal",
        "broken facets with bright edges that glint as the view turns",
    ),
    ("stripes", "straight bands across the direction in way"),
    ("camo", "soft patches in two tones"),
    ("marble", "fine lines as in polished stone"),
    (
        "fade",
        "one colour that goes over into what is below it, along the weapon, or upwards with way [0, 1, 0]",
    ),
    (
        "scales",
        "overlapping scales with a shimmer running over them",
    ),
    ("dots", "rows of dots that grow and shrink"),
    ("edges", "the narrow outer edges alone"),
];

/// A number of a layer: its name, what it does, and from where to where it goes.
pub struct Knob {
    pub name: &'static str,
    pub about: &'static str,
    pub low: f32,
    pub high: f32,
}
pub const KNOBS: [Knob; 7] = [
    Knob {
        name: "scale",
        about: "how fine the pattern is. 1 repeats about every 10 cm",
        low: 0.05,
        high: 12.0,
    },
    Knob {
        name: "speed",
        about: "how quickly it moves. 0 stands still",
        low: -6.0,
        high: 6.0,
    },
    Knob {
        name: "width",
        about: "how much of the surface it covers",
        low: 0.0,
        high: 1.0,
    },
    Knob {
        name: "paint",
        about: "how much of its colour it lays on, 0 for light alone",
        low: 0.0,
        high: 1.0,
    },
    Knob {
        name: "glow",
        about: "how strongly it shines. 2 is soft, 8 is bright",
        low: 0.0,
        high: 30.0,
    },
    Knob {
        name: "raise",
        about: "how far it stands out of the surface, or below 0 is cut into it, in millimetres",
        low: -3.0,
        high: 3.0,
    },
    Knob {
        name: "rough",
        about: "how dull it is: 0.05 is wet, 0.9 is chalk",
        low: 0.02,
        high: 1.0,
    },
];

fn all_paints() -> Vec<String> {
    vec!["main".into(), "second".into()]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    pub kind: String,
    /// The parts it lies on.
    pub on: Vec<String>,
    pub color: Rgb,
    pub color2: Rgb,
    pub scale: f32,
    pub speed: f32,
    /// Where it drifts to: ahead, up and to the right.
    pub way: [f32; 3],
    pub width: f32,
    pub paint: f32,
    pub glow: f32,
    pub raise: f32,
    pub rough: f32,
    /// How much brighter it gets for a moment with every shot.
    pub wakes: f32,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            kind: "flow".into(),
            on: all_paints(),
            color: Rgb::hex(0x3a6cff),
            color2: Rgb::hex(0xbfe4ff),
            scale: 1.0,
            speed: 0.3,
            way: [1.0, 0.0, 0.0],
            width: 0.5,
            paint: 0.8,
            glow: 1.0,
            raise: 0.0,
            rough: 0.35,
            wakes: 1.0,
        }
    }
}
impl Layer {
    pub fn knob(&mut self, name: &str) -> Option<&mut f32> {
        Some(match name {
            "scale" => &mut self.scale,
            "speed" => &mut self.speed,
            "width" => &mut self.width,
            "paint" => &mut self.paint,
            "glow" => &mut self.glow,
            "raise" => &mut self.raise,
            "rough" => &mut self.rough,
            _ => return None,
        })
    }
}

/// The paint of one kind of part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Paint {
    pub color: Rgb,
    pub material: Material,
    /// How metallic and how dull it is, instead of what the material says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metal: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rough: Option<f32>,
    /// How many times smaller the grain of the material is. In the hand 6 to 12 is right, as materials are made for walls.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fine: Option<f32>,
}
impl Default for Paint {
    fn default() -> Self {
        Self {
            color: Rgb::hex(0x414853),
            material: Material::Polymer,
            metal: None,
            rough: None,
            fine: None,
        }
    }
}

/// The colours and patterns of something.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Coat {
    pub paints: BTreeMap<String, Paint>,
    pub layers: Vec<Layer>,
}

impl Coat {
    pub fn check(&self) -> Result<(), String> {
        let known = |p: &String| PAINTS.iter().any(|k| k.0 == p);
        let names = || PAINTS.map(|p| p.0).join(", ");
        if let Some(p) = self.paints.keys().find(|p| !known(p)) {
            return Err(format!("there is no paint '{p}'. There are: {}", names()));
        }
        for (n, p) in &self.paints {
            if [p.metal, p.rough]
                .into_iter()
                .flatten()
                .any(|v| !(0.0..=1.0).contains(&v))
            {
                return Err(format!(
                    "metal and rough of the paint '{n}' must be from 0 to 1"
                ));
            }
            if p.fine.is_some_and(|f| !(0.2..=200.0).contains(&f)) {
                return Err(format!("fine of the paint '{n}' must be from 0.2 to 200"));
            }
        }
        if self.layers.len() > MAX_LAYERS {
            return Err(format!("there can be {MAX_LAYERS} layers at most"));
        }
        for (i, l) in self.layers.iter().enumerate() {
            if !KINDS.iter().any(|k| k.0 == l.kind) {
                return Err(format!(
                    "layer {i}: there is no pattern '{}'. There are: {}",
                    l.kind,
                    KINDS.map(|k| k.0).join(", ")
                ));
            }
            if let Some(p) = l.on.iter().find(|p| !known(p)) {
                return Err(format!(
                    "layer {i}: there is no paint '{p}' to lie on. There are: {}",
                    names()
                ));
            }
            let mut l = l.clone();
            for k in &KNOBS {
                let v = *l.knob(k.name).unwrap();
                if !(k.low..=k.high).contains(&v) {
                    return Err(format!(
                        "layer {i}: {} is {v}, and must be from {} to {}",
                        k.name, k.low, k.high
                    ));
                }
            }
            if l.way.iter().any(|v| !v.is_finite() || v.abs() > 10.0)
                || !(0.0..=10.0).contains(&l.wakes)
            {
                return Err(format!(
                    "layer {i}: way goes from -10 to 10, and wakes from 0 to 10"
                ));
            }
        }
        Ok(())
    }

    fn paint(&self, slot: usize) -> Paint {
        let usual = |color, material| Paint {
            color: Rgb::hex(color),
            material,
            metal: None,
            rough: None,
            fine: None,
        };
        self.paints
            .get(PAINTS[slot].0)
            .cloned()
            .unwrap_or_else(|| match slot {
                0 => usual(0x414853, Material::Polymer),
                1 => usual(0x2b303a, Material::Polymer),
                2 => usual(0x8a919b, Material::Steel),
                3 => usual(0x1b1e25, Material::Polymer),
                4 => usual(0xd8a850, Material::Gold),
                _ => usual(0x9fe8ff, Material::Glowing),
            })
    }
    /// The code of a triangle in this paint. The lowest bit of each colour tells the shader which paint it is.
    pub fn code(&self, slot: usize) -> u32 {
        let p = self.paint(slot);
        mark(
            crate::assets::part_code(p.material, Some(p.color)),
            slot as u32,
        )
    }
    pub fn fine(&self, slot: usize) -> f32 {
        self.paint(slot).fine.unwrap_or(1.0)
    }
    pub fn color(&self, slot: usize) -> Rgb {
        self.paint(slot).color
    }

    /// Everything about it, for AI tools.
    pub fn explain() -> String {
        let list = |all: &[(&str, &str)]| {
            all.iter()
                .map(|(n, a)| format!("    {n:<9} {a}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        format!(
            "  paints       the colour of each kind of part: {{\"main\": {{\"color\": \"#20242c\", \"material\": \"ceramic\", \"metal\": 0.2, \"rough\": 0.3}}, ..}}\n{}\n    materials: {}. Gold, iron and steel are metallic. metal and rough, from 0 to 1, can be left out. fine makes the grain of the material so many times smaller, 6 to 12 for something in the hand\n  layers       up to {MAX_LAYERS} patterns over them, the first one at the bottom:\n    {{\"kind\": \"flow\", \"on\": [\"main\"], \"color\": \"#ff5a10\", \"color2\": \"#ffd27a\", \"scale\": 1, \"speed\": 0.3, \"width\": 0.5, \"paint\": 0.8, \"glow\": 2}}\n{}\n  numbers of a layer, and from where to where they go\n{}\n    {:<9} where it drifts: ahead, up, to the right\n    {:<9} how much brighter it gets for a moment with every shot, 0 to 10",
            list(&PAINTS),
            Material::ALL
                .iter()
                .filter_map(|m| serde_json::to_value(m).ok()?.as_str().map(str::to_string))
                .collect::<Vec<_>>()
                .join(", "),
            list(&KINDS),
            KNOBS
                .iter()
                .map(|k| format!("    {:<9} {} ({} to {})", k.name, k.about, k.low, k.high))
                .collect::<Vec<_>>()
                .join("\n"),
            "way",
            "wakes"
        )
    }
    pub fn facts(&self) -> Value {
        json!({ "moves": self.layers.iter().any(|l| l.speed != 0.0), "shines": self.layers.iter().any(|l| l.glow > 0.0) })
    }
}

pub fn mark(code: u32, slot: u32) -> u32 {
    (code & !0x01_01_01) | (slot & 1) | (slot & 2) << 7 | (slot & 4) << 14
}

/// A coat on one model, as the graphics card needs it.
#[derive(Clone, Debug)]
pub struct Living {
    coat: Arc<Coat>,
    /// The middle of the model on the bench, and how far the whole thing reaches: back, front, below and above.
    middle: Vec3,
    reach: [f32; 4],
    /// The colour of the line along which it appears, and nothing.
    pub front: [f32; 4],
}

impl Living {
    pub fn data(&self) -> [[f32; 4]; SIZE] {
        let mut d = [[0.0; 4]; SIZE];
        d[0] = self.middle.extend(self.coat.layers.len() as f32).to_array();
        d[1] = self.reach;
        for slot in 0..PAINTS.len() {
            let p = self.coat.paint(slot);
            let (metal, rough) = (p.metal, p.rough);
            if metal.is_some() || rough.is_some() {
                let usual = if matches!(
                    p.material,
                    Material::Gold | Material::Steel | Material::Iron
                ) {
                    (1.0, 0.35)
                } else {
                    (0.0, 0.5)
                };
                d[2 + slot] = [metal.unwrap_or(usual.0), rough.unwrap_or(usual.1), 0.0, 1.0];
            }
        }
        for (i, l) in self.coat.layers.iter().enumerate() {
            let kind = KINDS.iter().position(|k| k.0 == l.kind).unwrap_or(0) as f32;
            let on =
                l.on.iter()
                    .filter_map(|p| PAINTS.iter().position(|k| k.0 == p))
                    .fold(0u32, |m, s| m | 1 << s);
            let at = 10 + i * 5;
            d[at] = [kind, on as f32, l.scale, l.speed];
            d[at + 1] = l.color.linear().extend(l.paint).to_array();
            d[at + 2] = l.color2.linear().extend(l.glow).to_array();
            d[at + 3] = [l.way[0], l.way[1], l.way[2], l.width];
            d[at + 4] = [l.raise, l.wakes, l.rough, 0.0];
        }
        d
    }
}

/// Let a model wear a coat. Its triangles carry the codes of `Coat::code` already. `reach` is that of the whole thing in metres on the bench: back, front, below, above.
pub fn wear(model: &mut Model, coat: &Arc<Coat>, reach: [f32; 4]) {
    let c = model.centre;
    let front = coat
        .layers
        .iter()
        .max_by(|a, b| a.glow.total_cmp(&b.glow))
        .map_or(Rgb::hex(0x9fe8ff), |l| l.color2)
        .linear()
        .extend(0.0)
        .to_array();
    let living = Living {
        coat: coat.clone(),
        middle: Vec3::new(c.z, c.y, -c.x),
        reach,
        front,
    };
    model.mesh.groups = vec![(0..model.mesh.indices.len() as u32, 0)];
    model.surfaces = vec![crate::surface::Surface {
        living: Some(Arc::new(living)),
        ..Default::default()
    }];
}

/// Which paint a triangle has that was made in the plain colours `FROM`, or in a colour of its own.
pub fn slot_of(part: u32, from: &[u32; 6]) -> u32 {
    let (color, material) = (part & 0xff_ffff, (part >> 24) & 15);
    if let Some(i) = from.iter().position(|c| *c == color) {
        return i as u32;
    }
    let [_, r, g, b] = color.to_be_bytes().map(u32::from);
    let (light, gap) = ((r * 3 + g * 6 + b) / 10, r.max(g).max(b) - r.min(g).min(b));
    if material == Material::Glowing as u32
        || material == Material::Ceramic as u32
        || gap > 40
        || light < 0x1a
    {
        KEPT
    } else if material == Material::Steel as u32 || light > 0x60 {
        2
    } else {
        3
    }
}

/// Repaint triangles that were made in the colours `from`.
pub fn repaint(part: u32, from: &[u32; 6], coat: &Coat) -> u32 {
    let slot = slot_of(part, from);
    if slot == KEPT {
        mark(part, KEPT)
    } else {
        coat.code(slot as usize) | part & WORN
    }
}
