//! Not in the original: places to come back at for a map that brings none. They lie far apart, out of sight of each other, with something at
//! their back, and only where one can walk to all the others from.
use super::FreeStart;
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;
use std::f32::consts::TAU;

/// How many, when the map has room for them.
const MOST: usize = 28;
/// Of those, where a match begins.
const INITIAL: usize = 14;
/// cm between two of them.
const APART: f32 = 650.0;
const EYES: f32 = 165.0;
const SIDES: usize = 16;
/// cm that one looks.
const REACH: f32 = 3000.0;

struct Place {
    feet: Vec3,
    /// How far one sees to each side.
    open: [f32; SIDES],
    /// 1: nothing near to any side.
    bare: f32,
}

fn side(k: usize) -> f32 {
    k as f32 * TAU / SIDES as f32
}

fn look(world: &World, feet: Vec3) -> Option<Place> {
    const ROOM: f32 = 110.0;
    let eyes = feet + up(EYES);
    let mut open = [REACH; SIDES];
    for (k, o) in open.iter_mut().enumerate() {
        let wall = world.raycast(eyes, eyes + ahead(side(k)) * REACH, false);
        if wall.found {
            *o = wall.t * REACH;
        }
        // whoever appears there has to get out of it, over the ground around it
        let low = feet + up(45.0);
        let stands = world.raycast(low, low + ahead(side(k)) * ROOM, true).found;
        if *o < ROOM || stands {
            return None;
        }
    }
    let bare = open.iter().sum::<f32>() / (REACH * SIDES as f32);
    Some(Place { feet, open, bare })
}

/// Up to three ways to look: the most open ones, not beside each other.
fn yaws(p: &Place) -> Vec<f32> {
    const LEAST: f32 = 600.0;
    let mut order: Vec<usize> = (0..SIDES).collect();
    // a wide opening counts more than a slit
    let wide = |k: usize| {
        let (l, r) = (p.open[(k + SIDES - 1) % SIDES], p.open[(k + 1) % SIDES]);
        p.open[k] + 0.5 * (l + r)
    };
    order.sort_by(|&a, &b| wide(b).total_cmp(&wide(a)));
    let mut r: Vec<usize> = vec![order[0]];
    for &k in &order[1..] {
        let apart = |&o: &usize| {
            let d = k.abs_diff(o);
            d.min(SIDES - d) >= 3
        };
        if r.len() < 3 && p.open[k] > LEAST && wide(k) > 0.6 * wide(order[0]) && r.iter().all(apart)
        {
            r.push(k);
        }
    }
    r.into_iter().map(side).collect()
}

/// `home`: a place on the map that can be walked to from everywhere.
pub fn find(world: &World, ways: &Ways, home: Vec3) -> Vec<FreeStart> {
    const LOOKED_AT: usize = 700;
    let good = ways.around_from(ways.nearest(home));
    let each = (good.len() / LOOKED_AT).max(1);
    // some of them, all over the map: a large step that shares nothing with their number would do the same
    let all: Vec<Place> = good
        .iter()
        .step_by(each)
        .filter_map(|&i| look(world, ways.at(i)))
        .collect();
    let mut picked: Vec<usize> = Vec::new();
    let mut nearest = vec![f32::MAX; all.len()];
    let mut seen = vec![0; all.len()];
    while picked.len() < MOST {
        let note = |k: usize| {
            let far = nearest[k].min(4000.0);
            far * (1.5 - all[k].bare) / (1.0 + seen[k] as f32)
        };
        let best = (0..all.len())
            .filter(|&k| nearest[k] > APART)
            .max_by(|&a, &b| note(a).total_cmp(&note(b)));
        let Some(best) = best else { break };
        picked.push(best);
        let at = all[best].feet;
        for (k, p) in all.iter().enumerate() {
            nearest[k] = nearest[k].min(length(p.feet - at));
            if world.sees(at + up(EYES), p.feet + up(EYES)) {
                seen[k] += 1;
            }
        }
    }
    if picked.is_empty() {
        return vec![FreeStart {
            feet: home,
            yaws: vec![0.0],
            initial: true,
        }];
    }
    let begin = picked.iter().enumerate();
    begin
        .map(|(n, &k)| FreeStart {
            feet: all[k].feet,
            yaws: yaws(&all[k]),
            initial: n < INITIAL,
        })
        .collect()
}
