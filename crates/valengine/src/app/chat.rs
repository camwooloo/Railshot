//! What goes into the chat: what is being read from the game, how each match went, and what failed. Each thing is told once, when it
//! changes, whatever the mode.
use crate::app::App;
use crate::audio::Speaker;
use crate::bots::BotShot;
use crate::bots::pose::Region;
use crate::modes::ranks::RANKS;
use crate::modes::scoreboard::Scoreboard;
use crate::settings::keys::{Action, key_name};
use crate::ui::chat_log::{Channel, ChatLog};
use crate::ui::game::art::HudSound;
use crate::weapons::skins::screen_log_line;
use std::collections::BTreeMap;

/// Seconds: a stop one feels.
const LONG_FRAME: f64 = 0.05;
/// Seconds between two lines about it.
const BETWEEN_STOPS: f64 = 10.0;
/// Seconds, as in ThreadedChatMessageDisplayBoxV2.
const TICK_AGAIN: f64 = 10.0;
const TICK_FIRST: f64 = 3.0;

#[derive(Default)]
struct Told {
    /// Of the chat.
    line: Option<i32>,
    since: f64,
    name: String,
    at: f64,
}

/// The chat. What was already told is kept, to tell only what changes.
pub(super) struct Chat {
    pub log: ChatLog,
    pub open: bool,
    jobs: BTreeMap<&'static str, Told>,
    errors: BTreeMap<&'static str, String>,
    /// The last line that was heard.
    heard: i32,
    /// When the round began.
    board: Scoreboard,
    at: f64,
    waits: bool,
    news: String,
    tick: f64,
    calm: f64,
    stopped: f64,
    skin_failed: f64,
    song_ended: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            log: ChatLog::default(),
            open: false,
            jobs: BTreeMap::new(),
            errors: BTreeMap::new(),
            heard: 0,
            board: Scoreboard::default(),
            at: 0.0,
            waits: false,
            news: String::new(),
            tick: -99.0,
            calm: 0.0,
            stopped: -99.0,
            skin_failed: -99.0,
            song_ended: false,
        }
    }
}

fn minutes(seconds: f64) -> String {
    let s = seconds as i32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn percent(part: i32, all: i32) -> i32 {
    if all != 0 { 100 * part / all } else { 0 }
}

impl App {
    pub(super) fn say(&mut self, channel: Channel, text: &str) {
        self.chat.log.say(channel, text, self.time, false);
    }

    pub(super) fn start_chat(&mut self) {
        if self.options.keeps {
            self.chat.log.keep_in(&self.options.data.join("chat.log"));
        }
        let line = format!("{} on {}", self.options.version, self.level.name);
        self.say(Channel::System, &line);
    }

    pub(super) fn chat_drill(&mut self) {
        const AMMO: [&str; 3] = [
            "endless magazine",
            "endless ammo, with reloading",
            "ammo as in a match",
        ];
        let rank = RANKS[(self.settings.bots_rank as usize).min(RANKS.len() - 1)].name;
        let ammo = AMMO[(self.settings.drill_ammo as usize).min(2)];
        let line = format!("{}, {rank} bots, {ammo}", self.drill_title);
        self.say(Channel::Match, &line);
    }

    /// The numbers since the round, or the match, began.
    fn chat_numbers(&self, seconds: f64) -> String {
        let (s, b) = (&self.fight.score, &self.chat.board);
        let (kills, hits) = (s.kills - b.kills, s.hits - b.hits);
        format!(
            "{kills} {}, {}% accuracy, {}% HS, {}",
            if kills == 1 { "kill" } else { "kills" },
            percent(hits, s.shots - b.shots),
            percent(s.head - b.head, hits),
            minutes(seconds)
        )
    }

    /// Before the numbers go back to zero, and when the game closes.
    pub(super) fn chat_match(&mut self) {
        let c = &mut self.chat;
        (c.board, c.at, c.waits) = Default::default();
        c.news.clear();
        let s = &self.fight.score;
        if self.fight.rhythm.is_some() || s.shots == 0 && s.kills == 0 {
            return;
        }
        let mut line = format!("Match over: {}", self.chat_numbers(self.match_time));
        if self.deaths > 0 {
            let what = if self.deaths == 1 { "death" } else { "deaths" };
            line += &format!(", {} {what}", self.deaths);
        }
        self.say(Channel::Match, &line);
    }

    pub(super) fn chat_death(&mut self, b: &BotShot) {
        let at = match b.region {
            Region::Head => "head",
            Region::Leg => "legs",
            Region::Body => "body",
        };
        let line = format!(
            "Killed by {} with the {}: {} to the {at}, {}m",
            self.fighter(b.agent).name,
            b.gun.name(),
            b.damage.round() as i32,
            (b.dist / 100.0).round() as i32
        );
        self.say(Channel::Match, &line);
    }

    pub(super) fn update_chat(&mut self) {
        self.chat_readers();
        self.chat_errors();
        self.chat_rounds();
        let last = self.chat.log.last();
        let tick = (self.hud.as_ref()).and_then(|h| h.art.sound(HudSound::ChatTick).cloned());
        if let Some(tick) = tick.filter(|_| self.has_sound && last != self.chat.heard) {
            if (self.chat.open || self.chat_popups())
                && self.elapsed() > TICK_FIRST
                && self.time - self.chat.tick > TICK_AGAIN
            {
                self.sound.play(&tick, 0.0, false);
                self.chat.tick = self.time;
            }
            self.chat.heard = last;
        }
    }

    /// One line for each reading, from its start to how it ended.
    fn chat_readers(&mut self) {
        let r = &self.reads;
        let skin = if self.request.skin_name.is_empty() {
            format!("the {}", self.request.weapon)
        } else {
            format!("{} ({})", self.request.skin_name, self.request.weapon)
        };
        let all = [
            ("hud", &r.hud, "the interface"),
            ("knife", &r.knife, "the knife"),
            ("hands", &r.hands, "the hands"),
            ("agents", &r.agents, "the agents"),
            ("impacts", &r.impacts, "the bullet marks"),
            ("surfaces", &r.surfaces, "the steps"),
            ("voices", &r.voices, "the voices"),
            ("banners", &r.banners, "the kill banners"),
            ("stats", &r.stats, "the weapon numbers"),
            ("sky", &r.sky, "the sky"),
            ("spike", &r.spike, "the charge"),
            ("abilities", &r.abilities, "the abilities"),
            ("skin", &r.skin, &skin),
        ];
        let time = self.time;
        let log = &mut self.chat.log;
        for (what, job, name) in all {
            if !job.reading && !self.chat.jobs.contains_key(what) {
                continue;
            }
            let j = self.chat.jobs.entry(what).or_default();
            match j.line {
                None => {
                    let text = format!("Reading {name} from your VALORANT");
                    *j = Told {
                        line: Some(log.say(Channel::System, &text, time, true)),
                        since: time,
                        name: name.into(),
                        at: time,
                    };
                }
                Some(line) if job.reading => {
                    if time - j.at <= 0.5 {
                        continue;
                    }
                    j.at = time;
                    let said = job.reader.log().iter().rev();
                    if let Some(l) = said.filter_map(|l| screen_log_line(l)).next() {
                        let l = l.split_once("] ").map_or(&*l, |l| l.1);
                        let l = l.split_once(": ").map_or(l, |l| l.0);
                        let text = format!("Reading {}: {l}", j.name);
                        log.change(line, Channel::System, &text, time, true);
                    }
                }
                Some(line) => {
                    let good = job.reader.result() == crate::weapons::skins::Reading::Done;
                    let (channel, text) = if good {
                        let took = minutes(time - j.since);
                        (Channel::System, format!("Ready: {}, in {took}", j.name))
                    } else {
                        let mut why = job.reader.failure();
                        if why.is_empty() {
                            why = "it stopped".into();
                        }
                        (Channel::Error, format!("Could not read {}: {why}", j.name))
                    };
                    log.change(line, channel, &text, time, false);
                    if !good && what == "skin" {
                        self.chat.skin_failed = time;
                    }
                    self.chat.jobs.remove(what);
                }
            }
        }
    }

    fn chat_errors(&mut self) {
        let e = &self.errors;
        let all = [
            ("Weapon", &e.weapon),
            ("Bots", &e.bots),
            ("Bullet marks", &e.impacts),
            ("Kill banner", &e.banner),
            ("Interface", &e.hud),
            ("Spike", &e.spike),
            ("Abilities", &e.abilities),
            ("Map", &e.map),
        ];
        let c = &mut self.chat;
        for (name, error) in all {
            let before = c.errors.entry(name).or_default();
            if before != error {
                before.clone_from(error);
                if !error.is_empty() {
                    let text = format!("{name}: {error}");
                    c.log.say(Channel::Error, &text, self.time, false);
                }
            }
        }
        // the notices of the weapons window; how a reading ended was already said
        let before = c.errors.entry("notice").or_default();
        if *before != self.notice {
            before.clone_from(&self.notice);
            let n = &self.notice;
            if n.starts_with("The read failed") {
                if self.time != c.skin_failed {
                    let text = format!("The read failed: {}", self.reads.skin.reader.failure());
                    c.log.say(Channel::Error, &text, self.time, false);
                }
            } else if !n.is_empty() {
                let bad = n.starts_with("Could not") || n.starts_with("The read");
                let channel = if bad { Channel::Error } else { Channel::System };
                c.log.say(channel, n, self.time, false);
            }
        }
        // what is slow while opening, or right after a menu, is expected
        if !self.playing() || self.ui.shop_open || self.elapsed() < 5.0 {
            self.chat.calm = self.time;
        }
        let gap = self.clock.gap;
        if gap > LONG_FRAME
            && self.time - self.chat.calm > 1.0
            && self.time - self.chat.stopped > BETWEEN_STOPS
        {
            self.chat.stopped = self.time;
            let p = self.player.pos;
            let ms = (gap * 1000.0).round() as i32;
            let (x, y, z) = (p.x as i32, p.y as i32, p.z as i32);
            let text = format!("The game stopped for {ms} ms, at {x} {y} {z}");
            self.say(Channel::Warning, &text);
        }
    }

    fn chat_rounds(&mut self) {
        if let Some(r) = &self.fight.rhythm {
            let ended = r.ended();
            if std::mem::replace(&mut self.chat.song_ended, ended) != ended && ended {
                let s = r.standing();
                let line = format!(
                    "{}: {} points, {:.1}% accuracy, best combo {}, {} missed",
                    s.title,
                    s.score,
                    s.accuracy * 100.0,
                    s.best_combo,
                    s.misses
                );
                self.say(Channel::Match, &line);
            }
        }
        let Some(d) = &self.fight.drill else { return };
        let (waits, news, score) = (d.wait() > 0.0, d.news(), d.score());
        if std::mem::replace(&mut self.chat.waits, waits) && !waits {
            self.chat.board = self.fight.score;
            self.chat.at = self.match_time;
        }
        if self.chat.news != news.text {
            self.chat.news.clone_from(&news.text);
            if !news.text.is_empty() {
                let what = if news.good { "won" } else { "lost" };
                let score = score.map_or(String::new(), |s| format!(" {}-{}", s.0, s.1));
                let numbers = self.chat_numbers(self.match_time - self.chat.at);
                self.say(Channel::Match, &format!("Round {what}{score}: {numbers}"));
            }
        }
    }

    /// Whether the chat has its place: over the game, but not over a menu or the editor of drills.
    pub(super) fn chat_shows(&self) -> bool {
        self.hud.as_ref().is_some_and(|h| h.art.ready())
            && !self.ui.menu_open
            && self.editor.is_none()
            && !(self.fight.rhythm.as_ref()).is_some_and(|r| r.is_editing())
    }

    /// Whether new messages come up: as in the game, not without the HUD.
    fn chat_popups(&self) -> bool {
        self.settings.show_hud > 0.0 && self.settings.show_chat > 0.0
    }

    pub(super) fn hud_chat(&mut self) {
        let key = key_name(self.key_of(Action::Chat));
        let hint = format!("Mouse wheel scrolls, {key} closes");
        let popups = self.chat_popups();
        if let Some(h) = &mut self.hud {
            h.draw_chat(&self.chat.log, self.chat.open, popups, &hint);
        }
    }
}
