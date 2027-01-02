//! Player movement, camera and weapon, once per frame.
use crate::app::combat::look;
use crate::app::{App, KNIFE};
use crate::math::{DEGREES, Vec3, clamp, dot, remainder, up, vec3};
use crate::player::footsteps::Foot;
use crate::player::movement::{Command, MovementSettings, STEP, step_movement};
use crate::render::renderer::Camera;
use crate::settings::keys::Action;
use crate::ui::crosshair::degrees_per_count;
use crate::weapons::recoil::ShotState;
use crate::weapons::weapon::WeaponButtons;

impl App {
    fn hands_command(&mut self) -> Command {
        let s = &self.settings;
        let sight = if self.weapon.has_scope() {
            s.scope_sens
        } else {
            s.ads_sens
        };
        let times = 1.0 + (sight - 1.0) * self.weapon.aiming();
        let g = if self.ui.shop_open {
            0.0
        } else {
            degrees_per_count(s.sens, times, self.weapon.zoom()) * DEGREES
        };
        let [x, y] = self.keys.mouse;
        self.yaw = remainder(self.yaw + x as f32 * g, 2.0 * std::f32::consts::PI);
        self.pitch = clamp(self.pitch - y as f32 * g, -1.553, 1.553);
        let k = &self.keys;
        let of = |a| f32::from(u8::from(k.valid[a]));
        let mut c = Command {
            forward: of(Action::Forward) - of(Action::Back),
            side: of(Action::Right) - of(Action::Left),
            ..Default::default()
        };
        if !self.alive {
            (c.forward, c.side) = (0.0, 0.0);
        }
        c.walk = (self.walks).step(k.valid[Action::Walk], s.toggle_walk > 0.0);
        self.slowly = c.walk;
        c.crouch = (self.crouches).step(k.valid[Action::Crouch], s.toggle_crouch > 0.0);
        if k.clicked[Action::Jump] && self.alive {
            self.jump_requested = true;
        }
        self.change_weapon_by_key();
        c
    }

    fn change_weapon_by_key(&mut self) {
        let blocked =
            self.uses_abilities() && (self.abilities.as_ref()).is_some_and(|a| a.blocks_weapons());
        if !self.has_weapons
            || self.request.reading
            || !self.alive
            || self.defuse.since.is_some()
            || blocked
        {
            return;
        }
        let clicked = self.keys.clicked;
        for (q, a) in [Action::Primary, Action::Secondary].into_iter().enumerate() {
            if clicked[a] && self.hand != q {
                self.take(q);
                break;
            }
        }
        if clicked[Action::Melee] {
            self.hand = 2;
        } else if clicked[Action::LastWeapon] {
            // with an ability in the hands, the last weapon is the one that was there before it
            let last = if self.uses_abilities() && self.ability_took {
                self.ability_hand
            } else {
                self.last_hand
            };
            if last == 2 {
                self.hand = 2;
            } else if last != self.hand && !self.loadout[last].is_empty() {
                self.take(last);
            }
        }
    }

    pub(super) fn simulate(&mut self) {
        let mut c = self.hands_command();
        self.fight.bots.rules = self.mode.bot_rules(&self.settings, self.alive);
        c.yaw = self.yaw;
        if let Some(d) = &self.fight.drill {
            c = d.steer(c);
        }
        self.step_time += f64::from(self.dt);
        self.ability_keys();
        let mut mov = self.movement.clone();
        if self.ability_in_hand() {
            mov.weapon_factor = self.abilities.as_ref().map_or(1.0, |a| a.weapon_factor());
        } else if self.hand == 2 {
            mov.weapon_factor = if self.knife.is_ready() {
                self.knife.speed()
            } else {
                1.0
            };
        } else if self.weapon.is_ready() {
            mov.weapon_factor = self.weapon.speed();
        }
        let active = self.bots_active();
        while self.step_time >= f64::from(STEP) {
            self.step_time -= f64::from(STEP);
            self.previous_player = self.player;
            c.jump = std::mem::take(&mut self.jump_requested);
            let others = if active {
                self.fight.bots.bodies(None)
            } else {
                Vec::new()
            };
            self.hold_defuse(&mut c);
            let mut pushed = c;
            self.push_abilities(&mut pushed, STEP);
            let world = self.level.world();
            step_movement(&mut self.player, &pushed, &mov, world, STEP, &others);
            self.step_abilities(&pushed);
            if let Some(d) = &mut self.fight.drill {
                d.confine(&mut self.player);
            }
            self.play_steps(&mov);
            if active {
                let f = &mut self.fight;
                (f.bots).step(
                    self.level.world(),
                    &self.player,
                    &self.movement,
                    STEP,
                    super::combat::pilot(&mut f.drill),
                );
            }
        }
        self.feel_explosion();
        self.leave_fall_zones();
        self.step_parts();
        self.look_ahead(c, &mov);
    }

    /// The camera does not wait for the next step: it follows the player moved by the time that is still to simulate.
    fn look_ahead(&mut self, mut c: Command, mov: &MovementSettings) {
        self.shown = self.player;
        if self.step_time <= 0.0 {
            return;
        }
        c.jump = self.jump_requested;
        if self.defuse.since.is_some() && self.defuse.leaves.is_none() {
            (c.forward, c.side) = (0.0, 0.0);
            c.jump = false;
            c.crouch = true;
        }
        let others = if self.bots_active() {
            self.fight.bots.bodies(None)
        } else {
            Vec::new()
        };
        let time = self.step_time as f32;
        self.push_abilities(&mut c, time);
        let world = self.level.world();
        step_movement(&mut self.shown, &c, mov, world, time, &others);
    }

    /// `otherwise`: when there is no ground below.
    pub(super) fn surface_under(&self, feet: Vec3, otherwise: i32) -> i32 {
        const FLESH: i32 = 9; // EAresSurfaceType: the food of the market, which has no step
        // what is drawn under the feet; where there is only an invisible floor, or food lying on it, that one
        let (from, until) = (feet + up(20.0), feet - up(60.0));
        let mut ground = self.level.world().raycast(from, until, false);
        if !ground.found || ground.surface == FLESH {
            ground = self.level.world().raycast(from, until, true);
        }
        let wet = self.level.puddles.raycast(from, until, false);
        // water covers the ground it is over; under a floor nobody steps on it
        if wet.found && (!ground.found || (wet.t - ground.t) * 80.0 < 1.0) {
            return wet.surface;
        }
        if ground.found {
            ground.surface
        } else {
            otherwise
        }
    }

    fn play_steps(&mut self, mov: &MovementSettings) {
        let foot = (self.footsteps).step(&self.previous_player, &self.player, mov, STEP);
        if foot == Foot::None || !self.alive {
            return;
        }
        self.ground_surface = self.surface_under(self.player.pos, self.ground_surface);
        if self.has_sound {
            let weapon = if self.hand == 2 {
                KNIFE
            } else {
                self.weapon.name()
            };
            (self.fight.surfaces).step(&mut self.sound, foot, self.ground_surface, weapon);
        }
    }

    /// Fall zone of the map, or below all of them: back to the spawn.
    fn leave_fall_zones(&mut self) {
        let p = self.player.pos;
        let mut fell = false;
        let mut bottom = self.level.start.pos.z - 2500.0;
        for q in self.level.map.iter().flat_map(|m| &m.fall_zones) {
            bottom = bottom.min(q.min.z);
            fell |= p.x > q.min.x
                && p.x < q.max.x
                && p.y > q.min.y
                && p.y < q.max.y
                && p.z < q.max.z
                && p.z + self.player.height > q.min.z;
        }
        if fell || p.z < bottom {
            self.back_to_start();
        }
    }

    pub(super) fn place_camera(&mut self) {
        if self.level.is_menu {
            // drifts over the sky
            let t = self.elapsed() as f32;
            self.camera = Camera {
                eye: up(160.0),
                yaw: 0.12 * (t * 0.05).sin(),
                tilt: 0.04,
                fov_h: 80.0,
            };
            return;
        }
        self.fight.alpha = (self.step_time / f64::from(STEP)) as f32;
        if let Some(e) = &self.editor {
            self.camera = Camera {
                eye: e.eye,
                yaw: self.yaw,
                tilt: self.pitch,
                ..Default::default()
            };
            return;
        }
        let recoil = if self.weapon.is_ready() {
            self.weapon.camera()
        } else {
            Default::default()
        };
        self.camera = Camera {
            eye: self.shown.pos + up(self.shown.eye + self.shown.smooth),
            yaw: self.yaw + recoil.lateral * DEGREES,
            tilt: (self.pitch + recoil.vertical * DEGREES).min(1.553),
            fov_h: self.zoomed_fov(),
        };
        if self.fight.bots.fallen.is_some() {
            self.leave_body();
        }
    }

    fn zoomed_fov(&self) -> f32 {
        2.0 * ((103.0 * 0.008_726_646_f32).tan() / self.weapon.zoom()).atan() * 57.295_78
    }

    /// The camera leaves the eyes and backs away from the body while it falls, on the arm of the game; the mouse still turns it. The path
    /// is the one of the game (DeathCameraSettings), in less time than the 1 s it takes and the 2.5 s until black. How far it goes comes
    /// from the only death of the game that says it (Phoenix's); how much it looks down is the original's choice.
    fn leave_body(&mut self) {
        const ARM_FROM: f32 = 50.0;
        const ARM_TO: f32 = 325.0;
        const ARM_TIME: f32 = 0.7;
        const LOOKS_DOWN: f32 = 28.0 * DEGREES;
        const OVER: f32 = 35.0;
        const PROBE: f32 = 12.0;
        let Some(body) = &self.fight.bots.fallen else {
            return;
        };
        let t = ((body.t_death + self.step_time as f32) / ARM_TIME).min(1.0);
        let r = 1.0 - t;
        // LerpToTargetCurve
        let k =
            3.0 * r * r * t * (3.0315 / 3.0) + 3.0 * r * t * t * (1.0 + 0.0396 / 3.0) + t * t * t;
        let waist = self.fight.bots.waist(body, self.fight.alpha);
        let world = self.level.world();
        let c = &mut self.camera;
        c.fov_h = 103.0;
        c.yaw = self.yaw;
        c.tilt = clamp(self.pitch - LOOKS_DOWN * k, -1.4, 0.5);
        let mut target = c.eye * (1.0 - k) + (waist + up(OVER)) * k;
        let hit = world.raycast(c.eye, target, false);
        if hit.found {
            target = c.eye + (target - c.eye) * (hit.t * 0.9);
        }
        let back = look(c.yaw, c.tilt) * -1.0;
        let arm = ARM_FROM + (ARM_TO - ARM_FROM) * k;
        let wall = world.raycast(target, target + back * (arm + PROBE), false);
        let away = if wall.found {
            ((arm + PROBE) * wall.t - PROBE).max(0.0)
        } else {
            arm
        };
        c.eye = target + back * away;
    }

    /// Of the end of the player, from 0 to 1.
    pub(super) fn darkness(&self) -> f32 {
        let fallen = self.fight.bots.fallen.as_ref();
        fallen.map_or(0.0, |f| clamp((f.t_death - 0.7) / 0.5, 0.0, 1.0))
    }

    fn hands_buttons(&self, fire: bool) -> WeaponButtons {
        let (k, s) = (&self.keys, &self.settings);
        if !self.alive {
            return WeaponButtons::default();
        }
        WeaponButtons {
            shoot: fire && self.trigger_released,
            toggle_aim: s.toggle_aim > 0.0,
            toggle_scope: s.toggle_scope > 0.0,
            reload: k.valid[Action::Reload],
            inspect: k.valid[Action::Inspect],
            aim: !self.ui.shop_open && k.valid[Action::Aim],
        }
    }

    pub(super) fn update_weapons(&mut self) {
        self.change_hand();
        let holds = self.fight.drill.as_ref().is_some_and(|d| d.holds());
        let fire = !holds && !self.ui.shop_open && self.keys.valid[Action::Fire];
        self.fight.active = self.bots_active();
        if self.fight.active {
            self.hear_steps(self.camera.eye);
            let stood = self.fight.bots.fallen.is_none();
            self.suffer(self.camera.eye);
            if stood && self.fight.bots.fallen.is_some() {
                self.place_camera(); // in this same image the eyes are already out of the head
            }
        }
        if !fire {
            self.trigger_released = true;
        }
        let buttons = self.hands_buttons(fire);
        let m = &self.movement;
        let crouched = self.player.height < m.height - 1.0;
        let speed = self.player.horizontal_speed();
        let on_ground = self.player.on_ground;
        let max_speed = m.max_speed;
        let state = |weapon_speed: f32| ShotState {
            speed: speed / (max_speed * weapon_speed),
            on_ground,
            crouched,
            aiming: false,
            ..Default::default()
        };
        let way = if crouched {
            m.crouch_factor
        } else if self.slowly {
            m.walk_factor
        } else {
            1.0
        };
        let most = max_speed * way;
        let knife_speed = if self.knife.is_ready() {
            self.knife.speed()
        } else {
            1.0
        };
        self.weapon.walking = self.shown.vel;
        (self.weapon.slowly, self.knife.slowly) = (self.slowly, self.slowly);
        self.weapon.pace = speed / (most * self.weapon.speed());
        self.knife.pace = speed / (most * knife_speed);
        if self.uses_abilities()
            && let Some(a) = &self.abilities
        {
            self.hands_pace = speed / (most * a.weapon_factor());
        }
        self.play_abilities();
        let free = self.defuse.since.is_none() && !self.ability_in_hand();
        let (eye, yaw, pitch) = (self.camera.eye, self.yaw, self.pitch);
        self.fight.blood = self.settings.blood > 0.0;
        self.fight.time = self.time;
        if self.hand == 2 && self.knife.is_ready() && free {
            self.knife.walking = self.shown.vel;
            self.knife_eye = eye;
            self.knife_dir = look(yaw, pitch);
            (self.knife).update(
                self.dt,
                &buttons,
                state(knife_speed),
                eye,
                yaw,
                pitch,
                self.level.world(),
                &mut self.sound,
                &mut self.fight,
            );
            self.after_shots();
        }
        self.weapon.infinite_reserve = self.mode.endless_reserve(&self.settings);
        if self.mode.endless_magazine(&self.settings) && self.weapon.is_ready() {
            self.weapon.bullets = self.weapon.num().magazine;
        }
        if self.hand != 2 && free {
            let speed = if self.weapon.is_ready() {
                self.weapon.num().speed
            } else {
                self.movement.weapon_factor
            };
            (self.weapon).update(
                self.dt,
                &buttons,
                state(speed),
                eye,
                yaw,
                pitch,
                self.level.world(),
                &mut self.sound,
                &mut self.fight,
            );
            self.after_shots();
        } else {
            self.weapon.rest(self.dt);
        }
        // the scope that has just opened or closed is of this same image: one frame late, the weapon came back with the view still zoomed
        if self.fight.bots.fallen.is_none() {
            self.camera.fov_h = self.zoomed_fov();
        }
        self.look_for_sun();
        if self.ui.shop_open {
            self.trigger_released = false;
        }
    }

    /// Looking for the sun through a whole map is slow: again only after some steps.
    fn look_for_sun(&mut self) {
        let eye = self.camera.eye;
        let moved = eye - self.sun_from;
        if self.level.has_sun() && dot(moved, moved) > 25.0 * 25.0 {
            let world = self.level.world();
            let hidden = world.raycast(eye, eye + self.level.sun * 30000.0, false);
            self.sun_target = if hidden.found { 0.0 } else { 1.0 };
            self.sun_from = eye;
        }
        self.sun_visible += (self.sun_target - self.sun_visible) * (self.dt * 8.0).min(1.0);
    }

    pub(super) fn flat_right(&self) -> Vec3 {
        vec3(-self.yaw.sin(), self.yaw.cos(), 0.0)
    }
}
