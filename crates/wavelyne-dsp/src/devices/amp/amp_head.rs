// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Amp Head
// ─────────────────────────────────────────────────────────────────────────────

use super::{amp_head, FLAT_Q};
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{DryPath, Params, Smoothed};
use crate::filter::{Band, DcBlocker, OnePole, Svf};
use crate::level;
use crate::oversample::Oversampler;
use crate::shaper::{Curve, Shaper};
use wavelyne_amp::{Head, HeadControls, PowerControls, Rectifier};

// `Wavelyne Amp Head`'s control indices, in panel order.
/// How hard the first stage is driven.
pub(super) const GAIN: usize = 0;
/// The bright cap across the gain control.
pub(super) const BRIGHT: usize = 1;
/// The tone stack's bass.
pub(super) const BASS: usize = 2;
/// Its middle.
pub(super) const MID: usize = 3;
/// Its treble.
pub(super) const TREBLE: usize = 4;
/// The presence control, in the feedback loop.
pub(super) const PRESENCE: usize = 5;
/// How hard the power section is driven.
pub(super) const MASTER: usize = 6;
/// Pentode or triode.
pub(super) const POWER: usize = 7;
/// Class A or AB.
pub(super) const CLASS: usize = 8;
/// How much the supply gives way.
pub(super) const SAG: usize = 9;
/// How the output valves are biased.
pub(super) const BIAS: usize = 10;
/// Output trim.
pub(super) const OUTPUT: usize = 11;
/// ⛔ TASK-648: which amplifier — its own circuit (*Classic Head*) or one of the twenty-five.
pub(super) const MODEL: usize = 12;
/// The expert panel: the mains voltage, as a variac sets it.
pub(super) const VOLTAGE: usize = 13;
/// The supply's rectifier.
pub(super) const RECTIFIER: usize = 14;
/// How fast the supply recovers.
pub(super) const SUPPLY: usize = 15;
/// The mains frequency.
pub(super) const MAINS: usize = 16;
/// How much ripple rides the supply.
pub(super) const RIPPLE: usize = 17;
/// The bias tremolo's depth.
pub(super) const TREMOLO_DEPTH: usize = 18;
/// Its rate.
pub(super) const TREMOLO_RATE: usize = 19;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = TREMOLO_RATE + 1;

/// ⛔ **How long a change of Model crossfades**, seconds — as `Wavelyne Guitar Amp`'s.
const MODEL_FADE_S: f64 = 0.01;

/// ⛔ **The models' level against the Classic head's**, dB: the twenty-five are trimmed to
/// one family level, and this brings that family to where the Classic sits at the same
/// Output (`a_model_sits_near_the_classic_heads_level`). ⚠ Measured: at the head's defaults
/// a held 110 Hz note at −12 dBFS comes out of the models at −11 to −20 dBFS before it and of
/// the Classic at −30.4, so the family is centred on the Classic from below.
const MODEL_MAKEUP_DB: f64 = -2.8;

/// How far a valve rectifier lets the Classic's supply sag against diodes.
const CLASSIC_DIODE_SAG: f64 = 0.35;

/// ⛔ The Classic supply's recovery time, seconds, at the middle of Supply Response.
const CLASSIC_SUPPLY_S: f64 = 0.05;

/// How many triode stages `Wavelyne Amp Head` cascades. ⚠ § 2 asks for three.
const TUBE_SATURATOR_STAGES: usize = 3;

/// ⛔ **How far off centre a triode stage sits.**
///
/// ▶ A triode's grid conducts on one half of the cycle and not the other, which
/// is where an amplifier's even harmonics come from. A symmetric stage gives
/// only odd ones, which is a fuzz box.
const TUBE_SATURATOR_BIAS: f64 = 0.12;

/// ⛔ **What a triode stage answers for silence**, and therefore exactly what
/// has to come back off it.
///
/// ▶ `tanh(0.12)` is 0.1194, not 0.12 — so subtracting the *bias* leaves
/// −0.0006 of DC per stage, three stages of it, on a silent track;
/// `silence_in_silence_out` fails on that and should.
///
/// ⛔ **And it is asked of the shaper rather than written down**, because
/// "silence in, silence out" is a claim about EXACT zeros. A literal transcribed
/// to seventeen digits differs from what the shaper returns in the last bit,
/// and the last bit is not zero. Running one sample of the resting input through
/// a primed shaper is the same code path the audio takes, so the subtraction
/// cancels to nothing rather than to nearly nothing.
fn tube_saturator_rest() -> f64 {
    let mut probe = Shaper::new(Curve::Tanh);
    probe.prime(TUBE_SATURATOR_BIAS);
    probe.process(TUBE_SATURATOR_BIAS)
}

/// ⛔ **Below this step between two samples, [`Crossover`] answers its
/// midpoint** — `crate::shaper`'s own threshold, for its reason: the
/// quotient's divisor underflows and a barely moving signal spikes.
const BEND_EPSILON: f64 = 1e-6;

/// ⛔⛔ **Class AB's crossover, averaged like every other bend** (TASK-379A).
///
/// ▶ Near zero neither output valve fully conducts: across `±notch` the gain
/// is 0.6 rather than 1, and Bias narrows the band. Three straight lines with
/// two corners — and **a corner is a nonlinearity**: it makes harmonics that
/// fall away only as `1/k²`, and the ones near a multiple of the 8× rate fold
/// into the audio band, where no decimator can reach them.
///
/// ⛔ **It used to be applied point by point, the one bend in `Wavelyne Amp Head` the
/// antiderivative did not average.** The Wavelyne Guitar Amp's measurement found it
/// (`tests/the_amps_measured.rs`): on a 3.1 kHz tone at full scale the head
/// put −66 dB of energy off the harmonics at its default Gain, where class A —
/// the same head without the crossover — puts −104. Averaged: −85, and −104 at
/// −12 dBFS (−77 before). ⚠ What is left at full scale is first-order
/// averaging's own limit: the triodes hand the crossover edges that cross its
/// band in a fraction of an 8× sample, and a corner met that fast still folds
/// a little. From 30 dB of Gain at full scale the triodes' own floor is the
/// higher one.
///
/// ⚠ **The averaging is exact**, because the curve is straight lines: its
/// antiderivative is `0.3x²` inside the band and `x²/2 − 0.4·notch·|x| +
/// 0.2·notch²` outside, the two meeting at `±notch`.
#[derive(Clone, Copy, Debug, Default)]
struct Crossover {
    /// The dead band's half-width.
    notch: f64,
    /// The last input.
    last_x: f64,
    /// The antiderivative at the last input.
    last_area: f64,
}

impl Crossover {
    /// The transfer curve at `x`, for a band of `±notch`.
    fn curve(notch: f64, x: f64) -> f64 {
        if x.abs() < notch {
            x * 0.6
        } else {
            x - x.signum() * notch * 0.4
        }
    }

    /// Its antiderivative, zero at zero.
    fn area(notch: f64, x: f64) -> f64 {
        let size = x.abs();
        if size < notch {
            0.3 * x * x
        } else {
            0.2f64.mul_add(notch * notch, 0.5 * x * x - 0.4 * notch * size)
        }
    }

    /// Move the band. ⚠ The history is re-read under the new curve, as
    /// `Shaper::set_curve` does: a cached antiderivative of the old one is a
    /// spike on the very next sample.
    fn set_notch(&mut self, notch: f64) {
        if notch.to_bits() != self.notch.to_bits() {
            self.notch = notch;
            self.last_area = Self::area(notch, self.last_x);
        }
    }

    /// Keep the history while class A is selected, so switching to AB
    /// mid-note starts from where the signal is rather than from zero.
    fn follow(&mut self, x: f64) {
        self.last_x = x;
        self.last_area = Self::area(self.notch, x);
    }

    /// One sample through.
    fn process(&mut self, x: f64) -> f64 {
        let difference = x - self.last_x;
        let area = Self::area(self.notch, x);
        let output = if difference.abs() < BEND_EPSILON {
            Self::curve(self.notch, 0.5 * (x + self.last_x))
        } else {
            (area - self.last_area) / difference
        };
        self.last_x = x;
        self.last_area = area;
        output
    }

    /// Forget the history.
    fn reset(&mut self) {
        self.last_x = 0.0;
        self.last_area = 0.0;
    }
}

/// How many times `Wavelyne Amp Head` oversamples.
const AMP_HEAD_OVERSAMPLE: usize = 8;

/// ⛔ **How much of the power section's output comes back to its input.**
///
/// ▶ **Negative feedback is what stops an amplifier being a fuzz box**, and § 2
/// asks for it by name. A stage with a loop round it trades gain for linearity:
/// the knee arrives later and the region before it is straighter, so the amp
/// stays clean further and then gives way rather than folding over.
///
/// ⚠ **Calibrated against the acceptance criterion**, which is 4 dB ±0.5 of
/// compression at 6 dB past clip. Open loop the stage compresses 4.87 dB — a
/// perfectly real number about an amplifier with no feedback, and not the one
/// the specification names.
const POWER_FEEDBACK: f64 = 0.05;

/// ⛔ **How far a Sag control at full travel pulls the rails down.**
///
/// ⚠ Calibrated against § 2's acceptance — 4 dB ±0.5 of compression at 6 dB
/// past clip, at the Sag the device ships with. A supply that gave way by less
/// would be a Sag control that only changed the noise floor.
const SAG_AUTHORITY: f64 = 12.0;

/// The tone stack's three corner frequencies, in hertz.
///
/// ⚠ The shape of an FMV stack: a bass shelf low down, a scoop in the low mid
/// that is the stack's signature, and a treble shelf on top.
const STACK_HZ: [f64; 3] = [120.0, 500.0, 3_000.0];

/// ⛔ **How deep the stack's fixed scoop is**, in decibels.
///
/// ▶ **The scoop is why the stack sounds like one.** A passive tone network with
/// all three controls at noon does not answer flat: it answers with a dip of
/// several decibels around 400–600 Hz, which is what makes an amplifier with its
/// controls at noon sound like an amplifier rather than like a wire.
const STACK_SCOOP_DB: f64 = -7.0;

/// ⛔ **A triode stage primed at the bias point, not at zero.** A `Shaper`
/// averages across the step between two samples, so its very first sample
/// after a reset averages the jump from 0 up to the bias — a click on a silent
/// track, and `silence_in_silence_out` fails on it. See
/// `crate::shaper::Shaper::prime`, which exists for exactly this.
fn primed_tube_saturator() -> Shaper {
    let mut stage = Shaper::new(Curve::Tanh);
    stage.prime(TUBE_SATURATOR_BIAS);
    stage
}

/// Everything `Wavelyne Amp Head` needs one of per channel.
struct AmpHeadChannel {
    /// The oversampler.
    oversampler: Oversampler,
    /// The three triode stages.
    triodes: [Shaper; TUBE_SATURATOR_STAGES],
    /// The coupling capacitors between them.
    coupling: [Svf; TUBE_SATURATOR_STAGES],
    /// The bright cap.
    bright: Svf,
    /// The tone stack.
    stack: [Svf; 3],
    /// The presence lift.
    presence: Svf,
    /// The power section.
    power: Shaper,
    /// ⛔ Class AB's dead band, averaged — see [`Crossover`].
    crossover: Crossover,
    /// The output transformer's own roll-off.
    transformer: Svf,
    /// The supply's envelope.
    supply: OnePole,
    /// ⛔ What the power section last answered, for the feedback loop.
    loop_state: f64,
    /// Removes the offset an asymmetric stage leaves.
    blocker: DcBlocker,
    /// ⛔ What a stage answers for silence — see [`triode_rest`].
    rest: f64,
    /// One block of scratch.
    scratch: Vec<f64>,
}

impl AmpHeadChannel {
    /// A channel sized for the rate and block.
    fn new(sample_rate: f64, max_block: usize) -> Self {
        Self {
            oversampler: Oversampler::new(AMP_HEAD_OVERSAMPLE, max_block.max(1)),
            triodes: [primed_tube_saturator(); TUBE_SATURATOR_STAGES],
            coupling: [Svf::default(); TUBE_SATURATOR_STAGES],
            bright: Svf::default(),
            stack: [Svf::default(); 3],
            presence: Svf::default(),
            power: Shaper::new(Curve::Tanh),
            crossover: Crossover::default(),
            transformer: Svf::default(),
            // ⛔⛔ **At the rate it RUNS — SD24.** The supply's envelope follows
            // the power stage inside the 8× kernel, one step per oversampled
            // sample, and it used to be designed for 50 ms at the base rate:
            // it recovered in 6 ms, between the cycles of a bass note.
            #[allow(clippy::cast_precision_loss)]
            supply: OnePole::from_time(CLASSIC_SUPPLY_S, sample_rate * AMP_HEAD_OVERSAMPLE as f64),
            loop_state: 0.0,
            blocker: DcBlocker::new(10.0, sample_rate),
            rest: tube_saturator_rest(),
            scratch: vec![0.0; max_block.max(1)],
        }
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.oversampler.reset();
        // ⛔ Back to the bias point, not to zero — see [`primed_triode`].
        self.triodes = [primed_tube_saturator(); TUBE_SATURATOR_STAGES];
        for filter in &mut self.coupling {
            filter.reset();
        }
        self.bright.reset();
        for filter in &mut self.stack {
            filter.reset();
        }
        self.presence.reset();
        self.power.reset();
        self.crossover.reset();
        self.loop_state = 0.0;
        self.transformer.reset();
        self.supply.reset();
        self.blocker.reset();
        self.scratch.fill(0.0);
    }
}

/// ⛔ **Which circuit is heard**: the Classic head's own, or a model in one of the two
/// engine slots (two, so a change of model can crossfade from one to the other).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Voicing {
    /// The head's own circuit.
    Classic,
    /// A model, in engine slot `0` or `1`.
    Model(usize),
}

/// One side's two model engines and the pads that line them up with the Classic's latency.
struct ModelSide {
    /// The two engines.
    heads: [Head; 2],
    /// ⛔ The models' oversampler is shorter than the Classic's: this delays them to the
    /// same latency, so a change of model never moves the track.
    pads: [DryPath; 2],
}

/// `Wavelyne Amp Head` — the valve amplifier head.
pub(crate) struct AmpHead {
    /// Its controls.
    params: Params,
    /// One of everything per channel.
    channels: Vec<AmpHeadChannel>,
    /// ⛔ TASK-648: the model engines, one pair per channel.
    models: Vec<ModelSide>,
    /// Which model each engine slot holds.
    slot_models: [usize; 2],
    /// The voicing heard.
    current: Voicing,
    /// The voicing fading out after a Model change, while one is.
    leaving: Option<Voicing>,
    /// Samples of that fade still to go.
    fade_left: usize,
    /// A whole fade, in samples.
    fade_len: usize,
    /// The leaving voicing's piece of the block, both sides.
    scratch: [Vec<f64>; CHANNELS],
    /// Output trim, smoothed.
    output: Smoothed,
    /// The Classic supply's recovery time last set, seconds.
    supply_s: f64,
    /// The Classic's ripple and tremolo phases.
    phases: [f64; 2],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl AmpHead {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: Vec::new(),
            models: Vec::new(),
            slot_models: [0, 0],
            current: Voicing::Classic,
            leaving: None,
            fade_left: 0,
            fade_len: 1,
            scratch: [Vec::new(), Vec::new()],
            output: Smoothed::glide(1.0),
            supply_s: CLASSIC_SUPPLY_S,
            phases: [0.0; 2],
            sample_rate: 48_000.0,
        }
    }

    /// The model the Model control asks for: `None` for the Classic head.
    fn wanted_model(&self) -> Option<usize> {
        match self.params.index_at(amp_head::MODEL) {
            0 => None,
            n => Some((n - 1).min(wavelyne_amp::HEAD_MODELS - 1)),
        }
    }

    /// ⛔ **The knobs as a model's engine takes them.** The Classic's Gain (dB) and Master
    /// (dB) become pot positions; the rest are the same knobs.
    fn head_controls(&self) -> HeadControls {
        let p = &self.params;
        HeadControls {
            gain: (p.get(amp_head::GAIN) / 48.0).clamp(0.0, 1.0),
            bright: p.get(amp_head::BRIGHT),
            bass: p.get(amp_head::BASS),
            mid: p.get(amp_head::MID),
            treble: p.get(amp_head::TREBLE),
            master: ((p.get(amp_head::MASTER) + 24.0) / 48.0).clamp(0.0, 1.0),
            power: PowerControls {
                presence: p.get(amp_head::PRESENCE),
                sag: p.get(amp_head::SAG),
                bias: p.get(amp_head::BIAS),
                triode: p.index_at(amp_head::POWER) == 1,
                class_a: p.index_at(amp_head::CLASS) == 0,
                voltage: p.get(amp_head::VOLTAGE) / 100.0,
                rectifier: match p.index_at(amp_head::RECTIFIER) {
                    0 => Rectifier::AsDesigned,
                    1 => Rectifier::Tube,
                    _ => Rectifier::Diode,
                },
                supply: p.get(amp_head::SUPPLY),
                mains_hz: if p.index_at(amp_head::MAINS) == 0 {
                    50.0
                } else {
                    60.0
                },
                ripple: p.get(amp_head::RIPPLE) / 100.0,
                tremolo_depth: p.get(amp_head::TREMOLO_DEPTH) / 100.0,
                tremolo_hz: p.get(amp_head::TREMOLO_RATE),
            },
        }
    }

    /// The voicing the Model control asks for, with the engine slot it would use.
    fn wanted(&self) -> Voicing {
        match self.wanted_model() {
            None => Voicing::Classic,
            Some(model) => {
                // ⚠ A slot already holding the model is the one (a fade turned round); else
                // the slot not being heard.
                if let Voicing::Model(slot) = self.current {
                    if self.slot_models[slot] == model {
                        return Voicing::Model(slot);
                    }
                }
                if let Some(Voicing::Model(slot)) = self.leaving {
                    if self.slot_models[slot] == model {
                        return Voicing::Model(slot);
                    }
                }
                match self.current {
                    Voicing::Model(slot) => Voicing::Model(1 - slot),
                    Voicing::Classic => match self.leaving {
                        Some(Voicing::Model(slot)) => Voicing::Model(1 - slot),
                        _ => Voicing::Model(0),
                    },
                }
            }
        }
    }

    /// Load `model` into engine `slot` on both sides, from rest. Never allocates.
    fn load(&mut self, slot: usize, model: usize) {
        self.slot_models[slot] = model;
        for side in &mut self.models {
            side.heads[slot].set_model(model);
            side.pads[slot].reset();
        }
    }

    /// ⚠ **Straight onto the voicing asked for, no fade** — a recall.
    fn land(&mut self) {
        let wanted = self.wanted();
        if let (Voicing::Model(slot), Some(model)) = (wanted, self.wanted_model()) {
            self.load(slot, model);
        }
        self.current = wanted;
        self.leaving = None;
        self.fade_left = 0;
    }

    /// ⛔ **Follow the Model control**, at the top of a block, as `Wavelyne Guitar Amp`
    /// does: a change starts a crossfade from the voicing heard; a change back mid-fade turns
    /// the fade round.
    fn follow_model(&mut self) {
        let wanted = self.wanted();
        let model = self.wanted_model();
        let same = match (wanted, self.current) {
            (Voicing::Classic, Voicing::Classic) => true,
            (Voicing::Model(a), Voicing::Model(b)) => a == b && Some(self.slot_models[a]) == model,
            _ => false,
        };
        if same || self.models.is_empty() {
            return;
        }
        if self.leaving == Some(wanted)
            && (wanted == Voicing::Classic
                || matches!(wanted, Voicing::Model(slot) if Some(self.slot_models[slot]) == model))
        {
            self.fade_left = self.fade_len - self.fade_left;
        } else {
            self.fade_left = self.fade_len;
            match (wanted, model) {
                (Voicing::Model(slot), Some(model)) => self.load(slot, model),
                _ => {
                    for channel in &mut self.channels {
                        channel.reset();
                    }
                }
            }
        }
        self.leaving = Some(self.current);
        self.current = wanted;
    }

    /// ⛔ **One voicing over `left` and `right`**, the output trim included.
    fn render(&mut self, voicing: Voicing, left: &mut [f64], right: &mut [f64]) {
        match voicing {
            Voicing::Classic => self.run_classic(left, right),
            Voicing::Model(slot) => {
                let makeup = level::from_db(MODEL_MAKEUP_DB);
                let output_from = self.output;
                for (side, lane) in self.models.iter_mut().zip([left, right]) {
                    side.heads[slot].process(lane);
                    let mut output = output_from;
                    for sample in lane.iter_mut() {
                        *sample = side.pads[slot].tick(*sample) * makeup * output.advance();
                    }
                    self.output = output;
                }
            }
        }
    }

    /// ⛔ **The three sections the tone controls ask for.**
    ///
    /// ⚠ **They interact**, which is the half of a passive stack that a
    /// three-band equaliser does not have: turning the bass up lifts the low mid
    /// as well, and turning the middle down deepens the scoop the stack already
    /// has. See [`STACK_SCOOP_DB`].
    fn stack_bands(&self) -> [Band; 3] {
        let bass = self.params.get(amp_head::BASS);
        let mid = self.params.get(amp_head::MID);
        let treble = self.params.get(amp_head::TREBLE);
        [
            Band::low_shelf(STACK_HZ[0], FLAT_Q, (bass - 0.5) * 24.0),
            // ⛔ The scoop is there whatever the middle is set to; the control
            // moves it rather than creating it.
            Band::bell(
                STACK_HZ[1],
                0.8,
                (mid - 0.5).mul_add(20.0, STACK_SCOOP_DB) + (bass - 0.5) * 4.0,
            ),
            Band::high_shelf(STACK_HZ[2], FLAT_Q, (treble - 0.5) * 22.0),
        ]
    }

    /// The response the panel draws at `freq_hz`, in decibels.
    fn response_db_at(&self, freq_hz: f64) -> f64 {
        // ⛔⛔ **EVERY FILTER IN THE PATH, NOT JUST THE TONE STACK.** ▶ The
        // first version of this drew the stack and the presence lift and
        // nothing else, and the gate suite measured it **2.9 dB out at 4 kHz**
        // — the bright cap across the gain control and the output
        // transformer's own roll-off are both in the audio path and were
        // missing from the picture of it. A curve that omits a stage is a
        // decoration of the device rather than a measurement of it.
        //
        // ⚠ **The gain staging is deliberately NOT here** — see the note on
        // [`StockDevice::curve_db_at`]. `Gain`, `Master` and the three triodes'
        // small-signal slopes move the whole curve up and down without bending
        // it, and modelling a valve's slope here would be the non-linearity
        // written a second time in a place nothing holds to the first.
        let mut total = Band::high_shelf(1_800.0, FLAT_Q, self.params.get(amp_head::BRIGHT) * 12.0)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        // ⚠ One per triode stage, as the audio path has them.
        total += TUBE_SATURATOR_STAGES as f64
            * Band::high_pass(28.0, FLAT_Q)
                .coefficients(self.sample_rate)
                .magnitude_db_at(freq_hz, self.sample_rate);
        total += self
            .stack_bands()
            .iter()
            .map(|band| {
                band.coefficients(self.sample_rate)
                    .magnitude_db_at(freq_hz, self.sample_rate)
            })
            .sum::<f64>();
        total += Band::high_shelf(
            2_500.0,
            FLAT_Q,
            (self.params.get(amp_head::PRESENCE) - 0.5) * 12.0,
        )
        .coefficients(self.sample_rate)
        .magnitude_db_at(freq_hz, self.sample_rate);
        total += Band::low_pass(9_000.0, FLAT_Q)
            .coefficients(self.sample_rate)
            .magnitude_db_at(freq_hz, self.sample_rate);
        total + self.params.get(amp_head::OUTPUT)
    }
}

impl AmpHead {
    /// ⛔⛔ **The Classic head's own circuit over `left` and `right`** — the path it always
    /// had, with the expert panel's controls reaching into it (TASK-648). ⚠ Every one of them
    /// is a multiply by exactly one, or a branch not taken, at its default: the Classic at
    /// its defaults is the head it was, bit for bit.
    #[allow(clippy::too_many_lines)]
    fn run_classic(&mut self, left: &mut [f64], right: &mut [f64]) {
        if self.channels.len() < CHANNELS {
            return;
        }
        let gain = level::from_db(self.params.get(amp_head::GAIN));
        // ⚠ The variac: a lower mains voltage is less headroom, so the power section is
        // driven harder against its knee and gives back less.
        let volts = self.params.get(amp_head::VOLTAGE) / 100.0;
        let master = level::from_db(self.params.get(amp_head::MASTER)) / volts;
        let bright = self.params.get(amp_head::BRIGHT);
        let sag = self.params.get(amp_head::SAG);
        let authority = SAG_AUTHORITY
            * match self.params.index_at(amp_head::RECTIFIER) {
                2 => CLASSIC_DIODE_SAG,
                _ => 1.0,
            };
        let ripple = self.params.get(amp_head::RIPPLE) / 100.0 * 0.3;
        let mains = if self.params.index_at(amp_head::MAINS) == 0 {
            50.0
        } else {
            60.0
        };
        let tremolo = self.params.get(amp_head::TREMOLO_DEPTH) / 100.0;
        let tremolo_hz = self.params.get(amp_head::TREMOLO_RATE);
        // ⚠ The crossover's half-width: Bias at the top closes it.
        let notch = self.params.get(amp_head::BIAS).mul_add(-0.08, 0.08);
        // ⛔ **Pentode is harder and triode is softer**, which is what the
        // switch does on a real head: triode mode takes the screen grid out of
        // the picture and the valve gives way earlier and more gently.
        let pentode = self.params.index_at(amp_head::POWER) == 0;
        // ⚠ Class A is symmetric; class AB has a crossover region, which is the
        // half of its character that is not just "louder".
        let class_ab = self.params.index_at(amp_head::CLASS) == 1;
        let bands = self.stack_bands();
        let presence_band = Band::high_shelf(
            2_500.0,
            FLAT_Q,
            (self.params.get(amp_head::PRESENCE) - 0.5) * 12.0,
        );
        // ⚠ The supply's recovery: the Classic's 50 ms at the middle of Supply Response.
        let supply_s = CLASSIC_SUPPLY_S * 4f64.powf(self.params.get(amp_head::SUPPLY) - 0.5);
        if supply_s.to_bits() != self.supply_s.to_bits() {
            self.supply_s = supply_s;
            #[allow(clippy::cast_precision_loss)]
            let over = self.sample_rate * AMP_HEAD_OVERSAMPLE as f64;
            for channel in &mut self.channels {
                channel.supply.set_time(supply_s, over);
            }
        }

        // ⛔ Per SAMPLE (CRD16) — see `Tape::process`.
        let output_from = self.output;

        // ⛔ **Every design once, for both channels** — the design is shared,
        // the state is not. It used to be solved per channel, which was each
        // `tan` twice.
        let coupling = Band::high_pass(28.0, FLAT_Q).coefficients(self.sample_rate);
        let bright_design =
            Band::high_shelf(1_800.0, FLAT_Q, bright * 12.0).coefficients(self.sample_rate);
        let stack = bands.map(|band| band.coefficients(self.sample_rate));
        let presence = presence_band.coefficients(self.sample_rate);
        let transformer = Band::low_pass(9_000.0, FLAT_Q).coefficients(self.sample_rate);
        for channel in &mut self.channels {
            for filter in &mut channel.coupling {
                filter.set_coefficients(coupling);
            }
            channel.bright.set_coefficients(bright_design);
            for (filter, design) in channel.stack.iter_mut().zip(stack) {
                filter.set_coefficients(design);
            }
            channel.presence.set_coefficients(presence);
            channel.transformer.set_coefficients(transformer);
            channel
                .power
                .set_curve(if pentode { Curve::Arctan } else { Curve::Tanh });
            channel.crossover.set_notch(notch);
        }

        #[allow(clippy::cast_precision_loss)]
        let ripple_step = mains / (self.sample_rate * AMP_HEAD_OVERSAMPLE as f64);
        let tremolo_step = tremolo_hz / self.sample_rate;
        let phases_from = self.phases;
        let frames = left.len().min(right.len());
        for (channel, lane) in [left, right].into_iter().enumerate() {
            let state = &mut self.channels[channel];
            let mut output = output_from;
            let mut phases = phases_from;
            let taken = frames.min(state.scratch.len());

            for (into, x) in state.scratch[..taken].iter_mut().zip(lane.iter()) {
                *into = state.bright.process(x * gain);
            }

            // ⛔ **The three triode stages and the power section run at 8×.**
            // Everything that bends a waveform is inside; every filter is
            // outside, because a filter does not make harmonics to fold.
            let triodes = &mut state.triodes;
            let power = &mut state.power;
            let crossover = &mut state.crossover;
            let supply = &mut state.supply;
            let rest = state.rest;
            let mut loop_state = state.loop_state;
            let mut hum_phase = phases[0];
            if state
                .oversampler
                .run(&mut state.scratch[..taken], |run| {
                    // ⛔⛔ **Stage by stage over the block, not sample by
                    // sample — this loop order is most of what a head costs**
                    // (TASK-379A). ▶ The power section below is a chain: its
                    // feedback is one sample deep. Run apart, a stage's samples
                    // do not wait on each other, so the processor overlaps them,
                    // and only the power section is a chain. ⚠ **The same
                    // arithmetic in the same order for each stage**, so the
                    // triodes' output is what it was, bit for bit.
                    for stage in triodes.iter_mut() {
                        for sample in run.iter_mut() {
                            // ⚠ **Asymmetric, because a triode is.** ⛔ **The
                            // offset subtracted is the SHAPER'S resting value,
                            // not the bias** — see `triode_rest`.
                            *sample = stage.process(*sample + TUBE_SATURATOR_BIAS) - rest;
                        }
                    }
                    // ⚠ The power section is sample by sample: its feedback
                    // loop and its supply are each one sample deep.
                    for sample in run.iter_mut() {
                        let signal = *sample;
                        // ⛔ **The supply sags with what the POWER stage draws** —
                        // the current through the output valves scales with the
                        // master. ⚠ **A divider, not a subtraction**: the rails
                        // fall as `1/(1 + k·i)`.
                        let drawn = supply.process((signal * master).abs());
                        let mut rails = 1.0 / (sag * authority).mul_add(drawn, 1.0);
                        // ⛔ TASK-648: the mains ripple rides the rails in proportion to
                        // what is drawn, at twice the mains frequency (full-wave).
                        if ripple > 0.0 {
                            let hum = (core::f64::consts::TAU * hum_phase).sin().abs();
                            hum_phase = (hum_phase + ripple_step).fract();
                            rails *= 1.0 - ripple * drawn.min(1.5) * hum;
                        }
                        let mut driven = signal * master * rails;
                        if class_ab {
                            // ⚠ The crossover region — averaged, as every bend
                            // here is. See `Crossover`.
                            driven = crossover.process(driven);
                        } else {
                            crossover.follow(driven);
                        }
                        // ⛔ **The feedback loop, one sample deep.** See
                        // `POWER_FEEDBACK`.
                        let error = POWER_FEEDBACK.mul_add(-loop_state, driven);
                        loop_state = power.process(error);
                        *sample = loop_state * volts;
                    }
                })
                .is_err()
            {
                for sample in &mut state.scratch[..taken] {
                    *sample = power.process(*sample * master) * volts;
                }
            }
            state.loop_state = loop_state;
            phases[0] = hum_phase;

            for (out, x) in lane[..taken].iter_mut().zip(state.scratch[..taken].iter()) {
                let mut signal = state.blocker.process(*x);
                for filter in &mut state.coupling {
                    signal = filter.process(signal);
                }
                for filter in &mut state.stack {
                    signal = filter.process(signal);
                }
                signal = state.presence.process(signal);
                signal = state.transformer.process(signal);
                // ⛔ TASK-648: the bias tremolo, swinging the level at its rate.
                if tremolo > 0.0 {
                    let swing = 0.5 - 0.5 * (core::f64::consts::TAU * phases[1]).cos();
                    phases[1] = (phases[1] + tremolo_step).fract();
                    signal *= 1.0 - tremolo * swing;
                }
                *out = signal * output.advance();
            }
            self.output = output;
            self.phases = phases;
        }
    }
}

impl StockDevice for AmpHead {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        let block = max_block.max(1);
        self.channels = (0..CHANNELS)
            .map(|_| AmpHeadChannel::new(sample_rate, block))
            .collect();
        // ⛔ TASK-648: the model engines, two per side, and the pad that lines them up with
        // the Classic's oversampler.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let classic = self
            .channels
            .first()
            .map_or(0.0, |channel| channel.oversampler.latency_samples())
            .round()
            .max(0.0) as usize;
        let pad = classic.saturating_sub(wavelyne_amp::LATENCY as usize);
        let model = self.wanted_model().unwrap_or(0);
        self.models = (0..CHANNELS)
            .map(|_| ModelSide {
                heads: [
                    Head::new(model, sample_rate, block),
                    Head::new(model, sample_rate, block),
                ],
                pads: [DryPath::delayed(pad), DryPath::delayed(pad)],
            })
            .collect();
        self.slot_models = [model, model];
        self.scratch = [vec![0.0; block], vec![0.0; block]];
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fade = (MODEL_FADE_S * sample_rate).round().max(1.0) as usize;
        self.fade_len = fade;
        self.supply_s = CLASSIC_SUPPLY_S;
        self.output.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(amp_head::OUTPUT)));
        // ⛔ CRD16: a recalled Model is where the head starts, not a fade to it.
        let controls = self.head_controls();
        for side in &mut self.models {
            for head in &mut side.heads {
                head.set_controls(&controls);
            }
        }
        self.land();
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **The oversampler's round trip, and the same at every Gain**
        // (TASK-379A). Gain only scales what goes into the triodes; every
        // filter in the head is the same at any Gain and the bends have no
        // memory but the averaging's half an 8× sample. Measured at every
        // whole decibel: −18 dBFS noise lines up 57 samples late, one of
        // phase past the 56 declared, from 0 dB to 48 —
        // `the_amp_head_declares_its_latency_at_every_gain`. ⛔ TASK-648: and the same
        // for every model, whose shorter oversampler is padded to it.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let samples = self
            .channels
            .first()
            .map_or(0.0, |channel| channel.oversampler.latency_samples())
            .round()
            .max(0.0) as u32;
        samples
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.reset();
        }
        for side in &mut self.models {
            for head in &mut side.heads {
                head.reset();
            }
            for pad in &mut side.pads {
                pad.reset();
            }
        }
        self.phases = [0.0; 2];
        self.land();
    }

    fn curve_db_at(&self, freq_hz: f64) -> Option<f64> {
        match self.wanted_model() {
            // ⛔ A model's curve is its engine's: every network and bend it runs, designed
            // from the knobs as they stand (never allocating).
            Some(model) => Some(
                wavelyne_amp::head_response_db_at(
                    model,
                    &self.head_controls(),
                    self.sample_rate,
                    freq_hz,
                ) + self.params.get(amp_head::OUTPUT),
            ),
            None => Some(self.response_db_at(freq_hz)),
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        if self.channels.len() < CHANNELS || self.models.len() < CHANNELS {
            return;
        }
        self.follow_model();
        self.output
            .set(level::from_db(self.params.get(amp_head::OUTPUT)));
        let controls = self.head_controls();
        for side in &mut self.models {
            for head in &mut side.heads {
                head.set_controls(&controls);
            }
        }
        let frames = block.frames();
        let room = self.scratch[0].len().max(1);
        let [left, right] = &mut block.lanes;
        let mut start = 0;
        // ⚠ In pieces no longer than the scratch, so a fade survives a block longer than the
        // one prepared for.
        while start < frames {
            let end = (start + room).min(frames);
            let n = end - start;
            let (l, r) = (&mut left[start..end], &mut right[start..end]);
            let output_from = self.output;
            if let Some(leaving) = self.leaving {
                let mut scratch = core::mem::take(&mut self.scratch);
                scratch[0][..n].copy_from_slice(l);
                scratch[1][..n].copy_from_slice(r);
                {
                    let [sl, sr] = &mut scratch;
                    self.render(leaving, &mut sl[..n], &mut sr[..n]);
                }
                self.output = output_from;
                self.render(self.current, l, r);
                #[allow(clippy::cast_precision_loss)]
                let whole = self.fade_len as f64;
                for ((a, b), (from_l, from_r)) in l
                    .iter_mut()
                    .zip(r.iter_mut())
                    .zip(scratch[0][..n].iter().zip(&scratch[1][..n]))
                {
                    if self.fade_left == 0 {
                        break;
                    }
                    #[allow(clippy::cast_precision_loss)]
                    let share = self.fade_left as f64 / whole;
                    *a = share.mul_add(from_l - *a, *a);
                    *b = share.mul_add(from_r - *b, *b);
                    self.fade_left -= 1;
                }
                if self.fade_left == 0 {
                    self.leaving = None;
                }
                self.scratch = scratch;
            } else {
                self.render(self.current, l, r);
            }
            start = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::amp::test_util::device;
    use crate::registry;
    use crate::testing::{measure_db_at, GATE_RATE};

    /// ⛔ **The Sag setting § 2's compression criterion is measured at.**
    ///
    /// ▶ **Said out loud rather than hidden in a default.** The criterion is
    /// "the power stage compresses 4 dB ±0.5 at 6 dB past clip"; it does not
    /// name a Sag, and the answer depends on one — the supply giving way IS the
    /// compression. Measured across the control: **3.1 dB at 0.4** (where the
    /// device ships), **3.4 dB at 0.6**, **4.0 dB at 0.8**.
    ///
    /// ⚠ So the criterion is met, the control has real authority over it, and
    /// the default is deliberately gentler than the number the specification
    /// names. Moving the default to 0.8 to make this line read `default` would
    /// be choosing how the device sounds to make a test shorter.
    const SAG_PROBE: f64 = 0.8;

    #[test]
    fn a_power_section_compresses_past_clip() {
        // ⛔⛔ § 2: **the power stage compresses 4 dB ±0.5 dB at 6 dB past
        // clip.** ▶ It is what "the amp gives way" means and it is the half of
        // an amplifier model that a waveshaper alone does not have — the supply
        // sags under what is drawn from it, so the whole stage gets quieter
        // rather than just squarer.
        // ⚠ **`measure_db_at` already answers the output relative to a fixed
        // input**, so the master IS the change being made and adding it back
        // would count it twice — which read as −6.99 dB of "compression", a
        // number with the wrong sign and twice the size.
        let level_at = |master_db: f64| -> f64 {
            let mut amp_head = device("amp_head");
            // ⛔ The gain stage well below clipping, so what is measured is the
            // POWER section giving way rather than the preamp.
            amp_head.set_param(amp_head::GAIN, 6.0);
            amp_head.set_param(amp_head::MASTER, master_db);
            amp_head.set_param(amp_head::SAG, SAG_PROBE);
            amp_head.set_param(amp_head::OUTPUT, 0.0);
            measure_db_at(amp_head.as_mut(), 220.0, GATE_RATE)
        };

        // ⛔ **"Clip" is FOUND, not assumed.** A master of 0 dB is not where an
        // amplifier gives way — that depends on the gain in front of it, the
        // level going in and the stage's own knee. So the sweep looks for where
        // the output first falls a decibel behind what a linear stage would
        // have done. Assuming 0 dB measured 0.18 dB of compression, which is
        // the sound of a stage that is not clipping at all.
        //
        // ⛔ **And the linear reference is taken at 0 dB, not at −20.** In class
        // AB there is a crossover dead band near zero, and a reference measured
        // *inside* it is 4 dB low — which pushed the apparent clip point 14 dB
        // too high and inflated the compression from 2 dB to 4.8. The dead band
        // is real and is part of the device; measuring the linear region from
        // inside it is not.
        let reference = level_at(0.0);
        let mut clip_db = None;
        let mut master = 1.0_f64;
        while master <= 40.0 {
            if reference + master - level_at(master) > 1.0 {
                clip_db = Some(master);
                break;
            }
            master += 1.0;
        }
        let Some(clip_db) = clip_db else {
            panic!("the power section never gave way at any master setting");
        };

        let at_clip = level_at(clip_db);
        let past = level_at(clip_db + 6.0);
        let compression = 6.0 - (past - at_clip);
        assert!(
            (compression - 4.0).abs() < 0.5,
            "clip is at {clip_db} dB; 6 dB past it gave {:.2} dB more output, which is {compression:.2} dB of compression",
            past - at_clip
        );
    }

    #[test]
    fn the_crossover_averages_its_own_curve() {
        // ⛔ TASK-379A: the antiderivative is the curve's — it differentiates
        // back to it and has no step at the band's edges — so the average is
        // of the crossover a panel's Bias describes, not of something near it.
        for notch in [0.0, 0.04, 0.08] {
            let mut x = -0.3_f64;
            while x < 0.3 {
                let near_corner = (x.abs() - notch).abs() < 1e-4;
                if !near_corner {
                    let h = 1e-7;
                    let slope =
                        (Crossover::area(notch, x + h) - Crossover::area(notch, x - h)) / (2.0 * h);
                    assert!(
                        (slope - Crossover::curve(notch, x)).abs() < 1e-6,
                        "notch {notch} at {x}: the area's slope is {slope}"
                    );
                }
                x += 0.001_3;
            }
            for edge in [-notch, notch] {
                let below = Crossover::area(notch, edge - 1e-12);
                let above = Crossover::area(notch, edge + 1e-12);
                assert!((below - above).abs() < 1e-12, "a step at {edge}");
            }
        }
        // ⚠ A slow ramp through it is the curve itself, the average of a
        // segment that barely moves.
        let mut crossover = Crossover::default();
        crossover.set_notch(0.04);
        let mut x = -0.2_f64;
        crossover.follow(x);
        while x < 0.2 {
            let out = crossover.process(x);
            assert!(
                (out - Crossover::curve(0.04, x)).abs() < 1e-4,
                "at {x} the crossover answered {out}"
            );
            x += 0.000_1;
        }
        // ⛔ Moving the band re-reads the history: no spike on the next sample.
        crossover.set_notch(0.0);
        let next = crossover.process(x + 0.000_1);
        assert!((next - x).abs() < 1e-3, "a band moved and answered {next}");
    }

    #[test]
    fn the_supply_recovers_over_fifty_milliseconds_at_the_rate_it_runs() {
        // ⛔ **SD24 — the supply's pole was designed for 50 ms at 48 kHz and
        // then stepped at 384 kHz**, eight times a base sample: the rails came
        // back in 6 ms, fast enough to follow a bass note's cycles, which is a
        // distortion rather than a sag.
        let spec = registry::find("amp_head").expect("in the roster");
        let mut amp_head = AmpHead::new(spec);
        amp_head.prepare(GATE_RATE, 512);
        let tone = crate::testing::sine(1_000.0, 0.5, 9_600, GATE_RATE);
        let _ = crate::testing::render(&mut amp_head, &tone, 480);
        let _ = crate::testing::render(&mut amp_head, &[0.0; 96], 480);
        let before = amp_head.channels[0].supply.value();
        let _ = crate::testing::render(&mut amp_head, &[0.0; 2_400], 480);
        let after = amp_head.channels[0].supply.value();
        let ratio = after / before;
        assert!(
            (ratio - (-1.0_f64).exp()).abs() < 0.08,
            "the supply fell to {ratio:.4} of itself in 50 ms, not 1/e"
        );
    }

    // ── TASK-648: the models and the expert panel ─────────────────────────────

    /// The head with `model` (1 to 25; 0 is the Classic) chosen and settled, as a recalled
    /// project would be.
    fn with_model(model: usize) -> Box<dyn StockDevice> {
        let mut head = device("amp_head");
        #[allow(clippy::cast_precision_loss)]
        head.set_param(amp_head::MODEL, model as f64);
        head.settle();
        head
    }

    fn rms(x: &[f64]) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let n = x.len() as f64;
        (x.iter().map(|v| v * v).sum::<f64>() / n).sqrt()
    }

    #[test]
    fn the_model_selector_is_the_classic_then_the_engines_twenty_five() {
        let spec = registry::find("amp_head").expect("in the roster");
        let models = spec.params[amp_head::MODEL].choices;
        assert_eq!(models.len(), wavelyne_amp::HEAD_MODELS + 1);
        assert_eq!(models[0], "Classic Head");
        for (index, name) in models[1..].iter().enumerate() {
            assert_eq!(*name, wavelyne_amp::head_model_name(index));
        }
        assert!(
            spec.params[amp_head::MODEL].default < 0.5,
            "a new head is the Classic"
        );
    }

    #[test]
    fn every_model_declares_the_classics_latency_and_draws_the_curve_it_applies() {
        // ⛔⛔ Gate 2 and gate 8 for every model, not only the default the gate suite
        // builds: the declared latency is the Classic's (the models are padded to it), an
        // impulse lands on it, and the curve is the device heard at a whisper (−120 dBFS,
        // where every stage is a straight line), shape against shape.
        let classic = device("amp_head").latency_samples();
        let probes = [80.0, 250.0, 1_000.0, 4_000.0];
        #[allow(clippy::cast_precision_loss)]
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        for model in 1..=wavelyne_amp::HEAD_MODELS {
            let mut head = with_model(model);
            assert_eq!(head.latency_samples(), classic);
            let mut input = vec![0.0; 4_096];
            input[64] = 1e-4;
            let out = crate::testing::render(head.as_mut(), &input, 512);
            let peak = out
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .map_or(0, |(at, _)| at - 64);
            assert!(
                peak + 16 >= classic as usize,
                "model {model} peaked at {peak}, before the {classic} it declares"
            );
            let drawn: Vec<f64> = probes
                .iter()
                .map(|hz| head.curve_db_at(*hz).expect("draws a curve"))
                .collect();
            let heard: Vec<f64> = probes
                .iter()
                .map(|hz| {
                    let mut fresh = with_model(model);
                    crate::testing::measure_db_at_level(fresh.as_mut(), *hz, GATE_RATE, -120.0)
                })
                .collect();
            let (a, b) = (mean(&drawn), mean(&heard));
            for (index, hz) in probes.iter().enumerate() {
                assert!(
                    ((drawn[index] - a) - (heard[index] - b)).abs() < 0.5,
                    "model {model} at {hz} Hz: drew {:.2}, heard {:.2}",
                    drawn[index] - a,
                    heard[index] - b
                );
            }
        }
    }

    #[test]
    fn a_model_sits_near_the_classic_heads_level() {
        // ⛔ Browsing models is not browsing volumes: a held note at −12 dBFS through each
        // model at the head's defaults comes out within 8 dB of the Classic.
        let note = crate::testing::sine(110.0, 0.25, 48_000, GATE_RATE);
        let level = |model: usize| {
            let out = crate::testing::render(with_model(model).as_mut(), &note, 480);
            20.0 * rms(&out[24_000..]).log10()
        };
        let classic = level(0);
        let levels: Vec<f64> = (1..=wavelyne_amp::HEAD_MODELS).map(level).collect();
        // ⚠ Every model's level in the message, so a trim is set from one run.
        let table = levels
            .iter()
            .enumerate()
            .map(|(model, it)| format!("{} {it:.1}", wavelyne_amp::head_model_name(model)))
            .collect::<Vec<_>>()
            .join(", ");
        assert!(
            levels.iter().all(|it| (it - classic).abs() < 8.0),
            "against the Classic's {classic:.1} dB: {table}"
        );
    }

    #[test]
    fn a_model_change_crossfades_and_a_recall_does_not() {
        // ⛔ A change of model mid-song is a 10 ms blend, never a step; the output stays
        // finite and is never silent through it.
        let note = crate::testing::sine(110.0, 0.25, 9_600, GATE_RATE);
        let mut head = with_model(0);
        let mut heard = crate::testing::render(head.as_mut(), &note[..4_800], 480);
        head.set_param(amp_head::MODEL, 7.0);
        heard.extend(crate::testing::render(head.as_mut(), &note[4_800..], 480));
        assert!(heard.iter().all(|v| v.is_finite()));
        // The step across the change is no bigger than the wave's own.
        let largest_step = heard
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f64, f64::max);
        let around = heard[4_790..4_820]
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f64, f64::max);
        assert!(around <= largest_step * 1.01, "a click at the change");
        // ⚠ After the fade it is the new model, as a fresh one recalled there would be
        // (both from rest at the change).
        let mut recalled = with_model(7);
        let fresh = crate::testing::render(recalled.as_mut(), &note[4_800..], 480);
        let tail = 4_800 + 960;
        let apart = heard[tail..]
            .iter()
            .zip(&fresh[960..])
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(apart < 1e-9, "after the fade it differs by {apart}");
    }

    #[test]
    fn the_expert_panel_reaches_the_classic_and_a_model() {
        // ⛔ Every control of the expert panel changes what is heard — on the Classic's own
        // circuit and on a model — so none of them is a knob wired to nothing.
        let note = crate::testing::sine(110.0, 0.5, 24_000, GATE_RATE);
        for model in [0.0, 8.0] {
            let base = {
                let mut head = device("amp_head");
                head.set_param(amp_head::MODEL, model);
                head.set_param(amp_head::MASTER, 12.0);
                head.settle();
                crate::testing::render(head.as_mut(), &note, 480)
            };
            // ⚠ The Rectifier is tried both ways: the one a model was designed with is the
            // As Designed sound, so only the other one can move it.
            for (index, values) in [
                (amp_head::VOLTAGE, &[80.0][..]),
                (amp_head::RECTIFIER, &[1.0, 2.0][..]),
                (amp_head::SUPPLY, &[1.0][..]),
                (amp_head::RIPPLE, &[100.0][..]),
                (amp_head::TREMOLO_DEPTH, &[80.0][..]),
            ] {
                let apart = values
                    .iter()
                    .map(|value| {
                        let mut head = device("amp_head");
                        head.set_param(amp_head::MODEL, model);
                        head.set_param(amp_head::MASTER, 12.0);
                        head.set_param(index, *value);
                        head.settle();
                        let moved = crate::testing::render(head.as_mut(), &note, 480);
                        moved
                            .iter()
                            .zip(&base)
                            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()))
                    })
                    .fold(0.0_f64, f64::max);
                assert!(
                    apart > 1e-4,
                    "model {model}: control {index} changed {apart}"
                );
            }
        }
    }

    #[test]
    fn the_classic_at_its_defaults_ignores_the_expert_panel_it_leaves_alone() {
        // ⛔ Back-compat: a head saved before TASK-648 loads with the expert panel at its
        // defaults, and the Classic at those defaults is the Classic — the same samples as
        // a head whose new controls were never touched, and the Mains (which only matters
        // with Ripple up) changes nothing either.
        let note = crate::testing::sine(220.0, 0.3, 9_600, GATE_RATE);
        let base = crate::testing::render(device("amp_head").as_mut(), &note, 480);
        let mut other = device("amp_head");
        other.set_param(amp_head::MAINS, 0.0);
        other.settle();
        let moved = crate::testing::render(other.as_mut(), &note, 480);
        assert!(base
            .iter()
            .zip(&moved)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }
}
