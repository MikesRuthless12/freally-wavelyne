//! ⛔ **`Wavelyne Limiter`'s multiband split** — five bands on four fourth-order
//! Linkwitz–Riley crossovers, cascaded with the all-pass corrections `Wavelyne Multiband`'s tree
//! uses, so the five sum back flat in magnitude. Built from the crate's one state variable filter
//! (`crate::filter::Svf`).
//!
//! ```text
//!            ┌─ b1 ─ AP(f2) ─ AP(f3) ─ AP(f4) ─▶ band 1
//!   in ─ f1 ─┤
//!            └─ f2 ─┬─ b2 ─ AP(f3) ─ AP(f4) ───▶ band 2
//!                   └─ f3 ─┬─ b3 ─ AP(f4) ─────▶ band 3
//!                          └─ f4 ─┬────────────▶ band 4
//!                                 └────────────▶ band 5
//! ```
//!
//! ⚠ **Eighteen sections a channel, where forty would do the same.** An LR4 split is a
//! Butterworth section squared on each side, and the first section of both sides is one filter:
//! a state variable filter hands its low and its high at once, so a split is three sections, not
//! four. And an LR4's two halves summed — the correction a band owes a crossover it skipped — is
//! exactly one second-order all-pass at the corner, Q 1/√2 (`(s² − √2s + 1)/(s² + √2s + 1)`), so
//! a correction is one section, not a whole crossover of four. Measured: the multiband mode's
//! cost was its filters, and the bands sum flat either way (`the_five_bands_sum_flat`).
//!
//! ⚠ **The phase-compensated crossover, at no latency.** Each band has been through the phase of
//! every crossover, so the five sum to an all-pass of the input, flat in magnitude. ⛔ The
//! linear-phase crossover (a constant delay, the sum the input itself) is `Wavelyne
//! Multiband`'s to build (TASK-625) and is never built twice: it plugs in here, behind
//! [`Tree::split`], when that one lands.

use crate::filter::{Band, Shape, Svf};

/// How many bands.
pub(super) const BANDS: usize = 5;
/// How many crossovers that takes.
pub(super) const CROSSOVERS: usize = BANDS - 1;
/// ⚠ The smallest ratio between two neighbouring crossovers: dragged past each other, they stop.
const MIN_SPREAD: f64 = 1.05;
/// A Butterworth section's Q — and an LR4's all-pass's.
const Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

/// One LR4 split: a shared first section, a second on each side.
#[derive(Clone, Copy, Debug, Default)]
struct Split {
    first: Svf,
    low: Svf,
    high: Svf,
}

impl Split {
    fn tune(&mut self, hz: f64, rate: f64) {
        let band = |shape| Band {
            shape,
            freq_hz: hz,
            q: Q,
            gain_db: 0.0,
        };
        // ⚠ The shared section runs its taps; its own mode is never read.
        self.first.set(band(Shape::LowPass), rate);
        self.low.set(band(Shape::LowPass), rate);
        self.high.set(band(Shape::HighPass), rate);
    }

    fn reset(&mut self) {
        self.first.reset();
        self.low.reset();
        self.high.reset();
    }

    /// `(low, high)`. ⚠ An LR4's high half is not inverted (an even number of sections).
    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64) {
        let first = self.first.process_taps(input);
        (self.low.process(first.low), self.high.process(first.high))
    }
}

/// The all-pass an LR4 at `hz` sums to.
fn all_pass(hz: f64, rate: f64) -> Svf {
    Svf::new(
        Band {
            shape: Shape::AllPass,
            freq_hz: hz,
            q: Q,
            gain_db: 0.0,
        },
        rate,
    )
}

/// ⛔ The corners in order, each at least [`MIN_SPREAD`] above the last and under Nyquist.
pub(super) fn ordered(corners: [f64; CROSSOVERS], sample_rate: f64) -> [f64; CROSSOVERS] {
    let top = sample_rate * 0.45;
    let mut out = corners;
    for index in 0..CROSSOVERS {
        let floor = if index == 0 {
            10.0
        } else {
            out[index - 1] * MIN_SPREAD
        };
        out[index] = out[index].max(floor).min(top);
    }
    out
}

/// One channel's tree.
#[derive(Clone, Debug, Default)]
pub(super) struct Tree {
    /// The four crossovers, in cascade order.
    splits: [Split; CROSSOVERS],
    /// ⛔ The all-pass corrections: band 1 at f2, f3, f4; band 2 at f3, f4; band 3 at f4.
    correctors: [Svf; 6],
    /// Where the corners sit.
    corners: [f64; CROSSOVERS],
}

/// Which corner each corrector sits at.
const CORRECTOR_AT: [usize; 6] = [1, 2, 3, 2, 3, 3];

impl Tree {
    /// Lay the corners in at a rate, from silence.
    pub(super) fn prepare(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        self.tune(ordered(corners, sample_rate), sample_rate);
        self.reset();
    }

    /// Every section at `corners`, keeping the state.
    fn tune(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        for (split, corner) in self.splits.iter_mut().zip(corners) {
            split.tune(corner, sample_rate);
        }
        for (corrector, at) in self.correctors.iter_mut().zip(CORRECTOR_AT) {
            corrector.set_coefficients(all_pass(corners[at], sample_rate).coefficients());
        }
        self.corners = corners;
    }

    /// Move the corners, keeping the state. ⚠ Does nothing when they have not moved.
    pub(super) fn retune(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        let corners = ordered(corners, sample_rate);
        if corners != self.corners {
            self.tune(corners, sample_rate);
        }
    }

    /// Empty every filter.
    pub(super) fn reset(&mut self) {
        for split in &mut self.splits {
            split.reset();
        }
        for corrector in &mut self.correctors {
            corrector.reset();
        }
    }

    /// ⛔ **One sample into five bands that sum back to it** (in magnitude).
    pub(super) fn split(&mut self, input: f64) -> [f64; BANDS] {
        let (b1, rest) = self.splits[0].split(input);
        let (b2, rest) = self.splits[1].split(rest);
        let (b3, rest) = self.splits[2].split(rest);
        let (b4, b5) = self.splits[3].split(rest);
        let [c0, c1, c2, c3, c4, c5] = &mut self.correctors;
        let b1 = c2.process(c1.process(c0.process(b1)));
        let b2 = c4.process(c3.process(b2));
        let b3 = c5.process(b3);
        [b1, b2, b3, b4, b5]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{magnitude_at, sine, GATE_RATE};

    #[test]
    fn the_five_bands_sum_flat() {
        // ⛔ Across the crossover regions and between them: the sum's magnitude within 0.05 dB of
        // the input's.
        for freq in [
            30.0, 90.0, 120.0, 400.0, 600.0, 1_500.0, 2_500.0, 5_000.0, 8_000.0, 15_000.0,
        ] {
            let mut tree = Tree::default();
            tree.prepare([120.0, 600.0, 2_500.0, 8_000.0], GATE_RATE);
            let input = sine(freq, 0.5, 48_000, GATE_RATE);
            let summed: Vec<f64> = input.iter().map(|x| tree.split(*x).iter().sum()).collect();
            let gain = magnitude_at(&summed[24_000..], freq, GATE_RATE)
                / magnitude_at(&input[24_000..], freq, GATE_RATE);
            let db = 20.0 * gain.log10();
            assert!(
                db.abs() < 0.05,
                "at {freq} Hz the bands summed to {db:.3} dB"
            );
        }
    }

    #[test]
    fn each_band_holds_its_own_range() {
        let mut tree = Tree::default();
        tree.prepare([120.0, 600.0, 2_500.0, 8_000.0], GATE_RATE);
        for (band, freq) in [50.0, 280.0, 1_200.0, 4_500.0, 14_000.0].iter().enumerate() {
            let mut tree = tree.clone();
            let input = sine(*freq, 0.5, 48_000, GATE_RATE);
            let mut lanes = vec![Vec::new(); BANDS];
            for x in &input {
                for (lane, value) in lanes.iter_mut().zip(tree.split(*x)) {
                    lane.push(value);
                }
            }
            let levels: Vec<f64> = lanes
                .iter()
                .map(|lane| magnitude_at(&lane[24_000..], *freq, GATE_RATE))
                .collect();
            let (loudest, _) = levels
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .expect("five bands");
            assert_eq!(
                loudest,
                band,
                "{freq} Hz was loudest in band {}",
                loudest + 1
            );
        }
    }

    #[test]
    fn crossovers_dragged_past_each_other_stop() {
        let corners = ordered([500.0, 100.0, 100.0, 30_000.0], GATE_RATE);
        assert!(corners
            .windows(2)
            .all(|pair| pair[1] >= pair[0] * MIN_SPREAD - 1e-9));
        assert!(corners[3] <= GATE_RATE * 0.45);
    }
}
