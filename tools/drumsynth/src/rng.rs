//! The synthesizer's only randomness: a seeded generator, so every "random"
//! choice — a noise sample, a cymbal's mode, a round robin's strike — is the
//! same on every run and every machine. The listening fixtures'
//! synthesizer (`wavelyne-listensynth`) draws its chance from it too.
//!
//! ⛔ Seeds come from names and numbers ([`seed`]), never from time, an
//! address or a hash map's order.

/// FNV-1a over `words` (each followed by a zero byte) and `numbers`, mixed
/// once more: the seed of one kit's sound, part, layer, round robin and
/// channel.
pub fn seed(words: &[&str], numbers: &[u64]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for w in words {
        for b in w.bytes() {
            eat(b);
        }
        eat(0);
    }
    for n in numbers {
        for b in n.to_le_bytes() {
            eat(b);
        }
    }
    Rng::new(h).next_u64()
}

/// SplitMix64: small, fast and well mixed — plenty for audio noise.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// A generator seeded from `words` and `numbers` ([`seed`]).
    pub fn of(words: &[&str], numbers: &[u64]) -> Self {
        Self::new(seed(words, numbers))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`, with 53 bits.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Uniform in `[-1, 1)`.
    pub fn bipolar(&mut self) -> f64 {
        self.unit() * 2.0 - 1.0
    }

    /// Uniform in `[lo, hi)`.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// One of `0..n` (`n` > 0), uniformly.
    pub fn pick(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}
