//! Recoil and spread of any weapon. Angles in degrees. Independent of window and video.
//! The numbers and curves come from the game files.
use super::stats::{Curve, Fit4, Kick, Stability, WeaponStats, curve_or, curve_value};
use crate::random::Random;
use std::sync::Arc;

/// `speed`: fraction of the maximum with the weapon in hand; `aiming`: sight fully open; `sight`: 0 released to 1 aiming.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotState {
    pub speed: f32,
    pub on_ground: bool,
    pub crouched: bool,
    pub aiming: bool,
    pub on_rope: bool,
    pub sight: f32,
}

impl Default for ShotState {
    fn default() -> Self {
        Self {
            speed: 0.0,
            on_ground: true,
            crouched: false,
            aiming: false,
            on_rope: false,
            sight: 0.0,
        }
    }
}

/// Positive: up and to the right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deviation {
    pub vertical: f32,
    pub lateral: f32,
}

// EAresStabilityType: Walking, Running, Jumping, Crouching, OnAscender
const WALKING: usize = 0;
const RUNNING: usize = 1;
const IN_AIR: usize = 2;
const CROUCHED: usize = 3;
const ON_ROPE: usize = 4;
/// The original's choice: how long it takes to fade what the file says vanishes at once.
const SMOOTH: f32 = 0.2;
/// Whoever stopped running still counts as running for 40 ms.
const RUN_MEMORY: f32 = 0.04;

/// Each set of the game remembers only its own shots.
#[derive(Clone, Copy, Debug)]
struct Memory {
    /// Burst bullets after the last shot.
    n: f32,
    bank: f32,
    since_shot: f32,
    interval: f32,
    move_error: f32,
    times_v: f32,
    times_l: f32,
    side: f32,
    side_of: f32,
    since_swap: f32,
    chance: f32,
    /// Values at the instant of the shot (burst, error, vertical, lateral).
    from: [f32; 4],
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            n: 0.0,
            bank: 0.0,
            since_shot: 99.0,
            interval: 0.1,
            move_error: 0.0,
            times_v: 1.0,
            times_l: 1.0,
            side: 1.0,
            side_of: 1.0,
            since_swap: 99.0,
            chance: 0.0,
            from: [0.0; 4],
        }
    }
}

/// Whatever would change the view at once (recoil the file says returns in zero time, new shot with another set) starts from where it
/// was and fades in `SMOOTH`.
#[derive(Clone, Copy, Debug)]
struct Rest {
    v: Deviation,
    t: f32,
}

impl Default for Rest {
    fn default() -> Self {
        Self {
            v: Deviation::default(),
            t: 9.0,
        }
    }
}

impl Rest {
    fn now(&self) -> Deviation {
        if self.t >= SMOOTH {
            return Deviation::default();
        }
        let x = self.t / SMOOTH;
        let k = 1.0 - x * x * x * (10.0 - 15.0 * x + 6.0 * x * x);
        Deviation {
            vertical: self.v.vertical * k,
            lateral: self.v.lateral * k,
        }
    }

    fn sum(&mut self, before: Deviation, after: Deviation) {
        let a = self.now();
        self.v = Deviation {
            vertical: a.vertical + before.vertical - after.vertical,
            lateral: a.lateral + before.lateral - after.lateral,
        };
        self.t = 0.0;
    }
}

#[derive(Clone)]
pub struct Recoil {
    stats: Arc<WeaponStats>,
    memory: [Memory; 3],
    active: usize,
    since_ground: f32,
    since_run: f32,
    in_air: bool,
    shot_aim: f32,
    /// `sight_kick()` when the last shot came.
    sight_from: f32,
    /// The scope closed after the last shot.
    left_scope: bool,
    cam_rest: Rest,
    weapon_rest: Rest,
    random: Random,
}

fn way(kind: i32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    match kind {
        1 => x * x,
        2 => 1.0 - (1.0 - x) * (1.0 - x),
        3 if x < 0.5 => 2.0 * x * x,
        3 => 1.0 - 2.0 * (1.0 - x) * (1.0 - x),
        _ => x,
    }
}

fn movement_error(s: &Stability, e: &ShotState, i: usize) -> f32 {
    let on_rope = e.on_rope && !s.movement[ON_ROPE].is_empty();
    curve_value(&s.movement[if on_rope { ON_ROPE } else { i }], e.speed)
}

/// Crouched and walking, the multiplier goes from the crouched one to the walking one.
fn of_state(a: &Fit4, i: usize, v: f32) -> f32 {
    if i == CROUCHED {
        a.state[CROUCHED] + (a.state[WALKING] - a.state[CROUCHED]) * curve_value(&a.blend, v)
    } else {
        a.state[i]
    }
}

/// Decrease per second of (value * proportional + fixed), solved exactly so it does not depend on the FPS.
fn decay(v: f32, proportional: f32, pinned: f32, dt: f32) -> f32 {
    if proportional < 1e-4 {
        return v - pinned * dt;
    }
    let p = pinned / proportional;
    (v + p) * (-proportional * dt).exp() - p
}

fn runs_from(c: &Curve) -> f32 {
    if c.is_empty() { 0.601 } else { c[1] }
}

impl Recoil {
    pub fn new(stats: Arc<WeaponStats>) -> Self {
        Self {
            stats,
            memory: Default::default(),
            active: 0,
            since_ground: 99.0,
            since_run: 99.0,
            in_air: false,
            shot_aim: 0.0,
            sight_from: 0.0,
            left_scope: false,
            cam_rest: Rest::default(),
            weapon_rest: Rest::default(),
            random: Random::new(1),
        }
    }

    /// Goes on with the numbers of another weapon.
    pub fn take(&mut self, stats: Arc<WeaponStats>) {
        self.stats = stats;
    }

    pub fn stats(&self) -> &Arc<WeaponStats> {
        &self.stats
    }

    pub fn reset(&mut self, seed: u32) {
        *self = Self::new(self.stats.clone());
        self.random.seed(seed);
        for m in &mut self.memory {
            m.side = if self.random.bits() & 1 != 0 {
                1.0
            } else {
                -1.0
            };
            m.side_of = m.side;
        }
    }

    fn which(&self, e: &ShotState, alt: bool) -> usize {
        if alt && self.stats.alt_stability.exists {
            2
        } else if e.aiming && self.stats.sight.exists {
            1
        } else {
            0
        }
    }

    fn stability_of(&self, k: usize) -> &Stability {
        match k {
            2 => &self.stats.alt_stability,
            1 => &self.stats.sight,
            _ => &self.stats.released,
        }
    }

    fn shown(&self) -> &Kick {
        if self.active == 2 {
            &self.stats.alt_kick
        } else {
            &self.stats.kick
        }
    }

    fn state(&self, s: &Stability, e: &ShotState) -> usize {
        if e.on_rope && !s.movement[ON_ROPE].is_empty() {
            WALKING // the multipliers of both are the same
        } else if !e.on_ground {
            IN_AIR
        } else if e.crouched {
            CROUCHED
        } else if e.speed >= runs_from(&s.movement[RUNNING]) || self.since_run < RUN_MEMORY {
            RUNNING
        } else {
            WALKING
        }
    }

    /// The shot takes the burst from the previous value to the next within the fire interval; the return only starts when it ends.
    fn rises(&self, k: usize) -> f32 {
        let m = &self.memory[k];
        (m.since_shot / m.interval).clamp(0.0, 1.0)
    }

    /// How much of the return is done (without the shape).
    fn recovery(&self, k: usize) -> f32 {
        let m = &self.memory[k];
        let s = self.stability_of(k);
        let t = m.since_shot - m.interval;
        if m.n <= 0.0 {
            return 1.0;
        }
        if t <= 0.0 {
            return 0.0;
        }
        let lasts = curve_or(&s.recovery, m.n, s.fixed_return);
        if lasts < 1e-4 {
            1.0
        } else {
            (t / lasts).min(1.0)
        }
    }

    fn between(&self, k: usize, from: f32, until: f32, zero: f32) -> f32 {
        let s = self.stability_of(k);
        let x = self.rises(k);
        if x < 1.0 {
            from + (until - from) * way(s.way_up, x)
        } else {
            until + (zero - until) * way(s.way_down, self.recovery(k))
        }
    }

    fn index(&self, k: usize) -> f32 {
        let m = &self.memory[k];
        self.between(k, m.from[0], m.n, 0.0)
    }

    pub fn burst(&self, k: usize) -> f32 {
        self.index(k)
    }

    pub fn current_burst(&self) -> f32 {
        self.index(self.active)
    }

    /// The side switch takes the file's time, fast at the start.
    fn side_now(&self, k: usize) -> f32 {
        let m = &self.memory[k];
        m.side_of + (m.side - m.side_of) * way(2, m.since_swap / self.stability_of(k).swap_time)
    }

    fn recoil_of(&self, k: usize) -> Deviation {
        let s = self.stability_of(k);
        let m = &self.memory[k];
        Deviation {
            vertical: self.between(
                k,
                m.from[2],
                curve_value(&s.vertical, m.n),
                curve_value(&s.vertical, 0.0),
            ) * m.times_v,
            lateral: self.between(
                k,
                m.from[3],
                curve_value(&s.lateral, m.n),
                curve_value(&s.lateral, 0.0),
            ) * m.times_l
                * self.side_now(k),
        }
    }

    /// Where the bullet goes, without the roll.
    pub fn recoil(&self, e: &ShotState, alt: bool) -> Deviation {
        self.recoil_of(self.which(e, alt))
    }

    /// 0 to 1, up to the largest opening of the burst.
    /// Assumption: the game keeps this number in its code. The current opening is taken over the one at the end of a burst.
    pub fn error_share(&self, e: &ShotState, alt: bool) -> f32 {
        let most = curve_value(&self.stability_of(self.which(e, alt)).error, 100.0);
        if most > 0.0 {
            (self.error(e, alt) / most).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// From shots only, from movement only and total.
    pub fn errors(&self, e: &ShotState, alt: bool) -> [f32; 3] {
        let k = self.which(e, alt);
        let s = self.stability_of(k);
        let moving = self.memory[k]
            .move_error
            .max(movement_error(s, e, self.state(s, e)));
        let total = self.error(e, alt);
        [(total - moving).max(0.0), moving, total]
    }

    /// Current maximum opening of the cone.
    pub fn error(&self, e: &ShotState, alt: bool) -> f32 {
        let k = self.which(e, alt);
        let s = self.stability_of(k);
        let m = &self.memory[k];
        let i = self.state(s, e);
        let mut v = self.between(
            k,
            m.from[1],
            curve_value(&s.error, m.n),
            curve_value(&s.error, 0.0),
        );
        if e.aiming {
            v = (v * s.a_error.sight[i] + s.a_error.sight_sum[i]).max(0.0);
        }
        // After the jump part of the air error is left, and it fades along the landing curve.
        let landed = if e.on_ground {
            curve_value(&s.falloff, self.since_ground) * curve_value(&s.movement[IN_AIR], 0.0)
        } else {
            0.0
        };
        v * of_state(&s.a_error, i, e.speed) + m.move_error.max(movement_error(s, e, i)) + landed
    }

    /// Opening of the first shot in this state, without the movement part.
    pub fn still_error(&self, e: &ShotState) -> f32 {
        let s = self.stability_of(self.which(e, false));
        let i = self.state(s, e);
        let mut v = curve_value(&s.error, 0.0);
        if e.aiming {
            v = (v * s.a_error.sight[i] + s.a_error.sight_sum[i]).max(0.0);
        }
        v * of_state(&s.a_error, i, e.speed)
    }

    pub fn crosshair_opacity(&self) -> f32 {
        curve_or(
            &self.stats.opacity,
            self.recoil_of(self.active).vertical,
            1.0,
        )
        .clamp(0.0, 1.0)
    }

    /// Kick: on each shot the view jumps and returns within the fire interval. Its size follows the recoil already accumulated, clamped
    /// between the weapon's minimum and maximum.
    fn kick(&self) -> Deviation {
        let m = &self.memory[self.active];
        let x = m.since_shot / m.interval;
        if m.n <= 0.0 || x >= 1.0 {
            return Deviation::default();
        }
        let s = self.stability_of(self.active);
        let shown = self.shown();
        let t = &shown.size;
        let v = curve_value(&s.vertical, m.n) * m.times_v;
        let l = curve_value(&s.lateral, m.n) * m.times_l * self.side_now(self.active);
        let held = |q: f32, lo: f32, hi: f32| lo.max(q.abs().min(hi)).copysign(q);
        let sideways = if shown.lateral.is_empty() {
            &shown.vertical
        } else {
            &shown.lateral
        };
        Deviation {
            vertical: held(v, t[0], t[1]) * curve_value(&shown.vertical, x),
            lateral: held(l, t[2], t[3]) * curve_value(sideways, x),
        }
    }

    fn shown_recoil(&self) -> Deviation {
        if self.left_scope {
            Deviation::default()
        } else {
            self.recoil_of(self.active)
        }
    }

    /// Read from the code of the game: the view is the aim, the part of the recoil it follows and the whole kick, scoped or not. What
    /// AdsCameraPopTuning says is how much of that kick the weapon goes along with while aiming, never the view.
    fn raw_camera(&self) -> Deviation {
        let (r, p, follows) = (self.shown_recoil(), self.kick(), self.shown().follows);
        Deviation {
            vertical: r.vertical * follows[0] + p.vertical,
            lateral: r.lateral * follows[1] + p.lateral,
        }
    }

    /// Seen from the view: the weapon aims where the bullet goes.
    fn raw_weapon(&self) -> Deviation {
        let (r, p, follows, t) = (
            self.shown_recoil(),
            self.kick(),
            self.shown().follows,
            self.shown().size,
        );
        Deviation {
            vertical: r.vertical * (1.0 - follows[0]) + p.vertical * (t[4] - 1.0),
            lateral: r.lateral * (1.0 - follows[1]) + p.lateral * (t[5] - 1.0),
        }
    }

    /// How far the view leaves its place: part of the recoil, plus the kick of the last shot.
    pub fn camera(&self) -> Deviation {
        let (c, r) = (self.raw_camera(), self.cam_rest.now());
        Deviation {
            vertical: c.vertical + r.vertical,
            lateral: c.lateral + r.lateral,
        }
    }

    /// How much the weapon turns beyond the camera while aiming: the aim point shows where the bullet goes.
    pub fn weapon(&self, sight: f32) -> Deviation {
        let (c, r) = (self.raw_weapon(), self.weapon_rest.now());
        Deviation {
            vertical: sight * (c.vertical + r.vertical),
            lateral: sight * (c.lateral + r.lateral),
        }
    }

    /// cm the last shot takes the weapon away from the eye; only shots with the sight fully open.
    ///
    /// Each shot throws the weapon back from its place and the curve returns it. The curve covers the interval of the shot plus the
    /// return of the recoil, which grows during the burst: measured on footage of the game (the file only has the curve), to within a
    /// pixel or two. A shot before the weapon is back starts from where it is: it would jump forward for one frame.
    pub fn sight_kick(&self) -> f32 {
        let m = &self.memory[self.active];
        let c = &self.stats.sight_kick;
        if m.n <= 0.0 || self.shot_aim < 1.0 || c.is_empty() {
            return 0.0;
        }
        let s = self.stability_of(self.active);
        let x = m.since_shot / (m.interval + curve_or(&s.recovery, m.n, s.fixed_return));
        let k = curve_value(c, x);
        let rises = c.len() > 6 && x < c[6];
        self.shown().sight * k
            + if rises {
                self.sight_from * (1.0 - k)
            } else {
                0.0
            }
    }

    /// Deviation of each bullet of the shot relative to the aim; then adds the shot to the burst. `alt`: alternate fire.
    /// `lag`: how long ago, within the frame, the shot was fired.
    pub fn fire(&mut self, e: &ShotState, alt: bool, lag: f32) -> Vec<Deviation> {
        let stats = self.stats.clone();
        let (previous_cam, previous_weapon) = (self.raw_camera(), self.raw_weapon());
        self.sight_from = self.sight_kick();
        self.active = self.which(e, alt);
        let k = self.active;
        let s = match k {
            2 => &stats.alt_stability,
            1 => &stats.sight,
            _ => &stats.released,
        };
        let i = self.state(s, e);
        self.memory[k].since_shot = (self.memory[k].since_shot - lag).max(0.0);
        let n0 = self.index(k);
        // Side switch: after the protected bullets, the chance adds up on each shot until it happens. A switch only starts when the
        // previous one has ended.
        let m = &mut self.memory[k];
        if m.since_swap >= s.swap_time {
            if self.random.unit() < m.chance {
                m.side_of = m.side;
                m.side = -m.side;
                m.since_swap = 0.0;
                m.chance = 0.0;
            } else if n0 >= s.bullet_swap {
                m.chance += s.swap_chance * s.state_swap[i];
            }
        }
        let base = self.recoil(e, alt);
        let cone = self.error(e, alt);
        let pellets = if alt { &stats.alt } else { &stats.shot }.pellets;
        let bullets = (0..pellets)
            .map(|_| {
                let r = cone * self.random.unit().powf(s.power[i]);
                let a = self.random.unit() * std::f32::consts::TAU;
                Deviation {
                    vertical: base.vertical + r * a.sin(),
                    lateral: base.lateral + r * a.cos(),
                }
            })
            .collect();
        // Firing again before the full return costs a little more per bullet, and that tally accumulates until the weapon rests.
        let p = self.recovery(k);
        let m = &mut self.memory[k];
        if m.since_shot >= s.fixed_return {
            m.bank = 0.0;
        } else if p > 0.0 {
            m.bank += p * p / s.tap;
        } else {
            m.bank = (m.bank - s.shot_discount).max(0.0);
        }
        let m = self.memory[k];
        let from = [
            n0,
            self.between(
                k,
                m.from[1],
                curve_value(&s.error, m.n),
                curve_value(&s.error, 0.0),
            ),
            self.between(
                k,
                m.from[2],
                curve_value(&s.vertical, m.n),
                curve_value(&s.vertical, 0.0),
            ),
            self.between(
                k,
                m.from[3],
                curve_value(&s.lateral, m.n),
                curve_value(&s.lateral, 0.0),
            ),
        ];
        let rate = if k == 2 && stats.alt.exists {
            stats.alt.fire_rate
        } else {
            stats.shot.fire_rate * if e.aiming { stats.zoom_fire_rate } else { 1.0 }
        };
        let m = &mut self.memory[k];
        m.from = from;
        m.n = n0 + 1.0 + m.bank;
        m.interval = 1.0 / rate.max(0.05);
        self.shot_aim = e.sight;
        self.left_scope = false;
        m.since_shot = 0.0;
        let (cam, weapon) = (self.raw_camera(), self.raw_weapon());
        self.cam_rest.sum(previous_cam, cam);
        self.weapon_rest.sum(previous_weapon, weapon);
        self.memory[k].since_shot = lag;
        bullets
    }

    pub fn step(&mut self, dt: f32, e: &ShotState) {
        self.since_ground = if self.in_air && e.on_ground {
            0.0
        } else {
            self.since_ground + dt
        };
        self.in_air = !e.on_ground && !e.on_rope;
        let running = e.on_ground
            && !e.crouched
            && e.speed >= runs_from(&self.stats.released.movement[RUNNING]);
        self.since_run = if running { 0.0 } else { self.since_run + dt };
        self.cam_rest.t += dt;
        self.weapon_rest.t += dt;
        // Out of the scope the camera goes back to showing the recoil of the common stability, which knows nothing of the scoped shot
        // (OnZoomOutCompleted in Gun_Zoomable). Only the kick goes on.
        if self.active == 1 && !self.left_scope && e.sight <= 0.0 {
            self.smoothly(|r| r.left_scope = true);
        }
        let stats = self.stats.clone();
        for (k, s) in [&stats.released, &stats.sight, &stats.alt_stability]
            .into_iter()
            .enumerate()
        {
            if !s.exists {
                continue;
            }
            let m = &self.memory[k];
            let on_shot = m.since_shot < m.interval;
            let dry = k == self.active
                && on_shot
                && m.since_shot + dt >= m.interval
                && curve_or(&s.recovery, m.n, s.fixed_return) < SMOOTH / 4.0;
            if dry {
                self.smoothly(|r| r.memory[k].since_shot += dt);
            } else {
                self.memory[k].since_shot += dt;
            }
            self.memory[k].since_swap += dt;
            let i = self.state(s, e);
            let n = self.index(k);
            // Recoil multipliers: they only rise while a shot is in progress and always descend, at the file's rate.
            let goes = |v: f32, a: &Fit4| {
                let mut target = of_state(a, i, e.speed);
                if e.aiming {
                    target = target * a.sight[i] + a.sight_sum[i];
                }
                if target < v {
                    target.max(decay(
                        v,
                        curve_value(&a.descent, n).max(0.0),
                        a.descent_sum,
                        dt,
                    ))
                } else if on_shot {
                    target.min(v + a.climb * dt)
                } else {
                    v
                }
            };
            let m = &mut self.memory[k];
            m.times_v = goes(m.times_v, &s.a_vertical);
            m.times_l = goes(m.times_l, &s.a_lateral);
            // Movement error: rises at once; standing still it fades almost at once, and in the middle of a burst it takes longer.
            let target = movement_error(s, e, i);
            m.move_error = if target >= m.move_error {
                target.min(m.move_error + s.climb * dt)
            } else {
                target.max(decay(
                    m.move_error,
                    curve_value(&s.descent, n).max(0.0),
                    s.descent_sum,
                    dt,
                ))
            };
        }
    }

    /// Changes something that would make the view jump, and lets the jump fade.
    fn smoothly(&mut self, change: impl FnOnce(&mut Self)) {
        let (previous_cam, previous_weapon) = (self.raw_camera(), self.raw_weapon());
        change(self);
        let (cam, weapon) = (self.raw_camera(), self.raw_weapon());
        self.cam_rest.sum(previous_cam, cam);
        self.weapon_rest.sum(previous_weapon, weapon);
    }
}
