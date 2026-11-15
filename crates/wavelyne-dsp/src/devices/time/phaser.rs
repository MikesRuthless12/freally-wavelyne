//! `Wavelyne Phaser` — the all-pass phaser (TASK-644: the reference phaser's
//! styles, style editor, drive and modulation).
//!
//! ⛔⛔ **A STYLE IS A CIRCUIT, NOT A PRESET.** The reference holds 69 phasing
//! circuits apart from its modulation: each a stage count, a peak count, a
//! peak offset, a notch colour, an intensity and two polarities. Its list is
//! not public (`builderNotes.phaseMistressStyles`), so the 69 here are ours —
//! named by family (`Pedal`, `Vibe`, `Rack`, `Dual`, `Odd`, `Modern`) and voiced
//! by those seven numbers ([`circuit`]) — and **flagged as ours to the count**.
//!
//! - **`Custom`** (style 0, the default) is the phaser it always was: its panel's
//!   own Stages, second-order sections with the feedback before the last — so a
//!   project saved before TASK-644 sounds as it did. The style editor's
//!   controls (Peaks, Resonance Offset, Notch Colour, Intensity and the two
//!   polarities) move it; each of their *Style* settings is the old behaviour.
//! - **The 69** are first-order stages, 2 to 24 of them, odd counts included —
//!   an odd count leaves the chain inverted at the top, so the dry and the wet
//!   cancel there and the sound tilts low, as the reference's manual describes.
//!   The editor's controls override a style's own settings, which is how an
//!   edited style is kept in a preset.
//!
//! ⛔ **What the editor's numbers do, as circuits:**
//! - **Peaks**: how many stages the feedback is taken round — fewer than the
//!   notches make, a resonance the hardware never had.
//! - **Resonance Offset**: the feedback taken between two stages' outputs, so the
//!   peaks slide above (positive) or below the notches.
//! - **Notch Colour**: *Filled*, the feedback heard only in the wet, so a notch
//!   fills as resonance rises (the analogue law); *Deep*, the feedback added to
//!   the dry as well, so the notch stays a full cancellation.
//! - **Intensity**: *High* gathers the stages closer together, steepening every
//!   peak and valley — and lets the resonance past unity, into self-oscillation
//!   held by the loop's limiter.
//! - **Circuit Polarity**: *Negative* subtracts the chain, notching at DC — the
//!   thinner sound; **Resonance Polarity** inverts the feedback.
//!
//! ⛔ **The modulation is the shared engine** ([`crate::devices::motion`]); the
//! drive stages before and after the chain are the shared seven characters
//! ([`crate::devices::drive_character`]) and touch the wet path only.

use super::phaser;
use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS, READINGS};
use crate::devices::drive_character::{Character, DriveStage};
use crate::devices::motion::{
    MidiValue, Motion, MotionSettings, MotionState, Source, TriggerFrom, Wave, GRID_BEATS,
};
use crate::devices::{bound_feedback, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::level;

/// The most stages a chain has.
const MAX_STAGES: usize = 24;

/// ⛔ **One first-order all-pass**, by the trapezoid: `ap = 2·lp − x`.
#[derive(Clone, Copy, Debug, Default)]
struct FirstOrder {
    /// The integrator's state.
    state: f64,
}

impl FirstOrder {
    /// One sample at the warped gain `g`.
    #[inline]
    fn process(&mut self, x: f64, g: f64) -> f64 {
        let v = (x - self.state) * g / (1.0 + g);
        let low = v + self.state;
        self.state = crate::filter::flush_denormal(low + v);
        2.0f64.mul_add(low, -x)
    }
}

/// ⛔ **One ladder of all-passes per channel, ONE LFO for both.**
///
/// ⚠ Two free-running LFOs would drift apart and turn a phaser into two
/// phasers; one LFO with a per-channel offset is how a stereo phaser is built.
#[derive(Clone, Copy, Debug)]
struct PhaserChannel {
    /// `Custom`'s second-order sections.
    stages: [Svf; MAX_STAGES],
    /// A style's first-order stages.
    poles: [FirstOrder; MAX_STAGES],
    /// A dual style's second chain.
    second: [FirstOrder; MAX_STAGES],
    /// The first-order stages' warped gains, solved every [`STYLE_RETUNE`]
    /// frames.
    gains: [f64; MAX_STAGES],
    /// The second chain's.
    second_gains: [f64; MAX_STAGES],
    /// The feedback store.
    feedback_store: f64,
    /// The envelope follower, for the Envelope Amount control.
    follower: Follower,
    /// The drive before the chain.
    drive_in: DriveStage,
    /// The drive after it.
    drive_out: DriveStage,
}

/// ⛔ **A circuit**: what a style is, resolved with the editor's overrides.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Circuit {
    /// Stages: `Custom`'s second-order sections, or a style's first-order ones.
    stages: usize,
    /// Whether they are first order (a style) or second (`Custom`).
    first_order: bool,
    /// The stages the feedback is taken after.
    loop_stages: f64,
    /// Whether the feedback is heard in the dry too (the notch kept deep).
    deep: bool,
    /// Whether the stages are gathered (High intensity).
    high: bool,
    /// Whether the chain is subtracted.
    negative: bool,
    /// Whether the feedback is inverted.
    resonance_negative: bool,
    /// The fan of the stages, in octaves.
    spread: f64,
    /// Whether a second chain follows, swept the other way.
    dual: bool,
    /// Whether the sweep is the lamp-driven vibe's skewed one, its stages
    /// uneven.
    vibe: bool,
}

/// ⛔ **A named style's own circuit, before the editor** — the 69, voiced by
/// family. ⚠ `style` counts from 1 (0 is `Custom`).
#[allow(clippy::too_many_lines)]
fn circuit(style: usize) -> Circuit {
    let plain = Circuit {
        stages: 4,
        first_order: true,
        loop_stages: 0.0,
        deep: false,
        high: false,
        negative: false,
        resonance_negative: false,
        spread: 2.5,
        dual: false,
        vibe: false,
    };
    // ⚠ Peaks to loop stages: a resonant peak per two first-order stages; no
    // peaks given means the feedback before the last stage.
    let peaks = |stages: usize, peaks: usize| {
        if peaks == 0 {
            stages.saturating_sub(1).max(1) as f64
        } else {
            (2 * peaks).min(stages) as f64
        }
    };
    let index = style.saturating_sub(1);
    #[allow(clippy::cast_precision_loss)]
    match index {
        // Pedal 1–16: the classic pedals, two to twelve stages.
        0..=15 => {
            let k = index;
            const STAGES: [usize; 16] = [4, 4, 6, 6, 8, 8, 10, 12, 4, 6, 8, 12, 2, 2, 6, 4];
            let stages = STAGES[k];
            Circuit {
                stages,
                loop_stages: peaks(stages, 0),
                spread: 0.15f64.mul_add((k % 6) as f64, 1.6) + if k >= 8 { 0.4 } else { 0.0 },
                resonance_negative: k % 5 == 3,
                deep: k % 7 == 6,
                negative: k % 8 == 5,
                ..plain
            }
        }
        // Vibe 1–6: four uneven stages and a lamp's skewed sweep.
        16..=21 => {
            let k = index - 16;
            const PEAKS: [usize; 6] = [0, 1, 0, 2, 1, 0];
            const OFFSET: [f64; 6] = [0.0, 0.3, -0.3, 0.0, 0.5, -0.5];
            Circuit {
                stages: 4,
                loop_stages: peaks(4, PEAKS[k]) - OFFSET[k],
                spread: 0.3f64.mul_add(k as f64, 2.0),
                deep: k >= 3,
                high: k == 5,
                vibe: true,
                ..plain
            }
        }
        // Rack 1–12: the deep studio units, eight to twenty-four stages.
        22..=33 => {
            let k = index - 22;
            const STAGES: [usize; 12] = [8, 10, 12, 12, 16, 16, 18, 20, 20, 22, 24, 24];
            let stages = STAGES[k];
            Circuit {
                stages,
                loop_stages: peaks(stages, 0),
                spread: 0.2f64.mul_add((k % 5) as f64, 2.5),
                deep: k % 2 == 1,
                negative: k % 3 == 2,
                resonance_negative: k % 4 == 1,
                high: k >= 8,
                ..plain
            }
        }
        // Dual 1–8: two chains in series, swept against each other.
        34..=41 => {
            let k = index - 34;
            const STAGES: [usize; 8] = [4, 4, 6, 6, 8, 8, 12, 12];
            let stages = STAGES[k];
            Circuit {
                stages,
                loop_stages: peaks(stages, 0),
                spread: 0.25f64.mul_add((k % 4) as f64, 2.0),
                deep: k % 2 == 1,
                negative: k == 5,
                resonance_negative: k == 6,
                dual: true,
                ..plain
            }
        }
        // Odd 1–10: three to twenty-one stages, the low tilt and the stutter.
        42..=51 => {
            let k = index - 42;
            let stages = 3 + 2 * k;
            Circuit {
                stages,
                loop_stages: peaks(stages, 0),
                spread: 0.1f64.mul_add(k as f64, 2.0),
                deep: k % 3 == 2,
                negative: k % 4 == 3,
                ..plain
            }
        }
        // Modern 1–17: peaks set apart from the stages, offset, gathered.
        _ => {
            let k = (index - 52).min(16);
            const STAGES: [usize; 17] =
                [6, 6, 8, 8, 10, 12, 12, 14, 16, 6, 8, 10, 4, 8, 12, 16, 24];
            const PEAKS: [usize; 17] = [2, 1, 3, 2, 2, 4, 3, 5, 6, 1, 2, 3, 1, 4, 2, 3, 8];
            let stages = STAGES[k];
            let offset = (k as f64 * 0.37).sin() * 0.8;
            Circuit {
                stages,
                loop_stages: peaks(stages, PEAKS[k]) - offset,
                spread: 0.2f64.mul_add((k % 7) as f64, 1.5),
                deep: k.is_multiple_of(2),
                high: k % 3 != 1,
                negative: k % 5 == 4,
                resonance_negative: k % 3 == 2,
                ..plain
            }
        }
    }
}

/// How many named styles there are — the reference's count.
pub(super) const STYLES: usize = 69;

/// ⛔ The vibe's uneven stage ratios, in octaves above the sweep — a lamp
/// lighting four cells set at different distances.
const VIBE_FAN: [f64; 4] = [0.0, 1.15, 2.2, 3.4];

/// How close High intensity gathers the stages: their fan times this.
const GATHERED: f64 = 0.35;

/// How far past unity High intensity lets the resonance go.
const HIGH_RESONANCE: f64 = 1.08;

/// ⛔ How often a style's first-order gains are solved again, in frames —
/// 0.08 ms at 48 kHz, finer than any sweep. ⚠ Counted across blocks, so the
/// render is the same however the host splits it.
const STYLE_RETUNE: u32 = 4;

/// ⛔ The stream the random sources draw from — its own (Gate 4).
const DOMAIN: &str = "fx/phaser/motion";

/// `Wavelyne Phaser` — the phaser.
pub(crate) struct Phaser {
    /// Its controls.
    params: Params,
    /// One ladder per channel.
    channels: [PhaserChannel; CHANNELS],
    /// Output, smoothed.
    output: Smoothed,
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ TASK-644: the shared modulation source.
    motion: Motion,
    /// The seed the motion was last drawn from.
    seeded: Option<u64>,
    /// What the face reads: the sweep, the input and the output.
    readings: [f32; READINGS],
    /// Frames since a style's gains were last solved.
    retune: u32,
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
/// ⛔ TASK-644: the circuit — `Custom` or one of the 69.
pub(super) const STYLE: usize = 9;
/// The style editor: how many resonant peaks (0 is the style's).
pub(super) const PEAKS: usize = 10;
/// The peaks above or below the notches.
pub(super) const RESONANCE_OFFSET: usize = 11;
/// Filled or deep notches.
pub(super) const NOTCH_COLOUR: usize = 12;
/// Normal or high.
pub(super) const INTENSITY: usize = 13;
/// The chain added or subtracted.
pub(super) const CIRCUIT_POLARITY: usize = 14;
/// The feedback's sign.
pub(super) const RESONANCE_POLARITY: usize = 15;
/// The drive stages' character.
pub(super) const CHARACTER: usize = 16;
/// The drive before the chain.
pub(super) const INPUT_DRIVE: usize = 17;
/// The drive after it.
pub(super) const OUTPUT_DRIVE: usize = 18;
/// What moves the sweep.
pub(super) const MOD_SOURCE: usize = 19;
/// How far the source sweeps the whole ladder, in octaves.
pub(super) const MOD_DEPTH: usize = 20;
/// The LFO's shape.
pub(super) const LFO_SHAPE: usize = 21;
/// The rhythm's, the random source's and the steps' note value.
pub(super) const GRID: usize = 22;
/// How many bars the rhythm pattern runs.
pub(super) const BARS: usize = 23;
/// Shuffle or swing.
pub(super) const SWING: usize = 24;
/// The follower's and the input trigger's threshold.
pub(super) const THRESHOLD: usize = 25;
/// How hard the follower answers.
pub(super) const SENSITIVITY: usize = 26;
/// The follower's and the ADSR's attack.
pub(super) const ATTACK: usize = 27;
/// The ADSR's decay.
pub(super) const DECAY: usize = 28;
/// The ADSR's sustain.
pub(super) const SUSTAIN: usize = 29;
/// The follower's and the ADSR's release.
pub(super) const RELEASE: usize = 30;
/// How long a stepped value glides.
pub(super) const SMOOTHING: usize = 31;
/// What fires the trigger sources.
pub(super) const TRIGGER_SOURCE: usize = 32;
/// Which MIDI value.
pub(super) const MIDI_SOURCE: usize = 33;
/// Which controller.
pub(super) const CC_NUMBER: usize = 34;
/// The MIDI response's bow.
pub(super) const RESPONSE_CURVE: usize = 35;
/// How many steps.
pub(super) const STEPS: usize = 36;
/// How much of a step its glide takes.
pub(super) const STEP_GLIDE: usize = 37;
/// Level or transient.
pub(super) const FOLLOWER_MODE: usize = 38;
/// How far the source moves the resonance.
pub(super) const RESONANCE_MOD: usize = 39;
/// How far it moves the resonance offset.
pub(super) const OFFSET_MOD: usize = 40;
/// The left and right channels' fixed frequency offset, in octaves.
pub(super) const FREQUENCY_OFFSET: usize = 41;
/// The right channel's modulation alike or inverted.
pub(super) const MOD_PHASE: usize = 42;
/// Which random draw, beside the project's seed.
pub(super) const SEED: usize = 43;
/// The Rate as it reads, or ten times faster (to 100 Hz).
pub(super) const LFO_RANGE: usize = 44;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = LFO_RANGE + 1;

impl Phaser {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            channels: [PhaserChannel {
                stages: [Svf::default(); MAX_STAGES],
                poles: [FirstOrder::default(); MAX_STAGES],
                second: [FirstOrder::default(); MAX_STAGES],
                gains: [0.0; MAX_STAGES],
                second_gains: [0.0; MAX_STAGES],
                feedback_store: 0.0,
                follower: Follower::new(Detection::Rms, 0.01, 0.1, 48_000.0),
                drive_in: DriveStage::default(),
                drive_out: DriveStage::default(),
            }; CHANNELS],
            output: Smoothed::glide(1.0),
            sample_rate: 48_000.0,
            motion: Motion::new(),
            seeded: None,
            readings: [0.0; READINGS],
            retune: 0,
        }
    }

    /// ⛔ **The circuit the controls ask for** — a style with the editor's
    /// overrides, or `Custom`'s own.
    fn circuit(&self) -> Circuit {
        let style = self.params.index_at(phaser::STYLE).min(STYLES);
        let mut circuit = if style == 0 {
            let stages = self.params.index_at(phaser::STAGES).clamp(4, MAX_STAGES);
            Circuit {
                stages,
                first_order: false,
                // ⚠ The feedback before the last stage, as it always was.
                #[allow(clippy::cast_precision_loss)]
                loop_stages: (stages - 1) as f64,
                deep: false,
                high: false,
                negative: false,
                resonance_negative: false,
                spread: self.params.get(phaser::SPREAD),
                dual: false,
                vibe: false,
            }
        } else {
            let mut circuit = circuit(style);
            // ⚠ The Spread control scales a style's own fan (2.5, its default,
            // leaves it as voiced).
            circuit.spread *= self.params.get(phaser::SPREAD) / 2.5;
            circuit
        };
        let peaks = self.params.index_at(phaser::PEAKS);
        if peaks > 0 {
            let per_peak = if circuit.first_order { 2 } else { 1 };
            #[allow(clippy::cast_precision_loss)]
            let stages = (peaks * per_peak).min(circuit.stages) as f64;
            circuit.loop_stages = stages;
        }
        circuit.loop_stages -= self.params.get(phaser::RESONANCE_OFFSET) / 100.0;
        match self.params.index_at(phaser::NOTCH_COLOUR) {
            1 => circuit.deep = false,
            2 => circuit.deep = true,
            _ => {}
        }
        match self.params.index_at(phaser::INTENSITY) {
            1 => circuit.high = false,
            2 => circuit.high = true,
            _ => {}
        }
        match self.params.index_at(phaser::CIRCUIT_POLARITY) {
            1 => circuit.negative = false,
            2 => circuit.negative = true,
            _ => {}
        }
        match self.params.index_at(phaser::RESONANCE_POLARITY) {
            1 => circuit.resonance_negative = false,
            2 => circuit.resonance_negative = true,
            _ => {}
        }
        circuit
    }

    /// ⛔ What the modulation controls say.
    fn motion_settings(&self) -> MotionSettings {
        let ms = |index: usize| self.params.get(index) / 1_000.0;
        MotionSettings {
            source: Source::at(self.params.index_at(phaser::MOD_SOURCE)),
            // ⚠ The ×10 range reaches the reference's 100 Hz without
            // re-ranging the old Rate a project keeps.
            lfo_hz: self.params.get(phaser::RATE)
                * if self.params.on(phaser::LFO_RANGE) {
                    10.0
                } else {
                    1.0
                },
            wave: Wave::at(self.params.index_at(phaser::LFO_SHAPE)),
            grid_beats: GRID_BEATS
                .get(self.params.index_at(phaser::GRID))
                .copied()
                .unwrap_or(0.5),
            bars: self.params.index_at(phaser::BARS).max(1),
            swing: self.params.get(phaser::SWING) / 100.0,
            threshold_db: self.params.get(phaser::THRESHOLD),
            sensitivity: self.params.get(phaser::SENSITIVITY) / 100.0,
            attack_s: ms(phaser::ATTACK),
            decay_s: ms(phaser::DECAY),
            sustain: self.params.get(phaser::SUSTAIN) / 100.0,
            release_s: ms(phaser::RELEASE),
            smoothing_s: ms(phaser::SMOOTHING),
            trigger: TriggerFrom::at(self.params.index_at(phaser::TRIGGER_SOURCE)),
            midi: MidiValue::at(self.params.index_at(phaser::MIDI_SOURCE)),
            controller: u8::try_from(self.params.index_at(phaser::CC_NUMBER)).unwrap_or(1),
            curve: self.params.get(phaser::RESPONSE_CURVE) / 100.0,
            steps: self.params.index_at(phaser::STEPS),
            glide: self.params.get(phaser::STEP_GLIDE) / 100.0,
            transient: self.params.index_at(phaser::FOLLOWER_MODE) == 1,
        }
    }
}

impl StockDevice for Phaser {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    /// ⛔ Its MIDI modulation source: its track's notes, on their frames.
    fn takes_notes(&self) -> bool {
        true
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
            channel.drive_in.prepare(sample_rate);
            channel.drive_out.prepare(sample_rate);
        }
        self.output.prepare(sample_rate);
        self.motion.prepare(sample_rate);
        self.seeded = None;
        self.settle();
    }

    fn settle(&mut self) {
        self.output
            .jump(level::from_db(self.params.get(phaser::OUTPUT)));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        if index == phaser::SEED {
            self.seeded = None;
        }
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
            channel.poles = [FirstOrder::default(); MAX_STAGES];
            channel.second = [FirstOrder::default(); MAX_STAGES];
            channel.feedback_store = 0.0;
            channel.follower.reset();
            channel.drive_in.reset();
            channel.drive_out.reset();
        }
        self.motion.reset();
        self.seeded = None;
        self.retune = 0;
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match MotionState::read(state) {
            Some(read) => {
                self.motion.take(&read);
                true
            }
            None => false,
        }
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        let circuit = self.circuit();
        let count = circuit.stages.clamp(1, MAX_STAGES);
        let depth = self.params.get(phaser::DEPTH) / 100.0;
        let centre = self.params.get(phaser::CENTRE);
        let spread = circuit.spread * if circuit.high { GATHERED } else { 1.0 };
        let sweep_spread = if circuit.first_order {
            circuit.spread
        } else {
            self.params.get(phaser::SPREAD)
        };
        let resonance_sign = if circuit.resonance_negative {
            -1.0
        } else {
            1.0
        };
        let feedback = self.params.get(phaser::FEEDBACK) / 100.0
            * resonance_sign
            * if circuit.high { HIGH_RESONANCE } else { 1.0 };
        let envelope_amount = self.params.get(phaser::ENVELOPE) / 100.0;
        let mix = self.params.get(phaser::MIX) / 100.0;
        self.output
            .set(level::from_db(self.params.get(phaser::OUTPUT)));
        let character = Character::at(self.params.index_at(phaser::CHARACTER));
        let drive_in = level::from_db(self.params.get(phaser::INPUT_DRIVE));
        let drive_out = level::from_db(self.params.get(phaser::OUTPUT_DRIVE));
        let input_driven = self.params.get(phaser::INPUT_DRIVE) > 0.0;
        let output_driven = self.params.get(phaser::OUTPUT_DRIVE) > 0.0;
        let mod_depth = self.params.get(phaser::MOD_DEPTH);
        let resonance_mod = self.params.get(phaser::RESONANCE_MOD) / 100.0;
        let offset_mod = self.params.get(phaser::OFFSET_MOD) / 100.0;
        let frequency_offset = self.params.get(phaser::FREQUENCY_OFFSET);
        let inverted = self.params.index_at(phaser::MOD_PHASE) == 1;
        let settings = self.motion_settings();
        let attack = self.params.get(phaser::ATTACK) / 1_000.0;
        let release = self.params.get(phaser::RELEASE) / 1_000.0;
        for channel in &mut self.channels {
            channel
                .follower
                .set_times(attack, release, self.sample_rate);
        }
        if self.seeded != Some(block.context.seed) {
            let variation = u64::try_from(self.params.index_at(phaser::SEED)).unwrap_or(0);
            self.motion.reseed(
                block.context.seed ^ variation.wrapping_mul(0x9E37_79B9_7F4A_7C15),
                DOMAIN,
            );
            self.seeded = Some(block.context.seed);
        }
        self.motion.begin(&settings, &block.context);

        // ⛔ **How far above the sweep each stage sits** — a per-block table.
        // ⚠ It depends on the stage and the Spread control and nothing else, so
        // solving its `powf` per stage per sample was twenty-four of them a
        // frame for numbers that cannot change inside a block.
        let mut fan = [0.0_f64; MAX_STAGES];
        for (at, ratio) in fan.iter_mut().take(count).enumerate() {
            *ratio = if circuit.vibe {
                2.0_f64.powf(VIBE_FAN[at % VIBE_FAN.len()] * spread / 3.4)
            } else {
                #[allow(clippy::cast_precision_loss)]
                let fraction = at as f64 / count.max(1) as f64;
                2.0_f64.powf(fraction * spread)
            };
        }
        let nyquist = self.sample_rate * 0.45;

        let frames = block.frames();
        let sample_rate = self.sample_rate;
        let notes = block.notes;
        let mut next_note = 0;
        let mut loudest = 0.0_f64;
        let mut swept = centre;
        let [left, right] = &mut block.lanes;
        for index in 0..frames {
            let detector = left[index].abs().max(right[index].abs());
            loudest = loudest.max(detector);
            // ⚠ **One source, advanced once per frame.** Advancing it inside
            // each channel's loop would run it at twice the rate a producer set.
            let source = self
                .motion
                .next(&settings, detector, notes, index, &mut next_note);
            // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
            let output = self.output.advance();
            let refresh = self.retune == 0;
            self.retune = (self.retune + 1) % STYLE_RETUNE;

            for (which, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                let channel = &mut self.channels[which];
                let dry = lane[index];
                let envelope = channel.follower.process(dry);
                let moved = if inverted && which == 1 {
                    -source
                } else {
                    source
                };
                // ⛔ **The notches move together**, which is what an all-pass
                // chain does and a bank of independent notches does not: one
                // sweep value sets the whole ladder and the spread fans them
                // across it.
                let sweep = depth.mul_add(moved, envelope_amount * envelope.min(1.0));
                let side = if which == 0 { -0.5 } else { 0.5 };
                let mut octaves = sweep * sweep_spread * 0.5;
                if mod_depth != 0.0 || frequency_offset != 0.0 {
                    octaves += mod_depth.mul_add(moved, frequency_offset * side);
                }
                let shaped = if circuit.vibe {
                    // ⛔ The lamp lights fast and fades slow: the sweep spends
                    // longer low than high.
                    let unit = (0.5f64.mul_add(octaves.clamp(-8.0, 8.0) / 8.0, 0.5)).powf(1.6);
                    unit.mul_add(16.0, -8.0)
                } else {
                    octaves
                };
                let base = centre * 2.0_f64.powf(shaped);
                if which == 0 {
                    swept = base;
                }

                let resonance = feedback + resonance_mod * moved;
                let loop_at = offset_mod
                    .mul_add(-moved, circuit.loop_stages)
                    .clamp(1.0, count as f64);
                // ⛔ The wet path's drive, before the chain: its distortion is
                // phased.
                let fed = if input_driven {
                    channel.drive_in.process(dry, character, drive_in)
                } else {
                    dry
                };
                let resonance = resonance.clamp(-1.2, 1.2);
                let injected = resonance * channel.feedback_store;
                let mut signal = resonance.mul_add(channel.feedback_store, fed);
                // ⛔ The taps either side of where the feedback is taken.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let lower = loop_at.floor() as usize;
                let between = loop_at - loop_at.floor();
                let mut tap_low = signal;
                let mut tap_high = signal;
                for (at, ratio) in fan.iter().enumerate().take(count) {
                    // ⚠ `Custom` keeps its old ceiling; a style's first-order
                    // stages stay under the rate's Nyquist too.
                    let ceiling = if circuit.first_order {
                        nyquist.min(20_000.0)
                    } else {
                        20_000.0
                    };
                    let freq = (base * ratio).clamp(20.0, ceiling);
                    if at == lower {
                        tap_low = signal;
                    }
                    if at == lower + 1 {
                        tap_high = signal;
                    }
                    signal = if circuit.first_order {
                        // ⚠ A style's warped gains are solved every
                        // `STYLE_RETUNE` frames, not every one — a `tan` per
                        // stage per sample was 96 a frame for a dual style.
                        if refresh {
                            channel.gains[at] = (core::f64::consts::PI * freq / sample_rate).tan();
                        }
                        channel.poles[at].process(signal, channel.gains[at])
                    } else {
                        let stage = &mut channel.stages[at];
                        stage.set(
                            Band {
                                shape: crate::filter::Shape::AllPass,
                                freq_hz: freq,
                                q: 0.5,
                                gain_db: 0.0,
                            },
                            sample_rate,
                        );
                        stage.process(signal)
                    };
                }
                if lower >= count {
                    tap_low = signal;
                }
                if lower + 1 >= count {
                    tap_high = signal;
                }
                // ⛔ Feedback taken at the loop's place; at a whole number of
                // stages it is that stage's input exactly.
                let tapped = (tap_high - tap_low).mul_add(between, tap_low);
                channel.feedback_store = bound_feedback(tapped);
                if circuit.dual {
                    // ⛔ The second chain, swept the other way round the centre.
                    let mirrored = centre * centre / base.max(1.0);
                    for ((ratio, gain), pole) in fan
                        .iter()
                        .zip(channel.second_gains.iter_mut())
                        .zip(channel.second.iter_mut())
                        .take(count)
                    {
                        if refresh {
                            let freq = (mirrored * ratio).clamp(20.0, nyquist.min(20_000.0));
                            *gain = (core::f64::consts::PI * freq / sample_rate).tan();
                        }
                        signal = pole.process(signal, *gain);
                    }
                }
                let chain = if circuit.negative { -signal } else { signal };
                // ⛔ Deep: the feedback is heard in the dry as well, so at a
                // notch the two still cancel whatever the resonance.
                let wet = if circuit.deep {
                    chain + injected
                } else {
                    chain
                };
                let wet = if output_driven {
                    channel.drive_out.process(wet, character, drive_out)
                } else {
                    wet
                };
                lane[index] = mix.mul_add(wet - dry, dry) * output;
            }
        }
        #[allow(clippy::cast_possible_truncation)]
        {
            self.readings[0] = self.motion.value() as f32;
            self.readings[1] = level::to_db(loudest.max(1e-9)) as f32;
            self.readings[2] = swept as f32;
            self.readings[3] = self.motion.input_level() as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry;
    use crate::testing::{render, render_stereo, sine, GATE_RATE};

    fn phaser() -> Phaser {
        let spec = registry::find("phaser").expect("in the roster");
        let mut device = Phaser::new(spec);
        device.prepare(GATE_RATE, 512);
        device
    }

    #[test]
    fn a_phaser_moves_and_a_stopped_one_does_not() {
        // ⚠ **The control: a phaser whose LFO did nothing would still colour
        // the signal**, so "it changed the sound" is not the test. The output
        // has to change OVER TIME — which is the spread of its own level across
        // many short windows, not the difference between two of them. Two
        // windows can land on the same point of the sweep and read as static.
        let movement = |rate: f64| {
            let mut device = phaser();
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

    /// ⛔ **The device's magnitude response, frozen at its centre** (no sweep,
    /// so it is a fixed filter) at 50 % mix — the notches and peaks of its
    /// circuit — measured from its impulse response, 48 points an octave from
    /// 30 Hz to 15 kHz.
    fn log_sweep(device: &mut Phaser) -> Vec<f64> {
        device.set_param(phaser::DEPTH, 0.0);
        device.set_param(phaser::MIX, 50.0);
        device.reset();
        let mut impulse = vec![0.0; 32_768];
        impulse[0] = 1.0;
        let response = render(device, &impulse, 512);
        (0..431)
            .map(|step| {
                let freq = 30.0 * 2f64.powf(f64::from(step) / 48.0);
                let omega = core::f64::consts::TAU * freq / GATE_RATE;
                let (mut real, mut imag) = (0.0, 0.0);
                for (n, sample) in response.iter().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let phase = omega * n as f64;
                    real += sample * phase.cos();
                    imag -= sample * phase.sin();
                }
                real.hypot(imag)
            })
            .collect()
    }

    /// The response at the sweep's point nearest `freq`.
    fn response(device: &mut Phaser, freq: f64) -> f64 {
        let sweep = log_sweep(device);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = ((freq / 30.0).log2() * 48.0).round() as usize;
        sweep[at.min(sweep.len() - 1)]
    }

    #[test]
    fn the_stage_count_runs_from_two_to_twenty_four_with_odd_counts() {
        // ⛔ The styles reach 2 to 24 first-order stages, odd counts included.
        let mut counts: Vec<usize> = (1..=STYLES).map(|style| circuit(style).stages).collect();
        counts.sort_unstable();
        counts.dedup();
        assert_eq!(counts.first(), Some(&2));
        assert_eq!(counts.last(), Some(&24));
        assert!(counts.iter().any(|stages| stages % 2 == 1), "no odd count");
        // ⛔ And an odd count tilts low: the chain is inverted at the top, so
        // at 50 % the dry and the wet cancel there.
        let mut odd = phaser();
        odd.set_param(phaser::STYLE, 43.0); // Odd 1: three stages
        odd.set_param(phaser::FEEDBACK, 0.0);
        let sweep = log_sweep(&mut odd);
        let low = sweep[0];
        let high = sweep[sweep.len() - 1];
        assert!(
            low > 0.9 && high < 0.4,
            "three stages: {low:.3} low, {high:.3} high"
        );
        // ⚠ Against an even count, which comes back up at the top.
        let mut even = phaser();
        even.set_param(phaser::STYLE, 1.0); // Pedal 1: four stages
        even.set_param(phaser::FEEDBACK, 0.0);
        let top = *log_sweep(&mut even).last().expect("a sweep");
        assert!(
            top > high * 1.5,
            "four stages ended at {top:.3}, three at {high:.3}"
        );
    }

    #[test]
    fn the_sixty_nine_styles_are_sixty_nine_circuits() {
        // ⛔ "Two devices in a batch turn out to be the same device → one is
        // wrong", applied to a device's styles: every pair differs.
        let takes: Vec<Vec<f64>> = (1..=STYLES)
            .map(|style| {
                let mut device = phaser();
                device.set_param(phaser::STYLE, style as f64);
                device.set_param(phaser::MIX, 50.0);
                let (left, right) = crate::testing::host_signal(9_600);
                render_stereo(&mut device, &left, &right, 480).0
            })
            .collect();
        for first in 0..takes.len() {
            for second in (first + 1)..takes.len() {
                let difference: f64 = takes[first]
                    .iter()
                    .zip(&takes[second])
                    .map(|(a, b)| (a - b).abs())
                    .sum();
                assert!(
                    difference > 0.5,
                    "styles {} and {} are one circuit",
                    first + 1,
                    second + 1
                );
            }
        }
    }

    #[test]
    fn a_negative_circuit_thins_the_bass() {
        // ⛔ Circuit polarity: the chain subtracted notches at DC.
        let mut positive = phaser();
        positive.set_param(phaser::FEEDBACK, 0.0);
        let mut negative = phaser();
        negative.set_param(phaser::FEEDBACK, 0.0);
        negative.set_param(phaser::CIRCUIT_POLARITY, 2.0);
        let full = response(&mut positive, 30.0);
        let thin = response(&mut negative, 30.0);
        assert!(full > 0.9, "the positive circuit lost its bass: {full:.3}");
        assert!(thin < full * 0.35, "the negative one kept it: {thin:.3}");
    }

    #[test]
    fn a_deep_notch_stays_deep_as_the_resonance_rises() {
        // ⛔ Notch colour, at the notch the chain makes with no feedback (where
        // it is −1): *Filled*, the feedback is heard there and fills it; *Deep*,
        // the feedback is in the dry as well, so it stays a cancellation.
        let mut plain = phaser();
        plain.set_param(phaser::FEEDBACK, 0.0);
        let notch = log_sweep(&mut plain)
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(at, _)| at);
        let at_notch = |colour: f64| {
            let mut device = phaser();
            device.set_param(phaser::FEEDBACK, 80.0);
            device.set_param(phaser::NOTCH_COLOUR, colour);
            log_sweep(&mut device)[notch]
        };
        let filled = at_notch(1.0);
        let deep = at_notch(2.0);
        assert!(
            deep < filled * 0.25,
            "deep {deep:.4} against filled {filled:.4}"
        );
    }

    #[test]
    fn the_peaks_move_with_the_resonance_offset() {
        // ⛔ The offset takes the feedback between two stages, sliding the
        // resonant peaks against the notches.
        let peak_at = |offset: f64| -> usize {
            let mut device = phaser();
            device.set_param(phaser::FEEDBACK, 85.0);
            device.set_param(phaser::RESONANCE_OFFSET, offset);
            let sweep = log_sweep(&mut device);
            sweep
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map_or(0, |(at, _)| at)
        };
        assert_ne!(peak_at(-100.0), peak_at(100.0), "the offset moved no peak");
    }

    #[test]
    fn peaks_set_apart_from_the_stages_change_the_resonance() {
        let mut tied = phaser();
        tied.set_param(phaser::FEEDBACK, 85.0);
        let mut apart = phaser();
        apart.set_param(phaser::FEEDBACK, 85.0);
        apart.set_param(phaser::PEAKS, 1.0);
        assert_ne!(log_sweep(&mut tied), log_sweep(&mut apart));
    }

    #[test]
    fn high_intensity_rings_on_by_itself() {
        // ⛔ Resonance up to self-oscillation: High intensity takes the loop past
        // unity, held by the loop's limiter, so a struck phaser keeps ringing.
        let mut device = phaser();
        device.set_param(phaser::FEEDBACK, 95.0);
        device.set_param(phaser::INTENSITY, 2.0);
        device.set_param(phaser::DEPTH, 0.0);
        device.set_param(phaser::MIX, 100.0);
        let mut input = vec![0.0; 96_000];
        input[100] = 0.5;
        let out = render(&mut device, &input, 480);
        let late = out[72_000..].iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        assert!(late > 0.01, "it died away: {late}");
        assert!(
            out.iter().all(|s| s.is_finite() && s.abs() < 4.0),
            "it ran away"
        );
    }

    #[test]
    fn the_drive_distorts_only_the_wet_path() {
        // ⛔ Drive the input and the distortion is phased; the dry is never
        // driven — at 0 % mix the device is clean whatever the drive.
        let mut device = phaser();
        device.set_param(phaser::CHARACTER, 1.0);
        device.set_param(phaser::INPUT_DRIVE, 24.0);
        device.set_param(phaser::MIX, 0.0);
        let input = sine(300.0, 0.8, 9_600, GATE_RATE);
        let out = render(&mut device, &input, 480);
        let error: f64 = out.iter().zip(&input).map(|(a, b)| (a - b).abs()).sum();
        assert!(error < 1e-9, "the dry was driven: {error}");
        device.set_param(phaser::MIX, 100.0);
        device.reset();
        let driven = render(&mut device, &input, 480);
        let peak = driven.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
        assert!(peak < 0.8, "the wet was not clipped: {peak}");
    }

    #[test]
    fn the_rhythm_locks_the_sweep_to_the_tempo() {
        // ⛔ Rhythm lock: one LFO cycle per event, landed on the beat — the
        // sweep at the start of every eighth is the same.
        let mut device = phaser();
        device.set_param(phaser::MOD_SOURCE, 1.0);
        device.set_param(phaser::GRID, 1.0);
        device.set_param(phaser::DEPTH, 100.0);
        device.set_param(phaser::LFO_SHAPE, 2.0);
        let input = vec![0.0; 48_000];
        let mut swept = Vec::new();
        for piece in input.chunks(480) {
            let mut left = piece.to_vec();
            let mut right = piece.to_vec();
            // ⚠ Stopped, so the source runs on its own beat clock across the
            // blocks (rolling, it would read the playhead each block).
            let mut block = Block {
                lanes: [&mut left[..], &mut right[..]],
                notes: &[],
                context: crate::device::Context::default(),
            };
            device.process(&mut block);
            swept.push(device.readings[0]);
        }
        // An eighth at 120 BPM is 12 000 samples, 25 blocks of 480.
        assert!(
            (swept[0] - swept[25]).abs() < 1e-3,
            "{} then {}",
            swept[0],
            swept[25]
        );
        assert!((swept[3] - swept[28]).abs() < 1e-3);
    }

    #[test]
    fn the_right_channel_can_sweep_the_other_way() {
        let mut device = phaser();
        device.set_param(phaser::MOD_PHASE, 1.0);
        device.set_param(phaser::DEPTH, 100.0);
        device.set_param(phaser::RATE, 1.0);
        let input = sine(700.0, 0.5, 48_000, GATE_RATE);
        let (left, right) = render_stereo(&mut device, &input, &input, 480);
        let difference: f64 = left[24_000..]
            .iter()
            .zip(&right[24_000..])
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(difference > 10.0, "the channels moved together");
    }
}
