//! Going in and out of what is played in a map, and the sounds of its rounds.
use crate::app::{App, Play};
use crate::audio::Speaker;
use crate::deathmatch::Deathmatch;
use crate::maps::ways::Ways;
use crate::modes::game_mode::GameMode;
use crate::rounds::Rounds;
use crate::ui::game::art::HudSound;
use std::sync::Arc;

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
            self.take_ways(w);
        }
        self.ways.clone()
    }

    /// What is played now.
    pub fn plays(&self) -> Play {
        let d = self.fight.drill.as_ref();
        if d.is_some_and(|d| d.deathmatch().is_some()) {
            Play::Deathmatch
        } else if d.is_some_and(|d| d.rounds().is_some()) {
            Play::Rounds
        } else {
            Play::Free
        }
    }

    /// False: there is no room for it, and it goes on as it was.
    pub fn play(&mut self, what: Play) -> bool {
        match what {
            Play::Free => {
                if self.fight.drill.is_some() {
                    self.leave_drill();
                }
                true
            }
            Play::Deathmatch => self.play_deathmatch(),
            Play::Rounds => self.play_rounds(),
        }
    }

    /// The rules of the match change to those of what is open now: one of the modes, or the map as it was.
    pub(super) fn change_match(&mut self) {
        self.stop_round_sounds();
        let plays = self.plays();
        if plays != Play::Rounds {
            self.return_loadout();
        }
        let level = &mut self.level;
        let home = *self
            .drill_home
            .get_or_insert((level.start, level.start_yaw));
        (level.drill, self.drill_title) = match plays {
            Play::Free => (None, String::new()),
            Play::Deathmatch => (Some(Deathmatch::place()), "Deathmatch".into()),
            Play::Rounds => (Some(Rounds::place()), "Plant and defuse".into()),
        };
        (level.start, level.start_yaw) = home;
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

    pub fn leave_drill(&mut self) {
        self.fight.drill = None;
        self.change_match();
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
