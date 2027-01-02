//! Fixed step player movement. Unit: 1 uu = 1 cm, Z up.
//! Independent of window, video and FPS.
use crate::math::{Vec3, clamp, dot, up, vec3};
use crate::physics::collision::{GroundContact, World};
use crate::physics::rope::Rope;

#[derive(Clone, Debug, PartialEq)]
pub struct MovementSettings {
    pub max_speed: f32,
    pub acceleration: f32,
    pub friction: f32,
    pub min_friction: f32,
    pub braking: f32,
    pub overspeed_decay: f32,
    pub weapon_factor: f32,
    pub walk_factor: f32,
    pub crouch_factor: f32,
    pub air_factor: f32,
    /// In the air, only accelerates up to this speed in the requested direction,
    pub air_limit: f32,
    /// and with half the strength when it is nearly opposite (150 degrees or more).
    pub air_counter: f32,
    pub crouched_jump: f32,
    pub jump_height: f32,
    pub jump_time: f32,
    pub air_control: f32,
    pub radius: f32,
    pub height: f32,
    pub crouched_height: f32,
    pub stair: f32,
    pub standing_eye: f32,
    pub crouched_eye: f32,
    pub crouch_time: f32,
    /// 0 turns off, 1 is the game value.
    pub slow_on_landing: f32,
    pub slow_when_hit: f32,
}

impl Default for MovementSettings {
    fn default() -> Self {
        Self {
            max_speed: 675.0,
            acceleration: 3675.0,
            friction: 4.75,
            min_friction: 900.0,
            braking: 3000.0,
            overspeed_decay: 1300.0,
            weapon_factor: 0.8,
            walk_factor: 0.6,
            crouch_factor: 0.35,
            air_factor: 1.1,
            air_limit: 75.0,
            air_counter: 0.5,
            crouched_jump: 0.975,
            jump_height: 115.0,
            jump_time: 0.675,
            air_control: 0.45,
            radius: 42.0,
            height: 196.0,
            crouched_height: 156.0,
            stair: 45.0,
            standing_eye: 175.0,
            crouched_eye: 135.0,
            crouch_time: 0.275,
            slow_on_landing: 1.0,
            slow_when_hit: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    /// -1 to 1.
    pub forward: f32,
    pub side: f32,
    /// Radians.
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub crouch: bool,
    pub walk: bool,
    pub jump_held: bool,
    /// Of the abilities: added to the speed after everything else (uu/s2), and times the gravity and the most speed.
    pub force: Vec3,
    pub gravity: f32,
    pub top: f32,
    /// Of a bot: the next place on its way.
    pub to: Option<Vec3>,
}

impl Default for Command {
    fn default() -> Self {
        Self {
            forward: 0.0,
            side: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            jump: false,
            crouch: false,
            walk: false,
            jump_held: false,
            force: Vec3::default(),
            gravity: 1.0,
            top: 1.0,
            to: None,
        }
    }
}

/// What a bullet that hits does to the speed. Each kind has its own strength and time; with several at once the slowest wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Bullet,
    FarPellet,
    ThroughWall,
}

impl Tag {
    const ALL: [Tag; 3] = [Tag::Bullet, Tag::FarPellet, Tag::ThroughWall];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Player {
    /// At the feet.
    pub pos: Vec3,
    pub vel: Vec3,
    pub height: f32,
    pub eye: f32,
    pub on_ground: bool,
    /// Height of the support point.
    pub ground_z: f32,
    /// Camera deviation that hides the jump when going up or down a step.
    pub smooth: f32,
    /// Of that deviation.
    pub smooth_speed: f32,
    /// How fast the ground walked on goes up.
    pub climb: f32,
    /// Middle of the body when leaving the ground and at the highest point.
    pub output: f32,
    pub apex: f32,
    /// Greatest feet height since leaving the ground.
    pub peak_feet: f32,
    /// Seconds since landing.
    pub t_landed: f32,
    pub landing_force: f32,
    /// Speed that the wall touched in this step took; zero without one.
    pub wall: Vec3,
    /// The one in the hands, of `World::ropes`.
    pub rope: Option<usize>,
    /// Seconds on it and without one.
    pub t_rope: f32,
    pub t_off_rope: f32,
    /// Wanted, along it.
    pub rope_speed: f32,
    /// The jump key was up since holding it.
    pub may_jump_off: bool,
    /// Seconds since the last hit of each kind of `Tag`.
    pub t_tagged: [f32; 3],
}

impl Default for Player {
    fn default() -> Self {
        Self {
            pos: Vec3::default(),
            vel: Vec3::default(),
            height: 196.0,
            eye: 175.0,
            on_ground: false,
            ground_z: 0.0,
            smooth: 0.0,
            smooth_speed: 0.0,
            climb: 0.0,
            output: 0.0,
            apex: 0.0,
            peak_feet: -1e30,
            t_landed: 9.0,
            landing_force: 0.0,
            wall: Vec3::default(),
            rope: None,
            t_rope: 0.0,
            t_off_rope: 9.0,
            rope_speed: 0.0,
            may_jump_off: false,
            t_tagged: [9.0; 3],
        }
    }
}

impl Player {
    pub fn tag(&mut self, t: Tag) {
        self.t_tagged[t as usize] = 0.0;
    }

    pub fn horizontal_speed(&self) -> f32 {
        self.vel.x.hypot(self.vel.y)
    }

    /// From 0 to 1, how much of the speed the hits are taking now.
    pub fn tagged(&self) -> f32 {
        1.0 - Tag::ALL.iter().fold(1.0f32, |least, &t| {
            least.min(tag_slowdown(t, self.t_tagged[t as usize]))
        })
    }
}

/// Another living character: blocks the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OtherBody {
    pub pos: Vec3,
    pub height: f32,
}

pub const STEP: f32 = 1.0 / 128.0;

/// Maximum slope one can stand on.
const WALKABLE: f32 = 0.7;
const SLACK: f32 = 0.02;
/// Climb for each uu walked on that slope.
const STEEPEST: f32 = 1.02;

/// Curve segment between two points with slopes, as in the game's curves.
fn curve(t: f32, (t0, v0, s0): (f32, f32, f32), (t1, v1, s1): (f32, f32, f32)) -> f32 {
    let d = t1 - t0;
    let u = ((t - t0) / d).clamp(0.0, 1.0);
    let u2 = u * u;
    let u3 = u2 * u;
    (2.0 * u3 - 3.0 * u2 + 1.0) * v0
        + (u3 - 2.0 * u2 + u) * d * s0
        + (3.0 * u2 - 2.0 * u3) * v1
        + (u3 - u2) * d * s1
}

/// Fraction of the speed, `t` in seconds after landing.
pub fn landing_slowdown(t: f32) -> f32 {
    let u = t / 0.5;
    if u >= 1.0 || u <= 0.03 {
        1.0
    } else if u < 0.1 {
        curve(u, (0.03, 1.0, -1.6143), (0.1, 0.5, 0.0))
    } else if u < 0.5 {
        0.5
    } else {
        curve(u, (0.5, 0.5, 0.0), (1.0, 1.0, 2.1377))
    }
}

/// Same, after being hit.
pub fn tag_slowdown(tag: Tag, t: f32) -> f32 {
    let (lasts, speed, out, enter) = match tag {
        Tag::Bullet => (0.75, 0.275, 0.0, 1.4396),
        Tag::FarPellet => (0.5, 0.7, 0.05695, 0.77251),
        Tag::ThroughWall => (0.35, 0.75, 0.0, 0.63454),
    };
    let u = t / lasts;
    if u >= 1.0 {
        1.0
    } else {
        curve(u, (0.0, speed, out), (1.0, 1.0, enter))
    }
}

fn free(p: Vec3, radius: f32, height: f32, m: &World) -> bool {
    m.deeper(p, radius, height).background <= SLACK * 2.0
}

struct Contacts {
    ground: bool,
    wall: bool,
    ground_z: f32,
}

/// Landing on an edge, as the game's own code does it (IsValidLandingSpot and ComputeFloorDist): what is barely touched at the side of
/// the body does not hold it, and whoever falls onto an edge higher than the feet is taken up to it, standing or crouched.
const BARELY: f32 = 0.15;
/// MaxStepHeight: no edge higher than this above the feet.
const STEP_UP: f32 = 45.0;
/// Of the radius: how far from an edge the round base still stands on it; taking the body there is ours.
const HOLDS: f32 = 0.7;

fn pulled_up(radius: f32, height: f32) -> f32 {
    STEP_UP.min(0.9 * (height * 0.5 - radius))
}

/// An edge with the wall going on right above it, as where two pieces of a wall meet: nothing to stand on.
fn inside_wall(t: &GroundContact, body: Vec3, world: &World) -> bool {
    let d = vec3(t.point.x - body.x, t.point.y - body.y, 0.0);
    let away = d.x.hypot(d.y);
    if away < 1.0 {
        return false;
    }
    let (above, way) = (t.point + up(2.0), d * (1.0 / away));
    let (from, until) = (above - way * 2.0, above + way * 2.0);
    world.raycast(from, until, true).found
}

/// Pushes the capsule out of the geometry and removes the velocity against each surface.
fn detach(j: &mut Player, radius: f32, stair: f32, world: &World) -> Contacts {
    let mut c = Contacts {
        ground: false,
        wall: false,
        ground_z: -1e30,
    };
    for _ in 0..8 {
        let t = world.deeper(j.pos, radius, j.height);
        if !t.found || t.background <= SLACK * 0.5 {
            break;
        }
        let edge = t.face_z >= WALKABLE && t.n.z > 0.0 && t.n.z < t.face_z - 0.05;
        let seam = edge && inside_wall(&t, j.pos, world);
        let sideways = (t.point.x - j.pos.x).hypot(t.point.y - j.pos.y);
        // Whoever falls onto an edge ends up on top of it at once; the camera gets there gradually.
        if !j.on_ground
            && edge
            && !seam
            && j.vel.z <= 0.0
            && t.n.z < WALKABLE
            && sideways < radius - BARELY
            && t.point.z - j.pos.z <= pulled_up(radius, j.height)
        {
            let to = (1.0 - radius * HOLDS / sideways).max(0.0);
            let top = vec3(
                j.pos.x + (t.point.x - j.pos.x) * to,
                j.pos.y + (t.point.y - j.pos.y) * to,
                t.point.z + SLACK,
            );
            if free(top, radius, j.height, world) {
                j.smooth = clamp(j.smooth - (top.z - j.pos.z), -stair, stair);
                j.pos = top;
                j.vel.z = 0.0;
                c.ground = true;
                c.ground_z = c.ground_z.max(t.point.z);
                continue;
            }
        }
        // Edge of a low floor: whoever walks climbs it in an arc, without losing speed.
        if j.on_ground
            && !seam
            && t.face_z >= WALKABLE
            && t.n.z > 0.001
            && t.n.z < WALKABLE
            && t.point.z - j.ground_z <= stair
        {
            let dist = radius - t.background;
            let h2 = dist * dist * (1.0 - t.n.z * t.n.z);
            j.pos.z += (radius * radius - h2).max(0.0).sqrt() - dist * t.n.z;
            c.ground = true;
            c.ground_z = c.ground_z.max(t.point.z);
            if j.vel.z < 0.0 {
                j.vel.z = 0.0;
            }
            continue;
        }
        // In the air, the edge of a floor higher than what the jump reaches is a wall: the base of the body counts as flat.
        if !j.on_ground && edge && (t.point.z > j.pos.z + pulled_up(radius, j.height) || seam) {
            let h = (1.0 - t.n.z * t.n.z).max(0.0).sqrt();
            if h > 0.05 {
                let n = vec3(t.n.x / h, t.n.y / h, 0.0);
                j.pos = j.pos + n * SLACK.max(radius - (radius - t.background) * h);
                let d = dot(j.vel, n);
                if d < 0.0 {
                    j.vel = j.vel - n * d;
                    c.wall = true;
                }
                continue;
            }
        }
        if t.n.z > 0.0
            && t.face_z >= WALKABLE
            && !seam
            && (j.on_ground || sideways < radius - BARELY)
        {
            c.ground = true;
            c.ground_z = c.ground_z.max(t.point.z);
        }
        if t.n.z >= WALKABLE {
            // no sliding on the slope
            j.pos.z += t.background / t.n.z;
            if j.vel.z < 0.0 {
                j.vel.z = 0.0;
            }
            continue;
        }
        j.pos = j.pos + t.n * t.background;
        let mut n = t.n;
        if n.z < -WALKABLE {
            // a ceiling
            if j.vel.z > 0.0 {
                j.vel.z = 0.0;
            }
            continue;
        }
        if j.on_ground {
            // a wall does not lift whoever walks
            let h = n.x.hypot(n.y);
            if h > 1e-4 {
                n = vec3(n.x / h, n.y / h, 0.0);
            }
        }
        let d = dot(j.vel, n);
        if d < 0.0 {
            j.vel = j.vel - n * d;
            c.wall = true;
        }
    }
    c
}

/// Descends until it touches, at most `dist`. Returns the height of the floor it found.
fn descend(j: &mut Player, dist: f32, radius: f32, stair: f32, world: &World) -> Option<f32> {
    let z0 = j.pos.z;
    let v = j.vel;
    let mut d = 0.0;
    while d < dist {
        let p = (dist - d).min(4.0);
        d += p;
        j.pos.z -= p;
        let c = detach(j, radius, stair, world);
        if c.ground {
            j.vel = v;
            return Some(c.ground_z);
        }
    }
    j.pos.z = z0;
    j.vel = v;
    None
}

fn move_horizontal(j: &mut Player, dt: f32, a: &MovementSettings, world: &World) {
    let before = *j;
    let (dx, dy) = (j.vel.x * dt, j.vel.y * dt);
    j.pos.x += dx;
    j.pos.y += dy;
    let c = detach(j, a.radius, a.stair, world);
    if c.ground {
        j.ground_z = j.ground_z.max(c.ground_z);
    }
    j.wall = if c.wall {
        vec3(j.vel.x - before.vel.x, j.vel.y - before.vel.y, 0.0)
    } else {
        Vec3::default()
    };
    if !c.wall || !before.on_ground {
        return;
    }
    let mut s = before;
    s.pos.z += a.stair; // tries to climb the step
    if !free(s.pos, a.radius, s.height, world) {
        return;
    }
    s.pos.x += dx;
    s.pos.y += dy;
    if !free(s.pos, a.radius, s.height, world) {
        detach(&mut s, a.radius, a.stair, world);
    }
    let Some(z) = descend(&mut s, a.stair + 1.0, a.radius, a.stair, world) else {
        return;
    };
    if z - before.ground_z > a.stair {
        return;
    }
    let dist = |q: &Player| (q.pos.x - before.pos.x).hypot(q.pos.y - before.pos.y);
    if dist(&s) > dist(j) + 0.01 {
        s.ground_z = z;
        s.vel.z = before.vel.z;
        s.wall = Vec3::default();
        *j = s;
    }
}

/// Capsule against capsule: characters do not go through each other. The one walking is the one displaced; standing on top is possible.
/// Returns true if supported.
fn against_bodies(
    j: &mut Player,
    a: &MovementSettings,
    world: &World,
    bodies: &[OtherBody],
) -> bool {
    let mut support = false;
    let joined = a.radius * 2.0;
    for o in bodies {
        if j.pos.z >= o.pos.z + o.height || o.pos.z >= j.pos.z + j.height {
            continue;
        }
        // height between the centers of the ends that touch
        let above = j.pos.z + joined - (o.pos.z + o.height);
        let below = o.pos.z + joined - (j.pos.z + j.height);
        let dz = if above > 0.0 {
            above
        } else if below > 0.0 {
            -below
        } else {
            0.0
        };
        let (mut dx, mut dy) = (j.pos.x - o.pos.x, j.pos.y - o.pos.y);
        let mut d = dx.hypot(dy);
        let nearby = (joined * joined - dz * dz).max(0.0).sqrt();
        if d >= nearby {
            continue;
        }
        if dz >= joined * WALKABLE {
            j.pos.z += (joined * joined - d * d).sqrt() - dz;
            if j.vel.z < 0.0 {
                j.vel.z = 0.0;
            }
            support = true;
            continue;
        }
        if d < 1e-3 {
            (dx, dy, d) = (1.0, 0.0, 1.0);
        }
        dx /= d;
        dy /= d;
        j.pos.x = o.pos.x + dx * nearby;
        j.pos.y = o.pos.y + dy * nearby;
        let v = j.vel.x * dx + j.vel.y * dy;
        if v < 0.0 {
            j.vel.x -= dx * v;
            j.vel.y -= dy * v;
        }
        detach(j, a.radius, a.stair, world); // pushed against a wall, the wall wins
    }
    support
}

/// Curve_RopeAscender_DesiredSpeed: how fast the body goes to the rope, by how far it is from it.
fn pull_to(away: f32) -> f32 {
    const FAR: f32 = 500.0;
    const MOST: f32 = 15000.0;
    const LEAVES: f32 = 7.628_391 * FAR;
    const ARRIVES: f32 = 34.645_374 * FAR;
    let t = (away / FAR).min(1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    (t3 - 2.0 * t2 + t) * LEAVES + (t3 - t2) * ARRIVES + (3.0 * t2 - 2.0 * t3) * MOST
}

/// AngleToPlaneVsSpeed of ForceModule_RopeAscender: full speed up to 60 degrees of the plane, a fifth of it at 90.
fn way_of(degrees: f32) -> f32 {
    let d = if degrees <= 90.0 {
        degrees
    } else {
        180.0 - degrees
    };
    let v = if d <= 60.0 {
        1.0
    } else {
        1.0 - 0.8 * (d - 60.0) / 30.0
    };
    clamp(if degrees <= 90.0 { v } else { -v }, -0.79, 0.79)
}

/// TagModifier: how much of the slowdown of the hits counts.
const TAG_ON_ROPE: f32 = 0.85;
/// UseDistance (UsableTunings, PC).
const ROPE_REACH: f32 = 220.0;

fn limited(v: Vec3, most: f32) -> Vec3 {
    let size = dot(v, v).sqrt();
    if size > most { v * (most / size) } else { v }
}

impl Player {
    fn middle(&self) -> Vec3 {
        self.pos + up(self.height * 0.5)
    }

    /// Can hold it from there.
    pub fn reaches(&self, r: &Rope) -> bool {
        const RADIUS: f32 = 42.0;
        self.rope.is_none()
            && self.t_off_rope > r.holds_after
            && r.zone.touches(self.pos, RADIUS, self.height)
            && r.nearest(self.middle()).away <= ROPE_REACH
    }

    pub fn hold_rope(&mut self, rope: usize) {
        self.rope = Some(rope);
        (self.t_rope, self.rope_speed) = (0.0, 0.0);
        (self.may_jump_off, self.on_ground) = (false, false);
    }

    /// With the use key.
    pub fn may_let_go(&self, world: &World) -> bool {
        let r = self.rope.and_then(|r| world.ropes.get(r));
        r.is_some_and(|r| !r.automatic && self.t_rope > r.leaves_after)
    }

    /// The fall counts from there.
    pub fn let_go(&mut self) {
        self.rope = None;
        (self.t_off_rope, self.rope_speed) = (0.0, 0.0);
        self.peak_feet = self.pos.z;
        self.apex = self.middle().z;
        self.output = self.apex;
    }
}

/// JumpOff: to where the keys say, or backwards, with half of a jump.
fn jump_off(j: &mut Player, c: &Command, a: &MovementSettings, top: f32, r: &Rope) {
    let (s, k) = (c.yaw.sin(), c.yaw.cos());
    let to = vec3(k * c.forward - s * c.side, s * c.forward + k * c.side, 0.0);
    let size = to.x.hypot(to.y);
    let to = if size > 1e-4 {
        to * (1.0 / size)
    } else {
        vec3(-k, -s, 0.0)
    };
    let walks = if c.walk { a.walk_factor } else { 1.0 };
    let mut to = to * (a.max_speed * a.weapon_factor * top * walks);
    to.z = 2.0 * a.jump_height / a.jump_time;
    j.vel = j.vel + limited(to - j.vel, r.sideways);
    j.let_go();
}

/// ForceModule_RopeAscender: no gravity nor friction, only a force to the speed wanted, along the rope and towards it. False: let go of it.
fn step_rope(
    j: &mut Player,
    c: &Command,
    a: &MovementSettings,
    world: &World,
    dt: f32,
    tagged: f32,
    r: &Rope,
) -> bool {
    j.t_rope += dt;
    if !r.automatic {
        if !c.jump && !c.jump_held {
            j.may_jump_off = true;
        } else if j.may_jump_off {
            jump_off(j, c, a, tagged, r);
            return false;
        }
    }
    let q = r.nearest(j.middle());
    let mut way = if r.automatic { 1.0 } else { 0.0 };
    let size = c.forward.hypot(c.side);
    if !r.automatic && size > 1e-4 {
        let (s, k, flat) = (c.yaw.sin(), c.yaw.cos(), c.pitch.cos());
        let look = vec3(k * flat, s * flat, c.pitch.sin());
        let right = vec3(-s, k, 0.0);
        let wish = look * (c.forward / size) + right * (c.side / size);
        let side = -dot(r.plane, wish);
        way = way_of(side.clamp(-1.0, 1.0).acos().to_degrees());
    }
    let most = if c.walk { r.walk } else { r.run };
    j.rope_speed = way * most * (1.0 - (1.0 - tagged) * TAG_ON_ROPE);
    let middle = j.middle();
    let mut wanted = q.ahead * j.rope_speed;
    if q.away > 1e-3 {
        wanted = wanted + (q.at - middle) * (pull_to(q.away) / q.away);
    }
    let force = (wanted - j.vel) * (1.0 / dt);
    let rises = r.up * dot(force, r.up);
    let strength = if dot(rises, j.vel) > 0.0 {
        r.acceleration
    } else {
        r.braking
    };
    j.vel = j.vel + (limited(rises, strength) + limited(force - rises, r.sideways)) * dt;
    if r.automatic {
        // our choice: in the game it goes through the walls made only for who is off it
        j.pos = j.pos + j.vel * dt;
    } else {
        move_horizontal(j, dt, a, world);
        j.pos.z += j.vel.z * dt;
        if detach(j, a.radius, 0.0, world).ground && j.vel.z < 0.0 {
            j.vel.z = 0.0;
        }
    }
    j.on_ground = false;
    j.peak_feet = j.pos.z;
    j.apex = j.middle().z;
    j.output = j.apex;
    j.t_landed = 9.0;
    // past the ends
    const ENDS_AFTER: f32 = 0.6; // of the force; the one of the rope is for the key
    let next = r.nearest(j.middle()).key + way * 0.001;
    if j.t_rope >= ENDS_AFTER && (next < 0.0 || next > r.last()) {
        j.let_go();
    }
    true
}

pub fn step_movement(
    j: &mut Player,
    c: &Command,
    a: &MovementSettings,
    world: &World,
    dt: f32,
    bodies: &[OtherBody],
) {
    // Crouching: the height changes gradually and only rises if there is room.
    let target = if c.crouch {
        a.crouched_height
    } else {
        a.height
    };
    let step = (a.height - a.crouched_height) / a.crouch_time.max(0.01) * dt;
    let before = j.height;
    let fresh = if before < target {
        target.min(before + step)
    } else {
        target.max(before - step)
    };
    let mut pe = j.pos;
    if !j.on_ground {
        pe.z += (before - fresh) * 0.5; // in the air the body shrinks around the middle: the feet go up
    }
    if fresh <= before || free(pe, a.radius, fresh, world) {
        j.height = fresh;
        j.pos = pe;
    } else if !j.on_ground && free(j.pos, a.radius, fresh, world) {
        j.height = fresh;
    }
    let t =
        ((j.height - a.crouched_height) / (a.height - a.crouched_height).max(1.0)).clamp(0.0, 1.0);
    j.eye = a.crouched_eye + (a.standing_eye - a.crouched_eye) * t;

    if let Some(r) = j.rope.and_then(|r| world.ropes.get(r)) {
        let mut held = 1.0f32;
        for t in Tag::ALL {
            held = held.min(tag_slowdown(t, j.t_tagged[t as usize] + dt));
        }
        if step_rope(j, c, a, world, dt, 1.0 + (held - 1.0) * a.slow_when_hit, r) {
            for x in &mut j.t_tagged {
                *x += dt;
            }
            (j.smooth, j.smooth_speed, j.climb) = (0.0, 0.0, 0.0);
            return;
        }
    }
    j.t_off_rope += dt;

    // Wanted direction; diagonal is not faster.
    let (s, k) = (c.yaw.sin(), c.yaw.cos());
    let (mut dx, mut dy) = (k * c.forward - s * c.side, s * c.forward + k * c.side);
    let size = dx.hypot(dy);
    if size > 1.0 {
        dx /= size;
        dy /= size;
    }

    // The forces of the abilities come before everything, as in the game (ApplyAccumulatedForces): friction and gravity already act on
    // the speed they gave.
    let was_walking = j.on_ground;
    let mut jumped = false;
    j.vel = j.vel + c.force * dt;
    if j.on_ground && j.vel.z > 0.0 && c.force.z > 0.0 {
        j.on_ground = false;
        jumped = true;
    }

    // Factors of each state, in the order of the game's tables: walking, running, in the air, crouched.
    struct State {
        vel: f32,
        accel: f32,
        friction: f32,
        min_friction: f32,
        braking: f32,
    }
    let e = if !j.on_ground {
        State {
            vel: a.air_factor,
            accel: 4.0,
            friction: 0.0,
            min_friction: 0.0,
            braking: 0.0,
        }
    } else if c.crouch {
        State {
            vel: a.crouch_factor,
            accel: 0.5,
            friction: 1.55,
            min_friction: 1.55,
            braking: 1.0,
        }
    } else if c.walk {
        State {
            vel: a.walk_factor,
            accel: 0.55,
            friction: 0.9,
            min_friction: 1.45,
            braking: 0.55,
        }
    } else {
        State {
            vel: 1.0,
            accel: 1.0,
            friction: 1.0,
            min_friction: 1.0,
            braking: 1.0,
        }
    };
    j.t_landed += dt;
    let mut tagged = 1.0f32;
    for t in Tag::ALL {
        j.t_tagged[t as usize] += dt;
        tagged = tagged.min(tag_slowdown(t, j.t_tagged[t as usize]));
    }
    let fell = 1.0 + (landing_slowdown(j.t_landed) - 1.0) * j.landing_force * a.slow_on_landing;
    let shot = 1.0 + (tagged - 1.0) * a.slow_when_hit;
    let max_v =
        a.max_speed * a.weapon_factor * c.top * e.vel * shot * if j.on_ground { fell } else { 1.0 };

    let v0 = j.horizontal_speed();
    // As the game's own code does it (ShooterCharacterMovement): friction and braking add up and take speed, whatever the requested
    // way, and then the acceleration comes in. The weight of the weapon scales everything but the proportional friction.
    let accel = a.acceleration * e.accel * a.weapon_factor;
    if j.on_ground {
        let mut loss =
            (v0 * a.friction * e.friction).max(a.min_friction * e.min_friction * a.weapon_factor);
        if size < 1e-4 {
            loss += a.braking * e.braking * a.weapon_factor;
        }
        let f = if v0 > 0.0 {
            (v0 - loss * dt).max(0.0) / v0
        } else {
            0.0
        };
        j.vel.x = j.vel.x * f + dx * accel * dt;
        j.vel.y = j.vel.y * f + dy * accel * dt;
    } else if size > 0.01 {
        let d = size.min(1.0);
        let (mut ux, mut uy) = (dx / d, dy / d);
        let along = if v0 > 1.0 {
            (j.vel.x * ux + j.vel.y * uy) / v0
        } else {
            1.0
        };
        let against = if along <= -0.866_025_4 {
            a.air_counter
        } else {
            1.0
        }; // cosine of 150 degrees
        // Forward and sideways keys together, between 45 and 90 degrees of the movement: only the sideways part counts. With one
        // key alone the request stays whole, which is what makes the air strafe.
        if v0 > a.air_limit
            && along > 0.0
            && along < std::f32::consts::FRAC_1_SQRT_2
            && c.forward.abs() > 0.15
            && c.side.abs() > 0.15
        {
            let (sx, sy) = (ux - j.vel.x / v0 * along, uy - j.vel.y / v0 * along);
            let size = sx.hypot(sy);
            ux = sx / size;
            uy = sy / size;
        }
        let joined = j.vel.x * ux + j.vel.y * uy;
        let gain = clamp(
            a.air_limit - joined,
            0.0,
            accel * d * a.air_control * against * dt,
        );
        j.vel.x += ux * gain;
        j.vel.y += uy * gain;
    }
    let v1 = j.horizontal_speed();
    let falloff = if shot < 1.0 || (j.on_ground && fell < 1.0) {
        10000.0
    } else {
        a.overspeed_decay
    };
    let ceiling = max_v.max(v0 - falloff * dt);
    if v1 > ceiling {
        j.vel.x *= ceiling / v1;
        j.vel.y *= ceiling / v1;
    }

    // Total jump height and time define gravity and impulse.
    let g = 8.0 * a.jump_height / (a.jump_time * a.jump_time) * c.gravity;
    let z_before = j.pos.z;
    j.peak_feet = if j.on_ground {
        j.pos.z
    } else {
        j.peak_feet.max(j.pos.z)
    };
    if j.on_ground {
        j.apex = j.pos.z + j.height * 0.5;
        j.output = j.apex;
    }
    if c.jump && j.on_ground {
        j.vel.z = 4.0 * a.jump_height / a.jump_time;
        j.on_ground = false;
        jumped = true;
        if j.height < a.height - 1.0 {
            j.vel.x *= a.crouched_jump;
            j.vel.y *= a.crouched_jump;
        }
    }

    move_horizontal(j, dt, a, world);
    let had_been = j.on_ground;
    j.pos.z += j.vel.z * dt - 0.5 * g * dt * dt;
    j.vel.z -= g * dt;
    let q = detach(j, a.radius, a.stair, world);
    if q.ground && j.vel.z <= 0.0 {
        j.on_ground = true;
        j.ground_z = q.ground_z;
        j.vel.z = 0.0;
    } else if had_been && j.vel.z <= 0.0 {
        // goes down slopes and steps without floating
        let found = descend(j, a.stair, a.radius, a.stair, world);
        j.on_ground = found.is_some();
        if let Some(z) = found {
            j.ground_z = z;
            j.vel.z = 0.0;
        }
    } else {
        j.on_ground = false;
    }
    if !bodies.is_empty() && against_bodies(j, a, world, bodies) {
        j.on_ground = true;
        j.ground_z = j.pos.z;
    }

    // Landing: the slowdown depends on how far it fell, compared with how far it had risen.
    let middle = j.pos.z + j.height * 0.5;
    if !j.on_ground {
        j.apex = j.apex.max(middle);
        if j.vel.z < 0.0 {
            j.t_landed = 9.0;
        }
    } else if !was_walking {
        let rises = j.apex - j.output;
        let decay = (j.apex - middle).max(0.0);
        if decay > 5.0 {
            j.t_landed = 0.0;
            j.landing_force = if rises > 0.0 {
                (decay / rises).min(1.0)
            } else {
                1.0
            } * (decay / 100.0).min(1.0);
        }
    }
    // Camera: the body climbs the step at once and takes the slope of the ground at once; the view gets there gradually, without a
    // jolt, and on an even slope it does not stay behind.
    const FOLLOWS: f32 = 28.0; // 1/s
    if was_walking && !jumped {
        let dz = j.pos.z - z_before;
        let mut climb = if j.on_ground { dz / dt } else { j.vel.z };
        // no slope one can walk on goes up or down this fast
        if j.on_ground && climb.abs() > STEEPEST * v0.max(j.horizontal_speed()) + 1.0 {
            climb = j.climb;
            j.smooth = clamp(j.smooth - (dz - climb * dt), -a.stair, a.stair);
        }
        j.smooth_speed -= climb - j.climb;
        j.climb = climb;
    }
    if !j.on_ground || !was_walking {
        j.climb = 0.0;
    }
    j.smooth += j.smooth_speed * dt;
    j.smooth_speed -= (FOLLOWS * j.smooth + 2.0 * j.smooth_speed) * FOLLOWS * dt;
}
