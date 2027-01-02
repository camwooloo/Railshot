//! What can be done to the sound of a track or of everything together.

use super::dsp::{
    BLOCK, Biquad, Centre, Pair, RATE, Round, Soft, Svf, Tape, Tuned, from_db, to_db, toward,
};
use super::piece::Effect;
use std::f32::consts::TAU;

pub struct Setting {
    pub name: &'static str,
    pub usual: f32,
    pub low: f32,
    pub high: f32,
    pub log: bool,
    pub about: &'static str,
}

pub struct Kind {
    pub name: &'static str,
    pub about: &'static str,
    pub settings: &'static [Setting],
}

const fn set(name: &'static str, usual: f32, low: f32, high: f32, about: &'static str) -> Setting {
    Setting {
        name,
        usual,
        low,
        high,
        log: false,
        about,
    }
}
const fn log(name: &'static str, usual: f32, low: f32, high: f32, about: &'static str) -> Setting {
    Setting {
        name,
        usual,
        low,
        high,
        log: true,
        about,
    }
}
const MIX: Setting = set(
    "mix",
    1.0,
    0.0,
    1.0,
    "0 is only the sound as it was, 1 only the changed one",
);

pub const KINDS: &[Kind] = &[
    Kind {
        name: "eq",
        about: "tone controls",
        settings: &[
            log(
                "cut_low",
                20.0,
                20.0,
                2000.0,
                "takes away everything below. 100 to 300 on all but bass and kick keeps a mix clean",
            ),
            set("low", 0.0, -24.0, 24.0, "decibels below low_at"),
            log("low_at", 120.0, 30.0, 800.0, "hertz"),
            set("mid", 0.0, -24.0, 24.0, "decibels around mid_at"),
            log("mid_at", 1000.0, 100.0, 12_000.0, "hertz"),
            set("mid_width", 1.0, 0.2, 8.0, "a higher number is narrower"),
            set("high", 0.0, -24.0, 24.0, "decibels above high_at"),
            log("high_at", 7000.0, 1000.0, 16_000.0, "hertz"),
        ],
    },
    Kind {
        name: "compressor",
        about: "makes loud and soft parts more alike, for punch and glue",
        settings: &[
            set("threshold", -18.0, -60.0, 0.0, "decibels where it begins"),
            set("ratio", 3.0, 1.0, 20.0, "how strongly it holds back"),
            log(
                "attack",
                0.012,
                0.0001,
                0.2,
                "seconds. Longer lets the hit through",
            ),
            log("release", 0.12, 0.01, 2.0, "seconds"),
            set("gain", 0.0, -12.0, 24.0, "decibels afterwards"),
            MIX,
        ],
    },
    Kind {
        name: "drive",
        about: "warmth and dirt, from tape to a torn speaker",
        settings: &[
            set("amount", 9.0, 0.0, 48.0, "decibels"),
            set(
                "tube",
                0.3,
                0.0,
                1.0,
                "adds even overtones, which sound warm",
            ),
            log(
                "tone",
                12_000.0,
                300.0,
                20_000.0,
                "takes away harsh highs above this",
            ),
            MIX,
        ],
    },
    Kind {
        name: "crush",
        about: "the sound of old game consoles",
        settings: &[
            set("bits", 8.0, 1.0, 16.0, "steps of loudness"),
            log("rate", 12_000.0, 200.0, 48_000.0, "samples a second"),
            MIX,
        ],
    },
    Kind {
        name: "chorus",
        about: "makes one sound like several, wide and soft",
        settings: &[
            log("rate", 0.6, 0.02, 10.0, "times a second"),
            set("depth", 0.4, 0.0, 1.0, "how far it sways"),
            set("mix", 0.45, 0.0, 1.0, "how much of it"),
        ],
    },
    Kind {
        name: "phaser",
        about: "a slow swirling",
        settings: &[
            log("rate", 0.25, 0.01, 10.0, "times a second"),
            set("depth", 0.7, 0.0, 1.0, "how far"),
            set("again", 0.4, 0.0, 0.9, "how sharp"),
            set("mix", 0.5, 0.0, 1.0, "how much of it"),
        ],
    },
    Kind {
        name: "flanger",
        about: "a jet passing through the sound",
        settings: &[
            log("rate", 0.2, 0.01, 10.0, "times a second"),
            set("depth", 0.7, 0.0, 1.0, "how far"),
            set("again", 0.6, -0.95, 0.95, "how sharp"),
            set("mix", 0.5, 0.0, 1.0, "how much of it"),
        ],
    },
    Kind {
        name: "echo",
        about: "repeats that jump from side to side",
        settings: &[
            log(
                "seconds",
                0.3,
                0.001,
                2.0,
                "between repeats. Below 0.02 it rings like a pipe or a robot",
            ),
            set("again", 0.4, 0.0, 0.97, "how much of each comes back"),
            set("bright", 0.5, 0.0, 1.0, "how clear the repeats stay"),
            set("mix", 0.3, 0.0, 1.0, "how much of it"),
        ],
    },
    Kind {
        name: "reverb",
        about: "a room of its own for this track",
        settings: &[
            set("size", 0.6, 0.0, 1.0, "0 a box, 1 a cathedral"),
            log("seconds", 2.0, 0.1, 20.0, "until it is silent"),
            set("bright", 0.5, 0.0, 1.0, "0 curtains, 1 bare stone"),
            set("before", 0.01, 0.0, 0.25, "seconds before it answers"),
            set("mix", 0.3, 0.0, 1.0, "how much of it"),
        ],
    },
    Kind {
        name: "filter",
        about: "a filter that can sweep by itself",
        settings: &[
            log("cutoff", 2000.0, 30.0, 20_000.0, "hertz"),
            set(
                "resonance",
                0.2,
                0.0,
                1.0,
                "how strongly the cutoff is heard",
            ),
            set(
                "high",
                0.0,
                0.0,
                1.0,
                "0 keeps what is below, 1 what is above",
            ),
            set("sweep", 0.0, 0.0, 5.0, "octaves up and down"),
            log("rate", 0.25, 0.01, 20.0, "sweeps a second"),
        ],
    },
    Kind {
        name: "tremble",
        about: "loudness or place going up and down",
        settings: &[
            log("rate", 5.0, 0.05, 40.0, "times a second"),
            set("depth", 0.5, 0.0, 1.0, "how much"),
            set(
                "sides",
                0.0,
                0.0,
                1.0,
                "0 both sides together, 1 from left to right",
            ),
        ],
    },
    Kind {
        name: "ring",
        about: "multiplies with a tone: robots, aliens and broken radios",
        settings: &[
            log("hertz", 220.0, 5.0, 8000.0, "of the tone"),
            set("mix", 0.5, 0.0, 1.0, "how much of it"),
        ],
    },
    Kind {
        name: "punch",
        about: "makes the start of each hit stronger or softer",
        settings: &[
            set("start", 0.4, -1.0, 1.0, "the first moment"),
            set("body", 0.0, -1.0, 1.0, "what comes after"),
        ],
    },
    Kind {
        name: "width",
        about: "how wide it stands",
        settings: &[
            set("amount", 1.3, 0.0, 3.0, "0 in the middle, 1 as it was"),
            log(
                "low_middle",
                120.0,
                20.0,
                1000.0,
                "what is below this stays in the middle",
            ),
        ],
    },
    Kind {
        name: "limiter",
        about: "nothing gets louder than this",
        settings: &[
            set("gain", 0.0, 0.0, 24.0, "decibels before it"),
            set("top", -1.0, -24.0, 0.0, "decibels"),
            log("release", 0.08, 0.005, 1.0, "seconds"),
        ],
    },
];

pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name)
}

pub fn check(e: &Effect) -> Result<(), String> {
    let k = kind(&e.kind).ok_or_else(|| {
        format!(
            "there is no effect '{}'. There are: {}",
            e.kind,
            KINDS.iter().map(|k| k.name).collect::<Vec<_>>().join(", ")
        )
    })?;
    for (name, v) in &e.values {
        let s = k.settings.iter().find(|s| s.name == name).ok_or_else(|| {
            format!(
                "the effect {} has no setting '{name}'. It has: {}",
                k.name,
                k.settings
                    .iter()
                    .map(|s| s.name)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
        if !(s.low..=s.high).contains(v) {
            return Err(format!(
                "{}.{name} must be from {} to {}",
                k.name, s.low, s.high
            ));
        }
    }
    Ok(())
}

/// The value of a setting, or its usual one.
pub fn value(e: &Effect, name: &str) -> f32 {
    e.values.get(name).copied().unwrap_or_else(|| {
        kind(&e.kind)
            .and_then(|k| k.settings.iter().find(|s| s.name == name))
            .map_or(0.0, |s| s.usual)
    })
}

/// An effect at work. Its settings can change without a break in the sound.
pub struct Running {
    pub kind: &'static str,
    set: Vec<f32>,
    unit: Unit,
}

enum Unit {
    Eq([[Biquad; 4]; 2], [bool; 4]),
    Compressor {
        held: f32,
    },
    Drive([Round; 2], [Centre; 2], [Soft; 2]),
    Crush {
        kept: Pair,
        phase: f32,
    },
    Sway {
        tapes: [Tape; 2],
        phase: f32,
        back: Pair,
    },
    Phaser {
        stages: [[f32; 6]; 2],
        phase: f32,
        back: Pair,
    },
    Echo {
        tapes: [Tape; 2],
        soft: [Soft; 2],
        long: f32,
    },
    Reverb(Box<Reverb>),
    Filter([Svf; 2], f32),
    Turn(f32),
    Punch {
        fast: f32,
        slow: f32,
        gain: f32,
    },
    Width(Svf),
    Limiter(Box<Limiter>),
}

impl Running {
    pub fn new(e: &Effect) -> Option<Self> {
        let k = kind(&e.kind)?;
        let two = |s: f32| [Tape::new(s), Tape::new(s)];
        let unit = match k.name {
            "eq" => Unit::Eq(Default::default(), [false; 4]),
            "compressor" => Unit::Compressor { held: 0.0 },
            "drive" => Unit::Drive(Default::default(), Default::default(), Default::default()),
            "crush" => Unit::Crush {
                kept: [0.0; 2],
                phase: 1.0,
            },
            "chorus" | "flanger" => Unit::Sway {
                tapes: two(0.06),
                phase: 0.0,
                back: [0.0; 2],
            },
            "phaser" => Unit::Phaser {
                stages: Default::default(),
                phase: 0.0,
                back: [0.0; 2],
            },
            "echo" => Unit::Echo {
                tapes: two(2.1),
                soft: Default::default(),
                long: 0.0,
            },
            "reverb" => Unit::Reverb(Box::new(Reverb::new())),
            "filter" => Unit::Filter(Default::default(), 0.0),
            "tremble" | "ring" => Unit::Turn(0.0),
            "punch" => Unit::Punch {
                fast: 0.0,
                slow: 0.0,
                gain: 1.0,
            },
            "width" => Unit::Width(Svf::default()),
            _ => Unit::Limiter(Box::new(Limiter::new())),
        };
        let mut r = Self {
            kind: k.name,
            set: vec![],
            unit,
        };
        r.change(e);
        Some(r)
    }

    pub fn change(&mut self, e: &Effect) {
        let Some(k) = kind(self.kind) else { return };
        let set: Vec<f32> = k.settings.iter().map(|s| value(e, s.name)).collect();
        if set == self.set {
            return;
        }
        self.set = set;
        let s = &self.set;
        match &mut self.unit {
            Unit::Eq(filters, on) => {
                *on = [s[0] > 21.0, s[1] != 0.0, s[3] != 0.0, s[6] != 0.0];
                for f in filters {
                    f[0].cut(s[0], 0.707);
                    f[1].shelf(s[2], s[1], false);
                    f[2].bell(s[4], s[3], s[5]);
                    f[3].shelf(s[7], s[6], true);
                }
            }
            Unit::Reverb(r) => r.set(s[0], s[1], s[2], s[3]),
            _ => {}
        }
    }

    pub fn run(&mut self, out: &mut [Pair]) {
        let s = &self.set;
        let dt = out.len() as f32 / RATE;
        match &mut self.unit {
            Unit::Eq(filters, on) => {
                for (i, _) in on.iter().enumerate().filter(|(_, on)| **on) {
                    for o in out.iter_mut() {
                        o[0] = filters[0][i].run(o[0]);
                        o[1] = filters[1][i].run(o[1]);
                    }
                }
            }
            Unit::Compressor { held } => {
                let (up, down) = (toward(s[2]), toward(s[3]));
                let keep = 1.0 - 1.0 / s[1];
                for o in out {
                    let over = to_db(o[0].abs().max(o[1].abs())) - s[0];
                    // It begins softly, over 6 decibels.
                    let want = if over <= -3.0 {
                        0.0
                    } else if over < 3.0 {
                        (over + 3.0).powi(2) / 12.0
                    } else {
                        over
                    } * keep;
                    *held += (want - *held) * if want > *held { up } else { down };
                    let g = from_db(s[4] - *held) * s[5] + 1.0 - s[5];
                    *o = o.map(|v| v * g);
                }
            }
            Unit::Drive(round, centre, soft) => {
                let push = from_db(s[0]);
                let (lean, back, tone) = (s[1] * 0.45, 1.0 / push.powf(0.62), Soft::tuned(s[2]));
                for o in out {
                    for i in 0..2 {
                        let y = round[i].run(o[i] * push + lean) * back;
                        let y = soft[i].low(centre[i].run(y), tone);
                        o[i] += (y - o[i]) * s[3];
                    }
                }
            }
            Unit::Crush { kept, phase } => {
                let steps = 2f32.powf(s[0] - 1.0);
                for o in out {
                    *phase += s[1] / RATE;
                    if *phase >= 1.0 {
                        *phase = phase.fract();
                        *kept = o.map(|v| (v * steps).round() / steps);
                    }
                    for i in 0..2 {
                        o[i] += (kept[i] - o[i]) * s[2];
                    }
                }
            }
            Unit::Sway { tapes, phase, back } => {
                let flanger = self.kind == "flanger";
                let mix = s[if flanger { 3 } else { 2 }];
                let step = s[0] / RATE;
                for o in out {
                    *phase = (*phase + step).fract();
                    for i in 0..2 {
                        let turn =
                            |a: f32| 0.5 + 0.5 * ((*phase + a + i as f32 * 0.25) * TAU).sin();
                        if flanger {
                            tapes[i].write(o[i] + back[i] * s[2]);
                            let y = tapes[i].read((0.0004 + 0.0062 * s[1] * turn(0.0)) * RATE);
                            back[i] = y.clamp(-4.0, 4.0);
                            o[i] = o[i] * (1.0 - mix * 0.5) + y * mix * 0.7;
                        } else {
                            tapes[i].write(o[i]);
                            // Three copies at different places in the sway.
                            let y: f32 = [(0.0, 0.0071), (0.333, 0.0113), (0.667, 0.0167)]
                                .iter()
                                .map(|(a, d)| tapes[i].read((d + 0.0052 * s[1] * turn(*a)) * RATE))
                                .sum();
                            o[i] = o[i] * (1.0 - mix * 0.5) + y * 0.58 * mix;
                        }
                    }
                }
            }
            Unit::Phaser {
                stages,
                phase,
                back,
            } => {
                *phase = (*phase + dt * s[0]).fract();
                let k = [0.0, 0.25].map(|a| {
                    let hz =
                        260.0 * 2f32.powf(4.2 * s[1] * (0.5 + 0.5 * ((*phase + a) * TAU).sin()));
                    let g = (std::f32::consts::PI * hz / RATE).tan();
                    (g - 1.0) / (g + 1.0)
                });
                for o in out {
                    for i in 0..2 {
                        let mut y = o[i] + back[i] * s[2];
                        for z in &mut stages[i] {
                            let v = y - k[i] * *z;
                            y = k[i] * v + *z;
                            *z = v;
                        }
                        back[i] = y;
                        o[i] = o[i] * (1.0 - 0.5 * s[3]) + y * 0.5 * s[3];
                    }
                }
            }
            Unit::Echo { tapes, soft, long } => {
                echo(out, tapes, soft, long, s[0], s[1], s[2], s[3]);
            }
            Unit::Reverb(r) => {
                let mix = s[4];
                for o in out {
                    let y = r.next(*o);
                    for i in 0..2 {
                        o[i] = o[i] * (1.0 - mix * mix) + y[i] * mix * 1.5;
                    }
                }
            }
            Unit::Filter(f, phase) => {
                *phase = (*phase + dt * s[4]).fract();
                let t = Tuned::new(
                    s[0] * 2f32.powf(s[3] * (*phase * TAU).sin()),
                    0.6 * 2f32.powf(s[1] * 5.0),
                );
                for o in out {
                    for i in 0..2 {
                        let y = f[i].run(o[i], &t);
                        o[i] = y[0] * (1.0 - s[2]) + y[2] * s[2];
                    }
                }
            }
            Unit::Turn(phase) => {
                let tone = self.kind == "ring";
                for o in out {
                    *phase = (*phase + s[0] / RATE).fract();
                    if tone {
                        let k = (*phase * TAU).sin();
                        *o = o.map(|v| v * (1.0 - s[1]) + v * k * s[1] * 1.4);
                    } else {
                        for i in 0..2 {
                            o[i] *= 1.0
                                - s[1]
                                    * (0.5 - 0.5 * ((*phase + s[2] * 0.5 * i as f32) * TAU).cos());
                        }
                    }
                }
            }
            Unit::Punch { fast, slow, gain } => {
                let (a, b, down, smooth) =
                    (toward(0.0006), toward(0.018), toward(0.09), toward(0.0008));
                for o in out {
                    let x = o[0].abs().max(o[1].abs());
                    *fast += (x - *fast) * if x > *fast { a } else { down };
                    *slow += (x - *slow) * if x > *slow { b } else { down };
                    let hit = ((*fast - *slow) / (*fast + 0.0005)).clamp(0.0, 1.0);
                    let want = from_db(s[0] * 12.0 * hit + s[1] * 9.0 * (1.0 - hit));
                    *gain += (want - *gain) * smooth;
                    *o = o.map(|v| v * *gain);
                }
            }
            Unit::Width(f) => {
                let t = Tuned::new(s[1], 0.707);
                for o in out {
                    let mid = (o[0] + o[1]) * 0.5;
                    let side = f.high((o[0] - o[1]) * 0.5, &t) * s[0];
                    *o = [mid + side, mid - side];
                }
            }
            Unit::Limiter(l) => l.run(out, from_db(s[0]), from_db(s[1]), s[2]),
        }
    }
}

/// Repeats that change sides. `long` slides to the wanted time, as tape does.
#[allow(clippy::too_many_arguments)]
fn echo(
    out: &mut [Pair],
    tapes: &mut [Tape; 2],
    soft: &mut [Soft; 2],
    long: &mut f32,
    seconds: f32,
    again: f32,
    bright: f32,
    mix: f32,
) {
    let want = (seconds * RATE).max(3.0);
    if *long == 0.0 {
        *long = want;
    }
    let dull = Soft::tuned(900.0 * 18f32.powf(bright));
    // Very short echoes ring on one pitch, and changing sides would halve it.
    let cross = seconds > 0.03;
    for o in out {
        *long += (want - *long) * 0.0004;
        let y = [tapes[0].read(*long), tapes[1].read(*long)];
        for i in 0..2 {
            let back = soft[i].low(if cross { y[1 - i] } else { y[i] }, dull) * again;
            let come = if cross {
                if i == 0 { (o[0] + o[1]) * 0.7 } else { 0.0 }
            } else {
                o[i]
            };
            tapes[i].write(come + back);
        }
        for i in 0..2 {
            o[i] = o[i] * (1.0 - mix * mix) + y[i] * mix;
        }
    }
}

/// The echo that all tracks share.
pub struct Echoes {
    tapes: [Tape; 2],
    soft: [Soft; 2],
    long: f32,
    pub seconds: f32,
    pub again: f32,
    pub bright: f32,
}

impl Echoes {
    pub fn new() -> Self {
        Self {
            tapes: [Tape::new(5.0), Tape::new(5.0)],
            soft: Default::default(),
            long: 0.0,
            seconds: 0.3,
            again: 0.4,
            bright: 0.4,
        }
    }
    pub fn run(&mut self, out: &mut [Pair]) {
        echo(
            out,
            &mut self.tapes,
            &mut self.soft,
            &mut self.long,
            self.seconds.min(5.0),
            self.again,
            self.bright,
            1.0,
        );
    }
}

const LINES: usize = 8;
const LENGTHS: [f32; LINES] = [
    0.0311, 0.0373, 0.0419, 0.0477, 0.0533, 0.0607, 0.0679, 0.0737,
];
const SPREAD: [[f32; 4]; 2] = [
    [0.0047, 0.0036, 0.0127, 0.0093],
    [0.0051, 0.0039, 0.0119, 0.0099],
];
const EARLY: [[(f32, f32); 6]; 2] = [
    [
        (0.0043, 0.84),
        (0.0215, 0.50),
        (0.0225, 0.49),
        (0.0268, 0.38),
        (0.0298, 0.34),
        (0.0458, 0.29),
    ],
    [
        (0.0053, 0.82),
        (0.0189, 0.53),
        (0.0241, 0.47),
        (0.0283, 0.36),
        (0.0337, 0.32),
        (0.0421, 0.30),
    ],
];

/// A room: the first reflections from its walls, then eight delays that feed each other until nothing can be told apart.
pub struct Reverb {
    first: [Tape; 2],
    spread: [[Tape; 4]; 2],
    lines: Vec<Tape>,
    dull: [Soft; LINES],
    low: [Soft; 2],
    long: [f32; LINES],
    keep: [f32; LINES],
    damp: f32,
    before: f32,
    size: f32,
    turn: f32,
    sway: [f32; LINES],
    count: usize,
    gain: f32,
}

impl Reverb {
    pub fn new() -> Self {
        let mut r = Self {
            first: [Tape::new(0.35), Tape::new(0.35)],
            spread: SPREAD.map(|s| s.map(Tape::new)),
            lines: LENGTHS.iter().map(|l| Tape::new(l * 1.7)).collect(),
            dull: Default::default(),
            low: Default::default(),
            long: [0.0; LINES],
            keep: [0.0; LINES],
            damp: 1.0,
            before: 0.0,
            size: 1.0,
            turn: 0.0,
            sway: [0.0; LINES],
            count: 0,
            gain: 1.0,
        };
        r.set(0.6, 2.4, 0.5, 0.02);
        r
    }
    pub fn set(&mut self, size: f32, seconds: f32, bright: f32, before: f32) {
        self.size = 0.32 + 1.3 * size;
        self.before = before * RATE;
        for i in 0..LINES {
            self.long[i] = LENGTHS[i] * self.size * RATE;
            self.keep[i] = 10f32.powf(-3.0 * LENGTHS[i] * self.size / seconds);
        }
        self.damp = Soft::tuned(1300.0 * 13f32.powf(bright));
        // Long rooms gather more sound, so they are turned down to stay as loud.
        self.gain = 0.42 * (2.0 / seconds.clamp(0.3, 12.0)).powf(0.35);
    }
    #[inline]
    pub fn next(&mut self, x: Pair) -> Pair {
        if self.count.is_multiple_of(BLOCK) {
            // The walls move a tiny bit, which hides the ringing of a room made of numbers.
            self.turn = (self.turn + BLOCK as f32 / RATE * 0.43).fract();
            for (i, s) in self.sway.iter_mut().enumerate() {
                *s = 7.0 * ((self.turn + i as f32 * 0.137) * TAU).sin();
            }
        }
        self.count = self.count.wrapping_add(1);
        let mut out = [0.0; 2];
        let mut feed = [0.0; 2];
        for s in 0..2 {
            // Bass in a room only makes mud.
            let cut = x[s] - self.low[s].low(x[s], 0.0125);
            self.first[s].write(cut);
            for (at, loud) in EARLY[s] {
                out[s] += self.first[s].read(self.before + at * self.size * RATE) * loud * 0.24;
            }
            let mut y = self.first[s].read(self.before + 2.0);
            for (tape, long) in self.spread[s].iter_mut().zip(SPREAD[s]) {
                let old = tape.whole((long * RATE) as usize);
                let v = y - 0.62 * old;
                tape.write(v);
                y = old + 0.62 * v;
            }
            feed[s] = y;
        }
        let mut v = [0.0; LINES];
        for i in 0..LINES {
            let y = self.lines[i].read(self.long[i] + self.sway[i]);
            v[i] = self.dull[i].low(y, self.damp) * self.keep[i];
        }
        for i in 0..LINES / 2 {
            out[0] += v[i * 2] * if i % 2 == 0 { self.gain } else { -self.gain };
            out[1] += v[i * 2 + 1] * if i % 2 == 0 { self.gain } else { -self.gain };
        }
        // Everything into everything, without gaining strength.
        let mut size = 1;
        while size < LINES {
            for i in (0..LINES).step_by(size * 2) {
                for j in i..i + size {
                    (v[j], v[j + size]) = (v[j] + v[j + size], v[j] - v[j + size]);
                }
            }
            size *= 2;
        }
        let even = 1.0 / (LINES as f32).sqrt();
        for i in 0..LINES {
            self.lines[i].write(v[i] * even + feed[i % 2] * if i % 4 < 2 { 0.7 } else { -0.7 });
        }
        out
    }
}

/// Looks a moment ahead, so that it can turn down before a peak and not after it.
pub struct Limiter {
    ahead: Vec<Pair>,
    wants: Vec<f32>,
    at: usize,
    gain: f32,
    smooth: f32,
}

const AHEAD: usize = 96;

impl Limiter {
    pub fn new() -> Self {
        Self {
            ahead: vec![[0.0; 2]; AHEAD],
            wants: vec![1.0; AHEAD],
            at: 0,
            gain: 1.0,
            smooth: 1.0,
        }
    }
    pub fn run(&mut self, out: &mut [Pair], push: f32, top: f32, release: f32) {
        let back = toward(release);
        for o in out {
            let x = o.map(|v| v * push);
            let peak = x[0].abs().max(x[1].abs());
            self.wants[self.at] = if peak > top { top / peak } else { 1.0 };
            let late = std::mem::replace(&mut self.ahead[self.at], x);
            self.at = (self.at + 1) % AHEAD;
            let least = self.wants.iter().fold(1.0f32, |a, v| a.min(*v));
            self.gain = if least < self.gain {
                least
            } else {
                self.gain + (least - self.gain) * back
            };
            // Reaches its goal just in time for the peak.
            self.smooth +=
                (self.gain - self.smooth) * if self.gain < self.smooth { 0.09 } else { 0.02 };
            *o = late.map(|v| (v * self.smooth).clamp(-top, top));
        }
    }
}

/// Move a sound that has two sides to a place from -1 to 1. What leaves one side is heard on the other.
#[inline]
pub fn placed(o: Pair, pan: f32) -> Pair {
    if pan > 0.0 {
        [o[0] * (1.0 - pan), o[1] + o[0] * pan * 0.7]
    } else {
        [o[0] - o[1] * pan * 0.7, o[1] * (1.0 + pan)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn all_effects_stay_calm_at_their_limits() {
        for k in KINDS {
            for extreme in 0..3 {
                let values: BTreeMap<String, f32> = k
                    .settings
                    .iter()
                    .map(|s| (s.name.to_string(), [s.usual, s.low, s.high][extreme]))
                    .collect();
                let e = Effect {
                    kind: k.name.into(),
                    off: false,
                    values,
                };
                check(&e).unwrap();
                let mut f = Running::new(&e).unwrap();
                let mut top = 0.0f32;
                for i in 0..1500 {
                    let mut b: Vec<Pair> = (0..BLOCK)
                        .map(|j| {
                            if i < 750 {
                                [((i * BLOCK + j) as f32 * 0.03).sin() * 0.7; 2]
                            } else {
                                [0.0; 2]
                            }
                        })
                        .collect();
                    f.run(&mut b);
                    top = b.iter().flatten().fold(top, |a, v| {
                        if v.is_finite() {
                            a.max(v.abs())
                        } else {
                            f32::MAX
                        }
                    });
                }
                assert!(top < 40.0, "{} {extreme}: {top}", k.name);
            }
        }
    }

    #[test]
    fn a_room_fades_in_the_time_that_was_asked_for() {
        for seconds in [0.6, 2.0, 5.0] {
            let mut r = Reverb::new();
            r.set(0.6, seconds, 1.0, 0.0);
            let out: Vec<Pair> = (0..(seconds * RATE) as usize + 9600)
                .map(|i| r.next(if i == 0 { [1.0; 2] } else { [0.0; 2] }))
                .collect();
            let level = |at: f32| {
                let i = (at * RATE) as usize;
                to_db(
                    (out[i..i + 4800]
                        .iter()
                        .flatten()
                        .map(|v| v * v)
                        .sum::<f32>()
                        / 9600.0)
                        .sqrt(),
                )
            };
            let fell = level(0.2 * seconds) - level(0.7 * seconds);
            assert!((24.0..40.0).contains(&fell), "{seconds}: fell by {fell}");
        }
    }

    #[test]
    fn the_limiter_holds_its_top() {
        let mut l = Limiter::new();
        let mut b: Vec<Pair> = (0..48_000)
            .map(|i| [(i as f32 * 0.05).sin() * if i > 20_000 { 3.0 } else { 0.4 }; 2])
            .collect();
        l.run(&mut b, 1.0, 0.8, 0.08);
        assert!(b.iter().flatten().all(|v| v.abs() <= 0.8));
        assert!((b[10_000..12_000].iter().fold(0.0f32, |a, v| a.max(v[0])) - 0.4).abs() < 0.01);
    }
}
