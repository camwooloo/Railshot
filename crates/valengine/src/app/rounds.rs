//! Plant and defuse in the hands of whoever plays: going in and out of it, the shop's money, the charge, watching the others after a fall,
//! what is drawn of it, and its page in the menu. Its rules are in `rounds`.
use crate::app::combat::{look, side};
use crate::app::menu::kit::{MenuKit, UNDER_SUBTABS};
use crate::app::menu::rows::span;
use crate::app::{App, KNIFE, slot_of};
use crate::bots::Bot;
use crate::drills::Drill;
use crate::math::*;
use crate::modes::ranks::RANKS;
use crate::player::movement::Player;
use crate::render::renderer::{Block, camera_matrix};
use crate::rounds::field::{Field, Said};
use crate::rounds::money::{self, Deal};
use crate::rounds::{self as rd, Call, How, Phase, Rounds};
use crate::settings::keys::{Action, key_name};
use crate::spike::SpikeState;
use crate::spike::view::Ear;
use crate::ui::chat_log::Channel;
use crate::ui::game::free_for_all::Announcement;
use crate::ui::game::round::Outcome;
use crate::ui::game::top::{Board, Column, Side, Top};
use std::sync::Arc;

/// Seconds after a fall until the view goes to one of the others.
const FALLS: f32 = 1.9;

/// Between two frames.
#[derive(Clone, Debug, Default)]
pub(super) struct Moment {
    /// What was carried before the match: both places, and the one in the hand.
    pub before: Option<([String; 2], String)>,
    /// Of this map, once it was looked at.
    field: Option<Arc<Field>>,
    /// Which bot is watched, and where the camera looks.
    watched: usize,
    gaze: (f32, f32),
    /// The last thing announced, and when.
    said: (String, String),
    said_at: f64,
    beeps: i32,
    blew: bool,
    told_shop: bool,
}

impl App {
    pub(super) fn rounds(&self) -> Option<&Rounds> {
        self.fight.drill.as_ref()?.rounds()
    }
    pub(super) fn rounds_mut(&mut self) -> Option<&mut Rounds> {
        self.fight.drill.as_mut()?.rounds_mut()
    }

    /// With four bots against five, on any map. False: it has no room for two sides.
    pub fn play_rounds(&mut self) -> bool {
        if !self.takes_drills() || self.fight.look.is_none() {
            return false;
        }
        let Some(ways) = self.wait_for_ways() else {
            return false;
        };
        if self.round.field.is_none() {
            let (at, yaw) = self
                .drill_home
                .unwrap_or((self.level.start, self.level.start_yaw));
            let home = crate::deathmatch::Stand { feet: at.pos, yaw };
            // goals and starts are beside the map, for whoever has some
            let file = self.level.file.as_ref().map(|f| f.with_extension("sites"));
            let text = file.and_then(|f| std::fs::read_to_string(f).ok());
            let said = Said::read(&text.unwrap_or_default());
            let field = Field::find(self.level.world(), &ways, &said, home);
            self.round.field = field.map(Arc::new);
        }
        let Some(field) = self.round.field.clone() else {
            return false;
        };
        if self.round.before.is_none() {
            self.round.before = Some((self.loadout.clone(), self.wanted_weapon.clone()));
        }
        self.fight.drill = Some(Box::new(Rounds::new(field, ways)));
        self.change_match();
        let rank = RANKS[(self.settings.bots_rank as usize).min(RANKS.len() - 1)].name;
        let line = format!(
            "{}, {rank} bots, {} rounds to win",
            self.drill_title, self.settings.rounds_goal
        );
        self.say(Channel::Match, &line);
        (self.ui.menu_open, self.ui.shop_open) = (false, false);
        true
    }

    /// What was carried before the match comes back.
    pub(super) fn return_loadout(&mut self) {
        let Some((all, wanted)) = self.round.before.take() else {
            return;
        };
        self.loadout = all;
        let color = self.worn(&wanted);
        self.use_weapon(&wanted, &color, true);
    }

    /// Before a match begins: what was chosen for it.
    pub(super) fn set_up_rounds(&mut self) {
        let s = &self.settings;
        let (rank, goal, side) = (s.bots_rank, s.rounds_goal, s.rounds_side);
        if let Some(d) = self.rounds_mut() {
            d.set_rank(rank as i32);
            d.set_up(goal as i32, side as i32);
        }
    }

    /// At the start of its side, whole again, with what was kept or bought.
    pub(super) fn stand_up_for_round(&mut self) {
        let Some(at) = self.rounds().map(Rounds::stand) else {
            return;
        };
        self.level.start = Player {
            pos: at.feet + up(1.0),
            ..Default::default()
        };
        self.level.start_yaw = at.yaw;
        self.back_to_start();
        let m = &mut self.round;
        (m.beeps, m.blew, m.told_shop) = (0, false, false);
        self.ui.shop_open = false;
        self.fight.bots.begin_round();
        if let Some(d) = self.rounds_mut() {
            d.cleared();
        }
        for name in self.loadout.clone() {
            self.weapon.refill(&name);
        }
        if self.weapon.is_ready() {
            self.weapon.reset();
        }
        self.carry_what_is_bought();
    }

    /// The hands and the life follow the purse.
    pub(super) fn carry_what_is_bought(&mut self) {
        let Some(kit) = self.rounds().map(|d| d.purse.kit.clone()) else {
            return;
        };
        (self.life, self.full_armor) = (100.0 + kit.shield, kit.shield);
        if self.loadout == kit.weapons && self.wanted_weapon == *self.best_of(&kit.weapons) {
            return;
        }
        let new =
            (0..2).find(|k| self.loadout[*k] != kit.weapons[*k] && !kit.weapons[*k].is_empty());
        self.loadout = kit.weapons.clone();
        self.inventory = None;
        let hand = match new {
            Some(k) => kit.weapons[k].clone(),
            None => self.best_of(&kit.weapons).clone(),
        };
        let color = self.worn(&hand);
        self.use_weapon(&hand, &color, true);
    }

    fn best_of<'a>(&self, all: &'a [String; 2]) -> &'a String {
        &all[usize::from(all[0].is_empty())]
    }

    /// The next match, once the end of this one was shown.
    pub(super) fn turn_rounds(&mut self) {
        if self.rounds().is_some_and(Drill::over) {
            self.restart_drill();
        }
    }

    pub(super) fn may_plant(&self) -> bool {
        let stands = self.alive && self.player.on_ground;
        stands && self.rounds().is_some_and(Rounds::may_plant)
    }

    pub(super) fn is_mate(&self, bot: usize) -> bool {
        let b = &self.fight.bots;
        b.list.get(bot).is_some_and(|m| b.is_mate(m))
    }

    /// Only until the round begins.
    pub(super) fn may_buy_now(&mut self) -> bool {
        if self.rounds().is_some_and(Rounds::may_buy) {
            return true;
        }
        if !std::mem::replace(&mut self.round.told_shop, true) {
            self.say(
                Channel::Match,
                "The shop opens again before the next round.",
            );
        }
        false
    }

    /// A click in the shop on a weapon.
    pub(super) fn buy_for_round(&mut self, name: &str) {
        let deal = self.rounds_mut().map(|d| d.purse.buy(name));
        if matches!(deal, Some(Deal::Bought | Deal::Returned)) {
            self.weapon.refill(name);
            self.carry_what_is_bought();
        }
    }

    pub(super) fn buy_shield(&mut self, which: (f32, i32)) {
        if let Some(d) = self.rounds_mut() {
            d.purse.buy_shield(which);
        }
        self.carry_what_is_bought();
    }

    fn announce(&mut self, title: &str, detail: &str) {
        self.round.said = (title.into(), detail.into());
        self.round.said_at = self.time;
    }

    /// Once per frame, after the steps.
    pub(super) fn step_rounds(&mut self) {
        let (rank, yaw) = (self.settings.bots_rank as i32, self.yaw);
        let armor = self.life_and_armor().1;
        let alive = self.life > 0.0;
        let Some(d) = self.rounds_mut() else { return };
        d.set_rank(rank);
        d.turned(yaw);
        // what is left of the shield is what the next round begins with
        if d.phase() == Phase::Over && alive {
            d.wore(armor);
        }
        let (calls, buys) = (d.take_calls(), d.may_buy());
        let goals: Vec<String> = d.field().goals.iter().map(|g| g.name.clone()).collect();
        let (score, to_win) = (d.rounds_won(), d.to_win());
        let attacks = Drill::attacks(d);
        self.ui.shop_open &= buys;
        self.tell_kills();
        for c in calls {
            match c {
                Call::Round => {
                    self.stand_up_for_round();
                    self.alive = true;
                    self.clear_kills();
                    let near = score.map(|s| s == to_win - 1);
                    match near {
                        [true, true] => {
                            self.announce("The last round", "Whoever wins it wins the match")
                        }
                        [true, false] => {
                            self.announce("One round to go", "This one can win the match")
                        }
                        [false, true] => {
                            self.announce("One round to go", "For them: don't let them have it")
                        }
                        _ => {}
                    }
                }
                Call::Swapped => {
                    let now = if attacks {
                        "Now you bring the charge"
                    } else {
                        "Now you keep them out"
                    };
                    self.announce("The sides swap", now);
                }
                Call::Planted(g) => {
                    let name = goals.get(g).map_or("", |n| n);
                    let what = if attacks {
                        "Keep them away from it"
                    } else {
                        "Defuse it before it goes off"
                    };
                    self.announce(&format!("The charge is at {name}"), what);
                }
                Call::LastOne if alive => {
                    self.announce("You are the last one", "It is all up to you");
                }
                Call::Dropped if attacks => {
                    self.announce("The charge lies on the ground", "Walk over it to take it");
                }
                Call::PickedUp(0) => self.announce("You have the charge", "Bring it to a goal"),
                Call::Won(won, how) => {
                    let who = if won { "Your side" } else { "The other side" };
                    let how = match how {
                        How::Eliminated => "nobody else is left",
                        How::Defused => "the charge was defused",
                        How::Exploded => "the charge went off",
                        How::Time => "the time ran out",
                    };
                    let line = format!("{who} wins the round: {how}. {} : {}", score[0], score[1]);
                    self.say(Channel::Match, &line);
                }
                _ => {}
            }
        }
        self.sound_of_charge();
    }

    /// Beeps, and the explosion. Only ours: that of the game has a look of its own.
    fn sound_of_charge(&mut self) {
        let Some(s) = self.rounds().and_then(Rounds::charge).cloned() else {
            return;
        };
        let Some(view) = self.own_view.as_mut() else {
            return;
        };
        let (yaw, eye) = (self.yaw, self.camera.eye);
        let side = |from| side(yaw, from, eye);
        let ear = Ear {
            at: eye,
            side: &side,
            dt: 0.0,
        };
        let m = &mut self.round;
        let new = s.beeps() != std::mem::replace(&mut m.beeps, s.beeps());
        if s.state() == SpikeState::Planted && new {
            let name = if s.beeps() == 1 { "pop" } else { "beep" };
            view.signal(name, s.pos(), &mut self.sound, &ear, 1.0);
        }
        let ends = s.state() != SpikeState::Planted;
        if ends && !std::mem::replace(&mut m.blew, true) {
            if s.state() == SpikeState::Exploded {
                view.blow(s.pos(), &mut self.sound, &ear);
            } else {
                view.signal("ready", s.pos(), &mut self.sound, &ear, 1.0);
            }
        }
    }

    /// Of the own side, those who live.
    fn others(&self) -> Vec<usize> {
        let all = self.fight.bots.list.iter().enumerate();
        all.filter(|(_, b)| b.alive && self.fight.bots.is_mate(b))
            .map(|(k, _)| k)
            .collect()
    }

    /// Who is watched, after the fall.
    fn watched(&self) -> Option<usize> {
        let fell = self.fight.bots.fallen.as_ref()?;
        self.rounds()?;
        if fell.t_death < FALLS {
            return None;
        }
        let all = self.others();
        all.get(self.round.watched % all.len().max(1)).copied()
    }

    /// After the camera left the body: behind the shoulder of one of the others. A click goes to the next.
    pub(super) fn watch_others(&mut self) {
        const BEHIND: f32 = 210.0;
        const BESIDE: f32 = 42.0;
        const OVER: f32 = 178.0;
        const ROOM: f32 = 14.0;
        if self.keys.clicked[Action::Fire] && self.watched().is_some() {
            self.round.watched += 1;
        }
        let Some(k) = self.watched() else { return };
        let b = &self.fight.bots.list[k];
        let feet = b.ant.pos + (b.j.pos - b.ant.pos) * self.fight.alpha;
        // the eyes of a bot jump, a camera doesn't
        let (yaw, tilt) = &mut self.round.gaze;
        let off = remainder(b.gaze - *yaw, 2.0 * std::f32::consts::PI);
        let soft = 1.0 - (-7.0 * self.dt).exp();
        *yaw += if off.abs() > 2.6 { off } else { off * soft };
        *tilt += (b.nods.clamp(-0.5, 0.35) - 0.06 - *tilt) * soft;
        let (yaw, tilt) = (*yaw, *tilt);
        let pivot = feet + up(OVER);
        let world = self.level.world();
        let free = |from: Vec3, way: Vec3, far: f32| {
            let hit = world.raycast(from, from + way * (far + ROOM), false);
            let most = if hit.found {
                (hit.t * (far + ROOM) - ROOM).max(0.0)
            } else {
                far
            };
            from + way * most
        };
        let right = vec3(-yaw.sin(), yaw.cos(), 0.0);
        let shoulder = free(pivot, right, BESIDE);
        let c = &mut self.camera;
        c.eye = free(shoulder, look(yaw, tilt) * -1.0, BEHIND);
        (c.yaw, c.tilt, c.fov_h) = (yaw, tilt, 103.0);
    }

    /// It gets dark for a moment as the view goes from the body to somebody else.
    pub(super) fn round_darkness(&self) -> f32 {
        const TAKES: f32 = 0.35;
        let Some(f) = &self.fight.bots.fallen else {
            return 0.0;
        };
        if self.others().is_empty() {
            return 0.0;
        }
        (1.0 - (f.t_death - FALLS).abs() / TAKES).clamp(0.0, 1.0)
    }

    pub(super) fn mates_on_map(&self) -> Vec<Vec3> {
        let all = self.others().into_iter();
        all.map(|k| self.fight.bots.list[k].j.pos).collect()
    }

    /// As far as the own side knows.
    pub(super) fn charge_on_map(&mut self) -> Option<Vec3> {
        if let Some(d) = self.rounds() {
            let attacks = Drill::attacks(d);
            if let Some(s) = d.charge() {
                return Some(s.pos());
            }
            let carried = d.carrier().and_then(|f| f.checked_sub(1));
            let at = carried.and_then(|k| self.fight.bots.list.get(k));
            return d.dropped().or(at.map(|b| b.j.pos)).filter(|_| attacks);
        }
        self.spike_here().map(|s| s.pos())
    }

    pub(super) fn hud_rounds(&mut self) {
        let Some(d) = self.rounds() else { return };
        let (score, phase) = (d.rounds_won(), d.phase());
        let clock = match phase {
            Phase::Buys => Drill::wait(d).ceil(),
            _ => Drill::clock(d).unwrap_or(0.0).ceil(),
        };
        let living = |side: usize| vec![String::new(); d.left_of(side)];
        let top = Top {
            mine: Side {
                score: score[0],
                alive: living(0),
            },
            theirs: Side {
                score: score[1],
                alive: living(1),
            },
            clock: f64::from(clock),
            sides: Some(rd::field::TEAM),
            spike: phase == Phase::Planted,
            now: self.time,
        };
        let attacks = Drill::attacks(d);
        let (money, buys) = (d.purse.money, d.may_buy());
        let news = Drill::news(d);
        let names: Vec<&str> = d.field().goals.iter().map(|g| g.name.as_str()).collect();
        let goals = names.join(" or ");
        let charge = d.carrier() == Some(0) && matches!(phase, Phase::Buys | Phase::Plays);
        let round = d.round();
        let shop = key_name(self.key_of(Action::Shop));
        let said = if let Some(k) = self.watched() {
            let name = self.fighter_of(k + 1).name;
            format!("You watch {name}. A click shows the next one")
        } else if !buys || self.ui.shop_open {
            String::new()
        } else if attacks && charge {
            format!("You have the charge: bring it to {goals}.  {shop} opens the shop")
        } else if attacks {
            format!("Your side brings the charge to {goals}.  {shop} opens the shop")
        } else {
            format!("Keep them away from {goals}.  {shop} opens the shop")
        };
        let (title, name) = self.round.said.clone();
        let announcement = Announcement {
            title,
            name,
            face: self.agent.clone(),
            number: 0,
            me: true,
            since: (self.time - self.round.said_at) as f32,
        };
        let tags = self.name_tags();
        let lies = self.charge_mark();
        let Some(h) = &mut self.hud else { return };
        h.draw_tags(&tags);
        if let Some((at, away)) = lies {
            h.draw_charge(at, away);
        }
        h.draw_top(&top);
        h.draw_purse(money, round, charge && said.is_empty(), buys);
        if news.text.is_empty() {
            if !announcement.title.is_empty() {
                h.draw_announcement(&announcement);
            }
            h.draw_notice(&said);
        } else {
            h.draw_outcome(&Outcome {
                title: news.text,
                detail: news.with,
                good: news.good,
                since: news.since,
                left: news.left,
            });
        }
    }

    /// The names of the own side over their heads, in units of the screen, and how far away they are.
    fn name_tags(&self) -> Vec<(String, [f32; 2], f32, bool)> {
        let on_screen = self.to_screen();
        let carrier = self.rounds().and_then(Rounds::carrier);
        let watched = self.watched();
        let alpha = self.fight.alpha;
        let all = self.others().into_iter().filter(|k| Some(*k) != watched);
        all.filter_map(|k| {
            let b = &self.fight.bots.list[k];
            let feet = b.ant.pos + (b.j.pos - b.ant.pos) * alpha;
            let p = feet + up(b.j.height + 26.0);
            let (at, d) = on_screen(p)?;
            let name = self.fighter_of(k + 1).name;
            Some((name, at, d, carrier == Some(k + 1)))
        })
        .collect()
    }

    /// Where something is on the screen, in units of it, and how many cm ahead. None: behind the eyes.
    fn to_screen(&self) -> impl Fn(Vec3) -> Option<([f32; 2], f32)> + use<> {
        let (w, h) = self.v.screen_size();
        let m = camera_matrix(&self.camera, self.v.aspect());
        let unit = h / 1080.0;
        move |p| {
            let of =
                |k: usize| m[k * 4] * p.x + m[k * 4 + 1] * p.y + m[k * 4 + 2] * p.z + m[k * 4 + 3];
            let d = of(3);
            let at = [
                (1.0 + of(0) / d) * w / 2.0 / unit,
                (1.0 - of(1) / d) * h / 2.0 / unit,
            ];
            (d > 30.0).then_some((at, d))
        }
    }

    /// The charge that lies somewhere or is at work, as long as it is for somebody to go there.
    fn charge_mark(&self) -> Option<([f32; 2], f32)> {
        let d = self.rounds()?;
        let works = d.charge().filter(|s| s.state() == SpikeState::Planted);
        let dropped = d.dropped().filter(|_| Drill::attacks(d));
        let at = works.map(|s| s.pos()).or(dropped)?;
        self.to_screen()(at + up(75.0))
    }

    pub(super) fn board_rounds(&mut self) {
        let Some(d) = self.rounds() else { return };
        let bots = &self.fight.bots.list;
        let column = |title: &str, width: f32, value: String| Column {
            title: title.into(),
            width,
            values: if value.is_empty() {
                Vec::new()
            } else {
                vec![value]
            },
            weapon: String::new(),
        };
        let best = usize::from(self.loadout[0].is_empty());
        let mut all: Vec<usize> = (0..rd::FIGHTERS).collect();
        all.sort_by_key(|&w| (rd::side_of(w), -d.fighter(w).kills, d.fighter(w).deaths));
        let score = d.rounds_won();
        let rows: Vec<Board> = all
            .into_iter()
            .map(|who| {
                let (f, s) = (self.fighter_of(who), d.fighter(who));
                let bot: Option<&Bot> = who.checked_sub(1).and_then(|k| bots.get(k));
                let side = rd::side_of(who);
                // what the others have is for them to know
                let (weapon, money) = if side == 0 {
                    let weapon = match bot {
                        Some(b) => b.gun.name().into(),
                        None => self.loadout[best].clone(),
                    };
                    (weapon, d.money_of(who).to_string())
                } else {
                    (String::new(), String::new())
                };
                Board {
                    face: f.face,
                    name: f.name,
                    place: format!("{} : {}, {} to win", score[0], score[1], d.to_win()),
                    alive: d.is_alive(who),
                    me: who == 0,
                    side: Some(side),
                    columns: vec![
                        column("KILLS", 84.0, s.kills.to_string()),
                        column("DEATHS", 84.0, s.deaths.to_string()),
                        column("CHARGE", 92.0, (s.plants + s.defuses).to_string()),
                        column("MONEY", 100.0, money),
                        Column {
                            weapon,
                            ..column("WEAPON", 174.0, String::new())
                        },
                    ],
                }
            })
            .collect();
        if let Some(h) = &mut self.hud {
            h.draw_board(&rows);
        }
    }

    /// The charge: on the ground, in somebody's hands at a goal, or at work. And where the goals are.
    pub(super) fn marks_of_rounds(&self) -> Vec<Block> {
        const DARK: Vec3 = Vec3 {
            x: 0.035,
            y: 0.04,
            z: 0.045,
        };
        let Some(d) = self.rounds().filter(|_| self.options.own_weapons) else {
            return Vec::new();
        };
        let mut r = Vec::new();
        let mut block = |middle: Vec3, half: Vec3, color: Vec3| {
            r.push(Block {
                shape: Box3 {
                    min: middle - half,
                    max: middle + half,
                },
                color,
                line: 0.0,
                surface: 5,
            });
        };
        let time = self.time as f32;
        let amber = vec3(2.6, 0.55, 0.06);
        let mint = vec3(0.15, 1.6, 0.7);
        let (at, glows, color) = if let Some(s) = d.charge() {
            match s.state() {
                SpikeState::Exploded => return r,
                SpikeState::Defused => (s.pos(), 0.6, mint),
                SpikeState::Planted => {
                    // brighter with each beep, and quicker towards the end
                    let each = crate::spike::Spike::EVERY[s.pace()];
                    let beat = 1.0 - (time / each).fract();
                    (s.pos(), 0.25 + beat * beat, amber)
                }
            }
        } else if let Some((who, t)) = d.planting() {
            let (feet, yaw) = match who.checked_sub(1) {
                None => (self.shown.pos, self.yaw),
                Some(k) => match self.fight.bots.list.get(k) {
                    Some(b) => (b.j.pos, b.gaze),
                    None => return r,
                },
            };
            let ready = t / rd::PLANT;
            (feet + ahead(yaw) * 62.0, 0.1 + 0.6 * ready, amber)
        } else if let Some(at) = d.dropped() {
            (at, 0.4 + 0.25 * (time * 4.0).sin(), amber)
        } else {
            return r;
        };
        let glow = color * glows;
        // a low foot, a core between four posts, and a cap
        block(at + up(3.5), vec3(17.0, 17.0, 3.5), DARK);
        block(at + up(8.5), vec3(13.0, 13.0, 1.5), glow * 0.7);
        block(at + up(25.0), vec3(6.0, 6.0, 15.0), glow);
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            block(
                at + vec3(x * 10.5, y * 10.5, 25.0),
                vec3(2.6, 2.6, 16.0),
                DARK,
            );
        }
        block(at + up(43.5), vec3(13.0, 13.0, 2.5), DARK);
        block(at + up(47.0), vec3(5.0, 5.0, 1.2), glow);
        r
    }

    /// What whoever plays chooses. It is the same for every map.
    fn rounds_rows(&mut self, kit: &mut MenuKit) {
        let ranks = RANKS.each_ref().map(|r| r.name);
        let mut rank = self.settings.bots_rank as usize;
        if kit.dropdown("Difficulty of the Bots", &mut rank, &ranks, None, &[]) {
            self.settings.bots_rank = rank as f32;
        }
        let hint = "The sides swap one round before somebody can have won.";
        let range = span(rd::LEAST_TO_WIN as f32, rd::MOST_TO_WIN as f32, 0);
        let goal = &mut self.settings.rounds_goal;
        kit.slider("Rounds to Win", goal, &range, Some(hint));
        let sides = ["By chance", "With the charge", "Against it"];
        let mut side = self.settings.rounds_side as usize;
        if kit.dropdown("You Begin", &mut side, &sides, None, &[]) {
            self.settings.rounds_side = side as f32;
        }
    }

    /// In the menu over the match.
    pub(super) fn rounds_page(&mut self, kit: &mut MenuKit) {
        if self.rounds().is_some() {
            if kit.side("LEAVE PLANT AND DEFUSE") {
                self.leave_drill();
                self.ui.menu_open = false;
                return;
            }
            kit.side_text("What you change here is for the next match, which Restart begins.");
        } else if kit.side("PLAY PLANT AND DEFUSE") {
            if !self.play_rounds() {
                self.notice = "This map has no room for two sides.".into();
            }
            return;
        }
        kit.begin_list("rounds", UNDER_SUBTABS);
        kit.section("PLANT AND DEFUSE");
        self.rounds_rows(kit);
        kit.note("You and four bots against five. One side plants a charge at a goal and keeps it there for 45 seconds, the other one stops that. Each round pays money for the shop, whoever lives keeps weapon and shield, and the sides swap at half time.");
        if !self.notice.is_empty() {
            let notice = self.notice.clone();
            kit.note(&notice);
        }
        kit.end_list();
    }

    pub(super) fn report_rounds(&self) -> Option<serde_json::Value> {
        let d = self.rounds()?;
        let (me, kit) = (d.fighter(0), &d.purse.kit);
        let names: Vec<&String> = d.field().goals.iter().map(|g| &g.name).collect();
        let places = d.field().goals.iter().map(|g| {
            serde_json::json!({ "name": g.name, "at": [g.middle.x / 100.0, g.middle.y / 100.0, g.middle.z / 100.0], "places_to_hold": g.posts.len() })
        });
        Some(serde_json::json!({
            "round": d.round(), "score": { "yours": d.rounds_won()[0], "theirs": d.rounds_won()[1] }, "rounds_to_win": d.to_win(),
            "phase": match d.phase() { Phase::Buys => "buying", Phase::Plays => "playing", Phase::Planted => "planted", Phase::Over => "over" },
            "you_attack": Drill::attacks(d), "money": d.purse.money, "weapons": kit.weapons, "shield": kit.shield,
            "you_have_the_charge": d.carrier() == Some(0), "may_plant_here": d.may_plant(),
            "starts_in": Drill::wait(d), "seconds_left": Drill::clock(d),
            "charge": d.charge().map(|s| serde_json::json!({ "seconds_left": s.left(), "state": format!("{:?}", s.state()) })),
            "alive": { "yours": d.left_of(0), "theirs": d.left_of(1) },
            "kills": me.kills, "deaths": me.deaths, "match_over": d.is_match_over(), "goal_names": names, "goals": places.collect::<Vec<_>>(),
        }))
    }

    /// For AI tools: a weapon, or "light shield" and "full shield". What came of it.
    pub fn buy_by_name(&mut self, name: &str) -> Result<(), String> {
        let d = self.rounds().ok_or("there is nothing to pay for here")?;
        if !d.may_buy() {
            return Err("the shop is only open before a round begins".into());
        }
        let shield = match name {
            "light shield" => Some(money::LIGHT),
            "full shield" => Some(money::FULL),
            _ => None,
        };
        if shield.is_none() && crate::weapons::stats::find_weapon(name).is_none() {
            return Err(format!("the shop has no '{name}'"));
        }
        let deal = match shield {
            Some(s) => d.purse.shield_deal(s),
            None => d.purse.deal(name),
        };
        if let Deal::Missing(much) = deal {
            return Err(format!("{much} are missing for {name}"));
        }
        match shield {
            Some(s) => self.buy_shield(s),
            None => self.buy_for_round(name),
        }
        Ok(())
    }

    /// Only what was bought, in such a match.
    pub(super) fn may_take(&self, name: &str) -> bool {
        name == KNIFE || (self.rounds()).is_none_or(|d| d.purse.kit.weapons[slot_of(name)] == name)
    }

    /// Lets the charge go for one of the others.
    pub(super) fn drop_charge_by_key(&mut self) {
        let pressed = self.keys.clicked[Action::Spike] && self.alive && !self.may_plant();
        if pressed && let Some(d) = self.rounds_mut() {
            d.drop_charge();
        }
    }
}
