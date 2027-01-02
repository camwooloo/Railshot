//! A drawing of a map from above, worked out from its floor: what one can walk on, the walls around it and the steps in it. It needs
//! nothing from whoever made the map.
use crate::maps::ways::Ways;
use crate::math::*;
use crate::physics::collision::World;

/// cm.
const CELL: f32 = 25.0;
const AROUND: i32 = 8;
const MOST_CELLS: i32 = 1200;
const MOST_PIXELS: usize = 1536;
/// Pixels for each cell, where that is not too many.
const FINE: usize = 3;
/// As high over the floor one has to see a place to count it as part of it.
const CHEST: f32 = 100.0;
/// A step that nobody walks up.
const LEDGE: f32 = 45.0;

/// Something with a name, such as a goal.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub at: Vec3,
    pub name: String,
}

/// Lines such as "120 -300 0 A".
pub fn read_places(text: &str) -> Vec<Place> {
    let one = |l: &str| {
        let mut w = l.splitn(4, ' ');
        let mut next = || w.next()?.parse::<f32>().ok().filter(|v| v.is_finite());
        let at = vec3(next()?, next()?, next()?);
        let name = w.next()?.trim();
        (!name.is_empty()).then(|| Place {
            at,
            name: name.into(),
        })
    };
    text.lines().filter_map(one).collect()
}

#[derive(Clone, Debug, Default)]
pub struct Chart {
    pub w: usize,
    pub h: usize,
    /// Four bytes for each pixel, white where nothing is.
    pub pixels: Vec<u8>,
    /// Of its upper left corner, and cm for each pixel. To the right is x, and down y.
    pub from: [f32; 2],
    pub each: f32,
}

/// How far each pixel is from the closest one of these, in pixels.
fn distance(w: usize, h: usize, is: impl Fn(usize) -> bool) -> Vec<f32> {
    const SIDE: f32 = 1.0;
    const CORNER: f32 = std::f32::consts::SQRT_2;
    let mut d: Vec<f32> = (0..w * h).map(|k| if is(k) { 0.0 } else { 1e6 }).collect();
    let look = |d: &mut [f32], x: usize, y: usize, before: bool| {
        let k = y * w + x;
        let mut best = d[k];
        let row = if before {
            y.checked_sub(1)
        } else {
            Some(y + 1).filter(|y| *y < h)
        };
        if let Some(r) = row {
            best = best.min(d[r * w + x] + SIDE);
            if x > 0 {
                best = best.min(d[r * w + x - 1] + CORNER);
            }
            if x + 1 < w {
                best = best.min(d[r * w + x + 1] + CORNER);
            }
        }
        if before && x > 0 {
            best = best.min(d[k - 1] + SIDE);
        }
        if !before && x + 1 < w {
            best = best.min(d[k + 1] + SIDE);
        }
        d[k] = best;
    };
    for y in 0..h {
        for x in 0..w {
            look(&mut d, x, y, true);
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            look(&mut d, x, y, false);
        }
    }
    d
}

impl Chart {
    /// None: there is nowhere to walk.
    pub fn of(world: &World, ways: &Ways) -> Option<Self> {
        let all = || (0..ways.len() as i32).map(|i| ways.at(i));
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in all() {
            for (k, v) in [p.x, p.y].into_iter().enumerate() {
                (low[k], high[k]) = (low[k].min(v), high[k].max(v));
            }
        }
        if low[0] > high[0] {
            return None;
        }
        let first = low.map(|v| (v / CELL).floor() as i32 - AROUND);
        let count =
            [0, 1].map(|k| ((high[k] / CELL).ceil() as i32 + AROUND - first[k]).min(MOST_CELLS));
        let (cw, ch) = (count[0] as usize, count[1] as usize);

        // the height of the floor in each cell, next to the points that were walked
        let mut floor = vec![f32::NAN; cw * ch];
        let reach = (Ways::EACH / CELL) as i32;
        for p in all() {
            let c = [
                (p.x / CELL).round() as i32 - first[0],
                (p.y / CELL).round() as i32 - first[1],
            ];
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (x, y) = (c[0] + dx, c[1] + dy);
                    if x < 0 || y < 0 || x >= count[0] || y >= count[1] {
                        continue;
                    }
                    let k = y as usize * cw + x as usize;
                    if floor[k] >= p.z - 20.0 {
                        continue;
                    }
                    let at = vec3(
                        (x + first[0]) as f32 * CELL,
                        (y + first[1]) as f32 * CELL,
                        p.z,
                    );
                    // also what nobody sees and everybody walks on
                    let hit = world.raycast(at + up(60.0), at - up(60.0), true);
                    if !hit.found || hit.n.z < 0.6 {
                        continue;
                    }
                    let z = p.z + 60.0 - 120.0 * hit.t;
                    let (a, b) = (p + up(CHEST), vec3(at.x, at.y, z.max(p.z) + CHEST));
                    if !world.raycast(a, b, false).found {
                        floor[k] = z;
                    }
                }
            }
        }
        // gaps between stones: floor on both sides, and nothing in between
        for _ in 0..2 {
            let before = floor.clone();
            for k in (0..cw * ch).filter(|k| before[*k].is_nan()) {
                let (x, y) = (k % cw, k / cw);
                if x == 0 || y == 0 || x + 1 == cw || y + 1 == ch {
                    continue;
                }
                let joined = [1, cw].into_iter().find_map(|d| {
                    let (a, b) = (k - d, k + d);
                    let high = before[a].max(before[b]) + CHEST;
                    let at = |k: usize| {
                        let (x, y) = ((k % cw) as i32 + first[0], (k / cw) as i32 + first[1]);
                        vec3(x as f32 * CELL, y as f32 * CELL, high)
                    };
                    let free = !before[a].is_nan() && !before[b].is_nan();
                    (free && !world.raycast(at(a), at(b), false).found)
                        .then(|| (before[a] + before[b]) / 2.0)
                });
                if let Some(z) = joined {
                    floor[k] = z;
                }
            }
        }
        Some(Self::drawn(&floor, (cw, ch), first))
    }

    fn drawn(floor: &[f32], (cw, ch): (usize, usize), first: [i32; 2]) -> Self {
        let fine = FINE.min(MOST_PIXELS / cw.max(ch)).max(1);
        let (w, h) = (cw * fine, ch * fine);
        let near = |x: i32, y: i32| {
            let k = y.clamp(0, ch as i32 - 1) as usize * cw + x.clamp(0, cw as i32 - 1) as usize;
            floor[k]
        };
        // soft, so that what is not straight gets no steps
        let mut soft = vec![0.0f32; cw * ch];
        let mut tall = vec![0.0f32; cw * ch];
        for y in 0..ch as i32 {
            for x in 0..cw as i32 {
                let (mut part, mut sum) = (0.0, 0.0);
                for (dx, dy) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                    let weight = [4.0, 2.0, 1.0]
                        [(dx as i32).unsigned_abs() as usize + (dy as i32).unsigned_abs() as usize];
                    let z = near(x + dx, y + dy);
                    if !z.is_nan() {
                        part += weight;
                        sum += z * weight;
                    }
                }
                let k = y as usize * cw + x as usize;
                soft[k] = part / 16.0;
                tall[k] = if floor[k].is_nan() {
                    sum / f32::max(part, 1.0)
                } else {
                    floor[k]
                };
            }
        }
        let between = |of: &[f32], x: usize, y: usize| {
            let at = |v: usize| ((v as f32 + 0.5) / fine as f32 - 0.5).max(0.0);
            let (u, v) = (at(x), at(y));
            let (i, j) = (u as usize, v as usize);
            let (i2, j2) = ((i + 1).min(cw - 1), (j + 1).min(ch - 1));
            let (s, t) = (u - i as f32, v - j as f32);
            let line = |j: usize| of[j * cw + i] * (1.0 - s) + of[j * cw + i2] * s;
            line(j) * (1.0 - t) + line(j2) * t
        };
        let inside: Vec<bool> = (0..w * h)
            .map(|k| between(&soft, k % w, k / w) > 0.5)
            .collect();
        let out = distance(w, h, |k| inside[k]);
        let ledge: Vec<bool> = (0..w * h)
            .map(|k| {
                let (x, y) = ((k % w / fine) as i32, (k / w / fine) as i32);
                let z = near(x, y);
                let falls = |dx, dy| z - near(x + dx, y + dy) > LEDGE;
                let edge = |v: usize, last: bool| v % fine == if last { fine - 1 } else { 0 };
                (edge(k % w, true) && falls(1, 0))
                    || (edge(k % w, false) && falls(-1, 0))
                    || (edge(k / w, true) && falls(0, 1))
                    || (edge(k / w, false) && falls(0, -1))
            })
            .collect();
        let edge = distance(w, h, |k| ledge[k]);
        let heights = || floor.iter().copied().filter(|z| !z.is_nan());
        let (bottom, top) = heights().fold((f32::MAX, f32::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let rise = (top - bottom).max(250.0);

        const FLOOR: [[f32; 3]; 2] = [[92.0, 87.0, 81.0], [172.0, 163.0, 150.0]];
        const WALL: [f32; 3] = [242.0, 237.0, 228.0];
        let wide = 0.45 * fine as f32 + 0.8; // of the line around everything
        let mut pixels = Vec::with_capacity(w * h * 4);
        for k in 0..w * h {
            let z = ((between(&tall, k % w, k / w) - bottom) / rise).clamp(0.0, 1.0);
            let step = 1.0 - 0.45 * (1.6 - edge[k]).clamp(0.0, 1.0);
            let line = (out[k]).clamp(0.0, 1.0);
            let c: [f32; 3] = std::array::from_fn(|i| {
                let ground = (FLOOR[0][i] + (FLOOR[1][i] - FLOOR[0][i]) * z) * step;
                ground + (WALL[i] - ground) * line
            });
            let a = if out[k] <= 0.0 {
                1.0
            } else {
                (wide + 1.0 - out[k]).clamp(0.0, 1.0)
            };
            pixels.extend(c.map(|v| v as u8));
            pixels.push((a * 255.0) as u8);
        }
        Self {
            w,
            h,
            pixels,
            from: first.map(|v| (v as f32 - 0.5) * CELL),
            each: CELL / fine as f32,
        }
    }

    /// Where a place is on it, from 0 to 1.
    pub fn on(&self, x: f32, y: f32) -> [f32; 2] {
        [
            (x - self.from[0]) / self.each / self.w as f32,
            (y - self.from[1]) / self.each / self.h as f32,
        ]
    }

    /// In cm: its middle and its size.
    pub fn bounds(&self) -> ([f32; 2], [f32; 2]) {
        let size = [self.w as f32 * self.each, self.h as f32 * self.each];
        (
            [self.from[0] + size[0] / 2.0, self.from[1] + size[1] / 2.0],
            size,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::collision::Blocks;

    /// A floor of 20 x 10 m with a wall across it that leaves a gap of 3 m.
    #[test]
    fn floors_are_drawn_and_walls_are_not() {
        let mut world = World::default();
        let mut solid = |x: (f32, f32), y: (f32, f32), z: (f32, f32)| {
            let b = Box3 {
                min: vec3(x.0, y.0, z.0),
                max: vec3(x.1, y.1, z.1),
            };
            world.add_box(&b, Blocks::Everything, 0);
        };
        solid((0.0, 2000.0), (0.0, 1000.0), (-20.0, 0.0));
        solid((1000.0, 1050.0), (0.0, 700.0), (0.0, 300.0));
        world.prepare();
        let mut ways = Ways::default();
        ways.find(&world, &[vec3(300.0, 300.0, 0.0)]);
        let c = Chart::of(&world, &ways).unwrap();
        let seen = |x: f32, y: f32| {
            let [u, v] = c.on(x, y);
            let k = (v * c.h as f32) as usize * c.w + (u * c.w as f32) as usize;
            let p = &c.pixels[k * 4..k * 4 + 4];
            (p[0], p[3])
        };
        for (x, y) in [(300.0, 300.0), (1700.0, 200.0), (1025.0, 850.0)] {
            assert!(
                seen(x, y).1 == 255 && seen(x, y).0 < 200,
                "{x} {y} is floor: {:?}",
                seen(x, y)
            );
        }
        assert!(seen(1025.0, 300.0).0 > 200, "a wall is a pale line");
        assert_eq!(seen(-150.0, 300.0).1, 0);
        assert_eq!(read_places("1 2 3 A\nnonsense\n4 5 6 Long hall\n").len(), 2);
    }
}
