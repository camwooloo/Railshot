//! Ready materials for basic shapes, with real roughness, metal and bumps. The engine paints their pictures itself when
//! a scene first needs one, so they take no room on disk. One of the same name in the project's `materials` folder wins.

use crate::surface::{Info, Surface};
use image::RgbaImage;
use std::sync::Arc;

const SIDE: usize = 1024;

/// One point of a material.
#[derive(Clone, Copy)]
struct Dot {
    /// As seen on a screen, 0 to 1.
    color: [f32; 3],
    /// 0 is the deepest gap, 1 the top.
    height: f32,
    rough: f32,
    metal: f32,
}

pub struct Ready {
    pub name: &'static str,
    pub about: &'static str,
    /// Metres that one picture covers, and metres from the deepest gap to the top.
    tile: f32,
    depth: f32,
    paint: fn(f32, f32) -> Dot,
}

pub const ALL: [Ready; 19] = [
    Ready { name: "concrete", about: "Cast concrete with small holes and stains", tile: 2.5, depth: 0.004, paint: concrete },
    Ready { name: "asphalt", about: "Road surface of tar and small stones", tile: 1.5, depth: 0.004, paint: asphalt },
    Ready { name: "oak_planks", about: "Polished oak floor", tile: 2.0, depth: 0.003, paint: oak_planks },
    Ready { name: "old_planks", about: "Grey, cracked boards that have seen many winters", tile: 1.6, depth: 0.008, paint: old_planks },
    Ready { name: "marble", about: "Polished white marble with grey veins", tile: 2.5, depth: 0.0002, paint: marble },
    Ready { name: "granite", about: "Polished speckled granite", tile: 1.0, depth: 0.0002, paint: granite },
    Ready { name: "glazed_tiles", about: "Shiny blue-green wall tiles with pale joints", tile: 0.8, depth: 0.003, paint: glazed_tiles },
    Ready { name: "leather", about: "Brown leather with fine creases", tile: 0.4, depth: 0.0012, paint: leather },
    Ready { name: "linen", about: "Woven natural cloth", tile: 0.25, depth: 0.0009, paint: linen },
    Ready { name: "sand", about: "Dry sand in ripples from the wind", tile: 2.5, depth: 0.03, paint: sand },
    Ready { name: "mud", about: "Wet mud with small puddles", tile: 2.5, depth: 0.035, paint: mud },
    Ready { name: "gravel", about: "Loose grey and brown pebbles", tile: 1.2, depth: 0.022, paint: gravel },
    Ready { name: "snow", about: "Fresh snow that glitters a little", tile: 3.0, depth: 0.03, paint: snow },
    Ready { name: "rusty_metal", about: "Painted iron plate that the rust eats away", tile: 2.0, depth: 0.003, paint: rusty_metal },
    Ready { name: "copper", about: "Hammered copper with a little green", tile: 1.0, depth: 0.004, paint: copper },
    Ready { name: "brushed_aluminium", about: "Pale metal with fine lines from brushing", tile: 0.6, depth: 0.00012, paint: brushed_aluminium },
    Ready { name: "diamond_plate", about: "Steel floor plate with raised lozenges", tile: 0.5, depth: 0.003, paint: diamond_plate },
    Ready { name: "carbon_fibre", about: "Woven black carbon under clear lacquer", tile: 0.12, depth: 0.0002, paint: carbon_fibre },
    Ready { name: "water", about: "Clear, shallow water with small waves that stand still. For rivers and ponds, on a flat box", tile: 5.0, depth: 0.05, paint: water },
];

pub fn find(name: &str) -> Option<&'static Ready> {
    ALL.iter().find(|r| r.name == name)
}

impl Ready {
    pub fn info(&self) -> Info {
        Info { about: self.about.into(), source: "Made by the engine".into(), tile: self.tile, ..Default::default() }
    }

    pub fn make(&self) -> Surface {
        self.make_at(SIDE)
    }

    fn make_at(&self, side: usize) -> Surface {
        let mut dots = vec![Dot { color: [0.0; 3], height: 0.0, rough: 0.0, metal: 0.0 }; side * side];
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
        let rows = side.div_ceil(workers);
        std::thread::scope(|s| {
            for (k, part) in dots.chunks_mut(rows * side).enumerate() {
                s.spawn(move || {
                    for (i, d) in part.iter_mut().enumerate() {
                        let (x, y) = (i % side, i / side + k * rows);
                        *d = (self.paint)((x as f32 + 0.5) / side as f32, (y as f32 + 0.5) / side as f32);
                    }
                });
            }
        });
        // It repeats, so beyond one edge comes the other.
        let height = |x: usize, y: usize| dots[(y % side) * side + x % side].height;
        let steep = self.depth / (2.0 * self.tile / side as f32);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let (mut color, mut fine, mut extra) = (Vec::with_capacity(side * side * 4), Vec::with_capacity(side * side * 4), Vec::new());
        for y in 0..side {
            for x in 0..side {
                let d = &dots[y * side + x];
                color.extend([byte(d.color[0]), byte(d.color[1]), byte(d.color[2]), 255]);
                let a = (height(x + side - 1, y) - height(x + 1, y)) * steep;
                let b = (height(x, y + 1) - height(x, y + side - 1)) * steep;
                let long = (a * a + b * b + 1.0).sqrt();
                // The gaps are dark as well as deep.
                fine.extend([byte(a / long * 0.5 + 0.5), byte(b / long * 0.5 + 0.5), byte(d.rough), byte(0.35 + 0.65 * d.height)]);
                extra.extend([0, 0, 0, byte(d.metal)]);
            }
        }
        let picture = |v: Vec<u8>| RgbaImage::from_raw(side as u32, side as u32, v).map(Arc::new);
        let metal = dots.iter().any(|d| d.metal > 0.0);
        Surface { info: self.info(), color: picture(color), fine: picture(fine), extra: if metal { picture(extra) } else { None }, shared: None, living: None }
    }
}

// Patterns that repeat after 1 in both directions.

fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}
fn soft(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
/// From 0 to 1 while `v` goes from `a` to `b`.
fn step(a: f32, b: f32, v: f32) -> f32 {
    soft(((v - a) / (b - a)).clamp(0.0, 1.0))
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| mix(a[k], b[k], t))
}
fn times(a: [f32; 3], f: f32) -> [f32; 3] {
    a.map(|c| c * f)
}
fn hex(v: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| ((v >> s) & 255) as f32 / 255.0)
}

/// Smooth chance, 0 to 1, with this many hills across and down.
fn hills(u: f32, v: f32, across: i32, down: i32, seed: u32) -> f32 {
    let (x, y) = (u * across as f32, v * down as f32);
    let (i, j) = (x.floor(), y.floor());
    let (a, b) = (soft(x - i), soft(y - j));
    let at = |dx: i32, dy: i32| chance((i as i32 + dx).rem_euclid(across), (j as i32 + dy).rem_euclid(down), seed);
    mix(mix(at(0, 0), at(1, 0), a), mix(at(0, 1), at(1, 1), a), b)
}
/// Hills with smaller hills on them.
fn rough(u: f32, v: f32, across: i32, down: i32, times: u32, seed: u32) -> f32 {
    let (mut sum, mut weight, mut all) = (0.0, 1.0, 0.0);
    for k in 0..times {
        sum += weight * hills(u, v, across << k, down << k, seed + k);
        all += weight;
        weight *= 0.5;
    }
    sum / all
}
/// Scattered cells: the distance to the nearest and to the second middle, in cells, and a chance for the nearest.
fn cells(u: f32, v: f32, n: i32, seed: u32) -> (f32, f32, f32) {
    let (x, y) = (u * n as f32, v * n as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut first, mut second, mut who) = (9.0f32, 9.0f32, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (a, b) = ((i + dx).rem_euclid(n), (j + dy).rem_euclid(n));
            let at = ((i + dx) as f32 + 0.1 + 0.8 * chance(a, b, seed), (j + dy) as f32 + 0.1 + 0.8 * chance(a, b, seed + 1));
            let d = ((at.0 - x).powi(2) + (at.1 - y).powi(2)).sqrt();
            if d < first {
                (second, first, who) = (first, d, chance(a, b, seed + 2));
            } else {
                second = second.min(d);
            }
        }
    }
    (first, second, who)
}
/// How near to the line where a wandering height crosses the middle. For veins and cracks.
fn vein(u: f32, v: f32, n: i32, thin: f32, seed: u32) -> f32 {
    let bent = rough(u, v, n, n, 5, seed) - 0.5;
    1.0 - step(0.0, thin, bent.abs())
}

fn concrete(u: f32, v: f32) -> Dot {
    let (broad, small) = (rough(u, v, 3, 3, 5, 1), rough(u, v, 40, 40, 4, 9));
    let (near, _, who) = cells(u, v, 34, 20);
    let hole = if who > 0.72 { 1.0 - step(0.05, 0.05 + 0.2 * who, near) } else { 0.0 };
    let crack = vein(u, v, 2, 0.006, 31) * step(0.5, 0.62, hills(u, v, 4, 4, 33));
    let tone = 0.50 + 0.16 * (broad - 0.5) + 0.10 * (small - 0.5) - 0.16 * hole - 0.18 * crack;
    Dot { color: [tone, tone * 0.985, tone * 0.95], height: (0.75 + 0.3 * (small - 0.5) - 0.7 * hole - 0.5 * crack).clamp(0.0, 1.0), rough: 0.72 + 0.16 * small + 0.08 * broad, metal: 0.0 }
}

fn asphalt(u: f32, v: f32) -> Dot {
    let (near, next, who) = cells(u, v, 90, 1);
    let stone = step(0.02, 0.3, next - near) * step(0.1, 0.4, who);
    let (broad, small) = (rough(u, v, 3, 3, 4, 5), rough(u, v, 120, 120, 2, 8));
    let grey = mix(0.13, 0.22 + 0.16 * who * who, stone) + 0.05 * (broad - 0.5) + 0.05 * (small - 0.5);
    Dot { color: [grey, grey * 0.99, grey * 0.97], height: (0.25 + 0.6 * stone * (0.6 + 0.4 * who) + 0.15 * small).min(1.0), rough: mix(0.78, 0.88, stone) + 0.1 * (broad - 0.5), metal: 0.0 }
}

/// Boards that run along u: which one, how far from its edge (in parts of its width), and how far from its end in the same measure.
fn boards(u: f32, v: f32, rows: i32, long: f32, seed: u32) -> (i32, f32, f32) {
    let y = v * rows as f32;
    let row = (y.floor() as i32).clamp(0, rows - 1);
    let side = (y - row as f32).min(1.0 - (y - row as f32));
    let end = (u + chance(row, 0, seed)).fract();
    (row, side, end.min(1.0 - end) * long)
}
/// The grain of wood, 0 to 1, different in each board.
fn grain(u: f32, v: f32, row: i32, seed: u32) -> (f32, f32) {
    let shift = chance(row, 7, seed);
    let along = (u + shift).fract();
    let bend = rough(along, v, 3, 12, 3, seed + row as u32 * 13);
    let rings = ((v * 46.0 + bend * 9.0) * std::f32::consts::TAU * 0.5).sin() * 0.5 + 0.5;
    (rings, rough(along, v, 6, 220, 3, seed + 90 + row as u32))
}

fn oak_planks(u: f32, v: f32) -> Dot {
    let (row, side, end) = boards(u, v, 12, 12.0, 3);
    let gap = step(0.012, 0.05, side.min(end));
    let (rings, lines) = grain(u, v, row, 5);
    let own = chance(row, 3, 4);
    let wood = blend(hex(0x8c7052), hex(0xb39878), 0.25 + 0.45 * rings * (0.5 + 0.5 * lines) + 0.3 * lines);
    let color = times(wood, (0.82 + 0.26 * own) * mix(0.25, 1.0, gap));
    Dot { color, height: gap * (0.9 + 0.1 * lines), rough: mix(0.9, 0.30 + 0.16 * lines + 0.06 * own, gap), metal: 0.0 }
}

fn old_planks(u: f32, v: f32) -> Dot {
    let (row, side, end) = boards(u, v, 8, 13.0, 11);
    let wave = 0.02 * rough(u, v, 9, 8, 3, 15);
    let gap = step(0.02 + wave, 0.075 + wave, side.min(end));
    let (rings, lines) = grain(u, v, row, 17);
    let split = step(0.60, 0.72, rough((u + chance(row, 1, 2)).fract(), v, 2, 90, 2, 40 + row as u32));
    let own = chance(row, 9, 6);
    let wood = blend(hex(0x6a6058), hex(0xa79c8e), 0.5 * lines + 0.3 * rings + 0.2 * own);
    let stain = rough(u, v, 4, 4, 4, 60);
    let color = times(blend(wood, hex(0x5d4a38), 0.5 * step(0.5, 0.8, stain)), mix(0.22, 1.0, gap) * mix(1.0, 0.4, split));
    Dot { color, height: gap * (0.55 + 0.45 * lines) * mix(1.0, 0.3, split), rough: 0.86 + 0.1 * lines, metal: 0.0 }
}

fn marble(u: f32, v: f32) -> Dot {
    let cloud = rough(u, v, 2, 2, 5, 1);
    let bent = ((u + 0.16 * (rough(u, v, 3, 3, 4, 7) - 0.5)).rem_euclid(1.0), (v + 0.16 * (rough(u, v, 3, 3, 4, 17) - 0.5)).rem_euclid(1.0));
    let strong = vein(bent.0, bent.1, 2, 0.035, 23) * step(0.3, 0.7, hills(u, v, 3, 3, 27));
    let thin = vein(bent.0, bent.1, 4, 0.012, 41) * step(0.4, 0.7, hills(u, v, 5, 5, 47));
    let base = blend(hex(0xe2dfd9), hex(0xf6f4ef), cloud);
    let color = blend(base, hex(0x77787d), (0.62 * strong + 0.4 * thin).min(0.8));
    Dot { color, height: 1.0 - 0.3 * strong, rough: 0.10 + 0.05 * cloud + 0.08 * strong, metal: 0.0 }
}

fn granite(u: f32, v: f32) -> Dot {
    let (_, _, big) = cells(u, v, 70, 3);
    let (_, _, small) = cells(u, v, 150, 9);
    let pick = 0.6 * big + 0.4 * small;
    let base = if pick < 0.3 { hex(0x2b2a2c) } else if pick < 0.52 { hex(0x8a8482) } else if pick < 0.8 { hex(0xb7a79d) } else { hex(0xdcd6cf) };
    let tone = 0.9 + 0.2 * (rough(u, v, 4, 4, 3, 30) - 0.5);
    Dot { color: times(base, tone), height: 0.9 + 0.1 * small, rough: 0.14 + 0.10 * big, metal: 0.0 }
}

fn glazed_tiles(u: f32, v: f32) -> Dot {
    let n = 8.0;
    let (x, y) = (u * n, v * n);
    let edge = |t: f32| (t - t.floor()).min(1.0 - (t - t.floor()));
    let near = edge(x).min(edge(y));
    let tile = step(0.022, 0.05, near);
    let dome = step(0.03, 0.16, near);
    let own = chance(x as i32, y as i32, 5);
    let run = rough(u, v, 14, 14, 3, 8);
    let glaze = blend(hex(0x2b5f62), hex(0x4f918c), 0.45 * own + 0.55 * run);
    // The glaze is thinner at the edges, so the clay shines through.
    let color = blend(hex(0xc9c2b4), blend(hex(0x8fb9a8), glaze, dome), tile);
    Dot { color: times(color, 0.95 + 0.1 * own), height: tile * (0.55 + 0.38 * dome + 0.07 * run), rough: mix(0.85, 0.07 + 0.05 * run, tile), metal: 0.0 }
}

fn leather(u: f32, v: f32) -> Dot {
    let (bend_u, bend_v) = ((u + 0.01 * hills(u, v, 30, 30, 3)).rem_euclid(1.0), (v + 0.01 * hills(u, v, 30, 30, 4)).rem_euclid(1.0));
    let (near, next, who) = cells(bend_u, bend_v, 75, 7);
    let bump = step(0.0, 0.28, next - near);
    let fold = vein(u, v, 3, 0.02, 12) * step(0.4, 0.7, hills(u, v, 4, 4, 15));
    let worn = rough(u, v, 3, 3, 5, 19);
    let base = blend(hex(0x42291d), hex(0x775040), 0.25 + 0.5 * worn + 0.15 * who);
    Dot { color: times(base, 0.68 + 0.32 * bump - 0.15 * fold), height: (0.25 + 0.7 * bump * (0.8 + 0.2 * who) - 0.3 * fold).max(0.0), rough: mix(0.62, 0.40, bump) + 0.16 * (worn - 0.5), metal: 0.0 }
}

/// Threads that go over and under each other: the height, and how far along across or down they lie on top.
fn weave(u: f32, v: f32, n: f32, over: i32) -> (f32, bool, i32) {
    let (x, y) = (u * n, v * n);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let across = (i + j).rem_euclid(over * 2) < over;
    let (along, side) = if across { (x, y) } else { (y, x) };
    let round = (std::f32::consts::PI * (side - side.floor())).sin();
    // Where it goes under the next one it dives.
    let run = (along + if across { j as f32 } else { i as f32 }).rem_euclid(over as f32) / over as f32;
    let hump = (std::f32::consts::PI * run).sin();
    (round.sqrt() * (0.45 + 0.55 * hump.max(0.0).sqrt()), across, if across { j } else { i })
}

fn linen(u: f32, v: f32) -> Dot {
    let n = 96;
    let (high, across, who) = weave(u, v, n as f32, 1);
    let own = chance(who.rem_euclid(n), across as i32, 3);
    let hair = if across { rough(u, v, 60, 500, 2, 5) } else { rough(u, v, 500, 60, 2, 6) };
    let base = blend(hex(0xa8987c), hex(0xd9ccb2), 0.5 * own + 0.5 * hair);
    Dot { color: times(base, 0.5 + 0.5 * high), height: high * (0.85 + 0.15 * own), rough: 0.9, metal: 0.0 }
}

fn sand(u: f32, v: f32) -> Dot {
    let bend = rough(u, v, 3, 3, 4, 2);
    let t = (v * 14.0 + 2.6 * bend).fract();
    // Gentle towards the wind, steep behind.
    let ripple = if t < 0.72 { soft(t / 0.72) } else { 1.0 - soft((t - 0.72) / 0.28) };
    let (corn, lump) = (chance((u * SIDE as f32) as i32, (v * SIDE as f32) as i32, 9), rough(u, v, 60, 60, 3, 12));
    let base = blend(hex(0xa98f6c), hex(0xd6c1a0), 0.25 + 0.4 * ripple + 0.35 * corn);
    Dot { color: times(base, 0.92 + 0.12 * lump), height: 0.12 + 0.76 * ripple * (0.6 + 0.4 * bend) + 0.06 * lump + 0.02 * corn, rough: 0.92, metal: 0.0 }
}

fn mud(u: f32, v: f32) -> Dot {
    let high = rough(u, v, 4, 4, 6, 3);
    let lump = rough(u, v, 26, 26, 4, 14);
    let land = 0.72 * high + 0.28 * lump;
    let wet = 1.0 - step(0.40, 0.47, land);
    let base = blend(hex(0x352a21), hex(0x655341), step(0.35, 0.75, land));
    Dot { color: times(base, mix(1.0, 0.62, wet)), height: land.max(0.42), rough: mix(0.62 - 0.25 * (1.0 - step(0.45, 0.6, land)), 0.05, wet), metal: 0.0 }
}

fn gravel(u: f32, v: f32) -> Dot {
    // Large ones lie on top of small ones.
    let (near, next, who) = cells(u, v, 26, 2);
    let (near2, next2, who2) = cells(u, v, 58, 22);
    let stone = |near: f32, next: f32| (1.0 - (near * 1.25).powi(2)).max(0.0).sqrt() * step(0.0, 0.22, next - near);
    let (big, small) = (stone(near, next) * step(0.25, 0.3, who), stone(near2, next2));
    let on_top = big * 0.95 > small * 0.5;
    let (high, who) = if on_top { (0.15 + 0.85 * big, who) } else { (0.5 * small, who2) };
    let kind = if who < 0.45 { hex(0x8b8a88) } else if who < 0.7 { hex(0x6f6a66) } else if who < 0.88 { hex(0x9a8164) } else { hex(0xbdb7ac) };
    let fleck = rough(u, v, 90, 90, 3, 31);
    Dot { color: times(kind, (0.82 + 0.3 * (fleck - 0.5) + 0.25 * (who * 7.0).fract()) * (0.35 + 0.65 * step(0.0, 0.5, high))), height: high, rough: 0.68 + 0.2 * fleck, metal: 0.0 }
}

fn snow(u: f32, v: f32) -> Dot {
    let (drift, lump) = (rough(u, v, 3, 3, 4, 4), rough(u, v, 40, 40, 4, 8));
    let corn = chance((u * SIDE as f32) as i32, (v * SIDE as f32) as i32, 2);
    let base = blend(hex(0xd9e4f0), hex(0xfbfcfd), 0.35 + 0.65 * (0.6 * drift + 0.4 * lump));
    // A few flakes lie flat and flash.
    Dot { color: base, height: 0.72 * drift + 0.24 * lump + 0.04 * corn, rough: if corn > 0.985 { 0.12 } else { 0.55 + 0.25 * lump }, metal: 0.0 }
}

fn water(u: f32, v: f32) -> Dot {
    // Waves that cross each other, each drawn out a little along the water.
    let (a, b) = (rough(u, v, 7, 12, 3, 91), rough(u, v, 12, 7, 3, 92));
    let crest = 1.0 - (a - b).abs() * 3.2;
    let deep = hills(u, v, 4, 4, 93);
    let light = step(0.82, 1.0, crest) * 0.35;
    Dot { color: blend(blend(hex(0x1c5a66), hex(0x2f8288), deep), hex(0x9fd8d2), light), height: 0.5 + (crest - 0.5) * 0.3 + deep * 0.2, rough: 0.07 + light * 0.2, metal: 0.0 }
}

fn rusty_metal(u: f32, v: f32) -> Dot {
    let (broad, small) = (rough(u, v, 4, 4, 6, 6), rough(u, v, 50, 50, 4, 16));
    let eaten = 0.8 * broad + 0.2 * small;
    let rust = step(0.50, 0.535, eaten);
    let bare = step(0.478, 0.49, eaten) * (1.0 - rust);
    let paint = times(blend(hex(0x4e6a70), hex(0x6c8b8f), broad), 0.94 + 0.12 * small);
    let red = blend(hex(0x45271a), hex(0x91573a), small * 0.75 + 0.25 * step(0.53, 0.62, eaten));
    let color = blend(blend(paint, hex(0x8b8783), bare), red, rust);
    // Paint stands proud, rust swells again further in.
    Dot { color, height: mix(0.85, 0.25 + 0.75 * small * step(0.50, 0.66, eaten), rust) - 0.2 * bare, rough: mix(0.42, 0.92, rust), metal: bare * 0.9 }
}

fn copper(u: f32, v: f32) -> Dot {
    let (near, _, who) = cells(u, v, 16, 5);
    let dent = (near * 1.15).min(1.0).powi(2);
    let (age, small) = (rough(u, v, 4, 4, 6, 8), rough(u, v, 60, 60, 3, 18));
    let green = 0.9 * step(0.50, 0.66, 0.7 * age + 0.2 * small + 0.1 * dent);
    let metal = blend(hex(0xd98a62), hex(0xf2b08a), 0.5 * who + 0.5 * small);
    let color = blend(blend(metal, hex(0x8a4a34), 0.55 * step(0.45, 0.65, age)), hex(0x74988a), green);
    Dot { color, height: 0.3 + 0.6 * dent + 0.1 * green * small, rough: mix(0.20 + 0.14 * age + 0.06 * small, 0.85, green), metal: 1.0 - green }
}

fn brushed_aluminium(u: f32, v: f32) -> Dot {
    let lines = 0.6 * hills(u, v, 5, 512, 3) + 0.4 * hills(u, v, 12, 340, 4);
    let broad = rough(u, v, 3, 3, 3, 9);
    let tone = 0.80 + 0.10 * (lines - 0.5) + 0.03 * (broad - 0.5);
    Dot { color: [tone, tone * 1.003, tone * 1.01], height: lines, rough: 0.27 + 0.16 * lines + 0.05 * broad, metal: 1.0 }
}

fn diamond_plate(u: f32, v: f32) -> Dot {
    let n = 8.0;
    let (x, y) = (u * n, v * n);
    let other = (x.floor() as i32 + y.floor() as i32).rem_euclid(2) == 0;
    let (a, b) = (x.fract() - 0.5, y.fract() - 0.5);
    // Every second one is turned the other way.
    let (a, b) = if other { ((a + b) * 0.707, (a - b) * 0.707) } else { ((a - b) * 0.707, (a + b) * 0.707) };
    let bump = 1.0 - step(0.55, 1.0, (a / 0.46).abs().powf(1.5) + (b / 0.15).abs().powf(1.5));
    let (worn, small) = (rough(u, v, 3, 3, 5, 4), rough(u, v, 90, 90, 3, 14));
    let tone = 0.50 + 0.14 * bump + 0.10 * (worn - 0.5) + 0.05 * (small - 0.5);
    Dot { color: [tone, tone * 0.995, tone * 0.985], height: 0.1 + 0.85 * bump + 0.03 * small, rough: mix(0.46, 0.27, bump) + 0.16 * (worn - 0.5), metal: 1.0 }
}

fn carbon_fibre(u: f32, v: f32) -> Dot {
    let n = 24;
    let (high, across, _) = weave(u, v, n as f32, 2);
    let hair = if across { hills(u, v, 24, 480, 5) } else { hills(u, v, 480, 24, 6) };
    // Threads that run the other way catch the light differently.
    let tone = (if across { 0.155 } else { 0.085 }) * (0.55 + 0.45 * high) + 0.035 * hair;
    Dot { color: [tone, tone * 1.01, tone * 1.04], height: 0.5 + 0.5 * high, rough: 0.09 + 0.05 * hair, metal: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ready_material_can_be_made_and_repeats() {
        for r in &ALL {
            assert_eq!(crate::assets::plain_name(r.name), Ok(r.name), "{}", r.name);
            assert!(crate::scene::Material::ALL.iter().all(|m| m.label() != r.name), "{} is also a built-in one", r.name);
            let s = r.make_at(128);
            let color = s.color.unwrap();
            let light: Vec<f32> = color.pixels().map(|p| p.0[1] as f32).collect();
            let mean = light.iter().sum::<f32>() / light.len() as f32;
            assert!((8.0..250.0).contains(&mean), "{} is {mean}", r.name);
            assert!(light.iter().any(|l| (l - mean).abs() > 3.0), "{} is one flat colour", r.name);
            // Neighbours at the edge differ no more than at a quarter of the way.
            let jump = |at: f32, turned: bool| {
                let one = |x: f32, t: f32| if turned { (r.paint)(t, x) } else { (r.paint)(x, t) }.height;
                (0..200).map(|k| k as f32 / 200.0 + 0.0031).map(|t| (one((at + 0.00002).rem_euclid(1.0), t) - one((at - 0.00002).rem_euclid(1.0), t)).abs()).sum::<f32>() / 200.0
            };
            for turned in [false, true] {
                let (edge, inside) = (jump(0.0, turned), jump(0.25, turned));
                assert!(edge < inside * 1.5 + 0.05, "{} has a seam: {edge} instead of {inside}", r.name);
            }
        }
    }
}
