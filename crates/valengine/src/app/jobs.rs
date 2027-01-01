//! What goes on behind the game: reads of the installed game, and files being read by other threads.
use crate::weapons::skins::{GameReader, Reading};
use std::path::Path;
use std::thread::JoinHandle;

/// One thing that is read from the installed game once.
pub struct Job {
    pub reader: GameReader,
    pub reading: bool,
    checked: f64,
}

impl Job {
    pub fn new(home: &Path, data: &Path, log: &str) -> Self {
        Self {
            reader: GameReader::new(home, data, log),
            reading: false,
            checked: 0.0,
        }
    }

    pub fn start(&mut self, args: &[&str]) -> bool {
        self.reading = self.reader.start(args);
        self.reading
    }

    /// Looks at it once every `every` seconds. The answer, once: whether it went well.
    pub fn ended(&mut self, time: f64, every: f64) -> Option<bool> {
        if !self.reading || time - self.checked <= every {
            return None;
        }
        self.checked = time;
        let r = self.reader.check();
        if r == Reading::Now {
            return None;
        }
        self.reading = false;
        Some(r == Reading::Done)
    }
}

/// What another thread is making.
pub struct Later<T>(Option<JoinHandle<T>>);

impl<T> Default for Later<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: Send + 'static> Later<T> {
    pub fn new(make: impl FnOnce() -> T + Send + 'static) -> Self {
        Self(Some(std::thread::spawn(make)))
    }

    pub fn is_going(&self) -> bool {
        self.0.is_some()
    }

    /// Once, when it is ready. `wait`: until then.
    pub fn take(&mut self, wait: bool) -> Option<T> {
        if !wait && !self.0.as_ref()?.is_finished() {
            return None;
        }
        self.0.take()?.join().ok()
    }
}
