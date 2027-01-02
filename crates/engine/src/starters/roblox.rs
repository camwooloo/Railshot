//! Starter games for Roblox. They are made of plain parts and building blocks with tags, and the ready-made scripts in `roblox/ready` do the rest.
//! Sizes are in metres like everywhere in this engine. What stands in `data` is for the scripts, and in studs.

use super::{At, Build, Starter};
use serde_json::{Value, json};

pub const ALL: &[Starter] = &[
    Starter {
        name: "roblox-obby",
        about: "An obstacle course high in the sky with seven stages: jumps, lava bars, crumbling floors, a moving platform, a spring, a narrow beam and stairs to the finish. Checkpoints, coins and wins",
        style: "cartoon",
        camera: ([7.5, 5.5, 9.0], [-0.5, 0.5, -9.0]),
        floats: true,
        build: obby,
    },
    Starter {
        name: "roblox-falling-tiles",
        about: "Rounds for many players: everybody lands on three floors of tiles that fall after a step, and the last one standing wins. With a lobby to watch from",
        style: "neon-city",
        camera: ([13.0, 15.0, 20.0], [0.0, 2.0, -2.0]),
        floats: true,
        build: tiles,
    },
    Starter {
        name: "roblox-tycoon",
        about: "A tycoon with two plots: claim one, droppers make goods on a belt, they become cash, and buttons buy droppers, walls and a tower. Progress is saved",
        style: "cartoon",
        camera: ([-9.0, 9.5, 19.0], [0.5, 1.0, -3.0]),
        floats: false,
        build: tycoon,
    },
    Starter {
        name: "roblox-coin-park",
        about: "A park made of building blocks with trees, a fountain and benches: collect coins, find the key in the corner, open the gate and reach the star",
        style: "realistic-day",
        camera: ([7.0, 4.6, 17.0], [-0.5, 1.4, 0.0]),
        floats: false,
        build: park,
    },
    Starter {
        name: "roblox-blank",
        about: "Only a baseplate and a start, for a Roblox game of your own",
        style: "cartoon",
        camera: ([6.0, 4.0, 9.0], [0.0, 0.8, 0.0]),
        floats: false,
        build: blank,
    },
];

impl Build {
    fn roblox(&mut self, name: &str, spawn: At, yaw: f32, settings: Value) {
        self.op(json!({ "op": "scene", "clear": true, "name": name, "spawn": spawn, "spawn_yaw": yaw, "roblox": settings }));
    }
    /// A part with its colour and what the scripts need to know of it.
    fn part(
        &mut self,
        name: &str,
        material: &str,
        tint: &str,
        size: At,
        position: At,
        data: Value,
    ) {
        self.op(json!({ "op": "add", "object": { "name": name, "shape": "box", "material": material, "tint": tint, "size": size, "position": position, "glow": 0.12, "data": data } }));
    }
    fn prize(&mut self, at: &[At]) {
        for p in at {
            self.op(json!({ "op": "place", "block": "coin", "at": p, "object": { "name": "Coins/Coin", "solid": false, "data": { "tags": "Coin" } } }));
        }
    }
}

const COLORS: [&str; 7] = [
    "#ff6b5e", "#ffa94d", "#ffd84d", "#6fd66b", "#4dc4ff", "#7c8cff", "#d57bff",
];

fn obby(b: &mut Build) {
    b.roblox("Sky obby", [0.0, 0.1, 0.0], 0.0, json!({ "scripts": ["checkpoints.server", "hazards.server", "crumble.server", "movers.server", "springs.client", "coins.server", "spinners.client", "goal.server", "messages.client", "hud.client"], "lowest": -60.0 }));
    b.part(
        "Start",
        "plain",
        "#f4f6fb",
        [8.0, 1.0, 8.0],
        [0.0, -0.5, 0.0],
        json!({}),
    );
    b.part(
        "Start stripe",
        "glowing",
        "#4dc4ff",
        [8.2, 0.16, 8.2],
        [0.0, -1.0, 0.0],
        json!({}),
    );
    // Every stage begins with a checkpoint.
    let stage = |b: &mut Build, n: usize, y: f32, z: f32| {
        b.part(
            &format!("Stage {n}/Checkpoint"),
            "glowing",
            COLORS[n - 1],
            [4.0, 0.3, 4.0],
            [0.0, y - 0.15, z],
            json!({ "tags": "Checkpoint", "Stage": n }),
        );
        b.part(
            &format!("Stage {n}/Base"),
            "plain",
            "#f4f6fb",
            [4.4, 0.7, 4.4],
            [0.0, y - 0.66, z],
            json!({}),
        );
    };
    let lava = |b: &mut Build, n: usize, size: At, at: At| {
        b.part(
            &format!("Stage {n}/Lava"),
            "glowing",
            "#ff4b22",
            size,
            at,
            json!({ "tags": "Hazard" }),
        )
    };

    // 1: jumps from side to side.
    stage(b, 1, 0.0, -7.4);
    for i in 0..4 {
        b.part(
            "Stage 1/Step",
            "plain",
            COLORS[0],
            [2.2, 0.5, 2.2],
            [
                if i % 2 == 0 { -0.7 } else { 0.7 },
                -0.25 + i as f32 * 0.25,
                -12.0 - i as f32 * 3.8,
            ],
            json!({}),
        );
    }
    // 2: bars of lava to jump over.
    stage(b, 2, 1.0, -28.0);
    b.part(
        "Stage 2/Bridge",
        "plain",
        COLORS[1],
        [3.0, 0.6, 15.0],
        [0.0, 0.7, -38.0],
        json!({}),
    );
    for i in 0..3 {
        lava(b, 2, [3.0, 0.45, 0.4], [0.0, 1.2, -34.4 - i as f32 * 4.0]);
    }
    // 3: a floor that doesn't last.
    stage(b, 3, 1.0, -48.0);
    for i in 0..5 {
        b.part(
            "Stage 3/Crumbling",
            "plain",
            COLORS[2],
            [2.4, 0.4, 2.4],
            [0.0, 0.8, -52.0 - i as f32 * 2.9],
            json!({ "tags": "Crumble", "Holds": 0.6 }),
        );
    }
    // 4: a platform that goes across and back.
    stage(b, 4, 1.0, -67.6);
    b.part(
        "Stage 4/Ferry",
        "plain",
        COLORS[3],
        [3.2, 0.5, 3.2],
        [0.0, 0.75, -71.6],
        json!({ "tags": "Mover", "To": [0, 0, -30], "Seconds": 3.5, "Wait": 1.2 }),
    );
    // 5: a spring up to a higher level.
    stage(b, 5, 1.0, -85.6);
    b.part(
        "Stage 5/Spring",
        "glowing",
        "#ffffff",
        [1.8, 0.3, 1.8],
        [0.0, 1.15, -87.0 + 0.4],
        json!({ "tags": "Spring", "Power": 95 }),
    );
    b.part(
        "Stage 5/Wall",
        "plain",
        COLORS[4],
        [4.4, 4.4, 1.0],
        [0.0, 2.6, -88.5],
        json!({}),
    );
    // 6: a narrow beam between two walls of light.
    stage(b, 6, 4.8, -91.4);
    b.part(
        "Stage 6/Beam",
        "plain",
        COLORS[5],
        [0.9, 0.4, 11.0],
        [0.0, 4.6, -98.8],
        json!({}),
    );
    for s in [-1.0f32, 1.0] {
        lava(b, 6, [0.25, 1.4, 11.0], [s * 1.5, 5.0, -98.8]);
    }
    // 7: stairs to the finish.
    stage(b, 7, 4.8, -106.4);
    for i in 0..5 {
        b.part(
            "Stage 7/Stair",
            "plain",
            COLORS[6],
            [3.0, 0.4, 1.9],
            [0.0, 5.4 + i as f32 * 0.8, -110.2 - i as f32 * 2.9],
            json!({}),
        );
    }
    b.part(
        "Finish/Floor",
        "gold",
        "#ffd76a",
        [7.0, 0.8, 7.0],
        [0.0, 9.0, -127.0],
        json!({}),
    );
    b.part(
        "Finish/Goal",
        "glowing",
        "#ffe27a",
        [2.6, 0.2, 2.6],
        [0.0, 9.5, -127.0],
        json!({ "tags": "Goal", "Words": "You finished the obby!" }),
    );
    for s in [-1.0f32, 1.0] {
        b.part(
            "Finish/Post",
            "plain",
            "#ffffff",
            [0.5, 4.5, 0.5],
            [s * 2.6, 11.6, -129.0],
            json!({}),
        );
    }
    b.part(
        "Finish/Arch",
        "glowing",
        "#ffb84d",
        [5.7, 0.6, 0.6],
        [0.0, 14.0, -129.0],
        json!({}),
    );
    b.prize(&[
        [0.7, 0.9, -15.8],
        [-0.7, 1.1, -19.6],
        [0.0, 1.9, -36.4],
        [0.0, 1.9, -40.4],
        [0.0, 1.5, -57.8],
        [0.0, 1.8, -76.0],
        [0.0, 1.8, -80.0],
        [0.0, 5.3, -97.0],
        [0.0, 5.3, -101.0],
        [0.0, 7.7, -116.0],
    ]);
    // Something far away to look at, so that the sky isn't empty.
    for i in 0..26 {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let (w, h) = (3.0 + (i * 7 % 5) as f32, 2.0 + (i * 5 % 7) as f32 * 1.6);
        b.part(
            "Sky/Block",
            "plain",
            COLORS[i % 7],
            [w, h, w],
            [
                side * (15.0 + (i * 11 % 17) as f32),
                -6.0 - (i * 13 % 9) as f32,
                4.0 - i as f32 * 5.4,
            ],
            json!({}),
        );
    }
}

fn tiles(b: &mut Build) {
    b.roblox(
        "Falling tiles",
        [0.0, 10.1, 17.0],
        0.0,
        json!({ "scripts": ["rounds.server", "messages.client", "hud.client"], "lowest": -90.0 }),
    );
    b.part(
        "Lobby/Floor",
        "plain",
        "#e9edf6",
        [16.0, 1.0, 8.0],
        [0.0, 9.5, 17.0],
        json!({}),
    );
    b.part(
        "Lobby/Edge",
        "glowing",
        "#4dc4ff",
        [16.0, 0.2, 0.2],
        [0.0, 10.1, 13.0],
        json!({}),
    );
    b.part(
        "Lobby/Rail",
        "plain",
        "#bfe6ff",
        [16.0, 1.1, 0.12],
        [0.0, 10.7, 13.0],
        json!({ "roblox": { "Transparency": 0.65, "Material": "Glass" } }),
    );
    for (s, w, d, z) in [(-7.9f32, 0.2, 8.0, 17.0), (7.9, 0.2, 8.0, 17.0)] {
        b.part(
            "Lobby/Side",
            "plain",
            "#bfe6ff",
            [w, 1.1, d],
            [s, 10.6, z],
            json!({ "roblox": { "Transparency": 0.65, "Material": "Glass" } }),
        );
    }
    b.part(
        "Lobby/Back",
        "plain",
        "#2a3350",
        [16.0, 4.0, 0.4],
        [0.0, 12.0, 21.0],
        json!({}),
    );
    b.part(
        "Lobby/Light",
        "glowing",
        "#ffb84d",
        [12.0, 0.25, 0.1],
        [0.0, 13.2, 20.75],
        json!({}),
    );
    for (floor, color) in ["#5ad1ff", "#8b7bff", "#ff7bd0"].into_iter().enumerate() {
        for x in 0..8 {
            for z in 0..8 {
                let corner = (x == 2 || x == 5) && (z == 2 || z == 5) && floor == 0;
                b.part(
                    &format!("Floor {}/Tile", floor + 1),
                    "plain",
                    color,
                    [2.1, 0.4, 2.1],
                    [
                        (x as f32 - 3.5) * 2.3,
                        4.0 - floor as f32 * 4.5,
                        (z as f32 - 3.5) * 2.3,
                    ],
                    json!({ "tags": if corner { "Tile Arena" } else { "Tile" } }),
                );
            }
        }
    }
    b.op(json!({ "op": "add", "object": { "name": "Lava", "shape": "box", "material": "glowing", "tint": "#ff4b22", "size": [60, 1, 60], "position": [0, -11, 0], "solid": false, "data": { "tags": "Out" } } }));
}

fn tycoon(b: &mut Build) {
    b.roblox(
        "Little factory",
        [0.0, 0.1, 15.0],
        0.0,
        json!({ "scripts": ["tycoon.server", "saving.server", "messages.client", "hud.client"] }),
    );
    b.part(
        "Ground",
        "grass",
        "#6fae54",
        [90.0, 1.0, 70.0],
        [0.0, -0.5, 0.0],
        json!({}),
    );
    b.part(
        "Path",
        "flagstone",
        "#d9d4c7",
        [44.0, 0.1, 5.0],
        [0.0, 0.05, 12.5],
        json!({}),
    );
    for (n, x) in [(1, -12.0f32), (2, 12.0)] {
        let at = |dx: f32, y: f32, z: f32| [x + dx, y, z];
        let folder = |w: &str| format!("Plot {n}/{w}");
        let after = |w: &str| json!({ "Plot": n, "After": w });
        b.part(
            &folder("Floor"),
            "plain",
            "#e7e9ee",
            [18.0, 0.3, 18.0],
            at(0.0, 0.15, 0.0),
            json!({}),
        );
        b.part(
            &folder("Claim"),
            "glowing",
            "#6fd66b",
            [3.0, 0.2, 3.0],
            at(0.0, 0.1, 10.9),
            json!({ "tags": "Claim", "Plot": n }),
        );
        // The belt runs to the front, and what reaches its end becomes cash.
        b.part(
            &folder("Belt"),
            "plain",
            "#3b4152",
            [1.8, 0.5, 13.0],
            at(-5.5, 0.55, -1.5),
            json!({ "tags": "Conveyor", "Speed": 9, "Turn": 180 }),
        );
        for s in [-1.0f32, 1.0] {
            b.part(
                &folder("Belt side"),
                "plain",
                "#ffd84d",
                [0.2, 0.8, 13.0],
                at(-5.5 + s, 0.7, -1.5),
                json!({}),
            );
        }
        b.part(
            &folder("Collector"),
            "glowing",
            "#6fd66b",
            [2.2, 1.2, 1.2],
            at(-5.5, 0.9, 5.5),
            json!({ "tags": "Collector", "Plot": n }),
        );
        for (i, (name, price, needs, z, worth, every, color)) in [
            ("First dropper", 0, None, -6.5, 1, 1.2, "#ffa94d"),
            (
                "Second dropper",
                15,
                Some("First dropper"),
                -4.0,
                2,
                1.2,
                "#4dc4ff",
            ),
            ("Gold dropper", 120, Some("Walls"), -1.5, 6, 1.0, "#ffd84d"),
            (
                "Crystal dropper",
                450,
                Some("Tower"),
                1.0,
                20,
                1.0,
                "#d57bff",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            b.part(&folder("Dropper"), "glowing", color, [1.1, 0.7, 1.1], at(-5.5, 3.3, z), json!({ "tags": "Dropper", "Plot": n, "After": name, "Worth": worth, "Every": every, "Color": color }));
            b.part(
                &folder("Dropper post"),
                "plain",
                "#525a70",
                [0.4, 3.4, 0.6],
                at(-7.3, 1.95, z),
                after(name),
            );
            b.part(
                &folder("Dropper arm"),
                "plain",
                "#525a70",
                [1.5, 0.35, 0.6],
                at(-6.6, 3.5, z),
                after(name),
            );
            let mut data = json!({ "tags": "Button", "Plot": n, "Price": price });
            if let Some(w) = needs {
                data["After"] = json!(w);
            }
            b.part(
                &folder(name),
                "glowing",
                "#ff6b5e",
                [1.4, 0.16, 1.4],
                at(-2.4, 0.38, [-6.5, -4.0, -1.5, 1.0][i]),
                data,
            );
        }
        for (name, price, needs, z) in [
            ("Walls", 50, "Second dropper", -4.0),
            ("Tower", 250, "Gold dropper", -1.0),
        ] {
            b.part(
                &folder(name),
                "glowing",
                "#ff6b5e",
                [1.4, 0.16, 1.4],
                at(2.5, 0.38, z),
                json!({ "tags": "Button", "Plot": n, "Price": price, "After": needs }),
            );
        }
        for (dx, z, w, d) in [
            (0.0, -8.8f32, 18.0f32, 0.4f32),
            (-8.8, 0.0, 0.4, 18.0),
            (8.8, 0.0, 0.4, 18.0),
        ] {
            b.part(
                &folder("Wall"),
                "plain",
                "#f2c9a0",
                [w, 2.6, d],
                at(dx, 1.6, z),
                after("Walls"),
            );
            b.part(
                &folder("Wall top"),
                "plain",
                "#ff6b5e",
                [w + 0.2, 0.3, d + 0.3],
                at(dx, 3.0, z),
                after("Walls"),
            );
        }
        for (i, (w, y)) in [(5.0f32, 2.3f32), (4.2, 6.3), (3.4, 10.3)]
            .into_iter()
            .enumerate()
        {
            b.part(
                &folder("Tower"),
                "plain",
                ["#8fd3ff", "#b7a5ff", "#ffb3dc"][i],
                [w, 4.0, w],
                at(5.6, y, -5.6),
                after("Tower"),
            );
            b.part(
                &folder("Tower edge"),
                "glowing",
                "#ffffff",
                [w + 0.3, 0.2, w + 0.3],
                at(5.6, y + 2.0, -5.6),
                after("Tower"),
            );
        }
    }
    for (i, x) in [-27.0f32, -24.0, 24.0, 27.0, 0.0, 0.5]
        .into_iter()
        .enumerate()
    {
        b.put(
            "oak-tree",
            1 + i as u32 % 3,
            [
                x,
                0.0,
                -6.0 + (i * 7 % 13) as f32 - if i > 3 { 9.0 } else { 0.0 },
            ],
            i as f32 * 50.0,
        );
    }
}

fn park(b: &mut Build) {
    b.roblox("Coin park", [0.0, 0.1, 13.0], 0.0, json!({ "scripts": ["coins.server", "spinners.client", "doors.server", "goal.server", "saving.server", "messages.client", "hud.client", "sprint.client"] }));
    b.part(
        "Meadow",
        "grass",
        "#5f9a45",
        [120.0, 1.0, 120.0],
        [0.0, -0.55, 0.0],
        json!({}),
    );
    b.part(
        "Square",
        "flagstone",
        "#cfc8b8",
        [14.0, 0.2, 14.0],
        [0.0, -0.08, 0.0],
        json!({}),
    );
    b.part(
        "Path south",
        "flagstone",
        "#cfc8b8",
        [3.4, 0.2, 18.0],
        [0.0, -0.09, 15.0],
        json!({}),
    );
    b.part(
        "Path north",
        "flagstone",
        "#cfc8b8",
        [3.4, 0.2, 14.0],
        [0.0, -0.09, -13.0],
        json!({}),
    );
    b.put("fountain", 1, [0.0; 3], 0.0);
    for (block, v, x, z, yaw) in [
        ("bench", 1, 5.4, 3.0, -120.0),
        ("bench", 2, -5.4, 3.0, 120.0),
        ("bench", 3, 5.0, -4.4, -45.0),
        ("bench", 1, -5.0, -4.4, 45.0),
        ("street-lamp", 1, -6.4, 6.4, 0.0),
        ("street-lamp", 1, 6.4, 6.4, 0.0),
        ("street-lamp", 1, -6.4, -6.4, 0.0),
        ("street-lamp", 1, 6.4, -6.4, 0.0),
        ("oak-tree", 1, 10.5, 2.0, 20.0),
        ("oak-tree", 2, -11.0, 5.0, 80.0),
        ("birch-tree", 1, -10.0, -7.0, 10.0),
        ("oak-tree", 3, 11.5, -8.5, 140.0),
        ("pine-tree", 1, 15.0, 12.0, 0.0),
        ("pine-tree", 2, -15.5, 14.0, 60.0),
        ("market-stall", 1, -8.8, -1.0, 80.0),
        ("well", 1, 9.0, 8.8, 20.0),
    ] {
        b.put(block, v, [x, 0.0, z], yaw);
    }
    // A hedge all around, with a gate in the north.
    for (from, to) in [
        ([-20.0, 0.0, 22.0], [20.0, 0.0, 22.0]),
        ([-20.0, 0.0, -18.0], [-2.3, 0.0, -18.0]),
        ([2.3, 0.0, -18.0], [20.0, 0.0, -18.0]),
        ([-20.0, 0.0, -18.0], [-20.0, 0.0, 22.0]),
        ([20.0, 0.0, -18.0], [20.0, 0.0, 22.0]),
    ] {
        b.row("garden-wall", from, to);
    }
    for s in [-1.0f32, 1.0] {
        b.part(
            "Gate/Post",
            "stone",
            "#b9b2a4",
            [0.7, 3.4, 0.7],
            [s * 2.0, 1.7, -18.0],
            json!({}),
        );
    }
    b.part(
        "Gate/Top",
        "stone",
        "#b9b2a4",
        [5.0, 0.5, 0.9],
        [0.0, 3.6, -18.0],
        json!({}),
    );
    b.part(
        "Gate/Door",
        "walnut",
        "#7a5230",
        [3.3, 3.2, 0.3],
        [0.0, 1.6, -18.0],
        json!({ "tags": "Door", "Key": "garden key", "Stays": true }),
    );
    b.op(json!({ "op": "place", "block": "key", "at": [-16.5, 0.6, -14.5], "object": { "name": "Garden key", "solid": false, "data": { "tags": "Key Spinner", "Key": "garden key" } } }));
    b.part(
        "Hill/Floor",
        "flagstone",
        "#cfc8b8",
        [6.0, 0.3, 6.0],
        [0.0, 0.0, -25.0],
        json!({}),
    );
    b.op(json!({ "op": "place", "block": "star", "at": [0.0, 1.0, -25.0], "object": { "name": "Star", "solid": false, "data": { "tags": "Goal Spinner", "Words": "You found the secret garden!" } } }));
    for i in 0..12 {
        let a = i as f32 / 12.0 * 6.283;
        b.put(
            "bush",
            1 + i % 4,
            [a.sin() * 5.2, 0.0, -25.0 + a.cos() * 5.2],
            a * 90.0,
        );
    }
    b.prize(&[
        [0.0, 0.5, 9.0],
        [0.0, 0.5, 18.0],
        [5.0, 0.5, 0.0],
        [-5.0, 0.5, 0.0],
        [0.0, 0.5, -5.2],
        [0.0, 0.5, -10.0],
        [12.0, 0.5, 5.0],
        [14.0, 0.5, -3.0],
        [-13.0, 0.5, 9.0],
        [-14.0, 0.5, 1.0],
        [-12.5, 0.5, -12.0],
        [13.0, 0.5, -14.0],
        [17.0, 0.5, 17.0],
        [-17.0, 0.5, 18.5],
        [6.0, 0.5, 13.0],
        [-6.5, 0.5, 12.0],
    ]);
    b.op(json!({ "op": "scatter", "blocks": ["oak-tree", "birch-tree", "pine-tree"], "from": [-52, -0.05, -52], "to": [52, -0.05, 52], "count": 34, "apart": 7, "clear": [{ "from": [-22, -33], "to": [22, 24] }], "variants": 3, "seed": 6 }));
}

fn blank(b: &mut Build) {
    b.roblox(
        "My Roblox game",
        [0.0, 0.1, 0.0],
        0.0,
        json!({ "scripts": ["messages.client"] }),
    );
    b.part(
        "Baseplate",
        "plain",
        "#8f979f",
        [170.0, 1.0, 170.0],
        [0.0, -0.5, 0.0],
        json!({}),
    );
}
