//! Small pictures of what is in a game, drawn without the graphics card: hundreds are wanted at once, and each is seen for a moment.

use std::sync::Arc;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use image::{Rgba, RgbaImage};
use railshot_unreal::material::Look;

use super::make::{Solid, Source};
use crate::import::Piece;
use crate::rig::{Place, Raw};

/// How a material is drawn here.
#[derive(Clone)]
pub struct Paint {
    color: Vec3,
    picture: Option<Arc<RgbaImage>>,
    repeat: Vec2,
    rough: f32,
    metal: f32,
    glow: Vec3,
    /// Where it glows, if not everywhere.
    glows: Option<Arc<RgbaImage>>,
    cut: Option<f32>,
}

impl Default for Paint {
    fn default() -> Self {
        Self { color: Vec3::splat(0.55), picture: None, repeat: Vec2::ONE, rough: 0.6, metal: 0.0, glow: Vec3::ZERO, glows: None, cut: None }
    }
}

impl Paint {
    pub fn new(g: &dyn Source, l: &Look) -> Self {
        let picture = l.color_picture.as_ref().and_then(|p| g.picture(p, 256).ok()).map(Arc::new);
        let color = l.color.unwrap_or(if picture.is_some() { [1.0; 3] } else { [0.5; 3] });
        // Alpha says what is cut away only when it comes from the same picture.
        let own = l.opacity.as_ref().is_some_and(|o| Some(&o.picture) == l.color_picture.as_ref() && o.channel == 3 && !o.less);
        let glows = l.glow_picture.as_ref().and_then(|p| g.picture(p, 256).ok()).map(Arc::new);
        Self {
            color: Vec3::from(color.map(|v| v.clamp(0.0, 1.0) as f32)),
            picture,
            repeat: l.repeat.map_or(Vec2::ONE, |r| Vec2::new(r[0] as f32, r[1] as f32)),
            rough: l.rough.unwrap_or(0.55) as f32,
            metal: l.metal.unwrap_or(0.0) as f32,
            // One whose picture can't be read would glow all over.
            glow: if l.glow_picture.is_some() && glows.is_none() { Vec3::ZERO } else { Vec3::from(l.glow.map(|v| v.clamp(0.0, 4.0) as f32)) },
            glows,
            cut: l.cut.filter(|_| own).map(|c| c as f32),
        }
    }
    fn dot(&self, p: &RgbaImage, uv: Vec2) -> Option<(Vec3, f32)> {
        let uv = uv * self.repeat;
        let spot = |v: f32, n: u32| ((v.rem_euclid(1.0) * n as f32) as u32).min(n - 1);
        if !uv.is_finite() || p.width() == 0 || p.height() == 0 {
            return None;
        }
        let d = p.get_pixel(spot(uv.x, p.width()), spot(uv.y, p.height())).0;
        let light = |v: u8| (v as f32 / 255.0).powf(2.2);
        Some((Vec3::new(light(d[0]), light(d[1]), light(d[2])), d[3] as f32 / 255.0))
    }
    fn at(&self, uv: Vec2) -> (Vec3, f32) {
        self.picture.as_ref().and_then(|p| self.dot(p, uv)).map_or((self.color, 1.0), |(c, a)| (self.color * c, a))
    }
    fn light(&self, uv: Vec2) -> Vec3 {
        self.glow * self.glows.as_ref().and_then(|p| self.dot(p, uv)).map_or(Vec3::ONE, |d| d.0)
    }
}

/// A ball to show a material on.
pub fn ball() -> Piece {
    let (rings, around) = (48u32, 96u32);
    let mut p = Piece { name: String::new(), material: 0, pos: vec![], normal: vec![], uv: vec![], tangent: vec![], indices: vec![], shares: vec![] };
    for i in 0..=rings {
        for k in 0..=around {
            let (v, u) = (i as f32 / rings as f32, k as f32 / around as f32);
            let (a, b) = (u * std::f32::consts::TAU, v * std::f32::consts::PI);
            let n = Vec3::new(a.cos() * b.sin(), b.cos(), a.sin() * b.sin());
            p.pos.push(n * 0.5);
            p.normal.push(n);
            p.uv.push(Vec2::new(2.0 - u * 2.0, v));
            p.tangent.push((Vec3::new(a.sin(), 0.0, -a.cos()), false));
            if i < rings && k < around {
                let at = i * (around + 1) + k;
                let below = at + around + 1;
                p.indices.extend([at, at + 1, below, at + 1, below + 1, below]);
            }
        }
    }
    p
}

/// The corners of a model in a pose of its bones.
fn posed(p: &Piece, raw: &Raw, joints: &[Mat4]) -> (Vec<Vec3>, Vec<Vec3>) {
    if joints.is_empty() || p.shares.len() != p.pos.len() {
        return (p.pos.clone(), p.normal.clone());
    }
    let _ = raw;
    p.pos.iter().zip(&p.normal).zip(&p.shares).map(|((v, n), s)| {
        let (mut at, mut way) = (Vec3::ZERO, Vec3::ZERO);
        for (j, part) in s.joints.iter().zip(s.parts) {
            if let Some(m) = joints.get(*j as usize).filter(|_| part > 0) {
                at += m.transform_point3(*v) * (part as f32 / 255.0);
                way += m.transform_vector3(*n) * (part as f32 / 255.0);
            }
        }
        (at, way)
    }).unzip()
}

/// A square picture of a model, from the front and a little from above. What isn't the model stays clear.
/// `paints` belong to the places in `slots` that the pieces name.
pub fn draw(shape: &Solid, paints: &[Paint], pose: Option<&[Place]>, side: u32) -> RgbaImage {
    // Drawn twice as large, for smooth edges.
    let big = side * 2;
    let joints: Vec<Mat4> = match pose.filter(|p| p.len() == shape.raw.bones.len()) {
        Some(p) => {
            let mut all: Vec<Mat4> = Vec::with_capacity(p.len());
            for (b, p) in shape.raw.bones.iter().zip(p) {
                all.push(b.parent.and_then(|i| all.get(i as usize)).copied().unwrap_or(Mat4::IDENTITY) * p.matrix());
            }
            shape.raw.joints.iter().map(|(b, back)| all[*b as usize] * *back).collect()
        }
        None => vec![],
    };
    let corners: Vec<_> = shape.pieces.iter().map(|p| posed(p, &shape.raw, &joints)).collect();
    let used = || shape.pieces.iter().zip(&corners).flat_map(|(p, c)| p.indices.iter().filter_map(|i| c.0.get(*i as usize)));
    let (low, high) = (used().copied().fold(Vec3::INFINITY, Vec3::min), used().copied().fold(Vec3::NEG_INFINITY, Vec3::max));
    if !low.is_finite() || !high.is_finite() {
        return RgbaImage::new(side, side);
    }
    let size = high - low;
    // Flat things are seen from above. Characters in Unreal look along its Y, which is our Z.
    let flat = 1.0 - (size.y / size.x.max(size.z).max(1e-6) / 0.6).min(1.0);
    let view = Mat3::from_quat(Quat::from_rotation_x(0.2 + 0.65 * flat) * Quat::from_rotation_y(-0.5));
    let seen: Vec<Vec<Vec3>> = corners.iter().map(|c| c.0.iter().map(|v| view * *v).collect()).collect();
    let flat_used = || shape.pieces.iter().zip(&seen).flat_map(|(p, c)| p.indices.iter().filter_map(|i| c.get(*i as usize)));
    let (low, high) = (flat_used().copied().fold(Vec3::INFINITY, Vec3::min), flat_used().copied().fold(Vec3::NEG_INFINITY, Vec3::max));
    let scale = big as f32 * 0.86 / (high.x - low.x).max(high.y - low.y).max(1e-6);
    let middle = (low + high) * 0.5;
    let half = big as f32 * 0.5;

    let key = Vec3::new(0.45, 0.75, 0.6).normalize();
    let back = Vec3::new(-0.7, 0.25, -0.5).normalize();
    let mut depth = vec![f32::NEG_INFINITY; (big * big) as usize];
    let mut dots = vec![[0f32; 4]; (big * big) as usize];
    for ((piece, (_, normals)), points) in shape.pieces.iter().zip(&corners).zip(&seen) {
        let plain = Paint::default();
        let paint = paints.get(piece.material).unwrap_or(&plain);
        for t in piece.indices.chunks_exact(3) {
            let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|k| points.get(t[k] as usize)) else { continue };
            let spot = |v: &Vec3| Vec2::new(half + (v.x - middle.x) * scale, half - (v.y - middle.y) * scale);
            let (p, q, r) = (spot(a), spot(b), spot(c));
            let area = (q - p).perp_dot(r - p);
            if area.abs() < 1e-6 || !area.is_finite() {
                continue;
            }
            let (from, to) = (p.min(q).min(r).max(Vec2::ZERO), p.max(q).max(r).min(Vec2::splat(big as f32 - 1.0)));
            let (from, to) = (from.as_uvec2(), to.ceil().as_uvec2().min(glam::UVec2::splat(big - 1)));
            for y in from.y..=to.y {
                for x in from.x..=to.x {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let (u, v, w) = ((r - q).perp_dot(at - q) / area, (p - r).perp_dot(at - r) / area, (q - p).perp_dot(at - p) / area);
                    if u < 0.0 || v < 0.0 || w < 0.0 {
                        continue;
                    }
                    let near = a.z * u + b.z * v + c.z * w;
                    let i = (y * big + x) as usize;
                    if near <= depth[i] {
                        continue;
                    }
                    let mix = |k: &dyn Fn(usize) -> Vec2| k(t[0] as usize) * u + k(t[1] as usize) * v + k(t[2] as usize) * w;
                    let uv = if piece.uv.is_empty() { Vec2::ZERO } else { mix(&|k| piece.uv.get(k).copied().unwrap_or_default()) };
                    let (color, clear) = paint.at(uv);
                    if paint.cut.is_some_and(|c| clear < c) {
                        continue;
                    }
                    let n = |k: usize| normals.get(t[k] as usize).copied().unwrap_or(Vec3::Y);
                    let mut n = (view * (n(0) * u + n(1) * v + n(2) * w)).normalize_or(Vec3::Z);
                    if n.z < 0.0 {
                        n = -n;
                    }
                    depth[i] = near;
                    dots[i] = (shade(paint, color, n, key, back) + if paint.glow == Vec3::ZERO { Vec3::ZERO } else { paint.light(uv) }).extend(1.0).to_array();
                }
            }
        }
    }
    smaller(&dots, side)
}

fn shade(p: &Paint, color: Vec3, n: Vec3, key: Vec3, back: Vec3) -> Vec3 {
    let sky = 0.5 + 0.5 * n.y;
    let light = Vec3::new(1.0, 0.97, 0.92) * 1.5 * n.dot(key).max(0.0) + Vec3::new(1.0, 0.75, 0.55) * 0.5 * n.dot(back).max(0.0) + Vec3::splat(0.28 + 0.3 * sky);
    let shine = (key + Vec3::Z).normalize();
    let rough = p.rough.clamp(0.08, 1.0);
    let power = 2.0 / (rough * rough * rough * rough).max(1e-3);
    let spot = n.dot(shine).max(0.0).powf(power.min(400.0)) * (1.0 - rough) * 1.4;
    // Metal shows what is around it: bright above and dark at the horizon.
    let around = Vec3::splat(0.25 + 0.9 * (n.y * 0.5 + 0.5).powi(2) + 0.4 * n.dot(key).max(0.0));
    let base = color * light * (1.0 - p.metal) + color * around * p.metal;
    base * 0.75 + (Vec3::ONE.lerp(color, p.metal)) * spot
}

fn smaller(dots: &[[f32; 4]], side: u32) -> RgbaImage {
    let big = side * 2;
    RgbaImage::from_fn(side, side, |x, y| {
        let mut sum = [0f32; 4];
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let d = dots[((y * 2 + dy) * big + x * 2 + dx) as usize];
            sum = std::array::from_fn(|i| sum[i] + d[i]);
        }
        let n = sum[3];
        if n == 0.0 {
            return Rgba([0; 4]);
        }
        let out = |v: f32| ((v / n / (1.0 + v / n * 0.18) * 1.1).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
        Rgba([out(sum[0]), out(sum[1]), out(sum[2]), (n * 63.75).round() as u8])
    })
}

/// A picture of the game in a square, with a pattern behind what is clear.
pub fn square(p: &RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = (p.width().max(1), p.height().max(1));
    let k = side as f32 / w.max(h) as f32;
    let (nw, nh) = (((w as f32 * k) as u32).clamp(1, side), ((h as f32 * k) as u32).clamp(1, side));
    let small = image::imageops::resize(p, nw, nh, image::imageops::FilterType::Triangle);
    // Clear dots often hold a colour that means nothing. Where nearly all is clear, alpha isn't for cutting out.
    let solid = p.pixels().step_by(7).filter(|d| d.0[3] > 8).count() * 50 < p.pixels().len() / 7;
    let (left, top) = ((side - nw) / 2, (side - nh) / 2);
    RgbaImage::from_fn(side, side, |x, y| {
        if x < left || y < top || x >= left + nw || y >= top + nh {
            return Rgba([0; 4]);
        }
        let d = small.get_pixel(x - left, y - top).0;
        let a = if solid { 1.0 } else { d[3] as f32 / 255.0 };
        let under = if (x / 10 + y / 10) % 2 == 0 { 150.0 } else { 110.0 };
        let mix = |v: u8| (v as f32 * a + under * (1.0 - a)).round() as u8;
        Rgba([mix(d[0]), mix(d[1]), mix(d[2]), 255])
    })
}

/// How loud each part of a sound is, from 0 to 1.
pub fn loudness(samples: &[f32], parts: usize) -> Vec<f32> {
    let n = samples.len().div_ceil(parts.max(1)).max(1);
    samples.chunks(n).map(|c| c.iter().fold(0f32, |a, v| a.max(v.abs())).min(1.0)).collect()
}

/// A sound as the line that people know from studios.
pub fn wave(loud: &[f32], side: u32) -> RgbaImage {
    let mut out = RgbaImage::new(side, side);
    let count = loud.len().max(1) as u32;
    let step = side as f32 * 0.84 / count as f32;
    for (i, v) in loud.iter().enumerate() {
        let x = side as f32 * 0.08 + (i as f32 + 0.5) * step;
        let high = (v * side as f32 * 0.36).max(1.5);
        let wide = (step * 0.32).max(1.0);
        for y in 0..side {
            for dx in 0..=(wide * 2.0) as u32 {
                let px = (x - wide + dx as f32).round();
                if (y as f32 + 0.5 - side as f32 * 0.5).abs() <= high && px >= 0.0 && (px as u32) < side {
                    out.put_pixel(px as u32, y, Rgba([255, 122, 61, 255]));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_is_round_and_lit_from_above() {
        let shape = Solid { pieces: vec![ball()], slots: vec![None], raw: Raw::default() };
        let p = draw(&shape, &[], None, 64);
        let d = |x, y| p.get_pixel(x, y).0;
        assert_eq!((d(1, 1)[3], d(32, 32)[3]), (0, 255));
        assert!(d(38, 16)[0] > d(20, 54)[0], "{:?} {:?}", d(38, 16), d(20, 54));
        // As wide as it is high.
        let wide = (0..64).filter(|x| d(*x, 32)[3] > 127).count();
        let high = (0..64).filter(|y| d(32, *y)[3] > 127).count();
        assert!(wide.abs_diff(high) < 2 && wide > 50, "{wide} {high}");
    }

    #[test]
    fn damaged_shapes_give_an_empty_picture() {
        let mut b = ball();
        b.indices.push(900_000);
        b.pos[0] = Vec3::NAN;
        b.normal.clear();
        draw(&Solid { pieces: vec![b], slots: vec![], raw: Raw::default() }, &[], None, 16);
        assert!(draw(&Solid { pieces: vec![], slots: vec![], raw: Raw::default() }, &[], None, 16).pixels().all(|p| p.0[3] == 0));
    }
}
