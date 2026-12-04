//! ⛔ **The four random sources** — eight kinds, each seeded, so a patch renders the same twice.
//!
//! | kind | what it does | its *Character* |
//! |---|---|---|
//! | Held Steps | a new value each cycle, held | — |
//! | Gliding | a new value each cycle, a straight glide between | — |
//! | Curved | the same, eased in and out (cosine) | — |
//! | Drift | slow coherent noise: three octaves of curved values | how much of the faster octaves |
//! | Binary | each cycle up or down, nothing between | the chance of up |
//! | Changing Pattern | eight random steps that repeat, each changed on a pass by a set chance | the chance |
//! | Jitter | a sine whose level and phase wander a little every cycle | how far they wander |
//! | Sample and Hold | another source's value, taken at the start of each cycle and held | — |
//!
//! ▶ Every kind but the last is **a pure function of its position and its seed**, so it is the
//! same at every block size, and in mono — counted from the clock with the project's seed — every
//! voice hears the same value. Sample and Hold reads another source, so it keeps what it took
//! ([`Latch`]) per voice.

use crate::noise::Random;
use crate::warp::floor;

/// The kinds. ⚠ Order is `params::modulation::RANDOM_KINDS`'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RandomKind {
    /// A new value each cycle, held.
    #[default]
    HeldSteps,
    /// A straight glide from one value to the next.
    Gliding,
    /// An eased glide.
    Curved,
    /// Slow coherent noise.
    Drift,
    /// Up or down.
    Binary,
    /// A repeating pattern that changes by chance.
    ChangingPattern,
    /// A wandering sine.
    Jitter,
    /// Another source, sampled and held.
    SampleHold,
}

impl RandomKind {
    /// Every kind, in the selector's order.
    pub const ALL: [Self; 8] = [
        Self::HeldSteps,
        Self::Gliding,
        Self::Curved,
        Self::Drift,
        Self::Binary,
        Self::ChangingPattern,
        Self::Jitter,
        Self::SampleHold,
    ];

    /// The kind at a selector's index; past the end is Held Steps.
    #[must_use]
    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::HeldSteps)
    }
}

/// A seeded value in `-1 ..= 1` for step `n`.
fn draw(seed: u64, n: i64) -> f64 {
    #[allow(clippy::cast_sign_loss)]
    let n = n as u64;
    Random::new(seed ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15)).bipolar()
}

/// A seeded value in `0 ..= 1` for step `n`.
fn chance(seed: u64, n: i64) -> f64 {
    0.5 * (draw(seed ^ 0xC3A5_C85C_97CB_3127, n) + 1.0)
}

/// Step `n`'s value, eased to the next across `part`.
fn eased(seed: u64, n: i64, part: f64) -> f64 {
    let (a, b) = (draw(seed, n), draw(seed, n + 1));
    a + (b - a) * (0.5 - 0.5 * (core::f64::consts::PI * part).cos())
}

/// ⛔ **A pure kind's value** `cycles` in, `-1 ..= 1`. Sample and Hold answers 0 here (it is
/// the voice's [`Latch`]).
#[must_use]
pub fn value(kind: RandomKind, cycles: f64, seed: u64, character: f64) -> f64 {
    if !cycles.is_finite() {
        return 0.0;
    }
    let character = character.clamp(0.0, 1.0);
    let whole = floor(cycles);
    let part = cycles - whole;
    #[allow(clippy::cast_possible_truncation)]
    let n = whole as i64;
    match kind {
        RandomKind::HeldSteps => draw(seed, n),
        RandomKind::Gliding => {
            let (a, b) = (draw(seed, n), draw(seed, n + 1));
            a + (b - a) * part
        }
        RandomKind::Curved => eased(seed, n, part),
        RandomKind::Drift => {
            let mut sum = 0.0;
            let mut weight = 0.0;
            let mut scale = 1.0;
            let mut amount = 1.0;
            for octave in 0..3_u64 {
                let at = cycles * scale;
                let w = floor(at);
                #[allow(clippy::cast_possible_truncation)]
                let k = w as i64;
                sum += amount * eased(seed ^ (octave + 1).wrapping_mul(0x51_7CC1), k, at - w);
                weight += amount;
                scale *= 2.0;
                amount *= character;
            }
            sum / weight
        }
        RandomKind::Binary => {
            if chance(seed, n) < character {
                1.0
            } else {
                -1.0
            }
        }
        RandomKind::ChangingPattern => {
            let pass = n.div_euclid(8);
            let step = n.rem_euclid(8);
            if chance(seed ^ 0x2545_F491_4F6C_DD1D, n) < character {
                // Changed this pass: a fresh value for this step of this pass.
                draw(seed ^ 0x9FB2_1C65_1E98_DF25, pass * 8 + step)
            } else {
                draw(seed, step)
            }
        }
        RandomKind::Jitter => {
            let level = 1.0 - 0.5 * character * (1.0 + eased(seed ^ 0x77, n, part));
            let wander = 0.25 * character * eased(seed ^ 0x78, n, part);
            level * (core::f64::consts::TAU * (part + wander)).sin()
        }
        RandomKind::SampleHold => 0.0,
    }
}

/// ⛔ **What a Sample and Hold took**, per voice: the cycle it took it in and the value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Latch {
    /// The cycle it last took a value in.
    cycle: Option<i64>,
    /// What it took.
    held: f64,
}

impl Latch {
    /// Forget what it took (a new note).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// ⛔ `cycles` in: if a new cycle has begun since it last looked, take `input` (`read` is
    /// asked only then); the value held.
    pub fn step(&mut self, cycles: f64, read: impl FnOnce() -> f64) -> f64 {
        if !cycles.is_finite() {
            return self.held;
        }
        #[allow(clippy::cast_possible_truncation)]
        let cycle = floor(cycles) as i64;
        if self.cycle != Some(cycle) {
            self.cycle = Some(cycle);
            let taken = read();
            self.held = if taken.is_finite() {
                taken.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        self.held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_stays_in_range_and_renders_the_same_twice() {
        for kind in RandomKind::ALL {
            for character in [0.0, 0.5, 1.0] {
                for step in 0..2_000 {
                    let at = f64::from(step) / 37.0 - 10.0;
                    let a = value(kind, at, 42, character);
                    assert!((-1.0..=1.0).contains(&a), "{kind:?} {a}");
                    assert_eq!(a.to_bits(), value(kind, at, 42, character).to_bits());
                }
            }
        }
    }

    #[test]
    fn each_kind_moves_the_way_it_says() {
        // Held steps hold; gliding is a straight line; curved eases.
        let held = |at| value(RandomKind::HeldSteps, at, 7, 0.0);
        assert_eq!(held(3.1), held(3.9));
        assert_ne!(held(3.1), held(4.1));
        let glide = |at| value(RandomKind::Gliding, at, 7, 0.0);
        assert!((glide(3.5) - (held(3.0) + held(4.0)) / 2.0).abs() < 1e-12);
        let curved = |at| value(RandomKind::Curved, at, 7, 0.0);
        assert!((curved(3.5) - glide(3.5)).abs() < 1e-12);
        assert!((curved(3.0) - held(3.0)).abs() < 1e-12);
        // Binary is only ever up or down, and its character is the chance of up.
        let ups = (0..10_000)
            .filter(|n| value(RandomKind::Binary, f64::from(*n), 9, 0.8) > 0.0)
            .count();
        assert!((7_700..8_300).contains(&ups), "{ups}");
        // A pattern with no chance of change repeats every eight steps.
        let pattern = |at: f64, chance| value(RandomKind::ChangingPattern, at, 5, chance);
        for n in 0..40 {
            assert_eq!(pattern(f64::from(n), 0.0), pattern(f64::from(n + 8), 0.0));
        }
        let changed = (0..800)
            .filter(|n| pattern(f64::from(*n), 0.25) != pattern(f64::from(*n % 8), 0.0))
            .count();
        assert!((140..260).contains(&changed), "{changed}");
        // Drift with no character is one smooth octave; with some, rougher.
        let rough = |character| {
            (0..1_000)
                .map(|n| {
                    let at = f64::from(n) / 50.0;
                    (value(RandomKind::Drift, at + 0.02, 3, character)
                        - value(RandomKind::Drift, at, 3, character))
                    .abs()
                })
                .sum::<f64>()
        };
        assert!(rough(1.0) > rough(0.0));
        // Jitter with no character is a plain sine.
        assert!((value(RandomKind::Jitter, 2.25, 1, 0.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_latch_takes_once_a_cycle() {
        let mut latch = Latch::default();
        let mut asked = 0;
        let mut source = 0.1;
        for step in 0..40 {
            let at = f64::from(step) / 10.0;
            source += 0.01;
            let now = source;
            latch.step(at, || {
                asked += 1;
                now
            });
        }
        assert_eq!(asked, 4);
        latch.clear();
        assert_eq!(latch.step(0.0, || 0.7), 0.7);
        assert_eq!(latch.step(0.5, || 0.2), 0.7);
    }
}
