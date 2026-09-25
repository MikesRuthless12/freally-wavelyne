//! ⛔ **Decibels, true peak and loudness, in one place** — because a meter that
//! flatters is worse than no meter, and two meters that disagree about the same
//! signal are worse than either.
//!
//! ▶ **Honest loudness is already a Wavelyne identity feature.** This module is
//! where it is actually built: BS.1770-4 K-weighting and gated integration.
//! A device's panel says which standard its number is from.
//!
//! ⚠ **TRUE PEAK LIVES IN [`crate::analysis::loudness`], AND THIS SENTENCE IS A
//! CORRECTION.** From Phase 7 until TASK-124 this header claimed *"a true-peak
//! estimate that oversamples rather than reading the sample values and hoping"*
//! and **no such code existed here** — the claim was written before the work and
//! outlived the intention. ⛔ It is the second doc comment in this tree found to
//! be describing behaviour the file did not have, and both were found by reading
//! them against the code rather than by any gate. `analysis::loudness::TruePeak`
//! is where the oversampling actually happens, over the shared
//! [`crate::oversample::Oversampler`].
//!
//! ⚠ **The reference is stated, always.** `0 dBFS` here is a full-scale sine at
//! amplitude 1.0, and `-20 dBFS` is the amplitude `0.1`. An analyser that draws
//! a dB grid without saying what its zero is has drawn a lie with gridlines on
//! it, and § 3.5 of the device standard says so.

use crate::filter::Biquad;

/// The floor every decibel conversion in this crate returns instead of `-inf`.
///
/// ⚠ **A number, not an infinity.** A curve renderer handed `-inf` draws
/// nothing from there to the edge of the panel; a meter handed `-inf` fails a
/// contrast check on the text it cannot format. −200 dB is forty decibels below
/// anything a 24-bit converter can represent, so it is silence for every
/// purpose except arithmetic.
pub const SILENCE_DB: f64 = -200.0;

/// Amplitude to decibels.
#[must_use]
pub fn to_db(amplitude: f64) -> f64 {
    let magnitude = amplitude.abs();
    if magnitude <= 1e-10 {
        SILENCE_DB
    } else {
        20.0 * magnitude.log10()
    }
}

/// Decibels to amplitude.
#[must_use]
pub fn from_db(db: f64) -> f64 {
    if db <= SILENCE_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

/// Power to decibels. ⚠ Ten, not twenty — the single most common slip in
/// metering code, and it is a factor-of-two error in every reading.
#[must_use]
pub fn power_to_db(power: f64) -> f64 {
    if power <= 1e-20 {
        SILENCE_DB
    } else {
        10.0 * power.log10()
    }
}

/// The pre-filter's centre frequency, from the standard.
const SHELF_HZ: f64 = 1_681.974_450_955_533;
/// The pre-filter's gain, in decibels, from the standard.
const SHELF_GAIN_DB: f64 = 3.999_843_853_973_347;
/// The pre-filter's Q, from the standard.
const SHELF_Q: f64 = 0.707_175_236_955_419_6;
/// The RLB high-pass corner, from the standard.
const RLB_HZ: f64 = 38.135_470_876_024_44;
/// The RLB high-pass Q, from the standard.
const RLB_Q: f64 = 0.500_327_037_323_877_3;

/// ⛔ **BS.1770-4 K-weighting** — a high-shelf and a high-pass, in that order.
///
/// ⚠ **The panel says "LUFS (BS.1770-4)" and this is why it may.** The two
/// stages are the standard's own, built from the standard's own prototype
/// parameters at the **running** sample rate rather than at the 48 kHz its
/// coefficient table is printed for. A meter that only tells the truth at one
/// sample rate is the failure this design avoids, and a 96 kHz session is
/// ordinary.
///
/// ⛔ **A biquad rather than an [`crate::filter::Svf`], and this is the one
/// exception.** The standard defines the filter by its difference equation, so
/// matching it means running that equation. See [`Biquad`]'s own note.
///
/// ▶ **Why the reading comes out right.** The K-weighting has about +0.69 dB of
/// gain at 1 kHz, and the `−0.691` in the loudness formula is exactly that
/// number: the two cancel, so a 1 kHz sine at −23 dBFS in both channels reads
/// −23 LUFS. ⚠ That is not a coincidence to be tidied away — it is the
/// standard's calibration, and moving either number breaks it.
#[derive(Clone, Copy, Debug, Default)]
pub struct KWeighting {
    /// Stage 1: the +4 dB high shelf at 1682 Hz that models the head.
    shelf: Biquad,
    /// Stage 2: the 38 Hz high-pass (RLB).
    high_pass: Biquad,
}

impl KWeighting {
    /// A weighting filter for `sample_rate`.
    #[must_use]
    pub fn new(sample_rate: f64) -> Self {
        // The standard's shelf, as a bilinear-transformed prototype.
        let k = (core::f64::consts::PI * SHELF_HZ / sample_rate).tan();
        let vh = 10.0_f64.powf(SHELF_GAIN_DB / 20.0);
        // ⚠ The exponent is the standard's own, and it is not 0.5. It places
        // the shelf's mid-band gain where the reference response has it.
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = k.mul_add(k, 1.0) + k / SHELF_Q;
        let shelf = Biquad::new(
            [
                (k.mul_add(k, vh) + vb * k / SHELF_Q) / a0,
                2.0 * k.mul_add(k, -vh) / a0,
                (k.mul_add(k, vh) - vb * k / SHELF_Q) / a0,
            ],
            [
                2.0 * k.mul_add(k, -1.0) / a0,
                (k.mul_add(k, 1.0) - k / SHELF_Q) / a0,
            ],
        );

        let k = (core::f64::consts::PI * RLB_HZ / sample_rate).tan();
        let a0 = k.mul_add(k, 1.0) + k / RLB_Q;
        let high_pass = Biquad::new(
            [1.0, -2.0, 1.0],
            [
                2.0 * k.mul_add(k, -1.0) / a0,
                (k.mul_add(k, 1.0) - k / RLB_Q) / a0,
            ],
        );

        Self { shelf, high_pass }
    }

    /// Empty both stages.
    pub fn reset(&mut self) {
        self.shelf.reset();
        self.high_pass.reset();
    }

    /// One sample through.
    pub fn process(&mut self, input: f64) -> f64 {
        self.high_pass.process(self.shelf.process(input))
    }
}

/// How many channels a loudness meter will weight.
///
/// ⚠ Stereo is what Wavelyne's mixer produces. Surround is a later phase and this
/// constant is where it will be widened, rather than an assumption spread
/// through the arithmetic.
pub const LOUDNESS_CHANNELS: usize = 2;

/// ⛔ **A gated loudness meter** — momentary, short-term and integrated.
///
/// The gating is the standard's and it is the part that is usually skipped:
/// an absolute gate at −70 LUFS, then a relative gate 10 LU below the ungated
/// mean. ⚠ **Without the relative gate a track's quiet intro drags the
/// integrated figure down**, which is exactly the flattering meter this module
/// exists to not be.
#[derive(Clone, Debug)]
pub struct LoudnessMeter {
    /// One weighting filter per channel.
    weighting: [KWeighting; LOUDNESS_CHANNELS],
    /// Samples per 100 ms block.
    block_samples: usize,
    /// How far into the current block.
    filled: usize,
    /// Sum of squares of the current block, per channel.
    sums: [f64; LOUDNESS_CHANNELS],
    /// The mean square of every completed 100 ms block.
    ///
    /// ⚠ **This grows with the length of the session and that is deliberate.**
    /// The integrated figure is defined over the whole programme and the
    /// relative gate needs every block back. It is one `f64` per 100 ms — 288 kB
    /// for an eight-hour session — and it lives on the UI side of the handoff,
    /// never on the audio thread.
    blocks: Vec<f64>,
}

/// The channel weights BS.1770-4 gives a stereo pair.
const CHANNEL_WEIGHTS: [f64; LOUDNESS_CHANNELS] = [1.0, 1.0];

/// ⛔ **How many 100 ms blocks make one 400 ms gating block** — BS.1770-4's
/// `T_g`, with the 75 % overlap that makes consecutive gating blocks start one
/// 100 ms block apart. See [`LoudnessMeter::integrated_lufs`].
const GATING_SUB_BLOCKS: usize = 4;

/// The same, as the divisor of a mean.
#[allow(clippy::cast_precision_loss)]
const GATING_SUB_BLOCKS_F64: f64 = GATING_SUB_BLOCKS as f64;

impl LoudnessMeter {
    /// A meter for `sample_rate`.
    #[must_use]
    pub fn new(sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let block_samples = (sample_rate * 0.1).round().max(1.0) as usize;
        Self {
            weighting: [KWeighting::new(sample_rate); LOUDNESS_CHANNELS],
            block_samples,
            filled: 0,
            sums: [0.0; LOUDNESS_CHANNELS],
            blocks: Vec::new(),
        }
    }

    /// Forget everything.
    pub fn reset(&mut self) {
        for filter in &mut self.weighting {
            filter.reset();
        }
        self.filled = 0;
        self.sums = [0.0; LOUDNESS_CHANNELS];
        self.blocks.clear();
    }

    /// One frame of every channel.
    pub fn push(&mut self, frame: [f64; LOUDNESS_CHANNELS]) {
        for (channel, sample) in frame.iter().enumerate() {
            let weighted = self.weighting[channel].process(*sample);
            self.sums[channel] += weighted * weighted;
        }
        self.filled += 1;
        if self.filled >= self.block_samples {
            #[allow(clippy::cast_precision_loss)]
            let length = self.block_samples as f64;
            let mean_square: f64 = self
                .sums
                .iter()
                .zip(CHANNEL_WEIGHTS)
                .map(|(sum, weight)| weight * sum / length)
                .sum();
            self.blocks.push(mean_square);
            self.filled = 0;
            self.sums = [0.0; LOUDNESS_CHANNELS];
        }
    }

    /// Loudness over the last `blocks` completed 100 ms blocks, ungated.
    ///
    /// ⚠ Momentary is four blocks (400 ms) and short-term is thirty (3 s).
    #[must_use]
    pub fn window_lufs(&self, blocks: usize) -> f64 {
        let taken: Vec<f64> = self.blocks.iter().rev().take(blocks).copied().collect();
        Self::mean_lufs(&taken)
    }

    /// ⛔ **The integrated figure, both gates applied.**
    ///
    /// ⛔⛔ **CRD19 — THE GATES RUN OVER 400 ms BLOCKS OVERLAPPED BY 75 %**,
    /// which is what BS.1770-4 §2.8 defines, not over the 100 ms blocks the
    /// meter keeps. Each gating block is the mean of four consecutive 100 ms
    /// blocks, stepping one at a time. ⚠ Gating the 100 ms blocks directly
    /// throws away every silent 100 ms at the absolute gate and keeps only the
    /// loud ones, so anything that stops and starts — speech, a drum part, a
    /// tone that is on for 100 ms in every 400 — read up to six LU LOUDER than
    /// the standard's answer. The relative gate had the same bias for the same
    /// reason. Measured against the analytic case in
    /// `the_integrated_gate_is_four_hundred_milliseconds_overlapped_by_three_quarters`.
    #[must_use]
    pub fn integrated_lufs(&self) -> f64 {
        // ⛔ Only COMPLETE 400 ms blocks are gating blocks.
        let gating: Vec<f64> = self
            .blocks
            .windows(GATING_SUB_BLOCKS)
            .map(|four| four.iter().sum::<f64>() / GATING_SUB_BLOCKS_F64)
            .collect();
        // Absolute gate: −70 LUFS.
        let absolute: Vec<f64> = gating
            .iter()
            .copied()
            .filter(|power| Self::block_lufs(*power) > -70.0)
            .collect();
        if absolute.is_empty() {
            return SILENCE_DB;
        }
        // Relative gate: 10 LU below the ungated mean of what survived.
        let threshold = Self::mean_lufs(&absolute) - 10.0;
        let gated: Vec<f64> = absolute
            .into_iter()
            .filter(|power| Self::block_lufs(*power) > threshold)
            .collect();
        if gated.is_empty() {
            return SILENCE_DB;
        }
        Self::mean_lufs(&gated)
    }

    /// The loudness of one block's mean square.
    fn block_lufs(mean_square: f64) -> f64 {
        if mean_square <= 1e-20 {
            SILENCE_DB
        } else {
            10.0f64.mul_add(mean_square.log10(), -0.691)
        }
    }

    /// The loudness of the mean of several blocks' mean squares.
    fn mean_lufs(blocks: &[f64]) -> f64 {
        if blocks.is_empty() {
            return SILENCE_DB;
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = blocks.iter().sum::<f64>() / blocks.len() as f64;
        Self::block_lufs(mean)
    }
}

/// ⛔ **The left and right multipliers for a PAN** — constant power.
///
/// `position` runs `-1.0` (hard left) to `1.0` (hard right); `0.0` is centre.
///
/// ▶ **Two laws in this product, and the difference is what the signal already
/// is.** A pan *places* a mono source: the sum of squares is 1 at every
/// position, so a source panned across keeps its loudness, and centre is
/// −3.01 dB on each side. A balance *tilts* something that is already stereo —
/// see [`balance_gains`].
///
/// ⛔ **Applying the placing law at every summing point is how a mix loses 3 dB
/// per bus.** A track's pan placed its signal; the group it feeds and the master
/// above that must not place it again. That is exactly what happened the first
/// time per-channel pan was wired, and two tests caught it.
///
/// ⚠ **It lives here rather than in `wavelyne_audio::mixer` because two crates
/// need it**: the render graph pans strips, and `Stance` balances a signal on
/// the audio path. `mixer` delegates. Two implementations of a pan law is two
/// answers to "what is centre", found by A/B-ing a utility against a fader.
#[must_use]
pub fn pan_gains(position: f64) -> (f64, f64) {
    let position = if position.is_nan() {
        0.0
    } else {
        position.clamp(-1.0, 1.0)
    };
    let angle = (position + 1.0) * core::f64::consts::FRAC_PI_4;
    (angle.cos(), angle.sin())
}

/// ⛔ **The left and right multipliers for a BALANCE** — unity at centre.
///
/// ⚠ Turns one side down rather than redistributing, so a stereo signal passing
/// through a centred balance is untouched. See [`pan_gains`] for the other law
/// and for why there are two.
#[must_use]
pub fn balance_gains(position: f64) -> (f64, f64) {
    let position = if position.is_nan() {
        0.0
    } else {
        position.clamp(-1.0, 1.0)
    };
    let left = if position <= 0.0 { 1.0 } else { 1.0 - position };
    let right = if position >= 0.0 { 1.0 } else { 1.0 + position };
    (left, right)
}

/// ⛔ **A correlation meter**, from a running normalised cross-product.
///
/// ⚠ **Normalised, and both denominators guarded.** Silence has no correlation;
/// answering `0.0` for it is right and answering `NaN` puts a hole in the panel.
#[derive(Clone, Copy, Debug)]
pub struct Correlation {
    /// The averaging pole.
    pole: f64,
    /// Running mean of `l·r`.
    cross: f64,
    /// Running mean of `l²`.
    left_power: f64,
    /// Running mean of `r²`.
    right_power: f64,
}

impl Correlation {
    /// A meter averaging over `seconds`.
    #[must_use]
    pub fn new(seconds: f64, sample_rate: f64) -> Self {
        Self {
            pole: if seconds <= 0.0 {
                0.0
            } else {
                (-1.0 / (seconds * sample_rate)).exp()
            },
            cross: 0.0,
            left_power: 0.0,
            right_power: 0.0,
        }
    }

    /// One stereo frame.
    pub fn push(&mut self, left: f64, right: f64) {
        let alpha = 1.0 - self.pole;
        self.cross = self.pole.mul_add(self.cross, alpha * left * right);
        self.left_power = self.pole.mul_add(self.left_power, alpha * left * left);
        self.right_power = self.pole.mul_add(self.right_power, alpha * right * right);
    }

    /// The reading, in `-1.0 ..= 1.0`. ⚠ Silence reads zero.
    #[must_use]
    pub fn value(&self) -> f64 {
        let denominator = (self.left_power * self.right_power).sqrt();
        if denominator <= 1e-20 {
            0.0
        } else {
            (self.cross / denominator).clamp(-1.0, 1.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    #[test]
    fn decibels_round_trip() {
        for db in [-96.0, -20.0, -6.0, 0.0, 6.0] {
            let back = to_db(from_db(db));
            assert!((back - db).abs() < 1e-9, "{db} came back as {back}");
        }
    }

    #[test]
    fn minus_twenty_db_is_a_tenth() {
        assert!((from_db(-20.0) - 0.1).abs() < 1e-12);
        assert!((to_db(0.1) - -20.0).abs() < 1e-9);
    }

    #[test]
    fn silence_is_a_number_rather_than_an_infinity() {
        assert!(to_db(0.0).is_finite());
        assert_eq!(to_db(0.0), SILENCE_DB);
        assert_eq!(from_db(SILENCE_DB), 0.0);
        assert!(power_to_db(0.0).is_finite());
    }

    #[test]
    fn power_uses_ten_and_amplitude_uses_twenty() {
        // ⚠ The slip this guards is a factor of two in every reading.
        assert!((power_to_db(0.01) - -20.0).abs() < 1e-9);
        assert!((to_db(0.01) - -40.0).abs() < 1e-9);
    }

    #[test]
    fn a_minus_twenty_three_lufs_tone_reads_minus_twenty_three() {
        // ⛔ The calibration check. A 1 kHz sine at −23 LUFS is the standard's
        // own reference signal; a meter that cannot answer this one is not a
        // loudness meter, it is a picture of one.
        let mut meter = LoudnessMeter::new(RATE);
        // K-weighting is ~0 dB at 1 kHz, so a sine of amplitude A reads
        // 20·log10(A/√2) − 0.691 + 3.0103 (two channels) LUFS.
        let amplitude = 0.1;
        for n in 0..(RATE as usize * 4) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
            let sample = amplitude * phase.sin();
            meter.push([sample, sample]);
        }
        // ⚠ The standard calibrates itself: K-weighting is about +0.69 dB at
        // 1 kHz and the formula's −0.691 cancels it, so a 1 kHz sine in both
        // channels reads its own dBFS figure. ⛔ A test that derived an
        // expectation from √2 and a +3 dB channel sum would be re-deriving the
        // standard rather than checking it.
        let expected = to_db(amplitude);
        let reading = meter.integrated_lufs();
        assert!(
            (reading - expected).abs() < 0.1,
            "read {reading:.3} LUFS, expected {expected:.3}"
        );
    }

    #[test]
    fn the_relative_gate_stops_a_quiet_intro_dragging_the_figure_down() {
        // ⛔ Without the relative gate this reads several LU low, and a producer
        // masters to the wrong number.
        let mut gated = LoudnessMeter::new(RATE);
        // Ten seconds of near-silence, then ten seconds of programme.
        for n in 0..(RATE as usize * 10) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
            let sample = 0.0005 * phase.sin();
            gated.push([sample, sample]);
        }
        for n in 0..(RATE as usize * 10) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
            let sample = 0.1 * phase.sin();
            gated.push([sample, sample]);
        }
        let expected = to_db(0.1);
        let reading = gated.integrated_lufs();
        assert!(
            (reading - expected).abs() < 0.3,
            "the intro moved the reading to {reading:.3}, expected about {expected:.3}"
        );
    }

    #[test]
    fn the_integrated_gate_is_four_hundred_milliseconds_overlapped_by_three_quarters() {
        // ⛔⛔ **CRD19 — BS.1770-4 GATES 400 ms BLOCKS, NOT 100 ms ONES.**
        //
        // ▶ A 1 kHz tone that is on for 100 ms and off for 300 ms, over and
        // over, at a level that reads −23 LUFS while it sounds. Every 400 ms
        // gating block — wherever it starts on the 100 ms grid — holds
        // exactly one 100 ms burst and 300 ms of silence, so every block is
        // a quarter of the tone's power and the standard's answer is
        // −23 + 10·log₁₀(¼) = **−29.02 LUFS**, analytically. Gating the
        // 100 ms blocks instead throws the silent ones away at the absolute
        // gate and answers −23 — six decibels louder than the programme.
        let mut meter = LoudnessMeter::new(RATE);
        let amplitude = from_db(-23.0);
        let cycle = RATE as usize * 4 / 10;
        let burst = RATE as usize / 10;
        for n in 0..(RATE as usize * 20) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
            let sample = if n % cycle < burst {
                amplitude * phase.sin()
            } else {
                0.0
            };
            meter.push([sample, sample]);
        }
        let expected = -23.0 + 10.0 * 0.25_f64.log10();
        let reading = meter.integrated_lufs();
        assert!(
            (reading - expected).abs() < 0.1,
            "read {reading:.3} LUFS, expected {expected:.3}"
        );
    }

    #[test]
    fn silence_integrates_to_silence_rather_than_a_nan() {
        let mut meter = LoudnessMeter::new(RATE);
        for _ in 0..(RATE as usize) {
            meter.push([0.0, 0.0]);
        }
        assert!(meter.integrated_lufs().is_finite());
        assert!(meter.window_lufs(4).is_finite());
    }

    #[test]
    fn correlation_answers_one_minus_one_and_zero() {
        let mut same = Correlation::new(0.05, RATE);
        let mut opposite = Correlation::new(0.05, RATE);
        let mut silent = Correlation::new(0.05, RATE);
        for n in 0..(RATE as usize / 2) {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 500.0 * n as f64 / RATE;
            let sample = phase.sin();
            same.push(sample, sample);
            opposite.push(sample, -sample);
            silent.push(0.0, 0.0);
        }
        assert!((same.value() - 1.0).abs() < 0.01, "{}", same.value());
        assert!(
            (opposite.value() - -1.0).abs() < 0.01,
            "{}",
            opposite.value()
        );
        assert_eq!(silent.value(), 0.0);
    }
}
