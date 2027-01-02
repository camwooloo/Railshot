//! The one sound of the program, which the weapons, the bots and the interface share.
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent, Variation};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// Every copy plays on the same one.
#[derive(Clone)]
pub struct Sound(Rc<RefCell<dyn Speaker>>);

impl Sound {
    pub fn new(speaker: Rc<RefCell<dyn Speaker>>) -> Self {
        Self(speaker)
    }

    pub fn silent() -> Self {
        Self(Rc::new(RefCell::new(())))
    }
}

impl Speaker for Sound {
    fn play_at(&mut self, e: &Arc<SoundEvent>, lag: f32, repeats: bool, gain: f32) {
        self.0.borrow_mut().play_at(e, lag, repeats, gain);
    }
    fn shape(&mut self, e: &Arc<SoundEvent>, gains: &[f32], cents: &[f32], which: i32) {
        self.0.borrow_mut().shape(e, gains, cents, which);
    }
    fn play_apart(&mut self, e: &Arc<SoundEvent>, volume: f32) {
        self.0.borrow_mut().play_apart(e, volume);
    }
    fn stop(&mut self, e: &Arc<SoundEvent>) {
        self.0.borrow_mut().stop(e);
    }
    fn stop_one(&mut self, e: &Arc<SoundEvent>, which: i32) {
        self.0.borrow_mut().stop_one(e, which);
    }
    fn stop_loops(&mut self, e: &Arc<SoundEvent>) {
        self.0.borrow_mut().stop_loops(e);
    }
    fn play_distant(
        &mut self,
        e: &Arc<SoundEvent>,
        curves: &Curves,
        dist: f32,
        side: f32,
        muffle: &Muffle,
    ) {
        (self.0.borrow_mut()).play_distant(e, curves, dist, side, muffle);
    }
    fn play_followed(
        &mut self,
        e: &Arc<SoundEvent>,
        curves: &Curves,
        dist: f32,
        side: f32,
        from: f32,
        which: i32,
    ) {
        (self.0.borrow_mut()).play_followed(e, curves, dist, side, from, which);
    }
    fn follow(&mut self, e: &Arc<SoundEvent>, curves: &Curves, dist: f32, side: f32, which: i32) {
        self.0.borrow_mut().follow(e, curves, dist, side, which);
    }
    fn start_wave(
        &mut self,
        wave: &Arc<Variation>,
        around: bool,
        from: f32,
        ratio: f32,
        at: [f32; 2],
    ) -> u32 {
        (self.0.borrow_mut()).start_wave(wave, around, from, ratio, at)
    }
    fn place_wave(&mut self, id: u32, gain: f32, side: f32) {
        self.0.borrow_mut().place_wave(id, gain, side);
    }
    fn is_wave_over(&self, id: u32) -> bool {
        self.0.borrow().is_wave_over(id)
    }
    fn end_wave(&mut self, id: u32) {
        self.0.borrow_mut().end_wave(id);
    }
    fn mute_all(&mut self) {
        self.0.borrow_mut().mute_all();
    }
}
