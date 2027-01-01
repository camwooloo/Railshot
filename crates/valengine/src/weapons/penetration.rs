//! Bullets through walls: what each material takes from the bullet, by its thickness, and the damage left after it. The numbers of
//! the surfaces, of the weapons and the damage curve are read from the game (Impacts.fx).
use crate::math::{Vec3, dot};
use crate::physics::collision::{Stretch, World};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WallRules {
    /// By surface: how much of the energy each unit of thickness spends.
    pub resists: Vec<f32>,
    /// Energy spent, 0 to 100 -> part of the damage left.
    pub left: Vec<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BulletForce {
    /// How much farther than a common bullet it goes in the same material.
    pub range: f32,
    /// Multiplies the damage left, which never passes the full one.
    pub strength: f32,
}

impl Default for BulletForce {
    fn default() -> Self {
        Self {
            range: 1.0,
            strength: 1.0,
        }
    }
}

/// The first wall, any other after it, and the way out of any.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TouchKind {
    #[default]
    First,
    FirstStops,
    Next,
    NextStops,
    Exit,
}

/// One face that a bullet crossed, or where it stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub kind: TouchKind,
    pub dist: f32,
    /// Against the bullet, or along it on an exit.
    pub n: Vec3,
    pub surface: i32,
    /// See `RayHit`.
    pub part: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BulletPath {
    pub touches: Vec<Touch>,
    /// Where it stops, or the whole range.
    pub until: f32,
    /// From this distance on, the part of the damage left.
    pub after: Vec<(f32, f32)>,
}

impl BulletPath {
    pub fn left(&self, dist: f32) -> f32 {
        self.after
            .iter()
            .fold(1.0, |k, &(from, part)| if dist >= from { part } else { k })
    }
}

/// Of every bullet: the curve of the game ends there.
const ENERGY: f32 = 100.0;
/// Solids closer than this are one wall.
const TOGETHER: f32 = 1.0;
// A sheet has no thickness in the model. The original's choice: over a solid it is just its covering; alone, glass, leaves and the like
// let the bullet through, and any other is the face of something thick.
const COVERS: f32 = 5.0;
const THIN: f32 = 0.25;
const FLOOR: f32 = 0.7;

fn left_after(rules: &WallRules, spent: f32) -> f32 {
    let c = &rules.left;
    if spent <= c[0].0 {
        return c[0].1;
    }
    for w in c.windows(2) {
        if spent < w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * (spent - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    c[c.len() - 1].1
}

fn cross_all(
    world: &World,
    from: Vec3,
    dir: Vec3,
    range: f32,
    rules: &WallRules,
    force: BulletForce,
) -> BulletPath {
    let mut r = BulletPath {
        until: range,
        ..Default::default()
    };
    let solids = world.through(from, from + dir * range);
    let resists = |s: &Stretch| {
        rules
            .resists
            .get(s.surface as usize)
            .copied()
            .unwrap_or(1.0)
    };
    let endless = |i: usize| {
        let s = &solids[i];
        if !s.sheet || resists(s) <= 0.0 {
            return false;
        }
        if solids[..i]
            .iter()
            .any(|k| !k.sheet && (k.exit - s.enter) * range > -COVERS)
        {
            return false;
        }
        if solids[i + 1..]
            .iter()
            .take_while(|k| (k.enter - s.enter) * range < COVERS)
            .any(|k| !k.sheet)
        {
            return false;
        }
        resists(s) > THIN || s.n_in.z.abs() > FLOOR
    };
    let mut spent = 0.0f32;
    let mut i = 0;
    while i < solids.len() {
        let face = &solids[i];
        let is_first = r.touches.is_empty();
        let enter = face.enter * range;
        // the wall: every solid that touches the previous one
        let mut out = face.exit * range;
        let mut last = face;
        let mut end = i + 1;
        while end < solids.len() && solids[end].enter * range <= out + TOGETHER {
            if solids[end].exit * range >= out {
                out = solids[end].exit * range;
                last = &solids[end];
            }
            end += 1;
        }
        let wall = &solids[i..end];
        // inside it, where two solids share the place the hardest one counts
        let mut cuts: Vec<f32> = wall
            .iter()
            .flat_map(|s| [s.enter * range, s.exit * range])
            .collect();
        cuts.sort_by(f32::total_cmp);
        let mut stops = (i..end).any(endless);
        for w in cuts.windows(2) {
            if stops {
                break;
            }
            let (a, b) = (w[0], w[1]);
            let middle = (a + b) / 2.0;
            let hard = wall
                .iter()
                .filter(|s| s.enter * range <= middle && s.exit * range >= middle)
                .fold(0.0f32, |hard, s| hard.max(resists(s)));
            spent += (b - a) * hard / force.range.max(0.01);
            stops = spent >= ENERGY;
        }
        let kind = match (is_first, stops) {
            (true, true) => TouchKind::FirstStops,
            (true, false) => TouchKind::First,
            (false, true) => TouchKind::NextStops,
            (false, false) => TouchKind::Next,
        };
        // a sheet seen from behind also shows the mark on the side of the bullet
        let n = if dot(face.n_in, dir) > 0.0 {
            face.n_in * -1.0
        } else {
            face.n_in
        };
        r.touches.push(Touch {
            kind,
            dist: enter,
            n,
            surface: face.surface,
            part: face.part,
        });
        if stops {
            r.until = enter;
            return r;
        }
        if out - enter > TOGETHER {
            r.touches.push(Touch {
                kind: TouchKind::Exit,
                dist: out,
                n: last.n_out,
                surface: last.surface,
                part: last.part,
            });
        }
        r.after.push((
            enter,
            (left_after(rules, spent) * force.strength).clamp(0.0, 1.0),
        ));
        i = end;
    }
    r
}

/// Without rules, or in a wall of an unknown surface, the first wall stops the bullet.
pub fn cross_walls(
    world: &World,
    from: Vec3,
    dir: Vec3,
    range: f32,
    rules: &WallRules,
    force: BulletForce,
) -> BulletPath {
    let first = world.raycast(from, from + dir * range, false);
    if !first.found {
        return BulletPath {
            until: range,
            ..Default::default()
        };
    }
    let at = first.t * range;
    if rules.left.is_empty() || rules.resists.is_empty() {
        let touch = Touch {
            kind: TouchKind::FirstStops,
            dist: at,
            n: first.n,
            surface: first.surface,
            part: first.part,
        };
        return BulletPath {
            touches: vec![touch],
            until: at,
            after: Vec::new(),
        };
    }
    // Almost every bullet stops in the first wall, and to know it a short look is enough: nothing that spends energy is so thick.
    const THICKEST: f32 = 1000.0;
    if at + THICKEST < range {
        let r = cross_all(world, from, dir, at + THICKEST, rules, force);
        if r.touches
            .first()
            .is_some_and(|t| t.kind == TouchKind::FirstStops)
        {
            return r;
        }
    }
    cross_all(world, from, dir, range, rules, force)
}
