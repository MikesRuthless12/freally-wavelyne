//! ⛔ **One oversampler for the whole product** — a cascade of polyphase
//! half-band stages, at 2×, 4×, 8× or 16×.
//!
//! ▶ **Why it is shared, and it is the reason AM-A1 comes before every device
//! batch.** Fifteen devices in this crate oversample. Fifteen independently
//! written half-band filters would have fifteen different stopbands, fifteen
//! different latencies — and the graph's delay compensation is only as honest as
//! the number each device *reports*, so fifteen different answers to "how late
//! am I" is a mix that never quite lines up and nobody can say why.
//!
//! ## The structure, and why a half-band is worth the special case
//!
//! A half-band filter's even-offset taps are **exactly zero** except the centre.
//! So interpolating by two costs one multiply-accumulate over half the taps for
//! the odd output samples, and the even ones are a *pure delay* — no arithmetic
//! at all. That is the whole polyphase trick, it is a factor of four against the
//! naive convolution, and it is why 16× is affordable inside `Shear`.
//!
//! ⛔ **Nothing here allocates after construction.** The delay lines and the
//! working buffer are sized at `new` from `max_block`, and [`Oversampler::run`]
//! refuses a longer block rather than growing — a `Vec::resize` in `process` is
//! precisely what gate 1 of the suite counts.

use core::f64::consts::PI;

/// The oversampling factors a device may ask for.
///
/// ⚠ Powers of two only, because each stage is a 2× half-band. A 3× factor
/// would need a different filter family, and no device in the roster wants one.
pub const FACTORS: [usize; 5] = [1, 2, 4, 8, 16];

/// Taps per half-band branch, per stage.
///
/// ⛔ **The whole filter is `4·BRANCH_TAPS + 1` taps and its centre is at
/// `2·BRANCH_TAPS`**, because only the odd offsets from the centre are
/// non-zero. ⚠ Conflating the two — indexing the polyphase branches by
/// `BRANCH_TAPS/2` instead of by the centre — produces an oversampler that
/// still runs, still reports a latency, and is 6 % wrong on a round trip. It
/// was caught by the transparency test and by nothing else.
///
/// ⚠ **16 is chosen against the latency, not against the stopband.** A Kaiser
/// β of 9 over 65 taps clears the 90 dB any device asks for; going wider buys
/// margin nothing needs and costs samples every device downstream has to be
/// delayed by.
const BRANCH_TAPS: usize = 16;

/// The centre tap's index in the notional full filter — and the group delay of
/// one direction, in samples at the **high** rate.
const CENTRE: usize = BRANCH_TAPS * 2;

/// The Kaiser window's β. ⚠ 9.0 gives roughly 100 dB of stopband attenuation,
/// which leaves margin over the 90 dB any device asks for.
const KAISER_BETA: f64 = 9.0;

/// One 2× half-band stage: the odd-branch taps, and the delay lines.
#[derive(Clone, Debug)]
struct HalfBand {
    /// The odd-offset taps, centre outward.
    taps: Vec<f64>,
    /// Ring for the interpolator's input history.
    up_history: Vec<f64>,
    /// Ring for the decimator's odd-phase history.
    down_odd: Vec<f64>,
    /// Ring for the decimator's even-phase history.
    down_even: Vec<f64>,
    /// ⛔⛔ **The interpolator's write cursor — ITS OWN.**
    ///
    /// ▶ **CRD1: one cursor used to serve all three rings**, and that is a
    /// bug that only shows at the host's period. The interpolator advances it
    /// once per input sample and the decimator once per output sample, so each
    /// ring's writes skipped ahead by however far the other had moved it that
    /// block — and the history a stage read back was whatever an earlier block
    /// had left in the slots it jumped. It came out right only when a block
    /// filled the 128-slot ring exactly, which every test here did (512,
    /// 1 024) and WASAPI's 480- and 441-frame periods do not: every block
    /// boundary was a glitch in `Shear`, `Triode`, `Rasp`, `Fold`, `Oxide`,
    /// `Furnace`, `Gild`, `Temper`, `Edge`, a driven `Hammer`, `Ceiling`'s
    /// detector and the app's true-peak meter.
    /// `the_round_trip_does_not_depend_on_how_the_host_splits_the_blocks`.
    up_cursor: usize,
    /// The decimator's write cursor, for both of its rings — which ARE written
    /// in step, one slot each per output sample.
    down_cursor: usize,
}

impl HalfBand {
    /// A stage with `BRANCH_TAPS` odd taps.
    fn new() -> Self {
        Self {
            taps: half_band_taps(),
            // ⚠ The decimator reaches `CENTRE + BRANCH_TAPS` samples back, so
            // a ring of exactly `CENTRE` would read the sample it just wrote.
            up_history: vec![0.0; (CENTRE * 4).next_power_of_two()],
            down_odd: vec![0.0; (CENTRE * 4).next_power_of_two()],
            down_even: vec![0.0; (CENTRE * 4).next_power_of_two()],
            up_cursor: 0,
            down_cursor: 0,
        }
    }

    /// Empty the delay lines.
    fn reset(&mut self) {
        self.up_history.fill(0.0);
        self.down_odd.fill(0.0);
        self.down_even.fill(0.0);
        self.up_cursor = 0;
        self.down_cursor = 0;
    }

    /// The group delay of one direction, in samples at the **high** rate.
    const fn latency_high_rate() -> usize {
        CENTRE
    }
}

/// ⛔ **The half-band taps at odd offsets from the centre**, windowed.
///
/// The ideal half-band impulse response is `0.5·sinc((n−M)/2)`, whose
/// even-offset taps vanish because `sinc` is zero at every non-zero integer.
/// A Kaiser window trades transition width for stopband depth; the sum is
/// normalised so the DC gain is exactly one and a chain of stages does not
/// drift in level.
fn half_band_taps() -> Vec<f64> {
    let count = BRANCH_TAPS;
    #[allow(clippy::cast_precision_loss)]
    let half = count as f64;
    let mut taps = Vec::with_capacity(count);
    // Offsets 1, 3, 5, … from the centre, one side; the filter is symmetric.
    for index in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let offset = 2.0f64.mul_add(index as f64, 1.0);
        let ideal = 0.5 * sinc(offset * 0.5);
        // The window position of this tap, in −1..1 across the whole filter.
        let position = offset / (2.0 * half);
        taps.push(ideal * kaiser(position, KAISER_BETA));
    }
    // ⚠ Normalise against the *whole* filter's DC gain: the centre tap of 0.5
    // plus twice the sum of one side. Skipping this leaves a fraction of a
    // decibel per stage, which at 16× is four stages of it.
    let dc = 2.0f64.mul_add(taps.iter().sum::<f64>(), 0.5);
    if dc.abs() > 1e-12 {
        for tap in &mut taps {
            *tap /= dc;
        }
    }
    taps
}

/// `sin(πx)/(πx)`, with the removable singularity removed.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        (PI * x).sin() / (PI * x)
    }
}

/// A Kaiser window at `position` in `-1.0 ..= 1.0`.
fn kaiser(position: f64, beta: f64) -> f64 {
    let inside = 1.0 - position * position;
    if inside <= 0.0 {
        return 0.0;
    }
    bessel_i0(beta * inside.sqrt()) / bessel_i0(beta)
}

/// The modified Bessel function of the first kind, order zero.
///
/// ⚠ The series converges in about twenty terms for the β this crate uses; the
/// loop stops when a term stops mattering rather than at a fixed count, so a
/// larger β would still be correct.
fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let half = x * 0.5;
    for k in 1..64 {
        #[allow(clippy::cast_precision_loss)]
        let k = f64::from(k);
        term *= (half / k) * (half / k);
        sum += term;
        if term < sum * 1e-16 {
            break;
        }
    }
    sum
}

/// ⛔ **The oversampler a device holds**, at a fixed factor and a fixed maximum
/// block.
#[derive(Clone, Debug)]
pub struct Oversampler {
    /// 1, 2, 4, 8 or 16.
    factor: usize,
    /// One per doubling.
    stages: Vec<HalfBand>,
    /// The working buffer, `max_block · factor` long.
    scratch: Vec<f64>,
    /// The staging buffer a stage writes into.
    staging: Vec<f64>,
    /// The largest block this instance will accept.
    max_block: usize,
}

/// Why a block could not be run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OversampleError {
    /// The block was longer than the one this instance was sized for.
    ///
    /// ⛔ **Refused rather than grown.** Growing would allocate on the audio
    /// thread, which is the one thing this crate may not do. A host that
    /// changes its block size calls [`Oversampler::new`] again, off-thread,
    /// which is what the device's `prepare` is for.
    #[error("a block of {got} frames in an oversampler sized for {max}")]
    BlockTooLong {
        /// What arrived.
        got: usize,
        /// What it was sized for.
        max: usize,
    },
}

impl Oversampler {
    /// An oversampler at `factor`, able to take blocks up to `max_block`.
    ///
    /// ⚠ A factor that is not in [`FACTORS`] is rounded **down** to one that
    /// is. Rounding up would silently cost a producer twice the CPU they asked
    /// for.
    #[must_use]
    pub fn new(factor: usize, max_block: usize) -> Self {
        let factor = FACTORS
            .iter()
            .rev()
            .copied()
            .find(|candidate| *candidate <= factor.max(1))
            .unwrap_or(1);
        let doublings = factor.trailing_zeros() as usize;
        Self {
            factor,
            stages: (0..doublings).map(|_| HalfBand::new()).collect(),
            scratch: vec![0.0; max_block * factor],
            staging: vec![0.0; max_block * factor],
            max_block,
        }
    }

    /// The factor actually in use.
    #[must_use]
    pub const fn factor(&self) -> usize {
        self.factor
    }

    /// ⛔ **The round-trip latency, in samples at the base rate.**
    ///
    /// ⚠ **This is the number the device reports to the graph** and § 4's gate
    /// measures it against an impulse. Each stage contributes its group delay
    /// twice — once going up, once coming down — and a stage running at 4× only
    /// costs a quarter of a base sample per tap.
    #[must_use]
    pub fn latency_samples(&self) -> f64 {
        2.0 * Self::kernel_latency_at(self.factor)
    }

    /// ⛔ **How late the stream `kernel` is handed is**, in samples at the base
    /// rate — the way UP only, half of [`Self::latency_samples`].
    ///
    /// ▶ For a device that uses the oversampler to MEASURE rather than to
    /// process — `Ceiling`'s true-peak detector — this is the delay between a
    /// sample arriving and its inter-sample peaks being visible, and it is the
    /// number its look-ahead has to be extended by.
    #[must_use]
    pub fn kernel_latency_samples(&self) -> f64 {
        Self::kernel_latency_at(self.factor)
    }

    /// ⚠ [`Self::kernel_latency_samples`] for an oversampler at `factor`,
    /// without building one — so a device can report the latency of a factor
    /// it has not prepared yet, and nothing allocates to answer a question.
    #[must_use]
    pub fn kernel_latency_at(factor: usize) -> f64 {
        let doublings = FACTORS
            .iter()
            .rev()
            .copied()
            .find(|candidate| *candidate <= factor.max(1))
            .unwrap_or(1)
            .trailing_zeros();
        let mut latency = 0.0;
        for index in 0..doublings {
            // Stage `index` runs at `2^(index+1)` times the base rate.
            let rate_multiple = f64::from(1_u32 << (index + 1));
            #[allow(clippy::cast_precision_loss)]
            let per_direction = HalfBand::latency_high_rate() as f64;
            latency += per_direction / rate_multiple;
        }
        latency
    }

    /// Empty every stage. For a transport stop, not a parameter move.
    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
        self.scratch.fill(0.0);
        self.staging.fill(0.0);
    }

    /// ⛔ **Up, through `kernel`, and back down** — in place.
    ///
    /// `kernel` is handed the oversampled block and must process it in place.
    /// At a factor of one it is handed the caller's own block and nothing is
    /// filtered, which is the honest zero-cost path rather than a 1× filter
    /// that colours the signal for nothing.
    ///
    /// # Errors
    ///
    /// [`OversampleError::BlockTooLong`] if `block` is longer than the
    /// `max_block` it was built with. See that variant for why this is a
    /// refusal.
    pub fn run<F>(&mut self, block: &mut [f64], mut kernel: F) -> Result<(), OversampleError>
    where
        F: FnMut(&mut [f64]),
    {
        if block.len() > self.max_block {
            return Err(OversampleError::BlockTooLong {
                got: block.len(),
                max: self.max_block,
            });
        }
        if self.factor == 1 {
            kernel(block);
            return Ok(());
        }

        let frames = block.len();
        let mut length = self.interpolate_all(block);

        kernel(&mut self.scratch[..length]);

        for stage in self.stages.iter_mut().rev() {
            decimate(
                stage,
                &self.scratch[..length],
                &mut self.staging[..length / 2],
            );
            length /= 2;
            self.scratch[..length].copy_from_slice(&self.staging[..length]);
        }
        block.copy_from_slice(&self.scratch[..frames]);
        Ok(())
    }

    /// ⛔ **Up only, into `kernel`, and never back down** — for a device that
    /// MEASURES the oversampled stream rather than processing it.
    ///
    /// ▶ `Ceiling`'s true-peak detector reads the inter-sample peaks and
    /// throws the stream away; running it back down through the decimator was
    /// half the cost for nothing. `kernel` sees the stream
    /// [`Self::kernel_latency_samples`] late. At a factor of one it is handed
    /// the caller's block, as [`Self::run`] does.
    ///
    /// # Errors
    ///
    /// [`OversampleError::BlockTooLong`], as [`Self::run`].
    pub fn upsample<F>(&mut self, block: &[f64], kernel: F) -> Result<(), OversampleError>
    where
        F: FnOnce(&[f64]),
    {
        if block.len() > self.max_block {
            return Err(OversampleError::BlockTooLong {
                got: block.len(),
                max: self.max_block,
            });
        }
        if self.factor == 1 {
            kernel(block);
            return Ok(());
        }
        let length = self.interpolate_all(block);
        kernel(&self.scratch[..length]);
        Ok(())
    }

    /// Every stage's interpolator over `block`, leaving the oversampled
    /// stream in `scratch`; answers its length. ⚠ The caller has checked the
    /// block against `max_block`.
    fn interpolate_all(&mut self, block: &[f64]) -> usize {
        let mut length = block.len();
        self.scratch[..length].copy_from_slice(block);
        for stage in &mut self.stages {
            interpolate(
                stage,
                &self.scratch[..length],
                &mut self.staging[..length * 2],
            );
            length *= 2;
            self.scratch[..length].copy_from_slice(&self.staging[..length]);
        }
        length
    }
}

/// One 2× interpolation. `output` is exactly twice `input`.
fn interpolate(stage: &mut HalfBand, input: &[f64], output: &mut [f64]) {
    let mask = stage.up_history.len() - 1;
    for (index, sample) in input.iter().enumerate() {
        let cursor = stage.up_cursor;
        stage.up_history[cursor] = *sample;
        // The even output is a pure delay through the centre tap: with the
        // centre at `CENTRE` high-rate samples, that is `CENTRE/2` input ones.
        let half = CENTRE / 2;
        let delayed = stage.up_history[(cursor + mask + 1 - half) & mask];
        // The odd output is the symmetric FIR over the odd taps.
        let mut odd = 0.0;
        for (tap_index, tap) in stage.taps.iter().enumerate() {
            let near = stage.up_history[(cursor + mask + 1 - half + 1 + tap_index) & mask];
            let far = stage.up_history[(cursor + mask + 1 - half - tap_index) & mask];
            odd += tap * (near + far);
        }
        output[index * 2] = delayed;
        output[index * 2 + 1] = 2.0 * odd;
        stage.up_cursor = (cursor + 1) & mask;
    }
}

/// One 2× decimation. `output` is exactly half `input`.
fn decimate(stage: &mut HalfBand, input: &[f64], output: &mut [f64]) {
    let mask = stage.down_odd.len() - 1;
    for (index, slot) in output.iter_mut().enumerate() {
        let cursor = stage.down_cursor;
        let even = input[index * 2];
        let odd = input[index * 2 + 1];
        stage.down_even[cursor] = even;
        stage.down_odd[cursor] = odd;
        let half = CENTRE / 2;
        let delayed = stage.down_even[(cursor + mask + 1 - half) & mask];
        let mut filtered = 0.0;
        for (tap_index, tap) in stage.taps.iter().enumerate() {
            let near = stage.down_odd[(cursor + mask + 1 - half + tap_index) & mask];
            let far = stage.down_odd[(cursor + mask + 1 - half - 1 - tap_index) & mask];
            filtered += tap * (near + far);
        }
        *slot = 0.5f64.mul_add(delayed, filtered);
        stage.down_cursor = (cursor + 1) & mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::to_db;

    const RATE: f64 = 48_000.0;

    #[test]
    fn a_factor_of_one_is_a_pass_through_rather_than_a_filter() {
        let mut oversampler = Oversampler::new(1, 64);
        let mut block: Vec<f64> = (0..64).map(|n| f64::from(n) * 0.01).collect();
        let original = block.clone();
        oversampler.run(&mut block, |_| {}).expect("64 into 64");
        assert_eq!(block, original);
        assert_eq!(oversampler.latency_samples(), 0.0);
    }

    #[test]
    fn a_block_longer_than_it_was_sized_for_is_refused_not_grown() {
        // ⛔ Gate 1's shape: growing here would allocate on the audio thread.
        let mut oversampler = Oversampler::new(4, 64);
        let mut block = vec![0.0; 65];
        assert_eq!(
            oversampler.run(&mut block, |_| {}),
            Err(OversampleError::BlockTooLong { got: 65, max: 64 })
        );
    }

    #[test]
    fn a_factor_that_is_not_a_power_of_two_rounds_down() {
        // ⚠ Down, not up: rounding up spends a producer's CPU without asking.
        assert_eq!(Oversampler::new(3, 16).factor(), 2);
        assert_eq!(Oversampler::new(0, 16).factor(), 1);
        assert_eq!(Oversampler::new(99, 16).factor(), 16);
    }

    #[test]
    fn a_transparent_kernel_gives_back_the_signal_it_was_given() {
        // ⚠ Up and straight back down must be a delay and a level, nothing else.
        for factor in [2, 4, 8] {
            let mut oversampler = Oversampler::new(factor, 512);
            let latency = oversampler.latency_samples().round() as usize;
            let length = 4_096;
            let mut input = Vec::with_capacity(length);
            for n in 0..length {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 1_000.0 * n as f64 / RATE;
                input.push(0.5 * phase.sin());
            }
            let mut output = input.clone();
            for chunk in output.chunks_mut(512) {
                oversampler.run(chunk, |_| {}).expect("sized for 512");
            }
            // Compare the settled middle, aligned by the reported latency.
            let start = 1_024;
            let mut error = 0.0_f64;
            for n in start..(length - latency - 8) {
                error = error.max((output[n + latency] - input[n]).abs());
            }
            assert!(
                error < 0.01,
                "{factor}x round trip was not transparent: peak error {error}"
            );
        }
    }

    #[test]
    fn the_round_trip_does_not_depend_on_how_the_host_splits_the_blocks() {
        // ⛔⛔ **CRD1 — THE HOST'S OWN PERIOD WAS THE ONE THAT BROKE IT.**
        //
        // ▶ WASAPI shared mode hands out 480 frames at 48 kHz and 441 at
        // 44.1 kHz. One write cursor served the interpolator's ring AND both
        // decimator rings, so each ring's writes skipped ahead by the other's
        // every block, and the history a stage read was whatever an earlier
        // block had left there — a glitch at every block boundary unless the
        // block length happened to fill the 128-slot ring exactly. Every test
        // here ran at 512 or 1 024, which is precisely where it hid.
        let length = 6_000;
        let input: Vec<f64> = (0..length)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.4 * (core::f64::consts::TAU * 1_000.0 * at).sin()
                    + 0.2 * (core::f64::consts::TAU * 7_300.0 * at).sin()
            })
            .collect();
        for factor in [2, 4, 8, 16] {
            let reference = {
                let mut oversampler = Oversampler::new(factor, 512);
                let mut out = input.clone();
                for chunk in out.chunks_mut(1) {
                    oversampler.run(chunk, |_| {}).expect("sized for 512");
                }
                out
            };
            for block in [480_usize, 441, 512, 64] {
                let mut oversampler = Oversampler::new(factor, 512);
                let mut out = input.clone();
                for chunk in out.chunks_mut(block) {
                    oversampler.run(chunk, |_| {}).expect("sized for 512");
                }
                let worst = out
                    .iter()
                    .zip(&reference)
                    .fold(0.0_f64, |worst, (a, b)| worst.max((a - b).abs()));
                assert!(
                    worst < 1e-12,
                    "{factor}x in {block}-frame blocks differed from one frame at a time by {worst:e}"
                );
            }
        }
    }

    #[test]
    fn upsampling_alone_is_the_signal_late_by_the_kernel_latency() {
        // ⚠ `Ceiling` delays its audio by exactly this figure to line the
        // detector up with it, so it is measured rather than trusted — and at
        // the host's own period.
        let input: Vec<f64> = (0..4_800)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let at = n as f64 / RATE;
                0.5 * (core::f64::consts::TAU * 900.0 * at).sin()
            })
            .collect();
        for factor in [2, 4, 8] {
            let mut oversampler = Oversampler::new(factor, 480);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let late = oversampler.kernel_latency_samples().round() as usize;
            assert!(
                (Oversampler::kernel_latency_at(factor) - oversampler.kernel_latency_samples())
                    .abs()
                    < 1e-12
            );
            let mut on_the_beat = Vec::with_capacity(input.len());
            for chunk in input.chunks(480) {
                oversampler
                    .upsample(chunk, |over| {
                        on_the_beat.extend(over.iter().step_by(factor).copied());
                    })
                    .expect("sized for 480");
            }
            let worst = (late..input.len())
                .map(|n| (on_the_beat[n] - input[n - late]).abs())
                .fold(0.0_f64, f64::max);
            assert!(
                worst < 1e-12,
                "{factor}x upsampling was not the input {late} samples late: {worst:e}"
            );
        }
    }

    #[test]
    fn the_reported_latency_is_the_measured_latency() {
        // ⛔ Gate 2's shape at the primitive level. The graph's compensation is
        // only as honest as this number, so it is measured rather than trusted.
        for factor in [2, 4, 8, 16] {
            let mut oversampler = Oversampler::new(factor, 1_024);
            let reported = oversampler.latency_samples();
            let mut block = vec![0.0; 1_024];
            block[0] = 1.0;
            oversampler.run(&mut block, |_| {}).expect("sized for 1024");
            let (peak_index, _) = block
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("a non-empty block");
            #[allow(clippy::cast_precision_loss)]
            let measured = peak_index as f64;
            assert!(
                (measured - reported).abs() <= 1.0,
                "{factor}x reports {reported} and measures {measured}"
            );
        }
    }

    /// The tone both alias tests drive.
    ///
    /// ⛔ **5 kHz, and the choice is load-bearing.** At 1 kHz into 48 kHz the
    /// sample rate is an EVEN multiple of the fundamental, so every folded odd
    /// harmonic lands exactly on another odd harmonic and an alias test finds
    /// nothing however broken the filter is. The test would have been green
    /// against no oversampling at all. At 5 kHz the folds land at 3, 7, 13, 17
    /// and 23 kHz, none of which is a harmonic of 5 kHz.
    const ALIAS_TONE_HZ: f64 = 5_000.0;

    /// The worst non-harmonic component in `signal`, relative to the
    /// fundamental, in decibels.
    fn worst_alias_db(signal: &[f64]) -> f64 {
        let fundamental = goertzel(signal, ALIAS_TONE_HZ, RATE);
        let mut worst = -300.0_f64;
        let mut probe = 500.0_f64;
        while probe < 20_000.0 {
            let harmonic = probe / ALIAS_TONE_HZ;
            let is_harmonic = (harmonic - harmonic.round()).abs() < 1e-6;
            if !is_harmonic {
                worst = worst.max(to_db(goertzel(signal, probe, RATE) / fundamental));
            }
            probe += 500.0;
        }
        worst
    }

    /// A tone, clipped through `kernel` at `factor`, and its worst alias.
    fn clipped_alias_db(factor: usize, kernel: impl FnMut(&mut [f64])) -> f64 {
        let length = 32_768;
        let mut block = Vec::with_capacity(length);
        for n in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * ALIAS_TONE_HZ * n as f64 / RATE;
            block.push(4.0 * phase.sin());
        }
        let mut oversampler = Oversampler::new(factor, 1_024);
        let mut kernel = kernel;
        for chunk in block.chunks_mut(1_024) {
            oversampler.run(chunk, &mut kernel).expect("sized for 1024");
        }
        worst_alias_db(&block[8_192..])
    }

    #[test]
    fn oversampling_alone_buys_about_forty_decibels_and_not_ninety() {
        // ⛔ **The honest limit of oversampling on its own, measured rather
        // than assumed.** A point-sampled hard clip of a 12 dB overdriven sine
        // generates harmonics that never stop, and the ones near a multiple of
        // the oversampled rate fold *inside the oversampled domain* — where no
        // decimation filter can reach them, because by then they are at 3 kHz.
        //
        // ⚠ Raising BRANCH_TAPS from 16 to 32 and β from 9 to 10.5 moved this
        // figure by 0.0 dB, which is what says the residue is the clipper's and
        // not the filter's. `Shear` clears 90 dB by pairing this with
        // `shaper::Shaper`; see the test below.
        let naive = clipped_alias_db(16, |over| {
            for sample in over.iter_mut() {
                *sample = sample.clamp(-1.0, 1.0);
            }
        });
        let none = clipped_alias_db(1, |over| {
            for sample in over.iter_mut() {
                *sample = sample.clamp(-1.0, 1.0);
            }
        });
        assert!(
            naive < none - 30.0,
            "16x bought only {:.1} dB (16x {naive:.1}, 1x {none:.1})",
            none - naive
        );
    }

    #[test]
    fn oversampling_with_antiderivative_shaping_clears_ninety_decibels() {
        // ⛔ `Shear`'s realism gate, against the two primitives that together
        // have to deliver it: aliasing at least 90 dB below the fundamental
        // with a sine driven 12 dB into a hard clip.
        let mut shaper = crate::shaper::Shaper::new(crate::shaper::Curve::HardClip);
        let worst = clipped_alias_db(16, move |over| {
            for sample in over.iter_mut() {
                *sample = shaper.process(*sample);
            }
        });
        assert!(
            worst < -90.0,
            "worst alias sat at {worst:.1} dB below the fundamental"
        );
    }

    #[test]
    fn the_half_band_rejects_its_image_by_ninety_decibels() {
        // ⚠ The oversampler's OWN figure, separated from the clipper's. A
        // 12 kHz tone upsampled to 96 kHz must leave nothing at its image.
        let mut oversampler = Oversampler::new(2, 4_096);
        let mut captured = Vec::new();
        let mut block: Vec<f64> = (0..4_096)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 12_000.0 * n as f64 / RATE;
                0.5 * phase.sin()
            })
            .collect();
        // Two passes so the delay lines are full before the one that is read.
        for _ in 0..2 {
            captured.clear();
            oversampler
                .run(&mut block, |over| captured.extend_from_slice(over))
                .expect("sized for 4096");
        }
        // ⚠ The image is at `RATE − f`, not at `2·RATE − f`. Zero-stuffing
        // makes the 48 kHz-periodic spectrum visible in a 96 kHz domain, so the
        // replica that lands inside the new Nyquist band is at 36 kHz. Probing
        // 84 kHz measures the tone itself and reads 0 dB however good the
        // filter is — a test that cannot fail.
        let high_rate = RATE * 2.0;
        let tone = goertzel(&captured, 12_000.0, high_rate);
        let image = goertzel(&captured, RATE - 12_000.0, high_rate);
        let rejection = to_db(image / tone);
        assert!(rejection < -90.0, "image rejection was {rejection:.1} dB");
    }

    #[test]
    fn without_oversampling_the_same_clipper_aliases_badly() {
        // ⚠ The control. Without it the test above would pass against an
        // oversampler that did nothing at all — gate 1's "an absence check
        // passes trivially against a device that does nothing", one layer down.
        let length = 32_768;
        let mut block = Vec::with_capacity(length);
        for n in 0..length {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * ALIAS_TONE_HZ * n as f64 / RATE;
            block.push((4.0 * phase.sin()).clamp(-1.0, 1.0));
        }
        let worst = worst_alias_db(&block[8_192..]);
        assert!(
            worst > -90.0,
            "the unoversampled control did not alias: {worst:.1} dB"
        );
    }

    /// The magnitude of `signal` at `freq_hz`, by direct evaluation.
    fn goertzel(signal: &[f64], freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = core::f64::consts::TAU * freq_hz / sample_rate;
        let mut real = 0.0;
        let mut imag = 0.0;
        for (n, sample) in signal.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = omega * n as f64;
            real += sample * phase.cos();
            imag -= sample * phase.sin();
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len() as f64;
        2.0 * real.hypot(imag) / length
    }
}
