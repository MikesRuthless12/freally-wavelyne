//! ⛔ **Band splitting, three ways** — `Wavelyne Multiband`'s crossovers (TASK-625), written
//! once for every device that splits a signal into bands and puts it back together.
//!
//! ## The three phase behaviours, and what each one promises
//!
//! - **Minimum** — a cascaded Linkwitz-Riley tree ([`Tree`]). Each split's two halves sum to an
//!   all-pass, so every band that skipped a split is put through that split's all-pass (the
//!   corrections), and the bands sum to one all-pass of the input: flat in magnitude, the phase
//!   turned at each corner. Zero latency.
//! - **Linear** — the same band magnitudes as zero-phase gains on a short-time Fourier
//!   transform's bins ([`BandFrames`]). The magnitudes of a Linkwitz-Riley pair add to exactly one
//!   (`1/(1+wᵖ) + wᵖ/(1+wᵖ)`), so the bands sum to the input, delayed by one frame, with no phase
//!   turned anywhere.
//! - **Adaptive** — no split in the audio at all: a cascade of shelves, one at each corner, whose
//!   gains are the ratios of the bands' gains either side ([`ShelfCascade`]). With every band at
//!   the same gain each shelf is flat and the cascade is that gain, so a band that is not moving
//!   turns no phase and the device nulls against its input; the phase moves only around the
//!   corners of a band whose gain differs from its neighbour's, and only while it does. Zero
//!   latency. Built from complementary-crossover and shelving-filter prior art (Lipshitz and
//!   Vanderkooy; high-order shelves on Butterworth pole angles): the patents file's note on the
//!   dynamic-phase crossover.
//!
//! ## ⛔ The slopes
//!
//! 6, 12, 24, 36 and 48 dB/oct. A Linkwitz-Riley crossover of order `2n` is a Butterworth of order
//! `n`, squared, so every slope above 6 is a list of identical state variable sections
//! ([`crate::filter::Svf`]) on Butterworth pole angles — an `(s+1)²` is one section at Q ½, so
//! the odd orders need no first-order stage. ⚠ The high half is inverted when `n` is odd (12 and
//! 36): `L − H` is the all-pass there, `L + H` is not. 6 dB/oct is the first-order complementary
//! pair, `L = 1/(1+s)` and `H = 1 − L`, which sums to the input exactly.

use crate::complex::Complex;
use crate::fft;
use crate::filter::{butterworth_q, Band, Coefficients, HeldSvf};
use crate::stft;

/// The most bands a split makes.
pub(crate) const MAX_BANDS: usize = 6;
/// The most corners: one fewer than the bands.
pub(crate) const MAX_CORNERS: usize = MAX_BANDS - 1;
/// The most second-order sections in one half of one crossover (48 dB/oct).
const MAX_SECTIONS: usize = 4;

/// ⛔ **How steep each crossover is.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Slope {
    /// 6 dB/oct: the first-order complementary pair.
    Six,
    /// 12 dB/oct: Linkwitz-Riley 2.
    Twelve,
    /// 24 dB/oct: Linkwitz-Riley 4 — the default, and what every project before TASK-625 had.
    #[default]
    TwentyFour,
    /// 36 dB/oct: Linkwitz-Riley 6.
    ThirtySix,
    /// 48 dB/oct: Linkwitz-Riley 8.
    FortyEight,
}

impl Slope {
    /// The slope at a selector's position (`["6 dB/oct", …, "48 dB/oct"]`).
    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Six,
            1 => Self::Twelve,
            3 => Self::ThirtySix,
            4 => Self::FortyEight,
            _ => Self::TwentyFour,
        }
    }

    /// ⛔ The power `p` of the magnitude law `1/(1 + wᵖ)`: the dB/oct over six.
    pub(crate) const fn power(self) -> i32 {
        match self {
            Self::Six => 1,
            Self::Twelve => 2,
            Self::TwentyFour => 4,
            Self::ThirtySix => 6,
            Self::FortyEight => 8,
        }
    }

    /// The Q of each section of one half, and how many there are. ⚠ Empty for 6 dB/oct.
    fn sections(self) -> ([f64; MAX_SECTIONS], usize) {
        let flat = core::f64::consts::FRAC_1_SQRT_2;
        match self {
            Self::Six => ([0.0; MAX_SECTIONS], 0),
            Self::Twelve => ([0.5, 0.0, 0.0, 0.0], 1),
            Self::TwentyFour => ([flat, flat, 0.0, 0.0], 2),
            Self::ThirtySix => ([0.5, 1.0, 1.0, 0.0], 3),
            Self::FortyEight => {
                let (a, b) = (butterworth_q(0, 2), butterworth_q(1, 2));
                ([a, b, a, b], 4)
            }
        }
    }

    /// ⛔ Whether the high half is inverted so the pair sums to an all-pass (odd `n`).
    const fn inverts(self) -> bool {
        matches!(self, Self::Twelve | Self::ThirtySix)
    }

    /// ⛔ The Q of each section of the matching high-order shelf, and how many there are — the
    /// adaptive cascade's (Butterworth pole angles; one gentle section at 6 and 12 dB/oct).
    fn shelf_sections(self) -> ([f64; MAX_SECTIONS], usize) {
        match self {
            Self::Six => ([0.5, 0.0, 0.0, 0.0], 1),
            Self::Twelve => ([core::f64::consts::FRAC_1_SQRT_2, 0.0, 0.0, 0.0], 1),
            Self::TwentyFour => ([butterworth_q(0, 2), butterworth_q(1, 2), 0.0, 0.0], 2),
            Self::ThirtySix => (
                [
                    butterworth_q(0, 3),
                    butterworth_q(1, 3),
                    butterworth_q(2, 3),
                    0.0,
                ],
                3,
            ),
            Self::FortyEight => (
                [
                    butterworth_q(0, 4),
                    butterworth_q(1, 4),
                    butterworth_q(2, 4),
                    butterworth_q(3, 4),
                ],
                4,
            ),
        }
    }
}

/// ⛔ **The low half's magnitude at `freq_hz`** for a corner at `corner_hz`: `1/(1 + wᵖ)`, `w`
/// the two frequencies' prewarped ratio — exactly the realised Linkwitz-Riley magnitude of the
/// minimum-phase tree (the bilinear map is what the prewarp undoes), and the linear-phase mode's
/// gain. The high half is one minus it.
pub(crate) fn low_magnitude(freq_hz: f64, corner_hz: f64, slope: Slope, sample_rate: f64) -> f64 {
    let nyquist = sample_rate * 0.5;
    let warp =
        |hz: f64| (core::f64::consts::PI * hz.clamp(0.0, nyquist * 0.999_999) / sample_rate).tan();
    let ratio = warp(freq_hz) / warp(corner_hz).max(1e-12);
    1.0 / (1.0 + ratio.powi(slope.power()))
}

/// ⛔ **A first-order low-pass on the bilinear map** (a topology-preserving one-pole) — the 6 dB/oct
/// crossover's. ⚠ Not [`crate::filter::OnePole`], which is a smoothing pole and says itself it is
/// no filter for a signal path.
#[derive(Clone, Copy, Debug, Default)]
struct FirstOrder {
    /// `w/(1+w)`, `w` the prewarped corner.
    g: f64,
    /// The integrator.
    state: f64,
}

impl FirstOrder {
    /// Point it at `freq_hz`, keeping the state.
    fn set(&mut self, freq_hz: f64, sample_rate: f64) {
        let nyquist = sample_rate * 0.5;
        let warped =
            (core::f64::consts::PI * freq_hz.clamp(1.0, nyquist * 0.999) / sample_rate).tan();
        self.g = warped / (1.0 + warped);
    }

    /// One sample through: the low-pass.
    fn process(&mut self, input: f64) -> f64 {
        let v = (input - self.state) * self.g;
        let low = v + self.state;
        self.state = crate::filter::flush_denormal(low + v);
        low
    }
}

/// ⛔ **One crossover**: a low half and a high half that sum to an all-pass (or, at 6 dB/oct, to the
/// input). Fixed arrays, so nothing allocates and it is `Copy`.
///
/// ⚠ **The first section of both halves is one filter.** Each half is a list of state variable
/// sections at the same corner and Q's, and a state variable filter hands its low and its high
/// at once — so the first low-pass and the first high-pass, fed the same input, are one section
/// read twice (`Wavelyne Limiter`'s measured saving, TASK-624: three sections a split at 24
/// dB/oct where four did the same, and the same bits it had).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Crossover {
    /// The first section, both halves': its low tap and its high tap. ⛔ TASK-636: every section
    /// a [`HeldSvf`] — a tree runs dozens a sample, and they move only with a corner.
    shared: HeldSvf,
    /// The low half's other sections.
    low: [HeldSvf; MAX_SECTIONS - 1],
    /// The high half's.
    high: [HeldSvf; MAX_SECTIONS - 1],
    /// How many sections each half has, the shared one counted. ⚠ Zero is the first-order pair.
    sections: usize,
    /// The first-order pair's low-pass.
    first: FirstOrder,
    /// Whether the high half is inverted.
    invert: bool,
}

impl Crossover {
    /// ⛔ **Lay a corner in.** The state is kept when only the frequency moved, so a corner being
    /// dragged does not click; a new slope starts from silence (its sections are different
    /// filters).
    pub(crate) fn design(&mut self, corner_hz: f64, slope: Slope, sample_rate: f64) {
        let (qs, count) = slope.sections();
        let fresh = count != self.sections || slope.inverts() != self.invert;
        if fresh {
            self.reset();
        }
        self.sections = count;
        self.invert = slope.inverts();
        self.first.set(corner_hz, sample_rate);
        if count > 0 {
            // ⚠ Its own mode is never read: the split takes its taps.
            self.shared
                .set(Band::low_pass(corner_hz, qs[0]), sample_rate);
        }
        for (index, q) in qs.iter().take(count).enumerate().skip(1) {
            self.low[index - 1].set(Band::low_pass(corner_hz, *q), sample_rate);
            self.high[index - 1].set(Band::high_pass(corner_hz, *q), sample_rate);
        }
    }

    /// Empty every section.
    pub(crate) fn reset(&mut self) {
        self.shared.reset();
        for section in self.low.iter_mut().chain(self.high.iter_mut()) {
            section.reset();
        }
        self.first.state = 0.0;
    }

    /// ⛔ One sample into `(low, high)`.
    #[inline]
    pub(crate) fn split(&mut self, input: f64) -> (f64, f64) {
        if self.sections == 0 {
            let low = self.first.process(input);
            return (low, input - low);
        }
        let taps = self.shared.process_taps(input);
        let (mut low, mut high) = (taps.low, taps.high);
        for index in 0..self.sections - 1 {
            low = self.low[index].process(low);
            high = self.high[index].process(high);
        }
        (low, if self.invert { -high } else { high })
    }

    /// ⛔ TASK-636: **two channels' crossovers at once** — [`Self::split`] on each, section by
    /// section side by side, so one channel's recurrence runs while the other's waits. The same
    /// operations on each, to the bit. ⚠ The two laid in alike (one tree per channel).
    #[inline]
    fn split_pair(pair: [&mut Self; 2], inputs: [f64; 2]) -> [(f64, f64); 2] {
        let [a, b] = pair;
        if a.sections == 0 || a.sections != b.sections {
            return [a.split(inputs[0]), b.split(inputs[1])];
        }
        let (ta, tb) = (
            a.shared.process_taps(inputs[0]),
            b.shared.process_taps(inputs[1]),
        );
        let (mut low, mut high) = ([ta.low, tb.low], [ta.high, tb.high]);
        for index in 0..a.sections - 1 {
            low[0] = a.low[index].process(low[0]);
            low[1] = b.low[index].process(low[1]);
            high[0] = a.high[index].process(high[0]);
            high[1] = b.high[index].process(high[1]);
        }
        [
            (low[0], if a.invert { -high[0] } else { high[0] }),
            (low[1], if b.invert { -high[1] } else { high[1] }),
        ]
    }

    /// ⚠ The two halves added back: the all-pass this corner turns a signal by.
    #[cfg(test)]
    pub(crate) fn all_pass(&mut self, input: f64) -> f64 {
        let (low, high) = self.split(input);
        low + high
    }
}

/// ⛔ **A corner's all-pass on its own** — what its two halves add to, `Bₙ(−s)/Bₙ(s)` for the
/// Linkwitz-Riley of order `2n` (`Bₙ` its Butterworth): a state variable all-pass per quadratic of
/// `Bₙ` and a first-order one for an odd `n`, on the same bilinear map as the halves, so it is the
/// same rational function. ▶ A quarter of splitting and adding at 24 dB/oct (one section for four)
/// — the tree's corrections, ten of them at six bands. At 6 dB/oct the pair adds to the input
/// itself: nothing to do.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AllPass {
    /// The second-order sections (held: see [`Crossover`]).
    sections: [HeldSvf; 2],
    /// How many are in use.
    count: usize,
    /// The first-order section, for an odd order.
    first: FirstOrder,
    /// Whether it is in use.
    odd: bool,
}

impl AllPass {
    /// Lay a corner in, keeping the state when only the frequency moved.
    pub(crate) fn design(&mut self, corner_hz: f64, slope: Slope, sample_rate: f64) {
        let flat = core::f64::consts::FRAC_1_SQRT_2;
        let (qs, count, odd): ([f64; 2], usize, bool) = match slope {
            Slope::Six => ([0.0; 2], 0, false),
            Slope::Twelve => ([0.0; 2], 0, true),
            Slope::TwentyFour => ([flat, 0.0], 1, false),
            Slope::ThirtySix => ([1.0, 0.0], 1, true),
            Slope::FortyEight => ([butterworth_q(0, 2), butterworth_q(1, 2)], 2, false),
        };
        if count != self.count || odd != self.odd {
            self.reset();
        }
        self.count = count;
        self.odd = odd;
        self.first.set(corner_hz, sample_rate);
        for (section, q) in self.sections.iter_mut().zip(qs).take(count) {
            section.set(
                Band {
                    shape: crate::filter::Shape::AllPass,
                    freq_hz: corner_hz,
                    q,
                    gain_db: 0.0,
                },
                sample_rate,
            );
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        for section in &mut self.sections {
            section.reset();
        }
        self.first.state = 0.0;
    }

    /// ⛔ TASK-636: two channels' all-passes at once, section by section side by side — the same
    /// as [`Self::process`] on each, to the bit.
    #[inline]
    fn process_pair(pair: [&mut Self; 2], inputs: [f64; 2]) -> [f64; 2] {
        let [a, b] = pair;
        if a.count != b.count || a.odd != b.odd {
            return [a.process(inputs[0]), b.process(inputs[1])];
        }
        let mut signal = inputs;
        if a.odd {
            signal[0] = 2.0f64.mul_add(a.first.process(signal[0]), -signal[0]);
            signal[1] = 2.0f64.mul_add(b.first.process(signal[1]), -signal[1]);
        }
        for (first, second) in a
            .sections
            .iter_mut()
            .zip(b.sections.iter_mut())
            .take(a.count)
        {
            signal[0] = first.process(signal[0]);
            signal[1] = second.process(signal[1]);
        }
        signal
    }

    /// One sample through.
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let mut signal = input;
        if self.odd {
            // ⚠ `2·L − 1` of the first-order low-pass is `(1 − s)/(1 + s)`.
            signal = 2.0f64.mul_add(self.first.process(signal), -signal);
        }
        for section in self.sections.iter_mut().take(self.count) {
            signal = section.process(signal);
        }
        signal
    }
}

/// ⛔ **A minimum-phase split into up to [`MAX_BANDS`] bands that sum to one all-pass.**
///
/// ```text
///            ┌─ low ─────── AP(c₂) ── AP(c₃) ──▶ band 1
///   in ─ c₁ ─┤
///            └─ rest ─ c₂ ─┬─ low ── AP(c₃) ───▶ band 2
///                          └ rest ─ c₃ ─┬──────▶ band 3
///                                       └──────▶ band 4
/// ```
///
/// ⛔ **The `AP(…)` corrections are not optional**: band 1 went through one split and band 4
/// through three, and adding signals that disagree about phase is a notch at every corner.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tree {
    /// The splits, in cascade order.
    splits: [Crossover; MAX_CORNERS],
    /// ⚠ `corrections[i][j]`: band `i` put through corner `j`'s all-pass, for every `j > i`.
    corrections: [[AllPass; MAX_CORNERS]; MAX_CORNERS],
    /// How many corners are in use.
    corners: usize,
    /// The slope they were laid in at.
    slope: Slope,
}

impl Tree {
    /// ⛔ **Lay the corners in** (rising; `corners.len()` is the bands less one, at most
    /// [`MAX_CORNERS`]). A different count or slope starts the tree from silence.
    pub(crate) fn design(&mut self, corners: &[f64], slope: Slope, sample_rate: f64) {
        let count = corners.len().min(MAX_CORNERS);
        if count != self.corners || slope != self.slope {
            self.reset();
        }
        self.corners = count;
        self.slope = slope;
        for (split, corner) in self.splits.iter_mut().zip(corners.iter().take(count)) {
            split.design(*corner, slope, sample_rate);
        }
        for (band, row) in self.corrections.iter_mut().enumerate().take(count) {
            for (correction, corner) in row
                .iter_mut()
                .zip(corners.iter())
                .take(count)
                .skip(band + 1)
            {
                correction.design(*corner, slope, sample_rate);
            }
        }
    }

    /// Empty every filter.
    pub(crate) fn reset(&mut self) {
        for split in &mut self.splits {
            split.reset();
        }
        for row in &mut self.corrections {
            for correction in row {
                correction.reset();
            }
        }
    }

    /// How many bands it makes.
    #[cfg(test)]
    pub(crate) const fn bands(&self) -> usize {
        self.corners + 1
    }

    /// ⛔⛔ TASK-636: **two channels' trees at once** — [`Self::split`] on each, every crossover
    /// and every correction side by side, so the two channels' recurrences overlap: the same bands,
    /// to the bit (`a_pair_of_trees_is_two_trees_to_the_bit`). ⚠ Laid in alike (as a device lays
    /// its channels' trees); two that are not are each split alone.
    pub(crate) fn split_pair(
        trees: &mut [Self; 2],
        inputs: [f64; 2],
        out: &mut [[f64; MAX_BANDS]; 2],
    ) {
        let [a, b] = trees;
        if a.corners != b.corners {
            a.split(inputs[0], &mut out[0]);
            b.split(inputs[1], &mut out[1]);
            return;
        }
        let corners = a.corners;
        let mut rest = inputs;
        for (band, (first, second)) in a
            .splits
            .iter_mut()
            .zip(b.splits.iter_mut())
            .take(corners)
            .enumerate()
        {
            let [(low_a, high_a), (low_b, high_b)] = Crossover::split_pair([first, second], rest);
            out[0][band] = low_a;
            out[1][band] = low_b;
            rest = [high_a, high_b];
        }
        out[0][corners] = rest[0];
        out[1][corners] = rest[1];
        let [out_a, out_b] = out;
        for (band, ((value_a, value_b), (row_a, row_b))) in out_a
            .iter_mut()
            .zip(out_b.iter_mut())
            .zip(a.corrections.iter_mut().zip(b.corrections.iter_mut()))
            .enumerate()
            .take(corners)
        {
            for (first, second) in row_a
                .iter_mut()
                .zip(row_b.iter_mut())
                .take(corners)
                .skip(band + 1)
            {
                [*value_a, *value_b] = AllPass::process_pair([first, second], [*value_a, *value_b]);
            }
        }
    }

    /// ⛔ **One sample into its bands**, written to `out[..self.bands()]`.
    pub(crate) fn split(&mut self, input: f64, out: &mut [f64; MAX_BANDS]) {
        let mut rest = input;
        for (band, split) in self.splits.iter_mut().take(self.corners).enumerate() {
            let (low, high) = split.split(rest);
            out[band] = low;
            rest = high;
        }
        out[self.corners] = rest;
        let corners = self.corners;
        for (band, (value, row)) in out
            .iter_mut()
            .zip(self.corrections.iter_mut())
            .enumerate()
            .take(corners)
        {
            for correction in row.iter_mut().take(corners).skip(band + 1) {
                *value = correction.process(*value);
            }
        }
    }
}

/// ⛔ **The adaptive phase's audio path**: a high-order low shelf at each corner, whose gain is the
/// ratio of the band gains either side of it, and the top band's gain over all.
///
/// ▶ At a frequency inside band `j` every shelf above it reads its full ratio and every one below
/// it reads one, so the product telescopes to `g_last · g_j / g_last = g_j`. ⛔ With every gain
/// equal each ratio is one, each section is the identity to the bit
/// ([`Coefficients::low_shelf_moved`]), and the cascade is that gain — a band that is not moving
/// turns no phase.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ShelfCascade {
    /// The sections, per corner. ⛔ TASK-636: held ([`HeldSvf`]), as the trees' are.
    sections: [[HeldSvf; MAX_SECTIONS]; MAX_CORNERS],
    /// Each section designed at 0 dB, so a sample only moves its gain.
    designs: [[Coefficients; MAX_SECTIONS]; MAX_CORNERS],
    /// ⛔ TASK-636: the amplitude each corner's sections were last moved to, as bits — the same
    /// amplitude again moves nothing (a band whose gain stands still, every corner at rest).
    moved_to: [Option<u64>; MAX_CORNERS],
    /// Sections per corner.
    count: usize,
    /// Corners in use.
    corners: usize,
}

/// ⛔ The quietest a band's gain is taken as in a shelf's ratio: −120 dB, so a muted band is a
/// division by a number rather than by zero.
const SHELF_FLOOR: f64 = 1e-6;

impl ShelfCascade {
    /// Lay the corners in; a different count or slope starts it from silence.
    pub(crate) fn design(&mut self, corners: &[f64], slope: Slope, sample_rate: f64) {
        let (qs, count) = slope.shelf_sections();
        let used = corners.len().min(MAX_CORNERS);
        if count != self.count || used != self.corners {
            self.reset();
        }
        self.count = count;
        self.corners = used;
        self.moved_to = [None; MAX_CORNERS];
        for (corner, hz) in corners.iter().take(used).enumerate() {
            for (section, q) in qs.iter().take(count).enumerate() {
                self.designs[corner][section] =
                    Band::low_shelf(*hz, *q, 0.0).coefficients(sample_rate);
            }
        }
    }

    /// Empty every section.
    pub(crate) fn reset(&mut self) {
        for row in &mut self.sections {
            for section in row {
                section.reset();
            }
        }
    }

    /// ⛔ **One sample through**, each band at its linear gain (`gains[..=corners]`). The audio
    /// thread: a square root or three a moving corner, nothing allocated.
    pub(crate) fn process(&mut self, input: f64, gains: &[f64; MAX_BANDS]) -> f64 {
        let mut signal = input;
        for corner in 0..self.corners {
            let below = gains[corner].max(SHELF_FLOOR);
            let above = gains[corner + 1].max(SHELF_FLOOR);
            // ⛔ Each section's amplitude is the ratio's 2·count-th root: `count` sections of `a²`
            // each multiply to the ratio. ⚠ A flat shelf is exactly 1 — the identity to the bit,
            // its integrators still following the signal, so the next move starts from it.
            let amplitude = if below == above {
                1.0
            } else {
                let ratio = below / above;
                match self.count {
                    1 => ratio.sqrt(),
                    2 => ratio.sqrt().sqrt(),
                    3 => ratio.sqrt().cbrt(),
                    _ => ratio.sqrt().sqrt().sqrt(),
                }
            };
            let bits = Some(amplitude.to_bits());
            let moved = self.moved_to[corner] != bits;
            self.moved_to[corner] = bits;
            for section in 0..self.count {
                let filter = &mut self.sections[corner][section];
                if moved {
                    filter
                        .set_coefficients(self.designs[corner][section].low_shelf_moved(amplitude));
                }
                signal = filter.process(signal);
            }
        }
        signal * gains[self.corners].max(0.0)
    }
}

/// ⛔ **The linear-phase frame for a rate**: about 85 ms (4 096 at 44.1 and 48 kHz), so a corner as
/// low as 30 Hz has bins under it. ⚠ It is the mode's latency.
pub(crate) fn linear_frame(sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (sample_rate.max(8_000.0) * 0.085) as usize;
    samples.next_power_of_two()
}

/// ⛔ **A linear-phase band split of one lane or two**: one analysis, one synthesis per band, each
/// band's zero-phase gains applied to the bins between.
///
/// ⚠ The same machine as [`crate::stft::Stft`] — a Hann window in and out at 75 % overlap, the
/// square's sum divided out, a latency of one whole frame — with several outputs where that one
/// has one. ▶ **Two lanes ride one complex transform**: the left as the real part and the right as
/// the imaginary, and since every band's gain is real and the same at a bin and its mirror, each
/// band's inverse gives the left band as its real part and the right as its imaginary — half the
/// transforms, and the twiddles read from one table ([`fft::Plan`]) rather than worked out
/// each hop. ⛔ Every buffer is allocated by [`BandFrames::new`] at the largest frame it will be
/// asked for; [`BandFrames::process`] allocates nothing. The working spectra are lent by the
/// caller ([`FrameWork`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct BandFrames {
    /// The window, for the current frame.
    window: Vec<f64>,
    /// The planned transform, its tables made for the largest frame.
    plan: fft::Plan,
    /// The last frame of each lane's input, as rings.
    input: [Vec<f64>; 2],
    /// What overlap-add has gathered for each lane's bands.
    outputs: [[Vec<f64>; MAX_BANDS]; 2],
    /// One lane or two.
    lanes: usize,
    /// The cursor of every ring.
    cursor: usize,
    /// Samples since the last frame.
    filled: usize,
    /// The frame in use (a power of two).
    frame: usize,
    /// A quarter of it.
    hop: usize,
    /// The window square's overlap sum, inverted.
    scale: f64,
}

/// ⛔ **The spectra a frame is worked in**, lent to a [`BandFrames`].
#[derive(Clone, Debug, Default)]
pub(crate) struct FrameWork {
    /// The analysed frame.
    spectrum: Vec<Complex>,
    /// One band's copy of it.
    band: Vec<Complex>,
}

impl FrameWork {
    /// Room for frames up to `max_frame`.
    pub(crate) fn new(max_frame: usize) -> Self {
        Self {
            spectrum: vec![Complex::ZERO; max_frame],
            band: vec![Complex::ZERO; max_frame],
        }
    }
}

impl BandFrames {
    /// ⛔ Every buffer for `lanes` (1 or 2), at the largest frame it will be asked for. Off the
    /// audio thread.
    pub(crate) fn new(max_frame: usize, lanes: usize) -> Self {
        let max_frame = max_frame.max(64).next_power_of_two();
        let lanes = lanes.clamp(1, 2);
        let ring = |used: bool| {
            if used {
                vec![0.0; max_frame]
            } else {
                Vec::new()
            }
        };
        let mut frames = Self {
            window: vec![0.0; max_frame],
            plan: fft::Plan::new(max_frame),
            input: [ring(true), ring(lanes == 2)],
            outputs: [
                core::array::from_fn(|_| ring(true)),
                core::array::from_fn(|_| ring(lanes == 2)),
            ],
            lanes,
            ..Self::default()
        };
        frames.set_frame(max_frame);
        frames
    }

    /// ⛔ **Use a frame of `frame` samples** (a power of two, at most the one built for). The window
    /// is laid again and every ring emptied — a change of oversampling, not a sample's work.
    pub(crate) fn set_frame(&mut self, frame: usize) {
        let frame = frame
            .max(64)
            .next_power_of_two()
            .min(self.window.len().max(64));
        if frame == self.frame || self.window.len() < frame {
            return;
        }
        self.frame = frame;
        self.hop = frame / 4;
        for (index, slot) in self.window[..frame].iter_mut().enumerate() {
            *slot = stft::hann(index, frame);
        }
        let mut overlap = 0.0;
        let mut at = 0;
        while at < frame {
            overlap += self.window[at] * self.window[at];
            at += self.hop;
        }
        self.scale = 1.0 / overlap.max(1e-12);
        self.reset();
    }

    /// The frame in use: the latency, in samples.
    pub(crate) const fn latency(&self) -> usize {
        self.frame
    }

    /// Empty every ring.
    pub(crate) fn reset(&mut self) {
        for lane in &mut self.input {
            lane.fill(0.0);
        }
        for lane in &mut self.outputs {
            for output in lane {
                output.fill(0.0);
            }
        }
        self.cursor = 0;
        self.filled = 0;
    }

    /// ⛔ **One sample of one lane in, each of the first `bands` bands' samples out**, one frame
    /// late. `curves` holds each band's zero-phase gain per bin (`frame / 2 + 1` of them).
    pub(crate) fn process(
        &mut self,
        sample: f64,
        curves: &[Vec<f64>; MAX_BANDS],
        bands: usize,
        work: &mut FrameWork,
        out: &mut [f64; MAX_BANDS],
    ) {
        let mut pair = [*out, [0.0; MAX_BANDS]];
        self.process_pair([sample, 0.0], curves, bands, work, &mut pair);
        *out = pair[0];
    }

    /// ⛔ **One sample of each of two lanes in, each lane's bands out**, one frame late. ⚠ A
    /// one-lane `BandFrames` reads only the first lane.
    pub(crate) fn process_pair(
        &mut self,
        samples: [f64; 2],
        curves: &[Vec<f64>; MAX_BANDS],
        bands: usize,
        work: &mut FrameWork,
        out: &mut [[f64; MAX_BANDS]; 2],
    ) {
        if self.frame == 0 {
            // ⚠ Never set up: nothing comes out rather than an index past an empty ring.
            *out = [[0.0; MAX_BANDS]; 2];
            return;
        }
        let wrap = self.frame - 1;
        for lane in 0..self.lanes {
            self.input[lane][self.cursor] = samples[lane];
            for (band, slot) in out[lane].iter_mut().enumerate().take(bands) {
                let ring = &mut self.outputs[lane][band];
                *slot = ring[self.cursor] * self.scale;
                ring[self.cursor] = 0.0;
            }
        }
        self.cursor = (self.cursor + 1) & wrap;
        self.filled += 1;
        if self.filled >= self.hop {
            self.filled = 0;
            self.analyse(curves, bands, work);
        }
    }

    /// One frame: analysed once, each band's gains applied, each resynthesised into its rings.
    fn analyse(&mut self, curves: &[Vec<f64>; MAX_BANDS], bands: usize, work: &mut FrameWork) {
        let frame = self.frame;
        let wrap = frame - 1;
        let half = frame / 2;
        let paired = self.lanes == 2;
        let spectrum = &mut work.spectrum[..frame];
        for (index, bin) in spectrum.iter_mut().enumerate() {
            let from = (self.cursor + index) & wrap;
            let right = if paired { self.input[1][from] } else { 0.0 };
            *bin = Complex::new(self.input[0][from], right) * self.window[index];
        }
        self.plan.forward(spectrum);
        for (band, curve) in curves.iter().enumerate().take(bands) {
            let copy = &mut work.band[..frame];
            // ⚠ A real gain, the same at a bin and its mirror: the two lanes stay apart.
            for (index, bin) in copy.iter_mut().enumerate() {
                let mirrored = if index <= half { index } else { frame - index };
                *bin = spectrum[index] * curve[mirrored];
            }
            self.plan.inverse(copy);
            for (index, bin) in copy.iter().enumerate() {
                let into = (self.cursor + index) & wrap;
                self.outputs[0][band][into] += bin.re * self.window[index];
                if paired {
                    self.outputs[1][band][into] += bin.im * self.window[index];
                }
            }
        }
    }
}

/// ⛔ **One band's zero-phase gain at every bin of a frame** — a band of a split (`corners` below
/// and above it, `None` at the ends) or a floating band (`Some((hz, q))` instead). Off the audio
/// thread's hot path: a design, done when a corner moves.
pub(crate) fn band_curve(
    curve: &mut [f64],
    frame: usize,
    sample_rate: f64,
    shape: CurveShape,
    slope: Slope,
) {
    let bins = (frame / 2 + 1).min(curve.len());
    #[allow(clippy::cast_precision_loss)]
    let bin_hz = sample_rate / frame as f64;
    let floating = match shape {
        CurveShape::Floating { hz, q } => Some(normalised_band_pass(hz, q, sample_rate)),
        CurveShape::Split { .. } => None,
    };
    for (bin, slot) in curve.iter_mut().enumerate().take(bins) {
        #[allow(clippy::cast_precision_loss)]
        let hz = bin as f64 * bin_hz;
        *slot = match shape {
            CurveShape::Split {
                corners,
                count,
                index,
            } => {
                // ⛔ Every high half under the band, then its own low half — the tree's path, so
                // the bands' gains telescope to one at every bin.
                let mut gain = 1.0;
                for corner in corners.iter().take(index.min(count)) {
                    gain *= 1.0 - low_magnitude(hz, *corner, slope, sample_rate);
                }
                if index < count {
                    gain *= low_magnitude(hz, corners[index], slope, sample_rate);
                }
                gain
            }
            CurveShape::Floating { .. } => floating.map_or(0.0, |design| {
                design.response_at(hz.max(0.0), sample_rate).abs()
            }),
        };
    }
}

/// What [`band_curve`] draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CurveShape {
    /// Band `index` of a split at `corners[..count]`.
    Split {
        /// The split's corners, rising.
        corners: [f64; MAX_CORNERS],
        /// How many are in use.
        count: usize,
        /// Which band, from the bottom.
        index: usize,
    },
    /// A floating band: a band-pass's magnitude.
    Floating {
        /// Its centre.
        hz: f64,
        /// Its Q.
        q: f64,
    },
}

/// ⛔ **A band-pass at `hz` that is 0 dB at its centre** — a floating band's region, everywhere
/// one is drawn or heard or listened to.
pub(crate) fn normalised_band_pass(hz: f64, q: f64, sample_rate: f64) -> Coefficients {
    Band::band_pass(hz, q)
        .coefficients(sample_rate)
        .normalised_band_pass(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// The magnitude response, in dB, of `run` at `hz`, from its impulse response.
    fn response_db(mut run: impl FnMut(f64) -> f64, hz: f64, length: usize) -> f64 {
        let omega = core::f64::consts::TAU * hz / RATE;
        let (mut re, mut im) = (0.0, 0.0);
        for n in 0..length {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let y = run(x);
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            re += y * phase.cos();
            im -= y * phase.sin();
        }
        20.0 * re.hypot(im).log10()
    }

    const PROBES: [f64; 12] = [
        25.0, 90.0, 120.0, 150.0, 700.0, 800.0, 900.0, 2_000.0, 4_900.0, 5_000.0, 9_000.0, 18_000.0,
    ];

    #[test]
    fn every_slope_s_tree_sums_flat() {
        // ⛔⛔ TASK-625's Verify, the minimum-phase half: the bands summed are flat at every slope
        // and every band count, the probes bracketing every corner.
        let corners = [120.0, 800.0, 2_000.0, 5_000.0, 9_000.0];
        for slope in [
            Slope::Six,
            Slope::Twelve,
            Slope::TwentyFour,
            Slope::ThirtySix,
            Slope::FortyEight,
        ] {
            for used in 0..=MAX_CORNERS {
                let mut tree = Tree::default();
                tree.design(&corners[..used], slope, RATE);
                let mut out = [0.0; MAX_BANDS];
                for probe in PROBES {
                    tree.reset();
                    let db = response_db(
                        |x| {
                            tree.split(x, &mut out);
                            out[..tree.bands()].iter().sum()
                        },
                        probe,
                        1 << 15,
                    );
                    assert!(
                        db.abs() < 0.01,
                        "{slope:?} with {used} corners summed to {db:.5} dB at {probe} Hz"
                    );
                }
            }
        }
    }

    #[test]
    fn a_pair_of_trees_is_two_trees_to_the_bit() {
        // ⛔ TASK-636: `Tree::split_pair` steps two channels' trees side by side — the same
        // bands as each split alone, to the bit, at every slope and band count.
        let corners = [120.0, 800.0, 2_000.0, 5_000.0, 9_000.0];
        let mut seed = 0x1234_5678_u32;
        let mut noise = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            f64::from(seed) / f64::from(u32::MAX) - 0.5
        };
        for slope in [
            Slope::Six,
            Slope::Twelve,
            Slope::TwentyFour,
            Slope::ThirtySix,
            Slope::FortyEight,
        ] {
            for used in 0..=MAX_CORNERS {
                let mut alone = [Tree::default(), Tree::default()];
                let mut paired = [Tree::default(), Tree::default()];
                for tree in alone.iter_mut().chain(paired.iter_mut()) {
                    tree.design(&corners[..used], slope, RATE);
                }
                for _ in 0..4_096 {
                    let inputs = [noise(), noise()];
                    let mut one = [[0.0; MAX_BANDS]; 2];
                    for (channel, tree) in alone.iter_mut().enumerate() {
                        tree.split(inputs[channel], &mut one[channel]);
                    }
                    let mut two = [[0.0; MAX_BANDS]; 2];
                    Tree::split_pair(&mut paired, inputs, &mut two);
                    for (a, b) in one.iter().flatten().zip(two.iter().flatten()) {
                        assert_eq!(a.to_bits(), b.to_bits(), "{slope:?}, {used} corners");
                    }
                }
            }
        }
    }

    #[test]
    fn a_corner_s_all_pass_is_what_its_halves_add_to() {
        // ⛔ The tree's corrections: the dedicated all-pass against the split-and-add, sample for
        // sample, at every slope.
        for slope in [
            Slope::Six,
            Slope::Twelve,
            Slope::TwentyFour,
            Slope::ThirtySix,
            Slope::FortyEight,
        ] {
            let (mut pair, mut alone) = (Crossover::default(), AllPass::default());
            pair.design(700.0, slope, RATE);
            alone.design(700.0, slope, RATE);
            for n in 0..4_096 {
                #[allow(clippy::cast_precision_loss)]
                let x = ((n as f64) * 0.37).sin() + if n == 10 { 1.0 } else { 0.0 };
                let (a, b) = (pair.all_pass(x), alone.process(x));
                assert!((a - b).abs() < 1e-9, "{slope:?} at {n}: {a} against {b}");
            }
        }
    }

    #[test]
    fn each_slope_falls_at_its_own_rate() {
        // ⚠ An octave and three above the corner the low half has fallen by the slope's dB/oct,
        // within a decibel (the corner itself takes 6 dB, the asymptote the rest).
        for (slope, per_octave) in [
            (Slope::Twelve, 12.0),
            (Slope::TwentyFour, 24.0),
            (Slope::ThirtySix, 36.0),
            (Slope::FortyEight, 48.0),
        ] {
            let mut crossover = Crossover::default();
            crossover.design(500.0, slope, RATE);
            let mut at = |hz: f64| {
                crossover.reset();
                response_db(|x| crossover.split(x).0, hz, 1 << 14)
            };
            let fall = at(2_000.0) - at(4_000.0);
            assert!(
                (fall - per_octave).abs() < 1.5,
                "{slope:?} fell {fall:.2} dB over the octave from 2 to 4 kHz"
            );
        }
    }

    #[test]
    fn a_shelf_cascade_at_one_gain_is_that_gain_and_nulls_at_unity() {
        // ⛔ The adaptive phase's promise: every band the same is the same gain, flat; every band
        // at unity is the input, to the bit.
        let corners = [120.0, 800.0, 5_000.0];
        let mut cascade = ShelfCascade::default();
        cascade.design(&corners, Slope::TwentyFour, RATE);
        let unity = [1.0; MAX_BANDS];
        for x in [0.3, -0.7, 1.0e-6, 0.123_456_789] {
            assert_eq!(cascade.process(x, &unity).to_bits(), x.to_bits());
        }
        let half = [0.5; MAX_BANDS];
        for probe in PROBES {
            cascade.reset();
            let db = response_db(|x| cascade.process(x, &half), probe, 1 << 14);
            assert!((db + 6.0206).abs() < 0.001, "{db} dB at {probe} Hz");
        }
    }

    #[test]
    fn a_shelf_cascade_moves_one_band_and_leaves_the_rest() {
        // ⚠ The second band 12 dB down: its middle reads −12, the bands an octave and more away
        // within a decibel of where they were.
        let corners = [120.0, 800.0, 5_000.0];
        let mut cascade = ShelfCascade::default();
        cascade.design(&corners, Slope::FortyEight, RATE);
        let mut gains = [1.0; MAX_BANDS];
        gains[1] = 0.25;
        let mut at = |hz: f64| {
            cascade.reset();
            response_db(|x| cascade.process(x, &gains), hz, 1 << 16)
        };
        assert!((at(310.0) + 12.0).abs() < 1.0, "{}", at(310.0));
        for probe in [30.0, 3_000.0, 12_000.0] {
            assert!(at(probe).abs() < 1.0, "{probe} Hz moved {}", at(probe));
        }
    }

    #[test]
    fn linear_frames_sum_to_the_input_one_frame_late() {
        // ⛔⛔ TASK-625's Verify, the linear-phase half: the bands' gains add to one at every bin,
        // so their sum is the input, delayed by exactly the frame.
        let frame = 1_024;
        let corners = [150.0, 900.0, 4_000.0, 0.0, 0.0];
        let mut curves: [Vec<f64>; MAX_BANDS] = core::array::from_fn(|_| vec![0.0; frame / 2 + 1]);
        for (index, curve) in curves.iter_mut().enumerate().take(4) {
            band_curve(
                curve,
                frame,
                RATE,
                CurveShape::Split {
                    corners,
                    count: 3,
                    index,
                },
                Slope::TwentyFour,
            );
        }
        for bin in 0..=frame / 2 {
            let sum: f64 = curves[..4].iter().map(|curve| curve[bin]).sum();
            assert!((sum - 1.0).abs() < 1e-12, "bin {bin} summed to {sum}");
        }
        let input: Vec<f64> = (0..8 * frame)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / RATE;
                (core::f64::consts::TAU * 333.0 * t).sin() * 0.5 + (t * 7_123.0).sin() * 0.2
            })
            .collect();
        // ⛔ One lane, and two riding one transform (the right a different signal): each lane's
        // bands sum to that lane, a frame late.
        let mut mono = BandFrames::new(frame, 1);
        let mut pair = BandFrames::new(frame, 2);
        let mut work = FrameWork::new(frame);
        let mut out = [0.0; MAX_BANDS];
        let mut both = [[0.0; MAX_BANDS]; 2];
        let right = |n: usize| -0.5 * input[(n * 7) % input.len()];
        let (mut summed, mut left_sum, mut right_sum) = (Vec::new(), Vec::new(), Vec::new());
        for (n, sample) in input.iter().enumerate() {
            mono.process(*sample, &curves, 4, &mut work, &mut out);
            summed.push(out[..4].iter().sum::<f64>());
            pair.process_pair([*sample, right(n)], &curves, 4, &mut work, &mut both);
            left_sum.push(both[0][..4].iter().sum::<f64>());
            right_sum.push(both[1][..4].iter().sum::<f64>());
        }
        assert_eq!(mono.latency(), frame);
        for n in 2 * frame..input.len() {
            let want = input[n - frame];
            assert!(
                (summed[n] - want).abs() < 1e-9,
                "sample {n}: {} against {want}",
                summed[n]
            );
            assert!((left_sum[n] - want).abs() < 1e-9, "left {n}");
            assert!((right_sum[n] - right(n - frame)).abs() < 1e-9, "right {n}");
        }
    }
}
