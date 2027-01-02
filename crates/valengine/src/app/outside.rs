//! What somebody outside of the window can ask and do: for tests, and for tools that play without eyes and hands.
use crate::app::{App, KNIFE};
use crate::bots::walkable_points;
use crate::math::{DEGREES, Vec3, dot, vec3};
use crate::settings::keys::{ACTION_INFOS, is_wheel};
use serde_json::{Value, json};
use std::path::Path;

/// With one digit after the point.
fn tenth(x: f32) -> f64 {
    f64::from((x * 10.0).round()) / 10.0
}
fn round(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z].map(|x| tenth(x / 100.0))
}

impl App {
    /// The name of the place.
    pub fn place(&self) -> &str {
        &self.level.name
    }

    /// Something that is typed goes into a text of the menu.
    pub fn types(&self) -> bool {
        self.menu_types()
    }

    /// Closes the menus, where that is possible.
    pub fn close_menus(&mut self) {
        (self.ui.menu_open, self.ui.shop_open) = (self.level.is_menu, false);
    }

    /// The key of something the player does, by its name in the settings file. None: it has none, or only the wheel.
    pub fn key_for(&self, action: &str) -> Option<usize> {
        let which = ACTION_INFOS.iter().position(|a| a.key == action)?;
        let keys = self.settings.keys.0[which];
        keys.into_iter()
            .find(|k| *k != 0 && !is_wheel(*k))
            .map(|k| k as usize)
    }

    /// Change a setting by its name in the settings file, until the place is closed.
    pub fn set(&mut self, name: &str, value: f32) -> Result<(), String> {
        let s = &mut self.settings;
        match name {
            "bots_near" => s.bots_near = value > 0.0,
            "bots_mode" => s.bots_mode = value.clamp(0.0, 4.0),
            _ => {
                let f = s.fields().into_iter().find(|f| f.0 == name);
                let (_, target, lo, hi) =
                    f.ok_or(format!("there is no setting called '{name}'"))?;
                *target = value.clamp(lo, hi);
            }
        }
        Ok(())
    }

    /// So many bots at the same time, from the beginning. 0: none.
    pub fn set_bots(&mut self, count: u32) {
        let s = &mut self.settings;
        s.bots_enabled = if count > 0 { 1.0 } else { 0.0 };
        if count > 0 {
            s.bots_count = count as f32;
            self.find_places();
        }
        self.restart_bots();
    }

    /// On an open map the bots may come anywhere one can walk to. Looked up once.
    fn find_places(&mut self) {
        let b = &mut self.fight.bots;
        if b.points() == 0 && b.fixed_spots.is_empty() {
            let from = self.level.start.pos + vec3(0.0, 0.0, 2.0);
            b.points = walkable_points(self.level.world(), from, 12000);
        }
    }

    /// Degrees: all around, and up.
    pub fn look(&mut self, yaw: Option<f32>, pitch: Option<f32>) {
        if let Some(y) = yaw.filter(|y| y.is_finite()) {
            self.yaw = y * DEGREES;
        }
        if let Some(p) = pitch.filter(|p| p.is_finite()) {
            self.pitch = p.clamp(-89.0, 89.0) * DEGREES;
        }
    }

    /// Looks at the head or the chest of the nearest bot alive. False: there is none.
    pub fn look_at_bot(&mut self, head: bool) -> bool {
        let eye = self.player.pos + vec3(0.0, 0.0, self.player.eye);
        let way = |b: &crate::bots::Bot| {
            let up = self.fight.bots.head(b) * if head { 1.0 } else { 0.7 };
            b.j.pos + vec3(0.0, 0.0, up) - eye
        };
        let alive = self.fight.bots.list.iter();
        let alive = alive.filter(|b| b.alive && !self.fight.bots.is_mate(b));
        let near = alive
            .map(way)
            .min_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)));
        let Some(d) = near else { return false };
        let far = dot(d, d).sqrt().max(1.0);
        (self.yaw, self.pitch) = (d.y.atan2(d.x), (d.z / far).asin());
        true
    }

    /// A song of the rhythm room, by its title. `from`: seconds. False: it can't be played.
    pub fn play_song(&mut self, title: &str, from: f64) -> bool {
        let r = self.fight.rhythm.as_mut();
        r.is_some_and(|r| r.play_song(title, from, self.time))
    }

    /// Looks at the next orb. Whether it has to be shot now.
    pub fn look_at_orb(&mut self) -> bool {
        let Some(r) = &self.fight.rhythm else {
            return false;
        };
        let Some(at) = r.next_target() else {
            return false;
        };
        let d = at - (self.player.pos + vec3(0.0, 0.0, self.player.eye));
        (self.yaw, self.pitch) = (d.y.atan2(d.x), (d.z / dot(d, d).sqrt()).asin());
        r.wants_shot()
    }

    fn song_report(&self) -> Option<Value> {
        let r = self.fight.rhythm.as_ref()?;
        let s = r.standing();
        Some(json!({
            "songs": r.song_list().iter().map(|s| &s.0).collect::<Vec<_>>(),
            "playing": s.title, "seconds_left": tenth(s.left as f32), "ended": r.ended(),
            "score": s.score, "accuracy": s.accuracy, "combo": s.combo, "best_combo": s.best_combo,
            "perfect": s.perfects, "ok": s.oks, "miss": s.misses,
            "editing": r.is_editing(), "notice": r.notice(),
        }))
    }

    /// Metres, seconds and degrees.
    pub fn report(&self) -> Value {
        let (p, w, s) = (&self.player, self.weapon(), &self.fight.score);
        let bots = self.fight.bots.list.iter().enumerate().map(|(i, b)| {
            json!({ "bot": i + 1, "side": if self.fight.bots.is_mate(b) { "yours" } else { "theirs" }, "alive": b.alive, "life": b.life.max(0.0).round(), "at": round(b.j.pos) })
        });
        let e = &self.errors;
        let told = [
            ("map", &e.map),
            ("weapon", &e.weapon),
            ("bots", &e.bots),
            ("impacts", &e.impacts),
            ("spike", &e.spike),
            ("abilities", &e.abilities),
            ("banner", &e.banner),
            ("interface", &e.hud),
        ];
        let troubles: serde_json::Map<_, _> = told
            .into_iter()
            .filter(|t| !t.1.is_empty())
            .map(|t| (t.0.into(), json!(t.1)))
            .collect();
        json!({
            "map": self.level.name,
            "menu_open": self.ui.menu_open,
            "buy_menu_open": self.ui.shop_open,
            "deathmatch": self.report_deathmatch(),
            "rounds": self.report_rounds(),
            "rhythm": self.song_report(),
            "seconds_played": tenth(self.match_time as f32),
            "player": {
                "at": round(p.pos), "metres_a_second": tenth(dot(p.vel, p.vel).sqrt() / 100.0),
                "yaw": (self.yaw / DEGREES).round(), "pitch": (self.pitch / DEGREES).round(),
                "life": self.life.max(0.0).round(), "deaths": self.deaths,
            },
            "weapon": { "name": if self.hand == 2 { KNIFE } else { w.name() }, "skin": w.skin_color(), "bullets": w.bullets, "reserve": w.reserve },
            "score": { "shots": s.shots, "hits": s.hits, "headshots": s.head, "kills": s.kills },
            "bots": bots.collect::<Vec<_>>(),
            "troubles": troubles,
        })
    }

    /// The maps in a data folder, by name.
    pub fn maps_in(data: &Path) -> Vec<String> {
        let files = std::fs::read_dir(data).into_iter().flatten().flatten();
        let mut all: Vec<String> = files
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e == "map"))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
            // the sky is only a backdrop
            .filter(|n| n != "Sky")
            .collect();
        all.sort();
        all
    }
}
