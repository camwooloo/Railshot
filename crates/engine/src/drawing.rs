//! Drawn models: flat pictures in layers, with bones, hair and cloth that sways, for games that look like drawn anime.
//!
//! A drawing is a folder in `models` with a `drawing.json`, and an SVG file or pictures that hold its parts.
//! It is a model like any other, so everything that works with models works with it: placing, animations, scripts and players.
//! Hair is not a picture. It is written as a few guide lines, and the fine strands are made from them here.

use crate::assets::{Model, plain_name};
use crate::mesh::{Mesh, Vertex};
use crate::rig::{Bone, Clip, Place, RATE, Raw, Rig, Share};
use crate::scene::Rgb;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use image::RgbaImage;
use resvg::{tiny_skia, usvg};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

pub const FILE: &str = "drawing.json";
/// Pictures of one drawing are packed into a sheet that is at most this wide and high.
const SHEET: u32 = 8192;
/// Empty dots around each picture in the sheet, so that nothing runs into its neighbour when it is seen from far away.
const GAP: u32 = 16;
/// Pictures are cut into squares of about this many units, so that they can bend.
const CELL: f32 = 26.0;
const PIECES: usize = 72;
const MAX_CORNERS: usize = 2_000_000;
/// Colours for one kind of hair: dark, middle, light, tip, lines, shine.
pub const COLORS: usize = 6;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    about: String,
    /// Where it comes from, and under which licence.
    source: String,
    /// Metres from `top` down to `feet`.
    height: f32,
    /// The highest point, in the units of the drawing. Y goes down, as in every picture.
    top: f32,
    /// The point that stands on the ground, in the middle of the body.
    feet: [f32; 2],
    /// Dots for each unit of an SVG drawing.
    sharpness: f32,
    /// How strongly the parts of a figure darken what lies behind them, from 0 to 1. It is worked out once, from how the drawing stands.
    depth_shade: f32,
    /// Whether it casts a shadow. Off for skies, water, light and low grass.
    shadow: bool,
    /// The SVG file whose groups are the parts.
    art: Option<String>,
    bones: Vec<FileBone>,
    /// From the back to the front.
    parts: Vec<Part>,
    /// By name: dark, middle, light, tip, lines and shine.
    colors: BTreeMap<String, [Rgb; COLORS]>,
    animations: Vec<FileClip>,
    /// Names of the faces that a script can choose between, at most 16. The first is the usual one.
    faces: Vec<String>,
}

impl Default for File {
    fn default() -> Self {
        Self {
            about: String::new(),
            source: String::new(),
            height: 1.7,
            top: 0.0,
            feet: [0.0; 2],
            sharpness: 1.5,
            depth_shade: 0.0,
            shadow: true,
            art: None,
            bones: vec![],
            parts: vec![],
            colors: BTreeMap::new(),
            animations: vec![],
            faces: vec![],
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBone {
    name: String,
    #[serde(default)]
    parent: Option<String>,
    at: [f32; 2],
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Part {
    /// The id of a group in the SVG file, or the name of a picture file.
    picture: Option<String>,
    /// For picture files: the upper left corner, and how many units one dot is.
    at: [f32; 2],
    scale: Option<f32>,
    hair: Vec<Lock>,
    /// Which of the drawing's `colors` the hair has.
    color: String,
    bone: Option<String>,
    /// The next bone down, such as the shin below a thigh. The part bends smoothly from one to the other.
    next: Option<String>,
    /// Units over which it bends.
    soft: Option<f32>,
    /// How far it follows the next bone, from 0 to 1.
    follow: Option<f32>,
    sway: Option<Sway>,
    /// How far it is in front of the middle of the head or body, in units. It moves aside by that when the figure looks around.
    depth: f32,
    /// Height of the lower lid, for parts that belong to an eye. They close when it blinks.
    lid: Option<f32>,
    /// How much of the drawing's `depth_shade` falls on this part. 1 without it.
    shade: Option<f32>,
    /// Only seen with these of the drawing's `faces`. Without it, with all of them.
    faces: Vec<String>,
    /// Shines by itself this much more than drawn.
    glow: f32,
    /// Is light: it is added to what lies behind it, as sunbeams, lamps and sparkles are. Its strength.
    light: f32,
    /// Polished metal: how clearly the sun and the sky show in it, from 0 to 1.
    metal: f32,
    /// How much the light trembles, from 0 to 1.
    flicker: f32,
    /// How round and rough it looks when light falls on it from the side. 1 without it, 0 is flat as paper.
    relief: Option<f32>,
    /// Water: units by which the picture is pushed to and fro.
    ripple: f32,
    /// Many small copies that fly through the whole height and width of `room`, such as petals, leaves and snow.
    fly: Option<Fly>,
}

/// How many copies fly, how many units a second they go to the right and down, and the size of the room they fly through, in units.
/// The room has the middle of the drawing in its middle.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fly {
    count: u32,
    speed: [f32; 2],
    room: [f32; 2],
}

/// Cloth, leaves and grass: from still at one height to moving fully at another.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sway {
    from: f32,
    to: f32,
    much: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Lock {
    /// From the root to the tip.
    points: Vec<[f32; 2]>,
    width: f32,
    /// Finer locks inside it, that part near the tip.
    fine: u32,
    /// Single hairs that stand off.
    loose: u32,
    wave: f32,
    /// 1 is in the light, 0 deep in the shadow.
    tone: f32,
    /// Where along it the shine is, from 0 at the root to 1.
    shine: f32,
    /// Width at the root, compared with the middle.
    root: f32,
    /// How easily it moves.
    sway: f32,
    /// 0 keeps its width until near the tip, 1 is a broad wedge with a long point.
    wedge: f32,
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            points: vec![],
            width: 30.0,
            fine: 4,
            loose: 1,
            wave: 0.0,
            tone: 1.0,
            shine: 0.35,
            root: 0.35,
            sway: 1.0,
            wedge: 0.0,
        }
    }
}

/// Seconds, and for each bone its turns over time: [part of the time from 0 to 1, degrees, and maybe units to the right and down].
/// Above 0 swings a leg or an arm ahead.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileClip {
    name: String,
    seconds: f32,
    #[serde(default)]
    once: bool,
    keys: HashMap<String, Vec<Vec<f32>>>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Corner {
    /// Metres from the middle of the drawing.
    pub pos: [f32; 2],
    /// Place in the sheet. For hair: along it from 0 to 1, and across from -1 to 1.
    pub uv: [f32; 2],
    /// How much the second bone pulls, how much it sways, metres in front, and what it is: 0 a picture, 1 an eye, 2 and up hair.
    pub info: [f32; 4],
    /// Hair: a number of its own, tone, place of the shine, half its width in units. Eyes: height of the lid. Pictures: glow.
    pub more: [f32; 4],
    /// The upper half of the first says with which faces it is seen, one bit for each. 0 is always.
    pub bones: [u32; 2],
    /// Hair: the way across the lock, to the right and up, so that light runs over it without corners.
    pub side: [f32; 2],
}

pub struct Drawing {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    /// Colours are multiplied by how much they cover, in amounts of light.
    pub sheet: RgbaImage,
    /// Which way each spot of the sheet leans, to the right and down, and how deep inside its part it is. Half as wide and high.
    pub relief: RgbaImage,
    pub shadow: bool,
    pub colors: Vec<[Vec4; COLORS]>,
    /// Has bones, so it is a figure that always faces the camera.
    pub figure: bool,
    /// Names of the faces that it can show.
    pub faces: Vec<String>,
    pub about: String,
}

/// The same numbers every time, so that hair looks the same whenever it is made.
pub(crate) struct Chance(pub u32);
impl Chance {
    pub fn next(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * ((self.0 >> 8) as f32 / (1u32 << 24) as f32)
    }
}

/// A smooth line through points.
fn along(p: &[Vec2], t: f32) -> Vec2 {
    let n = p.len() - 1;
    let i = ((t * n as f32).floor().max(0.0) as usize).min(n - 1);
    let u = t * n as f32 - i as f32;
    let g = |k: isize| p[(i as isize + k).clamp(0, n as isize) as usize];
    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
    (b * 2.0
        + (c - a) * u
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u
        + (b * 3.0 - a - c * 3.0 + d) * u * u * u)
        * 0.5
}
/// To the side of the line, with a length of 1.
fn aside(p: &[Vec2], t: f32) -> Vec2 {
    let d = along(p, (t + 0.01).min(1.0)) - along(p, (t - 0.01).max(0.0));
    d.perp().normalize_or(Vec2::X)
}

struct Strand {
    points: Vec<Vec2>,
    width: f32,
    root: f32,
    tone: f32,
    shine: f32,
    fine: bool,
    sway: f32,
    wedge: f32,
}

impl Lock {
    fn strands(&self, luck: &mut Chance) -> Vec<Strand> {
        let guide: Vec<Vec2> = self.points.iter().map(|p| Vec2::from(*p)).collect();
        let turn = luck.next(0.0, 6.28);
        let w = self.width;
        let line = |u: f32, long: f32, split: f32| -> Vec<Vec2> {
            (0..9)
                .map(|j| {
                    let t = j as f32 / 8.0;
                    let at = (t * long).min(1.0);
                    let off = w * 0.5 * u * (1.0 - 0.55 * t + split * t * t * t)
                        + (t * 6.5 + turn).sin() * self.wave * t;
                    along(&guide, at) + aside(&guide, at) * off
                })
                .collect()
        };
        let tone = self.tone + luck.next(-0.09, 0.07);
        let one = Strand {
            points: line(0.0, 1.0, 0.0),
            width: w,
            root: self.root,
            tone,
            shine: self.shine,
            fine: false,
            sway: self.sway,
            wedge: self.wedge,
        };
        let mut all = vec![one];
        for i in 0..self.fine {
            let u = if self.fine > 1 {
                i as f32 / (self.fine - 1) as f32 * 2.0 - 1.0
            } else {
                0.0
            } * 0.8
                + luck.next(-0.12, 0.12);
            all.push(Strand {
                points: line(u, luck.next(0.78, 1.0), luck.next(0.5, 1.7)),
                width: w * luck.next(0.2, 0.42),
                root: self.root,
                tone: tone + luck.next(-0.1, 0.1),
                shine: self.shine + luck.next(-0.02, 0.02),
                fine: true,
                sway: self.sway * luck.next(0.9, 1.15),
                wedge: self.wedge,
            });
        }
        for _ in 0..self.loose {
            all.push(Strand {
                points: line(
                    luck.next(-1.2, 1.2),
                    luck.next(0.8, 1.0),
                    luck.next(0.8, 2.2),
                ),
                width: luck.next(1.4, 3.0),
                root: self.root,
                tone: tone + 0.05,
                shine: self.shine,
                fine: true,
                sway: self.sway * luck.next(1.1, 1.5),
                wedge: 0.0,
            });
        }
        all
    }
}

/// Puts pictures beside each other in rows.
struct Sheet {
    image: RgbaImage,
    at: (u32, u32),
    row: u32,
}

impl Sheet {
    fn put(&mut self, p: &RgbaImage) -> Result<(u32, u32), String> {
        let (w, h) = (p.width() + GAP * 2, p.height() + GAP * 2);
        if self.at.0 + w > self.image.width() {
            self.at = (0, self.at.1 + self.row);
            self.row = 0;
        }
        if w > self.image.width() || self.at.1 + h > SHEET {
            return Err(format!(
                "its pictures don't fit into {SHEET} x {SHEET} dots. Lower 'sharpness'"
            ));
        }
        if self.at.1 + h > self.image.height() {
            let mut larger = RgbaImage::new(
                self.image.width(),
                (self.at.1 + h).next_multiple_of(1024).min(SHEET),
            );
            let all: &mut [u8] = &mut larger;
            all[..self.image.as_raw().len()].copy_from_slice(self.image.as_raw());
            self.image = larger;
        }
        let at = (self.at.0 + GAP, self.at.1 + GAP);
        image::imageops::replace(&mut self.image, p, at.0 as i64, at.1 as i64);
        self.at.0 += w;
        self.row = self.row.max(h);
        Ok(at)
    }
}

/// From colours as files have them to amounts of light that are already multiplied by how much they cover.
fn covered(p: &mut RgbaImage, multiplied: bool) {
    let light: Vec<f32> = (0..256).map(|v| Rgb([v as u8; 3]).linear().x).collect();
    let dots: &mut [u8] = p;
    let rows = dots
        .len()
        .div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get()))
        .next_multiple_of(4)
        .max(4);
    std::thread::scope(|t| {
        for part in dots.chunks_mut(rows) {
            let light = &light;
            t.spawn(move || {
                for c in part.chunks_exact_mut(4).filter(|c| c[3] < 255) {
                    let a = c[3] as f32 / 255.0;
                    for v in &mut c[..3] {
                        let own = if a == 0.0 {
                            0.0
                        } else if multiplied {
                            (*v as f32 / a).min(255.0)
                        } else {
                            *v as f32
                        };
                        let l = light[own.round() as usize] * a;
                        *v = ((if l <= 0.003_130_8 {
                            l * 12.92
                        } else {
                            1.055 * l.powf(1.0 / 2.4) - 0.055
                        }) * 255.0)
                            .round() as u8;
                    }
                }
            });
        }
    });
}

/// Left, top, width and height of what isn't clear, with one clear dot around it.
fn seen_part(p: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut b = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, _) in p.enumerate_pixels().filter(|p| p.2.0[3] > 0) {
        b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    }
    if b.0 == u32::MAX {
        return None;
    }
    let (x, y) = (b.0.saturating_sub(1), b.1.saturating_sub(1));
    Some((
        x,
        y,
        (b.2 + 2).min(p.width()) - x,
        (b.3 + 2).min(p.height()) - y,
    ))
}

/// Mean of what lies within `r` dots, along each row. The result lies on its side, so that doing it twice covers both ways.
fn spread(from: &[f32], w: usize, r: usize) -> Vec<f32> {
    let h = from.len() / w;
    let mut to = vec![0.0; from.len()];
    for y in 0..h {
        let row = &from[y * w..][..w];
        let mut sum: f32 = row[..r.min(w)].iter().sum();
        for x in 0..w {
            sum +=
                if x + r < w { row[x + r] } else { 0.0 } - if x > r { row[x - r - 1] } else { 0.0 };
            // Only what is inside the picture counts, so pictures that fit together stay flat where they meet.
            to[x * h + y] = sum / ((x + r).min(w - 1) + 1 - x.saturating_sub(r)) as f32;
        }
    }
    to
}

/// Layers of paper become layers of cloth: each part gets the soft shadow of all that lies in front of it, thrown down and to the left.
fn deepen(file: &File, drawn: &mut [Option<(RgbaImage, Vec2, Vec2, RgbaImage)>]) {
    // Dots of the cover for each unit of the drawing.
    const FINE: f32 = 0.5;
    let all = drawn.iter().flatten().fold((Vec2::MAX, Vec2::MIN), |b, d| {
        (b.0.min(d.1), b.1.max(d.1 + d.2))
    });
    if all.0.x > all.1.x {
        return;
    }
    let (from, size) = (all.0 - 40.0, ((all.1 - all.0 + 80.0) * FINE).ceil());
    let (w, h) = (size.x as usize, size.y as usize);
    let mut cover = vec![0.0f32; w * h];
    let throw = Vec2::new(7.0, -11.0);
    for (part, own) in file.parts.iter().zip(drawn.iter_mut()).rev() {
        if let Some((image, at, size, _)) = own
            .as_mut()
            .filter(|_| part.light <= 0.0 && part.faces.is_empty() && part.fly.is_none())
        {
            let much = file.depth_shade.clamp(0.0, 1.0) * part.shade.unwrap_or(1.0).clamp(0.0, 1.0);
            let first = ((*at - from) * FINE).floor().max(Vec2::ZERO);
            let (x0, y0) = (
                (first.x as usize).saturating_sub(24),
                (first.y as usize).saturating_sub(24),
            );
            let last = (*at + *size - from) * FINE + 26.0;
            let (x1, y1) = ((last.x as usize).min(w), (last.y as usize).min(h));
            let wide = x1 - x0;
            let cut: Vec<f32> = (y0..y1)
                .flat_map(|y| cover[y * w + x0..y * w + x1].iter().copied())
                .collect();
            let tall = y1 - y0;
            let both = |v: &[f32], r: usize| spread(&spread(v, wide, r), tall, r);
            let (tight, loose) = (both(&both(&cut, 2), 2), both(&both(&cut, 9), 8));
            let step = *size / Vec2::new(image.width() as f32, image.height() as f32);
            let read = |v: &[f32], p: Vec2| {
                let q = ((p - from) * FINE - Vec2::new(x0 as f32, y0 as f32) - 0.5).clamp(
                    Vec2::ZERO,
                    Vec2::new(wide as f32 - 1.01, tall as f32 - 1.01),
                );
                let (i, f) = (q.floor(), q.fract());
                let k = i.y as usize * wide + i.x as usize;
                (v[k] * (1.0 - f.x) + v[k + 1] * f.x) * (1.0 - f.y)
                    + (v[k + wide] * (1.0 - f.x) + v[k + wide + 1] * f.x) * f.y
            };
            let smooth = |a: f32, b: f32, v: f32| {
                let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            for (x, y, c) in image.enumerate_pixels_mut().filter(|c| c.2.0[3] > 0) {
                let p = *at + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * step;
                let dark = (smooth(0.35, 0.62, read(&tight, p + throw)) * 0.72
                    + smooth(0.1, 0.8, read(&loose, p + throw * 0.5)) * 0.4)
                    .min(1.0)
                    * much;
                for (v, k) in c.0.iter_mut().zip([0.44, 0.48, 0.36]) {
                    *v = (*v as f32 * (1.0 - k * dark)) as u8;
                }
            }
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = ((Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / FINE + from - *at)
                        / step)
                        .floor();
                    if q.x >= 0.0
                        && q.y >= 0.0
                        && q.x < image.width() as f32
                        && q.y < image.height() as f32
                    {
                        let a = image.get_pixel(q.x as u32, q.y as u32).0[3] as f32 / 255.0;
                        cover[y * w + x] = cover[y * w + x].max(a);
                    }
                }
            }
        }
        for lock in part
            .hair
            .iter()
            .filter(|l| l.points.len() > 1 && l.width > 24.0)
        {
            let line: Vec<Vec2> = lock.points.iter().map(|p| Vec2::from(*p)).collect();
            for i in 0..=60 {
                let t = i as f32 / 60.0;
                let r = lock.width
                    * 0.5
                    * FINE
                    * ((t / 0.42).min(1.0).max(lock.root)
                        * (1.0 - ((t - 0.42) / 0.58).max(0.0).powf(1.35)))
                    .max(0.0);
                let c = (along(&line, t) - from) * FINE;
                let (a, b) = ((c - r).max(Vec2::ZERO), (c + r).max(Vec2::ZERO));
                for y in a.y as usize..(b.y as usize + 1).min(h) {
                    for x in a.x as usize..(b.x as usize + 1).min(w) {
                        if Vec2::new(x as f32 + 0.5, y as f32 + 0.5).distance(c) < r {
                            cover[y * w + x] = 1.0;
                        }
                    }
                }
            }
        }
    }
}

/// Gives a flat picture a body: thick in the middle, round at its edges, and raised where it was painted light.
fn relief(p: &RgbaImage, much: f32) -> RgbaImage {
    let (w, h) = (p.width() as usize, p.height() as usize);
    let both = |v: &[f32], r: usize| spread(&spread(v, w, r), h, r);
    let cover: Vec<f32> = p.pixels().map(|c| c.0[3] as f32 / 255.0).collect();
    let paint: Vec<f32> = p
        .pixels()
        .map(|c| c.0[0] as f32 * 0.0011 + c.0[1] as f32 * 0.0022 + c.0[2] as f32 * 0.0006)
        .collect();
    let r = (w.min(h) as f32 * 0.11).clamp(2.0, 40.0);
    let near = both(
        &both(&cover, (r * 0.5) as usize + 1),
        (r * 0.5) as usize + 1,
    );
    let fine = both(&paint, 1);
    let body: Vec<f32> = near
        .iter()
        .zip(&fine)
        .map(|(n, f)| {
            let inside = (n * 2.0 - 1.0).clamp(0.0, 1.0);
            r * 0.9 * (1.0 - (1.0 - inside) * (1.0 - inside)).sqrt() + f * 3.2
        })
        .collect();
    let at = |x: usize, y: usize| body[y.min(h - 1) * w + x.min(w - 1)];
    RgbaImage::from_fn(w as u32, h as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let lean = -Vec2::new(
            at(x + 1, y) - at(x.saturating_sub(1), y),
            at(x, y + 1) - at(x, y.saturating_sub(1)),
        ) * 0.5
            * much;
        let n = lean.extend(1.0).normalize();
        let byte = |v: f32| (v * 127.0 + 128.0) as u8;
        image::Rgba([byte(n.x), byte(n.y), (near[y * w + x] * 255.0) as u8, 255])
    })
}

struct Making<'a> {
    file: &'a File,
    unit: f32,
    middle: Vec2,
    names: HashMap<&'a str, u32>,
    corners: Vec<Corner>,
    indices: Vec<u32>,
}

impl Making<'_> {
    fn place(&self, p: Vec2) -> Vec2 {
        Vec2::new(p.x - self.file.feet[0], self.file.feet[1] - p.y) * self.unit - self.middle
    }
    fn bone(&self, name: &Option<String>) -> Result<u32, String> {
        let Some(n) = name else { return Ok(0) };
        self.names
            .get(n.as_str())
            .copied()
            .ok_or_else(|| format!("there is no bone called '{n}'"))
    }
    /// The faces with which a part is seen, as bits.
    fn seen(&self, part: &Part) -> Result<u32, String> {
        part.faces.iter().try_fold(0, |all, n| {
            let i =
                self.file.faces.iter().position(|f| f == n).ok_or_else(|| {
                    format!("there is no face called '{n}' in the drawing's 'faces'")
                })?;
            Ok(all | 1 << i)
        })
    }
    /// The two bones of a part, and how much a point follows the second one.
    fn hold(&self, part: &Part) -> Result<([u32; 2], impl Fn(Vec2) -> f32 + use<>), String> {
        let first = self.bone(&part.bone)?;
        let second = if part.next.is_some() {
            self.bone(&part.next)?
        } else {
            first
        };
        let spot = |b: u32| {
            self.file
                .bones
                .get(b as usize)
                .map_or(Vec2::ZERO, |b| Vec2::from(b.at))
        };
        let (a, b) = (spot(first), spot(second));
        let (way, soft, follow) = (
            (b - a).normalize_or(Vec2::Y),
            part.soft.unwrap_or(40.0).max(0.1),
            part.follow.unwrap_or(1.0).clamp(0.0, 1.0),
        );
        let two = part.next.is_some();
        Ok(([first | self.seen(part)? << 16, second], move |p: Vec2| {
            if !two {
                return 0.0;
            }
            let t = ((p - b).dot(way) / soft * 0.5 + 0.5).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t) * follow
        }))
    }

    /// `at` and `size` are in units, `uv` is the place in the sheet in dots.
    fn picture(
        &mut self,
        part: &Part,
        image: &RgbaImage,
        at: Vec2,
        size: Vec2,
        uv: (u32, u32),
    ) -> Result<(), String> {
        let (bones, pull) = self.hold(part)?;
        let bends = part.next.is_some() || part.sway.is_some();
        // Still pictures are cut up as well, so that empty places in them cost nothing.
        let cell = if bends {
            CELL
        } else {
            CELL.max(size.max_element() / 12.0)
        };
        let (nx, ny) = (
            (size.x / cell).ceil().clamp(1.0, 200.0) as u32,
            (size.y / cell).ceil().clamp(1.0, 200.0) as u32,
        );
        let (w, h) = image.dimensions();
        let base = self.corners.len() as u32;
        for y in 0..=ny {
            for x in 0..=nx {
                let f = Vec2::new(x as f32 / nx as f32, y as f32 / ny as f32);
                let p = at + f * size;
                let sway = part.sway.map_or(0.0, |s| {
                    ((p.y - s.from) / (s.to - s.from)).clamp(0.0, 1.0).powi(2) * s.much
                });
                self.corners.push(Corner {
                    pos: self.place(p).to_array(),
                    uv: [uv.0 as f32 + f.x * w as f32, uv.1 as f32 + f.y * h as f32],
                    info: [
                        pull(p),
                        sway,
                        part.depth * self.unit,
                        part.lid.is_some() as u32 as f32,
                    ],
                    more: [
                        part.lid
                            .map_or(part.glow, |l| self.place(Vec2::new(0.0, l)).y),
                        part.light,
                        if part.light > 0.0 {
                            part.flicker
                        } else {
                            part.metal.clamp(0.0, 1.0)
                        },
                        part.ripple * w as f32 / size.x,
                    ],
                    bones,
                    ..Default::default()
                });
            }
        }
        for y in 0..ny {
            for x in 0..nx {
                let edge = |i: u32, n: u32, all: u32| (i * all / n).min(all);
                let empty = (edge(y, ny, h).saturating_sub(1)..(edge(y + 1, ny, h) + 1).min(h))
                    .all(|r| {
                        (edge(x, nx, w).saturating_sub(1)..(edge(x + 1, nx, w) + 1).min(w))
                            .all(|c| image.get_pixel(c, r).0[3] == 0)
                    });
                if !empty {
                    let i = base + y * (nx + 1) + x;
                    let j = i + nx + 1;
                    self.indices.extend([i, j, i + 1, i + 1, j, j + 1]);
                }
            }
        }
        Ok(())
    }

    fn flying(&mut self, f: Fly, image: &RgbaImage, size: Vec2, uv: (u32, u32), luck: &mut Chance) {
        let room = Vec2::from(f.room).abs() * self.unit;
        let (w, h) = image.dimensions();
        for _ in 0..f.count.min(5000) {
            let at = Vec2::new(luck.next(-0.5, 0.5), luck.next(-0.5, 0.5)) * room;
            let (seed, grown) = (luck.next(0.0, 1.0), luck.next(0.6, 1.25));
            let base = self.corners.len() as u32;
            for [x, y] in [[0.0f32, 0.0f32], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]] {
                let p = Vec2::new(x - 0.5, 0.5 - y) * size * self.unit * grown;
                self.corners.push(Corner {
                    pos: (at + p).to_array(),
                    uv: [uv.0 as f32 + x * w as f32, uv.1 as f32 + y * h as f32],
                    info: [f.speed[0] * self.unit, -f.speed[1] * self.unit, 0.0, -1.0],
                    more: [at.x, at.y, seed, 0.0],
                    // Not bones, but the size of the room in centimetres.
                    bones: [(room.x * 100.0) as u32 + 1, (room.y * 100.0) as u32 + 1],
                    ..Default::default()
                });
            }
            self.indices
                .extend([base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        }
    }

    fn hair(&mut self, part: &Part, luck: &mut Chance) -> Result<(), String> {
        if part.hair.is_empty() {
            return Ok(());
        }
        let color = if part.color.is_empty() {
            Some(0)
        } else {
            self.file.colors.keys().position(|c| *c == part.color)
        };
        let color = color
            .filter(|c| *c < self.file.colors.len())
            .ok_or_else(|| {
                format!(
                    "hair needs a 'color' from the drawing's 'colors', and there is no '{}'",
                    part.color
                )
            })?;
        let (bones, pull) = self.hold(part)?;
        for lock in &part.hair {
            if lock.points.len() < 2 {
                return Err("every lock of hair needs at least two points".into());
            }
            for s in lock.strands(luck) {
                let (base, seed) = (self.corners.len() as u32, luck.next(0.0, 1.0));
                let long: f32 = s.points.windows(2).map(|p| p[0].distance(p[1])).sum();
                // Broad locks need smooth curves. Grass and thin strands come in thousands and stay simple.
                let pieces = if s.wedge > 0.0 {
                    ((long / 6.0) as usize).clamp(14, PIECES)
                } else {
                    ((long / 14.0) as usize).clamp(6, 24)
                };
                for i in 0..=pieces {
                    let t = i as f32 / pieces as f32;
                    let (p, side) = (along(&s.points, t), aside(&s.points, t));
                    let even = (s.root + (1.0 - s.root) * (t * 3.2).min(1.0))
                        * (1.0 - t.powf(2.6)).max(0.0).powf(0.85);
                    let grow = (t / 0.42).min(1.0);
                    let point = ((t - 0.42) / 0.58).max(0.0);
                    let wedge = (s.root + (1.0 - s.root) * grow * (2.0 - grow))
                        * (1.0 - point.powf(1.35)).max(0.0);
                    let wide = s.width * 0.5 * (even + (wedge - even) * s.wedge.clamp(0.0, 1.0));
                    // A little room beside it for a smooth edge.
                    let room = wide + 1.5;
                    for v in [-1.0, 1.0] {
                        let q = p + side * room * v;
                        self.corners.push(Corner {
                            pos: self.place(q).to_array(),
                            uv: [t, v * room],
                            info: [
                                pull(p),
                                s.sway * t * t,
                                part.depth * self.unit,
                                (2 + color * 2) as f32 + s.fine as u32 as f32,
                            ],
                            more: [
                                (s.width * 0.5).floor() + seed.min(0.999),
                                s.tone,
                                s.shine,
                                wide,
                            ],
                            bones,
                            side: [side.x, -side.y],
                        });
                    }
                    if i > 0 {
                        let k = base + i as u32 * 2;
                        self.indices.extend([k - 2, k - 1, k, k, k - 1, k + 1]);
                    }
                }
            }
        }
        Ok(())
    }
}

fn rig(file: &File, unit: f32, middle: Vec2, names: &HashMap<&str, u32>) -> Result<Rig, String> {
    let spot = |i: usize| {
        let at = file.bones[i].at;
        Vec3::new(at[0] - file.feet[0], file.feet[1] - at[1], 0.0) * unit
    };
    let mut raw = Raw {
        skin: true,
        ..Default::default()
    };
    for (i, b) in file.bones.iter().enumerate() {
        let parent = match &b.parent {
            Some(p) => Some(
                *names
                    .get(p.as_str())
                    .filter(|p| (**p as usize) < i)
                    .ok_or_else(|| {
                        format!(
                            "the parent of the bone '{}' must come before it in the list",
                            b.name
                        )
                    })?,
            ),
            None => None,
        };
        let from = parent.map_or(Vec3::ZERO, |p| spot(p as usize));
        raw.rest
            .push(Place::new(spot(i) - from, Quat::IDENTITY, Vec3::ONE));
        raw.bones.push(Bone {
            name: b.name.clone(),
            parent: parent.map(|p| p as u16),
        });
    }
    raw.joints = raw
        .globals()
        .iter()
        .enumerate()
        .map(|(i, m)| (i as u16, m.inverse()))
        .collect();
    for a in &file.animations {
        if !(0.05..=crate::rig::LONGEST).contains(&a.seconds) {
            return Err(format!(
                "the animation '{}' must take from 0.05 to {} seconds",
                a.name,
                crate::rig::LONGEST
            ));
        }
        for (bone, keys) in &a.keys {
            let in_order = keys.windows(2).all(|k| k[0].first() < k[1].first());
            if !names.contains_key(bone.as_str())
                || keys.is_empty()
                || !in_order
                || keys
                    .iter()
                    .any(|k| !(2..=4).contains(&k.len()) || k.iter().any(|v| !v.is_finite()))
            {
                return Err(format!(
                    "the animation '{}' has keys for '{bone}' that don't fit: each is [part of the time from 0 to 1, degrees], in order, for a bone that is there",
                    a.name
                ));
            }
        }
        let frames = (a.seconds * RATE).ceil().max(1.0) as usize;
        let mut places = vec![];
        for f in 0..=frames {
            let t = f as f32 / frames as f32;
            for (i, b) in file.bones.iter().enumerate() {
                let mut p = raw.rest[i];
                if let Some(keys) = a.keys.get(&b.name) {
                    let now = between(keys, t, !a.once);
                    p.turn = Quat::from_rotation_z(now.x.to_radians()).to_array();
                    p.at += Vec3::new(now.y, -now.z, 0.0) * unit;
                }
                places.push(p);
            }
        }
        raw.clips.push(Clip {
            name: a.name.clone(),
            seconds: a.seconds,
            speed: 0.0,
            places,
        });
    }
    // The stand-in shape in `mesh` hangs on the first and the last bone.
    let last = file.bones.len() as u16 - 1;
    let shares = vec![Share::new(vec![(0, 0.5), (last, 0.5)]); 4];
    // Drawn legs are flat, and would bend out of the picture.
    let mut rig = Rig::new(raw, Mat4::from_translation(-middle.extend(0.0)), shares);
    rig.limbs = None;
    Ok(rig)
}

/// Smoothly from key to key. Animations that go round flow from the last key into the first.
fn between(keys: &[Vec<f32>], t: f32, round: bool) -> Vec3 {
    let n = keys.len();
    let value = |k: &[f32]| {
        Vec3::new(
            k[1],
            k.get(2).copied().unwrap_or(0.0),
            k.get(3).copied().unwrap_or(0.0),
        )
    };
    // The last key of a round is the first one again.
    let closed = round && n > 2 && keys[n - 1][0] - keys[0][0] > 0.999;
    let count = if closed { n as isize - 1 } else { n as isize };
    let key = |i: isize| -> (f32, Vec3) {
        if round {
            let k = &keys[i.rem_euclid(count) as usize];
            (k[0] + i.div_euclid(count) as f32, value(k))
        } else {
            let k = &keys[i.clamp(0, n as isize - 1) as usize];
            (k[0], value(k))
        }
    };
    if n == 1 {
        return value(&keys[0]);
    }
    let i = (-1..=count).rev().find(|i| key(*i).0 <= t).unwrap_or(0);
    let ((t0, a), (t1, b)) = (key(i), key(i + 1));
    if t1 <= t0 {
        return a;
    }
    let slope = |i: isize| {
        let ((x, u), (y, v)) = (key(i - 1), key(i + 1));
        if y > x { (v - u) / (y - x) } else { Vec3::ZERO }
    };
    let (d, u) = (t1 - t0, (t - t0) / (t1 - t0));
    let (m0, m1) = (slope(i) * d, slope(i + 1) * d);
    let (u2, u3) = (u * u, u * u * u);
    a * (2.0 * u3 - 3.0 * u2 + 1.0)
        + m0 * (u3 - 2.0 * u2 + u)
        + b * (3.0 * u2 - 2.0 * u3)
        + m1 * (u3 - u2)
}

pub fn open(folder: &Path) -> Result<Model, String> {
    let name = folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    read(folder).map_err(|e| format!("the drawing '{name}': {e}"))
}

fn read(folder: &Path) -> Result<Model, String> {
    let text = std::fs::read_to_string(folder.join(FILE)).map_err(|e| e.to_string())?;
    let file: File = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let art = file
        .art
        .as_ref()
        .map(|f| std::fs::read(inside(folder, f)?).map_err(|e| format!("{f}: {e}")))
        .transpose()?;
    build(folder, file, art.as_deref())
}

/// A drawing made by the engine itself, with its SVG art.
pub fn made(file: serde_json::Value, art: &[u8]) -> Result<Model, String> {
    build(
        Path::new(""),
        serde_json::from_value(file).map_err(|e| e.to_string())?,
        Some(art),
    )
}

fn inside(folder: &Path, f: &str) -> Result<std::path::PathBuf, String> {
    let (stem, end) = f
        .rsplit_once('.')
        .ok_or_else(|| format!("'{f}' is not the name of a file"))?;
    plain_name(stem)?;
    plain_name(end)?;
    Ok(folder.join(f))
}

fn build(folder: &Path, file: File, art: Option<&[u8]>) -> Result<Model, String> {
    let numbers = [
        file.height,
        file.top,
        file.feet[0],
        file.feet[1],
        file.sharpness,
    ];
    let tall = file.feet[1] - file.top;
    if numbers.iter().any(|v| !v.is_finite())
        || !(0.01..=5000.0).contains(&file.height)
        || tall < 1.0
        || !(0.01..=20.0).contains(&file.sharpness)
    {
        return Err("height, sharpness, or the way from top down to feet is out of range".into());
    }
    if file.parts.is_empty() {
        return Err("it has no parts".into());
    }
    let unit = file.height / tall;
    let middle = Vec2::new(0.0, file.height * 0.5);
    let names: HashMap<&str, u32> = file
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.name.as_str(), i as u32))
        .collect();
    if names.len() < file.bones.len() || file.bones.len() > 250 {
        return Err("two bones have the same name, or there are more than 250".into());
    }
    if file.faces.len() > 16 {
        return Err("it has more than 16 faces".into());
    }
    let read =
        |a| usvg::Tree::from_data_nested(a, &usvg::Options::default(), &usvg::Resolvers::default());
    let tree = art
        .map(read)
        .transpose()
        .map_err(|e| format!("{}: {e}", file.art.as_deref().unwrap_or("its art")))?;
    // Drawing the parts takes the longest, so they are all drawn at once.
    let mut drawn: Vec<Option<(RgbaImage, Vec2, Vec2, RgbaImage)>> = std::thread::scope(|t| {
        let all: Vec<_> = file
            .parts
            .iter()
            .map(|part| {
                let (tree, file) = (&tree, &file);
                t.spawn(move || -> Result<_, String> {
                    let much = part
                        .relief
                        .unwrap_or(if part.light > 0.0 || part.lid.is_some() {
                            0.0
                        } else {
                            1.0
                        })
                        .clamp(0.0, 4.0);
                    let Some(p) = &part.picture else {
                        return Ok(None);
                    };
                    if [".png", ".webp", ".jpg", ".jpeg"]
                        .iter()
                        .any(|e| p.to_lowercase().ends_with(e))
                    {
                        let mut image = crate::surface::open_picture(&inside(folder, p)?)?;
                        covered(&mut image, false);
                        let size = Vec2::new(image.width() as f32, image.height() as f32)
                            * part.scale.unwrap_or(1.0);
                        let lean = relief(&image, much);
                        return Ok(Some((image, Vec2::from(part.at), size, lean)));
                    }
                    let node = tree.as_ref().and_then(|t| t.node_by_id(p)).ok_or_else(|| {
                        format!("there is no group with the id '{p}' in its SVG file")
                    })?;
                    let empty = || format!("the group '{p}' is empty");
                    let seen = node.abs_layer_bounding_box().ok_or_else(empty)?;
                    // In the units in which the group is written, whatever the view box of the file is.
                    let own = if let usvg::Node::Group(g) = node {
                        g.transform()
                    } else {
                        Default::default()
                    };
                    let around = own
                        .invert()
                        .and_then(|o| node.abs_transform().pre_concat(o).invert())
                        .ok_or_else(empty)?;
                    let b = seen.transform(around).ok_or_else(empty)?;
                    let k = file.sharpness;
                    let (w, h) = ((b.width() * k).ceil() + 2.0, (b.height() * k).ceil() + 2.0);
                    let too_large = || format!("the group '{p}' is too large. Lower 'sharpness'");
                    if w > (SHEET - GAP * 2) as f32 || h > (SHEET - GAP * 2) as f32 {
                        return Err(too_large());
                    }
                    let mut map =
                        tiny_skia::Pixmap::new(w as u32, h as u32).ok_or_else(too_large)?;
                    resvg::render_node(
                        node,
                        tiny_skia::Transform::from_scale(k, k)
                            .post_translate(1.0, 1.0)
                            .pre_translate(seen.x() - b.x(), seen.y() - b.y()),
                        &mut map.as_mut(),
                    );
                    let mut image = RgbaImage::from_raw(w as u32, h as u32, map.take())
                        .ok_or_else(too_large)?;
                    covered(&mut image, true);
                    // What is cut away by a clip path still counts in the bounds above, so go by what can be seen.
                    let (x, y, w, h) = seen_part(&image).ok_or_else(empty)?;
                    let image = image::imageops::crop_imm(&image, x, y, w, h).to_image();
                    let lean = relief(&image, much);
                    Ok(Some((
                        image,
                        Vec2::new(b.x(), b.y()) + (Vec2::new(x as f32, y as f32) - 1.0) / k,
                        Vec2::new(w as f32, h as f32) / k,
                        lean,
                    )))
                })
            })
            .collect();
        all.into_iter()
            .map(|h| h.join().unwrap_or(Err("a part could not be drawn".into())))
            .collect::<Result<_, _>>()
    })?;
    if file.depth_shade > 0.0 {
        deepen(&file, &mut drawn);
    }
    let widest = drawn
        .iter()
        .flatten()
        .map(|d| d.0.width() + GAP * 2)
        .max()
        .unwrap_or(1);
    let dots: f32 = drawn
        .iter()
        .flatten()
        .map(|d| (d.0.width() + GAP * 2) as f32 * (d.0.height() + GAP * 2) as f32)
        .sum();
    let wide = widest
        .max((dots * 1.3).sqrt() as u32)
        .next_multiple_of(256)
        .min(SHEET);
    let mut sheet = Sheet {
        image: RgbaImage::new(wide, 2),
        at: (0, 0),
        row: 0,
    };
    let mut leans = Sheet {
        image: RgbaImage::new(wide, 2),
        at: (0, 0),
        row: 0,
    };
    let mut places = vec![None; drawn.len()];
    // The highest first, which leaves the least room between them.
    let mut order: Vec<usize> = (0..drawn.len()).filter(|i| drawn[*i].is_some()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(drawn[*i].as_ref().map_or(0, |d| d.0.height())));
    for i in order {
        places[i] = drawn[i]
            .as_ref()
            .map(|d| leans.put(&d.3).and(sheet.put(&d.0)))
            .transpose()?;
    }
    let mut m = Making {
        file: &file,
        unit,
        middle,
        names,
        corners: vec![],
        indices: vec![],
    };
    let mut luck = Chance(7);
    for (i, part) in file.parts.iter().enumerate() {
        if let (Some((image, at, size, _)), Some(uv)) = (&drawn[i], places[i]) {
            match part.fly {
                Some(_) if !file.bones.is_empty() => {
                    return Err("figures with bones can't have parts that fly".into());
                }
                Some(f) => m.flying(f, image, *size, uv, &mut luck),
                None => m.picture(part, image, *at, *size, uv)?,
            }
        }
        m.hair(part, &mut luck)
            .map_err(|e| format!("part {}: {e}", i + 1))?;
        if m.corners.len() > MAX_CORNERS {
            return Err("it has too much hair".into());
        }
    }
    if m.indices.is_empty()
        || m.corners.iter().any(|c| {
            !c.pos
                .iter()
                .chain(&c.info)
                .chain(&c.more)
                .all(|v| v.is_finite())
        })
    {
        return Err("it is empty, or a number in it is out of range".into());
    }
    let size = Vec2::new(sheet.image.width() as f32, sheet.image.height() as f32);
    for c in m.corners.iter_mut().filter(|c| c.info[3] < 2.0) {
        (c.uv[0], c.uv[1]) = (c.uv[0] / size.x, c.uv[1] / size.y);
    }
    let wide = m.corners.iter().fold(0.0f32, |a, c| a.max(c.pos[0].abs())) * 2.0;
    let figure = !file.bones.is_empty();
    let size = if figure {
        Vec3::new(wide.min(file.height * 0.5), file.height, file.height * 0.25)
    } else {
        Vec3::new(wide, file.height, 0.02)
    };
    // What everything else in the engine sees of it, such as physics and clicking.
    let mesh = Mesh {
        vertices: [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]
            .map(|[x, y]| Vertex {
                pos: [x, y, 0.0],
                normal: [0.0, 0.0, 1.0],
                tangent: [1.0, 0.0, 0.0],
                uv: [x + 0.5, 0.5 - y],
                part: 0,
            })
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    };
    let rig = if figure {
        let mut r = rig(&file, unit, middle, &m.names)?;
        r.measure(&crate::import::corners(&mesh), size);
        Some(Arc::new(r))
    } else {
        None
    };
    let colors = file
        .colors
        .values()
        .map(|c| c.map(|c| c.linear().extend(1.0)))
        .collect();
    let about = if file.source.is_empty() {
        file.about.clone()
    } else {
        format!("{} ({})", file.about, file.source)
    };
    let drawing = Drawing {
        corners: m.corners,
        indices: m.indices,
        relief: crate::render::halve(&leans.image),
        shadow: file.shadow,
        sheet: sheet.image,
        colors,
        figure,
        faces: file.faces.clone(),
        about,
    };
    Ok(Model {
        mesh,
        size,
        parts: vec![],
        surfaces: vec![],
        centre: Vec3::ZERO,
        lamps: vec![],
        rig,
        drawing: Some(Arc::new(drawing)),
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const ART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-10 -5 120 210"><g id="body"><rect x="40" y="60" width="20" height="100" fill="#ff0000" fill-opacity="0.5"/></g></svg>"##;
    const DRAWN: &str = r##"{
        "height": 2.0, "top": 0, "feet": [50, 200], "sharpness": 1, "art": "art.svg",
        "bones": [{ "name": "hips", "at": [50, 100] }, { "name": "leg", "parent": "hips", "at": [50, 120] }],
        "colors": { "blue": ["#101040", "#4050a0", "#a0b0ff", "#80ffff", "#000020", "#ffffff"] },
        "parts": [
            { "picture": "body", "bone": "hips", "next": "leg", "soft": 10 },
            { "hair": [{ "points": [[50, 10], [40, 40], [45, 90]], "width": 20 }], "color": "blue", "bone": "hips" }
        ],
        "animations": [{ "name": "Walk", "seconds": 1, "keys": { "leg": [[0, -20], [0.5, 20], [1, -20]] } }]
    }"##;

    fn made(name: &str, text: &str) -> Result<Model, String> {
        let folder =
            std::env::temp_dir().join(format!("railshot-drawing-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(FILE), text).unwrap();
        std::fs::write(folder.join("art.svg"), ART).unwrap();
        let model = open(&folder);
        std::fs::remove_dir_all(&folder).unwrap();
        model
    }

    #[test]
    fn reads_a_drawing() {
        let m = made("reads", DRAWN).unwrap();
        let d = m.drawing.as_ref().unwrap();
        assert!(d.figure && (m.size.y - 2.0).abs() < 1e-5);
        // The middle of the body, 90 units above the ground at a hundredth of a metre each.
        let body: Vec<_> = d.corners.iter().filter(|c| c.info[3] == 0.0).collect();
        let low = body.iter().fold(f32::MAX, |a, c| a.min(c.pos[1]));
        assert!((low + 1.0 - 0.4).abs() < 0.03, "{low}");
        assert!(
            body.iter().any(|c| c.info[0] == 0.0) && body.iter().any(|c| c.info[0] == 1.0),
            "it bends at the leg"
        );
        assert!(
            d.corners.iter().filter(|c| c.info[3] >= 2.0).count() > 60,
            "there are fine strands of hair"
        );
        let half = d.sheet.pixels().find(|p| p.0[3] > 100).unwrap().0;
        assert!(
            (half[0] as i32 - 188).abs() < 3 && half[3] == 128,
            "half of full red light is 188: {half:?}"
        );
    }

    #[test]
    fn round_parts_lean_outwards_and_clipped_ones_stay_small() {
        let p = RgbaImage::from_fn(60, 60, |x, y| {
            image::Rgba([
                128,
                128,
                128,
                if (x as i32 - 30).pow(2) + (y as i32 - 30).pow(2) < 600 {
                    255
                } else {
                    0
                },
            ])
        });
        let r = relief(&p, 1.0);
        let (left, right, top) = (r[(7, 30)].0[0], r[(53, 30)].0[0], r[(30, 7)].0[1]);
        assert!(
            left < 100 && right > 156 && top < 100,
            "its edges lean away from the middle: {left} {right} {top}"
        );
        assert!((r[(30, 30)].0[0] as i32 - 128).abs() < 6 && r[(30, 30)].0[2] > 240);
        // Tiles that fit together have no edge where they meet.
        let full = relief(
            &RgbaImage::from_pixel(40, 40, image::Rgba([90, 90, 90, 255])),
            1.0,
        );
        assert!(
            full.pixels()
                .all(|p| (p.0[0] as i32 - 128).abs() < 2 && (p.0[1] as i32 - 128).abs() < 2)
        );
        assert_eq!(seen_part(&p), Some((5, 5, 51, 51)));
        assert_eq!(seen_part(&RgbaImage::new(4, 4)), None);
    }

    #[test]
    fn grass_needs_no_pictures() {
        let text = r##"{ "height": 1, "top": -100, "feet": [0, 0], "colors": { "g": ["#111111", "#222222", "#333333", "#444444", "#555555", "#666666"] },
            "parts": [{ "hair": [{ "points": [[0, 0], [2, -50], [5, -100]], "width": 4, "fine": 0 }], "color": "g" }] }"##;
        let d = made("grass", text).unwrap().drawing.unwrap();
        assert!(
            d.sheet.height() > 0 && d.relief.width() > 0 && d.relief.height() > 0,
            "the graphics card can't hold a picture without a size"
        );
    }

    #[test]
    fn petals_fly_and_light_shines() {
        let text = r##"{ "height": 2, "top": 0, "feet": [50, 200], "sharpness": 1, "art": "art.svg", "parts": [
            { "picture": "body", "light": 0.5, "flicker": 0.2 }, { "picture": "body", "fly": { "count": 12, "speed": [30, 20], "room": [400, 200] } }
        ] }"##;
        let d = made("flies", text).unwrap().drawing.unwrap();
        assert!(!d.figure);
        assert!(
            d.corners
                .iter()
                .any(|c| c.info[3] == 0.0 && c.more[1] == 0.5 && c.more[2] == 0.2)
        );
        let petals: Vec<_> = d.corners.iter().filter(|c| c.info[3] < 0.0).collect();
        assert_eq!(petals.len(), 12 * 4);
        // They start inside their room, which is 4 by 2 metres, and sink.
        assert!(petals.iter().all(|c| c.more[0].abs() <= 2.0
            && c.more[1].abs() <= 1.0
            && c.info[1] < 0.0
            && c.bones[0].abs_diff(400) < 3));
    }

    #[test]
    fn its_legs_swing() {
        let m = made("swings", DRAWN).unwrap();
        let r = m.rig.unwrap();
        assert_eq!(r.names(), ["Walk"]);
        let foot = |f: &crate::rig::Figure| f[1][0].dot(Vec4::new(0.0, -1.0, 0.0, 1.0));
        let (back, ahead) = (&r.clips[0].places[1], &r.clips[0].places[15 * 2 + 1]);
        assert!(back.turned().to_scaled_axis().z < -0.3 && ahead.turned().to_scaled_axis().z > 0.3);
        let f = r.figure(&r.clips[0].places[30..32]);
        assert!(
            foot(&f) > 0.1,
            "a turn above 0 brings the foot ahead: {}",
            foot(&f)
        );
    }

    #[test]
    fn keys_flow_round() {
        let keys = vec![
            vec![0.0, 0.0],
            vec![0.25, 10.0],
            vec![0.75, -10.0],
            vec![1.0, 0.0],
        ];
        let at = |t| between(&keys, t, true).x;
        assert!((at(0.0) - at(1.0)).abs() < 1e-4 && (at(0.25) - 10.0).abs() < 1e-4);
        let (before, after) = (at(1.0) - at(0.99), at(0.01) - at(0.0));
        assert!((before - after).abs() < 0.05, "{before} {after}");
        assert_eq!(between(&keys[1..2], 0.9, true).x, 10.0);
    }

    #[test]
    fn says_what_is_wrong() {
        let wrong = |from: &str, to: &str| made("wrong", &DRAWN.replace(from, to)).err().unwrap();
        assert!(wrong("\"body\"", "\"boddy\"").contains("boddy"));
        assert!(wrong("\"next\": \"leg\"", "\"next\": \"arm\"").contains("arm"));
        assert!(wrong("\"art.svg\"", "\"../art.svg\"").contains("can't be used"));
        assert!(wrong("\"color\": \"blue\"", "\"color\": \"red\"").contains("red"));
        assert!(wrong("[0.5, 20]", "[0, 20]").contains("in order"));
    }
}
