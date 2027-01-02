//! The abilities between the life and the ammo: Widget_Abilities, with one Widget_Ability_Standard for each.
use super::art::{Face, HudArt, HudColor, HudImage, PLAIN, color, full, white};
use super::{GameHud, key_icon};
use crate::settings::keys::{WHEEL_UP, key_name};
use crate::ui::list::At;

const CELL: f32 = 93.0;
const BETWEEN: f32 = 20.0;
/// Where the cells end.
const ENDS: f32 = 1077.0;
// centers, over the end
const ICON: f32 = 45.0;
const ICON_UP: f32 = 81.0;
const POINTS_UP: f32 = 51.0;
const CHARGES_UP: f32 = 37.0;
const KEY_UP: f32 = 17.0;
const KILLS_UP: f32 = 106.0;
const LINE_UP: f32 = 72.5;
const CHARGED: HudColor = full(0.1144, 0.855, 0.4793);
const EMPTY: HudColor = white(0.498);
const POINT: HudColor = full(0.3712, 0.9387, 0.7305);
const TIME: HudColor = full(0.016, 1.0, 0.5583);
const CHARGES: At = [96.0, 20.0];
/// What cannot be used.
const FAINT: f32 = 0.25;
const FLASH: f64 = 0.75;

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

/// What lights up, and when it did.
#[derive(Default)]
pub(super) struct Flashes {
    slots: [Flash; 4],
    kills: Option<i32>,
    kill_at: Option<f64>,
}

#[derive(Default)]
struct Flash {
    charges: i32,
    held: bool,
    front: Option<f64>,
    back: Option<f64>,
}

/// Widget_Ability_Element_InputPrompt: what each button does with what is in the hands. `at`: its top left corner.
fn prompt(art: &mut HudArt, does: &HudImage, key: i32, at: At) {
    const WIDE: f32 = 36.0;
    const HIGH: f32 = 90.0;
    const BACKING: f32 = 15.0;
    const CROWN: f32 = 21.0;
    const SMALL: f32 = 20.0;
    let [x, y] = at;
    let back = color(0.0, 0.0, 0.0, 0.25);
    art.rect(
        [x - WIDE * 0.075, y + BACKING],
        [WIDE * 1.15, HIGH - BACKING],
        back,
    );
    art.image("prompt_crown", [x, y - 0.5], [WIDE, CROWN], PLAIN);
    let size = [WIDE, HIGH - CROWN + 5.5];
    art.image("prompt_sides", [x, y + CROWN - 5.5], size, PLAIN);
    let to = [x + (WIDE - SMALL) / 2.0, y + 26.0];
    art.picture(Some(does), to, [SMALL, SMALL], PLAIN, (false, false));
    let to = [
        x + (WIDE - key_icon::width(art, key)) / 2.0,
        y + HIGH - 3.0 - key_icon::HEIGHT,
    ];
    key_icon::draw(art, key, to, 1.0);
}

fn centered(art: &mut HudArt, name: &str, x: f32, up: f32, size: At, tint: HudColor) {
    let at = [x - size[0] / 2.0, ENDS - up - size[1] / 2.0];
    art.image(name, at, size, tint);
}

impl GameHud {
    pub fn draw_abilities(&mut self, a: &Abilities) {
        let (art, now, f) = (&mut self.art, self.now, &mut self.abilities);
        let count = a.slots.len() as f32;
        let from = art.width() / 2.0 - (CELL * count + BETWEEN * (count - 1.0)) / 2.0;
        if f.kills.is_some() && a.kills > f.kills {
            f.kill_at = Some(now);
        }
        f.kills = a.kills;
        // never: far away
        let since = |at: Option<f64>| now - at.unwrap_or(-9.0);
        for (k, s) in a.slots.iter().enumerate() {
            let last = k + 1 == a.slots.len(); // the ultimate
            let left = from + (CELL + BETWEEN) * k as f32;
            let x = left + CELL / 2.0;
            let whole = if last { CELL } else { CELL + BETWEEN };
            // what is taken in the hands lights up from behind, and what is spent also sparks
            let lit = &mut f.slots[k];
            if s.charges < lit.charges {
                lit.front = Some(now);
                lit.back = Some(now);
            }
            if s.held && !lit.held {
                lit.back = Some(now);
            }
            lit.charges = s.charges;
            lit.held = s.held;
            let place = ([left, 913.44], [whole, 145.56]);
            let tint = full(0.077, 0.3125, 0.2287);
            let part = (since(lit.back) / FLASH) as f32;
            art.flipbook("ability_back", place, tint, (6, 2), part);
            if !last {
                let x = left + CELL + BETWEEN / 2.0;
                centered(art, "ability_split", x, LINE_UP, [BETWEEN, 1.0], PLAIN);
            }
            let icon = format!("ability:{}:{k}", a.agent);
            let tint = white(if s.ready { 1.0 } else { FAINT });
            centered(art, &icon, x, ICON_UP, [ICON, ICON], tint);
            if s.wait > 0.0 {
                let at = [x, ENDS - ICON_UP];
                let left = s.wait.ceil().to_string();
                art.centered(Face::Bold, 20.0, at, &left, PLAIN);
            }
            centered(art, "charge_base", x, CHARGES_UP, CHARGES, PLAIN);
            if last {
                const STEP: f32 = 8.0;
                const HALF: f32 = 4.243;
                for p in 0..a.points_most {
                    let x = x + (p as f32 - (a.points_most - 1) as f32 / 2.0) * STEP;
                    let tint = if p < a.points { POINT } else { EMPTY };
                    art.diamond([x, ENDS - POINTS_UP], HALF, tint, true);
                }
            }
            // the pieces of the same drawing, one for each charge
            let charged = if last && s.ready { s.most } else { s.charges };
            for c in 1..=s.most {
                let name = format!("charge:{}_{c}", s.most);
                let tint = if c <= charged { CHARGED } else { EMPTY };
                centered(art, &name, x, CHARGES_UP, CHARGES, tint);
            }
            if matches!(s.key, 1 | 2 | 4) || s.key >= WHEEL_UP {
                let half = key_icon::HEIGHT / 2.0;
                key_icon::draw(art, s.key, [x - half, ENDS - KEY_UP - half], 1.0);
            } else {
                let at = [x, ENDS - KEY_UP];
                art.centered(Face::Regular, 10.0, at, &key_name(s.key), PLAIN);
            }
            let place = ([left - 3.5, 953.37], [whole + 9.0, 102.63]);
            let tint = full(0.1333, 0.5412, 0.3961);
            let part = (since(f.slots[k].front) / FLASH) as f32;
            art.flipbook("ability_front", place, tint, (4, 4), part);
            if s.held {
                const TOP: f32 = 855.0;
                let does = |n| art.find(&format!("prompt:{}:{k}:{n}", a.agent));
                if let (Some(first), Some(second)) = (does(0), does(1)) {
                    for (n, does) in [first, second].iter().enumerate() {
                        let at = [x + (n as f32 - 1.0) * 36.0, TOP];
                        prompt(art, does, a.uses[n], at);
                    }
                    art.image("prompt_base", [x - 30.0, TOP + 90.0], [60.0, 12.0], PLAIN);
                }
            }
            let Some(kills) = a.kills.filter(|_| k == 2) else {
                continue;
            };
            const CIRCLE: f32 = 12.0;
            const APART: f32 = 15.6;
            for q in 0..a.kills_needed {
                let t = since(f.kill_at) as f32;
                let grown = if q == kills - 1 && t < 0.5 {
                    1.0 + 0.2 * (t / 0.5 * std::f32::consts::PI).sin()
                } else {
                    1.0
                };
                let x = x + (q as f32 - (a.kills_needed - 1) as f32 / 2.0) * APART;
                let tint = white(if q < kills { 0.8 } else { 0.25 });
                centered(art, "ability_kill", x, KILLS_UP, [CIRCLE * grown; 2], tint);
            }
        }
        let Some(part) = a.left else { return };
        const WIDE: f32 = 250.0;
        const HIGH: f32 = 25.0;
        const INSIDE: f32 = 7.0;
        let [x, y] = [art.width() / 2.0 - WIDE / 2.0, 820.0];
        art.rect([x, y], [WIDE, HIGH], color(0.1128, 0.1128, 0.1128, 0.25));
        for y in [y, y + HIGH - 1.0] {
            art.rect([x, y], [WIDE, 1.0], PLAIN);
        }
        for x in [x, x + WIDE - 1.0] {
            art.rect([x, y], [1.0, HIGH], PLAIN);
        }
        let (at, size) = (
            [x + INSIDE, y + INSIDE],
            [WIDE - 2.0 * INSIDE, HIGH - 2.0 * INSIDE],
        );
        art.rect(at, size, white(0.2));
        art.rect(at, [size[0] * part, size[1]], TIME);
        let at = [x + WIDE / 2.0, y + HIGH + 10.0];
        art.centered(
            Face::Regular,
            8.0,
            at,
            "[ PRESS AGAIN TO DASH ]",
            white(0.5),
        );
    }
}
