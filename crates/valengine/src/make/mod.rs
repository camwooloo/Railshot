//! Not in the original: writes the files that the game reads, so that places and things of one's own can be played with it.
pub mod bot;
pub mod display;
pub mod hits;
pub mod map;
pub mod pack;
pub mod weapon;

use std::path::Path;
use std::sync::{Arc, Mutex};

/// Makes a file at the moment when it is read, so that large ones don't have to lie on the disk. `has` only asks whether it can.
pub trait Maker: Send + Sync {
    fn has(&self, file: &Path) -> bool;
    fn make(&self, file: &Path) -> Result<Vec<u8>, String>;
}

static MAKER: Mutex<Option<Arc<dyn Maker>>> = Mutex::new(None);

/// From now on, files that are not there come from here.
pub fn use_maker(maker: Option<Arc<dyn Maker>>) {
    *MAKER.lock().unwrap_or_else(|e| e.into_inner()) = maker;
}

fn maker(file: &Path) -> Option<Arc<dyn Maker>> {
    let maker = MAKER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    maker.filter(|m| m.has(file))
}

pub fn can_make(file: &Path) -> bool {
    maker(file).is_some()
}

/// Nothing for files that lie on the disk.
pub fn made(file: &Path) -> Option<Result<Vec<u8>, String>> {
    Some(maker(file)?.make(file))
}

/// The other side of `assets::reader::FileReader`.
#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn one<T: bytemuck::NoUninit>(&mut self, v: T) -> &mut Self {
        self.0.extend(bytemuck::bytes_of(&v));
        self
    }
    pub fn int(&mut self, v: usize) -> &mut Self {
        self.one(v as i32)
    }
    pub fn flag(&mut self, v: bool) -> &mut Self {
        self.one(i32::from(v))
    }
    pub fn many<T: bytemuck::NoUninit>(&mut self, all: &[T]) -> &mut Self {
        self.0.extend(bytemuck::cast_slice(all));
        self
    }
    /// The count, and then all of them.
    pub fn list<T: bytemuck::NoUninit>(&mut self, all: &[T]) -> &mut Self {
        self.int(all.len()).many(all)
    }
    pub fn text(&mut self, t: &str) -> &mut Self {
        self.list(t.as_bytes())
    }
}
