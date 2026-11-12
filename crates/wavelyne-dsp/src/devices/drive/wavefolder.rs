// ─────────────────────────────────────────────────────────────────────────────
// Fold
// ─────────────────────────────────────────────────────────────────────────────

use super::{wavefolder, DriveChannel, FACTORS, FLAT_Q, MAX_STAGES};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Coefficients, Svf};
use crate::level;
use crate::shaper::Curve;

/// The controls `Wavelyne Wavefolder` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct WavefolderSettings {
    /// How many stages.
    stages: usize,
    /// Input gain.
    drive: f64,
    /// How far each stage is biased.
    symmetry: f64,
    /// A constant added before the first stage.
    offset: f64,
    /// The gain between stages.
    stage_gain: f64,
    /// ⛔ The post filter's design, once a block for both channels.
    post: Coefficients,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
}

/// `Wavelyne Wavefolder` — the wavefolder.
pub(crate) struct Wavefolder {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Wavefolder`'s control indices, in panel order.
/// How many stages.
pub(super) const FOLDS: usize = 0;
/// Drive.
pub(super) const DRIVE: usize = 1;
/// Symmetry.
pub(super) const SYMMETRY: usize = 2;
/// Offset.
pub(super) const OFFSET: usize = 3;
/// Per-stage gain.
pub(super) const STAGE_GAIN: usize = 4;
/// The post filter's corner.
pub(super) const POST_FILTER: usize = 5;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// Output.
pub(super) const OUTPUT: usize = 8;

impl Wavefolder {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The controls, read once.
    fn settings(&self) -> WavefolderSettings {
        WavefolderSettings {
            stages: self.params.index_at(wavefolder::FOLDS).clamp(1, MAX_STAGES),
            drive: level::from_db(self.params.get(wavefolder::DRIVE)),
            symmetry: self.params.get(wavefolder::SYMMETRY),
            offset: self.params.get(wavefolder::OFFSET),
            stage_gain: level::from_db(self.params.get(wavefolder::STAGE_GAIN)),
            post: Band::low_pass(self.params.get(wavefolder::POST_FILTER), FLAT_Q)
                .coefficients(self.sample_rate),
            choice: self.params.index_at(wavefolder::OVERSAMPLE),
            mix: self.params.get(wavefolder::MIX) / 100.0,
        }
    }
}

impl DriveChannel {
    /// One channel of `Wavelyne Wavefolder`.
    fn fold(&mut self, lane: &mut [f64], set: WavefolderSettings, output: &mut Smoothed) {
        for shaper in &mut self.shapers {
            shaper.set_curve(Curve::Fold);
        }
        // ⚠ **Every stage rests somewhere different**, because each one's input
        // is the one before it at rest. Priming them all is what makes silence
        // in silence out at any Offset and Symmetry — and all four controls
        // move where they rest, so all four are the key.
        let key = (set.offset, set.symmetry, set.stages, set.stage_gain);
        if key != self.primed_at {
            let mut resting = set.offset;
            for shaper in self.shapers.iter_mut().take(set.stages) {
                shaper.prime(resting + set.symmetry * 0.25);
                resting = Curve::Fold.evaluate(resting + set.symmetry * 0.25) * set.stage_gain;
            }
            self.primed_at = key;
        }
        // The chain's resting output, subtracted below.
        let mut rest = set.offset;
        for _ in 0..set.stages {
            rest = Curve::Fold.evaluate(rest + set.symmetry * 0.25) * set.stage_gain;
        }

        self.filters[0].set_coefficients(set.post);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shapers = &mut self.shapers;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                let mut signal = sample.mul_add(set.drive, set.offset);
                for shaper in shapers.iter_mut().take(set.stages) {
                    // ⚠ Symmetry biases each stage differently, which is what
                    // makes a cascade of folds interesting rather than a
                    // higher-frequency version of one.
                    signal = shaper.process(signal + set.symmetry * 0.25) * set.stage_gain;
                }
                *sample = signal - rest;
            }
        });
        self.block_dc(lane);

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let wet = self.filters[0].process(*sample) * output.advance();
            *sample = set.mix.mul_add(wet - dry, *dry);
        }
    }
}

impl StockDevice for Wavefolder {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 5.0);
            channel.filters[0] = Svf::new(Band::low_pass(20_000.0, FLAT_Q), sample_rate);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(wavefolder::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.channels[0]
            .oversamplers
            .latency(self.params.index_at(wavefolder::OVERSAMPLE))
            .round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let set = self.settings();
        self.output
            .set(level::from_db(self.params.get(wavefolder::OUTPUT)));
        // ⚠ One glide for both channels — see `Clipper::process`.
        let from = self.output;
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            let mut output = from;
            channel.fold(lane, set, &mut output);
            self.output = output;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, sine, GATE_RATE};

    #[test]
    fn a_wavefolder_makes_more_harmonics_the_more_stages_it_runs() {
        // ⛔ `Wavelyne Wavefolder`'s realism gate as a property: six folds on a 220 Hz sine
        // produce far more harmonic content than one.
        let spec = registry::find("wavefolder").expect("in the roster");
        let harmonics = |stages: f64| {
            let mut device = Wavefolder::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(wavefolder::FOLDS, stages);
            device.set_param(wavefolder::DRIVE, 12.0);
            // ⚠ Stage gain is what makes a cascade a cascade: `fold(x)` is the
            // identity for |x| <= 1, so a second stage at unity sees an
            // already-folded signal and passes it straight through.
            device.set_param(wavefolder::STAGE_GAIN, 6.0);
            let input = sine(220.0, 0.5, 32_768, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let settled = &output[8_192..];
            let fundamental = crate::testing::magnitude_at(settled, 220.0, GATE_RATE);
            let mut count = 0;
            for harmonic in 2..40 {
                let level =
                    crate::testing::magnitude_at(settled, 220.0 * f64::from(harmonic), GATE_RATE);
                if level > fundamental * 0.01 {
                    count += 1;
                }
            }
            count
        };
        assert!(
            harmonics(6.0) > harmonics(1.0),
            "six folds made no more harmonics than one"
        );
    }
}
