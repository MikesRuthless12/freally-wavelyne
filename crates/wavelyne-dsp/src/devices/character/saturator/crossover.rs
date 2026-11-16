//! ⛔⛔ **`Wavelyne Saturator`'s band split** (TASK-641): up to six bands at five movable
//! crossovers, each at 6, 12, 24 or 48 dB an octave, in minimum or linear phase.
//!
//! ## Minimum phase: the crate's one tree
//!
//! [`crate::crossover::Tree`] (*never two of the same*): the bands are split off one at a time,
//! the lowest below the first crossover and what is left above it split again at the second, and
//! each band is put through the all-pass of every crossover it skipped, so the whole sum is one
//! all-pass: **flat in level at every setting** (`unity_bands_sum_flat_at_every_slope`). At
//! 6 dB an octave the pair is a first-order low-pass and the rest, which sum to the input
//! exactly.
//!
//! ⚠ **Until the M12–M14 run's gates this file had a tree of its own**: the same Linkwitz-Riley
//! pairs on the same Butterworth Qs, each all-pass made by splitting a second time and adding
//! the halves (at 48 dB an octave, eight sections where the tree's all-pass is two), and at
//! 6 dB a smoothing pole where the tree has a first-order low-pass on the bilinear map, so its
//! halves did not cross at the frequency set
//! (`at_six_db_each_half_is_three_db_down_at_its_crossover`). What is left here is what is the
//! Saturator's own: its four slopes of the tree's five, its crossovers put in order, and the
//! linear-phase split below.
//!
//! ## Linear phase: complementary masks on one transform
//!
//! Each band is the input's short-time spectrum times a real, non-negative mask — a raised-cosine
//! step in log frequency at each crossover, as wide as the slope asks (two octaves at 6 dB,
//! a quarter at 48) — overlap-added back (`crate::stft`). The masks sum to one at every bin, so
//! the bands sum to the input, a frame late (declared). One analysis serves every band: its
//! spectrum is copied into each band's transform before that band's mask.

use crate::complex::Complex;
use crate::crossover::{Slope, Tree};
use crate::stft::Stft;

use super::controls::MAX_BANDS;

/// How many crossovers.
pub(crate) const CROSSOVERS: usize = MAX_BANDS - 1;

/// ⛔ **The Saturator's four slopes**, by its selector's position (`controls::SLOPES`): the
/// tree has a fifth, 36 dB/oct, that this device does not offer.
const SLOPES: [Slope; 4] = [
    Slope::Six,
    Slope::Twelve,
    Slope::TwentyFour,
    Slope::FortyEight,
];

// ⛔ The tree makes as many bands as the Saturator has, and the selector as many slopes.
const _: () = {
    assert!(MAX_BANDS == crate::crossover::MAX_BANDS);
    assert!(super::controls::SLOPES.len() == SLOPES.len());
};

/// ⛔⛔ **The splitter**, both channels, both phases.
#[derive(Clone, Debug, Default)]
pub(crate) struct Splitter {
    /// The rate.
    rate: f64,
    /// The trees, per channel.
    trees: [Tree; 2],
    /// The linear-phase transforms, `[channel][band]`.
    stfts: Vec<Vec<Stft>>,
    /// Each band's mask, below and at Nyquist.
    masks: Vec<Vec<f64>>,
    /// What the design was last made for: corners, slope, bands, linear.
    designed: ([f64; CROSSOVERS], usize, usize, bool),
}

/// The linear-phase frame at `rate`: 4,096 samples at 48 kHz, the same span at other rates.
fn frame_at(rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frame = (4_096.0 * rate / 48_000.0).round().max(1.0) as usize;
    frame.next_power_of_two().clamp(2_048, 16_384)
}

/// ⛔ **The low side of a raised-cosine step** in log frequency: one well below `corner`, zero
/// well above, a half at it, `octaves` wide.
fn step(hz: f64, corner: f64, octaves: f64) -> f64 {
    if hz <= 0.0 {
        return 1.0;
    }
    let travel = ((hz / corner).log2() / octaves).clamp(-0.5, 0.5);
    0.5 * (1.0 - (core::f64::consts::PI * travel).sin())
}

impl Splitter {
    /// ⛔ Sized for `rate`. Off the audio thread.
    pub(crate) fn prepare(&mut self, rate: f64) {
        self.rate = rate;
        let frame = frame_at(rate);
        self.stfts = (0..2)
            .map(|_| (0..MAX_BANDS).map(|_| Stft::with_frame(frame)).collect())
            .collect();
        self.masks = (0..MAX_BANDS).map(|_| vec![0.0; frame / 2 + 1]).collect();
        self.designed = ([0.0; CROSSOVERS], usize::MAX, 0, false);
        self.reset();
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        for tree in &mut self.trees {
            tree.reset();
        }
        for lane in &mut self.stfts {
            for stft in lane {
                stft.reset();
            }
        }
    }

    /// ⛔ **The latency of `linear` with `bands` bands**: a frame when it is linear and splits.
    pub(crate) fn latency(&self, bands: usize, linear: bool) -> usize {
        if bands > 1 && linear {
            self.stfts
                .first()
                .and_then(|lane| lane.first())
                .map_or(0, Stft::latency_samples)
        } else {
            0
        }
    }

    /// ⛔ **The crossovers in order**, each inside the band and above the last, for `bands`.
    pub(crate) fn corners(asked: [f64; CROSSOVERS], bands: usize, rate: f64) -> [f64; CROSSOVERS] {
        let top = 0.45 * rate;
        let mut corners = asked.map(|hz| hz.clamp(20.0, top));
        let used = bands.saturating_sub(1).min(CROSSOVERS);
        corners[..used].sort_by(f64::total_cmp);
        corners
    }

    /// ⛔ Designed for these settings — only when one moved. The audio thread: nothing allocated.
    pub(crate) fn design(
        &mut self,
        corners: [f64; CROSSOVERS],
        slope: usize,
        bands: usize,
        linear: bool,
    ) {
        let key = (corners, slope, bands, linear);
        #[allow(clippy::float_cmp)]
        let same = self.designed.0 == key.0
            && self.designed.1 == key.1
            && self.designed.2 == key.2
            && self.designed.3 == key.3;
        if same {
            return;
        }
        let used = bands.saturating_sub(1).min(CROSSOVERS);
        if linear {
            let octaves = [2.0, 1.0, 0.5, 0.25][slope.min(3)];
            let frame = (self.masks.first().map_or(1, Vec::len) - 1) * 2;
            #[allow(clippy::cast_precision_loss)]
            let bin_hz = self.rate / frame.max(1) as f64;
            for bin in 0..=frame / 2 {
                #[allow(clippy::cast_precision_loss)]
                let hz = bin as f64 * bin_hz;
                let mut below = 0.0;
                for (band, mask) in self.masks.iter_mut().enumerate().take(bands.min(MAX_BANDS)) {
                    let low = if band < used {
                        step(hz, corners[band], octaves)
                    } else {
                        1.0
                    };
                    // ⚠ A crossover set under the one below it is sorted first (`corners`),
                    // so each step is at or above the last and no mask goes negative.
                    mask[bin] = (low - below).max(0.0);
                    below = low;
                }
            }
        } else {
            // ⚠ The tree's own rule: a new slope or band count starts it from silence (its
            // sections are different filters); a crossover that only moved keeps its state.
            let slope = SLOPES[slope.min(SLOPES.len() - 1)];
            for tree in &mut self.trees {
                tree.design(&corners[..used], slope, self.rate);
            }
        }
        self.designed = key;
    }

    /// ⛔⛔ **One channel's tick into its bands.** `bands[b][..n]` is written for every band in
    /// use. The audio thread: nothing allocated.
    pub(crate) fn split(
        &mut self,
        channel: usize,
        input: &[f64],
        bands: &mut [[f64; super::styles::TICK]; MAX_BANDS],
        count: usize,
        linear: bool,
    ) {
        let n = input.len().min(super::styles::TICK);
        let count = count.clamp(1, MAX_BANDS);
        if count == 1 {
            bands[0][..n].copy_from_slice(&input[..n]);
            return;
        }
        if linear {
            let Some(lane) = self.stfts.get_mut(channel) else {
                bands[0][..n].copy_from_slice(&input[..n]);
                return;
            };
            for (index, x) in input[..n].iter().enumerate() {
                // ⚠ Every band's transform is fed, used or not, so all six stay in step: a band
                // brought in later resynthesises at the cursor the analysis is at.
                let mut due = false;
                for (band, stft) in lane.iter_mut().enumerate() {
                    let (out, now) = stft.exchange(*x);
                    bands[band][index] = out;
                    due = now;
                }
                if due {
                    let (first, rest) = lane.split_at_mut(1);
                    let spectrum = first[0].analyse();
                    for (offset, stft) in rest.iter_mut().enumerate().take(count - 1) {
                        let band = offset + 1;
                        let into = stft.spectrum_mut();
                        into.copy_from_slice(spectrum);
                        apply(into, &self.masks[band]);
                        stft.resynthesise();
                    }
                    apply(first[0].spectrum_mut(), &self.masks[0]);
                    first[0].resynthesise();
                }
            }
            return;
        }
        let tree = &mut self.trees[channel.min(1)];
        let mut split = [0.0; MAX_BANDS];
        for (index, x) in input[..n].iter().enumerate() {
            tree.split(*x, &mut split);
            for (band, value) in bands.iter_mut().zip(split).take(count) {
                band[index] = value;
            }
        }
    }
}

/// ⛔ A mask onto a spectrum, its mirror made to match.
fn apply(spectrum: &mut [Complex], mask: &[f64]) {
    for (bin, gain) in spectrum.iter_mut().zip(mask) {
        bin.re *= gain;
        bin.im *= gain;
    }
    Stft::mirror(spectrum);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::GATE_RATE;

    /// The bands of an impulse through `count` bands, summed, as a spectrum's level at `hz`.
    fn summed_db(count: usize, slope: usize, linear: bool, hz: f64) -> f64 {
        let mut splitter = Splitter::default();
        splitter.prepare(GATE_RATE);
        let corners =
            Splitter::corners([120.0, 500.0, 2_000.0, 6_000.0, 12_000.0], count, GATE_RATE);
        splitter.design(corners, slope, count, linear);
        let input = crate::testing::sine(hz, 0.5, 48_000, GATE_RATE);
        let mut out = Vec::with_capacity(input.len());
        let mut bands = [[0.0; super::super::styles::TICK]; MAX_BANDS];
        for piece in input.chunks(super::super::styles::TICK) {
            splitter.split(0, piece, &mut bands, count, linear);
            out.extend(
                (0..piece.len())
                    .map(|index| bands[..count].iter().map(|band| band[index]).sum::<f64>()),
            );
        }
        let settled = &out[24_000..];
        crate::level::to_db(crate::testing::magnitude_at(settled, hz, GATE_RATE) / 0.5)
    }

    #[test]
    fn unity_bands_sum_flat_at_every_slope() {
        // ⛔ A splitter with nothing in its bands is a wire: flat to a tenth of a decibel at
        // every probe, every slope, both phases, six bands.
        for linear in [false, true] {
            for slope in 0..4 {
                for hz in [60.0, 120.0, 400.0, 1_000.0, 2_000.0, 5_000.0, 12_000.0] {
                    let db = summed_db(6, slope, linear, hz);
                    assert!(
                        db.abs() < 0.1,
                        "slope {slope}, linear {linear}: {db:.3} dB at {hz} Hz"
                    );
                }
            }
        }
    }

    #[test]
    fn each_band_holds_its_own_frequencies() {
        // ⛔ The split splits: a 1 kHz tone through three bands at 500 and 2 000 Hz lands in
        // the middle one and not in the others.
        for linear in [false, true] {
            let mut splitter = Splitter::default();
            splitter.prepare(GATE_RATE);
            let corners = Splitter::corners([500.0, 2_000.0, 0.0, 0.0, 0.0], 3, GATE_RATE);
            splitter.design(corners, 2, 3, linear);
            let input = crate::testing::sine(1_000.0, 0.5, 48_000, GATE_RATE);
            let mut level = [0.0_f64; 3];
            let mut bands = [[0.0; super::super::styles::TICK]; MAX_BANDS];
            for (at, piece) in input.chunks(super::super::styles::TICK).enumerate() {
                splitter.split(0, piece, &mut bands, 3, linear);
                if at * super::super::styles::TICK > 24_000 {
                    for band in 0..3 {
                        for sample in &bands[band][..piece.len()] {
                            level[band] = level[band].max(sample.abs());
                        }
                    }
                }
            }
            assert!(level[1] > 0.4, "the middle band held {:.3}", level[1]);
            assert!(
                level[0] < 0.1 && level[2] < 0.1,
                "{level:?}, linear {linear}"
            );
        }
    }

    #[test]
    fn the_steeper_slope_is_steeper() {
        // ⛔ Each slope is its own: an octave past a lone crossover, a 48 dB/oct low band has
        // fallen much further than a 6 dB/oct one.
        let fall = |slope: usize| {
            let mut splitter = Splitter::default();
            splitter.prepare(GATE_RATE);
            splitter.design([1_000.0, 0.0, 0.0, 0.0, 0.0], slope, 2, false);
            let input = crate::testing::sine(2_000.0, 0.5, 24_000, GATE_RATE);
            let mut low = Vec::new();
            let mut bands = [[0.0; super::super::styles::TICK]; MAX_BANDS];
            for piece in input.chunks(super::super::styles::TICK) {
                splitter.split(0, piece, &mut bands, 2, false);
                low.extend_from_slice(&bands[0][..piece.len()]);
            }
            crate::level::to_db(
                crate::testing::magnitude_at(&low[12_000..], 2_000.0, GATE_RATE) / 0.5,
            )
        };
        let slopes: Vec<f64> = (0..4).map(fall).collect();
        for pair in slopes.windows(2) {
            assert!(pair[1] < pair[0] - 3.0, "{slopes:?}");
        }
        assert!(
            slopes[3] < -24.0,
            "48 dB/oct fell only {:.1} dB in an octave",
            slopes[3]
        );
    }

    /// ⛔⛔ **AT 6 dB AN OCTAVE EACH HALF IS 3 dB DOWN AT ITS CROSSOVER, WHEREVER IT IS SET** (row
    /// 166 of the M12–M14 run: the split onto the crate's one tree).
    ///
    /// ▶ The Saturator's own split made its 6 dB/oct pair from a smoothing pole
    /// (`filter::OnePole`), which is mapped for time constants, not for a corner: set to 12 kHz,
    /// the band below was 2.2 dB down at the crossover and the band above 10.8, and the band
    /// above let through a third of the very top of the spectrum. The tree's first-order
    /// low-pass is on the bilinear map, so the halves cross 3 dB down at the frequency the
    /// control says. ⚠ The two still add up to the input, as they always did.
    #[test]
    fn at_six_db_each_half_is_three_db_down_at_its_crossover() {
        for corner in [500.0, 2_000.0, 6_000.0, 12_000.0] {
            let mut splitter = Splitter::default();
            splitter.prepare(GATE_RATE);
            splitter.design([corner, 0.0, 0.0, 0.0, 0.0], 0, 2, false);
            let input = crate::testing::sine(corner, 0.5, 24_000, GATE_RATE);
            let mut halves = [Vec::new(), Vec::new()];
            let mut bands = [[0.0; super::super::styles::TICK]; MAX_BANDS];
            for piece in input.chunks(super::super::styles::TICK) {
                splitter.split(0, piece, &mut bands, 2, false);
                for (half, band) in halves.iter_mut().zip(&bands) {
                    half.extend_from_slice(&band[..piece.len()]);
                }
            }
            for (half, name) in halves.iter().zip(["below", "above"]) {
                let db = crate::level::to_db(
                    crate::testing::magnitude_at(&half[12_000..], corner, GATE_RATE) / 0.5,
                );
                assert!(
                    (db + 3.0103).abs() < 0.1,
                    "{corner} Hz: the band {name} is {db:.2} dB at its crossover"
                );
            }
        }
    }
}
