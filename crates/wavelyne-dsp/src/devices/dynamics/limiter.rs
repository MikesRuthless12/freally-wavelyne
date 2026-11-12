use super::{limiter, ms_to_samples, MAX_LOOKAHEAD_MS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params};
use crate::level;
use wavelyne_studio::loudness::TruePeak;

/// ⛔ **The smallest of the last `window` values**, per sample, in constant
/// amortised time and without allocating after [`Self::prepare`].
///
/// ▶ A monotonic queue: every value that can never be the minimum again — one
/// with a smaller value arriving after it — is dropped as it is overtaken, so
/// the front is always the answer. `Wavelyne Limiter`'s look-ahead hold.
#[derive(Clone, Debug, Default)]
struct WindowMin {
    /// The queue's values, a ring.
    values: Vec<f64>,
    /// When each arrived, by [`Self::clock`].
    stamps: Vec<u64>,
    /// The front of the queue — increasing, masked into the ring.
    head: usize,
    /// One past the back.
    tail: usize,
    /// The ring's length less one.
    mask: usize,
    /// How many values have been pushed.
    clock: u64,
}

impl WindowMin {
    /// Room for a window of up to `capacity`.
    fn prepare(&mut self, capacity: usize) {
        let size = (capacity + 2).next_power_of_two();
        self.values = vec![1.0; size];
        self.stamps = vec![0; size];
        self.mask = size - 1;
        self.reset();
    }

    /// Empty it.
    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.clock = 0;
    }

    /// Push `value` and answer the smallest of the last `window` pushed.
    fn push(&mut self, value: f64, window: usize) -> f64 {
        if self.values.is_empty() {
            return value;
        }
        while self.tail > self.head && self.values[(self.tail - 1) & self.mask] >= value {
            self.tail -= 1;
        }
        self.values[self.tail & self.mask] = value;
        self.stamps[self.tail & self.mask] = self.clock;
        self.tail += 1;
        // ⚠ The queue holds at most `window` entries, and the ring one more.
        let window = window.clamp(1, self.mask) as u64;
        while self.clock - self.stamps[self.head & self.mask] >= window {
            self.head += 1;
        }
        self.clock += 1;
        self.values[self.head & self.mask]
    }
}

/// ⛔ **The mean of the last `window` values**, per sample — `Wavelyne Limiter`'s
/// attack ramp. Values before the first push count as one: unity gain.
#[derive(Clone, Debug, Default)]
struct WindowMean {
    /// The last values, a ring.
    values: Vec<f64>,
    /// Where the next is written.
    cursor: usize,
    /// The ring's length less one.
    mask: usize,
    /// The window it averages over.
    window: usize,
    /// The running sum of the window.
    sum: f64,
}

impl WindowMean {
    /// Room for a window of up to `capacity`.
    fn prepare(&mut self, capacity: usize) {
        let size = (capacity + 1).next_power_of_two();
        self.values = vec![1.0; size];
        self.mask = size - 1;
        self.window = 1;
        self.reset();
    }

    /// Back to unity.
    fn reset(&mut self) {
        self.values.fill(1.0);
        self.cursor = 0;
        #[allow(clippy::cast_precision_loss)]
        let sum = self.window as f64;
        self.sum = sum;
    }

    /// The sum of the last `window` values, from scratch.
    fn resum(&self, window: usize) -> f64 {
        (1..=window)
            .map(|back| self.values[(self.cursor + self.values.len() - back) & self.mask])
            .sum()
    }

    /// Push `value` and answer the mean of the last `window` pushed.
    fn push(&mut self, value: f64, window: usize) -> f64 {
        if self.values.is_empty() {
            return value;
        }
        let window = window.clamp(1, self.values.len());
        if window != self.window {
            // ⚠ The look-ahead moved: re-sum once rather than carry a sum of
            // the wrong length.
            self.window = window;
            self.sum = self.resum(window);
        }
        let leaving = self.values[(self.cursor + self.values.len() - window) & self.mask];
        self.values[self.cursor] = value;
        self.sum += value - leaving;
        self.cursor = (self.cursor + 1) & self.mask;
        if self.cursor == 0 {
            // ⚠ Once a lap, from scratch — so rounding in the running sum
            // cannot drift for the length of a session.
            self.sum = self.resum(window);
        }
        #[allow(clippy::cast_precision_loss)]
        let mean = self.sum / window as f64;
        mean.min(1.0)
    }
}

/// `Wavelyne Limiter` — the true-peak limiter.
///
/// ⛔⛔ **CRD10 — ONE GAIN A SAMPLE, FROM A LOOK-AHEAD HOLD, MEASURED PER
/// CHANNEL, AT THE FACTOR THE PANEL CHOSE.** ▶ It used to take ONE gain per
/// block from the whole block's true peak, so a peak at the end of a 480-frame
/// block ducked the block's first sample; one oversampler measured both
/// channels in turn; and the Oversample selector's branch was empty.
///
/// ⛔⛔ **ITS DETECTOR AND ITS HOLD ARE THE STUDIO'S — TASK-411.** ▶ *"The name
/// stays, the better DSP goes inside"* (the owner, 2026-11-04). Freally
/// Handscore's master limiter (the merge's `wavelyne_studio::limiter`) was
/// measured against this one (`tests/never_two_of_the_same.rs`) with a −1 dBTP
/// ceiling, a fs/4 tone at +6 dBTP and then music at +9: by BS.1770's own
/// meter the studio's held the ceiling and this one let −0.92 dBTP out at 8×
/// (−0.91 at 4×) — its half-band oversampler read a little under the meter's
/// interpolator; read at 16× both went over (the studio's by 0.22 dB, this
/// one by 0.09); the studio's was cleaner at 100 Hz and this one at 1 kHz; and
/// the studio's cost a quarter as much a block with 28 fewer samples of
/// latency. So the standard's own test, the cost and the latency went the
/// studio's way, and its DSP is inside: **the detector is the BS.1770 meter's
/// interpolator** (`wavelyne_studio::loudness::TruePeak`, the same kernel at
/// the panel's 1, 2, 4 or 8 points a sample — 4× is the meter's own, tap for
/// tap), **aimed 0.02 dB under the ceiling**, the needed gain **held from the
/// first sample a between-sample peak is made of to the last** (the look-ahead
/// and the interpolator's eleven-sample span), released, then ramped down in a
/// straight line over the look-ahead less that span, so it is down before the
/// first of those samples comes out. The release, the character, the
/// look-ahead, the gain, the delta and every preset are this device's as they
/// were; the half-band oversamplers it detected with are gone from here. ⚠
/// The look-ahead is never under twelve samples now (the span and one), so its
/// shortest setting declares that.
pub(crate) struct Limiter {
    /// Its controls.
    params: Params,
    /// ⛔ The true-peak detectors — per channel, one per factor
    /// ([`CEILING_FACTORS`]), all built here so the selector never allocates.
    detectors: [[TruePeak; CEILING_FACTORS.len()]; CHANNELS],
    /// The selector position the detectors were last run at.
    active_choice: usize,
    /// The look-ahead line — per channel, because it is memory.
    delay: [DryPath; CHANNELS],
    /// The smallest needed gain over the look-ahead and the span.
    hold: WindowMin,
    /// The straight-line ramp into it.
    ramp: WindowMean,
    /// The gain envelope's two release stages.
    smoothing: [f64; 2],
    /// The last reduction, for the trace.
    last_reduction_db: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Limiter`'s control indices, in panel order.
/// The true-peak ceiling.
pub(super) const CEILING: usize = 0;
/// Input gain.
pub(super) const GAIN: usize = 1;
/// Release.
pub(super) const RELEASE: usize = 2;
/// Look-ahead.
pub(super) const LOOKAHEAD: usize = 3;
/// Transparent, punch or hold.
pub(super) const CHARACTER: usize = 4;
/// The oversampling factor used for the true-peak estimate.
pub(super) const OVERSAMPLE: usize = 5;
/// Listen to what was removed.
pub(super) const DELTA: usize = 6;

/// The oversampling factors `Wavelyne Limiter` offers, in its selector's order.
const CEILING_FACTORS: [usize; 4] = [1, 2, 4, 8];

/// ⛔ How far under the ceiling the gain aims, in decibels — the studio's
/// margin, for what a gain changing under the interpolator's taps adds between
/// samples (TASK-411).
const CEILING_MARGIN_DB: f64 = 0.02;

impl Limiter {
    /// A new one at its defaults. ⚠ Builds every detector, so it allocates:
    /// off the audio thread, as every device is built.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            detectors: core::array::from_fn(|_| CEILING_FACTORS.map(TruePeak::with_factor)),
            active_choice: 0,
            delay: core::array::from_fn(|_| DryPath::default()),
            hold: WindowMin::default(),
            ramp: WindowMean::default(),
            smoothing: [1.0; 2],
            last_reduction_db: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// The selector's position, in range.
    fn choice(&self) -> usize {
        self.params
            .index_at(limiter::OVERSAMPLE)
            .min(CEILING_FACTORS.len() - 1)
    }

    /// ⛔ **The look-ahead, in samples** — the panel's, and never under the
    /// interpolator's span and one: a between-sample peak is made of the
    /// samples either side of it, and every one of them has to be turned down.
    fn lookahead(&self) -> usize {
        ms_to_samples(self.params.get(limiter::LOOKAHEAD), self.sample_rate).max(TruePeak::SPAN + 1)
    }
}

impl StockDevice for Limiter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn reduction_db(&self) -> Option<f64> {
        Some(self.last_reduction_db)
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ The detectors hold nothing that depends on the rate or the block:
        // they were built with the device, and are emptied by `reset`.
        let longest = ms_to_samples(MAX_LOOKAHEAD_MS, sample_rate).max(TruePeak::SPAN + 1);
        for path in &mut self.delay {
            path.prepare(longest + 2);
        }
        self.hold.prepare(longest + 2);
        self.ramp.prepare(longest + 2);
        self.reset();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The look-ahead, and nothing else** — TASK-411: the detector's
        // six samples sit inside it (see the type's note), at every factor.
        u32::try_from(self.lookahead()).unwrap_or(u32::MAX)
    }

    fn reset(&mut self) {
        for path in &mut self.delay {
            path.reset();
        }
        for detector in self.detectors.iter_mut().flatten() {
            detector.reset();
        }
        self.hold.reset();
        self.ramp.reset();
        self.smoothing = [1.0; 2];
        self.last_reduction_db = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }
        let ceiling_linear = level::from_db(self.params.get(limiter::CEILING));
        let target = level::from_db(self.params.get(limiter::CEILING) - CEILING_MARGIN_DB);
        let input_gain = level::from_db(self.params.get(limiter::GAIN));
        let delta = self.params.on(limiter::DELTA);
        let lookahead = self.lookahead();
        for path in &mut self.delay {
            path.set_delay(lookahead);
        }
        let choice = self.choice();
        if choice != self.active_choice {
            // ⚠ A detector that sat idle holds history from whenever it last
            // ran, which would read as a peak that is not there.
            for detectors in &mut self.detectors {
                detectors[choice].reset();
            }
            self.active_choice = choice;
        }

        // ⚠ **Character is the release, not a curve.** Transparent smooths
        // most; Hold barely lets go, which is what makes it grab and stay.
        let release_s = self.params.get(limiter::RELEASE) / 1_000.0;
        let release_scale = match self.params.index_at(limiter::CHARACTER) {
            1 => 0.4, // Punch: lets go quickly.
            2 => 2.5, // Hold.
            _ => 1.0,
        };
        let coefficient = if release_s <= 0.0 {
            0.0
        } else {
            (-1.0 / (release_s * release_scale * self.sample_rate)).exp()
        };

        let [left, right] = &mut block.lanes;
        let mut gain = 1.0;
        for index in 0..frames {
            let inputs = [left[index] * input_gain, right[index] * input_gain];
            // ⛔ **The true peak, per frame, both channels into one gain** — a
            // limiter that measured each side separately would move the image
            // on every peak. The meter's interpolator reads `f32`, as a print
            // is written.
            #[allow(clippy::cast_possible_truncation)]
            let peak = inputs
                .iter()
                .zip(self.detectors.iter_mut())
                .map(|(input, detectors)| f64::from(detectors[choice].push(*input as f32)))
                .fold(0.0_f64, f64::max);
            let required = if peak > target { target / peak } else { 1.0 };
            // ⛔ TASK-411, the studio's: held from the first sample the peak is
            // made of to the last, released on the way back up (instant down),
            // then ramped in a straight line so it is fully down before the
            // first of them leaves the line.
            let held = self.hold.push(required, lookahead + 1);
            for stage in &mut self.smoothing {
                *stage = if held < *stage {
                    held
                } else {
                    coefficient.mul_add(*stage - held, held)
                };
            }
            gain = self
                .ramp
                .push(self.smoothing[1], lookahead - TruePeak::SPAN)
                .min(1.0);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let delayed = self.delay[channel].tick(inputs[channel]);
                // ⚠ The clamp is the sample-peak backstop, not the limiter:
                // with the gain above it very rarely moves.
                let limited = (delayed * gain).clamp(-ceiling_linear, ceiling_linear);
                lane[index] = if delta { delayed - limited } else { limited };
            }
        }
        // ⚠ The trace reads the block's last gain, so it is converted once
        // here rather than a `log10` every sample (425.1).
        self.last_reduction_db = level::to_db(gain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oversample::Oversampler;
    use crate::registry;
    use crate::testing::{measure_latency, render, sine, GATE_RATE};

    #[test]
    fn the_limiter_holds_its_ceiling_and_reports_its_latency() {
        // ⛔ § 4 gate 2 for a device whose latency is a control: the declared
        // figure and the measured one are the same number.
        let spec = registry::find("limiter").expect("in the roster");
        let mut device = Limiter::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(limiter::CEILING, -1.0);
        device.set_param(limiter::GAIN, 12.0);
        device.set_param(limiter::LOOKAHEAD, 2.0);

        let declared = device.latency_samples() as usize;
        let measured = measure_latency(&mut device, 8_192).expect("it made a sound");
        assert_eq!(
            declared, measured,
            "declared {declared}, measured {measured}"
        );

        device.reset();
        let input = sine(220.0, 0.9, 24_000, GATE_RATE);
        let output = render(&mut device, &input, 128);
        let ceiling_linear = level::from_db(-1.0);
        let worst = output[2_000..]
            .iter()
            .fold(0.0_f64, |acc, sample| acc.max(sample.abs()));
        assert!(
            worst <= ceiling_linear + 1e-6,
            "it let {} through against a ceiling of {ceiling_linear}",
            worst
        );
    }

    #[test]
    fn a_limiter_does_not_duck_before_the_look_ahead_can_see_the_peak() {
        // ⛔⛔ **CRD10 — ONE GAIN A BLOCK, FROM THE WHOLE BLOCK'S PEAK.** A peak
        // at the end of a 480-frame block ducked everything from the block's
        // first sample: ten milliseconds of pre-duck, where the look-ahead is
        // one and a half. And where the block boundaries fell changed the
        // answer, which the host's period decides.
        let spec = registry::find("limiter").expect("in the roster");
        let mut device = Limiter::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(limiter::CEILING, -1.0);
        device.set_param(limiter::LOOKAHEAD, 1.5);
        let latency = device.latency_samples() as usize;
        let lookahead = ms_to_samples(1.5, GATE_RATE);
        let onset = 10_000;
        let mut input = sine(500.0, 0.1, 20_000, GATE_RATE);
        for sample in &mut input[onset..] {
            *sample *= 18.0;
        }
        let output = render(&mut device, &input, 480);
        // ⚠ Everything that leaves before the look-ahead window opens is the
        // quiet tone, untouched.
        let untouched_until = onset - lookahead - 2;
        let mut worst = 0.0_f64;
        for index in 1_000..untouched_until {
            worst = worst.max((output[index + latency] - input[index]).abs());
        }
        assert!(
            worst < 1e-6,
            "the limiter moved a quiet tone by {worst:.5} before the peak was in sight"
        );
        // ⚠ And the peak itself is held — as a TRUE peak, measured by an
        // oversampler of its own as a meter would. ⛔ The sample values alone
        // prove nothing here: the limiter's last line is a clamp at the
        // ceiling, so every sample is under it whatever the gain did.
        let mut meter = Oversampler::new(8, 480);
        let mut true_peak = 0.0_f64;
        let mut held = output[onset + latency..].to_vec();
        for chunk in held.chunks_mut(480) {
            let _ = meter.run(chunk, |over| {
                for sample in over.iter() {
                    true_peak = true_peak.max(sample.abs());
                }
            });
        }
        let true_peak_db = level::to_db(true_peak);
        assert!(
            true_peak_db < -0.9,
            "the held peak reached {true_peak_db:.2} dBTP against a -1 dBTP ceiling"
        );
    }

    #[test]
    fn the_limiter_declares_its_latency_at_every_oversampling_setting() {
        // ⛔ **The look-ahead, at every setting** — since TASK-411 the detector
        // is the BS.1770 meter's interpolator at each factor, and its six
        // samples sit inside the look-ahead (before it, a different oversampler
        // at each setting added 0, 16, 24 or 28). Declared against measured at
        // all four, at the host's own period.
        for choice in 0..4_u8 {
            let mut device = registry::build("limiter", GATE_RATE, 512).expect("built");
            device.set_param(limiter::OVERSAMPLE, f64::from(choice));
            device.set_param(limiter::GAIN, 12.0);
            let declared = device.latency_samples() as usize;
            let mut input = vec![0.0_f64; 8_192];
            input[1_000] = 1.0;
            let output = render(device.as_mut(), &input, 441);
            let (peak, _) = output
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .expect("an output");
            assert_eq!(
                peak - 1_000,
                declared,
                "at oversampling choice {choice} the limiter declared {declared}"
            );
        }
    }

    #[test]
    fn the_oversample_selector_chooses_how_the_true_peak_is_measured() {
        // ⛔ **CRD10 — the selector's branch was EMPTY.** Every setting
        // measured at 8×. At 1× the limiter reads the samples alone, and a
        // quarter-rate sine at 45° — samples at 0.707 of a peak that is
        // between them — goes past the ceiling by three decibels between the
        // samples. At 8× it does not.
        let spec = registry::find("limiter").expect("in the roster");
        let inter_sample_peak = |choice: f64| -> f64 {
            let mut device = Limiter::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(limiter::CEILING, -6.0);
            device.set_param(limiter::OVERSAMPLE, choice);
            let input: Vec<f64> = (0..24_000)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase =
                        core::f64::consts::FRAC_PI_2 * n as f64 + core::f64::consts::FRAC_PI_4;
                    0.9 * phase.sin()
                })
                .collect();
            let mut output = render(&mut device, &input, 480);
            // ⚠ Measured by an oversampler of its own, as a meter would.
            let mut meter = Oversampler::new(8, 480);
            let mut peak = 0.0_f64;
            for chunk in output[8_000..].chunks_mut(480) {
                let _ = meter.run(chunk, |over| {
                    for sample in over.iter() {
                        peak = peak.max(sample.abs());
                    }
                });
            }
            level::to_db(peak)
        };
        let measured_at_one = inter_sample_peak(0.0);
        let measured_at_eight = inter_sample_peak(3.0);
        assert!(
            measured_at_eight < -5.8,
            "at 8x the true peak reached {measured_at_eight:.2} dBTP against a -6 ceiling"
        );
        assert!(
            measured_at_one > measured_at_eight + 1.5,
            "1x and 8x measured the same thing ({measured_at_one:.2} and {measured_at_eight:.2} dBTP)"
        );
    }
}
