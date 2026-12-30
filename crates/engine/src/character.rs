//! Drawn characters made from a few settings: face, eyes, hair, clothes and armour. No art files are needed.
//!
//! A character is a file in `characters`. It is used like any model, by its name.
//! The face and the hair are drawn here. Clothes and armour come from the wardrobe in `character/`, which
//! `tools/drawn-art/wardrobe.mjs` makes. Its colours are written as a role and a tone, and get the chosen colours here.

use crate::assets::Model;
use crate::drawing::Chance;
use crate::scene::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt::Write;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

const WARDROBE: &[u8] = include_bytes!("character/wardrobe.svgz");
/// Bones and animations.
const FIGURE: &str = include_str!("character/figure.json");

/// Numbers go from 0 to 1, and 0.5 is the usual.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Character {
    pub about: String,
    pub skin: Rgb,
    pub face: Face,
    pub eyes: Eyes,
    pub hair: Hair,
    pub outfit: Outfit,
    pub armour: Armour,
    /// Metres.
    pub height: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Face {
    pub width: f32,
    /// 0 is round, 1 pointed.
    pub chin: f32,
    pub nose: f32,
    pub mouth: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eyes {
    pub color: Rgb,
    pub size: f32,
    /// Above 0.5 the outer corners rise.
    pub tilt: f32,
    pub open: f32,
    pub lashes: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HairStyle { Long, Ponytail, Short }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hair {
    pub style: HairStyle,
    pub color: Rgb,
    /// The ends. Left out, they are a little warmer than the rest.
    pub tips: Option<Rgb>,
    /// The drawn lines. Left out, they are a dark tone of the hair.
    pub lines: Option<Rgb>,
    pub length: f32,
    pub fringe: f32,
    /// The feathered pin, in the accent colour.
    pub pin: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Outfit {
    /// The dress and the wrappings.
    pub main: Rgb,
    /// Leather and the cape.
    pub second: Rgb,
    /// Sash and stones.
    pub accent: Rgb,
    /// The long cloth under the dress.
    pub lining: Rgb,
    /// A colour, or false for none.
    pub scarf: Scarf,
    pub cape: bool,
    /// From 0.5 on the cloth is torn.
    pub torn: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scarf { Color(Rgb), On(bool) }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Amount { None, Light, Full }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Armour {
    pub amount: Amount,
    pub metal: Rgb,
    /// Trims, borders and buckles.
    pub accent: Rgb,
}

impl Default for Character {
    fn default() -> Self {
        Self { about: String::new(), skin: Rgb::hex(0xf9dccd), face: Default::default(), eyes: Default::default(), hair: Default::default(), outfit: Default::default(), armour: Default::default(), height: 1.72 }
    }
}
impl Default for Face {
    fn default() -> Self { Self { width: 0.5, chin: 0.5, nose: 0.5, mouth: 0.5 } }
}
impl Default for Eyes {
    fn default() -> Self { Self { color: Rgb::hex(0xe59a34), size: 0.5, tilt: 0.5, open: 0.5, lashes: 0.5 } }
}
impl Default for Hair {
    fn default() -> Self { Self { style: HairStyle::Long, color: Rgb::hex(0xead9ca), tips: None, lines: None, length: 0.5, fringe: 0.5, pin: true } }
}
impl Default for Outfit {
    fn default() -> Self {
        Self { main: Rgb::hex(0xecdfd6), second: Rgb::hex(0x4a414c), accent: Rgb::hex(0xee8a3a), lining: Rgb::hex(0x81303a), scarf: Scarf::On(false), cape: true, torn: 1.0 }
    }
}
impl Default for Armour {
    fn default() -> Self { Self { amount: Amount::Light, metal: Rgb::hex(0x8d8c98), accent: Rgb::hex(0xd99a3c) } }
}

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// A lighter or darker tone of a colour: 0.7 is the colour itself, 0 black and 1 white. Shade turns towards violet, or red in skin.
fn tone(c: Rgb, t: f32, skin: bool) -> Rgb {
    let v = c.linear();
    let l = (0.412_221_46 * v.x + 0.536_332_55 * v.y + 0.051_446 * v.z).cbrt();
    let m = (0.211_903_5 * v.x + 0.680_699_5 * v.y + 0.107_397 * v.z).cbrt();
    let s = (0.088_302_46 * v.x + 0.281_718_85 * v.y + 0.629_978_7 * v.z).cbrt();
    let (mut light, mut a, mut b) = (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_05 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s);
    if t <= 0.7 {
        let k = (t.max(0.0) / 0.7).powf(0.733);
        let turn = (1.0 - k) * k * light * 1.8;
        light *= k;
        // Black has no colour.
        let much = mix(0.75, 1.0, k) * (k * 5.0).min(1.0);
        a = a * much + turn * if skin { 0.13 } else { 0.03 };
        b = b * much + turn * if skin { 0.04 } else { -0.05 };
    } else {
        let k = ((t - 0.7) / 0.3).min(1.0);
        light = mix(light, 1.0, k);
        a *= 1.0 - k * 0.85;
        b *= 1.0 - k * 0.85;
    }
    let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    Rgb::from_linear(glam::Vec3::new(4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s, -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s))
}

/// A line whose width changes along the way, through points of x, y and width.
fn brush(points: &[[f32; 3]], fill: impl std::fmt::Display, more: &str) -> String {
    let n = points.len();
    let mut s = vec![];
    for i in 0..n - 1 {
        let p = [points[i.max(1) - 1], points[i], points[i + 1], points[(i + 2).min(n - 1)]];
        for k in 0..8 {
            let t = k as f32 / 8.0;
            s.push([0, 1, 2].map(|j| {
                let [a, b, c, d] = p.map(|q| q[j]);
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            }));
        }
    }
    s.push(points[n - 1]);
    let (mut one, mut other) = (vec![], vec![]);
    for (i, p) in s.iter().enumerate() {
        let (a, b) = (s[i.max(1) - 1], s[(i + 1).min(s.len() - 1)]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(0.001);
        let w = p[2].max(0.0) / 2.0;
        one.push([p[0] - dy / l * w, p[1] + dx / l * w]);
        other.push([p[0] + dy / l * w, p[1] - dx / l * w]);
    }
    let d: Vec<String> = one.iter().chain(other.iter().rev()).map(|p| format!("{:.1} {:.1}", p[0], p[1])).collect();
    format!("<path d=\"M{}Z\" fill=\"{fill}\" {more}/>", d.join("L"))
}
fn shape(d: impl std::fmt::Display, fill: impl std::fmt::Display, more: &str) -> String {
    format!("<path d=\"{d}\" fill=\"{fill}\" {more}/>")
}
fn oval(x: f32, y: f32, rx: f32, ry: f32, fill: impl std::fmt::Display, more: &str) -> String {
    format!("<ellipse cx=\"{x:.1}\" cy=\"{y:.1}\" rx=\"{rx:.1}\" ry=\"{ry:.1}\" fill=\"{fill}\" {more}/>")
}

const LINE: &str = "#5a343c";
/// The head is drawn large, and made smaller around this point.
const SMALL: f32 = 0.67;
fn hx(x: f32) -> f32 { 604.0 + (x - 604.0) * SMALL }
fn hy(y: f32) -> f32 { 426.0 + (y - 420.0) * SMALL }

struct Skin { lit: Rgb, base: Rgb, shade: Rgb, deep: Rgb, blush: Rgb }

/// The face, seen from a little to the side and looking right.
fn head(f: &Face, k: &Skin) -> String {
    let Skin { lit, base, shade, deep, blush } = k;
    let jaw = (0.5 - f.chin) * 13.0;
    let chin = 428.0 + (f.chin - 0.5) * 12.0;
    let broad = (0.5 - f.chin) * 15.0;
    let d = format!("M524 220C522 150 566 112 624 112C686 112 720 156 720 218C720 240 716 254 713 266C711 280 715 294 714 312C713 332 {} 352 {} 370C{} 390 {} 412 {} {}C650 {} 641 {} {} {}C612 412 584 392 {} 368C546 338 527 268 524 220Z",
        707.0 + jaw, 697.0 + jaw, 686.0 + jaw, 670.0 + broad, 658.0 + broad * 0.5, chin - 4.0, chin + 2.0, chin + 1.0, 633.0 - broad * 0.5, chin - 5.0, 566.0 - jaw);
    let mut o = String::from("<defs><filter id=\"cb3\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"3\"/></filter><filter id=\"cb5\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"5\"/></filter><filter id=\"cb10\" x=\"-50%\" y=\"-50%\" width=\"200%\" height=\"200%\"><feGaussianBlur stdDeviation=\"10\"/></filter>");
    let _ = write!(o, "<clipPath id=\"cf\"><path d=\"{d}\"/></clipPath></defs>");
    o += &shape("M541 276C530 260 511 260 512 282C514 306 528 330 547 334Z", base, &format!("stroke=\"{LINE}\" stroke-width=\"2\""));
    o += &shape("M537 286C528 274 519 276 521 288C524 304 533 318 543 322Z", shade, "");
    o += &brush(&[[534.0, 282.0, 0.0], [525.0, 281.0, 1.5], [527.0, 297.0, 1.5], [536.0, 308.0, 0.0]], deep, "");
    o += &shape(&d, base, "");
    o += "<g clip-path=\"url(#cf)\">";
    o += &shape("M590 250L712 250L716 330C704 366 680 400 654 420C628 406 602 384 588 350Z", lit, "opacity=\".8\" filter=\"url(#cb10)\"");
    o += &oval(596.0, 342.0, 26.0, 10.0, blush, "opacity=\".3\" filter=\"url(#cb5)\"");
    o += &oval(694.0, 341.0, 15.0, 9.0, blush, "opacity=\".3\" filter=\"url(#cb5)\"");
    // The shade of the hair, with a crisp edge, and of the side of the head.
    o += &shape("M500 90H740V286L728 308L716 268L706 256L692 282L684 266L668 258L660 296L646 264L628 250L612 280L604 258L584 262L570 312L556 292L552 340C560 366 580 388 604 408L560 430L490 400Z", shade, "opacity=\".72\"");
    o += &shape("M500 90H740V262L716 250L690 246L664 244L630 238L600 246L574 262L556 300L548 330L500 330Z", deep, "opacity=\".32\"");
    o += &shape(format!("M560 366C586 394 612 412 636 {}L620 {}L540 390Z", chin - 3.0, chin + 8.0), shade, "opacity=\".55\" filter=\"url(#cb3)\"");
    // Where the light ends skin glows warm, and some light comes back from below into the shade.
    o += &brush(&[[553.0, 338.0, 0.0], [562.0, 364.0, 3.2], [590.0, 392.0, 3.8], [634.0, chin - 4.0, 0.0]], blush, "opacity=\".42\" filter=\"url(#cb3)\"");
    o += &brush(&[[584.0, 262.0, 0.0], [606.0, 258.0, 2.4], [630.0, 251.0, 2.8], [650.0, 264.0, 2.4], [672.0, 259.0, 2.4], [706.0, 257.0, 0.0]], blush, "opacity=\".5\"");
    o += &brush(&[[572.0, 382.0, 0.0], [598.0, 405.0, 3.4], [626.0, chin - 2.0, 0.0]], "#c8b4e0", "opacity=\".5\"");
    o += &oval(612.0, 334.0, 17.0, 5.0, "#fffaf2", "opacity=\".5\" filter=\"url(#cb3)\"");
    o += &shape("M662 292C668 308 674 326 680 340L672 344C664 330 656 312 652 296Z", shade, "opacity=\".32\" filter=\"url(#cb3)\"");
    o += &shape(format!("M664 {}C684 396 700 372 710 340L724 350L690 {chin}Z", chin - 10.0), lit, "opacity=\".6\"");
    o += "</g>";
    o + &brush(&[[719.0, 222.0, 0.8], [713.0, 264.0, 1.8], [715.0, 306.0, 2.0], [707.0 + jaw, 350.0, 2.0], [690.0 + jaw, 382.0, 2.0], [658.0 + broad * 0.5, chin - 4.0, 2.6], [645.0, chin, 2.6], [633.0 - broad * 0.5, chin - 5.0, 2.4], [602.0 - broad * 0.3, 404.0, 2.0], [568.0 - jaw, 370.0, 1.8], [550.0, 336.0, 0.6]], LINE, "")
}

/// `out` is 1 for the near eye, whose outer corner lies left, and -1 for the far one.
fn eye(e: &Eyes, k: &Skin, id: char, cx: f32, cy: f32, w: f32, out: f32) -> String {
    let near = out > 0.0;
    let h = w * if near { 1.0 } else { 1.5 } * mix(0.3, 0.62, e.open) * 0.5;
    let tilt = 0.12 + (e.tilt - 0.5) * 0.7;
    let x = |u: f32| cx + u * w / 2.0 * out;
    let y = |v: f32, u: f32| cy + v * h + u * tilt * h * 1.6;
    let m = |u: f32, v: f32| format!("{:.1} {:.1}", x(u), y(v, u));
    let lash = "#24121c";
    let white = format!("M{}C{} {} {}C{} {} {}C{} {} {}C{} {} {}Z", m(1.0, 0.42), m(0.82, -0.4), m(0.45, -1.0), m(-0.02, -1.0), m(-0.5, -1.0), m(-0.86, -0.72), m(-1.0, -0.12), m(-0.88, 0.52), m(-0.5, 0.96), m(0.02, 0.96), m(0.5, 0.96), m(0.82, 0.78), m(1.0, 0.42));
    let (ix, rx) = if near { (cx + w * 0.06, w * 0.275) } else { (cx + w * 0.02, w * 0.36) };
    let (ry, iy) = (h.max(w * 0.2) * 1.22, cy - h * 0.16);
    let iris = [0.2, 0.46, 0.7, 0.92].map(|t| tone(e.color, t, false));
    let mut s = format!("<defs><clipPath id=\"ce{id}\"><path d=\"{white}\"/></clipPath><linearGradient id=\"ci{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{:.1}\" x2=\"0\" y2=\"{:.1}\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\".34\" stop-color=\"{}\"/><stop offset=\".62\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs>", iy - ry, iy + ry, iris[0], iris[1], iris[2], iris[3]);
    s += &shape(&white, "#fffaf6", "");
    let _ = write!(s, "<g clip-path=\"url(#ce{id})\">");
    s += &oval(ix, iy, rx, ry, format!("url(#ci{id})"), &format!("stroke=\"{}\" stroke-width=\"1.7\"", iris[0]));
    for i in 0..26 {
        let (sin, cos) = (i as f32 / 26.0 * std::f32::consts::TAU).sin_cos();
        let q = 0.5 + 0.12 * (i % 3) as f32;
        let at = |r: f32, w: f32| [ix + cos * rx * r, iy + sin * ry * r, w];
        s += &brush(&[at(q, 0.0), at(0.8, 0.8), at(0.95, 0.0)], if sin <= 0.0 { iris[0] } else if i % 2 == 1 { iris[3] } else { iris[1] }, "opacity=\".6\"");
    }
    s += &oval(ix, iy, rx * 0.36, ry * 0.42, tone(e.color, 0.08, false), "");
    s += &oval(ix, iy + ry * 0.62, rx * 0.52, ry * 0.16, tone(e.color, 0.97, false), "opacity=\".8\"");
    // The lid throws a shade over white and iris.
    s += &shape(format!("M{}L{}L{}C{} {} {}C{} {} {}Z", m(-1.2, -1.4), m(1.2, -1.4), m(1.1, 0.1), m(0.7, -0.5), m(0.3, -0.66), m(-0.05, -0.64), m(-0.5, -0.62), m(-0.8, -0.3), m(-1.1, 0.1)), "#5a3458", "opacity=\".5\"");
    s += &oval(ix - rx * 0.42, iy - ry * 0.3, rx * 0.24, ry * 0.17, "#fff", "");
    s += &oval(ix + rx * 0.42, iy + ry * 0.36, rx * 0.1, rx * 0.1, "#fff", "");
    s += "</g>";
    // The upper lid is one strong, tapering stroke that ends in a wing of lashes.
    let l = mix(0.55, 1.45, e.lashes);
    s += &brush(&[[x(1.04), y(0.5, 1.0), 0.0], [x(0.84), y(-0.28, 0.84), w * 0.035], [x(0.42), y(-0.9, 0.42), w * 0.06], [x(-0.05), y(-1.06, -0.05), w * 0.078], [x(-0.55), y(-0.95, -0.55), w * 0.09], [x(-0.92), y(-0.5, -0.92), w * 0.085], [x(-1.0 - 0.26 * l), y(-0.32, -1.2), 0.0]], lash, "");
    for [u, v, p, q, b] in [[-0.98, -0.3, -1.34, 0.12, 0.05], [-0.88, -0.6, -1.36, -0.86, 0.055], [-0.66, -0.9, -1.02, -1.42, 0.045], [-0.36, -1.04, -0.54, -1.52, 0.034]] {
        let (p, q) = (u + (p - u) * l, v + (q - v) * l);
        s += &brush(&[[x(u), y(v, u), w * b], [x((u + p) / 2.0 - 0.03), y((v + q) / 2.0 + 0.08, u), w * b * 0.6], [x(p), y(q, u), 0.0]], lash, "");
    }
    s += &brush(&[[x(-1.0), y(-0.05, -1.0), 0.0], [x(-0.8), y(0.56, -0.8), 1.7], [x(-0.36), y(0.98, -0.36), 1.3], [x(0.12), y(1.02, 0.12), 0.0]], LINE, "");
    s += &brush(&[[x(-0.74), y(0.7, -0.74), 1.4], [x(-0.88), y(1.08, -0.8), 0.0]], LINE, "");
    // The crease of the lid, and a touch of red at the corner.
    s += &brush(&[[x(-1.02), y(-1.02, -1.0), 0.0], [x(-0.5), y(-1.5, -0.5), 1.5], [x(0.1), y(-1.56, 0.1), 1.5], [x(0.74), y(-1.06, 0.74), 0.0]], k.deep, "");
    s + &brush(&[[x(-1.2), y(0.02, -1.0), 0.0], [x(-1.0), y(0.3, -1.0), 2.4], [x(-0.7), y(0.95, -0.7), 0.0]], k.blush, "opacity=\".5\"")
}

fn features(f: &Face, k: &Skin, brow: Rgb) -> String {
    let n = mix(0.5, 1.5, f.nose);
    let nose = |x: f32, y: f32, w: f32| [679.0 + (x - 679.0) * n, 350.0 + (y - 350.0) * n, w];
    let [a, b, c] = [nose(671.0, 348.0, 0.0), nose(684.0, 350.0, 0.0), nose(675.0, 358.0, 0.0)];
    let mut t = shape(format!("M{} {}L{} {}L{} {}Z", a[0], a[1], b[0], b[1], c[0], c[1]), k.shade, "");
    t += &brush(&[nose(681.0, 342.0, 0.0), nose(685.0, 350.0, 1.6), nose(679.0, 355.0, 0.0)], k.deep, "");
    t += &brush(&[[676.0, 316.0, 0.0], [679.0, 332.0, 1.5], [681.0, 342.0, 0.0]], k.lit, "");
    let wide = mix(0.65, 1.35, f.mouth);
    let mouth = |x: f32, y: f32, w: f32| [658.0 + (x - 658.0) * wide, y, w];
    t += &brush(&[mouth(643.0, 384.0, 0.0), mouth(650.0, 385.2, 1.9), mouth(658.0, 384.2, 1.4), mouth(666.0, 385.0, 1.8), mouth(672.0, 383.4, 0.0)], LINE, "");
    t += &brush(&[mouth(651.0, 394.0, 0.0), mouth(658.0, 395.4, 2.0), mouth(664.0, 394.0, 0.0)], k.shade, "");
    t += &brush(&[mouth(653.0, 389.6, 0.0), mouth(658.0, 390.4, 1.8), mouth(663.0, 389.4, 0.0)], k.blush, "opacity=\".6\"");
    t += &shape(format!("M{} 385.4C{} 383 {} 386 {} 384.4L{} 391C{} 393.4 {} 393 {} 390.4Z", mouth(647.0, 0.0, 0.0)[0], mouth(652.0, 0.0, 0.0)[0], mouth(662.0, 0.0, 0.0)[0], mouth(669.0, 0.0, 0.0)[0], mouth(664.0, 0.0, 0.0)[0], mouth(660.0, 0.0, 0.0)[0], mouth(655.0, 0.0, 0.0)[0], mouth(651.0, 0.0, 0.0)[0]), k.blush, "opacity=\".34\"");
    t += &brush(&[mouth(656.0, 388.6, 0.0), mouth(659.0, 389.0, 1.3), mouth(662.0, 388.4, 0.0)], "#fff6f0", "opacity=\".85\"");
    t += &oval(nose(681.0, 345.0, 0.0)[0], nose(681.0, 345.0, 0.0)[1], 1.5, 1.9, "#fffaf4", "opacity=\".9\"");
    for [x, y] in [[586.0, 340.0], [593.0, 342.0], [600.0, 343.0], [607.0, 342.0], [688.0, 342.0], [694.0, 341.0], [700.0, 339.0]] {
        t += &brush(&[[x + 2.0, y - 4.0, 0.0], [x, y, 1.0], [x - 2.0, y + 4.0, 0.0]], k.blush, "opacity=\".6\"");
    }
    t += &brush(&[[562.0, 278.0, 0.6], [588.0, 267.0, 4.0], [618.0, 270.0, 4.4], [643.0, 283.0, 0.5]], brow, "");
    t + &brush(&[[674.0, 283.0, 0.6], [692.0, 272.0, 4.2], [713.0, 272.0, 0.4]], brow, "")
}

fn neck(k: &Skin) -> String {
    let d = "M574 340L572 440C570 466 540 484 500 496L700 498C664 486 636 466 634 440L636 398Z";
    format!("<g transform=\"translate(120.8 0) scale(.8 1)\">{}{}</g>", shape(d, k.base, &format!("stroke=\"{LINE}\" stroke-width=\"2.4\"")), shape("M574 340L573 414C592 442 620 452 635 446L637 392L600 340Z", k.deep, "opacity=\".6\""))
}

/// Locks of hair, in the units of the large head.
struct Locks { list: Vec<Value>, luck: Chance }
impl Locks {
    fn new(seed: u32) -> Self { Self { list: vec![], luck: Chance(seed) } }
    fn put(&mut self, points: &[[f32; 2]], width: f32, bright: f32, shine: f32, sway: f32, more: (u32, f32, f32)) {
        let points: Vec<_> = points.iter().map(|p| [hx(p[0]).round(), hy(p[1]).round()]).collect();
        let (loose, wave, root) = more;
        self.list.push(json!({ "points": points, "width": width * SMALL, "fine": 0, "loose": loose, "wave": wave, "wedge": 1, "tone": bright, "shine": shine, "root": root, "sway": sway }));
    }
    fn part(self, bone: &str, depth: f32) -> Value {
        json!({ "hair": self.list, "color": "hair", "bone": bone, "depth": depth })
    }
}

/// The long hair behind, for the far and the near side.
fn tails(h: &Hair, far: bool) -> Option<Locks> {
    let mut l = Locks::new(if far { 41 } else { 43 });
    let long = mix(0.35, 1.65, h.length);
    let dim = if far { 0.72 } else { 1.0 };
    let locks = [[-26.0, 92.0, 0.5, 0.0, 1.1], [44.0, 84.0, 0.56, -90.0, 0.8], [14.0, 96.0, 0.92, 40.0, 1.0], [-52.0, 64.0, 1.04, -40.0, 1.18], [62.0, 60.0, 0.98, -170.0, 0.72]];
    match h.style {
        HairStyle::Short => return None,
        HairStyle::Ponytail if far => return None,
        HairStyle::Long => {
            let (x, y) = if far { (566.0, 436.0) } else { (516.0, 446.0) };
            let way = |dx: f32, l: f32, b: f32| [[x + dx * 0.1, y], [x - 52.0 + dx * 0.5, y + 70.0 * long], [x - 96.0 + dx * 1.1, y + 230.0 * long], [x - 104.0 + dx * 1.3, y + 420.0 * long], [x - 190.0 * b + dx, y + (640.0 + l * 0.6) * long], [x - 330.0 * b + dx * 0.6, y + (830.0 + l) * long], [x - 470.0 * b + dx * 0.4, y + (880.0 + l * 1.3) * long]];
            for [dx, w, t, d, b] in locks {
                l.put(&way(dx, d, b), w, t * dim, 0.28, 1.9, (if t > 0.9 { 2 } else { 0 }, 3.0, 0.35));
            }
            for _ in 0..5 {
                let (dx, d, b, w) = (l.luck.next(-70.0, 70.0), l.luck.next(-150.0, 60.0), l.luck.next(0.75, 1.22), l.luck.next(14.0, 34.0));
                let (t, wave) = (l.luck.next(0.72, 1.1), l.luck.next(3.0, 9.0));
                l.put(&way(dx, d, b), w, t * dim, 0.22, 2.1, (1, wave, 0.35));
            }
        }
        HairStyle::Ponytail => {
            let way = |dx: f32, l: f32, b: f32| [[512.0 + dx * 0.12, 150.0 + dx * 0.1], [440.0 + dx * 0.3, 118.0 + dx * 0.5], [372.0 * b.sqrt() + dx * 0.4, 190.0 + dx * 0.4], [346.0 + dx * 0.8, 180.0 + 250.0 * long], [330.0 + dx * 1.1, 180.0 + (460.0 + l * 0.5) * long], [270.0 * b.recip() + dx * 0.6, 180.0 + (650.0 + l) * long], [190.0 * b.recip() + dx * 0.4, 180.0 + (730.0 + l) * long]];
            for [dx, w, t, d, b] in locks {
                l.put(&way(dx, d, b), w, t, 0.28, 1.8, (if t > 0.9 { 2 } else { 0 }, 3.0, 0.3));
            }
            for _ in 0..5 {
                let (dx, d, w, t) = (l.luck.next(-60.0, 70.0), l.luck.next(-120.0, 60.0), l.luck.next(14.0, 30.0), l.luck.next(0.75, 1.1));
                l.put(&way(dx, d, 1.0), w, t, 0.24, 2.0, (1, 5.0, 0.3));
            }
        }
    }
    Some(l)
}

/// Behind the neck, beside the far cheek, the back of the head, the dark layer of the fringe, and the fringe.
fn on_head(h: &Hair) -> [Locks; 5] {
    let mut all = [51, 52, 53, 54, 55].map(Locks::new);
    let [back, side, cap, under, front] = &mut all;
    let plain = (0, 0.0, 0.5);
    for i in 0..7 {
        let u = i as f32 / 6.0;
        back.put(&[[600.0 + u * 50.0, 100.0], [512.0 + u * 210.0, 190.0], [492.0 + u * 240.0, 320.0], [508.0 + u * 206.0, 410.0], [498.0 + u * 226.0, 478.0 + (i % 2) as f32 * 26.0]], 78.0, 0.4 + 0.08 * (i % 3) as f32, 0.2, 0.35, plain);
    }
    cap.put(&[[528.0, 150.0], [566.0, 98.0], [632.0, 80.0], [694.0, 94.0], [732.0, 146.0]], 56.0, 0.8, 0.3, 0.35, plain);
    for [bx, ex, ey, w, t] in [[474.0, 428.0, 452.0, 74.0, 0.62], [486.0, 470.0, 492.0, 70.0, 0.7], [504.0, 520.0, 500.0, 66.0, 0.66], [468.0, 436.0, 404.0, 70.0, 0.98], [482.0, 452.0, 470.0, 76.0, 1.02], [504.0, 500.0, 478.0, 70.0, 0.94], [528.0, 540.0, 462.0, 58.0, 1.03]] {
        cap.put(&[[628.0, 86.0], [(628.0 + bx) / 2.0 - 14.0, 96.0], [bx + 18.0, 158.0], [bx, 250.0], [bx + 10.0, 340.0], [bx + 22.0 + (ex - bx) * 0.2, 404.0], [ex, ey]], w, t, 0.36, 0.35, plain);
    }
    for i in 0..4 {
        let u = (i as f32 + 0.5) / 4.0;
        let (a, b, c, w, t) = (cap.luck.next(-8.0, 8.0), cap.luck.next(-18.0, 18.0), cap.luck.next(430.0, 520.0), cap.luck.next(10.0, 22.0), cap.luck.next(0.7, 1.1));
        cap.put(&[[628.0, 86.0], [(1102.0 + u * 50.0) / 2.0 - 14.0, 96.0], [492.0 + u * 52.0, 158.0], [474.0 + u * 54.0, 250.0], [484.0 + u * 52.0, 340.0], [496.0 + u * 46.0 + a, 410.0], [430.0 + u * 110.0 + b, c]], w, t, 0.36, 0.35, plain);
    }
    for [bx, ex, ey, w, t] in [[742.0, 756.0, 470.0, 56.0, 0.6], [752.0, 790.0, 438.0, 54.0, 0.98], [738.0, 752.0, 404.0, 46.0, 1.03], [742.0, 772.0, 452.0, 14.0, 0.85]] {
        side.put(&[[640.0, 86.0], [706.0, 98.0], [bx - 4.0, 164.0], [bx + 4.0, 256.0], [bx - 6.0, 338.0], [bx - 8.0, 392.0], [ex, ey]], w, t, 0.36, 0.35, plain);
    }
    // The fringe never reaches so low that it hides both eyes.
    let low = |y: f32| 86.0 + (y - 86.0) * mix(0.72, 1.28, h.fringe).min(1.14);
    for [x, y] in [[540.0, 330.0], [566.0, 296.0], [600.0, 276.0], [640.0, 288.0], [674.0, 276.0], [706.0, 300.0]] {
        under.put(&[[634.0, 86.0], [(634.0 + x) / 2.0, 108.0], [x + (x - 634.0) * 0.12, low(176.0)], [x, low(y)]], 60.0, 0.46, 0.4, 0.14, plain);
    }
    type Lock<'a> = (&'a [[f32; 2]], f32, f32);
    let fringe: [Lock; 8] = [
        (&[[634.0, 86.0], [590.0, 92.0], [546.0, 140.0], [524.0, 214.0], [520.0, 290.0], [500.0, 366.0]], 72.0, 0.96),
        (&[[634.0, 86.0], [604.0, 100.0], [572.0, 154.0], [560.0, 220.0], [572.0, 282.0], [566.0, 330.0]], 64.0, 1.05),
        (&[[636.0, 86.0], [626.0, 112.0], [612.0, 166.0], [618.0, 226.0], [640.0, 282.0], [662.0, 326.0]], 70.0, 1.04),
        (&[[636.0, 86.0], [618.0, 108.0], [594.0, 160.0], [588.0, 220.0], [596.0, 270.0]], 34.0, 0.86),
        (&[[638.0, 86.0], [662.0, 102.0], [684.0, 152.0], [694.0, 210.0], [690.0, 262.0]], 46.0, 0.94),
        (&[[638.0, 86.0], [686.0, 94.0], [718.0, 146.0], [730.0, 214.0], [724.0, 284.0], [738.0, 340.0]], 58.0, 1.03),
        (&[[636.0, 86.0], [644.0, 112.0], [656.0, 164.0], [668.0, 216.0], [684.0, 256.0]], 20.0, 1.06),
        (&[[634.0, 86.0], [584.0, 106.0], [552.0, 168.0], [546.0, 236.0], [552.0, 290.0]], 16.0, 1.06),
    ];
    for (q, w, t) in fringe {
        let q: Vec<_> = q.iter().map(|p| [p[0], low(p[1])]).collect();
        front.put(&q, w, t, 0.5, 0.14, plain);
    }
    // In front of the ear, and the hairs that stand up.
    front.put(&[[616.0, 90.0], [556.0, 108.0], [518.0, 186.0], [512.0, 290.0], [526.0, 372.0], [548.0, 430.0], [540.0, 484.0]], 46.0, 0.8, 0.4, 0.14, plain);
    front.put(&[[612.0, 90.0], [546.0, 112.0], [508.0, 190.0], [502.0, 290.0], [514.0, 378.0], [528.0, 424.0], [510.0, 470.0]], 40.0, 1.03, 0.4, 0.14, plain);
    front.put(&[[626.0, 90.0], [602.0, 58.0], [618.0, 24.0], [668.0, 18.0], [704.0, 44.0]], 15.0, 1.0, 0.3, 0.14, plain);
    front.put(&[[620.0, 90.0], [598.0, 66.0], [566.0, 58.0], [534.0, 80.0]], 10.0, 1.0, 0.3, 0.14, plain);
    all
}

impl Character {
    /// Numbers are kept within what can be drawn.
    pub fn tidy(mut self) -> Result<Self, String> {
        for (name, v) in [("face.width", &mut self.face.width), ("face.chin", &mut self.face.chin), ("face.nose", &mut self.face.nose), ("face.mouth", &mut self.face.mouth),
            ("eyes.size", &mut self.eyes.size), ("eyes.tilt", &mut self.eyes.tilt), ("eyes.open", &mut self.eyes.open), ("eyes.lashes", &mut self.eyes.lashes),
            ("hair.length", &mut self.hair.length), ("hair.fringe", &mut self.hair.fringe), ("outfit.torn", &mut self.outfit.torn)] {
            if !(0.0..=1.0).contains(v) {
                return Err(format!("{name} goes from 0 to 1"));
            }
        }
        if !(0.3..=10.0).contains(&self.height) {
            return Err("height goes from 0.3 to 10 metres".into());
        }
        Ok(self)
    }

    /// The clothes that are worn, in the chosen colours. Each part is a line of the wardrobe.
    fn clothes(&self, worn: &[String]) -> Result<String, String> {
        static TEXT: OnceLock<Result<String, String>> = OnceLock::new();
        let text = TEXT.get_or_init(|| {
            let mut text = String::new();
            flate2::read::GzDecoder::new(WARDROBE).read_to_string(&mut text).map_err(|e| e.to_string())?;
            Ok(text)
        }).as_ref().map_err(Clone::clone)?;
        let mut out = String::with_capacity(text.len() / 2);
        for line in text.lines() {
            let id = line.strip_prefix("<g id=\"").and_then(|l| l.split('"').next());
            if id.is_some_and(|id| !worn.iter().any(|w| w == id)) || line == "</svg>" {
                continue;
            }
            let mut rest = line;
            while let Some(at) = rest.find('@') {
                out += &rest[..at];
                let role = rest.as_bytes()[at + 1];
                let t = rest[at + 2..at + 5].parse::<f32>().map_err(|e| e.to_string())? / 1000.0;
                let o = &self.outfit;
                let c = match role {
                    b'm' => o.main,
                    b's' => o.second,
                    b'a' => o.accent,
                    b'l' => o.lining,
                    b't' => self.armour.accent,
                    b'e' => self.armour.metal,
                    b'k' => self.skin,
                    _ => if let Scarf::Color(c) = o.scarf { c } else { Rgb::hex(0xe0433f) },
                };
                let _ = write!(out, "{}", tone(c, t, role == b'k'));
                rest = &rest[at + 5..];
            }
            out += rest;
            out.push('\n');
        }
        Ok(out)
    }

    pub fn model(&self) -> Result<Model, String> {
        let k = Skin { lit: tone(self.skin, 0.84, true), base: self.skin, shade: tone(self.skin, 0.57, true), deep: tone(self.skin, 0.42, true), blush: Rgb::hex(0xe8706c) };
        let cloth = |name: &str| if self.outfit.torn >= 0.5 { name.to_string() } else { format!("{name} whole") };
        let (light, full) = (self.armour.amount != Amount::None, self.armour.amount == Amount::Full);
        let limb = |part: &str, a: &str, b: &str| json!({ "picture": part, "bone": a, "next": b, "soft": if a.ends_with("shin") { 30 } else { 26 } });
        let hung = |name: &str, bone: &str, next: &str, soft: f32, follow: f32, sway: [f32; 3]| json!({ "picture": cloth(name), "bone": bone, "next": next, "soft": soft, "follow": follow, "sway": { "from": sway[0], "to": sway[1], "much": sway[2] } });
        let on = |name: &str, bone: &str| json!({ "picture": name, "bone": bone });
        let mut parts: Vec<Value> = vec![];
        let [back, side, cap, under, front] = on_head(&self.hair);
        if self.outfit.cape {
            parts.push(json!({ "picture": cloth("cape"), "bone": "chest", "next": "hips", "soft": 120, "sway": { "from": 520, "to": 1200, "much": 1.7 } }));
        }
        parts.push(back.part("head", -12.0));
        parts.extend(tails(&self.hair, true).map(|l| l.part("neck", 0.0)));
        if full {
            parts.extend([on("far vambrace", "far forearm"), limb("far great pauldron", "far arm", "far forearm")]);
        } else {
            parts.extend([on("far forearm", "far forearm"), limb("far arm", "far arm", "far forearm")]);
        }
        parts.push(hung("skirt back", "hips", "far thigh", 420.0, 0.35, [760.0, 1400.0, 1.1]));
        for side in ["far", "near"] {
            let [thigh, shin, foot] = ["thigh", "shin", "foot"].map(|n| format!("{side} {n}"));
            parts.extend([limb(&thigh, &thigh, &shin), limb(&shin, &shin, &foot)]);
            if light {
                parts.push(limb(&format!("{side} greave"), &shin, &foot));
            }
            if side == "far" {
                parts.push(hung("sash", "hips", "far thigh", 420.0, 0.6, [770.0, 1110.0, 0.9]));
            }
        }
        parts.push(hung("skirt far", "hips", "far thigh", 420.0, 0.55, [760.0, 1080.0, 0.7]));
        parts.extend([on("neck", "neck"), json!({ "picture": "torso", "bone": "chest", "next": "hips", "soft": 90 })]);
        parts.push(hung("skirt near", "hips", "near thigh", 420.0, 0.55, [760.0, 1160.0, 0.8]));
        if full {
            for (name, thigh) in [("far faulds", "far thigh"), ("near faulds", "near thigh")] {
                parts.push(json!({ "picture": name, "bone": "hips", "next": thigh, "soft": 300, "follow": 0.5 }));
            }
            parts.push(json!({ "picture": "breastplate", "bone": "chest", "next": "hips", "soft": 90 }));
        } else if light {
            parts.push(json!({ "picture": "tasset", "bone": "hips", "next": "near thigh", "soft": 260, "follow": 0.45 }));
        }
        parts.extend([on("belt", "hips"), on("collar", "neck"), on("head", "head")]);
        let lid = hy(318.0).round();
        parts.extend([json!({ "picture": "eye near", "bone": "head", "depth": 6, "lid": lid }), json!({ "picture": "eye far", "bone": "head", "depth": 6, "lid": lid }), json!({ "picture": "features", "bone": "head", "depth": 7 })]);
        parts.extend([side.part("head", 3.0)]);
        // A high tail starts behind the locks that lie over the head, a low one lies on the back.
        let tail = tails(&self.hair, false).map(|l| l.part(if self.hair.style == HairStyle::Ponytail { "head" } else { "neck" }, 0.0));
        let (high, low) = if self.hair.style == HairStyle::Ponytail { (tail, None) } else { (None, tail) };
        parts.extend(high);
        parts.extend([cap.part("head", 2.0), under.part("head", 9.0), front.part("head", 10.0)]);
        if self.hair.pin {
            parts.push(json!({ "picture": "pin", "bone": "head", "depth": 12 }));
        }
        if self.outfit.scarf != Scarf::On(false) {
            parts.push(on("scarf", "neck"));
        }
        parts.extend(low);
        if light {
            parts.extend([on("near vambrace", "near forearm"), limb(if full { "near great pauldron" } else { "near pauldron" }, "near arm", "near forearm")]);
        } else {
            parts.extend([on("near forearm", "near forearm"), limb("near arm", "near arm", "near forearm")]);
        }

        let worn: Vec<String> = parts.iter().filter_map(|p| p["picture"].as_str().map(String::from)).collect();
        let mut art = self.clothes(&worn)?;
        let wide = mix(0.9, 1.1, self.face.width);
        let small = |id: &str, inner: String| format!("<g id=\"{id}\"><g transform=\"translate({} {}) scale({} {SMALL})\">{inner}</g></g>\n", hx(0.0) + 640.0 * SMALL * (1.0 - wide), hy(0.0), SMALL * wide);
        let size = mix(0.78, 1.22, self.eyes.size);
        let _ = writeln!(art, "<g id=\"neck\">{}</g>", neck(&k));
        art += &small("head", head(&self.face, &k));
        art += &small("eye near", eye(&self.eyes, &k, 'n', 603.0, 310.0, 72.0 * size, 1.0));
        art += &small("eye far", eye(&self.eyes, &k, 'f', 691.0, 309.0, 45.0 * size, -1.0));
        let h = self.hair.color;
        art += &small("features", features(&self.face, &k, tone(h, 0.44, false)));
        art += "</svg>";

        let hair = [tone(h, 0.5, false), h, tone(h, 0.9, false), self.hair.tips.unwrap_or(tone(h, 0.64, true)), self.hair.lines.unwrap_or(tone(h, 0.3, false)), tone(h, 0.985, false)];
        let mut file: Value = serde_json::from_str(FIGURE).map_err(|e| e.to_string())?;
        file["about"] = json!(if self.about.is_empty() { "a character made from settings" } else { &self.about });
        file["height"] = json!(self.height);
        file["top"] = json!(190);
        file["feet"] = json!([600, 1788]);
        file["sharpness"] = json!(1.7);
        file["art"] = json!("made.svg");
        file["colors"] = json!({ "hair": hair });
        file["parts"] = json!(parts);
        let mut model = crate::drawing::made(file, art.as_bytes())?;
        if let Some(d) = model.drawing.as_mut().and_then(std::sync::Arc::get_mut) {
            d.character = Some(Box::new(self.clone()));
        }
        Ok(model)
    }
}

pub fn read(file: &Path) -> Result<Character, String> {
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let text = std::fs::read_to_string(file).map_err(|e| format!("the character '{name}': {e}"))?;
    serde_json::from_str::<Character>(&text).map_err(|e| e.to_string()).and_then(Character::tidy).map_err(|e| format!("the character '{name}': {e}"))
}

/// Changes to some of the settings, put over the ones there are.
pub fn change(old: &Character, changes: &Value) -> Result<Character, String> {
    fn over(old: &mut Value, new: &Value) {
        match (old, new) {
            (Value::Object(o), Value::Object(n)) => for (k, v) in n { over(o.entry(k.clone()).or_insert(Value::Null), v) },
            (o, n) => *o = n.clone(),
        }
    }
    let mut v = serde_json::to_value(old).map_err(|e| e.to_string())?;
    if !changes.is_null() {
        if !changes.is_object() {
            return Err("the settings of a character are an object, such as {\"hair\": {\"color\": \"#aa3030\"}}".into());
        }
        over(&mut v, changes);
    }
    serde_json::from_value::<Character>(v).map_err(|e| e.to_string())?.tidy()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_character_can_be_drawn() {
        let kinds = [json!({}), json!({ "hair": { "style": "ponytail" }, "armour": { "amount": "full" }, "face": { "chin": 0, "width": 1 }, "eyes": { "open": 1, "size": 1, "tilt": 0 } }),
            json!({ "hair": { "style": "short", "fringe": 1, "pin": false }, "armour": { "amount": "none" }, "outfit": { "torn": 0, "cape": false, "scarf": "#2050a0" }, "eyes": { "open": 0, "size": 0, "tilt": 1 } })];
        std::thread::scope(|t| {
            for k in kinds {
                t.spawn(move || {
                    let m = change(&Character::default(), &k).unwrap().model().unwrap();
                    assert!(m.rig.is_some_and(|r| r.clips.iter().any(|c| c.name == "Run")));
                    assert!(m.drawing.is_some_and(|d| d.figure && d.indices.len() > 1000));
                });
            }
        });
    }

    #[test]
    fn settings_are_checked_and_kept() {
        let c = change(&Character::default(), &json!({ "hair": { "color": "#aa3030" } })).unwrap();
        let c = change(&c, &json!({ "hair": { "length": 1 } })).unwrap();
        assert_eq!((c.hair.color, c.hair.length), (Rgb::hex(0xaa3030), 1.0));
        assert!(change(&c, &json!({ "eyes": { "size": 3 } })).is_err());
        assert!(change(&c, &json!({ "nose": 1 })).is_err());
        assert!(change(&c, &json!({ "armour": { "amount": "lots" } })).is_err());
    }

    #[test]
    fn a_tone_of_0_7_is_the_colour_itself() {
        let c = Rgb::hex(0x4a72c8);
        let near = tone(c, 0.7, false);
        assert!(c.0.iter().zip(near.0).all(|(a, b)| a.abs_diff(b) <= 2), "{near}");
        assert_eq!(tone(c, 0.0, false), Rgb::hex(0));
    }
}
