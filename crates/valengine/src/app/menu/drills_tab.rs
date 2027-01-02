//! The drills made in the editor: their list in the menu, and how they go from one person to another.
use super::MATCH;
use super::kit::{MenuKit, UNDER_SUBTABS};
use super::main_menu::map_title;
use crate::app::App;
use crate::drills::code::{read_drill_code, write_drill_code};
use crate::drills::plan::{DrillPlan, SavedDrill, new_drill_file, saved_drills, site_title};
use crate::settings::keys::{Action, key_name};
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
            "Code of \"{}\" copied. Your friend copies it too and presses IMPORT DRILL CODE.",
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

    fn edit_drill(&mut self, _file: &Path) {}

    pub(super) fn drills_page(&mut self, kit: &mut MenuKit) {
        let defense = self.menus.sub[MATCH] == 1;
        if self.fight.drill.is_some() {
            let file = self.menus.drill_file.clone();
            if kit.side("EDIT THIS DRILL") {
                return self.edit_drill(&file);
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
            kit.side_text("A new drill starts where you are standing. SHARE copies the code of a drill, and IMPORT adds the one you copied from a friend.");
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
