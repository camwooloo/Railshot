//! The random numbers of the original: `std::mt19937`, and its uniform numbers from 0 to 1. The same seed gives the same round.

#[derive(Clone)]
pub struct Random {
    state: [u32; 624],
    at: usize,
}

impl Default for Random {
    fn default() -> Self {
        Self::new(5489)
    }
}

impl Random {
    pub fn new(seed: u32) -> Self {
        let mut state = [0u32; 624];
        state[0] = seed;
        for i in 1..624 {
            state[i] = 1_812_433_253u32
                .wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        Self { state, at: 624 }
    }

    pub fn seed(&mut self, seed: u32) {
        *self = Self::new(seed);
    }

    /// The next 32 bits.
    pub fn bits(&mut self) -> u32 {
        if self.at == 624 {
            for i in 0..624 {
                let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % 624] & 0x7fff_ffff);
                self.state[i] = self.state[(i + 397) % 624]
                    ^ (y >> 1)
                    ^ if y & 1 != 0 { 0x9908_b0df } else { 0 };
            }
            self.at = 0;
        }
        let mut y = self.state[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    /// From 0 up to, but never, 1.
    pub fn unit(&mut self) -> f32 {
        (self.bits() as f32 / 4_294_967_296.0).min(1.0f32.next_down())
    }

    /// As `std::uniform_real_distribution<float>(from, to)`.
    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        self.unit() * (to - from) + from
    }
}

impl Random {
    /// As `std::uniform_int_distribution(0, n - 1)` of libstdc++.
    pub fn below(&mut self, n: usize) -> usize {
        let range = n as u32;
        let mut product = self.bits() as u64 * range as u64;
        if (product as u32) < range {
            let threshold = range.wrapping_neg() % range;
            while (product as u32) < threshold {
                product = self.bits() as u64 * range as u64;
            }
        }
        (product >> 32) as usize
    }

    /// `bits() % n`, as the original picks among a few.
    pub fn pick(&mut self, n: usize) -> usize {
        self.bits() as usize % n
    }

    /// As `std::shuffle` of libstdc++, which takes two places out of each number.
    pub fn shuffle<T>(&mut self, all: &mut [T]) {
        let n = all.len();
        let mut i = 1;
        if n > 0 && n.is_multiple_of(2) {
            all.swap(i, self.below(2));
            i += 1;
        }
        while i < n {
            let range = i + 1;
            let x = self.below(range * (range + 1));
            all.swap(i, x / (range + 1));
            all.swap(i + 1, x % (range + 1));
            i += 2;
        }
    }

    /// 1 or -1.
    pub fn side(&mut self) -> f32 {
        if self.bits() & 1 != 0 { 1.0 } else { -1.0 }
    }

    /// As the first number of a new `std::normal_distribution<float>`: around 0, and two of three within 1.
    pub fn normal(&mut self) -> f32 {
        loop {
            let x = 2.0 * self.unit() - 1.0;
            let y = 2.0 * self.unit() - 1.0;
            let r2 = x * x + y * y;
            if r2 <= 1.0 && r2 != 0.0 {
                return y * (-2.0 * r2.ln() / r2).sqrt();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_known_generator() {
        let mut r = Random::default();
        let mut last = 0;
        for _ in 0..10_000 {
            last = r.bits();
        }
        assert_eq!(last, 4_123_659_995); // what the C++ standard asks of mt19937
    }
}
