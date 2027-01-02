//! What is drawn over the image while playing: crosshair, HUD of the game, bots' hitboxes and scoreboard.
use crate::app::{App, KNIFE};
use crate::bots::pose::Region;
use crate::math::{DEGREES, Vec3, clamp};
use crate::modes::game_mode::FULL_LIFE;
use crate::render::renderer::camera_matrix;
use crate::settings::keys::{Action, key_name};
use crate::skeleton::transform_point;
use crate::spike::SpikeState;
use crate::ui::crosshair::{Jump, is_round};
use crate::ui::crosshair_view::{Opens, draw_crosshair, draw_scope_dot};
use crate::ui::game::art::{Face, color};
use crate::ui::game::round::Outcome;
use crate::ui::game::top::{Board, Column, Role, Side, Top, Ultimate};
use crate::ui::game::{Item, WEAK};
use crate::ui::list::rgba;
use crate::weapons::stats::find_weapon;

fn percent(part: i32, all: i32) -> String {
    format!("{}%", if all != 0 { 100 * part / all } else { 0 })
}

fn column(title: &str, width: f32, values: Vec<String>) -> Column {
    Column {
        title: title.into(),
        width,
        values,
        weapon: String::new(),
    }
}

impl App {
    /// The key of an action, as it is shown.
    pub(super) fn key_of(&self, a: Action) -> i32 {
        let k = self.settings.keys.of(a);
        if k[0] != 0 { k[0] } else { k[1] }
    }

    pub(super) fn dress_weapons(&mut self) {
        let s = &self.settings;
        self.weapon.tracers = s.tracers > 0.0;
        let left = s.left_handed > 0.0;
        (self.weapon.left_handed, self.knife.left_handed) = (left, left);
        let info = find_weapon(self.weapon.name()).filter(|_| self.weapon.is_ready());
        self.weapon.no_scope_dot = info.is_some_and(|i| i.category == "Sniper Rifles");
    }

    fn weapon_in_hand(&self) -> bool {
        self.weapon.is_ready()
            && self.hand != 2
            && self.defuse.since.is_none()
            && !self.ability_in_hand()
    }

    pub(super) fn draw_hud(&mut self) {
        self.dress_weapons();
        let (w, h) = self.v.screen_size();
        let ready = self.hud.as_ref().is_some_and(|h| h.art.ready());
        if self.editor.is_some() {
            return self.hud_editor([w, h]);
        }
        if self.settings.show_crosshair > 0.0 && self.fight.bots.fallen.is_none() {
            self.hud_crosshair();
        }
        if let (true, Some(hud), Some(r)) = (
            self.settings.show_hud > 0.0,
            &mut self.hud,
            &mut self.fight.rhythm,
        ) {
            r.draw_hud(&mut hud.art.list, [w, h], self.dpi, self.time);
        }
        if let (true, Some(hud)) = (ready, &mut self.hud) {
            hud.begin([w, h], self.time);
        }
        if self.settings.show_hud <= 0.0 {
            if ready {
                self.hud_chat();
            }
            return;
        }
        if ready {
            let dark = self.darkness();
            if let (true, Some(h)) = (dark > 0.0, &mut self.hud) {
                let all = [h.art.width(), 1080.0];
                h.art.rect([0.0; 2], all, color(0.0, 0.0, 0.0, dark));
            }
            if self.fight.rhythm.is_none() {
                self.hud_game();
            }
            self.hud_top();
            if let Some(h) = &mut self.hud {
                h.draw_version(&self.options.version);
            }
            self.hud_chat();
            if self.keys.valid[Action::Scoreboard] {
                self.hud_board();
            }
        }
        if self.settings.bots_hitboxes > 0.0 && self.bots_active() {
            self.hud_hitboxes();
        }
        if ready && self.settings.show_info > 0.0 {
            self.hud_info();
        }
    }

    /// How narrow what is drawn on the screen has to be, to have the shape of the world when the window stretches it.
    fn squeeze(&self) -> f32 {
        let (w, h) = self.v.screen_size();
        w / h / self.v.aspect()
    }

    fn hud_crosshair(&mut self) {
        let squeeze = self.squeeze();
        let in_hand = self.weapon_in_hand();
        let Some(hud) = &mut self.hud else { return };
        let to = &mut hud.art.list;
        let (w, h) = self.v.screen_size();
        let profile = self.settings.crosshair();
        // as in camera_matrix
        let px = h * 0.5 / ((self.camera.fov_h * 0.008_726_646).tan() * 9.0 / 16.0);
        let pixels = |degrees: f32| (degrees * DEGREES).tan() * px;
        let mut center = [w / 2.0, h / 2.0];
        if !in_hand {
            let still = Opens {
                shot: 0.0,
                movement: 0.0,
                minimum: 0.0,
            };
            draw_crosshair(to, profile.layer_for(false), center, still, 1.0, false);
            return;
        }
        let weapon = &self.weapon;
        let aiming = weapon.aiming() > 0.5;
        let e = weapon.aim_error();
        if weapon.has_scope() && aiming {
            let l = &profile.scope;
            // The game's dot material (Sniper_Dot_MAT) is off with any spread at all: it only shows when the shot goes dead straight.
            let straight = e.shot + e.movement < 1e-3;
            if weapon.scope() && weapon.no_scope_dot && l.point && l.size > 0.0 && straight {
                draw_scope_dot(to, l, center, h);
            }
            return;
        }
        let name = weapon.name();
        let q = weapon.beyond_camera();
        center[0] += pixels(q.lateral) * squeeze;
        center[1] -= pixels(q.vertical);
        let shot = Jump::of(name).openness(e.shot, e.since_shot, e.fire_rate);
        let opens = Opens {
            shot: pixels(shot),
            movement: pixels(e.movement),
            minimum: pixels(e.minimum),
        };
        let top = if profile.fade_on_shot {
            weapon.crosshair_opacity()
        } else {
            1.0
        };
        let round = is_round(name) && !profile.primary_for_all;
        draw_crosshair(to, profile.layer_for(aiming), center, opens, top, round);
    }

    pub(super) fn name_of(&self, file: &str) -> String {
        let a = self.agents.iter().find(|a| a.file == file);
        if let Some(a) = a {
            return a.name.clone();
        }
        // a file of our own crew, which has no hands to choose from
        let mut all = file.chars();
        let first = all.next().into_iter().flat_map(char::to_uppercase);
        first.chain(all).collect()
    }

    pub(super) fn life_and_armor(&self) -> (f32, f32) {
        // armor absorbs 66% of the damage until its 50 points run out
        let suffered = FULL_LIFE - self.life.max(0.0);
        let absorbed = (suffered * 0.66).min(50.0);
        (100.0 - (suffered - absorbed), 50.0 - absorbed)
    }

    /// Where nobody is hurt, the life stays full.
    fn hud_game(&mut self) {
        let eye = self.camera.eye;
        let (health, armor) = self.life_and_armor();
        let high = (self.camera.fov_h * 0.008_726_646).tan() * 9.0 / 16.0;
        let fov = 2.0 / DEGREES * (high * self.v.aspect()).atan();
        let shows_ammo =
            self.alive && self.weapon_in_hand() && !self.mode.endless_magazine(&self.settings);
        if let Some(h) = &mut self.hud {
            h.draw_damage(eye, self.yaw);
            h.draw_weak(self.alive && health < WEAK);
            if self.alive {
                h.draw_danger(eye, self.yaw, fov);
                h.draw_life(health, armor, 50.0);
            }
            if shows_ammo {
                let w = &self.weapon;
                let all = w.num().magazine;
                h.draw_ammo(w.name(), w.bullets, all, w.reserve, w.reloading());
            }
        }
        if self.alive {
            self.hud_abilities();
        }
        if self.inventory.is_none() {
            self.inventory = Some(self.items());
        }
        if let (Some(h), Some(i)) = (&mut self.hud, &self.inventory) {
            h.draw_inventory(i, self.hand as i32);
        }
        if !self.parts.states().is_empty() {
            self.hud_use();
        }
        self.hud_spike();
        if let Some(h) = &mut self.hud {
            h.draw_kills();
        }
    }

    fn items(&mut self) -> [Item; 3] {
        let keys = [Action::Primary, Action::Secondary, Action::Melee];
        std::array::from_fn(|k| {
            let weapon = if k < 2 {
                self.loadout[k].clone()
            } else {
                KNIFE.to_string()
            };
            let color = self.worn(&weapon);
            let skin = self.find_skin(&weapon, &color);
            Item {
                title: if k < 2 {
                    weapon.to_ascii_uppercase()
                } else {
                    "MELEE".into()
                },
                skin: skin.map_or(String::new(), |s| s.name.to_ascii_uppercase()),
                key: key_name(self.key_of(keys[k])),
                weapon,
            }
        })
    }

    fn hud_hitboxes(&mut self) {
        let (w, h) = self.v.screen_size();
        let narrow = self.squeeze();
        let m = camera_matrix(&self.camera, self.v.aspect());
        let scale = h * 0.5 / ((self.camera.fov_h * 0.008_726_646).tan() * 9.0 / 16.0);
        let Some(hud) = &mut self.hud else { return };
        let to = &mut hud.art.list;
        let on_screen = |p: Vec3| {
            let of =
                |k: usize| m[k * 4] * p.x + m[k * 4 + 1] * p.y + m[k * 4 + 2] * p.z + m[k * 4 + 3];
            let d = of(3);
            let at = [(1.0 + of(0) / d) * w / 2.0, (1.0 - of(1) / d) * h / 2.0];
            (d >= 10.0).then_some((at, d))
        };
        let bots = &self.fight.bots;
        for b in bots.list.iter().filter(|b| b.alive) {
            let o = bots.bones(b, self.fight.alpha);
            for c in &bots.skeleton().boxes {
                let (Some((p, w1)), Some((q, w2))) = (
                    on_screen(transform_point(c.a, &o[c.bone])),
                    on_screen(transform_point(c.b, &o[c.bone])),
                ) else {
                    continue;
                };
                let color = match c.region {
                    Region::Head => rgba(255, 70, 70, 255),
                    Region::Leg => rgba(90, 170, 255, 255),
                    Region::Body => rgba(255, 220, 70, 255),
                };
                let (r1, r2) = (c.radius * scale / w1, c.radius * scale / w2);
                to.ellipse(p, [r1 * narrow, r1], color, 24, 1.0);
                to.ellipse(q, [r2 * narrow, r2], color, 24, 1.0);
                let (dx, dy) = ((q[0] - p[0]) / narrow, q[1] - p[1]);
                let n = (dx * dx + dy * dy).sqrt();
                if n > 1.0 {
                    for s in [-1.0, 1.0] {
                        let beside = |at: [f32; 2], r: f32| {
                            [at[0] - dy / n * r * s * narrow, at[1] + dx / n * r * s]
                        };
                        to.line(beside(p, r1), beside(q, r2), color, 1.0);
                    }
                }
            }
        }
    }

    /// The score of each mode: kills against deaths, or kills against who got to the center.
    fn hud_top(&mut self) {
        if self.deathmatch().is_some() {
            return self.hud_deathmatch();
        }
        let drill = self.fight.drill.as_ref();
        let waits = drill.map_or(0.0, |d| d.wait());
        let mut top = Top {
            mine: Side {
                score: drill.map_or(self.fight.score.kills, |d| d.number()),
                alive: if self.alive {
                    vec![self.agent.clone()]
                } else {
                    Vec::new()
                },
            },
            theirs: Side {
                score: self.deaths,
                alive: Vec::new(),
            },
            life: self.life_and_armor().0 / 100.0,
            clock: if waits > 0.0 {
                f64::from(waits.ceil())
            } else {
                self.match_time
            },
            spike: false,
            role: Role::None,
            ultimate: Ultimate::None,
            now: self.time,
        };
        if self.uses_abilities()
            && self.alive
            && let Some(a) = &self.abilities
        {
            let u = a.kit().ultimate;
            if u.active {
                top.ultimate = Ultimate::Active;
            } else if u.now >= u.most {
                top.ultimate = Ultimate::Ready;
            }
        }
        if let (true, Some(l)) = (self.bots_active(), &self.fight.look) {
            let living = self.fight.bots.list.iter().filter(|b| b.alive);
            let faces = living.filter_map(|b| l.agents.at(b.agent));
            top.theirs.alive = faces.map(|a| a.file.clone()).collect();
        }
        if let Some(s) = self.fight.rhythm.as_ref().map(|r| r.standing()) {
            (top.mine.score, top.theirs.score) = (s.combo, s.misses);
            top.clock = s.left.ceil();
        }
        if let Some(d) = drill {
            if let Some(score) = d.score() {
                (top.mine.score, top.theirs.score) = score;
            }
            if let (Some(left), true) = (d.clock(), waits <= 0.0) {
                top.clock = f64::from(left.ceil());
            }
        }
        // the free game of a map starts where the defenders do
        top.role = match drill {
            Some(d) if d.attacks() => Role::Attacker,
            Some(_) => Role::Defender,
            None if self.level.map.is_some() && !self.level.is_backdrop => Role::Defender,
            None => Role::None,
        };
        let news = drill.map(|d| d.news()).filter(|n| !n.text.is_empty());
        top.spike = self
            .spike_here()
            .is_some_and(|s| s.state() == SpikeState::Planted)
            && waits <= 0.0;
        let Some(h) = &mut self.hud else { return };
        h.draw_top(&top);
        if let Some(n) = news {
            h.draw_outcome(&Outcome {
                title: n.text,
                detail: n.with,
                good: n.good,
                since: n.since,
                left: n.left,
            });
        }
    }

    fn hud_board(&mut self) {
        if self.deathmatch().is_some() {
            return self.board_deathmatch();
        }
        let s = &self.fight.score;
        let text = |n: i32| vec![n.to_string()];
        let mut board = Board {
            face: self.agent.clone(),
            name: self.name_of(&self.agent),
            place: if self.level.name.is_empty() {
                String::new()
            } else {
                format!("[ {} ]", self.level.name)
            },
            alive: self.alive,
            me: true,
            columns: Vec::new(),
        };
        if let Some(r) = self.fight.rhythm.as_ref().map(|r| r.standing()) {
            let accuracy = format!("{:.1}%", r.accuracy * 100.0);
            if !r.title.is_empty() {
                board.place = r.title;
            }
            board.columns = vec![
                column("SCORE", 0.0, text(r.score)),
                column("ACCURACY", 0.0, vec![accuracy]),
                column("COMBO", 0.0, text(r.combo)),
                column("BEST", 0.0, text(r.best_combo)),
                column("PERFECT", 0.0, text(r.perfects)),
                column("OK", 0.0, text(r.oks)),
                column("MISS", 0.0, text(r.misses)),
            ];
        } else if let Some(d) = &self.fight.drill {
            board.place.clone_from(&self.drill_title);
            board.columns = vec![
                column("KILLS", 0.0, text(s.kills)),
                column("DEATHS", 0.0, text(self.deaths)),
                column("ACCURACY", 0.0, vec![percent(s.hits, s.shots)]),
                column("HS %", 0.0, vec![percent(s.head, s.hits)]),
            ];
            let own = d.columns().into_iter();
            (board.columns).extend(own.map(|(name, value)| column(name, 0.0, vec![value])));
        } else {
            let points = self.abilities.as_ref().map(|a| a.kit().ultimate);
            let points = points.map_or("0 / 7".into(), |u| format!("{} / {}", u.now, u.most));
            let best = usize::from(self.loadout[0].is_empty());
            // nobody plays from afar: the ping never changes
            board.columns = vec![
                column("ULTIMATE", 144.0, vec![points]),
                column(
                    "KDA",
                    144.0,
                    vec![s.kills.to_string(), self.deaths.to_string(), "0".into()],
                ),
                Column {
                    weapon: self.loadout[best].clone(),
                    ..column("LOADOUT", 180.0, Vec::new())
                },
                column("PING", 66.0, text(0)),
            ];
        }
        let each = Board::COLUMNS / board.columns.len() as f32;
        for c in board.columns.iter_mut().filter(|c| c.width == 0.0) {
            c.width = each;
        }
        if let Some(h) = &mut self.hud {
            h.draw_board(std::slice::from_ref(&board));
        }
    }

    fn hud_info(&mut self) {
        let whole = |v: f32| (v.round() as i32).to_string();
        let ms = |v: f64| format!("{v:.1}ms");
        let c = &self.clock;
        let mut stats = vec![
            ("Client FPS", whole(c.average_fps)),
            ("1% Low", whole(c.worst_fps)),
            ("CPU (Game) Time", ms(c.cost.0)),
            ("CPU (Render) Time", ms(c.cost.1)),
        ];
        if self.gpu_ms > 0.0 {
            stats.push(("GPU Render Time", ms(self.gpu_ms)));
        }
        if self.memory_mb > 0.0 {
            stats.push(("Used Physical Memory", whole(self.memory_mb) + "MB"));
        }
        stats.push(("Speed", whole(self.player.horizontal_speed())));
        if let Some(h) = &mut self.hud {
            h.draw_stats(&stats);
        }
    }

    /// The weapon of a place, for whoever shows it.
    pub fn loadout(&self) -> (&[String; 2], usize) {
        (&self.loadout, self.hand)
    }

    /// Life and armor together, from 0 to 1.
    pub fn life_part(&self) -> f32 {
        clamp(self.life / FULL_LIFE, 0.0, 1.0)
    }

    /// What is still being read from the installed game, in words.
    pub(super) fn reading_line(&self) -> String {
        let r = &self.reads;
        let what = [
            (&r.hud, "interface"),
            (&r.knife, "knife"),
            (&r.hands, "hands"),
            (&r.agents, "agents"),
            (&r.impacts, "bullet marks"),
            (&r.surfaces, "steps"),
            (&r.voices, "voices"),
            (&r.banners, "kill banners"),
            (&r.stats, "weapon numbers"),
            (&r.sky, "sky"),
        ];
        let all = what.iter().filter(|w| w.0.reading).map(|w| w.1);
        let all: Vec<_> = all.collect();
        if all.is_empty() {
            return String::new();
        }
        format!("Still reading from your VALORANT: {}", all.join(", "))
    }

    /// In a corner, when there is no chat to say it.
    pub(super) fn draw_reading(&mut self) {
        let line = self.reading_line();
        let Some(h) = self.hud.as_mut().filter(|_| !line.is_empty()) else {
            return;
        };
        let u = self.v.screen_size().1 / 1080.0;
        let (font, size) = (h.art.font(Face::Regular), 22.0 * u);
        let at = [24.0 * u, 1056.0 * u - size / 2.0];
        let shadow = (size * 0.04).max(1.0);
        let list = &mut h.art.list;
        let under = at.map(|v| v + shadow);
        list.text(font, size, under, rgba(0, 0, 0, 191), &line);
        list.text(font, size, at, rgba(236, 230, 255, 255), &line);
    }
}
