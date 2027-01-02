//! The choice of a weapon while playing: a card for each, and at the right what the one under the mouse can do. It only changes the
//! weapon: the skins are in the menu.
use super::collection::{Said, gun_card, one_of};
use super::kit::{MenuKit, ROUND, accent, bone, ink};
use crate::app::{App, is_current, loadout};
use crate::bots::pose::Region;
use crate::rounds::money::{self, Deal};
use crate::settings::keys::{Action, key_name};
use crate::text::digits;
use crate::ui::game::art::{Face, HudSound};
use crate::ui::game::round::{coin, with_gap};
use crate::ui::game::shapes::{RED, SKY};
use crate::ui::list::At;
use crate::weapons::skins::skin_file;
use crate::weapons::stats::{Shot, Stability, WeaponStats, curve_value, find_weapon, weapons_of};

const GAP: f32 = 12.0;
const DETAILS: f32 = 400.0;
/// Between the cards and the numbers.
const APART: f32 = 28.0;
const TITLE: f32 = 78.0;
/// Meters per second, with the knife.
const RUN: f32 = 6.75;
/// From what is carried at the side to what takes both hands.
const KINDS: [&str; 6] = [
    "Sidearms",
    "SMGs",
    "Shotguns",
    "Rifles",
    "Sniper Rifles",
    "Machine Guns",
];

fn spread_of(s: &Stability) -> f32 {
    if s.exists {
        curve_value(&s.error, 0.0)
    } else {
        0.0
    }
}

/// A number of a weapon. The bar compares it with all the others; in some of them, less is better.
struct Fact {
    name: &'static str,
    unit: &'static str,
    of: fn(&WeaponStats) -> f32,
    less_is_better: bool,
    value: String,
}

fn facts_of(n: &WeaponStats) -> [Fact; 6] {
    let hip = spread_of(&n.released);
    let a = &n.released.a_error;
    let sight = if n.zoom.is_empty() {
        0.0
    } else {
        (hip * a.sight[0] + a.sight_sum[0]).max(0.0)
    };
    let fact = |name, unit, of, less_is_better, value| Fact {
        name,
        unit,
        of,
        less_is_better,
        value,
    };
    let (unit, spread) = if sight > 0.0 {
        let both = format!("{} / {}", digits(hip, 3), digits(sight, 3));
        ("° hip / aimed", both)
    } else {
        ("°", digits(hip, 3))
    };
    [
        fact(
            "Running",
            "m/s",
            |s| s.speed,
            false,
            digits(n.speed * RUN, 3),
        ),
        fact("Draw", "s", |s| s.equip, true, digits(n.equip, 3)),
        fact(
            "Reload",
            "s",
            |s| s.reload.duration,
            true,
            digits(n.reload.duration, 3),
        ),
        fact(
            "Magazine",
            "rounds",
            |s| s.magazine as f32,
            false,
            n.magazine.to_string(),
        ),
        fact(
            "Fire rate",
            "a second",
            |s| s.shot.fire_rate,
            false,
            digits(n.shot.fire_rate, 4),
        ),
        fact("First shot", unit, |s| spread_of(&s.released), true, spread),
    ]
}

impl App {
    fn buy(&mut self, name: &str) {
        if self.request.reading {
            return;
        }
        if self.rounds().is_some() {
            return self.buy_for_round(name);
        }
        let color = self.worn(name);
        let skin = self.find_skin(name, &color);
        let data = &self.options.data;
        let already = is_current(&self.weapon_file(name), loadout::WEAPON);
        let wears = skin.is_some_and(|k| is_current(&skin_file(data, &k), loadout::SKIN));
        self.weapon.refill(name);
        self.born.remove(name);
        self.use_weapon(name, if wears { &color } else { "" }, true);
        if already {
            self.ui.shop_open = false;
        } else {
            self.menus.bought = name.into();
        }
    }

    pub(super) fn draw_shop(&mut self, kit: &mut MenuKit) {
        // it had to be read from the game: closes when it is in the hand
        if !self.menus.bought.is_empty()
            && !self.request.reading
            && self.wanted_weapon == std::mem::take(&mut self.menus.bought)
        {
            self.ui.shop_open = false;
            return;
        }
        let all = [kit.width(), 1080.0];
        kit.begin("buy", 0.0);
        kit.art.blur([0.0; 2], all, 6.0, 1.0);
        kit.art.rect([0.0; 2], all, ink(0.72));
        kit.body("buy", true, 0.0, false);

        let guns: Vec<_> = KINDS.iter().flat_map(|k| weapons_of(k)).collect();
        // with money, there are two shields after the weapons
        let purse = self.rounds().map(|d| d.purse.clone());
        let cells = guns.len() + if purse.is_some() { 2 } else { 0 };
        let columns = if cells > 12 { 4 } else { 3 };
        let rows = cells.div_ceil(columns) as f32;
        let room = (all[0] - 120.0).min(1500.0) - DETAILS - APART;
        let wide = (room - GAP * (columns - 1) as f32) / columns as f32;
        let tall = ((880.0 - TITLE - GAP * (rows - 1.0)) / rows).min(wide * 0.62);
        let high = (rows * (tall + GAP) - GAP).max(620.0);
        let left = kit.center() - (room + APART + DETAILS) / 2.0;
        let top = 540.0 - (high - TITLE) / 2.0;
        let middle = top - TITLE + 24.0;
        (kit.art).line(Face::Title, 27.0, left, middle, "Weapons", bone(1.0));
        if let Some(p) = &purse {
            let x = left + kit.text_wide(Face::Title, 27.0, "Weapons") + 34.0;
            coin(&mut kit.art, [x + 10.0, middle], 11.0, accent(1.0));
            (kit.art).line(
                Face::Bold,
                21.0,
                x + 30.0,
                middle,
                &with_gap(p.money),
                bone(1.0),
            );
        }
        let right = left + room + APART + DETAILS;
        if self.request.reading {
            let t = format!("Reading {}…", self.request.weapon);
            (kit.art).line_to(Face::Medium, 11.0, right, middle, &t, bone(0.8));
        } else {
            let t = format!("{} closes it", key_name(self.key_of(Action::Shop)));
            (kit.art).line_to(Face::Medium, 11.0, right, middle, &t, bone(0.55));
        }

        let mut viewed = self.wanted_weapon.clone();
        let mut bought = None;
        for (k, w) in guns.iter().enumerate() {
            let at = [
                left + (wide + GAP) * (k % columns) as f32,
                top + (tall + GAP) * (k / columns) as f32,
            ];
            let (hover, press) = (HudSound::ShopHover, HudSound::ShopBuy);
            let size = [wide, tall];
            if kit.zone_with(w.name, at, size, Some(hover), Some(press)) {
                bought = Some(w.name);
            }
            if kit.over() {
                viewed = w.name.into();
            }
            let worn = self.worn(w.name);
            let picture = self.picture_of(kit, w.name, &worn);
            let said = Said {
                name: w.name,
                about: one_of(w.category),
            };
            let chosen = match &purse {
                Some(p) => p.kit.weapons.iter().any(|n| n == w.name),
                None => self.wanted_weapon == w.name,
            };
            gun_card(kit, (at, size), picture.as_ref(), &said, chosen);
            if let Some(p) = &purse {
                price_tag(kit, at, size, w.price, p.deal(w.name));
            }
        }
        let mut shield = None;
        if let Some(p) = &purse {
            let both = [("Light shield", money::LIGHT), ("Full shield", money::FULL)];
            for (k, (name, which)) in both.into_iter().enumerate() {
                let k = guns.len() + k;
                let at = [
                    left + (wide + GAP) * (k % columns) as f32,
                    top + (tall + GAP) * (k / columns) as f32,
                ];
                let (hover, press) = (HudSound::ShopHover, HudSound::ShopBuy);
                let size = [wide, tall];
                if kit.zone_with(name, at, size, Some(hover), Some(press)) {
                    shield = Some(which);
                }
                let about = format!("{} points", which.0);
                let said = Said {
                    name,
                    about: &about,
                };
                gun_card(kit, (at, size), None, &said, p.kit.shield == which.0);
                let c = [at[0] + wide / 2.0, at[1] + tall * 0.34];
                let r = tall * 0.17;
                (kit.art).arc(c, r, (0.0, 360.0), bone(0.14), r * 0.3);
                let part = 360.0 * which.0 / money::FULL.0;
                (kit.art).arc(c, r, (-90.0, part - 90.0), SKY, r * 0.3);
                price_tag(kit, at, size, which.1, p.shield_deal(which));
            }
        }
        if let Some(which) = shield {
            self.buy_shield(which);
        }
        if let Some(name) = bought {
            self.buy(name);
        }
        self.shop_stats(kit, &viewed, [left + room + APART, top], high);
        kit.end();
    }

    /// The numbers of the weapon under the mouse, or of the one in hand.
    fn shop_stats(&self, kit: &mut MenuKit, viewed: &str, at: At, high: f32) {
        const IN: f32 = 26.0;
        let Some(w) = find_weapon(viewed) else { return };
        let (left, right) = (at[0] + IN, at[0] + DETAILS - IN);
        kit.art.panel(at, [DETAILS, high], ROUND + 4.0, bone(0.055));
        let mut y = at[1] + 38.0;
        (kit.art).line(Face::Title, 19.0, left, y, viewed, bone(1.0));
        let Some(n) = self.stats.get(viewed) else {
            let t = if self.reads.stats.reading {
                "Reading the damage table."
            } else {
                "The damage table could not be read. See stats.log in the data folder."
            };
            kit.paragraph(
                Face::Regular,
                10.0,
                [left, y + 30.0],
                right - left,
                t,
                bone(0.7),
            );
            return;
        };
        y += 28.0;
        let fires = if n.automatic {
            "automatic"
        } else {
            "one by one"
        };
        let t = format!("{}, {fires}", one_of(w.category));
        (kit.art).line(Face::Regular, 10.0, left, y, &t, bone(0.55));
        y += 42.0;
        for f in &facts_of(n) {
            self.shop_fact(kit, f, n, [left, y], right - left);
            y += 46.0;
        }
        y = shop_damage(kit, &n.shot, [left, y + 2.0], right - left, "Damage");

        // the other way of firing it
        let (a, s) = (&n.alt, &n.shot);
        let alternates = a.exists
            && (a.pellets != s.pellets
                || a.range != s.range
                || a.damage.distance != s.damage.distance
                || a.damage.regions != s.damage.regions);
        if alternates {
            let title = match a.pellets {
                _ if n.alt_explodes => "Burst in the air",
                2.. => "All at once",
                _ => "Second way to fire",
            };
            shop_damage(kit, a, [left, y + 8.0], right - left, title);
        } else if !n.zoom.is_empty() && y + 30.0 < at[1] + high {
            let zooms = n.zoom.iter().map(|z| digits(z.magnification, 3) + "×");
            let zooms = zooms.collect::<Vec<_>>().join(" and ");
            y += 16.0;
            (kit.art).line(Face::Medium, 10.5, left, y, "Zoom when aiming", bone(0.6));
            (kit.art).line_to(Face::Bold, 11.0, right, y, &zooms, bone(1.0));
        }
    }

    /// A number with its bar, which compares it with all the others.
    fn shop_fact(&self, kit: &mut MenuKit, f: &Fact, n: &WeaponStats, p: At, wide: f32) {
        let right = p[0] + wide;
        (kit.art).line(Face::Medium, 10.5, p[0], p[1], f.name, bone(0.6));
        let unit = kit.text_wide(Face::Regular, 9.5, f.unit);
        (kit.art).line_to(Face::Regular, 9.5, right, p[1], f.unit, bone(0.45));
        let x = right - unit - 6.0;
        (kit.art).line_to(Face::Bold, 11.5, x, p[1], &f.value, bone(1.0));
        let known = self.stats.iter().filter(|s| find_weapon(s.0).is_some());
        let (least, most) = known
            .map(|s| (f.of)(s.1))
            .fold((1e9f32, -1e9f32), |(a, b), v| (a.min(v), b.max(v)));
        let mut part = if most > least {
            ((f.of)(n) - least) / (most - least)
        } else {
            1.0
        };
        if f.less_is_better {
            part = 1.0 - part;
        }
        let part = kit.glide(f.name, 0.06 + 0.94 * part, 14.0);
        let at = [p[0], p[1] + 15.0];
        (kit.art).meter(at, [wide, 6.0], part, bone(0.13), accent(1.0));
    }
}

/// In the upper corner of a card: what it costs, or that it goes back for the same money.
fn price_tag(kit: &mut MenuKit, at: At, size: At, price: i32, deal: Deal) {
    let (text, tint) = match deal {
        Deal::Has => return,
        Deal::Returned => ("Give back".to_string(), accent(1.0)),
        Deal::Missing(_) => (with_gap(price), RED),
        Deal::Bought if price == 0 => ("Free".into(), bone(0.8)),
        Deal::Bought => (with_gap(price), bone(1.0)),
    };
    let right = at[0] + size[0] - 18.0;
    (kit.art).line_to(Face::Bold, 13.0, right, at[1] + 24.0, &text, tint);
}

/// What a shot takes from the head, the body and the legs, with a column for each distance. Where it ends.
fn shop_damage(kit: &mut MenuKit, s: &Shot, at: At, wide: f32, title: &str) -> f32 {
    const FAR: f32 = 5000.0;
    const ROW: f32 = 27.0;
    let mut y = at[1] + 8.0;
    let mut title = title.to_string();
    if s.pellets > 1 {
        title += &format!(", {} times", s.pellets);
    }
    (kit.art).line(Face::Medium, 10.5, at[0], y, &title, bone(0.6));
    let steps = s.damage.steps();
    let most = s.range.min(FAR);
    let bands = steps.iter().take_while(|d| **d < most).count().min(3);
    let right = at[0] + wide;
    let each = 74.0;
    let x = |c: usize| right - each * (bands - 1 - c) as f32;
    y += ROW;
    for c in 0..bands {
        let end = steps.get(c + 1).copied().unwrap_or(FAR).min(most);
        let (near, far) = (digits(steps[c] / 100.0, 3), digits(end / 100.0, 3));
        let t = format!("{near}–{far} m");
        (kit.art).line_to(Face::Regular, 9.0, x(c), y, &t, bone(0.5));
    }
    for (name, region) in [
        ("Head", Region::Head),
        ("Body", Region::Body),
        ("Legs", Region::Leg),
    ] {
        y += ROW;
        (kit.art).line(Face::Regular, 10.5, at[0], y, name, bone(0.8));
        for (c, step) in steps.iter().enumerate().take(bands) {
            let t = format!("{:.0}", s.damage.at(step + 1.0, region as usize));
            (kit.art).line_to(Face::Bold, 11.5, x(c), y, &t, bone(1.0));
        }
    }
    y + ROW
}
