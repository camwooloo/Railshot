//! Old battlefields for dark fantasy: broken walls, towers and gates of single stones, worn slabs, dry grass, autumn trees and layered cliffs.

use super::brush::{Canvas, cloud, hex, luck, smooth};
use super::plants::{bark, leaf_surface, mix, once, tiled};
use super::*;
use crate::surface::{Info, Toon};
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block {
        name: "ruin-wall",
        theme: "ruins",
        about: "Broken castle wall of single hewn stones with a jagged top, fallen stones and golden ivy, 6 m long, 1 m thick and up to 5 m high. Variant 2 has a window, 3 is only a low rest, 4 is tall at one end",
        make: wall,
    },
    Block {
        name: "ruin-arch",
        theme: "ruins",
        about: "Broken gate with a pointed arch, carved ribs and columns, 6.4 m wide and 7 m high. One can walk through",
        make: arch,
    },
    Block {
        name: "ruin-doorway",
        theme: "ruins",
        about: "Piece of a broken wall with a doorway between carved pillars, 4.6 m wide and 4 to 5 m high. One can walk through. Variant 2 has a fallen lintel and a broken pillar, 3 a round arch, 4 old boards nailed across it",
        make: doorway,
    },
    Block {
        name: "ruin-tower",
        theme: "ruins",
        about: "Round castle tower with a broken crown and a breach, 7.5 m wide and 15 to 20 m high",
        make: tower,
    },
    Block {
        name: "ruin-column",
        theme: "ruins",
        about: "Fluted stone column on a carved foot. Variants 1 and 3 are broken off, 2 is whole with its capital, 4 lies on the ground in pieces",
        make: column,
    },
    Block {
        name: "worn-slabs",
        theme: "ruins",
        about: "Floor of large, cracked and sunken slabs with straw in the joints, 4 by 4 m. Put them side by side",
        make: slabs,
    },
    Block {
        name: "ruin-rubble",
        theme: "ruins",
        about: "Heap of fallen hewn stones and broken beams, 3 m wide",
        make: heap,
    },
    Block {
        name: "dry-grass",
        theme: "ruins",
        about: "Patch of tall dry grass with seed heads that leans in the wind, 1.8 m wide and 0.8 m high. Variants are straw, pale, rust red and mixed. Scatter many",
        make: grass,
    },
    Block {
        name: "gold-tree",
        theme: "ruins",
        about: "Old tree with many thin boughs and single small leaves, 8 m. Variants are gold, orange, deep red and nearly bare",
        make: tree,
    },
    Block {
        name: "rock-mesa",
        theme: "ruins",
        about: "Huge weathered rock with layers, ledges and gullies, 60 m wide and 30 m high, for the background. Make it larger with scale",
        make: super::land::mesa,
    },
    Block {
        name: "old-wreckage",
        theme: "ruins",
        about: "What people left behind along a wall, 2.4 m wide. Variant 1 is a broken cart with torn cloth over it, 2 leaning planks with a split barrel and a crate, 3 clay pots, some in pieces, with sacks",
        make: wreckage,
    },
    Block {
        name: "strewn-slabs",
        theme: "ruins",
        about: "Six or seven large slabs left of an old floor, 5 by 5 m, with open ground between them where grass can grow. For the edges of worn-slabs and for open fields",
        make: strewn_slabs,
    },
    Block {
        name: "loose-slab",
        theme: "ruins",
        about: "One broken floor slab that lies tilted among straw and splinters, 1.5 m",
        make: loose_slab,
    },
    Block {
        name: "far-castle",
        theme: "ruins",
        about: "Great ruined castle of tall towers with pointed roofs, 60 m wide and 62 m high, for the background. Make it larger with scale",
        make: castle,
    },
    Block {
        name: "ember",
        theme: "pickups",
        about: "Splinter of glowing amber with small ones that float around it. Use the script coin",
        make: ember,
    },
    Block {
        name: "torn-banner",
        theme: "ruins",
        about: "Tall pole with a torn war banner, 4.6 m. Variants are crimson, bone white, blue and black",
        make: banner,
    },
];

const STONES: [u32; 5] = [0xa09a92, 0x8f8a86, 0xaca496, 0x827f82, 0x9a9184];

/// A stone cut by hand: flat in the middle of its faces, with worn, chipped edges.
fn hewn(m: &mut Maker, c: Vec3, size: Vec3, chip: f32, cells: usize) {
    let shift = vec3(m.r(0.0, 90.0), m.r(0.0, 90.0), m.r(0.0, 90.0));
    let h = size * 0.5;
    let point = |d: Vec3| {
        // How near this place is to an edge: the second largest of the three.
        let a = d.abs();
        let edge = a.x.max(a.y).max(a.z) + a.x.min(a.y).min(a.z);
        let second = a.x + a.y + a.z - edge;
        let p = d * h;
        let n = noise(p * 5.5 + shift);
        let worn = smooth(0.70, 1.0, second) * (0.30 + 1.4 * n * n)
            + smooth(0.1, 0.9, noise(p * 2.3 + shift)) * 0.16;
        let middle = d * (h - Vec3::splat(chip * 2.0)).max(h * 0.3);
        c + p - (p - middle).normalize_or(d) * worn * chip
    };
    let step = |i: usize| {
        // Points gather at the edges, where the shape is.
        let t = i as f32 / cells as f32 * 2.0 - 1.0;
        t.signum() * t.abs().powf(0.55)
    };
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for a in 0..3 {
        let (u, v) = (axes[(a + 1) % 3], axes[(a + 2) % 3]);
        for s in [-1.0, 1.0f32] {
            for i in 0..cells {
                for j in 0..cells {
                    let k = |x: usize, y: usize| point(axes[a] * s + u * step(x) * s + v * step(y));
                    let q = [k(i, j), k(i + 1, j), k(i + 1, j + 1), k(i, j + 1)];
                    m.quad(q, [Vec3::ZERO; 4]);
                }
            }
        }
    }
}

/// Cracks as they run through stone: straight pieces that meet in corners, open in some places and closed in others. `n` is how many plates lie side by side.
fn cracks(p: Vec2, n: i32, wide: f32, seed: i32) -> f32 {
    let q = (p + vec2(
        tiled(p, 34, 34, seed + 1) - 0.5,
        tiled(p, 34, 34, seed + 2) - 0.5,
    ) * 0.012)
        * n as f32;
    let home = q.floor();
    let (mut first, mut second) = ((f32::MAX, Vec2::ZERO), (f32::MAX, Vec2::ZERO));
    for y in -1..=1 {
        for x in -1..=1 {
            let c = home + vec2(x as f32, y as f32);
            let k = (c.x as i32).rem_euclid(n) * 7919
                + (c.y as i32).rem_euclid(n) * 104_729
                + seed * 1_299_709;
            let at = c + vec2(luck(k), luck(k + 17));
            let d = q.distance(at);
            if d < first.0 {
                (second, first) = (first, (d, at))
            } else if d < second.0 {
                second = (d, at)
            }
        }
    }
    // How far it is to the line half way between the two nearest middles.
    let far = (second.0 * second.0 - first.0 * first.0) * 0.5
        / first.1.distance(second.1).max(1e-3)
        / n as f32;
    let open = smooth(0.63, 0.80, tiled(p, 5, 6, seed + 3));
    smooth(wide * open, wide * open * 0.25, far) * open.min(1.0).ceil()
}

/// Hewn stone that has stood in the weather for ages: broad changes of tone, marks of the chisel, pits, cracks, lichen and dark runs of water.
pub fn hewn_stone(name: &str, dark: u32, light: u32, warm: u32, overgrown: f32) -> Surface {
    once(format!("masonry {name}"), || {
        let (dark, light, warm) = (hex(dark), hex(light), hex(warm));
        let crack = |p: Vec2| (cracks(p, 4, 0.0030, 53) + 0.4 * cracks(p, 9, 0.0018, 55)).min(1.0);
        let pit = |p: Vec2| {
            smooth(
                0.70,
                0.86,
                tiled(p, 150, 150, 57) * 0.7 + tiled(p, 44, 44, 58) * 0.3,
            ) + 0.35 * smooth(0.80, 0.92, tiled(p, 64, 59, 59))
        };
        let chisel = |p: Vec2| tiled(vec2(p.x + p.y, p.y - p.x), 34, 150, 60);
        let high = |p: Vec2| {
            0.42 * tiled(p, 17, 15, 61)
                + 0.26 * tiled(p, 41, 44, 62)
                + 0.12 * tiled(p, 120, 118, 63)
                + 0.10 * chisel(p)
                + 0.05 * tiled(p, 420, 420, 64)
                - 0.26 * pit(p)
                - 0.50 * crack(p)
        };
        let size = 2048;
        let mut heights = Canvas::new(size, Vec3::ZERO);
        heights.change(Vec2::ZERO, Vec2::ONE, |p, o| o[0] = high(p));
        let n = heights.size() as i32;
        let at = |x: i32, y: i32| heights.at(x.rem_euclid(n) as usize, y.rem_euclid(n) as usize)[0];
        let dot = |p: Vec2| ((p.x * n as f32) as i32, (p.y * n as f32) as i32);
        let mut c = Canvas::new(size, light);
        c.all(|p| {
            let (x, y) = dot(p);
            let h = at(x, y);
            // How much higher than its surroundings: edges of chips are pale, hollows hold dirt.
            let around = (at(x + 9, y) + at(x - 9, y) + at(x, y + 9) + at(x, y - 9)) * 0.25;
            let raised = ((h - around) * 7.0).clamp(-1.0, 1.0);
            let tone = tiled(p, 4, 4, 65) * 0.62 + tiled(p, 11, 10, 66) * 0.38;
            let mut o = mix(
                dark,
                light,
                smooth(0.16, 0.86, tone * 0.72 + h * 0.42 + raised * 0.26),
            );
            o = mix(
                o,
                warm * (0.7 + 0.5 * tone),
                smooth(0.50, 0.78, tiled(p, 5, 6, 67)) * 0.26,
            );
            o *= 0.93 + 0.14 * tiled(p, 500, 500, 68);
            let run = smooth(
                0.58,
                0.82,
                tiled(p, 27, 3, 69) * 0.75 + tiled(p, 70, 8, 70) * 0.25,
            );
            o *= 1.0 - 0.24 * run;
            let grown = tiled(p, 10, 11, 71) * 0.55 + tiled(p, 60, 60, 72) * 0.45;
            o = mix(
                o,
                vec3(0.62, 0.62, 0.50) * (0.8 + 0.35 * tiled(p, 210, 210, 73)),
                smooth(0.66, 0.74, grown) * 0.45 * overgrown,
            );
            let moss = tiled(p, 8, 9, 74) * 0.6 + tiled(p, 75, 75, 75) * 0.4;
            o = mix(
                o,
                vec3(0.30, 0.31, 0.14) * (0.7 + 0.6 * tiled(p, 300, 300, 76)),
                smooth(0.70, 0.79, moss) * 0.55 * overgrown,
            );
            o *= 1.0 - 0.20 * pit(p).min(1.0);
            (o * (1.0 - 0.72 * crack(p).min(1.0)), 1.0)
        });
        let mut f = Canvas::new(size, vec3(0.5, 0.5, 0.9));
        f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
            let (x, y) = dot(p);
            let slope = vec2(at(x - 1, y) - at(x + 1, y), at(x, y - 1) - at(x, y + 1)) * 5.5
                + vec2(at(x - 5, y) - at(x + 5, y), at(x, y - 5) - at(x, y + 5)) * 0.9;
            let n = vec3(slope.x, -slope.y, 1.0).normalize();
            *o = [
                0.5 + 0.5 * n.x,
                0.5 + 0.5 * n.y,
                0.92 - 0.10 * smooth(0.45, 0.8, at(x, y)),
                1.0 - 0.55 * (crack(p) + 0.7 * pit(p)).min(1.0),
            ];
        });
        Surface {
            info: Info {
                about: "Hewn stone".into(),
                tile: 1.0,
                normal_strength: 1.0,
                ..Default::default()
            },
            color: Some(c.picture()),
            fine: Some(f.picture()),
            extra: None,
            living: None,
        }
    })
}
fn weathered() -> Surface {
    hewn_stone("weathered", 0x625e60, 0xaca6a6, 0x9a8a82, 0.45)
}
/// Smooth paving, worn by feet: broad soft changes of tone, a few long hairline cracks, pale scuffs and small chips.
fn paving() -> Surface {
    once("paving".into(), || {
        let (dark, light, warm) = (hex(0x80766f), hex(0xb0a59c), hex(0xa58f80));
        let crack = |p: Vec2| cracks(p, 3, 0.0022, 85);
        let chip = |p: Vec2| {
            smooth(
                0.80,
                0.88,
                tiled(p, 70, 70, 87) * 0.6 + tiled(p, 23, 23, 88) * 0.4,
            )
        };
        let high = |p: Vec2| {
            0.45 * tiled(p, 9, 8, 89)
                + 0.22 * tiled(p, 31, 29, 90)
                + 0.08 * tiled(p, 130, 130, 91)
                + 0.04 * tiled(p, 420, 420, 92)
                - 0.20 * chip(p)
                - 0.40 * crack(p)
        };
        let size = 2048;
        let mut c = Canvas::new(size, light);
        c.all(|p| {
            let stroke = tiled(vec2(p.x + p.y, p.y - p.x), 7, 40, 93);
            let tone = tiled(p, 3, 3, 94) * 0.50 + tiled(p, 8, 9, 95) * 0.28 + stroke * 0.22;
            let mut o = mix(dark, light, smooth(0.22, 0.78, tone));
            o = mix(o, warm, smooth(0.50, 0.75, tiled(p, 4, 5, 96)) * 0.40);
            o *= 0.96 + 0.08 * tiled(p, 300, 300, 97);
            // Dust that feet have rubbed in, and paler places where the stone is scuffed.
            o = mix(
                o,
                light * 1.10,
                smooth(
                    0.66,
                    0.80,
                    tiled(p, 26, 24, 98) * 0.6 + tiled(p, 90, 90, 99) * 0.4,
                ) * 0.45,
            );
            o *= 1.0 - 0.12 * chip(p);
            (o * (1.0 - 0.45 * crack(p)), 1.0)
        });
        let mut f = Canvas::new(size, vec3(0.5, 0.5, 0.85));
        let e = 1.0 / size as f32;
        f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
            let slope = vec2(
                high(p - Vec2::X * e) - high(p + Vec2::X * e),
                high(p - Vec2::Y * e) - high(p + Vec2::Y * e),
            ) * 3.2;
            let n = vec3(slope.x, -slope.y, 1.0).normalize();
            *o = [0.5 + 0.5 * n.x, 0.5 + 0.5 * n.y, 0.86, 1.0 - 0.5 * crack(p)];
        });
        Surface {
            info: Info {
                about: "Paving".into(),
                tile: 1.0,
                normal_strength: 1.0,
                ..Default::default()
            },
            color: Some(c.picture()),
            fine: Some(f.picture()),
            extra: None,
            living: None,
        }
    })
}
fn stone_paint(m: &mut Maker) {
    let c = m.pick(&STONES);
    m.paint(Stone, c);
    m.vary(0.13);
}
fn fallen_stone(m: &mut Maker, at: Vec3, size: f32) {
    stone_paint(m);
    let q = Quat::from_euler(
        glam::EulerRot::YXZ,
        m.r(0.0, TAU),
        m.r(-0.35, 0.35),
        m.r(-0.35, 0.35),
    );
    let s = vec3(m.r(0.7, 1.3), m.r(0.5, 0.8), m.r(0.6, 1.0)) * size;
    m.turned(at + Vec3::Y * s.y * 0.35, q, |m| {
        hewn(m, Vec3::ZERO, s, 0.05, 3)
    });
}

const GOLD: &[u32] = &[0x6a4a1c, 0xa07424, 0xcc9a30, 0xe8bc4c, 0xf8de8c];
const ORANGE: &[u32] = &[0x643a18, 0xa0601e, 0xd08a2c, 0xe8a844, 0xf6cc80];
const RED: &[u32] = &[0x40101a, 0x741c22, 0xa8302c, 0xcf5240, 0xe88a68];
/// Ivy that has begun to turn.
pub const IVY: &[u32] = &[0x26301a, 0x4a5a26, 0x7c8436, 0xaaa444, 0xd8cc6c];
const DRY: &[u32] = &[0x4a3a22, 0x7a5c2c, 0xa8823c, 0xc8a558, 0xe4cc8c];

/// Twigs with single small leaves, one spray in each quarter. They grow from the middle of the lower edge.
pub fn twigs(c: &'static [u32]) -> Surface {
    once(format!("twigs {c:?}"), || {
        let c: Vec<Vec3> = c.iter().map(|c| hex(*c)).collect();
        let at = |t: f32| {
            let x = (t * 4.0).clamp(0.0, 3.999);
            c[x as usize].lerp(c[x as usize + 1], x.fract())
        };
        let mut a = Canvas::new(1024, c[1]);
        a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
        for q in 0..4 {
            let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
            let foot = low + vec2(0.25, 0.485);
            // The first two are in the light, the others deeper in colour for the underside and the inside.
            let tone = [0.10, 0.0, -0.16, -0.30][q as usize];
            for t in 0..9 {
                let r = |k: i32| luck(t * 71 + k * 509 + q * 3301);
                let turn = (t as f32 / 8.0 - 0.5) * 2.1 + (r(1) - 0.5) * 0.3;
                let long = (0.21 + 0.24 * r(2)) * (1.0 - 0.28 * turn.abs());
                let way = vec2(turn.sin(), -turn.cos());
                let bow = (r(3) - 0.5) * 0.12;
                let on = |s: f32| foot + way * long * s + way.perp() * bow * s * s;
                let wood = hex(0x4a3226);
                for k in 0..24 {
                    let p0 = on(k as f32 / 24.0);
                    let w = 0.0030 * (1.0 - k as f32 / 30.0);
                    a.stamp(p0 - 0.012, p0 + 0.012, |p| {
                        (
                            wood,
                            smooth(w, w - 0.0012, (p - p0).dot(way.perp()).abs())
                                * smooth(0.012, 0.010, (p - p0).dot(way).abs()),
                        )
                    });
                }
                for k in 0..30 {
                    let r = |n: i32| luck(k * 37 + t * 1009 + n * 211 + q * 7919);
                    let s = 0.22 + 0.78 * (k as f32 + r(1)) / 30.0;
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let out = (way * 0.5
                        + way.perp() * side * (0.5 + 0.6 * r(2))
                        + vec2(0.0, 0.35 * r(3)))
                    .normalize();
                    let (l, w) = (0.013 + 0.010 * r(4), 0.0050 + 0.0036 * r(5));
                    let place = on(s) + out * (l + 0.018 * r(8));
                    if place.x < low.x + 0.03
                        || place.x > low.x + 0.47
                        || place.y < low.y + 0.03
                        || place.y > low.y + 0.47
                    {
                        continue;
                    }
                    let light = tone + 0.22 + 0.45 * r(6) + 0.40 * (1.0 - (place.y - low.y) * 2.0);
                    let (color, deep, high) = (at(light), at(light * 0.45), at(light + 0.28));
                    a.stamp(place - l, place + l, |p| {
                        let d = p - place;
                        let (u, v) = (d.dot(out) / l, d.dot(out.perp()));
                        let edge = w * (1.0 - u * u).max(0.0).powf(0.8) * (1.0 - 0.35 * u);
                        let mut o = mix(color, deep, 0.62 * smooth(-0.0004, 0.0012, v));
                        o = mix(o, high, 0.75 * smooth(0.0011, 0.0003, v.abs()));
                        o = mix(o, deep * 0.6, 0.55 * smooth(0.0016, 0.0003, edge - v.abs()));
                        (o, smooth(0.0, 0.0011, edge - v.abs()))
                    });
                }
            }
        }
        // Green leaves turn blue in the shade, dry ones violet.
        leaf_surface(
            "Leaves on twigs",
            a,
            if c[2].y > c[2].x {
                [0.38, 0.52, 0.56]
            } else {
                [0.46, 0.36, 0.50]
            },
            0.06,
        )
    })
}
pub fn quarter(m: &mut Maker) -> Vec2 {
    let q = m.r(0.0, 4.0) as u32 % 4;
    vec2((q % 2) as f32, (q / 2) as f32) * 0.5
}
/// A few sprays that spread from the end of a bough.
pub fn spray(
    m: &mut Maker,
    sheet: usize,
    at: Vec3,
    way: Vec3,
    heart: Vec3,
    count: usize,
    size: f32,
) {
    for _ in 0..count {
        let d = (way + vec3(m.r(-1.0, 1.0), m.r(-0.7, 0.9), m.r(-1.0, 1.0)) * 1.5)
            .normalize_or(Vec3::Y);
        let s = size * m.r(0.75, 1.2);
        let side = d
            .cross(vec3(m.r(-1.0, 1.0), m.r(-1.0, 1.0), m.r(-1.0, 1.0)))
            .normalize_or(d.any_orthonormal_vector())
            * s
            * 0.5;
        let foot = at - d * s * m.r(0.05, 0.35);
        // Every bunch has a light upper side and a deep underside of its own.
        let height = (foot + d * s * 0.5 - at).y / size
            + 0.30 * ((at - heart).y / 1.6).clamp(-1.0, 1.0)
            + m.r(-0.15, 0.15);
        let q = if height > 0.12 {
            m.chance(0.5) as u32
        } else if height > -0.18 {
            2
        } else {
            3
        };
        let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
        let p = [
            foot - side,
            foot + side,
            foot + side + d * s,
            foot - side + d * s,
        ];
        let n = p.map(|p| {
            ((p - heart) * vec3(1.0, 1.3, 1.0))
                .normalize_or(Vec3::Y)
                .lerp((p - at + Vec3::Y * size * 0.25).normalize_or(d), 0.55)
                .normalize_or(Vec3::Y)
        });
        m.card(sheet, p, n, low, low + 0.5);
    }
}

/// Ivy that has turned golden and hangs down from `at`.
pub fn ivy(m: &mut Maker, sheet: usize, at: Vec3, out: Vec3, long: f32) {
    let side = out.cross(Vec3::Y);
    let count = (long * 9.0) as usize + 3;
    for i in 0..count {
        let t = i as f32 / count as f32;
        let p = at - Vec3::Y * long * t
            + side * m.r(-0.32, 0.32) * (1.1 - 0.6 * t)
            + out * m.r(0.03, 0.13);
        let d = (Vec3::NEG_Y + side * m.r(-0.8, 0.8) + out * m.r(0.1, 0.7)).normalize();
        let s = m.r(0.40, 0.66);
        let w = side * s * 0.5;
        let low = quarter(m);
        let n = (out + Vec3::Y * 0.7 + side * m.r(-0.4, 0.4)).normalize();
        m.card(
            sheet,
            [p + w, p - w, p - w + d * s, p + w + d * s],
            [n; 4],
            low,
            low + 0.5,
        );
    }
}

/// Rows of hewn stones in two leaves, as wide as twice `half`. `top` says where the wall ends above each place, and `hole` where it is open.
fn courses(m: &mut Maker, half: f32, top: &dyn Fn(f32) -> f32, hole: &dyn Fn(f32, f32) -> bool) {
    let mut y = -0.12;
    let mut row = 0;
    while y < 5.2 {
        let h = m.r(0.19, 0.29);
        let mut x = -half + if row % 2 == 0 { 0.0 } else { -0.22 };
        while x < half - 0.05 {
            let w = m.r(0.28, 0.66).min(half + 0.05 - x);
            let mid = vec2(x + w * 0.5, y + h * 0.5);
            let own = top(mid.x) - mid.y;
            if own > 0.0 && !hole(mid.x, mid.y) {
                // Two leaves of stone with the core between them; near the top single stones are missing.
                for z in [-1.0, 1.0f32] {
                    if own < 0.5 && m.chance(0.38) {
                        continue;
                    }
                    stone_paint(m);
                    let out = m.r(-0.035, 0.05);
                    let turn = if own < 0.6 {
                        m.r(-9.0, 9.0)
                    } else {
                        m.r(-1.2, 1.2)
                    };
                    m.at(vec3(mid.x, mid.y, z * (0.27 + out)), turn, |m| {
                        hewn(m, Vec3::ZERO, vec3(w - 0.018, h - 0.016, 0.50), 0.045, 3)
                    });
                }
            }
            x += w;
        }
        y += h;
        row += 1;
    }
}

/// A doorway between two pillars in what is left of a wall.
fn doorway(m: &mut Maker) {
    let kind = (m.variant - 1) % 4;
    let s = m.r(0.0, 60.0);
    const DOOR: f32 = 0.78;
    const HIGH: f32 = 2.62;
    // One shoulder of the wall has come down.
    let top = move |x: f32| {
        let n = noise(vec3(x * 0.8, s, 0.0)) * 1.1 + noise(vec3(x * 2.1, s, 4.0)) * 0.6;
        let lost = if kind == 1 {
            smooth(0.5, 2.2, x) * 2.3
        } else {
            smooth(1.3, 2.4, if kind % 2 == 0 { -x } else { x }) * 1.5
        };
        3.55 + n * 0.8 - lost
    };
    let hole = move |x: f32, y: f32| {
        x.abs() < DOOR + 0.12
            && if kind == 2 {
                y < 1.95 + (0.95f32 * 0.95 - x * x).max(0.0).sqrt()
            } else {
                y < HIGH + 0.05
            }
    };
    m.paint(Stone, 0x4c484e);
    for i in 0..12 {
        let x = -2.09 + i as f32 * 0.38;
        let end = top(x).min(top(x - 0.2)).min(top(x + 0.2)) - 0.45;
        let from = if x.abs() < DOOR + 0.33 {
            HIGH + 0.45
        } else {
            -0.2
        };
        if end > from + 0.05 {
            m.cube(
                vec3(x, (from + end) * 0.5, 0.0),
                vec3(0.38, end - from, 0.66),
            );
        }
    }
    m.stone_like(Some(weathered()));
    courses(m, 2.3, &top, &hole);
    stone_paint(m);
    hewn(m, vec3(0.0, -0.02, 0.0), vec3(1.75, 0.16, 1.40), 0.03, 5);
    // The sides of the opening: stones as deep as the wall.
    for side in [-1.0, 1.0f32] {
        let mut y = 0.04;
        while y < if kind == 2 { 1.90 } else { HIGH - 0.06 } {
            let h = m.r(0.26, 0.38);
            stone_paint(m);
            let out = m.r(-0.02, 0.03);
            hewn(
                m,
                vec3(side * (DOOR + 0.19 + out), y + h * 0.5, 0.0),
                vec3(0.38, h - 0.014, 1.04),
                0.035,
                4,
            );
            y += h;
        }
    }
    match kind {
        2 => {
            for i in 0..9 {
                let a = (i as f32 + 0.5) / 9.0 * PI;
                stone_paint(m);
                let out = m.r(0.0, 0.05);
                m.turned(
                    vec3(a.cos() * (DOOR + 0.17), 1.95 + a.sin() * (DOOR + 0.17), 0.0),
                    Quat::from_rotation_z(a),
                    |m| hewn(m, Vec3::ZERO, vec3(0.36, 0.31, 1.14 + out), 0.03, 4),
                );
            }
        }
        1 => {
            // Half of the lintel still lies in its place, the other half leans where it fell.
            stone_paint(m);
            hewn(
                m,
                vec3(-0.88, HIGH + 0.18, 0.0),
                vec3(0.85, 0.38, 1.16),
                0.05,
                5,
            );
            stone_paint(m);
            m.turned(
                vec3(1.15, 0.36, 1.05),
                Quat::from_euler(glam::EulerRot::YXZ, 0.5, 0.16, 0.42),
                |m| hewn(m, Vec3::ZERO, vec3(1.35, 0.38, 0.60), 0.05, 5),
            );
        }
        _ => {
            stone_paint(m);
            hewn(
                m,
                vec3(0.0, HIGH + 0.18, 0.0),
                vec3(2.55, 0.38, 1.16),
                0.04,
                6,
            );
        }
    }
    for (i, (x, z)) in [
        (-1.22, 0.62),
        (1.22, 0.62),
        (-1.22, -0.62),
        (1.22, -0.62f32),
    ]
    .into_iter()
    .enumerate()
    {
        let short = kind == 1 && i % 2 == 1;
        stone_paint(m);
        hewn(m, vec3(x, 0.14, z), vec3(0.66, 0.40, 0.52), 0.035, 4);
        stone_paint(m);
        hewn(m, vec3(x, 0.40, z), vec3(0.56, 0.14, 0.44), 0.030, 4);
        for k in 0..if short { 2 } else { 4 } {
            let y = 0.47 + k as f32 * 0.50;
            stone_paint(m);
            let turn = m.r(-1.5, 1.5);
            m.at(vec3(x, y + 0.25, z), turn, |m| {
                hewn(m, Vec3::ZERO, vec3(0.42, 0.49, 0.34), 0.020, 4);
                // Ribs along the face of the pillar.
                for r in [-0.13, 0.0, 0.13] {
                    m.block(
                        vec3(r, 0.0, z.signum() * 0.175),
                        vec3(0.07, 0.47, 0.05),
                        0.018,
                    );
                }
            });
        }
        if !short {
            for (y, w, h) in [(2.53, 0.50, 0.12), (2.66, 0.60, 0.14), (2.80, 0.72, 0.14)] {
                stone_paint(m);
                hewn(m, vec3(x, y, z), vec3(w, h, w * 0.78), 0.025, 4);
            }
        }
    }
    // What is left of the moulding above it.
    for z in [-0.60, 0.60f32] {
        for i in 0..7 {
            let x = -1.56 + i as f32 * 0.52;
            if top(x) < 3.35 || m.chance(0.22) {
                continue;
            }
            stone_paint(m);
            hewn(m, vec3(x, 3.10, z), vec3(0.51, 0.20, 0.34), 0.030, 4);
        }
    }
    if kind == 3 {
        for (y, a) in [(0.75, 0.10), (1.35, -0.16), (2.0, 0.05f32)] {
            board(m, vec3(-1.05, y - a, 0.34), vec3(1.05, y + a, 0.36), 0.19);
        }
    }
    for i in 0..11 {
        let z = if i % 2 == 0 { 1.0 } else { -1.0 } * m.r(0.9, 1.8);
        let x = m.r(1.0, 2.4) * if m.chance(0.5) { 1.0 } else { -1.0 };
        let size = m.r(0.12, 0.40);
        fallen_stone(m, vec3(x, 0.0, z), size);
    }
    let sheets = [m.sheet(twigs(IVY)), m.sheet(twigs(DRY))];
    for i in 0..6 {
        let x = m.r(1.5, 2.2) * if i % 2 == 0 { 1.0 } else { -1.0 };
        let z = if i % 3 == 0 { -1.0 } else { 1.0 };
        let long = m.r(0.9, 2.6).min(top(x) * 0.9);
        ivy(
            m,
            sheets[(i % 3 == 2) as usize],
            vec3(x, top(x) - 0.05, z * 0.50),
            Vec3::Z * z,
            long,
        );
    }
}

fn wall(m: &mut Maker) {
    let kind = (m.variant - 1) % 4;
    let s = m.r(0.0, 60.0);
    let top = move |x: f32| {
        let n = noise(vec3(x * 0.55, s, 0.0)) * 2.2 + noise(vec3(x * 1.7, s, 4.0)) * 1.1;
        match kind {
            2 => 0.35 + n * 0.55,
            3 => 1.0 + n * 0.6 + smooth(-1.0, 2.6, x) * 3.0,
            _ => 2.3 + n * 0.9,
        }
    };
    let hole = |x: f32, y: f32| kind == 1 && x.abs() < 0.62 && y > 1.15 && y < 2.55;
    m.paint(Stone, 0x4c484e);
    // Its core, seen through the joints.
    for i in 0..12 {
        let x = -2.75 + i as f32 * 0.5;
        let h = (top(x).min(top(x - 0.25)).min(top(x + 0.25)) - 0.45).max(0.1);
        if hole(x, 1.8) || hole(x - 0.25, 1.8) || hole(x + 0.25, 1.8) {
            m.cube(vec3(x, 0.45, 0.0), vec3(0.5, 1.3, 0.66));
        } else {
            m.cube(vec3(x, h * 0.5 - 0.1, 0.0), vec3(0.5, h + 0.2, 0.66));
        }
    }
    m.stone_like(Some(weathered()));
    courses(m, 3.0, &top, &hole);
    if kind == 1 {
        for (y, w, h) in [(1.10, 1.7, 0.22), (2.66, 1.8, 0.30)] {
            stone_paint(m);
            hewn(m, vec3(0.0, y, 0.0), vec3(w, h, 1.12), 0.04, 4);
        }
    }
    for i in 0..13 {
        let z = if i % 2 == 0 { 1.0 } else { -1.0 } * m.r(0.65, 1.7);
        let (x, size) = (m.r(-2.8, 2.8), m.r(0.14, 0.46));
        fallen_stone(m, vec3(x, 0.0, z), size);
    }
    let sheets = [
        m.sheet(twigs(IVY)),
        m.sheet(twigs(if m.variant % 2 == 0 { ORANGE } else { DRY })),
    ];
    for i in 0..9 {
        let sheet = sheets[(i % 3 == 2) as usize];
        let x = m.r(-2.7, 2.7);
        let z = if i % 2 == 0 { 1.0 } else { -1.0 };
        let long = m.r(0.8, 3.0).min(top(x) * 0.9);
        if !hole(x, 2.0) {
            ivy(
                m,
                sheet,
                vec3(x, top(x) - 0.05, z * 0.50),
                Vec3::Z * z,
                long,
            );
        }
    }
}

fn arch(m: &mut Maker) {
    m.stone_like(Some(weathered()));
    let (half, spring) = (1.75, 3.0);
    for s in [-1.0, 1.0f32] {
        // Piers.
        let mut y = -0.1;
        while y < spring {
            let h = m.r(0.30, 0.44).min(spring - y + 0.02);
            for (x, w) in [(half + 0.30, 0.62), (half + 0.95, 0.70)] {
                stone_paint(m);
                let deep = 1.15 + m.r(-0.04, 0.05);
                hewn(
                    m,
                    vec3(s * x, y + h * 0.5, 0.0),
                    vec3(w - 0.015, h - 0.015, deep),
                    0.045,
                    3,
                );
            }
            y += h;
        }
        // Slim columns with rings in front of them.
        for z in [-1.0, 1.0] {
            for x in [half + 0.10, half + 0.42] {
                m.paint(Stone, 0x9a9290);
                m.vary(0.06);
                m.lathe_at(
                    vec3(s * x, -0.05, z * 0.66),
                    &[
                        (0.0, 0.0),
                        (0.21, 0.0),
                        (0.21, 0.16),
                        (0.15, 0.20),
                        (0.17, 0.27),
                        (0.115, 0.34),
                        (0.105, 1.45),
                        (0.135, 1.48),
                        (0.135, 1.56),
                        (0.105, 1.59),
                        (0.10, 2.62),
                        (0.13, 2.67),
                        (0.12, 2.73),
                        (0.21, 2.98),
                        (0.21, 3.09),
                        (0.0, 3.09),
                    ],
                    14,
                );
            }
        }
        stone_paint(m);
        hewn(
            m,
            vec3(s * (half + 0.62), spring + 0.12, 0.0),
            vec3(1.42, 0.24, 1.55),
            0.035,
            4,
        );
        // Two arcs that meet in a point. In every other gate one has lost its top.
        let r = 2.0 * half + 0.2;
        let end = ((r - half) / r).acos();
        let count = 13;
        for i in 0..count {
            if m.variant % 2 == 0 && s < 0.0 && i > 8 {
                continue;
            }
            let a = (i as f32 + 0.5) / count as f32 * end;
            for (ring, deep, wide) in [(0.0, 1.02, 0.36), (0.36, 1.26, 0.30)] {
                // Each arc has its middle on the other side.
                let far = r + ring + wide * 0.5;
                let q = vec3(
                    s * (far * a.cos() - (r - half)),
                    spring + 0.24 + far * a.sin(),
                    0.0,
                );
                stone_paint(m);
                let long = (r + ring + wide) * end / count as f32;
                m.turned(q, Quat::from_rotation_z(s * a), |m| {
                    hewn(
                        m,
                        Vec3::ZERO,
                        vec3(wide - 0.012, long - 0.012, deep),
                        0.035,
                        3,
                    )
                });
            }
        }
        // What is left of the wall above.
        let mut y = spring + 0.26;
        while y < 7.2 {
            let h = m.r(0.30, 0.42);
            let mut x = 0.05;
            while x < half + 1.3 {
                let w = m.r(0.40, 0.75).min(half + 1.32 - x);
                let mid = vec2(x + w * 0.5, y + h * 0.5);
                let inside = vec2(mid.x + (r - half), mid.y - spring - 0.24).length() < r + 0.86;
                let limit = 5.2 + 2.1 * noise(vec3(s * mid.x * 0.9, m.variant as f32 * 7.0, 2.0))
                    - 0.35 * mid.x;
                if !inside && mid.y < limit && w > 0.15 {
                    stone_paint(m);
                    let deep = 1.0 + m.r(-0.05, 0.06);
                    hewn(
                        m,
                        vec3(s * mid.x, mid.y, 0.0),
                        vec3(w - 0.014, h - 0.014, deep),
                        0.045,
                        3,
                    );
                }
                x += w;
            }
            y += h;
        }
    }
    for i in 0..12 {
        let (x, z, size) = (
            if i % 2 == 0 { 1.0 } else { -1.0 } * m.r(1.7, 3.4),
            m.r(-1.9, 1.9),
            m.r(0.18, 0.5),
        );
        fallen_stone(m, vec3(x, 0.0, z), size);
    }
    let sheet = m.sheet(twigs(GOLD));
    for (x, y) in [(-2.5, 5.3), (2.3, 5.6), (2.8, 3.1), (-1.2, 6.0)] {
        for z in [-1.0, 1.0] {
            let long = m.r(0.9, 2.2);
            ivy(m, sheet, vec3(x, y, z * 0.58), Vec3::Z * z, long);
        }
    }
}

fn tower(m: &mut Maker) {
    let high = m.r(13.0, 17.0);
    let s = m.r(0.0, 60.0);
    let breach = m.r(0.0, TAU);
    let top = move |a: f32| {
        high + noise(vec3(a.cos() * 1.4, s, a.sin() * 1.4)) * 4.0
            - 3.4 * (0.5 + 0.5 * (a - breach).cos()).powi(3)
    };
    m.paint(Stone, 0x47434a);
    m.lathe(
        &[
            (0.0, -0.4),
            (3.05, -0.4),
            (2.85, high - 3.2),
            (0.0, high - 3.4),
        ],
        20,
    );
    m.stone_like(Some(weathered()));
    let mut y = -0.3;
    let mut row = 0;
    while y < high + 4.0 {
        let h = m.r(0.36, 0.50);
        let r = 3.35 - 0.30 * smooth(0.0, 3.0, y) + 0.32 * smooth(high - 1.9, high - 1.4, y);
        let count = 26;
        for i in 0..count {
            let a = (i as f32 + if row % 2 == 0 { 0.0 } else { 0.5 }) / count as f32 * TAU;
            let own = top(a) - y;
            if own < 0.0 || (own < 0.9 && m.chance(0.4)) {
                continue;
            }
            // Arrow slits.
            if row % 7 == 4 && i % 5 == 0 {
                continue;
            }
            stone_paint(m);
            let out = m.r(-0.03, 0.06);
            let w = r * TAU / count as f32;
            m.at(
                vec3(a.sin() * (r + out), y + h * 0.5, a.cos() * (r + out)),
                a.to_degrees(),
                |m| hewn(m, Vec3::ZERO, vec3(w + 0.02, h - 0.02, 0.55), 0.05, 2),
            );
        }
        y += h;
        row += 1;
    }
    // Stones that carry the crown.
    for (_, a) in ring(20) {
        stone_paint(m);
        m.at(
            vec3(a.sin() * 3.25, high - 2.1, a.cos() * 3.25),
            a.to_degrees(),
            |m| m.block(Vec3::ZERO, vec3(0.34, 0.55, 0.5), 0.05),
        );
    }
    for i in 0..18 {
        let (a, r, size) = (breach + m.r(-1.2, 1.2), m.r(3.6, 5.2), m.r(0.3, 0.9));
        fallen_stone(m, polar(r, if i % 3 == 0 { a + 3.0 } else { a }), size);
    }
    // Ivy climbs from the ground on the side away from the breach, and hangs from the crown and the slits elsewhere.
    let sheets = [m.sheet(twigs(IVY)), m.sheet(twigs(DRY))];
    for i in 0..15 {
        let a = breach + PI + m.r(-1.1, 1.1);
        let out = polar(1.0, a);
        let up = m.r(1.6, 6.5) * (1.0 - 0.45 * (a - breach - PI).abs());
        ivy(
            m,
            sheets[(i % 5 == 4) as usize],
            out * (3.42 - 0.20 * smooth(0.0, 3.0, up)) + Vec3::Y * up,
            out,
            up.min(3.2),
        );
    }
    // Moss on the ledges that stand out, as flat cushions.
    for _ in 0..46 {
        let a = breach + PI + m.r(-1.9, 1.9);
        let y = m.r(0.4, high * 0.7);
        let c = m.pick(&[0x4c5a26, 0x5e6c2e, 0x3e4a22]);
        m.leaf_paint(c);
        let size = m.r(0.10, 0.30);
        m.lump(
            polar(3.30 - 0.22 * smooth(0.0, 3.0, y), a) + Vec3::Y * y,
            vec3(size, size * 0.35, size),
            1,
            0.35,
            false,
        );
    }
    for i in 0..14 {
        let sheet = sheets[(i % 3 == 0) as usize];
        let a = m.r(0.0, TAU);
        let out = polar(1.0, a);
        let (y, long) = (m.r(4.0, high - 1.0), m.r(1.5, 3.4));
        ivy(m, sheet, out * 3.38 + Vec3::Y * y, out, long);
    }
}

fn column(m: &mut Maker) {
    m.stone_like(Some(weathered()));
    let kind = (m.variant - 1) % 4;
    // Drums on top of each other, a little out of line, with a jagged end where it broke.
    let shaft = |m: &mut Maker, high: f32, broken: bool| {
        let count = (high / 0.62).round().max(1.0) as usize;
        let h = high / count as f32;
        for i in 0..count {
            let r = 0.41 - 0.05 * i as f32 * h / 5.0;
            m.paint(Stone, 0x949094);
            m.vary(0.10);
            let (x, z) = (m.r(-0.012, 0.012), m.r(-0.012, 0.012));
            let turn = m.r(0.0, 90.0);
            m.at(vec3(x, i as f32 * h, z), turn, |m| {
                m.lathe(
                    &[
                        (0.0, 0.0),
                        (r - 0.022, 0.0),
                        (r, 0.022),
                        (r, h * 0.5),
                        (r, h - 0.026),
                        (r - 0.022, h - 0.006),
                        (0.0, h - 0.006),
                    ],
                    22,
                )
            });
        }
        if broken {
            for (_, a) in ring(6) {
                stone_paint(m);
                let (k, tall) = (m.r(0.12, 0.22), m.r(0.08, 0.42));
                m.at(
                    polar(k, a) + Vec3::Y * (high + tall * 0.42),
                    a.to_degrees(),
                    |m| hewn(m, Vec3::ZERO, vec3(0.24, tall, 0.22), 0.05, 3),
                );
            }
        }
    };
    let foot = |m: &mut Maker| {
        stone_paint(m);
        hewn(m, vec3(0.0, 0.10, 0.0), vec3(1.25, 0.36, 1.25), 0.05, 4);
        m.paint(Stone, 0x9a9290);
        m.lathe_at(
            Vec3::Y * 0.27,
            &[
                (0.0, 0.0),
                (0.56, 0.0),
                (0.58, 0.07),
                (0.54, 0.14),
                (0.45, 0.18),
                (0.48, 0.24),
                (0.46, 0.30),
                (0.40, 0.33),
                (0.0, 0.33),
            ],
            24,
        );
    };
    match kind {
        3 => {
            for i in 0..3 {
                let (x, z, turn) = ((i as f32 - 1.0) * 1.9, m.r(-0.35, 0.35), m.r(-0.2, 0.2));
                m.turned(
                    vec3(x - 0.85, 0.34, z),
                    Quat::from_rotation_y(turn) * Quat::from_rotation_z(-PI / 2.0),
                    |m| shaft(m, 1.6, true),
                );
            }
        }
        _ => {
            foot(m);
            let high = [2.4, 4.6, 3.5][kind as usize];
            m.at(Vec3::Y * 0.58, 0.0, |m| shaft(m, high, kind != 1));
            if kind == 1 {
                m.paint(Stone, 0x9a9290);
                m.lathe_at(
                    Vec3::Y * 5.12,
                    &[
                        (0.0, 0.0),
                        (0.36, 0.0),
                        (0.42, 0.05),
                        (0.36, 0.10),
                        (0.40, 0.30),
                        (0.62, 0.52),
                        (0.0, 0.52),
                    ],
                    20,
                );
                hewn(m, vec3(0.0, 5.75, 0.0), vec3(1.25, 0.24, 1.25), 0.04, 4);
            }
        }
    }
    for i in 0..5 {
        let (r, size) = (m.r(0.8, 1.5), m.r(0.12, 0.34));
        fallen_stone(m, polar(r, i as f32 * 1.9), size);
    }
}

fn slabs(m: &mut Maker) {
    // Cut the square into pieces again and again, never quite in the middle.
    let mut todo = vec![(vec2(-2.0, -2.0), vec2(2.0, 2.0))];
    let mut done = vec![];
    while let Some((a, b)) = todo.pop() {
        let d = b - a;
        if d.max_element() < 1.45 || (d.max_element() < 2.3 && m.chance(0.45)) {
            done.push((a, b));
            continue;
        }
        let k = m.r(0.36, 0.64);
        if d.x > d.y {
            let x = a.x + d.x * k;
            todo.extend([(a, vec2(x, b.y)), (vec2(x, a.y), b)]);
        } else {
            let y = a.y + d.y * k;
            todo.extend([(a, vec2(b.x, y)), (vec2(a.x, y), b)]);
        }
    }
    m.paint(Stone, 0x6a5648);
    m.cube(vec3(0.0, -0.16, 0.0), vec3(4.0, 0.16, 4.0));
    m.stone_like(Some(paving()));
    for (a, b) in done {
        let (mid, d) = ((a + b) * 0.5, b - a);
        let c = m.pick(&[0xa8a29c, 0x9a9590, 0xb2aba2, 0xa09a92]);
        m.paint(Stone, c);
        m.vary(0.07);
        let tilt = if m.chance(0.22) { 0.045 } else { 0.012 };
        let q = Quat::from_euler(
            glam::EulerRot::YXZ,
            m.r(-0.012, 0.012),
            m.r(-tilt, tilt),
            m.r(-tilt, tilt),
        );
        let y = m.r(-0.030, 0.012);
        if d.min_element() > 0.9 && m.chance(0.45) {
            // Broken in two along a slanting line.
            let k = m.r(0.35, 0.65);
            let slant = m.r(-0.25, 0.25);
            let h = d * 0.5 - 0.012;
            let (l, r) = (
                -h.x + 2.0 * h.x * (k - slant),
                -h.x + 2.0 * h.x * (k + slant),
            );
            for (side, sink) in [(0, 0.0), (1, m.r(0.008, 0.045))] {
                let o = if side == 0 {
                    [
                        vec2(-h.x, -h.y),
                        vec2(l - 0.010, -h.y),
                        vec2(r - 0.010, h.y),
                        vec2(-h.x, h.y),
                    ]
                } else {
                    [
                        vec2(l + 0.010, -h.y),
                        vec2(h.x, -h.y),
                        vec2(h.x, h.y),
                        vec2(r + 0.010, h.y),
                    ]
                };
                m.vary(0.05);
                m.turned(
                    vec3(mid.x, y - 0.06 - sink, mid.y),
                    q * Quat::from_rotation_x(-PI / 2.0),
                    |m| m.plate(&o.map(|p| vec2(p.x, p.y)), Vec3::ZERO, 0.16),
                );
            }
        } else {
            m.turned(vec3(mid.x, y - 0.06, mid.y), q, |m| {
                hewn(
                    m,
                    Vec3::ZERO,
                    vec3(d.x - 0.028, 0.17, d.y - 0.028),
                    0.014,
                    6,
                )
            });
        }
    }
    let sheet = m.sheet(straw(0));
    for _ in 0..16 {
        let p = vec3(m.r(-1.95, 1.95), -0.02, m.r(-1.95, 1.95));
        tuft(m, sheet, p, 0.20, 0.26);
    }
    for _ in 0..9 {
        let (x, z, size) = (m.r(-1.9, 1.9), m.r(-1.9, 1.9), m.r(0.035, 0.10));
        fallen_stone(m, vec3(x, 0.015, z), size);
    }
}

/// What is left of a floor: large slabs that have sunk and shifted, with ground between them for grass to grow in.
fn strewn_slabs(m: &mut Maker) {
    m.stone_like(Some(paving()));
    let mut there: Vec<(Vec2, f32)> = vec![];
    for _ in 0..60 {
        let p = vec2(m.r(-2.4, 2.4), m.r(-2.4, 2.4));
        let d = vec2(m.r(1.1, 2.2), m.r(0.8, 1.4));
        let r = d.length() * 0.44;
        if there.len() > 6 || there.iter().any(|(q, s)| q.distance(p) < r + s) {
            continue;
        }
        there.push((p, r));
        m.paint(Stone, 0xa8a29c);
        let lean = if m.chance(0.3) { 0.07 } else { 0.02 };
        let q = Quat::from_euler(
            glam::EulerRot::YXZ,
            m.r(-0.22, 0.22) + if m.chance(0.4) { PI / 2.0 } else { 0.0 },
            m.r(-lean, lean),
            m.r(-lean, lean),
        );
        let y = m.r(-0.045, 0.02);
        m.turned(vec3(p.x, y, p.y), q, |m| {
            hewn(m, Vec3::ZERO, vec3(d.x, 0.17, d.y), 0.022, 6)
        });
    }
}

fn loose_slab(m: &mut Maker) {
    m.stone_like(Some(paving()));
    for i in 0..1 + m.variant % 2 {
        let c = m.pick(&[0x928f94, 0x86848a, 0x9a969a]);
        m.paint(Stone, c);
        m.vary(0.08);
        let (w, d) = (m.r(0.8, 1.5), m.r(0.6, 1.1));
        let q = Quat::from_euler(
            glam::EulerRot::YXZ,
            m.r(0.0, TAU),
            m.r(0.03, 0.22),
            m.r(-0.12, 0.12),
        );
        let p = vec3(i as f32 * 0.7, 0.07 + i as f32 * 0.09, i as f32 * 0.4);
        m.turned(p, q, |m| hewn(m, Vec3::ZERO, vec3(w, 0.13, d), 0.018, 5));
    }
    for _ in 0..7 {
        let (p, size) = (polar(m.r(0.5, 1.2), m.r(0.0, TAU)), m.r(0.05, 0.20));
        fallen_stone(m, p, size);
    }
    let sheet = m.sheet(straw(0));
    for _ in 0..9 {
        let p = polar(m.r(0.6, 1.1), m.r(0.0, TAU));
        tuft(m, sheet, p, 0.26, 0.40);
    }
}

/// Walls of large blocks as they look from far away: courses, a tone for each block, and dark runs of water.
fn far_masonry() -> Surface {
    once("far masonry".into(), || {
        let rows = 4;
        // Which block a place belongs to, and how near it is to a joint.
        let block = |p: Vec2| {
            let q = p + vec2(tiled(p, 20, 20, 121) - 0.5, tiled(p, 20, 20, 122) - 0.5) * 0.008;
            let y = q.y * rows as f32;
            let row = (y.floor() as i32).rem_euclid(rows);
            let x = q.x * 2.0 + 0.5 * (row % 2) as f32 + 0.22 * luck(row + 77);
            let (fx, fy) = (x - x.floor(), y - y.floor());
            let edge = (fx.min(1.0 - fx) * 0.5).min(fy.min(1.0 - fy) / rows as f32);
            (
                row * 17 + (x.floor() as i32).rem_euclid(2),
                smooth(0.016, 0.004, edge),
            )
        };
        let mut c = Canvas::new(1024, hex(0x5c5662));
        c.all(|p| {
            let (n, joint) = block(p);
            let small = tiled(p, 40, 40, 123) * 0.6 + tiled(p, 120, 120, 124) * 0.4;
            let mut o = mix(
                hex(0x4a4652),
                hex(0x7e7680),
                0.15 + 0.45 * luck(n * 13 + 5) + 0.40 * small,
            );
            o *= 1.0 - 0.28 * smooth(0.50, 0.80, tiled(p, 14, 2, 125));
            (o * (1.0 - 0.42 * joint), 1.0)
        });
        let mut f = Canvas::new(1024, vec3(0.5, 0.5, 0.94));
        let e = 1.0 / 1024.0;
        f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
            let high = |p: Vec2| {
                let (n, joint) = block(p);
                luck(n * 29 + 3) * 0.006 - joint * 0.010 + 0.003 * tiled(p, 60, 60, 126)
            };
            let slope = vec2(
                high(p - Vec2::X * e) - high(p + Vec2::X * e),
                high(p - Vec2::Y * e) - high(p + Vec2::Y * e),
            ) / (2.0 * e);
            let n = vec3(slope.x.clamp(-1.0, 1.0), -slope.y.clamp(-1.0, 1.0), 1.0).normalize();
            *o = [
                0.5 + 0.5 * n.x,
                0.5 + 0.5 * n.y,
                0.94,
                1.0 - 0.6 * block(p).1,
            ];
        });
        Surface {
            info: Info {
                about: "Far masonry".into(),
                tile: 1.0,
                normal_strength: 1.0,
                ..Default::default()
            },
            color: Some(c.picture()),
            fine: Some(f.picture()),
            extra: None,
            living: None,
        }
    })
}

/// Towers that carry smaller towers, with buttresses, windows and pointed roofs, some of them broken.
fn castle(m: &mut Maker) {
    m.stone_like(Some(far_masonry()));
    let stone = |m: &mut Maker, k: f32| {
        let c = mix(hex(0x46424e), hex(0x6c6470), k) * 255.0;
        m.paint(Stone, (c.x as u32) << 16 | (c.y as u32) << 8 | c.z as u32);
        m.vary(0.06);
    };
    for i in 0..26 {
        let far = (i as f32 / 26.0).sqrt();
        let a = i as f32 * 2.4;
        let (x, z) = (a.sin() * far * 25.0, a.cos() * far * 14.0);
        let high = (50.0 * (1.0 - far * 0.75) * m.r(0.65, 1.1)).max(9.0);
        let r = m.r(1.9, 3.6) * (1.25 - far * 0.4);
        let sides = if m.chance(0.5) { 8 } else { 6 };
        let light = m.r(0.2, 0.9);
        stone(m, light);
        let up = high * 0.70;
        m.lathe_at(
            vec3(x, -1.0, z),
            &[
                (0.0, 0.0),
                (r * 1.25, 0.0),
                (r * 1.05, high * 0.10),
                (r, high * 0.12),
                (r * 0.96, up * 0.62),
                (r * 1.10, up * 0.65),
                (r * 1.10, up * 0.69),
                (r * 0.90, up * 0.71),
                (r * 0.86, up),
                (r * 1.12, up * 1.04),
                (r * 1.12, up * 1.09),
                (0.0, up * 1.09),
            ],
            sides,
        );
        for (_, a) in ring(sides) {
            stone(m, light * 0.8);
            let p = vec3(x, 0.0, z) + polar(r * 1.06, a);
            m.cube(p + Vec3::Y * up * 0.32, vec3(0.55, up * 0.66, 0.55));
            m.cube(p + Vec3::Y * (up * 1.09 - 0.7), vec3(0.7, 1.4, 0.7));
            // Tall windows without light.
            m.plain = true;
            m.paint(Stone, 0x241f2c);
            for y in [0.45, 0.82] {
                let q = vec3(x, up * y, z) + polar(r * 0.93, a + PI / sides as f32);
                m.at(q, (a + PI / sides as f32).to_degrees(), |m| {
                    m.cube(Vec3::ZERO, vec3(0.45, up * 0.11, 0.5))
                });
            }
            m.plain = false;
        }
        if m.chance(0.7) {
            m.plain = true;
            stone(m, 0.05);
            let roof = high * m.r(0.26, 0.40);
            m.lathe_at(
                vec3(x, up * 1.09 - 1.0, z),
                &[
                    (r * 1.02, 0.0),
                    (r * 0.52, roof * 0.40),
                    (r * 0.12, roof * 0.86),
                    (0.0, roof),
                ],
                sides,
            );
            m.plain = false;
        } else {
            for (_, a) in ring(7) {
                stone(m, light);
                let h = m.r(0.5, 5.0);
                m.cube(
                    vec3(x, up * 1.09 - 1.0 + h * 0.5, z) + polar(r * 0.8, a),
                    vec3(1.1, h, 0.8),
                );
            }
        }
    }
    // Walls between them.
    for i in 0..16 {
        let a = i as f32 / 16.0 * TAU;
        let h = m.r(5.0, 10.0);
        stone(m, 0.5);
        m.at(
            vec3(a.sin() * 27.0, h * 0.5 - 1.0, a.cos() * 16.0),
            a.to_degrees(),
            |m| {
                m.cube(Vec3::ZERO, vec3(9.5, h, 2.0));
                for k in 0..6 {
                    m.cube(
                        vec3(k as f32 * 1.6 - 4.0, h * 0.5 + 0.4, 0.6),
                        vec3(0.9, 0.9, 0.8),
                    );
                }
            },
        );
    }
}

/// A wheel in the plane of x and y, with some spokes gone.
fn wheel(m: &mut Maker, r: f32, lost: usize) {
    m.paint(Walnut, 0x5c4636);
    let round: Vec<(Vec3, f32)> = (0..=22)
        .map(|i| {
            let a = i as f32 / 22.0 * TAU;
            (vec3(a.cos() * r, a.sin() * r, 0.0), 0.040)
        })
        .collect();
    m.tube(&round, 6);
    m.turned(Vec3::NEG_Z * 0.08, Quat::from_rotation_x(PI / 2.0), |m| {
        m.lathe(
            &[
                (0.0, 0.0),
                (0.075, 0.0),
                (0.085, 0.08),
                (0.075, 0.16),
                (0.0, 0.16),
            ],
            10,
        )
    });
    for (i, a) in ring(9) {
        if i < lost {
            continue;
        }
        m.vary(0.10);
        m.bar(Vec3::ZERO, vec3(a.cos() * r, a.sin() * r, 0.0), 0.017, 5);
    }
}
/// An old board from one point to another, greyed and split at its ends.
fn board(m: &mut Maker, a: Vec3, b: Vec3, wide: f32) {
    let c = m.pick(&[0x6a5644, 0x584839, 0x7a6754, 0x4e4136]);
    m.paint(Walnut, c);
    m.vary(0.12);
    m.beam(a, b, wide, 0.030);
    if m.chance(0.5) {
        let way = (b - a).normalize_or(Vec3::Y);
        let far = m.r(0.08, 0.22);
        m.beam(b - way * 0.02, b + way * far, wide * 0.35, 0.022);
    }
}
fn wreckage(m: &mut Maker) {
    match (m.variant - 1) % 3 {
        0 => {
            m.turned(
                vec3(-0.72, 0.36, 0.42),
                Quat::from_rotation_y(0.25) * Quat::from_rotation_x(-0.22),
                |m| wheel(m, 0.46, 2),
            );
            m.turned(
                vec3(0.95, 0.09, 0.72),
                Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-1.40),
                |m| wheel(m, 0.46, 4),
            );
            // The bed has broken down on one side.
            m.turned(
                vec3(0.0, 0.42, -0.05),
                Quat::from_rotation_z(-0.24) * Quat::from_rotation_y(0.10),
                |m| {
                    for i in 0..6 {
                        let z = i as f32 * 0.17 - 0.42;
                        let (from, to) = (m.r(-0.98, -0.86), m.r(0.70, 1.02));
                        board(m, vec3(from, 0.0, z), vec3(to, 0.0, z), 0.155);
                    }
                    for z in [-0.52, 0.52] {
                        board(m, vec3(-0.95, 0.20, z), vec3(0.72, 0.18, z), 0.20);
                        for x in [-0.8, 0.0, 0.6] {
                            board(m, vec3(x, -0.06, z), vec3(x, 0.34, z), 0.06);
                        }
                    }
                },
            );
            let shaft = vec3(-1.45, 0.12, 0.30);
            board(m, vec3(-0.6, 0.42, 0.25), shaft, 0.08);
            // Cloth that has sunk over it.
            let sheet = m.sheet(cloth(4));
            let s = m.r(0.0, 9.0);
            let (nu, nv) = (20, 22);
            let p = |i: usize, j: usize| {
                let (u, t) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let fold =
                    (u * 17.0 + t * 3.0 + s).sin() * 0.040 + (u * 6.0 + t * 7.0 + s).sin() * 0.050;
                // Over the edge it hangs straight down.
                let over = smooth(0.42, 0.62, t);
                // Between the side boards it sags down to the bed.
                let flat = (t / 0.5).min(1.0);
                let sag = (flat * PI).sin().max(0.0) * 0.26 * (0.7 + 0.3 * (u * 7.0 + s).sin());
                vec3(
                    -0.60 + 1.05 * u + fold * 0.5 + 0.10 * t,
                    0.86 - 0.26 * u - sag + fold * 0.7 * (1.0 - over) - over * 1.05 * (t - 0.42),
                    -0.60 + 1.20 * flat + fold * over + 0.07 * over,
                )
            };
            let n = |i: usize, j: usize| {
                (p((i + 1).min(nu), j) - p(i.max(1) - 1, j))
                    .cross(p(i, j.max(1) - 1) - p(i, (j + 1).min(nv)))
                    .normalize_or(Vec3::Y)
            };
            for j in 0..nv {
                for i in 0..nu {
                    let k = [(i, j + 1), (i + 1, j + 1), (i + 1, j), (i, j)];
                    let uv = |i: usize, j: usize| {
                        vec2(
                            0.05 + 0.24 * i as f32 / nu as f32,
                            0.12 + 0.86 * j as f32 / nv as f32,
                        )
                    };
                    m.card(
                        sheet,
                        k.map(|(i, j)| p(i, j)),
                        k.map(|(i, j)| n(i, j)),
                        uv(i, j),
                        uv(i + 1, j + 1),
                    );
                }
            }
        }
        1 => {
            for i in 0..7 {
                let x = i as f32 * 0.21 - 0.95 + m.r(-0.06, 0.06);
                let (high, out) = (m.r(1.1, 2.1), m.r(0.45, 0.85));
                let side = m.r(-0.35, 0.35);
                let wide = m.r(0.11, 0.17);
                board(m, vec3(x, -0.05, out), vec3(x + side, high, -0.10), wide);
            }
            for _ in 0..5 {
                let (a, r) = (m.r(-0.7, 0.7), m.r(0.5, 1.0));
                let at = vec3(m.r(-1.0, 1.0), 0.03, 0.9);
                board(m, at, at + vec3(a.cos() * r, 0.03, a.sin() * r * 0.5), 0.13);
            }
            // A barrel that has fallen apart: staves still in their hoop, others beside it.
            m.turned(vec3(0.95, 0.02, 0.55), Quat::from_rotation_z(0.10), |m| {
                for (i, a) in ring(12) {
                    if i % 5 == 3 {
                        continue;
                    }
                    let (out, high) = (polar(1.0, a), m.r(0.52, 0.86));
                    m.paint(Walnut, 0x5e4a38);
                    m.vary(0.12);
                    m.tube(
                        &[
                            (out * 0.26, 0.050),
                            (out * 0.31 + Vec3::Y * high * 0.5, 0.058),
                            (out * 0.28 + Vec3::Y * high, 0.048),
                        ],
                        5,
                    );
                }
                m.paint(Iron, 0x4a3c34);
                for y in [0.12, 0.50] {
                    let hoop: Vec<(Vec3, f32)> = (0..=16)
                        .map(|i| (polar(0.345, i as f32 / 16.0 * TAU) + Vec3::Y * y, 0.014))
                        .collect();
                    m.tube(&hoop, 5);
                }
            });
        }
        _ => {
            for (i, (x, z, k, whole)) in [
                (-0.75f32, 0.05f32, 1.0f32, true),
                (-0.25, 0.30, 0.72, true),
                (0.28, -0.02, 1.15, false),
                (0.72, 0.36, 0.60, true),
                (0.05, 0.78, 0.50, false),
            ]
            .into_iter()
            .enumerate()
            {
                let c = m.pick(&[0x9a5c40, 0x84503a, 0xa8765a, 0x7a6250]);
                m.paint(Plaster, c);
                let turn = if whole {
                    Quat::from_rotation_z(m.r(-0.07, 0.07))
                } else {
                    Quat::from_rotation_y(i as f32) * Quat::from_rotation_z(1.25)
                };
                let y = if whole { 0.0 } else { 0.20 * k };
                m.turned(vec3(x, y, z), turn, |m| {
                    m.lathe(
                        &[
                            (0.0, 0.0),
                            (0.13 * k, 0.0),
                            (0.24 * k, 0.16 * k),
                            (0.27 * k, 0.32 * k),
                            (0.21 * k, 0.48 * k),
                            (0.11 * k, 0.56 * k),
                            (0.10 * k, 0.62 * k),
                            (0.15 * k, 0.67 * k),
                            (0.12 * k, 0.67 * k),
                            (0.07 * k, 0.60 * k),
                            (0.0, 0.52 * k),
                        ],
                        18,
                    )
                });
            }
            for i in 0..16 {
                // Shards.
                m.paint(Plaster, 0x8e553c);
                m.vary(0.12);
                let at = vec3(m.r(-0.3, 0.9), 0.012, m.r(0.5, 1.15));
                let (a, r) = (i as f32 * 2.1, m.r(0.04, 0.10));
                let p = |k: f32, s: f32| {
                    at + vec3((a + k).cos() * r * s, 0.012 * s, (a + k).sin() * r * s)
                };
                m.face(&[p(0.0, 1.0), p(4.3, 0.8), p(2.1, 1.1)]);
            }
            for (x, z, s) in [(1.05, 0.0, 0.34), (-1.12, 0.35, 0.30), (-1.02, -0.12, 0.26)] {
                m.paint(Plaster, 0x8a7658);
                m.vary(0.08);
                m.lump(
                    vec3(x, s * 0.62, z),
                    vec3(s, s * 0.78, s * 0.8),
                    2,
                    0.16,
                    false,
                );
                m.lump(
                    vec3(x + 0.02, s * 1.42, z),
                    vec3(s * 0.22, s * 0.24, s * 0.22),
                    1,
                    0.2,
                    false,
                );
            }
        }
    }
}

fn heap(m: &mut Maker) {
    m.stone_like(Some(weathered()));
    for i in 0..30 {
        let r = (i as f32 / 30.0).sqrt() * 1.5;
        let (y, size) = (
            0.62 * (1.0 - r / 1.5).powf(0.8),
            m.r(0.22, 0.62) * (1.15 - r * 0.35),
        );
        let a = i as f32 * 2.4 + m.r(-0.3, 0.3);
        fallen_stone(m, polar(r, a) + Vec3::Y * y, size);
    }
    for _ in 0..4 {
        m.paint(Walnut, 0x5c4638);
        m.vary(0.15);
        let (a, k, up) = (m.r(0.0, TAU), m.r(1.0, 1.7), m.r(0.7, 1.3));
        m.beam(
            polar(k, a) + Vec3::Y * 0.05,
            polar(-0.4, a) + Vec3::Y * up,
            0.15,
            0.12,
        );
    }
    let sheet = m.sheet(straw(0));
    for _ in 0..14 {
        let p = polar(m.r(0.9, 1.7), m.r(0.0, TAU));
        tuft(m, sheet, p, 0.34, 0.55);
    }
}

/// Fallen straw and thin stems seen from above, ever sparser towards the edge, so that grass melts into the ground.
fn litter(kind: u32) -> Surface {
    once(format!("litter {kind}"), || {
        let ramp = [
            [0x8a6a52, 0xb09074, 0xd2b496],
            [0x927664, 0xb8a08c, 0xdac6b0],
            [0x865c4c, 0xac7c66, 0xcca088],
            [0x8a6a52, 0xb09074, 0xd2b496],
        ][kind as usize]
            .map(hex);
        let mut a = Canvas::new(1024, ramp[1]);
        a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
        for i in 0..1500 {
            let r = |k: i32| luck(i * 43 + k * 907 + kind as i32 * 50_021);
            let (turn, far) = (
                r(1) * TAU,
                0.46 * r(2).powf(0.72) * (0.80 + 0.20 * (r(1) * TAU * 3.0).sin()),
            );
            let place = Vec2::splat(0.5) + vec2(turn.cos(), turn.sin()) * far;
            let spin = r(3) * TAU;
            let (way, long) = (vec2(spin.cos(), spin.sin()), 0.012 + 0.034 * r(4));
            let (bow, wide) = ((r(5) - 0.5) * 0.5, 0.0009 + 0.0010 * r(6));
            let c = mix(
                mix(ramp[0], ramp[1], r(7) * 1.6),
                ramp[2],
                (r(8) * 1.5 - 0.7).max(0.0),
            );
            a.stamp(place - long, place + long, |p| {
                let d = p - place;
                let u = d.dot(way) / long;
                let v = d.dot(way.perp()) - bow * long * u * u;
                (
                    c * (1.0 - 0.25 * smooth(0.0, wide, v)),
                    smooth(0.0, 0.0009, wide * (1.0 - u * u).max(0.0).sqrt() - v.abs()),
                )
            });
        }
        leaf_surface("Fallen straw", a, [0.52, 0.44, 0.58], 0.10)
    })
}

/// Tall dry grass, a tuft in each quarter. 0 straw, 1 pale, 2 rust red, 3 mixed.
fn straw(kind: u32) -> Surface {
    once(format!("straw {kind}"), || {
        let ramps: &[[u32; 4]] = &[
            [0x7a5c48, 0xa8866a, 0xc9a98a, 0xe6ceb0],
            [0x84695a, 0xb49a86, 0xd4bea8, 0xf0e2d2],
            [0x7a5044, 0xa67460, 0xc89880, 0xe6c4ae],
        ];
        let mut a = Canvas::new(1024, hex(0x8e6a4a));
        a.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 0.0);
        for q in 0..4 {
            let low = vec2((q % 2) as f32, (q / 2) as f32) * 0.5;
            for i in 0..104 {
                let r = |k: i32| luck(i * 37 + k * 811 + q * 4001 + kind as i32 * 77_003);
                let ramp = ramps[if kind < 3 {
                    kind as usize
                } else {
                    (r(12) * 3.0) as usize % 3
                }]
                .map(hex);
                let back = i as f32 / 104.0;
                // Densest in the middle, and the feet stand on a bow, so that a tuft never ends in a straight edge.
                let side = (r(1) + r(13) - 1.0) * 1.25;
                let foot = low
                    + vec2(
                        0.25 + 0.15 * side,
                        0.499 - 0.030 * side * side - 0.022 * r(14),
                    );
                // Most blades are short, a few stand far above them.
                let high = 0.46 * (0.16 + 0.84 * r(2).powf(1.7)) * (1.0 - 0.30 * side.abs());
                let lean = (r(3) - 0.42) * 0.20 + side * 0.07;
                let wide = 0.0011 + 0.0012 * r(4);
                let own = 0.82 + 0.36 * r(6);
                let (dark, light) = (
                    mix(ramp[0], ramp[1], back) * own,
                    mix(ramp[2], ramp[3], back * 0.6 + 0.4 * r(5)) * own,
                );
                let head = r(2) > 0.55 && r(7) > 0.35;
                let reach = lean.abs() + 0.014;
                let (from, to) = (
                    vec2((foot.x - reach).max(low.x + 0.003), foot.y - high),
                    vec2((foot.x + reach).min(low.x + 0.497), foot.y),
                );
                a.stamp(from, to, |p| {
                    let t = (foot.y - p.y) / high;
                    let d = p.x - foot.x - lean * t * t;
                    let mut half = wide * (1.0 - t).max(0.0).powf(0.45) * (0.7 + 0.5 * t);
                    // An ear at the end, with little teeth.
                    if head && t > 0.80 {
                        half = 0.0046
                            * (1.0 - ((t - 0.90) / 0.10).powi(2)).max(0.0).sqrt()
                            * (0.65 + 0.35 * ((t * 260.0 + if d > 0.0 { 1.5 } else { 0.0 }).sin()));
                    }
                    let o = mix(dark, light, smooth(0.0, 0.85, t));
                    (
                        mix(o, dark, 0.55 * smooth(0.0, half.max(0.0004), d)),
                        smooth(0.0, 0.0010, half - d.abs()),
                    )
                });
            }
        }
        leaf_surface("Dry grass", a, [0.50, 0.42, 0.56], 0.10)
    })
}
fn tuft(m: &mut Maker, sheet: usize, p: Vec3, w: f32, h: f32) {
    let turn = m.r(0.0, TAU);
    let (w, h) = (w * m.r(0.85, 1.2), h * m.r(0.75, 1.2));
    let side = vec3(turn.cos(), 0.0, turn.sin()) * w;
    // All of it leans a little to the same side, as in a steady wind.
    let up = vec3(-turn.sin(), 0.0, turn.cos()) * h * m.r(-0.35, 0.35) + vec3(0.16, 1.0, 0.05) * h;
    let low = quarter(m);
    m.card(
        sheet,
        [p - side, p + side, p + side + up, p - side + up],
        [vec3(0.12, 1.0, 0.0).normalize(); 4],
        low,
        low + 0.5,
    );
}
fn grass(m: &mut Maker) {
    let kind = (m.variant - 1) % 4;
    let sheet = m.sheet(straw(kind));
    let floor = m.sheet(litter(kind));
    for i in 0..2 {
        let p = polar(0.30, i as f32 * 2.6 + m.r(-0.3, 0.3)) + Vec3::Y * (0.016 + i as f32 * 0.010);
        let (a, s) = (m.r(0.0, TAU), m.r(1.05, 1.35));
        let (u, v) = (
            vec3(a.cos(), 0.0, a.sin()) * s,
            vec3(a.sin(), 0.0, -a.cos()) * s,
        );
        m.card(
            floor,
            [p - u - v, p + u - v, p + u + v, p - u + v],
            [Vec3::Y; 4],
            Vec2::ZERO,
            Vec2::ONE,
        );
    }
    // High in the middle, low and thin at the edge, so that patches run into each other.
    for i in 0..30 {
        let far = ((i as f32 + 0.5) / 30.0).sqrt();
        let p = polar(1.05 * far, i as f32 * 2.4 + m.r(-0.4, 0.4)) - Vec3::Y * 0.02;
        let k = m.r(0.42, 1.0) * (1.05 - 0.45 * far * far);
        tuft(m, sheet, p, 0.22 + 0.16 * k, 0.86 * k);
    }
    for _ in 0..4 {
        m.leaf_paint(0x8e6a4a);
        let foot = polar(m.r(0.0, 0.5), m.r(0.0, TAU));
        let tip = foot + vec3(m.r(0.02, 0.10), m.r(0.2, 0.4), m.r(-0.05, 0.05));
        m.blade(foot, tip, 0.008);
    }
}

fn tree(m: &mut Maker) {
    let kind = (m.variant - 1) % 4;
    let high = m.r(2.0, 2.7);
    broadleaf(
        m,
        [GOLD, ORANGE, RED, DRY][kind as usize],
        bark(0x8a7468, 0.15),
        high,
        1.0,
        if kind == 3 { 2 } else { 7 },
    );
}

/// A tree of many thin boughs with single leaves. `c` are the colours of the leaves from the shade to the light, `high` is where it forks,
/// `broad` how far it reaches to the sides, and `leaves` how many sprays each twig has.
pub fn broadleaf(
    m: &mut Maker,
    c: &'static [u32],
    bark: Surface,
    high: f32,
    broad: f32,
    leaves: usize,
) {
    let sheet = m.sheet(twigs(c));
    let trunk = m.sheet(bark);
    let lean = vec3(m.r(-0.4, 0.4), 0.0, m.r(-0.4, 0.4));
    let fork = lean + Vec3::Y * high;
    m.bough(
        trunk,
        &[
            (vec3(0.0, -0.3, 0.0), 0.52 * broad),
            (vec3(0.0, 0.2, 0.0), 0.33 * broad),
            (lean * 0.3 + Vec3::Y * high * 0.55, 0.25 * broad),
            (fork, 0.23 * broad),
        ],
        11,
    );
    for (_, a) in ring(6) {
        let (a, far) = (a + m.r(-0.3, 0.3), m.r(0.7, 1.2));
        m.bough(
            trunk,
            &[
                (vec3(0.0, 0.45, 0.0), 0.17),
                (polar(0.45, a) + Vec3::Y * 0.10, 0.11),
                (polar(far, a) - Vec3::Y * 0.12, 0.03),
            ],
            6,
        );
    }
    let heart = fork + Vec3::Y * 2.0;
    for (i, a) in ring(9) {
        let a = a + m.r(-0.35, 0.35);
        let up = if i % 2 == 0 {
            m.r(1.1, 1.7)
        } else {
            m.r(2.2, 3.4)
        };
        let end =
            fork + polar(
                broad
                    * if i % 2 == 0 {
                        m.r(2.0, 2.8)
                    } else {
                        m.r(0.7, 1.6)
                    },
                a,
            ) + Vec3::Y * up;
        let bend = fork.lerp(end, 0.5) + vec3(m.r(-0.3, 0.3), m.r(0.0, 0.4), m.r(-0.3, 0.3));
        m.bough(
            trunk,
            &[(fork - Vec3::Y * 0.12, 0.15), (bend, 0.095), (end, 0.045)],
            7,
        );
        for k in 0..6 {
            let from = bend.lerp(end, k as f32 / 5.0);
            let way = ((from - heart) * 0.5
                + vec3(m.r(-1.0, 1.0), m.r(-0.15, 0.9), m.r(-1.0, 1.0)))
            .normalize_or(Vec3::Y);
            let far = from + way * m.r(0.7, 2.1) + Vec3::Y * 0.1;
            let sag = Vec3::Y * m.r(-0.06, 0.12);
            m.bough(
                trunk,
                &[
                    (from, 0.040),
                    (from.lerp(far, 0.55) + sag, 0.024),
                    (far, 0.010),
                ],
                4,
            );
            for (t, size) in [(0.42, 0.74), (0.74, 0.70), (1.0, 0.62)] {
                spray(m, sheet, from.lerp(far, t), way, heart, leaves, size);
            }
        }
    }
    // The crown closes into round masses: more leaves over its outside, thickest at the top.
    if leaves > 3 {
        for (i, a) in ring(7) {
            let up = if i % 3 == 0 { 3.1 } else { m.r(1.5, 2.5) };
            let middle =
                fork + polar(
                    broad * if i % 3 == 0 { 0.5 } else { m.r(1.5, 2.1) },
                    a + m.r(-0.3, 0.3),
                ) + Vec3::Y * up;
            let r = broad.max(0.7) * m.r(0.95, 1.25);
            for k in 0..26 {
                let y = 1.0 - 1.45 * (k as f32 + 0.5) / 26.0;
                let (b, s) = (
                    k as f32 * 2.4 + m.r(-0.3, 0.3),
                    (1.0 - y * y).max(0.0).sqrt(),
                );
                let d = vec3(b.cos() * s, y * 0.8, b.sin() * s);
                let far = r * m.r(0.72, 1.0);
                spray(m, sheet, middle + d * far, d, heart, 2, 0.66);
            }
        }
    }
    // Something solid for the shadow from afar, and leaves on the ground.
    for _ in 0..leaves * 13 {
        let c = m.pick(&c[2..]);
        m.leaf_paint(c);
        let p = polar(broad * m.r(0.4, 3.2), m.r(0.0, TAU)) + Vec3::Y * 0.02;
        let (turn, s) = (m.r(0.0, TAU), m.r(0.03, 0.055));
        let (u, v) = (
            vec3(turn.cos(), 0.1, turn.sin()) * s,
            vec3(-turn.sin(), 0.15, turn.cos()) * s * 0.6,
        );
        m.quad([p - u, p + v, p + u, p - v], [Vec3::Y; 4]);
    }
}

fn ember(m: &mut Maker) {
    let splinter = |m: &mut Maker, at: Vec3, long: f32, turn: Quat| {
        let n = 5;
        let c = m.pick(&[0xff7a1c, 0xff9a30, 0xffb850]);
        m.paint(Glowing, c);
        let p = |i: usize, y: f32, r: f32| {
            at + turn * (polar(r * long, i as f32 / n as f32 * TAU) + Vec3::Y * y * long)
        };
        for i in 0..n {
            m.face(&[p(i, 0.12, 0.17), p(i + 1, 0.12, 0.17), p(0, 1.0, 0.0)]);
            m.face(&[p(i + 1, 0.12, 0.17), p(i, 0.12, 0.17), p(0, -0.55, 0.0)]);
        }
    };
    splinter(m, Vec3::ZERO, 0.19, Quat::from_rotation_z(0.12));
    for (i, a) in ring(6) {
        let (y, r, long) = (m.r(-0.10, 0.16), m.r(0.12, 0.19), m.r(0.03, 0.06));
        let turn = Quat::from_euler(glam::EulerRot::YXZ, a, m.r(-0.6, 0.6), i as f32);
        splinter(m, polar(r, a) + Vec3::Y * y, long, turn);
    }
    m.lamp(Vec3::ZERO, 0xff8a30, 3.0, 3.0);
}

fn cloth(kind: u32) -> Surface {
    once(format!("banner {kind}"), || {
        let (base, sign) = [
            (0x7c1c22, 0xd8a850),
            (0xc9bba4, 0x7c1c22),
            (0x2c3c60, 0xc8ccd8),
            (0x24202a, 0xb0463a),
            (0x4e2220, 0x4a2422),
        ][kind as usize % 5];
        let (base, sign) = (hex(base), hex(sign));
        let mut a = Canvas::new(1024, base);
        a.change(Vec2::ZERO, Vec2::ONE, |p, o| {
            let x = (p.x - 0.5).abs();
            // Torn at the end and at the sides, with holes.
            let rag = 0.70
                + 0.26 * cloud(vec2(p.x * 7.0, 3.0), 5)
                + 0.05 * cloud(vec2(p.x * 34.0, 1.0), 6)
                - 0.22 * smooth(0.55, 0.9, cloud(vec2(p.x * 3.0, 9.0), 7));
            let side = 0.47 - 0.05 * cloud(vec2(p.y * 14.0, 2.0), 8) * smooth(0.2, 0.9, p.y);
            let hole = cloud(p * vec2(6.0, 8.0), 11) * 0.7 + cloud(p * vec2(24.0, 30.0), 12) * 0.3;
            let there = smooth(0.0, 0.004, rag - p.y)
                .min(smooth(0.0, 0.004, side - x))
                .min(smooth(0.0, 0.02, 0.80 - hole * smooth(0.25, 0.6, p.y)));
            let near = (rag - p.y)
                .min(side - x)
                .min((0.80 - hole * smooth(0.25, 0.6, p.y)) * 0.25);
            let d = vec2(x * 1.0, (p.y - 0.34) * 1.75).length();
            let rays = (((p.y - 0.34) * 1.75).atan2(p.x - 0.5) * 6.0).cos();
            let mark = smooth(0.004, 0.0, (d - 0.20).abs() - 0.012)
                .max(smooth(0.004, 0.0, d - 0.075))
                .max(smooth(
                    0.004,
                    0.0,
                    (d - 0.235 - 0.07 * rays.max(0.0).powi(6)).max(0.232 - d),
                ));
            let edge = smooth(0.004, 0.0, (x - 0.415).abs() - 0.006);
            let mut c = base
                * (0.80 + 0.35 * cloud(p * vec2(5.0, 9.0), 1))
                * (0.94 + 0.12 * cloud(p * 260.0, 2));
            c = mix(
                c,
                sign * (0.75 + 0.3 * cloud(p * 40.0, 4)),
                mark.max(edge) * smooth(0.15, 0.4, cloud(p * vec2(20.0, 30.0), 3)),
            );
            c = mix(c, c * 0.35, smooth(0.030, 0.004, near));
            *o = [c.x, c.y, c.z, there];
        });
        let toon = Toon {
            shade: [0.46, 0.38, 0.52],
            edge: 0.02,
            soft: 0.06,
            line: [0.02, 0.012, 0.014],
            line_width: 0.0,
            rim: 0.2,
            shine: 0.0,
            real: 0.7,
            threads: 700.0,
            ..Default::default()
        };
        let mut fine = Canvas::new(8, vec3(0.5, 0.5, 0.95));
        fine.change(Vec2::ZERO, Vec2::ONE, |_, p| p[3] = 1.0);
        Surface {
            info: Info {
                about: "Banner".into(),
                tile: 1.0,
                normal_strength: 0.0,
                cutout: true,
                toon: Some(toon),
                ..Default::default()
            },
            color: Some(a.picture()),
            fine: Some(fine.picture()),
            extra: None,
            living: None,
        }
    })
}
fn banner(m: &mut Maker) {
    m.paint(Walnut, 0x54403a);
    m.tube(
        &[
            (vec3(0.0, -0.3, 0.0), 0.055),
            (vec3(0.02, 2.2, 0.03), 0.048),
            (vec3(0.07, 4.4, 0.05), 0.040),
        ],
        9,
    );
    m.paint(Iron, 0x3c3a40);
    m.lathe_at(
        vec3(0.07, 4.38, 0.05),
        &[
            (0.0, 0.0),
            (0.06, 0.0),
            (0.07, 0.06),
            (0.035, 0.12),
            (0.055, 0.20),
            (0.012, 0.44),
            (0.0, 0.46),
        ],
        10,
    );
    m.bar(vec3(-0.68, 4.12, 0.10), vec3(0.80, 4.16, 0.10), 0.026, 8);
    let sheet = m.sheet(cloth((m.variant - 1) % 4));
    let s = m.r(0.0, 9.0);
    let (nu, nv) = (12, 22);
    let p = |i: usize, j: usize| {
        let (u, t) = (i as f32 / nu as f32, j as f32 / nv as f32);
        let wave = (u * 8.0 + t * 5.0 + s).sin() * 0.09 * t
            + (u * 5.0 - t * 7.0 + s).sin() * 0.06 * t
            + (u * 19.0 + s).sin() * 0.018;
        vec3(
            -0.62 + 1.36 * u + 0.05 * t,
            4.12 - 2.9 * t + 0.05 * t * t,
            0.12 + wave + 0.42 * t * t,
        )
    };
    let n = |i: usize, j: usize| {
        (p((i + 1).min(nu), j) - p(i.max(1) - 1, j))
            .cross(p(i, j.max(1) - 1) - p(i, (j + 1).min(nv)))
            .normalize_or(Vec3::Z)
    };
    for j in 0..nv {
        for i in 0..nu {
            let k = [(i, j + 1), (i + 1, j + 1), (i + 1, j), (i, j)];
            let uv = |i: usize, j: usize| vec2(i as f32 / nu as f32, j as f32 / nv as f32);
            m.card(
                sheet,
                k.map(|(i, j)| p(i, j)),
                k.map(|(i, j)| n(i, j)),
                uv(i, j),
                uv(i + 1, j + 1),
            );
        }
    }
    for i in 0..5 {
        let (r, size) = (m.r(0.15, 0.4), m.r(0.14, 0.30));
        fallen_stone(m, polar(r, i as f32 * 1.4), size);
    }
}
