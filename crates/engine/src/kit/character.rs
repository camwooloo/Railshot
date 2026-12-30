//! Characters that anyone can make: a few simple settings in `characters/<name>.json`, turned into a model with face, hair,
//! clothes, skeleton and animations. Every setting may be left out, and numbers go from 0 to 1 with 0.5 as the usual look.

use super::anime::{Look, PLAIN};
use crate::assets::{Model, plain_name};
use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Models with names that begin like this are made from a character's settings.
pub const PREFIX: &str = "character/";

/// Told to AI tools.
pub const GUIDE: &str = "skin: colour. height: metres, 1.2 to 2.2. face: width, chin (0 round, 1 pointed), nose, mouth. \
eyes: color, size, tilt, open, lashes. hair: style (long, ponytail or short), color, tips (colour of the ends), length, fringe, lines (colour of the drawn lines). \
outfit: main, second, accent, lining (colours), scarf (a colour, or false for none), torn. armour: amount (none, light or full), metal, accent (colours). \
Colours are written #rrggbb. All other settings are numbers from 0 to 1, where 0.5 is the usual look. Anything left out gets a good default.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Character {
    pub skin: Rgb,
    pub height: f32,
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
    pub chin: f32,
    pub nose: f32,
    pub mouth: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eyes {
    pub color: Rgb,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<Rgb>,
}
/// A colour, or `false` to leave the thing out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Maybe {
    Color(Rgb),
    On(bool),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outfit {
    pub main: Rgb,
    pub second: Rgb,
    pub accent: Rgb,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lining: Option<Rgb>,
    pub scarf: Maybe,
    pub torn: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Amount {
    None,
    Light,
    Full,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Armour {
    pub amount: Amount,
    pub metal: Rgb,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<Rgb>,
}

pub const SCARF: Rgb = Rgb::hex(0xa3262c);

impl Default for Character {
    fn default() -> Self {
        Self { skin: Rgb::hex(PLAIN.skin), height: 1.75, face: Face::default(), eyes: Eyes::default(), hair: Hair::default(), outfit: Outfit::default(), armour: Armour::default() }
    }
}
impl Default for Face {
    fn default() -> Self {
        Self { width: 0.5, chin: 0.5, nose: 0.5, mouth: 0.5 }
    }
}
impl Default for Eyes {
    fn default() -> Self {
        Self { color: Rgb::hex(0xe07a1e), size: 0.5, tilt: 0.5, open: 0.5, lashes: 0.5 }
    }
}
impl Default for Hair {
    fn default() -> Self {
        Self { style: HairStyle::Long, color: Rgb::hex(PLAIN.hair), tips: None, length: 0.5, fringe: 0.5, lines: None }
    }
}
impl Default for Outfit {
    fn default() -> Self {
        Self { main: Rgb::hex(PLAIN.coat), second: Rgb::hex(PLAIN.hem), accent: Rgb::hex(PLAIN.trim), lining: None, scarf: Maybe::Color(SCARF), torn: 0.5 }
    }
}
impl Default for Armour {
    fn default() -> Self {
        Self { amount: Amount::Light, metal: Rgb::hex(PLAIN.metal), accent: None }
    }
}

fn number(c: Rgb) -> u32 {
    u32::from_be_bytes([0, c.0[0], c.0[1], c.0[2]])
}
/// Darker or lighter, a little of `to` at a time.
fn towards(c: Rgb, to: [f32; 3], k: f32) -> Rgb {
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
            ("face.width", self.face.width), ("face.chin", self.face.chin), ("face.nose", self.face.nose), ("face.mouth", self.face.mouth),
            ("eyes.size", self.eyes.size), ("eyes.tilt", self.eyes.tilt), ("eyes.open", self.eyes.open), ("eyes.lashes", self.eyes.lashes),
            ("hair.length", self.hair.length), ("hair.fringe", self.hair.fringe), ("outfit.torn", self.outfit.torn),
        ];
        if let Some((name, v)) = all.iter().find(|(_, v)| !(0.0..=1.0).contains(v)) {
            return Err(format!("{name} is {v}, but it must be from 0 to 1"));
        }
        if !(1.2..=2.2).contains(&self.height) {
            return Err(format!("height is {}, but it must be from 1.2 to 2.2 metres", self.height));
        }
        Ok(())
    }
    pub fn make(&self) -> Result<Model, String> {
        self.check()?;
        super::anime::make(&self.look())
    }
    fn look(&self) -> Look {
        let (eye, main) = (self.eyes.color, self.outfit.main);
        let lining = self.outfit.lining.unwrap_or(towards(main, [40.0, 8.0, 16.0], 0.6));
        let scarf = match self.outfit.scarf {
            Maybe::Color(c) => Some(c),
            Maybe::On(true) => Some(SCARF),
            Maybe::On(false) => None,
        };
        Look {
            hair: number(self.hair.color),
            tips: number(self.hair.tips.unwrap_or(towards(self.hair.color, [255.0; 3], 0.12))),
            lines: self.hair.lines.map(number),
            style: self.hair.style as u8,
            length: self.hair.length,
            fringe: self.hair.fringe,
            skin: number(self.skin),
            eyes: [number(towards(eye, [20.0, 0.0, 10.0], 0.62)), number(eye), number(towards(eye, [255.0, 250.0, 215.0], 0.55))],
            face: [self.face.width, self.face.chin, self.face.nose, self.face.mouth],
            eye: [self.eyes.size, self.eyes.tilt, self.eyes.open, self.eyes.lashes],
            coat: number(main),
            hem: number(self.outfit.second),
            trim: number(self.outfit.accent),
            lining: number(lining),
            // Without a scarf, this colour is still that of the lower skirt.
            scarf: number(scarf.unwrap_or(lining)),
            cape: scarf.is_some(),
            torn: self.outfit.torn,
            legs: number(towards(main, [0.0; 3], 0.16)),
            armour: self.armour.amount as u8,
            metal: number(self.armour.metal),
            inlay: number(self.armour.accent.unwrap_or(self.outfit.accent)),
            height: self.height,
            ..PLAIN
        }
    }
}

/// The file of the character with this full model name, seen from the project's `models` folder.
pub fn file(models: &Path, full: &str) -> Result<PathBuf, String> {
    let name = plain_name(full.strip_prefix(PREFIX).ok_or("not a character")?)?;
    Ok(models.parent().unwrap_or(models).join("characters").join(format!("{name}.json")))
}
pub fn load(models: &Path, full: &str) -> Result<Model, String> {
    let path = file(models, full)?;
    let text = std::fs::read_to_string(&path).map_err(|_| format!("there is no {} in the project. Make it with make_character", path.file_name().unwrap_or_default().display()))?;
    Character::read(&text)?.make()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_follow_their_settings() {
        assert_eq!(Character::read("{}").unwrap(), Character::default());
        for wrong in [r#"{"eyes":{"size":2}}"#, r#"{"height":9}"#, r#"{"hair":{"style":"mohawk"}}"#, r#"{"wings":1}"#, r##"{"skin":"#12"}"##] {
            assert!(Character::read(wrong).is_err(), "{wrong}");
        }
        assert!(file(Path::new("x/models"), "character/../y").is_err());
        let texts = [
            r##"{"height":1.6,"outfit":{"scarf":false,"torn":0},"armour":{"amount":"full"},"hair":{"length":1,"fringe":1}}"##,
            r##"{"height":1.9,"face":{"width":0,"chin":1,"nose":1,"mouth":0},"eyes":{"size":1,"tilt":1,"open":1,"lashes":1},"armour":{"amount":"none"},"outfit":{"torn":1},"hair":{"style":"short","length":0,"fringe":0}}"##,
        ];
        let made: Vec<Model> = std::thread::scope(|s| texts.map(|t| s.spawn(move || Character::read(t).unwrap().make().unwrap())).into_iter().map(|t| t.join().unwrap()).collect());
        for m in &made {
            assert!(m.mesh.indices.len() / 3 < 165_000, "{} triangles", m.mesh.indices.len() / 3);
            assert!(m.rig.as_ref().unwrap().clips.iter().any(|c| c.name.eq_ignore_ascii_case("walk")));
            assert!((m.centre.y - m.size.y * 0.5).abs() < 0.05, "it stands at {}", m.centre.y - m.size.y * 0.5);
        }
        assert!(made[1].size.y > made[0].size.y * 1.12);
    }
}
