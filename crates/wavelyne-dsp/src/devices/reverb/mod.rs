//! `Wavelyne Reverb`, `Wavelyne Plate` and `Wavelyne Spring` — the three reverbs.
//!
//! ⛔ **One tank, three instruments.** All three sit on [`crate::fdn::Fdn`], so
//! "two seconds" means the same two seconds in each — see that module for why
//! that matters and why the matrix has to be orthogonal. What makes them
//! different is what happens in front of the tank and what is done to its
//! output:
//!
//! | | in front | in the loop | after |
//! |---|---|---|---|
//! | `Wavelyne Reverb` | four diffusion all-passes, pre-delay | damping, low-decay tilt | width, tone |
//! | `Wavelyne Plate` | dense all-passes at plate spacings | short lines, bright damping | driver/pickup spread |
//! | `Wavelyne Spring` | a saturating transducer | long dispersive all-pass chains | tank resonance |
//!
//! ## ⚠ The honest limit, per § 5 — and it is the same one three times
//!
//! § 2 asks for `Wavelyne Plate` to be **several thousand tuned resonators from the
//! dispersive thin-plate equation** and for `Wavelyne Spring` to be **three tanks of about
//! 120 dispersive all-pass stages each**. What is built is a feedback delay
//! network shaped to behave like each: `Wavelyne Plate` with short, dense, bright lines
//! and no low-decay tilt, `Wavelyne Spring` with a real dispersive all-pass chain in front
//! of it and a saturating transducer.
//!
//! ⛔ **So `Wavelyne Spring` chirps and `Wavelyne Plate` does not build up like a room**, which are
//! the two things a producer reaches for them for — but neither is a solution of
//! the physical equation, and `Wavelyne Plate`'s mode spacing is not claimed to follow the
//! plate law. Said here rather than left for somebody to measure.
//!
//! ⚠ **`Wavelyne Spring`'s dispersion IS real** and is gated: a cascade of all-pass stages
//! has group delay that falls with frequency, which is the chirp that makes a
//! spring drip. That part is not an impression of a spring; it is the mechanism.
//!
//! ⛔ **TASK-643 — and a patent made the honest limit the safe design.** A
//! modal-reverberator patent family is on the attorney's reading list against
//! a plate built as a bank of tuned modes (D11). `Wavelyne Plate` is the
//! all-pass and feedback-network plate its fallback names, behind a swappable
//! core (`plate::PlateCore`). `Wavelyne Reverb`'s twenty-two modes and three
//! eras are voicings of the same one network (`voicing`), never a second.

/// ⛔ TASK-643: `Wavelyne Reverb`'s early reflections, build-up, echoes and
/// shaped multitap.
mod early;
mod plate;
/// ⛔ TASK-643: the post EQ on a reverb's wet signal.
mod post_eq;
mod reverb_device;
mod spring;
#[cfg(test)]
mod test_util;
/// ⛔ TASK-643: `Wavelyne Reverb`'s modes and colour eras.
mod voicing;

pub(crate) use early::EARLY_TAPS;
pub(crate) use plate::Plate;
pub(crate) use reverb_device::Reverb;
pub(crate) use spring::SpringDevice;

use crate::delay::{AllPass, DelayLine, LagrangeKernel};
use crate::filter::{Band, Svf};

/// How many input diffusion all-passes each reverb runs.
const DIFFUSERS: usize = 4;

/// ⛔ **The diffusers' delays, in samples at 48 kHz.**
///
/// ⚠ Mutually prime and short — 5 to 12 ms. Their job is to turn a click into a
/// burst before it reaches the tank, so the first thing a listener hears is not
/// sixteen discrete taps.
const DIFFUSER_SAMPLES: [f64; DIFFUSERS] = [241.0, 373.0, 521.0, 683.0];

/// ⛔⛔ **The most pre-delay any of them can hold, in SECONDS — CRD20.**
///
/// ▶ It used to be 32 768 samples at every rate: 680 ms at 48 kHz, but 170 ms
/// at 192 kHz against a control that offers 250 — the top of its travel was
/// silently clipped. Sized from the rate at `prepare` now, a little past the
/// longest control, so moving the control cannot allocate.
pub(super) const MAX_PREDELAY_S: f64 = 0.3;

/// The pre-delay line's length at `sample_rate`, in samples.
pub(super) fn predelay_capacity(sample_rate: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let samples = (MAX_PREDELAY_S * sample_rate).ceil() as usize + 8;
    samples
}

/// ⛔ **Everything a reverb needs one of PER CHANNEL** that is not the tank.
///
/// ⚠ The tank itself is stereo in and stereo out — see [`Fdn::process`] — so it
/// is not in here.
#[derive(Clone, Debug)]
struct ReverbChannel {
    /// The input diffusers.
    diffusers: [AllPass; DIFFUSERS],
    /// The pre-delay.
    predelay: DelayLine,
    /// ⚠ The pre-delay's read weights, kept while its time holds ([`DelayLine::read_kept`],
    /// TASK-655): a pre-delay that does not move solved six of them, thirty divides, a frame.
    predelay_kernel: LagrangeKernel,
    /// Low cut and high cut on the wet path.
    tone: [Svf; 2],
}

impl ReverbChannel {
    /// A channel sized for the rate.
    fn new(sample_rate: f64) -> Self {
        Self::with_line(sample_rate, MAX_PREDELAY_S)
    }

    /// ⛔ **A channel whose pre-delay line holds `seconds`** — TASK-643: the
    /// reverb reads its early reflections, its build-up and its input echoes
    /// from this line too, and the plate's pre-delay reaches half a second.
    /// ⚠ A longer line reads every delay a shorter one could exactly as it
    /// did; it only reaches further.
    fn with_line(sample_rate: f64, seconds: f64) -> Self {
        let scale = sample_rate / 48_000.0;
        // ⚠ `AllPass` owns a delay line, so it is not `Copy` and `[expr; N]`
        // will not build an array of them. Built by index instead.
        let diffusers =
            core::array::from_fn(|index| AllPass::new(DIFFUSER_SAMPLES[index] * scale, 0.7));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (seconds.max(MAX_PREDELAY_S) * sample_rate).ceil() as usize + 8;
        Self {
            diffusers,
            predelay: DelayLine::new(samples),
            predelay_kernel: LagrangeKernel::new(),
            tone: [Svf::default(); 2],
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        for stage in &mut self.diffusers {
            stage.reset();
        }
        self.predelay.reset();
        for filter in &mut self.tone {
            filter.reset();
        }
    }

    /// How much each diffuser holds back.
    fn set_diffusion(&mut self, amount: f64) {
        for stage in &mut self.diffusers {
            stage.set_gain(amount.clamp(0.0, 0.85));
        }
    }

    /// The tone filters on the wet path.
    fn set_tone(&mut self, low_cut: f64, high_cut: f64, sample_rate: f64) {
        let q = core::f64::consts::FRAC_1_SQRT_2;
        self.tone[0].set(Band::high_pass(low_cut, q), sample_rate);
        self.tone[1].set(Band::low_pass(high_cut, q), sample_rate);
    }

    /// One sample on its way into the tank: pre-delayed, then diffused.
    fn feed_tank(&mut self, input: f64, predelay_samples: f64) -> f64 {
        self.predelay.write(input);
        let mut signal = self
            .predelay
            .read_kept(predelay_samples.max(0.0), &mut self.predelay_kernel);
        for stage in &mut self.diffusers {
            signal = stage.process(signal);
        }
        signal
    }

    /// One sample out of the tank, through the tone controls.
    fn out_of_tank(&mut self, input: f64) -> f64 {
        let mut signal = input;
        for filter in &mut self.tone {
            signal = filter.process(signal);
        }
        signal
    }
}

/// ⛔ **The width matrix every reverb here shares.**
///
/// ⚠ At 0 % the two taps are summed, at 100 % they are as the tank made them,
/// and past that the side is lifted. One function so every reverb panel —
/// these three and `Wavelyne Room` — agrees about what "width" is.
pub(super) fn widen(pair: [f64; 2], width: f64) -> [f64; 2] {
    let mid = (pair[0] + pair[1]) * 0.5;
    let side = (pair[0] - pair[1]) * 0.5 * width;
    [mid + side, mid - side]
}

/// The chorus's line, in seconds: past its furthest read of 15 ms.
const CHORUS_LINE_S: f64 = 0.05;

/// ⛔ **The reverbs' one chorus** — TASK-643.
///
/// ▶ A copy of the signal on a line that wanders between 9 and 15 ms at
/// 0.8 Hz, the two sides in quadrature, mixed back in. `Wavelyne Reverb`'s
/// output chorus and `Wavelyne Plate`'s chorus before or after the sheet are
/// this one, never two.
///
/// ⚠ **Not `Wavelyne Chorus`'s engine, on purpose** (checked by the integration
/// follow-ups, 2026-11-14). That device is a bucket-brigade model
/// (`crate::delay::Bucket`: the clock's anti-alias and reconstruction filters,
/// the charge-transfer loss that darkens with length, the compander, the clock's
/// whine, up to six voices on their own LFOs) — its sound IS those. This is the
/// clean digital line the classic digital reverbs put on their output: one
/// full-bandwidth copy per side, nothing coloured. Run on the bucket-brigade,
/// the tail would come out dulled and companded; so the two stay, each the only
/// one of its kind.
#[derive(Clone, Debug)]
struct Chorus {
    /// One line per side.
    lines: [DelayLine; 2],
    /// Where its movement has got to, in cycles.
    phase: f64,
}

impl Chorus {
    /// One sized for `sample_rate`. Allocates.
    fn new(sample_rate: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = (CHORUS_LINE_S * sample_rate) as usize + 8;
        Self {
            lines: [DelayLine::new(samples), DelayLine::new(samples)],
            phase: 0.0,
        }
    }

    /// Empty.
    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        self.phase = 0.0;
    }

    /// ⛔ One frame through, `amount` (`0 ..= 1`) of the moved copy mixed in.
    /// Allocates nothing.
    fn process(&mut self, frame: [f64; 2], amount: f64, sample_rate: f64) -> [f64; 2] {
        self.phase = (self.phase + 0.8 / sample_rate).fract();
        let swing = self.phase * core::f64::consts::TAU;
        let mut out = frame;
        for (channel, sample) in out.iter_mut().enumerate() {
            let line = &mut self.lines[channel];
            line.write(*sample);
            let wander = if channel == 0 {
                swing.sin()
            } else {
                swing.cos()
            };
            let at = ((0.003 * wander + 0.012) * sample_rate).max(1.0);
            *sample += line.read(at) * (amount * 0.7);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::reverb;
    use super::*;
    use crate::registry;
    use crate::testing::{render, silence_in_silence_out, GATE_RATE};

    #[test]
    fn the_control_indices_name_the_controls_the_registry_has() {
        let reverb = registry::find("reverb").expect("in the roster");
        assert_eq!(reverb.params.len(), reverb_device::COUNT);
        assert_eq!(reverb.params[reverb_device::SIZE].id, "size");
        assert_eq!(reverb.params[reverb_device::DECAY].id, "decay");
        assert_eq!(reverb.params[reverb_device::FREEZE].id, "freeze");
        assert_eq!(reverb.params[reverb_device::MIX].id, "mix");

        let plate = registry::find("plate").expect("in the roster");
        assert_eq!(plate.params.len(), plate::COUNT);
        assert_eq!(plate.params[plate::TENSION].id, "tension");
        assert_eq!(plate.params[plate::SIZE].id, "size");
        assert_eq!(plate.params[plate::PICKUP_SPREAD].id, "pickup_spread");

        // ⛔ TASK-643: every appended index names its control.
        for (index, id) in [
            (reverb_device::MODE, "mode"),
            (reverb_device::ERA, "era"),
            (reverb_device::DECAY_MODE, "decay_mode"),
            (reverb_device::DECAY_SCALE, "decay_scale"),
            (reverb_device::ATTACK, "attack"),
            (reverb_device::LATE_DIFFUSION, "late_diffusion"),
            (reverb_device::RATE, "rate"),
            (reverb_device::BASS_CROSSOVER, "bass_crossover"),
            (reverb_device::EARLY_LEVEL, "early_level"),
            (reverb_device::LATE_LEVEL, "late_level"),
            (reverb_device::EARLY_PATTERN, "early_pattern"),
            (reverb_device::EARLY_SIZE, "early_size"),
            (reverb_device::EARLY_FEEDBACK, "early_feedback"),
            (reverb_device::REFLECTION_SPREAD, "reflection_spread"),
            (reverb_device::EARLY_TONE, "early_tone"),
            (reverb_device::PREDELAY_SYNC, "predelay_sync"),
            (reverb_device::PREDELAY_OFFSET, "predelay_offset"),
            (reverb_device::DRY_DELAY, "dry_delay"),
            (reverb_device::DISTANCE, "distance"),
            (reverb_device::CHARACTER, "character"),
            (reverb_device::THICKNESS, "thickness"),
            (reverb_device::BRIGHTNESS, "brightness"),
            (reverb_device::CROSS_FEED, "cross_feed"),
            (reverb_device::DUCK, "duck"),
            (reverb_device::DUCK_RELEASE, "duck_release"),
            (reverb_device::COMPRESSION, "compression"),
            (reverb_device::DE_ESS, "de_ess"),
            (reverb_device::AUTO_GATE, "auto_gate"),
            (reverb_device::GATE_HOLD, "gate_hold"),
            (reverb_device::GATE_SYNC, "gate_sync"),
            (reverb_device::TAIL_SHAPE, "tail_shape"),
            (reverb_device::BREAK_TIME, "break_time"),
            (reverb_device::BREAK_LEVEL, "break_level"),
            (reverb_device::INPUT_ECHOES, "input_echoes"),
            (reverb_device::ECHO_TIME, "echo_time"),
            (reverb_device::ECHO_LEVEL, "echo_level"),
            (reverb_device::ECHO_ROUTE, "echo_route"),
            (reverb_device::OUTPUT_ECHOES, "output_echoes"),
            (reverb_device::ECHO_SPACING, "echo_spacing"),
            (reverb_device::ECHO_TONE, "echo_tone"),
            (reverb_device::DRIVE, "drive"),
            (reverb_device::ANALOG, "analog"),
            (reverb_device::BIT_DEPTH, "bit_depth"),
            (reverb_device::INPUT_MOTION, "input_motion"),
            (reverb_device::OUTPUT_CHORUS, "output_chorus"),
            (reverb_device::SWEEP, "sweep"),
            (reverb_device::SWEEP_FREQUENCY, "sweep_frequency"),
            (reverb_device::RESONANCE, "resonance"),
            (reverb_device::SWEEP_DEPTH, "sweep_depth"),
            (reverb_device::SWEEP_RATE, "sweep_rate"),
            (reverb_device::INPUT, "input"),
            (reverb_device::OUTPUT, "output"),
            (reverb_device::PAN, "pan"),
            (reverb_device::BALANCE, "balance"),
            (reverb_device::BYPASS, "bypass"),
            (reverb_device::DECAY_EQ, "decay_eq1_shape"),
            (reverb_device::DECAY_EQ + 23, "decay_eq6_q"),
            (reverb_device::POST_EQ, "band1_shape"),
            (reverb_device::POST_EQ + 35, "band6_placement"),
            (reverb_device::AUTO_GAIN, "auto_gain"),
            (reverb_device::SWEEP_SYNC, "sweep_sync"),
        ] {
            assert_eq!(reverb.params[index].id, id, "reverb {index}");
        }
        for (index, id) in [
            (plate::PLATE_TYPE, "plate"),
            (plate::DAMPER, "damper"),
            (plate::INFINITE, "infinite"),
            (plate::PREAMP, "preamp"),
            (plate::INPUT, "input"),
            (plate::OUTPUT, "output"),
            (plate::DRIVE, "drive"),
            (plate::NOISE, "noise"),
            (plate::BASS_CUT, "bass_cut"),
            (plate::TREBLE, "treble"),
            (plate::LOW_CUT_SLOPE, "low_cut_slope"),
            (plate::HIGH_CUT_SLOPE, "high_cut_slope"),
            (plate::RATE, "rate"),
            (plate::WARBLE, "warble"),
            (plate::INPUTS, "inputs"),
            (plate::CROSS_FEED, "cross_feed"),
            (plate::BALANCE, "balance"),
            (plate::MIX_LAW, "mix_law"),
            (plate::AUTO_DECAY, "decay_ducking"),
            (plate::THRESHOLD, "threshold"),
            (plate::TARGET_DECAY, "target_decay"),
            (plate::RECOVERY, "recovery"),
            (plate::POST_EQ, "post_eq"),
            (plate::BAND1_FREQUENCY, "band1_frequency"),
            (plate::BAND1_FREQUENCY + 5, "band2_q"),
            (plate::BAND3_FREQUENCY, "band3_frequency"),
            (plate::BAND3_FREQUENCY + 1, "band3_gain"),
            (plate::BAND3_FREQUENCY + 2, "band3_q"),
            (plate::CHORUS, "chorus"),
            (plate::CHORUS_POSITION, "chorus_position"),
        ] {
            assert_eq!(plate.params[index].id, id, "plate {index}");
        }

        let spring = registry::find("spring").expect("in the roster");
        assert_eq!(spring.params.len(), spring::COUNT);
        assert_eq!(spring.params[spring::SPRINGS].id, "springs");
        assert_eq!(spring.params[spring::DRIP].id, "drip");
    }

    #[test]
    fn every_reverb_makes_a_tail_and_it_outlasts_the_sound() {
        // ⚠ The claim that makes it a reverb at all: something is still there
        // long after the input stopped.
        for type_id in ["reverb", "plate", "spring"] {
            let mut device = reverb(type_id);
            let mut input = vec![0.0_f64; 48_000];
            for (index, slot) in input.iter_mut().take(480).enumerate() {
                #[allow(clippy::cast_precision_loss)]
                let phase = core::f64::consts::TAU * 700.0 * index as f64 / GATE_RATE;
                *slot = 0.5 * phase.sin();
            }
            let output = render(device.as_mut(), &input, 128);
            let late = output[24_000..]
                .iter()
                .fold(0.0_f64, |worst, sample| worst.max(sample.abs()));
            assert!(
                late > 1e-4,
                "{type_id} had nothing left half a second after the sound stopped: {late}"
            );
        }
    }

    #[test]
    fn no_reverb_makes_a_sound_out_of_silence() {
        for type_id in ["reverb", "plate", "spring"] {
            assert!(silence_in_silence_out(type_id), "{type_id}");
        }
    }

    #[test]
    fn an_old_projects_values_load_as_they_were_saved() {
        // ⛔⛔ TASK-643 widened two ranges at the top (Decay and Pre-Delay, on
        // both) and appended everything else. A project saved before holds its
        // controls as VALUES in panel order: every one loads exactly as it was
        // saved — the old tops included — and the appended controls take their
        // defaults, which are at rest.
        for (type_id, old) in [
            (
                "reverb",
                vec![
                    60.0, 12.0, 250.0, 0.0, 1.0, 3.0, 100.0, 200.0, 1_000.0, 1_000.0, 1.0, 100.0,
                ],
            ),
            (
                "plate",
                vec![
                    1.0, 8.0, 10.0, 20.0, 150.0, -1.0, 100.0, 100.0, 1_000.0, 1_000.0, 100.0,
                ],
            ),
        ] {
            let spec = registry::find(type_id).expect("on the roster");
            // ⚠ As the rack loads a saved device: each value at its place.
            let saved: Vec<(usize, f64)> = old.iter().copied().enumerate().collect();
            let device = registry::build_with(type_id, &saved, GATE_RATE, 512).expect("built");
            for (index, value) in old.iter().enumerate() {
                assert!(
                    (device.param(index) - value).abs() < 1e-12,
                    "{type_id}'s {} loaded {} where it was saved at {value}",
                    spec.params[index].id,
                    device.param(index)
                );
            }
            for index in old.len()..spec.params.len() {
                assert!(
                    (device.param(index) - spec.params[index].default).abs() < 1e-12,
                    "{type_id}'s appended {} is not at its default",
                    spec.params[index].id
                );
            }
        }
    }

    #[test]
    fn every_reverb_declares_no_latency() {
        // ⛔ **A pre-delay is not latency** — see `Reverb::latency_samples`.
        for type_id in ["reverb", "plate", "spring"] {
            assert_eq!(reverb(type_id).latency_samples(), 0, "{type_id}");
        }
    }
}
