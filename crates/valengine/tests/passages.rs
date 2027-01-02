//! Ropes, portals and doors, in an empty hall.
use std::sync::Arc;
use valengine::maps::file::{Part, Portal};
use valengine::maps::parts::{Body, MapParts};
use valengine::maps::portals::Portals;
use valengine::math::{Box3, Vec3, length, up, vec3};
use valengine::physics::collision::{Blocks, FallZone, World};
use valengine::physics::rope::{Rope, TurnedZone};
use valengine::player::movement::{Command, MovementSettings, Player, STEP, Tag, step_movement};

fn floor() -> World {
    let mut w = World::default();
    let b = Box3 {
        min: vec3(-3000.0, -3000.0, -100.0),
        max: vec3(3000.0, 3000.0, 0.0),
    };
    w.add_box(&b, Blocks::Everything, 1);
    w.prepare();
    w
}

/// Centered there, this far to every side.
fn zone(at: Vec3, half: Vec3) -> TurnedZone {
    let (x, y, z) = (1.0 / half.x, 1.0 / half.y, 1.0 / half.z);
    TurnedZone {
        axis: [vec3(x, 0.0, 0.0), vec3(0.0, y, 0.0), vec3(0.0, 0.0, z)],
        offset: vec3(-at.x * x, -at.y * y, -at.z * z),
    }
}

/// The rope of the middle of Abyss: it starts on top, curves in over the floor above, and the way down goes past its end.
fn rope() -> Rope {
    let n = Rope::STEPS as usize;
    let point = |i: usize| {
        let t = i as f32 / Rope::STEPS;
        if t < 1.0 {
            vec3(-77.0 * (1.0 - t), 0.0, 720.0 - 150.0 * t)
        } else {
            up(570.0 - 460.0 * (t - 1.0))
        }
    };
    Rope {
        points: (0..=2 * n).map(point).collect(),
        up: up(1.0),
        plane: vec3(-0.5, 0.0, 0.866_025_4),
        run: 675.0,
        walk: 345.0,
        acceleration: 3500.0,
        braking: 3500.0,
        sideways: 10000.0,
        holds_after: 0.6,
        leaves_after: 0.6,
        zone: zone(up(500.0), vec3(128.0, 128.0, 500.0)),
        ..Default::default()
    }
}

fn within(what: &str, v: f32, lo: f32, hi: f32) {
    assert!(v >= lo && v <= hi, "{what}: {v}, expected {lo} to {hi}");
}

#[test]
fn ropes_are_climbed_and_left() {
    let mut w = World::default();
    for (min, max) in [
        (vec3(-9000.0, -9000.0, -50.0), vec3(9000.0, 9000.0, 0.0)),
        (vec3(-900.0, -500.0, 0.0), vec3(-60.0, 500.0, 600.0)),
    ] {
        w.add_box(&Box3 { min, max }, Blocks::Everything, 0);
    }
    w.prepare();
    w.ropes = Arc::new(vec![rope()]);
    let a = MovementSettings::default();
    let rest = Command::default();
    let steps = |j: &mut Player, c: &Command, n: usize| {
        for _ in 0..n {
            step_movement(j, c, &a, &w, STEP, &[]);
        }
    };
    let leaves = |j: &mut Player, c: &Command| {
        for _ in 0..128 * 3 {
            if j.rope.is_none() {
                return;
            }
            step_movement(j, c, &a, &w, STEP, &[]);
        }
        panic!("still on the rope at {:?}", j.pos);
    };
    let mut j = Player {
        pos: vec3(100.0, 0.0, 1.0),
        ..Default::default()
    };
    steps(&mut j, &rest, 64);
    assert!(j.reaches(&w.ropes[0]));
    let mut far = j;
    far.pos.x = 400.0;
    assert!(!far.reaches(&w.ropes[0]));
    let climb = Command {
        forward: 1.0,
        yaw: std::f32::consts::PI,
        pitch: 1.2,
        ..Default::default()
    };
    j.hold_rope(0);
    steps(&mut j, &rest, 64);
    within("without keys it stays", j.vel.z.abs(), 0.0, 1.0);
    within("and comes to the rope", j.pos.x.hypot(j.pos.y), 0.0, 3.0);
    steps(&mut j, &climb, 40);
    within("goes up at 0.79 of the speed", j.vel.z, 530.0, 536.0);
    // W and S go by where one looks: level to the platform W is up, with the back to it W is down, and S is always the other way
    for (yaw, forward, rises) in [
        (std::f32::consts::PI, 1.0, 1.0),
        (std::f32::consts::PI, -1.0, -1.0),
        (0.0, 1.0, -1.0),
        (0.0, -1.0, 1.0),
    ] {
        let (mut q, c) = (
            j,
            Command {
                yaw,
                forward,
                ..Default::default()
            },
        );
        steps(&mut q, &c, 48);
        assert!(q.rope.is_some());
        within("by where one looks", q.vel.z * rises, 100.0, 536.0);
    }
    let mut hit = j;
    hit.tag(Tag::Bullet);
    steps(&mut hit, &climb, 1);
    within("a hit slows it", hit.rope_speed / j.rope_speed, 0.2, 0.9);
    let mut jumps = j;
    let jump = Command {
        forward: 0.0,
        jump: true,
        jump_held: true,
        ..climb
    };
    steps(&mut jumps, &jump, 1);
    assert!(jumps.rope.is_none() && !jumps.reaches(&w.ropes[0]));
    let half = 2.0 * a.jump_height / a.jump_time;
    within("with half of a jump", jumps.vel.z, half - 20.0, half);
    within("backwards", jumps.vel.x, 530.0, 541.0);
    let mut down = j;
    leaves(&mut j, &climb);
    steps(&mut j, &rest, 128);
    within("stands on the floor above", j.pos.z, 595.0, 601.0);
    let descend = Command {
        pitch: -1.2,
        ..climb
    };
    leaves(&mut down, &descend);
    steps(&mut down, &rest, 128);
    assert!(down.on_ground);
}

#[test]
fn some_ropes_go_by_themselves() {
    let mut w = floor();
    let point = |i: usize| vec3(50.0 * i as f32, 0.0, 300.0);
    w.ropes = Arc::new(vec![Rope {
        points: (0..=Rope::STEPS as usize).map(point).collect(),
        plane: up(1.0),
        run: 1800.0,
        automatic: true,
        ..rope()
    }]);
    let a = MovementSettings::default();
    let mut j = Player {
        pos: up(202.0),
        ..Default::default()
    };
    j.hold_rope(0);
    for _ in 0..64 {
        step_movement(&mut j, &Command::default(), &a, &w, STEP, &[]);
    }
    within("goes alone", j.vel.x, 1790.0, 1801.0);
    assert!(!j.may_let_go(&w));
    for _ in 0..128 {
        step_movement(&mut j, &Command::default(), &a, &w, STEP, &[]);
    }
    assert!(j.rope.is_none());
}

#[test]
fn a_portal_waits_takes_and_rests() {
    let p = Portal {
        zone: zone(up(100.0), vec3(50.0, 50.0, 100.0)),
        from: up(100.0),
        to: vec3(1000.0, 0.0, 100.0),
        from_yaw: 0.0,
        to_yaw: std::f32::consts::FRAC_PI_2,
        delay: 0.1,
        rests: 1.0,
        nearer: 1.0,
        enter_at: Vec3::default(),
        arrive_at: Vec3::default(),
        enters: String::new(),
        arrives: String::new(),
        leaves: String::new(),
        throws_out: String::new(),
        lights: Vec::new(),
    };
    // who is ahead of its middle comes out behind the other, turned with it
    assert!(length(p.turned(vec3(1.0, 0.0, 0.0)) - vec3(0.0, 1.0, 0.0)) < 1e-5);
    let out = p.lands(&floor(), vec3(30.0, 0.0, 0.0), 42.0, 200.0);
    assert!(length(out - vec3(1000.0, -30.0, 0.0)) < 0.5, "{out:?}");
    let mut all = Portals::new(Arc::new(vec![p]));
    assert_eq!(all.step(0.05, Vec3::default(), 42.0, 200.0), None);
    assert!(all.holds());
    assert_eq!(all.step(0.05, Vec3::default(), 42.0, 200.0), None);
    assert_eq!(all.step(0.06, Vec3::default(), 42.0, 200.0), Some(0));
    assert_eq!(all.step(0.05, Vec3::default(), 42.0, 200.0), None);
    assert!(!all.holds());
    assert_eq!(all.takes(7, up(100.0)), Some(0));
    assert_eq!(all.takes(7, up(100.0)), None);
}

#[test]
fn a_door_that_falls_crushes() {
    let slab = Box3 {
        min: vec3(-100.0, -10.0, 0.0),
        max: vec3(100.0, 10.0, 300.0),
    };
    let mut w = World::default();
    let n = vec3(200.0, 20.0, 0.0);
    let low = slab.min;
    let high = low + up(300.0);
    for z in [low, high] {
        let far = vec3(z.x + n.x, z.y, z.z);
        let wide = vec3(z.x, z.y + n.y, z.z);
        w.add_triangle(z, far, wide, Blocks::Everything, 1, 0);
        w.add_triangle(far, wide, z + n, Blocks::Everything, 1, 0);
    }
    w.prepare();
    let part = Part {
        opens: up(300.0),
        open_time: 1.0,
        close_time: 1.0,
        crushes: true,
        bounds: slab,
        ..Default::default()
    };
    let mut parts = MapParts::new(Arc::new(vec![part]), &mut w);
    // a round begins with them open
    assert!((parts.moved(0).z - 300.0).abs() < 1.0);
    parts.use_switch(0);
    let under = Body {
        feet: Vec3::default(),
        radius: 42.0,
        height: 200.0,
        falls: false,
    };
    let away = Body {
        feet: vec3(900.0, 0.0, 0.0),
        ..under
    };
    let mut crushed = Vec::new();
    for _ in 0..200 {
        parts.step(&mut w, STEP, away, &[away, under]);
        crushed.extend(parts.take_crushed());
    }
    assert!(crushed.contains(&1) && !crushed.contains(&0), "{crushed:?}");
    assert!(parts.moved(0).z.abs() < 1.0);
}

#[test]
fn a_fall_zone_is_touched_from_its_side_too() {
    let z = FallZone::of(&Box3 {
        min: vec3(0.0, 0.0, -500.0),
        max: vec3(100.0, 100.0, -300.0),
    });
    assert!(z.touches(vec3(50.0, 50.0, -400.0), 200.0));
    assert!(z.touches(vec3(50.0, 50.0, -600.0), 200.0));
    assert!(!z.touches(vec3(50.0, 50.0, -200.0), 200.0));
    assert!(!z.touches(vec3(150.0, 50.0, -400.0), 200.0));
}
