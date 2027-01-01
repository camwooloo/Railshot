//! The doors, the glass and the plates of the map: the key, the bullets, and what is seen and heard of them.
use crate::app::App;
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent};
use crate::maps::parts::What;
use crate::math::{Vec3, cross, length, up, vec3};
use crate::render::renderer::camera_matrix;
use crate::render::scene::Change;
use crate::settings::keys::Action;
use crate::skeleton::Matrix;
use std::sync::Arc;

/// Switch_BlackMarket: what comes out of the switch of a door that broke, until the next round.
const DEAD_SWITCH: &str = "Amb_DestroyedSwitch_VFX_Burst";
const DEAD_SWITCH_STAYS: &str = "Amb_DestroyedSwitch_VFX_Loop";

pub(super) type Heard = Vec<(Arc<SoundEvent>, Curves)>;

fn raised(m: &Matrix, by: f32) -> Matrix {
    let mut r = *m;
    r[14] += by;
    r
}

impl App {
    pub(super) fn reset_parts(&mut self) {
        if self.parts.states().is_empty() {
            return;
        }
        self.fight.impacts.end_of_part(DEAD_SWITCH_STAYS);
        for (e, _) in &self.part_sounds {
            self.sound.stop(e);
        }
        self.parts.reset(self.level.world_mut());
        self.place_parts();
    }

    pub(super) fn place_parts(&mut self) {
        let Some(scene) = &mut self.scene else { return };
        for (k, (p, s)) in (self.parts.parts().iter().zip(self.parts.states())).enumerate() {
            for i in &p.pieces {
                let now = Change {
                    up: self.parts.up(k),
                    gone: s.gone,
                    glows: i.shows_life,
                    glow: if i.shows_life {
                        self.parts.glow(k)
                    } else {
                        Vec3::default()
                    },
                    ..Default::default()
                };
                scene.change_piece(&self.v, i.index, now);
            }
            if let Some(lamp) = p.lamp {
                let now = Change {
                    glows: true,
                    glow: self.parts.lamp(k),
                    ..Default::default()
                };
                scene.change_piece(&self.v, lamp, now);
            }
            if let Some(lever) = p.lever {
                let now = Change {
                    turn: p.lever_turn * s.lever,
                    pivot: p.pivot,
                    axis: p.axis,
                    ..Default::default()
                };
                scene.change_piece(&self.v, lever, now);
            }
        }
    }

    pub(super) fn step_parts(&mut self) {
        if self.parts.states().is_empty() {
            return;
        }
        if self.keys.clicked[Action::Use]
            && self.alive
            && let Some(k) = self.parts.at_hand(self.level.world(), self.camera.eye)
        {
            self.parts.use_switch(k);
        }
        let radius = self.movement.radius;
        (self.parts).step(
            self.level.world_mut(),
            self.dt,
            self.player.pos,
            radius,
            self.player.height,
        );
        for n in self.parts.take_news() {
            let all = self.parts.parts()[n.part].clone();
            let b = self.parts.bounds(n.part);
            let middle = (b.min + b.max) * 0.5;
            if n.what != What::Arrives {
                self.fight.impacts.clear_inside(&b);
            }
            if n.what != What::Starts {
                self.part_sound(&all.starts, middle, true);
            }
            let name = match n.what {
                What::Starts => &all.starts,
                What::Arrives => &all.ends,
                What::Breaks => &all.breaks,
            };
            self.part_sound(name, middle, false);
            if n.what != What::Breaks {
                continue;
            }
            // the glass bursts half its height above its own place
            let by = if all.touch {
                (all.bounds.max.z - all.bounds.min.z) / 2.0
            } else {
                self.parts.up(n.part)
            };
            let i = &mut self.fight.impacts;
            i.of_part(&all.effect, &raised(&all.at, by), false);
            if all.has_switch {
                i.of_part(DEAD_SWITCH, &all.switch_at, false);
                i.of_part(DEAD_SWITCH_STAYS, &all.switch_at, true);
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

    fn part_sound(&mut self, name: &str, at: Vec3, stops: bool) {
        let eye = self.camera.eye;
        let (dist, side) = (length(at - eye), self.side_of(at, eye));
        for (e, curves) in self.part_sounds.iter().filter(|e| e.0.name == name) {
            if stops {
                self.sound.stop(e);
            } else {
                (self.sound).play_distant(e, curves, dist, side, &Muffle::default());
            }
        }
    }

    /// The words of the switches (Interactable_Strings), on a panel that hangs in the world next to the switch and faces the camera. The
    /// numbers are of InWorldUsableWidgetZOffsetCurve and InWorldUsableWidgetScalingCurve, by the distance to the player.
    pub(super) fn hud_use(&mut self) {
        if !self.alive {
            return;
        }
        let Some(k) = self.parts.at_hand(self.level.world(), self.camera.eye) else {
            return;
        };
        let seconds = self.parts.states()[k].wait.ceil() as i32;
        let m = &self.parts.parts()[k].switch_at;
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
        let key = self.key_of(Action::Use);
        if let Some(h) = &mut self.hud {
            h.draw_use(key, &what, seconds == 0, place);
        }
    }
}
