//! Skins on our weapons in the shooter: their shapes and surfaces, the parts that they add, and their own movements.

use super::*;
use crate::arms::skin::{self, Cue, Hull, Skin};
use crate::surface::Surface;
use std::path::Path;
use std::sync::Arc;
use valengine::render::living::{Glow, NUMBERS, Numbers};

/// A part that a skin adds, and how it moves.
pub(super) struct Extra {
    /// Its number in the skin, and which copy it is.
    key: String,
    copy: f32,
    seat: At,
    /// -1 on the other side, where everything is a mirror image.
    way: f32,
    /// How much smaller it gets for somebody who aims.
    folds: f32,
    kick: f32,
}

impl Extra {
    /// From the body of the weapon. `aims`: 0 at the hip, 1 at the eye.
    pub fn pose(&self, n: &Now, aims: f32) -> (At, f32) {
        let (mut by, mut turn, mut size) = (Vec3::ZERO, Vec3::ZERO, 1.0);
        if let Some((m, t)) = n.plays
            && let Some(keys) = m.pieces.get(&self.key).or(m.pieces.get("all"))
        {
            (by, turn, size) = sample(keys, t - self.copy * m.stagger);
        }
        size *= 1.0 - self.folds * aims;
        let by = vec3(-by.x * self.way, by.y, by.z) * 0.01 + Vec3::Y * self.kick * n.kick;
        let turn = vec3(turn.x, turn.y * self.way, turn.z * self.way);
        (self.seat.then(At(by, turned(turn))), size.max(0.01))
    }
}

/// What a skin changes of the movements. Without one everything is as usual.
#[derive(Default)]
pub(super) struct Style<'a> {
    pub skin: Option<&'a Skin>,
    /// What is heard at the cues of each moment, by its place in the list of sounds.
    pub cues: HashMap<String, Vec<(f32, usize)>>,
}

impl Style<'_> {
    fn find(&self, name: &str) -> Option<&Moment> {
        self.skin?.moments.get(name)
    }
    /// The sounds of a moment that takes `k` times as long, or else the usual ones.
    fn sounds(&self, name: &str, k: f32, usual: &[(f32, usize)]) -> Vec<(f32, usize)> {
        self.cues.get(name).filter(|c| !c.is_empty()).map_or(usual.to_vec(), |c| c.iter().map(|(t, s)| (t * k, *s)).collect())
    }
}

/// How long each action takes with a skin, and which moment it plays at which speed.
fn timing(name: &str, moment: Option<&Moment>, usual: f32) -> (f32, f32) {
    let Some(own) = moment.map(|m| m.seconds) else { return (usual, 1.0) };
    match name {
        names::EQUIP | names::INSPECT => (own, 1.0),
        names::FAST_EQUIP => (own * 0.6, 1.0 / 0.6),
        // It has to fit the time that the weapon takes.
        names::RELOAD | names::ATTACK_ALT => (usual, own / usual),
        _ => (usual.max(own.min(1.2)), 1.0),
    }
}

/// Which moment of a skin belongs to an action.
fn moment_of(s: &Style, name: &str, blade: bool) -> Option<&'static str> {
    let has = |n: &'static str| s.find(n).map(|_| n);
    match name {
        names::EQUIP | names::FAST_EQUIP => has("draw"),
        names::INSPECT => if blade { has("look-blade").or(has("look")) } else { has("look") },
        names::RELOAD => has("reload"),
        names::ATTACK2 => has("fire-2").or(has("fire")),
        names::ATTACK3 | names::ATTACK_ALT => has("fire-3").or(has("fire")),
        names::SHOOT | names::SHOOT_AIMING | names::ATTACK1 => has("fire"),
        _ => None,
    }
}

fn shot_lasts(g: &Gun) -> f32 {
    if g.pump { (0.95 / g.rate).min(0.85) } else { 0.28 }
}

/// Every action of a weapon that isn't laid over others.
pub(super) fn moves(p: &mut Player, gun: Option<&Gun>, s: &Sounds, style: &Style) {
    let blade = gun.is_none();
    let play = |p: &mut Player, name: &str, usual: f32, blend: [f32; 2], sounds: &[(f32, usize)], now: &dyn Fn(f32) -> Now<'static>| {
        let own = moment_of(style, name, blade).and_then(|n| Some((n, style.find(n)?)));
        let (seconds, rate) = timing(name, own.map(|m| m.1), usual);
        let sounds = own.map_or(sounds.to_vec(), |m| style.sounds(m.0, 1.0 / rate, sounds));
        p.act(name, seconds, blend, &sounds, |t| {
            let n = now(t);
            let Some((_, m)) = own else { return n };
            let usual = m.weapon.is_empty();
            Now { plays: Some((m, t * rate)), comes: n.comes.filter(|_| usual), swing: n.swing.filter(|_| usual), ..n }
        });
    };
    play(p, names::IDLE, 1.0 / RATE, [0.0; 2], &[], &|_| Now::default());
    let draw = gun.map_or(0.5, |g| g.draw);
    for (name, lasts) in [(names::EQUIP, draw), (names::FAST_EQUIP, draw * 0.6)] {
        play(p, name, lasts, [0.0, 0.1], &[(0.02, s.out)], &|t| Now { comes: Some(t / lasts.min(0.45)), ..Default::default() });
    }
    if moment_of(style, names::INSPECT, blade).is_none() {
        let look = moment(if blade { BLADE_LOOK } else { LOOK });
        p.act(names::INSPECT, look.seconds, [0.15, 0.2], &[], |t| Now { plays: Some((&look, t)), ..Default::default() });
    } else {
        play(p, names::INSPECT, 1.0, [0.15, 0.2], &[], &|_| Now::default());
    }
    let Some(g) = gun else {
        for (name, side) in [(names::ATTACK1, 1.0), (names::ATTACK2, -1.0), (names::ATTACK3, 1.0)] {
            play(p, name, 0.45, [0.0, 0.1], &[(0.01, s.swing)], &|t| Now { swing: Some((t / 0.4, side)), ..Default::default() });
        }
        play(p, names::ATTACK_ALT, 0.9, [0.0, 0.12], &[(0.2, s.swing)], &|t| Now { swing: Some(((t - 0.15) / 0.55, 1.0)), ..Default::default() });
        return;
    };
    play(p, names::AIM, 1.0 / RATE, [0.0; 2], &[], &|_| Now { aim: 1.0, ..Default::default() });
    let (out, into, bolt) = ((g.reload * 0.16, s.out), (g.reload * 0.62, s.into), (g.reload * 0.84, s.bolt));
    play(p, names::RELOAD, g.reload, [0.08, 0.12], &[out, into, bolt], &|t| Now { loads: Some(t / g.reload), ..Default::default() });
    let worked = [(0.32, s.bolt)];
    for (name, aim) in [(names::SHOOT, 0.0), (names::SHOOT_AIMING, 1.0)] {
        play(p, name, shot_lasts(g), [0.0, 0.08], if g.pump { &worked } else { &[] }, &|t| {
            let by_hand = if g.pump && (0.25..0.75).contains(&t) { ((t - 0.25) / 0.5 * PI).sin() } else { 0.0 };
            // The blow comes at once, and the action goes back within one picture.
            let blow = (0.35 + g.kick * 0.28).min(2.2) * (-11.0 * t).exp() * soft(t / 0.025);
            Now { aim, kick: blow, back: if g.pump { by_hand } else { (1.0 - t * 14.0).clamp(0.0, 1.0) }, ..Default::default() }
        });
    }
    if g.pump {
        // It flies out when the action is drawn back.
        p.clips.iter_mut().filter(|c| c.of == 1 && (c.name == names::SHOOT || c.name == names::SHOOT_AIMING)).for_each(|c| c.casings = vec![0.42]);
    }
}

/// How bright a skin gets during its actions, and how much of it has appeared.
fn glows(style: &Style, gun: Option<&Gun>) -> Vec<(String, Glow)> {
    let blade = gun.is_none();
    let stretched = |list: &[[f32; 2]], rate: f32| list.iter().map(|[t, v]| [t / rate, *v]).collect();
    let mut all = vec![];
    let guns = [names::EQUIP, names::FAST_EQUIP, names::INSPECT, names::RELOAD, names::SHOOT, names::SHOOT_AIMING];
    let blades = [names::EQUIP, names::FAST_EQUIP, names::INSPECT, names::ATTACK1, names::ATTACK2, names::ATTACK3, names::ATTACK_ALT];
    for name in if blade { &blades[..] } else { &guns[..] } {
        let usual = match (*name, gun) {
            (names::RELOAD, Some(g)) => g.reload,
            (names::ATTACK_ALT, _) => 0.9,
            _ => 0.3,
        };
        let m = moment_of(style, name, blade).and_then(|n| style.find(n));
        let rate = timing(name, m, usual).1;
        let mut light = m.map_or(vec![], |m| stretched(&m.light, rate));
        if let Some(g) = gun.filter(|_| light.is_empty() && (*name == names::SHOOT || *name == names::SHOOT_AIMING)) {
            // Every shot wakes its patterns a little.
            let k = (0.35 + g.kick * 0.28).min(2.2) * 0.9;
            light = vec![[0.0, 0.0], [0.03, k * 0.8], [0.1, k * 0.33], [0.3, 0.0]];
        }
        all.push((name.to_string(), Glow { light, reveal: m.map_or(vec![], |m| stretched(&m.reveal, rate)) }));
    }
    if let Some(m) = style.find("down") {
        all.push((names::KILL.to_string(), Glow { light: m.light.clone(), reveal: vec![] }));
    }
    all
}

impl Coat<'_> {
    /// The numbers of something that lives, once for everything that has the same.
    fn lives_as(&mut self, n: Numbers) -> usize {
        let all = &mut self.lives.numbers;
        all.iter().position(|o| *o == n).unwrap_or_else(|| {
            all.push(n);
            all.len() - 1
        })
    }
    fn lively(&mut self, paint: i32, which: usize, ink: bool) {
        let of = &mut self.lives.of;
        of.resize(of.len().max(paint as usize + 1), [-1, 0]);
        of[paint as usize] = [which as i32, i32::from(ink)];
    }
    /// A paint of its own for a whole surface.
    fn whole(&mut self, name: &str, color: i32, normal: i32, mra: i32, tint: [f32; 3], glows: bool) -> i32 {
        self.file.materials.push(val::Material { name: name.into(), mode: 1, color, normal, mra, tint, color2: -1, normal2: -1, mra2: -1, options: if glows { 64 } else { 0 }, tint2: [1.0; 3], ao: [0.0; 3], power: 1.0, glow: 0.0, x: val::USUAL_X });
        self.file.materials.len() as i32 - 1
    }
    /// The paint of a surface with pictures of its own, or what lives on the plain materials.
    fn surface(&mut self, s: &Surface) -> (Option<i32>, usize) {
        let mut n: Numbers = [[0.0; 4]; NUMBERS];
        let Some(living) = &s.living else {
            let t = s.info.toon.clone().unwrap_or_default();
            let four = |[r, g, b]: [f32; 3], w: f32| [r, g, b, w];
            let slip = |left: bool| t.slip.as_ref().map_or([0.0; 4], |s| four(if left { s.left } else { s.right }, s.wide));
            n[NUMBERS - 4] = four(t.shade, t.edge);
            // Millimetres there, centimetres here.
            n[NUMBERS - 3] = four(t.line, t.line_width * 0.1);
            (n[NUMBERS - 2], n[NUMBERS - 1]) = (slip(true), slip(false));
            let color = s.color.as_ref().map(|p| self.add(p, true));
            let paint = self.whole("Ink", color.unwrap_or(-1), -1, -1, if color.is_some() { [1.0; 3] } else { s.info.color }, s.info.glow > 0.0);
            let which = self.lives_as(n);
            self.lively(paint, which, true);
            return (Some(paint), which);
        };
        n[0] = living.front;
        for (to, from) in n[1..].iter_mut().zip(living.data()) {
            *to = from;
        }
        // Corners bring their place on the whole weapon.
        n[1][..3].fill(0.0);
        let which = self.lives_as(n);
        let (Some(tint), Some(fine), Some(marks)) = (&s.color, &s.fine, &s.extra) else { return (None, which) };
        // All parts of a weapon share their pictures.
        let known = self.lives.of.iter().position(|o| *o == [which as i32, 0] && n[1][3] > 50.0);
        let paint = known.map_or_else(|| {
            let (c, f, m) = (self.add(tint, true), self.add(fine, false), self.add(marks, true));
            self.whole("Sculpted", c, f, m, [1.0; 3], false)
        }, |k| k as i32);
        self.lively(paint, which, false);
        (Some(paint), which)
    }

    /// One part of a weapon with a skin. `grown`: how much larger than it was made.
    fn worn(&mut self, to: &mut Sorted, m: &Model, bone: u8, grown: f32) {
        let (size, centre) = (m.size * grown, m.centre * grown);
        for (range, which) in &m.mesh.groups {
            let Some(surface) = m.surfaces.get(*which) else { continue };
            let (own, lives) = self.surface(surface);
            let ink = surface.living.is_none();
            for t in m.mesh.indices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
                let code = m.mesh.vertices[t[0] as usize].part;
                let material = material_of(code);
                let paint = own.unwrap_or_else(|| {
                    let plain = self.paint(material, [(code >> 16) as u8, (code >> 8) as u8, code as u8]);
                    self.living.get(&(plain, lives)).copied().unwrap_or_else(|| {
                        // The same once more, as the plain one can be part of something that doesn't live.
                        let again = self.file.materials[plain as usize].clone();
                        self.file.materials.push(again);
                        let k = self.file.materials.len() as i32 - 1;
                        self.lively(k, lives, false);
                        self.living.insert((plain, lives), k);
                        k
                    })
                });
                for i in t {
                    let c = &m.mesh.vertices[*i as usize];
                    let n = Vec3::from(c.normal);
                    let p = Vec3::from(c.pos) * size + centre;
                    let tangent = if c.tangent == [0.0; 3] { tangent_for(n) } else { c.tangent.into() };
                    let tile = MATERIALS[material as usize][0];
                    let uv = if own.is_some() { c.uv } else { [c.uv[0] * (tangent * size).length() / tile, -c.uv[1] * (n.cross(tangent) * size).length() / tile] };
                    let real = |d: Vec3| (AXES * (d / m.size.max(Vec3::splat(1e-4)))).normalize_or(Vec3::Y);
                    let shared = if ink { real(tangent) } else { real(n) };
                    to.0.entry(paint).or_default().push(Corner { p: v(AXES * p * UNITS), n: v(real(n)), uv, bones: [bone, 0, 0, 0], parts: WHOLE });
                    to.1.entry(paint).or_default().push(Worn { place: p.to_array(), shared: shared.to_array(), code: if ink { 0 } else { code } });
                }
            }
        }
    }
}

/// The same sound higher or lower.
fn pitched(s: &[i16], pitch: f32) -> Vec<i16> {
    let (two, count) = (s.as_chunks::<2>().0, (s.len() as f32 / 2.0 / pitch) as usize);
    (0..count).filter_map(|k| {
        let at = k as f32 * pitch;
        let (a, b) = (two.get(at as usize)?, two.get(at as usize + 1)?);
        Some([0, 1].map(|e| (f32::from(a[e]) + (f32::from(b[e]) - f32::from(a[e])) * at.fract()) as i16))
    }).flatten().collect()
}

/// The file of a skin on one weapon. Only its surfaces, shapes and movements are in it: the numbers and the arms are those of the plain one.
pub fn dressed(name: &str, skin_name: &str, root: &Path, painter: Painter, heard: Listener) -> Result<Vec<u8>, String> {
    let (gun, arm) = find(name)?;
    let skin: Arc<Skin> = crate::kept::load(root, skin_name)?;
    let part = |p: &str| crate::arms::make(&format!("arms/{arm}-{p}/{skin_name}"), root).ok();
    let mut held = Held { at: points(arm), blade: gun.is_none(), extras: vec![], lift: 0.0 };
    let mut coat = Coat::new(painter, WeaponFile::default());
    let mut shape = Sorted::default();
    let mut body = part("body").ok_or_else(|| format!("the skin '{skin_name}' can't be made for the {arm}"))?;
    let aims = gun.is_some_and(|g| !g.scope);
    let mut all = vec![];
    for (k, p) in [(1, ""), (2, "magazine"), (3, "action")] {
        let mut other = part(p);
        let Some(m) = (if k == 1 { Some(&mut body) } else { other.as_mut() }) else { continue };
        if aims {
            free_sight(m, held.from());
            all.extend(faces(m));
        }
        coat.worn(&mut shape, m, k, 1.0);
    }
    if aims {
        held.lift = lifted(&all, held.from());
    }

    let front = held.point("muzzle").or(held.point("tip")).unwrap_or(Vec3::Z * 0.2);
    let (hull, back) = (Hull::of(&body), body.centre.z - body.size.z * 0.5);
    let mut models: HashMap<usize, Model> = HashMap::new();
    let mut bones: Vec<(String, i32)> = ON_WEAPON.iter().map(|(n, p)| ((*n).into(), *p)).collect();
    let mut spins = vec![];
    for place in skin.places(skin::fit(front.z)) {
        if let std::collections::hash_map::Entry::Vacant(e) = models.entry(place.piece) {
            e.insert(skin.piece(place.piece)?);
        }
        let m = &models[&place.piece];
        let seat = skin::seat(&skin, &place, &hull, m, front, back);
        let three = |k: &str| Vec3::from_array([0, 1, 2].map(|i| seat[k][i].as_f64().unwrap_or(0.0) as f32));
        let number = |k: &str| seat[k].as_f64().unwrap_or(0.0) as f32;
        let (bone, way) = (bones.len(), number("way"));
        coat.worn(&mut shape, m, bone as u8, place.grown);
        bones.push((format!("Piece{}", bone - ON_WEAPON.len()), 1));
        if number("spin") != 0.0 {
            // Seen in a mirror, everything turns the other way.
            spins.push((bones[bone].0.clone(), -number("spin") * way));
        }
        let at = At(three("at"), turned(three("turn")));
        let blocks = aims && faces(m).iter().any(|t| in_the_way(&t.map(|p| at.of(p * place.grown)), held.from()));
        let folds = if blocks { 0.99 } else if seat["folds"] == true { 0.5 } else { 0.0 };
        held.extras.push(Extra { key: place.piece.to_string(), copy: place.copy as f32, seat: at, way, folds, kick: number("kick") });
    }
    let rest = weapon_of(&held.pose(&Now::default()), &held).into_iter().enumerate();
    // The corners of added parts are measured from their own foot.
    let rest = rest.map(|(k, b)| if k < ON_WEAPON.len() { b } else { STILL }).collect();
    let bones: Vec<(&str, i32)> = bones.iter().map(|(n, p)| (n.as_str(), *p)).collect();
    let shape = shape.shape(&bones, rest);

    let mut f = std::mem::take(&mut coat.file);
    let mut add = |name: &str, gain: f32, pitch: f32, versions: u32| -> Result<usize, String> {
        let mut all = heard(name, versions)?;
        if (pitch - 1.0).abs() > 0.01 {
            all.iter_mut().for_each(|s| *s = pitched(s, pitch));
        }
        f.sounds.push(valengine::make::weapon::Heard { name: format!("{name} {pitch}"), gain, versions: all });
        Ok(f.sounds.len() - 1)
    };
    let s = Sounds { out: add("reload-out", 0.6, 1.0, 1)?, into: add("reload-in", 0.6, 1.0, 1)?, bolt: add("reload-bolt", 0.6, 1.0, 1)?, swing: add("knife-swing", 0.7, 1.0, 2)? };
    let mut style = Style { skin: Some(&skin), cues: HashMap::new() };
    for (name, m) in &skin.moments {
        // One that isn't there stays silent, as in every other game.
        let one = |c: &Cue| Some((c.at, add(Some(&c.sound).filter(|s| !s.is_empty())?, c.volume.unwrap_or(1.0) * 0.6, c.pitch.unwrap_or(1.0).clamp(0.25, 4.0), 1).ok()?));
        style.cues.insert(name.clone(), m.cues.iter().filter_map(one).collect());
    }
    let shot = gun.and_then(|g| {
        let own = Some(&skin.shot).filter(|s| !s.is_empty()).and_then(|n| add(n, 0.85, 1.0, 3).ok());
        own.or_else(|| add(g.sound, 0.85, 1.0, 3).ok())
    });
    coat.file = f;
    let mut p = Player { held, clips: vec![] };
    moves(&mut p, gun, &s, &style);
    if let Some(g) = gun {
        let brass = coat.paint(Material::Gold, [0xc8, 0x8f, 0x3c]);
        coat.file.casing = falls_out(g, &p.held, brass);
    }
    let mut lives = coat.lives;
    lives.of.resize(coat.file.materials.len(), [-1, 0]);
    lives.glows = glows(&style, gun);
    let mut f = coat.file;
    (f.weapon, f.clips, f.shot, f.spins, f.lives, f.blade) = (shape, p.clips, shot, spins, Some(lives), gun.is_none());
    Ok(write_weapon(&f))
}

/// Lines from the eye that have to be free when a weapon is aimed: how far they go to the side and up on the way of one metre.
const SEEN: [(f32, f32); 5] = [(0.0, 0.004), (0.005, 0.005), (-0.005, 0.005), (0.0, 0.008), (0.0, 0.012)];
type Faces = Vec<[Vec3; 3]>;

/// Where a model is on the weapon, in metres.
pub(super) fn faces(m: &Model) -> Faces {
    m.mesh.indices.as_chunks::<3>().0.iter().map(|t| t.map(|i| Vec3::from(m.mesh.vertices[i as usize].pos) * m.size + m.centre)).collect()
}

fn in_the_way(t: &[Vec3; 3], eye: Vec3) -> bool {
    let (a, b) = (t[1] - t[0], t[2] - t[0]);
    SEEN.iter().any(|(x, y)| {
        let way = vec3(*x, *y, 1.0);
        let p = way.cross(b);
        let d = a.dot(p);
        let from = (eye - t[0]) / if d.abs() < 1e-12 { f32::NAN } else { d };
        let (u, q) = (from.dot(p), from.cross(a));
        let w = way.dot(q);
        u >= 0.0 && w >= 0.0 && u + w <= 1.0 && b.dot(q) > 0.02
    })
}

/// How high a weapon is right before the eye, in metres. Some skins have a stock that reaches up to it.
fn before(all: &Faces, eye: Vec3) -> f32 {
    const PARTS: usize = 12;
    let ahead = |p: &Vec3| (-0.01..0.1).contains(&(p.z - eye.z)) && p.x.abs() < 0.012;
    all.iter()
        .filter(|t| t.iter().any(|p| p.y > eye.y - 0.01) && t.iter().any(|p| p.z > eye.z - 0.01) && t.iter().any(|p| p.z < eye.z + 0.1))
        .flat_map(|t| (0..=PARTS).flat_map(move |i| (0..=PARTS - i).map(move |j| (t[0] * i as f32 + t[1] * j as f32 + t[2] * (PARTS - i - j) as f32) / PARTS as f32)))
        .filter(ahead)
        .fold(f32::NEG_INFINITY, |h, p| h.max(p.y))
}

/// How much higher the eye has to be to see past a weapon, in metres. A skin can be higher than the weapon that it is on.
pub(super) fn lifted(all: &Faces, eye: Vec3) -> f32 {
    let near: Faces = all.iter().filter(|t| t.iter().any(|p| p.y > eye.y - 0.002) && t.iter().any(|p| p.z > eye.z)).copied().collect();
    let free = |up: &f32| !near.iter().any(|t| in_the_way(t, eye + Vec3::Y * *up));
    let least = (0..50).map(|k| k as f32 * 0.001).find(free).unwrap_or(0.0);
    let high = before(all, eye) - eye.y;
    if high < -0.004 {
        return least;
    }
    // With some room over it, or it would fill half of the picture. Above that, the ring of a sight may begin.
    [0.012, 0.009, 0.006, 0.003].into_iter().flat_map(|room| (0..3).map(move |k| high + room + k as f32 * 0.001)).filter(|up| *up >= least).find(free).unwrap_or(least)
}

/// Takes out small things that stand on their own right where the player looks along: a spike behind a ring, for example.
fn free_sight(m: &mut Model, eye: Vec3) {
    let all = faces(m);
    let hit: Vec<usize> = all.iter().enumerate().filter(|(_, t)| in_the_way(t, eye)).map(|t| t.0).collect();
    if hit.is_empty() {
        return;
    }
    // Triangles with a corner at the same place belong together.
    let mut ids: HashMap<[i32; 3], usize> = HashMap::new();
    let corners: Vec<[usize; 3]> = all.iter().map(|t| t.map(|p| {
        let next = ids.len();
        *ids.entry((p * 20_000.0).round().as_ivec3().to_array()).or_insert(next)
    })).collect();
    let mut of: Vec<usize> = (0..ids.len()).collect();
    fn top(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    for t in &corners {
        let a = top(&mut of, t[0]);
        for k in &t[1..] {
            let b = top(&mut of, *k);
            of[b] = a;
        }
    }
    let of: Vec<usize> = corners.iter().map(|c| top(&mut of, c[0])).collect();
    let mut gone: Vec<usize> = hit.iter().map(|k| of[*k]).collect();
    gone.sort_unstable();
    gone.dedup();
    gone.retain(|one| {
        let places = || all.iter().zip(&of).filter(|(_, o)| *o == one).flat_map(|t| t.0);
        let (low, high) = places().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(l, h), p| (l.min(*p), h.max(*p)));
        (high - low).max_element() < 0.1
    });
    if gone.is_empty() {
        return;
    }
    let stays = |range: std::ops::Range<u32>| -> Vec<u32> { (range.start as usize / 3..range.end as usize / 3).filter(|k| !gone.contains(&of[*k])).flat_map(|k| m.mesh.indices[k * 3..k * 3 + 3].to_vec()).collect() };
    let groups: Vec<_> = if m.mesh.groups.is_empty() { vec![(0..m.mesh.indices.len() as u32, 0)] } else { m.mesh.groups.clone() };
    let (mut order, mut made) = (vec![], vec![]);
    for (range, which) in groups {
        let from = order.len() as u32;
        order.extend(stays(range));
        made.push((from..order.len() as u32, which));
    }
    m.mesh.indices = order;
    if !m.mesh.groups.is_empty() {
        m.mesh.groups = made;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::Kept;

    #[test]
    fn every_sight_stays_free() {
        let none = Path::new("none");
        for g in GUNS.iter().filter(|g| !g.scope) {
            for skin in std::iter::once("1").chain(Skin::ready().iter().map(|r| r.0)) {
                let mut held = Held { at: points(g.arm), blade: false, extras: vec![], lift: 0.0 };
                let mut all = vec![];
                for p in ["body", "action"] {
                    if let Ok(mut m) = crate::arms::make(&format!("arms/{}-{p}/{skin}", g.arm), none) {
                        if skin != "1" {
                            free_sight(&mut m, held.from());
                        }
                        all.extend(faces(&m));
                    }
                }
                held.lift = lifted(&all, held.from());
                assert!(held.lift < 0.036, "{} {skin}: {} cm", g.arm, held.lift * 100.0);
                assert!(!all.iter().any(|t| in_the_way(t, held.from())), "{} {skin} is in the way", g.arm);
            }
        }
    }

    #[test]
    fn a_skin_can_be_made_for_every_weapon() {
        let plain = |_: Material, _: u32| [image::RgbaImage::new(4, 4), image::RgbaImage::new(4, 4)];
        let quiet = |_: &str, n: u32| Ok(vec![vec![0; 64]; n as usize]);
        for name in GUNS.iter().map(|g| g.name).chain([KNIFE]) {
            for skin in ["night-orrery", "first-print"] {
                let b = dressed(name, skin, Path::new("none"), &plain, &quiet).unwrap();
                assert!(b.windows(4).any(|w| w == valengine::render::living::MARK), "{name} {skin}");
            }
        }
        assert!(dressed("Rifle", "nothing", Path::new("none"), &plain, &quiet).is_err());
    }
}
