//! Stats of a weapon, read from the game files by the extractor. Angles in degrees, distances in uu, times in seconds.
use crate::assets::names;
use crate::math::clamp;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;

/// Name -> values, as the extractor saves them.
pub type Table = BTreeMap<String, Vec<f32>>;
/// Five per key: type (0 linear, 1 constant, 2 cubic), time, value, arrive and leave tangents.
pub type Curve = Vec<f32>;
/// One value per state: still or walking, running, in the air, crouched.
pub type Per4 = [f32; 4];

/// Same rule as Unreal curves. 0 without any key.
pub fn curve_value(c: &[f32], t: f32) -> f32 {
    curve_or(c, t, 0.0)
}

pub fn curve_or(c: &[f32], t: f32, lacking: f32) -> f32 {
    let n = c.len() / 5;
    if n == 0 {
        return lacking;
    }
    let k = |i: usize| &c[i * 5..i * 5 + 5];
    if t <= k(0)[1] {
        return k(0)[2];
    }
    if t >= k(n - 1)[1] {
        return k(n - 1)[2];
    }
    let mut i = 0;
    while i + 2 < n && t >= k(i + 1)[1] {
        i += 1;
    }
    let (a, b) = (k(i), k(i + 1));
    let d = b[1] - a[1];
    let x = (t - a[1]) / d;
    if a[0] == 1.0 {
        return a[2];
    }
    if a[0] == 0.0 {
        return a[2] + (b[2] - a[2]) * x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    (2.0 * x3 - 3.0 * x2 + 1.0) * a[2]
        + (x3 - 2.0 * x2 + x) * a[4] * d
        + (3.0 * x2 - 2.0 * x3) * b[2]
        + (x3 - x2) * b[3] * d
}

/// Regions: body, head, leg.
#[derive(Clone, Debug, PartialEq)]
pub struct Damage {
    pub distance: Curve,
    pub regions: [f32; 3],
}

impl Default for Damage {
    fn default() -> Self {
        Self {
            distance: vec![1.0, 0.0, 40.0, 0.0, 0.0],
            regions: [1.0, 4.0, 0.85],
        }
    }
}

impl Damage {
    /// The game shows damage rounded down (Guardian on the leg: 48).
    pub fn at(&self, dist: f32, region: usize) -> f32 {
        (curve_value(&self.distance, dist) * self.regions[region] + 0.001).floor()
    }

    pub fn falloff(&self, dist: f32) -> f32 {
        let full = curve_value(&self.distance, 0.0);
        if full > 0.0 {
            (curve_value(&self.distance, dist) / full).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Distances at which the damage changes at once or starts to change.
    pub fn steps(&self) -> Vec<f32> {
        let mut r = vec![0.0];
        for key in self.distance.chunks_exact(5).skip(1) {
            if key[1] > r[r.len() - 1] + 1.0 {
                r.push(key[1]);
            }
        }
        r
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub exists: bool,
    pub fire_rate: f32,
    pub pause: f32,
    pub range: f32,
    pub pellets: i32,
    pub spends: i32,
    pub burst: i32,
    pub damage: Damage,
}

impl Default for Shot {
    fn default() -> Self {
        Self {
            exists: false,
            fire_rate: 10.0,
            pause: 0.0,
            range: 100_000.0,
            pellets: 1,
            spends: 1,
            burst: 0,
            damage: Damage::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fit4 {
    pub state: Per4,
    pub sight: Per4,
    pub sight_sum: Per4,
    /// How fast the multiplier changes from one state to another.
    pub descent: Curve,
    /// How much crouch walking counts as standing walking.
    pub blend: Curve,
    pub descent_sum: f32,
    pub climb: f32,
}

impl Default for Fit4 {
    fn default() -> Self {
        Self {
            state: [1.0; 4],
            sight: [1.0; 4],
            sight_sum: [0.0; 4],
            descent: Curve::new(),
            blend: Curve::new(),
            descent_sum: 1.0,
            climb: 12.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stability {
    pub exists: bool,
    pub falloff: Curve,
    pub error: Curve,
    pub vertical: Curve,
    pub lateral: Curve,
    pub recovery: Curve,
    pub descent: Curve,
    /// The last one: on a rope.
    pub movement: [Curve; 5],
    pub a_error: Fit4,
    pub a_vertical: Fit4,
    pub a_lateral: Fit4,
    pub power: Per4,
    pub state_swap: Per4,
    pub fixed_return: f32,
    pub swap_chance: f32,
    pub bullet_swap: f32,
    pub swap_time: f32,
    pub descent_sum: f32,
    pub climb: f32,
    /// TapEfficiency.
    pub tap: f32,
    pub shot_discount: f32,
    /// Shape of the climb and of the return (0 linear, 1 and 2 quadratic, 3 smooth).
    pub way_up: i32,
    pub way_down: i32,
}

impl Default for Stability {
    fn default() -> Self {
        Self {
            exists: false,
            falloff: Curve::new(),
            error: Curve::new(),
            vertical: Curve::new(),
            lateral: Curve::new(),
            recovery: Curve::new(),
            descent: Curve::new(),
            movement: Default::default(),
            a_error: Fit4::default(),
            a_vertical: Fit4::default(),
            a_lateral: Fit4::default(),
            power: [1.0; 4],
            state_swap: [1.0; 4],
            fixed_return: 0.0,
            swap_chance: 0.0,
            bullet_swap: 0.0,
            swap_time: 0.1,
            descent_sum: 0.0,
            climb: 1e6,
            tap: 1000.0,
            shot_discount: 0.0,
            way_up: 0,
            way_down: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reload {
    pub exists: bool,
    pub duration: f32,
    pub refill: f32,
    pub intro: f32,
    pub per_bullet: bool,
}

impl Default for Reload {
    fn default() -> Self {
        Self {
            exists: false,
            duration: 2.5,
            refill: 1.5,
            intro: 0.0,
            per_bullet: false,
        }
    }
}

/// Knife: a swing hits once, at `when`; range and radius belong to the sphere sweeping in front of the eye; backstab: damage on
/// whoever faces away, within an angle of that size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnifeSwing {
    pub when: f32,
    pub lasts: f32,
    pub range: f32,
    pub radius: f32,
    pub damage: f32,
    pub backstab: f32,
    pub angle: f32,
}

impl Default for KnifeSwing {
    fn default() -> Self {
        Self {
            when: 0.18,
            lasts: 0.5,
            range: 135.0,
            radius: 40.0,
            damage: 50.0,
            backstab: 100.0,
            angle: 180.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnifeStats {
    pub exists: bool,
    /// How long the sequence waits for the next click.
    pub wait: f32,
    /// The three of the common sequence, the heavy one, and the two more that some skins have.
    pub swings: [KnifeSwing; 6],
}

impl Default for KnifeStats {
    fn default() -> Self {
        Self {
            exists: false,
            wait: 0.25,
            swings: Default::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomLevel {
    pub magnification: f32,
    pub fov_1p: f32,
}

/// How the camera shows the shots.
#[derive(Clone, Debug, PartialEq)]
pub struct Kick {
    pub vertical: Curve,
    pub lateral: Curve,
    /// Vertical min and max, lateral min and max, fractions while aiming.
    pub size: [f32; 6],
    pub follows: [f32; 2],
    /// cm the weapon moves away from the eye on each shot while aiming; negative comes closer.
    pub sight: f32,
}

impl Default for Kick {
    fn default() -> Self {
        Self {
            vertical: Curve::new(),
            lateral: Curve::new(),
            size: [0.0; 6],
            follows: [0.5; 2],
            sight: 0.0,
        }
    }
}

/// Swap limit per second, rotation of the whole pose and how many poses there are (-1: none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub limit: f32,
    pub degrees: f32,
    pub poses: i32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            limit: 3.0,
            degrees: 89.0,
            poses: -1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeaponStats {
    pub shot: Shot,
    pub alt: Shot,
    pub automatic: bool,
    pub alt_explodes: bool,
    pub released: Stability,
    pub sight: Stability,
    pub alt_stability: Stability,
    pub magazine: i32,
    pub reserve: i32,
    pub reload: Reload,
    pub empty: Reload,
    pub equip: f32,
    /// When the weapon comes back by itself after the spike.
    pub instant_equip: f32,
    /// After an ability, with the same animation at another pace.
    pub quick_equip: f32,
    pub quick_pace: f32,
    pub speed: f32,
    pub opacity: Curve,
    pub kick: Kick,
    pub alt_kick: Kick,
    /// How much of that shows, from the shot until the weapon is back.
    pub sight_kick: Curve,
    /// Camera springs: strength and damping.
    pub springs: [[f32; 2]; 2],
    /// [set][aiming]
    pub looks: [[Look; 2]; 2],
    /// Distance from the eye to the aim point.
    pub sight_distance: f32,
    pub knife: KnifeStats,
    pub zoom: Vec<ZoomLevel>,
    pub zoom_time: [f32; 2],
    /// How the weapon goes from the hip to the eye and back, in seconds (ZoomInCurve, ZoomOutCurve); one without length is at once.
    pub zoom_way: [Curve; 2],
    pub zoom_speed: f32,
    pub zoom_fire_rate: f32,
}

impl Default for WeaponStats {
    fn default() -> Self {
        Self {
            shot: Shot::default(),
            alt: Shot::default(),
            automatic: true,
            alt_explodes: false,
            released: Stability::default(),
            sight: Stability::default(),
            alt_stability: Stability::default(),
            magazine: 1,
            reserve: 0,
            reload: Reload::default(),
            empty: Reload::default(),
            equip: 1.0,
            instant_equip: 0.2,
            quick_equip: 0.6,
            quick_pace: 1.0,
            speed: 0.8,
            opacity: Curve::new(),
            kick: Kick::default(),
            alt_kick: Kick::default(),
            sight_kick: Curve::new(),
            springs: [[300.0, 0.75], [650.0, 0.55]],
            looks: Default::default(),
            sight_distance: 27.5,
            knife: KnifeStats::default(),
            zoom: Vec::new(),
            zoom_time: [0.15; 2],
            zoom_way: [
                vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.15, 1.0, 0.0, 0.0],
                vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 1.0, 0.0, 0.0],
            ],
            zoom_speed: 1.0,
            zoom_fire_rate: 1.0,
        }
    }
}

/// The table of one weapon, with a default for what it lacks.
struct Reader<'a>(&'a Table);

impl Reader<'_> {
    fn has(&self, n: &str) -> bool {
        self.0.contains_key(n)
    }

    fn list(&self, n: &str) -> &[f32] {
        self.0.get(n).map_or(&[], Vec::as_slice)
    }

    fn at(&self, n: &str, lacking: f32, k: usize) -> f32 {
        self.list(n).get(k).copied().unwrap_or(lacking)
    }

    fn num(&self, n: &str, lacking: f32) -> f32 {
        self.at(n, lacking, 0)
    }

    fn curve(&self, n: &str) -> Result<Curve, String> {
        let c = self.list(n);
        if c.len() % 5 != 0 {
            return Err(format!("bad curve: {n}"));
        }
        if c.chunks_exact(5)
            .zip(c.chunks_exact(5).skip(1))
            .any(|(a, b)| b[1] < a[1])
        {
            return Err(format!("curve out of order: {n}"));
        }
        Ok(c.to_vec())
    }

    fn four(&self, n: &str, lacking: Per4) -> Per4 {
        std::array::from_fn(|i| self.at(n, lacking[i], i))
    }

    fn fit(&self, n: &str) -> Result<Fit4, String> {
        let name = |suffix: &str| format!("{n}{suffix}");
        Ok(Fit4 {
            state: self.four(&name(names::STAT_STATE_SUFFIX), [1.0; 4]),
            sight: self.four(&name(names::STAT_AIM_SUFFIX), [1.0; 4]),
            sight_sum: self.four(&name(names::STAT_AIM_SUM_SUFFIX), [0.0; 4]),
            descent: self.curve(&name(names::STAT_DESCENT_SUFFIX))?,
            blend: self.curve(&name(names::STAT_BLEND_SUFFIX))?,
            descent_sum: self.num(&name(names::STAT_DESCENT_SUM_SUFFIX), 1.0),
            climb: self.num(&name(names::STAT_CLIMB_SUFFIX), 12.0),
        })
    }

    fn stability(&self, p: &str) -> Result<Stability, String> {
        let name = |n: &str| format!("{p}{n}");
        if !self.has(&name(names::STAT_ERROR)) {
            return Ok(Stability::default());
        }
        let mut movement: [Curve; 5] = Default::default();
        for (i, m) in movement.iter_mut().enumerate() {
            *m = self.curve(&format!("{p}{}{i}", names::STAT_MOVEMENT))?;
        }
        Ok(Stability {
            exists: true,
            falloff: self.curve(&name(names::STAT_FALLOFF))?,
            error: self.curve(&name(names::STAT_ERROR))?,
            vertical: self.curve(&name("vertical"))?,
            lateral: self.curve(&name("lateral"))?,
            recovery: self.curve(&name(names::STAT_RETURN))?,
            descent: self.curve(&name(names::STAT_MOVEMENT_DESCENT))?,
            descent_sum: self.num(&name(names::STAT_MOVEMENT_DESCENT_SUM), 0.0),
            movement,
            a_error: self.fit(&name(names::STAT_ERROR))?,
            a_vertical: self.fit(&name("vertical"))?,
            a_lateral: self.fit(&name("lateral"))?,
            power: self.four(&name(names::STAT_POWER), [1.0; 4]),
            state_swap: self.four(&name(names::STAT_SWITCH_STATE), [1.0; 4]),
            fixed_return: self.num(&name(names::STAT_FIXED_RETURN), 0.0),
            swap_chance: self.num(&name(names::STAT_SWITCH_CHANCE), 0.0),
            bullet_swap: self.num(&name(names::STAT_SWITCH_BULLETS), 0.0),
            swap_time: self.num(&name(names::STAT_SWITCH_TIME), 0.1).max(0.01),
            climb: self.num(&name(names::STAT_MOVEMENT_CLIMB), 1e6),
            tap: self.num(&name(names::STAT_TAP), 1000.0).max(1e-3),
            shot_discount: self.num(&name(names::STAT_SHOT_DISCOUNT), 0.0),
            way_up: self.num(&name(names::STAT_SHAPE), 0.0) as i32,
            way_down: self.at(&name(names::STAT_SHAPE), 0.0, 1) as i32,
        })
    }

    fn shot(&self, p: &str) -> Result<Shot, String> {
        let name = |n: &str| format!("{p}{n}");
        if !self.has(&name(names::STAT_FIRE_RATE)) {
            return Ok(Shot::default());
        }
        let x = Shot {
            exists: true,
            fire_rate: self.num(&name(names::STAT_FIRE_RATE), 0.0),
            pellets: self.num(&name(names::STAT_PELLETS), 1.0) as i32,
            spends: self.num(&name(names::STAT_AMMO_PER_SHOT), 1.0) as i32,
            burst: self.num(&name(names::BURST), 0.0) as i32,
            pause: self.at(&name(names::BURST), 0.0, 1),
            range: self.num(&name(names::STAT_RANGE), 100_000.0),
            damage: Damage {
                distance: self.curve(&name(names::STAT_DAMAGE))?,
                regions: std::array::from_fn(|i| self.at(&name(names::STAT_REGIONS), 1.0, i)),
            },
        };
        let good = x.fire_rate > 0.05
            && x.fire_rate < 100.0
            && (1..=64).contains(&x.pellets)
            && x.spends >= 1
            && (0..=20).contains(&x.burst)
            && !x.damage.distance.is_empty();
        if good {
            Ok(x)
        } else {
            Err("bad shot data".into())
        }
    }

    fn reload(&self, n: &str) -> Reload {
        if !self.has(n) {
            return Reload::default();
        }
        Reload {
            exists: true,
            duration: self.num(n, 2.5),
            refill: self.at(n, 1.5, 1),
            intro: self.at(n, 0.0, 2),
            per_bullet: self.at(n, 0.0, 3) > 0.0,
        }
    }

    fn kick(&self, p: &str) -> Result<Kick, String> {
        let name = |n: &str| format!("{p}{n}");
        Ok(Kick {
            vertical: self.curve(&name(names::STAT_KICK_VERTICAL))?,
            lateral: self.curve(&name(names::STAT_KICK_LATERAL))?,
            size: std::array::from_fn(|i| {
                self.at(&name(names::STAT_KICK), if i > 3 { 1.0 } else { 0.0 }, i)
            }),
            follows: std::array::from_fn(|i| self.at(&name(names::STAT_FOLLOW), 0.5, i)),
            sight: self.num(&name(names::STAT_SIGHT_KICK), 0.0),
        })
    }
}

impl WeaponStats {
    /// Fails if something essential is missing.
    pub fn assemble(t: &Table) -> Result<WeaponStats, String> {
        let t = Reader(t);
        let mut a = WeaponStats {
            shot: t.shot("")?,
            alt: t.shot("alt.")?,
            released: t.stability("")?,
            sight: t.stability(names::STAT_AIM_PREFIX)?,
            alt_stability: t.stability("alt.")?,
            reload: t.reload(names::STAT_RELOAD),
            empty: t.reload(names::STAT_RELOAD_EMPTY),
            automatic: t.num(names::STAT_AUTOMATIC, 1.0) > 0.0,
            alt_explodes: t.num(names::STAT_ALT_BURSTS, 0.0) > 0.0,
            magazine: t.num(names::STAT_MAGAZINE, 0.0) as i32,
            reserve: t.num(names::STAT_RESERVE, 0.0) as i32,
            equip: t.num(names::EQUIP, 1.0),
            instant_equip: t.num(names::STAT_INSTANT_EQUIP, 0.2),
            quick_pace: clamp(t.at(names::STAT_QUICK_EQUIP, 1.0, 1), 0.1, 10.0),
            speed: t.num(names::STAT_SPEED, 0.8),
            ..Default::default()
        };
        a.quick_equip = t.num(names::STAT_QUICK_EQUIP, a.instant_equip);
        if t.has(names::STAT_KNIFE) {
            a.knife.exists = true;
            a.knife.wait = t.num(names::STAT_KNIFE, 0.25);
            let qs = [
                names::STAT_KNIFE1,
                names::STAT_KNIFE2,
                names::STAT_KNIFE3,
                names::STAT_KNIFE_ALT,
                names::STAT_KNIFE4,
                names::STAT_KNIFE5,
            ];
            for (g, swing) in a.knife.swings.iter_mut().enumerate() {
                let v = t.list(qs[if g > 3 && !t.has(qs[g]) { 0 } else { g }]);
                if v.len() < 7 || !(v[0] >= 0.0 && v[0] < v[1] && v[2] > 0.0 && v[4] > 0.0) {
                    return Err("bad knife numbers".into());
                }
                *swing = KnifeSwing {
                    when: v[0],
                    lasts: v[1],
                    range: v[2],
                    radius: v[3],
                    damage: v[4],
                    backstab: v[5],
                    angle: v[6],
                };
            }
            a.magazine = 1;
        } else if !a.shot.exists || !a.released.exists || !a.reload.exists || a.magazine < 1 {
            return Err("missing weapon numbers".into());
        }
        if a.alt.exists && !a.alt_stability.exists {
            a.alt_stability = a.released.clone();
        }
        a.opacity = t.curve(names::STAT_OPACITY)?;
        // the alternate fire of Bulldog and Stinger brings its own
        a.kick = t.kick("")?;
        a.alt_kick = if t.has(&format!("alt.{}", names::STAT_KICK)) {
            t.kick("alt.")?
        } else {
            a.kick.clone()
        };
        let alt_sight = format!("alt.{}", names::STAT_SIGHT_KICK);
        if t.has(&alt_sight) {
            a.alt_kick.sight = t.num(&alt_sight, 0.0);
        }
        a.sight_kick = t.curve(names::STAT_SIGHT_KICK_CURVE)?;
        a.zoom_time = std::array::from_fn(|i| t.at(names::STAT_ZOOM_TIME, 0.15, i));
        for (way, n) in a
            .zoom_way
            .iter_mut()
            .zip([names::STAT_ZOOM_IN_CURVE, names::STAT_ZOOM_OUT_CURVE])
        {
            if t.list(n).len() >= 5 {
                *way = t.curve(n)?;
            }
        }
        a.zoom = t
            .list("zoom")
            .chunks_exact(2)
            .map(|z| ZoomLevel {
                magnification: z[0],
                fov_1p: z[1],
            })
            .collect();
        a.zoom_speed = t.num(names::STAT_ZOOM_SPEED, 1.0);
        a.sight_distance = t.num(names::STAT_ZOOM_DISTANCE, 27.5);
        for (spring, n) in a
            .springs
            .iter_mut()
            .zip([names::STAT_SPRING1, names::STAT_SPRING2])
        {
            *spring = std::array::from_fn(|k| t.at(n, spring[k], k));
        }
        a.zoom_fire_rate = t.num(names::STAT_ZOOM_FIRE_RATE, 1.0);
        for (set, n) in a.looks.iter_mut().zip([names::LOOK1, names::LOOK2]) {
            for (look, aiming) in set.iter_mut().zip(["", "m"]) {
                if let [limit, degrees, poses, ..] = *t.list(&format!("{n}{aiming}")) {
                    *look = Look {
                        limit,
                        degrees: degrees.max(1.0),
                        poses: poses as i32,
                    };
                }
            }
        }
        Ok(a)
    }
}

/// The way of the weapon between the hip (0) and the eye (1), as in the game: from wherever it is, on the curve of the weapon and in
/// the part of its time that the way still takes. The scopes of the snipers give the weapon back at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SightWay {
    pub at: f32,
    from: f32,
    since: f32,
    to_eye: bool,
}

impl SightWay {
    pub fn step(&mut self, n: &WeaponStats, dt: f32, to_eye: bool) {
        if to_eye != self.to_eye {
            self.to_eye = to_eye;
            self.from = self.at;
            self.since = 0.0;
        }
        let way = &n.zoom_way[if to_eye { 0 } else { 1 }];
        let to = if to_eye { 1.0 } else { 0.0 };
        let begins = way[1];
        let lasts = way[way.len() - 4] - begins;
        let takes = lasts * (to - self.from).abs();
        self.since += dt;
        self.at = if self.since >= takes {
            to
        } else {
            (self.from + (to - self.from) * curve_value(way, begins + lasts * self.since / takes))
                .clamp(0.0, 1.0)
        };
    }
}

/// What the game keeps outside the fields read by the extractor, plus what the menu shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponInfo {
    pub name: &'static str,
    pub category: &'static str,
    pub price: i32,
    /// The scope closes after the shot (AfterFiringWhileZoomed).
    pub closes: bool,
    /// The fire rate grows during the burst.
    pub heats: bool,
    /// Part of the opening where the image does not zoom yet (FoVInitialZoomInCurve).
    pub zoom_of: f32,
    /// Part where the scope covers the screen (CosmeticZoomInTriggerPercent).
    pub lens_at: f32,
    /// Seconds a click on the alternate fire waits for its turn (InputQueueTimeDurations).
    pub alt_queue: f32,
}

const fn info(name: &'static str, category: &'static str, price: i32) -> WeaponInfo {
    WeaponInfo {
        name,
        category,
        price,
        closes: false,
        heats: false,
        zoom_of: 0.0,
        lens_at: 1.0,
        alt_queue: 0.125,
    }
}

static CATALOG: [WeaponInfo; 20] = [
    WeaponInfo {
        alt_queue: 0.225,
        ..info("Classic", "Sidearms", 0)
    },
    info("Shorty", "Sidearms", 300),
    info("Frenzy", "Sidearms", 450),
    info("Ghost", "Sidearms", 500),
    info("Bandit", "Sidearms", 600),
    info("Sheriff", "Sidearms", 800),
    info("Stinger", "SMGs", 1100),
    info("Spectre", "SMGs", 1600),
    info("Bucky", "Shotguns", 850),
    info("Judge", "Shotguns", 1850),
    info("Bulldog", "Rifles", 2050),
    info("Guardian", "Rifles", 2250),
    info("Phantom", "Rifles", 2900),
    info("Vandal", "Rifles", 2900),
    WeaponInfo {
        zoom_of: 0.6,
        lens_at: 0.75,
        ..info("Warden", "Rifles", 2900)
    },
    WeaponInfo {
        closes: true,
        zoom_of: 0.5,
        lens_at: 0.75,
        ..info("Marshal", "Sniper Rifles", 950)
    },
    WeaponInfo {
        zoom_of: 0.5,
        lens_at: 0.75,
        ..info("Outlaw", "Sniper Rifles", 2400)
    },
    WeaponInfo {
        closes: true,
        zoom_of: 0.85,
        lens_at: 0.85,
        ..info("Operator", "Sniper Rifles", 4700)
    },
    info("Ares", "Machine Guns", 1600),
    WeaponInfo {
        heats: true,
        ..info("Odin", "Machine Guns", 3200)
    },
];

/// Not in the original: the weapons of Railshot's own, for games without the files of another one.
static OWN: [WeaponInfo; 10] = [
    info("Pistol", "Sidearms", 0),
    info("Autopistol", "Sidearms", 500),
    info("Revolver", "Sidearms", 800),
    info("SMG", "SMGs", 1500),
    info("Shotgun", "Shotguns", 1200),
    info("Carbine", "Rifles", 2400),
    info("Rifle", "Rifles", 2900),
    WeaponInfo {
        zoom_of: 0.5,
        lens_at: 0.75,
        ..info("Marksman", "Sniper Rifles", 2200)
    },
    WeaponInfo {
        closes: true,
        zoom_of: 0.8,
        lens_at: 0.8,
        ..info("Sniper", "Sniper Rifles", 4500)
    },
    info("Machinegun", "Machine Guns", 2600),
];

static USES_OWN: AtomicBool = AtomicBool::new(false);

/// Which weapons there are, for everything opened from now on.
pub fn use_own_weapons(own: bool) {
    USES_OWN.store(own, Relaxed);
}

pub fn catalog() -> &'static [WeaponInfo] {
    if USES_OWN.load(Relaxed) {
        &OWN
    } else {
        &CATALOG
    }
}

/// What is in the two places at first: the large one and the small one.
pub fn first_weapons() -> [&'static str; 2] {
    if USES_OWN.load(Relaxed) {
        ["Rifle", "Pistol"]
    } else {
        ["Vandal", "Classic"]
    }
}

/// The ones of a category as the menus of the game show them: by price and, at the same price, the Warden first.
pub fn weapons_of(category: &str) -> Vec<&'static WeaponInfo> {
    let mut l: Vec<_> = catalog()
        .iter()
        .filter(|a| a.category == category)
        .collect();
    l.sort_by_key(|a| (a.price, a.name != "Warden"));
    l
}

pub fn find_weapon(name: &str) -> Option<&'static WeaponInfo> {
    catalog().iter().find(|a| a.name == name)
}

/// The table of the 20 weapons saved by the extractor. Empty if the file is missing or from another version.
pub fn read_stats(file: &Path) -> Result<BTreeMap<String, WeaponStats>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => stats_of(&text),
        Err(_) => Ok(BTreeMap::new()),
    }
}

pub fn stats_of(text: &str) -> Result<BTreeMap<String, WeaponStats>, String> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|l| l.starts_with("TRN1")) {
        return Ok(BTreeMap::new());
    }
    let mut t: BTreeMap<String, Table> = BTreeMap::new();
    for l in lines {
        let mut words = l.split_whitespace();
        let (weapon, name) = (
            words.next().unwrap_or_default(),
            words.next().unwrap_or_default(),
        );
        t.entry(weapon.into())
            .or_default()
            .entry(name.into())
            .or_default()
            .extend(words.map_while(|w| w.parse::<f32>().ok()));
    }
    t.iter()
        .map(|(weapon, table)| Ok((weapon.clone(), WeaponStats::assemble(table)?)))
        .collect()
}
