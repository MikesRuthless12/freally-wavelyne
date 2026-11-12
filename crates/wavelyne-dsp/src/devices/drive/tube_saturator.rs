// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Tube Saturator
// ─────────────────────────────────────────────────────────────────────────────

use super::{sag_pole, tube_saturator, DriveChannel, FACTORS};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Coefficients, Svf};
use crate::level;
use crate::shaper::Curve;

/// The controls `Wavelyne Tube Saturator` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct TubeSaturatorSettings {
    /// Input gain.
    drive: f64,
    /// Grid bias — the asymmetry.
    bias: f64,
    /// ⛔ The tone tilt's design — solved here, once a block, for both
    /// channels rather than once in each.
    tilt: Coefficients,
    /// How far the supply sags.
    sag_amount: f64,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// The sag envelope's per-sample coefficient.
    sag_pole: f64,
}

/// `Wavelyne Tube Saturator` — the valve stage.
pub(crate) struct TubeSaturator {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    pub(super) channels: [DriveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Tube Saturator`'s control indices, in panel order.
/// Drive.
pub(super) const DRIVE: usize = 0;
/// Grid bias — the asymmetry.
pub(super) const BIAS: usize = 1;
/// Tone tilt.
pub(super) const TONE_TILT: usize = 2;
/// Supply sag.
pub(super) const SAG: usize = 3;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 4;
/// Dry/wet.
pub(super) const MIX: usize = 5;
/// Output.
pub(super) const OUTPUT: usize = 6;

impl TubeSaturator {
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
    fn settings(&self) -> TubeSaturatorSettings {
        TubeSaturatorSettings {
            drive: level::from_db(self.params.get(tube_saturator::DRIVE)),
            bias: self.params.get(tube_saturator::BIAS) * 0.5,
            tilt: Band::high_shelf(900.0, 0.5, self.params.get(tube_saturator::TONE_TILT))
                .coefficients(self.sample_rate),
            sag_amount: self.params.get(tube_saturator::SAG) / 100.0,
            choice: self.params.index_at(tube_saturator::OVERSAMPLE),
            mix: self.params.get(tube_saturator::MIX) / 100.0,
            // ⚠ The 40 ms recovery constant the row names — ⛔ at the rate the
            // envelope RUNS, which is the oversampled one (SD24).
            sag_pole: sag_pole(
                0.040,
                self.sample_rate,
                self.params.index_at(tube_saturator::OVERSAMPLE),
            ),
        }
    }
}

impl DriveChannel {
    /// One channel of `Wavelyne Tube Saturator`.
    fn tube_saturator(
        &mut self,
        lane: &mut [f64],
        set: TubeSaturatorSettings,
        output: &mut Smoothed,
    ) {
        self.shapers[0].set_curve(Curve::Tanh);
        let key = (set.bias, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(set.bias);
            self.primed_at = key;
        }
        let rest = Curve::Tanh.evaluate(set.bias);
        self.filters[0].set_coefficients(set.tilt);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shaper = &mut self.shapers[0];
        let sag = &mut self.sag;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                // ⛔ **Supply sag: the drive falls as the stage draws current.**
                // That is what makes a valve stage feel dynamic rather than
                // merely distorted, and it is one envelope and one multiply.
                *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
                let sagged = set.drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
                let driven = sample.mul_add(sagged, set.bias);
                *sample = shaper.process(driven) - rest;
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

impl StockDevice for TubeSaturator {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 12.0);
            channel.filters[0] = Svf::new(Band::high_shelf(900.0, 0.5, 0.0), sample_rate);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(tube_saturator::OUTPUT)));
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
            .latency(self.params.index_at(tube_saturator::OVERSAMPLE))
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
            .set(level::from_db(self.params.get(tube_saturator::OUTPUT)));
        // ⚠ One glide for both channels — see `Clipper::process`.
        let from = self.output;
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            let mut output = from;
            channel.tube_saturator(lane, set, &mut output);
            self.output = output;
        }
    }
}
