//! Small complete games to start from: a place made of building blocks, a player, sounds, rules and a goal.
//!
//! They are written as the same changes that AI tools make, so they also show how to build with them.

pub mod roblox;

use crate::assets::Library;
use crate::scene::Scene;
use serde_json::{Value, json};

pub struct Starter {
    pub name: &'static str,
    pub about: &'static str,
    /// The graphics style it has unless another one is asked for.
    pub style: &'static str,
    /// Where a good first picture is taken from, and what it looks at.
    pub camera: ([f32; 3], [f32; 3]),
    /// High in the air: the sky goes on below the horizon.
    floats: bool,
    build: fn(&mut Build),
}

pub const ALL: &[Starter] = &[
    Starter {
        name: "village-quest",
        about: "Third person. A walled village with houses, a market and countryside. Talk to people, find 14 coins, then take the star at the fountain",
        style: "realistic-day",
        camera: ([0.6, 2.0, 15.2], [-0.4, 3.1, 0.0]),
        floats: false,
        build: village,
    },
    Starter {
        name: "neon-city",
        about: "First person. A street corner at night with shops, cars and towers. Find 9 gems and bring them to the food stand",
        style: "rainy-neon",
        camera: ([0.9, 1.75, 13.5], [-0.5, 2.8, -8.0]),
        floats: false,
        build: city,
    },
    Starter {
        name: "side-platformer",
        about: "Seen from the side. Run and jump over floating ground with coins, springs, moving and crumbling platforms and creatures to jump on, up to the flag",
        style: "cartoon",
        camera: ([4.0, 3.4, 13.0], [6.5, 2.0, 0.0]),
        floats: false,
        build: side,
    },
    Starter {
        name: "sky-islands",
        about: "Third person with a double jump. Climb from island to island high above the clouds: coins, lifts, springs, checkpoints and a star at the top",
        style: "golden-hour",
        camera: ([5.5, 4.2, 9.5], [-0.5, 3.0, -9.0]),
        floats: true,
        build: sky,
    },
    Starter {
        name: "dungeon-escape",
        about: "First person. Torchlit halls under the earth: find the key, get past the creatures, open the gate and reach the treasure",
        style: "dark-hall",
        camera: ([3.2, 1.8, -13.6], [-4.0, 1.7, -22.0]),
        floats: false,
        build: dungeon,
    },
    Starter {
        name: "top-down-forest",
        about: "Seen from above. Gather 12 mushrooms in a forest full of creatures, and come back to the campfire",
        style: "hand-painted",
        camera: ([1.0, 9.0, 11.0], [0.0, 0.0, -1.0]),
        floats: false,
        build: forest,
    },
    Starter {
        name: "moon-base",
        about: "Third person with little gravity: long, high jumps between the domes of a base on a moon. Collect 10 power crystals and start the reactor",
        style: "space",
        camera: ([4.6, 2.4, 9.5], [-0.8, 2.6, -8.0]),
        floats: false,
        build: moon,
    },
    Starter {
        name: "shrine-hill",
        about: "Third person with anime characters. A shrine among cherry trees in blossom: play as a detailed anime heroine, talk to two others, find 8 lost charms and bring them to the hall",
        style: "anime",
        camera: ([0.95, 1.45, 8.7], [-0.45, 1.75, 0.0]),
        floats: false,
        build: shrine,
    },
    Starter {
        name: "ember-ruins",
        about: "Third person in dark fantasy with an anime look. A fallen castle in dry grass below great rocks: play as an armoured wanderer, find 8 embers among the ruins and wake the last fire",
        style: "dark-anime",
        camera: ([1.1, 1.55, 12.4], [-0.5, 1.75, 0.0]),
        floats: false,
        build: ruins,
    },
    Starter {
        name: "wild-valley",
        about: "Third person in an open world one kilometre wide: a green valley with mountains all around, sculpted land, roads, woods and ruins. Find the 8 gems at its landmarks, then light the beacon",
        style: "realistic-day",
        camera: VALLEY_VIEW,
        floats: false,
        build: valley,
    },
    Starter {
        name: "raider-keep",
        about: "Third person with fights. Raiders hold an old keep: they patrol, see and hear, call each other, take cover and surround. Sneak or fight your way through with a friend at your side, and light the fire in the inner court",
        style: "dark-anime",
        camera: ([1.6, 2.3, 9.2], [-1.0, 1.3, -6.0]),
        floats: false,
        build: keep,
    },
    Starter {
        name: "rooftop-run",
        about: "Third person with fast movement: dash, slide, jump off walls, climb over edges, ride a cable and dive from roof to roof high above a city. Find the 12 gems on the way to the star",
        style: "anime",
        camera: ([2.6, 2.1, 9.6], [-0.9, 1.1, -12.0]),
        floats: true,
        build: rooftops,
    },
    Starter {
        name: "gaslight-lanes",
        about: "Third person on three lanes, as in a MOBA: play a champion with four abilities beside two friends of the computer, lead your troops past lamps and keepers of stone, buy things, and bring down the other side's hearth. One player",
        style: "gaslight",
        camera: ([5.0, 4.6, 52.0], [0.0, 3.6, 20.0]),
        floats: false,
        build: gaslight_lanes,
    },
    Starter {
        name: "rune-vale",
        about: "Seen from above and played with the mouse, as a traditional MOBA: five against five on three lanes with woods and a river between them. Click to walk and attack, aim abilities on Q W E R, strike the last blow on troops for gold, buy things at home and bring down the other side's heart. One player, the computer plays the other nine",
        style: "realistic-day",
        camera: ([-44.0, 15.0, 62.0], [-44.0, 0.0, 47.0]),
        floats: false,
        build: rune_vale,
    },
    Starter {
        name: "target-town",
        about: "First person with weapons. A small training town: five weapons to switch between, targets in windows, on roofs and on rails, and a crew to talk to. Knock all of them down and reach the far square, as fast as you can",
        style: "realistic-day",
        camera: ([3.2, 1.9, 9.0], [-3.4, 1.9, -6.0]),
        floats: false,
        build: town,
    },
    Starter {
        name: "terracotta",
        about: "First person with weapons. A map for two teams in an old pottery town, with two goals, a raised middle and doors between the lanes. Play opens it as a tactical shooter: plant and defuse in rounds, with money, a shop and bots on both sides, or a deathmatch. Made from rows of letters with the op plan",
        style: "realistic-day",
        camera: ([29.0, 2.9, -8.0], [22.0, 2.3, -24.0]),
        floats: false,
        build: terracotta,
    },
    Starter {
        name: "blank",
        about: "Only a meadow, a sky and a player, for a game of your own",
        style: "realistic-day",
        camera: ([4.0, 2.2, 8.0], [0.0, 1.2, 0.0]),
        floats: false,
        build: blank,
    },
];

pub fn find(name: &str) -> Option<&'static Starter> {
    ALL.iter().chain(roblox::ALL).find(|s| s.name == name)
}

impl Starter {
    /// The changes that make this game in an empty scene.
    pub fn ops(&self, style: Option<&str>) -> Vec<Value> {
        let mut b = Build { ops: vec![] };
        (self.build)(&mut b);
        // The game's own light goes on top of the style.
        let (own, mut ops): (Vec<_>, Vec<_>) = b.ops.into_iter().partition(|o| o["op"] == "environment");
        ops.push(json!({ "op": "environment", "style": style.unwrap_or(self.style), "environment": {} }));
        ops.extend(own);
        // Its displays and menus go with the style.
        ops.push(json!({ "op": "scene", "menus": { "theme": crate::menu::theme::for_style(style.unwrap_or(self.style)) } }));
        ops
    }

    /// The whole scene, when the models are loaded.
    pub fn scene(&self, ops: &[Value], library: &Library) -> Result<Scene, String> {
        let mut scene = Scene::default();
        for op in ops {
            crate::doc::apply(&mut scene, op, library)?;
        }
        if self.floats {
            scene.environment.sky_ground = scene.environment.sky_horizon;
        }
        scene.check()?;
        Ok(scene)
    }
}

struct Build {
    ops: Vec<Value>,
}

type At = [f32; 3];

impl Build {
    fn op(&mut self, op: Value) {
        self.ops.push(op);
    }
    fn scene(&mut self, name: &str, spawn: At, yaw: f32, player: Value) {
        self.op(json!({ "op": "scene", "clear": true, "name": name, "spawn": spawn, "spawn_yaw": yaw, "player": player, "scripts": ["rules"] }));
    }
    fn put(&mut self, block: &str, variant: u32, at: At, yaw: f32) {
        self.op(json!({ "op": "place", "block": block, "variant": variant, "at": at, "yaw": yaw }));
    }
    fn sized(&mut self, block: &str, variant: u32, at: At, yaw: f32, scale: f32) {
        self.op(json!({ "op": "place", "block": block, "variant": variant, "at": at, "yaw": yaw, "scale": scale }));
    }
    /// A block with a script. `solid` is false for what the player walks through.
    fn live(&mut self, block: &str, variant: u32, at: At, yaw: f32, solid: bool, script: &str, data: Value) {
        self.op(json!({ "op": "place", "block": block, "variant": variant, "at": at, "yaw": yaw, "object": { "solid": solid, "script": script, "data": data } }));
    }
    fn coins(&mut self, at: &[At]) {
        for (i, p) in at.iter().enumerate() {
            self.live("coin", 1, *p, i as f32 * 35.0, false, "coin", json!({}));
        }
    }
    fn person(&mut self, outfit: u32, at: At, yaw: f32, who: &str, lines: &[&str]) {
        self.live("person", outfit, at, yaw, true, "talk", json!({ "who": who, "lines": lines }));
    }
    fn foe(&mut self, variant: u32, at: At, data: Value) {
        self.live("slime", variant, at, 0.0, false, "foe", data);
    }
    fn slab(&mut self, name: &str, material: &str, size: At, position: At) {
        self.op(json!({ "op": "add", "object": { "name": name, "shape": "box", "material": material, "size": size, "position": position, "locked": true } }));
    }
    fn row(&mut self, block: &str, from: At, to: At) {
        self.op(json!({ "op": "row", "block": block, "from": from, "to": to }));
    }
    /// Hills and mountains all around, so that the world doesn't end.
    fn horizon(&mut self, hills: f32, low: f32) {
        for i in 0..14 {
            let (a, r) = (i as f32 / 14.0 * 6.283 + 0.2, hills + (i * 37 % 23) as f32);
            self.sized("hill", 1 + i % 4, [a.sin() * r, low, a.cos() * r], i as f32 * 50.0, 1.7 + (i % 3) as f32 * 0.25);
        }
        for i in 0..10 {
            let (a, r) = (i as f32 / 10.0 * 6.283, hills * 2.5 + (i * 31 % 40) as f32);
            self.sized("mountain", 1 + i % 5, [a.sin() * r, low - 3.0, a.cos() * r], i as f32 * 77.0, 2.2 + (i % 3) as f32 * 0.4);
        }
    }
}

/// Everything here comes from the change `lanes`, so a game of one's own starts with the same line and other numbers.
fn gaslight_lanes(b: &mut Build) {
    b.op(json!({ "op": "scene", "clear": true, "name": "Lanes by gaslight", "scripts": [],
        "player": { "kind": "third_person", "height": 1.8, "camera_distance": 4.0, "agile": true } }));
    b.op(json!({ "op": "lanes", "lanes": 3, "length": 200, "heroes": 3, "skill": 0.45 }));
}

/// The same change with another layout: the whole map, its champions and the camera above it.
fn rune_vale(b: &mut Build) {
    b.op(json!({ "op": "scene", "clear": true, "name": "Rune vale", "scripts": [] }));
    let map = json!({ "op": "lanes", "layout": "classic", "skill": 0.45 });
    // A high sun, so that no shadow hides what is seen from above.
    if let Some((_, light)) = crate::lanes::style(&map) {
        b.op(json!({ "op": "environment", "environment": light }));
    }
    b.op(map);
}

fn village(b: &mut Build) {
    b.scene("Village quest", [0.0, 0.1, 13.0], 0.0, json!({ "kind": "third_person" }));
    b.slab("Meadow", "grass", [320.0, 1.0, 320.0], [0.0, -0.56, 0.0]);
    b.slab("Square", "cobblestone", [34.0, 1.0, 36.0], [0.0, -0.5, 1.0]);
    b.slab("Street south", "cobblestone", [7.0, 1.0, 40.0], [0.0, -0.505, 38.0]);
    b.slab("Street north", "cobblestone", [7.0, 1.0, 40.0], [-8.0, -0.505, -36.0]);
    b.put("fountain", 1, [0.0; 3], 0.0);
    // The front of a house looks towards +Z, so each one is turned to the middle.
    for (block, v, x, z, yaw) in [
        ("stone-tower", 2, 5.5, -13.5, 0.0), ("timber-house", 1, -2.2, -14.5, 2.0), ("timber-house", 2, 13.4, -12.0, -28.0),
        ("stone-cottage", 1, -14.5, -11.0, 38.0), ("timber-house", 3, -14.8, -1.6, 90.0), ("timber-house", 5, 15.2, -1.8, -90.0),
        ("stone-cottage", 2, 15.0, 6.8, -92.0), ("timber-house", 4, -14.6, 7.4, 88.0), ("timber-house", 6, -9.8, 17.5, 160.0),
        ("stone-cottage", 3, 10.0, 17.6, -165.0), ("gatehouse", 1, 0.0, 27.0, 0.0), ("windmill", 1, -34.0, -34.0, 35.0),
        ("market-stall", 1, -7.8, -6.2, 38.0), ("market-stall", 2, -9.6, 2.6, 84.0), ("market-stall", 3, 8.2, -6.4, -32.0),
        ("goods", 1, -10.4, -4.2, 60.0), ("goods", 2, 10.8, -7.4, -20.0), ("goods", 3, 11.4, 2.2, -80.0),
        ("cart", 1, 8.6, 8.8, -140.0), ("well", 1, -8.2, 9.6, 20.0), ("signpost", 1, 3.6, 14.2, 10.0),
        ("barrel", 1, -11.4, 4.9, 0.0), ("barrel", 1, -11.0, 5.7, 30.0), ("crate", 1, -11.6, -6.4, 20.0),
        ("bench", 1, 4.6, 3.2, -125.0), ("bench", 2, -4.6, 3.2, 125.0), ("bench", 3, 4.4, -3.8, -50.0), ("bench", 1, -4.4, -3.8, 50.0),
        ("street-lamp", 1, -5.6, 5.6, 0.0), ("street-lamp", 1, 5.6, 5.6, 0.0), ("street-lamp", 1, -5.8, -6.4, 0.0),
        ("street-lamp", 1, 5.4, -7.4, 0.0), ("street-lamp", 1, -2.6, 14.8, 0.0), ("street-lamp", 1, 2.6, 20.5, 0.0),
        ("oak-tree", 1, 9.4, 4.6, 20.0), ("oak-tree", 2, -11.6, 12.4, 80.0), ("oak-tree", 3, 10.8, 12.6, 140.0), ("birch-tree", 1, -9.9, -8.8, 10.0),
        ("hedge", 1, 12.0, -6.1, 90.0), ("hedge", 1, -12.0, 2.9, 90.0),
    ] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    b.row("town-wall", [3.7, 0.0, 27.0], [33.7, 0.0, 27.0]);
    b.row("town-wall", [-33.7, 0.0, 27.0], [-3.7, 0.0, 27.0]);
    b.row("fence", [-30.0, 0.0, -20.0], [-17.0, 0.0, -20.0]);
    b.row("garden-wall", [19.0, 0.0, -18.0], [34.0, 0.0, -18.0]);
    // Green around the foot of the trees and the houses.
    for (x, z) in [(9.4f32, 4.6f32), (-11.6, 12.4), (10.8, 12.6)] {
        for a in 0..6 {
            let t = a as f32 / 6.0 * 6.283;
            b.put(if a % 2 == 1 { "flowers" } else { "grass" }, 1 + a % 3, [x + t.sin() * 0.95, 0.0, z + t.cos() * 0.95], a as f32 * 60.0);
        }
    }
    for (i, (x, z)) in [(-5.9, -12.4), (2.0, -12.0), (9.6, -10.4), (-11.3, -8.0), (-11.2, -3.8), (11.8, 1.0), (11.8, 4.2), (-11.2, 9.8), (6.6, 15.2)].into_iter().enumerate() {
        b.put("bush", 1 + i as u32 % 4, [x, 0.0, z], x * 40.0);
    }
    for (i, (x, z)) in [(-5.2, -11.6), (1.2, -11.4), (8.4, -9.8), (-11.0, -1.0), (11.6, -4.4), (-7.0, 14.2), (7.2, 14.2)].into_iter().enumerate() {
        b.put("flowers", 1 + i as u32 % 3, [x, 0.0, z], x * 70.0);
    }
    let clear = json!([{ "from": [-18.5, -19], "to": [19, 27.8] }, { "from": [-13, -60], "to": [-3, -15] }, { "from": [-5, 26], "to": [5, 70] }, { "from": [-40, -40], "to": [-28, -28] }]);
    b.op(json!({ "op": "scatter", "blocks": ["oak-tree", "oak-tree", "birch-tree", "pine-tree"], "from": [-60, -0.06, -60], "to": [60, -0.06, 60], "count": 80, "apart": 7, "clear": clear, "variants": 3, "seed": 4 }));
    b.op(json!({ "op": "scatter", "blocks": ["grass", "grass", "grass", "flowers", "bush"], "from": [-46, -0.06, -46], "to": [46, -0.06, 46], "count": 900, "apart": 0.9, "clear": clear, "variants": 3, "seed": 9, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["rock"], "from": [-50, -0.06, -50], "to": [50, -0.06, 50], "count": 24, "apart": 5, "clear": clear, "variants": 4, "seed": 3 }));
    b.horizon(95.0, -1.2);
    b.coins(&[
        [-3.4, 0.5, 9.0], [3.4, 0.5, 9.0], [6.6, 0.5, 1.6], [-6.4, 0.5, -1.4], [0.0, 0.5, -7.6], [-9.4, 0.5, 7.4], [12.2, 0.5, 9.4],
        [6.4, 0.5, -9.6], [-7.2, 0.5, -9.4], [0.0, 0.5, 21.6], [0.0, 0.5, 34.0], [-8.0, 0.5, -20.0], [-8.0, 0.5, -27.0], [-13.0, 0.5, 14.8],
    ]);
    b.person(3, [1.9, 0.0, 9.6], 0.0, "Mira", &["Welcome! Our coins have rolled all over the village.", "Could you find them? Then the star at the fountain is yours."]);
    b.person(2, [-6.9, 0.0, -4.4], 40.0, "Tomas", &["Fresh pumpkins! Apples!", "I saw something shine behind the houses, on the road north."]);
    b.person(6, [9.6, 0.0, -4.6], -60.0, "Ada", &["Lovely weather today.", "One coin rolled out through the gate, I think."]);
    b.live("star", 1, [0.0, 0.7, 4.1], 0.0, false, "goal", json!({ "needs_all": true, "words": "The village thanks you!" }));
}

fn city(b: &mut Build) {
    b.scene("Neon city", [1.4, 0.1, 14.0], 4.0, json!({ "kind": "first_person" }));
    b.slab("Ground", "stone", [260.0, 1.0, 260.0], [0.0, -0.54, -20.0]);
    for i in 0..14u32 {
        let z = 18.0 - i as f32 * 8.0;
        match i {
            4 => b.put("crossing", 1, [0.0, 0.0, -16.0], 0.0),
            _ => b.put("road", 1 + i % 3, [0.0, 0.0, z], 0.0),
        }
    }
    for i in 0..6 {
        let x = 10.0 + i as f32 * 8.0;
        b.put("road", 2, [x, 0.0, -16.0], 90.0);
        b.put("road", 1, [-x, 0.0, -16.0], 90.0);
    }
    let mut kind = 0;
    for (z, long, houses) in [(6.0, 32.0, &[14.5f32, 5.2, -4.6][..]), (-52.0, 64.0, &[-27.0, -36.4, -45.8, -55.2, -64.6])] {
        for s in [1.0f32, -1.0] {
            b.slab("Pavement", "flagstone", [9.0, 0.3, long], [s * 8.5, 0.0, z]);
            for h in houses {
                kind += 1;
                b.put("city-building", kind, [s * 9.0, 0.15, *h], -90.0 * s);
            }
        }
    }
    for (i, (x, z)) in [(-22, -44), (24, -52), (-26, -74), (22, -84), (0, -108), (-40, -60), (42, -70), (34, -8), (-36, -6), (-14, -118), (16, -124)].into_iter().enumerate() {
        b.sized("skyscraper", 1 + i as u32, [x as f32, 0.0, z as f32], i as f32 * 17.0, 1.1);
    }
    for z in [10.0, 0.0, -10.0, -26.0, -38.0, -50.0] {
        b.put("street-light", 1, [3.2, 0.15, z], -90.0);
        b.put("street-light", 1, [-3.2, 0.15, z - 4.0], 90.0);
    }
    for (block, v, x, y, z, yaw) in [
        ("car", 1, -1.7, 0.03, 6.0, 180.0), ("car", 2, 1.7, 0.03, -7.0, 0.0), ("car", 4, 1.6, 0.03, -31.0, 0.0), ("car", 5, -1.7, 0.03, -36.0, 180.0),
        ("car", 3, 13.0, 0.03, -14.5, 90.0), ("vending-machine", 1, 4.35, 0.15, 9.9, -90.0), ("vending-machine", 2, 4.35, 0.15, 11.0, -90.0),
        ("vending-machine", 4, -4.3, 0.15, 0.6, 90.0), ("food-stand", 1, -5.7, 0.15, -10.6, 55.0), ("bus-stop", 2, 4.3, 0.15, 1.2, -90.0),
        ("bin", 1, 3.5, 0.15, 4.4, 0.0), ("bin", 2, -3.6, 0.15, 7.6, 60.0), ("hydrant", 1, -3.3, 0.15, 2.6, 90.0), ("hydrant", 2, 3.3, 0.15, -3.4, -90.0),
        ("traffic-light", 1, 3.1, 0.15, -10.1, 0.0), ("traffic-light", 2, -3.1, 0.15, -21.9, 180.0), ("barrier", 1, 4.7, 0.1, -24.2, 20.0),
        ("neon-sign", 2, 6.6, 0.15, -10.4, -20.0), ("plant-pot", 2, -4.4, 0.15, 3.2, 0.0), ("plant-pot", 1, 4.4, 0.15, 6.4, 0.0), ("crate", 1, -4.5, 0.15, 10.0, 0.0),
    ] {
        b.put(block, v, [x, y, z], yaw);
    }
    for (i, p) in [[-3.9, 0.6, 5.2], [3.9, 0.6, -5.4], [0.0, 0.5, -12.4], [12.0, 0.5, -17.4], [-12.0, 0.5, -15.0], [3.9, 0.6, -29.5], [-3.9, 0.6, -33.0], [0.0, 0.5, -44.0], [3.9, 0.6, 13.6]]
        .into_iter()
        .enumerate()
    {
        b.live("gem", 1 + i as u32 % 5, p, 0.0, false, "coin", json!({ "kind": "gem", "color": "#7ae8ff" }));
    }
    b.person(8, [-3.9, 0.15, -8.6], 60.0, "Juno", &["Nine gems fell off a truck tonight.", "Bring them all to the noodle stand, and dinner is on me."]);
    b.person(5, [3.9, 0.15, 2.6], -80.0, "Kit", &["The bus is late. Again.", "Something glitters down the side streets."]);
    b.op(json!({ "op": "add", "object": { "name": "Dinner", "shape": "none", "solid": false, "position": [-4.3, 1.2, -10.0], "size": [2.6, 2.4, 2.6], "script": "goal", "data": { "needs_all": true, "words": "Dinner is served!" } } }));
}

fn side(b: &mut Build) {
    b.scene("Side platformer", [0.0, 0.1, 0.0], -90.0, json!({
        "kind": "side_view", "walk_speed": 6.0, "run_speed": 8.5, "jump_height": 2.3, "gravity": 24.0, "camera_distance": 11.0, "jumps": 1, "air_control": 0.6, "outfit": 2,
    }));
    // Ground to run on, as pieces that touch each other.
    for (x, y) in [(-6.5, 0.0), (0.5, 0.0), (7.5, 0.0), (17.0, 0.0), (24.0, 0.0), (47.0, 1.0), (54.0, 1.0), (77.0, 3.0), (84.0, 3.0), (91.0, 3.0)] {
        b.put("platform-long", 1 + (x as i32).unsigned_abs() % 3, [x, y, 0.0], 0.0);
    }
    b.put("platform", 1, [12.2, 1.5, 0.0], 0.0);
    for (i, x) in [30.4, 34.4, 38.4].into_iter().enumerate() {
        b.live("platform", 2 + i as u32, [x, 0.6 + i as f32 * 0.5, 0.0], 0.0, true, "crumble", json!({ "holds": 1.1 }));
    }
    b.live("platform", 1, [60.5, 1.2, 0.0], 0.0, true, "mover", json!({ "to": [9, 0, 0], "seconds": 3.5 }));
    for (i, (x, y, block)) in [(5.0, 2.6, "brick-block"), (6.0, 2.6, "question-block"), (7.0, 2.6, "brick-block"), (20.0, 2.6, "brick-block"), (21.0, 2.6, "brick-block"), (22.0, 2.6, "question-block"), (50.0, 3.8, "brick-block"), (51.0, 3.8, "question-block"), (52.0, 3.8, "brick-block")]
        .into_iter()
        .enumerate()
    {
        b.put(block, 1 + i as u32 % 3, [x, y, 0.0], 0.0);
    }
    b.live("spring", 1, [55.6, 1.0, 0.0], 0.0, true, "spring", json!({ "power": 16 }));
    b.put("platform", 3, [57.4, 7.6, 0.0], 0.0);
    b.coins(&[
        [3.0, 0.4, 0.0], [5.0, 4.0, 0.0], [6.0, 4.0, 0.0], [7.0, 4.0, 0.0], [12.2, 2.0, 0.0], [17.0, 0.4, 0.0], [20.0, 4.0, 0.0], [22.0, 4.0, 0.0], [30.4, 1.4, 0.0], [34.4, 1.9, 0.0],
        [38.4, 2.4, 0.0], [51.0, 5.2, 0.0], [56.6, 8.0, 0.0], [58.2, 8.0, 0.0], [65.0, 2.6, 0.0], [76.0, 3.4, 0.0], [80.0, 3.4, 0.0],
    ]);
    for (v, x, y) in [(1, 9.0, 0.0), (2, 24.0, 0.0), (3, 79.5, 3.0), (4, 86.5, 3.0)] {
        b.foe(v, [x, y, 0.0], json!({ "line": true, "speed": 1.7, "sees": 0, "roams": 2.2 }));
    }
    b.put("campfire", 1, [45.4, 1.0, -1.2], 0.0);
    // Tall, so that nobody jumps over them.
    for (x, y) in [(45.4, 3.0), (75.0, 5.0)] {
        b.op(json!({ "op": "add", "object": { "name": "Checkpoint", "shape": "none", "solid": false, "position": [x, y, 0.0], "size": [1, 4, 3], "script": "checkpoint" } }));
    }
    b.live("goal-flag", 1, [91.5, 3.0, 0.0], 0.0, false, "goal", json!({ "words": "You reached the flag!" }));
    // Things that only look good, behind and in front of the way.
    for (block, v, x, y, z) in [
        ("oak-tree", 1, -7.6, 0.0, -0.9), ("bush", 2, 2.4, 0.0, -1.1), ("flowers", 1, 4.4, 0.0, 1.1), ("fence", 1, 8.8, 0.0, -1.2), ("flowers", 2, 9.8, 0.0, 1.1), ("mushrooms", 1, 15.0, 0.0, -1.0),
        ("birch-tree", 1, 18.6, 0.0, -1.0), ("bush", 1, 25.6, 0.0, -1.0), ("signpost", 1, 26.6, 0.0, -0.9), ("oak-tree", 2, 48.6, 1.0, -1.0), ("flowers", 3, 53.6, 1.0, 1.1),
        ("mushrooms", 3, 78.4, 3.0, 1.0), ("birch-tree", 2, 81.6, 3.0, -1.0), ("bush", 3, 86.0, 3.0, -1.0), ("flowers", 1, 88.2, 3.0, 1.0), ("windmill", 1, 96.0, -4.0, -26.0),
    ] {
        b.op(json!({ "op": "place", "block": block, "variant": v, "at": [x, y, z], "yaw": x * 40.0, "object": { "solid": false } }));
    }
    b.op(json!({ "op": "add", "object": { "name": "Land below", "shape": "box", "material": "grass", "size": [700, 1, 420], "position": [40, -9.6, -170], "solid": false, "locked": true } }));
    for i in 0..9u32 {
        let x = -20.0 + i as f32 * 15.0;
        b.sized("hill", 1 + i % 4, [x, -9.0, -34.0 - (i % 3) as f32 * 7.0], x * 5.0, 1.0);
        b.sized("mountain", 1 + i % 5, [x * 1.5, -14.0, -115.0 - (i % 2) as f32 * 25.0], x * 7.0, 1.6);
        b.put("platform-long", 1 + i % 3, [x + 4.0, -2.0 + (i * 5 % 4) as f32 * 1.6, -10.0 - (i % 3) as f32 * 3.0], 0.0);
        b.put(["oak-tree", "pine-tree", "birch-tree"][i as usize % 3], 1 + i % 3, [x + 3.0, -2.0 + (i * 5 % 4) as f32 * 1.6, -10.0 - (i % 3) as f32 * 3.0], x * 9.0);
    }
}

fn sky(b: &mut Build) {
    b.scene("Sky islands", [0.0, 0.1, 5.0], 0.0, json!({ "kind": "third_person", "walk_speed": 5.0, "run_speed": 7.5, "jump_height": 1.7, "gravity": 22.0, "jumps": 2, "air_control": 0.6, "outfit": 5, "camera_distance": 5.5 }));
    // The first island is large, with a small garden.
    b.sized("platform", 1, [0.0, 0.0, 5.0], 0.0, 3.0);
    for (block, v, x, z) in [("oak-tree", 1, -3.4, 7.6), ("bench", 1, -3.6, 4.2), ("flowers", 1, 3.6, 8.4), ("flowers", 2, 2.8, 8.8), ("bush", 1, 3.8, 2.0), ("grass", 1, -1.6, 8.6), ("grass", 2, 3.6, 6.0), ("signpost", 1, -1.7, 1.4), ("street-lamp", 1, 2.2, 1.2)] {
        b.put(block, v, [x, 0.0, z], x * 50.0);
    }
    for (i, p) in [[0.0, 0.4, -3.6], [2.6, 1.2, -8.0], [-1.2, 2.0, -12.0], [-6.0, 2.6, -13.6]].into_iter().enumerate() {
        b.put("platform", 1 + i as u32, p, 0.0);
    }
    b.live("platform", 2, [-10.8, 2.8, -13.6], 0.0, true, "mover", json!({ "to": [0, 5, 0], "seconds": 3 }));
    b.put("platform-long", 1, [-10.8, 8.0, -19.0], 90.0);
    b.live("campfire", 1, [-11.7, 8.0, -21.2], 0.0, false, "checkpoint", json!({}));
    b.put("pine-tree", 1, [-9.9, 8.0, -21.6], 0.0);
    for (i, p) in [[-6.4, 8.6, -21.0], [-2.4, 9.2, -21.4], [1.6, 9.8, -21.0]].into_iter().enumerate() {
        b.live("platform", 1 + i as u32, p, 0.0, true, "crumble", json!({}));
    }
    b.put("platform-long", 2, [7.6, 10.2, -20.4], 0.0);
    b.live("spring", 1, [9.8, 10.2, -20.4], 0.0, true, "spring", json!({ "power": 17 }));
    b.put("flowers", 3, [5.2, 10.2, -21.4], 0.0);
    b.put("birch-tree", 1, [7.2, 10.2, -21.4], 40.0);
    b.live("platform", 3, [10.2, 15.0, -15.6], 0.0, true, "mover", json!({ "to": [0, 0, 9], "seconds": 3.5 }));
    b.sized("platform", 2, [4.1, 16.0, -4.9], 0.0, 2.0);
    b.op(json!({ "op": "add", "object": { "name": "Checkpoint", "shape": "none", "solid": false, "position": [6.6, 17.6, -4.9], "size": [1.4, 3, 5.6], "script": "checkpoint" } }));
    b.put("pillar", 1, [1.8, 16.0, -7.2], 0.0);
    b.put("pillar", 2, [1.8, 16.0, -2.6], 0.0);
    b.put("oak-tree", 3, [5.8, 16.0, -7.2], 0.0);
    b.live("star", 1, [2.4, 16.8, -4.9], 0.0, false, "goal", json!({ "words": "You reached the star!" }));
    b.foe(2, [7.0, 10.2, -20.4], json!({ "roams": 1.6, "speed": 1.8 }));
    b.coins(&[
        [0.0, 0.9, -3.6], [2.6, 1.7, -8.0], [-1.2, 2.5, -12.0], [-6.0, 3.1, -13.6], [-10.8, 6.0, -13.6], [-10.8, 8.5, -17.4], [-6.4, 9.3, -21.0], [-2.4, 9.9, -21.4], [1.6, 10.5, -21.0], [9.8, 13.4, -20.4],
        [10.2, 15.8, -11.0], [5.6, 16.5, -5.0],
    ]);
    // More islands all around, far and near.
    for i in 0..26u32 {
        let (a, r) = (i as f32 * 2.4, 24.0 + (i * 17 % 60) as f32);
        let at = [a.sin() * r, -9.0 + (i * 23 % 31) as f32, a.cos() * r - 6.0];
        b.sized(if i % 3 == 0 { "platform-long" } else { "platform" }, 1 + i % 3, at, i as f32 * 47.0, 1.4 + (i % 4) as f32 * 0.7);
        b.sized(["oak-tree", "pine-tree", "birch-tree", "crystals"][i as usize % 4], 1 + i % 3, at, i as f32 * 31.0, 1.2);
    }
    b.horizon(240.0, -60.0);
}

fn rooftops(b: &mut Build) {
    // Everything was tried out with the usual numbers of fast movement. The test `the_rooftops_can_be_run` runs it.
    b.op(json!({ "op": "scene", "clear": true, "name": "Rooftop run", "spawn": [0.0, 0.1, 7.0], "spawn_yaw": 0.0, "scripts": ["rules", "stamina", "grapple"],
        "player": { "kind": "third_person", "height": 1.72, "agile": true } }));
    b.op(json!({ "op": "environment", "environment": { "sun_turn": 205.0, "sun_height": 36.0 } }));
    b.op(json!({ "op": "place", "block": "anime-heroine", "variant": 2, "at": [0.0, 0.0, 7.0], "yaw": 180.0, "object": { "name": "Runner", "solid": false } }));
    b.op(json!({ "op": "scene", "player": { "body": 1 } }));
    let hint = |b: &mut Build, words: &str, at: At, size: At| {
        b.op(json!({ "op": "add", "object": { "name": "Hint", "shape": "none", "solid": false, "position": at, "size": size, "script": "hint", "data": { "words": words } } }));
    };
    let check = |b: &mut Build, at: At, size: At| {
        b.op(json!({ "op": "add", "object": { "name": "Checkpoint", "shape": "none", "solid": false, "position": at, "size": size, "script": "checkpoint" } }));
    };
    // The way: which building, and where the middle of its roof is.
    for (v, [x, y, z]) in [
        (3, [0.0, 0.0, 0.0]), (2, [0.0, 0.0, -21.0]), (1, [0.0, -1.0, -44.0]), (1, [0.0, 2.6, -60.0]), (2, [0.0, -6.3, -96.5]), (1, [0.0, -9.0, -122.0]), (3, [40.0, -16.0, -166.0]), (4, [40.0, -7.0, -184.0]), (1, [40.0, -22.0, -200.0]),
    ] {
        b.put("rooftop", v, [x, y - 60.0, z], 0.0);
    }
    hint(b, "[dash] to dash, [jump] to jump, again in the air for a second one", [0.0, 2.0, 4.0], [12.0, 4.0, 11.0]);
    b.put("roof-vent", 1, [-4.2, 0.0, 2.0], 90.0);
    b.put("roof-vent", 1, [4.4, 0.0, -3.0], 0.0);
    b.put("billboard", 1, [-4.9, 0.0, -5.6], 75.0);
    // Under the pipes.
    hint(b, "[dash], and hold [crouch] in the middle of it to slide", [0.0, 2.0, -17.0], [18.0, 4.0, 3.6]);
    for x in [-6.0, 0.0, 6.0] {
        b.put("roof-pipes", 1, [x, 0.0, -21.0], 0.0);
    }
    hint(b, "Too far for a jump: [dash], and [jump] in the middle of the dash. Or jump, and [jump] again off the bright wall", [0.0, 2.0, -25.0], [18.0, 4.0, 4.0]);
    // The wall to jump off, on a girder from roof to roof.
    for z in [-29.6, -36.6] {
        b.put("billboard", 2, [5.2, -2.6, z], 90.0);
    }
    b.op(json!({ "op": "add", "object": { "name": "Girder", "material": "steel", "tint": "#3a3e46", "position": [5.2, -2.8, -33.0], "size": [0.5, 0.4, 16.0], "locked": true } }));
    check(b, [0.0, 1.0, -44.0], [12.0, 4.0, 12.0]);
    b.put("roof-vent", 1, [-4.0, -1.0, -42.0], 0.0);
    hint(b, "Jump at the wall and hold [jump] to climb over the edge", [0.0, 1.0, -47.5], [12.0, 4.0, 5.0]);
    check(b, [0.0, 4.6, -60.0], [12.0, 4.0, 12.0]);
    // Two walls with gems high up between them.
    hint(b, "Jump from wall to wall to get up there", [-3.2, 4.6, -60.0], [5.0, 4.0, 8.0]);
    b.put("billboard", 2, [-5.2, 2.6, -60.0], 90.0);
    b.put("billboard", 3, [-1.8, 2.6, -60.0], 90.0);
    // Down the slide, and over a wide street with its speed.
    hint(b, "Hold [crouch] and slide down", [2.6, 4.6, -63.5], [5.0, 4.0, 4.0]);
    b.op(json!({ "op": "add", "object": { "name": "Slide", "material": "steel", "tint": "#8fa3b8", "position": [2.6, -2.05, -78.3], "size": [5.0, 0.4, 26.2], "rotation": [-20.0, 0.0, 0.0], "locked": true } }));
    for x in [0.0, 5.2] {
        b.op(json!({ "op": "add", "object": { "name": "Edge of the slide", "material": "glowing", "tint": "#22d8ff", "position": [x, -1.9, -78.3], "size": [0.12, 0.3, 26.2], "rotation": [-20.0, 0.0, 0.0], "locked": true } }));
    }
    check(b, [0.0, -4.5, -96.5], [18.0, 4.0, 12.0]);
    b.put("billboard", 4, [-5.0, -6.3, -98.0], 20.0);
    check(b, [0.0, -7.0, -122.0], [12.0, 4.0, 12.0]);
    hint(b, "Or look at the next roof and throw the rope with [secondary]", [0.0, -4.3, -100.5], [18.0, 4.0, 4.0]);
    // The cable, from a mast on one roof to a mast on the next.
    hint(b, "Jump at the cable to ride it. [jump] to jump off", [1.0, -7.0, -124.5], [10.0, 4.0, 7.0]);
    for [x, y, z] in [[1.0, -9.0, -125.4], [39.0, -16.0, -161.4f32]] {
        b.op(json!({ "op": "add", "object": { "name": "Mast", "shape": "cylinder", "material": "steel", "position": [x, y + 1.7, z], "size": [0.22, 3.4, 0.22], "locked": true } }));
    }
    b.op(json!({ "op": "add", "object": { "name": "Cable", "shape": "none", "solid": false, "position": [1.0, -5.8, -125.4], "script": "zipline", "data": { "to": [38.0, -7.0, -36.0], "speed": 18, "grab": true } } }));
    check(b, [40.0, -14.0, -166.0], [12.0, 4.0, 20.0]);
    b.put("roof-vent", 1, [36.4, -16.0, -168.0], 90.0);
    b.live("spring", 1, [40.0, -16.0, -173.5], 0.0, true, "spring", json!({ "power": 22 }));
    check(b, [40.0, -5.0, -184.0], [8.0, 4.0, 8.0]);
    hint(b, "Jump off, and press [crouch] twice to dive", [40.0, -5.0, -185.0], [8.0, 4.0, 6.0]);
    for x in [-3.6, 3.6] {
        b.put("billboard", if x > 0.0 { 1 } else { 2 }, [40.0 + x * 1.2, -22.0, -203.0], x * -8.0);
    }
    b.live("star", 1, [40.0, -21.2, -202.6], 0.0, false, "goal", json!({ "needs_all": true, "words": "What a run!" }));
    for (i, p) in [
        [0.0, 0.7, -6.0], [0.0, 1.6, -12.4], [0.0, 0.4, -21.0], [0.0, 2.2, -32.0], [0.0, 3.4, -53.6], [-3.5, 7.4, -60.0], [2.6, 0.2, -74.0], [2.6, -3.9, -86.0], [0.9, -4.0, -109.5], [20.0, -11.2, -143.4], [40.1, -7.4, -176.4], [40.0, -14.0, -195.4],
    ].into_iter().enumerate() {
        b.live("gem", 1 + i as u32 % 3, p, i as f32 * 40.0, false, "coin", json!({ "kind": "gem" }));
    }
    // The city all around, and its streets far below.
    b.slab("Streets", "stone", [900.0, 1.0, 900.0], [20.0, -62.0, -95.0]);
    for i in 0..46u32 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let z = 30.0 - (i / 2) as f32 * 11.5;
        let near = if side > 0.0 && z < -100.0 { 66.0 } else { 24.0 };
        let (x, low) = (side * (near + (i * 7 % 5) as f32 * 3.0), -4.0 - (i * 13 % 11) as f32 * 1.7);
        b.put("rooftop", 1 + i * 5 % 4, [x, low - 64.0, z], (i % 4) as f32 * 90.0);
        if i % 3 == 0 {
            b.put("billboard", 1 + i % 4, [x, low - 4.0, z], side * 90.0);
        }
    }
    for i in 0..26u32 {
        let (a, r) = (i as f32 / 26.0 * 6.283, 130.0 + (i * 29 % 70) as f32);
        b.sized("skyscraper", 1 + i % 4, [20.0 + a.sin() * r, -61.5, -95.0 + a.cos() * r * 1.25], i as f32 * 90.0, 1.3 + (i * 11 % 7) as f32 * 0.08);
    }
}

fn dungeon(b: &mut Build) {
    b.scene("Dungeon escape", [0.0, 0.1, 2.6], 0.0, json!({ "kind": "first_person" }));
    // One letter for each piece of floor, 4 by 4 metres. Between different letters is an arch, at the edge a wall.
    const MAP: [&str; 10] = [" CCC      ", " CCC      ", " CCC      ", "  d       ", "BBBBB KKK ", "BBBBBeKKK ", "BBBBB KKK ", "  a       ", " AAA      ", " AAA      "];
    let cell = |x: i32, z: i32| usize::try_from(z).ok().and_then(|z| MAP.get(z)).and_then(|r| r.as_bytes().get(usize::try_from(x).ok()?)).copied().unwrap_or(b' ');
    let at = |x: i32, z: i32| ((x - 2) as f32 * 4.0, (z as f32 - 8.5) * 4.0);
    let mut n = 0;
    for z in 0..=10 {
        for x in 0..=10 {
            let (here, (px, pz)) = (cell(x, z), at(x, z));
            if here != b' ' {
                n += 1;
                b.put("dungeon-floor", 1 + n % 3, [px, 0.0, pz], 0.0);
            }
            for (other, wx, wz, yaw) in [(cell(x, z - 1), px, pz - 2.0, 0.0), (cell(x - 1, z), px - 2.0, pz, 90.0)] {
                if here != other {
                    n += 1;
                    let block = if here == b' ' || other == b' ' { "dungeon-wall" } else { "dungeon-arch" };
                    b.put(block, 1 + n % 3, [wx, 0.0, wz], yaw);
                }
            }
        }
    }
    b.slab("Under the floor", "stone", [48.0, 1.0, 48.0], [6.0, -0.52, -15.0]);
    b.slab("Ceiling", "stone", [48.0, 0.6, 48.0], [6.0, 4.2, -15.0]);
    // Pillars carry the great hall.
    for (i, (x, z)) in [(-4.0, -12.0), (4.0, -12.0), (-4.0, -16.0), (4.0, -16.0)].into_iter().enumerate() {
        b.put("pillar", 1 + i as u32 % 2, [x, 0.0, z], i as f32 * 90.0);
    }
    for (x, z, yaw) in [
        (-5.6, 1.0, 90.0), (5.6, -1.0, -90.0), (-9.6, -10.0, 90.0), (-9.6, -18.0, 90.0), (-6.0, -8.4, 180.0), (6.0, -8.4, 180.0), (-6.0, -19.6, 0.0), (6.0, -19.6, 0.0), (22.0, -8.4, 180.0), (22.0, -19.6, 0.0), (25.6, -14.0, -90.0),
        (-5.6, -28.0, 90.0), (5.6, -28.0, -90.0),
    ] {
        b.put("wall-torch", 1, [x, 2.0, z], yaw);
    }
    for (block, v, x, z, yaw) in [
        ("candles", 1, -4.6, -1.0, 0.0), ("barrel", 1, 5.0, 3.0, 0.0), ("barrel", 2, 4.2, 3.1, 40.0), ("crate", 1, 4.9, 2.0, 12.0), ("table", 1, -4.2, 2.0, 90.0), ("chair", 1, -3.0, 2.2, -70.0), ("rubble", 1, 8.4, -9.6, 0.0),
        ("rubble", 2, -8.4, -18.2, 50.0), ("statue", 1, -8.4, -14.0, 90.0), ("chest", 1, 8.6, -18.4, -40.0), ("brazier", 1, 15.4, -9.4, 0.0), ("bookshelf", 1, 20.0, -8.7, 180.0), ("bookshelf", 2, 18.2, -8.7, 180.0),
        ("table", 2, 21.0, -16.4, 0.0), ("candles", 2, 24.6, -9.4, 0.0), ("statue", 2, -4.4, -34.2, 0.0), ("statue", 1, 4.4, -34.2, 0.0), ("chest", 2, 0.0, -34.4, 0.0), ("chest", 4, -1.9, -34.2, 20.0), ("chest", 2, 1.9, -34.2, -20.0),
        ("brazier", 1, -2.7, -19.0, 0.0), ("brazier", 1, 2.7, -19.0, 0.0), ("brazier", 1, -2.7, -9.0, 0.0), ("brazier", 1, 2.7, -9.0, 0.0), ("brazier", 1, -2.8, -31.4, 0.0), ("brazier", 1, 2.8, -31.4, 0.0),
    ] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    b.op(json!({ "op": "add", "object": { "name": "Red carpet", "shape": "box", "material": "plain", "tint": "#6e1418", "size": [2.2, 0.03, 8.0], "position": [0, 0.012, -29.6], "solid": false } }));
    b.live("portcullis", 1, [0.0, 0.0, -20.0], 0.0, true, "door", json!({ "key": "gate" }));
    b.live("key", 1, [21.0, 1.0, -14.0], 0.0, false, "key", json!({ "key": "gate" }));
    for (v, x, z) in [(5, -5.0, -14.0), (1, 6.0, -10.4), (5, 19.0, -12.0)] {
        b.foe(v, [x, 0.0, z], json!({ "speed": 1.7, "sees": 6 }));
    }
    b.live("heart", 1, [-8.6, 0.5, -10.0], 0.0, false, "heart", json!({}));
    b.coins(&[[0.0, 0.5, -6.0], [0.0, 0.5, -10.0], [-8.4, 0.5, -16.4], [8.6, 0.5, -16.4], [12.0, 0.5, -14.0], [16.0, 0.5, -17.6], [24.4, 0.5, -17.8], [0.0, 0.5, -24.0]]);
    b.op(json!({ "op": "add", "object": { "name": "Treasure", "shape": "none", "solid": false, "position": [0, 1.2, -32.8], "size": [5, 2.4, 1.6], "script": "goal", "data": { "words": "The treasure is yours!" } } }));
}

fn forest(b: &mut Build) {
    b.scene("Top-down forest", [1.6, 0.1, 2.4], 0.0, json!({ "kind": "top_down", "camera_distance": 15.0, "camera_tilt": 58.0, "walk_speed": 5.0, "run_speed": 7.0, "outfit": 3 }));
    b.slab("Forest floor", "grass", [140.0, 1.0, 140.0], [0.0, -0.5, 0.0]);
    b.live("campfire", 1, [0.0; 3], 0.0, false, "goal", json!({ "needs_all": true, "words": "Mushroom soup for everyone!" }));
    for (block, v, x, z, yaw) in [("log", 1, -2.2, 0.8, 80.0), ("log", 2, 0.4, -2.3, 5.0), ("stump", 1, 2.3, -0.9, 0.0), ("cart", 1, -4.6, -3.4, 50.0), ("barrel", 1, -5.4, -1.4, 0.0), ("crate", 1, -5.8, -2.2, 25.0), ("signpost", 1, 3.8, 3.6, 0.0), ("well", 1, 6.2, -3.4, 0.0)] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    b.person(2, [-1.7, 0.0, -1.7], 45.0, "Bram", &["Evening! The soup needs twelve mushrooms.", "Jump on the slimes, they don't like that."]);
    let finds = [[8.5, 6.5], [-9.0, 5.5], [14.0, -4.0], [-13.5, -6.0], [5.0, -13.0], [-6.0, -15.5], [20.0, 9.0], [-19.5, 11.0], [2.0, 16.0], [-8.0, 20.0], [17.0, -17.0], [-20.0, -17.0f32]];
    for (i, [x, z]) in finds.into_iter().enumerate() {
        b.live("mushrooms", 2 + i as u32 % 2 * 2, [x, 0.0, z], i as f32 * 50.0, false, "coin", json!({ "kind": "mushroom", "still": true, "color": "#8af0d8" }));
    }
    for (i, [x, z]) in [[10.0, 2.0], [-10.0, 0.5], [6.5, -9.5], [-15.0, 8.0], [17.0, 5.5], [-3.0, 13.5], [-16.0, -13.0], [14.0, -13.0f32]].into_iter().enumerate() {
        b.foe(1 + i as u32 % 5, [x, 0.0, z], json!({ "speed": 1.9, "sees": 6 }));
    }
    b.live("heart", 1, [12.5, 0.4, 13.0], 0.0, false, "heart", json!({}));
    let mut clear = vec![json!({ "from": [-7.5, -5.5], "to": [8.5, 10.5] })];
    clear.extend(finds.iter().map(|[x, z]| json!({ "from": [x - 1.8, z - 1.8], "to": [x + 1.8, z + 2.6] })));
    b.op(json!({ "op": "scatter", "blocks": ["oak-tree", "birch-tree", "pine-tree", "pine-tree"], "from": [-29, 0, -29], "to": [29, 0, 29], "count": 75, "apart": 4.6, "clear": clear, "variants": 3, "seed": 11, "scale": [0.6, 0.85] }));
    b.op(json!({ "op": "scatter", "blocks": ["pine-tree", "oak-tree"], "from": [-58, 0, -58], "to": [58, 0, 58], "count": 320, "apart": 3.6, "clear": [{ "from": [-28.5, -28.5], "to": [28.5, 28.5] }], "variants": 3, "seed": 5 }));
    b.op(json!({ "op": "scatter", "blocks": ["rock", "stump", "log", "bush"], "from": [-28, 0, -28], "to": [28, 0, 28], "count": 60, "apart": 3.4, "clear": clear, "variants": 4, "seed": 7 }));
    b.op(json!({ "op": "scatter", "blocks": ["grass", "grass", "fern", "flowers", "grass"], "from": [-32, 0, -32], "to": [32, 0, 32], "count": 1300, "apart": 0.8, "clear": [{ "from": [-3, -3], "to": [3, 3] }], "variants": 4, "seed": 2, "object": { "solid": false } }));
}

fn moon(b: &mut Build) {
    b.scene("Moon base", [0.0, 0.1, 6.0], 0.0, json!({ "kind": "third_person", "gravity": 4.5, "jump_height": 2.8, "jumps": 2, "air_control": 0.5, "outfit": 4, "camera_distance": 5.5 }));
    b.op(json!({ "op": "add", "object": { "name": "Dust", "shape": "box", "material": "plaster", "tint": "#8d8a86", "size": [420, 1, 420], "position": [0, -0.56, 0], "locked": true } }));
    for x in -2..=2 {
        for z in -4..=0 {
            if x == 0 || z == -2 || (x as i32).abs() + (z + 2i32).abs() < 3 {
                b.put("station-floor", 1 + (x * 3 + z * 5i32).unsigned_abs() % 3, [x as f32 * 4.0, 0.0, z as f32 * 4.0 + 0.5], 0.0);
            }
        }
    }
    b.put("energy-core", 1, [0.0, 0.0, -7.5], 0.0);
    b.op(json!({ "op": "add", "object": { "name": "Reactor", "shape": "none", "solid": false, "position": [0, 1.5, -7.5], "size": [4.4, 3, 4.4], "script": "goal", "data": { "needs_all": true, "words": "The reactor runs again!" } } }));
    for (block, v, x, z, yaw) in [
        ("space-dome", 1, -13.5, -8.0, 80.0), ("space-dome", 2, 13.5, -9.5, -80.0), ("space-dome", 3, -7.0, -24.0, 20.0), ("antenna", 1, 9.5, -20.0, -30.0), ("antenna", 2, -19.0, 5.0, 60.0),
        ("console", 1, -3.6, -4.4, 50.0), ("console", 2, 3.6, -4.4, -50.0), ("space-crate", 1, 4.9, 0.8, 10.0), ("space-crate", 2, 6.4, 1.3, -20.0), ("space-crate", 3, 5.6, -0.6, 35.0), ("space-crate", 1, -5.4, 1.4, 15.0),
        ("station-door", 1, 0.0, -17.6, 0.0), ("station-wall", 1, 4.0, -17.6, 0.0), ("station-wall", 2, -4.0, -17.6, 0.0),
    ] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    b.put("space-crate", 2, [5.4, 1.2, 0.5], 40.0);
    b.person(8, [-2.6, 0.0, 2.2], 30.0, "Ivo", &["The reactor stopped an hour ago.", "Bring ten power crystals to it. And enjoy the jumping!"]);
    for (i, p) in [[5.4, 2.7, 0.5], [-13.5, 5.6, -8.0], [13.5, 5.6, -9.5], [0.0, 4.6, -17.6], [-24.0, 0.6, -10.0], [22.0, 0.6, 4.0], [10.0, 0.6, 18.0], [-12.0, 0.6, 16.0], [-7.0, 5.6, -24.0], [24.0, 0.6, -26.0]].into_iter().enumerate() {
        b.live("gem", 1 + i as u32 % 5, p, 0.0, false, "coin", json!({ "kind": "crystal", "color": "#7ae8ff" }));
    }
    let clear = json!([{ "from": [-19, -30], "to": [19, 9] }]);
    let grey = json!({ "tint": "#7d7a76" });
    b.op(json!({ "op": "scatter", "blocks": ["rock"], "from": [-70, -0.1, -70], "to": [70, -0.1, 70], "count": 150, "apart": 4, "clear": clear, "variants": 6, "seed": 6, "scale": [0.4, 1.9], "object": grey }));
    for i in 0..18 {
        let (a, r) = (i as f32 / 18.0 * 6.283, 105.0 + (i * 37 % 40) as f32);
        b.op(json!({ "op": "place", "block": "mountain", "variant": 1 + i % 5, "at": [a.sin() * r, -4.0, a.cos() * r], "yaw": i as f32 * 71.0, "scale": 0.7 + (i % 3) as f32 * 0.2, "object": grey }));
    }
}

fn shrine(b: &mut Build) {
    b.scene("Shrine hill", [0.0, 0.1, 11.0], 0.0, json!({ "kind": "third_person", "height": 1.7, "walk_speed": 2.6, "run_speed": 5.6, "camera_distance": 3.4 }));
    b.op(json!({ "op": "environment", "environment": { "sun_turn": 152.0, "sun_height": 41.0 } }));
    // The player looks like this one.
    b.op(json!({ "op": "place", "block": "anime-heroine", "variant": 1, "at": [0.0, 0.0, 6.4], "yaw": 14.0, "object": { "name": "Heroine", "solid": false } }));
    b.op(json!({ "op": "scene", "player": { "body": 1 } }));
    b.slab("Meadow", "grass", [320.0, 1.0, 320.0], [0.0, -0.53, 0.0]);
    b.slab("Terrace", "grass", [44.0, 2.5, 32.0], [0.0, 0.73, -23.6]);
    for i in 0..7 {
        b.put("stepping-stones", 1 + i % 4, [0.0, 0.0, 22.0 - i as f32 * 4.0], if i % 2 == 0 { 0.0 } else { 180.0 });
    }
    b.put("stone-stairs", 1, [0.0, 0.0, -6.0], 0.0);
    for i in 0..3 {
        b.put("stepping-stones", 1 + i % 4, [0.0, 2.0, -10.4 - i as f32 * 4.0], if i % 2 == 0 { 180.0 } else { 0.0 });
    }
    for i in 0..5 {
        let x = 4.1 + i as f32 * 4.0;
        b.put("terrace-wall", 1 + i % 4, [x, 0.0, -7.7], 0.0);
        b.put("terrace-wall", 1 + (i + 2) % 4, [-x, 0.0, -7.7], 0.0);
    }
    for i in 0..8 {
        b.put("terrace-wall", 1 + i % 4, [22.0, 0.0, -9.9 - i as f32 * 4.0], 90.0);
        b.put("terrace-wall", 1 + (i + 1) % 4, [-22.0, 0.0, -9.9 - i as f32 * 4.0], -90.0);
    }
    b.put("torii", 1, [0.0, 0.0, 0.6], 0.0);
    b.put("torii", 1, [0.0, 2.0, -10.6], 0.0);
    b.put("shrine-hall", 1, [0.0, 2.0, -28.0], 0.0);
    for (i, (x, y, z)) in [(-2.1, 0.0, 13.0), (2.1, 0.0, 13.0), (-2.3, 0.0, 3.4), (2.3, 0.0, 3.4), (-2.6, 0.0, -2.9), (2.6, 0.0, -2.9), (-2.3, 2.0, -14.0), (2.3, 2.0, -14.0), (-3.2, 2.0, -20.6), (3.2, 2.0, -20.6)].into_iter().enumerate() {
        b.put("stone-lantern", 1 + i as u32 % 3, [x, y, z], i as f32 * 60.0);
    }
    for (i, (x, y, z, s)) in [
        (-5.6, 0.0, 4.6, 1.0), (5.9, 0.0, 1.6, 1.08), (-6.4, 0.0, -2.6, 0.95), (6.6, 0.0, 9.6, 1.0), (-6.8, 0.0, 12.4, 1.1), (6.4, 0.0, 17.2, 0.95), (-6.0, 0.0, 20.4, 1.0),
        (-7.2, 2.0, -12.6, 1.05), (7.6, 2.0, -13.2, 1.0), (-10.4, 2.0, -21.0, 1.15), (10.8, 2.0, -20.0, 1.1), (-9.6, 2.0, -32.0, 1.2), (10.0, 2.0, -33.0, 1.2), (-13.6, 0.0, 0.4, 1.1), (13.8, 0.0, 4.4, 1.15), (15.0, 0.0, -4.0, 1.0),
    ].into_iter().enumerate() {
        b.sized("cherry-tree", 1 + i as u32 % 4, [x, y, z], i as f32 * 73.0, s);
    }
    b.put("lantern-string", 1, [-5.0, 2.0, -17.2], 40.0);
    b.put("lantern-string", 2, [5.0, 2.0, -17.2], -40.0);
    for s in [-1.0, 1.0] {
        for i in 0..8 {
            b.put("wooden-railing", 1, [s * (3.4 + i as f32 * 2.0), 2.0, -8.3], 0.0);
        }
    }
    b.put("bench", 1, [-3.2, 0.0, 6.6], 90.0);
    let clear = json!([{ "from": [-1.15, -60], "to": [1.15, 60] }, { "from": [-22.3, -40], "to": [22.3, -7.2] }]);
    let up = json!([{ "from": [-1.3, -60], "to": [1.3, 60] }, { "from": [-6.4, -34], "to": [6.4, -21.6] }]);
    b.op(json!({ "op": "scatter", "blocks": ["soft-grass", "soft-grass", "soft-grass", "soft-grass", "soft-grass", "soft-fern"], "from": [-24, 0, -7], "to": [24, 0, 34], "count": 1100, "apart": 0.75, "clear": clear, "variants": 4, "seed": 5, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["soft-grass"], "from": [-21, 1.97, -38], "to": [21, 1.97, -9], "count": 620, "apart": 0.8, "clear": up, "variants": 4, "seed": 8, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["cherry-tree", "pine-tree", "leafy-tree", "leafy-tree"], "from": [-72, -0.05, -72], "to": [72, -0.05, 72], "count": 90, "apart": 7, "clear": [{ "from": [-25, -42], "to": [25, 26] }], "variants": 3, "seed": 12 }));
    b.op(json!({ "op": "scatter", "blocks": ["rock", "leafy-bush", "leafy-bush"], "from": [-22, 0, -6], "to": [22, 0, 30], "count": 26, "apart": 4, "clear": [{ "from": [-5, -60], "to": [5, 60] }], "variants": 4, "seed": 6 }));
    for i in 0..14 {
        let (a, r) = (i as f32 / 14.0 * 6.283 + 0.2, 98.0 + (i * 37 % 23) as f32);
        b.sized("soft-hill", 1 + i % 4, [a.sin() * r, -1.2, a.cos() * r], i as f32 * 50.0, 1.6 + (i % 3) as f32 * 0.25);
    }
    for i in 0..9 {
        let (a, r) = (i as f32 / 9.0 * 6.283 + 0.12, 245.0 + (i * 31 % 40) as f32);
        b.sized("far-peak", 1 + i % 4, [a.sin() * r, -4.0, a.cos() * r], i as f32 * 77.0, 2.1 + (i % 3) as f32 * 0.4);
    }
    for (variant, at, yaw, who, lines) in [
        (3, [-2.5, 0.0, 7.7], 100.0, "Akari", &["You came! The wind has carried off our charms.", "There are eight of them. Some lie behind the trees, some up by the hall."][..]),
        (2, [1.5, 2.0, -19.4], -15.0, "Kaede", &["Good day, traveller. The blossoms are at their best today.", "Once you have every charm, take the star on the steps of the hall."][..]),
    ] {
        b.live("anime-heroine", variant, at, yaw, false, "talk", json!({ "who": who, "lines": lines }));
    }
    for (i, at) in [[-4.2, 0.6, 1.8], [4.4, 0.6, 5.4], [-8.4, 0.6, 9.0], [8.8, 0.6, -3.2], [-5.0, 2.6, -14.8], [5.4, 2.6, -11.2], [-8.6, 2.6, -26.0], [8.4, 2.6, -28.0]].into_iter().enumerate() {
        b.live("gem", 1 + i as u32 % 4, at, i as f32 * 40.0, false, "coin", json!({}));
    }
    b.live("star", 1, [0.0, 2.9, -21.4], 0.0, false, "goal", json!({ "needs_all": true, "words": "The shrine is whole again. Thank you!" }));
}

fn ruins(b: &mut Build) {
    b.scene("Ember ruins", [0.0, 0.1, 14.0], 0.0, json!({ "kind": "third_person", "height": 1.78, "walk_speed": 2.7, "run_speed": 6.2, "camera_distance": 3.8 }));
    b.op(json!({ "op": "environment", "environment": { "sun_turn": 128.0, "sun_height": 27.0, "grass": 0.9, "grass_height": 0.34, "grass_patches": 0.60, "grass_fine": 0.8, "grass_tip": "#fad8bc", "wetness": 0.33 } }));
    b.op(json!({ "op": "place", "block": "anime-heroine", "variant": 1, "at": [0.0, 0.0, 9.6], "yaw": 14.0, "object": { "name": "Wanderer", "solid": false } }));
    b.op(json!({ "op": "scene", "player": { "body": 1 } }));
    b.op(json!({ "op": "add", "object": { "name": "Earth", "shape": "box", "material": "grass", "tint": "#cc9c78", "size": [620, 1, 620], "position": [0, -0.56, 0], "locked": true } }));
    // The old road and the court behind the gate.
    for i in 0..6 {
        b.put("worn-slabs", 1 + i % 4, [if i % 2 == 0 { 0.2 } else { -0.3 }, -0.02, 18.0 - i as f32 * 4.0], (i % 4) as f32 * 90.0);
    }
    for (i, (x, z)) in [(-2.0, -10.0), (2.0, -10.0), (-6.0, -14.0), (-2.0, -14.0), (2.0, -14.0), (6.0, -14.0), (-6.0, -18.0), (-2.0, -18.0), (2.0, -18.0), (6.0, -18.0), (-2.0, -22.0), (2.0, -22.0), (6.0, -22.0), (-2.0, -26.0), (2.0, -26.0)].into_iter().enumerate() {
        b.put("worn-slabs", 1 + i as u32 * 3 % 4, [x, 0.0, z], (i * 3 % 4) as f32 * 90.0);
    }
    for (i, (x, z, yaw)) in [(4.4, 13.4, 8.0), (-4.6, 16.2, -14.0), (4.0, 7.6, 100.0), (-4.4, 9.0, 24.0), (5.2, 18.8, 40.0), (-4.2, 1.6, 82.0), (5.0, 1.0, -20.0), (9.6, 10.4, 63.0), (-9.4, 12.0, 118.0), (0.6, -1.8, 6.0)].into_iter().enumerate() {
        b.put("strewn-slabs", 1 + i as u32 % 4, [x, 0.0, z], yaw);
    }
    b.put("ruin-arch", 1, [0.0, 0.0, -6.0], 0.0);
    b.put("gothic-arch", 3, [0.0, -0.02, -28.8], 0.0);
    b.put("gothic-arch", 1, [0.0, -0.03, 21.6], 0.0);
    for (v, x, z, yaw) in [
        (4, 6.4, -6.2, 180.0), (3, 18.6, -8.0, -14.0), (4, -11.6, -6.4, 4.0), (1, -18.3, -8.4, 18.0),
        (2, 13.6, -12.6, 84.0), (1, 13.2, -19.0, 92.0), (4, 12.4, -25.2, 98.0), (1, -13.4, -13.0, 96.0), (3, -13.8, -19.4, 88.0), (2, -12.8, -25.8, 80.0),
        (1, -8.6, -31.0, 8.0), (2, 8.2, -31.4, -5.0), (4, -2.4, -33.0, 2.0),
        (3, -7.8, 6.4, 62.0), (1, 8.8, 4.2, -72.0), (3, 9.4, 14.6, -40.0), (4, -10.4, 14.0, 74.0), (3, 19.0, 6.0, 30.0), (1, -20.5, 4.0, -28.0),
    ] {
        b.put("ruin-wall", v, [x, 0.0, z], yaw);
    }
    for (v, x, z, yaw) in [(1, -6.0, -6.1, 0.0), (3, 11.8, -6.7, -6.0), (2, 0.2, -36.6, 0.0)] {
        b.put("ruin-doorway", v, [x, 0.0, z], yaw);
    }
    b.put("ruin-tower", 1, [-20.0, 0.0, -15.0], 70.0);
    b.put("ruin-tower", 2, [18.4, 0.0, -29.0], 200.0);
    b.put("ruin-tower", 3, [-15.0, 0.0, -38.0], 120.0);
    for (i, (x, z)) in [(-4.4, -11.6), (4.4, -11.6), (-4.4, -16.4), (4.4, -16.4), (-4.4, -21.2), (4.4, -21.2), (-3.6, 3.0), (7.6, 13.0)].into_iter().enumerate() {
        b.put("ruin-column", [2, 1, 3, 2, 1, 3, 1, 4][i], [x, 0.0, z], i as f32 * 63.0);
    }
    for (v, x, z, yaw) in [(1, -3.0, -4.3, 12.0), (1, 3.9, -4.6, -10.0), (4, -7.4, 1.6, 40.0), (2, 9.6, -15.0, -80.0), (1, -4.6, 11.8, 30.0)] {
        b.op(json!({ "op": "place", "block": "torn-banner", "variant": v, "at": [x, 0.0, z], "yaw": yaw }));
    }
    for (x, z) in [(-3.0, -8.4), (3.0, -8.4), (-3.4, -27.0), (3.4, -27.0), (5.0, 1.0)] {
        b.op(json!({ "op": "place", "block": "brazier", "variant": 1, "at": [x, 0.0, z], "yaw": 20.0, "object": { "glow": 0.25 } }));
    }
    for (v, x, z, yaw) in [
        (1, 7.4, -4.6, 190.0), (2, -8.6, -4.3, 6.0), (3, -4.9, -5.0, 0.0), (2, 11.8, -14.4, -96.0), (3, 11.7, -18.6, -88.0), (1, -11.4, -14.6, 96.0),
        (3, -11.9, -22.0, 88.0), (2, -7.4, -29.2, 8.0), (1, 6.2, -29.4, -5.0), (2, -6.4, 7.6, -118.0), (3, 7.6, 5.6, 108.0), (1, 12.6, 6.6, 214.0),
    ] {
        b.put("old-wreckage", v, [x, 0.0, z], yaw);
    }
    for (block, v, x, z, yaw) in [("cart", 1, -5.4, 4.0, 118.0), ("crate", 1, 6.0, 1.6, 20.0), ("crate", 2, 6.9, 2.3, 48.0), ("barrel", 1, 5.6, 2.8, 0.0), ("statue", 1, -9.0, -22.0, 60.0), ("statue", 1, 9.4, -22.0, -60.0)] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    for (i, (x, z)) in [(-6.8, -8.6), (7.6, -9.4), (10.8, -23.0), (-10.6, -28.4), (5.6, 6.6), (-11.0, 9.0), (3.8, -30.4)].into_iter().enumerate() {
        b.put("ruin-rubble", 1 + i as u32 % 4, [x, 0.0, z], i as f32 * 50.0);
    }
    for (i, (x, z, s, v)) in [
        (-9.6, -0.6, 1.05, 1), (11.0, 0.4, 1.1, 1), (-10.0, -17.0, 0.9, 2), (9.6, -27.6, 1.0, 1), (-16.0, 9.6, 1.15, 1), (15.6, 11.4, 1.1, 2), (-22.0, -4.0, 1.2, 1), (24.0, -14.0, 1.25, 1),
        (-7.0, 20.0, 1.0, 3), (7.8, 21.0, 1.1, 1), (26.0, 2.0, 1.1, 3), (-27.0, 12.0, 1.2, 1), (1.6, -39.0, 1.3, 1), (-24.0, -27.0, 1.2, 2), (13.0, -40.0, 1.2, 1),
    ].into_iter().enumerate() {
        b.sized("gold-tree", v, [x, 0.0, z], i as f32 * 73.0, s);
    }
    let clear = json!([{ "from": [-1.7, -8], "to": [1.7, 20] }, { "from": [-7.6, -28], "to": [7.6, -8.4] }]);
    b.op(json!({ "op": "scatter", "blocks": ["dry-grass"], "from": [-30, 0, -42], "to": [30, 0, 30], "count": 130, "apart": 3.0, "clear": clear, "variants": 4, "seed": 5, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["dry-grass", "rock", "rock"], "from": [-70, 0, -80], "to": [70, 0, 60], "count": 160, "apart": 5.0, "clear": [{ "from": [-29, -41], "to": [29, 29] }], "variants": 4, "seed": 9, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["gold-tree"], "from": [-88, 0, -88], "to": [88, 0, 88], "count": 44, "apart": 11, "clear": [{ "from": [-30, -44], "to": [30, 30] }], "variants": 4, "seed": 12 }));
    for (v, x, z, s) in [(1, -46.0, -52.0, 1.25), (2, 40.0, -62.0, 1.4), (3, 58.0, -20.0, 1.1), (1, -58.0, 18.0, 1.0)] {
        b.sized("ruin-tower", v, [x, -0.5, z], x * 7.0, s);
    }
    b.sized("far-castle", 1, [-14.0, -1.0, -128.0], 12.0, 1.62);
    b.sized("rock-mesa", 2, [-14.0, -17.0, -130.0], 20.0, 1.45);
    b.op(json!({ "op": "scatter", "blocks": ["loose-slab", "loose-slab", "ruin-rubble"], "from": [-24, 0, -34], "to": [24, 0, 24], "count": 46, "apart": 4.0, "clear": [{ "from": [-2.4, -30], "to": [2.4, 22] }], "variants": 4, "seed": 21 }));
    for i in 0..11 {
        let (a, r) = (i as f32 / 11.0 * 6.283 + 0.25, 128.0 + (i * 37 % 29) as f32);
        // The castle stands free in front of the sky.
        if a.cos() < -0.86 { continue; }
        b.sized("rock-mesa", 1 + i % 4, [a.sin() * r, -3.0, a.cos() * r], i as f32 * 50.0, 1.25 + (i % 3) as f32 * 0.35);
    }
    for i in 0..10 {
        let (a, r) = (i as f32 / 10.0 * 6.283, 265.0 + (i * 31 % 40) as f32);
        if a.cos() < -0.95 { continue; }
        b.sized("rock-mesa", 1 + (i + 2) % 4, [a.sin() * r, -6.0, a.cos() * r], i as f32 * 77.0, 3.2 + (i % 3) as f32 * 0.7);
    }
    for (variant, at, yaw, who, lines) in [
        (3, [-2.7, 0.0, 6.2], 70.0, "Brann", &["You are awake. Good. The last fire is nearly out.", "Eight embers lie among the ruins. Bring them to the court behind the gate."][..]),
        (2, [3.0, 0.0, -12.6], -30.0, "Isolde", &["This hall once held a thousand lights.", "When you carry all the embers, step up to the fire."][..]),
    ] {
        b.live("anime-heroine", variant, at, yaw, false, "talk", json!({ "who": who, "lines": lines }));
    }
    for (i, at) in [[-5.0, 0.6, 8.6], [6.6, 0.6, 7.4], [-7.6, 0.6, -2.6], [8.0, 0.6, -3.0], [-9.4, 0.6, -12.0], [9.8, 0.6, -18.4], [-8.4, 0.6, -25.4], [6.4, 0.6, -26.2]].into_iter().enumerate() {
        b.op(json!({ "op": "place", "block": "ember", "at": at, "yaw": i as f32 * 40.0, "object": { "solid": false, "script": "coin", "glow": 0.30 } }));
    }
    b.op(json!({ "op": "place", "block": "campfire", "at": [0.0, 0.05, -24.0], "object": { "solid": false, "glow": 0.25, "script": "goal", "data": { "needs_all": true, "words": "The last fire burns again." } } }));
}

const VALLEY_VIEW: ([f32; 3], [f32; 3]) = ([26.0, 40.0, 150.0], [0.0, 12.0, 0.0]);

/// Shows what the land can do: a ready shape, places made level, roads, woods by the kind of ground, and a world that is
/// only awake around the player. Nothing says how high it stands, as everything stands on the land.
fn valley(b: &mut Build) {
    b.op(json!({ "op": "scene", "clear": true, "name": "Wild valley", "scripts": ["rules"], "load_distance": 320.0,
        "player": { "kind": "third_person", "walk_speed": 3.2, "run_speed": 8.5, "jump_height": 1.4, "camera_distance": 5.0 } }));
    b.op(json!({ "op": "environment", "environment": { "grass": 0.5, "grass_height": 0.35, "flowers": 0.3 } }));
    b.op(json!({ "op": "land", "do": "make", "shape": "valley", "size": 1024, "seed": 1 }));
    // The camp, and the places to find: where, how large, and the gem that waits there.
    let places: [(&str, f32, f32, f32); 8] = [
        ("tower", 120.0, -60.0, 15.0), ("shrine", -130.0, -40.0, 16.0), ("windmill", 70.0, 95.0, 13.0), ("stones", -75.0, 110.0, 14.0),
        ("cabin", 150.0, 50.0, 13.0), ("crystals", -35.0, -130.0, 12.0), ("wreck", 45.0, -150.0, 12.0), ("grove", -160.0, 60.0, 13.0),
    ];
    for (x, z, r) in places.iter().map(|p| (p.1, p.2, p.3)).chain([(0.0, 0.0, 22.0), (0.0, -62.0, 11.0)]) {
        b.op(json!({ "op": "land", "do": "flatten", "at": [x, z], "radius": r * 1.9, "soft": 0.55 }));
    }
    // The beacon stands on a mound of its own, so that it is seen from everywhere.
    b.op(json!({ "op": "land", "do": "raise", "at": [0, -62], "radius": 34, "amount": 9, "soft": 0.85 }));
    b.op(json!({ "op": "land", "do": "flatten", "at": [0, -62], "radius": 9, "soft": 0.4 }));
    for way in [
        json!([[0, 22], [-4, 0], [6, -26], [0, -52]]),
        json!([[-4, 0], [40, -14], [82, -30], [115, -57]]),
        json!([[-4, 0], [-44, 6], [-88, -20], [-127, -39]]),
        json!([[0, 22], [26, 52], [67, 92]]),
        json!([[0, 22], [-28, 62], [-74, 109]]),
        json!([[82, -30], [112, 8], [148, 49]]),
        json!([[-88, -20], [-118, 18], [-158, 59]]),
        json!([[6, -26], [-26, -62], [-35, -128]]),
        json!([[-34, -118], [4, -146], [43, -149]]),
    ] {
        b.op(json!({ "op": "land", "do": "road", "along": way, "width": 3.4 }));
    }
    b.op(json!({ "op": "land", "do": "paint", "at": [0, 4], "radius": 11, "layer": "earth", "soft": 0.5 }));
    b.op(json!({ "op": "scene", "spawn": [0, 12], "spawn_yaw": 0.0 }));

    let mut put = |block: &str, variant: u32, x: f32, z: f32, yaw: f32, scale: f32| {
        b.op(json!({ "op": "place", "block": block, "variant": variant, "at": [x, z], "yaw": yaw, "scale": scale }));
    };
    for (block, v, x, z, yaw, size) in [
        // The camp.
        ("campfire", 1, -2.0, 3.0, 0.0, 1.0), ("log", 1, -5.0, 3.6, 80.0, 1.0), ("log", 2, -1.6, -0.4, 10.0, 1.0), ("cart", 1, 6.5, 2.0, -40.0, 1.0),
        ("crate", 1, 5.0, 5.2, 20.0, 1.0), ("barrel", 1, 6.3, 5.0, 0.0, 1.0), ("signpost", 1, 2.6, 8.0, 10.0, 1.0), ("market-stall", 2, -9.0, 8.0, 120.0, 1.0),
        // An old tower with what is left of its walls.
        ("ruin-tower", 1, 124.0, -66.0, 20.0, 1.0), ("ruin-wall", 1, 113.0, -66.0, 90.0, 1.0), ("ruin-arch", 1, 117.0, -52.0, -35.0, 1.0), ("ruin-rubble", 2, 126.0, -54.0, 60.0, 1.0),
        // A shrine under cherry trees.
        ("torii", 1, -118.0, -38.0, -80.0, 1.0), ("shrine-hall", 1, -138.0, -41.0, 100.0, 1.0), ("stone-lantern", 1, -124.0, -34.0, 0.0, 1.0), ("stone-lantern", 1, -125.0, -42.5, 0.0, 1.0),
        ("cherry-tree", 1, -132.0, -28.0, 0.0, 1.0), ("cherry-tree", 2, -130.0, -53.0, 90.0, 1.0),
        ("windmill", 1, 76.0, 100.0, -140.0, 1.0), ("fence", 1, 66.0, 105.0, 30.0, 1.0), ("fence", 2, 62.0, 102.5, 30.0, 1.0),
        ("stone-cottage", 2, 156.0, 54.0, -130.0, 1.0), ("well", 1, 147.0, 57.0, 0.0, 1.0), ("garden-wall", 1, 150.0, 41.0, 20.0, 1.0),
        ("crystals", 1, -38.0, -135.0, 0.0, 1.8), ("crystals", 2, -29.0, -134.0, 70.0, 1.3), ("crystals", 3, -42.0, -127.0, 140.0, 1.2),
        ("old-wreckage", 1, 48.0, -155.0, 40.0, 1.0), ("torn-banner", 1, 42.0, -144.0, 0.0, 1.0),
        ("gold-tree", 1, -164.0, 64.0, 0.0, 1.3), ("gold-tree", 2, -154.0, 70.0, 120.0, 1.0), ("bench", 1, -158.0, 56.0, 30.0, 1.0),
        ("brazier", 1, -3.4, -58.0, 0.0, 1.0), ("brazier", 1, 3.4, -58.0, 0.0, 1.0),
    ] {
        put(block, v, x, z, yaw, size);
    }
    // A ring of standing stones.
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU;
        put("ruin-column", 1 + i % 3, -75.0 + a.sin() * 8.0, 110.0 + a.cos() * 8.0, i as f32 * 40.0, 0.8);
    }
    for (i, (_, x, z, _)) in places.iter().enumerate() {
        b.op(json!({ "op": "place", "block": "gem", "variant": 1 + i % 3, "at": [x, z], "above": 0.6, "yaw": i as f32 * 40.0, "object": { "solid": false, "script": "coin", "data": { "kind": "gem", "color": "#8fd8ff" } } }));
        // The place that was reached last is where the player comes back, and the game is saved there.
        b.op(json!({ "op": "place", "block": "goal-flag", "at": [x * 0.965, z * 0.965], "object": { "solid": false, "script": "checkpoint", "data": { "saves": true } } }));
    }
    let clear: Vec<Value> = places.iter().map(|p| (p.1, p.2, p.3)).chain([(0.0, 0.0, 17.0), (0.0, -62.0, 11.0)]).map(|(x, z, r)| json!({ "from": [x - r, z - r], "to": [x + r, z + r] })).collect();
    // Woods on grass, so the roads stay free, and stones everywhere.
    b.op(json!({ "op": "scatter", "blocks": ["oak-tree", "birch-tree", "oak-tree", "pine-tree"], "from": [-210, -200], "to": [210, 200], "count": 700, "apart": 9, "on": "grass", "steepest": 30, "clear": clear, "variants": 3, "seed": 5 }));
    b.op(json!({ "op": "scatter", "blocks": ["pine-tree"], "from": [-420, -420], "to": [420, 420], "count": 900, "apart": 11, "on": "grass", "steepest": 36, "scale": [0.9, 1.5], "clear": [{ "from": [-190, -180], "to": [190, 180] }], "variants": 3, "seed": 8 }));
    b.op(json!({ "op": "scatter", "blocks": ["bush", "fern", "flowers"], "from": [-180, -170], "to": [180, 170], "count": 700, "apart": 3, "on": "grass", "clear": clear, "variants": 3, "seed": 6, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["rock"], "from": [-260, -260], "to": [260, 260], "count": 220, "apart": 12, "on": ["grass", "rock"], "scale": [0.7, 2.2], "clear": clear, "variants": 4, "seed": 7 }));
    for (v, x, z, yaw, who, lines) in [
        (3, 1.6, 4.6, 10.0, "Mira", json!(["Welcome to the valley! Eight gems are hidden at its old places.", "Every road ends at one of them. Bring them all to the beacon north of here."])),
        (2, 145.0, 47.0, 20.0, "Tomas", json!(["Few people come this far.", "From the tower you can see half the valley."])),
        (6, 66.0, 92.0, 40.0, "Ada", json!(["The wind is good today.", "Somebody saw a light between the golden trees in the west."])),
    ] {
        b.op(json!({ "op": "place", "block": "person", "variant": v, "at": [x, z], "yaw": yaw, "object": { "solid": true, "script": "talk", "data": { "who": who, "lines": lines } } }));
    }
    b.op(json!({ "op": "place", "block": "campfire", "at": [0, -62], "scale": 1.8, "object": { "solid": false, "script": "goal", "data": { "needs_all": true, "words": "The beacon shines over the whole valley." } } }));
}

fn keep(b: &mut Build) {
    b.scene("Raider keep", [0.0, 0.1, 25.0], 0.0, json!({ "kind": "third_person", "height": 1.78, "walk_speed": 2.7, "run_speed": 6.2, "camera_distance": 4.2 }));
    b.op(json!({ "op": "environment", "environment": { "sun_turn": 140.0, "sun_height": 34.0, "grass": 0.7, "grass_height": 0.26, "grass_patches": 0.65, "grass_tip": "#f2dcb4" } }));
    b.op(json!({ "op": "place", "block": "anime-heroine", "variant": 1, "at": [0.0, 0.0, 25.0], "yaw": 180.0, "object": { "name": "Wanderer", "solid": false } }));
    b.op(json!({ "op": "scene", "player": { "body": 1 } }));
    b.op(json!({ "op": "add", "object": { "name": "How the player fights", "shape": "none", "solid": false, "position": [0, 3, 25], "script": "hero", "data": { "hearts": 5 } } }));
    b.op(json!({ "op": "add", "object": { "name": "Earth", "shape": "box", "material": "grass", "tint": "#b8a478", "size": [620, 1, 620], "position": [0, -0.56, 0], "locked": true } }));
    for i in 0..4 {
        b.put("worn-slabs", 1 + i % 4, [if i % 2 == 0 { 0.2 } else { -0.3 }, -0.02, 26.0 - i as f32 * 4.0], i as f32 * 90.0);
    }
    for (i, (x, z)) in (0..7).flat_map(|x| (0..5).map(move |z| (x, z))).enumerate() {
        // Some have gone, and grass grows in their place.
        if i * 7 % 11 > 2 {
            b.put("worn-slabs", 1 + (i * 3 % 4) as u32, [x as f32 * 4.0 - 12.0, 0.0, 8.0 - z as f32 * 4.0 - if z > 3 { 6.0 } else { 0.0 }], (i % 4) as f32 * 90.0);
        }
    }

    // The outer walls. The one on the left has fallen in one place: a second way in.
    b.put("ruin-arch", 1, [0.0, 0.0, 12.0], 0.0);
    for i in 0..3 {
        for side in [-1.0, 1.0] {
            b.put("town-wall", 1 + i, [side * (6.2 + i as f32 * 6.0), 0.0, 12.0], 0.0);
        }
    }
    for i in 0..7 {
        let z = 9.0 - i as f32 * 6.0;
        if i != 2 {
            b.put("town-wall", 1 + i % 3, [-21.0, 0.0, z], 90.0);
        }
        b.put("town-wall", 1 + (i + 1) % 3, [21.0, 0.0, z], -90.0);
        b.put("town-wall", 1 + (i + 2) % 3, [i as f32 * 6.0 - 18.0, 0.0, -30.0], 0.0);
    }
    b.put("ruin-rubble", 2, [-22.6, 0.0, -0.6], 70.0);
    for (v, x, z, yaw) in [(1, -22.5, 14.0, 40.0), (2, 22.5, 14.0, 200.0), (3, -22.5, -31.5, 120.0), (1, 22.5, -31.5, 300.0)] {
        b.put("ruin-tower", v, [x, 0.0, z], yaw);
    }

    // The wall between the two courts, with a gate on the right and a gap on the far left.
    for (v, x) in [(1, -12.6), (4, -6.6), (2, -0.6), (1, 14.6)] {
        b.put("ruin-wall", v, [x, 0.0, -12.0], 0.0);
    }
    b.put("ruin-arch", 2, [7.0, 0.0, -12.0], 0.0);

    // Things to hide behind.
    for (block, v, x, z, yaw) in [
        ("cart", 1, -5.2, 3.4, 100.0), ("goods", 1, 5.6, 1.6, 20.0), ("goods", 2, -11.0, -5.6, 80.0), ("crate", 1, 11.6, -6.6, 12.0), ("crate", 2, 12.5, -6.2, 40.0), ("crate", 3, 12.0, -7.5, 5.0),
        ("barrel", 1, 4.6, 6.8, 0.0), ("barrel", 2, 5.4, 7.3, 50.0), ("goods", 3, 13.0, 4.6, 140.0), ("statue", 1, 0.0, -3.0, 0.0),
        ("goods", 1, 3.0, -19.0, 60.0), ("cart", 2, -7.6, -18.0, 30.0), ("crate", 1, 11.4, -21.4, 30.0), ("crate", 2, 12.3, -21.0, 70.0), ("barrel", 1, -13.2, -23.4, 0.0), ("goods", 2, -14.4, -24.6, 10.0),
    ] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    for (i, (x, z)) in [(-9.0, 5.0), (9.4, -2.4), (-15.0, -8.0), (-3.6, -24.0), (3.6, -24.0), (-3.6, -18.4), (15.4, -16.6)].into_iter().enumerate() {
        b.put("ruin-column", [2, 1, 3, 2, 2, 3, 1][i], [x, 0.0, z], i as f32 * 63.0);
    }
    for (x, z) in [(-2.9, 9.6), (2.9, 9.6), (4.4, -14.2), (9.6, -14.2), (-2.6, -27.6), (2.6, -27.6)] {
        b.op(json!({ "op": "place", "block": "brazier", "variant": 1, "at": [x, 0.0, z], "yaw": 20.0, "object": { "glow": 0.3 } }));
    }
    for (v, x, z, yaw) in [(1, -4.4, 13.0, 8.0), (1, 4.4, 13.0, -8.0), (2, 3.4, -10.6, 0.0), (1, 0.0, -28.4, 0.0)] {
        b.op(json!({ "op": "place", "block": "torn-banner", "variant": v, "at": [x, 0.0, z], "yaw": yaw, "object": { "solid": false } }));
    }

    // Those who hold it. Each sees one or two others, and calls them.
    for (kind, at, yaw, more) in [
        ("fighter", [-9.0, 0.0, 7.6], 90.0, json!({ "patrol": [[-9, 0, 7.6], [9, 0, 7.6], [9, 0, 2.8], [-7.4, 0, 1.2]] })),
        ("scout", [-14.0, 0.0, -1.0], -90.0, json!({ "roams": 4 })),
        ("fighter", [8.6, 0.0, -8.6], 0.0, json!({})),
        ("caster", [14.6, 0.0, -8.0], -20.0, json!({})),
        ("scout", [13.0, 0.0, -17.6], 60.0, json!({ "patrol": [[13, 0, -17.6], [-10, 0, -15.6], [-10, 0, -26], [13, 0, -26]] })),
        ("caster", [-15.0, 0.0, -26.6], 40.0, json!({})),
        ("fighter", [-5.6, 0.0, -21.0], 20.0, json!({})),
        ("brute", [0.0, 0.0, -21.6], 10.0, json!({ "skill": 0.6 })),
    ] {
        let mut op = json!({ "op": "enemy", "kind": kind, "at": at, "yaw": yaw, "skill": 0.4, "prepare": false });
        op.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
        b.op(op);
    }
    b.op(json!({ "op": "enemy", "block": "anime-heroine", "variant": 2, "name": "Isolde", "at": [2.0, 0.0, 23.0], "yaw": 180.0, "team": "player", "health": 260, "damage": 12, "prepare": false }));
    for at in [[-17.6, 0.5, 9.0], [17.6, 0.5, -3.0], [-17.4, 0.5, -15.4]] {
        b.live("heart", 1, at, 0.0, false, "heart", json!({}));
    }
    b.op(json!({ "op": "place", "block": "campfire", "at": [0.0, 0.05, -25.4], "object": { "solid": false, "glow": 0.25, "script": "goal", "data": { "needs_all": true, "words": "The keep is free again." } } }));

    let clear = json!([{ "from": [-24, -34], "to": [24, 15] }, { "from": [-2.4, 15], "to": [2.4, 30] }]);
    b.op(json!({ "op": "scatter", "blocks": ["dry-grass", "dry-grass", "rock"], "from": [-60, 0, -70], "to": [60, 0, 50], "count": 150, "apart": 4.0, "clear": clear, "variants": 4, "seed": 5, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["gold-tree"], "from": [-80, 0, -85], "to": [80, 0, 70], "count": 46, "apart": 9, "clear": [{ "from": [-28, -38], "to": [28, 30] }], "variants": 4, "seed": 12 }));
    for i in 0..11 {
        let (a, r) = (i as f32 / 11.0 * 6.283 + 0.25, 128.0 + (i * 37 % 29) as f32);
        b.sized("rock-mesa", 1 + i % 4, [a.sin() * r, -3.0, a.cos() * r], i as f32 * 50.0, 1.2 + (i % 3) as f32 * 0.3);
    }
}

fn town(b: &mut Build) {
    b.scene("Target town", [0.0, 0.1, 15.0], 0.0, json!({ "kind": "first_person", "walk_speed": 5.4, "run_speed": 7.4 }));
    b.op(json!({ "op": "environment", "environment": { "sun_turn": 196.0, "sun_height": 44.0, "texture_detail": 0.8, "weathering": 0.45 } }));
    b.op(json!({ "op": "add", "object": { "name": "Ground", "shape": "box", "material": "flagstone", "tint": "#c6b698", "size": [60, 1, 76], "position": [0, -0.5, -10], "locked": true } }));
    b.slab("Country", "grass", [420.0, 1.0, 420.0], [0.0, -0.56, 0.0]);
    b.op(json!({ "op": "weapons", "list": ["rifle", { "name": "smg", "finish": 4 }, { "name": "marksman-rifle", "finish": 2 }, { "name": "heavy-pistol", "finish": 2 }, "knife"] }));

    // The yard where one begins: a roof over a low counter, and targets that stand up again.
    for x in [-6.0, 6.0] {
        b.put("tac-low-wall", 1, [x, 0.0, 12.0], 0.0);
    }
    for (i, z) in [12.0, 16.0].into_iter().enumerate() {
        b.put(["tac-shutter", "tac-wall"][i], 1, [-12.0, 0.0, z], 90.0);
        b.put(["tac-wall", "tac-window"][i], 2, [12.0, 0.0, z], -90.0);
    }
    for i in 0..6 {
        b.put(if i == 2 { "tac-doorway" } else { "tac-wall" }, 1, [i as f32 * 4.0 - 10.0, 0.0, 18.2], 180.0);
    }
    b.put("tac-canopy", 1, [-11.8, 0.0, 15.0], 90.0);
    for (v, x) in [(1, -9.6), (2, 9.6)] {
        b.put("tac-planter", v, [x, 0.0, 12.2], 0.0);
    }
    for (i, (x, z)) in [(-7.4, 5.0), (-5.4, 4.0)].into_iter().enumerate() {
        b.live(["tac-target", "tac-target-round"][i], 2, [x, 0.0, z], 0.0, true, "target", json!({ "again": 2.0 }));
    }
    // The crew. Talk to them for a hint.
    for (who, at, yaw, lines) in [
        ("trooper", [-3.1, 0.0, 10.6], 20.0, ["Left button fires, right button aims, R loads.", "Aim before you fire. Running makes every weapon wild."]),
        ("medic", [3.3, 0.0, 10.2], -24.0, ["Number keys change your weapon, or Q for the next one.", "Every target in the town counts. Look up, too."]),
        ("engineer", [7.6, 0.0, 9.4], -50.0, ["The ones on rails never stand still.", "I set the clock. Show me what you can do!"]),
    ] {
        b.live(&format!("character/crew-{who}"), 1, at, yaw, true, "talk", json!({ "who": who[..1].to_uppercase() + &who[1..], "lines": lines }));
    }

    // Two rows of fronts, and houses that look over them.
    for (i, block) in ["tac-wall", "tac-window", "tac-doorway", "tac-wall", "tac-window", "tac-shutter", "tac-wall", "tac-window"].into_iter().enumerate() {
        let z = 8.0 - i as f32 * 4.0;
        b.put(block, 1 + i as u32 / 3, [-12.0, 0.0, z], 90.0);
        b.put(["tac-window", "tac-wall", "tac-shutter", "tac-window", "tac-wall", "tac-doorway", "tac-window", "tac-wall"][i], 2 + i as u32 / 4, [12.0, 0.0, z], -90.0);
    }
    for i in 0..6 {
        let x = -10.0 + i as f32 * 4.0;
        b.put(if i % 2 == 0 { "tac-wall" } else { "tac-window" }, 3, [x, 0.0, -38.0], 0.0);
    }
    for (v, x, z, yaw) in [(1, -19.0, 2.0, 90.0), (3, -19.5, -12.0, 90.0), (2, 19.0, -2.0, -90.0), (4, 19.5, -16.0, -90.0), (2, -6.0, -45.0, 0.0), (1, 5.0, -45.5, 0.0)] {
        b.put("tac-house", v, [x, 0.0, z], yaw);
    }
    for (x, z) in [(-12.0, 18.2), (12.0, 18.2), (-12.0, -22.0), (12.0, -22.0), (-12.0, -38.0), (12.0, -38.0)] {
        b.put("tac-corner", 3, [x, 0.0, z], 0.0);
    }
    for (i, z) in [-26.0f32, -30.0, -34.0, -38.0].into_iter().enumerate() {
        b.put("tac-wall", 3, [-12.0, 0.0, z + 2.0], 90.0);
        b.put("tac-wall", 1 + i as u32 % 2, [12.0, 0.0, z + 2.0], -90.0);
    }
    // A gate across the middle parts the street from the far square.
    b.put("tac-wall", 1, [-10.0, 0.0, -20.0], 0.0);
    b.put("tac-wall", 1, [-6.0, 0.0, -20.0], 0.0);
    for x in [-3.0, 3.0] {
        b.put("tac-wall-half", 1, [x, 0.0, -20.0], 0.0);
    }
    b.put("tac-gateway", 1, [0.0, 0.0, -20.0], 0.0);
    b.put("tac-wall", 1, [6.0, 0.0, -20.0], 0.0);
    b.put("tac-wall", 1, [10.0, 0.0, -20.0], 0.0);

    // Higher ground on the right, reached by stairs and a ramp.
    for at in [[9.6, 0.0, -6.0], [9.6, 1.0, -6.0], [9.6, 0.0, -10.0]] {
        b.put("tac-platform", 2, at, 0.0);
    }
    b.put("tac-stairs", 2, [9.6, 0.0, -2.0], 0.0);
    b.put("tac-ramp", 2, [9.6, 0.0, -14.0], 180.0);
    b.put("tac-railing", 2, [7.7, 2.0, -6.0], 90.0);

    for (block, v, x, z, yaw) in [
        ("tac-crate-stack", 1, -7.6, -3.6, 12.0), ("tac-crate-large", 2, 1.8, -5.4, -14.0), ("tac-crate", 3, 3.4, -4.6, 30.0), ("tac-barrel", 1, -2.9, 1.6, 0.0), ("tac-barrel", 4, -2.2, 1.0, 60.0),
        ("tac-barrier", 1, -2.4, -10.2, 12.0), ("tac-barrier", 2, 3.6, -13.4, -8.0), ("tac-generator", 4, -10.0, -13.8, 90.0), ("tac-reel", 1, -7.4, -15.8, 0.0), ("tac-case", 2, 5.8, 1.4, 24.0),
        ("tac-case", 1, -9.8, -7.6, 80.0), ("tac-low-wall", 3, 0.0, -29.0, 0.0), ("tac-crate-large", 1, -6.4, -27.0, 20.0), ("tac-crate-stack", 2, 5.4, 6.4, 200.0), ("tac-planter", 3, -4.6, 7.4, 90.0), ("tac-low-wall", 2, 0.6, -0.4, 0.0), ("tac-reel", 2, 10.3, 7.6, 0.0), ("tac-crate", 1, -10.4, 2.6, 40.0), ("tac-column", 2, -4.6, -7.6, 0.0), ("tac-barrel", 2, 6.0, -25.0, 0.0), ("tac-column", 1, -5.0, -33.0, 0.0), ("tac-column", 1, 5.0, -33.0, 0.0),
    ] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    for (block, v, at, yaw) in [
        ("tac-sign", 1, [-5.6, 2.9, -19.78], 0.0), ("tac-lamp", 1, [-3.4, 3.0, -19.78], 0.0), ("tac-lamp", 1, [3.4, 3.0, -19.78], 0.0), ("tac-cooler", 1, [-11.78, 2.6, 8.0], 90.0), ("tac-pipes", 2, [-11.78, 0.0, -4.0], 90.0),
        ("tac-sign", 2, [11.78, 2.9, 4.0], -90.0), ("tac-balcony", 1, [-11.8, 2.9, -8.0], 90.0),
    ] {
        b.op(json!({ "op": "place", "block": block, "variant": v, "at": at, "yaw": yaw, "object": { "solid": block == "tac-balcony" } }));
    }

    // What counts: on the ground, up high, half hidden, and on the move.
    for (round, at, yaw, more) in [
        (false, [0.4, 0.0, -2.2], 0.0, json!({})), (false, [-10.0, 0.0, -1.0], 30.0, json!({})), (true, [9.6, 2.0, -6.4], -20.0, json!({})), (false, [9.0, 1.0, -10.8], -14.0, json!({})),
        (false, [-10.7, 2.9, -8.0], 50.0, json!({})), (true, [1.8, 2.0, -5.4], 0.0, json!({})), (false, [-5.0, 0.0, -12.6], 10.0, json!({ "slide": [4.6, 0, 0], "pace": 2.6 })), (true, [5.8, 0.0, -16.6], -8.0, json!({})),
        (false, [-3.0, 0.0, -25.0], 0.0, json!({ "slide": [6.0, 0, 0], "pace": 2.2 })), (true, [-9.6, 0.0, -30.0], 30.0, json!({})), (false, [9.4, 0.0, -28.6], -30.0, json!({})), (false, [0.0, 0.0, -35.6], 0.0, json!({ "health": 90 })),
    ] {
        b.live(if round { "tac-target-round" } else { "tac-target" }, 1, at, yaw, true, "target", more);
    }
    b.op(json!({ "op": "place", "block": "tac-site", "variant": 1, "at": [0.0, 0.0, -32.0], "object": { "solid": false } }));
    b.op(json!({ "op": "add", "object": { "name": "Finish", "shape": "none", "solid": false, "position": [0, 1.2, -32.0], "size": [4, 2.4, 4], "script": "goal", "data": { "needs_all": true, "words": "The town is clear!" } } }));
    b.horizon(120.0, -1.2);
}

/// From the defenders in the north, up on the hill, to the attackers in the south. The goal A is on a terrace above everything, B in a yard below,
/// with a sunken square between them under a gallery, a lane along the west and a canal along the east. What the letters mean stands in `plan.rs`.
const TERRACOTTA: [&str; 30] = [
    "################################",
    "############TTTTTTTT############",
    "############TTTTTTTTD..#########",
    "####...x.X.D........#....x.#####",
    "####..###..###D##########...####",
    "####vv###..###..##########^^####",
    "##......#..#..sx......###.....##",
    "#...b...#..D......b...###..p..##",
    "#.......#..###^^o....####......#",
    "#.x..o.<...###....X..####x..b.##",
    "#..AAAb##^^###.x.....####.BBB.s#",
    "#x.AAA.##..==G....X..G==s.BBB..#",
    "###..l.#######..b..X.###..so..##",
    "#####^^#######.....p.####....x##",
    "####...#########X..#######..X###",
    "####x..#########..########^^####",
    "####...<..D..##..#########X..###",
    "####.x#####.x##...#######..x.###",
    "####D######...D...x####....#####",
    "####..#########....D..<...r#####",
    "####.l##########.X######G#######",
    "####..#########...######..b#####",
    "####...####.....X#######...#####",
    "####^^#####.b....########..#####",
    "####...x.D..#####..#####..c#####",
    "#####..####.####...G==<...######",
    "###########........#############",
    "###########SSSSSSSS#############",
    "###########SSSSSSSS#############",
    "################################",
];
const TERRACOTTA_HEIGHTS: [&str; 30] = [
    "00000000000000000000000000000000",
    "00000000000033333333000000000000",
    "00000000000033333333333000000000",
    "00003333333333333333033333300000",
    "00003300033000300000000003330000",
    "00003300033000330000000000110000",
    "00444444033033333333330001111100",
    "04444444033333333333330001111100",
    "04444444033000111111100001111110",
    "04444443333000111111100001111100",
    "04444440011000111111100001111110",
    "04444440011111111111111111111110",
    "00044440000000111111100011111100",
    "00000220000000111111100001111100",
    "00002220000000001110000000111000",
    "00002220000000001100000000000000",
    "00002221111110011000000000000000",
    "00002200000110011100000000000000",
    "00002000000111111110000000000000",
    "00002200000000011111110000000000",
    "00002200000000001100000000000000",
    "00002200000000011100000000000000",
    "00002220000111111000000000000000",
    "00001100000111111000000000000000",
    "00001111111100000110000000000000",
    "00000110000100001111110000000000",
    "00000000000111111110000000000000",
    "00000000000111111110000000000000",
    "00000000000111111110000000000000",
    "00000000000000000000000000000000",
];

fn terracotta(b: &mut Build) {
    b.scene("Terracotta", [-2.0, 1.1, 54.0], 0.0, json!({ "kind": "first_person", "walk_speed": 5.4, "run_speed": 6.75 }));
    b.op(json!({ "op": "environment", "environment": { "sun_turn": 214.0, "sun_height": 47.0, "texture_detail": 0.8, "weathering": 0.4 } }));
    b.slab("Country", "grass", [460.0, 1.0, 460.0], [0.0, -0.56, 0.0]);
    b.op(json!({ "op": "plan", "rows": TERRACOTTA, "heights": TERRACOTTA_HEIGHTS, "colours": [1, 2, 3], "seed": 4 }));
    b.op(json!({ "op": "weapons", "list": ["rifle", { "name": "smg", "finish": 4 }, { "name": "marksman-rifle", "finish": 2 }, { "name": "heavy-pistol", "finish": 2 }, "knife"] }));
    b.op(json!({ "op": "scene", "shooter": { "mode": "rounds" } }));
    b.horizon(175.0, -1.2);
}

fn blank(b: &mut Build) {
    b.scene("New game", [0.0, 0.1, 4.0], 0.0, json!({ "kind": "third_person" }));
    b.slab("Meadow", "grass", [320.0, 1.0, 320.0], [0.0, -0.5, 0.0]);
    b.op(json!({ "op": "scatter", "blocks": ["grass", "grass", "flowers"], "from": [-40, 0, -40], "to": [40, 0, 40], "count": 500, "apart": 1.2, "variants": 3, "object": { "solid": false } }));
    b.op(json!({ "op": "scatter", "blocks": ["oak-tree", "birch-tree", "pine-tree"], "from": [-75, 0, -75], "to": [75, 0, 75], "count": 70, "apart": 7, "clear": [{ "from": [-25, -25], "to": [25, 25] }], "variants": 3 }));
    b.horizon(95.0, -1.2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Play;
    use crate::player::Input;
    use std::path::Path;
    use std::rc::Rc;

    fn made(s: &Starter) -> (Scene, Rc<Library>) {
        let (mut scene, mut library) = (Scene::default(), Library::default());
        for op in s.ops(None).iter().filter(|o| o["op"] != "environment") {
            for m in crate::doc::models_of(op) {
                library.need(Path::new("none"), &m).unwrap();
            }
            crate::doc::apply(&mut scene, op, &library).unwrap_or_else(|e| panic!("{}: {e} in {op}", s.name));
        }
        scene.check().unwrap();
        (scene, Rc::new(library))
    }

    /// Every starter game builds, its scripts run without mistakes, and the player stands on something.
    #[test]
    fn all_can_be_played() {
        for s in ALL {
            let (scene, library) = made(s);
            let mut p = Play::new(&scene, library, Path::new("no-scripts"));
            // Long enough to land again where there is little gravity.
            for i in 0..480 {
                p.update(1.0 / 120.0, Input { jump: i == 150, ..Default::default() });
            }
            let g = p.game();
            assert_eq!(g.log.errors, 0, "{}: {:?}", s.name, g.log.lines);
            // Seen from above somebody else is the body, and there is nobody to stand here.
            if let Some(o) = scene.player.body.filter(|_| scene.player.kind == crate::scene::PlayerKind::None) {
                let at = glam::Vec3::from(scene.get(o).unwrap().position).distance(glam::Vec3::from(scene.spawn));
                assert!(at < 4.0, "{}: {at} m from the start", s.name);
                continue;
            }
            assert!(g.player.grounded(), "{}: the player is at {:?}", s.name, g.player.feet());
            assert!((g.player.feet() - glam::Vec3::from(scene.spawn)).length() < 0.6, "{}: {:?}", s.name, g.player.feet());
        }
    }

    #[test]
    fn the_help_names_every_starter() {
        for s in ALL {
            assert!(crate::HELP.contains(s.name), "{} is missing in --help", s.name);
        }
        for s in ALL.iter().chain(roblox::ALL) {
            assert!(crate::look::built_in().iter().any(|l| l.name == s.style), "{}: there is no style {}", s.name, s.style);
        }
    }

    fn wait(p: &mut Play, seconds: f32, input: Input) {
        for _ in 0..(seconds * 120.0) as usize {
            p.update(1.0 / 120.0, input);
        }
    }

    /// What figures cost where nobody does anything special: `cargo test --profile fast -p railshot figures_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn figures_cost() {
        for name in ["raider-keep", "ember-ruins"] {
            let (scene, library) = made(ALL.iter().find(|s| s.name == name).unwrap());
            let mut p = Play::new(&scene, library, Path::new("no-scripts"));
            wait(&mut p, 2.0, Input::default());
            let who: Vec<u32> = p.game().world.figures(1.0).keys().copied().collect();
            let mut seen = std::collections::BTreeSet::new();
            for o in scene.objects.iter().filter(|o| who.contains(&o.id)) {
                let m = o.model.as_deref().unwrap();
                if let Some(r) = scene_rig(&p, m).filter(|_| seen.insert(m.to_string())) {
                    println!("  {m}: {} animations, reach {:.2}, {} bones", r.clips.len(), r.reach, r.bones.len());
                }
            }
            let body = (glam::Vec3::ZERO, glam::Quat::IDENTITY);
            let (mut steps, mut poses) = (vec![], vec![]);
            for _ in 0..1200 {
                wait(&mut p, 1.01 / 120.0, Input::default());
                let mut g = p.game_mut();
                let t = std::time::Instant::now();
                g.world.animate((glam::Vec3::ZERO, true, Default::default(), 0.0, Default::default()), body, glam::Vec3::Y);
                steps.push(t.elapsed().as_secs_f64() * 1e6);
                let t = std::time::Instant::now();
                std::hint::black_box(g.world.figures(0.5));
                poses.push(t.elapsed().as_secs_f64() * 1e6);
            }
            steps.sort_by(f64::total_cmp);
            poses.sort_by(f64::total_cmp);
            println!("{name}, {} figures: a step {:.1} µs, a picture {:.1} µs", who.len(), steps[600], poses[600]);
        }
    }
    fn scene_rig(p: &Play, name: &str) -> Option<std::sync::Arc<crate::rig::Rig>> {
        let g = p.game();
        let i = g.world.library.find(name)?;
        g.world.library.models[i].1.rig.clone()
    }

    /// Everything can be found, and the goal then ends the game.
    #[test]
    fn all_can_be_won() {
        // A map for two teams ends with their match, in the shooter.
        for s in ALL.iter().filter(|s| !["blank", "terracotta", "gaslight-lanes", "rune-vale"].contains(&s.name)) {
            let (scene, library) = made(s);
            let mut p = Play::new(&scene, library, Path::new("no-scripts"));
            wait(&mut p, 0.2, Input::default());
            if scene.objects.iter().any(crate::foes::is) {
                p.run("for id in player.data.field.all do send('hit', { object = id, damage = 9999, by = 'test' }) end").unwrap();
                wait(&mut p, 0.2, Input::default());
            }
            for o in scene.objects.iter().filter(|o| o.script.as_deref() == Some("target")) {
                p.run(&format!("send('hit', {{ object = {}, damage = 9999, by = 'test' }})", o.id)).unwrap();
            }
            wait(&mut p, 0.1, Input::default());
            // Checkpoints too, or whoever is far below the start is brought back. Those that save stay out.
            for script in ["key", "coin", "checkpoint", "goal"] {
                for o in scene.objects.iter().filter(|o| o.script.as_deref() == Some(script) && !o.data.contains_key("saves")) {
                    p.game_mut().player.place(o.pos() - glam::Vec3::Y * 0.8);
                    wait(&mut p, 0.05, Input::default());
                }
            }
            wait(&mut p, 0.1, Input::default());
            let g = p.game();
            let goal = scene.objects.iter().find(|o| o.script.as_deref() == Some("goal")).unwrap();
            assert_eq!(g.log.errors, 0, "{}: {:?}", s.name, g.log.lines);
            assert_eq!(g.world.menus.get("say").as_ref(), goal.data.get("words"), "{}: {:?}", s.name, g.world.menus.values);
        }
    }

    /// Somebody who walks straight ahead gets through every doorway that isn't nailed up.
    #[test]
    fn doorways_of_ruins_are_open() {
        for variant in 1..=3 {
            let (mut scene, mut library) = (Scene::default(), Library::default());
            for op in [
                json!({ "op": "scene", "clear": true, "name": "door", "spawn": [0.0, 0.1, 4.0], "spawn_yaw": 0.0, "player": { "kind": "third_person" } }),
                json!({ "op": "add", "object": { "name": "Floor", "shape": "box", "size": [30, 1, 30], "position": [0, -0.5, 0] } }),
                json!({ "op": "place", "block": "ruin-doorway", "variant": variant, "at": [0.0, 0.0, 0.0] }),
            ] {
                for m in crate::doc::models_of(&op) {
                    library.need(Path::new("none"), &m).unwrap();
                }
                crate::doc::apply(&mut scene, &op, &library).unwrap();
            }
            let mut p = Play::new(&scene, Rc::new(library), Path::new("no-scripts"));
            wait(&mut p, 0.2, Input::default());
            wait(&mut p, 4.0, Input { walk: glam::Vec2::Y, ..Default::default() });
            let feet = p.game().player.feet();
            assert!(feet.z < -1.5 && feet.y.abs() < 0.3, "variant {variant}: stopped at {feet}");
        }
    }

    /// Somebody who only runs to the right and jumps where it is needed gets to the flag.
    #[test]
    fn the_platformer_can_be_finished() {
        let (scene, library) = made(find("side-platformer").unwrap());
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        let (mut stuck, mut last, mut best, mut riding, mut falls) = (0, 0.0f32, 0.0f32, false, 0);
        let lift = scene.objects.iter().find(|o| o.script.as_deref() == Some("mover")).unwrap().id;
        for _ in 0..120 * 90 {
            let feet = p.game().player.feet();
            best = best.max(feet.x);
            stuck = if (feet.x - last).abs() < 0.01 { stuck + 1 } else { 0 };
            falls += (feet.x < last - 3.0) as u32;
            last = feet.x;
            let ground = |ahead: f32| {
                let g = p.game();
                g.world.ray(feet + glam::Vec3::new(ahead, 0.3, 0.0), glam::Vec3::NEG_Y, 1.5, |who| who == crate::world::PLAYER).is_some()
            };
            let on = p.game().player.grounded();
            // Running would jump right over the small platforms.
            let run = !(28.0..43.0).contains(&feet.x);
            // Step onto the moving platform when it is here, and stay on it until the other side is close.
            let lift = p.game().world.at(lift).map(|i| p.game().world.things[i].new.0.x).unwrap();
            if !riding && feet.x > 53.0 && lift < 60.6 {
                riding = true;
                p.game_mut().player.place(glam::Vec3::new(57.0, 1.1, 0.0));
                continue;
            }
            let wait = riding && feet.x > 60.0 && feet.x < 71.5 && lift < 69.0 && on;
            let foe = {
                let w = &p.game().world;
                scene.objects.iter().filter(|o| o.script.as_deref() == Some("foe")).filter_map(|o| w.at(o.id)).any(|i| {
                    let gap = w.things[i].new.0 - feet;
                    (0.0..2.0).contains(&gap.x) && gap.y.abs() < 1.0
                })
            };
            let jump = on && !wait && (!ground([0.9, 0.5, 0.7][falls as usize % 3]) || foe || stuck > 6);
            let walk = if wait { (lift - feet.x).clamp(-1.0, 1.0) } else { 1.0 };
            p.update(1.0 / 120.0, Input { walk: glam::Vec2::X * walk, run, jump, ..Default::default() });
            if p.game().world.menus.get("finished").is_some_and(|t| t != 0) {
                return;
            }
        }
        panic!("got to {best} m, now at {last}: {:?}", p.game().log.lines);
    }

    /// Somebody who uses every move at the right place finds all gems and gets to the star.
    #[test]
    fn the_rooftops_have_other_ways_too() {
        use crate::player::Act;
        let (scene, library) = made(find("rooftop-run").unwrap());
        let run = Input { walk: glam::Vec2::Y, run: true, ..Default::default() };
        let start = |at: [f32; 3]| {
            let mut p = Play::new(&scene, library.clone(), Path::new("no-scripts"));
            p.game_mut().player.place(at.into());
            p.game_mut().player.yaw = 0.0;
            wait(&mut p, 0.3, Input::default());
            p
        };
        // Off the bright wall to the third roof, without a dash.
        let mut p = start([4.5, 0.05, -22.0]);
        for _ in 0..240 {
            if p.game().player.feet().z < -26.4 { break }
            p.update(1.0 / 120.0, run);
        }
        p.update(1.0 / 120.0, Input { jump: true, ..run });
        wait(&mut p, 0.4, run);
        p.update(1.0 / 120.0, Input { jump: true, ..run });
        let (up, left) = (p.game().player.velocity.y, p.game().player.stamina().0);
        for _ in 0..360 {
            p.update(1.0 / 120.0, run);
            if p.game().player.grounded() { break }
        }
        let feet = p.game().player.feet();
        assert!(up > 12.0 && left > 2.9 && feet.z < -38.0 && feet.y > -1.2, "{up} m/s off the wall, and then at {feet}");
        // Over the street on a rope.
        let mut p = start([0.0, -6.2, -101.0]);
        p.game_mut().player.pitch = -0.22;
        wait(&mut p, 0.2, Input::default());
        p.game_mut().world.input.press("mouse2", true);
        wait(&mut p, 0.2, Input::default());
        assert_eq!(p.game().player.act(), Act::Grapple);
        wait(&mut p, 1.5, run);
        let feet = p.game().player.feet();
        assert!(feet.z < -115.0 && feet.y > -9.3, "{feet}");
    }

    #[test]
    fn the_rooftops_can_be_run() {
        use crate::player::Act;
        let (scene, library) = made(find("rooftop-run").unwrap());
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        wait(&mut p, 0.3, Input::default());
        let feet = |p: &Play| p.game().player.feet();
        // Goes towards a place until something is so. Presses only count in the first step.
        let to = |p: &mut Play, what: &str, (x, z): (f32, f32), input: Input, done: &dyn Fn(&crate::player::Player) -> bool| {
            for i in 0..1200 {
                if done(&p.game().player) {
                    return;
                }
                let way = glam::Vec2::new(x - feet(p).x, -(z - feet(p).z));
                // Nobody has turned the camera, so up is -Z.
                let walk = if way.length() > 0.3 { way.normalize() } else { glam::Vec2::ZERO };
                p.update(1.0 / 120.0, Input { walk, run: true, jump: input.jump && i == 0, dash: input.dash && i == 0, ..input });
            }
            let g = p.game();
            panic!("{what}: at {} with {:?}, {:?}", g.player.feet(), g.player.velocity, g.player.act());
        };
        let none = Input::default();
        let (jump, dash, crouch) = (Input { jump: true, ..none }, Input { dash: true, ..none }, Input { crouch: true, ..none });
        let past = |z: f32| move |p: &crate::player::Player| p.feet().z < z;
        let landed = |z: f32| move |p: &crate::player::Player| p.grounded() && p.feet().z < z;
        p.game_mut().player.yaw = 0.0;
        to(&mut p, "run", (0.0, -40.0), none, &past(-9.3));
        to(&mut p, "first jump", (0.0, -40.0), jump, &landed(-15.0));
        to(&mut p, "dash to the pipes", (0.0, -40.0), dash, &past(-17.8));
        to(&mut p, "under the pipes", (0.0, -40.0), crouch, &past(-22.4));
        assert_eq!(p.game().player.act(), Act::Slide);
        to(&mut p, "after the pipes", (0.0, -40.0), none, &past(-22.6));
        to(&mut p, "dash", (0.0, -40.0), dash, &past(-27.3));
        to(&mut p, "far jump", (0.0, -40.0), jump, &landed(-38.0));
        to(&mut p, "across the third roof", (0.0, -60.0), none, &past(-49.2));
        to(&mut p, "at the wall", (0.0, -60.0), Input { hold: true, ..jump }, &|p| p.velocity.y < 1.0);
        to(&mut p, "over the edge", (0.0, -60.0), Input { hold: true, ..jump }, &landed(-54.2));
        // Between the two walls, up to the gem.
        wait(&mut p, 4.0, none);
        to(&mut p, "before the walls", (-3.5, -55.0), none, &|p| (p.feet().x + 3.5).abs() < 0.4);
        wait(&mut p, 0.6, none);
        to(&mut p, "between the walls", (-3.5, -60.0), none, &|p| p.feet().z < -58.4);
        wait(&mut p, 0.6, none);
        to(&mut p, "up", (-1.0, -60.0), jump, &|p| p.feet().x > -2.6);
        for i in 0..5 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0f32 };
            to(&mut p, "wall", (-3.5 + side * 2.0, -60.0), jump, &|p| (p.feet().x + 3.5) * side > 0.8 || p.feet().y > 7.0);
        }
        wait(&mut p, 1.5, none);
        to(&mut p, "out of the walls", (-3.5, -65.0), none, &|p| p.feet().z < -64.6);
        to(&mut p, "to the slide", (2.6, -62.0), none, &|p| (p.feet().x - 2.6).abs() < 0.5 && p.grounded());
        wait(&mut p, 0.6, none);
        to(&mut p, "onto it", (2.6, -80.0), none, &past(-67.5));
        to(&mut p, "down", (2.6, -120.0), crouch, &past(-91.0));
        let fast = p.game().player.speed();
        assert!(fast > 10.0, "only {fast} m/s after the slide");
        to(&mut p, "on", (0.0, -120.0), crouch, &past(-97.0));
        to(&mut p, "dash", (0.0, -120.0), dash, &past(-102.0));
        to(&mut p, "over the street", (0.0, -120.0), jump, &|p| p.velocity.y < 0.0);
        to(&mut p, "once more", (0.0, -120.0), jump, &landed(-116.0));
        to(&mut p, "to the cable", (1.0, -124.6), none, &|p| p.feet().distance(glam::Vec3::new(1.0, -9.0, -124.6)) < 0.5);
        to(&mut p, "take hold", (1.0, -124.6), jump, &|p| p.act() == Act::Ride);
        to(&mut p, "ride", (40.0, -166.0), none, &|p| p.grounded() && p.feet().x > 34.0);
        to(&mut p, "to the spring", (40.0, -173.5), none, &|p| p.velocity.y > 12.0);
        to(&mut p, "up high", (40.0, -184.0), none, &|p| p.grounded() && p.feet().y > -7.5);
        wait(&mut p, 0.6, none);
        to(&mut p, "off", (40.0, -200.0), none, &past(-187.4));
        to(&mut p, "jump", (40.0, -200.0), jump, &past(-192.2));
        for _ in 0..2 {
            p.update(1.0 / 120.0, crouch);
            p.update(1.0 / 120.0, none);
        }
        assert_eq!(p.game().player.act(), Act::Dive);
        to(&mut p, "dive", (40.0, -194.5), none, &|p| p.grounded());
        to(&mut p, "star", (40.0, -202.6), none, &past(-202.0));
        wait(&mut p, 0.3, none);
        let g = p.game();
        let left: Vec<_> = scene.objects.iter().filter(|o| o.script.as_deref() == Some("coin") && g.world.at(o.id).is_some()).map(|o| o.position).collect();
        assert!(g.log.errors == 0 && left.is_empty() && g.world.menus.get("finished").is_some_and(|t| t != 0), "left: {left:?}, {:?}", g.log.lines);
    }

    /// Somebody who walks to the nearest raider and strikes wins back the keep, and everybody finds the way to each other.
    #[test]
    fn the_keep_can_be_won_back() {
        let (scene, library) = made(find("raider-keep").unwrap());
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        let mut left = 8.0;
        for i in 0..1800 {
            let way = p
                .run(
                    "local best, gap = find_all('campfire')[1], 1e9
                    for id, o in player.data.field.all do
                        local d = vector.magnitude(o.who.feet - player.position)
                        if o.team == 'enemy' and d < gap then best, gap = o.who, d end
                    end
                    local w = find_way(player, best)
                    local to = w.points[1] or best.position
                    if #w.points > 1 and vector.magnitude(to - player.position) < 0.5 then to = w.points[2] end
                    return { x = to.x - player.position.x, z = to.z - player.position.z, gap = gap, left = player.data.field.left, whole = w.whole }",
                )
                .unwrap();
            let n = |k: &str| way[k].as_f64().unwrap_or(0.0) as f32;
            left = n("left");
            if p.game().world.menus.get("finished").is_some_and(|t| t != 0) {
                println!("won after {} s", i as f32 * 0.15);
                return;
            }
            p.game_mut().player.turn((-n("x")).atan2(-n("z")), 0.0);
            if n("gap") < 2.6 {
                let b = &mut p.game_mut().world.input;
                b.press("mouse1", true);
                b.press("mouse1", false);
            }
            let walk = if n("gap") < 1.3 { 0.0 } else { 1.0 };
            wait(&mut p, 0.15, Input { walk: glam::Vec2::Y * walk, run: n("gap") > 4.0, ..Default::default() });
            assert_eq!(p.game().log.errors, 0, "{:?}", p.game().log.lines);
        }
        panic!("{left} raiders are left, the player is at {:?}: {:?}", p.game().player.feet(), p.game().log.lines);
    }

    /// The ways that are found can really be walked, also past rubble: nobody gets caught on a stone.
    #[test]
    fn nobody_gets_caught_in_the_keep() {
        let (mut scene, library) = made(find("raider-keep").unwrap());
        scene.objects.retain(|o| o.script.as_deref() != Some("enemy"));
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        wait(&mut p, 0.1, Input::default());
        let to = glam::Vec3::new(0.3, 0.0, -25.0);
        // Beside the wall between the courts, and past the columns near the fire.
        for (x, z) in [(17.113, -11.083), (17.413, -10.933), (17.863, -11.083), (18.463, -12.583), (12.513, -17.283), (16.413, -15.983), (17.713, -14.683)] {
            p.game_mut().player.place(glam::Vec3::new(x, 0.1, z));
            let mut left = 130;
            while p.game().player.feet().distance(to) > 2.5 {
                let feet = p.game().player.feet();
                let room = crate::nav::Room { radius: p.game().player.radius(), height: 1.78 };
                let way = p.game_mut().world.find_way(room, feet, to);
                let next = way.points.iter().find(|t| (**t - feet).with_y(0.0).length() > 0.5).copied().unwrap_or(to) - feet;
                left -= 1;
                assert!(left > 0, "from {x}, {z} caught at {feet}: {way:?}");
                p.game_mut().player.turn((-next.x).atan2(-next.z), 0.0);
                wait(&mut p, 0.15, Input { walk: glam::Vec2::Y, run: true, ..Default::default() });
            }
        }
    }

    /// The lanes have no goal to walk to: a match is won when one lane and then the hearth have fallen, one after the other.
    #[test]
    fn the_lanes_can_be_won() {
        let (scene, library) = made(find("gaslight-lanes").unwrap());
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        wait(&mut p, 12.0, Input::default());
        // A lane is opened from the front, and nothing behind can be hurt before.
        let strike = |p: &mut Play, which: &str| p.run(&format!("for id, u in player.data.field.all do if u.team == 'enemy' and {which} then send('hit', {{ object = id, damage = 9999, by = 'test', who = player.body.id }}) end end")).unwrap();
        for which in ["u.kind == 'core'", "u.lane == 2 and u.order == 2", "u.lane == 2 and u.order == 1", "u.lane == 2 and u.order == 2"] {
            strike(&mut p, which);
            wait(&mut p, 0.5, Input::default());
            p.run("menu.set('over', player.data.lanes.over or '')").unwrap();
            assert_eq!(p.game().world.menus.get("over").and_then(|v| v.as_str().map(String::from)).as_deref(), Some(""), "{which}");
        }
        p.run("menu.set('towers', player.data.lanes.sides.player.towers)").unwrap();
        assert_eq!(p.game().world.menus.get("towers").and_then(|v| v.as_f64()), Some(2.0));
        strike(&mut p, "u.kind == 'core'");
        wait(&mut p, 3.0, Input::default());
        let g = p.game();
        assert_eq!(g.log.errors, 0, "{:?}", g.log.lines);
        assert_eq!(g.world.menus.get("result").and_then(|v| v.as_str().map(String::from)).as_deref(), Some("Victory"), "{:?}", g.world.menus.values);
    }

    /// The map seen from above is won in the same way, and its champion walks and strikes where it is told to.
    #[test]
    fn the_vale_can_be_won() {
        let (scene, library) = made(find("rune-vale").unwrap());
        let mut p = Play::new(&scene, library, Path::new("no-scripts"));
        let get = |p: &Play, k: &str| p.game().world.menus.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        wait(&mut p, 1.0, Input::default());
        p.run("send('order', { object = player.body.id, kind = 'move', to = vec(-48, 0, 44) })").unwrap();
        wait(&mut p, 8.0, Input::default());
        p.run("local u = player.data.field.all[player.body.id] menu.set('far', vector.magnitude(vec(u.at.x + 48, 0, u.at.z - 44)))").unwrap();
        assert!(get(&p, "far") < 1.5, "{} m away", get(&p, "far"));
        // The last blow on a troop brings money.
        wait(&mut p, 12.0, Input::default());
        p.run("local M = player.data.lanes for id, u in player.data.field.all do if u.kind == 'troop' and u.team == 'enemy' then
            local me = player.data.field.all[player.body.id] menu.set('had', me.money) send('hit', { object = id, damage = 9999, by = 'test', who = player.body.id }) break end end").unwrap();
        wait(&mut p, 0.2, Input::default());
        p.run("local u = player.data.field.all[player.body.id] menu.set('got', u.money) menu.set('hits', u.last_hits or 0)").unwrap();
        assert!(get(&p, "got") > get(&p, "had") + 10.0 && get(&p, "hits") == 1.0, "{} then {}", get(&p, "had"), get(&p, "got"));
        for which in ["u.lane == 2 and u.order == 1", "u.lane == 2 and u.order == 2", "u.lane == 2 and u.order == 3", "u.kind == 'core'"] {
            p.run(&format!("for id, u in player.data.field.all do if u.team == 'enemy' and {which} then send('hit', {{ object = id, damage = 99999, by = 'test', who = player.body.id }}) end end")).unwrap();
            wait(&mut p, 0.5, Input::default());
        }
        wait(&mut p, 3.0, Input::default());
        let g = p.game();
        assert_eq!(g.log.errors, 0, "{:?}", g.log.lines);
        assert_eq!(g.world.menus.get("result").and_then(|v| v.as_str().map(String::from)).as_deref(), Some("Victory"), "{:?}", g.world.menus.values);
    }

    /// The gate stays shut without the key, and lets the player through with it.
    #[test]
    fn the_gate_needs_its_key() {
        let (scene, library) = made(find("dungeon-escape").unwrap());
        for with_key in [false, true] {
            let mut p = Play::new(&scene, library.clone(), Path::new("no-scripts"));
            if with_key {
                let key = scene.objects.iter().find(|o| o.script.as_deref() == Some("key")).unwrap();
                p.game_mut().player.place(key.pos() - glam::Vec3::Y * 0.8);
                wait(&mut p, 0.1, Input::default());
            }
            p.game_mut().player.place(glam::Vec3::new(0.0, 0.1, -18.0));
            wait(&mut p, 1.5, Input::default());
            wait(&mut p, 1.6, Input { walk: glam::Vec2::Y, ..Default::default() });
            let z = p.game().player.feet().z;
            assert_eq!(z < -21.0, with_key, "at {z}");
        }
    }
}
