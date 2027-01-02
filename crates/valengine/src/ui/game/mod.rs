//! The display of the game over the image: life, shield, ammo, inventory, list of kills, and where the damage and the danger come from.
//! The places, sizes, colors and curves are those of the panels in /Game/UI/InGame/HUD, on a screen of 1080 lines.
pub mod abilities;
pub mod art;
pub mod chat;
pub mod free_for_all;
pub mod key_icon;
pub mod round;
pub mod top;

use crate::math::{Vec3, remainder};
use crate::ui::list::At;
use art::{Face, HudArt, HudColor, HudImage, PLAIN, color, full, white};

const ALLY: HudColor = full(0.1333, 0.5412, 0.3961);
const ENEMY: HudColor = full(0.8745, 0.1059, 0.0941);
const MINE: HudColor = full(0.7991, 0.8388, 0.1845);
const BLOOD: HudColor = color(0.5765, 0.0431, 0.0, 0.5);
const LOW_BACK: HudColor = color(0.8796, 0.1046, 0.0931, 0.498);
const SHADE: HudColor = color(0.0, 0.0, 0.0, 0.5);
const NUMBER_EDGE: HudColor = white(0.15);
const NAME_EDGE: HudColor = color(0.0, 0.0, 0.0, 0.1);
const FILL: HudColor = color(0.0024, 0.191, 0.15, 0.67);
const STROKE: HudColor = full(0.016, 1.0, 0.5583);
const REFILL: HudColor = ALLY;
/// Where the panel of the life and the ammo ends.
const BOTTOM: f32 = 1055.0;
const NUMBER_SPACING: f32 = -2.5;
const ROW_HEIGHT: f32 = 34.0;
const ROW_STEP: f32 = 39.0;
const ROW_LIFE: f32 = 5.0;
const ROW_LEAVES: f32 = 0.495;
/// Seconds after the last shot; ours: in the game the mark comes from the server.
const DANGER_STAYS: f32 = 1.0;
/// Life under which it is about to end.
pub const WEAK: f32 = 35.0;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Time and value, in straight lines.
fn along(keys: &[(f32, f32)], t: f32) -> f32 {
    let mut before = keys[0];
    if t <= before.0 {
        return before.1;
    }
    for k in keys {
        if t < k.0 {
            return mix(before.1, k.1, (t - before.0) / (k.0 - before.0).max(1e-5));
        }
        before = *k;
    }
    before.1
}

/// The number loses its green and blue and gets them back, twice a second.
fn blinking(t: f32) -> HudColor {
    let v = along(&[(0.0, 1.0), (0.25, 0.4), (0.5, 1.0)], t % 0.5);
    full(1.0, v, v)
}

/// The tenth kill and all after it are the same.
fn roman(n: i32) -> &'static str {
    [
        "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X",
    ][n.clamp(0, 10) as usize]
}

/// From -pi to pi, positive to the right of who looks ahead.
fn angle_to(from: Vec3, eye: Vec3, yaw: f32) -> f32 {
    let a = (from.y - eye.y).atan2(from.x - eye.x) - yaw;
    remainder(a, 2.0 * std::f32::consts::PI)
}

/// The icon of a weapon inside a box, never larger than it is.
fn fitted(g: Option<&HudImage>, w: f32, h: f32) -> At {
    let Some(g) = g else { return [0.0; 2] };
    let s = (w / g.w).min(h / g.h).min(1.0);
    [g.w * s, g.h * s]
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fighter {
    pub name: String,
    /// File of the agent.
    pub face: String,
    pub me: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Kill {
    pub killer: Fighter,
    pub victim: Fighter,
    pub weapon: String,
    pub head: bool,
    pub wall: bool,
    /// Kills of the killer, this one included.
    pub in_round: i32,
}

/// What the player has in one of the places of the inventory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub weapon: String,
    pub title: String,
    pub skin: String,
    pub key: String,
}

struct Mark {
    who: i32,
    from: Vec3,
    at: f64,
    last: f64,
}

struct Row {
    kill: Kill,
    at: f64,
}

pub struct GameHud {
    pub art: HudArt,
    now: f64,
    rows: Vec<Row>,
    hits: Vec<Mark>,
    dangers: Vec<Mark>,
    chat_scroll: f32,
    ultimate: top::Ultimate,
    ultimate_since: f64,
    abilities: abilities::Flashes,
    life_state: i32,
    life_since: f64,
    weak: f32,
    weak_at: f64,
    last_weapon: String,
    last_bullets: i32,
    ammo_low_since: Option<f64>,
    refilled_at: f64,
    hand_shown: i32,
    shown: [Item; 3],
    inventory_since: f64,
}

impl GameHud {
    pub fn new(art: HudArt) -> Self {
        Self {
            art,
            now: 0.0,
            rows: Vec::new(),
            hits: Vec::new(),
            dangers: Vec::new(),
            chat_scroll: 0.0,
            ultimate: top::Ultimate::None,
            ultimate_since: 0.0,
            abilities: Default::default(),
            life_state: 0,
            life_since: 0.0,
            weak: 0.0,
            weak_at: 0.0,
            last_weapon: String::new(),
            last_bullets: -1,
            ammo_low_since: None,
            refilled_at: -9.0,
            hand_shown: -1,
            shown: Default::default(),
            inventory_since: -9.0,
        }
    }

    /// Before the ones below.
    pub fn begin(&mut self, screen: At, now: f64) {
        self.art.begin(screen);
        self.now = now;
        self.rows
            .retain(|r| now - r.at <= f64::from(ROW_LIFE + ROW_LEAVES));
        self.hits.retain(|m| now - m.at <= 0.75);
        self.dangers
            .retain(|m| now - m.last <= f64::from(DANGER_STAYS + 0.25));
    }

    /// New match.
    pub fn clear(&mut self) {
        self.rows.clear();
        self.hits.clear();
        self.dangers.clear();
    }

    pub fn killed(&mut self, kill: Kill, now: f64) {
        self.rows.push(Row { kill, at: now });
    }

    pub fn hurt(&mut self, from: Vec3, now: f64) {
        self.hits.push(Mark {
            who: 0,
            from,
            at: now,
            last: now,
        });
    }

    /// `who`: the same one moves its mark instead of adding another.
    pub fn danger(&mut self, who: i32, from: Vec3, now: f64) {
        if let Some(m) = self.dangers.iter_mut().find(|m| m.who == who) {
            // already on the screen: it follows who shoots, without appearing again
            m.from = from;
            m.last = now;
            return;
        }
        self.dangers.push(Mark {
            who,
            from,
            at: now,
            last: now,
        });
    }

    /// HealthHUDElement_CharacterHUD and ArmorHUDElement_CharacterHUD_Standard.
    pub fn draw_life(&mut self, health: f32, armor: f32, full_armor: f32) {
        let art = &mut self.art;
        let center = art.width() / 2.0;
        let right = center - 255.0;
        art.image(
            "outline",
            [center - 422.0, BOTTOM - 56.0],
            [206.0, 56.0],
            PLAIN,
        );
        let state = if health >= 75.0 {
            0
        } else if health >= WEAK {
            1
        } else {
            2
        };
        if state != self.life_state {
            self.life_since = self.now;
        }
        self.life_state = state;
        let t = (self.now - self.life_since) as f32;
        let mut number = PLAIN;
        if state == 2 {
            let (at, size) = ([right - 192.0, BOTTOM - 91.0], [245.0, 91.0]);
            art.image("low", at, size, SHADE);
            let goes = along(&[(0.0, 1.0), (0.25, 0.5)], t);
            art.image("low", at, size, LOW_BACK.faded(goes));
            let back = full(0.013, 0.0168, 0.0212);
            art.image(
                "backing",
                [right - 171.0, BOTTOM - 53.0],
                [171.0, 53.0],
                back,
            );
            number = blinking(t);
        } else if state == 1 && t < 0.5 {
            number = blinking(t);
        }
        let text = (health.max(0.0).ceil() as i32).to_string();
        let size = art.measure(Face::Medium, 36.0, &text, NUMBER_SPACING);
        // right edge of the 70 units of the number
        let edge = right - 54.0;
        art.text_with(
            Face::Medium,
            36.0,
            [edge - 37.5 - size[0] / 2.0, BOTTOM - 1.5 - size[1]],
            &text,
            number,
            NUMBER_EDGE,
            0.5,
            NUMBER_SPACING,
        );

        let shield = [edge - 95.0, BOTTOM - 28.0]; // center
        let part = if full_armor > 0.0 {
            armor / full_armor
        } else {
            0.0
        };
        let alpha = if armor > 0.0 { 1.0 } else { 0.4 };
        let place = ([shield[0] - 19.0, shield[1] - 19.0], [38.0, 38.0]);
        art.shield(place, part.max(0.1), FILL, STROKE, alpha);
        if armor <= 0.0 {
            return; // only the outline of the shield
        }
        let points = (armor.ceil() as i32).to_string();
        let at = [shield[0] - 0.3, shield[1] - 0.5];
        art.centered_with(Face::Medium, 13.0, at, &points, PLAIN, NAME_EDGE, 0.0);
    }

    /// Of a rope at hand (DefaultUsableHUDComponent): 40 units over the bottom of UsablesHUDElement.
    pub fn draw_use_below(&mut self, key: i32, what: &str) {
        const POINTS: f32 = 12.0;
        const TOP: f32 = 820.0;
        const TALL: f32 = 40.0;
        const SIDES: f32 = 15.0;
        const BAR: f32 = 24.0;
        const TEXT: f32 = 10.0;
        const BACK: HudColor = color(0.0048, 0.0097, 0.0168, 0.4);
        const WORDS: HudColor = full(0.8388, 0.807, 0.7529);
        const FAINT: HudColor = color(0.8388, 0.807, 0.7529, 0.4);
        let art = &mut self.art;
        let words = art.measure(Face::Medium, POINTS, what, 0.0);
        let wide = 2.0 * SIDES + key_icon::HEIGHT + TEXT + words[0];
        let x = (art.width() - wide) / 2.0;
        art.rect([x, TOP], [wide, TALL], BACK);
        for at in [x, x + wide - 2.0] {
            art.rect([at, TOP + (TALL - BAR) / 2.0], [2.0, BAR], FAINT);
        }
        let down = TOP + (TALL - key_icon::HEIGHT) / 2.0;
        key_icon::boxed(art, key, [x + SIDES, down], 1.0);
        let right = x + SIDES + key_icon::HEIGHT + TEXT;
        let to = [right, TOP + (TALL - words[1]) / 2.0];
        art.text(Face::Medium, POINTS, to, what, WORDS);
    }

    /// Of what is at hand (Widget_InWorldUsable). It is written flat, larger than it will be seen, and then taken to its place.
    /// `place`: where a point of the panel, in units from its center, is on the screen.
    pub fn draw_use(&mut self, key: i32, what: &str, ready: bool, place: impl Fn(At) -> At) {
        const K: f32 = 3.0;
        const POINTS: f32 = 12.0;
        const TALL: f32 = 42.0;
        const TEXT: f32 = 10.0;
        const BACK: HudColor = color(0.0048, 0.0097, 0.0168, 0.4);
        const WORDS: HudColor = full(0.8388, 0.807, 0.7529);
        let art = &mut self.art;
        let before = if ready {
            21.0 + key_icon::HEIGHT + TEXT
        } else {
            15.0
        };
        let words = art.measure(Face::Medium, POINTS * K, what, 0.0);
        let wide = before + words[0] / K + if ready { TEXT } else { 10.0 };
        let from = [200.0, 200.0];
        let at = |x: f32, y: f32| [from[0] + x * K, from[1] + y * K];
        let drawn = art.drawn();
        art.smooth(from, [wide * K, TALL * K], BACK);
        let bar = [3.0 * K, 24.0 * K];
        art.smooth(at(0.0, (TALL - 24.0) / 2.0), bar, white(0.4));
        art.smooth(at(wide - 3.0, (TALL - 24.0) / 2.0), bar, white(0.4));
        if ready {
            key_icon::boxed(art, key, at(21.0, 5.0), K);
        }
        let to = at(before, (TALL - 1.0 - words[1] / K) / 2.0);
        art.text(Face::Medium, POINTS * K, to, what, WORDS);
        art.take(drawn, |p| {
            place([
                (p[0] - from[0]) / K - wide / 2.0,
                (p[1] - from[1]) / K - TALL / 2.0,
            ])
        });
    }

    /// AmmoHUDElement_CharacterHUD. `reserve` below 0: there is none.
    pub fn draw_ammo(
        &mut self,
        weapon: &str,
        bullets: i32,
        magazine: i32,
        reserve: i32,
        reloading: bool,
    ) {
        let (art, now) = (&mut self.art, self.now);
        let center = art.width() / 2.0;
        let line = BOTTOM - 53.0;
        let (at, size) = ([center + 216.0, BOTTOM - 56.0], [206.0, 56.0]);
        art.mirrored("outline", at, size, PLAIN, true);
        if weapon != self.last_weapon {
            // another magazine, not a refill
            self.last_weapon = weapon.into();
            self.last_bullets = -1;
            self.refilled_at = -9.0;
        }
        if self.last_bullets >= 0
            && bullets > self.last_bullets
            && !reloading
            && now - self.refilled_at > 0.5
        {
            self.refilled_at = now;
        }
        self.last_bullets = if reloading { -1 } else { bullets };
        let low = magazine > 0 && bullets as f32 / magazine as f32 <= 0.35;
        if !low {
            self.ammo_low_since = None;
        } else if self.ammo_low_since.is_none() {
            self.ammo_low_since = Some(now);
        }
        let (mut number, mut rest) = (PLAIN, PLAIN);
        if let Some(since) = self.ammo_low_since {
            let t = (now - since) as f32;
            let goes = along(&[(0.0, 0.0), (0.25, 1.0)], t);
            let (at, size) = ([center + 204.0, BOTTOM - 91.0], [245.0, 91.0]);
            art.mirrored("low", at, size, SHADE.faded(goes), true);
            art.mirrored("low", at, size, LOW_BACK.faded(goes), true);
            number = blinking(t);
            rest = full(1.0, 0.35, 0.35);
        }
        let t = (now - self.refilled_at) as f32;
        let (mut large, mut minor) = (1.0, 1.0);
        if t < 0.5 {
            let k = along(&[(0.0, 0.0), (0.075, 1.0), (0.5, 0.0)], t);
            number = full(
                mix(1.0, REFILL.r, k),
                mix(1.0, REFILL.g, k),
                mix(1.0, REFILL.b, k),
            );
            rest = number;
            large = along(&[(0.0, 1.0), (0.075, 2.0), (0.159, 1.0)], t);
            minor = along(&[(0.0, 1.0), (0.075, 1.4), (0.159, 1.0)], t);
        }
        let end = center + 369.0;
        let (loaded, kept) = (bullets.to_string(), reserve.to_string());
        let wide = art.measure(Face::Medium, 36.0, &loaded, NUMBER_SPACING)[0];
        let (at, big) = ([end - wide, line + 5.0], (Face::Medium, 36.0));
        grown(art, big, large, at, &loaded, number, NUMBER_SPACING);
        if reserve < 0 {
            return;
        }
        art.image("ammo", [end, line + 11.0], [24.0, 24.0], rest);
        let size = art.measure(Face::Regular, 16.0, &kept, -1.0);
        let at = [end + 25.0, line + (51.0 - size[1]) / 2.0];
        grown(art, (Face::Regular, 16.0), minor, at, &kept, rest, -1.0);
    }

    /// WBP_WeaponWheel_PC: comes up on every change of what is in hand or in the inventory, and fades. `items`: primary, secondary and
    /// knife.
    pub fn draw_inventory(&mut self, items: &[Item; 3], in_hand: i32) {
        let same = |(a, b): (&Item, &Item)| a.weapon == b.weapon && a.skin == b.skin;
        if in_hand != self.hand_shown || !items.iter().zip(&self.shown).all(same) {
            self.inventory_since = self.now;
            self.hand_shown = in_hand;
            self.shown = items.clone();
        }
        let art = &mut self.art;
        let t = (self.now - self.inventory_since) as f32;
        let alpha = along(&[(0.0, 1.0), (3.135, 1.0), (4.092, 0.0)], t);
        if alpha <= 0.0 {
            return;
        }
        // from top to bottom: knife, secondary and primary
        for (row, k) in [2usize, 1, 0].into_iter().enumerate() {
            let y = 910.0 - 3.0 * 84.0 + row as f32 * 84.0;
            let item = &items[k];
            if item.weapon.is_empty() {
                continue;
            }
            let held = k as i32 == in_hand;
            let push = if held {
                along(&[(0.0, 0.0), (0.05, -5.0), (0.1, 0.0)], t)
            } else {
                0.0
            };
            let (right, middle) = (art.width() + push, y + 42.0);
            let tint = white(if held { 1.0 } else { 0.298 } * alpha);
            art.image(
                "ornament",
                [right - 65.0, y + 2.0],
                [28.0, 80.0],
                white(alpha),
            );
            let dot = white(if held { 0.85 } else { 0.6 } * alpha);
            art.diamond([right - 57.25, middle], 4.0, dot, held);
            let key = art.measure(Face::Regular, 10.0, &item.key, 0.0);
            let at = [right - 35.0, middle - key[1] / 2.0];
            art.text(Face::Regular, 10.0, at, &item.key, tint);

            let icon = art.find(&format!("gun:{}", item.weapon));
            let size = fitted(icon.as_ref(), 185.0, 40.0);
            let title = art.measure(Face::Regular, 10.0, &item.title, 0.0);
            let skin = art.measure(Face::Light, 8.0, &item.skin, 0.0);
            let edge = right - 80.0;
            let top = middle - (size[1] + 2.0 + title[1] + skin[1]) / 2.0;
            art.picture(
                icon.as_ref(),
                [edge - size[0], top],
                size,
                tint,
                (false, false),
            );
            if !held {
                continue;
            }
            let name = white(0.75 * alpha);
            let y = top + size[1] + 2.0;
            art.text(Face::Regular, 10.0, [edge - title[0], y], &item.title, name);
            let at = [edge - skin[0], y + title[1]];
            art.text(Face::Light, 8.0, at, &item.skin, name);
        }
    }

    /// KillCalloutHUDElement and KillFeedRow.
    pub fn draw_kills(&mut self) {
        let (art, now) = (&mut self.art, self.now);
        let mut y = 96.0;
        let right = art.width() - 20.0;
        for r in &self.rows {
            let t = (now - r.at) as f32;
            let out = t - ROW_LIFE;
            let alpha = along(&[(0.0, 1.0), (0.098, 0.0)], out);
            let top = y + along(&[(0.0, 0.0), (0.098, -10.0)], out);
            y += ROW_STEP;
            if alpha <= 0.0 {
                continue;
            }
            let k = &r.kill;
            let killer = if k.killer.me { ALLY } else { ENEMY };
            let victim = if k.victim.me { ALLY } else { ENEMY };
            let arrow = right - fighter_width(art, k, false) - 8.0;
            let start = arrow - fighter_width(art, k, true);
            if k.in_round >= 3 {
                // lights up whole and settles into a flame
                let strength = 3.0 + 9.0 * (1.0 - t / 0.35).max(0.0);
                let place = ([start - 48.0, top + 3.0], [64.0, 42.0]);
                art.flames(place, killer, (now % 600.0) as f32, strength, alpha, true);
                let number = roman(k.in_round);
                let size = art.measure(Face::Regular, 10.0, number, 0.0);
                let at = [start - 5.5 - size[0], top + 26.0 - size[1] / 2.0];
                art.text(Face::Regular, 10.0, at, number, white(alpha));
            }
            draw_fighter(art, k, true, [start, top], alpha);
            art.rect([arrow, top], [8.0, ROW_HEIGHT], victim.faded(alpha));
            let point = [8.0, ROW_HEIGHT];
            art.image("feed_point", [arrow, top], point, killer.faded(alpha));
            draw_fighter(art, k, false, [right, top], alpha);
            // arrives as a full bar of the color of the killer
            let flash = along(&[(0.0, 1.0), (0.05, 1.0), (0.077, 0.0)], t);
            if flash > 0.0 {
                let bar = [375.0, ROW_HEIGHT];
                art.rect([right - 375.0, top], bar, killer.faded(flash));
            }
        }
    }

    /// The edges of FirstPersonHUD and DirectionalIndicator: from where the damage came.
    pub fn draw_damage(&mut self, eye: Vec3, yaw: f32) {
        let art = &mut self.art;
        // left, right and behind: the last hit of each one
        let mut side = [0.0f32; 3];
        for m in &self.hits {
            let t = (self.now - m.at) as f32;
            let degrees = angle_to(m.from, eye, yaw) * 180.0 / std::f32::consts::PI;
            if degrees.abs() >= 135.0 {
                side[2] = along(&[(0.0, 0.0), (0.01, 1.0), (0.5, 1.0), (0.75, 0.0)], t);
            } else if degrees.abs() >= 45.0 {
                side[usize::from(degrees > 0.0)] =
                    along(&[(0.0, 0.0), (0.01, 1.0), (0.5, 0.9), (0.75, 0.0)], t);
            }
        }
        edges(
            art,
            [side[0], side[1]].map(|s| BLOOD.faded(s)),
            BLOOD.faded(side[2]),
        );
        for m in &self.hits {
            let angle = angle_to(m.from, eye, yaw);
            art.around(
                "damage",
                300.0,
                [190.0, 48.0],
                angle,
                full(1.0, 0.0423, 0.0423),
            );
        }
    }

    /// The four edges the game keeps for all of the screen at once (FullBlur). When they show is ours: the game only warns next to
    /// the life. Once per frame.
    pub fn draw_weak(&mut self, weak: bool) {
        const FADES: f32 = 0.3;
        const STRENGTH: f32 = 0.55;
        let d = ((self.now - self.weak_at) as f32).clamp(0.0, 0.1) / FADES;
        self.weak_at = self.now;
        self.weak = (self.weak + if weak { d } else { -d }).clamp(0.0, 1.0);
        if self.weak <= 0.0 {
            return;
        }
        let tint = BLOOD.faded(STRENGTH * self.weak);
        let art = &mut self.art;
        edges(art, [tint; 2], tint);
        let end = art.find("hit_bottom");
        let at = [art.width() / 2.0 - 876.5, 0.0];
        art.picture(end.as_ref(), at, [1753.0, 284.0], tint, (true, true));
    }

    /// DirectionalIndicatorThreat: an enemy out of sight, smaller the farther it is. `fov`: how much of the world the screen shows
    /// sideways, in degrees.
    pub fn draw_danger(&mut self, eye: Vec3, yaw: f32, fov: f32) {
        for m in &self.dangers {
            let t = (self.now - m.at) as f32;
            let angle = angle_to(m.from, eye, yaw);
            if angle.abs() * 180.0 / std::f32::consts::PI < fov / 2.0 {
                continue;
            }
            let d = m.from - eye;
            let away = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
            let scale =
                along(&[(500.0, 1.0), (5000.0, 0.3)], away) * along(&[(0.0, 1.2), (0.5, 1.0)], t);
            let since = (self.now - m.last) as f32;
            let alpha = along(&[(3.0, 1.0), (3.5, 0.5)], t)
                * along(&[(DANGER_STAYS, 1.0), (DANGER_STAYS + 0.25, 0.0)], since);
            let size = [330.0 * scale, 65.0 * scale];
            self.art
                .around("threat", 270.0, size, angle, white(0.75 * alpha));
        }
    }
}

/// The left and the right edge of the screen, and the one below.
fn edges(art: &mut HudArt, [left, right]: [HudColor; 2], below: HudColor) {
    let side = art.find("hit_side");
    let wide = art.width();
    let size = [154.0, 1080.0];
    art.picture(side.as_ref(), [0.0, 0.0], size, left, (false, false));
    art.picture(
        side.as_ref(),
        [wide - 154.0, 0.0],
        size,
        right,
        (true, true),
    );
    let at = [wide / 2.0 - 876.5, 1080.0 - 200.94];
    art.image("hit_bottom", at, [1753.0, 199.0], below);
}

/// Words that grow from their middle.
fn grown(
    art: &mut HudArt,
    (face, points): (Face, f32),
    scale: f32,
    at: At,
    text: &str,
    color: HudColor,
    spacing: f32,
) {
    let a = art.measure(face, points, text, spacing);
    let b = art.measure(face, points * scale, text, spacing * scale);
    let at = [at[0] - (b[0] - a[0]) / 2.0, at[1] - (b[1] - a[1]) / 2.0];
    let (points, spacing) = (points * scale, spacing * scale);
    art.text_with(face, points, at, text, color, NUMBER_EDGE, 0.5, spacing);
}

fn fighter_width(art: &HudArt, k: &Kill, left: bool) -> f32 {
    let f = if left { &k.killer } else { &k.victim };
    let mut w = 68.0 + art.measure(Face::Medium, 12.0, &f.name, 0.0)[0].min(160.0) + 5.0;
    if !left {
        return w;
    }
    if let Some(gun) = art.find(&format!("kill:{}", k.weapon)) {
        w += (gun.w * 24.0 / gun.h).min(130.0) + 10.0;
    }
    w + if k.wall { 34.0 } else { 0.0 } + if k.head { 34.0 } else { 0.0 }
}

/// KillFeed_Participant: the killer from the left to the right, with the weapon; the victim the other way around, alone. `edge`: the
/// outer one.
fn draw_fighter(art: &mut HudArt, k: &Kill, left: bool, [edge, y]: At, alpha: f32) {
    const H: f32 = ROW_HEIGHT;
    let f = if left { &k.killer } else { &k.victim };
    let width = fighter_width(art, k, left);
    let team = if f.me { ALLY } else { ENEMY };
    let at = |x: f32, w: f32| if left { edge + x } else { edge - x - w };
    art.gradient([at(0.0, width), y], [width, H], team.faded(alpha), !left);
    let face = art.find(&format!("agent:{}", f.face));
    let back = if f.me { MINE } else { team };
    let place = ([at(0.0, 68.0), y], [68.0, H]);
    art.portrait(face.as_ref(), place, back, alpha, !left);
    let mut name = f.name.clone();
    while name.len() > 1 && art.measure(Face::Medium, 12.0, &name, 0.0)[0] > 160.0 {
        name.pop();
    }
    let size = art.measure(Face::Medium, 12.0, &name, 0.0);
    let to = [at(68.0, size[0]), y + (H - size[1]) / 2.0];
    let edges = NAME_EDGE.faded(alpha);
    art.text_with(Face::Medium, 12.0, to, &name, white(alpha), edges, 1.0, 0.0);
    if left {
        let icon = [24.0, 24.0];
        let mut x = 68.0 + size[0] + 5.0;
        if let Some(gun) = art.find(&format!("kill:{}", k.weapon)) {
            let w = (gun.w * 24.0 / gun.h).min(130.0);
            let h = w * gun.h / gun.w;
            let to = [edge + x + 5.0, y + (H - h) / 2.0];
            art.picture(Some(&gun), to, [w, h], white(alpha), (true, false));
            x += w + 10.0;
        }
        if k.wall {
            art.image("feed_wall", [edge + x + 5.0, y + 5.0], icon, white(alpha));
            x += 34.0;
        }
        if k.head {
            let to = [edge + x + 5.0, y + 5.0];
            art.mirrored("feed_head", to, icon, white(alpha), true);
        }
    }
    if f.me {
        let mine = MINE.faded(alpha);
        let line = [width, 2.0];
        art.mirrored("feed_line", [at(0.0, width), y], line, mine, !left);
        art.mirrored(
            "feed_line",
            [at(0.0, width), y + H - 2.0],
            line,
            mine,
            !left,
        );
        art.rect([at(0.0, 2.0), y], [2.0, H], mine);
        let to = [at(-23.0, 24.0), y + 5.0];
        art.mirrored("feed_me", to, [24.0, 24.0], mine, !left);
    }
}
