//! The beatmap editor: the video with its orbs, a timeline with the sound, and the settings of the song. Every finished change is saved to
//! the file at once and can be undone.
use super::songs::text_of;
use super::view::{VideoArea, draw_orbs, draw_video, is_visible};
use crate::app::jobs::Later;
use crate::app::menu::Cursor;
use crate::app::menu::desk::key;
use crate::app::menu::kit::{Look, MenuKit, bone, accent, red};
use crate::app::menu::rows::{Span, span};
use crate::rhythm::auto_map::{AutoMap, listen_to_song};
use crate::rhythm::beatmap::{Beatmap, Orb, OrbType};
use crate::rhythm::game::{RhythmGame, SongClock, VIDEO_ASPECT};
use crate::settings::Settings;
use crate::ui::game::art::{Face, HudSound, PLAIN, color};
use crate::ui::list::{At, Color, rgba};
use crate::video::{VideoPlayer, read_audio_peaks, read_sound_track};
use std::path::{Path, PathBuf};
use wgpu::TextureView;

const PEAKS_PER_SECOND: usize = 200;
const FRAME: f64 = 1.0 / 30.0;
const MOST_UNDO: usize = 200;
const TAP_COLOR: Color = rgba(255, 255, 255, 255);
const HOLD_COLOR: Color = rgba(255, 214, 92, 255);
const SELECTED_COLOR: Color = rgba(90, 190, 255, 255);
const CUT_COLOR: Color = rgba(120, 220, 140, 255);
const CUT_SHADE: Color = rgba(0, 0, 0, 150);
const GROUND: Color = rgba(9, 15, 21, 255);

const LISTENING: &str = "Listening to the music to place the first orbs...";

const SIDE: f32 = 44.0;
const PANEL_WIDE: f32 = 440.0;
/// Of the video and of the panel next to it.
const TOP_Y: f32 = 112.0;
const BOTTOM_Y: f32 = 770.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    None,
    Menu,
    Play,
    PlayFromHere,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Drag {
    #[default]
    None,
    Place,
    Length,
    Move,
    Seek,
    Time,
    End,
    CutStart,
    CutEnd,
}

pub struct RhythmEditor {
    file: PathBuf,
    map: Beatmap,
    saved: Beatmap,
    undo: Vec<Beatmap>,
    redo: Vec<Beatmap>,
    clock: SongClock,
    reading: Later<Vec<f32>>,
    /// Loudness of the song, for the timeline.
    peaks: Vec<f32>,
    /// Only in a new beatmap.
    listening: Later<AutoMap>,
    /// What came out of it, and the changes until then: the text goes away with the next one.
    placed: (String, usize),
    /// The video going to the folder of the beatmap.
    copying: Later<Option<PathBuf>>,
    copy_failed: bool,
    /// Another one was asked for.
    pub wants_video: bool,
    /// Nothing is left to other threads.
    waits: bool,

    /// Pixels in each unit of the menus.
    unit: f32,
    /// In the panel: the settings of the song, or the orbs.
    shows_song: bool,
    time: f64,
    playing: bool,
    must_seek: bool,
    snap: bool,
    save_failed: bool,
    rate: f32,
    tool: OrbType,
    /// ms.
    new_hold: f32,
    selected: u32,
    /// Taps on the beat key.
    beats: Vec<f64>,
    drag: Drag,
    grab: At,
    grab_time: f64,
    pixels_per_second: f32,
    view_start: f64,
}

fn clock_text(t: f64) -> String {
    let minutes = t as i32 / 60;
    format!("{minutes}:{:06.3}", t - f64::from(minutes * 60))
}

fn unit_span(least: f32, most: f32, decimals: usize, unit: &str) -> Span<'_> {
    Span {
        unit,
        ..span(least, most, decimals)
    }
}

/// Beside the beatmap. None: it could not be copied.
fn copy_beside(from: &Path, home: &Path) -> Option<PathBuf> {
    let stem = from.file_stem()?.to_string_lossy();
    let mut to = home.join(from.file_name()?);
    let mut n = 2;
    while to.exists() {
        let mut name = format!("{stem} {n}");
        if let Some(e) = from.extension() {
            name += &format!(".{}", e.to_string_lossy());
        }
        to = home.join(name);
        n += 1;
    }
    std::fs::copy(from, &to).ok().map(|_| to)
}

impl RhythmEditor {
    /// `is_new`: the first orbs are placed by listening to the song.
    pub fn new(
        file: &Path,
        map: &Beatmap,
        is_new: bool,
        video: &mut VideoPlayer,
        waits: bool,
    ) -> Self {
        let mut e = Self {
            file: file.into(),
            map: map.clone(),
            saved: map.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
            clock: SongClock::default(),
            reading: Later::default(),
            peaks: Vec::new(),
            listening: Later::default(),
            placed: (String::new(), 0),
            copying: Later::default(),
            copy_failed: false,
            wants_video: false,
            waits,
            unit: 1.0,
            shows_song: false,
            time: 0.0,
            playing: false,
            must_seek: false,
            snap: false,
            save_failed: false,
            rate: 1.0,
            tool: OrbType::Tap,
            new_hold: 1000.0,
            selected: 0,
            beats: Vec::new(),
            drag: Drag::None,
            grab: [0.0; 2],
            grab_time: 0.0,
            pixels_per_second: 0.0,
            view_start: 0.0,
        };
        e.read_peaks();
        if is_new {
            e.listen();
        }
        video.set_rate(e.rate.into());
        e.go_to(video, e.map.start);
        e
    }

    pub fn take_map(self) -> Beatmap {
        self.map
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    /// Of the part that is played.
    fn end(&self, video: &VideoPlayer) -> f64 {
        if self.map.end > 0.0 {
            self.map.end
        } else {
            video.duration()
        }
    }

    fn snapped(&self, time: f64) -> f64 {
        if self.snap { self.map.snap(time) } else { time }
    }

    fn read_peaks(&mut self) {
        let video = self.map.video.clone();
        self.peaks.clear();
        self.reading = Later::new(move || read_audio_peaks(&video, PEAKS_PER_SECOND));
    }

    fn listen(&mut self) {
        let look = self.map.clone();
        self.listening = Later::new(move || listen_to_song(&read_sound_track(&look.video), &look));
    }

    fn place_first_orbs(&mut self, found: AutoMap) {
        self.commit();
        if !self.map.orbs.is_empty() {
            return; // the person was faster
        }
        let untouched = Beatmap::default();
        let m = &mut self.map;
        if found.bpm > 0.0 && m.bpm == untouched.bpm && m.first_beat == untouched.first_beat {
            (m.bpm, m.first_beat) = (found.bpm, found.first_beat);
        }
        let count = found.orbs.len();
        for o in found.orbs {
            self.map.add(o);
        }
        self.commit();
        let text = if count == 0 {
            "No music was found to place the first orbs".into()
        } else {
            let bpm = crate::text::short(self.map.bpm);
            format!("{count} orbs placed from the music, {bpm} BPM. Undo removes them")
        };
        self.placed = (text, self.undo.len());
    }

    /// Before closing: waits for what is still being done and saves.
    pub fn finish(&mut self, video: &mut VideoPlayer) {
        if let Some(fresh) = self.copying.take(true).flatten() {
            self.map.video = fresh;
        }
        if let Some(found) = self.listening.take(true) {
            self.place_first_orbs(found);
        }
        self.commit();
        video.pause();
    }

    pub fn change_video(&mut self, video: &mut VideoPlayer, file: PathBuf) {
        self.playing = false;
        if file != self.map.video {
            // the cut was made for the other one
            (self.map.start, self.map.end) = (0.0, 0.0);
        }
        self.map.video = file;
        video.open(&self.map.video, false);
        self.read_peaks();
        if self.listening.is_going() {
            self.listen();
        }
        self.go_to(video, self.map.start);
    }

    fn go_to(&mut self, video: &VideoPlayer, time: f64) {
        let lasts = video.duration();
        let time = if lasts > 0.0 { time.min(lasts) } else { time };
        self.time = time.max(0.0);
        self.must_seek = true;
    }

    fn toggle_play(&mut self, video: &mut VideoPlayer) {
        if self.playing {
            video.pause();
            self.go_to(video, self.time); // the image of exactly this instant
        } else if video.is_ready() {
            let (lasts, end) = (video.duration(), self.end(video));
            if lasts > 0.0 && (self.time >= lasts - 0.05 || (self.time - end).abs() < 0.05) {
                self.go_to(video, self.map.start);
            }
            if std::mem::take(&mut self.must_seek) {
                video.seek(self.time);
            }
            self.clock = SongClock::from(self.time);
            video.set_rate(self.rate.into());
            video.play();
        } else {
            return;
        }
        self.playing = !self.playing;
    }

    pub fn update(&mut self, video: &mut VideoPlayer, dt: f32) {
        if let Some(p) = self.reading.take(self.waits) {
            self.peaks = p;
        }
        if let Some(found) = self.listening.take(self.waits) {
            self.place_first_orbs(found);
        }
        // dragging asks for many instants: only the newest matters
        if self.must_seek && video.is_ready() && !video.is_seeking() {
            self.must_seek = false;
            video.seek(self.time);
            if self.playing {
                self.clock = SongClock::from(self.time);
            }
        }
        if !self.playing || self.must_seek || video.is_seeking() {
            return;
        }
        (self.clock).update(dt.into(), video.time(), self.rate.into());
        let before = std::mem::replace(&mut self.time, self.clock.time);
        let end = self.map.end;
        if video.has_ended() {
            self.playing = false;
        } else if end > 0.0 && before < end && self.time >= end {
            self.toggle_play(video);
            self.go_to(video, end);
        }
    }

    /// When a change is finished: file and undo.
    fn commit(&mut self) {
        if self.map == self.saved {
            return;
        }
        let before = std::mem::replace(&mut self.saved, self.map.clone());
        self.undo.push(before);
        if self.undo.len() > MOST_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.save();
    }

    fn save(&mut self) {
        self.save_failed = self.map.save(&self.file).is_err();
    }

    /// `back`: undoes; otherwise does it again.
    fn undo(&mut self, video: &mut VideoPlayer, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(other) = from.pop() else { return };
        self.saved = other.clone();
        let now = std::mem::replace(&mut self.map, other);
        let same_video = now.video == self.map.video;
        to.push(now);
        if !same_video {
            self.change_video(video, self.map.video.clone());
        }
        self.save();
    }

    /// The new one has the largest id.
    fn select_newest(&mut self) {
        let ids = self.map.orbs.iter().map(|o| o.id);
        self.selected = ids.max().unwrap_or(0).max(self.selected);
    }

    fn add_orb(&mut self, x: f32, y: f32) {
        self.map.add(Orb {
            kind: self.tool,
            time: self.snapped(self.time),
            x,
            y,
            hold: self.new_hold,
            id: 0,
        });
        self.select_newest();
    }

    fn remove_orb(&mut self, id: u32) {
        self.map.orbs.retain(|o| o.id != id);
        if self.selected == id {
            self.selected = 0;
        }
    }

    /// Following the beat with a key finds the BPM and where the grid starts.
    fn tap_beat(&mut self) {
        if !self.playing {
            return;
        }
        let now = self.time;
        if (self.beats.last()).is_some_and(|last| now - last > 2.5 || now <= *last) {
            self.beats.clear();
        }
        self.beats.push(now);
        let n = self.beats.len();
        if n < 5 {
            return;
        }
        let beat = (now - self.beats[0]) / (n - 1) as f64;
        let all = self.beats.iter().enumerate();
        let phase: f64 = all.map(|(i, b)| (b - i as f64 * beat) / n as f64).sum();
        self.map.bpm = ((60.0 / beat) as f32).clamp(20.0, 400.0);
        self.map.first_beat = (phase.max(0.0) % beat) as f32;
    }

    fn shortcuts(&mut self, kit: &MenuKit, video: &mut VideoPlayer) {
        let d = &kit.desk;
        if d.typing() {
            return;
        }
        let once = |k: usize| d.key_pressed(k);
        let again = |k: usize| d.key_again(k);
        if d.key(key::CONTROL) {
            if again(b'Z'.into()) {
                self.undo(video, true);
            }
            if again(b'Y'.into()) {
                self.undo(video, false);
            }
            if once(b'D'.into()) {
                let time = self.snapped(self.time);
                if let Some(copy) = self.map.find(self.selected).copied() {
                    self.map.add(Orb { time, ..copy });
                    self.select_newest();
                }
            }
            return;
        }
        if once(key::SPACE) {
            self.toggle_play(video);
        }
        if once(b'1'.into()) {
            self.tool = OrbType::Tap;
        }
        if once(b'2'.into()) {
            self.tool = OrbType::Hold;
        }
        if once(b'B'.into()) {
            self.tap_beat();
        }
        if once(key::DELETE) && self.selected != 0 {
            self.remove_orb(self.selected);
        }
        let step = if self.snap {
            60.0 / f64::from(self.map.bpm) / f64::from(self.map.division)
        } else {
            0.1
        };
        if again(key::LEFT) {
            self.go_to(video, self.snapped(self.time - step));
        }
        if again(key::RIGHT) {
            self.go_to(video, self.snapped(self.time + step));
        }
        if again(key::COMMA) {
            self.go_to(video, self.time - FRAME);
        }
        if again(key::PERIOD) {
            self.go_to(video, self.time + FRAME);
        }
        if once(key::HOME) {
            self.go_to(video, self.map.start);
        }
        if once(key::END) {
            self.go_to(video, self.end(video));
        }
        if once(b'I'.into()) {
            self.map.start_at(self.time);
        }
        if once(b'O'.into()) {
            self.map.end_at(self.time);
        }
    }

    /// `place`: image of the room, for who prefers it to the video.
    pub fn draw(
        &mut self,
        kit: &mut MenuKit,
        video: &mut VideoPlayer,
        settings: &mut Settings,
        place: Option<&TextureView>,
    ) -> Exit {
        // Shift: the opposite while it is held
        self.snap = (settings.editor_snap > 0.0) != kit.desk.key(key::SHIFT);
        kit.begin("beatmap editor", 1.0);
        self.unit = kit.art.unit();
        self.shortcuts(kit, video);
        let exit = self.toolbar(kit, video);
        let (panel_x, tall) = (kit.width() - SIDE - PANEL_WIDE, BOTTOM_Y - TOP_Y);
        let room = [panel_x - 28.0 - SIDE, tall];
        self.preview(kit, video, [SIDE, TOP_Y], room, place);
        self.panel(kit, video, [panel_x, TOP_Y], [PANEL_WIDE, tall]);
        self.transport(kit, video, settings, 790.0);
        self.song_bar(kit, video, 850.0);
        let size = [kit.width() - 2.0 * SIDE, 180.0];
        self.timeline(kit, video, [SIDE, 876.0], size);
        // Alt + wheel: through the song, by the same distance on the timeline whatever its zoom
        let (u, d) = (self.unit, &kit.desk);
        let over_panel = d.mouse[0] >= panel_x * u && d.mouse[1] <= BOTTOM_Y * u;
        if d.key(key::ALT) && d.wheel != 0.0 && !over_panel {
            let by = d.wheel * 80.0 * u / self.pixels_per_second;
            self.go_to(video, self.time - f64::from(by));
        }
        if !kit.desk.down[0] && !kit.desk.holds_any() {
            self.drag = Drag::None;
            self.commit();
        }
        kit.end();
        exit
    }

    fn toolbar(&mut self, kit: &mut MenuKit, video: &mut VideoPlayer) -> Exit {
        const Y: f32 = 42.0;
        const TALL: f32 = 48.0;
        const GAP: f32 = 8.0;
        const TEXT_X: f32 = 190.0;
        let mut exit = Exit::None;
        if kit.button("SONGS", [SIDE, Y], [110.0, TALL]) {
            exit = Exit::Menu;
        }
        let click = HudSound::MenuClick;
        let mut x = kit.width() - SIDE - 200.0;
        let size = [200.0, TALL];
        if kit.button_with("PLAY THE SONG", [x, Y], size, Look::Main, true, click) {
            exit = Exit::Play;
        }
        x -= 180.0 + GAP;
        if kit.button("PLAY FROM HERE", [x, Y], [180.0, TALL]) {
            exit = Exit::PlayFromHere;
        }
        x -= 90.0 + 3.0 * GAP;
        let (size, on) = ([90.0, TALL], !self.redo.is_empty());
        if kit.button_with("REDO", [x, Y], size, Look::Plain, on, click) {
            self.undo(video, false);
        }
        kit.tip("Ctrl + Y");
        x -= 90.0 + GAP;
        let on = !self.undo.is_empty();
        if kit.button_with("UNDO", [x, Y], size, Look::Plain, on, click) {
            self.undo(video, true);
        }
        kit.tip("Ctrl + Z");

        let wrong = self.save_failed || !video.error().is_empty();
        let news = if self.save_failed {
            "The file could not be saved"
        } else if wrong {
            video.error()
        } else if self.listening.is_going() {
            LISTENING
        } else if !self.placed.0.is_empty() && self.placed.1 == self.undo.len() {
            &self.placed.0
        } else {
            "Saved automatically"
        };
        let room = x - TEXT_X - 24.0;
        let title = kit.shortened(Face::Title, 22.0, &self.map.title, room);
        (kit.art).text(Face::Title, 22.0, [TEXT_X, 38.0], &title, bone(1.0));
        let news = kit.shortened(Face::Regular, 10.5, news, room);
        let c = if wrong { red(1.0) } else { bone(0.6) };
        (kit.art).text(Face::Regular, 10.5, [TEXT_X, 72.0], &news, c);
        exit
    }

    /// Click: new orb at this instant of the video. On an orb: select and drag. Right click: remove.
    fn preview(
        &mut self,
        kit: &mut MenuKit,
        video: &VideoPlayer,
        at: At,
        room: At,
        place: Option<&TextureView>,
    ) {
        let u = self.unit;
        kit.art.rect(at, room, color(0.0, 0.0, 0.0, 0.45));
        let mut size = [room[0] * u, room[0] * u / VIDEO_ASPECT];
        if size[1] > room[1] * u {
            size = [room[1] * u * VIDEO_ASPECT, room[1] * u];
        }
        let pos = [0, 1].map(|k| at[k] * u + (room[k] * u - size[k]) / 2.0);
        let area = VideoArea { pos, size };
        let far = area.at(1.0, 1.0);
        let id = kit.desk.id("area");
        (kit.desk).press(id, [pos[0], pos[1], far[0], far[1]]);
        let hovered = kit.desk.is_over();
        let mouse = [0, 1].map(|k| (kit.desk.mouse[k] - pos[k]) / size[k]);
        // the whole orb stays on the screen
        let my = self.map.size;
        let mx = my / VIDEO_ASPECT;
        let (x, y) = (mouse[0].clamp(mx, 1.0 - mx), mouse[1].clamp(my, 1.0 - my));

        let under = self.map.orbs.iter().find(|o| {
            is_visible(&self.map, o, self.time)
                && RhythmGame::is_inside(&self.map, o, mouse[0], mouse[1])
        });
        let under = under.copied();
        if let (true, Some(o)) = (hovered && kit.desk.clicked[1], under) {
            self.remove_orb(o.id);
        } else if hovered && kit.desk.clicked[0] && video.is_ready() {
            if let Some(o) = under.filter(|_| !self.playing) {
                self.selected = o.id;
                self.drag = Drag::Move;
                self.grab = [o.x - x, o.y - y];
            } else {
                self.add_orb(x, y);
                self.grab = [0.0; 2];
                self.grab_time = self.time;
                self.drag = if !self.playing {
                    Drag::Move
                } else if self.tool == OrbType::Hold {
                    Drag::Length
                } else {
                    Drag::Place
                };
            }
        }
        let now = self.snapped(self.time);
        let (drag, grab) = (self.drag, self.grab);
        if let Some(o) = self.map.find(self.selected) {
            if drag == Drag::Move && kit.desk.dragging(3.0) {
                o.x = (x + grab[0]).clamp(mx, 1.0 - mx);
                o.y = (y + grab[1]).clamp(my, 1.0 - my);
            }
            // with the video running, a hold lasts while the button is down
            if drag == Drag::Length {
                o.hold = ((now - o.time) as f32 * 1000.0).max(200.0);
                self.new_hold = o.hold;
            }
        }

        let selected = self.map.find(self.selected).copied();
        let to = &mut kit.art.list;
        to.push_clip(pos, far, true);
        match place {
            Some(p) => area.show(to, p, [0.0; 2]),
            None => draw_video(to, &area, video),
        }
        draw_orbs(to, &area, &self.map, self.time);
        let r = self.map.size * size[1];
        if let Some(o) = selected.filter(|o| is_visible(&self.map, o, self.time)) {
            let c = area.at(o.x, o.y);
            to.circle(c, r + 5.0 * u, SELECTED_COLOR, 0, 2.0 * u);
        }
        if hovered && under.is_none() && self.drag == Drag::None {
            let c = if self.tool == OrbType::Hold {
                rgba(255, 214, 92, 110)
            } else {
                rgba(255, 255, 255, 110)
            };
            to.circle(area.at(x, y), r, c, 0, 2.0 * u);
        }
        let says = if !video.is_ready() {
            let e = video.error();
            (
                0.5,
                if e.is_empty() {
                    "Loading the video..."
                } else {
                    e
                },
            )
        } else if !self.map.orbs.is_empty() {
            (0.0, "")
        } else if self.listening.is_going() {
            (0.93, LISTENING)
        } else {
            (
                0.93,
                "Click to place an orb at this moment. With the video playing, click along with the music.",
            )
        };
        if !says.1.is_empty() {
            let p = area.at(0.5, says.0).map(|v| v / u);
            kit.middle(Face::Medium, 13.0, p, says.1, PLAIN);
        }
        kit.art.list.pop_clip();
    }

    fn transport(
        &mut self,
        kit: &mut MenuKit,
        video: &mut VideoPlayer,
        settings: &mut Settings,
        y: f32,
    ) {
        const TALL: f32 = 40.0;
        const GAP: f32 = 6.0;
        const APART: f32 = 20.0;
        const DIVISIONS: [i32; 6] = [1, 2, 3, 4, 6, 8];
        /// Of the number of the volume.
        const BOX: f32 = 76.0;
        let mut x = SIDE;
        let mut place = |wide: f32, after: f32| {
            let at = [x, y];
            x += wide + after;
            at
        };
        let name = if self.playing {
            "PAUSE##play"
        } else {
            "PLAY##play"
        };
        let (at, size) = (place(110.0, GAP), [110.0, TALL]);
        if kit.button_with(name, at, size, Look::Main, true, HudSound::MenuClick) {
            self.toggle_play(video);
        }
        kit.tip("Space");
        if kit.button("-1", place(48.0, GAP), [48.0, TALL]) {
            self.go_to(video, self.time - FRAME);
        }
        kit.tip("One frame back. Comma does the same, and the arrows move by the beat grid");
        if kit.button("+1", place(48.0, APART), [48.0, TALL]) {
            self.go_to(video, self.time + FRAME);
        }
        kit.tip("One frame ahead. Period does the same, and the arrows move by the beat grid");
        let at = place(190.0, 0.0);
        let (now, all) = (clock_text(self.time), clock_text(video.duration()));
        let below = at[1] + 11.0;
        (kit.art).text(Face::Medium, 12.0, [at[0], below], &now, bone(1.0));
        let (at, all) = ([at[0] + 84.0, below], format!("/ {all}"));
        (kit.art).text(Face::Medium, 12.0, at, &all, bone(0.5));
        for r in [0.25, 0.5, 0.75, 1.0] {
            let at = place(58.0, if r == 1.0 { APART } else { 4.0 });
            let name = format!("{}%", (r * 100.0) as i32);
            if kit.lit(&name, at, [58.0, TALL], self.rate == r) {
                self.rate = r;
                video.set_rate(r.into());
            }
        }
        let turned = |v: f32| if v > 0.0 { 0.0 } else { 1.0 };
        let at = place(170.0, 4.0);
        if kit.lit("SNAP TO THE BEAT", at, [170.0, TALL], self.snap) {
            settings.editor_snap = turned(settings.editor_snap);
        }
        kit.tip("On: orbs stick to the lines of the grid. Off: they go exactly where you put them. Hold Shift for the opposite");
        let names = DIVISIONS.map(|d| format!("1/{d}"));
        let now = DIVISIONS.iter().position(|d| *d == self.map.division);
        let mut now = now.unwrap_or(usize::MAX);
        let at = place(90.0, APART);
        if kit.choice("division", (at, [90.0, TALL]), &mut now, &names, &[]) {
            self.map.division = DIVISIONS[now];
        }
        let shows = settings.editor_video > 0.0;
        if kit.lit("VIDEO", place(90.0, APART), [90.0, TALL], shows) {
            settings.editor_video = turned(settings.editor_video);
            self.go_to(video, self.time); // brings the image of this instant
        }
        kit.tip("Off: shows the place where the song is played, seen from the front");
        // the volume takes what is left
        (kit.art).text(Face::Medium, 10.5, [x, y + 12.0], "MUSIC", bone(0.7));
        x += kit.text_wide(Face::Medium, 10.5, "MUSIC") + 22.0;
        let mut percent = (settings.music_volume * 100.0).round();
        let wide = (kit.width() - SIDE - BOX - 30.0 - x).min(300.0);
        let s = unit_span(0.0, 100.0, 0, "%");
        let at = [x, y + TALL / 2.0];
        if kit.slide("music", at, (wide, BOX), &mut percent, &s) {
            settings.music_volume = percent / 100.0;
        }
    }

    /// The whole song, with what is cut from it darker. Click or drag: go there.
    fn song_bar(&mut self, kit: &mut MenuKit, video: &VideoPlayer, y: f32) {
        let at = [SIDE, y];
        let size = [kit.width() - 2.0 * SIDE, 10.0];
        let lasts = video.duration().max(0.001);
        let room = [size[0], size[1] + 12.0];
        kit.zone_with("song", [at[0], at[1] - 6.0], room, None, None);
        let w = kit.warm();
        if kit.desk.is_held() {
            let part = (kit.desk.mouse[0] / self.unit - at[0]) / size[0];
            let t = f64::from(part.clamp(0.0, 1.0)) * lasts;
            if (t - self.time).abs() / lasts * f64::from(size[0] * self.unit) >= 1.0 {
                self.go_to(video, t);
            }
        }
        let x = |t: f64| at[0] + size[0] * (t / lasts).clamp(0.0, 1.0) as f32;
        let (start, now) = (x(self.map.start), x(self.time));
        kit.art.rect(at, size, bone(0.12 + 0.06 * w));
        let played = [x(self.end(video)) - start, size[1]];
        kit.art.rect([start, at[1]], played, bone(0.16));
        let from = start.min(now);
        (kit.art).rect([from, at[1]], [now - from, size[1]], accent(0.55));
        let mark = [4.0, size[1] + 8.0];
        (kit.art).rect([now - 2.0, at[1] - 4.0], mark, bone(1.0));
    }

    /// Sound, beat grid and orbs. Click: go there. Dragging an orb changes its time, and the end of a hold its duration.
    fn timeline(&mut self, kit: &mut MenuKit, video: &VideoPlayer, at: At, room: At) {
        let u = self.unit;
        let (pos, size) = (at.map(|v| v * u), room.map(|v| v * u));
        let far = [pos[0] + size[0], pos[1] + size[1]];
        if self.pixels_per_second <= 0.0 {
            self.pixels_per_second = 160.0 * u;
        }
        let id = kit.desk.id("timeline");
        (kit.desk).press(id, [pos[0], pos[1], far[0], far[1]]);
        let hovered = kit.desk.is_over();
        let mouse = kit.desk.mouse;
        if hovered && kit.desk.wheel != 0.0 && !kit.desk.key(key::ALT) {
            let zoom = self.pixels_per_second * 1.2f32.powf(kit.desk.wheel);
            self.pixels_per_second = zoom.clamp(20.0 * u, 1200.0 * u);
        }
        let each = f64::from(self.pixels_per_second);
        let edge = 20.0 * u;
        let dragging = matches!(
            self.drag,
            Drag::Seek | Drag::Time | Drag::End | Drag::CutStart | Drag::CutEnd
        );
        let along = f64::from(kit.desk.dt * 400.0 * u) / each;
        if !dragging {
            self.view_start = self.time - f64::from(size[0]) * 0.4 / each;
        } else if mouse[0] < pos[0] + edge {
            self.view_start -= along;
        } else if mouse[0] > far[0] - edge {
            self.view_start += along;
        }
        let first = self.view_start;
        let to_x = |t: f64| pos[0] + ((t - first) * each) as f32;
        let mouse_time = first + f64::from(mouse[0] - pos[0]) / each;
        let lane = pos[1] + size[1] * 0.74;
        let r = (11.0 * u).min(size[1] * 0.16);

        // the orb under the mouse, and whether it is on the end of a hold
        let mut under: Option<(Orb, bool)> = None;
        if hovered && (mouse[1] - lane).abs() < r + 4.0 * u {
            for o in &self.map.orbs {
                let end = o.kind == OrbType::Hold && (mouse[0] - to_x(o.end())).abs() < 6.0 * u;
                if end || (mouse[0] - to_x(o.time)).abs() <= r {
                    under = Some((*o, end));
                }
            }
        }
        // the ends of the part that is played, by the tabs at the top
        let (lasts, song_end) = (video.duration(), self.end(video));
        let tab = 14.0 * u;
        let on_tabs = hovered && under.is_none() && mouse[1] < pos[1] + tab && lasts > 0.0;
        let (from, to) = (to_x(self.map.start), to_x(song_end));
        let on_start = on_tabs && mouse[0] >= from - 2.0 * u && mouse[0] < from + tab;
        let on_end = on_tabs && !on_start && mouse[0] > to - tab && mouse[0] <= to + 2.0 * u;
        if on_start {
            kit.tip("The song starts here");
        } else if on_end {
            kit.tip("The song ends here");
        }
        let pulls = matches!(self.drag, Drag::End | Drag::CutStart | Drag::CutEnd);
        if under.is_some_and(|o| o.1) || on_start || on_end || pulls {
            kit.desk.cursor = Cursor::Sides;
        }
        if hovered
            && kit.desk.clicked[1]
            && let Some((o, _)) = under
        {
            self.remove_orb(o.id);
        }
        if hovered && kit.desk.clicked[0] {
            self.drag = match under {
                _ if on_start => Drag::CutStart,
                _ if on_end => Drag::CutEnd,
                None => Drag::Seek,
                Some((_, true)) => Drag::End,
                Some(_) => Drag::Time,
            };
            if let Some((o, _)) = under {
                self.selected = o.id;
                self.grab_time = o.time - mouse_time;
            }
        }
        let pulled = kit.desk.dragging(3.0);
        let t = self.snapped(mouse_time);
        match self.drag {
            Drag::Seek if (mouse_time - self.time).abs() * each >= 1.0 => {
                self.go_to(video, mouse_time);
            }
            Drag::CutStart if pulled => {
                self.map.start_at(t.min(song_end - 1.0));
                kit.bubble(&clock_text(self.map.start));
            }
            Drag::CutEnd if pulled => {
                if t >= lasts - 0.05 {
                    self.map.end = 0.0;
                } else {
                    self.map.end_at(t.max(self.map.start + 1.0));
                }
                kit.bubble(&clock_text(self.end(video)));
            }
            Drag::Time if pulled => {
                let t = self.snapped(mouse_time + self.grab_time).max(0.0);
                if let Some(o) = self.map.find(self.selected) {
                    o.time = t;
                    self.map.sort();
                    kit.bubble(&clock_text(t));
                }
            }
            Drag::End if pulled => {
                if let Some(o) = self.map.find(self.selected) {
                    o.hold = ((t - o.time) as f32 * 1000.0).max(100.0);
                    self.new_hold = o.hold;
                    kit.bubble(&format!("{} ms", o.hold.round() as i32));
                }
            }
            _ => {}
        }
        kit.art.list.push_clip(pos, far, true);
        kit.art.list.rect(pos, far, GROUND);
        self.draw_sound(kit, at, pos, size);
        self.draw_grid(kit, pos, far);
        let list = &mut kit.art.list;
        for o in &self.map.orbs {
            let (a, b) = (to_x(o.time), to_x(o.end()));
            if b < pos[0] - r || a > far[0] + r {
                continue;
            }
            let c = match o.kind {
                _ if o.id == self.selected => SELECTED_COLOR,
                OrbType::Hold => HOLD_COLOR,
                OrbType::Tap => TAP_COLOR,
            };
            if o.kind == OrbType::Hold {
                let (half, high) = (r * 0.45, r * 0.8);
                let pale = c & 0x00FF_FFFF | 0x8000_0000;
                list.rect([a, lane - half], [b, lane + half], pale);
                let w = 2.0 * u;
                list.rect([b - w, lane - high], [b + w, lane + high], c);
            }
            list.disc([a, lane], r, GROUND, 0);
            list.circle([a, lane], r, c, 0, 2.5 * u);
        }
        if lasts > 0.0 {
            let (from, to) = (to_x(self.map.start), to_x(self.end(video)));
            if from > pos[0] {
                list.rect(pos, [from, far[1]], CUT_SHADE);
            }
            if to < far[0] {
                list.rect([to, pos[1]], far, CUT_SHADE);
            }
            let y = pos[1];
            for x in [from, to] {
                list.rect([x - u, y], [x + u, far[1]], CUT_COLOR);
            }
            let left = [[from, y], [from + tab, y], [from, y + tab]];
            let right = [[to, y], [to, y + tab], [to - tab, y]];
            list.convex(&left, CUT_COLOR, false);
            list.convex(&right, CUT_COLOR, false);
        }
        let x = to_x(self.time);
        list.rect([x - u, pos[1]], [x + u, far[1]], rgba(255, 90, 80, 255));
        list.pop_clip();
    }

    fn draw_sound(&self, kit: &mut MenuKit, at: At, pos: At, size: At) {
        if self.peaks.is_empty() {
            if self.reading.is_going() {
                let at = [at[0] + 12.0, at[1] + 8.0];
                let text = "Reading the sound...";
                (kit.art).text(Face::Regular, 11.0, at, text, bone(0.6));
            }
            return;
        }
        let (y, high) = (pos[1] + size[1] * 0.32, size[1] * 0.28);
        let each = f64::from(self.pixels_per_second);
        for x in 0..size[0].ceil() as usize {
            let from = (self.view_start + x as f64 / each) * PEAKS_PER_SECOND as f64;
            let to = from + PEAKS_PER_SECOND as f64 / each;
            if to <= 0.0 {
                continue;
            }
            let all = from.max(0.0) as usize..=to as usize;
            let here = self.peaks.iter().take(all.end() + 1).skip(*all.start());
            let p = here.fold(0f32, |a, b| a.max(*b));
            if p > 0.0 {
                let x = pos[0] + x as f32;
                let (a, b) = ([x, y - p * high], [x + 1.0, y + p * high]);
                kit.art.list.rect(a, b, rgba(98, 122, 140, 255));
            }
        }
    }

    /// Strong on the beat, weak on its parts while there is room.
    fn draw_grid(&self, kit: &mut MenuKit, pos: At, far: At) {
        let (u, each) = (f64::from(self.unit), f64::from(self.pixels_per_second));
        let (division, first) = (i64::from(self.map.division), f64::from(self.map.first_beat));
        let part = 60.0 / f64::from(self.map.bpm) / division as f64;
        let skip = if part * each >= 7.0 * u { 1 } else { division };
        if part * skip as f64 * each < 5.0 * u {
            return;
        }
        let begin = ((self.view_start - first) / part / skip as f64).ceil() as i64;
        let mut k = (begin * skip).max(0);
        loop {
            let t = first + k as f64 * part;
            let x = pos[0] + ((t - self.view_start) * each) as f32;
            if x > far[0] {
                return;
            }
            let strong = if k % division == 0 { 60 } else { 22 };
            let c = rgba(255, 255, 255, strong);
            kit.art.list.line([x, pos[1]], [x, far[1]], c, 1.0);
            k += skip;
        }
    }

    /// Two pages: the orbs and the song.
    fn panel(&mut self, kit: &mut MenuKit, video: &mut VideoPlayer, at: At, size: At) {
        const TAB: f32 = 44.0;
        let half = (size[0] - 6.0) / 2.0;
        if kit.lit("ORBS", at, [half, TAB], !self.shows_song) {
            self.shows_song = false;
        }
        let beside = [at[0] + half + 6.0, at[1]];
        if kit.lit("SONG", beside, [half, TAB], self.shows_song) {
            self.shows_song = true;
        }
        let at = [at[0], at[1] + TAB + 14.0];
        let size = [size[0], size[1] - TAB - 14.0];
        if self.shows_song {
            return self.song_rows(kit, video, at, size);
        }
        let end = self.orb_rows(kit, video, at, size) + 8.0;
        let room = [size[0], at[1] + size[1] - end];
        self.orb_list(kit, video, [at[0], end], room);
    }

    /// Gives back where they end.
    fn orb_rows(&mut self, kit: &mut MenuKit, video: &VideoPlayer, at: At, size: At) -> f32 {
        const KINDS: [&str; 2] = ["Tap", "Hold"];
        let number = |k: OrbType| f32::from(u8::from(k == OrbType::Hold));
        let kind = |v: f32| {
            if v > 0.0 { OrbType::Hold } else { OrbType::Tap }
        };
        let orb = self.map.find(self.selected).copied();
        let tall = match orb.map(|o| o.kind) {
            None => 180.0,
            Some(OrbType::Hold) => 382.0,
            Some(OrbType::Tap) => 334.0,
        };
        kit.begin_panel("orb", at, [size[0], tall]);
        let mut tool = number(self.tool);
        let hint = "What a click places. The keys 1 and 2 choose it too";
        if kit.pair("New Orbs", &mut tool, KINDS, Some(hint)) {
            self.tool = kind(tool);
        }
        kit.section("SELECTED ORB");
        if let Some(mut o) = orb {
            let mut v = number(o.kind);
            if kit.pair("Type", &mut v, KINDS, None) {
                o.kind = kind(v);
            }
            let mut v = o.time as f32;
            let s = unit_span(0.0, video.duration().max(1.0) as f32, 3, " s");
            if kit.stepper("Time", &mut v, 0.01, &s, None) {
                o.time = v.into();
            }
            for (name, to) in [("Across", &mut o.x), ("Down", &mut o.y)] {
                let mut v = *to * 100.0;
                let s = unit_span(0.0, 100.0, 1, "%");
                if kit.slider(name, &mut v, &s, None) {
                    *to = v / 100.0;
                }
            }
            let s = unit_span(100.0, 60000.0, 0, " ms");
            if o.kind == OrbType::Hold && kit.stepper("Lasts", &mut o.hold, 10.0, &s, None) {
                self.new_hold = o.hold;
            }
            let names = ["GO TO IT", "BRING IT HERE", "REMOVE"];
            let hints = [
                None,
                Some("To the current moment"),
                Some("Delete, or a right click on it"),
            ];
            let pressed = kit.buttons(&names, &hints, 0);
            if pressed == Some(0) {
                self.go_to(video, o.time);
            }
            if pressed == Some(1) {
                o.time = self.snapped(self.time);
            }
            if let Some(to) = self.map.find(o.id) {
                *to = o;
            }
            self.map.sort();
            if pressed == Some(2) {
                self.remove_orb(o.id);
            }
        } else {
            kit.note("Click an orb to change it. Right click removes it. Ctrl + D copies it to the current moment.");
        }
        kit.end_list();
        at[1] + tall
    }

    fn orb_list(&mut self, kit: &mut MenuKit, video: &VideoPlayer, at: At, size: At) {
        const HEAD: f32 = 38.0;
        const ROW: f32 = 30.0;
        (kit.art).text(Face::Title, 18.0, at, "ORDER", bone(1.0));
        let many = self.map.orbs.len().to_string();
        let wide = kit.text_wide(Face::Medium, 11.0, &many);
        let beside = [at[0] + size[0] - wide, at[1] + 8.0];
        (kit.art).text(Face::Medium, 11.0, beside, &many, bone(0.6));
        let at = [at[0], at[1] + HEAD];
        kit.begin_area("order", at, [size[0], size[1] - HEAD]);
        for i in 0..self.map.orbs.len() {
            let o = self.map.orbs[i];
            let y = kit.area_top() + ROW * i as f32;
            if !kit.shows(y, ROW) {
                continue;
            }
            kit.desk.push_number(o.id.into());
            let (hover, press) = (Some(HudSound::SubtabHover), Some(HudSound::MenuClick));
            if kit.zone_with("orb", [at[0], y], [size[0], ROW], hover, press) {
                self.selected = o.id;
                self.go_to(video, o.time);
            }
            kit.desk.pop();
            let chosen = o.id == self.selected;
            let cold = if chosen {
                0.24
            } else if i % 2 == 1 {
                0.07
            } else {
                0.04
            };
            let fill = bone(cold + 0.1 * kit.warm());
            (kit.art).rect([at[0], y], [size[0], ROW - 2.0], fill);
            if chosen {
                (kit.art).rect([at[0], y], [3.0, ROW - 2.0], accent(1.0));
            }
            let mut write = |x: f32, text: &str, alpha: f32| {
                let p = [at[0] + x, y + 6.0];
                (kit.art).text(Face::Regular, 10.5, p, text, bone(alpha));
            };
            let holds = o.kind == OrbType::Hold;
            write(14.0, &(i + 1).to_string(), 0.5);
            write(74.0, if holds { "Hold" } else { "Tap" }, 1.0);
            write(164.0, &clock_text(o.time), 1.0);
            if holds {
                write(310.0, &format!("{} ms", o.hold.round() as i32), 0.7);
            }
        }
        kit.end_area(ROW * self.map.orbs.len() as f32);
    }

    /// With the video beside it, the folder of the song can be moved or given to someone else.
    fn video_copy(&mut self, kit: &mut MenuKit) {
        if self.copying.is_going() {
            kit.note("Copying the video...");
            if let Some(fresh) = self.copying.take(self.waits) {
                self.copy_failed = fresh.is_none();
                // the same images: the open one keeps playing
                if let Some(f) = fresh {
                    self.map.video = f;
                }
            }
            return;
        }
        if self.map.video.parent() == self.file.parent() {
            return;
        }
        let hint = "To move the folder or give it to someone, with everything it needs";
        let name = "COPY THE VIDEO TO THE SONG FOLDER";
        if kit.buttons(&[name], &[Some(hint)], 0).is_some() {
            let from = self.map.video.clone();
            let home = self.file.parent().unwrap_or(Path::new("")).to_path_buf();
            self.copying = Later::new(move || copy_beside(&from, &home));
        }
        if self.copy_failed {
            kit.note("The video could not be copied.");
        }
    }

    fn song_rows(&mut self, kit: &mut MenuKit, video: &VideoPlayer, at: At, size: At) {
        kit.begin_panel("song", at, size);
        kit.text_row("Title", &mut self.map.title, 128, "", None);
        let off = u32::from(self.copying.is_going());
        if kit.buttons(&["CHANGE THE VIDEO"], &[], off).is_some() {
            self.wants_video = true;
        }
        let name = text_of(Path::new(self.map.video.file_name().unwrap_or_default()));
        let name = kit.shortened(Face::Regular, 10.5, &name, size[0] - 10.0);
        kit.note(&name);
        self.video_copy(kit);
        let m = &mut self.map;
        let ms = |a, b| unit_span(a, b, 0, " ms");
        let hint = "From the orb appearing to its timing";
        let v = &mut m.approach;
        kit.slider("Preparation", v, &ms(300.0, 2000.0), Some(hint));
        let mut across = m.size * 100.0;
        let hint = "Radius, compared to the height of the video";
        let s = unit_span(3.0, 20.0, 1, "%");
        if kit.slider("Orb Size", &mut across, &s, Some(hint)) {
            m.size = across / 100.0;
        }
        let hint = "A hit farther from the timing than this, before or after, is an Ok";
        let v = &mut m.perfect;
        kit.slider("Perfect Window", v, &ms(20.0, 200.0), Some(hint));
        let hint = "How long the orb stays after its timing before it is a miss";
        kit.slider("Waits After", &mut m.late, &ms(50.0, 800.0), Some(hint));
        kit.section("BEAT GRID");
        kit.stepper("BPM", &mut m.bpm, 1.0, &span(20.0, 400.0, 2), None);
        let hint = "With the video playing, press B at least five times along with the music: it finds the BPM and the first beat";
        let s = unit_span(0.0, 60.0, 3, " s");
        kit.stepper("First Beat", &mut m.first_beat, 0.005, &s, Some(hint));
        let here = ["THE FIRST BEAT IS HERE"];
        if kit.buttons(&here, &[], 0).is_some() {
            m.first_beat = self.time as f32;
        }
        // the file of the video stays as it is
        kit.section("CUT THE SONG");
        let hints = [
            Some(
                "Key I. The beatmap starts at this moment of the video. The video file does not change",
            ),
            Some(
                "Key O. The beatmap ends at this moment of the video. The video file does not change",
            ),
            None,
        ];
        let off = if m.start <= 0.0 && m.end <= 0.0 { 4 } else { 0 };
        match kit.buttons(&["START HERE", "END HERE", "WHOLE SONG"], &hints, off) {
            Some(0) => m.start_at(self.time),
            Some(1) => m.end_at(self.time),
            Some(_) => (m.start, m.end) = (0.0, 0.0),
            None => {}
        }
        let (from, to) = (clock_text(self.map.start), clock_text(self.end(video)));
        let mut part = format!("From {from} to {to}.");
        let outside = self.map.orbs.len() - self.map.played().orbs.len();
        if outside > 0 {
            let are = if outside == 1 { "orb is" } else { "orbs are" };
            part += &format!(" {outside} {are} outside: kept, but not played.");
        }
        kit.note(&part);
        kit.end_list();
    }
}
