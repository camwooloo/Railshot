//! What the editor of drills shows: the marks on the floor of the map and, over them, the panels, in the look of the HUD of the game.
use super::{Drag, DrillEditor, LEFT, RIGHT, RING};
use crate::bots::BotGun;
use crate::math::{Vec3, length, up, vec3};
use crate::render::renderer::{Camera, camera_matrix};
use crate::settings::keys::WHEEL_UP;
use crate::spike::Spike;
use crate::ui::game::GameHud;
use crate::ui::game::art::{Face, HudArt, HudColor, NONE, PLAIN, color, full};
use crate::ui::game::key_icon;
use crate::ui::list::{At, Color, List};

const TURN: f32 = 6.283_185_5;
/// Half of what a bot sees ahead.
const VIEW: f32 = 0.96;
// the colors of the game: enemy, ally, the player on the lists, text, the letters of a key, and the glass of the panels
const ENEMY: HudColor = full(0.8745, 0.1059, 0.0941);
const ALLY: HudColor = full(0.1333, 0.5412, 0.3961);
const MINE: HudColor = full(0.7991, 0.8388, 0.1845);
const TEXT: HudColor = full(0.8388, 0.807, 0.7529);
const OPENS: HudColor = full(1.0, 0.3916, 0.0);
const GLASS: HudColor = color(0.008, 0.0116, 0.0168, 0.8);
const SHADE: HudColor = color(0.0, 0.0, 0.0, 0.6);

/// What is pressed to play, to go faster, up and down.
#[derive(Clone, Copy, Debug)]
pub struct FlyKeys {
    pub play: i32,
    pub fast: i32,
    pub up: i32,
    pub down: i32,
}

fn ahead(yaw: f32) -> Vec3 {
    vec3(yaw.cos(), yaw.sin(), 0.0)
}

fn faded(c: Color, k: f32) -> Color {
    let a = ((c >> 24) as f32 * k.clamp(0.0, 1.0)) as u32;
    c & 0x00FF_FFFF | a << 24
}

/// What is on the floor of the map, drawn over the image.
struct Floor {
    screen: At,
    mv: [f32; 16],
    unit: f32,
}

impl Floor {
    fn at(&self, p: Vec3) -> Option<At> {
        let m = &self.mv;
        let of = |k: usize| m[k * 4] * p.x + m[k * 4 + 1] * p.y + m[k * 4 + 2] * p.z + m[k * 4 + 3];
        let w = of(3);
        (w >= 10.0).then(|| {
            [
                (1.0 + of(0) / w) * self.screen[0] / 2.0,
                (1.0 - of(1) / w) * self.screen[1] / 2.0,
            ]
        })
    }

    /// In the units of the HUD.
    fn on_hud(&self, p: Vec3) -> Option<At> {
        self.at(p).map(|s| s.map(|v| v / self.unit))
    }

    fn line(&self, to: &mut List, a: Vec3, b: Vec3, c: Color, wide: f32) {
        if let (Some(p), Some(q)) = (self.at(a), self.at(b)) {
            to.line(p, q, c, wide * self.unit);
        }
    }

    /// Three lines on top of each other, wide and faint to thin and strong: light.
    fn glow(&self, to: &mut List, a: Vec3, b: Vec3, (c, k, wide): (Color, f32, f32)) {
        self.line(to, a, b, faded(c, k * 0.12), wide * 5.0);
        self.line(to, a, b, faded(c, k * 0.25), wide * 2.6);
        self.line(to, a, b, faded(c, k), wide);
    }

    fn ring(&self, to: &mut List, c: Vec3, radius: f32, ink: (Color, f32, f32)) {
        const SIDES: usize = 40;
        let at = |i: usize| c + ahead(TURN * i as f32 / SIDES as f32) * radius;
        for i in 0..SIDES {
            self.glow(to, at(i), at(i + 1), ink);
        }
    }

    /// The light of a lamp on the floor: strong at the feet, nothing at the end.
    fn fan(&self, to: &mut List, c: Vec3, [yaw, half]: At, until: f32, (ink, k): (Color, f32)) {
        const SIDES: usize = 14;
        let (strong, none) = (faded(ink, k * 0.38), faded(ink, 0.0));
        let way = |i: usize| ahead(yaw - half + 2.0 * half * i as f32 / SIDES as f32);
        for i in 0..SIDES {
            let (a, b) = (way(i), way(i + 1));
            let p = [a * RING, b * RING, b * until, a * until].map(|d| self.at(c + d));
            if let [Some(p), Some(q), Some(r), Some(s)] = p {
                to.blend([p, q, r, s], [strong, strong, none, none]);
            }
        }
    }

    fn arrow(&self, to: &mut List, c: Vec3, yaw: f32, [from, until]: At, ink: (Color, f32, f32)) {
        let tip = c + ahead(yaw) * until;
        self.glow(to, c + ahead(yaw) * from, tip, ink);
        for s in [-1.0, 1.0] {
            self.glow(to, tip, tip + ahead(yaw + s * 2.55) * 26.0, ink);
        }
    }

    fn dashes(&self, to: &mut List, a: Vec3, b: Vec3, ink: (Color, f32, f32), moves: f32) {
        const EACH: f32 = 34.0;
        let all = length(b - a);
        let mut d = moves % EACH - EACH;
        while d < all {
            let (p, q) = (d.max(0.0), all.min(d + EACH * 0.55));
            if q > p {
                let (p, q) = (a + (b - a) * (p / all), a + (b - a) * (q / all));
                self.glow(to, p, q, ink);
            }
            d += EACH;
        }
    }
}

fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "S" })
}

fn shortened(art: &HudArt, face: Face, points: f32, text: String, width: f32) -> String {
    let fits = |t: &str| art.measure(face, points, t, 0.0)[0] <= width;
    if fits(&text) {
        return text;
    }
    let mut text = text;
    while !text.is_empty() && !fits(&format!("{text}...")) {
        text.pop();
    }
    text + "..."
}

/// Text beside an icon: from its left or up to its right, at the height of the digits.
fn beside(
    art: &mut HudArt,
    (face, points): (Face, f32),
    at: At,
    text: &str,
    c: HudColor,
    left: bool,
) {
    let half = art.measure(face, points, text, 0.0)[0] / 2.0;
    let x = at[0] + if left { -half } else { half };
    art.centered(face, points, [x, at[1]], text, c);
}

fn titled(art: &mut HudArt, points: f32, at: At, text: &str, c: HudColor, edge: HudColor) {
    art.centered_with(Face::Title, points, at, text, c, edge, 0.0);
}

/// Letters apart from each other.
fn spaced(art: &mut HudArt, points: f32, at: At, text: &str, c: HudColor, edge: HudColor) {
    art.centered_with(Face::Medium, points, at, text, c, edge, 1.0);
}

struct Line {
    key: i32,
    does: &'static str,
    now: String,
}

fn line(key: i32, does: &'static str, now: impl Into<String>) -> Line {
    Line {
        key,
        does,
        now: now.into(),
    }
}

impl DrillEditor {
    pub fn draw(&self, hud: &mut GameHud, view: &Camera, aspect: f32, keys: FlyKeys, time: f32) {
        self.draw_marks(hud, view, aspect, time);
        let art = &mut hud.art;
        let x = art.width() / 2.0;
        art.diamond([x, 540.0], 4.5, SHADE, true);
        art.diamond([x, 540.0], 3.0, PLAIN, true);
        let k = ((2.4 - self.since_refused) / 0.4).clamp(0.0, 1.0);
        if k > 0.0 {
            let (c, edge) = (PLAIN.faded(k), ENEMY.faded(k));
            titled(art, 26.0, [x, 600.0], self.refused, c, edge);
        }
        self.draw_title(hud);
        self.draw_card(hud);
        self.draw_keys(hud, keys);
    }

    fn draw_marks(&self, hud: &mut GameHud, view: &Camera, aspect: f32, time: f32) {
        let art = &mut hud.art;
        let unit = art.unit();
        let floor = Floor {
            screen: [art.width() * unit, 1080.0 * unit],
            mv: camera_matrix(view, aspect),
            unit,
        };
        for i in 0..self.plan.spots.len() {
            self.draw_spot(art, &floor, i, time);
        }
        let lift = up(3.0);
        {
            let k = self.shown.last().copied().unwrap_or(1.0);
            let (at, yaw) = (self.plan.start + lift, self.plan.yaw);
            let (c, to) = (ALLY.packed(), &mut art.list);
            floor.fan(to, at, [yaw, 0.5], 320.0, (c, k));
            floor.arrow(to, at, yaw, [RING, RING + 90.0], (c, k, 2.2));
            floor.ring(to, at, RING, (c, k, 2.2));
            floor.ring(to, at, RING * 0.55, (c, k, 1.4));
            if let Some(s) = floor.on_hud(at + up(120.0)) {
                titled(art, 24.0, s, "START", PLAIN.faded(k), ALLY.faded(k));
            }
        }
        for s in self.sites.iter().flatten() {
            let middle = (s.from + s.to) * 0.5;
            if (middle.x - self.eye.x).hypot(middle.y - self.eye.y) > 4000.0 {
                continue;
            }
            let (a, b, z) = (s.from, s.to, s.from.z + 3.0);
            let c = [[a.x, a.y], [b.x, a.y], [b.x, b.y], [a.x, b.y]];
            let c = c.map(|[x, y]| vec3(x, y, z));
            for k in 0..4 {
                let ink = (MINE.packed(), 0.45, 1.6);
                floor.dashes(&mut art.list, c[k], c[(k + 1) % 4], ink, 0.0);
            }
            if let Some(at) = floor.on_hud(vec3(middle.x, middle.y, z)) {
                let name = format!("SITE {}", s.name);
                titled(art, 26.0, at, &name, MINE.faded(0.6), NONE);
            }
        }
        if let Some(spike) = &self.plan.spike {
            let allowed = self.sites.is_none() || self.on_site(spike.pos);
            let tone = if allowed { MINE } else { ENEMY };
            // from where it can be defused
            let at = spike.pos + lift;
            floor.ring(&mut art.list, at, Spike::REACH, (tone.packed(), 0.8, 1.6));
            if let Some(s) = floor.on_hud(at + up(90.0)) {
                let text = if allowed {
                    "CHARGE"
                } else {
                    "CHARGE, OUT OF THE BOMB SITE"
                };
                titled(art, 24.0, s, text, PLAIN, tone.faded(0.6));
            }
        }
        // where a click would put one
        let a = &self.aim;
        if self.drag == Drag::None && a.found && a.spot.is_none() {
            let radius = RING * (1.0 + 0.04 * (time * 5.0).sin());
            let c = if a.fits { PLAIN } else { ENEMY }.packed();
            floor.ring(&mut art.list, a.ground + lift, radius, (c, 0.7, 1.4));
        }
    }

    fn draw_spot(&self, art: &mut HudArt, floor: &Floor, i: usize, time: f32) {
        let (s, lift) = (&self.plan.spots[i], up(3.0));
        let shown = self.shown.get(i).copied().unwrap_or(1.0);
        let chosen = self.selected == Some(i);
        let pointed = self.aim.spot == Some(i) && self.drag == Drag::None;
        let k = match (chosen, pointed) {
            (true, _) => shown.max(0.75),
            (_, true) => shown,
            _ => shown * 0.8,
        };
        let wide = if chosen { 2.6 } else { 1.6 };
        let tone = match (chosen, pointed) {
            (true, _) => MINE,
            (_, true) => TEXT,
            _ => ENEMY,
        };
        let (ink, opens) = ((tone.packed(), k, wide), (OPENS.packed(), k, wide));
        let moves = self.rehearsal.playing || chosen;
        let looks = s.looks_from() + lift;
        let (far, long) = if chosen {
            (420.0, 110.0)
        } else {
            (260.0, 70.0)
        };
        let to = &mut art.list;
        floor.fan(to, looks, [s.yaw, VIEW], far, (ink.0, k));
        floor.arrow(to, looks, s.yaw, [RING, RING + long], ink);
        floor.ring(to, s.pos + lift, RING, ink);
        if s.opens.is_some() {
            let goes = if moves { time * 60.0 } else { 0.0 };
            floor.dashes(to, s.pos + lift, looks, opens, goes);
            floor.ring(to, looks, RING * 0.62, opens);
        }
        let blocked = self.paths.get(i).and_then(|p| p.blocked);
        let mut from = s.pos;
        for (q, step) in s.path.iter().enumerate() {
            let (a, b) = (from + lift, *step + lift);
            from = *step;
            let stops = blocked.is_some_and(|b| b <= q);
            let c = if stops { ENEMY } else { OPENS }.packed();
            let goes = if !stops && moves { time * 60.0 } else { 0.0 };
            floor.dashes(&mut art.list, a, b, (c, k, wide), goes);
            let last = q + 1 == s.path.len();
            let size = RING * if last { 0.8 } else { 0.35 };
            floor.ring(&mut art.list, b, size, opens);
            if blocked != Some(q) || k < 0.5 {
                continue;
            }
            if let Some(at) = floor.on_hud((a + b) * 0.5 + up(60.0)) {
                let (c, edge) = (PLAIN.faded(k), ENEMY.faded(k));
                titled(art, 20.0, at, "NO WAY THROUGH", c, edge);
            }
        }
        // of the one chosen, where it aims on the way
        if let Some(w) = self.rehearsal.watched.get(i).filter(|_| chosen) {
            let (mut walked, mut a) = (0.0, s.pos);
            for &b in &s.path {
                let leg = (b.x - a.x).hypot(b.y - a.y);
                let mut d = 90.0;
                while d < leg - 40.0 {
                    let at = a + (b - a) * (d / leg);
                    let to = if walked + d >= w.from {
                        w.at - at
                    } else {
                        b - a
                    };
                    let ink = (ink.0, k * 0.7, 1.4);
                    let yaw = to.y.atan2(to.x);
                    floor.arrow(&mut art.list, at + lift, yaw, [14.0, 70.0], ink);
                    d += 180.0;
                }
                walked += leg;
                a = b;
            }
        }
        let away = length(s.pos - self.eye);
        if chosen || pointed || away < 3000.0 && shown > 0.6 {
            let tall = if s.crouched { 185.0 } else { 225.0 };
            let Some(p) = floor.on_hud(s.pos + up(tall)) else {
                return;
            };
            let (c, r) = (tone.faded(k), if chosen { 24.0 } else { 18.0 });
            art.diamond(p, r, GLASS.faded(c.a), true);
            art.diamond(p, r, c, false);
            let n = (i + 1).to_string();
            art.centered(Face::Bold, r * 0.62, p, &n, c);
        }
    }

    fn draw_title(&self, hud: &mut GameHud) {
        const TOP: f32 = 24.0;
        const TALL: f32 = 92.0;
        const TITLE: f32 = 34.0;
        const SMALL: f32 = 11.5;
        const GAP: f32 = 26.0;
        let (art, p) = (&hud.art, &self.plan);
        let center = art.width() / 2.0;
        let title = p.full_title().to_ascii_uppercase();
        let title = shortened(art, Face::Title, TITLE, title, 700.0);
        let (least, most) = p.bots();
        let what = if p.defense { "PATH" } else { "PLACE" };
        let mut facts = vec![plural(p.spots.len(), what)];
        if p.defense {
            facts.push(plural(p.at_once as usize, "BOT") + " AT ONCE");
        } else if !p.spots.is_empty() {
            let from = if least == most {
                String::new()
            } else {
                format!("{least} TO ")
            };
            facts.push(from + &plural(most as usize, "BOT") + " EACH ROUND");
        }
        if p.spike.is_some() && p.defense {
            facts.push(plural(p.enemies as usize, "BOT") + " EACH ROUND");
        }
        facts.push(match &p.spike {
            Some(s) => format!("CHARGE, {}", plural(s.seconds as usize, "SECOND")),
            None if p.defense => "WITHOUT END".into(),
            None if p.seconds != 0 => plural(p.seconds as usize, "SECOND"),
            None => "NO TIME LIMIT".into(),
        });
        let wide = |t: &str| art.measure(Face::Medium, SMALL, t, 1.0)[0];
        let wides: Vec<f32> = facts.iter().map(|f| wide(f)).collect();
        let all = wides
            .iter()
            .fold(GAP * (facts.len() - 1) as f32, |a, w| a + w);
        let name = art.measure(Face::Title, TITLE, &title, 0.0)[0];
        let width = (name + 80.0).max(all + 60.0).max(420.0);
        let left = center - width / 2.0;
        hud.draw_frame([left, TOP], [width, TALL], GLASS, 1.0);
        let art = &mut hud.art;
        art.centered(Face::Title, TITLE, [center, TOP + 34.0], &title, TEXT);
        let strip = PLAIN.faded(0.08);
        art.image("banner", [left, TOP + 60.0], [width, 24.0], strip);
        let (mut x, y) = (center - all / 2.0, TOP + 72.0);
        for (i, (f, w)) in facts.iter().zip(&wides).enumerate() {
            spaced(art, SMALL, [x + w / 2.0, y], f, TEXT.faded(0.85), NONE);
            x += w + GAP;
            if i + 1 < facts.len() {
                art.diamond([x - GAP / 2.0, y], 3.0, ENEMY, true);
            }
        }
        if self.failed {
            let at = [center, TOP + TALL + 22.0];
            spaced(art, 13.0, at, "COULD NOT SAVE THIS DRILL", ENEMY, SHADE);
        }
    }

    /// Of the bot chosen, or how to begin.
    fn card_lines(&self) -> Vec<Line> {
        let p = &self.plan;
        let key = |c: u8| i32::from(c);
        let Some(s) = self.chosen() else {
            let (place, spike) = (
                if p.defense {
                    "Place a bot where it comes from"
                } else {
                    "Place a bot, on the floor or a box"
                },
                if p.spike.is_some() {
                    "Charge there; on it, to take it out"
                } else {
                    "Plant the charge, on a bomb site"
                },
            );
            return vec![
                line(LEFT, place, ""),
                line(LEFT, "Hold and drag to turn it", ""),
                line(LEFT, "On a bot, to change it", ""),
                line(key(b'P'), "You start there, looking this way", ""),
                line(key(b'G'), spike, ""),
            ];
        };
        let gun = if s.gun < 0 {
            "ANY".into()
        } else {
            BotGun::at(s.gun as usize).name().to_ascii_uppercase()
        };
        let stance = if s.crouched { "CROUCHED" } else { "STANDING" };
        if p.defense {
            let way = ["RUNNING", "WALKING", "JUMP AT THE END", "RUNNING"][s.way as usize];
            let steps = plural(s.path.len(), "STEP");
            return vec![
                line(WHEEL_UP, "Weapon", gun),
                line(key(b'E'), "Path goes on to there", steps),
                line(key(b'E'), "On a step, to take it out", ""),
                line(key(b'Q'), "Comes", way),
                line(key(b'C'), "At the end", stance),
                line(RIGHT, "Aims there, on the way too", ""),
                line(LEFT, "Hold on it or a step, to move", ""),
                line(key(b'X'), "Delete", ""),
            ];
        }
        let way = ["RUNNING", "WALKING", "JUMPING", "TO CROUCH"][s.way as usize];
        let mut lines = vec![
            line(WHEEL_UP, "Weapon", gun),
            line(key(b'C'), "Stance", stance),
            line(RIGHT, "Look there", ""),
        ];
        if s.opens.is_some() {
            lines.push(line(key(b'E'), "Comes out there, or stays", ""));
            lines.push(line(key(b'Q'), "Comes out", way));
        } else {
            lines.push(line(key(b'E'), "Come out there", "STAYS"));
        }
        lines.push(line(LEFT, "Hold to move", ""));
        lines.push(line(key(b'X'), "Delete", ""));
        lines
    }

    fn draw_card(&self, hud: &mut GameHud) {
        const LEFT: f32 = 40.0;
        const WIDE: f32 = 372.0;
        const SIDES: f32 = 20.0;
        const ROW: f32 = 46.0;
        const HEAD: f32 = 62.0;
        const GUN: f32 = 96.0;
        const KEYS: f32 = 58.0;
        let (lines, s) = (self.card_lines(), self.chosen());
        let gun_tall = if s.is_some() { GUN } else { 0.0 };
        let height = HEAD + gun_tall + ROW * lines.len() as f32 + 12.0;
        let top = 540.0 - height / 2.0;
        hud.draw_frame([LEFT, top], [WIDE, height], GLASS, 1.0);
        let art = &mut hud.art;
        let mut y = top + HEAD / 2.0 + 2.0;
        let (name, c) = match self.selected.filter(|_| s.is_some()) {
            Some(k) => (format!("BOT {}", k + 1), MINE),
            None if self.plan.defense => ("DEFENSE EDITOR".into(), TEXT),
            None => ("DRILL EDITOR".into(), TEXT),
        };
        let right = LEFT + WIDE - SIDES;
        let big = (Face::Title, 30.0);
        beside(art, big, [LEFT + SIDES, y], &name, c, false);
        if s.is_some_and(|s| s.opens.is_some()) {
            let small = (Face::Medium, 11.0);
            beside(art, small, [right, y], "COMES OUT", OPENS, true);
        }
        let under = [LEFT + SIDES, top + HEAD - 4.0];
        art.rect(under, [WIDE - 2.0 * SIDES, 1.0], TEXT.faded(0.25));
        y = top + HEAD;
        if let Some(s) = s {
            let name = usize::try_from(s.gun)
                .ok()
                .map(BotGun::at)
                .map(|g| format!("gun:{}", g.name()));
            if let Some(gun) = name.and_then(|n| art.find(&n)) {
                let k = ((WIDE - 2.0 * SIDES) / gun.w).min((GUN - 22.0) / gun.h);
                let (w, h) = (gun.w * k, gun.h * k);
                let at = [LEFT + (WIDE - w) / 2.0, y + (GUN - h) / 2.0];
                art.picture(Some(&gun), at, [w, h], PLAIN, (false, false));
            } else {
                let at = [LEFT + WIDE / 2.0, y + GUN / 2.0];
                let c = TEXT.faded(0.6);
                art.centered(Face::Title, 30.0, at, "ANY WEAPON", c);
            }
            y += GUN;
        }
        for l in &lines {
            let middle = y + ROW / 2.0;
            let room = KEYS - 16.0 - key_icon::width(art, l.key);
            let at = [LEFT + SIDES + room / 2.0, middle - key_icon::HEIGHT / 2.0];
            key_icon::draw(art, l.key, at, 1.0);
            let at = [LEFT + SIDES + KEYS, middle];
            beside(art, (Face::Regular, 14.0), at, l.does, TEXT, false);
            let medium = (Face::Medium, 13.0);
            beside(art, medium, [right, middle], &l.now, MINE, true);
            y += ROW;
        }
    }

    fn draw_keys(&self, hud: &mut GameHud, keys: FlyKeys) {
        const TALL: f32 = 60.0;
        const BOTTOM: f32 = 1056.0;
        const GAP: f32 = 34.0;
        const NEAR: f32 = 6.0;
        const SIZE: f32 = 12.0;
        const SIDES: f32 = 28.0;
        let plays = self.rehearsal.playing;
        let watch = if plays { "STOP" } else { "WATCH THEM MOVE" };
        let menu = if self.plan.spike.is_some() {
            "NAME, BOTS AND CHARGE"
        } else {
            "NAME, BOTS AND TIME"
        };
        let items: [(&[i32], &str, bool); 6] = [
            (&[keys.play], "PLAY", false),
            (&[i32::from(b'F')], watch, plays),
            (&[i32::from(b'Z')], "UNDO", false),
            (&[keys.up, keys.down], "UP / DOWN", false),
            (&[keys.fast], "FASTER", false),
            (&[0x1B], menu, false),
        ];
        let art = &hud.art;
        let wide = |(keys, does, _): &(&[i32], &str, bool)| {
            let text = art.measure(Face::Medium, SIZE, does, 1.0)[0];
            let each = |w: f32, k: &i32| w + (key_icon::width(art, *k) + NEAR);
            (text, keys.iter().fold(text + 4.0, each))
        };
        let wides = items.map(|i| wide(&i));
        let all = (wides.iter()).fold(GAP * (items.len() - 1) as f32, |a, w| a + w.1);
        let mut x = art.width() / 2.0 - all / 2.0;
        let (top, middle) = (BOTTOM - TALL, BOTTOM - TALL / 2.0);
        hud.draw_frame([x - SIDES, top], [all + 2.0 * SIDES, TALL], GLASS, 1.0);
        let art = &mut hud.art;
        for ((keys, does, on), (text, wide)) in items.into_iter().zip(wides) {
            let end = x + wide;
            for &k in keys {
                key_icon::draw(art, k, [x, middle - key_icon::HEIGHT / 2.0], 1.0);
                x += key_icon::width(art, k) + NEAR;
            }
            let c = if on { MINE } else { TEXT };
            spaced(art, SIZE, [x + 4.0 + text / 2.0, middle], does, c, NONE);
            x = end + GAP;
        }
    }
}
