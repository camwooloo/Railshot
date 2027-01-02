//! The drills made in the editor: their list in the menu, and how they go from one person to another.
use super::MATCH;
use super::kit::{MenuKit, UNDER_SUBTABS};
use super::main_menu::map_title;
use super::rows::{Span, span};
use crate::app::App;
use crate::drills::code::{read_drill_code, write_drill_code};
use crate::drills::plan::{
    DrillPlan, SavedDrill, new_drill_file, regions_of, saved_drills, site_title,
};
use crate::settings::keys::{Action, key_name};
use crate::spike::Spike;
use std::path::{Path, PathBuf};

impl App {
    pub(super) fn drills_folder(&self) -> PathBuf {
        let data = &self.options.data;
        data.parent().unwrap_or(data).join("drills")
    }

    fn tell_of_drills(&mut self, text: &str) {
        self.menus.drill_notice = (text.into(), self.time);
    }

    pub(super) fn drill_news(&self) -> Option<String> {
        let (text, at) = &self.menus.drill_notice;
        (!text.is_empty() && self.time - at < 10.0).then(|| text.clone())
    }

    pub(super) fn drills_of(&mut self, map: &str) -> &[SavedDrill] {
        let time = self.time;
        let old = (self.menus.drills.get(map)).is_none_or(|l| time - l.1 > 1.0);
        if old {
            let list = saved_drills(&self.drills_folder(), map);
            self.menus.drills.insert(map.into(), (list, time));
        }
        &self.menus.drills[map].0
    }

    pub(super) fn share_drill(&mut self, kit: &mut MenuKit, file: &Path) {
        let Some(plan) = DrillPlan::load(file) else {
            return self.tell_of_drills("Could not read this drill.");
        };
        if plan.spots.is_empty() {
            return self.tell_of_drills("Mark where the bots may be before sharing it.");
        }
        kit.clipboard.write(&write_drill_code(&plan));
        self.menus.drill_shared = (file.into(), self.time);
        self.tell_of_drills(&format!(
            "Code of \"{}\" copied. Your friend copies it too and chooses Import drill code.",
            plan.full_title()
        ));
    }

    /// Of the code in the clipboard.
    pub(super) fn import_drill(&mut self, kit: &mut MenuKit) -> Option<DrillPlan> {
        let copied = kit.clipboard.read().unwrap_or_default();
        if copied.is_empty() {
            self.tell_of_drills("Copy a drill code first: it is taken from the clipboard.");
            return None;
        }
        let plan = match read_drill_code(&copied) {
            Ok(p) => p,
            Err(why) => {
                self.tell_of_drills(why);
                return None;
            }
        };
        let place = map_title(&plan.map);
        let code = write_drill_code(&plan);
        let folder = self.drills_folder();
        let same = |d: &SavedDrill| {
            DrillPlan::load(&d.file).is_some_and(|had| write_drill_code(&had) == code)
        };
        if let Some(d) = saved_drills(&folder, &plan.map).into_iter().find(same) {
            self.tell_of_drills(&format!("You already have \"{}\", in {place}.", d.title));
            return Some(plan);
        }
        if plan.save(&new_drill_file(&folder)).is_err() {
            self.tell_of_drills("Could not save it in the drills folder.");
            return None;
        }
        self.menus.drills.clear();
        let side = if plan.defense { "DEFENSE." } else { "ATTACK." };
        let map = self.options.data.join(format!("{}.map", plan.map));
        let later = if map.exists() {
            ""
        } else {
            " It shows up when you have that map."
        };
        let title = plan.full_title();
        self.tell_of_drills(&format!("\"{title}\" imported, in {place}, {side}{later}"));
        Some(plan)
    }

    fn new_drill(&mut self, defense: bool) {
        let side = if defense { "defense" } else { "attack" };
        let plan = DrillPlan {
            defense,
            title: format!("New {side} drill"),
            map: self.level.name.clone(),
            start: self.player.pos,
            yaw: self.yaw,
            ..Default::default()
        };
        let file = new_drill_file(&self.drills_folder());
        if plan.save(&file).is_err() {
            return self.tell_of_drills("Could not save it in the drills folder.");
        }
        self.edit_drill(&file);
    }

    fn save_plan(&mut self) {
        if let Some(e) = &mut self.editor {
            e.save();
        }
    }

    /// While a drill is being made: what it is called, and how it is played.
    fn editor_page(&mut self, kit: &mut MenuKit) {
        let file = self.menus.drill_file.clone();
        if kit.side("BACK TO EDITING") {
            self.ui.menu_open = false;
        }
        if kit.side("PLAY THE DRILL") {
            self.save_plan();
            self.play_drill(&file);
            return;
        }
        if kit.side("LEAVE THE EDITOR") {
            self.save_plan();
            return self.leave_drill();
        }
        if kit.side("COPY DRILL CODE") {
            self.save_plan();
            self.share_drill(kit, &file);
        }
        if let Some(t) = self.drill_news() {
            kit.side_text(&t);
        }
        if let Some(e) = &mut self.editor
            && plan_rows(kit, &mut e.plan)
        {
            e.save();
            self.drill_title = e.plan.full_title();
        }
    }

    pub(super) fn drills_page(&mut self, kit: &mut MenuKit) {
        if self.editor.is_some() {
            return self.editor_page(kit);
        }
        let defense = self.menus.sub[MATCH] == 1;
        if self.fight.drill.is_some() && self.deathmatch().is_none() {
            let file = self.menus.drill_file.clone();
            if kit.side("EDIT THIS DRILL") {
                self.edit_drill(&file);
                return;
            }
            if kit.side("COPY DRILL CODE") {
                self.share_drill(kit, &file);
            }
            if kit.side("LEAVE THE DRILL") {
                self.leave_drill();
                self.ui.menu_open = false;
                return;
            }
            let key = key_name(self.settings.keys.of(Action::Restart)[0]);
            kit.side_text(&format!("{key} starts it again and F6 goes to the editor."));
        } else {
            let name = if defense {
                "NEW DEFENSE DRILL"
            } else {
                "NEW ATTACK DRILL"
            };
            if kit.side(name) {
                return self.new_drill(defense);
            }
            if kit.side("IMPORT DRILL CODE")
                && let Some(fresh) = self.import_drill(kit)
                && fresh.map == self.level.name
            {
                self.menus.sub[MATCH] = usize::from(fresh.defense);
            }
            kit.side_text("A new drill starts where you are standing. Share copies the code of a drill, and Import adds the one you copied from a friend.");
        }
        if let Some(t) = self.drill_news() {
            kit.side_text(&t);
        }
        self.drill_list(kit, self.menus.sub[MATCH] == 1);
    }

    /// The ones of a side, in a section for each site.
    fn drill_list(&mut self, kit: &mut MenuKit, defense: bool) {
        let map = self.level.name.clone();
        let all = self.drills_of(&map).to_vec();
        let (mut plays, mut edits) = (None, None);
        let name = if defense { "defense" } else { "attack" };
        kit.begin_list(name, UNDER_SUBTABS);
        let mut site = None;
        for d in all.iter().filter(|d| d.defense == defense) {
            let now = site_title(&d.site);
            if site.as_ref() != Some(&now) {
                kit.section(&now);
                site = Some(now);
            }
            let id = d.file.file_name().unwrap_or_default().to_string_lossy();
            kit.desk.push(&id);
            let off = if d.spots > 0 { 0 } else { 5 };
            let buttons = ["PLAY", "EDIT", "SHARE", "DELETE"];
            match kit.actions(&d.name, &d.size(), &buttons, off) {
                Some(0) => plays = Some(d.file.clone()),
                Some(1) => edits = Some(d.file.clone()),
                Some(2) => self.share_drill(kit, &d.file),
                Some(_) => {
                    self.menus.drill_to_delete.clone_from(&d.file);
                    kit.ask("delete drill");
                }
                None => {}
            }
            kit.desk.pop();
        }
        if site.is_none() {
            kit.section(if defense { "DEFENSE" } else { "ATTACK" });
            kit.note("None yet. Make one with the button on the left: fly over the map and click where each bot may be.");
        }
        kit.end_list();
        let gone = self.menus.drill_to_delete.clone();
        let doomed = all.iter().find(|d| d.file == gone);
        let title = doomed.map_or("", |d| &d.title);
        let text = format!("Delete \"{title}\" for good?");
        if kit.confirm("delete drill", "DELETE DRILL", &text, "DELETE", None)
            && !gone.as_os_str().is_empty()
        {
            if self.menus.drill_file == gone {
                self.leave_drill();
            }
            if std::fs::remove_file(&gone).is_err() {
                self.tell_of_drills("Could not delete it.");
            }
            self.menus.drill_to_delete.clear();
            self.menus.drills.clear();
        }
        if let Some(f) = plays {
            self.play_drill(&f);
        } else if let Some(f) = edits {
            self.edit_drill(&f);
        }
    }
}

/// What is being made in the editor. True: something changed.
fn plan_rows(kit: &mut MenuKit, plan: &mut DrillPlan) -> bool {
    let mut changed = false;
    kit.begin_list("plan", UNDER_SUBTABS);
    kit.section("DRILL");
    let hint = "Name it after the place you hold: each defense drill is of a single one.";
    let hint = plan.defense.then_some(hint);
    kit.text_row("Name", &mut plan.title, 63, "", hint);
    changed |= kit.is_settled();
    let mut regions = regions_of(&plan.map);
    regions.push(""); // others
    let names: Vec<String> = regions.iter().map(|r| site_title(r)).collect();
    let mut region = (regions.iter().position(|r| *r == plan.site)).unwrap_or(regions.len());
    let hint =
        "The part of the map it trains, under which it is listed. OTHERS is for anything else.";
    if kit.dropdown("Region", &mut region, &names, Some(hint), &[]) {
        plan.site = regions[region].into();
        changed = true;
    }
    let seconds = |least, most, decimals| Span {
        unit: " s",
        ..span(least, most, decimals)
    };
    if plan.defense {
        let most = span(1.0, DrillPlan::MOST_AT_ONCE as f32, 0);
        kit.slider_whole("Bots at Once", &mut plan.at_once, &most, None);
        changed |= kit.is_settled();
        let name = "Seconds Between One and the Next";
        kit.slider(name, &mut plan.gap, &seconds(0.0, 10.0, 1), None);
        changed |= kit.is_settled();
        if plan.spike.is_some() {
            let most = span(1.0, DrillPlan::MOST_ENEMIES as f32, 0);
            kit.slider_whole("Bots Each Round", &mut plan.enemies, &most, None);
            changed |= kit.is_settled();
        }
    } else {
        let (least, most) = plan.bots();
        let hint = format!(
            "Of the places marked, how many have a bot in a round. Now it is {least} to {most} bots, of {} places, and never more than {}.",
            plan.spots.len(),
            DrillPlan::MOST_BOTS
        );
        let part = Span {
            unit: "%",
            ..span(5.0, 100.0, 0)
        };
        // the one that was moved pushes the other
        let name = "Places With a Bot Each Round: At Least";
        if kit.slider_whole(name, &mut plan.few, &part, Some(&hint)) {
            plan.many = plan.many.max(plan.few);
        }
        changed |= kit.is_settled();
        let name = "Places With a Bot Each Round: At Most";
        if kit.slider_whole(name, &mut plan.many, &part, None) {
            plan.few = plan.few.min(plan.many);
        }
        changed |= kit.is_settled();
        if plan.spike.is_none() {
            let time = Span {
                zero: Some("No limit"),
                ..seconds(0.0, 180.0, 0)
            };
            kit.slider_whole("Time", &mut plan.seconds, &time, None);
            changed |= kit.is_settled();
        }
    }
    if let Some(s) = &mut plan.spike {
        let hint = if plan.defense {
            "It is theirs: you win only by getting there and defusing it, even with everybody dead."
        } else {
            "It is yours: hold it until it explodes, or kill them all. They come to defuse it."
        };
        let time = seconds(DrillPlan::LEAST_FUSE, Spike::FUSE, 0);
        let name = "Seconds Until the Charge Explodes";
        kit.slider(name, &mut s.seconds, &time, Some(hint));
        changed |= kit.is_settled();
    }
    let mut note = String::from(if plan.defense {
        "Mark as many paths as you want: each bot takes one of them."
    } else {
        "Mark as many places as you want: each round draws some of them."
    });
    if plan.defense && plan.spike.is_none() {
        note += " They keep coming, always at this pace, until you leave.";
    }
    if plan.spike.is_none() {
        note += " In the map, G plants the charge where you point, on a bomb site.";
    }
    kit.note(&(note + " Everything is saved as you go."));
    kit.end_list();
    changed
}
