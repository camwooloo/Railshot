//! Instruments to choose from. Each is a set of knobs on top of the usual ones.

use super::patch::Patch;
use serde_json::{Value, json};

pub struct Preset {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    knobs: &'static str,
}

const fn p(group: &'static str, name: &'static str, about: &'static str, knobs: &'static str) -> Preset {
    Preset { name, group, about, knobs }
}

#[rustfmt::skip]
pub const PRESETS: &[Preset] = &[
    p("Keys", "piano", "a grand piano", r#"{"kind":"piano","release":0.22,"ring":2.0,"bright":0.5,"touch":0.85}"#),
    p("Keys", "felt-piano", "a soft, close piano with felt on the strings", r#"{"kind":"piano","release":0.3,"ring":1.5,"bright":0.12,"cutoff":2600,"filter":"gentle","touch":0.6}"#),
    p("Keys", "electric-piano", "warm tines, for soul and calm menus", r#"{"kind":"struck","material":"tine","ring":3.2,"hard":0.45,"bright":0.45,"release":0.16,"drive":0.16,"tremble":0.16,"tremble_rate":4.6}"#),
    p("Keys", "organ", "a church organ", r#"{"wave":"sine","second_wave":"triangle","second":0.6,"second_tune":12,"sub":0.5,"voices":3,"detune":5,"attack":0.05,"release":0.25,"touch":0.2,"noise":0.012}"#),
    p("Keys", "music-box", "a music box", r#"{"kind":"struck","material":"comb","ring":1.9,"hard":0.6,"bright":0.6,"release":1.4,"tune":12}"#),
    p("Keys", "celesta", "small glass-like bells, for magic", r#"{"kind":"struck","material":"glass","ring":1.4,"hard":0.28,"bright":0.4,"release":1.0}"#),
    p("Strings", "strings", "a string section, warm and wide", r#"{"kind":"ensemble","voices":7,"detune":11,"spread":0.8,"attack":0.16,"release":0.45,"vibrato":15,"vibrato_rate":5.4,"cutoff":5200,"filter":"gentle","touch":0.8}"#),
    p("Strings", "strings-short", "short, bouncing bows, for chases and tension", r#"{"kind":"ensemble","voices":7,"detune":10,"spread":0.8,"attack":0.012,"decay":0.2,"sustain":0.0,"release":0.12,"cutoff":4200,"filter":"gentle","filter_env":0.8,"filter_decay":0.08,"touch":0.8}"#),
    p("Strings", "cello", "one cello, close and sad", r#"{"kind":"ensemble","voices":2,"detune":3,"spread":0.15,"attack":0.09,"release":0.3,"vibrato":22,"vibrato_rate":5.1,"vibrato_after":0.35,"cutoff":3200,"filter":"gentle","drift":0.3}"#),
    p("Strings", "violin", "one violin", r#"{"kind":"ensemble","voices":1.6,"detune":3,"spread":0.12,"attack":0.07,"release":0.22,"vibrato":26,"vibrato_rate":5.8,"vibrato_after":0.3,"cutoff":7500,"filter":"gentle","drift":0.3}"#),
    p("Strings", "low-strings", "cellos and basses together, heavy", r#"{"kind":"ensemble","voices":8,"detune":12,"spread":0.7,"attack":0.1,"release":0.35,"vibrato":9,"cutoff":2300,"filter":"gentle","drive":0.12}"#),
    p("Plucked", "nylon-guitar", "a soft classical guitar", r#"{"kind":"plucked","ring":2.4,"bright":0.5,"hard":0.3,"pick":0.22,"release":0.18}"#),
    p("Plucked", "steel-guitar", "a bright folk guitar", r#"{"kind":"plucked","ring":4.0,"bright":0.86,"hard":0.62,"pick":0.13,"release":0.2}"#),
    p("Plucked", "electric-guitar", "a guitar through a hot amplifier. Play fifths", r#"{"kind":"plucked","ring":6.0,"bright":0.8,"hard":0.7,"pick":0.1,"release":0.1,"drive":0.8,"cutoff":3800}"#),
    p("Plucked", "harp", "a concert harp", r#"{"kind":"plucked","ring":3.4,"bright":0.62,"hard":0.24,"pick":0.4,"release":1.6}"#),
    p("Plucked", "koto", "a sharp eastern string", r#"{"kind":"plucked","ring":1.9,"bright":0.9,"hard":0.85,"pick":0.06,"release":0.6,"bend":0.35,"bend_time":0.12}"#),
    p("Mallets", "marimba", "warm wooden bars", r#"{"kind":"struck","material":"bars","ring":0.7,"hard":0.3,"bright":0.4,"release":0.5}"#),
    p("Mallets", "vibraphone", "metal bars that shimmer", r#"{"kind":"struck","material":"bars","ring":4.5,"hard":0.35,"bright":0.75,"release":0.4,"tremble":0.35,"tremble_rate":5.2}"#),
    p("Mallets", "tubular-bells", "large church bells", r#"{"kind":"struck","material":"bell","ring":4.0,"hard":0.55,"bright":0.5,"release":3.0}"#),
    p("Mallets", "singing-bowl", "a long, calm bowl", r#"{"kind":"struck","material":"bowl","ring":9.0,"hard":0.25,"bright":0.5,"release":5.0}"#),
    p("Mallets", "glass", "a tapped glass", r#"{"kind":"struck","material":"glass","ring":1.1,"hard":0.75,"bright":0.7,"release":0.9}"#),
    p("Mallets", "timpani", "large orchestra drums with a pitch", r#"{"kind":"struck","material":"skin","ring":1.9,"hard":0.3,"bright":0.35,"release":1.4,"bend":0.6,"bend_time":0.09}"#),
    p("Voices", "choir", "a mixed choir on ah", r#"{"kind":"choir","voices":7,"detune":14,"spread":0.9,"attack":0.28,"release":0.7,"vibrato":17,"vibrato_rate":5.0,"vowel":0.15}"#),
    p("Voices", "dark-choir", "low voices on oh, for ruins and rituals", r#"{"kind":"choir","voices":8,"detune":15,"spread":0.9,"attack":0.35,"release":0.9,"vibrato":12,"vowel":3.2,"cutoff":3500,"filter":"gentle"}"#),
    p("Voices", "solo-voice", "one voice on oo, far away", r#"{"kind":"choir","voices":1.6,"detune":3,"spread":0.1,"attack":0.14,"release":0.4,"vibrato":32,"vibrato_rate":5.5,"vibrato_after":0.3,"vowel":3.7,"drift":0.4}"#),
    p("Winds", "flute", "a breathy flute", r#"{"wave":"triangle","second_wave":"sine","second":0.35,"second_tune":12,"noise":0.045,"attack":0.06,"release":0.14,"cutoff":2600,"filter":"gentle","filter_env":0.6,"filter_decay":0.12,"vibrato":14,"vibrato_rate":5.0,"tremble":0.06,"drift":0.25}"#),
    p("Winds", "brass", "a brass section, for heroes", r#"{"wave":"saw","voices":4,"detune":8,"spread":0.6,"attack":0.045,"release":0.2,"cutoff":900,"filter_env":1.9,"filter_attack":0.07,"filter_decay":1.3,"resonance":0.12,"touch":1.0,"vibrato":6,"bend":-0.4,"bend_time":0.07,"drive":0.12}"#),
    p("Winds", "deep-horns", "low horns that growl, for giants", r#"{"wave":"saw","second_wave":"square","second":0.4,"voices":5,"detune":13,"spread":0.7,"attack":0.09,"release":0.5,"cutoff":380,"filter_env":2.6,"filter_attack":0.18,"filter_decay":2.4,"resonance":0.2,"touch":1.0,"drive":0.4,"bend":-0.7,"bend_time":0.14}"#),
    p("Bass", "deep-bass", "round and low", r#"{"wave":"sine","second_wave":"saw","second":0.35,"cutoff":420,"filter_env":1.2,"filter_decay":0.16,"attack":0.004,"decay":0.4,"sustain":0.8,"release":0.08,"drive":0.22,"mono":true,"drift":0}"#),
    p("Bass", "saw-bass", "wide and growling", r#"{"wave":"saw","second_wave":"square","second":0.5,"second_tune":-12,"sub":0.5,"voices":3,"detune":14,"spread":0.4,"cutoff":520,"resonance":0.25,"filter_env":2.2,"filter_decay":0.22,"release":0.09,"drive":0.35,"mono":true}"#),
    p("Bass", "acid-bass", "a squelching machine that slides", r#"{"wave":"saw","cutoff":320,"resonance":0.72,"filter_env":3.4,"filter_decay":0.18,"decay":0.35,"sustain":0.5,"release":0.05,"drive":0.45,"mono":true,"glide":0.07,"drift":0}"#),
    p("Bass", "wobble-bass", "a bass that talks", r#"{"wave":"saw","second_wave":"square","second":0.6,"second_tune":0.1,"sub":0.6,"voices":3,"detune":18,"cutoff":480,"resonance":0.45,"wobble":1.9,"wobble_rate":4.0,"drive":0.55,"mono":true,"release":0.08}"#),
    p("Bass", "finger-bass", "a bass guitar", r#"{"kind":"plucked","ring":3.0,"bright":0.4,"hard":0.32,"pick":0.2,"release":0.09,"drive":0.12,"cutoff":2200,"filter":"gentle"}"#),
    p("Bass", "808", "a long, low boom that can play melodies", r#"{"wave":"sine","attack":0.001,"decay":1.4,"sustain":0.0,"release":0.18,"bend":19,"bend_time":0.055,"drive":0.38,"mono":true,"glide":0.08,"drift":0}"#),
    p("Leads", "simple", "a plain soft tone to start from", r#"{"wave":"triangle","attack":0.005,"release":0.15}"#),
    p("Leads", "bright-lead", "a big shining lead", r#"{"wave":"saw","voices":7,"detune":19,"spread":0.8,"cutoff":7000,"filter_env":0.7,"attack":0.006,"release":0.2,"vibrato":9,"vibrato_after":0.35}"#),
    p("Leads", "soft-lead", "a singing lead that slides", r#"{"wave":"square","width":0.38,"second_wave":"triangle","second":0.5,"cutoff":2100,"filter_env":0.8,"attack":0.02,"release":0.2,"vibrato":18,"vibrato_after":0.3,"mono":true,"glide":0.06}"#),
    p("Leads", "retro", "an old game console", r#"{"wave":"square","width":0.25,"attack":0.001,"decay":0.12,"sustain":0.6,"release":0.03,"drift":0,"touch":0.4}"#),
    p("Leads", "glass-pluck", "a short, clear drop for fast patterns", r#"{"wave":"sine","fm":2.4,"fm_ratio":3.0,"fm_fade":0.22,"decay":0.5,"sustain":0.0,"release":0.35,"voices":2,"detune":5,"spread":0.7}"#),
    p("Leads", "synth-pluck", "a short, wide pluck", r#"{"wave":"saw","voices":5,"detune":14,"spread":0.8,"cutoff":900,"filter_env":2.8,"filter_decay":0.14,"decay":0.35,"sustain":0.0,"release":0.25,"resonance":0.18}"#),
    p("Pads", "warm-pad", "soft and wide, stays behind everything", r#"{"wave":"saw","second_wave":"triangle","second":0.5,"second_tune":-12,"voices":6,"detune":16,"spread":0.95,"cutoff":850,"attack":0.9,"release":1.6,"wobble":0.35,"wobble_rate":0.11}"#),
    p("Pads", "frozen-pad", "cold, glassy air", r#"{"wave":"sine","fm":1.3,"fm_ratio":4.0,"voices":6,"detune":13,"spread":1.0,"noise":0.03,"attack":1.3,"release":2.6,"tremble":0.2,"tremble_rate":0.23}"#),
    p("Pads", "dark-drone", "something large that sleeps below", r#"{"wave":"saw","second_wave":"saw","second":0.9,"second_tune":7.03,"sub":0.7,"voices":5,"detune":26,"spread":0.9,"cutoff":210,"resonance":0.3,"attack":2.5,"release":3.5,"wobble":1.0,"wobble_rate":0.07,"drive":0.35,"drift":0.6}"#),
    p("Drums", "studio-kit", "a real drum kit", r#"{"kind":"drums","kit":"studio","touch":0.8}"#),
    p("Drums", "electronic-kit", "drum machines, hard and deep", r#"{"kind":"drums","kit":"electronic","touch":0.7}"#),
    p("Drums", "giant-drums", "huge drums for battles", r#"{"kind":"drums","kit":"giant","touch":0.85}"#),
    p("Effects", "boom", "a blow in the chest. Short notes around C1 to C2", r#"{"wave":"sine","attack":0.001,"decay":0.9,"sustain":0.0,"release":0.4,"bend":30,"bend_time":0.16,"drive":0.5,"drift":0}"#),
    p("Effects", "air", "rushing wind around the pitch of the note", r#"{"wave":"noise","filter":"band","cutoff":900,"resonance":0.35,"follow":1.0,"attack":0.05,"release":0.2,"voices":2,"spread":1.0}"#),
    p("Effects", "whoosh", "something large flies past", r#"{"wave":"noise","filter":"band","cutoff":500,"resonance":0.25,"filter_env":2.6,"filter_attack":0.16,"filter_decay":0.35,"attack":0.14,"decay":0.4,"sustain":0.0,"release":0.2,"voices":2,"spread":1.0}"#),
    p("Effects", "riser", "tension that climbs for as long as bend_time", r#"{"wave":"saw","second_wave":"noise","second":0.35,"voices":7,"detune":30,"spread":1.0,"bend":-24,"bend_time":4.0,"attack":2.5,"release":0.15,"cutoff":5000}"#),
    p("Effects", "laser", "falls from very high", r#"{"wave":"saw","voices":2,"detune":12,"bend":38,"bend_time":0.22,"attack":0.001,"decay":0.28,"sustain":0.0,"release":0.05,"cutoff":9000,"resonance":0.3}"#),
    p("Effects", "rubble", "stones that fall and roll", r#"{"kind":"grains","wave":"noise","density":70,"grain":22,"scatter":1.3,"attack":0.002,"decay":0.9,"sustain":0.0,"release":0.2}"#),
    p("Effects", "sparks", "tiny glittering tones", r#"{"kind":"grains","wave":"sine","density":45,"grain":60,"scatter":1.0,"attack":0.01,"decay":0.8,"sustain":0.0,"release":0.4}"#),
    p("Effects", "crackle", "fire, embers or an old record", r#"{"kind":"grains","wave":"noise","density":24,"grain":3,"scatter":1.4,"attack":0.05,"release":0.3}"#),
    p("Effects", "clang", "a heavy piece of metal is hit", r#"{"kind":"struck","material":"metal","ring":1.6,"hard":0.85,"bright":0.6,"release":1.2}"#),
    p("Effects", "shot", "a shot from a rifle between houses. Short notes around A1 to A3", r#"{"kind":"blast","powder":0.55,"crack":0.6,"bark":0.5,"echo":0.35,"place":0.35,"bright":0.55}"#),
    p("Effects", "blast", "an explosion in the open", r#"{"kind":"blast","powder":1.0,"crack":0.0,"bark":0.25,"echo":0.6,"place":0.75,"bright":0.4,"drive":0.4,"tune":-14}"#),
    p("Effects", "latch", "a lock, a bolt or a magazine: small parts that meet", r#"{"kind":"parts","ring":0.03,"hard":0.75,"bright":0.55,"rattle":0.4,"gap":0.016,"body":0.5}"#),
    p("Effects", "stone-hit", "stone on stone", r#"{"kind":"struck","material":"stone","ring":0.09,"hard":0.8,"bright":0.5,"release":0.1}"#),
    p("Effects", "tick", "a small wooden click for menus", r#"{"kind":"struck","material":"bars","ring":0.05,"hard":0.7,"bright":0.5,"release":0.05}"#),
];

fn fields(p: &Preset) -> Value {
    let mut v: Value = serde_json::from_str(p.knobs).unwrap_or_default();
    v["from"] = json!(p.name);
    v
}

pub fn find(name: &str) -> Option<Patch> {
    PRESETS.iter().find(|p| p.name == name).and_then(|p| serde_json::from_value(fields(p)).ok())
}

#[cfg(test)]
pub fn all() -> impl Iterator<Item = (&'static str, Patch)> {
    PRESETS.iter().map(|p| (p.name, find(p.name).unwrap_or_else(|| panic!("the preset {} can't be read", p.name))))
}

/// "piano", or {"preset": "piano", "bright": 0.8}: the preset with the changes on top.
/// Saved instruments say `from` instead, so that settings changed back to the usual ones stay that way.
pub fn resolve(v: &Value) -> Result<Value, String> {
    let name = v.as_str().or(v["preset"].as_str());
    let Some(name) = name.filter(|n| !n.is_empty()) else { return Ok(v.clone()) };
    let Some(p) = PRESETS.iter().find(|p| p.name == name) else {
        return Err(format!("there is no instrument '{name}'. There are: {}", PRESETS.iter().map(|p| p.name).collect::<Vec<_>>().join(", ")));
    };
    let mut all = fields(p);
    for (k, v) in v.as_object().into_iter().flatten().filter(|(k, _)| *k != "preset") {
        all[k] = v.clone();
    }
    Ok(all)
}
