//! The studio in the editor: everything around the two boards, and what is heard while working.
//! It works on the same piece as the AI tools do, so what they change shows and sounds at once.

use super::board::{Board, add_track, colour};
use super::desk::Desk;
use super::effects::{self, KINDS};
use super::live::{Live, Out, Tell};
use super::patch::{self, KNOBS, Kind, Patch};
use super::piece::{Duck, Effect, Piece, note_name, scale};
use super::presets::{self, PRESETS};
use super::{RATE, measure, mix};
use crate::doc::Doc;
use crate::editor::{ACCENT, Action, GROUND, HOT, INK, LINE, MUTED, PANEL};
use egui::{Color32, Key, Margin, Rect, RichText, Stroke, Ui, vec2};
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

pub struct Studio {
    pub open: bool,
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
    /// Name, what it is, and whether it is the project's own. Read again every few seconds.
    list: (Option<Instant>, Vec<(String, String, bool)>),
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
pub fn preset_menu(ui: &mut Ui) -> Option<&'static str> {
    let mut chosen = None;
    let mut groups: Vec<&str> = PRESETS.iter().map(|p| p.group).collect();
    groups.dedup();
    for g in groups {
        ui.menu_button(g, |ui| {
            for p in PRESETS.iter().filter(|p| p.group == g) {
                if ui.button(plain(p.name)).on_hover_text(p.about).clicked() {
                    chosen = Some(p.name);
                    ui.close();
                }
            }
        });
    }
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
    (Key::A, 0), (Key::W, 1), (Key::S, 2), (Key::E, 3), (Key::D, 4), (Key::F, 5), (Key::T, 6), (Key::G, 7), (Key::Y, 8),
    (Key::H, 9), (Key::U, 10), (Key::J, 11), (Key::K, 12), (Key::O, 13), (Key::L, 14), (Key::P, 15), (Key::Semicolon, 16),
];

impl Studio {
    pub fn new() -> Self {
        Self {
            open: false,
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
    pub fn leave(&mut self) {
        self.open = false;
        self.silence();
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

    pub fn show(&mut self, ui: &mut Ui, doc: &mut Doc, note: Option<&str>) -> Vec<Action> {
        let mut actions = vec![];
        self.follow(doc);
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

        let bar = egui::Frame::new().fill(PANEL).inner_margin(Margin::symmetric(10, 6));
        egui::Panel::top("studio bar").frame(bar).show(ui, |ui| self.bar(ui, doc, note, &mut actions));
        if !doc.desk.is_open() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(GROUND).inner_margin(Margin::same(24))).show(ui, |ui| self.shelf(ui, doc, &mut actions));
        } else {
            self.keys(ui, doc, &mut actions);
            let desk = &mut doc.desk;
            let side = egui::Frame::new().fill(PANEL).inner_margin(Margin::same(10));
            egui::Panel::right("studio side").frame(side).exact_size(318.0).show(ui, |ui| self.side(ui, desk));
            let at = self.live.as_ref().map_or(0, |l| l.at()) as f64 / desk.piece.beat();
            let held: Vec<u8> = self.held.values().copied().collect();
            let half = ui.available_height() * 0.46;
            egui::Panel::bottom("notes").frame(egui::Frame::new().fill(PANEL)).default_size(half).min_size(160.0).resizable(true).show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin::symmetric(10, 5)).show(ui, |ui| ui.horizontal(|ui| self.board.tools(ui, desk)));
                let rest = ui.available_rect_before_wrap();
                ui.scope_builder(egui::UiBuilder::new().max_rect(rest), |ui| {
                    self.board.notes(ui, desk, at as f32, &held);
                    ui.allocate_rect(rest, egui::Sense::hover());
                });
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.board.arrange(ui, desk, at as f32, &self.levels));
            for (pitch, strong) in std::mem::take(&mut self.board.hear) {
                let track = self.board.track;
                self.tell(&doc.desk, Tell::Key { track, pitch, strong, long: Some(0.35) });
            }
            let round = self.board.round(&doc.desk.piece);
            if round != self.round && let Some(l) = &self.live {
                let beat = doc.desk.piece.beat();
                l.tell(Tell::Round(round.map(|(a, b)| (a as f64 * beat) as usize..(b as f64 * beat) as usize)));
                self.round = round;
            }
            if let Some(beat) = self.board.go.take() {
                let to = (beat as f64 * doc.desk.piece.beat()) as usize;
                self.tell(&doc.desk, Tell::Play(to));
            }
        }
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() {
            doc.desk.commit();
        }
        if self.told != doc.desk.revision && let Some(l) = &self.live {
            let samples = mix::samples(&doc.desk.piece, &doc.desk.folder).unwrap_or_default();
            l.tell(Tell::Piece(doc.desk.piece.clone(), samples));
            self.told = doc.desk.revision;
        }
        actions
    }

    fn bar(&mut self, ui: &mut Ui, doc: &mut Doc, note: Option<&str>, actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            if ui.button("Back to the scene").on_hover_text("F2").clicked() {
                self.leave();
            }
            ui.separator();
            ui.menu_button("Sounds", |ui| self.menu(ui, doc, actions));
            if !doc.desk.is_open() {
                ui.label(RichText::new("Studio").color(INK));
                if let Some(n) = note {
                    ui.label(RichText::new(n).color(HOT));
                }
                return;
            }
            let on = self.playing();
            let play = egui::Button::new(RichText::new(if on { "Stop" } else { "Play" }).color(GROUND).strong()).fill(if on { ACCENT } else { HOT }).min_size(vec2(56.0, 0.0));
            if ui.add(play).on_hover_text("Space. Click the bar numbers to play from there").clicked() {
                self.play_or_stop(&doc.desk);
            }
            if ui.button("From the start").on_hover_text("Enter").clicked() {
                self.start_again(&doc.desk);
            }
            let p = doc.desk.piece.clone();
            let at = self.live.as_ref().map_or(0, |l| l.at()) as f64;
            let beat = at / p.beat();
            let bars = p.beats_in_bar as f64;
            let clock = format!("{}.{}   {:.1} of {:.1} s", (beat / bars) as u32 + 1, (beat % bars) as u32 + 1, at / RATE as f64, p.seconds());
            ui.add_sized(vec2(130.0, 18.0), egui::Label::new(RichText::new(clock).color(INK)));
            let mut tempo = p.tempo;
            if ui.add(egui::DragValue::new(&mut tempo).range(20.0..=400.0).speed(0.25).max_decimals(1).suffix(" bpm")).changed() {
                doc.desk.edit(|p| p.tempo = tempo);
            }
            meter(ui, self.level);
            ui.separator();
            let (back, forth) = doc.desk.can();
            if ui.add_enabled(back, egui::Button::new("Undo")).clicked() {
                doc.desk.undo();
            }
            if ui.add_enabled(forth, egui::Button::new("Redo")).clicked() {
                doc.desk.redo();
            }
            ui.separator();
            if let Some(name) = &mut self.name_as {
                ui.add(egui::TextEdit::singleline(name).desired_width(130.0));
                let name = name.clone();
                if ui.button("Save").clicked() {
                    actions.push(Action::Note(match doc.desk.save_as(&name) {
                        Ok(f) => {
                            (self.name_as, self.name) = (None, doc.desk.name.clone());
                            format!("Saved {f}")
                        }
                        Err(e) => e,
                    }));
                } else if ui.button("Cancel").clicked() {
                    self.name_as = None;
                }
            } else {
                if ui.add_enabled(doc.desk.unsaved(), egui::Button::new("Save")).on_hover_text("Ctrl S").clicked() {
                    actions.push(save(doc));
                }
                let dot = if doc.desk.unsaved() { "  (not saved)" } else { "" };
                ui.label(RichText::new(format!("{}{dot}", doc.desk.name)).color(INK));
            }
            if let Some(n) = note {
                ui.label(RichText::new(n).color(HOT));
            }
        });
    }

    fn menu(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        if ui.button("New music").clicked() {
            begin(doc, "music", MUSIC, actions);
            ui.close();
        }
        if ui.button("New sound effect").clicked() {
            begin(doc, "sound", EFFECT, actions);
            ui.close();
        }
        if doc.desk.is_open() {
            ui.separator();
            if ui.button("Save under a new name...").clicked() {
                self.name_as = Some(format!("{}-2", doc.desk.name));
                ui.close();
            }
            if ui.button("Write a wav file").on_hover_text("For other programs. Games don't need it").clicked() {
                self.write(doc);
                ui.close();
            }
            if ui.button("Play it in this scene").on_hover_text("It becomes the music of the open scene").clicked() {
                let name = doc.desk.name.clone();
                if doc.desk.unsaved() {
                    actions.push(save(doc));
                }
                let mut sound = doc.scene.sound.clone();
                sound.music = name.clone();
                doc.edit_sound(sound);
                actions.push(Action::Note(format!("The scene plays {name} now. Save the scene to keep that")));
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Show all").clicked() {
            if doc.desk.unsaved() {
                actions.push(Action::Note(UNSAVED.into()));
            } else {
                doc.desk.close();
            }
            ui.close();
        }
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for name in super::names(&doc.sounds()) {
                if ui.selectable_label(name == doc.desk.name, &name).clicked() {
                    open(doc, &name, actions);
                    ui.close();
                }
            }
        });
    }

    /// What there is, when nothing is open.
    fn shelf(&mut self, ui: &mut Ui, doc: &mut Doc, actions: &mut Vec<Action>) {
        ui.label(RichText::new("Music and sound effects").size(22.0).color(INK));
        ui.label("Everything here is made by the engine. Open one to hear and change it, or begin a new one.");
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for (label, base, text) in [("New music", "music", MUSIC), ("New sound effect", "sound", EFFECT)] {
                let b = egui::Button::new(RichText::new(label).color(GROUND).strong()).fill(HOT).min_size(vec2(130.0, 28.0));
                if ui.add(b).clicked() {
                    begin(doc, base, text, actions);
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Find").desired_width(200.0));
        });
        ui.add_space(12.0);
        if self.list.0.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            let folder = doc.sounds();
            let own = super::own(&folder);
            let about = |n: &str| super::load(&folder, n).map_or_else(|e| e, |p| p.about);
            let all = super::names(&folder).into_iter().map(|n| (n.clone(), about(&n), own.contains(&n))).collect();
            self.list = (Some(Instant::now()), all);
        }
        let find = self.find.to_lowercase();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (title, mine) in [("In this project", true), ("Ready to use", false)] {
                let list: Vec<_> = self.list.1.iter().filter(|x| x.2 == mine && (x.0.contains(&find) || x.1.to_lowercase().contains(&find))).collect();
                if list.is_empty() {
                    continue;
                }
                ui.label(RichText::new(title).heading().color(INK));
                for (name, about, _) in list {
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(name).min_size(vec2(170.0, 24.0))).clicked() {
                            open(doc, name, actions);
                        }
                        ui.label(about);
                    });
                }
                ui.add_space(12.0);
            }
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
                std::fs::create_dir_all(&to).and_then(|_| std::fs::write(to.join(format!("{name}.wav")), measure::wav(&d.data))).map_err(|e| e.to_string())
            });
            let _ = send.send(done.map_or_else(|e| e, |_| format!("Written to reports/{name}.wav")));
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
        let up: Vec<Key> = self.held.keys().copied().filter(|k| !down.contains(k)).collect();
        let track = self.board.track;
        for k in up {
            if let (Some(pitch), Some(l)) = (self.held.remove(&k), &self.live) {
                l.tell(Tell::KeyUp { track, pitch });
            }
        }
        if !free || doc.desk.piece.tracks.is_empty() {
            return;
        }
        let kit = doc.desk.piece.tracks.get(track).is_some_and(|t| t.instrument.kind == Kind::Drums);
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
                self.tell(&doc.desk, Tell::Key { track, pitch, strong: 0.8, long: None });
            }
        }
    }
    fn let_go(&mut self) {
        for (_, pitch) in self.held.drain() {
            if let Some(l) = &self.live {
                l.tell(Tell::KeyUp { track: self.board.track, pitch });
            }
        }
    }

    fn side(&mut self, ui: &mut Ui, desk: &mut Desk) {
        ui.columns(4, |cols| {
            for (ui, (s, name)) in cols.iter_mut().zip([(Side::Instrument, "Instrument"), (Side::Effects, "Effects"), (Side::Track, "Mixer"), (Side::Whole, "Piece")]) {
                ui.spacing_mut().button_padding.x = 2.0;
                ui.vertical_centered_justified(|ui| ui.selectable_value(&mut self.side, s, name));
            }
        });
        ui.separator();
        let i = self.board.track;
        let track = desk.piece.tracks.get(i).cloned();
        egui::ScrollArea::vertical().auto_shrink(false).id_salt(self.side as u8).show(ui, |ui| {
            if self.side == Side::Whole {
                return whole(ui, desk);
            }
            let Some(old) = track else {
                ui.label("Add an instrument on the left to begin.");
                return;
            };
            let mut t = old.clone();
            match self.side {
                Side::Instrument => {
                    if let Some(name) = instrument(ui, &mut t.instrument, i) {
                        t.instrument = presets::find(name).unwrap_or_default();
                        // Drums and tones are at different places.
                        let pitch = if t.instrument.kind == Kind::Drums { 38 } else if name.contains("bass") || name == "boom" || name == "808" { 36 } else { 60 };
                        self.board.hear.push((pitch, 0.8));
                    }
                }
                Side::Effects => {
                    ui.label(RichText::new(&t.name).heading().color(colour(i)));
                    chain(ui, &mut t.effects);
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut t.name).desired_width(150.0).text_color(colour(i)));
                        if ui.button("Take away").on_hover_text("Undo brings it back").clicked() {
                            desk.edit(|p| drop(p.tracks.remove(i)));
                        } else if ui.button("Copy").clicked() {
                            desk.edit(|p| {
                                let n = add_track(p, &old.instrument.preset);
                                p.tracks[n] = super::piece::Track { name: p.tracks[n].name.clone(), ..old.clone() };
                            });
                        }
                    });
                    grid(ui, "mixer", |ui| {
                        slide(ui, "Volume", "decibels", &mut t.volume, -36.0, 12.0, false);
                        slide(ui, "Pan", "-1 is left, 1 is right", &mut t.pan, -1.0, 1.0, false);
                        slide(ui, "Room", "how much of it goes into the room that all tracks share", &mut t.room, 0.0, 1.0, false);
                        slide(ui, "Echo", "how much of it goes into the shared echo", &mut t.echo, 0.0, 1.0, false);
                        slide(ui, "Human", "small differences in time and strength, as people play", &mut t.human, 0.0, 1.0, false);
                    });
                    ui.separator();
                    let others: Vec<String> = desk.piece.tracks.iter().filter(|o| o.name != old.name).map(|o| o.name.clone()).collect();
                    let mut on = t.duck.is_some();
                    ui.add_enabled_ui(!others.is_empty(), |ui| {
                        ui.checkbox(&mut on, "Make room for another track").on_hover_text("Quieter each time that one plays. With a kick drum this pumps");
                    });
                    if on && t.duck.is_none() {
                        t.duck = Some(Duck { by: others.first().cloned().unwrap_or_default(), note: None, ..Default::default() });
                    } else if !on {
                        t.duck = None;
                    }
                    if let Some(d) = &mut t.duck {
                        egui::ComboBox::from_id_salt("duck").selected_text(&d.by).show_ui(ui, |ui| {
                            for o in &others {
                                ui.selectable_value(&mut d.by, o.clone(), o);
                            }
                        });
                        let mut kick = d.note.as_deref() == Some("kick");
                        if ui.checkbox(&mut kick, "Only for its kick").changed() {
                            d.note = kick.then(|| "kick".into());
                        }
                        grid(ui, "duck", |ui| {
                            slide(ui, "Amount", "how much quieter", &mut d.amount, 0.0, 1.0, false);
                            slide(ui, "Seconds", "until it is back", &mut d.seconds, 0.02, 2.0, true);
                        });
                    }
                }
            }
            if t != old && desk.piece.tracks.get(i).is_some_and(|x| *x == old) {
                desk.edit(|p| {
                    // Tracks that make room for this one follow its new name.
                    for o in p.tracks.iter_mut().filter_map(|o| o.duck.as_mut()).filter(|d| d.by == old.name) {
                        o.by = t.name.clone();
                    }
                    p.tracks[i] = t;
                });
            }
        });
    }
}

const UNSAVED: &str = "Save this piece or undo its changes before opening another.";

fn save(doc: &mut Doc) -> Action {
    Action::Note(doc.desk.save().map_or_else(|e| e, |f| format!("Saved {f}")))
}
fn open(doc: &mut Doc, name: &str, actions: &mut Vec<Action>) {
    if doc.desk.unsaved() {
        actions.push(Action::Note(UNSAVED.into()));
    } else if let Err(e) = doc.desk.open(name) {
        actions.push(Action::Note(e));
    }
}
fn begin(doc: &mut Doc, base: &str, text: &str, actions: &mut Vec<Action>) {
    if doc.desk.unsaved() {
        return actions.push(Action::Note(UNSAVED.into()));
    }
    let taken = super::names(&doc.sounds());
    let name = (1..).map(|n| format!("{base}-{n}")).find(|n| !taken.contains(n)).unwrap_or_default();
    match serde_json::from_str(text).map_err(|e| e.to_string()).and_then(|v| super::piece::read(&v)) {
        Ok(p) => doc.desk.begin(&name, p),
        Err(e) => actions.push(Action::Note(e)),
    }
}

fn meter(ui: &mut Ui, level: f32) {
    let (r, resp) = ui.allocate_exact_size(vec2(110.0, 10.0), egui::Sense::hover());
    let db = super::to_db(level.max(1e-4));
    let share = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
    ui.painter().rect_filled(r, 2.0, GROUND);
    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * share, r.height())), 2.0, if db > -1.5 { ACCENT } else { HOT });
    resp.on_hover_text(format!("{db:.0} dB"));
}

fn grid(ui: &mut Ui, id: &str, f: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([10.0, 5.0]).show(ui, f);
}
fn slide(ui: &mut Ui, name: &str, about: &str, v: &mut f32, low: f32, high: f32, log: bool) {
    ui.label(plain(name)).on_hover_text(about);
    ui.spacing_mut().slider_width = 118.0;
    // Large numbers need no decimals, and small ones a few.
    let places = if v.abs() >= 100.0 { 0 } else if high <= 2.0 || v.abs() < 1.0 { 3 } else { 2 };
    // The formatter only shorts what is shown. Looking at a value must never change it.
    let short = move |n: f64, _: std::ops::RangeInclusive<usize>| {
        let s = format!("{n:.places$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    };
    let slider = egui::Slider::new(v, low..=high).logarithmic(log).smallest_positive(low.max(1e-4) as f64);
    ui.add(slider.clamping(egui::SliderClamping::Edits).custom_formatter(short));
    ui.end_row();
}

fn choice<T: Copy + PartialEq>(ui: &mut Ui, label: &str, v: &mut T, all: &[T], name: fn(T) -> &'static str, about: fn(T) -> &'static str) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label).width(130.0).selected_text(plain(name(*v))).show_ui(ui, |ui| {
        for x in all {
            ui.selectable_value(v, *x, plain(name(*x))).on_hover_text(about(*x));
        }
    });
    ui.end_row();
}

/// Returns the name of another instrument when one was chosen.
fn instrument(ui: &mut Ui, p: &mut Patch, track: usize) -> Option<&'static str> {
    let mut chosen = None;
    let now = PRESETS.iter().position(|x| x.name == p.preset);
    ui.horizontal(|ui| {
        let step = |by: i32| now.map(|n| PRESETS[(n as i32 + by).rem_euclid(PRESETS.len() as i32) as usize].name).or(Some(PRESETS[0].name));
        if ui.button("<").on_hover_text("The instrument before this one").clicked() {
            chosen = step(-1);
        }
        let name = if p.preset.is_empty() { "My own".into() } else { plain(&p.preset) };
        ui.menu_button(RichText::new(name).color(colour(track)).size(15.0), |ui| chosen = preset_menu(ui).or(chosen));
        if ui.button(">").on_hover_text("The next one").clicked() {
            chosen = step(1);
        }
    });
    if let Some(n) = now {
        ui.label(PRESETS[n].about);
    }
    ui.add_space(4.0);
    use patch::{Filter, Kit, Material, Wave};
    grid(ui, "source", |ui| {
        choice(ui, "Source", &mut p.kind, Kind::ALL, Kind::name, Kind::about);
        match p.kind {
            Kind::Synth => {
                choice(ui, "Wave", &mut p.wave, Wave::ALL, Wave::name, Wave::about);
                choice(ui, "Second wave", &mut p.second_wave, Wave::ALL, Wave::name, Wave::about);
            }
            Kind::Grains => choice(ui, "Wave", &mut p.wave, Wave::ALL, Wave::name, Wave::about),
            Kind::Struck => choice(ui, "Material", &mut p.material, Material::ALL, Material::name, Material::about),
            Kind::Drums => choice(ui, "Kit", &mut p.kit, Kit::ALL, Kit::name, Kit::about),
            Kind::Sample => {
                ui.label("File");
                ui.add(egui::TextEdit::singleline(&mut p.file).hint_text("in the sounds folder").desired_width(140.0));
                ui.end_row();
            }
            _ => {}
        }
        if matches!(p.kind, Kind::Synth | Kind::Ensemble | Kind::Choir) {
            ui.label("One at a time").on_hover_text("For leads and basses that slide from note to note");
            ui.checkbox(&mut p.mono, "");
            ui.end_row();
        }
    });
    let mut group = "";
    for first in KNOBS {
        if first.group == group {
            continue;
        }
        group = first.group;
        let all: Vec<_> = KNOBS.iter().filter(|k| k.group == group && k.kinds.contains(&p.kind)).collect();
        if all.is_empty() {
            continue;
        }
        egui::CollapsingHeader::new(RichText::new(group).color(INK)).default_open(group != "Movement").show(ui, |ui| {
            if group == "Filter" {
                grid(ui, "filter kind", |ui| choice(ui, "Kind", &mut p.filter, Filter::ALL, Filter::name, Filter::about));
            }
            grid(ui, group, |ui| {
                for k in all {
                    let mut v = (k.get)(p);
                    slide(ui, k.name, k.about, &mut v, k.low, k.high, k.log);
                    if v != (k.get)(p) {
                        (k.set)(p, v);
                    }
                }
            });
        });
    }
    chosen
}

/// Effects one after another.
fn chain(ui: &mut Ui, all: &mut Vec<Effect>) {
    let mut gone = None;
    let mut swap = None;
    let count = all.len();
    for (i, e) in all.iter_mut().enumerate() {
        let Some(k) = effects::kind(&e.kind) else { continue };
        egui::Frame::new().fill(Color32::from_rgb(0x1b, 0x1b, 0x21)).stroke(Stroke::new(1.0, LINE)).inner_margin(Margin::same(8)).show(ui, |ui| {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    let mut on = !e.off;
                    let text = RichText::new(plain(k.name)).color(if on { INK } else { MUTED });
                    ui.checkbox(&mut on, text).on_hover_text(k.about);
                    e.off = !on;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("x").on_hover_text("Take it away").clicked() {
                            gone = Some(i);
                        }
                        if i > 0 && ui.small_button("up").on_hover_text("Earlier").clicked() {
                            swap = Some(i);
                        }
                    });
                });
                grid(ui, "settings", |ui| {
                    for s in k.settings {
                        let old = effects::value(e, s.name);
                        let mut v = old;
                        slide(ui, s.name, s.about, &mut v, s.low, s.high, s.log);
                        if v != old {
                            e.values.insert(s.name.into(), v);
                        }
                    }
                });
            });
        });
    }
    if let Some(i) = swap {
        all.swap(i, i - 1);
    }
    if let Some(i) = gone {
        all.remove(i);
    }
    if count == 0 {
        ui.label("No effects yet.");
    }
    ui.menu_button("+  Add an effect", |ui| {
        for k in KINDS {
            if ui.button(plain(k.name)).on_hover_text(k.about).clicked() {
                all.push(Effect { kind: k.name.into(), off: false, values: Default::default() });
                ui.close();
            }
        }
    });
}

fn whole(ui: &mut Ui, desk: &mut Desk) {
    let old = desk.piece.clone();
    let mut p: Piece = (*old).clone();
    ui.add(egui::TextEdit::multiline(&mut p.about).hint_text("What it is for").desired_rows(2).desired_width(f32::INFINITY));
    grid(ui, "whole", |ui| {
        ui.label("Key").on_hover_text("Notes that fit have a lighter row");
        let (root, kind) = p.key.split_once(' ').map_or((p.key.clone(), "major".to_string()), |(a, b)| (a.into(), b.into()));
        ui.horizontal(|ui| {
            let (mut r, mut k) = (root.clone(), kind.clone());
            egui::ComboBox::from_id_salt("root").width(44.0).selected_text(&r).show_ui(ui, |ui| {
                for i in 0..12u8 {
                    let n = note_name(60 + i).trim_end_matches(char::is_numeric).to_string();
                    ui.selectable_value(&mut r, n.clone(), n);
                }
            });
            egui::ComboBox::from_id_salt("scale").width(110.0).selected_text(&k).show_ui(ui, |ui| {
                for n in ["major", "minor", "harmonic minor", "dorian", "phrygian", "lydian", "mixolydian", "major pentatonic", "minor pentatonic"] {
                    ui.selectable_value(&mut k, n.to_string(), n);
                }
            });
            if (&r, &k) != (&root, &kind) && scale(&format!("{r} {k}")).is_some() {
                p.key = format!("{r} {k}");
            }
        });
        ui.end_row();
        ui.label("Beats in a bar");
        ui.add(egui::DragValue::new(&mut p.beats_in_bar).range(1..=32));
        ui.end_row();
        slide(ui, "Swing", "how late every second half beat comes", &mut p.swing, 0.0, 1.0, false);
        slide(ui, "Loudness", "of the finished piece, in LUFS. Music about -16, strong effects -12, buttons -22", &mut p.loudness, -40.0, -6.0, false);
        ui.label("Goes on").on_hover_text("The end runs into the start, for music and sounds without an end");
        ui.checkbox(&mut p.endless, "");
        ui.end_row();
        ui.label("Fixed length").on_hover_text("In beats. Without it, the piece ends after its last clip");
        ui.horizontal(|ui| {
            let mut fixed = p.length.is_some();
            ui.checkbox(&mut fixed, "");
            p.length = fixed.then(|| p.length.unwrap_or(old.beats()));
            if let Some(l) = &mut p.length {
                ui.add(egui::DragValue::new(l).range(0.05..=4000.0).speed(0.1).max_decimals(2));
            }
        });
        ui.end_row();
        if p.endless {
            p.versions = 1;
        } else {
            ui.label("Versions").on_hover_text("A sound that is heard often needs a few, so that it doesn't get tiring. The game picks one each time");
            ui.add(egui::DragValue::new(&mut p.versions).range(1..=12));
            ui.end_row();
            if p.versions > 1 {
                slide(ui, "Difference", "between the versions", &mut p.vary, 0.0, 1.0, false);
            }
        }
    });
    egui::CollapsingHeader::new(RichText::new("The shared room and echo").color(INK)).default_open(true).show(ui, |ui| {
        grid(ui, "room", |ui| {
            slide(ui, "Room size", "0 a small room, 1 a cathedral", &mut p.room.size, 0.0, 1.0, false);
            slide(ui, "Room seconds", "until it is silent", &mut p.room.seconds, 0.1, 20.0, true);
            slide(ui, "Room bright", "0 heavy curtains, 1 bare stone", &mut p.room.bright, 0.0, 1.0, false);
            slide(ui, "Room before", "seconds before the room answers", &mut p.room.before, 0.0, 0.25, false);
            slide(ui, "Echo beats", "between two echoes", &mut p.echo.beats, 0.05, 8.0, true);
            slide(ui, "Echo again", "how much of each comes back", &mut p.echo.again, 0.0, 0.95, false);
            slide(ui, "Echo bright", "", &mut p.echo.bright, 0.0, 1.0, false);
        });
    });
    egui::CollapsingHeader::new(RichText::new("Effects on everything").color(INK)).default_open(true).show(ui, |ui| chain(ui, &mut p.master));
    ui.separator();
    ui.label(RichText::new("The finished sound").heading().color(INK));
    match &desk.known {
        None => drop(ui.label("Being worked out...")),
        Some(k) => {
            let n = |key: &str| k.report[key].as_f64().unwrap_or(0.0);
            ui.label(format!("{:.1} seconds, {:.1} LUFS, peaks at {:.1} dB", n("seconds"), n("loudness_lufs"), n("peak_db")));
            for (name, v) in k.report["balance_db"].as_object().into_iter().flatten() {
                let db = v.as_f64().unwrap_or(-60.0) as f32;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(90.0, 8.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 1.0, GROUND);
                    let share = ((db + 42.0) / 42.0).clamp(0.0, 1.0);
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * share, r.height())), 1.0, MUTED);
                    ui.label(RichText::new(plain(name)).small());
                });
            }
            for w in k.report["warnings"].as_array().unwrap_or(&vec![]) {
                ui.label(RichText::new(plain(w.as_str().unwrap_or(""))).color(HOT));
            }
            if k.report["warnings"] == json!([]) {
                ui.label("Nothing stands out as wrong.");
            }
        }
    }
    if p != *old {
        desk.edit(|x| *x = p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::dress;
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
            let root = std::env::temp_dir().join(format!("railshot-studio-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let ctx = egui::Context::default();
            dress(&ctx);
            let mut r = Self { ctx, studio: Studio::new(), doc: Doc::open(&root, None).unwrap(), time: 0.0 };
            r.frame(vec![]);
            r
        }
        fn frame(&mut self, events: Vec<Event>) -> Vec<Action> {
            self.time += 1.0 / 60.0;
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0)));
            let raw = egui::RawInput { screen_rect, events, time: Some(self.time), focused: true, ..Default::default() };
            let mut said = vec![];
            let (studio, doc) = (&mut self.studio, &mut self.doc);
            let mut out = self.ctx.run_ui(raw, |ui| said = studio.show(ui, doc, None));
            out.textures_delta.clear();
            said
        }
        fn mouse(&mut self, button: PointerButton, from: Pos2, to: Pos2) {
            let press = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            self.frame(vec![Event::PointerMoved(from)]);
            self.frame(vec![press(from, true)]);
            for i in 1..=5 {
                self.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 5.0))]);
            }
            self.frame(vec![press(to, false)]);
            // Long enough that the next click isn't the second half of a double click.
            self.time += 1.0;
            self.frame(vec![]);
        }
        fn key(&mut self, key: Key, modifiers: Modifiers) -> Vec<Action> {
            let mut said = vec![];
            for pressed in [true, false] {
                said.extend(self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]));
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
        begin(&mut r.doc, "music", empty, &mut vec![]);
        r.frame(vec![]);
        r.frame(vec![]);

        // A click in the lower half puts a note there, and it can be heard.
        let at = pos2(400.0, 700.0);
        r.mouse(PointerButton::Primary, at, at);
        let first = r.notes();
        assert_eq!(first.len(), 1);
        assert!(r.studio.live.is_some() && r.studio.out.is_some());
        // Pulled to the right and up, it is later and higher. One undo takes all of that back.
        r.mouse(PointerButton::Primary, at + vec2(4.0, 0.0), at + vec2(204.0, -48.0));
        let moved = r.notes()[0];
        assert!(moved.at > first[0].at && moved.pitch == first[0].pitch + 4, "{first:?} {moved:?}");
        r.key(Key::Z, Modifiers::COMMAND);
        assert_eq!(r.notes(), first);
        // Up an octave with the keyboard, then away with it.
        r.mouse(PointerButton::Primary, at + vec2(4.0, 0.0), at + vec2(4.0, 0.0));
        r.key(Key::ArrowUp, Modifiers::SHIFT);
        assert_eq!(r.notes()[0].pitch, first[0].pitch + 12);
        r.key(Key::Delete, Modifiers::NONE);
        assert!(r.notes().is_empty());

        // The clip above: four beats fill the row, so half the width is two beats.
        let clip = pos2(600.0, 130.0);
        r.mouse(PointerButton::Primary, clip, clip + vec2(260.0, 0.0));
        assert_eq!(r.doc.desk.piece.tracks[0].clips[0].at, 1.0);
        r.key(Key::D, Modifiers::COMMAND);
        assert_eq!(r.doc.desk.piece.tracks[0].clips.len(), 2);
        assert_eq!(r.doc.desk.piece.tracks[0].clips[1].at, 5.0);
        r.mouse(PointerButton::Secondary, clip + vec2(200.0, 0.0), clip + vec2(200.0, 0.0));
        assert_eq!(r.doc.desk.piece.tracks[0].clips.len(), 1);
    }

    #[test]
    fn everything_ready_can_be_opened_and_looked_at() {
        let mut r = Room::new("open");
        for name in ["ember-ruins", "heavy-impact"] {
            open(&mut r.doc, name, &mut vec![]);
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
            assert!(!r.doc.desk.unsaved(), "looking at {name} must not change it");
        }
    }

    #[test]
    fn the_keyboard_plays_and_the_space_bar_starts_and_stops() {
        let mut r = Room::new("keys");
        begin(&mut r.doc, "music", MUSIC, &mut vec![]);
        r.frame(vec![]);
        let key = |key, pressed| vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE }];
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
        r.studio.leave();
        assert!(r.studio.live.is_none());
    }
}
