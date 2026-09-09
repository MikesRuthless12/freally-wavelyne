//! ⛔⛔ **TRUE PEAK AND LOUDNESS RANGE** — TASK-124, FR-035, § F-17.
//!
//! ▶ **What was already here and what was not.** `crate::level::LoudnessMeter`
//! has carried BS.1770-4 K-weighting, 100 ms block integration and both gates
//! since Phase 7. What it never had — and what `level.rs`'s own header has been
//! *claiming* since then — is **true peak**. This module is where that claim
//! becomes true, and it adds the loudness range beside it.
//!
//! # ⛔ True peak is not sample peak, and the difference is the point
//!
//! A converter reconstructs a continuous waveform through the sample points, and
//! that waveform can go **above** the highest sample. A limiter set by sample
//! peak therefore clips on playback while the meter reads −0.1 dBFS. ⛔ ITU-R
//! BS.1770-4 says measure it at **4× at 48 kHz or above**, which is what this
//! does — reusing [`crate::oversample::Oversampler`] rather than writing a
//! sixteenth half-band filter, for the reason that module's own header gives.
//!
//! # ⚠ What the gates here can and cannot claim
//!
//! ⛔⛔ **They do NOT compare against a reference meter, and § F-17's wording has
//! to be corrected rather than satisfied.** The spec says *"verified against a
//! reference meter within 0.1 LU on the EBU test set"*. There is **no second
//! meter in this tree** and the EBU Tech 3341 material is a set of WAV files that
//! cannot be committed. What ships is the **synthesisable subset**: the cases
//! whose signals can be generated in code and whose expected values the standard
//! states outright — the −23 and −33 LUFS sine cases, the absolute and relative
//! gating cases, and a true-peak case built from a tone whose inter-sample peaks
//! provably exceed its sample peaks.
//!
//! ⛔ **The multichannel cases are not answerable at all.** EBU 3341's
//! five-channel weighting case needs the +1.5 dB surround weighting, and
//! `level.rs` is hard stereo — `LOUDNESS_CHANNELS` is 2 and `CHANNEL_WEIGHTS` is
//! `[1.0, 1.0]`. The code cannot answer it and no gate here pretends to.

use crate::level::SILENCE_DB;
use crate::oversample::Oversampler;

/// ⚠ BS.1770-4: 4× is the minimum for a 48 kHz signal, and the standard's own
/// worked example uses it.
pub const TRUE_PEAK_FACTOR: usize = 4;

/// ⛔ **Inter-sample peak, in dBTP.**
///
/// ⚠ **"dBTP", not "dBFS", and the unit is the honest part.** A sample peak of
/// −0.1 dBFS and a true peak of +0.6 dBTP are the same signal; a meter that
/// reported the first and called it headroom is the meter this exists to
/// replace.
pub struct TruePeak {
    oversampler: Oversampler,
    scratch: Vec<f64>,
    peak: f64,
}

impl TruePeak {
    /// Builds a true-peak detector. ⛔ **Allocates — call once.**
    #[must_use]
    pub fn new(max_block: usize) -> Self {
        Self {
            oversampler: Oversampler::new(TRUE_PEAK_FACTOR, max_block),
            scratch: Vec::with_capacity(max_block),
            peak: 0.0,
        }
    }

    /// Forgets everything measured so far.
    pub fn reset(&mut self) {
        self.oversampler.reset();
        self.peak = 0.0;
    }

    /// ⛔ **Measures one block.**
    ///
    /// ⚠ **The oversampler's output is what is scanned, and its downsampled
    /// result is thrown away.** `Oversampler::run` upsamples, hands the kernel
    /// the 4× buffer and filters back down; only the middle step matters here, so
    /// the kernel takes the maximum and the block that comes back is discarded.
    /// ▶ Reusing the shared oversampler rather than writing another half-band
    /// filter is the rule `oversample.rs`'s header sets out: fifteen independent
    /// filters would be fifteen different stopbands.
    pub fn push(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        self.scratch.clear();
        self.scratch.extend(samples.iter().map(|&s| f64::from(s)));
        let mut found = self.peak;
        // ⚠ A block longer than the detector was built for is refused by `run`,
        // and refusing is right — silently measuring part of it would report a
        // peak that is only sometimes the peak.
        if self
            .oversampler
            .run(&mut self.scratch, |upsampled| {
                for value in upsampled.iter() {
                    let magnitude = value.abs();
                    if magnitude > found {
                        found = magnitude;
                    }
                }
            })
            .is_ok()
        {
            self.peak = found;
        }
    }

    /// The highest inter-sample magnitude seen, as a linear amplitude.
    #[must_use]
    pub const fn peak_amplitude(&self) -> f64 {
        self.peak
    }

    /// ⛔ **The reading, in dBTP.** [`SILENCE_DB`] when nothing has been measured.
    #[must_use]
    pub fn peak_dbtp(&self) -> f64 {
        crate::level::to_db(self.peak)
    }
}

/// ⛔ **Loudness range (LRA), in LU** — EBU Tech 3342.
///
/// ▶ **The spread of a programme's loudness, not its level.** A master with an
/// LRA of 3 LU is squashed flat; one at 15 LU has real dynamics. It is the
/// difference between the **10th and 95th percentiles** of the short-term
/// (3-second) loudness distribution, after two gates.
///
/// ⚠ **Its gates are NOT the integrated measurement's gates**, which is the part
/// that is easy to get wrong: the absolute gate is the same −70 LUFS, but the
/// relative gate is **−20 LU** below the ungated mean, not −10 LU.
pub struct LoudnessRange {
    /// Short-term readings, one per 100 ms, in LUFS.
    short_term_lufs: Vec<f64>,
}

impl Default for LoudnessRange {
    fn default() -> Self {
        Self::new()
    }
}

impl LoudnessRange {
    /// Builds an empty range.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            short_term_lufs: Vec::new(),
        }
    }

    /// Forgets every reading.
    pub fn reset(&mut self) {
        self.short_term_lufs.clear();
    }

    /// ⛔ **Records one short-term reading.** The caller takes these from
    /// `LoudnessMeter::window_lufs(30)`, once per completed 100 ms block.
    pub fn push_short_term(&mut self, lufs: f64) {
        if lufs.is_finite() {
            self.short_term_lufs.push(lufs);
        }
    }

    /// How many readings have been taken.
    #[must_use]
    pub fn len(&self) -> usize {
        self.short_term_lufs.len()
    }

    /// Whether nothing has been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.short_term_lufs.is_empty()
    }

    /// ⛔ **The range, in LU.** `0.0` before there is anything to spread.
    #[must_use]
    pub fn lra(&self) -> f64 {
        // ⛔ The absolute gate, −70 LUFS, same as the integrated measurement.
        let mut kept: Vec<f64> = self
            .short_term_lufs
            .iter()
            .copied()
            .filter(|lufs| *lufs > -70.0)
            .collect();
        if kept.is_empty() {
            return 0.0;
        }
        // ⛔⛔ **−20 LU, NOT −10.** EBU Tech 3342's relative gate is twice as
        // generous as BS.1770's integrated gate, because a range measurement that
        // threw away the quiet tenth would report every programme as flatter than
        // it is. Using −10 here is the classic error and it always reads low.
        let mean = mean_lufs_of(&kept);
        let threshold = mean - 20.0;
        kept.retain(|lufs| *lufs > threshold);
        if kept.len() < 2 {
            return 0.0;
        }
        kept.sort_by(f64::total_cmp);
        let low = percentile(&kept, 0.10);
        let high = percentile(&kept, 0.95);
        (high - low).max(0.0)
    }
}

/// ⚠ The mean of several LUFS readings is taken in the POWER domain, not by
/// averaging decibels — the same rule the band reduction follows.
fn mean_lufs_of(values: &[f64]) -> f64 {
    if values.is_empty() {
        return SILENCE_DB;
    }
    let sum: f64 = values.iter().map(|lufs| 10.0_f64.powf(lufs / 10.0)).sum();
    #[allow(clippy::cast_precision_loss)]
    let mean = sum / values.len() as f64;
    if mean <= 0.0 {
        SILENCE_DB
    } else {
        10.0 * mean.log10()
    }
}

/// ⚠ Linear interpolation between the two nearest ranks, on an ALREADY SORTED
/// slice. EBU 3342 does not mandate an interpolation rule, and stating which one
/// is used beats leaving a reader to infer it from a rounding difference.
fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return SILENCE_DB;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    #[allow(clippy::cast_precision_loss)]
    let position = fraction * (sorted.len() - 1) as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lower = position.floor() as usize;
    let upper = (lower + 1).min(sorted.len() - 1);
    let weight = position - position.floor();
    sorted[lower] + (sorted[upper] - sorted[lower]) * weight
}
