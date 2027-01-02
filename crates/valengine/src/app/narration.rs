//! The narration: tells the rules what happened and plays the lines they answer.
use crate::app::App;
use crate::audio::narrator::{self, ANNOUNCER};
use crate::bots::Hit;
use crate::bots::pose::Region;
use crate::math::{length, up};
use crate::spike::SpikeState;

/// Seconds of match after which the line of the start makes no sense anymore.
const TOO_LATE: f64 = 3.0;

impl App {
    pub(super) fn narrates(&self) -> bool {
        self.has_sound && self.settings.narration > 0.0 && self.level.screen.is_none()
    }

    /// The files are read from the game once, the voice of the agent in use first.
    pub(super) fn poll_voices(&mut self) {
        // the skins speak through it even with the narration off
        self.fight.narrator.update(self.time);
        if !self.has_weapons || self.agents.is_empty() || !self.narrates() {
            return;
        }
        self.fight.narrator.use_agent(&self.agent);
        if std::mem::replace(&mut self.voices_asked, true) {
            return;
        }
        let folder = self.options.data.join("voices");
        let lacks = |who: &str| {
            let file = narrator::file_of(&folder, who);
            !super::is_current(&file, narrator::VERSION)
        };
        if lacks(ANNOUNCER) || self.agents.iter().any(|a| lacks(&a.file)) {
            let (data, agent) = (self.data_text(), self.agent.clone());
            self.reads.voices.start(&["voices", &data, &agent]);
        }
    }

    pub(super) fn narrate(&mut self) {
        let narrates = self.narrates();
        let did = std::mem::replace(&mut self.narrated, narrates);
        if !narrates {
            if did {
                self.fight.narrator.silence(&mut self.sound);
            }
            self.waits_to_start = false;
            return;
        }
        if self.deathmatch().is_some() {
            return self.narrate_deathmatch();
        }
        if self.rounds().is_some() {
            return;
        }
        if self.fight.waits() {
            self.waits_to_start = true;
            return;
        }
        if !self.bots_active() {
            return;
        }
        let drill = self.fight.drill.as_ref();
        let left = drill.map_or(-1, |d| d.remaining());
        let clock = drill.and_then(|d| d.clock());
        let ahead = drill.and_then(|d| d.score()).map_or(0, |s| s.0 - s.1);
        let spike = self.spike_here().map(|s| (s.ours(), s.state()));
        if self.match_time > TOO_LATE && left < 0 {
            self.waits_to_start = false;
        }
        if self.waits_to_start && self.fight.narrator.ready() {
            self.waits_to_start = false;
            self.told_win = false;
            let lines = match spike {
                Some((ours, _)) => self.narration.planted(ours),
                None => self.narration.start(false, ahead),
            };
            self.fight.narrator.say(&mut self.sound, &lines);
        }
        if let Some((ours, state)) = spike {
            let won = if ours {
                SpikeState::Exploded
            } else {
                SpikeState::Defused
            };
            if state == won
                && !std::mem::replace(&mut self.told_win, true)
                && self.fight.bots.fallen.is_none()
            {
                let lines = self.narration.won_by_spike(!ours, left);
                self.fight.narrator.say(&mut self.sound, &lines);
            }
            // whoever the explosion kills is no news
            if state == SpikeState::Exploded {
                return self.fight.narrator.say(&mut self.sound, &[]);
            }
        }
        let lines = self.narration.step(self.dt, left, clock);
        self.fight.narrator.say(&mut self.sound, &lines);
    }

    /// `later`: the ones the same bullet killed and that will be told after this one.
    pub(super) fn narrate_kill(&mut self, hit: &Hit, knifed: bool, later: i32) {
        if !self.narrates() {
            return;
        }
        let body = self
            .fight
            .look
            .as_ref()
            .and_then(|l| l.agents.at(hit.agent));
        let victim = body.map_or(String::new(), |b| b.file.clone());
        let ear = self.player.pos + up(self.player.eye);
        let who = usize::try_from(hit.who).ok();
        if let Some(b) = who.and_then(|w| self.fight.bots.list.get(w)) {
            let at = b.j.pos;
            let (dist, side) = (length(at - ear), self.side_of(at, ear));
            (self.fight.narrator).death_of(&mut self.sound, &victim, dist, side);
        }
        let left = self.fight.drill.as_ref().map_or(-1, |d| d.remaining());
        let mut facts = self.kill_facts(victim, hit.region == Region::Head, knifed);
        facts.left = if left < 0 { -1 } else { left + later };
        // with their spike on the ground the round is won by defusing it, dead or alive
        facts.wins = self.spike_here().is_none_or(|s| s.ours());
        let lines = self.narration.kill(&facts);
        self.fight.narrator.say(&mut self.sound, &lines);
    }
}
