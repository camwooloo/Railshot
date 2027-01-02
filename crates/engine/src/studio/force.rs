//! Two things that no instrument can play: a blast, which is a shot or an explosion, and the parts of a machine that meet, as in locks,
//! bolts and magazines. Each is worked out as a whole from what happens in the air, a little different every time.

use super::dsp::{Pair, RATE, Random, Soft, Svf, Tuned, sides};
use super::patch::Patch;
use std::f32::consts::TAU;

fn peak(d: &[Pair]) -> f32 {
    d.iter().flatten().fold(1e-6, |a: f32, v| a.max(v.abs()))
}
/// Bends loud things back softly, more on the one side than on the other, as a microphone near a gun does.
fn press(x: f32, push: f32) -> f32 {
    let x = x * push;
    (x + 0.12 * x * x / (1.0 + x * x)).tanh()
}

/// A wave of pressure, the gas that roars out behind it, a blow in the chest, and what comes back from the walls.
/// The note is the size of it: high for a small pistol, low for a cannon.
pub fn blast(p: &Patch, hz: f32, v: f32, r: &mut Random) -> Vec<Pair> {
    let size = (110.0 / hz).clamp(0.2, 4.0);
    let (powder, hz) = (p.powder * (0.5 + 0.5 * v), hz * r.range(0.97, 1.03));
    let gas = (0.011 + 0.03 * powder) * size.sqrt();
    let thump = (0.028 + 0.075 * powder) * size.sqrt();
    let near = ((gas * 7.0).max(thump * 6.0).min(1.4) * RATE) as usize;
    // Nothing for the first half of a thousandth of a second, in which every instrument fades in.
    let quiet = (0.0005 * RATE) as usize;
    let mut d = vec![[0f32; 2]; near];

    // The bullet is faster than its own sound: a tear of a third of a millisecond, before everything else.
    let ahead = if p.crack > 0.0 { (0.0009 * RATE) as usize } else { 0 };
    let tear = 0.00034 * RATE;
    for (i, o) in d.iter_mut().enumerate().take(tear as usize * 2) {
        let t = i as f32 / tear;
        let n = if t < 1.0 { 1.0 - 2.0 * t } else { -(2.0 - t) * 0.35 };
        *o = o.map(|x| x + n * p.crack * 1.5);
    }
    // The wave itself: up at once, down below the air around it, and back.
    let wave = 0.00085 * size;
    let hot = 2.0 + 6.5 * p.bright;
    let (mut low, mut lows) = ([Svf::default(); 2], [Svf::default(); 2]);
    let mut slow = Soft::default();
    let bands = [(3.1, 1.7, 1.0, 0.85), (6.4, 2.0, 0.62, 0.6), (11.5, 2.2, 0.55, 0.42)].map(|(k, q, a, f)| (Tuned::new(hz * k * r.range(0.95, 1.05), q), a, f));
    let mut bark = [[Svf::default(); 2]; 3];
    let (mut phase, mut tuned) = (0.0f32, Tuned::new(9000.0, 0.6));
    for (i, o) in d[ahead..].iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let w = t / wave;
        let front = (1.0 - w) * (-1.15 * w).exp() * 2.1;
        if i % 16 == 0 {
            tuned = Tuned::new(700.0 + hot * 1900.0 * (-t / (gas * 0.55)).exp(), 0.62);
        }
        // Gas tears itself apart, so its noise comes in rags.
        let rag = 0.35 + 3.2 * slow.low(r.both(), Soft::tuned(420.0)).abs() * 6.0;
        let whole = r.both();
        // The first three thousandths of a second are what makes it hard.
        let first = (-t / 0.003).exp() * (t / 0.0002).min(1.0);
        let fade = (-t / gas).exp() * (t / 0.0004).min(1.0);
        let f = hz * 0.46 * (1.0 + 2.4 * (-t / (0.016 * size)).exp());
        phase = (phase + f / RATE).fract();
        let blow = (phase * TAU).sin() * (t / 0.0016).min(1.0) * (-t / thump).exp() * (0.3 + 0.55 * powder);
        for s in 0..2 {
            let air = whole * 0.72 + r.both() * 0.5;
            let y = low[s].low(air, &tuned);
            let y = lows[s].low(y, &tuned) * rag * (fade * 3.0 + first * 6.0);
            let mut x = front + y + blow;
            for (b, (t2, a, long)) in bark.iter_mut().zip(&bands) {
                x += b[s].band(air, t2) * p.bark * a * 9.0 * (-t / (gas * long * 1.5)).exp() * (t / 0.0008).min(1.0);
            }
            o[s] += x;
        }
    }
    let push = 1.6 + 0.8 * powder;
    d.splice(0..0, std::iter::repeat_n([0.0; 2], quiet));
    d.iter_mut().for_each(|o| *o = o.map(|x| press(x * 0.38, push)));
    let fading = d.len() / 5;
    d.iter_mut().rev().take(fading).enumerate().for_each(|(i, o)| *o = o.map(|x| x * i as f32 / fading as f32));

    // What the place gives back: walls one by one, each darker and later, and then all of them together.
    let (far, back) = (p.place, p.echo);
    if back > 0.0 {
        let long = 0.16 + 0.62 * far;
        let total = near + ((long * 5.0 + 0.1) * RATE) as usize;
        let dry = d.clone();
        d.resize(total, [0.0; 2]);
        let first = 0.007 + 0.05 * far;
        let mut at = first;
        for k in 0..18 {
            let pan = sides(r.both() * 0.9);
            let gain = back * 0.5 * (-at / (long * 0.85)).exp() * r.range(0.45, 1.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
            let (mut a, mut b) = (Soft::default(), Soft::default());
            let dull = Soft::tuned(600.0 + 5200.0 * (-at / (0.05 + 0.2 * far)).exp() * r.range(0.6, 1.1));
            let from = (at * RATE) as usize;
            for (o, x) in d[from.min(total)..].iter_mut().zip(&dry) {
                let y = b.low(a.low((x[0] + x[1]) * 0.5, dull), dull) * gain;
                *o = [o[0] + y * pan[0], o[1] + y * pan[1]];
            }
            at += (first * 0.5 + at * 0.16) * r.range(0.5, 1.5);
        }
        let (mut f, mut g) = ([Svf::default(); 2], [Svf::default(); 2]);
        let mut roll = [Soft::default(); 2];
        let mut tuned = Tuned::new(2000.0, 0.6);
        let floor = Tuned::new(70.0, 0.6);
        let rises = 0.012 + 0.05 * far;
        for (i, o) in d.iter_mut().enumerate() {
            let t = i as f32 / RATE - first;
            if t < 0.0 {
                continue;
            }
            if i % 32 == 0 {
                tuned = Tuned::new(280.0 + (1100.0 + 2600.0 * p.bright) * (-t / (long * 0.55)).exp(), 0.55);
            }
            // Loudness that wanders, as far walls answer one after another.
            let e = (1.0 - (-t / rises).exp()) * (-t / long).exp() * back * (0.62 + 0.4 * powder);
            for s in 0..2 {
                let wander = 0.55 + 22.0 * roll[s].low(r.both(), Soft::tuned(9.0)).abs();
                let y = f[s].low(r.both(), &tuned);
                o[s] += g[s].high(y, &floor) * e * wander.min(1.8) * 1.15;
            }
        }
    }
    let k = 0.97 / peak(&d);
    d.iter_mut().for_each(|o| *o = o.map(|x| x * k));
    d
}

/// Small parts of metal and plastic that meet: never one clean knock, but several within a few thousandths of a second, each of which
/// wakes its parts in another way. The note is how small they are.
pub fn parts(p: &Patch, hz: f32, v: f32, r: &mut Random) -> Vec<Pair> {
    let long = ((p.ring * 7.5 + 0.1 + p.gap * 1.8).min(4.0) * RATE) as usize;
    let mut d = vec![[0f32; 2]; long];
    // Pitches without any order, closer together higher up.
    let modes: Vec<(f32, f32, f32)> = (0..18)
        .map(|k| {
            let f = (hz * (1.0 + k as f32 * 0.55).powf(1.25) * r.range(0.9, 1.12)).min(15_000.0);
            (f, p.ring * (hz * 2.5 / f).powf(0.4).min(1.1) * r.range(0.5, 1.3), (-(k as f32) * (0.3 - 0.27 * p.bright)).exp() * if k < 2 { 0.3 } else { 1.0 })
        })
        .collect();
    let count = 1 + (p.rattle * 8.0) as usize;
    let mut at = 0.0;
    for k in 0..count {
        let strong = if k == 0 { 0.75 } else { r.range(0.15, 0.8) * (1.0 - 0.6 * k as f32 / count as f32) };
        // The hardest one is where things come to rest.
        let strong = if count > 2 && k == count / 2 { 1.0 } else { strong } * (0.4 + 0.6 * v);
        let from = (at * RATE) as usize;
        let pan = sides(r.both() * 0.25);
        // Hard things touch for a shorter time and wake what is high.
        let touch = (0.00015 + 0.0016 * (1.0 - p.hard)) * r.range(0.8, 1.3);
        for (f, fade, a) in &modes {
            let soft = (-(f * touch * 1.6).powi(2)).exp();
            let a = a * soft * r.range(0.15, 1.0) * strong * 0.3;
            if a < 1e-4 {
                continue;
            }
            let (mut phase, step, keep) = (0.0f32, f / RATE * r.range(0.997, 1.003), (-1.0 / (fade * RATE)).exp());
            let mut e = a;
            for o in d[from.min(long)..].iter_mut().take((fade * 7.0 * RATE) as usize) {
                phase = (phase + step).fract();
                let y = (phase * TAU).sin() * e;
                e *= keep;
                *o = [o[0] + y * pan[0], o[1] + y * pan[1]];
            }
        }
        // The touch itself, and the dull body of what is held in a hand.
        let (mut f, mut g) = (Svf::default(), Svf::default());
        let (high, body) = (Tuned::new((hz * 4.5).clamp(1200.0, 9000.0), 0.8), Tuned::new((hz * 0.42).clamp(90.0, 420.0), 1.1));
        for (i, o) in d[from.min(long)..].iter_mut().enumerate().take((0.09 * RATE) as usize) {
            let t = i as f32 / RATE;
            let n = r.both();
            let y = (f.band(n, &high) * 1.5 * (-t / (0.0012 + touch)).exp() + g.band(n, &body) * 2.6 * p.body * (-t / 0.014).exp() * (t / 0.001).min(1.0)) * strong;
            *o = [o[0] + y * pan[0], o[1] + y * pan[1]];
        }
        at += p.gap / count as f32 * r.range(0.35, 1.8);
    }
    let k = 0.9 / peak(&d);
    d.iter_mut().for_each(|o| *o = o.map(|x| x * k));
    d
}
