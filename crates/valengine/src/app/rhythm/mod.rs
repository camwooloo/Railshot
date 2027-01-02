//! The rhythm mode while the application runs: the list of songs, the place with its orbs, the video, the match and its score.
mod editor;
mod songs;
mod view;

use super::hud_style::{BLUE, GOLD, HudStyle, LILAC, PALE, RED, Stat};
use super::jobs::Later;
use crate::app::App;
use crate::app::host::FilePicker;
use crate::app::menu::kit::MenuKit;
use crate::maps::level::WallScreen;
use crate::math::{Vec3, dot, vec3};
use crate::render::renderer::{Camera, Renderer};
use crate::render::screen::{HEIGHT, Screen, WIDTH};
use crate::render::space::{BREAK_LASTS, Ball, MOST_BALLS, SpaceScene};
use crate::rhythm::beatmap::{Beatmap, Orb, OrbType};
use crate::rhythm::game::{Judgement, RhythmGame, SongClock, VIDEO_ASPECT};
use crate::rhythm::spectrum::{Levels, Spectrum};
use crate::settings::Settings;
use crate::settings::keys::Action;
use crate::ui::list::{List, rgba};
use crate::ui::painter::Painter;
use crate::video::{VideoPlayer, read_sound_track};
use crate::weapons::weapon::{Bullet, Clock};
use editor::{Exit, RhythmEditor};
use songs::Song;
use std::path::{Path, PathBuf};
use view::{VideoArea, draw_points, video_cut};

/// Seconds: countdown before the song and after a pause.
const WAIT: f64 = 3.0;
const LANDED_LASTS: f64 = 0.25;
/// Of the orbs.
const FADE_IN: f64 = 0.3;
const FADE_OUT: f64 = 0.25;
const WIDE: f32 = WIDTH as f32;
const HIGH: f32 = HEIGHT as f32;
/// Music videos are usually recorded as loud as possible: at full volume they would cover the weapon and distort with it.
const MUSIC_GAIN: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Empty,
    Loading,
    Countdown,
    Playing,
    /// The video stopped at the cut.
    Closing,
    Ended,
}

/// What happened since the last time, for the skins: each perfect counts as a kill, and a song as a match.
#[derive(Clone, Copy, Debug, Default)]
pub struct News {
    pub started: bool,
    pub perfects: usize,
}

/// The match as the top of the screen and the scoreboard show it.
#[derive(Clone, Debug, Default)]
pub struct Standing {
    pub title: String,
    /// Seconds until the song starts, and then until it is over.
    pub left: f64,
    pub accuracy: f32,
    pub score: i32,
    pub combo: i32,
    pub best_combo: i32,
    pub perfects: i32,
    pub oks: i32,
    pub misses: i32,
}

/// Where a bullet hit, and when.
struct Landed {
    x: f32,
    y: f32,
    at: f64,
}

pub struct RhythmStage {
    folder: PathBuf,
    file: PathBuf,
    songs: Vec<Song>,
    listed_at: f64,
    filter: String,
    to_delete: Option<Song>,
    deletes_video: bool,
    map: Beatmap,
    notice: String,
    video: VideoPlayer,
    screen: Screen,
    space: SpaceScene,
    shows_video: bool,

    /// The video whose sound is, or is being, measured.
    heard: PathBuf,
    hearing: Later<Spectrum>,
    spectrum: Spectrum,
    /// As the equalizer shows it.
    music: Levels,
    wall: WallScreen,
    game: RhythmGame,
    clock: SongClock,
    editor: Option<Box<RhythmEditor>>,
    canvas: List,
    style: HudStyle,
    picker: FilePicker,
    /// Nothing is left to other threads.
    waits: bool,

    phase: Phase,
    /// Where the match starts.
    from: f64,
    /// Seconds until the video plays.
    wait: f64,
    /// The one that is judged.
    time: f64,
    counting: bool,
    offset: f64,
    /// Seconds until the song is over.
    closing: f64,
    /// Not told yet by `take_news`.
    started: bool,
    /// Perfects already told.
    told: usize,
    shown_combo: i32,
    /// When it last changed.
    combo_at: f64,
    landed: Vec<Landed>,
}

/// Where an orb is in the world.
fn place_of(wall: &WallScreen, o: &Orb) -> Vec3 {
    let (c, wide) = (wall.area.center, wall.area.width);
    vec3(
        c.x,
        c.y + (o.x - 0.5) * wide,
        c.z - (o.y - 0.5) * wide / VIDEO_ASPECT,
    )
}

impl RhythmStage {
    pub fn new(
        v: &mut Renderer,
        wall: WallScreen,
        folder: PathBuf,
        style: HudStyle,
        clock: Clock,
        (silent, waits): (bool, bool),
        now: f64,
    ) -> Self {
        let mut s = Self {
            folder,
            file: PathBuf::new(),
            songs: Vec::new(),
            listed_at: -9.0,
            filter: String::new(),
            to_delete: None,
            deletes_video: false,
            map: Beatmap::default(),
            notice: String::new(),
            video: VideoPlayer::new(&v.device, &v.queue, clock, silent),
            screen: Screen::new(v, wall.area, wall.video),
            space: SpaceScene::new(v, wall),
            shows_video: false,
            heard: PathBuf::new(),
            hearing: Later::default(),
            spectrum: Spectrum::default(),
            music: Levels::default(),
            wall,
            game: RhythmGame::default(),
            clock: SongClock::default(),
            editor: None,
            canvas: List::new(style.fonts.clone()),
            style,
            picker: FilePicker::default(),
            waits,
            phase: Phase::Empty,
            from: 0.0,
            wait: 0.0,
            time: 0.0,
            counting: false,
            offset: 0.0,
            closing: 0.0,
            started: false,
            told: 0,
            shown_combo: 0,
            combo_at: 0.0,
            landed: Vec::new(),
        };
        s.list_songs(now);
        s
    }

    fn open(&mut self, file: &Path) -> bool {
        let m = match Beatmap::load(file) {
            Ok(m) => m,
            Err(e) => {
                self.notice = e;
                return false;
            }
        };
        self.notice.clear();
        // the same video stays open: opening it again would take a moment
        if m.video != self.map.video || !self.video.is_ready() {
            self.video.open(&m.video, !self.shows_video);
        }
        self.map = m;
        self.file = file.into();
        true
    }

    /// The song at once, for who has no menu. `from`: seconds.
    pub fn play(&mut self, file: &Path, from: f64) -> bool {
        if !self.open(file) {
            return false;
        }
        self.phase = Phase::Loading;
        self.begin(from);
        true
    }

    pub fn restart(&mut self) {
        self.begin(0.0);
    }

    fn begin(&mut self, mut from: f64) {
        if self.phase == Phase::Empty {
            return;
        }
        self.map = self.map.played();
        self.hear();
        if !self.map.plays(from) {
            from = self.map.start;
        }
        self.from = from;
        self.phase = Phase::Loading;
        self.landed.clear();
        self.video.pause();
        self.video.set_rate(1.0);
        self.video.seek(from);
        self.clock = SongClock::from(from);
        self.time = from - WAIT;
        self.wait = WAIT;
        self.game.start(&self.map, from);
        self.started = true;
        self.told = 0;
    }

    pub fn take_news(&mut self) -> News {
        let perfects = self.game.count(Judgement::Perfect);
        let before = std::mem::replace(&mut self.told, perfects);
        News {
            started: std::mem::take(&mut self.started),
            perfects: perfects.saturating_sub(before),
        }
    }

    /// Measures the sound for the equalizer without making the song wait.
    fn hear(&mut self) {
        let video = self.map.video.clone();
        if video == self.heard {
            return;
        }
        self.heard.clone_from(&video);
        self.spectrum = Spectrum::default();
        self.hearing = Later::new(move || Spectrum::measure(&read_sound_track(&video)));
    }

    /// The bars rise at once and fall slowly.
    fn follow_music(&mut self, dt: f32) {
        if let Some(s) = self.hearing.take(self.waits) {
            self.spectrum = s;
        }
        let now = if self.video.is_playing() {
            self.spectrum.at(self.clock.time)
        } else {
            Levels::default()
        };
        for (shown, now) in self.music.iter_mut().zip(now) {
            *shown = if now > *shown {
                *shown + (now - *shown) * (dt * 35.0).min(1.0)
            } else {
                now.max(*shown - dt * 1.9)
            };
        }
    }

    /// `playing`: no menu is open. `volume`: of the music, as on its slider.
    pub fn update(&mut self, dt: f32, playing: bool, volume: f32, settings: &Settings, now: f64) {
        self.video.set_volume(MUSIC_GAIN * volume * volume);
        self.shows_video = settings.music_video > 0.0;
        self.video.update(if self.editor.is_some() {
            settings.editor_video > 0.0
        } else {
            self.shows_video
        });
        if let Some(chosen) = self.picker.poll() {
            match &mut self.editor {
                Some(e) => e.change_video(&mut self.video, chosen),
                None => self.create_song(chosen, now),
            }
        }
        if let Some(e) = &mut self.editor {
            return e.update(&mut self.video, dt);
        }
        self.follow_music(dt);
        self.counting = false;
        self.offset = f64::from(settings.music_offset / 1000.0);
        if self.phase != Phase::Empty && self.video.is_only_sound() == self.shows_video {
            // the choice of seeing the video changed, or the editor closed
            let plays = self.phase == Phase::Playing;
            let at = if plays { self.video.time() } else { self.from };
            self.video.open(&self.map.video, !self.shows_video);
            self.video.seek(at);
            self.clock = SongClock::from(at);
            if plays {
                self.wait = WAIT;
            }
        }
        if !self.video.error().is_empty() {
            self.notice = self.video.error().into();
        }
        if !playing || matches!(self.phase, Phase::Empty | Phase::Ended) {
            if self.video.is_playing() {
                self.video.pause();
                self.clock = SongClock::from(self.video.time());
                self.wait = WAIT;
            } else if self.wait > 0.0 {
                self.wait = WAIT; // stopped in the middle of the countdown
            }
            return;
        }
        if self.phase == Phase::Loading {
            if !self.video.is_ready() || self.video.is_seeking() {
                return;
            }
            self.phase = Phase::Countdown;
        }
        self.advance(f64::from(dt));
        self.game.update(self.time);
    }

    fn advance(&mut self, dt: f64) {
        if self.phase == Phase::Closing {
            self.time += dt;
            self.closing -= dt;
            if self.closing <= 0.0 {
                self.time += 60.0;
                self.phase = Phase::Ended;
            }
        } else if self.wait > 0.0 {
            self.wait -= dt;
            self.counting = true;
            // before the song the time already runs, so its first orbs also have their preparation
            if self.phase == Phase::Countdown {
                self.time = self.from - self.wait.max(0.0) - self.offset;
            }
            if self.wait <= 0.0 {
                self.phase = Phase::Playing;
                self.video.play();
            }
        } else {
            self.clock.update(dt, self.video.time(), 1.0);
            self.time = self.time.max(self.clock.time - self.offset);
            if self.video.has_ended() {
                self.time += 60.0; // closes what was still open
                self.phase = Phase::Ended;
            } else if self.map.end > 0.0 && self.clock.time >= self.map.end {
                // cut before the end of the video: the last orb still has its time
                self.video.pause();
                self.closing = f64::from(self.map.late / 1000.0) + self.offset;
                self.phase = Phase::Closing;
            }
        }
    }

    /// The song got to its end.
    pub fn ended(&self) -> bool {
        self.phase == Phase::Ended
    }

    /// The countdown before the song and after a pause, up to the frame in which the song goes on. Seconds.
    pub fn countdown(&self) -> Option<f64> {
        self.counting.then_some(self.wait)
    }

    pub fn shows_video(&self) -> bool {
        self.shows_video
    }

    /// Marks the bullets that reach the area of the orbs.
    pub fn shoot(&mut self, bullets: &mut [Bullet], interval: f64) -> Judgement {
        let wall = &self.wall;
        let (c, wide) = (wall.area.center, wall.area.width);
        let height = wide / VIDEO_ASPECT;
        let radius = self.map.size * height;
        let counts = match self.phase {
            Phase::Countdown | Phase::Closing => true,
            Phase::Playing => self.wait <= 0.0,
            _ => false,
        };
        let mut done = false;
        let mut result = Judgement::None;
        for b in bullets.iter_mut().filter(|b| b.dir.x > 1e-4) {
            // one shot starts one orb, however many pellets it has
            if counts && !done {
                let touches = |o: &Orb| {
                    let to = place_of(wall, o) - b.from;
                    let along = dot(to, b.dir) / dot(b.dir, b.dir);
                    let miss = to - b.dir * along;
                    along > 0.0 && dot(miss, miss) <= radius * radius
                };
                (result, done) = self.game.shoot_at(self.time, touches, interval);
            }
            let p = b.from + b.dir * ((c.x - b.from.x) / b.dir.x);
            let (x, y) = ((p.y - c.y) / wide + 0.5, 0.5 - (p.z - c.z) / height);
            if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                continue;
            }
            b.hit = Some(0.0);
            self.landed.push(Landed {
                x,
                y,
                at: self.time,
            });
        }
        result
    }

    // ---- The editor

    fn edit(&mut self, file: &Path, is_new: bool) {
        if !self.open(file) {
            return;
        }
        if self.video.is_only_sound() {
            let video = self.map.video.clone();
            self.video.open(&video, false); // the editor always needs the image
        }
        self.video.pause();
        self.phase = Phase::Loading;
        let e = RhythmEditor::new(file, &self.map, is_new, &mut self.video, self.waits);
        self.editor = Some(Box::new(e));
    }

    pub fn is_editing(&self) -> bool {
        self.editor.is_some()
    }

    pub fn close_editor(&mut self, now: f64) {
        let Some(mut e) = self.editor.take() else {
            return;
        };
        e.finish(&mut self.video);
        self.map = e.take_map();
        self.list_songs(now);
        self.begin(0.0);
    }

    /// True: go play what is being edited.
    pub fn draw_editor(
        &mut self,
        v: &mut Renderer,
        kit: &mut MenuKit,
        settings: &mut Settings,
        host: &dyn crate::app::host::Host,
        now: f64,
    ) -> bool {
        let place = (settings.editor_video <= 0.0).then(|| self.space.still(v));
        let Some(e) = &mut self.editor else {
            return false;
        };
        let exit = e.draw(kit, &mut self.video, settings, place.as_ref());
        if std::mem::take(&mut e.wants_video) {
            self.picker.open(host);
        }
        if exit == Exit::None {
            return false;
        }
        let from = e.time();
        self.close_editor(now);
        if exit == Exit::Menu {
            return false;
        }
        if exit == Exit::PlayFromHere {
            self.begin(from);
        }
        true
    }

    // ---- What is drawn

    /// Texts and marks of shots in the area of the orbs. They are laid out with the interface and painted just before the place is drawn.
    pub fn build_canvas(&mut self) {
        let to = &mut self.canvas;
        to.clear();
        // the editor covers the whole window
        if self.editor.is_some() || matches!(self.phase, Phase::Empty | Phase::Ended) {
            return;
        }
        to.push_clip([0.0; 2], [WIDE, HIGH], false);
        let area = VideoArea {
            pos: [0.0; 2],
            size: [WIDE, HIGH],
        };
        let now = self.time;
        for (o, s) in self.map.orbs.iter().zip(self.game.states()) {
            draw_points(to, &self.style, &area, o, s, now);
        }
        (self.landed).retain(|l| now - l.at <= LANDED_LASTS && now >= l.at);
        for l in &self.landed {
            let alpha = (230.0 * (1.0 - (now - l.at) / LANDED_LASTS)) as u8;
            to.disc(
                area.at(l.x, l.y),
                HIGH * 0.0045,
                rgba(255, 255, 255, alpha),
                0,
            );
        }
        to.pop_clip();
    }

    fn balls(&self) -> Vec<Ball> {
        let mut all = Vec::new();
        if matches!(self.phase, Phase::Empty | Phase::Ended) {
            return all;
        }
        let now = self.time;
        let approach = f64::from(self.map.approach / 1000.0);
        for (o, s) in self.map.orbs.iter().zip(self.game.states()) {
            let appears = o.time - approach;
            if now < appears || all.len() >= MOST_BALLS {
                break;
            }
            if s.skipped {
                continue;
            }
            let mut b = Ball {
                center: place_of(&self.wall, o),
                radius: self.map.size * self.wall.area.width / VIDEO_ASPECT,
                hold: o.kind == OrbType::Hold,
                opacity: ((now - appears) / FADE_IN.min(approach * 0.5)).clamp(0.0, 1.0) as f32,
                ..Default::default()
            };
            if s.result == Judgement::Miss {
                // nobody broke it: fades away
                b.missed = true;
                b.opacity = (1.0 - (now - s.done_at) / FADE_OUT) as f32;
                b.left = 0.0;
                if b.opacity <= 0.0 {
                    continue;
                }
            } else if s.result != Judgement::None {
                let since = (now - s.done_at).max(0.0) as f32;
                if since > BREAK_LASTS {
                    continue;
                }
                b.broken_for = Some(since);
            } else if s.holding() {
                b.held = true;
                b.covered = now <= s.covered_until;
                let lasts = f64::from(o.hold / 1000.0);
                b.left = (1.0 - (now - s.hit_at) / lasts).clamp(0.0, 1.0) as f32;
            } else if now < o.time {
                b.ring = Some(((o.time - now) / approach) as f32);
            }
            all.push(b);
        }
        all.reverse(); // the next one to shoot stays on top
        all
    }

    /// The place, in the world. `now`: for what moves by itself.
    pub fn draw(
        &mut self,
        v: &mut Renderer,
        painter: &mut Painter,
        view: &Camera,
        exposure: f32,
        now: f64,
    ) {
        v.targets();
        if self.editor.is_some() {
            return; // it covers the whole window
        }
        let has_canvas = !self.canvas.is_empty();
        if has_canvas {
            painter.draw_canvas(v, &self.screen, &self.canvas);
        }
        self.space.draw_place(v, view, exposure, now, &self.music);
        if self.shows_video
            && self.phase != Phase::Empty
            && let Some(i) = self.video.image()
        {
            let cut = video_cut(&self.video);
            self.screen.draw_image(v, view, exposure, &i, cut);
        }
        self.space.draw_balls(v, view, exposure, now, &self.balls());
        if has_canvas {
            self.screen.draw_canvas(v, view, exposure);
        }
    }

    pub fn standing(&self) -> Standing {
        let g = &self.game;
        let end = if self.map.end > 0.0 {
            self.map.end
        } else {
            self.video.duration()
        };
        let counting = !matches!(self.phase, Phase::Closing | Phase::Loading) && self.wait > 0.0;
        let left = match self.phase {
            Phase::Empty | Phase::Ended => 0.0,
            _ if counting => self.wait,
            _ => (end - self.time.max(self.map.start)).max(0.0),
        };
        let count = |j| g.count(j) as i32;
        Standing {
            title: self.map.title.clone(),
            left,
            accuracy: g.accuracy(),
            score: g.score,
            combo: g.combo,
            best_combo: g.best_combo,
            perfects: count(Judgement::Perfect),
            oks: count(Judgement::Ok),
            misses: count(Judgement::Miss),
        }
    }

    /// Points with the accuracy beside them, and the rest: the end of the song.
    fn draw_results(&self, to: &mut List, screen: [f32; 2], dpi: f32) {
        let s = self.standing();
        let middle = screen[0] / 2.0;
        let top = (screen[1] * 0.5 - 240.0 * dpi).max(screen[1] * 0.133 + 50.0 * dpi);
        let accuracy = format!("{:.1}%", s.accuracy * 100.0);
        let score = s.score.to_string();
        (self.style).draw_pair(to, [middle, top], 84.0 * dpi, &score, &accuracy);
        let stat = |value: i32, name, color| Stat {
            value: value.to_string(),
            name,
            color,
        };
        let stats = [
            stat(s.best_combo, "Best combo", RED),
            stat(s.perfects, "Perfect", GOLD),
            stat(s.oks, "Ok", BLUE),
            stat(s.misses, "Miss", LILAC),
        ];
        let under = [middle, top + 100.0 * dpi];
        (self.style).draw_stats(to, under, &stats, 44.0 * dpi, 130.0 * dpi, 17.0 * dpi);
        let line = "Reload key: play again     Esc: songs";
        let under = [middle, top + 196.0 * dpi];
        (self.style).draw(to, self.style.text, under, 17.0 * dpi, PALE, line);
    }

    /// What only this mode says, below the top of the screen; the combo, while there is one, at the bottom.
    pub fn draw_hud(&mut self, to: &mut List, screen: [f32; 2], dpi: f32, now: f64) {
        let style = &self.style;
        let under = [screen[0] / 2.0, screen[1] * 0.17];
        match self.phase {
            Phase::Empty => {
                let line = "Press Esc and choose a song";
                return style.draw(to, style.text, under, 22.0 * dpi, PALE, line);
            }
            Phase::Loading => {
                let line = if self.notice.is_empty() {
                    "Loading..."
                } else {
                    &self.notice
                };
                style.draw(to, style.text, under, 19.0 * dpi, PALE, line);
            }
            Phase::Ended => return self.draw_results(to, screen, dpi),
            _ => {}
        }
        let combo = self.game.combo;
        if std::mem::replace(&mut self.shown_combo, combo) != combo {
            self.combo_at = now;
        }
        if combo <= 0 {
            return;
        }
        let jump = 1.0 + 0.28 * (-(now - self.combo_at) * 14.0).exp() as f32;
        let at = [screen[0] / 2.0, screen[1] - 118.0 * dpi];
        let size = 84.0 * dpi * jump;
        style.draw(to, style.number, at, size, RED, &combo.to_string());
    }

    // ---- For who plays without eyes and hands

    fn next_orb(&self) -> Option<&Orb> {
        let all = self.map.orbs.iter().zip(self.game.states());
        let mut left = all.filter(|(_, s)| !s.skipped && s.result == Judgement::None);
        left.next().map(|(o, _)| o)
    }

    pub fn next_target(&self) -> Option<Vec3> {
        self.next_orb().map(|o| place_of(&self.wall, o))
    }

    /// By its title, as somebody would say it.
    pub fn play_song(&mut self, title: &str, from: f64, now: f64) -> bool {
        self.list_songs(now);
        let all = self.song_list();
        let found = all.iter().find(|s| s.0.eq_ignore_ascii_case(title));
        found.is_some_and(|s| self.play(&s.1, from))
    }

    pub fn wants_shot(&self) -> bool {
        matches!(self.phase, Phase::Playing | Phase::Closing)
            && self.next_orb().is_some_and(|o| self.time >= o.time)
    }

    /// Why the song does not play.
    pub fn notice(&self) -> &str {
        &self.notice
    }

    /// The beatmaps in the folder: their title, and the file as it lies in it.
    pub fn song_list(&self) -> Vec<(String, PathBuf)> {
        (self.songs.iter()).map(Song::named).collect()
    }
}

impl App {
    /// The songs need the place, which has just been read.
    pub(super) fn start_rhythm(&mut self, now: f64) {
        let (Some(wall), Some(style)) = (self.level.screen, self.style.clone()) else {
            return;
        };
        let folder = (self.options.data.parent()).unwrap_or(&self.options.data);
        let folder = folder.join("beatmaps");
        let clock = self.options.clock.clone().unwrap_or_else(|| {
            let begun = std::time::Instant::now();
            std::sync::Arc::new(move || begun.elapsed())
        });
        let how = (self.alone, self.alone);
        let stage = RhythmStage::new(&mut self.v, wall, folder, style, clock, how, now);
        self.fight.rhythm = Some(Box::new(stage));
        self.ui.menu_open = true; // to pick a song
    }

    /// `playing`: no menu is open, not even the buy menu.
    pub(super) fn rhythm_frame(&mut self, playing: bool) {
        let (dt, now, s) = (self.dt, self.time, &self.settings);
        let Some(r) = &mut self.fight.rhythm else {
            return;
        };
        r.update(dt, playing, s.music_volume, s, now);
        if playing && self.keys.clicked[Action::Reload] {
            r.restart();
        }
        match r.countdown().filter(|_| playing) {
            Some(wait) => self.countdown.update(&mut self.sound, wait),
            None => self.countdown.reset(),
        }
        // Escape in the editor goes back to the menu, not to the game
        if r.is_editing() && !self.ui.menu_open {
            r.close_editor(now);
            self.ui.menu_open = true;
        }
    }

    /// Counters and effects of the skins see each perfect as a kill. The kills of a song start from zero.
    pub(super) fn rhythm_kills(&mut self) {
        let Some(r) = &mut self.fight.rhythm else {
            return;
        };
        let news = r.take_news();
        if news.started {
            self.clear_kills();
        }
        for _ in 0..news.perfects {
            self.celebrate_kill(false, false, false);
        }
    }
}
