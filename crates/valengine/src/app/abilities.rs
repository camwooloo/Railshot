//! The abilities in the hands of whoever plays: their keys, what they do to the movement and to the weapon, and who they hit.
use crate::abilities::own_view::OwnView;
use crate::abilities::view::{self, AbilityLook, AbilityView};
use crate::abilities::{ABILITIES, AbilityInput, AbilityShot, Blast, kit_of};
use crate::app::combat::{look, pilot, side};
use crate::app::jobs::Later;
use crate::app::{App, is_current};
use crate::audio::narrator::Manner;
use crate::bots::Hit;
use crate::bots::pose::Region;
use crate::math::{DEGREES, cross, dot, length, up};
use crate::modes::game_mode::FULL_LIFE;
use crate::physics::collision::Veil;
use crate::player::movement::{Command, STEP};
use crate::settings::keys::Action;
use crate::spike::view::Ear;
use crate::ui::game::abilities::{Abilities, Slot};
use crate::weapons::stats::Damage;
use crate::weapons::weapon::Draw;
use std::sync::Arc;

const DAGGER_RANGE: f32 = 10000.0;
const DAGGER: &str = "Jett:X";
const CHARGE: &str = "own:3";
const KEYS: [Action; ABILITIES] = [
    Action::AbilityC,
    Action::AbilityQ,
    Action::AbilityE,
    Action::Ultimate,
];

/// Ability_Wushu_X_Dagger_Production: the same at any distance.
fn dagger_damage() -> Damage {
    Damage {
        distance: vec![1.0, 0.0, 50.0, 0.0, 0.0],
        regions: [1.0, 3.0, 0.85],
    }
}

impl App {
    /// Not with the main menu open.
    pub(super) fn uses_abilities(&self) -> bool {
        self.abilities.is_some()
            && self.editor.is_none()
            && !self.level.is_menu
            && self.level.screen.is_none()
    }

    /// The weapon is away.
    pub(super) fn ability_in_hand(&self) -> bool {
        self.uses_abilities() && self.abilities.as_ref().is_some_and(|a| a.takes_hands())
    }

    /// Read from the game once, in the background.
    pub(super) fn poll_abilities(&mut self) {
        const LOST: &str = "could not be read from the game";
        if self.abilities_of != self.agent {
            self.abilities_of = self.agent.clone();
            if let Some(v) = &mut self.ability_view {
                v.quiet(&mut self.sound);
            }
            self.ability_view = None;
            self.ability_loading = Later::default();
            let own = self.options.own_weapons;
            self.abilities = kit_of(&self.agent, own);
            if own && self.own_view.is_none() {
                self.own_view = Some(OwnView::new(&self.options.data));
            }
            self.errors.abilities.clear();
            if std::mem::take(&mut self.ability_took) {
                self.unholster_hand(Draw::Normal);
            }
        }
        if self.reads.abilities.ended(self.time, 0.5) == Some(false) {
            self.errors.abilities = LOST.into();
        }
        match self.ability_loading.take(self.options.waits) {
            Some(Ok(l)) => {
                self.ability_view = Some(AbilityView::new(&self.painting, Arc::new(l)));
            }
            Some(Err(e)) => self.errors.abilities = e,
            None => {}
        }
        if !self.uses_abilities()
            || self.ability_view.is_some()
            || self.own_view.is_some()
            || self.ability_loading.is_going()
            || self.reads.abilities.reading
            || !self.errors.abilities.is_empty()
            || !self.has_weapons
        {
            return;
        }
        let Some(a) = &self.abilities else { return };
        let file = self.options.data.join(a.file());
        if is_current(&file, view::VERSION) {
            let painting = self.painting.clone();
            self.ability_loading = Later::new(move || AbilityLook::read(&painting, &file));
        } else {
            let (agent, file) = (self.agent.clone(), file.to_string_lossy());
            if !(self.reads.abilities).start(&["abilities", &agent, &file]) {
                self.errors.abilities = LOST.into();
            }
        }
    }

    pub(super) fn refill_abilities(&mut self) {
        let Some(a) = &mut self.abilities else { return };
        self.ability_clicks = AbilityInput::default();
        a.refill();
        let still = a.takes_hands();
        if std::mem::take(&mut self.ability_took) && !still {
            self.unholster_hand(Draw::Normal);
        }
    }

    /// Once per frame, before the steps: a click waits for the step that will use it.
    pub(super) fn ability_keys(&mut self) {
        let (k, to) = (&self.keys, &mut self.ability_clicks);
        for (i, a) in KEYS.into_iter().enumerate() {
            to.down[i] = k.held[a];
            to.clicked[i] |= k.clicked[a];
        }
        let leave = [
            Action::Primary,
            Action::Secondary,
            Action::Melee,
            Action::LastWeapon,
            Action::NextWeapon,
            Action::PreviousWeapon,
        ];
        to.leaves |= leave.into_iter().any(|a| k.clicked[a]);
        // the click that chose something in a menu does not throw a knife
        let holds = self.fight.drill.as_ref().is_some_and(|d| d.holds());
        let shoots = self.trigger_released && !self.ui.shop_open && !holds;
        to.fire = shoots && k.valid[Action::Fire];
        to.burst = shoots && k.valid[Action::Aim];
    }

    pub(super) fn push_abilities(&self, c: &mut Command, step: f32) {
        c.jump_held = self.keys.held[Action::Jump] && self.alive;
        if self.uses_abilities()
            && self.alive
            && let Some(a) = &self.abilities
        {
            a.push(c, &self.player, self.level.world(), step);
        }
    }

    /// After each step of the movement.
    pub(super) fn step_abilities(&mut self, c: &Command) {
        if !self.uses_abilities() {
            return;
        }
        let mut input = self.ability_clicks.clone();
        self.ability_clicks.clicked = Default::default();
        self.ability_clicks.leaves = false;
        let holds = self.fight.drill.as_ref().is_some_and(|d| d.holds());
        if !self.alive || self.defuse.since.is_some() || holds {
            input = AbilityInput::default();
        }
        input.eye = self.player.pos + up(self.player.eye);
        input.look = look(self.yaw, self.pitch);
        input.moves = *c;
        input.hurt = self.life < FULL_LIFE;
        self.level.veils().clear();
        let Some(a) = &mut self.abilities else { return };
        a.kit_mut().endless = self.settings.endless_abilities > 0.0;
        let was_quick = a.blocks_weapons();
        a.step(&input, &self.player, self.level.world(), STEP);
        let clouds = a.kit().clouds.iter().filter(|s| s.left() > 0.0);
        self.level.veils().extend(clouds.map(|s| Veil {
            center: s.center,
            radius: s.radius(),
        }));
        let heals = std::mem::take(&mut a.kit_mut().heals);
        if heals > 0.0 && self.life > 0.0 {
            self.life = (self.life + heals).min(FULL_LIFE);
        }
        let takes = a.takes_hands();
        if takes == std::mem::replace(&mut self.ability_took, takes) {
            return;
        }
        if takes {
            self.store_hand();
            self.ability_hand = self.hand;
            if self.settings.auto_equip > 0.0 {
                self.pick_strongest();
            }
            return;
        }
        self.unholster_hand(if was_quick { Draw::Quick } else { Draw::Normal });
    }

    /// The knives that left in the last steps, and what is seen and heard of everything.
    pub(super) fn play_abilities(&mut self) {
        if !self.uses_abilities() {
            return;
        }
        let active = self.bots_active();
        let (yaw, eye) = (self.yaw, self.camera.eye);
        let side = |from| side(yaw, from, eye);
        let Some(a) = &mut self.abilities else { return };
        let loud = |n: &str| {
            ["updraft", "dash.right", "dash.reverse"].contains(&n)
                || n.starts_with("dash.f")
                || n.starts_with("dash.l")
        };
        for _ in a.kit().events.iter().filter(|e| loud(e.name)) {
            if active && let Some(p) = pilot(&mut self.fight.drill) {
                p.heard(self.player.pos);
            }
        }
        if let Some(v) = &mut self.own_view {
            let ear = Ear {
                at: eye,
                side: &side,
                dt: self.dt,
            };
            v.update(a.kit_mut(), &mut self.sound, &ear, self.shown.pos);
        } else if let Some(v) = &mut self.ability_view {
            let ear = Ear {
                at: eye,
                side: &side,
                dt: self.dt,
            };
            v.update(&mut **a, &mut self.sound, &ear, self.fight.alpha);
        } else {
            a.kit_mut().events.clear();
        }
        let shots = std::mem::take(&mut a.kit_mut().shots);
        let blasts = std::mem::take(&mut a.kit_mut().blasts);
        let said = (self.ability_view.as_mut()).map_or(Vec::new(), |v| std::mem::take(&mut v.said));
        if self.narrates() {
            for l in said {
                let how = Manner {
                    priority: l.priority,
                    waits: false,
                    delay: l.delay,
                    patience: l.patience,
                };
                (self.fight.narrator).speak(&mut self.sound, l.sound, how);
            }
        }
        for s in shots {
            self.throw_knives(&s);
        }
        for b in blasts {
            self.feel_blast(&b);
        }
    }

    /// Of the charge: on the bots, on whoever threw it and on what can break.
    fn feel_blast(&mut self, b: &Blast) {
        let mut dead = Vec::new();
        if self.bots_active() && !self.fight.waits() {
            let f = &mut self.fight;
            let mut p = pilot(&mut f.drill);
            if let Some(p) = &mut p {
                p.heard(b.at);
            }
            let hits = f.bots.explode(b, self.level.world(), p);
            for (hit, at) in hits {
                f.hit_effect(
                    &hit,
                    at,
                    (at - b.at) * (1.0 / length(at - b.at).max(1.0)),
                    1.0,
                );
                if hit.killed {
                    dead.push(hit);
                }
            }
        }
        self.killed_by_ability(&dead, CHARGE);
        let middle = self.player.pos + up(self.player.height / 2.0);
        let d = middle - b.at;
        let away = length(d);
        if self.life <= 0.0 || away > b.radius || !self.level.world().is_open(b.at, middle) {
            return;
        }
        // nobody throws it at their own feet to jump higher
        self.life -= b.damage(away) * 0.5;
        if let Some(h) = &mut self.hud {
            h.hurt(b.at, self.time);
        }
        if self.life <= 0.0 {
            self.die(Region::Body, d * (1.0 / away.max(1.0)));
        }
    }

    fn throw_knives(&mut self, s: &AbilityShot) {
        let damage = dagger_damage();
        let (x, y) = (s.dir, self.flat_right());
        let z = cross(x, y);
        let eye = self.camera.eye;
        let active = self.bots_active() && !self.fight.waits();
        let mut dead: Vec<Hit> = Vec::new();
        let (mut head, mut body, mut fresh) = (false, false, true);
        for k in 0..s.count {
            // in a burst, one in the middle and the others around it
            let turn = if s.count > 1 && k > 0 {
                std::f32::consts::TAU * (k - 1) as f32 / (s.count - 1) as f32
            } else {
                0.0
            };
            let off = if k > 0 { s.spread * DEGREES } else { 0.0 };
            let dir = x + (y * turn.cos() + z * turn.sin()) * off.tan();
            let dir = dir * (1.0 / length(dir));
            let world = self.level.world();
            let wall = world.raycast(eye, eye + dir * DAGGER_RANGE, false);
            let until = if wall.found {
                wall.t * DAGGER_RANGE
            } else {
                DAGGER_RANGE
            };
            let f = &mut self.fight;
            let hit = if active {
                let p = pilot(&mut f.drill);
                (f.bots).shoot(eye, dir, until, &damage, f.alpha, None, s.count > 1, p)
            } else {
                Hit::default()
            };
            f.score.shot(&hit, std::mem::take(&mut fresh));
            let reach = if hit.found { hit.dist } else { until };
            if let Some(v) = &mut self.ability_view {
                v.flies(s.first + k + 1, eye + dir * reach, !hit.found && wall.found);
            }
            if hit.found {
                f.hit_effect(&hit, eye + dir * hit.dist, dir, 1.0);
                if hit.damage > 0.0 && hit.region == Region::Head {
                    head = true;
                } else if hit.damage > 0.0 {
                    body = true;
                }
                if hit.killed {
                    dead.push(hit);
                }
            } else if wall.found {
                let n = if dot(wall.n, dir) > 0.0 {
                    wall.n * -1.0
                } else {
                    wall.n
                };
                f.impacts.swing(eye + dir * until, n, dir, 0, "");
                if f.has_sound {
                    f.surfaces.knife(&mut f.sound, "", wall.surface, until);
                }
                if let Ok(part) = usize::try_from(wall.part) {
                    let force = damage.at(until, 0);
                    (self.parts).damage(self.level.world_mut(), part, force);
                }
            }
        }
        if (head || body) && self.has_sound {
            self.fight.hit_sound(head);
        }
        self.killed_by_ability(&dead, DAGGER);
    }

    fn killed_by_ability(&mut self, dead: &[Hit], with: &str) {
        if dead.is_empty() {
            return;
        }
        for (i, hit) in dead.iter().enumerate() {
            self.fight.victim = self.fight.portrait(hit.agent);
            self.celebrate_kill(false, hit.region == Region::Head, true);
            self.feed_kill(hit, with, false);
            self.narrate_kill(hit, false, (dead.len() - 1 - i) as i32);
            if let Some(a) = &mut self.abilities {
                a.killed(true);
            }
        }
        self.life = self.mode.life_after_kill(self.life, &self.settings);
    }

    pub(super) fn hud_abilities(&mut self) {
        if !self.uses_abilities() {
            return;
        }
        let slot_keys = KEYS.map(|a| self.key_of(a));
        let uses = [Action::Fire, Action::Aim].map(|a| self.key_of(a));
        let (Some(a), Some(h)) = (&self.abilities, &mut self.hud) else {
            return;
        };
        let kit = a.kit();
        h.draw_abilities(&Abilities {
            agent: if self.own_view.is_some() {
                "own".into()
            } else {
                self.agent.clone()
            },
            slots: std::array::from_fn(|k| {
                let s = &kit.slots[k];
                Slot {
                    charges: s.charges,
                    most: s.most,
                    ready: s.ready,
                    held: s.held,
                    key: slot_keys[k],
                    wait: s.wait,
                }
            }),
            uses,
            points: kit.ultimate.now,
            points_most: kit.ultimate.most,
            // the kills only count while the ability is spent
            kills: (!kit.slots[crate::abilities::E].ready).then_some(kit.recharge.now),
            kills_needed: kit.recharge.needed,
            left: (kit.timer.whole > 0.0).then(|| kit.timer.left / kit.timer.whole),
        });
        if self.ability_in_hand()
            && let (Some(a), Some(h)) = (&self.abilities, &mut self.hud)
            && a.kit().ammo >= 0
        {
            h.draw_ammo(DAGGER, a.kit().ammo, a.kit().magazine, -1, false);
        }
    }
}
