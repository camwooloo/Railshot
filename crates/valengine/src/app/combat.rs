//! Who hits whom: the player's bullets and knife on the bots, the bots' bullets on the player, death and respawn.
use crate::app::rhythm::RhythmStage;
use crate::app::sound::Sound;
use crate::app::{App, KNIFE};
use crate::audio::Speaker;
use crate::audio::event::SoundEvent;
use crate::audio::narrator::{Manner, Narrator};
use crate::audio::surfaces::SurfaceSounds;
use crate::bots::agents::PLAYER;
use crate::bots::draw::BotRenderer;
use crate::bots::pose::Region;
use crate::bots::{BotGun, BotPilot, BotRules, BotShot, Bots, Hit};
use crate::deathmatch::starts;
use crate::drills::Drill;
use crate::math::{Vec3, dot, length, up, vec3};
use crate::modes::game_mode::FULL_LIFE;
use crate::modes::scoreboard::Scoreboard;
use crate::physics::collision::World;
use crate::player::movement::Tag;
use crate::rhythm::game::Judgement;
use crate::ui::game::{Fighter, Kill};
use crate::ui::kill_banner::KillBanner;
use crate::weapons::glows::WeaponEffects;
use crate::weapons::impacts::{self, Impacts};
use crate::weapons::penetration::{BulletForce, BulletPath, Touch, WallRules, cross_walls};
use crate::weapons::stats::{Damage, KnifeSwing};
use crate::weapons::weapon::{Bullet, Match, WeaponEvents};
use std::sync::Arc;
use wgpu::TextureView;

/// A rider of the impacts: place of the bot times this, plus the bone.
pub(super) const BONES: i32 = 1024;

/// What a shot leaves to be done once the weapon is through with it.
pub(super) enum Done {
    /// Force that reached a part of the map.
    Part(usize, f32),
    /// Each with whether it went through a wall, and whether one of the bullets hit a head.
    Kills(Vec<(Hit, bool)>, bool),
    Swing(KnifeSwing, usize),
    /// An orb was hit, in its moment or not.
    Judged(Judgement),
}

/// What the weapon of the player acts on.
pub(super) struct Fight {
    pub bots: Bots,
    pub look: Option<BotRenderer>,
    /// Only in a drill of a map.
    pub drill: Option<Box<dyn Drill>>,
    pub impacts: Impacts,
    pub surfaces: SurfaceSounds,
    pub score: Scoreboard,
    pub banner: Option<KillBanner>,
    pub narrator: Narrator,
    pub sound: Sound,
    pub has_sound: bool,
    /// The one in hand, for the marks it leaves.
    pub weapon: String,
    pub skin: String,
    /// There are bots to hit.
    pub active: bool,
    pub blood: bool,
    /// Fraction of the step between the last two states.
    pub alpha: f32,
    pub time: f64,
    pub victim: Option<TextureView>,
    /// Only in the rhythm room.
    pub rhythm: Option<Box<RhythmStage>>,
    /// Seconds between two shots of the weapon in hand.
    pub interval: f64,
    pub done: Vec<Done>,
}

pub(super) fn pilot(drill: &mut Option<Box<dyn Drill>>) -> Option<&mut dyn BotPilot> {
    match drill {
        Some(d) => Some(&mut **d),
        None => None,
    }
}

impl Fight {
    /// Blood or sparks, which follow the body.
    pub fn hit_effect(&mut self, hit: &Hit, at: Vec3, dir: Vec3, falloff: f32) {
        let rider = if hit.killed || hit.who < 0 {
            -1
        } else {
            hit.who * BONES + hit.bone as i32
        };
        let h = impacts::Hit {
            region: hit.region,
            killed: hit.killed,
            blood: self.blood && hit.damage > 0.0,
            dist: hit.dist,
            falloff,
            rider,
        };
        self.impacts.body(at, dir, &h);
    }

    /// The sound that the player hears when somebody is hit.
    pub fn hit_sound(&mut self, head: bool) {
        if let Some(l) = &self.look {
            (self.sound).play(&l.look.sounds[usize::from(head)], 0.0, false);
        }
    }

    pub fn portrait(&self, agent: i32) -> Option<TextureView> {
        self.look.as_ref()?.agents.portrait(agent).cloned()
    }

    pub fn waits(&self) -> bool {
        self.drill.as_ref().is_some_and(|d| d.wait() > 0.0)
    }

    /// Each bullet once on each part, with the force it has when it gets there.
    fn hit_parts(&mut self, bullets: &[Bullet], damage: &Damage) {
        for b in bullets {
            let mut last = -1;
            for t in &b.path.touches {
                if t.part >= 0 && t.part != last && t.dist <= b.hit.unwrap_or(b.path.until) + 1.0 {
                    last = t.part;
                    let force = damage.at(t.dist, 0) * b.path.left(t.dist - 1.0);
                    self.done.push(Done::Part(t.part as usize, force));
                }
            }
        }
    }
}

impl WeaponEvents for Fight {
    fn shoot(&mut self, bullets: &mut [Bullet], damage: &Damage, mut fresh: bool) {
        // the bullets that reach the area of the orbs leave no mark behind it: the canvas shows where they passed
        if let Some(r) = &mut self.rhythm {
            let j = r.shoot(bullets, self.interval);
            return self.done.push(Done::Judged(j));
        }
        if !self.active || self.waits() {
            return self.hit_parts(bullets, damage);
        }
        let (mut body, mut head) = (false, false);
        let mut kills = Vec::new();
        let many = bullets.len() > 1;
        for b in &mut *bullets {
            let c = self.bots.shoot(
                b.from,
                b.dir,
                b.path.until,
                damage,
                self.alpha,
                Some(&b.path),
                many,
                pilot(&mut self.drill),
            );
            self.score.shot(&c, std::mem::take(&mut fresh));
            b.hit = c.found.then_some(c.dist);
            if !c.found {
                continue;
            }
            let left = b.path.left(c.dist);
            let falloff = damage.falloff(c.dist) * left;
            self.hit_effect(&c, b.from + b.dir * c.dist, b.dir, falloff);
            if c.damage > 0.0 && c.region == Region::Head {
                head = true;
            } else if c.damage > 0.0 {
                body = true;
            }
            if c.killed {
                self.victim = self.portrait(c.agent);
                kills.push((c, left < 1.0));
            }
        }
        self.hit_parts(bullets, damage);
        if head || body {
            self.hit_sound(head);
        }
        if !kills.is_empty() {
            self.done.push(Done::Kills(kills, head));
        }
    }

    fn impact(&mut self, b: &Bullet, touch: &Touch, worn: Option<&WeaponEffects>) -> bool {
        if self.impacts.file().is_none() {
            return false;
        }
        (self.impacts).wall(b.from, b.dir, touch, &self.weapon, &self.skin, worn);
        if self.has_sound {
            (self.surfaces).impact(&mut self.sound, touch.kind, touch.surface, touch.dist, 0.0);
        }
        true
    }

    fn crosses(&mut self, world: &World, from: Vec3, dir: Vec3, range: f32) -> BulletPath {
        match self.impacts.file() {
            Some(f) => cross_walls(world, from, dir, range, f.walls(), f.force(&self.weapon)),
            None => {
                let force = BulletForce::default();
                cross_walls(world, from, dir, range, &WallRules::default(), force)
            }
        }
    }

    fn swing(&mut self, swing: &KnifeSwing, which: usize) {
        self.done.push(Done::Swing(*swing, which));
    }

    fn kill(&mut self, turn: i32, head: bool, state: i32) -> bool {
        let Some(b) = &mut self.banner else {
            return false;
        };
        let victim = self.victim.as_ref();
        b.show(&mut self.sound, turn, head, state, self.time, victim)
    }

    fn speak(&mut self, line: &Arc<SoundEvent>, priority: i32) {
        let how = Manner {
            priority,
            waits: priority >= 3,
            ..Default::default()
        };
        (self.narrator).speak(&mut self.sound, line.clone(), how);
    }
}

impl App {
    pub(super) fn start_bots(&mut self) {
        let Some(skeleton) = self.skeleton.take() else {
            return;
        };
        let wait = self.options.waits;
        let b = &mut self.fight.bots;
        b.fixed_spots = self.level.bot_spots.clone();
        b.fixed_yaw = self.level.bot_yaw;
        b.arm(&self.stats);
        b.init(skeleton, Vec::new());
        let living = (self.mode.bot_rules(&self.settings, true)).living as usize;
        let Some(l) = &mut self.fight.look else {
            return;
        };
        l.agents.step(&[], living, wait);
        if self.options.bots > 0 {
            self.set_bots(self.options.bots);
        }
        let Some(l) = &mut self.fight.look else {
            return;
        };
        // the first time, or after a new agent came to the game
        if l.agents.known() < self.agents.len().max(1) {
            let data = self.data_text();
            self.reads.agents.start(&["agents", &data]);
        }
    }

    /// On maps of our own the bots of a free game leave some time: they appear further away, and only then look around.
    pub(super) fn bot_rules(&self, player_alive: bool) -> BotRules {
        let mut r = self.mode.bot_rules(&self.settings, player_alive);
        if self.is_sheltered_map() {
            r.dist_min = r.dist_min.max(1400.0);
            r.dist_max = r.dist_max.max(4500.0);
            r.respawn = 2.5;
            r.grace = 1.5;
        }
        r
    }

    fn is_sheltered_map(&self) -> bool {
        self.options.own_weapons && self.level.map.is_some() && self.fight.drill.is_none()
    }

    pub(super) fn bots_active(&self) -> bool {
        let living = self.fight.bots.rules.living as usize;
        (self.fight.look.as_ref()).is_some_and(|l| l.agents.ready(living))
            && self.mode.has_bots(&self.settings)
    }

    pub(super) fn restart_bots(&mut self) {
        self.chat_match();
        (self.life, self.full_armor) = (FULL_LIFE, FULL_LIFE - 100.0);
        self.deaths = 0;
        self.match_time = 0.0;
        self.stood_at = 0.0;
        self.fight.score = Scoreboard::default();
        if let Some(h) = &mut self.hud {
            h.clear();
        }
        self.fight.narrator.silence(&mut self.sound);
        self.narration = crate::modes::narration::Narration::new(self.chance());
        self.waits_to_start = true;
        self.reset_parts();
        let seed = self.chance();
        self.fight.bots.reset(seed);
        self.set_up_deathmatch();
        self.set_up_rounds();
        let seed = self.chance();
        if let Some(d) = &mut self.fight.drill {
            d.reset(seed, self.level.world());
        }
        self.stand_up();
        self.stand_up_for_round();
    }

    /// Its own key: everything from the start, with the 3, 2, 1.
    pub fn restart_drill(&mut self) {
        self.stop_round_sounds();
        self.back_to_start();
        self.restart_bots();
        self.clear_kills();
    }

    /// What the skins ask about the match is the same for the weapon and for the knife.
    pub(super) fn tell_match(&mut self, change: impl FnOnce(&mut Match)) {
        change(&mut self.weapon.game);
        self.knife.game = self.weapon.game.clone();
    }

    pub(super) fn clear_kills(&mut self) {
        self.weapon.clear_kills();
        self.tell_match(|_| {});
    }

    /// The skins, the banners and the kills on the corner count the streak: when it is lost, all of them start again from the first kill.
    pub(super) fn drill_kills(&mut self) {
        let Some(d) = &self.fight.drill else { return };
        let (number, remaining) = (d.number(), d.remaining());
        if number < self.drill_streak {
            self.weapon.clear_kills();
            self.tell_match(|m| (m.total, m.in_round) = (number, number));
        }
        self.drill_streak = number;
        // the last one of a round, for the skins with a finisher
        let last = remaining == 1;
        if remaining >= 0 && self.weapon.game.last != last {
            self.tell_match(|m| m.last = last);
        }
    }

    pub(super) fn back_to_start(&mut self) {
        self.drop_defuse(false);
        self.player = self.level.start;
        (self.previous_player, self.shown) = (self.player, self.player);
        self.yaw = self.level.start_yaw;
        self.pitch = 0.0;
        self.fight.bots.rise();
        self.refill_abilities();
    }

    pub(super) fn respawn(&mut self) {
        self.back_to_start();
        self.come_back_elsewhere();
        self.stood_at = self.match_time;
        (self.life, self.full_armor) = (FULL_LIFE, FULL_LIFE - 100.0);
        self.reset_parts();
        let b = &mut self.fight.bots;
        b.list.clear();
        b.shots.clear();
        b.steps.clear();
        if let Some(d) = &mut self.fight.drill {
            d.player_back(self.level.world());
        }
        if self.weapon.is_ready() {
            self.weapon.reset();
        }
    }

    /// On maps of our own, whoever fell in a free game comes back at another sheltered place.
    fn come_back_elsewhere(&mut self) {
        if !self.is_sheltered_map() {
            return;
        }
        if let (true, Some(w)) = (self.shelters.is_empty(), &self.ways) {
            self.shelters = starts::find(self.level.world(), w, self.level.start.pos);
        }
        let which = self.chance() as usize % self.shelters.len().max(1);
        let Some(s) = self.shelters.get(which) else {
            return;
        };
        self.player.pos = s.feet + up(1.0);
        self.yaw = s.yaws.first().copied().unwrap_or(0.0);
        (self.previous_player, self.shown) = (self.player, self.player);
    }

    /// The kill sound, and what the skin says with it, belong to the banner: with the banner off the kill only counts.
    pub(super) fn shows_banner(&self) -> bool {
        let s = &self.settings;
        let on = if self.fight.rhythm.is_some() {
            s.music_banner
        } else {
            s.kill_banner
        };
        on > 0.0
    }

    /// `by_ability`: something else killed, not the weapon.
    pub(super) fn celebrate_kill(&mut self, knife: bool, head: bool, by_ability: bool) {
        let loops = self.settings.loop_kills > 0.0;
        let victim = self.fight.victim.clone();
        self.tell_match(|m| (m.loops, m.victim) = (loops, victim));
        let shows = self.shows_banner();
        let by = if knife {
            &mut self.knife
        } else {
            &mut self.weapon
        };
        if shows {
            by.kill_sound(&mut self.sound, &mut self.fight, head, by_ability);
        } else {
            by.silent_kill();
        }
        if knife {
            self.weapon.game = self.knife.game.clone();
        } else {
            self.knife.game = self.weapon.game.clone();
        }
        if !by_ability && let Some(a) = &mut self.abilities {
            a.killed(false);
        }
    }

    pub(super) fn feed_kill(&mut self, hit: &Hit, weapon: &str, wall: bool) {
        let kill = Kill {
            killer: self.fighter(-1),
            victim: self.fighter(hit.agent),
            weapon: weapon.into(),
            head: hit.region == Region::Head,
            wall,
            in_round: self.weapon.game.in_round,
        };
        if let Some(h) = &mut self.hud {
            h.killed(kill, self.time);
        }
    }

    /// What the last shots and swings left to do.
    pub(super) fn after_shots(&mut self) {
        for d in std::mem::take(&mut self.fight.done) {
            match d {
                Done::Part(part, force) => {
                    (self.parts).damage(self.level.world_mut(), part, force);
                }
                Done::Kills(kills, head) => {
                    self.celebrate_kill(false, head, false);
                    let name = self.weapon.name().to_string();
                    for (hit, wall) in &kills {
                        self.feed_kill(hit, &name, *wall);
                    }
                    for (i, (hit, _)) in kills.iter().enumerate() {
                        self.narrate_kill(hit, false, (kills.len() - 1 - i) as i32);
                    }
                    self.life = self.mode.life_after_kill(self.life, &self.settings);
                    self.reward_kills(kills.len());
                }
                Done::Swing(g, which) => self.knife_swing(&g, which),
                Done::Judged(Judgement::Perfect) => self.hit_sound(true),
                Done::Judged(Judgement::Ok) => self.hit_sound(false),
                Done::Judged(_) => {}
            }
        }
    }

    fn knife_swing(&mut self, g: &KnifeSwing, which: usize) {
        let (eye, dir) = (self.knife_eye, self.knife_dir);
        let f = &mut self.fight;
        let (c, at) = if f.active {
            let pilot = pilot(&mut f.drill);
            (f.bots).strike(eye, dir, g, self.level.world(), f.alpha, pilot)
        } else {
            (Hit::default(), Vec3::default())
        };
        if !c.found {
            let i = (self.level.world()).raycast(eye, eye + dir * g.range, false);
            if i.found {
                self.knife.struck();
                let away = g.range * i.t;
                let n = if dot(i.n, dir) > 0.0 { i.n * -1.0 } else { i.n };
                let skin = self.knife.skin_color();
                (f.impacts).swing(eye + dir * away, n, dir, which as i32, &skin);
                if f.has_sound {
                    let event = self.knife.hit_sound().map_or("", |e| &e.name);
                    (f.surfaces).knife(&mut f.sound, event, i.surface, away);
                }
                if let Ok(part) = usize::try_from(i.part) {
                    (self.parts).damage(self.level.world_mut(), part, g.damage);
                }
            }
            return;
        }
        self.knife.struck();
        f.score.kill(&c);
        f.hit_effect(&c, at, dir, 1.0);
        f.hit_sound(false);
        if c.killed {
            f.victim = f.portrait(c.agent);
            self.celebrate_kill(true, false, false);
            self.feed_kill(&c, KNIFE, false);
            self.narrate_kill(&c, true, 0);
            self.life = self.mode.life_after_kill(self.life, &self.settings);
            self.reward_kills(1);
        }
    }

    /// From -1 (left) to 1 (right) of who looks ahead.
    pub(super) fn side_of(&self, from: Vec3, ear: Vec3) -> f32 {
        side(self.yaw, from, ear)
    }

    /// Nothing muffles while the ways of the map are still being found.
    fn detour_to(&self, at: Vec3, ear: Vec3) -> f32 {
        (self.ways.as_ref()).map_or(0.0, |w| w.detour(self.level.world(), ear, at))
    }

    pub(super) fn hear_steps(&mut self, ear: Vec3) {
        let steps = std::mem::take(&mut self.fight.bots.steps);
        if !self.has_sound {
            return;
        }
        for s in steps {
            let body = self.fight.look.as_ref().and_then(|l| l.agents.at(s.agent));
            let Some(body) = body.cloned() else { continue };
            let side = self.side_of(s.at, ear);
            let detour = self.detour_to(s.at + up(60.0), ear);
            let surface = self.surface_under(s.at, self.ground_surface);
            self.fight.surfaces.step_of(
                &mut self.sound,
                &body.file,
                s.foot,
                surface,
                length(s.at - ear),
                side,
                detour,
            );
        }
    }

    /// What the body of the player falls with: the knife leaves its place to the weapon on the back.
    fn gun_in_hand(&self) -> BotGun {
        let name = match self.hand {
            h @ 0..2 => &self.loadout[h],
            _ if self.loadout[0].is_empty() => &self.loadout[1],
            _ => &self.loadout[0],
        };
        let gun = BotGun::all().iter().copied().find(|g| g.name() == name);
        gun.unwrap_or(BotGun::all()[0])
    }

    /// `dir`: where the blow goes.
    pub(super) fn die(&mut self, region: Region, dir: Vec3) {
        self.deaths += 1;
        if let Some(d) = &mut self.fight.drill {
            d.player_died();
        }
        self.died_at = self.time;
        if self.uses_abilities()
            && let Some(a) = &mut self.abilities
        {
            a.drop_all();
        }
        let gun = self.gun_in_hand();
        let f = &mut self.fight;
        let body = f.look.as_ref().and_then(|l| l.agents.at(PLAYER));
        let (agent, which) = body.map_or((-1, 0), |b| (PLAYER, b.body));
        (f.bots).fall(
            &self.player,
            self.yaw,
            self.pitch,
            gun,
            region,
            dir,
            agent,
            which,
        );
        // another life, another round
        self.tell_match(|m| m.in_round = 0);
    }

    pub(super) fn suffer(&mut self, eye: Vec3) {
        for b in std::mem::take(&mut self.fight.bots.shots) {
            self.suffer_shot(&b, eye);
        }
    }

    fn suffer_shot(&mut self, b: &BotShot, eye: Vec3) {
        let d = b.from - eye;
        let n = length(d).max(1.0);
        let gun = b.gun;
        let Some(look) = self.fight.look.as_ref().map(|l| l.look.clone()) else {
            return;
        };
        if self.has_sound {
            let (e, curves) = &look.shot[gun as usize];
            let side = self.side_of(b.from, eye);
            let muffle = (self.fight.surfaces).shot_muffle(self.detour_to(b.from, eye));
            self.sound.play_distant(e, curves, n, side, &muffle);
        }
        if let Ok(part) = usize::try_from(b.part) {
            return (self.parts).damage(self.level.world_mut(), part, b.damage);
        }
        let mate = self.is_mate(b.who);
        if !mate
            && !look.is_silenced(gun)
            && let Some(h) = &mut self.hud
        {
            h.danger(b.who as i32, b.from, self.time);
        }
        // who shoots without seeing leaves its marks on the wall: they say where the shots come through
        if b.blind
            && let Some(crosses) = self.fight.bots.crosses.clone()
        {
            let path = crosses(self.level.world(), b.from, b.dir, b.dist + 600.0, gun);
            for touch in &path.touches {
                let f = &mut self.fight;
                (f.impacts).wall(b.from, b.dir, touch, gun.name(), "", None);
                let at = b.from + b.dir * touch.dist;
                if f.has_sound {
                    let (off, side) = (length(at - eye), side(self.yaw, at, eye));
                    (f.surfaces).impact(&mut f.sound, touch.kind, touch.surface, off, side);
                }
            }
        }
        // the bullets that the others hit each other with are seen too
        if let Some(s) = &b.struck
            && length(s.at - eye) < 6000.0
        {
            let hit = Hit {
                found: true,
                killed: s.killed,
                region: s.region,
                dist: b.dist,
                who: s.who as i32,
                ..Default::default()
            };
            self.fight.hit_effect(&hit, s.at, b.dir, 1.0);
        }
        if b.damage <= 0.0 || self.life <= 0.0 {
            return;
        }
        const SHELTERED: f64 = 3.0; // seconds of each life on them
        let fresh = self.match_time - self.stood_at < SHELTERED;
        let safe = match (self.deathmatch(), self.rounds()) {
            (Some(d), _) => d.is_safe(),
            (_, Some(d)) => d.is_safe(),
            _ => self.is_sheltered_map() && fresh,
        };
        if safe {
            return;
        }
        self.life -= b.damage;
        self.player.tag(if b.wall {
            Tag::ThroughWall
        } else {
            Tag::Bullet
        });
        if let Some(h) = &mut self.hud {
            h.hurt(b.from, self.time);
        }
        if self.narrates() {
            let lines = if self.life > 0.0 {
                self.narration.hurt(b.damage)
            } else {
                self.narration.died()
            };
            self.fight.narrator.say(&mut self.sound, &lines);
        }
        if self.life <= 0.0 {
            if let Some(d) = self.deathmatch_mut() {
                d.killed_by(b.who);
            }
            if let Some(d) = self.rounds_mut() {
                d.killed_by(b.who);
            }
            self.die(b.region, d * (-1.0 / n));
            self.chat_death(b);
            let kill = Kill {
                killer: self.fighter(b.agent),
                victim: self.fighter(-1),
                weapon: gun.name().into(),
                head: b.region == Region::Head,
                wall: b.wall,
                in_round: 0,
            };
            if let Some(h) = &mut self.hud {
                h.killed(kill, self.time);
            }
        }
    }

    /// Of a bot; -1: the player.
    pub(super) fn fighter(&self, agent: i32) -> Fighter {
        if agent < 0 {
            return Fighter {
                name: "You".into(),
                face: self.agent.clone(),
                me: true,
                side: None,
            };
        }
        let body = self.fight.look.as_ref().and_then(|l| l.agents.at(agent));
        match body {
            Some(a) => Fighter {
                name: self.name_of(&a.file),
                face: a.file.clone(),
                me: false,
                side: None,
            },
            None => Fighter {
                name: "Bot".into(),
                ..Default::default()
            },
        }
    }
}

pub(super) fn side(yaw: f32, from: Vec3, ear: Vec3) -> f32 {
    let d = from - ear;
    (-d.x * yaw.sin() + d.y * yaw.cos()) / length(d).max(1.0)
}

/// Where somebody looks.
pub(super) fn look(yaw: f32, pitch: f32) -> Vec3 {
    vec3(
        yaw.cos() * pitch.cos(),
        yaw.sin() * pitch.cos(),
        pitch.sin(),
    )
}
