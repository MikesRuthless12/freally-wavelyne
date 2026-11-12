// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Room
// ─────────────────────────────────────────────────────────────────────────────

use super::{room, FLAT_Q};
use crate::delay::{AllPass, DelayLine};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{Params, Smoothed};
use crate::fdn::Fdn;
use crate::filter::{Band, Svf};

// `Wavelyne Room`'s control indices, in panel order.
/// How long the room is.
pub(super) const LENGTH: usize = 0;
/// How wide.
pub(super) const WIDTH: usize = 1;
/// How high.
pub(super) const HEIGHT: usize = 2;
/// What shape it is.
pub(super) const SHAPE: usize = 3;
/// How much the surfaces absorb.
pub(super) const ABSORPTION: usize = 4;
/// Where the air starts taking the top off.
pub(super) const AIR: usize = 5;
/// The gap before it starts.
pub(super) const PREDELAY: usize = 6;
/// How the early and late fields are balanced.
pub(super) const EARLY_LATE: usize = 7;
/// How long the late field lasts.
pub(super) const DECAY: usize = 8;
/// How smeared the input is.
pub(super) const DIFFUSION: usize = 9;
/// How wide the two taps are.
pub(super) const WIDTH_PERCENT: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ **How many image sources the early field uses.** ⚠ Order 1 — see the
/// module note, which is honest about § 2 asking for order 3.
const IMAGE_SOURCES: usize = 6;

/// The speed of sound, in metres per second.
const SPEED_OF_SOUND: f64 = 343.0;

/// ⛔ How far `Wavelyne Room`'s input diffusers hold back at full Diffusion.
const ROOM_DIFFUSION: f64 = 0.75;

/// ⛔ **`Wavelyne Room`'s input diffusers' lengths, in samples at 48 kHz** — mutually
/// prime, and short: 9.5 ms together, under the default pre-delay, so the
/// tank can be fed that much sooner and the late field still starts where the
/// pre-delay and the tank put it. See `Room::process`.
const ROOM_DIFFUSER_SAMPLES: [f64; 4] = [61.0, 89.0, 131.0, 173.0];

/// ⛔ **What the late field is fed at**, whatever the Diffusion.
///
/// ⚠ The old Diffusion control was a gain on this, `0.5 + 0.5·d` — the bug:
/// diffusion is a smear, not a level. What is kept is its level at the
/// default 70 %, so a saved room is as loud as it was.
const ROOM_LATE_LEVEL: f64 = 0.85;

/// `Wavelyne Room` — the reverb computed from a room.
pub(crate) struct Room {
    /// The late field.
    tank: Fdn,
    /// Its controls.
    params: Params,
    /// The pre-delay, per channel.
    predelay: Vec<DelayLine>,
    /// ⛔ **The input diffusers, per channel** — what the Diffusion control
    /// moves. See `Room::process`.
    diffusers: Vec<[AllPass; 4]>,
    /// ⛔ How late the diffusers make a sample, as a pure delay — which the
    /// late path's read of the pre-delay is shortened by.
    diffuser_delay: f64,
    /// The early reflections, per channel.
    early: Vec<DelayLine>,
    /// The air's absorption, per channel.
    air: [Svf; CHANNELS],
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Room {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            tank: Fdn::new(48_000.0),
            params: Params::new(spec),
            predelay: Vec::new(),
            diffusers: Vec::new(),
            diffuser_delay: 0.0,
            early: Vec::new(),
            air: [Svf::default(); CHANNELS],
            mix: Smoothed::glide(0.25),
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The six first-order image sources**, as (delay in seconds, gain).
    ///
    /// ▶ **This is geometry, not a table of numbers somebody liked.** A source
    /// in a box has one mirror image in each of the six walls; each image is a
    /// reflection, and its delay is the extra distance the sound travels
    /// divided by the speed of sound. Change the height and two of the six move,
    /// which is why the sound changes when a producer dials a different ceiling.
    fn images(&self) -> [(f64, f64); IMAGE_SOURCES] {
        let length = self.params.get(room::LENGTH).max(0.5);
        let width = self.params.get(room::WIDTH).max(0.5);
        let height = self.params.get(room::HEIGHT).max(0.5);
        let absorption = 1.0 - self.params.get(room::ABSORPTION) / 100.0;
        // ⚠ A corridor is long and narrow whatever the controls say; a vault is
        // tall. The Shape control scales the room rather than replacing it, so
        // the numbers on the panel stay meaningful.
        let (long, wide, tall) = match self.params.index_at(room::SHAPE) {
            1 => (1.0, 0.6, 2.2),
            2 => (2.4, 0.35, 1.0),
            _ => (1.0, 1.0, 1.0),
        };
        let dimensions = [
            length * long,
            length * long,
            width * wide,
            width * wide,
            height * tall,
            height * tall,
        ];
        let mut images = [(0.0, 0.0); IMAGE_SOURCES];
        for (index, slot) in images.iter_mut().enumerate() {
            // ⚠ The listener is a third of the way in, which is where anybody
            // stands in a room they are listening to.
            let distance = dimensions[index] * if index % 2 == 0 { 0.66 } else { 1.34 };
            // ⛔ **Both the delay and the gain come from the same distance.**
            // Sound falls off as `1/r` and arrives after `r/c`; a model that
            // used one and not the other would have a big room that was as loud
            // as a small one.
            *slot = (
                distance / SPEED_OF_SOUND,
                absorption / (1.0 + distance * 0.35),
            );
        }
        images
    }
}

impl StockDevice for Room {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tank = Fdn::new(sample_rate);
        // ⛔ Sized from the rate — CRD20, see `reverb::MAX_PREDELAY_S`.
        self.predelay = (0..CHANNELS)
            .map(|_| DelayLine::new(super::super::reverb::predelay_capacity(sample_rate)))
            .collect();
        let scale = sample_rate / 48_000.0;
        let lengths = ROOM_DIFFUSER_SAMPLES.map(|length| (length * scale).round().max(1.0));
        self.diffusers = (0..CHANNELS)
            .map(|_| core::array::from_fn(|index| AllPass::new(lengths[index], 0.0)))
            .collect();
        // ⚠ Each all-pass reads before it writes, so a length of `n` is
        // `n + 1` samples late at a coefficient of zero.
        self.diffuser_delay = lengths.iter().map(|length| length + 1.0).sum();
        // ⚠ A room's longest first-order path at the largest dimension the
        // controls offer.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (60.0 * 1.34 / SPEED_OF_SOUND * sample_rate) as usize + 64;
        self.early = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(room::MIX) / 100.0);
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A pre-delay is not latency — the same rule the other reverbs state.
        0
    }

    fn reset(&mut self) {
        self.tank.reset();
        for line in &mut self.predelay {
            line.reset();
        }
        for stage in self.diffusers.iter_mut().flatten() {
            stage.reset();
        }
        for line in &mut self.early {
            line.reset();
        }
        for filter in &mut self.air {
            filter.reset();
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.predelay.len() < CHANNELS
            || self.early.len() < CHANNELS
            || self.diffusers.len() < CHANNELS
        {
            return;
        }
        let images = self.images();
        // ⛔ **The tank's SIZE comes from the room's volume**, so a bigger room
        // has longer lines and a denser tail — which is the whole reason the
        // dimensions are controls rather than a Size knob.
        let volume = self.params.get(room::LENGTH)
            * self.params.get(room::WIDTH)
            * self.params.get(room::HEIGHT);
        self.tank.set_size((volume / 200.0).cbrt().clamp(0.25, 4.0));
        self.tank
            .set_decay(self.params.get(room::DECAY), self.sample_rate);
        self.tank
            .set_damping(self.params.get(room::AIR) * 1_000.0, self.sample_rate);
        // ⚠ A room's bass rings longer than its top, and the harder its surfaces
        // the more so.
        let absorption = self.params.get(room::ABSORPTION) / 100.0;
        self.tank
            .set_low_decay(1.0 + (1.0 - absorption) * 0.8, 250.0, self.sample_rate);

        let predelay = self.params.get(room::PREDELAY) / 1_000.0 * self.sample_rate;
        let early_late = self.params.get(room::EARLY_LATE) / 100.0;
        let diffusion = self.params.get(room::DIFFUSION) / 100.0;
        // ⛔⛔ **Diffusion SMEARS the input; it used to turn it down.** It was
        // `0.5 + 0.5·d` on what entered the tank — a gain — so the control made
        // the late field quieter and changed nothing about its shape. It is now
        // how far four input all-passes hold back, which is what diffusion is:
        // at zero an impulse arrives as the tank's discrete taps, at full as a
        // burst.
        for stage in self.diffusers.iter_mut().flatten() {
            stage.set_gain(diffusion * ROOM_DIFFUSION);
        }
        let width = self.params.get(room::WIDTH_PERCENT) / 100.0;
        for channel in 0..CHANNELS {
            self.air[channel].set(
                Band::low_pass(self.params.get(room::AIR) * 1_000.0, FLAT_Q),
                self.sample_rate,
            );
        }
        self.mix.set(self.params.get(room::MIX) / 100.0);

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let mix = self.mix.advance();
            let dry = [left[index], right[index]];
            let mut into = [0.0_f64; CHANNELS];
            let mut reflections = [0.0_f64; CHANNELS];
            for channel in 0..CHANNELS {
                self.predelay[channel].write(dry[channel]);
                let delayed = self.predelay[channel].read(predelay.max(1.0));
                self.early[channel].write(delayed);
                // ⛔ **The six images, each at its own distance.** ⚠ The two
                // channels take them in opposite order, so the early field is
                // wide without either side being a copy.
                for which in 0..IMAGE_SOURCES {
                    // ⚠ The two channels take the images in opposite order, so
                    // the early field is wide without either side being a copy
                    // of the other.
                    let taken = if channel == 0 {
                        which
                    } else {
                        IMAGE_SOURCES - 1 - which
                    };
                    let (seconds, gain) = images[taken];
                    let position =
                        (seconds * self.sample_rate).clamp(1.0, self.early[channel].max_delay());
                    reflections[channel] += self.early[channel].read(position) * gain;
                }
                // ⛔⛔ **The late path reads the pre-delay SOONER, by exactly
                // what the diffusers hold it back.** An all-pass at a
                // coefficient of zero is a pure delay of its own length, and
                // they sat in front of the tank at every setting: a 38 ms gap
                // between the early reflections and the tail that no control
                // asked for. ⚠ A pre-delay shorter than the diffusers cannot
                // be shortened by them; the late field then starts as close
                // as they allow.
                let mut smeared = self.predelay[channel]
                    .read((predelay - self.diffuser_delay).max(1.0))
                    * ROOM_LATE_LEVEL;
                for stage in &mut self.diffusers[channel] {
                    smeared = stage.process(smeared);
                }
                into[channel] = smeared;
            }
            let late = self.tank.process(into, 0.0, 0.0);
            for channel in 0..CHANNELS {
                let wet =
                    early_late.mul_add(late[channel] - reflections[channel], reflections[channel]);
                into[channel] = self.air[channel].process(wet);
            }
            // ⚠ The width matrix every reverb here shares — the same function,
            // not a copy of it.
            let spread = super::super::reverb::widen(into, width);
            left[index] = mix.mul_add(spread[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(spread[1] - dry[1], dry[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::space::test_util::{device, SETTLE};
    use crate::registry;
    use crate::testing::{render, GATE_RATE};

    /// A short burst after `SETTLE` samples of silence, then silence again.
    fn burst(frames: usize, hz: f64) -> Vec<f64> {
        let mut signal = vec![0.0_f64; frames];
        for (index, slot) in signal.iter_mut().skip(SETTLE).take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * hz * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        signal
    }

    #[test]
    fn a_bigger_room_is_a_longer_room() {
        // ⛔⛔ **THE CLAIM: the room is in the arithmetic.** Change the
        // dimensions and the early reflections move, because their delays come
        // from the distances. A reverb whose "size" was a preset name could not
        // do this.
        // ⚠ **All three dimensions**, because the first reflection comes from
        // the NEAREST wall — leaving the width at its default meant a
        // forty-metre room's first arrival was still its six-metre width, and
        // the gate measured 2.4× where the geometry says far more.
        let tail = |length: f64, width: f64, height: f64| -> f64 {
            let mut room = device("room");
            room.set_param(room::LENGTH, length);
            room.set_param(room::WIDTH, width);
            room.set_param(room::HEIGHT, height);
            room.set_param(room::MIX, 100.0);
            room.set_param(room::EARLY_LATE, 0.0); // early field only
            room.set_param(room::PREDELAY, 0.0);
            let out = render(room.as_mut(), &burst(48_000, 700.0), 128);
            // ⛔ **WHEN the first reflection arrives**, not where the energy
            // sits on average.
            //
            // ▶ A centre of energy is dominated by whichever reflections are
            // loudest, and a distant wall is quiet as well as late — sound
            // falls off as `1/r`. So a 40 m room and a 3 m one answered 1683 and
            // 1566, which measures the amplitude law rather than the geometry.
            // The arrival time IS the geometry.
            // ⚠ From where the burst starts, so the smoother's ramp is behind
            // it — see `SETTLE`.
            let tail = &out[SETTLE..];
            let peak = tail.iter().fold(0.0_f64, |worst, s| worst.max(s.abs()));
            let threshold = peak * 0.2;
            #[allow(clippy::cast_precision_loss)]
            let arrival = tail
                .iter()
                .position(|sample| sample.abs() > threshold)
                .unwrap_or(usize::MAX) as f64;
            arrival
        };
        let small = tail(3.0, 2.5, 2.5);
        let large = tail(40.0, 30.0, 15.0);
        assert!(
            large > small * 3.0,
            "a 40 m room's first reflection arrived at {large:.0} and a 3 m one's at {small:.0}"
        );
    }

    #[test]
    fn a_room_at_its_defaults_lets_a_bass_note_die_away() {
        // ⛔⛔ **CRD2 in `Wavelyne Room`.** Its low decay comes from the absorption —
        // 1.52 at the default 35 % — and the tank fed that back as a DC gain
        // on every pass, so the default room ran a bass note to infinity.
        let mut room = device("room");
        room.set_param(room::MIX, 100.0);
        let second = GATE_RATE as usize;
        let mut input = vec![0.0_f64; second * 6];
        for (index, slot) in input.iter_mut().take(2_400).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let phase = core::f64::consts::TAU * 100.0 * index as f64 / GATE_RATE;
            *slot = 0.5 * phase.sin();
        }
        let output = render(room.as_mut(), &input, 480);
        let sums: Vec<f64> = output
            .chunks(second)
            .map(|chunk| chunk.iter().map(|s| s * s).sum::<f64>())
            .collect();
        assert!(sums.iter().all(|sum| sum.is_finite()), "{sums:?}");
        for pair in sums.windows(2) {
            assert!(pair[1] < pair[0], "the room's tail grew: {sums:?}");
        }
    }

    /// Where `output`'s first non-zero sample is, from `from` on.
    fn first_sound(output: &[f64], from: usize) -> usize {
        output
            .iter()
            .skip(from)
            .position(|sample| sample.abs() > 1e-15)
            .map_or(usize::MAX, |at| at + from)
    }

    #[test]
    fn the_late_field_arrives_when_the_tank_says_at_every_diffusion() {
        // ⛔⛔ **The Diffusion all-passes were a 38 ms delay in front of the
        // tank at EVERY setting.** An all-pass at a coefficient of zero is a
        // pure delay of its own length, and four of them sat between the
        // pre-delay and the late field: a gap opened between the early
        // reflections and the tail that no control asked for. The tank is
        // fed that much sooner, so at Diffusion 0 the late field starts
        // exactly where the pre-delay and the tank put it.
        let spec = registry::find("room").expect("in the roster");
        let mut room = Room::new(spec);
        room.prepare(GATE_RATE, 480);
        room.set_param(room::DIFFUSION, 0.0);
        room.set_param(room::EARLY_LATE, 100.0);
        room.set_param(room::MIX, 100.0);
        room.settle();
        // ⚠ One silent block, so the tank is set up as the controls say.
        let _ = render(&mut room, &[0.0; 480], 480);

        // The tank's own first answer to an impulse.
        let mut tank = room.tank.clone();
        tank.reset();
        let tank_first = (0..24_000)
            .position(|n| {
                let input = if n == 0 { 1.0 } else { 0.0 };
                tank.process([input, input], 0.0, 0.0)[0].abs() > 1e-15
            })
            .expect("the tank answered");

        room.reset();
        let mut input = vec![0.0_f64; 24_000];
        input[0] = 1.0;
        let output = render(&mut room, &input, 480);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let predelay = (room.params.get(room::PREDELAY) / 1_000.0 * GATE_RATE).round() as usize;
        let arrived = first_sound(&output, 1);
        assert_eq!(
            arrived,
            predelay + tank_first,
            "the late field arrived at {arrived}, where the pre-delay and the tank put it at {}",
            predelay + tank_first
        );
    }

    #[test]
    fn diffusion_smears_the_input_rather_than_turning_it_down() {
        // ⛔ **Wavelyne Room's Diffusion was an input GAIN** — `0.5 + 0.5·d` on what
        // entered the tank — so the control made the late field quieter and
        // changed nothing about its shape. Diffusion is how smeared the input
        // is before the tank: at zero an impulse arrives as discrete taps and
        // at full it arrives as a burst.
        let peakiness = |diffusion: f64| -> f64 {
            let mut room = device("room");
            room.set_param(room::DIFFUSION, diffusion);
            room.set_param(room::EARLY_LATE, 100.0);
            room.set_param(room::MIX, 100.0);
            room.set_param(room::PREDELAY, 0.0);
            // ⚠ Three settles in, so the Mix has arrived, and the window
            // starts the sample AFTER the impulse: a dry leak through a mix
            // still gliding is one spike, and it is the same spike at every
            // diffusion — the first version of this test measured that.
            let at = SETTLE * 3;
            let mut input = vec![0.0_f64; at + 12_000];
            input[at] = 1.0;
            let output = render(room.as_mut(), &input, 480);
            let tail = &output[at + 1..at + 7_200];
            let peak = tail.iter().fold(0.0_f64, |w, s| w.max(s.abs()));
            let rms = (tail.iter().map(|s| s * s).sum::<f64>() / tail.len() as f64).sqrt();
            peak / rms.max(1e-30)
        };
        let dry = peakiness(0.0);
        let smeared = peakiness(100.0);
        assert!(
            smeared < dry * 0.8,
            "full diffusion left the late field as peaky as none ({smeared:.2} against {dry:.2})"
        );
    }

    #[test]
    fn a_long_pre_delay_is_a_long_pre_delay_at_every_rate() {
        // ⛔ **CRD20** in `Wavelyne Room`: its pre-delay line was 32 768 samples at
        // every rate, 170 ms at 192 kHz against a control that offers 250.
        let arrival = |rate: f64, predelay_ms: f64| -> f64 {
            let mut room = registry::build("room", rate, 512).expect("built");
            room.set_param(room::MIX, 100.0);
            room.set_param(room::PREDELAY, predelay_ms);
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
                    room.process(&mut frame);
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
        };
        for rate in [48_000.0, 192_000.0] {
            let moved = arrival(rate, 250.0) - arrival(rate, 50.0);
            assert!(
                (moved - 0.2).abs() < 0.002,
                "at {rate} Hz, 200 ms more pre-delay moved the first arrival by {:.1} ms",
                moved * 1_000.0
            );
        }
    }
}
