//! What a scene says about its game when that is a tactical shooter, in the settings of the scene. The game itself is in `app/shooting.rs`.

use super::widgets::{self as w, Kind, Palette};
use super::Action;
use crate::doc::Doc;
use crate::shooter::{self, First, Mode};
use egui::Ui;
use railshot_front::look::icon;

/// Beside the scene that Play opens.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Targets that stand still, and all weapons.
    Range,
}

pub fn settings(ui: &mut Ui, c: &Palette, doc: &mut Doc, actions: &mut Vec<Action>) {
    let mut on = doc.scene.shooter.is_some();
    if w::switch(ui, c, "Play it as a tactical shooter", "Play opens this scene with precise movement, recoil, abilities, a shop, a minimap and bots that find their way by themselves", &mut on) {
        doc.edit_shooter(on.then(Default::default));
    }
    let Some(old) = doc.scene.shooter.clone() else { return };
    let mut r = old.clone();
    w::choice(ui, c, "Game", &mut r.mode, &[(Mode::Rounds, "Plant and defuse"), (Mode::Deathmatch, "Deathmatch"), (Mode::Free, "Free")]);
    let slide = |ui: &mut Ui, name: &str, hint: &str, v: &mut u32, range: (f32, f32), usual: f32| {
        let mut now = *v as f32;
        if w::slider(ui, c, name, hint, &mut now, range, "", Some(usual)) {
            *v = now.round() as u32;
        }
    };
    match r.mode {
        Mode::Rounds => {
            w::about(ui, c, "You and four bots against five. One side plants a charge at a goal, the other one stops that. Rounds pay money for the shop, and the sides swap at half time.");
            slide(ui, "Rounds to win", "Whoever has so many first wins the match", &mut r.rounds, (2.0, 13.0), 5.0);
            w::choice(ui, c, "You begin", &mut r.side, &[(First::Chance, "By chance"), (First::Attack, "Attacking"), (First::Defend, "Defending")]);
        }
        Mode::Deathmatch => slide(ui, "Kills to win", "You against thirteen bots, each against all. Places too small for it are played freely", &mut r.kills, (5.0, 100.0), 40.0),
        Mode::Free => slide(ui, "Bots", "How many there are at the same time. They come back after a moment", &mut r.bots, (0.0, 10.0), 4.0),
    }
    let ranks: Vec<_> = shooter::ranks().map(|r| (r.to_string(), String::new())).collect();
    if let Some(k) = w::list(ui, c, "Bots play like", "How fast they react and how well they aim", &r.rank, &ranks) {
        r.rank = ranks[k].0.clone();
    }
    let skins = doc.skins.names();
    let all: Vec<_> = [("As the last time".to_string(), String::new())].into_iter().chain(skins.iter().map(|s| (w::spoken(s), String::new()))).collect();
    let now = if r.skin.is_empty() { all[0].0.clone() } else { w::spoken(&r.skin) };
    if let Some(k) = w::list(ui, c, "Skin", "For all guns and the knife, each with its own way to draw, load and look at them. In the game, the page Weapons of its menu gives every weapon one of its own", &now, &all) {
        r.skin = k.checked_sub(1).map_or(String::new(), |k| skins[k].clone());
    }
    w::about(ui, c, "Whoever plays can change all of it in the menu on Escape. Goals are the letters A, B and C of a map, or objects called goal A. Objects called spawn attackers and spawn defenders say where the sides start, and place Market gives a place its name on the map.");
    if w::wide(ui, c, "Shooting range", Some(icon::LOOK), Kind::Plain) {
        actions.push(Action::Shooter(Ask::Range));
    }
    if r != old {
        doc.edit_shooter(Some(r));
    }
}
