//! Maps on displays that follow a running game: marks that go along with objects, what the camera shows, and a picture of the land.
//! A script says once what stands on the map, and the engine keeps it in place, so nothing is worked out in scripts for every picture.

use crate::land::{LAYERS, Land};
use crate::scene::{Rgb, Scene};
use glam::{Vec2, Vec3};
use serde_json::{Value, json};

/// The part of the world that a map shows: its corner with the lowest x and z, how far it goes, and whether it is turned around.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area {
    pub low: Vec2,
    pub size: f32,
    pub turned: bool,
}

/// The name of the picture of the land, for the field `picture` of a map.
pub const LAND: &str = "map:land";
const SIDE: usize = 448;
/// What layers without a colour of their own look like.
const USUAL: [u32; LAYERS] = [0x6a8a48, 0x8a6e4c, 0x85827a, 0xc9b184, 0xb0a890];

impl Area {
    pub fn read(v: &Value) -> Option<Self> {
        let n = |i: usize| v.get(i).and_then(Value::as_f64).map(|n| n as f32);
        Some(Self { low: Vec2::new(n(0)?, n(1)?), size: n(2).filter(|s| *s > 0.0)?, turned: n(3).is_some_and(|n| n < 0.0) })
    }
    /// A place in the world on the map, from 0 to 1.
    pub fn on(&self, at: Vec2) -> Vec2 {
        let p = (at - self.low) / self.size;
        if self.turned { Vec2::ONE - p } else { p }
    }
    fn world(&self, p: Vec2) -> Vec2 {
        self.low + if self.turned { Vec2::ONE - p } else { p } * self.size
    }
}

/// What moves on maps, at this moment.
pub struct Now<'a> {
    pub find: &'a dyn Fn(u32) -> Option<Vec3>,
    /// The player's feet and where they look, in degrees.
    pub player: Option<(Vec3, f32)>,
    /// Where the corners of the view meet the ground.
    pub view: [Vec2; 4],
}

/// Less than half a point on a screen can't be seen, so a mark stays where it is until it has gone further.
const SEEN: f32 = 0.0012;

/// Put the marks of one list where they belong, or only what the camera shows. True if something has changed.
pub fn follow(marks: &mut [Value], area: Area, now: &Now, all: bool) -> bool {
    let mut moved = false;
    for m in marks.iter_mut().filter_map(Value::as_object_mut) {
        let old = |m: &serde_json::Map<String, Value>| Vec2::new(m.get("x").and_then(Value::as_f64).unwrap_or(-9.0) as f32, m.get("y").and_then(Value::as_f64).unwrap_or(-9.0) as f32);
        if m.get("view").and_then(Value::as_bool) == Some(true) {
            let p = now.view.map(|v| area.on(v).clamp(Vec2::ZERO, Vec2::ONE));
            let was = |i: usize| m.get("points").and_then(|v| Some(Vec2::new(v[i][0].as_f64()? as f32, v[i][1].as_f64()? as f32)));
            if (0..4).all(|i| was(i).is_some_and(|w| w.distance(p[i]) < SEEN)) {
                continue;
            }
            moved = true;
            m.insert("points".into(), p.iter().chain([&p[0]]).map(|p| json!([p.x, p.y])).collect());
            (m.insert("x".into(), json!(p[0].x)), m.insert("y".into(), json!(p[0].y)));
            continue;
        }
        if !all {
            continue;
        }
        let at = if m.get("player").and_then(Value::as_bool) == Some(true) {
            now.player.map(|(at, yaw)| {
                let turn = if area.turned { 180.0 } else { 0.0 } - yaw;
                if m.get("turn").and_then(Value::as_f64).is_none_or(|t| (t as f32 - turn).abs() > 2.0) {
                    m.insert("turn".into(), json!(turn));
                    moved = true;
                }
                at
            })
        } else if let Some(id) = m.get("object").and_then(Value::as_u64) {
            (now.find)(id as u32)
        } else {
            continue;
        };
        // Who is gone is left out.
        let p = at.map_or(Vec2::splat(-1.0), |a| area.on(Vec2::new(a.x, a.z)));
        if p.distance(old(m)) >= SEEN {
            moved = true;
            (m.insert("x".into(), json!(p.x)), m.insert("y".into(), json!(p.y)));
        }
    }
    moved
}

/// The land from straight above, with its colours, its hills, its water, and the larger things that stand on it.
pub fn paint(scene: &Scene, land: &Land, area: Area) -> egui::ColorImage {
    let colors: Vec<Vec3> = (0..LAYERS).map(|i| land.layers.get(i).and_then(|l| l.tint).unwrap_or(Rgb::hex(USUAL[i])).linear()).collect();
    let water: Vec<(Vec3, Vec2, Vec3)> = scene.objects.iter().filter(|o| o.visible && o.surface.as_deref() == Some("water") && o.size[0].min(o.size[2]) > 8.0)
        .map(|o| (Vec3::from(o.position) + Vec3::Y * o.size[1] * 0.5, Vec2::new(o.size[0], o.size[2]) * 0.5, o.tint.unwrap_or(Rgb::hex(0x3f8fa8)).linear())).collect();
    // Trees and rocks are dark spots.
    let mut dark = vec![1.0f32; SIDE * SIDE];
    for o in scene.objects.iter().filter(|o| o.visible && o.script.is_none() && o.model.is_some() && o.size[1] > 1.2 && o.size[0].max(o.size[2]) < 12.0) {
        let c = area.on(Vec2::new(o.position[0], o.position[2])) * SIDE as f32;
        let r = (o.size[0].max(o.size[2]) * 0.45 / area.size * SIDE as f32).max(1.0);
        let (low, high) = ((c - r).max(Vec2::ZERO).as_usizevec2(), (c + r + 1.0).clamp(Vec2::ZERO, Vec2::splat(SIDE as f32)).as_usizevec2());
        for y in low.y..high.y {
            for x in low.x..high.x {
                let off = Vec2::new(x as f32 + 0.5, y as f32 + 0.5).distance(c) / r;
                if off < 1.0 {
                    let d = &mut dark[y * SIDE + x];
                    *d = d.min(0.5 + 0.3 * off * off);
                }
            }
        }
    }
    let mut out = Vec::with_capacity(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let at = area.world(Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / SIDE as f32);
            if !land.covers(at) {
                out.push(egui::Color32::TRANSPARENT);
                continue;
            }
            let (mix, h) = (land.mix(at), land.height(at));
            let mut c: Vec3 = mix.iter().zip(&colors).map(|(m, c)| *c * *m).sum();
            // Light from the upper left, whichever way the map lies.
            let side = if area.turned { 1.0 } else { -1.0 };
            let n = land.normal(at);
            c *= (0.62 + (n.x + n.z) * 0.75 * side).clamp(0.25, 1.25);
            for (top, half, tint) in &water {
                if (at - Vec2::new(top.x, top.z)).abs().cmple(*half).all() && h < top.y {
                    c = c.lerp(*tint * 0.7, ((top.y - h) * 4.0).clamp(0.55, 0.92));
                }
            }
            let [r, g, b] = Rgb::from_linear(c * dark[y * SIDE + x]).0;
            out.push(egui::Color32::from_rgb(r, g, b));
        }
    }
    egui::ColorImage::new([SIDE, SIDE], out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_go_along_with_what_they_stand_for() {
        let area = Area::read(&json!([-50, -50, 100])).unwrap();
        let view = [Vec2::new(-10.0, -10.0), Vec2::new(10.0, -10.0), Vec2::new(200.0, 10.0), Vec2::new(-10.0, 10.0)];
        let mut marks = vec![json!({ "object": 7, "size": 5 }), json!({ "object": 8 }), json!({ "player": true }), json!({ "view": true }), json!({ "x": 0.1, "y": 0.2 })];
        let find = |id: u32| (id == 7).then_some(Vec3::new(25.0, 3.0, 0.0));
        let now = Now { find: &find, player: Some((Vec3::ZERO, 90.0)), view };
        assert!(follow(&mut marks, area, &now, true));
        assert_eq!((&marks[0]["x"], &marks[0]["y"], &marks[1]["x"], &marks[2]["turn"]), (&json!(0.75), &json!(0.5), &json!(-1.0), &json!(-90.0)));
        assert_eq!((marks[3]["points"][2][0].as_f64(), &marks[4]), (Some(1.0), &json!({ "x": 0.1, "y": 0.2 })), "the view ends at the edge");
        assert!(!follow(&mut marks, area, &now, true), "nothing has moved");
        let turned = Area::read(&json!([-50, -50, 100, -1])).unwrap();
        assert_eq!(turned.on(Vec2::new(25.0, 0.0)), Vec2::new(0.25, 0.5));
        assert!(Area::read(&json!([1, 2])).is_none());
    }
}
