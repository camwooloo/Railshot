//! Plays a video file, with its sound, into a texture. Decoding, sound output and synchronization are done by Windows (Media
//! Foundation); the application only asks for the image of each frame.
mod silent;
mod sound;
#[cfg(windows)]
mod windows;

use crate::weapons::weapon::Clock;
use silent::Silent;
pub use sound::{read_audio_peaks, read_sound_track};
use std::path::{Path, PathBuf};
use wgpu::{Device, Queue, TextureView};

/// What the application uses of an open file.
trait Open {
    /// Brings what is new. `wants_image`: without it only the first one comes, and the sound goes on.
    fn update(&mut self, wants_image: bool) -> Result<(), String>;
    fn play(&mut self);
    fn pause(&mut self);
    fn seek(&mut self, seconds: f64);
    fn set_rate(&mut self, rate: f64);
    fn set_volume(&mut self, volume: f32);
    fn is_ready(&self) -> bool;
    fn is_playing(&self) -> bool;
    fn is_seeking(&self) -> bool;
    fn has_ended(&self) -> bool;
    fn time(&self) -> f64;
    fn duration(&self) -> f64;
    /// Of the image, in pixels. 0: not known.
    fn size(&self) -> (u32, u32);
    fn image(&self) -> Option<TextureView>;
    /// Only the sound was asked and there is none: a silent video still counts the time by its image.
    fn lacks_sound(&self) -> bool {
        false
    }
}

pub struct VideoPlayer {
    device: Device,
    queue: Queue,
    clock: Clock,
    /// Nothing is heard, and the time is the one of the clock.
    silent: bool,
    open: Option<Box<dyn Open>>,
    only_sound: bool,
    file: PathBuf,
    /// The last moment asked.
    wanted: f64,
    volume: f32,
    error: String,
}

impl VideoPlayer {
    pub fn new(device: &Device, queue: &Queue, clock: Clock, silent: bool) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            clock,
            silent,
            open: None,
            only_sound: false,
            file: PathBuf::new(),
            wanted: 0.0,
            volume: 1.0,
            error: String::new(),
        }
    }

    /// Paused at the start; follow with `is_ready` and `error`. `only_sound`: nothing of the image is decoded, so it is light and moves
    /// to another moment at once.
    pub fn open(&mut self, file: &Path, only_sound: bool) {
        self.close();
        self.file = file.into();
        self.only_sound = only_sound;
        if !file.is_file() {
            self.error = "Video file not found".into();
            return;
        }
        match self.make(file, only_sound) {
            Ok(mut o) => {
                o.set_volume(self.volume);
                self.open = Some(o);
            }
            Err(e) => self.error = e,
        }
    }

    #[cfg(windows)]
    fn make(&self, file: &Path, only_sound: bool) -> Result<Box<dyn Open>, String> {
        if !self.silent {
            let v = windows::Playing::open(&self.device, &self.queue, file, only_sound)?;
            return Ok(Box::new(v));
        }
        Ok(Box::new(self.without_sound(file, only_sound)))
    }

    #[cfg(not(windows))]
    fn make(&self, file: &Path, only_sound: bool) -> Result<Box<dyn Open>, String> {
        if !self.silent && !sound::is_wave(file) {
            return Err("Videos only play on Windows".into());
        }
        Ok(Box::new(self.without_sound(file, only_sound)))
    }

    fn without_sound(&self, file: &Path, only_sound: bool) -> Silent {
        let image = (!only_sound).then(|| silent::picture(&self.device, &self.queue));
        Silent::new(file, image, self.clock.clone())
    }

    pub fn close(&mut self) {
        self.open = None;
        self.only_sound = false;
        self.wanted = 0.0;
        self.error.clear();
    }

    /// Once per frame.
    pub fn update(&mut self, wants_image: bool) {
        if !self.error.is_empty() {
            return;
        }
        let Some(o) = &mut self.open else { return };
        let news = o.update(wants_image);
        if self.only_sound && (o.lacks_sound() || news.is_err()) {
            let (file, at) = (self.file.clone(), self.wanted);
            self.open(&file, false);
            self.seek(at);
        } else if let Err(e) = news {
            self.error = e;
        }
    }

    pub fn play(&mut self) {
        if let Some(o) = &mut self.open {
            o.play();
        }
    }

    pub fn pause(&mut self) {
        if let Some(o) = &mut self.open {
            o.pause();
        }
    }

    pub fn seek(&mut self, seconds: f64) {
        self.wanted = seconds.max(0.0);
        if let Some(o) = &mut self.open {
            o.seek(self.wanted);
        }
    }

    pub fn set_rate(&mut self, rate: f64) {
        if let Some(o) = &mut self.open {
            o.set_rate(rate);
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        if volume != self.volume {
            self.volume = volume;
            if let Some(o) = &mut self.open {
                o.set_volume(volume);
            }
        }
    }

    /// There is an image to show, or sound to play when only that was asked.
    pub fn is_ready(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.is_ready())
    }

    pub fn is_only_sound(&self) -> bool {
        self.only_sound
    }

    pub fn is_playing(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.is_playing())
    }

    pub fn is_seeking(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.is_seeking())
    }

    pub fn has_ended(&self) -> bool {
        self.open.as_ref().is_some_and(|o| o.has_ended())
    }

    pub fn time(&self) -> f64 {
        self.open.as_ref().map_or(0.0, |o| o.time())
    }

    pub fn duration(&self) -> f64 {
        let s = self.open.as_ref().map_or(0.0, |o| o.duration());
        if s.is_finite() { s } else { 0.0 }
    }

    pub fn aspect(&self) -> f32 {
        match self.open.as_ref().map(|o| o.size()) {
            Some((w, h)) if w > 0 && h > 0 => w as f32 / h as f32,
            _ => crate::rhythm::game::VIDEO_ASPECT,
        }
    }

    /// None until it is ready.
    pub fn image(&self) -> Option<TextureView> {
        self.open.as_ref()?.image()
    }

    pub fn error(&self) -> &str {
        &self.error
    }
}
