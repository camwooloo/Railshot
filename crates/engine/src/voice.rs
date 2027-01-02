//! Voice lines: what somebody says at a moment, as sounds from the project with their words. One voice is a file `voices/NAME.json`.
//! Games ask for a moment, such as "reload", and get one of its lines, never the same twice in a row.

use crate::kept::Kept;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Moments that ready-made scripts ask for. A game may ask for any other word.
pub const USUAL: [(&str, &str); 8] = [
    ("draw", "takes out a weapon"),
    ("look", "looks at it"),
    ("reload", "reloads"),
    ("empty", "has no rounds left"),
    ("knock-out", "knocks somebody out"),
    ("streak", "has knocked out three or more in a row"),
    ("last", "knocks out the last one"),
    ("hurt", "gets hurt"),
];
const SCREEN: &str = "voice-line";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Line {
    /// A recording in the folder sounds or a piece from the studio, without its ending.
    pub sound: String,
    /// What is said. Shown below on the screen.
    pub words: String,
    /// How often this one is chosen compared with the others.
    pub often: f32,
    pub volume: f32,
    /// How long the words stay.
    pub seconds: f32,
}
impl Default for Line {
    fn default() -> Self {
        Self {
            sound: String::new(),
            words: String::new(),
            often: 1.0,
            volume: 1.0,
            seconds: 2.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Voice {
    pub about: String,
    /// Who speaks, in front of the words.
    pub who: String,
    pub volume: f32,
    pub pitch: f32,
    /// Seconds before this voice says something again.
    pub gap: f32,
    /// How likely it is that something is said at all, for moments that come often: {"reload": 0.5}.
    pub chance: BTreeMap<String, f32>,
    pub lines: BTreeMap<String, Vec<Line>>,
}
impl Default for Voice {
    fn default() -> Self {
        Self {
            about: String::new(),
            who: String::new(),
            volume: 1.0,
            pitch: 1.0,
            gap: 3.0,
            chance: BTreeMap::new(),
            lines: BTreeMap::new(),
        }
    }
}

impl Kept for Voice {
    const FOLDER: &'static str = "voices";
    const ONE: &'static str = "voice";
    fn ready() -> &'static [(&'static str, &'static str)] {
        &[("pocket-robot", include_str!("voices/pocket-robot.json"))]
    }
    fn check(&self) -> Result<(), String> {
        let fits = |what: &str, v: f32, a: f32, b: f32| {
            if (a..=b).contains(&v) {
                Ok(())
            } else {
                Err(format!("{what} goes from {a} to {b}"))
            }
        };
        fits("volume", self.volume, 0.0, 4.0)?;
        fits("pitch", self.pitch, 0.5, 2.0)?;
        fits("gap", self.gap, 0.0, 120.0)?;
        for (k, v) in &self.chance {
            fits(&format!("the chance of {k}"), *v, 0.0, 1.0)?;
        }
        for (moment, lines) in &self.lines {
            if moment.is_empty() || lines.len() > 40 {
                return Err(format!(
                    "'{moment}': a moment needs a name and can have 40 lines at most"
                ));
            }
            for (i, l) in lines.iter().enumerate() {
                if l.sound.is_empty() && l.words.is_empty() {
                    return Err(format!(
                        "{moment}, line {i}: it needs a sound, words or both"
                    ));
                }
                if l.words.chars().count() > 300 {
                    return Err(format!("{moment}, line {i}: the words are too long"));
                }
                fits(&format!("{moment}, line {i}: often"), l.often, 0.0, 100.0)?;
                fits(&format!("{moment}, line {i}: volume"), l.volume, 0.0, 4.0)?;
                fits(
                    &format!("{moment}, line {i}: seconds"),
                    l.seconds,
                    0.2,
                    30.0,
                )?;
            }
        }
        Ok(())
    }
}

impl Voice {
    pub fn facts(&self) -> Value {
        json!({ "about": self.about, "moments": self.lines.iter().map(|(k, l)| (k.clone(), json!(l.len()))).collect::<serde_json::Map<_, _>>() })
    }
}

/// Who has said what in the running game.
#[derive(Default)]
pub struct Talk {
    root: PathBuf,
    voices: HashMap<String, Arc<Voice>>,
    last: HashMap<(String, String), usize>,
    free_at: HashMap<String, f32>,
    /// When the words on the screen go.
    until: Option<f32>,
}
/// What is to be heard.
pub struct Said {
    pub sound: Option<(String, f32, f32)>,
    pub words: String,
}
impl Talk {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.into(),
            ..Default::default()
        }
    }
    fn voice(&mut self, name: &str) -> Result<Arc<Voice>, String> {
        if let Some(v) = self.voices.get(name) {
            return Ok(v.clone());
        }
        let v = crate::kept::load::<Voice>(&self.root, name)?;
        self.voices.insert(name.into(), v.clone());
        Ok(v)
    }
    /// One line for this moment. Nothing if there is none, if the voice is still speaking, or if it keeps quiet this time.
    pub fn say(
        &mut self,
        name: &str,
        moment: &str,
        now: f32,
        dice: [f32; 2],
        always: bool,
    ) -> Result<Option<Said>, String> {
        let v = self.voice(name)?;
        let Some(lines) = v.lines.get(moment).filter(|l| !l.is_empty()) else {
            return Ok(None);
        };
        if !always
            && (self.free_at.get(name).is_some_and(|t| now < *t)
                || dice[0] >= v.chance.get(moment).copied().unwrap_or(1.0))
        {
            return Ok(None);
        }
        let key = (name.to_string(), moment.to_string());
        let before = self.last.get(&key).copied().filter(|_| lines.len() > 1);
        let weight = |i: usize, l: &Line| if Some(i) == before { 0.0 } else { l.often };
        let mut left = dice[1]
            * lines
                .iter()
                .enumerate()
                .map(|(i, l)| weight(i, l))
                .sum::<f32>();
        let i = lines
            .iter()
            .enumerate()
            .position(|(i, l)| {
                left -= weight(i, l);
                left < 0.0
            })
            .or((0..lines.len()).rev().find(|i| Some(*i) != before))
            .unwrap_or(0);
        self.last.insert(key, i);
        let l = &lines[i];
        self.free_at.insert(name.into(), now + v.gap.max(l.seconds));
        if !l.words.is_empty() {
            self.until = Some(now + l.seconds);
        }
        let sound = (!l.sound.is_empty()).then(|| (l.sound.clone(), v.volume * l.volume, v.pitch));
        Ok(Some(Said {
            sound,
            words: l.words.clone(),
        }))
    }
    pub fn who(&self, name: &str) -> String {
        self.voices
            .get(name)
            .map(|v| v.who.clone())
            .unwrap_or_default()
    }
    /// The words go when their time is over.
    pub fn step(&mut self, now: f32, menus: &mut crate::menu::run::Menus) {
        if self.until.is_some_and(|t| now >= t) {
            self.until = None;
            menus.hide(SCREEN);
        }
    }
    pub fn show(who: &str, words: &str, menus: &mut crate::menu::run::Menus) -> Result<(), String> {
        menus.set("voice_who", who.into());
        menus.set("voice_words", words.into());
        menus.show(SCREEN)
    }
}

pub fn guide() -> String {
    format!(
        "A voice is a file voices/NAME.json with the lines that somebody says, sorted by moment. write_skin with \"kind\": \"voice\" makes one and change_skin changes parts of it.
  {{\"about\": \"who it is\", \"who\": \"Mira\", \"volume\": 1, \"pitch\": 1, \"gap\": 3, \"chance\": {{\"reload\": 0.4}},
   \"lines\": {{\"reload\": [{{\"sound\": \"mira-reload-1\", \"words\": \"New magazine!\"}}, {{\"sound\": \"mira-reload-2\", \"words\": \"One moment!\", \"often\": 0.5}}]}}}}
  sound    a recording in the project's folder sounds (wav, ogg, mp3 or flac) or a piece from the studio, without the ending. Only words is fine too
  words    shown at the bottom of the screen for `seconds` (2)
  often    how often a line is chosen compared with the others. The same line never comes twice in a row
  gap      seconds before this voice speaks again. chance: how likely a moment is to be spoken at all, 0 to 1
Moments that the ready-made weapons ask for: {}. A game can use any other word.
In a script: voice(\"mira\", \"reload\") says a line for the player. voice(\"mira\", \"hello\", {{at = self.position, always = true}}) lets it come from a place, and
speaks even if the last line was just said. It gives back the words, or nil if nothing was said.
The player's own voice with weapons: {{\"op\": \"weapons\", \"list\": [\"rifle\"], \"voice\": \"mira\"}}.
Only use recordings that the person made or may use, and never the voice of somebody who hasn't agreed to it.",
        USUAL.map(|u| format!("{} ({})", u.0, u.1)).join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_line_comes_twice_and_a_voice_waits_for_itself() {
        let mut t = Talk::new(Path::new("none"));
        let v = crate::kept::load::<Voice>(Path::new("none"), "pocket-robot").unwrap();
        assert!(
            v.lines.len() >= 6
                && v.lines
                    .values()
                    .flatten()
                    .all(|l| (crate::sound::info(&l.sound).is_some()
                        || crate::studio::ready(&l.sound).is_some())
                        && !l.words.is_empty())
        );
        let mut before = String::new();
        for i in 0..30 {
            let s = t
                .say(
                    "pocket-robot",
                    "knock-out",
                    i as f32 * 20.0,
                    [0.0, (i as f32 * 0.37) % 1.0],
                    false,
                )
                .unwrap()
                .unwrap();
            assert_ne!(s.words, before);
            before = s.words;
            assert!(
                t.say(
                    "pocket-robot",
                    "knock-out",
                    i as f32 * 20.0 + 0.5,
                    [0.0, 0.5],
                    false
                )
                .unwrap()
                .is_none()
            );
        }
        assert!(
            t.say("pocket-robot", "knock-out", 580.5, [0.0, 0.5], true)
                .unwrap()
                .is_some()
        );
        assert!(
            t.say("pocket-robot", "nothing", 900.0, [0.0, 0.5], true)
                .unwrap()
                .is_none()
                && t.say("nobody", "x", 0.0, [0.0; 2], true).is_err()
        );
    }
}
