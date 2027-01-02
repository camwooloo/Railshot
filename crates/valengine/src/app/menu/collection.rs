//! The Collection, as in the main menu of the game: what each weapon wears, and the skins of the one that is open. It is the only place
//! where a skin is chosen, and choosing one never changes the weapon in the hand. The hands of the agent are here too.
use super::kit::{Look, MenuKit, cream, green, red};
use super::{Shelf, upper};
use crate::app::{App, KNIFE};
use crate::ui::game::art::{Face, HudImage, HudSound, PLAIN, color};
use crate::ui::list::{At, rgba};
use crate::weapons::skins::{Progress, Reading, Skin, delete_skins, screen_log_line};
use crate::weapons::stats::weapons_of;

/// The list of skins on the left, and the room the one being looked at has.
const LIST_X: f32 = 44.0;
const LIST_WIDE: f32 = 388.0;
const LIST_Y: f32 = 249.0;
const LIST_END: f32 = 953.0;
const SIDE: f32 = 124.0;
const PITCH: f32 = 132.0;
/// From the left and from the right of the screen.
const STAGE_X: f32 = 476.0;
const STAGE_END: f32 = 76.0;
/// Of the weapons in the squares, in radians.
const TURNED: f32 = 0.392;

/// A skin with its variants: the first is the skin as it comes. None: the common look of the weapon.
struct Family {
    name: String,
    looks: Vec<Option<Skin>>,
}

fn color_of(s: Option<&Skin>) -> &str {
    s.map_or("", |s| &s.color)
}

fn families_of(skins: &[Skin]) -> Vec<Family> {
    let mut r = vec![Family {
        name: "Standard".into(),
        looks: vec![None],
    }];
    for s in skins {
        let base = s.name.split(" (Variant").next().unwrap_or(&s.name);
        match r[1..].iter_mut().find(|f| f.name == base) {
            Some(f) => f.looks.push(Some(s.clone())),
            None => r.push(Family {
                name: base.into(),
                looks: vec![Some(s.clone())],
            }),
        }
    }
    r
}

/// Where the grip of each weapon is, to the right of the middle of its picture, as a part of its width.
fn grip_of(weapon: &str) -> f32 {
    match weapon {
        "Vandal" | "Classic" => 0.125,
        "Phantom" => 0.115,
        "Bulldog" => 0.09,
        "Frenzy" => 0.14,
        "Operator" => 0.1325,
        "Guardian" => 0.11,
        "Ghost" => 0.17,
        "Spectre" => 0.15,
        "Sheriff" => 0.215,
        "Shorty" => 0.18,
        "Warden" => 0.13,
        _ => 0.1,
    }
}

/// Whether a name has what was written: words apart with commas, and with "-" before those it may not have.
pub(in crate::app) fn passes(filter: &str, name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let filter = filter.to_ascii_lowercase();
    let words: Vec<&str> = filter
        .split(',')
        .map(|w| w.trim_matches([' ', '\t']))
        .filter(|w| !w.is_empty())
        .collect();
    let mut wants = false;
    for w in words {
        if let Some(not) = w.strip_prefix('-') {
            if name.contains(not) {
                return false;
            }
            continue;
        }
        if name.contains(w) {
            return true;
        }
        wants = true;
    }
    !wants
}

struct Group {
    category: &'static str,
    y: f32,
    tall: f32,
}
const fn group(category: &'static str, y: f32, tall: f32) -> Group {
    Group { category, y, tall }
}
/// As tall as the ones of the game, whose columns end together.
const COLUMNS: [&[Group]; 4] = [
    &[group("Sidearms", 149.0, 120.0)],
    &[
        group("SMGs", 149.0, 122.0),
        group("Shotguns", 489.0, 122.0),
        group("Melee", 827.0, 122.0),
    ],
    &[group("Rifles", 149.0, 147.0)],
    &[
        group("Sniper Rifles", 149.0, 135.0),
        group("Machine Guns", 664.0, 135.0),
    ],
];

fn title(kit: &mut MenuKit, text: &str, middle: f32, y: f32) {
    kit.middle(Face::Title, 25.0, [middle, y], &upper(text), cream(1.0));
}

/// The card of a slot: it lights up in the green of the game under the mouse.
fn card(kit: &mut MenuKit, at: At, size: At, name: &str) {
    let (w, h) = (kit.warm(), kit.held());
    kit.shaded(at, size, cream(0.13 + 0.05 * w), cream(0.07));
    if w > 0.01 {
        kit.art.rect(at, size, green(0.13 * w + 0.16 * h));
    }
    kit.card_edge(at, size);
    let p = [at[0] + 11.0, at[1] + size[1] - 23.0];
    let c = cream(0.42 + 0.5 * w);
    kit.art.text(Face::Regular, 9.0, p, name, c);
}

/// A square of the list of skins: the weapon close by, tilted, with its grip in the middle.
fn square(
    kit: &mut MenuKit,
    at: At,
    weapon: &str,
    picture: Option<&HudImage>,
    open: bool,
    worn: bool,
) {
    const IN: f32 = 5.0;
    const ROOM: f32 = SIDE - 2.0 * IN;
    let (w, held) = (kit.warm(), kit.held());
    let line = if open { 3.0 } else { 2.0 };
    let edge = cream(if open { 1.0 } else { 0.17 + 0.45 * w });
    let [x, y] = at;
    kit.art.rect(at, [SIDE, line], edge);
    kit.art.rect([x, y + SIDE - line], [SIDE, line], edge);
    let tall = [line, SIDE - 2.0 * line];
    kit.art.rect([x, y + line], tall, edge);
    kit.art.rect([x + SIDE - line, y + line], tall, edge);
    let inside = at.map(|v| v + IN);
    let (top, low) = if open {
        (0.12, 0.32)
    } else {
        (0.02 + 0.08 * w, 0.06 + 0.12 * w + 0.1 * held)
    };
    kit.shaded(inside, [ROOM; 2], cream(top), cream(low));
    let (p, q) = (kit.pixels(inside), kit.pixels(inside.map(|v| v + ROOM)));
    kit.art.list.push_clip(p, q, true);
    if let Some(i) = picture.filter(|i| i.w > 0.0) {
        let knife = weapon == KNIFE;
        let closer = 1.0 + 0.05 * w - 0.03 * held;
        let own = i.w / i.h;
        let (most, by) = if knife { (1.25, 1.1) } else { (3.6, 0.85) };
        let wide = ROOM * (by * own).min(most) * closer;
        let off = if knife { 0.0 } else { grip_of(weapon) * wide };
        let middle = [
            inside[0] + ROOM / 2.0 - off * TURNED.cos(),
            inside[1] + ROOM / 2.0 - off * TURNED.sin(),
        ];
        (kit.art).tilted(Some(i), middle, [wide, wide / own], TURNED, PLAIN);
    }
    if worn {
        // the corner gets dark, for the mark to be seen over any skin
        let (dark, clear) = (rgba(0, 0, 0, 190), rgba(0, 0, 0, 0));
        let q = kit.pixels([inside[0] + 62.0, inside[1] + 40.0]);
        let corners = [p, [q[0], p[1]], q, [p[0], q[1]]];
        kit.art.list.blend(corners, [dark, clear, clear, clear]);
    }
    kit.art.list.pop_clip();
    if worn {
        let mark = [[11.0, 22.0], [18.0, 29.0], [34.0, 13.0]];
        let mark = mark.map(|p| kit.pixels([x + p[0], y + p[1]]));
        let wide = 4.0 * kit.art.unit();
        kit.art.list.polyline(&mark, cream(1.0).packed(), wide);
    }
}

impl App {
    pub(super) fn agent_name(&self) -> &str {
        let a = self.agents.iter().find(|a| a.file == self.agent);
        let none = if self.options.own_weapons {
            "Trooper"
        } else {
            "Jett"
        };
        a.map_or(none, |a| &a.name)
    }

    /// Of the game, or the drawing of the weapon.
    pub(super) fn picture_of(
        &mut self,
        kit: &MenuKit,
        weapon: &str,
        color: &str,
    ) -> Option<HudImage> {
        let own = self.menus.pictures.of(weapon, color);
        own.or_else(|| kit.art.find(&format!("gun:{weapon}")))
    }

    pub(super) fn collection_page(&mut self, kit: &mut MenuKit) {
        let m = &mut self.menus;
        let (agents, weapon) = (m.shelf.agents, !m.shelf.weapon.is_empty());
        m.showcase.ask_room(agents || weapon);
        if agents {
            self.collection_agents(kit);
        } else if weapon {
            self.collection_skins(kit);
        } else {
            self.collection_grid(kit);
        }
    }

    /// A slot of the grid: the picture of what it wears.
    fn collection_slot(&mut self, kit: &mut MenuKit, name: &str, at: At, size: At) {
        let worn = self.worn(name);
        let (hover, press) = (HudSound::GunHover, HudSound::GunSelect);
        if kit.zone_with(name, at, size, Some(hover), Some(press)) {
            self.menus.shelf = Shelf {
                weapon: name.into(),
                color: worn.clone(),
                ..Default::default()
            };
            self.menus.filter.clear();
        }
        let shown = if name == KNIFE { "MELEE" } else { &upper(name) };
        card(kit, at, size, shown);
        let grown = kit.warm_between(1.0, 1.06) - 0.04 * kit.held();
        let (w, h) = ((size[0] - 64.0) * grown, (size[1] - 58.0) * grown);
        let skin = self.find_skin(name, &worn);
        let picture = self.picture_of(kit, name, color_of(skin.as_ref()));
        let p = [
            at[0] + size[0] / 2.0 - w / 2.0,
            at[1] + size[1] / 2.0 - 5.0 - h / 2.0,
        ];
        let shade = color(0.0, 0.0, 0.0, 0.16);
        kit.fit(picture.as_ref(), [p[0], p[1] + 6.0], [w, h], shade);
        kit.fit(picture.as_ref(), p, [w, h], PLAIN);
    }

    fn collection_grid(&mut self, kit: &mut MenuKit) {
        // narrower on the screens that are not 16:9
        let room = kit.width() - 2.0 * LIST_X;
        let (gap, last) = ((room * 0.02).min(40.0), (room * 0.15).min(240.0));
        let wide = ((room - 4.0 * gap - last) / 4.0).min(300.0);
        let mut x = kit.center() - (4.0 * wide + 4.0 * gap + last) / 2.0;
        for column in COLUMNS {
            for g in column {
                title(kit, g.category, x + wide / 2.0, g.y - 33.0);
                let size = [wide, g.tall];
                if g.category == "Melee" {
                    self.collection_slot(kit, KNIFE, [x, g.y], size);
                    continue;
                }
                let pitch = g.tall + if g.tall > 140.0 { 16.5 } else { 15.0 };
                for (k, w) in weapons_of(g.category).iter().enumerate() {
                    let at = [x, g.y + pitch * k as f32];
                    self.collection_slot(kit, w.name, at, size);
                }
            }
            x += wide + gap;
        }
        title(kit, "Agent", x + last / 2.0, 116.0);
        let (at, size) = ([x, 149.0], [last, 300.0]);
        let (hover, press) = (HudSound::GunHover, HudSound::GunSelect);
        // our own weapons come with one pair of hands, and with all their skins
        let own = self.options.own_weapons;
        if !own && kit.zone_with("agent", at, size, Some(hover), Some(press)) {
            self.menus.shelf = Shelf {
                agents: true,
                agent: self.agent.clone(),
                ..Default::default()
            };
        }
        card(kit, at, size, &upper(self.agent_name()));
        let face = kit.art.find(&format!("face:{}", self.agent));
        let (p, s) = (
            [at[0] + 20.0, at[1] + 30.0],
            [size[0] - 40.0, size[1] - 70.0],
        );
        kit.fit(face.as_ref(), p, s, PLAIN);
        if own {
            return;
        }
        title(kit, "Skins", x + last / 2.0, 497.0);
        self.collection_reading(kit, [x, 530.0], last);
    }

    /// Reading every skin at once, so that changing them is instant, and deleting what was read.
    fn collection_reading(&mut self, kit: &mut MenuKit, mut at: At, wide: f32) {
        let size = [wide, 52.0];
        let p = self.carried.extraction.clone();
        if self.carried.extracting == Reading::Now {
            let (mut now, mut part) = ("Listing the skins".to_string(), 0.0);
            if p.total > 0 {
                now = format!("{} of {} skins", p.done, p.total);
                part = p.done as f32 / p.total as f32;
            }
            if p.seconds > 60 {
                now += &format!(", {} min left", p.seconds / 60);
            }
            if kit.button("STOP READING", at, size) {
                self.carried.extractor.stop();
                self.carried.extracting = Reading::Nothing;
            }
            at[1] += size[1] + 14.0;
            kit.art.rect(at, [wide, 3.0], cream(0.2));
            kit.art.rect(at, [wide * part, 3.0], green(1.0));
            let now = kit.shortened(Face::Regular, 9.75, &now, wide);
            let under = [at[0], at[1] + 12.0];
            (kit.art).text(Face::Regular, 9.75, under, &now, cream(0.75));
            let name = kit.shortened(Face::Regular, 9.0, &p.name, wide);
            let under = [at[0], at[1] + 36.0];
            kit.art.text(Face::Regular, 9.0, under, &name, cream(0.5));
        } else {
            if kit.button("READ ALL SKINS", at, size) {
                let data = self.data_text();
                self.carried.extraction = Progress::default();
                let begun = self.carried.extractor.start(&["all", &data]);
                self.carried.extracting = if begun { Reading::Now } else { Reading::Failed };
            }
            at[1] += size[1] + 10.0;
            // without the reader they could not come back
            let on = !self.request.reading && self.carried.extractor.available();
            let click = HudSound::MenuClick;
            if kit.button_with("DELETE SKINS READ", at, size, Look::Plain, on, click) {
                kit.ask("delete skins");
            }
            let text = match self.carried.extracting {
                _ if !self.notice.is_empty() => self.notice.clone(),
                Reading::Done => {
                    let some = if p.failures > 0 {
                        " Some failed: see extraction.log in the data folder."
                    } else {
                        ""
                    };
                    format!("{} of {} skins are ready.{some}", p.done, p.total)
                }
                Reading::Failed => {
                    "The reading stopped. Read again to go on from where it was.".into()
                }
                _ => "A skin is read from your VALORANT when you equip it. Reading all of them makes it instant, and takes 30 to 40 GB and about one hour.".into(),
            };
            let under = [at[0], at[1] + size[1] + 16.0];
            kit.paragraph(Face::Regular, 9.75, under, wide, &text, cream(0.6));
        }
        let text = "Deletes the skins of all weapons and of the melee from this PC. Each one is read again when you equip it, and everything goes back to the standard look. Maps, bots, kill banners and your settings stay.";
        let name = "DELETE THE SKINS READ";
        if kit.confirm("delete skins", name, text, "DELETE", None) {
            self.delete_all_skins();
        }
    }

    fn delete_all_skins(&mut self) {
        if self.carried.extracting == Reading::Now {
            self.carried.extractor.stop();
        }
        let (gone, failed) = delete_skins(&self.options.data);
        // what is in hand was read before: back to the common look, or an old skin would go on being shown
        let held = self.wanted_weapon.clone();
        for name in [KNIFE, &held] {
            if !self.worn(name).is_empty() {
                self.use_weapon(name, "", false);
            }
        }
        self.skin_in_use.clear();
        self.save_loadout();
        self.notice = format!("{gone} skins deleted.");
        if failed > 0 {
            self.notice += &format!(" {failed} could not be deleted.");
        }
        self.carried.extracting = Reading::Nothing;
        self.carried.extraction = Progress::default();
    }

    fn collection_skins(&mut self, kit: &mut MenuKit) {
        let weapon = self.menus.shelf.weapon.clone();
        let families = families_of(self.skins_of(&weapon));
        let in_use = self.worn(&weapon);

        let field = ([LIST_X, 191.0], [LIST_WIDE, 50.0]);
        kit.typing(&mut self.menus.filter, 64, "Search", field, 12.0, true);
        let size = [LIST_WIDE, LIST_END - LIST_Y];
        kit.begin_area("skins", [LIST_X, LIST_Y], size);
        let filter = self.menus.filter.clone();
        let mut n = 0;
        let mut open = &families[0];
        for f in &families {
            let looks = || f.looks.iter().map(Option::as_ref);
            let is_open = looks().any(|s| color_of(s) == self.menus.shelf.color);
            if is_open {
                open = f;
            }
            if !looks().any(|s| passes(&filter, s.map_or("Standard", |s| &s.name))) {
                continue;
            }
            let at = place_of(kit, n);
            n += 1;
            if !kit.shows(at[1], SIDE) {
                continue;
            }
            // the variant in use speaks for its skin
            let worn = looks().find(|s| color_of(*s) == in_use);
            let look = color_of(worn.unwrap_or(f.looks[0].as_ref()));
            kit.desk.push(&f.name);
            let (hover, press) = (HudSound::GunHover, HudSound::MenuClick);
            if kit.zone_with("skin", at, [SIDE; 2], Some(hover), Some(press)) {
                self.menus.shelf.color = look.into();
            }
            if kit.over() && kit.desk.doubled() && !self.request.reading && look != in_use {
                kit.say(HudSound::SkinEquip);
                self.use_weapon(&weapon, look, false);
            }
            kit.desk.pop();
            let picture = self.picture_of(kit, &weapon, look);
            square(kit, at, &weapon, picture.as_ref(), is_open, worn.is_some());
        }
        kit.end_area(rows_tall(n));
        if n == 0 {
            let p = [LIST_X, LIST_Y + 10.0];
            let t = "No skin with this name.";
            kit.art.text(Face::Regular, 10.5, p, t, cream(0.6));
        }

        // the skin being looked at
        let looks = || open.looks.iter().map(Option::as_ref);
        let looked = looks().find(|s| color_of(*s) == self.menus.shelf.color);
        let skin = looked.unwrap_or(open.looks[0].as_ref());
        let color = color_of(skin);
        let stage = kit.width() - STAGE_END - STAGE_X;
        self.show_skin(kit, &weapon, color, [STAGE_X, 262.0], [stage, 536.0]);
        let p = [STAGE_X, 176.0];
        (kit.art).text(Face::Title, 33.0, p, &upper(&open.name), cream(1.0));
        if let Some(s) = skin.filter(|s| s.name.len() > open.name.len() + 3) {
            // what is between the brackets
            let t = s.name.get(open.name.len() + 2..s.name.len() - 1);
            let t = upper(t.unwrap_or_default());
            let p = [STAGE_X + 2.0, 232.0];
            kit.art.text(Face::Medium, 12.0, p, &t, cream(0.6));
        }
        if open.looks.len() > 1 {
            self.collection_variants(kit, &weapon, open, color, &in_use);
        }

        let size = [220.0, 52.0];
        let at = [kit.width() - 126.0 - size[0], LIST_END - size[1]];
        let worn = color == in_use;
        if self.request.reading {
            let click = HudSound::MenuClick;
            kit.button_with("READING...", at, size, Look::Plain, false, click);
            let log = self.reads.skin.reader.log().iter().rev();
            let step = log
                .filter_map(|l| screen_log_line(l))
                .find(|l| !l.is_empty());
            let r = &self.request;
            let name = if r.skin_name.is_empty() {
                &r.weapon
            } else {
                &r.skin_name
            };
            let what = format!("Reading {name} from your VALORANT, only the first time.");
            let p = [STAGE_X, 978.0];
            kit.art.text(Face::Regular, 9.75, p, &what, cream(0.8));
            let step = step.unwrap_or_default();
            let step = kit.shortened(Face::Regular, 9.0, &step, stage);
            let p = [STAGE_X, 1000.0];
            kit.art.text(Face::Regular, 9.0, p, &step, cream(0.5));
            return;
        }
        let (text, look) = if worn {
            ("EQUIPPED", Look::Plain)
        } else {
            ("EQUIP", Look::Main)
        };
        if kit.button_with(text, at, size, look, !worn, HudSound::SkinEquip) {
            self.use_weapon(&weapon, color, false);
        }
        if !self.notice.is_empty() {
            let p = [STAGE_X, 978.0];
            (kit.art).text(Face::Regular, 9.75, p, &self.notice, red(1.0));
        }
    }

    fn collection_variants(
        &mut self,
        kit: &mut MenuKit,
        weapon: &str,
        open: &Family,
        color: &str,
        in_use: &str,
    ) {
        const SQUARE: f32 = 60.0;
        const APART: f32 = 10.0;
        let p = [STAGE_X, 858.0];
        (kit.art).text(Face::Medium, 12.0, p, "VARIANTS", cream(1.0));
        for (k, look) in open.looks.iter().enumerate() {
            let its = color_of(look.as_ref());
            let at = [STAGE_X + k as f32 * (SQUARE + APART), 893.0];
            kit.desk.push_number(k as u64);
            if kit.zone("variant", at, [SQUARE; 2]) {
                self.menus.shelf.color = its.into();
            }
            kit.desk.pop();
            kit.art.rect(at, [SQUARE; 2], cream(0.1));
            let (p, size) = (at.map(|v| v + 4.0), [SQUARE - 8.0; 2]);
            if let Some(i) = self.menus.pictures.square(weapon, its) {
                (kit.art).picture(Some(&i), p, size, PLAIN, (false, false));
            } else {
                let i = self.menus.pictures.of(weapon, its);
                kit.fit(i.as_ref(), p, size, PLAIN);
            }
            let edge = if its == color {
                1.0
            } else {
                kit.warm_between(0.2, 0.7)
            };
            kit.border(at, [SQUARE; 2], cream(edge));
            if its == in_use {
                let p = [at[0], at[1] + SQUARE + 5.0];
                kit.art.rect(p, [SQUARE, 3.0], green(1.0));
            }
        }
    }

    /// Whose hands hold every weapon and knife, and whose steps are heard.
    fn collection_agents(&mut self, kit: &mut MenuKit) {
        if self.menus.shelf.agent.is_empty() {
            self.menus.shelf.agent = self.agent.clone();
        }
        let stage = kit.width() - STAGE_END - STAGE_X;
        self.menus.showcase.forget_wallpaper();
        let aside = STAGE_X + stage / 2.0 - kit.center();
        self.menus.showcase.put_aside(aside);
        let size = [LIST_WIDE, LIST_END - 191.0];
        kit.begin_area("agents", [LIST_X, 191.0], size);
        let mut name = String::new();
        for (n, a) in self.agents.iter().enumerate() {
            let is_open = a.file == self.menus.shelf.agent;
            if is_open {
                name.clone_from(&a.name);
            }
            let at = place_of(kit, n);
            if !kit.shows(at[1], SIDE) {
                continue;
            }
            let (hover, press) = (HudSound::AgentHover, HudSound::MenuClick);
            if kit.zone_with(&a.file, at, [SIDE; 2], Some(hover), Some(press)) {
                self.menus.shelf.agent.clone_from(&a.file);
            }
            let fill = if is_open { 0.22 } else { 0.07 } + 0.09 * kit.warm() + 0.1 * kit.held();
            kit.art.rect(at, [SIDE; 2], cream(fill));
            let face = kit.art.find(&format!("face:{}", a.file));
            let p = at.map(|v| v + 3.0);
            kit.fit(face.as_ref(), p, [SIDE - 6.0; 2], PLAIN);
            let edge = if is_open {
                1.0
            } else {
                kit.warm_between(0.16, 0.6)
            };
            kit.border(at, [SIDE; 2], cream(edge));
            if a.file == self.agent {
                kit.art.rect(at, [SIDE, 3.0], green(1.0));
            }
        }
        kit.end_area(rows_tall(self.agents.len()));
        if self.agents.is_empty() {
            let t = if self.reads.hands.reading {
                "Reading the agents from your VALORANT."
            } else {
                "The agents could not be read. See hands.log in the data folder."
            };
            let p = [LIST_X, 201.0];
            kit.paragraph(Face::Regular, 10.5, p, LIST_WIDE, t, cream(0.7));
            return;
        }
        let p = [STAGE_X, 176.0];
        (kit.art).text(Face::Title, 33.0, p, &upper(&name), cream(1.0));
        let agent = self.menus.shelf.agent.clone();
        let face = kit.art.find(&format!("face:{agent}"));
        kit.fit(face.as_ref(), [STAGE_X, 280.0], [stage, 500.0], PLAIN);
        let t = "The hands that hold your weapons, and the sound of your steps.";
        let p = [STAGE_X, 917.0];
        kit.art.text(Face::Regular, 10.5, p, t, cream(0.6));
        let (worn, waits) = (agent == self.agent, self.hands_loading.is_going());
        let text = match (worn, waits) {
            (true, _) => "EQUIPPED",
            (_, true) => "LOADING...",
            _ => "EQUIP",
        };
        let on = !worn && !waits;
        let look = if on { Look::Main } else { Look::Plain };
        let (at, size) = (
            [kit.width() - 126.0 - 220.0, LIST_END - 52.0],
            [220.0, 52.0],
        );
        if kit.button_with(text, at, size, look, on, HudSound::AgentChoose) {
            self.use_hands(&agent);
        }
    }
}

/// Of a square of a list, three to a row.
fn place_of(kit: &MenuKit, n: usize) -> At {
    [
        LIST_X + (n % 3) as f32 * PITCH,
        kit.area_top() + (n / 3) as f32 * PITCH,
    ]
}

fn rows_tall(n: usize) -> f32 {
    (n.div_ceil(3) as f32 * PITCH - (PITCH - SIDE)).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_stay_with_their_skin() {
        let skin = |name: &str, color: &str| Skin {
            name: name.into(),
            color: color.into(),
            level: String::new(),
        };
        let skins = [
            skin("Ember", "a"),
            skin("Frost", "b"),
            skin("Ember (Variant 1 Blue)", "c"),
        ];
        let f = families_of(&skins);
        assert_eq!(f.len(), 3);
        assert_eq!(f[1].looks.len(), 2);
        assert_eq!(color_of(f[1].looks[1].as_ref()), "c");
    }

    #[test]
    fn a_search_finds_parts_of_names() {
        assert!(passes("", "Ember"));
        assert!(passes("MBE", "Ember"));
        assert!(passes("frost, emb", "Ember"));
        assert!(!passes("-emb", "Ember"));
        assert!(passes("-frost", "Ember"));
        assert!(!passes("frost", "Ember"));
    }
}
