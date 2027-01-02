//! Pictures packed the way graphics cards read them: a fourth to an eighth of the size, and quicker to draw.
use crate::assets::materials::Texture;

/// BGRA pictures of colors as BC1, or as BC3 where something can be seen through. Others stay as they are.
pub fn packed(t: Texture) -> Texture {
    if t.format != 87
        || !t.srgb
        || t.mips.is_empty()
        || !t.w.is_multiple_of(4)
        || !t.h.is_multiple_of(4)
    {
        return t;
    }
    let clear = t.mips[0].as_chunks::<4>().0.iter().any(|p| p[3] < 250);
    let mips = (0..t.mips.len())
        .map(|k| {
            let (w, h) = t.size(k);
            pack(&t.mips[k], w as usize, h as usize, clear)
        })
        .collect();
    Texture {
        format: if clear { 3 } else { 1 },
        mips,
        ..t
    }
}

fn pack(bgra: &[u8], w: usize, h: usize, clear: bool) -> Vec<u8> {
    let p = bgra.as_chunks::<4>().0;
    let (wide, high) = (w.div_ceil(4), h.div_ceil(4));
    let size = if clear { 16 } else { 8 };
    let mut all = vec![0; wide * high * size];
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let rows = high.div_ceil(threads);
    std::thread::scope(|s| {
        for (part, out) in all.chunks_mut(rows * wide * size).enumerate() {
            s.spawn(move || {
                for (k, out) in out.chunks_exact_mut(size).enumerate() {
                    let (x, y) = (k % wide * 4, (part * rows + k / wide) * 4);
                    let block: [[u8; 4]; 16] = std::array::from_fn(|i| {
                        p[(y + i / 4).min(h - 1) * w + (x + i % 4).min(w - 1)]
                    });
                    if clear {
                        out[..8].copy_from_slice(&alphas(&block));
                        out[8..].copy_from_slice(&colors(&block));
                    } else {
                        out.copy_from_slice(&colors(&block));
                    }
                }
            });
        }
    });
    all
}

fn small(c: [f32; 3]) -> u16 {
    let n = |v: f32, most: f32| (v * most / 255.0 + 0.5).clamp(0.0, most) as u16;
    n(c[2], 31.0) << 11 | n(c[1], 63.0) << 5 | n(c[0], 31.0)
}
fn large(c: u16) -> [f32; 3] {
    let n = |v: u16, most: f32| f32::from(v) * 255.0 / most;
    [n(c & 31, 31.0), n(c >> 5 & 63, 63.0), n(c >> 11, 31.0)]
}

/// Two colors, and for each point how far it is between them.
fn colors(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let p = block.map(|p| [p[0], p[1], p[2]].map(f32::from));
    let middle: [f32; 3] = std::array::from_fn(|c| p.iter().map(|p| p[c]).sum::<f32>() / 16.0);
    // the direction in which the colors differ most
    let mut way = [1.0f32; 3];
    for _ in 0..4 {
        let mut next = [0.0; 3];
        for q in &p {
            let d: [f32; 3] = std::array::from_fn(|c| q[c] - middle[c]);
            let along: f32 = (0..3).map(|c| d[c] * way[c]).sum();
            (0..3).for_each(|c| next[c] += d[c] * along);
        }
        let long = next.iter().map(|v| v * v).sum::<f32>().sqrt();
        if long < 1e-3 {
            break;
        }
        way = next.map(|v| v / long);
    }
    let at = |q: &[f32; 3]| (0..3).map(|c| (q[c] - middle[c]) * way[c]).sum::<f32>();
    let (lo, hi) = p
        .iter()
        .map(at)
        .fold((0.0f32, 0.0f32), |(a, b), v| (a.min(v), b.max(v)));
    let in_it = (hi - lo) / 32.0;
    let end = |d: f32| small(std::array::from_fn(|c| middle[c] + way[c] * d));
    let (mut a, mut b) = (end(hi - in_it), end(lo + in_it));
    // the first being the larger one means four steps without a hole
    if a < b {
        (a, b) = (b, a);
    }
    let mut bits = 0u32;
    if a != b {
        let (x, y) = (large(a), large(b));
        let steps = [0.0, 1.0, 1.0 / 3.0, 2.0 / 3.0]
            .map(|k| -> [f32; 3] { std::array::from_fn(|c| x[c] + (y[c] - x[c]) * k) });
        for (i, q) in p.iter().enumerate() {
            let off = |s: &[f32; 3]| (0..3).map(|c| (s[c] - q[c]).powi(2)).sum::<f32>();
            let best = (0..4).min_by(|m, n| off(&steps[*m]).total_cmp(&off(&steps[*n])));
            bits |= (best.unwrap_or(0) as u32) << (2 * i);
        }
    }
    let [a0, a1] = a.to_le_bytes();
    let [b0, b1] = b.to_le_bytes();
    let [c0, c1, c2, c3] = bits.to_le_bytes();
    [a0, a1, b0, b1, c0, c1, c2, c3]
}

fn alphas(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let (hi, lo) = block
        .iter()
        .fold((0, 255), |(h, l), p| (p[3].max(h), p[3].min(l)));
    let mut bits = 0u64;
    if hi > lo {
        for (i, p) in block.iter().enumerate() {
            let k = (f32::from(hi - p[3]) * 7.0 / f32::from(hi - lo)).round() as u64;
            // 0 is the largest, 1 the smallest, and the steps between them follow
            let code = match k {
                0 => 0,
                7 => 1,
                k => k + 1,
            };
            bits |= code << (3 * i);
        }
    }
    let b = bits.to_le_bytes();
    [hi, lo, b[0], b[1], b[2], b[3], b[4], b[5]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packed_picture_keeps_its_colors() {
        let rgba: Vec<u8> = (0..64u32)
            .flat_map(|k| {
                [
                    (k % 8 * 30) as u8,
                    90,
                    (k / 8 * 20) as u8,
                    if k < 32 { 255 } else { 0 },
                ]
            })
            .collect();
        let t = packed(crate::make::map::picture(8, 8, true, &rgba));
        assert_eq!((t.format, t.mips[0].len(), t.mips.len()), (3, 64, 4));
        assert_eq!((t.mips[0][0], t.mips[0][32]), (255, 0));
        let one = [[10, 200, 60, 255]; 16];
        let c = colors(&one);
        let back = large(u16::from_le_bytes([c[0], c[1]]));
        assert!(
            back.iter()
                .zip([10.0, 200.0, 60.0])
                .all(|(a, b)| (a - b).abs() < 5.0),
            "{back:?}"
        );
    }
}
