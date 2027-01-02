//! What is seen while a place opens, with the layout of the game's own (MapIntroV3): its picture, its name and what will be played there.
use super::loadout;
use super::*;
use crate::drills::plan::DrillPlan;
use crate::render::renderer::Finish;
use crate::ui::game::art::{Face, HudColor, NONE, color};
use menu::kit::{cream, dark, green};
use menu::{map_title, upper};

/// Seconds, from nothing to full.
const FILLS: f32 = 0.3;
const LEAVES: f32 = 0.35;

type Read = (Level, Result<(), String>);

/// The jobs of other threads, in the order in which the place needs them.
#[derive(Default)]
pub(super) struct Opening {
    step: usize,
    going: bool,
    map: Later<Read>,
    bots: Later<Result<(BotLook, BotSkeleton), String>>,
    impacts: Later<Option<Result<ImpactFile, String>>>,
    /// From 0 to 1, as each thing gets ready.
    done: f32,
    /// The bar, and how much of the picture is still over the place.
    shown: f32,
    left: f32,
    /// Of the last picture.
    time: Option<f64>,
    map_name: String,
    title: String,
    what: String,
}

impl Opening {
    pub fn is_going(&self) -> bool {
        self.going
    }

    /// `done`: how much of it is ready, from 0 to 1.
    fn picture(&self, art: &mut HudArt, done: f32, alpha: f32) {
        let image = (art.find(&format!("loading:{}", self.map_name)))
            .or_else(|| art.find(&format!("mode:{}", self.map_name)));
        let wide = art.width();
        let white = |a: f32| color(1.0, 1.0, 1.0, a * alpha);
        let all = [wide, 1080.0];
        art.rect([0.0; 2], all, color(0.0, 0.0, 0.0, alpha));
        art.cover(image.as_ref(), [0.0; 2], all, white(1.0), 1.0);
        // darker where the letters are
        let (none, full) = (dark(0.0), dark(0.72 * alpha));
        for (top, low, colors) in [
            (0.0, 460.0, [full, full, none, none]),
            (820.0, 1080.0, [none, none, full, full]),
        ] {
            let p = [[0.0, top], [wide, top], [wide, low], [0.0, low]];
            let unit = art.unit();
            (art.list).blend(p.map(|q| q.map(|v| v * unit)), colors.map(HudColor::packed));
        }
        let (pale, faint) = (white(0.75), white(0.5));
        art.text(
            Face::Title,
            120.0,
            [69.0, 36.0],
            &self.title,
            cream(0.95 * alpha),
        );
        let mut y = 212.0;
        if !self.what.is_empty() {
            art.text_with(
                Face::Medium,
                15.0,
                [76.0, y],
                &self.what,
                pale,
                NONE,
                1.0,
                4.0,
            );
            y += 36.0;
        }
        for (down, size) in [
            (6.0, [76.0, 2.0]),
            (20.0, [10.0, 10.0]),
            (38.0, [2.0, 2.0]),
            (43.0, [2.0, 2.0]),
        ] {
            art.rect([76.0, y + down], size, faint);
        }
        art.text_with(
            Face::Medium,
            11.0,
            [76.0, 996.0],
            "LOADING",
            pale,
            NONE,
            1.0,
            4.0,
        );
        let line = wide - 152.0;
        art.rect([76.0, 1026.0], [line, 2.0], white(0.2));
        art.rect(
            [76.0, 1025.0],
            [line * done.clamp(0.0, 1.0), 4.0],
            green(alpha),
        );
    }

    /// The bar fills up and the picture goes away over the place, already open.
    pub fn leave(&mut self, hud: &GameHud, dt: f32) -> Option<HudArt> {
        if self.left <= 0.0 || !hud.art.ready() {
            return None;
        }
        let step = dt.min(0.034); // the first frames are slow
        if self.shown < 1.0 {
            self.shown = (self.shown + step / FILLS).min(1.0);
        } else {
            self.left -= step / LEAVES;
        }
        let left = self.left.max(0.0);
        let mut art = hud.art.beside();
        self.picture(&mut art, self.shown, left * left * (3.0 - 2.0 * left));
        Some(art)
    }
}

impl App {
    /// The place is still being read: there is nothing to play yet.
    pub fn is_opening(&self) -> bool {
        self.opening.going
    }

    /// At once, for whoever can't wait for the next frames.
    pub fn finish_opening(&mut self, now: f64) {
        let waits = std::mem::replace(&mut self.options.waits, true);
        while self.opening.going && self.open_step(now) {}
        self.options.waits = waits;
    }

    pub(super) fn start_opening(&mut self) {
        self.dress_menus();
        self.load_hud();
        let o = &mut self.opening;
        o.going = true;
        o.map_name = self.level.name.clone();
        o.title = "VALENGINE".into();
        if !self.level.is_menu {
            o.title = if self.level.is_skins_range {
                "SKINS RANGE".into()
            } else if self.level.file.is_some() {
                map_title(&self.level.name)
            } else {
                upper(&self.level.name)
            };
            let plan = (self.options.drill.as_ref()).and_then(|d| DrillPlan::load(d));
            o.what = plan.map_or(String::new(), |p| upper(&p.full_title()));
        }
        let level = std::mem::take(&mut self.level);
        o.map = Later::new(move || {
            let mut level = level;
            let read = match &level.file {
                Some(_) => level.load_file(),
                None => Ok(()),
            };
            (level, read)
        });
        let (data, painting) = (self.options.data.clone(), self.painting.clone());
        o.bots = Later::new(move || {
            let file = data.join("Bot.bot");
            if !file.exists() {
                return Err("no file".to_string());
            }
            BotLook::read(&painting, &file)
        });
        let (data, painting) = (self.options.data.clone(), self.painting.clone());
        o.impacts = Later::new(move || {
            let file = data.join("Impacts.fx");
            if !is_current(&file, loadout::IMPACTS) {
                return None;
            }
            let bytes = crate::files::read_whole(&file).ok()?;
            Some(ImpactFile::read(&painting, &bytes))
        });
    }

    /// One thing more, if it is ready. False: the place is open.
    pub(super) fn open_step(&mut self, now: f64) -> bool {
        let waits = self.options.waits;
        let o = &mut self.opening;
        match o.step {
            0 => {
                self.start_weapons();
                self.opening.done += 0.1;
            }
            1 => {
                self.start_knife();
                self.start_hands();
                self.opening.done += 0.05;
            }
            2 if o.impacts.is_going() => {
                let Some(read) = o.impacts.take(waits) else {
                    return true;
                };
                o.done += 0.1;
                match read {
                    Some(Ok(f)) if self.has_weapons => self.connect_impacts(Arc::new(f)),
                    Some(Err(e)) => self.errors.impacts = e,
                    _ => {}
                }
            }
            3 if o.map.is_going() => {
                let Some((level, read)) = o.map.take(waits) else {
                    return true;
                };
                o.done += 0.4;
                self.level = level;
                self.load_level(read);
                self.mode = GameMode::of(&self.level);
                self.start_rhythm(now);
                self.back_to_start();
            }
            4 if o.bots.is_going() => {
                let Some(read) = o.bots.take(waits) else {
                    return true;
                };
                o.done += 0.1;
                match read {
                    Ok((look, skeleton)) if !self.level.is_menu => {
                        let folder = self.options.data.join("agents");
                        let seed = self.chance();
                        let pool = AgentPool::new(&self.painting, &folder, seed);
                        let look = BotRenderer::new(&self.painting, Arc::new(look), pool);
                        self.fight.look = Some(look);
                        self.skeleton = Some(Arc::new(skeleton));
                        self.start_bots();
                    }
                    Err(e) => self.errors.bots = e,
                    _ => {}
                }
            }
            5 => {
                self.restart_bots();
                self.start_readers();
                self.fight.bots.rules = self.mode.bot_rules(&self.settings, true);
            }
            // a drill needs to know how one walks through the map
            6 if (self.options.drill.is_some() || self.options.deathmatch)
                && self.ways_loading.is_going() =>
            {
                let Some(w) = self.ways_loading.take(waits) else {
                    return true;
                };
                self.ways = Some(Arc::new(w));
            }
            7 => {
                self.time = now;
                (self.clock.start, self.clock.told_at) = (now, now);
                self.previous_hand = self.hand;
                self.start_chat();
                if let Some(d) = self.options.drill.take() {
                    self.play_drill(&d);
                } else if self.options.deathmatch {
                    self.play_deathmatch();
                }
                self.opening.going = false;
                return false;
            }
            _ => {}
        }
        self.opening.step += 1;
        true
    }

    /// The bar never stops nor jumps: it goes after what is already done and, between one thing and the next, a little farther.
    pub(super) fn draw_loading(&mut self, window: &TextureView, now: f64) {
        self.open_step(now);
        self.show_screen();
        let o = &mut self.opening;
        let gap = (now - o.time.replace(now).unwrap_or(now)).clamp(0.0, 0.05) as f32;
        let ahead = (o.done + 0.12).min(0.96);
        o.shown += (ahead - o.shown).max(0.0) * (1.0 - (-gap * 5.0).exp());
        self.fonts.begin();
        let cover = self.hud.as_ref().filter(|h| h.art.ready()).map(|h| {
            let mut art = h.art.beside();
            let (w, h) = self.v.screen_size();
            art.begin([w, h]);
            o.left = 1.0;
            o.picture(&mut art, o.shown, 1.0);
            art
        });
        self.v.targets();
        self.v.close(window, 1.0, Finish::Raw, 0.0);
        if let Some(c) = &cover {
            (self.painter).draw(&mut self.v, window, &self.fonts, &[&c.list]);
        }
        self.v.end(window);
    }
}
