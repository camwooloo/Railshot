//! Skeleton math: rotations, poses and matrices. Row vector: point * matrix, translation in the last row.
use crate::math::{Vec3, vec3};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Default for Quat {
    fn default() -> Self {
        quat(0.0, 0.0, 0.0, 1.0)
    }
}

pub const fn quat(x: f32, y: f32, z: f32, w: f32) -> Quat {
    Quat { x, y, z, w }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bone {
    pub r: Quat,
    pub t: Vec3,
    pub s: Vec3,
}

pub type Matrix = [f32; 16];

pub const IDENTITY: Matrix = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

/// Of one model; the same number is in the shader of the models.
pub const MAX_BONES: usize = 160;

impl std::ops::Mul for Quat {
    type Output = Quat;
    #[inline]
    fn mul(self, b: Quat) -> Quat {
        let a = self;
        quat(
            a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        )
    }
}

impl Quat {
    #[inline]
    pub fn inverse(self) -> Quat {
        quat(-self.x, -self.y, -self.z, self.w)
    }

    #[inline]
    pub fn normal(self) -> Quat {
        let q = self;
        let n = 1.0
            / (q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w)
                .max(1e-12)
                .sqrt();
        quat(q.x * n, q.y * n, q.z * n, q.w * n)
    }

    #[inline]
    pub fn mix(self, b: Quat, k: f32) -> Quat {
        let a = self;
        let s = if a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w < 0.0 {
            -k
        } else {
            k
        };
        let j = 1.0 - k;
        quat(
            a.x * j + b.x * s,
            a.y * j + b.y * s,
            a.z * j + b.z * s,
            a.w * j + b.w * s,
        )
        .normal()
    }

    /// Blend with a chosen side: `self` goes from a to b and may be more than half a turn; `k` is its fraction.
    pub fn part_of_lap(self, k: f32) -> Quat {
        let d = self;
        let s = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        if s < 1e-5 {
            return Quat::default();
        }
        let m = s.atan2(d.w) * k;
        let f = m.sin() / s;
        quat(d.x * f, d.y * f, d.z * f, m.cos())
    }
}

impl Bone {
    #[inline]
    pub fn mix(&self, b: &Bone, k: f32) -> Bone {
        Bone {
            r: self.r.mix(b.r, k),
            t: self.t + (b.t - self.t) * k,
            s: self.s + (b.s - self.s) * k,
        }
    }

    pub fn matrix(&self) -> Matrix {
        let Quat { x, y, z, w } = self.r;
        let (s, t) = (self.s, self.t);
        [
            (1.0 - 2.0 * (y * y + z * z)) * s.x,
            2.0 * (x * y + z * w) * s.x,
            2.0 * (x * z - y * w) * s.x,
            0.0,
            2.0 * (x * y - z * w) * s.y,
            (1.0 - 2.0 * (x * x + z * z)) * s.y,
            2.0 * (y * z + x * w) * s.y,
            0.0,
            2.0 * (x * z + y * w) * s.z,
            2.0 * (y * z - x * w) * s.z,
            (1.0 - 2.0 * (x * x + y * y)) * s.z,
            0.0,
            t.x,
            t.y,
            t.z,
            1.0,
        ]
    }

    /// Bone inside its parent, as Unreal composes them (FTransform): scales multiply axis by axis. Composing by matrix skews the piece
    /// when the scale is not equal on the three axes (the Evori creature, which stretches and flattens while flying).
    pub fn inside(&self, p: &Bone) -> Bone {
        let t = vec3(self.t.x * p.s.x, self.t.y * p.s.y, self.t.z * p.s.z);
        let m = Bone {
            r: p.r,
            t: p.t,
            s: vec3(1.0, 1.0, 1.0),
        }
        .matrix();
        Bone {
            r: p.r * self.r,
            t: vec3(
                t.x * m[0] + t.y * m[4] + t.z * m[8] + p.t.x,
                t.x * m[1] + t.y * m[5] + t.z * m[9] + p.t.y,
                t.x * m[2] + t.y * m[6] + t.z * m[10] + p.t.z,
            ),
            s: vec3(self.s.x * p.s.x, self.s.y * p.s.y, self.s.z * p.s.z),
        }
    }
}

/// a * b: first a, then b.
pub fn times(a: &Matrix, b: &Matrix) -> Matrix {
    let mut r = [0.0; 16];
    for l in 0..4 {
        for c in 0..4 {
            for k in 0..4 {
                r[l * 4 + c] += a[l * 4 + k] * b[k * 4 + c];
            }
        }
    }
    r
}

/// Of a rotation plus translation, with per-axis scale.
pub fn rigid_inverse(m: &Matrix) -> Matrix {
    let mut r = [
        m[0], m[4], m[8], 0.0, m[1], m[5], m[9], 0.0, m[2], m[6], m[10], 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    for l in 0..3 {
        let q = m[l * 4] * m[l * 4] + m[l * 4 + 1] * m[l * 4 + 1] + m[l * 4 + 2] * m[l * 4 + 2];
        if q > 1e-12 && (q - 1.0).abs() > 1e-4 {
            for c in 0..3 {
                r[c * 4 + l] /= q;
            }
        }
    }
    for c in 0..3 {
        r[12 + c] = -(m[12] * r[c] + m[13] * r[4 + c] + m[14] * r[8 + c]);
    }
    r
}

/// The same space seen in a mirror that stands on its forward and up axes: how the left hand is made.
pub fn mirrored(m: &Matrix) -> Matrix {
    let mut m = *m;
    for c in &mut m[4..7] {
        *c = -*c;
    }
    m
}

pub fn is_mirrored(m: &Matrix) -> bool {
    m[0] * (m[5] * m[10] - m[6] * m[9]) - m[1] * (m[4] * m[10] - m[6] * m[8])
        + m[2] * (m[4] * m[9] - m[5] * m[8])
        < 0.0
}

/// Rotation only, no scale and no mirror.
pub fn spin_of(of: &Matrix) -> Quat {
    let m = if is_mirrored(of) { mirrored(of) } else { *of };
    let mut a = [[0.0f32; 3]; 3];
    for l in 0..3 {
        let n = 1.0
            / (m[l * 4] * m[l * 4] + m[l * 4 + 1] * m[l * 4 + 1] + m[l * 4 + 2] * m[l * 4 + 2])
                .sqrt()
                .max(1e-6);
        for c in 0..3 {
            a[l][c] = m[l * 4 + c] * n;
        }
    }
    let t = a[0][0] + a[1][1] + a[2][2];
    if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        return quat(
            (a[1][2] - a[2][1]) / s,
            (a[2][0] - a[0][2]) / s,
            (a[0][1] - a[1][0]) / s,
            s / 4.0,
        );
    }
    let i = if a[0][0] > a[1][1] {
        if a[0][0] > a[2][2] { 0 } else { 2 }
    } else if a[1][1] > a[2][2] {
        1
    } else {
        2
    };
    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
    let s = (1.0 + a[i][i] - a[j][j] - a[k][k]).max(1e-9).sqrt() * 2.0;
    let mut q = [0.0; 3];
    q[i] = s / 4.0;
    q[j] = (a[i][j] + a[j][i]) / s;
    q[k] = (a[i][k] + a[k][i]) / s;
    quat(q[0], q[1], q[2], (a[j][k] - a[k][j]) / s).normal()
}

#[inline]
pub fn transform_point(p: Vec3, m: &Matrix) -> Vec3 {
    vec3(
        p.x * m[0] + p.y * m[4] + p.z * m[8] + m[12],
        p.x * m[1] + p.y * m[5] + p.z * m[9] + m[13],
        p.x * m[2] + p.y * m[6] + p.z * m[10] + m[14],
    )
}
