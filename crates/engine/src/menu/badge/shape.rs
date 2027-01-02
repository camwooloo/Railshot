//! Outlines of badges: closed lines in the units of the badge, around the middle of their layer.

use super::Layer;
use egui::{Pos2, Vec2, pos2, vec2};
use std::f32::consts::TAU;

/// The names with the words for people.
pub const NAMES: [(&str, &str); 24] = [
    ("circle", "Circle"),
    ("hexagon", "Hexagon"),
    ("shield", "Shield"),
    ("crest", "Crest"),
    ("star", "Star"),
    ("spark", "Spark"),
    ("diamond", "Diamond"),
    ("gem", "Gem"),
    ("square", "Square"),
    ("triangle", "Triangle"),
    ("polygon", "Polygon"),
    ("clover", "Clover"),
    ("gear", "Gear"),
    ("sun", "Rays"),
    ("chevron", "Chevron"),
    ("bar", "Bar"),
    ("leaf", "Leaf"),
    ("wing", "Wing"),
    ("feather", "Feather"),
    ("crown", "Crown"),
    ("ribbon", "Ribbon"),
    ("drop", "Drop"),
    ("bolt", "Bolt"),
    ("heart", "Heart"),
];

pub fn check(l: &Layer) -> Result<(), String> {
    if l.shape == "path" {
        return if parsed(&l.path).is_some_and(|p| !p.is_empty()) {
            Ok(())
        } else {
            Err("the path can't be read. It is written as in SVG files, such as 'M -40 0 L 0 -50 L 40 0 Z'".into())
        };
    }
    if let Some(i) = l.shape.strip_prefix("icon:") {
        return match crate::menu::paint::icon(i) {
            Some(i) if i.1 => Ok(()),
            Some(_) => Err(format!(
                "the icon '{i}' is made of lines. Only filled ones have a surface: {}",
                filled_icons().join(", ")
            )),
            None => Err(format!(
                "there is no icon '{i}'. There are: {}",
                filled_icons().join(", ")
            )),
        };
    }
    if NAMES.iter().any(|n| n.0 == l.shape) {
        Ok(())
    } else {
        Err(format!(
            "there is no shape '{}'. There are: {}, path, and icon:NAME",
            l.shape,
            NAMES.map(|n| n.0).join(", ")
        ))
    }
}

pub fn filled_icons() -> Vec<&'static str> {
    crate::menu::paint::ICONS_ALL
        .iter()
        .filter(|i| i.1)
        .map(|i| i.0)
        .collect()
}

/// An outline as in SVG files, with curves made of short lines.
fn parsed(path: &str) -> Option<Vec<Vec<Pos2>>> {
    use resvg::{tiny_skia::PathSegment as S, usvg};
    if path.len() > 20_000 || path.contains(['"', '<', '&']) {
        return None;
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="{path}"/></svg>"#
    );
    let tree =
        usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    fn find(g: &usvg::Group) -> Option<&usvg::Path> {
        g.children().iter().find_map(|n| match n {
            usvg::Node::Path(p) => Some(&**p),
            usvg::Node::Group(g) => find(g),
            _ => None,
        })
    }
    let p = find(tree.root())?;
    let (mut all, mut now): (Vec<Vec<Pos2>>, Vec<Pos2>) = (vec![], vec![]);
    let at = |p: &resvg::tiny_skia::Point| pos2(p.x, p.y);
    const N: usize = 12;
    for s in p.data().segments() {
        let from = now.last().copied().unwrap_or(Pos2::ZERO);
        match s {
            S::MoveTo(p) => {
                all.push(std::mem::take(&mut now));
                now.push(at(&p));
            }
            S::LineTo(p) => now.push(at(&p)),
            S::QuadTo(c, p) => {
                now.extend((1..=N).map(|i| quad(from, at(&c), at(&p), i as f32 / N as f32)))
            }
            S::CubicTo(a, b, p) => now.extend((1..=N).map(|i| {
                let t = i as f32 / N as f32;
                quad(from, at(&a), at(&b), t).lerp(quad(at(&a), at(&b), at(&p), t), t)
            })),
            S::Close => {}
        }
    }
    all.push(now);
    all.retain_mut(|c| {
        clean(c);
        c.len() > 2
    });
    Some(all)
}

fn quad(a: Pos2, b: Pos2, c: Pos2, t: f32) -> Pos2 {
    a.lerp(b, t).lerp(b.lerp(c, t), t)
}

/// Without points that lie on each other.
fn clean(c: &mut Vec<Pos2>) {
    c.dedup_by(|a, b| a.distance_sq(*b) < 1.0e-6);
    while c.len() > 1 && c[0].distance_sq(c[c.len() - 1]) < 1.0e-6 {
        c.pop();
    }
}

fn around(n: u32, from: f32, r: impl Fn(u32) -> f32) -> Vec<Pos2> {
    (0..n)
        .map(|i| (Vec2::angled((from + 360.0 * i as f32 / n as f32).to_radians()) * r(i)).to_pos2())
        .collect()
}

/// Corners in a field from -1 to 1, before they are bent and rounded. Nothing for shapes that are curves already.
fn corners(l: &Layer) -> Option<Vec<Pos2>> {
    let list = |v: &[(f32, f32)]| Some(v.iter().map(|p| pos2(p.0, p.1)).collect());
    let n = |or: u32| if l.points > 2 { l.points } else { or };
    match l.shape.as_str() {
        "hexagon" => list(&[
            (0.0, -1.0),
            (0.866, -0.5),
            (0.866, 0.5),
            (0.0, 1.0),
            (-0.866, 0.5),
            (-0.866, -0.5),
        ]),
        "square" => list(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]),
        "diamond" | "spark" => list(&[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]),
        "triangle" => list(&[(0.0, -1.0), (1.0, 0.8), (-1.0, 0.8)]),
        "gem" => list(&[
            (-0.55, -0.8),
            (0.55, -0.8),
            (1.0, -0.25),
            (0.0, 1.0),
            (-1.0, -0.25),
        ]),
        "polygon" => Some(around(n(8), -90.0, |_| 1.0)),
        "star" => {
            let (k, n) = (l.inner.unwrap_or(0.5), n(5));
            Some(around(n * 2, -90.0, |i| if i % 2 == 0 { 1.0 } else { k }))
        }
        "gear" => {
            let (n, k) = (n(10), l.inner.unwrap_or(0.82));
            Some(around(n * 4, -90.0 - 135.0 / n as f32, |i| {
                if i % 4 < 2 { k } else { 1.0 }
            }))
        }
        "chevron" => list(&[
            (-1.0, 0.15),
            (0.0, -0.75),
            (1.0, 0.15),
            (1.0, 0.75),
            (0.0, -0.15),
            (-1.0, 0.75),
        ]),
        "bar" => list(&[(-1.0, -0.25), (1.0, -0.25), (1.0, 0.25), (-1.0, 0.25)]),
        "crown" => list(&[
            (-1.0, -0.45),
            (-0.5, 0.1),
            (0.0, -0.85),
            (0.5, 0.1),
            (1.0, -0.45),
            (0.78, 0.75),
            (-0.78, 0.75),
        ]),
        "ribbon" => list(&[
            (-1.0, -0.3),
            (1.0, -0.3),
            (0.84, 0.0),
            (1.0, 0.3),
            (-1.0, 0.3),
            (-0.84, 0.0),
        ]),
        "bolt" => list(&[
            (0.25, -1.0),
            (-0.62, 0.15),
            (-0.08, 0.15),
            (-0.25, 1.0),
            (0.62, -0.2),
            (0.08, -0.2),
        ]),
        _ => None,
    }
}

const SHIELD: &str = "M-0.86 -0.82 C-0.5 -0.82 -0.24 -0.88 0 -1 C0.24 -0.88 0.5 -0.82 0.86 -0.82 C0.9 -0.1 0.82 0.52 0 1 C-0.82 0.52 -0.9 -0.1 -0.86 -0.82 Z";
const CREST: &str = "M-0.92 -0.72 L-0.5 -0.96 L-0.2 -0.76 L0 -0.98 L0.2 -0.76 L0.5 -0.96 L0.92 -0.72 C0.74 -0.36 0.96 0 0.78 0.36 C0.62 0.66 0.3 0.82 0 1 C-0.3 0.82 -0.62 0.66 -0.78 0.36 C-0.96 0 -0.74 -0.36 -0.92 -0.72 Z";
const WING: &str = "M-1 0.55 C-0.9 -0.1 -0.5 -0.55 1 -1 C0.86 -0.72 0.74 -0.58 0.56 -0.46 L0.9 -0.5 C0.74 -0.24 0.58 -0.1 0.36 0 L0.68 0 C0.48 0.24 0.28 0.36 0.06 0.42 L0.34 0.46 C0.06 0.72 -0.5 0.96 -1 0.55 Z";
const FEATHER: &str =
    "M0 -1 C0.5 -0.5 0.52 0.3 0.16 0.72 L0 1 L-0.16 0.72 C-0.4 0.3 -0.42 -0.5 0 -1 Z";
const LEAF: &str = "M0 -1 C0.62 -0.5 0.62 0.45 0 1 C-0.62 0.45 -0.62 -0.5 0 -1 Z";
const DROP: &str =
    "M0 -1 C0.25 -0.45 0.72 -0.1 0.72 0.3 A0.72 0.7 0 1 1 -0.72 0.3 C-0.72 -0.1 -0.25 -0.45 0 -1 Z";
const HEART: &str = "M0 0.95 C-0.7 0.4 -1 0 -1 -0.38 C-1 -0.72 -0.76 -0.92 -0.5 -0.92 C-0.26 -0.92 -0.08 -0.78 0 -0.58 C0.08 -0.78 0.26 -0.92 0.5 -0.92 C0.76 -0.92 1 -0.72 1 -0.38 C1 0 0.7 0.4 0 0.95 Z";

/// Bent sides and round corners.
fn softened(c: &[Pos2], bend: f32, round: f32) -> Vec<Pos2> {
    let n = c.len();
    if bend == 0.0 && round <= 0.0 {
        return c.to_vec();
    }
    let mut out = vec![];
    // Clockwise on the screen, so that outwards is to the left of the way.
    let turn: f32 = (0..n)
        .map(|i| c[i].x * c[(i + 1) % n].y - c[(i + 1) % n].x * c[i].y)
        .sum();
    for i in 0..n {
        let (a, b) = (c[i], c[(i + 1) % n]);
        let (d, long) = (b - a, a.distance(b).max(0.001));
        let out_way = vec2(d.y, -d.x) / long * turn.signum();
        let middle = a.lerp(b, 0.5) + out_way * bend * long * 0.5;
        let cut = (round / long).min(0.5);
        if round > 0.0 {
            // From the side before into this one.
            let z = c[(i + n - 1) % n];
            let before = z.distance(a).max(0.001);
            let d0 = a - z;
            let m0 =
                z.lerp(a, 0.5) + vec2(d0.y, -d0.x) / before * turn.signum() * bend * before * 0.5;
            let from = quad(z, m0, a, 1.0 - (round / before).min(0.5));
            let to = quad(a, middle, b, cut);
            out.extend((0..8).map(|k| quad(from, a, to, k as f32 / 8.0)));
        }
        let steps = if bend == 0.0 { 1 } else { 16 };
        out.extend((0..steps).map(|k| {
            quad(
                a,
                middle,
                b,
                cut + (1.0 - 2.0 * cut) * k as f32 / steps as f32,
            )
        }));
    }
    clean(&mut out);
    out
}

/// One of the layer's shapes, in its size but not yet turned.
fn single(l: &Layer) -> Vec<Vec<Pos2>> {
    let half = vec2(l.w, l.h) * 0.5;
    let sized = |p: &Pos2| pos2(p.x * half.x, p.y * half.y);
    if let Some(c) = corners(l) {
        // A spark is a diamond whose sides go in by themselves.
        let bend = if l.shape == "spark" && l.bend == 0.0 {
            -0.42
        } else {
            l.bend
        };
        return vec![softened(
            &c.iter().map(sized).collect::<Vec<_>>(),
            bend,
            l.round,
        )];
    }
    let curve = |f: &dyn Fn(f32) -> Vec2| -> Vec<Vec<Pos2>> {
        vec![
            (0..144)
                .map(|i| sized(&f(TAU * i as f32 / 144.0).to_pos2()))
                .collect(),
        ]
    };
    let drawn = |p: &str| {
        parsed(p)
            .unwrap_or_default()
            .into_iter()
            .map(|c| c.iter().map(sized).collect())
            .collect()
    };
    match l.shape.as_str() {
        "circle" => curve(&|a| Vec2::angled(a)),
        "clover" => {
            let (n, k) = (
                if l.points > 1 { l.points } else { 4 } as f32,
                1.0 - l.inner.unwrap_or(0.8),
            );
            curve(&|a| {
                Vec2::angled(a + if n == 4.0 { TAU / 8.0 } else { -TAU / 4.0 })
                    * (1.0 - k * 0.5 + k * 0.5 * (a * n).cos())
            })
        }
        "sun" => {
            // Rays that stand alone, without a middle.
            let (n, k) = (
                if l.points > 1 { l.points } else { 12 },
                l.inner.unwrap_or(0.6),
            );
            (0..n)
                .map(|i| {
                    let d = Vec2::angled((-90.0 + 360.0 * i as f32 / n as f32).to_radians());
                    let side = d.rot90() * (TAU * k / n as f32 * 0.24);
                    [d * k + side, d * k - side, d]
                        .iter()
                        .map(|v| sized(&v.to_pos2()))
                        .collect()
                })
                .collect()
        }
        "shield" => drawn(SHIELD),
        "crest" => drawn(CREST),
        "wing" => drawn(WING),
        "feather" => drawn(FEATHER),
        "leaf" => drawn(LEAF),
        "drop" => drawn(DROP),
        "heart" => drawn(HEART),
        "path" => parsed(&l.path).unwrap_or_default(),
        s => {
            let path = s
                .strip_prefix("icon:")
                .and_then(crate::menu::paint::icon)
                .map_or("", |i| i.2);
            parsed(path)
                .unwrap_or_default()
                .into_iter()
                .map(|c| {
                    c.iter()
                        .map(|p| pos2((p.x - 12.0) / 24.0 * l.w, (p.y - 12.0) / 24.0 * l.h))
                        .collect()
                })
                .collect()
        }
    }
}

/// Everything that a layer is made of, with its copies, around its own middle.
pub fn outlines(l: &Layer) -> Vec<Vec<Pos2>> {
    let one = single(l);
    let mut all = vec![];
    let n = l.copies.max(1);
    for i in 0..n {
        let (mut turn, mut off) = (l.turn, Vec2::ZERO);
        if l.around > 0.0 {
            let spread = l.spread.unwrap_or(360.0);
            // All around, the last one doesn't lie on the first.
            let steps = if spread.abs() >= 360.0 {
                n
            } else {
                (n - 1).max(1)
            };
            let a = spread * i as f32 / steps as f32
                - if spread.abs() >= 360.0 {
                    0.0
                } else {
                    spread * 0.5
                };
            let a = l.start + if n == 1 { 0.0 } else { a };
            off = Vec2::angled((a - 90.0).to_radians()) * l.around;
            turn += a;
        } else if n > 1 {
            off.x = (i as f32 - (n - 1) as f32 * 0.5) * l.apart;
        }
        let r = egui::emath::Rot2::from_angle(turn.to_radians());
        for c in &one {
            let c: Vec<Pos2> = c
                .iter()
                .map(|p| (r * p.to_vec2() + off).to_pos2())
                .collect();
            all.push(c);
        }
    }
    if l.mirror {
        // Mirrored around the middle of the badge, not of the layer.
        let other: Vec<Vec<Pos2>> = all
            .iter()
            .map(|c| {
                c.iter()
                    .rev()
                    .map(|p| pos2(-p.x - 2.0 * l.x, p.y))
                    .collect()
            })
            .collect();
        all.extend(other);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_has_an_outline_in_its_size() {
        for (name, _) in NAMES {
            for (round, bend) in [(0.0, 0.0), (8.0, 0.0), (6.0, -0.3), (300.0, 0.4)] {
                let l = Layer {
                    shape: name.into(),
                    round,
                    bend,
                    ..Default::default()
                };
                check(&l).unwrap();
                let all = outlines(&l);
                let r = egui::Rect::from_points(&all.concat());
                assert!(
                    all.iter().all(|c| c.len() > 2)
                        && r.width() > 20.0
                        && r.width() < 130.0
                        && r.height() > 20.0
                        && r.height() < 130.0,
                    "{name} {r:?}"
                );
            }
        }
        let wing = Layer {
            shape: "wing".into(),
            x: 40.0,
            w: 50.0,
            mirror: true,
            ..Default::default()
        };
        let r = egui::Rect::from_points(&outlines(&wing).concat()).translate(vec2(40.0, 0.0));
        assert!((r.left() + r.right()).abs() < 0.01);
        assert!(
            check(&Layer {
                shape: "path".into(),
                path: "M-10 0 L0 -10 L10 0 Z".into(),
                ..Default::default()
            })
            .is_ok()
        );
        assert!(
            check(&Layer {
                shape: "path".into(),
                path: "hello".into(),
                ..Default::default()
            })
            .is_err()
        );
        assert!(
            check(&Layer {
                shape: "icon:eye".into(),
                ..Default::default()
            })
            .is_err()
                && check(&Layer {
                    shape: "icon:crown".into(),
                    ..Default::default()
                })
                .is_ok()
        );
    }
}
