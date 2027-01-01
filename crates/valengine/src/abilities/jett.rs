//! Jett: Cloudburst (C), Updraft (Q), Tailwind (E), Blade Storm (X) and the glide. Every number is the game's.
use crate::abilities::*;
use crate::player::movement::STEP;
use std::f32::consts::TAU;

/// EquipQueueTime of the abilities.
const WAITS: f32 = 0.22;

// Ability_Wushu_4_Smoke and its projectile
const THROWN: f32 = 2900.0;
const THROW_UP: f32 = 8.0 * DEGREES;
const THROW_OVER: f32 = 8.0;
const THROW_FALLS: f32 = 2500.0 * 0.45;
const THROW_LASTS: f32 = 2.0;
const BENDS: f32 = 400.0 * DEGREES;
const OFF_WALL: f32 = 65.0;
const SMOKE_COMMIT: f32 = 0.15;
const SMOKE_ENDS: f32 = 0.25;
const TELLS_END: f32 = 0.75;

// Ability_Wushu_Q
const RISE: f32 = 0.35;
const RISE_FROM: f32 = 0.1;
const RISE_ENDS: f32 = 0.25;
const RISE_MOST: f32 = 2000.0;
const RISE_SIDE: f32 = 1000.0;

// Ability_Wushu_E
const PRIMING: f32 = 1.0;
const PRIMED: f32 = 7.5;
const BONUS: f32 = 0.2;
const WARNS: f32 = 3.0;
const DASH: f32 = 0.45;
const DASH_ENDS: f32 = 0.15;
const DASH_SPEED: f32 = 4500.0;
const DASH_MOVES: f32 = 0.85;
const DASH_PULL: f32 = 100_000.0;
const DASH_BRAKES: f32 = 27_000.0;
const DASH_SIDEWAYS: f32 = 50_000.0;
const DASH_WALL: f32 = 0.642_787_6;
const KILLS_FOR_DASH: i32 = 2;

// Ability_Wushu_Passive
const GLIDE_SPEED: f32 = 520.0;
const GLIDE_FALL: f32 = 210.0;
const GLIDE_PULL: f32 = 30.0;
const GLIDE_MOST: f32 = 550.0;
const GLIDE_GRAVITY: f32 = 0.06;
const GLIDE_TOP: f32 = 0.8;
const GLIDE_FLOOR: f32 = 35.0;

// What is heard of it (FXC_Wushu_Glide, FXC_Wushu_GlideLand): one that comes soon after another is quieter, and turning changes it
const GLIDE_QUIET: f32 = 0.1;
const GLIDE_RESTS: f32 = 1.0;
const LAND_QUIET: f32 = 0.35;
const LAND_RESTS: f32 = 0.75;
const LAND_LATE: f32 = 0.6;
const TURNS: f32 = 10.0 * DEGREES;
const TURN_EASES: f32 = 0.25;
/// Seconds: the view only turns once per frame, and a step without it is not looking straight.
const FRAME: f32 = 0.035;

// FXC_Wushu_4_SmokeProjectile: the turns of the smoke add up, and what they were fades
const BANK_EVERY: f32 = 0.05;
const BANK_STAYS: f32 = 0.8;
const BANK_MOST: f32 = 45.0 * DEGREES;

// Ability_Wushu_X_Dagger_Production
const FIRST_DRAW: f32 = 1.02;
const SHOWN: f32 = 0.55;
const DRAW: f32 = 0.5;
const FAST_DRAW: f32 = 0.15;
const THROW_EVERY: f32 = 0.167;
const BURST_COMMIT: f32 = 0.45;
const BURST_SPREAD: f32 = 3.0;
const POINTS: i32 = 8;

const LONG_AGO: f32 = 9999.0;
const THROWS: [&str; 5] = [
    "knives.throw1",
    "knives.throw2",
    "knives.throw3",
    "knives.throw4",
    "knives.throw5",
];
const BURSTS: [&str; 5] = [
    "knives.burst1",
    "knives.burst2",
    "knives.burst3",
    "knives.burst4",
    "knives.burst5",
];

fn toward(from: f32, to: f32, most: f32) -> f32 {
    clamp(to - from, -most, most)
}

/// The requested way, no longer than 1.
fn wanted(c: &Command) -> Vec3 {
    let (s, k) = (c.yaw.sin(), c.yaw.cos());
    let d = vec3(k * c.forward - s * c.side, s * c.forward + k * c.side, 0.0);
    let n = d.x.hypot(d.y);
    if n > 1.0 { d * (1.0 / n) } else { d }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hands {
    Weapon,
    Smoke,
    Updraft,
    Dash,
    Knives,
}

/// Of the dash that is getting ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wind {
    Still,
    Priming,
    Primed,
    Bonus,
}

#[derive(Clone)]
pub struct Jett {
    kit: Kit,
    hands: Hands,
    /// What they return to.
    back: Hands,
    /// Since they took it.
    t: f32,
    /// To it, in this step.
    returned: bool,
    /// Since the updraft and the dash began: each goes on when the other takes the hands.
    rise: f32,
    dashed: f32,
    smokes: i32,
    updrafts: i32,
    dashes: i32,
    /// The one that bends; 0: none.
    smoke: i32,
    last_id: i32,
    /// Since the key of the smoke was released.
    let_go: f32,
    /// How high it already was when the updraft began.
    jump_z: f32,
    wind: Wind,
    t_wind: f32,
    warned: bool,
    /// Direction.
    dash: Vec3,
    daggers: i32,
    /// The knives have already been out.
    drawn: bool,
    /// And were shown for long enough: until then they come out as if for the first time.
    shown: bool,
    /// Seconds until they are ready, and until the next throw.
    draw: f32,
    wait: f32,
    last_burst: bool,
    gliding: bool,
    /// Seconds since the last glide began and since it ended.
    t_glide: f32,
    t_glided: f32,
    /// Where one looked, and seconds since it last changed.
    yaw: f32,
    t_straight: f32,
    /// Seconds that a key pressed too soon still waits.
    asked: [f32; ABILITIES],
}

impl Default for Jett {
    fn default() -> Self {
        let mut j = Self {
            kit: Kit::default(),
            hands: Hands::Weapon,
            back: Hands::Weapon,
            t: 0.0,
            returned: false,
            rise: LONG_AGO,
            dashed: LONG_AGO,
            smokes: 2,
            updrafts: 1,
            dashes: 1,
            smoke: 0,
            last_id: 0,
            let_go: -1.0,
            jump_z: 0.0,
            wind: Wind::Still,
            t_wind: 0.0,
            warned: false,
            dash: Vec3::default(),
            daggers: 0,
            drawn: false,
            shown: false,
            draw: 0.0,
            wait: 0.0,
            last_burst: false,
            gliding: false,
            t_glide: LONG_AGO,
            t_glided: LONG_AGO,
            yaw: 0.0,
            t_straight: 0.0,
            asked: [0.0; ABILITIES],
        };
        j.refill();
        j
    }
}

impl Jett {
    pub const DAGGERS: i32 = 5;

    pub fn gliding(&self) -> bool {
        self.gliding
    }

    fn can_dash(&self) -> bool {
        self.hands != Hands::Dash && matches!(self.wind, Wind::Primed | Wind::Bonus)
    }

    fn fill(&mut self) {
        self.smokes = 2;
        self.updrafts = 1;
        self.dashes = 1;
        self.kit.ultimate = Points {
            now: POINTS,
            most: POINTS,
            active: false,
        };
        self.kit.recharge = Kills {
            now: 0,
            needed: KILLS_FOR_DASH,
        };
    }

    fn take(&mut self, what: Hands) {
        if matches!(self.hands, Hands::Knives | Hands::Weapon) {
            self.back = self.hands;
        }
        self.hands = what;
        self.t = 0.0;
    }

    /// The knives, when they were out and some are left, or else the weapon.
    fn give_back(&mut self) {
        if self.back == Hands::Knives && self.daggers <= 0 {
            self.back = Hands::Weapon;
            self.drawn = false;
        }
        self.hands = self.back;
        self.t = 0.0;
        self.returned = true;
    }

    fn put_away(&mut self) {
        self.hands = Hands::Weapon;
        self.back = Hands::Weapon;
    }

    fn draw_knives(&mut self, ready: f32, called: &'static str) {
        self.wait = 0.0;
        self.draw = if self.shown { ready } else { FIRST_DRAW };
        self.kit
            .say(if self.shown { called } else { "knives.first" });
    }

    /// The keys. The updraft and the dash take the hands from anything, even from each other (OverrideHolstering); the others, when they
    /// come too soon, wait a little for them.
    fn answer(&mut self, input: &AbilityInput, p: &Player) {
        for (asked, &clicked) in self.asked.iter_mut().zip(&input.clicked) {
            *asked = if clicked { WAITS } else { *asked - STEP };
        }
        // getting the dash ready takes nothing to the hands
        if input.clicked[E] && self.wind == Wind::Still && self.dashes > 0 {
            self.dashes -= 1;
            self.wind = Wind::Priming;
            self.t_wind = 0.0;
            self.kit.recharge.now = 0;
            self.kit.say("dash.prime");
        }
        if matches!(self.wind, Wind::Still | Wind::Priming) {
            self.asked[E] = 0.0;
        }
        if self.asked[E] > 0.0 && self.can_dash() {
            self.asked = Default::default();
            self.begin_dash(input);
        }
        if self.asked[Q] > 0.0 && self.updrafts > 0 {
            self.asked = Default::default();
            self.updrafts -= 1;
            // the smoke stops bending; the dash goes on to its end, brakes included, because in the game its state
            // does nothing when another ability takes the hands
            self.smoke = 0;
            self.jump_z = if p.on_ground {
                0.0
            } else {
                (p.pos.z + p.height / 2.0 - p.output).max(0.0)
            };
            self.take(Hands::Updraft);
            self.rise = 0.0;
            self.kit.say("updraft");
            return;
        }
        if self.blocks_weapons() {
            return;
        }
        let u = self.kit.ultimate;
        if self.asked[C] > 0.0 && self.smokes > 0 {
            self.asked = Default::default();
            self.take(Hands::Smoke);
            self.throw_smoke(input);
        } else if self.asked[X] > 0.0
            && self.hands != Hands::Knives
            && (self.drawn || u.now >= u.most)
        {
            self.asked = Default::default();
            self.take(Hands::Knives);
            self.back = Hands::Knives;
            if !std::mem::replace(&mut self.drawn, true) {
                self.kit.ultimate.now = 0;
                self.daggers = Self::DAGGERS;
                self.shown = false;
            }
            self.draw_knives(DRAW, "knives.again");
        }
    }

    fn falls(c: &Command, p: &Player) -> bool {
        c.jump_held && !p.on_ground && p.vel.z <= 0.0
    }

    fn throw_smoke(&mut self, input: &AbilityInput) {
        self.smokes -= 1;
        self.last_id += 1;
        self.smoke = self.last_id;
        self.let_go = -1.0;
        let look = input.look;
        let flat = look.x.hypot(look.y);
        let rise = (look.z.atan2(flat) + THROW_UP).min(89.0 * DEGREES);
        let way = if flat > 1e-4 {
            vec3(look.x / flat, look.y / flat, 0.0)
        } else {
            vec3(1.0, 0.0, 0.0)
        };
        let from = input.eye + up(THROW_OVER);
        self.kit.thrown.push(Thrown {
            id: self.smoke,
            pos: from,
            before: from,
            vel: (way * rise.cos() + up(rise.sin())) * THROWN,
            ..Default::default()
        });
        self.kit.say_of("smoke.throw", self.smoke, from, 1.0);
        self.kit.say_of("smoke.fly", self.smoke, from, 1.0);
    }

    fn glide(&mut self, glides: bool, input: &AbilityInput, p: &Player, dt: f32) {
        self.t_glide += dt;
        self.t_glided += dt;
        let before = std::mem::replace(&mut self.yaw, input.moves.yaw);
        let turned = remainder(input.moves.yaw - before, TAU).abs();
        self.t_straight = if turned >= TURNS * dt {
            0.0
        } else {
            self.t_straight + dt
        };
        let goal = if self.t_straight < FRAME { 1.0 } else { 0.0 };
        self.kit.turning += (goal - self.kit.turning) * (dt / TURN_EASES).min(1.0);
        let none = Vec3::default();
        if glides && !self.gliding {
            let strength =
                GLIDE_QUIET + (1.0 - GLIDE_QUIET) * (self.t_glide / GLIDE_RESTS).min(1.0);
            self.kit.say_of("glide.jump", 0, none, strength);
            self.kit.say("glide.start");
            self.t_glide = 0.0;
            self.kit.turning = 0.0;
        } else if !glides && self.gliding {
            self.kit.say("glide.end");
            self.t_glided = 0.0;
        }
        self.gliding = glides;
        if p.on_ground && self.t_glided <= LAND_LATE {
            let strength = LAND_QUIET + (1.0 - LAND_QUIET) * (self.t_glide / LAND_RESTS).min(1.0);
            self.kit.say_of("glide.land", 0, none, strength);
            self.t_glided = LONG_AGO;
        }
    }

    fn fly(&mut self, input: &AbilityInput, world: &World, dt: f32) {
        let mut thrown = std::mem::take(&mut self.kit.thrown);
        for s in &mut thrown {
            s.before = s.pos;
            s.age += dt;
            let yaws = |v: Vec3| v.y.atan2(v.x);
            let rises = |v: Vec3| v.z.atan2(v.x.hypot(v.y));
            let (yaw, rise) = (yaws(s.vel), rises(s.vel));
            if s.id == self.smoke && self.let_go < 0.0 && (input.down[C] || self.t < SMOKE_COMMIT) {
                // turns to where one looks, and keeps its speed
                let speed = length(s.vel);
                let most = BENDS * dt * s.vel.x.hypot(s.vel.y) / speed;
                let g = yaw + toward(0.0, remainder(yaws(input.look) - yaw, TAU), most);
                let up = input.look.z * speed;
                let across = (speed * speed - up * up).max(0.0).sqrt();
                s.vel = vec3(g.cos() * across, g.sin() * across, up);
            } else {
                s.vel.z -= THROW_FALLS * dt;
            }
            let bank = |b: f32, turn: f32| {
                b * BANK_STAYS.powf(dt / BANK_EVERY) + turn / BANK_EVERY / BANK_MOST
            };
            s.yawing = bank(s.yawing, remainder(yaws(s.vel) - yaw, TAU));
            s.pitching = bank(s.pitching, rises(s.vel) - rise);
            let to = s.pos + s.vel * dt;
            let c = world.raycast(s.pos, to, false);
            s.pos = if c.found {
                s.pos + (to - s.pos) * c.t
            } else {
                to
            };
            if !c.found && s.age < THROW_LASTS {
                continue;
            }
            if c.found {
                // off the wall, and never through the one across from it
                let n = if dot(c.n, s.vel) > 0.0 {
                    c.n * -1.0
                } else {
                    c.n
                };
                let near = s.pos + n;
                let other = world.raycast(near, near + n * OFF_WALL, false);
                s.pos = near + n * (OFF_WALL * if other.found { other.t * 0.9 } else { 1.0 });
            }
            self.kit.clouds.push(SmokeCloud {
                id: s.id,
                center: s.pos,
                age: 0.0,
            });
            self.kit.say_of("smoke.open", s.id, s.pos, 1.0);
            if s.id == self.smoke {
                self.smoke = 0;
            }
            s.id = 0;
        }
        thrown.retain(|s| s.id != 0);
        self.kit.thrown = thrown;
        let mut clouds = std::mem::take(&mut self.kit.clouds);
        for c in &mut clouds {
            let before = c.left();
            c.age += dt;
            if before > TELLS_END && c.left() <= TELLS_END {
                self.kit.say_of("smoke.ends", c.id, c.center, 1.0);
            }
            if before > 0.0 && c.left() <= 0.0 {
                self.kit.say_of("smoke.closes", c.id, c.center, 1.0);
            }
        }
        clouds.retain(|c| !c.gone());
        self.kit.clouds = clouds;
    }

    fn begin_dash(&mut self, input: &AbilityInput) {
        self.wind = Wind::Still;
        self.take(Hands::Dash);
        self.dashed = 0.0;
        self.smoke = 0;
        let c = &input.moves;
        let way = wanted(c);
        let n = way.x.hypot(way.y);
        self.dash = if n > 0.01 {
            way * (1.0 / n)
        } else {
            ahead(c.yaw)
        };
        let (s, k) = (c.yaw.sin(), c.yaw.cos());
        let forward = self.dash.x * k + self.dash.y * s;
        let left = self.dash.x * -s + self.dash.y * k;
        // diagonals go with the side they are closest to; halfway, forward and back win
        self.kit.say(if forward.abs() >= left.abs() - 0.001 {
            if forward > 0.0 {
                "dash.forward"
            } else {
                "dash.reverse"
            }
        } else if left > 0.0 {
            "dash.left"
        } else {
            "dash.right"
        });
    }

    fn knives(&mut self, input: &AbilityInput, dt: f32) {
        if self.draw > 0.0 {
            self.draw -= dt;
            self.shown = self.shown || self.draw <= FIRST_DRAW - SHOWN;
            return;
        }
        self.wait = (self.wait - dt).max(0.0);
        if self.wait > 0.0 {
            return;
        }
        if self.daggers <= 0 {
            self.drawn = false;
            self.put_away();
            self.kit.say("down");
            return;
        }
        let first = Self::DAGGERS - self.daggers;
        let shot = |count, spread| AbilityShot {
            count,
            spread,
            from: input.eye,
            dir: input.look,
            first,
        };
        let none = Vec3::default();
        if input.burst {
            self.kit.shots.push(shot(self.daggers, BURST_SPREAD));
            let name = BURSTS[self.daggers as usize - 1];
            self.kit.say_of(name, self.daggers, none, 1.0);
            self.daggers = 0;
            self.wait = BURST_COMMIT;
            self.last_burst = true;
        } else if input.fire {
            self.kit.shots.push(shot(1, 0.0));
            self.kit
                .say_of(THROWS[first as usize], first + 1, none, 1.0);
            self.daggers -= 1;
            self.wait = THROW_EVERY;
            self.last_burst = false;
        }
    }

    fn show(&mut self) {
        let (hands, u) = (self.hands, self.kit.ultimate);
        let slot = |charges, most, ready, held| AbilitySlot {
            charges,
            most,
            ready: ready || held,
            held,
        };
        let windy = self.wind != Wind::Still;
        self.kit.slots = [
            slot(self.smokes, 2, self.smokes > 0, hands == Hands::Smoke),
            slot(self.updrafts, 1, self.updrafts > 0, hands == Hands::Updraft),
            slot(
                self.dashes,
                1,
                self.dashes > 0,
                hands == Hands::Dash || windy,
            ),
            AbilitySlot {
                charges: self.drawn as i32,
                most: 1,
                ready: self.drawn || u.now >= u.most,
                held: hands == Hands::Knives,
            },
        ];
        self.kit.timer = if self.wind == Wind::Primed {
            Timer {
                left: PRIMED - self.t_wind,
                whole: PRIMED,
            }
        } else {
            Timer::default()
        };
        self.kit.ultimate.active = self.drawn;
        self.kit.ammo = if hands == Hands::Knives {
            self.daggers
        } else {
            -1
        };
        self.kit.magazine = Self::DAGGERS;
    }
}

impl AbilityKit for Jett {
    fn kit(&self) -> &Kit {
        &self.kit
    }
    fn kit_mut(&mut self) -> &mut Kit {
        &mut self.kit
    }
    fn file(&self) -> &'static str {
        "Jett.abilities"
    }

    fn refill(&mut self) {
        self.put_away();
        self.t = 0.0;
        self.rise = LONG_AGO;
        self.dashed = LONG_AGO;
        self.fill();
        self.smoke = 0;
        self.let_go = -1.0;
        self.wind = Wind::Still;
        self.t_wind = 0.0;
        self.daggers = 0;
        self.drawn = false;
        self.shown = false;
        self.gliding = false;
        self.t_glide = LONG_AGO;
        self.t_glided = LONG_AGO;
        self.asked = Default::default();
        let kit = &mut self.kit;
        kit.turning = 0.0;
        kit.clouds.clear();
        kit.thrown.clear();
        kit.shots.clear();
        kit.events.clear();
        kit.say("reset");
        self.show();
    }

    fn drop_all(&mut self) {
        if self.hands != Hands::Weapon {
            self.kit.say("down");
        }
        self.put_away();
        if self.wind != Wind::Still {
            self.kit.say("dash.over");
        }
        self.wind = Wind::Still;
        self.rise = LONG_AGO;
        self.dashed = LONG_AGO;
        self.asked = Default::default();
        if std::mem::take(&mut self.gliding) {
            self.kit.say("glide.end");
        }
        self.smoke = 0;
        self.daggers = 0;
        self.drawn = false;
        self.show();
    }

    fn push(&self, c: &mut Command, p: &Player, world: &World, dt: f32) {
        let slow = p.tagged();
        let way = wanted(c);
        let falls = Self::falls(c, p);
        if falls {
            c.gravity *= GLIDE_GRAVITY;
            c.top *= GLIDE_TOP;
        }
        if falls
            && !world
                .raycast(p.pos + up(1.0), p.pos - up(GLIDE_FLOOR), true)
                .found
        {
            let to = vec3(
                way.x * GLIDE_SPEED * (1.0 - slow),
                way.y * GLIDE_SPEED * (1.0 - slow),
                p.vel.z.max(-GLIDE_FALL),
            ) - p.vel;
            let mut f = to * GLIDE_PULL;
            let n = length(f);
            if n > GLIDE_MOST {
                f = f * (GLIDE_MOST / n);
            }
            c.force = c.force + f;
        }
        if self.rise >= RISE_FROM && self.rise < RISE {
            let u = ((self.rise + dt) / RISE).min(1.0);
            let strength = 1150.0 - 450.0 * (self.jump_z / 200.0).clamp(0.0, 1.0);
            let rises = strength
                * (1.0 - 0.5 * slow)
                * if u < 0.35 {
                    curve_piece(u, (0.0, 0.0, 0.568_101_8), (0.35, 0.1, 0.618_768_6))
                } else {
                    curve_piece(u, (0.35, 0.1, 0.618_760_8), (1.0, 1.0, 0.0))
                };
            c.force.z += (rises - p.vel.z).clamp(0.0, RISE_MOST) / dt;
            c.force = c.force + way * (RISE_SIDE * (1.0 - slow));
        }
        if self.dashed < DASH {
            let u = self.dashed / DASH;
            let now = p.vel.x * self.dash.x + p.vel.y * self.dash.y;
            let ends = u >= DASH_MOVES;
            let speed = DASH_SPEED
                * if u < 0.7 {
                    0.6
                } else {
                    curve_piece(u, (0.7, 0.6, 0.0), (1.3, 0.7, 0.0))
                };
            let along = if ends {
                toward(now, 0.0, DASH_BRAKES * dt)
            } else {
                toward(now, speed, DASH_PULL * dt)
            };
            let side = vec3(p.vel.x, p.vel.y, 0.0) - self.dash * now;
            c.force = c.force + self.dash * (along / dt);
            let n = side.x.hypot(side.y);
            if ends && n > 0.0 {
                c.force = c.force - side * ((DASH_SIDEWAYS * dt / n).min(1.0) / dt);
            }
        }
    }

    fn step(&mut self, input: &AbilityInput, p: &Player, world: &World, dt: f32) {
        self.t += dt;
        self.rise += dt;
        if self.dashed < DASH {
            self.dashed += dt;
            let n = length(p.wall);
            let stopped = n > 0.0 && -dot(p.wall, self.dash) / n > DASH_WALL;
            if stopped || self.dashed >= DASH {
                self.dashed = LONG_AGO;
                if self.hands == Hands::Dash {
                    self.t = DASH;
                }
                self.kit.say("dash.arrive");
            }
        }
        self.t_wind += dt;
        self.fly(input, world, dt);

        self.glide(Self::falls(&input.moves, p), input, p, dt);

        match self.hands {
            Hands::Smoke => {
                if self.let_go < 0.0
                    && self.t >= SMOKE_COMMIT
                    && (!input.down[C] || self.smoke == 0)
                {
                    self.let_go = 0.0;
                    self.smoke = 0;
                    self.kit.say("smoke.letgo");
                } else if self.let_go >= 0.0 {
                    self.let_go += dt;
                    if self.let_go >= SMOKE_ENDS {
                        self.give_back();
                    }
                }
            }
            Hands::Updraft if self.t >= RISE + RISE_ENDS => self.give_back(),
            Hands::Dash if self.t >= DASH + DASH_ENDS => self.give_back(),
            Hands::Knives if input.leaves => {
                self.put_away();
                if self.daggers <= 0 {
                    self.drawn = false; // spent: the next one starts from the beginning
                }
                self.kit.say("down");
            }
            Hands::Knives => self.knives(input, dt),
            _ => {}
        }

        match self.wind {
            Wind::Priming if self.t_wind >= PRIMING => {
                self.wind = Wind::Primed;
                self.t_wind -= PRIMING;
                self.warned = false;
                self.kit.say("dash.ready");
            }
            Wind::Primed => {
                if !self.warned && self.t_wind >= PRIMED - WARNS {
                    self.warned = true;
                    self.kit.say("dash.warning");
                }
                if self.t_wind >= PRIMED {
                    self.wind = Wind::Bonus;
                    self.t_wind = 0.0;
                    self.kit.say("dash.bonus");
                }
            }
            Wind::Bonus if self.t_wind >= BONUS => {
                self.wind = Wind::Still;
                self.kit.say("dash.over");
            }
            _ => {}
        }

        self.answer(input, p);
        if std::mem::take(&mut self.returned) && !self.blocks_weapons() {
            if self.hands == Hands::Knives {
                self.draw_knives(FAST_DRAW, "knives.back");
            } else {
                self.kit.say("down");
            }
        }
        if self.kit.endless {
            self.fill();
        }
        self.show();
    }

    fn killed(&mut self, by_ability: bool) {
        let u = &mut self.kit.ultimate;
        if !by_ability && u.now < u.most {
            u.now += 1;
            if u.now == u.most {
                self.kit.say("ultimate.ready");
            }
        }
        if self.dashes == 0 && self.wind == Wind::Still {
            self.kit.recharge.now += 1;
            if self.kit.recharge.now >= self.kit.recharge.needed {
                self.kit.recharge.now = 0;
                self.dashes = 1;
                self.kit.say("dash.recharged");
            }
        }
        // only the ones thrown one by one come back
        if by_ability && !self.last_burst && self.drawn {
            self.daggers = Self::DAGGERS;
        }
        self.show();
    }

    fn takes_hands(&self) -> bool {
        self.hands != Hands::Weapon
    }
    fn blocks_weapons(&self) -> bool {
        matches!(self.hands, Hands::Smoke | Hands::Updraft | Hands::Dash)
    }
}
