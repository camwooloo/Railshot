//! The spike, already planted: how long until it explodes, who is defusing it and how far its explosion got. The times and distances are
//! those of the game (PlantedBomb and its effects); `REACH` comes from the ring it draws on the ground. Only rules: any mode can have one,
//! see `Drill::spike`.
pub mod view;

use crate::math::*;

/// As it is marked on a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpikeSpot {
    /// On the ground.
    pub pos: Vec3,
    pub yaw: f32,
    /// Until it explodes, when the round starts.
    pub seconds: f32,
}

impl Default for SpikeSpot {
    fn default() -> Self {
        Self {
            pos: Vec3::default(),
            yaw: 0.0,
            seconds: 45.0,
        }
    }
}

/// A place of a map where the game lets it be planted.
#[derive(Clone, Debug, Default)]
pub struct BombSite {
    pub map: String,
    pub name: String,
    pub from: Vec3,
    pub to: Vec3,
}

impl BombSite {
    /// `ground`: where the feet of whoever plants are. What has to be inside is the middle of the spike.
    pub fn holds(&self, ground: Vec3) -> bool {
        let (z, a, b) = (ground.z + 44.0, self.from, self.to);
        ground.x >= a.x
            && ground.x <= b.x
            && ground.y >= a.y
            && ground.y <= b.y
            && z >= a.z
            && z <= b.z
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpikeState {
    Planted,
    Defused,
    Exploded,
}

#[derive(Clone, Debug)]
pub struct Spike {
    pos: Vec3,
    yaw: f32,
    left: f32,
    ours: bool,
    state: SpikeState,
    since: f32,
    progress: f32,
    next_beep: f32,
    holder: i32,
    asked: i32,
    beeps: i32,
}

impl Spike {
    pub const FUSE: f32 = 45.0;
    pub const DEFUSE: f32 = 7.0;
    pub const HALF: f32 = Self::DEFUSE / 2.0;
    pub const REACH: f32 = 172.5;
    /// In the last second one long beep takes the place of the others.
    pub const LONG_BEEP: f32 = 1.0;
    /// The others are places in `Bots::list`.
    pub const PLAYER: i32 = -1;
    pub const NOBODY: i32 = -2;
    pub const EVERY: [f32; 4] = [1.0, 0.5, 0.25, 0.15];

    pub fn new(s: &SpikeSpot, ours: bool) -> Self {
        Self {
            pos: s.pos,
            yaw: s.yaw,
            left: clamp(s.seconds, 1.0, Self::FUSE),
            ours,
            state: SpikeState::Planted,
            since: 0.0,
            progress: 0.0,
            next_beep: 0.0,
            holder: Self::NOBODY,
            asked: Self::NOBODY,
            beeps: 0,
        }
    }

    /// Planted by the side of the player, so it is the bots who defuse it.
    pub fn ours(&self) -> bool {
        self.ours
    }
    pub fn pos(&self) -> Vec3 {
        self.pos
    }
    pub fn yaw(&self) -> f32 {
        self.yaw
    }
    pub fn state(&self) -> SpikeState {
        self.state
    }
    /// Seconds until it explodes.
    pub fn left(&self) -> f32 {
        self.left
    }
    /// Since it was planted, had it been planted in this round.
    pub fn elapsed(&self) -> f32 {
        Self::FUSE - self.left
    }
    /// Seconds since it was defused or exploded.
    pub fn since(&self) -> f32 {
        self.since
    }
    pub fn holder(&self) -> i32 {
        self.holder
    }
    /// Seconds of the defuse, up to `DEFUSE`.
    pub fn progress(&self) -> f32 {
        self.progress
    }
    /// From here on, stopping keeps the first half.
    pub fn half(&self) -> bool {
        self.progress >= Self::HALF
    }
    /// So far.
    pub fn beeps(&self) -> i32 {
        self.beeps
    }

    pub fn reaches(&self, feet: Vec3) -> bool {
        const FLOOR: f32 = 100.0; // on another floor
        flat(feet, self.pos) <= Self::REACH && (feet.z - self.pos.z).abs() <= FLOOR
    }

    /// Place in `EVERY`: how close the beeps are.
    pub fn pace(&self) -> usize {
        match self.left {
            l if l > 20.0 => 0,
            l if l > 10.0 => 1,
            l if l > 5.0 => 2,
            _ => 3,
        }
    }

    /// On every step of whoever is defusing it; only the first one counts.
    pub fn hold(&mut self, who: i32) {
        if self.asked == Self::NOBODY || who == self.holder {
            self.asked = who;
        }
    }

    pub fn step(&mut self, dt: f32) {
        if self.state != SpikeState::Planted {
            self.since += dt;
            return;
        }
        let before = self.holder;
        self.holder = std::mem::replace(&mut self.asked, Self::NOBODY);
        if self.holder != before {
            self.progress = if self.half() { Self::HALF } else { 0.0 };
        }
        if self.holder != Self::NOBODY {
            self.progress += dt;
        }
        self.left = (self.left - dt).max(0.0);
        if self.progress >= Self::DEFUSE {
            self.progress = Self::DEFUSE;
            self.state = SpikeState::Defused;
            return;
        }
        if self.left <= 0.0 {
            self.state = SpikeState::Exploded;
            self.holder = Self::NOBODY;
            return;
        }
        self.next_beep -= dt;
        if self.next_beep <= 0.0 && self.left > Self::LONG_BEEP {
            self.beeps += 1;
            self.next_beep += Self::EVERY[self.pace()];
        }
    }

    /// Radius within which nobody is alive; 0 when there is none.
    pub fn blast(&self) -> f32 {
        const GROWS: f32 = 2800.0;
        const MOST: f32 = 3500.0;
        const STAYS: f32 = 3.75;
        const SHRINKS: f32 = 1500.0;
        if self.state != SpikeState::Exploded {
            0.0
        } else if self.since <= STAYS {
            MOST.min(GROWS * self.since)
        } else {
            (MOST - SHRINKS * (self.since - STAYS)).max(0.0)
        }
    }
}
