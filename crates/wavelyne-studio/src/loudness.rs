//! The loudness meter (TASK-404, PRD FR-179): loudness as ITU-R BS.1770-5 and EBU Tech 3341
//! define it — momentary (400 ms), short-term (3 s) and integrated (gated) — the loudness range
//! of EBU Tech 3342, and the true peak of BS.1770's Annex 2. Live on the master
//! ([`LoudnessMeter`]) and offline for a print ([`measure`]).
//!
//! **The algorithm.** Each channel is K-weighted: a high shelf (about +4 dB above 1.5 kHz), then a
//! high-pass (about 38 Hz), both designed at any rate as libebur128 designs them — which gives the
//! standard's tabulated 48 kHz coefficients exactly, and is the core's offline `loudness` design,
//! so a lesson's measure and the live meter agree. Left's and right's squares are summed (each
//! weighted 1) over 100 ms sub-blocks; a reading is the mean square of the last 4 (momentary) or
//! 30 (short-term) sub-blocks, as LUFS = −0.691 + 10·log10(mean square). Readings move every
//! 100 ms, and count the time before the first sample as silence.
//!
//! - **Integrated:** every 400 ms block (stepping 100 ms: 75 % overlap) over the −70 LUFS absolute
//!   gate goes into a histogram of 0.01 LU bins from −70 to +30 LUFS (libebur128's approach, so a
//!   program of any length is measured with no allocation). The blocks more than 10 LU under the
//!   energy mean of those are gated out and the rest averaged, each bin at its centre's energy
//!   (within 0.005 LU of the exact mean). [`measure`] keeps every block and gates them exactly.
//! - **Range (LRA):** every short-term value (3 s, every 100 ms) over the absolute gate goes into
//!   a second histogram; those more than 20 LU under their energy mean are gated out, and the range
//!   is the 95th percentile less the 10th (the values at ranks `round((n − 1)·p)`).
//! - **True peak:** each channel 4× oversampled by a 48-tap polyphase FIR (a Hann-windowed sinc,
//!   12 taps a phase — [`TruePeak`], the limiter's detector too); the highest of the samples and of
//!   the points between them since the last reset.
//!
//! **Silence** reads [`FLOOR_DB`] (−120) for every level, as everywhere in the studio, and a range
//! of 0 LU; so does a reading not yet measurable (the integrated loudness before 400 ms, the range
//! before 3 s). A sample that is not a finite number is measured as silence.
//!
//! ⛔ [`LoudnessMeter::push`] is safe on the audio thread: the meter allocates only in `new`, and
//! changes no sound (no bypass, no latency).

use std::f64::consts::PI;

use crate::biquad::{Design, State};
use crate::util::{gain_to_db, FLOOR_DB};

/// The absolute gate, LUFS: a block at or under it is silence.
const ABSOLUTE_GATE: f64 = -70.0;
/// The integrated loudness's relative gate, LU under the energy mean of the blocks over the
/// absolute gate (BS.1770).
const RELATIVE_GATE: f64 = -10.0;
/// The loudness range's relative gate (EBU Tech 3342).
const RANGE_GATE: f64 = -20.0;
/// The loudness range's percentiles: the 95th less the 10th.
const RANGE_LOW: f64 = 0.10;
const RANGE_HIGH: f64 = 0.95;
/// 100 ms sub-blocks in a momentary window (400 ms) and in a short-term one (3 s).
const MOMENTARY: usize = 4;
const SHORT_TERM: usize = 30;
/// The histograms' bins: 0.01 LU wide, from the absolute gate up to +30 LUFS (a louder value
/// counts in the top bin).
const BIN_LU: f64 = 0.01;
const BINS: usize = 10_000;

/// The true-peak interpolator's taps a phase, and its phases (4× oversampling).
const TAPS: usize = 12;
const PHASES: usize = 4;

/// The loudness of a mean square (left's and right's summed), LUFS.
fn lufs(z: f64) -> f64 {
    -0.691 + 10.0 * z.log10()
}

/// A loudness as a reading: silence (or nothing measurable) at [`FLOOR_DB`].
fn reading(l: f64) -> f32 {
    if l > f64::from(FLOOR_DB) {
        #[allow(clippy::cast_possible_truncation)]
        let l = l as f32;
        l
    } else {
        FLOOR_DB
    }
}

/// A sample that is not a finite number, measured as silence.
#[inline]
fn finite(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

/// The K-weighting's two stages at `rate`: the shelf, then the high-pass — libebur128's analytic
/// design, re-derived at any rate (the core's offline measure designs them the same way).
fn k_weighting(rate: f64) -> [Design; 2] {
    // The shelf.
    let (g, q, f0) = (
        3.999_843_853_973_347,
        0.707_175_236_955_419_6,
        1_681.974_450_955_533,
    );
    let k = (PI * f0 / rate).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Design {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };
    // The high-pass (its numerator unnormalised, as the standard tabulates it).
    let (q, f0) = (0.500_327_037_323_877_3, 38.135_470_876_024_44);
    let k = (PI * f0 / rate).tan();
    let a0 = 1.0 + k / q + k * k;
    let high_pass = Design {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };
    [shelf, high_pass]
}

/// BS.1770-5 Annex 2's true-peak interpolator for one channel: four times oversampling by a
/// 48-tap polyphase FIR — a sinc under a Hann window, 12 taps a phase, the core's offline
/// `true_peak` filter tap for tap. [`TruePeak::push`] takes a sample and gives the highest
/// magnitude of the sample [`TruePeak::DELAY`] back and of the three points between it and the
/// next. Built once; pushing never allocates.
///
/// ⛔ **Also `True-Peak Limiter`'s detector, at its Oversample setting** (Wavelyne's TASK-411):
/// [`TruePeak::with_factor`] builds the same kernel at 1×, 2× or 8× (the points between two
/// samples a half, or an eighth apart); 4× is this meter's own, tap for tap, so a limiter set to
/// 4× or 8× sees every point the meter reads, and holds its ceiling by it.
#[derive(Clone, Debug)]
pub struct TruePeak {
    /// The taps of the phases between samples (at 4×: a quarter, a half, three quarters on).
    taps: Vec<[f64; TAPS]>,
    /// The last [`TAPS`] samples, twice over, so the window is always one contiguous slice.
    history: [f32; 2 * TAPS],
    at: usize,
}

impl Default for TruePeak {
    fn default() -> Self {
        Self::new()
    }
}

impl TruePeak {
    /// How many samples a stretch is read after its first sample goes in: half the taps.
    pub const DELAY: usize = TAPS / 2;

    /// How far either side of a between-sample point the samples it is made of reach: the
    /// span a limiter holds a gain across ([`TAPS`] − 1).
    pub const SPAN: usize = TAPS - 1;

    /// Its taps designed, from silence. ⚠ Not on the audio thread: the design reads `sin`.
    pub fn new() -> Self {
        Self::with_factor(PHASES)
    }

    /// ⛔ **The same interpolator at `factor` points a sample** (1 reads the samples alone; a
    /// factor under 1 is 1). ⚠ Allocates its taps: not on the audio thread.
    pub fn with_factor(factor: usize) -> Self {
        let factor = factor.max(1);
        #[allow(clippy::cast_precision_loss)]
        let half = TAPS as f64 / 2.0;
        let mut taps = vec![[0.0; TAPS]; factor - 1];
        for (phase, row) in taps.iter_mut().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let frac = (phase + 1) as f64 / factor as f64;
            for (k, tap) in row.iter_mut().enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let t = k as f64 - half + 1.0 - frac;
                let sinc = if t.abs() < 1e-12 {
                    1.0
                } else {
                    (PI * t).sin() / (PI * t)
                };
                let window = 0.5 + 0.5 * (PI * t / half).cos();
                *tap = sinc * window.max(0.0);
            }
        }
        Self {
            taps,
            history: [0.0; 2 * TAPS],
            at: 0,
        }
    }

    /// Forget every sample held.
    pub fn reset(&mut self) {
        self.history = [0.0; 2 * TAPS];
        self.at = 0;
    }

    /// `x` in; out, the highest magnitude of the sample [`Self::DELAY`] back and of the three
    /// points between it and the next (the samples before the first are silence).
    #[inline]
    pub fn push(&mut self, x: f32) -> f32 {
        self.history[self.at] = x;
        self.history[self.at + TAPS] = x;
        self.at = (self.at + 1) % TAPS;
        // Oldest first: the stretch's first sample is the window's `DELAY − 1`th.
        let window = &self.history[self.at..self.at + TAPS];
        let mut peak = f64::from(window[Self::DELAY - 1].abs());
        for taps in &self.taps {
            let v: f64 = taps
                .iter()
                .zip(window)
                .map(|(tap, &s)| tap * f64::from(s))
                .sum();
            peak = peak.max(v.abs());
        }
        #[allow(clippy::cast_possible_truncation)]
        let peak = peak as f32;
        peak
    }
}

/// The bin a loudness (over the absolute gate) counts in.
fn bin_of(lufs: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bin = ((lufs - ABSOLUTE_GATE) / BIN_LU) as usize;
    bin.min(BINS - 1)
}

/// A bin's centre, LUFS.
fn centre(bin: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let b = bin as f64;
    ABSOLUTE_GATE + (b + 0.5) * BIN_LU
}

/// The first bin whose centre is over `gate` (LUFS); [`BINS`] if none is.
fn first_over(gate: f64) -> usize {
    let b = ((gate - ABSOLUTE_GATE) / BIN_LU - 0.5).floor() + 1.0;
    if b <= 0.0 {
        0
    } else {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let b = b as usize;
        b.min(BINS)
    }
}

/// The rank of the `p`th percentile among `n` sorted values: `round((n − 1)·p)`.
fn rank(n: u64, p: f64) -> u64 {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let r = (n.saturating_sub(1) as f64 * p).round() as u64;
    r
}

/// Loudness values over the absolute gate, binned: the count in each bin, and the count and
/// energy sum of them all (the relative gate's mean, exactly).
#[derive(Clone, Debug)]
struct Histogram {
    counts: Vec<u32>,
    count: u64,
    energy: f64,
    /// The lowest and highest bins holding anything (a scan stays between them).
    lowest: usize,
    highest: usize,
}

impl Histogram {
    fn new() -> Self {
        Self {
            counts: vec![0; BINS],
            count: 0,
            energy: 0.0,
            lowest: BINS,
            highest: 0,
        }
    }

    fn clear(&mut self) {
        self.counts.fill(0);
        self.count = 0;
        self.energy = 0.0;
        self.lowest = BINS;
        self.highest = 0;
    }

    /// A mean square `z` in, if it is over the absolute gate.
    fn add(&mut self, z: f64) {
        let l = lufs(z);
        if l > ABSOLUTE_GATE {
            let bin = bin_of(l);
            self.counts[bin] = self.counts[bin].saturating_add(1);
            self.count += 1;
            self.energy += z;
            self.lowest = self.lowest.min(bin);
            self.highest = self.highest.max(bin);
        }
    }

    /// The relative gate `lu` under the energy mean of every value held, LUFS.
    fn gate(&self, lu: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = self.count as f64;
        lufs(self.energy / n) + lu
    }

    /// The bins from the first over `gate` to the highest holding anything.
    fn over(&self, gate: f64) -> std::ops::RangeInclusive<usize> {
        first_over(gate).max(self.lowest)..=self.highest
    }

    /// The energy mean of the values over the relative gate, LUFS (−∞ for none).
    fn integrated(&self) -> f64 {
        if self.count == 0 {
            return f64::NEG_INFINITY;
        }
        let bins = self.over(self.gate(RELATIVE_GATE));
        let step = 10f64.powf(BIN_LU / 10.0);
        let mut energy = 10f64.powf((centre(*bins.start()) + 0.691) / 10.0);
        let (mut n, mut sum) = (0u64, 0f64);
        for bin in bins {
            let c = self.counts[bin];
            if c > 0 {
                n += u64::from(c);
                sum += f64::from(c) * energy;
            }
            energy *= step;
        }
        if n == 0 {
            return f64::NEG_INFINITY;
        }
        #[allow(clippy::cast_precision_loss)]
        let n = n as f64;
        lufs(sum / n)
    }

    /// The 95th percentile less the 10th of the values over the range's relative gate, LU.
    fn range(&self) -> f64 {
        if self.count == 0 {
            return 0.0;
        }
        let bins = self.over(self.gate(RANGE_GATE));
        let n: u64 = bins.clone().map(|b| u64::from(self.counts[b])).sum();
        if n == 0 {
            return 0.0;
        }
        let (low, high) = (rank(n, RANGE_LOW), rank(n, RANGE_HIGH));
        let (mut seen, mut at_low, mut at_high) = (0u64, None, 0.0);
        for bin in bins {
            seen += u64::from(self.counts[bin]);
            if at_low.is_none() && seen > low {
                at_low = Some(centre(bin));
            }
            if seen > high {
                at_high = centre(bin);
                break;
            }
        }
        at_high - at_low.unwrap_or(at_high)
    }
}

/// A loudness meter for a stereo signal (BS.1770-5, EBU Tech 3341 and 3342): see the module's
/// documentation. `new` allocates; everything else is safe on the audio thread.
#[derive(Clone, Debug)]
pub struct LoudnessMeter {
    /// Samples in a 100 ms sub-block.
    hop: usize,
    /// The K-weighting's shelf and high-pass, and each channel's state through them.
    weighting: [Design; 2],
    filters: [[State; 2]; 2],
    /// The sub-block being filled: its energy (both channels' squares summed) and its samples.
    energy: f64,
    filled: usize,
    /// The last 30 sub-blocks' energies, the newest at `newest`.
    recent: [f64; SHORT_TERM],
    newest: usize,
    /// Sub-blocks completed since the reset.
    subs: u64,
    /// The momentary and short-term mean squares at the last sub-block.
    momentary: f64,
    short_term: f64,
    /// The 400 ms blocks (integrated) and the short-term values (range), binned.
    blocks: Histogram,
    shorts: Histogram,
    integrated: f32,
    range: f32,
    peaks: [TruePeak; 2],
    /// Linear, since the reset.
    true_peak: f32,
    sample_peak: f32,
}

impl LoudnessMeter {
    /// A meter at `sample_rate`. ⚠ Allocates (its two histograms): never on the audio thread.
    pub fn new(sample_rate: f32) -> Self {
        let rate = f64::from(sample_rate.max(1.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let hop = ((0.1 * rate).round() as usize).max(1);
        Self {
            hop,
            weighting: k_weighting(rate),
            filters: [[State::default(); 2]; 2],
            energy: 0.0,
            filled: 0,
            recent: [0.0; SHORT_TERM],
            newest: 0,
            subs: 0,
            momentary: 0.0,
            short_term: 0.0,
            blocks: Histogram::new(),
            shorts: Histogram::new(),
            integrated: FLOOR_DB,
            range: 0.0,
            peaks: [TruePeak::new(), TruePeak::new()],
            true_peak: 0.0,
            sample_peak: 0.0,
        }
    }

    /// Forget everything measured: a new measurement starts. Never allocates.
    pub fn reset(&mut self) {
        self.filters = [[State::default(); 2]; 2];
        self.energy = 0.0;
        self.filled = 0;
        self.recent = [0.0; SHORT_TERM];
        self.newest = 0;
        self.subs = 0;
        self.momentary = 0.0;
        self.short_term = 0.0;
        self.blocks.clear();
        self.shorts.clear();
        self.integrated = FLOOR_DB;
        self.range = 0.0;
        for p in &mut self.peaks {
            p.reset();
        }
        self.true_peak = 0.0;
        self.sample_peak = 0.0;
    }

    /// **Audio thread.** A stretch of the signal in, any length (the shorter channel's). Never
    /// allocates; the integrated loudness and the range are brought up to date every 100 ms.
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        for (&l, &r) in left.iter().zip(right) {
            let (l, r) = (finite(l), finite(r));
            self.sample_peak = self.sample_peak.max(l.abs()).max(r.abs());
            let peak = self.peaks[0].push(l).max(self.peaks[1].push(r));
            self.true_peak = self.true_peak.max(peak);
            let (wl, wr) = (self.weigh(0, l), self.weigh(1, r));
            self.energy += wl * wl + wr * wr;
            self.filled += 1;
            if self.filled == self.hop {
                self.close_sub_block();
            }
        }
    }

    /// One sample of `channel` through the K-weighting.
    #[inline]
    fn weigh(&mut self, channel: usize, x: f32) -> f64 {
        let [shelf, high_pass] = &self.weighting;
        let [first, second] = &mut self.filters[channel];
        f64::from(second.run(high_pass, first.run(shelf, x)))
    }

    /// A 100 ms sub-block complete: the readings moved on.
    fn close_sub_block(&mut self) {
        self.newest = (self.newest + 1) % SHORT_TERM;
        self.recent[self.newest] = self.energy;
        self.energy = 0.0;
        self.filled = 0;
        self.subs += 1;
        #[allow(clippy::cast_precision_loss)]
        let hop = self.hop as f64;
        let last = |n: usize| -> f64 {
            (0..n)
                .map(|i| self.recent[(self.newest + SHORT_TERM - i) % SHORT_TERM])
                .sum()
        };
        #[allow(clippy::cast_precision_loss)]
        let (momentary, short_term) = (
            last(MOMENTARY) / (MOMENTARY as f64 * hop),
            last(SHORT_TERM) / (SHORT_TERM as f64 * hop),
        );
        self.momentary = momentary;
        self.short_term = short_term;
        if self.subs >= MOMENTARY as u64 {
            self.blocks.add(momentary);
            self.integrated = reading(self.blocks.integrated());
        }
        if self.subs >= SHORT_TERM as u64 {
            self.shorts.add(short_term);
            #[allow(clippy::cast_possible_truncation)]
            let range = self.shorts.range() as f32;
            self.range = range;
        }
    }

    /// The interpolators' last stretches read, as if silence followed (a print's end).
    fn flush_peaks(&mut self) {
        for _ in 0..TruePeak::DELAY {
            let peak = self.peaks[0].push(0.0).max(self.peaks[1].push(0.0));
            self.true_peak = self.true_peak.max(peak);
        }
    }

    /// The loudness of the last 400 ms, LUFS.
    pub fn momentary(&self) -> f32 {
        reading(lufs(self.momentary))
    }

    /// The loudness of the last 3 s, LUFS.
    pub fn short_term(&self) -> f32 {
        reading(lufs(self.short_term))
    }

    /// The gated loudness since the reset, LUFS.
    pub fn integrated(&self) -> f32 {
        self.integrated
    }

    /// The loudness range since the reset, LU (EBU Tech 3342).
    pub fn range(&self) -> f32 {
        self.range
    }

    /// The highest true peak of either channel since the reset, dBTP.
    pub fn true_peak_db(&self) -> f32 {
        gain_to_db(self.true_peak)
    }

    /// The highest sample of either channel since the reset, dBFS.
    pub fn sample_peak_db(&self) -> f32 {
        gain_to_db(self.sample_peak)
    }
}

/// A print's loudness, measured offline by [`measure`]: what the master's card reports.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "model",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "model", serde(rename_all = "camelCase", default))]
#[cfg_attr(feature = "model", ts(export_to = "ipc-types.ts"))]
pub struct LoudnessReport {
    /// The gated loudness of the whole, LUFS.
    pub integrated: f32,
    /// The loudness range, LU.
    pub range: f32,
    /// The highest true peak, dBTP.
    pub true_peak_db: f32,
    /// The highest sample, dBFS.
    pub sample_peak_db: f32,
    /// The loudest 400 ms, LUFS.
    pub momentary_max: f32,
    /// The loudest 3 s, LUFS.
    pub short_term_max: f32,
}

impl Default for LoudnessReport {
    /// Silence's report.
    fn default() -> Self {
        Self {
            integrated: FLOOR_DB,
            range: 0.0,
            true_peak_db: FLOOR_DB,
            sample_peak_db: FLOOR_DB,
            momentary_max: FLOOR_DB,
            short_term_max: FLOOR_DB,
        }
    }
}

/// The energy mean of the mean squares in `values` over `gate` (LUFS) and the absolute gate; `None`
/// if none is.
fn mean_over(values: &[f64], gate: f64) -> Option<f64> {
    let gate = gate.max(ABSOLUTE_GATE);
    let (n, sum) = values
        .iter()
        .filter(|&&z| lufs(z) > gate)
        .fold((0u32, 0f64), |(n, sum), &z| (n + 1, sum + z));
    (n > 0).then(|| sum / f64::from(n))
}

/// The integrated loudness of every 400 ms block's mean square, gated exactly, LUFS (−∞ for none).
fn gated_exactly(blocks: &[f64]) -> f64 {
    mean_over(blocks, ABSOLUTE_GATE)
        .and_then(|all| mean_over(blocks, lufs(all) + RELATIVE_GATE))
        .map_or(f64::NEG_INFINITY, lufs)
}

/// The loudness range of every short-term mean square, exactly, LU.
fn range_exactly(shorts: &[f64]) -> f64 {
    let Some(all) = mean_over(shorts, ABSOLUTE_GATE) else {
        return 0.0;
    };
    let gate = (lufs(all) + RANGE_GATE).max(ABSOLUTE_GATE);
    let mut values: Vec<f64> = shorts
        .iter()
        .map(|&z| lufs(z))
        .filter(|&l| l > gate)
        .collect();
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len() as u64;
    #[allow(clippy::cast_possible_truncation)]
    let (low, high) = (rank(n, RANGE_LOW) as usize, rank(n, RANGE_HIGH) as usize);
    values[high] - values[low]
}

/// **Offline** (allocates): a whole print's loudness — the stream meter run over it, with every
/// block and short-term value kept so the integrated loudness and the range are gated exactly,
/// and the true peak read to the last sample (as if silence followed). [`PrintMeter`] over the
/// whole buffer at once.
pub fn measure(left: &[f32], right: &[f32], sample_rate: f32) -> LoudnessReport {
    let mut print = PrintMeter::new(sample_rate);
    print.push(left, right);
    print.finish()
}

/// **Offline, streamed** (Wavelyne's Phase M6, TASK-417/419/422): a print's loudness measured as
/// it is written, in pieces of any length, so a master of any length is measured without being
/// held. [`measure`] is this over one whole buffer, so the two are one implementation: the same
/// stream meter, every 400 ms block and every short-term value kept (ten a second — a 20-minute
/// print keeps 24 000 numbers, never its samples) so the integrated loudness and the range are
/// gated exactly. ⚠ Grows as it goes: never on the audio thread.
#[derive(Clone, Debug)]
pub struct PrintMeter {
    meter: LoudnessMeter,
    blocks: Vec<f64>,
    shorts: Vec<f64>,
    momentary_max: f64,
    short_term_max: f64,
}

impl PrintMeter {
    /// A print at `sample_rate`, from its first sample.
    pub fn new(sample_rate: f32) -> Self {
        Self {
            meter: LoudnessMeter::new(sample_rate),
            blocks: Vec::new(),
            shorts: Vec::new(),
            momentary_max: 0.0,
            short_term_max: 0.0,
        }
    }

    /// The next stretch of the print, any length (the shorter channel's). A stretch that ends
    /// inside a 100 ms sub-block is carried into the next push, so the readings are the same
    /// however the print is cut.
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        let len = left.len().min(right.len());
        let mut at = 0;
        while at < len {
            let room = self.meter.hop - self.meter.filled;
            let end = (at + room).min(len);
            self.meter.push(&left[at..end], &right[at..end]);
            at = end;
            // A whole sub-block closed: the meter's readings moved on.
            if self.meter.filled == 0 {
                self.closed();
            }
        }
    }

    /// One sub-block closed: its momentary and short-term values kept.
    fn closed(&mut self) {
        let meter = &self.meter;
        self.momentary_max = self.momentary_max.max(meter.momentary);
        self.short_term_max = self.short_term_max.max(meter.short_term);
        if meter.subs >= MOMENTARY as u64 {
            self.blocks.push(meter.momentary);
        }
        if meter.subs >= SHORT_TERM as u64 {
            self.shorts.push(meter.short_term);
        }
    }

    /// How many 100 ms sub-blocks have closed: the print's length in tenths of a second.
    pub fn sub_blocks(&self) -> u64 {
        self.meter.subs
    }

    /// The loudness of the last 3 s pushed, LUFS — the line a staircase is drawn from.
    pub fn short_term(&self) -> f32 {
        self.meter.short_term()
    }

    /// The print measured so far, as if it ended here (and silence followed).
    pub fn report(&self) -> LoudnessReport {
        self.clone().finish()
    }

    /// The whole print's report: the true peak read to the last sample, then the integrated
    /// loudness and the range gated exactly.
    pub fn finish(mut self) -> LoudnessReport {
        self.meter.flush_peaks();
        #[allow(clippy::cast_possible_truncation)]
        let range = range_exactly(&self.shorts) as f32;
        LoudnessReport {
            integrated: reading(gated_exactly(&self.blocks)),
            range,
            true_peak_db: self.meter.true_peak_db(),
            sample_peak_db: self.meter.sample_peak_db(),
            momentary_max: reading(lufs(self.momentary_max)),
            short_term_max: reading(lufs(self.short_term_max)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: [u32; 2] = [44_100, 48_000];

    /// A stereo channel's 1 kHz sine in segments of (peak dBFS, seconds), its phase continuous.
    fn sines(rate: u32, segments: &[(f64, f64)]) -> Vec<f32> {
        let mut out = Vec::new();
        for &(db, seconds) in segments {
            let amp = 10f64.powf(db / 20.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let n = (seconds * f64::from(rate)).round() as usize;
            let start = out.len();
            out.extend((start..start + n).map(|i| {
                #[allow(clippy::cast_precision_loss)]
                let t = i as f64 / f64::from(rate);
                #[allow(clippy::cast_possible_truncation)]
                let x = (amp * (2.0 * PI * 1000.0 * t).sin()) as f32;
                x
            }));
        }
        out
    }

    /// A full-scale sine at `hz`, starting at `phase`, its first and last 10 ms faded (a raised
    /// cosine) so no edge rings past its steady peak.
    fn faded(rate: u32, hz: f64, phase: f64, seconds: f64) -> Vec<f32> {
        let r = f64::from(rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (n, fade) = ((seconds * r) as usize, (0.01 * r) as usize);
        (0..n)
            .map(|i| {
                let edge = i.min(n - 1 - i);
                #[allow(clippy::cast_precision_loss)]
                let g = if edge < fade {
                    0.5 - 0.5 * (PI * edge as f64 / fade as f64).cos()
                } else {
                    1.0
                };
                #[allow(clippy::cast_precision_loss)]
                let x = g * (2.0 * PI * hz * i as f64 / r + phase).sin();
                #[allow(clippy::cast_possible_truncation)]
                let x = x as f32;
                x
            })
            .collect()
    }

    fn metered(rate: u32, s: &[f32]) -> LoudnessMeter {
        #[allow(clippy::cast_precision_loss)]
        let mut m = LoudnessMeter::new(rate as f32);
        for chunk in s.chunks(1_000) {
            m.push(chunk, chunk);
        }
        m
    }

    #[test]
    fn the_k_weighting_is_the_standards_at_48_khz() {
        // BS.1770's tabulated coefficients.
        let [shelf, high_pass] = k_weighting(48_000.0);
        let want = [
            (shelf.b0, 1.535_124_859_586_97),
            (shelf.b1, -2.691_696_189_406_38),
            (shelf.b2, 1.198_392_810_852_85),
            (shelf.a1, -1.690_659_293_182_41),
            (shelf.a2, 0.732_480_774_215_85),
            (high_pass.b0, 1.0),
            (high_pass.b1, -2.0),
            (high_pass.b2, 1.0),
            (high_pass.a1, -1.990_047_454_833_98),
            (high_pass.a2, 0.990_072_250_366_21),
        ];
        for (got, want) in want {
            assert!((got - want).abs() < 1e-12, "{got} against {want}");
        }
    }

    #[test]
    fn tech_3341_cases_1_and_2_steady_sines_read_their_level() {
        for rate in RATES {
            for db in [-23.0, -33.0] {
                let m = metered(rate, &sines(rate, &[(db, 20.0)]));
                #[allow(clippy::cast_possible_truncation)]
                let want = db as f32;
                for (name, got) in [
                    ("momentary", m.momentary()),
                    ("short-term", m.short_term()),
                    ("integrated", m.integrated()),
                ] {
                    assert!(
                        (got - want).abs() < 0.1,
                        "{rate} Hz, {db} dBFS: {name} {got}"
                    );
                }
            }
        }
    }

    #[test]
    fn tech_3341_cases_3_to_5_gate_the_quiet_parts() {
        let cases: [&[(f64, f64)]; 3] = [
            &[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)],
            &[
                (-72.0, 10.0),
                (-36.0, 10.0),
                (-23.0, 60.0),
                (-36.0, 10.0),
                (-72.0, 10.0),
            ],
            &[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)],
        ];
        for rate in RATES {
            for (i, case) in cases.iter().enumerate() {
                let i = i + 3;
                let s = sines(rate, case);
                let live = metered(rate, &s).integrated();
                assert!((live + 23.0).abs() < 0.1, "{rate} Hz, case {i}: {live}");
                #[allow(clippy::cast_precision_loss)]
                let offline = measure(&s, &s, rate as f32).integrated;
                assert!(
                    (offline + 23.0).abs() < 0.1,
                    "{rate} Hz, case {i}: {offline}"
                );
            }
        }
    }

    #[test]
    fn tech_3342_the_loudness_range_of_level_steps() {
        let cases: [(&[(f64, f64)], f32); 4] = [
            (&[(-20.0, 20.0), (-30.0, 20.0)], 10.0),
            (&[(-20.0, 20.0), (-15.0, 20.0)], 5.0),
            (&[(-40.0, 20.0), (-20.0, 20.0)], 20.0),
            (
                &[
                    (-50.0, 20.0),
                    (-35.0, 20.0),
                    (-20.0, 20.0),
                    (-35.0, 20.0),
                    (-50.0, 20.0),
                ],
                15.0,
            ),
        ];
        for rate in RATES {
            for (i, (case, want)) in cases.iter().enumerate() {
                let s = sines(rate, case);
                let live = metered(rate, &s).range();
                assert!(
                    (live - want).abs() < 1.0,
                    "{rate} Hz, case {}: {live}",
                    i + 1
                );
                #[allow(clippy::cast_precision_loss)]
                let offline = measure(&s, &s, rate as f32).range;
                assert!(
                    (offline - want).abs() < 1.0,
                    "{rate} Hz, case {}: {offline}",
                    i + 1
                );
            }
        }
    }

    #[test]
    fn the_true_peak_finds_what_falls_between_samples() {
        for rate in RATES {
            // A full-scale 1 kHz sine: its true peak is its sample peak, 0 dB.
            let s = faded(rate, 1000.0, 0.0, 0.5);
            let m = metered(rate, &s);
            assert!(
                m.sample_peak_db().abs() < 0.05,
                "{rate}: {}",
                m.sample_peak_db()
            );
            assert!(m.true_peak_db().abs() < 0.3, "{rate}: {}", m.true_peak_db());
            // A quarter-rate sine sampled 45° off its crest: every sample at 0.707, the wave at 1.
            let s = faded(rate, f64::from(rate) / 4.0, PI / 4.0, 0.5);
            let m = metered(rate, &s);
            let (sample, tp) = (m.sample_peak_db(), m.true_peak_db());
            assert!((sample + 3.01).abs() < 0.05, "{rate}: {sample}");
            assert!(tp.abs() < 0.5, "{rate}: {tp}");
            assert!(tp > sample + 2.5, "{rate}: {tp} over {sample}");
        }
    }

    #[test]
    fn measure_agrees_with_the_streaming_meter() {
        let cases: [&[(f64, f64)]; 2] = [
            &[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)],
            &[(-50.0, 7.0), (-35.0, 9.0), (-20.0, 6.0), (-31.0, 5.0)],
        ];
        for rate in RATES {
            for case in cases {
                let s = sines(rate, case);
                let live = metered(rate, &s);
                #[allow(clippy::cast_precision_loss)]
                let offline = measure(&s, &s, rate as f32);
                let integrated = (offline.integrated - live.integrated()).abs();
                let range = (offline.range - live.range()).abs();
                assert!(
                    integrated < 0.05,
                    "{rate} Hz: integrated off by {integrated}"
                );
                assert!(range < 0.05, "{rate} Hz: range off by {range}");
                assert_eq!(offline.sample_peak_db, live.sample_peak_db());
                assert!(offline.true_peak_db >= live.true_peak_db());
                assert!(offline.momentary_max >= live.momentary());
                assert!(offline.short_term_max >= live.short_term());
            }
        }
    }

    #[test]
    fn silence_reads_the_floor() {
        let silence = vec![0.0; 96_000];
        let m = metered(48_000, &silence);
        assert_eq!(m.momentary(), FLOOR_DB);
        assert_eq!(m.short_term(), FLOOR_DB);
        assert_eq!(m.integrated(), FLOOR_DB);
        assert_eq!(m.range(), 0.0);
        assert_eq!(m.true_peak_db(), FLOOR_DB);
        assert_eq!(m.sample_peak_db(), FLOOR_DB);
        assert_eq!(measure(&[], &[], 48_000.0), LoudnessReport::default());
        assert_eq!(
            measure(&silence, &silence, 48_000.0),
            LoudnessReport::default()
        );
    }

    #[test]
    fn any_block_lengths_give_the_same_readings_and_a_reset_forgets() {
        let mut rng = crate::util::Rng::new(7);
        let s: Vec<f32> = (0..200_000).map(|_| 0.3 * rng.next_bipolar()).collect();
        let readings = |m: &LoudnessMeter| {
            [
                m.momentary(),
                m.short_term(),
                m.integrated(),
                m.range(),
                m.true_peak_db(),
                m.sample_peak_db(),
            ]
        };
        let whole = metered(48_000, &s);
        let mut m = LoudnessMeter::new(48_000.0);
        let mut at = 0;
        for len in [1, 7, 480, 4_799, 4_800, 33_333].iter().cycle() {
            let end = (at + len).min(s.len());
            m.push(&s[at..end], &s[at..end]);
            m.push(&[], &[]);
            at = end;
            if at == s.len() {
                break;
            }
        }
        assert_eq!(readings(&m), readings(&whole));
        m.reset();
        assert_eq!(readings(&m), readings(&LoudnessMeter::new(48_000.0)));
        m.push(&[f32::NAN, f32::INFINITY], &[0.0, f32::NEG_INFINITY]);
        assert_eq!(m.sample_peak_db(), FLOOR_DB);
    }

    /// ⛔ Wavelyne's Phase M6 (TASK-422): a print streamed in pieces of any length — the way a
    /// master is measured as it is written — reads exactly what [`measure`] reads over the whole
    /// buffer, to the bit, including a last piece that ends inside a sub-block.
    #[test]
    fn a_print_streamed_in_any_pieces_reads_what_the_whole_buffer_reads() {
        let mut rng = crate::util::Rng::new(11);
        let left: Vec<f32> = (0..250_003).map(|_| 0.4 * rng.next_bipolar()).collect();
        let right: Vec<f32> = (0..250_003).map(|_| 0.2 * rng.next_bipolar()).collect();
        let whole = measure(&left, &right, 48_000.0);
        let mut print = PrintMeter::new(48_000.0);
        let mut at = 0;
        for len in [1, 4_799, 4_800, 4_801, 13, 70_000].iter().cycle() {
            let end = (at + len).min(left.len());
            print.push(&left[at..end], &right[at..end]);
            at = end;
            if at == left.len() {
                break;
            }
        }
        assert_eq!(
            print.sub_blocks(),
            52,
            "250 003 samples are 52 whole 100 ms sub-blocks"
        );
        assert_eq!(
            print.report(),
            whole,
            "a report taken midway is the print so far"
        );
        assert_eq!(print.finish(), whole);
    }
}
