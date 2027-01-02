//! The page for the tactical shooter: where its maps and weapons are, and which place to open. The game itself is in `app/shooting.rs`.

use super::widgets::{self as w, Kind};
use super::{Action as Do, Editor};
use crate::shooter;
use egui::{Rect, Sense, Ui, pos2, vec2};
use railshot_front::look::{self, icon};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The person shows where ValEngine is.
    Folder,
    /// A map, or one of the rooms.
    Open(String),
    /// The open scene with our own weapons, which needs no folder.
    Ours(With),
    /// Our own map, the same way.
    Terracotta(With),
}

/// What the person chose for playing with our own weapons.
#[derive(Clone, Debug, PartialEq)]
pub struct With {
    /// Each against all, instead of a few bots in a free game.
    pub deathmatch: bool,
    pub bots: u32,
    /// How good the bots are, from 0.
    pub rank: u32,
    pub goal: u32,
    /// For every weapon. None: what each wore the last time, and without letters none at all.
    pub skin: Option<String>,
}

impl With {
    /// The open scene, played this way.
    pub fn start(self) -> shooter::Start {
        let With { deathmatch, bots, rank, goal, skin } = self;
        shooter::Start { map: shooter::SCENE.into(), ours: true, deathmatch, bots, rank: Some(rank), goal: Some(goal), skin, ..Default::default() }
    }
}

const BOTS: f32 = 4.0;
/// Bronze, who leaves somebody new some time to react.
const RANK: u32 = 1;
const KILLS: f32 = 40.0;

#[derive(Default)]
pub struct Page {
    /// The folder of ValEngine and the maps in it, and when that was looked at.
    known: Option<(PathBuf, Vec<String>)>,
    looked: Option<f64>,
    pub said: Option<Result<String, String>>,
    /// How many bots there are. None: as many as usual.
    bots: Option<f32>,
    /// A few bots and no match. Otherwise a deathmatch.
    free: bool,
    rank: Option<u32>,
    kills: Option<f32>,
    skin: Option<String>,
}

impl Page {
    /// Look again at once.
    pub fn forget(&mut self) {
        self.looked = None;
    }
    fn with(&self) -> With {
        With {
            deathmatch: !self.free,
            bots: self.bots.unwrap_or(BOTS) as u32,
            rank: self.rank.unwrap_or(RANK),
            goal: self.kills.unwrap_or(KILLS) as u32,
            skin: self.skin.clone(),
        }
    }
    /// As if somebody had chosen a folder.
    #[cfg(test)]
    pub fn example(&mut self) {
        self.looked = Some(f64::INFINITY);
        self.known = Some((PathBuf::from("Games/ValEngine"), ["Ascent", "Split", "Haven"].map(String::from).to_vec()));
    }
}

impl Editor {
    pub(super) fn shooter_page(&mut self, ui: &mut Ui, body: Rect, skins: &[String], actions: &mut Vec<Do>) {
        let (c, time) = (self.colours, self.time);
        let page = &mut self.shooter;
        if page.looked.is_none_or(|t| time - t > 5.0) {
            page.looked = Some(time);
            page.known = shooter::known_folder().and_then(|f| shooter::maps_of(&f).ok().map(|m| (f, m)));
        }
        let wide = (body.width() * 0.44).clamp(360.0, 560.0);
        let left = Rect::from_min_size(body.min, vec2(wide, body.height()));
        let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
        w::float(ui, &c, left, 24.0);
        w::column(ui, "shooter", left.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let g = look::galley(ui.painter(), "A tactical shooter, ready to play", 27.0, 650.0, c.ink, ui.available_width());
            let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(q.min, g, c.ink);
            w::about(ui, &c, "Precise movement, recoil, bots, drills with their own editor, skins with their animations, and every setting that such a game needs. It is ValEngine, rewritten in Rust inside Railshot.");
            ui.add_space(4.0);
            if w::wide(ui, &c, "Play the open scene", Some(icon::SCENE), if page.known.is_some() { Kind::Plain } else { Kind::Hot }) {
                actions.push(Do::Shooter(Ask::Ours(page.with())));
            }
            w::about(ui, &c, "With the weapons of Railshot: ten guns and a knife, and bots to shoot at. They belong to nobody else, so you can make your own games with them.");
            w::choice(ui, &c, "Play", &mut page.free, &[(false, "Deathmatch"), (true, "Free")]);
            if page.free {
                let mut bots = page.bots.unwrap_or(BOTS);
                if w::slider(ui, &c, "Bots", "How many there are at the same time. They come back after a moment.", &mut bots, (0.0, 10.0), "", Some(BOTS)) {
                    page.bots = Some(bots.round());
                }
            } else {
                let mut kills = page.kills.unwrap_or(KILLS);
                if w::slider(ui, &c, "Kills to win", "You against thirteen bots, each against all. Nobody can hurt you in the first seconds of each life. Places too small for it are played freely.", &mut kills, (5.0, 100.0), "", Some(KILLS)) {
                    page.kills = Some(kills.round());
                }
            }
            let ranks: Vec<_> = shooter::ranks().map(|r| (r.to_string(), String::new())).collect();
            let now = ranks.get(page.rank.unwrap_or(RANK) as usize).map_or("", |r| &r.0);
            if let Some(k) = w::list(ui, &c, "Bots play like", "How fast they react and how well they aim, from Iron to Radiant.", now, &ranks) {
                page.rank = Some(k as u32);
            }
            let first = [("As the last time", None), ("None", Some(""))].map(|(n, k)| (n.to_string(), k.map(String::from)));
            let all: Vec<_> = first.into_iter().chain(skins.iter().map(|s| (w::spoken(s), Some(s.clone())))).collect();
            let now = all.iter().find(|a| a.1 == page.skin).map_or("", |a| &a.0);
            let names: Vec<_> = all.iter().map(|a| (a.0.clone(), String::new())).collect();
            if let Some(k) = w::list(ui, &c, "Skin", "For all guns and the knife, each with its own way to draw, load and look at them. In the shooter, the collection of its main menu gives every weapon one of its own.", now, &names) {
                page.skin = all[k].1.clone();
            }
            ui.add_space(4.0);
            if page.known.is_some() {
                if w::wide(ui, &c, "Open its main menu", Some(icon::PLAY), Kind::Hot) {
                    actions.push(Do::Shooter(Ask::Open(shooter::MENU.into())));
                }
                if w::wide(ui, &c, "The open scene with the folder's weapons", Some(icon::SCENE), Kind::Plain) {
                    actions.push(Do::Shooter(Ask::Open(shooter::SCENE.into())));
                }
                if w::wide(ui, &c, "Try skins on the range", Some(icon::LOOK), Kind::Plain) {
                    actions.push(Do::Shooter(Ask::Open("Skins".into())));
                }
                if w::wide(ui, &c, "Shoot to music", Some(icon::MUSIC), Kind::Plain) {
                    actions.push(Do::Shooter(Ask::Open("Rhythm".into())));
                }
                if w::wide(ui, &c, "Use another folder", Some(icon::FOLDER), Kind::Plain) {
                    actions.push(Do::Shooter(Ask::Folder));
                }
            } else {
                w::about(ui, &c, "If you have ValEngine, show Railshot the folder that it is in, once. Then its maps, weapons, skins and sounds can be played here too.");
                if w::wide(ui, &c, "Choose the folder of ValEngine", Some(icon::FOLDER), Kind::Plain) {
                    actions.push(Do::Shooter(Ask::Folder));
                }
            }
            match &page.said {
                Some(Err(e)) => w::about(ui, &c, &format!("That did not work: {e}.")),
                Some(Ok(s)) => w::about(ui, &c, s),
                None => {}
            }
            if let Some((f, _)) = &page.known {
                ui.add_space(4.0);
                w::label(ui, &c, "Folder");
                w::about(ui, &c, &f.display().to_string());
            }
            ui.add_space(4.0);
            w::about(ui, &c, "What is in that folder stays on your PC. Railshot never copies it into a project or an exported game.");
        });
        w::float(ui, &c, right, 24.0);
        w::column(ui, "shooter maps", right.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            w::title(ui, &c, "Maps");
            let (q, _) = ui.allocate_exact_size(vec2(ui.available_width(), (ui.available_width() * 0.5).min(300.0)), Sense::hover());
            let a = w::tap(ui, "Terracotta", q);
            if let Some(t) = look::theme_picture(ui.ctx(), "terracotta") {
                look::picture(ui.painter(), t, q, 20.0, egui::Color32::WHITE);
            }
            look::focus(ui.painter(), &a, q, 20.0);
            if w::wide(ui, &c, "Terracotta, a map of our own", Some(icon::PLAY), Kind::Plain) || a.clicked() {
                actions.push(Do::Shooter(Ask::Terracotta(page.with())));
            }
            w::about(ui, &c, "Two goals, three ways into each, and a raised middle. It opens as a scene, so you can change everything about it. An AI can draw you another one from a few lines of text.");
            ui.add_space(4.0);
            match page.known.as_ref().map(|k| &k.1[..]) {
                None => w::about(ui, &c, "Those of ValEngine show up here once its folder is chosen."),
                Some([]) => w::about(ui, &c, "There is no map in this folder yet. The skins range works without one."),
                Some(maps) => {
                    for m in maps {
                        if w::wide(ui, &c, &shooter::spoken(m), Some(icon::SCENE), Kind::Plain) {
                            actions.push(Do::Shooter(Ask::Open(m.clone())));
                        }
                    }
                }
            }
        });
    }
}
