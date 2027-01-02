//! What a match for two sides needs of a map: where each side starts, the goals, and the places around them to hold. The map may say where
//! its goals are; on any other one they are looked for.
use crate::deathmatch::{Stand, starts};
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Of each side.
pub const TEAM: usize = 5;
pub const EYES: f32 = 165.0;
/// cm: whoever is this close to a goal is at it.
pub const AROUND: f32 = 1700.0;

/// Somewhere to wait for the others, and where they come from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Post {
    pub feet: Vec3,
    /// To where the attackers come from, and to where the defenders do.
    pub yaws: [f32; 2],
}

/// Where the charge has to go.
#[derive(Clone, Debug, Default)]
pub struct Goal {
    pub name: String,
    pub low: Vec3,
    pub high: Vec3,
    pub middle: Vec3,
    /// Where a bot plants.
    pub spots: Vec<Vec3>,
    pub posts: Vec<Post>,
    /// On the way of the attackers, before the defenders see them: the straight one, and another that takes longer.
    pub gathers: [Vec3; 2],
}

impl Goal {
    /// `feet`: of whoever wants to plant.
    pub fn holds(&self, feet: Vec3) -> bool {
        const FLOOR: f32 = 130.0;
        let (a, b) = (self.low, self.high);
        (a.x..=b.x).contains(&feet.x)
            && (a.y..=b.y).contains(&feet.y)
            && (a.z - FLOOR..=b.z + FLOOR).contains(&feet.z)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Field {
    /// Of the attackers and of the defenders.
    pub starts: [Vec<Stand>; 2],
    pub goals: Vec<Goal>,
}

/// What a file beside the map says: lines such as "attack 120 -300 0 1.57", "defend 120 900 0 -1.57" and "goal A 0 0 0 800 600 50".
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub attack: Option<Stand>,
    pub defend: Option<Stand>,
    /// Name, and two corners.
    pub goals: Vec<(String, Vec3, Vec3)>,
}

impl Said {
    pub fn read(text: &str) -> Self {
        let mut said = Self::default();
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let what = words.next().unwrap_or_default();
            let name = if what == "goal" { words.next() } else { None };
            let n: Vec<f32> = words.map_while(|w| w.parse().ok()).collect();
            if n.iter().any(|v: &f32| !v.is_finite()) {
                continue;
            }
            match (what, name, n.as_slice()) {
                ("goal", Some(name), &[a, b, c, d, e, f]) => {
                    let (p, q) = (vec3(a, b, c), vec3(d, e, f));
                    let low = vec3(p.x.min(q.x), p.y.min(q.y), p.z.min(q.z));
                    let high = vec3(p.x.max(q.x), p.y.max(q.y), p.z.max(q.z));
                    said.goals.push((name.into(), low, high));
                }
                ("attack" | "defend", _, &[x, y, z, yaw]) => {
                    let s = Some(Stand {
                        feet: vec3(x, y, z),
                        yaw,
                    });
                    if what == "attack" {
                        said.attack = s;
                    } else {
                        said.defend = s;
                    }
                }
                _ => {}
            }
        }
        said
    }
}

/// cm from there to each point of the map, walking.
fn walked(ways: &Ways, from: i32) -> Vec<f32> {
    let mut far = vec![f32::MAX; ways.len()];
    let mut open = BinaryHeap::new();
    if let Ok(k) = usize::try_from(from) {
        far[k] = 0.0;
        open.push(Reverse((0u32, from)));
    }
    while let Some(Reverse((d, i))) = open.pop() {
        if d as f32 > far[i as usize] + 1.0 {
            continue;
        }
        for &k in ways.around(i) {
            let to = far[i as usize] + length(ways.at(k) - ways.at(i));
            if to < far[k as usize] - 1.0 {
                far[k as usize] = to;
                open.push(Reverse((to as u32, k)));
            }
        }
    }
    far
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.y - from.y).atan2(to.x - from.x)
}

/// Every so many cm of a way, from its beginning.
fn paced(path: &[Vec3], each: f32) -> Vec<Vec3> {
    let mut all = Vec::new();
    for p in path.windows(2) {
        let n = (length(p[1] - p[0]) / each).ceil().max(1.0) as usize;
        all.extend((0..n).map(|k| p[0] + (p[1] - p[0]) * (k as f32 / n as f32)));
    }
    all.extend(path.last());
    all
}

/// Where somebody who comes along that way is seen first.
fn watches(world: &World, feet: Vec3, way: &[Vec3], else_to: Vec3) -> f32 {
    const CLOSE: f32 = 450.0;
    const FAR: f32 = 4500.0;
    let eyes = feet + up(EYES);
    let seen = way.iter().find(|p| {
        let away = flat(**p, feet);
        (CLOSE..FAR).contains(&away) && world.sees(eyes, **p + up(EYES * 0.85))
    });
    yaw_to(feet, *seen.unwrap_or(&else_to))
}

/// Places close together where a side stands at the start, its own first.
fn stands(ways: &Ways, all: &[i32], at: Stand) -> Vec<Stand> {
    const APART: f32 = 125.0;
    let mut near: Vec<Vec3> = all.iter().map(|&i| ways.at(i)).collect();
    near.retain(|p| flat(*p, at.feet) < 900.0 && (p.z - at.feet.z).abs() < 150.0);
    near.sort_by(|a, b| flat(*a, at.feet).total_cmp(&flat(*b, at.feet)));
    let mut picked: Vec<Vec3> = Vec::new();
    for p in near {
        if picked.len() < TEAM && picked.iter().all(|q| flat(*q, p) > APART) {
            picked.push(p);
        }
    }
    if picked.is_empty() {
        picked.push(at.feet);
    }
    // whoever plays gets the first one, with nobody in the way
    let yaw = at.yaw;
    let before = |p: &Vec3| (p.x - at.feet.x) * yaw.cos() + (p.y - at.feet.y) * yaw.sin();
    picked.sort_by(|a, b| before(b).total_cmp(&before(a)));
    picked.iter().map(|&feet| Stand { feet, yaw }).collect()
}

/// Two goals for a map that names none: open places nearer to the defenders, apart from each other.
fn look_for_goals(
    places: &[Vec3],
    attack: &dyn Fn(Vec3) -> f32,
    defend: &dyn Fn(Vec3) -> f32,
) -> Vec<(String, Vec3, Vec3)> {
    const WIDE: f32 = 420.0;
    let whole = places.iter().map(|p| attack(*p)).filter(|d| *d < 1e9);
    let whole = whole.fold(1.0f32, f32::max);
    // the defenders are there a few seconds earlier
    let worth = |p: Vec3| {
        let (a, d) = (attack(p), defend(p));
        if a > 1e9 || d > 1e9 {
            return -9.0;
        }
        let lead = (a - d) / whole;
        -(lead - 0.3).abs() - if d < 0.12 * whole { 1.0 } else { 0.0 }
    };
    let mut first = places.to_vec();
    first.sort_by(|a, b| worth(*b).total_cmp(&worth(*a)));
    let Some(&a) = first.first() else {
        return Vec::new();
    };
    let apart = |p: Vec3| (flat(p, a) / whole).min(0.5);
    let b = (first.iter().copied())
        .max_by(|p, q| (worth(*p) + 1.5 * apart(*p)).total_cmp(&(worth(*q) + 1.5 * apart(*q))));
    let half = vec3(WIDE, WIDE, 0.0);
    let mut goals = vec![("A".to_string(), a - half, a + half)];
    if let Some(b) = b.filter(|b| flat(*b, a) > 1200.0) {
        goals.push(("B".to_string(), b - half, b + half));
    }
    goals
}

impl Field {
    /// `home`: where one starts in the map. `None`: there is no room for two sides.
    pub fn find(world: &World, ways: &Ways, said: &Said, home: Stand) -> Option<Self> {
        const LEAST: f32 = 1500.0;
        let attack = said.attack.unwrap_or(home);
        let begin = ways.nearest(attack.feet);
        let all = ways.around_from(begin);
        if all.len() < 60 {
            return None;
        }
        let from_attack = walked(ways, begin);
        let of =
            |far: &[f32], p: Vec3| usize::try_from(ways.nearest(p)).map_or(f32::MAX, |k| far[k]);
        // places to hide at, all over the map
        let places: Vec<Vec3> = starts::find(world, ways, attack.feet)
            .iter()
            .map(|s| s.feet)
            .collect();
        let defend = said.defend.unwrap_or_else(|| {
            let far = |p: &Vec3| {
                Some(of(&from_attack, *p))
                    .filter(|d| *d < 1e9)
                    .unwrap_or(0.0)
            };
            let best = places
                .iter()
                .copied()
                .max_by(|a, b| far(a).total_cmp(&far(b)));
            let feet = best.unwrap_or(home.feet);
            Stand {
                feet,
                yaw: yaw_to(feet, attack.feet),
            }
        });
        let from_defend = walked(ways, ways.nearest(defend.feet));
        if !(LEAST..1e9).contains(&of(&from_attack, defend.feet)) {
            return None;
        }
        let mut said_goals = said.goals.clone();
        if said_goals.is_empty() {
            said_goals =
                look_for_goals(&places, &|p| of(&from_attack, p), &|p| of(&from_defend, p));
        }
        let goals: Vec<Goal> = said_goals
            .into_iter()
            .filter_map(|(name, low, high)| {
                let mut g = Goal {
                    name,
                    low,
                    high,
                    ..Default::default()
                };
                let inside: Vec<Vec3> = all
                    .iter()
                    .map(|&i| ways.at(i))
                    .filter(|p| g.holds(*p))
                    .collect();
                let center = (low + high) * 0.5;
                g.middle = inside
                    .iter()
                    .copied()
                    .min_by(|a, b| flat(*a, center).total_cmp(&flat(*b, center)))?;
                g.spots = spots(world, &inside);
                let (a, d) = (of(&from_attack, g.middle), of(&from_defend, g.middle));
                if a > 1e9 || d > 1e9 {
                    return None;
                }
                let way = |from: Vec3, to: Vec3| ways.walk(world, from, to, 60_000.0);
                let straight = paced(&way(attack.feet, g.middle), 150.0);
                // through somewhere else, but not much longer
                let other = places
                    .iter()
                    .filter(|p| {
                        let (first, rest) = (of(&from_attack, **p), flat(**p, g.middle));
                        first < 1e9 && first + rest < 1.45 * a && rest > 1300.0 && rest < 4000.0
                    })
                    .max_by(|p, q| {
                        let off =
                            |p: &Vec3| straight.iter().map(|s| flat(*s, *p)).fold(1e9, f32::min);
                        off(p).total_cmp(&off(q))
                    });
                let around = other.map(|p| paced(&way(*p, g.middle), 150.0));
                let back = paced(&way(defend.feet, g.middle), 150.0);
                let early = |way: &[Vec3]| {
                    // the last place from where the goal is still around a corner
                    let hidden = way.iter().rev().find(|p| {
                        flat(**p, g.middle) > 1500.0
                            && !world.sees(**p + up(EYES), g.middle + up(EYES))
                    });
                    hidden.or(way.first()).copied().unwrap_or(attack.feet)
                };
                g.gathers = [
                    early(&straight),
                    around.as_deref().map_or_else(|| early(&straight), early),
                ];
                let others = around.unwrap_or_else(|| straight.clone());
                g.posts = posts(world, ways, &all, &g, [&straight, &others, &back]);
                Some(g)
            })
            .collect();
        if goals.is_empty() {
            return None;
        }
        Some(Self {
            starts: [stands(ways, &all, attack), stands(ways, &all, defend)],
            goals,
        })
    }

    /// The goal that is the closest, and how far its middle is.
    pub fn nearest(&self, p: Vec3) -> (usize, f32) {
        let far = self
            .goals
            .iter()
            .map(|g| flat(g.middle, p) + 3.0 * (g.middle.z - p.z).abs());
        far.enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap_or((0, f32::MAX))
    }

    pub fn goal_at(&self, feet: Vec3) -> Option<usize> {
        self.goals.iter().position(|g| g.holds(feet))
    }
}

/// How many of eight sides have a wall close by.
fn walls(world: &World, feet: Vec3) -> usize {
    const LEAN: f32 = 120.0;
    let chest = feet + up(110.0);
    let wall = |k: &i32| {
        let to = chest + ahead(*k as f32 * std::f32::consts::FRAC_PI_4) * LEAN;
        world.raycast(chest, to, true).found
    };
    (0..8).filter(wall).count()
}

/// Where a bot plants: apart, and rather beside something.
fn spots(world: &World, inside: &[Vec3]) -> Vec<Vec3> {
    const MOST: usize = 8;
    const APART: f32 = 220.0;
    let mut by: Vec<(usize, Vec3)> = inside.iter().map(|p| (walls(world, *p), *p)).collect();
    by.sort_by_key(|(n, _)| Reverse((*n).min(3)));
    let mut picked: Vec<Vec3> = Vec::new();
    for (_, p) in by {
        if picked.len() < MOST && picked.iter().all(|q| flat(*q, p) > APART) {
            picked.push(p);
        }
    }
    picked
}

/// Around a goal, in sight of it, with something at their side.
fn posts(
    world: &World,
    ways: &Ways,
    all: &[i32],
    g: &Goal,
    [straight, around, back]: [&[Vec3]; 3],
) -> Vec<Post> {
    const MOST: usize = 12;
    const APART: f32 = 330.0;
    const LOOKED_AT: usize = 260;
    let near: Vec<Vec3> = all
        .iter()
        .map(|&i| ways.at(i))
        .filter(|p| flat(*p, g.middle) < AROUND - 200.0 && (p.z - g.middle.z).abs() < 450.0)
        .collect();
    let each = (near.len() / LOOKED_AT).max(1);
    let mut by: Vec<(f32, Vec3)> = near
        .iter()
        .step_by(each)
        .filter(|p| world.sees(**p + up(EYES), g.middle + up(EYES * 0.6)))
        .map(|p| {
            let side = walls(world, *p);
            let worth = match side {
                0 => 0.0,
                1..=4 => 1.0,
                _ => 0.6,
            };
            (worth - (flat(*p, g.middle) - 850.0).abs() / 1500.0, *p)
        })
        .collect();
    by.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut picked: Vec<Post> = Vec::new();
    for (_, feet) in by {
        if picked.len() >= MOST || picked.iter().any(|q| flat(q.feet, feet) < APART) {
            continue;
        }
        let way = if picked.len().is_multiple_of(2) {
            straight
        } else {
            around
        };
        picked.push(Post {
            feet,
            yaws: [
                watches(world, feet, way, g.middle),
                watches(world, feet, back, g.middle),
            ],
        });
    }
    if picked.is_empty() {
        picked.push(Post {
            feet: g.middle,
            yaws: [0.0; 2],
        });
    }
    picked
}
