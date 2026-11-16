//! ⛔ **Three bands that sum back to the input** — a shaper's two splits, at 6, 12 or 24 dB/oct
//! (TASK-649), on the crate's ONE crossover tree ([`crate::crossover::Tree`], *never two of the
//! same*).
//!
//! ▶ The splits are the tree's: Linkwitz–Riley pairs at 12 and 24 dB/oct, the low band put
//! through the high split's all-pass so the three add up to an all-pass of the input (flat in
//! level everywhere, the corners included), and at 6 dB/oct the first-order pair, low and the
//! input less it, whose sum is the input itself.
//!
//! ⚠ **Until the M12–M14 run's gates this file was a splitter of its own**, and at 12 dB/oct its
//! halves were one Butterworth section each, which is not a Linkwitz–Riley pair: three bands at
//! a flat curve came back 3 dB up at each corner
//! (`three_bands_sum_back_flat_at_every_slope_and_at_their_corners`). What is left here is what is
//! the Shaper's own: its two corners put in order and held inside the band, and its slope
//! selector's three choices.
//!
//! ⚠ **Nothing is built on the audio thread.** The tree is fixed arrays; laying a corner or a
//! slope in sets coefficients and allocates nothing, so a slope moved by automation is safe. A
//! new slope starts the tree from silence (its sections are different filters); a corner that
//! only moved keeps its state, so a dragged split does not click.

use crate::crossover::{Slope, Tree, MAX_BANDS};

/// ⛔ One channel's three-way split.
#[derive(Clone, Debug)]
pub(crate) struct Splitter {
    /// The crate's crossover tree, laid in with this splitter's two corners.
    tree: Tree,
    /// 0: 6 dB/oct, 1: 12, 2: 24.
    slope: usize,
    /// The two split frequencies the tree is laid in at, rising.
    corners: [f64; 2],
    /// The rate they are laid in for.
    rate: f64,
}

impl Splitter {
    /// ⛔ A splitter at `rate`, its splits at `low` and `high` Hz, 24 dB/oct.
    pub(crate) fn new(low: f64, high: f64, rate: f64) -> Self {
        let mut tree = Tree::default();
        tree.design(&[low, high], Slope::from_index(2), rate);
        Self {
            tree,
            slope: 2,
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
        let moved = (low - self.corners[0]).abs() > 1e-9 || (high - self.corners[1]).abs() > 1e-9;
        if slope != self.slope || moved {
            self.slope = slope;
            self.corners = [low, high];
            self.tree
                .design(&self.corners, Slope::from_index(slope), self.rate);
        }
    }

    /// Empty every filter.
    pub(crate) fn reset(&mut self) {
        self.tree.reset();
    }

    /// ⛔ **One sample into low, mid and high.**
    #[inline]
    pub(crate) fn split(&mut self, input: f64) -> [f64; 3] {
        let mut bands = [0.0; MAX_BANDS];
        self.tree.split(input, &mut bands);
        [bands[0], bands[1], bands[2]]
    }
}
