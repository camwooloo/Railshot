//! The top of a deathmatch, its announcements and the kills in a row: places, sizes and colors of the panels of the game.
use super::GameHud;
use super::art::{Face, HudColor, NONE, PLAIN, color, full, white};

const YOU: HudColor = full(0.133_333, 0.541_176, 0.396_078);
const ENEMY: HudColor = full(0.874_51, 0.105_882, 0.094_117);
const BORDER: HudColor = full(0.823_529, 0.854_902, 0.443_138);

const fn black(a: f32) -> HudColor {
    color(0.0, 0.0, 0.0, a)
}

#[derive(Clone, Debug, Default)]
pub struct Card {
    /// File of the agent.
    pub face: String,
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
    /// The best first.
    pub fn draw_cards(&mut self, cards: &[Card], goal: i32, clock: f64) {
        // the whole panel is smaller, around the middle of its lines
        const SCALE: f32 = 0.8;
        const PANEL: f32 = 147.375_56;
        const WIDE: f32 = 148.0;
        const TALL: f32 = 97.0;
        const APART: f32 = 20.0;
        const GAP: f32 = 419.67;
        const ROOM: f32 = 1500.0;
        const HIGH: f32 = 51.44;
        const BAR: f32 = 10.0;
        self.draw_clock(clock);
        let art = &mut self.art;
        let center = art.width() / 2.0;
        // the best on the left, and the others on the right; all of them as small as it takes to fit
        let half = cards.len().div_ceil(2);
        let fits = ROOM / (2.0 * half as f32 * (WIDE + APART) + GAP);
        let s = fits.min(HIGH / TALL).min(1.0) * SCALE;
        let down = PANEL / 2.0 + (18.98 - PANEL / 2.0) * SCALE;
        let top = down + (HIGH * SCALE - TALL * s) / 2.0;
        for (k, c) in cards.iter().enumerate() {
            let left = if k < half {
                center - (GAP / 2.0 + (half - k) as f32 * (WIDE + APART) - APART / 2.0) * s
            } else {
                center + (GAP / 2.0 + (k - half) as f32 * (WIDE + APART) + APART / 2.0) * s
            };
            let at = |x: f32, y: f32| [left + x * s, top + y * s];
            let size = |w: f32, h: f32| [w * s, h * s];
            let tint = if c.me { YOU } else { ENEMY };
            if art.find("ffa_card").is_some() {
                art.image("ffa_card", at(0.0, 0.0), size(WIDE, TALL), black(0.3));
                art.mirrored(
                    "ffa_band",
                    at(0.0, 0.0),
                    size(WIDE - 25.0, TALL),
                    tint,
                    true,
                );
            } else {
                art.rect(at(0.0, 0.0), size(WIDE, TALL), black(0.45));
                art.gradient(at(0.0, 0.0), size(WIDE - 25.0, TALL), tint, false);
            }
            let face = format!("face:{}", c.face);
            art.image(&face, at(0.0, 0.0), size(TALL, TALL), PLAIN);
            let to = at(TALL + 24.0, (TALL - BAR) / 2.0);
            art.centered(Face::Medium, 30.0 * s, to, &c.score.to_string(), PLAIN);
            let part = (c.score as f32 / goal.max(1) as f32).clamp(0.0, 1.0);
            art.rect(at(0.0, TALL - BAR), size(WIDE, BAR), black(0.55));
            art.rect(at(0.0, TALL - BAR), size(WIDE * part, BAR), tint);
            if c.me {
                art.rect(at(0.0, TALL - 3.0), size(WIDE, 3.0), PLAIN);
                for y in [0.0, TALL] {
                    art.rect(at(0.0, y), [WIDE * s, 1.0], BORDER);
                }
                for x in [0.0, WIDE] {
                    art.rect(at(x, 0.0), [1.0, TALL * s], BORDER);
                }
            }
        }
    }

    pub fn draw_announcement(&mut self, a: &Announcement) {
        const COMES: f32 = 0.09; // seconds
        const GROWS: f32 = 0.144;
        const HOLDS: f32 = 1.9;
        const LEAVES: f32 = 0.43;
        const WIDE: f32 = 641.0;
        const TALL: f32 = 205.0;
        const TOP: f32 = 65.47;
        const FACE: f32 = 143.0;
        if a.since < 0.0 || a.since > HOLDS + LEAVES {
            return;
        }
        let gone = ((HOLDS + LEAVES - a.since) / LEAVES).clamp(0.0, 1.0);
        let alpha = (a.since / GROWS).min(1.0) * gone;
        let s = 0.4 + 0.25 * (a.since / (COMES + GROWS)).clamp(0.0, 1.0);
        let art = &mut self.art;
        // ours: below the cards, which are always there
        let middle = [art.width() / 2.0, TOP + 40.0 + TALL / 2.0];
        let at = |x: f32, y: f32| {
            [
                middle[0] + (x - WIDE / 2.0) * s,
                middle[1] + (y - TALL / 2.0) * s,
            ]
        };
        let size = [WIDE * s, TALL * s];
        let tint = if a.me { YOU } else { ENEMY };
        // the two parts of the panel, without the ornaments around it nor its cut corner
        art.blur(at(54.0, 26.0), [534.0 * s, 106.0 * s], 6.0, alpha);
        art.blur(at(54.0, 132.0), [490.0 * s, 41.0 * s], 6.0, alpha);
        if art.find("ffa_back").is_some() {
            art.image("ffa_back", at(0.0, 0.0), size, black(0.3 * alpha));
            art.image("ffa_color", at(0.0, 0.0), size, tint.faded(alpha));
            art.image("ffa_border", at(0.0, 0.0), size, white(alpha));
        } else {
            art.rect(
                at(54.0, 26.0),
                [534.0 * s, 106.0 * s],
                tint.faded(0.75 * alpha),
            );
            art.rect(at(54.0, 132.0), [534.0 * s, 41.0 * s], black(0.5 * alpha));
            for y in [26.0, 132.0, 173.0] {
                art.rect(at(54.0, y), [534.0 * s, 1.0], white(0.6 * alpha));
            }
        }
        let to = at(54.0, (TALL - FACE) / 2.0 - 3.0);
        art.image(
            &format!("face:{}", a.face),
            to,
            [FACE * s, FACE * s],
            white(alpha),
        );
        let x = (54.0 + FACE + WIDE - 60.0) / 2.0;
        // over the line that divides the panel, and the name under it; a long line gets smaller, as the one of the game
        for (face, points, text, y, seen) in [
            (Face::Title, 62.0, &a.title, 79.0, 1.0),
            (Face::Medium, 22.0, &a.name, 151.0, 0.85),
        ] {
            let most = 350.0 * s;
            let wide = art.measure(face, points * s, text, 0.0)[0];
            let points = points * s * (most / wide.max(1.0)).min(1.0);
            art.centered(face, points, at(x, y), text, white(seen * alpha));
        }
        let corner = at(WIDE - 46.0, TALL - 33.0);
        art.diamond(corner, 29.7 * s, black(0.6 * alpha), true);
        let number = a.number.to_string();
        art.centered_with(
            Face::Title,
            20.0 * s,
            corner,
            &number,
            white(alpha),
            NONE,
            0.0,
        );
    }

    pub fn draw_streak(&mut self, s: &Streak) {
        const WIDE: f32 = 501.36;
        const TOP: f32 = 992.0;
        const LINE: f32 = 28.0;
        const UNDER: f32 = 5.0;
        const TALL: f32 = 25.0;
        const EDGE: f32 = 7.0;
        const POINTS: f32 = 18.0;
        const GOES: f32 = 0.398;
        let art = &mut self.art;
        let at = [art.width() / 2.0 - WIDE / 2.0, TOP + LINE + UNDER];
        let title = [art.width() / 2.0, TOP + LINE / 2.0];
        art.centered(Face::Bold, POINTS, title, &s.title, PLAIN);
        // the same title grows and goes with each kill
        let t = s.since / GOES;
        if (0.0..1.0).contains(&t) {
            let points = POINTS * (1.0 + 2.0 * t);
            let tint = YOU.faded(1.0 - t);
            art.centered_with(Face::Bold, points, title, &s.title, tint, NONE, 0.0);
        }
        art.blur(at, [WIDE, TALL], 8.0, 1.0);
        art.rect(at, [WIDE, TALL], color(0.1128, 0.1128, 0.1128, 0.25));
        for y in [0.0, TALL - 1.0] {
            art.rect([at[0], at[1] + y], [WIDE, 1.0], PLAIN);
        }
        for x in [0.0, WIDE - 1.0] {
            art.rect([at[0] + x, at[1]], [1.0, TALL], PLAIN);
        }
        let bar = [at[0] + EDGE, at[1] + EDGE];
        let (w, h) = (WIDE - 2.0 * EDGE, TALL - 2.0 * EDGE);
        art.rect(bar, [w, h], white(0.2));
        art.rect(
            bar,
            [w * s.left.clamp(0.0, 1.0), h],
            full(0.118_421, 0.541_176, 0.390_766),
        );
    }

    /// Not in the original: a line over the middle of the lower half, for what whoever plays has to know now.
    pub fn draw_notice(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let art = &mut self.art;
        let wide = art.measure(Face::Medium, 15.0, text, 1.0)[0] + 48.0;
        let (at, size) = ([art.width() / 2.0 - wide / 2.0, 742.0], [wide, 34.0]);
        art.blur(at, size, 8.0, 1.0);
        art.rect(at, size, black(0.45));
        art.rect(at, [size[0], 1.0], white(0.5));
        let middle = [art.width() / 2.0, at[1] + size[1] / 2.0];
        art.centered_with(Face::Medium, 15.0, middle, text, PLAIN, NONE, 1.0);
    }
}
