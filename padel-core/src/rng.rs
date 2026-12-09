//! Детерминированный генератор (SplitMix64). Без внешних зависимостей, одинаков в native и WASM.

pub struct Rng(u64);

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Rng {
    /// Отдельный поток случайности для (seed, раунд, назначение).
    pub fn new(seed: u32, round: u32, salt: u32) -> Self {
        Rng(mix(seed as u64) ^ mix(0x1000_0000 + round as u64).rotate_left(21) ^ mix(0x2000_0000 + salt as u64).rotate_left(42))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }

    pub fn permutation(&mut self, n: usize) -> Vec<usize> {
        let mut v: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
        v
    }
}
