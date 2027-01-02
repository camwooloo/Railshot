//! The buy menu, with the sizes, the places and the colors of the one of the game: a column for each kind of weapon and, on the right,
//! the numbers of the one under the mouse. It only changes the weapon: the skins are in the Collection.
use super::kit::{MenuKit, cream, green, light};
use super::upper;
use crate::app::{App, is_current, loadout};
use crate::bots::pose::Region;
use crate::settings::keys::{Action, key_name};
use crate::text::digits;
use crate::ui::game::art::{Face, HudColor, HudSound, color};
use crate::ui::list::At;
use crate::weapons::skins::skin_file;
use crate::weapons::stats::{
    Shot, Stability, WeaponInfo, WeaponStats, curve_value, find_weapon, weapons_of,
};

const TOP_Y: f32 = 176.0;
const BOTTOM_Y: f32 = 850.0;
const DETAILS: f32 = 380.0;
const LOADOUT: f32 = 354.0;
const HEADER: f32 = 26.0;
const GAP: f32 = 5.0;
const BETWEEN: f32 = 10.0;
const AFTER_LOADOUT: f32 = 40.0;
/// Meters per second, with the knife.
const RUN: f32 = 6.75;
const TURNED: (bool, bool) = (true, false);

struct Column {
    wide: f32,
    after: f32,
    kinds: &'static [&'static str],
}
const COLUMNS: [Column; 4] = [
    Column {
        wide: 150.0,
        after: 30.0,
        kinds: &["Sidearms"],
    },
    Column {
        wide: 227.0,
        after: 5.0,
        kinds: &["SMGs", "Shotguns"],
    },
    Column {
        wide: 257.0,
        after: 5.0,
        kinds: &["Rifles"],
    },
    Column {
        wide: 231.0,
        after: 50.0,
        kinds: &["Sniper Rifles", "Machine Guns"],
    },
];

fn price_of(w: &WeaponInfo) -> String {
    match w.price {
        0 => "FREE".into(),
        p @ 1000.. => format!("\u{a4}{},{:03}", p / 1000, p % 1000),
        p => format!("\u{a4}{p}"),
    }
}

fn kind_of(w: &WeaponInfo) -> String {
    let c = upper(w.category);
    c.strip_suffix('S').map_or(c.clone(), Into::into)
}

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
        ("HIP/ADS", both)
    } else {
        ("DEG", digits(hip, 3))
    };
    [
        fact(
            "RUN SPEED",
            "M/SEC",
            |s| s.speed,
            false,
            digits(n.speed * RUN, 3),
        ),
        fact("EQUIP SPEED", "SEC", |s| s.equip, true, digits(n.equip, 3)),
        fact(
            "RELOAD SPEED",
            "SEC",
            |s| s.reload.duration,
            true,
            digits(n.reload.duration, 3),
        ),
        fact(
            "MAGAZINE",
            "RDS",
            |s| s.magazine as f32,
            false,
            n.magazine.to_string(),
        ),
        fact(
            "FIRE RATE",
            "RDS/SEC",
            |s| s.shot.fire_rate,
            false,
            digits(n.shot.fire_rate, 4),
        ),
        fact(
            "1ST SHOT SPREAD",
            unit,
            |s| spread_of(&s.released),
            true,
            spread,
        ),
    ]
}

/// Words one after the other. What they take is added to the place.
fn words(kit: &mut MenuKit, mut at: At, points: f32, all: [(&str, f32); 3]) {
    for (t, alpha) in all {
        (kit.art).text(Face::Bold, points, at, t, cream(alpha));
        at[0] += kit.text_wide(Face::Bold, points, t) + 7.0;
    }
}

fn right_text(kit: &mut MenuKit, face: Face, points: f32, [right, y]: At, t: &str, c: HudColor) {
    let x = right - kit.text_wide(face, points, t);
    kit.art.text(face, points, [x, y], t, c);
}

impl App {
    fn buy(&mut self, name: &str) {
        if self.request.reading {
            return;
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
        if !self.menus.bought.is_empty() && !self.request.reading {
            if self.wanted_weapon == std::mem::take(&mut self.menus.bought) {
                self.ui.shop_open = false;
                return;
            }
        }
        let all = [kit.width(), 1080.0];
        kit.begin("buy", 0.0);
        kit.art.blur([0.0; 2], all, 6.0, 1.0);
        kit.art.rect([0.0; 2], all, color(0.0, 0.0, 0.0, 0.75));
        kit.body("buy", true, 0.0, false);
        let corner = kit.art.find("shop_frame");
        for (right, low) in [(false, false), (true, false), (false, true), (true, true)] {
            let x = if right { all[0] - 420.0 } else { 0.0 };
            let y = if low { 1001.0 } else { 0.0 };
            let (at, size) = ([x, y], [420.0, 79.0]);
            (kit.art).picture(corner.as_ref(), at, size, light(0.5), (right, low));
        }

        let mut sum = DETAILS + COLUMNS.iter().map(|c| c.wide + c.after).sum::<f32>();
        let has_loadout = all[0] > sum + LOADOUT + AFTER_LOADOUT + 40.0;
        if has_loadout {
            sum += LOADOUT + AFTER_LOADOUT;
        }
        let mut x = kit.center() - sum / 2.0;
        if has_loadout {
            self.loadout_card(kit, [x, TOP_Y + HEADER]);
            x += LOADOUT + AFTER_LOADOUT;
        }
        let mut viewed = self.wanted_weapon.clone();
        for c in &COLUMNS {
            let tiles: Vec<_> = c.kinds.iter().flat_map(|k| weapons_of(k)).collect();
            let (n, kinds) = (tiles.len() as f32, c.kinds.len() as f32);
            let gaps = GAP * (n - kinds) + BETWEEN * (kinds - 1.0);
            let tall = (BOTTOM_Y - TOP_Y - HEADER * kinds - gaps) / n;
            let mut y = TOP_Y;
            let mut kind = "";
            for w in tiles {
                if kind != w.category {
                    if !kind.is_empty() {
                        y += BETWEEN - GAP;
                    }
                    kind = w.category;
                    let middle = [x + c.wide / 2.0, y + 9.0];
                    kit.middle(Face::Medium, 10.0, middle, &upper(kind), cream(1.0));
                    y += HEADER;
                }
                let bought = self.shop_tile(kit, w, [x, y], [c.wide, tall]);
                if kit.over() {
                    viewed = w.name.into();
                }
                if bought {
                    self.buy(w.name);
                }
                y += tall + GAP;
            }
            x += c.wide + c.after;
        }
        self.shop_stats(kit, &viewed, [x, TOP_Y + HEADER]);
        let c = kit.center();
        if self.request.reading {
            let t = format!("Reading {} from your VALORANT...", self.request.weapon);
            kit.middle(Face::Medium, 12.0, [c, 910.0], &t, cream(1.0));
        }
        let t = format!("{} OR ESC TO CLOSE", key_name(self.key_of(Action::Shop)));
        let none = color(0.0, 0.0, 0.0, 0.0);
        (kit.art).centered_with(Face::Medium, 10.0, [c, 1010.0], &t, cream(0.6), none, 1.0);
        kit.end();
    }

    /// One weapon: the price over the name, in the corner; the ones the player has are green. True when it was chosen.
    fn shop_tile(&mut self, kit: &mut MenuKit, w: &WeaponInfo, at: At, size: At) -> bool {
        let (hover, press) = (HudSound::ShopHover, HudSound::ShopBuy);
        let chosen = kit.zone_with(w.name, at, size, Some(hover), Some(press));
        let mine = self.loadout.iter().any(|l| l == w.name) || self.wanted_weapon == w.name;
        let (lit, held, right) = (kit.warm(), kit.held(), at[0] + size[0]);
        let (top, low) = if mine {
            (green(0.26 + 0.1 * lit), green(0.62 + 0.1 * lit))
        } else {
            (light(0.05 + 0.06 * lit), light(0.1 + 0.12 * lit))
        };
        kit.shaded(at, size, top, low);
        if held > 0.01 {
            kit.art.rect(at, size, light(0.15 * held));
        }
        let (edge, inner) = if mine {
            (green(1.0), green(0.9))
        } else {
            (cream(0.2 + 0.7 * lit), cream(0.9 * lit))
        };
        kit.border(at, size, edge);
        if mine || lit > 0.5 {
            kit.border(at.map(|v| v + 1.0), size.map(|v| v - 2.0), inner);
        }
        if let Some(gun) = kit.art.find(&format!("gun:{}", w.name)) {
            let k = (size[0] * 0.7 / gun.w).min(size[1] * 0.5 / gun.h)
                * (1.0 + 0.15 * lit - 0.06 * held);
            let (wide, tall) = (gun.w * k, gun.h * k);
            let p = [
                at[0] + (size[0] - wide) / 2.0,
                at[1] + size[1] * 0.4 - tall / 2.0,
            ];
            let c = light(0.85 + 0.15 * lit);
            (kit.art).picture(Some(&gun), p, [wide, tall], c, TURNED);
        }
        let price = if mine { "OWNED".into() } else { price_of(w) };
        let (x, y) = (right - 12.0, at[1] + size[1]);
        let name = upper(w.name);
        right_text(kit, Face::Medium, 11.0, [x, y - 24.0], &name, light(0.75));
        right_text(kit, Face::Bold, 11.0, [x, y - 41.0], &price, light(1.0));
        chosen
    }

    /// Who the player is and what is in the hands, as the game shows each one of the team.
    fn loadout_card(&mut self, kit: &mut MenuKit, at: At) {
        const TALL: f32 = 84.0;
        let size = [LOADOUT, TALL];
        kit.art.rect(at, size, light(0.1));
        kit.shaded(at, size, light(0.05), light(0.0));
        kit.art.rect(at, [LOADOUT, 1.0], cream(0.6));
        let low = [at[0], at[1] + TALL];
        kit.art.rect(low, [LOADOUT, 1.0], cream(0.3));
        let face = kit.art.find(&format!("face:{}", self.agent));
        (kit.art).cover(face.as_ref(), at, [TALL, TALL], light(1.0), 1.0);
        let mut x = at[0] + TALL + 14.0;
        let name = upper(self.agent_name());
        let gold = color(0.93, 0.8, 0.45, 1.0);
        (kit.art).text(Face::Medium, 12.0, [x, at[1] + 8.0], &name, gold);
        // the secondary one and then the primary
        for (k, room) in [(1, 72.0), (0, 150.0)] {
            if let Some(gun) = kit.art.find(&format!("gun:{}", self.loadout[k])) {
                let s = (room / gun.w).min(34.0 / gun.h);
                let p = [x, at[1] + 56.0 - gun.h * s / 2.0];
                let size = [gun.w * s, gun.h * s];
                (kit.art).picture(Some(&gun), p, size, light(0.9), TURNED);
            }
            x += room + 14.0;
        }
    }

    /// The numbers of the weapon under the mouse, or of the one in hand.
    fn shop_stats(&self, kit: &mut MenuKit, viewed: &str, at: At) {
        let Some(w) = find_weapon(viewed) else { return };
        let (left, right) = (at[0] + 15.0, at[0] + DETAILS);
        kit.art.rect(at, [DETAILS, 76.0], cream(0.15));
        kit.art.rect(at, [DETAILS, 1.0], cream(0.6));
        let title = [(&*upper(viewed), 1.0), ("|", 0.6), (&*kind_of(w), 0.6)];
        words(kit, [left, at[1] + 13.0], 13.0, title);
        let p = [left, at[1] + 43.0];
        (kit.art).text(Face::Medium, 12.0, p, "PRIMARY FIRE", cream(0.6));

        let Some(n) = self.stats.get(viewed) else {
            let t = if self.reads.stats.reading {
                "Reading the damage table from your VALORANT."
            } else {
                "The damage table could not be read. See stats.log in the data folder."
            };
            let p = [left, at[1] + 96.0];
            kit.paragraph(Face::Regular, 10.0, p, DETAILS - 30.0, t, cream(0.7));
            return;
        };
        let fires = if n.automatic { "Auto" } else { "Semi" };
        let from = right - 15.0 - kit.text_wide(Face::Regular, 11.0, fires);
        let p = [from, at[1] + 44.0];
        kit.art.text(Face::Regular, 11.0, p, fires, cream(0.8));
        let ammo = kit.art.find("ammo");
        let p = [from - 26.0, at[1] + 42.0];
        kit.fit(ammo.as_ref(), p, [20.0, 20.0], cream(1.0));

        const PITCH: f32 = 80.0;
        let mut y = at[1] + 81.0;
        let block = 3.0 * PITCH + 200.0;
        kit.shaded([at[0], y], [DETAILS, block], light(0.13), light(0.07));
        for (k, f) in facts_of(n).iter().enumerate() {
            let p = [
                at[0] + 20.0 + (k % 2) as f32 * 180.0,
                y + 30.0 + PITCH * (k / 2) as f32,
            ];
            self.shop_fact(kit, f, n, p);
        }
        y += 3.0 * PITCH + 14.0;
        shop_damage(kit, &n.shot, [at[0], y], "DAMAGE");
        y = at[1] + 81.0 + block + 5.0;

        // the other way of firing it
        let (a, s) = (&n.alt, &n.shot);
        let alternates = a.exists
            && (a.pellets != s.pellets
                || a.range != s.range
                || a.damage.distance != s.damage.distance
                || a.damage.regions != s.damage.regions);
        if n.zoom.is_empty() && !alternates {
            return;
        }
        let tall = if alternates { 222.0 } else { 126.0 };
        kit.art.rect([at[0], y], [DETAILS, tall], cream(0.1));
        let what = match alternates {
            true if a.pellets > 1 => "BURST",
            true => "SHOT",
            false => "AIM DOWN SIGHTS",
        };
        let title = [("ALT FIRE", 0.6), ("|", 0.6), (what, 1.0)];
        words(kit, [left, y + 12.0], 12.0, title);
        if alternates {
            let title = if n.alt_explodes {
                "AIR BURST"
            } else {
                "DAMAGE"
            };
            return shop_damage(kit, a, [at[0], y + 38.0], title);
        }
        let zooms = n.zoom.iter().map(|z| digits(z.magnification, 3) + "x");
        let part = |v: f32, whole: f32, unit: &str| {
            format!("{}% ({} {unit})", digits(v * 100.0, 3), digits(whole, 4))
        };
        let (rate, pace) = (n.zoom_fire_rate, n.zoom_speed);
        let entries = [
            ("ZOOM", zooms.collect::<Vec<_>>().join(" / ")),
            ("FIRE RATE", part(rate, n.shot.fire_rate * rate, "RDS/SEC")),
            ("MOVE SPEED", part(pace, n.speed * pace * RUN, "M/SEC")),
        ];
        for (k, (name, value)) in entries.iter().enumerate() {
            let down = y + 44.0 + 24.0 * k as f32;
            (kit.art).text(Face::Medium, 11.5, [left, down], name, cream(0.6));
            let p = [right - 15.0, down];
            right_text(kit, Face::Bold, 11.5, p, value, cream(1.0));
        }
    }

    fn shop_fact(&self, kit: &mut MenuKit, f: &Fact, n: &WeaponStats, p: At) {
        const SIZE: At = [160.0, 50.0];
        let [wide, tall] = SIZE;
        let half = p[0] + wide / 2.0;
        let over = [half, p[1] - 11.0];
        kit.middle(Face::Medium, 10.0, over, f.name, cream(0.6));
        kit.art.rect(p, SIZE, light(0.08));
        kit.border(p, SIZE, cream(0.3));
        let line = [p[0] + wide * 0.2, p[1]];
        kit.art.rect(line, [wide * 0.6, 1.0], cream(1.0));
        kit.art.diamond([half, p[1]], 3.0, cream(1.0), true);
        let v = kit.measure_text(Face::Medium, 16.0, &f.value);
        let u = kit.measure_text(Face::Regular, 9.0, f.unit);
        let start = p[0] + (wide - v[0] - 8.0 - u[0]) / 2.0;
        let at = [start, p[1] + 22.0 - v[1] / 2.0];
        (kit.art).text(Face::Medium, 16.0, at, &f.value, cream(1.0));
        let at = [start + v[0] + 8.0, p[1] + 23.0 - u[1] / 2.0];
        kit.art.text(Face::Regular, 9.0, at, f.unit, light(0.4));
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
        let at = [p[0] + 1.0, p[1] + tall - 6.0];
        kit.art.rect(at, [wide - 2.0, 5.0], cream(0.4));
        let part = kit.glide(f.name, 0.08 + 0.92 * part, 14.0);
        (kit.art).rect(at, [(wide - 2.0) * part, 5.0], green(1.0));
    }
}

/// What a shot takes from the head, the body and the legs, with a column for each distance.
fn shop_damage(kit: &mut MenuKit, s: &Shot, at: At, title: &str) {
    const FAR: f32 = 5000.0;
    let (x, middle) = (at[0] + 15.0, at[1] + 100.0);
    let mut title = title.to_string();
    if s.pellets > 1 {
        title += &format!(" x{}", s.pellets);
    }
    (kit.art).text(Face::Bold, 11.0, [x, at[1]], &title, cream(0.8));
    let doll = kit.art.find("shop_doll");
    let p = [x + 53.0, middle - 47.0];
    kit.fit(doll.as_ref(), p, [50.0, 95.0], cream(1.0));
    let ring = kit.art.find("shop_doll_ring");
    let (p, size) = ([x + 78.0, middle], [125.0; 2]);
    (kit.art).tilted(
        ring.as_ref(),
        p,
        size,
        -std::f32::consts::FRAC_PI_2,
        cream(0.6),
    );
    let steps = s.damage.steps();
    let most = s.range.min(FAR);
    let bands = steps.iter().take_while(|d| **d < most).count();
    let wide = if bands > 1 { 62.0 } else { 120.0 };
    let from = at[0] + DETAILS - 15.0 - wide * bands as f32;
    let rows = [
        (middle - 32.0, x + 88.0, Region::Head),
        (middle, x + 92.0, Region::Body),
        (middle + 32.0, x + 90.0, Region::Leg),
    ];
    for (y, start, _) in rows {
        let size = [from - 10.0 - start, 1.5];
        kit.art.rect([start, y], size, cream(0.4));
    }
    for c in 0..bands {
        let end = steps.get(c + 1).copied().unwrap_or(FAR).min(most);
        let left = from + wide * c as f32;
        let half = left + wide / 2.0;
        let (near, far) = (digits(steps[c] / 100.0, 3), digits(end / 100.0, 3));
        let (t, p) = (format!("{near}-{far}m"), [half, middle - 64.0]);
        kit.middle(Face::Regular, 9.0, p, &t, cream(0.7));
        let p = [left + 1.0, middle - 52.0];
        kit.art.rect(p, [wide - 2.0, 104.0], light(0.07));
        kit.art.rect(p, [wide - 2.0, 1.0], cream(0.6));
        for (y, _, region) in &rows {
            let t = format!("{:.0}", s.damage.at(steps[c] + 1.0, *region as usize));
            kit.middle(Face::Medium, 14.0, [half, *y], &t, cream(1.0));
        }
    }
}
