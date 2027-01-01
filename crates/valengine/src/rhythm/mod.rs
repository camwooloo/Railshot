//! The mode in which shots follow a song.
pub mod auto_map;
pub mod beatmap;
pub mod game;
pub mod spectrum;

use std::ops::{Add, Mul, Sub};

/// A complex number, for the transforms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Complex<T> {
    re: T,
    im: T,
}

impl<T: Add<Output = T>> Add for Complex<T> {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self {
            re: self.re + b.re,
            im: self.im + b.im,
        }
    }
}

impl<T: Sub<Output = T>> Sub for Complex<T> {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self {
            re: self.re - b.re,
            im: self.im - b.im,
        }
    }
}

impl<T: Copy + Add<Output = T> + Sub<Output = T> + Mul<Output = T>> Mul for Complex<T> {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self {
            re: self.re * b.re - self.im * b.im,
            im: self.re * b.im + self.im * b.re,
        }
    }
}

impl Complex<f32> {
    fn turn(angle: f32) -> Self {
        Self {
            re: angle.cos(),
            im: angle.sin(),
        }
    }
    fn size(self) -> f32 {
        self.re.hypot(self.im)
    }
}

impl Complex<f64> {
    fn polar(size: f64, angle: f64) -> Self {
        Self {
            re: size * angle.cos(),
            im: size * angle.sin(),
        }
    }
    fn size(self) -> f64 {
        self.re.hypot(self.im)
    }
}

/// How strong each frequency is in a piece of sound. Its length is a power of two.
fn transform(v: &mut [Complex<f32>], turns: &[Complex<f32>]) {
    let n = v.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            v.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let step = n / size;
        for part in v.chunks_exact_mut(size) {
            let (first, second) = part.split_at_mut(size / 2);
            for ((a, b), t) in first.iter_mut().zip(second).zip(turns.iter().step_by(step)) {
                let (x, y) = (*a, *b * *t);
                *a = x + y;
                *b = x - y;
            }
        }
        size *= 2;
    }
}
