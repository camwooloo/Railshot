//! The deathmatch in the hands of whoever plays: going in and out of it, what each kill and each pack gives, what the announcer says, what
//! is drawn of it, and its pages in the menu. Its rules are in `deathmatch`.
use crate::app::App;
use crate::app::menu::kit::MenuKit;
use crate::app::menu::rows::span;
use crate::bots::Bot;
use crate::deathmatch::{self as dm, Call, Deathmatch, starts};
use crate::math::*;
use crate::modes::game_mode::FULL_LIFE;
use crate::modes::narration::VoiceLine;
use crate::modes::ranks::RANKS;
use crate::player::movement::Player;
use crate::render::renderer::Block;
use crate::ui::chat_log::Channel;
use crate::ui::game::free_for_all::{Announcement, Card, Streak};
use crate::ui::game::round::Outcome;
use crate::ui::game::top::{Board, Column};
use crate::ui::game::{Fighter, Kill};

/// Between two frames.
#[derive(Clone, Debug)]
pub(super) struct Moment {
    /// Of the player, whose bullets did not come yet, and when they do.
    kills: i32,
    reward_at: f64,
    told_shop: bool,
    told_mode: bool,
    told_start: bool,
    /// The last thing announced: how many kills are left, to whom, and when.
    left: i32,
    who: usize,
    announced_at: f64,
    /// For tests.
    pub packs: i32,
}

impl Default for Moment {
    fn default() -> Self {
        Self {
            kills: 0,
            reward_at: 0.0,
            told_shop: false,
            told_mode: false,
            told_start: false,
            left: 0,
            who: 0,
            announced_at: -99.0,
            packs: 0,
        }
    }
}

pub(super) fn announced(moment: &str) -> VoiceLine {
    VoiceLine {
        announcer: true,
        moments: vec![moment.into()],
        priority: 3,
        waits: false,
        delay: 0.0,
        cuts: false,
        patience: 0.0,
    }
}

/// With fewer places to come back at there is no room for fourteen.
const LEAST_PLACES: usize = 8;

impl App {
    pub(super) fn deathmatch(&self) -> Option<&Deathmatch> {
        self.fight.drill.as_ref()?.deathmatch()
    }
    pub(super) fn deathmatch_mut(&mut self) -> Option<&mut Deathmatch> {
        self.fight.drill.as_mut()?.deathmatch_mut()
    }

    /// Against thirteen bots, on any map. False: there is nobody to play against.
    pub fn play_deathmatch(&mut self) -> bool {
        if !self.takes_drills() || self.fight.look.is_none() {
            return false;
        }
        let Some(ways) = self.wait_for_ways() else {
            return false;
        };
        let home = self.drill_home.map_or(self.level.start, |h| h.0);
        let places = starts::find(self.level.world(), &ways, home.pos);
        if places.len() < LEAST_PLACES {
            return false;
        }
        let mut d = Deathmatch::new(places, ways, self.settings.deathmatch_goal as i32);
        d.shelters = true;
        self.fight.drill = Some(Box::new(d));
        self.change_match();
        let rank = RANKS[(self.settings.bots_rank as usize).min(RANKS.len() - 1)].name;
        let line = format!(
            "{}, {rank} bots, {} kills to win",
            self.drill_title, self.settings.deathmatch_goal
        );
        self.say(Channel::Match, &line);
        (self.ui.menu_open, self.ui.shop_open) = (false, false);
        true
    }

    /// Before a match begins: what was chosen for it.
    pub(super) fn set_up_deathmatch(&mut self) {
        let (rank, goal) = (self.settings.bots_rank, self.settings.deathmatch_goal);
        self.moment = Moment::default();
        if let Some(d) = self.deathmatch_mut() {
            d.set_rank(rank as i32);
            d.set_goal(goal as i32);
        }
    }

    /// Every life begins with the weapons full.
    pub(super) fn stand_up(&mut self) {
        let Some(at) = self.deathmatch().map(|d| d.stand()) else {
            return;
        };
        self.level.start = Player {
            pos: at.feet + up(1.0),
            ..Default::default()
        };
        self.level.start_yaw = at.yaw;
        self.back_to_start();
        self.life = FULL_LIFE;
        self.moment.kills = 0;
        self.moment.told_shop = false;
        if self.weapon.is_ready() {
            self.weapon.reset();
        }
    }

    /// What brings the player back, and the next match.
    pub(super) fn turn_deathmatch(&mut self) {
        let Some(d) = self.deathmatch_mut() else {
            return;
        };
        if crate::drills::Drill::over(d) {
            self.restart_drill();
            if let Some(d) = self.deathmatch_mut() {
                d.skip_countdown();
            }
        } else if d.may_return() {
            d.come_back();
            self.stand_up();
        }
    }

    /// A moment after the kill, for the gun in the hand.
    pub(super) fn reward_kills(&mut self, kills: usize) {
        if self.deathmatch().is_some() && kills > 0 {
            self.moment.kills += kills as i32;
            self.moment.reward_at = self.time + dm::AMMO_AFTER;
        }
    }

    /// The shop closes with the first shot of each life.
    pub(super) fn may_buy(&mut self) -> bool {
        if self.rounds().is_some() {
            return self.may_buy_now();
        }
        if self.deathmatch().is_none_or(|d| d.may_buy()) {
            return true;
        }
        if !std::mem::replace(&mut self.moment.told_shop, true) {
            let why = "You already fired in this life: the shop opens again after you die.";
            self.say(Channel::Match, why);
        }
        false
    }

    /// Of a match: the player is the first.
    pub(super) fn fighter_of(&self, who: usize) -> Fighter {
        let bot = who
            .checked_sub(1)
            .and_then(|k| self.fight.bots.list.get(k).map(|b| (k, b.agent)));
        let Some((k, agent)) = bot else {
            return self.fighter(-1);
        };
        let mut f = self.fighter(agent.max(0));
        f.side = (self.rounds()).map(|_| crate::rounds::side_of(who));
        // with fewer agents than bots, some of them look the same
        let all = &self.fight.bots.list;
        let twins = || all.iter().filter(|b| b.agent == agent);
        if twins().count() > 1 {
            let n = 1 + all[..k].iter().filter(|b| b.agent == agent).count();
            f.name = format!("{} {n}", f.name);
        }
        f
    }

    /// Of the bots among each other.
    pub(super) fn tell_kills(&mut self) {
        let narrates = self.narrates();
        let ear = self.camera.eye;
        for k in std::mem::take(&mut self.fight.bots.kills) {
            let (Some(_), Some(who)) = (
                self.fight.bots.list.get(k.by),
                self.fight.bots.list.get(k.who),
            ) else {
                continue;
            };
            let (at, agent) = (who.j.pos, who.agent);
            let kill = Kill {
                killer: self.fighter_of(k.by + 1),
                victim: self.fighter_of(k.who + 1),
                weapon: k.gun.name().into(),
                head: k.head,
                wall: k.wall,
                in_round: 0,
            };
            if let Some(h) = &mut self.hud {
                h.killed(kill, self.time);
            }
            let body = self.fight.look.as_ref().and_then(|l| l.agents.at(agent));
            if let (true, Some(file)) = (narrates, body.map(|b| b.file.clone())) {
                let (dist, side) = (length(at - ear), self.side_of(at, ear));
                (self.fight.narrator).death_of(&mut self.sound, &file, dist, side);
            }
        }
    }

    /// Once per frame, after the steps.
    pub(super) fn step_deathmatch(&mut self) {
        let rank = self.settings.bots_rank as i32;
        let alive = self.life > 0.0;
        let narrates = self.narrates();
        let Some(d) = self.deathmatch_mut() else {
            return;
        };
        d.set_rank(rank);
        let took = d.took_pack() && alive;
        let calls = std::mem::take(&mut d.calls);
        self.tell_kills();
        if took {
            self.moment.packs += 1;
            self.life = FULL_LIFE;
            if self.weapon.is_ready() {
                self.weapon.bullets = self.weapon.num().magazine;
                self.weapon.reserve = self.weapon.num().reserve;
                for name in &self.loadout {
                    if name != self.weapon.name() {
                        self.weapon.refill(name);
                    }
                }
            }
            if let Some(h) = &self.hud
                && let Some(e) = h.art.sound(crate::ui::game::art::HudSound::MenuClick)
            {
                crate::audio::Speaker::play(&mut self.sound, e, 0.0, false);
            }
        }
        if self.moment.kills > 0 && self.time >= self.moment.reward_at {
            let more = dm::AMMO * std::mem::take(&mut self.moment.kills);
            if self.hand != 2 && self.weapon.is_ready() && alive {
                let w = &mut self.weapon;
                let (most, kept) = (w.num().magazine, w.num().reserve);
                w.bullets = (w.bullets + more).min(most);
                w.reserve = (w.reserve + more).min(kept);
            }
        }
        for c in calls {
            let line = match c {
                Call::Minute => "one-minute",
                Call::Left(left, who) => {
                    let m = &mut self.moment;
                    (m.left, m.who, m.announced_at) = (left, who, self.time);
                    match left {
                        10 => "10-kills",
                        5 => "5-kills",
                        _ => "1-kill",
                    }
                }
            };
            if narrates {
                (self.fight.narrator).say(&mut self.sound, &[announced(line)]);
            }
        }
    }

    pub(super) fn narrate_deathmatch(&mut self) {
        let Some(d) = self.deathmatch() else { return };
        let (waits, ended) = (crate::drills::Drill::wait(d) > 0.0, d.ended());
        if self.fight.narrator.ready() {
            let m = &mut self.moment;
            let line = if waits {
                (!std::mem::replace(&mut m.told_mode, true)).then_some("deathmatch")
            } else {
                (!std::mem::replace(&mut m.told_start, true) && self.match_time < 2.0)
                    .then_some("fight")
            };
            if let Some(line) = line {
                (self.fight.narrator).say(&mut self.sound, &[announced(line)]);
            }
        }
        if !ended {
            let lines = self.narration.step(self.dt, -1, None);
            self.fight.narrator.say(&mut self.sound, &lines);
        }
    }

    pub(super) fn hud_deathmatch(&mut self) {
        let Some(d) = self.deathmatch() else { return };
        use crate::drills::Drill;
        let cards: Vec<Card> = d
            .standings()
            .into_iter()
            .map(|who| (who, self.fighter_of(who)))
            .map(|(who, f)| Card {
                face: f.face,
                name: f.name,
                score: d.fighter(who).kills,
                me: who == 0,
            })
            .collect();
        let wait = Drill::wait(d);
        let clock = if wait > 0.0 {
            wait
        } else {
            Drill::clock(d).unwrap_or(0.0)
        };
        let m = &self.moment;
        let f = self.fighter_of(m.who);
        let s = if m.left == 1 { "" } else { "s" };
        let announcement = Announcement {
            title: format!("{} kill{s} to go", m.left),
            name: f.name,
            face: f.face,
            number: m.left,
            me: f.me,
            since: (self.time - m.announced_at) as f32,
        };
        let me = d.fighter(0);
        let streak = (me.streak > 0 && !d.ended()).then(|| {
            const TITLES: [&str; 5] = [
                "First kill",
                "Two in a row",
                "Three in a row",
                "Four in a row",
                "Five in a row",
            ];
            let n = me.streak as usize;
            Streak {
                title: match TITLES.get(n - 1) {
                    Some(t) => (*t).into(),
                    None => format!("{n} in a row"),
                },
                left: me.left / me.window,
                since: me.window - me.left,
            }
        });
        let said = if let Some(t) = d.returns_in() {
            format!("Back in {:.1}", t)
        } else if d.safe_for() > 0.0 {
            let left = d.safe_for().ceil();
            format!("Protected until you move or shoot: {left}")
        } else {
            String::new()
        };
        let (goal, news) = (d.goal(), Drill::news(d));
        let Some(h) = &mut self.hud else { return };
        h.draw_cards(&cards, goal, f64::from(clock.ceil()));
        h.draw_announcement(&announcement);
        if let Some(s) = &streak {
            h.draw_streak(s);
        }
        h.draw_notice(&said);
        if !news.text.is_empty() {
            h.draw_outcome(&Outcome {
                title: news.text,
                detail: news.with,
                good: news.good,
                since: news.since,
                left: news.left,
            });
        }
    }

    pub(super) fn board_deathmatch(&mut self) {
        let Some(d) = self.deathmatch() else { return };
        let bots = &self.fight.bots.list;
        let column = |title: &str, width: f32, values: Vec<i32>| Column {
            title: title.into(),
            width,
            values: values.iter().map(i32::to_string).collect(),
            weapon: String::new(),
        };
        let best = usize::from(self.loadout[0].is_empty());
        let rows: Vec<Board> = d
            .standings()
            .into_iter()
            .map(|who| {
                let (f, s) = (self.fighter_of(who), d.fighter(who));
                let bot: Option<&Bot> = who.checked_sub(1).and_then(|k| bots.get(k));
                let weapon = match bot {
                    Some(b) => b.gun.name().into(),
                    None => self.loadout[best].clone(),
                };
                Board {
                    face: f.face,
                    name: f.name,
                    place: format!("{} kills to win", d.goal()),
                    alive: bot.map_or(self.alive, |b| b.alive),
                    me: who == 0,
                    side: None,
                    columns: vec![
                        column("KILLS", 144.0, vec![s.kills]),
                        column("DEATHS", 144.0, vec![s.deaths]),
                        Column {
                            weapon,
                            ..column("WEAPON", 200.0, Vec::new())
                        },
                    ],
                }
            })
            .collect();
        if let Some(h) = &mut self.hud {
            h.draw_board(&rows);
        }
    }

    /// The packs, and a plate under those whom nothing hurts yet. The pictures are ours: a cross that floats.
    pub(super) fn marks_of_deathmatch(&self) -> Vec<Block> {
        const GREEN: Vec3 = Vec3 {
            x: 0.1,
            y: 1.1,
            z: 0.5,
        };
        const PALE: Vec3 = Vec3 {
            x: 0.55,
            y: 0.95,
            z: 1.3,
        };
        let Some(d) = self.deathmatch() else {
            return Vec::new();
        };
        let block = |middle: Vec3, half: Vec3, color: Vec3| Block {
            shape: Box3 {
                min: middle - half,
                max: middle + half,
            },
            color,
            line: 0.0,
            surface: 1,
        };
        let mut r = Vec::new();
        for p in d.packs() {
            // it blinks before it goes
            if p.left < 1.5 && (p.left * 6.0) as i32 % 2 == 0 {
                continue;
            }
            let bob = 6.0 * (self.time as f32 * 2.5 + p.id as f32).sin();
            let at = p.at + up(bob - 8.0);
            let grow = ((dm::Pack::LASTS - p.left) / 0.25).clamp(0.05, 1.0);
            for half in [
                vec3(18.0, 6.0, 6.0),
                vec3(6.0, 18.0, 6.0),
                vec3(6.0, 6.0, 18.0),
            ] {
                r.push(block(at, half * grow, GREEN));
            }
        }
        let alpha = self.fight.alpha;
        let bots = self.fight.bots.list.iter();
        for b in bots.filter(|b| b.alive && b.safe > 0.0) {
            let at = b.ant.pos + (b.j.pos - b.ant.pos) * alpha;
            for s in [-1.0, 1.0] {
                r.push(block(
                    at + vec3(s * 48.0, 0.0, 3.0),
                    vec3(2.0, 50.0, 1.5),
                    PALE,
                ));
                r.push(block(
                    at + vec3(0.0, s * 48.0, 3.0),
                    vec3(50.0, 2.0, 1.5),
                    PALE,
                ));
            }
        }
        r
    }

    /// What whoever plays chooses. It is the same for every map.
    pub(super) fn deathmatch_rows(&mut self, kit: &mut MenuKit) {
        let ranks = RANKS.each_ref().map(|r| r.name);
        let mut rank = self.settings.bots_rank as usize;
        if kit.dropdown("Difficulty of the Bots", &mut rank, &ranks, None, &[]) {
            self.settings.bots_rank = rank as f32;
        }
        let hint = "With nobody there after 9 minutes, the one with the most kills wins.";
        let range = span(dm::LEAST_GOAL as f32, dm::MOST_GOAL as f32, 0);
        let goal = &mut self.settings.deathmatch_goal;
        kit.slider("Kills to Win", goal, &range, Some(hint));
    }

    /// In the menu over the match.
    pub(super) fn deathmatch_page(&mut self, kit: &mut MenuKit) {
        if self.deathmatch().is_some() {
            if kit.side("LEAVE THE DEATHMATCH") {
                self.leave_drill();
                self.ui.menu_open = false;
                return;
            }
            kit.side_text(
                "Another number of kills to win is for the next match, which Restart begins.",
            );
        } else if kit.side("PLAY DEATHMATCH") {
            self.play_deathmatch();
            return;
        }
        kit.begin_list("deathmatch", crate::app::menu::kit::UNDER_SUBTABS);
        kit.section("DEATHMATCH");
        self.deathmatch_rows(kit);
        kit.note("You against 13 bots, each one for itself. A kill gives 30 bullets back to the gun in your hand, and whoever dies leaves a pack: walk over it for all your life and ammo.");
        kit.end_list();
    }

    pub(super) fn report_deathmatch(&self) -> Option<serde_json::Value> {
        let d = self.deathmatch()?;
        let me = d.fighter(0);
        Some(serde_json::json!({
            "kills": me.kills, "deaths": me.deaths, "place": d.place_of(0), "kills_to_win": d.goal(),
            "starts_in": crate::drills::Drill::wait(d), "seconds_left": crate::drills::Drill::clock(d),
            "protected": d.is_safe(), "ended": d.ended(), "packs_taken": self.moment.packs,
            "places_to_come_back_at": d.starts().len(),
            "best": d.standings().into_iter().take(3).map(|w| serde_json::json!({
                "name": self.fighter_of(w).name, "kills": d.fighter(w).kills })).collect::<Vec<_>>(),
        }))
    }
}
