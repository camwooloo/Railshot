//! The look of everything of ours that is written over the game: fonts, colors, shadow and the pieces every HUD is made of. No boxes or
//! backgrounds: the pieces float on the screen.
use crate::ui::fonts::{Font, Fonts};
use crate::ui::list::{At, Color, List, rgba};
use std::rc::Rc;

/// Names and phrases.
pub const PALE: Color = rgba(236, 230, 255, 255);
/// What comes with a main number.
pub const LILAC: Color = rgba(196, 176, 255, 255);
pub const RED: Color = rgba(255, 74, 82, 255);
pub const GOLD: Color = rgba(255, 206, 84, 255);
pub const BLUE: Color = rgba(110, 200, 255, 255);

/// Light letters for names and phrases, heavy ones for numbers.
#[derive(Clone)]
pub struct HudStyle {
    pub fonts: Rc<Fonts>,
    pub text: Font,
    pub number: Font,
}

/// Pieces side by side on the same line of writing, such as the points and the accuracy.
pub struct Piece<'a> {
    pub text: &'a str,
    pub size: f32,
    pub color: Color,
    /// Space before it.
    pub gap: f32,
}

/// A number with its name under it.
pub struct Stat {
    pub value: String,
    pub name: &'static str,
    pub color: Color,
}

fn write(to: &mut List, font: Font, size: f32, at: At, color: Color, text: &str) {
    let under = at.map(|v| v + (size * 0.04).max(1.0));
    let alpha = (color >> 24) * 3 / 4;
    to.text(font, size, under, alpha << 24, text);
    to.text(font, size, at, color, text);
}

impl HudStyle {
    pub fn draw(&self, to: &mut List, font: Font, c: At, size: f32, color: Color, text: &str) {
        let t = self.fonts.measure(font, size, text);
        let at = [c[0] - t[0] / 2.0, c[1] - t[1] / 2.0];
        write(to, font, size, at, color, text);
    }

    pub fn draw_row(&self, to: &mut List, c: At, pieces: &[Piece]) {
        let ascent = |p: &Piece| self.fonts.ascent(self.number, p.size);
        let wide = |p: &Piece| self.fonts.measure(self.number, p.size, p.text)[0];
        let gap = |k: usize| if k == 0 { 0.0 } else { pieces[k].gap };
        let Some(first) = pieces.first() else { return };
        let tallest = (pieces.iter()).fold(first, |a, b| if b.size > a.size { b } else { a });
        let all = (pieces.iter().enumerate()).map(|(k, p)| gap(k) + wide(p));
        let base = c[1] - tallest.size / 2.0 + ascent(tallest);
        let mut x = c[0] - all.sum::<f32>() / 2.0;
        for (k, p) in pieces.iter().enumerate() {
            x += gap(k);
            write(
                to,
                self.number,
                p.size,
                [x, base - ascent(p)],
                p.color,
                p.text,
            );
            x += wide(p);
        }
    }

    /// A main number and what comes with it, smaller and in lilac.
    pub fn draw_pair(&self, to: &mut List, c: At, size: f32, main: &str, with: &str) {
        let pieces = [
            Piece {
                text: main,
                size,
                color: crate::ui::list::WHITE,
                gap: 0.0,
            },
            Piece {
                text: with,
                size: size * 0.62,
                color: LILAC,
                gap: size * 0.41,
            },
        ];
        self.draw_row(to, c, &pieces);
    }

    /// `name_size`: of the names under the numbers.
    pub fn draw_stats(
        &self,
        to: &mut List,
        c: At,
        stats: &[Stat],
        size: f32,
        spacing: f32,
        name_size: f32,
    ) {
        let mut x = c[0] - spacing * (stats.len() as f32 - 1.0) / 2.0;
        for s in stats {
            self.draw(to, self.number, [x, c[1]], size, s.color, &s.value);
            let under = [x, c[1] + size * 0.5 + name_size * 0.8];
            self.draw(to, self.text, under, name_size, PALE, s.name);
            x += spacing;
        }
    }
}
