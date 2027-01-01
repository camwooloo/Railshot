//! Playing: brings the world, the player and the scripts together, one fixed step at a time.

use crate::assets::Library;
use crate::cutscene::{self, Overlay, Run};
use crate::discord::Presence;
use crate::kit;
use crate::player::{Input, Player, Pose};
use crate::render::View;
use crate::rig::Figure;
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
    /// A cutscene that plays now.
    pub cutscene: Option<Run>,
    /// How dark the picture still is after one that ended in black.
    pub black: f32,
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
        // The sounds folder is next to the scripts.
        let sounds = folder.with_file_name("sounds");
        world.own_sounds = crate::audio::files(&sounds).into_iter().map(|f| f.0).chain(crate::studio::names(&sounds)).collect();
        let player = Player::new(&mut world, scene);
        world.physics.step();
        cutscene::prepare(&mut world);
        let first = cutscene::first(&world.scene).cloned();
        let cutscene = first.map(|c| Run::new(&mut world, &c, false));
        let game = Rc::new(RefCell::new(Game { world, player, camera: None, cutscene, black: 0.0, log: Log::default() }));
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
            // One that is over doesn't start again, and one that plays goes on.
            let now = &mut *now;
            let on = old.cutscene.as_ref().filter(|r| now.cutscene.as_ref().is_some_and(|n| n.cut.name == r.cut.name)).map(|r| r.time);
            match (on, &mut now.cutscene) {
                (Some(t), Some(run)) => run.jump(&mut now.world, t),
                (None, Some(_)) => end_cutscene(now),
                _ => {}
            }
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
        let g = &mut *self.game.borrow_mut();
        if !g.cutscene.as_ref().is_some_and(|c| c.cut.films()) {
            g.player.look(right, down);
        }
    }

    pub fn update(&mut self, dt: f32, input: Input) {
        if input.jump && self.game.borrow().cutscene.is_none() {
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
        match &mut self.scripts {
            Some(s) => s.step(STEP),
            None => self.game.borrow_mut().world.post.told.clear(),
        }
        let g = &mut *self.game.borrow_mut();
        let input = if direct(g) { Input::default() } else { input };
        g.world.input.pressed.clear();
        let fallen = g.world.scene.player.body.filter(|id| g.world.has_fallen(*id) || g.world.acting).and_then(|id| g.world.object(id));
        match fallen.map(|o| o.pos()) {
            Some(at) => {
                let up = if g.world.acting { 0.0 } else { g.player.settings.height * 0.35 };
                g.player.carry(&mut g.world, at + Vec3::Y * up);
            }
            None => g.player.step(&mut g.world, input),
        }
        g.world.physics_step();
        let stand = stand(g, 1.0);
        let film = g.cutscene.as_ref().and_then(|c| c.view(&g.world, 1.0)).map(|v| v.eye);
        let eye = film.or(g.camera.map(|c| c[1].0)).unwrap_or(g.player.feet());
        g.world.animate((g.player.velocity, g.player.grounded()), stand, eye);
    }

    /// True when the picture of the objects has to be brought up to date.
    pub fn take_moved(&mut self) -> bool {
        let w = &mut self.game.borrow_mut().world;
        // Once more after everything has come to rest, so that the last blend is finished.
        let last = std::mem::take(&mut self.was_moving);
        std::mem::take(&mut w.changed) || w.moving || last
    }

    /// What a cutscene paints over the picture.
    pub fn overlay(&self) -> Overlay {
        let g = self.game.borrow();
        g.cutscene.as_ref().map_or(Overlay { black: g.black, ..Default::default() }, Run::overlay)
    }

    fn blend(&self) -> f32 {
        self.spare / STEP
    }

    pub fn view(&self) -> View {
        let (g, t) = (self.game.borrow(), self.blend());
        if let Some(v) = g.cutscene.as_ref().and_then(|c| c.view(&g.world, t)) {
            return View { rot: v.rot * g.player.shaking(t), ..v };
        }
        if let Some([a, b]) = g.camera {
            let (eye, target) = (a.0.lerp(b.0, t), a.1.lerp(b.1, t));
            let d = (target - eye).normalize_or(Vec3::NEG_Z);
            let yaw = if d.x.abs() + d.z.abs() < 1e-4 { 0.0 } else { (-d.x).atan2(-d.z) };
            let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(d.y.clamp(-1.0, 1.0).asin());
            return View { eye, rot: rot * g.player.shaking(t), fov: g.player.settings.fov.to_radians() };
        }
        g.player.view(&g.world, t)
    }

    /// Everything to draw: the game's own objects, where they are right now, and the player's figure.
    pub fn draw<R>(&self, draw: impl FnOnce(&Scene, &HashMap<u32, (Vec3, Quat)>, &HashMap<u32, (Figure, crate::rig::Face)>, &[Object]) -> R) -> R {
        let (g, t) = (&mut *self.game.borrow_mut(), self.blend());
        let mut poses = g.world.poses(t);
        let film = g.cutscene.as_ref().filter(|c| c.cut.films()).map(|c| c.cut.show_player);
        let seen = film.map_or(g.player.seen() || g.camera.is_some(), |show| show && g.player.seen() || g.world.acting) && g.player.exists();
        let (at, rot) = g.player.body(t);
        let mut parts = vec![];
        if let Some(b) = g.world.scene.player.body.and_then(|id| g.world.scene.get_mut(id)) {
            b.visible = seen;
            let id = b.id;
            if !g.world.has_fallen(id) && !g.world.acting {
                poses.insert(id, stand(g, t));
            }
        } else if seen {
            let s = &g.player.settings;
            parts = person(at, rot, s.height, s.outfit, g.player.pose(t), &g.world.library).unwrap_or_else(|| figure(at, rot, s.height, g.player.radius()));
        }
        parts.extend(g.world.sparks.iter().map(|s| Object {
            id: u32::MAX,
            shape: Shape::Crystal,
            material: Material::Glowing,
            tint: Some(s.color),
            glow: 2.5,
            position: s.old.lerp(s.at, t).to_array(),
            rotation: [s.left * 500.0, s.left * 300.0, 0.0],
            size: [(s.size * (s.left / s.life).sqrt()).max(0.005); 3],
            solid: false,
            ..Default::default()
        }));
        draw(&g.world.scene, &poses, &g.world.figures(t), &parts)
    }
}

/// Start, step and end cutscenes. Returns whether one has the player stand still.
fn direct(g: &mut Game) -> bool {
    match g.world.post.ask.take() {
        Some(Some(name)) => {
            end_cutscene(g);
            if let Some(c) = g.world.scene.cutscenes.iter().find(|c| c.name == name).cloned() {
                g.cutscene = Some(Run::new(&mut g.world, &c, false));
            }
        }
        Some(None) => end_cutscene(g),
        None => {}
    }
    g.black = (g.black - STEP * 1.6).max(0.0);
    let Some(run) = &mut g.cutscene else { return false };
    let skip = run.cut.skip && run.time > 0.3 && ["space", "enter"].iter().any(|k| g.world.input.pressed.contains(*k));
    g.world.acting = g.world.scene.player.body.is_some_and(|b| run.moves(b));
    if !run.step(&mut g.world) || skip {
        end_cutscene(g);
    }
    true
}

fn end_cutscene(g: &mut Game) {
    let Some(run) = g.cutscene.take() else { return };
    g.black = run.overlay().black;
    run.finish(&mut g.world);
    if std::mem::take(&mut g.world.acting)
        && let Some(i) = g.world.scene.player.body.and_then(|b| g.world.at(b))
    {
        // The player goes on from where the cutscene has left them.
        let (at, turn) = g.world.things[i].new;
        g.player.get_up(at - Vec3::Y * g.world.scene.objects[i].size[1] * 0.5, turn * Vec3::Z);
    }
}

/// Where the object is that shows the player.
fn stand(g: &Game, t: f32) -> (Vec3, Quat) {
    let (mut at, mut rot) = g.player.body(t);
    if let Some(b) = g.world.scene.player.body.and_then(|id| g.world.scene.get(id))
        && g.world.library.rig(b).is_some()
    {
        // Characters look towards +Z in their files, and players walk towards -Z. Their feet are on the ground.
        rot *= Quat::from_rotation_y(std::f32::consts::PI);
        at.y += (b.size[1] - g.player.settings.height) * 0.5;
    }
    (at, rot)
}

/// The names of the models that the walking player is made of.
pub fn person_parts(outfit: u32) -> impl Iterator<Item = String> {
    kit::people::PARTS.iter().map(move |p| kit::model_name(p, outfit))
}

/// Somebody who walks, runs and jumps. Nothing when the parts aren't loaded.
fn person(middle: Vec3, rot: Quat, height: f32, outfit: u32, p: Pose, library: &Library) -> Option<Vec<Object>> {
    use kit::people::*;
    use std::f32::consts::PI;
    let k = height / 1.8;
    let turn = Quat::from_rotation_x;
    // Parts look towards +Z, and players walk towards -Z.
    let ahead = rot * Quat::from_rotation_y(PI);
    let ground = 1.0 - p.air;
    let run = ((p.swing - 0.55) / 0.8).clamp(0.0, 1.0);
    let go = p.swing.min(1.0) * ground;
    // Thigh and knee of a leg. The knee only bends while the foot is off the ground.
    let bend = |phase: f32| {
        let lift = (phase + 0.55).cos().max(0.0);
        let walk = (go * (0.42 + 0.33 * run) * phase.sin() + 0.1 * run * go, go * (0.62 + 0.95 * run) * lift + 0.12 * go);
        (walk.0, walk.1)
    };
    let (mut left, mut right) = (bend(p.cycle), bend(p.cycle + PI));
    // In the air one knee comes up, and before landing both legs reach down.
    let (tuck, reach) = (p.air * (0.55 + 0.45 * p.rise), p.air * (0.5 - 0.5 * p.rise));
    left = (left.0 + tuck * 1.05 + reach * 0.35, left.1 + tuck * 1.35 + reach * 0.45);
    right = (right.0 - tuck * 0.15 + reach * 0.12, right.1 + tuck * 0.85 + reach * 0.5);
    let crouch = (p.dip * 3.2).min(0.8);
    left = (left.0 + crouch, left.1 + crouch * 2.0);
    right = (right.0 + crouch, right.1 + crouch * 2.0);
    // The hips are as high as the leg that stands lets them be, so feet never sink into the ground or float.
    let long = |(hip, knee): (f32, f32)| THIGH * hip.cos() + SHIN * (hip - knee).cos();
    let hop = go * run * 0.05 * (0.5 - 0.5 * (p.cycle * 2.0 + 0.6).cos());
    let hips = long(left).max(long(right)) * ground + (THIGH + SHIN) * p.air + hop;
    let drop = hips - (THIGH + SHIN);
    let lean = turn(0.05 * go + 0.17 * run * go + crouch * 0.35 - 0.1 * p.air * p.rise);
    let twist = Quat::from_rotation_y((0.1 + 0.08 * run) * go * p.cycle.sin());
    // Everything above the hips turns around them.
    let waist = Vec3::Y * HIP.y;
    let above = lean * twist;
    let chest = |at: Vec3| waist + Vec3::Y * drop + above * (at - waist);
    let mut all = Vec::with_capacity(11);
    let foot = middle - Vec3::Y * (height * 0.5);
    let mut put = |part: usize, joint: Vec3, turned: Quat| -> Option<()> {
        let name = kit::model_name(PARTS[part], outfit);
        let m = &library.models[library.find(&name)?].1;
        let r = ahead * turned;
        let at = foot + ahead * (joint * k) + r * (m.centre * k);
        let (y, x, z) = r.to_euler(glam::EulerRot::YXZ);
        all.push(Object {
            id: u32::MAX,
            shape: Shape::Model,
            model: Some(name),
            material: Material::Plain,
            position: at.to_array(),
            rotation: [x, y, z].map(f32::to_degrees),
            size: (m.size * k).to_array(),
            ..Default::default()
        });
        Some(())
    };
    put(1, chest(Vec3::ZERO), above)?;
    put(0, chest(NECK), lean.slerp(Quat::IDENTITY, 0.6) * Quat::from_rotation_y(p.head) * turn(-0.08 * run * go))?;
    for (side, leg, phase) in [(1.0f32, left, p.cycle + PI), (-1.0, right, p.cycle)] {
        let mirror = Vec3::new(side, 1.0, 1.0);
        // Turning around X by a negative angle swings a hanging leg forwards.
        let hip = Vec3::Y * drop + HIP * mirror;
        let thigh = turn(-leg.0);
        put(4, hip, thigh)?;
        put(5, hip + thigh * Vec3::NEG_Y * THIGH, turn(leg.1 - leg.0))?;
        // Arms swing against the legs, bent while running, and go up in the air.
        let swing = go * (0.42 + 0.35 * run) * phase.sin();
        let out = 0.1 + 0.06 * run * go + p.air * (0.75 + 0.45 * reach);
        let upper = above * Quat::from_rotation_z(side * out) * turn(-swing - 0.25 * p.air + 0.12 * run * go);
        let shoulder = chest(SHOULDER * mirror);
        put(2, shoulder, upper)?;
        let elbow = 0.18 + 0.2 * go + 1.15 * run * go + 0.55 * p.air + 0.25 * go * phase.sin().max(0.0);
        put(3, shoulder + upper * Vec3::NEG_Y * UPPER_ARM, upper * turn(-elbow))?;
    }
    Some(all)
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

    /// How high the player gets with a jump, and with one more in the air when `again` is set.
    fn height_of_jump(jumps: u32, let_go: bool, again: bool) -> f32 {
        let mut scene = default_room();
        scene.player.jumps = jumps;
        let mut p = start(&scene);
        run(&mut p, 0.3, Input::default());
        p.update(STEP, Input { jump: true, ..Default::default() });
        let mut top = 0.0f32;
        for i in 0..150 {
            p.update(STEP, Input { let_go: let_go && i > 5, jump: again && i == 38, ..Default::default() });
            top = top.max(feet(&p).y);
        }
        top
    }

    #[test]
    fn jumps_can_be_short_and_double() {
        let (full, short) = (height_of_jump(1, false, false), height_of_jump(1, true, false));
        assert!((1.0..1.2).contains(&full), "jumped {full} m");
        assert!(short < full * 0.7 && short > 0.2, "a short jump went {short} m of {full} m");
        assert!(height_of_jump(2, false, true) > full * 1.6, "the second jump did nothing");
        assert!(height_of_jump(1, false, true) < full * 1.05, "jumped in the air without being allowed to");
    }

    #[test]
    fn starts_and_stops_quickly() {
        let mut p = start(&default_room());
        run(&mut p, 0.3, Input::default());
        run(&mut p, 0.2, Input { walk: Vec2::X, ..Default::default() });
        assert!(p.game().player.speed() > 4.7, "only {} m/s after 0.2 s", p.game().player.speed());
        let before = feet(&p);
        run(&mut p, 0.3, Input::default());
        assert!(p.game().player.speed() < 0.05 && feet(&p).distance(before) < 0.45, "slid {} m", feet(&p).distance(before));
    }

    #[test]
    fn a_throw_keeps_its_speed_in_the_air() {
        let mut p = start(&default_room());
        run(&mut p, 0.3, Input::default());
        p.game_mut().player.launch(Vec3::new(9.0, 5.0, 0.0));
        run(&mut p, 0.25, Input::default());
        assert!(p.game().player.speed() > 7.0, "slowed down to {}", p.game().player.speed());
    }

    #[test]
    fn steps_landings_and_bumps_are_heard() {
        let mut p = start(&default_room());
        run(&mut p, 0.6, Input::default());
        run(&mut p, 1.0, Input { walk: Vec2::X, ..Default::default() });
        p.update(STEP, Input { jump: true, ..Default::default() });
        run(&mut p, 1.2, Input::default());
        let g = p.game();
        let count = |start: &str| g.world.sounds.iter().filter(|s| s.name.starts_with(start)).count();
        assert!((2..=5).contains(&count("step/")), "{:?}", g.world.heard);
        assert_eq!((count("jump"), count("land/")), (1, 1), "{:?}", g.world.heard);
        for s in &g.world.sounds {
            assert!(crate::sound::info(&s.name).is_some(), "there is no sound {}", s.name);
        }
    }

    #[test]
    fn falling_things_are_heard_and_then_quiet() {
        let mut scene = default_room();
        let ball = Object { shape: Shape::Sphere, material: Material::Steel, dynamic: true, position: [0.0, 2.5, 0.0], size: [0.4; 3], ..Default::default() };
        scene.add(ball);
        let mut p = start(&scene);
        run(&mut p, 5.0, Input::default());
        let heard = p.game().world.sounds.iter().filter(|s| s.name == "hit/metal").count();
        assert!((1..12).contains(&heard), "{heard} bumps");
        p.game_mut().world.sounds.clear();
        run(&mut p, 2.0, Input::default());
        assert!(p.game().world.sounds.is_empty(), "something at rest makes a noise: {:?}", p.game().world.sounds);
    }

    #[test]
    fn cameras_come_to_rest_on_the_player() {
        for kind in PlayerKind::ALL {
            let mut scene = default_room();
            scene.player.kind = kind;
            let mut p = start(&scene);
            run(&mut p, 1.0, Input { walk: Vec2::X, run: true, ..Default::default() });
            p.game_mut().player.shake(1.0);
            run(&mut p, 4.0, Input::default());
            let moving = p.view();
            p.game_mut().player.settings.camera_motion = 0.0;
            let still = p.view();
            assert!(moving.eye.distance(still.eye) < 0.02 && moving.rot.angle_between(still.rot) < 0.01, "{kind:?}: {:?} {:?}", moving.eye, still.eye);
        }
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
                assert!(p.draw(|_, _, _, figure| figure.is_empty()));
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
                assert!(p.draw(|_, _, _, figure| !figure.is_empty()), "{kind:?} has no figure");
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
