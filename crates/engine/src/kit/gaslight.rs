//! A city of brick and brass by gas light, for games with lanes: houses whose roofs can be reached, streets, an iron railway on stilts,
//! and everything that two teams fight over. Warm copper belongs to the first team, cool mint to the second.

use super::*;
use super::puppet::Gait;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block { name: "tenement", theme: "gaslight", about: "Brick town house, 12 m wide and 9.6 m deep, with a shop, a bar, a stoop or a garage below and a fire escape behind that leads up to the roof. Variants change brick, height and what is below", make: tenement },
    Block { name: "picture-house", theme: "gaslight", about: "Cinema with a canopy full of lights and a tall glowing sign, 16 m wide. A landmark", make: picture_house },
    Block { name: "deco-tower", theme: "gaslight", about: "Stepped tower of the thirties with lit windows and a glowing crown, 50 to 70 m, for the background", make: deco_tower },
    Block { name: "lane-street", theme: "gaslight", about: "Cobbled street with tram rails and a glowing line in the colour of its lane, 12 x 12 m, runs along Z. Put them end to end. Variants: amber, violet, blue, green", make: lane_street },
    Block { name: "side-street", theme: "gaslight", about: "Cobbled street without rails, 12 x 12 m, for crossings and courts", make: side_street },
    Block { name: "walkway", theme: "gaslight", about: "Pavement of large slabs with a curb on both sides, 12 m long and 3 m wide, runs along X", make: walkway },
    Block { name: "broad-steps", theme: "gaslight", about: "Stone stairs, 12 m wide, that climb 1.2 m over 3.6 m towards -Z, with low walls at the sides", make: broad_steps },
    Block { name: "iron-viaduct", theme: "gaslight", about: "Elevated railway on riveted legs, 12 m long, runs along X. One can walk on top, 6 m up, and under it", make: viaduct },
    Block { name: "viaduct-stairs", theme: "gaslight", about: "Iron stairs up to the iron-viaduct, 6 m high. They climb towards -Z and end at its edge", make: viaduct_stairs },
    Block { name: "foot-bridge", theme: "gaslight", about: "Covered iron bridge between two houses, 12 m long, runs along X. Its floor is 0.4 m above its lowest iron, so give its place a height of 6.4 to join roofs", make: foot_bridge },
    Block { name: "town-garden", theme: "gaslight", about: "Round flower bed with a tree, four benches and two lanterns, 10 m wide, for squares. Variants 1 and 2 by the colour of the leaves, 3 and 4 a single tree in an iron grate for pavements, 2 m", make: town_garden },
    Block { name: "gas-lamp", theme: "gaslight", about: "Old street lamp with two glass lanterns, 4.6 m", make: gas_lamp },
    Block { name: "saloon-car", theme: "gaslight", about: "Round old car of the forties, 4.8 m, good to hide behind", make: saloon_car },
    Block { name: "news-stand", theme: "gaslight", about: "Green kiosk with papers, 2.6 m wide, lit inside", make: news_stand },
    Block { name: "steam-pipes", theme: "gaslight", about: "Brass pipes with valves and gauges out of the ground, 3 m wide. Cover for alleys", make: steam_pipes },
    Block { name: "curio-shop", theme: "gaslight", about: "Crooked little shop with a striped roof, lanterns and strange goods. For the script market. Variants: copper, mint", make: curio_shop },
    Block { name: "watch-lamp", theme: "gaslight", about: "Brass tower with a burning lens, 8 m, for the script tower. Variants: copper, mint", make: watch_lamp },
    Block { name: "lamp-keeper", theme: "gaslight", about: "Giant hooded figure of stone with a lantern, 12 m, for the script tower. Variants: copper, mint", make: lamp_keeper },
    Block { name: "hearth", theme: "gaslight", about: "The heart of a base: a burning crystal between brass rings, 12 m, for the script tower with core. Variants: copper, mint", make: hearth },
    Block { name: "coat-runner", theme: "gaslight", about: "A coat and a hat with nobody in them, floating, 1.7 m. Troops that shoot, for the script lanes. Variants: copper, mint, blue, red", make: coat_runner },
    Block { name: "coat-bruiser", theme: "gaslight", about: "A wide floating coat with iron fists, 2.1 m. Troops that go ahead, for the script lanes. Variants: copper, mint, blue, red", make: coat_bruiser },
    Block { name: "coat-mender", theme: "gaslight", about: "A floating cloak with a lantern, 1.8 m. Heals its troop, for the script lanes. Variants: copper, mint, blue, red", make: coat_mender },
    Block { name: "gutter-golem", theme: "gaslight", about: "Creature of bricks, pipes and a street lamp, 2 m. For the script camp", make: gutter_golem },
    Block { name: "boiler-giant", theme: "gaslight", about: "Walking boiler with a furnace for a mouth, 5 m. For the script camp, as the great one in the middle", make: boiler_giant },
    Block { name: "boon-ring", theme: "gaslight", about: "Round brass plate with a ring of light that holds a boon, 3 m wide. For the script boon", make: boon_ring },
];

const BRICK: [(u32, u32); 6] = [(0x7c4236, 0xb9a88e), (0x5d3a3c, 0x9c9286), (0x94694a, 0xc9b998), (0x6b4a3a, 0xa9987c), (0x4f4a55, 0x9a948e), (0x8a4f3a, 0xbcae98)];
const LIT: [u32; 4] = [0x5e3d20, 0x6e4c2c, 0x4a3019, 0x6c5439];
const BRASS: u32 = 0xa9803f;
const DARK_IRON: u32 = 0x26282d;

struct Team {
    metal: u32,
    cloth: u32,
    trim: u32,
    glow: u32,
}
const TEAMS: [Team; 2] = [
    Team { metal: 0xb06a3a, cloth: 0x6e3326, trim: 0xd9a04e, glow: 0xff8a2a },
    Team { metal: 0x5f8c84, cloth: 0x23505a, trim: 0xa8cfc0, glow: 0x2af0c0 },
];
fn team(m: &Maker) -> &'static Team {
    &TEAMS[(m.variant as usize - 1) % 2]
}
/// Coats in clear colours, which are told apart from far above.
const BRIGHT: [Team; 2] = [
    Team { metal: 0xe8d8a8, cloth: 0x2f74d8, trim: 0xe0c070, glow: 0x50b8ff },
    Team { metal: 0xe8c8a0, cloth: 0xd03a2c, trim: 0xd8b070, glow: 0xff7040 },
];
fn coat(m: &Maker) -> &'static Team {
    match (m.variant as usize - 1) % 4 {
        v @ 0..2 => &TEAMS[v],
        v => &BRIGHT[v - 2],
    }
}

/// A pane with its frame, sill and lintel, set into a wall that looks along Z.
fn window(m: &mut Maker, at: Vec3, w: f32, h: f32, lit: f32, trim: u32, arch: bool) {
    m.at(at, 0.0, |m| {
        let on = m.chance(lit);
        let c = m.pick(&LIT);
        m.paint(if on { Glowing } else { Ceramic }, if on { c } else { 0x18222a });
        if on {
            m.vary(0.2);
        }
        m.block(vec3(0.0, 0.0, 0.0), vec3(w, h, 0.05), 0.0);
        // Curtains or a blind, seen against the light.
        match m.r(0.0, 3.0) as u32 {
            0 => {
                m.paint(Plaster, 0x6a5444);
                m.vary(0.2);
                for s in [-1.0, 1.0] {
                    m.block(vec3(s * w * 0.38, 0.0, 0.035), vec3(w * 0.22, h, 0.02), 0.0);
                }
            }
            1 => {
                m.paint(Plaster, 0x9a8c70);
                m.vary(0.15);
                let low = m.r(0.2, 0.6);
                m.block(vec3(0.0, h * (0.5 - low * 0.5), 0.035), vec3(w, h * low, 0.02), 0.0);
            }
            _ => {}
        }
        m.paint(Walnut, 0x2c2622);
        for s in [-1.0, 1.0] {
            m.block(vec3(s * (w * 0.5 + 0.03), 0.0, 0.06), vec3(0.08, h + 0.12, 0.12), 0.0);
            m.block(vec3(0.0, s * (h * 0.5 + 0.03), 0.06), vec3(w + 0.1, 0.08, 0.12), 0.0);
        }
        m.block(vec3(0.0, 0.0, 0.07), vec3(w, 0.07, 0.09), 0.0);
        m.block(vec3(0.0, h * 0.25, 0.05), vec3(0.04, h * 0.5, 0.06), 0.0);
        m.paint(Stone, trim);
        m.vary(0.06);
        m.cube(vec3(0.0, -h * 0.5 - 0.11, 0.12), vec3(w + 0.44, 0.14, 0.32));
        for s in [-1.0, 1.0] {
            m.block(vec3(s * (w * 0.5 + 0.02), -h * 0.5 - 0.24, 0.09), vec3(0.14, 0.14, 0.18), 0.0);
        }
        if arch {
            for i in 0..7 {
                let a = (i as f32 - 3.0) * 0.21;
                let long = if i == 3 { 0.46 } else { 0.32 };
                m.turned(vec3(a.sin() * (w * 0.5 + 0.55), h * 0.5 - 0.62 * w + a.cos() * (w * 0.5 + 0.62), 0.08), Quat::from_rotation_z(-a), |m| m.block(Vec3::ZERO, vec3(w * 0.205, long, 0.2), 0.012));
            }
        } else {
            m.cube(vec3(0.0, h * 0.5 + 0.18, 0.08), vec3(w + 0.4, 0.26, 0.2));
            m.cube(vec3(0.0, h * 0.5 + 0.20, 0.11), vec3(0.24, 0.36, 0.24));
        }
    });
}

/// The ledge at the top of a house on one side, with brackets and a row of teeth.
fn cornice(m: &mut Maker, w: f32, y: f32, z: f32, trim: u32) {
    m.paint(Stone, trim);
    m.cube(vec3(0.0, y + 0.28, z + 0.30), vec3(w + 0.1, 0.16, 0.72));
    m.cube(vec3(0.0, y + 0.13, z + 0.20), vec3(w + 0.05, 0.16, 0.48));
    m.cube(vec3(0.0, y - 0.62, z + 0.06), vec3(w, 0.14, 0.18));
    let n = (w / 1.0) as usize;
    for i in 0..n {
        let x = ((i as f32 + 0.5) / n as f32 - 0.5) * w;
        m.cube(vec3(x, y - 0.2, z + 0.16), vec3(0.2, 0.5, 0.34));
        m.block(vec3(x, y - 0.42, z + 0.10), vec3(0.15, 0.2, 0.2), 0.0);
    }
    for i in 0..n * 3 {
        m.block(vec3(((i as f32 + 0.5) / (n * 3) as f32 - 0.5) * w, y + 0.0, z + 0.13), vec3(0.14, 0.12, 0.2), 0.0);
    }
}

/// A board with a golden frame and a few shapes that could be words.
fn board(m: &mut Maker, w: f32, h: f32, ground: u32, ink: u32, shines: bool) {
    m.paint(Walnut, ground);
    m.cube(Vec3::ZERO, vec3(w, h, 0.12));
    m.paint(Gold, BRASS);
    for s in [-1.0, 1.0] {
        m.block(vec3(0.0, s * (h * 0.5 - 0.05), 0.07), vec3(w - 0.06, 0.05, 0.05), 0.0);
        m.block(vec3(s * (w * 0.5 - 0.05), 0.0, 0.07), vec3(0.05, h - 0.06, 0.05), 0.0);
    }
    m.paint(if shines { Glowing } else { Gold }, ink);
    let cell = h * 0.46;
    let n = ((w - 0.4) / (cell * 0.95)) as usize;
    for i in 0..n {
        if n > 5 && i == n / 2 {
            continue;
        }
        let x = ((i as f32 + 0.5) / n as f32 - 0.5) * (w - 0.5);
        let t = cell * 0.17;
        let upright = m.pick(&[-0.3, 0.0, 0.3f32]);
        m.block(vec3(x + upright * cell, 0.0, 0.08), vec3(t, cell, 0.04), 0.0);
        for y in [-0.42, 0.0, 0.42f32] {
            if m.chance(0.6) {
                m.block(vec3(x, y * cell, 0.08), vec3(cell * 0.66, t, 0.04), 0.0);
            }
        }
        if m.chance(0.5) {
            m.block(vec3(x - upright * cell + 0.3 * cell * (upright == 0.0) as u32 as f32, cell * 0.2, 0.08), vec3(t, cell * 0.5, 0.04), 0.0);
        }
    }
}

fn door(m: &mut Maker, at: Vec3, w: f32, h: f32, color: u32) {
    m.at(at, 0.0, |m| {
        m.paint(Walnut, color);
        m.cube(vec3(0.0, h * 0.5, 0.0), vec3(w, h, 0.1));
        for s in [-1.0, 1.0] {
            m.vary(0.08);
            m.cube(vec3(s * w * 0.23, h * 0.24, 0.06), vec3(w * 0.34, h * 0.32, 0.05));
            m.paint(Glowing, 0x8a5e30);
            m.block(vec3(s * w * 0.23, h * 0.68, 0.055), vec3(w * 0.32, h * 0.42, 0.02), 0.0);
            m.paint(Walnut, color);
        }
        m.paint(Gold, BRASS);
        m.lump(vec3(w * 0.06, h * 0.46, 0.1), Vec3::splat(0.045), 1, 0.0, false);
        m.block(vec3(0.0, 0.12, 0.06), vec3(w * 0.9, 0.2, 0.02), 0.0);
    });
}

fn awning(m: &mut Maker, w: f32, at: Vec3, a: u32, b: u32) {
    let n = (w / 0.5) as usize;
    for i in 0..n {
        m.paint(Plaster, if i % 2 == 0 { a } else { b });
        let x = at.x + ((i as f32 + 0.5) / n as f32 - 0.5) * w;
        m.turned(vec3(x, at.y, at.z + 0.62), Quat::from_rotation_x(0.55), |m| m.block(Vec3::ZERO, vec3(w / n as f32, 0.04, 1.45), 0.0));
        m.lathe_at(vec3(x, at.y - 0.56, at.z + 1.24), &[(0.0, 0.0), (0.15, 0.03), (w / n as f32 * 0.5, 0.2), (0.0, 0.22)], 8);
    }
    m.paint(Iron, DARK_IRON);
    for s in [-1.0, 1.0] {
        m.bar(at + vec3(s * w * 0.48, -0.5, 0.0), at + vec3(s * w * 0.48, -0.36, 1.2), 0.022, 5);
    }
}

/// An iron railing between two points, with thin bars.
fn railing(m: &mut Maker, a: Vec3, b: Vec3, high: f32, apart: f32) {
    m.paint(Iron, DARK_IRON);
    let up = Vec3::Y * high;
    m.beam(a + up, b + up, 0.05, 0.05);
    m.beam(a + up * 0.12, b + up * 0.12, 0.03, 0.03);
    let n = (a.distance(b) / apart).round().max(1.0) as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        let t = if i % 6 == 0 || i == n { 0.04 } else { 0.02 };
        m.block(p + up * 0.5, vec3(t, high, t), 0.0);
    }
}

/// Stairs and platforms of iron at the back of a house: every floor leads to the next, and the last one to the roof.
fn fire_escape(m: &mut Maker, back: f32, levels: &[f32]) {
    let (inner, outer) = (back - 0.55, back - 1.65);
    let (end, turn) = (3.5, 2.5);
    for (k, w) in levels.windows(2).enumerate() {
        let (low, high) = (w[0], w[1]);
        m.paint(Iron, 0x33363c);
        // The platform with its landings, as a grate.
        m.block(vec3(0.0, high - 0.05, inner), vec3(end * 2.0, 0.1, 1.1), 0.0);
        for s in [-1.0, 1.0] {
            m.block(vec3(s * (end + turn) * 0.5, high - 0.05, outer), vec3(end - turn, 0.1, 1.1), 0.0);
            m.paint(Iron, DARK_IRON);
            m.beam(vec3(s * (end - 0.1), high - 0.1, back), vec3(s * (end - 0.1), high - 0.1, back - 2.2), 0.08, 0.14);
            m.beam(vec3(s * (end - 0.1), high - 1.1, back), vec3(s * (end - 0.1), high - 0.14, back - 1.5), 0.06, 0.06);
            m.paint(Iron, 0x33363c);
        }
        for i in 0..14 {
            m.block(vec3((i as f32 - 6.5) * 0.52, high + 0.006, inner), vec3(0.05, 0.02, 1.06), 0.0);
        }
        // The flight, always on the outside and from the left to the right.
        let rise = high - low;
        let n = (rise / 0.2).round() as usize;
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            m.block(vec3(-turn + t * turn * 2.0, low + rise * (i + 1) as f32 / n as f32 - 0.03, outer), vec3(turn * 2.0 / n as f32 + 0.06, 0.06, 1.0), 0.0);
        }
        for s in [-1.0, 1.0] {
            let z = outer + s * 0.52;
            m.paint(Iron, DARK_IRON);
            m.beam(vec3(-turn, low + 0.02, z), vec3(turn, high - 0.06, z), 0.05, 0.22);
            if s < 0.0 {
                m.beam(vec3(-turn, low + 1.0, z), vec3(turn, high + 0.95, z), 0.05, 0.05);
                for i in 0..=5 {
                    let t = i as f32 / 5.0;
                    m.block(vec3(-turn + t * turn * 2.0, low + rise * t + 0.45, z), vec3(0.03, 1.05, 0.03), 0.0);
                }
            }
        }
        // Around the landings. The roof's own edge ends the last one.
        let z = back - 2.16;
        railing(m, vec3(turn, high, z), vec3(end, high, z), 1.0, 0.25);
        railing(m, vec3(end - 0.02, high, z), vec3(end - 0.02, high, back), 1.0, 0.25);
        railing(m, vec3(-end + 0.02, high, z), vec3(-end + 0.02, high, back), 1.0, 0.25);
        if k + 2 < levels.len() {
            railing(m, vec3(-end, high, z), vec3(-turn, high, z), 1.0, 0.25);
        } else {
            railing(m, vec3(-end, high, z), vec3(-turn, high, z), 1.0, 0.25);
            railing(m, vec3(-turn, high, back - 1.1), vec3(turn - 0.1, high, back - 1.1), 1.0, 0.25);
        }
    }
    m.paint(Iron, DARK_IRON);
    for s in [-1.0, 1.0] {
        m.bar(vec3(s * (end - 0.05), 0.0, back - 2.12), vec3(s * (end - 0.05), levels[levels.len() - 1], back - 2.12), 0.05, 7);
    }
}

fn water_tank(m: &mut Maker, at: Vec3) {
    m.at(at, 0.0, |m| {
        m.paint(Iron, 0x3a3230);
        for (_, a) in ring(4) {
            let p = polar(1.15, a + PI * 0.25);
            m.beam(p * 1.12, p + Vec3::Y * 2.2, 0.13, 0.13);
            let q = polar(1.15, a + PI * 0.75);
            m.bar(p * 1.1 + Vec3::Y * 0.2, q + Vec3::Y * 1.9, 0.025, 5);
            m.bar(q * 1.1 + Vec3::Y * 0.2, p + Vec3::Y * 1.9, 0.025, 5);
        }
        m.cube(vec3(0.0, 2.24, 0.0), vec3(2.3, 0.14, 2.3));
        for (i, a) in ring(22) {
            m.paint(Walnut, 0x5e4431);
            m.vary(0.16);
            let p = polar(1.26, a);
            m.turned(p + Vec3::Y * 3.45, Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.365, 2.3 + (i % 3) as f32 * 0.02, 0.07), 0.012));
        }
        m.paint(Iron, 0x2c2a2c);
        for y in [2.55, 3.1, 3.7, 4.3] {
            m.lathe_at(Vec3::Y * y, &[(1.28, 0.0), (1.325, 0.0), (1.325, 0.06), (1.28, 0.06)], 24);
        }
        m.paint(RoofTiles, 0x3c3a40);
        m.lathe_at(Vec3::Y * 4.58, &[(0.0, -0.02), (1.46, -0.02), (1.46, 0.06), (0.14, 0.95), (0.0, 1.0)], 24);
        m.paint(Gold, BRASS);
        m.lathe_at(Vec3::Y * 5.5, &[(0.0, 0.0), (0.12, 0.03), (0.05, 0.14), (0.09, 0.24), (0.0, 0.42)], 10);
    });
}

fn chimney(m: &mut Maker, at: Vec3, high: f32, brick: u32) {
    m.paint(Bricks, brick);
    m.block(at + Vec3::Y * high * 0.5, vec3(1.3, high, 0.75), 0.01);
    m.paint(Stone, 0x8a8074);
    m.cube(at + Vec3::Y * (high + 0.06), vec3(1.5, 0.16, 0.95));
    for s in [-0.36, 0.0, 0.36] {
        m.paint(Ceramic, 0x8a4e34);
        m.vary(0.12);
        m.lathe_at(at + vec3(s, high + 0.13, 0.0), &[(0.0, 0.0), (0.14, 0.0), (0.11, 0.4), (0.14, 0.46), (0.14, 0.52), (0.08, 0.52), (0.08, 0.2), (0.0, 0.2)], 10);
    }
}

/// The glass front of a shop, between two pillars.
fn shop_front(m: &mut Maker, w: f32, g: f32, z: f32, wood: u32, accent: u32, bar: bool) {
    m.paint(Walnut, wood);
    m.cube(vec3(0.0, g - 0.42, z + 0.18), vec3(w, 0.66, 0.36));
    m.cube(vec3(0.0, 0.28, z + 0.12), vec3(w - 0.3, 0.56, 0.24));
    for x in [-0.5, -0.17, 0.17, 0.5f32] {
        m.cube(vec3(x * (w - 0.36), g * 0.5 - 0.2, z + 0.16), vec3(0.34, g - 0.5, 0.34));
        m.cube(vec3(x * (w - 0.36), g - 0.86, z + 0.2), vec3(0.46, 0.18, 0.44));
    }
    let bay = (w - 0.36) * 0.33;
    for (i, x) in [-1.0, 0.0, 1.0f32].into_iter().enumerate() {
        if i == 1 {
            door(m, vec3(0.0, 0.06, z - 0.02), 1.7, 2.45, wood);
            m.paint(Glowing, 0x9a6a34);
            m.block(vec3(0.0, 2.72, z + 0.03), vec3(1.7, 0.36, 0.04), 0.0);
            continue;
        }
        m.paint(Glowing, if bar { 0x7c3a2a } else { 0x9a7038 });
        m.block(vec3(x * bay, 1.62, z + 0.01), vec3(bay - 0.3, 2.05, 0.04), 0.0);
        // What is for sale, dark before the light.
        for k in 0..11 {
            let px = x * bay + ((k as f32 + 0.5) / 11.0 - 0.5) * (bay - 0.5);
            let c = m.pick(&[0x3a2a22, 0x4a3628, 0x2a3436, 0x5a3a26, 0x40283a]);
            m.paint(Ceramic, c);
            let (r, h) = (m.r(0.06, 0.12), m.r(0.16, 0.5));
            m.lathe_at(vec3(px, 0.62 + (k % 2) as f32 * 0.72, z + 0.1), &[(0.0, 0.0), (r, 0.0), (r * 1.1, h * 0.5), (r * 0.4, h * 0.7), (r * 0.45, h), (0.0, h)], 8);
        }
        m.paint(Walnut, wood);
        m.block(vec3(x * bay, 1.30, z + 0.1), vec3(bay - 0.3, 0.05, 0.2), 0.0);
        m.block(vec3(x * bay, 2.15, z + 0.06), vec3(bay - 0.3, 0.06, 0.08), 0.0);
        m.block(vec3(x * bay, 1.62, z + 0.06), vec3(0.05, 2.0, 0.08), 0.0);
    }
    m.at(vec3(0.0, g - 0.40, z + 0.40), 0.0, |m| board(m, w * 0.62, 0.56, if bar { 0x1c1a1e } else { wood }, accent, bar));
    for x in [-0.42, 0.42] {
        m.paint(Iron, DARK_IRON);
        m.tube(&[(vec3(x * w, g - 0.2, z + 0.3), 0.025), (vec3(x * w, g + 0.14, z + 0.5), 0.025), (vec3(x * w, g + 0.1, z + 0.85), 0.025), (vec3(x * w, g - 0.08, z + 0.9), 0.025)], 6);
        m.lathe_at(vec3(x * w, g - 0.26, z + 0.9), &[(0.2, 0.0), (0.06, 0.16), (0.0, 0.2)], 12);
        m.paint(Glowing, 0xffc070);
        m.lump(vec3(x * w, g - 0.25, z + 0.9), Vec3::splat(0.07), 1, 0.0, false);
    }
    m.lamp(vec3(0.0, g - 0.5, z + 1.5), if bar { accent } else { 0xffc070 }, 7.0, 9.0);
}

/// An old advertisement painted on a wall that looks towards +Z: a few large shapes, faded, with the bricks still to be seen.
fn mural(m: &mut Maker, at: Vec3, size: Vec2, kind: usize) {
    let (ground, ink, third) = [(0x2f5a58, 0xd8c49a, 0xc0603a), (0x8a3a2c, 0xe0cfa4, 0x2c4a58), (0xc2a566, 0x3a3034, 0x9a3a2e), (0x2c3c5c, 0xd9c08a, 0xb9803a)][kind % 4];
    let (w, h) = (size.x, size.y);
    let flat = |m: &mut Maker, c: u32, p: Vec2, s: Vec2, up: f32, turn: f32| {
        m.paint(Bricks, c);
        m.vary(0.06);
        m.turned(at + p.extend(0.012 + up * 0.008), Quat::from_rotation_z(turn), |m| m.block(Vec3::ZERO, vec3(s.x, s.y, 0.03), 0.0));
    };
    let disc = |m: &mut Maker, c: u32, p: Vec2, r: f32, up: f32| {
        m.paint(Bricks, c);
        let round: Vec<Vec2> = (0..28).map(|i| Vec2::from_angle(i as f32 / 28.0 * TAU) * r).collect();
        m.plate(&round, at + p.extend(0.012 + up * 0.008), 0.03);
    };
    flat(m, ground, Vec2::ZERO, size, 0.0, 0.0);
    for s in [-1.0, 1.0] {
        flat(m, ink, vec2(0.0, s * (h * 0.5 - 0.3)), vec2(w - 0.4, 0.12), 1.0, 0.0);
        flat(m, ink, vec2(s * (w * 0.5 - 0.3), 0.0), vec2(0.12, h - 0.6), 1.0, 0.0);
    }
    // The picture fills what is left above the line of letters.
    let word = (h * 0.16).min(1.1);
    let (mid, r) = (vec2(0.0, word * 0.55), (h * 0.5 - 0.5 - word * 0.6).min(w * 0.5 - 0.7));
    match kind % 4 {
        0 => {
            // A lamp with beams.
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU;
                flat(m, ink, mid + Vec2::from_angle(a) * r * 0.74, vec2(r * 0.46, 0.14 + r * 0.05), 1.0, a);
            }
            disc(m, third, mid, r * 0.44, 1.0);
            disc(m, ink, mid, r * 0.26, 2.0);
        }
        1 => {
            // A bottle.
            disc(m, third, mid, r, 1.0);
            flat(m, ink, mid - vec2(0.0, r * 0.25), vec2(r * 0.56, r * 0.95), 2.0, 0.0);
            disc(m, ink, mid + vec2(0.0, r * 0.22), r * 0.28, 2.0);
            flat(m, ink, mid + vec2(0.0, r * 0.6), vec2(r * 0.18, r * 0.5), 2.0, 0.0);
            flat(m, ground, mid - vec2(0.0, r * 0.28), vec2(r * 0.56, r * 0.36), 3.0, 0.0);
            disc(m, ink, mid - vec2(0.0, r * 0.28), r * 0.12, 4.0);
        }
        2 => {
            // A tall hat over a pair of eyes.
            flat(m, ink, mid + vec2(0.0, r * 0.42), vec2(r * 0.9, r * 0.95), 1.0, 0.0);
            flat(m, third, mid + vec2(0.0, r * 0.08), vec2(r * 0.9, r * 0.18), 2.0, 0.0);
            flat(m, ink, mid - vec2(0.0, r * 0.1), vec2(r * 1.7, r * 0.16), 1.0, 0.0);
            for s in [-1.0, 1.0] {
                disc(m, ink, mid + vec2(s * r * 0.36, -r * 0.52), r * 0.24, 1.0);
                disc(m, ground, mid + vec2(s * r * 0.36, -r * 0.52), r * 0.16, 2.0);
                disc(m, third, mid + vec2(s * r * 0.36, -r * 0.52), r * 0.08, 3.0);
            }
        }
        _ => {
            // The moon and three stars.
            disc(m, ink, mid, r * 0.86, 1.0);
            disc(m, ground, mid + vec2(r * 0.34, r * 0.16), r * 0.7, 2.0);
            for (x, y, s) in [(0.3, 0.3, 0.3), (0.62, -0.2, 0.2), (0.18, -0.28, 0.14)] {
                for t in [0.0, PI * 0.25] {
                    flat(m, third, mid + vec2(x, y) * r, Vec2::splat(r * s * if t == 0.0 { 0.7 } else { 1.0 }), 3.0, t);
                }
            }
        }
    }
    // Strokes that could be letters.
    let n = 7;
    for i in 0..n {
        let c = vec2((i as f32 - (n - 1) as f32 * 0.5) * (w - 1.4) / n as f32, -h * 0.5 + 0.5 + word * 0.5);
        flat(m, ink, c - vec2(word * 0.22, 0.0), vec2(word * 0.18, word), 1.0, 0.0);
        for y in [-0.41, 0.0, 0.41f32] {
            if m.chance(0.62) {
                flat(m, ink, c + vec2(word * 0.06, y * word), vec2(word * 0.5, word * 0.18), 1.0, 0.0);
            }
        }
        if m.chance(0.5) {
            flat(m, ink, c + vec2(word * 0.26, word * 0.2), vec2(word * 0.18, word * 0.55), 1.0, 0.0);
        }
    }
}

const LEAVES: [&[u32]; 2] = [&[0x3a2012, 0x6e3c18, 0xa0601f, 0xc88432, 0xe2aa54], &[0x22301c, 0x3c5228, 0x5c7032, 0x86883e, 0xb0a850]];

fn town_garden(m: &mut Maker) {
    let leaves = LEAVES[(m.variant as usize - 1) % 2];
    let trunk = super::plants::bark(0x8a7c6c, 0.2);
    if m.variant > 2 {
        // One tree in an iron grate, for pavements.
        m.paint(Iron, DARK_IRON);
        m.lathe(&[(0.85, 0.0), (0.85, 0.03), (0.42, 0.03), (0.42, 0.0)], 24);
        for (_, a) in ring(8) {
            m.bar(polar(0.36, a) + Vec3::Y * 0.03, polar(0.3, a) + Vec3::Y * 1.5, 0.014, 5);
        }
        for y in [0.5, 1.48] {
            m.turned(Vec3::Y * y, Quat::IDENTITY, |m| m.lathe(&[(0.33, 0.0), (0.37, 0.0), (0.37, 0.05), (0.33, 0.05)], 20));
        }
        m.paint(Plaster, 0x3a2e26);
        m.lathe(&[(0.42, 0.0), (0.42, 0.02), (0.0, 0.05)], 16);
        return super::ruins::broadleaf(m, leaves, trunk, 2.7, 0.5, 4);
    }
    // A round bed in a curb of stone, with benches around it and a tree in the middle.
    m.paint(Stone, 0x8e8678);
    for (_, a) in ring(20) {
        m.vary(0.06);
        m.turned(polar(3.9, a), Quat::from_rotation_y(a), |m| m.block(vec3(0.0, 0.24, 0.0), vec3(1.2, 0.5, 0.42), 0.03));
    }
    m.paint(Plaster, 0x3a2e26);
    m.lathe(&[(3.8, 0.0), (3.8, 0.36), (1.5, 0.5), (0.0, 0.54)], 24);
    m.at(Vec3::Y * 0.45, 0.0, |m| super::ruins::broadleaf(m, leaves, trunk, 2.6, 1.0, 7));
    for (i, a) in ring(18) {
        let r = if i % 2 == 0 { 3.0 } else { 2.1 };
        let s = m.r(0.36, 0.55);
        let c = m.pick(&[0x5a7a3a, 0xb04a5a, 0xc89a40, 0x7a6ab0]);
        m.crown(polar(r, a) + Vec3::Y * (0.45 + s * 0.5), vec3(s, s * 0.8, s), 42, 0.16, &[0x1e2a18, 0x34502a, 0x4a6a34, c]);
    }
    for a in [0.0f32, 90.0, 180.0, 270.0] {
        m.at(Vec3::ZERO, a + 45.0, |m| {
            m.paint(Iron, DARK_IRON);
            for s in [-1.0, 1.0] {
                m.tube(&[(vec3(s * 0.85, 0.0, 4.95), 0.03), (vec3(s * 0.85, 0.42, 4.9), 0.03), (vec3(s * 0.85, 0.44, 4.5), 0.03), (vec3(s * 0.85, 0.95, 4.36), 0.03)], 6);
                m.bar(vec3(s * 0.85, 0.42, 4.5), vec3(s * 0.85, 0.0, 4.4), 0.03, 6);
            }
            for k in 0..7 {
                m.paint(Walnut, 0x6a4a30);
                m.vary(0.1);
                let (y, z) = if k < 4 { (0.47, 4.92 - k as f32 * 0.125) } else { (0.62 + (k - 4) as f32 * 0.14, 4.46 - (k - 4) as f32 * 0.03) };
                m.cube(vec3(0.0, y, z), if k < 4 { vec3(1.9, 0.035, 0.105) } else { vec3(1.9, 0.11, 0.035) });
            }
        });
    }
    for s in [-1.0, 1.0] {
        m.paint(Iron, DARK_IRON);
        m.bar(vec3(s * 3.9, 0.45, 0.0), vec3(s * 3.9, 2.5, 0.0), 0.045, 8);
        lantern(m, vec3(s * 3.9, 2.5, 0.0), 0.5, 0xffb860, DARK_IRON);
    }
}

fn tenement(m: &mut Maker) {
    let v = m.variant as usize - 1;
    let (w, d, g, f) = (12.0, 9.6, 3.8, 3.2);
    let floors = [3, 2, 4, 2, 3, 4][v % 6];
    let (brick, trim) = BRICK[v % BRICK.len()];
    let h = g + floors as f32 * f;
    let (front, back) = (d * 0.5, -d * 0.5);
    let painted = if v % 2 == 0 { 1.0 } else { -1.0 };
    m.paint(Bricks, brick);
    m.block(vec3(0.0, (h + g) * 0.5, 0.0), vec3(w, h - g, d), 0.0);
    m.block(vec3(0.0, g * 0.5, -0.2), vec3(w, g, d - 0.4), 0.0);
    // Corner stones.
    for s in [-1.0, 1.0] {
        for j in 0..(h / 0.62) as usize {
            m.paint(Stone, trim);
            m.vary(0.08);
            let long = if j % 2 == 0 { 0.62 } else { 0.4 };
            m.block(vec3(s * (w * 0.5 - long * 0.5 + 0.03), (j as f32 + 0.5) * 0.62, front - 0.12), vec3(long, 0.58, 0.32), 0.015);
        }
    }
    m.paint(Stone, trim);
    m.cube(vec3(0.0, g, front + 0.06), vec3(w + 0.1, 0.24, 0.4));
    cornice(m, w, h, front, trim);

    // Below.
    let z = front - 0.38;
    match v % 4 {
        0 => {
            let (wood, a) = m.choose(&[(0x24443c, 0xc0503a), (0x5a2a26, 0xd2b070)]);
            shop_front(m, w - 0.5, g, z, wood, 0xd8b060, false);
            awning(m, w - 1.6, vec3(0.0, g - 0.66, front + 0.1), a, 0xe2d6bc);
        }
        1 => {
            shop_front(m, w - 0.5, g, z, 0x1f2024, 0xff4a5a, true);
            // A glass that shines, out over the street.
            m.at(vec3(w * 0.5 - 1.2, g + 1.9, front + 0.9), 90.0, |m| {
                for s in [0.0, 180.0] {
                    m.at(Vec3::ZERO, s, |m| {
                        m.paint(Steel, 0x1c1e22);
                        m.cube(Vec3::ZERO, vec3(1.3, 2.2, 0.16));
                        m.paint(Glowing, 0xff4a5a);
                        m.tube(&[(vec3(-0.45, 0.75, 0.12), 0.03), (vec3(0.0, 0.1, 0.12), 0.03), (vec3(0.45, 0.75, 0.12), 0.03), (vec3(-0.45, 0.75, 0.12), 0.03)], 6);
                        m.tube(&[(vec3(0.0, 0.1, 0.12), 0.03), (vec3(0.0, -0.6, 0.12), 0.03)], 6);
                        m.tube(&[(vec3(-0.32, -0.62, 0.12), 0.03), (vec3(0.32, -0.62, 0.12), 0.03)], 6);
                        m.paint(Glowing, 0x3adcc8);
                        m.lump(vec3(0.16, 0.72, 0.14), Vec3::splat(0.09), 1, 0.0, false);
                    });
                }
                m.paint(Iron, DARK_IRON);
                m.bar(vec3(0.9, 0.7, 0.0), vec3(-0.6, 0.7, 0.0), 0.03, 6);
            });
            m.lamp(vec3(w * 0.5 - 1.2, g + 1.6, front + 1.7), 0xff4a5a, 6.0, 9.0);
        }
        2 => {
            // A stoop with two windows.
            m.paint(Stone, trim);
            m.vary(0.05);
            m.block(vec3(0.0, 0.45, front - 0.2), vec3(w - 0.7, 0.9, 0.5), 0.03);
            for i in 0..5 {
                m.cube(vec3(0.0, 0.09 + i as f32 * 0.18, front + 1.62 - i as f32 * 0.32), vec3(2.3, 0.18, 0.36));
                m.block(vec3(0.0, 0.09 + i as f32 * 0.09, front + 0.72 - i as f32 * 0.16), vec3(2.2, 0.18 + i as f32 * 0.18, 1.6 - i as f32 * 0.32), 0.0);
            }
            door(m, vec3(0.0, 0.9, z + 0.18), 1.5, 2.4, 0x4a2420);
            m.paint(Stone, trim);
            for s in [-1.0, 1.0] {
                m.post(vec3(s * 1.05, 0.9, front + 0.05), 0.16, 0.14, 2.3, 12);
                m.cube(vec3(s * 1.05, 3.24, front + 0.05), vec3(0.42, 0.14, 0.42));
                m.cube(vec3(s * 1.3, 0.5, front + 1.7), vec3(0.36, 1.0, 0.36));
                m.lump(vec3(s * 1.3, 1.16, front + 1.7), Vec3::splat(0.2), 2, 0.0, false);
            }
            m.cube(vec3(0.0, 3.42, front + 0.12), vec3(2.9, 0.24, 0.8));
            for s in [-1.0, 1.0] {
                railing(m, vec3(s * 1.25, 0.9, front + 0.3), vec3(s * 1.28, 0.3, front + 1.6), 0.8, 0.16);
                for x in [2.7, 4.5] {
                    window(m, vec3(s * x, 2.25, front - 0.38), 1.15, 1.7, 0.7, trim, false);
                }
            }
            for s in [-1.0, 1.0] {
                m.paint(Iron, DARK_IRON);
                m.lathe_at(vec3(s * 1.05, 2.5, front + 0.34), &[(0.0, -0.1), (0.09, 0.0), (0.12, 0.3), (0.05, 0.4), (0.0, 0.46)], 6);
                m.paint(Glowing, 0xffb860);
                m.lump(vec3(s * 1.05, 2.64, front + 0.42), Vec3::splat(0.08), 1, 0.0, false);
            }
            m.lamp(vec3(0.0, 2.9, front + 1.0), 0xffb860, 5.0, 7.0);
        }
        _ => {
            // A workshop with two wide gates.
            for s in [-1.0, 1.0] {
                m.paint(Walnut, 0x3c4a44);
                m.vary(0.08);
                m.block(vec3(s * 2.9, 1.5, z + 0.1), vec3(4.4, 3.0, 0.12), 0.0);
                for i in 0..12 {
                    m.vary(0.1);
                    m.block(vec3(s * 2.9 + (i as f32 - 5.5) * 0.365, 1.5, z + 0.17), vec3(0.345, 2.95, 0.06), 0.0);
                }
                m.paint(Iron, DARK_IRON);
                for y in [0.5, 2.4] {
                    for t in [-1.0, 1.0] {
                        m.cube(vec3(s * 2.9 + t * 1.35, y, z + 0.22), vec3(1.5, 0.13, 0.04));
                    }
                }
                m.block(vec3(s * 2.9, 1.5, z + 0.21), vec3(0.06, 3.0, 0.05), 0.0);
                m.paint(Glowing, 0xa87438);
                for i in 0..4 {
                    m.block(vec3(s * 2.9 + (i as f32 - 1.5) * 1.02, 2.05, z + 0.215), vec3(0.6, 0.42, 0.02), 0.0);
                }
                m.paint(Stone, trim);
                m.cube(vec3(s * 2.9, 3.16, z + 0.25), vec3(4.9, 0.32, 0.5));
                m.cube(vec3(s * 5.45, 1.5, z + 0.2), vec3(0.5, 3.0, 0.44));
            }
            m.paint(Stone, trim);
            m.cube(vec3(0.0, 1.5, z + 0.2), vec3(0.8, 3.0, 0.44));
            m.at(vec3(0.0, g + 0.75, front + 0.1), 0.0, |m| board(m, 7.5, 1.0, 0x2a3a3a, 0xd8c08a, false));
            for s in [-1.0, 1.0] {
                m.paint(Iron, DARK_IRON);
                m.tube(&[(vec3(s * 2.2, g + 1.4, front), 0.025), (vec3(s * 2.2, g + 1.7, front + 0.4), 0.025), (vec3(s * 2.2, g + 1.6, front + 0.8), 0.025)], 6);
                m.lathe_at(vec3(s * 2.2, g + 1.42, front + 0.82), &[(0.24, 0.0), (0.07, 0.17), (0.0, 0.2)], 12);
                m.paint(Glowing, 0xffc070);
                m.lump(vec3(s * 2.2, g + 1.43, front + 0.82), Vec3::splat(0.08), 1, 0.0, false);
            }
            m.lamp(vec3(0.0, g + 0.9, front + 1.4), 0xffc070, 6.0, 9.0);
        }
    }

    // The floors above, in front and behind.
    let columns = if v % 3 == 1 { 4 } else { 5 };
    for j in 0..floors {
        let y = g + (j as f32 + 0.5) * f + 0.05;
        for i in 0..columns {
            let x = ((i as f32 + 0.5) / columns as f32 - 0.5) * (w - 1.1);
            window(m, vec3(x, y, front), 1.16, 1.85, 0.45, trim, j + 1 == floors && v % 2 == 0);
            if i != 2 || columns == 4 {
                m.at(Vec3::ZERO, 180.0, |m| window(m, vec3(x, y, front), 1.0, 1.6, 0.35, trim, false));
            }
            if m.chance(0.16) {
                // A box of flowers on the sill.
                m.paint(Walnut, 0x4c3626);
                m.cube(vec3(x, y - 0.98, front + 0.34), vec3(1.1, 0.2, 0.26));
                let c = m.pick(&[0xb04a5a, 0xc8a040, 0x8a6ab0]);
                for k in -1..=1 {
                    m.crown(vec3(x + k as f32 * 0.34, y - 0.78, front + 0.36), vec3(0.2, 0.16, 0.15), 14, 0.11, &[0x2a4a24, 0x3c6a30, c]);
                }
            }
        }
        if j > 0 {
            m.paint(Stone, trim);
            m.block(vec3(0.0, g + j as f32 * f, front + 0.02), vec3(w - 0.9, 0.14, 0.12), 0.0);
        }
        for s in [-1.0, 1.0] {
            m.at(Vec3::ZERO, s * 90.0, |m| {
                // One of the two sides has an old painted advertisement instead of windows.
                for x in [-2.4, 1.6] {
                    if s != painted && m.chance(0.7) {
                        window(m, vec3(x, y, w * 0.5), 0.95, 1.5, 0.35, trim, false);
                    }
                }
            });
        }
    }
    m.at(Vec3::ZERO, painted * 90.0, |m| mural(m, vec3(0.3, (g - 0.6 + h) * 0.5, w * 0.5), vec2(7.4, h - g - 0.5), v));
    // Flat pillars of brick and a band of stone, so that the sides are not bare.
    for s in [-1.0, 1.0] {
        m.at(Vec3::ZERO, s * 90.0, |m| {
            m.paint(Bricks, brick);
            m.vary(0.1);
            for x in [-d * 0.5 + 0.42, d * 0.5 - 0.5] {
                m.block(vec3(x, h * 0.5, w * 0.5 + 0.05), vec3(0.7, h, 0.14), 0.0);
            }
            m.paint(Stone, trim);
            m.block(vec3(0.0, 0.35, w * 0.5 + 0.05), vec3(d - 0.2, 0.7, 0.16), 0.0);
            m.block(vec3(0.0, h - 0.3, w * 0.5 + 0.06), vec3(d - 0.1, 0.26, 0.18), 0.0);
        });
    }
    let levels: Vec<f32> = [0.0, g].into_iter().chain((1..=floors).map(|j| g + j as f32 * f)).collect();
    fire_escape(m, back, &levels);
    m.at(Vec3::ZERO, 180.0, |m| door(m, vec3(4.7, 0.05, d * 0.5), 1.1, 2.2, 0x38403c));
    m.paint(Iron, 0x3c3e44);
    for (x, z) in [(w * 0.5 - 0.25, front + 0.08), (-w * 0.5 + 0.3, back - 0.08)] {
        m.bar(vec3(x, 0.1, z), vec3(x, h, z), 0.065, 8);
        for j in 0..4 {
            m.lathe_at(vec3(x, 0.8 + j as f32 * h * 0.24, z), &[(0.0, 0.0), (0.09, 0.0), (0.09, 0.08), (0.0, 0.08)], 8);
        }
    }

    // The roof: open at the back where the stairs arrive.
    m.paint(Flagstone, 0x4a4a4e);
    m.block(vec3(0.0, h + 0.01, 0.0), vec3(w - 0.4, 0.04, d - 0.4), 0.0);
    m.paint(Bricks, brick);
    m.block(vec3(0.0, h + 0.5, front - 0.17), vec3(w, 1.0, 0.34), 0.0);
    for s in [-1.0, 1.0] {
        m.block(vec3(s * (w * 0.5 - 0.17), h + 0.34, 0.0), vec3(0.34, 0.68, d - 0.68), 0.0);
        m.block(vec3(s * 4.7, h + 0.34, back + 0.17), vec3(2.6, 0.68, 0.34), 0.0);
    }
    m.paint(Stone, trim);
    m.cube(vec3(0.0, h + 1.05, front - 0.17), vec3(w + 0.1, 0.13, 0.5));
    for s in [-1.0, 1.0] {
        m.cube(vec3(s * (w * 0.5 - 0.17), h + 0.73, -0.1), vec3(0.48, 0.12, d - 0.5));
        m.cube(vec3(s * 4.7, h + 0.73, back + 0.17), vec3(2.6, 0.12, 0.48));
    }
    // A raised middle with a shape of its own.
    m.paint(Stone, trim);
    m.plate(&[vec2(-1.9, 0.0), vec2(1.9, 0.0), vec2(1.5, 0.55), vec2(0.6, 1.0), vec2(-0.6, 1.0), vec2(-1.5, 0.55)], vec3(0.0, h + 1.08, front - 0.17), 0.36);
    m.paint(Gold, BRASS);
    m.turned(vec3(0.0, h + 1.5, front + 0.03), Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.0, 0.0), (0.28, 0.0), (0.24, 0.06), (0.0, 0.08)], 20));
    match v % 3 {
        0 => water_tank(m, vec3(-3.2, h + 0.03, 0.8)),
        1 => {
            // A glass roof over a stairwell.
            m.paint(Steel, 0x3a3e42);
            m.cube(vec3(-2.6, h + 0.3, 1.0), vec3(3.4, 0.6, 2.6));
            for s in [-1.0, 1.0] {
                m.paint(Glowing, 0x8a6c3c);
                m.turned(vec3(-2.6, h + 0.95, 1.0 + s * 0.62), Quat::from_rotation_x(s * 0.55), |m| m.block(Vec3::ZERO, vec3(3.3, 0.04, 1.42), 0.0));
                m.paint(Steel, 0x3a3e42);
                for i in 0..6 {
                    m.turned(vec3(-4.2 + i as f32 * 0.64, h + 0.98, 1.0 + s * 0.62), Quat::from_rotation_x(s * 0.55), |m| m.block(Vec3::ZERO, vec3(0.06, 0.07, 1.46), 0.0));
                }
            }
        }
        _ => {
            m.paint(Bricks, brick);
            m.block(vec3(-3.4, h + 1.2, 1.2), vec3(2.4, 2.4, 2.6), 0.0);
            m.paint(Stone, trim);
            m.cube(vec3(-3.4, h + 2.46, 1.2), vec3(2.7, 0.16, 2.9));
            m.at(vec3(-3.4, h, 1.2), 180.0, |m| door(m, vec3(0.0, 0.05, 1.32), 1.0, 2.0, 0x4a3a30));
        }
    }
    chimney(m, vec3(4.2, h, 2.6), 1.7, brick);
    chimney(m, vec3(4.2, h, -1.0), 1.3, brick);
    for (x, z) in [(1.2, 2.2), (1.9, -0.6)] {
        m.paint(Steel, 0x6a6e70);
        m.lathe_at(vec3(x, h, z), &[(0.0, 0.0), (0.16, 0.0), (0.16, 0.7), (0.3, 0.72), (0.3, 0.86), (0.05, 1.05), (0.0, 1.05)], 12);
    }
}

fn picture_house(m: &mut Maker) {
    let (w, d, h) = (16.0, 12.0, 15.0);
    let front = d * 0.5;
    let (wall, shine) = m.choose(&[(0x9a8468, 0xffb43c), (0x4a5660, 0xff4a7a)]);
    m.paint(Plaster, wall);
    m.block(vec3(0.0, h * 0.5, -0.5), vec3(w, h, d - 1.0), 0.0);
    // Ribs that grow towards the middle, and steps at the top.
    for i in 0..9 {
        let x = (i as f32 - 4.0) * 1.7;
        let high = h + 3.6 - (i as f32 - 4.0).abs() * 0.85;
        m.paint(Plaster, wall);
        m.vary(0.05);
        m.block(vec3(x, high * 0.5 + 2.4, front - 0.5), vec3(1.5, high - 4.8, 0.9), 0.04);
        m.block(vec3(x, high * 0.5 + 2.6, front - 0.02), vec3(0.55, high - 5.2, 0.34), 0.04);
        m.paint(Gold, BRASS);
        m.lathe_at(vec3(x, high + 0.0, front - 0.5), &[(0.0, 0.0), (0.24, 0.0), (0.18, 0.3), (0.22, 0.4), (0.0, 0.9)], 10);
        if i % 2 == 1 {
            m.paint(Glowing, 0xa87a3a);
            for k in 0..5 {
                m.block(vec3(x, 7.4 + k as f32 * 1.25, front + 0.16), vec3(0.3, 0.8, 0.05), 0.0);
            }
        }
    }
    for s in [-1.0, 1.0] {
        m.paint(Plaster, wall);
        m.block(vec3(s * 7.2, 2.4, front - 0.1), vec3(1.6, 4.8, 1.2), 0.05);
        m.paint(Glowing, 0x9a7440);
        m.block(vec3(s * 7.2, 2.4, front + 0.51), vec3(0.95, 2.6, 0.04), 0.0);
        m.paint(Gold, BRASS);
        for y in [1.0, 3.8] {
            m.cube(vec3(s * 7.2, y, front + 0.53), vec3(1.15, 0.1, 0.08));
        }
        for x in [-0.53, 0.53] {
            m.cube(vec3(s * 7.2 + x, 2.4, front + 0.53), vec3(0.08, 2.9, 0.08));
        }
    }
    // Doors, and the little house for tickets.
    m.paint(Walnut, 0x2c2022);
    m.block(vec3(0.0, 2.2, front - 0.6), vec3(12.8, 4.4, 0.2), 0.0);
    for i in 0..6 {
        door(m, vec3((i as f32 - 2.5) * 2.1, 0.05, front - 0.42), 1.8, 2.7, 0x6a2a24);
    }
    m.paint(Gold, BRASS);
    m.lathe_at(vec3(0.0, 0.0, front + 0.6), &[(0.0, 0.0), (0.85, 0.0), (0.85, 0.12), (0.76, 0.2), (0.76, 1.05), (0.88, 1.12), (0.88, 1.2), (0.0, 1.2)], 8);
    m.paint(Glowing, 0xa87c44);
    m.lathe_at(vec3(0.0, 1.2, front + 0.6), &[(0.0, 0.0), (0.7, 0.0), (0.7, 1.0), (0.0, 1.0)], 8);
    m.paint(Gold, BRASS);
    for (_, a) in ring(8) {
        m.bar(vec3(0.0, 1.15, front + 0.6) + polar(0.76, a), vec3(0.0, 2.25, front + 0.6) + polar(0.76, a), 0.035, 6);
    }
    m.lathe_at(vec3(0.0, 2.2, front + 0.6), &[(0.0, 0.0), (0.95, 0.0), (0.95, 0.12), (0.4, 0.5), (0.0, 0.7)], 8);
    // The canopy over the pavement.
    let (cy, cz) = (4.8, front + 1.7);
    m.paint(Steel, 0x24262c);
    m.block(vec3(0.0, cy, cz), vec3(13.4, 1.1, 4.2), 0.05);
    for s in [-1.0, 1.0] {
        m.paint(Gold, BRASS);
        m.cube(vec3(0.0, cy + s * 0.6, cz), vec3(13.7, 0.14, 4.5));
    }
    for yaw in [0.0, 90.0, -90.0f32] {
        let (ww, dd) = if yaw == 0.0 { (13.4, 2.1) } else { (4.2, 6.7) };
        m.at(vec3(0.0, cy, cz), yaw, |m| {
            m.paint(Glowing, 0xd8c49a);
            m.block(vec3(0.0, 0.0, dd + 0.02), vec3(ww - 0.7, 0.72, 0.05), 0.0);
            m.paint(Steel, 0x1c1c20);
            for row in 0..2 {
                for i in 0..(ww / 0.42) as usize {
                    if m.chance(0.75) {
                        let t = m.r(0.1, 0.24);
                        m.block(vec3((i as f32 + 0.5) * 0.42 - ww * 0.5 + 0.3, 0.17 - row as f32 * 0.34, dd + 0.06), vec3(t, 0.22, 0.03), 0.0);
                        m.block(vec3((i as f32 + 0.5) * 0.42 - ww * 0.5 + 0.3, 0.17 - row as f32 * 0.34, dd + 0.06), vec3(0.24, 0.06, 0.03), 0.0);
                    }
                }
            }
            m.paint(Glowing, shine);
            for y in [-0.6, 0.6] {
                for i in 0..(ww / 0.36) as usize {
                    m.lump(vec3((i as f32 + 0.5) * 0.36 - ww * 0.5 + 0.05, y, dd + 0.16), Vec3::splat(0.06), 0, 0.0, false);
                }
            }
        });
    }
    // Lights under it.
    m.paint(Glowing, 0xffd08a);
    for i in 0..12 {
        for k in 0..3 {
            m.lump(vec3((i as f32 - 5.5) * 1.08, cy - 0.68, cz - 1.3 + k as f32 * 1.3), vec3(0.08, 0.05, 0.08), 0, 0.0, false);
        }
    }
    m.lamp(vec3(-3.5, cy - 1.1, cz), 0xffd08a, 12.0, 11.0);
    m.lamp(vec3(3.5, cy - 1.1, cz), 0xffd08a, 12.0, 11.0);
    // The tall sign.
    m.at(vec3(0.0, 11.6, front + 1.5), 90.0, |m| {
        for turn in [0.0, 180.0] {
            m.at(Vec3::ZERO, turn, |m| {
                m.paint(Steel, 0x24262c);
                m.cube(Vec3::ZERO, vec3(1.9, 9.4, 0.34));
                m.paint(Glowing, shine);
                for s in [-1.0, 1.0] {
                    m.block(vec3(s * 0.84, 0.0, 0.19), vec3(0.06, 9.1, 0.06), 0.0);
                    m.block(vec3(0.0, s * 4.56, 0.19), vec3(1.7, 0.06, 0.06), 0.0);
                }
                for i in 0..7 {
                    // Made-up signs, one under the other.
                    let y = 3.7 - i as f32 * 1.22;
                    let c = 0.34;
                    m.paint(Glowing, 0xffe2b0);
                    for a in 0..3 {
                        let (p, q) = (TAU / 6.0 * (i * 2 + a) as f32, TAU / 6.0 * (i * 2 + a + 1 + i % 2) as f32);
                        m.tube(&[(vec3(p.sin() * c, y + p.cos() * c, 0.22), 0.04), (vec3(q.sin() * c, y + q.cos() * c, 0.22), 0.04)], 6);
                    }
                }
            });
        }
        m.paint(Gold, BRASS);
        m.lathe_at(Vec3::Y * 4.7, &[(0.0, 0.0), (1.05, 0.0), (1.05, 0.16), (0.5, 0.5), (0.5, 0.7), (0.0, 1.9)], 12);
    });
    m.lamp(vec3(0.0, 11.0, front + 3.2), shine, 16.0, 18.0);
}

fn deco_tower(m: &mut Maker) {
    let wall = m.choose(&[0x6a645e, 0x7a6a5a, 0x565a62, 0x5e5048]);
    let glow = m.choose(&[0xffb45a, 0x58e0d0, 0xff7a4a]);
    let (mut w, mut y) = (m.r(15.0, 19.0), 0.0);
    let parts = [26.0, 14.0, 9.0, 5.0];
    for (k, &tall) in parts.iter().enumerate() {
        let tall = tall * m.r(0.9, 1.15);
        m.paint(Plaster, wall);
        m.block(vec3(0.0, y + tall * 0.5, 0.0), vec3(w, tall, w), 0.0);
        let n = (w / 2.1) as usize;
        let rows = (tall / 3.4) as usize;
        for yaw in [0.0, 90.0, 180.0, 270.0] {
            m.at(vec3(0.0, y, 0.0), yaw, |m| {
                for i in 0..=n {
                    let x = (i as f32 / n as f32 - 0.5) * w;
                    m.paint(Plaster, wall);
                    m.vary(0.06);
                    m.block(vec3(x, tall * 0.5 + 0.5, w * 0.5 + 0.14), vec3(0.6, tall + 1.0, 0.42), 0.0);
                }
                for j in 0..rows {
                    for i in 0..n {
                        if m.chance(0.42) {
                            let c = m.pick(&LIT);
                            m.paint(Glowing, c);
                            m.vary(0.3);
                            m.block(vec3(((i as f32 + 0.5) / n as f32 - 0.5) * w, (j as f32 + 0.55) * 3.4, w * 0.5 + 0.02), vec3(w / n as f32 - 0.95, 2.1, 0.06), 0.0);
                        }
                    }
                }
            });
        }
        y += tall;
        m.paint(Stone, 0x8a8276);
        m.block(vec3(0.0, y + 0.1, 0.0), vec3(w + 0.9, 0.5, w + 0.9), 0.0);
        if k < 3 {
            for (_, a) in ring(4) {
                let p = polar(w * 0.66, a + PI * 0.25);
                m.paint(Stone, 0x8a8276);
                m.lathe_at(p + Vec3::Y * y, &[(0.0, 0.0), (0.7, 0.0), (0.6, 1.4), (0.3, 1.6), (0.0, 3.0)], 6);
            }
        }
        w *= 0.74;
    }
    w /= 0.74;
    m.paint(Glowing, glow);
    for s in [-1.0, 1.0] {
        m.block(vec3(0.0, y + 0.45, s * w * 0.52), vec3(w, 0.2, 0.2), 0.0);
        m.block(vec3(s * w * 0.52, y + 0.45, 0.0), vec3(0.2, 0.2, w), 0.0);
    }
    m.paint(Steel, 0x6a7a78);
    m.lathe_at(Vec3::Y * y, &[(0.0, 0.0), (w * 0.44, 0.0), (w * 0.40, 1.6), (w * 0.28, 3.4), (w * 0.14, 5.0), (0.25, 6.4), (0.12, 12.0), (0.0, 12.2)], 12);
    for (_, a) in ring(8) {
        m.paint(Glowing, glow);
        m.turned(polar(w * 0.37, a) + Vec3::Y * (y + 2.2), Quat::from_rotation_y(a) * Quat::from_rotation_x(-0.35), |m| m.plate(&[vec2(-0.35, -0.8), vec2(0.35, -0.8), vec2(0.0, 0.9)], Vec3::ZERO, 0.1));
    }
}

const LANES: [u32; 4] = [0xffa83a, 0xa070ff, 0x40b4ff, 0x6cf07a];

/// Cobbles with worn curbs along both sides. Its top is 2 cm above the ground.
fn setts(m: &mut Maker, rails: bool) {
    m.paint(Cobblestone, 0x5c5a5e);
    m.block(vec3(0.0, -0.09, 0.0), vec3(12.0, 0.22, 12.0), 0.0);
    // Rows of larger stones between, each a little higher or lower.
    for s in [-1.0, 1.0] {
        for i in 0..20 {
            m.paint(Stone, 0x68666a);
            m.vary(0.1);
            m.block(vec3(s * 5.72, -0.02 + m_up(i, s), (i as f32 - 9.5) * 0.6), vec3(0.5, 0.1, 0.575), 0.02);
        }
    }
    let side = if m.variant % 2 == 0 { 1.0 } else { -1.0 };
    m.paint(Iron, 0x35373b);
    m.block(vec3(side * 5.3, 0.02, 2.4), vec3(0.34, 0.03, 1.0), 0.0);
    for i in 0..7 {
        m.paint(Plain, 0x08090a);
        m.block(vec3(side * 5.3, 0.034, 2.01 + i as f32 * 0.13), vec3(0.24, 0.01, 0.06), 0.0);
    }
    m.at(vec3(-side * 3.3, 0.022, -2.7), 20.0, |m| {
        m.paint(Iron, 0x3a3c40);
        m.lathe(&[(0.0, 0.0), (0.46, 0.0), (0.44, 0.012), (0.0, 0.012)], 24);
        for (_, a) in ring(8) {
            m.turned(polar(0.25, a) + Vec3::Y * 0.013, Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.05, 0.012, 0.26), 0.0));
        }
        m.lathe(&[(0.1, 0.018), (0.07, 0.022), (0.0, 0.022)], 12);
    });
    if rails {
        for s in [-1.0, 1.0] {
            m.paint(Steel, 0x8a8c90);
            m.block(vec3(s * 1.05, 0.022, 0.0), vec3(0.09, 0.03, 12.0), 0.0);
            m.paint(Plain, 0x101113);
            m.block(vec3(s * 0.97, 0.018, 0.0), vec3(0.05, 0.02, 12.0), 0.0);
            m.paint(Steel, 0x6e7074);
            m.block(vec3(s * 0.92, 0.02, 0.0), vec3(0.05, 0.026, 12.0), 0.0);
        }
    }
}
fn m_up(i: usize, s: f32) -> f32 {
    ((i as f32 * 2.4 + s).sin() * 0.5 + 0.5) * 0.03
}

fn lane_street(m: &mut Maker) {
    let c = LANES[(m.variant as usize - 1) % 4];
    setts(m, true);
    // The line of the lane: brass with light in it.
    for z in 0..4 {
        let z = (z as f32 - 1.5) * 3.0;
        m.paint(Gold, 0x7a6038);
        m.block(vec3(0.0, 0.018, z), vec3(0.34, 0.026, 2.5), 0.0);
        m.plate_flat(vec3(0.0, 0.018, z - 1.5), 0.3);
        m.paint(Glowing, shade_of(c, 0.2));
        m.block(vec3(0.0, 0.03, z), vec3(0.07, 0.02, 2.3), 0.0);
    }
}
fn shade_of(c: u32, much: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |all, s| all | (((c >> s & 255) as f32 * much) as u32) << s)
}
fn side_street(m: &mut Maker) {
    setts(m, false);
}

impl Maker {
    /// A small brass diamond that lies on the ground.
    fn plate_flat(&mut self, at: Vec3, r: f32) {
        self.turned(at, Quat::from_rotation_y(PI * 0.25), |m| m.block(Vec3::ZERO, vec3(r, 0.026, r), 0.0));
    }
}

fn walkway(m: &mut Maker) {
    m.paint(Stone, 0x55555a);
    m.block(vec3(0.0, 0.02, 0.0), vec3(12.0, 0.24, 2.9), 0.0);
    for i in 0..10 {
        for j in 0..2 {
            m.paint(Flagstone, 0x7c7a7a);
            m.vary(0.09);
            let sink = m.r(0.0, 0.01);
            m.block(vec3((i as f32 - 4.5) * 1.2, 0.09 - sink, (j as f32 - 0.5) * 1.22), vec3(1.185, 0.14, 1.2), 0.012);
        }
    }
    for s in [-1.0, 1.0] {
        for i in 0..8 {
            m.paint(Stone, 0x8e8a84);
            m.vary(0.08);
            m.block(vec3((i as f32 - 3.5) * 1.5, 0.05, s * 1.36), vec3(1.485, 0.24, 0.28), 0.03);
        }
    }
}

fn broad_steps(m: &mut Maker) {
    for i in 0..8 {
        let (y, z) = ((i + 1) as f32 * 0.15, 1.8 - i as f32 * 0.45);
        let mut x = -6.0;
        while x < 5.99 {
            let w = m.r(1.4, 2.6).min(6.0 - x);
            let w = if 6.0 - x - w < 0.8 { 6.0 - x } else { w };
            m.paint(Stone, 0x8a8680);
            m.vary(0.07);
            m.block(vec3(x + w * 0.5, y * 0.5 - 0.05, z - 0.45), vec3(w - 0.01, y + 0.1, 0.92), 0.025);
            x += w;
        }
    }
    for s in [-1.0, 1.0] {
        m.paint(Stone, 0x76726e);
        m.block(vec3(s * 6.25, 0.75, 0.0), vec3(0.5, 1.5, 4.0), 0.05);
        m.cube(vec3(s * 6.25, 1.56, 0.0), vec3(0.66, 0.14, 4.1));
        m.cube(vec3(s * 6.25, 1.0, 1.9), vec3(0.8, 2.0, 0.8));
        m.cube(vec3(s * 6.25, 2.06, 1.9), vec3(0.96, 0.16, 0.96));
        m.paint(Gold, BRASS);
        m.lump(vec3(s * 6.25, 2.42, 1.9), Vec3::splat(0.28), 2, 0.0, false);
    }
}

/// A beam of plates with crosses between, as on old bridges.
fn lattice(m: &mut Maker, a: Vec3, b: Vec3, high: f32, deep: f32, color: u32) {
    m.paint(Iron, color);
    let up = Vec3::Y * high;
    for y in [Vec3::ZERO, up] {
        m.beam(a + y, b + y, deep, 0.14);
    }
    let n = (a.distance(b) / (high * 1.05)).round().max(1.0) as usize;
    for i in 0..n {
        let (p, q) = (a.lerp(b, i as f32 / n as f32), a.lerp(b, (i + 1) as f32 / n as f32));
        m.beam(p, q + up, deep * 0.35, 0.07);
        m.beam(p + up, q, deep * 0.35, 0.07);
        m.beam(p, p + up, deep * 0.7, 0.09);
    }
}

const VIADUCT: f32 = 6.0;

fn viaduct(m: &mut Maker) {
    let paint = 0x3c4a46;
    for s in [-1.0, 1.0] {
        let z = s * 2.3;
        lattice(m, vec3(-6.0, VIADUCT - 1.3, z), vec3(6.0, VIADUCT - 1.3, z), 1.05, 0.34, paint);
        for x in [-1.0, 1.0f32] {
            let x = x * 3.0;
            m.paint(Iron, paint);
            // A leg of four angles with straps, on a foot of stone.
            for (dx, dz) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                m.block(vec3(x + dx, (VIADUCT - 1.3) * 0.5, z + dz), vec3(0.1, VIADUCT - 1.3, 0.1), 0.0);
            }
            for j in 0..8 {
                m.block(vec3(x, 0.8 + j as f32 * 0.52, z), vec3(0.46, 0.07, 0.46), 0.0);
                for t in [-1.0, 1.0] {
                    m.beam(vec3(x - 0.2, 0.55 + j as f32 * 0.52, z + t * 0.23), vec3(x + 0.2, 1.05 + j as f32 * 0.52, z + t * 0.23), 0.05, 0.02);
                }
            }
            for t in [-1.0, 1.0] {
                m.tube(&[(vec3(x + t * 0.2, VIADUCT - 2.6, z), 0.07), (vec3(x + t * 0.5, VIADUCT - 1.75, z), 0.07), (vec3(x + t * 1.3, VIADUCT - 1.34, z), 0.07)], 7);
            }
            m.paint(Stone, 0x77726c);
            m.cube(vec3(x, 0.28, z), vec3(0.95, 0.56, 0.95));
            m.cube(vec3(x, 0.62, z), vec3(0.72, 0.14, 0.72));
        }
        // Rivets catch the light.
        m.paint(Iron, 0x55645e);
        for i in 0..32 {
            for y in [VIADUCT - 1.3, VIADUCT - 0.25] {
                m.lump(vec3((i as f32 - 15.5) * 0.37, y, z + s * 0.19), Vec3::splat(0.035), 0, 0.0, false);
            }
        }
    }
    for i in 0..5 {
        m.paint(Iron, paint);
        m.beam(vec3((i as f32 - 2.0) * 2.7, VIADUCT - 0.5, -2.3), vec3((i as f32 - 2.0) * 2.7, VIADUCT - 0.5, 2.3), 0.22, 0.36);
    }
    // The deck: sleepers with planks beside the rails.
    m.paint(Walnut, 0x40352d);
    m.block(vec3(0.0, VIADUCT - 0.16, 0.0), vec3(12.0, 0.12, 5.0), 0.0);
    for i in 0..24 {
        m.paint(Walnut, 0x54463a);
        m.vary(0.14);
        m.block(vec3((i as f32 - 11.5) * 0.5, VIADUCT - 0.06, 0.0), vec3(0.3, 0.12, 3.0), 0.0);
    }
    for s in [-1.0, 1.0] {
        for k in 0..4 {
            m.paint(Walnut, 0x66584a);
            m.vary(0.12);
            m.block(vec3(0.0, VIADUCT - 0.04, s * (1.68 + k as f32 * 0.27)), vec3(12.0, 0.08, 0.25), 0.0);
        }
        m.paint(Steel, 0x8c8a88);
        m.block(vec3(0.0, VIADUCT + 0.05, s * 0.75), vec3(12.0, 0.1, 0.09), 0.0);
        railing(m, vec3(-6.0, VIADUCT, s * 2.66), vec3(6.0, VIADUCT, s * 2.66), 1.0, 0.33);
    }
    for s in [-1.0, 1.0] {
        m.paint(Iron, DARK_IRON);
        m.lathe_at(vec3(0.0, VIADUCT - 1.7, s * 2.3), &[(0.26, 0.0), (0.08, 0.22), (0.05, 0.4), (0.0, 0.4)], 12);
        m.paint(Glowing, 0xffc070);
        m.lump(vec3(0.0, VIADUCT - 1.68, s * 2.3), Vec3::splat(0.11), 1, 0.0, false);
    }
    m.lamp(vec3(0.0, VIADUCT - 2.0, 0.0), 0xffc070, 9.0, 9.0);
}

fn viaduct_stairs(m: &mut Maker) {
    let (n, run) = (30, 9.0);
    let top = -run * 0.5;
    for i in 0..n {
        let y = (i + 1) as f32 / n as f32 * VIADUCT;
        m.paint(Walnut, 0x5e5042);
        m.vary(0.1);
        m.block(vec3(0.0, y - 0.04, run * 0.5 - (i as f32 + 0.5) * run / n as f32), vec3(2.0, 0.08, run / n as f32 + 0.05), 0.0);
    }
    for s in [-1.0, 1.0] {
        m.paint(Iron, 0x3c4a46);
        let (a, b) = (vec3(s * 1.05, 0.0, run * 0.5), vec3(s * 1.05, VIADUCT, top));
        m.beam(a - Vec3::Y * 0.1, b - Vec3::Y * 0.14, 0.08, 0.34);
        m.paint(Iron, DARK_IRON);
        m.beam(a + Vec3::Y * 1.0, b + Vec3::Y * 1.0, 0.06, 0.06);
        for i in 0..=26 {
            let p = a.lerp(b, i as f32 / 26.0);
            m.block(p + Vec3::Y * 0.5, vec3(0.025, 1.0, 0.025), 0.0);
        }
        m.paint(Iron, 0x3c4a46);
        for t in [0.45, 0.8] {
            let p = a.lerp(b, t);
            m.beam(vec3(p.x, 0.0, p.z), p, 0.14, 0.14);
        }
        m.paint(Stone, 0x77726c);
        m.cube(vec3(s * 1.15, 0.7, run * 0.5 + 0.2), vec3(0.42, 1.4, 0.42));
        m.paint(Glowing, 0xffc070);
        m.lump(vec3(s * 1.15, 1.62, run * 0.5 + 0.2), Vec3::splat(0.16), 2, 0.0, false);
    }
    m.lamp(vec3(0.0, 1.9, run * 0.5 + 0.5), 0xffc070, 4.0, 6.0);
}

fn foot_bridge(m: &mut Maker) {
    // The floor lies this high above the lowest iron.
    let y = 0.4;
    m.paint(Walnut, 0x54463a);
    for i in 0..24 {
        m.vary(0.1);
        m.block(vec3((i as f32 - 11.5) * 0.5, y - 0.05, 0.0), vec3(0.49, 0.1, 2.6), 0.0);
        m.paint(Walnut, 0x54463a);
    }
    for s in [-1.0, 1.0] {
        lattice(m, vec3(-6.0, y - 0.3, s * 1.35), vec3(6.0, y - 0.3, s * 1.35), 1.35, 0.12, 0x41504c);
        for i in 0..7 {
            m.paint(Iron, 0x41504c);
            m.block(vec3((i as f32 - 3.0) * 1.98, y + 1.75, s * 1.35), vec3(0.1, 1.5, 0.1), 0.0);
        }
        m.beam(vec3(-6.0, y + 2.5, s * 1.35), vec3(6.0, y + 2.5, s * 1.35), 0.12, 0.12);
        m.paint(RoofTiles, 0x3f5f58);
        m.turned(vec3(0.0, y + 2.86, s * 0.74), Quat::from_rotation_x(s * 0.45), |m| m.block(Vec3::ZERO, vec3(12.4, 0.08, 1.75), 0.0));
    }
    m.paint(Gold, BRASS);
    for i in 0..9 {
        m.lathe_at(vec3((i as f32 - 4.0) * 1.5, y + 3.24, 0.0), &[(0.0, 0.0), (0.07, 0.02), (0.04, 0.1), (0.0, 0.3)], 8);
    }
    for x in [-3.0, 3.0] {
        m.paint(Glowing, 0xffc070);
        m.lump(vec3(x, y + 2.3, 0.0), Vec3::splat(0.13), 1, 0.0, false);
        m.lamp(vec3(x, y + 2.1, 0.0), 0xffc070, 4.0, 6.0);
    }
}

fn lantern(m: &mut Maker, at: Vec3, size: f32, glow: u32, metal: u32) {
    m.at(at, 0.0, |m| {
        m.scaled(Vec3::ZERO, Vec3::splat(size), |m| {
            m.paint(Iron, metal);
            m.lathe(&[(0.0, -0.06), (0.10, -0.03), (0.15, 0.0), (0.15, 0.04), (0.0, 0.04)], 6);
            m.paint(Glowing, glow);
            m.lathe(&[(0.0, 0.04), (0.11, 0.04), (0.19, 0.44), (0.0, 0.44)], 6);
            m.paint(Iron, metal);
            for (_, a) in ring(6) {
                m.bar(polar(0.13, a) + Vec3::Y * 0.03, polar(0.215, a) + Vec3::Y * 0.46, 0.012, 5);
            }
            m.lathe(&[(0.0, 0.43), (0.26, 0.43), (0.26, 0.47), (0.12, 0.62), (0.13, 0.66), (0.05, 0.72), (0.06, 0.78), (0.0, 0.86)], 6);
        });
    });
}

fn gas_lamp(m: &mut Maker) {
    m.paint(Iron, 0x2a3431);
    m.lathe(&[(0.0, 0.0), (0.28, 0.0), (0.28, 0.12), (0.2, 0.2), (0.22, 0.5), (0.13, 0.66), (0.15, 0.74), (0.09, 0.84), (0.07, 2.1), (0.11, 2.15), (0.11, 2.22), (0.065, 2.3), (0.05, 3.5), (0.09, 3.55), (0.09, 3.62), (0.04, 3.7), (0.0, 4.3)], 14);
    for (_, a) in ring(8) {
        m.turned(polar(0.21, a), Quat::from_rotation_y(a), |m| m.block(vec3(0.0, 0.34, 0.0), vec3(0.06, 0.3, 0.05), 0.01));
    }
    for s in [-1.0, 1.0] {
        m.paint(Iron, 0x2a3431);
        m.tube(&[(vec3(0.0, 3.3, 0.0), 0.035), (vec3(s * 0.3, 3.24, 0.0), 0.032), (vec3(s * 0.56, 3.44, 0.0), 0.03), (vec3(s * 0.62, 3.7, 0.0), 0.03)], 7);
        m.tube(&[(vec3(s * 0.08, 2.86, 0.0), 0.02), (vec3(s * 0.34, 2.94, 0.0), 0.02), (vec3(s * 0.4, 3.14, 0.0), 0.018), (vec3(s * 0.28, 3.2, 0.0), 0.015), (vec3(s * 0.24, 3.08, 0.0), 0.012)], 6);
        lantern(m, vec3(s * 0.62, 3.72, 0.0), 1.0, 0xffc062, 0x2a3431);
    }
    m.paint(Gold, BRASS);
    m.lump(vec3(0.0, 4.34, 0.0), Vec3::splat(0.07), 1, 0.0, false);
    m.lamp(vec3(0.0, 3.6, 0.0), 0xffb45a, 14.0, 12.0);
}

fn wheel(m: &mut Maker, at: Vec3, r: f32, s: f32) {
    m.turned(at, Quat::from_rotation_z(-s * PI * 0.5), |m| {
        m.paint(Polymer, 0x17171a);
        m.lathe(&[(r * 0.55, -0.1), (r * 0.9, -0.11), (r, -0.07), (r, 0.07), (r * 0.9, 0.11), (r * 0.66, 0.11), (r * 0.62, 0.06)], 22);
        m.paint(Ceramic, 0xc8c0b0);
        m.lathe(&[(r * 0.62, 0.108), (r * 0.8, 0.114), (r * 0.8, 0.10)], 22);
        m.paint(Steel, 0xa8a8aa);
        m.lathe(&[(r * 0.62, 0.05), (r * 0.5, 0.07), (r * 0.3, 0.12), (0.0, 0.14)], 18);
    });
}

fn saloon_car(m: &mut Maker) {
    let paint = m.choose(&[0x23343e, 0x5a2420, 0x2e3a2c, 0x1c1c20, 0x6a5a40]);
    // The body in slices from the back to the front: half width, sill, belt and crown.
    let slices: [(f32, f32, f32, f32); 13] = [
        (-2.34, 0.44, 0.52, 0.66), (-2.15, 0.68, 0.42, 0.92), (-1.75, 0.76, 0.36, 1.06), (-1.3, 0.78, 0.34, 1.10), (-0.7, 0.79, 0.34, 1.10), (0.0, 0.79, 0.34, 1.08), (0.55, 0.77, 0.34, 1.06),
        (0.85, 0.70, 0.36, 1.06), (1.3, 0.60, 0.38, 1.04), (1.75, 0.50, 0.40, 1.0), (2.05, 0.40, 0.42, 0.92), (2.2, 0.30, 0.46, 0.8), (2.26, 0.12, 0.5, 0.7),
    ];
    let hull = |m: &mut Maker, rows: &[Vec<Vec3>]| {
        for w in rows.windows(2) {
            for i in 0..w[0].len() - 1 {
                let p = [w[0][i], w[0][i + 1], w[1][i + 1], w[1][i]];
                let n = |k: usize, j: usize| {
                    let row = &[&w[0], &w[1]][k];
                    let (a, b) = (row[j.max(1) - 1], row[(j + 1).min(row.len() - 1)]);
                    let along = w[1][j] - w[0][j];
                    (b - a).cross(along).normalize_or(Vec3::Y)
                };
                m.quad(p, [n(0, i), n(0, i + 1), n(1, i + 1), n(1, i)]);
            }
        }
    };
    m.paint(Ceramic, paint);
    let rows: Vec<Vec<Vec3>> = slices.iter().map(|&(z, w, low, high)| (0..=16).map(|i| {
        let a = (i as f32 / 16.0 - 0.5) * 2.0;
        let t = (a * PI * 0.5).sin();
        let up = (1.0 - t.abs().powf(3.4)).max(0.0).powf(0.55);
        vec3(t * w, low + (high - low) * up, z)
    }).collect()).collect();
    hull(m, &rows);
    // The cabin.
    let cabin: [(f32, f32, f32); 9] = [(-2.0, 0.44, 0.98), (-1.6, 0.56, 1.28), (-1.2, 0.60, 1.5), (-0.7, 0.62, 1.6), (-0.1, 0.62, 1.62), (0.3, 0.61, 1.56), (0.55, 0.60, 1.44), (0.8, 0.59, 1.22), (0.98, 0.57, 1.04)];
    let rows: Vec<Vec<Vec3>> = cabin.iter().map(|&(z, w, high)| (0..=14).map(|i| {
        let t = ((i as f32 / 14.0 - 0.5) * PI).sin();
        vec3(t * (w + 0.1 * t.abs().powi(6)), 0.95 + (high - 0.95).max(0.02) * (1.0 - t.abs().powf(3.0)).max(0.0).powf(0.6), z)
    }).collect()).collect();
    hull(m, &rows);
    m.paint(Ceramic, 0x10161a);
    for s in [-1.0, 1.0] {
        for (z0, z1, top) in [(-1.35, -0.55, 1.42), (-0.43, 0.48, 1.42f32)] {
            m.turned(vec3(s * 0.625, 1.24, (z0 + z1) * 0.5), Quat::from_rotation_z(s * 0.16), |m| m.cube(Vec3::ZERO, vec3(0.05, top - 1.08, z1 - z0)));
        }
    }
    m.turned(vec3(0.0, 1.30, 0.745), Quat::from_rotation_x(0.72 - PI * 0.5), |m| m.cube(Vec3::ZERO, vec3(1.0, 0.04, 0.42)));
    m.turned(vec3(0.0, 1.28, -1.68), Quat::from_rotation_x(PI * 0.5 - 0.9), |m| m.cube(Vec3::ZERO, vec3(0.8, 0.04, 0.3)));
    // Wings over the wheels, running boards between them.
    for s in [-1.0, 1.0] {
        m.paint(Ceramic, paint);
        m.lump(vec3(s * 0.76, 0.60, 1.42), vec3(0.24, 0.36, 0.72), 3, 0.0, false);
        m.lump(vec3(s * 0.80, 0.60, -1.52), vec3(0.20, 0.38, 0.72), 3, 0.0, false);
        m.cube(vec3(s * 0.84, 0.32, -0.1), vec3(0.28, 0.07, 1.9));
        wheel(m, vec3(s * 0.84, 0.35, 1.42), 0.35, s);
        wheel(m, vec3(s * 0.86, 0.35, -1.50), 0.35, s);
        m.paint(Steel, 0xb8b8ba);
        m.turned(vec3(s * 0.56, 0.86, 1.94), Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.0, -0.22), (0.06, -0.2), (0.14, 0.0), (0.145, 0.05), (0.12, 0.05)], 16));
        m.paint(Glowing, 0xffe0a0);
        m.turned(vec3(s * 0.56, 0.86, 1.96), Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.12, 0.02), (0.06, 0.05), (0.0, 0.06)], 16));
        m.paint(Glowing, 0xa02018);
        m.lump(vec3(s * 0.66, 0.74, -2.16), vec3(0.06, 0.08, 0.05), 1, 0.0, false);
        m.paint(Steel, 0xb8b8ba);
        for z in [-0.95, 0.02] {
            m.cube(vec3(s * 0.80, 0.94, z), vec3(0.05, 0.035, 0.16));
        }
        m.block(vec3(s * 0.795, 0.86, -0.3), vec3(0.02, 0.025, 2.1), 0.0);
    }
    m.paint(Steel, 0xb8b8ba);
    for i in 0..9 {
        let t = (i as f32 - 4.0) / 4.0;
        m.bar(vec3(t * 0.24, 0.48, 2.25 - t * t * 0.08), vec3(t * 0.14, 0.94, 2.13 - t * t * 0.06), 0.016, 5);
    }
    for (z, r) in [(2.42f32, 0.86), (-2.42, 0.84f32)] {
        let k = z / z.abs();
        m.tube(&[(vec3(-r, 0.46, z - k * 0.3), 0.055), (vec3(-r * 0.7, 0.46, z - k * 0.04), 0.06), (vec3(0.0, 0.46, z), 0.06), (vec3(r * 0.7, 0.46, z - k * 0.04), 0.06), (vec3(r, 0.46, z - k * 0.3), 0.055)], 8);
    }
    m.bar(vec3(0.0, 1.03, 1.0), vec3(0.0, 0.98, 2.02), 0.014, 5);
    m.lump(vec3(0.0, 1.02, 2.02), vec3(0.03, 0.05, 0.12), 1, 0.0, false);
}

fn news_stand(m: &mut Maker) {
    let c = m.choose(&[0x24503e, 0x5a2c28]);
    m.paint(Walnut, c);
    m.cube(vec3(0.0, 0.5, 0.0), vec3(2.5, 1.0, 1.5));
    m.cube(vec3(0.0, 1.55, -0.7), vec3(2.5, 1.5, 0.1));
    for s in [-1.0, 1.0] {
        m.cube(vec3(s * 1.2, 1.55, 0.0), vec3(0.1, 1.5, 1.5));
    }
    m.cube(vec3(0.0, 1.03, 0.2), vec3(2.7, 0.07, 1.5));
    m.paint(Glowing, 0x8a6236);
    m.block(vec3(0.0, 1.6, -0.63), vec3(2.3, 1.0, 0.02), 0.0);
    for i in 0..26 {
        // Papers on the counter, on the back and hanging in front.
        let (x, y, z, flat) = if i < 8 { ((i as f32 - 3.5) * 0.31, 1.1, 0.6, true) } else if i < 18 { (((i - 8) % 5) as f32 * 0.46 - 0.92, 1.36 + ((i - 8) / 5) as f32 * 0.42, -0.58, false) } else { ((i as f32 - 21.5) * 0.3, 0.68, 0.77, false) };
        let col = m.pick(&[0xd8ccb0, 0xc0b498, 0xb05040, 0x406a7a, 0xc89a40]);
        m.paint(Plaster, col);
        m.vary(0.1);
        m.block(vec3(x, y, z), if flat { vec3(0.27, 0.09, 0.4) } else { vec3(0.26, 0.36, 0.03) }, 0.0);
        m.paint(Plain, 0x26221e);
        if flat {
            m.block(vec3(x, y + 0.047, z + 0.12), vec3(0.2, 0.006, 0.05), 0.0);
        } else {
            m.block(vec3(x, y + 0.11, z + 0.018), vec3(0.2, 0.05, 0.006), 0.0);
            m.block(vec3(x, y - 0.03, z + 0.018), vec3(0.16, 0.12, 0.006), 0.0);
        }
    }
    m.paint(RoofTiles, 0x38403c);
    for s in [-1.0, 1.0] {
        m.turned(vec3(0.0, 2.58, s * 0.5), Quat::from_rotation_x(s * 0.5), |m| m.cube(Vec3::ZERO, vec3(3.0, 0.08, 1.3)));
    }
    m.paint(Gold, BRASS);
    m.bar(vec3(-1.5, 2.86, 0.0), vec3(1.5, 2.86, 0.0), 0.05, 8);
    m.at(vec3(0.0, 2.36, 0.92), 0.0, |m| board(m, 2.3, 0.34, c, 0xe0c080, false));
    m.paint(Glowing, 0xffc878);
    m.lump(vec3(0.0, 2.12, 0.1), Vec3::splat(0.09), 1, 0.0, false);
    m.lamp(vec3(0.0, 2.0, 0.6), 0xffc070, 5.0, 6.0);
}

fn gauge(m: &mut Maker, at: Vec3, r: f32) {
    m.turned(at, Quat::from_rotation_x(PI * 0.5), |m| {
        m.paint(Gold, BRASS);
        m.lathe(&[(0.0, -0.05), (r, -0.05), (r, 0.03), (r * 0.86, 0.04), (r * 0.84, 0.0)], 18);
        m.paint(Glowing, 0x8a7a50);
        m.lathe(&[(r * 0.85, 0.0), (0.0, 0.005)], 18);
        m.paint(Plain, 0x201a14);
        m.turned(vec3(0.0, 0.012, 0.0), Quat::from_rotation_y(0.7), |m| m.block(vec3(0.0, 0.0, -r * 0.3), vec3(r * 0.07, 0.01, r * 0.75), 0.0));
    });
}

fn steam_pipes(m: &mut Maker) {
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.72;
        let (r, high) = ([0.16, 0.24, 0.12, 0.2][i], [1.9, 1.5, 2.3, 1.7][i]);
        let c = m.pick(&[0x8c5a34, 0x9a7a44, 0x4a5452]);
        m.paint(Steel, c);
        m.vary(0.08);
        let back = m.r(-0.1, 0.25);
        m.tube(&[(vec3(x, -0.05, back), r), (vec3(x, high - 0.25, back), r), (vec3(x, high - 0.07, back - 0.07), r), (vec3(x, high, back - 0.3), r), (vec3(x, high, back - 0.9), r)], 14);
        for y in [0.06, high * 0.5, high - 0.34] {
            m.paint(Iron, 0x35383a);
            m.lathe_at(vec3(x, y, back), &[(r, 0.0), (r + 0.07, 0.0), (r + 0.07, 0.09), (r, 0.09)], 14);
            for (_, a) in ring(6) {
                m.lump(vec3(x, y + 0.1, back) + polar(r + 0.035, a), Vec3::splat(0.022), 0, 0.0, false);
            }
        }
        if i % 2 == 1 {
            m.paint(Iron, 0x9a2f22);
            m.turned(vec3(x, high * 0.66, back + r + 0.16), Quat::from_rotation_x(PI * 0.5), |m| {
                let round: Vec<(Vec3, f32)> = (0..=16).map(|k| (polar(0.2, k as f32 / 16.0 * TAU), 0.022)).collect();
                m.tube(&round, 6);
                for (_, a) in ring(5) {
                    m.bar(Vec3::ZERO, polar(0.2, a), 0.012, 5);
                }
                m.bar(vec3(0.0, -0.16, 0.0), vec3(0.0, 0.03, 0.0), 0.03, 7);
            });
        } else {
            gauge(m, vec3(x, high * 0.72, back + r + 0.06), 0.15);
        }
    }
    m.paint(Steel, 0x8c5a34);
    m.bar(vec3(-1.5, 0.55, 0.35), vec3(1.5, 0.55, 0.35), 0.07, 9);
    m.paint(Stone, 0x5c5a58);
    m.cube(vec3(0.0, 0.05, 0.0), vec3(3.1, 0.14, 1.1));
}

fn curio_shop(m: &mut Maker) {
    let t = team(m);
    m.paint(Walnut, 0x3a2a24);
    for i in 0..14 {
        m.vary(0.14);
        m.block(vec3((i as f32 - 6.5) * 0.3, 1.5, -1.5), vec3(0.29, 3.0, 0.1), 0.01);
        m.paint(Walnut, 0x3a2a24);
    }
    for s in [-1.0, 1.0] {
        for i in 0..8 {
            m.vary(0.14);
            m.block(vec3(s * 2.1, 1.4, -1.35 + i as f32 * 0.3), vec3(0.1, 2.8, 0.29), 0.01);
            m.paint(Walnut, 0x3a2a24);
        }
        m.beam(vec3(s * 2.15, 0.0, 1.2), vec3(s * 2.0, 3.3, 1.25), 0.2, 0.2);
    }
    m.paint(Walnut, 0x54392a);
    m.cube(vec3(0.0, 0.5, 0.85), vec3(4.1, 1.0, 0.5));
    for i in 0..7 {
        m.vary(0.1);
        m.cube(vec3((i as f32 - 3.0) * 0.56, 0.5, 1.12), vec3(0.48, 0.74, 0.06));
        m.paint(Walnut, 0x54392a);
    }
    m.paint(Walnut, 0x6a4a34);
    m.cube(vec3(0.0, 1.04, 0.85), vec3(4.4, 0.1, 0.78));
    m.paint(Plaster, t.cloth);
    m.block(vec3(0.0, 0.98, 1.25), vec3(2.2, 0.3, 0.02), 0.0);
    // Shelves with bottles, skulls of brass, books and crystals.
    for row in 0..3 {
        m.paint(Walnut, 0x4a3428);
        m.block(vec3(0.0, 1.15 + row as f32 * 0.56, -1.3), vec3(3.9, 0.05, 0.34), 0.0);
        for i in 0..12 {
            let at = vec3((i as f32 - 5.5) * 0.31, 1.18 + row as f32 * 0.56, -1.28);
            thing(m, at, (i * 5 + row * 7) % 5, t);
        }
    }
    for i in 0..9 {
        thing(m, vec3((i as f32 - 4.0) * 0.42, 1.09, 0.9), (i * 3 + 1) % 5, t);
    }
    // The roof hangs a little, with stripes.
    for i in 0..16 {
        m.paint(Plaster, if i % 2 == 0 { t.cloth } else { 0xd8c8a4 });
        let x = (i as f32 - 7.5) * 0.31;
        for s in [-1.0, 1.0] {
            let sag = (x * 0.65).cos() * 0.1;
            m.turned(vec3(x, 3.55 - sag, s * 0.95 - 0.05), Quat::from_rotation_x(s * 0.48), |m| m.block(Vec3::ZERO, vec3(0.31, 0.05, 2.15), 0.0));
        }
        m.lathe_at(vec3(x, 2.86, 1.84), &[(0.0, 0.0), (0.1, 0.04), (0.155, 0.22), (0.0, 0.24)], 7);
    }
    m.paint(Gold, BRASS);
    m.bar(vec3(-2.6, 4.02, -0.05), vec3(2.6, 4.02, -0.05), 0.06, 8);
    for s in [-1.0, 1.0] {
        m.lump(vec3(s * 2.65, 4.02, -0.05), Vec3::splat(0.12), 1, 0.0, false);
        lantern(m, vec3(s * 1.95, 2.0, 1.55), 1.0, t.glow, 0x2a2622);
        m.paint(Iron, DARK_IRON);
        m.bar(vec3(s * 1.95, 2.8, 1.55), vec3(s * 1.95, 3.1, 1.5), 0.012, 4);
    }
    // An eye above it all.
    m.at(vec3(0.0, 4.55, 0.3), 0.0, |m| {
        m.paint(Gold, BRASS);
        let lid = |k: f32| -> Vec<(Vec3, f32)> { (0..=12).map(|i| { let u = i as f32 / 6.0 - 1.0; (vec3(u * 0.75, k * 0.36 * (1.0 - u * u), 0.0), 0.05) }).collect() };
        m.tube(&lid(1.0), 7);
        m.tube(&lid(-1.0), 7);
        for i in 0..7 {
            let a = (i as f32 - 3.0) * 0.32;
            m.bar(vec3(a.sin() * 0.66, 0.22 + a.cos() * 0.24, 0.0), vec3(a.sin() * 1.0, 0.3 + a.cos() * 0.5, 0.0), 0.025, 5);
        }
        m.paint(Glowing, t.glow);
        m.lump(Vec3::ZERO, vec3(0.24, 0.24, 0.12), 2, 0.0, false);
        m.paint(Plain, 0x0a0a0c);
        m.lump(vec3(0.0, 0.0, 0.07), vec3(0.06, 0.18, 0.07), 1, 0.0, false);
    });
    m.lamp(vec3(0.0, 2.5, 0.2), 0xffc080, 6.0, 7.0);
    m.lamp(vec3(0.0, 2.4, 2.2), t.glow, 7.0, 8.0);
}

/// One of the strange goods.
fn thing(m: &mut Maker, at: Vec3, kind: usize, t: &Team) {
    match kind {
        0 => {
            let c = m.pick(&[0x3a7a5a, 0x7a3a5a, 0x8a6a2a, 0x3a5a8a]);
            m.paint(Ceramic, c);
            let h = m.r(0.2, 0.34);
            m.lathe_at(at, &[(0.0, 0.0), (0.07, 0.0), (0.075, h * 0.55), (0.025, h * 0.72), (0.03, h), (0.0, h)], 9);
        }
        1 => {
            for k in 0..3 {
                let c = m.pick(&[0x5a2a24, 0x2a3a4a, 0x4a4a2a]);
                m.paint(Walnut, c);
                m.block(at + vec3((k as f32 - 1.0) * 0.06, 0.13, 0.0), vec3(0.05, 0.26, 0.19), 0.006);
            }
        }
        2 => {
            m.paint(Glowing, t.glow);
            m.turned(at + Vec3::Y * 0.1, Quat::from_rotation_z(0.2), |m| m.lathe(&[(0.0, -0.1), (0.05, 0.0), (0.04, 0.12), (0.0, 0.2)], 5));
        }
        3 => {
            m.paint(Gold, BRASS);
            m.lathe_at(at, &[(0.0, 0.0), (0.08, 0.0), (0.02, 0.05), (0.02, 0.09), (0.0, 0.09)], 9);
            m.lump(at + Vec3::Y * 0.18, Vec3::splat(0.095), 1, 0.0, false);
            m.turned(at + Vec3::Y * 0.18, Quat::from_rotation_z(0.5), |m| m.lathe(&[(0.10, -0.01), (0.14, -0.01), (0.14, 0.01), (0.10, 0.01)], 14));
        }
        _ => {
            m.paint(Steel, 0x8a7a5a);
            m.lathe_at(at, &[(0.0, 0.0), (0.09, 0.0), (0.1, 0.05), (0.06, 0.09), (0.1, 0.16), (0.11, 0.2), (0.0, 0.2)], 10);
        }
    }
}

fn watch_lamp(m: &mut Maker) {
    let t = team(m);
    // Steps of stone with eight corners.
    for (i, (r, h)) in [(2.3, 0.3), (1.95, 0.3), (1.6, 0.5)].into_iter().enumerate() {
        m.paint(Stone, 0x6c6864);
        m.vary(0.06);
        let y = [0.0, 0.3, 0.6][i];
        m.lathe_at(Vec3::Y * y, &[(0.0, 0.0), (r, 0.0), (r, h - 0.05), (r - 0.05, h), (0.0, h)], 8);
    }
    for (i, a) in ring(8) {
        m.paint(if i % 2 == 0 { Gold } else { Stone }, if i % 2 == 0 { t.metal } else { 0x7c7872 });
        m.turned(polar(1.5, a + PI / 8.0) + Vec3::Y * 1.1, Quat::from_rotation_y(a + PI / 8.0), |m| {
            m.plate(&[vec2(-0.4, 0.0), vec2(0.4, 0.0), vec2(0.3, 0.9), vec2(0.0, 1.35), vec2(-0.3, 0.9)], Vec3::ZERO, 0.22);
            m.paint(Glowing, t.glow);
            m.plate(&[vec2(-0.09, 0.25), vec2(0.09, 0.25), vec2(0.0, 0.95)], vec3(0.0, 0.0, 0.1), 0.08);
        });
    }
    // The shaft: a dark core with three brass strands around it.
    m.paint(Iron, 0x2e2c30);
    m.lathe_at(Vec3::Y * 1.1, &[(0.0, 0.0), (0.72, 0.0), (0.5, 1.0), (0.42, 3.4), (0.62, 3.9), (0.0, 3.9)], 16);
    for (_, a) in ring(3) {
        m.paint(Gold, t.metal);
        let strand: Vec<(Vec3, f32)> = (0..=26).map(|i| {
            let u = i as f32 / 26.0;
            let r = 0.86 - 0.34 * (u * PI).sin().powf(0.7) + 0.25 * u * u * u;
            (polar(r, a + u * 4.6) + Vec3::Y * (1.1 + u * 3.9), 0.13 - 0.05 * u)
        }).collect();
        m.tube(&strand, 8);
    }
    for y in [2.0, 3.1, 4.2] {
        m.paint(Gold, t.trim);
        m.lathe_at(Vec3::Y * y, &[(0.4, 0.0), (0.66, 0.02), (0.7, 0.07), (0.66, 0.12), (0.4, 0.14)], 20);
    }
    // The cup, the claws and the burning lens.
    m.paint(Gold, t.metal);
    m.lathe_at(Vec3::Y * 4.95, &[(0.0, 0.0), (0.6, 0.0), (0.95, 0.25), (1.1, 0.5), (1.12, 0.6), (0.9, 0.56), (0.7, 0.3), (0.0, 0.25)], 20);
    for (_, a) in ring(5) {
        m.paint(Gold, t.metal);
        let claw: Vec<(Vec3, f32)> = [(1.0, 5.3, 0.11), (1.32, 5.9, 0.10), (1.36, 6.5, 0.085), (1.08, 7.1, 0.06), (0.62, 7.5, 0.02)].map(|(r, y, k)| (polar(r, a) + Vec3::Y * y, k)).to_vec();
        m.tube(&claw, 8);
        m.paint(Gold, t.trim);
        m.lump(polar(1.37, a) + Vec3::Y * 6.2, Vec3::splat(0.14), 1, 0.0, false);
    }
    m.paint(Glowing, t.glow);
    m.lump(Vec3::Y * 6.3, vec3(0.62, 0.72, 0.62), 3, 0.05, false);
    m.paint(Ceramic, 0x1a1a1e);
    for (_, a) in ring(4) {
        m.turned(Vec3::Y * 6.3, Quat::from_rotation_y(a) * Quat::from_rotation_x(0.5), |m| {
            m.lathe(&[(0.74, -0.03), (0.8, -0.03), (0.8, 0.03), (0.74, 0.03)], 28);
        });
    }
    m.paint(Gold, t.trim);
    m.lathe_at(Vec3::Y * 7.45, &[(0.0, -0.05), (0.7, 0.0), (0.72, 0.07), (0.3, 0.3), (0.16, 0.6), (0.2, 0.68), (0.06, 0.8), (0.0, 1.35)], 16);
    m.lamp(Vec3::Y * 6.3, t.glow, 20.0, 18.0);
}

/// Heavy cloth around a figure: a row of (height, half width, half depth, how far forward) with folds that get deeper to the hem.
fn drape(m: &mut Maker, rows: &[(f32, f32, f32, f32)], folds: f32, deep: f32, sides: usize) {
    let shift = m.r(0.0, 6.0);
    let n = rows.len();
    let low = rows[0].0;
    let tall = (rows[n - 1].0 - low).abs().max(0.01);
    let point = |k: usize, s: usize| {
        let (y, w, d, z) = rows[k];
        let a = s as f32 / sides as f32 * TAU;
        let down = 1.0 - (y - low).abs() / tall;
        let f = ((a * folds + shift + (a * 2.0 + shift).sin() * 1.3).sin() * 0.7 + (a * folds * 0.5 - shift).sin() * 0.5) * deep * down.powf(0.8);
        vec3(a.sin() * w * (1.0 + f), y + f * 0.25 * down * w, a.cos() * d * (1.0 + f) + z)
    };
    let normal = |k: usize, s: usize| {
        let u = point(k, s + 1) - point(k, s + sides - 1);
        let v = point((k + 1).min(n - 1), s) - point(k.max(1) - 1, s);
        u.cross(v).normalize_or(Vec3::Y)
    };
    for k in 0..n - 1 {
        for s in 0..sides {
            m.quad([point(k, s), point(k, s + 1), point(k + 1, s + 1), point(k + 1, s)], [normal(k, s), normal(k, s + 1), normal(k + 1, s + 1), normal(k + 1, s)]);
        }
    }
}

fn lamp_keeper(m: &mut Maker) {
    let t = team(m);
    m.paint(Stone, 0x5e5a5a);
    m.lathe(&[(0.0, 0.0), (3.1, 0.0), (3.1, 0.45), (2.9, 0.55), (2.6, 0.55), (2.6, 1.05), (2.45, 1.15), (0.0, 1.15)], 10);
    for (_, a) in ring(10) {
        m.paint(Gold, t.metal);
        m.turned(polar(2.56, a + PI / 10.0) + Vec3::Y * 0.8, Quat::from_rotation_y(a + PI / 10.0), |m| m.block(Vec3::ZERO, vec3(0.9, 0.24, 0.1), 0.03));
    }
    // The robe, stone that looks like cloth.
    let stone = 0x8a8580;
    m.paint(Stone, stone);
    drape(m, &[(1.1, 2.05, 1.75, 0.0), (1.9, 1.85, 1.6, 0.0), (3.4, 1.55, 1.35, 0.05), (5.0, 1.3, 1.12, 0.06), (6.2, 1.28, 1.05, 0.05), (7.3, 1.5, 1.0, 0.0), (8.2, 1.62, 0.94, -0.05), (8.8, 1.3, 0.8, -0.05), (9.2, 0.7, 0.62, 0.02), (9.5, 0.45, 0.45, 0.08)], 11.0, 0.085, 72);
    // The open front with an inner robe and a sash.
    m.paint(Gold, t.metal);
    m.tube(&[(vec3(-0.62, 8.9, 0.62), 0.13), (vec3(-0.5, 7.4, 1.02), 0.13), (vec3(-0.34, 5.4, 1.18), 0.13), (vec3(-0.55, 3.2, 1.45), 0.12), (vec3(-0.8, 1.3, 1.72), 0.10)], 9);
    m.tube(&[(vec3(0.62, 8.9, 0.62), 0.13), (vec3(0.5, 7.4, 1.02), 0.13), (vec3(0.34, 5.4, 1.18), 0.13), (vec3(0.55, 3.2, 1.45), 0.12), (vec3(0.8, 1.3, 1.72), 0.10)], 9);
    m.lathe_at(vec3(0.0, 5.55, 0.05), &[(1.2, 0.0), (1.36, 0.04), (1.4, 0.2), (1.36, 0.36), (1.2, 0.4)], 28);
    m.paint(Glowing, t.glow);
    m.turned(vec3(0.0, 5.75, 1.36), Quat::from_rotation_z(PI * 0.25), |m| m.cube(Vec3::ZERO, vec3(0.42, 0.42, 0.2)));
    for (i, y) in [7.9, 7.2, 6.5, 4.7, 4.0, 3.3, 2.6].into_iter().enumerate() {
        m.at(vec3(0.0, y, 1.06 + (i as f32 * 0.09 - 0.05).max(0.0)), 0.0, |m| m.plate(&[vec2(-0.11, 0.0), vec2(0.0, -0.16), vec2(0.11, 0.0), vec2(0.0, 0.16)], Vec3::ZERO, 0.1));
    }
    // The hood: a shell around darkness with two lights in it.
    m.paint(Plain, 0x08080a);
    m.lump(vec3(0.0, 9.95, 0.28), vec3(0.56, 0.68, 0.5), 2, 0.0, false);
    m.paint(Stone, stone);
    for k in 0..3 {
        // Three layers of cloth, each further back.
        let (r, z) = (0.72 + k as f32 * 0.07, 0.5 - k as f32 * 0.36);
        let rim: Vec<(Vec3, f32)> = (0..=18).map(|i| {
            let a = (i as f32 / 18.0 - 0.5) * 4.7;
            (vec3(a.sin() * r, 9.95 + a.cos() * (r + 0.16) + if a.abs() < 0.3 { 0.14 } else { 0.0 }, z + a.cos() * 0.16), 0.19)
        }).collect();
        m.tube(&rim, 9);
    }
    m.lump(vec3(0.0, 10.0, -0.28), vec3(0.84, 0.94, 0.66), 3, 0.04, false);
    m.paint(Glowing, t.glow);
    for s in [-1.0, 1.0] {
        m.turned(vec3(s * 0.2, 9.98, 0.76), Quat::from_rotation_z(s * 0.25), |m| m.lump(Vec3::ZERO, vec3(0.12, 0.05, 0.05), 1, 0.0, false));
    }
    // A mantle over the shoulders with a border.
    m.paint(Stone, 0x79736f);
    drape(m, &[(7.1, 2.0, 1.34, -0.05), (7.7, 1.95, 1.24, -0.05), (8.4, 1.7, 1.05, -0.05), (8.95, 1.1, 0.8, 0.0), (9.3, 0.62, 0.6, 0.05)], 9.0, 0.07, 64);
    // One arm holds the lantern out, the other rests on a staff.
    let sleeve = |m: &mut Maker, path: &[(Vec3, f32)]| {
        m.paint(Stone, stone);
        m.tube(path, 14);
        let (end, r) = path[path.len() - 1];
        m.paint(Gold, t.metal);
        m.lump(end, vec3(r * 1.04, r * 0.5, r * 1.04), 2, 0.0, false);
    };
    sleeve(m, &[(vec3(1.5, 8.1, 0.0), 0.5), (vec3(2.1, 7.4, 0.6), 0.5), (vec3(2.45, 7.2, 1.5), 0.55), (vec3(2.5, 7.45, 2.1), 0.62)]);
    sleeve(m, &[(vec3(-1.5, 8.1, 0.0), 0.5), (vec3(-2.05, 7.0, 0.35), 0.48), (vec3(-2.1, 6.4, 0.9), 0.5), (vec3(-1.95, 6.3, 1.35), 0.56)]);
    for (at, up) in [(vec3(2.5, 7.55, 2.5), 0.0), (vec3(-1.9, 6.4, 1.75), 0.0f32)] {
        m.paint(Stone, 0x9c958c);
        m.lump(at, vec3(0.3, 0.26, 0.34), 2, 0.05, false);
        for k in 0..4 {
            let x = (k as f32 - 1.5) * 0.15;
            m.tube(&[(at + vec3(x, 0.16, 0.18), 0.09), (at + vec3(x, 0.12 + up, 0.42), 0.085), (at + vec3(x, -0.12, 0.46), 0.075), (at + vec3(x, -0.22, 0.28), 0.06)], 7);
        }
    }
    m.paint(Iron, DARK_IRON);
    for k in 0..4 {
        m.turned(vec3(2.5, 7.15 - k as f32 * 0.22, 2.78), Quat::from_rotation_y(k as f32 * 1.57), |m| {
            let link: Vec<(Vec3, f32)> = (0..=10).map(|i| { let (s, c) = (i as f32 / 10.0 * TAU).sin_cos(); (vec3(s * 0.08, c * 0.15, 0.0), 0.028) }).collect();
            m.tube(&link, 5);
        });
    }
    lantern(m, vec3(2.5, 4.35, 2.78), 2.5, t.glow, 0x3a322a);
    m.paint(Gold, t.metal);
    m.bar(vec3(-1.9, 1.15, 2.05), vec3(-1.9, 10.6, 2.05), 0.1, 10);
    m.at(vec3(-1.9, 10.9, 2.05), 0.0, |m| {
        let moon: Vec<(Vec3, f32)> = (0..=18).map(|i| { let a = (i as f32 / 18.0 - 0.5) * 4.6 + PI; (vec3(a.sin() * 0.62, a.cos() * 0.62 + 0.4, 0.0), 0.11 * (1.0 - ((i as f32 - 9.0) / 9.5).powi(2)) + 0.01) }).collect();
        m.tube(&moon, 8);
        m.paint(Glowing, t.glow);
        m.lump(vec3(0.0, 0.5, 0.0), Vec3::splat(0.24), 2, 0.0, false);
    });
    m.lamp(vec3(2.5, 4.9, 3.4), t.glow, 26.0, 20.0);
    m.lamp(vec3(0.0, 9.9, 1.5), t.glow, 5.0, 6.0);
}

fn hearth(m: &mut Maker) {
    let t = team(m);
    for (i, r) in [5.6, 5.0, 4.4].into_iter().enumerate() {
        m.paint(Stone, 0x6a6662);
        m.vary(0.05);
        let y = i as f32 * 0.25;
        m.lathe_at(Vec3::Y * y, &[(0.0, 0.0), (r, 0.0), (r, 0.2), (r - 0.05, 0.25), (0.0, 0.25)], 24);
        m.paint(Gold, t.metal);
        m.lathe_at(Vec3::Y * (y + 0.09), &[(r - 0.02, 0.0), (r + 0.03, 0.0), (r + 0.03, 0.06), (r - 0.02, 0.06)], 24);
    }
    m.paint(Glowing, t.glow);
    for (_, a) in ring(12) {
        m.turned(polar(3.4, a) + Vec3::Y * 0.755, Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.1, 0.03, 1.5), 0.0));
    }
    // Four pillars that lean in, each with a fire.
    for (_, a) in ring(4) {
        m.turned(polar(3.7, a + PI * 0.25) + Vec3::Y * 0.75, Quat::from_rotation_y(a + PI * 0.25), |m| {
            m.paint(Stone, 0x75706a);
            m.cube(vec3(0.0, 0.35, 0.0), vec3(1.2, 0.7, 1.2));
            m.cube(vec3(0.0, 0.8, 0.0), vec3(0.95, 0.24, 0.95));
            for s in [-1.0, 1.0] {
                m.paint(Gold, t.metal);
                m.tube(&[(vec3(s * 0.26, 0.9, 0.1), 0.17), (vec3(s * 0.28, 2.6, 0.16), 0.15), (vec3(s * 0.24, 4.3, -0.2), 0.13), (vec3(s * 0.14, 5.6, -0.95), 0.10), (vec3(s * 0.04, 6.4, -1.9), 0.05)], 10);
            }
            for k in 0..5 {
                m.paint(Gold, t.trim);
                m.cube(vec3(0.0, 1.4 + k as f32 * 0.72, 0.13 - (k as f32 - 2.0).max(0.0) * 0.12), vec3(0.72, 0.1, 0.24));
            }
            m.paint(Glowing, t.glow);
            m.lathe_at(vec3(0.0, 1.7, 0.12), &[(0.0, 0.0), (0.1, 0.2), (0.09, 1.9), (0.0, 2.1)], 8);
        });
    }
    // The bowl, and the crystal that floats in it.
    m.paint(Iron, 0x2e2a2c);
    m.lathe_at(Vec3::Y * 0.75, &[(0.0, 0.0), (1.7, 0.0), (1.5, 0.3), (0.8, 0.7), (0.9, 1.1), (1.7, 1.6), (1.9, 1.9), (1.75, 1.95), (1.3, 1.6), (0.0, 1.4)], 24);
    m.paint(Gold, t.trim);
    m.lathe_at(Vec3::Y * 2.55, &[(1.7, 0.0), (1.98, 0.02), (1.98, 0.16), (1.7, 0.18)], 24);
    m.paint(Glowing, t.glow);
    m.lathe_at(Vec3::Y * 3.3, &[(0.0, 0.0), (0.62, 0.9), (0.95, 2.1), (0.75, 3.1), (0.0, 4.5)], 6);
    for (i, a) in ring(7) {
        m.turned(polar(1.5, a) + Vec3::Y * (3.6 + (i * 3 % 5) as f32 * 0.5), Quat::from_rotation_y(a) * Quat::from_rotation_z(0.3), |m| m.lathe(&[(0.0, -0.3), (0.13, 0.0), (0.0, 0.45)], 5));
    }
    // Rings around it, like a great clock.
    for (r, tilt, turn, thick) in [(2.5, 0.35, 0.0, 0.1), (2.85, -0.5, 1.2, 0.08), (3.2, 1.35, 0.5, 0.11f32)] {
        m.turned(Vec3::Y * 5.5, Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt), |m| {
            m.paint(Gold, t.metal);
            m.lathe(&[(r, -thick), (r + 0.16, -thick), (r + 0.16, thick), (r, thick), (r, -thick)], 44);
            m.paint(Gold, t.trim);
            for (i, a) in ring(24) {
                let long = if i % 6 == 0 { 0.42 } else { 0.22 };
                m.turned(polar(r + 0.14, a), Quat::from_rotation_y(a), |m| m.block(vec3(0.0, 0.0, long * 0.5), vec3(0.09, thick * 1.2, long), 0.0));
            }
        });
    }
    m.paint(Gold, t.trim);
    m.lathe_at(Vec3::Y * 8.6, &[(0.0, -0.3), (0.25, 0.1), (0.5, 0.25), (0.2, 0.5), (0.12, 1.3), (0.24, 1.45), (0.07, 1.65), (0.0, 3.2)], 12);
    m.lamp(Vec3::Y * 5.4, t.glow, 40.0, 26.0);
    m.lamp(vec3(0.0, 1.6, 4.0), t.glow, 10.0, 10.0);
}

/// A hat with a soft brim and a band.
fn hat(m: &mut Maker, at: Vec3, size: f32, cloth: u32, band: u32, tall: f32) {
    m.turned(at, Quat::from_rotation_x(0.10) * Quat::from_rotation_z(0.05), |m| {
        m.scaled(Vec3::ZERO, vec3(size, size, size * 1.12), |m| {
            m.paint(Plaster, cloth);
            m.lathe(&[(0.12, -0.012), (0.19, -0.008), (0.245, 0.018), (0.25, 0.03), (0.19, 0.016), (0.13, 0.012)], 24);
            m.lathe(&[(0.0, 0.0), (0.135, 0.0), (0.13, 0.05), (0.118, tall * 0.8), (0.085, tall), (0.03, tall * 0.84), (0.0, tall * 0.8)], 20);
            m.paint(Gold, band);
            m.lathe(&[(0.136, 0.008), (0.143, 0.01), (0.14, 0.045), (0.13, 0.047)], 20);
        });
    });
}

fn glove(m: &mut Maker, at: Vec3, s: f32, size: f32, color: u32) {
    m.turned(at, Quat::from_rotation_z(s * 0.2), |m| {
        m.scaled(Vec3::ZERO, Vec3::splat(size), |m| {
            m.paint(Polymer, color);
            m.lump(Vec3::ZERO, vec3(0.05, 0.055, 0.04), 1, 0.0, false);
            for k in 0..4 {
                let z = (k as f32 - 1.5) * 0.021;
                m.tube(&[(vec3(0.0, -0.03, z), 0.014), (vec3(-s * 0.01, -0.075, z * 1.1 + 0.008), 0.013), (vec3(-s * 0.03, -0.1, z * 1.1 + 0.014), 0.009)], 6);
            }
            m.tube(&[(vec3(0.0, 0.0, 0.035), 0.016), (vec3(-s * 0.02, -0.04, 0.06), 0.011)], 6);
            m.lathe_at(vec3(0.0, 0.045, 0.0), &[(0.045, 0.0), (0.062, 0.01), (0.058, 0.05), (0.04, 0.055)], 12);
        });
    });
}

/// What floats in all of them: two lights where eyes would be.
fn eyes(m: &mut Maker, y: f32, z: f32, wide: f32, size: f32, glow: u32) {
    m.paint(Plain, 0x050506);
    m.lump(vec3(0.0, y, z - size * 2.3), vec3(size * 4.4, size * 5.0, size * 3.0), 2, 0.0, false);
    m.paint(Glowing, glow);
    for s in [-1.0, 1.0] {
        m.turned(vec3(s * wide, y, z), Quat::from_rotation_z(s * 0.35), |m| m.lump(Vec3::ZERO, vec3(size * 1.5, size * 0.72, size * 0.6), 1, 0.0, false));
    }
}

/// The bones of somebody who is only clothes, for `Gait::clips`.
struct Bones {
    hem: u16,
    body: u16,
    chest: u16,
    head: u16,
    hat: u16,
    /// Left and right: arm, forearm, foot.
    arms: [[u16; 2]; 2],
    feet: [u16; 2],
}
/// Heights of the waist, the chest, the neck and the hat, and for one side the shoulder, the elbow and the foot.
fn bones(m: &mut Maker, waist: f32, chest: f32, neck: f32, hat: f32, arm: Vec3, elbow: Vec3, foot: f32) -> Bones {
    let root = m.bone("Root", None, Vec3::ZERO);
    let body = m.bone("Body", Some(root), vec3(0.0, waist, 0.0));
    let hem = m.bone("Hem", Some(body), vec3(0.0, waist - 0.12, 0.0));
    m.swings(&[hem], vec3(0.0, -waist * 0.5, 0.0), 120.0, 7.0, 0.5);
    let chest = m.bone("Chest", Some(body), vec3(0.0, chest, 0.0));
    let head = m.bone("Head", Some(chest), vec3(0.0, neck, 0.0));
    let hat = m.bone("Hat", Some(head), vec3(0.0, hat, 0.0));
    let side = |m: &mut Maker, s: f32, names: [&'static str; 3]| {
        let flip = vec3(s, 1.0, 1.0);
        let a = m.bone(names[0], Some(chest), arm * flip);
        let f = m.bone(names[1], Some(a), elbow * flip);
        ([a, f], m.bone(names[2], Some(root), vec3(s * foot, 0.08, 0.0)))
    };
    let (left, lf) = side(m, 1.0, ["LeftArm", "LeftFore", "LeftFoot"]);
    let (right, rf) = side(m, -1.0, ["RightArm", "RightFore", "RightFoot"]);
    Bones { hem, body, chest, head, hat, arms: [left, right], feet: [lf, rf] }
}
/// Boots with nobody in them.
fn boots(m: &mut Maker, b: &Bones, apart: f32, size: f32, trim: u32) {
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        m.on(b.feet[i]);
        m.scaled(vec3(s * apart, 0.0, 0.0), Vec3::splat(size), |m| {
            m.paint(Walnut, 0x3a2a20);
            m.lathe(&[(0.0, 0.05), (0.052, 0.06), (0.056, 0.14), (0.068, 0.27), (0.082, 0.36), (0.075, 0.37), (0.05, 0.30), (0.0, 0.29)], 14);
            m.lump(vec3(0.0, 0.062, 0.075), vec3(0.058, 0.054, 0.125), 2, 0.0, false);
            m.lump(vec3(0.0, 0.06, -0.01), vec3(0.055, 0.06, 0.07), 1, 0.0, false);
            m.paint(Iron, 0x1c1716);
            m.block(vec3(0.0, 0.014, 0.085), vec3(0.108, 0.028, 0.21), 0.012);
            m.block(vec3(0.0, 0.02, -0.035), vec3(0.095, 0.04, 0.075), 0.01);
            m.paint(Gold, trim);
            m.lathe_at(Vec3::Y * 0.325, &[(0.076, 0.0), (0.086, 0.002), (0.088, 0.022), (0.078, 0.024)], 14);
            m.cube(vec3(0.0, 0.115, 0.07), vec3(0.05, 0.03, 0.02));
        });
    }
}

fn coat_runner(m: &mut Maker) {
    let t = coat(m);
    let b = bones(m, 0.9, 1.0, 1.39, 1.53, vec3(0.2, 1.27, 0.0), vec3(0.3, 0.98, 0.07), 0.105);
    boots(m, &b, 0.105, 0.98, t.trim);
    m.on_cloth(&[(0.36, b.hem), (0.84, b.body), (1.12, b.chest)]);
    m.paint(Plaster, t.cloth);
    // The coat hangs open at the bottom and narrows to nothing behind.
    drape(m, &[(0.33, 0.325, 0.30, -0.06), (0.42, 0.30, 0.265, -0.035), (0.55, 0.235, 0.20, 0.0), (0.80, 0.19, 0.155, 0.01), (0.92, 0.18, 0.145, 0.01), (1.10, 0.215, 0.15, 0.0), (1.26, 0.235, 0.14, -0.005), (1.34, 0.17, 0.115, 0.0), (1.38, 0.10, 0.09, 0.01)], 8.0, 0.13, 40);
    m.on(b.hem);
    m.paint(Glowing, t.glow);
    m.lathe_at(vec3(0.0, 0.30, -0.02), &[(0.0, 0.0), (0.05, 0.06), (0.11, 0.2), (0.0, 0.26)], 9);
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        m.on(b.chest);
        // Collar, sleeves and hands.
        m.paint(Plaster, t.cloth);
        m.turned(vec3(s * 0.085, 1.40, 0.075), Quat::from_rotation_y(s * 0.5) * Quat::from_rotation_z(s * -0.25), |m| m.plate(&[vec2(-0.05, -0.08), vec2(0.05, -0.06), vec2(0.07, 0.07), vec2(-0.03, 0.09)], Vec3::ZERO, 0.022));
        m.turned(vec3(s * 0.07, 1.2, 0.145), Quat::from_rotation_x(-0.12) * Quat::from_rotation_z(s * 0.3), |m| m.plate(&[vec2(-0.045, 0.12), vec2(0.0, -0.13), vec2(0.05, 0.0), vec2(0.045, 0.13)], Vec3::ZERO, 0.02));
        let [arm, fore] = b.arms[i];
        m.on_cloth(&[(0.95, fore), (1.03, arm), (1.22, arm), (1.29, b.chest)]);
        m.tube(&[(vec3(s * 0.2, 1.27, 0.0), 0.075), (vec3(s * 0.285, 1.1, 0.02), 0.07), (vec3(s * 0.3, 0.97, 0.1), 0.066), (vec3(s * 0.25, 0.94, 0.25), 0.072)], 12);
        m.on(fore);
        m.paint(Gold, t.trim);
        m.turned(vec3(s * 0.248, 0.94, 0.245), Quat::from_rotation_x(1.25), |m| m.lathe(&[(0.06, -0.012), (0.079, -0.012), (0.079, 0.016), (0.055, 0.016)], 12));
        m.turned(vec3(s * 0.235, 0.945, 0.33), Quat::from_rotation_x(-1.35), |m| glove(m, Vec3::ZERO, s, 1.0, 0x1e1a1a));
        m.on(b.chest);
        for k in 0..3 {
            m.paint(Gold, t.trim);
            m.turned(vec3(s * 0.05, 1.06 - k as f32 * 0.13, 0.155 + k as f32 * 0.012), Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.0, 0.0), (0.016, 0.0), (0.012, 0.01), (0.0, 0.008)], 9));
        }
        m.paint(Plaster, t.trim);
        m.block(vec3(s * 0.2, 1.335, 0.0), vec3(0.11, 0.02, 0.06), 0.005);
    }
    m.on(b.body);
    m.paint(Walnut, 0x2c1e18);
    m.scaled(vec3(0.0, 0.88, 0.01), vec3(1.0, 1.0, 0.82), |m| m.lathe(&[(0.18, 0.0), (0.2, 0.004), (0.2, 0.05), (0.18, 0.054)], 24));
    m.paint(Gold, t.trim);
    m.cube(vec3(0.0, 0.907, 0.176), vec3(0.07, 0.065, 0.02));
    m.on(b.chest);
    // A scarf in the colour of the light, and its loose end.
    m.paint(Plaster, t.metal);
    let scarf: Vec<(Vec3, f32)> = (0..=14).map(|i| { let a = i as f32 / 14.0 * TAU; (vec3(a.sin() * 0.115, 1.375 + a.cos() * 0.015, a.cos() * 0.1 + 0.01), 0.036) }).collect();
    m.tube(&scarf, 8);
    let scarf = m.bone("Scarf", Some(b.chest), vec3(-0.06, 1.36, -0.1));
    let end = [scarf, m.bone("ScarfEnd", Some(scarf), vec3(-0.12, 1.27, -0.31))];
    m.swings(&end, vec3(-0.05, -0.10, -0.21), 30.0, 4.0, 1.0);
    m.on_way([(vec3(-0.06, 1.36, -0.1), end[0]), (vec3(-0.17, 1.17, -0.52), end[1])]);
    m.tube(&[(vec3(-0.06, 1.36, -0.1), 0.035), (vec3(-0.13, 1.32, -0.24), 0.034), (vec3(-0.11, 1.22, -0.38), 0.03), (vec3(-0.17, 1.17, -0.52), 0.016)], 7);
    m.on(b.head);
    eyes(m, 1.47, 0.115, 0.042, 0.019, t.glow);
    m.on(b.hat);
    hat(m, vec3(0.0, 1.53, 0.0), 0.92, 0x241d1e, t.trim, 0.15);
    Gait { speed: 3.7, seconds: 0.50, lift: 0.15, hips: 0.85, swing: 34.0, left: 1.0, heavy: 0.0 }.clips(m);
    Gait::empties(m, 1.7);
}

fn coat_bruiser(m: &mut Maker) {
    let t = coat(m);
    let b = bones(m, 0.96, 1.08, 1.74, 1.94, vec3(0.46, 1.56, 0.0), vec3(0.655, 1.14, 0.12), 0.18);
    boots(m, &b, 0.18, 1.35, t.trim);
    m.on_cloth(&[(0.42, b.hem), (0.92, b.body), (1.2, b.chest)]);
    m.paint(Plaster, t.cloth);
    drape(m, &[(0.38, 0.47, 0.41, -0.06), (0.48, 0.43, 0.37, -0.035), (0.75, 0.38, 0.31, 0.0), (1.05, 0.40, 0.31, 0.02), (1.35, 0.50, 0.33, 0.01), (1.58, 0.52, 0.30, -0.01), (1.70, 0.36, 0.24, 0.0), (1.76, 0.18, 0.16, 0.03)], 9.0, 0.10, 48);
    m.on(b.hem);
    m.paint(Glowing, t.glow);
    m.lathe_at(vec3(0.0, 0.34, -0.03), &[(0.0, 0.0), (0.08, 0.08), (0.18, 0.22), (0.0, 0.3)], 9);
    m.on(b.chest);
    // A breastplate like the door of a stove.
    m.paint(Iron, 0x3a3436);
    m.turned(vec3(0.0, 1.3, 0.27), Quat::from_rotation_x(PI * 0.5), |m| {
        m.lathe(&[(0.0, 0.0), (0.27, 0.0), (0.26, 0.07), (0.2, 0.09), (0.19, 0.06), (0.0, 0.06)], 22);
        m.paint(Glowing, t.glow);
        m.lathe(&[(0.185, 0.062), (0.0, 0.066)], 22);
        m.paint(Iron, 0x2a2628);
        for k in 0..5 {
            m.block(vec3((k as f32 - 2.0) * 0.075, 0.08, 0.0), vec3(0.028, 0.03, 0.36 - (k as f32 - 2.0).abs() * 0.05), 0.004);
        }
        for (_, a) in ring(8) {
            m.paint(Gold, t.trim);
            m.lump(polar(0.232, a) + Vec3::Y * 0.085, Vec3::splat(0.017), 0, 0.0, false);
        }
    });
    for (i, s) in [1.0, -1.0].into_iter().enumerate() {
        let [arm, fore] = b.arms[i];
        m.on_cloth(&[(1.06, fore), (1.22, arm)]);
        m.paint(Plaster, t.cloth);
        m.tube(&[(vec3(s * 0.44, 1.56, 0.0), 0.15), (vec3(s * 0.64, 1.28, 0.05), 0.14), (vec3(s * 0.66, 1.05, 0.18), 0.12)], 14);
        m.on(arm);
        m.paint(Gold, t.metal);
        m.lump(vec3(s * 0.48, 1.64, 0.0), vec3(0.2, 0.12, 0.19), 2, 0.0, false);
        m.paint(Gold, t.trim);
        m.turned(vec3(s * 0.48, 1.62, 0.0), Quat::from_rotation_z(s * -0.35), |m| m.lathe(&[(0.18, -0.02), (0.215, -0.015), (0.215, 0.015), (0.18, 0.02)], 20));
        // Fists of iron.
        m.on(fore);
        m.at(vec3(s * 0.64, 0.84, 0.30), 0.0, |m| {
            m.paint(Iron, 0x45403e);
            m.cube(Vec3::ZERO, vec3(0.24, 0.24, 0.24));
            for k in 0..4 {
                m.vary(0.06);
                m.cube(vec3((k as f32 - 1.5) * 0.062, -0.02, 0.15), vec3(0.056, 0.17, 0.1));
                m.paint(Iron, 0x45403e);
            }
            m.cube(vec3(-s * 0.14, 0.0, 0.07), vec3(0.06, 0.09, 0.17));
            m.paint(Gold, t.trim);
            m.turned(vec3(0.0, 0.15, -0.05), Quat::from_rotation_x(-0.5), |m| m.lathe(&[(0.12, -0.04), (0.16, -0.03), (0.17, 0.05), (0.13, 0.07)], 16));
        });
        m.on(b.chest);
        m.paint(Plaster, t.cloth);
        m.turned(vec3(s * 0.15, 1.78, 0.1), Quat::from_rotation_y(s * 0.5) * Quat::from_rotation_z(s * -0.35), |m| m.plate(&[vec2(-0.08, -0.1), vec2(0.09, -0.08), vec2(0.1, 0.08), vec2(-0.05, 0.1)], Vec3::ZERO, 0.03));
    }
    m.on(b.body);
    m.paint(Walnut, 0x2c1e18);
    m.scaled(vec3(0.0, 0.94, 0.0), vec3(1.0, 1.0, 0.82), |m| m.lathe(&[(0.37, 0.0), (0.405, 0.005), (0.405, 0.1), (0.37, 0.105)], 28));
    m.paint(Gold, t.trim);
    m.cube(vec3(0.0, 0.99, 0.335), vec3(0.14, 0.12, 0.03));
    m.on(b.head);
    eyes(m, 1.86, 0.16, 0.055, 0.025, t.glow);
    // A round hat.
    m.on(b.hat);
    m.turned(vec3(0.0, 1.94, 0.02), Quat::from_rotation_x(0.08), |m| {
        m.paint(Plaster, 0x1e1a1c);
        m.lathe(&[(0.14, -0.01), (0.22, 0.0), (0.245, 0.03), (0.235, 0.035), (0.16, 0.02)], 24);
        m.lathe(&[(0.165, 0.0), (0.168, 0.07), (0.14, 0.14), (0.08, 0.185), (0.0, 0.195)], 22);
        m.paint(Gold, t.trim);
        m.lathe(&[(0.166, 0.012), (0.176, 0.014), (0.176, 0.05), (0.166, 0.052)], 22);
    });
    Gait { speed: 3.7, seconds: 0.62, lift: 0.17, hips: 0.95, swing: 30.0, left: 1.0, heavy: 0.45 }.clips(m);
    Gait::empties(m, 2.1);
}

fn coat_mender(m: &mut Maker) {
    let t = coat(m);
    let b = bones(m, 0.9, 1.0, 1.42, 1.5, vec3(0.17, 1.22, 0.02), vec3(0.27, 1.13, 0.13), 0.09);
    boots(m, &b, 0.09, 0.9, t.trim);
    m.on_cloth(&[(0.34, b.hem), (0.84, b.body), (1.12, b.chest)]);
    m.paint(Plaster, 0xb8a888);
    m.vary(0.03);
    drape(m, &[(0.31, 0.285, 0.265, -0.05), (0.42, 0.25, 0.225, -0.025), (0.65, 0.2, 0.17, 0.0), (1.0, 0.16, 0.13, 0.01), (1.3, 0.16, 0.115, 0.0), (1.4, 0.09, 0.08, 0.0)], 7.0, 0.13, 36);
    m.paint(Glowing, t.glow);
    m.on(b.hem);
    m.lathe_at(vec3(0.0, 0.28, -0.02), &[(0.0, 0.0), (0.05, 0.06), (0.1, 0.2), (0.0, 0.26)], 9);
    m.on(b.chest);
    // A short cloak and a deep hood.
    m.paint(Plaster, t.cloth);
    drape(m, &[(0.78, 0.33, 0.27, -0.04), (0.98, 0.3, 0.235, -0.03), (1.2, 0.255, 0.18, -0.01), (1.35, 0.17, 0.13, 0.0), (1.42, 0.1, 0.1, 0.01)], 7.0, 0.12, 40);
    m.on(b.hat);
    m.lump(vec3(0.0, 1.55, -0.055), vec3(0.155, 0.185, 0.15), 3, 0.03, false);
    let rim: Vec<(Vec3, f32)> = (0..=18).map(|i| { let a = (i as f32 / 18.0 - 0.5) * 5.0; (vec3(a.sin() * 0.125, 1.53 + a.cos() * 0.16 + if a.abs() < 0.2 { 0.02 } else { 0.0 }, 0.05 + a.cos() * 0.035), 0.03) }).collect();
    m.tube(&rim, 8);
    m.tube(&[(vec3(0.0, 1.70, -0.08), 0.06), (vec3(0.0, 1.72, -0.2), 0.04), (vec3(0.02, 1.64, -0.3), 0.015)], 8);
    m.on(b.head);
    eyes(m, 1.53, 0.10, 0.04, 0.018, t.glow);
    m.on(b.chest);
    m.paint(Gold, t.trim);
    m.turned(vec3(0.0, 1.36, 0.125), Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.0, 0.0), (0.04, 0.0), (0.035, 0.015), (0.0, 0.02)], 12));
    m.on(b.arms[0][0]);
    m.paint(Plaster, t.cloth);
    m.tube(&[(vec3(0.17, 1.22, 0.02), 0.06), (vec3(0.27, 1.12, 0.12), 0.06), (vec3(0.27, 1.16, 0.27), 0.07)], 10);
    m.turned(vec3(0.27, 1.18, 0.33), Quat::from_rotation_x(-1.1), |m| glove(m, Vec3::ZERO, 1.0, 0.95, 0x2a2422));
    m.paint(Gold, t.metal);
    m.bar(vec3(0.27, 0.42, 0.38), vec3(0.27, 1.98, 0.38), 0.016, 8);
    m.tube(&[(vec3(0.27, 1.97, 0.38), 0.016), (vec3(0.25, 2.08, 0.4), 0.016), (vec3(0.17, 2.1, 0.45), 0.015), (vec3(0.12, 2.02, 0.48), 0.012)], 7);
    let lamp = m.bone("Lamp", Some(b.arms[0][0]), vec3(0.12, 2.02, 0.48));
    m.swings(&[lamp], vec3(0.0, -0.3, 0.0), 40.0, 2.0, 0.8);
    lantern(m, vec3(0.12, 1.66, 0.48), 0.42, t.glow, 0x4a3a28);
    Gait { speed: 3.7, seconds: 0.50, lift: 0.13, hips: 0.85, swing: 24.0, left: 0.16, heavy: 0.0 }.clips(m);
    Gait::empties(m, 1.8);
}

fn gutter_golem(m: &mut Maker) {
    let root = m.bone("Root", None, Vec3::ZERO);
    let body = m.bone("Body", Some(root), vec3(0.0, 0.6, 0.0));
    let chest = m.bone("Chest", Some(body), vec3(0.0, 0.92, 0.0));
    let head = m.bone("Head", Some(chest), vec3(0.02, 1.46, 0.1));
    let moss = [0x2a3a22, 0x3c5430, 0x546e3c];
    // A body of bricks that hardly holds together.
    for i in 0..58 {
        let y = m.r(0.55, 1.45);
        let a = i as f32 * 2.4;
        m.on(if y < 0.9 { body } else { chest });
        let r = 0.36 + 0.16 * ((y - 0.5) * 2.6).sin();
        let c = m.pick(&[0x7c4236, 0x8a5a44, 0x5d3a3c, 0x6a6662]);
        m.paint(if c == 0x6a6662 { Stone } else { Bricks }, c);
        m.vary(0.12);
        let (tilt, size) = (Quat::from_rotation_y(a + 0.3) * Quat::from_rotation_x(m.r(-0.3, 0.3)) * Quat::from_rotation_z(m.r(-0.35, 0.35)), vec3(m.r(0.2, 0.3), m.r(0.1, 0.14), 0.16));
        m.turned(polar(r, a) * vec3(1.15, 1.0, 0.9) + Vec3::Y * y, tilt, |m| m.block(Vec3::ZERO, size, 0.015));
    }
    m.on(chest);
    m.paint(Glowing, 0xff7a2a);
    m.lump(vec3(0.0, 1.0, 0.0), vec3(0.42, 0.48, 0.34), 2, 0.1, true);
    // The lid of a manhole on the chest.
    m.turned(vec3(0.0, 1.08, 0.46), Quat::from_rotation_x(PI * 0.5 - 0.1), |m| {
        m.paint(Iron, 0x45474a);
        m.lathe(&[(0.0, -0.04), (0.3, -0.04), (0.3, 0.03), (0.26, 0.04), (0.0, 0.03)], 22);
        for (_, a) in ring(8) {
            m.turned(polar(0.16, a) + Vec3::Y * 0.045, Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.04, 0.03, 0.16), 0.006));
        }
        m.lathe(&[(0.07, 0.03), (0.06, 0.06), (0.0, 0.065)], 12);
    });
    for (s, names) in [(1.0, ["LeftLeg", "LeftFoot", "LeftArm", "LeftFore"]), (-1.0, ["RightLeg", "RightFoot", "RightArm", "RightFore"])] {
        // Legs of stone, arms of pipe.
        let arm = m.bone(names[2], Some(chest), vec3(s * 0.42, 1.36, 0.0));
        let fore = m.bone(names[3], Some(arm), vec3(s * 0.79, 1.06, 0.09));
        let foot = m.bone(names[1], Some(root), vec3(s * 0.28, 0.14, 0.02));
        m.bone(names[0], Some(body), vec3(s * 0.25, 0.62, 0.0));
        m.paint(Stone, 0x66625e);
        m.lump(vec3(s * 0.25, 0.42, 0.0), vec3(0.16, 0.24, 0.17), 2, 0.12, true);
        m.on(foot);
        m.lump(vec3(s * 0.28, 0.12, 0.06), vec3(0.19, 0.13, 0.25), 2, 0.12, true);
        m.on_cloth(&[(1.0, fore), (1.12, arm)]);
        m.paint(Steel, 0x7c5a3c);
        m.tube(&[(vec3(s * 0.42, 1.36, 0.0), 0.10), (vec3(s * 0.68, 1.3, 0.04), 0.10), (vec3(s * 0.78, 1.16, 0.06), 0.10), (vec3(s * 0.8, 0.86, 0.14), 0.09)], 12);
        for p in [vec3(s * 0.52, 1.34, 0.02), vec3(s * 0.79, 1.04, 0.09)] {
            m.on(arm);
            m.paint(Iron, 0x3a3c3e);
            m.lump(p, vec3(0.13, 0.13, 0.13), 1, 0.0, false);
        }
        m.on(fore);
        m.paint(Stone, 0x716c66);
        m.lump(vec3(s * 0.82, 0.62, 0.2), vec3(0.2, 0.22, 0.2), 2, 0.14, true);
        for k in 0..3 {
            m.lump(vec3(s * (0.74 + k as f32 * 0.09), 0.46, 0.33), vec3(0.055, 0.11, 0.07), 1, 0.1, true);
        }
        m.on(chest);
        m.crown(vec3(s * 0.36, 1.5, -0.08), vec3(0.2, 0.09, 0.18), 46, 0.07, &moss);
    }
    // A street lamp for a head.
    m.on(head);
    m.turned(vec3(0.02, 1.46, 0.1), Quat::from_rotation_x(0.22) * Quat::from_rotation_z(-0.12), |m| {
        m.paint(Iron, 0x2c3431);
        m.post(vec3(0.0, -0.1, 0.0), 0.07, 0.05, 0.22, 10);
        lantern(m, vec3(0.0, 0.12, 0.0), 0.78, 0xffb04a, 0x2c3431);
        m.paint(Plain, 0x0a0806);
        for s in [-1.0, 1.0] {
            m.turned(vec3(s * 0.055, 0.34, 0.135), Quat::from_rotation_z(s * 0.4), |m| m.block(Vec3::ZERO, vec3(0.06, 0.022, 0.02), 0.0));
        }
    });
    m.lamp(vec3(0.0, 1.8, 0.3), 0xff9a40, 3.0, 4.5);
    Gait { speed: 3.4, seconds: 0.78, lift: 0.18, hips: 0.55, swing: 24.0, left: 1.0, heavy: 0.6 }.clips(m);
    Gait::breaks(m, 2.0);
}

fn boiler_giant(m: &mut Maker) {
    let copper = 0x9a5a34;
    let root = m.bone("Root", None, Vec3::ZERO);
    let body = m.bone("Body", Some(root), vec3(0.0, 1.8, 0.0));
    let chest = m.bone("Chest", Some(body), vec3(0.0, 2.0, 0.0));
    // The boiler, lying a little back.
    m.turned(vec3(0.0, 2.7, 0.0), Quat::from_rotation_x(-0.12), |m| {
        m.paint(Steel, copper);
        m.lathe(&[(0.0, -1.35), (0.7, -1.3), (1.15, -1.0), (1.3, -0.6), (1.32, 0.7), (1.15, 1.15), (0.7, 1.45), (0.0, 1.55)], 32);
        for y in [-0.62, 0.05, 0.72] {
            m.paint(Iron, 0x35302e);
            m.lathe(&[(1.3, y - 0.09), (1.4, y - 0.09), (1.4, y + 0.09), (1.3, y + 0.09)], 32);
            m.paint(Gold, BRASS);
            for (_, a) in ring(26) {
                m.lump(polar(1.41, a) + Vec3::Y * y, Vec3::splat(0.045), 0, 0.0, false);
            }
        }
        // The mouth, with teeth of iron and fire behind.
        m.paint(Iron, 0x2a2626);
        m.scaled(vec3(0.0, -0.28, 1.24), vec3(1.25, 0.72, 1.0), |m| m.turned(Vec3::ZERO, Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.0, 0.0), (0.66, 0.0), (0.66, 0.2), (0.54, 0.24), (0.5, 0.06), (0.0, 0.06)], 24)));
        m.paint(Glowing, 0xff6a1e);
        m.scaled(vec3(0.0, -0.28, 1.32), vec3(1.25, 0.72, 1.0), |m| m.turned(Vec3::ZERO, Quat::from_rotation_x(PI * 0.5), |m| m.lathe(&[(0.5, 0.0), (0.0, 0.02)], 24)));
        for i in 0..8 {
            let x = (i as f32 - 3.5) * 0.15;
            m.paint(Iron, 0x4a4442);
            for s in [-1.0, 1.0] {
                let y = s * 0.36 * (1.0 - (x / 0.68).powi(2)).max(0.0).sqrt();
                m.turned(vec3(x, -0.28 + y * 0.92, 1.43), Quat::from_rotation_z(if s > 0.0 { PI } else { 0.0 }), |m| m.lathe(&[(0.07, 0.0), (0.05, 0.1), (0.0, 0.24)], 6));
            }
        }
        for s in [-1.0, 1.0] {
            // Two gauges for eyes.
            m.turned(vec3(s * 0.48, 0.52, 1.18), Quat::from_rotation_y(s * 0.36) * Quat::from_rotation_x(-0.1), |m| {
                gauge(m, Vec3::ZERO, 0.3);
                m.paint(Glowing, 0xffb040);
                m.lump(vec3(0.0, 0.0, 0.03), vec3(0.12, 0.12, 0.05), 1, 0.0, false);
                m.paint(Iron, 0x35302e);
                m.turned(vec3(0.0, 0.27, 0.1), Quat::from_rotation_z(s * 0.35), |m| m.cube(Vec3::ZERO, vec3(0.66, 0.14, 0.24)));
            });
            m.paint(Steel, 0x8a6a3a);
            m.tube(&[(vec3(s * 0.6, 1.2, -0.5), 0.2), (vec3(s * 0.7, 1.9, -0.62), 0.2), (vec3(s * 0.8, 2.15, -0.64), 0.2)], 14);
            m.paint(Iron, 0x35302e);
            m.lathe_at(vec3(s * 0.8, 2.12, -0.64), &[(0.2, 0.0), (0.3, 0.02), (0.3, 0.16), (0.2, 0.18), (0.17, 0.0), (0.0, 0.0)], 14);
            m.paint(Glowing, 0xff6a1e);
            m.lathe_at(vec3(s * 0.8, 2.16, -0.64), &[(0.17, 0.0), (0.0, 0.02)], 12);
        }
        for i in 0..5 {
            m.paint(Steel, if i % 2 == 0 { 0x8a6a3a } else { 0x6a4a38 });
            let x = (i as f32 - 2.0) * 0.42;
            m.tube(&[(vec3(x, 1.25, -0.72), 0.085), (vec3(x * 1.1, 0.9, -1.44), 0.085), (vec3(x * 1.1, -0.5, -1.5), 0.085), (vec3(x, -0.95, -1.05), 0.085)], 9);
        }
    });
    for s in [-1.0, 1.0] {
        // Short, strong legs.
        let names = if s > 0.0 { ["LeftLeg", "LeftFoot", "LeftArm", "LeftFore"] } else { ["RightLeg", "RightFoot", "RightArm", "RightFore"] };
        let arm = m.bone(names[2], Some(chest), vec3(s * 1.5, 3.4, 0.0));
        let fore = m.bone(names[3], Some(arm), vec3(s * 2.13, 2.35, 0.2));
        let foot = m.bone(names[1], Some(root), vec3(s * 0.95, 0.3, 0.0));
        m.bone(names[0], Some(body), vec3(s * 0.7, 1.75, 0.0));
        m.paint(Iron, 0x3e3836);
        m.tube(&[(vec3(s * 0.7, 1.75, 0.0), 0.36), (vec3(s * 0.95, 1.05, 0.15), 0.32), (vec3(s * 0.95, 0.4, 0.0), 0.28)], 14);
        m.paint(Gold, BRASS);
        m.lump(vec3(s * 0.96, 1.05, 0.2), Vec3::splat(0.36), 2, 0.0, false);
        m.paint(Iron, 0x35302e);
        m.on(foot);
        m.cube(vec3(s * 0.98, 0.2, 0.18), vec3(0.85, 0.4, 1.3));
        for k in 0..3 {
            m.cube(vec3(s * 0.98 + (k as f32 - 1.0) * 0.28, 0.16, 0.92), vec3(0.24, 0.3, 0.34));
        }
        // Arms with a piston, and fists like anvils.
        m.on(arm);
        m.paint(Gold, BRASS);
        m.lump(vec3(s * 1.5, 3.4, 0.0), Vec3::splat(0.46), 2, 0.0, false);
        m.paint(Iron, 0x3e3836);
        m.tube(&[(vec3(s * 1.6, 3.35, 0.0), 0.27), (vec3(s * 2.1, 2.6, 0.1), 0.25), (vec3(s * 2.15, 2.3, 0.3), 0.25)], 12);
        m.on(fore);
        m.paint(Steel, copper);
        m.tube(&[(vec3(s * 2.15, 2.4, 0.25), 0.34), (vec3(s * 2.15, 1.5, 0.7), 0.42)], 16);
        m.on_cloth(&[(1.9, fore), (3.1, arm)]);
        m.paint(Steel, 0xb0aca4);
        m.bar(vec3(s * 1.78, 3.1, 0.25), vec3(s * 1.95, 1.9, 0.75), 0.07, 9);
        m.on(fore);
        m.paint(Iron, 0x35302e);
        m.turned(vec3(s * 2.15, 1.15, 0.9), Quat::from_rotation_x(-0.45), |m| {
            m.cube(Vec3::ZERO, vec3(0.85, 0.72, 0.8));
            for k in 0..4 {
                m.cube(vec3((k as f32 - 1.5) * 0.21, -0.1, 0.48), vec3(0.19, 0.46, 0.3));
            }
            m.paint(Gold, BRASS);
            m.cube(vec3(0.0, 0.4, -0.02), vec3(0.95, 0.12, 0.9));
        });
    }
    m.lamp(vec3(0.0, 2.3, 2.4), 0xff6a1e, 16.0, 11.0);
    Gait { speed: 3.4, seconds: 1.3, lift: 0.42, hips: 1.6, swing: 20.0, left: 1.0, heavy: 1.0 }.clips(m);
    Gait::breaks(m, 3.4);
}

fn boon_ring(m: &mut Maker) {
    let c = m.choose(&[0xffc83a, 0x4ab8ff, 0xff5a4a, 0x6cf07a]);
    m.paint(Stone, 0x5c5856);
    m.lathe(&[(0.0, 0.0), (1.5, 0.0), (1.5, 0.08), (1.44, 0.12), (0.0, 0.12)], 32);
    m.paint(Gold, BRASS);
    for (r, w) in [(1.3, 0.09), (0.62, 0.06f32)] {
        m.lathe_at(Vec3::Y * 0.115, &[(r - w, 0.0), (r - w, 0.03), (r + w, 0.03), (r + w, 0.0)], 32);
    }
    for (i, a) in ring(12) {
        m.paint(if i % 3 == 0 { Glowing } else { Gold }, if i % 3 == 0 { c } else { BRASS });
        m.turned(polar(0.96, a) + Vec3::Y * 0.13, Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.08, 0.03, 0.42), 0.0));
    }
    m.paint(Glowing, c);
    m.lathe_at(Vec3::Y * 0.125, &[(1.04, 0.0), (1.04, 0.025), (1.1, 0.025), (1.1, 0.0)], 32);
    for (_, a) in ring(4) {
        m.paint(Gold, BRASS);
        m.tube(&[(polar(1.35, a) + Vec3::Y * 0.1, 0.06), (polar(1.5, a) + Vec3::Y * 0.5, 0.055), (polar(1.38, a) + Vec3::Y * 0.9, 0.04), (polar(1.16, a) + Vec3::Y * 1.15, 0.015)], 8);
    }
    m.lamp(vec3(0.0, 0.8, 0.0), c, 7.0, 7.0);
}

#[cfg(test)]
mod tests {
    /// How many triangles each piece has: cargo test -p railshot gaslight_counts -- --ignored --nocapture
    #[test]
    #[ignore]
    fn gaslight_counts() {
        for b in super::BLOCKS {
            for v in 1..=3 {
                let m = crate::kit::make(&crate::kit::model_name(b.name, v)).unwrap();
                println!("{:<16}{v} {:>7} {:.2} low {:.2}", b.name, m.mesh.indices.len() / 3, m.size, m.centre.y - m.size.y * 0.5);
            }
        }
    }
}
