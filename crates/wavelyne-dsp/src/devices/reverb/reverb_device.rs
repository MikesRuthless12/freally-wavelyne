// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Reverb
// ─────────────────────────────────────────────────────────────────────────────

use super::{reverb_device, widen, ReverbChannel};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;

// `Wavelyne Reverb`'s control indices, in panel order.
/// How big the space is.
pub(super) const SIZE: usize = 0;
/// How long the tail is.
pub(super) const DECAY: usize = 1;
/// The gap before the tail starts.
pub(super) const PREDELAY: usize = 2;
/// How smeared the input is.
pub(super) const DIFFUSION: usize = 3;
/// Where the tail's top starts coming off.
pub(super) const DAMPING: usize = 4;
/// How much longer the bass rings than the rest.
pub(super) const LOW_DECAY: usize = 5;
/// How much the lines wander.
pub(super) const MODULATION: usize = 6;
/// How wide the two taps are.
pub(super) const WIDTH: usize = 7;
/// Low cut on the wet path.
pub(super) const LOW_CUT: usize = 8;
/// High cut on the wet path.
pub(super) const HIGH_CUT: usize = 9;
/// Hold the tail.
pub(super) const FREEZE: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// `Wavelyne Reverb` — the algorithmic room and hall.
pub(crate) struct Reverb {
    /// Its controls.
    params: Params,
    /// The tank.
    tank: Fdn,
    /// The front and back ends, per channel.
    channels: [ReverbChannel; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Width, smoothed.
    width: Smoothed,
    /// Where the slow modulation has got to, in cycles.
    phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Reverb {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            tank: Fdn::new(48_000.0),
            channels: [ReverbChannel::new(48_000.0), ReverbChannel::new(48_000.0)],
            mix: Smoothed::glide(0.25),
            width: Smoothed::glide(1.0),
            phase: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Reverb {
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
        self.width.prepare(sample_rate);
        self.settle();
        self.phase = 0.0;
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(reverb_device::MIX) / 100.0);
        self.width
            .jump(self.params.get(reverb_device::WIDTH) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A pre-delay is not latency.** It is the gap a producer asked for
        // between the sound and its reflection, and compensating it would move
        // every other track back to remove exactly the thing that was set. The
        // wet path is late on purpose; the dry path is not late at all.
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
        let size = self.params.get(reverb_device::SIZE) / 20.0;
        self.tank.set_size(size);
        self.tank
            .set_decay(self.params.get(reverb_device::DECAY), self.sample_rate);
        self.tank.set_damping(
            self.params.get(reverb_device::DAMPING) * 1_000.0,
            self.sample_rate,
        );
        self.tank.set_low_decay(
            self.params.get(reverb_device::LOW_DECAY),
            250.0,
            self.sample_rate,
        );
        self.tank.set_frozen(self.params.on(reverb_device::FREEZE));

        let diffusion = self.params.get(reverb_device::DIFFUSION) / 100.0 * 0.85;
        let low_cut = self.params.get(reverb_device::LOW_CUT);
        let high_cut = self.params.get(reverb_device::HIGH_CUT);
        for channel in &mut self.channels {
            channel.set_diffusion(diffusion);
            channel.set_tone(low_cut, high_cut, self.sample_rate);
        }

        let predelay = self.params.get(reverb_device::PREDELAY) / 1_000.0 * self.sample_rate;
        // ⚠ Up to two samples of wander. More is a chorus on the tail, which is
        // a different device; less does not stop a long tail ringing.
        let modulation = self.params.get(reverb_device::MODULATION) / 100.0 * 2.0;
        let step = 0.7 / self.sample_rate;

        self.mix.set(self.params.get(reverb_device::MIX) / 100.0);
        self.width
            .set(self.params.get(reverb_device::WIDTH) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let width = self.width.advance();
            let dry = [left[index], right[index]];
            let into = [
                self.channels[0].feed_tank(dry[0], predelay),
                self.channels[1].feed_tank(dry[1], predelay),
            ];
            let out = self.tank.process(into, modulation, self.phase);
            self.phase = (self.phase + step).fract();
            let toned = [
                self.channels[0].out_of_tank(out[0]),
                self.channels[1].out_of_tank(out[1]),
            ];
            let wet = widen(toned, width);
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::reverb::test_util::reverb;
    use crate::registry;
    use crate::testing::{render, GATE_RATE};

    /// ⛔ **Energy per second of `device`'s answer to a 100 Hz burst**, for
    /// six seconds.
    fn bass_tail(device: &mut dyn StockDevice) -> Vec<f64> {
        let second = GATE_RATE as usize;
        let mut input = vec![0.0_f64; second * 6];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 100.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(device, &input, 480);
        output
            .chunks(second)
            .map(|chunk| chunk.iter().map(|s| s * s).sum::<f64>())
            .collect()
    }

    #[test]
    fn reverb_at_its_defaults_lets_a_bass_note_die_away() {
        // ⛔⛔ **CRD2, END TO END.** At its own defaults — Low Decay 1.2 —
        // `Wavelyne Reverb` fed a bass note back louder on every pass round the tank
        // and ran it to infinity. Nobody had to touch a control.
        let mut reverb = reverb("reverb");
        reverb.set_param(reverb_device::MIX, 100.0);
        let sums = bass_tail(reverb.as_mut());
        assert!(sums.iter().all(|sum| sum.is_finite()), "{sums:?}");
        for pair in sums.windows(2) {
            assert!(pair[1] < pair[0], "the tail grew: {sums:?}");
        }
    }

    /// ⛔ When a reverb's answer to an impulse first arrives, in seconds after
    /// it, at `rate`.
    fn first_arrival_s(type_id: &str, rate: f64, settings: &[(usize, f64)]) -> f64 {
        let mut device = registry::build(type_id, rate, 512).expect("built");
        for (index, value) in settings {
            device.set_param(*index, *value);
        }
        let context = crate::device::Context {
            sample_rate: rate,
            rolling: true,
            ..crate::device::Context::default()
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (impulse_at, frames) = ((rate * 0.25) as usize, (rate * 0.9) as usize);
        let block = 512;
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut at = 0;
        while at < frames {
            scratch.fill(0.0);
            if (at..at + block).contains(&impulse_at) {
                scratch[impulse_at - at] = 1.0;
                scratch[block + impulse_at - at] = 1.0;
            }
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..], &mut rest[..]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            if at > impulse_at {
                if let Some(offset) = scratch[..block].iter().position(|s| s.abs() > 1e-6) {
                    #[allow(clippy::cast_precision_loss)]
                    return (at + offset - impulse_at) as f64 / rate;
                }
            }
            at += block;
        }
        f64::INFINITY
    }

    #[test]
    fn a_long_pre_delay_is_a_long_pre_delay_at_every_rate() {
        // ⛔ **CRD20 — the pre-delay line was 32 768 samples at every rate.**
        // That is 680 ms at 48 kHz and 170 ms at 192 kHz, where the control
        // still offers 250: the top of its travel was silently clipped.
        for rate in [48_000.0, 192_000.0] {
            let short = first_arrival_s(
                "reverb",
                rate,
                &[(reverb_device::MIX, 100.0), (reverb_device::PREDELAY, 50.0)],
            );
            let long = first_arrival_s(
                "reverb",
                rate,
                &[
                    (reverb_device::MIX, 100.0),
                    (reverb_device::PREDELAY, 250.0),
                ],
            );
            assert!(
                ((long - short) - 0.2).abs() < 0.002,
                "at {rate} Hz, 200 ms more pre-delay moved the first arrival by {:.1} ms",
                (long - short) * 1_000.0
            );
        }
    }
}
