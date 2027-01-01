//! What there is to say to whoever plays: what is being read, how a round went, what failed. The chat of the game shows it and a text
//! file keeps it. Only rules: no video, sound or window.
use std::collections::VecDeque;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Channel {
    #[default]
    System,
    Match,
    Warning,
    Error,
}

impl Channel {
    pub fn name(self) -> &'static str {
        ["System", "Match", "Warning", "Error"][self as usize]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub id: i32,
    pub channel: Channel,
    pub text: String,
    /// When it came.
    pub at: f64,
    /// Still going on.
    pub busy: bool,
}

/// Seconds on the screen with the chat closed: FadeOut of ChatMessageV2.
pub const STAYS: f64 = 4.0;
pub const FADES: f64 = 0.5;
/// As the chat of the game.
pub const MOST: usize = 300;

impl Line {
    /// With the chat closed, from 0 to 1.
    pub fn shown(&self, now: f64) -> f32 {
        let left = (1.0 - (now - self.at - STAYS) / FADES).clamp(0.0, 1.0);
        (left * left * (3.0 - 2.0 * left)) as f32 // the curve of the game is flat at both ends
    }
}

pub struct ChatLog {
    lines: VecDeque<Line>,
    file: Option<PathBuf>,
    next: i32,
}

impl Default for ChatLog {
    fn default() -> Self {
        Self {
            lines: VecDeque::new(),
            file: None,
            next: 1,
        }
    }
}

impl ChatLog {
    /// The oldest first.
    pub fn lines(&self) -> &VecDeque<Line> {
        &self.lines
    }
    /// Id of the newest one; 0 without any.
    pub fn last(&self) -> i32 {
        self.next - 1
    }

    /// From here on, adds every line to this file. One file for every match; past its size it becomes the previous one.
    pub fn keep_in(&mut self, file: &Path) {
        const LARGE: u64 = 1 << 20;
        if std::fs::metadata(file).is_ok_and(|m| m.len() > LARGE) {
            // without it the file only goes on growing
            _ = std::fs::rename(file, file.with_extension("old.log"));
        }
        self.file = Some(file.into());
    }

    pub fn say(&mut self, channel: Channel, text: &str, now: f64, busy: bool) -> i32 {
        let line = Line {
            id: self.next,
            channel,
            text: text.into(),
            at: now,
            busy,
        };
        self.next += 1;
        self.write(&line);
        self.lines.push_back(line);
        if self.lines.len() > MOST {
            self.lines.pop_front();
        }
        self.last()
    }

    /// Other words for what goes on, without showing it again. When it ends it is a new message, at the end, and goes to the file.
    pub fn change(&mut self, id: i32, channel: Channel, text: &str, now: f64, busy: bool) {
        let at = self.lines.iter().position(|l| l.id == id);
        if !busy {
            if let Some(at) = at {
                self.lines.remove(at);
            }
            self.say(channel, text, now, false);
        } else if let Some(at) = at {
            self.lines[at].channel = channel;
            self.lines[at].text = text.into();
        }
    }

    fn write(&self, line: &Line) {
        let Some(file) = &self.file else { return };
        let when = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |t| t.as_secs());
        let open = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(file);
        if let Ok(mut out) = open {
            // what can't be kept was still shown
            _ = writeln!(
                out,
                "{} ({}) {}",
                time_of(when),
                line.channel.name(),
                line.text
            );
        }
    }
}

/// Seconds since 1970 as a date and a time, in UTC.
fn time_of(seconds: u64) -> String {
    let (days, s) = (seconds / 86400, seconds % 86400);
    // from the 1st of March of year 0, where a leap day is the last one of its year
    let z = days + 719_468;
    let era = z / 146_097;
    let of_era = z % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let day = of_year - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = year + era * 400 + (month <= 2) as u64;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_right() {
        assert_eq!(time_of(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(time_of(951_827_696), "2000-02-29 12:34:56 UTC");
        assert_eq!(time_of(1_798_761_599), "2026-12-31 23:59:59 UTC");
    }
}
