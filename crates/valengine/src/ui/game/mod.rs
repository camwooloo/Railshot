//! The display of the game over the image: life, shield, ammo, inventory, list of kills, and where the damage and the danger come from.
//! Its look is Railshot's own: round shapes in ink and bone, and orange for whoever plays. On a screen of 1080 lines.
pub mod abilities;
pub mod art;
pub mod chat;
pub mod free_for_all;
pub mod key_icon;
pub mod map;
pub mod round;
pub mod shapes;
pub mod top;

use crate::math::{Vec3, remainder};
use crate::ui::list::At;
use art::{Face, HudArt, HudColor, color};
use shapes::{BONE, GLASS, INK, MINT, ORANGE, RED, SKY, blend, bone, eased, ink};

const BLOOD: HudColor = color(0.5765, 0.0431, 0.0, 0.5);
/// How far everything stays from the edges of the screen, and where it ends.
const EDGE: f32 = 28.0;
const BOTTOM: f32 = 1052.0;
/// Of the card with the weapon.
const CARD: At = [300.0, 108.0];
const ROW_HEIGHT: f32 = 36.0;
const ROW_STEP: f32 = 42.0;
const ROW_LIFE: f32 = 5.0;
const ROW_LEAVES: f32 = 0.25;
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

/// From 1 to less and back, twice a second.
fn blinking(t: f32) -> f32 {
    along(&[(0.0, 1.0), (0.25, 0.35), (0.5, 1.0)], t % 0.5)
}

/// From -pi to pi, positive to the right of who looks ahead.
fn angle_to(from: Vec3, eye: Vec3, yaw: f32) -> f32 {
    let a = (from.y - eye.y).atan2(from.x - eye.x) - yaw;
    remainder(a, 2.0 * std::f32::consts::PI)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fighter {
    pub name: String,
    /// File of the agent.
    pub face: String,
    pub me: bool,
    /// 0 is that of whoever plays. None: each against all.
    pub side: Option<usize>,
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
    abilities: abilities::Flashes,
    life_shown: f32,
    life_last: f32,
    life_lost: f64,
    life_at: f64,
    map: Option<map::MapLook>,
    /// Since when the large one is there.
    map_open: Option<f64>,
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
            abilities: Default::default(),
            life_shown: 0.0,
            life_last: 0.0,
            life_lost: -9.0,
            life_at: 0.0,
            map: None,
            map_open: None,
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

    /// Of a rope at hand: the key and what it does, over the lower middle.
    pub fn draw_use_below(&mut self, key: i32, what: &str) {
        const POINTS: f32 = 13.0;
        const TOP: f32 = 820.0;
        const TALL: f32 = 44.0;
        let art = &mut self.art;
        let words = art.measure(Face::Medium, POINTS, what, 0.0)[0];
        let wide = key_icon::HEIGHT + words + 34.0;
        let x = (art.width() - wide) / 2.0;
        art.panel([x, TOP], [wide, TALL], TALL / 2.0, GLASS);
        key_icon::boxed(art, key, [x + 6.0, TOP + 6.0], 1.0);
        let from = x + 16.0 + key_icon::HEIGHT;
        art.line(Face::Medium, POINTS, from, TOP + TALL / 2.0, what, BONE);
    }

    /// Of what is at hand, in the world. It is written flat, larger than it will be seen, and then taken to its place.
    /// `place`: where a point of the panel, in units from its center, is on the screen.
    pub fn draw_use(&mut self, key: i32, what: &str, ready: bool, place: impl Fn(At) -> At) {
        const K: f32 = 3.0;
        const POINTS: f32 = 12.0;
        const TALL: f32 = 42.0;
        let art = &mut self.art;
        let before = if ready { 13.0 + key_icon::HEIGHT } else { 16.0 };
        let words = art.measure(Face::Medium, POINTS * K, what, 0.0);
        let wide = before + words[0] / K + 16.0;
        let from = [200.0, 200.0];
        let at = |x: f32, y: f32| [from[0] + x * K, from[1] + y * K];
        let drawn = art.drawn();
        art.soft_panel(from, [wide * K, TALL * K], TALL * K / 2.0, GLASS);
        if ready {
            key_icon::boxed(art, key, at(5.0, 5.0), K);
        }
        let to = at(before, (TALL - 1.0 - words[1] / K) / 2.0);
        art.text(Face::Medium, POINTS * K, to, what, BONE);
        art.take(drawn, |p| {
            place([
                (p[0] - from[0]) / K - wide / 2.0,
                (p[1] - from[1]) / K - TALL / 2.0,
            ])
        });
    }

    /// The card with the weapon. `reserve` below 0: there is none.
    pub fn draw_ammo(
        &mut self,
        weapon: &str,
        bullets: i32,
        magazine: i32,
        reserve: i32,
        reloading: bool,
    ) {
        let (art, now) = (&mut self.art, self.now);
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
        let low = magazine > 0 && bullets as f32 / magazine as f32 <= 0.3;
        if !low {
            self.ammo_low_since = None;
        } else if self.ammo_low_since.is_none() {
            self.ammo_low_since = Some(now);
        }
        let [x, y] = [art.width() - EDGE - CARD[0], BOTTOM - CARD[1]];
        art.panel([x, y], CARD, 24.0, GLASS);
        let mut number = BONE;
        if let Some(since) = self.ammo_low_since {
            number = blend(BONE, RED, blinking((now - since) as f32));
        }
        // bullets that came back
        let t = (now - self.refilled_at) as f32;
        let mut large = 1.0;
        if t < 0.5 {
            number = blend(number, MINT, 1.0 - t / 0.5);
            large = 1.0 + 0.22 * (1.0 - eased(t / 0.3));
        }
        art.gun(weapon, [x + 20.0, y + 16.0], [132.0, 40.0], 0.0, BONE);
        let name = art.cut(Face::Medium, 9.5, weapon, 130.0);
        art.line(Face::Medium, 9.5, x + 20.0, y + 70.0, &name, bone(0.6));
        let end = x + CARD[0] - 20.0;
        let kept = reserve.to_string();
        let beside = if reserve < 0 {
            0.0
        } else {
            art.line_to(Face::Medium, 15.0, end, y + 52.0, &kept, bone(0.6));
            art.measure(Face::Medium, 15.0, "000", 0.0)[0] + 10.0
        };
        let loaded = bullets.to_string();
        let wide = art.measure(Face::Title, 38.0, &loaded, 0.0)[0];
        let middle = [end - beside - wide / 2.0, y + 44.0];
        art.centered(Face::Title, 38.0 * large, middle, &loaded, number);
        // the magazine, each bullet for itself where there is room
        let (left, line, all) = (x + 20.0, y + CARD[1] - 20.0, CARD[0] - 40.0);
        if (1..=36).contains(&magazine) {
            let gap = if magazine > 20 { 2.5 } else { 4.0 };
            let each = (all + gap) / magazine as f32;
            for k in 0..magazine {
                let tint = if k < bullets { number } else { bone(0.16) };
                let at = [left + each * k as f32, line];
                art.panel(at, [each - gap, 7.0], 2.0, tint);
            }
        } else {
            let part = bullets as f32 / magazine.max(1) as f32;
            art.meter([left, line], [all, 7.0], part, bone(0.16), number);
        }
    }

    /// Comes up over the card on every change of what is in hand or in the inventory, and fades. `items`: primary, secondary and knife.
    pub fn draw_inventory(&mut self, items: &[Item; 3], in_hand: i32) {
        const TALL: f32 = 50.0;
        const WIDE: f32 = 236.0;
        let same = |(a, b): (&Item, &Item)| a.weapon == b.weapon && a.skin == b.skin;
        if in_hand != self.hand_shown || !items.iter().zip(&self.shown).all(same) {
            self.inventory_since = self.now;
            self.hand_shown = in_hand;
            self.shown = items.clone();
        }
        let art = &mut self.art;
        let t = (self.now - self.inventory_since) as f32;
        let alpha = along(&[(0.0, 1.0), (2.4, 1.0), (2.8, 0.0)], t);
        if alpha <= 0.0 {
            return;
        }
        let right = art.width() - EDGE;
        let mut y = BOTTOM - CARD[1] - 14.0;
        for (k, item) in items.iter().enumerate().rev() {
            if item.weapon.is_empty() {
                continue;
            }
            let held = k as i32 == in_hand;
            y -= TALL;
            let wide = if held {
                WIDE + 26.0 * eased(t / 0.14)
            } else {
                WIDE
            };
            let x = right - wide;
            let (back, front) = if held { (ORANGE, INK) } else { (GLASS, BONE) };
            art.panel([x, y], [wide, TALL], 18.0, back.faded(alpha));
            let middle = y + TALL / 2.0;
            let key = [x + 25.0, middle];
            art.disc(
                key,
                13.0,
                front.faded(if held { 1.0 } else { 0.14 } * alpha),
            );
            let on = if held { ORANGE } else { BONE };
            art.centered(Face::Bold, 11.0, key, &item.key, on.faded(alpha));
            let room = if held { 104.0 } else { 160.0 };
            let at = [right - 16.0 - room, y + 9.0];
            let tint = front.faded(if held { 1.0 } else { 0.7 } * alpha);
            art.gun(&item.weapon, at, [room, TALL - 18.0], 1.0, tint);
            if held {
                let most = wide - room - 72.0;
                let title = if item.skin.is_empty() {
                    &item.title
                } else {
                    &item.skin
                };
                let title = art.cut(Face::Bold, 11.0, title, most);
                art.line(Face::Bold, 11.0, x + 47.0, middle, &title, INK.faded(alpha));
            }
            y -= 8.0;
        }
    }

    /// Who got whom, in the upper right corner. Lines with whoever plays are orange, or red.
    pub fn draw_kills(&mut self) {
        const H: f32 = ROW_HEIGHT;
        let (art, now) = (&mut self.art, self.now);
        let right = art.width() - EDGE;
        let mut y = 48.0;
        for r in &self.rows {
            let t = (now - r.at) as f32;
            let out = eased((t - ROW_LIFE) / ROW_LEAVES);
            let comes = 1.0 - eased(t / 0.18);
            let alpha = (1.0 - out) * (1.0 - comes);
            let top = y;
            y += ROW_STEP * (1.0 - out);
            if alpha <= 0.0 {
                continue;
            }
            let k = &r.kill;
            let (back, front) = if k.killer.me {
                (ORANGE, INK)
            } else if k.victim.me {
                (RED, BONE)
            } else {
                (GLASS, BONE)
            };
            let names = [&k.killer, &k.victim].map(|f| art.cut(Face::Medium, 11.5, &f.name, 130.0));
            let wide = names
                .each_ref()
                .map(|n| art.measure(Face::Medium, 11.5, n, 0.0)[0]);
            let gun = art.gun_size(&k.weapon, [84.0, 20.0])[0];
            let marks = [(k.wall, "feed_wall"), (k.head, "feed_head")];
            let extra = marks.iter().filter(|m| m.0).count() as f32 * 25.0;
            let all = H + 6.0 + wide[0] + 12.0 + gun + extra + 12.0 + wide[1] + 6.0 + H;
            let x = right - all + 40.0 * comes;
            art.panel([x, top], [all, H], H / 2.0, back.faded(alpha));
            let middle = top + H / 2.0;
            let (tint, r) = (front.faded(alpha), H / 2.0 - 4.0);
            let dark = if k.killer.me { INK } else { ink(0.6) };
            art.face(&k.killer.face, [x + H / 2.0, middle], r, dark, alpha);
            let mut at = x + H + 6.0;
            let own = k.killer.me || k.victim.me;
            let of = |f: &Fighter| match f.side.filter(|_| !own) {
                Some(0) => MINT.faded(alpha),
                Some(_) => SKY.faded(alpha),
                None => tint,
            };
            art.line(Face::Medium, 11.5, at, middle, &names[0], of(&k.killer));
            at += wide[0] + 12.0;
            art.gun(&k.weapon, [at, top + 8.0], [84.0, 20.0], 0.0, tint);
            at += gun;
            for (_, name) in marks.iter().filter(|m| m.0) {
                art.mirrored(name, [at + 5.0, middle - 10.0], [20.0, 20.0], tint, true);
                at += 25.0;
            }
            art.line(
                Face::Medium,
                11.5,
                at + 12.0,
                middle,
                &names[1],
                of(&k.victim),
            );
            art.face(&k.victim.face, [x + all - H / 2.0, middle], r, dark, alpha);
            if k.in_round >= 3 {
                let text = format!("x{}", k.in_round);
                let c = [x - 22.0, middle];
                let tint = if k.killer.me { ORANGE } else { bone(0.85) };
                let grown = 1.0 + 0.6 * (1.0 - eased(t / 0.25));
                let edge = ink(0.8 * alpha);
                let points = 15.0 * grown;
                art.edged(Face::Title, points, c, &text, tint.faded(alpha), edge, 1.2);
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
            art.around("damage", 300.0, [190.0, 48.0], angle, RED);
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
                .around("threat", 270.0, size, angle, bone(0.75 * alpha));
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
