//! The two large parts of the studio: which pattern plays when, and the notes of one pattern.

use super::desk::Desk;
use super::drums::DRUMS;
use super::patch::Kind;
use super::piece::{Clip, MOVES, Note, Pattern, Piece, Track, note_name, scale};
use crate::editor::widgets::{self as w, Palette, icon, look};
use egui::{
    Align2, Color32, FontId, Key, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};
use std::collections::BTreeSet;

pub const HEAD: f32 = 262.0;
const RULER: f32 = 24.0;
const WAVE: f32 = 30.0;
const KEYS: f32 = 62.0;
const LANE: f32 = 46.0;
/// How far from its end a clip or a note is made longer instead of moved.
const EDGE: f32 = 7.0;

/// One for each track, calm enough to leave the notes readable.
const COLOURS: [Color32; 10] = [
    Color32::from_rgb(0xe0, 0x8a, 0x52),
    Color32::from_rgb(0x5f, 0xa8, 0xc9),
    Color32::from_rgb(0x9b, 0xb8, 0x5c),
    Color32::from_rgb(0xc9, 0x7a, 0xa6),
    Color32::from_rgb(0xd9, 0xb3, 0x4f),
    Color32::from_rgb(0x7f, 0x8f, 0xd6),
    Color32::from_rgb(0x5c, 0xb8, 0x9a),
    Color32::from_rgb(0xd0, 0x6a, 0x6a),
    Color32::from_rgb(0xa8, 0x8c, 0xc9),
    Color32::from_rgb(0xa9, 0xa3, 0x95),
];

pub fn colour(track: usize) -> Color32 {
    COLOURS[track % COLOURS.len()]
}

/// The colours of the boards, in light and dark.
#[derive(Clone, Copy)]
pub struct Skin {
    pub c: Palette,
    ground: Color32,
    /// Rows that stand out: notes that fit the key, and the track that is open.
    row: Color32,
    line: Color32,
    /// Over what comes after the end.
    after: Color32,
}
impl Skin {
    pub fn new(c: Palette) -> Self {
        let (ground, row, after) = if c.dark {
            (
                Color32::from_rgb(0x14, 0x14, 0x16),
                Color32::from_white_alpha(10),
                Color32::from_black_alpha(110),
            )
        } else {
            (
                Color32::from_rgb(0xee, 0xee, 0xf0),
                Color32::from_white_alpha(150),
                Color32::from_rgba_unmultiplied(0xb8, 0xb8, 0xc0, 90),
            )
        };
        Self {
            c,
            ground,
            row,
            line: c.dots,
            after,
        }
    }
}
const HOT: Color32 = look::ORANGE;

/// The part of a line of beats that can be seen.
#[derive(Clone, Copy)]
struct Span {
    from: f32,
    /// Points for each beat.
    zoom: f32,
}

impl Span {
    fn x(&self, r: Rect, beat: f32) -> f32 {
        r.left() + (beat - self.from) * self.zoom
    }
    fn beat(&self, r: Rect, x: f32) -> f32 {
        self.from + (x - r.left()) / self.zoom
    }
    /// The wheel moves up and down, with Shift sideways, and with Ctrl it zooms around the pointer.
    fn wheel(&mut self, ui: &Ui, r: Rect, beats: f32, down: &mut f32, tall: f32) {
        let (scroll, zoom, at) =
            ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        let Some(at) = at.filter(|p| r.contains(*p)) else {
            return;
        };
        if zoom != 1.0 {
            let under = self.beat(r, at.x);
            self.zoom = (self.zoom * zoom).clamp(3.0, 900.0);
            self.from = under - (at.x - r.left()) / self.zoom;
        }
        self.from = (self.from - scroll.x / self.zoom)
            .min(beats + 8.0 - r.width() / self.zoom * 0.5)
            .max(0.0);
        *down = (*down - scroll.y).min(tall - r.height()).max(0.0);
    }
}

enum Grip {
    /// Moves the place that is heard.
    Place,
    Clip {
        clip: usize,
        stretch: bool,
        grab: f32,
        start: Clip,
    },
    Notes {
        stretch: bool,
        grab: (f32, i32),
        start: Vec<Note>,
        heard: u8,
    },
    /// Draws a frame around notes.
    Frame(Pos2),
    Strength,
    Point(usize),
}

pub struct Board {
    pub track: usize,
    pub pattern: String,
    pub clip: Option<usize>,
    pub chosen: BTreeSet<usize>,
    /// A setting whose changes over time are shown in place of the notes.
    pub curve: Option<&'static str>,
    song: Span,
    roll: Span,
    down: f32,
    high: f32,
    grid: usize,
    /// How long and how strong the next note becomes.
    long: f32,
    strong: f32,
    grip: Option<Grip>,
    copied: Vec<Note>,
    /// What the notes were last centred on.
    shown: (usize, String),
    fit: bool,
    /// Notes to let the person hear.
    pub hear: Vec<(u8, f32)>,
    /// The beat to go on from.
    pub go: Option<f32>,
    /// Play the chosen clip again and again.
    pub again: bool,
    pub skin: Skin,
}

const GRIDS: [(&str, f32); 7] = [
    ("1 beat", 1.0),
    ("1/2", 0.5),
    ("1/3", 1.0 / 3.0),
    ("1/4", 0.25),
    ("1/6", 1.0 / 6.0),
    ("1/8", 0.125),
    ("free", 0.0),
];

fn font(size: f32) -> FontId {
    FontId::proportional(size)
}
fn drums(t: &Track) -> bool {
    t.instrument.kind == Kind::Drums
}
/// Down to a step of the grid.
fn floor(beat: f32, grid: f32) -> f32 {
    if grid > 0.0 {
        (beat / grid + 1e-3).floor() * grid
    } else {
        beat
    }
}
fn round(beat: f32, grid: f32) -> f32 {
    if grid > 0.0 {
        (beat / grid).round() * grid
    } else {
        beat
    }
}

impl Board {
    pub fn new() -> Self {
        Self {
            track: 0,
            pattern: String::new(),
            clip: None,
            chosen: BTreeSet::new(),
            curve: None,
            song: Span {
                from: 0.0,
                zoom: 14.0,
            },
            roll: Span {
                from: 0.0,
                zoom: 70.0,
            },
            down: 0.0,
            high: 0.0,
            grid: 3,
            long: 1.0,
            strong: 0.8,
            grip: None,
            copied: vec![],
            shown: (usize::MAX, String::new()),
            fit: true,
            hear: vec![],
            go: None,
            again: false,
            skin: Skin::new(look::LIGHT),
        }
    }

    /// The beats to go round in.
    pub fn round(&self, piece: &Piece) -> Option<(f32, f32)> {
        let t = piece.tracks.get(self.track).filter(|_| self.again)?;
        let c = t.clips.get(self.clip?)?;
        Some((
            c.at,
            c.at + t.patterns.get(&c.pattern)?.beats * c.times as f32,
        ))
    }

    pub fn choose(&mut self, piece: &Piece, track: usize) {
        if track != self.track {
            (self.track, self.clip, self.curve) = (track, None, None);
            self.pattern.clear();
        }
        self.keep(piece);
    }

    /// Whatever has changed, only show what exists.
    pub fn keep(&mut self, piece: &Piece) {
        self.track = self.track.min(piece.tracks.len().saturating_sub(1));
        let Some(t) = piece.tracks.get(self.track) else {
            return;
        };
        self.clip = self.clip.filter(|c| *c < t.clips.len());
        if !t.patterns.contains_key(&self.pattern) {
            self.pattern = t
                .clips
                .first()
                .map(|c| c.pattern.clone())
                .or_else(|| t.patterns.keys().next().cloned())
                .unwrap_or_default();
            self.chosen.clear();
        }
        let count = t.patterns.get(&self.pattern).map_or(0, |p| p.notes.len());
        self.chosen.retain(|n| *n < count);
        if (self.track, &self.pattern) != (self.shown.0, &self.shown.1) {
            self.chosen.clear();
        }
    }

    // Which pattern plays when

    pub fn arrange(&mut self, ui: &mut Ui, desk: &mut Desk, at: f32, levels: &[f32]) {
        let k = self.skin;
        let whole = ui.max_rect();
        let piece = desk.piece.clone();
        let paint = ui.painter().with_clip_rect(whole);
        let bar = piece.beats_in_bar as f32;
        let beats = piece.beats();
        let row = ((whole.height() - RULER - WAVE - 42.0) / piece.tracks.len().max(1) as f32)
            .clamp(30.0, 46.0);
        let time = Rect::from_min_max(whole.min + vec2(HEAD, 0.0), whole.max);
        if std::mem::take(&mut self.fit) {
            self.song = Span {
                from: 0.0,
                zoom: (time.width() - 40.0) / beats.max(bar),
            };
        }
        let rows = Rect::from_min_max(time.min + vec2(0.0, RULER + WAVE), time.max);
        self.song.wheel(
            ui,
            time,
            beats,
            &mut self.down,
            row * piece.tracks.len() as f32 + 44.0,
        );
        let song = self.song;

        // Bars and their numbers.
        paint.rect_filled(whole, 0.0, k.ground);
        let every = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0]
            .into_iter()
            .find(|n| n * bar * song.zoom > 34.0)
            .unwrap_or(128.0);
        let first = (song.from / bar).floor().max(0.0) as i32;
        let last = (song.beat(time, time.right()) / bar).ceil() as i32;
        for b in first..=last {
            let x = song.x(time, b as f32 * bar);
            if x < time.left() - 1.0 || b as f32 % every != 0.0 && bar * song.zoom < 9.0 {
                continue;
            }
            let strong = b as f32 % every == 0.0;
            paint.vline(
                x,
                whole.y_range(),
                Stroke::new(
                    1.0,
                    if strong {
                        k.line.gamma_multiply(0.8)
                    } else {
                        k.line.gamma_multiply(0.35)
                    },
                ),
            );
            if strong {
                paint.text(
                    pos2(x + 4.0, whole.top() + 3.0),
                    Align2::LEFT_TOP,
                    b + 1,
                    font(11.0),
                    k.c.muted,
                );
            }
        }
        // The finished sound.
        let strip = Rect::from_min_size(time.min + vec2(0.0, RULER), vec2(time.width(), WAVE));
        if let Some(known) = &desk.known {
            let seconds = known.report["seconds"].as_f64().unwrap_or(0.0) as f32;
            let each = seconds * piece.tempo / 60.0 / known.wave.len().max(1) as f32;
            let tint = HOT.gamma_multiply(0.55);
            for (i, v) in known.wave.iter().enumerate() {
                let x = song.x(time, i as f32 * each);
                if time.x_range().contains(x) {
                    let h = (v * WAVE * 0.5).max(0.5);
                    paint.vline(
                        x,
                        strip.center().y - h..=strip.center().y + h,
                        Stroke::new((each * song.zoom).max(1.0), tint),
                    );
                }
            }
        }
        // After the end of the piece nothing starts.
        let end = song.x(time, beats);
        paint.rect_filled(
            Rect::from_min_max(pos2(end.max(time.left()), time.top()), time.max),
            0.0,
            k.after,
        );

        let clips = ui.painter().with_clip_rect(rows);
        let down = self.down;
        let place = |i: usize| {
            Rect::from_min_size(
                rows.min + vec2(0.0, i as f32 * row - down),
                vec2(rows.width(), row),
            )
        };
        let solo = piece.tracks.iter().any(|t| t.solo);
        let mut boxes: Vec<(usize, usize, Rect)> = vec![];
        for (i, t) in piece.tracks.iter().enumerate() {
            let r = place(i);
            if !r.intersects(rows) {
                continue;
            }
            if i == self.track {
                clips.rect_filled(r, 0.0, k.row);
            }
            clips.hline(
                r.x_range(),
                r.bottom(),
                Stroke::new(1.0, k.line.gamma_multiply(0.5)),
            );
            let heard = !t.mute && (!solo || t.solo);
            for (n, c) in t.clips.iter().enumerate() {
                let Some(p) = t.patterns.get(&c.pattern) else {
                    continue;
                };
                let one = p.beats * song.zoom;
                let b = Rect::from_min_size(
                    pos2(song.x(time, c.at), r.top() + 2.0),
                    vec2(one * c.times as f32, row - 4.0),
                );
                boxes.push((i, n, b));
                if b.intersects(rows) {
                    clip(
                        &clips,
                        b,
                        one,
                        p,
                        c,
                        if heard { colour(i) } else { k.line },
                        i == self.track && self.clip == Some(n),
                        &k,
                    );
                }
            }
        }
        // The place that is heard.
        let x = song.x(time, at);
        if time.x_range().contains(x) {
            paint.vline(x, whole.y_range(), Stroke::new(1.5, k.c.ink));
        }

        // Names, volume and level of each track.
        let left = Rect::from_min_max(whole.min, pos2(time.left(), whole.bottom()));
        paint.rect_filled(left, 0.0, k.c.panel);
        paint.vline(time.left(), whole.y_range(), Stroke::new(1.0, k.line));
        for (i, t) in piece.tracks.iter().enumerate() {
            let r = place(i);
            let r = Rect::from_min_max(pos2(left.left(), r.top()), pos2(left.right(), r.bottom()));
            if r.top() >= rows.top() - 1.0 && r.bottom() <= rows.bottom() + 1.0 {
                self.header(ui, desk, r, i, t, levels.get(i).copied().unwrap_or(0.0));
            }
        }
        let foot = Rect::from_min_size(
            pos2(left.left() + 10.0, place(piece.tracks.len()).top() + 5.0),
            vec2(HEAD - 20.0, 30.0),
        );
        if foot.top() >= rows.top() && foot.bottom() <= rows.bottom() + 2.0 {
            let a = look::tap(ui, "Add an instrument", foot);
            let p = ui.painter();
            p.rect_filled(
                foot,
                look::round(13.0),
                look::hover(&k.c, k.c.fill, look::lit(ui, &a)),
            );
            look::icon(
                p,
                icon::PLUS,
                pos2(foot.left() + 18.0, foot.center().y),
                14.0,
                2.4,
                HOT,
            );
            look::text(
                p,
                pos2(foot.left() + 32.0, foot.center().y),
                Align2::LEFT_CENTER,
                "Add an instrument",
                13.5,
                550.0,
                k.c.ink,
            );
            if let Some(Some(name)) = w::menu(&k.c, &a, 300.0, |ui| {
                super::panel::preset_menu(ui, &k.c, "")
            }) {
                let mut at = 0;
                desk.edit(|p| at = add_track(p, name));
                desk.commit();
                self.choose(&desk.piece.clone(), at);
            }
        }

        // The mouse.
        let resp = ui.interact(time, ui.scope_id().with("song"), Sense::click_and_drag());
        let Some(p) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let beat = song.beat(time, p.x).max(0.0);
        // Clips fit bars, or beats when there is room for them.
        let fine = if ui.input(|i| i.modifiers.alt) {
            0.0
        } else if song.zoom * bar > 60.0 {
            1.0
        } else {
            bar
        };
        let under = boxes
            .iter()
            .rev()
            .find(|b| b.2.contains(p) && rows.contains(p))
            .copied();
        if resp.hovered() {
            match under {
                Some((.., b)) if p.x > b.right() - EDGE => {
                    ui.set_cursor_icon(egui::CursorIcon::ResizeHorizontal)
                }
                Some(_) => ui.set_cursor_icon(egui::CursorIcon::Grab),
                None => {}
            }
        }
        if resp.contains_pointer() && ui.input(|i| i.pointer.button_pressed(PointerButton::Primary))
        {
            if p.y < rows.top() {
                self.grip = Some(Grip::Place);
            } else if let Some((track, n, b)) = under {
                self.choose(&piece, track);
                let start = piece.tracks[track].clips[n].clone();
                (self.clip, self.pattern) = (Some(n), start.pattern.clone());
                self.grip = Some(Grip::Clip {
                    clip: n,
                    stretch: p.x > b.right() - EDGE,
                    grab: beat,
                    start,
                });
            } else if let Some(i) = (0..piece.tracks.len()).find(|i| place(*i).contains(p)) {
                self.choose(&piece, i);
                self.clip = None;
            }
        }
        if resp.double_clicked() && p.y > rows.top() && under.is_none() {
            // An empty place gets the pattern that is open.
            let at = floor(beat, fine);
            let name = self.pattern.clone();
            let mut n = None;
            desk.edit(|p| {
                if let Some(t) = p.tracks.get_mut(self.track) {
                    if t.patterns.is_empty() {
                        t.patterns.insert(
                            "a".into(),
                            Pattern {
                                beats: p.beats_in_bar as f32,
                                notes: vec![],
                            },
                        );
                    }
                    let name = if t.patterns.contains_key(&name) {
                        name
                    } else {
                        t.patterns.keys().next().cloned().unwrap_or_default()
                    };
                    t.clips.push(Clip {
                        pattern: name,
                        at,
                        times: 1,
                    });
                    n = Some(t.clips.len() - 1);
                }
            });
            self.clip = n;
        }
        if resp.contains_pointer()
            && ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary))
            && let Some((track, n, _)) = under
        {
            desk.edit(|p| drop(p.tracks[track].clips.remove(n)));
            self.clip = None;
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            return;
        }
        match &self.grip {
            Some(Grip::Place) => self.go = Some(beat.min(beats - 0.01)),
            Some(Grip::Clip {
                clip,
                stretch,
                grab,
                start,
            }) => {
                let (clip, by) = (*clip, beat - grab);
                let mut new = start.clone();
                if *stretch {
                    let one = piece.tracks[self.track]
                        .patterns
                        .get(&start.pattern)
                        .map_or(1.0, |p| p.beats);
                    new.times = (start.times as f32 + by / one).round().max(1.0) as u32;
                } else if by.abs() * song.zoom > 4.0 {
                    new.at = round(start.at + by, fine).max(0.0);
                }
                desk.edit(|p| {
                    if let Some(c) = p
                        .tracks
                        .get_mut(self.track)
                        .and_then(|t| t.clips.get_mut(clip))
                    {
                        *c = new;
                    }
                });
            }
            _ => {}
        }
    }

    fn header(&mut self, ui: &mut Ui, desk: &mut Desk, r: Rect, i: usize, t: &Track, level: f32) {
        let k = self.skin;
        let paint = ui.painter().with_clip_rect(r);
        let on = i == self.track;
        let y = r.center().y;
        if on {
            paint.rect_filled(r.shrink2(vec2(5.0, 1.0)), look::round(11.0), k.c.fill);
        }
        let name = Rect::from_min_max(r.min + vec2(5.0, 0.0), pos2(r.left() + 118.0, r.bottom()));
        let resp = ui.interact(name, ui.scope_id().with(("track", i)), Sense::click());
        paint.circle_filled(pos2(r.left() + 19.0, y), 5.5, colour(i));
        look::short(
            &paint,
            pos2(r.left() + 31.0, y),
            &t.name,
            13.5,
            if on { 600.0 } else { 450.0 },
            if on { k.c.ink } else { k.c.muted },
            84.0,
        );
        if resp
            .on_hover_text(super::panel::plain(&t.instrument.preset))
            .clicked()
        {
            self.choose(&desk.piece.clone(), i);
        }
        let mut x = r.left() + 130.0;
        for (letter, state, about, tint) in [
            ("M", t.mute, "Silent", look::HOT),
            ("S", t.solo, "Hear only this", HOT),
        ] {
            let b = Rect::from_center_size(pos2(x, y), vec2(22.0, 22.0));
            let a = look::tap(ui, &format!("{about} {i}"), b);
            let p = ui.painter();
            p.rect_filled(
                b,
                look::round(7.0),
                if state {
                    tint
                } else {
                    k.c.ink.gamma_multiply(0.06 + 0.08 * look::lit(ui, &a))
                },
            );
            look::text(
                p,
                b.center(),
                Align2::CENTER_CENTER,
                letter,
                11.0,
                650.0,
                if state { look::EMBER } else { k.c.muted },
            );
            if a.on_hover_text(about).clicked() {
                desk.edit(|p| {
                    if letter == "M" {
                        p.tracks[i].mute = !state
                    } else {
                        p.tracks[i].solo = !state
                    }
                });
            }
            x += 25.0;
        }
        // The level shows behind the volume.
        let bar = Rect::from_min_max(pos2(x - 4.0, y - 3.0), pos2(r.right() - 16.0, y + 3.0));
        let paint = ui.painter();
        paint.rect_filled(bar, look::round(3.0), k.line.gamma_multiply(0.7));
        let loud = ((super::to_db(level.max(1e-4)) + 48.0) / 48.0).clamp(0.0, 1.0);
        paint.rect_filled(
            Rect::from_min_size(bar.min, vec2(bar.width() * loud, bar.height())),
            look::round(3.0),
            colour(i),
        );
        let volume = |db: f32| ((db + 36.0) / 48.0).clamp(0.0, 1.0);
        let knob = pos2(bar.left() + bar.width() * volume(t.volume), y);
        let resp = ui.interact(
            bar.expand2(vec2(8.0, 8.0)),
            ui.scope_id().with(("volume", i)),
            Sense::click_and_drag(),
        );
        let paint = ui.painter();
        paint.circle(
            knob,
            if resp.hovered() || resp.dragged() {
                7.5
            } else {
                6.5
            },
            if k.c.dark { k.c.ink } else { k.c.main },
            Stroke::new(2.0, k.c.panel),
        );
        let resp = resp.on_hover_text(format!(
            "Volume {:.1} dB. Double-click for the usual",
            t.volume
        ));
        if resp.double_clicked() {
            desk.edit(|p| p.tracks[i].volume = -6.0);
        } else if resp.dragged()
            && let Some(at) = resp.interact_pointer_pos()
        {
            let db = (at.x - bar.left()) / bar.width() * 48.0 - 36.0;
            desk.edit(|p| p.tracks[i].volume = (db.clamp(-36.0, 12.0) * 2.0).round() / 2.0);
        }
    }

    // The notes of a pattern

    /// The row of choices above the notes.
    pub fn tools(&mut self, ui: &mut Ui, desk: &mut Desk) {
        let c = self.skin.c;
        let piece = desk.piece.clone();
        let Some(t) = piece.tracks.get(self.track) else {
            return;
        };
        ui.spacing_mut().item_spacing.x = 6.0;
        let shown = if let Some(c) = self.curve {
            format!("{} over time", super::panel::plain(c))
        } else {
            "Notes".into()
        };
        let a = w::pick(ui, &c, &shown, Some(colour(self.track)));
        w::menu(&c, &a, 230.0, |ui| {
            if w::entry(ui, &c, "Notes", "", self.curve.is_none()) {
                self.curve = None;
            }
            for m in MOVES {
                let name = format!("{} over time", super::panel::plain(m.0));
                if w::row(
                    ui,
                    &c,
                    &name,
                    None,
                    if t.moves.contains_key(m.0) {
                        "used"
                    } else {
                        ""
                    },
                    m.3,
                    self.curve == Some(m.0),
                ) {
                    self.curve = Some(m.0);
                }
            }
        });
        if let Some(name) = self.curve {
            if t.moves.contains_key(name) && w::small(ui, &c, "Clear", "").clicked() {
                desk.edit(|p| drop(p.tracks[self.track].moves.remove(name)));
            }
            w::aside(ui, &c, "Click to add a point, right-click to take it away");
            return;
        }
        let a = w::pick(ui, &c, &format!("Pattern {}", self.pattern), None);
        w::menu(&c, &a, 220.0, |ui| {
            for name in t.patterns.keys() {
                let used = t.clips.iter().filter(|c| c.pattern == *name).count();
                if w::row(
                    ui,
                    &c,
                    &format!("Pattern {name}"),
                    None,
                    &format!("{used} times"),
                    "",
                    *name == self.pattern,
                ) {
                    (self.pattern, self.clip) = (
                        name.clone(),
                        t.clips.iter().position(|c| c.pattern == *name),
                    );
                }
            }
        });
        let new = w::small(
            ui,
            &c,
            "New",
            "An empty pattern. Double-click in the row above to place it",
        )
        .clicked();
        let copy = w::small(ui, &c, "Copy", "A copy to change. The chosen clip plays it").clicked();
        if new || copy {
            let name = free_name(t);
            let from = t.patterns.get(&self.pattern).cloned().unwrap_or_default();
            let made = if copy {
                from
            } else {
                Pattern {
                    beats: from.beats,
                    notes: vec![],
                }
            };
            let clip = self.clip;
            desk.edit(|p| {
                let t = &mut p.tracks[self.track];
                t.patterns.insert(name.clone(), made);
                if let Some(c) = clip.filter(|_| copy).and_then(|c| t.clips.get_mut(c)) {
                    c.pattern = name.clone();
                }
            });
            self.pattern = name;
        }
        if let Some(p) = t.patterns.get(&self.pattern) {
            let mut beats = p.beats;
            let (r, _) = ui.allocate_exact_size(vec2(96.0, 30.0), Sense::hover());
            let name = self.pattern.clone();
            if w::number(
                ui,
                &c,
                r,
                "Beats",
                &mut beats,
                0.05,
                (0.05, 1024.0),
                " beats",
                None,
            ) {
                desk.edit(|p| {
                    if let Some(p) = p.tracks[self.track].patterns.get_mut(&name) {
                        p.beats = beats
                    }
                });
            }
            if w::small(ui, &c, "x2", "Twice as long, with the notes again").clicked() {
                desk.edit(|p| {
                    if let Some(p) = p.tracks[self.track].patterns.get_mut(&name) {
                        let again: Vec<Note> = p
                            .notes
                            .iter()
                            .map(|n| Note {
                                at: n.at + p.beats,
                                ..*n
                            })
                            .collect();
                        p.notes.extend(again);
                        p.beats *= 2.0;
                    }
                });
            }
        }
        let a = w::pick(ui, &c, &format!("Grid {}", GRIDS[self.grid].0), None)
            .on_hover_text("Notes land on these steps. Hold Alt to put them anywhere");
        w::menu(&c, &a, 150.0, |ui| {
            for (i, g) in GRIDS.iter().enumerate() {
                if w::entry(ui, &c, g.0, "", self.grid == i) {
                    self.grid = i;
                }
            }
        });
        w::aside(
            ui,
            &c,
            "Click adds, right-click removes, Ctrl and drag chooses several",
        );
    }

    fn change(&self, desk: &mut Desk, f: impl FnOnce(&mut Vec<Note>)) {
        desk.edit(|p| {
            if let Some(p) = p
                .tracks
                .get_mut(self.track)
                .and_then(|t| t.patterns.get_mut(&self.pattern))
            {
                f(&mut p.notes);
            }
        });
    }

    pub fn notes(&mut self, ui: &mut Ui, desk: &mut Desk, at: f32, held: &[u8]) {
        let k = self.skin;
        if let Some(c) = self.curve {
            return self.over_time(ui, desk, at, c);
        }
        let whole = ui.max_rect();
        let piece = desk.piece.clone();
        ui.painter().rect_filled(whole, 0.0, k.ground);
        let Some(t) = piece.tracks.get(self.track) else {
            return;
        };
        let Some(pattern) = t.patterns.get(&self.pattern) else {
            ui.painter().text(
                whole.center(),
                Align2::CENTER_CENTER,
                "Double-click in the row of this track to begin",
                font(14.0),
                k.c.muted,
            );
            return;
        };
        let kit = drums(t);
        // From the top down.
        let lines: Vec<u8> = if kit {
            DRUMS.iter().rev().map(|d| d.pitch).collect()
        } else {
            (12..=119).rev().collect()
        };
        let field = Rect::from_min_max(whole.min + vec2(KEYS, 0.0), whole.max - vec2(0.0, LANE));
        let tall = if kit {
            (field.height() / lines.len() as f32).clamp(14.0, 24.0)
        } else {
            12.0
        };
        let line = |pitch: u8| {
            lines
                .iter()
                .position(|l| *l == pitch)
                .or_else(|| lines.iter().rposition(|l| *l > pitch))
                .unwrap_or(0)
        };
        if (self.track, &self.pattern) != (self.shown.0, &self.shown.1) {
            self.shown = (self.track, self.pattern.clone());
            self.roll = Span {
                from: 0.0,
                zoom: ((field.width() - 24.0) / pattern.beats).clamp(24.0, 300.0),
            };
            let middle = pattern.notes.iter().map(|n| n.pitch as f32).sum::<f32>()
                / pattern.notes.len().max(1) as f32;
            let middle = if pattern.notes.is_empty() {
                60
            } else {
                middle as u8
            };
            self.high = (line(middle) as f32 * tall - field.height() * 0.5).max(0.0);
        }
        self.roll.wheel(
            ui,
            field,
            pattern.beats,
            &mut self.high,
            tall * lines.len() as f32,
        );
        let (roll, high) = (self.roll, self.high);
        let grid = GRIDS[self.grid].1;
        let y = |i: usize| field.top() + i as f32 * tall - high;
        let paint = ui.painter().with_clip_rect(field);

        // Rows, and beats across them.
        let fits = scale(&piece.key);
        for (i, pitch) in lines.iter().enumerate() {
            let r = Rect::from_min_size(pos2(field.left(), y(i)), vec2(field.width(), tall));
            if !r.intersects(field) {
                continue;
            }
            let light = if kit {
                i % 2 == 0
            } else {
                fits.is_none_or(|(root, steps)| {
                    steps.contains(&(*pitch as i32 - root).rem_euclid(12))
                })
            };
            paint.rect_filled(r, 0.0, if light { k.row } else { Color32::TRANSPARENT });
            let first =
                !kit && fits.is_some_and(|(root, _)| (*pitch as i32 - root).rem_euclid(12) == 0);
            paint.hline(
                r.x_range(),
                r.bottom(),
                Stroke::new(
                    1.0,
                    if first {
                        k.line
                    } else {
                        k.line.gamma_multiply(0.3)
                    },
                ),
            );
        }
        let step = if grid * roll.zoom > 7.0 { grid } else { 1.0 };
        let lane = Rect::from_min_max(pos2(field.left(), field.bottom()), whole.max);
        let marks = ui.painter().with_clip_rect(field.union(lane));
        for i in (roll.from / step).floor() as i32
            ..=(roll.beat(field, field.right()) / step).ceil() as i32
        {
            let b = i as f32 * step;
            let kind = if b.rem_euclid(piece.beats_in_bar as f32) < 1e-3 {
                1.0
            } else if b.rem_euclid(1.0) < 1e-3 {
                0.6
            } else {
                0.25
            };
            marks.vline(
                roll.x(field, b),
                field.top()..=whole.bottom(),
                Stroke::new(1.0, k.line.gamma_multiply(kind)),
            );
        }
        let end = roll.x(field, pattern.beats);
        marks.rect_filled(
            Rect::from_min_max(pos2(end.max(field.left()), field.top()), whole.max),
            0.0,
            k.after,
        );

        // Notes, and their strength below.
        marks.hline(lane.x_range(), lane.top(), Stroke::new(1.0, k.line));
        let place = |n: &Note| {
            let wide = if kit {
                (tall * 0.8).max(6.0)
            } else {
                (n.long * roll.zoom).max(4.0)
            };
            Rect::from_min_size(
                pos2(roll.x(field, n.at), y(line(n.pitch)) + 1.0),
                vec2(wide, tall - 2.0),
            )
        };
        let tint = colour(self.track);
        for (i, n) in pattern.notes.iter().enumerate() {
            let r = place(n);
            let on = self.chosen.contains(&i);
            if r.intersects(field) {
                paint.rect_filled(
                    r,
                    look::round(4.0),
                    if on {
                        HOT
                    } else {
                        look::mix(k.ground, tint, 0.45 + 0.55 * n.strong)
                    },
                );
                if !kit && r.width() > 34.0 && tall >= 12.0 {
                    paint.text(
                        r.left_center() + vec2(4.0, 0.0),
                        Align2::LEFT_CENTER,
                        note_name(n.pitch),
                        font(9.5),
                        Color32::from_black_alpha(190),
                    );
                }
            }
            let x = roll.x(field, n.at) + 2.0;
            if lane.x_range().contains(x) {
                let top = lane.bottom() - 3.0 - n.strong * (LANE - 8.0);
                marks.vline(
                    x,
                    top..=lane.bottom() - 2.0,
                    Stroke::new(3.0, if on { HOT } else { tint }),
                );
                marks.circle_filled(pos2(x, top), 3.0, if on { HOT } else { tint });
            }
        }
        // The keys of a piano, or the names of the drums.
        let keys = Rect::from_min_max(whole.min, pos2(field.left(), field.bottom()));
        let side = ui.painter().with_clip_rect(keys);
        side.rect_filled(keys, 0.0, k.c.panel);
        for (i, pitch) in lines.iter().enumerate() {
            let r = Rect::from_min_size(pos2(keys.left(), y(i)), vec2(KEYS - 1.0, tall));
            if !r.intersects(keys) {
                continue;
            }
            let down = held.contains(pitch);
            if kit {
                let name = DRUMS
                    .iter()
                    .find(|d| d.pitch == *pitch)
                    .map_or("", |d| d.name)
                    .replace('_', " ");
                side.text(
                    r.left_center() + vec2(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    name,
                    font(11.0),
                    if down { HOT } else { k.c.ink },
                );
                continue;
            }
            let black = [1, 3, 6, 8, 10].contains(&(pitch % 12));
            side.rect_filled(
                r.shrink2(vec2(0.0, 0.5)),
                0.0,
                if down {
                    HOT
                } else if black {
                    Color32::from_rgb(0x24, 0x24, 0x28)
                } else if k.c.dark {
                    Color32::from_rgb(0xd6, 0xd4, 0xd0)
                } else {
                    Color32::WHITE
                },
            );
            if pitch % 12 == 0 {
                side.text(
                    r.right_center() - vec2(5.0, 0.0),
                    Align2::RIGHT_CENTER,
                    note_name(*pitch),
                    font(10.0),
                    Color32::from_gray(0x50),
                );
            }
        }
        side.text(
            pos2(whole.left() + 6.0, lane.center().y),
            Align2::LEFT_CENTER,
            "Strength",
            font(11.0),
            k.c.muted,
        );
        // Where this pattern is heard now.
        let mut playing = t
            .clips
            .iter()
            .filter(|c| c.pattern == self.pattern)
            .filter(|c| at >= c.at && at < c.at + pattern.beats * c.times as f32);
        if let Some(c) = playing.next() {
            let x = roll.x(field, (at - c.at) % pattern.beats);
            if field.x_range().contains(x) {
                marks.vline(x, field.top()..=whole.bottom(), Stroke::new(1.5, k.c.ink));
            }
        }

        // The mouse.
        let resp = ui.interact(whole, ui.scope_id().with("notes"), Sense::click_and_drag());
        let Some(p) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let (pressed, right, down, mods) = ui.input(|i| {
            let q = &i.pointer;
            (
                q.button_pressed(PointerButton::Primary),
                q.button_pressed(PointerButton::Secondary),
                q.primary_down(),
                i.modifiers,
            )
        });
        let grid = if mods.alt { 0.0 } else { grid };
        let beat = roll.beat(field, p.x).max(0.0);
        let row = (((p.y - field.top() + high) / tall).max(0.0) as usize).min(lines.len() - 1);
        let under = if field.contains(p) {
            pattern
                .notes
                .iter()
                .rposition(|n| place(n).expand(1.0).contains(p))
        } else {
            None
        };
        let edge = |i: usize| {
            !kit && p.x
                > place(&pattern.notes[i]).right()
                    - EDGE.min(place(&pattern.notes[i]).width() * 0.4)
        };
        if resp.hovered()
            && let Some(i) = under
        {
            ui.set_cursor_icon(if edge(i) {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::Grab
            });
        }
        if resp.contains_pointer() && pressed {
            if keys.contains(p) {
                self.hear.push((lines[row], 0.8));
            } else if lane.contains(p) {
                self.grip = Some(Grip::Strength);
            } else if let Some(i) = under {
                if mods.shift {
                    if !self.chosen.remove(&i) {
                        self.chosen.insert(i);
                    }
                } else if !self.chosen.contains(&i) {
                    self.chosen = [i].into();
                }
                let n = pattern.notes[i];
                (self.long, self.strong) = (n.long, n.strong);
                self.hear.push((n.pitch, n.strong));
                self.grip = Some(Grip::Notes {
                    stretch: edge(i),
                    grab: (beat, row as i32),
                    start: pattern.notes.clone(),
                    heard: n.pitch,
                });
            } else if mods.command {
                self.chosen.clear();
                self.grip = Some(Grip::Frame(p));
            } else if field.contains(p) && beat < pattern.beats {
                let long = if kit { grid.max(0.1) } else { self.long };
                let n = Note {
                    at: floor(beat, grid),
                    pitch: lines[row],
                    long,
                    strong: self.strong,
                };
                self.change(desk, |all| all.push(n));
                self.hear.push((n.pitch, n.strong));
                let start = desk.piece.tracks[self.track].patterns[&self.pattern]
                    .notes
                    .clone();
                self.chosen = [start.len() - 1].into();
                self.grip = Some(Grip::Notes {
                    stretch: false,
                    grab: (beat, row as i32),
                    start,
                    heard: n.pitch,
                });
            }
        }
        if resp.contains_pointer()
            && right
            && let Some(i) = under
        {
            let gone: BTreeSet<usize> = if self.chosen.contains(&i) {
                std::mem::take(&mut self.chosen)
            } else {
                [i].into()
            };
            self.chosen.clear();
            self.remove(desk, &gone);
        }
        if !down {
            if let Some(Grip::Frame(from)) = self.grip.take() {
                let r = Rect::from_two_pos(from, p);
                self.chosen = pattern
                    .notes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| place(n).intersects(r))
                    .map(|(i, _)| i)
                    .collect();
            }
            return;
        }
        match &mut self.grip {
            Some(Grip::Frame(from)) => {
                paint.rect_stroke(
                    Rect::from_two_pos(*from, p),
                    0.0,
                    Stroke::new(1.0, HOT),
                    StrokeKind::Inside,
                );
            }
            Some(Grip::Notes {
                stretch,
                grab,
                start,
                heard,
            }) => {
                let (by, up) = (beat - grab.0, row as i32 - grab.1);
                if by.abs() * roll.zoom < 3.0 && up == 0 {
                    return;
                }
                let mut new = start.clone();
                for i in self.chosen.iter().filter(|i| **i < start.len()) {
                    let (n, s) = (&mut new[*i], start[*i]);
                    if *stretch {
                        n.long = (round(s.at + s.long + by, grid) - s.at).max(if grid > 0.0 {
                            grid
                        } else {
                            0.02
                        });
                        self.long = n.long;
                    } else {
                        n.at = (s.at
                            + if grid > 0.0 {
                                (by / grid).round() * grid
                            } else {
                                by
                            })
                        .clamp(0.0, (pattern.beats - 0.01).max(0.0));
                        n.pitch = lines
                            [(line(s.pitch) as i32 + up).clamp(0, lines.len() as i32 - 1) as usize];
                    }
                }
                if let Some(n) = self
                    .chosen
                    .first()
                    .and_then(|i| new.get(*i))
                    .filter(|n| n.pitch != *heard)
                {
                    *heard = n.pitch;
                    self.hear.push((n.pitch, n.strong));
                }
                self.change(desk, |all| *all = new);
            }
            Some(Grip::Strength) => {
                let strong = ((lane.bottom() - 3.0 - p.y) / (LANE - 8.0)).clamp(0.05, 1.0);
                let some = self.chosen.clone();
                self.strong = strong;
                self.change(desk, |all| {
                    for (i, n) in all.iter_mut().enumerate() {
                        if (roll.x(field, n.at) + 2.0 - p.x).abs() < 6.0
                            && (some.is_empty() || some.contains(&i))
                        {
                            n.strong = strong;
                        }
                    }
                });
            }
            _ => {}
        }
    }

    fn remove(&mut self, desk: &mut Desk, gone: &BTreeSet<usize>) {
        self.change(desk, |all| {
            let mut i = 0;
            all.retain(|_| {
                i += 1;
                !gone.contains(&(i - 1))
            });
        });
    }

    /// How a setting changes along the whole piece.
    fn over_time(&mut self, ui: &mut Ui, desk: &mut Desk, at: f32, name: &'static str) {
        let k = self.skin;
        let whole = ui.max_rect();
        let piece = desk.piece.clone();
        let paint = ui.painter().with_clip_rect(whole);
        paint.rect_filled(whole, 0.0, k.ground);
        let (Some(t), Some(m)) = (
            piece.tracks.get(self.track),
            MOVES.iter().find(|m| m.0 == name),
        ) else {
            return;
        };
        let log = name == "cutoff";
        let (low, high) = if name == "volume" {
            (-40.0, 12.0)
        } else {
            (m.1, m.2)
        };
        let share = |v: f32| {
            if log {
                (v / low).ln() / (high / low).ln()
            } else {
                (v - low) / (high - low)
            }
        };
        let value = |s: f32| {
            if log {
                low * (high / low).powf(s)
            } else {
                low + (high - low) * s
            }
        };
        let field = Rect::from_min_max(whole.min + vec2(HEAD, 8.0), whole.max - vec2(0.0, 8.0));
        let song = self.song;
        let spot = |p: &[f32; 2]| {
            pos2(
                song.x(field, p[0]),
                field.bottom() - share(p[1]).clamp(0.0, 1.0) * field.height(),
            )
        };
        for s in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let y = field.bottom() - s * field.height();
            paint.hline(
                field.x_range(),
                y,
                Stroke::new(1.0, k.line.gamma_multiply(0.4)),
            );
            let v = value(s);
            paint.text(
                pos2(field.left() - 8.0, y),
                Align2::RIGHT_CENTER,
                if v.abs() >= 100.0 {
                    format!("{v:.0}")
                } else {
                    format!("{v:.2}")
                },
                font(10.5),
                k.c.muted,
            );
        }
        let bar = piece.beats_in_bar as f32;
        for b in 0..=(piece.beats() / bar).ceil() as i32 {
            let x = song.x(field, b as f32 * bar);
            if x >= field.left() && bar * song.zoom > 6.0 {
                paint.vline(
                    x,
                    whole.y_range(),
                    Stroke::new(1.0, k.line.gamma_multiply(0.4)),
                );
            }
        }
        let empty = vec![];
        let points = t.moves.get(name).unwrap_or(&empty);
        let tint = colour(self.track);
        let line = ui.painter().with_clip_rect(field.expand(6.0));
        if let (Some(a), Some(b)) = (points.first(), points.last()) {
            let mut path = vec![pos2(field.left(), spot(a).y)];
            path.extend(points.iter().map(spot));
            path.push(pos2(field.right().max(spot(b).x), spot(b).y));
            line.line(path, Stroke::new(2.0, tint));
        }
        let Some(p) = ui.input(|i| i.pointer.latest_pos()) else {
            return;
        };
        let near = points.iter().position(|q| spot(q).distance(p) < 9.0);
        for (i, q) in points.iter().enumerate() {
            line.circle_filled(
                spot(q),
                if near == Some(i) { 6.0 } else { 4.5 },
                if near == Some(i) { HOT } else { tint },
            );
        }
        let x = song.x(field, at);
        if field.x_range().contains(x) {
            paint.vline(x, whole.y_range(), Stroke::new(1.5, k.c.ink));
        }
        let resp = ui.interact(field, ui.scope_id().with("curve"), Sense::click_and_drag());
        let beat = round(
            song.beat(field, p.x),
            if ui.input(|i| i.modifiers.alt) {
                0.0
            } else {
                0.25
            },
        )
        .max(0.0);
        let now = [
            beat,
            value(((field.bottom() - p.y) / field.height()).clamp(0.0, 1.0)),
        ];
        let track = self.track;
        if resp.contains_pointer() && ui.input(|i| i.pointer.button_pressed(PointerButton::Primary))
        {
            let i = near.unwrap_or_else(|| {
                let i = points
                    .iter()
                    .position(|q| q[0] > beat)
                    .unwrap_or(points.len());
                desk.edit(|p| {
                    p.tracks[track]
                        .moves
                        .entry(name.into())
                        .or_default()
                        .insert(i, now)
                });
                i
            });
            self.grip = Some(Grip::Point(i));
        } else if resp.contains_pointer()
            && ui.input(|i| i.pointer.button_pressed(PointerButton::Secondary))
            && let Some(i) = near
        {
            desk.edit(|p| {
                let all = p.tracks[track].moves.entry(name.into()).or_default();
                all.remove(i);
                if all.is_empty() {
                    p.tracks[track].moves.remove(name);
                }
            });
        } else if let (Some(Grip::Point(i)), true) =
            (&self.grip, ui.input(|i| i.pointer.primary_down()))
        {
            desk.edit(|p| {
                let all = p.tracks[track].moves.entry(name.into()).or_default();
                // A point stays between the ones beside it.
                let after = i
                    .checked_sub(1)
                    .and_then(|b| all.get(b))
                    .map_or(0.0, |q| q[0]);
                let before = all.get(i + 1).map_or(f32::MAX, |q| q[0]);
                if let Some(q) = all.get_mut(*i) {
                    *q = [now[0].min(before).max(after), now[1]];
                }
            });
        }
        if resp.hovered() {
            resp.on_hover_text_at_pointer(format!("beat {:.2}: {:.2}", now[0] + 1.0, now[1]));
        }
    }

    pub fn keys(&mut self, ui: &Ui, desk: &mut Desk) {
        if ui.input(|i| !i.pointer.any_down()) {
            self.grip = None;
        }
        let hit = |m: egui::Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        let none = egui::Modifiers::NONE;
        let command = egui::Modifiers::COMMAND;
        let notes = |desk: &Desk, b: &Self| -> Vec<Note> {
            desk.piece
                .tracks
                .get(b.track)
                .and_then(|t| t.patterns.get(&b.pattern))
                .map_or(vec![], |p| p.notes.clone())
        };
        if hit(none, Key::Delete) || hit(none, Key::Backspace) {
            if !self.chosen.is_empty() {
                let gone = std::mem::take(&mut self.chosen);
                self.remove(desk, &gone);
            } else if let Some(c) = self.clip.take() {
                desk.edit(|p| drop(p.tracks[self.track].clips.remove(c)));
            }
        }
        if hit(none, Key::Escape) {
            self.chosen.clear();
        }
        if hit(command, Key::A) {
            self.chosen = (0..notes(desk, self).len()).collect();
        }
        if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)))
            || hit(command, Key::C)
        {
            let all = notes(desk, self);
            self.copied = self
                .chosen
                .iter()
                .filter_map(|i| all.get(*i))
                .copied()
                .collect();
        }
        let again = hit(command, Key::D);
        let paste = ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))
            || hit(command, Key::V);
        if again
            && self.chosen.is_empty()
            && let Some(c) = self.clip
        {
            // The same clip again, right after it.
            let mut new = None;
            desk.edit(|p| {
                let t = &mut p.tracks[self.track];
                let c = t.clips[c].clone();
                let long = t.patterns.get(&c.pattern).map_or(1.0, |p| p.beats) * c.times as f32;
                t.clips.push(Clip {
                    at: c.at + long,
                    ..c
                });
                new = Some(t.clips.len() - 1);
            });
            self.clip = new.or(self.clip);
        } else if again || paste {
            let all = notes(desk, self);
            let from: Vec<Note> = if again {
                self.chosen
                    .iter()
                    .filter_map(|i| all.get(*i))
                    .copied()
                    .collect()
            } else {
                self.copied.clone()
            };
            let start = from.iter().map(|n| n.at).fold(f32::MAX, f32::min);
            let end = from.iter().map(|n| n.at + n.long).fold(0.0, f32::max);
            // Copies start on a whole beat after the ones before them.
            let by = if again {
                (end - start.floor()).ceil().max(1.0)
            } else {
                0.0
            };
            let beats = desk
                .piece
                .tracks
                .get(self.track)
                .and_then(|t| t.patterns.get(&self.pattern))
                .map_or(0.0, |p| p.beats);
            let new: Vec<Note> = from
                .iter()
                .map(|n| Note {
                    at: n.at + by,
                    ..*n
                })
                .filter(|n| n.at < beats)
                .collect();
            self.chosen = (all.len()..all.len() + new.len()).collect();
            self.change(desk, |all| all.extend(new));
        }
        let mut up = 0;
        for (key, by) in [(Key::ArrowUp, 1), (Key::ArrowDown, -1)] {
            // With Shift by an octave.
            up += if hit(egui::Modifiers::SHIFT, key) {
                by * 12
            } else if hit(none, key) {
                by
            } else {
                0
            };
        }
        let on = [(Key::ArrowRight, 1.0), (Key::ArrowLeft, -1.0)]
            .into_iter()
            .find(|(k, _)| hit(none, *k))
            .map_or(0.0, |k| k.1);
        if (up != 0 || on != 0.0) && !self.chosen.is_empty() {
            let some = self.chosen.clone();
            let grid = GRIDS[self.grid].1.max(0.02);
            self.change(desk, |all| {
                for i in some {
                    if let Some(n) = all.get_mut(i) {
                        n.pitch = (n.pitch as i32 + up).clamp(0, 127) as u8;
                        n.at = (n.at + on * grid).max(0.0);
                    }
                }
            });
        }
    }
}

fn free_name(t: &Track) -> String {
    (b'a'..=b'z')
        .map(|c| (c as char).to_string())
        .chain((1..).map(|n| format!("p{n}")))
        .find(|n| !t.patterns.contains_key(n))
        .unwrap_or_default()
}

/// A new track with an empty pattern at the start.
pub fn add_track(p: &mut Piece, preset: &str) -> usize {
    let base = super::panel::plain(preset);
    let name = std::iter::once(base.clone())
        .chain((2..).map(|n| format!("{base} {n}")))
        .find(|n| p.tracks.iter().all(|t| t.name != *n))
        .unwrap_or_default();
    let beats = p.beats_in_bar as f32;
    p.tracks.push(Track {
        name,
        instrument: super::presets::find(preset).unwrap_or_default(),
        patterns: [(
            "a".to_string(),
            Pattern {
                beats,
                notes: vec![],
            },
        )]
        .into(),
        clips: vec![Clip {
            pattern: "a".into(),
            at: 0.0,
            times: 1,
        }],
        ..Default::default()
    });
    p.tracks.len() - 1
}

/// A clip with its notes in small.
fn clip(
    paint: &egui::Painter,
    b: Rect,
    one: f32,
    p: &Pattern,
    c: &Clip,
    tint: Color32,
    chosen: bool,
    k: &Skin,
) {
    let corner = look::round(7.0);
    paint.rect_filled(b, corner, k.c.panel);
    paint.rect_filled(
        b,
        corner,
        tint.gamma_multiply(if k.c.dark { 0.3 } else { 0.38 }),
    );
    let seen = paint.clip_rect();
    let (low, high) = p
        .notes
        .iter()
        .fold((127u8, 0u8), |(l, h), n| (l.min(n.pitch), h.max(n.pitch)));
    let inner = b.shrink2(vec2(0.0, 4.0));
    let step = inner.height() / (high.saturating_sub(low) as f32 + 1.0).max(6.0);
    for round in 0..c.times {
        let left = b.left() + round as f32 * one;
        if left > seen.right() || left + one < seen.left() {
            continue;
        }
        if round > 0 {
            paint.vline(
                left,
                b.y_range(),
                Stroke::new(1.0, tint.gamma_multiply(0.5)),
            );
        }
        if one < 6.0 {
            continue;
        }
        for n in p.notes.iter().filter(|n| n.at < p.beats) {
            let x = left + n.at / p.beats * one;
            let y = inner.bottom() - (n.pitch - low) as f32 * step - step;
            let wide = (n.long / p.beats * one).clamp(1.5, (left + one - x).max(1.5));
            paint.rect_filled(
                Rect::from_min_size(pos2(x, y), vec2(wide, step.clamp(1.5, 4.0))),
                1.0,
                look::mix(
                    tint,
                    if k.c.dark {
                        Color32::WHITE
                    } else {
                        Color32::BLACK
                    },
                    if k.c.dark { 0.25 } else { 0.35 },
                )
                .gamma_multiply(0.5 + 0.5 * n.strong),
            );
        }
    }
    if b.width() > 40.0 && c.pattern.len() > 1 {
        paint.with_clip_rect(b.intersect(seen)).text(
            b.left_top() + vec2(4.0, 1.0),
            Align2::LEFT_TOP,
            &c.pattern,
            font(9.5),
            k.c.ink.gamma_multiply(0.7),
        );
    }
    if chosen {
        paint.rect_stroke(b, corner, Stroke::new(2.0, k.c.ink), StrokeKind::Inside);
    }
}
