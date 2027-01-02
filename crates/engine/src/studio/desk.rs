//! The piece that is open in the studio, with undo, and its finished sound that is worked out in the background.

use super::measure;
use super::mix::{self, Done};
use super::piece::Piece;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const MOST_UNDO: usize = 200;
/// A change is only worked out when nothing else has changed for this long.
const CALM: Duration = Duration::from_millis(600);

/// What is known about the finished sound of a piece.
pub struct Known {
    pub gain: f32,
    pub report: Value,
    /// The loudest moments, for drawing the wave.
    pub wave: Vec<f32>,
}

pub struct Desk {
    pub folder: PathBuf,
    pub name: String,
    pub piece: Arc<Piece>,
    saved: Arc<Piece>,
    undo: Vec<Arc<Piece>>,
    redo: Vec<Arc<Piece>>,
    before: Option<Arc<Piece>>,
    /// Counts up with every change.
    pub revision: u64,
    changed: Instant,
    worked: u64,
    coming: Option<mpsc::Receiver<Known>>,
    pub known: Option<Known>,
}

impl Desk {
    pub fn new(folder: PathBuf) -> Self {
        let piece = Arc::new(Piece::default());
        Self {
            folder,
            name: String::new(),
            piece: piece.clone(),
            saved: piece,
            undo: vec![],
            redo: vec![],
            before: None,
            revision: 0,
            changed: Instant::now(),
            worked: 0,
            coming: None,
            known: None,
        }
    }
    pub fn is_open(&self) -> bool {
        !self.name.is_empty()
    }
    pub fn unsaved(&self) -> bool {
        self.is_open() && self.piece != self.saved
    }
    fn touched(&mut self) {
        self.revision += 1;
        self.changed = Instant::now();
    }

    pub fn open(&mut self, name: &str) -> Result<(), String> {
        let piece = Arc::new(super::load(&self.folder, name)?);
        self.put(name, piece.clone());
        self.saved = piece;
        Ok(())
    }
    /// Begin a new piece that is in no file yet.
    pub fn begin(&mut self, name: &str, piece: Piece) {
        self.put(name, Arc::new(piece));
        self.saved = Arc::new(Piece {
            tempo: 0.0,
            ..Default::default()
        });
    }
    fn put(&mut self, name: &str, piece: Arc<Piece>) {
        self.name = name.into();
        self.piece = piece;
        (self.undo, self.redo, self.before, self.known) = (vec![], vec![], None, None);
        self.touched();
    }
    pub fn save(&mut self) -> Result<String, String> {
        self.commit();
        super::save(&self.folder, &self.name, &self.piece)?;
        self.saved = self.piece.clone();
        Ok(format!("sounds/{}.json", self.name))
    }

    pub fn save_as(&mut self, name: &str) -> Result<String, String> {
        let name = crate::assets::plain_name(name)?;
        super::save(&self.folder, name, &self.piece)?;
        self.name = name.into();
        self.save()
    }
    pub fn close(&mut self) {
        *self = Self {
            revision: self.revision + 1,
            ..Self::new(std::mem::take(&mut self.folder))
        };
    }

    /// A change that belongs to one undo step together with the next ones, until `commit`.
    /// What isn't allowed is left out.
    pub fn edit(&mut self, f: impl FnOnce(&mut Piece)) {
        let mut new = (*self.piece).clone();
        f(&mut new);
        if new == *self.piece || new.check().is_err() {
            return;
        }
        if self.before.is_none() {
            self.before = Some(self.piece.clone());
        }
        self.piece = Arc::new(new);
        self.touched();
    }
    pub fn commit(&mut self) {
        if let Some(b) = self.before.take().filter(|b| *b != self.piece) {
            self.undo.push(b);
            self.redo.clear();
            if self.undo.len() > MOST_UNDO {
                self.undo.remove(0);
            }
        }
    }
    pub fn replace(&mut self, piece: Piece) {
        self.commit();
        self.before = Some(self.piece.clone());
        self.piece = Arc::new(piece);
        self.commit();
        self.touched();
    }
    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(p) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.piece, p));
        self.touched();
        true
    }
    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(p) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.piece, p));
        self.touched();
        true
    }
    pub fn can(&self) -> (bool, bool) {
        (
            !self.undo.is_empty() || self.before.is_some(),
            !self.redo.is_empty(),
        )
    }

    /// Work out the finished sound in the background when the piece has changed. Returns true when news came in.
    pub fn listen(&mut self) -> bool {
        if let Some(c) = &self.coming {
            match c.try_recv() {
                Ok(k) => {
                    self.known = Some(k);
                    self.coming = None;
                    return true;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.coming = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        } else if self.is_open()
            && self.worked != self.revision
            && (self.known.is_none() || self.changed.elapsed() > CALM)
        {
            self.worked = self.revision;
            let (send, coming) = mpsc::channel();
            self.coming = Some(coming);
            let (piece, folder) = (self.piece.clone(), self.folder.clone());
            std::thread::spawn(move || {
                let samples = mix::samples(&piece, &folder).unwrap_or_default();
                let done = mix::render(&piece, 0, &samples, 4);
                let each = (done.data.len() / 1500).max(1);
                let wave = done
                    .data
                    .chunks(each)
                    .map(|c| c.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs())))
                    .collect();
                let _ = send.send(Known {
                    gain: done.gain,
                    report: measure::report(&piece, &done),
                    wave,
                });
            });
        }
        false
    }
}

/// The picture of a finished piece as a file.
pub fn png(piece: &Piece, done: &Done) -> Result<Vec<u8>, String> {
    let bar = piece.beats_in_bar as f32 * 60.0 / piece.tempo;
    let p = measure::picture(&done.data, Some(bar));
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, p.width as u32, p.height as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&p.data).map_err(|e| e.to_string())?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(out)
}
