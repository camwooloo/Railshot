//! The chat of the game: InGameChatScreen, SharedThreadedChatWidgetV3 and ChatMessageV2, with the colors of ChatMessageStyles. Closed,
//! it shows what just came, which fades; open, everything there is and, below, the bar where one types in the game.
use super::GameHud;
use super::art::{Face, HudArt, HudColor, PLAIN, color, full};
use crate::ui::chat_log::{Channel, ChatLog};
use crate::ui::list::At;

// From the files, plus the 2 units that a button of the game keeps around what it has inside when they say nothing: the whole chat
// is inside one, and so is each message.
const LEFT: f32 = 26.02;
const WIDTH: f32 = 444.0;
const TOP: f32 = 787.0;
const BOTTOM: f32 = 1061.0;
const BAR: f32 = 32.0;
const FOOTER: f32 = 10.0;
const POINTS: f32 = 11.0;
const WRAP: f32 = 395.0;
// around the words of a message
const BEFORE: f32 = 12.0;
const ABOVE: f32 = 5.0;
const UNDER: f32 = 6.0;
/// A row of words for each unit of the letters, and what it has above them.
const ROW: f32 = 1.2;
const LIFT: f32 = 2.0;
/// Where the life starts, from the middle of the screen, and what it takes from the bottom.
const LIFE_LEFT: f32 = 430.0;
const LIFE_TALL: f32 = 84.0;
const POPUPS: usize = 11;
const BACK: HudColor = color(0.0, 0.0, 0.0, 0.35);
const BAR_BACK: HudColor = color(0.0, 0.0, 0.0, 0.5);
const HINT: HudColor = full(0.2865, 0.2865, 0.2865);

fn color_of(c: Channel) -> HudColor {
    match c {
        Channel::Match => full(0.3255, 0.5647, 0.702),
        Channel::Warning => full(1.0, 0.3438, 0.9331),
        Channel::Error => full(0.8714, 0.107, 0.0953),
        Channel::System => full(1.0, 0.7529, 0.2353),
    }
}

/// Words as the game writes them: letters of a whole number of pixels, each a whole number of them after the one before. At this
/// size the difference shows.
#[derive(Clone, Copy)]
struct Pen {
    face: Face,
    unit: f32,
    points: f32,
    /// In pixels.
    letters: f32,
}

impl Pen {
    fn new(face: Face, unit: f32) -> Self {
        let letters = (POINTS * 96.0 / 72.0 * unit).round();
        Self {
            face,
            unit,
            points: letters / unit * 72.0 / 96.0,
            letters,
        }
    }

    fn row(&self) -> f32 {
        (self.letters * ROW).round() / self.unit
    }

    fn letter(&self, art: &HudArt, c: char) -> f32 {
        let wide = art.measure(self.face, self.points, c.encode_utf8(&mut [0; 4]), 0.0)[0];
        (wide * self.unit).round() / self.unit
    }

    fn wide(&self, art: &HudArt, s: &str) -> f32 {
        s.chars().fold(0.0, |x, c| x + self.letter(art, c))
    }

    fn write(&self, art: &mut HudArt, mut at: At, s: &str, color: HudColor) {
        for c in s.chars() {
            art.text(
                self.face,
                self.points,
                at,
                c.encode_utf8(&mut [0; 4]),
                color,
            );
            at[0] += self.letter(art, c);
        }
    }

    /// The words in rows no wider than WRAP; the first row starts after the name of the channel. A word that is too long is cut.
    fn rows(&self, art: &HudArt, text: &str, mut taken: f32) -> Vec<String> {
        let mut rows = vec![String::new()];
        let space = self.wide(art, " ");
        let mut words: Vec<_> = text.split(' ').collect();
        if words.last() == Some(&"") {
            words.pop();
        }
        for word in words {
            let width = self.wide(art, word);
            let Some(row) = rows.last_mut() else { break };
            let gap = if row.is_empty() { 0.0 } else { space };
            if taken + gap + width <= WRAP {
                if gap > 0.0 {
                    row.push(' ');
                }
                row.push_str(word);
                taken += gap + width;
                continue;
            }
            taken = 0.0;
            let mut row = String::new();
            for c in word.chars() {
                let w = self.letter(art, c);
                if taken + w > WRAP {
                    rows.push(std::mem::take(&mut row));
                    taken = 0.0;
                }
                row.push(c);
                taken += w;
            }
            rows.push(row);
        }
        rows
    }
}

impl GameHud {
    /// Up, to what is older.
    pub fn scroll_chat(&mut self, notches: f32) {
        self.chat_scroll = (self.chat_scroll + notches * 40.0).max(0.0);
    }

    /// `popups`: what comes while closed; `hint`: in the bar.
    pub fn draw_chat(&mut self, chat: &ChatLog, open: bool, popups: bool, hint: &str) {
        let art = &mut self.art;
        // on a screen that is not 16:9 the life comes closer to the corner: the chat goes over it
        let up = if LEFT + WIDTH > art.width() / 2.0 - LIFE_LEFT {
            LIFE_TALL
        } else {
            0.0
        };
        let (top, bottom) = (TOP - up, BOTTOM - up);
        // the place of the bar stays empty while closed: the messages never jump
        let end = bottom - BAR - if open { FOOTER } else { 0.0 };
        if !open {
            self.chat_scroll = 0.0;
        }
        if !open && !popups {
            return;
        }
        let unit = art.unit();
        let bold = Pen::new(Face::Medium, unit);
        let plain = Pen::new(Face::Regular, unit);
        let row = plain.row();
        art.list.push_clip(
            [LEFT * unit, top * unit],
            [(LEFT + WIDTH) * unit, end * unit],
            true,
        );
        let mut y = end + self.chat_scroll;
        let mut count = 0;
        let mut whole = true; // down to the oldest one
        for l in chat.lines().iter().rev() {
            let alpha = if open { 1.0 } else { l.shown(self.now) };
            if alpha <= 0.0 {
                continue;
            }
            if y <= top || (!open && count == POPUPS) {
                whole = false;
                break;
            }
            count += 1;
            let channel = format!("({}) ", l.channel.name());
            let taken = bold.wide(art, &channel);
            let rows = plain.rows(art, &l.text, taken);
            let height = ABOVE + row * rows.len() as f32 + UNDER;
            y -= height;
            if y >= end {
                continue;
            }
            art.rect([LEFT, y], [WIDTH, height], BACK.faded(alpha));
            let at = [LEFT + BEFORE, y + ABOVE + LIFT];
            bold.write(art, at, &channel, color_of(l.channel).faded(alpha));
            for (k, words) in rows.iter().enumerate() {
                let x = at[0] + if k == 0 { taken } else { 0.0 };
                let at = [x, at[1] + row * k as f32];
                plain.write(art, at, words, PLAIN.faded(alpha));
            }
        }
        art.list.pop_clip();
        if !open {
            return;
        }
        if whole && self.chat_scroll > 0.0 {
            self.chat_scroll = (self.chat_scroll - (y - top).max(0.0)).max(0.0);
        }
        let bar = bottom - BAR;
        art.rect([LEFT, bar], [WIDTH, BAR], BAR_BACK);
        let name = Channel::System.name();
        let size = art.measure(Face::Regular, 12.0, name, 0.0);
        let at = [LEFT + BEFORE, bar + (BAR - size[1]) / 2.0];
        art.text(Face::Regular, 12.0, at, name, color_of(Channel::System));
        let at = [at[0] + 10.0 + size[0], at[1]];
        art.text(Face::Regular, 12.0, at, hint, HINT);
        // upside down while open
        let g = art.find("chat_arrow");
        let at = [LEFT + WIDTH - 27.0, bar + 4.0];
        art.picture(g.as_ref(), at, [24.0, 24.0], PLAIN, (true, true));
    }
}
