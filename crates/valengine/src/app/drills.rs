//! Going in and out of a drill of a map, and the sounds of its rounds.
use crate::app::App;
use crate::app::editor::{DrillEditor, Flight, FlyKeys};
use crate::audio::Speaker;
use crate::deathmatch::Deathmatch;
use crate::drills::Drill;
use crate::drills::attack::AttackDrill;
use crate::drills::defense::DefenseDrill;
use crate::drills::plan::DrillPlan;
use crate::maps::ways::Ways;
use crate::math::{DEGREES, remainder, up};
use crate::modes::game_mode::GameMode;
use crate::player::movement::{Player, STEP};
use crate::settings::keys::Action;
use crate::ui::crosshair::degrees_per_count;
use crate::ui::game::art::HudSound;
use std::path::Path;
use std::sync::Arc;

const TURN: f32 = 6.283_185_5;

impl App {
    /// Only in a map of the game.
    pub fn takes_drills(&self) -> bool {
        self.level.map.is_some()
            && !self.level.is_backdrop
            && !self.level.is_skins_range
            && self.level.screen.is_none()
    }

    pub(super) fn wait_for_ways(&mut self) -> Option<Arc<Ways>> {
        if let Some(w) = self.ways_loading.take(true) {
            self.ways = Some(Arc::new(w));
        }
        self.ways.clone()
    }

    /// The rules of the match change to those of what is open now: a drill, or the map as it was.
    pub(super) fn change_match(&mut self, plan: Option<&DrillPlan>) {
        self.stop_round_sounds();
        let level = &mut self.level;
        let home = *self
            .drill_home
            .get_or_insert((level.start, level.start_yaw));
        if let Some(p) = plan {
            level.drill = Some(if p.defense {
                DefenseDrill::place(p)
            } else {
                AttackDrill::place(p)
            });
            level.start = Player {
                pos: p.start + up(1.0),
                ..Default::default()
            };
            level.start_yaw = p.yaw;
            self.drill_title = p.full_title();
        } else {
            let free = self
                .fight
                .drill
                .as_ref()
                .is_some_and(|d| d.deathmatch().is_some());
            level.drill = free.then(Deathmatch::place);
            if free {
                self.drill_title = "Deathmatch".into();
            }
            (level.start, level.start_yaw) = home;
        }
        self.mode = GameMode::of(&self.level);
        self.tell_match(|m| m.last = false);
        self.drill_streak = 0;
        self.step_time = 0.0;
        self.back_to_start();
        self.restart_bots();
        if self.weapon.is_ready() {
            self.weapon.reset();
        }
        self.clear_kills();
        self.fight.bots.rules = self.bot_rules(true);
    }

    pub fn play_drill(&mut self, file: &Path) -> bool {
        let Some(plan) = DrillPlan::load(file) else {
            return false;
        };
        self.menus.drill_file = file.into();
        self.play_plan(plan);
        true
    }

    pub fn play_plan(&mut self, plan: DrillPlan) {
        let ways = self.wait_for_ways();
        let world = self.level.world();
        let drill: Box<dyn Drill> = if plan.defense {
            Box::new(DefenseDrill::new(plan.clone(), world, ways))
        } else {
            Box::new(AttackDrill::new(plan.clone(), world, ways))
        };
        self.editor = None;
        self.fight.drill = Some(drill);
        self.change_match(Some(&plan));
        self.chat_drill();
        (self.ui.menu_open, self.ui.shop_open) = (false, false);
    }

    pub fn leave_drill(&mut self) {
        self.menus.drill_file.clear();
        self.editor = None;
        self.fight.drill = None;
        self.change_match(None);
    }

    /// Opens it in the editor, which stays where the player was looking from.
    pub fn edit_drill(&mut self, file: &Path) -> bool {
        let Some(plan) = DrillPlan::load(file) else {
            return false;
        };
        let (eye, yaw, pitch) = (self.camera.eye, self.yaw, self.pitch);
        self.menus.drill_file = file.into();
        self.fight.drill = None;
        let editor = DrillEditor::new(
            plan.clone(),
            file.into(),
            eye,
            self.passages.portals.all.clone(),
        );
        self.editor = Some(Box::new(editor));
        self.change_match(Some(&plan));
        (self.yaw, self.pitch) = (yaw, pitch);
        (self.ui.menu_open, self.ui.shop_open) = (false, false);
        true
    }

    /// The keys of the drills made here: from playing one to changing it and back.
    pub(super) fn drill_keys(&mut self) {
        const F6: usize = 0x75;
        let down = self.keys.pressed[F6];
        let changes = down && !std::mem::replace(&mut self.editor_key, down);
        self.editor_key = down;
        let file = self.menus.drill_file.clone();
        if file.as_os_str().is_empty() || self.ui.shop_open {
            return;
        }
        if self.editor.is_some() && (changes || self.keys.clicked[Action::Restart]) {
            self.play_drill(&file);
        } else if self.editor.is_none() && changes {
            self.edit_drill(&file);
        }
    }

    pub(super) fn editor_frame(&mut self, playing: bool) {
        let Some(e) = &mut self.editor else { return };
        if !playing {
            return e.release();
        }
        let g = degrees_per_count(self.settings.sens, 1.0, 1.0) * DEGREES;
        let (k, [x, y]) = (&self.keys, self.keys.mouse);
        self.yaw = remainder(self.yaw + x as f32 * g, TURN);
        self.pitch = (self.pitch - y as f32 * g).clamp(-1.553, 1.553);
        let pair = |a, b| f32::from(i8::from(k.valid[a]) - i8::from(k.valid[b]));
        let flight = Flight {
            dt: self.dt,
            yaw: self.yaw,
            pitch: self.pitch,
            forward: pair(Action::Forward, Action::Back),
            side: pair(Action::Right, Action::Left),
            up: pair(Action::Jump, Action::Crouch),
            fast: k.valid[Action::Walk],
            down: &k.pressed,
        };
        if let (None, Some(v)) = (&e.sites, &self.spike_view) {
            e.sites = Some(v.look.sites(&e.plan.map));
        }
        let world = self.level.world();
        e.update(&flight, world);
        self.fight.bots.rules = e.rehearsal.rules();
        // nobody sees who flies: for the bots the player is under the floor
        let nobody = Player {
            pos: e.plan.start - up(2000.0),
            ..Default::default()
        };
        let active = self.bots_active();
        self.step_time += f64::from(self.dt);
        while self.step_time >= f64::from(STEP) {
            self.step_time -= f64::from(STEP);
            if let (true, Some(e)) = (active, &mut self.editor) {
                let (world, pilot) = (self.level.world(), &mut e.rehearsal);
                (self.fight.bots).step(world, &nobody, &self.movement, STEP, Some(pilot), None);
            }
        }
        self.fight.bots.shots.clear();
        if let Some(e) = &self.editor {
            self.hear_steps(e.eye);
        }
    }

    pub(super) fn hud_editor(&mut self, screen: [f32; 2]) {
        let keys = FlyKeys {
            play: self.key_of(Action::Restart),
            fast: self.key_of(Action::Walk),
            up: self.key_of(Action::Jump),
            down: self.key_of(Action::Crouch),
        };
        let time = self.menus.kit.as_ref().map_or(0.0, |k| k.desk.time) + self.clock.gap;
        if let (Some(e), Some(hud)) = (&self.editor, &mut self.hud)
            && hud.art.ready()
        {
            hud.begin(screen, self.time);
            e.draw(hud, &self.camera, self.v.aspect(), keys, time as f32);
        }
    }

    /// The music of the end of a round. It goes on into the next one, unless the player started that one right away.
    pub(super) fn round_sounds(&mut self) {
        let Some(d) = &self.fight.drill else { return };
        let news = d.news();
        let ended = !news.text.is_empty();
        if std::mem::replace(&mut self.round_ended, ended) || !ended {
            return;
        }
        let which = if news.good {
            HudSound::RoundWon
        } else {
            HudSound::RoundLost
        };
        if let Some(e) = self.hud.as_ref().and_then(|h| h.art.sound(which)) {
            self.sound.play(e, 0.0, false);
        }
    }

    pub(super) fn stop_round_sounds(&mut self) {
        self.round_ended = false;
        let Some(h) = &self.hud else { return };
        for which in [HudSound::RoundWon, HudSound::RoundLost] {
            if let Some(e) = h.art.sound(which) {
                self.sound.stop(e);
            }
        }
    }
}
