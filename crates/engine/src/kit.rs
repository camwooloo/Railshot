//! Ready-made building blocks: detailed houses, trees, lamps, machines and pickups, made by the engine itself.
//! A block is a model named `kit/<name>/<variant>`. The same name always gives the same shape, so scenes only keep names.
//! The front of a block looks towards +Z, and its origin is on the ground in its middle.

use crate::assets::{Model, PartInfo, Tri, part_code};
use crate::import::PART_SURFACE;
use crate::mesh::Vertex;
use crate::scene::{Material, Rgb};
use crate::surface::Surface;
use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub mod anime;
pub(crate) mod brush;
mod carved;
mod city;
mod hall;
mod land;
mod moor;
mod nature;
mod parts;
pub mod people;
mod places;
mod plants;
mod ruins;
mod shrine;
pub mod slab;
pub mod solids;
mod tactical;
mod village;

pub const PREFIX: &str = "kit/";
/// Metres that one picture of masonry covers.
const MASONRY: f32 = 2.2;
/// Variants are numbered from 1. Any number works, but more than this many adds nothing.
pub const MAX_VARIANT: u32 = 999;

/// A lamp that belongs to a block, measured from its origin.
#[derive(Clone, Debug)]
pub struct Lamp {
    pub at: Vec3,
    pub color: Rgb,
    pub intensity: f32,
    pub range: f32,
}

pub struct Block {
    pub name: &'static str,
    pub theme: &'static str,
    pub about: &'static str,
    pub make: fn(&mut Maker),
}

pub fn all() -> impl Iterator<Item = &'static Block> {
    [
        village::BLOCKS,
        nature::BLOCKS,
        land::BLOCKS,
        moor::BLOCKS,
        carved::BLOCKS,
        city::BLOCKS,
        people::BLOCKS,
        places::BLOCKS,
        shrine::BLOCKS,
        plants::BLOCKS,
        ruins::BLOCKS,
        hall::BLOCKS,
        tactical::BLOCKS,
        anime::BLOCKS,
        solids::BLOCKS,
    ]
    .into_iter()
    .flatten()
}
pub fn find(name: &str) -> Option<&'static Block> {
    all().find(|b| b.name == name)
}
pub fn model_name(block: &str, variant: u32) -> String {
    format!("{PREFIX}{block}/{variant}")
}

/// The same block always gets the same chances.
fn seed(block: &Block, variant: u32) -> u32 {
    block
        .name
        .bytes()
        .fold(variant.wrapping_mul(0x9e37_79b9), |h, c| {
            (h ^ c as u32).wrapping_mul(0x0100_0193)
        })
}

/// Make the block with this full name.
pub fn make(name: &str) -> Result<Model, String> {
    let rest = name.strip_prefix(PREFIX).ok_or("not a building block")?;
    let (block, variant) = rest.split_once('/').unwrap_or((rest, "1"));
    let variant = variant
        .parse()
        .ok()
        .filter(|v| (1..=MAX_VARIANT).contains(v))
        .ok_or_else(|| format!("'{name}': the variant must be a number from 1 to {MAX_VARIANT}"))?;
    let block = find(block).ok_or_else(|| {
        let names: Vec<&str> = all()
            .filter(|b| !b.theme.is_empty())
            .map(|b| b.name)
            .collect();
        format!(
            "there is no building block called '{block}'. There are: {}",
            names.join(", ")
        )
    })?;
    let mut m = Maker::new(seed(block, variant), variant);
    (block.make)(&mut m);
    finish(m, block.name)
}

/// What a maker has built, as a model.
pub(crate) fn finish(m: Maker, name: &str) -> Result<Model, String> {
    if let Some(model) = m.whole {
        return Ok(model);
    }
    let count = m.tris.len();
    let info = PartInfo {
        name: name.into(),
        material: String::new(),
        surface: Material::Plain,
        color: None,
        triangles: count,
    };
    let corners: Vec<Vec3> = m
        .sheets
        .iter()
        .flat_map(|s| s.corners.iter().map(|c| c.0))
        .collect();
    let mut model = Model::build_with(m.tris, vec![info], &corners)?;
    for s in m.sheets {
        s.join(&mut model);
    }
    model.lamps = m.lamps;
    Ok(model)
}

/// A picture with holes, and the flat cards that show pieces of it: leaves, blossom and grass.
pub struct Sheet {
    surface: Surface,
    /// Place, normal and place on the picture, four for each card.
    corners: Vec<(Vec3, Vec3, Vec2)>,
}

impl Sheet {
    fn join(self, model: &mut Model) {
        let (start, from, number) = (
            model.mesh.vertices.len() as u32,
            model.mesh.indices.len() as u32,
            model.surfaces.len(),
        );
        for card in self.corners.chunks_exact(4) {
            // The direction in which the picture runs to the right, whichever way the card lies on it.
            let (a, b) = (card[1].0 - card[0].0, card[2].0 - card[0].0);
            let (p, q) = (card[1].2 - card[0].2, card[2].2 - card[0].2);
            let turn = p.x * q.y - q.x * p.y;
            let along = if turn.abs() > 1e-9 {
                (a * q.y - b * p.y) / turn
            } else {
                a
            };
            let along = (along / model.size).normalize_or(Vec3::X);
            for (p, n, uv) in card {
                model.mesh.vertices.push(Vertex {
                    pos: ((*p - model.centre) / model.size).to_array(),
                    normal: (*n * model.size).normalize_or(Vec3::Y).to_array(),
                    tangent: along.to_array(),
                    uv: uv.to_array(),
                    part: PART_SURFACE
                        | if self.surface.info.cutout { CARD } else { 0 }
                        | number as u32,
                });
            }
        }
        let cards = self.corners.len() as u32 / 4;
        model
            .mesh
            .indices
            .extend((0..cards).flat_map(|c| [0, 1, 2, 0, 2, 3].map(|k| start + c * 4 + k)));
        model.mesh.groups.push((from..from + cards * 6, number));
        model.parts.push(PartInfo {
            name: self.surface.info.about.clone(),
            material: self.surface.info.about.clone(),
            surface: Material::Plain,
            color: None,
            triangles: cards as usize * 2,
        });
        model.surfaces.push(self.surface);
    }
}

/// Builds up a block from simple solids.
pub struct Maker {
    pub(crate) tris: Vec<Tri>,
    pub lamps: Vec<Lamp>,
    pub variant: u32,
    seed: u32,
    m: Mat4,
    part: u32,
    grain: Vec3,
    base: (Material, Rgb),
    /// For blocks that are made in another way than from solids.
    whole: Option<Model>,
    pub sheets: Vec<Sheet>,
    /// The sheet that all stone gets instead of the plain material, how many stones there are so far, and where on it the last one lies.
    masonry: Option<(usize, i32, Vec2)>,
    /// Stone keeps its painted colour for now, although the block has masonry.
    pub plain: bool,
    /// Every solid as it is made, when somebody wants to know. More than 0 `inside` is within one that is written down.
    solids: Option<Vec<solids::Solid>>,
    inside: u32,
    /// Paint wears off the softened edges of what is made now.
    pub(crate) wears: bool,
}

impl Maker {
    pub(crate) fn new(seed: u32, variant: u32) -> Self {
        Self {
            tris: vec![],
            lamps: vec![],
            variant,
            seed: seed | 1,
            m: Mat4::IDENTITY,
            part: 0,
            grain: Vec3::ZERO,
            base: (Material::Plain, Rgb([128; 3])),
            whole: None,
            sheets: vec![],
            masonry: None,
            plain: false,
            solids: None,
            inside: 0,
            wears: false,
        }
    }

    // Pictures

    pub fn sheet(&mut self, surface: Surface) -> usize {
        self.sheets.push(Sheet {
            surface,
            corners: vec![],
        });
        self.sheets.len() - 1
    }
    /// A flat card with a piece of a sheet on it. The corners start at the lower left and go around counter-clockwise.
    pub fn card(&mut self, sheet: usize, p: [Vec3; 4], n: [Vec3; 4], low: Vec2, high: Vec2) {
        let uv = [vec2(low.x, high.y), high, vec2(high.x, low.y), low];
        let m = self.m;
        for i in 0..4 {
            self.sheets[sheet].corners.push((
                m.transform_point3(p[i]),
                m.transform_vector3(n[i]).normalize_or(Vec3::Y),
                uv[i],
            ));
        }
    }

    /// A bough or trunk with a sheet of bark around it, along a smooth line through these points. It is never quite round.
    pub fn bough(&mut self, sheet: usize, path: &[(Vec3, f32)], sides: usize) {
        if self.solids.is_some() {
            let Rgb([r, g, b]) = solids::bark(&self.sheets[sheet].surface);
            let old = (self.base, self.part);
            self.base.0 = Material::Walnut;
            self.part = part_code(Material::Walnut, Some(Rgb([r, g, b])));
            self.note_pipe(path);
            (self.base, self.part) = old;
        }
        let at = |i: isize| path[i.clamp(0, path.len() as isize - 1) as usize];
        let steps = 4;
        let count = (path.len() - 1) * steps + 1;
        let line: Vec<(Vec3, f32)> = (0..count)
            .map(|k| {
                let (i, t) = ((k / steps) as isize, (k % steps) as f32 / steps as f32);
                let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
                let p = (b.0 * 2.0
                    + (c.0 - a.0) * t
                    + (a.0 * 2.0 - b.0 * 5.0 + c.0 * 4.0 - d.0) * t * t
                    + (b.0 * 3.0 - a.0 - c.0 * 3.0 + d.0) * t * t * t)
                    * 0.5;
                (p, b.1 + (c.1 - b.1) * t * t * (3.0 - 2.0 * t))
            })
            .collect();
        let repeat = (line.iter().map(|l| l.1).fold(0.0, f32::max) * TAU / 0.95)
            .round()
            .max(1.0);
        let seed = self.r(0.0, 50.0);
        let mut side = Vec3::ZERO;
        let mut far = self.r(0.0, 1.0);
        let mut rings: Vec<Vec<(Vec3, Vec3, Vec2)>> = vec![];
        for (k, &(p, r)) in line.iter().enumerate() {
            let d = (line[(k + 1).min(count - 1)].0 - line[k.max(1) - 1].0).normalize_or(Vec3::Y);
            side = (if side == Vec3::ZERO {
                d.any_orthonormal_vector()
            } else {
                side - d * side.dot(d)
            })
            .normalize_or(d.any_orthonormal_vector());
            let other = d.cross(side);
            if k > 0 {
                far += p.distance(line[k - 1].0) / 0.95;
            }
            let swell = |a: f32| {
                1.0 + 0.075 * (a * 3.0 + seed + p.y * 0.8).sin()
                    + 0.05 * (a * 5.0 - seed * 2.0 + p.y * 1.7).sin()
            };
            rings.push(
                (0..=sides)
                    .map(|s| {
                        let a = s as f32 / sides as f32 * TAU;
                        let out = side * a.cos() + other * a.sin();
                        let round = other * a.cos() - side * a.sin();
                        let slope = (swell(a + 0.05) - swell(a - 0.05)) / 0.1;
                        (
                            p + out * r * swell(a),
                            (out - round * slope).normalize(),
                            vec2(s as f32 / sides as f32 * repeat, far),
                        )
                    })
                    .collect(),
            );
        }
        let m = self.m;
        for w in rings.windows(2) {
            for s in 0..sides {
                for (p, n, uv) in [w[0][s], w[0][s + 1], w[1][s + 1], w[1][s]] {
                    self.sheets[sheet].corners.push((
                        m.transform_point3(p),
                        m.transform_vector3(n).normalize_or(Vec3::Y),
                        uv,
                    ));
                }
            }
        }
    }

    // Chance

    fn next(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
    pub fn r(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.next()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.next() < p
    }
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[((self.next() * from.len() as f32) as usize).min(from.len() - 1)]
    }
    /// The first variants go through a list in order, so that they differ for certain.
    pub fn choose<T: Copy>(&self, from: &[T]) -> T {
        from[(self.variant as usize - 1) % from.len()]
    }

    // Colour and place

    /// From now on, whatever is painted as stone shows this surface. Every piece gets another part of it. `None` ends it.
    pub fn stone_like(&mut self, surface: Option<Surface>) {
        self.masonry = surface.map(|s| (self.sheet(s), 0, Vec2::ZERO));
    }
    /// Put a face onto the sheet of the masonry, laid on from the side it looks to. False when it is no such face.
    fn laid(&mut self, p: [Vec3; 4], n: [Vec3; 4]) -> bool {
        let Some((sheet, _, from)) = self
            .masonry
            .filter(|_| !self.plain && self.base.0 == Material::Stone && self.part & LEAF == 0)
        else {
            return false;
        };
        let flat = (p[1] - p[0])
            .cross(p[2] - p[0])
            .normalize_or((p[2] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y));
        let a = flat.abs();
        let (axis, right) = if a.y > a.x && a.y > a.z {
            (Vec3::Y * flat.y.signum(), Vec3::X)
        } else if a.x > a.z {
            (Vec3::X * flat.x.signum(), Vec3::NEG_Z * flat.x.signum())
        } else {
            (Vec3::Z * flat.z.signum(), Vec3::X * flat.z.signum())
        };
        let down = -axis.cross(right);
        let m = self.m;
        let turn = glam::Mat3::from_mat4(m).inverse().transpose();
        for i in 0..4 {
            let normal = if n[i] == Vec3::ZERO { flat } else { n[i] };
            let uv = vec2(p[i].dot(right), p[i].dot(down)) / MASONRY + from;
            self.sheets[sheet].corners.push((
                m.transform_point3(p[i]),
                (turn * normal).normalize_or(Vec3::Y),
                uv,
            ));
        }
        true
    }

    pub fn paint(&mut self, material: Material, color: u32) {
        if let Some((_, count, from)) = &mut self.masonry {
            *count += 1;
            *from = vec2(brush::luck(*count * 2 + 91), brush::luck(*count * 2 + 4092));
        }
        self.base = (material, Rgb::hex(color));
        self.part = part_code(material, Some(self.base.1));
        self.grain = Vec3::ZERO;
    }
    /// The same paint, a little lighter or darker by chance.
    pub fn vary(&mut self, amount: f32) {
        let k = 1.0 + self.r(-amount, amount);
        let warm = self.r(-amount, amount) * 0.25;
        let Rgb([r, g, b]) = self.base.1;
        let f = |v: u8, k: f32| (v as f32 * k).clamp(0.0, 255.0) as u8;
        let leaf = self.part & LEAF;
        self.part = part_code(
            self.base.0,
            Some(Rgb([f(r, k + warm), f(g, k), f(b, k - warm)])),
        ) | leaf;
    }
    /// Leaves let light through and get no outlines, and nobody bumps into them.
    pub fn leaf_paint(&mut self, color: u32) {
        self.paint(Material::Plain, color);
        self.part |= LEAF;
    }
    pub fn grain(&mut self, along: Vec3) {
        self.grain = along;
    }
    pub fn lamp(&mut self, at: Vec3, color: u32, intensity: f32, range: f32) {
        self.lamps.push(Lamp {
            at: self.m.transform_point3(at),
            color: Rgb::hex(color),
            intensity,
            range,
        });
    }
    /// Build something at another place, turned around the vertical axis by degrees.
    pub fn at(&mut self, pos: Vec3, yaw: f32, f: impl FnOnce(&mut Self)) {
        self.turned(pos, Quat::from_rotation_y(yaw.to_radians()), f);
    }
    pub fn turned(&mut self, pos: Vec3, rot: Quat, f: impl FnOnce(&mut Self)) {
        let old = self.m;
        self.m = old * Mat4::from_rotation_translation(rot, pos);
        f(self);
        self.m = old;
    }

    /// Stretch or flatten what is built inside.
    pub fn scaled(&mut self, pos: Vec3, by: Vec3, f: impl FnOnce(&mut Self)) {
        let old = self.m;
        self.m = old * Mat4::from_scale_rotation_translation(by, Quat::IDENTITY, pos);
        f(self);
        self.m = old;
    }

    // Solids

    pub fn tri(&mut self, p: [Vec3; 3], n: [Vec3; 3]) {
        self.note_flat(&p, solids::SHEET, 1.0);
        if self.laid([p[0], p[1], p[2], p[2]], [n[0], n[1], n[2], n[2]]) {
            return;
        }
        let m = self.m;
        // Normals of flattened things turn the other way.
        let turn = glam::Mat3::from_mat4(m).inverse().transpose();
        self.tris.push(Tri {
            pos: p.map(|p| m.transform_point3(p)),
            normal: n.map(|n| (turn * n).normalize_or_zero()),
            part: self.part,
            grain: m.transform_vector3(self.grain),
        });
    }
    pub fn quad(&mut self, p: [Vec3; 4], n: [Vec3; 4]) {
        self.note_flat(&p, solids::SHEET, 1.0);
        if self.laid(p, n) {
            return;
        }
        self.inside += 1;
        self.tri([p[0], p[1], p[2]], [n[0], n[1], n[2]]);
        self.tri([p[0], p[2], p[3]], [n[0], n[2], n[3]]);
        self.inside -= 1;
    }
    /// A flat face with corners counter-clockwise as seen from outside.
    pub fn face(&mut self, p: &[Vec3]) {
        self.note_flat(p, solids::SHEET, 1.0);
        self.inside += 1;
        for i in 1..p.len() - 1 {
            self.tri([p[0], p[i], p[i + 1]], [Vec3::ZERO; 3]);
        }
        self.inside -= 1;
    }
    /// A box with softened edges.
    pub fn cube(&mut self, centre: Vec3, size: Vec3) {
        self.block(centre, size, (size.min_element() * 0.18).min(0.025));
    }
    pub fn block(&mut self, c: Vec3, size: Vec3, bevel: f32) {
        self.note(solids::Form::Box, c, Quat::IDENTITY, size);
        self.inside += 1;
        let h = size * 0.5;
        let b = bevel.min(h.min_element() * 0.95);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        // The corner of a face, drawn back from the edges.
        let corner = |axis: usize, s: Vec3| c + s * (h - Vec3::splat(b)) + axes[axis] * s[axis] * b;
        for a in 0..3 {
            let (u, v) = (axes[(a + 1) % 3], axes[(a + 2) % 3]);
            for s in [-1.0, 1.0] {
                let n = axes[a] * s;
                let k = |x: f32, y: f32| corner(a, n + u * x * s + v * y);
                self.quad(
                    [k(-1.0, -1.0), k(1.0, -1.0), k(1.0, 1.0), k(-1.0, 1.0)],
                    [n; 4],
                );
            }
        }
        if b < 0.002 {
            self.inside -= 1;
            return;
        }
        let paint = self.part;
        if self.wears {
            self.part |= crate::assets::WORN;
        }
        for a in 0..3 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                let e = |along: f32| axes[a] * along + axes[u] * x + axes[v] * y;
                let (nu, nv) = (axes[u] * x, axes[v] * y);
                let mut p = [
                    corner(u, e(-1.0)),
                    corner(u, e(1.0)),
                    corner(v, e(1.0)),
                    corner(v, e(-1.0)),
                ];
                let mut n = [nu, nu, nv, nv];
                if x * y > 0.0 {
                    p.reverse();
                    n.reverse();
                }
                self.quad(p, n);
            }
        }
        for i in 0..8 {
            let s = vec3(
                if i & 1 > 0 { 1.0 } else { -1.0 },
                if i & 2 > 0 { 1.0 } else { -1.0 },
                if i & 4 > 0 { 1.0 } else { -1.0 },
            );
            let mut p = [corner(0, s), corner(1, s), corner(2, s)];
            let mut n = [axes[0] * s.x, axes[1] * s.y, axes[2] * s.z];
            if s.x * s.y * s.z < 0.0 {
                p.swap(1, 2);
                n.swap(1, 2);
            }
            self.tri(p, n);
        }
        self.part = paint;
        self.inside -= 1;
    }
    /// A box from one point to another, with the grain of the wood along it.
    pub fn beam(&mut self, a: Vec3, b: Vec3, wide: f32, deep: f32) {
        let d = b - a;
        let rot = if d.normalize().y.abs() > 0.999 {
            Quat::from_rotation_arc(Vec3::Y, d.normalize())
        } else {
            let y = d.normalize();
            let x = y.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
            Quat::from_mat3(&glam::Mat3::from_cols(x, y, x.cross(y)))
        };
        let old = self.grain;
        self.grain = Vec3::Y;
        self.turned((a + b) * 0.5, rot, |k| {
            k.cube(Vec3::ZERO, vec3(wide, d.length(), deep))
        });
        self.grain = old;
    }
    /// A round body: radius and height, from the bottom up. Sharp bends in the outline stay sharp.
    pub fn lathe(&mut self, outline: &[(f32, f32)], sides: usize) {
        self.note_round(outline);
        self.inside += 1;
        let normal = |i: usize| {
            let d = vec2(
                outline[i + 1].0 - outline[i].0,
                outline[i + 1].1 - outline[i].1,
            )
            .normalize_or_zero();
            vec2(d.y, -d.x)
        };
        let count = outline.len() - 1;
        for i in 0..count {
            let n = normal(i);
            let soft = |j: usize| {
                let o = normal(j);
                if o.dot(n) > 0.75 {
                    (o + n).normalize()
                } else {
                    n
                }
            };
            let low = if i > 0 { soft(i - 1) } else { n };
            let high = if i + 1 < count { soft(i + 1) } else { n };
            for s in 0..sides {
                let (a, b) = (
                    s as f32 / sides as f32 * TAU,
                    (s + 1) as f32 / sides as f32 * TAU,
                );
                let p = |k: usize, t: f32| {
                    vec3(t.sin() * outline[k].0, outline[k].1, t.cos() * outline[k].0)
                };
                let q = |n: Vec2, t: f32| vec3(t.sin() * n.x, n.y, t.cos() * n.x);
                self.quad(
                    [p(i, a), p(i, b), p(i + 1, b), p(i + 1, a)],
                    [q(low, a), q(low, b), q(high, b), q(high, a)],
                );
            }
        }
        self.inside -= 1;
    }
    pub fn lathe_at(&mut self, foot: Vec3, outline: &[(f32, f32)], sides: usize) {
        self.at(foot, 0.0, |k| k.lathe(outline, sides));
    }
    /// A round post standing on `foot`, closed at both ends.
    pub fn post(&mut self, foot: Vec3, r0: f32, r1: f32, height: f32, sides: usize) {
        let e = (r1.min(r0) * 0.15).min(0.02);
        self.at(foot, 0.0, |k| {
            k.lathe(
                &[
                    (0.0, 0.0),
                    (r0 - e, 0.0),
                    (r0, e),
                    (r1, height - e),
                    (r1 - e, height),
                    (0.0, height),
                ],
                sides,
            )
        });
    }
    /// A round bar between two points.
    pub fn bar(&mut self, a: Vec3, b: Vec3, r: f32, sides: usize) {
        let d = b - a;
        self.turned(a, Quat::from_rotation_arc(Vec3::Y, d.normalize()), |k| {
            k.lathe(
                &[(0.0, 0.0), (r, 0.0), (r, d.length()), (0.0, d.length())],
                sides,
            )
        });
    }
    /// A pipe or branch through points, each with its radius.
    pub fn tube(&mut self, path: &[(Vec3, f32)], sides: usize) {
        self.note_pipe(path);
        self.inside += 1;
        let mut side = Vec3::ZERO;
        let rings: Vec<(Vec3, f32, Vec3, Vec3)> = (0..path.len())
            .map(|i| {
                let d = (path[(i + 1).min(path.len() - 1)].0 - path[i.max(1) - 1].0)
                    .normalize_or(Vec3::Y);
                side = (if side == Vec3::ZERO {
                    d.any_orthonormal_vector()
                } else {
                    side - d * side.dot(d)
                })
                .normalize_or(d.any_orthonormal_vector());
                (path[i].0, path[i].1, side, d.cross(side))
            })
            .collect();
        for w in rings.windows(2) {
            for s in 0..sides {
                let dir = |r: &(Vec3, f32, Vec3, Vec3), s: usize| {
                    let a = s as f32 / sides as f32 * TAU;
                    r.2 * a.cos() + r.3 * a.sin()
                };
                let n = [
                    dir(&w[0], s),
                    dir(&w[0], s + 1),
                    dir(&w[1], s + 1),
                    dir(&w[1], s),
                ];
                self.quad(
                    [
                        w[0].0 + n[0] * w[0].1,
                        w[0].0 + n[1] * w[0].1,
                        w[1].0 + n[2] * w[1].1,
                        w[1].0 + n[3] * w[1].1,
                    ],
                    n,
                );
            }
        }
        self.inside -= 1;
    }
    /// A lump: `rough` pushes the surface in and out. `sharp` gives it flat faces, as on broken stone.
    pub fn lump(&mut self, centre: Vec3, radius: Vec3, detail: usize, rough: f32, sharp: bool) {
        self.note(solids::Form::Ball, centre, Quat::IDENTITY, radius * 2.0);
        self.inside += 1;
        let shift = vec3(self.r(0.0, 50.0), self.r(0.0, 50.0), self.r(0.0, 50.0));
        let point = |d: Vec3| {
            let n = noise(d * 1.4 + shift) * 0.7 + noise(d * 3.3 + shift) * 0.3;
            centre + d * radius * (1.0 + (n - 0.5) * 2.0 * rough)
        };
        for t in ball(detail) {
            let p = t.map(point);
            let n = if sharp {
                [Vec3::ZERO; 3]
            } else {
                t.map(|d| {
                    let u = d.any_orthonormal_vector();
                    let v = d.cross(u);
                    (point((d + u * 0.08).normalize()) - point((d - u * 0.08).normalize())).cross(
                        point((d + v * 0.08).normalize()) - point((d - v * 0.08).normalize()),
                    )
                })
            };
            self.tri(p, n);
        }
        self.inside -= 1;
    }
    /// A crown of leaves around a dark core. `colors` go from the shade to the light.
    pub fn crown(&mut self, centre: Vec3, radius: Vec3, count: usize, leaf: f32, colors: &[u32]) {
        self.leaf_paint(colors[0]);
        self.vary(0.1);
        self.part |= LEAF;
        self.note(solids::Form::Ball, centre, Quat::IDENTITY, radius * 2.0);
        self.inside += 1;
        self.lump(centre, radius * 0.8, 1, 0.12, false);
        // More and smaller leaves than asked for, in little sprays of three.
        let (count, leaf) = (count * 2, leaf * 0.72);
        for i in 0..count {
            // Spread evenly over a ball, then shaken.
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
            let (y, a) = (
                (y + self.r(-0.09, 0.09)).clamp(-1.0, 1.0),
                i as f32 * 2.399_963 + self.r(-0.9, 0.9),
            );
            let r = (1.0 - y * y).sqrt();
            let d = vec3(a.cos() * r, y, a.sin() * r);
            if d.y < -0.75 {
                continue;
            }
            let out = self.r(0.84, 1.1);
            let light = ((d.y * 0.5 + 0.5) * 0.65 + (out - 0.84) * 1.3).clamp(0.0, 0.999);
            let c = colors[(light * colors.len() as f32) as usize];
            self.leaf_paint(c);
            self.vary(0.13);
            self.part |= LEAF;
            let tilt = vec3(self.r(-0.7, 0.7), self.r(-0.5, 0.7), self.r(-0.7, 0.7));
            // Any way around, so that they don't lie in rows, and hanging a little.
            let (u, v) = d.any_orthonormal_pair();
            let turn = self.r(0.0, TAU);
            let along = (u * turn.cos() + v * turn.sin() + d * 0.35 - Vec3::Y * 0.4 + tilt * 0.5)
                .normalize_or(u);
            let s = leaf * self.r(0.7, 1.25);
            let up = (d + tilt * 0.6).normalize();
            self.leaf(centre + d * radius * out, along, up, s, s * 0.5, d);
        }
        self.inside -= 1;
    }
    /// One leaf, or a tuft of them: a folded blade seen from both sides. `soft` is where its light comes from.
    pub fn leaf(&mut self, at: Vec3, along: Vec3, up: Vec3, long: f32, wide: f32, soft: Vec3) {
        self.inside += 1;
        let side = along.cross(up).normalize_or(along.any_orthonormal_vector());
        let up = side.cross(along).normalize_or(Vec3::Y);
        let (a, b) = (
            at - along * long * 0.5,
            at + along * long * 0.5 - up * long * 0.12,
        );
        let (l, r) = (
            at + side * wide * 0.5 - up * wide * 0.15,
            at - side * wide * 0.5 - up * wide * 0.15,
        );
        let n = (soft * 1.6 + up * 0.5).normalize_or(Vec3::Y);
        for t in [[a, l, b], [a, b, r]] {
            self.tri(t, [n; 3]);
            self.tri([t[0], t[2], t[1]], [n; 3]);
        }
        self.inside -= 1;
    }
    /// A blade of grass.
    pub fn blade(&mut self, foot: Vec3, tip: Vec3, wide: f32) {
        self.inside += 1;
        let d = tip - foot;
        let side = d
            .cross(vec3(d.z, 0.0, -d.x) + vec3(0.01, 0.0, 0.02))
            .cross(Vec3::Y)
            .normalize_or(Vec3::X)
            * wide
            * 0.5;
        let mid = foot + d * 0.55 + Vec3::Y * d.y * 0.12;
        let n = (Vec3::Y * 2.0 + d.normalize()).normalize();
        for t in [
            [foot - side, foot + side, mid + side * 0.7],
            [foot - side, mid + side * 0.7, mid - side * 0.7],
            [mid - side * 0.7, mid + side * 0.7, tip],
        ] {
            self.tri(t, [n; 3]);
            self.tri([t[0], t[2], t[1]], [n; 3]);
        }
        self.inside -= 1;
    }
    /// A flat outline in X and Y with thickness along Z, given counter-clockwise. It must bulge outwards everywhere.
    pub fn plate(&mut self, outline: &[Vec2], centre: Vec3, deep: f32) {
        self.note_plate(outline, centre, deep);
        self.inside += 1;
        let p = |i: usize, z: f32| centre + outline[i % outline.len()].extend(z * deep * 0.5);
        let n = outline.len();
        let front: Vec<Vec3> = (0..n).map(|i| p(i, 1.0)).collect();
        let back: Vec<Vec3> = (0..n).rev().map(|i| p(i, -1.0)).collect();
        self.face(&front);
        self.face(&back);
        for i in 0..n {
            self.face(&[p(i, 1.0), p(i, -1.0), p(i + 1, -1.0), p(i + 1, 1.0)]);
        }
        self.inside -= 1;
    }
    /// Stones of different sizes in rows, for walls. It fills a box that stands on y, `size` is its full size.
    pub fn masonry(&mut self, foot: Vec3, size: Vec3, row: f32, colors: &[u32]) {
        if let Some(c) = colors.first().filter(|_| self.solids.is_some()) {
            self.paint(Material::Cobblestone, *c);
        }
        self.note(
            solids::Form::Box,
            foot + Vec3::Y * size.y * 0.5,
            Quat::IDENTITY,
            size,
        );
        self.inside += 1;
        let rows = (size.y / row).round().max(1.0) as usize;
        let h = size.y / rows as f32;
        for j in 0..rows {
            let mut x = -size.x * 0.5;
            while x < size.x * 0.5 - 0.001 {
                let mut w = self.r(1.1, 2.3) * h;
                if size.x * 0.5 - x - w < h * 0.7 {
                    w = size.x * 0.5 - x;
                }
                let c = self.pick(colors);
                self.paint(Material::Stone, c);
                self.vary(0.12);
                let out = self.r(-0.02, 0.025);
                let gap = 0.014;
                self.block(
                    foot + vec3(x + w * 0.5, (j as f32 + 0.5) * h, 0.0),
                    vec3(w - gap, h - gap, size.z + out * 2.0),
                    0.03,
                );
                x += w;
            }
        }
        self.inside -= 1;
    }
}

/// Marks a part as leaves, together with the bit that every part has.
pub const LEAF: u32 = 1 << 28;
/// Marks the corners of cards, which nobody bumps into either.
const CARD: u32 = 1 << 27;
pub fn is_leaf(part: u32) -> bool {
    part >> 28 == 9 || part & (PART_SURFACE | CARD) == PART_SURFACE | CARD
}

fn noise(p: Vec3) -> f32 {
    let (i, f) = (p.floor(), p.fract_gl());
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let h = |x: f32, y: f32, z: f32| {
        let q = i + vec3(x, y, z);
        let n = (q.x as i32).wrapping_mul(374_761_393)
            ^ (q.y as i32).wrapping_mul(668_265_263)
            ^ (q.z as i32).wrapping_mul(1_274_126_177);
        let n = (n ^ (n >> 13)).wrapping_mul(1_103_515_245);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let layer = |z: f32| {
        mix(
            mix(h(0.0, 0.0, z), h(1.0, 0.0, z), f.x),
            mix(h(0.0, 1.0, z), h(1.0, 1.0, z), f.x),
            f.y,
        )
    };
    mix(layer(0.0), layer(1.0), f.z)
}

/// Triangles of a ball, from an octahedron cut finer and finer.
fn ball(detail: usize) -> Vec<[Vec3; 3]> {
    let mut all = vec![];
    for i in 0..8 {
        let s = vec3(
            if i & 1 > 0 { 1.0 } else { -1.0 },
            if i & 2 > 0 { 1.0 } else { -1.0 },
            if i & 4 > 0 { 1.0 } else { -1.0 },
        );
        let (a, b, c) = (Vec3::X * s.x, Vec3::Y * s.y, Vec3::Z * s.z);
        all.push(if s.x * s.y * s.z > 0.0 {
            [a, b, c]
        } else {
            [a, c, b]
        });
    }
    for _ in 0..=detail {
        all = all
            .into_iter()
            .flat_map(|[a, b, c]| {
                let (d, e, f) = (
                    (a + b).normalize(),
                    (b + c).normalize(),
                    (c + a).normalize(),
                );
                [[a, d, f], [d, b, e], [f, e, c], [d, e, f]]
            })
            .collect();
    }
    all
}

fn ring(n: usize) -> impl Iterator<Item = (usize, f32)> {
    (0..n).map(move |i| (i, i as f32 / n as f32 * TAU))
}
fn polar(r: f32, a: f32) -> Vec3 {
    vec3(a.sin() * r, 0.0, a.cos() * r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_can_be_made() {
        for b in all() {
            assert!(
                crate::assets::plain_name(b.name).is_ok() && b.about.len() > 10,
                "{}",
                b.name
            );
            for v in 1..=4 {
                let m =
                    make(&model_name(b.name, v)).unwrap_or_else(|e| panic!("{} {v}: {e}", b.name));
                assert!(m.size.max_element() < 80.0, "{} is {}", b.name, m.size);
                assert!(
                    m.mesh.indices.len() / 3 < if m.rig.is_some() { 150_000 } else { 60_000 },
                    "{} has {} triangles",
                    b.name,
                    m.mesh.indices.len() / 3
                );
                let low = m.centre.y - m.size.y * 0.5;
                assert!(
                    b.theme.is_empty() || (-3.0..0.3).contains(&low),
                    "{} starts at {low}",
                    b.name
                );
            }
        }
        assert!(
            make("kit/nothing/1").is_err()
                && make("kit/barrel/0").is_err()
                && make("kit/../x").is_err()
        );
    }

    #[test]
    fn the_same_name_gives_the_same_shape() {
        let (a, b, c) = (
            make("kit/oak-tree/2").unwrap(),
            make("kit/oak-tree/2").unwrap(),
            make("kit/oak-tree/3").unwrap(),
        );
        assert!(
            a.size == b.size && a.mesh.indices.len() == b.mesh.indices.len() && a.size != c.size
        );
    }

    #[test]
    fn solids_face_outwards() {
        let mut m = Maker::new(5, 1);
        m.paint(Material::Plain, 0x808080);
        m.cube(Vec3::ZERO, Vec3::ONE);
        m.at(vec3(5.0, 0.0, 0.0), 0.0, |m| {
            m.lathe(&[(0.0, -0.5), (0.5, -0.5), (0.5, 0.5), (0.0, 0.5)], 12)
        });
        m.lump(vec3(-5.0, 0.0, 0.0), Vec3::ONE, 1, 0.1, false);
        m.plate(
            &[vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(0.0, 0.5)],
            vec3(0.0, 5.0, 0.0),
            0.3,
        );
        m.tube(
            &[(vec3(0.0, -6.0, 0.0), 0.3), (vec3(0.0, -4.0, 0.0), 0.3)],
            8,
        );
        for t in &m.tris {
            let mid = (t.pos[0] + t.pos[1] + t.pos[2]) / 3.0;
            let body = [
                Vec3::ZERO,
                vec3(5.0, 0.0, 0.0),
                vec3(-5.0, 0.0, 0.0),
                vec3(0.0, 4.9, 0.0),
                vec3(0.0, mid.y, 0.0),
            ];
            let home = if mid.y < -3.0 {
                body[4]
            } else {
                body.into_iter()
                    .take(4)
                    .min_by(|a, b| a.distance(mid).total_cmp(&b.distance(mid)))
                    .unwrap()
            };
            let flat = (t.pos[1] - t.pos[0]).cross(t.pos[2] - t.pos[0]);
            if flat.length() > 1e-6 {
                assert!(flat.dot(mid - home) > 0.0, "a face at {mid} looks inwards");
                assert!(
                    t.normal
                        .iter()
                        .all(|n| *n == Vec3::ZERO || n.dot(flat) > 0.0),
                    "a normal at {mid} looks inwards"
                );
            }
        }
    }
}
