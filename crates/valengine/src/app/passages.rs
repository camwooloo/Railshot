//! The ropes and the portals of the map, and the wind of who falls into the void: the keys, and what is seen and heard of them.
use crate::app::App;
use crate::app::combat::pilot;
use crate::app::map_parts::Heard;
use crate::audio::Speaker;
use crate::audio::event::{Muffle, SoundEvent};
use crate::maps::file::{MapFile, Wind};
use crate::maps::map_use::cross;
use crate::maps::portals::Portals;
use crate::math::{Vec3, length, remainder, up, vec3};
use crate::player::movement::STEP;
use crate::settings::keys::Action;
use crate::skeleton::Matrix;
use std::sync::Arc;

const HOLD: &str = "Play_MVT_Ascender_Attach";
const LET_GO: &str = "Play_MVT_Ascender_Detach";
const GOES_UP: &str = "Play_MVT_Ascender_Loop_Up";
const GOES_DOWN: &str = "Play_MVT_Ascender_Loop_Down";
const WIND: &str = "Play_Char_Global_KillPlaneFalling_Lp";
const DIES: &str = "Play_Char_Global_KillPlaneFalling_Death";

/// The sounds of the portals, as they are in the file.
const OF_PLAYER: usize = 0;
const THROWN_IN: usize = 1;
const THROWN_OUT: usize = 2;

#[derive(Default)]
pub(super) struct Passages {
    /// Of the player and of what it throws.
    pub portals: Portals,
    portal_sounds: Heard,
    rope_sounds: Vec<Arc<SoundEvent>>,
    winds: Vec<Wind>,
    /// The one that was in the hands, and what it sounds like to go along it.
    held: Option<usize>,
    goes: Option<&'static str>,
    /// Seconds in the wind.
    wind: Option<f32>,
}

impl Passages {
    pub fn of(m: &mut MapFile) -> Self {
        let heard = std::mem::take(&mut m.portal_sounds).into_iter();
        let mut ropes = std::mem::take(&mut m.rope_sounds);
        for e in &mut ropes {
            // seconds, of the events
            e.goes = match e.name.as_str() {
                GOES_UP | GOES_DOWN => 0.2,
                WIND => 2.0,
                _ => e.goes,
            };
        }
        Self {
            portals: Portals::new(Arc::new(std::mem::take(&mut m.portals))),
            portal_sounds: heard.map(|s| (Arc::new(s.event), s.curves)).collect(),
            rope_sounds: ropes.into_iter().map(Arc::new).collect(),
            winds: std::mem::take(&mut m.winds),
            ..Default::default()
        }
    }

    fn sound(&self, name: &str) -> Option<&Arc<SoundEvent>> {
        self.rope_sounds.iter().find(|e| e.name == name)
    }
}

fn standing(at: Vec3, yaw: f32) -> Matrix {
    let (s, k) = yaw.sin_cos();
    #[rustfmt::skip]
    let m = [k, s, 0.0, 0.0, -s, k, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at.x, at.y, at.z, 1.0];
    m
}

impl App {
    /// The one in the hands, or the nearest that can be held.
    pub(super) fn rope_at_hand(&self) -> Option<usize> {
        let holds = self.fight.drill.as_ref().is_some_and(|d| d.holds());
        if !self.alive || self.editor.is_some() || self.defuse.since.is_some() || holds {
            return None;
        }
        let (j, world) = (&self.player, self.level.world());
        if j.rope.is_some() {
            return j.rope.filter(|_| j.may_let_go(world));
        }
        let middle = j.pos + up(j.height / 2.0);
        let all = world.ropes.iter().enumerate();
        let all = all.filter(|(_, r)| j.reaches(r));
        let all = all.map(|(k, r)| (r.nearest(middle).away, k));
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, k)| k)
    }

    /// Before the steps.
    pub(super) fn rope_key(&mut self) {
        let world = self.level.world();
        if !self.keys.clicked[Action::Use]
            || world.ropes.is_empty()
            || self.parts.at_hand(world, self.camera.eye).is_some()
        {
            return;
        }
        match self.rope_at_hand() {
            Some(_) if self.player.rope.is_some() => self.player.let_go(),
            Some(k) => self.player.hold_rope(k),
            None => {}
        }
    }

    fn rope_sound(&mut self, name: &str, repeats: bool) {
        if let Some(e) = self.passages.sound(name) {
            self.sound.play(e, 0.0, repeats);
        }
    }

    fn end_rope_sound(&mut self, name: &str) {
        if let Some(e) = self.passages.sound(name) {
            self.sound.stop(e);
        }
    }

    /// After the steps, whatever made it leave.
    pub(super) fn step_ropes(&mut self) {
        let world = self.level.world();
        if world.ropes.is_empty() && self.passages.winds.is_empty() {
            return;
        }
        let rope = self.player.rope;
        let least = rope.and_then(|k| world.ropes.get(k)).map(|r| r.walk);
        // the ropes go from the top down: forward along one is down, as the game itself counts it
        let speed = self.player.rope_speed;
        let goes = match least {
            Some(walk) if !self.slowly && speed.abs() > walk => {
                Some(if speed > 0.0 { GOES_DOWN } else { GOES_UP })
            }
            _ => None,
        };
        if rope != self.passages.held {
            if !self.slowly {
                self.rope_sound(if rope.is_some() { HOLD } else { LET_GO }, false);
            }
            self.passages.held = rope;
        }
        if goes != self.passages.goes {
            if let Some(before) = std::mem::replace(&mut self.passages.goes, goes) {
                self.end_rope_sound(before);
            }
            if let Some(now) = goes {
                self.rope_sound(now, true);
            }
        }
        self.bend_rope();
        self.hear_wind();
    }

    fn hear_wind(&mut self) {
        let middle = self.player.pos + up(self.player.height / 2.0);
        let falls = self.life > 0.0 && self.editor.is_none();
        let mut winds = self.passages.winds.iter().filter(|_| falls);
        let Some(wind) = winds.rfind(|w| w.zone.holds(middle)).copied() else {
            if self.passages.wind.take().is_some() {
                self.end_rope_sound(WIND);
            }
            return;
        };
        if self.passages.wind.is_none() {
            self.rope_sound(WIND, true);
        }
        // Aud_Velocity and DistanceToKillPlane: louder and sharper with the speed, and deeper on the way down
        const MOST: f32 = 5000.0;
        const CENTS: f32 = 600.0;
        let since = self.passages.wind.unwrap_or(0.0) + self.dt;
        self.passages.wind = Some(since);
        let fast = (-self.player.vel.z / MOST).clamp(0.0, 1.0);
        let high = ((self.player.pos.z - wind.floor) / MOST).clamp(0.0, 1.0);
        if let Some(e) = self.passages.sound(WIND) {
            let gain = fast * since.min(1.0);
            (self.sound).shape(e, &[gain], &[CENTS * (fast - high)], 0);
        }
    }

    /// FXC_Ascender_OnRope: what is near the eyes leaves the front of them in this time, and comes back in the same.
    fn bend_rope(&mut self) {
        const AHEAD: f32 = 20.0;
        const LEFT: f32 = -18.0;
        const TIME: f32 = 0.3;
        let Some(scene) = &mut self.scene else { return };
        let held = self.passages.held;
        if let Some(r) = held.and_then(|k| self.level.world().ropes.get(k)) {
            scene.bend.piece = r.piece.map_or(-1, |p| p as i32);
            scene.bend.up = r.up;
        }
        let share = if held.is_some() {
            self.shown.t_rope / TIME
        } else {
            1.0 - self.shown.t_off_rope / TIME
        };
        let (s, k) = self.yaw.sin_cos();
        let by = vec3(k * AHEAD - s * LEFT, s * AHEAD + k * LEFT, 0.0);
        scene.bend.by = by * share.clamp(0.0, 1.0);
    }

    /// The end of the fall.
    pub(super) fn end_fall(&mut self) {
        if self.passages.wind.take().is_none() {
            return;
        }
        if let Some(e) = self.passages.sound(WIND) {
            self.sound.shape(e, &[0.0], &[0.0], 0);
        }
        self.end_rope_sound(WIND);
        self.rope_sound(DIES, false);
    }

    fn portal_sound(&mut self, which: usize, at: Vec3, own: bool) {
        let eye = self.camera.eye;
        let (dist, side) = (length(at - eye), self.side_of(at, eye));
        let Some((e, curves)) = self.passages.portal_sounds.get(which) else {
            return;
        };
        if own {
            self.sound.play(e, 0.0, false);
        } else {
            (self.sound).play_distant(e, curves, dist, side, &Muffle::default());
        }
    }

    /// In each step of the movement, after it.
    pub(super) fn step_portals(&mut self) {
        let thrown = match &self.abilities {
            Some(a) if self.uses_abilities() => a.kit().thrown.len(),
            _ => 0,
        };
        let all = self.passages.portals.all.clone();
        for i in 0..thrown {
            let Some(a) = &mut self.abilities else { break };
            let t = &mut a.kit_mut().thrown[i];
            self.parts.passes(t.pos);
            let Some(k) = self.passages.portals.takes(t.id, t.pos) else {
                continue;
            };
            let (p, from) = (&all[k], t.pos);
            t.pos = p.exit(t.pos);
            t.before = t.pos;
            t.vel = p.turned(t.vel);
            let to = t.pos;
            let fx = &mut self.fight.impacts;
            fx.of_part(&p.enters, &standing(p.enter_at, 0.0), false);
            fx.of_part(&p.throws_out, &standing(to, 0.0), false);
            fx.of_part(&p.arrives, &standing(p.arrive_at, 0.0), false);
            self.portal_sound(THROWN_IN, from, true);
            self.portal_sound(THROWN_OUT, to, false);
        }
        if all.is_empty() || !self.alive || self.editor.is_some() {
            return;
        }
        let radius = self.movement.radius;
        let (feet, height) = (self.player.pos, self.player.height);
        let Some(k) = self.passages.portals.step(STEP, feet, radius, height) else {
            return;
        };
        let p = &all[k];
        if self.player.rope.is_some() {
            self.player.let_go();
        }
        cross(&mut self.player, p, self.level.world(), radius);
        self.previous_player = self.player;
        self.yaw = remainder(self.yaw + p.turn(), std::f32::consts::TAU);
        self.show_crossing(k, self.player.pos, height, self.yaw);
        self.portal_sound(OF_PLAYER, self.player.pos + up(height / 2.0), true);
        if self.bots_active()
            && let Some(pilot) = pilot(&mut self.fight.drill)
        {
            pilot.noise(p.to);
        }
    }

    fn show_crossing(&mut self, portal: usize, feet: Vec3, height: f32, yaw: f32) {
        const UNDER_MIDDLE: f32 = 100.0; // the particles of who comes out
        let all = self.passages.portals.all.clone();
        let p = &all[portal];
        let out = feet + up(height / 2.0 - UNDER_MIDDLE);
        let fx = &mut self.fight.impacts;
        fx.of_part(&p.enters, &standing(p.enter_at, 0.0), false);
        fx.of_part(&p.leaves, &standing(out, yaw), false);
        fx.of_part(&p.arrives, &standing(p.arrive_at, 0.0), false);
    }

    /// What is seen and heard of a bot that goes through one.
    pub(super) fn show_crossings(&mut self) {
        const TALL: f32 = 200.0;
        for c in std::mem::take(&mut self.fight.bots.crossings) {
            self.show_crossing(c.portal, c.out, TALL, c.yaw);
            self.portal_sound(OF_PLAYER, c.out, false);
        }
    }

    /// The light of each one never goes off; whatever cleared the particles, it comes back.
    pub(super) fn light_portals(&mut self) {
        let fx = &mut self.fight.impacts;
        for (name, at) in self.passages.portals.all.iter().flat_map(|p| &p.lights) {
            if !fx.has_of_part(name) {
                fx.of_part(name, at, true);
            }
        }
    }
}
