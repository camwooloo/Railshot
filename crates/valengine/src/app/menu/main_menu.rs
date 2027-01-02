//! The first page of the main menu: a map to play on, and the modes that have a place of their own.
use super::kit::{MenuKit, accent, bone, ink, plain};
use super::{MATCH, named};
use crate::app::App;
use crate::ui::game::art::{Face, PLAIN, full};
use crate::ui::list::At;

const GAP: f32 = 20.0;
const TOP_Y: f32 = 176.0;
const BOTTOM: f32 = 1010.0;
const LIST_WIDE: f32 = 372.0;
/// Seconds between two looks at the folder.
const AGAIN: f64 = 2.0;

/// One card for each: its map, its name and what it is.
const MODES: [[&str; 3]; 2] = [
    [
        "Skins",
        "Shooting range",
        "Five still targets, to try weapons and skins.",
    ],
    ["Rhythm", "Rhythm", "Shoot the orbs of a song."],
];

/// Beside the list of maps.
fn stage_x(kit: &MenuKit) -> f32 {
    kit.page_left() + LIST_WIDE + 28.0
}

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
        _ => return named(map),
    };
    plain(known)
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
    kit.art.rect(at, size, ink(1.0));
    let picture = kit.art.find(&format!("mode:{map}"));
    let zoom = 1.0 + 0.06 * w - 0.03 * held;
    (kit.art).cover(picture.as_ref(), at, size, full(lit, lit, lit), zoom);
    let tall = size[1].min(150.0);
    let low = [at[0], at[1] + size[1] - tall];
    kit.shaded(low, [size[0], tall], ink(0.0), ink(0.95));
    let (points, over) = if about.is_empty() {
        (25.0, 48.0)
    } else {
        (30.0, 84.0)
    };
    let bottom = at[1] + size[1] - up;
    let p = [at[0] + 18.0, bottom - over];
    kit.art.text(Face::Title, points, p, title, bone(1.0));
    if !about.is_empty() {
        let about = kit.shortened(Face::Regular, 11.0, about, size[0] - 36.0);
        let p = [at[0] + 19.0, bottom - 38.0];
        (kit.art).text(Face::Regular, 11.0, p, &about, bone(0.6 + 0.3 * w));
    }
    if w > 0.01 {
        kit.art.rect(at, size, accent(0.05 * w + 0.1 * held));
    }
    kit.card_edge(at, size);
    if is_chosen {
        kit.border(at, size, accent(1.0));
    }
    chosen
}

impl App {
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
                kit.page_left() + (wide + APART) * (k % columns) as f32,
                TOP_Y + (tall + APART) * (k / columns) as f32,
            ];
            let chosen = *map == self.carried.map;
            if place_card(kit, map, (at, [wide, tall]), title, "", chosen) {
                self.carried.map.clone_from(map);
            }
        }
        if let Some((map, title)) = maps.iter().find(|m| m.0 == self.carried.map) {
            self.map_card(kit, map, title);
        }
    }

    /// The map chosen.
    fn map_card(&mut self, kit: &mut MenuKit, map: &str, title: &str) {
        const TALL: f32 = BOTTOM - TOP_Y;
        let wide = kit.page_right() - stage_x(kit);
        let (at, size) = ([stage_x(kit), TOP_Y], [wide, TALL]);
        let picture = kit.art.find(&format!("mode:{map}"));
        kit.art.cover(picture.as_ref(), at, size, PLAIN, 1.0);
        let low = [at[0], at[1] + TALL - 156.0];
        kit.shaded(low, [wide, 156.0], ink(0.0), ink(0.9));
        kit.border(at, size, bone(0.3));
        let p = [at[0] + 26.0, at[1] + TALL - 86.0];
        kit.art.text(Face::Title, 46.0, p, title, bone(1.0));
        let button = [at[0] + wide - 260.0, at[1] + TALL - 64.0];
        if kit.button("WALK THE MAP", button, [240.0, 46.0]) {
            self.go(kit, map);
        }
        let why = "Plant and defuse, deathmatch and free play are in the menu there";
        let x = button[0] - 20.0 - kit.text_wide(Face::Regular, 11.0, why);
        let p = [x, button[1] + 14.0];
        kit.art.text(Face::Regular, 11.0, p, why, bone(0.75));
    }

    pub(super) fn play_page(&mut self, kit: &mut MenuKit) {
        let sub = self.menus.sub[MATCH].min(1);
        self.menus.sub[MATCH] = sub;
        kit.subtabs(&["MAPS", "MODES"], sub);
        if sub == 0 {
            self.maps_page(kit);
        } else {
            let n = MODES.len() as f32;
            let wide = (kit.page_right() - kit.page_left() - GAP * (n - 1.0)) / n;
            for (k, [map, title, about]) in MODES.into_iter().enumerate() {
                let at = [kit.page_left() + k as f32 * (wide + GAP), TOP_Y];
                let size = [wide, BOTTOM - TOP_Y];
                if place_card(kit, map, (at, size), title, about, false) {
                    self.go(kit, map);
                }
            }
        }
    }
}
