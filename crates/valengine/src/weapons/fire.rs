//! Buttons, shots, reload, knife swings and kills.
use crate::assets::names;
use crate::audio::Speaker;
use crate::math::{DEGREES, Vec3, clamp, vec3};
use crate::physics::collision::World;
use crate::weapons::load::{ActionSound, Package};
use crate::weapons::pose::Snapshot;
use crate::weapons::recoil::ShotState;
use crate::weapons::stats::{Damage, curve_value, find_weapon};
use crate::weapons::weapon::{Bullet, Flight, SPLICE, Weapon, WeaponButtons, WeaponEvents};
use std::sync::Arc;

/// Assumption of the original: opening of the Bucky burst, which was not found in the files.
const EXPLOSION: f32 = 3.5;
/// How much faster the Odin fires, by the seconds the trigger has been down (Buff_MG_FiringRate).
const HEAT: [f32; 10] = [
    2.0,
    0.0,
    0.0,
    0.0,
    0.0,
    2.0,
    3.0,
    0.3,
    0.152_087_46,
    0.152_087_46,
];

/// Where the eye of a shot is and where it looks.
#[derive(Clone, Copy)]
struct Aims<'a> {
    eye: Vec3,
    yaw: f32,
    tilt: f32,
    world: &'a World,
}

impl Aims<'_> {
    fn turned(&self, up: f32, aside: f32) -> Vec3 {
        let g = self.yaw + aside * DEGREES;
        let h = self.tilt + up * DEGREES;
        vec3(g.cos() * h.cos(), g.sin() * h.cos(), h.sin())
    }
}

impl Weapon {
    /// Counter and effects. Gives the kill's number in the round, from 0.
    fn add_kill(&mut self) -> usize {
        self.game.total += 1;
        if self.game.loops && self.game.in_round >= 5 {
            self.game.in_round = 0;
        }
        self.game.in_round += 1;
        self.kill_fx = self.game.in_round;
        if let Some(s) = self.skin() {
            let mut fx = s.fx();
            // ORA: only the kill that ends the round swaps the variant, to the option numbered like the kills (5 or more: the first). While the
            // menu says every kill is the last one, each one brings another variant. When the option is the variant already on the weapon,
            // the next one comes. Both are the original's choice.
            if self.game.last && fx.varies() {
                let option = self.game.in_round % 5;
                let to = if option == fx.is_new {
                    option + 1
                } else {
                    option
                };
                fx.change(to, true);
            }
            fx.t_kill = 0.0;
            fx.aimed_kill = self.aim > 0.5;
        }
        let which = if self.game.last {
            names::FINAL_KILL
        } else {
            names::KILL
        };
        self.asked_fx.push((which, [0.0; 3]));
        self.show_victim();
        (self.game.in_round - 1) as usize
    }

    /// The portrait of who died, on the skins that show it.
    fn show_victim(&self) {
        if let (Some(s), Some(victim)) = (self.skin(), &self.game.victim)
            && let Some(k) = s.portrait
        {
            s.coat.replace(self.painting(), k, Some(victim.clone()));
        }
    }

    /// Only the counter and the effects of the skin: no sound, voice or banner.
    pub fn silent_kill(&mut self) {
        if self.item.is_some() {
            self.add_kill();
        }
    }

    /// One sound per consecutive kill, the skin's if it has one. `plain`: something else killed, and it is the common one.
    pub fn kill_sound(
        &mut self,
        sound: &mut dyn Speaker,
        events: &mut dyn WeaponEvents,
        head: bool,
        plain: bool,
    ) {
        if self.item.is_none() {
            return;
        }
        let kills = self.add_kill();
        let Some(item) = &self.item else { return };
        let turn = kills as i32 + 1;
        let skin = item.skin.as_ref().filter(|_| !plain);
        // the banner and its sound are those of the variant on the weapon; the kill that ends the round has already swapped it
        let line = item
            .line()
            .filter(|f| skin.is_some() && !f.kills.is_empty());
        let l = match (line, skin) {
            (Some(f), _) => &f.kills,
            (None, Some(s)) if !s.kills.is_empty() || !s.voice_lines.is_empty() => &s.kills,
            _ => &item.base.kills,
        };
        let state = skin.map_or(0, |s| s.fx().is_new);
        let played = events.kill(turn, head, state);
        if let Some(e) = l.get(kills).or(l.last()).filter(|_| !played) {
            sound.play(e, 0.0, false);
        }
        // Skin voice: the rarest line that fits. The game rolls when to speak; always trying to is the original's choice.
        let Some(s) = skin else { return };
        let tally = turn.to_string();
        let mut v: Option<&ActionSound> = None;
        for a in &s.voice {
            if a.action == tally {
                v = Some(a);
                break;
            } else if a.action == names::HEAD && head || a.action == names::KILL && v.is_none() {
                v = Some(a);
            }
        }
        if let Some(v) = v {
            events.speak(&v.sound, if turn == 5 { 3 } else { 1 });
        }
    }

    fn bullets_in_world(
        &mut self,
        bs: &mut [Bullet],
        range: f32,
        d: &Damage,
        fresh: bool,
        world: &World,
        events: &mut dyn WeaponEvents,
    ) {
        let range = range.min(20_000.0);
        for b in &mut *bs {
            b.path = events.crosses(world, b.from, b.dir, range);
        }
        events.shoot(bs, d, fresh);
        let skin = self.skin().cloned();
        let worn = skin.as_ref().map(|s| s.fx());
        for b in &*bs {
            for t in &b.path.touches {
                if b.hit.is_some_and(|at| t.dist >= at) {
                    break;
                }
                if events.impact(b, t, worn.as_deref()) {
                    continue;
                }
                let m = (b.from + b.dir * t.dist, t.n);
                if self.marks.len() < 64 {
                    self.marks.push(m);
                } else {
                    self.marks[self.next_mark % 64] = m;
                    self.next_mark += 1;
                }
            }
        }
    }

    fn fire(
        &mut self,
        alt: bool,
        e: &ShotState,
        aims: &Aims,
        sound: &mut dyn Speaker,
        events: &mut dyn WeaponEvents,
    ) {
        let Some(item) = &self.item else { return };
        let n = item.base.num.clone();
        let package = item.package(1).clone();
        let closes = item.closes();
        let t = if alt { &n.alt } else { &n.shot };
        self.bullets = (self.bullets - t.spends).max(0);
        self.shots += 1;
        let before = (!self.action.is_empty()).then(|| self.snapshot());
        if before.is_some() {
            self.was_cut = true;
        }
        self.t_shot = 0.0;
        self.t_banner_shot = -1.0;
        self.action = "";
        let kind = match (alt, e.aiming) {
            (_, true) => 1,
            (true, false) => 2,
            (false, false) => 0,
        };
        if package.ammo.on_shot[kind] {
            self.eject.push(0);
        }
        if package.ammo.hides_on_shot {
            self.shown_bullets = self.shown_bullets.min(self.bullets);
        }
        self.shot_anim = if kind == 2 && self.anim(names::SHOOT_ALT, 0).is_some() {
            names::SHOOT_ALT
        } else if kind == 1 && self.anim(names::SHOOT_AIMING, 0).is_some() {
            names::SHOOT_AIMING
        } else {
            names::SHOOT
        };
        if !e.aiming || self.shot_anim == names::SHOOT_AIMING || closes {
            self.arm_shot = self.shot_anim;
            self.t_arm_shot = 0.0;
        }
        if let Some(before) = before {
            self.stitch(&before, SPLICE, 7, 1e9);
        }
        let which = if self.shot_anim == names::SHOOT && e.aiming {
            names::SHOOT_ADDITIVE
        } else {
            self.shot_anim
        };
        self.asked_fx.push((which, self.recoil.errors(e, alt)));
        if let Some(s) = self.skin() {
            s.fx().shot_error = self.recoil.error_share(e, alt);
        }
        if let Some(item) = &self.item {
            let p = match &item.skin {
                Some(s) if s.shot[0].is_some() || !s.voice_lines.is_empty() => s,
                _ => &item.base,
            };
            let s = p.shot[kind].as_ref().or(p.shot[0].as_ref());
            if let Some(s) = item.line().and_then(|f| f.shot.as_ref()).or(s) {
                sound.play(s, 0.0, false);
            }
        }
        let of_burst = self.recoil.current_burst().round() as i32;
        let ds = self.recoil.fire(e, alt, self.shot_delay);
        let mut bs: Vec<Bullet> = ds
            .iter()
            .map(|d| Bullet {
                from: aims.eye,
                dir: aims.turned(d.vertical, d.lateral),
                ..Default::default()
            })
            .collect();
        self.bullets_in_world(&mut bs, t.range, &t.damage, true, aims.world, events);
        if self.tracers {
            self.flights.extend(bs.iter().map(|b| Flight {
                to: b.from + b.dir * b.hit.unwrap_or(b.path.until),
                alt: kind == 2,
                shot: of_burst,
            }));
        }
        if alt && n.alt_explodes && bs[0].hit.is_none() && bs[0].path.touches.is_empty() {
            // Bucky: the slug turns into fragments after 7.5 m
            let from = aims.eye + bs[0].dir * t.range;
            let shots = self.shots;
            #[allow(clippy::approx_constant)]
            let mut es: Vec<Bullet> = (0..5)
                .map(|i| {
                    let r = EXPLOSION * ((((shots * 7 + i * 3) % 11) as f32 + 1.0) / 12.0).sqrt();
                    let a = i as f32 * 1.2566 + shots as f32;
                    Bullet {
                        from,
                        dir: aims.turned(ds[0].vertical + r * a.sin(), ds[0].lateral + r * a.cos()),
                        ..Default::default()
                    }
                })
                .collect();
            self.bullets_in_world(
                &mut es,
                n.shot.range,
                &n.shot.damage,
                false,
                aims.world,
                events,
            );
        }
        if closes && e.aiming {
            // the scope waits for the whole firing state (DoesPreventZoomWhileFiring)
            self.closes = 1.0 / (n.shot.fire_rate * n.zoom_fire_rate);
        }
    }

    /// One frame with the weapon in the hand.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        b: &WeaponButtons,
        mut state: ShotState,
        eye: Vec3,
        yaw: f32,
        tilt: f32,
        world: &World,
        sound: &mut dyn Speaker,
        events: &mut dyn WeaponEvents,
    ) {
        let Some(item) = &self.item else { return };
        if self.leaving {
            self.quiet(sound);
            return;
        }
        let n = item.base.num.clone();
        let info = find_weapon(&item.name);
        let of_scope = item.lens().is_some();
        let clicked = b.shoot && !self.was_fire;
        let clicked_aim = b.aim && !self.was_aim;
        let clicked_inspect = b.inspect && !self.was_inspect;
        self.was_fire = b.shoot;
        self.was_aim = b.aim;
        self.was_inspect = b.inspect;
        self.request = if clicked {
            0.12
        } else {
            (self.request - dt).max(0.0)
        };
        self.alt_request = match info {
            Some(i) if clicked_aim => i.alt_queue,
            _ => (self.alt_request - dt).max(0.0),
        };
        self.closes = (self.closes - dt).max(0.0);
        self.pass_time(dt, yaw, tilt, &state);
        self.play_sounds(sound);
        let attached = self.reload_step(sound);
        self.action_sounds(sound);
        self.follow_banners();
        let over = match self.acting(0) {
            Some(a) => a.repeats < 0.0 && self.time(a) >= a.dur,
            None => true,
        };
        if over && !attached {
            self.cut(false);
        }

        if n.knife.exists {
            self.state = state;
            self.knife_step(dt, b, clicked_inspect, attached, events);
            return;
        }
        // Aiming: hold or toggle. Toggling goes through every zoom level; holding stays in the first one, as in the game.
        let levels = n.zoom.len();
        let toggle = if of_scope {
            b.toggle_scope
        } else {
            b.toggle_aim
        };
        if levels == 0 {
            self.wanted = 0;
        } else if self.reloading() || self.equipping() {
            if attached {
                self.wanted = 0;
            } else if !toggle {
                self.wanted = b.aim.into();
            }
        }
        if levels > 0 && !attached {
            if !toggle {
                self.wanted = b.aim.into();
            } else if clicked_aim {
                self.wanted = (self.wanted + 1) % (levels + 1);
            }
        }
        let target = self.wanted > 0 && !attached && self.closes <= 0.0;
        if target {
            if self.action == names::INSPECT {
                self.cut(true);
            }
            self.level = self.wanted - 1;
        }
        self.t_sight += dt;
        if target != self.opens {
            self.opens = target;
            self.t_sight = self.sight_swap();
            let which = if target {
                names::SIGHT_OPEN
            } else {
                names::SIGHT_CLOSE
            };
            self.asked_fx.push((which, [0.0; 3]));
        }
        let takes = n.zoom_time[usize::from(!target)].max(1e-4);
        self.aim = clamp(self.aim + if target { dt } else { -dt } / takes, 0.0, 1.0);
        self.way.step(&n, dt, target);
        self.view = self.way.at;
        state.aiming = self.aim >= 1.0;
        state.sight = self.aim;
        self.state = state;
        self.recoil.step(dt, &state);
        if attached {
            self.remaining = 0;
        }
        // As in the game, each press starts the inspection over, as long as the weapon is doing nothing else.
        if clicked_inspect && !attached && !b.shoot && self.aim <= 0.0 && !self.reloading() {
            self.start_action(names::INSPECT);
        }
        let empty = self.bullets == 0 && self.remaining == 0 && self.wait <= 0.0;
        if !attached
            && !self.reloading()
            && (b.reload && self.bullets < n.magazine || empty)
            && self.reserve > 0
        {
            self.remaining = 0;
            let whole =
                self.bullets == 0 && n.empty.exists && self.anim(names::RELOAD_EMPTY, 0).is_some();
            self.start_action(if whole {
                names::RELOAD_EMPTY
            } else {
                names::RELOAD
            });
            return;
        }

        let burst = n.alt.exists && levels > 0 && n.alt.burst > 1;
        let alt_released = n.alt.exists && levels == 0;
        if burst
            && state.aiming
            && self.remaining == 0
            && self.request > 0.0
            && !attached
            && self.wait <= dt
        {
            self.remaining = n.alt.burst;
            self.request = 0.0;
        }
        if !state.aiming {
            self.remaining = 0;
        }
        let asks = self.request > 0.0 || n.automatic && b.shoot;
        let normal = !(burst && state.aiming) && asks;
        let alternating = alt_released && self.alt_request > 0.0;
        let active = !attached && (normal || alternating || self.remaining > 0);
        // Odin: the gain grows while the trigger is down and goes away on release
        self.hot = if self.t_shot < 0.3 && b.shoot && !state.aiming {
            self.hot + dt
        } else {
            0.0
        };
        // keeps the leftover of the frame so the fire rate does not depend on the FPS
        self.wait = (self.wait - dt).max(if active { -dt } else { 0.0 });
        let aims = Aims {
            eye,
            yaw,
            tilt,
            world,
        };
        while active && self.bullets > 0 && self.wait <= 0.0 {
            self.shot_delay = clamp(-self.wait, 0.0, dt);
            if self.remaining > 0 {
                self.fire(true, &state, &aims, sound, events);
                self.remaining -= 1;
                // BurstRecoveryTime starts once the last shot's own interval is over: Bulldog 2.1 bursts per second, Stinger 2.1
                let goes_on = self.remaining > 0 && self.bullets > 0;
                self.wait += 1.0 / n.alt.fire_rate + if goes_on { 0.0 } else { n.alt.pause };
                if !goes_on {
                    self.remaining = 0;
                    break;
                }
                continue;
            }
            let alt = alternating && !normal;
            let rate = if alt {
                n.alt.fire_rate
            } else {
                n.shot.fire_rate
                    * if state.aiming {
                        n.zoom_fire_rate
                    } else if info.is_some_and(|i| i.heats) {
                        1.0 + curve_value(&HEAT, self.hot)
                    } else {
                        1.0
                    }
            };
            self.wait += 1.0 / rate;
            if alt {
                self.alt_request = 0.0;
            } else {
                self.request = 0.0;
            }
            self.fire(alt, &state, &aims, sound, events);
            if alt || !n.automatic {
                break;
            }
        }
    }

    /// Everything that only follows the time: sway, blends and what the skin does by itself.
    fn pass_time(&mut self, dt: f32, yaw: f32, tilt: f32, state: &ShotState) {
        let n = self.num();
        let (knife, pace) = (n.knife.exists, n.quick_pace);
        // The weapon's shot animation does not return to the idle pose by itself: without a splice, the whole weapon jumped about 1 degree on
        // the frame it ended (15 of the 20 weapons).
        let mut ends = 0;
        if self.action.is_empty() && self.t_shot < 90.0 {
            for im in 1..3 {
                if let Some(a) = self.anim(self.shot_anim, im)
                    && self.t_shot < a.dur
                    && self.t_shot + dt >= a.dur
                {
                    ends |= 1 << im;
                }
            }
        }
        let before = if ends != 0 {
            self.snapshot()
        } else {
            Snapshot::default()
        };
        self.apply_sway(dt, yaw, tilt, state.on_ground);
        self.run(dt);
        self.dt_fx += dt;
        let acts = if self.quick { dt * pace } else { dt };
        self.t_action += acts;
        for e in &mut self.splice {
            e.t += dt;
        }
        self.t_shot += dt;
        self.t_arm_before = if self.t_arm_shot > 0.0 {
            self.t_arm_shot
        } else {
            -1.0
        };
        self.t_arm_shot += dt;
        self.t_step += dt;
        // The idle of a knife's pieces starts over each time it comes back on screen (bReinitializeOnBecomingRelevant): its first frame is the one
        // the swings end on. Left running underneath, the Divergence cube turned at once at the end of each swing.
        let over = self.acting(1).filter(|_| knife);
        let covers = over.is_some_and(|a| a.whole() && a.left(self.t_action, 0.05) >= 1.0);
        self.t_rest = match () {
            () if covers => 0.0,
            () if knife => self.t_rest + dt,
            () => self.t_step,
        };
        // time since the weapon came to rest after an action
        self.t_idle = if self.action.is_empty() {
            self.t_idle + dt
        } else {
            0.0
        };
        if let Some(s) = self.skin() {
            let now = self.t_action;
            let turns = s
                .turns
                .iter()
                .any(|t| t.action == self.action && now >= t.at && now - acts < t.at);
            if turns {
                self.change_form();
            }
        }
        if let Some(s) = self.skin() {
            let mut fx = s.fx();
            if self.action != names::INSPECT {
                fx.inspection_cut();
            }
            fx.walk(dt);
        }
        // Movement, in FP_Core_AnimGraph: a state for standing still, one for walking and one for running, 0.3 s from one to the other, and the
        // whole over the breathing by MovementAdditiveAlpha, which has no smoothing. Its formula is native; the share of the top speed gives
        // the swing measured in a video of the game.
        let to = |x: f32, on: bool| clamp(x + if on { dt } else { -dt } / 0.3, 0.0, 1.0);
        self.moves = to(self.moves, state.on_ground && state.speed > 0.02);
        self.walks = to(self.walks, self.slowly || state.crouched);
        let m = self.moves;
        self.weight = m * m * (3.0 - 2.0 * m) * clamp(self.pace, 0.0, 1.0);
        if ends != 0 {
            self.stitch(&before, SPLICE, ends, 3.0);
            for (im, e) in self.splice.iter_mut().enumerate().skip(1) {
                if ends >> im & 1 != 0 {
                    e.of_shot = true;
                }
            }
        }
    }

    /// What was playing for an action that is over, and what the hands do to the weapon after a shot: the bolt of the Operator, the lever of
    /// the Marshal, the pump of the Bucky.
    fn play_sounds(&mut self, sound: &mut dyn Speaker) {
        self.cut_now = std::mem::take(&mut self.was_cut);
        if self.cut_now {
            for e in self.attached.drain(..) {
                sound.stop(&e);
            }
        }
        if !self.action.is_empty() {
            return;
        }
        // the action ended: what loops stops, the rest finishes by itself
        for e in std::mem::take(&mut self.attached) {
            self.leave_tail(sound, e);
        }
        if self.t_arm_shot < 90.0
            && let Some(shot) = self.anim(self.arm_shot, 0)
        {
            for (t, e) in &shot.sounds {
                if *t > self.t_arm_before && *t <= self.t_arm_shot {
                    sound.play(e, 0.0, false);
                }
            }
        }
    }

    /// The sounds of the running action up to this moment of its animation.
    fn play_until(&mut self, t: f32, sound: &mut dyn Speaker) {
        if let Some(a) = self.acting(0).cloned() {
            for (at, e) in &a.sounds {
                if *at > self.t_sound && *at <= t {
                    sound.play(e, 0.0, true);
                    self.attached.push(e.clone());
                }
            }
        }
        self.t_sound = t;
    }

    fn put_in(&mut self, most: i32) {
        let q = most
            .min(self.num().magazine - self.bullets)
            .min(self.reserve);
        self.bullets += q;
        if !self.infinite_reserve {
            self.reserve -= q;
        }
        self.full = true;
    }

    /// The reload and the sounds along the action. True: the action holds the weapon, which can do nothing else.
    fn reload_step(&mut self, sound: &mut dyn Speaker) -> bool {
        let at = self.acting(0).cloned();
        if self.reloading() {
            let r = *self.reload();
            if !r.per_bullet {
                if !self.full && self.t_action >= r.intro + r.refill {
                    self.put_in(i32::MAX);
                }
                let attached = self.t_action < r.intro + r.duration;
                if at.is_some() {
                    self.play_until(self.t_action, sound);
                }
                return attached;
            }
            if self.phase == 1 && !self.full && self.t_action >= r.refill {
                self.put_in(1);
            }
            if let Some(a) = &at {
                self.play_until(self.time(a), sound);
            }
            if self.phase == 0 && self.t_action >= r.intro {
                self.t_action -= r.intro;
                self.phase = 1;
            } else if self.phase == 1 && self.t_action >= r.duration {
                self.t_action -= r.duration;
                self.full = false;
                if self.bullets >= self.num().magazine || self.reserve <= 0 {
                    self.phase = 2;
                } else if let Some(a) = &at {
                    let t0 = std::mem::take(&mut self.t_action);
                    self.t_sound = self.time(a) - 1e-3;
                    self.t_action = t0;
                }
            }
            // bullet by bullet (Marshal and Bucky), the shot cuts the reload with what is already in
            return self.phase < 2 && !(self.bullets > 0 && self.request > 0.0);
        }
        let n = self.num();
        let comes_up = if self.quick {
            n.quick_equip * n.quick_pace
        } else if self.action == names::FAST_EQUIP {
            n.instant_equip
        } else {
            n.equip
        };
        let attached = self.equipping() && self.t_action < comes_up;
        if let Some(a) = &at {
            let mut t = self.t_action;
            if a.repeats >= 0.0 {
                // looping action: the sounds of the repeated segment return on every lap
                t = a.in_loop(t);
                if t < self.t_sound {
                    self.play_until(a.dur, sound);
                    self.t_sound = a.repeats - 1e-4;
                }
            }
            self.play_until(t, sound);
        }
        attached
    }

    /// The sounds that live as long as the action's effect.
    fn action_sounds(&mut self, sound: &mut dyn Speaker) {
        let started = self.of_action != self.action
            || !self.action.is_empty() && self.t_action < self.t_start;
        self.t_start = self.t_action;
        if !started {
            return;
        }
        if !self.of_action.is_empty() {
            self.notify(self.of_action, 0.0, self.t_banner, true);
        }
        // An effect that ends waits for its sound to finish (AddTailForSound): only what repeats without end stops with it. Cut in the middle, the
        // sounds without a tail stop, and a knife's inspection is destroyed with all it had (CancelInspect).
        let destroyed = self.num().knife.exists && self.of_action == names::INSPECT;
        for (e, tail) in std::mem::take(&mut self.sounding) {
            if self.cut_now && (destroyed || !tail) {
                sound.stop(&e);
            } else {
                self.leave_tail(sound, e);
            }
        }
        self.of_action = self.action;
        self.t_banner = -1.0;
        let Some(item) = &self.item else { return };
        if self.equipping() {
            self.shown_bullets = if item.package(1).ammo.shows { 99 } else { 0 };
            self.shown_magazine = true;
            self.shown_hold = true;
        }
        if self.action.is_empty() {
            return;
        }
        let p: &Arc<Package> = match &item.skin {
            Some(s) if s.fx().swaps(self.action) => s,
            _ => &item.base,
        };
        let now = |s: &&ActionSound| s.action == self.action;
        let of_line: Vec<&ActionSound> = item
            .line()
            .map_or(Vec::new(), |f| f.actions.iter().filter(now).collect());
        let plays = if of_line.is_empty() {
            p.of_effect.iter().filter(now).collect()
        } else {
            let luck = self
                .seed()
                .wrapping_add((self.t_action * 1e6) as u32)
                .wrapping_add((self.t_step * 1000.0) as u32);
            vec![of_line[luck as usize % of_line.len()]]
        };
        for s in plays {
            sound.play(&s.sound, s.lag, true);
            self.sounding.push((s.sound.clone(), s.tail));
        }
        for v in item.skin.iter().flat_map(|s| &s.voice).filter(now) {
            sound.play(&v.sound, 0.0, true);
            self.attached.push(v.sound.clone());
        }
    }

    /// Notifies of the action and of the shot.
    fn follow_banners(&mut self) {
        if let Some(a) = self.acting(0).cloned() {
            let t = a.in_loop(self.time(&a));
            if t < self.t_banner {
                self.t_banner = t - 1e-3;
            }
            self.notify(self.action, self.t_banner, t, false);
            self.t_banner = t;
        }
        if self.t_shot < 90.0 && self.action.is_empty() {
            self.notify(self.shot_anim, self.t_banner_shot, self.t_shot, false);
            self.t_banner_shot = self.t_shot;
        }
    }

    /// Knife swings, in Ability_Melee_Base order: the quick ones in sequence (three, or as many as the skin says) and the heavy one. After each
    /// swing the game waits a little for the next; once the wait is over, the sequence returns to the first. Holding the button keeps
    /// swinging (game inputs stay valid while the key is down). Inspecting only works while standing still.
    fn knife_step(
        &mut self,
        dt: f32,
        b: &WeaponButtons,
        clicked_inspect: bool,
        attached: bool,
        events: &mut dyn WeaponEvents,
    ) {
        const NAMES: [&str; 6] = [
            names::ATTACK1,
            names::ATTACK2,
            names::ATTACK3,
            names::ATTACK_ALT,
            names::ATTACK4,
            names::ATTACK5,
        ];
        /// Of the sequence.
        const ORDER: [usize; 5] = [0, 1, 2, 4, 5];
        const HEAVY: usize = 3;
        if attached {
            self.swing = None;
            self.next = 0;
            self.knife_wait = 0.0;
            return;
        }
        let Some(item) = &self.item else { return };
        if let Some(swing) = self.swing {
            let f = &item.num().knife;
            let g = f.swings[swing];
            self.t_swing += dt;
            if !self.did_hit && self.t_swing >= g.when {
                self.did_hit = true;
                events.swing(&g, swing);
            }
            if self.t_swing < g.lasts {
                return;
            }
            self.t_swing -= g.lasts;
            (self.next, self.knife_wait) = if swing == HEAVY {
                (0, 0.0)
            } else {
                ((self.next + 1) % item.package(1).combo, f.wait)
            };
            self.swing = None;
        } else {
            self.t_swing = 0.0;
            self.knife_wait -= dt;
            if self.knife_wait <= 0.0 {
                self.next = 0;
            }
        }
        if b.shoot || b.aim {
            let swing = if b.shoot { ORDER[self.next] } else { HEAVY };
            self.swing = Some(swing);
            self.did_hit = false;
            self.swings += 1;
            self.start_action(NAMES[swing]);
            self.t_action = self.t_swing;
        } else if clicked_inspect && self.knife_wait <= 0.0 {
            self.start_action(names::INSPECT);
        }
    }
}
