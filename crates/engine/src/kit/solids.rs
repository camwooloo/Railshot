//! Building blocks as simple solids: boxes, balls, cylinders and flat triangles. For places outside this engine that
//! are made of such parts. While a block is made, every solid is written down here beside its triangles.

use super::{Lamp, MAX_VARIANT, Maker, PREFIX, find};
use crate::scene::{Material, Rgb};
use glam::{Mat4, Quat, Vec2, Vec3, vec3};
use std::collections::BTreeMap;

/// A ramp for games on Roblox, where it is one part. It takes the material and colour of its object.
pub const BLOCKS: &[super::Block] = &[super::Block {
    name: "wedge",
    theme: "",
    about: "A ramp: whole at the back, and sloping down to the front (-Z)",
    make: wedge,
}];

fn wedge(m: &mut Maker) {
    let [a, b, c, d] = [
        vec3(-0.5, 0.0, -0.5),
        vec3(0.5, 0.0, -0.5),
        vec3(0.5, 0.0, 0.5),
        vec3(-0.5, 0.0, 0.5),
    ];
    let (e, f) = (d + Vec3::Y, c + Vec3::Y);
    m.face(&[a, b, c, d]);
    m.face(&[d, c, f, e]);
    m.face(&[a, e, f, b]);
    m.face(&[a, d, e]);
    m.face(&[b, f, c]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Box,
    Ball,
    /// Upright along Y.
    Cylinder,
    /// Half a box: whole at the back (+Z), and sloping down to the front.
    Wedge,
}

/// One solid, measured from the origin of its block.
#[derive(Clone, Debug)]
pub struct Solid {
    pub form: Form,
    pub at: Vec3,
    pub rot: Quat,
    pub size: Vec3,
    pub material: Material,
    pub color: Rgb,
    /// Leaves, which nobody bumps into.
    pub leaf: bool,
}

/// How many faces a large rock gets, each of them two wedges.
const FACES: usize = 55;
/// How thick something is that has no thickness of its own.
pub const SHEET: f32 = 0.06;

impl Maker {
    /// Write this solid down, unless it is a piece of another one.
    pub(super) fn note(&mut self, form: Form, at: Vec3, rot: Quat, size: Vec3) {
        if self.inside > 0 || self.solids.is_none() {
            return;
        }
        let (scale, turn, place) =
            (self.m * Mat4::from_rotation_translation(rot, at)).to_scale_rotation_translation();
        let size = (size * scale).abs();
        let leaf = self.part & super::LEAF != 0;
        let Rgb(color) = Rgb([
            (self.part >> 16) as u8,
            (self.part >> 8) as u8,
            self.part as u8,
        ]);
        let new = Solid {
            form,
            at: place,
            rot: turn.normalize(),
            size,
            material: self.base.0,
            color: Rgb(color),
            leaf,
        };
        if size.max_element() > 0.03 && place.is_finite() && turn.is_finite() {
            self.solids.get_or_insert_default().push(new);
        }
    }
    /// Whatever is made inside belongs to a solid that is written down already.
    pub(super) fn one<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.inside += 1;
        let r = f(self);
        self.inside -= 1;
        r
    }

    /// A round body from its outline.
    pub(super) fn note_round(&mut self, outline: &[(f32, f32)]) {
        if self.inside > 0 || self.solids.is_none() {
            return;
        }
        for (form, low, high, r) in round(outline) {
            self.note(
                form,
                Vec3::Y * (low + high) * 0.5,
                Quat::IDENTITY,
                vec3(r * 2.0, high - low, r * 2.0),
            );
        }
    }
    /// A pipe or a bough.
    pub(super) fn note_pipe(&mut self, path: &[(Vec3, f32)]) {
        if self.inside > 0 || self.solids.is_none() {
            return;
        }
        let mut from = 0;
        for i in 1..path.len() {
            let whole = path[i].0 - path[from].0;
            let bends = i + 1 < path.len()
                && (path[i + 1].0 - path[i].0)
                    .normalize_or_zero()
                    .dot(whole.normalize_or_zero())
                    < 0.96;
            let thins = path[i].1 < path[from].1 * 0.6;
            if i + 1 == path.len() || bends || thins {
                let r = (path[from].1 + path[i].1) * 0.5;
                if whole.length() > 0.001 {
                    // A little longer, so that bends have no gaps.
                    self.note(
                        Form::Cylinder,
                        path[from].0 + whole * 0.5,
                        Quat::from_rotation_arc(Vec3::Y, whole.normalize()),
                        vec3(r * 2.0, whole.length() + r * 0.5, r * 2.0),
                    );
                }
                from = i;
            }
        }
    }
    /// A flat outline with thickness along Z.
    pub(super) fn note_plate(&mut self, outline: &[Vec2], centre: Vec3, deep: f32) {
        if self.inside > 0 || self.solids.is_none() {
            return;
        }
        let p: Vec<Vec3> = outline.iter().map(|o| centre + o.extend(0.0)).collect();
        self.note_flat(&p, deep, 0.5);
    }
    /// A flat face with this thickness. `behind` is how much of it lies behind the face.
    pub(super) fn note_flat(&mut self, p: &[Vec3], deep: f32, behind: f32) {
        if self.inside > 0 || self.solids.is_none() {
            return;
        }
        if let [a, b, c, d] = *p {
            let (u, v) = (b - a, d - a);
            let square = u.normalize_or_zero().dot(v.normalize_or_zero()).abs() < 0.03
                && (a + c - b - d).length() < (u.length() + v.length()) * 0.03;
            if square && u.length() > 1e-4 && v.length() > 1e-4 {
                let (x, y) = (u.normalize(), v.normalize());
                let y = (y - x * x.dot(y)).normalize();
                let n = x.cross(y);
                let rot = Quat::from_mat3(&glam::Mat3::from_cols(x, y, n));
                return self.note(
                    Form::Box,
                    (a + b + c + d) * 0.25 - n * deep * (behind - 0.5),
                    rot,
                    vec3(u.length(), v.length(), deep),
                );
            }
        }
        for i in 1..p.len().saturating_sub(1) {
            for (at, rot, size) in wedges([p[0], p[i], p[i + 1]], deep) {
                let n = (p[i] - p[0]).cross(p[i + 1] - p[0]).normalize_or_zero();
                self.note(Form::Wedge, at - n * deep * (behind - 0.5), rot, size);
            }
        }
    }
}

/// A triangle as two wedges that stand back to back: their places, turns and sizes.
pub fn wedges(p: [Vec3; 3], deep: f32) -> Vec<(Vec3, Quat, Vec3)> {
    // The longest side lies at the bottom, from b to c, with a above it.
    let [mut a, mut b, mut c] = p;
    for _ in 0..2 {
        if (b - c).length() < (a - b).length() || (b - c).length() < (a - c).length() {
            (a, b, c) = (b, c, a);
        }
    }
    let back = (c - b).normalize_or_zero();
    let foot = b + back * (a - b).dot(back);
    let up = (a - foot).normalize_or_zero();
    let right = up.cross(back);
    let high = (a - foot).length();
    if right == Vec3::ZERO || high < 1e-4 {
        return vec![];
    }
    let half = |from: Vec3, back: Vec3| {
        let long = (foot - from).length();
        let rot = Quat::from_mat3(&glam::Mat3::from_cols(up.cross(back), up, back));
        (long > 1e-3).then(|| {
            (
                (from + foot) * 0.5 + up * high * 0.5,
                rot,
                vec3(deep, high, long),
            )
        })
    };
    [half(b, back), half(c, -back)]
        .into_iter()
        .flatten()
        .collect()
}

/// A round outline as a few cylinders, or as a ball when it is about as full as one.
fn round(outline: &[(f32, f32)]) -> Vec<(Form, f32, f32, f32)> {
    let low = outline.iter().map(|o| o.1).fold(f32::MAX, f32::min);
    let high = outline.iter().map(|o| o.1).fold(f32::MIN, f32::max);
    let most = outline.iter().map(|o| o.0).fold(0.0, f32::max);
    if high - low < 1e-4 || most < 1e-4 {
        return vec![];
    }
    // Only the outside: where the outline goes down again it is the inside of a bowl.
    let rising: Vec<[(f32, f32); 2]> = outline
        .windows(2)
        .filter(|w| w[1].1 > w[0].1 + 1e-5)
        .map(|w| [w[0], w[1]])
        .collect();
    let full: f32 = rising
        .iter()
        .map(|[a, b]| (a.0 * a.0 + a.0 * b.0 + b.0 * b.0) / 3.0 * (b.1 - a.1))
        .sum::<f32>()
        / (most * most * (high - low));
    let ends = outline
        .first()
        .map_or(0.0, |o| o.0)
        .max(outline.last().map_or(0.0, |o| o.0));
    if rising.len() >= 4
        && (0.55..0.76).contains(&full)
        && ends < most * 0.35
        && (high - low) < most * 4.0
    {
        return vec![(Form::Ball, low, high, most)];
    }
    let mut all: Vec<(Form, f32, f32, f32)> = vec![];
    for [a, b] in rising {
        // A cone becomes a few steps.
        let steps = if (a.0 - b.0).abs() > a.0.max(b.0) * 0.45 {
            3
        } else {
            1
        };
        for s in 0..steps {
            let (t, u) = (s as f32 / steps as f32, (s + 1) as f32 / steps as f32);
            let (y0, y1) = (a.1 + (b.1 - a.1) * t, a.1 + (b.1 - a.1) * u);
            let r = a.0 + (b.0 - a.0) * (t + u) * 0.5;
            // Roundings at the edges go into what lies next to them.
            let small = y1 - y0 < (high - low) * 0.035;
            match all.last_mut() {
                Some(l) if (l.2 - y0).abs() < 1e-4 && ((l.3 - r).abs() < most * 0.12 || small) => {
                    let (old, new) = (l.2 - l.1, y1 - y0);
                    *l = (
                        Form::Cylinder,
                        l.1,
                        y1,
                        if small {
                            l.3
                        } else {
                            (l.3 * old + r * new) / (old + new)
                        },
                    );
                }
                _ if r > most * 0.02 => all.push((Form::Cylinder, y0, y1, r)),
                _ => {}
            }
        }
    }
    all
}

/// The solids of a block and its lamps. `None` for blocks that aren't made of solids, such as people with bones.
pub fn solids(name: &str) -> Option<(Vec<Solid>, Vec<Lamp>)> {
    let rest = name.strip_prefix(PREFIX)?;
    let (block, variant) = rest.split_once('/').unwrap_or((rest, "1"));
    let (block, variant) = (
        find(block)?,
        variant
            .parse()
            .ok()
            .filter(|v| (1..=MAX_VARIANT).contains(v))?,
    );
    let mut m = Maker::new(super::seed(block, variant), variant);
    m.solids = Some(vec![]);
    (block.make)(&mut m);
    if m.whole.is_some() {
        return None;
    }
    let mut all = m.solids.take().unwrap_or_default();
    // Leaves and blossom on flat pictures become balls where they are dense.
    for s in &m.sheets {
        if s.surface.info.cutout {
            all.extend(clouds(s));
        }
    }
    // Rock that was worn into shape is one large skin, with no solids to write down. It becomes flat faces.
    if all.is_empty()
        && let Some(skin) = m.sheets.iter().find(|s| !s.surface.info.cutout)
    {
        let color = color_of(&skin.surface);
        let model = super::make(name).ok()?;
        all = from_mesh(&model.mesh, model.size, FACES, |_| (Material::Stone, color));
        all.iter_mut().for_each(|s| s.at += model.centre);
    }
    // Nobody sees the twigs between the leaves.
    if all.iter().any(|s| s.leaf) {
        let (leaves, wood): (Vec<_>, Vec<_>) = all.into_iter().partition(|s| s.leaf);
        all = fewer(wood, 14);
        all.extend(fewer(leaves, 24));
    }
    Some((all, m.lamps))
}

/// The colour of a picture where it isn't cut away.
fn color_of(s: &crate::surface::Surface) -> Rgb {
    let tint = Vec3::from(s.info.color);
    let Some(p) = &s.color else {
        return Rgb::from_linear(tint);
    };
    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
    for c in p
        .pixels()
        .step_by((p.pixels().len() / 4000).max(1))
        .filter(|c| c.0[3] > 128)
    {
        sum += Rgb([c.0[0], c.0[1], c.0[2]]).linear();
        count += 1.0;
    }
    Rgb::from_linear(if count > 0.0 { sum / count } else { tint })
}

fn clouds(s: &super::Sheet) -> Vec<Solid> {
    let color = color_of(&s.surface);
    let middle = |c: &[(Vec3, Vec3, Vec2)]| c.iter().map(|k| k.0).sum::<Vec3>() / 4.0;
    let cards: Vec<(Vec3, f32)> = s
        .corners
        .chunks_exact(4)
        .map(|c| (middle(c), c[0].0.distance(c[2].0) * 0.5))
        .collect();
    let (low, high) = cards.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), (p, r)| {
        (l.min(*p - *r), h.max(*p + *r))
    });
    if cards.is_empty() || (high - low).max_element() < 0.4 {
        return vec![];
    }
    let cell = ((high - low).max_element() / 3.2).max(0.5);
    let mut cells: BTreeMap<[i32; 3], Vec<(Vec3, f32)>> = BTreeMap::new();
    for c in cards {
        cells
            .entry(((c.0 - low) / cell).floor().to_array().map(|v| v as i32))
            .or_default()
            .push(c);
    }
    let most = cells.values().map(Vec::len).max().unwrap_or(0);
    let dense = |c: &&Vec<(Vec3, f32)>| c.len() * 8 > most;
    cells
        .values()
        .filter(dense)
        .map(|c| {
            let (l, h) = c.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), (p, r)| {
                (l.min(*p - *r * 0.5), h.max(*p + *r * 0.5))
            });
            let size = (h - l).max(Vec3::splat(cell * 0.5)) * 1.1;
            Solid {
                form: Form::Ball,
                at: (l + h) * 0.5,
                rot: Quat::IDENTITY,
                size,
                material: Material::Grass,
                color,
                leaf: true,
            }
        })
        .collect()
}

/// The colour that bark gets.
pub(super) fn bark(s: &crate::surface::Surface) -> Rgb {
    color_of(s)
}

/// Keep what is seen most: the largest ones, in their old order.
pub fn fewer(mut all: Vec<Solid>, most: usize) -> Vec<Solid> {
    if all.len() <= most {
        return all;
    }
    let weight = |s: &Solid| {
        let mut d = s.size.to_array();
        d.sort_by(f32::total_cmp);
        d[2] * d[1]
    };
    let mut sizes: Vec<f32> = all.iter().map(weight).collect();
    sizes.sort_by(|a, b| b.total_cmp(a));
    let limit = sizes[most - 1];
    all.retain(|s| weight(s) >= limit);
    all.truncate(most);
    all
}

/// Any other shape as flat triangles, as few as it takes to know it again. Points are those of the mesh times `size`.
pub fn from_mesh(
    mesh: &crate::mesh::Mesh,
    size: Vec3,
    most: usize,
    color_at: impl Fn(u32) -> (Material, Rgb),
) -> Vec<Solid> {
    let points: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.pos).collect();
    if points.is_empty() {
        return vec![];
    }
    let bytes: &[u8] = bytemuck::cast_slice(&points);
    let Ok(view) = meshopt::VertexDataAdapter::new(bytes, 12, 0) else {
        return vec![];
    };
    let few = meshopt::simplify_sloppy(&mesh.indices, &view, most * 3, 0.2, None);
    let few = if few.len() < 12 {
        mesh.indices.clone()
    } else {
        few
    };
    few.chunks_exact(3)
        .take(most)
        .flat_map(|t| {
            let p = [0, 1, 2].map(|i| Vec3::from(points[t[i] as usize]) * size);
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let (material, color) = color_at(mesh.vertices[t[0] as usize].part);
            wedges(p, SHEET)
                .into_iter()
                .map(move |(at, rot, size)| Solid {
                    form: Form::Wedge,
                    at: at - n * SHEET * 0.5,
                    rot,
                    size,
                    material,
                    color,
                    leaf: false,
                })
        })
        .collect()
}

/// What a code of a part says about its colour.
pub fn painted(part: u32) -> Option<(Material, Rgb)> {
    (part >> 31 == 1).then(|| {
        let material = Material::ALL
            .get((part >> 24 & 0xf) as usize)
            .copied()
            .unwrap_or(Material::Plain);
        (
            material,
            Rgb([(part >> 16) as u8, (part >> 8) as u8, part as u8]),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_things_are_few_solids() {
        for (name, most) in [
            ("coin", 3),
            ("gem", 2),
            ("star", 16),
            ("heart", 40),
            ("oak-tree", 40),
            ("birch-tree", 40),
            ("key", 30),
        ] {
            let n = solids(&super::super::model_name(name, 1)).unwrap().0.len();
            println!("{name} {n}");
            assert!(n <= most, "{name} has {n} solids");
        }
    }

    #[test]
    fn a_triangle_is_covered_by_its_wedges() {
        let p = [
            vec3(0.0, 0.0, 0.0),
            vec3(4.0, 0.0, 1.0),
            vec3(1.0, 3.0, 0.5),
        ];
        let two = wedges(p, 0.1);
        assert_eq!(two.len(), 2);
        let area = (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5;
        let sum: f32 = two.iter().map(|w| w.2.y * w.2.z * 0.5).sum();
        assert!((area - sum).abs() < 0.01, "{area} {sum}");
        for (at, rot, size) in two {
            // The two low corners and the high one at the back.
            for c in [
                vec3(0.0, -0.5, -0.5),
                vec3(0.0, -0.5, 0.5),
                vec3(0.0, 0.5, 0.5),
            ] {
                let q = at + rot * (c * size);
                let n = (p[1] - p[0]).cross(p[2] - p[0]);
                let inside = (0..3).all(|i| (p[(i + 1) % 3] - p[i]).cross(q - p[i]).dot(n) > -0.02);
                assert!(inside, "{q} sticks out");
            }
        }
    }

    #[test]
    fn blocks_become_solids_of_about_the_same_size() {
        let (mut none, mut off) = (vec![], vec![]);
        for b in super::super::all() {
            let name = super::super::model_name(b.name, 1);
            let Some((all, _)) = solids(&name) else {
                none.push(b.name);
                continue;
            };
            let model = super::super::make(&name).unwrap();
            let (low, high) = all.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), s| {
                let m = glam::Mat3::from_quat(s.rot);
                let r = (m.x_axis.abs() * s.size.x
                    + m.y_axis.abs() * s.size.y
                    + m.z_axis.abs() * s.size.z)
                    * 0.5;
                (l.min(s.at - r), h.max(s.at + r))
            });
            let size = high - low;
            if std::env::var("LOUD").is_ok() {
                eprintln!(
                    "{:<24}{:>6} solids  {size:.1}  {:.1}",
                    b.name,
                    all.len(),
                    model.size
                );
            }
            if all.is_empty()
                || (size - model.size).abs().max_element() > model.size.max_element() * 0.3 + 0.3
            {
                off.push(format!(
                    "{} {size:.1} {:.1} ({})",
                    b.name,
                    model.size,
                    all.len()
                ));
            }
        }
        assert!(none.len() < 14, "{none:?}");
        assert!(off.len() <= 4, "{off:#?}");
    }
}
