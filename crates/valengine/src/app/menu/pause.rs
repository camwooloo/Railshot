//! The menu over the match, which is also the main menu: the bar with its pages, and the page of the match itself. Each other page has a
//! file of its own.
use super::kit::{MenuKit, UNDER_SUBTABS, bone};
use super::rows::span;
use super::{
    COLLECTION, CONTROLS, CROSSHAIR, DEATHMATCH, GENERAL, MATCH, Next, VIDEO, View, named,
};
use crate::app::{App, KNIFE};
use crate::bots::BotGun;
use crate::modes::ranks::RANKS;
use crate::ui::game::art::{Face, HudSound};
use std::path::PathBuf;

/// How much of the match the room hides.
const COVER: f32 = 0.95;
/// What was seen goes away before what was chosen comes.
const LEAVES: f64 = 0.07;
const PAGES: [(&str, &str); 7] = [
    ("Match", "page_match"),
    ("Weapons", "page_weapons"),
    ("General", "page_general"),
    ("Controls", "page_controls"),
    ("Crosshair", "page_crosshair"),
    ("Video", "page_video"),
    ("Sound", "page_sound"),
];

impl App {
    fn close_menu(&mut self) {
        if self.level.is_menu {
            self.menus.page = MATCH;
        } else {
            self.ui.menu_open = false;
        }
    }

    pub(super) fn draw_menu(&mut self, kit: &mut MenuKit) {
        let main = self.level.is_menu;
        // the room is behind it; over a match, some of the match is still seen
        kit.begin("menu", 0.0);
        self.menus.showcase.begin_page(COVER);
        let mut names = PAGES;
        if main {
            names[MATCH].0 = "Play";
        }
        let (over, title) = self.what_is_played();
        if kit.bar_of_pages(over, &title, &names, &mut self.menus.page) {
            self.ui.capture = None;
        }
        // apart from the page: it stays where it is when the page changes
        let (text, sign, by) = if main {
            ("Leave", "sign_leave", 0)
        } else {
            let back = kit.foot(0, "Back to the game", "sign_back", true);
            if back {
                self.close_menu();
            }
            ("Leave the game", "sign_leave", 1)
        };
        if kit.foot(by, text, sign, false) {
            kit.ask("quit");
        }
        let m = &self.menus;
        // among the weapons, it says what is open
        let inside = m.page == COLLECTION && (!m.shelf.weapon.is_empty() || m.shelf.agents);
        let place = match &m.shelf {
            s if inside && s.agents => "Agents".into(),
            s if inside && s.weapon == KNIFE => "Knife".into(),
            s if inside => named(&s.weapon),
            _ => names[m.page].0.to_string(),
        };
        if kit.page_title(&place, inside) {
            self.menus.shelf.weapon.clear();
            self.menus.shelf.agents = false;
        }
        self.quit_question(kit);

        let now = self.time;
        let m = &mut self.menus;
        let wanted = View {
            page: m.page,
            sub: m.sub,
            shelf: m.shelf.clone(),
        };
        let same = wanted.key() == m.seen.key();
        if now - m.seen_at > 0.1 || same || m.left_at.is_some_and(|t| now - t >= LEAVES) {
            if same && m.left_at.is_some() {
                m.keeps_subtabs = false;
            }
            m.seen = wanted.clone();
            m.left_at = None;
        } else if m.left_at.is_none() {
            m.left_at = Some(now);
            m.keeps_subtabs = wanted.whole() == m.seen.whole();
        }
        m.seen_at = now;
        let leaves = m.left_at;
        if leaves.is_some() {
            (m.page, m.sub, m.shelf) = (m.seen.page, m.seen.sub, m.seen.shelf.clone());
        }
        let current = m.page;
        if current != COLLECTION || m.shelf.weapon.is_empty() && !m.shelf.agents {
            m.showcase.forget_wallpaper();
        }
        let gone = leaves.map_or(0.0, |t| ((now - t) / LEAVES) as f32);
        kit.body(&m.seen.key(), false, gone, m.keeps_subtabs);
        kit.desk.off += u32::from(leaves.is_some());
        match current {
            MATCH if main => self.play_page(kit),
            MATCH => self.match_page(kit),
            COLLECTION => self.collection_page(kit),
            GENERAL => self.general_page(kit),
            CONTROLS => self.controls_page(kit),
            CROSSHAIR => self.crosshair_page(kit),
            VIDEO => self.video_page(kit),
            _ => self.audio_page(kit),
        }
        if leaves.is_some() {
            kit.desk.off -= 1;
            let m = &mut self.menus;
            (m.page, m.sub, m.shelf) = (wanted.page, wanted.sub, wanted.shelf);
        } else if let Some(k) = kit.picked() {
            self.menus.sub[current] = k;
        }
        let line = self.reading_line();
        if !line.is_empty() {
            let at = [kit.page_left(), 1048.0];
            (kit.art).text(Face::Regular, 9.0, at, &line, bone(0.5));
        }
        kit.end();
    }

    /// Leaves this place.
    pub(super) fn go(&mut self, kit: &mut MenuKit, map: &str, drill: Option<PathBuf>) {
        if map != "Menu" {
            // it goes on while the place opens
            kit.say(HudSound::MapEntered);
        }
        if let Some(e) = &mut self.editor {
            e.save();
        }
        self.next = Some(Next {
            map: map.into(),
            drill,
        });
        self.quit = true;
    }

    fn restart_match(&mut self) {
        self.back_to_start();
        self.step_time = 0.0;
        self.ui.menu_open = false;
        if self.weapon.is_ready() {
            self.weapon.reset();
        }
        if let Some(r) = &mut self.fight.rhythm {
            r.restart();
        }
        self.clear_kills();
        self.restart_bots();
    }

    /// For the head of the bar.
    fn what_is_played(&self) -> (&'static str, String) {
        let edits = self.editor.is_some();
        let title = if self.level.is_menu {
            return ("Railshot", "Shooter".into());
        } else if edits || self.fight.drill.is_some() && self.deathmatch().is_none() {
            named(&self.drill_title)
        } else if self.fight.rhythm.is_some() {
            "Rhythm".into()
        } else if self.level.is_skins_range {
            "Shooting range".into()
        } else {
            named(&self.level.name)
        };
        let what = match self.deathmatch() {
            _ if edits => "Editing",
            Some(_) => "Deathmatch on",
            None => "Playing",
        };
        (what, title)
    }

    /// The column of buttons: what can be done with the match as a whole.
    fn match_side(&mut self, kit: &mut MenuKit) {
        if self.editor.is_none() && kit.side("RESTART") {
            self.restart_match();
        }
        // the page with every map belongs to a folder of them
        if !self.options.own_weapons && kit.side("CHANGE MODE") {
            self.go(kit, "Menu", None);
        }
    }

    pub(super) fn quit_question(&mut self, kit: &mut MenuKit) {
        let text = "Back to Railshot. Your settings and your weapons are kept.";
        if kit.confirm("quit", "LEAVE THE GAME", text, "LEAVE", None) {
            self.quit = true;
        }
    }

    fn match_page(&mut self, kit: &mut MenuKit) {
        self.match_side(kit);
        if !self.has_weapons {
            return;
        }
        let drills = self.takes_drills();
        let names: &[&str] = if drills {
            &["ATTACK", "DEFENSE", "DEATHMATCH", "OPTIONS", "SKIN TEST"]
        } else if self.fight.rhythm.is_some() {
            &["SONGS", "SKIN TEST"]
        } else if self.level.is_skins_range {
            &["BOTS", "SKIN TEST"]
        } else {
            &["SKIN TEST"]
        };
        let last = names.len() - 1;
        let sub = self.menus.sub[MATCH].min(last);
        self.menus.sub[MATCH] = sub;
        kit.subtabs(names, sub);
        if sub == last {
            return self.skin_test_rows(kit);
        }
        if sub == DEATHMATCH {
            return self.deathmatch_page(kit);
        }
        if sub == 3 {
            kit.begin_list("options", UNDER_SUBTABS);
            kit.section("DRILLS");
            self.drill_rows(kit);
            return kit.end_list();
        }
        if let Some(r) = &mut self.fight.rhythm {
            if r.draw_songs(kit, &mut self.settings, &*self.host, self.time) {
                self.ui.menu_open = false;
            }
            return;
        }
        if drills {
            return self.drills_page(kit);
        }
        kit.begin_list("match", UNDER_SUBTABS);
        self.range_rows(kit);
        kit.end_list();
    }

    /// What whoever plays chooses, in any drill.
    fn drill_rows(&mut self, kit: &mut MenuKit) {
        let s = &mut self.settings;
        let ranks = RANKS.each_ref().map(|r| r.name);
        let (mut rank, mut ammo) = (s.bots_rank as usize, s.drill_ammo as usize);
        if kit.dropdown("Difficulty of the Bots", &mut rank, &ranks, None, &[]) {
            s.bots_rank = rank as f32;
        }
        let ways = [
            "Endless magazine",
            "Endless, with reloading",
            "As in a match",
        ];
        if kit.dropdown("Ammo", &mut ammo, &ways, None, &[]) {
            s.drill_ammo = ammo as f32;
        }
        let mut heal = s.heal_on_kill as usize;
        let hint = "By mode: defense drills heal on each kill and attack drills do not.";
        if kit.dropdown(
            "Heal on Kill",
            &mut heal,
            &["By mode", "On", "Off"],
            Some(hint),
            &[],
        ) {
            s.heal_on_kill = heal as f32;
        }
        self.ability_row(kit);
        let s = &mut self.settings;
        kit.on_off_number("Bots Shoot Back", &mut s.bots_shoot, None);
        kit.on_off_number("Armor", &mut s.bots_armor, None);
        kit.on_off_number(
            "Headshot Only",
            &mut s.headshot_only,
            Some("Only headshots deal damage to bots."),
        );
        kit.on_off_number("Show Hitboxes", &mut s.bots_hitboxes, None);
    }

    fn ability_row(&mut self, kit: &mut MenuKit) {
        let hint =
            "Off, abilities are spent and recharge as they do in a match. On, they never run out.";
        let on = &mut self.settings.endless_abilities;
        kit.on_off_number("Infinite Abilities", on, Some(hint));
    }

    fn range_rows(&mut self, kit: &mut MenuKit) {
        kit.section("BOTS");
        let mut guns = vec!["Random"];
        guns.extend(BotGun::all().iter().map(|g| g.name()));
        let mut gun = (self.settings.bots_gun as i32 + 1) as usize;
        if gun >= guns.len() {
            gun = 0; // who isn't there is anybody
        }
        if kit.dropdown("Weapon", &mut gun, &guns, None, &[]) {
            self.settings.bots_gun = gun as f32 - 1.0;
            self.restart_bots();
        }
        let s = &mut self.settings;
        kit.on_off_number("Armor", &mut s.bots_armor, None);
        kit.on_off_number(
            "Headshot Only",
            &mut s.headshot_only,
            Some("Only headshots deal damage to bots."),
        );
        kit.on_off_number("Show Hitboxes", &mut s.bots_hitboxes, None);
        self.ability_row(kit);
    }

    /// What some skins react to, without playing a whole match.
    fn skin_test_rows(&mut self, kit: &mut MenuKit) {
        let knife = self.hand == 2;
        kit.begin_list("skin test", UNDER_SUBTABS);
        kit.section("KILLS");
        let hint =
            "After the ace, the next kill is the first again. Off: the kills keep counting up.";
        let loops = &mut self.settings.loop_kills;
        kit.on_off_number("Loop Kills From 1 to 5", loops, Some(hint));
        let ready = if knife {
            self.knife.is_ready()
        } else {
            self.weapon.is_ready()
        };
        if ready {
            let name = "Simulate a kill with what is in the hand";
            match kit.actions(name, "", &["KILL", "HEADSHOT", "RESET"], 0) {
                Some(2) => self.clear_kills(),
                Some(which) => {
                    self.ui.menu_open = false;
                    let look = self.fight.look.as_mut();
                    self.fight.victim = look.and_then(|l| l.agents.any_portrait().cloned());
                    self.celebrate_kill(knife, which == 1, false);
                }
                None => {}
            }
        }
        kit.section("MATCH STATE THAT SOME SKINS REACT TO");
        let mut q = self.weapon.game.clone();
        kit.on_off("MVP: Leading in Kills", &mut q.mvp, None);
        kit.on_off("Round Has Started", &mut q.started, None);
        kit.on_off("Next Kill Is the Last of the Round", &mut q.last, None);
        kit.slider_whole(
            "Kills in the Match",
            &mut q.total,
            &span(0.0, 40.0, 0),
            None,
        );
        kit.slider_whole(
            "Kills This Round",
            &mut q.in_round,
            &span(0.0, 10.0, 0),
            None,
        );
        self.tell_match(|m| *m = q);
        kit.end_list();
    }
}
