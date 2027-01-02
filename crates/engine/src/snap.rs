//! Things that find their neighbours: what one looks at, by its real shape, and where something fits against the things around it.
//! The building mode of the editor works with it, and so does the change `snap` for AI tools.

use crate::assets::Library;
use crate::scene::{Object, Scene, Shape};
use glam::{Mat3, Vec3};
use serde_json::{Value, json};

/// How near two sides have to be to jump together, in metres.
pub const REACH: f32 = 0.4;
/// What places are rounded to where nothing is near.
pub const GRID: f32 = 0.25;

/// Half of the room that something takes along the axes of the world.
pub fn half(o: &Object) -> Vec3 {
    let m = Mat3::from_quat(o.quat());
    let h = o.scale() * 0.5;
    m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z
}

/// Where a ray enters the box of an object, and the side it comes in through.
fn enter(o: &Object, from: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
    let (turn, h) = (o.quat(), o.scale() * 0.5);
    let back = turn.inverse();
    let (from, dir) = (back * (from - o.pos()), back * dir);
    let (a, b) = ((-h - from) / dir, (h - from) / dir);
    let near = a.min(b);
    let (enter, leave) = (near.max_element(), a.max(b).min_element());
    if enter > leave || leave <= 0.0 {
        return None;
    }
    let i = near.max_position();
    Some((enter, turn * (Vec3::AXES[i] * -dir[i].signum())))
}

/// The same with the real shape of a model, so that one can look through a doorway.
fn meet(o: &Object, library: &Library, from: Vec3, dir: Vec3, far: f32) -> Option<(f32, Vec3)> {
    let (t, n) = enter(o, from, dir)?;
    if t > far {
        return None;
    }
    let model = o.model.as_ref().filter(|_| o.shape == Shape::Model).and_then(|m| library.find(m)).map(|i| &library.models[i].1);
    let Some(model) = model.filter(|m| m.drawing.is_none()) else { return (t > 0.0).then_some((t, n)) };
    let (turn, size) = (o.quat(), o.scale().max(Vec3::splat(1e-4)));
    let back = turn.inverse();
    let (a, d) = (back * (from - o.pos()) / size, back * dir / size);
    let at = |i: u32| Vec3::from(model.mesh.vertices[i as usize].pos);
    let mut best: Option<(f32, Vec3)> = None;
    for f in model.mesh.indices.chunks_exact(3) {
        let (p, q, r) = (at(f[0]), at(f[1]), at(f[2]));
        let (u, v) = (q - p, r - p);
        let c = d.cross(v);
        let det = u.dot(c);
        if det.abs() < 1e-12 {
            continue;
        }
        let w = a - p;
        let x = w.dot(c) / det;
        if !(0.0..=1.0).contains(&x) {
            continue;
        }
        let e = w.cross(u);
        let y = d.dot(e) / det;
        let t = v.dot(e) / det;
        if y >= 0.0 && x + y <= 1.0 && t > 0.0 && best.is_none_or(|b| t < b.0) {
            best = Some((t, u.cross(v)));
        }
    }
    best.map(|(t, n)| {
        let n = (turn * (n / size)).normalize_or(Vec3::Y);
        (t, if n.dot(dir) > 0.0 { -n } else { n })
    })
}

/// What a ray meets first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// None for the ground of a landscape.
    pub id: Option<u32>,
    pub far: f32,
    pub normal: Vec3,
}

pub fn ray(scene: &Scene, library: &Library, from: Vec3, dir: Vec3, far: f32, skip: impl Fn(&Object) -> bool) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for o in scene.objects.iter().filter(|o| o.visible && o.shape != Shape::None && !skip(o)) {
        if let Some((t, normal)) = meet(o, library, from, dir, best.map_or(far, |b| b.far))
            && best.is_none_or(|b| t < b.far)
            && t <= far
        {
            best = Some(Hit { id: Some(o.id), far: t, normal });
        }
    }
    let land = scene.land.as_ref().and_then(|l| l.ray(from, dir, best.map_or(far, |b| b.far)));
    land.map(|t| Hit { id: None, far: t, normal: Vec3::Y }).or(best)
}

/// Where an object fits, and on which side of each axis it stands against something: -1 for its lower side, 1 for the higher one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub at: Vec3,
    pub touches: [i8; 3],
}

/// Move something so that its sides meet those of what is near: first side against side, then flush with it, then the grid.
/// What stands in `keep` stays as it is on that axis.
pub fn fit(scene: &Scene, o: &Object, reach: f32, grid: f32, keep: [bool; 3]) -> Fit {
    let h = half(o);
    let (mut at, mut touches) = (o.pos(), [0; 3]);
    let near: Vec<(Vec3, Vec3)> = scene
        .objects
        .iter()
        .filter(|n| n.id != o.id && n.visible && n.shape != Shape::None)
        .filter_map(|n| {
            let (c, s) = (n.pos(), half(n));
            ((c - at).abs().cmple(s + h + reach).all()).then_some((c, s))
        })
        .collect();
    // Up and down first, so that something stands before it slides sideways.
    for i in [1, 0, 2] {
        if keep[i] {
            continue;
        }
        let mut best: Option<(f32, f32, i8)> = None;
        let mut offer = |to: f32, worse: f32, side: i8, most: f32| {
            let way = (to - at[i]).abs();
            if way <= most && best.is_none_or(|b| way + worse < b.0) {
                best = Some((way + worse, to, side));
            }
        };
        for (c, s) in &near {
            // Beside it on the other two axes, or there is nothing to lean on.
            let beside = (0..3).filter(|k| *k != i).all(|k| (c[k] - at[k]).abs() < s[k] + h[k] - 0.01);
            if beside {
                // Two things of a size to carry never stand in each other: one goes out on the shorter way.
                // Not with walls and gates, where there is room between the posts.
                let deep = *s + h - (*c - at).abs();
                let out = reach > 0.0 && s.max_element() < 1.6 && deep.min_element() > 0.0 && (i == 1 || deep[i] <= deep[2 - i]);
                let most = if out { reach.max(s[i].min(h[i]) + 0.01) } else { reach };
                offer(c[i] - s[i] - h[i], 0.0, 1, most);
                offer(c[i] + s[i] + h[i], 0.0, -1, most);
            }
            // In line with the edges of it, which matters less. Not with the far edges of a whole floor.
            if s[i] < 8.0 {
                offer(c[i] - s[i] + h[i], reach * 0.25, 0, reach);
                offer(c[i] + s[i] - h[i], reach * 0.25, 0, reach);
                offer(c[i], reach * 0.35, 0, reach);
            }
        }
        match best {
            Some((_, to, side)) => (at[i], touches[i]) = (to, side),
            None if grid > 0.0 => {
                // Something stands on the grid with its foot, and lies on it with its middle.
                let edge = if i == 1 { h.y } else { 0.0 };
                at[i] = ((at[i] - edge) / grid).round() * grid + edge;
            }
            None => {}
        }
    }
    Fit { at: (at * 1000.0).round() / 1000.0, touches }
}

/// The change `snap`: put things against what is near them.
pub fn change(scene: &mut Scene, op: &Value) -> Result<Value, String> {
    let all: Vec<u32> = op["ids"].as_array().into_iter().flatten().chain([&op["id"]]).filter_map(|v| v.as_u64()).map(|v| v as u32).collect();
    if all.is_empty() {
        return Err("'id' or 'ids' must say what to snap".into());
    }
    let number = |k: &str, usual: f32| op[k].as_f64().map_or(usual, |v| v as f32);
    let (reach, grid) = (number("reach", REACH), number("grid", GRID));
    if !(0.0..=10.0).contains(&reach) || !(0.0..=10.0).contains(&grid) {
        return Err("'reach' and 'grid' must be from 0 to 10 metres".into());
    }
    let mut done = vec![];
    for id in all {
        let o = scene.get(id).ok_or(format!("there is no object with the id {id}"))?;
        let f = fit(scene, o, reach, grid, [false; 3]);
        scene.get_mut(id).expect("found just now").position = f.at.to_array();
        let sides: Vec<&str> = ["x", "y", "z"].into_iter().zip(f.touches).filter(|t| t.1 != 0).map(|t| t.0).collect();
        done.push(json!({ "id": id, "position": f.at.to_array(), "touches_on": sides }));
    }
    Ok(json!({ "snapped": done }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_box(id: u32, at: [f32; 3], size: [f32; 3]) -> Object {
        Object { id, position: at, size, ..Default::default() }
    }

    #[test]
    fn a_crate_finds_the_floor_and_the_wall() {
        let mut s = Scene { objects: vec![a_box(1, [0.0, -0.5, 0.0], [40.0, 1.0, 40.0]), a_box(2, [3.0, 1.5, 0.0], [0.5, 3.0, 4.0]), a_box(3, [2.05, 0.72, 0.1], [1.0; 3])], ..Default::default() };
        let r = change(&mut s, &json!({ "op": "snap", "id": 3 })).unwrap();
        let at = s.get(3).unwrap().pos();
        assert!((at - Vec3::new(2.25, 0.5, 0.0)).length() < 1e-3, "{at:?}");
        assert_eq!(r["snapped"][0]["touches_on"], json!(["x", "y"]));
        // Turned by a quarter, a long thing meets the wall with its end.
        *s.get_mut(3).unwrap() = Object { rotation: [0.0, 90.0, 0.0], ..a_box(3, [1.7, 0.5, 0.0], [1.0, 1.0, 2.0]) };
        change(&mut s, &json!({ "op": "snap", "ids": [3] })).unwrap();
        assert!((s.get(3).unwrap().position[0] - 1.75).abs() < 1e-3);
        assert!(change(&mut s, &json!({ "op": "snap", "id": 9 })).is_err());
    }

    #[test]
    fn alone_it_takes_the_grid() {
        let s = Scene { objects: vec![a_box(1, [0.31, 2.13, -0.9], [1.0, 0.7, 1.0])], ..Default::default() };
        let f = fit(&s, &s.objects[0], REACH, GRID, [false; 3]);
        assert!((f.at - Vec3::new(0.25, 2.1, -1.0)).length() < 1e-3, "{:?}", f.at);
        assert_eq!(fit(&s, &s.objects[0], REACH, 0.0, [false; 3]).at, s.objects[0].pos());
    }

    #[test]
    fn two_crates_never_stand_in_each_other() {
        let of = |x: f32, z: f32| {
            let s = Scene { objects: vec![a_box(1, [0.0, 1.0, 0.0], [2.0; 3]), a_box(2, [x, 1.0, z], [2.0; 3])], ..Default::default() };
            fit(&s, &s.objects[1], REACH, GRID, [false, true, false]).at
        };
        assert!((of(1.2, 0.1) - Vec3::new(2.0, 1.0, 0.0)).length() < 1e-3, "{:?}", of(1.2, 0.1));
        assert!((of(0.1, -1.3) - Vec3::new(0.0, 1.0, -2.0)).length() < 1e-3, "{:?}", of(0.1, -1.3));
    }

    #[test]
    fn one_looks_through_a_doorway() {
        let mut library = Library::default();
        let name = crate::kit::model_name("dungeon-arch", 1);
        library.need(std::path::Path::new(""), &name).unwrap();
        let size = library.models[library.find(&name).unwrap()].1.size;
        let arch = Object { id: 1, shape: Shape::Model, model: Some(name), size: size.to_array(), position: [0.0, size.y * 0.5, 0.0], ..Default::default() };
        let s = Scene { objects: vec![arch, a_box(2, [0.0, 1.0, -5.0], [2.0; 3])], ..Default::default() };
        let look = |x: f32, y: f32| ray(&s, &library, Vec3::new(x, y, 6.0), Vec3::NEG_Z, 50.0, |_| false).and_then(|h| h.id);
        assert_eq!(look(0.0, 1.2), Some(2), "through the door");
        assert_eq!(look(size.x * 0.5 - 0.1, 1.2), Some(1), "at the wall beside it");
        let h = ray(&s, &library, Vec3::new(0.0, 1.2, 6.0), Vec3::NEG_Z, 50.0, |_| false).unwrap();
        assert!((h.far - 10.0).abs() < 1e-3 && h.normal.distance(Vec3::Z) < 1e-3);
    }
}
