//! Frame times and what can be learned from them.

use serde::Serialize;
use std::collections::VecDeque;

#[derive(Default)]
pub struct Perf {
    frames: VecDeque<(f32, f32)>,
    total: f32,
    /// Seconds of history to keep.
    keep: f32,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Stats {
    pub frames: usize,
    pub seconds: f32,
    pub fps_average: f32,
    /// Average FPS of the slowest hundredth of all frames.
    pub fps_1_percent_low: f32,
    pub frame_ms_median: f32,
    pub frame_ms_95: f32,
    pub frame_ms_99: f32,
    pub frame_ms_worst: f32,
    /// Work on the processor, without waiting for the graphics card.
    pub cpu_ms: f32,
}

impl Perf {
    pub fn new(keep: f32) -> Self {
        Self {
            keep,
            ..Default::default()
        }
    }
    pub fn clear(&mut self) {
        self.frames.clear();
        self.total = 0.0;
    }
    /// Both in seconds.
    pub fn add(&mut self, frame: f32, cpu: f32) {
        self.frames.push_back((frame, cpu));
        self.total += frame;
        while self.total > self.keep && self.frames.len() > 1 {
            self.total -= self.frames.pop_front().map_or(0.0, |f| f.0);
        }
    }
    pub fn stats(&self) -> Stats {
        let n = self.frames.len();
        if n == 0 {
            return Stats::default();
        }
        let mut times: Vec<f32> = self.frames.iter().map(|f| f.0).collect();
        times.sort_unstable_by(f32::total_cmp);
        let at = |p: f32| times[((n - 1) as f32 * p) as usize] * 1000.0;
        let sum: f64 = times.iter().map(|t| *t as f64).sum();
        let slow = &times[n - n.div_ceil(100)..];
        Stats {
            frames: n,
            seconds: sum as f32,
            fps_average: (n as f64 / sum.max(1e-9)) as f32,
            fps_1_percent_low: slow.len() as f32 / slow.iter().sum::<f32>().max(1e-9),
            frame_ms_median: at(0.5),
            frame_ms_95: at(0.95),
            frame_ms_99: at(0.99),
            frame_ms_worst: at(1.0),
            cpu_ms: self.frames.iter().map(|f| f.1).sum::<f32>() / n as f32 * 1000.0,
        }
    }
    /// The slowest frames as [seconds since the start, milliseconds], to find out what holds things up.
    pub fn slowest(&self, count: usize) -> Vec<[f32; 2]> {
        let mut at = 0.0;
        let mut all: Vec<[f32; 2]> = self
            .frames
            .iter()
            .map(|f| {
                at += f.0;
                [at, f.0 * 1000.0]
            })
            .collect();
        all.sort_unstable_by(|a, b| b[1].total_cmp(&a[1]));
        all.truncate(count);
        all
    }
    /// The last frame times in milliseconds, for the graph.
    pub fn recent(&self, count: usize) -> impl Iterator<Item = f32> + '_ {
        self.frames
            .iter()
            .skip(self.frames.len().saturating_sub(count))
            .map(|f| f.0 * 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_frames_show_in_the_low() {
        let mut p = Perf::new(100.0);
        for i in 0..1000 {
            p.add(if i % 100 == 0 { 0.010 } else { 0.001 }, 0.0005);
        }
        let s = p.stats();
        assert!((s.fps_average - 917.4).abs() < 1.0, "{s:?}");
        assert!((s.fps_1_percent_low - 100.0).abs() < 1.0, "{s:?}");
        assert!((s.cpu_ms - 0.5).abs() < 0.01);
    }
}
