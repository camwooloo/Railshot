//! A gown: a bodice that lies on the body, and skirts that are real cloth (`cloth.rs`).
//! The skirts are cut, sewn to the waist and left to fall when the character is made, so their folds are those that the cloth finds.

use super::*;
use crate::cloth::{Cloth, Grid, Panel, Solid};
use crate::surface::Fabric;

/// Where the skirts are sewn on.
const WAIST: f32 = 1.045;
/// The side that is open when there is a slit, from the front towards her left.
const SIDE: f32 = 0.62;
/// How many corners a skirt has for each of its points.
const FINE: usize = 2;
/// Copies of the picture of silk in one metre, and the lengths of cloth that a skirt of brocade is sewn from.
const COPIES: f32 = 4.0;
const GORES: f32 = 8.0;

/// Everything that only follows the bones.
pub fn body(d: &mut Doll, look: &Look, g: &Gown) {
    let f = |n: &str| d.find(n);
    let (hips, spine, chest, neck, head) = (f("Hips"), f("Spine"), f("Chest"), f("Neck"), f("Head"));
    let r = |y: f32, z: f32, x: f32, dz: f32, w: &[(u16, f32)]| ring_at(vec3(0.0, y, z), x, dz, w);
    // Her shoulders and chest as far as they can be seen.
    d.limb(SKIN, &[
        r(1.362, -0.014, 0.038, 0.038, &[(chest, 0.5), (neck, 0.5)]), r(1.340, -0.014, 0.060, 0.048, &[(chest, 1.0)]), r(1.320, -0.013, 0.098, 0.060, &[(chest, 1.0)]),
        r(1.285, -0.009, 0.128, 0.075, &[(chest, 1.0)]), r(1.235, -0.001, 0.137, 0.091, &[(chest, 1.0)]), r(1.185, 0.003, 0.131, 0.099, &[(chest, 1.0)]), r(1.130, 0.001, 0.114, 0.088, &[(chest, 0.6), (spine, 0.4)]),
    ], 48, Vec3::X, |_, _| 0.0);
    for s in [-1.0, 1.0] {
        let at = vec3(s * 0.0835, 1.468, -0.010);
        d.bead(GOLD, at, Vec3::splat(0.0036), Quat::IDENTITY, head);
        d.cord(GOLD, &[at, at - Vec3::Y * 0.014, at - Vec3::Y * 0.030], 0.0008, move |_| vec![(head, 1.0)]);
        d.bead(GEM, at - Vec3::Y * 0.038, vec3(0.0042, 0.0095, 0.0042), Quat::IDENTITY, head);
    }
    for (s, side) in [(1.0, "Left"), (-1.0, "Right")] {
        let f = |n: &str| d.find(&format!("{side}{n}"));
        let (shoulder, upper, lower, hand, fingers, grip) = (f("Shoulder"), f("UpperArm"), f("LowerArm"), f("Hand"), f("Fingers"), f("Grip"));
        let (thigh, shin, foot, toes) = (f("UpperLeg"), f("LowerLeg"), f("Foot"), f("Toes"));
        let w = |far: f32, x: f32, z: f32, w: &[(u16, f32)]| ring_at(arm(s, far), x, z, w);
        d.limb(SKIN, &[
            ring_at(vec3(s * 0.070, 1.288, -0.010), 0.024, 0.038, &[(chest, 0.7), (shoulder, 0.3)]), ring_at(vec3(s * 0.108, 1.293, -0.011), 0.038, 0.046, &[(chest, 0.35), (shoulder, 0.5), (upper, 0.15)]),
            w(0.012, 0.0415, 0.0450, &[(shoulder, 0.4), (upper, 0.6)]), w(0.055, 0.0390, 0.0410, &[(upper, 1.0)]), w(0.13, 0.0335, 0.0355, &[(upper, 1.0)]), w(0.205, 0.0285, 0.0305, &[(upper, 0.9), (lower, 0.1)]),
            w(0.25, 0.0275, 0.0300, &[(upper, 0.5), (lower, 0.5)]), w(0.295, 0.0285, 0.0315, &[(upper, 0.1), (lower, 0.9)]), w(0.35, 0.0260, 0.0290, &[(lower, 1.0)]), w(0.41, 0.0200, 0.0240, &[(lower, 1.0)]), w(0.445, 0.0172, 0.0220, &[(lower, 1.0)]),
        ], 28, Vec3::X, |_, _| 0.0);
        make_hand(d, s, [lower, hand, fingers, grip], false);
        bare_leg(d, s, [hips, thigh, shin, foot]);
        // Slippers in the cloth of the gown.
        let q = |z: f32, y: f32, x: f32, h: f32, w: &[(u16, f32)]| ring_at(vec3(s * (0.087 + 0.02 * z.max(0.0)), y, z), x, h, w);
        d.limb(SILK, &[
            q(-0.060, 0.040, 0.006, 0.010, &[(foot, 1.0)]), q(-0.052, 0.040, 0.024, 0.030, &[(foot, 1.0)]), q(-0.026, 0.042, 0.032, 0.038, &[(foot, 1.0)]), q(0.020, 0.040, 0.033, 0.034, &[(foot, 1.0)]), q(0.065, 0.032, 0.036, 0.024, &[(foot, 0.7), (toes, 0.3)]),
            q(0.105, 0.025, 0.035, 0.018, &[(toes, 1.0)]), q(0.140, 0.021, 0.026, 0.014, &[(toes, 1.0)]), q(0.160, 0.018, 0.012, 0.009, &[(toes, 1.0)]), q(0.167, 0.016, 0.002, 0.002, &[(toes, 1.0)]),
        ], 24, Vec3::X, |_, _| 0.0);
        // What is below the skirt at the top of the legs.
        d.limb(SILK, &[
            ring_at(vec3(s * 0.050, 1.000, -0.002), 0.050, 0.086, &[(hips, 1.0)]), ring_at(vec3(s * 0.064, 0.930, -0.005), 0.062, 0.096, &[(hips, 0.85), (thigh, 0.15)]), ring_at(vec3(s * 0.070, 0.870, -0.004), 0.066, 0.088, &[(hips, 0.4), (thigh, 0.6)]), ring_at(vec3(s * 0.073, 0.815, -0.002), 0.067, 0.083, &[(hips, 0.1), (thigh, 0.9)]),
        ], 28, Vec3::X, |_, _| 0.0);
    }
    if look.sewn.is_empty() { bodice(d, g, [chest, spine, hips]); } else { sewn::slip(d); }
    if look.crown == 3 {
        part(d, parts::THORNED_CROWN, SKULL + vec3(0.0, 0.020, 0.0), Quat::IDENTITY, false, &[(head, 1.0)]);
    } else if look.crown == 4 {
        part(d, parts::RAVEN_MASK, SKULL, Quat::IDENTITY, false, &[(head, 1.0)]);
    } else if (1..3).contains(&look.crown) {
        crown(d, look, head);
    } else if look.pin {
        pin(d, head);
    }
    mend(&mut d.pieces[SKIN]);
}

/// Draped over the chest in folds that run slantwise to one side of the waist.
fn bodice(d: &mut Doll, g: &Gown, [chest, spine, hips]: [u16; 3]) {
    let who = move |y: f32| -> Weights {
        let (c, h) = (smooth(1.085, 1.165, y), smooth(1.075, 1.020, y));
        vec![(chest, c), (spine, (1.0 - c) * (1.0 - h)), (hips, (1.0 - c) * h)]
    };
    // Its upper edge, for every direction around her.
    let edge = |a: f32| {
        let front = a.cos();
        let base = 1.232 - 0.020 * smooth(0.2, -0.9, front);
        match g.neckline {
            // Two soft arcs that meet in the middle.
            Neckline::Strapless => base + 0.014 * (a.sin().abs() * 2.4).min(1.0) * smooth(-0.2, 0.6, front) - 0.008 * smooth(0.25, 0.0, a.sin().abs()) * smooth(0.0, 0.6, front),
            Neckline::Straps => base + 0.030 * smooth(0.15, 0.62, a.sin().abs()) * smooth(-0.9, 0.1, front) - 0.045 * smooth(0.22, 0.0, a.sin().abs()) * smooth(0.0, 0.5, front),
            // It climbs towards her right shoulder.
            Neckline::OneShoulder => base - 0.018 * a.sin() + 0.058 * smooth(0.05, -0.85, a.sin()),
        }
    };
    // Gathered cloth: folds of uneven widths with narrow valleys between them.
    let gather = |x: f32| {
        let q = x + 0.31 * (x * 2.7 + 1.0).sin() + 0.17 * (x * 6.1).sin();
        let v = (q * 1.9).sin();
        (v.abs().powf(0.7) * v.signum()) * 0.5 + 0.5
    };
    let (nu, nv) = (168, 48);
    d.net(SILK, nu, nv, true, |i, j| {
        let u = i as f32 / nu as f32;
        let a = u * TAU;
        // The last rows turn over the edge to its inside.
        let (t, inside) = if j < 2 { (0.0, [0.0075, 0.0015][j]) } else { ((j - 2) as f32 / (nv - 2) as f32, 0.0) };
        let y = edge(a) + (WAIST - 0.020 - edge(a)) * t;
        // All folds meet at her left side above the waist.
        let side = (a - SIDE + PI).rem_euclid(TAU) - PI;
        let slant = (edge(a) - y) * 62.0 + side * 3.6 * (0.35 + t) + 2.0 * (side * 1.2 + t * 2.0).sin();
        let deep = 0.0052 * smooth(0.0, 0.06, t) * smooth(1.0, 0.90, t) * (0.45 + 0.55 * a.cos().max(-0.3)).max(0.25);
        // The cloth spans from one side of the chest to the other instead of following every hollow.
        let full = 0.0075 * smooth(1.10, 1.17, y) * smooth(1.255, 1.20, y) * a.cos().max(0.0);
        let at = on_torso(a, y, 0.0 + full + deep * gather(slant) - inside);
        // Close to the skin at its edge.
        Knot { at, uv: vec2(u * 0.75, t * 0.24) * COPIES, who: who(y) }
    }, |n, _| n);
    // A narrow band around the waist, where the skirts begin.
    let surface = if g.trim.or(Rgb::hex(0xd9b46a)).is_some() { TRIM } else { SILK };
    d.net(surface, 96, 6, true, |i, j| {
        let (u, t) = (i as f32 / 96.0, j as f32 / 6.0);
        let y = WAIST + 0.0135 - 0.027 * t;
        let out = [0.002, 0.0098, 0.0112, 0.0114, 0.0112, 0.0098, 0.002][j];
        Knot { at: on_torso(u * TAU, y, out), uv: vec2(u * 5.0, 0.05 + 0.9 * t), who: who(y) }
    }, |n, _| n);
    // Bands over the shoulders: each from a place in front to one behind, laid in a few folds.
    let mut band = |front: f32, back: f32, over: Vec3, wide: [f32; 3], s: f32| {
        let (a, b) = (on_torso(front, edge(front) - 0.050, -0.006), on_torso(back, edge(back) - 0.050, -0.006));
        let line = [a, a.lerp(over, 0.55) + vec3(0.0, 0.004, 0.020), over, b.lerp(over, 0.55) + vec3(0.0, 0.006, -0.018), b];
        let shoulder = d.find(if s > 0.0 { "LeftShoulder" } else { "RightShoulder" });
        for inside in [false, true] {
            d.net(SILK, 20, 40, false, |i, j| {
                let (u, t) = (i as f32 / 20.0 * 2.0 - 1.0, j as f32 / 40.0);
                let u = if inside { -u } else { u };
                let p = through(&line, t);
                let way = (through(&line, (t + 0.01).min(1.0)) - through(&line, (t - 0.01).max(0.0))).normalize();
                let out = (p - vec3(s * 0.060, 1.235, -0.008)).normalize();
                let across = way.cross(out).normalize();
                let w = curve(&[(0.0, wide[0]), (0.5, wide[1]), (1.0, wide[2])], t);
                // Flat at both ends, where it goes under the bodice.
                let fold = 0.0026 * smooth(0.10, 0.40, t) * smooth(0.90, 0.60, t) * gather(u * 4.5 + 2.0 * t) * (1.0 - u.powi(6)) - 0.006 * u * u * (w / 0.04).min(1.3);
                let at = p + across * u * w + out * (fold + 0.0065 - if inside { 0.0028 } else { 0.0 });
                let k = smooth(1.262, 1.310, at.y) * 0.45;
                Knot { at, uv: vec2(0.5 + u * w, t * 0.3) * COPIES, who: vec![(chest, 1.0 - k), (shoulder, k)] }
            }, |n, _| n);
        }
    };
    match g.neckline {
        Neckline::Strapless => {}
        Neckline::Straps => for s in [-1.0, 1.0] {
            band(s * 0.62, PI - s * 0.55, vec3(s * 0.088, 1.336, -0.012), [0.022, 0.016, 0.018], s);
        },
        Neckline::OneShoulder => band(-0.72, PI + 0.62, vec3(-0.094, 1.337, -0.012), [0.056, 0.036, 0.050], -1.0),
    }
}

/// Cut and sew the skirts, let them fall, and give them their shape for drawing. `place` says where a place on the body is, now that it has its final form.
pub fn hang(d: &mut Doll, g: &Gown, place: &dyn Fn(Vec3) -> Vec3) -> Cloth {
    let mut c = Cloth::default();
    let f = |n: &str| d.find(n);
    let hips = f("Hips");
    let on = |a: f32, y: f32, out: f32| place(on_torso(a, y, out));
    let at = |b: u16| d.place(b);
    // The body that it falls on.
    let solid = |a: (u16, Vec3, f32), b: (u16, Vec3, f32)| Solid { ends: [a, b], beside: false };
    for s in [-1.0, 1.0] {
        c.solids.push(solid((hips, place(vec3(s * 0.034, 1.040, -0.001)), 0.076), (hips, place(vec3(s * 0.042, 0.955, -0.005)), 0.098)));
    }
    for side in ["Left", "Right"] {
        let b = |n: &str| f(&format!("{side}{n}"));
        let (thigh, shin, foot, toes, lower, hand, fingers) = (b("UpperLeg"), b("LowerLeg"), b("Foot"), b("Toes"), b("LowerArm"), b("Hand"), b("Fingers"));
        c.solids.push(solid((thigh, at(thigh), 0.091), (thigh, at(shin), 0.066)));
        c.solids.push(solid((shin, at(shin), 0.066), (shin, at(foot), 0.045)));
        c.solids.push(solid((foot, at(foot) - Vec3::Y * 0.040, 0.044), (toes, at(toes) + vec3(0.0, 0.004, 0.045), 0.030)));
        c.solids.push(Solid { beside: true, ..solid((lower, at(lower), 0.036), (lower, at(hand), 0.028)) });
        c.solids.push(Solid { beside: true, ..solid((hand, at(hand), 0.030), (fingers, at(fingers), 0.026)) });
    }
    let waist = on(0.0, WAIST, 0.0).y;
    let (left, right, knees) = ([f("LeftUpperLeg"), f("LeftLowerLeg")], [f("RightUpperLeg"), f("RightLowerLeg")], at(f("LeftLowerLeg")).y);
    // Roughly how the legs would carry it, for when nobody works it out.
    let share = |p: Vec3, v: f32| -> Weights {
        let side = smooth(-0.10, 0.10, p.x);
        let (down, low) = (0.72 * smooth(0.06, 0.40, v), smooth(knees + 0.08, knees - 0.16, p.y) * 0.7);
        vec![(hips, 1.0 - down), (left[0], down * side * (1.0 - low)), (left[1], down * side * low), (right[0], down * (1.0 - side) * (1.0 - low)), (right[1], down * (1.0 - side) * low)]
    };
    let girth = {
        let ring: Vec<Vec3> = (0..=48).map(|i| on(i as f32 / 48.0 * TAU, WAIST, 0.006)).collect();
        ring.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
    };
    // Length from the waist over the hips to a little above the ground, and further behind.
    let long = |a: f32, more: f32| (waist - 0.030) * (0.56 + 0.44 * g.length) * more + 0.018 + g.train * 0.55 * (0.5 - 0.5 * a.cos()).powf(2.2) ;
    let wide = |full: f32| move |v: f32| curve(&[(0.0, girth), (0.15, girth * 1.36), (0.5, girth * 1.36 + full * 0.42), (1.0, girth * 1.2 + full)], v);
    // It starts as a wide cone and finds its folds while it falls.
    let start = |a: f32, v: f32, wide: f32, long: f32, turn: f32, seed: i32| {
        let top = on(a, WAIST - 0.004, 0.006);
        let r = wide / turn;
        let out = vec3(a.sin(), 0.0, a.cos());
        let flat = (r - girth / TAU).max(0.0);
        let s = v * long;
        let small = 0.010 * v * (luck((a * 40.0) as i32 * 31 + (v * 30.0) as i32 * 977 + seed) - 0.5);
        top + out * (flat + small) - Vec3::Y * (s * s - flat * flat).max(0.0).sqrt()
    };

    let (around, down) = (100, 28);
    let w = wide(1.5 + 3.0 * g.full);
    let open = 1.0 - g.slit * 0.72;
    let sewn = |v: f32| g.slit < 0.01 || v < open;
    let angle = |u: f32| SIDE + u * TAU;
    let (stiff, air) = if g.fabric == Silk::Brocade { (0.72, 3.0) } else { (0.45, 4.2) };
    let silk = c.add(&Panel {
        around, down, at: &|u, v| start(angle(u), v, w(v), long(angle(u), 1.0), TAU, 1), wide: &w, long: &|u, v| v * long(angle(u), 1.0), sewn: &sewn, share: &share,
        held: 1, stiff, air, thick: 0.006, over: &|_, _| None,
    });
    let band = g.trim.or(Rgb::hex(0xd9b46a)).is_some();
    let over = g.sheer.or(Rgb::hex(0x9fd0cf)).is_some().then(|| {
        // Open in front at her left side.
        let (gap, n) = (0.30, 84);
        let angle = move |u: f32| SIDE + gap + u * (TAU - 2.0 * gap) * n as f32 / (n - 1) as f32;
        let part = (TAU - 2.0 * gap) / TAU;
        let inner = wide(2.2 + 3.6 * g.full);
        let w = move |v: f32| inner(v) * part;
        let long = move |a: f32| long(a, 0.97) + 0.10 * g.train * (0.5 - 0.5 * a.cos());
        let grid = c.add(&Panel {
            around: n, down: 26, at: &|u, v| start(angle(u), v, w(v), long(angle(u)), TAU * part, 7) + vec3(angle(u).sin(), 0.35, angle(u).cos()) * (0.004 + 0.02 * v), wide: &w, long: &|u, v| v * long(angle(u)), sewn: &|_| false, share: &share,
            held: 1, stiff: 0.10, air: 11.0, thick: 0.014,
            over: &|u, v| {
                let i = (((angle(u) - SIDE) / TAU).rem_euclid(1.0) * around as f32).round() as usize;
                Some(silk.dot(i, (v * down as f32 * 0.97).round() as usize) as u16)
            },
        });
        (grid, w(1.0))
    });
    let bones = d.bones.len();
    c.drape(bones, 2.6);
    let hem = w(1.0);
    skirt(d, &c, silk, SILK, &sewn, &|v| if g.fabric == Silk::Brocade { w(v) } else { -hem }, hem, |u, v| v * long(angle(u), 1.0), band && over.is_none());
    if let Some((grid, hem)) = over {
        skirt(d, &c, grid, SHEER, &|_| false, &|_| -hem, hem, |_, v| v * 1.1, band);
    }
    c
}

/// The shape that is drawn: finer than the points of the cloth, and bent by the nearest of them.
fn skirt(d: &mut Doll, c: &Cloth, g: Grid, surface: usize, sewn: &dyn Fn(f32) -> bool, wide: &dyn Fn(f32) -> f32, hem: f32, long: impl Fn(f32, f32) -> f32, band: bool) {
    let bones = d.bones.len();
    let round = sewn(0.0);
    let cells = if round { g.around } else { g.around - 1 };
    let (nu, nv) = (cells * FINE, g.down * FINE);
    let open = |i: usize, j: usize| i >= (g.around - 1) * FINE && !sewn((j as f32 + 0.5) / nv as f32);
    let knot = |i: usize, j: usize| {
        let (x, y) = (i as f32 / FINE as f32, j as f32 / FINE as f32);
        let (ci, cj) = ((x as usize).min(cells - 1), (y as usize).min(g.down - 1));
        let (fx, fy) = (x - ci as f32, y - cj as f32);
        let free = !sewn(y / g.down as f32);
        let dot = |i: i32, j: i32| {
            let i = if free { i.clamp(0, g.around as i32 - 1) } else { i.rem_euclid(g.around as i32) };
            g.dot(i as usize, j.clamp(0, g.down as i32) as usize)
        };
        // Through the points in a smooth line, both ways.
        let soft = |p: [Vec3; 4], t: f32| p[1] + (p[2] - p[0]) * (0.5 * t) + (p[0] * 2.0 - p[1] * 5.0 + p[2] * 4.0 - p[3]) * (0.5 * t * t) + ((p[1] - p[2]) * 3.0 + p[3] - p[0]) * (0.5 * t * t * t);
        // Beyond an edge it goes straight on.
        let get = |i: i32, j: i32| {
            let p = |i: i32, j: i32| c.dots[dot(i, j)].at;
            if j < 0 { p(i, 0) * 2.0 - p(i, 1) } else if j > g.down as i32 { p(i, g.down as i32) * 2.0 - p(i, g.down as i32 - 1) } else { p(i, j) }
        };
        let row = |j: i32| soft([-1, 0, 1, 2].map(|k| get(ci as i32 + k, j)), fx);
        let at = soft([-1, 0, 1, 2].map(|k| row(cj as i32 + k)), fy);
        let mut who: Weights = vec![];
        for (di, dj, part) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            if part > 0.001 {
                who.push(((bones + dot(ci as i32 + di, cj as i32 + dj)) as u16, part));
            }
        }
        (at, who, x / g.around as f32, y / g.down as f32)
    };
    // A band along the hem takes the last rows.
    let last = if band { nv - 2 * FINE + 1 } else { nv };
    d.net_of(|i, j| (!open(i, j) && j < last).then_some(surface), nu, nv, round, |i, j| {
        let (at, who, u, v) = knot(i, j);
        // A pattern keeps its size all the way up: each length of cloth is narrower at the top, and the next one mirrors it, so that it meets at the seams.
        let w = wide(v);
        let x = if w < 0.0 { u * -w } else { let g = u * GORES; let f = g.rem_euclid(2.0); (if f < 1.0 { f - 0.5 } else { 1.5 - f }) * w / GORES };
        Knot { at, uv: vec2(x, long(u, v)) * COPIES, who }
    }, |n, _| n);
    if band {
        let repeats = (hem / 0.16).round();
        d.net_of(|i, j| (!open(i, j) && j >= last).then_some(TRIM), nu, nv, round, |i, j| {
            let (at, who, u, _) = knot(i, j);
            Knot { at, uv: vec2(u * repeats, (j.max(last) - last) as f32 / (nv - last) as f32), who }
        }, |n, _| n);
    }
}

/// How far a place is inside a leaf that grows from `root` towards `way`. Below 0 is inside, and its vein is left out.
fn leaf(p: Vec2, root: Vec2, way: f32, long: f32, wide: f32) -> f32 {
    let (sin, cos) = way.sin_cos();
    let q = p - root;
    let (t, side) = (q.dot(vec2(cos, sin)) / long, q.perp_dot(vec2(cos, sin)));
    if !(-0.2..=1.2).contains(&t) {
        return 1.0;
    }
    let w = wide * (PI * t.clamp(0.0, 1.0).powf(0.72)).sin();
    let out = side.abs() - w;
    let vein = 0.055 * wide * (1.2 - t) + 0.0012 - side.abs();
    if t > 0.12 && t < 0.86 { out.max(vein) } else { out }
}
/// The woven pattern of brocade: stems that meet and part again, and a twig with leaves in every eye between them. It repeats both ways.
pub fn twigs(p: Vec2) -> f32 {
    let eye = |c: Vec2| {
        let q = (p - c + 0.5).rem_euclid(Vec2::ONE) - 0.5;
        let half = vec2(q.x.abs(), q.y);
        let mut d = leaf(half, vec2(0.0, -0.02), -PI / 2.0, 0.200, 0.036);
        for (y, way, long, wide) in [(-0.045, -1.02, 0.150, 0.026), (0.030, -0.66, 0.175, 0.030), (0.105, -0.34, 0.150, 0.026), (0.170, 0.05, 0.090, 0.018)] {
            d = d.min(leaf(half, vec2(0.006, y), way, long, wide));
        }
        // Its stem, and a berry between the leaves.
        d = d.min((half.x - 0.0045).max(-0.02 - q.y).max(q.y - 0.235));
        for (x, y) in [(0.052, -0.150), (0.125, -0.085), (0.165, 0.015), (0.110, 0.140)] {
            d = d.min(half.distance(vec2(x, y)) - 0.0095);
        }
        d
    };
    let mut d = eye(vec2(0.5, 0.0)).min(eye(vec2(0.0, 0.5)));
    for s in [-1.0f32, 1.0] {
        let x = |y: f32| 0.5 + s * (0.25 + 0.185 * (y * TAU).cos());
        let lean = s * 0.185 * TAU * (p.y * TAU).sin();
        let off = (p.x - x(p.y) + 0.5).rem_euclid(1.0) - 0.5;
        d = d.min(off.abs() / (1.0 + lean * lean).sqrt() - 0.0068);
        // Small leaves along it, to both sides in turn.
        for k in 0..10 {
            let y = (k as f32 + 0.5) / 10.0;
            let side = if k % 2 == 0 { 1.0 } else { -1.0f32 };
            let q = vec2((p.x - x(y) + 0.5).rem_euclid(1.0) - 0.5, (p.y - y + 0.5).rem_euclid(1.0) - 0.5);
            let way = (-1.0f32).atan2(s * 0.185 * TAU * (y * TAU).sin());
            d = d.min(leaf(q, Vec2::ZERO, way + side * 0.75, 0.062, 0.0125));
        }
    }
    d
}
/// The band: a winding stem with leaves, stitched between two cords. `x` repeats.
fn stitched(p: Vec2) -> f32 {
    let x = p.x.rem_euclid(1.0);
    let wave = |x: f32| 0.5 + 0.115 * (x * TAU).sin();
    let lean = 0.115 * TAU * (x * TAU).cos();
    let mut h = smooth(0.030, 0.010, (p.y - wave(x)).abs() / (1.0 + lean * lean).sqrt()) * 0.7;
    for k in 0..8 {
        let at = (k as f32 + 0.5) / 8.0;
        let up = if k % 2 == 0 { 1.0 } else { -1.0f32 };
        let q = vec2((x - at + 0.5).rem_euclid(1.0) - 0.5, p.y - wave(at));
        let d = leaf(q, Vec2::ZERO, up * 0.95, 0.30, 0.060);
        // Threads lie side by side on it, slantwise.
        let thread = 0.85 + 0.15 * ((q.x * 1.3 + q.y * up) * 260.0).sin();
        h = h.max(smooth(0.004, -0.030, d) * thread);
    }
    for y in [0.085f32, 0.915] {
        // A cord of two twisted threads.
        let d = ((p.y - y).abs() / 0.055).min(1.0);
        h = h.max((1.0 - d * d).sqrt() * (0.72 + 0.28 * ((p.x * 46.0 + (p.y - y) * 9.0) * TAU).sin()));
    }
    h
}

/// The pictures of silk, thin silk and the band, in this order.
pub fn paint(look: &Look) -> Vec<Surface> {
    let plain = Gown::default();
    let g = look.gown.as_ref().unwrap_or(&plain);
    if look.sewn.first().is_some() {
        // Only the slip and the slippers below what was sewn.
        let first = look.sewn[0].1.stuff(None).color;
        let fabric = Fabric { shine: 0.10, across: 0.9, along: 0.9, threads: 600.0, ..Default::default() };
        let mut all = ["Silk", "Sheer", "Trim"].map(|n| Surface { info: Info { about: n.into(), tile: 1.0, normal_strength: 0.0, fabric: Some(fabric.clone()), ..Default::default() }, color: Some(even(4).picture()), fine: Some(even(4).picture()), ..Default::default() });
        all[0].color = Some(Canvas::new(64, hex(u32::from_be_bytes([0, first.0[0], first.0[1], first.0[2]])) * 0.6).picture());
        return all.into();
    }
    let number = |c: Rgb| hex(u32::from_be_bytes([0, c.0[0], c.0[1], c.0[2]]));
    let (main, second) = (number(g.color), number(g.second));
    let gold = number(g.trim.or(Rgb::hex(0xd9b46a)).unwrap_or(g.second));
    let make = |name: &str, c: Canvas, f: Canvas, extra: Option<Canvas>, strength: f32, fabric: Fabric| Surface {
        info: Info { about: name.into(), tile: 1.0, normal_strength: strength, fabric: Some(fabric), ..Default::default() },
        color: Some(c.picture()), fine: Some(f.picture()), extra: extra.map(|e| e.picture()), ..Default::default()
    };
    let dark = |metal: f32| { let mut e = Canvas::new(64, Vec3::ZERO); e.change(Vec2::ZERO, Vec2::ONE, |_, o| o[3] = metal); e };
    // Nobody waits for pictures of a gown that isn't there.
    if look.gown.is_none() {
        return ["Silk", "Sheer", "Trim"].map(|n| make(n, Canvas::new(4, Vec3::ONE), even(4), None, 0.0, Fabric::default())).into();
    }

    let silk = if g.fabric == Silk::Brocade {
        let size = 1024;
        let woven = |p: Vec2| smooth(0.0016, -0.0016, twigs(p));
        let mut c = Canvas::new(size, main);
        c.all(|p| (second * (0.92 + 0.08 * (p.y * TAU * 128.0).sin()), woven(p) * 0.88));
        let mut f = even(size);
        f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
            let e = 0.0015;
            let h = |p: Vec2| smooth(0.005, -0.007, twigs(p));
            (o[0], o[1]) = (0.5 - 0.22 * (h(p + Vec2::X * e) - h(p - Vec2::X * e)), 0.5 - 0.22 * (h(p + Vec2::Y * e) - h(p - Vec2::Y * e)));
            o[2] = woven(p);
        });
        let mut e = Canvas::new(size, Vec3::ZERO);
        e.change(Vec2::ZERO, Vec2::ONE, |p, o| o[3] = woven(p) * 0.55);
        make("Silk", c, f, Some(e), 1.0, Fabric { shine: 0.85, across: 0.58, along: 0.36, sheen: 0.15, threads: 760.0, ..Default::default() })
    } else {
        let mut f = even(64);
        f.change(Vec2::ZERO, Vec2::ONE, |_, o| o[2] = 0.0);
        make("Silk", Canvas::new(64, main), f, Some(dark(0.0)), 0.0, Fabric { shine: 1.0, across: 0.52, along: 0.27, sheen: 0.10, threads: 1100.0, ..Default::default() })
    };

    let thin = number(g.sheer.or(Rgb::hex(0x9fd0cf)).unwrap_or(g.color));
    let mut c = Canvas::new(64, thin);
    c.change(Vec2::ZERO, Vec2::ONE, |_, o| o[3] = 0.5);
    let mut f = even(64);
    f.change(Vec2::ZERO, Vec2::ONE, |_, o| o[2] = 0.0);
    let sheer = make("Sheer", c, f, Some(dark(0.0)), 0.0, Fabric { shine: 0.35, across: 0.62, along: 0.45, sheen: 0.12, sheer: 0.80, through: 0.6, threads: 800.0, ..Default::default() });

    let mut c = Canvas::new(512, main * 0.8);
    c.all(|p| { let h = stitched(p); (gold * (0.55 + 0.45 * h), smooth(0.10, 0.28, h)) });
    let mut f = even(512);
    f.change(Vec2::ZERO, Vec2::ONE, |p, o| {
        let e = 0.002;
        let h = |x: f32, y: f32| stitched(p + vec2(x, y));
        (o[0], o[1]) = (0.5 - 0.55 * (h(e, 0.0) - h(-e, 0.0)), 0.5 - 0.55 * (h(0.0, e) - h(0.0, -e)));
        let high = h(0.0, 0.0);
        o[2] = smooth(0.10, 0.28, high);
        o[3] = 0.72 + 0.28 * smooth(0.05, 0.6, high);
    });
    let mut e = Canvas::new(512, Vec3::ZERO);
    e.change(Vec2::ZERO, Vec2::ONE, |p, o| o[3] = smooth(0.10, 0.28, stitched(p)) * 0.92);
    let trim = make("Trim", c, f, Some(e), 1.0, Fabric { shine: 0.8, across: 0.50, along: 0.38, sheen: 0.05, threads: 0.0, sparkle: 0.5, ..Default::default() });
    vec![silk, sheer, trim]
}
