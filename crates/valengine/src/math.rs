//! Vectors and boxes. 1 unit is 1 cm, Z is up.
use std::ops::{Add, Mul, Sub};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn vec3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

impl Add for Vec3 {
    type Output = Vec3;
    #[inline]
    fn add(self, b: Vec3) -> Vec3 {
        vec3(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    #[inline]
    fn sub(self, b: Vec3) -> Vec3 {
        vec3(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    #[inline]
    fn mul(self, s: f32) -> Vec3 {
        vec3(self.x * s, self.y * s, self.z * s)
    }
}

#[inline]
pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

#[inline]
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    vec3(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Box3 {
    pub min: Vec3,
    pub max: Vec3,
}

/// As `std::clamp`: never panics, also when `hi` is below `lo`.
#[inline]
pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if hi < v {
        hi
    } else {
        v
    }
}

pub fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

pub const DEGREES: f32 = 0.017_453_292_5;

/// As `std::remainder`: what is left of `x` after the nearest whole number of `y`.
pub fn remainder(x: f32, y: f32) -> f32 {
    remainder64(x.into(), y.into()) as f32
}

/// The same for doubles.
pub fn remainder64(x: f64, y: f64) -> f64 {
    let y = y.abs();
    let mut r = x.abs() % (y + y);
    if r + r > y {
        r -= y;
        if r + r >= y {
            r -= y;
        }
    }
    if x.is_sign_negative() { -r } else { r }
}

/// The shortest turn from one angle to another, in radians.
pub fn turn_to(from: f32, to: f32) -> f32 {
    remainder(to - from, 360.0 * DEGREES)
}

/// How far apart seen from above.
pub fn flat(a: Vec3, b: Vec3) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub fn up(z: f32) -> Vec3 {
    vec3(0.0, 0.0, z)
}

/// The way somebody who looks to that side looks.
pub fn ahead(yaw: f32) -> Vec3 {
    vec3(yaw.cos(), yaw.sin(), 0.0)
}
