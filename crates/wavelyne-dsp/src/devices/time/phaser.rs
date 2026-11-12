use super::phaser;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;

/// ⛔ **One ladder of all-passes per channel, ONE LFO for both.**
///
/// ⚠ Two free-running LFOs would drift apart and turn a phaser into two
/// phasers; one LFO with a per-channel offset is how a stereo phaser is built,
/// and the offset arrives with the Stereo Offset control its row names.
#[derive(Clone, Copy, Debug)]
struct PhaserChannel {
    /// Up to twenty-four one-pole all-pass stages.
    stages: [Svf; 24],
    /// The feedback store.
    feedback_store: f64,
    /// The envelope follower, for the Envelope Amount control.
    follower: Follower,
}

/// `Wavelyne Phaser` — the phaser.
pub(crate) struct Phaser {
    /// Its controls.
    params: Params,
    /// One ladder per channel.
    channels: [PhaserChannel; CHANNELS],
    /// The LFO's phase, in turns. ⚠ Shared — see [`PhaserChannel`].
    phase: f64,
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

// `Wavelyne Phaser`'s control indices, in panel order.
/// How many stages.
pub(super) const STAGES: usize = 0;
/// LFO rate.
pub(super) const RATE: usize = 1;
/// LFO depth.
pub(super) const DEPTH: usize = 2;
/// Centre frequency.
pub(super) const CENTRE: usize = 3;
/// How far the notches spread.
pub(super) const SPREAD: usize = 4;
/// Resonant feedback.
pub(super) const FEEDBACK: usize = 5;
/// How much the input's envelope moves the centre.
pub(super) const ENVELOPE: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// Output.
pub(super) const OUTPUT: usize = 8;

impl Phaser {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: [PhaserChannel {
                stages: [Svf::default(); 24],
                feedback_store: 0.0,
                follower: Follower::new(Detection::Rms, 0.01, 0.1, 48_000.0),
            }; CHANNELS],
            phase: 0.0,
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Phaser {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        for channel in &mut self.channels {
            channel.follower = Follower::new(Detection::Rms, 0.01, 0.1, sample_rate);
            for stage in &mut channel.stages {
                *stage = Svf::new(
                    Band {
                        shape: crate::filter::Shape::AllPass,
                        freq_hz: 900.0,
                        q: 0.5,
                        gain_db: 0.0,
                    },
                    sample_rate,
                );
            }
        }
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(phaser::OUTPUT)));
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
        for channel in &mut self.channels {
            for stage in &mut channel.stages {
                stage.reset();
            }
            channel.feedback_store = 0.0;
            channel.follower.reset();
        }
        self.phase = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let count = self.params.index_at(phaser::STAGES).clamp(4, 24);
        let rate = self.params.get(phaser::RATE);
        let depth = self.params.get(phaser::DEPTH) / 100.0;
        let centre = self.params.get(phaser::CENTRE);
        let spread = self.params.get(phaser::SPREAD);
        let feedback = self.params.get(phaser::FEEDBACK) / 100.0;
        let envelope_amount = self.params.get(phaser::ENVELOPE) / 100.0;
        let mix = self.params.get(phaser::MIX) / 100.0;
        self.output
            .set(level::from_db(self.params.get(phaser::OUTPUT)));
        let phase_step = rate / self.sample_rate;

        // ⛔ **How far above the sweep each stage sits** — a per-block table.
        // ⚠ It depends on the stage and the Spread control and nothing else, so
        // solving its `powf` per stage per sample was twenty-four of them a
        // frame for numbers that cannot change inside a block.
        let mut fan = [0.0_f64; 24];
        for (at, ratio) in fan.iter_mut().take(count).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let fraction = at as f64 / count.max(1) as f64;
            *ratio = 2.0_f64.powf(fraction * spread);
        }

        let frames = block.frames();
        let sample_rate = self.sample_rate;
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⚠ **One LFO, advanced once per frame.** Advancing it inside each
            // channel's loop would run it at twice the rate a producer set.
            self.phase = (self.phase + phase_step).fract();
            let lfo = (core::f64::consts::TAU * self.phase).sin();
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();

            for (which, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let channel = &mut self.channels[which];
                let dry = lane[index];
                let envelope = channel.follower.process(dry);
                // ⛔ **The notches move together**, which is what an all-pass
                // chain does and a bank of independent notches does not: one
                // sweep value sets the whole ladder and the spread fans them
                // across it.
                let sweep = depth.mul_add(lfo, envelope_amount * envelope.min(1.0));
                let base = centre * 2.0_f64.powf(sweep * spread * 0.5);

                // ⛔ Feedback taken BEFORE the last stage, per the row.
                let mut signal = feedback.mul_add(channel.feedback_store, dry);
                let mut before_last = signal;
                for (at, (stage, ratio)) in
                    channel.stages.iter_mut().zip(fan).take(count).enumerate()
                {
                    let freq = (base * ratio).clamp(20.0, 20_000.0);
                    stage.set(
                        Band {
                            shape: crate::filter::Shape::AllPass,
                            freq_hz: freq,
                            q: 0.5,
                            gain_db: 0.0,
                        },
                        sample_rate,
                    );
                    if at + 1 == count {
                        before_last = signal;
                    }
                    signal = stage.process(signal);
                }
                channel.feedback_store = before_last;
                lane[index] = mix.mul_add(signal - dry, dry) * output;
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
    fn a_phaser_moves_and_a_stopped_one_does_not() {
        // ⚠ **The control: a phaser whose LFO did nothing would still colour
        // the signal**, so "it changed the sound" is not the test. The output
        // has to change OVER TIME — which is the spread of its own level across
        // many short windows, not the difference between two of them. Two
        // windows can land on the same point of the sweep and read as static.
        let spec = registry::find("phaser").expect("in the roster");
        let movement = |rate: f64| {
            let mut device = Phaser::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(phaser::RATE, rate);
            device.set_param(phaser::DEPTH, 100.0);
            device.set_param(phaser::MIX, 50.0);
            let input = sine(700.0, 0.5, 192_000, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let levels: Vec<f64> = output[48_000..]
                .chunks(4_000)
                .map(|slice| crate::testing::magnitude_at(slice, 700.0, GATE_RATE))
                .collect();
            let high = levels.iter().copied().fold(0.0_f64, f64::max);
            let low = levels.iter().copied().fold(f64::MAX, f64::min);
            high - low
        };
        let moving = movement(2.0);
        let still = movement(0.01);
        assert!(
            moving > still + 0.01,
            "the LFO rate changed nothing (moving {moving:.4}, still {still:.4})"
        );
    }
}
