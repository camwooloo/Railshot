//! The shooting range: a yard of our own with five figures that stand still, to try weapons and skins. It is made like any scene,
//! so it has our blocks, our light and a small map.
use crate::assets::Library;
use crate::doc::Doc;
use crate::scene::Scene;
use serde_json::{Value, json};

/// The file it is kept in. The shooter knows the range by this name.
pub const NAME: &str = valengine::maps::level::OWN_RANGE;

/// Who plays looks along +X, at the figures 15 m away.
fn changes() -> Vec<Value> {
    let mut all = vec![
        json!({ "op": "scene", "clear": true, "name": NAME, "spawn": [0.0, 0.1, 0.0], "spawn_yaw": -90.0, "player": { "kind": "first_person" } }),
        json!({ "op": "environment", "style": "realistic-day", "environment": {} }),
        json!({ "op": "environment", "environment": { "sun_turn": 238.0, "sun_height": 38.0, "texture_detail": 0.8, "weathering": 0.4 } }),
        json!({ "op": "add", "object": { "name": "Country", "shape": "box", "material": "grass", "size": [300.0, 1.0, 300.0], "position": [0.0, -0.56, 0.0] } }),
    ];
    let mut put = |block: &str, variant: u32, x: f32, y: f32, z: f32, yaw: f32| all.push(json!({ "op": "place", "block": block, "variant": variant, "at": [x, y, z], "yaw": yaw }));
    for x in -2..6 {
        for z in -2..=2 {
            put("tac-floor", 1, x as f32 * 4.0 + 2.0, 0.0, z as f32 * 4.0, 0.0);
        }
    }
    // Calm behind the figures, so that they are easy to see, and lively at the sides.
    for z in -2..=2 {
        put("tac-wall", 2, 24.0, 0.0, z as f32 * 4.0, 90.0);
        put("tac-wall-upper", 2, 24.0, 4.0, z as f32 * 4.0, 90.0);
        put(if z == 0 { "tac-wall-door" } else { "tac-wall" }, 1, -8.0, 0.0, z as f32 * 4.0, 90.0);
    }
    for k in 0..8 {
        let x = k as f32 * 4.0 - 6.0;
        for (z, of) in [(-10.0, ["tac-wall", "tac-wall-window", "tac-wall-niche", "tac-wall"]), (10.0, ["tac-wall-window", "tac-wall", "tac-wall", "tac-wall-niche"])] {
            put(of[k % 4], 1, x, 0.0, z, if z > 0.0 { 180.0 } else { 0.0 });
        }
    }
    for (x, z) in [(-8.0, -10.0), (-8.0, 10.0), (24.0, -10.0), (24.0, 10.0)] {
        put("tac-corner", 1, x, 0.0, z, 0.0);
    }
    // Where one stands: a roof and a counter on each side, open in the middle.
    for z in [-6.0, 6.0] {
        put("tac-low-wall", 1, 2.4, 0.0, z, 90.0);
        put("tac-case", 2, 0.4, 0.0, z * 1.2, 90.0);
        put("tac-canopy", 1, -7.7, 0.0, z, 90.0);
    }
    // Something to shoot through and to hide behind, and targets further away.
    for (block, variant, x, z, yaw) in [
        ("tac-crate-stack", 2, 8.6, -8.0, 0.0), ("tac-crate", 2, 10.4, -8.6, 20.0), ("tac-barrel", 1, 7.2, -8.9, 0.0), ("tac-crate-large", 3, 8.4, 8.3, 8.0), ("tac-barrel", 2, 9.9, 8.8, 0.0),
        ("tac-barrier", 1, 11.4, 7.2, 80.0), ("tac-reel", 1, 20.6, 8.0, 0.0), ("tac-generator", 1, 20.8, -8.2, 0.0), ("tac-target-round", 1, 21.6, -5.4, -90.0), ("tac-target-round", 1, 21.6, 5.4, -90.0),
        ("tac-planter", 1, -5.6, -8.9, 0.0), ("tac-planter", 1, -5.6, 8.9, 0.0),
    ] {
        put(block, variant, x, 0.0, z, yaw);
    }
    for (x, z, yaw) in [(2.0, -9.78, 0.0), (18.0, -9.78, 0.0), (10.0, 9.78, 180.0)] {
        put("tac-vine", 2, x, 4.1, z, yaw);
    }
    // The town goes on behind the walls.
    for (k, (x, z, yaw)) in [(-4.0, -17.0, 0.0), (6.0, -18.0, 0.0), (17.0, -17.0, 0.0), (-3.0, 17.0, 180.0), (8.0, 18.0, 180.0), (18.0, 17.0, 180.0), (32.0, -9.0, -90.0), (33.0, 1.0, -90.0), (32.0, 11.0, -90.0)].into_iter().enumerate() {
        put("tac-house", 1 + k as u32 % 4, x, 0.0, z, yaw);
    }
    all
}

pub fn scene(doc: &Doc) -> Result<(Scene, Library), String> {
    let (mut scene, mut library) = (Scene::default(), Library::default());
    for op in changes() {
        let op = doc.resolve(&op)?;
        for m in crate::doc::models_of(&op) {
            library.need(&doc.root.join("models"), &m)?;
        }
        crate::doc::apply(&mut scene, &op, &library)?;
    }
    Ok((scene, library))
}
