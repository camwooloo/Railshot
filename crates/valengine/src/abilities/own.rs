//! Not in the original: abilities for games without an agent of VALORANT. Smoke (C), healing (Q), a dash (E) and a charge that
//! explodes (X). The gun stays in the hands. What is spent comes back with time, and kills bring the dash at once.
use crate::abilities::*;

const SMOKES: i32 = 2;
const POINTS: i32 = 6;
/// Seconds until another one is there, by the keys.
const BACK: [f32; 3] = [20.0, 26.0, 9.0];

/// Of both things that are thrown.
const THROWN: f32 = 2300.0;
const THROW_UP: f32 = 9.0 * DEGREES;
const FALLS: f32 = 1900.0;
/// What is left of the speed after a wall.
const BOUNCES: f32 = 0.42;
const ROUND: f32 = 5.0;
const POPS: f32 = 1.5;
const EXPLODES: f32 = 1.7;
const BEEPS: f32 = 0.34;

const HEALS: f32 = 60.0;
const HEALING: f32 = 2.4;

const DASH: f32 = 0.2;
const DASH_SPEED: f32 = 2900.0;
const DASH_PULL: f32 = 60_000.0;
const DASH_ENDS: f32 = 0.06;
const DASH_LEAVES: f32 = 700.0;

pub const BLAST: f32 = 620.0;
const BLAST_MOST: f32 = 240.0;

#[derive(Clone)]
pub struct Own {
    kit: Kit,
    /// Seconds until the next one of each comes back.
    waits: [f32; 3],
    charges: [i32; 3],
    last_id: i32,
    healing: f32,
    dashed: f32,
    dash: Vec3,
}

const LONG_AGO: f32 = 9999.0;

impl Default for Own {
    fn default() -> Self {
        let mut o = Self {
            kit: Kit::default(),
            waits: BACK,
            charges: [0; 3],
            last_id: 0,
            healing: 0.0,
            dashed: LONG_AGO,
            dash: Vec3::default(),
        };
        o.refill();
        o
    }
}

impl Own {
    fn most(k: usize) -> i32 {
        if k == C { SMOKES } else { 1 }
    }

    fn fill(&mut self) {
        self.charges = [C, Q, E].map(Self::most);
        self.waits = BACK;
        self.kit.ultimate = Points {
            now: POINTS,
            most: POINTS,
            active: false,
        };
    }

    fn show(&mut self) {
        let u = self.kit.ultimate;
        let held = [false, self.healing > 0.0, self.dashed < DASH];
        for (k, held) in held.into_iter().enumerate() {
            let charges = self.charges[k];
            self.kit.slots[k] = AbilitySlot {
                charges,
                most: Self::most(k),
                ready: charges > 0 || held,
                held,
                wait: if charges > 0 { 0.0 } else { self.waits[k] },
            };
        }
        let flies = self.kit.charge.is_some();
        self.kit.slots[X] = AbilitySlot {
            charges: i32::from(flies),
            most: 1,
            ready: flies || u.now >= u.most,
            held: flies,
            wait: 0.0,
        };
        self.kit.ultimate.active = flies;
    }

    fn throw(&mut self, input: &AbilityInput, p: &Player) -> i32 {
        self.last_id += 1;
        let look = input.look;
        let flat = look.x.hypot(look.y).max(1e-4);
        let rise = (look.z.atan2(flat) + THROW_UP).min(89.0 * DEGREES);
        let way = vec3(look.x / flat, look.y / flat, 0.0);
        let from = input.eye - up(12.0);
        self.kit.thrown.push(Thrown {
            id: self.last_id,
            pos: from,
            before: from,
            vel: (way * rise.cos() + up(rise.sin())) * THROWN + p.vel * 0.5,
            ..Default::default()
        });
        self.kit.say_of("throw", self.last_id, from, 1.0);
        self.last_id
    }

    fn answer(&mut self, input: &AbilityInput, p: &Player) {
        let asked = |k: usize| input.clicked[k];
        if asked(C) && self.charges[C] > 0 {
            self.charges[C] -= 1;
            self.throw(input, p);
        }
        if asked(Q) && self.charges[Q] > 0 && input.hurt && self.healing <= 0.0 {
            self.charges[Q] -= 1;
            self.healing = HEALING;
            self.kit.say("heal");
        }
        if asked(E) && self.charges[E] > 0 && self.dashed >= DASH + DASH_ENDS {
            self.charges[E] -= 1;
            self.dashed = 0.0;
            let c = &input.moves;
            let way = wanted(c);
            let n = way.x.hypot(way.y);
            self.dash = if n > 0.01 {
                way * (1.0 / n)
            } else {
                ahead(c.yaw)
            };
            self.kit.say_of("dash", 0, p.pos, 1.0);
        }
        let u = self.kit.ultimate;
        if asked(X) && self.kit.charge.is_none() && u.now >= u.most {
            self.kit.ultimate.now = 0;
            self.kit.charge = Some(self.throw(input, p));
        }
    }

    fn fly(&mut self, world: &World, dt: f32) {
        let mut thrown = std::mem::take(&mut self.kit.thrown);
        for s in &mut thrown {
            s.before = s.pos;
            let before = s.age;
            s.age += dt;
            s.vel.z -= FALLS * dt;
            let to = s.pos + s.vel * dt;
            let c = world.raycast(s.pos, to + s.vel * (ROUND / length(s.vel).max(1.0)), false);
            let mut rests = false;
            if c.found {
                let n = if dot(c.n, s.vel) > 0.0 {
                    c.n * -1.0
                } else {
                    c.n
                };
                let into = dot(s.vel, n);
                s.vel = (s.vel - n * (into * 2.0)) * BOUNCES;
                rests = n.z > 0.6 && length(s.vel) < 260.0;
                if rests {
                    s.vel = Vec3::default();
                } else {
                    let loud = (-into / 1500.0).min(1.0);
                    self.kit.say_of("bounce", s.id, s.pos, loud);
                }
            } else {
                s.pos = to;
            }
            let id = s.id;
            if self.kit.charge == Some(id) {
                if (before / BEEPS) as i32 != (s.age / BEEPS) as i32 {
                    self.kit.say_of("beep", id, s.pos, 1.0);
                }
                if s.age >= EXPLODES {
                    self.kit.charge = None;
                    self.kit.say_of("boom", id, s.pos, 1.0);
                    self.kit.blasts.push(Blast {
                        at: s.pos + up(20.0),
                        radius: BLAST,
                        most: BLAST_MOST,
                    });
                    s.id = 0;
                }
            } else if rests || s.age >= POPS {
                self.kit.clouds.push(SmokeCloud {
                    id,
                    center: s.pos + up(90.0),
                    age: 0.0,
                    own: true,
                });
                self.kit.say_of("pop", id, s.pos, 1.0);
                s.id = 0;
            }
        }
        thrown.retain(|s| s.id != 0);
        self.kit.thrown = thrown;
        self.kit.clouds.iter_mut().for_each(|c| c.age += dt);
        self.kit.clouds.retain(|c| !c.gone());
    }
}

impl AbilityKit for Own {
    fn kit(&self) -> &Kit {
        &self.kit
    }
    fn kit_mut(&mut self) -> &mut Kit {
        &mut self.kit
    }
    fn file(&self) -> &'static str {
        own_view::FILE
    }

    fn refill(&mut self) {
        self.kit = Kit {
            endless: self.kit.endless,
            ..Kit::default()
        };
        self.fill();
        (self.healing, self.dashed) = (0.0, LONG_AGO);
        self.kit.say("reset");
        self.show();
    }

    fn drop_all(&mut self) {
        (self.healing, self.dashed) = (0.0, LONG_AGO);
        self.show();
    }

    fn push(&self, c: &mut Command, p: &Player, _: &World, dt: f32) {
        if self.dashed >= DASH + DASH_ENDS {
            return;
        }
        let moves = self.dashed < DASH;
        let now = dot(vec3(p.vel.x, p.vel.y, 0.0), self.dash);
        let goal = if moves {
            DASH_SPEED
        } else {
            now.min(DASH_LEAVES)
        };
        let most = DASH_PULL * 2.0 * dt;
        c.force = c.force + self.dash * ((goal - now).clamp(-most, most) / dt);
        if moves {
            // along a line, whatever it was doing
            let side = vec3(p.vel.x, p.vel.y, 0.0) - self.dash * now;
            let n = length(side);
            if n > 0.0 {
                c.force = c.force - side * ((DASH_PULL * dt / n).min(1.0) / dt);
            }
            c.gravity *= 0.25;
        }
    }

    fn step(&mut self, input: &AbilityInput, p: &Player, world: &World, dt: f32) {
        self.dashed += dt;
        self.fly(world, dt);
        if self.healing > 0.0 {
            let now = dt.min(self.healing);
            self.healing -= now;
            self.kit.heals += HEALS * now / HEALING;
        }
        for k in [C, Q, E] {
            if self.charges[k] >= Self::most(k) {
                self.waits[k] = BACK[k];
                continue;
            }
            self.waits[k] -= dt;
            if self.waits[k] <= 0.0 {
                self.charges[k] += 1;
                self.waits[k] = BACK[k];
                self.kit.say("ready");
            }
        }
        self.answer(input, p);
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
                self.kit.say("ultimate");
            }
        }
        self.charges[E] = 1;
        self.show();
    }

    fn takes_hands(&self) -> bool {
        false
    }
    fn blocks_weapons(&self) -> bool {
        false
    }
}

/// The requested way, no longer than 1.
pub(super) fn wanted(c: &Command) -> Vec3 {
    let (s, k) = (c.yaw.sin(), c.yaw.cos());
    let d = vec3(k * c.forward - s * c.side, s * c.forward + k * c.side, 0.0);
    let n = d.x.hypot(d.y);
    if n > 1.0 { d * (1.0 / n) } else { d }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::movement::STEP;

    fn press(o: &mut Own, k: usize, p: &Player, w: &World) {
        let mut input = AbilityInput::default();
        input.clicked[k] = true;
        input.eye = p.pos + up(175.0);
        o.step(&input, p, w, STEP);
    }
    fn wait(o: &mut Own, seconds: f32, p: &Player, w: &World) {
        for _ in 0..(seconds / STEP) as usize {
            o.step(&AbilityInput::default(), p, w, STEP);
        }
    }

    #[test]
    fn what_is_spent_comes_back() {
        let (mut o, p, w) = (Own::default(), Player::default(), World::default());
        for left in [1, 0, 0] {
            press(&mut o, C, &p, &w);
            assert_eq!(o.kit.slots[C].charges, left);
        }
        wait(&mut o, 2.0, &p, &w);
        assert_eq!(o.kit.clouds.len(), 2);
        assert!(o.kit.slots[C].wait > 15.0);
        wait(&mut o, 12.0, &p, &w);
        assert!(o.kit.clouds.is_empty());
        wait(&mut o, 28.0, &p, &w);
        assert_eq!(o.kit.slots[C].charges, 2);
    }

    #[test]
    fn healing_gives_as_much_as_it_says() {
        let (mut o, p, w) = (Own::default(), Player::default(), World::default());
        press(&mut o, Q, &p, &w);
        wait(&mut o, 3.0, &p, &w);
        assert!((o.kit.heals - HEALS).abs() < 0.1, "{}", o.kit.heals);
    }

    #[test]
    fn the_charge_explodes_once_and_needs_kills() {
        let (mut o, p, w) = (Own::default(), Player::default(), World::default());
        press(&mut o, X, &p, &w);
        press(&mut o, X, &p, &w);
        wait(&mut o, 2.0, &p, &w);
        assert_eq!(o.kit.blasts.len(), 1);
        for _ in 0..POINTS {
            assert!(!o.kit.slots[X].ready);
            o.killed(false);
        }
        assert!(o.kit.slots[X].ready);
    }

    #[test]
    fn a_dash_goes_its_way_and_ends() {
        let (mut o, mut p, w) = (Own::default(), Player::default(), World::default());
        press(&mut o, E, &p, &w);
        let mut far = 0.0;
        for _ in 0..64 {
            let mut c = Command::default();
            o.push(&mut c, &p, &w, STEP);
            p.vel = p.vel + c.force * STEP;
            far += p.vel.x * STEP;
            o.step(&AbilityInput::default(), &p, &w, STEP);
        }
        assert!(p.vel.x <= DASH_LEAVES + 1.0, "{}", p.vel.x);
        assert!(far > 550.0, "{far}");
        o.killed(false);
        assert_eq!(o.kit.slots[E].charges, 1);
    }
}
