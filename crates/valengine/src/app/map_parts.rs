//! The doors, the glass and the plates of the map: the key, the bullets, and what is seen and heard of them.
use crate::app::App;
use crate::app::combat::pilot;
use crate::audio::Speaker;
use crate::audio::event::{Curves, SoundEvent};
use crate::bots::Bot;
use crate::maps::parts::{Body, What};
use crate::math::{Vec3, cross, dot, length, up, vec3};
use crate::player::movement::Player;
use crate::render::renderer::camera_matrix;
use crate::render::scene::Change;
use crate::settings::keys::Action;
use crate::skeleton::Matrix;
use std::sync::Arc;

/// Switch_BlackMarket: what comes out of the switch of a door that broke, until the next round.
const DEAD_SWITCH: &str = "Amb_DestroyedSwitch_VFX_Burst";
const DEAD_SWITCH_STAYS: &str = "Amb_DestroyedSwitch_VFX_Loop";

pub(super) type Heard = Vec<(Arc<SoundEvent>, Curves)>;

fn place_of(m: &Matrix) -> Vec3 {
    vec3(m[12], m[13], m[14])
}

fn taken(m: &Matrix, by: Vec3) -> Matrix {
    let mut r = *m;
    (r[12], r[13], r[14]) = (r[12] + by.x, r[13] + by.y, r[14] + by.z);
    r
}

impl App {
    pub(super) fn reset_parts(&mut self) {
        self.passages.portals.reset();
        if let Some(u) = &mut self.fight.bots.uses {
            u.reset();
        }
        if self.parts.states().is_empty() {
            return;
        }
        self.fight.impacts.end_of_part(DEAD_SWITCH_STAYS);
        for (e, _) in &self.part_sounds {
            self.sound.stop(e);
        }
        self.parts_heard.clear();
        self.ambience.start_round(self.time);
        self.parts.reset(self.level.world_mut());
        self.place_parts();
    }

    pub(super) fn place_parts(&mut self) {
        let Some(scene) = &mut self.scene else { return };
        for (k, (p, s)) in (self.parts.parts().iter().zip(self.parts.states())).enumerate() {
            for i in &p.pieces {
                let now = Change {
                    by: self.parts.moved(k),
                    gone: s.gone && !i.stays,
                    glows: i.shows_life,
                    glow: if i.shows_life {
                        self.parts.glow(k)
                    } else {
                        Vec3::default()
                    },
                    turn: self.parts.angle(k),
                    pivot: p.hinge,
                    axis: vec3(0.0, 0.0, 1.0),
                };
                scene.change_piece(&self.v, i.index, now);
                if i.paints {
                    scene.paint_life(&self.v, i.index, self.parts.life(k));
                }
            }
            for w in &p.switches {
                if let Some(lamp) = w.lamp {
                    let now = Change {
                        glows: !w.gem || s.wait > 0.0,
                        glow: self.parts.lamp(k),
                        ..Default::default()
                    };
                    scene.change_piece(&self.v, lamp, now);
                }
                if let Some(lever) = w.lever {
                    let now = Change {
                        turn: w.lever_turn * s.lever,
                        pivot: w.pivot,
                        axis: w.axis,
                        ..Default::default()
                    };
                    scene.change_piece(&self.v, lever, now);
                }
            }
        }
    }

    pub(super) fn step_parts(&mut self) {
        if self.parts.states().is_empty() {
            return;
        }
        if self.keys.clicked[Action::Use]
            && self.alive
            && let Some((k, _)) = self.parts.at_hand(self.level.world(), self.camera.eye)
        {
            self.parts.use_switch(k);
        }
        let radius = self.movement.radius;
        let body = |j: &Player| Body {
            feet: j.pos,
            radius,
            height: j.height,
            falls: !j.on_ground,
        };
        // the player first
        let player = body(&self.player);
        let mut there: Vec<Body> = self.alive.then_some(player).into_iter().collect();
        let bots = self.fight.bots.list.iter().filter(|b| b.alive);
        there.extend(bots.map(|b| body(&b.j)));
        (self.parts).step(self.level.world_mut(), self.dt, player, &there);
        for who in self.parts.take_crushed() {
            if !self.alive || who != 0 {
                let (b, f) = (there[who], &mut self.fight);
                let middle = b.feet + up(b.height / 2.0);
                f.bots.blast(middle, 5.0, pilot(&mut f.drill));
            } else if self.life > 0.0 {
                self.die_of_map("Crush"); // Comp_Actor_CrushBox
            }
        }
        for n in self.parts.take_news() {
            let all = self.parts.parts()[n.part].clone();
            let b = self.parts.bounds(n.part);
            let middle = if all.by_itself.is_some() {
                place_of(&all.at)
            } else {
                (b.min + b.max) * 0.5
            };
            if n.what != What::Arrives {
                self.fight.impacts.clear_inside(&b);
                self.tell_noise(middle);
            }
            let (starts, ends) = if n.opening {
                (&all.starts, &all.ends)
            } else {
                (&all.closes, &all.closed)
            };
            if all.by_itself.is_none() {
                self.part_sound(starts, n.part, true);
            }
            let name = match n.what {
                What::Starts => starts,
                What::Arrives => ends,
                What::Breaks => &all.breaks,
            };
            self.part_sound(name, n.part, false);
            if n.what != What::Breaks {
                continue;
            }
            // the glass bursts half its height above its own place
            let by = if all.touch {
                up((all.bounds.max.z - all.bounds.min.z) / 2.0)
            } else {
                self.parts.moved(n.part)
            };
            let i = &mut self.fight.impacts;
            i.of_part(&all.effect, &taken(&all.at, by), false);
            for w in &all.switches {
                i.of_part(DEAD_SWITCH, &w.at, false);
                i.of_part(DEAD_SWITCH_STAYS, &w.at, true);
            }
        }
        if self.parts_moved() {
            self.place_parts();
        }
    }

    /// Whether what is drawn of them is not what was drawn last.
    fn parts_moved(&mut self) -> bool {
        if self.parts_drawn == self.parts.states() {
            return false;
        }
        self.parts_drawn = self.parts.states().to_vec();
        true
    }

    /// The bots hear what the player does to the map, and not what one of them does.
    fn tell_noise(&mut self, at: Vec3) {
        const OWN: f32 = 400.0;
        let own = |b: &Bot| b.alive && length(b.j.pos - at) < OWN;
        if !self.alive || !self.bots_active() || self.fight.bots.list.iter().any(own) {
            return;
        }
        if let Some(p) = pilot(&mut self.fight.drill) {
            p.noise(at);
        }
    }

    /// Where the game attaches the sound of a part. A slab that turns has it at its hinge; one that falls, on a line as wide as the door,
    /// DoorWidthSpline, at the point nearest to who hears.
    fn part_heard_at(&self, part: usize) -> Vec3 {
        let p = &self.parts.parts()[part];
        let at = place_of(&p.at);
        if p.turns != 0.0 {
            return p.hinge;
        }
        if p.by_itself.is_some() {
            return at;
        }
        if p.crushes {
            const HALF: f32 = 300.0;
            let along = vec3(p.at[0], p.at[1], p.at[2]);
            return at + along * dot(self.camera.eye - at, along).clamp(-HALF, HALF);
        }
        let b = self.parts.bounds(part);
        (b.min + b.max) * 0.5
    }

    fn part_sound(&mut self, name: &str, part: usize, stops: bool) {
        let (at, eye) = (self.part_heard_at(part), self.camera.eye);
        let (dist, side) = (length(at - eye), self.side_of(at, eye));
        for (i, (e, curves)) in self.part_sounds.iter().enumerate() {
            if e.name != name {
                continue;
            }
            if stops {
                self.sound.stop_one(e, part as i32);
                continue;
            }
            (self.sound).play_followed(e, curves, dist, side, 0.0, part as i32);
            if !self.parts_heard.contains(&(part, i)) {
                self.parts_heard.push((part, i));
            }
        }
    }

    /// A door takes seconds to move, and who hears it walks and turns meanwhile.
    pub(super) fn follow_parts(&mut self) {
        let eye = self.camera.eye;
        for &(part, i) in &self.parts_heard {
            let at = self.part_heard_at(part);
            let (dist, side) = (length(at - eye), self.side_of(at, eye));
            let (e, curves) = &self.part_sounds[i];
            (self.sound).follow(e, curves, dist, side, part as i32);
        }
    }

    /// The words of the switches (Interactable_Strings), on a panel that hangs in the world next to the switch and faces the camera. The
    /// numbers are of InWorldUsableWidgetZOffsetCurve and InWorldUsableWidgetScalingCurve, by the distance to the player.
    pub(super) fn hud_use(&mut self) {
        if !self.alive {
            return;
        }
        let key = self.key_of(Action::Use);
        let Some((k, which)) = self.parts.at_hand(self.level.world(), self.camera.eye) else {
            // a rope has the panel of the screen (UsablesHUDElement)
            if self.rope_at_hand().is_some()
                && let Some(h) = &mut self.hud
            {
                let holds = self.player.rope.is_some();
                h.draw_use_below(key, if holds { "DETACH" } else { "ATTACH" });
            }
            return;
        };
        let seconds = self.parts.states()[k].wait.ceil() as i32;
        let s = &self.parts.parts()[k].switches[which];
        if seconds != 0 && !s.counts {
            return;
        }
        let m = &s.at;
        let row = |k: usize| vec3(m[k * 4], m[k * 4 + 1], m[k * 4 + 2]);
        let d = self.player.pos + up(self.player.height / 2.0) - row(3);
        let away = length(d) / 12000.0;
        let center = row(3) + row(2) * (-30.0 - 320.0 * away);
        let unit = (0.2 + 9.1 * away) * length(row(0));
        let ahead = center - self.camera.eye;
        let ahead = ahead * (1.0 / length(ahead).max(1.0));
        let flat = vec3(-ahead.y, ahead.x, 0.0);
        let right = flat * (1.0 / length(flat).max(1e-3));
        let down = cross(right, ahead);
        let vp = camera_matrix(&self.camera, self.v.aspect());
        let screen = self.v.screen_size();
        let of = |k: usize, p: Vec3| {
            vp[k * 4] * p.x + vp[k * 4 + 1] * p.y + vp[k * 4 + 2] * p.z + vp[k * 4 + 3]
        };
        if of(3, center) < 5.0 {
            return; // behind
        }
        let place = |at: [f32; 2]| {
            let p = center + right * (at[0] * unit) + down * (at[1] * unit);
            let w = of(3, p).max(1.0);
            [
                (1.0 + of(0, p) / w) * screen.0 / 2.0,
                (1.0 - of(1, p) / w) * screen.1 / 2.0,
            ]
        };
        let what = match seconds {
            0 => "TOGGLE DOOR".to_string(),
            1 => "Available in 1 Second".into(),
            n => format!("Available in {n} Seconds"),
        };
        if let Some(h) = &mut self.hud {
            h.draw_use(key, &what, seconds == 0, place);
        }
    }
}
