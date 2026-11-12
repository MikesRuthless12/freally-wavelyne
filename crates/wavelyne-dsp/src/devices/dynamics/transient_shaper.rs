use super::{transient_shaper, Sidechain};
use crate::device::{Block, DeviceSpec, StockDevice};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::level;

/// `Wavelyne Transient Shaper` — the transient shaper.
pub(crate) struct TransientShaper {
    /// Its controls.
    params: Params,
    /// The fast envelope.
    fast: Follower,
    /// The slow envelope.
    slow: Follower,
    /// The sidechain high-pass.
    sidechain: Sidechain,
    /// Output, smoothed.
    output: Smoothed,
}

// `Wavelyne Transient Shaper`'s control indices, in panel order.
/// Attack shaping, in decibels either way.
pub(super) const ATTACK: usize = 0;
/// Sustain shaping.
pub(super) const SUSTAIN: usize = 1;
/// The fast envelope's time.
pub(super) const FAST_TIME: usize = 2;
/// The slow envelope's time.
pub(super) const SLOW_TIME: usize = 3;
/// Peak or RMS.
pub(super) const DETECT: usize = 4;
/// Sidechain high-pass.
pub(super) const SIDECHAIN_HPF: usize = 5;
/// Whether to guard against clipping.
pub(super) const CLIP_GUARD: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// Output.
pub(super) const OUTPUT: usize = 8;

impl TransientShaper {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            fast: Follower::new(Detection::Peak, 0.003, 0.003, 48_000.0),
            slow: Follower::new(Detection::Peak, 0.12, 0.12, 48_000.0),
            sidechain: Sidechain::default(),
            output: Smoothed::glide(1.0),
        }
    }
}

impl StockDevice for TransientShaper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.fast = Follower::new(Detection::Peak, 0.003, 0.003, sample_rate);
        self.slow = Follower::new(Detection::Peak, 0.12, 0.12, sample_rate);
        self.sidechain.set(20.0, None, sample_rate);
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(transient_shaper::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        self.fast.reset();
        self.slow.reset();
        self.sidechain.reset();
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let attack = self.params.get(transient_shaper::ATTACK);
        let sustain = self.params.get(transient_shaper::SUSTAIN);
        let mix = self.params.get(transient_shaper::MIX) / 100.0;
        let guard = self.params.on(transient_shaper::CLIP_GUARD);
        let detection = if self.params.index_at(transient_shaper::DETECT) == 0 {
            Detection::Peak
        } else {
            Detection::Rms
        };
        let rate = block.context.sample_rate;
        let fast_s = self.params.get(transient_shaper::FAST_TIME) / 1_000.0;
        let slow_s = self.params.get(transient_shaper::SLOW_TIME) / 1_000.0;
        self.fast.set_detection(detection);
        self.slow.set_detection(detection);
        self.fast.set_times(fast_s, fast_s, rate);
        self.slow.set_times(slow_s, slow_s, rate);
        self.sidechain
            .set(self.params.get(transient_shaper::SIDECHAIN_HPF), None, rate);
        self.output
            .set(level::from_db(self.params.get(transient_shaper::OUTPUT)));

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let output = self.output.advance();
            let inputs = [left[index], right[index]];
            // ⛔ Linked, like every detector in this module: a transient shaper
            // that moved one side more than the other would smear the image on
            // every hit. ⛔ Filtered per channel, then rectified (CRD9).
            let sensed = self.sidechain.sense(inputs);
            let fast = self.fast.process(sensed);
            let slow = self.slow.process(sensed);

            // ⛔ **Threshold-free and level-independent**, which is the row's
            // claim and the reason this is not a compressor with the knobs
            // renamed. The difference between two envelopes is a *ratio*, so a
            // quiet transient and a loud one get the same treatment.
            let ratio = if slow > 1e-9 { fast / slow } else { 1.0 };
            let transient = (ratio - 1.0).clamp(-1.0, 1.0);
            let body = (1.0 - ratio).clamp(-1.0, 1.0);
            let gain_db = attack.mul_add(transient, sustain * body);
            let gain = level::from_db(gain_db);
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let input = inputs[channel];
                let mut wet = input * gain;
                if guard {
                    // ⚠ Not a limiter, a guard: it stops the shaper from making
                    // a sample bigger than full scale, and the panel says so.
                    wet = wet.clamp(-1.0, 1.0);
                }
                lane[index] = mix.mul_add(wet - input, input) * output;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, sine, GATE_RATE};

    #[test]
    fn a_transient_shaper_is_level_independent() {
        // ⛔ `Wavelyne Transient Shaper`'s realism gate: gain response varies under 0.3 dB across a
        // ±20 dB input sweep. A compressor with the knobs renamed would fail.
        let spec = registry::find("transient_shaper").expect("in the roster");
        let shaped = |amplitude: f64| {
            let mut device = TransientShaper::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(transient_shaper::ATTACK, 6.0);
            // A burst with a hard onset is what a transient shaper acts on.
            let mut input = vec![0.0; 4_000];
            input.extend(sine(400.0, amplitude, 8_000, GATE_RATE));
            let output = render(&mut device, &input, 128);
            let onset = crate::testing::magnitude_at(&output[4_000..4_400], 400.0, GATE_RATE);
            level::to_db(onset / amplitude)
        };
        let quiet = shaped(level::from_db(-30.0));
        let loud = shaped(level::from_db(-10.0));
        assert!(
            (quiet - loud).abs() < 0.3,
            "the shaping moved {:.3} dB with the level (quiet {quiet:.3}, loud {loud:.3})",
            (quiet - loud).abs()
        );
    }
}
