//! The 2D look of a character: a drawn figure in layers, without any art files.
//!
//! The face and the hair are drawn here. Clothes and armour come from the wardrobe beside this file, which
//! `tools/drawn-art/costume.mjs` makes. Its colours are written as a role and a tone, and get the chosen colours here.

use super::{Amount, Character, Crown, Eyes, Face, Hair, HairStyle};
use crate::assets::Model;
use crate::drawing::Chance;
use crate::scene::Rgb;
use serde_json::{Value, json};
use std::fmt::Write;
use std::io::Read;
use std::sync::OnceLock;

const WARDROBE: &[u8] = include_bytes!("wardrobe.svgz");
/// Bones and animations.
const FIGURE: &str = include_str!("figure.json");

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A lighter or darker tone of a colour: 0.7 is the colour itself, 0 black and 1 white. Shade turns towards violet, or red in skin.
fn tone(c: Rgb, t: f32, skin: bool) -> Rgb {
    let v = c.linear();
    let l = (0.412_221_46 * v.x + 0.536_332_55 * v.y + 0.051_446 * v.z).cbrt();
    let m = (0.211_903_5 * v.x + 0.680_699_5 * v.y + 0.107_397 * v.z).cbrt();
    let s = (0.088_302_46 * v.x + 0.281_718_85 * v.y + 0.629_978_7 * v.z).cbrt();
    let (mut light, mut a, mut b) = (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_05 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    );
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
    Rgb::from_linear(glam::Vec3::new(
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ))
}

/// A line whose width changes along the way, through points of x, y and width.
fn brush(points: &[[f32; 3]], fill: impl std::fmt::Display, more: &str) -> String {
    let n = points.len();
    let mut s = vec![];
    for i in 0..n - 1 {
        let p = [
            points[i.max(1) - 1],
            points[i],
            points[i + 1],
            points[(i + 2).min(n - 1)],
        ];
        for k in 0..8 {
            let t = k as f32 / 8.0;
            s.push([0, 1, 2].map(|j| {
                let [a, b, c, d] = p.map(|q| q[j]);
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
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
    let d: Vec<String> = one
        .iter()
        .chain(other.iter().rev())
        .map(|p| format!("{:.1} {:.1}", p[0], p[1]))
        .collect();
    format!("<path d=\"M{}Z\" fill=\"{fill}\" {more}/>", d.join("L"))
}
fn shape(d: impl std::fmt::Display, fill: impl std::fmt::Display, more: &str) -> String {
    format!("<path d=\"{d}\" fill=\"{fill}\" {more}/>")
}
fn oval(x: f32, y: f32, rx: f32, ry: f32, fill: impl std::fmt::Display, more: &str) -> String {
    format!(
        "<ellipse cx=\"{x:.1}\" cy=\"{y:.1}\" rx=\"{rx:.1}\" ry=\"{ry:.1}\" fill=\"{fill}\" {more}/>"
    )
}

const LINE: &str = "#7c4a42";
/// The head is drawn large, and made smaller around this point.
const SMALL: f32 = 0.76;
fn hx(x: f32) -> f32 {
    604.0 + (x - 604.0) * SMALL
}
fn hy(y: f32) -> f32 {
    446.0 + (y - 420.0) * SMALL
}

/// Skin in the shade, in amounts of light: it keeps its red and loses blue.
fn warm(c: Rgb, by: [f32; 3]) -> Rgb {
    let mut i = 0;
    Rgb(c.0.map(|v| {
        i += 1;
        ((v as f32 / 255.0).powf(2.2) * by[i - 1])
            .powf(1.0 / 2.2)
            .mul_add(255.0, 0.5) as u8
    }))
}

struct Skin {
    lit: Rgb,
    base: Rgb,
    shade: Rgb,
    deep: Rgb,
}

/// The face, seen from a little to the side and looking right: broad across the eyes, full cheeks, and a short, small chin.
/// Skin is nearly one colour, with a single warm shade that has a hard edge.
fn head(f: &Face, k: &Skin) -> String {
    let Skin {
        lit,
        base,
        shade,
        deep,
    } = k;
    let slim = (f.chin - 0.5) * 12.0;
    let chin = 425.0 + (f.chin - 0.5) * 12.0;
    let d = format!(
        "M518 220C516 150 560 112 624 112C686 112 722 156 722 218C722 250 719 280 718 306C717 326 {} 350 {} 370C{} 388 {} 404 {} {}C{} {} {} {chin} 645 {chin}C634 {chin} 622 {} {} {}C{} 402 {} 382 {} 356C528 330 520 268 518 220Z",
        713.0 - slim * 0.4,
        705.0 - slim,
        698.0 - slim,
        680.0 - slim,
        664.0 - slim * 0.6,
        chin - 8.0,
        659.0 - slim * 0.4,
        chin - 3.0,
        652.0,
        chin - 3.0,
        610.0 + slim * 0.6,
        chin - 9.0,
        584.0 + slim,
        558.0 + slim,
        540.0 + slim * 0.6
    );
    let mut o = format!("<defs><clipPath id=\"cf\"><path d=\"{d}\"/></clipPath></defs>");
    o += &shape(
        "M536 286C526 268 506 268 507 290C509 314 523 338 542 342Z",
        base,
        &format!("stroke=\"{LINE}\" stroke-width=\"1.6\""),
    );
    o += &shape(
        "M533 294C524 282 515 284 517 296C520 312 529 326 539 330Z",
        shade,
        "",
    );
    o += &shape(&d, base, "");
    o += "<g clip-path=\"url(#cf)\">";
    o += &shape(
        format!("M640 290L724 290L720 360L660 {}L632 {}Z", chin, chin - 30.0),
        lit,
        "opacity=\".35\"",
    );
    // Down the side of the head and along the jaw.
    o += &shape(
        format!(
            "M500 200L556 240L552 318L572 346L598 384L628 408L648 {}L648 {}L560 {}L500 380Z",
            chin - 6.0,
            chin + 4.0,
            chin + 20.0
        ),
        shade,
        "",
    );
    // What the hair throws on the brow follows its locks.
    o += &shape(
        "M500 90H740V276L726 292L716 262L704 250L696 268L684 306L664 268L640 246L616 252L602 272L590 250L572 262L560 296L540 300L500 300Z",
        shade,
        "opacity=\".85\"",
    );
    o += &shape(
        format!(
            "M536 366C566 398 600 416 640 {}L640 {}L530 410Z",
            chin - 1.5,
            chin + 8.0
        ),
        deep,
        "opacity=\".3\"",
    );
    o += "</g>";
    o + &brush(
        &[
            [721.0, 232.0, 0.6],
            [718.0, 306.0, 1.7],
            [705.0 - slim, 370.0, 1.7],
            [686.0 - slim * 0.9, 397.0, 1.8],
            [664.0 - slim * 0.6, chin - 8.0, 1.9],
            [654.0, chin - 1.8, 2.0],
            [645.0, chin, 2.2],
            [628.0, chin - 2.5, 2.0],
            [610.0 + slim * 0.6, chin - 9.0, 1.8],
            [574.0 + slim, 394.0, 1.6],
            [540.0, 356.0, 0.5],
        ],
        LINE,
        "",
    )
}

/// The faces that scripts can choose, with the same names as those of solid characters: how the eyes and brows are, and the mouth.
/// Brows: how much lower the inner and the outer end are.
const FACES: [(&str, &str, [f32; 2], Mouth); 9] = [
    ("open", "calm", [0.0, 0.0], Mouth::Calm),
    ("half", "half", [0.0, 0.0], Mouth::Calm),
    ("closed", "shut", [1.0, 0.0], Mouth::Calm),
    ("smile", "calm", [-5.0, -3.0], Mouth::Smile),
    ("happy", "joy", [-9.0, -6.0], Mouth::Laugh),
    ("angry", "angry", [11.0, -7.0], Mouth::Frown),
    ("sad", "sad", [-13.0, 7.0], Mouth::Frown),
    ("surprised", "wide", [-13.0, -12.0], Mouth::Round),
    ("shout", "angry", [13.0, -7.0], Mouth::Shout),
];
#[derive(Clone, Copy, PartialEq)]
enum Mouth {
    Calm,
    Smile,
    Laugh,
    Frown,
    Round,
    Shout,
}

/// The kinds of eyes in FACES. True if they can still blink.
const LOOKS: [(&str, bool); 7] = [
    ("calm", true),
    ("half", true),
    ("shut", false),
    ("joy", false),
    ("angry", true),
    ("sad", true),
    ("wide", true),
];

fn eye(e: &Eyes, k: &Skin, look: &str, far: bool, cx: f32, cy: f32, w: f32) -> String {
    let id = format!("{}{look}", if far { "f" } else { "n" });
    let out = if far { -1.0 } else { 1.0 };
    let (open, tilt) = match look {
        "calm" => (-0.06, 0.14),
        "half" => (-0.55, 0.0),
        "angry" => (-0.16, 0.42),
        "sad" => (-0.18, -0.42),
        "wide" => (0.35, 0.0),
        _ => (0.0, 0.0),
    };
    let bow = match look {
        "shut" => 0.5,
        "joy" => -1.0,
        _ => {
            return open_eye(
                &Eyes {
                    open: e.open + open,
                    tilt: e.tilt + tilt,
                    ..e.clone()
                },
                k,
                &id,
                cx,
                cy,
                w,
                out,
            );
        }
    };
    // Closed: one curved stroke, thicker outside, with the lashes at its end.
    let h = w * if far { 1.5 } else { 1.0 } * 0.26;
    let x = |u: f32| cx + u * w / 2.0 * out;
    let y = |u: f32| cy + h * (0.45 + bow * (1.0 - u * u)) - if bow > 0.0 { 0.0 } else { -h * 0.3 };
    let lash = "#24121c";
    let mut s = brush(
        &[
            [x(1.0), y(1.0), 0.0],
            [x(0.6), y(0.6), w * 0.05],
            [x(0.1), y(0.1), w * 0.075],
            [x(-0.5), y(-0.5), w * 0.09],
            [x(-0.95), y(-0.95), w * 0.07],
            [x(-1.2), y(-1.0) - h * 0.1 * bow.signum(), 0.0],
        ],
        lash,
        "",
    );
    let l = mix(0.55, 1.45, e.lashes);
    for (u, far_out) in [(-0.92, 0.3), (-0.68, 0.2)] {
        s += &brush(
            &[
                [x(u), y(u), w * 0.045],
                [
                    x(u - far_out * l),
                    y(u) + h * 0.32 * bow.signum().max(0.2),
                    0.0,
                ],
            ],
            lash,
            "",
        );
    }
    if bow > 0.0 {
        s += &brush(
            &[
                [x(-0.95), y(-1.0) - h * 1.0, 0.0],
                [x(-0.4), y(-1.0) - h * 1.3, 1.5],
                [x(0.6), y(-1.0) - h * 1.05, 0.0],
            ],
            k.deep,
            "",
        );
    }
    s
}

/// `out` is 1 for the near eye, whose outer corner lies left, and -1 for the far one. Long and narrow, under one heavy, dark lid.
fn open_eye(e: &Eyes, k: &Skin, id: &str, cx: f32, cy: f32, w: f32, out: f32) -> String {
    let near = out > 0.0;
    let h = w * if near { 1.0 } else { 1.5 } * mix(0.22, 0.52, e.open) * 0.5;
    let tilt = 0.24 + (e.tilt - 0.5) * 0.7;
    let x = |u: f32| cx + u * w / 2.0 * out;
    let y = |v: f32, u: f32| cy + v * h + u * tilt * h * 1.6;
    let m = |u: f32, v: f32| format!("{:.1} {:.1}", x(u), y(v, u));
    let lash = "#2a1a1e";
    let white = format!(
        "M{}C{} {} {}C{} {} {}C{} {} {}C{} {} {}Z",
        m(1.0, 0.5),
        m(0.86, -0.34),
        m(0.56, -0.92),
        m(0.1, -1.0),
        m(-0.36, -1.02),
        m(-0.78, -0.66),
        m(-1.0, 0.0),
        m(-0.84, 0.56),
        m(-0.5, 0.9),
        m(0.0, 0.94),
        m(0.46, 0.96),
        m(0.8, 0.86),
        m(1.0, 0.5)
    );
    let (ix, rx) = if near {
        (cx + w * 0.04, w * 0.235)
    } else {
        (cx + w * 0.04, w * 0.3)
    };
    let (ry, iy) = (h.max(w * 0.18) * 1.5, cy + h * 0.02);
    let iris = [0.2, 0.42, 0.76, 0.96].map(|t| tone(e.color, t, false));
    let mut s = format!(
        "<defs><clipPath id=\"ce{id}\"><path d=\"{white}\"/></clipPath><linearGradient id=\"ci{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"0\" y1=\"{:.1}\" x2=\"0\" y2=\"{:.1}\"><stop offset=\".06\" stop-color=\"{}\"/><stop offset=\".36\" stop-color=\"{}\"/><stop offset=\".62\" stop-color=\"{}\"/><stop offset=\".92\" stop-color=\"{}\"/></linearGradient></defs>",
        iy - ry,
        iy + ry,
        iris[0],
        iris[1],
        iris[2],
        iris[3]
    );
    s += &shape(&white, "#f6ece8", "");
    let _ = write!(s, "<g clip-path=\"url(#ce{id})\">");
    s += &oval(
        ix,
        iy,
        rx,
        ry,
        format!("url(#ci{id})"),
        &format!("stroke=\"{}\" stroke-width=\"1.3\"", iris[0]),
    );
    // Deep colour under the lid with a ragged lower edge, and light that gathers below.
    s += &shape(
        format!(
            "M{:.1} {:.1}H{:.1}L{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z",
            ix - rx,
            iy - ry,
            ix + rx,
            ix + rx,
            iy,
            ix + rx * 0.5,
            iy - ry * 0.12,
            ix + rx * 0.2,
            iy + ry * 0.14,
            ix - rx * 0.3,
            iy - ry * 0.1,
            ix - rx,
            iy + ry * 0.06
        ),
        iris[0],
        "opacity=\".5\"",
    );
    // A bright crescent, fibres that run in from the edge, and the dark ring around it all.
    for i in 0..22 {
        let (sin, cos) = (0.15 + i as f32 / 21.0 * 2.84).sin_cos();
        let at = |r: f32, w: f32| [ix + cos * rx * r, iy + sin * ry * r, w];
        s += &brush(
            &[
                at(0.4, 0.0),
                at(0.62 + 0.08 * (i % 3) as f32, 0.8),
                at(0.94, 0.3),
            ],
            if i % 2 == 0 { iris[3] } else { iris[1] },
            "opacity=\".55\"",
        );
    }
    s += &shape(
        format!(
            "M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}Z",
            ix - rx * 0.78,
            iy + ry * 0.34,
            ix - rx * 0.5,
            iy + ry * 0.98,
            ix + rx * 0.5,
            iy + ry * 0.98,
            ix + rx * 0.78,
            iy + ry * 0.34,
            ix + rx * 0.4,
            iy + ry * 0.7,
            ix - rx * 0.4,
            iy + ry * 0.7,
            ix - rx * 0.78,
            iy + ry * 0.34
        ),
        tone(e.color, 0.985, true),
        "opacity=\".85\"",
    );
    s += &oval(
        ix,
        iy,
        rx * 0.97,
        ry * 0.98,
        "none",
        &format!(
            "stroke=\"{}\" stroke-width=\"{:.1}\"",
            tone(e.color, 0.14, false),
            w * 0.022
        ),
    );
    s += &oval(ix, iy, rx * 0.36, ry * 0.42, iris[0], "opacity=\".8\"");
    s += &oval(ix, iy - ry * 0.02, rx * 0.22, ry * 0.32, "#1a0e14", "");
    s += &oval(
        ix + rx * 0.44,
        iy + ry * 0.3,
        rx * 0.11,
        ry * 0.07,
        "#fff",
        "opacity=\".85\"",
    );
    s += &oval(
        ix + rx * 0.24,
        iy + ry * 0.48,
        rx * 0.06,
        ry * 0.04,
        "#fff",
        "opacity=\".8\"",
    );
    // The lid throws a shade over white and iris.
    s += &shape(
        format!(
            "M{}L{}L{}C{} {} {}C{} {} {}Z",
            m(-1.2, -1.4),
            m(1.2, -1.4),
            m(1.1, 0.2),
            m(0.7, -0.4),
            m(0.3, -0.52),
            m(-0.05, -0.5),
            m(-0.5, -0.46),
            m(-0.8, -0.2),
            m(-1.1, 0.2)
        ),
        "#6a4048",
        "opacity=\".42\"",
    );
    s += &oval(
        ix - rx * 0.4,
        iy - ry * 0.36,
        rx * 0.2,
        ry * 0.12,
        "#fff",
        "opacity=\".95\"",
    );
    s += "</g>";
    // The fold above the eye and the skin below its corner lie in a soft shade, with a little red where the lids meet.
    let s = {
        let fold = shape(
            format!(
                "M{}C{} {} {}L{}C{} {} {}Z",
                m(-1.1, -0.2),
                m(-0.7, -1.6),
                m(-0.1, -1.85),
                m(0.74, -1.3),
                m(0.9, -0.3),
                m(0.4, -1.1),
                m(-0.4, -1.1),
                m(-1.1, -0.2)
            ),
            k.shade,
            "opacity=\".55\"",
        );
        let under = brush(
            &[
                [x(-1.02), y(0.4, -1.0), 0.0],
                [x(-0.5), y(1.2, -0.5), 2.2],
                [x(0.3), y(1.26, 0.3), 1.6],
                [x(0.8), y(1.0, 0.8), 0.0],
            ],
            k.shade,
            "opacity=\".7\"",
        );
        fold + &under + &s
    };
    let mut s = s + &shape(
        format!("M{}L{}L{}Z", m(1.06, 0.66), m(0.86, 0.28), m(0.84, 0.8)),
        "#d98a80",
        "opacity=\".8\"",
    );
    // The upper lid is one heavy stroke, thin at the nose, that runs out into a long point.
    let l = mix(0.5, 1.5, e.lashes);
    s += &brush(
        &[
            [x(1.05), y(0.6, 1.0), 0.0],
            [x(0.94), y(0.02, 0.96), w * 0.03],
            [x(0.6), y(-0.82, 0.6), w * 0.052],
            [x(0.1), y(-1.08, 0.1), w * 0.076],
            [x(-0.42), y(-1.0, -0.42), w * 0.104],
            [x(-0.84), y(-0.5, -0.84), w * 0.15],
            [x(-1.1), y(-0.12, -1.0), w * 0.125],
            [x(-1.26 - 0.26 * l), y(-0.34, -1.2), 0.0],
        ],
        lash,
        "",
    );
    for [u, v, p, q, b] in [
        [-0.9, -0.42, -1.2, -0.86, 0.05],
        [-0.62, -0.82, -0.84, -1.34, 0.04],
    ] {
        let (p, q) = (u + (p - u) * l, v + (q - v) * l);
        s += &brush(
            &[
                [x(u), y(v, u), w * b],
                [x((u + p) / 2.0), y((v + q) / 2.0 + 0.06, u), w * b * 0.6],
                [x(p), y(q, u), 0.0],
            ],
            lash,
            "",
        );
    }
    s += &brush(
        &[
            [x(-1.06), y(-0.02, -1.0), w * 0.05],
            [x(-0.92), y(0.42, -0.92), w * 0.05],
            [x(-0.62), y(0.88, -0.62), 0.0],
        ],
        lash,
        "",
    );
    s += &brush(
        &[
            [x(-0.3), y(0.98, -0.3), 0.0],
            [x(0.1), y(1.02, 0.1), 0.9],
            [x(0.5), y(0.98, 0.5), 0.0],
        ],
        LINE,
        "opacity=\".5\"",
    );
    s + &brush(
        &[
            [x(-1.0), y(-1.0, -1.0), 0.0],
            [x(-0.45), y(-1.62, -0.45), 1.3],
            [x(0.1), y(-1.74, 0.1), 1.3],
            [x(0.7), y(-1.36, 0.7), 0.0],
        ],
        LINE,
        "opacity=\".8\"",
    )
}

fn nose(f: &Face, k: &Skin) -> String {
    let n = mix(0.6, 1.4, f.nose);
    let at = |x: f32, y: f32| {
        format!(
            "{:.1} {:.1}",
            664.0 + (x - 664.0) * n,
            338.0 + (y - 338.0) * n
        )
    };
    // Only the side of its tip, and one short touch of line.
    shape(
        format!(
            "M{}L{}L{}Z",
            at(657.0, 330.0),
            at(665.0, 332.0),
            at(660.0, 345.0)
        ),
        k.shade,
        "",
    ) + &brush(
        &[
            [664.0, 338.0 - 5.0 * n, 0.0],
            [665.0, 338.0, 1.3],
            [662.5, 338.0 + 5.0 * n, 0.0],
        ],
        LINE,
        "opacity=\".8\"",
    )
}

/// The mouth and the brows of one face.
fn mood(f: &Face, k: &Skin, brow: Rgb, [inner, outer]: [f32; 2], kind: Mouth) -> String {
    let mut t = String::new();
    let wide = mix(0.65, 1.35, f.mouth);
    let mouth = |x: f32, y: f32, w: f32| [658.0 + (x - 658.0) * wide, y, w];
    let (dark, tooth, tongue) = ("#6d2130", "#fffaf6", "#df837f");
    let at = |x: f32| mouth(x, 0.0, 0.0)[0];
    let inside = |d: String, id: &str, more: String| {
        format!(
            "<clipPath id=\"{id}\"><path d=\"{d}\"/></clipPath>{}<g clip-path=\"url(#{id})\">{more}</g>{}",
            shape(&d, dark, ""),
            shape(
                &d,
                "none",
                &format!("stroke=\"{LINE}\" stroke-width=\"2.2\" stroke-linejoin=\"round\"")
            )
        )
    };
    match kind {
        Mouth::Calm => {
            t += &brush(
                &[
                    mouth(646.0, 385.0, 0.0),
                    mouth(652.0, 386.0, 1.2),
                    mouth(659.0, 385.4, 1.0),
                    mouth(668.0, 384.4, 0.0),
                ],
                LINE,
                "opacity=\".85\"",
            );
            t += &brush(
                &[
                    mouth(653.0, 393.0, 0.0),
                    mouth(658.0, 394.0, 1.4),
                    mouth(663.0, 393.0, 0.0),
                ],
                k.shade,
                "",
            );
        }
        Mouth::Smile => {
            t += &brush(
                &[
                    mouth(639.0, 380.4, 0.0),
                    mouth(644.0, 384.4, 1.8),
                    mouth(657.0, 388.4, 2.0),
                    mouth(668.0, 384.6, 1.8),
                    mouth(674.0, 379.4, 0.0),
                ],
                LINE,
                "",
            );
            t += &brush(
                &[
                    mouth(651.0, 395.0, 0.0),
                    mouth(658.0, 396.6, 2.2),
                    mouth(664.0, 395.0, 0.0),
                ],
                k.shade,
                "",
            );
        }
        Mouth::Laugh => {
            let d = format!(
                "M{} 379C{} 385 {} 385 {} 378C{} 395 {} 407 {} 407C{} 406 {} 395 {} 379Z",
                at(639.0),
                at(650.0),
                at(665.0),
                at(675.0),
                at(674.0),
                at(667.0),
                at(658.0),
                at(648.0),
                at(641.0),
                at(639.0)
            );
            t += &inside(
                d,
                "cm1",
                oval(at(658.0), 380.0, 20.0 * wide, 7.4, tooth, "")
                    + &oval(at(658.0), 406.0, 10.0 * wide, 7.0, tongue, ""),
            );
        }
        Mouth::Frown => {
            t += &brush(
                &[
                    mouth(644.0, 391.0, 0.0),
                    mouth(649.0, 386.6, 2.0),
                    mouth(658.0, 384.6, 2.0),
                    mouth(666.0, 386.4, 1.9),
                    mouth(671.0, 390.4, 0.0),
                ],
                LINE,
                "",
            );
            t += &brush(
                &[
                    mouth(652.0, 395.0, 0.0),
                    mouth(658.0, 393.8, 2.2),
                    mouth(664.0, 395.0, 0.0),
                ],
                k.shade,
                "",
            );
        }
        Mouth::Round => {
            let d = format!(
                "M{} 382C{} 382 {} 387 {} 393C{} 400 {} 403 {} 403C{} 403 {} 399 {} 392C{} 386 {} 382 {} 382Z",
                at(658.0),
                at(663.0),
                at(666.0),
                at(666.0),
                at(666.0),
                at(662.0),
                at(658.0),
                at(653.0),
                at(650.0),
                at(650.0),
                at(650.0),
                at(653.0),
                at(658.0)
            );
            t += &inside(
                d,
                "cm2",
                oval(at(658.0), 402.0, 6.0 * wide, 5.0, tongue, ""),
            );
        }
        Mouth::Shout => {
            let d = format!(
                "M{} 382C{} 376 {} 376 {} 380C{} 394 {} 412 {} 413C{} 412 {} 400 {} 382Z",
                at(641.0),
                at(650.0),
                at(666.0),
                at(675.0),
                at(677.0),
                at(668.0),
                at(659.0),
                at(647.0),
                at(639.0),
                at(641.0)
            );
            t += &inside(
                d,
                "cm3",
                oval(at(658.0), 378.0, 19.0 * wide, 7.6, tooth, "")
                    + &oval(at(658.0), 411.0, 11.0 * wide, 9.0, tongue, ""),
            );
        }
    }
    // Brows hang on both ends, so that one drawing gives every mood.
    let way = |near: bool, x: f32, y: f32, w: f32| {
        let i = if near {
            (x - 546.0) / 82.0
        } else {
            1.0 - (x - 678.0) / 38.0
        };
        [x, y + outer + (inner - outer) * i, w]
    };
    t += &brush(
        &[
            way(true, 540.0, 277.0, 0.0),
            way(true, 568.0, 273.0, 3.4),
            way(true, 602.0, 281.0, 5.2),
            way(true, 634.0, 294.0, 1.4),
        ],
        brow,
        "",
    );
    t + &brush(
        &[
            way(false, 674.0, 294.0, 1.4),
            way(false, 693.0, 281.0, 5.0),
            way(false, 718.0, 274.0, 0.0),
        ],
        brow,
        "",
    )
}

fn neck(k: &Skin) -> String {
    let d = "M574 340L572 440C570 466 540 484 500 496L700 498C664 486 636 466 634 440L636 398Z";
    format!(
        "<g transform=\"translate(120.8 0) scale(.8 1)\">{}{}</g>",
        shape(
            d,
            k.base,
            &format!("stroke=\"{LINE}\" stroke-width=\"2.4\"")
        ),
        shape(
            "M574 340L573 414C592 442 620 452 635 446L637 392L600 340Z",
            k.deep,
            "opacity=\".6\""
        )
    )
}

/// Locks of hair, in the units of the large head.
struct Locks {
    list: Vec<Value>,
    luck: Chance,
}
impl Locks {
    fn new(seed: u32) -> Self {
        Self {
            list: vec![],
            luck: Chance(seed),
        }
    }
    fn put(
        &mut self,
        points: &[[f32; 2]],
        width: f32,
        bright: f32,
        shine: f32,
        sway: f32,
        more: (u32, f32, f32),
    ) {
        let points: Vec<_> = points
            .iter()
            .map(|p| [hx(p[0]).round(), hy(p[1]).round()])
            .collect();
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
    let dim = if far { 0.86 } else { 1.0 };
    let locks = [
        [-34.0, 104.0, 0.8, 0.0, 1.1],
        [48.0, 96.0, 0.84, -80.0, 0.8],
        [10.0, 128.0, 1.0, 30.0, 1.0],
        [-58.0, 70.0, 1.02, -60.0, 1.2],
        [66.0, 62.0, 1.0, -190.0, 0.7],
    ];
    match h.style.drawn() {
        HairStyle::Short | HairStyle::Bob | HairStyle::Bun | HairStyle::Braid | HairStyle::Twin => {
            return None;
        }
        HairStyle::Ponytail if far => return None,
        HairStyle::Long => {
            // Gathered low behind the neck, then two heavy tails that swing out, in again, and end in points.
            let (x, y, out) = if far {
                (652.0, 430.0, -0.82)
            } else {
                (524.0, 440.0, 1.0)
            };
            let way = |dx: f32, l: f32, b: f32| {
                [
                    [x + dx * 0.12, y],
                    [x - (58.0 * b - dx * 0.45) * out, y + 70.0],
                    [x - (120.0 * b - dx * 0.95) * out, y + 70.0 + 140.0 * long],
                    [x - (138.0 * b - dx * 1.1) * out, y + 70.0 + 320.0 * long],
                    [
                        x - (112.0 * b - dx) * out,
                        y + 70.0 + (480.0 + l * 0.4) * long,
                    ],
                    [
                        x - (132.0 * b - dx * 0.8) * out,
                        y + 70.0 + (620.0 + l * 0.8) * long,
                    ],
                    [
                        x - (230.0 * b - dx * 0.5) * out,
                        y + 70.0 + (740.0 + l) * long,
                    ],
                ]
            };
            for [dx, w, t, d, b] in locks {
                l.put(&way(dx, d, b), w, t * dim, 0.26, 1.9, (0, 0.0, 0.3));
            }
            for _ in 0..5 {
                let (dx, d, b, w) = (
                    l.luck.next(-80.0, 80.0),
                    l.luck.next(-260.0, 40.0),
                    l.luck.next(0.7, 1.35),
                    l.luck.next(9.0, 26.0),
                );
                l.put(&way(dx, d, b), w, dim, 0.22, 2.2, (0, 4.0, 0.3));
            }
        }
        HairStyle::Ponytail => {
            let way = |dx: f32, l: f32, b: f32| {
                [
                    [512.0 + dx * 0.12, 150.0 + dx * 0.1],
                    [440.0 + dx * 0.3, 118.0 + dx * 0.5],
                    [372.0 * b.sqrt() + dx * 0.4, 190.0 + dx * 0.4],
                    [346.0 + dx * 0.8, 180.0 + 250.0 * long],
                    [330.0 + dx * 1.1, 180.0 + (460.0 + l * 0.5) * long],
                    [270.0 * b.recip() + dx * 0.6, 180.0 + (650.0 + l) * long],
                    [190.0 * b.recip() + dx * 0.4, 180.0 + (730.0 + l) * long],
                ]
            };
            for [dx, w, t, d, b] in locks {
                l.put(&way(dx, d, b), w, t, 0.28, 1.8, (0, 0.0, 0.3));
            }
            for _ in 0..5 {
                let (dx, d, w, t) = (
                    l.luck.next(-60.0, 70.0),
                    l.luck.next(-120.0, 60.0),
                    l.luck.next(14.0, 30.0),
                    l.luck.next(0.75, 1.1),
                );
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
    let top = [642.0, 106.0];
    for i in 0..6 {
        let u = i as f32 / 5.0;
        back.put(
            &[
                [610.0 + u * 40.0, 124.0],
                [510.0 + u * 212.0, 200.0],
                [490.0 + u * 240.0, 310.0],
                [498.0 + u * 226.0, 390.0],
                [478.0 + u * 262.0, 436.0 + (i % 2) as f32 * 30.0],
            ],
            88.0,
            0.66 + 0.05 * (i % 3) as f32,
            0.2,
            0.35,
            plain,
        );
    }
    // The near side: broad, calm locks close to the head. Only their ends flick away.
    cap.put(
        &[
            [520.0, 180.0],
            [556.0, 126.0],
            [618.0, 102.0],
            [684.0, 108.0],
            [736.0, 164.0],
        ],
        62.0,
        0.97,
        0.3,
        0.35,
        plain,
    );
    for [bx, ex, ey, w, t] in [
        [494.0, 470.0, 470.0, 88.0, 0.84],
        [478.0, 388.0, 436.0, 74.0, 0.93],
        [500.0, 430.0, 474.0, 84.0, 0.95],
        [476.0, 404.0, 398.0, 80.0, 1.0],
        [506.0, 520.0, 452.0, 88.0, 1.0],
    ] {
        cap.put(
            &[
                top,
                [(top[0] + bx) / 2.0 - 14.0, 116.0],
                [bx + 20.0, 170.0],
                [bx, 250.0],
                [bx + 4.0, 250.0 + (ey - 250.0) * 0.45],
                [bx + 4.0 + (ex - bx) * 0.3, 250.0 + (ey - 250.0) * 0.82],
                [ex, ey],
            ],
            w,
            t,
            0.36,
            0.35,
            plain,
        );
    }
    for [bx, ex, ey, w] in [[466.0, 380.0, 350.0, 15.0], [488.0, 412.0, 490.0, 15.0]] {
        cap.put(
            &[
                top,
                [(top[0] + bx) / 2.0 - 16.0, 114.0],
                [bx + 16.0, 172.0],
                [bx, 240.0],
                [bx - 2.0, (240.0 + ey) / 2.0 + 14.0],
                [ex, ey],
            ],
            w,
            1.0,
            0.36,
            0.5,
            plain,
        );
    }
    // Beside the far cheek, close to it.
    for [bx, ex, ey, w, t] in [
        [748.0, 756.0, 446.0, 48.0, 0.86],
        [752.0, 744.0, 408.0, 44.0, 1.0],
        [762.0, 806.0, 372.0, 26.0, 0.95],
    ] {
        side.put(
            &[
                top,
                [708.0, 114.0],
                [bx - 8.0, 176.0],
                [bx + 4.0, 250.0],
                [bx + 4.0, 250.0 + (ey - 250.0) * 0.5],
                [bx + (ex - bx) * 0.4, 250.0 + (ey - 250.0) * 0.8],
                [ex, ey],
            ],
            w,
            t,
            0.36,
            0.35,
            plain,
        );
    }
    // The fringe never reaches so low that it hides both eyes.
    let low = |y: f32| 104.0 + (y - 104.0) * mix(0.76, 1.24, h.fringe).min(1.1);
    for [x, y] in [
        [540.0, 270.0],
        [582.0, 236.0],
        [630.0, 246.0],
        [680.0, 250.0],
        [716.0, 262.0],
    ] {
        under.put(
            &[
                top,
                [(top[0] + x) / 2.0, 122.0],
                [x + (x - top[0]) * 0.1, low(176.0)],
                [x, low(y)],
            ],
            66.0,
            0.78,
            0.4,
            0.14,
            plain,
        );
    }
    // One great lock falls between the eyes. Beside it the brow shows, and a curtain hangs on both sides.
    type Lock<'a> = (&'a [[f32; 2]], f32, f32);
    let fringe: [Lock; 9] = [
        (
            &[
                [642.0, 106.0],
                [574.0, 118.0],
                [526.0, 172.0],
                [512.0, 240.0],
                [514.0, 296.0],
                [496.0, 350.0],
            ],
            66.0,
            0.97,
        ),
        (
            &[
                [642.0, 106.0],
                [692.0, 116.0],
                [722.0, 170.0],
                [728.0, 226.0],
                [716.0, 288.0],
            ],
            52.0,
            0.97,
        ),
        (
            &[
                [642.0, 106.0],
                [586.0, 118.0],
                [548.0, 168.0],
                [540.0, 222.0],
                [548.0, 264.0],
                [560.0, 288.0],
            ],
            64.0,
            0.98,
        ),
        (
            &[
                [642.0, 106.0],
                [672.0, 120.0],
                [698.0, 168.0],
                [702.0, 224.0],
                [690.0, 280.0],
            ],
            62.0,
            0.98,
        ),
        (
            &[
                [642.0, 106.0],
                [606.0, 118.0],
                [576.0, 164.0],
                [572.0, 214.0],
                [588.0, 256.0],
                [612.0, 288.0],
            ],
            76.0,
            1.0,
        ),
        (
            &[
                [642.0, 106.0],
                [704.0, 114.0],
                [742.0, 170.0],
                [750.0, 236.0],
                [744.0, 300.0],
                [752.0, 356.0],
            ],
            42.0,
            1.0,
        ),
        (
            &[
                [642.0, 106.0],
                [640.0, 124.0],
                [636.0, 166.0],
                [636.0, 214.0],
                [650.0, 262.0],
                [680.0, 316.0],
            ],
            126.0,
            1.0,
        ),
        (
            &[
                [642.0, 106.0],
                [622.0, 122.0],
                [600.0, 172.0],
                [604.0, 228.0],
                [626.0, 284.0],
            ],
            16.0,
            1.0,
        ),
        (
            &[
                [642.0, 106.0],
                [664.0, 124.0],
                [686.0, 172.0],
                [690.0, 226.0],
                [668.0, 292.0],
            ],
            15.0,
            1.0,
        ),
    ];
    for (q, w, t) in fringe {
        let q: Vec<_> = q.iter().map(|p| [p[0], low(p[1])]).collect();
        front.put(&q, w, t, 0.5, 0.14, plain);
    }
    // The near curtain lies on the cheek and bends in towards the chin. One hair stands up from the parting.
    front.put(
        &[
            [630.0, 108.0],
            [548.0, 128.0],
            [506.0, 200.0],
            [498.0, 290.0],
            [508.0, 360.0],
            [534.0, 406.0],
            [582.0, 434.0],
        ],
        62.0,
        1.0,
        0.4,
        0.14,
        plain,
    );
    front.put(
        &[
            [630.0, 108.0],
            [544.0, 130.0],
            [500.0, 206.0],
            [490.0, 300.0],
            [500.0, 388.0],
            [528.0, 462.0],
        ],
        34.0,
        1.0,
        0.4,
        0.2,
        plain,
    );
    front.put(
        &[
            [636.0, 112.0],
            [664.0, 92.0],
            [686.0, 62.0],
            [676.0, 36.0],
            [646.0, 34.0],
        ],
        15.0,
        1.0,
        0.3,
        0.14,
        plain,
    );
    all
}

pub fn character(c: &Character) -> Result<Model, String> {
    c.drawn()
}

impl Character {
    /// The clothes that are worn, in the chosen colours. Each part is a line of the wardrobe.
    fn clothes(&self, worn: &[String]) -> Result<String, String> {
        static TEXT: OnceLock<Result<String, String>> = OnceLock::new();
        let text = TEXT
            .get_or_init(|| {
                let mut text = String::new();
                flate2::read::GzDecoder::new(WARDROBE)
                    .read_to_string(&mut text)
                    .map_err(|e| e.to_string())?;
                Ok(text)
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let mut out = String::with_capacity(text.len() / 2);
        for line in text.lines() {
            let id = line
                .strip_prefix("<g id=\"")
                .and_then(|l| l.split('"').next());
            if id.is_some_and(|id| !worn.iter().any(|w| w == id)) || line == "</svg>" {
                continue;
            }
            let mut rest = line;
            while let Some(at) = rest.find('@') {
                out += &rest[..at];
                let role = rest.as_bytes()[at + 1];
                let t = rest[at + 2..at + 5]
                    .parse::<f32>()
                    .map_err(|e| e.to_string())?
                    / 1000.0;
                let o = &self.outfit;
                let c = match role {
                    b'm' => o.main,
                    b's' => o.second,
                    b'a' => o.accent,
                    b'l' => self.lining(),
                    b't' => self.trims(),
                    b'e' => self.armour.metal,
                    b'k' => self.skin,
                    b'p' => self.scarf().unwrap_or(self.lining()),
                    _ => self.scarf().unwrap_or(super::SCARF),
                };
                let _ = write!(out, "{}", tone(c, t, role == b'k'));
                rest = &rest[at + 5..];
            }
            out += rest;
            out.push('\n');
        }
        Ok(out)
    }

    fn drawn(&self) -> Result<Model, String> {
        let k = Skin {
            lit: tone(self.skin, 0.84, true),
            base: self.skin,
            shade: warm(self.skin, [0.96, 0.78, 0.65]),
            deep: warm(self.skin, [0.78, 0.5, 0.42]),
        };
        let cloth = |name: &str| {
            if self.outfit.torn >= 0.5 {
                name.to_string()
            } else {
                format!("{name} whole")
            }
        };
        let (light, full) = (
            self.armour.amount != Amount::None,
            self.armour.amount == Amount::Full,
        );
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
            parts.extend([
                on("far vambrace", "far forearm"),
                limb("far great pauldron", "far arm", "far forearm"),
            ]);
        } else {
            parts.extend([
                on("far forearm", "far forearm"),
                limb("far arm", "far arm", "far forearm"),
            ]);
        }
        parts.push(hung(
            "skirt back",
            "hips",
            "far thigh",
            420.0,
            0.35,
            [760.0, 1400.0, 1.1],
        ));
        for side in ["far", "near"] {
            let [thigh, shin, foot] = ["thigh", "shin", "foot"].map(|n| format!("{side} {n}"));
            parts.extend([limb(&thigh, &thigh, &shin), limb(&shin, &shin, &foot)]);
            if light {
                parts.push(limb(&format!("{side} greave"), &shin, &foot));
            }
            if side == "far" {
                parts.push(hung(
                    "sash",
                    "hips",
                    "far thigh",
                    420.0,
                    0.6,
                    [770.0, 1110.0, 0.9],
                ));
            }
        }
        parts.push(hung(
            "skirt far",
            "hips",
            "far thigh",
            420.0,
            0.55,
            [760.0, 1080.0, 0.7],
        ));
        parts.extend([
            on("neck", "neck"),
            json!({ "picture": "torso", "bone": "chest", "next": "hips", "soft": 90 }),
        ]);
        parts.push(hung(
            "skirt near",
            "hips",
            "near thigh",
            420.0,
            0.55,
            [760.0, 1160.0, 0.8],
        ));
        if full {
            for (name, thigh) in [("far faulds", "far thigh"), ("near faulds", "near thigh")] {
                parts.push(json!({ "picture": name, "bone": "hips", "next": thigh, "soft": 300, "follow": 0.5 }));
            }
            parts.push(
                json!({ "picture": "breastplate", "bone": "chest", "next": "hips", "soft": 90 }),
            );
        } else if light {
            parts.push(json!({ "picture": "tasset", "bone": "hips", "next": "near thigh", "soft": 260, "follow": 0.45 }));
        }
        parts.extend([
            on("belt", "hips"),
            on("collar", "neck"),
            json!({ "picture": "head", "bone": "head", "shade": 0.5 }),
        ]);
        let lid = hy(325.0).round();
        for (look, blinks) in LOOKS {
            let faces: Vec<_> = FACES.iter().filter(|f| f.1 == look).map(|f| f.0).collect();
            for side in ["near", "far"] {
                let mut eye = json!({ "picture": format!("eye {side} {look}"), "bone": "head", "depth": 6, "faces": faces, "relief": 0 });
                if blinks {
                    eye["lid"] = json!(lid);
                }
                parts.push(eye);
            }
        }
        parts.push(json!({ "picture": "nose", "bone": "head", "depth": 7 }));
        parts.extend(FACES.map(|f| json!({ "picture": format!("mood {}", f.0), "bone": "head", "depth": 7, "faces": [f.0] })));
        parts.extend([side.part("head", 3.0)]);
        // A high tail starts behind the locks that lie over the head, a low one lies on the back.
        let tail = tails(&self.hair, false).map(|l| {
            l.part(
                if self.hair.style.drawn() == HairStyle::Ponytail {
                    "head"
                } else {
                    "neck"
                },
                0.0,
            )
        });
        let (high, low) = if self.hair.style.drawn() == HairStyle::Ponytail {
            (tail, None)
        } else {
            (None, tail)
        };
        parts.extend(high);
        parts.extend([
            cap.part("head", 2.0),
            under.part("head", 9.0),
            front.part("head", 10.0),
        ]);
        if self.outfit.crown == Crown::Mask {
            parts.extend([
                json!({ "picture": "mask", "bone": "head", "depth": 11 }),
                json!({ "picture": "mask light", "bone": "head", "depth": 11, "glow": 0.9 }),
            ]);
        }
        if self.outfit.crown != Crown::None {
            parts.push(json!({ "picture": "crown", "bone": "head", "depth": 11 }));
        } else if self.hair.pin {
            parts.push(json!({ "picture": "pin", "bone": "head", "depth": 12 }));
        }
        if self.scarf().is_some() {
            parts.push(on("scarf", "neck"));
        }
        parts.extend(low);
        if light {
            parts.extend([
                on("near vambrace", "near forearm"),
                limb(
                    if full {
                        "near great pauldron"
                    } else {
                        "near pauldron"
                    },
                    "near arm",
                    "near forearm",
                ),
            ]);
        } else {
            parts.extend([
                on("near forearm", "near forearm"),
                limb("near arm", "near arm", "near forearm"),
            ]);
        }

        for p in &mut parts {
            let name = p["picture"].as_str().unwrap_or("");
            if [
                "pauldron",
                "vambrace",
                "greave",
                "faulds",
                "breastplate",
                "tasset",
            ]
            .iter()
            .any(|n| name.ends_with(n))
            {
                p["metal"] = json!(1);
            } else if ["collar", "belt", "crown", "mask"].contains(&name) {
                p["metal"] = json!(0.5);
            }
        }
        let worn: Vec<String> = parts
            .iter()
            .filter_map(|p| p["picture"].as_str().map(String::from))
            .collect();
        let mut art = self.clothes(&worn)?;
        let wide = mix(0.9, 1.1, self.face.width);
        let small = |id: &str, inner: String| {
            format!(
                "<g id=\"{id}\"><g transform=\"translate({} {}) scale({} {SMALL})\">{inner}</g></g>\n",
                hx(0.0) + 640.0 * SMALL * (1.0 - wide),
                hy(0.0),
                SMALL * wide
            )
        };
        let size = mix(0.78, 1.22, self.eyes.size);
        let _ = writeln!(art, "<g id=\"neck\">{}</g>", neck(&k));
        art += &small("head", head(&self.face, &k));
        for (look, _) in LOOKS {
            art += &small(
                &format!("eye near {look}"),
                eye(&self.eyes, &k, look, false, 587.0, 314.0, 76.0 * size),
            );
            art += &small(
                &format!("eye far {look}"),
                eye(&self.eyes, &k, look, true, 693.0, 313.0, 45.0 * size),
            );
        }
        let h = self.hair.color;
        art += &small("nose", nose(&self.face, &k));
        for (name, _, brows, mouth) in FACES {
            art += &small(
                &format!("mood {name}"),
                mood(
                    &self.face,
                    &k,
                    warm(tone(h, 0.4, false), [0.7, 0.5, 0.45]),
                    brows,
                    mouth,
                ),
            );
        }
        art += "</svg>";

        let hair = [
            tone(h, 0.5, false),
            h,
            tone(h, 0.9, false),
            self.hair.tips.unwrap_or(tone(h, 0.64, true)),
            self.hair.lines.unwrap_or(tone(h, 0.36, false)),
            tone(h, 0.985, false),
        ];
        let mut file: Value = serde_json::from_str(FIGURE).map_err(|e| e.to_string())?;
        file["about"] = json!(if self.about.is_empty() {
            "a character made from settings"
        } else {
            &self.about
        });
        file["height"] = json!(self.height);
        file["top"] = json!(186);
        file["feet"] = json!([600, 1788]);
        file["sharpness"] = json!(2.4);
        file["depth_shade"] = json!(1);
        file["art"] = json!("made.svg");
        file["colors"] = json!({ "hair": hair });
        file["faces"] = json!(FACES.map(|f| f.0));
        file["parts"] = json!(parts);
        crate::drawing::made(file, art.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_character_can_be_drawn() {
        let kinds = [
            json!({ "look": "2d" }),
            json!({ "look": "2d", "hair": { "style": "ponytail" }, "armour": { "amount": "full" }, "face": { "chin": 0, "width": 1 }, "eyes": { "open": 1, "size": 1, "tilt": 0 } }),
            json!({ "look": "2d", "hair": { "style": "short", "fringe": 1, "pin": false }, "armour": { "amount": "none" }, "outfit": { "torn": 0, "cape": false, "scarf": "#2050a0", "crown": "mask" }, "eyes": { "open": 0, "size": 0, "tilt": 1 } }),
        ];
        std::thread::scope(|t| {
            for k in kinds {
                t.spawn(move || {
                    let m = Character::read(&k.to_string()).unwrap().make().unwrap();
                    assert!(
                        m.rig
                            .is_some_and(|r| r.clips.iter().any(|c| c.name == "Run"))
                    );
                    let d = m.drawing.unwrap();
                    assert!(d.figure && d.indices.len() > 1000);
                    // Each face has parts of its own, and most of the figure is seen with all of them.
                    assert_eq!(d.faces, FACES.map(|f| f.0));
                    for i in 0..FACES.len() {
                        assert!(
                            d.corners.iter().any(|c| c.bones[0] >> 16 == 1 << i),
                            "{}",
                            FACES[i].0
                        );
                    }
                    assert!(
                        d.corners.iter().filter(|c| c.bones[0] >> 16 == 0).count() * 2
                            > d.corners.len()
                    );
                });
            }
        });
    }

    #[test]
    fn a_tone_of_0_7_is_the_colour_itself() {
        let c = Rgb::hex(0x4a72c8);
        let near = tone(c, 0.7, false);
        assert!(
            c.0.iter().zip(near.0).all(|(a, b)| a.abs_diff(b) <= 2),
            "{near}"
        );
        assert_eq!(tone(c, 0.0, false), Rgb::hex(0));
    }
}
