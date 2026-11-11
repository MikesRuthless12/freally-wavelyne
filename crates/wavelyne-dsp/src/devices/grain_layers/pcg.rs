//! ⛔ **PCG32** — the generator every grain of `Wavelyne Grain Layers` is drawn from
//! (TASK-464, the plan's "PCG32 streams seeded by hash(seed, noteOnCounter, layerIndex,
//! streamId)").
//!
//! ▶ O'Neill's `pcg32` (XSH-RR, 64-bit state, 32-bit output), written out rather than pulled in:
//! eight lines, no dependency, and fixed for ever by its own definition — the property a seeded
//! render rests on. ⚠ Checked against the reference implementation's own demo output
//! (`pcg32_srandom_r(&rng, 42, 54)`), so a "tidy" that moves one bit is caught by name.
//!
//! ⛔ **No global generator and none drawn in call order across devices**: each voice owns one
//! stream per layer, seeded from the project's seed, the device's own Seed, the note-on counter
//! and the layer — so a second render of the same bar draws the same grains.

/// The LCG's multiplier, PCG's own.
const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

/// ⛔ **One PCG32 stream.** `Copy`, sixteen bytes, nothing allocated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pcg32 {
    /// The LCG's state.
    state: u64,
    /// The stream's increment — always odd.
    increment: u64,
}

impl Pcg32 {
    /// ⛔ **`pcg32_srandom_r(seed, stream)`**, exactly.
    #[must_use]
    pub const fn new(seed: u64, stream: u64) -> Self {
        let mut pcg = Self {
            state: 0,
            increment: (stream << 1) | 1,
        };
        pcg.step();
        pcg.state = pcg.state.wrapping_add(seed);
        pcg.step();
        pcg
    }

    /// The LCG advanced once.
    const fn step(&mut self) {
        self.state = self
            .state
            .wrapping_mul(MULTIPLIER)
            .wrapping_add(self.increment);
    }

    /// ⛔ **The next 32 bits** — XSH-RR of the state before the step.
    pub const fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.step();
        #[allow(clippy::cast_possible_truncation)]
        let shifted = (((old >> 18) ^ old) >> 27) as u32;
        #[allow(clippy::cast_possible_truncation)]
        let rotation = (old >> 59) as u32;
        shifted.rotate_right(rotation)
    }

    /// A number in `0.0 .. 1.0`.
    pub fn unit(&mut self) -> f64 {
        f64::from(self.next_u32()) * (1.0 / 4_294_967_296.0)
    }

    /// A number in `-1.0 .. 1.0`.
    pub fn bipolar(&mut self) -> f64 {
        self.unit().mul_add(2.0, -1.0)
    }
}

/// ⛔ **A 64-bit mix of several words** — SplitMix64's finaliser over each in turn: what a
/// stream's seed is made of, so `(seed, note 3, layer 2)` and `(seed, note 2, layer 3)` never
/// meet.
#[must_use]
pub const fn mix(words: &[u64]) -> u64 {
    let mut hash: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut index = 0;
    while index < words.len() {
        let mut z = hash ^ words[index].wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        hash = z ^ (z >> 31);
        index += 1;
    }
    hash
}

/// ⛔ **A uniform number in `0.0 .. 1.0` from words alone** — a stateless draw, for what has to
/// be a pure function of a clock (an LFO's sample-and-hold, its smooth random).
#[must_use]
pub fn hashed_unit(words: &[u64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let top = (mix(words) >> 11) as f64;
    top * (1.0 / 9_007_199_254_740_992.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_reference_pcg32() {
        // ⛔ The reference implementation's own demo: `pcg32_srandom_r(&rng, 42u, 54u)` and its
        // first six numbers, as `pcg32-demo` prints them.
        let mut pcg = Pcg32::new(42, 54);
        let drawn: Vec<u32> = (0..6).map(|_| pcg.next_u32()).collect();
        assert_eq!(
            drawn,
            [
                0xa15c_02b7,
                0x7b47_f409,
                0xba1d_3330,
                0x83d2_f293,
                0xbfa4_784b,
                0xcbed_606e
            ]
        );
    }

    #[test]
    fn two_streams_of_one_seed_differ_and_one_stream_repeats() {
        let a: Vec<u32> = {
            let mut pcg = Pcg32::new(7, 1);
            (0..16).map(|_| pcg.next_u32()).collect()
        };
        let again: Vec<u32> = {
            let mut pcg = Pcg32::new(7, 1);
            (0..16).map(|_| pcg.next_u32()).collect()
        };
        let other: Vec<u32> = {
            let mut pcg = Pcg32::new(7, 2);
            (0..16).map(|_| pcg.next_u32()).collect()
        };
        assert_eq!(a, again);
        assert_ne!(a, other);
    }

    #[test]
    fn a_unit_draw_stays_in_its_interval() {
        let mut pcg = Pcg32::new(1, 1);
        for _ in 0..10_000 {
            let unit = pcg.unit();
            assert!((0.0..1.0).contains(&unit));
            let bipolar = pcg.bipolar();
            assert!((-1.0..1.0).contains(&bipolar));
        }
        assert_ne!(mix(&[1, 2]), mix(&[2, 1]));
        assert!((0.0..1.0).contains(&hashed_unit(&[3, 4, 5])));
    }
}
