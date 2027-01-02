//! The top of the screen (GameInfoHUD) and the scoreboard (scoreboardContent) of the game.
use super::GameHud;
use super::art::{Face, HudColor, NONE, PLAIN, color, full, white};

const ALLY_BAR: HudColor = color(0.1333, 0.5412, 0.3961, 0.375);
const ENEMY_BAR: HudColor = color(0.8745, 0.1059, 0.0941, 0.375);
const LOW: HudColor = full(0.8745, 0.1059, 0.0941);
const BOARD: HudColor = color(0.013, 0.0168, 0.0212, 0.6);
const ROW: HudColor = color(0.013, 0.0168, 0.0212, 0.4);
const ALLY_ROW: HudColor = color(0.0931, 0.7305, 0.552, 0.702);
const ENEMY_ROW: HudColor = color(0.8745, 0.1059, 0.0941, 0.55);
const TEXT: HudColor = full(0.8469, 0.8469, 0.8469);
const ME: HudColor = full(0.8148, 0.8469, 0.305);
const CLOCK_SPACING: f32 = -2.0;
const TITLE_SPACING: f32 = 1.0;
/// Of each team.
const SEATS: usize = 5;

#[derive(Clone, Debug, Default)]
pub struct Side {
    pub score: i32,
    /// Files of the agents.
    pub alive: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    None,
    Attacker,
    Defender,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ultimate {
    #[default]
    None,
    Ready,
    Active,
}

#[derive(Clone, Debug, Default)]
pub struct Top {
    pub mine: Side,
    pub theirs: Side,
    /// Of the player, from 0 to 1.
    pub life: f32,
    /// Seconds.
    pub clock: f64,
    /// Planted: it takes the place of the clock.
    pub spike: bool,
    /// Of the player.
    pub role: Role,
    pub ultimate: Ultimate,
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
}

impl Board {
    /// Width all of the columns share.
    pub const COLUMNS: f32 = 534.0;
}

impl GameHud {
    /// PlayerParticipantWidget: what is behind the portrait of who has the ultimate ready, or is using it.
    fn draw_ultimate(&mut self, top: &Top, x: f32) {
        if self.ultimate != top.ultimate {
            self.ultimate_since = top.now;
        }
        self.ultimate = top.ultimate;
        let since = (top.now - self.ultimate_since) as f32;
        let time = (top.now % 600.0) as f32;
        let art = &mut self.art;
        match top.ultimate {
            Ultimate::None => return,
            Ultimate::Ready => {
                // the panel of the game has one more layer, of UI_Onfire, that never shows in a match
                let (at, size) = ([x, 18.16], [44.0, 51.45]);
                art.image("ultimate", at, size, color(1.0, 1.0, 0.265, 0.5));
                art.sparks(at, size, color(0.695, 0.731, 0.263, 0.35), time);
            }
            Ultimate::Active => {
                let (at, size) = ([x, 15.8], [44.0, 52.5]);
                let a = 0.25 - 0.05 * (since / 0.25).min(1.0);
                art.image("ultimate", at, size, color(0.0, 0.8, 0.289, a));
                art.sparks(at, size, color(0.133, 0.54, 0.396, 0.35), time);
            }
        }
        art.rect([x, 16.7], [44.0, 1.0], PLAIN);
    }

    pub fn draw_top(&mut self, top: &Top) {
        let center = self.art.width() / 2.0;
        for enemy in [false, true] {
            // the right side is the left one in a mirror
            let at = |x: f32, w: f32| if enemy { center + x } else { center - x - w };
            let team = if enemy { &top.theirs } else { &top.mine };
            let bar = if enemy { ENEMY_BAR } else { ALLY_BAR };
            let art = &mut self.art;
            art.mirrored("top_line", [at(0.0, 128.0), 15.0], [128.0; 2], PLAIN, enemy);
            art.rect([at(126.0, 441.0), 17.2], [441.0, 1.1], white(0.5));
            art.rect([at(123.0, 6.0), 17.2], [6.0, 1.1], PLAIN);
            art.rect([at(561.0, 6.0), 17.2], [6.0, 1.1], PLAIN);
            let end = [32.0, 40.0];
            art.piece("top_end", [at(165.0, 32.0), 30.0], end, bar, !enemy);
            art.rect([at(197.0, 336.0), 30.0], [336.0, 40.0], bar);
            art.piece("top_end", [at(533.0, 32.0), 30.0], end, bar, enemy);
            let to = [at(99.0, 88.0), 30.0];
            art.mirrored("top_score", to, [88.0, 40.0], white(0.25), enemy);
            let to = [center + if enemy { 138.3 } else { -137.0 }, 50.0];
            art.centered(Face::Regular, 22.0, to, &team.score.to_string(), PLAIN);
            // the ones alive, from the middle of the screen outwards
            for (k, face) in team.alive.iter().take(SEATS).enumerate() {
                let x = 207.0 + 67.2 * k as f32;
                if !enemy {
                    self.draw_ultimate(top, at(x + 0.6, 44.0));
                }
                let art = &mut self.art;
                let to = [at(x + 2.6, 40.0), 29.7];
                art.image(&format!("face:{face}"), to, [40.0, 40.0], PLAIN);
                let (to, size) = ([at(x + 0.6, 44.0), 74.0], [44.0, 10.0]);
                art.image("top_life", to, size, white(0.25));
                if enemy {
                    continue; // their life is not known
                }
                art.image("top_life", to, size, white(0.5));
                let tint = if top.life < 0.5 { LOW } else { white(0.9) };
                let to = [at(x + 2.6, 40.0), 76.0];
                art.part("top_life", to, [40.0, 6.0], top.life, tint);
            }
            let art = &mut self.art;
            if top.role != Role::None && team.alive.len() <= SEATS {
                let attacks = (top.role == Role::Attacker) != enemy;
                let name = if attacks { "attackers" } else { "defenders" };
                art.image(name, [at(533.0, 20.0), 40.0], [20.0, 20.0], bar.faded(2.0));
            }
            // the drills have bigger teams than the game: how many more
            if team.alive.len() > SEATS {
                let more = format!("+{}", team.alive.len() - SEATS);
                let to = [at(547.0, 0.0), 50.0];
                art.centered(Face::Medium, 13.0, to, &more, white(0.9));
            }
        }
        let art = &mut self.art;
        if top.spike {
            const SPIKE: f32 = 65.0;
            let at = [center - SPIKE / 2.0, 49.0 - SPIKE / 2.0];
            art.image("spike_planted", at, [SPIKE, SPIKE], PLAIN);
            return;
        }
        self.draw_clock(top.clock);
    }

    pub fn draw_clock(&mut self, clock: f64) {
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let glass = white(0.35);
        let end = [32.0, 64.0];
        art.piece("top_clock", [center - 62.0, 17.0], end, glass, false);
        art.rect([center - 30.0, 26.75], [60.0, 44.5], glass);
        art.piece("top_clock", [center + 30.0, 17.0], end, glass, true);
        let seconds = clock.max(0.0) as i32;
        let text = format!("{}:{:02}", seconds / 60, seconds % 60);
        for (at, tint) in [
            ([center + 2.0, 51.0], color(0.0, 0.0, 0.0, 0.2)),
            ([center, 49.0], PLAIN),
        ] {
            art.centered_with(Face::Regular, 28.0, at, &text, tint, NONE, CLOCK_SPACING);
        }
    }

    /// scoreboardHeader, scoreboardPlayerCardAllyExtended3 and the line that closes the panel: one row for each player.
    pub fn draw_board(&mut self, rows: &[Board]) {
        const WIDTH: f32 = 776.0;
        const HEAD: f32 = 30.0;
        const CARD: f32 = 34.0;
        const FOOT: f32 = 20.0;
        const PORTRAIT: f32 = 71.0;
        const COLUMNS: f32 = 242.0;
        let Some(place) = rows.first().map(|r| &r.place) else {
            return;
        };
        let art = &mut self.art;
        let all = CARD * rows.len() as f32;
        let left = art.width() / 2.0 - WIDTH / 2.0;
        let top = 534.0 - (HEAD + all + FOOT) / 2.0;
        let (first, foot) = (top + HEAD, top + HEAD + all);
        let head = top + HEAD / 2.0;
        // the colors of the game alone cannot be read over a bright map: a dark back under all of them
        if rows.len() > 1 {
            let back = color(0.013, 0.0168, 0.0212, 0.82);
            art.rect([left, top], [WIDTH, HEAD + all + FOOT], back);
        }
        art.rect([left, top], [WIDTH, HEAD], BOARD);
        art.rect([left, first], [WIDTH, all], ROW);
        art.rect([left, foot], [WIDTH, FOOT], BOARD);
        let title = art.measure(Face::Medium, 9.0, "NAME", TITLE_SPACING);
        let at = [left + 77.0 + title[0] / 2.0, head];
        art.centered_with(Face::Medium, 9.0, at, "NAME", PLAIN, NONE, TITLE_SPACING);
        for (r, board) in rows.iter().enumerate() {
            let row = first + CARD * r as f32;
            let middle = row + CARD / 2.0;
            let shown = if board.alive { 1.0 } else { 0.5 };
            let (team, mine) = if board.me {
                (ALLY_ROW, ME)
            } else {
                (ENEMY_ROW, TEXT)
            };
            let (mine, text) = (mine.faded(shown), TEXT.faded(shown));
            let band = |x: f32, width: f32, alpha: f32| {
                let alpha = if board.alive { alpha } else { alpha * 0.35 };
                ([x, row], [width, CARD], team.faded(alpha))
            };
            let (at, size, tint) = band(left, PORTRAIT, 0.69);
            art.rect(at, size, tint);
            let (at, size, tint) = band(left + PORTRAIT, COLUMNS - PORTRAIT, 0.557);
            art.rect(at, size, tint);
            let face = format!("face:{}", board.face);
            art.image(&face, [left + 1.0, row], [CARD, CARD - 1.0], white(shown));
            let name = art.measure(Face::Medium, 12.0, &board.name, 0.0);
            let at = [left + 75.0 + name[0] / 2.0, middle];
            art.centered(Face::Medium, 12.0, at, &board.name, mine);
            let mut x = left + COLUMNS;
            for (k, c) in board.columns.iter().enumerate() {
                let (at, size, tint) = band(x, c.width, if k % 2 == 1 { 0.3 } else { 0.5 });
                art.rect(at, size, tint);
                if r == 0 {
                    let at = [x + c.width / 2.0, head];
                    art.centered_with(Face::Medium, 9.0, at, &c.title, PLAIN, NONE, TITLE_SPACING);
                }
                let each = c.width / c.values.len().max(1) as f32;
                for (k, v) in c.values.iter().enumerate() {
                    let at = [x + each * (k as f32 + 0.5), middle];
                    art.centered(Face::Medium, 11.0, at, v, mine);
                }
                if let Some(gun) = art.find(&format!("gun:{}", c.weapon)) {
                    // the weapon and, next to it, the shield
                    let s = (108.8 / gun.w).min(28.0 / gun.h).min(1.0);
                    let size = [gun.w * s, gun.h * s];
                    let at = [x + (c.width - 30.0 - size[0]) / 2.0, middle - size[1] / 2.0];
                    art.picture(Some(&gun), at, size, text, (false, false));
                    let at = [x + c.width - 25.0, middle - 10.0];
                    art.image("armor", at, [20.0, 20.0], text);
                }
                x += c.width;
            }
            if r > 0 {
                art.rect([left, row], [WIDTH, 1.0], BOARD);
            }
        }
        for y in [first - 1.0, foot] {
            art.rect([left, y], [WIDTH, 1.0], white(0.5));
            art.rect([left, y], [4.0, 1.0], PLAIN);
            art.rect([left + WIDTH - 4.0, y], [4.0, 1.0], PLAIN);
        }
        for (r, _) in rows.iter().enumerate().filter(|(_, b)| b.me) {
            let row = first + CARD * r as f32;
            for y in [row, row + CARD - 1.0] {
                art.rect([left, y], [WIDTH, 1.0], ME);
            }
            for x in [left, left + WIDTH - 1.0] {
                art.rect([x, row], [1.0, CARD], ME);
            }
        }
        let at = [left + WIDTH / 2.0, foot + FOOT / 2.0];
        art.centered_with(Face::Regular, 9.0, at, place, PLAIN, NONE, TITLE_SPACING);
    }

    /// The version of the client, in the corner of the screen.
    pub fn draw_version(&mut self, version: &str) {
        if version.is_empty() {
            return;
        }
        let text = format!("Client Version: {version}");
        let size = self.art.measure(Face::Regular, 10.0, &text, 0.0);
        let at = [self.art.width() - 51.0 - size[0], 1066.0 - size[1] / 2.0];
        let tint = full(0.156, 0.156, 0.156);
        self.art.text(Face::Regular, 10.0, at, &text, tint);
    }

    /// PlayerFacingPerf: the line of numbers over everything else.
    pub fn draw_stats(&mut self, stats: &[(&str, String)]) {
        const BACK: HudColor = color(0.7917, 0.7917, 0.7917, 0.2);
        const NAME: HudColor = full(0.8125, 0.8125, 0.8125);
        const VALUE: HudColor = full(0.2396, 0.8567, 1.0);
        let art = &mut self.art;
        let mut x = 16.0;
        for (name, value) in stats {
            let label = format!("{name}: ");
            let a = art.measure(Face::Regular, 10.0, &label, 0.0);
            let b = art.measure(Face::Bold, 10.0, value, 0.0);
            let width = a[0] + b[0] + 6.0;
            art.rect([x, 0.0], [width, 17.0], BACK);
            let at = [x + 2.0, 8.5 - a[1] / 2.0];
            art.text(Face::Regular, 10.0, at, &label, NAME);
            let at = [x + 2.0 + a[0], 8.5 - b[1] / 2.0];
            art.text(Face::Bold, 10.0, at, value, VALUE);
            x += width + 10.5;
        }
    }
}
