//! Playing: brings the world, the player and the scripts together, one fixed step at a time.

use crate::assets::Library;
use crate::discord::Presence;
use crate::player::{Input, Player};
use crate::render::View;
use crate::scene::{Material, Object, Rgb, Scene, Shape};
use crate::script::{Log, Scripts};
use crate::world::{STEP, World};
use glam::{Quat, Vec3};
use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

/// What scripts and the engine share.
pub struct Game {
    pub world: World,
    pub player: Player,
    /// A camera that a script has placed: where it is and what it looks at, before and after this step.
    pub camera: Option<[(Vec3, Vec3); 2]>,
    pub log: Log,
}

pub struct Play {
    game: Rc<RefCell<Game>>,
    scripts: Option<Scripts>,
    spare: f32,
    was_moving: bool,
}

impl Play {
    #[cfg(test)]
    pub fn new(scene: &Scene, library: Rc<Library>, folder: &Path) -> Self {
        Self::after(Presence::default(), scene, library, folder)
    }

    /// Scripts are read from `folder`. Problems in them go to the log, and the rest of the game still runs.
    /// What Discord shows and the group of players go on from the scene before.
    pub fn after(discord: Presence, scene: &Scene, library: Rc<Library>, folder: &Path) -> Self {
        let mut world = World::new(scene, library);
        world.discord = discord;
        let player = Player::new(&mut world, scene);
        world.physics.step();
        let game = Rc::new(RefCell::new(Game { world, player, camera: None, log: Log::default() }));
        let scripts = Scripts::new(&game, folder);
        Self { game, scripts, spare: 0.0, was_moving: false }
    }

    /// Start again from a changed scene without moving the player.
    pub fn rebuild(&mut self, scene: &Scene, library: Rc<Library>, folder: &Path) {
        let discord = self.game.borrow().world.discord.clone();
        let new = Play::after(discord, scene, library, folder);
        {
            let (old, mut now) = (self.game.borrow(), new.game.borrow_mut());
            now.player.resume(&old.player);
            now.world.input = old.world.input.clone();
        }
        *self = new;
    }

    pub fn game(&self) -> Ref<'_, Game> {
        self.game.borrow()
    }
    pub fn game_mut(&self) -> RefMut<'_, Game> {
        self.game.borrow_mut()
    }
    pub fn scripts(&self) -> Option<&Scripts> {
        self.scripts.as_ref()
    }

    /// Run a piece of script code in this game, for testing.
    pub fn run(&mut self, code: &str) -> Result<serde_json::Value, String> {
        if self.scripts.is_none() {
            self.scripts = Scripts::empty(&self.game);
        }
        self.scripts.as_mut().ok_or("scripts could not start")?.run(code)
    }

    pub fn look(&mut self, right: f32, down: f32) {
        self.game.borrow_mut().player.look(right, down);
    }

    pub fn update(&mut self, dt: f32, input: Input) {
        if input.jump {
            self.game.borrow_mut().player.jump();
        }
        // After a long hitch, slow down rather than try to catch up.
        self.spare = (self.spare + dt).min(STEP * 12.0);
        while self.spare >= STEP {
            self.spare -= STEP;
            self.step(input);
        }
    }

    fn step(&mut self, input: Input) {
        {
            let g = &mut *self.game.borrow_mut();
            if g.world.moving {
                self.was_moving = true;
            }
            g.world.begin_step();
            if let Some([old, new]) = &mut g.camera {
                *old = *new;
            }
        }
        // Nothing is borrowed here, because scripts use the game themselves.
        if let Some(s) = &mut self.scripts {
            s.step(STEP);
        }
        let g = &mut *self.game.borrow_mut();
        g.world.input.pressed.clear();
        g.player.step(&mut g.world, input);
        g.world.physics_step();
    }

    /// True when the picture of the objects has to be brought up to date.
    pub fn take_moved(&mut self) -> bool {
        let w = &mut self.game.borrow_mut().world;
        // Once more after everything has come to rest, so that the last blend is finished.
        let last = std::mem::take(&mut self.was_moving);
        std::mem::take(&mut w.changed) || w.moving || last
    }

    fn blend(&self) -> f32 {
        self.spare / STEP
    }

    pub fn view(&self) -> View {
        let (g, t) = (self.game.borrow(), self.blend());
        if let Some([a, b]) = g.camera {
            let (eye, target) = (a.0.lerp(b.0, t), a.1.lerp(b.1, t));
            let d = (target - eye).normalize_or(Vec3::NEG_Z);
            let yaw = if d.x.abs() + d.z.abs() < 1e-4 { 0.0 } else { (-d.x).atan2(-d.z) };
            let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin());
            return View { eye, rot, fov: g.player.settings.fov.to_radians() };
        }
        g.player.view(&g.world, t)
    }

    /// Everything to draw: the game's own objects, where they are right now, and the player's figure.
    pub fn draw<R>(&self, draw: impl FnOnce(&Scene, &HashMap<u32, (Vec3, Quat)>, &[Object]) -> R) -> R {
        let (g, t) = (&mut *self.game.borrow_mut(), self.blend());
        let mut poses = g.world.poses(t);
        let seen = g.player.seen() || g.camera.is_some() && g.player.exists();
        let (at, rot) = g.player.body(t);
        let mut parts = vec![];
        if let Some(b) = g.world.scene.player.body.and_then(|id| g.world.scene.get_mut(id)) {
            b.visible = seen;
            poses.insert(b.id, (at, rot));
        } else if seen {
            parts = figure(at, rot, g.player.settings.height, g.player.radius());
        }
        draw(&g.world.scene, &poses, &parts)
    }
}

/// A plain figure for players without a model: a rounded body with something that shows the front.
fn figure(at: Vec3, rot: Quat, height: f32, radius: f32) -> Vec<Object> {
    let (d, middle) = (radius * 2.0, height * 0.5 - radius);
    let (yaw, ..) = rot.to_euler(glam::EulerRot::YXZ);
    let part = |shape, up: f32, forward: f32, size: [f32; 3], tint: u32| Object {
        id: u32::MAX,
        shape,
        material: Material::Polymer,
        tint: Some(Rgb::hex(tint)),
        position: (at + Vec3::Y * up + rot * Vec3::NEG_Z * forward).to_array(),
        rotation: [0.0, yaw.to_degrees(), 0.0],
        size,
        ..Default::default()
    };
    vec![
        part(Shape::Cylinder, 0.0, 0.0, [d, middle * 2.0, d], 0xd8d4cc),
        part(Shape::Sphere, middle, 0.0, [d; 3], 0xd8d4cc),
        part(Shape::Sphere, -middle, 0.0, [d; 3], 0xd8d4cc),
        part(Shape::Box, middle + radius * 0.1, radius * 0.8, [d * 0.7, d * 0.25, d * 0.35], 0x2b3440),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{PlayerKind, default_room};
    use glam::Vec2;

    fn start(scene: &Scene) -> Play {
        Play::new(scene, Rc::default(), Path::new("no-scripts"))
    }
    fn run(p: &mut Play, seconds: f32, input: Input) {
        for _ in 0..(seconds * 240.0) as usize {
            p.update(1.0 / 240.0, input);
        }
    }
    fn feet(p: &Play) -> Vec3 {
        p.game().player.feet()
    }

    #[test]
    fn walks_and_is_stopped_by_walls() {
        let mut p = start(&default_room());
        run(&mut p, 0.5, Input::default());
        assert!(p.game().player.grounded() && feet(&p).y.abs() < 0.1, "stands on the floor: {:?}", feet(&p));
        let start = feet(&p);
        run(&mut p, 1.0, Input { walk: Vec2::X, ..Default::default() });
        let went = feet(&p).x - start.x;
        assert!((4.0..5.2).contains(&went), "walked {went} m in a second");
        run(&mut p, 4.0, Input { walk: Vec2::X, run: true, ..Default::default() });
        assert!(feet(&p).x < 7.0, "went through the wall: {:?}", feet(&p));
    }

    #[test]
    fn jumps_and_climbs_steps() {
        let mut p = start(&default_room());
        run(&mut p, 0.3, Input::default());
        p.update(STEP, Input { jump: true, ..Default::default() });
        let mut top = 0.0f32;
        for _ in 0..60 {
            p.update(STEP, Input::default());
            top = top.max(feet(&p).y);
        }
        assert!((0.8..1.4).contains(&top), "jumped {top} m");
        {
            let mut g = p.game_mut();
            g.player.place(Vec3::new(-5.4, 0.05, 4.8));
            g.player.yaw = std::f32::consts::PI; // Towards the steps, which rise to the south.
        }
        run(&mut p, 1.0, Input { walk: Vec2::Y, ..Default::default() });
        assert!(feet(&p).y > 0.7, "climbed to {:?}", feet(&p));
    }

    #[test]
    fn loose_things_come_to_rest() {
        let mut p = start(&default_room());
        run(&mut p, 6.0, Input::default());
        p.take_moved();
        for _ in 0..60 {
            p.update(STEP, Input::default());
            assert!(!p.take_moved(), "something keeps moving, which would redraw shadows for ever");
        }
    }

    #[test]
    fn every_kind_of_player_moves_and_is_in_view() {
        for kind in PlayerKind::ALL {
            let mut scene = default_room();
            scene.player.kind = kind;
            let mut p = start(&scene);
            run(&mut p, 0.3, Input::default());
            let before = feet(&p);
            run(&mut p, 0.5, Input { walk: Vec2::new(1.0, 0.0), ..Default::default() });
            let went = feet(&p) - before;
            if kind == PlayerKind::None {
                assert!(went.length() < 0.01, "there is no player to move");
                assert!(p.draw(|_, _, figure| figure.is_empty()));
                continue;
            }
            assert!(went.x > 1.5 && went.z.abs() < 0.05, "{kind:?} went {went:?}");
            let view = p.view();
            let middle = feet(&p) + Vec3::Y * 0.9;
            if kind == PlayerKind::FirstPerson {
                assert!(view.eye.distance(middle) < 1.0);
            } else {
                let at = view.matrix(1.6).project_point3(middle);
                assert!(at.x.abs() < 0.8 && at.y.abs() < 0.8 && at.z > 0.0, "{kind:?} is not in the picture: {at:?}");
                assert!(p.draw(|_, _, figure| !figure.is_empty()), "{kind:?} has no figure");
            }
        }
    }

    #[test]
    fn a_side_view_player_stays_in_the_plane() {
        let mut scene = default_room();
        scene.player.kind = PlayerKind::SideView;
        let mut p = start(&scene);
        run(&mut p, 1.0, Input { walk: Vec2::new(0.5, 1.0), run: true, ..Default::default() });
        assert!((feet(&p).z - scene.spawn[2]).abs() < 0.001);
    }
}
