//! The small parts that instruments, effects and measurements are made of.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

pub const RATE: f32 = crate::sound::RATE as f32;
/// Sound is worked out in blocks of this many samples. Knobs that move by themselves are read once for each.
pub const BLOCK: usize = 32;

/// Left and right.
pub type Pair = [f32; 2];

pub fn from_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
pub fn to_db(v: f32) -> f32 {
    20.0 * v.max(1e-7).log10()
}
pub fn hertz(pitch: f32) -> f32 {
    440.0 * 2f32.powf((pitch - 69.0) / 12.0)
}
pub fn semitones(n: f32) -> f32 {
    2f32.powf(n / 12.0)
}
/// How much of the way to go in each sample to be two thirds there after this time.
pub fn toward(seconds: f32) -> f32 {
    1.0 - (-1.0 / (seconds * RATE).max(1.0)).exp()
}
/// Strength on both sides for a place from -1 (left) to 1 (right), equally loud everywhere.
pub fn sides(pan: f32) -> Pair {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    [
        a.cos() * std::f32::consts::SQRT_2,
        a.sin() * std::f32::consts::SQRT_2,
    ]
}

#[derive(Clone, Copy)]
pub struct Random(u32);

impl Random {
    pub fn new(seed: u32) -> Self {
        let mut h = seed.wrapping_add(0x9E37_79B9);
        h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
        Self((h ^ (h >> 16)) | 1)
    }
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
    pub fn both(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// How a filter is set. Working this out costs more than using it, so it is done once for each block.
#[derive(Clone, Copy, Default)]
pub struct Tuned {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Tuned {
    pub fn new(hz: f32, q: f32) -> Self {
        let g = (PI * (hz / RATE).clamp(0.0002, 0.47)).tan();
        let k = 1.0 / q.max(0.05);
        let a1 = 1.0 / (1.0 + g * (g + k));
        Self {
            a1,
            a2: g * a1,
            a3: g * g * a1,
            k,
        }
    }
}

/// A filter that stays stable while it is moved. It gives what lies below, around and above its pitch.
#[derive(Clone, Copy, Default)]
pub struct Svf {
    a: f32,
    b: f32,
}

impl Svf {
    #[inline]
    pub fn run(&mut self, x: f32, t: &Tuned) -> [f32; 3] {
        let v3 = x - self.b;
        let v1 = t.a1 * self.a + t.a2 * v3;
        let v2 = self.b + t.a2 * self.a + t.a3 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        [v2, v1 * t.k, x - t.k * v1 - v2]
    }
    #[inline]
    pub fn low(&mut self, x: f32, t: &Tuned) -> f32 {
        self.run(x, t)[0]
    }
    /// What lies around the pitch, never louder than it came in.
    #[inline]
    pub fn band(&mut self, x: f32, t: &Tuned) -> f32 {
        self.run(x, t)[1]
    }
    #[inline]
    pub fn high(&mut self, x: f32, t: &Tuned) -> f32 {
        self.run(x, t)[2]
    }
}

/// The gentlest filter: takes away what is above.
#[derive(Clone, Copy, Default)]
pub struct Soft(pub f32);

impl Soft {
    #[inline]
    pub fn low(&mut self, x: f32, k: f32) -> f32 {
        self.0 += (x - self.0) * k;
        self.0
    }
    pub fn tuned(hz: f32) -> f32 {
        1.0 - (-TAU * hz / RATE).exp()
    }
}

/// The usual filter for tone controls.
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn set(&mut self, b: [f32; 3], a: [f32; 3]) {
        self.b = b.map(|v| v / a[0]);
        self.a = [a[1] / a[0], a[2] / a[0]];
    }
    /// Raises or lowers everything below (or above) a pitch.
    pub fn shelf(&mut self, hz: f32, db: f32, high: bool) {
        let a = 10f32.powf(db / 40.0);
        let (s, c) = (TAU * (hz / RATE).min(0.49)).sin_cos();
        let q = s * std::f32::consts::FRAC_1_SQRT_2 * 2.0 * a.sqrt();
        let c = if high { -c } else { c };
        let sign = if high { -1.0 } else { 1.0 };
        self.set(
            [
                a * ((a + 1.0) - (a - 1.0) * c + q),
                sign * 2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                a * ((a + 1.0) - (a - 1.0) * c - q),
            ],
            [
                (a + 1.0) + (a - 1.0) * c + q,
                sign * -2.0 * ((a - 1.0) + (a + 1.0) * c),
                (a + 1.0) + (a - 1.0) * c - q,
            ],
        );
    }
    /// Raises or lowers what lies around a pitch.
    pub fn bell(&mut self, hz: f32, db: f32, q: f32) {
        let a = 10f32.powf(db / 40.0);
        let (s, c) = (TAU * (hz / RATE).min(0.49)).sin_cos();
        let al = s / (2.0 * q);
        self.set(
            [1.0 + al * a, -2.0 * c, 1.0 - al * a],
            [1.0 + al / a, -2.0 * c, 1.0 - al / a],
        );
    }
    /// Takes away everything below a pitch.
    pub fn cut(&mut self, hz: f32, q: f32) {
        let (s, c) = (TAU * (hz / RATE).min(0.49)).sin_cos();
        let al = s / (2.0 * q);
        self.set(
            [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
            [1.0 + al, -2.0 * c, 1.0 - al],
        );
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

const TABLE: usize = 2048;
const TABLES: usize = 11;

/// Waves drawn with only as many overtones as fit below what can be heard, one for each octave.
/// Drawing the plain shape instead would add false tones, the harsh sound of cheap synthesizers.
pub struct Waves {
    saw: Vec<Vec<f32>>,
    triangle: Vec<Vec<f32>>,
}

pub fn waves() -> &'static Waves {
    static WAVES: OnceLock<Waves> = OnceLock::new();
    WAVES.get_or_init(|| {
        let sine: Vec<f32> = (0..TABLE)
            .map(|i| (i as f32 / TABLE as f32 * TAU).sin())
            .collect();
        let draw = |f: &dyn Fn(usize) -> f32| -> Vec<Vec<f32>> {
            (0..TABLES)
                .map(|level| {
                    let top = (TABLE / 2) >> level;
                    let mut t = vec![0.0; TABLE + 1];
                    for h in (1..=top).filter(|h| f(*h) != 0.0) {
                        // Fading out the highest overtones avoids ripples.
                        let k = f(h) * (1.0 - 0.6 * (h as f32 / (top + 1) as f32).powi(3));
                        for (i, v) in t.iter_mut().enumerate().take(TABLE) {
                            *v += k * sine[(i * h) % TABLE];
                        }
                    }
                    t[TABLE] = t[0];
                    t
                })
                .collect()
        };
        Waves {
            saw: draw(&|h| 2.0 / PI / h as f32),
            triangle: draw(&|h| {
                if h % 2 == 0 {
                    0.0
                } else {
                    8.0 / (PI * PI) / (h * h) as f32 * if h % 4 == 1 { 1.0 } else { -1.0 }
                }
            }),
        }
    })
}

#[inline]
fn read(t: &[f32], phase: f32) -> f32 {
    let x = phase * TABLE as f32;
    let i = (x as usize).min(TABLE - 1);
    let k = x - i as f32;
    t[i] + (t[i + 1] - t[i]) * k
}

impl Waves {
    /// Which table suits a tone that moves on by `step` turns in each sample.
    pub fn level(step: f32) -> usize {
        // Overtones up to 28 kHz are fine: what folds back stays above 20 kHz.
        let x = (TABLE / 2) as f32 * step * RATE / 28_000.0;
        (x.max(1.0).log2().ceil() as usize).min(TABLES - 1)
    }
    #[inline]
    pub fn saw(&self, level: usize, phase: f32) -> f32 {
        read(&self.saw[level], phase)
    }
    #[inline]
    pub fn triangle(&self, level: usize, phase: f32) -> f32 {
        read(&self.triangle[level], phase)
    }
    /// `width` is how long the high part lasts. A half gives a square wave.
    #[inline]
    pub fn pulse(&self, level: usize, phase: f32, width: f32) -> f32 {
        read(&self.saw[level], phase) - read(&self.saw[level], (phase + width).fract())
    }
}

/// How a sound swells, settles and dies away.
#[derive(Clone, Copy)]
pub struct Adsr {
    up: f32,
    settle: f32,
    hold: f32,
    away: f32,
    state: u8,
    pub now: f32,
}

impl Adsr {
    pub fn new(attack: f32, decay: f32, sustain: f32, release: f32) -> Self {
        Self {
            up: 1.0 / (attack.max(0.0004) * RATE),
            settle: toward(decay.max(0.002) / 3.0),
            hold: sustain,
            away: toward(release.max(0.003) / 4.5),
            state: 0,
            now: 0.0,
        }
    }
    #[inline]
    pub fn next(&mut self) -> f32 {
        match self.state {
            0 => {
                self.now += self.up;
                if self.now >= 1.0 {
                    self.now = 1.0;
                    self.state = 1;
                }
            }
            1 => self.now += (self.hold - self.now) * self.settle,
            _ => self.now -= self.now * self.away,
        }
        self.now
    }
    pub fn let_go(&mut self) {
        self.state = 2;
    }
    pub fn silent(&self) -> bool {
        self.state > 0 && self.now < 0.0003 && (self.state == 2 || self.hold < 0.0003)
    }
}

/// Many ringing tones at once, as a struck thing has them.
#[derive(Default)]
pub struct Bank {
    re: Vec<f32>,
    im: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Bank {
    /// `fade` is the time in seconds until a tone is a thousand times weaker.
    pub fn add(&mut self, hz: f32, strong: f32, fade: f32, pan: f32, phase: f32) {
        if hz >= 20_000.0 || hz < 8.0 || strong.abs() < 1e-6 {
            return;
        }
        let keep = (-6.91 / (fade.max(0.001) * RATE)).exp();
        let (s, c) = (TAU * hz / RATE).sin_cos();
        let (ps, pc) = phase.sin_cos();
        let [l, r] = sides(pan);
        self.re.push(strong * pc);
        self.im.push(strong * ps);
        self.cos.push(c * keep);
        self.sin.push(s * keep);
        self.left.push(l);
        self.right.push(r);
    }
    #[inline]
    pub fn next(&mut self) -> Pair {
        let n = self.re.len();
        let (re, im) = (&mut self.re[..n], &mut self.im[..n]);
        let (cos, sin) = (&self.cos[..n], &self.sin[..n]);
        let (left, right) = (&self.left[..n], &self.right[..n]);
        let mut sums = [[0f32; 8]; 2];
        for i in 0..n {
            let (a, b) = (re[i], im[i]);
            let y = a * sin[i] + b * cos[i];
            re[i] = a * cos[i] - b * sin[i];
            im[i] = y;
            sums[0][i & 7] += y * left[i];
            sums[1][i & 7] += y * right[i];
        }
        [sums[0].iter().sum(), sums[1].iter().sum()]
    }
    /// Turn all tones to another pitch from now on.
    pub fn bend(&mut self, by: f32) {
        for (c, s) in self.cos.iter_mut().zip(&mut self.sin) {
            let keep = (*c * *c + *s * *s).sqrt();
            let a = (s.atan2(*c) * by).min(3.0);
            (*c, *s) = (keep * a.cos(), keep * a.sin());
        }
    }
}

/// Remembers the last moments of a sound.
#[derive(Clone)]
pub struct Tape {
    data: Vec<f32>,
    at: usize,
}

impl Tape {
    pub fn new(seconds: f32) -> Self {
        let n = ((seconds * RATE) as usize + 8).next_power_of_two();
        Self {
            data: vec![0.0; n],
            at: 0,
        }
    }
    #[inline]
    pub fn write(&mut self, x: f32) {
        self.at = (self.at + 1) & (self.data.len() - 1);
        self.data[self.at] = x;
    }
    #[inline]
    pub fn whole(&self, ago: usize) -> f32 {
        self.data[self.at.wrapping_sub(ago) & (self.data.len() - 1)]
    }
    /// The sound some samples ago, which may lie between two of them. At least 2.
    #[inline]
    pub fn read(&self, ago: f32) -> f32 {
        let ago = ago.clamp(2.0, (self.data.len() - 4) as f32);
        let i = ago as usize;
        let t = ago - i as f32;
        let (a, b, c, d) = (
            self.whole(i - 1),
            self.whole(i),
            self.whole(i + 1),
            self.whole(i + 2),
        );
        let (p, q) = (0.5 * (c - a), 0.5 * (d - b));
        ((2.0 * (b - c) + p + q) * t + (-3.0 * b + 3.0 * c - 2.0 * p - q)) * t * t + p * t + b
    }
}

/// Rounds off what is too strong, as tubes and tape do, without the false tones that simple rounding adds.
#[derive(Clone, Copy, Default)]
pub struct Round {
    x: f32,
    f: f32,
}

impl Round {
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        // The logarithm of cosh, in a form that never gets too large.
        let a = x.abs();
        let f = a + (-2.0 * a).exp().ln_1p() - std::f32::consts::LN_2;
        let d = x - self.x;
        let y = if d.abs() > 1e-2 {
            (f - self.f) / d
        } else {
            (0.5 * (x + self.x)).tanh()
        };
        (self.x, self.f) = (x, f);
        y
    }
}

/// Takes away a constant shift, which wastes loudness and clicks.
#[derive(Clone, Copy, Default)]
pub struct Centre {
    x: f32,
    y: f32,
}

impl Centre {
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        self.y = x - self.x + 0.9985 * self.y;
        self.x = x;
        self.y
    }
}

/// Strength of each pitch in a piece of sound. The length must be a power of two.
pub fn spectrum(data: &[f32]) -> Vec<f32> {
    let n = data.len();
    let bits = n.trailing_zeros();
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    for (i, v) in data.iter().enumerate() {
        let hann = 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos();
        re[i.reverse_bits() >> (usize::BITS - bits)] = v * hann;
    }
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        let turns: Vec<(f32, f32)> = (0..half)
            .map(|k| (-TAU * k as f32 / size as f32).sin_cos())
            .collect();
        for start in (0..n).step_by(size) {
            for (k, (s, c)) in turns.iter().enumerate() {
                let (a, b) = (start + k, start + k + half);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        size *= 2;
    }
    (0..n / 2)
        .map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt() * 4.0 / n as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| (TAU * hz * i as f32 / RATE).sin()).collect()
    }

    #[test]
    fn a_spectrum_shows_the_right_pitch_and_strength() {
        let s = spectrum(&tone(3000.0, 4096));
        let top = (0..s.len()).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
        assert_eq!(top, 256);
        assert!((s[top] - 1.0).abs() < 0.02, "{}", s[top]);
    }

    #[test]
    fn high_saw_waves_have_no_false_tones() {
        let step = 3000.0 / RATE;
        let (w, level) = (waves(), Waves::level(step));
        let data: Vec<f32> = (0..8192)
            .map(|i| w.saw(level, (i as f32 * step).fract()))
            .collect();
        let s = spectrum(&data);
        for (i, v) in s
            .iter()
            .enumerate()
            .take((19_000.0 / RATE * 8192.0) as usize)
            .skip(8)
        {
            if i % 512 > 6 && i % 512 < 506 {
                assert!(
                    to_db(*v) < -60.0,
                    "{} Hz: {} dB",
                    i as f32 * RATE / 8192.0,
                    to_db(*v)
                );
            }
        }
        assert!(s[512] > 0.55 && s[1024] > 0.25);
    }

    #[test]
    fn filters_take_away_the_right_side() {
        let level = |hz: f32, f: &mut dyn FnMut(f32) -> f32| {
            let out: Vec<f32> = tone(hz, 9600).into_iter().map(f).collect();
            to_db(out[4800..].iter().fold(0.0f32, |a, v| a.max(v.abs())))
        };
        let t = Tuned::new(1000.0, 0.707);
        let mut s = Svf::default();
        assert!(level(100.0, &mut |x| s.low(x, &t)).abs() < 0.2);
        let mut s = Svf::default();
        assert!(level(8000.0, &mut |x| s.low(x, &t)) < -30.0);
        let mut b = Biquad::default();
        b.shelf(300.0, 6.0, false);
        assert!((level(40.0, &mut |x| b.run(x)) - 6.0).abs() < 0.4);
        let mut b = Biquad::default();
        b.shelf(3000.0, -6.0, true);
        assert!((level(15000.0, &mut |x| b.run(x)) + 6.0).abs() < 0.4);
        assert!(level(100.0, &mut |x| b.run(x)).abs() < 0.3);
        let mut b = Biquad::default();
        b.bell(1000.0, -9.0, 1.0);
        assert!((level(1000.0, &mut |x| b.run(x)) + 9.0).abs() < 0.3);
        let mut b = Biquad::default();
        b.cut(200.0, 0.7);
        assert!(level(40.0, &mut |x| b.run(x)) < -25.0);
    }
}
