// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne MIDI Modulator
// ─────────────────────────────────────────────────────────────────────────────

use super::midi_modulator;
use crate::device::{Block, Context, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::Params;
use crate::filter::{Band, Svf};

// `Wavelyne MIDI Modulator`'s control indices, in panel order.
/// Which track performs the modulation.
pub(super) const SOURCE: usize = 0;
/// How far ahead of the playhead it reads that part.
pub(super) const LOOKAHEAD: usize = 1;
/// How much velocity drives the targets.
pub(super) const VELOCITY: usize = 2;
/// How much the pitch does.
pub(super) const PITCH: usize = 3;
/// How much the note density does.
pub(super) const DENSITY: usize = 4;
/// How fast a target may move.
pub(super) const GLIDE: usize = 5;
/// How the move is shaped.
pub(super) const CURVE: usize = 6;
/// The first thing it drives.
pub(super) const TARGET_A: usize = 7;
/// The second.
pub(super) const TARGET_B: usize = 8;
/// Dry to wet.
pub(super) const MIX: usize = 9;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIX + 1;

/// ⛔ **How often a target is recomputed**, in milliseconds.
///
/// ▶ § 2: *"control rate 1 ms with slew error under 0.5 percent"*. ⚠ A control
/// rate rather than per sample, because a filter's coefficients cost a `tan`
/// and three divides to solve and a millisecond is forty times finer than the
/// ear resolves a filter sweep. ⛔ **And the solve happens on the tick** — once
/// at the start of a block and again whenever a tick moves a target, for both
/// channels at once. It used to run every sample, twice, re-solving a corner
/// that only a tick can move.
const MIDI_MODULATOR_CONTROL_MS: f64 = 1.0;

/// ⛔ **What one of `Wavelyne MIDI Modulator`'s two targets is pointed at.**
///
/// ⚠ **An enum rather than an index**, so the two targets and the gate that
/// measures them cannot disagree about what `2` means.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MidiModulatorTarget {
    /// The filter's corner.
    Cutoff,
    /// How hard the waveshaper is driven.
    Drive,
    /// How long the echo is.
    DelayTime,
    /// Nothing at all.
    Off,
}

impl MidiModulatorTarget {
    /// Which target `index` names.
    ///
    /// ⚠ **`Off` is index ZERO, and that is a crate-wide invariant** rather
    /// than a preference: `Params::on` answers `index >= 1`, so a control that
    /// offered `Off` anywhere else would read as *on* to every device that
    /// asked. `every_switch_in_the_crate_reads_off_then_on` caught this one
    /// with `Off` at index 3.
    fn of(index: usize) -> Self {
        match index {
            1 => Self::Cutoff,
            2 => Self::Drive,
            3 => Self::DelayTime,
            _ => Self::Off,
        }
    }
}

/// ⛔ **The longest echo `Delay Time` can reach**, in seconds.
const MIDI_MODULATOR_MAX_DELAY: f64 = 0.5;

/// `Wavelyne MIDI Modulator` — an effect performed by a MIDI clip rather than an LFO.
pub(crate) struct MidiModulator {
    /// Its controls.
    params: Params,
    /// The filter, one per channel.
    filter: [Svf; CHANNELS],
    /// The echo, one per channel.
    echo: [Vec<f64>; CHANNELS],
    /// Where each echo is writing.
    echo_cursor: usize,
    /// ⛔ The value each target has reached, `0.0 ..= 1.0`, after the slew.
    reached: [f64; 2],
    /// Frames until the next control tick.
    until_next: f64,
    /// ⛔ **Where the echo's read head is, in samples** — moved a step per
    /// SAMPLE towards what the last tick asked for, never jumped. `None` while
    /// no target drives the echo time.
    echo_now: Option<f64>,
    /// How far it moves each sample until the next tick.
    echo_step: f64,
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl MidiModulator {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            filter: [
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
                Svf::new(Band::low_pass(20_000.0, 0.707), 48_000.0),
            ],
            echo: [vec![0.0; 1], vec![0.0; 1]],
            echo_cursor: 0,
            reached: [0.0; 2],
            until_next: 0.0,
            echo_now: None,
            echo_step: 0.0,
            sample_rate: 48_000.0,
        }
    }

    /// ⛔⛔ **WHAT THE NOMINATED PART IS ASKING FOR**, `0.0 ..= 1.0`.
    ///
    /// ▶ § 2: *"velocity, pitch … and note density drive cutoff, drive and
    /// delay time"*. Each contributes what its depth control allows and the
    /// three are summed — a part played harder, higher and busier asks for
    /// more of all three at once, which is what a performance does.
    ///
    /// ⚠ **Read AHEAD of the playhead**, which is the whole advantage: an
    /// envelope follower hears the result and lags it, and a device that reads
    /// the score can start the move on the note's rise.
    fn asked_for(&self, context: &Context) -> f64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let source = self.params.get(midi_modulator::SOURCE) as usize;
        if source == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let beats = self.params.get(midi_modulator::LOOKAHEAD).round() as u32;
        let sounding = context.sounding_within(source, beats);
        let pulse = context.pulse_on(source);

        let velocity =
            f64::from(pulse.velocity) * self.params.get(midi_modulator::VELOCITY) / 100.0;

        // ⛔ **Pitch as a place on the keyboard**, from the highest note
        // sounding. ⚠ The highest rather than the lowest: a part's melody is
        // what a producer hears it *as*, and a held bass note under it should
        // not pin the modulation to the bottom of the range.
        let mut highest = None;
        for note in (0..128_u8).rev() {
            if sounding.contains(note) {
                highest = Some(note);
                break;
            }
        }
        let pitch = highest.map_or(0.0, |note| f64::from(note) / 127.0)
            * self.params.get(midi_modulator::PITCH)
            / 100.0;

        // ⛔ **Density against a full bar of sixteenths.** ⚠ Four notes in a
        // beat is busy; sixteen would be a roll, and a scale that only reached
        // its top on a roll would be a control nobody could use.
        const BUSY: f64 = 4.0;
        let density = (f64::from(pulse.density) / BUSY).min(1.0)
            * self.params.get(midi_modulator::DENSITY)
            / 100.0;

        (velocity + pitch + density).clamp(0.0, 1.0)
    }

    /// ⛔⛔ **HOW FAR TOWARDS ITS TARGET A SLEW MOVES IN ONE CONTROL TICK.**
    ///
    /// ▶ § 2: *"modulation reaches 90 percent of target within ±0.5 ms"* — of
    /// the time `Glide` names. ⚠ **A one-pole reaches 90 % at 2.3 time
    /// constants, not at one**, so a device that set the time constant to the
    /// dialled figure arrives at 63 % when the panel says it has arrived. That
    /// is the error every slew limiter ships with once; the 2.303 is what
    /// makes the control mean what it says.
    ///
    /// ⚠ Zero glide is instant, which is a jump rather than a very fast slew.
    fn slew(glide_s: f64) -> f64 {
        if glide_s <= 0.0 {
            return 1.0;
        }
        let constant = glide_s / 2.303;
        1.0 - (-(MIDI_MODULATOR_CONTROL_MS / 1_000.0) / constant).exp()
    }

    /// ⛔ **Both targets, in order, from where the slew has reached** — the
    /// cutoff, the drive and the echo time. ⚠ Points the filter at the cutoff
    /// too, once for both channels: the design is shared, the state is not.
    fn aim(&mut self, targets: [MidiModulatorTarget; 2]) -> (Option<f64>, f64, Option<f64>) {
        // ⛔ A target set to `Off` is not applied at all rather than applied at
        // zero — zero cutoff is silence, which is not what "off" means.
        let mut cutoff = None;
        let mut drive = 0.0;
        let mut delay = None;
        for (slot, target) in targets.iter().enumerate() {
            let value = self.reached[slot];
            match target {
                // ⚠ Two decades of sweep, from 200 Hz to 20 kHz, which is the
                // range a filter performed by a part wants.
                MidiModulatorTarget::Cutoff => cutoff = Some(200.0 * 100.0_f64.powf(value)),
                MidiModulatorTarget::Drive => drive = value,
                MidiModulatorTarget::DelayTime => delay = Some(value * MIDI_MODULATOR_MAX_DELAY),
                MidiModulatorTarget::Off => {}
            }
        }
        if let Some(hz) = cutoff {
            let design = Band::low_pass(hz.clamp(20.0, self.sample_rate * 0.45), 0.707)
                .coefficients(self.sample_rate);
            for filter in &mut self.filter {
                filter.set_coefficients(design);
            }
        }
        (cutoff, drive, delay)
    }

    /// ⛔ **`travel` shaped by `Curve`.**
    ///
    /// ⚠ Fifty per cent is a straight line, below it is concave and above it
    /// convex — so one control covers "opens late" and "opens early" without a
    /// second one to say which.
    fn shaped(&self, travel: f64) -> f64 {
        let curve = self.params.get(midi_modulator::CURVE) / 100.0;
        // ⚠ An exponent from 4 (concave) through 1 (linear) to 1/4 (convex).
        let exponent = 4.0_f64.powf(1.0 - curve * 2.0);
        travel.clamp(0.0, 1.0).powf(exponent)
    }
}

impl StockDevice for MidiModulator {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let room = (MIDI_MODULATOR_MAX_DELAY * sample_rate).ceil() as usize + 2;
        self.echo = [vec![0.0; room], vec![0.0; room]];
        self.echo_cursor = 0;
        self.reached = [0.0; 2];
        self.until_next = 0.0;
        self.echo_now = None;
        self.echo_step = 0.0;
        for filter in &mut self.filter {
            filter.set(Band::low_pass(20_000.0, 0.707), sample_rate);
            filter.reset();
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ **None, and the look-ahead does not change that.** Reading the
        // arrangement's structure ahead of the playhead costs no delay — it is
        // not a buffer. § 2.1a.
        0
    }

    fn reset(&mut self) {
        for lane in &mut self.echo {
            lane.fill(0.0);
        }
        self.echo_cursor = 0;
        for filter in &mut self.filter {
            filter.reset();
        }
        self.echo_now = None;
        self.echo_step = 0.0;
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        if frames == 0 {
            return;
        }

        let wanted = self.shaped(self.asked_for(&block.context));
        let glide_s = self.params.get(midi_modulator::GLIDE) / 1_000.0;
        let mix = self.params.get(midi_modulator::MIX) / 100.0;
        let targets = [
            MidiModulatorTarget::of(self.params.index_at(midi_modulator::TARGET_A)),
            MidiModulatorTarget::of(self.params.index_at(midi_modulator::TARGET_B)),
        ];

        // ⛔ **The slew, at the control rate.** § 2 asks for a millisecond
        // control rate and a slew error under half a per cent; a one-pole
        // reaches 90 % of its target in 2.3 time constants, so the coefficient
        // is scaled to put the *dialled* time at the 90 % point rather than at
        // a third of the way there.
        let tick = MIDI_MODULATOR_CONTROL_MS * self.sample_rate / 1_000.0;
        let coefficient = Self::slew(glide_s);

        let room = self.echo[0].len();
        // ⚠ What the targets ask for only moves when `reached` does — at the
        // start of the block, and on a tick — so it is solved there.
        let (mut cutoff, mut drive, _) = self.aim(targets);
        // ⚠ The furthest back a two-point read can reach in the ring.
        #[allow(clippy::cast_precision_loss)]
        let deepest = room.saturating_sub(2) as f64;
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            self.until_next -= 1.0;
            if self.until_next <= 0.0 {
                self.until_next += tick;
                for reached in &mut self.reached {
                    *reached += (wanted - *reached) * coefficient;
                }
                let delay;
                (cutoff, drive, delay) = self.aim(targets);
                // ⛔⛔ **THE ECHO TIME GLIDES BETWEEN TICKS.** The slew is
                // solved every millisecond — which is right — but the delay
                // it gave was then held as a whole number of samples until
                // the next tick: a staircase with a discontinuity every
                // millisecond, heard as a 1 kHz buzz on anything it moved.
                // Now the tick sets where the head is GOING, and it travels
                // there a step a sample, read between samples.
                match (delay, self.echo_now) {
                    (Some(seconds), Some(now)) => {
                        let goal = (seconds * self.sample_rate).clamp(0.0, deepest);
                        self.echo_step = (goal - now) / tick.max(1.0);
                    }
                    (Some(seconds), None) => {
                        self.echo_now = Some((seconds * self.sample_rate).clamp(0.0, deepest));
                        self.echo_step = 0.0;
                    }
                    (None, _) => {
                        self.echo_now = None;
                        self.echo_step = 0.0;
                    }
                }
            }
            let echo_at = match self.echo_now {
                Some(now) => {
                    let moved = (now + self.echo_step).clamp(0.0, deepest);
                    self.echo_now = Some(moved);
                    Some(moved)
                }
                None => None,
            };
            // ⛔ **Drive fades IN with itself.** At a drive of zero the stage
            // used to be skipped and at 0.001 it was a whole `tanh` — the
            // smallest move off zero was a step from clean to seven per cent
            // of saturation. Crossfading by the drive makes zero and nearly
            // zero sound nearly the same, and full drive what it was.
            let shaping = drive.clamp(0.0, 1.0);

            let at = self.echo_cursor;
            for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let dry = lane[index];
                let mut wet = dry;
                if cutoff.is_some() {
                    wet = self.filter[channel].process(wet);
                }
                if shaping > 0.0 {
                    // ⚠ A soft saturation, so full drive is loud rather than
                    // square.
                    let gain = 1.0 + shaping * 9.0;
                    let shaped = (wet * gain).tanh() / (1.0 + shaping * 2.0);
                    wet = shaping.mul_add(shaped - wet, wet);
                }
                // ⛔ **Written BEFORE it is read**, so an echo time of zero
                // is the sample that just arrived. The read used to come
                // first, and `behind == 0` then read the OLDEST slot — the one
                // about to be overwritten, half a second old — so a part
                // asking for no echo got a half-second one.
                self.echo[channel][at] = wet;
                if let Some(behind) = echo_at {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let whole = behind.floor() as usize;
                    let fraction = behind - behind.floor();
                    let newer = self.echo[channel][(at + room - whole) % room];
                    let older = self.echo[channel][(at + room - whole - 1) % room];
                    let heard = fraction.mul_add(older - newer, newer);
                    wet = wet * 0.5 + heard * 0.5;
                }
                lane[index] = dry + (wet - dry) * mix;
            }
            self.echo_cursor = (at + 1) % room;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::PitchSet;
    use crate::devices::timeline::test_util::{
        midi_modulator_notes, midi_modulator_on, performing, reined,
    };
    use crate::testing::{sine, GATE_RATE};
    use crate::{level, registry};

    #[test]
    fn reins_index_constants_name_the_controls_the_registry_has() {
        let spec = registry::find("midi_modulator").expect("in the roster");
        let ids = [
            "source",
            "lookahead",
            "velocity_depth",
            "pitch_track",
            "density_depth",
            "glide",
            "curve",
            "target_a",
            "target_b",
            "mix",
        ];
        assert_eq!(spec.params.len(), midi_modulator::COUNT);
        assert_eq!(spec.params.len(), ids.len());
        for (index, id) in ids.iter().enumerate() {
            assert_eq!(spec.params[index].id, *id, "at {index}");
        }
    }

    #[test]
    fn the_part_drives_the_target_and_a_silent_part_does_not() {
        // ⛔⛔ **THE WHOLE CLAIM**: *"an effect performed by a MIDI clip, not an
        // LFO"*. A device that read nothing would be an ordinary filter, and
        // the only way to tell is to change the part and hear the filter move.
        let render = |velocity: f32| -> f64 {
            let mut device = registry::build("midi_modulator", GATE_RATE, 512).expect("built");
            device.set_param(midi_modulator::SOURCE, 1.0);
            device.set_param(midi_modulator::VELOCITY, 100.0);
            device.set_param(midi_modulator::GLIDE, 0.0);
            device.set_param(midi_modulator::TARGET_A, 1.0);
            device.set_param(midi_modulator::MIX, 100.0);
            let sounding = [PitchSet::new(), midi_modulator_notes(&[60])];
            let pulse = [
                crate::device::TrackPulse::default(),
                crate::device::TrackPulse {
                    velocity,
                    density: 1,
                },
            ];
            // ⚠ A tone well above the closed cutoff and well below the open
            // one, so the filter's position is the only thing that can change
            // its level.
            let signal = crate::testing::sine(4_000.0, 0.5, 1 << 15, GATE_RATE);
            let out = reined(device.as_mut(), &signal, performing(&sounding, &pulse), 512);
            crate::testing::magnitude_at(&out[1 << 13..], 4_000.0, GATE_RATE)
        };

        let soft = render(0.0);
        let hard = render(1.0);
        assert!(
            hard > soft * 4.0,
            "a hard part opened the filter to {hard:.4} against {soft:.4} for a soft one"
        );
    }

    #[test]
    fn the_slew_reaches_ninety_per_cent_when_glide_says_it_should() {
        // ⛔⛔ **THE REALISM LOCK**, § 2: *"modulation reaches 90 percent of
        // target within ±0.5 ms; control rate 1 ms with slew error under 0.5
        // percent"*.
        //
        // ▶ **Measured on the control path, not through the filter.** A tone
        // at the cutoff reaches 90 % of its final level well after the *control*
        // does — the filter's own response near its corner is a curve, and
        // reading the audio measures the two together. § 2's claim is about the
        // modulation, so this iterates exactly what the device iterates.
        for glide_ms in [10.0_f64, 50.0, 100.0, 500.0] {
            let coefficient = MidiModulator::slew(glide_ms / 1_000.0);
            let mut reached = 0.0_f64;
            let mut ticks = 0_usize;
            while reached < 0.9 {
                reached += (1.0 - reached) * coefficient;
                ticks += 1;
                assert!(ticks < 100_000, "the slew never arrived at {glide_ms} ms");
            }
            // ⚠ One tick is one millisecond, so the count IS the time.
            #[allow(clippy::cast_precision_loss)]
            let at_ms = ticks as f64 * MIDI_MODULATOR_CONTROL_MS;
            assert!(
                (at_ms - glide_ms).abs() <= 0.5 + MIDI_MODULATOR_CONTROL_MS,
                "Glide at {glide_ms} ms reached 90 % at {at_ms} ms"
            );
        }

        // ⛔ **The presence half.** A coefficient of one would satisfy every
        // assertion above by arriving on the first tick.
        assert!(
            MidiModulator::slew(0.1) < 0.05,
            "a hundred-millisecond glide moves {} of the way in a millisecond",
            MidiModulator::slew(0.1)
        );
        assert!(
            (MidiModulator::slew(0.0) - 1.0).abs() < f64::EPSILON,
            "zero glide should be instant"
        );
    }

    #[test]
    fn the_same_part_renders_the_same_audio_twice() {
        // ⛔ § 2: *"identical MIDI renders byte-identical output"*. A
        // performed effect that drifted between renders would mean a bounce
        // did not match what the producer approved — the same claim `Wavelyne Granular Player`
        // makes about its seed, for the same reason.
        let render = || -> Vec<u64> {
            let mut device = registry::build("midi_modulator", GATE_RATE, 512).expect("built");
            device.set_param(midi_modulator::SOURCE, 1.0);
            device.set_param(midi_modulator::VELOCITY, 100.0);
            device.set_param(midi_modulator::DENSITY, 100.0);
            device.set_param(midi_modulator::PITCH, 100.0);
            device.set_param(midi_modulator::TARGET_A, 1.0);
            device.set_param(midi_modulator::TARGET_B, 3.0);
            device.set_param(midi_modulator::MIX, 100.0);
            let sounding = [PitchSet::new(), midi_modulator_notes(&[60, 67])];
            let pulse = [
                crate::device::TrackPulse::default(),
                crate::device::TrackPulse {
                    velocity: 0.8,
                    density: 3,
                },
            ];
            let signal = crate::testing::sine(1_000.0, 0.4, 1 << 15, GATE_RATE);
            reined(device.as_mut(), &signal, performing(&sounding, &pulse), 512)
                .iter()
                .map(|x| x.to_bits())
                .collect()
        };
        let once = render();
        let again = render();
        assert_eq!(once, again, "the same part rendered differently");
        let loudest = once
            .iter()
            .map(|bits| f64::from_bits(*bits).abs())
            .fold(0.0_f64, f64::max);
        assert!(loudest > 0.01, "there was nothing to compare");
    }

    #[test]
    fn an_echo_time_of_zero_is_the_sample_that_just_arrived() {
        // ⛔ **`behind == 0` read the OLDEST slot in the ring** — the one about
        // to be overwritten, half a second old — because the read came before
        // the write. A part asking for no echo got a half-second echo.
        let mut device = midi_modulator_on(3.0, 100.0, 0.0);
        let sounding = [PitchSet::new(), midi_modulator_notes(&[60])];
        let pulse = [
            crate::device::TrackPulse::default(),
            crate::device::TrackPulse {
                velocity: 0.0,
                density: 0,
            },
        ];
        let mut rng = crate::rng::stream(5, "test/rein/zero");
        let signal: Vec<f64> = (0..48_000).map(|_| 0.4 * rng.bipolar()).collect();
        let out = reined(device.as_mut(), &signal, performing(&sounding, &pulse), 480);
        let worst = out
            .iter()
            .zip(&signal)
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(
            worst < 1e-9,
            "an echo time of zero changed the signal by {worst:.4}"
        );
    }

    #[test]
    fn a_moving_echo_time_glides_rather_than_stepping_every_millisecond() {
        // ⛔ **The echo's read head jumped once per control tick.** The slew
        // is computed every millisecond — which is right — but the delay it
        // gives was then read as a whole number of samples until the next
        // tick, so a moving echo time was a staircase: a discontinuity every
        // millisecond, heard as a 1 kHz buzz on anything it moved.
        let mut device = midi_modulator_on(3.0, 100.0, 300.0);
        let sounding = [PitchSet::new(), midi_modulator_notes(&[60])];
        let pulse = |velocity: f32| {
            [
                crate::device::TrackPulse::default(),
                crate::device::TrackPulse {
                    velocity,
                    density: 0,
                },
            ]
        };
        // ⚠ **Half a second of the part asking for nothing first**, so the
        // line holds the tone as far back as the echo can reach — a read
        // head moving through a line that is still empty hears silence, and
        // the first version of this test measured that silence.
        let signal = sine(50.0, 0.4, 48_000, GATE_RATE);
        let (warm, measured) = signal.split_at(24_480);
        let resting = pulse(0.0);
        let _ = reined(device.as_mut(), warm, performing(&sounding, &resting), 480);
        let playing = pulse(1.0);
        let out = reined(
            device.as_mut(),
            measured,
            performing(&sounding, &playing),
            480,
        );
        let mut high = crate::filter::Cascade::butterworth(
            crate::filter::Shape::HighPass,
            1_000.0,
            4,
            GATE_RATE,
        );
        let total: f64 = out[480..14_400].iter().map(|s| s * s).sum();
        let above: f64 = out[..14_400]
            .iter()
            .enumerate()
            .map(|(index, s)| {
                let filtered = high.process(*s);
                if index >= 480 {
                    filtered * filtered
                } else {
                    0.0
                }
            })
            .sum();
        let db = level::power_to_db(above / total);
        assert!(
            db < -40.0,
            "a gliding echo time put {db:.1} dB of its output above 1 kHz"
        );
    }

    #[test]
    fn drive_leaves_the_signal_alone_as_it_goes_to_zero() {
        // ⛔ **At a drive of zero the stage was skipped; at a drive of 0.001 it
        // was a whole `tanh`** — so the smallest move off zero was a step from
        // clean to seven per cent of saturation. The stage now fades in with
        // the drive, so zero and nearly zero sound nearly the same.
        let mut device = midi_modulator_on(2.0, 1.0, 0.0);
        let sounding = [PitchSet::new(), midi_modulator_notes(&[60])];
        let pulse = [
            crate::device::TrackPulse::default(),
            crate::device::TrackPulse {
                velocity: 0.1,
                density: 0,
            },
        ];
        let signal = sine(300.0, 0.5, 24_000, GATE_RATE);
        let out = reined(device.as_mut(), &signal, performing(&sounding, &pulse), 480);
        let worst = out[480..]
            .iter()
            .zip(&signal[480..])
            .fold(0.0_f64, |w, (a, b)| w.max((a - b).abs()));
        assert!(
            worst < 0.005,
            "a thousandth of drive moved a 0.5 sine by {worst:.4}"
        );
    }

    #[test]
    fn a_target_set_to_off_is_not_applied_at_zero() {
        // ⛔ **`Off` and "at the bottom of its range" are different things.** A
        // cutoff at zero is silence; a cutoff that is off is a filter that is
        // not there. The first version of a device like this always ships the
        // first one.
        let mut device = registry::build("midi_modulator", GATE_RATE, 512).expect("built");
        device.set_param(midi_modulator::SOURCE, 0.0);
        device.set_param(midi_modulator::TARGET_A, 0.0);
        device.set_param(midi_modulator::TARGET_B, 0.0);
        device.set_param(midi_modulator::MIX, 100.0);
        let signal = crate::testing::sine(8_000.0, 0.5, 1 << 14, GATE_RATE);
        let out = reined(device.as_mut(), &signal, performing(&[], &[]), 512);
        let before = crate::testing::magnitude_at(&signal[1 << 12..], 8_000.0, GATE_RATE);
        let after = crate::testing::magnitude_at(&out[1 << 12..], 8_000.0, GATE_RATE);
        assert!(
            (after / before - 1.0).abs() < 0.01,
            "both targets off still changed the signal by {:.3}",
            after / before
        );
    }
}
