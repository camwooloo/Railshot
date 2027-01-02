//! Old stones with magic in them, for matches seen from above: towers and hearts of two sides, and creatures of rock and moss.
//! All of it is made to be read from high up: broad tops, one clear colour for each side, and nothing so tall that it hides the way behind it.

use super::*;
use super::puppet::Gait;
use Material::*;

pub const BLOCKS: &[Block] = &[
    Block { name: "rune-tower", theme: "vale", about: "Stone tower with a floating crystal between four claws, 5.4 m, for the script tower. Variants: blue, red", make: rune_tower },
    Block { name: "rune-keep", theme: "vale", about: "Broad stone tower with a ring of runes around its crystal, 6.6 m, for gates and the script tower. Variants: blue, red", make: rune_keep },
    Block { name: "rune-heart", theme: "vale", about: "The heart of a base: a great crystal in a circle of standing stones, 7 m, for the script tower with core. Variants: blue, red", make: rune_heart },
    Block { name: "moss-golem", theme: "vale", about: "Creature of mossy boulders, 1.9 m. For the script camp. Variants change the colour of its eyes", make: moss_golem },
    Block { name: "elder-golem", theme: "vale", about: "Giant of rock with a grove on its back, 4.4 m. For the script camp, as the great one", make: elder_golem },
    Block { name: "rune-stone", theme: "vale", about: "Leaning stone with a glowing rune, 1.8 m, to mark ways and borders. Variants change colour and shape", make: rune_stone },
];

const STONE: [u32; 4] = [0xa39b8a, 0x8f897c, 0xb3aa96, 0x827d74];
const MOSS: [u32; 3] = [0x4c6a2c, 0x648a38, 0x86a84a];
struct Team {
    glow: u32,
    cloth: u32,
    metal: u32,
}
const TEAMS: [Team; 2] = [Team { glow: 0x1464e8, cloth: 0x24549a, metal: 0xc8a858 }, Team { glow: 0xe02408, cloth: 0x9a2a26, metal: 0xb08a5a }];
fn team(m: &Maker) -> &'static Team {
    &TEAMS[(m.variant as usize - 1) % 2]
}

/// A cut crystal with its middle here.
fn crystal(m: &mut Maker, at: Vec3, wide: f32, tall: f32, sides: usize) {
    m.lathe_at(at, &[(0.0, -tall * 0.5), (wide * 0.72, -tall * 0.2), (wide, tall * 0.06), (wide * 0.66, tall * 0.3), (0.0, tall * 0.5)], sides);
}
/// A sign of a few strokes, cut into a wall that looks along Z.
fn rune(m: &mut Maker, at: Vec3, size: f32, kind: usize) {
    let signs: [&[[f32; 4]]; 5] = [
        &[[0.0, -0.5, 0.0, 0.5], [0.0, 0.5, 0.3, 0.15], [0.0, 0.1, 0.3, -0.25]],
        &[[-0.25, -0.5, 0.0, 0.5], [0.25, -0.5, 0.0, 0.5], [-0.14, -0.1, 0.14, -0.1]],
        &[[-0.2, -0.5, -0.2, 0.5], [0.2, -0.5, 0.2, 0.5], [-0.2, 0.25, 0.2, -0.1]],
        &[[0.0, -0.5, 0.0, 0.5], [-0.28, 0.1, 0.0, 0.5], [0.28, 0.1, 0.0, 0.5]],
        &[[-0.25, 0.0, 0.0, 0.5], [0.0, 0.5, 0.25, 0.0], [0.25, 0.0, 0.0, -0.5], [0.0, -0.5, -0.25, 0.0]],
    ];
    for [x, y, a, b] in signs[kind % signs.len()] {
        m.beam(at + vec3(*x, *y, 0.0) * size, at + vec3(*a, *b, 0.0) * size, 0.13 * size, 0.06);
    }
}
fn moss(m: &mut Maker, at: Vec3, r: f32, count: usize) {
    m.crown(at, vec3(r, r * 0.4, r), count, 0.085, &MOSS);
}
/// Courses of cut stone around a middle, each a little different, so that the wall isn't smooth.
fn courses(m: &mut Maker, foot: f32, top: f32, low: f32, high: f32, sides: usize) {
    let rows = ((top - foot) / 0.42).round().max(1.0) as usize;
    let h = (top - foot) / rows as f32;
    m.paint(Stone, 0x5f5a50);
    m.lathe_at(Vec3::Y * foot, &[(0.0, 0.0), (low - 0.1, 0.0), (high - 0.1, top - foot), (0.0, top - foot)], sides * 2);
    for k in 0..rows {
        let r = low + (high - low) * (k as f32 + 0.5) / rows as f32;
        for (i, a) in ring(sides) {
            let c = STONE[(i * 7 + k * 3) % 4];
            m.paint(Stone, c);
            m.vary(0.07);
            let out = m.r(-0.03, 0.045);
            let wide = TAU * r / sides as f32 - 0.03;
            m.turned(polar(r - 0.1 + out, a + (k % 2) as f32 * PI / sides as f32) + Vec3::Y * (foot + (k as f32 + 0.5) * h), Quat::from_rotation_y(a + (k % 2) as f32 * PI / sides as f32), |m| m.block(Vec3::ZERO, vec3(wide, h - 0.03, 0.26), 0.035));
        }
    }
}
/// Steps with grass in the gaps.
fn steps(m: &mut Maker, rings: &[(f32, f32)], sides: usize) -> f32 {
    let mut y = 0.0;
    for (r, h) in rings {
        m.paint(Stone, 0x77726a);
        m.lathe_at(Vec3::Y * y, &[(0.0, 0.0), (r - 0.04, 0.0), (r - 0.04, h - 0.02), (0.0, h - 0.02)], sides * 2);
        for (i, a) in ring(sides) {
            m.paint(Stone, STONE[(i * 5 + (r * 10.0) as usize) % 4]);
            m.vary(0.06);
            let lift = m.r(-0.02, 0.02);
            m.turned(polar(r - 0.27, a) + Vec3::Y * (y + h * 0.5 + lift), Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(TAU * r / sides as f32 - 0.05, *h, 0.56), 0.05));
        }
        y += h;
    }
    y
}
/// Claws of stone with metal tips that reach up around what floats.
fn claws(m: &mut Maker, count: usize, foot: f32, r: f32, tall: f32, thick: f32, metal: u32) {
    for (i, a) in ring(count) {
        let a = a + PI / count as f32;
        let way = |u: f32| polar(r * (1.0 + 0.42 * (u * PI).sin() - 0.45 * u * u), a) + Vec3::Y * (foot + tall * u);
        for k in 0..5 {
            let (u, v) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
            m.paint(Stone, STONE[(i + k) % 4]);
            m.vary(0.05);
            let w = thick * (1.0 - u * 0.62);
            m.beam(way(u - 0.02), way(v + 0.02), w, w * 1.15);
        }
        m.paint(Gold, metal);
        m.tube(&[(way(0.93), thick * 0.26), (way(1.02), thick * 0.2), (way(1.17), 0.01)], 7);
        m.turned(way(0.3), Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(thick * 1.25, 0.12, thick * 1.35), 0.02));
    }
}
/// A cloth that hangs down a wall which looks along Z.
fn banner(m: &mut Maker, at: Vec3, w: f32, h: f32, t: &Team, kind: usize) {
    m.paint(Gold, t.metal);
    m.bar(at + vec3(-w * 0.62, 0.0, 0.05), at + vec3(w * 0.62, 0.0, 0.05), 0.045, 7);
    m.paint(Plaster, t.cloth);
    m.plate(&[vec2(-w * 0.5, 0.0), vec2(-w * 0.5, -h * 0.82), vec2(0.0, -h), vec2(w * 0.5, -h * 0.82), vec2(w * 0.5, 0.0)], at + Vec3::Z * 0.06, 0.05);
    m.paint(Gold, t.metal);
    rune(m, at + vec3(0.0, -h * 0.45, 0.1), w * 0.62, kind);
}

fn rune_tower(m: &mut Maker) {
    let t = team(m);
    let y = steps(m, &[(1.75, 0.26), (1.4, 0.24)], 12);
    courses(m, y, 2.9, 1.08, 0.78, 9);
    // The crown: corbels, a floor and merlons.
    for (i, a) in ring(8) {
        m.paint(Stone, STONE[i % 4]);
        m.turned(polar(0.86, a) + Vec3::Y * 2.86, Quat::from_rotation_y(a), |m| m.block(vec3(0.0, 0.0, 0.1), vec3(0.24, 0.34, 0.42), 0.04));
    }
    m.paint(Stone, 0xa8a08e);
    m.lathe_at(Vec3::Y * 3.0, &[(0.0, 0.0), (1.1, 0.0), (1.2, 0.08), (1.2, 0.24), (1.12, 0.3), (0.0, 0.3)], 16);
    for (i, a) in ring(8) {
        m.paint(Stone, STONE[(i + 1) % 4]);
        m.vary(0.05);
        m.turned(polar(1.03, a + PI / 8.0) + Vec3::Y * 3.45, Quat::from_rotation_y(a + PI / 8.0), |m| m.block(Vec3::ZERO, vec3(0.42, 0.34, 0.26), 0.05));
    }
    m.paint(Glowing, t.glow);
    m.lathe_at(Vec3::Y * 3.3, &[(0.5, 0.0), (0.5, 0.025), (0.62, 0.025), (0.62, 0.0)], 24);
    claws(m, 4, 3.28, 0.72, 1.35, 0.25, t.metal);
    m.paint(Glowing, t.glow);
    crystal(m, Vec3::Y * 4.45, 0.42, 1.55, 6);
    for (i, a) in ring(3) {
        crystal(m, polar(0.72, a + 0.4) + Vec3::Y * (4.05 + i as f32 * 0.3), 0.1, 0.36, 5);
    }
    // Runes and cloth on the sides, and moss at the foot.
    for (i, a) in ring(4) {
        m.turned(polar(0.93, a) + Vec3::Y * 1.75, Quat::from_rotation_y(a), |m| {
            if i % 2 == 0 {
                banner(m, vec3(0.0, 0.85, 0.06), 0.62, 1.5, t, i);
            } else {
                m.paint(Glowing, t.glow);
                rune(m, vec3(0.0, 0.0, 0.08), 0.75, i);
            }
        });
    }
    for a in [0.5, 2.2, 3.9, 5.3] {
        moss(m, polar(1.5, a) + Vec3::Y * 0.3, 0.3, 26);
    }
    m.lamp(Vec3::Y * 4.3, t.glow, 9.0, 9.0);
}

fn rune_keep(m: &mut Maker) {
    let t = team(m);
    let y = steps(m, &[(2.35, 0.28), (1.95, 0.26)], 15);
    courses(m, y, 3.3, 1.6, 1.22, 12);
    // Buttresses at four corners.
    for (i, a) in ring(4) {
        m.turned(polar(1.42, a + PI / 4.0), Quat::from_rotation_y(a + PI / 4.0), |m| {
            for (k, (h, w, d)) in [(1.0, 0.62, 0.95), (1.0, 0.54, 0.72), (0.9, 0.46, 0.5)].into_iter().enumerate() {
                m.paint(Stone, STONE[(i + k) % 4]);
                m.block(vec3(0.0, y + [0.5, 1.5, 2.4][k], d * 0.5 - 0.2), vec3(w, h, d), 0.06);
            }
            m.paint(Gold, t.metal);
            m.lathe_at(vec3(0.0, y + 2.85, 0.06), &[(0.0, 0.0), (0.16, 0.05), (0.1, 0.2), (0.0, 0.5)], 7);
        });
    }
    m.paint(Stone, 0xa8a08e);
    m.lathe_at(Vec3::Y * 3.3, &[(0.0, 0.0), (1.5, 0.0), (1.66, 0.1), (1.66, 0.32), (1.55, 0.4), (0.0, 0.4)], 20);
    for (i, a) in ring(12) {
        m.paint(Stone, STONE[(i * 3) % 4]);
        m.vary(0.05);
        m.turned(polar(1.46, a) + Vec3::Y * 3.87, Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.42, 0.38, 0.28), 0.05));
    }
    m.paint(Glowing, t.glow);
    m.lathe_at(Vec3::Y * 3.7, &[(0.72, 0.0), (0.72, 0.03), (0.9, 0.03), (0.9, 0.0)], 28);
    claws(m, 4, 3.66, 1.0, 1.7, 0.33, t.metal);
    m.paint(Glowing, t.glow);
    crystal(m, Vec3::Y * 5.2, 0.6, 2.1, 6);
    // A ring of runes that floats around it.
    m.turned(Vec3::Y * 5.05, Quat::from_rotation_x(0.16), |m| {
        m.paint(Gold, t.metal);
        m.lathe(&[(1.5, -0.05), (1.66, -0.05), (1.66, 0.05), (1.5, 0.05), (1.5, -0.05)], 36);
        for (i, a) in ring(10) {
            m.paint(Glowing, t.glow);
            m.turned(polar(1.67, a), Quat::from_rotation_y(a), |m| rune(m, Vec3::ZERO, 0.34, i));
        }
    });
    for (i, a) in ring(4) {
        m.turned(polar(1.46, a) + Vec3::Y * 2.0, Quat::from_rotation_y(a), |m| banner(m, vec3(0.0, 1.0, 0.05), 0.85, 1.9, t, i));
    }
    for a in [0.9, 2.4, 4.4, 5.6] {
        moss(m, polar(2.0, a) + Vec3::Y * 0.34, 0.36, 30);
    }
    m.lamp(Vec3::Y * 5.0, t.glow, 14.0, 12.0);
}

fn rune_heart(m: &mut Maker) {
    let t = team(m);
    let y = steps(m, &[(4.3, 0.26), (3.7, 0.24), (3.1, 0.22)], 24);
    // Lines of light run to the middle.
    m.paint(Glowing, t.glow);
    for (_, a) in ring(8) {
        m.turned(polar(1.95, a) + Vec3::Y * (y + 0.005), Quat::from_rotation_y(a), |m| m.block(Vec3::ZERO, vec3(0.11, 0.03, 1.5), 0.0));
    }
    m.lathe_at(Vec3::Y * y, &[(2.68, 0.0), (2.68, 0.025), (2.8, 0.025), (2.8, 0.0)], 40);
    // Eight standing stones, leaning in, with a rune each.
    for (i, a) in ring(8) {
        let tall = if i % 2 == 0 { 2.7 } else { 1.8 };
        m.turned(polar(3.35, a + PI / 8.0) + Vec3::Y * 0.4, Quat::from_rotation_y(a + PI / 8.0) * Quat::from_rotation_x(-0.1), |m| {
            m.paint(Stone, STONE[i % 4]);
            m.vary(0.05);
            let w = 0.46;
            m.plate(&[vec2(-w, 0.0), vec2(w, 0.0), vec2(w * 0.86, tall * 0.8), vec2(w * 0.3, tall), vec2(-w * 0.5, tall * 0.93), vec2(-w * 0.9, tall * 0.74)], Vec3::ZERO, 0.5);
            m.paint(Glowing, t.glow);
            for s in [1.0, -1.0] {
                m.turned(vec3(0.0, tall * 0.5, s * 0.25), Quat::from_rotation_y(if s > 0.0 { 0.0 } else { PI }), |m| rune(m, Vec3::ZERO, 0.62, i));
            }
            moss(m, vec3(-w * 0.2, tall * 0.94, 0.0), 0.34, 22);
        });
    }
    // A bowl of stone and gold, and the heart above it.
    courses(m, y, y + 0.85, 1.35, 1.15, 11);
    m.paint(Gold, t.metal);
    m.lathe_at(Vec3::Y * (y + 0.85), &[(0.0, 0.0), (1.2, 0.0), (1.42, 0.14), (1.42, 0.26), (1.2, 0.24), (0.6, 0.08), (0.0, 0.08)], 28);
    claws(m, 6, y + 0.95, 1.2, 1.9, 0.3, t.metal);
    m.paint(Glowing, t.glow);
    crystal(m, Vec3::Y * 4.15, 1.0, 4.2, 7);
    for (i, a) in ring(9) {
        crystal(m, polar(1.75 + (i % 2) as f32 * 0.25, a) + Vec3::Y * (3.9 + (i * 4 % 9) as f32 * 0.22), 0.16, 0.62, 5);
    }
    for (r, tilt, turn) in [(2.15, 0.3, 0.0), (2.45, -0.38, 1.1f32)] {
        m.turned(Vec3::Y * 4.3, Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt), |m| {
            m.paint(Gold, t.metal);
            m.lathe(&[(r, -0.06), (r + 0.14, -0.06), (r + 0.14, 0.06), (r, 0.06), (r, -0.06)], 44);
            m.paint(Glowing, t.glow);
            for (i, a) in ring(8) {
                m.turned(polar(r + 0.15, a), Quat::from_rotation_y(a), |m| rune(m, Vec3::ZERO, 0.36, i));
            }
        });
    }
    for (_, a) in ring(11) {
        moss(m, polar(4.0, a + 0.2) + Vec3::Y * 0.3, 0.34, 20);
    }
    m.lamp(Vec3::Y * 4.2, t.glow, 26.0, 18.0);
}

fn rune_stone(m: &mut Maker) {
    let c = m.choose(&[0xffc85a, 0x5ac8ff, 0x9be36a]);
    let (tall, lean) = (m.r(1.5, 1.9), m.r(-0.12, 0.12));
    m.turned(Vec3::Y * -0.05, Quat::from_rotation_z(lean) * Quat::from_rotation_x(-0.08), |m| {
        m.paint(Stone, 0x8f897c);
        m.vary(0.06);
        m.plate(&[vec2(-0.4, 0.0), vec2(0.38, 0.0), vec2(0.34, tall * 0.76), vec2(0.1, tall), vec2(-0.24, tall * 0.9), vec2(-0.38, tall * 0.6)], Vec3::ZERO, 0.36);
        m.paint(Glowing, c);
        let kind = m.variant as usize;
        rune(m, vec3(0.0, tall * 0.56, 0.18), 0.55, kind);
        moss(m, vec3(-0.1, tall * 0.93, 0.0), 0.26, 24);
    });
    for a in [0.3, 2.0, 4.2] {
        m.paint(Stone, 0x7d776c);
        m.lump(polar(0.5, a) + Vec3::Y * 0.08, vec3(0.2, 0.14, 0.17), 1, 0.16, true);
        moss(m, polar(0.42, a + 0.7) + Vec3::Y * 0.06, 0.24, 14);
    }
}

fn moss_golem(m: &mut Maker) {
    let glow = m.choose(&[0xffb03a, 0x62e0ff, 0xb4f05a]);
    let root = m.bone("Root", None, Vec3::ZERO);
    let body = m.bone("Body", Some(root), vec3(0.0, 0.6, 0.0));
    let chest = m.bone("Chest", Some(body), vec3(0.0, 0.92, 0.0));
    let head = m.bone("Head", Some(chest), vec3(0.0, 1.42, 0.26));
    let rock = |m: &mut Maker, at: Vec3, size: Vec3| {
        let c = m.pick(&STONE);
        m.paint(Stone, c);
        m.vary(0.08);
        m.lump(at, size, 2, 0.13, true);
    };
    m.on(body);
    rock(m, vec3(0.0, 0.7, 0.0), vec3(0.42, 0.3, 0.34));
    m.on(chest);
    rock(m, vec3(0.0, 1.14, -0.02), vec3(0.62, 0.44, 0.46));
    rock(m, vec3(0.34, 1.42, -0.08), vec3(0.32, 0.26, 0.3));
    rock(m, vec3(-0.32, 1.46, -0.1), vec3(0.36, 0.28, 0.3));
    // Light shines out of a gap in the chest.
    m.paint(Glowing, glow);
    m.lump(vec3(0.0, 1.06, 0.38), vec3(0.15, 0.1, 0.08), 1, 0.1, true);
    moss(m, vec3(0.32, 1.62, -0.1), 0.34, 60);
    moss(m, vec3(-0.32, 1.68, -0.12), 0.38, 70);
    moss(m, vec3(0.0, 1.5, -0.28), 0.34, 40);
    // Two mushrooms on the shoulder.
    for (x, z, s) in [(-0.45, -0.05, 1.0), (-0.24, -0.2, 0.7)] {
        m.paint(Plaster, 0xe8dcc0);
        m.post(vec3(x, 1.72, z), 0.035 * s, 0.03 * s, 0.2 * s, 7);
        m.paint(Plaster, 0xc8502e);
        m.lathe_at(vec3(x, 1.72 + 0.17 * s, z), &[(0.0, 0.0), (0.14 * s, 0.0), (0.11 * s, 0.07 * s), (0.0, 0.11 * s)], 10);
    }
    m.on(head);
    rock(m, vec3(0.0, 1.44, 0.34), vec3(0.24, 0.2, 0.22));
    m.paint(Glowing, glow);
    for s in [-1.0, 1.0] {
        m.lump(vec3(s * 0.1, 1.46, 0.53), vec3(0.05, 0.035, 0.03), 1, 0.0, false);
    }
    m.paint(Stone, 0x77726a);
    m.turned(vec3(0.0, 1.56, 0.48), Quat::from_rotation_x(0.3), |m| m.block(Vec3::ZERO, vec3(0.42, 0.09, 0.18), 0.03));
    for (s, names) in [(1.0, ["LeftLeg", "LeftFoot", "LeftArm", "LeftFore"]), (-1.0, ["RightLeg", "RightFoot", "RightArm", "RightFore"])] {
        let arm = m.bone(names[2], Some(chest), vec3(s * 0.56, 1.36, 0.0));
        let fore = m.bone(names[3], Some(arm), vec3(s * 0.8, 1.0, 0.08));
        let foot = m.bone(names[1], Some(root), vec3(s * 0.28, 0.14, 0.02));
        m.bone(names[0], Some(body), vec3(s * 0.25, 0.62, 0.0));
        rock(m, vec3(s * 0.26, 0.44, 0.0), vec3(0.18, 0.22, 0.19));
        m.on(foot);
        rock(m, vec3(s * 0.29, 0.14, 0.06), vec3(0.22, 0.15, 0.27));
        m.on(arm);
        rock(m, vec3(s * 0.72, 1.18, 0.02), vec3(0.2, 0.25, 0.2));
        m.on(fore);
        rock(m, vec3(s * 0.82, 0.68, 0.16), vec3(0.28, 0.34, 0.28));
        for k in 0..3 {
            rock(m, vec3(s * (0.7 + k as f32 * 0.12), 0.42, 0.28), vec3(0.08, 0.12, 0.1));
        }
        moss(m, vec3(s * 0.84, 0.95, 0.08), 0.22, 24);
    }
    m.lamp(vec3(0.0, 1.2, 0.8), glow, 1.6, 3.0);
    Gait { speed: 3.4, seconds: 0.8, lift: 0.18, hips: 0.55, swing: 24.0, left: 1.0, heavy: 0.7 }.clips(m);
    Gait::breaks(m, 1.9);
}

fn elder_golem(m: &mut Maker) {
    let glow = m.choose(&[0x6cf0c0, 0xffa03a]);
    let root = m.bone("Root", None, Vec3::ZERO);
    let body = m.bone("Body", Some(root), vec3(0.0, 1.5, 0.0));
    let chest = m.bone("Chest", Some(body), vec3(0.0, 1.9, 0.0));
    let rock = |m: &mut Maker, at: Vec3, size: Vec3| {
        let c = m.pick(&STONE);
        m.paint(Stone, c);
        m.vary(0.08);
        m.lump(at, size, 3, 0.12, true);
    };
    m.on(body);
    rock(m, vec3(0.0, 1.6, 0.0), vec3(1.0, 0.7, 0.8));
    m.on(chest);
    for (at, size) in [
        (vec3(0.0, 2.55, -0.1), vec3(1.5, 1.0, 1.1)), (vec3(0.95, 3.15, -0.2), vec3(0.85, 0.65, 0.8)), (vec3(-0.95, 3.2, -0.2), vec3(0.9, 0.66, 0.8)),
        (vec3(0.0, 3.3, -0.6), vec3(1.0, 0.6, 0.7)), (vec3(0.0, 2.75, 0.85), vec3(0.62, 0.55, 0.5)),
    ] {
        rock(m, at, size);
    }
    // Runes on the chest, eyes, and a mouth like a gap in a cliff.
    m.paint(Glowing, glow);
    for s in [-1.0, 1.0] {
        m.lump(vec3(s * 0.24, 2.92, 1.27), vec3(0.11, 0.07, 0.06), 1, 0.0, false);
        m.turned(vec3(s * 0.82, 2.3, 0.86), Quat::from_rotation_y(s * 0.55), |m| rune(m, Vec3::ZERO, 0.62, if s > 0.0 { 3 } else { 4 }));
    }
    m.turned(vec3(0.0, 2.53, 1.31), Quat::from_rotation_x(-0.1), |m| m.block(Vec3::ZERO, vec3(0.5, 0.08, 0.06), 0.0));
    m.paint(Stone, 0x6f6a60);
    m.turned(vec3(0.0, 3.09, 1.2), Quat::from_rotation_x(0.25), |m| m.block(Vec3::ZERO, vec3(1.05, 0.2, 0.4), 0.06));
    // A grove on its back.
    for (x, y, z, r) in [(0.95, 3.72, -0.25, 0.85), (-0.95, 3.78, -0.25, 0.9), (0.0, 3.82, -0.7, 0.95)] {
        m.crown(vec3(x, y, z), vec3(r, r * 0.34, r * 0.85), 150, 0.13, &MOSS);
    }
    for (x, z, h, c) in [(-0.8, -0.35, 0.95, 0x5c8a34), (0.25, -0.75, 1.2, 0x6f9a3a), (0.95, -0.4, 0.8, 0xc89a34)] {
        m.paint(Walnut, 0x5a4030);
        m.tube(&[(vec3(x, 3.75, z), 0.09), (vec3(x + 0.05, 3.75 + h * 0.6, z), 0.065), (vec3(x, 3.75 + h, z), 0.03)], 7);
        m.crown(vec3(x, 3.85 + h, z), vec3(0.5, 0.4, 0.5), 110, 0.14, &[c, 0x4c6a2c, 0x86a84a]);
    }
    for s in [-1.0, 1.0] {
        let names = if s > 0.0 { ["LeftLeg", "LeftFoot", "LeftArm", "LeftFore"] } else { ["RightLeg", "RightFoot", "RightArm", "RightFore"] };
        let arm = m.bone(names[2], Some(chest), vec3(s * 1.45, 3.1, 0.0));
        let fore = m.bone(names[3], Some(arm), vec3(s * 1.95, 2.1, 0.2));
        let foot = m.bone(names[1], Some(root), vec3(s * 0.8, 0.3, 0.0));
        m.bone(names[0], Some(body), vec3(s * 0.65, 1.5, 0.0));
        rock(m, vec3(s * 0.72, 0.95, 0.0), vec3(0.45, 0.55, 0.46));
        m.on(foot);
        rock(m, vec3(s * 0.82, 0.32, 0.14), vec3(0.55, 0.34, 0.68));
        m.on(arm);
        rock(m, vec3(s * 1.78, 2.6, 0.05), vec3(0.46, 0.62, 0.46));
        m.on(fore);
        rock(m, vec3(s * 2.02, 1.5, 0.4), vec3(0.58, 0.78, 0.6));
        for k in 0..4 {
            rock(m, vec3(s * (1.66 + k as f32 * 0.24), 0.82, 0.68), vec3(0.16, 0.26, 0.2));
        }
        m.paint(Glowing, glow);
        m.turned(vec3(s * 2.1, 1.7, 0.98), Quat::from_rotation_y(s * 0.1), |m| rune(m, Vec3::ZERO, 0.6, 1));
        m.crown(vec3(s * 2.0, 2.2, 0.2), vec3(0.5, 0.2, 0.5), 60, 0.12, &MOSS);
    }
    m.lamp(vec3(0.0, 2.4, 2.2), glow, 9.0, 8.0);
    Gait { speed: 3.4, seconds: 1.25, lift: 0.4, hips: 1.45, swing: 20.0, left: 1.0, heavy: 1.0 }.clips(m);
    Gait::breaks(m, 3.4);
}
