//! Small moving pictures of effects for the cards of the editor, as shapes of the interface. They need neither the
//! scene nor its light: the same maths as on the graphics card, for a few of the particles.

use super::{Effect, Facing, Form, Layer, PIECES, Particle, chance, pictures};
use egui::{Color32, Mesh, Pos2, Rect, TextureHandle, pos2, vec2};
use glam::{Vec2, Vec3, vec2 as flat};
use std::sync::Arc;

/// So many particles of one layer are drawn at most. The others are left out, and these become a little stronger.
const MOST: u32 = 42;
const ACROSS: usize = 6;
const DOWN: usize = pictures::COUNT.div_ceil(ACROSS);
const SIDE: usize = 64;

/// All pictures of particles beside each other, or nothing as long as they are being made.
pub fn sheet(ctx: &egui::Context) -> Option<TextureHandle> {
    let all = pictures::made()?;
    let mut pixels = vec![Color32::TRANSPARENT; ACROSS * SIDE * DOWN * SIDE];
    for (n, p) in all.iter().enumerate() {
        let (mut p, mut side) = (p.clone(), pictures::SIDE);
        while side > SIDE {
            p = pictures::half(&p, side);
            side /= 2;
        }
        for (i, c) in p.chunks_exact(4).enumerate() {
            let much = (c[3] as f32 / 255.0).powi(2) * (0.45 + 0.55 * c[2] as f32 / 255.0);
            let v = (much * 255.0).round() as u8;
            let (x, y) = (n % ACROSS * SIDE + i % SIDE, n / ACROSS * SIDE + i / SIDE);
            pixels[y * ACROSS * SIDE + x] = Color32::from_rgba_premultiplied(v, v, v, v);
        }
    }
    let image = egui::ColorImage::new([ACROSS * SIDE, DOWN * SIDE], pixels);
    Some(ctx.load_texture("particles", image, egui::TextureOptions::LINEAR))
}

/// Where a picture is on the sheet.
pub fn place(n: usize) -> Rect {
    let size = vec2(1.0 / ACROSS as f32, 1.0 / DOWN as f32);
    Rect::from_min_size(
        pos2((n % ACROSS) as f32 * size.x, (n / ACROSS) as f32 * size.y),
        size,
    )
}

/// The effect at this age, seen from the front and a little from above. `frame` is what `Effect::frame` says.
pub fn draw(e: &Effect, age: f32, frame: (f32, f32), r: Rect, sheet: &TextureHandle) -> Mesh {
    let mut m = Mesh::with_texture(sheet.id());
    let (middle, radius) = frame;
    let scale = r.height().min(r.width()) * 0.42 / radius;
    let (sin, cos) = 0.28f32.sin_cos();
    let see = |p: Vec3| {
        flat(p.x, -((p.y + e.height - middle) * cos - p.z * sin)) * scale
            + flat(r.center().x, r.center().y)
    };
    let turn = e.turned();
    for l in e.layers.iter().filter(|l| l.on) {
        let first = super::pictures::place(l.look);
        for run in l.runs(e, age, f32::INFINITY) {
            let skip = run.count.div_ceil(MOST);
            for i in (0..run.count).step_by(skip as usize) {
                let Some(p) = l.particle(&run, i, age, 3, turn, -e.height) else {
                    continue;
                };
                let n = run.first.wrapping_add(i);
                let color = paint(l, &p, skip as f32);
                match l.form {
                    Form::Pictures => {
                        let half = p.size * 0.5 * scale;
                        if half < 0.03 {
                            continue;
                        }
                        // Sparks and snow are still seen in a small picture.
                        let (half, big) = (half.max(1.5), (1.5 / half).max(1.0));
                        let at = see(p.at);
                        let (mut across, mut up) = (flat(half, 0.0), flat(0.0, -half * l.long));
                        match l.facing {
                            Facing::Flat => {
                                let (s, c) = p.turn.sin_cos();
                                let lay = |v: Vec3| see(p.at + turn * v * p.size * 0.5 * big) - at;
                                (across, up) = (
                                    lay(Vec3::new(c, 0.0, s)),
                                    lay(Vec3::new(s, 0.0, -c) * l.long),
                                );
                            }
                            Facing::Flight => {
                                let old = (p.life * l.life).max(0.001);
                                let way = see(p.at)
                                    - see(l.way(
                                        n,
                                        3,
                                        turn,
                                        (old - 0.02).max(0.0),
                                        run.born + run.step * i as f32,
                                        -e.height,
                                    ));
                                let d = way.normalize_or(flat(0.0, -1.0));
                                up = d * (half * l.long + way.length() / 0.02 * l.stretch * 0.5);
                                across = -d.perp() * half;
                            }
                            Facing::Free => {
                                let (s, c) = p.turn.sin_cos();
                                let lean = (p.turn * 1.3 + p.chance[0] * 6.0).cos();
                                (across, up) =
                                    (flat(c, s) * half * lean, flat(s, -c) * half * l.long);
                            }
                            _ => {
                                let (s, c) = p.turn.sin_cos();
                                (across, up) = (flat(c, s) * across.x, flat(-s, c) * up.y);
                            }
                        }
                        // Pictures of flames stand on their foot.
                        let at = if l.facing == Facing::Upright {
                            at + up * 0.8
                        } else {
                            at
                        };
                        let kind = first.0 + (p.chance[2] * first.1 as f32) as usize % first.1;
                        quad(
                            &mut m,
                            [
                                at - across + up,
                                at + across + up,
                                at - across - up,
                                at + across - up,
                            ],
                            place(kind),
                            color,
                        );
                    }
                    Form::Trails => {
                        let (born, old) = (run.born + run.step * i as f32, p.life * l.life);
                        let points: Vec<Vec2> = (0..=6)
                            .map(|k| {
                                see(l.way(
                                    n,
                                    3,
                                    turn,
                                    (old - l.trail * k as f32 / 6.0).max(0.0),
                                    born,
                                    -e.height,
                                ))
                            })
                            .collect();
                        line(&mut m, &points, p.size * scale, color, true);
                    }
                    Form::Bolts => {
                        let to = turn * Vec3::from(l.aim).normalize_or(Vec3::Y) * l.reach;
                        let side = to.any_orthonormal_vector();
                        let points: Vec<Vec2> = (0..=PIECES)
                            .map(|k| {
                                let t = k as f32 / PIECES as f32;
                                let c = chance(
                                    k.wrapping_mul(97).wrapping_add((age * 14.0) as u32 * 31),
                                    n,
                                );
                                see(p.at
                                    + to * t
                                    + side * (c[0] - 0.5) * l.stir * (t * (1.0 - t) * 4.0).min(1.0))
                            })
                            .collect();
                        line(&mut m, &points, p.size * scale, color, false);
                    }
                }
            }
        }
    }
    m
}

/// Bright light becomes paler, as in the picture of the scene.
fn paint(l: &Layer, p: &Particle, more: f32) -> Color32 {
    let a = (p.strength * more.powf(0.3)).clamp(0.0, 1.0);
    let light = p.color * if l.lit > 0.5 { 0.8 } else { 1.0 };
    let over = (light.max_element() - 1.0).max(0.0) * 0.06;
    let c = (light + Vec3::splat(over)).map(|v| (1.0 - (-v * 1.1).exp()).powf(1.0 / 2.2)) * a;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgba_premultiplied(byte(c.x), byte(c.y), byte(c.z), byte(a * (1.0 - l.shine)))
}

fn quad(m: &mut Mesh, corners: [Vec2; 4], uv: Rect, color: Color32) {
    let n = m.vertices.len() as u32;
    for (p, uv) in corners.into_iter().zip([
        uv.left_top(),
        uv.right_top(),
        uv.left_bottom(),
        uv.right_bottom(),
    ]) {
        m.vertices.push(egui::epaint::Vertex {
            pos: Pos2::new(p.x, p.y),
            uv,
            color,
        });
    }
    m.indices.extend([n, n + 1, n + 2, n + 2, n + 1, n + 3]);
}

/// A soft line through these points. One that `ends` gets thinner and weaker.
fn line(m: &mut Mesh, points: &[Vec2], wide: f32, color: Color32, ends: bool) {
    // Across the middle of the round glow.
    let uv = place(0);
    let wide = wide.max(1.2);
    for (k, w) in points.windows(2).enumerate() {
        let t = if ends {
            1.0 - k as f32 / points.len() as f32
        } else {
            1.0
        };
        let side = (w[1] - w[0]).normalize_or_zero().perp() * wide * t;
        if side == Vec2::ZERO {
            continue;
        }
        let uv = Rect::from_min_max(
            pos2(uv.left(), uv.center().y),
            pos2(uv.right(), uv.center().y),
        );
        quad(
            m,
            [w[0] - side, w[0] + side, w[1] - side, w[1] + side],
            uv,
            color.gamma_multiply(t),
        );
    }
}

/// The miniature goes round and round: what age it has at this time.
pub fn age(e: &Effect, time: f64) -> f32 {
    if e.endless {
        // As if it had been there for a while.
        return e.longest() + e.seconds + (time % 600.0) as f32;
    }
    let round = e.whole().min(4.0) as f64 + 0.25;
    (time % round) as f32
}

/// For a card that shows one layer alone.
pub fn alone(e: &Effect, layer: &str) -> Option<Arc<Effect>> {
    let mut e = e.clone();
    e.layers.retain(|l| l.name == layer);
    e.layers.first_mut()?.start = 0.0;
    Some(Arc::new(e))
}
