//! What a deathmatch shows: who leads, what is announced, and the kills in a row.
use super::GameHud;
use super::art::Face;
use super::shapes::{BONE, GLASS, INK, ORANGE, blend, bone, eased, ink};

#[derive(Clone, Debug, Default)]
pub struct Card {
    /// File of the agent.
    pub face: String,
    pub name: String,
    pub score: i32,
    pub me: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Announcement {
    pub title: String,
    pub name: String,
    pub face: String,
    pub number: i32,
    pub me: bool,
    /// Seconds.
    pub since: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Streak {
    pub title: String,
    /// Of the time for the next kill, from 1 to 0; and seconds since the last one.
    pub left: f32,
    pub since: f32,
}

impl GameHud {
    /// The best first. The first few are in a list on the left, and whoever plays too, wherever they are.
    pub fn draw_cards(&mut self, cards: &[Card], goal: i32, clock: f64) {
        const SHOWN: usize = 4;
        const WIDE: f32 = 264.0;
        const ROW: f32 = 40.0;
        const LEFT: f32 = super::EDGE;
        self.draw_clock(clock);
        let art = &mut self.art;
        let me = cards.iter().position(|c| c.me);
        let others = cards.len().min(SHOWN);
        let last = me.filter(|k| *k >= others);
        let mut y = 20.0;
        let title = format!("First to {goal}");
        let wide = art.measure(Face::Bold, 11.0, &title, 0.0)[0] + 24.0;
        art.panel([LEFT, y], [wide, 26.0], 13.0, GLASS);
        art.centered(
            Face::Bold,
            11.0,
            [LEFT + wide / 2.0, y + 13.0],
            &title,
            BONE,
        );
        y += 33.0;
        for k in (0..others).chain(last) {
            let c = &cards[k];
            if Some(k) == last {
                y += 6.0;
            }
            let (back, front) = if c.me { (ORANGE, INK) } else { (GLASS, BONE) };
            art.panel([LEFT, y], [WIDE, ROW], 15.0, back);
            let middle = y + ROW / 2.0;
            let rank = (k + 1).to_string();
            let faint = if c.me { INK } else { bone(0.55) };
            art.centered(Face::Bold, 12.0, [LEFT + 19.0, middle], &rank, faint);
            let dark = if c.me { INK } else { ink(0.7) };
            art.face(&c.face, [LEFT + 50.0, middle], 15.0, dark, 1.0);
            let name = art.cut(Face::Medium, 12.0, &c.name, 104.0);
            art.line(Face::Medium, 12.0, LEFT + 73.0, middle - 4.0, &name, front);
            let part = c.score as f32 / goal.max(1) as f32;
            let at = [LEFT + 73.0, y + ROW - 11.0];
            let (empty, tint) = if c.me {
                (ink(0.25), INK)
            } else {
                (bone(0.14), bone(0.8))
            };
            art.meter(at, [126.0, 4.0], part, empty, tint);
            let score = c.score.to_string();
            art.line_to(Face::Title, 18.0, LEFT + WIDE - 16.0, middle, &score, front);
            y += ROW + 5.0;
        }
    }

    pub fn draw_announcement(&mut self, a: &Announcement) {
        const HOLDS: f32 = 2.3;
        const LEAVES: f32 = 0.3;
        const TALL: f32 = 64.0;
        if a.since < 0.0 || a.since > HOLDS + LEAVES {
            return;
        }
        let gone = ((HOLDS + LEAVES - a.since) / LEAVES).clamp(0.0, 1.0);
        let comes = eased(a.since / 0.28);
        let alpha = comes * gone;
        let art = &mut self.art;
        let (back, front) = if a.me {
            (ORANGE, INK)
        } else {
            (ink(0.86), BONE)
        };
        let (back, tint) = (back.faded(alpha), front.faded(alpha));
        let title = art.measure(Face::Title, 20.0, &a.title, 0.0)[0];
        let name = art.measure(Face::Medium, 11.5, &a.name, 0.0)[0];
        let wide = TALL + 10.0 + title.max(name) + 30.0;
        let at = [
            art.width() / 2.0 - wide / 2.0,
            if a.number == 0 { 104.0 } else { 84.0 } - 26.0 * (1.0 - comes),
        ];
        art.panel(at, [wide, TALL], TALL / 2.0, back);
        let middle = at[1] + TALL / 2.0;
        let c = [at[0] + TALL / 2.0, middle];
        art.face(
            &a.face,
            c,
            TALL / 2.0 - 7.0,
            if a.me { INK } else { ink(0.8) },
            alpha,
        );
        let x = at[0] + TALL + 8.0;
        art.line(
            Face::Medium,
            11.5,
            x,
            middle - 14.0,
            &a.name,
            tint.faded(0.75),
        );
        art.line(Face::Title, 20.0, x, middle + 9.0, &a.title, tint);
    }

    /// Kills one after the other, over the lower middle, with the time that is left for the next.
    pub fn draw_streak(&mut self, s: &Streak) {
        const WIDE: f32 = 220.0;
        const Y: f32 = 1012.0;
        let art = &mut self.art;
        let c = [art.width() / 2.0, Y];
        let new = 1.0 - eased(s.since / 0.35);
        let points = 23.0 * (1.0 + 0.55 * new);
        let tint = blend(BONE, ORANGE, new);
        art.edged(Face::Title, points, c, &s.title, tint, ink(0.85), 1.6);
        let at = [c[0] - WIDE / 2.0, Y + 26.0];
        art.panel([at[0] - 3.0, at[1] - 3.0], [WIDE + 6.0, 14.0], 7.0, GLASS);
        art.meter(at, [WIDE, 8.0], s.left, bone(0.14), ORANGE);
    }

    /// What whoever plays has to know now, over the lower half.
    pub fn draw_notice(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        const TALL: f32 = 44.0;
        let art = &mut self.art;
        let wide = art.measure(Face::Medium, 14.0, text, 0.0)[0] + 48.0;
        let at = [art.width() / 2.0 - wide / 2.0, 742.0];
        art.panel(at, [wide, TALL], TALL / 2.0, GLASS);
        let middle = [art.width() / 2.0, at[1] + TALL / 2.0];
        art.centered(Face::Medium, 14.0, middle, text, BONE);
    }
}
