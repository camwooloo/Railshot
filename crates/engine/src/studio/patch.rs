//! An instrument as a set of knobs. The table at the end is the only list of them: the format, the checks,
//! the editor and the guide for AI tools all come from it.

use serde::{Deserialize, Serialize};


macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($item:ident = $text:literal: $about:literal,)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { #[default] $($item,)* }
        impl $name {
            pub const ALL: &[$name] = &[$($name::$item,)*];
            pub fn name(self) -> &'static str {
                match self { $($name::$item => $text,)* }
            }
            pub fn about(self) -> &'static str {
                match self { $($name::$item => $about,)* }
            }
        }
    };
}

choices! {
    /// Where the sound of an instrument comes from.
    Kind {
        Synth = "synth": "waves, noise and FM: basses, leads, pads, organs, lasers, risers",
        Ensemble = "ensemble": "a group of bowed string players, from one cello to an orchestra section",
        Choir = "choir": "singers on a vowel",
        Plucked = "plucked": "a plucked string: guitars, harp, bass",
        Struck = "struck": "something that is hit and rings: bells, marimba, electric piano, glass, stones, metal",
        Piano = "piano": "a grand piano",
        Drums = "drums": "a drum kit. Every drum has its own note",
        Grains = "grains": "many tiny sounds: rubble, fire, rain, sparks, dust",
        Blast = "blast": "a shot or an explosion: a wave of pressure, roaring gas, a blow, and what the walls give back. The note is its size: A2 a rifle, A3 a small pistol, A1 a cannon",
        Parts = "parts": "small parts of a machine that meet: locks, bolts, magazines, switches, buckles. Lower notes are larger parts",
        Sample = "sample": "a sound file from the project's sounds folder, played at any pitch",
    }
}
choices! {
    Wave {
        Saw = "saw": "bright and full",
        Square = "square": "hollow. `width` changes it",
        Triangle = "triangle": "soft",
        Sine = "sine": "pure, and the one to use with fm",
        Noise = "noise": "air",
    }
}
choices! {
    Filter {
        Low = "low": "takes away what is above the cutoff",
        Gentle = "gentle": "the same, less sharply",
        Band = "band": "keeps what is around the cutoff",
        High = "high": "takes away what is below the cutoff",
        Off = "off": "no filter",
    }
}
choices! {
    /// What a struck thing is made of.
    Material {
        Bars = "bars": "wooden bars, as in a marimba",
        Metal = "metal": "a metal plate or pipe",
        Glass = "glass": "glasses and crystal",
        Bell = "bell": "a cast bell",
        Bowl = "bowl": "a singing bowl, very long",
        Tine = "tine": "an electric piano",
        Comb = "comb": "a music box",
        Skin = "skin": "a drum skin",
        Stone = "stone": "stones and blocks",
    }
}
choices! {
    Kit {
        Studio = "studio": "a real kit in a good room",
        Electronic = "electronic": "drum machines, hard and deep",
        Giant = "giant": "huge drums for battles and trailers",
    }
}

/// Which knobs matter for which kinds.
type For = &'static [Kind];
const ANY: For = Kind::ALL;
const SYNTH: For = &[Kind::Synth];
const GROUP: For = &[Kind::Synth, Kind::Ensemble, Kind::Choir];
const RINGS: For = &[Kind::Plucked, Kind::Struck, Kind::Piano, Kind::Drums, Kind::Blast, Kind::Parts];
const TONES: For = &[Kind::Synth, Kind::Ensemble, Kind::Choir, Kind::Plucked, Kind::Struck, Kind::Sample, Kind::Grains];
const GRAINS: For = &[Kind::Grains];
const STRUCK: For = &[Kind::Struck, Kind::Plucked, Kind::Parts];
const BLAST: For = &[Kind::Blast];
const PARTS: For = &[Kind::Parts];
const STRING: For = &[Kind::Plucked];
const VOICES: For = &[Kind::Choir];
const SAMPLE: For = &[Kind::Sample];

pub struct Knob {
    pub group: &'static str,
    pub name: &'static str,
    pub usual: f32,
    pub low: f32,
    pub high: f32,
    /// Equal steps of the knob multiply the value, for pitches and times.
    pub log: bool,
    pub about: &'static str,
    pub kinds: For,
    pub get: fn(&Patch) -> f32,
    pub set: fn(&mut Patch, f32),
}

macro_rules! patch {
    ($($group:literal { $($name:ident for $kinds:ident = $usual:literal, $low:literal to $high:literal $($log:ident)?, $about:literal;)* })*) => {
        #[derive(Clone, Debug, PartialEq, Deserialize)]
        #[serde(default, deny_unknown_fields)]
        pub struct Patch {
            /// The preset it started from. Only a name: all settings are here.
            #[serde(rename = "from")]
            pub preset: String,
            pub kind: Kind,
            pub wave: Wave,
            pub second_wave: Wave,
            pub filter: Filter,
            pub material: Material,
            pub kit: Kit,
            pub file: String,
            /// One note at a time, for leads and basses that slide.
            pub mono: bool,
            $($(pub $name: f32,)*)*
        }

        impl Default for Patch {
            fn default() -> Self {
                Self {
                    preset: String::new(),
                    kind: Kind::default(),
                    wave: Wave::default(),
                    second_wave: Wave::default(),
                    filter: Filter::default(),
                    material: Material::default(),
                    kit: Kit::default(),
                    file: String::new(),
                    mono: false,
                    $($($name: $usual,)*)*
                }
            }
        }

        pub const KNOBS: &[Knob] = &[$($(Knob {
            group: $group,
            name: stringify!($name),
            usual: $usual,
            low: $low,
            high: $high,
            log: patch!(@log $($log)?),
            about: $about,
            kinds: $kinds,
            get: |p| p.$name,
            set: |p, v| p.$name = v,
        },)*)*];
    };
    (@log log) => { true };
    (@log) => { false };
}

patch! {
    "Tone" {
        tune for ANY = 0.0, -48.0 to 48.0, "semitones up or down";
        second for SYNTH = 0.0, 0.0 to 1.0, "how much of the second wave";
        second_tune for SYNTH = 0.0, -36.0 to 36.0, "semitones of the second wave: 12 an octave higher, 7 a fifth, 0.1 for a slow beating";
        width for SYNTH = 0.5, 0.05 to 0.95, "of a square wave. Small is thin and nasal";
        sub for SYNTH = 0.0, 0.0 to 1.0, "a sine wave an octave lower, for weight";
        noise for SYNTH = 0.0, 0.0 to 1.0, "air in the tone";
        fm for SYNTH = 0.0, 0.0 to 12.0, "how strongly a second sine shakes the first one: 1 warm, 3 metallic, 8 harsh. Use with the sine wave";
        fm_ratio for SYNTH = 1.0, 0.1 to 16.0 log, "pitch of the shaking sine: whole numbers sound tuned, others like metal";
        fm_fade for SYNTH = 0.0, 0.0 to 10.0, "seconds until the shaking has died away. 0 keeps it";
        voices for GROUP = 1.0, 1.0 to 9.0, "how many play the same note together. Ensembles and choirs use 5 if it stays at 1";
        detune for GROUP = 12.0, 0.0 to 100.0, "how far apart they are, in hundredths of a semitone";
        spread for GROUP = 0.6, 0.0 to 1.0, "how wide they stand from left to right";
        vowel for VOICES = 0.0, 0.0 to 4.0, "0 ah, 1 eh, 2 ee, 3 oh, 4 oo, and everything between";
    }
    "Body" {
        bright for RINGS = 0.5, 0.0 to 1.0, "how many high tones there are";
        ring for RINGS = 2.0, 0.004 to 30.0 log, "seconds until a middle note has died away. Drums don't use it";
        hard for STRUCK = 0.5, 0.0 to 1.0, "of the mallet or plectrum: 0 felt, 1 steel";
        pick for STRING = 0.18, 0.02 to 0.5, "where the string is plucked: small is thin and close to the end, 0.5 the middle";
        powder for BLAST = 0.5, 0.0 to 1.0, "how much there is to burn: longer, lower and fuller";
        crack for BLAST = 0.5, 0.0 to 1.0, "the tear in the air of something faster than sound. 0 for slow bullets and explosions";
        bark for BLAST = 0.5, 0.0 to 1.0, "the voice of the barrel, in the middle tones";
        echo for BLAST = 0.35, 0.0 to 1.0, "how much the place gives back";
        place for BLAST = 0.35, 0.0 to 1.0, "how large it is: 0 a room, 0.4 between houses, 1 a valley";
        rattle for PARTS = 0.35, 0.0 to 1.0, "how many small touches one knock is made of";
        gap for PARTS = 0.02, 0.0 to 0.6, "seconds over which they are spread";
        body for PARTS = 0.5, 0.0 to 1.0, "the dull sound of what is around it: a hand, a stock, a door";
        density for GRAINS = 60.0, 1.0 to 3000.0 log, "tiny sounds in a second";
        grain for GRAINS = 12.0, 0.5 to 400.0 log, "length of each in thousandths of a second";
        scatter for GRAINS = 1.0, 0.0 to 4.0, "how many octaves their pitches differ up and down";
        root for SAMPLE = 60.0, 0.0 to 127.0, "the note at which the file plays unchanged";
        start for SAMPLE = 0.0, 0.0 to 0.99, "where in the file to begin";
    }
    "Shape" {
        attack for ANY = 0.003, 0.0005 to 20.0 log, "seconds until full strength";
        decay for ANY = 0.3, 0.002 to 30.0 log, "seconds to settle";
        sustain for ANY = 1.0, 0.0 to 1.0, "strength while the note is held. 0 lets it die away by itself";
        release for ANY = 0.15, 0.003 to 20.0 log, "seconds to silence after the note ends. Drums always ring out";
        touch for ANY = 0.7, 0.0 to 1.0, "how much the strength of a note changes its loudness and brightness";
    }
    "Filter" {
        cutoff for ANY = 20000.0, 20.0 to 20000.0 log, "in hertz: 200 dark, 1000 warm, 5000 open";
        resonance for ANY = 0.1, 0.0 to 1.0, "how strongly the cutoff itself is heard: 0.5 sings, 0.9 whistles";
        filter_env for ANY = 0.0, -8.0 to 8.0, "octaves that the cutoff starts higher (or lower) with each note, then comes back";
        filter_attack for ANY = 0.001, 0.0005 to 20.0 log, "seconds until it is there";
        filter_decay for ANY = 0.3, 0.002 to 30.0 log, "seconds until it is back";
        follow for ANY = 0.3, 0.0 to 1.0, "how much higher notes open the filter";
        drive for ANY = 0.0, 0.0 to 1.0, "warmth and dirt";
    }
    "Movement" {
        bend for TONES = 0.0, -60.0 to 60.0, "semitones above (or below) the note where each note begins. 24 with a short time is a drum or laser, -24 with a long one a riser";
        bend_time for TONES = 0.1, 0.002 to 30.0 log, "seconds until it has reached the note";
        vibrato for TONES = 0.0, 0.0 to 200.0, "hundredths of a semitone";
        vibrato_rate for TONES = 5.2, 0.05 to 40.0 log, "times a second";
        vibrato_after for TONES = 0.25, 0.0 to 5.0, "seconds before it comes in";
        wobble for ANY = 0.0, 0.0 to 6.0, "octaves that the cutoff goes up and down";
        wobble_rate for ANY = 0.3, 0.02 to 40.0 log, "times a second";
        tremble for ANY = 0.0, 0.0 to 1.0, "loudness going up and down";
        tremble_rate for ANY = 5.0, 0.05 to 60.0 log, "times a second";
        glide for TONES = 0.0, 0.0 to 5.0, "seconds to slide from the note before. Needs mono";
        drift for TONES = 0.15, 0.0 to 1.0, "small wandering of the pitch, which makes it alive";
    }
}

/// A number as short as it was written: 0.1 and not 0.10000000149.
pub fn short(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(v as f64)
}

/// Only what differs from the usual setting is written down.
impl Serialize for Patch {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(None)?;
        if !self.preset.is_empty() {
            m.serialize_entry("from", &self.preset)?;
        }
        m.serialize_entry("kind", &self.kind)?;
        let words = [
            ("wave", self.wave.name(), Wave::default().name()),
            ("second_wave", self.second_wave.name(), Wave::default().name()),
            ("filter", self.filter.name(), Filter::default().name()),
            ("material", self.material.name(), Material::default().name()),
            ("kit", self.kit.name(), Kit::default().name()),
            ("file", &self.file, ""),
        ];
        for (name, v, usual) in words {
            if v != usual {
                m.serialize_entry(name, v)?;
            }
        }
        if self.mono {
            m.serialize_entry("mono", &true)?;
        }
        for k in KNOBS {
            let v = (k.get)(self);
            if v != k.usual {
                m.serialize_entry(k.name, &short(v))?;
            }
        }
        m.end()
    }
}

impl Patch {
    pub fn check(&self) -> Result<(), String> {
        for k in KNOBS {
            let v = (k.get)(self);
            if !(k.low..=k.high).contains(&v) {
                return Err(format!("instrument.{} must be from {} to {}", k.name, k.low, k.high));
            }
        }
        if self.kind == Kind::Sample {
            crate::assets::plain_name(&self.file).map_err(|_| "a sample needs `file`: the name of a file in the sounds folder without its ending")?;
        }
        Ok(())
    }
}
