//! Particles: birth, movement and end. How they are drawn is in `particles_draw`.
use crate::assets::names;
use crate::math::*;
use crate::random::Random;
use crate::render::ball_paint::BallPaint;
use crate::render::model::Coat;
use crate::skeleton::*;
use crate::weapons::effects::*;
use crate::weapons::glows::WeaponEffects;
use std::collections::BTreeMap;
use std::sync::Arc;

const RETURN: f32 = 6.283_185_5;
const MAX_ALIVE: usize = 400;
const MAX_PARTICLES: usize = 300;
const ONES: Vec3 = vec3(1.0, 1.0, 1.0);

pub(super) fn turn(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x * b.x, a.y * b.y, a.z * b.z)
}

pub(super) fn unit(a: Vec3) -> Vec3 {
    let n = length(a);
    if n > 1e-6 {
        a * (1.0 / n)
    } else {
        Vec3::default()
    }
}

pub(super) fn direction(p: Vec3, m: &Matrix) -> Vec3 {
    vec3(
        p.x * m[0] + p.y * m[4] + p.z * m[8],
        p.x * m[1] + p.y * m[5] + p.z * m[9],
        p.x * m[2] + p.y * m[6] + p.z * m[10],
    )
}

/// Unreal rotation, in degrees: roll in X, pitch in Y, yaw in Z.
pub(super) fn rotate(rolls: f32, pitches: f32, yaws: f32) -> Quat {
    let (r, p, y) = (
        rolls * DEGREES / 2.0,
        pitches * DEGREES / 2.0,
        yaws * DEGREES / 2.0,
    );
    let (sr, cr, sp, cp, sy, cy) = (r.sin(), r.cos(), p.sin(), p.cos(), y.sin(), y.cos());
    quat(
        cr * sp * sy - sr * cp * cy,
        -cr * sp * cy - sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    )
}

pub(super) fn place_of(m: &Matrix) -> Vec3 {
    vec3(m[12], m[13], m[14])
}

pub(super) fn spun(r: Quat) -> Matrix {
    Bone {
        r,
        t: Vec3::default(),
        s: ONES,
    }
    .matrix()
}

/// Takes a vector from the world to the effect's space.
fn inward(a: Vec3, m: &Matrix) -> Vec3 {
    let c = |k: usize| {
        let x = vec3(m[k * 4], m[k * 4 + 1], m[k * 4 + 2]);
        dot(a, x) / dot(x, x).max(1e-9)
    };
    vec3(c(0), c(1), c(2))
}

fn axis_mut(v: &mut Vec3, k: usize) -> &mut f32 {
    match k {
        0 => &mut v.x,
        1 => &mut v.y,
        _ => &mut v.z,
    }
}

/// Bone or socket, already in the world.
pub type WhereIs<'a> = &'a dyn Fn(&str) -> Option<Matrix>;

#[derive(Clone, Default)]
pub(super) struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    base_vel: Vec3,
    pub rpy: Vec3,
    pub size: Vec3,
    base_size: Vec3,
    accel: Vec3,
    pub spin_m: Vec3,
    rate_m: Vec3,
    base_rate_m: Vec3,
    pub orb: Vec3,
    pub orb_spin: Vec3,
    orb_rate: Vec3,
    deviation: Vec3,
    base_offset: f32,
    film: f32,
    pub color: [f32; 4],
    base_color: [f32; 4],
    pub din: [f32; 4],
    pub distant: f32,
    pub t: f32,
    pub per_life: f32,
    pub spin: f32,
    rate: f32,
    base_rate: f32,
    drag: f32,
    pub offset: f32,
    pub sub: f32,
    pub turns_x: f32,
    pub turns_y: f32,
    pub inherited: Quat,
}

/// One emitter of an effect in the air.
#[derive(Clone, Default)]
pub(super) struct Emitting {
    time: f32,
    leftover: f32,
    wait: f32,
    dur: f32,
    walked: f32,
    distant: f32,
    last: Vec3,
    recovery: i32,
    tally: usize,
    banners: i32,
    pub end: bool,
    went: Vec<bool>,
    pub ps: Vec<Particle>,
}

/// The way of a bullet, the stretch of it that shows now and the shot of the burst.
#[derive(Clone, Copy, Default)]
pub(super) struct Way {
    pub from: Vec3,
    pub dir: Vec3,
    length: f32,
    pub tail: f32,
    pub head: f32,
    t: f32,
    shot: usize,
}

pub(super) struct Alive {
    pub way: Option<Way>,
    heats: f32,
    pub file: Arc<EffectFile>,
    pub coat: Arc<Coat>,
    which: usize,
    pub at: Vec<Emitting>,
    pub m: Matrix,
    in_cam: Matrix,
    was: Option<Vec3>,
    owner_vel: Vec3,
    rider: i32,
    /// Place on what it follows.
    on_rider: Option<Matrix>,
    just_once: bool,
    loose: bool,
    pub off: bool,
    pub hidden: bool,
    /// A weapon state turned off the permanent effect; it restarts in the next state.
    still: bool,
    kept: bool,
}

/// Seconds: what ends this near to the end of the lap ends with it.
const SAME_TIME: f32 = 1e-4;

impl Alive {
    /// Stops emitting; what is already in the air finishes.
    fn stop(&mut self) {
        if std::mem::replace(&mut self.off, true) {
            return;
        }
        let file = self.file.clone();
        let es = &file.systems[self.place().system].emitters;
        for (v, e) in self.at.iter_mut().zip(es) {
            v.cut(e);
        }
    }

    pub fn place(&self) -> &FxPlace {
        &self.file.places[self.which]
    }

    pub fn emitters(&self) -> &[FxEmitter] {
        &self.file.systems[self.place().system].emitters
    }

    fn starts(
        file: &Arc<EffectFile>,
        coat: &Arc<Coat>,
        which: usize,
        warm: f32,
        dice: &mut Dice,
    ) -> Self {
        let l = &file.places[which];
        let emitters = &file.systems[l.system].emitters;
        Self {
            way: None,
            heats: warm,
            at: emitters
                .iter()
                .map(|e| Emitting::starts(e, l.lag.max(0.0), dice))
                .collect(),
            file: file.clone(),
            coat: coat.clone(),
            which,
            m: [0.0; 16],
            in_cam: [0.0; 16],
            was: None,
            owner_vel: Vec3::default(),
            rider: -1,
            on_rider: None,
            just_once: false,
            loose: false,
            off: false,
            hidden: false,
            still: false,
            kept: false,
        }
    }

    /// `all`: the game turned the whole effect off (reload or equip over), so what was still waiting to start does not start: the puff
    /// the Evori Ghost brought from a rifle, 0.4 s after its reload, never shows.
    fn finish(&mut self, all: bool) {
        let file = self.file.clone();
        let es = &file.systems[self.place().system].emitters;
        for (v, e) in self.at.iter_mut().zip(es) {
            if v.end {
                v.ps.retain(|p| p.per_life != 0.0);
            } else if all || e.laps <= 0 {
                v.end = true;
                v.cut(e);
            }
        }
    }

    /// Bullets hit at once, so the line covers the whole way (up to its length) from the first frame, and what flies is its back end: it
    /// shrinks from the muzzle towards the hit and is gone in a few frames, as in recordings of the game. The sniper ones stay whole
    /// (our choice where the game does not store the speed) and the effect itself fades. False: the tracer is over.
    fn fly(&mut self, dt: f32) -> bool {
        let Vec3 {
            x: speed,
            y: long,
            z: stays,
        } = self.place().local.s;
        let Some(w) = &mut self.way else {
            return true;
        };
        w.t += dt;
        let flies = speed > 0.0 && long > 0.0;
        w.tail = if flies {
            w.length.min(speed * w.t)
        } else {
            0.0
        };
        w.head = if flies {
            w.length.min(w.tail + long)
        } else {
            w.length
        };
        let end = if stays > 0.0 {
            stays
        } else if flies {
            0.1
        } else {
            2.0
        };
        // X runs along the bullet, as in the actor of the game
        let x = w.dir;
        let high = if x.z.abs() < 0.99 {
            up(1.0)
        } else {
            vec3(0.0, 1.0, 0.0)
        };
        let y = unit(cross(high, x));
        let z = cross(x, y);
        let o = w.from + x * if flies { w.tail } else { w.head };
        self.m = [
            x.x, x.y, x.z, 0.0, y.x, y.y, y.z, 0.0, z.x, z.y, z.z, 0.0, o.x, o.y, o.z, 1.0,
        ];
        w.t < end && w.tail < w.length
    }
}

impl Emitting {
    fn starts(e: &FxEmitter, extra: f32, dice: &mut Dice) -> Self {
        let wait = if e.min_delay >= 0.0 {
            e.min_delay + (e.lag - e.min_delay) * dice.luck()
        } else {
            e.lag
        };
        let dur = if e.min_duration >= 0.0 {
            e.min_duration + (e.duration - e.min_duration) * dice.luck()
        } else {
            e.duration
        };
        Self {
            wait: wait + extra,
            dur,
            went: vec![false; e.bursts.len()],
            ..Default::default()
        }
    }

    /// How many the bursts whose moment has come give.
    fn burst(&mut self, e: &FxEmitter, dice: &mut Dice) -> i32 {
        let mut many = 0;
        for (went, q) in self.went.iter_mut().zip(&e.bursts) {
            if !*went && self.time >= q.t {
                *went = true;
                let a = if q.min >= 0 && q.min < q.n {
                    q.min + (dice.luck() * (q.n - q.min + 1) as f32) as i32
                } else {
                    q.n
                };
                many += (a as f32 * dice.one(&e.burst_scale, self.time, 1.0)).ceil() as i32;
            }
        }
        many
    }

    /// Nobody emits any more: what never dies goes, and in some emitters everything.
    fn cut(&mut self, e: &FxEmitter) {
        if e.kill_turns_off {
            self.ps.clear();
        } else {
            self.ps.retain(|p| p.per_life != 0.0);
        }
    }

    /// Reports that something happened to a particle of this emitter.
    fn notify<'a>(
        &mut self,
        e: &'a FxEmitter,
        m: &Matrix,
        what: When,
        pos: Vec3,
        to: &mut Vec<Message<'a>>,
    ) {
        for a in &e.notifies {
            if a.when != what && a.when != When::Any {
                continue;
            }
            if a.each > 1 {
                self.banners += 1;
                if (self.banners - 1) % a.each != 0 {
                    continue;
                }
            }
            if a.first && self.recovery > 0
                || a.last && e.laps > 0 && self.recovery + 1 < e.laps
                || to.len() >= 64
            {
                continue;
            }
            to.push(Message {
                when: what,
                name: &a.name,
                place: if e.local {
                    transform_point(pos, m)
                } else {
                    pos
                },
            });
        }
    }
}

struct Message<'a> {
    when: When,
    name: &'a str,
    place: Vec3,
}

/// What rolls the numbers of the curves.
struct Dice {
    rng: Random,
    /// Of the tracer being stepped.
    shot: usize,
}

impl Dice {
    fn luck(&mut self) -> f32 {
        self.rng.unit()
    }

    fn one(&mut self, c: &FxCurve, t: f32, lacking: f32) -> f32 {
        if c.n == 0 {
            return lacking;
        }
        if c.op == 4 {
            return c.v[self.shot % c.n];
        }
        let at = c.at(t);
        if c.op < 2 {
            return at(0);
        }
        let s = self.luck();
        if c.op == 2 {
            at(0) + (at(c.sub) - at(0)) * s
        } else {
            at(if s > 0.5 { c.sub } else { 0 })
        }
    }

    fn three(&mut self, c: &FxCurve, t: f32, lacking: f32) -> Vec3 {
        if c.n == 0 {
            return vec3(lacking, lacking, lacking);
        }
        if c.step < 3 {
            let q = self.one(c, t, lacking);
            return vec3(q, q, q);
        }
        let at = c.at(t);
        if c.op < 2 {
            return vec3(at(0), at(1), at(2));
        }
        if c.op > 2 {
            // one of the two ends, the same one for all
            let end = if self.luck() > 0.5 { c.sub } else { 0 };
            return vec3(at(end), at(end + 1), at(end + 2));
        }
        let mut s = [self.luck(), self.luck(), self.luck()];
        if matches!(c.gate, 1 | 4) {
            s[1] = s[0];
        }
        if matches!(c.gate, 2 | 4) {
            s[2] = s[0];
        }
        if c.gate == 3 {
            s[2] = s[1];
        }
        let r = |q: usize| at(q) + (at(q + c.sub) - at(q)) * s[q];
        vec3(r(0), r(1), r(2))
    }
}

impl FxCurve {
    /// The numbers of the table at a moment.
    fn at(&self, t: f32) -> impl Fn(usize) -> f32 + '_ {
        let x = ((t - self.base) * self.scale).max(0.0);
        let whole = x as i32 as usize;
        let i = whole.min(self.n - 1);
        let k = (i + 1).min(self.n - 1);
        let j = clamp(x - whole as f32, 0.0, 1.0);
        let (a, b) = (&self.v[i * self.step..], &self.v[k * self.step..]);
        move |q| {
            let from = a.get(q).copied().unwrap_or(0.0);
            from + (b.get(q).copied().unwrap_or(0.0) - from) * j
        }
    }
}

/// What a particle sees of its effect.
struct Around<'a> {
    m: &'a Matrix,
    owner_vel: Vec3,
    time: f32,
}

/// A paint that nobody has drawn with yet.
pub(super) struct Unseen {
    pub file: Arc<EffectFile>,
    pub coat: Arc<Coat>,
    pub mat: usize,
    /// None: flat particle or ribbon.
    pub model: Option<usize>,
    pub part: usize,
    pub ribbon: bool,
}

pub struct Particles {
    /// The last one goes first.
    pub(super) unseen: Vec<Unseen>,
    pub(super) living: Vec<Alive>,
    since: BTreeMap<String, f32>,
    state: &'static str,
    dice: Dice,
    /// Only with effects that have one.
    pub(super) balls: Option<BallPaint>,
    pub(super) wants_balls: bool,
    pub(super) corners: Option<(wgpu::Buffer, wgpu::Buffer)>,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            unseen: Vec::new(),
            living: Vec::new(),
            since: BTreeMap::new(),
            state: "",
            dice: Dice {
                rng: Random::new(7),
                shot: 0,
            },
            balls: None,
            wants_balls: false,
            corners: None,
        }
    }
}

impl Particles {
    pub fn clear(&mut self) {
        self.living.clear();
    }

    /// The video driver finishes a program, and sends its images to the card, on the first draw that uses it: an effect seen for the
    /// first time held the frame of the first shot for up to 95 ms. `warm` draws each one of these beforehand, with no size, a few per
    /// frame; the effects of the shot come first.
    pub fn prepare(&mut self, e: &WeaponEffects, coat: &Arc<Coat>) {
        let file = &e.file;
        let mut did = vec![false; coat.pin.len()];
        let mut of = vec![false; file.systems.len()];
        let mut fresh = Vec::new();
        let mut balls = false;
        let mut take = |system: usize| {
            if std::mem::replace(&mut of[system], true) {
                return;
            }
            for m in &file.systems[system].emitters {
                if m.ball_edge > 0.0 {
                    balls = true;
                    continue;
                }
                for (part, &mat) in m.parts.iter().enumerate() {
                    if m.invisible
                        || coat.paint(mat).is_none()
                        || std::mem::replace(&mut did[mat], true)
                    {
                        continue;
                    }
                    fresh.push(Unseen {
                        file: file.clone(),
                        coat: coat.clone(),
                        mat,
                        model: usize::try_from(m.model).ok(),
                        part,
                        ribbon: m.ribbon,
                    });
                }
            }
        };
        for l in &file.places {
            if l.action.starts_with(names::SHOOT) || l.action.starts_with(names::TRACER) {
                take(l.system);
            }
        }
        for l in &file.places {
            take(l.system);
        }
        self.wants_balls |= balls;
        self.unseen.splice(0..0, fresh.into_iter().rev());
    }

    /// What was still waiting belongs to a weapon that left the hand.
    pub fn forget(&mut self) {
        self.unseen.clear();
    }

    pub fn is_warm(&self) -> bool {
        self.unseen.is_empty()
    }

    fn make_room(&mut self, old: impl FnMut(&Alive) -> bool) {
        if self.living.len() >= MAX_ALIVE
            && let Some(k) = self.living.iter().position(old)
        {
            self.living.remove(k);
        }
    }

    /// Starts the effects of an action.
    pub fn bind(
        &mut self,
        e: &WeaponEffects,
        coat: &Arc<Coat>,
        action: &str,
        aiming: bool,
        errors: [f32; 3],
    ) {
        let file = &e.file;
        // only one of each group
        let mut rolled: BTreeMap<i32, i32> = BTreeMap::new();
        for l in file
            .places
            .iter()
            .filter(|l| l.group > 0 && l.action == action)
        {
            *rolled.entry(l.group).or_default() += 1;
        }
        for n in rolled.values_mut() {
            *n = (*n - 1).min((self.dice.luck() * *n as f32) as i32);
        }
        let mut one = None;
        for (_, k) in rolled.range_mut(1001..) {
            *k = *one.get_or_insert(*k);
        }
        for (which, l) in file.places.iter().enumerate() {
            if l.action != action {
                continue;
            }
            if l.group > 0 {
                let left = rolled.entry(l.group).or_default();
                *left -= 1;
                if *left != -1 {
                    continue;
                }
            }
            // of another variant (ORA); the inspection only spawns when it swaps the variant, and already with the new one
            if l.group < 0
                && (-1 - l.group != e.is_new || action == names::INSPECT && e.t_swap > e.swap_at)
            {
                continue;
            }
            // type 3 is not an error: the effect only exists with that many kills
            let error = if l.error_type == 3 {
                e.kills_now as f32
            } else {
                errors[l.error_type.clamp(0, 2) as usize]
            };
            if l.zoom >= 0 && (l.zoom != 0) != aiming
                || action != names::SMOKE && (error < l.min_error || error >= l.max_error)
            {
                continue;
            }
            self.make_room(|i| !continuous(&i.place().action));
            let warm = clamp(-l.lag, 0.0, 10.0);
            self.living
                .push(Alive::starts(file, coat, which, warm, &mut self.dice));
        }
    }

    /// At a fixed place in the world, only once unless it stays, until turned off.
    pub fn release(
        &mut self,
        e: &WeaponEffects,
        coat: &Arc<Coat>,
        action: &str,
        place: &Matrix,
        rider: i32,
        stays: bool,
    ) {
        self.make_room(|i| i.just_once);
        let before = self.living.len();
        self.bind(e, coat, action, false, [0.0; 3]);
        for i in self.living.iter_mut().skip(before) {
            i.m = times(&i.place().local.matrix(), place);
            i.loose = true;
            i.just_once = !stays;
            // also what it emits once and never dies (the surface of the portals)
            i.kept = stays;
            i.rider = rider;
        }
    }

    /// Moves what was released on a body along with it. `carrier`: where the one with the number given to `release` is; None: it is gone
    /// and the effect stays.
    pub fn carry(&mut self, carrier: &dyn Fn(i32) -> Option<Matrix>) {
        for i in &mut self.living {
            if i.rider < 0 {
                continue;
            }
            match (carrier(i.rider), &i.on_rider) {
                (None, _) => i.rider = -1,
                (Some(b), Some(on)) => i.m = times(on, &b),
                (Some(b), None) => i.on_rider = Some(times(&i.m, &rigid_inverse(&b))),
            }
        }
    }

    /// What a bullet leaves in the air on its way. `place`: which one of the effects. `shot`: how far into the burst.
    pub fn trace(
        &mut self,
        e: &WeaponEffects,
        coat: &Arc<Coat>,
        place: usize,
        from: Vec3,
        to: Vec3,
        shot: i32,
    ) {
        let all = length(to - from);
        let ahead = e.file.places[place].local.t.x;
        if all <= ahead + 1.0 {
            return;
        }
        self.make_room(|_| true);
        let mut v = Alive::starts(&e.file, coat, place, 0.0, &mut self.dice);
        v.loose = true;
        v.just_once = true;
        let dir = (to - from) * (1.0 / all);
        v.way = Some(Way {
            dir,
            from: from + dir * ahead,
            length: all - ahead,
            shot: shot.max(0) as usize,
            ..Default::default()
        });
        v.fly(0.0);
        self.living.push(v);
    }

    /// What is alive of the action has who turns it off: its endless particles stay until then.
    pub fn keep(&mut self, action: &str) {
        for v in self.of(action) {
            v.kept = true;
        }
    }

    fn of<'a>(&'a mut self, action: &'a str) -> impl Iterator<Item = &'a mut Alive> {
        self.living
            .iter_mut()
            .filter(move |v| v.place().action == action)
    }

    /// Stops emitting; what is already in the air finishes.
    pub fn turn_off(&mut self, action: &str) {
        for v in self.of(action) {
            v.stop();
        }
    }

    /// The same for what was released on a body.
    pub fn turn_off_rider(&mut self, rider: i32) {
        for v in self.living.iter_mut().filter(|v| v.rider == rider) {
            v.stop();
        }
    }

    pub fn destroy(&mut self, action: &str) {
        self.living
            .retain(|v| !v.place().action.starts_with(action));
    }

    /// Whether some effect of the action is still emitting.
    pub fn has(&self, action: &str) -> bool {
        self.living
            .iter()
            .any(|v| !v.off && v.place().action == action)
    }

    /// The animation ended by itself: what repeats endlessly stops; the rest runs to its end.
    pub fn finish_up(&mut self, action: &str) {
        for v in self.of(action) {
            if !v.off {
                v.finish(false);
            }
        }
    }

    pub fn count(&self) -> usize {
        self.living.len()
    }

    pub fn particles(&self) -> usize {
        self.living
            .iter()
            .flat_map(|i| &i.at)
            .map(|e| e.ps.len())
            .sum()
    }

    /// Counts the time since each weapon state began and ended.
    fn follow(&mut self, dt: f32, state: i32) {
        for t in self.since.values_mut() {
            *t += dt;
        }
        let now = match () {
            () if state & 4 != 0 => names::EQUIP,
            () if state & 8 != 0 => names::RELOAD,
            () if state & 16 != 0 => names::INSPECT,
            () if state & 32 != 0 => names::AIM,
            () => "",
        };
        if now == self.state {
            return;
        }
        if now == names::EQUIP {
            self.since.clear();
        } else if !self.state.is_empty() {
            // the end of the previous state only counts for what the new one does not change
            self.since.insert(format!("{}-", self.state), 1e-4);
        }
        if !now.is_empty() {
            self.since.insert(now.to_owned(), 0.0);
        }
        self.state = now;
    }

    pub fn step(&mut self, dt: f32, state: i32, place_of_bone: WhereIs, camera: &Matrix) {
        let dt_frame = dt.min(0.1);
        self.follow(dt, state);
        self.living.retain_mut(|i| i.fly(dt_frame));
        for i in &mut self.living {
            self.dice.shot = i.way.map_or(0, |w| w.shot);
            let prior_to = (i.heats * 20.0).ceil() as i32;
            let dt_heat = if prior_to != 0 {
                i.heats / prior_to as f32
            } else {
                0.0
            };
            i.heats = 0.0;
            let file = i.file.clone();
            let mut one = Stepping {
                dice: &mut self.dice,
                since: &self.since,
                place_of_bone,
                camera,
                state,
                place: &file.places[i.which],
                file: &file,
            };
            for group in 0..=prior_to {
                // whoever is born ahead (WarmupTime) runs that time at once
                one.step(i, if group < prior_to { dt_heat } else { dt_frame });
            }
        }
        self.living.retain(|i| {
            !i.off && continuous(&i.place().action)
                || !i.at.iter().all(|v| v.end && v.ps.is_empty())
        });
    }

    /// What is in the air now, for checking.
    pub fn list(&self) -> String {
        use std::fmt::Write;
        let mut r = String::new();
        for i in &self.living {
            let l = i.place();
            for (k, (e, v)) in i.emitters().iter().zip(&i.at).enumerate() {
                let Some(p) = v.ps.first() else { continue };
                let w = if e.local {
                    transform_point(p.pos, &i.m)
                } else {
                    p.pos
                };
                let mat = e.parts.first().copied();
                let blend = i
                    .coat
                    .paint(mat.unwrap_or(0))
                    .map_or(0, |paint| paint.blend);
                let _ = writeln!(
                    r,
                    "{}/{} at {}{} emitter {k} {} n{} mat{} blend{blend} t{:.2} size {:.1} {:.1} {:.1} color {:.2?} dyn {:.2?} pos {:.0} {:.0} {:.0} align{} axis{} X{:.1?} Y{:.1?} Z{:.1?}",
                    l.action,
                    file_name(&i.file, l),
                    l.point,
                    if i.hidden { " (hidden)" } else { "" },
                    if e.model < 0 { "sheet" } else { "mesh" },
                    v.ps.len(),
                    mat.map_or(-1, |m| m as i32),
                    p.t,
                    p.size.x,
                    p.size.y,
                    p.size.z,
                    p.color,
                    p.din,
                    w.x,
                    w.y,
                    w.z,
                    e.alignment,
                    e.axis,
                    &i.m[..3],
                    &i.m[4..7],
                    &i.m[8..11],
                );
            }
        }
        r
    }

    /// Every number of every particle, for comparing with the original.
    #[doc(hidden)]
    pub fn trace_numbers(&self, each: &mut dyn FnMut(&[f32])) {
        for i in &self.living {
            each(&i.m);
            for v in &i.at {
                each(&[v.time, v.wait, v.ps.len() as f32]);
                for p in &v.ps {
                    let three = |v: Vec3| [v.x, v.y, v.z];
                    for v in [p.pos, p.vel, p.size, p.spin_m, p.orb_spin, p.rpy] {
                        each(&three(v));
                    }
                    each(&p.color);
                    each(&p.din);
                    each(&[
                        p.distant, p.t, p.per_life, p.spin, p.offset, p.sub, p.turns_x, p.turns_y,
                    ]);
                }
            }
        }
    }
}

fn file_name<'a>(f: &'a EffectFile, l: &FxPlace) -> &'a str {
    &f.systems[l.system].name
}

/// One effect going one step ahead.
struct Stepping<'a> {
    dice: &'a mut Dice,
    since: &'a BTreeMap<String, f32>,
    place_of_bone: WhereIs<'a>,
    camera: &'a Matrix,
    state: i32,
    place: &'a FxPlace,
    file: &'a EffectFile,
}

impl Stepping<'_> {
    fn step(&mut self, i: &mut Alive, dt: f32) {
        let (l, state) = (self.place, self.state);
        if !i.loose {
            let Some(b) = (self.place_of_bone)(&l.point) else {
                for v in &mut i.at {
                    v.end = true;
                    v.ps.clear();
                }
                return;
            };
            i.m = times(&l.local.matrix(), &b);
            if l.unmirrored && is_mirrored(&b) {
                i.m = mirrored(&i.m);
            }
        }
        // Some effects spawn at the barrel and from then on follow the view, without swaying with the weapon.
        if l.in_camera {
            if i.loose {
                i.m = times(&i.in_cam, self.camera);
            } else {
                i.in_cam = times(&i.m, &rigid_inverse(self.camera));
                i.loose = true;
            }
        }
        let es = &self.file.systems[l.system].emitters;
        let here = place_of(&i.m);
        let moved = i.was.map_or(0.0, |was| length(here - was));
        i.owner_vel = match i.was.replace(here) {
            Some(was) if dt > 0.0 => (here - was) * (1.0 / dt),
            _ => Vec3::default(),
        };
        // It ends with the weapon's state, before the animation: what never dies would cover what comes back at that moment (the energy
        // diamond of the Blackspyre).
        let its = if l.action == names::EQUIP { 4 } else { 8 };
        if l.vanishes & 16384 != 0 && !i.off && state & its == 0 {
            i.finish(true);
        }
        // Out of its states a permanent effect is only hidden and goes on running, as in the game. With 8192 it stops emitting, what is in
        // the air finishes, and it starts over in the next state.
        let vanishes = l.vanishes & state != 0;
        let always = l.action == names::ALWAYS;
        if always && l.vanishes & 8192 != 0 {
            if vanishes {
                for (v, e) in i.at.iter_mut().zip(es) {
                    if !i.still {
                        v.cut(e);
                    }
                    v.end = true;
                }
                i.still = true;
            } else if std::mem::take(&mut i.still) {
                for (v, e) in i.at.iter_mut().zip(es) {
                    *v = Emitting::starts(e, l.lag.max(0.0), self.dice);
                }
            }
        }
        i.hidden = vanishes && l.vanishes & 8192 == 0;
        let mut messages = Vec::new();
        for (k, e) in es.iter().enumerate() {
            // Glitchpop sign: the noisy version only appears on equip and reload; the rest of the time the still one stays. Both together
            // scrambled the text.
            if always
                && matches!(&e.name[..], "Logo_Glitch" | "Logo_Static")
                && (e.name == "Logo_Glitch") != (state & 12 != 0)
            {
                i.at[k] = Emitting::starts(e, 0.0, self.dice);
                continue;
            }
            self.emit(i, k, e, dt, moved, &mut messages);
        }
        for r in messages {
            for (k, e) in es.iter().enumerate() {
                for s in &e.listens {
                    if s.when != When::Any && s.when != r.when
                        || !s.name.eq_ignore_ascii_case(r.name)
                    {
                        continue;
                    }
                    if s.slays {
                        i.at[k].ps.clear();
                        i.at[k].end |= s.to;
                        continue;
                    }
                    let mut there = if s.in_system { place_of(&i.m) } else { r.place };
                    if e.local {
                        there = inward(there - place_of(&i.m), &i.m);
                    }
                    let n = self.dice.one(&s.count, 0.0, 0.0).round() as i32;
                    for _ in 0..n.clamp(0, 100) {
                        self.spawn(i, k, e, Some(there));
                    }
                }
            }
        }
    }

    fn emit<'e>(
        &mut self,
        i: &mut Alive,
        k: usize,
        e: &'e FxEmitter,
        dt: f32,
        moved: f32,
        messages: &mut Vec<Message<'e>>,
    ) {
        let (m, l) = (i.m, self.place);
        let v = &mut i.at[k];
        let around = Around {
            m: &m,
            owner_vel: i.owner_vel,
            time: v.time,
        };
        let mut ps = std::mem::take(&mut v.ps);
        for p in &mut ps {
            self.change(e, p, dt, &around);
            if p.t >= 1.0 && !e.notifies.is_empty() && !i.off {
                v.notify(e, &m, When::Dies, p.pos, messages);
            }
        }
        ps.retain(|p| p.t < 1.0);
        v.ps = ps;
        if v.end || i.off {
            v.end = true;
            return;
        }
        if v.wait > 0.0 {
            v.wait -= dt;
            if v.wait > 0.0 {
                return;
            }
        }
        let dice = &mut *self.dice;
        let before = v.time;
        v.time += dt;
        let rate = dice.one(&e.rate, v.time, 0.0) * dice.one(&e.rate_scale, v.time, 1.0);
        if !e.no_rate {
            v.leftover += rate.max(0.0) * dt;
        }
        let mut n = 0;
        if e.distance_rate.n > 0 {
            v.walked += moved / e.per_distance * dice.one(&e.distance_rate, v.time, 0.0);
            while v.walked >= 1.0 && n < 200 {
                v.walked -= 1.0;
                n += 1;
            }
        }
        n += v.burst(e, dice);
        if before == 0.0 && !e.bursts.is_empty() {
            v.time = v.time.max(1e-5);
        }
        while v.leftover >= 1.0 {
            v.leftover -= 1.0;
            n += 1;
        }
        self.give(i, k, e, n, 0.0, messages);
        let v = &mut i.at[k];
        if e.duration > 0.0 && v.time >= v.dur - SAME_TIME {
            v.recovery += 1;
            let once = i.just_once || l.action.starts_with(names::SHOOT);
            let laps = if e.laps <= 0 && once { 1 } else { e.laps };
            if laps > 0 && v.recovery >= laps {
                // a shot does not repeat by itself. In the permanent effect the endless particle spawns once and stays
                v.end = true;
                if !i.kept && !continuous(&l.action) && !lasts(&l.action) {
                    v.ps.retain(|p| p.per_life != 0.0);
                }
            } else {
                v.time -= v.dur.max(1e-3);
                if !e.delay_first_only && e.lag > 0.0 {
                    let wait = if e.min_delay >= 0.0 {
                        e.min_delay + (e.lag - e.min_delay) * self.dice.luck()
                    } else {
                        e.lag
                    };
                    v.wait = wait - v.time;
                    v.time = 0.0;
                }
                v.went.fill(false);
                // The next lap starts in this same step, as in the game: what lives for exactly one lap would be gone for a frame between
                // two of them.
                if v.wait <= 0.0 && !e.bursts.is_empty() {
                    v.time = v.time.max(0.0);
                    v.ps.retain(|p| !(p.per_life > 0.0 && 1.0 - p.t < SAME_TIME * p.per_life));
                    let (n, age) = (v.burst(e, self.dice), v.time);
                    self.give(i, k, e, n, age, messages);
                }
            }
        }
    }

    /// `age`: seconds that they already have.
    fn give<'e>(
        &mut self,
        i: &mut Alive,
        k: usize,
        e: &'e FxEmitter,
        many: i32,
        age: f32,
        messages: &mut Vec<Message<'e>>,
    ) {
        let m = i.m;
        for _ in 0..many.min(200) {
            let had = i.at[k].ps.len();
            self.spawn(i, k, e, None);
            let v = &mut i.at[k];
            let grew = v.ps.len() > had;
            let Some(p) = v.ps.last_mut() else { continue };
            if grew {
                p.t += age * p.per_life;
            }
            if !e.notifies.is_empty() {
                let pos = p.pos;
                v.notify(e, &m, When::Spawns, pos, messages);
            }
        }
    }

    fn spawn(&mut self, i: &mut Alive, k: usize, e: &FxEmitter, there: Option<Vec3>) {
        let (m, v) = (i.m, &i.at[k]);
        if v.ps.len() >= MAX_PARTICLES {
            return;
        }
        let mut p = Particle {
            color: [1.0; 4],
            // without the module, the game sends 1 in all four
            din: [1.0; 4],
            size: ONES,
            turns_x: 1.0,
            turns_y: 1.0,
            rpy: e.rpy,
            ..Default::default()
        };
        let t = v.time;
        let dice = &mut *self.dice;
        if e.rpy_range.n > 0 {
            let g = dice.three(&e.rpy_range, t, 0.0);
            p.rpy = if e.lying_panel {
                vec3(g.y, g.x, g.z)
            } else {
                g
            };
        }
        let spawns = e.spawns_at(&m);
        let origin = place_of(&spawns);
        p.pos = there.unwrap_or(origin);
        let right = |a: f32, b: f32, s: f32| match (a > 0.0, b > 0.0) {
            (true, true) => s * 2.0 - 1.0,
            (true, false) => s,
            (false, true) => -s,
            (false, false) => 0.0,
        };
        for q in &e.mods {
            match q.does {
                Does::Life => {
                    let (a, before) = (dice.one(&q.c[0], t, 0.0), p.per_life);
                    p.per_life = if a > 0.0 { 1.0 / a } else { 0.0 };
                    if before > 0.0 && p.per_life > 0.0 {
                        p.per_life = 1.0 / (1.0 / before + a);
                    }
                }
                Does::Size => {
                    let a = dice.three(&q.c[0], t, 1.0);
                    p.size = if p.base_size == Vec3::default() {
                        a
                    } else {
                        p.size + a
                    };
                    p.base_size = p.size;
                }
                Does::Color | Does::ColorOverLife => {
                    let u = if q.does == Does::Color { t } else { 0.0 };
                    let a = dice.three(&q.c[0], u, 1.0);
                    p.color = [a.x, a.y, a.z, dice.one(&q.c[1], u, 1.0)];
                }
                Does::Place => {
                    p.pos = p.pos + direction(dice.three(&q.c[0], t, 0.0), &spawns);
                }
                Does::Sphere | Does::Cylinder => {
                    let mut u = vec3(
                        right(q.f[0], q.f[1], dice.luck()),
                        right(q.f[2], q.f[3], dice.luck()),
                        right(q.f[4], q.f[5], dice.luck()),
                    );
                    let r = dice.one(&q.c[0], t, 50.0);
                    let o = dice.three(&q.c[1], t, 0.0);
                    let cylinder = q.does == Does::Cylinder;
                    let ax = q.f[9] as usize;
                    let high = *axis_mut(&mut u, ax);
                    if cylinder {
                        *axis_mut(&mut u, ax) = 0.0;
                    }
                    if q.f[6] > 0.0 || length(u) > 1.0 {
                        u = unit(u);
                    }
                    let mut shift = u * r;
                    if cylinder {
                        *axis_mut(&mut shift, ax) = high * dice.one(&q.c[3], t, 50.0) * 0.5;
                    }
                    p.pos = p.pos + direction(o + shift, &spawns);
                    if q.f[7] > 0.0 {
                        if cylinder && q.f[8] > 0.0 {
                            *axis_mut(&mut shift, ax) = 0.0;
                        }
                        p.vel = p.vel + direction(shift, &spawns) * dice.one(&q.c[2], t, 1.0);
                    }
                }
                Does::FxBone if !q.t.is_empty() => {
                    let n = q.t.len();
                    let k = if q.f[n * 3] > 0.0 {
                        ((dice.luck() * n as f32) as usize).min(n - 1)
                    } else {
                        v.tally % n
                    };
                    if let Some(b) = (self.place_of_bone)(&q.t[k]) {
                        let o =
                            transform_point(vec3(q.f[k * 3], q.f[k * 3 + 1], q.f[k * 3 + 2]), &b);
                        p.pos = if e.local {
                            inward(o - place_of(&m), &m)
                        } else {
                            o
                        };
                    }
                }
                Does::Speed => {
                    let a = dice.three(&q.c[0], t, 0.0);
                    let a = if q.f[0] <= 0.0 {
                        direction(a, &spawns)
                    } else if e.local {
                        inward(a, &m)
                    } else {
                        a
                    };
                    p.vel = p.vel + a + unit(p.pos - origin) * dice.one(&q.c[1], t, 0.0);
                }
                Does::Cone => {
                    let a = dice.one(&q.c[0], t, 0.0) * DEGREES;
                    let g = dice.luck() * RETURN;
                    let z = unit(vec3(q.f[0], q.f[1], q.f[2]));
                    let high = if z.z.abs() < 0.9 {
                        up(1.0)
                    } else {
                        vec3(1.0, 0.0, 0.0)
                    };
                    let x = unit(cross(high, z));
                    let y = cross(z, x);
                    let way = z * a.cos() + (x * g.cos() + y * g.sin()) * a.sin();
                    p.vel = p.vel + direction(way * dice.one(&q.c[1], t, 0.0), &spawns);
                }
                Does::Acceleration | Does::ConstantAcceleration => {
                    let pinned = q.does == Does::ConstantAcceleration;
                    let a = if pinned {
                        vec3(q.f[0], q.f[1], q.f[2])
                    } else {
                        dice.three(&q.c[0], t, 0.0)
                    };
                    let in_world = q.f[if pinned { 3 } else { 0 }] > 0.0;
                    p.accel = p.accel
                        + if e.local && in_world {
                            inward(a, &m)
                        } else {
                            a
                        };
                }
                Does::OfEmitter => {
                    let es = &self.file.systems[self.place.system].emitters;
                    let found = es.iter().position(|o| o.name.eq_ignore_ascii_case(&q.t[0]));
                    let Some(k) = found.filter(|k| !i.at[*k].ps.is_empty()) else {
                        continue;
                    };
                    let (all, la) = (&i.at[k].ps, es[k].local);
                    let a = &all[if q.f[0] > 0.0 {
                        v.tally % all.len()
                    } else {
                        ((dice.luck() * all.len() as f32) as usize).min(all.len() - 1)
                    }];
                    p.pos = if la == e.local {
                        a.pos
                    } else if la {
                        transform_point(a.pos, &m)
                    } else {
                        inward(a.pos - place_of(&m), &m)
                    };
                    if q.f[1] != 0.0 {
                        let vel = if la == e.local {
                            a.vel
                        } else if la {
                            direction(a.vel, &m)
                        } else {
                            inward(a.vel, &m)
                        };
                        p.vel = p.vel + vel * q.f[1];
                    }
                    if q.f[2] != 0.0 {
                        p.spin += a.spin * q.f[2];
                        p.spin_m = p.spin_m + a.spin_m * q.f[2];
                    }
                }
                Does::InheritVelocity => {
                    let from = if e.local {
                        inward(i.owner_vel, &m)
                    } else {
                        i.owner_vel
                    };
                    p.vel = p.vel + turn(from, dice.three(&q.c[0], t, 1.0));
                }
                Does::SubFilm => {
                    p.film = if q.f[0] > 0.0 {
                        q.f[0] - 1.0
                    } else {
                        (dice.luck() * (e.columns * e.lines) as f32).floor()
                    };
                    p.sub = p.film;
                }
                Does::DirectPlace => {
                    p.deviation = direction(dice.three(&q.c[1], t, 0.0), &spawns);
                    p.pos = transform_point(dice.three(&q.c[0], 0.0, 0.0), &spawns) + p.deviation;
                }
                Does::WorldPlace => {
                    let a = dice.three(&q.c[0], t, 0.0);
                    p.pos = p.pos + if e.local { inward(a, &m) } else { a };
                }
                Does::Drag => p.drag += dice.one(&q.c[0], t, 0.0),
                Does::Spin => p.spin += dice.one(&q.c[0], t, 0.0) * RETURN,
                Does::SpinRate => p.rate += dice.one(&q.c[0], t, 0.0) * RETURN,
                Does::ModelSpin => {
                    p.spin_m = p.spin_m + dice.three(&q.c[0], t, 0.0) * 360.0;
                    if q.f[0] > 0.0 && !e.local {
                        p.inherited = spin_of(&m);
                    }
                }
                Does::ModelSpinRate => {
                    p.rate_m = p.rate_m + dice.three(&q.c[0], t, 0.0) * 360.0;
                }
                Does::Orbit => {
                    p.orb = p.orb + dice.three(&q.c[0], t, 0.0);
                    p.orb_spin = p.orb_spin + dice.three(&q.c[1], t, 0.0);
                    p.orb_rate = p.orb_rate + dice.three(&q.c[2], t, 0.0);
                }
                Does::Offset => {
                    let a = dice.one(&q.c[0], t, 0.0);
                    p.base_offset = offset(q.f[1], p.base_offset, a);
                    p.offset = p.base_offset;
                }
                Does::Parameters => {
                    for k in 0..4 {
                        p.din[k] = dice.one(&q.c[k], t, 0.0);
                    }
                    drive(self.since, q, &mut p, true);
                }
                _ => {}
            }
        }
        if p.base_size == Vec3::default() {
            p.base_size = p.size;
        }
        // As in Unreal (GetParticleBaseSize), the sign of the size does not turn a model over: with it, the fire of the Elderflame Dagger
        // came out of the other end of the knife. On a sheet it only flips the image.
        if e.model >= 0 {
            let s = p.base_size;
            p.base_size = vec3(s.x.abs(), s.y.abs(), s.z.abs());
        }
        if e.interpolate == 3 {
            p.sub = (dice.luck() * (e.columns * e.lines) as f32).floor();
        }
        let (a, b, f) = (dice.luck() > 0.5, dice.luck() > 0.5, e.turns);
        if matches!(f, 1 | 2) || matches!(f, 4 | 5 | 7) && a {
            p.turns_x = -1.0;
        }
        if matches!(f, 1 | 3) || matches!(f, 4 | 6) && a || f == 7 && b {
            p.turns_y = -1.0;
        }
        p.base_vel = p.vel;
        p.base_rate = p.rate;
        p.base_rate_m = p.rate_m;
        p.base_color = p.color;
        let around = Around {
            m: &m,
            owner_vel: i.owner_vel,
            time: t,
        };
        self.change(e, &mut p, 0.0, &around);
        let v = &mut i.at[k];
        if e.ribbon {
            if !v.ps.is_empty() {
                v.distant += length(p.pos - v.last);
            }
            v.last = p.pos;
            p.distant = v.distant;
        }
        v.tally += 1;
        v.ps.push(p);
    }

    fn change(&mut self, e: &FxEmitter, p: &mut Particle, dt: f32, i: &Around) {
        p.offset = p.base_offset;
        let mut pushes = Vec3::default();
        p.vel = p.base_vel;
        p.size = p.base_size;
        p.rate = p.base_rate;
        p.rate_m = p.base_rate_m;
        p.color = p.base_color;
        p.t += dt * p.per_life;
        let t = p.t;
        for q in &e.mods {
            let dice = &mut *self.dice;
            match q.does {
                Does::SizeOverLife => {
                    let a = dice.three(&q.c[0], t, 1.0);
                    if q.f[0] > 0.0 {
                        p.size.x *= a.x;
                    }
                    if q.f[1] > 0.0 {
                        p.size.y *= a.y;
                    }
                    if q.f[2] > 0.0 {
                        p.size.z *= a.z;
                    }
                }
                Does::SizeScale => p.size = turn(p.base_size, dice.three(&q.c[0], t, 1.0)),
                Does::SizeBySpeed => {
                    let s = length(p.vel);
                    p.size.x *= (q.f[0] * s).min(q.f[2]).max(1.0);
                    p.size.y *= (q.f[1] * s).min(q.f[3]).max(1.0);
                }
                Does::ColorOverLife => {
                    let a = dice.three(&q.c[0], t, 1.0);
                    p.color = [a.x, a.y, a.z, dice.one(&q.c[1], t, 1.0)];
                }
                Does::ColorScale => {
                    let u = if q.f[0] > 0.0 { i.time } else { t };
                    let a = dice.three(&q.c[0], u, 1.0);
                    let by = [a.x, a.y, a.z, dice.one(&q.c[1], u, 1.0)];
                    for (c, by) in p.color.iter_mut().zip(by) {
                        *c *= by;
                    }
                }
                Does::SkinColor => {
                    for (c, by) in p.color.iter_mut().zip(&q.f[..3]) {
                        *c *= by;
                    }
                }
                Does::VelocityOverLife => {
                    let mut a = dice.three(&q.c[0], t, 1.0);
                    if q.f[0] > 0.0 && q.f[1] > 0.0 && e.local {
                        a = inward(a, i.m);
                    }
                    p.vel = if q.f[0] > 0.0 { a } else { turn(p.vel, a) };
                }
                Does::SpinRateOverLife => p.rate *= dice.one(&q.c[0], t, 1.0),
                Does::ModelSpinRateOverLife => {
                    p.rate_m = turn(p.rate_m, dice.three(&q.c[0], t, 1.0));
                }
                Does::SubImage => {
                    if e.interpolate != 3 {
                        p.sub = dice.one(&q.c[0], t, 0.0);
                    }
                }
                Does::Parameters => {
                    for k in 0..4 {
                        if q.f[k * 2 + 1] <= 0.0 {
                            let u = if q.f[k * 2] > 0.0 { i.time } else { t };
                            p.din[k] = dice.one(&q.c[k], u, 0.0);
                        }
                    }
                    drive(self.since, q, p, false);
                }
                Does::Offset => {
                    if q.f[0] <= 0.0 {
                        let a = dice.one(&q.c[0], t, 0.0);
                        p.offset = offset(q.f[1], p.offset, a);
                    }
                }
                Does::SubFilm => {
                    p.film =
                        (p.film + dice.one(&q.c[0], t, 30.0) * dt) % (e.columns * e.lines) as f32;
                    p.sub = p.film;
                }
                Does::DirectPlace => {
                    let at = dice.three(&q.c[0], t, 0.0);
                    p.pos = transform_point(at, &e.spawns_at(i.m)) + p.deviation;
                }
                Does::AccelerationOverLife => {
                    let a = dice.three(&q.c[0], t, 0.0);
                    pushes = pushes
                        + if e.local && q.f[0] > 0.0 {
                            inward(a, i.m)
                        } else {
                            a
                        };
                }
                Does::Attractor => {
                    let mut target = dice.three(&q.c[0], i.time, 0.0);
                    let in_world = q.f[2] > 0.0;
                    if e.local && in_world {
                        target = inward(target - place_of(i.m), i.m);
                    } else if !e.local && !in_world {
                        target = transform_point(target, i.m);
                    }
                    let d = target - p.pos;
                    let (r, l) = (dice.one(&q.c[1], i.time, 0.0), length(d));
                    if l > 1e-4 && l <= r {
                        let u = if q.f[0] > 0.0 { (r - l) / r } else { i.time };
                        let g = unit(d) * (dice.one(&q.c[2], u, 0.0) * dt);
                        p.vel = p.vel + g;
                        if q.f[1] > 0.0 {
                            p.base_vel = p.base_vel + g;
                        }
                    }
                }
                Does::SpinOverLife => {
                    let a = dice.one(&q.c[0], t, 1.0);
                    if q.f[0] > 0.0 {
                        p.spin *= a;
                    } else {
                        p.spin += a * RETURN * dt;
                    }
                }
                Does::ModelSpinRateSum => {
                    let a = dice.three(&q.c[0], t, 0.0);
                    p.rate_m = if q.f[0] > 0.0 {
                        turn(p.rate_m, a)
                    } else {
                        p.rate_m + a * 360.0
                    };
                }
                Does::FollowsSource => {
                    if !e.local {
                        p.pos = p.pos + turn(i.owner_vel * dt, dice.three(&q.c[0], t, 1.0));
                    }
                }
                _ => {}
            }
        }
        let a = (p.accel + pushes) * dt;
        p.vel = p.vel + a;
        p.base_vel = p.base_vel + a;
        if p.drag != 0.0 {
            let k = (1.0 - p.drag * dt).max(0.0);
            p.vel = p.vel * k;
            p.base_vel = p.base_vel * k;
        }
        p.pos = p.pos + p.vel * dt;
        p.spin += p.rate * dt;
        p.spin_m = p.spin_m + p.rate_m * dt;
        p.orb_spin = p.orb_spin + p.orb_rate * dt;
    }
}

/// The numbers of the skin's logic go over those of the curves.
fn drive(since: &BTreeMap<String, f32>, q: &FxModule, p: &mut Particle, born: bool) {
    let mut latest = [1e9f32; 4];
    for d in &q.driven {
        if !born && q.f[d.which * 2 + 1] > 0.0 {
            continue; // read only at birth
        }
        let Some(&s) = since.get(&d.state).filter(|s| **s < latest[d.which]) else {
            continue;
        };
        latest[d.which] = s;
        let x = s * 40.0;
        let last = d.values.len() - 1;
        let i = (x as usize).min(last);
        let k = (i + 1).min(last);
        p.din[d.which] = d.values[i] + (d.values[k] - d.values[i]) * (x - x.floor());
    }
}

fn offset(how: f32, now: f32, a: f32) -> f32 {
    if how == 1.0 {
        now + a
    } else if how == 2.0 {
        now * a
    } else {
        a
    }
}

impl FxEmitter {
    /// Where its particles are born: in the world, or in the space of the effect.
    fn spawns_at(&self, m: &Matrix) -> Matrix {
        let own = Bone {
            r: rotate(self.spin.x, self.spin.y, self.spin.z),
            t: self.origin,
            s: ONES,
        }
        .matrix();
        if self.local { own } else { times(&own, m) }
    }
}
