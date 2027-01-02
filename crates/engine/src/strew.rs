//! Small things that nobody has to place by hand: pebbles and chips on floors, and blocks that break up the straight
//! outlines of walls and pillars. They are real shapes with shadows, only drawn: nothing bumps into them.

use crate::mesh::DRAWN;
use crate::render::DrawItem;
use crate::land::Land;
use crate::scene::{Material, Object, Scene, Shape};
use glam::{FloatExt, Quat, Vec2, Vec3};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Of each kind, for a whole scene.
const MOST: usize = 6000;
/// Floors wider than this get their things around the middle of the scene only, or they would be too thin to see.
const WIDEST: f32 = 60.0;

/// What was strewn last. It is worked out again only when something that carries it has changed.
#[derive(Default)]
pub struct Strewn {
    from: u64,
    pub items: Vec<DrawItem>,
}

/// Chance that is the same each time.
struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
    fn of(seed: u32) -> Self {
        let mut d = Self(seed.wrapping_mul(2_654_435_761) ^ 0x9E37_79B9 | 1);
        d.roll();
        d
    }
}

fn carries(o: &Object) -> bool {
    o.visible && !o.asleep && o.solid && !o.dynamic && o.script.is_none() && o.material != Material::Glowing
}
fn rough(m: Material) -> bool {
    matches!(m, Material::Stone | Material::Flagstone | Material::EmberBasalt | Material::Plaster | Material::Cobblestone | Material::Bricks | Material::RoofTiles | Material::Grass)
}
/// Half the size and the turn of a box, upright cylinders included.
fn block(o: &Object) -> Option<(Vec3, Quat)> {
    matches!(o.shape, Shape::Box | Shape::Cylinder).then(|| (o.scale().abs() * 0.5, o.quat()))
}

impl Strewn {
    /// `skin` finds a material made from pictures.
    pub fn update(&mut self, scene: &Scene, skin: impl Fn(&str) -> Option<usize>) {
        let (e, objects, middle) = (&scene.environment, &scene.objects, Vec3::from(scene.spawn));
        let (clutter, breakup) = (e.clutter, e.silhouette);
        if clutter <= 0.0 && breakup <= 0.0 {
            *self = Self::default();
            return;
        }
        let mut h = DefaultHasher::new();
        (clutter.to_bits(), breakup.to_bits(), middle.to_array().map(f32::to_bits)).hash(&mut h);
        let all: Vec<&Object> = objects.iter().filter(|o| carries(o) && block(o).is_some()).collect();
        for o in &all {
            (o.id, o.position.map(f32::to_bits), o.rotation.map(f32::to_bits), o.size.map(f32::to_bits), o.material as u32, &o.surface, o.tint.map(|t| t.0), o.shape as u32).hash(&mut h);
        }
        let land = scene.land.as_ref().filter(|_| clutter > 0.0);
        if let Some(l) = land {
            // A few heights tell whether somebody has shaped it.
            (0..64).for_each(|i| l.height(around(middle, i)).to_bits().hash(&mut h));
        }
        let from = h.finish() | 1;
        if from == self.from {
            return;
        }
        let blocks: Vec<(Vec3, Vec3, Quat)> = all.iter().filter_map(|o| block(o).map(|(half, rot)| (o.pos(), half, rot))).collect();
        self.from = from;
        self.items.clear();
        if clutter > 0.0 {
            self.clutter(&all, &blocks, clutter, middle);
            if let Some(l) = land {
                self.on_land(l, &blocks, clutter, middle);
            }
        }
        if breakup > 0.0 {
            self.breakup(&all, &blocks, breakup, skin);
        }
    }

    fn clutter(&mut self, all: &[&Object], blocks: &[(Vec3, Vec3, Quat)], much: f32, middle: Vec3) {
        // Level floors that somebody can stand on. Not grass, which has its blades, and not the tops of pillars and shelves.
        let floors: Vec<(usize, Vec2, Vec2)> = all.iter().enumerate().filter_map(|(i, o)| {
            let (_, half, rot) = blocks[i];
            let level = (rot * Vec3::Y).y > 0.995 && o.shape == Shape::Box && half.x.min(half.z) > 0.9 && o.material != Material::Grass;
            let centre = rot.inverse() * (middle - o.pos());
            let reach = Vec2::new(half.x, half.z);
            let most = Vec2::splat(WIDEST * 0.5);
            let low = (-reach).max(Vec2::new(centre.x, centre.z) - most);
            let high = reach.min(Vec2::new(centre.x, centre.z) + most);
            (level && low.cmplt(high).all()).then_some((i, low, high))
        }).collect();
        let area: f32 = floors.iter().map(|(_, a, b)| (b - a).element_product()).sum();
        let each = (much * 9.0).min(MOST as f32 * much.sqrt() / area.max(1.0));
        let sparse = (1.0 - each / (much * 9.0)).clamp(0.0, 1.0);
        for (i, low, high) in floors {
            let o = all[i];
            let (at, half, rot) = blocks[i];
            let mut dice = Dice::of(o.id);
            let count = ((high - low).element_product() * each) as usize;
            let mut heap = Vec2::ZERO;
            for n in 0..count {
                // Small things gather: a few lie close together, then the next heap begins.
                if n % 7 == 0 {
                    heap = Vec2::new(dice.between(low.x, high.x), dice.between(low.y, high.y));
                    // On wide floors most of them lie where the game begins, and ever fewer further out.
                    if dice.roll() < sparse * 0.75 {
                        let (far, a) = (dice.roll() * WIDEST * 0.45, dice.roll() * std::f32::consts::TAU);
                        let centre = rot.inverse() * (middle - at);
                        heap = Vec2::new(centre.x, centre.z) + Vec2::from_angle(a) * far;
                    }
                }
                let spread = if n % 7 < 2 { 1.6 } else { 0.35 };
                let mut p = heap + Vec2::new(dice.roll() - dice.roll(), dice.roll() - dice.roll()) * spread;
                let grow = dice.roll();
                // Where there are few to each metre, as on wide squares, they have to be larger to be seen at all.
                let size = (0.014 + 0.075 * grow.powi(5)).lerp(0.035 + 0.16 * grow.powi(3), sparse);
                // Feet and brooms push them towards walls, so one that lies in the open may go to the side.
                if n % 3 == 0 {
                    let to = if p.x.abs() / half.x > p.y.abs() / half.z { Vec2::new(half.x * p.x.signum(), p.y) } else { Vec2::new(p.x, half.z * p.y.signum()) };
                    if (to - p).length() < 4.0 {
                        p = to + (p - to) * 0.16;
                    }
                }
                let inside = p.cmpgt(low + size).all() && p.cmplt(high - size).all();
                let turn = Quat::from_euler(glam::EulerRot::YXZ, dice.roll() * 6.28, dice.between(-0.3, 0.3), dice.between(-0.3, 0.3));
                let kind = dice.roll();
                let (wide, flat) = (dice.between(0.8, 1.5), dice.between(0.45, 0.8));
                if !inside {
                    continue;
                }
                let place = at + rot * Vec3::new(p.x, half.y + size * flat * 0.28, p.y);
                let hidden = blocks.iter().enumerate().any(|(k, b)| k != i && holds(b, place, 0.02));
                if hidden {
                    continue;
                }
                let stone = rough(o.material) || o.surface.is_some();
                let (shape, material, scale) = match kind {
                    k if k < if stone { 0.78 } else { 0.35 } => (Shape::Rock, Material::Stone, Vec3::new(wide, flat, 1.0) * size * 1.3),
                    k if k < 0.92 => (Shape::Box, if stone { Material::Plaster } else { Material::Polymer }, Vec3::new(wide * 1.5, 0.22, 0.9) * size),
                    _ => (Shape::Box, Material::Walnut, Vec3::new(3.4 * wide, 0.28, 0.3) * size),
                };
                self.add(shape, material, None, place, rot * turn, scale, o, None, n as u32);
            }
        }
    }

    /// Stones on open land around the start, where it isn't too steep.
    fn on_land(&mut self, land: &Land, blocks: &[(Vec3, Vec3, Quat)], much: f32, middle: Vec3) {
        let mut dice = Dice::of(77);
        let on = Object::default();
        for n in 0..(much * MOST as f32 * 0.5) as u32 {
            let p = around(middle, n);
            let p = p + glam::Vec2::new(dice.roll() - 0.5, dice.roll() - 0.5) * 2.0;
            let size = 0.02 + 0.16 * dice.roll().powi(5);
            let turn = Quat::from_euler(glam::EulerRot::YXZ, dice.roll() * 6.28, dice.between(-0.3, 0.3), dice.between(-0.3, 0.3));
            let scale = Vec3::new(dice.between(0.9, 1.6), dice.between(0.5, 0.9), 1.1) * size;
            let y = land.height(p);
            let steep = (land.height(p + Vec2::X * 0.5) - y).abs().max((land.height(p + Vec2::Y * 0.5) - y).abs());
            let place = Vec3::new(p.x, y + size * 0.15, p.y);
            if steep < 0.35 && !blocks.iter().any(|b| holds(b, place, 0.02)) {
                self.add(Shape::Rock, Material::Stone, None, place, turn, scale, &on, None, n);
            }
        }
    }

    fn breakup(&mut self, all: &[&Object], blocks: &[(Vec3, Vec3, Quat)], much: f32, skin: impl Fn(&str) -> Option<usize>) {
        let start = self.items.len();
        // Large ones first, in case there are more than fit.
        let mut order: Vec<usize> = (0..all.len()).collect();
        order.sort_by(|a, b| blocks[*b].1.length_squared().total_cmp(&blocks[*a].1.length_squared()));
        for i in order {
            let o = all[i];
            let (at, half, rot) = blocks[i];
            if half.max_element() < 0.35 || half.min_element() < 0.04 || o.material == Material::Grass {
                continue;
            }
            let mut dice = Dice::of(o.id ^ 0x5bd1);
            let soft = rough(o.material) || o.surface.is_some();
            let surface = o.surface.as_deref().and_then(&skin);
            let put = |dice: &mut Dice, p: Vec3, along: Vec3, items: &mut Self| {
                let size = half.min_element().min(0.35) * if soft { dice.between(0.2, 0.75) } else { dice.between(0.12, 0.42) };
                let length = dice.between(1.2, if soft { 2.6 } else { 4.5 });
                // None sticks out beyond the end of its edge.
                let (on, room) = (p.dot(along), (half.dot(along.abs()) - length * size * 0.5).max(0.0));
                let p = if o.shape == Shape::Box { p + along * (on.clamp(-room, room) - on) } else { p };
                let place = at + rot * p;
                if blocks.iter().enumerate().any(|(k, b)| k != i && holds(b, place, -size * 0.5)) {
                    return;
                }
                let scale = if soft { Vec3::new(length, dice.between(0.7, 1.1), dice.between(0.7, 1.1)) * size } else { Vec3::new(length, 0.5, 0.8) * size };
                let turn = Quat::from_rotation_arc(Vec3::X, along);
                // Stone breaks as it likes. What was built is bolted on straight.
                let lean = if soft { Quat::from_euler(glam::EulerRot::XYZ, dice.roll() * 6.28, dice.between(-0.25, 0.25), dice.between(-0.25, 0.25)) } else { Quat::IDENTITY };
                let n = items.items.len() as u32;
                items.add(if soft { Shape::Rock } else { Shape::Box }, o.material, surface, place, rot * turn * lean, scale, o, o.tint, n);
            };
            let steps = |length: f32| ((length * much * 2.6) as usize).clamp(1, 60);
            if o.shape == Shape::Cylinder {
                let round = (half.x.max(half.z) * std::f32::consts::TAU).max(0.1);
                for up in [-1.0, 1.0] {
                    for _ in 0..steps(round) {
                        let a = dice.roll() * std::f32::consts::TAU;
                        let p = Vec3::new(a.cos() * half.x, half.y * up, a.sin() * half.z);
                        put(&mut dice, p, Vec3::new(-a.sin(), 0.0, a.cos()), self);
                    }
                }
            } else {
                for edge in 0..12 {
                    let axis = edge / 4;
                    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
                    let mut p = Vec3::ZERO;
                    p[a] = half[a] * if edge & 1 == 0 { 1.0 } else { -1.0 };
                    p[b] = half[b] * if edge & 2 == 0 { 1.0 } else { -1.0 };
                    // What lies flat on the ground would only make people stumble, and lower edges are out of sight.
                    let world = rot * p;
                    if half.y < 0.3 || world.y < 0.0 && axis != 1 {
                        continue;
                    }
                    for _ in 0..steps(half[axis] * 2.0) {
                        p[axis] = half[axis] * dice.between(-0.97, 0.97);
                        put(&mut dice, p, Vec3::AXES[axis], self);
                    }
                }
            }
            if self.items.len() - start > MOST {
                self.items.truncate(start + MOST);
                break;
            }
        }
    }

    #[expect(clippy::too_many_arguments)]
    fn add(&mut self, shape: Shape, material: Material, skin: Option<usize>, pos: Vec3, rot: Quat, scale: Vec3, on: &Object, tint: Option<crate::scene::Rgb>, n: u32) {
        let Some(mesh) = DRAWN.iter().position(|d| *d == shape) else { return };
        self.items.push(DrawItem { mesh, material, skin, pos, rot, scale, glow: 0.0, element: 0, tint, seed: on.id.wrapping_mul(7919).wrapping_add(n), finish: 0, face: 0, pose: None, shadow: true });
    }
}

/// The places around the start, evenly spread and the same each time.
fn around(middle: Vec3, n: u32) -> Vec2 {
    let (r, a) = ((n as f32 + 0.5).sqrt() * 0.75, n as f32 * 2.399_963);
    Vec2::new(middle.x + a.cos() * r, middle.z + a.sin() * r)
}

/// Whether a place is inside a block that is larger by `more`.
fn holds(&(at, half, rot): &(Vec3, Vec3, Quat), place: Vec3, more: f32) -> bool {
    (rot.inverse() * (place - at)).abs().cmplt(half + more).all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn thing(id: u32, at: [f32; 3], size: [f32; 3]) -> Object {
        serde_json::from_value(json!({ "id": id, "shape": "box", "material": "stone", "position": at, "size": size, "solid": true })).unwrap()
    }

    #[test]
    fn small_things_lie_on_floors_and_outside_of_walls() {
        let mut scene = Scene { objects: vec![thing(1, [0.0, -0.5, 0.0], [12.0, 1.0, 12.0]), thing(2, [2.0, 1.5, 0.0], [1.0, 3.0, 8.0])], ..Default::default() };
        scene.environment.clutter = 1.0;
        let mut s = Strewn::default();
        s.update(&scene, |_| None);
        assert!(s.items.len() > 300);
        for i in &s.items {
            assert!(i.pos.y > 0.0 && i.pos.y < 0.1 && i.pos.x.abs() < 6.0);
            assert!(!(i.pos.x > 1.5 && i.pos.x < 2.5 && i.pos.z.abs() < 4.0), "one is inside the wall");
        }
        let first = s.items[5].pos;
        s.update(&scene, |_| None);
        assert_eq!(first, s.items[5].pos);
        (scene.environment.clutter, scene.environment.silhouette) = (0.0, 0.5);
        s.update(&scene, |_| None);
        // On the edges of the wall, with a part of each outside.
        assert!(s.items.len() > 10 && s.items.iter().any(|i| i.pos.y > 2.9));
        scene.environment.silhouette = 0.0;
        s.update(&scene, |_| None);
        assert!(s.items.is_empty());
    }

    #[test]
    fn a_wide_square_has_some_that_can_be_seen() {
        let mut scene = Scene { objects: vec![thing(1, [0.0, -0.5, 0.0], [90.0, 1.0, 90.0])], ..Default::default() };
        let mut near = |much: f32| {
            scene.environment.clutter = much;
            let mut s = Strewn::default();
            s.update(&scene, |_| None);
            assert!(s.items.len() <= MOST);
            s.items.iter().filter(|i| i.pos.length() < 8.0 && i.scale.max_element() > 0.05).count()
        };
        let (few, many) = (near(0.2), near(1.0));
        assert!(few > 100 && many > few * 3 / 2, "{few} and {many}");
    }

    #[test]
    fn a_huge_world_stays_within_its_limit() {
        let objects = (0..300).map(|i| thing(i + 1, [i as f32 * 20.0, 0.0, 0.0], [18.0, 4.0, 300.0])).collect();
        let mut s = Strewn::default();
        let mut scene = Scene { objects, ..Default::default() };
        (scene.environment.clutter, scene.environment.silhouette) = (1.0, 1.0);
        s.update(&scene, |_| None);
        assert!(s.items.len() <= MOST * 2 + 100, "{}", s.items.len());
    }
}
