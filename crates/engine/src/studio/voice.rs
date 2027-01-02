//! One note on an instrument, from its first moment until it can't be heard any more.

use super::drums;
use super::dsp::{
    Adsr, BLOCK, Bank, Biquad, Pair, RATE, Random, Round, Soft, Svf, Tape, Tuned, Waves, hertz,
    semitones, sides, waves,
};
use super::patch::{Filter, Kind, Material, Patch, Wave};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

const MOST: usize = 9;

/// Settings that change while a track plays, in place of those of the instrument.
#[derive(Clone, Copy, Default)]
pub struct Moved {
    pub cutoff: Option<f32>,
    pub resonance: Option<f32>,
    /// Semitones on top.
    pub pitch: f32,
}

/// What a note is started with.
#[derive(Clone, Copy)]
pub struct Start {
    pub pitch: u8,
    pub strong: f32,
    /// Samples until it is let go. Nothing means until someone does it.
    pub long: Option<usize>,
    pub seed: u32,
    /// The pitch to slide from.
    pub from: Option<u8>,
}

pub struct Voice {
    patch: Arc<Patch>,
    pub pitch: u8,
    /// The note as a number of semitones, with the tuning of the instrument.
    note: f32,
    strong: f32,
    age: usize,
    left: Option<usize>,
    released: bool,
    amp: Adsr,
    shape: Adsr,
    slide: f32,
    source: Source,
    filters: [[Svf; 2]; 2],
    round: [Round; 2],
    r: Random,
    wander: f32,
    wander_to: f32,
    tremble: f32,
    vibrato: f32,
    wobble: f32,
    gain: f32,
    /// The gain at the end of the last block, so that it never jumps.
    last: f32,
    /// Already played in this block.
    pub done: bool,
}

enum Source {
    Waves(Box<Group>),
    Plucked(Box<Plucked>),
    Rings(Box<Rings>),
    Grains(Box<Grains>),
    Clip {
        data: Arc<Vec<Pair>>,
        at: f64,
        step: f64,
    },
    Nothing,
}

impl Voice {
    /// `sample` is only needed for instruments that play a file.
    pub fn new(patch: &Arc<Patch>, s: Start, sample: Option<&Arc<Vec<Pair>>>) -> Self {
        let p = &**patch;
        let mut r = Random::new(s.seed);
        let note = s.pitch as f32 + p.tune;
        let hz = hertz(note);
        // Loudness follows strength a little more than evenly, as with real instruments.
        let gain = 1.0 - p.touch + p.touch * s.strong.powf(1.6);
        let v = 1.0 - p.touch + p.touch * s.strong;
        let source = match p.kind {
            Kind::Synth | Kind::Ensemble | Kind::Choir => {
                Source::Waves(Box::new(Group::new(p, note, v, &mut r)))
            }
            Kind::Plucked => Source::Plucked(Box::new(Plucked::new(p, hz, v, &mut r))),
            Kind::Struck => Source::Rings(Box::new(Rings::struck(p, note, v, &mut r))),
            Kind::Piano => Source::Rings(Box::new(Rings::piano(p, note, v, &mut r))),
            Kind::Grains => Source::Grains(Box::new(Grains::new(p, hz, &mut r))),
            Kind::Drums => Source::Clip {
                data: drums::hit(p.kit, s.pitch, s.strong, s.seed),
                at: 0.0,
                step: semitones(p.tune) as f64,
            },
            Kind::Sample => sample.map_or(Source::Nothing, |data| Source::Clip {
                data: data.clone(),
                at: p.start as f64 * data.len() as f64,
                step: semitones(note - p.root) as f64,
            }),
        };
        let release = if p.kind == Kind::Drums {
            8.0
        } else {
            p.release
        };
        // Strings and singers don't all start in the same way when they are played softly.
        let attack = p.attack
            * if matches!(p.kind, Kind::Ensemble | Kind::Choir) {
                1.6 - 0.8 * v
            } else {
                1.0
            };
        Self {
            patch: patch.clone(),
            pitch: s.pitch,
            note,
            strong: v,
            age: 0,
            left: s.long,
            released: false,
            amp: Adsr::new(attack, p.decay, p.sustain, release),
            shape: Adsr::new(p.filter_attack, p.filter_decay, 0.0, 0.05),
            slide: s
                .from
                .filter(|_| p.glide > 0.0)
                .map_or(0.0, |f| f as f32 - s.pitch as f32),
            source,
            filters: Default::default(),
            round: Default::default(),
            wander: r.both(),
            wander_to: r.both(),
            tremble: 0.0,
            vibrato: r.next() * 0.3,
            wobble: r.next(),
            r,
            gain,
            last: 0.0,
            done: false,
        }
    }

    pub fn fresh(&self) -> bool {
        self.age == 0
    }
    pub fn let_go(&mut self) {
        if !self.released {
            self.released = true;
            self.left = Some(0);
            self.amp.let_go();
        }
    }
    /// Move a held note to another pitch, for leads and basses that slide.
    pub fn slide_to(&mut self, s: Start) {
        self.slide += self.pitch as f32 - s.pitch as f32;
        self.note += s.pitch as f32 - self.pitch as f32;
        self.pitch = s.pitch;
        self.left = s.long;
    }
    pub fn held(&self) -> bool {
        !self.released
    }
    pub fn finished(&self) -> bool {
        let over = match &self.source {
            Source::Clip { data, at, .. } => *at >= data.len() as f64,
            Source::Nothing => true,
            _ => false,
        };
        over || self.amp.silent()
    }

    /// Add the next moment of this note to `out`, which has at most BLOCK samples.
    pub fn play(&mut self, out: &mut [Pair], moved: &Moved) {
        let n = out.len();
        if n == 0 {
            return;
        }
        if let Some(left) = &mut self.left
            && !self.released
        {
            if *left < n {
                self.let_go();
            } else {
                *left -= n;
            }
        }
        let p = self.patch.clone();
        let t = self.age as f32 / RATE;
        self.age += n;
        let dt = n as f32 / RATE;

        // Pitch.
        let mut semis = moved.pitch;
        if p.bend != 0.0 {
            let end = (-5.0f32).exp();
            let k = (((-5.0 * t / p.bend_time).exp() - end) / (1.0 - end)).max(0.0);
            semis += p.bend * k;
        }
        if self.slide != 0.0 {
            semis += self.slide;
            self.slide *= (-dt * 4.0 / p.glide.max(0.001)).exp();
            if self.slide.abs() < 0.003 {
                self.slide = 0.0;
            }
        }
        // Groups move each of their players by themselves.
        let group = matches!(p.kind, Kind::Ensemble | Kind::Choir);
        let comes = ((t - p.vibrato_after) / 0.4).clamp(0.0, 1.0);
        self.vibrato = (self.vibrato + dt * p.vibrato_rate).fract();
        if p.vibrato > 0.0 && !group {
            semis += p.vibrato / 100.0 * comes * (self.vibrato * TAU).sin();
        }
        if p.drift > 0.0 {
            if self.r.next() < dt * 2.0 {
                self.wander_to = self.r.both();
            }
            self.wander += (self.wander_to - self.wander) * (dt * 1.5).min(1.0);
            semis += self.wander * p.drift * 0.12;
        }

        let mut buf = [[0f32; 2]; BLOCK];
        let buf = &mut buf[..n];
        match &mut self.source {
            Source::Waves(g) => g.play(buf, &p, self.note + semis, t, comes, dt),
            Source::Plucked(s) => s.play(buf, semitones(semis)),
            Source::Rings(s) => s.play(buf, semis),
            Source::Grains(g) => g.play(buf, &p, semitones(semis)),
            Source::Clip { data, at, step } => {
                let step = *step * semitones(semis) as f64;
                for o in buf.iter_mut() {
                    let i = *at as usize;
                    let k = (*at - i as f64) as f32;
                    let get = |i: usize| data.get(i).copied().unwrap_or_default();
                    let (a, b, c, d) = (get(i.saturating_sub(1)), get(i), get(i + 1), get(i + 2));
                    for s in 0..2 {
                        let (x, y) = (0.5 * (c[s] - a[s]), 0.5 * (d[s] - b[s]));
                        o[s] = ((2.0 * (b[s] - c[s]) + x + y) * k
                            + (-3.0 * b[s] + 3.0 * c[s] - 2.0 * x - y))
                            * k
                            * k
                            + x * k
                            + b[s];
                    }
                    *at += step;
                }
            }
            Source::Nothing => {}
        }

        if p.drive > 0.0 {
            let push = 1.0 + p.drive * p.drive * 24.0;
            let back = 1.0 / push.powf(0.72);
            for o in buf.iter_mut() {
                for (v, r) in o.iter_mut().zip(&mut self.round) {
                    *v = r.run(*v * push) * back;
                }
            }
        }

        let mut env = 0.0;
        for _ in 0..n {
            env = self.shape.next();
        }
        let base = moved.cutoff.unwrap_or(p.cutoff);
        let open = p.filter == Filter::Off
            || (p.filter != Filter::High
                && base >= 19_999.0
                && p.filter_env >= 0.0
                && p.wobble == 0.0);
        if !open {
            self.wobble = (self.wobble + dt * p.wobble_rate).fract();
            let up = p.filter_env * env
                + p.wobble * (self.wobble * TAU).sin()
                + p.follow * (self.note - 60.0) / 12.0
                + (self.strong - 0.75) * p.touch * 2.2;
            let hz = (base * 2f32.powf(up)).clamp(16.0, 21_000.0);
            let q = 0.6 * 2f32.powf(moved.resonance.unwrap_or(p.resonance) * 5.4);
            // A sharp peak must not also be a loud one.
            let calm = 1.0 / (1.0 + (q - 0.7).max(0.0) * 0.12);
            let (soft, sharp) = (Tuned::new(hz, 0.6), Tuned::new(hz, q));
            for o in buf.iter_mut() {
                for (v, f) in o.iter_mut().zip(&mut self.filters) {
                    *v = calm
                        * match p.filter {
                            Filter::Low => {
                                let y = f[0].low(*v, &soft);
                                f[1].low(y, &sharp)
                            }
                            Filter::Gentle => f[0].low(*v, &sharp),
                            Filter::Band => f[0].band(*v, &sharp) * 1.4,
                            Filter::High => {
                                let y = f[0].high(*v, &soft);
                                f[1].high(y, &sharp)
                            }
                            Filter::Off => *v,
                        };
                }
            }
        }

        let mut gain = self.gain;
        if p.tremble > 0.0 {
            self.tremble = (self.tremble + dt * p.tremble_rate).fract();
            gain *= 1.0 - p.tremble * (0.5 - 0.5 * (self.tremble * TAU).cos());
        }
        if self.age == n {
            self.last = gain;
        }
        let step = (gain - self.last) / n as f32;
        for (o, b) in out.iter_mut().zip(buf.iter()) {
            self.last += step;
            let g = self.amp.next() * self.last;
            o[0] += b[0] * g;
            o[1] += b[1] * g;
        }
    }
}

/// Waves, with several players that are never quite together.
struct Group {
    count: usize,
    phase: [f32; MOST],
    second: [f32; MOST],
    /// In semitones.
    apart: [f32; MOST],
    place: [Pair; MOST],
    beat: [f32; MOST],
    beat_rate: [f32; MOST],
    late: [f32; MOST],
    step: [f32; MOST],
    sub: f32,
    shake: f32,
    strong: f32,
    gain: f32,
    r: Random,
    body: Option<Box<Body>>,
    air: [Svf; 2],
}

/// What a wooden body or a throat does to the sound.
struct Body {
    bells: [[Biquad; 5]; 2],
    /// A choir's vowel: five resonances for each side.
    vowel: [[Svf; 5]; 2],
    tilt: [Soft; 2],
    tilt_by: f32,
}

/// The resonances of a throat for ah, eh, ee, oh and oo: hertz, strength in decibels, width in hertz.
const VOWELS: [[(f32, f32, f32); 5]; 5] = [
    [
        (730.0, 0.0, 90.0),
        (1090.0, -5.0, 110.0),
        (2650.0, -22.0, 170.0),
        (3300.0, -24.0, 200.0),
        (4600.0, -36.0, 300.0),
    ],
    [
        (500.0, 0.0, 80.0),
        (1850.0, -13.0, 120.0),
        (2550.0, -18.0, 170.0),
        (3400.0, -24.0, 200.0),
        (4600.0, -36.0, 300.0),
    ],
    [
        (290.0, 0.0, 60.0),
        (2250.0, -17.0, 120.0),
        (3000.0, -20.0, 170.0),
        (3600.0, -24.0, 200.0),
        (4700.0, -38.0, 300.0),
    ],
    [
        (480.0, 0.0, 80.0),
        (820.0, -7.0, 100.0),
        (2600.0, -28.0, 170.0),
        (3200.0, -30.0, 200.0),
        (4500.0, -44.0, 300.0),
    ],
    [
        (320.0, 0.0, 60.0),
        (720.0, -14.0, 90.0),
        (2500.0, -34.0, 170.0),
        (3200.0, -36.0, 200.0),
        (4500.0, -48.0, 300.0),
    ],
];

impl Group {
    fn new(p: &Patch, note: f32, strong: f32, r: &mut Random) -> Self {
        let group = p.kind != Kind::Synth;
        let count = if group && p.voices < 1.5 {
            5
        } else {
            (p.voices.round() as usize).clamp(1, MOST)
        };
        let mut g = Self {
            count,
            phase: [0.0; MOST],
            second: [0.0; MOST],
            apart: [0.0; MOST],
            place: [[1.0; 2]; MOST],
            beat: [0.0; MOST],
            beat_rate: [0.0; MOST],
            late: [0.0; MOST],
            step: [0.0; MOST],
            sub: 0.0,
            shake: 0.0,
            strong,
            gain: 0.42 / (count as f32).sqrt(),
            r: Random::new((r.next() * 1e9) as u32),
            body: None,
            air: Default::default(),
        };
        for i in 0..count {
            // From -1 to 1, with neighbours in pitch on opposite sides.
            let k = if count == 1 {
                0.0
            } else {
                i as f32 / (count - 1) as f32 * 2.0 - 1.0
            };
            let side = if count == 1 {
                0.0
            } else if i % 2 == 0 {
                k.abs().max(0.25)
            } else {
                -k.abs().max(0.25)
            };
            g.apart[i] = p.detune / 100.0 * if group { r.both() } else { k };
            g.place[i] = sides(side * p.spread);
            // A single wave always starts in the same way, so that basses hit evenly.
            g.phase[i] = if count == 1 && !group { 0.0 } else { r.next() };
            g.second[i] = if count == 1 && !group { 0.0 } else { r.next() };
            g.beat[i] = r.next();
            g.beat_rate[i] = p.vibrato_rate * r.range(0.88, 1.13);
            g.late[i] = if group && i > 0 {
                r.next() * 0.045
            } else {
                0.0
            };
        }
        if group {
            let mut b = Body {
                bells: Default::default(),
                vowel: Default::default(),
                tilt: Default::default(),
                tilt_by: 1.0,
            };
            if p.kind == Kind::Ensemble {
                // Violins have a small body, violas and cellos larger ones, double basses the largest.
                let size = if note < 43.0 {
                    0.42
                } else if note < 55.0 {
                    0.62
                } else if note < 62.0 {
                    0.85
                } else {
                    1.0
                };
                let tones = [
                    (285.0, 3.5, 2.2),
                    (470.0, 4.0, 2.6),
                    (1150.0, -3.0, 1.1),
                    (2700.0, 4.5, 0.9),
                    (6500.0, -5.0, 0.7),
                ];
                for side in &mut b.bells {
                    for (f, (hz, db, q)) in side.iter_mut().zip(tones) {
                        let own = if hz < 2000.0 { size } else { 1.0 };
                        f.bell(hz * own * r.range(0.97, 1.03), db, q);
                    }
                }
                // Soft bowing is darker.
                b.tilt_by = Soft::tuned(1400.0 + 9000.0 * strong * strong);
                g.gain *= 1.15;
            } else {
                b.tilt_by = Soft::tuned(900.0 + 5200.0 * strong);
                g.gain *= 2.3;
            }
            g.body = Some(Box::new(b));
        }
        g
    }

    fn play(&mut self, out: &mut [Pair], p: &Patch, note: f32, t: f32, comes: f32, dt: f32) {
        let n = out.len() as f32;
        let w = waves();
        let group = p.kind != Kind::Synth;
        let (one, two) = (1.0 - 0.5 * p.second, p.second * 0.8);
        let fm = if p.fm > 0.0 {
            p.fm * (0.35 + 0.65 * self.strong)
                * if p.fm_fade > 0.0 {
                    (-3.0 * t / p.fm_fade).exp()
                } else {
                    1.0
                }
        } else {
            0.0
        };
        let base = hertz(note) / RATE;
        for i in 0..self.count {
            let mut semis = self.apart[i];
            let mut loud = self.gain;
            if group {
                self.beat[i] = (self.beat[i] + dt * self.beat_rate[i]).fract();
                semis += p.vibrato / 100.0 * comes * (self.beat[i] * TAU).sin();
                loud *= ((t - self.late[i]) / 0.05).clamp(0.0, 1.0);
            }
            let to = (base * semitones(semis)).min(0.45);
            let mut step = if t == 0.0 { to } else { self.step[i] };
            let grow = (to - step) / n;
            self.step[i] = to;
            let level = Waves::level(to);
            let second_ratio = semitones(p.second_tune + self.apart[i] * 0.3);
            let second_level = Waves::level(to * second_ratio);
            let [l, r] = self.place[i].map(|s| s * loud);
            let (mut a, mut b) = (self.phase[i], self.second[i]);
            let mut shake = self.shake;
            // Overtones of the shaken sine are kept below what the sampling can carry.
            let fm = fm.min((0.42 / to - 1.0).max(0.0) / p.fm_ratio.max(1.0));
            let at = |wave: Wave, level: usize, phase: f32, r: &mut Random| match wave {
                Wave::Saw => w.saw(level, phase),
                Wave::Square => w.pulse(level, phase, p.width) * 0.8,
                Wave::Triangle => w.triangle(level, phase) * 1.25,
                Wave::Sine => (phase * TAU).sin() * 1.25,
                Wave::Noise => r.both() * 0.9,
            };
            let first = if group { Wave::Saw } else { p.wave };
            for o in out.iter_mut() {
                step += grow;
                a += step;
                a -= a.floor();
                let mut x = if fm > 0.0 && first == Wave::Sine {
                    shake += step * p.fm_ratio;
                    shake -= shake.floor();
                    (TAU * a + fm * (TAU * shake).sin()).sin() * 1.25
                } else {
                    at(first, level, a, &mut self.r)
                } * one;
                if two > 0.0 {
                    b += step * second_ratio;
                    b -= b.floor();
                    x += at(p.second_wave, second_level, b, &mut self.r) * two;
                }
                o[0] += x * l;
                o[1] += x * r;
            }
            (self.phase[i], self.second[i]) = (a, b);
            if i + 1 == self.count {
                self.shake = shake;
            }
        }
        if p.sub > 0.0 {
            let step = base * 0.5;
            for o in out.iter_mut() {
                self.sub = (self.sub + step).fract();
                let x = (self.sub * TAU).sin() * p.sub * 0.6;
                o[0] += x;
                o[1] += x;
            }
        }
        if p.noise > 0.0 {
            for o in out.iter_mut() {
                o[0] += self.r.both() * p.noise * 0.3;
                o[1] += self.r.both() * p.noise * 0.3;
            }
        }
        if let Some(body) = &mut self.body {
            if p.kind == Kind::Ensemble {
                // The bow on the string: a little rushing that follows the loudness.
                let bow = Tuned::new(3200.0, 0.6);
                for o in out.iter_mut() {
                    for s in 0..2 {
                        let mut x = body.tilt[s].low(o[s], body.tilt_by)
                            + self.air[s].band(self.r.both(), &bow) * 0.018;
                        for f in &mut body.bells[s] {
                            x = f.run(x);
                        }
                        o[s] = x;
                    }
                }
            } else {
                let v = p.vowel.clamp(0.0, 4.0);
                let (i, k) = ((v as usize).min(3), v - (v as usize).min(3) as f32);
                // Higher voices have smaller throats. The first resonance can't be below the note.
                let size = if note < 55.0 {
                    0.9
                } else {
                    1.0 + ((note - 55.0) * 0.008).min(0.18)
                };
                let mut tones = [(Tuned::default(), 0.0); 5];
                for (j, tone) in tones.iter_mut().enumerate() {
                    let (a, b) = (VOWELS[i][j], VOWELS[i + 1][j]);
                    let mix = |a: f32, b: f32| a + (b - a) * k;
                    let hz = (mix(a.0, b.0) * size).max(if j == 0 { hertz(note) } else { 0.0 });
                    *tone = (
                        Tuned::new(hz, hz / mix(a.2, b.2)),
                        super::dsp::from_db(mix(a.1, b.1)),
                    );
                }
                for o in out.iter_mut() {
                    for s in 0..2 {
                        let x = body.tilt[s].low(o[s], body.tilt_by) + self.r.both() * 0.016;
                        o[s] = body.vowel[s]
                            .iter_mut()
                            .zip(&tones)
                            .map(|(f, (t, loud))| f.band(x, t) * loud)
                            .sum();
                    }
                }
            }
        }
    }
}

/// A string: a wave that runs up and down and loses its high tones first.
struct Plucked {
    lines: [Line; 2],
    push: Vec<f32>,
    at: usize,
    body: [[Biquad; 4]; 2],
}

struct Line {
    tape: Tape,
    period: f32,
    keep: f32,
    dull: f32,
    last: f32,
}

impl Plucked {
    fn new(p: &Patch, hz: f32, v: f32, r: &mut Random) -> Self {
        let period = RATE / hz.clamp(20.0, 6000.0);
        // Low strings ring longer.
        let ring = p.ring * (261.0 / hz).powf(0.45).clamp(0.25, 3.0);
        let line = |apart: f32, ring: f32| {
            let period = period * apart;
            // The highest tones lose a little more in each round.
            let dull = (0.62 - 0.6 * p.bright).max(0.02) * (hz / 700.0).powf(-0.25).clamp(0.6, 1.3);
            let dull = (dull * 0.8).clamp(0.01, 0.75);
            Line {
                tape: Tape::new(1.0 / 18.0),
                period: period - dull / (1.0 - dull) - 1.0,
                keep: 10f32.powf(-3.0 * period / RATE / ring.max(0.02)),
                dull,
                last: 0.0,
            }
        };
        // A string moves in two directions, which fade differently and are never quite in tune.
        let lines = [
            line(1.0, ring),
            line(1.0 + r.range(0.0003, 0.0011), ring * 0.62),
        ];
        let count = (period as usize + 2).min(4000);
        let sharp = Soft::tuned(
            (400.0 + 15_000.0 * (p.hard * (0.08 + 0.92 * v.powf(1.5)) + 0.05)).min(18_000.0),
        );
        let mut soft = [Soft::default(); 2];
        let raw: Vec<f32> = (0..count)
            .map(|_| {
                let x = r.both();
                let x = soft[0].low(x, sharp);
                soft[1].low(x, sharp)
            })
            .collect();
        let mean = raw.iter().sum::<f32>() / count as f32;
        let away = ((period * p.pick) as usize).max(1);
        let mut push: Vec<f32> = raw.iter().map(|x| x - mean).collect();
        push.resize(count + away, 0.0);
        for i in (away..push.len()).rev() {
            push[i] -= push[i - away] * 0.92;
        }
        let power = (push.iter().map(|x| x * x).sum::<f32>() / push.len() as f32)
            .sqrt()
            .max(1e-6);
        push.iter_mut().for_each(|x| *x *= 0.3 / power);
        let mut body: [[Biquad; 4]; 2] = Default::default();
        for side in &mut body {
            for (f, (hz, db, q)) in side.iter_mut().zip([
                (108.0, 4.0, 1.6),
                (212.0, 3.5, 2.0),
                (430.0, 2.0, 2.0),
                (2600.0, 2.0, 0.8),
            ]) {
                f.bell(hz * r.range(0.96, 1.04), db, q);
            }
        }
        Self {
            lines,
            push,
            at: 0,
            body,
        }
    }
    fn play(&mut self, out: &mut [Pair], ratio: f32) {
        for o in out.iter_mut() {
            let push = self.push.get(self.at).copied().unwrap_or(0.0);
            self.at += 1;
            let mut y = [0.0; 2];
            for (y, l) in y.iter_mut().zip(&mut self.lines) {
                let x = l.tape.read(l.period / ratio);
                l.last = x + (l.last - x) * l.dull;
                l.tape.write(push + l.last * l.keep);
                *y = x;
            }
            let both = [y[0] * 0.75 + y[1] * 0.45, y[0] * 0.45 + y[1] * 0.75];
            for s in 0..2 {
                o[s] = self.body[s].iter_mut().fold(both[s], |x, f| f.run(x)) * 0.55;
            }
        }
    }
}

/// Things that ring after a knock.
struct Rings {
    bank: Bank,
    knock: Vec<Pair>,
    at: usize,
    bent: f32,
    gain: f32,
}

/// Pitch, strength and length of each tone, against the lowest one.
fn material(m: Material) -> &'static [(f32, f32, f32)] {
    match m {
        Material::Bars => &[
            (1.0, 1.0, 1.0),
            (3.95, 0.42, 0.32),
            (9.6, 0.2, 0.13),
            (16.1, 0.08, 0.07),
            (21.0, 0.05, 0.05),
        ],
        Material::Metal => &[
            (1.0, 0.7, 1.0),
            (1.506, 0.45, 0.9),
            (2.0, 0.6, 0.8),
            (2.756, 0.9, 0.75),
            (3.41, 0.4, 0.6),
            (4.47, 0.5, 0.55),
            (5.404, 0.7, 0.5),
            (6.62, 0.35, 0.4),
            (7.9, 0.4, 0.35),
            (8.933, 0.45, 0.32),
            (10.8, 0.28, 0.26),
            (13.34, 0.25, 0.22),
            (16.2, 0.16, 0.17),
            (18.64, 0.14, 0.15),
            (23.1, 0.09, 0.11),
        ],
        Material::Glass => &[
            (1.0, 1.0, 1.0),
            (2.32, 0.55, 0.65),
            (4.25, 0.42, 0.42),
            (6.63, 0.3, 0.28),
            (9.38, 0.2, 0.2),
            (12.6, 0.12, 0.13),
            (16.3, 0.08, 0.09),
        ],
        Material::Bell => &[
            (0.5, 0.55, 1.6),
            (1.0, 0.9, 1.0),
            (1.183, 0.65, 0.75),
            (1.506, 0.45, 0.55),
            (2.0, 1.0, 0.6),
            (2.514, 0.4, 0.35),
            (2.662, 0.45, 0.33),
            (3.011, 0.5, 0.3),
            (4.166, 0.42, 0.22),
            (5.433, 0.32, 0.16),
            (6.796, 0.24, 0.12),
            (8.215, 0.18, 0.09),
            (10.9, 0.1, 0.06),
        ],
        Material::Bowl => &[
            (1.0, 1.0, 1.0),
            (2.71, 0.6, 0.75),
            (5.15, 0.35, 0.5),
            (8.15, 0.2, 0.3),
            (11.6, 0.1, 0.18),
        ],
        Material::Tine => &[
            (1.0, 1.0, 1.0),
            (2.0, 0.28, 0.7),
            (3.0, 0.1, 0.45),
            (4.0, 0.04, 0.3),
            (7.11, 0.22, 0.09),
            (15.3, 0.1, 0.045),
        ],
        Material::Comb => &[
            (1.0, 1.0, 1.0),
            (2.0, 0.18, 0.7),
            (3.0, 0.1, 0.5),
            (5.96, 0.3, 0.28),
            (6.27, 0.16, 0.22),
            (17.2, 0.1, 0.06),
        ],
        Material::Skin => &[
            (1.0, 1.0, 1.0),
            (1.594, 0.7, 0.72),
            (2.136, 0.5, 0.55),
            (2.296, 0.42, 0.5),
            (2.653, 0.36, 0.44),
            (2.918, 0.3, 0.4),
            (3.501, 0.24, 0.32),
            (4.06, 0.2, 0.27),
            (4.9, 0.14, 0.2),
            (6.1, 0.1, 0.15),
        ],
        Material::Stone => &[
            (1.0, 1.0, 1.0),
            (1.87, 0.7, 0.8),
            (2.9, 0.6, 0.6),
            (4.33, 0.5, 0.5),
            (6.1, 0.4, 0.4),
            (8.7, 0.3, 0.3),
            (12.4, 0.2, 0.25),
        ],
    }
}

impl Rings {
    fn struck(p: &Patch, note: f32, v: f32, r: &mut Random) -> Self {
        let hz = hertz(note);
        let hard = (p.hard * (0.45 + 0.55 * v)).clamp(0.0, 1.0);
        let mut bank = Bank::default();
        // Small things ring for a shorter time than large ones.
        let ring = p.ring * (261.0 / hz).powf(0.35).clamp(0.3, 2.5);
        let twin = matches!(
            p.material,
            Material::Bell | Material::Bowl | Material::Glass
        );
        let mut power = 0.0;
        for &(k, strong, long) in material(p.material) {
            let tilt = (-(k - 1.0).max(0.0)
                * (0.42 - 0.4 * hard - 0.25 * (p.bright - 0.5)).max(0.0))
            .exp();
            let a = strong * tilt * r.range(0.88, 1.12);
            let hz = hz * k * if k > 1.0 { r.range(0.998, 1.002) } else { 1.0 };
            let fade = ring * long * (0.6 + 0.8 * p.bright).powf((k - 1.0).clamp(0.0, 1.0));
            let pan = if k > 1.0 { r.both() * 0.45 } else { 0.0 };
            power += a * a;
            if twin {
                // Nothing cast or blown is perfectly round, so each tone beats slowly with itself.
                bank.add(hz * 0.9996, a * 0.6, fade, pan - 0.2, 0.0);
                bank.add(hz * 1.0005, a * 0.45, fade * 0.9, pan + 0.2, 0.0);
            } else {
                bank.add(hz, a, fade, pan, 0.0);
            }
        }
        let click = match p.material {
            Material::Tine | Material::Comb => 0.12,
            Material::Skin => 0.8,
            Material::Stone => 1.0,
            Material::Bars => 0.5,
            _ => 0.35,
        };
        let knock = knock(
            r,
            0.004 + 0.014 * (1.0 - hard),
            350.0 + 6500.0 * hard * hard,
            0.6,
            click * (0.2 + hard),
        );
        Self {
            bank,
            knock,
            at: 0,
            bent: 0.0,
            gain: 0.5 / power.sqrt().max(0.3),
        }
    }

    fn piano(p: &Patch, note: f32, v: f32, r: &mut Random) -> Self {
        let hz = hertz(note);
        let mut bank = Bank::default();
        // Stiff strings: the overtones lie a little higher than they should, most in the treble.
        let stiff = (3.2e-4 * ((note - 60.0) * 0.075).exp()).clamp(1.1e-4, 1.2e-2);
        let long = p.ring * 4.2 * 2f32.powf(-(note - 60.0) / 15.0).clamp(0.12, 3.2);
        // The hammer: soft when it is slow, hard when it is fast.
        let edge =
            (650.0 + 5200.0 * v.powf(1.7) * (0.35 + 1.3 * p.bright)) * (hz / 261.0).powf(0.32);
        let mut power = 0.0;
        for n in 1..=52 {
            let k = n as f32;
            let f = hz * k * ((1.0 + stiff * k * k) / (1.0 + stiff)).sqrt();
            if f > 15_000.0 {
                break;
            }
            let a = (k * PI * 0.121).sin().abs().max(0.05) / k.powf(0.55) * (-f / edge).exp() * r.range(0.8, 1.2)
                // Small soundboards can't move the lowest tones well.
                * (f / 75.0).min(1.0).powf(0.8);
            let fade = long / (1.0 + (k - 1.0) * 0.16 + f * 0.00022);
            let pan = ((note - 62.0) / 60.0).clamp(-0.5, 0.5) + r.both() * 0.3;
            let apart = r.range(0.00012, 0.00042);
            power += a * a;
            // Three strings pull together at first and fade quickly. What is left rings on, and beats.
            bank.add(f * (1.0 - apart), a * 0.68, fade * 0.42, pan, 0.0);
            bank.add(f * (1.0 + apart), a * 0.36, fade * 1.5, -pan * 0.6, 0.0);
        }
        // The knock of the hammer and the board behind the strings.
        for (hz, a, fade) in [
            (88.0, 0.22, 0.16),
            (137.0, 0.2, 0.13),
            (214.0, 0.14, 0.09),
            (347.0, 0.08, 0.07),
        ] {
            bank.add(
                hz * r.range(0.97, 1.03),
                a * v * power.sqrt() * 0.9,
                fade,
                r.both() * 0.4,
                0.0,
            );
        }
        let knock = knock(r, 0.012, 700.0 + 2600.0 * v, 0.6, 0.16 * v * power.sqrt());
        Self {
            bank,
            knock,
            at: 0,
            bent: 0.0,
            gain: 0.55 / power.sqrt().max(0.05),
        }
    }

    fn play(&mut self, out: &mut [Pair], semis: f32) {
        if (semis - self.bent).abs() > 0.004 {
            self.bank.bend(semitones(semis - self.bent));
            self.bent = semis;
        }
        for o in out.iter_mut() {
            let k = self.knock.get(self.at).copied().unwrap_or_default();
            self.at += 1;
            let y = self.bank.next();
            *o = [(y[0] + k[0]) * self.gain, (y[1] + k[1]) * self.gain];
        }
    }
}

/// The short noise of one thing touching another.
fn knock(r: &mut Random, seconds: f32, hz: f32, q: f32, amp: f32) -> Vec<Pair> {
    let t = Tuned::new(hz, q);
    let mut f = [Svf::default(); 2];
    let n = (seconds * 4.0 * RATE) as usize;
    (0..n)
        .map(|i| {
            let k = i as f32 / RATE;
            let e = (k * 3000.0).min(1.0)
                * (-k / seconds * 1.8).exp()
                * amp
                * 2.0
                * (1.0 - i as f32 / n as f32);
            let both = r.both();
            [0, 1].map(|s: usize| f[s].band(both * 0.7 + r.both() * 0.3, &t) * e)
        })
        .collect()
}

/// Many tiny sounds.
struct Grains {
    hz: f32,
    list: Vec<Grain>,
    r: Random,
    next: f32,
}

struct Grain {
    f: Svf,
    t: Tuned,
    phase: f32,
    step: f32,
    env: f32,
    fade: f32,
    age: f32,
    place: Pair,
}

impl Grains {
    fn new(_: &Patch, hz: f32, r: &mut Random) -> Self {
        Self {
            hz,
            list: vec![],
            r: Random::new((r.next() * 1e9) as u32),
            next: 0.0,
        }
    }
    fn play(&mut self, out: &mut [Pair], p: &Patch, ratio: f32) {
        let noise = p.wave == Wave::Noise;
        // The more of them there are at the same time, the softer each one.
        let crowd = (p.density * p.grain / 1000.0).max(1.0).sqrt();
        for o in out.iter_mut() {
            self.next -= p.density / RATE;
            if self.next <= 0.0 {
                self.next += -self.r.next().max(1e-4).ln();
                if self.list.len() < 160 {
                    let hz = (self.hz * ratio * 2f32.powf(self.r.both() * p.scatter))
                        .clamp(30.0, 18_000.0);
                    let long = p.grain / 1000.0 * self.r.range(0.4, 1.5);
                    let loud = self.r.next().powi(2) * 0.9 + 0.1;
                    self.list.push(Grain {
                        f: Svf::default(),
                        t: Tuned::new(hz, 2.2),
                        phase: 0.0,
                        step: hz / RATE,
                        env: loud / crowd,
                        fade: (-6.0 / (long * RATE).max(4.0)).exp(),
                        age: 0.0,
                        place: sides(self.r.both() * p.spread.max(0.5)),
                    });
                }
            }
            for g in &mut self.list {
                g.age += 1.0;
                g.env *= g.fade;
                let up = (g.age / 16.0).min(1.0);
                let x = if noise {
                    g.f.band(self.r.both(), &g.t) * 2.6
                } else {
                    g.phase = (g.phase + g.step).fract();
                    (g.phase * TAU).sin()
                } * g.env
                    * up;
                o[0] += x * g.place[0];
                o[1] += x * g.place[1];
            }
        }
        self.list.retain(|g| g.env > 0.0004);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{dsp::spectrum, presets};
    use super::*;

    fn play(p: &Patch, pitch: u8, strong: f32, seconds: f32) -> Vec<Pair> {
        let start = Start {
            pitch,
            strong,
            long: Some((seconds * 0.6 * RATE) as usize),
            seed: 5,
            from: None,
        };
        let mut v = Voice::new(&Arc::new(p.clone()), start, None);
        let mut out = vec![[0.0; 2]; (seconds * RATE) as usize];
        for b in out.chunks_mut(BLOCK) {
            if v.finished() {
                break;
            }
            v.play(b, &Moved::default());
        }
        out
    }

    /// The pitch with the most strength near the one that is expected, in cents away from it.
    fn away(data: &[Pair], hz: f32) -> f32 {
        let n = 32_768;
        let mono: Vec<f32> = data
            .iter()
            .skip(2400)
            .take(n)
            .map(|d| d[0] + d[1])
            .collect();
        let mut mono = mono;
        mono.resize(n, 0.0);
        let s = spectrum(&mono);
        let bin = |hz: f32| (hz / RATE * n as f32) as usize;
        let i = (bin(hz * 0.94)..=bin(hz * 1.06))
            .max_by(|a, b| s[*a].total_cmp(&s[*b]))
            .unwrap();
        let (a, b, c) = (s[i - 1].ln(), s[i].ln(), s[i + 1].ln());
        let top = i as f32 + 0.5 * (a - c) / (a - 2.0 * b + c);
        1200.0 * (top * RATE / n as f32 / hz).log2()
    }

    #[test]
    fn every_preset_makes_a_clean_sound_that_ends() {
        for (name, patch) in presets::all() {
            let pitch = if patch.kind == Kind::Drums { 38 } else { 55 };
            let quick = patch.attack < 1.0;
            let d = play(&patch, pitch, 0.9, if quick { 2.0 } else { 8.0 });
            let top = d.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(d.iter().flatten().all(|v| v.is_finite()), "{name}");
            assert!((0.05..3.0).contains(&top), "{name} reaches {top}");
        }
    }

    #[test]
    fn instruments_are_in_tune() {
        let steady = |mut p: Patch| {
            (p.vibrato, p.drift, p.bend, p.detune) = (0.0, 0.0, 0.0, 0.0);
            p
        };
        for name in [
            "piano",
            "nylon-guitar",
            "steel-guitar",
            "marimba",
            "electric-piano",
            "strings",
            "harp",
            "simple",
        ] {
            let p = steady(presets::find(name).unwrap());
            for pitch in [45u8, 57, 69, 81] {
                let c = away(&play(&p, pitch, 0.8, 2.0), hertz(pitch as f32 + p.tune));
                assert!(c.abs() < 6.0, "{name} at {pitch} is {c} cents off");
            }
        }
    }

    #[test]
    fn harder_notes_are_louder_and_brighter() {
        for name in ["piano", "strings", "marimba", "nylon-guitar"] {
            let p = presets::find(name).unwrap();
            let measure = |strong| {
                let d = play(&p, 60, strong, 1.0);
                let mono: Vec<f32> = d
                    .iter()
                    .skip(960)
                    .take(16_384)
                    .map(|d| d[0] + d[1])
                    .collect();
                let s = spectrum(&mono);
                let power = |a: usize, b: usize| s[a..b].iter().map(|v| v * v).sum::<f32>();
                (power(8, 6000), power(700, 6000) / power(8, 700))
            };
            let (soft, hard) = (measure(0.3), measure(1.0));
            assert!(
                hard.0 > soft.0 * 3.0 && hard.1 > soft.1 * 1.3,
                "{name}: {soft:?} {hard:?}"
            );
        }
    }
}
