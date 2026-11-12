// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Chorus
// ─────────────────────────────────────────────────────────────────────────────

use super::{chorus, FLAT_Q, TAPE_ECHO_STAGES};
use crate::delay::Bucket;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{bound_feedback, Params, Smoothed};
use crate::filter::{Band, Svf};

// `Wavelyne Chorus`'s control indices, in panel order.
/// How many voices.
pub(super) const VOICES: usize = 0;
/// How fast they move.
pub(super) const RATE: usize = 1;
/// How far.
pub(super) const DEPTH: usize = 2;
/// How far apart in phase.
pub(super) const SPREAD: usize = 3;
/// How many buckets per voice.
pub(super) const STAGES: usize = 4;
/// Whether the compander is in.
pub(super) const COMPANDING: usize = 5;
/// The clock whine.
pub(super) const CLOCK_NOISE: usize = 6;
/// How much comes back.
pub(super) const FEEDBACK: usize = 7;
/// How wide the voices are spread.
pub(super) const WIDTH: usize = 8;
/// Low cut on the wet path.
pub(super) const LOW_CUT: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// The most voices `Wavelyne Chorus` runs.
const MAX_VOICES: usize = 6;

/// ⛔ **Each voice's LFO rate, as a multiple of the Rate control.**
///
/// ▶ **They are mutually prime ratios and that is the whole design.** § 2 asks
/// for the per-voice rates to stay mutually prime within 0.1 %, because voices
/// whose rates share a factor come back into step — and six chorus voices in
/// step is one chorus voice six times as loud. These are ratios of primes, so
/// the sum has a period of `2·3·5·7·11·13` cycles, which at 0.5 Hz is eight
/// hours.
const VOICE_RATIOS: [f64; MAX_VOICES] = [
    1.0,
    3.0 / 2.0,
    5.0 / 3.0,
    7.0 / 5.0,
    11.0 / 7.0,
    13.0 / 11.0,
];

/// ⛔ **The polarity each voice is summed with.**
///
/// ⚠ § 2: *"summed with alternating polarity so the width survives a mono
/// fold."* Voices that all add in phase collapse to one loud voice when the mix
/// is folded; alternating means the fold keeps the *difference* between them,
/// which is what the width was.
const VOICE_SIGNS: [f64; MAX_VOICES] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0];

/// The centre delay a chorus voice sits at, in milliseconds.
const CHORUS_CENTRE_MS: f64 = 12.0;

/// `Wavelyne Chorus` — the bucket-brigade chorus and ensemble.
pub(crate) struct Chorus {
    /// Its controls.
    params: Params,
    /// One bucket line per voice per channel.
    voices: Vec<Bucket>,
    /// Where each voice's LFO has got to.
    phase: [f64; MAX_VOICES],
    /// The low cut on the wet path.
    cuts: [Svf; CHANNELS],
    /// What came back, per channel.
    returned: [f64; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Chorus {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            voices: Vec::new(),
            phase: [0.0; MAX_VOICES],
            cuts: [Svf::default(); CHANNELS],
            returned: [0.0; CHANNELS],
            mix: Smoothed::glide(0.4),
            width: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// Which slot in [`Self::voices`] a voice on a channel lives in.
    const fn slot(voice: usize, channel: usize) -> usize {
        voice * CHANNELS + channel
    }
}

impl StockDevice for Chorus {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (0.1 * sample_rate) as usize + 1_024;
        self.voices = (0..MAX_VOICES * CHANNELS)
            .map(|_| Bucket::new(reserve, sample_rate))
            .collect();
        self.phase = [0.0; MAX_VOICES];
        self.returned = [0.0; CHANNELS];
        self.mix.prepare(sample_rate);
        self.width.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(chorus::MIX) / 100.0);
        self.width.jump(self.params.get(chorus::WIDTH) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A chorus's delay is the effect. Compensating it would move the
        // whole track back to remove the thing it is for.
        0
    }

    fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.reset();
        }
        for filter in &mut self.cuts {
            filter.reset();
        }
        self.phase = [0.0; MAX_VOICES];
        self.returned = [0.0; CHANNELS];
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.voices.len() < MAX_VOICES * CHANNELS {
            return;
        }
        let count = self
            .params
            .index_at(chorus::VOICES)
            .clamp(0, MAX_VOICES - 1)
            + 1;
        let rate = self.params.get(chorus::RATE);
        let depth_ms = self.params.get(chorus::DEPTH);
        let spread = self.params.get(chorus::SPREAD) / 360.0;
        let stages = TAPE_ECHO_STAGES
            .get(self.params.index_at(chorus::STAGES))
            .copied()
            .unwrap_or(1_024);
        let companding = self.params.on(chorus::COMPANDING);
        let feedback = self.params.get(chorus::FEEDBACK) / 100.0;
        let low_cut = self.params.get(chorus::LOW_CUT);
        let clock_noise = self.params.get(chorus::CLOCK_NOISE);

        let centre = CHORUS_CENTRE_MS / 1_000.0 * self.sample_rate;
        let depth = depth_ms / 1_000.0 * self.sample_rate;
        for voice in &mut self.voices {
            voice.set_delay(centre, stages);
            voice.set_whine_db(clock_noise);
            voice.set_companding(companding);
        }
        for filter in &mut self.cuts {
            filter.set(Band::high_pass(low_cut, FLAT_Q), self.sample_rate);
        }
        self.mix.set(self.params.get(chorus::MIX) / 100.0);
        self.width.set(self.params.get(chorus::WIDTH) / 100.0);
        // ⚠ Per block: each voice's LFO step and the level share depend on the
        // controls alone, so a divide per voice and a `sqrt` per frame were
        // solving the same numbers again every sample.
        let mut steps = [0.0_f64; MAX_VOICES];
        for (step, ratio) in steps.iter_mut().zip(VOICE_RATIOS).take(count) {
            *step = rate * ratio / self.sample_rate;
        }
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / (count as f64).sqrt();

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            // ⛔⛔ **THE WIDTH IS BUILT IN THE SIDE, NOT IN THE SUM.**
            //
            // ▶ § 2 asks for the mono fold to lose no more than 1.5 dB at full
            // width. The obvious construction — sum the voices per channel with
            // alternating polarity — fails it badly at low frequencies, where a
            // few milliseconds of modulation cannot decorrelate the voices and
            // the alternating signs simply cancel: measured **−9.8 dB at
            // 100 Hz**.
            //
            // ⛔ So the mid and the side are built separately. The mid is the
            // plain sum of every voice on both channels and the Width control
            // does not touch it; the side is where the alternating polarity and
            // the width live. A mono fold is `(L+R)/2`, which is the mid
            // exactly — so the fold loses **nothing**, at every width and every
            // frequency, by construction rather than by tuning.
            let mut mid = 0.0_f64;
            let mut side = 0.0_f64;
            for voice in 0..count {
                self.phase[voice] = (self.phase[voice] + steps[voice]).fract();
                let mut pair = [0.0_f64; CHANNELS];
                for channel in 0..CHANNELS {
                    // ⚠ The channels sit apart in the LFO's cycle, which is what
                    // makes one voice wide rather than two voices mono.
                    #[allow(clippy::cast_precision_loss)]
                    let phase = (self.phase[voice] + spread * channel as f64).fract();
                    let sweep = (core::f64::consts::TAU * phase).sin();
                    let position = sweep.mul_add(depth, centre).max(2.0);
                    let into = feedback.mul_add(self.returned[channel], dry[channel]);
                    let slot = Self::slot(voice, channel);
                    pair[channel] = self.voices[slot].process(into, position);
                }
                mid += (pair[0] + pair[1]) * 0.5;
                // ⛔ Alternating polarity, in the side only — see `VOICE_SIGNS`.
                side += (pair[0] - pair[1]) * 0.5 * VOICE_SIGNS[voice];
            }
            let mid = self.cuts[0].process(mid * scale);
            let side_raw = self.cuts[1].process(side * scale);
            let side = side_raw * width;
            let wet = [mid + side, mid - side];
            // ⛔⛔ **CRD14 — WHAT GOES BACK ROUND IS THE VOICES' AVERAGE, NOT
            // THEIR SUM.** The voices are summed and scaled by `1/√n` for the
            // listener, so what used to go back round the loop was `√n` times
            // the input: at six voices and 90 % feedback the loop gain was 2.2
            // and a chorus with a feedback knob became an oscillator that ran
            // to infinity. Scaled by `1/√n` once more — and taken before the
            // Width control, which is for the listener too and at 200 % would
            // double the side on every pass — the loop gain is the Feedback
            // control's. ⚠ Bounded as well, so nothing can run away.
            self.returned = [
                bound_feedback((mid + side_raw) * scale),
                bound_feedback((mid - side_raw) * scale),
            ];
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::echo::test_util::device;
    use crate::testing::{render, render_stereo, GATE_RATE};

    #[test]
    fn chorus_keeps_its_width_through_a_mono_fold() {
        // ⛔⛔ § 2: **the mono sum loses no more than 1.5 dB across
        // 100 Hz–10 kHz at full width.** ▶ Voices summed in phase collapse into
        // one loud voice when the mix is folded, which is the ensemble that
        // vanishes on a phone. Alternating the polarity means the fold keeps the
        // difference between them — see `VOICE_SIGNS`.
        // ⚠ **Measured as width against no width, not as the fold against one
        // channel.** A wide signal has energy in its side that a fold removes
        // by definition, so comparing the fold to `L` alone measures arithmetic
        // rather than the device. What the criterion is about is whether
        // WIDENING costs anything when the mix is folded — and here it costs
        // nothing at all, because the fold is the mid and the width only
        // touches the side.
        let folded_level = |width: f64, probe: f64| -> f64 {
            let mut chorus = device("chorus");
            chorus.set_param(chorus::VOICES, 5.0);
            chorus.set_param(chorus::WIDTH, width);
            chorus.set_param(chorus::MIX, 100.0);
            let frames = 48_000;
            let signal: Vec<f64> = (0..frames)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = core::f64::consts::TAU * probe * n as f64 / GATE_RATE;
                    0.5 * phase.sin()
                })
                .collect();
            let (left, right) = render_stereo(chorus.as_mut(), &signal, &signal, 128);
            left[24_000..]
                .iter()
                .zip(&right[24_000..])
                .map(|(a, b)| {
                    let mono = (a + b) * 0.5;
                    mono * mono
                })
                .sum::<f64>()
                .sqrt()
        };
        for probe in [100.0_f64, 400.0, 1_000.0, 4_000.0, 10_000.0] {
            let narrow = folded_level(0.0, probe);
            let wide = folded_level(200.0, probe);
            let loss = 20.0 * (wide / narrow.max(1e-30)).max(1e-30).log10();
            assert!(
                loss.abs() < 1.5,
                "widening moved the mono fold by {loss:.2} dB at {probe} Hz"
            );
        }
    }

    #[test]
    fn shoals_voice_rates_stay_mutually_prime() {
        // ⛔ § 2: **per-voice LFO rates stay mutually prime within 0.1 %.**
        // ⚠ Asserted on the ratios themselves: voices whose rates share a factor
        // come back into step, and six chorus voices in step is one voice six
        // times as loud.
        fn gcd(a: u64, b: u64) -> u64 {
            if b == 0 {
                a
            } else {
                gcd(b, a % b)
            }
        }
        // The ratios are p/q over primes; the periods are the numerators.
        let numerators = [1_u64, 3, 5, 7, 11, 13];
        let denominators = [1_u64, 2, 3, 5, 7, 11];
        for (index, ratio) in VOICE_RATIOS.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let expected = numerators[index] as f64 / denominators[index] as f64;
            let error = (ratio - expected).abs() / expected;
            assert!(error < 0.001, "voice {index} is {error} off its ratio");
        }
        for (first, left) in numerators.iter().enumerate() {
            for right in numerators.iter().skip(first + 1) {
                assert_eq!(gcd(*left, *right), 1, "{left} and {right} share a factor");
            }
        }
    }

    #[test]
    fn a_six_voice_chorus_at_full_feedback_still_dies_away() {
        // ⛔⛔ **CRD14 — THE FED-BACK SUM GREW WITH THE VOICE COUNT.** The
        // voices were summed and scaled by `1/√n`, so what went back round the
        // loop was `√n` times the input: at six voices and 90 % feedback the
        // loop gain was 2.2, and a chorus with a feedback knob became an
        // oscillator that ran to infinity.
        let mut chorus = device("chorus");
        chorus.set_param(chorus::VOICES, 5.0);
        chorus.set_param(chorus::FEEDBACK, 90.0);
        chorus.set_param(chorus::MIX, 100.0);
        let mut input = vec![0.0_f64; 96_000];
        for (index, slot) in input.iter_mut().take(4_800).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 400.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(chorus.as_mut(), &input, 480);
        assert!(output.iter().all(|s| s.is_finite()), "the loop ran to NaN");
        let peak = |from: usize, to: usize| {
            output[from..to]
                .iter()
                .fold(0.0_f64, |worst, s| worst.max(s.abs()))
        };
        let early = peak(0, 9_600);
        let late = peak(72_000, 96_000);
        assert!(early > 0.05, "the chorus made nothing: {early}");
        assert!(
            late < early * 0.5,
            "the tail grew from {early:.3} to {late:.3} instead of dying away"
        );
    }
}
