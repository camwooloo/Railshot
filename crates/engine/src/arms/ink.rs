//! Skins that look like a drawing in ink, as the anime characters do: flat tones in two steps, lines around everything,
//! and a line of pure colour to each side. It is drawn by the same shader as those characters. Patterns that move don't show on it.

use crate::assets::Model;
use crate::import::PART_SURFACE;
use crate::kit::brush::{Canvas, luck};
use crate::living::{Coat, PAINTS};
use crate::scene::{Material, Rgb};
use crate::surface::{Info, Slip, Surface, Toon};
use glam::{IVec3, Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ink {
    pub line: Rgb,
    /// Width of the lines around it, in millimetres.
    pub wide: f32,
    /// What colours are multiplied with in the shade.
    pub shade: Rgb,
    /// The colours that slipped to the left and right, and how far, in pixels at 1080p.
    pub left: Rgb,
    pub right: Rgb,
    pub slip: f32,
    /// How many strokes of a pen lie on it, 0 to 1.
    pub strokes: f32,
    /// Paints with rows of dots, as in a printed comic.
    pub dots: Vec<String>,
}
impl Default for Ink {
    fn default() -> Self {
        Self { line: Rgb::hex(0x0d0b12), wide: 1.9, shade: Rgb::hex(0xa79cc8), left: Rgb::hex(0x22b8e6), right: Rgb::hex(0xf0323c), slip: 5.0, strokes: 0.8, dots: vec![] }
    }
}
impl Ink {
    pub fn check(&self) -> Result<(), String> {
        if let Some(p) = self.dots.iter().find(|p| !PAINTS.iter().any(|a| a.0 == **p)) {
            return Err(format!("drawn: there is no paint '{p}' for dots"));
        }
        if !(0.0..=6.0).contains(&self.wide) || !(0.0..=20.0).contains(&self.slip) || !(0.0..=1.0).contains(&self.strokes) {
            return Err("drawn: wide goes from 0 to 6 mm, slip from 0 to 20 pixels, and strokes from 0 to 1".into());
        }
        Ok(())
    }
    /// The picture of one colour. It repeats every 8 cm.
    fn picture(&self, color: Rgb, dots: bool, seed: i32) -> Canvas {
        let of = |c: Rgb| Vec3::from(c.0.map(|v| v as f32 / 255.0));
        let (base, shade, line) = (of(color), of(color) * of(self.shade), of(self.line));
        let mut c = Canvas::new(512, base);
        if dots {
            let n = 22.0;
            c.all(|p| {
                let q = vec2(p.x + p.y, p.y - p.x) * n * 0.5;
                let d = (q - q.floor() - 0.5).length();
                // Larger and smaller in turn, so that the tone swells across it.
                let size = 0.20 + 0.16 * (p.x * std::f32::consts::TAU).sin() * (p.y * std::f32::consts::TAU).cos();
                (shade, ((size - d) * 14.0 + 0.5).clamp(0.0, 1.0))
            });
        }
        // Groups of short strokes, as where a pen shades a plane. On dark colours they are lighter than it.
        let dark = base.element_sum() < 0.9;
        let pen = if dark { base + (Vec3::ONE - base) * 0.28 } else { line };
        for g in 0..(self.strokes * 9.0) as i32 {
            let r = |k: i32| luck(seed * 977 + g * 131 + k);
            let at = vec2(0.15 + 0.7 * r(1), 0.15 + 0.7 * r(2));
            for k in 0..3 + (r(3) * 4.0) as i32 {
                let from = at + vec2(0.022, 0.006) * k as f32;
                let way = vec2(0.5, 0.86) * (0.05 + 0.07 * r(10 + k));
                let wide = 0.0016 + 0.0016 * r(20 + k);
                c.stroke(&[(from, wide), (from + way * 0.6, wide * 0.8), (from + way, 0.0002)], pen, if dark { 0.5 } else { 0.8 });
            }
        }
        c
    }
}

/// Draw a finished model in ink. Each colour of it becomes a surface.
pub fn wear(model: &mut Model, ink: &Ink, coat: &Coat) {
    const TILE: f32 = 0.08;
    let size = model.size;
    // What all faces of a corner share, for lines that don't tear at hard edges.
    let key = |p: [f32; 3]| (Vec3::from(p) * size * 20_000.0).round().as_ivec3();
    let mut shared: HashMap<IVec3, Vec3> = HashMap::new();
    for t in model.mesh.indices.chunks_exact(3) {
        let p = [0, 1, 2].map(|k| model.mesh.vertices[t[k] as usize].pos);
        let n = ((Vec3::from(p[1]) - Vec3::from(p[0])) * size).cross((Vec3::from(p[2]) - Vec3::from(p[0])) * size).normalize_or_zero();
        for (k, p) in p.iter().enumerate() {
            // By the angle of each face there, so that it doesn't matter how a plane is cut into triangles.
            let q = [0, 1, 2].map(|j| model.mesh.vertices[t[(k + j) % 3] as usize].pos).map(|p| Vec3::from(p) * size);
            let angle = (q[1] - q[0]).angle_between(q[2] - q[0]);
            *shared.entry(key(*p)).or_default() += n * if angle.is_finite() { angle } else { 0.0 };
        }
    }
    let mut colors: Vec<u32> = vec![];
    let mut lists: Vec<Vec<u32>> = vec![];
    for t in model.mesh.indices.chunks_exact(3) {
        let code = model.mesh.vertices[t[0] as usize].part & 0x0fff_ffff;
        let i = colors.iter().position(|c| *c == code).unwrap_or_else(|| {
            colors.push(code);
            lists.push(vec![]);
            colors.len() - 1
        });
        lists[i].extend_from_slice(t);
    }
    for v in &mut model.mesh.vertices {
        let Some(i) = colors.iter().position(|c| *c == v.part & 0x0fff_ffff) else { continue };
        let (n, t) = (Vec3::from(v.normal), Vec3::from(v.tangent));
        let long = vec2((t * size).length(), (n.cross(t) * size).length());
        v.uv = (Vec2::from(v.uv) * long / TILE).to_array();
        v.tangent = (shared[&key(v.pos)].normalize_or(vec3(0.0, 1.0, 0.0)) * size).normalize_or(Vec3::Y).to_array();
        v.part = PART_SURFACE | i as u32;
    }
    let linear = |c: Rgb| c.linear().to_array();
    model.surfaces = colors.iter().enumerate().map(|(i, code)| {
        let color = Rgb([(code >> 16) as u8, (code >> 8) as u8, *code as u8]);
        let glows = code >> 24 & 15 == Material::Glowing as u32;
        let dots = ink.dots.iter().any(|d| PAINTS.iter().position(|p| p.0 == d).is_some_and(|s| { let Rgb(c) = coat.color(s); c.iter().zip(color.0).all(|(a, b)| a.abs_diff(b) <= 1) }));
        let toon = Toon {
            shade: linear(ink.shade), edge: 0.12, soft: 0.015, line: linear(ink.line), line_width: if ink.wide > 0.0 { ink.wide } else { 0.0 }, shine: 0.0, rim: 0.0, hard: true,
            slip: (ink.slip > 0.0).then(|| Slip { left: linear(ink.left), right: linear(ink.right), wide: ink.slip }), ..Default::default()
        };
        let info = Info { about: format!("Ink {}", i + 1), tile: TILE, color: linear(color), roughness: 0.9, glow: if glows { 1.6 } else { 0.0 }, normal_strength: 0.0, toon: Some(toon), ..Default::default() };
        Surface { info, color: (!glows).then(|| ink.picture(color, dots, i as i32 + 1).picture()), ..Default::default() }
    }).collect();
    let mut from = 0;
    model.mesh.groups = lists.iter().enumerate().map(|(i, l)| { let r = from..from + l.len() as u32; from = r.end; (r, i) }).collect();
    model.mesh.indices = lists.concat();
}

pub fn guide() -> &'static str {
    "  drawn        {} makes it look like a drawing in ink, as the anime characters do: flat colours, lines around everything and coloured edges. Patterns (layers) don't show on it,
               so its colours, shapes, seams and bits do the work. Strong, plain colours in few large areas and jagged outlines suit it. first-print shows it. Each setting can be left out:
               {\"line\": \"#0d0b12\", \"wide\": 1.9, \"shade\": \"#a79cc8\", \"left\": \"#22b8e6\", \"right\": \"#f0323c\", \"slip\": 5, \"strokes\": 0.8, \"dots\": [\"second\"]}
               wide: millimetres of the line. slip: pixels of the coloured edges, 0 for none. strokes: pen strokes, 0 to 1. dots: the paints that get printed dots"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawn_skin_has_a_surface_for_each_colour() {
        for part in ["arms/rifle-body/first-print", "arms/rifle-hands/first-print"] {
            let m = crate::arms::make(part, std::path::Path::new("none")).unwrap();
            assert!(m.surfaces.len() > 3, "{part}: {}", m.surfaces.len());
            assert_eq!(m.mesh.groups.iter().map(|g| g.0.len()).sum::<usize>(), m.mesh.indices.len());
            assert!(m.surfaces.iter().all(|s| s.info.toon.as_ref().is_some_and(|t| t.hard && t.slip.is_some())));
            assert!(m.mesh.vertices.iter().all(|v| (Vec3::from(v.tangent).length() - 1.0).abs() < 0.01), "{part}: a line has no direction");
        }
        assert!(Ink { dots: vec!["blue".into()], ..Default::default() }.check().unwrap_err().contains("blue"));
    }
}
