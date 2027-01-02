//! When the player's feet make noise: a step at each pace of the run, the jump and the landing. Walking and crouching are silent.
use super::movement::{Command, MovementSettings, Player};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Foot {
    #[default]
    None,
    Run,
    Jump,
    Land,
}

#[derive(Clone, Debug)]
pub struct Footsteps {
    /// Seconds between two steps, read from the run of the game.
    pub pace: f32,
    /// Height of the fall from which the landing makes noise, read from the game.
    pub landing: f32,
    /// Time running since the last step.
    bank: f32,
}

impl Default for Footsteps {
    fn default() -> Self {
        Self {
            pace: 0.3,
            landing: 105.0,
            bank: 0.0,
        }
    }
}

impl Footsteps {
    pub fn step(
        &mut self,
        before: &Player,
        now: &Player,
        c: &Command,
        a: &MovementSettings,
        dt: f32,
    ) -> Foot {
        if before.on_ground != now.on_ground {
            self.bank = self.pace / 2.0;
            let quiet = c.walk || c.crouch || before.height < (a.height + a.crouched_height) / 2.0;
            return if now.on_ground {
                if now.peak_feet - now.pos.z >= self.landing {
                    Foot::Land
                } else {
                    Foot::None
                }
            } else if now.vel.z > 0.0 && !quiet {
                Foot::Jump
            } else {
                Foot::None
            };
        }
        // The files do not say from which speed on it is a run: halfway between walking and running is our choice, and so is the first
        // step coming in half the time.
        let runs = now.on_ground
            && now.height > (a.height + a.crouched_height) / 2.0
            && now.horizontal_speed() > a.max_speed * a.weapon_factor * (1.0 + a.walk_factor) / 2.0;
        if !runs {
            self.bank = self.pace / 2.0;
            return Foot::None;
        }
        self.bank += dt;
        if self.bank < self.pace {
            return Foot::None;
        }
        self.bank -= self.pace;
        Foot::Run
    }
}
