//! What is open in the designer, a screen or a badge, with undo.

use super::badge::{self, Badge};
use super::{Screen, load, save};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MOST_UNDO: usize = 300;

/// Something that is a file of its own and can be designed.
pub trait Sheet: Clone + Default + PartialEq {
    const FOLDER: &str;
    fn check(&self) -> Result<(), String>;
    fn load(folder: &Path, name: &str) -> Result<Self, String>;
    fn save(&self, folder: &Path, name: &str) -> Result<(), String>;
    fn is_ready(name: &str) -> bool;
}

impl Sheet for Screen {
    const FOLDER: &str = "menus";
    fn check(&self) -> Result<(), String> {
        Screen::check(self)
    }
    fn load(folder: &Path, name: &str) -> Result<Self, String> {
        load(folder, name)
    }
    fn save(&self, folder: &Path, name: &str) -> Result<(), String> {
        save(folder, name, self)
    }
    fn is_ready(name: &str) -> bool {
        super::READY.iter().any(|r| r.name == name)
    }
}

impl Sheet for Badge {
    const FOLDER: &str = "badges";
    fn check(&self) -> Result<(), String> {
        Badge::check(self)
    }
    fn load(folder: &Path, name: &str) -> Result<Self, String> {
        badge::load(folder, name)
    }
    fn save(&self, folder: &Path, name: &str) -> Result<(), String> {
        badge::save(folder, name, self)
    }
    fn is_ready(name: &str) -> bool {
        badge::READY.iter().any(|r| r.name == name)
    }
}

pub struct Desk<T: Sheet = Screen> {
    pub folder: PathBuf,
    pub name: String,
    pub sheet: Arc<T>,
    saved: Arc<T>,
    /// It is in no file of the project yet.
    fresh: bool,
    undo: Vec<Arc<T>>,
    redo: Vec<Arc<T>>,
    before: Option<Arc<T>>,
    /// Counts up with every change.
    pub revision: u64,
}

impl<T: Sheet> Desk<T> {
    pub fn new(folder: PathBuf) -> Self {
        let none = Arc::new(T::default());
        Self {
            folder,
            name: String::new(),
            sheet: none.clone(),
            saved: none,
            fresh: false,
            undo: vec![],
            redo: vec![],
            before: None,
            revision: 0,
        }
    }
    pub fn is_open(&self) -> bool {
        !self.name.is_empty()
    }
    pub fn unsaved(&self) -> bool {
        self.is_open() && (self.fresh || self.sheet != self.saved)
    }
    /// One of the engine's own, which is copied into the project when it is saved.
    pub fn is_ready_made(&self) -> bool {
        T::is_ready(&self.name) && !self.folder.join(format!("{}.json", self.name)).is_file()
    }

    pub fn open(&mut self, name: &str) -> Result<(), String> {
        let s = Arc::new(T::load(&self.folder, name)?);
        self.put(name, s.clone());
        (self.saved, self.fresh) = (s, false);
        Ok(())
    }
    /// A new screen that is in no file yet.
    pub fn begin(&mut self, name: &str, s: T) {
        self.put(name, Arc::new(s));
        self.fresh = true;
    }
    fn put(&mut self, name: &str, s: Arc<T>) {
        (self.name, self.sheet) = (name.into(), s);
        (self.undo, self.redo, self.before) = (vec![], vec![], None);
        self.revision += 1;
    }
    pub fn save(&mut self) -> Result<String, String> {
        self.commit();
        self.sheet.save(&self.folder, &self.name)?;
        (self.saved, self.fresh) = (self.sheet.clone(), false);
        Ok(format!("{}/{}.json", T::FOLDER, self.name))
    }
    pub fn save_as(&mut self, name: &str) -> Result<String, String> {
        self.name = crate::assets::plain_name(name)?.into();
        self.save()
    }
    pub fn close(&mut self) {
        *self = Self {
            revision: self.revision + 1,
            ..Self::new(std::mem::take(&mut self.folder))
        };
    }

    /// A change that belongs to one undo step together with the next ones, until `commit`.
    /// What isn't allowed is left out, and the reason comes back.
    pub fn edit(&mut self, f: impl FnOnce(&mut T)) -> Result<(), String> {
        let mut new = (*self.sheet).clone();
        f(&mut new);
        if new == *self.sheet {
            return Ok(());
        }
        new.check()?;
        self.before.get_or_insert_with(|| self.sheet.clone());
        self.sheet = Arc::new(new);
        self.revision += 1;
        Ok(())
    }
    pub fn commit(&mut self) {
        if let Some(b) = self.before.take().filter(|b| *b != self.sheet) {
            self.undo.push(b);
            self.redo.clear();
            if self.undo.len() > MOST_UNDO {
                self.undo.remove(0);
            }
        }
    }
    pub fn replace(&mut self, s: T) {
        self.commit();
        self.before = Some(std::mem::replace(&mut self.sheet, Arc::new(s)));
        self.commit();
        self.revision += 1;
    }
    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(s) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(&mut self.sheet, s));
        self.revision += 1;
        true
    }
    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(s) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.sheet, s));
        self.revision += 1;
        true
    }
    pub fn can(&self) -> (bool, bool) {
        (
            !self.undo.is_empty() || self.before.is_some(),
            !self.redo.is_empty(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_back_and_forth() {
        let folder = std::env::temp_dir().join(format!("railshot-menus-{}", std::process::id()));
        let mut d = Desk::<Screen>::new(folder.clone());
        d.open("title").unwrap();
        assert!(!d.unsaved() && d.is_ready_made());
        // Dragging is one step, however often it moves.
        for x in [10.0, 20.0, 30.0] {
            d.edit(|s| s.elements[1].x = x).unwrap();
        }
        d.commit();
        assert!(d.edit(|s| s.elements[1].parent = "nowhere".into()).is_err());
        d.edit(|s| s.pauses = false).unwrap();
        d.commit();
        assert!(d.undo() && d.sheet.pauses && d.sheet.elements[1].x == 30.0);
        assert!(d.undo() && !d.unsaved() && !d.undo());
        assert!(d.redo() && d.unsaved());
        d.save().unwrap();
        assert!(!d.unsaved() && !d.is_ready_made());
        assert_eq!(load(&folder, "title").unwrap(), *d.sheet);
        d.begin("new", Screen::default());
        assert!(d.unsaved());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
