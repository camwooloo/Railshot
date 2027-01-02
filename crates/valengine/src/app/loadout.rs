//! Weapons, skins and everything that is read from the game in the background.
use crate::app::jobs::Later;
use crate::app::{App, KNIFE, is_current, slot_of};
use crate::audio::surfaces::SurfaceSounds;
use crate::files;
use crate::modes::narration::KillFacts;
use crate::ui::game::art::{HudPack, HudSound};
use crate::ui::kill_banner::KillBanner;
use crate::weapons::hands::{VERSION, hands_file, load_agents, read_hands};
use crate::weapons::impacts::ImpactFile;
use crate::weapons::penetration::cross_walls;
use crate::weapons::skins::{Skin, load_skins, skin_file};
use crate::weapons::stats::{catalog, find_weapon, read_stats};
use crate::weapons::weapon::{Received, Weapon};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) const WEAPON: &[u8; 4] = b"TRAm";
pub(super) const SKIN: &[u8; 4] = b"TRAt";
pub(super) const IMPACTS: &[u8; 4] = b"TRIA";

/// What each weapon rolled when it was born, for the skins whose pieces vary: it stays until another one is bought or it changes skin.
#[derive(Clone, Debug, Default)]
pub(super) struct Born {
    color: String,
    grip: u32,
    side: u32,
}

/// A weapon or a skin that was asked for and is being read from the game.
#[derive(Clone, Debug, Default)]
pub(super) struct Request {
    pub weapon: String,
    pub color: String,
    pub skin_name: String,
    pub reading: bool,
    pub take: bool,
}

/// A file with the grips of a skin: each has its own, name.weapon, name~1.weapon...
fn grips(first: PathBuf) -> Vec<PathBuf> {
    let stem = first.file_stem().unwrap_or_default().to_os_string();
    let of = |i: usize| {
        let mut n = stem.clone();
        n.push(format!("~{i}.weapon"));
        first.with_file_name(n)
    };
    let more: Vec<_> = (1..8).map(of).take_while(|q| is_current(q, SKIN)).collect();
    std::iter::once(first).chain(more).collect()
}

impl App {
    pub(super) fn data_text(&self) -> String {
        self.options.data.to_string_lossy().into_owned()
    }

    pub(super) fn weapon_file(&self, name: &str) -> PathBuf {
        self.options.data.join(format!("{name}.weapon"))
    }

    pub fn skins_of(&mut self, weapon: &str) -> &[Skin] {
        let data = &self.options.data;
        self.skins
            .entry(weapon.into())
            .or_insert_with(|| load_skins(&data.join(format!("{weapon}.skins"))))
    }

    pub fn find_skin(&mut self, weapon: &str, color: &str) -> Option<Skin> {
        if color.is_empty() {
            return None;
        }
        (self.skins_of(weapon).iter().find(|k| k.color == color)).cloned()
    }

    pub(super) fn save_loadout(&self) {
        if !self.options.keeps {
            return;
        }
        // what was bought in a match is not what one likes to begin with
        let (all, wanted) = match &self.round.before {
            Some((all, wanted)) => (all, wanted),
            None => (&self.loadout, &self.wanted_weapon),
        };
        let other = &all[1 - slot_of(wanted)];
        let mut f = format!("weapon\t{wanted}\nother\t{other}\n");
        let _ = writeln!(f, "hands\t{}", self.agent);
        for (n, c) in self.skin_in_use.iter().filter(|s| !s.1.is_empty()) {
            let _ = writeln!(f, "{n}\t{c}");
        }
        let _ = files::save(&self.options.data.join("loadout.txt"), f.as_bytes());
    }

    /// A skin whose file was deleted, or is of another version, goes back to the common look: opening the game never reads skins, only
    /// choosing one does.
    fn read_saved_loadout(&mut self) {
        let file = self.options.data.join("loadout.txt");
        let text = std::fs::read(file).unwrap_or_default();
        for l in String::from_utf8_lossy(&text).lines() {
            let Some((n, c)) = l.split_once('\t') else {
                continue;
            };
            match n {
                "weapon" | "other" => {
                    if find_weapon(c).is_some() {
                        self.loadout[slot_of(c)] = c.into();
                        if n == "weapon" {
                            self.wanted_weapon = c.into();
                        }
                    }
                }
                "hands" => self.agent = c.into(),
                _ if find_weapon(n).is_some() || n == KNIFE => {
                    if let Some(k) = self.find_skin(n, c)
                        && is_current(&skin_file(&self.options.data, &k), SKIN)
                    {
                        self.skin_in_use.insert(n.into(), c.into());
                    }
                }
                _ => {}
            }
        }
    }

    pub fn worn(&self, weapon: &str) -> String {
        self.skin_in_use.get(weapon).cloned().unwrap_or_default()
    }

    /// What is in one of the places of the loadout comes to the hand.
    pub(super) fn take(&mut self, slot: usize) {
        let name = self.loadout[slot].clone();
        let color = self.worn(&name);
        self.use_weapon(&name, &color, true);
    }

    /// Weapon or skin change. Empty color: standard look. `take`: puts it in the hand, or else only the look changes.
    pub fn use_weapon(&mut self, n: &str, color: &str, take: bool) {
        let take = take && self.may_take(n);
        let data = self.options.data.clone();
        let k = self.find_skin(n, color);
        self.inventory = None;
        self.notice.clear();
        let color = k.as_ref().map_or("", |_| color).to_string();
        self.request = Request {
            weapon: n.into(),
            color: color.clone(),
            skin_name: k.as_ref().map_or(String::new(), |k| k.name.clone()),
            reading: false,
            take,
        };
        let data_text = self.data_text();
        let skin_path = k.as_ref().map(|k| skin_file(&data, k));
        let skin_text = (skin_path.as_ref()).map(|p| p.to_string_lossy().into_owned());
        let mut args: Vec<&str> = Vec::new();
        if !is_current(&self.weapon_file(n), WEAPON) {
            args = vec!["weapons", &data_text, n];
        } else if let (Some(k), Some(p), Some(t)) = (&k, &skin_path, &skin_text)
            && !is_current(p, SKIN)
        {
            args = vec!["skin", t, &k.color, &k.level];
        }
        if !args.is_empty() {
            if self.reads.skin.start(&args) {
                self.request.reading = true;
            } else {
                self.notice = if self.reads.skin.reader.available() {
                    "Wait for the current read to finish."
                } else {
                    "The game file reader was not found."
                }
                .into();
                self.request = Request::default();
            }
            return;
        }
        if !take && n != KNIFE && n != self.wanted_weapon {
            // it wears it when it comes to the hand
            self.skin_in_use.insert(n.into(), color);
            self.save_loadout();
            self.request = Request::default();
            return;
        }
        // Phaseguard and Recon: the pieces are rolled when the weapon is born (on purchase), not on each equip. The side piece is another
        // roll, among the ones inside the file of the grip.
        let mut path = PathBuf::new();
        let mut side = 0;
        if let Some(first) = skin_path {
            let grips = grips(first);
            let mine = self.born.entry(n.into()).or_default();
            if mine.color != color {
                *mine = Born {
                    color: color.clone(),
                    grip: self.dice.bits(),
                    side: self.dice.bits(),
                };
            }
            path.clone_from(&grips[mine.grip as usize % grips.len()]);
            side = mine.side;
        }
        let file = self.weapon_file(n);
        if n == KNIFE {
            self.knife.ask(n, &file, &path, 0);
            if take {
                self.hand = 2;
            }
        } else {
            self.weapon.ask(n, &file, &path, side);
            self.wanted_weapon = n.into();
            let slot = slot_of(n);
            if take {
                self.hand = slot;
            }
            self.loadout[slot] = n.into();
        }
        self.skin_in_use.insert(n.into(), color);
        self.save_loadout();
        self.request = Request::default();
    }

    pub(super) fn start_weapons(&mut self) {
        if !self.has_weapons {
            return;
        }
        if self.options.keeps {
            self.read_saved_loadout();
        }
        if find_weapon(&self.options.weapon).is_some() {
            self.wanted_weapon = self.options.weapon.clone();
        }
        let (name, color) = (self.wanted_weapon.clone(), self.worn(&self.wanted_weapon));
        self.use_weapon(&name, &color, true);
        if !self.request.reading
            && let Received::Failed(e) = self.weapon.receive(&mut self.sound, true)
        {
            self.errors.weapon = e;
        }
    }

    /// The knife comes with the skin chosen before.
    fn request_knife(&mut self) {
        let color = self.worn(KNIFE);
        let file = self.weapon_file(KNIFE);
        let skin = (self.find_skin(KNIFE, &color))
            .map(|k| skin_file(&self.options.data, &k))
            .filter(|p| is_current(p, SKIN));
        (self.knife).ask(KNIFE, &file, &skin.unwrap_or_default(), 0);
    }

    pub(super) fn start_knife(&mut self) {
        if !self.has_weapons {
            return;
        }
        let current = is_current(&self.weapon_file(KNIFE), WEAPON);
        if current {
            self.request_knife();
        }
        if !current || !self.options.data.join("Knife.skins").exists() {
            let data = self.data_text();
            self.reads.knife.start(&["weapons", &data, KNIFE]);
        }
    }

    /// The hands come with the first image. Without their files, those of the weapon file stay until the reading ends.
    pub(super) fn start_hands(&mut self) {
        if !self.has_weapons {
            return;
        }
        let folder = self.options.data.join("hands");
        self.agents = load_agents(&folder);
        if let Some(a) = (self.agents.iter())
            .find(|a| a.name == self.options.agent || a.file == self.options.agent)
        {
            self.agent = a.file.clone();
        }
        if self.agents.is_empty() || !is_current(&hands_file(&folder, &self.agent), VERSION) {
            let data = self.data_text();
            self.reads.hands.start(&["hands", &data]);
            return;
        }
        let agent = self.agent.clone();
        self.use_hands(&agent);
        self.poll_hands(true);
    }

    /// By the name of its file.
    pub fn use_hands(&mut self, agent: &str) {
        if self.hands_loading.is_going() {
            return;
        }
        self.agent_loading = agent.into();
        let file = hands_file(&self.options.data.join("hands"), agent);
        let painting = self.painting.clone();
        self.hands_loading = Later::new(move || read_hands(&painting, &file));
    }

    fn poll_hands(&mut self, wait: bool) {
        if self.reads.hands.ended(self.time, 0.5) == Some(true) {
            self.agents = load_agents(&self.options.data.join("hands"));
            let agent = self.agent.clone();
            self.use_hands(&agent);
        }
        match self.hands_loading.take(wait) {
            Some(Ok(h)) => {
                self.weapon.hands = Some(h.clone());
                self.knife.hands = Some(h);
                if self.agent != self.agent_loading {
                    self.agent.clone_from(&self.agent_loading);
                    self.save_loadout();
                }
                self.fight.surfaces.use_agent(&self.agent);
            }
            Some(Err(e)) => self.notice = format!("Could not use these hands: {e}"),
            None => {}
        }
    }

    /// The HUD of the game: its drawings and fonts are read once.
    pub(super) fn load_hud(&mut self) {
        let file = self.options.data.join("Game.hud");
        if !is_current(&file, HudPack::VERSION) {
            if self.has_weapons {
                (self.reads.hud).start(&["hud", &file.to_string_lossy()]);
            }
            return;
        }
        match HudPack::read(&self.v.device, &self.v.queue, &file) {
            Ok(p) => {
                if let Some(h) = &mut self.hud {
                    h.art.take_pack(Arc::new(p), &self.symbols);
                    if let Some(e) = h.art.sound(HudSound::Countdown) {
                        self.countdown.load(e);
                    }
                }
                self.dress_menus();
            }
            Err(e) => self.errors.hud = e,
        }
    }

    /// Agents come one by one, from the first extraction and from the disk.
    fn poll_agents(&mut self) {
        let ended = self.reads.agents.ended(self.time, 0.5);
        let narrates = self.narrates();
        let f = &mut self.fight;
        let Some(l) = &mut f.look else { return };
        if ended.is_some() {
            l.agents.refresh();
        }
        if !self.mode.has_bots(&self.settings) {
            return;
        }
        self.agents_used.clear();
        let used = f
            .bots
            .list
            .iter()
            .filter(|b| b.exists || f.bots.rules.everyone)
            .map(|b| b.agent);
        self.agents_used.extend(used);
        let living = f.bots.rules.living as usize;
        (l.agents).step(&self.agents_used, living, self.options.waits);
        l.agents.wear(&self.agent);
        let bodies = l.agents.bodies();
        if f.bots.agents != bodies {
            f.bots.agents = bodies;
        }
        for i in 0..f.bots.agents.len() {
            if let Some(a) = l.agents.at(i as i32) {
                f.surfaces.expect(&a.file);
                if narrates {
                    f.narrator.expect(&a.file);
                }
            }
        }
    }

    fn read_stats_file(&mut self) {
        let file = self.options.data.join("WeaponStats.txt");
        self.stats = read_stats(&file).unwrap_or_default();
        self.fight.bots.arm(&self.stats);
    }

    pub(super) fn connect_impacts(&mut self, file: Arc<ImpactFile>) {
        self.fight.impacts.wear(&self.v, file.clone());
        self.fight.bots.crosses = Some(Arc::new(move |world, from, dir, range, gun| {
            cross_walls(
                world,
                from,
                dir,
                range,
                file.walls(),
                file.force(gun.name()),
            )
        }));
    }

    fn read_impacts(&mut self) {
        let file = self.options.data.join("Impacts.fx");
        let read = files::read_whole(&file)
            .map_err(|e| e.to_string())
            .and_then(|b| ImpactFile::read(&self.painting, &b));
        match read {
            Ok(f) => self.connect_impacts(Arc::new(f)),
            Err(e) => self.errors.impacts = e,
        }
    }

    fn connect_surfaces(&mut self) {
        let s = &mut self.fight.surfaces;
        if !s.open(&self.options.data.join("surfaces")) {
            return;
        }
        (self.footsteps.pace, self.fight.bots.pace) = (s.pace, s.pace);
        (self.footsteps.landing, self.fight.bots.landing) = (s.landing, s.landing);
    }

    fn open_banners(&mut self) {
        match KillBanner::new(&mut self.v, &self.options.data.join("banners")) {
            Ok(mut b) => {
                b.skull(self.settings.skull > 0.0);
                self.fight.banner = Some(b);
            }
            Err(e) => self.errors.banner = e,
        }
    }

    pub(super) fn start_readers(&mut self) {
        if !self.has_weapons {
            return;
        }
        let (data, text) = (self.options.data.clone(), self.data_text());
        let of = |n: &str| data.join(n).to_string_lossy().into_owned();
        self.read_stats_file();
        if self.stats.len() != catalog().len() {
            self.reads.stats.start(&["table", &of("WeaponStats.txt")]);
        }
        if self.fight.impacts.file().is_none() {
            (self.reads.impacts).start(&["impacts", &of("Impacts.fx")]);
        }
        self.fight.surfaces.use_agent(&self.agent);
        if SurfaceSounds::is_current(&data.join("surfaces")) {
            self.connect_surfaces();
        } else {
            self.reads.surfaces.start(&["surfaces", &text]);
        }
        let banners = data.join("banners");
        if banners.join("list.txt").exists() {
            self.open_banners();
        } else {
            self.reads.banners.start(&["kill-banners", &text]);
        }
        // the banners are there but the skull is not: reads only it
        if !self.reads.banners.reading && !banners.join("tex/Base_Emblem.mature.tex").exists() {
            self.reading_skull = self.reads.banners.start(&["skull", &text]);
        }
    }

    pub(super) fn poll_readers(&mut self) {
        let time = self.time;
        self.poll_extraction();
        if self.request.reading
            && let Some(good) = self.reads.skin.ended(time, 0.1)
        {
            if good {
                let r = self.request.clone();
                self.skins.remove(&r.weapon);
                self.use_weapon(&r.weapon, &r.color, r.take);
                if self.request.reading {
                    self.reads.skin.reader.stop();
                    self.notice = "The read finished without creating the file.".into();
                    self.request = Request::default();
                }
            } else {
                self.notice = "The read failed. See the log below.".into();
                self.request = Request::default();
            }
        }
        if self.reads.banners.ended(time, 0.5).is_some() {
            // a collection that fails does not take down the others
            let skull = self.settings.skull > 0.0;
            if std::mem::take(&mut self.reading_skull) {
                if let Some(b) = &mut self.fight.banner {
                    b.skull(false);
                    b.skull(skull);
                }
            } else if self.options.data.join("banners/list.txt").exists() {
                self.open_banners();
            }
        }
        self.prepare_banner();
        if self.reads.stats.ended(time, 0.5) == Some(true) {
            self.read_stats_file();
        }
        if self.reads.impacts.ended(time, 0.5) == Some(true) {
            self.read_impacts();
        }
        if self.reads.hud.ended(time, 0.5) == Some(true) {
            self.load_hud();
        }
        if self.reads.sky.ended(time, 0.5) == Some(true) {
            self.open_backdrop();
        }
        if self.reads.surfaces.ended(time, 0.5).is_some() {
            self.connect_surfaces();
        }
        if self.knife.is_ready() {
            let event = self.knife.hit_sound().map_or("", |e| &e.name);
            self.fight.surfaces.expect_knife(event);
        }
        self.fight.surfaces.update();
        let _ = self.reads.voices.ended(time, 0.5);
        self.poll_voices();
        if self.reads.knife.ended(time, 0.5) == Some(true) {
            self.skins.remove(KNIFE);
            if is_current(&self.weapon_file(KNIFE), WEAPON) {
                self.request_knife();
            }
        }
    }

    fn prepare_banner(&mut self) {
        if !self.weapon.is_ready() || self.reads.banners.reading {
            return;
        }
        let color = if self.hand == 2 || self.ability_in_hand() {
            String::new()
        } else {
            self.weapon.skin_color()
        };
        let Some(b) = &mut self.fight.banner else {
            return;
        };
        if b.knows(&color) {
            b.prepare(&color);
        } else if !std::mem::replace(&mut self.list_rebuilt, true) {
            let text = self.options.data.to_string_lossy().into_owned();
            self.reads.banners.start(&["banner-list", &text]);
        } else {
            b.prepare("");
        }
    }

    /// What leaves the hand goes quiet and what comes in starts its equip, before either of them acts.
    pub(super) fn change_hand(&mut self) {
        if self.previous_hand == self.hand {
            return;
        }
        self.last_hand = self.previous_hand;
        if self.hand == 2 {
            self.weapon.store(&mut self.sound);
            self.knife.unholster(Default::default());
        } else if self.previous_hand == 2 {
            self.knife.store(&mut self.sound);
        }
        self.previous_hand = self.hand;
    }

    pub(super) fn poll_weapons(&mut self) {
        if !self.has_weapons {
            return;
        }
        let wait = self.options.waits;
        self.poll_hands(wait);
        self.poll_agents();
        let could_not = |e: &str| format!("Could not use it: {e}");
        match self.knife.receive(&mut self.sound, wait) {
            Received::Swapped if self.hand != 2 => self.knife.store(&mut self.sound),
            Received::Failed(e) => self.notice = could_not(&e),
            _ => {}
        }
        self.change_hand();
        match self.weapon.receive(&mut self.sound, wait) {
            Received::Swapped => self.list_rebuilt = false,
            Received::Failed(e) => self.notice = could_not(&e),
            _ => {}
        }
    }

    /// For the narration: what it has to know of a kill.
    pub(super) fn kill_facts(&self, victim: String, head: bool, knife: bool) -> KillFacts {
        let by = if knife { &self.knife } else { &self.weapon };
        KillFacts {
            victim,
            head,
            knife,
            skin_speaks: by.speaks(),
            life: self.life,
            ..Default::default()
        }
    }

    /// The weapons of a data folder that can be used right away.
    pub fn weapons_in(data: &Path) -> BTreeMap<&'static str, bool> {
        let of = |n: &'static str| {
            let file = data.join(format!("{n}.weapon"));
            (n, is_current(&file, WEAPON))
        };
        catalog().iter().map(|w| of(w.name)).collect()
    }

    pub fn weapon(&self) -> &Weapon {
        &self.weapon
    }
}
