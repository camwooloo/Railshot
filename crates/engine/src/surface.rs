//! Materials made from pictures: scanned ones that repeat, and the ones that come with a model.
//!
//! Each is a folder in `materials` with a `material.json` and up to three pictures:
//! `color.png` (colour, and what is cut away), `fine.png` (direction x and y, roughness, shade in gaps)
//! and `extra.png` (own light, and how metallic it is).

use crate::assets::plain_name;
use image::{RgbaImage, imageops};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Larger pictures are made smaller when they come in.
const MAX_SIDE: u32 = 4096;
const MAX_PICTURE_FILE: u64 = 400_000_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Info {
    pub about: String,
    /// Where it comes from, and under which licence.
    pub source: String,
    /// Metres that one picture covers on basic shapes.
    pub tile: f32,
    /// Used where there is no picture for it.
    pub color: [f32; 3],
    pub roughness: f32,
    pub metal: f32,
    pub normal_strength: f32,
    /// Strength of its own light.
    pub glow: f32,
    /// Parts of it are cut away, as with leaves and fences. It is then seen from both sides.
    pub cutout: bool,
    /// Drawn as in an anime, in every graphics style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toon: Option<Toon>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToonKind {
    #[default]
    Cloth,
    Skin,
    /// Skin that hardly shades itself. Its picture can hold several faces: up to four are two by two, up to nine three by three, up to sixteen four by four.
    Face,
    /// Gets a ring of light. The picture's height has to run along the strands.
    Hair,
    Metal,
    /// Flat pictures of leaves, blossom or grass. Both sides look alike, and light falls on the whole crown as on one mass.
    Leaf,
}

/// How a surface is shaded and outlined when it is drawn as in an anime.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Toon {
    pub kind: ToonKind,
    /// What the colour is multiplied with in the shade.
    pub shade: [f32; 3],
    /// Where the shade begins: 0 is where the light just passes by, above 0 there is more shade.
    pub edge: f32,
    /// How soft that edge is. 0.02 is a clean line.
    pub soft: f32,
    /// Colour and width in millimetres of the ink line around it. 0 is none.
    pub line: [f32; 3],
    pub line_width: f32,
    /// Strength of the ring of light on hair, or of the light on metal.
    pub shine: f32,
    /// Moves the ring of light along the hair.
    pub shine_place: f32,
    /// Bright edge on the side of the light.
    pub rim: f32,
    /// How much of the real material shows below the drawing: true highlights and reflections, soft light and dark corners. 0 is a flat drawing, 1 is close to real.
    pub real: f32,
    /// Threads of cloth, or single hairs, across the width of the picture. They show from nearby. 0 is none.
    pub threads: f32,
    /// Small folds of cloth across the width of the picture, which bend the edge of the shade. 0 is none, 12 suits a coat.
    pub folds: f32,
    /// Names of the faces in the picture, row by row, at most 16. The first is the usual one. The second and third are used for blinking.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<String>,
}

impl Default for Toon {
    fn default() -> Self {
        Self {
            kind: ToonKind::Cloth,
            shade: [0.55, 0.5, 0.68],
            edge: 0.05,
            soft: 0.03,
            line: [0.03, 0.02, 0.035],
            line_width: 1.1,
            shine: 0.5,
            shine_place: 0.0,
            rim: 0.5,
            real: 0.0,
            threads: 0.0,
            folds: 0.0,
            faces: vec![],
        }
    }
}

impl Default for Info {
    fn default() -> Self {
        Self {
            about: String::new(),
            source: String::new(),
            tile: 2.0,
            color: [0.5; 3],
            roughness: 0.7,
            metal: 0.0,
            normal_strength: 1.0,
            glow: 0.0,
            cutout: false,
            toon: None,
        }
    }
}

#[derive(Clone, Default)]
pub struct Surface {
    pub info: Info,
    pub color: Option<Arc<RgbaImage>>,
    pub fine: Option<Arc<RgbaImage>>,
    pub extra: Option<Arc<RgbaImage>>,
    /// What moves and shines on it by itself. The colours then come from the model.
    pub living: Option<Arc<crate::living::Living>>,
}

impl Surface {
    pub fn load(folder: &Path) -> Result<Self, String> {
        let show = |e: String| {
            format!(
                "{}: {e}",
                folder.file_name().unwrap_or_default().to_string_lossy()
            )
        };
        let text = std::fs::read_to_string(folder.join("material.json"))
            .map_err(|e| show(e.to_string()))?;
        let info: Info = serde_json::from_str(&text).map_err(|e| show(e.to_string()))?;
        let numbers = [
            info.tile,
            info.roughness,
            info.metal,
            info.normal_strength,
            info.glow,
        ];
        if numbers
            .iter()
            .chain(&info.color)
            .any(|v| !v.is_finite() || *v < 0.0 || *v > 1000.0)
            || info.tile < 0.001
        {
            return Err(show("a number is out of range".into()));
        }
        if let Some(t) = &info.toon {
            let numbers = [
                t.edge,
                t.soft,
                t.line_width,
                t.shine,
                t.shine_place,
                t.rim,
                t.real,
                t.threads,
                t.folds,
            ];
            if numbers
                .iter()
                .chain(&t.shade)
                .chain(&t.line)
                .any(|v| !v.is_finite() || v.abs() > 100.0)
            {
                return Err(show("a number for toon is out of range".into()));
            }
        }
        let picture = |name: &str| -> Result<Option<Arc<RgbaImage>>, String> {
            let file = folder.join(name);
            if file.is_file() {
                Ok(Some(Arc::new(open_picture(&file)?)))
            } else {
                Ok(None)
            }
        };
        Ok(Self {
            info,
            color: picture("color.png")?,
            fine: picture("fine.png")?,
            extra: picture("extra.png")?,
            living: None,
        })
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        for (name, picture) in [
            ("color.png", &self.color),
            ("fine.png", &self.fine),
            ("extra.png", &self.extra),
        ] {
            let file = folder.join(name);
            match picture {
                Some(p) => p.save(&file).map_err(|e| e.to_string())?,
                None => drop(std::fs::remove_file(&file)),
            }
        }
        let text = serde_json::to_string_pretty(&self.info).map_err(|e| e.to_string())?;
        std::fs::write(folder.join("material.json"), text).map_err(|e| e.to_string())
    }
}

/// Where a value comes from: one channel of a picture, or its opposite.
#[derive(Clone)]
pub struct Channel {
    pub picture: Arc<RgbaImage>,
    pub channel: usize,
    pub invert: bool,
}

/// A material as other programs describe it.
#[derive(Clone)]
pub struct Recipe {
    pub name: String,
    pub color: [f32; 4],
    pub color_picture: Option<Arc<RgbaImage>>,
    pub opacity: Option<Channel>,
    pub normal: Option<Arc<RgbaImage>>,
    /// Green points down in the picture, as DirectX and Unreal have it.
    pub normal_down: bool,
    pub normal_strength: f32,
    pub roughness: f32,
    pub rough_picture: Option<Channel>,
    pub metal: f32,
    pub metal_picture: Option<Channel>,
    pub shade: Option<Channel>,
    pub glow: [f32; 3],
    pub glow_picture: Option<Arc<RgbaImage>>,
    pub cutout: bool,
    /// What it is cut off at.
    pub cutoff: f32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self {
            name: String::new(),
            color: [1.0; 4],
            color_picture: None,
            opacity: None,
            normal: None,
            normal_down: false,
            normal_strength: 1.0,
            roughness: 0.7,
            rough_picture: None,
            metal: 0.0,
            metal_picture: None,
            shade: None,
            glow: [0.0; 3],
            glow_picture: None,
            cutout: false,
            cutoff: 0.5,
        }
    }
}

fn to_linear(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
fn to_srgb(v: f32) -> u8 {
    let c = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}
fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Recipe {
    /// Mix everything into the three pictures that the engine reads.
    pub fn cook(&self) -> Surface {
        let channels = [
            &self.opacity,
            &self.rough_picture,
            &self.metal_picture,
            &self.shade,
        ];
        let pictures = [&self.color_picture, &self.normal, &self.glow_picture];
        let side = |p: &RgbaImage| p.width().max(p.height());
        let size = channels
            .iter()
            .filter_map(|c| c.as_ref().map(|c| side(&c.picture)))
            .chain(pictures.iter().filter_map(|p| p.as_ref().map(|p| side(p))))
            .max();
        let glow = self.glow.iter().copied().fold(0.0, f32::max);
        let mut info = Info {
            about: self.name.clone(),
            color: [self.color[0], self.color[1], self.color[2]].map(|c| c.clamp(0.0, 1.0)),
            roughness: self.roughness.clamp(0.0, 1.0),
            metal: self.metal.clamp(0.0, 1.0),
            normal_strength: self.normal_strength.clamp(0.0, 10.0),
            glow: if self.glow_picture.is_some() || glow > 0.0 {
                glow.clamp(0.0, 1000.0)
            } else {
                0.0
            },
            cutout: self.cutout,
            ..Default::default()
        };
        let Some(size) = size.map(|s| s.next_power_of_two().clamp(4, MAX_SIDE)) else {
            if glow > 0.0 {
                // Plain light: its colour is the material's colour.
                info.color = self.glow.map(|c| c / glow);
            }
            info.cutout = false;
            return Surface {
                info,
                ..Default::default()
            };
        };
        let fit = |p: &RgbaImage| -> RgbaImage {
            if p.dimensions() == (size, size) {
                p.clone()
            } else {
                imageops::resize(p, size, size, imageops::FilterType::Triangle)
            }
        };
        let read = |c: &Option<Channel>| {
            c.as_ref().map(|c| {
                let p = fit(&c.picture);
                let (channel, invert) = (c.channel, c.invert);
                move |i: usize| {
                    let v = p.as_raw()[i * 4 + channel] as f32 / 255.0;
                    if invert { 1.0 - v } else { v }
                }
            })
        };
        let count = (size * size) as usize;
        let picture = |f: &dyn Fn(usize) -> [u8; 4]| {
            RgbaImage::from_raw(size, size, (0..count).flat_map(f).collect()).map(Arc::new)
        };

        let (base, opacity) = (self.color_picture.as_deref().map(fit), read(&self.opacity));
        let color = picture(&|i| {
            let mut c = [self.color[0], self.color[1], self.color[2]];
            let mut a = self.color[3];
            if let Some(b) = &base {
                let p = &b.as_raw()[i * 4..i * 4 + 4];
                c = [0, 1, 2].map(|k| c[k] * to_linear(p[k]));
                a *= p[3] as f32 / 255.0;
            }
            if let Some(o) = &opacity {
                a = o(i);
            }
            // The engine always cuts at one half.
            let a = if self.cutout {
                a * 0.5 / self.cutoff.clamp(0.02, 0.98)
            } else {
                1.0
            };
            [to_srgb(c[0]), to_srgb(c[1]), to_srgb(c[2]), byte(a)]
        });
        let (normal, rough, shade) = (
            self.normal.as_deref().map(fit),
            read(&self.rough_picture),
            read(&self.shade),
        );
        let fine = (normal.is_some() || rough.is_some() || shade.is_some())
            .then(|| {
                picture(&|i| {
                    let (x, mut y) = normal
                        .as_ref()
                        .map_or((128, 128), |n| (n.as_raw()[i * 4], n.as_raw()[i * 4 + 1]));
                    if self.normal_down {
                        y = 255 - y;
                    }
                    let r = self.roughness * rough.as_ref().map_or(1.0, |r| r(i));
                    [x, y, byte(r), byte(shade.as_ref().map_or(1.0, |s| s(i)))]
                })
            })
            .flatten();
        let (light, metal) = (
            self.glow_picture.as_deref().map(fit),
            read(&self.metal_picture),
        );
        let extra = (light.is_some() || metal.is_some() || glow > 0.0)
            .then(|| {
                picture(&|i| {
                    let g = [0, 1, 2].map(|k| {
                        let own = if glow > 0.0 { self.glow[k] / glow } else { 0.0 };
                        light
                            .as_ref()
                            .map_or(if glow > 0.0 { to_srgb(own) } else { 0 }, |l| {
                                to_srgb(own * to_linear(l.as_raw()[i * 4 + k]))
                            })
                    });
                    [
                        g[0],
                        g[1],
                        g[2],
                        byte(self.metal * metal.as_ref().map_or(1.0, |m| m(i))),
                    ]
                })
            })
            .flatten();
        Surface {
            info,
            color,
            fine,
            extra,
            living: None,
        }
    }
}

pub fn open_picture(file: &Path) -> Result<RgbaImage, String> {
    let show = |e: String| {
        format!(
            "{}: {e}",
            file.file_name().unwrap_or_default().to_string_lossy()
        )
    };
    if std::fs::metadata(file)
        .map_err(|e| show(e.to_string()))?
        .len()
        > MAX_PICTURE_FILE
    {
        return Err(show("the picture is too large".into()));
    }
    let p = image::ImageReader::open(file)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|e| show(e.to_string()))?;
    Ok(p.decode().map_err(|e| show(e.to_string()))?.into_rgba8())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Color,
    Normal {
        down: bool,
    },
    Rough,
    Gloss,
    Metal,
    Shade,
    Opacity,
    Glow,
    /// Red: shade in gaps, green: roughness, blue: metal.
    Packed,
    Height,
}

/// What a picture is for, from the usual names: `rock_diff_1k`, `Rock_BaseColor`, `T_Rock_N`, `Rock_NormalDX`.
/// Also gives the part of the name that all pictures of one material share.
fn role_of(stem: &str) -> Option<(Role, String)> {
    let mut words: Vec<String> = vec![];
    let mut last = ' ';
    for c in stem.chars() {
        if !c.is_ascii_alphanumeric() {
            words.push(String::new());
        } else {
            // "BaseColor" is two words, "ORM" and "1K" are one.
            if words.is_empty() || (c.is_ascii_uppercase() && last.is_ascii_lowercase()) {
                words.push(String::new());
            }
            if let Some(w) = words.last_mut() {
                w.push(c.to_ascii_lowercase());
            }
        }
        last = c;
    }
    words.retain(|w| !w.is_empty());
    let unreal = words.first().is_some_and(|w| w == "t");
    let size = |w: &String| {
        w.strip_suffix('k')
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
            || w.parse::<u32>()
                .is_ok_and(|n| n.is_power_of_two() && n >= 256)
            || ["png", "jpg", "tga", "lod0"].contains(&w.as_str())
    };
    while words.last().is_some_and(size) {
        words.pop();
    }
    let take = |n: usize| {
        words
            .len()
            .checked_sub(n)
            .map(|i| words[i..].concat())
            .unwrap_or_default()
    };
    let named = |text: &str| {
        Some(match text {
            "basecolor" | "basecolour" | "color" | "colour" | "albedo" | "diffuse" | "diff"
            | "col" | "d" | "bc" | "basemap" => Role::Color,
            "normaldx" | "nordx" | "normaldirectx" => Role::Normal { down: true },
            "normalgl" | "norgl" | "normalopengl" | "normal" | "nor" | "nrm" | "normalmap" => {
                Role::Normal { down: false }
            }
            "n" => Role::Normal { down: unreal },
            "roughness" | "rough" | "r" => Role::Rough,
            "gloss" | "glossiness" => Role::Gloss,
            "metallic" | "metalness" | "metal" | "m" => Role::Metal,
            "ambientocclusion" | "occlusion" | "ao" => Role::Shade,
            "opacity" | "alpha" | "mask" => Role::Opacity,
            "emissive" | "emission" | "emit" | "e" => Role::Glow,
            "orm" | "arm" | "occlusionroughnessmetallic" | "aorm" => Role::Packed,
            "displacement" | "disp" | "height" | "h" | "bump" => Role::Height,
            _ => return None,
        })
    };
    (1..=3).rev().find_map(|n| {
        let role = named(&take(n))?;
        Some((role, words[..words.len() - n].join("_")))
    })
}

/// Pictures in a folder that belong together, by the name they share.
pub struct PictureSet {
    pub name: String,
    pictures: Vec<(Role, PathBuf)>,
}

impl PictureSet {
    pub fn has_color(&self) -> bool {
        self.pictures.iter().any(|p| p.0 == Role::Color)
    }
    /// Read the pictures. `down` says that normals point down even if their name doesn't.
    pub fn recipe(&self, down: bool) -> Result<Recipe, String> {
        let mut r = Recipe {
            name: self.name.clone(),
            ..Default::default()
        };
        for (role, file) in &self.pictures {
            if *role == Role::Height {
                continue;
            }
            let p = Arc::new(open_picture(file)?);
            let one = |channel, invert| {
                Some(Channel {
                    picture: p.clone(),
                    channel,
                    invert,
                })
            };
            match role {
                Role::Color => {
                    // A colour picture with see-through parts is a cutout, such as leaves.
                    r.cutout |= p.pixels().any(|p| p[3] < 100);
                    r.color_picture = Some(p.clone());
                }
                Role::Normal { down: named } => {
                    (r.normal, r.normal_down) = (Some(p.clone()), *named || down)
                }
                Role::Rough => (r.rough_picture, r.roughness) = (one(0, false), 1.0),
                Role::Gloss => (r.rough_picture, r.roughness) = (one(0, true), 1.0),
                Role::Metal => (r.metal_picture, r.metal) = (one(0, false), 1.0),
                Role::Shade => r.shade = one(0, false),
                Role::Opacity => (r.opacity, r.cutout) = (one(0, false), true),
                Role::Glow => (r.glow_picture, r.glow) = (Some(p.clone()), [2.0; 3]),
                Role::Packed => {
                    (r.shade, r.rough_picture, r.metal_picture) =
                        (one(0, false), one(1, false), one(2, false));
                    (r.roughness, r.metal) = (1.0, 1.0);
                }
                Role::Height => {}
            }
        }
        Ok(r)
    }
}

/// Look through a folder and what lies in it for pictures of materials.
pub fn picture_sets(folder: &Path) -> Vec<PictureSet> {
    let mut sets: Vec<PictureSet> = vec![];
    for file in files_in(folder) {
        let ending = file
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !["png", "jpg", "jpeg", "tga", "webp", "bmp", "tif", "tiff"].contains(&ending.as_str()) {
            continue;
        }
        let Some((role, name)) = file.file_stem().and_then(|s| s.to_str()).and_then(role_of) else {
            continue;
        };
        let i = sets.iter().position(|s| s.name == name).unwrap_or_else(|| {
            sets.push(PictureSet {
                name,
                pictures: vec![],
            });
            sets.len() - 1
        });
        let known = sets[i]
            .pictures
            .iter_mut()
            .find(|p| std::mem::discriminant(&p.0) == std::mem::discriminant(&role));
        match known {
            // Both kinds of normals come with many scans. The engine's own kind wins.
            Some(p) if role == (Role::Normal { down: false }) => *p = (role, file),
            Some(_) => {}
            None => sets[i].pictures.push((role, file)),
        }
    }
    sets
}

/// All files in a folder and three levels below it, but never without end.
pub fn files_in(folder: &Path) -> Vec<PathBuf> {
    let (mut found, mut open) = (vec![], vec![(folder.to_path_buf(), 0)]);
    while let Some((at, depth)) = open.pop() {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < 3 {
                open.push((entry.path(), depth + 1));
            } else if kind.is_file() {
                found.push(entry.path());
            }
            if found.len() > 5000 {
                return found;
            }
        }
    }
    found.sort();
    found
}

/// Turn any text into a name that can be a folder.
pub fn tidy_name(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.truncate(40);
    let out = out.trim_matches('-').to_string();
    if plain_name(&out).is_ok() {
        out
    } else {
        "material".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_usual_picture_names() {
        let is = |name: &str, role: Role, shared: &str| {
            assert_eq!(role_of(name), Some((role, shared.into())), "{name}")
        };
        is("rock_wall_08_diff_2k", Role::Color, "rock_wall_08");
        is(
            "rock_wall_08_nor_gl_2k",
            Role::Normal { down: false },
            "rock_wall_08",
        );
        is("rock_wall_08_arm_2k", Role::Packed, "rock_wall_08");
        is(
            "Bricks076_1K-PNG_NormalDX",
            Role::Normal { down: true },
            "bricks076_1k_png",
        );
        is("T_Statue_N", Role::Normal { down: true }, "t_statue");
        is("T_Statue_ORM", Role::Packed, "t_statue");
        is("Chair_BaseColor", Role::Color, "chair");
        is("Wood_AmbientOcclusion", Role::Shade, "wood");
        assert_eq!(role_of("readme"), None);
    }

    #[test]
    fn cooks_pictures_into_the_engines_own() {
        let one = |c: [u8; 4]| Arc::new(RgbaImage::from_pixel(8, 8, image::Rgba(c)));
        let packed = one([200, 100, 255, 255]);
        let channel = |channel| {
            Some(Channel {
                picture: packed.clone(),
                channel,
                invert: false,
            })
        };
        let s = Recipe {
            color_picture: Some(one([255, 128, 0, 64])),
            normal: Some(one([128, 30, 255, 255])),
            normal_down: true,
            roughness: 1.0,
            metal: 1.0,
            rough_picture: channel(1),
            metal_picture: channel(2),
            shade: channel(0),
            cutout: true,
            cutoff: 0.25,
            ..Default::default()
        }
        .cook();
        assert_eq!(s.color.unwrap().get_pixel(3, 3).0, [255, 128, 0, 128]);
        assert_eq!(s.fine.unwrap().get_pixel(3, 3).0, [128, 225, 100, 200]);
        assert_eq!(s.extra.unwrap().get_pixel(3, 3).0, [0, 0, 0, 255]);
        let plain = Recipe {
            glow: [4.0, 2.0, 0.0],
            ..Default::default()
        }
        .cook();
        assert!(
            plain.color.is_none() && plain.info.glow == 4.0 && plain.info.color == [1.0, 0.5, 0.0]
        );
    }
}
