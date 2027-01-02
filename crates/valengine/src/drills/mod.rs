//! What is played inside a map. What it needs of the map is a `DrillPlace`; what happens there is a `Drill`, the `Deathmatch` or `Rounds`.
//! And what its bots know and how they go about. Only rules: no video, sound or window.
pub mod awareness;
pub mod instincts;
pub mod walker;

use crate::bots::{BotPilot, BotRules};
use crate::deathmatch::Deathmatch;
use crate::math::*;
use crate::player::movement::{Command, Player};
use crate::rounds::Rounds;
use crate::spike::Spike;

#[derive(Clone, Debug)]
pub struct DrillPlace {
    pub start: Vec3,
    pub yaw: f32,
    pub bots: BotRules,
    /// Each kill gives the life back.
    pub heals: bool,
}

/// How a round ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub text: String,
    pub with: String,
    pub good: bool,
    /// Seconds since it ended and until the next round.
    pub since: f32,
    pub left: f32,
}

pub const COUNTDOWN: f32 = 3.0;

pub trait Drill: BotPilot {
    /// Everything again, from the countdown.
    fn reset(&mut self, seed: u32, world: &crate::physics::collision::World);
    fn player_died(&mut self);
    /// Stands at the start again, without any countdown.
    fn player_back(&mut self, world: &crate::physics::collision::World);
    /// What the keys can do here.
    fn steer(&self, mut c: Command) -> Command {
        if self.holds() {
            c.forward = 0.0;
            c.side = 0.0;
            c.jump = false;
        }
        c
    }
    /// Once per step, after the player moves.
    fn confine(&mut self, p: &mut Player);
    /// The kills that count for the skins.
    fn number(&self) -> i32;
    /// Of the scoreboard, after the common ones.
    fn columns(&self) -> Vec<(&'static str, String)>;
    /// The round ended: the player goes back to the start, dead or alive.
    fn over(&self) -> bool;
    /// The player comes from the side of the attackers.
    fn attacks(&self) -> bool {
        false
    }
    /// The player neither moves nor shoots yet.
    fn holds(&self) -> bool {
        self.wait() > 0.0
    }
    /// Of the top of the screen.
    fn score(&self) -> Option<(i32, i32)>;
    /// The same; `None`: the time of the match.
    fn clock(&self) -> Option<f32>;
    /// Bots left in the round; -1: they never end.
    fn remaining(&self) -> i32;
    fn news(&self) -> News;
    /// Seconds until it starts.
    fn wait(&self) -> f32;
    /// `None` in those without one.
    fn spike(&mut self) -> Option<&mut Spike>;
    /// `None` in all the others.
    fn deathmatch(&self) -> Option<&Deathmatch> {
        None
    }
    fn deathmatch_mut(&mut self) -> Option<&mut Deathmatch> {
        None
    }
    fn rounds(&self) -> Option<&Rounds> {
        None
    }
    fn rounds_mut(&mut self) -> Option<&mut Rounds> {
        None
    }
}
