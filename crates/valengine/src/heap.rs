//! A queue that gives the nearest one first. Among equals the order is that of the original's `std::priority_queue`, so that the same
//! way comes out of two that are as long.

pub struct Nearest<T> {
    all: Vec<(f32, T)>,
}

impl<T: Copy> Default for Nearest<T> {
    fn default() -> Self {
        Self { all: Vec::new() }
    }
}

impl<T: Copy> Nearest<T> {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn push(&mut self, far: f32, what: T) {
        self.all.push((far, what));
        self.rise(self.all.len() - 1, (far, what));
    }

    fn rise(&mut self, mut hole: usize, value: (f32, T)) {
        while hole > 0 {
            let parent = (hole - 1) / 2;
            if self.all[parent].0 <= value.0 {
                break;
            }
            self.all[hole] = self.all[parent];
            hole = parent;
        }
        self.all[hole] = value;
    }

    pub fn pop(&mut self) -> Option<(f32, T)> {
        let value = self.all.pop()?;
        let Some(&first) = self.all.first() else {
            return Some(value);
        };
        let len = self.all.len();
        let (mut hole, mut child) = (0, 0);
        while child < (len - 1) / 2 {
            child = 2 * (child + 1);
            if self.all[child].0 > self.all[child - 1].0 {
                child -= 1;
            }
            self.all[hole] = self.all[child];
            hole = child;
        }
        if len % 2 == 0 && child == (len - 2) / 2 {
            child = 2 * (child + 1);
            self.all[hole] = self.all[child - 1];
            hole = child - 1;
        }
        self.rise(hole, value);
        Some(first)
    }
}

/// For maps whose keys are places of a grid: quick, and nobody from outside chooses them.
#[derive(Clone, Copy, Default)]
pub struct CellHasher(u64);

impl std::hash::Hasher for CellHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    fn write_u64(&mut self, v: u64) {
        let h = (self.0 ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.0 = h ^ (h >> 32);
    }
    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }
}

pub type Cells =
    std::collections::HashMap<i64, Vec<i32>, std::hash::BuildHasherDefault<CellHasher>>;

pub fn cell(x: i32, y: i32) -> i64 {
    ((x as i64) << 32) ^ y as u32 as i64
}
