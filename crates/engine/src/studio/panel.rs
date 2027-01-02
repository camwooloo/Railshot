//! The studio in the editor: everything around the two boards, and what is heard while working.
//! It works on the same piece as the AI tools do, so what they change shows and sounds at once.

use super::board::{Board, Skin, add_track, colour};
use super::desk::Desk;
use super::effects::{self, KINDS};
use super::live::{Live, Out, Tell};
use super::patch::{self, KNOBS, Kind, Patch};
use super::piece::{Duck, Effect, Piece, note_name, scale};
use super::presets::{self, PRESETS};
use super::{RATE, measure, mix};
use crate::doc::Doc;
use crate::editor::Action;
use crate::editor::widgets::{self as w, Kind as Button, Palette, icon, look};
use egui::{
    Align2, Color32, Key, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2,
};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Instrument,
    Effects,
    Track,
    Whole,
}

/// What replaces the open piece, so that its changes have to be kept or given up first.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    Open(String),
    Music,
    Effect,
    /// Close it and show all of them.
    All,
}

/// One of the cards on the shelf.
struct Card {
    name: String,
    about: String,
    own: bool,
    piece: Option<Piece>,
}

pub struct Studio {
    /// Something else should be open.
    pub wish: Option<Go>,
    /// An AI tool wants this page open, or closed.
    pub wanted: Option<bool>,
    board: Board,
    side: Side,
    live: Option<Live>,
    /// For the speakers, when a new one has begun. The app picks it up.
    pub out: Option<Out>,
    /// The state of the piece that is being played.
    told: u64,
    round: Option<(f32, f32)>,
    gain: f32,
    name: String,
    name_as: Option<String>,
    find: String,
    levels: Vec<f32>,
    level: f32,
    /// Keys of the computer that play notes now.
    held: HashMap<Key, u8>,
    octave: i32,
    writing: Option<mpsc::Receiver<String>>,
    /// Read again every few seconds.
    list: (Option<Instant>, Vec<Card>),
    /// How much of the height the notes get.
    half: f32,
    /// Start playing as soon as the chosen piece is open.
    play_next: bool,
}

/// Words for people: "low_middle" becomes "Low middle".
pub fn plain(name: &str) -> String {
    let mut s = name.replace(['_', '-'], " ");
    if let Some(f) = s.get_mut(..1) {
        f.make_ascii_uppercase();
    }
    s
}

/// All instruments by their groups. Returns the name of the chosen one.
pub fn preset_menu(ui: &mut Ui, c: &Palette, now: &str) -> Option<&'static str> {
    let find = w::search(ui, c, "instruments");
    let mut chosen = None;
    ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut group = "";
        for p in PRESETS.iter().filter(|p| {
            find.is_empty()
                || p.name.replace('-', " ").contains(&find)
                || p.group.to_lowercase().contains(&find)
                || p.about.to_lowercase().contains(&find)
        }) {
            if p.group != group {
                group = p.group;
                w::label(ui, c, group);
            }
            if w::entry(ui, c, &plain(p.name), p.about, p.name == now) {
                chosen = Some(p.name);
            }
        }
    });
    chosen
}

const MUSIC: &str = r#"{"tempo":100,"key":"A minor","endless":true,"loudness":-16,"tracks":[
{"name":"Piano","instrument":"piano","volume":-4,"room":0.25,"patterns":{"a":{"chords":"Am:4 F:4 C:4 G:4","octave":4}}},
{"name":"Bass","instrument":"finger-bass","volume":-5,"patterns":{"a":{"line":"A1:1 -:1 A1:1 E2:1 F1:1 -:1 F1:1 C2:1 C2:1 -:1 C2:1 G2:1 G1:1 -:1 G1:1 D2:1"}}},
{"name":"Drums","instrument":"studio-kit","volume":-4,"room":0.1,"human":0.2,"patterns":{"a":{"steps":{"kick":"x.......x.x.....","snare":"....x.......x...","hat":"x,o,x,o,x,o,x,o,"}}},"clips":[{"pattern":"a","at":0,"times":4}]}]}"#;
const EFFECT: &str = r#"{"tempo":60,"loudness":-14,"room":{"size":0.3,"seconds":0.8},"tracks":[
{"name":"Hit","instrument":"stone-hit","volume":-6,"room":0.2,"patterns":{"a":{"beats":1,"notes":[[0,"C4",0.2,0.9]]}}},
{"name":"Boom","instrument":"boom","volume":-6,"patterns":{"a":{"beats":1,"notes":[[0,"E1",0.4,0.9]]}}}]}"#;

/// The rows of a computer keyboard as a piano, from C.
const KEYS: [(Key, i32); 17] = [
    (Key::A, 0),
    (Key::W, 1),
    (Key::S, 2),
    (Key::E, 3),
    (Key::D, 4),
    (Key::F, 5),
    (Key::T, 6),
    (Key::G, 7),
    (Key::Y, 8),
    (Key::H, 9),
    (Key::U, 10),
    (Key::J, 11),
    (Key::K, 12),
    (Key::O, 13),
    (Key::L, 14),
    (Key::P, 15),
    (Key::Semicolon, 16),
];

impl Studio {
    pub fn new() -> Self {
        Self {
            wish: None,
            wanted: None,
            board: Board::new(),
            side: Side::Instrument,
            live: None,
            out: None,
            told: 0,
            round: None,
            gain: 0.0,
            name: String::new(),
            name_as: None,
            find: String::new(),
            levels: vec![],
            level: 0.0,
            held: HashMap::new(),
            octave: 4,
            writing: None,
            list: (None, vec![]),
            half: 0.5,
            play_next: false,
        }
    }

    /// Stop everything that can be heard. Nothing works on in the background after this.
    pub fn silence(&mut self) {
        (self.live, self.out, self.round) = (None, None, None);
        self.held.clear();
        self.levels.clear();
        self.level = 0.0;
    }
    /// Show this track and this side, when an AI tool points at something.
    pub fn point(&mut self, piece: &super::piece::Piece, track: Option<usize>, side: Option<&str>) {
        if let Some(t) = track {
            self.board.choose(piece, t);
        }
        self.side = match side {
            Some("instrument") => Side::Instrument,
            Some("effects") => Side::Effects,
            Some("mixer") => Side::Track,
            Some("piece") => Side::Whole,
            _ => self.side,
        };
    }
    /// Start afresh when another piece was opened, here or by an AI tool.
    pub fn follow(&mut self, doc: &Doc) {
        if self.name != doc.desk.name {
            self.name = doc.desk.name.clone();
            self.board = Board::new();
            self.silence();
        }
    }

    fn playing(&self) -> bool {
        self.live.as_ref().is_some_and(|l| l.playing())
    }
    fn tell(&mut self, desk: &Desk, t: Tell) {
        if self.live.is_none() {
            let samples = mix::samples(&desk.piece, &desk.folder).unwrap_or_default();
            let (live, out) = Live::new(desk.piece.clone(), samples);
            live.tell(Tell::Gain(self.gain));
            (self.live, self.out, self.told) = (Some(live), Some(out), desk.revision);
        }
        if let Some(l) = &self.live {
            l.tell(t);
        }
    }
    fn play_or_stop(&mut self, desk: &Desk) {
        if self.playing() {
            self.tell(desk, Tell::Stop);
        } else {
            let from = self.live.as_ref().map_or(0, |l| l.at());
            let end = (desk.piece.seconds() * RATE) as usize;
            self.tell(desk, Tell::Play(if from + 2000 >= end { 0 } else { from }));
        }
    }
    fn start_again(&mut self, desk: &Desk) {
        self.tell(desk, Tell::Play(0));
    }

    /// Open something else. Changes that were not saved are gone.
    pub fn go(&mut self, doc: &mut Doc, go: Go) -> Result<(), String> {
        match go {
            Go::Open(name) => return doc.desk.open(&name),
            Go::Music => begin(doc, "music", MUSIC)?,
            Go::Effect => begin(doc, "sound", EFFECT)?,
            Go::All => doc.desk.close(),
        }
        Ok(())
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        c: Palette,
        body: Rect,
        head: Rect,
        doc: &mut Doc,
        actions: &mut Vec<Action>,
    ) {
        self.follow(doc);
        self.board.skin = Skin::new(c);
        self.board.keep(&doc.desk.piece);
        doc.desk.listen();
        if let Some(said) = self.writing.as_ref().and_then(|w| w.try_recv().ok()) {
            actions.push(Action::Note(said));
            self.writing = None;
        }
        if let Some(k) = &doc.desk.known {
            // The loudness that the finished piece gets, so that nothing sounds different in the game.
            if self.gain != k.gain {
                self.gain = k.gain;
                if let Some(l) = &self.live {
                    l.tell(Tell::Gain(k.gain));
                }
            }
        }
        if let Some(l) = &self.live {
            let (each, all) = l.peaks();
            self.levels.resize(doc.desk.piece.tracks.len(), 0.0);
            for (i, v) in self.levels.iter_mut().enumerate() {
                *v = (*v * 0.9).max(each.get(i).copied().unwrap_or(0.0));
            }
            self.level = (self.level * 0.92).max(all);
        }
        // The page only paints when something is going on.
        if self.playing() || self.level > 0.001 {
            ui.ctx().request_repaint();
        } else if doc.desk.is_open() && doc.desk.known.is_none() || self.writing.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        }

        self.top(ui, &c, head, doc, actions);
        if !doc.desk.is_open() {
            self.shelf(ui, &c, body, doc);
        } else {
            if std::mem::take(&mut self.play_next) {
                self.start_again(&doc.desk);
            }
            self.keys(ui, doc, actions);
            self.desk(ui, &c, body, doc);
        }
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            doc.desk.commit();
        }
        if self.told != doc.desk.revision
            && let Some(l) = &self.live
        {
            let samples = mix::samples(&doc.desk.piece, &doc.desk.folder).unwrap_or_default();
            l.tell(Tell::Piece(doc.desk.piece.clone(), samples));
            self.told = doc.desk.revision;
        }
    }

    /// The boards, with what plays above them and the settings beside them.
    fn desk(&mut self, ui: &mut Ui, c: &Palette, body: Rect, doc: &mut Doc) {
        let gap = 12.0;
        let desk = &mut doc.desk;
        let side = Rect::from_min_max(pos2(body.right() - 332.0, body.top()), body.max);
        let bar = Rect::from_min_size(body.min, vec2(side.left() - gap - body.left(), 62.0));
        w::float(ui, c, side, 24.0);
        ui.scope_builder(
            UiBuilder::new().max_rect(side.shrink2(vec2(12.0, 12.0))),
            |ui| self.side(ui, c, desk),
        );
        self.transport(ui, c, bar, desk);

        let at = self.live.as_ref().map_or(0, |l| l.at()) as f64 / desk.piece.beat();
        let held: Vec<u8> = self.held.values().copied().collect();
        let all = Rect::from_min_max(
            pos2(body.left(), bar.bottom() + gap),
            pos2(bar.right(), body.bottom()),
        );
        // The gap between the boards can be pulled.
        let cut = all.bottom()
            - (all.height() * self.half).clamp(170.0, (all.height() - 170.0).max(170.0));
        let seam = Rect::from_min_max(
            pos2(all.left(), cut - gap * 0.5),
            pos2(all.right(), cut + gap * 0.5),
        );
        let a = ui.interact(seam, ui.scope_id().with("seam"), Sense::drag());
        if a.hovered() || a.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            ui.painter().rect_filled(
                Rect::from_center_size(seam.center(), vec2(60.0, 4.0)),
                look::round(2.0),
                look::ORANGE,
            );
        }
        if let Some(p) = a.interact_pointer_pos().filter(|_| a.dragged()) {
            self.half = ((all.bottom() - p.y) / all.height()).clamp(0.2, 0.8);
        }
        let above = Rect::from_min_max(all.min, pos2(all.right(), seam.top()));
        let below = Rect::from_min_max(pos2(all.left(), seam.bottom()), all.max);
        w::float(ui, c, above, 24.0);
        w::float(ui, c, below, 24.0);
        ui.scope_builder(
            UiBuilder::new().max_rect(above.shrink2(vec2(4.0, 10.0))),
            |ui| self.board.arrange(ui, desk, at as f32, &self.levels),
        );
        let tools = Rect::from_min_size(
            below.min + vec2(12.0, 9.0),
            vec2(below.width() - 24.0, 30.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(tools), |ui| {
            ui.horizontal_centered(|ui| self.board.tools(ui, desk))
        });
        let notes = Rect::from_min_max(
            pos2(below.left() + 4.0, tools.bottom() + 9.0),
            below.max - vec2(4.0, 12.0),
        );
        ui.scope_builder(UiBuilder::new().max_rect(notes), |ui| {
            self.board.notes(ui, desk, at as f32, &held)
        });

        for (pitch, strong) in std::mem::take(&mut self.board.hear) {
            let track = self.board.track;
            self.tell(
                &doc.desk,
                Tell::Key {
                    track,
                    pitch,
                    strong,
                    long: Some(0.35),
                },
            );
            ui.ctx().request_repaint();
        }
        let round = self.board.round(&doc.desk.piece);
        if round != self.round
            && let Some(l) = &self.live
        {
            let beat = doc.desk.piece.beat();
            l.tell(Tell::Round(round.map(|(a, b)| {
                (a as f64 * beat) as usize..(b as f64 * beat) as usize
            })));
            self.round = round;
        }
        if let Some(beat) = self.board.go.take() {
            let to = (beat as f64 * doc.desk.piece.beat()) as usize;
            self.tell(&doc.desk, Tell::Play(to));
        }
    }

    /// Play, where it is, how fast and how loud.
    fn transport(&mut self, ui: &mut Ui, c: &Palette, r: Rect, desk: &mut Desk) {
        let paint = w::float(ui, c, r, 31.0);
        let y = r.center().y;
        let (on, at) = (self.playing(), pos2(r.left() + 31.0, y));
        let a = look::tap(
            ui,
            "Play or stop",
            Rect::from_center_size(at, Vec2::splat(46.0)),
        );
        let p = ui.painter();
        p.circle_filled(at, 22.0 + look::lit(ui, &a), look::ORANGE);
        look::icon(
            p,
            if on { icon::PAUSE } else { icon::PLAY },
            at,
            20.0,
            2.2,
            look::EMBER,
        );
        if a.on_hover_text("Space. Click the bar numbers below to play from there")
            .clicked()
        {
            self.play_or_stop(desk);
        }
        if w::tool(
            ui,
            c,
            pos2(r.left() + 78.0, y),
            "From the start",
            "Enter",
            icon::LEFT,
            false,
        ) {
            self.start_again(desk);
        }
        if w::tool(
            ui,
            c,
            pos2(r.left() + 118.0, y),
            "Play the chosen clip again and again",
            "",
            icon::LOOP,
            self.board.again,
        ) {
            self.board.again = !self.board.again;
        }
        let p = desk.piece.clone();
        let at = self.live.as_ref().map_or(0, |l| l.at()) as f64;
        let beat = at / p.beat();
        let bars = p.beats_in_bar as f64;
        let x = r.left() + 152.0;
        let big = format!("{}.{}", (beat / bars) as u32 + 1, (beat % bars) as u32 + 1);
        look::text(
            &paint,
            pos2(x, y - 7.0),
            Align2::LEFT_CENTER,
            &big,
            21.0,
            650.0,
            c.ink,
        );
        look::text(
            &paint,
            pos2(x, y + 14.0),
            Align2::LEFT_CENTER,
            &format!("{:.1} of {:.1} s", at / RATE as f64, p.seconds()),
            12.0,
            450.0,
            c.muted,
        );
        let mut tempo = p.tempo;
        if w::number(
            ui,
            c,
            Rect::from_min_size(pos2(x + 100.0, y - 17.0), vec2(104.0, 34.0)),
            "Tempo",
            &mut tempo,
            0.25,
            (20.0, 400.0),
            " bpm",
            None,
        ) {
            desk.edit(|p| p.tempo = tempo);
        }
        let key = if p.key.is_empty() {
            "No key".into()
        } else {
            p.key.clone()
        };
        look::text(
            &paint,
            pos2(x + 218.0, y),
            Align2::LEFT_CENTER,
            &key,
            13.5,
            500.0,
            c.muted,
        );
        // The level of everything, in small lamps.
        let db = super::to_db(self.level.max(1e-4));
        let m = Rect::from_min_max(
            pos2((r.right() - 190.0).max(x + 320.0), y - 9.0),
            pos2(r.right() - 64.0, y + 9.0),
        );
        let n = (m.width() / 7.0) as usize;
        for i in 0..n {
            let here = -48.0 + 48.0 * (i as f32 + 0.5) / n as f32;
            let tint = if here > -3.0 {
                look::HOT
            } else if here > -14.0 {
                look::ORANGE
            } else {
                look::GREEN
            };
            let lit = db >= here;
            paint.rect_filled(
                Rect::from_min_size(
                    pos2(m.left() + i as f32 * 7.0, m.top()),
                    vec2(4.5, m.height()),
                ),
                look::round(2.0),
                if lit { tint } else { c.fill },
            );
        }
        look::text(
            &paint,
            pos2(r.right() - 22.0, y),
            Align2::RIGHT_CENTER,
            &if db < -70.0 {
                "-".into()
            } else {
                format!("{db:.0} dB")
            },
            12.0,
            500.0,
            c.muted,
        );
    }

    /// The name of the piece with its menu, undo and save.
    fn top(&mut self, ui: &mut Ui, c: &Palette, r: Rect, doc: &mut Doc, actions: &mut Vec<Action>) {
        let y = r.center().y;
        let float = Palette {
            fill: c.panel,
            ..*c
        };
        if let Some(name) = &mut self.name_as {
            let q = Rect::from_min_size(pos2(r.left(), y - 21.0), vec2(240.0, 42.0));
            ui.painter().rect_filled(q, look::round(21.0), c.panel);
            let a = w::field(
                ui,
                &float,
                q.shrink2(vec2(8.0, 2.0)),
                name,
                "Name of the new piece",
                None,
            );
            let (ok, p) = look::pill(
                ui,
                c,
                pos2(q.right() + 8.0, y - 21.0),
                false,
                42.0,
                Button::Hot,
                Some(icon::SAVE),
                "Save",
            );
            let (no, _) = look::pill(
                ui,
                &float,
                pos2(p.right() + 8.0, y - 21.0),
                false,
                42.0,
                Button::Plain,
                None,
                "Cancel",
            );
            let name = name.trim().to_string();
            if ok.clicked() || a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                actions.push(Action::Note(match doc.desk.save_as(&name) {
                    Ok(f) => {
                        (self.name_as, self.name) = (None, doc.desk.name.clone());
                        format!("Saved {f}")
                    }
                    Err(e) => e,
                }));
            } else if no.clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.name_as = None;
            }
            return;
        }
        if !doc.desk.is_open() {
            let (a, p) = look::pill(
                ui,
                c,
                pos2(r.right(), y - 23.0),
                true,
                46.0,
                Button::Hot,
                Some(icon::PLUS),
                "New music",
            );
            let (b, _) = look::pill(
                ui,
                &float,
                pos2(p.left() - 8.0, y - 23.0),
                true,
                46.0,
                Button::Plain,
                Some(icon::PLUS),
                "New sound effect",
            );
            if a.clicked() {
                self.wish = Some(Go::Music);
            } else if b.clicked() {
                self.wish = Some(Go::Effect);
            }
            return;
        }
        if w::tool(
            ui,
            &float,
            pos2(r.left() + 19.0, y),
            "All music and sounds",
            "",
            icon::LEFT,
            false,
        ) {
            self.wish = Some(Go::All);
        }
        let g = look::galley(
            ui.painter(),
            &plain(&doc.desk.name),
            16.0,
            600.0,
            c.ink,
            240.0,
        );
        let q = Rect::from_min_size(
            pos2(r.left() + 46.0, y - 23.0),
            vec2(g.size().x.max(80.0) + 84.0, 46.0),
        );
        let a = look::tap(ui, "Menu of this piece", q);
        let p = ui.painter();
        p.rect_filled(
            q,
            look::round(23.0),
            look::hover(c, c.panel, look::lit(ui, &a)),
        );
        look::tile(
            p,
            c,
            Rect::from_center_size(pos2(q.left() + 24.0, y), Vec2::splat(32.0)),
            icon::MUSIC,
            look::HOT,
        );
        p.galley(pos2(q.left() + 48.0, y - g.size().y * 0.5), g, c.ink);
        look::icon(p, icon::DOWN, pos2(q.right() - 22.0, y), 13.0, 2.4, c.muted);
        look::focus(p, &a, q, 23.0);
        w::menu(c, &a, 290.0, |ui| self.menu(ui, c, doc, actions));

        let r = Rect::from_min_max(pos2(r.right() - 134.0, y - 23.0), pos2(r.right(), y + 23.0));
        ui.painter().rect_filled(r, look::round(23.0), c.panel);
        let at = |i: f32| pos2(r.left() + 25.0 + i * 42.0, y);
        let (back, forth) = doc.desk.can();
        if w::tool_if(ui, c, at(0.0), "Undo", "Ctrl Z", icon::UNDO, back) {
            doc.desk.undo();
        }
        if w::tool_if(ui, c, at(1.0), "Redo", "Ctrl Y", icon::REDO, forth) {
            doc.desk.redo();
        }
        if w::tool_if(
            ui,
            c,
            at(2.0),
            "Save",
            "Ctrl S",
            icon::SAVE,
            doc.desk.unsaved(),
        ) {
            actions.push(save(doc));
        }
        if doc.desk.unsaved() {
            ui.painter()
                .circle_filled(at(2.0) + vec2(11.0, -11.0), 4.0, look::ORANGE);
        }
    }

    fn menu(&mut self, ui: &mut Ui, c: &Palette, doc: &mut Doc, actions: &mut Vec<Action>) {
        if w::row(
            ui,
            c,
            "Save under a new name",
            Some(icon::COPY),
            "",
            "",
            false,
        ) {
            self.name_as = Some(format!("{}-2", doc.desk.name));
        }
        if w::row(
            ui,
            c,
            "Play it in this scene",
            Some(icon::SCENE),
            "",
            "It becomes the music of the open scene",
            false,
        ) {
            let name = doc.desk.name.clone();
            if doc.desk.unsaved() {
                actions.push(save(doc));
            }
            let mut sound = doc.scene.sound.clone();
            sound.music = name.clone();
            doc.edit_sound(sound);
            actions.push(Action::Note(format!(
                "The scene plays {name} now. Save the scene to keep that"
            )));
        }
        if w::row(
            ui,
            c,
            "Write a wav file",
            Some(icon::DOWNLOAD),
            "",
            "For other programs. Games don't need it",
            false,
        ) {
            self.write(doc);
        }
        w::gap_line(ui, c);
        if w::row(ui, c, "New music", Some(icon::PLUS), "", "", false) {
            self.wish = Some(Go::Music);
        }
        if w::row(ui, c, "New sound effect", Some(icon::PLUS), "", "", false) {
            self.wish = Some(Go::Effect);
        }
        w::gap_line(ui, c);
        w::label(ui, c, "Open");
        let find = w::search(ui, c, "piece find");
        ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for name in super::names(&doc.sounds())
                .into_iter()
                .filter(|n| find.is_empty() || n.replace('-', " ").contains(&find))
            {
                if w::entry(ui, c, &plain(&name), "", name == doc.desk.name) {
                    self.wish = Some(Go::Open(name));
                }
            }
        });
    }

    /// What there is, when nothing is open.
    fn shelf(&mut self, ui: &mut Ui, c: &Palette, body: Rect, doc: &mut Doc) {
        if self
            .list
            .0
            .is_none_or(|t| t.elapsed() > Duration::from_secs(3))
        {
            let folder = doc.sounds();
            let own = super::own(&folder);
            let all = super::names(&folder).into_iter().map(|name| {
                let (about, piece) = super::load(&folder, &name)
                    .map_or_else(|e| (e, None), |p| (p.about.clone(), Some(p)));
                Card {
                    own: own.contains(&name),
                    name,
                    about,
                    piece,
                }
            });
            self.list = (Some(Instant::now()), all.collect());
        }
        w::float(ui, c, body, 30.0);
        let p = ui.painter();
        look::text(
            p,
            body.min + vec2(28.0, 40.0),
            Align2::LEFT_CENTER,
            "Music and sound effects",
            24.0,
            650.0,
            c.ink,
        );
        look::text(
            p,
            body.min + vec2(28.0, 66.0),
            Align2::LEFT_CENTER,
            "All of it is played by the engine. Open one to hear and change every note.",
            14.5,
            420.0,
            c.muted,
        );
        let find = Rect::from_min_size(
            pos2(body.right() - 288.0, body.top() + 30.0),
            vec2(260.0, 42.0),
        );
        w::field(ui, c, find, &mut self.find, "Find", Some(icon::SEARCH));
        let find = self.find.to_lowercase();
        let place = Rect::from_min_max(body.min + vec2(28.0, 92.0), body.max - vec2(16.0, 16.0));
        ui.scope_builder(UiBuilder::new().max_rect(place), |ui| {
            w::calm_style(ui);
            ScrollArea::vertical()
                .id_salt("shelf")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let music = |x: &&Card| {
                        x.piece
                            .as_ref()
                            .is_some_and(|p| p.endless || p.seconds() > 12.0)
                    };
                    let fits: Vec<&Card> = self
                        .list
                        .1
                        .iter()
                        .filter(|x| {
                            find.is_empty()
                                || x.name.replace('-', " ").contains(&find)
                                || x.about.to_lowercase().contains(&find)
                        })
                        .collect();
                    let mine = fits.iter().copied().filter(|x| x.own).collect::<Vec<_>>();
                    let tunes = fits
                        .iter()
                        .copied()
                        .filter(|x| !x.own && music(x))
                        .collect::<Vec<_>>();
                    let rest = fits
                        .iter()
                        .copied()
                        .filter(|x| !x.own && !music(x))
                        .collect::<Vec<_>>();
                    let mut wish = None;
                    for (title, list) in [
                        ("In this project", mine),
                        ("Music", tunes),
                        ("Sound effects", rest),
                    ] {
                        if list.is_empty() {
                            continue;
                        }
                        w::label(ui, c, title);
                        let room = ui.available_width() - 14.0;
                        let n = (room / 250.0).floor().max(1.0);
                        let size = vec2((room - (n - 1.0) * 12.0) / n, 142.0);
                        let rows = (list.len() as f32 / n).ceil();
                        let (whole, _) = ui.allocate_exact_size(
                            vec2(room, rows * (size.y + 12.0)),
                            Sense::hover(),
                        );
                        for (i, x) in list.iter().enumerate() {
                            let at = whole.min
                                + vec2(
                                    (i % n as usize) as f32 * (size.x + 12.0),
                                    (i / n as usize) as f32 * (size.y + 12.0),
                                );
                            let q = Rect::from_min_size(at, size);
                            if ui.is_rect_visible(q)
                                && let Some(play) = card(ui, c, q, x)
                            {
                                wish = Some((x.name.clone(), play));
                            }
                        }
                    }
                    if let Some((name, play)) = wish {
                        (self.wish, self.play_next) = (Some(Go::Open(name)), play);
                    }
                });
        });
    }

    fn write(&mut self, doc: &Doc) {
        let (send, news) = mpsc::channel();
        self.writing = Some(news);
        let (piece, folder, name) = (doc.desk.piece.clone(), doc.sounds(), doc.desk.name.clone());
        let to: PathBuf = doc.root.join("reports");
        std::thread::spawn(move || {
            let done = mix::samples(&piece, &folder).and_then(|s| {
                let d = mix::render(&piece, 0, &s, 2);
                std::fs::create_dir_all(&to)
                    .and_then(|_| {
                        std::fs::write(to.join(format!("{name}.wav")), measure::wav(&d.data))
                    })
                    .map_err(|e| e.to_string())
            });
            let _ =
                send.send(done.map_or_else(|e| e, |_| format!("Written to reports/{name}.wav")));
        });
    }

    fn keys(&mut self, ui: &Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        if ui.ctx().egui_wants_keyboard_input() {
            return self.let_go();
        }
        use egui::Modifiers;
        let hit = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
            doc.desk.redo();
        }
        if hit(Modifiers::COMMAND, Key::Z) {
            doc.desk.undo();
        }
        if hit(Modifiers::COMMAND, Key::S) {
            actions.push(save(doc));
        }
        if hit(Modifiers::NONE, Key::Space) {
            self.play_or_stop(&doc.desk);
        }
        if hit(Modifiers::NONE, Key::Enter) {
            self.start_again(&doc.desk);
        }
        self.board.keys(ui, &mut doc.desk);
        // The keyboard as a piano.
        if hit(Modifiers::NONE, Key::Z) {
            self.octave = (self.octave - 1).max(0);
        }
        if hit(Modifiers::NONE, Key::X) {
            self.octave = (self.octave + 1).min(8);
        }
        let (down, free) = ui.input(|i| (i.keys_down.clone(), !i.modifiers.any()));
        let up: Vec<Key> = self
            .held
            .keys()
            .copied()
            .filter(|k| !down.contains(k))
            .collect();
        let track = self.board.track;
        for k in up {
            if let (Some(pitch), Some(l)) = (self.held.remove(&k), &self.live) {
                l.tell(Tell::KeyUp { track, pitch });
            }
        }
        if !free || doc.desk.piece.tracks.is_empty() {
            return;
        }
        let kit = doc
            .desk
            .piece
            .tracks
            .get(track)
            .is_some_and(|t| t.instrument.kind == Kind::Drums);
        for (k, step) in KEYS {
            if down.contains(&k) && !self.held.contains_key(&k) {
                let pitch = if kit {
                    // The keys next to each other are the drums in their order.
                    let row = KEYS.iter().position(|x| x.0 == k).unwrap_or(0);
                    super::drums::DRUMS[row % super::drums::DRUMS.len()].pitch
                } else {
                    ((self.octave + 1) * 12 + step).clamp(0, 127) as u8
                };
                self.held.insert(k, pitch);
                self.tell(
                    &doc.desk,
                    Tell::Key {
                        track,
                        pitch,
                        strong: 0.8,
                        long: None,
                    },
                );
            }
        }
    }
    fn let_go(&mut self) {
        for (_, pitch) in self.held.drain() {
            if let Some(l) = &self.live {
                l.tell(Tell::KeyUp {
                    track: self.board.track,
                    pitch,
                });
            }
        }
    }

    fn side(&mut self, ui: &mut Ui, c: &Palette, desk: &mut Desk) {
        w::calm_style(ui);
        w::choice(
            ui,
            c,
            "",
            &mut self.side,
            &[
                (Side::Instrument, "Sound"),
                (Side::Effects, "Effects"),
                (Side::Track, "Mixer"),
                (Side::Whole, "Piece"),
            ],
        );
        let i = self.board.track;
        let track = desk.piece.tracks.get(i).cloned();
        let place = ui.available_rect_before_wrap();
        let name = format!("studio {}", self.side as u8);
        w::column(ui, &name, place, |ui| {
            if self.side == Side::Whole {
                return whole(ui, c, desk);
            }
            let Some(old) = track else {
                w::about(ui, c, "Add an instrument on the left to begin.");
                return;
            };
            let mut t = old.clone();
            match self.side {
                Side::Instrument => {
                    if let Some(name) = instrument(ui, c, &mut t.instrument, i) {
                        t.instrument = presets::find(name).unwrap_or_default();
                        // Drums and tones are at different places.
                        let pitch = if t.instrument.kind == Kind::Drums {
                            38
                        } else if name.contains("bass") || name == "boom" || name == "808" {
                            36
                        } else {
                            60
                        };
                        self.board.hear.push((pitch, 0.8));
                    }
                }
                Side::Effects => {
                    title(ui, c, &t.name, i);
                    chain(ui, c, &mut t.effects);
                }
                _ => {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
                    ui.painter()
                        .circle_filled(pos2(r.left() + 12.0, r.center().y), 6.0, colour(i));
                    w::field(
                        ui,
                        &Palette {
                            fill: c.panel,
                            ..*c
                        },
                        Rect::from_min_max(
                            pos2(r.left() + 22.0, r.top()),
                            pos2(r.right() - 80.0, r.bottom()),
                        ),
                        &mut t.name,
                        "Name",
                        None,
                    );
                    if w::tool(
                        ui,
                        c,
                        pos2(r.right() - 58.0, r.center().y),
                        "Another one like this",
                        "",
                        icon::COPY,
                        false,
                    ) {
                        desk.edit(|p| {
                            let n = add_track(p, &old.instrument.preset);
                            p.tracks[n] = super::piece::Track {
                                name: p.tracks[n].name.clone(),
                                ..old.clone()
                            };
                        });
                    }
                    if w::tool(
                        ui,
                        c,
                        pos2(r.right() - 20.0, r.center().y),
                        "Take it away. Undo brings it back",
                        "",
                        icon::TRASH,
                        false,
                    ) {
                        desk.edit(|p| drop(p.tracks.remove(i)));
                        return;
                    }
                    knobs(
                        ui,
                        c,
                        vec![
                            turn(
                                "Volume",
                                "decibels",
                                &mut t.volume,
                                -36.0,
                                12.0,
                                false,
                                -6.0,
                            ),
                            turn(
                                "Pan",
                                "-1 is left, 1 is right",
                                &mut t.pan,
                                -1.0,
                                1.0,
                                false,
                                0.0,
                            ),
                            turn(
                                "Room",
                                "how much of it goes into the room that all tracks share",
                                &mut t.room,
                                0.0,
                                1.0,
                                false,
                                0.0,
                            ),
                            turn(
                                "Echo",
                                "how much of it goes into the shared echo",
                                &mut t.echo,
                                0.0,
                                1.0,
                                false,
                                0.0,
                            ),
                            turn(
                                "Human",
                                "small differences in time and strength, as people play",
                                &mut t.human,
                                0.0,
                                1.0,
                                false,
                                0.0,
                            ),
                        ],
                    );
                    w::gap_line(ui, c);
                    let others: Vec<String> = desk
                        .piece
                        .tracks
                        .iter()
                        .filter(|o| o.name != old.name)
                        .map(|o| o.name.clone())
                        .collect();
                    let mut on = t.duck.is_some();
                    if !others.is_empty() {
                        w::switch(
                            ui,
                            c,
                            "Make room for another track",
                            "Quieter each time that one plays. With a kick drum this pumps",
                            &mut on,
                        );
                    }
                    if on && t.duck.is_none() {
                        t.duck = Some(Duck {
                            by: others.first().cloned().unwrap_or_default(),
                            note: None,
                            ..Default::default()
                        });
                    } else if !on {
                        t.duck = None;
                    }
                    if let Some(d) = &mut t.duck {
                        let all: Vec<(String, String)> =
                            others.iter().map(|o| (o.clone(), String::new())).collect();
                        if let Some(i) = w::list(ui, c, "For", "", &d.by.clone(), &all) {
                            d.by = others[i].clone();
                        }
                        let mut kick = d.note.as_deref() == Some("kick");
                        if w::switch(ui, c, "Only for its kick", "", &mut kick) {
                            d.note = kick.then(|| "kick".into());
                        }
                        knobs(
                            ui,
                            c,
                            vec![
                                turn(
                                    "Amount",
                                    "how much quieter",
                                    &mut d.amount,
                                    0.0,
                                    1.0,
                                    false,
                                    0.5,
                                ),
                                turn(
                                    "Seconds",
                                    "until it is back",
                                    &mut d.seconds,
                                    0.02,
                                    2.0,
                                    true,
                                    0.2,
                                ),
                            ],
                        );
                    }
                }
            }
            if t != old && desk.piece.tracks.get(i).is_some_and(|x| *x == old) {
                desk.edit(|p| {
                    // Tracks that make room for this one follow its new name.
                    for o in p
                        .tracks
                        .iter_mut()
                        .filter_map(|o| o.duck.as_mut())
                        .filter(|d| d.by == old.name)
                    {
                        o.by = t.name.clone();
                    }
                    p.tracks[i] = t;
                });
            }
        });
    }
}

fn save(doc: &mut Doc) -> Action {
    Action::Note(doc.desk.save().map_or_else(|e| e, |f| format!("Saved {f}")))
}
fn begin(doc: &mut Doc, base: &str, text: &str) -> Result<(), String> {
    let taken = super::names(&doc.sounds());
    let name = (1..)
        .map(|n| format!("{base}-{n}"))
        .find(|n| !taken.contains(n))
        .unwrap_or_default();
    let piece = super::piece::read(&serde_json::from_str(text).map_err(|e| e.to_string())?)?;
    doc.desk.begin(&name, piece);
    Ok(())
}

/// A piece with its tracks in small. Gives back whether to play it at once, when it was pressed.
fn card(ui: &mut Ui, c: &Palette, r: Rect, x: &Card) -> Option<bool> {
    let a = look::tap(ui, &plain(&x.name), r);
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let lit = look::lit(ui, &a);
    p.rect_filled(r, look::round(20.0), look::hover(c, c.fill, lit));
    let top = Rect::from_min_max(
        r.min + vec2(14.0, 12.0),
        pos2(r.right() - 14.0, r.top() + 64.0),
    );
    if let Some(piece) = &x.piece {
        let (beats, n) = (piece.beats().max(0.1), piece.tracks.len().max(1) as f32);
        let tall = (top.height() / n).min(14.0);
        for (i, t) in piece.tracks.iter().enumerate() {
            let y = top.center().y + (i as f32 - n * 0.5) * tall;
            for q in &t.clips {
                let Some(pattern) = t.patterns.get(&q.pattern) else {
                    continue;
                };
                let (from, to) = (
                    q.at / beats,
                    ((q.at + pattern.beats * q.times as f32) / beats).min(1.0),
                );
                let b = Rect::from_min_max(
                    pos2(top.left() + from * top.width(), y + 0.5),
                    pos2(top.left() + to * top.width() - 0.5, y + tall - 1.0),
                );
                p.rect_filled(
                    b,
                    look::round((tall * 0.3).min(3.0)),
                    colour(i).gamma_multiply(0.85),
                );
            }
        }
    }
    look::short(
        &p,
        pos2(r.left() + 14.0, r.top() + 84.0),
        &plain(&x.name),
        15.5,
        600.0,
        c.ink,
        r.width() - 66.0,
    );
    look::clipped(
        &p,
        pos2(r.left() + 14.0, r.top() + 97.0),
        &x.about,
        12.5,
        420.0,
        c.muted,
        r.width() - 66.0,
        2,
    );
    let at = pos2(r.right() - 30.0, r.bottom() - 32.0);
    let b = look::tap(
        ui,
        &format!("Play {}", x.name),
        Rect::from_center_size(at, Vec2::splat(38.0)),
    );
    let t = look::lit(ui, &b);
    p.circle_filled(at, 17.0 + t, look::mix(c.main, look::ORANGE, t));
    look::icon(
        &p,
        icon::PLAY,
        at,
        15.0,
        2.2,
        look::mix(c.on_main, look::EMBER, t),
    );
    look::focus(&p, &a, r, 20.0);
    if b.clicked() {
        Some(true)
    } else {
        a.clicked().then_some(false)
    }
}

fn title(ui: &mut Ui, c: &Palette, name: &str, track: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    ui.painter()
        .circle_filled(pos2(r.left() + 12.0, r.center().y), 6.0, colour(track));
    look::short(
        ui.painter(),
        pos2(r.left() + 28.0, r.center().y),
        name,
        17.0,
        600.0,
        c.ink,
        r.width() - 30.0,
    );
}

/// A number that a knob turns.
struct Turn<'a> {
    name: String,
    about: &'a str,
    v: &'a mut f32,
    low: f32,
    high: f32,
    log: bool,
    usual: f32,
}
fn turn<'a>(
    name: &str,
    about: &'a str,
    v: &'a mut f32,
    low: f32,
    high: f32,
    log: bool,
    usual: f32,
) -> Turn<'a> {
    Turn {
        name: plain(name),
        about,
        v,
        low,
        high,
        log,
        usual,
    }
}

/// Knobs beside each other, four in a row.
fn knobs(ui: &mut Ui, c: &Palette, all: Vec<Turn>) {
    const TALL: f32 = 78.0;
    let wide = ui.available_width();
    let n = (wide / 72.0).floor().max(1.0);
    let (r, _) = ui.allocate_exact_size(
        vec2(wide, (all.len() as f32 / n).ceil() * TALL + 4.0),
        Sense::hover(),
    );
    for (i, t) in all.into_iter().enumerate() {
        let at = pos2(
            r.left() + (0.5 + (i % n as usize) as f32) * wide / n,
            r.top() + 28.0 + (i / n as usize) as f32 * TALL,
        );
        // With equal steps that multiply, the knob turns the share of the way.
        let low = t.low.max(1e-4);
        let share = |v: f32| {
            if t.log {
                (v.max(low) / low).ln() / (t.high / low).ln()
            } else {
                v
            }
        };
        let value = |s: f32| {
            if t.log {
                low * (t.high / low).powf(s)
            } else {
                s
            }
        };
        let range = if t.log { (0.0, 1.0) } else { (t.low, t.high) };
        let mut s = share(*t.v);
        let old = s;
        w::knob(
            ui,
            c,
            at,
            21.0,
            &t.name,
            &mut s,
            range,
            share(t.usual),
            |s| short(value(s), t.high),
        );
        // Looking at a value must never change it.
        if s != old {
            let v = value(s);
            let places = if v.abs() >= 100.0 {
                1.0
            } else if v.abs() >= 10.0 {
                10.0
            } else {
                1000.0
            };
            *t.v = ((v * places).round() / places).clamp(t.low, t.high);
        }
        if !t.about.is_empty() {
            let q = Rect::from_center_size(at, Vec2::splat(44.0));
            ui.interact(q, ui.scope_id().with(("about", &t.name)), Sense::hover())
                .on_hover_ui(|ui| w::tip(ui, c, t.about));
        }
    }
}

/// Large numbers need no decimals, and small ones a few.
fn short(v: f32, high: f32) -> String {
    w::plain(
        v,
        if v.abs() >= 100.0 {
            0
        } else if high <= 2.0 || v.abs() < 1.0 {
            2
        } else {
            1
        },
    )
}

fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    c: &Palette,
    label: &str,
    v: &mut T,
    all: &[T],
    name: fn(T) -> &'static str,
    about: fn(T) -> &'static str,
) {
    let list: Vec<(String, String)> = all
        .iter()
        .map(|x| (plain(name(*x)), about(*x).to_string()))
        .collect();
    if let Some(i) = w::list(ui, c, label, about(*v), &plain(name(*v)), &list) {
        *v = all[i];
    }
}

/// Returns the name of another instrument when one was chosen.
fn instrument(ui: &mut Ui, c: &Palette, p: &mut Patch, track: usize) -> Option<&'static str> {
    let mut chosen = None;
    let now = PRESETS.iter().position(|x| x.name == p.preset);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let step = |by: i32| {
        now.map(|n| PRESETS[(n as i32 + by).rem_euclid(PRESETS.len() as i32) as usize].name)
            .or(Some(PRESETS[0].name))
    };
    let a = look::tap(ui, "Choose an instrument", r);
    let paint = ui.painter();
    paint.rect_filled(
        r,
        look::round(16.0),
        look::hover(c, c.fill, look::lit(ui, &a)),
    );
    paint.rect_filled(
        Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(36.0, 36.0)),
        look::round(11.0),
        colour(track),
    );
    look::icon(
        paint,
        icon::MUSIC,
        r.min + vec2(26.0, 26.0),
        20.0,
        2.0,
        Color32::from_black_alpha(200),
    );
    let name = if p.preset.is_empty() {
        "My own".into()
    } else {
        plain(&p.preset)
    };
    look::short(
        paint,
        pos2(r.left() + 54.0, r.center().y - 8.0),
        &name,
        15.5,
        600.0,
        c.ink,
        r.width() - 140.0,
    );
    look::short(
        paint,
        pos2(r.left() + 54.0, r.center().y + 11.0),
        now.map_or("Changed by hand", |n| PRESETS[n].group),
        12.0,
        450.0,
        c.muted,
        r.width() - 140.0,
    );
    if let Some(Some(name)) = w::menu(c, &a, r.width(), |ui| preset_menu(ui, c, &p.preset)) {
        chosen = Some(name);
    }
    if w::tool(
        ui,
        c,
        pos2(r.right() - 62.0, r.center().y),
        "The instrument before this one",
        "",
        icon::LEFT,
        false,
    ) {
        chosen = step(-1);
    }
    if w::tool(
        ui,
        c,
        pos2(r.right() - 24.0, r.center().y),
        "The next one",
        "",
        icon::RIGHT,
        false,
    ) {
        chosen = step(1);
    }
    if let Some(n) = now {
        w::about(ui, c, PRESETS[n].about);
    }
    use patch::{Filter, Kit, Material, Wave};
    choice(
        ui,
        c,
        "Source",
        &mut p.kind,
        Kind::ALL,
        Kind::name,
        Kind::about,
    );
    match p.kind {
        Kind::Synth => {
            choice(
                ui,
                c,
                "Wave",
                &mut p.wave,
                Wave::ALL,
                Wave::name,
                Wave::about,
            );
            choice(
                ui,
                c,
                "Second wave",
                &mut p.second_wave,
                Wave::ALL,
                Wave::name,
                Wave::about,
            );
        }
        Kind::Grains => choice(
            ui,
            c,
            "Wave",
            &mut p.wave,
            Wave::ALL,
            Wave::name,
            Wave::about,
        ),
        Kind::Struck => choice(
            ui,
            c,
            "Material",
            &mut p.material,
            Material::ALL,
            Material::name,
            Material::about,
        ),
        Kind::Drums => choice(ui, c, "Kit", &mut p.kit, Kit::ALL, Kit::name, Kit::about),
        Kind::Sample => {
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
            w::field(
                ui,
                c,
                r,
                &mut p.file,
                "A file in the sounds folder",
                Some(icon::FOLDER),
            );
        }
        _ => {}
    }
    if matches!(p.kind, Kind::Synth | Kind::Ensemble | Kind::Choir) {
        w::switch(
            ui,
            c,
            "One note at a time",
            "For leads and basses that slide from note to note",
            &mut p.mono,
        );
    }
    let mut group = "";
    for first in KNOBS {
        if first.group == group {
            continue;
        }
        group = first.group;
        let all: Vec<_> = KNOBS
            .iter()
            .filter(|k| k.group == group && k.kinds.contains(&p.kind))
            .collect();
        if all.is_empty() {
            continue;
        }
        let path = match group {
            "Filter" => icon::SPLIT,
            "Movement" => icon::WIND,
            _ => icon::SPEED,
        };
        w::section(ui, c, group, path, group != "Movement", |ui| {
            if group == "Filter" {
                choice(
                    ui,
                    c,
                    "Kind",
                    &mut p.filter,
                    Filter::ALL,
                    Filter::name,
                    Filter::about,
                );
            }
            let old: Vec<f32> = all.iter().map(|k| (k.get)(p)).collect();
            let mut new = old.clone();
            knobs(
                ui,
                c,
                all.iter()
                    .zip(&mut new)
                    .map(|(k, v)| turn(k.name, k.about, v, k.low, k.high, k.log, k.usual))
                    .collect(),
            );
            for ((k, old), new) in all.iter().zip(old).zip(new) {
                if new != old {
                    (k.set)(p, new);
                }
            }
        });
    }
    chosen
}

/// Effects one after another.
fn chain(ui: &mut Ui, c: &Palette, all: &mut Vec<Effect>) {
    let (mut gone, mut swap) = (None, None);
    for (i, e) in all.iter_mut().enumerate() {
        let Some(k) = effects::kind(&e.kind) else {
            continue;
        };
        ui.push_id(i, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
            let on = !e.off;
            let y = r.center().y;
            let a = look::tap(
                ui,
                &format!("{} on or off", k.name),
                Rect::from_min_max(r.min, pos2(r.right() - 74.0, r.bottom())),
            );
            let p = ui.painter();
            p.rect_filled(
                r,
                look::round(12.0),
                look::hover(c, c.fill, look::lit(ui, &a)),
            );
            p.circle(
                pos2(r.left() + 18.0, y),
                5.5,
                if on {
                    look::ORANGE
                } else {
                    Color32::TRANSPARENT
                },
                Stroke::new(1.8, if on { look::ORANGE } else { c.muted }),
            );
            look::text(
                p,
                pos2(r.left() + 34.0, y),
                Align2::LEFT_CENTER,
                &plain(k.name),
                14.5,
                600.0,
                if on { c.ink } else { c.muted },
            );
            if a.on_hover_text(k.about).clicked() {
                e.off = on;
            }
            if i > 0
                && w::tool(
                    ui,
                    c,
                    pos2(r.right() - 54.0, y),
                    "Earlier",
                    "",
                    icon::LEFT,
                    false,
                )
            {
                swap = Some(i);
            }
            if w::tool(
                ui,
                c,
                pos2(r.right() - 20.0, y),
                "Take it away",
                "",
                icon::CLOSE,
                false,
            ) {
                gone = Some(i);
            }
            let old: Vec<f32> = k
                .settings
                .iter()
                .map(|s| effects::value(e, s.name))
                .collect();
            let mut new = old.clone();
            knobs(
                ui,
                c,
                k.settings
                    .iter()
                    .zip(&mut new)
                    .map(|(s, v)| turn(s.name, s.about, v, s.low, s.high, s.log, s.usual))
                    .collect(),
            );
            for ((s, old), new) in k.settings.iter().zip(old).zip(new) {
                if new != old {
                    e.values.insert(s.name.into(), new);
                }
            }
        });
    }
    if let Some(i) = swap {
        all.swap(i, i - 1);
    }
    if let Some(i) = gone {
        all.remove(i);
    }
    if all.is_empty() {
        w::about(ui, c, "No effects yet.");
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    let a = look::tap(ui, "Add an effect", r);
    let p = ui.painter();
    p.rect_filled(
        r,
        look::round(19.0),
        look::hover(c, c.fill, look::lit(ui, &a)),
    );
    look::icon(
        p,
        icon::PLUS,
        pos2(r.left() + 20.0, r.center().y),
        15.0,
        2.3,
        look::ORANGE,
    );
    look::text(
        p,
        pos2(r.left() + 36.0, r.center().y),
        Align2::LEFT_CENTER,
        "Add an effect",
        14.0,
        550.0,
        c.ink,
    );
    w::menu(c, &a, r.width(), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for k in KINDS {
            if w::entry(ui, c, &plain(k.name), k.about, false) {
                all.push(Effect {
                    kind: k.name.into(),
                    off: false,
                    values: Default::default(),
                });
            }
        }
    });
}

fn whole(ui: &mut Ui, c: &Palette, desk: &mut Desk) {
    let old = desk.piece.clone();
    let mut p: Piece = (*old).clone();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    w::field(ui, c, r, &mut p.about, "What it is for", None);
    let (root, kind) = p
        .key
        .split_once(' ')
        .map_or((p.key.clone(), "major".to_string()), |(a, b)| {
            (a.into(), b.into())
        });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), w::LINE), Sense::hover());
    look::text(
        ui.painter(),
        pos2(r.left() + 4.0, r.center().y),
        Align2::LEFT_CENTER,
        "Key",
        14.0,
        450.0,
        c.ink,
    );
    let roots: Vec<(String, String)> = (0..12u8)
        .map(|i| {
            (
                note_name(60 + i)
                    .trim_end_matches(char::is_numeric)
                    .to_string(),
                String::new(),
            )
        })
        .collect();
    let scales: Vec<(String, String)> = [
        "major",
        "minor",
        "harmonic minor",
        "dorian",
        "phrygian",
        "lydian",
        "mixolydian",
        "major pentatonic",
        "minor pentatonic",
    ]
    .map(|n| (n.to_string(), String::new()))
    .to_vec();
    let one = w::list_at(
        ui,
        c,
        Rect::from_min_max(
            pos2(r.left() + 60.0, r.top()),
            pos2(r.left() + 128.0, r.bottom()),
        ),
        "root",
        &root,
        &roots,
    )
    .map(|i| roots[i].0.clone());
    let two = w::list_at(
        ui,
        c,
        Rect::from_min_max(pos2(r.left() + 134.0, r.top()), r.max),
        "scale",
        &kind,
        &scales,
    )
    .map(|i| scales[i].0.clone());
    if one.is_some() || two.is_some() {
        let key = format!(
            "{} {}",
            one.unwrap_or(if root.is_empty() { "C".into() } else { root }),
            two.unwrap_or(kind)
        );
        if scale(&key).is_some() {
            p.key = key;
        }
    }
    let mut beats = p.beats_in_bar as f32;
    if w::amount(
        ui,
        c,
        "Beats in a bar",
        "",
        &mut beats,
        0.05,
        (1.0, 32.0),
        "",
    ) {
        p.beats_in_bar = beats.round() as u32;
    }
    w::slider(
        ui,
        c,
        "Swing",
        "How late every second half beat comes",
        &mut p.swing,
        (0.0, 1.0),
        "",
        Some(0.0),
    );
    w::slider(
        ui,
        c,
        "Loudness",
        "Of the finished piece, in LUFS. Music about -16, strong effects -12, buttons -22",
        &mut p.loudness,
        (-40.0, -6.0),
        "",
        Some(-16.0),
    );
    w::switch(
        ui,
        c,
        "Goes on",
        "The end runs into the start, for music and sounds without an end",
        &mut p.endless,
    );
    let mut fixed = p.length.is_some();
    if w::switch(
        ui,
        c,
        "Fixed length",
        "Without it, the piece ends after its last clip",
        &mut fixed,
    ) {
        p.length = fixed.then(|| old.beats());
    }
    if let Some(l) = &mut p.length {
        w::amount(ui, c, "Length", "", l, 0.1, (0.05, 4000.0), " beats");
    }
    if p.endless {
        p.versions = 1;
    } else {
        let mut n = p.versions as f32;
        if w::amount(
            ui,
            c,
            "Versions",
            "A sound that is heard often needs a few, so that it doesn't get tiring. The game picks one each time",
            &mut n,
            0.05,
            (1.0, 12.0),
            "",
        ) {
            p.versions = n.round() as u32;
        }
        if p.versions > 1 {
            w::slider(
                ui,
                c,
                "Difference",
                "Between the versions",
                &mut p.vary,
                (0.0, 1.0),
                "",
                None,
            );
        }
    }
    w::section(ui, c, "The shared room", icon::CUBE, true, |ui| {
        knobs(
            ui,
            c,
            vec![
                turn(
                    "Size",
                    "0 a small room, 1 a cathedral",
                    &mut p.room.size,
                    0.0,
                    1.0,
                    false,
                    0.5,
                ),
                turn(
                    "Seconds",
                    "until it is silent",
                    &mut p.room.seconds,
                    0.1,
                    20.0,
                    true,
                    2.0,
                ),
                turn(
                    "Bright",
                    "0 heavy curtains, 1 bare stone",
                    &mut p.room.bright,
                    0.0,
                    1.0,
                    false,
                    0.5,
                ),
                turn(
                    "Before",
                    "seconds before the room answers",
                    &mut p.room.before,
                    0.0,
                    0.25,
                    false,
                    0.02,
                ),
            ],
        );
    });
    w::section(ui, c, "The shared echo", icon::AGAIN, true, |ui| {
        knobs(
            ui,
            c,
            vec![
                turn(
                    "Beats",
                    "between two echoes",
                    &mut p.echo.beats,
                    0.05,
                    8.0,
                    true,
                    0.75,
                ),
                turn(
                    "Again",
                    "how much of each comes back",
                    &mut p.echo.again,
                    0.0,
                    0.95,
                    false,
                    0.35,
                ),
                turn("Bright", "", &mut p.echo.bright, 0.0, 1.0, false, 0.5),
            ],
        );
    });
    w::section(ui, c, "Effects on everything", icon::SPARK, true, |ui| {
        chain(ui, c, &mut p.master)
    });
    w::section(
        ui,
        c,
        "The finished sound",
        icon::CHECK,
        true,
        |ui| match &desk.known {
            None => w::about(ui, c, "Being worked out..."),
            Some(k) => {
                let n = |key: &str| k.report[key].as_f64().unwrap_or(0.0);
                w::about(
                    ui,
                    c,
                    &format!(
                        "{:.1} seconds, {:.1} LUFS, peaks at {:.1} dB",
                        n("seconds"),
                        n("loudness_lufs"),
                        n("peak_db")
                    ),
                );
                for (name, v) in k.report["balance_db"].as_object().into_iter().flatten() {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
                    let bar = Rect::from_min_max(
                        pos2(r.left() + 110.0, r.center().y - 3.5),
                        pos2(r.right() - 4.0, r.center().y + 3.5),
                    );
                    let p = ui.painter();
                    look::text(
                        p,
                        pos2(r.left() + 4.0, r.center().y),
                        Align2::LEFT_CENTER,
                        &plain(name),
                        12.5,
                        450.0,
                        c.muted,
                    );
                    p.rect_filled(bar, look::round(3.5), c.fill);
                    let share =
                        ((v.as_f64().unwrap_or(-60.0) as f32 + 42.0) / 42.0).clamp(0.0, 1.0);
                    p.rect_filled(
                        Rect::from_min_size(bar.min, vec2(bar.width() * share, bar.height())),
                        look::round(3.5),
                        look::ORANGE,
                    );
                }
                for x in k.report["warnings"].as_array().unwrap_or(&vec![]) {
                    look_out(ui, c, &plain(x.as_str().unwrap_or("")));
                }
                if k.report["warnings"] == json!([]) {
                    w::about(ui, c, "Nothing stands out as wrong.");
                }
            }
        },
    );
    if p != *old {
        desk.edit(|x| *x = p);
    }
}

fn look_out(ui: &mut Ui, c: &Palette, words: &str) {
    let g = look::galley(
        ui.painter(),
        words,
        13.0,
        500.0,
        w::warm(c),
        ui.available_width() - 8.0,
    );
    let (r, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 6.0), Sense::hover());
    ui.painter().galley(r.min + vec2(4.0, 3.0), g, w::warm(c));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, pos2};

    /// The studio without a window, with made-up mouse and keys.
    struct Room {
        ctx: egui::Context,
        studio: Studio,
        doc: Doc,
        time: f64,
    }

    impl Room {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("railshot-studio-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let ctx = egui::Context::default();
            look::dress(&ctx);
            let mut r = Self {
                ctx,
                studio: Studio::new(),
                doc: Doc::open(&root, None).unwrap(),
                time: 0.0,
            };
            r.frame(vec![]);
            r
        }
        fn frame(&mut self, events: Vec<Event>) -> Vec<Action> {
            self.time += 1.0 / 60.0;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
            let raw = egui::RawInput {
                screen_rect,
                events,
                time: Some(self.time),
                focused: true,
                ..Default::default()
            };
            let mut said = vec![];
            let (studio, doc) = (&mut self.studio, &mut self.doc);
            let whole = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0));
            let head = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 50.0));
            let body = Rect::from_min_max(pos2(0.0, 50.0), whole.max);
            let mut out = self.ctx.run_ui(raw, |ui| {
                studio.show(ui, look::LIGHT, body, head, doc, &mut said)
            });
            out.textures_delta.clear();
            said
        }
        fn mouse(&mut self, button: PointerButton, from: Pos2, to: Pos2) {
            let press = |pos, pressed| Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(from)]);
            self.frame(vec![press(from, true)]);
            for i in 1..=5 {
                self.frame(vec![Event::PointerMoved(
                    from + (to - from) * (i as f32 / 5.0),
                )]);
            }
            self.frame(vec![press(to, false)]);
            // Long enough that the next click isn't the second half of a double click.
            self.time += 1.0;
            self.frame(vec![]);
        }
        fn key(&mut self, key: Key, modifiers: Modifiers) -> Vec<Action> {
            let mut said = vec![];
            for pressed in [true, false] {
                said.extend(self.frame(vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                }]));
            }
            said
        }
        fn notes(&self) -> Vec<super::super::piece::Note> {
            self.doc.desk.piece.tracks[0].patterns["a"].notes.clone()
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.doc.root);
        }
    }

    #[test]
    fn notes_and_clips_are_made_with_the_mouse() {
        let mut r = Room::new("mouse");
        let empty = r#"{"tempo":120,"tracks":[{"name":"Lead","instrument":"simple","patterns":{"a":{"beats":4,"notes":[]}}}]}"#;
        begin(&mut r.doc, "music", empty).unwrap();
        r.frame(vec![]);
        r.frame(vec![]);

        // A click in the lower half puts a note there, and it can be heard.
        let at = pos2(400.0, 700.0);
        r.mouse(PointerButton::Primary, at, at);
        let first = r.notes();
        assert_eq!(first.len(), 1);
        assert!(r.studio.live.is_some() && r.studio.out.is_some());
        // Pulled to the right and up, it is later and higher. One undo takes all of that back.
        r.mouse(
            PointerButton::Primary,
            at + vec2(4.0, 0.0),
            at + vec2(204.0, -48.0),
        );
        let moved = r.notes()[0];
        assert!(
            moved.at > first[0].at && moved.pitch == first[0].pitch + 4,
            "{first:?} {moved:?}"
        );
        r.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(r.notes(), first);
        // Up an octave with the keyboard, then away with it.
        r.mouse(
            PointerButton::Primary,
            at + vec2(4.0, 0.0),
            at + vec2(4.0, 0.0),
        );
        r.key(Key::ArrowUp, Modifiers::SHIFT);
        assert_eq!(r.notes()[0].pitch, first[0].pitch + 12);
        r.key(Key::Delete, Modifiers::NONE);
        assert!(r.notes().is_empty());

        // The clip above: four beats fill the row, so half the width is two beats.
        let clip = pos2(600.0, 204.0);
        r.mouse(PointerButton::Primary, clip, clip + vec2(260.0, 0.0));
        assert_eq!(r.doc.desk.piece.tracks[0].clips[0].at, 1.0);
        r.key(Key::D, Modifiers::COMMAND);
        assert_eq!(r.doc.desk.piece.tracks[0].clips.len(), 2);
        assert_eq!(r.doc.desk.piece.tracks[0].clips[1].at, 5.0);
        r.mouse(
            PointerButton::Secondary,
            clip + vec2(200.0, 0.0),
            clip + vec2(200.0, 0.0),
        );
        assert_eq!(r.doc.desk.piece.tracks[0].clips.len(), 1);
    }

    #[test]
    fn everything_ready_can_be_opened_and_looked_at() {
        let mut r = Room::new("open");
        for name in ["ember-ruins", "heavy-impact"] {
            r.studio.go(&mut r.doc, Go::Open(name.into())).unwrap();
            for side in [Side::Instrument, Side::Effects, Side::Track, Side::Whole] {
                r.studio.side = side;
                for track in 0..r.doc.desk.piece.tracks.len() {
                    let piece = r.doc.desk.piece.clone();
                    r.studio.board.choose(&piece, track);
                    r.studio.board.curve = (track % 2 == 1).then_some("volume");
                    r.frame(vec![]);
                    r.frame(vec![]);
                }
            }
            assert!(
                !r.doc.desk.unsaved(),
                "looking at {name} must not change it"
            );
        }
    }

    #[test]
    fn the_keyboard_plays_and_the_space_bar_starts_and_stops() {
        let mut r = Room::new("keys");
        r.studio.go(&mut r.doc, Go::Music).unwrap();
        r.frame(vec![]);
        let key = |key, pressed| {
            vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]
        };
        r.frame(key(Key::A, true));
        assert_eq!(r.studio.held.get(&Key::A), Some(&60));
        r.frame(key(Key::A, false));
        assert!(r.studio.held.is_empty());
        r.key(Key::Space, Modifiers::NONE);
        assert!(r.studio.playing());
        r.key(Key::Space, Modifiers::NONE);
        assert!(!r.studio.playing());
        let said = r.key(Key::S, Modifiers::COMMAND);
        assert_eq!(said, [Action::Note("Saved sounds/music-1.json".into())]);
        assert!(r.doc.desk.folder.join("music-1.json").is_file() && !r.doc.desk.unsaved());
        r.studio.silence();
        assert!(r.studio.live.is_none());
    }
}
