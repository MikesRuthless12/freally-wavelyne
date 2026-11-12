// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Plate
// ─────────────────────────────────────────────────────────────────────────────

use super::{plate, widen, ReverbChannel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;

// `Wavelyne Plate`'s control indices, in panel order.
/// How tight the sheet is — its brightness and mode spacing.
pub(super) const TENSION: usize = 0;
/// How big the sheet is.
pub(super) const SIZE: usize = 1;
/// How long it rings.
pub(super) const DECAY: usize = 2;
/// Where the top comes off.
pub(super) const DAMPING: usize = 3;
/// The gap before it starts.
pub(super) const PREDELAY: usize = 4;
/// Where on the sheet it is struck.
pub(super) const DRIVER: usize = 5;
/// How far apart the pickups are.
pub(super) const PICKUP_SPREAD: usize = 6;
/// How much the sheet wanders.
pub(super) const MODULATION: usize = 7;
/// Low cut.
pub(super) const LOW_CUT: usize = 8;
/// High cut.
pub(super) const HIGH_CUT: usize = 9;
/// Dry/wet.
pub(super) const MIX: usize = 10;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// `Wavelyne Plate` — the modelled plate.
///
/// ⚠ **A plate is not a room, and the difference is in the front end.** There
/// is no build-up: a plate is dense from the first millisecond, which is why the
/// diffusers run near their limit and the tank is short and bright.
pub(crate) struct Plate {
    /// Its controls.
    params: Params,
    /// The tank.
    tank: Fdn,
    /// The front and back ends, per channel.
    channels: [ReverbChannel; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Where the modulation has got to.
    phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Plate {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            tank: Fdn::new(48_000.0),
            channels: [ReverbChannel::new(48_000.0), ReverbChannel::new(48_000.0)],
            mix: Smoothed::glide(0.25),
            phase: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Plate {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        self.channels = [
            ReverbChannel::new(sample_rate),
            ReverbChannel::new(sample_rate),
        ];
        self.mix.prepare(sample_rate);
        self.settle();
        self.phase = 0.0;
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(plate::MIX) / 100.0);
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
        self.tank.reset();
        for channel in &mut self.channels {
            channel.reset();
        }
        self.phase = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        // ⚠ **A plate is small.** Even at its largest the lines are a fraction
        // of a hall's, which is what stops it sounding like a room.
        let tension = self.params.get(plate::TENSION);
        let size = self.params.get(plate::SIZE) / 8.0 * (1.4 - tension * 0.4);
        self.tank.set_size(size.clamp(0.25, 1.2));
        self.tank
            .set_decay(self.params.get(plate::DECAY), self.sample_rate);
        self.tank
            .set_damping(self.params.get(plate::DAMPING) * 1_000.0, self.sample_rate);
        // ⛔ **No low-decay tilt.** A plate's bass does NOT ring longer than its
        // top — that is a room's behaviour, and it is the single thing that
        // makes a plate emulation sound like a small hall instead.
        self.tank.set_low_decay(1.0, 250.0, self.sample_rate);

        // ⚠ Near the limit: a plate has no build-up to hear.
        let low_cut = self.params.get(plate::LOW_CUT);
        let high_cut = self.params.get(plate::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(0.78);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        let predelay = self.params.get(plate::PREDELAY) / 1_000.0 * self.sample_rate;
        let modulation = self.params.get(plate::MODULATION) / 100.0 * 1.5;
        let step = 1.1 / self.sample_rate;
        // ⛔ **Where it is struck decides how much of the input each side gets.**
        // ⚠ A driver off-centre feeds the two pickups unequally, which is where
        // a plate's stereo comes from — it has no two channels of its own.
        let driver = self.params.get(plate::DRIVER);
        let spread = self.params.get(plate::PICKUP_SPREAD) / 100.0;

        self.mix.set(self.params.get(plate::MIX) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let dry = [left[index], right[index]];
            let struck = (dry[0] + dry[1]) * 0.5;
            let into = [
                self.channels[0].feed_tank(struck * (1.0 - driver * 0.5), predelay),
                self.channels[1].feed_tank(struck * (1.0 + driver * 0.5), predelay),
            ];
            let out = self.tank.process(into, modulation, self.phase);
            self.phase = (self.phase + step).fract();
            let toned = [
                self.channels[0].out_of_tank(out[0]),
                self.channels[1].out_of_tank(out[1]),
            ];
            let wet = widen(toned, spread * 2.0);
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::reverb::test_util::reverb;
    use crate::level;
    use crate::testing::{render, GATE_RATE};

    #[test]
    fn a_plates_bass_does_not_outlast_its_top() {
        // ⛔ **The one thing that separates a plate from a small hall**, and the
        // reason `Wavelyne Plate` sets its low-decay tilt to unity rather than leaving
        // `Wavelyne Reverb`'s. A plate that rings longer in the bass sounds like a room,
        // which is the emulation everybody has heard and nobody wants.
        let mut device = reverb("plate");
        device.set_param(plate::DECAY, 3.0);
        device.set_param(plate::MIX, 100.0);

        let tail_at = |device: &mut dyn StockDevice, hz: f64| -> f64 {
            let frames = 48_000;
            let mut input = vec![0.0_f64; frames];
            for (index, slot) in input.iter_mut().take(2_400).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * hz * index as f64 / GATE_RATE;
                *slot = 0.5 * phase.sin();
            }
            let output = render(device, &input, 128);
            output[24_000..]
                .iter()
                .map(|sample| sample * sample)
                .sum::<f64>()
                .sqrt()
        };

        let bass = tail_at(device.as_mut(), 120.0);
        let mut fresh = reverb("plate");
        fresh.set_param(plate::DECAY, 3.0);
        fresh.set_param(plate::MIX, 100.0);
        let top = tail_at(fresh.as_mut(), 2_000.0);
        assert!(
            bass < top * 4.0,
            "the bass tail was {bass:.5} against a top of {top:.5}"
        );
    }

    #[test]
    fn where_the_plate_is_struck_decides_which_side_hears_it_first() {
        // ⛔ **CRD15 — Driver Position did nothing**, because the tank's two
        // outputs were the sum and difference of the same two lines: both
        // sides heard both inputs identically, however unequally they were
        // fed. With every line tapped, a driver off to one side is a plate
        // that answers from that side first.
        let balance = |driver: f64| -> f64 {
            let mut plate = reverb("plate");
            plate.set_param(plate::DRIVER, driver);
            plate.set_param(plate::MIX, 100.0);
            plate.set_param(plate::PREDELAY, 0.0);
            let mut input = vec![0.0_f64; 20_000];
            input[10_000] = 1.0;
            let (left, right) = crate::testing::render_stereo(plate.as_mut(), &input, &input, 480);
            let energy = |lane: &[f64]| lane[10_000..14_800].iter().map(|s| s * s).sum::<f64>();
            level::power_to_db(energy(&left) / energy(&right))
        };
        let struck_left = balance(-1.0);
        let struck_right = balance(1.0);
        assert!(
            (struck_left - struck_right).abs() > 3.0,
            "moving the driver end to end moved the early balance from {struck_left:.2} to {struck_right:.2} dB"
        );
    }
}
