//! What AI tools read before they make music or sound effects. The lists in it come from the tables that the engine
//! itself uses, so that they are never out of date.

use super::effects::KINDS;
use super::patch::{Filter, KNOBS, Kind, Kit, Material, Wave};
use super::piece::MOVES;
use super::presets::PRESETS;
use std::fmt::Write;

const GUIDE: &str = r#"MUSIC AND SOUND EFFECTS
A piece is a set of tracks that play notes on instruments, with effects, through a mixer. Music and sound effects are the same thing.
The engine works everything out itself: there are no recordings and no licences to mind. write_sound saves a piece as sounds/NAME.json.
Then it plays by its name: sound("NAME") or music("NAME") in scripts, or as `music` in the scene's sound settings.

HOW TO WORK
1. Say in one sentence what the player should feel. Choose tempo, key, instruments and form for that.
2. write_sound with everything in one call. The answer has measurements, warnings and a picture: the wave above, and below it
   which pitches are heard when, from 20 Hz at the bottom to 20000 Hz at the top.
3. Fix what the warnings and numbers say with change_sound, which needs only what is different. Repeat until it is right.
   You can't hear it, so use the numbers, and tell the person that their ears decide.
Look at a finished piece first with read_sound: "ember-ruins" for music, "magic-blast", "heavy-impact" or "level-up" for effects.

A PIECE
{"about": "...", "tempo": 90, "key": "D minor", "beats_in_bar": 4, "endless": true, "loudness": -16,
 "room": {"size": 0.7, "seconds": 2.8, "bright": 0.45, "before": 0.02}, "echo": {"beats": 0.75, "again": 0.4, "bright": 0.4},
 "tracks": [
  {"name": "Piano", "instrument": "felt-piano", "volume": -4, "pan": -0.1, "room": 0.3, "echo": 0.1, "human": 0.3,
   "patterns": {"a": {"line": "D4:1 F4:0.5 A4:0.5 D5:2@0.9 | -:1 C5:1 A4:2"}, "b": {"chords": "Dm:4 Bb:4 F/A:4 C:4", "octave": 4}},
   "clips": [{"pattern": "a", "at": 0, "times": 2}, {"pattern": "b", "at": 16}]},
  {"name": "Drums", "instrument": {"preset": "studio-kit", "drive": 0.1}, "volume": -3,
   "patterns": {"a": {"steps": {"kick": "X.....x.X.......", "snare": "....X.......X..o", "hat": "x,o,x,o,x,o,x,oo"}}},
   "clips": [{"pattern": "a", "at": 0, "times": 8}],
   "effects": [{"kind": "compressor", "threshold": -16, "ratio": 3}]}],
 "master": [{"kind": "width", "amount": 1.2}]}
Everything is optional except the tracks. Beats count from 0. Without `clips`, a track with one pattern plays it once from the start.
notes      [[beat, "C4", length, strength 0 to 1], ...]. C4 is the middle C. Sharps are C#4, flats Bb3. Drums go by name
line       one after another: NOTE:BEATS@STRENGTH, "-" is a rest, "E4+G4:2" together. | is only for the eye
chords     Dm:4 for four beats. Kinds: m 5 6 m6 7 m7 maj7 mmaj7 9 m9 maj9 add9 madd9 m11 sus2 sus4 7sus4 dim dim7 m7b5 aug, /E for another bass.
           They lie close to each other by themselves. "octave" 4, "bass": true adds the root below, "strum": 0.03 one string after another
steps      drums on a grid, "step" 0.25 beats each: X hard, x, o soft, "," hardly heard, 1 to 9, . nothing
endless    the end runs into the start without a seam. "length" in beats fixes where. Use it for music, engines, portals, places
versions   3 to 5 for sounds that are heard often, with "vary" 0.1 to 0.3. The game picks one each time
swing      0 to 1.   human  0.1 to 0.4 makes players of machines
volume     decibels: 0 as it is, -6 half as strong.   room and echo: how much goes into the ones that all tracks share
duck       {"by": "Drums", "note": "kick", "amount": 0.6, "seconds": 0.25}: quieter each time that track plays, for a clear bass
moves      settings that change on the way, as points of [beat, value]: {"cutoff": [[0, 300], [16, 8000]], "volume": [[0, -20], [8, 0]]}
loudness   of the finished piece in LUFS: music -16, battle music -14, strong effects -12 to -14, usual effects -17, buttons -20 to -23.
           The engine reaches it by itself, so track volumes only decide the balance between tracks

MUSIC THAT WORKS
- Form: 8 bars that are repeated need a second 8 that differ. For a game, 32 to 64 bars that grow: few instruments, then more, then all.
  End so that the first bar follows well. Give the parts very different loudness: 5 to 8 dB between the calm and the full one.
- One melody that can be sung: steps more than jumps, a rhythm that comes back, long notes on strong beats, a rest to breathe,
  its highest note only once. Bring it back on another instrument or an octave higher rather than writing a new one.
- Chords: dark Dm Bb F C or Dm Gm Bb A. Heroic Em C G D. Calm Cmaj7 Am7 Fmaj7 G6. Mystery Am F Dm E. Wonder F G Em Am with lydian.
- Layers: a bass on the roots (octave 1 or 2), chords in octave 3 or 4, movement such as arpeggios, melody in octave 4 to 6, drums.
  Each needs its own place: the bass alone below 120 Hz (cut_low on all others at 100 to 250), only one thing at a time in front.
- Strength is what makes it alive: vary it within every bar. Never write all notes with the same one.
- Wide: bass, kick, snare and melody in the middle, others at -0.4 to 0.4, pads and strings with room 0.3 to 0.5.
- Tempo: exploring 70 to 90, tension 100 to 120 with short strings, battle 130 to 160, puzzles 90 to 110, menus 60 to 80.

SOUND EFFECTS THAT SATISFY
Use tempo 60, so that a beat is a second. Build each of layers that start together, within 10 ms:
  1. a click or crack of 5 to 30 ms that says when (tick, stone-hit, a clap from electronic-kit)
  2. a body that says what it is (boom, clang, glass, whoosh, brass)
  3. weight below 100 Hz for anything big (boom at C1 to G1, with bend 12 to 30 and a short bend_time)
  4. a tail that says where, and lets go slowly (rubble, sparks, crackle, room)
- Falling pitch is heavy and final, rising pitch is a reward or a question. Rewards are in tune: a fifth, a sixth, an octave.
- Before something big, a short rise or a tenth of a second of silence makes it bigger.
- Things that happen all the time must be short, soft and without low weight. Rare things may be long and rich.
- A whoosh is noise whose filter opens and closes: filter_env 2 to 3, filter_attack for the way there, filter_decay for the way back.
- magic: glass and sparks with much room. metal: clang with a low ring. fire: air through a low filter with tremble, and crackle.
  A machine: a low saw with tremble. Explosion: air with filter_env 4 and drive, plus rubble. Creature: saw through a choir vowel with wobble.

READING THE NUMBERS
balance_db   the share of each range. Full music: sub -8 to -12, bass -4 to -7, warmth -5 to -8, middle -6 to -9, presence -12 to -17,
             clarity -18 to -26, air -24 to -34. Too much warmth is muddy, too little presence is dull
loudness_of_tracks   what stands in front. The melody should lead by 2 to 4. What is 20 below the whole is only felt, 30 is lost
held_back_db   more than 6 sounds flat: turn down the loudest hits or `loudness`
width   0 is the middle only, 0.15 to 0.4 is a good size

CHANGING A PIECE
change_sound takes only what differs. Tracks are found by name, and new names are added:
{"tempo": 96, "tracks": [{"name": "Piano", "volume": -8, "patterns": {"b": {"line": "..."}}}, {"name": "Old", "delete": true}, {"name": "A", "rename": "B"}]}
Lists such as clips and effects are replaced as a whole. null clears a field. undo: true takes the last change back.
"#;

pub fn guide() -> String {
    let mut g = String::from(GUIDE);
    let _ = writeln!(
        g,
        "\nINSTRUMENTS   \"instrument\": \"harp\", or {{\"preset\": \"harp\", \"ring\": 5, \"cutoff\": 3000}} to change some of its settings"
    );
    let mut group = "";
    for p in PRESETS {
        if p.group != group {
            group = p.group;
            let _ = write!(g, "\n{group}: ");
        } else {
            g.push_str("; ");
        }
        let _ = write!(g, "{} ({})", p.name, p.about);
    }
    let drums: Vec<&str> = super::drums::DRUMS.iter().map(|d| d.name).collect();
    let _ = writeln!(g, "\nDrums on the kits: {}", drums.join(" "));

    let _ = writeln!(
        g,
        "\nSETTINGS OF AN INSTRUMENT   name lowest..highest (usual): what it does [only for these kinds]"
    );
    fn words<T: Copy>(
        g: &mut String,
        name: &str,
        all: &[T],
        of: fn(T) -> (&'static str, &'static str),
    ) {
        let list: Vec<String> = all
            .iter()
            .map(|x| of(*x))
            .map(|(n, a)| format!("{n} ({a})"))
            .collect();
        let _ = writeln!(g, "{name}: {}", list.join("; "));
    }
    words(&mut g, "kind", Kind::ALL, |x| (x.name(), x.about()));
    words(&mut g, "wave, second_wave", Wave::ALL, |x| {
        (x.name(), x.about())
    });
    words(&mut g, "filter", Filter::ALL, |x| (x.name(), x.about()));
    words(&mut g, "material [struck]", Material::ALL, |x| {
        (x.name(), x.about())
    });
    words(&mut g, "kit [drums]", Kit::ALL, |x| (x.name(), x.about()));
    g.push_str("mono: true plays one note at a time, for leads and basses that slide\nfile [sample]: a sound file in the sounds folder, without its ending\n");
    for k in KNOBS {
        let kinds: Vec<&str> = k.kinds.iter().map(|k| k.name()).collect();
        let only = if kinds.len() == Kind::ALL.len() {
            String::new()
        } else {
            format!(" [{}]", kinds.join(" "))
        };
        let _ = writeln!(
            g,
            "{} {}..{} ({}): {}{only}",
            k.name, k.low, k.high, k.usual, k.about
        );
    }

    let _ = writeln!(
        g,
        "\nEFFECTS   {{\"kind\": \"eq\", \"cut_low\": 150, \"mid\": -3}} in the `effects` of a track or in `master`, one after another"
    );
    for k in KINDS {
        let _ = writeln!(g, "{}: {}", k.name, k.about);
        for s in k.settings {
            let _ = writeln!(
                g,
                "  {} {}..{} ({}): {}",
                s.name, s.low, s.high, s.usual, s.about
            );
        }
    }
    let _ = writeln!(g, "\nMOVES");
    for m in MOVES {
        let _ = writeln!(g, "{} {}..{}: {}", m.0, m.1, m.2, m.3);
    }
    g
}

#[cfg(test)]
mod tests {
    /// The example in the guide has to work as it is written.
    #[test]
    fn the_example_is_a_piece() {
        let from = super::GUIDE.find("{\"about\"").unwrap();
        let mut all = serde_json::Deserializer::from_str(&super::GUIDE[from..])
            .into_iter::<serde_json::Value>();
        let p = crate::studio::piece::read(&all.next().unwrap().unwrap()).unwrap();
        assert_eq!((p.tracks.len(), p.beats()), (2, 32.0));
        assert!(super::guide().len() < 24_000, "{}", super::guide().len());
    }
}
