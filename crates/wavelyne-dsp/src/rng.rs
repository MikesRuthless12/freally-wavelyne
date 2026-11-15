//! ⛔ **Seeded streams, one per domain** — the rule every generator in this
//! product already runs under, moved somewhere the devices can reach it.
//!
//! ⛔ **Never a shared generator drawn in call order.** `Wavelyne Stutter` and `Wavelyne Lo-Fi` both
//! draw noise, and a producer re-rolling `Wavelyne Stutter` must not hear `Wavelyne Lo-Fi` move.
//! A shared generator makes that impossible to fix, because the coupling is the
//! *order of the calls* rather than anything either device can see. So each
//! device asks for [`stream`] with its own domain string and gets a sequence
//! that nothing else can perturb.
//!
//! ⚠ **The hash is written out rather than pulled in, and it is FNV-1a.**
//! `std::collections::hash_map::DefaultHasher` is explicitly not guaranteed
//! stable between Rust releases — which would mean the same seed rendering
//! differently after a toolchain bump, and the determinism gate is the whole
//! point. FNV-1a is fixed for ever by its own definition.
//!
//! ⚠ **Off the audio thread, and it does not have to be.** A [`Stream`] is
//! eight bytes and `Copy`, [`Stream::next_u64`] is four arithmetic operations,
//! and nothing here allocates or locks. Devices build their streams at load or
//! on a re-roll because that is when the *domain string* is known — hashing a
//! `&'static str` in `process` would be legal and merely wasteful.

/// The 64-bit FNV-1a offset basis.
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// The 64-bit FNV-1a prime.
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// The golden-ratio increment (2⁶⁴ / φ): SplitMix64's step, and the spread [`vary`] gives a
/// variation.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// ⛔⛔ **A seed varied by `variation`** — `seed ^ variation · GOLDEN`, so a variation of zero is
/// the seed itself (a project saved before a Seed control renders as it did) and every other one
/// a stream of its own. The one copy every device's Seed, Variation or salt mixes with (review
/// of M12–M14, slice 11: it was written out in eight devices).
#[must_use]
pub const fn vary(seed: u64, variation: u64) -> u64 {
    seed ^ variation.wrapping_mul(GOLDEN)
}

/// A deterministic sequence, identified by a project seed and a domain.
///
/// ⛔ **Two streams with different domains are independent**, and that is the
/// property the whole design exists for. Two streams with the *same* seed and
/// the *same* domain are identical on every machine, every run and every
/// platform — which is what makes a re-roll one undo step and a recall
/// byte-identical.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stream {
    /// `SplitMix64`'s running state.
    state: u64,
}

/// ⛔ **The stream for `domain` under `seed`.**
///
/// ⚠ The domain is a path — `"note/random"`, `"fx/feint"`, `"grain"` — and the
/// convention matters only in that two devices must never pick the same one.
/// ⛔ **Nothing checks that.** There is no `tests/determinism.rs`, whatever
/// this used to say; Gate 4 of `tests/the_gate_suite.rs`
/// (`every_device_renders_the_same_thing_twice`) proves a device repeats
/// itself, not that two devices' domains differ. A collision is silent — both
/// devices work, and re-rolling one moves the other — so a new domain string
/// is checked against the others by eye.
#[must_use]
pub fn stream(seed: u64, domain: &str) -> Stream {
    let mut hash = FNV_OFFSET ^ seed;
    for byte in domain.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    Stream { state: hash }
}

impl Stream {
    /// The next 64 bits.
    ///
    /// ⚠ `SplitMix64`, the standard seeding companion to xoshiro. A seed of
    /// zero is legal — unlike xorshift, where zero is a fixed point that emits
    /// zero for ever.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0.0 ..= 1.0`.
    ///
    /// ⚠ Built from the top 53 bits rather than by dividing a `u32`, so the
    /// spacing is uniform across the whole interval instead of quantised to
    /// 2^-32 near 1.0.
    #[allow(clippy::cast_precision_loss)]
    pub fn unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    /// A number in `-1.0 ..= 1.0`.
    pub fn bipolar(&mut self) -> f64 {
        self.unit().mul_add(2.0, -1.0)
    }

    /// A number in `low ..= high`. ⚠ An inverted range answers `low`.
    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        if high <= low {
            return low;
        }
        low + self.unit() * (high - low)
    }

    /// An integer in `0 .. bound`. ⚠ A bound of zero answers zero.
    ///
    /// ⛔ **Lemire's rejection method, not a modulo.** `next_u64() % bound` is
    /// biased toward the low values whenever `bound` does not divide 2^64, and
    /// with `bound = 12` — a pitch class, the single most common draw in this
    /// crate — the skew is measurable over a phrase.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let candidate = self.next_u64();
            let (high, low) = mul_wide(candidate, bound);
            if low >= threshold {
                return high;
            }
        }
    }

    /// An integer in `-reach ..= reach`. ⚠ Zero reach gives zero.
    #[allow(clippy::cast_possible_wrap)]
    pub fn between(&mut self, reach: u64) -> i64 {
        if reach == 0 {
            return 0;
        }
        let span = reach.saturating_mul(2).saturating_add(1);
        self.below(span) as i64 - reach as i64
    }

    /// A Gaussian draw, mean zero, unit variance.
    ///
    /// ⚠ **Sum of twelve uniforms, not Box-Muller.** It needs no `ln` and no
    /// `sqrt`, it cannot produce an infinity from a zero draw, and its tails
    /// stop at ±6σ — which for a timing humaniser is a feature: a real player
    /// does not occasionally land a note four bars late.
    pub fn gaussian(&mut self) -> f64 {
        let mut sum = 0.0;
        for _ in 0..12 {
            sum += self.unit();
        }
        sum - 6.0
    }
}

/// The 128-bit product of two `u64`, as `(high, low)`.
#[allow(clippy::cast_possible_truncation)]
const fn mul_wide(a: u64, b: u64) -> (u64, u64) {
    let wide = (a as u128) * (b as u128);
    ((wide >> 64) as u64, wide as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_and_domain_give_the_same_sequence() {
        let mut one = stream(42, "fx/feint");
        let mut two = stream(42, "fx/feint");
        for _ in 0..1000 {
            assert_eq!(one.next_u64(), two.next_u64());
        }
    }

    #[test]
    fn re_rolling_one_domain_cannot_move_another() {
        // ⛔ The property the whole module exists for. `Wavelyne Stutter` draws a thousand
        // times; `Wavelyne Lo-Fi` must be exactly where it was.
        let seed = 7;
        let mut wear_alone = stream(seed, "fx/wear");
        let expected: Vec<u64> = (0..8).map(|_| wear_alone.next_u64()).collect();

        let mut feint = stream(seed, "fx/feint");
        for _ in 0..1000 {
            feint.next_u64();
        }
        let mut wear_after = stream(seed, "fx/wear");
        let actual: Vec<u64> = (0..8).map(|_| wear_after.next_u64()).collect();

        assert_eq!(expected, actual);
    }

    #[test]
    fn different_domains_are_different_streams() {
        let mut one = stream(1, "note/random");
        let mut two = stream(1, "note/turn");
        let first: Vec<u64> = (0..16).map(|_| one.next_u64()).collect();
        let second: Vec<u64> = (0..16).map(|_| two.next_u64()).collect();
        assert_ne!(first, second);
    }

    #[test]
    fn a_zero_seed_is_a_legal_seed() {
        let mut rng = stream(0, "grain");
        let draws: Vec<u64> = (0..8).map(|_| rng.next_u64()).collect();
        assert!(draws.iter().any(|value| *value != 0));
    }

    #[test]
    fn unit_stays_inside_its_interval() {
        let mut rng = stream(3, "unit");
        for _ in 0..10_000 {
            let value = rng.unit();
            assert!((0.0..=1.0).contains(&value), "{value}");
        }
    }

    #[test]
    fn below_is_unbiased_enough_for_a_pitch_class() {
        // ⚠ Twelve buckets, 120k draws: a fair generator puts 10k in each. The
        // tolerance is wide enough never to flake and tight enough that the
        // low-value skew of a plain modulo would show.
        let mut rng = stream(11, "pitch");
        let mut buckets = [0_u32; 12];
        for _ in 0..120_000 {
            buckets[rng.below(12) as usize] += 1;
        }
        for count in buckets {
            assert!((9_400..=10_600).contains(&count), "{count} in a bucket");
        }
    }

    #[test]
    fn between_covers_both_ends_and_neither_beyond() {
        let mut rng = stream(5, "timing");
        let mut low = false;
        let mut high = false;
        for _ in 0..10_000 {
            let value = rng.between(3);
            assert!((-3..=3).contains(&value));
            low |= value == -3;
            high |= value == 3;
        }
        assert!(low && high);
    }

    #[test]
    fn a_reach_of_zero_is_zero_rather_than_a_panic() {
        let mut rng = stream(9, "timing");
        assert_eq!(rng.between(0), 0);
        assert_eq!(rng.below(0), 0);
    }

    #[test]
    fn gaussian_has_the_moments_it_claims() {
        let mut rng = stream(13, "hand");
        let draws: Vec<f64> = (0..50_000).map(|_| rng.gaussian()).collect();
        #[allow(clippy::cast_precision_loss)]
        let n = draws.len() as f64;
        let mean = draws.iter().sum::<f64>() / n;
        let variance = draws.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n;
        assert!(mean.abs() < 0.02, "mean {mean}");
        assert!((variance - 1.0).abs() < 0.05, "variance {variance}");
        // ⚠ The bounded tail is the reason this shape was chosen.
        assert!(draws.iter().all(|x| x.abs() <= 6.0));
    }

    #[test]
    fn range_answers_the_low_end_for_an_inverted_span() {
        let mut rng = stream(17, "range");
        assert!((rng.range(5.0, 1.0) - 5.0).abs() < f64::EPSILON);
    }
}
