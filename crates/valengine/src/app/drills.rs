//! Going in and out of a drill of a map, and the sounds of its rounds.
use crate::app::App;
use crate::audio::Speaker;
use crate::drills::Drill;
use crate::drills::attack::AttackDrill;
use crate::drills::defense::DefenseDrill;
use crate::drills::plan::DrillPlan;
use crate::maps::ways::Ways;
use crate::math::up;
use crate::modes::game_mode::GameMode;
use crate::player::movement::Player;
use crate::ui::game::art::HudSound;
use std::path::Path;
use std::sync::Arc;

impl App {
    /// Only in a map of the game.
    pub fn takes_drills(&self) -> bool {
        self.level.map.is_some()
            && !self.level.is_backdrop
            && !self.level.is_skins_range
            && self.level.screen.is_none()
    }

    fn wait_for_ways(&mut self) -> Option<Arc<Ways>> {
        if let Some(w) = self.ways_loading.take(true) {
            self.ways = Some(Arc::new(w));
        }
        self.ways.clone()
    }

    /// The rules of the match change to those of what is open now: a drill, or the map as it was.
    fn change_match(&mut self, plan: Option<&DrillPlan>) {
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
            level.drill = None;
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
        self.fight.bots.rules = self.mode.bot_rules(&self.settings, true);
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
        self.fight.drill = Some(drill);
        self.change_match(Some(&plan));
        self.chat_drill();
        (self.ui.menu_open, self.ui.shop_open) = (false, false);
    }

    pub fn leave_drill(&mut self) {
        self.menus.drill_file.clear();
        self.fight.drill = None;
        self.change_match(None);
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
