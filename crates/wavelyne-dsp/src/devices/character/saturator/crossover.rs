//! ⛔⛔ **`Wavelyne Saturator`'s band split** (TASK-641): up to six bands at five movable
//! crossovers, each at 6, 12, 24 or 48 dB an octave, in minimum or linear phase.
//!
//! ## Minimum phase: a Linkwitz-Riley tree, its phase made whole
//!
//! The bands are split off one at a time: the lowest below the first crossover, and what is left
//! above it split again at the second, and so on. A Linkwitz-Riley pair sums to an all-pass, so
//! a band split off early has not been through the later crossovers' turns that the bands above
//! it have; it is passed through each of them as an all-pass (the same pair, its halves summed),
//! and the whole sum is then one all-pass: **flat in level at every setting**
//! (`unity_bands_sum_flat_at_every_slope`). At 6 dB an octave the pair is a one-pole low-pass
//! and the rest, which sum to the input exactly, so nothing needs mending.
//!
//! | slope | low half | high half | their sum |
//! |---|---|---|---|
//! | 6 dB/oct | one pole | the input less it | the input |
//! | 12 dB/oct | one section, Q ½ | the same high-passed, inverted | a first-order all-pass |
//! | 24 dB/oct | two sections, Q 1/√2 | the same high-passed | a second-order all-pass |
//! | 48 dB/oct | four sections, a fourth-order Butterworth's Qs twice | the same high-passed | a fourth-order all-pass |
//!
//! ⚠ The sections are a fixed array set in place, not [`crate::filter::Cascade`]: the slope is a
//! control a producer turns while the transport rolls, and a `Cascade` of a new length is an
//! allocation.
//!
//! ## Linear phase: complementary masks on one transform
//!
//! Each band is the input's short-time spectrum times a real, non-negative mask — a raised-cosine
//! step in log frequency at each crossover, as wide as the slope asks (two octaves at 6 dB,
//! a quarter at 48) — overlap-added back (`crate::stft`). The masks sum to one at every bin, so
//! the bands sum to the input, a frame late (declared). One analysis serves every band: its
//! spectrum is copied into each band's transform before that band's mask.

use crate::complex::Complex;
use crate::filter::{Band, OnePole, Shape, Svf};
use crate::stft::Stft;

use super::controls::MAX_BANDS;

/// How many crossovers.
pub(crate) const CROSSOVERS: usize = MAX_BANDS - 1;

/// The most second-order sections a half has: 48 dB/oct.
const SECTIONS: usize = 4;

/// One crossover's two halves.
#[derive(Clone, Copy, Debug, Default)]
struct Split {
    /// The low half's sections.
    low: [Svf; SECTIONS],
    /// The high half's.
    high: [Svf; SECTIONS],
    /// How many are in use; zero for the one-pole split.
    sections: usize,
    /// Whether the high half is inverted (an odd count of sections).
    invert: bool,
    /// The one-pole split's low-pass.
    pole: OnePole,
}

impl Split {
    /// Point it at `hz` with `slope` (0 = 6, 1 = 12, 2 = 24, 3 = 48 dB/oct). The state is kept.
    fn design(&mut self, hz: f64, slope: usize, rate: f64) {
        // ⛔ **Each half is a Butterworth SQUARED**, which is what makes the pair sum to an
        // all-pass: `1/B²` and `sᴺ/B²` sum to `(1 + sᴺ)/B²`, and `|B(jω)|² = 1 + ωᴺ`. So 12 dB
        // is a first-order Butterworth twice (one section at Q ½), 24 a second-order twice, and
        // 48 a FOURTH-order Butterworth twice — its two pole pairs (Q 0.54 and 1.31) each
        // doubled. ⚠ Four sections all at Q 1/√2 is a second-order Butterworth to the fourth
        // power, and it notches 6 dB at the corner.
        let fourth = [
            crate::filter::butterworth_q(0, 2),
            crate::filter::butterworth_q(1, 2),
        ];
        let half = core::f64::consts::FRAC_1_SQRT_2;
        let (sections, qs) = match slope {
            0 => (0, [0.5; SECTIONS]),
            1 => (1, [0.5; SECTIONS]),
            2 => (2, [half; SECTIONS]),
            _ => (4, [fourth[0], fourth[1], fourth[0], fourth[1]]),
        };
        if sections != self.sections {
            for filter in self.low.iter_mut().chain(self.high.iter_mut()) {
                filter.reset();
            }
            self.pole.reset();
        }
        self.sections = sections;
        self.invert = sections % 2 == 1;
        self.pole.set_frequency(hz, rate);
        for ((low, high), q) in self
            .low
            .iter_mut()
            .zip(self.high.iter_mut())
            .zip(qs)
            .take(sections)
        {
            let band = |shape| Band {
                shape,
                freq_hz: hz,
                q,
                gain_db: 0.0,
            };
            low.set(band(Shape::LowPass), rate);
            high.set(band(Shape::HighPass), rate);
        }
    }

    /// Empty it.
    fn reset(&mut self) {
        for filter in self.low.iter_mut().chain(self.high.iter_mut()) {
            filter.reset();
        }
        self.pole.reset();
    }

    /// One sample into `(low, high)`, which sum to an all-pass (or, at 6 dB, the input).
    fn split(&mut self, x: f64) -> (f64, f64) {
        if self.sections == 0 {
            let low = self.pole.process(x);
            return (low, x - low);
        }
        let mut low = x;
        let mut high = x;
        for index in 0..self.sections {
            low = self.low[index].process(low);
            high = self.high[index].process(high);
        }
        (low, if self.invert { -high } else { high })
    }

    /// The pair as an all-pass: the halves summed.
    fn all_pass(&mut self, x: f64) -> f64 {
        let (low, high) = self.split(x);
        low + high
    }
}

/// One channel's minimum-phase tree.
#[derive(Clone, Copy, Debug, Default)]
struct Tree {
    /// The crossovers, low to high.
    splits: [Split; CROSSOVERS],
    /// ⛔ Each band's all-passes: band `b` passes through those of crossovers `b + 1 ..`.
    mend: [[Split; CROSSOVERS]; MAX_BANDS],
}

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
            for split in &mut tree.splits {
                split.reset();
            }
            for band in &mut tree.mend {
                for split in band {
                    split.reset();
                }
            }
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
            for tree in &mut self.trees {
                for (index, split) in tree.splits.iter_mut().enumerate().take(used) {
                    split.design(corners[index], slope, self.rate);
                }
                for (band, mend) in tree.mend.iter_mut().enumerate() {
                    for (index, split) in mend.iter_mut().enumerate().take(used) {
                        if index > band {
                            split.design(corners[index], slope, self.rate);
                        }
                    }
                }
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
        let used = count - 1;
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
        for (index, x) in input[..n].iter().enumerate() {
            let mut rest = *x;
            for (band, (split, mend)) in tree
                .splits
                .iter_mut()
                .zip(tree.mend.iter_mut())
                .enumerate()
                .take(used)
            {
                let (low, high) = split.split(rest);
                let mut low = low;
                for later in mend.iter_mut().take(used).skip(band + 1) {
                    low = later.all_pass(low);
                }
                bands[band][index] = low;
                rest = high;
            }
            bands[used][index] = rest;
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
}
