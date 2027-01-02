//! The map in the corner, with the life around it, and the large one. Both show the same drawing, which `Chart` works out for any map.
use super::art::{Face, HudArt, PLAIN};
use super::shapes::{BONE, INK, MINT, ORANGE, SKY, blend, bone, eased, ink};
use super::{EDGE, GameHud, WEAK, blinking};
use crate::maps::chart::{Chart, Place};
use crate::math::Vec3;
use crate::ui::game::shapes::{GLASS, RED};
use crate::ui::list::At;
use wgpu::TextureView;

/// Of the small one.
pub const RADIUS: f32 = 108.0;
/// Of the life and of the shield around it, and where they begin and end, in degrees.
const LIFE: (f32, f32) = (RADIUS + 9.0, 10.0);
const SHIELD: (f32, f32) = (RADIUS + 20.0, 4.0);
const AROUND: (f32, f32) = (62.0, 356.0);
/// cm from its middle to its edge.
const SHOWS: f32 = 2600.0;

/// A map as it is drawn.
pub struct MapLook {
    pub view: TextureView,
    /// Without its pixels.
    pub chart: Chart,
    pub places: Vec<Place>,
}

/// What is on it now.
#[derive(Clone, Debug, Default)]
pub struct Radar {
    pub at: Vec3,
    pub yaw: f32,
    pub alive: bool,
    /// Those that are seen, or were a moment ago: how much is left of that, from 1 to 0.
    pub others: Vec<(Vec3, f32)>,
    pub packs: Vec<Vec3>,
    /// Of the own side.
    pub mates: Vec<Vec3>,
    pub spike: Option<Vec3>,
}

/// From places in the map to those on the screen.
#[derive(Clone, Copy)]
struct Way {
    middle: At,
    at: [f32; 2],
    /// Units for each cm.
    k: f32,
    /// Where up is on the map.
    up: [f32; 2],
}

impl Way {
    fn to(&self, p: Vec3) -> At {
        let (x, y) = (p.x - self.at[0], p.y - self.at[1]);
        let [a, b] = self.up;
        let (right, up) = (x * -b + y * a, x * a + y * b);
        [
            self.middle[0] + right * self.k,
            self.middle[1] - up * self.k,
        ]
    }
    /// Back, from a place around the middle.
    fn from(&self, p: At) -> [f32; 2] {
        let (right, up) = (p[0] / self.k, -p[1] / self.k);
        let [a, b] = self.up;
        [
            self.at[0] + right * -b + up * a,
            self.at[1] + right * a + up * b,
        ]
    }
    /// The angle on the screen of somebody who looks that way, clockwise from above.
    fn turned(&self, yaw: f32) -> f32 {
        yaw - self.up[1].atan2(self.up[0])
    }
}

/// An arrow with its point ahead.
fn arrow(art: &mut HudArt, c: At, angle: f32, r: f32) {
    let s = art.unit();
    let (sin, cos) = angle.sin_cos();
    let at = |x: f32, y: f32, k: f32| {
        let (x, y) = (x * r * k, y * r * k);
        [
            (c[0] + x * cos - y * sin) * s,
            (c[1] + x * sin + y * cos) * s,
        ]
    };
    for (k, tint) in [(1.45, INK), (1.0, ORANGE)] {
        for side in [-1.0, 1.0] {
            let mut p = [at(0.0, -1.25, k), at(0.9 * side, 0.9, k), at(0.0, 0.45, k)];
            if side < 0.0 {
                p.reverse();
            }
            art.list.convex(&p, tint.packed(), false);
        }
    }
}

/// What somebody sees, as a pale fan that ends softly.
fn sight(art: &mut HudArt, c: At, angle: f32, r: f32, wide: f32) {
    let s = art.unit();
    const STEPS: usize = 10;
    let at = |k: usize, r: f32| {
        let a = angle + (k as f32 / STEPS as f32 - 0.5) * wide;
        [(c[0] + a.sin() * r) * s, (c[1] - a.cos() * r) * s]
    };
    let (near, far) = (bone(0.3).packed(), bone(0.0).packed());
    for k in 0..STEPS {
        let p = [at(k, 0.0), at(k, r), at(k + 1, r), at(k + 1, 0.0)];
        art.list.blend(p, [near, far, far, near]);
    }
}

fn plus(art: &mut HudArt, c: At, r: f32) {
    art.disc(c, r * 1.5, INK);
    art.panel([c[0] - r, c[1] - r * 0.33], [2.0 * r, r * 0.66], 0.0, MINT);
    art.panel([c[0] - r * 0.33, c[1] - r], [r * 0.66, 2.0 * r], 0.0, MINT);
}

fn named(art: &mut HudArt, c: At, name: &str, points: f32) {
    if name.chars().count() > 2 {
        let edge = ink(0.9);
        art.edged(Face::Medium, points * 0.72, c, name, bone(0.9), edge, 1.4);
        return;
    }
    let r = points * 1.12;
    art.disc(c, r, INK);
    art.arc(c, r, (0.0, 360.0), BONE, points * 0.14);
    art.centered(Face::Bold, points, c, name, BONE);
}

impl GameHud {
    pub fn take_map(&mut self, map: Option<MapLook>) {
        self.map = map;
        self.map_open = None;
    }

    pub fn has_map(&self) -> bool {
        self.map.is_some()
    }

    /// The large one comes, or goes.
    pub fn turn_map(&mut self) {
        self.map_open = match self.map_open {
            None if self.map.is_some() => Some(self.now),
            _ => None,
        };
    }

    pub fn map_is_open(&self) -> bool {
        self.map_open.is_some()
    }

    pub fn corner() -> At {
        let all = SHIELD.0 + SHIELD.1;
        [EDGE + all, 1080.0 - EDGE - all]
    }

    /// The life, around the map or around nothing.
    pub fn draw_life(&mut self, health: f32, armor: f32, full_armor: f32) {
        let now = self.now;
        let passed = (now - self.life_at).clamp(0.0, 0.1) as f32;
        self.life_at = now;
        // what was lost stays for a moment
        if self.life_shown < health {
            self.life_shown = health;
        } else if now - self.life_lost > 0.35 {
            self.life_shown = (self.life_shown - 90.0 * passed).max(health);
        }
        if health < self.life_last {
            self.life_lost = now;
        }
        self.life_last = health;
        let weak = health < WEAK;
        let art = &mut self.art;
        let c = Self::corner();
        let along = |part: f32| AROUND.0 + (AROUND.1 - AROUND.0) * part.clamp(0.0, 1.0);
        let (r, thick) = LIFE;
        art.arc(
            c,
            r,
            (AROUND.0 - 1.0, AROUND.1 + 1.0),
            ink(0.72),
            thick + 5.0,
        );
        art.arc(c, r, AROUND, bone(0.14), thick);
        let pulse = if weak {
            blinking((now % 60.0) as f32)
        } else {
            1.0
        };
        let tint = if weak { RED.faded(pulse) } else { BONE };
        if self.life_shown > health + 0.5 {
            let lost = (along(health / 100.0), along(self.life_shown / 100.0));
            art.arc(c, r, lost, ORANGE, thick);
        }
        art.arc(c, r, (AROUND.0, along(health / 100.0)), tint, thick);
        let (r, thick) = SHIELD;
        if full_armor > 0.0 && armor > 0.0 {
            art.arc(c, r, (AROUND.0, along(armor / full_armor)), SKY, thick);
        }
        let text = (health.max(0.0).ceil() as i32).to_string();
        let at = [c[0] + 104.0, c[1] + 84.0];
        let shadow = ink(0.8);
        let wide = art.measure(Face::Title, 42.0, &text, 0.0)[0];
        let middle = [at[0] + wide / 2.0, at[1]];
        art.edged(Face::Title, 42.0, middle, &text, tint, shadow, 1.5);
        if armor > 0.0 {
            let x = at[0] + wide + 12.0;
            let text = (armor.ceil() as i32).to_string();
            let wide = art.measure(Face::Bold, 15.0, &text, 0.0)[0] + 20.0;
            art.panel([x, at[1] - 4.0], [wide, 27.0], 13.5, SKY);
            art.centered(Face::Bold, 15.0, [x + wide / 2.0, at[1] + 9.5], &text, INK);
        }
    }

    /// The small one. Ahead is up.
    pub fn draw_minimap(&mut self, now: &Radar, fov: f32) {
        let (map, art) = (&self.map, &mut self.art);
        let c = Self::corner();
        art.disc(c, RADIUS + 4.0, ink(0.8));
        let way = Way {
            middle: c,
            at: [now.at.x, now.at.y],
            k: RADIUS / SHOWS,
            up: [now.yaw.cos(), now.yaw.sin()],
        };
        if let Some(m) = map {
            art.porthole(&m.view, c, RADIUS, PLAIN, |p| {
                let [x, y] = way.from(p);
                m.chart.on(x, y)
            });
        }
        sight(art, c, 0.0, RADIUS * 0.85, fov.to_radians());
        // what is too far away stays at the edge
        let inside = |p: At, room: f32| {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            let far = (x * x + y * y).sqrt();
            let most = RADIUS - room;
            let k = if far > most { most / far } else { 1.0 };
            ([c[0] + x * k, c[1] + y * k], far <= most)
        };
        for p in map.iter().flat_map(|m| &m.places) {
            let short = p.name.chars().count() <= 2;
            let (at, seen) = inside(way.to(p.at), 15.0);
            if short {
                named(art, at, &p.name, 10.0);
            } else if seen && inside(way.to(p.at), 40.0).1 {
                named(art, at, &p.name, 10.0);
            }
        }
        for p in &now.packs {
            if let (at, true) = inside(way.to(*p), 6.0) {
                plus(art, at, 4.5);
            }
        }
        if let Some(p) = now.spike {
            let at = inside(way.to(p), 10.0).0;
            art.diamond(at, 9.0, INK, true);
            art.diamond(at, 6.0, ORANGE, true);
        }
        for p in &now.mates {
            let at = inside(way.to(*p), 7.0).0;
            art.disc(at, 7.0, INK);
            art.disc(at, 5.0, MINT);
        }
        for (p, left) in &now.others {
            let at = inside(way.to(*p), 7.0).0;
            art.disc(at, 7.5, INK.faded(*left));
            art.disc(at, 5.5, SKY.faded(*left));
        }
        if now.alive {
            arrow(art, c, 0.0, 8.0);
        }
        art.arc(c, RADIUS + 0.5, (0.0, 360.0), INK, 3.0);
    }

    /// The large one, over the game. Its longer side lies.
    pub fn draw_map(&mut self, now: &Radar, title: &str, key: &str) {
        let (Some(m), Some(since)) = (&self.map, self.map_open) else {
            return;
        };
        let t = eased(((self.now - since) / 0.16) as f32);
        let art = &mut self.art;
        let room = [(art.width() - 120.0).min(1560.0), 850.0];
        let (middle, size) = m.chart.bounds();
        let lies = size[0] >= size[1];
        let [long, short] = if lies { size } else { [size[1], size[0]] };
        let k = (room[0] / long).min(room[1] / short);
        let way = Way {
            middle: [art.width() / 2.0, 556.0],
            at: middle,
            k: k * (0.94 + 0.06 * t),
            up: if lies { [0.0, -1.0] } else { [1.0, 0.0] },
        };
        let all = [art.width(), 1080.0];
        art.rect([0.0; 2], all, ink(0.8 * t));
        let (w, h) = (long * way.k, short * way.k);
        let corner = [way.middle[0] - w / 2.0, way.middle[1] - h / 2.0];
        let s = art.unit();
        let spots = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|p| {
            let at = [corner[0] + p[0], corner[1] + p[1]];
            let [x, y] = way.from([at[0] - way.middle[0], at[1] - way.middle[1]]);
            (at.map(|v| v * s), m.chart.on(x, y))
        });
        let center = (way.middle.map(|v| v * s), [0.5, 0.5]);
        let fan = [center, spots[0], spots[1], spots[2], spots[3]];
        art.list.fan(&m.view, &fan, PLAIN.faded(t).packed());
        if t < 1.0 {
            return;
        }
        for p in &m.places {
            named(art, way.to(p.at), &p.name, 21.0);
        }
        for p in &now.packs {
            plus(art, way.to(*p), 7.0);
        }
        if let Some(p) = now.spike {
            art.diamond(way.to(p), 15.0, INK, true);
            art.diamond(way.to(p), 11.0, ORANGE, true);
        }
        for p in &now.mates {
            let at = way.to(*p);
            art.disc(at, 11.0, INK);
            art.disc(at, 8.0, MINT);
        }
        for (p, left) in &now.others {
            let at = way.to(*p);
            art.disc(at, 12.0, INK.faded(*left));
            art.disc(at, 9.0, SKY.faded(*left));
        }
        if now.alive {
            let (at, angle) = (way.to(now.at), way.turned(now.yaw));
            sight(art, at, angle, 130.0, 1.6);
            arrow(art, at, angle, 14.0);
        }
        art.line(Face::Title, 30.0, 64.0, 66.0, title, BONE);
        let close = format!("{key}  closes the map");
        let wide = art.measure(Face::Medium, 12.0, &close, 0.0)[0] + 32.0;
        let x = art.width() - 64.0 - wide;
        art.panel([x, 48.0], [wide, 36.0], 18.0, blend(GLASS, INK, 0.5));
        art.centered(
            Face::Medium,
            12.0,
            [x + wide / 2.0, 66.0],
            &close,
            bone(0.8),
        );
    }
}
