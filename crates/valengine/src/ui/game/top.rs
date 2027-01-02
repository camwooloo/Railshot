//! The top of the screen, with the clock and the score in one round bar, and the list of everybody.
use super::art::Face;
use super::shapes::{BONE, GLASS, INK, ORANGE, RED, SKY, bone, ink};
use super::{EDGE, GameHud, blinking};

#[derive(Clone, Debug, Default)]
pub struct Side {
    pub score: i32,
    /// Files of the agents.
    pub alive: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Top {
    pub mine: Side,
    pub theirs: Side,
    /// Seconds.
    pub clock: f64,
    /// So many on each side: a dot for each, pale for those who fell.
    pub sides: Option<usize>,
    /// Planted: it takes the place of the clock.
    pub spike: bool,
    /// Seconds, of what moves.
    pub now: f64,
}

/// A column of the scoreboard: its values side by side, or the weapon in hand.
#[derive(Clone, Debug, Default)]
pub struct Column {
    pub title: String,
    pub width: f32,
    pub values: Vec<String>,
    pub weapon: String,
}

#[derive(Clone, Debug, Default)]
pub struct Board {
    pub face: String,
    pub name: String,
    pub place: String,
    pub alive: bool,
    /// Whoever plays here.
    pub me: bool,
    pub columns: Vec<Column>,
    /// In a match of two sides: 0 is the own one.
    pub side: Option<usize>,
}

impl Board {
    /// Width all of the columns share.
    pub const COLUMNS: f32 = 534.0;
}

/// Minutes and seconds.
fn clock_text(clock: f64) -> String {
    let seconds = clock.max(0.0) as i32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl GameHud {
    /// Where the bar at the top begins, its height and the middle of it.
    const BAR: (f32, f32, f32) = (18.0, 50.0, 43.0);

    /// Own score, clock, and the one of the others with a dot for each that lives.
    pub fn draw_top(&mut self, top: &Top) {
        let (y, tall, middle) = Self::BAR;
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let many = top.theirs.alive.len();
        let scores = [top.mine.score, top.theirs.score].map(|s| s.to_string());
        let side = (scores.each_ref())
            .map(|s| art.measure(Face::Bold, 19.0, s, 0.0)[0] + 44.0)
            .into_iter()
            .fold(74.0, f32::max);
        let half = 62.0 + side;
        art.panel([center - half, y], [2.0 * half, tall], tall / 2.0, GLASS);
        for (k, tint) in [ORANGE, SKY].into_iter().enumerate() {
            let x = if k == 0 {
                center - half + 5.0
            } else {
                center + 62.0
            };
            let (at, size) = ([x, y + 5.0], [side - 5.0, tall - 10.0]);
            art.panel(at, size, size[1] / 2.0, tint);
            let c = [x + size[0] / 2.0, middle];
            art.centered(Face::Bold, 19.0, c, &scores[k], INK);
        }
        if top.spike {
            let t = (top.now % 60.0) as f32;
            art.diamond([center, middle], 16.0, RED.faded(blinking(t)), true);
            art.centered(Face::Title, 16.0, [center, middle], "!", BONE);
        } else {
            let text = clock_text(top.clock);
            art.centered(Face::Bold, 21.0, [center, middle], &text, BONE);
        }
        if let Some(all) = top.sides {
            let left = [top.mine.alive.len(), many];
            for (side, tint) in [ORANGE, SKY].into_iter().enumerate() {
                let way = if side == 0 { -1.0 } else { 1.0 };
                for k in 0..all {
                    let c = [center + way * (70.0 + 15.0 * k as f32), y + tall + 14.0];
                    art.disc(c, 6.0, INK);
                    let lives = k < left[side];
                    art.disc(c, 4.4, if lives { tint } else { bone(0.22) });
                }
            }
        } else if many > 0 {
            const MOST: usize = 14;
            let shown = many.min(MOST);
            for k in 0..shown {
                let x = center + (k as f32 - (shown - 1) as f32 / 2.0) * 13.0;
                art.disc([x, y + tall + 13.0], 5.0, INK);
                art.disc([x, y + tall + 13.0], 3.6, SKY);
            }
        }
    }

    pub fn draw_clock(&mut self, clock: f64) {
        let (y, tall, middle) = Self::BAR;
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let wide = 124.0;
        art.panel([center - wide / 2.0, y], [wide, tall], tall / 2.0, GLASS);
        let hurry = clock > 0.0 && clock <= 10.0;
        let tint = if hurry { ORANGE } else { BONE };
        art.centered(Face::Bold, 21.0, [center, middle], &clock_text(clock), tint);
    }

    /// Everybody in one panel, whoever plays in orange.
    pub fn draw_board(&mut self, rows: &[Board]) {
        const WIDTH: f32 = 900.0;
        const SIDE: f32 = 22.0;
        const HEAD: f32 = 92.0;
        const ROW: f32 = 44.0;
        const GAP: f32 = 4.0;
        const NAMES: f32 = 300.0;
        let Some(place) = rows.first().map(|r| r.place.clone()) else {
            return;
        };
        let art = &mut self.art;
        // a little room between two sides
        const APART: f32 = 16.0;
        let down = |r: usize| match rows[r].side {
            Some(1) => APART,
            _ => 0.0,
        };
        let all = HEAD + rows.len() as f32 * (ROW + GAP) - GAP + SIDE + down(rows.len() - 1);
        let left = art.width() / 2.0 - WIDTH / 2.0;
        let top = (540.0 - all / 2.0).max(90.0);
        art.panel([left, top], [WIDTH, all], 34.0, ink(0.9));
        let inside = [left + SIDE, WIDTH - 2.0 * SIDE];
        art.line(Face::Title, 20.0, left + 36.0, top + 34.0, "Score", BONE);
        let end = left + WIDTH - 36.0;
        art.line_to(Face::Medium, 12.0, end, top + 34.0, &place, bone(0.6));
        // the columns share what the names leave
        let k = (inside[1] - NAMES) / Board::COLUMNS;
        for (r, board) in rows.iter().enumerate() {
            let y = top + HEAD + r as f32 * (ROW + GAP) + down(r);
            let middle = y + ROW / 2.0;
            let shown = if board.alive || board.me { 1.0 } else { 0.45 };
            let (back, text) = if board.me {
                (ORANGE, INK)
            } else {
                (bone(0.07), BONE.faded(shown))
            };
            art.panel([inside[0], y], [inside[1], ROW], 16.0, back);
            let rank = (r + 1).to_string();
            if let Some(side) = board.side {
                let tint = if side == 0 { ORANGE } else { SKY };
                let tint = if board.me { INK } else { tint.faded(shown) };
                art.disc([inside[0] + 24.0, middle], 6.0, tint);
            } else if rows.len() > 1 {
                let faint = if board.me { INK } else { bone(0.45) };
                art.centered(Face::Bold, 12.0, [inside[0] + 24.0, middle], &rank, faint);
            }
            let x = inside[0] + if rows.len() > 1 { 62.0 } else { 28.0 };
            let dark = if board.me { INK } else { ink(0.7) };
            art.face(&board.face, [x, middle], 17.0, dark, shown);
            art.line(Face::Medium, 13.5, x + 28.0, middle, &board.name, text);
            let mut x = inside[0] + NAMES;
            for c in &board.columns {
                let wide = c.width * k;
                if r == 0 {
                    let at = [x + wide / 2.0, top + HEAD - 18.0];
                    art.centered(Face::Medium, 10.0, at, &spoken(&c.title), bone(0.5));
                }
                if !c.values.is_empty() {
                    let text_of = c.values.join("  /  ");
                    let at = [x + wide / 2.0, middle];
                    art.centered(Face::Bold, 13.0, at, &text_of, text);
                }
                let (at, size) = ([x + 14.0, y + 11.0], [wide - 28.0, ROW - 22.0]);
                art.gun(&c.weapon, at, size, 0.5, text);
                x += wide;
            }
        }
    }

    /// Numbers for whoever wants to know how fast it runs: one quiet line in the corner.
    pub fn draw_stats(&mut self, stats: &[(&str, String)]) {
        let art = &mut self.art;
        let mut x = art.width() - EDGE;
        for (name, value) in stats.iter().rev() {
            let edge = ink(0.35);
            for (face, text, tint) in [
                (Face::Medium, *name, bone(0.6)),
                (Face::Bold, value.as_str(), BONE),
            ] {
                let wide = art.measure(face, 9.5, text, 0.0);
                x -= wide[0];
                let at = [x, 22.0 - wide[1] / 2.0];
                art.text_with(face, 9.5, at, text, tint, edge, 1.0, 0.0);
                x -= 5.0;
            }
            x -= 11.0;
        }
    }
}

/// Large letters only at the start.
fn spoken(title: &str) -> String {
    if title.len() <= 4 {
        return title.into();
    }
    let mut all = title.chars();
    let first = all.next().into_iter();
    first.chain(all.flat_map(char::to_lowercase)).collect()
}
