//! The spike in the hands of whoever plays: defusing it, what its explosion does and what the screen says about it.
use crate::app::combat::{pilot, side};
use crate::app::jobs::Later;
use crate::app::{App, is_current};
use crate::bots::pose::Region;
use crate::math::{length, up};
use crate::player::movement::{Command, STEP};
use crate::settings::keys::Action;
use crate::spike::view::{self, Ear, SpikeLook, SpikeView};
use crate::spike::{Spike, SpikeState};
use crate::weapons::weapon::Draw;
use std::sync::Arc;

/// Seconds since it began, and since it was let go.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Defuse {
    pub since: Option<f32>,
    pub leaves: Option<f32>,
}

impl App {
    pub(super) fn spike_here(&mut self) -> Option<&mut Spike> {
        self.fight.drill.as_mut()?.spike()
    }

    /// Read from the game once, in the background, and from the disk only when a drill has one.
    pub(super) fn poll_spike(&mut self) {
        const LOST: &str = "could not be read from the game";
        if self.reads.spike.ended(self.time, 0.5) == Some(false) {
            self.errors.spike = LOST.into();
        }
        match self.spike_loading.take(self.options.waits) {
            Some(Ok(l)) => {
                self.spike_view = Some(SpikeView::new(&self.painting, Arc::new(l)));
            }
            Some(Err(e)) => self.errors.spike = e,
            None => {}
        }
        if self.spike_view.is_some()
            || self.spike_loading.is_going()
            || self.reads.spike.reading
            || !self.errors.spike.is_empty()
            || !self.has_weapons
            || self.options.own_weapons // ours is drawn in `app::rounds`
            || self.spike_here().is_none()
        {
            return;
        }
        let file = self.options.data.join("Spike.spike");
        if is_current(&file, view::VERSION) {
            let painting = self.painting.clone();
            self.spike_loading = Later::new(move || SpikeLook::read(&painting, &file));
        } else if !(self.reads.spike).start(&["spike", &file.to_string_lossy()]) {
            self.errors.spike = LOST.into();
        }
    }

    fn can_defuse(&mut self) -> bool {
        let (feet, stands) = (self.player.pos, self.alive && self.player.on_ground);
        let holds = self.fight.drill.as_ref().is_some_and(|d| d.holds());
        self.spike_here().is_some_and(|s| {
            !s.ours() && s.state() == SpikeState::Planted && stands && !holds && s.reaches(feet)
        })
    }

    /// Before each step of the movement: whoever is defusing stays crouched where it is.
    pub(super) fn hold_defuse(&mut self, c: &mut Command) {
        if !self.keys.valid[Action::Spike]
            || self.ui.shop_open
            || self.defuse.leaves.is_some()
            || !(self.can_defuse() || self.may_plant())
        {
            self.let_defuse();
            return;
        }
        if self.defuse.since.is_none() {
            self.store_hand();
            if self.settings.auto_equip > 0.0 {
                self.pick_strongest();
            }
            if self.narrates()
                && !self.may_plant()
                && let Some(left) = self.spike_here().map(|s| s.left())
            {
                let lines = self.narration.defuse(left);
                self.fight.narrator.say(&mut self.sound, &lines);
            }
        }
        *self.defuse.since.get_or_insert(0.0) += STEP;
        (c.forward, c.side) = (0.0, 0.0);
        c.jump = false;
        c.crouch = true;
        if self.may_plant() {
            if let Some(d) = self.rounds_mut() {
                d.plant();
            }
        } else if let Some(s) = self.spike_here() {
            s.hold(Spike::PLAYER);
        }
    }

    /// The defuser goes down before the weapon comes back.
    fn let_defuse(&mut self) {
        if self.defuse.since.is_none() {
            return;
        }
        let Some(leaves) = &mut self.defuse.leaves else {
            self.defuse.leaves = Some(0.0);
            return;
        };
        *leaves += STEP;
        if *leaves >= SpikeView::LEAVES {
            self.drop_defuse(true);
        }
    }

    /// What was in the hand goes away for something else.
    pub(super) fn store_hand(&mut self) {
        let by = if self.hand == 2 {
            &mut self.knife
        } else {
            &mut self.weapon
        };
        by.store(&mut self.sound);
    }

    pub(super) fn unholster_hand(&mut self, draw: Draw) {
        let by = if self.hand == 2 {
            &mut self.knife
        } else {
            &mut self.weapon
        };
        by.unholster(draw);
    }

    /// "Auto-Equip Prioritizes: Strongest": the primary, or else the sidearm, comes back whatever was in the hand, after the spike and
    /// after an ability. Chosen as the hands are taken, so a weapon that has to be read from the disk is ready by the time they are free.
    pub(super) fn pick_strongest(&mut self) {
        let best = usize::from(self.loadout[0].is_empty());
        if self.hand == best || self.loadout[best].is_empty() || self.request.reading {
            return;
        }
        if super::slot_of(&self.wanted_weapon) == best {
            self.hand = best;
        } else {
            self.take(best);
        }
        self.change_hand();
        self.weapon.store(&mut self.sound);
    }

    /// The game draws what comes back with its instant equip: the short animation at double speed, ready in .15 to .25 s (.5 s on the
    /// Operator).
    pub(super) fn drop_defuse(&mut self, instant: bool) {
        if std::mem::take(&mut self.defuse).since.is_none() {
            return;
        }
        if let Some(v) = &mut self.spike_view {
            v.lower_hands();
        }
        self.trigger_released = false;
        self.unholster_hand(if instant { Draw::Instant } else { Draw::Normal });
    }

    /// Nothing stops the explosion, not even walls.
    pub(super) fn feel_explosion(&mut self) {
        let Some((radius, at)) = self.spike_here().map(|s| (s.blast(), s.pos())) else {
            return;
        };
        if radius <= 0.0 {
            return;
        }
        let (yaw, eye) = (self.yaw, self.camera.eye);
        let side = |from| side(yaw, from, eye);
        let ear = Ear {
            at: eye,
            side: &side,
            dt: self.dt,
        };
        if self.bots_active() {
            let f = &mut self.fight;
            let dead = f.bots.blast(at, radius, pilot(&mut f.drill));
            if let Some(v) = &mut self.spike_view {
                v.kills(&mut self.sound, &ear, &dead);
            }
        }
        let d = at - (self.player.pos + up(self.player.height / 2.0));
        let away = length(d);
        if self.life <= 0.0 || away > radius {
            return;
        }
        self.life = 0.0;
        if let Some(v) = &mut self.spike_view {
            v.kills_player(&mut self.sound);
        }
        self.die(Region::Body, d * (-1.0 / away.max(1.0)));
        if let Some(f) = &mut self.fight.bots.fallen {
            f.exists = false; // nothing is left of the body
        }
    }

    pub(super) fn see_spike(&mut self, runs: bool) {
        let (yaw, eye) = (self.yaw, self.camera.eye);
        let side = |from| side(yaw, from, eye);
        let ear = Ear {
            at: eye,
            side: &side,
            dt: self.dt,
        };
        let spike = self.fight.drill.as_mut().and_then(|d| d.spike());
        if let Some(v) = &mut self.spike_view {
            v.update(spike.as_deref(), runs, &mut self.sound, &ear);
        }
    }

    pub(super) fn hud_spike(&mut self) {
        let defuses = self.defuse.since.is_some() && self.defuse.leaves.is_none();
        let key = self.key_of(Action::Spike);
        if let Some(d) = self.rounds().filter(|d| d.may_plant()) {
            let part = d.planting().map(|p| p.1 / crate::rounds::PLANT);
            if let Some(h) = &mut self.hud {
                let part = part.filter(|_| defuses);
                h.draw_hold(key, "Hold to plant", "Planting", part, false);
            }
            return;
        }
        if !self.can_defuse() {
            return;
        }
        let progress = (self.spike_here())
            .map(|s| s.progress() / Spike::DEFUSE)
            .filter(|_| defuses);
        if let Some(h) = &mut self.hud {
            h.draw_hold(key, "Hold to defuse", "Defusing", progress, true);
        }
    }
}
