//! What the original checks about how the player moves (tests/movement_tests.cpp).
use valengine::math::{Box3, Vec3, vec3};
use valengine::physics::collision::{Blocks, World};
use valengine::player::movement::{
    Command, MovementSettings, OtherBody, Player, STEP, Tag, step_movement,
};

fn solid(a: [f32; 3], b: [f32; 3]) -> Box3 {
    Box3 {
        min: vec3(a[0], a[1], a[2]),
        max: vec3(b[0], b[1], b[2]),
    }
}

fn floor() -> Box3 {
    solid([-9000.0, -9000.0, -50.0], [9000.0, 9000.0, 0.0])
}

fn world(boxes: &[Box3]) -> World {
    let mut w = World::default();
    w.add_box(&floor(), Blocks::Everything, 0);
    for b in boxes {
        w.add_box(b, Blocks::Everything, 0);
    }
    w.prepare();
    w
}

struct Walk {
    a: MovementSettings,
    j: Player,
    bodies: Vec<OtherBody>,
}

impl Walk {
    fn on(w: &World) -> Self {
        let mut s = Self {
            a: MovementSettings::default(),
            j: Player::default(),
            bodies: vec![],
        };
        s.j.pos.z = 1.0;
        s.steps(64, &Command::default(), w);
        s
    }

    fn steps(&mut self, n: usize, c: &Command, w: &World) {
        for _ in 0..n {
            step_movement(&mut self.j, c, &self.a, w, STEP, &self.bodies);
        }
    }

    fn until(&mut self, c: &Command, w: &World, done: impl Fn(&Player) -> bool) -> f32 {
        let mut n = 0;
        while !done(&self.j) && n < 999 {
            self.steps(1, c, w);
            n += 1;
        }
        n as f32 * STEP
    }
}

fn within(what: &str, v: f32, lo: f32, hi: f32) {
    assert!(v >= lo && v <= hi, "{what}: {v}, expected {lo} to {hi}");
}

fn forward() -> Command {
    Command {
        forward: 1.0,
        ..Default::default()
    }
}

fn back() -> Command {
    Command {
        forward: -1.0,
        ..Default::default()
    }
}

#[test]
fn running_and_stopping() {
    let w = world(&[]);
    let rest = Command::default();
    let mut s = Walk::on(&w);
    assert!(s.j.on_ground);
    s.steps(256, &forward(), &w);
    within("speed with a rifle", s.j.horizontal_speed(), 539.0, 541.0);
    within(
        "stopping time",
        s.until(&rest, &w, |j| j.horizontal_speed() <= 0.0),
        0.147,
        0.150,
    );
    s.steps(
        256,
        &Command {
            side: 1.0,
            ..forward()
        },
        &w,
    );
    within("diagonal", s.j.horizontal_speed(), 539.0, 541.0);
    for (c, lo, hi) in [
        (
            Command {
                walk: true,
                ..forward()
            },
            323.0,
            325.0,
        ),
        (
            Command {
                crouch: true,
                ..forward()
            },
            188.0,
            190.0,
        ),
    ] {
        let mut s = Walk::on(&w);
        s.steps(256, &c, &w);
        within("slow speeds", s.j.horizontal_speed(), lo, hi);
    }
    let mut s = Walk::on(&w);
    s.steps(256, &forward(), &w);
    within(
        "counter-strafe",
        s.until(&back(), &w, |j| j.vel.x <= 0.0),
        0.132,
        0.134,
    );
}

#[test]
fn jumping_and_landing() {
    let w = world(&[]);
    let mut s = Walk::on(&w);
    let z0 = s.j.pos.z;
    let (mut top, mut n) = (0.0f32, 1);
    s.steps(
        1,
        &Command {
            jump: true,
            ..Default::default()
        },
        &w,
    );
    while !s.j.on_ground && n < 999 {
        top = top.max(s.j.pos.z - z0);
        s.steps(1, &Command::default(), &w);
        n += 1;
    }
    within("jump height", top, 114.0, 116.0);
    within("jump time", n as f32 * STEP, 0.665, 0.695);
    let mut s = Walk::on(&w);
    s.steps(256, &forward(), &w);
    s.steps(
        1,
        &Command {
            jump: true,
            ..forward()
        },
        &w,
    );
    let mut slowest = 9999.0f32;
    while !s.j.on_ground {
        s.steps(1, &forward(), &w);
        if !s.j.on_ground {
            slowest = slowest.min(s.j.horizontal_speed());
        }
    }
    within("running jump keeps the speed", slowest, 539.0, 541.0);
    let mut slowest = 9999.0f32;
    for _ in 0..40 {
        s.steps(1, &forward(), &w);
        slowest = slowest.min(s.j.horizontal_speed());
    }
    within("drops to half after the jump", slowest, 265.0, 275.0);
}

#[test]
fn strafing_in_the_air() {
    let w = world(&[]);
    for (turn, lo, hi) in [(0.0, 7.0, 9.0), (90.0, 62.0, 65.0)] {
        let mut s = Walk::on(&w);
        s.steps(256, &forward(), &w);
        s.steps(
            1,
            &Command {
                jump: true,
                ..forward()
            },
            &w,
        );
        let mut q = Command {
            side: 1.0,
            ..Default::default()
        };
        for _ in 0..80 {
            q.yaw += turn * 0.0174533 * STEP;
            s.steps(1, &q, &w);
        }
        within(
            "how far the movement turned",
            s.j.vel.y.atan2(s.j.vel.x).to_degrees(),
            lo,
            hi,
        );
    }
}

/// Where a jump ahead ends, for who crouches this many steps after it.
fn climbs(w: &World, when: i32) -> f32 {
    let mut s = Walk::on(w);
    s.steps(128, &forward(), w);
    for i in -40..160 {
        let c = Command {
            jump: i == 0,
            crouch: i >= when,
            ..forward()
        };
        s.steps(1, &c, w);
    }
    s.j.pos.z
}

/// Steps on something over the ground, while falling along a wall.
fn held_by(w: &World) -> i32 {
    let mut s = Walk::on(w);
    s.steps(128, &forward(), w);
    let mut held = 0;
    for i in 0..100 {
        let c = Command {
            jump: i == 0,
            ..forward()
        };
        s.steps(1, &c, w);
        held += i32::from(s.j.on_ground && s.j.pos.z > 5.0);
    }
    held
}

#[test]
fn jumps_reach_as_high_as_in_the_game() {
    // the box to the heaven of A, on Ascent: standing, or crouching a little before or after the jump
    let heaven = world(&[solid([150.0, -500.0, 0.0], [1200.0, 500.0, 132.5])]);
    for when in [-16, -8, 0, 8, 16, 24, 999] {
        within("heaven", climbs(&heaven, when), 131.5, 133.5);
    }
    let high = world(&[solid([150.0, -500.0, 0.0], [1200.0, 500.0, 170.0])]);
    for when in [-16, 0, 16, 999] {
        within("too high", climbs(&high, when), -1.0, 1.0);
    }
}

#[test]
fn nothing_on_a_wall_holds_a_fall() {
    let pieces = world(&[
        solid([150.0, -500.0, 0.0], [1200.0, 500.0, 100.0]),
        solid([150.0, -500.0, 100.0], [1200.0, 500.0, 400.0]),
    ]);
    assert_eq!(held_by(&pieces), 0, "where two pieces of a wall meet");
    let trim = world(&[
        solid([150.0, -500.0, 0.0], [1200.0, 500.0, 400.0]),
        solid([149.95, -500.0, 80.0], [1200.0, 500.0, 87.0]),
    ]);
    assert_eq!(held_by(&trim), 0, "a trim that barely comes out of it");
}

#[test]
fn steps_walls_and_boxes() {
    let stair = world(&[solid([200.0, -500.0, 0.0], [1200.0, 500.0, 40.0])]);
    let mut s = Walk::on(&stair);
    let (mut jolt, mut eye) = (0.0f32, s.j.pos.z + s.j.eye);
    for _ in 0..160 {
        s.steps(1, &forward(), &stair);
        let now = s.j.pos.z + s.j.eye + s.j.smooth;
        jolt = jolt.max((now - eye).abs());
        eye = now;
    }
    within("climbs a 40 step", s.j.pos.z, 39.9, 40.2);
    within(
        "step does not take speed",
        s.j.horizontal_speed(),
        539.0,
        541.0,
    );
    within("camera does not jump on the step", jolt, 0.0, 7.0);
    let wall = world(&[solid([200.0, -500.0, 0.0], [300.0, 500.0, 60.0])]);
    let mut s = Walk::on(&wall);
    s.steps(160, &forward(), &wall);
    within("60 wall blocks", s.j.pos.x, 157.0, 158.1);
    within(
        "ray hits the wall",
        wall.raycast(vec3(0.0, 0.0, 30.0), vec3(1000.0, 0.0, 30.0), false)
            .t
            * 1000.0,
        199.9,
        200.1,
    );
    let tall = world(&[solid([150.0, -500.0, 0.0], [1200.0, 500.0, 130.0])]);
    for when in [1, 999] {
        within("a jump climbs a 130 box", climbs(&tall, when), 129.0, 131.0);
    }
    let ceiling = world(&[solid([-500.0, -500.0, 160.0], [500.0, 500.0, 300.0])]);
    let open = world(&[]);
    let mut s = Walk::on(&open);
    s.steps(
        64,
        &Command {
            crouch: true,
            ..Default::default()
        },
        &open,
    );
    within("crouched eye", s.j.eye, 134.9, 135.1);
    s.steps(64, &Command::default(), &ceiling);
    within(
        "does not stand up into the ceiling",
        s.j.height,
        155.0,
        160.0,
    );
}

#[test]
fn ramps_hold_whoever_stands() {
    let mut ramp = World::default();
    ramp.add_box(&floor(), Blocks::Everything, 0);
    let v = |x: f32, y: f32, z: f32| -> Vec3 { vec3(x, y, z) };
    let mut add = |a, b, c| ramp.add_triangle(a, b, c, Blocks::Everything, 0, -1);
    add(
        v(200.0, -500.0, 0.0),
        v(1200.0, -500.0, 500.0),
        v(1200.0, 500.0, 500.0),
    );
    add(
        v(200.0, -500.0, 0.0),
        v(1200.0, 500.0, 500.0),
        v(200.0, 500.0, 0.0),
    );
    ramp.prepare();
    let mut s = Walk::on(&ramp);
    s.steps(200, &forward(), &ramp);
    within("climbs the ramp", s.j.pos.z, 200.0, 400.0);
    s.steps(24, &Command::default(), &ramp);
    let x = s.j.pos.x;
    s.steps(128, &Command::default(), &ramp);
    within("does not slide", (s.j.pos.x - x).abs(), 0.0, 0.5);
    for _ in 0..100 {
        s.steps(1, &back(), &ramp);
        assert!(s.j.on_ground, "goes down the ramp without floating");
    }
}

#[test]
fn others_are_in_the_way() {
    let w = world(&[]);
    let mut s = Walk::on(&w);
    s.bodies.push(OtherBody {
        pos: vec3(300.0, 0.0, 0.0),
        height: 196.0,
    });
    s.steps(256, &forward(), &w);
    within(
        "whoever is in front holds the player",
        s.j.pos.x,
        214.0,
        217.0,
    );
    s.j = Player {
        pos: vec3(310.0, 0.0, 260.0),
        ..Default::default()
    };
    s.steps(200, &Command::default(), &w);
    within("standing on them", s.j.pos.z, 194.0, 197.0);
    assert!(s.j.on_ground);
}

#[test]
fn hits_slow_down() {
    let w = world(&[]);
    for (tags, lo, hi) in [
        (&[Tag::Bullet][..], 148.0, 175.0),
        (&[Tag::FarPellet, Tag::ThroughWall][..], 375.0, 400.0),
    ] {
        let mut s = Walk::on(&w);
        s.steps(256, &forward(), &w);
        tags.iter().for_each(|&t| s.j.tag(t));
        let mut slowest = 9999.0f32;
        for _ in 0..16 {
            s.steps(1, &forward(), &w);
            slowest = slowest.min(s.j.horizontal_speed());
        }
        within("slow when hit", slowest, lo, hi);
        s.steps(128, &forward(), &w);
        within("recovers", s.j.horizontal_speed(), 539.0, 541.0);
    }
}

#[test]
fn invisible_walls_stop_people_only() {
    let mut w = World::default();
    w.add_box(&floor(), Blocks::Everything, 0);
    let c = [
        vec3(200.0, -500.0, 0.0),
        vec3(200.0, 500.0, 0.0),
        vec3(200.0, 500.0, 900.0),
        vec3(200.0, -500.0, 900.0),
    ];
    w.add_triangle(c[0], c[1], c[2], Blocks::Player, 0, -1);
    w.add_triangle(c[0], c[2], c[3], Blocks::Player, 0, -1);
    w.prepare();
    let mut s = Walk::on(&w);
    s.steps(160, &forward(), &w);
    within("holds the player", s.j.pos.x, 157.0, 158.1);
    assert!(
        !w.raycast(vec3(0.0, 0.0, 60.0), vec3(1000.0, 0.0, 60.0), false)
            .found
    );
}
