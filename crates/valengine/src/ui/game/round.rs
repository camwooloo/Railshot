//! The end of a round (Ceremony_RoundOutcome_Default): its places, colors and curves, with the words of who calls. Nothing moves once
//! the words are in. Only the fade at the end is ours. And what the screen says to whoever can defuse the spike
//! (DefusedtUsableHUDComponent), whose place on the screen is ours.
use super::art::{Face, HudArt, HudColor, NONE, PLAIN, color, full, white};
use super::{GameHud, key_icon};
use crate::ui::list::At;

const WON: HudColor = full(0.1333, 0.5412, 0.3961);
const LOST: HudColor = full(0.8745, 0.1059, 0.0941);

/// How a curve of the game goes on until its next key. Hold: the value stays and jumps.
#[derive(Clone, Copy)]
enum Until {
    Line,
    Hold,
    Curve,
}
use Until::{Curve, Hold, Line};

/// Time, value, and how it arrives and leaves.
type Key = (f32, f32, Until, f32, f32);

const fn key(t: f32, value: f32) -> Key {
    (t, value, Line, 0.0, 0.0)
}

fn along(keys: &[Key], t: f32) -> f32 {
    let mut a = keys[0];
    if t <= a.0 {
        return a.1;
    }
    for &b in keys {
        if t < b.0 {
            let d = b.0 - a.0;
            let k = (t - a.0) / d;
            let r = 1.0 - k;
            return match a.2 {
                Hold => a.1,
                Line => a.1 + (b.1 - a.1) * k,
                Curve => {
                    r * r * r * a.1
                        + 3.0 * r * r * k * (a.1 + a.4 * d / 3.0)
                        + 3.0 * r * k * k * (b.1 - b.3 * d / 3.0)
                        + k * k * k * b.1
                }
            };
        }
        a = b;
    }
    a.1
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub title: String,
    pub detail: String,
    pub good: bool,
    /// Seconds on the screen and until it leaves.
    pub since: f32,
    pub left: f32,
}

const CAP: At = [16.0, 6.0];

/// One of the four ends of the lines of a panel.
fn cap(art: &mut HudArt, at: At, alpha: f32, right: bool, bottom: bool) {
    let g = art.find("caps");
    art.picture(g.as_ref(), at, CAP, white(alpha), (right, !bottom));
}

impl GameHud {
    /// The panel of the announcements of the game: what is behind it out of focus, a line above and another below, with their ends.
    pub fn draw_frame(&mut self, at: At, size: At, tint: HudColor, alpha: f32) {
        let art = &mut self.art;
        art.blur(at, size, 8.0, alpha);
        art.rect(at, size, tint.faded(alpha));
        for bottom in [false, true] {
            let end = at[1] + size[1];
            let y = if bottom { end - 1.0 } else { at[1] };
            art.rect([at[0], y], [size[0], 1.0], white(0.5 * alpha));
            for right in [false, true] {
                let x = if right {
                    at[0] + size[0] - CAP[0]
                } else {
                    at[0]
                };
                let y = if bottom { end - CAP[1] } else { at[1] };
                cap(art, [x, y], alpha, right, bottom);
            }
        }
    }

    pub fn draw_outcome(&mut self, o: &Outcome) {
        const TOP: f32 = 135.0;
        const HEIGHT: f32 = 143.0;
        const LEAST: f32 = 258.0;
        const SIDES: f32 = 60.0;
        const POINTS: f32 = 75.0;
        const LEAVES: f32 = 0.3;
        let art = &mut self.art;
        let t = o.since;
        let stays = (o.left / LEAVES).clamp(0.0, 1.0);
        let gone = stays * stays * (3.0 - 2.0 * stays); // all of it leaves together
        let team = if o.good { WON } else { LOST };
        let words = art.measure(Face::Title, POINTS, &o.title, 0.0)[0];
        let width = LEAST.max(words + 2.0 * SIDES);
        let center = art.width() / 2.0;
        let (left, middle) = (center - width / 2.0, TOP + HEIGHT / 2.0);

        // the panel opens from the middle
        let open = along(&[key(0.253, 0.0), key(0.308, 1.0)], t);
        let seen = along(&[(0.253, 0.0, Curve, 0.0, 3.24), key(0.308, 1.0)], t) * gone;
        if open > 0.0 {
            let (at, size) = ([left, middle - HEIGHT / 2.0 * open], [width, HEIGHT * open]);
            art.blur(at, size, 8.0, seen);
            art.rect(at, size, team.faded(0.38 * seen));
        }
        // two lines grow side by side, cross each other and go to the edges, with their ends
        let wide = width * along(&[key(0.0, 0.0), key(0.116, 1.0)], t);
        let away = along(&[key(0.256, 82.0), key(0.297, 0.0)], t);
        let inwards = along(&[key(0.0, width / 2.0 - 8.0), key(0.116, 0.0)], t);
        let across = along(&[key(0.253, 82.0), key(0.308, 0.0)], t);
        if wide >= 1.0 {
            for y in [TOP + away, TOP + HEIGHT - 1.0 - away] {
                art.rect([center - wide / 2.0, y], [wide, 1.0], white(0.5 * gone));
            }
        }
        let caps = along(&[key(0.0, 0.0), key(0.014, 1.0)], t) * gone;
        for bottom in [false, true] {
            for right in [false, true] {
                let x = if right {
                    left + width - CAP[0] - inwards
                } else {
                    left + inwards
                };
                let y = if bottom {
                    TOP + HEIGHT - CAP[1] - across
                } else {
                    TOP + across
                };
                cap(art, [x, y], caps, right, bottom);
            }
        }

        // streaks sweep the panel from the left, come back, and sweep it once more behind the title, out through the right
        let bar = along(
            &[
                (0.307, 0.0, Curve, 0.0, 0.0),
                (0.557, 1.0, Line, 4.02, 0.0),
                key(0.585, 1.0),
                (0.635, 0.0, Hold, 0.0, 0.0),
                (0.735, 0.01, Curve, 7.98, 7.98),
                (0.761, 1.0, Curve, 21.12, 21.12),
                (0.781, 0.731, Curve, -3.66, -3.66),
                key(1.035, 0.0),
            ],
            t,
        );
        let from = if t < 0.707 { 0.0 } else { 1.0 }; // the side it is held by
        if bar > 0.0 {
            let at = [left + from * width * (1.0 - bar), TOP];
            art.image("glitch", at, [width * bar, HEIGHT], team.faded(0.75 * gone));
        }

        // the banner, and over it the title: first with pieces missing, small and then big, and at last whole, coming from the right
        const BANNER: f32 = 27.67;
        const PATTERN: f32 = 1.0; // when the pattern of the pieces starts
        let (detail_y, title_y) = (TOP + 122.0, TOP + 58.0);
        let tall = BANNER * along(&[key(0.501, 0.0), key(0.557, 1.0)], t);
        if tall > 0.0 {
            let tint = team.faded(0.75 * 0.25 * gone);
            art.image("banner", [left, detail_y - tall / 2.0], [width, tall], tint);
        }
        if (0.307..0.707).contains(&t) {
            let points = POINTS * if t < 0.507 { 1.0 } else { 1.5 };
            let at = [center, title_y];
            let tint = team.faded(gone);
            art.cut_letters(Face::Title, points, at, &o.title, tint, PATTERN + t);
        }
        if t >= 0.707 {
            let goes = along(
                &[
                    (0.707, 243.87, Curve, 0.0, -3220.26),
                    (0.857, 0.0, Hold, -381.78, 0.0),
                ],
                t,
            );
            let at = [center + goes, title_y];
            art.centered(Face::Title, POINTS, at, &o.title, white(0.9 * gone));
        }
        let words = along(&[(0.71, 0.0, Curve, 0.0, 1.14), key(0.861, 1.0)], t) * gone;
        if words > 0.0 {
            let goes = along(&[key(0.71, 235.91), key(0.861, 0.0)], t);
            let at = [center + goes, detail_y];
            let tint = white(0.75 * words);
            art.centered_with(Face::Medium, 10.0, at, &o.detail, tint, NONE, 2.67);
        }
    }

    /// `progress`: from 0 to 1, or none while it can be done and is not.
    pub fn draw_defuse(&mut self, key: i32, progress: Option<f32>) {
        const TOP: f32 = 664.0;
        const POINTS: f32 = 12.0;
        const SIDE: f32 = 10.0;
        const HEIGHT: f32 = 48.0;
        const ICON: f32 = 64.0;
        const GAP: f32 = 8.0;
        let art = &mut self.art;
        let (center, middle) = (art.width() / 2.0, TOP + HEIGHT / 2.0);
        let wide = |art: &HudArt, t| art.measure(Face::Medium, POINTS, t, 0.0)[0] + 2.0 * SIDE;
        let panel = |art: &mut HudArt, width: f32| {
            let at = [center - width / 2.0, TOP];
            art.blur(at, [width, HEIGHT], 8.0, 1.0);
            art.rect(at, [width, HEIGHT], white(0.2));
            for y in [TOP, TOP + HEIGHT - 1.0] {
                art.rect([at[0], y], [width, 1.0], white(0.5));
                for x in [at[0], at[0] + width - 6.0] {
                    art.rect([x, y], [6.0, 1.0], PLAIN);
                }
            }
            at[0]
        };
        let Some(progress) = progress else {
            let (hold, to) = (wide(art, "HOLD"), wide(art, "TO DEFUSE"));
            let icon = key_icon::width(art, key);
            let x = panel(art, hold + icon + to);
            let at = [x + hold / 2.0, middle];
            art.centered(Face::Medium, POINTS, at, "HOLD", PLAIN);
            let at = [x + hold, middle - key_icon::HEIGHT / 2.0];
            key_icon::draw(art, key, at, 1.0);
            let at = [x + hold + icon + to / 2.0, middle];
            art.centered(Face::Medium, POINTS, at, "TO DEFUSE", PLAIN);
            let g = art.find("spike");
            let at = [center - ICON / 2.0, TOP + HEIGHT + GAP];
            art.picture(g.as_ref(), at, [ICON, ICON], PLAIN, (false, true));
            return;
        };
        let width = wide(art, "DEFUSING");
        panel(art, width);
        art.centered(Face::Medium, POINTS, [center, middle], "DEFUSING", PLAIN);
        const BAR: At = [256.0, 20.0];
        const TICK: At = [2.0, 20.0];
        const FRAME: f32 = 6.0;
        let at = [center - BAR[0] / 2.0, TOP + HEIGHT + GAP + FRAME];
        let (out, size) = ([at[0], at[1] - FRAME], [BAR[0], BAR[1] + 2.0 * FRAME]);
        art.blur(out, size, 8.0, 1.0);
        art.rect(out, size, white(0.2471));
        art.rect(at, BAR, color(0.0, 0.0, 0.0, 0.55));
        let done = [BAR[0] * progress.clamp(0.0, 1.0), BAR[1]];
        art.rect(at, done, full(0.8308, 0.855, 0.4452));
        // the half that is kept
        art.rect([center - TICK[0] / 2.0, at[1]], TICK, white(0.75));
    }
}
