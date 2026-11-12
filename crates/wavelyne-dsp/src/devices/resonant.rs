//! `Wavelyne Filter` — the self-oscillating multimode filter.
//!
//! ⛔ **The saturating element is INSIDE the feedback loop**, which is the whole
//! difference between a filter that self-oscillates musically and one that
//! blows up. A resonance control that multiplied the feedback and clipped the
//! *output* would be stable and would not sound like a ladder at all: the
//! nonlinearity has to be in the path the resonance goes round, so the loop
//! gain falls as the oscillation grows and the amplitude settles by itself.
//!
//! ⚠ **The three topologies are three saturation placements, not three
//! labels.** A ladder saturates at every stage, a diode ladder harder and
//! asymmetrically, a state-variable only in the feedback. `two_topologies_are_
//! not_one_device` is the gate: if two of them measure the same, one of them is
//! wrong.

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::Params;
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Shape, Svf, Taps};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};

/// ⛔ **Everything `Wavelyne Filter` needs one of PER CHANNEL.**
///
/// ⚠ The LFO is deliberately NOT in here: one LFO sweeps both channels
/// together, which is what a filter with a stereo input does. Two free-running
/// LFOs would drift apart and turn a sweep into a phaser.
#[derive(Clone, Debug)]
struct FilterChannel {
    /// The four one-pole sections of the ladder.
    ladder: [f64; 4],
    /// The state-variable topology's filter.
    state_variable: Svf,
    /// The saturating element in the feedback path.
    shaper: Shaper,
    /// The envelope follower, for the Envelope Amount control.
    follower: Follower,
    /// Oversampling, because a resonant nonlinearity aliases badly.
    oversampler: Oversampler,
    /// The dry path, delayed by the oversampler so a Mix blend is a blend.
    dry: crate::devices::DryPath,
    /// The delayed dry, captured before the wet pass overwrites the lane.
    dry_scratch: Vec<f64>,
}

/// `Wavelyne Filter` — the filter.
///
/// ⚠ **No output trim.** `Wavelyne Filter` has no Output control; there used to be a
/// smoothed gain that was set to 1.0, jumped to 1.0 and advanced to 1.0 every
/// block, and multiplied every sample by exactly one.
pub(crate) struct Filter {
    /// Its controls.
    params: Params,
    /// One set of state per channel.
    channels: [FilterChannel; CHANNELS],
    /// The LFO's phase, in turns. ⚠ Shared — see [`FilterChannel`].
    phase: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

/// `Wavelyne Filter`'s control indices, in panel order.
mod filter {
    /// Cutoff.
    pub(super) const CUTOFF: usize = 0;
    /// Resonance.
    pub(super) const RESONANCE: usize = 1;
    /// Which modelled topology.
    pub(super) const TOPOLOGY: usize = 2;
    /// Slope.
    pub(super) const SLOPE: usize = 3;
    /// Low pass, band pass, high pass or notch.
    pub(super) const MODE: usize = 4;
    /// Drive into the filter.
    pub(super) const DRIVE: usize = 5;
    /// How much the input's envelope moves the cutoff.
    pub(super) const ENVELOPE: usize = 6;
    /// The follower's attack.
    pub(super) const ATTACK: usize = 7;
    /// The follower's release.
    pub(super) const RELEASE: usize = 8;
    /// LFO rate.
    pub(super) const LFO_RATE: usize = 9;
    /// LFO shape.
    pub(super) const LFO_SHAPE: usize = 10;
    /// Dry/wet.
    pub(super) const MIX: usize = 11;
}

/// How many poles each slope setting runs, in the selector's order.
const POLES: [usize; 3] = [2, 3, 4];

/// `Wavelyne Filter` runs at this factor. ⚠ A resonant nonlinearity is the worst aliaser
/// in the crate: without oversampling, self-oscillation at 12 kHz folds a
/// second tone into the mid range.
const EDGE_FACTOR: usize = 4;

impl Filter {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: core::array::from_fn(|_| FilterChannel {
                ladder: [0.0; 4],
                state_variable: Svf::default(),
                shaper: Shaper::new(Curve::Tanh),
                follower: Follower::new(Detection::Rms, 0.005, 0.12, 48_000.0),
                oversampler: Oversampler::new(EDGE_FACTOR, 512),
                dry: crate::devices::DryPath::default(),
                dry_scratch: Vec::new(),
            }),
            phase: 0.0,
            sample_rate: 48_000.0,
        }
    }
}

impl StockDevice for Filter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_precision_loss)]
        let oversample_rate = sample_rate * EDGE_FACTOR as f64;
        for channel in &mut self.channels {
            channel.oversampler = Oversampler::new(EDGE_FACTOR, max_block.max(1));
            channel.dry.prepare(256);
            channel.dry_scratch = vec![0.0; max_block.max(1)];
            // ⛔ At the rate it RUNS — see `process`.
            channel.follower = Follower::new(Detection::Rms, 0.005, 0.12, oversample_rate);
            channel.state_variable = Svf::new(
                Band::low_pass(1_200.0, core::f64::consts::FRAC_1_SQRT_2),
                oversample_rate,
            );
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let latency = self.channels[0].oversampler.latency_samples().round() as u32;
        latency
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.ladder = [0.0; 4];
            channel.state_variable.reset();
            channel.shaper.reset();
            channel.follower.reset();
            channel.oversampler.reset();
            channel.dry.reset();
            channel.dry_scratch.fill(0.0);
        }
        self.phase = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let cutoff = self.params.get(filter::CUTOFF);
        let resonance = self.params.get(filter::RESONANCE) / 100.0;
        let topology = self.params.index_at(filter::TOPOLOGY);
        let poles = POLES
            .get(self.params.index_at(filter::SLOPE))
            .copied()
            .unwrap_or(4);
        let mode = self.params.index_at(filter::MODE);
        let drive = level::from_db(self.params.get(filter::DRIVE));
        let envelope_amount = self.params.get(filter::ENVELOPE) / 100.0;
        let lfo_shape = self.params.index_at(filter::LFO_SHAPE);
        let lfo_rate = self.params.get(filter::LFO_RATE);
        let mix = self.params.get(filter::MIX) / 100.0;

        let phase_step = lfo_rate / self.sample_rate;
        #[allow(clippy::cast_precision_loss)]
        let oversample_rate = self.sample_rate * EDGE_FACTOR as f64;
        // ⛔⛔ **The follower is timed for the rate it RUNS at.** It sits inside
        // the 4× kernel, one step per oversampled sample, and it used to be
        // handed the base rate — every Attack and Release on the panel was four
        // times faster than it read, and a 100 ms release let go in 25.
        for channel in &mut self.channels {
            channel.follower.set_times(
                self.params.get(filter::ATTACK) / 1_000.0,
                self.params.get(filter::RELEASE) / 1_000.0,
                oversample_rate,
            );
        }

        // ⛔ **The LFO is ONE LFO, and each channel runs it from the same
        // starting phase.** Advancing a shared phase inside each channel's loop
        // would run it at twice the rate a producer set, and giving each channel
        // its own would let them drift apart — which turns a filter sweep into a
        // phaser nobody asked for.
        let start_phase = self.phase;
        let mut ended_at = self.phase;

        for (index, lane) in block.lanes.iter_mut().enumerate() {
            let channel = &mut self.channels[index];
            // ⛔ The dry is captured before the wet pass, delayed by the
            // oversampler, so a Mix blend is a blend and not a comb filter.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let latency = channel.oversampler.latency_samples().round() as usize;
            channel.dry.set_delay(latency);
            let frames = lane.len().min(channel.dry_scratch.len());
            for at in 0..frames {
                channel.dry_scratch[at] = channel.dry.tick(lane[at]);
            }

            let shaper = &mut channel.shaper;
            let ladder = &mut channel.ladder;
            let state_variable = &mut channel.state_variable;
            let follower = &mut channel.follower;
            let mut phase = start_phase;

            let _ = channel.oversampler.run(lane, |over| {
                // ⚠ `over` is four times the block, so the LFO advances four
                // times per base sample. Its step is divided to match, or the
                // panel's rate would be four times what a producer set.
                #[allow(clippy::cast_precision_loss)]
                let step = phase_step / EDGE_FACTOR as f64;
                for sample in over.iter_mut() {
                    phase = (phase + step).fract();
                    let turns = phase;
                    let lfo = match lfo_shape {
                        1 => 4.0 * (turns - (turns + 0.5).floor()).abs() - 1.0,
                        2 => 2.0f64.mul_add(turns, -1.0),
                        3 => {
                            if turns < 0.5 {
                                1.0
                            } else {
                                -1.0
                            }
                        }
                        _ => (core::f64::consts::TAU * turns).sin(),
                    };
                    let envelope = follower.process(*sample).min(1.0);
                    let octaves = envelope_amount.mul_add(envelope * 4.0, lfo * 2.0);
                    let moved =
                        (cutoff * 2.0_f64.powf(octaves)).clamp(20.0, oversample_rate * 0.45);

                    let input = *sample * drive;
                    *sample = match topology {
                        2 => {
                            // ⛔ State variable: the saturation is only in the
                            // resonance path, which is what keeps it clean at
                            // low resonance and lets it scream at high.
                            let q = 0.5 + resonance * 12.0;
                            state_variable.set(
                                Band {
                                    shape: match mode {
                                        1 => Shape::BandPass,
                                        2 => Shape::HighPass,
                                        3 => Shape::Notch,
                                        _ => Shape::LowPass,
                                    },
                                    freq_hz: moved,
                                    q,
                                    gain_db: 0.0,
                                },
                                oversample_rate,
                            );
                            let Taps { low, band, high } = state_variable.process_taps(input);
                            let resonant = shaper.process(band * resonance);
                            match mode {
                                1 => band + resonant * 0.2,
                                2 => high + resonant * 0.2,
                                3 => (low + high) + resonant * 0.2,
                                _ => low + resonant * 0.2,
                            }
                        }
                        _ => {
                            // ⛔ A ladder of TPT one-poles with the feedback
                            // saturated INSIDE the loop.
                            //
                            // ⚠ **The one-pole is the trapezoidal form, not
                            // `y += G·(x − y)`.** The naive Euler update looks
                            // identical and puts its corner at the wrong place:
                            // at 1 kHz it lands near 500, so a four-pole ladder
                            // set to 1 kHz was 24 dB down on its own cutoff and
                            // resonance read as "did nothing".
                            let g = (core::f64::consts::PI * moved / oversample_rate).tan();
                            let one_pole = g / (1.0 + g);
                            // A diode ladder saturates harder and asymmetrically.
                            let feedback_gain = resonance * if topology == 1 { 4.5 } else { 4.0 };
                            let bias = if topology == 1 { 0.15 } else { 0.0 };
                            // ⚠ The passband loss the feedback costs is put
                            // back, which is what stops a resonance knob
                            // doubling as a volume knob.
                            let compensated = input * feedback_gain.mul_add(0.5, 1.0);
                            let fed = shaper.process(
                                feedback_gain.mul_add(-ladder[poles - 1], compensated) + bias,
                            );
                            let mut signal = fed;
                            for stage in ladder.iter_mut().take(poles) {
                                let v = (signal - *stage) * one_pole;
                                let out = v + *stage;
                                *stage = out + v;
                                signal = out;
                                if topology == 1 {
                                    // Per-stage saturation is what a diode
                                    // ladder has and a transistor one does not.
                                    signal = signal.clamp(-1.5, 1.5);
                                }
                            }
                            match mode {
                                1 => signal - ladder[poles.saturating_sub(2)] * 0.5,
                                2 => fed - signal,
                                3 => fed - 2.0 * signal,
                                _ => signal,
                            }
                        }
                    };
                }
            });
            ended_at = phase;

            for at in 0..frames {
                let wet = lane[at];
                let dry = channel.dry_scratch[at];
                lane[at] = mix.mul_add(wet - dry, dry);
            }
        }
        self.phase = ended_at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{measure_latency, render, silence_in_silence_out, sine, GATE_RATE};

    #[test]
    fn the_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("filter").expect("in the roster");
        let ids = [
            "cutoff",
            "resonance",
            "topology",
            "slope",
            "mode",
            "drive",
            "envelope",
            "attack",
            "release",
            "lfo_rate",
            "lfo_shape",
            "mix",
        ];
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
        assert_eq!(filter::MIX, 11);
    }

    #[test]
    fn a_low_pass_passes_below_its_cutoff_and_not_above() {
        let spec = registry::find("filter").expect("in the roster");
        let through = |probe: f64| {
            let mut device = Filter::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(filter::CUTOFF, 1_000.0);
            device.set_param(filter::RESONANCE, 0.0);
            device.set_param(filter::LFO_RATE, 0.01);
            let input = sine(probe, 0.2, 32_768, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let settled = &output[16_384..];
            crate::testing::magnitude_at(settled, probe, GATE_RATE) / 0.2
        };
        let low = through(200.0);
        let high = through(8_000.0);
        assert!(low > 0.5, "it did not pass its passband: {low}");
        assert!(high < low * 0.2, "it did not stop its stopband: {high}");
    }

    #[test]
    fn resonance_lifts_the_corner_and_stays_bounded() {
        // ⛔ The saturating element inside the loop is what makes the second
        // half of this true. Without it, high resonance is an amplitude that
        // grows without limit.
        let spec = registry::find("filter").expect("in the roster");
        let at_corner = |resonance: f64| {
            let mut device = Filter::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(filter::CUTOFF, 1_000.0);
            device.set_param(filter::RESONANCE, resonance);
            device.set_param(filter::LFO_RATE, 0.01);
            let input = sine(1_000.0, 0.3, 96_000, GATE_RATE);
            let output = render(&mut device, &input, 256);
            let settled = &output[48_000..];
            (
                crate::testing::magnitude_at(settled, 1_000.0, GATE_RATE),
                output.iter().fold(0.0_f64, |acc, s| acc.max(s.abs())),
            )
        };
        let (flat, _) = at_corner(0.0);
        let (resonant, peak) = at_corner(100.0);
        assert!(peak.is_finite(), "it went to infinity");
        assert!(peak < 20.0, "it rang away to {peak}");
        assert!(
            resonant > flat * 2.0,
            "resonance lifted the corner from {flat:.4} to only {resonant:.4}"
        );
    }

    #[test]
    fn two_topologies_are_not_one_device() {
        // ⛔ "Two devices in a batch turn out to be the same device → they are,
        // and one of them is wrong." Applied to one device's modes.
        let spec = registry::find("filter").expect("in the roster");
        let render_with = |topology: f64| {
            let mut device = Filter::new(spec);
            device.prepare(GATE_RATE, 512);
            device.set_param(filter::CUTOFF, 800.0);
            device.set_param(filter::RESONANCE, 70.0);
            device.set_param(filter::DRIVE, 12.0);
            device.set_param(filter::TOPOLOGY, topology);
            device.set_param(filter::LFO_RATE, 0.01);
            let input = sine(300.0, 0.4, 32_768, GATE_RATE);
            render(&mut device, &input, 256)
        };
        let outputs: Vec<Vec<f64>> = (0..3).map(|t| render_with(f64::from(t))).collect();
        for first in 0..3 {
            for second in (first + 1)..3 {
                let difference: f64 = outputs[first][8_192..]
                    .iter()
                    .zip(&outputs[second][8_192..])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    difference > 1.0,
                    "topologies {first} and {second} are the same device"
                );
            }
        }
    }

    #[test]
    fn it_declares_the_latency_its_oversampler_costs() {
        // ⛔ **Group delay is not latency, and this is where the two are told
        // apart.** A resonant low-pass at 1 kHz delays an impulse's peak by
        // about 25 samples — that is the filter's SOUND, and compensating it
        // would put the track early. What the graph must compensate is the
        // oversampler's, so the measurement is made with the filter opened
        // right up, where its own group delay is a fraction of a sample.
        let mut device = registry::build("filter", GATE_RATE, 512).expect("built");
        device.set_param(filter::CUTOFF, 20_000.0);
        device.set_param(filter::RESONANCE, 0.0);
        device.set_param(filter::LFO_RATE, 0.01);
        device.set_param(filter::DRIVE, 0.0);
        let declared = device.latency_samples() as usize;
        assert!(declared > 0, "an oversampled filter that claims to be free");
        let measured = measure_latency(device.as_mut(), 16_384).expect("it made a sound");
        assert!(
            measured.abs_diff(declared) <= 2,
            "declared {declared}, measured {measured}"
        );
    }

    #[test]
    fn the_envelope_releases_over_the_time_the_panel_says() {
        // ⛔ **The follower runs inside the 4× kernel and was timed for the
        // base rate** — every Attack and Release on the panel was four times
        // faster than it read. A 100 ms release let go in 25.
        let spec = registry::find("filter").expect("in the roster");
        let mut device = Filter::new(spec);
        device.prepare(GATE_RATE, 512);
        device.set_param(filter::ATTACK, 1.0);
        device.set_param(filter::RELEASE, 100.0);
        let tone = sine(1_000.0, 0.5, 9_600, GATE_RATE);
        let _ = render(&mut device, &tone, 480);
        let _ = render(&mut device, &[0.0; 96], 480);
        let before = device.channels[0].follower.value();
        let _ = render(&mut device, &[0.0; 4_800], 480);
        let after = device.channels[0].follower.value();
        let ratio = after / before;
        assert!(
            (ratio - (-1.0_f64).exp()).abs() < 0.08,
            "a 100 ms release fell to {ratio:.4} of itself in 100 ms, not 1/e"
        );
    }

    #[test]
    fn it_makes_no_sound_out_of_silence() {
        assert!(silence_in_silence_out("filter"));
    }
}
