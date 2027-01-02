//! The weapons and what each of them wears: cards of all of them, and the skins of the one that is open. It is the only place where a
//! skin is chosen, and choosing one never changes the weapon in the hand. With a folder of agents, their hands are here too.
use super::kit::{BOTTOM, Look, MenuKit, ROUND, SOFT, TOP, accent, bone, ink, red};
use super::{Shelf, named};
use crate::app::{App, KNIFE};
use crate::ui::game::art::{Face, HudImage, HudSound, PLAIN, color};
use crate::ui::list::At;
use crate::weapons::skins::{Progress, Reading, Skin, delete_skins, screen_log_line};
use crate::weapons::stats::weapons_of;

/// Between two cards.
const GAP: f32 = 14.0;
/// The list of skins, and the room that the one being looked at has beside it.
const LIST_WIDE: f32 = 404.0;
const LIST_Y: f32 = 186.0;
const CARD: At = [195.0, 122.0];
const PITCH: At = [209.0, 136.0];
const KINDS: [&str; 6] = [
    "Rifles",
    "Sniper Rifles",
    "SMGs",
    "Shotguns",
    "Machine Guns",
    "Sidearms",
];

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

/// What a card says of a weapon: its name, and something smaller under it.
pub(super) struct Said<'a> {
    pub name: &'a str,
    pub about: &'a str,
}

/// The card of a weapon, of the last zone. `chosen`: it is the one in use.
pub(super) fn gun_card(
    kit: &mut MenuKit,
    (at, size): (At, At),
    picture: Option<&HudImage>,
    said: &Said,
    chosen: bool,
) {
    let (w, held) = (kit.warm(), kit.held());
    kit.art.panel(at, size, ROUND, bone(0.055 + 0.055 * w));
    let low = if said.about.is_empty() { 40.0 } else { 56.0 };
    let room = [size[0] - 44.0, size[1] - low - 24.0];
    let grown = 1.0 + 0.05 * w - 0.04 * held;
    let big = room.map(|v| v * grown);
    let p = [0, 1].map(|k| at[k] + [22.0, 16.0][k] - (big[k] - room[k]) / 2.0);
    let shade = color(0.0, 0.0, 0.0, 0.22);
    kit.fit(picture, [p[0], p[1] + 7.0], big, shade);
    kit.fit(picture, p, big, PLAIN);
    let (x, mut y) = (at[0] + 20.0, at[1] + size[1] - 24.0);
    if !said.about.is_empty() {
        let about = kit.shortened(Face::Regular, 9.5, said.about, size[0] - 40.0);
        kit.art.line(Face::Regular, 9.5, x, y, &about, bone(0.5));
        y -= 22.0;
    }
    let name = kit.shortened(Face::Bold, 13.0, said.name, size[0] - 74.0);
    kit.art.line(Face::Bold, 13.0, x, y, &name, bone(1.0));
    if chosen {
        tick(kit, [at[0] + size[0] - 28.0, at[1] + size[1] - 30.0], 11.0);
        kit.art.ring(at, size, ROUND, accent(1.0), 2.0);
    } else {
        kit.card_edge(at, size);
    }
}

/// In use.
fn tick(kit: &mut MenuKit, c: At, r: f32) {
    kit.art.disc(c, r, accent(1.0));
    let mark = [[-0.42, 0.02], [-0.1, 0.34], [0.44, -0.3]];
    let mark = mark.map(|p| kit.pixels([c[0] + p[0] * r, c[1] + p[1] * r]));
    let wide = 0.2 * r * kit.art.unit();
    kit.art.list.polyline(&mark, ink(1.0).packed(), wide.max(1.5));
}

/// The place beside the list: where it starts and how wide it is.
fn stage(kit: &MenuKit) -> (f32, f32) {
    let x = kit.page_left() + LIST_WIDE + 44.0;
    (x, kit.page_right() - x)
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

    /// A card of the grid, with what it wears.
    fn collection_slot(&mut self, kit: &mut MenuKit, name: &str, kind: &str, at: At, size: At) {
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
        let skin = self.find_skin(name, &worn);
        let picture = self.picture_of(kit, name, color_of(skin.as_ref()));
        let about = skin.as_ref().map_or(kind, |s| &s.name);
        let shown = if name == KNIFE { "Knife" } else { name };
        let said = Said { name: shown, about };
        gun_card(kit, (at, size), picture.as_ref(), &said, false);
    }

    fn collection_grid(&mut self, kit: &mut MenuKit) {
        let mut all: Vec<(&str, &str)> = KINDS
            .iter()
            .flat_map(|k| weapons_of(k))
            .map(|w| (w.name, one_of(w.category)))
            .collect();
        all.push((KNIFE, "For close by"));
        // our own weapons come with one pair of hands, and with all their skins
        let own = self.options.own_weapons;
        let many = all.len() + usize::from(!own);
        let (left, wide) = (kit.page_left(), kit.page_right() - kit.page_left());
        let columns = if many > 12 { 6 } else { 4 };
        let rows = many.div_ceil(columns) as f32;
        let each = (wide - GAP * (columns - 1) as f32) / columns as f32;
        let foot = if own { 0.0 } else { 236.0 };
        let tall = ((BOTTOM - TOP - foot - GAP * (rows - 1.0)) / rows).min(each * 0.72);
        let place = |k: usize| {
            [
                left + (each + GAP) * (k % columns) as f32,
                TOP + (tall + GAP) * (k / columns) as f32,
            ]
        };
        for (k, (name, kind)) in all.iter().enumerate() {
            self.collection_slot(kit, name, kind, place(k), [each, tall]);
        }
        if own {
            return;
        }
        let (at, size) = (place(all.len()), [each, tall]);
        let (hover, press) = (HudSound::GunHover, HudSound::GunSelect);
        if kit.zone_with("agent", at, size, Some(hover), Some(press)) {
            self.menus.shelf = Shelf {
                agents: true,
                agent: self.agent.clone(),
                ..Default::default()
            };
        }
        let face = kit.art.find(&format!("face:{}", self.agent));
        let said = Said {
            name: self.agent_name(),
            about: "Agent",
        };
        gun_card(kit, (at, size), face.as_ref(), &said, false);
        self.collection_reading(kit, [left, BOTTOM - 216.0], 320.0);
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
            (kit.art).meter(at, [wide, 6.0], part, bone(0.16), accent(1.0));
            let now = kit.shortened(Face::Regular, 9.75, &now, wide);
            let under = [at[0], at[1] + 12.0];
            (kit.art).text(Face::Regular, 9.75, under, &now, bone(0.75));
            let name = kit.shortened(Face::Regular, 9.0, &p.name, wide);
            let under = [at[0], at[1] + 36.0];
            kit.art.text(Face::Regular, 9.0, under, &name, bone(0.5));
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
                _ => "A skin is read when you first use it. Reading all of them makes that instant, and takes 30 to 40 GB and about one hour.".into(),
            };
            let under = [at[0], at[1] + size[1] + 16.0];
            kit.paragraph(Face::Regular, 9.75, under, wide, &text, bone(0.6));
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
        let left = kit.page_left();

        let field = ([left, TOP], [LIST_WIDE, 46.0]);
        kit.typing(&mut self.menus.filter, 64, "Search", field, 12.0, true);
        let size = [LIST_WIDE, BOTTOM - LIST_Y];
        kit.begin_area("skins", [left, LIST_Y], size);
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
            if !kit.shows(at[1], CARD[1]) {
                continue;
            }
            // the variant in use speaks for its skin
            let worn = looks().find(|s| color_of(*s) == in_use);
            let look = color_of(worn.unwrap_or(f.looks[0].as_ref()));
            kit.desk.push(&f.name);
            let (hover, press) = (HudSound::GunHover, HudSound::MenuClick);
            if kit.zone_with("skin", at, CARD, Some(hover), Some(press)) {
                self.menus.shelf.color = look.into();
            }
            if kit.over() && kit.desk.doubled() && !self.request.reading && look != in_use {
                kit.say(HudSound::SkinEquip);
                self.use_weapon(&weapon, look, false);
            }
            kit.desk.pop();
            let picture = self.picture_of(kit, &weapon, look);
            let said = Said {
                name: &f.name,
                about: "",
            };
            skin_card(kit, at, picture.as_ref(), &said, is_open, worn.is_some());
        }
        kit.end_area(rows_tall(n));
        if n == 0 {
            let p = [left + 4.0, LIST_Y + 10.0];
            let t = "No skin with this name.";
            kit.art.text(Face::Regular, 10.5, p, t, bone(0.6));
        }

        // the skin being looked at
        let looks = || open.looks.iter().map(Option::as_ref);
        let looked = looks().find(|s| color_of(*s) == self.menus.shelf.color);
        let skin = looked.unwrap_or(open.looks[0].as_ref());
        let color = color_of(skin);
        let (x, wide) = stage(kit);
        self.show_skin(kit, &weapon, color, [x, 220.0], [wide, 600.0]);
        (kit.art).line(Face::Title, 25.0, x, 152.0, &open.name, bone(1.0));
        if let Some(s) = skin.filter(|s| s.name.len() > open.name.len() + 3) {
            // what is between the brackets
            let t = s.name.get(open.name.len() + 2..s.name.len() - 1);
            let t = named(t.unwrap_or_default());
            kit.art.line(Face::Medium, 12.0, x, 192.0, &t, bone(0.6));
        }
        if open.looks.len() > 1 {
            self.collection_variants(kit, &weapon, open, color, &in_use);
        }

        let size = [220.0, 56.0];
        let at = [kit.page_right() - size[0], BOTTOM - size[1]];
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
            let what = format!("Reading {name}, only the first time.");
            let y = at[1] + 16.0;
            (kit.art).line(Face::Regular, 9.75, x, y, &what, bone(0.8));
            let step = step.unwrap_or_default();
            let step = kit.shortened(Face::Regular, 9.0, &step, wide - size[0]);
            (kit.art).line(Face::Regular, 9.0, x, y + 24.0, &step, bone(0.5));
            return;
        }
        let (text, look) = if worn {
            ("In use", Look::Done)
        } else {
            ("Use this skin", Look::Main)
        };
        if kit.button_with(text, at, size, look, true, HudSound::SkinEquip) && !worn {
            self.use_weapon(&weapon, color, false);
        }
        if !self.notice.is_empty() {
            let y = at[1] + 28.0;
            (kit.art).line(Face::Regular, 9.75, x, y, &self.notice, red(1.0));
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
        const SQUARE: f32 = 64.0;
        const APART: f32 = 10.0;
        const Y: f32 = BOTTOM - 150.0;
        let (x, _) = stage(kit);
        (kit.art).line(Face::Medium, 11.0, x, Y - 22.0, "Colours", bone(0.6));
        for (k, look) in open.looks.iter().enumerate() {
            let its = color_of(look.as_ref());
            let at = [x + k as f32 * (SQUARE + APART), Y];
            kit.desk.push_number(k as u64);
            if kit.zone("variant", at, [SQUARE; 2]) {
                self.menus.shelf.color = its.into();
            }
            kit.desk.pop();
            let fill = bone(0.07 + 0.08 * kit.warm());
            kit.art.panel(at, [SQUARE; 2], SOFT, fill);
            let (p, size) = (at.map(|v| v + 4.0), [SQUARE - 8.0; 2]);
            if let Some(i) = self.menus.pictures.square(weapon, its) {
                (kit.art).picture(Some(&i), p, size, PLAIN, (false, false));
            } else {
                let i = self.menus.pictures.of(weapon, its);
                kit.fit(i.as_ref(), p, size, PLAIN);
            }
            if its == color {
                kit.art.ring(at, [SQUARE; 2], SOFT, bone(1.0), 2.0);
            }
            if its == in_use {
                tick(kit, [at[0] + SQUARE - 8.0, at[1] + 8.0], 8.0);
            }
        }
    }

    /// Whose hands hold every weapon and knife, and whose steps are heard.
    fn collection_agents(&mut self, kit: &mut MenuKit) {
        if self.menus.shelf.agent.is_empty() {
            self.menus.shelf.agent = self.agent.clone();
        }
        let (x, wide) = stage(kit);
        self.menus.showcase.forget_wallpaper();
        let aside = x + wide / 2.0 - kit.center();
        self.menus.showcase.put_aside(aside);
        let left = kit.page_left();
        let size = [LIST_WIDE, BOTTOM - TOP];
        kit.begin_area("agents", [left, TOP], size);
        let mut name = String::new();
        for (n, a) in self.agents.iter().enumerate() {
            let is_open = a.file == self.menus.shelf.agent;
            if is_open {
                name.clone_from(&a.name);
            }
            let at = place_of(kit, n);
            if !kit.shows(at[1], CARD[1]) {
                continue;
            }
            let (hover, press) = (HudSound::AgentHover, HudSound::MenuClick);
            if kit.zone_with(&a.file, at, CARD, Some(hover), Some(press)) {
                self.menus.shelf.agent.clone_from(&a.file);
            }
            let face = kit.art.find(&format!("face:{}", a.file));
            let said = Said {
                name: &a.name,
                about: "",
            };
            skin_card(kit, at, face.as_ref(), &said, is_open, a.file == self.agent);
        }
        kit.end_area(rows_tall(self.agents.len()));
        if self.agents.is_empty() {
            let t = if self.reads.hands.reading {
                "Reading the agents."
            } else {
                "The agents could not be read. See hands.log in the data folder."
            };
            let p = [left, TOP + 10.0];
            kit.paragraph(Face::Regular, 10.5, p, LIST_WIDE, t, bone(0.7));
            return;
        }
        (kit.art).line(Face::Title, 25.0, x, 152.0, &name, bone(1.0));
        let agent = self.menus.shelf.agent.clone();
        let face = kit.art.find(&format!("face:{agent}"));
        kit.fit(face.as_ref(), [x, 240.0], [wide, 560.0], PLAIN);
        let t = "The hands that hold your weapons, and the sound of your steps.";
        (kit.art).line(Face::Regular, 10.5, x, BOTTOM - 28.0, t, bone(0.6));
        let (worn, waits) = (agent == self.agent, self.hands_loading.is_going());
        let text = match (worn, waits) {
            (true, _) => "In use",
            (_, true) => "Loading...",
            _ => "Use these hands",
        };
        let on = !worn && !waits;
        let look = if on { Look::Main } else { Look::Plain };
        let (at, size) = (
            [kit.page_right() - 220.0, BOTTOM - 56.0],
            [220.0, 56.0],
        );
        if kit.button_with(text, at, size, look, on, HudSound::AgentChoose) {
            self.use_hands(&agent);
        }
    }
}

/// A smaller card of a list. `open`: it is the one being looked at.
fn skin_card(
    kit: &mut MenuKit,
    at: At,
    picture: Option<&HudImage>,
    said: &Said,
    open: bool,
    worn: bool,
) {
    let w = kit.warm();
    let (fill, words) = if open {
        (bone(0.96), ink(1.0))
    } else {
        (bone(0.055 + 0.06 * w), bone(0.75 + 0.25 * w))
    };
    kit.art.panel(at, CARD, ROUND, fill);
    let grown = 1.0 + 0.05 * w - 0.04 * kit.held();
    let size = [(CARD[0] - 28.0) * grown, (CARD[1] - 54.0) * grown];
    let p = [
        at[0] + (CARD[0] - size[0]) / 2.0,
        at[1] + 46.0 - size[1] / 2.0,
    ];
    kit.fit(picture, p, size, PLAIN);
    let name = kit.shortened(Face::Medium, 10.5, said.name, CARD[0] - 28.0);
    let y = at[1] + CARD[1] - 21.0;
    (kit.art).line(Face::Medium, 10.5, at[0] + 14.0, y, &name, words);
    if worn {
        tick(kit, [at[0] + CARD[0] - 17.0, at[1] + 17.0], 9.0);
    }
}

/// One of them: without the s.
pub(super) fn one_of(category: &str) -> &str {
    category.strip_suffix('s').unwrap_or(category)
}

/// Of a card of a list, two to a row.
fn place_of(kit: &MenuKit, n: usize) -> At {
    [
        kit.page_left() + (n % 2) as f32 * PITCH[0],
        kit.area_top() + (n / 2) as f32 * PITCH[1],
    ]
}

fn rows_tall(n: usize) -> f32 {
    (n.div_ceil(2) as f32 * PITCH[1] - (PITCH[1] - CARD[1])).max(1.0)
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
