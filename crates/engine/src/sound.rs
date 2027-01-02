//! The built-in sounds, worked out in code when the engine starts, so that every game sounds good
//! without any files. A file with the same name in the project's `sounds` folder replaces one.

use std::f32::consts::TAU;

pub const RATE: u32 = 48_000;

/// Name, what it is, how many versions there are, and whether it goes on until it is stopped.
pub struct Info {
    pub name: &'static str,
    pub about: &'static str,
    pub versions: u32,
    pub endless: bool,
}

const fn once(name: &'static str, about: &'static str) -> Info {
    Info {
        name,
        about,
        versions: 1,
        endless: false,
    }
}
const fn some(name: &'static str, about: &'static str, versions: u32) -> Info {
    Info {
        name,
        about,
        versions,
        endless: false,
    }
}
const fn endless(name: &'static str, about: &'static str) -> Info {
    Info {
        name,
        about,
        versions: 1,
        endless: true,
    }
}

pub const SOUNDS: &[Info] = &[
    some("step/stone", "a footstep on stone", 5),
    some("step/wood", "a footstep on boards", 5),
    some("step/metal", "a footstep on metal", 5),
    some("step/grass", "a footstep on grass", 5),
    some("step/snow", "a footstep on snow", 5),
    some("step/soft", "a footstep on something soft or plain", 5),
    some("land/stone", "landing on stone", 3),
    some("land/wood", "landing on boards", 3),
    some("land/metal", "landing on metal", 3),
    some("land/grass", "landing on grass", 3),
    some("land/snow", "landing on snow", 3),
    some("land/soft", "landing on something soft or plain", 3),
    some("hit/stone", "stone or brick hits something", 4),
    some("hit/wood", "wood hits something", 4),
    some("hit/metal", "metal hits something", 4),
    some("hit/grass", "earth or leaves hit something", 4),
    some("hit/snow", "snow hits something", 4),
    some("hit/soft", "something light or plastic hits something", 4),
    some("jump", "a jump", 3),
    some("whoosh", "something fast goes past", 3),
    some("punch", "a strong, dull hit", 3),
    some("break", "something shatters", 2),
    some("splash", "something falls into water", 2),
    once("coin", "a coin or another small find"),
    once("gem", "a rare find"),
    once("heal", "health comes back"),
    once("power_up", "the player becomes stronger"),
    once("checkpoint", "a place or a step is reached"),
    once("win", "a level or a game is won"),
    once("lose", "a level or a game is lost"),
    once("hurt", "the player is hurt"),
    once("warning", "time runs out, or danger"),
    once("click", "a button is pressed"),
    once("hover", "the pointer is on a button"),
    once("confirm", "yes, or a choice is made"),
    once("cancel", "no, or it doesn't work"),
    once("message", "something new to read"),
    once("tick", "one tick of a clock"),
    once("switch", "a lever or a switch"),
    once("unlock", "a key turns in a lock"),
    once("door", "a heavy door moves"),
    once("spring", "a jump pad throws the player up"),
    once("teleport", "someone appears or goes away"),
    once("engine_start", "a machine starts up"),
    once("rumble", "the ground shakes"),
    endless("rain", "steady rain"),
    endless("wind", "wind"),
    endless("air", "a quiet day outside"),
    endless("birds", "a quiet day with birds"),
    endless("night", "crickets at night"),
    endless("city", "a distant city"),
    endless("cave", "a deep cave with drops of water"),
    endless("machine", "a running machine or a spaceship"),
    endless("fire", "a crackling fire"),
    endless("water", "running water"),
];

pub fn info(name: &str) -> Option<&'static Info> {
    SOUNDS.iter().find(|s| s.name == name)
}

/// Seconds of a sound that goes on.
const ROUND: f32 = 9.0;
/// The end is mixed into the start over this time, so that the seam can't be heard.
const SEAM: f32 = 1.5;

#[derive(Clone, Copy)]
struct Random(u32);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }
    fn both(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// Lets through what lies around one pitch.
#[derive(Default, Clone, Copy)]
struct Band {
    low: f32,
    mid: f32,
}

impl Band {
    fn pass(&mut self, x: f32, hz: f32, q: f32) -> f32 {
        let g = (std::f32::consts::PI * (hz / RATE as f32).min(0.45)).tan();
        let k = 1.0 / q;
        let a = 1.0 / (1.0 + g * (g + k));
        let v = x - self.low;
        let mid = a * (self.mid + g * v);
        let low = self.low + g * mid;
        (self.low, self.mid) = (2.0 * low - self.low, 2.0 * mid - self.mid);
        mid * k
    }
}

/// How a sound swells and dies away: seconds to full strength, then how fast it fades.
#[derive(Clone, Copy)]
struct Env(f32, f32);

impl Env {
    fn at(self, t: f32) -> f32 {
        if t < self.0 {
            (t / self.0).powf(0.7)
        } else {
            (-(t - self.0) * self.1).exp()
        }
    }
}

struct Clip {
    data: Vec<[f32; 2]>,
    r: Random,
}

impl Clip {
    fn new(seconds: f32, seed: u32) -> Self {
        let mut r = Random(seed.wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..8 {
            r.next();
        }
        Self {
            data: vec![[0.0; 2]; (seconds * RATE as f32) as usize],
            r,
        }
    }
    fn write(&mut self, at: f32, long: f32, pan: f32, mut f: impl FnMut(f32) -> f32) {
        let from = (at * RATE as f32) as usize;
        let count = (long * RATE as f32) as usize;
        let sides = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
        for i in 0..count.min(self.data.len().saturating_sub(from)) {
            let t = i as f32 / RATE as f32;
            let v = f(t) * ((long - t) * 200.0).min(1.0);
            let d = &mut self.data[from + i];
            d[0] += v * sides[0];
            d[1] += v * sides[1];
        }
    }
    /// A tone that glides from one pitch to another. `rich` adds overtones.
    fn tone(&mut self, at: f32, long: f32, hz: [f32; 2], amp: f32, env: Env, rich: f32) {
        let mut phase = 0.0f32;
        self.write(at, long, 0.0, |t| {
            let k = (t / long).min(1.0);
            phase = (phase + hz[0] * (hz[1] / hz[0]).powf(k) / RATE as f32).fract();
            let a = phase * TAU;
            (a.sin()
                + rich * (0.5 * (2.0 * a).sin() + 0.33 * (3.0 * a).sin() + 0.2 * (5.0 * a).sin()))
                * amp
                * env.at(t)
        });
    }
    /// Rushing air around a pitch that glides.
    fn air(&mut self, at: f32, long: f32, hz: [f32; 2], q: f32, amp: f32, env: Env, pan: f32) {
        let (mut r, mut a, mut b) = (
            Random(self.r.0 ^ 0x5bd1_e995 | 1),
            Band::default(),
            Band::default(),
        );
        self.r.next();
        self.write(at, long, pan, |t| {
            let c = hz[0] * (hz[1] / hz[0]).powf((t / long).min(1.0));
            let x = a.pass(r.both(), c, q);
            b.pass(x, c, q) * amp * env.at(t) * 2.2
        });
    }
    /// A struck body: pitch, strength and how fast it fades for each of its tones.
    fn ring(&mut self, at: f32, tones: &[(f32, f32, f32)], amp: f32) {
        for &(hz, strong, fade) in tones {
            let long = (7.0 / fade).min(6.0);
            let pan = self.r.both() * 0.25;
            self.write(at, long, pan, |t| {
                (t * TAU * hz).sin() * strong * amp * (t * 3000.0).min(1.0) * (-t * fade).exp()
            });
        }
    }
    /// Many tiny bursts, for gravel, snow, fire and rain.
    fn grains(
        &mut self,
        at: f32,
        long: f32,
        count: u32,
        hz: [f32; 2],
        amp: f32,
        fade: f32,
        wide: f32,
    ) {
        for _ in 0..count {
            let k = self.r.next();
            let (c, size, pan) = (
                self.r.range(hz[0], hz[1]),
                self.r.range(0.0015, 0.007),
                self.r.both() * wide,
            );
            let loud = amp * self.r.next().powi(2) * (-k * fade).exp();
            self.air(
                at + k * long,
                size * 4.0,
                [c, c * 0.8],
                1.6,
                loud * 1.6,
                Env(0.0004, 1.0 / size),
                pan,
            );
        }
    }
    fn note(&mut self, at: f32, hz: f32, amp: f32, fade: f32) {
        // A soft bell: a clean tone with a short bright start.
        self.ring(
            at,
            &[
                (hz, 1.0, fade),
                (hz * 2.0, 0.32, fade * 1.6),
                (hz * 3.01, 0.16, fade * 2.6),
                (hz * 5.4, 0.09, fade * 6.0),
            ],
            amp,
        );
    }
    /// A little room around it.
    fn echo(&mut self, amp: f32, long: f32) {
        let n = self.data.len();
        for (k, (ms, side)) in [
            (23.0, 0),
            (31.0, 1),
            (43.0, 0),
            (59.0, 1),
            (83.0, 0),
            (107.0, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let d = (ms * long * RATE as f32 / 1000.0) as usize;
            let g = amp * 0.75f32.powi(k as i32);
            for i in (d..n).rev() {
                self.data[i][side] += self.data[i - d][1 - side] * g;
            }
        }
    }
    /// The same loudness for every sound, soft at the top, and silent at the end.
    fn finish(mut self, loud: f32) -> Vec<[f32; 2]> {
        let top = self
            .data
            .iter()
            .flatten()
            .fold(1e-6f32, |a, v| a.max(v.abs()));
        let n = self.data.len();
        for (i, d) in self.data.iter_mut().enumerate() {
            let end = ((n - 1 - i) as f32 / (0.012 * RATE as f32)).min(1.0);
            *d = d.map(|v| (v / top * 1.5).tanh() / 1.5f32.tanh() * loud * end);
        }
        self.data
    }
    fn round(self, loud: f32) -> Vec<[f32; 2]> {
        let (n, seam) = (
            (ROUND * RATE as f32) as usize,
            (SEAM * RATE as f32) as usize,
        );
        let mut out = self.data[..n].to_vec();
        for i in 0..seam {
            let k = i as f32 / seam as f32 * std::f32::consts::FRAC_PI_2;
            for s in 0..2 {
                out[i][s] = out[i][s] * k.sin() + self.data[n + i][s] * k.cos();
            }
        }
        // By its average and not its highest point, because single drops stick out.
        let mean = (out.iter().flatten().map(|v| v * v).sum::<f32>() / (2 * n) as f32)
            .sqrt()
            .max(1e-6);
        out.iter()
            .map(|d| d.map(|v| (v / mean * loud).tanh() * 0.95))
            .collect()
    }
}

const METAL: [(f32, f32, f32); 6] = [
    (1.0, 0.6, 1.0),
    (2.32, 1.0, 1.25),
    (4.25, 0.7, 1.7),
    (6.63, 0.5, 2.3),
    (9.38, 0.35, 3.2),
    (12.2, 0.2, 4.0),
];

/// Every surface has its own way to answer to a knock. `weight` goes from a light step (0.4) to a hard landing (1.5).
fn knock(c: &mut Clip, at: f32, surface: &str, weight: f32) {
    let v = c.r.range(0.9, 1.12);
    let low = 1.0 / (0.7 + weight * 0.5);
    match surface {
        "wood" => {
            c.tone(
                at,
                0.14,
                [150.0 * v * low, 82.0 * low],
                0.5 * weight,
                Env(0.002, 34.0),
                0.15,
            );
            c.ring(
                at,
                &[
                    (212.0 * v * low, 0.8, 34.0),
                    (388.0 * v * low, 0.55, 42.0),
                    (655.0 * v, 0.3, 60.0),
                    (1120.0 * v, 0.22, 90.0),
                ],
                1.0,
            );
            c.air(
                at,
                0.03,
                [1900.0 * v, 1200.0],
                0.9,
                1.3,
                Env(0.0008, 130.0),
                0.0,
            );
        }
        "metal" => {
            let base = 190.0 * v * low;
            let tones = METAL.map(|(k, a, f)| {
                (
                    base * k * (1.0 + 0.01 * v),
                    a * 0.36,
                    f * 11.0 / weight.max(0.6),
                )
            });
            c.ring(at, &tones, 0.55);
            c.tone(
                at,
                0.1,
                [125.0 * low, 70.0 * low],
                0.55 * weight,
                Env(0.002, 42.0),
                0.1,
            );
            c.air(
                at,
                0.03,
                [3800.0 * v, 2600.0],
                0.9,
                1.0,
                Env(0.0006, 150.0),
                0.0,
            );
        }
        "grass" => {
            c.tone(
                at,
                0.12,
                [92.0 * v * low, 54.0 * low],
                0.55 * weight,
                Env(0.004, 40.0),
                0.0,
            );
            c.air(
                at,
                0.16,
                [2600.0 * v, 1500.0],
                0.6,
                0.30,
                Env(0.016, 30.0),
                0.1,
            );
            c.grains(at, 0.13, 16, [1800.0, 5200.0], 0.75, 1.4, 0.3);
        }
        "snow" => {
            c.tone(
                at,
                0.12,
                [84.0 * v * low, 50.0 * low],
                0.5 * weight,
                Env(0.005, 36.0),
                0.0,
            );
            c.grains(at, 0.15, 46, [700.0, 2600.0], 1.1, 1.0, 0.25);
            c.air(
                at + 0.01,
                0.17,
                [1300.0 * v, 800.0],
                0.8,
                0.3,
                Env(0.03, 26.0),
                0.0,
            );
        }
        "soft" => {
            c.tone(
                at,
                0.12,
                [118.0 * v * low, 64.0 * low],
                0.6 * weight,
                Env(0.003, 38.0),
                0.12,
            );
            c.air(
                at,
                0.05,
                [1100.0 * v, 600.0],
                0.8,
                1.7,
                Env(0.002, 80.0),
                0.0,
            );
        }
        _ => {
            c.tone(
                at,
                0.12,
                [128.0 * v * low, 62.0 * low],
                0.5 * weight,
                Env(0.0018, 44.0),
                0.1,
            );
            c.air(
                at,
                0.05,
                [2500.0 * v, 1500.0],
                0.7,
                1.9,
                Env(0.0009, 95.0),
                0.0,
            );
            c.ring(
                at,
                &[(910.0 * v, 0.16, 95.0), (1730.0 * v, 0.1, 120.0)],
                1.0,
            );
            c.grains(at + 0.004, 0.07, 11, [2200.0, 6000.0], 1.5, 2.0, 0.2);
        }
    }
}

/// One version of a built-in sound. The same name and version always sound the same.
pub fn make(name: &str, version: u32) -> Option<Vec<[f32; 2]>> {
    let what = info(name)?;
    let seed = name
        .bytes()
        .fold(17u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32))
        + version * 977;
    let clip = |s: f32| Clip::new(s, seed);
    if what.endless {
        let mut c = clip(ROUND + SEAM);
        return Some(endless_sound(&mut c, name)).map(|loud| c.round(loud));
    }
    let (kind, surface) = name.split_once('/').unwrap_or((name, ""));
    Some(match kind {
        "step" => {
            // Heel, then the ball of the foot.
            let mut c = clip(0.34);
            knock(&mut c, 0.0, surface, 0.75);
            let (at, mut toe) = (c.r.range(0.05, 0.075), clip(0.34));
            toe.r = Random(c.r.0 ^ 0x1234_5678 | 1);
            knock(&mut toe, at, surface, 0.4);
            for (a, b) in c.data.iter_mut().zip(&toe.data) {
                *a = [a[0] + b[0] * 0.42, a[1] + b[1] * 0.42];
            }
            c.finish(0.62)
        }
        "land" => {
            let mut c = clip(0.6);
            knock(&mut c, 0.0, surface, 1.45);
            let at = c.r.range(0.022, 0.04);
            knock(&mut c, at, surface, 0.9);
            c.tone(0.0, 0.3, [74.0, 40.0], 0.6, Env(0.004, 15.0), 0.1);
            c.air(0.03, 0.3, [900.0, 400.0], 0.6, 0.6, Env(0.03, 16.0), 0.0);
            c.finish(0.85)
        }
        "hit" => {
            let mut c = clip(if surface == "metal" { 1.2 } else { 0.5 });
            knock(&mut c, 0.0, surface, 1.0);
            if surface == "metal" {
                let base = c.r.range(330.0, 420.0);
                c.ring(
                    0.0,
                    &METAL.map(|(k, a, f)| (base * k, a * 0.3, f * 5.0)),
                    0.7,
                );
            }
            c.finish(0.8)
        }
        "jump" => {
            let mut c = clip(0.3);
            let v = c.r.range(0.92, 1.1);
            c.air(
                0.0,
                0.26,
                [420.0 * v, 1500.0 * v],
                0.8,
                1.6,
                Env(0.05, 17.0),
                0.0,
            );
            c.tone(
                0.0,
                0.16,
                [130.0 * v, 250.0 * v],
                0.4,
                Env(0.01, 20.0),
                0.05,
            );
            c.grains(0.0, 0.05, 6, [1500.0, 3500.0], 0.4, 1.0, 0.2);
            c.finish(0.4)
        }
        "whoosh" => {
            let mut c = clip(0.5);
            let v = c.r.range(0.85, 1.2);
            c.air(
                0.0,
                0.24,
                [300.0 * v, 1900.0 * v],
                1.1,
                0.9,
                Env(0.16, 14.0),
                -0.3,
            );
            c.air(
                0.13,
                0.36,
                [1900.0 * v, 350.0 * v],
                1.1,
                0.9,
                Env(0.04, 12.0),
                0.3,
            );
            c.finish(0.6)
        }
        "punch" => {
            let mut c = clip(0.45);
            let v = c.r.range(0.92, 1.1);
            c.tone(0.0, 0.3, [210.0 * v, 46.0], 1.3, Env(0.0015, 17.0), 0.25);
            c.air(
                0.0,
                0.07,
                [1700.0 * v, 700.0],
                0.7,
                2.6,
                Env(0.0008, 55.0),
                0.0,
            );
            c.air(0.005, 0.2, [620.0, 260.0], 0.7, 1.4, Env(0.004, 24.0), 0.0);
            c.finish(0.92)
        }
        "break" => {
            let mut c = clip(1.1);
            c.air(
                0.0,
                0.12,
                [3200.0, 1800.0],
                0.6,
                1.3,
                Env(0.0008, 38.0),
                0.0,
            );
            c.tone(0.0, 0.16, [170.0, 70.0], 0.8, Env(0.001, 28.0), 0.2);
            for _ in 0..26 {
                let (at, hz) = (c.r.next().powf(1.7) * 0.7, c.r.range(1900.0, 7200.0));
                let (a, f) = (c.r.range(0.05, 0.28) * (1.0 - at), c.r.range(22.0, 60.0));
                c.ring(at, &[(hz, a, f), (hz * 1.47, a * 0.6, f * 1.3)], 1.0);
            }
            c.finish(0.85)
        }
        "splash" => {
            let mut c = clip(1.2);
            c.air(0.0, 0.5, [900.0, 2600.0], 0.5, 1.1, Env(0.012, 9.0), 0.0);
            c.tone(0.0, 0.2, [190.0, 62.0], 0.7, Env(0.004, 18.0), 0.0);
            for _ in 0..18 {
                let (at, hz) = (0.08 + c.r.next().powf(1.4) * 0.8, c.r.range(420.0, 1500.0));
                let amp = c.r.range(0.06, 0.25) * (1.1 - at);
                c.tone(at, 0.06, [hz, hz * 1.8], amp, Env(0.004, 46.0), 0.0);
            }
            c.finish(0.8)
        }
        "coin" => {
            let mut c = clip(0.9);
            c.note(0.0, 987.8, 0.7, 24.0);
            c.note(0.07, 1318.5, 1.0, 7.5);
            c.ring(0.07, &[(5274.0, 0.10, 14.0), (7902.0, 0.05, 20.0)], 1.0);
            c.echo(0.12, 1.0);
            c.finish(0.55)
        }
        "gem" => {
            let mut c = clip(1.7);
            for (i, hz) in [1046.5, 1318.5, 1568.0, 2093.0, 2637.0]
                .into_iter()
                .enumerate()
            {
                c.note(i as f32 * 0.062, hz, 0.75, 4.6);
            }
            c.echo(0.2, 1.4);
            c.finish(0.55)
        }
        "heal" => {
            let mut c = clip(1.5);
            for (i, hz) in [523.3, 659.3, 784.0, 1046.5].into_iter().enumerate() {
                c.tone(
                    i as f32 * 0.09,
                    0.9,
                    [hz, hz * 1.003],
                    0.5,
                    Env(0.05, 5.0),
                    0.12,
                );
            }
            c.air(0.0, 1.0, [1800.0, 5200.0], 1.4, 0.16, Env(0.4, 5.0), 0.0);
            c.echo(0.2, 1.5);
            c.finish(0.5)
        }
        "power_up" => {
            let mut c = clip(1.5);
            c.tone(0.0, 0.5, [170.0, 700.0], 0.4, Env(0.3, 9.0), 0.5);
            c.air(0.0, 0.55, [500.0, 4200.0], 1.3, 0.35, Env(0.4, 12.0), 0.0);
            for (i, hz) in [392.0, 523.3, 659.3, 784.0, 1046.5].into_iter().enumerate() {
                c.note(0.1 + i as f32 * 0.075, hz, 0.7, 5.5);
            }
            c.tone(0.4, 0.4, [98.0, 65.0], 0.7, Env(0.006, 9.0), 0.2);
            c.echo(0.18, 1.3);
            c.finish(0.65)
        }
        "checkpoint" => {
            let mut c = clip(1.8);
            for (i, hz) in [587.3, 880.0, 1174.7].into_iter().enumerate() {
                c.note(i as f32 * 0.12, hz, 0.8, 3.8);
                c.tone(
                    i as f32 * 0.12,
                    0.8,
                    [hz * 0.5, hz * 0.5],
                    0.22,
                    Env(0.03, 5.0),
                    0.1,
                );
            }
            c.echo(0.2, 1.5);
            c.finish(0.55)
        }
        "win" => {
            let mut c = clip(3.0);
            for (at, chord) in [
                (0.0, [523.3, 659.3, 784.0]),
                (0.18, [523.3, 659.3, 784.0]),
                (0.36, [587.3, 740.0, 880.0]),
                (0.62, [784.0, 987.8, 1174.7]),
            ] {
                let fade = if at > 0.6 { 2.0 } else { 9.0 };
                for hz in chord {
                    c.note(at, hz, 0.5, fade);
                    c.tone(at, 1.6, [hz * 0.5, hz * 0.5], 0.2, Env(0.02, fade), 0.35);
                }
                c.tone(at, 0.3, [110.0, 70.0], 0.6, Env(0.004, 14.0), 0.2);
            }
            c.echo(0.2, 1.8);
            c.finish(0.65)
        }
        "lose" => {
            let mut c = clip(2.3);
            for (i, hz) in [440.0, 392.0, 349.2, 261.6].into_iter().enumerate() {
                let fade = if i == 3 { 2.6 } else { 6.0 };
                c.tone(
                    i as f32 * 0.24,
                    1.4,
                    [hz, hz * 0.985],
                    0.6,
                    Env(0.02, fade),
                    0.3,
                );
                c.tone(
                    i as f32 * 0.24,
                    1.4,
                    [hz * 0.5, hz * 0.49],
                    0.4,
                    Env(0.02, fade),
                    0.2,
                );
            }
            c.echo(0.2, 1.8);
            c.finish(0.55)
        }
        "hurt" => {
            let mut c = clip(0.5);
            c.tone(0.0, 0.32, [330.0, 95.0], 0.9, Env(0.003, 12.0), 0.7);
            c.air(0.0, 0.14, [1300.0, 500.0], 0.7, 1.0, Env(0.002, 26.0), 0.0);
            c.tone(0.0, 0.2, [95.0, 48.0], 1.0, Env(0.003, 18.0), 0.0);
            c.finish(0.8)
        }
        "warning" => {
            let mut c = clip(0.7);
            for at in [0.0, 0.2] {
                c.tone(at, 0.16, [740.0, 740.0], 0.7, Env(0.008, 7.0), 0.5);
                c.tone(at, 0.16, [1108.7, 1108.7], 0.35, Env(0.008, 9.0), 0.2);
            }
            c.echo(0.12, 1.0);
            c.finish(0.5)
        }
        "click" => {
            let mut c = clip(0.09);
            c.ring(0.0, &[(1450.0, 0.7, 120.0), (2900.0, 0.4, 170.0)], 1.0);
            c.tone(0.0, 0.05, [420.0, 240.0], 0.7, Env(0.001, 80.0), 0.0);
            c.finish(0.42)
        }
        "hover" => {
            let mut c = clip(0.07);
            c.tone(0.0, 0.06, [1250.0, 1400.0], 0.6, Env(0.004, 75.0), 0.0);
            c.finish(0.17)
        }
        "confirm" => {
            let mut c = clip(0.7);
            c.note(0.0, 659.3, 0.7, 15.0);
            c.note(0.085, 987.8, 0.9, 8.5);
            c.echo(0.12, 1.0);
            c.finish(0.48)
        }
        "cancel" => {
            let mut c = clip(0.45);
            c.tone(0.0, 0.12, [330.0, 320.0], 0.7, Env(0.004, 20.0), 0.35);
            c.tone(0.1, 0.25, [233.1, 225.0], 0.8, Env(0.004, 15.0), 0.35);
            c.finish(0.48)
        }
        "message" => {
            let mut c = clip(0.8);
            c.note(0.0, 1174.7, 0.8, 9.0);
            c.note(0.11, 880.0, 0.7, 7.0);
            c.echo(0.15, 1.2);
            c.finish(0.42)
        }
        "tick" => {
            let mut c = clip(0.08);
            c.ring(
                0.0,
                &[
                    (2350.0, 0.8, 130.0),
                    (3900.0, 0.5, 190.0),
                    (820.0, 0.4, 90.0),
                ],
                1.0,
            );
            c.finish(0.4)
        }
        "switch" => {
            let mut c = clip(0.3);
            knock(&mut c, 0.0, "metal", 0.5);
            knock(&mut c, 0.075, "wood", 0.9);
            c.finish(0.65)
        }
        "unlock" => {
            let mut c = clip(0.7);
            for (at, w) in [(0.0, 0.45), (0.06, 0.4), (0.13, 0.5), (0.3, 1.0)] {
                knock(&mut c, at, "metal", w);
            }
            c.ring(0.3, &[(1480.0, 0.22, 16.0), (2230.0, 0.14, 20.0)], 1.0);
            c.finish(0.6)
        }
        "door" => {
            let mut c = clip(1.7);
            // A slow creak out of many small catches, then it shuts.
            let mut at = 0.03f32;
            while at < 1.0 {
                let bend = 1.0 + 0.35 * (at * 5.0).sin();
                c.ring(
                    at,
                    &[
                        (310.0 * bend, 0.3, 60.0),
                        (735.0 * bend, 0.22, 75.0),
                        (1290.0 * bend, 0.1, 90.0),
                    ],
                    0.5 + 0.4 * at,
                );
                at += c.r.range(0.010, 0.022) * (1.4 - 0.5 * at);
            }
            c.air(0.0, 1.05, [260.0, 420.0], 0.8, 0.35, Env(0.4, 3.0), 0.0);
            knock(&mut c, 1.08, "wood", 1.5);
            c.tone(1.08, 0.4, [85.0, 44.0], 1.3, Env(0.003, 11.0), 0.1);
            c.echo(0.15, 1.5);
            c.finish(0.75)
        }
        "spring" => {
            let mut c = clip(0.7);
            let mut phase = 0.0f32;
            c.write(0.0, 0.6, 0.0, |t| {
                let hz = 170.0
                    + 520.0 * (t * 2.6).min(1.0)
                    + 90.0 * (t * TAU * 21.0).sin() * (-t * 5.0).exp();
                phase = (phase + hz / RATE as f32).fract();
                ((phase * TAU).sin() + 0.35 * (phase * TAU * 2.0).sin()) * Env(0.006, 6.5).at(t)
            });
            c.tone(0.0, 0.12, [140.0, 70.0], 0.9, Env(0.002, 32.0), 0.1);
            c.air(0.02, 0.4, [500.0, 2600.0], 1.0, 0.35, Env(0.1, 10.0), 0.0);
            c.finish(0.62)
        }
        "teleport" => {
            let mut c = clip(1.4);
            c.air(0.0, 0.7, [400.0, 6500.0], 2.0, 0.7, Env(0.45, 11.0), -0.2);
            c.tone(0.0, 0.55, [180.0, 1450.0], 0.4, Env(0.4, 12.0), 0.3);
            c.tone(0.5, 0.5, [1200.0, 95.0], 0.6, Env(0.004, 9.0), 0.2);
            c.note(0.52, 1568.0, 0.4, 4.5);
            c.echo(0.25, 1.6);
            c.finish(0.62)
        }
        "engine_start" => {
            let mut c = clip(2.4);
            c.tone(0.0, 2.3, [38.0, 112.0], 0.9, Env(1.4, 2.6), 1.0);
            c.tone(0.0, 2.3, [38.4, 113.5], 0.6, Env(1.4, 2.6), 1.0);
            c.air(0.0, 2.2, [260.0, 2100.0], 1.2, 0.5, Env(1.5, 2.8), 0.0);
            knock(&mut c, 0.0, "metal", 1.0);
            c.finish(0.7)
        }
        "rumble" => {
            let mut c = clip(2.8);
            c.air(0.0, 2.7, [75.0, 48.0], 0.8, 1.3, Env(0.25, 1.5), -0.2);
            c.air(0.0, 2.7, [120.0, 60.0], 0.7, 1.0, Env(0.35, 1.6), 0.2);
            c.grains(0.1, 2.0, 60, [180.0, 900.0], 0.9, 1.6, 0.6);
            c.finish(0.85)
        }
        _ => return None,
    })
}

/// Sounds that go on. Returns how loud it should be on average.
fn endless_sound(c: &mut Clip, name: &str) -> f32 {
    let all = ROUND + SEAM;
    // Slow swells that fit the length exactly, so that they also match at the seam.
    let swell =
        |t: f32, turns: f32, shift: f32| 0.5 + 0.5 * (t / ROUND * turns * TAU + shift).sin();
    let hiss = |c: &mut Clip, hz: [f32; 2], q: f32, amp: f32, turns: f32, shift: f32| {
        for side in [-1.0f32, 1.0] {
            let (mut r, mut a, mut b) = (Random(c.r.0 | 1), Band::default(), Band::default());
            c.r.next();
            c.write(0.0, all, side * 0.85, |t| {
                let k = swell(t, turns, shift + side * 0.6);
                let x = a.pass(r.both(), hz[0] + (hz[1] - hz[0]) * k, q);
                b.pass(x, hz[0] + (hz[1] - hz[0]) * k, q) * amp * (0.45 + 0.55 * k)
            });
        }
    };
    let hum = |c: &mut Clip, turns: f32, amp: f32, wave: f32| {
        // Whole turns in the length keep it free of clicks.
        let hz = (turns * ROUND).round() / ROUND;
        c.write(0.0, all, 0.0, |t| {
            (t * hz * TAU).sin() * amp * (1.0 - wave + wave * swell(t, 2.0, turns))
        });
    };
    match name {
        "rain" => {
            hiss(c, [5200.0, 6000.0], 0.5, 0.5, 1.0, 0.0);
            hiss(c, [900.0, 1100.0], 0.5, 0.28, 2.0, 1.0);
            c.grains(0.0, all - 0.05, 2600, [1600.0, 7000.0], 1.0, 0.0, 0.95);
            0.10
        }
        "wind" => {
            hiss(c, [240.0, 620.0], 1.5, 1.0, 2.0, 0.0);
            hiss(c, [480.0, 1150.0], 3.0, 0.35, 3.0, 2.0);
            hiss(c, [90.0, 160.0], 0.8, 0.7, 1.0, 4.0);
            0.10
        }
        "air" => {
            hiss(c, [260.0, 420.0], 0.6, 1.0, 1.0, 0.0);
            hiss(c, [2400.0, 3400.0], 0.6, 0.10, 2.0, 2.0);
            0.035
        }
        "birds" => {
            hiss(c, [260.0, 420.0], 0.6, 0.25, 1.0, 0.0);
            hiss(c, [2400.0, 3400.0], 0.6, 0.04, 2.0, 2.0);
            for _ in 0..13 {
                let (at, base, pan) = (
                    c.r.next() * (all - 1.0),
                    c.r.range(2300.0, 4600.0),
                    c.r.both() * 0.8,
                );
                let (count, loud, bend) = (
                    2 + (c.r.next() * 5.0) as u32,
                    c.r.range(0.08, 0.3),
                    c.r.range(0.75, 1.35),
                );
                for i in 0..count {
                    let mut phase = 0.0f32;
                    c.write(at + i as f32 * 0.13, 0.09, pan, |t| {
                        let hz = base * bend.powf(t / 0.09) * (1.0 + 0.05 * (t * 190.0).sin());
                        phase = (phase + hz / RATE as f32).fract();
                        (phase * TAU).sin() * loud * (t / 0.09 * std::f32::consts::PI).sin()
                    });
                }
            }
            0.045
        }
        "night" => {
            hiss(c, [200.0, 330.0], 0.7, 0.35, 1.0, 0.0);
            for (hz, rate, pan, amp) in [
                (4150.0, 3.0, -0.6, 0.16),
                (4480.0, 2.0, 0.7, 0.13),
                (3720.0, 4.0, 0.1, 0.07),
            ] {
                c.write(0.0, all, pan, |t| {
                    let song = (t * (rate * ROUND).round() / ROUND).fract();
                    let chirp = if song < 0.42 {
                        (song / 0.42 * 3.0 * std::f32::consts::PI).sin().powi(2)
                    } else {
                        0.0
                    };
                    (t * (hz * ROUND).round() / ROUND * TAU).sin() * chirp * amp
                });
            }
            0.045
        }
        "city" => {
            hiss(c, [110.0, 190.0], 0.7, 1.0, 1.0, 0.0);
            hiss(c, [420.0, 700.0], 0.7, 0.35, 2.0, 1.5);
            hiss(c, [1500.0, 2300.0], 0.8, 0.07, 3.0, 3.0);
            hum(c, 60.0, 0.05, 0.3);
            hum(c, 120.0, 0.03, 0.4);
            0.06
        }
        "cave" => {
            hiss(c, [90.0, 170.0], 1.2, 0.5, 1.0, 0.0);
            hum(c, 55.0, 0.04, 0.8);
            for _ in 0..12 {
                let (at, hz) = (c.r.next() * (all - 0.5), c.r.range(900.0, 1900.0));
                let amp = c.r.range(0.1, 0.35);
                c.tone(at, 0.09, [hz, hz * 1.35], amp, Env(0.003, 45.0), 0.0);
            }
            c.echo(0.5, 5.5);
            0.045
        }
        "machine" => {
            for (hz, amp) in [
                (50.0, 0.4),
                (50.4, 0.3),
                (100.0, 0.22),
                (150.3, 0.12),
                (200.0, 0.07),
                (301.0, 0.03),
            ] {
                hum(c, hz, amp, 0.25);
            }
            hiss(c, [380.0, 520.0], 0.9, 0.25, 2.0, 0.0);
            0.07
        }
        "fire" => {
            hiss(c, [130.0, 260.0], 0.7, 0.9, 5.0, 0.0);
            hiss(c, [700.0, 1200.0], 0.7, 0.22, 7.0, 1.0);
            c.grains(0.0, all - 0.05, 170, [1100.0, 4800.0], 3.4, 0.0, 0.5);
            0.07
        }
        _ => {
            hiss(c, [700.0, 1100.0], 0.7, 0.5, 3.0, 0.0);
            hiss(c, [2100.0, 3000.0], 0.7, 0.22, 4.0, 1.0);
            for _ in 0..240 {
                let (at, hz, amp) = (
                    c.r.next() * (all - 0.2),
                    c.r.range(380.0, 1300.0),
                    c.r.range(0.03, 0.16),
                );
                c.tone(at, 0.07, [hz, hz * 1.5], amp, Env(0.01, 40.0), 0.0);
            }
            0.07
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_clean() {
        for s in SOUNDS {
            for v in 0..s.versions.min(2) {
                let d = make(s.name, v).unwrap_or_else(|| panic!("{} can't be made", s.name));
                let top = d.iter().flatten().fold(0.0f32, |a, v| {
                    if v.is_finite() {
                        a.max(v.abs())
                    } else {
                        f32::INFINITY
                    }
                });
                assert!((0.02..1.0).contains(&top), "{} reaches {top}", s.name);
                let middle = d.iter().flatten().sum::<f32>() / (2 * d.len()) as f32;
                assert!(middle.abs() < 0.03, "{} is off centre by {middle}", s.name);
                let (first, last) = (d[0], d[d.len() - 1]);
                let jump = if s.endless {
                    (first[0] - last[0]).abs()
                } else {
                    first[0].abs().max(last[0].abs())
                };
                assert!(jump < 0.12, "{} clicks: {jump}", s.name);
            }
        }
    }

    #[test]
    fn versions_differ_and_names_are_unique() {
        assert_ne!(make("step/stone", 0), make("step/stone", 1));
        assert_eq!(make("step/stone", 2), make("step/stone", 2));
        let names: std::collections::HashSet<_> = SOUNDS.iter().map(|s| s.name).collect();
        assert_eq!(names.len(), SOUNDS.len());
    }

    /// Everything one after the other as a WAV file, to listen to: `RAILSHOT_REEL=file.wav cargo test reel`.
    #[test]
    fn reel() {
        let Ok(path) = std::env::var("RAILSHOT_REEL") else {
            return;
        };
        let mut all: Vec<[f32; 2]> = vec![];
        for s in SOUNDS {
            for v in 0..s.versions.min(3) {
                let mut d = make(s.name, v).unwrap();
                if s.endless {
                    d.truncate(4 * RATE as usize);
                }
                println!(
                    "{:7.2} s  {:<14} rms {:.3}",
                    all.len() as f32 / RATE as f32,
                    s.name,
                    (d.iter().flatten().map(|v| v * v).sum::<f32>() / (2 * d.len()) as f32).sqrt()
                );
                all.extend(d);
                all.extend(vec![
                    [0.0; 2];
                    RATE as usize / if s.versions > 1 { 7 } else { 3 }
                ]);
            }
        }
        let bytes: Vec<u8> = all
            .iter()
            .flatten()
            .flat_map(|v| ((v * 32000.0) as i16).to_le_bytes())
            .collect();
        let mut f = vec![];
        f.extend(b"RIFF");
        f.extend((36 + bytes.len() as u32).to_le_bytes());
        f.extend(b"WAVEfmt ");
        f.extend(16u32.to_le_bytes());
        f.extend([1, 0, 2, 0]);
        f.extend(RATE.to_le_bytes());
        f.extend((RATE * 4).to_le_bytes());
        f.extend([4, 0, 16, 0]);
        f.extend(b"data");
        f.extend((bytes.len() as u32).to_le_bytes());
        f.extend(bytes);
        std::fs::write(path, f).unwrap();
    }
}
