//! Counts what the player does: kills, accuracy, headshots. Bots and maps know nothing about it.
use crate::bots::Hit;
use crate::bots::pose::Region;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scoreboard {
    pub kills: i32,
    pub headshot_kills: i32,
    pub shots: i32,
    pub hits: i32,
    pub head: i32,
    /// Sum, from the first bullet that hits until death.
    pub kill_time: f32,
    counted: bool,
    counted_head: bool,
}

impl Scoreboard {
    /// `fresh` false: another bullet of the same shot (shotguns), which does not count as a new one.
    pub fn shot(&mut self, h: &Hit, fresh: bool) {
        if fresh {
            self.shots += 1;
            (self.counted, self.counted_head) = (false, false);
        }
        if !h.found {
            return;
        }
        self.hits += i32::from(!std::mem::replace(&mut self.counted, true));
        if h.region == Region::Head {
            self.head += i32::from(!std::mem::replace(&mut self.counted_head, true));
        }
        self.kill(h);
    }

    pub fn kill(&mut self, h: &Hit) {
        if h.killed {
            self.kills += 1;
            self.headshot_kills += i32::from(h.region == Region::Head);
            self.kill_time += h.lasted;
        }
    }
}
