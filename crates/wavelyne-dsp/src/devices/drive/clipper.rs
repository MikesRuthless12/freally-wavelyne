// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Clipper
// ─────────────────────────────────────────────────────────────────────────────

use super::{clipper, DriveChannel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::level;
use crate::shaper::Curve;

/// `Wavelyne Clipper`'s oversampling selector offers 2× as well as the shared three.
const CLIPPER_FACTORS: [usize; 4] = [2, 4, 8, 16];

/// The controls `Wavelyne Clipper` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct ClipperSettings {
    /// Input gain into the shaper.
    drive: f64,
    /// Where it clips.
    ceiling: f64,
    /// Asymmetry.
    bias: f64,
    /// Which analytic knee.
    curve: Curve,
    /// Which prepared oversampler.
    choice: usize,
    /// Listen to what was removed.
    delta: bool,
    /// Dry/wet.
    mix: f64,
}

/// `Wavelyne Clipper` — the oversampled clipper.
pub(crate) struct Clipper {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [DriveChannel; CHANNELS],
    /// Output, smoothed. ⚠ Shared: it is a design number, not a signal one.
    output: Smoothed,
    /// The block size it was prepared for.
    max_block: usize,
}

// `Wavelyne Clipper`'s control indices, in panel order.
/// Drive.
pub(super) const DRIVE: usize = 0;
/// The ceiling it clips at.
pub(super) const CEILING: usize = 1;
/// Which analytic knee.
pub(super) const KNEE: usize = 2;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 3;
/// Asymmetry.
pub(super) const BIAS: usize = 4;
/// Listen to what was removed.
pub(super) const DELTA: usize = 5;
/// Dry/wet.
pub(super) const MIX: usize = 6;
/// Output.
pub(super) const OUTPUT: usize = 7;

/// `Wavelyne Clipper`'s four knees, in its selector's order.
const CLIPPER_KNEES: [Curve; 4] = [Curve::HardClip, Curve::Cubic, Curve::Tanh, Curve::Arctan];

impl Clipper {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::glide(1.0),
            max_block: 512,
        }
    }

    /// The controls, read once.
    fn settings(&self) -> ClipperSettings {
        ClipperSettings {
            drive: level::from_db(self.params.get(clipper::DRIVE)),
            ceiling: level::from_db(self.params.get(clipper::CEILING)),
            bias: self.params.get(clipper::BIAS),
            curve: CLIPPER_KNEES
                .get(self.params.index_at(clipper::KNEE))
                .copied()
                .unwrap_or(Curve::HardClip),
            choice: self.params.index_at(clipper::OVERSAMPLE),
            delta: self.params.on(clipper::DELTA),
            mix: self.params.get(clipper::MIX) / 100.0,
        }
    }
}

impl DriveChannel {
    /// One channel of `Wavelyne Clipper`.
    fn clipper(&mut self, lane: &mut [f64], set: ClipperSettings, output: &mut Smoothed) {
        self.shapers[0].set_curve(set.curve);
        // ⛔ The bias's own output is subtracted, so silence in is silence out
        // at every setting — and the shaper's history is primed there, or the
        // first sample after a bias move is half full scale of click.
        let key = (set.bias, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(set.bias);
            self.primed_at = key;
        }
        let rest = set.curve.evaluate(set.bias) * set.ceiling;

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shaper = &mut self.shapers[0];
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                let driven = sample.mul_add(set.drive, set.bias);
                *sample = shaper.process(driven).mul_add(set.ceiling, -rest);
            }
        });
        self.block_dc(lane);

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let wet = *sample * output.advance();
            *sample = if set.delta {
                dry - wet
            } else {
                set.mix.mul_add(wet - dry, *dry)
            };
        }
    }
}

impl StockDevice for Clipper {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.max_block = max_block.max(1);
        for channel in &mut self.channels {
            channel.prepare(&CLIPPER_FACTORS, sample_rate, self.max_block, 5.0);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(clipper::OUTPUT)));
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
            .latency(self.params.index_at(clipper::OVERSAMPLE))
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
            .set(level::from_db(self.params.get(clipper::OUTPUT)));
        // ⚠ The same glide for both channels: each runs a copy from where the
        // block starts — two advances of one smoother would move it at twice
        // the rate its time says.
        let from = self.output;
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            let mut output = from;
            channel.clipper(lane, set, &mut output);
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
    fn the_oversampling_control_changes_the_latency_it_reports() {
        // ⚠ A factor knob that did not move the reported figure would be a
        // device whose compensation is right at one setting only.
        let spec = registry::find("clipper").expect("in the roster");
        let mut device = Clipper::new(spec);
        device.prepare(GATE_RATE, 512);
        let mut seen = Vec::new();
        for choice in 0..4 {
            device.set_param(clipper::OVERSAMPLE, f64::from(choice));
            seen.push(device.latency_samples());
        }
        for pair in seen.windows(2) {
            assert!(pair[1] > pair[0], "the factors reported {seen:?}");
        }
    }

    #[test]
    fn a_clipper_holds_its_ceiling() {
        let spec = registry::find("clipper").expect("in the roster");
        let mut device = Clipper::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(clipper::DRIVE, 18.0);
        device.set_param(clipper::CEILING, -6.0);
        let input = sine(500.0, 0.8, 16_384, GATE_RATE);
        let output = render(&mut device, &input, 128);
        let ceiling = level::from_db(-6.0);
        let worst = output[2_000..]
            .iter()
            .fold(0.0_f64, |acc, sample| acc.max(sample.abs()));
        // ⛔ **A clipper is not a limiter, and the overshoot is physics.**
        // Clipping makes a waveform with corners; band-limiting it back to the
        // base rate rings, and the ring overshoots by a few per cent. That is
        // true of every oversampled clipper ever made, it is exactly why
        // `Wavelyne Limiter` exists and measures TRUE peak, and a test demanding
        // otherwise would be demanding aliasing instead.
        assert!(
            worst <= ceiling * 1.15,
            "it let {worst} through against {ceiling}"
        );
        assert!(
            worst > ceiling * 0.9,
            "it did not reach its own ceiling: {worst}"
        );
    }
}
