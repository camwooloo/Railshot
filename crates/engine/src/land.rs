//! Land that can be sculpted and painted: heights and paint on a grid, in tiles that are shared until they change.
//!
//! The settings are part of the scene's file. The shape is too large for text, so it lies beside it as `NAME.land`.
//! Whoever draws it or stands on it keeps a copy of the list of tiles and compares it with the new one: a tile
//! that has changed is another tile. That also makes undoing cheap.

use crate::scene::{Material, Object, Rgb, Scene};
use base64::Engine as _;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

mod shapes;
pub use shapes::{Plan, SHAPES, make};

/// Squares along one side of a tile.
pub const TILE: usize = 64;
/// The most squares along one side of the whole land.
pub const MOST: u32 = 2048;
/// Kinds of ground that one land can have.
pub const LAYERS: usize = 5;
const HIGHEST: f32 = 3000.0;
/// Heights are kept in steps of this many metres in files.
const FINE: f32 = 1.0 / 256.0;

/// A square of land. The paint is how much of layers 1 to 4 there is. What is left is layer 0.
#[derive(Clone)]
pub struct Tile {
    pub heights: [f32; TILE * TILE],
    pub paint: [[u8; 4]; TILE * TILE],
}

/// One kind of ground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub material: Material,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<Rgb>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Land {
    /// Squares along one side, in whole tiles.
    pub cells: u32,
    /// Metres along one side of a square.
    pub step: f32,
    pub layers: Vec<Layer>,
    /// From how many degrees on the third layer shows by itself. 90 never does.
    pub steep: f32,
    /// Only in files: where the shape is, and a sum over it, so that somebody else's changes are noticed.
    #[serde(skip_serializing_if = "String::is_empty")]
    file: String,
    #[serde(skip_serializing_if = "none")]
    sum: u32,
    #[serde(skip)]
    tiles: Arc<Vec<Option<Arc<Tile>>>>,
}

fn none(v: &u32) -> bool {
    *v == 0
}

impl std::fmt::Debug for Land {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "land of {} m", self.size())
    }
}

impl PartialEq for Land {
    fn eq(&self, o: &Self) -> bool {
        (self.cells, self.step, self.steep) == (o.cells, o.step, o.steep)
            && self.layers == o.layers
            && self.changed(o).next().is_none()
    }
}

impl Default for Land {
    fn default() -> Self {
        let layer = |name: &str, material, tint| Layer {
            name: name.into(),
            material,
            tint: Some(Rgb::hex(tint)),
        };
        Self {
            cells: 512,
            step: 1.0,
            layers: vec![
                Layer {
                    name: "grass".into(),
                    material: Material::Grass,
                    tint: None,
                },
                layer("earth", Material::Plaster, 0x544a3e),
                layer("rock", Material::Stone, 0x77736d),
                layer("sand", Material::Plaster, 0xcdb284),
                layer("snow", Material::Plaster, 0xeef3f8),
            ],
            steep: 38.0,
            file: String::new(),
            sum: 0,
            tiles: Arc::default(),
        }
    }
}

/// What a brush does to the land below it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Work {
    Raise,
    Lower,
    Smooth,
    Flatten,
    Roughen,
    Erode,
    Paint,
}

impl Work {
    pub const ALL: [(Work, &'static str); 7] = [
        (Work::Raise, "raise"),
        (Work::Lower, "lower"),
        (Work::Smooth, "smooth"),
        (Work::Flatten, "flatten"),
        (Work::Roughen, "roughen"),
        (Work::Erode, "erode"),
        (Work::Paint, "paint"),
    ];
}

#[derive(Clone, Copy, Debug)]
pub struct Brush {
    pub work: Work,
    /// Radius in metres, and how much of it fades out, from 0 to 1.
    pub radius: f32,
    pub soft: f32,
    /// Metres for raising, lowering and roughening. For the others how far they go in one touch, from 0 to 1.
    pub amount: f32,
    /// For flattening.
    pub height: f32,
    /// For painting.
    pub layer: usize,
    /// Another number gives other bumps.
    pub seed: u32,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            work: Work::Raise,
            radius: 12.0,
            soft: 0.8,
            amount: 1.0,
            height: 0.0,
            layer: 1,
            seed: 1,
        }
    }
}

fn smoothstep(low: f32, high: f32, v: f32) -> f32 {
    let t = ((v - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A rectangle of points: from, up to but without.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Area {
    x: [usize; 2],
    z: [usize; 2],
}

impl Area {
    fn size(&self) -> (usize, usize) {
        (self.x[1] - self.x[0], self.z[1] - self.z[0])
    }
}

impl Land {
    /// Level ground. Sizes are rounded up to whole tiles.
    pub fn new(size: f32, step: f32) -> Result<Self, String> {
        if !(0.25..=16.0).contains(&step) {
            return Err("the step between two points of the land must be from 0.25 to 16 m".into());
        }
        let tiles = (size / step / TILE as f32).ceil();
        if !(1.0..=(MOST as usize / TILE) as f32).contains(&tiles) {
            return Err(format!(
                "with a step of {step} m, land can be from {} to {} m wide",
                step * TILE as f32,
                step * MOST as f32
            ));
        }
        let mut l = Self {
            cells: tiles as u32 * TILE as u32,
            step,
            ..Default::default()
        };
        l.fit();
        Ok(l)
    }
    fn fit(&mut self) {
        let n = self.across() * self.across();
        if self.tiles.len() != n {
            self.tiles = Arc::new(vec![None; n]);
        }
    }

    pub fn check(&self) -> Result<(), String> {
        if !self.cells.is_multiple_of(TILE as u32)
            || !(TILE as u32..=MOST).contains(&self.cells)
            || !(0.25..=16.0).contains(&self.step)
        {
            return Err(format!(
                "the land must have a multiple of {TILE} squares to a side, at most {MOST}, of 0.25 to 16 m"
            ));
        }
        if self.layers.len() != LAYERS {
            return Err(format!("the land needs exactly {LAYERS} layers"));
        }
        if !(0.0..=90.0).contains(&self.steep) {
            return Err("the land's 'steep' must be from 0 to 90 degrees".into());
        }
        Ok(())
    }

    /// Metres along one side.
    pub fn size(&self) -> f32 {
        self.cells as f32 * self.step
    }
    /// Tiles along one side.
    pub fn across(&self) -> usize {
        self.cells as usize / TILE
    }
    /// Metres along one side of a tile.
    pub fn tile_size(&self) -> f32 {
        self.step * TILE as f32
    }
    /// The corner with the lowest x and z.
    pub fn corner(&self) -> Vec2 {
        Vec2::splat(-self.size() * 0.5)
    }
    pub fn covers(&self, at: Vec2) -> bool {
        at.abs().max_element() <= self.size() * 0.5
    }
    /// Whether two lands have the very same ground, without looking at the tiles.
    pub fn same_ground(&self, old: &Land) -> bool {
        Arc::ptr_eq(&self.tiles, &old.tiles) && (self.cells, self.step) == (old.cells, old.step)
    }
    /// The numbers of the tiles that differ from another land of the same size.
    pub fn changed<'a>(&'a self, old: &'a Land) -> impl Iterator<Item = usize> + 'a {
        let same = Arc::ptr_eq(&self.tiles, &old.tiles);
        let n = if same {
            0
        } else {
            self.tiles.len().max(old.tiles.len())
        };
        (0..n).filter(move |i| match (self.tiles.get(*i), old.tiles.get(*i)) {
            (Some(Some(a)), Some(Some(b))) => !Arc::ptr_eq(a, b),
            (Some(None), Some(None)) => false,
            _ => true,
        })
    }
    /// How much memory the tiles need that another land doesn't already hold.
    pub fn weight(&self, other: Option<&Land>) -> usize {
        let count = match other {
            Some(o) => self
                .changed(o)
                .filter(|i| matches!(self.tiles.get(*i), Some(Some(_))))
                .count(),
            None => self.tiles.iter().flatten().count(),
        };
        count * size_of::<Tile>()
    }

    /// The height of a point of the grid. Beyond the edge it goes on as the edge is.
    pub fn point(&self, x: i64, z: i64) -> f32 {
        self.look(x, z).map_or(0.0, |(t, i)| t.heights[i])
    }
    pub fn paint_at(&self, x: i64, z: i64) -> [u8; 4] {
        self.look(x, z).map_or([0; 4], |(t, i)| t.paint[i])
    }
    fn look(&self, x: i64, z: i64) -> Option<(&Tile, usize)> {
        let last = self.cells as i64 - 1;
        let (x, z) = (x.clamp(0, last) as usize, z.clamp(0, last) as usize);
        let t = self
            .tiles
            .get(z / TILE * self.across() + x / TILE)?
            .as_deref()?;
        Some((t, z % TILE * TILE + x % TILE))
    }
    /// Where a place in metres is on the grid.
    fn on_grid(&self, at: Vec2) -> Vec2 {
        (at - self.corner()) / self.step
    }

    /// The height at a place, just as it is drawn and walked on.
    pub fn height(&self, at: Vec2) -> f32 {
        let p = self.on_grid(at);
        let c = p.floor();
        let (f, x, z) = (p - c, c.x as i64, c.y as i64);
        let (b, c_) = (self.point(x + 1, z), self.point(x, z + 1));
        // Two triangles to a square.
        if f.x + f.y <= 1.0 {
            let a = self.point(x, z);
            a + (b - a) * f.x + (c_ - a) * f.y
        } else {
            let d = self.point(x + 1, z + 1);
            d + (c_ - d) * (1.0 - f.x) + (b - d) * (1.0 - f.y)
        }
    }
    /// Nothing beyond the edge.
    pub fn ground(&self, at: Vec2) -> Option<f32> {
        self.covers(at).then(|| self.height(at))
    }
    pub fn normal(&self, at: Vec2) -> Vec3 {
        let p = self.on_grid(at).round();
        self.point_normal(p.x as i64, p.y as i64, 1)
    }
    /// The direction of the ground around a point, over so many steps to each side.
    pub fn point_normal(&self, x: i64, z: i64, reach: i64) -> Vec3 {
        let h = |a, b| self.point(x + a * reach, z + b * reach);
        Vec3::new(
            h(-1, 0) - h(1, 0),
            2.0 * self.step * reach as f32,
            h(0, -1) - h(0, 1),
        )
        .normalize()
    }
    /// How much there is of each layer, with the rock that shows by itself.
    pub fn mix(&self, at: Vec2) -> [f32; LAYERS] {
        let p = self.on_grid(at).round();
        let w = self
            .paint_at(p.x as i64, p.y as i64)
            .map(|v| v as f32 / 255.0);
        let mut all = [
            (1.0 - w.iter().sum::<f32>()).max(0.0),
            w[0],
            w[1],
            w[2],
            w[3],
        ];
        let bare = self.bare(self.normal(at).y);
        all.iter_mut().for_each(|v| *v *= 1.0 - bare);
        all[2] += bare;
        all
    }
    pub fn layer_at(&self, at: Vec2) -> usize {
        let m = self.mix(at);
        (0..LAYERS)
            .max_by(|a, b| m[*a].total_cmp(&m[*b]))
            .unwrap_or(0)
    }
    /// How much rock shows on ground that faces up this much. The shader does the same.
    fn bare(&self, up: f32) -> f32 {
        let [from, to] = self.bare_from();
        if self.steep >= 90.0 {
            0.0
        } else {
            1.0 - smoothstep(to, from, up)
        }
    }
    /// Where rock begins to show, and where there is nothing else, as the height of a normal.
    pub fn bare_from(&self) -> [f32; 2] {
        [(self.steep - 4.0).max(0.0), (self.steep + 6.0).min(90.0)].map(|a| a.to_radians().cos())
    }

    /// How far along a ray the land is, when it comes from above.
    pub fn ray(&self, from: Vec3, dir: Vec3, far: f32) -> Option<f32> {
        let over = |t: f32| {
            let p = from + dir * t;
            self.ground(Vec2::new(p.x, p.z)).map(|h| p.y - h)
        };
        let (mut t, mut last) = (0.0f32, None::<f32>);
        for _ in 0..4000 {
            let gap = over(t);
            if let (Some(g), Some(before)) = (gap, last)
                && g <= 0.0
            {
                let (mut a, mut b) = (before, t);
                for _ in 0..24 {
                    let m = (a + b) * 0.5;
                    if over(m).is_some_and(|g| g <= 0.0) {
                        b = m
                    } else {
                        a = m
                    }
                }
                return (b <= far).then_some(b);
            }
            if t > far {
                return None;
            }
            last = gap.filter(|g| *g > 0.0).map(|_| t);
            t += gap.map_or(self.step * 4.0, |g| (g * 0.35).clamp(self.step * 0.4, 60.0));
        }
        None
    }

    /// Height and depth of everything on it.
    pub fn bounds(&self) -> [f32; 2] {
        let mut b = if self.tiles.iter().any(Option::is_none) {
            [0.0f32; 2]
        } else {
            [f32::MAX, f32::MIN]
        };
        for h in self.tiles.iter().flatten().flat_map(|t| &t.heights) {
            b = [b[0].min(*h), b[1].max(*h)];
        }
        b
    }

    // Changing it

    /// The points within a radius of a place.
    fn area(&self, low: Vec2, high: Vec2) -> Option<Area> {
        let (a, b) = (self.on_grid(low).ceil(), self.on_grid(high).floor() + 1.0);
        let n = self.cells as f32;
        let side = |a: f32, b: f32| [a.clamp(0.0, n) as usize, b.clamp(0.0, n) as usize];
        let (x, z) = (side(a.x, b.x), side(a.y, b.y));
        (x[0] < x[1] && z[0] < z[1]).then_some(Area { x, z })
    }
    fn place(&self, x: usize, z: usize) -> Vec2 {
        self.corner() + Vec2::new(x as f32, z as f32) * self.step
    }

    /// Go over all points of an area, tile by tile.
    fn edit(
        &mut self,
        area: Area,
        mut change: impl FnMut(Vec2, [usize; 2], &mut f32, &mut [u8; 4]),
    ) {
        self.fit();
        let (across, corner, step) = (self.across(), self.corner(), self.step);
        let tiles = Arc::make_mut(&mut self.tiles);
        for tz in area.z[0] / TILE..area.z[1].div_ceil(TILE) {
            for tx in area.x[0] / TILE..area.x[1].div_ceil(TILE) {
                let slot = &mut tiles[tz * across + tx];
                let tile = Arc::make_mut(slot.get_or_insert_with(|| {
                    Arc::new(Tile {
                        heights: [0.0; TILE * TILE],
                        paint: [[0; 4]; TILE * TILE],
                    })
                }));
                let (ox, oz) = (tx * TILE, tz * TILE);
                for z in area.z[0].max(oz)..area.z[1].min(oz + TILE) {
                    for x in area.x[0].max(ox)..area.x[1].min(ox + TILE) {
                        let i = (z - oz) * TILE + x - ox;
                        let at = corner + Vec2::new(x as f32, z as f32) * step;
                        change(at, [x, z], &mut tile.heights[i], &mut tile.paint[i]);
                        tile.heights[i] = tile.heights[i].clamp(-HIGHEST, HIGHEST);
                    }
                }
            }
        }
    }
    fn copy(&self, a: Area) -> Vec<f32> {
        (a.z[0]..a.z[1])
            .flat_map(|z| (a.x[0]..a.x[1]).map(move |x| (x, z)))
            .map(|(x, z)| self.point(x as i64, z as i64))
            .collect()
    }

    /// One touch of a brush.
    pub fn touch(&mut self, at: Vec2, b: &Brush) {
        let Some(area) = self.area(at - b.radius, at + b.radius) else {
            return;
        };
        let inner = b.radius * (1.0 - b.soft.clamp(0.0, 1.0)) - 0.001;
        let strength = move |p: Vec2| 1.0 - smoothstep(inner, b.radius, p.distance(at));
        let part = b.amount.clamp(0.0, 1.0);
        match b.work {
            Work::Raise | Work::Lower => {
                let by = if b.work == Work::Raise {
                    b.amount
                } else {
                    -b.amount
                };
                self.edit(area, |p, _, h, _| *h += by * strength(p));
            }
            Work::Flatten => self.edit(area, |p, _, h, _| {
                *h += (b.height - *h) * part * strength(p)
            }),
            Work::Roughen => {
                let wide = (b.radius * 0.35).max(self.step * 4.0);
                self.edit(area, |p, _, h, _| {
                    *h += shapes::layered(p / wide, b.seed, 5) * b.amount * strength(p)
                });
            }
            Work::Smooth => {
                // The mean of the surroundings, which grow with the brush.
                let reach = ((b.radius / self.step * 0.12) as usize).clamp(1, 12);
                let wide = Area {
                    x: [
                        area.x[0].saturating_sub(reach),
                        (area.x[1] + reach).min(self.cells as usize),
                    ],
                    z: [
                        area.z[0].saturating_sub(reach),
                        (area.z[1] + reach).min(self.cells as usize),
                    ],
                };
                let soft = blurred(&self.copy(wide), wide.size(), reach);
                let across = wide.size().0;
                self.edit(area, |p, [x, z], h, _| {
                    *h += (soft[(z - wide.z[0]) * across + x - wide.x[0]] - *h) * part * strength(p)
                });
            }
            Work::Erode => {
                let size = area.size();
                let mut worn = self.copy(area);
                let drops = (size.0 * size.1) as f32 * 0.5 * part;
                shapes::rain(&mut worn, size, self.step, drops as usize, b.seed);
                self.edit(area, |p, [x, z], h, _| {
                    *h += (worn[(z - area.z[0]) * size.0 + x - area.x[0]] - *h) * strength(p)
                });
            }
            Work::Paint => self.edit(area, |p, _, _, paint| {
                cover(paint, b.layer, part * strength(p))
            }),
        }
    }

    /// Brush along a line, so that quick movements leave no gaps.
    pub fn stroke(&mut self, from: Vec2, to: Vec2, b: &Brush) {
        let count = (from.distance(to) / (b.radius * 0.25).max(0.1))
            .ceil()
            .clamp(1.0, 4000.0);
        for i in 1..=count as usize {
            self.touch(
                from.lerp(to, i as f32 / count),
                &Brush {
                    seed: b.seed.wrapping_add(i as u32),
                    ..*b
                },
            );
        }
    }

    /// A road that follows the land but not its bumps: level from side to side, with its own ground.
    pub fn road(&mut self, points: &[Vec2], width: f32, layer: Option<usize>) {
        let gap = (self.step * 0.5).max(0.25);
        let mut way: Vec<Vec3> = vec![];
        for p in round_off(points).windows(2) {
            let count = (p[0].distance(p[1]) / gap).ceil().max(1.0);
            way.extend(
                (0..count as usize)
                    .map(|i| p[0].lerp(p[1], i as f32 / count))
                    .map(|q| Vec3::new(q.x, self.height(q), q.y)),
            );
        }
        let Some(last) = points.last() else { return };
        way.push(Vec3::new(last.x, self.height(*last), last.y));
        // Gentle slopes: each height is the mean of a good piece of the way.
        let reach = ((width * 2.0 + 6.0) / gap) as usize;
        let sums: Vec<f32> = std::iter::once(0.0)
            .chain(way.iter().scan(0.0, |s, p| {
                *s += p.y;
                Some(*s)
            }))
            .collect();
        let level: Vec<f32> = (0..way.len())
            .map(|i| {
                // The same piece to both sides, so that the ends stay where they are.
                let r = reach.min(i).min(way.len() - 1 - i);
                (sums[i + r + 1] - sums[i - r]) / (2 * r + 1) as f32
            })
            .collect();
        let shoulder = width * 0.5 + (width * 1.2).max(self.step * 3.0);
        // The nearest part of the way for each point, found by going along it.
        let (low, high) = way.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| {
            (a.min(Vec2::new(p.x, p.z)), b.max(Vec2::new(p.x, p.z)))
        });
        let Some(area) = self.area(low - shoulder, high + shoulder) else {
            return;
        };
        let (across, down) = area.size();
        let mut near = vec![(f32::MAX, 0.0f32); across * down];
        for (p, h) in way.iter().zip(&level) {
            let at = Vec2::new(p.x, p.z);
            let Some(a) = self.area(at - shoulder, at + shoulder) else {
                continue;
            };
            for z in a.z[0]..a.z[1] {
                for x in a.x[0]..a.x[1] {
                    let d = self.place(x, z).distance(at);
                    let n = &mut near[(z - area.z[0]) * across + x - area.x[0]];
                    if d < n.0 {
                        *n = (d, *h);
                    }
                }
            }
        }
        self.edit(area, |_, [x, z], h, paint| {
            let (d, to) = near[(z - area.z[0]) * across + x - area.x[0]];
            if d < shoulder {
                *h += (to - *h) * (1.0 - smoothstep(width * 0.5, shoulder, d));
                if let Some(l) = layer {
                    cover(
                        paint,
                        l,
                        1.0 - smoothstep(width * 0.42, width * 0.62 + gap, d),
                    );
                }
            }
        });
    }

    /// Heights given in rows from the lowest z to the highest, spread over an area and rounded between them.
    pub fn grid(&mut self, low: Vec2, high: Vec2, rows: &[Vec<f32>]) -> Result<(), String> {
        let across = rows.first().map_or(0, Vec::len);
        if rows.len() < 2
            || across < 2
            || rows
                .iter()
                .any(|r| r.len() != across || r.iter().any(|h| !h.is_finite()))
        {
            return Err("'heights' must be at least two rows of at least two numbers, all of the same length".into());
        }
        let area = self.area(low, high).ok_or("this area is not on the land")?;
        let at = |x: i64, z: i64| {
            rows[z.clamp(0, rows.len() as i64 - 1) as usize][x.clamp(0, across as i64 - 1) as usize]
        };
        let size = (high - low).max(Vec2::splat(0.001));
        self.edit(area, |p, _, h, _| {
            let q = (p - low) / size * Vec2::new(across as f32 - 1.0, rows.len() as f32 - 1.0);
            let (c, f) = (q.floor(), q.fract());
            let (x, z) = (c.x as i64, c.y as i64);
            let row = |z: i64| curve([at(x - 1, z), at(x, z), at(x + 1, z), at(x + 2, z)], f.x);
            *h = curve([row(z - 1), row(z), row(z + 1), row(z + 2)], f.y);
        });
        Ok(())
    }

    /// Give the whole land another shape.
    pub fn shape(&mut self, plan: &Plan) -> Result<(), String> {
        let (heights, paint) = shapes::make(self.cells as usize, self.step, plan)?;
        let n = self.cells as usize;
        self.edit(
            Area {
                x: [0, n],
                z: [0, n],
            },
            |_, [x, z], h, p| (*h, *p) = (heights[z * n + x], paint[z * n + x]),
        );
        // Dunes are steep without being rock.
        self.steep = if plan.shape == "dunes" {
            90.0
        } else if self.steep >= 90.0 {
            38.0
        } else {
            self.steep
        };
        Ok(())
    }

    // Files

    /// What is different from `old`, for saved games. Nothing if they are the same.
    pub fn since(&self, old: Option<&Land>) -> Result<Option<LandState>, String> {
        let old = old.filter(|o| (o.cells, o.step) == (self.cells, self.step));
        if old.is_some_and(|o| o == self) {
            return Ok(None);
        }
        Ok(Some(LandState {
            settings: self.clone(),
            ground: base64::prelude::BASE64_STANDARD.encode(self.write(old)?),
        }))
    }

    /// Tiles that are the same in `old` are left out.
    fn write(&self, old: Option<&Land>) -> Result<Vec<u8>, String> {
        let mut out = flate2::write::DeflateEncoder::new(
            b"railshot land 1\n".to_vec(),
            flate2::Compression::fast(),
        );
        let mut plain = vec![];
        plain.extend(self.cells.to_le_bytes());
        let new: Option<std::collections::HashSet<usize>> = old.map(|o| self.changed(o).collect());
        for (i, t) in self.tiles.iter().enumerate() {
            if new.as_ref().is_some_and(|n| !n.contains(&i)) {
                plain.push(2);
                continue;
            }
            plain.push(t.is_some() as u8);
            let Some(t) = t else { continue };
            // Differences between neighbours are small numbers, and their low and high bytes apart pack well.
            let mut last = 0i32;
            let steps: Vec<u32> = t
                .heights
                .iter()
                .map(|h| {
                    let v = (h / FINE).round() as i32;
                    let d = v - std::mem::replace(&mut last, v);
                    ((d << 1) ^ (d >> 31)) as u32
                })
                .collect();
            for byte in 0..3 {
                plain.extend(steps.iter().map(|s| (s >> (byte * 8)) as u8));
            }
            for l in 0..4 {
                plain.extend(t.paint.iter().map(|p| p[l]));
            }
        }
        out.write_all(&plain)
            .and_then(|_| out.finish())
            .map_err(|e| e.to_string())
    }
    fn read(&mut self, bytes: &[u8], old: Option<&Land>) -> Result<(), String> {
        let packed = bytes
            .strip_prefix(b"railshot land 1\n")
            .ok_or("this is not land of this engine")?;
        // No more than the largest land needs.
        let most = 4 + self.tiles_needed() * (1 + TILE * TILE * 7);
        let mut plain = vec![];
        flate2::read::DeflateDecoder::new(packed)
            .take(most as u64)
            .read_to_end(&mut plain)
            .map_err(|e| e.to_string())?;
        let mut rest = &plain[..];
        let mut next = |n: usize| -> Result<&[u8], String> {
            let (a, b) = rest.split_at_checked(n).ok_or("the file ends too early")?;
            rest = b;
            Ok(a)
        };
        if next(4)? != self.cells.to_le_bytes() {
            return Err("it has another size than the scene says".into());
        }
        let mut tiles = vec![];
        for i in 0..self.tiles_needed() {
            match next(1)?[0] {
                0 => {
                    tiles.push(None);
                    continue;
                }
                2 => {
                    tiles.push(
                        old.and_then(|o| o.tiles.get(i))
                            .ok_or("it belongs to other land")?
                            .clone(),
                    );
                    continue;
                }
                _ => {}
            }
            const N: usize = TILE * TILE;
            let d = next(N * 7)?;
            let mut t = Tile {
                heights: [0.0; N],
                paint: [[0; 4]; N],
            };
            let mut last = 0i32;
            for i in 0..N {
                let v = d[i] as u32 | (d[N + i] as u32) << 8 | (d[2 * N + i] as u32) << 16;
                last = last.wrapping_add((v >> 1) as i32 ^ -((v & 1) as i32));
                t.heights[i] = (last as f32 * FINE).clamp(-HIGHEST, HIGHEST);
                t.paint[i] = std::array::from_fn(|l| d[N * (3 + l) + i]);
            }
            tiles.push(Some(Arc::new(t)));
        }
        self.tiles = Arc::new(tiles);
        Ok(())
    }
    fn tiles_needed(&self) -> usize {
        self.across() * self.across()
    }

    /// Write the shape beside the scene, and return these settings as the scene's file needs them.
    pub fn save_beside(&self, scene: &Path) -> Result<Land, String> {
        let bytes = self.write(None)?;
        let to = scene.with_extension("land");
        let temp = scene.with_extension(format!("land.{}.tmp", std::process::id()));
        let mut sum = flate2::Crc::new();
        sum.update(&bytes);
        let mut named = self.clone();
        named.file = to
            .file_name()
            .map(|n| n.to_string_lossy().into())
            .unwrap_or_default();
        named.sum = sum.sum().max(1);
        // Large land takes a while to write, and often nothing of it has changed.
        if std::fs::read(&to).is_ok_and(|old| old == bytes) {
            return Ok(named);
        }
        std::fs::write(&temp, bytes)
            .and_then(|_| std::fs::rename(&temp, &to))
            .map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(named)
    }
    pub fn load_beside(&mut self, scene: &Path) -> Result<(), String> {
        self.check()?;
        let name = std::mem::take(&mut self.file);
        self.sum = 0;
        if name.is_empty() {
            self.fit();
            return Ok(());
        }
        if Path::new(&name)
            .file_name()
            .is_none_or(|n| n != name.as_str())
        {
            return Err(format!("'{name}' is not a file beside the scene"));
        }
        let file = scene.with_file_name(&name);
        let bytes = std::fs::read(&file)
            .map_err(|e| format!("the land of this scene is missing. {}: {e}", file.display()))?;
        self.read(&bytes, None)
            .map_err(|e| format!("{}: {e}", file.display()))
    }
}

/// Paint one layer over the others.
fn cover(paint: &mut [u8; 4], layer: usize, part: f32) {
    if part <= 0.0 {
        return;
    }
    for (i, p) in paint.iter_mut().enumerate() {
        let (now, to) = (*p as f32, if i + 1 == layer { 255.0 } else { 0.0 });
        let new = now + (to - now) * part;
        // Small touches must still get somewhere.
        *p = if to > now { new.ceil() } else { new.floor() } as u8;
    }
    // Together they are never more than all there is.
    let sum: u32 = paint.iter().map(|p| *p as u32).sum();
    if sum > 255 {
        let over = (sum - 255) as u8;
        if let Some(p) = paint
            .iter_mut()
            .enumerate()
            .filter(|(i, p)| i + 1 != layer && **p >= over)
            .map(|p| p.1)
            .next()
        {
            *p -= over;
        } else {
            paint
                .iter_mut()
                .for_each(|p| *p = (*p as u32 * 255 / sum) as u8);
        }
    }
}

/// A smooth curve through four numbers, between the second and the third.
fn curve(p: [f32; 4], t: f32) -> f32 {
    let [a, b, c, d] = p;
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

/// Cut the corners of a way, twice.
fn round_off(points: &[Vec2]) -> Vec<Vec2> {
    let mut p = points.to_vec();
    for _ in 0..3 {
        if p.len() < 3 {
            break;
        }
        let mut new = vec![p[0]];
        for w in p.windows(2) {
            new.extend([w[0].lerp(w[1], 0.25), w[0].lerp(w[1], 0.75)]);
        }
        new.extend(p.last());
        p = new;
    }
    p
}

/// The mean of a square around each point, which is the mean along one way and then the other.
fn blurred(h: &[f32], (w, d): (usize, usize), reach: usize) -> Vec<f32> {
    let line = |from: &dyn Fn(usize) -> f32, n: usize| -> Vec<f32> {
        let sums: Vec<f64> = std::iter::once(0.0)
            .chain((0..n).scan(0.0, |s, i| {
                *s += from(i) as f64;
                Some(*s)
            }))
            .collect();
        (0..n)
            .map(|i| {
                let (a, b) = (i.saturating_sub(reach), (i + reach + 1).min(n));
                ((sums[b] - sums[a]) / (b - a) as f64) as f32
            })
            .collect()
    };
    let rows: Vec<f32> = (0..d).flat_map(|z| line(&|x| h[z * w + x], w)).collect();
    let mut out = vec![0.0; h.len()];
    for x in 0..w {
        for (z, v) in line(&|z| rows[z * w + x], d).into_iter().enumerate() {
            out[z * w + x] = v;
        }
    }
    out
}

/// Things that stood on the old land stand on the new one.
pub fn follow(scene: &mut Scene, old: Option<&Land>) {
    let Some(new) = scene.land.clone() else {
        return;
    };
    let moved = |x: f32, z: f32| {
        let at = Vec2::new(x, z);
        let before = old.map_or(Some(0.0), |o| o.ground(at))?;
        Some((before, new.ground(at)?))
    };
    for o in scene.objects.iter_mut() {
        if let Some((before, now)) = moved(o.position[0], o.position[2])
            && before != now
            && stands(o, before)
        {
            o.position[1] += now - before;
        }
    }
    let s = scene.spawn;
    if let Some((before, now)) = moved(s[0], s[2])
        && (s[1] - before).abs() < 1.5
    {
        scene.spawn[1] += now - before;
    }
}

fn stands(o: &Object, ground: f32) -> bool {
    let foot = o.position[1] - o.size[1] * 0.5;
    (foot - ground).abs() < 0.4 + o.size[1] * 0.25
}

// For AI tools

fn flat(v: &Value, what: &str) -> Result<Vec2, String> {
    let n: Vec<f32> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .map(|v| v as f32)
        .collect();
    match n[..] {
        [x, z] | [x, _, z] => Ok(Vec2::new(x, z)),
        _ => Err(format!("'{what}' must be [x, z]")),
    }
}
fn way(v: &Value, what: &str) -> Result<Vec<Vec2>, String> {
    let all: Vec<Vec2> = v
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| flat(p, what))
        .collect::<Result<_, _>>()?;
    if all.is_empty() {
        Err(format!("'{what}' must be a list of places, each [x, z]"))
    } else {
        Ok(all)
    }
}

impl Land {
    pub fn layer_named(&self, v: &Value) -> Result<usize, String> {
        let names = || {
            self.layers
                .iter()
                .map(|l| l.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match v {
            Value::Number(n) => n
                .as_u64()
                .filter(|n| *n < LAYERS as u64)
                .map(|n| n as usize),
            Value::String(s) => self.layers.iter().position(|l| l.name == *s),
            _ => None,
        }
        .ok_or_else(|| format!("'layer' must be one of this land's layers: {}", names()))
    }

    /// What AI tools are told about it.
    pub fn describe(&self) -> Value {
        let [low, high] = self.bounds();
        // A rough map, so that they know where the hills are.
        let rows: Vec<Vec<f32>> = (0..9)
            .map(|z| {
                (0..9)
                    .map(|x| {
                        self.height((Vec2::new(x as f32, z as f32) / 8.0 - 0.5) * self.size())
                            .round()
                    })
                    .collect()
            })
            .collect();
        json!({ "heights": { "about": "9 rows from -Z to +Z, each with 9 heights from -X to +X, evenly over the whole land", "rows": rows }, "size": self.size(), "step": self.step, "from": (self.corner()).to_array(), "to": (-self.corner()).to_array(),
            "lowest": low, "highest": high, "steep": self.steep, "layers": self.layers })
    }
}

/// Land that a game has changed, as far as it differs from the scene's file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LandState {
    settings: Land,
    ground: String,
}

impl LandState {
    pub fn land(&self, old: Option<&Land>) -> Result<Land, String> {
        let bytes = base64::prelude::BASE64_STANDARD
            .decode(&self.ground)
            .map_err(|e| e.to_string())?;
        let mut l = self.settings.clone();
        l.read(
            &bytes,
            old.filter(|o| (o.cells, o.step) == (l.cells, l.step)),
        )?;
        l.check()?;
        Ok(l)
    }
}

/// One change of the land, as AI tools write it. What stands on it goes along.
pub fn apply(scene: &mut Scene, op: &Value) -> Result<Value, String> {
    let old = scene.land.clone();
    let done = change(scene, op)?;
    follow(scene, old.as_ref());
    Ok(done)
}

/// The same without moving anything that stands there, for a running game.
pub fn change(scene: &mut Scene, op: &Value) -> Result<Value, String> {
    let old = scene.land.clone();
    // "do" is a word of its own in Luau, so scripts may write "how".
    let what = op["do"].as_str().or(op["how"].as_str()).unwrap_or("");
    let number = |k: &str, usual: f32| op[k].as_f64().map_or(usual, |v| v as f32);
    let seed = op["seed"].as_u64().unwrap_or(1) as u32;
    if what == "remove" {
        scene.land = None;
        return Ok(json!({ "land": "removed" }));
    }
    if what == "make" {
        let mut l = match &old {
            // The same land with another shape keeps its colours.
            Some(o) if op["size"].is_null() && op["step"].is_null() => o.clone(),
            _ => {
                let size = number("size", 1024.0);
                let fine = [1.0, 2.0, 4.0, 8.0, 16.0]
                    .into_iter()
                    .find(|s| size / s <= 1024.0)
                    .unwrap_or(16.0);
                let mut l = Land::new(size, number("step", fine))?;
                if let Some(o) = &old {
                    (l.layers, l.steep) = (o.layers.clone(), o.steep);
                }
                l
            }
        };
        l.shape(&Plan::read(op)?)?;
        l.settings(op)?;
        scene.land = Some(l);
        return Ok(json!({ "land": scene.land.as_ref().map(Land::describe) }));
    }
    let land = scene.land.as_mut().ok_or("there is no land yet. Make some with {\"op\": \"land\", \"do\": \"make\", \"shape\": \"hills\"}")?;
    match what {
        "settings" => land.settings(op)?,
        "road" => {
            let points = way(&op["along"], "along")?;
            let layer = if op["layer"].is_null() {
                Some(1)
            } else {
                Some(land.layer_named(&op["layer"])?)
            };
            let width = number("width", 4.0);
            if points.len() < 2 || !(0.5..=200.0).contains(&width) {
                return Err(
                    "a road needs at least two places in 'along', and a 'width' from 0.5 to 200 m"
                        .into(),
                );
            }
            land.road(&points, width, layer);
        }
        "grid" => {
            let rows: Vec<Vec<f32>> = serde_json::from_value(op["heights"].clone()).map_err(
                |_| "'heights' must be rows of numbers, from the lowest z to the highest",
            )?;
            let end = Vec2::splat(land.size() * 0.5);
            let low = if op["from"].is_null() {
                -end
            } else {
                flat(&op["from"], "from")?
            };
            let high = if op["to"].is_null() {
                end
            } else {
                flat(&op["to"], "to")?
            };
            land.grid(low.min(high), low.max(high), &rows)?;
        }
        name => {
            let Some((work, _)) = Work::ALL.into_iter().find(|w| w.1 == name) else {
                let all: Vec<_> = Work::ALL.iter().map(|w| w.1).collect();
                return Err(format!(
                    "'do' must be make, settings, road, grid, remove or a brush: {}",
                    all.join(", ")
                ));
            };
            let points = if op["along"].is_null() {
                vec![flat(&op["at"], "at")?]
            } else {
                way(&op["along"], "along")?
            };
            let radius = number("radius", 20.0);
            if !(land.step..=4000.0).contains(&radius) {
                return Err(format!("the radius must be from {} to 4000 m", land.step));
            }
            let usual = match work {
                Work::Raise | Work::Lower => 5.0,
                Work::Roughen => 1.5,
                _ => 1.0,
            };
            let b = Brush {
                work,
                radius,
                soft: number("soft", if work == Work::Paint { 0.3 } else { 0.8 }),
                amount: number("amount", usual),
                height: if op["height"].is_null() {
                    land.height(points[0])
                } else {
                    number("height", 0.0)
                },
                layer: if work == Work::Paint {
                    land.layer_named(&op["layer"])?
                } else {
                    0
                },
                seed,
            };
            if !b.amount.is_finite() || !b.height.is_finite() {
                return Err("'amount' and 'height' must be numbers".into());
            }
            if points.len() == 1 {
                land.touch(points[0], &b);
            } else if matches!(work, Work::Raise | Work::Lower) {
                // A ridge or a ditch: as high as was asked for, however the touches overlap.
                land.ridge(&points, &b);
            } else {
                for p in points.windows(2) {
                    land.stroke(p[0], p[1], &b);
                }
            }
        }
    }
    land.check()?;
    Ok(json!({ "land": format!("{what} done") }))
}

impl Land {
    fn ridge(&mut self, points: &[Vec2], b: &Brush) {
        let way = round_off(points);
        let (low, high) = way
            .iter()
            .fold((Vec2::MAX, Vec2::MIN), |(a, c), p| (a.min(*p), c.max(*p)));
        let Some(area) = self.area(low - b.radius, high + b.radius) else {
            return;
        };
        let by = if b.work == Work::Raise {
            b.amount
        } else {
            -b.amount
        };
        let inner = b.radius * (1.0 - b.soft.clamp(0.0, 1.0)) - 0.001;
        self.edit(area, |p, _, h, _| {
            let d = way
                .windows(2)
                .map(|w| {
                    let along = w[1] - w[0];
                    let t =
                        ((p - w[0]).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    p.distance(w[0] + along * t)
                })
                .fold(f32::MAX, f32::min);
            *h += by * (1.0 - smoothstep(inner, b.radius, d));
        });
    }

    fn settings(&mut self, op: &Value) -> Result<(), String> {
        if let Some(s) = op["steep"].as_f64() {
            self.steep = s as f32;
        }
        for (i, v) in op["layers"].as_array().into_iter().flatten().enumerate() {
            // A layer that isn't to change is null.
            if let (Some(l), true) = (self.layers.get_mut(i), v.is_object()) {
                let mut new = json!(l);
                for (k, v) in v.as_object().into_iter().flatten() {
                    new[k] = v.clone();
                }
                *l = serde_json::from_value(new).map_err(|e| format!("layer {i}: {e}"))?;
            }
        }
        self.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land() -> Land {
        let mut l = Land::new(256.0, 1.0).unwrap();
        l.shape(&Plan {
            shape: "hills".into(),
            height: 30.0,
            width: 90.0,
            ..Default::default()
        })
        .unwrap();
        l
    }

    #[test]
    fn brushes_do_what_their_names_say() {
        let at = Vec2::new(-20.0, 13.0);
        let mut l = Land::new(200.0, 1.0).unwrap();
        assert_eq!(l.size(), 256.0);
        let b = Brush {
            radius: 10.0,
            amount: 4.0,
            ..Default::default()
        };
        l.touch(at, &b);
        assert!((l.height(at) - 4.0).abs() < 1e-4 && l.height(at + 11.0) == 0.0);
        l.touch(
            at,
            &Brush {
                work: Work::Lower,
                ..b
            },
        );
        assert!(l.height(at).abs() < 1e-4);
        l.touch(
            at,
            &Brush {
                work: Work::Roughen,
                amount: 3.0,
                ..b
            },
        );
        let rough = |l: &Land| {
            (0..10)
                .map(|i| {
                    let p = at + Vec2::X * (i as f32 - 5.0);
                    (l.height(p) - l.height(p + Vec2::X)).abs()
                })
                .sum::<f32>()
        };
        let before = rough(&l);
        for _ in 0..5 {
            l.touch(
                at,
                &Brush {
                    work: Work::Smooth,
                    amount: 1.0,
                    soft: 0.2,
                    ..b
                },
            );
        }
        assert!(rough(&l) < before * 0.6, "{} {before}", rough(&l));
        l.touch(
            at,
            &Brush {
                work: Work::Flatten,
                amount: 1.0,
                height: 7.0,
                ..b
            },
        );
        assert!((l.height(at) - 7.0).abs() < 1e-3);
        for _ in 0..30 {
            l.touch(
                at,
                &Brush {
                    work: Work::Paint,
                    amount: 0.1,
                    layer: 3,
                    ..b
                },
            );
        }
        assert_eq!(l.layer_at(at), 3);
        l.touch(
            at,
            &Brush {
                work: Work::Paint,
                amount: 1.0,
                layer: 0,
                ..b
            },
        );
        assert_eq!(l.layer_at(at), 0);
    }

    #[test]
    fn paint_is_never_more_than_all_there_is() {
        let mut p = [0u8; 4];
        for i in 0..3000u32 {
            cover(&mut p, (i * 7 % 5) as usize, (i % 13) as f32 / 12.0);
            assert!(p.iter().map(|v| *v as u32).sum::<u32>() <= 255, "{p:?}");
        }
    }

    #[test]
    fn untouched_tiles_are_shared_and_changes_are_found() {
        let old = land();
        let mut new = old.clone();
        assert!(old == new);
        new.touch(Vec2::new(-100.0, -100.0), &Brush::default());
        assert_eq!(new.changed(&old).collect::<Vec<_>>(), [0]);
        assert!(old != new && new.weight(Some(&old)) == size_of::<Tile>());
    }

    #[test]
    fn a_file_keeps_the_shape() {
        let folder = std::env::temp_dir().join(format!("railshot-land-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("world.json");
        let mut s = Scene {
            land: Some(land()),
            ..Default::default()
        };
        s.land.as_mut().unwrap().touch(
            Vec2::ZERO,
            &Brush {
                work: Work::Paint,
                layer: 4,
                ..Default::default()
            },
        );
        s.save(&path).unwrap();
        let mut back = Scene::load(&path).unwrap();
        let (a, b) = (s.land.as_ref().unwrap(), back.land.as_ref().unwrap());
        for p in [Vec2::ZERO, Vec2::new(77.3, -40.1), Vec2::new(-127.0, 127.0)] {
            assert!((a.height(p) - b.height(p)).abs() < 0.01 && a.mix(p) == b.mix(p));
        }
        let size = std::fs::metadata(folder.join("world.land")).unwrap().len();
        assert!(size < 200_000, "{size}");
        // Land that is gone must be noticed, and a scene without land has no such file.
        std::fs::remove_file(folder.join("world.land")).unwrap();
        assert!(Scene::load(&path).unwrap_err().contains("missing"));
        std::fs::write(folder.join("world.land"), b"railshot land 1\nrubbish").unwrap();
        assert!(Scene::load(&path).is_err());
        back.land = None;
        back.save(&path).unwrap();
        assert!(!folder.join("world.land").exists() && Scene::load(&path).unwrap().land.is_none());
    }

    #[test]
    fn rays_find_the_ground() {
        let l = land();
        for i in 0..40 {
            let from = Vec3::new(i as f32 * 5.0 - 100.0, 80.0, 90.0 - i as f32 * 3.0);
            let dir = Vec3::new(0.3, -0.5, -0.2 + i as f32 * 0.01).normalize();
            let Some(t) = l.ray(from, dir, 1000.0) else {
                continue;
            };
            let p = from + dir * t;
            assert!((p.y - l.height(Vec2::new(p.x, p.z))).abs() < 0.02, "{p}");
        }
        assert!(
            l.ray(Vec3::Y * 90.0, Vec3::NEG_Y, 10.0).is_none()
                && l.ray(Vec3::Y * 90.0, Vec3::NEG_Y, 100.0).is_some()
        );
    }

    #[test]
    fn a_road_is_level_from_side_to_side() {
        let mut l = land();
        l.road(
            &[
                Vec2::new(-90.0, -60.0),
                Vec2::new(0.0, 20.0),
                Vec2::new(90.0, 10.0),
            ],
            6.0,
            Some(3),
        );
        for x in [-60.0, 60.0f32] {
            // Find the middle of the road there, and look at both of its sides.
            let z = (-100..100)
                .map(|z| z as f32)
                .filter(|z| l.layer_at(Vec2::new(x, *z)) == 3)
                .collect::<Vec<_>>();
            let mid = z.iter().sum::<f32>() / z.len() as f32;
            assert!(
                z.len() > 3
                    && (l.height(Vec2::new(x, mid - 1.0)) - l.height(Vec2::new(x, mid + 1.0)))
                        .abs()
                        < 0.6
            );
        }
    }

    #[test]
    fn ai_tools_can_build_a_world() {
        let mut s = Scene::default();
        s.add(Object {
            position: [30.0, 1.0, 30.0],
            size: [2.0; 3],
            ..Default::default()
        });
        assert!(
            apply(
                &mut s,
                &json!({ "op": "land", "do": "raise", "at": [0, 0] })
            )
            .unwrap_err()
            .contains("no land")
        );
        for shape in SHAPES {
            apply(
                &mut s,
                &json!({ "do": "make", "shape": shape.0, "size": 500, "height": 60 }),
            )
            .unwrap();
        }
        let top = |s: &Scene, x: f32, z: f32| s.land.as_ref().unwrap().height(Vec2::new(x, z));
        assert!(
            (s.objects[0].position[1] - 1.0 - top(&s, 30.0, 30.0)).abs() < 0.01,
            "what stood on the ground still does"
        );
        assert!((s.spawn[1] - 0.05 - top(&s, 0.0, 0.0)).abs() < 0.01);
        let before = top(&s, 50.0, 50.0);
        apply(
            &mut s,
            &json!({ "do": "raise", "along": [[0, 50], [100, 50]], "radius": 30, "amount": 12 }),
        )
        .unwrap();
        assert!((top(&s, 50.0, 50.0) - before - 12.0).abs() < 0.01);
        apply(
            &mut s,
            &json!({ "do": "flatten", "at": [-50, -50], "radius": 20, "height": 9, "soft": 0.5 }),
        )
        .unwrap();
        assert!((top(&s, -50.0, -50.0) - 9.0).abs() < 0.01);
        apply(&mut s, &json!({ "do": "grid", "from": [-200, -200], "to": [200, 200], "heights": [[0, 0, 0], [0, 40, 0], [0, 0, 20]] })).unwrap();
        assert!((top(&s, 0.0, 0.0) - 40.0).abs() < 0.3);
        apply(
            &mut s,
            &json!({ "do": "paint", "at": [0, 0], "radius": 10, "layer": "sand" }),
        )
        .unwrap();
        assert_eq!(s.land.as_ref().unwrap().layer_at(Vec2::ZERO), 3);
        apply(&mut s, &json!({ "do": "settings", "steep": 50, "layers": [{ "tint": "#889944" }, null, { "material": "bricks" }] })).unwrap();
        let l = s.land.as_ref().unwrap();
        assert!(
            l.steep == 50.0
                && l.layers[0].tint == Some(Rgb::hex(0x889944))
                && l.layers[2].material == Material::Bricks
        );
        for (bad, says) in [
            (json!({ "do": "dig" }), "'do' must be"),
            (
                json!({ "do": "paint", "at": [0, 0], "layer": "mud" }),
                "grass, earth",
            ),
            (json!({ "do": "make", "shape": "moon" }), "hills"),
            (json!({ "do": "make", "size": 90000 }), "wide"),
            (json!({ "do": "road", "along": [[0, 0]] }), "two places"),
        ] {
            let e = apply(&mut s, &bad).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        apply(&mut s, &json!({ "do": "remove" })).unwrap();
        assert!(s.land.is_none());
    }
}
