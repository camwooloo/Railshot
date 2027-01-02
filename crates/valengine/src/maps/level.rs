//! Where the match happens: geometry, light, player spawn and fixed bot spots. A level comes from a .map file converted by the
//! extractor or from code (the built-in rooms). To add a custom map, write one more builder and register it in `ROOMS`.
use crate::drills::DrillPlace;
use crate::maps::file::MapFile;
use crate::maps::panes::find_panes;
use crate::math::{Box3, Vec3, up, vec3};
use crate::physics::collision::{Blocks, Veil, World};
use crate::player::movement::Player;
use crate::render::air_light::AirLight;
use crate::render::glass::GlassBox;
use crate::render::renderer::Block;
use crate::render::screen::Place;
use std::path::{Path, PathBuf};

// EAresSurfaceType
const METAL: u8 = 5;
const WOOD: u8 = 6;
const GLASS: u8 = 8;
const GLASS_FLOOR: u8 = 37;

/// Text in relief floating in the air, facing -x.
#[derive(Clone, Debug, PartialEq)]
pub struct SignSpot {
    pub text: String,
    pub center: Vec3,
    pub width: f32,
    pub relief: f32,
}

/// The rhythm room: a 16:9 area in the air, facing -x, where the orbs appear and the video can play. The player walks on the
/// ground, with see-through walls at the sides and behind and an invisible one ahead; the floor goes on from it until the area,
/// only to be seen.
#[derive(Clone, Copy, Debug)]
pub struct WallScreen {
    pub area: Place,
    /// Farther away, like the screen of a cinema.
    pub video: Place,
    pub ground: Box3,
}

pub struct Level {
    pub name: String,
    /// None: the level is only made of blocks.
    pub file: Option<PathBuf>,
    /// None: drawn from blocks.
    pub map: Option<MapFile>,
    /// Where the sun is without a map.
    pub sun: Vec3,
    /// What lights weapons and people.
    pub air: AirLight,
    pub blocks: Vec<Block>,
    /// Drawn over the map.
    pub glass: Vec<GlassBox>,
    /// Invisible, stop only the player.
    pub player_walls: Vec<Box3>,
    pub blocks_world: World,
    pub start: Player,
    pub start_yaw: f32,
    /// Where the bots of `bot_spots` face: -x.
    pub bot_yaw: f32,
    /// Place of each bot, in order; empty: they roll on the map.
    pub bot_spots: Vec<Vec3>,
    pub sign: Option<SignSpot>,
    pub screen: Option<WallScreen>,
    /// The map is whole, and one part of it is used.
    pub drill: Option<DrillPlace>,
    /// Linear light; None: the renderer's own.
    pub sky_color: Option<Vec3>,
    pub is_skins_range: bool,
    /// Nobody plays here: the main menu is over it.
    pub is_menu: bool,
    /// The map is only seen: one walks on the blocks.
    pub is_backdrop: bool,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            name: String::new(),
            file: None,
            map: None,
            sun: Vec3::default(),
            air: AirLight::default(),
            blocks: Vec::new(),
            glass: Vec::new(),
            player_walls: Vec::new(),
            blocks_world: World::default(),
            start: Player::default(),
            start_yaw: 0.0,
            bot_yaw: std::f32::consts::PI,
            bot_spots: Vec::new(),
            sign: None,
            screen: None,
            drill: None,
            sky_color: None,
            is_skins_range: false,
            is_menu: false,
            is_backdrop: false,
        }
    }
}

/// From one corner to the other.
fn shape(a: [f32; 3], b: [f32; 3]) -> Box3 {
    let v = |p: [f32; 3]| vec3(p[0], p[1], p[2]);
    Box3 {
        min: v(a),
        max: v(b),
    }
}

fn training_room(level: &mut Level) {
    let (surface, pair) = (vec3(0.42, 0.44, 0.46), vec3(0.62, 0.56, 0.46));
    let (crate_, orange) = (vec3(0.25, 0.48, 0.52), vec3(0.75, 0.38, 0.16));
    let block = |a, b, color, surface| Block {
        surface,
        ..Block::new(shape(a, b), color)
    };
    level.blocks = vec![
        block([-2000., -1500., -50.], [3000., 1500., 0.], surface, 1),
        block([-2050., -1500., 0.], [-2000., 1500., 500.], pair, 1),
        block([3000., -1500., 0.], [3050., 1500., 500.], pair, 1),
        block([-2050., -1550., 0.], [3050., -1500., 500.], pair, 1),
        block([-2050., 1500., 0.], [3050., 1550., 500.], pair, 1),
        block([600., -1000., 0.], [760., -300., 300.], pair, 1),
        block([600., 300., 0.], [760., 1000., 300.], pair, 1),
        block([1300., -150., 0.], [1500., 50., 110.], crate_, METAL),
        block([1500., 250., 0.], [1700., 450., 200.], crate_, METAL),
        block([0., 700., 0.], [200., 1000., 40.], orange, WOOD),
        block([200., 700., 0.], [400., 1000., 80.], orange, WOOD),
        block([400., 700., 0.], [600., 1000., 120.], orange, WOOD),
    ];
    level.start.pos = vec3(-1200.0, 0.0, 1.0);
}

/// The sky that the built-in rooms stand in, beside the file that was asked for.
fn sky_of(level: &mut Level) {
    level.is_backdrop = true;
    level.file = level.file.as_ref().map(|f| f.with_file_name("Sky.map"));
    level.sky_color = Some(vec3(0.33, 0.42, 0.62));
}

/// Skins map: a floor of glass high in the sky of Ascent. The five bots stand side by side on a low stage, in front of the glass
/// wall where the name floats. The colors of the blocks are only seen while the sky was not read from the game.
fn skins_range(level: &mut Level) {
    const SIDE: f32 = 1600.0;
    const BACK: f32 = 2400.0;
    const BEHIND: f32 = -1000.0;
    const HIGH: f32 = 900.0;
    const RAIL: f32 = 100.0;
    const THIN: f32 = 8.0;
    const OVER: f32 = 4000.0;
    const ROW: f32 = 1500.0;
    const GAP: f32 = 240.0;
    const STEP: f32 = 12.0;
    const DEEP: f32 = 130.0;
    const HALF: f32 = GAP * 2.0 + 150.0;
    sky_of(level);
    level.is_skins_range = true;
    let mut glass = |a, b, joints, milk, surface| {
        let shape = shape(a, b);
        level.glass.push(GlassBox {
            shape,
            joints,
            milk,
        });
        level.blocks.push(Block {
            line: 0.0,
            surface,
            ..Block::new(shape, vec3(0.55, 0.68, 0.76))
        });
    };
    // the farthest first. The game has a kind of glass made to be walked on, with steps of its own
    glass(
        [BACK, -SIDE, 0.],
        [BACK + THIN, SIDE, HIGH],
        800.,
        0.,
        GLASS,
    );
    glass(
        [BEHIND, -SIDE, -20.],
        [BACK, SIDE, 0.],
        400.,
        0.02,
        GLASS_FLOOR,
    );
    glass(
        [BEHIND, -SIDE, 0.],
        [BACK, -SIDE + THIN, RAIL],
        800.,
        0.02,
        GLASS,
    );
    glass(
        [BEHIND, SIDE - THIN, 0.],
        [BACK, SIDE, RAIL],
        800.,
        0.02,
        GLASS,
    );
    glass(
        [BEHIND, -SIDE, 0.],
        [BEHIND + THIN, SIDE, RAIL],
        800.,
        0.02,
        GLASS,
    );
    glass(
        [ROW - DEEP, -HALF, 0.],
        [ROW + DEEP, HALF, STEP],
        0.,
        0.28,
        METAL,
    );
    level.player_walls = vec![
        shape([BEHIND - 40., -SIDE - 40., 0.], [BEHIND, SIDE + 40., OVER]),
        shape([BACK, -SIDE - 40., 0.], [BACK + 40., SIDE + 40., OVER]),
        shape([BEHIND, -SIDE - 40., 0.], [BACK, -SIDE, OVER]),
        shape([BEHIND, SIDE, 0.], [BACK, SIDE + 40., OVER]),
    ];
    level.start.pos = vec3(0.0, 0.0, 1.0);
    level.bot_spots = (-2..=2).map(|k| vec3(ROW, k as f32 * GAP, STEP)).collect();
    level.sun = vec3(-0.6869, 0.3760, 0.6219);
    level.sign = Some(SignSpot {
        text: "@koalabrezo".into(),
        center: vec3(BACK - 60.0, 0.0, 520.0),
        width: 1500.0,
        relief: 14.0,
    });
}

/// The place behind the main menu: the sky of the skins map, with nothing in front.
fn menu_sky(level: &mut Level) {
    sky_of(level);
    level.is_menu = true;
    level.blocks = vec![Block::new(
        shape([-100., -100., -50.], [100., 100., 0.]),
        vec3(0.55, 0.68, 0.76),
    )];
    level.start.pos = vec3(0.0, 0.0, 1.0);
}

/// Rhythm room: a platform open to the sky. The orbs appear ahead, centered at the height of the eyes. What is seen is drawn by
/// the space scene; the block here only stops the player and the bullets.
fn rhythm_room(level: &mut Level) {
    const HALF: f32 = 640.0;
    const FRONT: f32 = 800.0;
    const EYE: f32 = 175.0;
    const OVER: f32 = 900.0;
    const THICK: f32 = 40.0;
    // as wide as the area of the orbs and with its proportion; ahead, the same floor goes on, broken, until that area
    let ground = shape(
        [260.0 - HALF * 2.0 * 9.0 / 16.0, -HALF, -50.0],
        [260.0, HALF, 0.0],
    );
    let (a, b) = (ground.min, ground.max);
    level.blocks = vec![Block {
        line: 0.0,
        surface: METAL,
        ..Block::new(shape([a.x, a.y, a.z], [FRONT, b.y, 0.0]), Vec3::default())
    }];
    level.player_walls = vec![
        shape([a.x - THICK, a.y, 0.], [a.x, b.y, OVER]),
        shape([b.x, a.y, 0.], [b.x + THICK, b.y, OVER]),
        shape([a.x - THICK, a.y - THICK, 0.], [b.x + THICK, a.y, OVER]),
        shape([a.x - THICK, b.y, 0.], [b.x + THICK, b.y + THICK, OVER]),
    ];
    level.start.pos = vec3(0.0, 0.0, 1.0);
    level.sky_color = Some(Vec3::default());
    level.screen = Some(WallScreen {
        area: Place {
            center: vec3(FRONT, 0.0, EYE),
            width: HALF * 2.0,
        },
        video: Place {
            center: vec3(2000.0, 0.0, 440.0),
            width: 2720.0,
        },
        ground,
    });
}

/// A shooting range that whoever uses this crate brings along as a file of this name.
pub const OWN_RANGE: &str = "Shooting range";

/// Rooms made in code, by the file name requested, without extension.
const ROOMS: [(&str, fn(&mut Level)); 3] = [
    ("Menu", menu_sky),
    ("Skins", skins_range),
    ("Rhythm", rhythm_room),
];

/// Turns the sky so that the big islands and the golden clouds stay behind the bots, with the sun at their side.
fn place_sky(sky: &mut MapFile) {
    let (s, c) = (-45.0 * crate::math::DEGREES).sin_cos();
    let turn = |x: f32, y: f32| (x * c - y * s, x * s + y * c);
    for p in &mut sky.pieces {
        for row in 0..4 {
            (p.m[row * 4], p.m[row * 4 + 1]) = turn(p.m[row * 4], p.m[row * 4 + 1]);
        }
    }
    (sky.sun.x, sky.sun.y) = turn(sky.sun.x, sky.sun.y);
    // up here the air is clear: it shows what is below the floor
    sky.fog[0] = 0.0;
}

impl Level {
    /// Picks the built-in room for the request. A .map file starts from the training room, which stays in use if the file fails.
    pub fn new(request: &Path) -> Self {
        let mut level = Self {
            file: (!request.as_os_str().is_empty()).then(|| request.into()),
            name: request
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            ..Default::default()
        };
        let room = ROOMS.iter().find(|r| r.0 == level.name);
        if level.name == OWN_RANGE {
            level.is_skins_range = true;
            level.bot_spots = (-2..=2)
                .map(|k| vec3(1500.0, k as f32 * 240.0, 2.0))
                .collect();
        }
        room.map_or(training_room as fn(&mut Level), |r| r.1)(&mut level);
        if room.is_some() && !level.is_backdrop {
            level.file = None;
        }
        for b in &level.blocks {
            (level.blocks_world).add_box(&b.shape, Blocks::Everything, i32::from(b.surface));
        }
        for b in &level.player_walls {
            level.blocks_world.add_box(b, Blocks::Player, 1);
        }
        level.blocks_world.prepare();
        level
    }

    /// Reads the .map file. The drawing data (textures, meshes, pieces) can be dropped once the scene has it.
    pub fn load_file(&mut self) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Err("could not open the map file".into());
        };
        let mut map = MapFile::load(file)?;
        if self.is_backdrop {
            place_sky(&mut map);
        } else {
            if self.air.load(&file.with_extension("air")) {
                self.air.scale = map.indirect_light;
            }
            let panes = find_panes(&map);
            map.collision.clear(&panes);
        }
        self.sun = map.sun;
        self.map = Some(map);
        Ok(())
    }

    /// The player spawns at the first spawn point of the map.
    pub fn start_from_map(&mut self) {
        if let Some(s) = self.map.as_ref().and_then(|m| m.spawn_points.first()) {
            // they stand a little over the floor
            const OVER: f32 = 50.0;
            const UNDER: f32 = 300.0;
            let (mut at, yaw) = (s.pos, s.yaw);
            let floor = (self.world()).raycast(at + up(OVER), at - up(UNDER), true);
            if floor.found {
                at.z += OVER - (OVER + UNDER) * floor.t;
            }
            self.start.pos = at;
            self.start_yaw = yaw;
        }
    }

    /// Places in the sun and places in the shade.
    pub fn has_sun(&self) -> bool {
        self.map.is_some()
    }

    pub fn world(&self) -> &World {
        match &self.map {
            Some(m) if !self.is_backdrop => &m.collision,
            _ => &self.blocks_world,
        }
    }

    pub fn world_mut(&mut self) -> &mut World {
        match &mut self.map {
            Some(m) if !self.is_backdrop => &mut m.collision,
            _ => &mut self.blocks_world,
        }
    }

    /// The smokes in it.
    pub fn veils(&mut self) -> &mut Vec<Veil> {
        &mut self.world_mut().veils
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_hold_who_walks_in_them() {
        for (name, blocks) in [("", 12), ("Skins", 6), ("Menu", 1), ("Rhythm", 1)] {
            let level = Level::new(Path::new(name));
            assert_eq!(level.blocks.len(), blocks, "{name}");
            let p = level.start.pos;
            let below = p + vec3(0.0, 0.0, -100.0);
            assert!(level.world().raycast(p, below, false).found, "{name}");
        }
        assert!(Level::new(Path::new("maps/Rhythm.map")).file.is_none());
        let skins = Level::new(Path::new("maps/Skins.map"));
        assert_eq!(skins.file.as_deref(), Some(Path::new("maps/Sky.map")));
    }

    #[test]
    fn a_missing_map_leaves_the_training_room() {
        let mut level = Level::new(Path::new("nowhere/Bind.map"));
        assert!(level.load_file().is_err());
        assert!(!level.has_sun() && level.blocks.len() == 12);
        level.start_from_map();
        assert_eq!(level.start.pos.x, -1200.0);
    }
}
