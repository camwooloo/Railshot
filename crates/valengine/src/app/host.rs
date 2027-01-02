//! What only whoever has the window can do for the program: windows of the system, other programs and the Recycle Bin.
use crate::app::jobs::Later;
use std::path::{Path, PathBuf};

pub trait Host {
    /// Asks for a video, on a thread of its own, so that the program keeps drawing behind it.
    fn choose_video(&self) -> Later<Option<PathBuf>>;
    fn show_folder(&self, folder: &Path);
    /// To the Recycle Bin, never for good without the system asking. False: it is still there.
    fn recycle(&self, file: &Path) -> bool;
}

/// Nobody is there to answer.
impl Host for () {
    fn choose_video(&self) -> Later<Option<PathBuf>> {
        Later::default()
    }
    fn show_folder(&self, _: &Path) {}
    fn recycle(&self, _: &Path) -> bool {
        false
    }
}

/// The question for a video, one at a time.
#[derive(Default)]
pub struct FilePicker(Later<Option<PathBuf>>);

impl FilePicker {
    pub fn open(&mut self, host: &dyn Host) {
        if !self.0.is_going() {
            self.0 = host.choose_video();
        }
    }

    /// The chosen file, once.
    pub fn poll(&mut self) -> Option<PathBuf> {
        self.0.take(false).flatten()
    }
}
