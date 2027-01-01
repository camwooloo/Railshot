//! The glows and colors that the actions of a weapon or skin put on its materials, its variants and its rolled colors.
use crate::assets::names;
use crate::assets::reader::{FileReader, Result};
use crate::math::clamp;
use crate::render::model::Coat;
use crate::render::paint::{Kit, Paint};
use crate::weapons::effects::EffectFile;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Numbers of the material (`place` 0) or of a set of global values it uses (1 to 4) at each step of the action.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FxGlow {
    pub action: String,
    pub mat: usize,
    pub place: usize,
    /// Result of the roll it belongs to.
    pub turn: i32,
    pub times: i32,
    /// Frame where the new color enters.
    pub cuts: i32,
    pub step: f32,
    pub frames: usize,
    pub size: usize,
    pub n: Vec<f32>,
    /// Numbers that stay afterwards.
    pub end: Vec<f32>,
    /// The path to them when the action ends.
    pub exits: Vec<f32>,
    pub output: usize,
    /// Which numbers the action writes (1), and 2 for digits, which jump from one value to the next.
    pub moves: Vec<u8>,
    /// The numbers that depend on the rolled color; empty when none does.
    pub tints: Vec<u8>,
    /// 1 only when leading in kills (MVP), 2 only while aiming, 4 both; 0 the common one.
    pub entry: i32,
    /// From how many kills in the round this recording of the action applies ("action@kills" in the file).
    pub kills: i32,
    /// A number of the recording rises little by little and goes back at once: the sweep that draws a pattern.
    pub sweeps: bool,
}

const JUMP: f32 = 0.5;

/// A material, and which of its numbers.
pub type Target = (usize, usize);

/// What the recording has at a moment, in frames.
fn read(n: &[f32], size: usize, frames: usize, q: f32, c: usize, cuts: i32) -> f32 {
    let q = clamp(q, 0.0, frames as f32 - 1.0);
    let i = q as usize;
    let k = (i + 1).min(frames - 1);
    let j = if cuts >= 0 && i as i32 + 1 == cuts {
        0.0
    } else {
        q - i as f32
    };
    let v = n[i * size + c];
    v + (n[k * size + c] - v) * j
}

impl FxGlow {
    fn read(l: &mut FileReader, materials: usize) -> Result<Self> {
        let bad = || String::from("bad weapon effect");
        let mut b = Self {
            action: l.text()?,
            ..Default::default()
        };
        if let Some((action, c)) = b.action.split_once('+') {
            b.entry = match c {
                "l" => 1,
                "m" => 2,
                _ => 4,
            };
            b.action = action.to_owned();
        }
        if let Some((action, kills)) = b.action.split_once('@') {
            let digits = kills.bytes().take_while(u8::is_ascii_digit).count();
            b.kills = kills[..digits].parse().unwrap_or(0);
            b.action = action.to_owned();
        }
        let (mat, place) = (l.int()?, l.int()?);
        if !(0..=4).contains(&place) {
            return Err(bad());
        }
        (b.turn, b.times, b.cuts, b.step) = (l.int()?, l.int()?, l.int()?, l.float()?);
        let (frames, size) = (l.int()?, l.int()?);
        if mat < 0
            || mat as usize >= materials
            || b.step.is_nan()
            || b.step <= 0.0
            || frames < 1
            || size < 1
        {
            return Err(bad());
        }
        (b.mat, b.place, b.frames, b.size) =
            (mat as usize, place as usize, frames as usize, size as usize);
        if b.frames > l.left() / 4 / b.size {
            return Err(bad());
        }
        b.n = l.many(b.frames * b.size)?;
        b.end = l.many(b.size)?;
        b.output = usize::try_from(l.int()?).map_err(|_| bad())?;
        if b.output > l.left() / 4 / b.size {
            return Err(bad());
        }
        b.exits = l.many(b.output * b.size)?;
        b.moves = l.many(b.size)?;
        Ok(b)
    }

    fn find_sweep(&mut self) {
        self.sweeps = (0..self.size).any(|c| {
            // how far it came in small steps, always in the same direction
            let mut came = 0.0f32;
            (1..=self.frames).any(|k| {
                let now = if k < self.frames {
                    self.n[k * self.size + c]
                } else {
                    self.end[c]
                };
                let d = now - self.n[(k - 1) * self.size + c];
                let back = d.abs() >= JUMP && d * came < 0.0 && came.abs() >= JUMP;
                came = if d.abs() >= JUMP || d * came < 0.0 {
                    0.0
                } else {
                    came + d
                };
                back
            })
        });
    }

    fn rolled(&self) -> bool {
        self.times == 20 && self.action == names::EQUIP
    }

    fn target(&self) -> Target {
        (self.mat, self.place)
    }

    fn at(&self, q: f32, c: usize, cuts: i32) -> f32 {
        read(&self.n, self.size, self.frames, q, c, cuts)
    }

    fn leaving(&self, q: f32, c: usize) -> f32 {
        read(&self.exits, self.size, self.output, q, c, -1)
    }

    fn last(&self) -> f32 {
        self.frames as f32 - 1.0
    }

    /// Where a sweep goes back, the recording has no middle: the frame before the jump holds.
    fn held(&self, q: f32, c: usize) -> f32 {
        let i = (q as usize).min(self.frames - 1);
        let k = (i + 1).min(self.frames - 1);
        if self.sweeps && (self.n[k * self.size + c] - self.n[i * self.size + c]).abs() >= JUMP {
            q.floor()
        } else {
            q
        }
    }

    /// A sweep that already crossed the whole weapon goes back to its start at once, as in the game. Sliding back, it crossed the
    /// weapon again: the white blink at the end of the Kuronami equip.
    fn swept(&self, q: f32, c: usize) -> bool {
        let last = self.n[(self.frames - 1) * self.size + c];
        last != self.end[c]
            && (self.at(q, c, -1) - last).abs() <= 1e-3
            && (0..self.frames).any(|k| (self.n[k * self.size + c] - last).abs() > 1e-3)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remap {
    pub action: String,
    pub state: i32,
    pub from: f32,
    pub until: f32,
    pub mat: usize,
    /// -1: the piece is not there.
    pub per: i32,
}

/// Numbers that stay in the material between one action and the next, as in the game: nothing returns to factory by itself.
#[derive(Clone, Debug, Default)]
struct Stays {
    v: Vec<f32>,
    /// The recording whose way out is being followed.
    exits: Option<usize>,
    t: f32,
    from: Vec<f32>,
}

/// The variant belongs to the player, not to the weapon: it survives deaths and new rounds and is the same in every weapon of the
/// collection, as in the component the game leaves on the player.
static PLAYER_VARIANT: AtomicI32 = AtomicI32::new(0);
static PLAYER_COLOR: Mutex<BTreeMap<String, i32>> = Mutex::new(BTreeMap::new());

/// The normal numbers of the materials; empty where there is no paint of the game.
pub trait Normals {
    fn normal(&self, m: Target) -> &[f32];
    fn exists(&self, mat: usize) -> bool;
}

impl Normals for [Option<Paint>] {
    fn normal(&self, m: Target) -> &[f32] {
        self[m.0].as_ref().map_or(&[], |p| &p.normal[m.1])
    }

    fn exists(&self, mat: usize) -> bool {
        self[mat].is_some()
    }
}

/// The effects of a weapon or of a skin, and where they are now.
pub struct WeaponEffects {
    pub file: Arc<EffectFile>,
    pub replaced: Vec<String>,
    pub glows: Vec<FxGlow>,
    pub remaps: Vec<Remap>,
    pub states: i32,
    /// Which material applies now in place of each one; empty: each its own.
    pub wears: Vec<i32>,
    elapsed: f32,
    t_loop: f32,
    smooth_count: f32,
    /// Which recordings each action has for a material.
    cases: BTreeMap<(String, usize, usize), i32>,
    /// Skin with variants (ORA): the kill that ends the round and each inspection move to another. The old one takes `swap_at` seconds
    /// to leave (read from the game's timeline).
    pub state: i32,
    pub is_new: i32,
    pub swap_at: f32,
    pub t_swap: f32,
    /// Seconds since the last kill.
    pub t_kill: f32,
    pub t_crown: f32,
    /// The last kill was made with the sight open.
    pub aimed_kill: bool,
    swap: bool,
    rolled: bool,
    /// 1: new paint for each weapon; 2: also 0.2 s after starting the inspection (Popmonz prize).
    picks: i32,
    by_kill: bool,
    undoing: bool,
    /// Rolled color: `color` is the one on the weapon (-1: the factory one), `turn` the one the current inspection will bring.
    pub color: i32,
    pub turn: i32,
    pub draw_turn: i32,
    pub phrase: i32,
    t_kill_before: f32,
    player: String,
    action_kills: i32,
    by_kills: bool,
    /// Kills of whoever holds the weapon: some pieces only appear after the first.
    pub killed: i32,
    pub hangs: [f32; 2],
    /// 0 to 1: how open the cone was on the last shot; stays until the next one, as in the game.
    pub shot_error: f32,
    /// The player leads in kills.
    pub mvp: bool,
    /// While aiming.
    pub sight: bool,
    /// Burst heat (lava, fire, meter): rises while firing and descends later, each through its own recording. 1 rising, 2 descending.
    heat: i32,
    /// Frame of the recording.
    q_heat: f32,
    /// Full time before starting to descend.
    heat_wait: f32,
    /// Since the knife last hit something, which heats it up as a shot heats a gun.
    pub t_hit: f32,
    /// 1 right after heating up, back to 0 as it cools.
    pub heated: f32,
    /// Equip and reload: the game's effect outlives the animation (bForceOneShotEffect). After it, the timeline goes on from here until
    /// it ends or until another action, or a shot with glows of its own.
    stays: BTreeMap<Target, Stays>,
    remaining: String,
    /// The match's, for the permanent effects that change with them.
    pub kills_now: i32,
    /// Knives: every action's timeline goes on after its animation, not only the equip.
    pub lives: bool,
    /// The weapon was out of the hand: what its last action was still finishing already finished.
    pub rested: bool,
    t_remaining: f32,
    /// On an action change, the difference from what was on screen fades quickly, like the bone splice. The time is our choice.
    /// Materials drawn by a sweep change at once, as in the game: sliding, the sweep crossed the whole weapon again.
    shows: BTreeMap<Target, Vec<f32>>,
    deviation: BTreeMap<Target, Vec<f32>>,
    t_deviation: f32,
    deviation_duration: f32,
    previous_action: String,
    t_before: f32,
    t_previous_shot: f32,
    clock: Option<Duration>,
}

impl Default for WeaponEffects {
    fn default() -> Self {
        Self {
            file: Arc::default(),
            replaced: Vec::new(),
            glows: Vec::new(),
            remaps: Vec::new(),
            states: 1,
            wears: Vec::new(),
            elapsed: 0.0,
            t_loop: 0.0,
            smooth_count: 0.0,
            cases: BTreeMap::new(),
            state: 0,
            is_new: 0,
            swap_at: 0.5,
            t_swap: 99.0,
            t_kill: 99.0,
            t_crown: 99.0,
            aimed_kill: false,
            swap: false,
            rolled: false,
            picks: 0,
            by_kill: false,
            undoing: false,
            color: -1,
            turn: 0,
            draw_turn: 0,
            phrase: -1,
            t_kill_before: 99.0,
            player: String::new(),
            action_kills: 0,
            by_kills: false,
            killed: 0,
            hangs: [0.0; 2],
            shot_error: 0.0,
            mvp: false,
            sight: false,
            heat: 0,
            q_heat: 0.0,
            heat_wait: 0.0,
            t_hit: 99.0,
            heated: 0.0,
            stays: BTreeMap::new(),
            remaining: String::new(),
            kills_now: 0,
            lives: false,
            rested: false,
            t_remaining: 0.0,
            shows: BTreeMap::new(),
            deviation: BTreeMap::new(),
            t_deviation: 99.0,
            deviation_duration: 0.15,
            previous_action: String::new(),
            t_before: 0.0,
            t_previous_shot: 99.0,
            clock: None,
        }
    }
}

/// What the weapon is doing in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Doing<'a> {
    /// Since the program started: the rolls come from it too.
    pub now: Duration,
    pub action: &'a str,
    pub t: f32,
    pub shot: &'a str,
    pub t_shot: f32,
    pub kills: i32,
    pub interval: f32,
}

/// What changes a material now, and the textures that swap places.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glowing {
    pub numbers: BTreeMap<Target, Vec<f32>>,
    /// The first takes the textures of the second.
    pub wear: Vec<(usize, usize)>,
}

/// A number that only the moment decides.
fn luck(now: Duration) -> u32 {
    now.as_micros() as u32
}

impl WeaponEffects {
    pub fn read(
        l: &mut FileReader,
        kit: Option<&Kit>,
        materials: usize,
        skin: bool,
    ) -> Result<Self> {
        let mut e = Self {
            file: Arc::new(EffectFile::read(l, kit, materials)?),
            ..Default::default()
        };
        for _ in 0..l.count(4)? {
            e.replaced.push(l.text()?);
        }
        for _ in 0..l.count(20)? {
            e.glows.push(FxGlow::read(l, materials)?);
        }
        for b in &mut e.glows {
            b.find_sweep();
            if b.action.starts_with(names::PLAYER_PREFIX) {
                e.player = b.action.clone();
            }
            *e.cases
                .entry((b.action.clone(), b.mat, b.place))
                .or_default() |= if b.entry != 0 { b.entry } else { 8 };
            if b.action == names::VARIANT_SWAP {
                e.swap = true;
                e.swap_at = b.cuts as f32 * b.step;
            }
        }
        e.by_kills = e.glows.iter().any(|b| b.kills > 0);
        // Numbers that depend on the rolled color: those that end up different from one result to another.
        for k in 0..e.glows.len() {
            let b = &e.glows[k];
            if b.cuts < 0 {
                continue;
            }
            let mut d = vec![0u8; b.size];
            for o in &e.glows {
                if o.cuts >= 0
                    && o.action == b.action
                    && o.target() == b.target()
                    && o.size == b.size
                {
                    for (d, (x, y)) in d.iter_mut().zip(o.end.iter().zip(&b.end)) {
                        if (x - y).abs() > 1e-5 {
                            *d = 1;
                        }
                    }
                }
            }
            if d.contains(&1) {
                e.glows[k].tints = d;
            }
        }
        if skin {
            e.states = l.int()?;
            e.picks = l.int()?;
            if !(1..=16).contains(&e.states) || !(0..=2).contains(&e.picks) {
                return Err("bad weapon effect".into());
            }
            for _ in 0..l.count(24)? {
                let (action, state) = (l.text()?, l.int()?);
                let (from, until, mat, per) = (l.float()?, l.float()?, l.int()?, l.int()?);
                if mat < 0 || per < -1 || mat as usize >= materials || per >= materials as i32 {
                    return Err("bad weapon effect".into());
                }
                e.remaps.push(Remap {
                    action,
                    state,
                    from,
                    until,
                    mat: mat as usize,
                    per,
                });
            }
        }
        Ok(e)
    }

    pub fn swaps(&self, action: &str) -> bool {
        self.replaced.iter().any(|a| a == action)
    }

    pub fn varies(&self) -> bool {
        self.states > 1 && self.swap
    }

    /// The paint a weapon comes with, when it was just read.
    pub fn roll_first(&mut self, now: Duration) {
        static TURN: AtomicU32 = AtomicU32::new(0);
        self.state = if self.picks != 0 {
            (luck(now).wrapping_add(TURN.fetch_add(1, Relaxed)) % self.states as u32) as i32
        } else {
            0
        };
        self.is_new = self.state;
    }

    pub fn roll_paint(&mut self, now: Duration) {
        let n = luck(now);
        if self.picks != 0 && self.states > 1 {
            self.state = (self.state + 1 + (n % (self.states - 1) as u32) as i32) % self.states;
            self.is_new = self.state;
        }
    }

    /// By a kill: the sign takes the new color at once and the paint 0.5 s later; in the inspection the two go together.
    pub fn change(&mut self, e: i32, by_kill: bool) {
        if !self.varies() {
            return;
        }
        self.by_kill = by_kill;
        self.undoing = false;
        self.is_new = e % self.states;
        PLAYER_VARIANT.store(self.is_new, Relaxed);
        self.t_swap = 0.0;
    }

    /// Inspection cut before the old variant left: it stays, and what had already come off returns. Our choice: this way a shot or a
    /// kill right after inspecting never looks like what swapped the variant.
    pub fn inspection_cut(&mut self) {
        if !self.varies()
            || self.by_kill
            || self.undoing
            || self.state == self.is_new
            || self.t_swap >= self.swap_at
        {
            return;
        }
        self.is_new = self.state;
        PLAYER_VARIANT.store(self.state, Relaxed);
        self.undoing = true;
    }

    pub fn wear_player_variant(&mut self) {
        if !self.varies() {
            return;
        }
        self.state = PLAYER_VARIANT.load(Relaxed) % self.states;
        self.is_new = self.state;
        self.t_swap = 99.0;
        self.undoing = false;
    }

    pub fn walk(&mut self, dt: f32) {
        self.t_swap = if self.undoing {
            self.t_swap - dt
        } else {
            self.t_swap + dt
        }
        .min(99.0);
        if self.t_swap < 0.0 {
            self.t_swap = 99.0;
            self.undoing = false;
        }
        self.t_kill = (self.t_kill + dt).min(99.0);
        self.t_crown = (self.t_crown + dt).min(99.0);
        if self.t_swap >= self.swap_at {
            self.state = self.is_new;
        }
    }

    pub fn zero(&mut self) {
        if self.picks == 0 {
            self.state = 0;
            self.is_new = 0;
        }
        self.wear_player_variant();
        (self.t_swap, self.t_kill, self.t_crown) = (99.0, 99.0, 99.0);
    }

    /// The color of the collection that the player carries from weapon to weapon, when it is known.
    fn carried(&self) -> Option<i32> {
        if self.player.is_empty() {
            return None;
        }
        PLAYER_COLOR.lock().unwrap().get(&self.player).copied()
    }

    /// Of the recordings of the same action, the one that applies to the current situation. A missing one equals another: leading and
    /// aiming falls back to leading, and the others to the common one.
    fn valid(&self, b: &FxGlow) -> bool {
        // the flash is the one of the moment of the kill
        let aimed = if b.action == names::KILL_PULSE {
            self.aimed_kill
        } else {
            self.sight
        };
        if !self.mvp && !aimed {
            return b.entry == 0;
        }
        let has = self
            .cases
            .get(&(b.action.clone(), b.mat, b.place))
            .copied()
            .unwrap_or(8);
        b.entry
            == match () {
                () if self.mvp && aimed && has & 4 != 0 => 4,
                () if self.mvp && has & 1 != 0 => 1,
                () if !self.mvp && aimed && has & 2 != 0 => 2,
                () => 0,
            }
    }

    /// The color that comes on the next inspection: any but the one already on the weapon, as the game does. The factory color is the
    /// last in the list.
    pub fn pick(&mut self, now: Duration) {
        let n = luck(now);
        if let Some(c) = self.carried() {
            self.color = c;
        }
        let (mut k, mut queue) = (1, 1);
        for b in self.glows.iter().filter(|b| !b.rolled()) {
            k = k.max(b.times);
            queue = queue.max(-b.times);
        }
        self.turn = if queue > 1 {
            (self.color + 1) % queue
        } else if k < 2 {
            0
        } else {
            let c = if self.color < 0 { k - 1 } else { self.color };
            (c + 1 + (n % (k - 1) as u32) as i32) % k
        };
    }

    /// Which material applies now in place of each one. State: the ORA variant; in skins that only declare states without swapping
    /// between them, the first.
    pub fn dress(&mut self, materials: usize, d: &Doing) {
        let (action, t) = if d.action.is_empty() && !self.remaining.is_empty() {
            (&self.remaining[..], self.t_remaining)
        } else {
            (d.action, d.t)
        };
        self.wears.clear();
        if d.action != names::INSPECT || d.t < 0.2 {
            self.rolled = false;
        } else if self.picks == 2 && !self.rolled {
            self.rolled = true;
            if self.states > 1 {
                let n = luck(d.now) % (self.states - 1) as u32;
                self.state = (self.state + 1 + n as i32) % self.states;
                self.is_new = self.state;
            }
        }
        if self.remaps.is_empty() {
            return;
        }
        self.wears.extend(0..materials as i32);
        let sign = |a: &Remap| {
            self.remaps
                .iter()
                .any(|b| b.action == names::PHRASE && b.mat as i32 == a.per)
        };
        for r in self.remaps.iter().filter(|r| r.action.is_empty()) {
            let now = if self.by_kill && self.state != self.is_new && sign(r) {
                self.is_new
            } else {
                self.state
            };
            if r.state < 0 || r.state == now {
                self.wears[r.mat] = r.per;
            }
        }
        for (now, which) in [(self.killed > 0, names::KILLED_SOUND), (self.mvp, "mvp")] {
            for r in self.remaps.iter().filter(|r| now && r.action == which) {
                self.wears[r.mat] = r.per;
            }
        }
        for r in &self.remaps {
            if r.action.is_empty() || r.state >= 0 && r.state != self.state {
                continue;
            }
            let q = if r.action == action {
                t
            } else if r.action == d.shot && d.t_shot < 90.0 {
                d.t_shot
            } else {
                -1.0
            };
            if q >= r.from
                && if r.until > 0.0 {
                    q < r.until
                } else {
                    r.action == action
                }
            {
                self.wears[r.mat] = r.per;
            }
        }
    }

    /// Puts the current numbers into each material.
    pub fn apply(&mut self, kit: &Kit, coat: &Coat, d: &Doing) {
        if self.glows.is_empty() {
            return;
        }
        let g = self.glowing(&coat.pin[..], d);
        for (a, b) in g.wear {
            if let (Some(a), Some(b)) = (coat.paint(a), coat.paint(b)) {
                a.wear(kit, b, &coat.textures());
            }
        }
        for (mat, p) in coat.pin.iter().enumerate() {
            let Some(p) = p else { continue };
            for which in 0..5 {
                p.change(kit, which, g.numbers.get(&(mat, which)).map(|v| &v[..]));
            }
        }
    }

    /// What the materials show now. What an action wrote stays until another writes over it; when it ends, it follows the exit path the
    /// game's logic dictates.
    pub fn glowing<N: Normals + ?Sized>(&mut self, pin: &N, d: &Doing) -> Glowing {
        // the recordings are only looked at from here on, while everything else changes
        let glows = std::mem::take(&mut self.glows);
        let r = self.glow(&glows, pin, d);
        self.glows = glows;
        r
    }

    fn of_turn(&self, b: &FxGlow) -> bool {
        // the inspection brings the new color; the rest uses the one on the weapon (-1: the factory one)
        b.times.abs() < 2
            || b.turn
                == if b.rolled() {
                    self.draw_turn
                } else if b.action == names::INSPECT {
                    self.turn
                } else {
                    self.color
                }
    }

    /// Recording of an action that applies with this many kills: chosen when it starts, a kill halfway does not swap it.
    fn recorded_kills(&self, all: &[FxGlow], action: &str, kills: i32) -> i32 {
        if !self.by_kills {
            return 0;
        }
        let fit = all
            .iter()
            .filter(|b| b.kills <= kills && b.action == action);
        fit.map(|b| b.kills).max().unwrap_or(0).max(0)
    }

    fn suits<N: Normals + ?Sized>(&self, all: &[FxGlow], pin: &N, b: &FxGlow, kills: i32) -> bool {
        pin.exists(b.mat)
            && b.size <= pin.normal(b.target()).len()
            && b.kills
                == if b.action == self.previous_action {
                    self.action_kills
                } else {
                    self.recorded_kills(all, &b.action, kills)
                }
    }

    fn glow<N: Normals + ?Sized>(&mut self, glows: &[FxGlow], pin: &N, d: &Doing) -> Glowing {
        let (action0, shot, t_shot, kills) = (d.action, d.shot, d.t_shot, d.kills);
        let mut wear = Vec::new();
        let dt = self.clock.replace(d.now).map_or(0.1, |before| {
            clamp(d.now.saturating_sub(before).as_secs_f32(), 0.0, 0.1)
        });
        let normal = |m: Target| pin.normal(m);
        let writes = |b: &FxGlow, c: usize| b.moves[c] != 0 || b.end[c] != normal(b.target())[c];
        macro_rules! place {
            ($b:expr) => {{
                let f = self.stays.entry($b.target()).or_default();
                if f.v.is_empty() {
                    f.v = normal($b.target()).to_vec();
                }
                f
            }};
        }
        // Collection whose variant stays with the player (Dolmir): a swap made on another weapon already applies to this one.
        if let Some(c) = self.carried().filter(|c| *c != self.color) {
            self.color = c;
            for b in glows {
                if b.action == names::INSPECT
                    && b.turn == c
                    && b.times.abs() > 1
                    && self.suits(glows, pin, b, kills)
                {
                    let f = place!(b);
                    for c in 0..b.size {
                        if writes(b, c) {
                            f.v[c] = b.end[c];
                        }
                    }
                    f.exits = None;
                }
            }
        }
        // What the kills decide is not left behind by an action: the next kill has to be able to change it.
        let of_kills = |m: Target, c: usize| {
            glows.iter().any(|b| {
                b.action == names::KILL_SOFT
                    && b.target() == m
                    && c < b.size
                    && (0..b.frames).any(|k| b.n[k * b.size + c] != normal(m)[c])
            })
        };
        // Natural end of equipping or reloading: the material's timeline continues.
        let fired = t_shot + 1e-4 < self.t_previous_shot;
        if !action0.is_empty()
            || self.rested
            || fired
                && glows
                    .iter()
                    .any(|b| b.action == shot && self.suits(glows, pin, b, kills))
        {
            self.remaining.clear();
        } else if self.remaining.is_empty()
            && !self.previous_action.is_empty()
            && (self.lives
                || self.previous_action == names::EQUIP
                || self.previous_action.starts_with(names::RELOAD))
        {
            self.remaining = self.previous_action.clone();
            self.t_remaining = self.t_before;
        }
        if !self.remaining.is_empty() {
            self.t_remaining += dt;
            let mut end = 0.0f32;
            for b in glows {
                if b.action == self.remaining && self.suits(glows, pin, b, kills) && self.of_turn(b)
                {
                    end = end.max(b.last() * b.step);
                }
            }
            if self.t_remaining >= end {
                self.remaining.clear();
            }
        }
        let (action, t) = if self.remaining.is_empty() {
            (action0.to_owned(), d.t)
        } else {
            (self.remaining.clone(), self.t_remaining)
        };
        let action = &action[..];
        let turned = action != self.previous_action || t + 1e-4 < self.t_before;
        let drawn = turned && action == names::EQUIP;
        // ORA sign: another phrase each time the weapon is drawn and on each kill. Only the textures change; the animated numbers are
        // those of the current material.
        if drawn || self.t_kill < self.t_kill_before || self.phrase < 0 {
            let phrases = || self.remaps.iter().filter(|r| r.action == names::PHRASE);
            let n = phrases().map(|r| r.state + 1).max().unwrap_or(0);
            if n > 1 {
                let s = luck(d.now);
                self.phrase = if self.phrase < 0 {
                    (s % n as u32) as i32
                } else {
                    (self.phrase + 1 + (s % (n - 1) as u32) as i32) % n
                };
                for r in phrases().filter(|r| r.state == self.phrase && r.per >= 0) {
                    wear.push((r.mat, r.per as usize));
                }
            } else {
                self.phrase = 0;
            }
        }
        self.t_kill_before = self.t_kill;
        if drawn {
            // the permanent effect spawns again each time the weapon is drawn: the ORA word starts from zero instead of flipping mid
            // gesture
            self.elapsed = 0.0;
            // what the game rolls when drawing (BlastX paper)
            self.draw_turn = (d.now.as_micros() % 20) as i32;
        }
        let left = self.previous_action.clone();
        let mut restarts: BTreeMap<Target, Vec<bool>> = BTreeMap::new();
        if turned {
            if !left.is_empty() {
                // An action ended or was cut by another: each material leaves from the value it was at.
                for (which, b) in glows.iter().enumerate() {
                    if b.action != left || !self.suits(glows, pin, b, kills) || !self.of_turn(b) {
                        continue;
                    }
                    let q = self.t_before / b.step;
                    place!(b);
                    if b.cuts >= 0 && q >= b.cuts as f32 {
                        self.color = b.turn;
                    } else if b.cuts >= 0 {
                        continue;
                    }
                    let f = place!(b);
                    f.from.clone_from(&f.v);
                    let back = restarts.entry(b.target()).or_default();
                    back.resize(f.v.len(), false);
                    let nm = normal(b.target());
                    for c in 0..b.size {
                        back[c] |= b.swept(q, c);
                        if writes(b, c) || b.at(q, c, -1) != nm[c] {
                            f.from[c] = b.at(b.held(q, c), c, b.cuts);
                            f.v[c] = if b.kills != 0 && of_kills(b.target(), c) {
                                nm[c]
                            } else {
                                b.end[c]
                            };
                        }
                    }
                    f.exits = (b.output > 0).then_some(which);
                    f.t = 0.0;
                }
                if !self.player.is_empty() && self.color >= 0 {
                    let mut all = PLAYER_COLOR.lock().unwrap();
                    all.insert(self.player.clone(), self.color);
                }
            }
            action.clone_into(&mut self.previous_action);
            self.action_kills = self.recorded_kills(glows, action, kills);
        }
        let rested = std::mem::take(&mut self.rested);
        self.t_before = t;
        for f in self.stays.values_mut() {
            if rested || fired && f.exits.is_some_and(|k| glows[k].action == shot) {
                f.exits = None;
            }
        }
        self.t_previous_shot = t_shot;
        let mut sum: BTreeMap<Target, Vec<f32>> = BTreeMap::new();
        for (m, f) in &mut self.stays {
            let mut v = f.v.clone();
            if let Some(k) = f.exits {
                // the deviation of whoever was cut midway fades in 0.1 s
                f.t += dt;
                let b = &glows[k];
                let q = f.t / b.step;
                if q >= b.output as f32 {
                    f.exits = None;
                } else {
                    let vanishes = (1.0 - q / 4.0).max(0.0);
                    for c in 0..b.size {
                        if writes(b, c) || b.exits[c] != b.end[c] {
                            v[c] = b.leaving(q, c) + (f.from[c] - b.exits[c]) * vanishes;
                        }
                    }
                }
            }
            sum.insert(*m, v);
        }
        macro_rules! shown {
            ($b:expr) => {
                sum.entry($b.target())
                    .or_insert_with(|| normal($b.target()).to_vec())
            };
        }
        // Permanent effect cycle: always running, counted since the weapon was drawn. The actions, right below, only write over what
        // they touch.
        self.t_loop = if drawn { 0.0 } else { self.t_loop + dt };
        for b in glows {
            if b.action == names::LOOP && b.frames > 1 && self.suits(glows, pin, b, kills) {
                let v = shown!(b);
                let q = (self.t_loop / b.step) % b.last();
                for c in 0..b.size {
                    if b.moves[c] != 0 {
                        v[c] = b.at(q, c, -1);
                    }
                }
            }
        }
        self.smooth_count = self.smooth_count.min(kills as f32);
        // the value goes from the previous kill to the new one in 0.6 s (time chosen by us)
        self.smooth_count =
            (kills as f32).min(self.smooth_count.max(kills as f32 - 1.0) + dt / 0.6);
        let bursts: Vec<&FxGlow> = glows
            .iter()
            .filter(|b| {
                b.action == names::BURST && self.suits(glows, pin, b, kills) && self.of_turn(b)
            })
            .collect();
        if !bursts.is_empty() {
            self.burst(&bursts, t_shot, d.interval, dt);
            if self.heat != 0 {
                for b in &bursts {
                    let v = shown!(b);
                    for c in 0..b.size {
                        if b.moves[c] != 0 {
                            v[c] = of_heat(b, self.heat, self.q_heat, c);
                        }
                    }
                }
            }
        }
        let hot = |m: Target| bursts.iter().any(|b| b.target() == m);
        let mut of_action: Vec<Target> = Vec::new();
        let mut counted: BTreeMap<Target, Vec<bool>> = BTreeMap::new();
        for b in glows {
            let target = b.target();
            let tally = b.action.starts_with(names::KILL_COUNT);
            let e = !tally && b.action == action;
            let pulse = match &b.action[..] {
                names::VARIANT_SWAP => (self.t_swap < 90.0).then_some(self.t_swap),
                names::CROWN => (self.mvp && self.t_crown < 90.0).then_some(self.t_crown),
                names::KILL_PULSE => (self.t_kill < 90.0).then_some(self.t_kill),
                _ => None,
            };
            let f = !tally && !e && pulse.is_none() && b.action == shot && t_shot < 90.0;
            if !tally && !e && !f && pulse.is_none()
                || !self.suits(glows, pin, b, kills)
                || !self.valid(b)
            {
                continue;
            }
            let nm = normal(target);
            if let Some(t) = pulse {
                let q = t / b.step;
                if q > b.last() {
                    continue;
                }
                let v = shown!(b);
                for c in 0..b.size {
                    let z = b.at(q, c, b.cuts);
                    if b.moves[c] != 0 || z != nm[c] {
                        v[c] = z;
                    }
                }
                continue;
            }
            if !self.of_turn(b) || f && (of_action.contains(&target) || hot(target)) {
                continue;
            }
            let v = shown!(b);
            let q = if tally {
                if b.action == names::KILL_COUNT {
                    kills as f32
                } else {
                    self.smooth_count
                }
            } else {
                (if e { t } else { t_shot }) / b.step
            };
            if f && q >= b.last() {
                let k = place!(b);
                if q < b.last() + 8.0 {
                    for c in 0..b.size {
                        if writes(b, c) {
                            k.v[c] = b.end[c];
                        }
                    }
                }
                let after = q - b.last();
                if after < b.output as f32 {
                    for c in 0..b.size {
                        if writes(b, c) {
                            v[c] = b.leaving(after, c);
                        }
                    }
                }
                continue;
            }
            let fresh = b.cuts >= 0 && e && q >= b.cuts as f32;
            // Before the cut the inspection was recorded with the factory color. With another color on the weapon, its color applies in
            // the same brightness proportion.
            if b.cuts >= 0 && !fresh && self.color >= 0 && !b.tints.is_empty() {
                let has = &place!(b).v;
                for g in (0..b.size).step_by(4) {
                    let all = g..(g + 4).min(b.size);
                    let (mut z1, mut n1) = (0.0f32, 0.0f32);
                    for c in all.clone().filter(|c| b.tints[*c] != 0) {
                        z1 += b.at(q, c, b.cuts).abs();
                        n1 += nm[c].abs();
                    }
                    let k = if n1 > 1e-5 { z1 / n1 } else { 1.0 };
                    for c in all {
                        let z = b.at(q, c, b.cuts);
                        if b.tints[c] != 0 {
                            v[c] = has[c] * k;
                        } else if z != nm[c] {
                            v[c] = z;
                        }
                    }
                }
                of_action.push(target);
                continue;
            }
            // Without a recording of their own with kills, the actions come from zero kills. Where the action only repeats the factory
            // value from start to end, what the kill count set applies (the Divergence drawing).
            let mut pos = if tally {
                let p = counted.entry(target).or_default();
                p.resize(nm.len(), false);
                Some(p)
            } else if e {
                counted.get_mut(&target)
            } else {
                None
            };
            let still = |c: usize| (0..b.frames).all(|k| b.n[k * b.size + c] == nm[c]);
            for c in 0..b.size {
                let at = if b.moves[c] == 2 {
                    q.floor()
                } else if e {
                    b.held(q, c)
                } else {
                    q
                };
                let z = b.at(at, c, b.cuts);
                if let Some(p) = pos.as_deref_mut() {
                    if tally {
                        p[c] |= z != nm[c];
                    } else if b.kills == 0 && p[c] && z == nm[c] && still(c) {
                        continue;
                    }
                }
                if z != nm[c] || !tally && !(b.cuts >= 0 && !fresh) && b.moves[c] != 0 {
                    v[c] = z;
                }
            }
            if e {
                of_action.push(target);
            }
        }
        for b in glows {
            if b.action == names::SHOT_ERROR && b.frames == 2 && self.suits(glows, pin, b, kills) {
                let v = shown!(b);
                for c in 0..b.size {
                    if b.moves[c] != 0 {
                        v[c] = b.at(self.shot_error, c, -1);
                    }
                }
            }
        }
        if turned || fired {
            self.deviation.clear();
            let shows = if drawn {
                BTreeMap::new()
            } else {
                std::mem::take(&mut self.shows)
            };
            for (m, a) in shows {
                let v = sum.entry(m).or_insert_with(|| normal(m).to_vec());
                let mut d: Vec<f32> = a.iter().zip(v.iter()).map(|(a, v)| a - v).collect();
                let found = d.iter().any(|d| *d != 0.0);
                if let Some(back) = restarts.get(&m) {
                    for (d, _) in d.iter_mut().zip(back).filter(|(_, back)| **back) {
                        *d = 0.0;
                    }
                }
                if turned
                    && glows.iter().any(|b| {
                        b.sweeps
                            && b.target() == m
                            && !b.action.is_empty()
                            && (b.action == left || b.action == action)
                    })
                {
                    continue;
                }
                // digits do not slide from one value to the other
                for b in glows {
                    if b.target() == m && self.suits(glows, pin, b, kills) {
                        for c in 0..b.size {
                            if b.moves[c] == 2 {
                                d[c] = 0.0;
                            }
                        }
                    }
                }
                if found {
                    self.deviation.insert(m, d);
                }
            }
            self.t_deviation = 0.0;
            self.deviation_duration = if fired { 0.08 } else { 0.15 };
        } else {
            self.t_deviation += dt;
        }
        if self.t_deviation < self.deviation_duration {
            let x = self.t_deviation / self.deviation_duration;
            let k = 1.0 - x * x * (3.0 - 2.0 * x);
            for (m, d) in &self.deviation {
                let v = sum.entry(*m).or_insert_with(|| normal(*m).to_vec());
                for (v, d) in v.iter_mut().zip(d) {
                    *v += d * k;
                }
            }
        } else {
            self.deviation.clear();
        }
        for b in glows {
            if b.action.starts_with(names::PENDULUM)
                && b.frames == 2
                && self.suits(glows, pin, b, kills)
            {
                let v = shown!(b);
                let q = (self.hangs[usize::from(b.action == names::PENDULUM_Y)] + 90.0) / 180.0;
                for c in 0..b.size {
                    if b.moves[c] != 0 {
                        v[c] = b.at(q, c, -1);
                    }
                }
            }
        }
        self.shows.clone_from(&sum);
        self.elapsed += dt;
        for b in glows {
            if b.action == names::RUNNING && self.suits(glows, pin, b, kills) {
                let v = shown!(b);
                for c in 0..b.size {
                    v[c] += b.n[c] * self.elapsed;
                }
            }
        }
        Glowing { numbers: sum, wear }
    }

    /// Whether the weapon heats up or cools now, and how far it is.
    fn burst(&mut self, all: &[&FxGlow], t_shot: f32, interval: f32, dt: f32) {
        let step = all.last().map_or(0.05, |b| b.step);
        let n_rises = all.iter().map(|b| b.frames).max().unwrap_or(1).max(1);
        let n_descends = all.iter().map(|b| b.output).max().unwrap_or(1).max(1);
        let (heat, q_heat) = (self.heat, self.q_heat);
        // Frame of the other recording most similar to what is on the weapon now: whoever releases midway through the rise descends
        // from there, without a jump.
        let similar = |which: i32, n: usize| {
            let (mut m, mut smallest) = (0, 1e30f32);
            for k in 0..n {
                let mut e = 0.0;
                for b in all {
                    for c in (0..b.size).filter(|c| b.moves[*c] != 0) {
                        let d = of_heat(b, which, k as f32, c) - of_heat(b, heat, q_heat, c);
                        e += d * d;
                    }
                }
                if e < smallest - 1e-6 {
                    (smallest, m) = (e, k);
                }
            }
            m
        };
        let now = if self.lives {
            self.t_hit < n_rises as f32 * step
        } else {
            t_shot < interval.max(0.05) * 1.15
        };
        self.t_hit += dt;
        if now && heat != 1 {
            self.q_heat = if heat != 0 {
                similar(1, n_rises) as f32
            } else {
                0.0
            };
            self.heat = 1;
        } else if !now && heat == 1 {
            let k = similar(2, n_descends);
            let equal = |to: usize| {
                all.iter().all(|b| {
                    (0..b.size).all(|c| {
                        b.moves[c] == 0
                            || (of_heat(b, 2, to as f32, c) - of_heat(b, 2, 0.0, c)).abs() <= 1e-4
                    })
                })
            };
            let full = (1..n_descends).take_while(|to| equal(*to)).count();
            self.q_heat = k as f32;
            self.heat_wait = if k > full { full as f32 * step } else { 0.0 };
            self.heat = 2;
        }
        if self.heat == 1 {
            self.q_heat = (self.q_heat + dt / step).min(n_rises as f32 - 1.0);
        } else if self.heat == 2 {
            if self.heat_wait > 0.0 {
                self.heat_wait -= dt;
            } else {
                self.q_heat += dt / step;
            }
            if self.q_heat >= n_descends as f32 {
                self.heat = 0;
            }
        }
        self.heated = match self.heat {
            1 => 1.0,
            2 => 1.0 - (self.q_heat / n_descends as f32).min(1.0),
            _ => 0.0,
        };
    }
}

fn of_heat(b: &FxGlow, which: i32, q: f32, c: usize) -> f32 {
    let q = if b.moves[c] == 2 { q.floor() } else { q };
    match which {
        1 => b.at(q, c, -1),
        2 if b.output > 0 => b.leaving(q, c),
        _ => b.end[c],
    }
}
