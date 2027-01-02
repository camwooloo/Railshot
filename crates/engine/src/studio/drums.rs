//! Drums, worked out from the way they move: skins, wires, metal plates and the hands and sticks that hit them.

use super::dsp::{Bank, Pair, RATE, Random, Round, Svf, Tuned, from_db, hertz, sides};
use super::patch::Kit;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock};

pub struct Drum {
    pub name: &'static str,
    pub pitch: u8,
}

/// The notes follow General MIDI, so that drum files from elsewhere fit.
pub const DRUMS: &[Drum] = &[
    Drum {
        name: "kick",
        pitch: 36,
    },
    Drum {
        name: "rim",
        pitch: 37,
    },
    Drum {
        name: "snare",
        pitch: 38,
    },
    Drum {
        name: "clap",
        pitch: 39,
    },
    Drum {
        name: "ghost",
        pitch: 40,
    },
    Drum {
        name: "tom_low",
        pitch: 41,
    },
    Drum {
        name: "hat",
        pitch: 42,
    },
    Drum {
        name: "tom_mid",
        pitch: 45,
    },
    Drum {
        name: "open_hat",
        pitch: 46,
    },
    Drum {
        name: "tom_high",
        pitch: 48,
    },
    Drum {
        name: "crash",
        pitch: 49,
    },
    Drum {
        name: "ride",
        pitch: 51,
    },
    Drum {
        name: "tambourine",
        pitch: 54,
    },
    Drum {
        name: "cowbell",
        pitch: 56,
    },
    Drum {
        name: "shaker",
        pitch: 70,
    },
];

/// Different takes of each drum, so that fast hits don't sound like a machine gun.
const TAKES: u32 = 4;
const LEVELS: f32 = 8.0;

type Shelf = HashMap<(Kit, u8, u32, u8), Arc<Vec<Pair>>>;

/// One hit. The same take at the same strength is only worked out once.
pub fn hit(kit: Kit, pitch: u8, strong: f32, take: u32) -> Arc<Vec<Pair>> {
    static SHELF: OnceLock<Mutex<Shelf>> = OnceLock::new();
    let (take, level) = (
        take % TAKES,
        (strong.clamp(0.0, 1.0) * LEVELS).ceil().max(1.0) as u8,
    );
    let shelf = SHELF.get_or_init(Default::default);
    let key = (kit, pitch, take, level);
    if let Some(found) = shelf.lock().ok().and_then(|s| s.get(&key).cloned()) {
        return found;
    }
    let made = Arc::new(make(kit, pitch, level as f32 / LEVELS, take));
    if let Ok(mut s) = shelf.lock() {
        s.insert(key, made.clone());
    }
    made
}

struct Hit {
    data: Vec<Pair>,
    r: Random,
}

/// The tones of a round skin, against its lowest one.
const SKIN: [f32; 10] = [
    1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501, 3.6, 4.06,
];

impl Hit {
    fn new(seconds: f32, seed: u32) -> Self {
        Self {
            data: vec![[0.0; 2]; (seconds * RATE) as usize],
            r: Random::new(seed),
        }
    }
    fn write(&mut self, at: f32, long: f32, pan: f32, mut f: impl FnMut(f32) -> f32) {
        let from = (at * RATE) as usize;
        let [l, r] = sides(pan);
        for (i, d) in self
            .data
            .iter_mut()
            .skip(from)
            .take((long * RATE) as usize)
            .enumerate()
        {
            let t = i as f32 / RATE;
            let v = f(t) * ((long - t) * 300.0).min(1.0);
            d[0] += v * l;
            d[1] += v * r;
        }
    }
    /// A tone that falls quickly from one pitch to another. `fall` is how fast, `fade` the seconds to a thousandth.
    fn drop(&mut self, from: f32, to: f32, fall: f32, fade: f32, amp: f32, attack: f32) {
        let mut phase = 0.0f32;
        self.write(0.0, fade * 1.1, 0.0, |t| {
            let hz = to + (from - to) * (-t * fall).exp();
            phase = (phase + hz / RATE).fract();
            (phase * TAU).sin() * amp * (t / attack).min(1.0) * (-6.91 * t / fade).exp()
        });
    }
    /// Noise between two pitches. It is a little different on both sides, which makes it wide.
    #[allow(clippy::too_many_arguments)]
    fn noise(&mut self, at: f32, low: f32, high: f32, amp: f32, attack: f32, fade: f32, wide: f32) {
        let (h, l) = (Tuned::new(low, 0.7), Tuned::new(high, 0.7));
        let mut f = [[Svf::default(); 2]; 3];
        let mut r = Random::new((self.r.next() * 1e9) as u32);
        let from = (at * RATE) as usize;
        let count = ((attack + fade) * 1.1 * RATE) as usize;
        for (i, d) in self.data.iter_mut().skip(from).take(count).enumerate() {
            let t = i as f32 / RATE;
            let e = if t < attack {
                t / attack
            } else {
                (-6.91 * (t - attack) / fade).exp()
            } * amp;
            let mut n = [0.0; 3];
            for (n, f) in n.iter_mut().zip(&mut f) {
                let x = f[0].high(r.both(), &h);
                *n = f[1].low(x, &l) * e;
            }
            d[0] += n[0] * (1.0 - wide) + n[1] * wide;
            d[1] += n[0] * (1.0 - wide) + n[2] * wide;
        }
    }
    fn ring(&mut self, at: f32, bank: &mut Bank, long: f32) {
        let from = (at * RATE) as usize;
        for d in self.data.iter_mut().skip(from).take((long * RATE) as usize) {
            let y = bank.next();
            d[0] += y[0];
            d[1] += y[1];
        }
    }
    /// The skin of a drum. `tight` is how fast the higher tones die away.
    fn skin(&mut self, hz: f32, fade: f32, amp: f32, tilt: f32, tight: f32) {
        let mut b = Bank::default();
        for (i, k) in SKIN.iter().enumerate() {
            let a = amp * (-(i as f32) * tilt).exp() * self.r.range(0.75, 1.2);
            b.add(
                hz * k * self.r.range(0.995, 1.005),
                a,
                fade / (1.0 + (k - 1.0) * tight),
                self.r.both() * 0.25,
                0.0,
            );
        }
        self.ring(0.0, &mut b, fade * 1.1);
    }
    /// A thin metal plate: a crowd of tones that don't fit together.
    #[allow(clippy::too_many_arguments)]
    fn plate(&mut self, count: usize, low: f32, high: f32, fade: [f32; 2], amp: f32, wide: f32) {
        let mut b = Bank::default();
        let each = amp / (count as f32).sqrt();
        for i in 0..count {
            let k = (i as f32 + self.r.next()) / count as f32;
            let hz = low * (high / low).powf(k);
            let f = fade[0] + (fade[1] - fade[0]) * k;
            b.add(
                hz,
                each * self.r.range(0.3, 1.4),
                f * self.r.range(0.6, 1.3),
                self.r.both() * wide,
                self.r.next() * TAU,
            );
        }
        self.ring(0.0, &mut b, fade[0].max(fade[1]) * 1.3);
    }
    /// The square waves of the old drum machines, only their upper part.
    fn machine(&mut self, amp: f32, fade: f32, cut: f32) {
        const TONES: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
        let mut phase = TONES.map(|_| self.r.next());
        let (h, mut f) = (Tuned::new(cut, 0.9), [Svf::default(); 2]);
        self.write(0.0, fade * 1.1, 0.0, |t| {
            let mut x = 0.0;
            for (p, hz) in phase.iter_mut().zip(TONES) {
                *p = (*p + hz * 1.6 / RATE).fract();
                x += if *p < 0.5 { 1.0 } else { -1.0 };
            }
            let y = f[0].high(x / 6.0, &h);
            f[1].high(y, &h) * amp * (-6.91 * t / fade).exp()
        });
    }
    /// Push it together and round it off.
    fn press(&mut self, drive: f32) {
        let mut r = [Round::default(); 2];
        for d in &mut self.data {
            for (v, r) in d.iter_mut().zip(&mut r) {
                *v = r.run(*v * drive) / drive.sqrt();
            }
        }
    }
    fn done(mut self, top: f32) -> Vec<Pair> {
        let now = self
            .data
            .iter()
            .flatten()
            .fold(1e-6f32, |a, v| a.max(v.abs()));
        let n = self.data.len();
        for (i, d) in self.data.iter_mut().enumerate() {
            let end = ((n - i) as f32 / (0.01 * RATE)).min(1.0);
            *d = d.map(|v| v / now * top * end);
        }
        // Drop the silence at the end.
        let last = self
            .data
            .iter()
            .rposition(|d| d[0].abs().max(d[1].abs()) > 3e-5)
            .unwrap_or(0);
        self.data.truncate(last + 1);
        self.data
    }
}

fn make(kit: Kit, pitch: u8, v: f32, take: u32) -> Vec<Pair> {
    let mut h = Hit::new(4.5, take * 7919 + pitch as u32 * 131 + kit as u32 * 17 + 3);
    let w = h.r.range(0.985, 1.015);
    // Harder hits have more high tones, and not only more loudness.
    let snap = 0.35 + 0.65 * v;
    let nearest = DRUMS
        .iter()
        .min_by_key(|d| (d.pitch as i32 - pitch as i32).abs())
        .map_or("kick", |d| d.name);
    match (nearest, kit) {
        ("kick", Kit::Studio) => {
            h.drop(172.0 * w, 51.0 * w, 62.0, 0.42, 1.0, 0.0012);
            h.skin(78.0 * w, 0.16, 0.18, 0.5, 1.4);
            h.noise(0.0, 1600.0, 5200.0, 0.55 * snap, 0.0004, 0.022, 0.1);
            h.noise(0.0, 220.0, 900.0, 0.35 * snap, 0.0008, 0.05, 0.1);
            h.press(1.7);
            h.done(0.95)
        }
        ("kick", Kit::Electronic) => {
            h.drop(330.0, 47.0, 78.0, 0.62, 1.25, 0.0006);
            h.drop(1900.0, 200.0, 420.0, 0.02, 0.5 * snap, 0.0002);
            h.noise(0.0, 3000.0, 12_000.0, 0.22 * snap, 0.0002, 0.01, 0.0);
            h.press(2.6);
            h.done(0.98)
        }
        ("kick", Kit::Giant) => {
            h.drop(112.0 * w, 41.0 * w, 24.0, 1.7, 1.0, 0.003);
            h.skin(63.0 * w, 1.1, 0.5, 0.35, 1.0);
            h.noise(0.0, 90.0, 700.0, 0.8 * snap, 0.002, 0.16, 0.4);
            h.noise(0.0, 1500.0, 5000.0, 0.28 * snap, 0.0008, 0.035, 0.3);
            h.press(1.9);
            h.done(0.98)
        }
        ("snare", Kit::Studio) | ("ghost", Kit::Studio) => {
            let soft = if nearest == "ghost" { 0.45 } else { 1.0 };
            h.drop(262.0 * w, 188.0 * w, 90.0, 0.16, 0.75, 0.0006);
            h.drop(420.0 * w, 331.0 * w, 90.0, 0.10, 0.4 * soft, 0.0006);
            h.skin(188.0 * w, 0.13, 0.22, 0.25, 0.7);
            // The wires below the skin start a moment later.
            h.noise(
                0.0015,
                1700.0,
                9500.0,
                1.0 * snap * soft,
                0.0015,
                0.17 + 0.07 * v,
                0.55,
            );
            h.noise(0.0, 4500.0, 14_000.0, 0.7 * snap * soft, 0.0003, 0.028, 0.2);
            h.press(1.5);
            h.done(0.9)
        }
        ("snare", Kit::Electronic) | ("ghost", Kit::Electronic) => {
            h.drop(340.0, 185.0, 70.0, 0.15, 0.9, 0.0004);
            h.noise(0.0, 1300.0, 11_000.0, 1.0 * snap, 0.0004, 0.21, 0.6);
            h.noise(0.0, 5000.0, 16_000.0, 0.6 * snap, 0.0002, 0.03, 0.1);
            h.press(2.2);
            h.done(0.92)
        }
        ("snare", Kit::Giant) | ("ghost", Kit::Giant) => {
            h.drop(230.0 * w, 128.0 * w, 45.0, 0.45, 0.8, 0.001);
            h.skin(131.0 * w, 0.42, 0.45, 0.2, 0.8);
            h.noise(0.001, 900.0, 7000.0, 0.9 * snap, 0.002, 0.42, 0.7);
            h.noise(0.0, 3000.0, 12_000.0, 0.5 * snap, 0.0004, 0.04, 0.3);
            h.press(1.7);
            h.done(0.95)
        }
        ("rim", _) => {
            let mut b = Bank::default();
            for (k, a, f) in [
                (1.0, 1.0, 0.05),
                (1.52, 0.7, 0.04),
                (2.71, 0.5, 0.025),
                (4.4, 0.3, 0.015),
            ] {
                b.add(740.0 * w * k, a * 0.5, f, 0.0, 0.4);
            }
            h.ring(0.0, &mut b, 0.1);
            h.noise(0.0, 2000.0, 9000.0, 0.5 * snap, 0.0002, 0.012, 0.1);
            h.done(0.75)
        }
        ("clap", _) => {
            for (i, at) in [0.0, 0.0105, 0.0205, 0.031].into_iter().enumerate() {
                let at = at * h.r.range(0.9, 1.1);
                let long = if i == 3 { 0.2 } else { 0.014 };
                h.noise(at, 850.0, 3400.0, 1.0, 0.0004, long, 0.5);
                h.noise(at, 3000.0, 11_000.0, 0.35 * snap, 0.0003, long * 0.6, 0.6);
            }
            h.press(1.3);
            h.done(0.85)
        }
        ("tom_low" | "tom_mid" | "tom_high", _) => {
            let base = match nearest {
                "tom_low" => 82.0,
                "tom_mid" => 118.0,
                _ => 165.0,
            } * w;
            let (base, fade) = match kit {
                Kit::Giant => (base * 0.74, 1.35),
                Kit::Electronic => (base, 0.5),
                Kit::Studio => (base, 0.55),
            };
            h.drop(base * 1.75, base, 34.0, fade, 1.0, 0.0012);
            h.skin(base, fade * 0.75, 0.42, 0.32, 1.0);
            h.noise(0.0, 300.0, 1800.0, 0.35 * snap, 0.0008, 0.05, 0.2);
            h.noise(0.0, 2200.0, 7500.0, 0.3 * snap, 0.0004, 0.018, 0.2);
            h.press(1.4);
            h.done(0.92)
        }
        ("hat", Kit::Electronic) => {
            h.machine(1.0, 0.075, 7200.0);
            h.noise(0.0, 8000.0, 17_000.0, 0.5 * snap, 0.0002, 0.05, 0.3);
            h.done(0.6)
        }
        ("open_hat", Kit::Electronic) => {
            h.machine(1.0, 0.55, 7000.0);
            h.noise(0.0, 8000.0, 17_000.0, 0.45 * snap, 0.0002, 0.42, 0.4);
            h.done(0.6)
        }
        ("hat", _) => {
            h.plate(60, 3300.0, 15_500.0, [0.05, 0.085], 0.9, 0.25);
            h.noise(0.0, 6500.0, 17_000.0, 0.75 * snap, 0.0003, 0.06, 0.35);
            h.noise(0.0, 2500.0, 6000.0, 0.16, 0.0003, 0.012, 0.1);
            h.done(0.55)
        }
        ("open_hat", _) => {
            h.plate(80, 2900.0, 15_500.0, [0.55, 0.75], 0.9, 0.35);
            h.noise(0.0, 6000.0, 17_000.0, 0.6 * snap, 0.0004, 0.5, 0.5);
            h.done(0.58)
        }
        ("crash", _) => {
            let long = if kit == Kit::Giant { 1.3 } else { 1.0 };
            h.plate(220, 260.0, 15_000.0, [3.2 * long, 1.7 * long], 1.0, 0.8);
            h.noise(0.0, 3500.0, 16_000.0, 0.55 * snap, 0.0015, 1.3 * long, 0.8);
            h.noise(0.0, 700.0, 4000.0, 0.35 * snap, 0.0008, 0.12, 0.4);
            h.done(0.8)
        }
        ("ride", _) => {
            h.plate(90, 420.0, 13_000.0, [2.2, 1.1], 0.5, 0.5);
            let mut b = Bank::default();
            for (k, a, f) in [
                (1.0, 0.5, 1.6),
                (1.483, 0.45, 1.3),
                (2.09, 0.35, 0.9),
                (2.93, 0.25, 0.6),
            ] {
                b.add(2350.0 * w * k, a * 0.5, f, 0.1, 0.0);
            }
            h.ring(0.0, &mut b, 1.8);
            h.noise(0.0, 4000.0, 14_000.0, 0.35 * snap, 0.0003, 0.02, 0.2);
            h.done(0.55)
        }
        ("tambourine", _) => {
            for at in [0.0, 0.012, 0.027, 0.041] {
                let from = at * h.r.range(0.8, 1.2);
                let mut b = Bank::default();
                for _ in 0..14 {
                    b.add(
                        h.r.range(5200.0, 13_500.0),
                        h.r.range(0.03, 0.14),
                        h.r.range(0.05, 0.22),
                        h.r.both() * 0.5,
                        h.r.next() * TAU,
                    );
                }
                h.ring(from, &mut b, 0.3);
            }
            h.noise(0.0, 5000.0, 14_000.0, 0.25 * snap, 0.002, 0.09, 0.4);
            h.done(0.55)
        }
        ("cowbell", _) => {
            let mut b = Bank::default();
            for (hz, a, f) in [
                (562.0, 1.0, 0.34),
                (845.0, 0.9, 0.3),
                (1690.0, 0.35, 0.16),
                (2540.0, 0.25, 0.1),
                (3380.0, 0.15, 0.06),
            ] {
                b.add(hz * w, a * 0.4, f, 0.0, 0.5);
            }
            h.ring(0.0, &mut b, 0.4);
            h.noise(0.0, 1500.0, 6000.0, 0.3 * snap, 0.0003, 0.012, 0.0);
            h.done(0.65)
        }
        ("shaker", _) => {
            // The beads go forward and hit the end.
            h.noise(0.0, 4800.0, 14_000.0, 0.5, 0.045, 0.05, 0.3);
            h.noise(0.043, 5500.0, 15_000.0, 1.0 * snap, 0.004, 0.06, 0.3);
            h.done(0.45)
        }
        _ => {
            h.drop(
                hertz(pitch as f32) * 1.5,
                hertz(pitch as f32),
                40.0,
                0.4,
                1.0,
                0.001,
            );
            h.done(from_db(-2.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drum_of_every_kit_can_be_heard() {
        for kit in Kit::ALL {
            for d in DRUMS {
                for strong in [0.2, 1.0] {
                    let h = hit(*kit, d.pitch, strong, 1);
                    let top = h.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
                    assert!(
                        h.len() > 1500 && (0.3..=1.0).contains(&top),
                        "{} {}: {} samples, {top}",
                        kit.name(),
                        d.name,
                        h.len()
                    );
                    assert!(h.iter().flatten().all(|v| v.is_finite()));
                }
            }
        }
    }
}
