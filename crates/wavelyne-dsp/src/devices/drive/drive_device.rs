// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Drive
// ─────────────────────────────────────────────────────────────────────────────

use super::{drive_device, sag_pole, DriveChannel, FACTORS, FLAT_Q};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::filter::{Band, Coefficients, Svf};
use crate::level;
use crate::shaper::Curve;

/// ⛔ **The class-AB crossover discontinuity**, as one function.
///
/// ⚠ **It is written once because the resting point has to go through it
/// too.** The stage is what a transistor pair has and a valve does not: a dead
/// band around zero that gets proportionally *worse* at low level, so it is
/// audible on a fade rather than on a peak. `Wavelyne Drive` subtracts its own resting
/// output so silence in is silence out at every bias — and the resting output
/// is only right if it is computed by the same function the signal takes.
fn crossover_stage(signal: f64, amount: f64) -> f64 {
    if amount <= 0.0 {
        return signal;
    }
    let dead = 0.05 * amount;
    if signal.abs() < dead {
        signal * 0.25
    } else {
        signal - dead * signal.signum() * 0.75
    }
}

/// ⛔ **The forward knee of each diode, in volts.**
///
/// ⚠ These are the measured figures `Wavelyne Drive`'s realism gate asserts — germanium
/// at 0.28 V, silicon at 0.65 V — and they are what makes the selector a
/// material rather than a flavour name. `None` is the transistor pair alone.
const DIODE_KNEES: [Option<f64>; 4] = [Some(0.65), Some(0.28), Some(1.8), None];

/// The controls `Wavelyne Drive` reads, once per block.
#[derive(Clone, Copy, Debug)]
struct DriveSettings {
    /// Input gain.
    drive: f64,
    /// Asymmetry.
    bias: f64,
    /// The selected diode's forward knee, if any.
    knee: Option<f64>,
    /// How wide the dead band is.
    crossover: f64,
    /// How far the supply sags.
    sag_amount: f64,
    /// ⛔ The tilt's design, once a block for both channels.
    tilt: Coefficients,
    /// ⛔ The low cut's design, likewise.
    low_cut: Coefficients,
    /// Which prepared oversampler.
    choice: usize,
    /// Dry/wet.
    mix: f64,
    /// The sag envelope's per-sample coefficient.
    sag_pole: f64,
}

/// `Wavelyne Drive` — the transistor and diode stage.
pub(crate) struct Drive {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    pub(super) channels: [DriveChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Drive`'s control indices, in panel order.
/// Drive.
pub(super) const DRIVE: usize = 0;
/// Asymmetry.
pub(super) const BIAS: usize = 1;
/// Which diode.
pub(super) const DIODE: usize = 2;
/// The class-AB crossover discontinuity.
pub(super) const CROSSOVER: usize = 3;
/// Supply sag.
pub(super) const SAG: usize = 4;
/// Tilt.
pub(super) const TILT: usize = 5;
/// Low cut.
pub(super) const LOW_CUT: usize = 6;
/// Oversampling factor.
pub(super) const OVERSAMPLE: usize = 7;
/// Dry/wet.
pub(super) const MIX: usize = 8;
/// Output.
pub(super) const OUTPUT: usize = 9;

impl Drive {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| DriveChannel::default()),
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }

    /// The forward knee currently selected, in volts. `None` for no diode.
    pub(crate) fn diode_knee(&self) -> Option<f64> {
        DIODE_KNEES
            .get(self.params.index_at(drive_device::DIODE))
            .copied()
            .flatten()
    }

    /// The controls, read once.
    fn settings(&self) -> DriveSettings {
        DriveSettings {
            drive: level::from_db(self.params.get(drive_device::DRIVE)),
            bias: self.params.get(drive_device::BIAS) * 0.4,
            knee: self.diode_knee(),
            crossover: self.params.get(drive_device::CROSSOVER) / 100.0,
            sag_amount: self.params.get(drive_device::SAG) / 100.0,
            tilt: Band::high_shelf(1_200.0, 0.5, self.params.get(drive_device::TILT))
                .coefficients(self.sample_rate),
            low_cut: Band::high_pass(self.params.get(drive_device::LOW_CUT), FLAT_Q)
                .coefficients(self.sample_rate),
            choice: self.params.index_at(drive_device::OVERSAMPLE),
            mix: self.params.get(drive_device::MIX) / 100.0,
            // ⛔ At the rate the envelope runs (SD24) — see `sag_pole`.
            sag_pole: sag_pole(
                0.030,
                self.sample_rate,
                self.params.index_at(drive_device::OVERSAMPLE),
            ),
        }
    }
}

impl DriveChannel {
    /// One channel of `Wavelyne Drive`.
    fn drive(&mut self, lane: &mut [f64], set: DriveSettings, output: &mut Smoothed) {
        self.shapers[0].set_curve(Curve::Cubic);
        // ⚠ **The crossover stage moves the resting point**, so what the diode
        // sees at rest is the biased signal AFTER it — not the bias. Priming at
        // the bias itself left `Wavelyne Drive` clicking out of silence whenever both
        // controls were up, and it was the only device in the batch that did.
        let resting_in = crossover_stage(set.bias, set.crossover);
        let resting = resting_in / set.knee.unwrap_or(1.0);
        let key = (resting, 0.0, 0, 0.0);
        if key != self.primed_at {
            self.shapers[0].prime(resting);
            self.primed_at = key;
        }
        let resting_out = set.knee.map_or(resting_in, |volts| {
            Curve::Cubic.evaluate(resting_in / volts) * volts
        });

        self.filters[0].set_coefficients(set.tilt);
        self.filters[1].set_coefficients(set.low_cut);

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.oversamplers.latency(set.choice).round() as usize;
        let frames = self.capture_dry(lane, latency);

        let shaper = &mut self.shapers[0];
        let sag = &mut self.sag;
        self.oversamplers.run(set.choice, lane, |over| {
            for sample in over.iter_mut() {
                *sag = set.sag_pole.mul_add(*sag - sample.abs(), sample.abs());
                let sagged = set.drive * (1.0 - set.sag_amount * *sag).clamp(0.2, 1.0);
                let mut signal = crossover_stage(sample.mul_add(sagged, set.bias), set.crossover);
                // ⚠ The shunt diodes: a knee at the material's own forward
                // voltage, above which the signal is held.
                if let Some(volts) = set.knee {
                    signal = shaper.process(signal / volts) * volts;
                }
                *sample = signal - resting_out;
            }
        });
        self.block_dc(lane);

        for (sample, dry) in lane.iter_mut().zip(&self.dry_scratch[..frames]) {
            // ⚠ Two statements, not one: `self.filters[1].process(self.filters[0]…)`
            // borrows the array mutably twice in one expression.
            let tilted = self.filters[0].process(*sample);
            let filtered = self.filters[1].process(tilted);
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let wet = filtered * output.advance();
            *sample = set.mix.mul_add(wet - dry, *dry);
        }
    }
}

impl StockDevice for Drive {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.prepare(&FACTORS, sample_rate, max_block.max(1), 5.0);
            channel.filters[0] = Svf::new(Band::high_shelf(1_200.0, 0.5, 0.0), sample_rate);
            channel.filters[1] = Svf::new(Band::high_pass(20.0, FLAT_Q), sample_rate);
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(drive_device::OUTPUT)));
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
            .latency(self.params.index_at(drive_device::OVERSAMPLE))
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
            .set(level::from_db(self.params.get(drive_device::OUTPUT)));
        // ⚠ One glide for both channels — see `Clipper::process`.
        let from = self.output;
        for (lane, channel) in block.lanes.iter_mut().zip(self.channels.iter_mut()) {
            let mut output = from;
            channel.drive(lane, set, &mut output);
            self.output = output;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::GATE_RATE;

    #[test]
    fn the_diode_knees_are_the_materials_the_row_names() {
        // ⛔ `Wavelyne Drive`'s realism gate: germanium at 0.28 V, silicon at 0.65 V. The
        // selector is a material rather than a flavour name.
        let spec = registry::find("drive").expect("in the roster");
        let mut device = Drive::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(drive_device::DIODE, 0.0);
        assert!((device.diode_knee().expect("silicon") - 0.65).abs() < 0.02);
        device.set_param(drive_device::DIODE, 1.0);
        assert!((device.diode_knee().expect("germanium") - 0.28).abs() < 0.02);
        device.set_param(drive_device::DIODE, 3.0);
        assert!(device.diode_knee().is_none());
    }
}
