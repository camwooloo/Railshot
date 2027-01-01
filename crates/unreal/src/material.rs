//! Materials. In a packaged game they are finished programs for the graphics card, so what they were made of can only be
//! told from their settings and from the names of their pictures. [`look`] makes the best of that.

use std::sync::Arc;

use crate::package::Package;
use crate::project::{Place, Project};
use crate::value::{Settings, Value};

#[derive(Clone, Debug, Default)]
pub struct Material {
    pub name: String,
    pub numbers: Vec<(String, f64)>,
    pub colors: Vec<(String, [f64; 4])>,
    /// Pictures by the name of their setting.
    pub pictures: Vec<(String, Place)>,
    /// Every other picture that it uses.
    pub others: Vec<Place>,
    /// `BLEND_Opaque`, `BLEND_Masked`, `BLEND_Translucent` and so on.
    pub blend: String,
    pub both_sides: bool,
    pub cut: f64,
    /// Not lit, as skies and screens are.
    pub unlit: bool,
}

/// One channel of a picture: 0 is red. `less` means that high values stand for little.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub picture: Place,
    pub channel: usize,
    pub less: bool,
}

/// What a material looks like, as far as it can be told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub color: Option<[f64; 3]>,
    pub color_picture: Option<Place>,
    pub bumps: Option<Place>,
    pub rough: Option<f64>,
    pub rough_picture: Option<Channel>,
    pub metal: Option<f64>,
    pub metal_picture: Option<Channel>,
    pub shade: Option<Channel>,
    pub opacity: Option<Channel>,
    pub glow: [f64; 3],
    pub glow_picture: Option<Place>,
    /// Parts are cut away below this.
    pub cut: Option<f64>,
    pub see_through: bool,
    /// How often its pictures repeat.
    pub repeat: Option<[f64; 2]>,
}

fn named(list: &[Value]) -> impl Iterator<Item = (&str, &Settings)> {
    list.iter().filter_map(|v| match v {
        Value::Struct(s) => Some((s.group("ParameterInfo").and_then(|i| i.text("Name")).or(s.text("ParameterName"))?, s)),
        _ => None,
    })
}

fn add<T>(list: &mut Vec<(String, T)>, name: &str, value: T) {
    if !list.iter().any(|l| l.0.eq_ignore_ascii_case(name)) {
        list.push((name.into(), value));
    }
}

impl Project {
    fn place_of(&mut self, p: &Arc<Package>, value: &Value) -> Option<Place> {
        let found = match value {
            Value::Object(i) => self.locate(p, *i)?,
            Value::Text(t) => self.at_path(t)?,
            _ => return None,
        };
        found.0.class(&found.0.exports[found.1]).contains("Texture").then(|| Self::place(&found))
    }

    /// A material with everything that the ones it is made from give it.
    pub fn material(&mut self, p: &Arc<Package>, at: usize) -> Result<Material, String> {
        let mut out = Material { name: p.exports[at].name.clone(), cut: 0.3333, ..Default::default() };
        let (mut p, mut at) = (p.clone(), at);
        let (mut blend, mut both, mut cut) = (None, None, None);
        for _ in 0..20 {
            let (s, start) = self.read(&p, at)?;
            for (name, v) in named(s.list("ScalarParameterValues")) {
                add(&mut out.numbers, name, v.number("ParameterValue").unwrap_or(0.0));
            }
            for (name, v) in named(s.list("VectorParameterValues")) {
                add(&mut out.colors, name, v.numbers("ParameterValue").unwrap_or([0.0; 4]));
            }
            for (name, v) in named(s.list("TextureParameterValues")) {
                if let Some(t) = v.get("ParameterValue").and_then(|v| self.place_of(&p, v)) {
                    add(&mut out.pictures, name, t);
                }
            }
            // Instances say these only when they differ from their parent.
            let own = s.group("BasePropertyOverrides");
            let from = own.unwrap_or(&s);
            let says = |flag: &str| own.is_none() || from.yes(flag).unwrap_or(false);
            if says("bOverride_BlendMode") {
                blend = blend.or(from.text("BlendMode").map(String::from));
            }
            if says("bOverride_TwoSided") {
                both = both.or(from.yes("TwoSided"));
            }
            if says("bOverride_OpacityMaskClipValue") {
                cut = cut.or(from.number("OpacityMaskClipValue"));
            }
            out.unlit |= from.text("ShadingModel") == Some("MSM_Unlit");
            let e = &p.exports[at];
            let mut apart = None;
            if self.version.five(0) {
                let mut r = crate::bytes::Reader { data: &p.data[..e.at + e.size], at: start };
                if r.flag() == Ok(true) {
                    apart = self.settings_at(&p, at, r.at, "MaterialCachedExpressionData").ok();
                }
            }
            if let Some(c) = apart.as_ref().or(s.group("CachedExpressionData")) {
                self.add_usual(&p, c, &mut out);
            }
            for t in ["CachedReferencedTextures", "ReferencedTextures", "ReferencedDefaultTextures"].iter().flat_map(|n| s.list(n)) {
                self.add_other(&p, t, &mut out);
            }
            let Some(parent) = s.object("Parent").and_then(|i| self.locate(&p, i)) else { break };
            (p, at) = parent;
        }
        out.blend = blend.unwrap_or_else(|| "BLEND_Opaque".into());
        out.both_sides = both.unwrap_or(false);
        out.cut = cut.unwrap_or(0.3333);
        Ok(out)
    }

    fn add_other(&mut self, p: &Arc<Package>, value: &Value, out: &mut Material) {
        if let Some(t) = self.place_of(p, value)
            && !out.others.contains(&t)
        {
            out.others.push(t);
        }
    }

    /// The values that the material itself was given for its settings.
    fn add_usual(&mut self, p: &Arc<Package>, c: &Settings, out: &mut Material) {
        let (of, names, third) = match c.group("Parameters") {
            Some(s) => (s, "ParameterInfos", 2),
            None => (c, "ParameterInfoSet", 3),
        };
        let list = |kind: u32| -> Vec<String> {
            let Some(Value::Struct(s)) = of.0.iter().find(|s| s.0 == "RuntimeEntries" && s.1 == kind).map(|s| &s.2) else { return vec![] };
            s.list(names).iter().map(|v| if let Value::Struct(s) = v { s.text("Name").unwrap_or_default().into() } else { String::new() }).collect()
        };
        for (name, v) in list(0).iter().zip(of.list("ScalarValues")) {
            if let Value::Float(v) = v {
                add(&mut out.numbers, name, *v);
            }
        }
        for (name, v) in list(1).iter().zip(of.list("VectorValues")) {
            if let Value::Numbers(v) = v
                && let Ok(v) = v[..].try_into()
            {
                add(&mut out.colors, name, v);
            }
        }
        for (name, v) in list(third).iter().zip(of.list("TextureValues")) {
            if let Some(t) = self.place_of(p, v) {
                add(&mut out.pictures, name, t);
            }
        }
        for t in c.list("ReferencedTextures") {
            self.add_other(p, t, out);
        }
    }

    /// What a material looks like, as far as it can be told.
    pub fn look(&mut self, m: &Material) -> Look {
        look(m, |place| {
            let p = self.package(&place.path).ok()?;
            (p.class(&p.exports[place.at]) == "Texture2D").then(|| self.texture_kind(&p, place.at).ok()).flatten()
        })
    }
}

/// What a material looks like, guessed from names and from what its pictures were made for.
///
/// `kind` tells of a picture how it is compressed, such as `TC_Normalmap`, and whether its colours are as seen. Nothing if it is no flat picture.
pub fn look(m: &Material, mut kind: impl FnMut(&Place) -> Option<(String, bool)>) -> Look {
    let mut out = Look {
        cut: (m.blend == "BLEND_Masked").then_some(m.cut),
        see_through: ["BLEND_Translucent", "BLEND_Additive", "BLEND_Modulate", "BLEND_AlphaComposite", "BLEND_TranslucentColoredTransmittance"].contains(&m.blend.as_str()),
        ..Default::default()
    };
    let used: Vec<Place> = m.pictures.iter().map(|p| p.1.clone()).collect();
    let others = m.others.iter().filter(|o| !used.contains(o)).map(|o| ("", o));
    let mut spare = vec![];
    for (setting, place) in m.pictures.iter().map(|(n, p)| (n.as_str(), p)).chain(others) {
        let name = place.path.rsplit('/').next().and_then(|n| n.split('.').next()).unwrap_or_default();
        // Stand-ins that say nothing about the material.
        if place.path.starts_with("Engine/") && ["default", "black", "white", "gray", "grey", "flat"].iter().any(|w| name.to_lowercase().contains(w)) {
            continue;
        }
        let Some((made_for, srgb)) = kind(place) else { continue };
        let role = role(name, setting, &made_for, srgb);
        let one = |channel, less| Some(Channel { picture: place.clone(), channel, less });
        let set = |to: &mut Option<Channel>, channel, less| {
            if to.is_none() {
                *to = one(channel, less);
            }
        };
        match role {
            Role::Color => out.color_picture = out.color_picture.or(Some(place.clone())),
            Role::Bumps => out.bumps = out.bumps.or(Some(place.clone())),
            Role::Glow => out.glow_picture = out.glow_picture.or(Some(place.clone())),
            Role::Rough => set(&mut out.rough_picture, 0, false),
            Role::Gloss => set(&mut out.rough_picture, 0, true),
            Role::Metal => set(&mut out.metal_picture, 0, false),
            Role::Shade => set(&mut out.shade, 0, false),
            Role::Opacity => set(&mut out.opacity, 0, false),
            Role::Packed(rough, metal, shade) => {
                set(&mut out.rough_picture, rough, false);
                set(&mut out.metal_picture, metal, false);
                if let Some(s) = shade {
                    set(&mut out.shade, s, false);
                }
            }
            Role::Unknown if srgb => spare.push(place.clone()),
            // The name says something else, but colours are all that such a picture can be.
            Role::Nothing if srgb && made_for == "TC_Default" && m.pictures.len().max(m.others.len()) == 1 => spare.push(place.clone()),
            Role::Unknown | Role::Nothing => {}
        }
    }
    if out.color_picture.is_none() {
        out.color_picture = spare.into_iter().next();
    }
    if out.cut.is_some() && out.opacity.is_none() {
        out.opacity = out.color_picture.clone().map(|picture| Channel { picture, channel: 3, less: false });
    }
    if !out.see_through && out.cut.is_none() {
        out.opacity = None;
    }
    let has = |name: &str, words: &[&str]| {
        let name = name.to_lowercase();
        words.iter().any(|w| name.contains(w))
    };
    let glowing = ["emis", "glow", "illum"];
    let not_color = ["emis", "glow", "illum", "spec", "fresnel", "rim", "subsurface", "sss", "uv", "offset", "scale", "pos", "mask", "dirt", "edge", "snow", "moss", "detail"];
    let color = m.colors.iter().filter(|c| !has(&c.0, &not_color) && has(&c.0, &["color", "colour", "tint", "albedo", "diffuse"])).min_by_key(|c| !has(&c.0, &["base", "diffuse", "albedo", "main"]));
    // The only colour there is will be the one that is seen, whatever it is called.
    let color = color.or(m.colors.first().filter(|c| m.colors.len() == 1 && out.color_picture.is_none() && !has(&c.0, &not_color)));
    // A dark tint over a picture is a setting for something else.
    out.color = color.map(|c| [c.1[0], c.1[1], c.1[2]]).filter(|c| out.color_picture.is_none() || c.iter().any(|v| *v > 0.05));
    let number = |words: &[&str], not: &[&str]| m.numbers.iter().filter(|n| has(&n.0, words) && !has(&n.0, not)).min_by_key(|n| n.0.len()).map(|n| n.1);
    if out.rough_picture.is_none() {
        out.rough = number(&["rough"], &["min", "max", "detail", "contrast"]).filter(|v| (0.0..=1.0).contains(v));
    }
    if out.metal_picture.is_none() {
        out.metal = number(&["metal"], &["min", "max", "detail", "rough", "contrast"]).filter(|v| (0.0..=1.0).contains(v));
    }
    let light = m.colors.iter().find(|c| has(&c.0, &glowing)).map(|c| [c.1[0], c.1[1], c.1[2]]);
    let strength = number(&glowing, &["tile", "tiling", "scale", "speed"]).unwrap_or(1.0);
    if light.is_some() || out.glow_picture.is_some() {
        out.glow = light.unwrap_or([1.0; 3]).map(|v| (v * strength).clamp(0.0, 1000.0));
    } else if m.unlit {
        out.glow_picture = out.color_picture.clone();
        out.glow = out.color.unwrap_or([1.0; 3]);
    }
    let repeat = number(&["tiling", "tile", "uvscale", "uv scale", "uv_scale"], &["detail", "macro", "noise", "normal", "emis", "mask"]);
    out.repeat = repeat.filter(|v| *v > 0.01 && *v < 1000.0 && *v != 1.0).map(|v| [v, v]);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    Color,
    Bumps,
    Rough,
    Gloss,
    Metal,
    Shade,
    Opacity,
    Glow,
    /// The channels of roughness, metal and, when there is one, shade in corners.
    Packed(usize, usize, Option<usize>),
    /// Nothing that a material shows by itself.
    Nothing,
    Unknown,
}

/// The words of a name: `T_OldWall_BaseColor` is t, old, wall, base and color.
fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut before = ' ';
    for c in name.chars() {
        let starts = c.is_uppercase() && before.is_lowercase() || c.is_ascii_digit() != before.is_ascii_digit();
        if !c.is_alphanumeric() || starts {
            out.push(String::new());
        }
        if c.is_alphanumeric() {
            out.last_mut().unwrap().extend(c.to_lowercase());
        }
        before = c;
    }
    out.retain(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()));
    out
}

fn role(name: &str, setting: &str, kind: &str, srgb: bool) -> Role {
    if kind == "TC_Normalmap" {
        return Role::Bumps;
    }
    let by = |name: &str| -> Role {
        let words = words(name);
        let all = words.concat();
        let last = words.last().map_or("", String::as_str);
        let any = |list: &[&str]| list.iter().any(|w| words.iter().any(|x| x == w));
        let within = |list: &[&str]| list.iter().any(|w| all.contains(w));
        if within(&["lut", "flowmap", "noise", "gradient", "ramp", "detailmask", "macro", "cubemap"]) && !within(&["color", "albedo", "flute"]) {
            Role::Nothing
        } else if any(&["orm", "arm", "ord", "aorm", "ormh", "occlusionroughnessmetallic"]) || within(&["occlusionroughnessmetal", "aoroughnessmetal"]) {
            Role::Packed(1, 2, Some(0))
        } else if any(&["rma", "rmao"]) || within(&["roughnessmetallicao", "roughnessmetalao"]) {
            Role::Packed(0, 1, Some(2))
        } else if any(&["mra", "mrao"]) {
            Role::Packed(1, 0, Some(2))
        } else if within(&["metallicroughness", "metalrough"]) {
            Role::Packed(1, 2, None)
        } else if any(&["normal", "nrm", "normals", "nml", "norm"]) || within(&["normalmap", "bump"]) || ["n", "nm"].contains(&last) {
            Role::Bumps
        } else if within(&["basecolor", "albedo", "diffuse", "basecolour"]) || any(&["color", "colour", "diff", "col"]) || ["d", "bc", "c", "a", "alb", "base"].contains(&last) && srgb {
            Role::Color
        } else if within(&["emissive", "emission", "glow"]) || last == "e" {
            Role::Glow
        } else if within(&["roughness"]) || any(&["rough"]) || last == "r" {
            Role::Rough
        } else if within(&["gloss", "smoothness"]) {
            Role::Gloss
        } else if within(&["metallic", "metalness"]) || last == "m" && !srgb {
            Role::Metal
        } else if within(&["occlusion"]) || any(&["ao"]) {
            Role::Shade
        } else if within(&["opacity", "alpha", "transparen"]) {
            Role::Opacity
        } else if within(&["height", "displace", "specular"]) || ["h", "s"].contains(&last) {
            Role::Nothing
        } else {
            Role::Unknown
        }
    };
    // The name of the setting says it best, but many are only called "Texture".
    match (by(setting), by(name)) {
        (Role::Unknown, Role::Unknown) if kind == "TC_Masks" => Role::Packed(1, 2, Some(0)),
        (Role::Unknown, r) => r,
        // "Roughness" with a picture that holds three things.
        (Role::Rough | Role::Metal | Role::Shade, r @ Role::Packed(..)) => r,
        (r, _) => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_pictures_tell_what_they_are_for() {
        for (name, setting, kind, srgb, want) in [
            ("T_OldWall_BaseColor", "", "TC_Default", true, Role::Color),
            ("T_Brick_D", "Texture", "TC_Default", true, Role::Color),
            ("T_Brick_N", "", "TC_Normalmap", false, Role::Bumps),
            ("T_Brick_ORM", "Roughness", "TC_Masks", false, Role::Packed(1, 2, Some(0))),
            ("T_Brick_RMA", "", "TC_Masks", false, Role::Packed(0, 1, Some(2))),
            ("T_Lamp_Emissive", "", "TC_Default", true, Role::Glow),
            ("T_Chair_M", "", "TC_Masks", false, Role::Metal),
            ("T_Chair_Mask", "", "TC_Masks", false, Role::Packed(1, 2, Some(0))),
            ("Something", "", "TC_Default", true, Role::Unknown),
            ("T_Perlin_Noise_M", "", "TC_Masks", false, Role::Nothing),
        ] {
            assert_eq!(role(name, setting, kind, srgb), want, "{name}");
        }
    }
}
