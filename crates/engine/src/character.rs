//! Characters that anyone can make: a few simple settings in `characters/<name>.json`, turned into a model with face, hair,
//! clothes, skeleton and animations. Every setting may be left out, and numbers go from 0 to 1 with 0.5 as the usual look.
//!
//! The file, the panel in the editor and the command for AI tools are the same for every way of drawing a character.
//! To add one: a `Kind`, its name in `KINDS`, and its function in `Character::make`.

use crate::assets::{Model, plain_name};
use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod flat;

/// Models with names that begin like this are made from a character's settings.
pub const PREFIX: &str = "character/";

/// Told to AI tools.
pub const GUIDE: &str = "look: 3d, 2d for drawn games, or hero. about: a note. With look hero: a painted figure, sculpted and painted by hand, for brawlers and lane games. Only height and hero count then, nothing of skin, face, hair and outfit below. hero: name (whose body and clothes: lamplighter, a burly old one in a caped coat with a street lamp; beekeeper, a tall one in a quilted jacket and split skirt with a hive; bellfounder, huge and wide, in a leather apron, with one arm of iron and a cracked bell; ratcatcher, small and hunched, in a ragged tailcoat and a crooked tall hat, with a cage; tailor, a very tall, thin dressmaker's dummy without a face, with rolls of cloth; kite-flyer, a young one in a short jacket and wide trousers, with folded kite wings), head, hat, back (whose: the same names, and none for no hat or nothing on the back; left out, those of name), moves (who it moves and fights like), build (legs, arms, shoulders, bulk, head, hands, each from 0.6 to 1.6 where 1 is as made), colors (any of main, second, lining, scarf, trousers, leather, boots, skin, hair, iron, brass, eyes, pupils, flame, lips, core). To make somebody new, mix the parts of several, change build clearly and give at least main, second and hair other colours. skin: colour. height: metres, 0.3 to 10. build: 0 slim, 1 broad. head: 0 small as on a tall adult, 1 large as in drawn comedies. stance: how it stands and carries itself: relaxed, proud, wary, weary, graceful, bold or casual, with a hand in the pocket. drawn: 0 painted with soft light (the default), 1 a flat drawing with two clean tones and bold lines of ink, which suits plain clothes of today. face: width, length, jaw (0 slim, 1 strong), chin (0 round, 1 pointed), nose, mouth, brows (0 thin, 1 thick), mood (0 gentle, 1 stern), age (0 a young adult and the default, 1 old), mark (none, scar, freckles, paint or mole). \
eyes: color, shape (almond, round, sharp or soft), size, tilt, open, lashes. hair: style (long, ponytail, short, bob, bun, braid, twin for two tails, or wild, cut in uneven layers that stand off), color, tips (colour of the ends), length, fringe, curl (true or false, one that stands up on top), loose (thin strands that stick out: 0 none, which is the default, 0.5 untidy, 1 very wild), lines (colour of the drawn lines), pin (true or false, a feathered pin). \
outfit: top (jacket, open over a shirt, wrap with crossed panels and a wide sash, breastplate of the armour's metal, shirt with a harness, tee, an oversized T-shirt with a print over bare arms, in the second colour, or vest, a plate carrier with pouches and a radio over that T-shirt), length (of the jacket, 0 above the waist, 1 over the hips), waist (corset, belt, or sash with hanging ends), cut (skirts, coat for a long one that is open in front, robe, closed to the ground, or trousers, baggy ones with pockets, belt, chain and chunky shoes, in the main colour), main, second, accent, lining (colours), scarf (a colour, or false for a high collar with a stone), cape (true or false), crown (none, crown for a band of dark metal with long thorns, mask, which also covers one eye with glowing shards, royal for a high crown of braided thorns with arches and hanging lights, raven for a feathered mask around both eyes, headphones, headset for ones with a microphone, or helmet, a hard one with a headset), torn, shoes (a colour, worn with trousers), knee_pads (true or false, worn with trousers), gear (colour of the vest; the helmet and the knee pads are in the metal of the armour, and the vest too if this is left out), pieces (a list of clothes that were made for this project, by name or as {name, color, detail}: see list_clothes and clothes_guide), gown (a long evening dress of real cloth that hangs, swings and flares by itself, in place of all the clothes and the armour above; {} is a good one, null takes it off again: fabric satin or brocade with a woven pattern of leaves, color, second for the pattern, neckline one_shoulder, straps or strapless, length 0 to the knee to 1 down to the ground, full for how much cloth is in it, train for how much longer it is behind, slit for how high it is open at one side, sheer, the colour of a second skirt of thin silk over it, or false, trim, the colour of a stitched band along the hem, or false. All numbers from 0 to 1. Only for the 3d look; stance graceful suits it), sewn (clothes that were cut from flat pieces and sewn, as a list, the lowest first and at most four, in place of all other clothes and the armour: summer-dress, linen-shirt, circle-skirt, wide-trousers, long-cape, evening-robe, winter-coat, knit-jumper, tartan-skirt and dance-dress are ready, and sew_garment makes others. Each is a name, or name and colors with other colours for its fabrics. They hang and move as real cloth, only for the 3d look: [\"linen-shirt\", {\"name\": \"circle-skirt\", \"colors\": {\"main\": \"#7a1f2b\"}}]). armour: amount (none, light or full), style (thorn, knight for broad, plain plates, or ranger, mostly of leather), metal, accent (colours). \
Colours are written #rrggbb. All other settings are numbers from 0 to 1, where 0.5 is the usual look. Anything left out gets a good default.";

/// Ready ones in the drawn style and painted heroes, to begin with and change: their names and settings.
pub const CAST: [(&str, &str); 12] = [
    ("street-runner", include_str!("character/cast/street-runner.json")),
    ("breach-lead", include_str!("character/cast/breach-lead.json")),
    ("point-guard", include_str!("character/cast/point-guard.json")),
    ("night-owl", include_str!("character/cast/night-owl.json")),
    ("storm-courier", include_str!("character/cast/storm-courier.json")),
    ("ink-witch", include_str!("character/cast/ink-witch.json")),
    ("lamplighter", include_str!("character/cast/lamplighter.json")),
    ("beekeeper", include_str!("character/cast/beekeeper.json")),
    ("bellfounder", include_str!("character/cast/bellfounder.json")),
    ("ratcatcher", include_str!("character/cast/ratcatcher.json")),
    ("tailor", include_str!("character/cast/tailor.json")),
    ("kite-flyer", include_str!("character/cast/kite-flyer.json")),
];
/// The settings of a character that is in the engine: one of these, an enemy, or a champion of the lanes.
pub fn built_in(full: &str) -> Option<&'static str> {
    let name = full.strip_prefix(PREFIX)?;
    CAST.iter().find(|c| c.0 == name).map(|c| c.1).or_else(|| crate::foes::look(full)).or_else(|| crate::lanes::look(full))
}

/// How a character is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "3d")]
    Solid,
    #[serde(rename = "2d")]
    Flat,
    /// A painted figure with a shape of its own, see `kit/hero.rs`.
    #[serde(rename = "hero")]
    Hero,
}
/// The ones to choose from, as people see them.
pub const KINDS: &[(Kind, &str)] = &[(Kind::Solid, "3D"), (Kind::Flat, "2D"), (Kind::Hero, "Hero")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Character {
    pub look: Kind,
    /// Which one, with the look `hero`, and in which colours.
    #[serde(skip_serializing_if = "crate::kit::hero::Hero::usual")]
    pub hero: crate::kit::hero::Hero,
    /// A note for whoever reads the file.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    pub skin: Rgb,
    pub height: f32,
    /// From slim to broad shoulders and a strong body.
    pub build: f32,
    /// How large the head is for the body.
    pub head: f32,
    pub stance: Stance,
    /// From painted with soft light to a flat drawing in bold ink.
    pub drawn: f32,
    pub face: Face,
    pub eyes: Eyes,
    pub hair: Hair,
    pub outfit: Outfit,
    pub armour: Armour,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Face {
    pub width: f32,
    pub length: f32,
    pub jaw: f32,
    pub chin: f32,
    pub nose: f32,
    pub mouth: f32,
    /// From thin to thick.
    pub brows: f32,
    /// From gentle to stern: how the brows lie at rest.
    pub mood: f32,
    /// From a young adult to an old person.
    pub age: f32,
    pub mark: Mark,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    None,
    /// Across her left eye.
    Scar,
    Freckles,
    /// Two strokes below each eye, in the accent colour of the clothes.
    Paint,
    Mole,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyeShape {
    Almond,
    Round,
    /// Narrow, with the outer corners high.
    Sharp,
    /// With the outer corners low.
    Soft,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eyes {
    pub color: Rgb,
    pub shape: EyeShape,
    pub size: f32,
    pub tilt: f32,
    pub open: f32,
    pub lashes: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HairStyle {
    Long,
    Ponytail,
    Short,
    /// Down to the chin, turned in at its ends.
    Bob,
    /// Wound up at the back of the head.
    Bun,
    /// One thick braid down the back.
    Braid,
    /// A tail on each side.
    Twin,
    /// Cut in uneven layers that stand off, longer at the neck and beside the face.
    Wild,
}
impl HairStyle {
    /// The closest one that drawn figures have.
    pub fn drawn(self) -> Self {
        match self {
            Self::Bob | Self::Wild => Self::Short,
            Self::Bun | Self::Braid | Self::Twin => Self::Ponytail,
            other => other,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hair {
    pub style: HairStyle,
    pub color: Rgb,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tips: Option<Rgb>,
    pub length: f32,
    pub fringe: f32,
    /// One curl that stands up on top.
    pub curl: bool,
    /// Thin strands that stick out by themselves, from none to very many.
    pub loose: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Rgb>,
    pub pin: bool,
}
/// How a character stands and carries itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// The weight on one leg, a hand on the hip.
    Relaxed,
    /// Upright, with the hands behind the back, or one on the buckle if a cape or long hair hangs there.
    Proud,
    /// Side on and low, looking around, with the hands ready.
    Wary,
    /// Bent, with the head low and a hand on the other arm.
    Weary,
    /// Slender and still, with the hands folded in front.
    Graceful,
    /// Feet wide apart, both hands at the belt.
    Bold,
    /// All the weight on one leg, a hand in the pocket, the head to one side.
    Casual,
}
/// What is worn above the belt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Top {
    /// Short and open, over a shirt, with a harness and a corset.
    Jacket,
    /// Two panels that cross in front, held by a wide sash.
    Wrap,
    /// In the metal of the armour.
    Breastplate,
    /// A shirt with a harness and a corset.
    Shirt,
    /// Oversized, with short wide sleeves and a print, over bare arms. In the second colour.
    Tee,
    /// Plates, pouches and a radio, over the shirt with short sleeves.
    Vest,
}
/// What is worn around the waist. A wrap always has a sash, and a breastplate none of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Waist {
    Corset,
    Belt,
    Sash,
}
/// What hangs from the belt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cut {
    /// Torn, short in front and longer behind.
    Skirts,
    /// Long and open in front.
    Coat,
    /// Closed, down to the ground.
    Robe,
    /// Baggy, with big pockets, a belt and a chain, over chunky shoes. In the main colour.
    Trousers,
}
/// A colour, or `false` to leave the thing out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Maybe {
    Color(Rgb),
    On(bool),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Crown {
    None,
    Crown,
    Mask,
    /// High, of braided thorns, with arches and hanging lights. A part from 3D Builds.
    Royal,
    /// A mask of black feathers around both eyes. A part from 3D Builds.
    Raven,
    Headphones,
    /// Headphones with a microphone.
    Headset,
    /// Hard, high over the ears, with a headset below it. In the metal of the armour.
    Helmet,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Silk {
    /// Smooth, with long soft lights.
    Satin,
    /// Satin with a woven pattern of leaves in the second colour.
    Brocade,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Neckline {
    Straps,
    OneShoulder,
    Strapless,
}
/// A long dress whose skirt is real cloth: it hangs, swings and folds by itself, see `cloth.rs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gown {
    pub fabric: Silk,
    pub color: Rgb,
    /// The pattern of brocade.
    pub second: Rgb,
    pub neckline: Neckline,
    /// 0 to the knee, 1 to the ground.
    pub length: f32,
    /// How much cloth is in it.
    pub full: f32,
    /// How much longer it is behind.
    pub train: f32,
    /// How high it is open at one side.
    pub slit: f32,
    /// A second skirt of thin silk over it, in this colour.
    pub sheer: Maybe,
    /// A band of stitched leaves along the hems, in this colour.
    pub trim: Maybe,
}
impl Default for Gown {
    fn default() -> Self {
        Self { fabric: Silk::Satin, color: Rgb::hex(0x12646c), second: Rgb::hex(0xc9a25a), neckline: Neckline::OneShoulder, length: 1.0, full: 0.55, train: 0.35, slit: 0.0, sheer: Maybe::Color(Rgb::hex(0x9fd0cf)), trim: Maybe::Color(Rgb::hex(0xd9b46a)) }
    }
}
impl Maybe {
    /// `usual` is for a plain `true`.
    pub fn or(self, usual: Rgb) -> Option<Rgb> {
        match self {
            Self::Color(c) => Some(c),
            Self::On(on) => on.then_some(usual),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outfit {
    pub top: Top,
    /// How long the jacket is.
    pub length: f32,
    pub waist: Waist,
    pub cut: Cut,
    pub main: Rgb,
    pub second: Rgb,
    pub accent: Rgb,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lining: Option<Rgb>,
    pub scarf: Maybe,
    /// In the colour of the scarf, or of the lining without one.
    pub cape: bool,
    /// In the metal of the armour. Its shards shine in the colour of the eyes.
    pub crown: Crown,
    pub torn: f32,
    /// The colour of the shoes that are worn with trousers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shoes: Option<Rgb>,
    /// On trousers, in the metal of the armour.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub knee_pads: bool,
    /// The colour of a vest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gear: Option<Rgb>,
    /// From the project's own `clothes`, see `clothes.rs`. Only in 3D.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<crate::clothes::Worn>,
    /// Takes the place of everything else below the neck. Only in 3D.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gown: Option<Gown>,
    /// Garments that were cut and sewn with the tailor, by their names, the lowest first. They take the place of all other clothes too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sewn: Vec<crate::tailor::Worn>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Amount {
    None,
    Light,
    Full,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Layered, with spikes.
    Thorn,
    /// Broad and plain, with rolled edges.
    Knight,
    /// Light, mostly of leather.
    Ranger,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Armour {
    pub amount: Amount,
    pub style: Style,
    pub metal: Rgb,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Rgb>,
}

pub const SCARF: Rgb = Rgb::hex(0xa3262c);

impl Default for Character {
    fn default() -> Self {
        Self { look: Kind::Solid, hero: Default::default(), about: String::new(), skin: Rgb::hex(0xfbe2d4), height: 1.75, build: 0.5, head: 0.5, stance: Stance::Relaxed, drawn: 0.0, face: Face::default(), eyes: Eyes::default(), hair: Hair::default(), outfit: Outfit::default(), armour: Armour::default() }
    }
}
impl Default for Face {
    fn default() -> Self {
        Self { width: 0.5, length: 0.5, jaw: 0.5, chin: 0.5, nose: 0.5, mouth: 0.5, brows: 0.5, mood: 0.5, age: 0.0, mark: Mark::None }
    }
}
impl Default for Eyes {
    fn default() -> Self {
        Self { color: Rgb::hex(0xe07a1e), shape: EyeShape::Almond, size: 0.5, tilt: 0.5, open: 0.5, lashes: 0.5 }
    }
}
impl Default for Hair {
    fn default() -> Self {
        Self { style: HairStyle::Long, color: Rgb::hex(0xc4c2d0), tips: None, length: 0.5, fringe: 0.5, curl: false, loose: 0.0, lines: None, pin: true }
    }
}
impl Default for Outfit {
    fn default() -> Self {
        Self { top: Top::Jacket, length: 0.4, waist: Waist::Corset, cut: Cut::Skirts, main: Rgb::hex(0x34323e), second: Rgb::hex(0xded5c8), accent: Rgb::hex(0xb98d50), lining: None, scarf: Maybe::Color(SCARF), cape: true, crown: Crown::None, torn: 0.5, shoes: None, knee_pads: false, gear: None, pieces: vec![], gown: None, sewn: vec![] }
    }
}
impl Default for Armour {
    fn default() -> Self {
        Self { amount: Amount::Light, style: Style::Thorn, metal: Rgb::hex(0x686672), accent: None }
    }
}

/// Darker or lighter, a little of `to` at a time.
pub fn towards(c: Rgb, to: [f32; 3], k: f32) -> Rgb {
    Rgb(std::array::from_fn(|i| (c.0[i] as f32 * (1.0 - k) + to[i] * k).round().clamp(0.0, 255.0) as u8))
}

impl Character {
    pub fn read(text: &str) -> Result<Self, String> {
        let c: Self = serde_json::from_str(text).map_err(|e| format!("character: {e}. The settings are: {GUIDE}"))?;
        c.check()?;
        Ok(c)
    }
    pub fn check(&self) -> Result<(), String> {
        let all = [
            ("build", self.build),
            ("head", self.head),
            ("drawn", self.drawn),
            ("face.length", self.face.length), ("face.jaw", self.face.jaw), ("face.brows", self.face.brows), ("face.mood", self.face.mood), ("face.age", self.face.age),
            ("face.width", self.face.width), ("face.chin", self.face.chin), ("face.nose", self.face.nose), ("face.mouth", self.face.mouth),
            ("eyes.size", self.eyes.size), ("eyes.tilt", self.eyes.tilt), ("eyes.open", self.eyes.open), ("eyes.lashes", self.eyes.lashes),
            ("hair.length", self.hair.length), ("hair.fringe", self.hair.fringe), ("hair.loose", self.hair.loose), ("outfit.torn", self.outfit.torn), ("outfit.length", self.outfit.length),
        ];
        let gown = self.outfit.gown.iter().flat_map(|g| [("outfit.gown.length", g.length), ("outfit.gown.full", g.full), ("outfit.gown.train", g.train), ("outfit.gown.slit", g.slit)]);
        if let Some((name, v)) = all.into_iter().chain(gown).find(|(_, v)| !(0.0..=1.0).contains(v)) {
            return Err(format!("{name} is {v}, but it must be from 0 to 1"));
        }
        if !(0.3..=10.0).contains(&self.height) {
            return Err(format!("height is {}, but it must be from 0.3 to 10 metres", self.height));
        }
        Ok(())
    }
    /// Without anything from a project.
    #[cfg(test)]
    pub fn make(&self) -> Result<Model, String> {
        self.make_in(Path::new(""))
    }
    /// `project` is the folder that has its own clothes.
    pub fn make_in(&self, project: &Path) -> Result<Model, String> {
        self.check()?;
        match self.look {
            Kind::Solid => crate::kit::anime::character(self, &crate::clothes::worn(project, self)?, &crate::tailor::worn(project, &self.outfit.sewn)?),
            Kind::Flat => flat::character(self),
            Kind::Hero => crate::kit::hero::character(self, project),
        }
    }

    /// Colours that follow others until they are chosen.
    pub fn lining(&self) -> Rgb {
        self.outfit.lining.unwrap_or(towards(self.outfit.main, [40.0, 8.0, 16.0], 0.6))
    }
    pub fn shoes(&self) -> Rgb {
        self.outfit.shoes.unwrap_or(Rgb::hex(0xe9e5e0))
    }
    pub fn gear(&self) -> Rgb {
        self.outfit.gear.unwrap_or(self.armour.metal)
    }
    pub fn trims(&self) -> Rgb {
        self.armour.accent.unwrap_or(self.outfit.accent)
    }
    pub fn scarf(&self) -> Option<Rgb> {
        match self.outfit.scarf {
            Maybe::Color(c) => Some(c),
            Maybe::On(on) => on.then_some(SCARF),
        }
    }
}

/// The file of the character with this full model name, seen from the project's `models` folder.
pub fn file(models: &Path, full: &str) -> Result<PathBuf, String> {
    let name = plain_name(full.strip_prefix(PREFIX).ok_or("not a character")?)?;
    Ok(models.parent().unwrap_or(models).join("characters").join(format!("{name}.json")))
}
/// The settings of a character as they are written down: in the project, or in the engine for the enemies that come with it.
pub fn text(models: &Path, full: &str) -> Result<String, String> {
    let path = file(models, full)?;
    std::fs::read_to_string(&path)
        .or_else(|_| built_in(full).map(String::from).ok_or(()))
        .map_err(|_| format!("there is no {} in the project. Make it with make_character", path.file_name().unwrap_or_default().display()))
}
pub fn load(models: &Path, full: &str) -> Result<Model, String> {
    Character::read(&text(models, full)?)?.make_in(models.parent().unwrap_or(models))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_ones_can_be_made() {
        for (name, text) in CAST {
            let c = Character::read(text).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!((c.drawn > 0.5 || c.look == Kind::Hero) && !c.about.is_empty());
            c.make().unwrap();
            assert!(built_in(&format!("{PREFIX}{name}")).is_some());
        }
    }

    /// Where the time goes until somebody can be drawn: cargo test --profile fast -p railshot time_to_load -- --ignored --nocapture
    #[test]
    #[ignore]
    fn time_to_load() {
        use std::time::Instant;
        let ms = |t: Instant| t.elapsed().as_secs_f32() * 1000.0;
        for (name, _) in &CAST {
            let t = Instant::now();
            let m = Character::read(built_in(&format!("{PREFIX}{name}")).unwrap()).unwrap().make().unwrap();
            let made = ms(t);
            let t = Instant::now();
            m.mesh.simpler.get_or_init(|| crate::levels::Simpler::of(&m.mesh, &m.mesh.groups.iter().map(|g| g.0.clone()).collect::<Vec<_>>(), true));
            println!("{name}: made {made:.0} ms, simpler versions {:.0} ms, {} triangles", ms(t), m.mesh.indices.len() / 3);
        }
        for look in [Kind::Solid, Kind::Hero] {
            let all: Vec<String> = CAST.iter().filter(|c| Character::read(c.1).unwrap().look == look).map(|c| format!("{PREFIX}{}", c.0)).collect();
            let t = Instant::now();
            assert_eq!(crate::assets::Library::default().make_blocks(Some(Path::new("none/models")), all.iter().map(|n| n.as_str())), all.len());
            println!("{} of the look {look:?} at once: {:.0} ms", all.len(), ms(t));
        }
    }

    #[test]
    fn characters_follow_their_settings() {
        assert_eq!(Character::read("{}").unwrap(), Character::default());
        for wrong in [r#"{"eyes":{"size":2}}"#, r#"{"height":19}"#, r#"{"hair":{"style":"mohawk"}}"#, r#"{"wings":1}"#, r##"{"skin":"#12"}"##] {
            assert!(Character::read(wrong).is_err(), "{wrong}");
        }
        assert!(file(Path::new("x/models"), "character/../y").is_err());
        // A file with every setting there is.
        let all = r##"{"look":"3d","about":"A scout","skin":"#f9dccd","height":1.72,"build":0.5,"head":0.5,"stance":"proud","face":{"width":0.5,"length":0.5,"jaw":0.5,"brows":0.5,"mood":0.5,"age":0.2,"mark":"scar","chin":0.5,"nose":0.5,"mouth":0.5},"eyes":{"color":"#e59a34","shape":"sharp","size":0.5,"tilt":0.5,"open":0.5,"lashes":0.5},
            "hair":{"style":"ponytail","color":"#ead9ca","tips":null,"lines":"#705040","length":0.5,"fringe":0.5,"curl":true,"pin":false},"outfit":{"top":"shirt","length":0.4,"waist":"belt","cut":"coat","main":"#ecdfd6","second":"#4a414c","accent":"#ee8a3a","lining":"#81303a","scarf":false,"cape":true,"crown":"mask","torn":1.0},"armour":{"amount":"light","style":"thorn","metal":"#8d8c98","accent":"#d99a3c"}}"##;
        assert_eq!(Character::read(all).unwrap().scarf(), None);
        let texts = [
            r##"{"height":1.6,"build":0,"stance":"weary","outfit":{"top":"wrap","cut":"robe","scarf":false,"cape":false,"crown":"mask","torn":0},"armour":{"amount":"full","style":"knight"},"face":{"length":1,"jaw":1,"age":1,"mark":"paint"},"hair":{"style":"braid","length":1,"fringe":1}}"##,
            r##"{"height":1.9,"build":1,"head":1,"face":{"width":0,"chin":1,"nose":1,"mouth":0},"eyes":{"size":1,"tilt":1,"open":1,"lashes":1},"armour":{"amount":"none"},"outfit":{"top":"jacket","length":1,"waist":"sash","cut":"coat","torn":1},"hair":{"style":"short","length":0,"fringe":0}}"##,
            r##"{"height":1.72,"drawn":1,"outfit":{"top":"tee","cut":"trousers","crown":"headphones","shoes":"#202024","scarf":false,"cape":false},"armour":{"amount":"none"},"hair":{"style":"wild","length":1,"loose":1},"stance":"casual"}"##,
            r##"{"height":1.9,"build":1,"head":1,"outfit":{"top":"vest","cut":"trousers","crown":"helmet","knee_pads":true,"gear":"#5a6048","scarf":false,"cape":false},"armour":{"amount":"none","metal":"#3a4038"},"hair":{"style":"twin","length":1}}"##,
            r##"{"height":1.6,"build":0,"head":0,"outfit":{"top":"vest","crown":"headset","knee_pads":true}}"##,
            r##"{"height":1.72,"stance":"graceful","outfit":{"gown":{}}}"##,
            r##"{"height":1.9,"build":1,"hair":{"style":"bun"},"outfit":{"crown":"royal","gown":{"fabric":"brocade","neckline":"straps","sheer":false,"slit":1,"full":1,"train":1}}}"##,
            r##"{"height":1.6,"build":0,"outfit":{"gown":{"neckline":"strapless","length":0,"full":0,"train":0,"trim":false}}}"##,
            r##"{"look":"2d","drawn":0.5,"outfit":{"top":"tee","cut":"trousers","crown":"headphones"}}"##,
        ];
        let made: Vec<Model> = std::thread::scope(|s| texts.map(|t| s.spawn(move || Character::read(t).unwrap().make().unwrap())).into_iter().map(|t| t.join().unwrap()).collect());
        assert!(made[8].drawing.is_some());
        for m in &made[..8] {
            assert!(m.mesh.indices.len() / 3 < 165_000, "{} triangles", m.mesh.indices.len() / 3);
            assert!(m.rig.as_ref().unwrap().clips.iter().any(|c| c.name.eq_ignore_ascii_case("walk")));
            assert!((m.centre.y - m.size.y * 0.5).abs() < 0.05, "it stands at {}", m.centre.y - m.size.y * 0.5);
        }
        assert!(made[1].size.y > made[0].size.y * 1.12);
    }
}
