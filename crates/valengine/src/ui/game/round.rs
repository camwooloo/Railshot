//! How a round or a match ended, and what the screen says to whoever can defuse the spike.
use super::art::{Face, HudArt, HudColor};
use super::shapes::{BONE, GLASS, INK, MINT, ORANGE, RED, bone, eased, ink};
use super::{GameHud, key_icon};
use crate::ui::list::At;

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub title: String,
    pub detail: String,
    pub good: bool,
    /// Seconds on the screen and until it leaves.
    pub since: f32,
    pub left: f32,
}

impl GameHud {
    /// A panel for more than one line.
    pub fn draw_frame(&mut self, at: At, size: At, tint: HudColor, alpha: f32) {
        let round = (size[1] / 2.0).min(22.0);
        self.art.panel(at, size, round, tint.faded(alpha));
    }

    /// Large words, and under them in a bar what they mean. They come in from both sides and meet.
    pub fn draw_outcome(&mut self, o: &Outcome) {
        const TITLE: f32 = 236.0;
        const POINTS: f32 = 76.0;
        const LEAVES: f32 = 0.3;
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let gone = eased(o.left / LEAVES);
        let comes = eased(o.since / 0.45);
        let team = if o.good { ORANGE } else { RED };
        let alpha = comes * gone;
        let wide = art.measure(Face::Title, POINTS, &o.title, 0.0)[0];
        let points = POINTS * ((art.width() - 200.0) / wide.max(1.0)).min(1.0);
        let x = center - 120.0 * (1.0 - comes);
        let (tint, edge) = (BONE.faded(alpha), ink(0.75 * alpha));
        art.edged(Face::Title, points, [x, TITLE], &o.title, tint, edge, 2.5);
        let after = eased((o.since - 0.12) / 0.45);
        if o.detail.is_empty() || after <= 0.0 {
            return;
        }
        const TALL: f32 = 42.0;
        let wide = art.measure(Face::Bold, 14.0, &o.detail, 0.0)[0] + 44.0;
        let x = center + 120.0 * (1.0 - after);
        let at = [x - wide / 2.0, TITLE + 62.0];
        let alpha = after * gone;
        art.panel(at, [wide, TALL], TALL / 2.0, team.faded(alpha));
        let c = [x, at[1] + TALL / 2.0];
        let on = if o.good { INK } else { BONE };
        art.centered(Face::Bold, 14.0, c, &o.detail, on.faded(alpha));
    }

    /// `progress`: from 0 to 1, or none while it can be done and is not. `half`: the first half of it is kept.
    pub fn draw_hold(
        &mut self,
        key: i32,
        words: &str,
        doing: &str,
        progress: Option<f32>,
        half: bool,
    ) {
        const MIDDLE: f32 = 690.0;
        const TALL: f32 = 48.0;
        const POINTS: f32 = 14.0;
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let Some(progress) = progress else {
            let icon = key_icon::width(art, key);
            let wide = icon + art.measure(Face::Medium, POINTS, words, 0.0)[0] + 42.0;
            let at = [center - wide / 2.0, MIDDLE - TALL / 2.0];
            art.panel(at, [wide, TALL], TALL / 2.0, GLASS);
            let to = [at[0] + 12.0, MIDDLE - key_icon::HEIGHT / 2.0];
            key_icon::draw(art, key, to, 1.0);
            art.line(
                Face::Medium,
                POINTS,
                to[0] + icon + 12.0,
                MIDDLE,
                words,
                BONE,
            );
            return;
        };
        // a ring, with a mark at the half that is kept
        let (c, r) = ([center, MIDDLE], 44.0);
        art.disc(c, r + 8.0, GLASS);
        art.arc(c, r, (0.0, 360.0), bone(0.16), 8.0);
        let part = progress.clamp(0.0, 1.0);
        art.arc(c, r, (-90.0, -90.0 + 360.0 * part), ORANGE, 8.0);
        if half {
            art.arc(c, r, (88.0, 92.0), BONE, 12.0);
        }
        let text = format!("{}", (part * 100.0) as i32);
        art.centered(Face::Title, 22.0, c, &text, BONE);
        art.edged(
            Face::Medium,
            12.0,
            [center, MIDDLE + 70.0],
            doing,
            BONE,
            ink(0.8),
            1.2,
        );
    }

    /// Left of the clock: the money, which round it is, and whether whoever plays carries the charge.
    pub fn draw_purse(&mut self, money: i32, round: i32, charge: bool, buys: bool) {
        const TALL: f32 = 40.0;
        const MIDDLE: f32 = 43.0;
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let text = with_gap(money);
        let wide = art.measure(Face::Bold, 16.0, &text, 0.0)[0] + 56.0;
        let right = center - 176.0;
        let at = [right - wide, MIDDLE - TALL / 2.0];
        let (back, front) = if buys { (ORANGE, INK) } else { (GLASS, BONE) };
        art.panel(at, [wide, TALL], TALL / 2.0, back);
        let c = [at[0] + 21.0, MIDDLE];
        coin(art, c, 9.0, front);
        art.line(Face::Bold, 16.0, at[0] + 38.0, MIDDLE, &text, front);
        let text = format!("Round {round}");
        let x = center + 176.0;
        let wide = art.measure(Face::Medium, 12.5, &text, 0.0)[0] + 36.0;
        art.panel([x, at[1]], [wide, TALL], TALL / 2.0, GLASS);
        let c = [x + wide / 2.0, MIDDLE];
        art.centered(Face::Medium, 12.5, c, &text, bone(0.85));
        if charge {
            let words = "You have the charge";
            let wide = art.measure(Face::Bold, 12.5, words, 0.0)[0] + 58.0;
            let at = [center - wide / 2.0, 104.0];
            art.panel(at, [wide, 34.0], 17.0, GLASS);
            art.diamond([at[0] + 21.0, 121.0], 8.0, ORANGE, true);
            art.line(Face::Bold, 12.5, at[0] + 38.0, 121.0, words, BONE);
        }
    }

    /// Over the charge, also through walls, with the metres to it.
    pub fn draw_charge(&mut self, at: At, away: f32) {
        let art = &mut self.art;
        art.diamond(at, 15.0, ink(0.75), true);
        art.diamond(at, 11.5, ORANGE, true);
        let text = format!("{:.0} m", away / 100.0);
        let c = [at[0], at[1] + 25.0];
        art.edged(Face::Bold, 11.0, c, &text, BONE, ink(0.8), 1.2);
    }

    /// Over the heads of the own side, also through walls: a name, where it is, how far in cm, and whether it has the charge.
    pub fn draw_tags(&mut self, tags: &[(String, At, f32, bool)]) {
        const FAR: f32 = 2500.0;
        let art = &mut self.art;
        for (name, at, away, charge) in tags {
            let near = 1.0 - (away / FAR).min(1.0);
            let size = 4.0 + 2.5 * near;
            let edge = ink(0.75);
            let s = art.unit();
            let low = at[1];
            let mark = |r: f32, down: f32| {
                [[-r, -r * 0.9], [r, -r * 0.9], [0.0, r * 0.7]]
                    .map(|p| [(at[0] + p[0]) * s, (low + p[1] + down) * s])
            };
            art.list
                .convex(&mark(size + 2.5, 0.4), edge.packed(), false);
            art.list.convex(&mark(size, 0.0), MINT.packed(), false);
            if *charge {
                art.diamond([at[0], low - 38.0], 9.0, INK, true);
                art.diamond([at[0], low - 38.0], 6.5, ORANGE, true);
            }
            if near > 0.0 {
                let c = [at[0], low - 17.0];
                let alpha = (near * 3.0).min(1.0);
                let (tint, edge) = (BONE.faded(alpha), ink(0.8 * alpha));
                art.edged(Face::Medium, 10.5, c, name, tint, edge, 1.2);
            }
        }
    }
}

/// Money, as it is drawn everywhere: a ring around a dot.
pub fn coin(art: &mut HudArt, c: At, r: f32, tint: HudColor) {
    art.arc(c, r, (0.0, 360.0), tint, r * 0.26);
    art.disc(c, r * 0.4, tint);
}

/// "4 200"
pub fn with_gap(n: i32) -> String {
    if n >= 1000 {
        format!("{} {:03}", n / 1000, n % 1000)
    } else {
        n.to_string()
    }
}
