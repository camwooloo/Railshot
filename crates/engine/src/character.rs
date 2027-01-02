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
pub const GUIDE: &str = "look: 3d, or 2d for drawn games. about: a note. skin: colour. height: metres, 0.3 to 10. build: 0 slim, 1 broad. head: 0 small as on a tall adult, 1 large as in drawn comedies. stance: how it stands and carries itself: relaxed, proud, wary, weary, graceful or bold. face: width, length, jaw (0 slim, 1 strong), chin (0 round, 1 pointed), nose, mouth, brows (0 thin, 1 thick), mood (0 gentle, 1 stern), age (0 a young adult and the default, 1 old), mark (none, scar, freckles, paint or mole). \
eyes: color, shape (almond, round, sharp or soft), size, tilt, open, lashes. hair: style (long, ponytail, short, bob, bun, braid or twin for two tails), color, tips (colour of the ends), length, fringe, curl (true or false, one that stands up on top), lines (colour of the drawn lines), pin (true or false, a feathered pin). \
outfit: top (jacket, open over a shirt, wrap with crossed panels and a wide sash, breastplate of the armour's metal, or shirt with a harness), length (of the jacket, 0 above the waist, 1 over the hips), waist (corset, belt, or sash with hanging ends), cut (skirts, coat for a long one that is open in front, or robe, closed to the ground), main, second, accent, lining (colours), scarf (a colour, or false for a high collar with a stone), cape (true or false), crown (none, crown for a band of dark metal with long thorns, mask, which also covers one eye with glowing shards, royal for a high crown of braided thorns with arches and hanging lights, or raven for a feathered mask around both eyes), torn. armour: amount (none, light or full), style (thorn, knight for broad, plain plates, or ranger, mostly of leather), metal, accent (colours). \
Colours are written #rrggbb. All other settings are numbers from 0 to 1, where 0.5 is the usual look. Anything left out gets a good default.";

/// How a character is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "3d")]
    Solid,
    #[serde(rename = "2d")]
    Flat,
}
/// The ones to choose from, as people see them.
pub const KINDS: &[(Kind, &str)] = &[(Kind::Solid, "3D"), (Kind::Flat, "2D")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Character {
    pub look: Kind,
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
}
impl HairStyle {
    /// The closest one that drawn figures have.
    pub fn drawn(self) -> Self {
        match self {
            Self::Bob => Self::Short,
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
        Self {
            look: Kind::Solid,
            about: String::new(),
            skin: Rgb::hex(0xfbe2d4),
            height: 1.75,
            build: 0.5,
            head: 0.5,
            stance: Stance::Relaxed,
            face: Face::default(),
            eyes: Eyes::default(),
            hair: Hair::default(),
            outfit: Outfit::default(),
            armour: Armour::default(),
        }
    }
}
impl Default for Face {
    fn default() -> Self {
        Self {
            width: 0.5,
            length: 0.5,
            jaw: 0.5,
            chin: 0.5,
            nose: 0.5,
            mouth: 0.5,
            brows: 0.5,
            mood: 0.5,
            age: 0.0,
            mark: Mark::None,
        }
    }
}
impl Default for Eyes {
    fn default() -> Self {
        Self {
            color: Rgb::hex(0xe07a1e),
            shape: EyeShape::Almond,
            size: 0.5,
            tilt: 0.5,
            open: 0.5,
            lashes: 0.5,
        }
    }
}
impl Default for Hair {
    fn default() -> Self {
        Self {
            style: HairStyle::Long,
            color: Rgb::hex(0xc4c2d0),
            tips: None,
            length: 0.5,
            fringe: 0.5,
            curl: false,
            lines: None,
            pin: true,
        }
    }
}
impl Default for Outfit {
    fn default() -> Self {
        Self {
            top: Top::Jacket,
            length: 0.4,
            waist: Waist::Corset,
            cut: Cut::Skirts,
            main: Rgb::hex(0x34323e),
            second: Rgb::hex(0xded5c8),
            accent: Rgb::hex(0xb98d50),
            lining: None,
            scarf: Maybe::Color(SCARF),
            cape: true,
            crown: Crown::None,
            torn: 0.5,
        }
    }
}
impl Default for Armour {
    fn default() -> Self {
        Self {
            amount: Amount::Light,
            style: Style::Thorn,
            metal: Rgb::hex(0x686672),
            accent: None,
        }
    }
}

/// Darker or lighter, a little of `to` at a time.
pub fn towards(c: Rgb, to: [f32; 3], k: f32) -> Rgb {
    Rgb(std::array::from_fn(|i| {
        (c.0[i] as f32 * (1.0 - k) + to[i] * k)
            .round()
            .clamp(0.0, 255.0) as u8
    }))
}

impl Character {
    pub fn read(text: &str) -> Result<Self, String> {
        let c: Self = serde_json::from_str(text)
            .map_err(|e| format!("character: {e}. The settings are: {GUIDE}"))?;
        c.check()?;
        Ok(c)
    }
    pub fn check(&self) -> Result<(), String> {
        let all = [
            ("build", self.build),
            ("head", self.head),
            ("face.length", self.face.length),
            ("face.jaw", self.face.jaw),
            ("face.brows", self.face.brows),
            ("face.mood", self.face.mood),
            ("face.age", self.face.age),
            ("face.width", self.face.width),
            ("face.chin", self.face.chin),
            ("face.nose", self.face.nose),
            ("face.mouth", self.face.mouth),
            ("eyes.size", self.eyes.size),
            ("eyes.tilt", self.eyes.tilt),
            ("eyes.open", self.eyes.open),
            ("eyes.lashes", self.eyes.lashes),
            ("hair.length", self.hair.length),
            ("hair.fringe", self.hair.fringe),
            ("outfit.torn", self.outfit.torn),
            ("outfit.length", self.outfit.length),
        ];
        if let Some((name, v)) = all.iter().find(|(_, v)| !(0.0..=1.0).contains(v)) {
            return Err(format!("{name} is {v}, but it must be from 0 to 1"));
        }
        if !(0.3..=10.0).contains(&self.height) {
            return Err(format!(
                "height is {}, but it must be from 0.3 to 10 metres",
                self.height
            ));
        }
        Ok(())
    }
    pub fn make(&self) -> Result<Model, String> {
        self.check()?;
        match self.look {
            Kind::Solid => crate::kit::anime::character(self),
            Kind::Flat => flat::character(self),
        }
    }

    /// Colours that follow others until they are chosen.
    pub fn lining(&self) -> Rgb {
        self.outfit
            .lining
            .unwrap_or(towards(self.outfit.main, [40.0, 8.0, 16.0], 0.6))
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
    Ok(models
        .parent()
        .unwrap_or(models)
        .join("characters")
        .join(format!("{name}.json")))
}
/// The settings of a character as they are written down: in the project, or in the engine for the enemies that come with it.
pub fn text(models: &Path, full: &str) -> Result<String, String> {
    let path = file(models, full)?;
    std::fs::read_to_string(&path)
        .or_else(|_| crate::foes::look(full).map(String::from).ok_or(()))
        .map_err(|_| {
            format!(
                "there is no {} in the project. Make it with make_character",
                path.file_name().unwrap_or_default().display()
            )
        })
}
pub fn load(models: &Path, full: &str) -> Result<Model, String> {
    Character::read(&text(models, full)?)?.make()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_follow_their_settings() {
        assert_eq!(Character::read("{}").unwrap(), Character::default());
        for wrong in [
            r#"{"eyes":{"size":2}}"#,
            r#"{"height":19}"#,
            r#"{"hair":{"style":"mohawk"}}"#,
            r#"{"wings":1}"#,
            r##"{"skin":"#12"}"##,
        ] {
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
        ];
        let made: Vec<Model> = std::thread::scope(|s| {
            texts
                .map(|t| s.spawn(move || Character::read(t).unwrap().make().unwrap()))
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect()
        });
        for m in &made {
            assert!(
                m.mesh.indices.len() / 3 < 165_000,
                "{} triangles",
                m.mesh.indices.len() / 3
            );
            assert!(
                m.rig
                    .as_ref()
                    .unwrap()
                    .clips
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case("walk"))
            );
            assert!(
                (m.centre.y - m.size.y * 0.5).abs() < 0.05,
                "it stands at {}",
                m.centre.y - m.size.y * 0.5
            );
        }
        assert!(made[1].size.y > made[0].size.y * 1.12);
    }
}
