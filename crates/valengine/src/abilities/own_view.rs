//! What is seen and heard of the abilities in `own`.
use crate::abilities::Kit;
use crate::assets::reader::{FileReader, Result};
use crate::audio::Speaker;
use crate::audio::event::{Curves, Muffle, SoundEvent, read_heard};
use crate::files::read_whole;
use crate::math::*;
use crate::render::puffs::{Kind, Puff, Puffs, Under};
use crate::render::renderer::Renderer;
use crate::spike::view::{Ear, Frame};
use std::path::Path;
use std::sync::Arc;

/// Its sounds, in the data folder. Without it, everything is only seen.
pub const FILE: &str = "Own.abilities";
const VERSION: &[u8; 4] = b"TRO1";
/// The names of the sounds in it.
pub const SOUNDS: [&str; 9] = [
    "throw", "bounce", "pop", "heal", "dash", "beep", "boom", "ready", "ultimate",
];

const SMOKE: [f32; 4] = [0.40, 0.49, 0.54, 1.0];
const MINT: [f32; 3] = [0.25, 1.9, 1.25];
const AMBER: [f32; 3] = [2.6, 1.0, 0.18];

/// Something that lights up and goes by itself.
#[derive(Clone, Copy)]
struct Brief {
    puff: Puff,
    age: f32,
    lasts: f32,
    /// How much larger it is at its end, and where it goes.
    grows: f32,
    moves: Vec3,
}

impl Brief {
    fn now(&self) -> Puff {
        let t = (self.age / self.lasts).clamp(0.0, 1.0);
        let mut p = self.puff;
        let out = 1.0 - (1.0 - t).powi(3);
        p.radius *= 1.0 + (self.grows - 1.0) * out;
        p.center = p.center + self.moves * self.age;
        if p.kind == Kind::Smoke {
            p.heat *= 1.0 - (t * 2.4).min(1.0);
            p.color[3] *= ((1.0 - t) / 0.45).min(1.0);
        } else {
            p.color[3] *= (1.0 - t) * (1.0 - t);
        }
        p
    }
}

#[derive(Default)]
pub struct OwnView {
    sounds: Vec<(Arc<SoundEvent>, Curves)>,
    brief: Vec<Brief>,
    puffs: Puffs,
    healing: f32,
    every: f32,
    count: u32,
}

fn light(center: Vec3, radius: f32, color: [f32; 3], much: f32) -> Puff {
    Puff {
        kind: Kind::Light,
        center,
        radius,
        color: [color[0], color[1], color[2], much],
        heat: 0.0,
        dense: 0.0,
    }
}

fn read(file: &Path) -> Result<Vec<(Arc<SoundEvent>, Curves)>> {
    let b = read_whole(file).map_err(|e| e.to_string())?;
    read_heard(&mut FileReader::new(
        b.strip_prefix(VERSION).ok_or("another version")?,
    ))
}

impl OwnView {
    /// Without the file it is silent.
    pub fn new(folder: &Path) -> Self {
        Self {
            sounds: read(&folder.join(FILE)).unwrap_or_default(),
            ..Default::default()
        }
    }

    fn play(&self, to: &mut dyn Speaker, name: &str, at: Option<Vec3>, ear: &Ear, gain: f32) {
        let Some((e, curves)) = self.sounds.iter().find(|s| s.0.name == name) else {
            return;
        };
        match at {
            Some(at) if length(at - ear.at) > 150.0 => {
                let (away, side) = (ear.distance(at), (ear.side)(at));
                to.play_distant(e, curves, away, side, &Muffle::default());
            }
            _ => to.play_at(e, 0.0, false, gain),
        }
    }

    fn add(&mut self, puff: Puff, lasts: f32, grows: f32, moves: Vec3) {
        self.brief.push(Brief {
            puff,
            age: 0.0,
            lasts,
            grows,
            moves,
        });
    }

    fn explode(&mut self, at: Vec3) {
        let at = at + up(30.0);
        self.add(light(at, 900.0, [2.4, 1.3, 0.45], 0.6), 0.2, 1.1, up(0.0));
        let mut ring = light(at, 120.0, AMBER, 1.0);
        ring.kind = Kind::Shell;
        self.add(ring, 0.4, 5.6, up(0.0));
        for k in 0..6 {
            let turn = k as f32 * 2.4;
            let off = vec3(turn.cos(), turn.sin(), 0.25 + 0.2 * (k % 3) as f32);
            let fire = Puff {
                kind: Kind::Smoke,
                center: at + off * if k == 0 { 0.0 } else { 90.0 },
                radius: 90.0 + 18.0 * (k % 3) as f32,
                color: [0.13, 0.12, 0.12, 0.92],
                heat: 1.0,
                dense: 0.8,
            };
            let lasts = 1.1 + 0.15 * k as f32;
            self.add(fire, lasts, 2.6, off * 85.0 + up(45.0));
        }
    }

    /// The charge of a match in rounds goes off: much larger than any other, and everybody hears it.
    pub fn blow(&mut self, at: Vec3, to: &mut dyn Speaker, ear: &Ear) {
        self.play(to, "boom", None, ear, 1.0);
        self.explode(at);
        let at = at + up(60.0);
        let mut ring = light(at, 260.0, AMBER, 1.0);
        ring.kind = Kind::Shell;
        self.add(ring, 1.3, 13.0, up(0.0));
        self.add(light(at, 2600.0, [2.4, 1.1, 0.3], 0.7), 0.9, 1.3, up(0.0));
        for k in 0..14 {
            let turn = k as f32 * 2.4;
            let high = 0.15 + 0.5 * (k % 4) as f32;
            let off = vec3(turn.cos(), turn.sin(), high);
            let fire = Puff {
                kind: Kind::Smoke,
                center: at + off * 260.0,
                radius: 260.0 + 60.0 * (k % 3) as f32,
                color: [0.12, 0.11, 0.11, 0.94],
                heat: 1.0,
                dense: 0.8,
            };
            self.add(fire, 2.4 + 0.12 * k as f32, 2.8, off * 420.0 + up(120.0));
        }
    }

    /// Something short of the charge: "beep", "pop" or "ready". `at`: none when everybody hears it alike.
    pub fn signal(&mut self, name: &str, at: Vec3, to: &mut dyn Speaker, ear: &Ear, gain: f32) {
        self.play(to, name, Some(at), ear, gain);
        let (size, color) = if name == "beep" {
            (95.0, AMBER)
        } else {
            (300.0, MINT)
        };
        self.add(light(at + up(25.0), size, color, 1.0), 0.2, 1.4, up(0.0));
    }

    /// Takes what happened out of the kit.
    pub fn update(&mut self, kit: &mut Kit, to: &mut dyn Speaker, ear: &Ear, feet: Vec3) {
        for e in std::mem::take(&mut kit.events) {
            let mine = matches!(e.name, "heal" | "dash" | "ready" | "ultimate");
            self.play(to, e.name, (!mine).then_some(e.at), ear, e.strength);
            match e.name {
                "reset" => self.brief.clear(),
                "heal" => self.healing = 2.4,
                "pop" => {
                    self.add(light(e.at, 260.0, MINT, 0.5), 0.3, 1.5, up(0.0));
                }
                "beep" => self.add(light(e.at, 75.0, AMBER, 1.0), 0.16, 1.4, up(0.0)),
                "boom" => self.explode(e.at),
                "dash" => {
                    for k in 0..5 {
                        let at = e.at + up(25.0 + 32.0 * k as f32);
                        self.add(light(at, 42.0, MINT, 0.35), 0.35, 1.8, up(0.0));
                    }
                }
                _ => {}
            }
        }
        self.every += ear.dt;
        while self.every > 0.02 {
            self.every -= 0.02;
            for s in &kit.thrown {
                let color = self.tint(kit, s.id);
                self.add(light(s.pos, 11.0, color, 0.8), 0.32, 0.5, up(0.0));
            }
            if self.healing > 0.0 {
                self.healing -= 0.02;
                self.count += 1;
                // some sparks rise around whoever gets better
                if self.count.is_multiple_of(4) {
                    let turn = self.count as f32 * 0.6;
                    let far = 70.0 + 35.0 * (self.count as f32 * 1.7).sin();
                    let at = feet + vec3(turn.cos() * far, turn.sin() * far, 70.0);
                    self.add(light(at, 5.0, MINT, 1.0), 0.9, 0.6, up(95.0));
                }
            }
        }
        for b in &mut self.brief {
            b.age += ear.dt;
        }
        self.brief.retain(|b| b.age < b.lasts);
    }

    fn tint(&self, kit: &Kit, id: i32) -> [f32; 3] {
        if kit.charge == Some(id) { AMBER } else { MINT }
    }

    /// `part`: how much of the next step has gone by.
    pub fn draw(&mut self, v: &mut Renderer, f: &Frame, kit: &Kit, part: f32) {
        if self.brief.is_empty() && kit.clouds.is_empty() && kit.thrown.is_empty() {
            return;
        }
        let mut all: Vec<Puff> = self.brief.iter().map(Brief::now).collect();
        for c in &kit.clouds {
            all.push(Puff {
                kind: Kind::Smoke,
                center: c.center,
                // the edge of what is seen lies a little inside the ball
                radius: c.radius() * 1.12,
                color: SMOKE,
                heat: 0.0,
                dense: 1.0,
            });
        }
        for s in &kit.thrown {
            let at = s.before + (s.pos - s.before) * part;
            let [r, g, b] = self.tint(kit, s.id);
            all.push(Puff {
                kind: Kind::Solid,
                center: at,
                radius: 5.5,
                color: [r, g, b, 1.0],
                heat: 0.0,
                dense: 1.0,
            });
            all.push(light(at, 20.0, [r, g, b], 0.5));
        }
        let under = Under {
            sun: f.sun,
            air: f.air,
            now: f.now,
        };
        self.puffs.draw(v, f.cam, &under, &mut all);
    }
}
