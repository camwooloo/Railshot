//! The page for the tactical shooter: how to play, and which place to open. The game itself is in `app/shooting.rs`.

use super::widgets::{self as w, Kind};
use super::{Action as Do, Editor};
use crate::shooter;
use egui::{Rect, Sense, Ui, pos2, vec2};
use railshot_front::look::{self, icon};

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The open scene becomes the map.
    Scene(With),
    /// Our own map, the same way.
    Terracotta(With),
    /// Targets that stand still, and all weapons.
    Range(With),
}

/// What the person chose for playing.
#[derive(Clone, Debug, PartialEq)]
pub struct With {
    pub mode: shooter::Mode,
    pub bots: u32,
    /// How good the bots are, from 0.
    pub rank: u32,
    pub goal: u32,
    /// For every weapon. None: what each wore the last time, and without letters none at all.
    pub skin: Option<String>,
}

impl With {
    pub fn start(self, map: &str) -> shooter::Start {
        let With { mode, bots, rank, goal, skin } = self;
        shooter::Start { bots, rank: Some(rank), goal: Some(goal), skin, ..shooter::Rules { mode, ..Default::default() }.start(map) }
    }
}

const BOTS: f32 = 4.0;
/// Bronze, who leaves somebody new some time to react.
const RANK: u32 = 1;
const KILLS: f32 = 40.0;

#[derive(Default)]
pub struct Page {
    pub said: Option<Result<String, String>>,
    /// How many bots there are. None: as many as usual.
    bots: Option<f32>,
    mode: shooter::Mode,
    rank: Option<u32>,
    kills: Option<f32>,
    skin: Option<String>,
}

impl Page {
    fn with(&self) -> With {
        With {
            mode: self.mode,
            bots: self.bots.unwrap_or(BOTS) as u32,
            rank: self.rank.unwrap_or(RANK),
            goal: self.kills.unwrap_or(KILLS) as u32,
            skin: self.skin.clone(),
        }
    }
}

impl Editor {
    pub(super) fn shooter_page(&mut self, ui: &mut Ui, body: Rect, skins: &[String], actions: &mut Vec<Do>) {
        let c = self.colours;
        let page = &mut self.shooter;
        let wide = (body.width() * 0.44).clamp(360.0, 560.0);
        let left = Rect::from_min_size(body.min, vec2(wide, body.height()));
        let right = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), body.max);
        w::float(ui, &c, left, 24.0);
        w::column(ui, "shooter", left.shrink(24.0), |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            let g = look::galley(ui.painter(), "A tactical shooter, ready to play", 27.0, 650.0, c.ink, ui.available_width());
            let (q, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(q.min, g, c.ink);
            w::about(ui, &c, "Precise movement, recoil, bots, abilities, a minimap and a large map on M, skins with their animations, and every setting that such a game needs. Everything in it is Railshot's own, so you can make your own games with it.");
            ui.add_space(4.0);
            if w::wide(ui, &c, "Play the open scene", Some(icon::SCENE), Kind::Hot) {
                actions.push(Do::Shooter(Ask::Scene(page.with())));
            }
            w::choice(ui, &c, "Play", &mut page.mode, &[(shooter::Mode::Rounds, "Plant and defuse"), (shooter::Mode::Deathmatch, "Deathmatch"), (shooter::Mode::Free, "Free")]);
            if page.mode == shooter::Mode::Free {
                let mut bots = page.bots.unwrap_or(BOTS);
                if w::slider(ui, &c, "Bots", "How many there are at the same time. They come back after a moment.", &mut bots, (0.0, 10.0), "", Some(BOTS)) {
                    page.bots = Some(bots.round());
                }
            } else if page.mode == shooter::Mode::Deathmatch {
                let mut kills = page.kills.unwrap_or(KILLS);
                if w::slider(ui, &c, "Kills to win", "You against thirteen bots, each against all. Nobody can hurt you in the first seconds of each life. Places too small for it are played freely.", &mut kills, (5.0, 100.0), "", Some(KILLS)) {
                    page.kills = Some(kills.round());
                }
            }
            let ranks: Vec<_> = shooter::ranks().map(|r| (r.to_string(), String::new())).collect();
            let now = ranks.get(page.rank.unwrap_or(RANK) as usize).map_or("", |r| &r.0);
            if let Some(k) = w::list(ui, &c, "Bots play like", "How fast they react and how well they aim.", now, &ranks) {
                page.rank = Some(k as u32);
            }
            let first = [("As the last time", None), ("None", Some(""))].map(|(n, k)| (n.to_string(), k.map(String::from)));
            let all: Vec<_> = first.into_iter().chain(skins.iter().map(|s| (w::spoken(s), Some(s.clone())))).collect();
            let now = all.iter().find(|a| a.1 == page.skin).map_or("", |a| &a.0);
            let names: Vec<_> = all.iter().map(|a| (a.0.clone(), String::new())).collect();
            if let Some(k) = w::list(ui, &c, "Skin", "For all guns and the knife, each with its own way to draw, load and look at them. The page Weapons of its menu, on Escape, gives every weapon one of its own.", now, &names) {
                page.skin = all[k].1.clone();
            }
            ui.add_space(4.0);
            if w::wide(ui, &c, "Shooting range", Some(icon::LOOK), Kind::Plain) {
                actions.push(Do::Shooter(Ask::Range(page.with())));
            }
            w::about(ui, &c, "Five targets that stand still, to try every weapon and skin.");
            match &page.said {
                Some(Err(e)) => w::about(ui, &c, &format!("That did not work: {e}.")),
                Some(Ok(s)) => w::about(ui, &c, s),
                None => {}
            }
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
            ui.add_space(12.0);
            w::title(ui, &c, "Your own maps");
            w::about(ui, &c, "Any scene can be one: build it, or let an AI draw it, and press Play the open scene. Its minimap is made from what people can walk on. To name a place on it, put an object there and call it place and the name, such as place Market.");
        });
    }
}
