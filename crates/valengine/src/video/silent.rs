//! A song that nobody hears: its time is the one of a clock. For tests, for tools that play without a window, and where there is no Windows.
use super::{Open, sound};
use crate::app::jobs::Later;
use crate::render::gpu;
use crate::weapons::weapon::Clock;
use std::path::Path;
use wgpu::*;

const WIDE: u32 = 64;
const HIGH: u32 = 36;

pub struct Silent {
    clock: Clock,
    image: Option<TextureView>,
    measuring: Later<f64>,
    lasts: f64,
    /// Where it was, and when.
    at: f64,
    since: f64,
    playing: bool,
    rate: f64,
}

/// Something to see where the image of the video would be.
pub fn picture(device: &Device, queue: &Queue) -> TextureView {
    let t = gpu::target(device, "no video", TextureFormat::Rgba8Unorm, WIDE, HIGH);
    let colors = (0..HIGH).flat_map(|y| {
        (0..WIDE).flat_map(move |x| {
            let [u, v] = [x * 255 / WIDE, y * 255 / HIGH].map(|c| c as u8);
            [u / 2, v / 2, 110 - u / 4, 255]
        })
    });
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(4 * WIDE),
        rows_per_image: None,
    };
    let colors: Vec<u8> = colors.collect();
    queue.write_texture(t.as_image_copy(), &colors, layout, t.size());
    t.create_view(&Default::default())
}

impl Silent {
    pub fn new(file: &Path, image: Option<TextureView>, clock: Clock) -> Self {
        let file = file.to_path_buf();
        Self {
            clock,
            image,
            measuring: Later::new(move || sound::duration(&file)),
            lasts: 0.0,
            at: 0.0,
            since: 0.0,
            playing: false,
            rate: 1.0,
        }
    }

    fn now(&self) -> f64 {
        (self.clock)().as_secs_f64()
    }

    fn rest(&mut self) {
        self.at = self.time();
        self.since = self.now();
    }
}

impl Open for Silent {
    fn update(&mut self, _: bool) -> Result<(), String> {
        // as soon as it is known, also when the time goes on in steps
        if let Some(s) = self.measuring.take(true) {
            if s <= 0.0 {
                return Err("The sound of this file could not be read".into());
            }
            self.lasts = s;
        }
        Ok(())
    }

    fn play(&mut self) {
        self.rest();
        self.playing = true;
    }

    fn pause(&mut self) {
        self.rest();
        self.playing = false;
    }

    fn seek(&mut self, seconds: f64) {
        self.at = seconds;
        self.since = self.now();
    }

    fn set_rate(&mut self, rate: f64) {
        self.rest();
        self.rate = rate;
    }

    fn set_volume(&mut self, _: f32) {}

    fn is_ready(&self) -> bool {
        self.lasts > 0.0
    }

    fn is_playing(&self) -> bool {
        self.playing && !self.has_ended()
    }

    fn is_seeking(&self) -> bool {
        false
    }

    fn has_ended(&self) -> bool {
        self.lasts > 0.0 && self.time() >= self.lasts
    }

    fn time(&self) -> f64 {
        let gone = if self.playing {
            (self.now() - self.since) * self.rate
        } else {
            0.0
        };
        let t = self.at + gone;
        if self.lasts > 0.0 {
            t.min(self.lasts)
        } else {
            t
        }
    }

    fn duration(&self) -> f64 {
        self.lasts
    }

    fn size(&self) -> (u32, u32) {
        (WIDE, HIGH)
    }

    fn image(&self) -> Option<TextureView> {
        self.image.clone().filter(|_| self.is_ready())
    }
}
