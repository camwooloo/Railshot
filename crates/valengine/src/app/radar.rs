//! What the map in the corner and the large one know: the drawing of this map, who was seen a moment ago, and what lies around.
use crate::app::App;
use crate::app::jobs::Later;
use crate::make::map::picture;
use crate::maps::chart::{Chart, Place, read_places};
use crate::maps::ways::Ways;
use crate::math::{DEGREES, dot, up, vec3};
use crate::render::gpu;
use crate::settings::keys::{Action, key_name};
use crate::ui::game::map::{MapLook, Radar};
use std::sync::Arc;

/// Seconds between two looks at who is in sight, and how long somebody stays on the map.
const LOOKS: f64 = 0.1;
const STAYS: f64 = 1.6;

/// Of each bot, when it was seen the last time, and where.
#[derive(Default)]
pub(super) struct Seen {
    chart: Later<Option<Chart>>,
    places: Vec<Place>,
    looked: f64,
    bots: Vec<(f64, crate::math::Vec3)>,
}

impl App {
    /// The ways are there: the map can be drawn from them, on another thread.
    pub(super) fn take_ways(&mut self, ways: Ways) {
        let ways = Arc::new(ways);
        self.ways = Some(ways.clone());
        let world = self.level.world().clone();
        self.seen.chart = Later::new(move || Chart::of(&world, &ways));
        // names are beside the map, for whoever has some
        let file = self.level.file.as_ref().map(|f| f.with_extension("names"));
        let text = file.and_then(|f| std::fs::read_to_string(f).ok());
        self.seen.places = read_places(&text.unwrap_or_default());
    }

    pub(super) fn poll_chart(&mut self) {
        if let Some(h) = self.hud.as_mut().filter(|h| h.art.ready())
            && let Some(made) = self.seen.chart.take(self.options.waits)
        {
            let look = made.and_then(|mut chart| {
                let pixels = std::mem::take(&mut chart.pixels);
                let t = picture(chart.w as u32, chart.h as u32, false, &pixels);
                Some(MapLook {
                    view: gpu::picture(&self.v.device, &self.v.queue, &t)?,
                    chart,
                    places: std::mem::take(&mut self.seen.places),
                })
            });
            h.take_map(look);
        }
    }

    /// Who is in front of the eye with nothing between.
    fn look_around(&mut self) {
        let mates: &[u8] = if self.fight.bots.rules.teams {
            &[0]
        } else {
            &[]
        };
        // what the others of the own side see is known to everybody there
        let told = self.rounds().map(|d| d.seen(&self.fight.bots.list));
        let told = told.unwrap_or_default();
        let bots = &self.fight.bots.list;
        self.seen
            .bots
            .resize(bots.len(), (-9.0, Default::default()));
        let again = self.time - self.seen.looked >= LOOKS || self.time < self.seen.looked;
        let eye = self.camera.eye;
        let (sin, cos) = self.yaw.sin_cos();
        let ahead = vec3(cos, sin, 0.0);
        let wide = (self.camera.fov_h * DEGREES / 2.0).cos();
        for (k, (b, s)) in bots.iter().zip(&mut self.seen.bots).enumerate() {
            if !b.alive || !b.exists || mates.contains(&b.team) {
                s.0 = -9.0;
                continue;
            }
            if told.contains(&k) {
                s.0 = self.time;
            }
            // whoever was just seen is followed, and only the last look decides
            if again {
                let to = vec3(b.j.pos.x - eye.x, b.j.pos.y - eye.y, 0.0);
                let away = dot(to, to).sqrt().max(1.0);
                let in_front = dot(to, ahead) / away > wide;
                let world = self.level.world();
                if in_front && self.alive && world.sees(eye, b.j.pos + up(140.0)) {
                    s.0 = self.time;
                }
            }
            if self.time - s.0 <= LOOKS * 1.5 {
                s.1 = b.j.pos;
            }
        }
        if again {
            self.seen.looked = self.time;
        }
    }

    pub(super) fn radar(&mut self) -> Radar {
        if self.bots_active() {
            self.look_around();
        } else {
            self.seen.bots.clear();
        }
        let now = self.time;
        let others = self.seen.bots.iter().filter_map(|(at, p)| {
            let left = (1.0 - (now - at) / STAYS) as f32;
            (left > 0.0).then_some((*p, (left * 2.0).min(1.0)))
        });
        let others = others.collect();
        let packs = self
            .deathmatch()
            .map_or(Vec::new(), |d| d.packs().iter().map(|p| p.at).collect());
        Radar {
            at: self.shown.pos,
            yaw: self.yaw,
            alive: self.alive,
            others,
            packs,
            mates: self.mates_on_map(),
            spike: self.charge_on_map(),
        }
    }

    /// Over everything else that is drawn while playing.
    pub(super) fn hud_map(&mut self, now: &Radar) {
        let key = key_name(self.key_of(Action::Map));
        let title = crate::app::menu::map_title(&self.level.name);
        if let Some(h) = &mut self.hud {
            h.draw_map(now, &title, &key);
        }
    }
}
