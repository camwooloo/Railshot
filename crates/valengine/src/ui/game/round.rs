//! How a round or a match ended, and what the screen says to whoever can defuse the spike.
use super::art::{Face, HudColor};
use super::shapes::{BONE, GLASS, INK, ORANGE, RED, bone, eased, ink};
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

    /// `progress`: from 0 to 1, or none while it can be done and is not.
    pub fn draw_defuse(&mut self, key: i32, progress: Option<f32>) {
        const MIDDLE: f32 = 690.0;
        const TALL: f32 = 48.0;
        const POINTS: f32 = 14.0;
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let Some(progress) = progress else {
            let words = "Hold to defuse";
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
        art.arc(c, r, (88.0, 92.0), BONE, 12.0);
        let text = format!("{}", (part * 100.0) as i32);
        art.centered(Face::Title, 22.0, c, &text, BONE);
        art.edged(
            Face::Medium,
            12.0,
            [center, MIDDLE + 70.0],
            "Defusing",
            BONE,
            ink(0.8),
            1.2,
        );
    }
}
