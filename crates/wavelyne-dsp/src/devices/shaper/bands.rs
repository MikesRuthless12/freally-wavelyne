//! ⛔ **Three bands that sum back to the input** — a shaper's two splits, at 6, 12 or 24 dB/oct
//! (TASK-649).
//!
//! ▶ At 12 and 24 the splits are the crate's Linkwitz–Riley crossovers, and the low band is passed
//! through the high split's all-pass, so the three bands add up to an all-pass of the input — the
//! same tree `Wavelyne Multiband` corrects its bands with. At 6 the splits are complementary
//! one-poles: low, and the input less it, so the sum is the input to the bit.
//!
//! ⚠ **Both crossover sets are built at construction** and the slope only picks one: a slope
//! moved by automation must not build a filter on the audio thread.

use crate::filter::{LinkwitzRiley, OnePole};

/// ⛔ One channel's three-way split.
#[derive(Clone, Debug)]
pub(crate) struct Splitter {
    /// 0: 6 dB/oct, 1: 12, 2: 24.
    slope: usize,
    /// The 6 dB/oct pair: the low split's low-pass and the high split's.
    poles: [OnePole; 2],
    /// `[12, 24][split 1, split 2, the low band's all-pass at split 2]`.
    crossovers: [[LinkwitzRiley; 3]; 2],
    /// The two split frequencies the filters are set to.
    corners: [f64; 2],
    /// The rate they are set for.
    rate: f64,
}

impl Splitter {
    /// ⛔ A splitter at `rate`, its splits at `low` and `high` Hz, 24 dB/oct. Allocates.
    pub(crate) fn new(low: f64, high: f64, rate: f64) -> Self {
        let set = |sections: usize| {
            [
                LinkwitzRiley::new(low, sections, rate),
                LinkwitzRiley::new(high, sections, rate),
                LinkwitzRiley::new(high, sections, rate),
            ]
        };
        Self {
            slope: 2,
            poles: [OnePole::new(low, rate), OnePole::new(high, rate)],
            crossovers: [set(1), set(2)],
            corners: [low, high],
            rate,
        }
    }

    /// ⛔ **Set the slope and the splits** — on change only; ⚠ the two splits are put in order,
    /// so a high split dragged under the low one swaps them rather than folding a band inside out.
    pub(crate) fn set(&mut self, slope: usize, first: f64, second: f64) {
        let slope = slope.min(2);
        let nyquist = self.rate * 0.45;
        let low = first.min(second).clamp(10.0, nyquist);
        let high = first.max(second).clamp(10.0, nyquist);
        if slope != self.slope {
            self.slope = slope;
            self.reset();
        }
        if (low - self.corners[0]).abs() > 1e-9 || (high - self.corners[1]).abs() > 1e-9 {
            self.corners = [low, high];
            self.poles[0].set_frequency(low, self.rate);
            self.poles[1].set_frequency(high, self.rate);
            for set in &mut self.crossovers {
                set[0].set_frequency(low, self.rate);
                set[1].set_frequency(high, self.rate);
                set[2].set_frequency(high, self.rate);
            }
        }
    }

    /// Empty every filter.
    pub(crate) fn reset(&mut self) {
        for pole in &mut self.poles {
            pole.reset();
        }
        for set in &mut self.crossovers {
            for crossover in set {
                crossover.reset();
            }
        }
    }

    /// ⛔ **One sample into low, mid and high.**
    #[inline]
    pub(crate) fn split(&mut self, input: f64) -> [f64; 3] {
        if self.slope == 0 {
            let low = self.poles[0].process(input);
            let rest = input - low;
            let mid = self.poles[1].process(rest);
            return [low, mid, rest - mid];
        }
        let set = &mut self.crossovers[self.slope - 1];
        let (low, rest) = set[0].split(input);
        let (mid, high) = set[1].split(rest);
        // ⚠ An LR split's two halves added back is an all-pass at its corner — the correction
        // that keeps the low band in phase with the other two.
        let (a, b) = set[2].split(low);
        [a + b, mid, high]
    }
}
