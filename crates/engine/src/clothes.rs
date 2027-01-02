//! Clothes that somebody made for their own project: in `clothes/NAME`, with a shape, a picture of masks, a few words about them
//! and the Blender script they came from. Characters wear them with `outfit.pieces`. See `blender.rs` for how they are made.

use crate::assets::plain_name;
use crate::character::{Character, PREFIX};
use crate::kit::wear::{Body, Wear};
use crate::scene::Rgb;
use glam::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "clothes";
pub const SHAPE: &str = "piece.glb";
pub const MASKS: &str = "masks.png";
pub const ABOUT: &str = "piece.json";
pub const SCRIPT: &str = "make.py";
/// Of one piece. Those of the engine have 1,100 to 13,500.
pub const MOST_TRIANGLES: usize = 20_000;
const MOST_PIXELS: u32 = 2048;
const MOST_BYTES: u64 = 24_000_000;
/// That one character can wear.
pub const MOST_WORN: usize = 8;

/// What a piece is worn instead of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Replaces {
    /// It goes over everything else.
    #[default]
    Nothing,
    Top,
    Bottom,
    /// Worn with trousers or a bottom of one's own.
    Shoes,
    Head,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Info {
    pub about: String,
    pub replaces: Replaces,
    /// The usual colours of the cloth and its details.
    pub color: Rgb,
    pub detail: Rgb,
    /// It is the left one of a pair.
    pub mirror: bool,
}
impl Default for Info {
    fn default() -> Self {
        Self { about: String::new(), replaces: Replaces::Nothing, color: Rgb::hex(0x45464e), detail: Rgb::hex(0x18a9a4), mirror: false }
    }
}

/// A piece as a character wears it: a name, or a name with other colours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Worn {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<Rgb>,
}
#[derive(Deserialize)]
#[serde(untagged, expecting = "every piece must be a name, or {\"name\", \"color\", \"detail\"}")]
enum Written {
    Name(String),
    Full {
        name: String,
        #[serde(default)]
        color: Option<Rgb>,
        #[serde(default)]
        detail: Option<Rgb>,
    },
}
impl From<Written> for Worn {
    fn from(w: Written) -> Self {
        match w {
            Written::Name(name) => Self { name, color: None, detail: None },
            Written::Full { name, color, detail } => Self { name, color, detail },
        }
    }
}

/// A piece that has been read and checked.
pub struct Piece {
    pub name: String,
    pub info: Info,
    pub wear: Wear,
    pub bodies: Vec<Body>,
}
impl Piece {
    pub fn triangles(&self) -> usize {
        self.bodies.iter().map(|b| b.indices.len() / 3).sum()
    }
}

pub fn folder(project: &Path, name: &str) -> Result<PathBuf, String> {
    Ok(project.join(FOLDER).join(plain_name(name)?))
}
/// The names of all in a project.
pub fn names(project: &Path) -> Vec<String> {
    let all = std::fs::read_dir(project.join(FOLDER)).into_iter().flatten().flatten();
    let mut names: Vec<String> = all.filter(|f| f.path().join(SHAPE).is_file()).filter_map(|f| f.file_name().into_string().ok()).filter(|n| plain_name(n).is_ok()).collect();
    names.sort();
    names
}
pub fn info(project: &Path, name: &str) -> Result<Info, String> {
    let path = folder(project, name)?.join(ABOUT);
    match std::fs::read_to_string(&path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("clothes/{name}/{ABOUT}: {e}")),
        Err(_) => Ok(Info::default()),
    }
}

pub fn open(project: &Path, name: &str) -> Result<Piece, String> {
    let folder = folder(project, name)?;
    if !folder.join(SHAPE).is_file() {
        let all = names(project);
        let others = if all.is_empty() { "It has none yet".to_string() } else { format!("It has {}", all.join(", ")) };
        return Err(format!("there is no piece of clothing called '{name}' in the project. {others}. make_clothes makes new ones"));
    }
    let info = info(project, name)?;
    open_in(&folder, name, info)
}
/// Read and check the files of a piece in this folder.
pub fn open_in(folder: &Path, name: &str, info: Info) -> Result<Piece, String> {
    let wrong = |why: String| format!("the piece of clothing '{name}' can't be worn: {why}");
    let file = |n: &str| {
        let path = folder.join(n);
        match std::fs::metadata(&path) {
            Ok(m) if m.len() > MOST_BYTES => Err(wrong(format!("{n} is larger than {} MB", MOST_BYTES / 1_000_000))),
            _ => std::fs::read(&path).map_err(|e| wrong(format!("{n}: {e}"))),
        }
    };
    let (shape, masks) = (file(SHAPE)?, file(MASKS)?);
    let (w, h) = image::ImageReader::with_format(std::io::Cursor::new(&masks), image::ImageFormat::Png).into_dimensions().map_err(|e| wrong(format!("{MASKS}: {e}")))?;
    if w != h || !(16..=MOST_PIXELS).contains(&w) {
        return Err(wrong(format!("{MASKS} has {w} by {h} pixels, but it must be square, with at most {MOST_PIXELS} to a side")));
    }
    let wear = Wear::own(shape, masks);
    let bodies = wear.read().map_err(wrong)?;
    check(&bodies).map_err(wrong)?;
    Ok(Piece { name: name.into(), info, wear, bodies })
}

fn check(bodies: &[Body]) -> Result<(), String> {
    let count: usize = bodies.iter().map(|b| b.indices.len() / 3).sum();
    if count == 0 {
        return Err("it has no triangles".into());
    }
    if count > MOST_TRIANGLES {
        return Err(format!("it has {count} triangles, and {MOST_TRIANGLES} is the limit"));
    }
    for b in bodies {
        if let Some(n) = b.bones.iter().find(|n| !crate::kit::anime::BONES.contains(&n.as_str())) {
            return Err(format!("there is no bone called '{n}'. They are {}", crate::kit::anime::BONES.join(", ")));
        }
        if !b.pos.iter().chain(&b.normal).all(|p| p.is_finite()) || b.who.iter().any(|w| w.is_empty()) {
            return Err("some of its corners have no place, direction or bone".into());
        }
        // The box that every character has to fit in, with room for broad bodies.
        if let Some(p) = b.pos.iter().find(|p| p.x.abs() > 0.48 || !(-0.02..=1.90).contains(&p.y) || !(-0.46..=0.28).contains(&p.z)) {
            return Err(format!("it reaches to {:.2} {:.2} {:.2}, but a character has to stay within 0.48 m to both sides, 0 to 1.90 m in height, 0.28 m in front and 0.46 m behind. Metres, Y up, looking towards +Z", p.x, p.y, p.z));
        }
        if !b.uv.iter().all(|p| p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all()) {
            return Err("its places in the picture have to be from 0 to 1".into());
        }
    }
    Ok(())
}

/// What a character wears from this project.
pub fn worn(project: &Path, c: &Character) -> Result<Vec<Piece>, String> {
    let wanted = &c.outfit.pieces;
    if wanted.len() > MOST_WORN {
        return Err(format!("outfit.pieces has {} pieces, and {MOST_WORN} is the limit", wanted.len()));
    }
    let mut all: Vec<Piece> = vec![];
    for w in wanted {
        let mut p = open(project, &w.name)?;
        (p.info.color, p.info.detail) = (w.color.unwrap_or(p.info.color), w.detail.unwrap_or(p.info.detail));
        if let Some(other) = all.iter().find(|o| o.name == p.name || p.info.replaces != Replaces::Nothing && o.info.replaces == p.info.replaces) {
            return Err(if other.name == p.name { format!("'{}' is worn twice", p.name) } else { format!("'{}' and '{}' are worn in the same place", other.name, p.name) });
        }
        all.push(p);
    }
    if let Some(p) = all.iter().find(|p| p.info.replaces == Replaces::Shoes)
        && c.outfit.cut != crate::character::Cut::Trousers
        && !all.iter().any(|p| p.info.replaces == Replaces::Bottom)
    {
        return Err(format!("the shoes '{}' are worn with trousers: set outfit.cut to trousers, or wear a bottom of your own", p.name));
    }
    Ok(all)
}

/// The characters of a project that wear this piece, by their full names.
pub fn wearers(project: &Path, name: &str) -> Vec<String> {
    let all = std::fs::read_dir(project.join("characters")).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json"));
    let wears = |p: &Path| std::fs::read_to_string(p).ok().and_then(|t| Character::read(&t).ok()).is_some_and(|c| c.outfit.pieces.iter().any(|w| w.name == name));
    let mut names: Vec<String> = all.filter(|p| wears(p)).filter_map(|p| Some(format!("{PREFIX}{}", p.file_stem()?.to_str()?))).collect();
    names.sort();
    names
}

/// One piece, as AI tools are told about it.
pub fn describe(project: &Path, name: &str) -> Value {
    let worn_by: Vec<String> = wearers(project, name).iter().map(|n| n[PREFIX.len()..].into()).collect();
    match open(project, name) {
        Ok(p) => json!({ "name": name, "about": p.info.about, "replaces": p.info.replaces, "color": p.info.color, "detail": p.info.detail, "mirror": p.info.mirror, "triangles": p.triangles(), "worn_by": worn_by }),
        Err(e) => json!({ "name": name, "error": e, "worn_by": worn_by }),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A knee pad of the engine's as somebody's own piece.
    pub fn put(project: &Path, name: &str, info: &Info) {
        let f = folder(project, name).unwrap();
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join(SHAPE), include_bytes!("kit/wear/gear-knee.glb")).unwrap();
        std::fs::write(f.join(MASKS), include_bytes!("kit/wear/gear.png")).unwrap();
        std::fs::write(f.join(ABOUT), serde_json::to_string(info).unwrap()).unwrap();
    }

    #[test]
    fn a_character_wears_what_its_project_has() {
        let home = std::env::temp_dir().join(format!("railshot-clothes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let p = home.as_path();
        put(p, "pad", &Info { mirror: true, ..Default::default() });
        put(p, "shorts", &Info { replaces: Replaces::Bottom, ..Default::default() });
        put(p, "hat", &Info { replaces: Replaces::Head, ..Default::default() });
        put(p, "shirt", &Info { replaces: Replaces::Top, ..Default::default() });
        put(p, "boots", &Info { replaces: Replaces::Shoes, ..Default::default() });
        assert_eq!(names(p), ["boots", "hat", "pad", "shirt", "shorts"]);
        let make = |pieces: &str| Character::read(&format!(r#"{{"outfit":{{"pieces":{pieces}}}}}"#)).and_then(|c| c.make_in(p));
        let (none, both) = (make("[]").unwrap(), make(r##"["pad", {"name":"shirt","color":"#ff0000"}, "shorts", "hat", "boots"]"##).unwrap());
        assert!(both.surfaces.iter().any(|s| s.info.about == "pad"));
        assert!(none.surfaces.iter().all(|s| s.info.about != "pad"));
        for (wrong, why) in [(r#"["hood"]"#, "no piece of clothing called 'hood'"), (r#"["pad","pad"]"#, "twice"), (r#"["boots"]"#, "trousers"), (r#"[3]"#, "a name"), (r#"["../x"]"#, "")] {
            assert!(make(wrong).err().unwrap().contains(why), "{wrong}");
        }
        put(p, "other", &Info { replaces: Replaces::Top, ..Default::default() });
        assert!(make(r#"["shirt","other"]"#).err().unwrap().contains("same place"));
        // Damaged files say what is wrong and never stop the engine.
        std::fs::write(p.join("clothes/pad").join(SHAPE), b"glTF").unwrap();
        assert!(make(r#"["pad"]"#).is_err());
        assert!(describe(p, "pad")["error"].is_string());
        std::fs::create_dir_all(p.join("characters")).unwrap();
        std::fs::write(p.join("characters/rin.json"), r#"{"outfit":{"pieces":["hat"]}}"#).unwrap();
        assert_eq!(wearers(p, "hat"), ["character/rin"]);
        let _ = std::fs::remove_dir_all(&home);
    }
}
