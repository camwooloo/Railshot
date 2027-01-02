//! Clothes cut from flat pieces of cloth and sewn together, the way a tailor does it. A garment is `garments/NAME.json`:
//! the pieces with their outlines in metres, and which edges are sewn to which. The engine lets it fall on a body, where the
//! cloth finds its own folds (`kit/anime/sewn.rs`), and it moves by itself from then on (`cloth.rs`).

pub mod cut;
pub mod tools;

use crate::assets::plain_name;
use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "garments";
/// How many a character wears over each other.
pub const MOST_WORN: usize = 4;

/// What a piece of cloth lies on before it is sewn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum On {
    #[default]
    Torso,
    Arms,
    Legs,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Made {
    /// The outline is one half, and the other half is its mirror image.
    Fold,
    /// Once for the left side and once for the right.
    Pair,
    Single,
}
/// A point of an outline: how far to the side, how high, and the name of the edge that begins there. Points without a name are on a curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Point {
    Corner(f32, f32, String),
    Curve(f32, f32),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Piece {
    pub on: On,
    /// Where its middle line lies on the body, in degrees from the front towards her left. 180 is the back.
    pub turn: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<Made>,
    pub outline: Vec<Point>,
    /// The name of its cloth. The first one of the garment when left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fabric: Option<String>,
    /// 1 lies over those with 0, and so on.
    pub layer: u8,
    /// It hangs free even where it lies close to the body, as a cape does.
    pub loose: bool,
    /// The most degrees of the body that it goes around.
    pub spread: f32,
    /// Turns the pattern and the shine of its cloth, in degrees.
    pub grain: f32,
}
impl Default for Piece {
    fn default() -> Self {
        Self { on: On::Torso, turn: 0.0, cut: None, outline: vec![], fabric: None, layer: 0, loose: false, spread: 360.0, grain: 0.0 }
    }
}
impl Piece {
    pub fn made(&self) -> Made {
        self.cut.unwrap_or(if self.on == On::Torso { Made::Fold } else { Made::Pair })
    }
}

macro_rules! kinds {
    ($(#[$m:meta])* $name:ident { $($(#[$d:meta])* $v:ident $word:literal $about:literal,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$d])* $v,)* }
        impl $name {
            pub const ALL: &[(Self, &'static str, &'static str)] = &[$((Self::$v, $word, $about),)*];
        }
    };
}
kinds!(Kind {
    Satin "satin" "smooth and shiny, in soft folds",
    Silk "silk" "thin and light, with a quiet shine",
    Chiffon "chiffon" "thin silk that can be seen through",
    Brocade "brocade" "stiff and woven with a shining pattern in the second colour",
    Velvet "velvet" "heavy and soft, bright where it turns away",
    #[default] Cotton "cotton" "matt and light, for shirts and summer dresses",
    Linen "linen" "matt, with threads that can be seen",
    Wool "wool" "thick and heavy, for coats and trousers",
    Denim "denim" "stiff twill with pale threads",
    Leather "leather" "stiff, with a soft shine",
    Knit "knit" "soft ribs that stretch",
});
kinds!(Pattern {
    #[default] Plain "plain" "one colour",
    Stripes "stripes" "stripes that run up and down",
    Bands "bands" "stripes that go around",
    Checks "checks" "a gingham check",
    Tartan "tartan" "wide and narrow lines that cross",
    Dots "dots" "round dots in rows",
    Leaves "leaves" "twigs with leaves",
    Diamonds "diamonds" "a grid of diamonds",
});

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stuff {
    pub kind: Kind,
    pub color: Rgb,
    /// The colour of its pattern.
    pub second: Rgb,
    pub pattern: Pattern,
    /// Metres until the pattern repeats.
    pub repeat: f32,
    /// From 0 to 1, instead of what is usual for its kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stiff: Option<f32>,
}
impl Default for Stuff {
    fn default() -> Self {
        Self { kind: Kind::Cotton, color: Rgb::hex(0xe8e2d6), second: Rgb::hex(0x6d7f92), pattern: Pattern::Plain, repeat: 0.12, stiff: None }
    }
}
impl Stuff {
    /// How stiff it is, how much the air gets hold of it, and how thick it is.
    pub fn nature(&self) -> [f32; 3] {
        let [stiff, air, thick] = match self.kind {
            Kind::Satin => [0.35, 4.2, 0.0055],
            Kind::Silk => [0.20, 7.0, 0.0050],
            Kind::Chiffon => [0.10, 11.0, 0.0060],
            Kind::Brocade => [0.72, 3.0, 0.0065],
            Kind::Velvet => [0.50, 2.6, 0.0070],
            Kind::Cotton => [0.45, 4.5, 0.0055],
            Kind::Linen => [0.55, 4.0, 0.0055],
            Kind::Wool => [0.65, 2.2, 0.0080],
            Kind::Denim => [0.78, 2.4, 0.0070],
            Kind::Leather => [0.85, 1.8, 0.0070],
            Kind::Knit => [0.25, 3.0, 0.0070],
        };
        [self.stiff.unwrap_or(stiff), air, thick]
    }
}

/// A band of other cloth along an edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Band {
    pub along: Vec<String>,
    pub wide: f32,
    pub fabric: String,
}
impl Default for Band {
    fn default() -> Self {
        Self { along: vec![], wide: 0.02, fabric: String::new() }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pins {
    pub on: String,
    pub at: Vec<[f32; 2]>,
}
/// Buttons on a piece, at places of its outline's measures.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Buttons {
    pub on: String,
    pub at: Vec<[f32; 2]>,
    pub size: f32,
    pub color: Rgb,
}
impl Default for Buttons {
    fn default() -> Self {
        Self { on: String::new(), at: vec![], size: 0.012, color: Rgb::hex(0xd9b46a) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Garment {
    pub about: String,
    pub fabrics: BTreeMap<String, Stuff>,
    pub pieces: BTreeMap<String, Piece>,
    /// Two edges each, as `front.side`. Several in a row are joined with `+`, and a `'` behind means the one on her right.
    pub seams: Vec<Vec<String>>,
    /// Edges that stay where they lie on the body, as the waist of a skirt does.
    pub hold: Vec<String>,
    /// Places inside pieces that stay there as well, as if they were tied on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<Pins>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<Band>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Buttons>,
    /// Metres between the points of the cloth. Smaller makes finer folds and costs more.
    pub fine: f32,
}
impl Default for Garment {
    fn default() -> Self {
        Self { about: String::new(), fabrics: BTreeMap::new(), pieces: BTreeMap::new(), seams: vec![], hold: vec![], pins: vec![], bands: vec![], buttons: vec![], fine: 0.028 }
    }
}
impl Garment {
    pub fn read(text: &str) -> Result<Self, String> {
        let g: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        g.check()?;
        Ok(g)
    }
    pub fn stuff(&self, name: Option<&str>) -> Stuff {
        name.and_then(|n| self.fabrics.get(n)).or(self.fabrics.values().next()).cloned().unwrap_or_default()
    }
    fn check(&self) -> Result<(), String> {
        let between = |what: String, v: f32, low: f32, high: f32| if (low..=high).contains(&v) { Ok(()) } else { Err(format!("{what} is {v}, but it must be from {low} to {high}")) };
        between("fine".into(), self.fine, 0.018, 0.08)?;
        if self.pieces.is_empty() {
            return Err("it has no pieces".into());
        }
        if self.pieces.len() > 32 || self.seams.len() > 128 || self.bands.len() > 32 || self.fabrics.len() > 8 {
            return Err("it is too large: at most 32 pieces, 128 seams, 32 bands and 8 fabrics".into());
        }
        for (n, f) in &self.fabrics {
            between(format!("fabrics.{n}.repeat"), f.repeat, 0.01, 2.0)?;
            between(format!("fabrics.{n}.stiff"), f.stiff.unwrap_or(0.5), 0.0, 1.0)?;
        }
        let known = |what: &str, f: &str| if self.fabrics.contains_key(f) { Ok(()) } else { Err(format!("{what}: there is no fabric '{f}'. There are: {}", self.fabrics.keys().cloned().collect::<Vec<_>>().join(", "))) };
        for (n, p) in &self.pieces {
            if n.is_empty() || n.contains(['.', '\'', '+', ' ']) {
                return Err(format!("the piece '{n}' needs a name without spaces, dots, + and '"));
            }
            if let Some(f) = &p.fabric {
                known(&format!("pieces.{n}"), f)?;
            }
            between(format!("pieces.{n}.turn"), p.turn, -360.0, 360.0)?;
            between(format!("pieces.{n}.layer"), p.layer as f32, 0.0, 4.0)?;
            between(format!("pieces.{n}.spread"), p.spread, 20.0, 360.0)?;
            between(format!("pieces.{n}.grain"), p.grain, -360.0, 360.0)?;
            if p.outline.len() < 3 || p.outline.len() > 200 {
                return Err(format!("pieces.{n}.outline has {} points, and needs 3 to 200", p.outline.len()));
            }
            if p.outline.iter().any(|q| { let (x, y) = q.at(); !(x.abs() <= 4.0 && y.abs() <= 4.0) }) {
                return Err(format!("pieces.{n}.outline has a point that is more than 4 metres away. Everything is in metres"));
            }
            if p.on == On::Legs && p.made() != Made::Pair {
                return Err(format!("pieces.{n}: pieces on the legs are always cut as a pair"));
            }
        }
        if let Some(s) = self.seams.iter().find(|s| s.len() < 2 || s.len() > 5) {
            return Err(format!("seams: {s:?} needs at least two edges, and at most five"));
        }
        for b in &self.bands {
            known("bands", &b.fabric)?;
            between("bands.wide".into(), b.wide, 0.003, 0.2)?;
        }
        for b in &self.buttons {
            between("buttons.size".into(), b.size, 0.003, 0.06)?;
            if b.at.len() > 60 {
                return Err("buttons: 60 in one row is the limit".into());
            }
        }
        Ok(())
    }
}
impl Point {
    pub fn at(&self) -> (f32, f32) {
        match self { Self::Corner(x, y, _) | Self::Curve(x, y) => (*x, *y) }
    }
}

/// Patterns to start from, which also work in every project under these names.
pub const READY: &[(&str, &str)] = &[
    ("summer-dress", include_str!("tailor/ready/summer-dress.json")),
    ("linen-shirt", include_str!("tailor/ready/linen-shirt.json")),
    ("circle-skirt", include_str!("tailor/ready/circle-skirt.json")),
    ("wide-trousers", include_str!("tailor/ready/wide-trousers.json")),
    ("long-cape", include_str!("tailor/ready/long-cape.json")),
    ("evening-robe", include_str!("tailor/ready/evening-robe.json")),
    ("winter-coat", include_str!("tailor/ready/winter-coat.json")),
    ("knit-jumper", include_str!("tailor/ready/knit-jumper.json")),
    ("tartan-skirt", include_str!("tailor/ready/tartan-skirt.json")),
    ("dance-dress", include_str!("tailor/ready/dance-dress.json")),
];

pub fn file(project: &Path, name: &str) -> Result<PathBuf, String> {
    Ok(project.join(FOLDER).join(format!("{}.json", plain_name(name)?)))
}
/// Its text. One of the project's own stands before a ready one of the same name.
pub fn text(project: &Path, name: &str) -> Result<String, String> {
    std::fs::read_to_string(file(project, name)?).ok().or_else(|| READY.iter().find(|r| r.0 == name).map(|r| r.1.into())).ok_or_else(|| format!("there is no garment '{name}'. There are: {}", names(project).join(", ")))
}
pub fn open(project: &Path, name: &str) -> Result<Garment, String> {
    Garment::read(&text(project, name)?).map_err(|e| format!("the garment '{name}': {e}"))
}
/// The project's own and the ready ones.
pub fn names(project: &Path) -> Vec<String> {
    let own = std::fs::read_dir(project.join(FOLDER)).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()));
    let mut all: Vec<String> = own.chain(READY.iter().map(|r| r.0.to_string())).collect();
    all.sort();
    all.dedup();
    all
}
/// A garment on a character, with colours of its own for some of its fabrics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Worn {
    Name(String),
    Own(OwnColors),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnColors {
    pub name: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, Rgb>,
}
impl Worn {
    pub fn name(&self) -> &str {
        match self { Self::Name(n) => n, Self::Own(o) => &o.name }
    }
    pub fn color(&self, fabric: &str) -> Option<Rgb> {
        match self { Self::Name(_) => None, Self::Own(o) => o.colors.get(fabric).copied() }
    }
    pub fn set(&mut self, fabric: &str, color: Rgb) {
        if let Self::Name(n) = self {
            *self = Self::Own(OwnColors { name: std::mem::take(n), colors: BTreeMap::new() });
        }
        if let Self::Own(o) = self {
            o.colors.insert(fabric.into(), color);
        }
    }
}
/// What a character wears, the lowest first.
pub fn worn(project: &Path, names: &[Worn]) -> Result<Vec<(String, Garment)>, String> {
    if names.len() > MOST_WORN {
        return Err(format!("outfit.sewn has {} garments, and {MOST_WORN} is the limit", names.len()));
    }
    names.iter().enumerate().map(|(i, w)| {
        let n = w.name();
        if names[..i].iter().any(|o| o.name() == n) {
            return Err(format!("the garment '{n}' is worn twice"));
        }
        let mut g = open(project, n)?;
        if let Worn::Own(o) = w {
            for (f, c) in &o.colors {
                let all = g.fabrics.keys().cloned().collect::<Vec<_>>().join(", ");
                g.fabrics.get_mut(f).ok_or_else(|| format!("the garment '{n}' has no fabric '{f}'. It has: {all}"))?.color = *c;
            }
        }
        Ok((n.to_string(), g))
    }).collect()
}
