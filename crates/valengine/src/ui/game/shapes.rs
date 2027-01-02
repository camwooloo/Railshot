//! The look that is our own: its colors, and the round shapes that every part of the display and of the menus is made of.
use super::art::{Face, HudArt, HudColor, HudImage, color, full};
use crate::ui::list::At;
use std::f32::consts::PI;
use wgpu::TextureView;

pub const INK: HudColor = full(0.006, 0.0056, 0.0052);
pub const STONE: HudColor = full(0.0232, 0.0203, 0.0176);
pub const BONE: HudColor = full(0.8879, 0.8469, 0.7758);
/// Whoever plays, and what matters now.
pub const ORANGE: HudColor = full(1.0, 0.0742, 0.006);
/// The others.
pub const SKY: HudColor = full(0.2016, 0.5711, 0.855);
pub const RED: HudColor = full(1.0, 0.0331, 0.0578);
pub const MINT: HudColor = full(0.0685, 0.7305, 0.3231);
/// What is behind words over the game.
pub const GLASS: HudColor = color(0.006, 0.0056, 0.0052, 0.74);

pub const fn bone(a: f32) -> HudColor {
    color(0.8879, 0.8469, 0.7758, a)
}

pub const fn ink(a: f32) -> HudColor {
    color(0.006, 0.0056, 0.0052, a)
}

/// From one color to the other.
pub fn blend(a: HudColor, b: HudColor, t: f32) -> HudColor {
    let t = t.clamp(0.0, 1.0);
    let m = |a: f32, b: f32| a + (b - a) * t;
    color(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b), m(a.a, b.a))
}

/// Fast at first, and then slower.
pub fn eased(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl HudArt {
    /// With round corners, on whole pixels.
    pub fn panel(&mut self, at: At, size: At, round: f32, tint: HudColor) {
        let s = self.unit();
        let a = at.map(|v| (v * s).round());
        let b = [0, 1].map(|k| ((at[k] + size[k]) * s).round().max(a[k] + 1.0));
        let round = (round * s)
            .min((b[0] - a[0]) / 2.0)
            .min((b[1] - a[1]) / 2.0);
        self.list.round_rect(a, b, tint.packed(), round);
    }

    /// The same where it will be moved afterwards.
    pub fn soft_panel(&mut self, at: At, size: At, round: f32, tint: HudColor) {
        let s = self.unit();
        let (a, b) = (at.map(|v| v * s), [0, 1].map(|k| (at[k] + size[k]) * s));
        self.list.round_rect(a, b, tint.packed(), round * s);
    }

    /// A line inside of a box with round corners.
    pub fn ring(&mut self, at: At, size: At, round: f32, tint: HudColor, thick: f32) {
        if tint.a <= 0.0 {
            return;
        }
        let s = self.unit();
        let round = round.min(size[0] / 2.0).min(size[1] / 2.0);
        let n = ((round * s / 2.0) as usize).clamp(3, 16);
        let mut p = Vec::with_capacity(4 * (n + 1));
        for (k, [x, y]) in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .into_iter()
            .enumerate()
        {
            let c = [
                at[0] + round + x * (size[0] - 2.0 * round),
                at[1] + round + y * (size[1] - 2.0 * round),
            ];
            for e in 0..=n {
                let a = PI + (k as f32 + e as f32 / n as f32) * PI / 2.0;
                p.push([(c[0] + a.cos() * round) * s, (c[1] + a.sin() * round) * s]);
            }
        }
        self.list.outline(&p, tint.packed(), thick * s);
    }

    pub fn disc(&mut self, c: At, r: f32, tint: HudColor) {
        let s = self.unit();
        self.list.disc(c.map(|v| v * s), r * s, tint.packed(), 0);
    }

    /// A piece of a ring with round ends. In degrees from the right, clockwise.
    pub fn arc(&mut self, c: At, r: f32, (from, to): (f32, f32), tint: HudColor, thick: f32) {
        if to <= from || tint.a <= 0.0 {
            return;
        }
        let s = self.unit();
        let n = (((to - from) / 360.0 * r * s).ceil() as i32).clamp(4, 180);
        let (a, b) = (from * PI / 180.0, to * PI / 180.0);
        let at = c.map(|v| v * s);
        self.list
            .arc_line(at, r * s, (a, b), n, tint.packed(), thick * s);
    }

    /// A round piece of a picture. `on`: from a place around its middle, in units, to one of the picture.
    pub fn porthole(
        &mut self,
        view: &TextureView,
        c: At,
        r: f32,
        tint: HudColor,
        on: impl Fn(At) -> At,
    ) {
        let s = self.unit();
        let n = ((r * s) as usize).clamp(24, 128);
        let rim = (0..n).map(|k| {
            let a = k as f32 / n as f32 * 2.0 * PI;
            [a.cos() * r, a.sin() * r]
        });
        let all: Vec<_> = (std::iter::once([0.0; 2]).chain(rim))
            .map(|p| ([(c[0] + p[0]) * s, (c[1] + p[1]) * s], on(p)))
            .collect();
        self.list.fan(view, &all, tint.packed());
    }

    /// Somebody's face in a circle.
    pub fn face(&mut self, file: &str, c: At, r: f32, back: HudColor, alpha: f32) {
        self.disc(c, r, back.faded(alpha));
        if let Some(g) = self.find(&format!("face:{file}")) {
            let inside = r - 1.5;
            self.porthole(&g.view, c, inside, full(1.0, 1.0, 1.0).faded(alpha), |p| {
                [0.5 + p[0] / inside * 0.48, 0.46 + p[1] / inside * 0.46]
            });
            let edge = back.faded(alpha);
            self.arc(c, r - 0.9, (0.0, 360.0), edge, 2.2);
        }
    }

    /// The shadow of a weapon, in one color, inside a box: at its left, its middle or its right (0 to 1).
    pub fn gun(&mut self, name: &str, at: At, size: At, side: f32, tint: HudColor) {
        let Some(g) = self.find(&format!("kill:{name}")) else {
            return;
        };
        let own = fitted(&g, size);
        let to = [
            at[0] + (size[0] - own[0]) * side,
            at[1] + (size[1] - own[1]) / 2.0,
        ];
        self.picture(Some(&g), to, own, tint, (false, false));
    }

    pub fn gun_size(&self, name: &str, most: At) -> At {
        let g = self.find(&format!("kill:{name}"));
        g.map_or([0.0; 2], |g| fitted(&g, most))
    }

    /// Around that place, with a soft dark edge, for words that stand over the game without a panel.
    #[allow(clippy::too_many_arguments)]
    pub fn edged(
        &mut self,
        face: Face,
        points: f32,
        c: At,
        text: &str,
        tint: HudColor,
        edge: HudColor,
        spread: f32,
    ) {
        const ONCE: usize = 8;
        for k in 0..ONCE {
            let (s, x) = (k as f32 * PI * 2.0 / ONCE as f32).sin_cos();
            let at = [c[0] + x * spread, c[1] + s * spread];
            self.centered(face, points, at, text, edge.faded(0.13));
        }
        self.centered(face, points, c, text, tint);
    }

    /// Its middle line at `y`, from the left.
    pub fn line(&mut self, face: Face, points: f32, x: f32, y: f32, text: &str, tint: HudColor) {
        if text.is_empty() {
            return;
        }
        let wide = self.measure(face, points, text, 0.0)[0];
        self.centered(face, points, [x + wide / 2.0, y], text, tint);
    }

    /// To the right edge.
    pub fn line_to(&mut self, face: Face, points: f32, x: f32, y: f32, text: &str, tint: HudColor) {
        let wide = self.measure(face, points, text, 0.0)[0];
        self.line(face, points, x - wide, y, text, tint);
    }

    /// No longer than that: what is too much is left out.
    pub fn cut(&self, face: Face, points: f32, text: &str, most: f32) -> String {
        if self.measure(face, points, text, 0.0)[0] <= most {
            return text.into();
        }
        let mut t = text.to_string();
        while t.pop().is_some() {
            let now = format!("{}…", t.trim_end());
            if self.measure(face, points, &now, 0.0)[0] <= most {
                return now;
            }
        }
        t
    }

    /// Round at both ends, with a part of it filled.
    pub fn meter(&mut self, at: At, size: At, part: f32, back: HudColor, tint: HudColor) {
        let round = size[1] / 2.0;
        self.panel(at, size, round, back);
        let wide = size[0] * part.clamp(0.0, 1.0);
        if wide > 0.5 {
            self.panel(at, [wide.max(size[1]), size[1]], round, tint);
        }
    }
}

fn fitted(g: &HudImage, most: At) -> At {
    let s = (most[0] / g.w).min(most[1] / g.h);
    [g.w * s, g.h * s]
}
