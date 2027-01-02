//! The abilities beside the card with the weapon: a round tile for each, and the ultimate as a ring that fills.
use super::art::{Face, HudArt};
use super::shapes::{BONE, GLASS, INK, MINT, ORANGE, blend, bone, eased};
use super::{BOTTOM, CARD, EDGE, GameHud, key_icon};
use crate::settings::keys::{WHEEL_UP, key_name};
use crate::ui::list::At;

const TILE: f32 = 66.0;
const GAP: f32 = 12.0;
const ICON: f32 = 38.0;
/// What is under the tiles: their keys.
const KEYS: f32 = 30.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    pub charges: i32,
    pub most: i32,
    pub ready: bool,
    pub held: bool,
    pub key: i32,
    /// Seconds until there is one again, or 0.
    pub wait: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Abilities {
    pub agent: String,
    /// The last one is the ultimate.
    pub slots: [Slot; 4],
    /// The keys of what is in the hands.
    pub uses: [i32; 2],
    pub points: i32,
    pub points_most: i32,
    /// Of the third one; none: it does not need any now.
    pub kills: Option<i32>,
    pub kills_needed: i32,
    /// Of the bar over them, from 0 to 1.
    pub left: Option<f32>,
}

/// When something happened to each.
#[derive(Default)]
pub(super) struct Flashes {
    slots: [Flash; 4],
}

#[derive(Default)]
struct Flash {
    charges: i32,
    spent: Option<f64>,
}

/// What both buttons do with what is in the hands, over its tile.
fn prompts(
    art: &mut HudArt,
    does: [&crate::ui::game::art::HudImage; 2],
    keys: [i32; 2],
    x: f32,
    y: f32,
) {
    const TALL: f32 = 38.0;
    const WIDE: f32 = 124.0;
    let at = [x - WIDE / 2.0, y - TALL];
    art.panel(at, [WIDE, TALL], TALL / 2.0, GLASS);
    for k in 0..2 {
        let left = at[0] + 7.0 + k as f32 * 57.0;
        key_icon::small(art, keys[k], [left + 13.0, y - TALL / 2.0], BONE);
        let to = [left + 28.0, y - TALL / 2.0 - 10.0];
        art.picture(Some(does[k]), to, [20.0, 20.0], BONE, (false, false));
    }
}

impl GameHud {
    pub fn draw_abilities(&mut self, a: &Abilities) {
        let (art, now, f) = (&mut self.art, self.now, &mut self.abilities);
        let count = a.slots.len() as f32;
        let from = art.width() - EDGE - CARD[0] - 18.0 - TILE * count - GAP * (count - 1.0);
        let top = BOTTOM - KEYS - TILE;
        for (k, s) in a.slots.iter().enumerate() {
            let last = k + 1 == a.slots.len(); // the ultimate
            let left = from + (TILE + GAP) * k as f32;
            let c = [left + TILE / 2.0, top + TILE / 2.0];
            let flash = &mut f.slots[k];
            if s.charges < flash.charges {
                flash.spent = Some(now);
            }
            flash.charges = s.charges;
            let spent = eased(((now - flash.spent.unwrap_or(-9.0)) / 0.5) as f32);
            let full = last && s.ready;
            // orange: in the hands, or an ultimate that waits for its key
            let (back, front) = match (s.held, full) {
                (true, _) => (ORANGE, INK),
                (_, true) => (blend(GLASS, ORANGE, 0.28), BONE),
                _ => (GLASS, if s.ready { BONE } else { bone(0.28) }),
            };
            let back = blend(ORANGE, back, spent);
            if last {
                let r = TILE / 2.0;
                art.disc(c, r, back);
                let part = if full {
                    1.0
                } else {
                    a.points as f32 / a.points_most.max(1) as f32
                };
                art.arc(c, r - 3.0, (0.0, 360.0), bone(0.14), 5.0);
                let tint = if s.held { INK } else { ORANGE };
                art.arc(c, r - 3.0, (-90.0, -90.0 + 360.0 * part), tint, 5.0);
            } else {
                art.panel([left, top], [TILE, TILE], 20.0, back);
            }
            let size = if last { ICON - 6.0 } else { ICON };
            let many = !last && s.most > 1;
            let down = if many { 4.0 } else { 0.0 };
            let at = [c[0] - size / 2.0, c[1] - size / 2.0 - down];
            let icon = format!("ability:{}:{k}", a.agent);
            let tint = if s.wait > 0.0 { bone(0.14) } else { front };
            art.image(&icon, at, [size, size], tint);
            if s.wait > 0.0 {
                let left = s.wait.ceil().to_string();
                art.centered(Face::Title, 20.0, c, &left, BONE);
            }
            if many {
                for q in 0..s.most {
                    let x = c[0] + (q as f32 - (s.most - 1) as f32 / 2.0) * 11.0;
                    let tint = if q < s.charges { front } else { bone(0.2) };
                    art.disc([x, top + TILE - 10.0], 3.2, tint);
                }
            }
            let key = [c[0], BOTTOM - 11.0];
            if matches!(s.key, 1 | 2 | 4) || s.key >= WHEEL_UP {
                key_icon::small(art, s.key, key, BONE);
            } else {
                let tint = if s.ready { bone(0.9) } else { bone(0.45) };
                let name = key_name(s.key).to_ascii_uppercase();
                let wide = art.measure(Face::Bold, 10.0, &name, 0.0)[0].max(8.0) + 14.0;
                art.panel(
                    [key[0] - wide / 2.0, key[1] - 11.0],
                    [wide, 22.0],
                    8.0,
                    GLASS,
                );
                art.centered(Face::Bold, 10.0, key, &name, tint);
            }
            if s.held {
                let does = |n| art.find(&format!("prompt:{}:{k}:{n}", a.agent));
                if let (Some(first), Some(second)) = (does(0), does(1)) {
                    prompts(art, [&first, &second], a.uses, c[0], top - 10.0);
                }
            }
            if let Some(kills) = a.kills.filter(|_| k == 2) {
                for q in 0..a.kills_needed {
                    let x = c[0] + (q as f32 - (a.kills_needed - 1) as f32 / 2.0) * 15.0;
                    art.disc([x, top - 12.0], 5.5, GLASS);
                    let tint = if q < kills { ORANGE } else { bone(0.25) };
                    art.disc([x, top - 12.0], 3.8, tint);
                }
            }
        }
        let Some(part) = a.left else { return };
        const WIDE: f32 = 250.0;
        let at: At = [art.width() / 2.0 - WIDE / 2.0, 826.0];
        art.panel([at[0] - 6.0, at[1] - 6.0], [WIDE + 12.0, 22.0], 11.0, GLASS);
        art.meter(at, [WIDE, 10.0], part, bone(0.16), MINT);
        let at = [art.width() / 2.0, at[1] + 30.0];
        let edge = super::shapes::ink(0.8);
        art.edged(
            Face::Medium,
            11.0,
            at,
            "Press again to dash",
            BONE,
            edge,
            1.2,
        );
    }
}
