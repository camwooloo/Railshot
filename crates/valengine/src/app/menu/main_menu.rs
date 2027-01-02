//! The first page of the main menu: a map and what is trained in it, side by side, and the modes that have a place of their own.
use super::kit::{MenuKit, cream, dark, green};
use super::{MATCH, upper};
use crate::app::App;
use crate::drills::plan::{SavedDrill, site_order, site_title};
use crate::ui::game::art::{Face, HudSound, PLAIN, full};
use crate::ui::list::At;

const SIDE: f32 = 76.0;
const GAP: f32 = 20.0;
const TOP_Y: f32 = 172.0;
const BOTTOM: f32 = 952.0;
const LIST_WIDE: f32 = 372.0;
const STAGE_X: f32 = 476.0;
/// Seconds between two looks at the folder.
const AGAIN: f64 = 2.0;

/// One card for each: its map, its name and what it is.
const MODES: [[&str; 3]; 2] = [
    [
        "Skins",
        "SKINS RANGE",
        "Five still targets, to try weapons and skins.",
    ],
    ["Rhythm", "RHYTHM", "Shoot the orbs of a song."],
];

/// The files of the game call most of the maps by another name.
pub fn map_title(map: &str) -> String {
    let known = match map {
        "Ascent" => "ASCENT",
        "Bonsai" => "SPLIT",
        "Triad" => "HAVEN",
        "Duality" => "BIND",
        "Port" => "ICEBOX",
        "Foxtrot" => "BREEZE",
        "Canyon" => "FRACTURE",
        "Pitt" => "PEARL",
        "Jam" => "LOTUS",
        "Juliett" => "SUNSET",
        "Infinity" => "ABYSS",
        "Rook" => "CORRODE",
        "Plummet" => "SUMMIT",
        _ => return upper(map),
    };
    known.into()
}

enum Press {
    Play,
    Share,
}

/// The card of a place, with its picture. True when it was chosen.
fn place_card(
    kit: &mut MenuKit,
    map: &str,
    (at, size): (At, At),
    title: &str,
    about: &str,
    is_chosen: bool,
) -> bool {
    kit.desk.push(title);
    let chosen = kit.zone("place", at, size);
    kit.desk.pop();
    let (w, held) = (kit.warm(), kit.held());
    let lit = if is_chosen { 1.0 } else { 0.5 + 0.4 * w };
    let up = 6.0 * w;
    kit.art.rect(at, size, dark(1.0));
    let picture = kit.art.find(&format!("mode:{map}"));
    let zoom = 1.0 + 0.06 * w - 0.03 * held;
    (kit.art).cover(picture.as_ref(), at, size, full(lit, lit, lit), zoom);
    let tall = size[1].min(150.0);
    let low = [at[0], at[1] + size[1] - tall];
    kit.shaded(low, [size[0], tall], dark(0.0), dark(0.95));
    let (points, over) = if about.is_empty() {
        (25.0, 48.0)
    } else {
        (30.0, 84.0)
    };
    let bottom = at[1] + size[1] - up;
    let p = [at[0] + 18.0, bottom - over];
    kit.art.text(Face::Title, points, p, title, cream(1.0));
    if !about.is_empty() {
        let about = kit.shortened(Face::Regular, 11.0, about, size[0] - 36.0);
        let p = [at[0] + 19.0, bottom - 38.0];
        (kit.art).text(Face::Regular, 11.0, p, &about, cream(0.6 + 0.3 * w));
    }
    if w > 0.01 {
        kit.art.rect(at, size, green(0.05 * w + 0.1 * held));
    }
    kit.card_edge(at, size);
    if is_chosen {
        kit.border(at, size, cream(1.0));
        kit.art.rect(at, [4.0, size[1]], green(1.0));
    }
    chosen
}

impl App {
    /// One drill, in a line. Its right end, which says how big it is, copies its code: that shows when the mouse comes.
    fn drill_card(&self, kit: &mut MenuKit, at: At, size: At, d: &SavedDrill) -> Option<Press> {
        let on = d.spots > 0;
        let (shared, when) = &self.menus.drill_shared;
        let copied = d.file == *shared && self.time - when < 2.0;
        let about = d.size();
        let a = kit.measure_text(Face::Regular, 10.0, &about);
        let end = ["SHARE", "COPIED"]
            .iter()
            .fold(a[0], |w, t| w.max(kit.text_wide(Face::Medium, 10.0, t)))
            + 28.0;
        let (left, middle) = (size[0] - end, at[1] + size[1] / 2.0);
        let alpha = if on { 1.0 } else { 0.4 };
        let mut press = None;
        kit.desk.off += u32::from(!on);
        if kit.zone("drill", at, [left, size[1]]) {
            press = Some(Press::Play);
        }
        let (w, held) = (kit.warm(), kit.held());
        let right = [at[0] + left, at[1]];
        if kit.zone("share", right, [end, size[1]]) {
            press = Some(Press::Share);
        }
        let (s, s_held) = (kit.warm(), kit.held());
        kit.desk.off -= u32::from(!on);
        let open = on && (w.max(s) > 0.3 || copied);
        kit.art.rect(at, size, cream(0.08 + 0.05 * w.max(s)));
        if w > 0.01 {
            let c = green(0.16 * w + 0.16 * held);
            kit.art.rect(at, [left, size[1]], c);
        }
        if s > 0.01 {
            let c = green(0.16 * s + 0.16 * s_held);
            kit.art.rect(right, [end, size[1]], c);
        }
        let mark = if w > 0.01 {
            green(w.max(0.25))
        } else {
            cream(0.25)
        };
        kit.art.rect(at, [3.0, size[1]], mark);
        // on a narrow screen the name takes the place of the number
        let room = size[0] - a[0] - 46.0;
        let tight = kit.width() < 1700.0 && kit.text_wide(Face::Medium, 12.0, &d.name) > room;
        if open {
            let line = [right[0], at[1] + 10.0];
            kit.art.rect(line, [1.0, size[1] - 20.0], cream(0.25));
            let p = [right[0] + end / 2.0, middle];
            let (t, c) = if copied {
                ("COPIED", green(1.0))
            } else {
                ("SHARE", cream(0.55 + 0.45 * s))
            };
            kit.middle(Face::Medium, 10.0, p, t, c);
        } else if !tight {
            let p = [at[0] + size[0] - 14.0 - a[0], middle - a[1] / 2.0];
            (kit.art).text(Face::Regular, 10.0, p, &about, cream(0.5 * alpha));
        }
        let points = if tight { 10.0 } else { 12.0 };
        let room = match (open, tight) {
            (true, _) => left - 28.0,
            (_, true) => size[0] - 26.0,
            _ => room,
        };
        let name = kit.shortened(Face::Medium, points, &d.name, room);
        if name != d.name && w > 0.3 {
            kit.bubble(&d.name);
        }
        let tall = kit.measure_text(Face::Medium, points, &name)[1];
        let p = [at[0] + 18.0, middle - tall / 2.0];
        let c = cream((0.85 + 0.15 * w) * alpha);
        kit.art.text(Face::Medium, points, p, &name, c);
        press
    }

    /// Every map in the data folder shows up by itself.
    fn read_maps(&mut self) {
        let m = &mut self.menus;
        if m.maps_read.is_some_and(|t| self.time - t <= AGAIN) {
            return;
        }
        m.maps_read = Some(self.time);
        let files = std::fs::read_dir(&self.options.data);
        let maps = files.into_iter().flatten().flatten().filter_map(|f| {
            let p = f.path();
            let name = p.file_stem()?.to_str()?;
            // the sky is only a backdrop
            (p.extension()? == "map" && name != "Sky").then(|| (name.to_string(), map_title(name)))
        });
        m.maps = maps.collect();
        m.maps.sort_by(|a, b| a.1.cmp(&b.1));
    }

    fn maps_page(&mut self, kit: &mut MenuKit) {
        const APART: f32 = 10.0;
        self.read_maps();
        let maps = self.menus.maps.clone();
        let Some(first) = maps.first() else { return };
        if !maps.iter().any(|m| m.0 == self.carried.map) {
            self.carried.map.clone_from(&first.0);
        }
        // all of them at once, with no scrolling
        let columns = if maps.len() > 6 { 2 } else { 1 };
        let rows = maps.len().div_ceil(columns) as f32;
        let wide = (LIST_WIDE - APART * (columns - 1) as f32) / columns as f32;
        let tall = ((BOTTOM - TOP_Y - APART * (rows - 1.0)) / rows).min(120.0);
        for (k, (map, title)) in maps.iter().enumerate() {
            let at = [
                SIDE + (wide + APART) * (k % columns) as f32,
                TOP_Y + (tall + APART) * (k / columns) as f32,
            ];
            let chosen = *map == self.carried.map;
            if place_card(kit, map, (at, [wide, tall]), title, "", chosen) {
                self.carried.map.clone_from(map);
            }
        }
        if let Some((map, title)) = maps.iter().find(|m| m.0 == self.carried.map) {
            self.map_drills(kit, map, title);
        }
    }

    /// The map chosen: its picture and, under it, its drills: a side at a time, with a column for each site.
    fn map_drills(&mut self, kit: &mut MenuKit, map: &str, title: &str) {
        const TALL: f32 = 176.0;
        const TAB: At = [220.0, 52.0];
        const IMPORT: f32 = 240.0;
        let wide = kit.width() - SIDE - STAGE_X;
        let (at, size) = ([STAGE_X, TOP_Y], [wide, TALL]);
        let picture = kit.art.find(&format!("mode:{map}"));
        kit.art.cover(picture.as_ref(), at, size, PLAIN, 1.0);
        let low = [at[0], at[1] + 20.0];
        kit.shaded(low, [wide, TALL - 20.0], dark(0.0), dark(0.9));
        kit.border(at, size, cream(0.3));
        let p = [at[0] + 26.0, at[1] + TALL - 86.0];
        kit.art.text(Face::Title, 46.0, p, title, cream(1.0));
        let button = [at[0] + wide - 260.0, at[1] + TALL - 64.0];
        if kit.button("WALK THE MAP", button, [240.0, 46.0]) {
            self.go(kit, map, None);
        }
        let why = "Alone, to explore it or to make a drill";
        let x = button[0] - 20.0 - kit.text_wide(Face::Regular, 11.0, why);
        let p = [x, button[1] + 14.0];
        kit.art.text(Face::Regular, 11.0, p, why, cream(0.75));

        let all = self.drills_of(map).to_vec();
        kit.desk.push(title);
        let (mut x, mut y) = (STAGE_X, TOP_Y + TALL + 18.0);
        for defense in [false, true] {
            let p = [x, y];
            let open = self.carried.defense == defense;
            let (name, big, mark) = if defense {
                ("defense", "DEFENSE", "defenders")
            } else {
                ("attack", "ATTACK", "attackers")
            };
            let (hover, press) = (HudSound::SubtabHover, HudSound::MenuClick);
            if kit.zone_with(name, p, TAB, Some(hover), Some(press)) {
                self.carried.defense = defense;
            }
            let w = kit.warm();
            let lit = if open { 1.0 } else { 0.5 + 0.3 * w };
            let fill = if open { 0.16 } else { 0.05 + 0.05 * w };
            kit.art.rect(p, TAB, cream(fill));
            let line = if open { green(1.0) } else { cream(0.2) };
            kit.art.rect([x, y + TAB[1] - 3.0], [TAB[0], 3.0], line);
            (kit.art).image(mark, [x + 14.0, y + 11.0], [28.0, 28.0], cream(lit));
            (kit.art).text(Face::Title, 22.0, [x + 54.0, y + 6.0], big, cream(lit));
            let many = all.iter().filter(|d| d.defense == defense).count();
            let many = many.to_string();
            let right = x + TAB[0] - 14.0 - kit.text_wide(Face::Medium, 12.0, &many);
            let p = [right, y + 14.0];
            (kit.art).text(Face::Medium, 12.0, p, &many, cream(0.7 * lit));
            x += TAB[0] + 6.0;
        }
        let import = STAGE_X + wide - IMPORT;
        let imports = kit.button("IMPORT DRILL CODE", [import, y + 3.0], [IMPORT, 46.0]);
        if let Some(t) = self.drill_news() {
            // next to the button, or under the list on a narrow screen
            let (p, room) = if import - x > 450.0 {
                ([x + 14.0, y + 7.0], import - x - 34.0)
            } else {
                ([STAGE_X, BOTTOM + 8.0], wide)
            };
            kit.paragraph(Face::Regular, 11.0, p, room, &t, cream(0.75));
        }
        y += TAB[1] + 20.0;
        self.map_drill_list(kit, map, all, y, wide);
        kit.desk.pop();
        // at the end: it reads again the lists that were being drawn
        if imports
            && let Some(fresh) = self.import_drill(kit)
            && self.menus.maps.iter().any(|m| m.0 == fresh.map)
        {
            self.carried.map = fresh.map;
            self.carried.defense = fresh.defense;
        }
    }

    fn map_drill_list(
        &mut self,
        kit: &mut MenuKit,
        map: &str,
        mut lines: Vec<SavedDrill>,
        y: f32,
        wide: f32,
    ) {
        const ROW: f32 = 46.0;
        const APART: f32 = 6.0;
        const HEAD: f32 = 40.0;
        let defense = self.carried.defense;
        lines.retain(|d| d.defense == defense);
        lines.sort_by_cached_key(|d| site_order(&d.site));
        let mut sites: Vec<String> = lines.iter().map(|d| site_title(&d.site)).collect();
        sites.dedup();
        let columns = sites.len().max(3) as f32;
        let across = (wide - GAP * (columns - 1.0)) / columns;
        let name = if defense {
            "defense drills"
        } else {
            "attack drills"
        };
        kit.begin_area(name, [STAGE_X, y], [wide, BOTTOM - y]);
        let mut tallest = 0.0f32;
        for (c, site) in sites.iter().enumerate() {
            let left = STAGE_X + (across + GAP) * c as f32;
            let p = [left, kit.area_top()];
            kit.art.text(Face::Title, 19.0, p, site, cream(0.8));
            let mut down = HEAD;
            for (k, d) in lines.iter().enumerate() {
                if site_title(&d.site) != *site {
                    continue;
                }
                let top = kit.area_top() + down;
                down += ROW + APART;
                if !kit.shows(top, ROW) {
                    continue;
                }
                kit.desk.push_number(k as u64);
                match self.drill_card(kit, [left, top], [across, ROW], d) {
                    Some(Press::Play) => self.go(kit, map, Some(d.file.clone())),
                    Some(Press::Share) => self.share_drill(kit, &d.file),
                    None => {}
                }
                kit.desk.pop();
            }
            tallest = tallest.max(down);
        }
        if lines.is_empty() {
            let p = [STAGE_X, kit.area_top() + 4.0];
            let t = "No drills here yet. Walk the map to make the first one.";
            kit.paragraph(Face::Regular, 11.5, p, wide, t, cream(0.65));
        }
        kit.end_area(tallest);
    }

    pub(super) fn play_page(&mut self, kit: &mut MenuKit) {
        let sub = self.menus.sub[MATCH].min(1);
        self.menus.sub[MATCH] = sub;
        if kit.button("QUIT GAME", [SIDE, 988.0], [220.0, 52.0]) {
            kit.ask("quit");
        }
        let version = format!("ValEngine {}", self.options.version);
        let wide = kit.text_wide(Face::Regular, 9.0, &version);
        let p = [kit.width() - SIDE - wide, 1010.0];
        (kit.art).text(Face::Regular, 9.0, p, &version, cream(0.5));
        kit.subtabs(&["MAPS", "MODES"], sub);
        if sub == 0 {
            self.maps_page(kit);
        } else {
            let n = MODES.len() as f32;
            let wide = (kit.width() - 2.0 * SIDE - GAP * (n - 1.0)) / n;
            for (k, [map, title, about]) in MODES.into_iter().enumerate() {
                let at = [SIDE + k as f32 * (wide + GAP), TOP_Y];
                let size = [wide, BOTTOM - TOP_Y];
                if place_card(kit, map, (at, size), title, about, false) {
                    self.go(kit, map, None);
                }
            }
        }
        self.quit_question(kit);
    }
}
