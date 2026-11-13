//! ⛔ **`Wavelyne Limiter`'s multiband split** — five bands on four crossovers, from the
//! crate's one Linkwitz–Riley (`crate::filter::LinkwitzRiley`), cascaded with the all-pass
//! corrections `Wavelyne Multiband`'s tree uses, so the five sum back flat in magnitude.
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
//! ⚠ **The phase-compensated crossover, at no latency.** Each band has been through the phase of
//! every crossover, so the five sum to an all-pass of the input, flat in magnitude. ⛔ The
//! linear-phase crossover (a constant delay, the sum the input itself) is `Wavelyne
//! Multiband`'s to build (TASK-625) and is never built twice: it plugs in here, behind
//! [`Tree::split`], when that one lands.

use crate::filter::LinkwitzRiley;

/// How many bands.
pub(super) const BANDS: usize = 5;
/// How many crossovers that takes.
pub(super) const CROSSOVERS: usize = BANDS - 1;
/// LR4: two second-order sections a side.
const SECTIONS: usize = 2;
/// ⚠ The smallest ratio between two neighbouring crossovers: dragged past each other, they stop.
const MIN_SPREAD: f64 = 1.05;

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
    splits: [LinkwitzRiley; CROSSOVERS],
    /// ⛔ The all-pass corrections: band 1 at f2, f3, f4; band 2 at f3, f4; band 3 at f4.
    correctors: [LinkwitzRiley; 6],
    /// Where the corners sit.
    corners: [f64; CROSSOVERS],
}

/// Which corner each corrector sits at.
const CORRECTOR_AT: [usize; 6] = [1, 2, 3, 2, 3, 3];

impl Tree {
    /// Lay the corners in at a rate.
    pub(super) fn prepare(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        let corners = ordered(corners, sample_rate);
        for (split, corner) in self.splits.iter_mut().zip(corners) {
            *split = LinkwitzRiley::new(corner, SECTIONS, sample_rate);
        }
        for (corrector, at) in self.correctors.iter_mut().zip(CORRECTOR_AT) {
            *corrector = LinkwitzRiley::new(corners[at], SECTIONS, sample_rate);
        }
        self.corners = corners;
    }

    /// Move the corners, keeping the state. ⚠ Does nothing when they have not moved.
    pub(super) fn retune(&mut self, corners: [f64; CROSSOVERS], sample_rate: f64) {
        let corners = ordered(corners, sample_rate);
        if corners == self.corners {
            return;
        }
        for (split, corner) in self.splits.iter_mut().zip(corners) {
            split.set_frequency(corner, sample_rate);
        }
        for (corrector, at) in self.correctors.iter_mut().zip(CORRECTOR_AT) {
            corrector.set_frequency(corners[at], sample_rate);
        }
        self.corners = corners;
    }

    /// Empty every filter.
    pub(super) fn reset(&mut self) {
        for filter in self.splits.iter_mut().chain(self.correctors.iter_mut()) {
            filter.reset();
        }
    }

    /// ⛔ **One sample into five bands that sum back to it** (in magnitude).
    pub(super) fn split(&mut self, input: f64) -> [f64; BANDS] {
        let (b1, rest) = self.splits[0].split(input);
        let (b2, rest) = self.splits[1].split(rest);
        let (b3, rest) = self.splits[2].split(rest);
        let (b4, b5) = self.splits[3].split(rest);
        let [c0, c1, c2, c3, c4, c5] = &mut self.correctors;
        let b1 = all_pass(c2, all_pass(c1, all_pass(c0, b1)));
        let b2 = all_pass(c4, all_pass(c3, b2));
        let b3 = all_pass(c5, b3);
        [b1, b2, b3, b4, b5]
    }
}

/// ⚠ An LR crossover's halves added back together: an all-pass at its corner.
fn all_pass(filter: &mut LinkwitzRiley, input: f64) -> f64 {
    let (low, high) = filter.split(input);
    low + high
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
