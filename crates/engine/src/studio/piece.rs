//! What a piece of music or a sound effect is made of, and how it is written down.
//!
//! Both are the same thing: tracks that play notes on instruments, with effects, through a mixer.
//! A sound effect usually has a tempo of 60, which makes a beat a second long.

use super::dsp;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const MOST_TRACKS: usize = 48;
const MOST_NOTES: usize = 20_000;
/// Seconds. Longer pieces would need a lot of memory while a game runs.
pub const LONGEST: f32 = 600.0;

fn usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Piece {
    pub about: String,
    /// Beats in a minute.
    pub tempo: f32,
    pub beats_in_bar: u32,
    /// Such as "D minor". The editor shows which notes fit.
    pub key: String,
    /// From 0 to 1: how late every second half beat comes.
    #[serde(skip_serializing_if = "usual")]
    pub swing: f32,
    /// The end runs into the start, for music and sounds that go on.
    #[serde(skip_serializing_if = "usual")]
    pub endless: bool,
    /// Beats. Without it a piece ends after its last note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f32>,
    /// A sound that is heard often needs several versions, so that it doesn't get tiring.
    #[serde(skip_serializing_if = "one")]
    pub versions: u32,
    /// How different the versions are, from 0 to 1.
    #[serde(skip_serializing_if = "usual")]
    pub vary: f32,
    /// How loud the finished piece is, in LUFS.
    pub loudness: f32,
    pub room: Room,
    pub echo: Echo,
    pub tracks: Vec<Track>,
    /// Effects on everything together.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub master: Vec<Effect>,
}

fn one(v: &u32) -> bool {
    *v == 1
}

impl Default for Piece {
    fn default() -> Self {
        Self {
            about: String::new(),
            tempo: 120.0,
            beats_in_bar: 4,
            key: "C major".into(),
            swing: 0.0,
            endless: false,
            length: None,
            versions: 1,
            vary: 0.0,
            loudness: -16.0,
            room: Room::default(),
            echo: Echo::default(),
            tracks: vec![],
            master: vec![],
        }
    }
}

/// The room that tracks share through their `room` setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Room {
    /// From 0 (a small room) to 1 (a cathedral).
    pub size: f32,
    /// Seconds until it is silent.
    pub seconds: f32,
    /// From 0 (heavy curtains) to 1 (bare stone).
    pub bright: f32,
    /// Seconds before the room answers. Keeps the instruments in front.
    pub before: f32,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            size: 0.6,
            seconds: 2.4,
            bright: 0.5,
            before: 0.02,
        }
    }
}

/// The echo that tracks share through their `echo` setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Echo {
    pub beats: f32,
    /// How much of each echo comes back, from 0 to 0.95.
    pub again: f32,
    pub bright: f32,
}

impl Default for Echo {
    fn default() -> Self {
        Self {
            beats: 0.75,
            again: 0.4,
            bright: 0.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub instrument: super::patch::Patch,
    /// Decibels.
    pub volume: f32,
    /// -1 is left, 1 is right.
    #[serde(skip_serializing_if = "usual")]
    pub pan: f32,
    #[serde(skip_serializing_if = "usual")]
    pub mute: bool,
    #[serde(skip_serializing_if = "usual")]
    pub solo: bool,
    /// How much goes into the shared room and echo, from 0 to 1.
    #[serde(skip_serializing_if = "usual")]
    pub room: f32,
    #[serde(skip_serializing_if = "usual")]
    pub echo: f32,
    /// Small differences in time and strength, as people play. From 0 to 1.
    #[serde(skip_serializing_if = "usual")]
    pub human: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duck: Option<Duck>,
    pub patterns: BTreeMap<String, Pattern>,
    /// Where the patterns play.
    pub clips: Vec<Clip>,
    /// Settings that change on the way: a name from MOVES, and points of [beat, value].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub moves: BTreeMap<String, Vec<[f32; 2]>>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            name: "Track".into(),
            instrument: Default::default(),
            volume: -6.0,
            pan: 0.0,
            mute: false,
            solo: false,
            room: 0.0,
            echo: 0.0,
            human: 0.0,
            effects: vec![],
            duck: None,
            patterns: BTreeMap::new(),
            clips: vec![],
            moves: BTreeMap::new(),
        }
    }
}

/// Name, smallest and largest value, and what it is.
pub const MOVES: &[(&str, f32, f32, &str)] = &[
    (
        "volume",
        -60.0,
        12.0,
        "decibels on top of the track's volume",
    ),
    ("pan", -1.0, 1.0, "place from left to right, replaces pan"),
    ("room", 0.0, 1.0, "replaces room"),
    ("echo", 0.0, 1.0, "replaces echo"),
    (
        "cutoff",
        20.0,
        20_000.0,
        "replaces the instrument's cutoff, for the slow opening of a sound",
    ),
    ("resonance", 0.0, 1.0, "replaces the instrument's resonance"),
    (
        "pitch",
        -48.0,
        48.0,
        "semitones on top, for slides that go on over several notes. Not for piano",
    ),
];

/// Makes room for another track: quieter each time that one plays a note.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Duck {
    /// Name of the other track.
    pub by: String,
    /// Only for this note, such as "kick".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// From 0 to 1.
    pub amount: f32,
    /// Until it is back.
    pub seconds: f32,
}

impl Default for Duck {
    fn default() -> Self {
        Self {
            by: String::new(),
            note: Some("kick".into()),
            amount: 0.6,
            seconds: 0.25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pattern {
    pub beats: f32,
    pub notes: Vec<Note>,
}

impl Default for Pattern {
    fn default() -> Self {
        Self {
            beats: 4.0,
            notes: vec![],
        }
    }
}

/// Written as [beat, "C4", length in beats, strength from 0 to 1]. C4 is the middle C.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at: f32,
    pub pitch: u8,
    pub long: f32,
    pub strong: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub pattern: String,
    /// The beat where it starts.
    pub at: f32,
    #[serde(default = "once", skip_serializing_if = "one")]
    pub times: u32,
}

fn once() -> u32 {
    1
}

/// One effect with its settings by name. The table in `effects.rs` says which there are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub kind: String,
    #[serde(default, skip_serializing_if = "usual")]
    pub off: bool,
    #[serde(flatten)]
    pub values: BTreeMap<String, f32>,
}

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub fn note_name(pitch: u8) -> String {
    format!("{}{}", NAMES[pitch as usize % 12], pitch as i32 / 12 - 1)
}

/// The number of semitones above C, and what is left of the text.
fn letter(text: &str) -> Option<(i32, &str)> {
    let mut chars = text.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    Some(match rest.chars().next() {
        Some('#') => (base + 1, &rest[1..]),
        Some('b') => (base - 1, &rest[1..]),
        _ => (base, rest),
    })
}

/// "C4", "F#2", "Bb3", the name of a drum such as "kick", or a number.
pub fn read_pitch(text: &str) -> Result<u8, String> {
    let text = text.trim();
    let wrong = || {
        let drums: Vec<_> = super::drums::DRUMS.iter().map(|d| d.name).collect();
        format!(
            "'{text}' is not a note. Use names such as C4, F#2 or Bb3, or for drums {}",
            drums.join(", ")
        )
    };
    // "tom low" and "tom-low" are fine too.
    let same = |d: &&super::drums::Drum| {
        d.name.len() == text.len()
            && d.name
                .bytes()
                .zip(text.bytes())
                .all(|(a, b)| a == b || (a == b'_' && matches!(b, b' ' | b'-')))
    };
    if let Some(d) = super::drums::DRUMS.iter().find(same) {
        return Ok(d.pitch);
    }
    let n = match text.parse::<i32>() {
        Ok(n) => n,
        Err(_) => {
            let (step, rest) = letter(text).ok_or_else(wrong)?;
            step + (rest.parse::<i32>().map_err(|_| wrong())? + 1) * 12
        }
    };
    u8::try_from(n).ok().filter(|n| *n < 128).ok_or_else(wrong)
}

const CHORDS: &[(&str, &[i32])] = &[
    ("", &[0, 4, 7]),
    ("maj", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("min", &[0, 3, 7]),
    ("5", &[0, 7, 12]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
    ("7", &[0, 4, 7, 10]),
    ("m7", &[0, 3, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("mmaj7", &[0, 3, 7, 11]),
    ("9", &[0, 4, 7, 10, 14]),
    ("m9", &[0, 3, 7, 10, 14]),
    ("maj9", &[0, 4, 7, 11, 14]),
    ("add9", &[0, 4, 7, 14]),
    ("madd9", &[0, 3, 7, 14]),
    ("m11", &[0, 3, 7, 10, 14, 17]),
    ("sus2", &[0, 2, 7]),
    ("sus4", &[0, 5, 7]),
    ("7sus4", &[0, 5, 7, 10]),
    ("dim", &[0, 3, 6]),
    ("dim7", &[0, 3, 6, 9]),
    ("m7b5", &[0, 3, 6, 10]),
    ("aug", &[0, 4, 8]),
];

/// The notes of a chord such as "Am7" or "C/E", as steps above C. The second value is the bass.
fn read_chord(text: &str) -> Result<(Vec<i32>, i32), String> {
    let (chord, bass) = text
        .split_once('/')
        .map_or((text, None), |(a, b)| (a, Some(b)));
    let wrong = || {
        format!(
            "'{text}' is not a chord. Use C, Am, F7, Dm7, Gmaj7, Esus4, Bdim, Cadd9, or C/E for another bass"
        )
    };
    let (root, kind) = letter(chord).ok_or_else(wrong)?;
    let steps = CHORDS.iter().find(|c| c.0 == kind).ok_or_else(wrong)?.1;
    let bass = bass
        .map(|b| {
            letter(b)
                .filter(|l| l.1.is_empty())
                .map(|l| l.0)
                .ok_or_else(wrong)
        })
        .transpose()?;
    Ok((
        steps.iter().map(|s| root + s).collect(),
        bass.unwrap_or(root),
    ))
}

/// The steps of a key such as "D minor" that belong to it, from its first note.
pub fn scale(key: &str) -> Option<(i32, &'static [i32])> {
    let (root, kind) = letter(key.trim())?;
    let steps: &[i32] = match kind.trim() {
        "major" | "" => &[0, 2, 4, 5, 7, 9, 11],
        "minor" | "m" => &[0, 2, 3, 5, 7, 8, 10],
        "harmonic minor" => &[0, 2, 3, 5, 7, 8, 11],
        "dorian" => &[0, 2, 3, 5, 7, 9, 10],
        "phrygian" => &[0, 1, 3, 5, 7, 8, 10],
        "lydian" => &[0, 2, 4, 6, 7, 9, 11],
        "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
        "pentatonic" | "major pentatonic" => &[0, 2, 4, 7, 9],
        "minor pentatonic" => &[0, 3, 5, 7, 10],
        _ => return None,
    };
    Some((root.rem_euclid(12), steps))
}

fn rounded(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

impl Serialize for Note {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Written as f64 of the short number, so that 0.1 stays 0.1.
        let n = |v: f32| (rounded(v) as f64 * 1000.0).round() / 1000.0;
        (
            n(self.at),
            note_name(self.pitch),
            n(self.long),
            n(self.strong),
        )
            .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Note {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        read_note(&Value::deserialize(d)?).map_err(D::Error::custom)
    }
}

fn read_note(v: &Value) -> Result<Note, String> {
    let wrong = || {
        format!(
            "{v} is not a note. A note is [beat, \"C4\", length, strength], such as [0, \"C4\", 1, 0.8]"
        )
    };
    let a = v
        .as_array()
        .filter(|a| (2..=4).contains(&a.len()))
        .ok_or_else(wrong)?;
    let n = |i: usize, usual: f32| {
        a.get(i)
            .map_or(Some(usual), |v| v.as_f64().map(|v| v as f32))
            .ok_or_else(wrong)
    };
    let pitch = match &a[1] {
        Value::String(s) => read_pitch(s)?,
        v => v
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .filter(|n| *n < 128)
            .ok_or_else(wrong)?,
    };
    let note = Note {
        at: n(0, 0.0)?,
        pitch,
        long: n(2, 1.0)?,
        strong: n(3, 0.8)?,
    };
    if !(note.at >= 0.0 && note.at < 10_000.0)
        || !(note.long > 0.0 && note.long < 10_000.0)
        || !(0.0..=1.0).contains(&note.strong)
    {
        return Err(format!(
            "{v}: the beat can't be below 0, the length must be above 0, and the strength is from 0 to 1"
        ));
    }
    Ok(note)
}

/// Turn the short ways of writing into plain notes: `steps` for drums, `line` for melodies and `chords`.
fn expand(p: &mut Map<String, Value>) -> Result<(), String> {
    let mut notes: Vec<Note> = vec![];
    let mut end = 0f32;
    let mut used = false;
    let step = p
        .remove("step")
        .map(|s| {
            s.as_f64()
                .filter(|s| *s > 0.0 && *s <= 16.0)
                .ok_or("'step' must be a number of beats")
        })
        .transpose()?;
    if let Some(steps) = p.remove("steps") {
        used = true;
        let step = step.unwrap_or(0.25) as f32;
        for (name, row) in steps
            .as_object()
            .ok_or("'steps' must be like {\"kick\": \"x...x...\"}")?
        {
            let pitch = read_pitch(name)?;
            let row = row
                .as_str()
                .ok_or("a row of steps is a text such as \"x...x...\"")?;
            let mut i = 0;
            for c in row.chars().filter(|c| !c.is_whitespace() && *c != '|') {
                let strong = match c {
                    'X' => Some(1.0),
                    'x' => Some(0.8),
                    'o' => Some(0.5),
                    ',' => Some(0.28),
                    '1'..='9' => c.to_digit(10).map(|d| d as f32 / 9.0),
                    '.' | '-' | '0' | '_' => None,
                    _ => {
                        return Err(format!(
                            "'{c}' in the steps of {name}: use X (hard), x, o (soft), ',' (hardly heard), 1 to 9, and . for nothing"
                        ));
                    }
                };
                if let Some(strong) = strong {
                    notes.push(Note {
                        at: i as f32 * step,
                        pitch,
                        long: step,
                        strong,
                    });
                }
                i += 1;
            }
            end = end.max(i as f32 * step);
        }
    }
    if let Some(line) = p.remove("line") {
        used = true;
        let line = line
            .as_str()
            .ok_or("'line' must be a text such as \"C4:1 E4:0.5 -:0.5 G4+C5:2@0.9\"")?;
        let mut at = 0.0;
        for word in line.split_whitespace().filter(|w| *w != "|") {
            let (word, strong) = word
                .split_once('@')
                .map_or((word, Ok(0.8)), |(a, b)| (a, b.parse::<f32>()));
            let (names, long) = word
                .split_once(':')
                .map_or((word, Ok(1.0)), |(a, b)| (a, b.parse::<f32>()));
            let (Ok(strong), Ok(long)) = (strong, long) else {
                return Err(format!(
                    "'{word}' in the line: write C4:1.5@0.9 for a note of 1.5 beats and its strength"
                ));
            };
            if !(long > 0.0 && long < 1000.0) || !(0.0..=1.0).contains(&strong) {
                return Err(format!(
                    "'{word}' in the line: the length must be above 0, and the strength is from 0 to 1"
                ));
            }
            if names != "-" {
                for name in names.split('+') {
                    notes.push(Note {
                        at,
                        pitch: read_pitch(name)?,
                        long,
                        strong,
                    });
                }
            }
            at += long;
        }
        end = end.max(at);
    }
    let (octave, bass, strum) = (p.remove("octave"), p.remove("bass"), p.remove("strum"));
    if let Some(chords) = p.remove("chords") {
        used = true;
        let chords = chords
            .as_str()
            .ok_or("'chords' must be a text such as \"Am7:4 F:4 C/E:2 G:2\"")?;
        let octave = octave
            .map(|o| {
                o.as_i64()
                    .filter(|o| (0..=8).contains(o))
                    .ok_or("'octave' must be from 0 to 8")
            })
            .transpose()?
            .unwrap_or(4) as i32;
        let (bass, strum) = (
            bass == Some(json!(true)),
            strum.and_then(|s| s.as_f64()).unwrap_or(0.0) as f32,
        );
        let mut at = 0.0;
        let mut before: Option<f32> = None;
        for word in chords.split_whitespace().filter(|w| *w != "|") {
            let (word, strong) = word
                .split_once('@')
                .map_or((word, Ok(0.7)), |(a, b)| (a, b.parse::<f32>()));
            let (name, long) = word
                .split_once(':')
                .map_or((word, Ok(4.0)), |(a, b)| (a, b.parse::<f32>()));
            let (Ok(strong), Ok(long)) = (strong, long) else {
                return Err(format!(
                    "'{word}' in the chords: write Am7:4 for a chord of 4 beats"
                ));
            };
            if !(long > 0.0 && long < 1000.0) || !(0.0..=1.0).contains(&strong) {
                return Err(format!(
                    "'{word}' in the chords: the length must be above 0, and the strength is from 0 to 1"
                ));
            }
            if name != "-" {
                let (steps, low) = read_chord(name)?;
                let base = (octave + 1) * 12;
                // Turn the chord over so that its notes stay close to the chord before, as a pianist would.
                let mut best: Vec<i32> = vec![];
                let mut least = f32::MAX;
                for turn in 0..steps.len() {
                    for shift in [-12, 0, 12] {
                        let mut v: Vec<i32> = steps
                            .iter()
                            .enumerate()
                            .map(|(i, s)| base + s + shift + if i < turn { 12 } else { 0 })
                            .collect();
                        v.sort();
                        let mean = v.iter().sum::<i32>() as f32 / v.len() as f32;
                        let far = (mean - before.unwrap_or(base as f32 + 5.0)).abs()
                            + 0.35 * (mean - (base as f32 + 5.0)).abs();
                        if far < least {
                            (least, best) = (far, v);
                        }
                    }
                }
                before = Some(best.iter().sum::<i32>() as f32 / best.len() as f32);
                if bass {
                    best.insert(0, base - 12 + low.rem_euclid(12));
                }
                for (i, n) in best.iter().enumerate() {
                    let late = (i as f32 * strum).min(long * 0.5);
                    notes.push(Note {
                        at: at + late,
                        pitch: (*n).clamp(0, 127) as u8,
                        long: long - late,
                        strong,
                    });
                }
            }
            at += long;
        }
        end = end.max(at);
    }
    if used {
        if let Some(Value::Array(more)) = p.get("notes") {
            for n in more {
                notes.push(read_note(n)?);
            }
        }
        notes.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.cmp(&b.pitch)));
        p.insert("notes".into(), json!(notes));
        if !p.contains_key("beats") {
            p.insert("beats".into(), json!(end.max(0.25)));
        }
    }
    Ok(())
}

/// Read a piece as an AI tool or a person writes it, with short ways of writing and names of presets.
pub fn read(v: &Value) -> Result<Piece, String> {
    let mut v = v.clone();
    let mut names = vec![];
    for (i, t) in v["tracks"].as_array_mut().into_iter().flatten().enumerate() {
        let t = t.as_object_mut().ok_or("a track must be a set of fields")?;
        if !t.contains_key("name") {
            t.insert("name".into(), json!(format!("Track {}", i + 1)));
        }
        let name = t["name"].as_str().unwrap_or("").to_string();
        let on = |e: String| format!("track '{name}': {e}");
        if let Some(p) = t.get_mut("instrument") {
            *p = super::presets::resolve(p).map_err(on)?;
        }
        if let Some(Value::Object(all)) = t.get_mut("patterns") {
            for (p, value) in all {
                let fields = value
                    .as_object_mut()
                    .ok_or_else(|| on(format!("pattern '{p}' must be a set of fields")))?;
                expand(fields).map_err(|e| on(format!("pattern '{p}': {e}")))?;
            }
        }
        // A track with one pattern and no clips plays it from the start.
        if !t.contains_key("clips")
            && let Some(Value::Object(p)) = t.get("patterns")
            && p.len() == 1
        {
            let clip = json!([{ "pattern": p.keys().next(), "at": 0 }]);
            t.insert("clips".into(), clip);
        }
        names.push(name);
    }
    let piece: Piece = serde_json::from_value(v).map_err(|e| e.to_string())?;
    piece.check()?;
    Ok(piece)
}

/// Change some fields. Tracks are found by name; new names are added, and {"name": .., "delete": true} removes one.
/// A null clears a field. Patterns can be changed one by one.
pub fn change(piece: &Piece, patch: &Value) -> Result<Piece, String> {
    let mut patch = patch
        .as_object()
        .ok_or("'changes' must be a set of fields")?
        .clone();
    let mut v = json!(piece);
    if let Some(tracks) = patch.remove("tracks") {
        let tracks = tracks.as_array().ok_or("'tracks' must be a list")?;
        let all = v["tracks"].as_array_mut().ok_or("internal error")?;
        for t in tracks {
            let name = t["name"]
                .as_str()
                .ok_or("each changed track needs its name")?;
            let mut t = t
                .as_object()
                .ok_or("a track must be a set of fields")?
                .clone();
            let at = all.iter().position(|o| o["name"] == name);
            if t.remove("delete") == Some(json!(true)) {
                all.remove(at.ok_or_else(|| format!("there is no track '{name}'"))?);
                continue;
            }
            if let Some(new) = t.remove("rename") {
                t.insert("name".into(), new);
            }
            match at {
                Some(i) => {
                    // Another preset replaces the whole instrument, and settings beside it go on top.
                    if t.get("instrument")
                        .is_some_and(|p| p.is_string() || !p["preset"].is_null())
                    {
                        all[i].as_object_mut().map(|o| o.remove("instrument"));
                    }
                    // A pattern that brings notes in any form replaces the one it had.
                    for (n, p) in t
                        .get("patterns")
                        .and_then(Value::as_object)
                        .into_iter()
                        .flatten()
                    {
                        if ["steps", "line", "chords", "notes"]
                            .iter()
                            .any(|k| !p[*k].is_null())
                            && let Some(o) = all[i]["patterns"].as_object_mut()
                        {
                            o.remove(n);
                        }
                    }
                    merge(&mut all[i], &Value::Object(t));
                }
                None => all.push(Value::Object(t)),
            }
        }
    }
    merge(&mut v, &Value::Object(patch));
    read(&v)
}

fn merge(old: &mut Value, patch: &Value) {
    match (old, patch) {
        (Value::Object(o), Value::Object(p)) => {
            for (k, v) in p {
                if v.is_null() {
                    o.remove(k);
                } else if let Some(x) = o.get_mut(k).filter(|x| x.is_object() && v.is_object()) {
                    merge(x, v);
                } else {
                    o.insert(k.clone(), v.clone());
                }
            }
        }
        (old, patch) => *old = patch.clone(),
    }
}

fn within(name: &str, v: f32, low: f32, high: f32) -> Result<(), String> {
    (low..=high)
        .contains(&v)
        .then_some(())
        .ok_or_else(|| format!("{name} must be from {low} to {high}"))
}

impl Piece {
    pub fn check(&self) -> Result<(), String> {
        within("tempo", self.tempo, 20.0, 400.0)?;
        within("beats_in_bar", self.beats_in_bar as f32, 1.0, 32.0)?;
        within("swing", self.swing, 0.0, 1.0)?;
        within("versions", self.versions as f32, 1.0, 12.0)?;
        within("vary", self.vary, 0.0, 1.0)?;
        within("loudness", self.loudness, -50.0, -6.0)?;
        within("room.size", self.room.size, 0.0, 1.0)?;
        within("room.seconds", self.room.seconds, 0.1, 20.0)?;
        within("room.bright", self.room.bright, 0.0, 1.0)?;
        within("room.before", self.room.before, 0.0, 0.25)?;
        within("echo.beats", self.echo.beats, 0.05, 8.0)?;
        within("echo.again", self.echo.again, 0.0, 0.95)?;
        within("echo.bright", self.echo.bright, 0.0, 1.0)?;
        if scale(&self.key).is_none() {
            return Err(format!(
                "'{}' is not a key. Use C major, F# minor, D dorian, phrygian, lydian, mixolydian, harmonic minor or pentatonic",
                self.key
            ));
        }
        if self.tracks.len() > MOST_TRACKS {
            return Err(format!("a piece can have {MOST_TRACKS} tracks"));
        }
        if self.endless && self.versions > 1 {
            return Err("an endless piece has one version".into());
        }
        for (i, t) in self.tracks.iter().enumerate() {
            if t.name.trim().is_empty() || self.tracks[..i].iter().any(|o| o.name == t.name) {
                return Err(format!(
                    "every track needs a name of its own, but '{}' is empty or there twice",
                    t.name
                ));
            }
            t.check(self)
                .map_err(|e| format!("track '{}': {e}", t.name))?;
        }
        for e in &self.master {
            super::effects::check(e).map_err(|e| format!("master: {e}"))?;
        }
        let long = self.beats() * 60.0 / self.tempo;
        if long > LONGEST {
            return Err(format!(
                "the piece is {long:.0} seconds long. The most is {LONGEST:.0}"
            ));
        }
        let notes: usize = self
            .tracks
            .iter()
            .flat_map(|t| {
                t.clips.iter().map(|c| {
                    t.patterns.get(&c.pattern).map_or(0, |p| p.notes.len()) * c.times as usize
                })
            })
            .sum();
        if notes > MOST_NOTES {
            return Err(format!(
                "{notes} notes are too many. The most is {MOST_NOTES}"
            ));
        }
        Ok(())
    }

    /// Where the last clip ends, or the length that was set.
    pub fn beats(&self) -> f32 {
        let ends = self.tracks.iter().flat_map(|t| {
            t.clips
                .iter()
                .filter_map(|c| Some(c.at + t.patterns.get(&c.pattern)?.beats * c.times as f32))
        });
        self.length
            .unwrap_or_else(|| ends.fold(0.0, f32::max))
            .max(0.05)
    }
    pub fn seconds(&self) -> f32 {
        self.beats() * 60.0 / self.tempo
    }
    /// Samples in one beat.
    pub fn beat(&self) -> f64 {
        dsp::RATE as f64 * 60.0 / self.tempo as f64
    }
}

impl Track {
    fn check(&self, piece: &Piece) -> Result<(), String> {
        within("volume", self.volume, -80.0, 24.0)?;
        within("pan", self.pan, -1.0, 1.0)?;
        within("room", self.room, 0.0, 1.0)?;
        within("echo", self.echo, 0.0, 1.0)?;
        within("human", self.human, 0.0, 1.0)?;
        self.instrument.check()?;
        for (n, p) in &self.patterns {
            within(
                &format!("the beats of pattern '{n}'"),
                p.beats,
                0.05,
                1024.0,
            )?;
        }
        for c in &self.clips {
            if !self.patterns.contains_key(&c.pattern) {
                return Err(format!(
                    "a clip plays the pattern '{}', which this track doesn't have",
                    c.pattern
                ));
            }
            within("the start of a clip", c.at, 0.0, 10_000.0)?;
            within("the times of a clip", c.times as f32, 1.0, 1000.0)?;
        }
        for e in &self.effects {
            super::effects::check(e)?;
        }
        if let Some(d) = &self.duck {
            within("duck.amount", d.amount, 0.0, 1.0)?;
            within("duck.seconds", d.seconds, 0.02, 4.0)?;
            if d.by == self.name || !piece.tracks.iter().any(|t| t.name == d.by) {
                return Err(format!(
                    "duck.by must be the name of another track, not '{}'",
                    d.by
                ));
            }
            d.note.as_deref().map(read_pitch).transpose()?;
        }
        for (name, points) in &self.moves {
            let m = MOVES.iter().find(|m| m.0 == name).ok_or_else(|| {
                format!(
                    "'{name}' can't change on the way. These can: {}",
                    MOVES.iter().map(|m| m.0).collect::<Vec<_>>().join(", ")
                )
            })?;
            for p in points {
                within(&format!("moves.{name}"), p[1], m.1, m.2)?;
            }
            if points.windows(2).any(|w| w[0][0] > w[1][0])
                || points.iter().any(|p| !p[0].is_finite())
            {
                return Err(format!(
                    "the points of moves.{name} must be in the order of their beats"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_can_be_written_in_short_ways() {
        let p = read(&json!({ "tempo": 100, "tracks": [
            { "name": "Drums", "instrument": "studio-kit", "patterns": { "a": { "steps": { "kick": "X...x...", "snare": "....|x..," } } } },
            { "name": "Lead", "instrument": { "preset": "music-box", "ring": 2.0 }, "patterns": { "a": { "line": "C4:1 -:0.5 E4+G4:0.5@0.9" } } },
            { "name": "Keys", "instrument": "piano", "patterns": { "a": { "chords": "Am7:2 F/A:2", "bass": true } } },
        ] })).unwrap();
        let drums = &p.tracks[0].patterns["a"];
        assert_eq!((drums.beats, drums.notes.len()), (2.0, 4));
        assert_eq!(
            drums.notes[0],
            Note {
                at: 0.0,
                pitch: 36,
                long: 0.25,
                strong: 1.0
            }
        );
        let lead = &p.tracks[1].patterns["a"];
        assert_eq!(
            lead.notes
                .iter()
                .map(|n| (n.at, n.pitch))
                .collect::<Vec<_>>(),
            [(0.0, 60), (1.5, 64), (1.5, 67)]
        );
        let keys = &p.tracks[2].patterns["a"];
        assert_eq!(keys.notes.len(), 5 + 4);
        assert!(
            keys.notes
                .iter()
                .any(|n| n.at == 2.0 && n.pitch % 12 == 9 && n.pitch < 60)
        );
        assert_eq!((p.beats(), p.tracks[0].clips.len()), (4.0, 1));
        // What is saved reads back the same.
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Piece>(&text).unwrap(), p);
    }

    #[test]
    fn single_things_can_be_changed() {
        let p = read(&json!({ "tracks": [
            { "name": "Bass", "instrument": "deep-bass", "volume": -8, "patterns": { "a": { "line": "C2:4" }, "b": { "line": "F2:4" } }, "clips": [{ "pattern": "a", "at": 0 }] },
            { "name": "Pad", "instrument": "warm-pad" },
        ] })).unwrap();
        let q = change(
            &p,
            &json!({ "tempo": 90, "tracks": [
            { "name": "Bass", "volume": -3, "patterns": { "a": { "line": "D2:2 E2:2" } } },
            { "name": "Pad", "delete": true },
            { "name": "Bells", "instrument": "music-box" },
        ] }),
        )
        .unwrap();
        assert_eq!(
            (q.tempo, q.tracks.len(), q.tracks[0].volume),
            (90.0, 2, -3.0)
        );
        assert_eq!(q.tracks[0].patterns["a"].notes.len(), 2);
        assert_eq!(q.tracks[0].patterns["b"], p.tracks[0].patterns["b"]);
        assert_eq!(q.tracks[0].instrument, p.tracks[0].instrument);
        for wrong in [
            json!({ "tempo": 9000 }),
            json!({ "colour": 1 }),
            json!({ "key": "H major" }),
            json!({ "tracks": [{ "name": "Bass", "clips": [{ "pattern": "z", "at": 0 }] }] }),
            json!({ "tracks": [{ "name": "Bass", "instrument": "no such thing" }] }),
            json!({ "tracks": [{ "name": "Bass", "instrument": { "cutof": 3 } }] }),
            json!({ "tracks": [{ "name": "Bass", "effects": [{ "kind": "drive", "amuont": 3 }] }] }),
            json!({ "tracks": [{ "name": "Bass", "patterns": { "a": { "line": "H4:1" } } }] }),
            json!({ "tracks": [{ "name": "Bass", "duck": { "by": "Nobody" } }] }),
        ] {
            assert!(change(&p, &wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn names_of_notes_go_both_ways() {
        for p in 0..128u8 {
            assert_eq!(read_pitch(&note_name(p)).unwrap(), p);
        }
        assert_eq!(
            (
                read_pitch("C4").unwrap(),
                read_pitch("Bb3").unwrap(),
                read_pitch("60").unwrap()
            ),
            (60, 58, 60)
        );
        assert!(
            read_pitch("C").is_err() && read_pitch("X4").is_err() && read_pitch("C99").is_err()
        );
    }
}
