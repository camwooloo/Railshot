//! The menus: the bar of pages over the match, the main menu and the choice of weapons. `desk`, `typing`,
//! `kit` and `rows` are what they are made of.
mod buy;
pub(super) mod collection;
mod crosshair_tab;
pub mod desk;
mod drills_tab;
pub mod kit;
mod main_menu;
mod pause;
pub mod rows;
mod settings_tabs;
pub(super) mod showcase;
pub mod skin_pictures;
pub mod typing;

use crate::app::App;
use crate::app::host::Host;
use crate::app::input::Input;
use crate::audio::Speaker;
use crate::audio::hit_sounds::HitSounds;
use crate::drills::plan::SavedDrill;
use crate::ui::game::art::HudSound;
use crate::weapons::skins::{GameReader, Progress, Reading};
pub use desk::Cursor;
use kit::MenuKit;
pub use main_menu::map_title;
use showcase::Showcase;
use skin_pictures::SkinPictures;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use typing::Clipboard;

pub const MATCH: usize = 0;
/// Its part for playing against everybody, on maps with drills.
pub const DEATHMATCH: usize = 2;
pub const COLLECTION: usize = 1;
pub const GENERAL: usize = 2;
pub const CONTROLS: usize = 3;
pub const CROSSHAIR: usize = 4;
pub const VIDEO: usize = 5;
pub const AUDIO: usize = 6;
const PAGES: usize = 7;

const ESCAPE: usize = desk::key::ESCAPE;

/// What is open in the Collection, and the skin being looked at.
#[derive(Clone, Default)]
pub struct Shelf {
    pub weapon: String,
    pub color: String,
    pub agents: bool,
    pub agent: String,
}

/// What the menu shows. When something else is chosen, this one goes away before the other comes.
#[derive(Clone, Default)]
struct View {
    page: usize,
    sub: [usize; PAGES],
    shelf: Shelf,
}

impl View {
    fn whole(&self) -> String {
        let agents = if self.shelf.agents { "/agents" } else { "" };
        format!("{}/{}{agents}", self.page, self.shelf.weapon)
    }

    fn key(&self) -> String {
        format!("{}/{}", self.whole(), self.sub[self.page])
    }
}

/// Where to go after this place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Next {
    /// The name of its file, without the extension.
    pub map: String,
    /// To play as soon as the map opens.
    pub drill: Option<PathBuf>,
}

/// What goes on when the player leaves one place for another.
pub struct Carried {
    /// Reads every skin.
    pub extractor: GameReader,
    pub extraction: Progress,
    pub extracting: Reading,
    checked: f64,
    /// The one chosen in the main menu, and the side of its drills.
    pub map: String,
    pub defense: bool,
}

impl Carried {
    pub fn new(home: &Path, data: &Path) -> Self {
        Self {
            extractor: GameReader::new(home, data, "extraction.log"),
            extraction: Progress::default(),
            extracting: Reading::Nothing,
            checked: 0.0,
            map: String::new(),
            defense: false,
        }
    }
}

pub(super) struct Menus {
    /// Taken out while it draws.
    pub kit: Option<Box<MenuKit>>,
    pub pictures: SkinPictures,
    pub showcase: Showcase,
    pub page: usize,
    pub sub: [usize; PAGES],
    pub shelf: Shelf,
    seen: View,
    /// The last frame of the menu; since when it goes away.
    seen_at: f64,
    left_at: Option<f64>,
    /// The last change was between two pages of the same tab.
    keeps_subtabs: bool,
    was_open: bool,
    shop_was_open: bool,
    escape: bool,
    holds_escape: bool,
    pub cursor: Cursor,

    pub settings_notice: (String, f64),
    pub crosshair_notice: String,
    /// Being read from the game: the buy menu waits for it.
    bought: String,
    filter: String,
    /// The maps in the data folder: their files and their names.
    maps: Vec<(String, String)>,
    maps_read: Option<f64>,
    drills: BTreeMap<String, (Vec<SavedDrill>, f64)>,
    /// The one being played or changed.
    pub drill_file: PathBuf,
    drill_notice: (String, f64),
    drill_shared: (PathBuf, f64),
    drill_to_delete: PathBuf,
    hit_sounds: HitSounds,
}

impl Menus {
    pub fn new(pictures: SkinPictures, showcase: Showcase) -> Self {
        Self {
            kit: None,
            pictures,
            showcase,
            page: MATCH,
            sub: [0; PAGES],
            shelf: Shelf::default(),
            seen: View::default(),
            seen_at: -9.0,
            left_at: None,
            keeps_subtabs: false,
            was_open: false,
            shop_was_open: false,
            escape: false,
            holds_escape: false,
            cursor: Cursor::Arrow,
            settings_notice: (String::new(), -99.0),
            crosshair_notice: String::new(),
            bought: String::new(),
            filter: String::new(),
            maps: Vec::new(),
            maps_read: None,
            drills: BTreeMap::new(),
            drill_file: PathBuf::new(),
            drill_notice: (String::new(), -99.0),
            drill_shared: (PathBuf::new(), -9.0),
            drill_to_delete: PathBuf::new(),
            hit_sounds: HitSounds::default(),
        }
    }
}

/// How a name is written for people: "first-room" is "First room".
pub(super) fn named(t: &str) -> String {
    let t = t.replace(['-', '_'], " ");
    let mut c = t.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

impl App {
    /// The drawings of the menu are those of the interface of the match, in a list of its own.
    pub(super) fn dress_menus(&mut self) {
        let Some(h) = &self.hud else { return };
        let art = h.art.beside();
        if let Some(k) = &mut self.menus.kit {
            k.art = art;
        } else {
            let clipboard = Box::new(String::new());
            self.menus.kit = Some(Box::new(MenuKit::new(art, clipboard)));
        }
    }

    /// Where codes are copied to and taken from. Until it is given one, only the menus see what is copied.
    pub fn set_clipboard(&mut self, c: Box<dyn Clipboard>) {
        if let Some(k) = &mut self.menus.kit {
            k.clipboard = c;
        }
    }

    /// Whoever has the window, for what only that can do.
    pub fn set_host(&mut self, h: Box<dyn Host>) {
        self.host = h;
    }

    /// Opens the menu in one of its pages, and there in one of its parts, or in the one that was open.
    pub fn open_page(&mut self, page: usize, sub: impl Into<Option<usize>>) {
        let page = page.min(PAGES - 1);
        self.menus.page = page;
        if let Some(s) = sub.into() {
            self.menus.sub[page] = s;
        }
        self.ui.menu_open = true;
    }

    /// What is open in the Collection.
    pub fn open_shelf(&mut self, shelf: Shelf) {
        self.menus.shelf = shelf;
    }

    /// The one the mouse has to have. None: it is not seen.
    pub fn cursor(&self) -> Option<Cursor> {
        let open = self.ui.menu_open || self.ui.shop_open;
        open.then_some(self.menus.cursor)
    }

    /// What the Escape key and the window going away do, before anything else of the frame.
    pub(super) fn read_window(&mut self, input: &Input) {
        let held = input.focused && input.down[ESCAPE];
        if held && !std::mem::replace(&mut self.menus.escape, held) {
            if self.ui.capture.take().is_some() || self.menus.holds_escape {
            } else if self.ui.shop_open {
                self.ui.shop_open = false;
            } else if let Some(h) = self.hud.as_mut().filter(|h| h.map_is_open()) {
                h.turn_map();
            } else {
                self.ui.menu_open = !self.ui.menu_open;
            }
        }
        self.menus.escape = held;
        if self.ui.focused && !input.focused {
            self.ui.menu_open = true;
            self.ui.shop_open = false;
            self.menus.holds_escape = false;
        }
        self.ui.focused = input.focused;
        // the main menu never closes: Escape goes back to its first page
        if self.level.is_menu && !self.ui.menu_open {
            self.ui.menu_open = true;
            self.menus.page = MATCH;
        }
    }

    /// A text of a menu takes what is typed.
    pub(super) fn menu_types(&self) -> bool {
        self.menus.kit.as_ref().is_some_and(|k| k.desk.typing())
    }

    fn cue(&mut self, which: HudSound) {
        if let Some(e) = self.hud.as_ref().and_then(|h| h.art.sound(which)) {
            self.menu_sound.play(e, 0.0, false);
        }
        self.cues.push(which);
    }

    /// Of what opened or closed in the last frame.
    pub(super) fn menu_sounds(&mut self) {
        let open = self.ui.menu_open;
        if !self.level.is_menu && open != self.menus.was_open {
            self.cue(if open {
                HudSound::PanelOpen
            } else {
                HudSound::PanelClose
            });
        }
        let shops = self.ui.shop_open && !open;
        if shops != self.menus.shop_was_open {
            self.cue(if shops {
                HudSound::ShopOpen
            } else {
                HudSound::ShopClose
            });
        }
        (self.menus.was_open, self.menus.shop_was_open) = (open, shops);
    }

    pub(super) fn draw_menus(&mut self, input: &Input) {
        let Some(mut kit) = self.menus.kit.take() else {
            return;
        };
        let (w, h) = self.v.screen_size();
        let open = self.ui.menu_open || self.ui.shop_open;
        kit.desk.line = 16.0 * self.dpi;
        // from the window to the screen of the resolution in use
        let window = self.v.window_size();
        let scale = [w / window.0, h / window.1];
        kit.desk
            .begin(input, scale, open, [w, h], self.clock.gap as f32);
        if self.ui.shop_open && !self.ui.menu_open && self.has_weapons {
            self.draw_shop(&mut kit);
        }
        let edited = self.fight.rhythm.as_mut().filter(|r| r.is_editing());
        if let Some(r) = edited {
            let (v, settings) = (&mut self.v, &mut self.settings);
            if r.draw_editor(v, &mut kit, settings, &*self.host, self.time) {
                self.ui.menu_open = false;
            }
        } else if self.ui.menu_open {
            self.draw_menu(&mut kit);
        }
        kit.desk.end();
        kit.tidy();
        self.menus.holds_escape = kit.desk.any_popup() || kit.desk.typing();
        self.menus.cursor = kit.cursor();
        for c in std::mem::take(&mut kit.said) {
            self.cue(c);
        }
        self.menus.kit = Some(kit);
    }

    pub(super) fn poll_extraction(&mut self) {
        let c = &mut self.carried;
        if c.extracting != Reading::Now || self.time - c.checked <= 0.5 {
            return;
        }
        c.checked = self.time;
        c.extracting = c.extractor.check();
        if let Some(p) = crate::weapons::skins::progress(c.extractor.log()) {
            c.extraction = p;
        }
        if c.extracting == Reading::Done {
            self.skins.clear();
        }
    }
}
