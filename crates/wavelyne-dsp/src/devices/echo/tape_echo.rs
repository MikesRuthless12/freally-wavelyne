// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Tape Echo
// ─────────────────────────────────────────────────────────────────────────────

//! ⛔⛔ **`Wavelyne Tape Echo` — the modelled echo, raised to the flagship class** (TASK-642).
//!
//! ▶ **Four lines, two a side**, each a memory with its medium wrapped round it ([`line`]):
//! the ONE tape engine (`devices::amp::tape_machine`, ticked on the record side — never a
//! second tape model), a bucket brigade's electronics, or a clean memory. Every mode is a
//! routing of the same four:
//!
//! | Mode | the lines |
//! |---|---|
//! | Single | each side a loop of two lines in series, so Groove can swing every other repeat |
//! | Dual, Ratio | the same, line 1 the left, line 2 the right, routed by Feedback Routing |
//! | Ping-Pong | the input summed, line 1 to the left, line 2 to the right, crossing |
//! | Rhythm | each side one loop a pattern long, up to sixteen taps reading it ([`rhythm`]) |
//!
//! ▶ **The Machine and forty-four styles** ([`styles`]): the primary reference's thirty-one and
//! the other references' thirteen voicings, each a whole tone model; the style editor's controls
//! move each part from where the style put it.
//!
//! ▶ **The multiplier doubles every time** (a memory unit's ×2 to ×8, the bandwidth halved each
//! step); Adjust sweeps both lines' times smoothly; Time Change bends, fades or jumps a moved
//! time; Freeze holds the loop whole; MIDI Control lets notes in the block freeze, multiply and
//! adjust (today's graph gives notes only to instruments: the tests place them in the block).
//!
//! ⚠ **An upgrade on purpose** (the owner, 2026-11-14): the Machine on tape records through the
//! ONE tape engine where the old device ran a one-pole and a `tanh`, so an old project's tape
//! echo carries the engine's colour (`the_machine_style_runs_the_one_tape_engine`).
//!
//! ⛔ **A delay is not latency** (the dry path is immediate), and every random movement is
//! seeded (§ F-43).

mod line;
mod rhythm;
mod styles;

use crate::delay::DelayLine;
use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice, CHANNELS, READINGS};
use crate::devices::amp::tape_machine::{
    rate_scale, Machine, MachineDesign, Track, Transport, FORMULATIONS, GAP_MICRONS,
};
use crate::devices::echo_kit::{
    auto_gain, feedback_pair, note_beats, note_seconds, polarity, size_scale, widen, Routing,
    SatKind, SatTimes, TimeChange, WobbleShape, GRAIN_S, PRIME_STRETCH, SAT_KINDS,
};
use crate::devices::{bound_feedback, Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Coefficients};
use crate::level;

use line::{
    hiss_for, pitch_latency, EchoLine, FinishSet, ListenSet, Share, Target, ToneSet, Voice,
};
use rhythm::{layout, Drawn, LevelShape, PanPlace, RhythmSet, RhythmTaps, GRID_BEATS};
use styles::{style, Medium};

// `Wavelyne Tape Echo`'s control indices, in panel order.
/// The free-running time.
pub(super) const TIME: usize = 0;
/// Which division, or free.
pub(super) const SYNC: usize = 1;
/// How much comes back.
pub(super) const FEEDBACK: usize = 2;
/// Tape or bucket brigade (the Machine style's).
pub(super) const MEDIUM: usize = 3;
/// How many buckets, when it is one.
pub(super) const STAGES: usize = 4;
/// How many playback heads.
pub(super) const HEADS: usize = 5;
/// The slow wobble.
pub(super) const WOW: usize = 6;
/// The fast one.
pub(super) const FLUTTER: usize = 7;
/// How worn the machine is.
pub(super) const AGE: usize = 8;
/// How hard the repeats are driven.
pub(super) const SATURATION: usize = 9;
/// The noise floor.
pub(super) const NOISE: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
/// The style.
pub(super) const STYLE: usize = 12;
/// Single, Dual, Ping-Pong, Rhythm or Ratio.
pub(super) const MODE: usize = 13;
/// Line 2's free time.
pub(super) const TIME2: usize = 14;
/// Line 2's division.
pub(super) const SYNC2: usize = 15;
/// Line 2's time as a ratio of line 1's (the Ratio mode).
pub(super) const RATIO: usize = 16;
/// The two lines' levels, or the left against the right.
pub(super) const BALANCE: usize = 17;
/// How far the Own routing crosses.
pub(super) const CROSS_FEEDBACK: usize = 18;
/// The two lines' feedback against each other.
pub(super) const FEEDBACK_BALANCE: usize = 19;
/// Where each line's return goes.
pub(super) const ROUTING: usize = 20;
/// Line 2 follows line 1's time and feedback.
pub(super) const LINK: usize = 21;
/// The echoes' width.
pub(super) const WIDTH: usize = 22;
/// The right side's time against the left's.
pub(super) const ECHO_OFFSET: usize = 23;
/// Swing or shuffle.
pub(super) const GROOVE: usize = 24;
/// Behind or ahead of the beat.
pub(super) const FEEL: usize = 25;
/// The odd repeats or the others louder (line 1's).
pub(super) const ACCENT: usize = 26;
/// Line 2's accent.
pub(super) const ACCENT2: usize = 27;
/// How many rhythm taps.
pub(super) const REPEATS: usize = 28;
/// Where new taps land.
pub(super) const GRID: usize = 29;
/// The pattern's length, in beats.
pub(super) const PATTERN_LENGTH: usize = 30;
/// The level shape over the taps.
pub(super) const TAP_SHAPE: usize = 31;
/// How much of it.
pub(super) const SHAPE_AMOUNT: usize = 32;
/// Where the taps sit.
pub(super) const TAP_PAN: usize = 33;
/// The low cut.
pub(super) const LOW_CUT: usize = 34;
/// The high cut.
pub(super) const HIGH_CUT: usize = 35;
/// In the loop or on the output.
pub(super) const CUT_PLACE: usize = 36;
/// The low shelf on the first repeat.
pub(super) const LOW_SHELF: usize = 37;
/// … and each repeat after.
pub(super) const LOW_DECAY: usize = 38;
/// The mid on the first repeat.
pub(super) const MID_GAIN: usize = 39;
/// Where the mid sits.
pub(super) const MID_FREQUENCY: usize = 40;
/// … and each repeat after.
pub(super) const MID_DECAY: usize = 41;
/// The high shelf on the first repeat.
pub(super) const HIGH_SHELF: usize = 42;
/// … and each repeat after.
pub(super) const HIGH_DECAY: usize = 43;
/// The smear.
pub(super) const DIFFUSION: usize = 44;
/// Its size.
pub(super) const DIFFUSION_SIZE: usize = 45;
/// After the echoes, or in the loop.
pub(super) const DIFFUSION_PLACE: usize = 46;
/// The Wobble's depth.
pub(super) const WOBBLE: usize = 47;
/// Its rate.
pub(super) const WOBBLE_RATE: usize = 48;
/// Its shape.
pub(super) const WOBBLE_SHAPE: usize = 49;
/// Where it goes.
pub(super) const WOBBLE_TARGET: usize = 50;
/// Its rate or phase spread over the lines.
pub(super) const WOBBLE_SYNC: usize = 51;
/// Its depth between the lines.
pub(super) const WOBBLE_BALANCE: usize = 52;
/// The saturation's type.
pub(super) const SATURATION_TYPE: usize = 53;
/// The output's saturation.
pub(super) const OUTPUT_SATURATION: usize = 54;
/// The echoes' input level.
pub(super) const INPUT: usize = 55;
/// Their output level.
pub(super) const OUTPUT: usize = 56;
/// The prime spacing.
pub(super) const PRIME: usize = 57;
/// Bend, fade or jump.
pub(super) const TIME_CHANGE: usize = 58;
/// The time multiplier.
pub(super) const MULTIPLIER: usize = 59;
/// Both times swept.
pub(super) const ADJUST: usize = 60;
/// Hold what is in the memory.
pub(super) const FREEZE: usize = 61;
/// The echoes' level against the feedback.
pub(super) const AUTO_GAIN: usize = 62;
/// Which line's polarity is flipped.
pub(super) const POLARITY: usize = 63;
/// Line 1's pan.
pub(super) const PAN1: usize = 64;
/// Line 2's pan.
pub(super) const PAN2: usize = 65;
/// How far the input ducks the echoes.
pub(super) const DUCK: usize = 66;
/// How fast it lets go.
pub(super) const DUCK_RELEASE: usize = 67;
/// MIDI notes freeze, multiply and adjust.
pub(super) const MIDI_CONTROL: usize = 68;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = MIDI_CONTROL + 1;

/// The Mode selector's choices.
const SINGLE: usize = 0;
/// See [`SINGLE`].
const DUAL: usize = 1;
/// See [`SINGLE`].
const PING_PONG: usize = 2;
/// See [`SINGLE`].
const RHYTHM: usize = 3;
/// See [`SINGLE`].
const RATIO_MODE: usize = 4;

/// The Medium selector's tape.
const MEDIUM_TAPE: usize = 0;

/// ⛔ How long a line's time glides to a moved setting, in seconds — the tape-echo pitch bend.
pub(super) const TIME_GLIDE_S: f64 = 0.08;

/// ⛔ **The longest a line's time can be, in seconds**, before the multiplier.
const MAX_TIME_S: f64 = 4.0;

/// ⛔ **What the first line of each side can hold**: a rhythm pattern of eight beats at
/// 60 bpm, and the offsets around it.
const LONG_LINE_S: f64 = 8.2;

/// ⛔ **What the split read can hold**, in seconds — the Wobble's deepest and a margin.
pub(super) const SPLIT_RESERVE_S: f64 = 0.012;

/// The Wobble's deepest, in seconds.
const WOBBLE_MAX_S: f64 = 0.005;

/// The transport's wander at full Wow or Flutter, in seconds (a fixed physical wobble).
const WANDER_S: f64 = 0.001_5;

/// How far Feel reaches either way, in seconds.
const FEEL_RESERVE_S: f64 = 0.051;

/// How deep a stereo pair's own movement reads, in seconds.
const PAIR_DEPTH_S: f64 = 0.000_7;

/// ⛔ **Where each live reading sits** — for a face.
pub mod reading {
    /// The echoes' input peak, dBFS.
    pub const INPUT_DB: usize = 0;
    /// Their output peak, dBFS.
    pub const OUTPUT_DB: usize = 1;
    /// Line 1's time, ms (as heard: the multiplier in it).
    pub const TIME1_MS: usize = 2;
    /// Line 2's time, ms.
    pub const TIME2_MS: usize = 3;
    /// The rhythm pattern's length, ms.
    pub const PATTERN_MS: usize = 4;
    /// Frozen, one or zero.
    pub const FROZEN: usize = 5;
    /// The multiplier in force.
    pub const MULTIPLIER: usize = 6;
    /// The feedback in force, percent.
    pub const FEEDBACK: usize = 7;
}

/// ⛔ **What MIDI notes have set**, when MIDI Control is on — until it is turned off or the
/// device is reset.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Midi {
    /// Freeze toggled by a note (on top of the control).
    freeze: bool,
    /// A multiplier a note chose.
    multiplier: Option<usize>,
    /// An adjust a note chose, percent.
    adjust: Option<f64>,
}

impl Midi {
    /// ⛔ **The notes this block** — C1 to B1 toggle freeze, C2 to D♯2 choose ×1 to ×8, C3 to
    /// C5 adjust both times from −100 % to +100 % (the note's distance from C4).
    fn hear(&mut self, message: NoteMessage) {
        if let NoteMessage::On { note, .. } = message {
            match note {
                24..=35 => self.freeze = !self.freeze,
                36..=39 => self.multiplier = Some(usize::from(note - 36)),
                48..=72 => self.adjust = Some((f64::from(note) - 60.0) / 12.0 * 100.0),
                _ => {}
            }
        }
    }
}

/// `Wavelyne Tape Echo` — the modelled echo.
pub(crate) struct TapeEcho {
    /// Its controls.
    params: Params,
    /// The four lines: line 1 left, line 1 right, line 2 left, line 2 right.
    lines: Vec<EchoLine>,
    /// Feel's input pre-delay, a side.
    feel_in: [DelayLine; CHANNELS],
    /// Feel's return delay (ahead of the beat), a side.
    feel_back: [DelayLine; CHANNELS],
    /// ⛔ The transport's wow and flutter — ONE, for every line (the tape engine's).
    transport: Transport,
    /// What the ducker listens to: the dry input, shared.
    ducker: Follower,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// Feedback, smoothed.
    feedback: Smoothed,
    /// The echoes' output gain, smoothed.
    gain: Smoothed,
    /// The pattern a producer drew.
    drawn: Drawn,
    /// Whether a pattern was handed over (a recipe line cannot carry it).
    custom: bool,
    /// Each stereo pair's own movement, in turns.
    pair_phases: [f64; rhythm::MAX_TAPS],
    /// The Sync choices last block, so a changed note value crossfades.
    last_sync: [usize; 2],
    /// What MIDI notes have set.
    midi: Midi,
    /// The live readings.
    readings: [f64; READINGS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl TapeEcho {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            feel_in: [DelayLine::new(8), DelayLine::new(8)],
            feel_back: [DelayLine::new(8), DelayLine::new(8)],
            transport: Transport::default(),
            ducker: Follower::new(Detection::Peak, 0.002, 0.15, 48_000.0),
            mix: Smoothed::glide(0.3),
            feedback: Smoothed::glide(0.35),
            gain: Smoothed::glide(1.0),
            drawn: Drawn::default(),
            custom: false,
            pair_phases: [0.0; rhythm::MAX_TAPS],
            last_sync: [0; 2],
            midi: Midi::default(),
            readings: [0.0; READINGS],
            sample_rate: 48_000.0,
        }
    }

    /// The echoes' output gain the controls ask for.
    fn wet_gain(&self, feedback: f64) -> f64 {
        let trim =
            level::from_db(self.params.get(OUTPUT) + style(self.params.index_at(STYLE)).level_db);
        if self.params.on(AUTO_GAIN) {
            trim * auto_gain(feedback)
        } else {
            trim
        }
    }

    /// ⛔ **The medium this block, from the style or the Machine's own controls.**
    fn voice(&self, rate: f64) -> (Voice, f64) {
        let chosen = style(self.params.index_at(STYLE));
        let age = self.params.get(AGE);
        let drive_db = self.params.get(SATURATION) + chosen.drive_db;
        let tape = |reel: styles::Reel| {
            let machine = Machine {
                speed_ips: reel.speed_ips,
                formulation: FORMULATIONS[reel.formulation.min(FORMULATIONS.len() - 1)],
                drive_db,
                saturation: reel.saturation,
                headroom_db: reel.headroom_db,
                pre_emphasis: reel.pre_emphasis,
                // ⚠ No head bump: in a loop it would compound into a bass runaway.
                head_bump_db: 0.0,
                hf_loss_hz: (reel.hf_loss_hz * (1.0 - age * 0.6)).clamp(1_200.0, rate * 0.45),
                gap_microns: GAP_MICRONS,
                wear: (reel.wear + age * 0.5).min(1.0),
                ..Machine::default()
            };
            let design = MachineDesign::new(&machine, Track::One, rate);
            let norm = (design.drive() * design.knee()).max(1e-6);
            (Voice::Tape { design, norm }, reel.speed_ips)
        };
        match chosen.medium {
            Medium::Machine => {
                if self.params.index_at(MEDIUM) == MEDIUM_TAPE {
                    // ⛔ The Machine on tape: the engine, Age its gap and its top.
                    tape(styles::Reel {
                        speed_ips: 15.0,
                        formulation: 0,
                        hf_loss_hz: 14_000.0 * (1.0 - age * 0.85) / (1.0 - age * 0.6).max(0.1),
                        wear: 0.0,
                        saturation: 0.0,
                        headroom_db: 24.0,
                        pre_emphasis: 0.0,
                    })
                } else {
                    let stages = super::TAPE_ECHO_STAGES
                        .get(self.params.index_at(STAGES))
                        .copied()
                        .unwrap_or(1_024);
                    (Voice::Bucket { stages }, 15.0)
                }
            }
            Medium::Tape(reel) => tape(reel),
            Medium::Bucket(stages) => (Voice::Bucket { stages }, 15.0),
            Medium::Digital => (Voice::Digital, 15.0),
        }
    }

    /// The time a Time and a Sync control ask for, in samples, adjusted.
    fn time_of(&self, time: usize, sync: usize, tempo: f64, adjust: f64) -> f64 {
        note_seconds(self.params.index_at(sync), self.params.get(time), tempo)
            * self.sample_rate
            * adjust
    }

    /// ⛔ **The pattern this block.**
    fn rhythm(&self, tempo: f64, feel: f64, adjust: f64) -> RhythmTaps {
        let synced = note_beats(self.params.index_at(SYNC)) > 0.0;
        let beat = 60.0 / tempo.clamp(20.0, 400.0) * self.sample_rate * adjust;
        layout(
            &self.drawn,
            &RhythmSet {
                repeats: self.params.index_at(REPEATS),
                grid: GRID_BEATS
                    .get(self.params.index_at(GRID))
                    .copied()
                    .unwrap_or(0.5),
                beats: self.params.get(PATTERN_LENGTH),
                beat_samples: synced.then_some(beat),
                free_samples: self.params.get(TIME) / 1_000.0 * self.sample_rate * adjust,
                groove: self.params.get(GROOVE) / 100.0,
                accent: self.params.get(ACCENT) / 100.0,
                feel: feel.max(0.0),
                shape: (
                    LevelShape::from_choice(self.params.index_at(TAP_SHAPE)),
                    self.params.get(SHAPE_AMOUNT) / 100.0,
                ),
                pan: PanPlace::from_choice(self.params.index_at(TAP_PAN)),
                prime: self.params.on(PRIME),
            },
        )
    }
}

/// A filter's coefficients when it does something.
fn shelf(band: Band, gain_db: f64, rate: f64) -> Option<Coefficients> {
    (gain_db.abs() > 1e-9).then(|| band.coefficients(rate))
}

impl StockDevice for TapeEcho {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, max_block: usize) {
        self.sample_rate = sample_rate;
        // ⚠ Line 1 of each side holds a rhythm's longest pattern; line 2 a line's longest time.
        self.lines = (0..4_u64)
            .map(|index| {
                let seconds = if index < 2 {
                    LONG_LINE_S
                } else {
                    MAX_TIME_S + 0.2
                };
                EchoLine::new(seconds, sample_rate, max_block, index + 1)
            })
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let feel = (FEEL_RESERVE_S * sample_rate) as usize + 8;
        self.feel_in = [DelayLine::new(feel), DelayLine::new(feel)];
        self.feel_back = [DelayLine::new(feel), DelayLine::new(feel)];
        for line in &mut self.lines {
            line.head.prepare(sample_rate);
        }
        self.transport.reset();
        self.ducker = Follower::new(Detection::Peak, 0.002, 0.15, sample_rate);
        self.mix.prepare(sample_rate);
        self.feedback.prepare(sample_rate);
        self.gain.prepare(sample_rate);
        self.settle();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(MIX) / 100.0);
        let feedback = self.params.get(FEEDBACK) / 100.0;
        self.feedback.jump(feedback);
        self.gain.jump(self.wet_gain(feedback));
        for line in &mut self.lines {
            line.head.reset();
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ **A delay is not latency.** Its output is late because that is what
        // was asked for; the dry path is not late at all.
        0
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for line in self.feel_in.iter_mut().chain(self.feel_back.iter_mut()) {
            line.reset();
        }
        self.transport.reset();
        self.ducker.reset();
        self.pair_phases = [0.0; rhythm::MAX_TAPS];
        self.midi = Midi::default();
        self.readings = [0.0; READINGS];
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        for (slot, value) in out.iter_mut().zip(self.readings) {
            #[allow(clippy::cast_possible_truncation)]
            let narrowed = value as f32;
            *slot = narrowed;
        }
        true
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match Drawn::parse(state) {
            Some(drawn) => {
                self.custom = drawn.count > 0;
                self.drawn = drawn;
                true
            }
            None => false,
        }
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.custom.then_some("echoPattern")
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < 4 {
            return;
        }
        let rate = self.sample_rate;
        let context = block.context;
        let tempo = context.tempo_bpm;

        // ── MIDI ──
        if self.params.on(MIDI_CONTROL) {
            for note in block.notes {
                self.midi.hear(note.message);
            }
        } else {
            self.midi = Midi::default();
        }

        // ── Read once: the style, the medium, the modes ──
        let chosen = style(self.params.index_at(STYLE));
        let mode = self.params.index_at(MODE).min(RATIO_MODE);
        let freeze = self.params.on(FREEZE) != self.midi.freeze;
        let multiplier = self
            .midi
            .multiplier
            .unwrap_or_else(|| self.params.index_at(MULTIPLIER))
            .min(3);
        let adjust = 2f64.powf(self.midi.adjust.unwrap_or_else(|| self.params.get(ADJUST)) / 100.0);
        let (voice, speed) = self.voice(rate);
        let times = SatTimes::new(rate);
        let noise_db = self.params.get(NOISE) + chosen.noise_db;
        let hiss = match voice {
            Voice::Digital => None,
            _ => hiss_for(noise_db, speed, rate),
        };
        let heads = if mode == RHYTHM {
            1
        } else {
            self.params.index_at(HEADS).min(3) + 1
        };
        let change = TimeChange::from_choice(self.params.index_at(TIME_CHANGE));

        // ── The tone inside the loop ──
        let q = core::f64::consts::FRAC_1_SQRT_2;
        let nyquist = rate * 0.45;
        let band = [
            (chosen.band[0] > 0.0).then(|| Band::high_pass(chosen.band[0], q).coefficients(rate)),
            (chosen.band[1] > 0.0)
                .then(|| Band::low_pass(chosen.band[1].min(nyquist), q).coefficients(rate)),
        ];
        let colour = shelf(
            Band::bell(
                chosen.colour[0].min(nyquist),
                chosen.colour[1],
                chosen.colour[2],
            ),
            chosen.colour[2],
            rate,
        );
        let low_cut = self.params.get(LOW_CUT);
        let high_cut = self.params.get(HIGH_CUT);
        let cuts = [
            (low_cut > 10.5).then(|| Band::high_pass(low_cut, q).coefficients(rate)),
            (high_cut < 19_900.0)
                .then(|| Band::low_pass(high_cut.min(nyquist), q).coefficients(rate)),
        ];
        let cuts_in_loop = self.params.index_at(CUT_PLACE) == 0;
        let mid_hz = self.params.get(MID_FREQUENCY).min(nyquist);
        let eq_at = |low: usize, mid: usize, high: usize| -> [Option<Coefficients>; 3] {
            [
                shelf(
                    Band::low_shelf(250.0, q, self.params.get(low)),
                    self.params.get(low),
                    rate,
                ),
                shelf(
                    Band::bell(mid_hz, 0.9, self.params.get(mid)),
                    self.params.get(mid),
                    rate,
                ),
                shelf(
                    Band::high_shelf(4_000.0_f64.min(nyquist), q, self.params.get(high)),
                    self.params.get(high),
                    rate,
                ),
            ]
        };
        let sat_choice = self.params.index_at(SATURATION_TYPE);
        let sat = if sat_choice == 0 {
            chosen.sat
        } else {
            SAT_KINDS
                .get(sat_choice - 1)
                .copied()
                .unwrap_or(SatKind::Clean)
        };
        // ⚠ On tape the engine is the saturation (the drive went into it); a style's own type
        // or a chosen one is added on top only when asked for.
        let loop_sat = match (voice, sat_choice) {
            (Voice::Tape { .. }, 0) => SatKind::Clean,
            _ => sat,
        };
        let diffusion = (chosen.diffusion.0 + self.params.get(DIFFUSION) / 100.0).min(1.0);
        let diffusion_scale = chosen.diffusion.1 * size_scale(self.params.get(DIFFUSION_SIZE));
        let diffuse_in_loop = chosen.diffusion.2 || self.params.index_at(DIFFUSION_PLACE) == 1;
        let (hold, bits) = chosen.crush;
        let grain = (GRAIN_S * rate).floor();
        let pitched = chosen.pitch_cents != 0.0 || chosen.reverse;
        // ⚠ A style that keeps its band outside the loop hands it to the finish.
        let (loop_band, loop_colour, out_band, out_colour) = if chosen.outside {
            ([None, None], None, band, colour)
        } else {
            (band, colour, [None, None], None)
        };
        let tone = ToneSet {
            band: loop_band,
            colour: loop_colour,
            cuts: if cuts_in_loop { cuts } else { [None, None] },
            eq: eq_at(LOW_DECAY, MID_DECAY, HIGH_DECAY),
            sat: loop_sat,
            drive: level::from_db(self.params.get(SATURATION) + chosen.drive_db),
            times,
            split: chosen.split,
            hold: hold.max(1),
            quantum: if bits > 0.0 {
                2f64.powf(1.0 - bits)
            } else {
                0.0
            },
            chop_hz: chosen.chop_hz,
            diffuse: diffuse_in_loop,
            shift_hz: chosen.shift_hz,
            pitch: pitched.then_some((chosen.pitch_cents, chosen.reverse, chosen.pitch_mix)),
            grain,
            sample_rate: rate,
        };
        let finish = FinishSet {
            eq: eq_at(LOW_SHELF, MID_GAIN, HIGH_SHELF),
            cuts: if cuts_in_loop { [None, None] } else { cuts },
            diffuse: !diffuse_in_loop,
            sat: if sat == SatKind::Clean {
                SatKind::Classic
            } else {
                sat
            },
            drive: level::from_db(self.params.get(OUTPUT_SATURATION) + chosen.out_drive_db),
            times,
            band: out_band,
            colour: out_colour,
            phaser: chosen.phaser,
            sample_rate: rate,
        };

        // ── How the lines listen ──
        let wobble_depth = self.params.get(WOBBLE) / 100.0 * WOBBLE_MAX_S * rate;
        let target = match self.params.index_at(WOBBLE_TARGET) {
            1 => Target::Feedback,
            2 => Target::Output,
            _ => Target::Both,
        };
        let one_sided = target != Target::Both && wobble_depth > 0.0;
        let split_centre = if one_sided {
            WOBBLE_MAX_S * rate + 2.0
        } else {
            0.0
        };
        let listen = ListenSet {
            voice,
            heads,
            hiss,
            // ⛔ The transport's wow and flutter move a TAPE (and the Machine, on either medium,
            // as it always did); a bucket or a memory style moves only by its own movement.
            wow_depth: if matches!(chosen.medium, Medium::Machine | Medium::Tape(_)) {
                WANDER_S * rate
            } else {
                0.0
            },
            movement: (
                chosen.movement.0 / 1_000.0 * rate,
                chosen.movement.1,
                chosen.movement.2,
            ),
            voices: chosen.voices,
            wobble: (
                wobble_depth,
                self.params.get(WOBBLE_RATE),
                WobbleShape::from_choice(self.params.index_at(WOBBLE_SHAPE)),
            ),
            target: if one_sided { target } else { Target::Both },
            split_centre,
            freeze,
            shortest: 2.0 + split_centre,
            sample_rate: rate,
        };
        let spread = self.params.get(WOBBLE_SYNC) / 100.0;
        let tilt = self.params.get(WOBBLE_BALANCE) / 100.0;
        let share = |line: usize| -> Share {
            #[allow(clippy::cast_precision_loss)]
            let place = line as f64;
            let second = line >= 2;
            Share {
                depth: if second {
                    1.0 + tilt.min(0.0)
                } else {
                    1.0 - tilt.max(0.0)
                },
                rate: 1.0 + spread.max(0.0) * 0.12 * place,
                phase: (-spread).max(0.0) * 0.25 * place,
            }
        };

        // ── The times ──
        let feel = self.params.get(FEEL) / 1_000.0 * rate;
        let (feel_ahead, feel_behind) = ((-feel).max(0.0), feel.max(0.0));
        let groove = self.params.get(GROOVE) / 300.0;
        let prime = self.params.on(PRIME);
        let stretch = |line: usize| if prime { PRIME_STRETCH[line] } else { 1.0 };
        let one = self.time_of(TIME, SYNC, tempo, adjust);
        let linked = self.params.on(LINK);
        let two = match mode {
            RATIO_MODE => one * self.params.get(RATIO),
            _ if linked => one,
            _ => self.time_of(TIME2, SYNC2, tempo, adjust),
        };
        let offset = self.params.get(ECHO_OFFSET) / 1_000.0 * rate;
        let pattern = (mode == RHYTHM).then(|| self.rhythm(tempo, feel, adjust));
        // Each line's time in kept samples: heard that many frames late at ×1, `factor` times
        // that at a multiplier.
        let mut heard = [0.0_f64; 4];
        match mode {
            PING_PONG => {
                heard[0] = one * (1.0 + groove) - feel_ahead;
                heard[1] = (two - groove * one).max(1.0);
            }
            RHYTHM => {
                let length = pattern.map_or(one, |taps| taps.length);
                heard[0] = length;
                heard[1] = length;
            }
            _ => {
                let sides = if mode == SINGLE {
                    [one, one + offset]
                } else {
                    [one, two]
                };
                for (side, time) in sides.into_iter().enumerate() {
                    heard[side] = time * (1.0 + groove) - feel_ahead;
                    heard[side + 2] = time * (1.0 - groove);
                }
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let factor = crate::devices::echo_kit::MULTIPLIERS[multiplier] as f64;
        let syncs = [self.params.index_at(SYNC), self.params.index_at(SYNC2)];
        let wobble_room = wobble_depth + listen.movement.0 * 1.5 + WANDER_S * rate + 8.0;
        for (index, line) in self.lines.iter_mut().enumerate() {
            line.tone.diffuser.set(diffusion, diffusion_scale);
            line.finish.diffuser.set(diffusion, diffusion_scale);
            // ⛔ **A diffuser in the loop is a delay in the loop** (`Wavelyne Delay`'s CRD6):
            // at any amount its all-passes hold a repeat back by their own length, and the
            // error would add up repeat by repeat. The line is read that much sooner.
            // ⚠ And a pitch shifter in the loop holds a repeat back half a grain: likewise.
            let smear = if diffuse_in_loop && line.tone.diffuser.active() {
                line.tone.diffuser.delay()
            } else {
                0.0
            } + if pitched { pitch_latency(grain) } else { 0.0 };
            // ⛔ **The multiplier doubles the time** (each kept sample spans `factor` frames):
            // a line set to `t` holds `t` kept samples and is heard `t × factor` late. ⚠ The
            // loop's diffuser runs at the full rate, so its delay comes off in kept samples.
            let kept = (heard[index] * stretch(index) - smear / factor).clamp(
                listen.shortest + 1.0,
                line.memory.max_time() - wobble_room - split_centre,
            );
            let sync = syncs[usize::from(index % 2 == 1 && mode != SINGLE)];
            let side_sync = if index % 2 == 1 && mode != SINGLE {
                1
            } else {
                0
            };
            let crossfade = sync != self.last_sync[side_sync];
            line.head.aim(kept, change, crossfade);
            line.set_voice(&voice, noise_db - 12.0, multiplier, rate);
            line.tone.apply(&tone);
            line.finish.apply(&finish);
        }
        self.last_sync = syncs;

        // ── The levels ──
        let feedback_target = if freeze {
            1.0
        } else {
            self.params.get(FEEDBACK) / 100.0
        };
        self.feedback.set(feedback_target);
        self.mix.set(self.params.get(MIX) / 100.0);
        self.gain.set(self.wet_gain(feedback_target));
        let input_gain = level::from_db(self.params.get(INPUT));
        let routing = Routing::from_choice(self.params.index_at(ROUTING))
            .matrix(self.params.get(CROSS_FEEDBACK) / 100.0);
        let feedback_tilt = if linked {
            0.0
        } else {
            self.params.get(FEEDBACK_BALANCE) / 100.0
        };
        let accents = [
            self.params.get(ACCENT) / 100.0,
            if mode == SINGLE || mode == PING_PONG {
                self.params.get(ACCENT) / 100.0
            } else {
                self.params.get(ACCENT2) / 100.0
            },
        ];
        let flips = polarity(self.params.index_at(POLARITY));
        let pans = [
            level::pan_gains(self.params.get(PAN1) / 100.0),
            level::pan_gains(self.params.get(PAN2) / 100.0),
        ];
        let line_levels = level::balance_gains(self.params.get(BALANCE) / 100.0);
        let width = self.params.get(WIDTH) / 100.0;
        let duck_db = self.params.get(DUCK) + chosen.duck_db;
        self.ducker
            .set_times(0.002, self.params.get(DUCK_RELEASE) / 1_000.0, rate);
        let wow = self.params.get(WOW) / 100.0;
        let flutter = self.params.get(FLUTTER) / 100.0;
        let wobble_scale = rate_scale(speed, 100.0);
        let pair_step = PAIR_DEPTH_S * rate;

        let frames = block.frames();
        let [left, right] = &mut block.lanes;
        let mut input_peak = 0.0_f64;
        let mut output_peak = 0.0_f64;
        for index in 0..frames {
            let mix = self.mix.advance();
            let feedback = self.feedback.advance();
            let gain = self.gain.advance();
            let dry = [left[index], right[index]];
            let loudest = dry[0].abs().max(dry[1].abs());
            let envelope = self
                .ducker
                .process(if loudest.is_finite() { loudest } else { 0.0 });
            let duck = if duck_db > 0.0 {
                level::from_db(-duck_db * envelope.min(1.0))
            } else {
                1.0
            };
            let into = if freeze {
                [0.0; CHANNELS]
            } else {
                dry.map(|sample| {
                    if sample.is_finite() {
                        sample * input_gain
                    } else {
                        0.0
                    }
                })
            };
            input_peak = input_peak.max(into[0].abs()).max(into[1].abs());
            // ⚠ Feel behind the beat: the echoes' input, late.
            let into: [f64; CHANNELS] = if feel_behind > 0.0 {
                core::array::from_fn(|side| {
                    self.feel_in[side].write(into[side]);
                    self.feel_in[side].read(feel_behind)
                })
            } else {
                into
            };
            let wander = self
                .transport
                .advance(wow, flutter, wobble_scale, wobble_scale, rate);
            let mut wet = [0.0_f64; CHANNELS];
            match mode {
                RHYTHM => {
                    let taps = pattern.unwrap_or_default();
                    // ⛔ The loop: each side's line read a pattern long, toned, sent round.
                    let mut loops = [0.0_f64; CHANNELS];
                    for (side, value) in loops.iter_mut().enumerate() {
                        *value = self.lines[side]
                            .listen(&listen, &tone, wander, share(side))
                            .0;
                    }
                    // ⛔ The taps: raw reads of the same lines, panned, then toned.
                    let mut sums = [0.0_f64; CHANNELS];
                    let pairs = PanPlace::from_choice(self.params.index_at(TAP_PAN))
                        == PanPlace::StereoPairs;
                    let reach = self.lines[0].memory.max_time() - 4.0;
                    for tap in 0..taps.count {
                        let mut at = taps.at[tap];
                        if at + offset > reach {
                            // ⚠ A tap past what the line holds (a long pattern at a slow tempo)
                            // is dropped, never read at the line's end — a misplaced tap.
                            continue;
                        }
                        if pairs {
                            self.pair_phases[tap] = (self.pair_phases[tap]
                                + (0.3 + 0.11 * f64::from(u8::try_from(tap).unwrap_or(0))) / rate)
                                .fract();
                            at +=
                                (core::f64::consts::TAU * self.pair_phases[tap]).sin() * pair_step;
                        }
                        let offset_right = offset;
                        let reads = [
                            self.lines[0].tap(at, listen.shortest),
                            self.lines[1].tap(at + offset_right, listen.shortest),
                        ];
                        let pan = taps.pan[tap];
                        let mid = 0.5 * (reads[0] + reads[1]);
                        let side = 0.5 * (reads[0] - reads[1]) * (1.0 - pan.abs());
                        let (to_left, to_right) = level::pan_gains(pan);
                        let gain = taps.gain[tap];
                        sums[0] += gain * mid.mul_add(core::f64::consts::SQRT_2 * to_left, side);
                        sums[1] += gain * mid.mul_add(core::f64::consts::SQRT_2 * to_right, -side);
                    }
                    for side in 0..CHANNELS {
                        let returned = bound_feedback(feedback * loops[side]);
                        let rebuilt = self.lines[side].rebuild(sums[side]);
                        let played = match voice {
                            Voice::Bucket { .. } => {
                                self.lines[side].play_bucket(rebuilt, taps.length)
                            }
                            _ => rebuilt,
                        };
                        // ⛔ The downbeat: what comes round, as the pattern repeats.
                        let with_downbeat = taps.downbeat.mul_add(returned, played);
                        let toned = self.lines[side + 2].tone.process(with_downbeat, &tone);
                        wet[side] = self.lines[side].finish.process(toned, &finish);
                        self.lines[side].record(into[side] + returned, &voice, freeze);
                    }
                }
                PING_PONG => {
                    let first = self.lines[0].listen(&listen, &tone, wander, share(0));
                    let second = self.lines[1].listen(&listen, &tone, wander, share(1));
                    let mono = 0.5 * (into[0] + into[1]);
                    let returned = self.ahead(1, bound_feedback(feedback * second.0), feel_ahead);
                    self.lines[0].record(mono + returned, &voice, freeze);
                    self.lines[1].record(bound_feedback(feedback * first.0), &voice, freeze);
                    let odd = rhythm::accent_gain(accents[0], true);
                    let even = rhythm::accent_gain(accents[0], false);
                    wet[0] = self.lines[0].finish.process(first.1 * odd, &finish);
                    wet[1] = self.lines[1].finish.process(second.1 * even, &finish);
                }
                _ => {
                    // ⛔ Single, Dual and Ratio: each side two lines in series.
                    let mut firsts = [(0.0, 0.0); CHANNELS];
                    let mut seconds = [(0.0, 0.0); CHANNELS];
                    for side in 0..CHANNELS {
                        firsts[side] = self.lines[side].listen(&listen, &tone, wander, share(side));
                        seconds[side] =
                            self.lines[side + 2].listen(&listen, &tone, wander, share(side + 2));
                    }
                    let (feeds, matrix) = if mode == SINGLE {
                        ([feedback; 2], [[1.0, 0.0], [0.0, 1.0]])
                    } else {
                        (feedback_pair(feedback, feedback_tilt), routing)
                    };
                    // ⛔ **The routing at BOTH stages**: each repeat passes one line of a pair,
                    // so a return crosses (or mixes) on every repeat, not every other one. ⚠
                    // Each return scaled by the feedback of the line it LEFT, so Feedback
                    // Balance turns one line's repeats down wherever they go.
                    let routed = |outs: &[(f64, f64); CHANNELS], side: usize| -> f64 {
                        matrix[side][0] * feeds[0] * outs[0].0
                            + matrix[side][1] * feeds[1] * outs[1].0
                    };
                    for (side, arriving) in into.iter().enumerate() {
                        let back = routed(&seconds, side);
                        let onward = routed(&firsts, side);
                        let returned = self.ahead(side, bound_feedback(back), feel_ahead);
                        self.lines[side].record(arriving + returned, &voice, freeze);
                        self.lines[side + 2].record(bound_feedback(onward), &voice, freeze);
                    }
                    let mut outs = [0.0_f64; CHANNELS];
                    for (side, out) in outs.iter_mut().enumerate() {
                        let odd = rhythm::accent_gain(accents[side], true);
                        let even = rhythm::accent_gain(accents[side], false);
                        *out = self.lines[side]
                            .finish
                            .process(firsts[side].1 * odd, &finish)
                            + self.lines[side + 2]
                                .finish
                                .process(seconds[side].1 * even, &finish);
                    }
                    if mode == SINGLE {
                        wet = outs;
                    } else {
                        // ⛔ Dual and Ratio: each line where its pan puts it, at its level.
                        for (line, out) in outs.iter().enumerate() {
                            let level = if line == 0 {
                                line_levels.0
                            } else {
                                line_levels.1
                            };
                            let (to_left, to_right) = pans[line];
                            wet[0] += out * flips[line] * level * to_left;
                            wet[1] += out * flips[line] * level * to_right;
                        }
                    }
                }
            }
            if mode != DUAL && mode != RATIO_MODE {
                wet[0] *= flips[0] * line_levels.0;
                wet[1] *= flips[1] * line_levels.1;
            }
            let (wide_left, wide_right) = widen(wet[0], wet[1], width);
            // ⛔⛔ **The ceiling** (SAFETY, the M13 libraries' fault, 2026-11-15): four heads read
            // the loop back at 2.8 times the Feedback, so it runs away from 36 % — a real
            // multi-head echo's character, kept — and a drum phrase came out at +6.6 dBFS. The
            // echoes go out through Wavelyne Tape's own rounded top (linear to −3 dBFS, never
            // past full scale), so no setting clips a converter
            // (`no_setting_lets_the_echoes_past_full_scale`).
            let wet = [
                crate::devices::amp::soft_clip(wide_left * gain * duck),
                crate::devices::amp::soft_clip(wide_right * gain * duck),
            ];
            output_peak = output_peak.max(wet[0].abs()).max(wet[1].abs());
            left[index] = mix.mul_add(wet[0] - dry[0], dry[0]);
            right[index] = mix.mul_add(wet[1] - dry[1], dry[1]);
        }

        let db = |value: f64| level::to_db(value.max(1e-10));
        self.readings[reading::INPUT_DB] = db(input_peak);
        self.readings[reading::OUTPUT_DB] = db(output_peak);
        // ⚠ As heard: the multiplier stretches what the memory holds.
        self.readings[reading::TIME1_MS] = heard[0] * factor / rate * 1_000.0;
        self.readings[reading::TIME2_MS] = heard[1] * factor / rate * 1_000.0;
        self.readings[reading::PATTERN_MS] =
            pattern.map_or(0.0, |taps| taps.length * factor / rate * 1_000.0);
        self.readings[reading::FROZEN] = if freeze { 1.0 } else { 0.0 };
        self.readings[reading::MULTIPLIER] = factor;
        self.readings[reading::FEEDBACK] = self.feedback.now() * 100.0;
    }
}

impl TapeEcho {
    /// ⛔ **Feel ahead of the beat**: a loop's return put `ahead` samples late, its first line
    /// shortened by as much — so every repeat lands that much early and the spacing holds.
    fn ahead(&mut self, side: usize, returned: f64, ahead: f64) -> f64 {
        if ahead > 0.0 {
            self.feel_back[side].write(returned);
            self.feel_back[side].read(ahead)
        } else {
            returned
        }
    }
}

#[cfg(test)]
mod tests;
