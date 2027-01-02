//! A whole drill in a line of text, to send to a friend in any chat: nothing else is needed on either side.
//!
//! TAG, the version, "-" and, in base 64: how many bytes the drill has, their sum and the drill. The places are written as the way from the
//! one before, in tenths of a centimeter, so that most of them take few letters. Base 64 is the common one, with + and /, since the chats
//! take _ and * for bold and italic.
use crate::drills::plan::{DrillPlan, DrillSpot, OpenWay};
use crate::math::*;
use crate::spike::SpikeSpot;

const TAG: &str = "VALDRILL";
/// 2: bots that stand still. What has none is still written as the first one, for older versions.
const VERSION: i32 = 2;
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const COORDINATE: f32 = 10.0;
const ANGLE: f32 = 1000.0;
const SECONDS: f32 = 100.0;
const FARTHEST: f32 = 1e6;
const LONGEST_TITLE: usize = 63;
const LONGEST_MAP: usize = 32;
const DEFENSE: u64 = 1;
const PLANTED: u64 = 2;
const STILL: u64 = 4;
/// Over the weapon.
const CROUCHED: u8 = 32;
const OPENS: u8 = 64;
const WAYS: usize = OpenWay::ALL.len();

fn sum_of(bytes: &[u8]) -> u32 {
    bytes.iter().fold(2_166_136_261, |h, &c| {
        (h ^ c as u32).wrapping_mul(16_777_619)
    })
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
    last: Vec3,
}

impl Writer {
    fn count(&mut self, mut v: u64) {
        while v > 127 {
            self.bytes.push((v & 127 | 128) as u8);
            v >>= 7;
        }
        self.bytes.push(v as u8);
    }
    fn number(&mut self, v: f32, scale: f32) {
        let n = (v as f64 * scale as f64).round() as i64;
        self.count((n << 1 ^ n >> 63) as u64);
    }
    fn text(&mut self, s: &str) {
        self.count(s.len() as u64);
        self.bytes.extend(s.as_bytes());
    }
    /// Rounded before the subtraction: the error does not add up along the way.
    fn place(&mut self, v: Vec3) {
        let tenths = |c: f32| (c * COORDINATE).round();
        let now = vec3(tenths(v.x), tenths(v.y), tenths(v.z));
        let d = now - self.last;
        for d in [d.x, d.y, d.z] {
            self.number(d, 1.0);
        }
        self.last = now;
    }
}

/// Everything in it gives `None` when what it reads is short, or can't be.
struct Reader<'a> {
    bytes: &'a [u8],
    last: Vec3,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            last: Vec3::default(),
        }
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (now, rest) = self.bytes.split_at_checked(n)?;
        self.bytes = rest;
        Some(now)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn count(&mut self, most: u64) -> Option<u64> {
        let mut v = 0;
        for shift in (0..=56).step_by(7) {
            let b = self.byte()?;
            v |= ((b & 127) as u64) << shift;
            if b < 128 {
                return (v <= most).then_some(v);
            }
        }
        None
    }
    fn number(&mut self, scale: f32) -> Option<f32> {
        let v = self.count(u64::MAX)?;
        Some((((v >> 1) as i64 ^ -((v & 1) as i64)) as f64 / scale as f64) as f32)
    }
    fn text(&mut self, most: usize) -> Option<String> {
        let n = self.count(most as u64)? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn place(&mut self) -> Option<Vec3> {
        let by = vec3(self.number(1.0)?, self.number(1.0)?, self.number(1.0)?);
        self.last = self.last + by;
        let v = self.last * (1.0 / COORDINATE);
        [v.x, v.y, v.z]
            .iter()
            .all(|c| c.abs() < FARTHEST)
            .then_some(v)
    }
}

fn read_plan(bytes: &[u8]) -> Option<DrillPlan> {
    let mut r = Reader::new(bytes);
    let has = r.count(u64::MAX)?;
    let mut p = DrillPlan {
        map: r.text(LONGEST_MAP)?,
        site: r.text(LONGEST_MAP)?,
        title: r.text(LONGEST_TITLE)?,
        ..Default::default()
    };
    // they go to a file where each line is a thing
    if !p.map.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    p.title.retain(|c| !c.is_ascii_control());
    p.seconds = r.count(10000)? as i32;
    p.few = r.count(100)? as i32;
    p.many = r.count(100)? as i32;
    p.start = r.place()?;
    p.yaw = r.number(ANGLE)?;
    p.defense = has & DEFENSE != 0;
    p.still = has & STILL != 0;
    if p.defense {
        p.at_once = r.count(DrillPlan::MOST_AT_ONCE as u64)? as i32;
        p.gap = r.number(SECONDS)?;
    }
    if has & PLANTED != 0 {
        p.spike = Some(SpikeSpot {
            pos: r.place()?,
            yaw: r.number(ANGLE)?,
            seconds: r.number(SECONDS)?,
        });
        p.enemies = r.count(DrillPlan::MOST_ENEMIES as u64)? as i32;
    }
    let mut before = r.last;
    for _ in 0..r.count(DrillPlan::MOST_SPOTS as u64)? {
        r.last = before;
        let look = r.byte()?;
        let way = r.count((DrillPlan::MOST_STEPS * WAYS + WAYS - 1) as u64)? as usize;
        let pos = r.place()?;
        before = r.last;
        p.spots.push(DrillSpot {
            pos,
            yaw: r.number(ANGLE)?,
            gun: (look & 31) as i32 - 1,
            crouched: look & CROUCHED != 0,
            way: OpenWay::ALL[way % WAYS],
            path: (0..way / WAYS).map(|_| r.place()).collect::<Option<_>>()?,
            opens: if look & OPENS != 0 {
                Some(r.place()?)
            } else {
                None
            },
        });
    }
    p.settle().then_some(p)
}

pub fn write_drill_code(p: &DrillPlan) -> String {
    let mut w = Writer::default();
    let has = |is: bool, bit: u64| if is { bit } else { 0 };
    w.count(has(p.defense, DEFENSE) | has(p.spike.is_some(), PLANTED) | has(p.still, STILL));
    w.text(&p.map);
    w.text(&p.site);
    // not in the middle of a letter
    let cut = (0..=p.title.len().min(LONGEST_TITLE))
        .rev()
        .find(|&i| p.title.is_char_boundary(i))
        .unwrap_or(0);
    w.text(&p.title[..cut]);
    w.count(p.seconds as u64);
    w.count(p.few as u64);
    w.count(p.many as u64);
    w.place(p.start);
    w.number(p.yaw, ANGLE);
    if p.defense {
        w.count(p.at_once as u64);
        w.number(p.gap, SECONDS);
    }
    if let Some(s) = &p.spike {
        w.place(s.pos);
        w.number(s.yaw, ANGLE);
        w.number(s.seconds, SECONDS);
        w.count(p.enemies as u64);
    }
    w.count(p.spots.len() as u64);
    let mut before = w.last;
    for s in &p.spots {
        w.last = before;
        w.bytes.push(
            (s.gun + 1) as u8
                | if s.crouched { CROUCHED } else { 0 }
                | if s.opens.is_some() { OPENS } else { 0 },
        );
        w.count((s.path.len() * WAYS + s.way as usize) as u64);
        w.place(s.pos);
        before = w.last;
        w.number(s.yaw, ANGLE);
        for &v in &s.path {
            w.place(v);
        }
        if let Some(v) = s.opens {
            w.place(v);
        }
    }
    let mut all = Writer::default();
    all.count(w.bytes.len() as u64);
    all.bytes.extend(sum_of(&w.bytes).to_le_bytes());
    all.bytes.extend(&w.bytes);
    let mut code = format!("{TAG}{}-", if p.still { VERSION } else { 1 });
    let letter = |v: u32| LETTERS[(v & 63) as usize] as char;
    let (mut held, mut bits) = (0u32, 0);
    for &c in &all.bytes {
        held = held << 8 | c as u32;
        bits += 8;
        while bits >= 6 {
            bits -= 6;
            code.push(letter(held >> bits));
        }
    }
    if bits > 0 {
        code.push(letter(held << (6 - bits)));
    }
    code
}

/// The first code in the text, whatever is around it. An error says why there is none, in words for the person.
pub fn read_drill_code(text: &str) -> Result<DrillPlan, &'static str> {
    let Some(at) = text.find(TAG) else {
        return Err("There is no drill code in what you copied.");
    };
    let mut rest = text.as_bytes()[at + TAG.len()..].iter().copied().peekable();
    let mut version = 0;
    while let Some(c) = rest.next_if(|c| c.is_ascii_digit() && version < 1000) {
        version = version * 10 + (c - b'0') as i32;
    }
    if version > VERSION {
        return Err(
            "This drill code is from a newer version of ValEngine. Update yours to use it.",
        );
    }
    let mut all = Vec::new();
    let (mut held, mut bits) = (0u32, 0);
    rest.next_if_eq(&b'-');
    for c in rest {
        if c.is_ascii_whitespace() || c == 11 {
            continue; // a chat may break it in lines
        }
        let Some(v) = LETTERS.iter().position(|&l| l == c) else {
            break;
        };
        held = held << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            all.push((held >> bits) as u8);
        }
    }
    let read = || {
        let mut head = Reader::new(&all);
        let size = head.count(u64::MAX)? as usize;
        let sum = u32::from_le_bytes(head.take(4)?.try_into().ok()?);
        // what comes after the drill is something else that was written there
        let bytes = head.take(size)?;
        if sum_of(bytes) != sum {
            return None;
        }
        read_plan(bytes)
    };
    read().ok_or("This drill code is incomplete or was changed. Copy all of it again.")
}
