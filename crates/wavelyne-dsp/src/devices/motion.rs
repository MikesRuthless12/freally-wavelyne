//! ⛔⛔ **THE MODULATION SOURCE `Wavelyne Phaser` AND `Wavelyne Filter` SHARE** —
//! TASK-644 and TASK-645.
//!
//! ▶ The two references come from one family and share one modulation section:
//! a free LFO, a rhythm locked to the tempo (one LFO cycle per event of a
//! pattern), an envelope follower, a tempo-synced sample-and-hold smoothed into
//! a drift, a random step fired by a trigger, an ADSR fired by a trigger, plus
//! the multi-filter reference's sixteen-step sequencer, its MIDI sources and a
//! drawn LFO. ⛔ **One engine, read by both devices** — never a copy each.
//!
//! ⚠ **The device keeps the controls**, so each device's old LFO and envelope
//! controls stay where a saved project has them; it hands this a
//! [`MotionSettings`] per block. ⚠ What a control cannot hold — the rhythm
//! pattern, the sixteen step values, the drawn shape — comes through the
//! device's `load_state` ([`MotionState::read`]), off the audio thread.
//!
//! ⛔ The drawn shape bends its segments with [`crate::contour`]'s laws, the
//! crate's one drawn-curve model — never a second.
//!
//! ⛔ **The audio thread**: no allocation (the pattern, the steps and the drawn
//! points are fixed arrays), no panic path, every random draw from a seeded
//! [`crate::rng::Stream`].

use crate::contour::{bent, tension_curve, Bend, Point};
use crate::device::{Context, Expression, NoteMessage, TimedNote};
use crate::envelope::{Detection, Follower};

/// The most slots a rhythm pattern holds: eight bars of sixteenths.
pub(crate) const MAX_SLOTS: usize = 128;
/// The most steps the step sequencer plays.
pub(crate) const MAX_STEPS: usize = 16;
/// The most points a drawn shape has.
pub(crate) const MAX_POINTS: usize = 32;

/// ⛔ **Where the modulation comes from**, in the Mod Source selector's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// The device's own LFO, free-running at its rate — what it always had.
    Lfo,
    /// One LFO cycle per event of a tempo-locked pattern.
    Rhythm,
    /// The input's level over a threshold.
    Envelope,
    /// A new random value each grid step, smoothed up to a drifting walk.
    Random,
    /// A new random value at each trigger.
    TriggerStep,
    /// An attack-decay-sustain-release envelope, fired by a trigger.
    Adsr,
    /// Up to sixteen steps, one a grid step, gliding.
    Steps,
    /// A MIDI value through a response curve.
    Midi,
    /// A drawn LFO cycle at the LFO's rate.
    Drawn,
}

impl Source {
    /// The labels, in the selector's order.
    pub(crate) const NAMES: &'static [&'static str] = &[
        "LFO",
        "Rhythm",
        "Envelope",
        "Random",
        "Trigger Step",
        "ADSR",
        "Steps",
        "MIDI",
        "Drawn",
    ];

    /// The source at a selector's index; past the end is the LFO.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Rhythm,
            2 => Self::Envelope,
            3 => Self::Random,
            4 => Self::TriggerStep,
            5 => Self::Adsr,
            6 => Self::Steps,
            7 => Self::Midi,
            8 => Self::Drawn,
            _ => Self::Lfo,
        }
    }
}

/// The LFO's shapes, in the LFO Shape selector's order (the filter's old four).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wave {
    /// A sine.
    Sine,
    /// A triangle.
    Triangle,
    /// A ramp up.
    Ramp,
    /// A square.
    Square,
}

impl Wave {
    /// The labels, in the selector's order.
    pub(crate) const NAMES: &'static [&'static str] = &["Sine", "Triangle", "Ramp", "Square"];

    /// The shape at a selector's index; past the end is a sine.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Triangle,
            2 => Self::Ramp,
            3 => Self::Square,
            _ => Self::Sine,
        }
    }

    /// ⛔ **Its value at `turns`**, `-1 ..= 1` — the filter's own four, the
    /// arithmetic it always used.
    pub(crate) fn value(self, turns: f64) -> f64 {
        match self {
            Self::Triangle => 4.0 * (turns - (turns + 0.5).floor()).abs() - 1.0,
            Self::Ramp => 2.0f64.mul_add(turns, -1.0),
            Self::Square => {
                if turns < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::Sine => (core::f64::consts::TAU * turns).sin(),
        }
    }
}

/// What fires the trigger-driven sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TriggerFrom {
    /// The input rising over the threshold.
    Input,
    /// A MIDI note.
    Midi,
    /// Either.
    Both,
}

impl TriggerFrom {
    /// The labels, in the selector's order.
    pub(crate) const NAMES: &'static [&'static str] = &["Input", "MIDI", "Both"];

    /// The trigger at a selector's index; past the end is the input.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Midi,
            2 => Self::Both,
            _ => Self::Input,
        }
    }

    /// Whether the input fires it.
    const fn input(self) -> bool {
        matches!(self, Self::Input | Self::Both)
    }

    /// Whether MIDI fires it.
    const fn midi(self) -> bool {
        matches!(self, Self::Midi | Self::Both)
    }
}

/// Which MIDI value the MIDI source follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MidiValue {
    /// The last note's velocity.
    Velocity,
    /// The last note's pitch, middle C at the middle.
    Note,
    /// The pitch wheel.
    Bend,
    /// The mod wheel.
    ModWheel,
    /// Channel pressure.
    Pressure,
    /// The controller the CC Number names.
    Controller,
}

impl MidiValue {
    /// The labels, in the selector's order.
    pub(crate) const NAMES: &'static [&'static str] = &[
        "Velocity",
        "Note",
        "Pitch Bend",
        "Mod Wheel",
        "Pressure",
        "Controller",
    ];

    /// The value at a selector's index; past the end is velocity.
    pub(crate) const fn at(index: usize) -> Self {
        match index {
            1 => Self::Note,
            2 => Self::Bend,
            3 => Self::ModWheel,
            4 => Self::Pressure,
            5 => Self::Controller,
            _ => Self::Velocity,
        }
    }
}

/// ⛔ The note values a step of the rhythm, the random source and the steps
/// last, in quarter notes, in the Grid selector's order (`"1/4", "1/8",
/// "1/16", "1/32", "1/8T", "1/16T"` — the label set `Wavelyne Groove
/// Extract` already shows).
pub(crate) const GRID_BEATS: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 1.0 / 3.0, 1.0 / 6.0];

/// The Grid selector's labels, in [`GRID_BEATS`]'s order.
pub(crate) const GRID_NAMES: &[&str] = &["1/4", "1/8", "1/16", "1/32", "1/8T", "1/16T"];

/// ⛔ **What the device's controls say, this block.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MotionSettings {
    /// Where it comes from.
    pub(crate) source: Source,
    /// The free LFO's rate, in hertz.
    pub(crate) lfo_hz: f64,
    /// Its shape.
    pub(crate) wave: Wave,
    /// How long one step of the grid lasts, in quarter notes.
    pub(crate) grid_beats: f64,
    /// How many bars the rhythm pattern runs before it repeats.
    pub(crate) bars: usize,
    /// Shuffle (negative) or swing (positive), `-0.75 ..= 0.75` of a step.
    pub(crate) swing: f64,
    /// The threshold the follower and the input trigger work from, in decibels.
    pub(crate) threshold_db: f64,
    /// How hard the follower answers above the threshold, `0 ..= 1`: one is a
    /// gate.
    pub(crate) sensitivity: f64,
    /// The follower's and the ADSR's attack, in seconds.
    pub(crate) attack_s: f64,
    /// The ADSR's decay, in seconds.
    pub(crate) decay_s: f64,
    /// The ADSR's sustain, `0 ..= 1`.
    pub(crate) sustain: f64,
    /// The follower's and the ADSR's release, in seconds.
    pub(crate) release_s: f64,
    /// How long a random or step value takes to arrive, in seconds; zero steps.
    pub(crate) smoothing_s: f64,
    /// What fires the trigger sources.
    pub(crate) trigger: TriggerFrom,
    /// Which MIDI value the MIDI source follows.
    pub(crate) midi: MidiValue,
    /// The controller it follows, `0 ..= 127`.
    pub(crate) controller: u8,
    /// The MIDI source's response curve, `-1 ..= 1` (zero straight).
    pub(crate) curve: f64,
    /// How many of the steps play.
    pub(crate) steps: usize,
    /// How much of a step its glide takes, `0 ..= 1`.
    pub(crate) glide: f64,
    /// ⛔ Whether the follower reads the level's rise (transient) rather than
    /// the level.
    pub(crate) transient: bool,
}

impl Default for MotionSettings {
    fn default() -> Self {
        Self {
            source: Source::Lfo,
            lfo_hz: 1.0,
            wave: Wave::Sine,
            grid_beats: 0.5,
            bars: 1,
            swing: 0.0,
            threshold_db: -30.0,
            sensitivity: 0.5,
            attack_s: 0.01,
            decay_s: 0.2,
            sustain: 0.6,
            release_s: 0.2,
            smoothing_s: 0.0,
            trigger: TriggerFrom::Input,
            midi: MidiValue::Velocity,
            controller: 1,
            curve: 0.0,
            steps: 8,
            glide: 0.0,
            transient: false,
        }
    }
}

/// One step of the sequencer: where it sits and whether it rolls a new value
/// each time it plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Step {
    /// `-1 ..= 1`.
    pub(crate) value: f64,
    /// ⛔ A random step: a fresh seeded value each pass.
    #[serde(default)]
    pub(crate) random: bool,
}

/// How a drawn segment bends on its way to its point — five laws and a hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Law {
    /// Straight.
    #[default]
    Linear,
    /// Eased at both ends, fully.
    Sine,
    /// Slow then fast.
    Exponential,
    /// Eased at both ends, half as much.
    Symmetrical,
    /// Fast then slow.
    ReverseExponential,
    /// Held, then a jump.
    Step,
}

/// One drawn point: where in the cycle, how high, and how the segment to it
/// bends.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DrawnPoint {
    /// Where in the cycle, `0 ..< 1`.
    pub(crate) x: f64,
    /// How high, `-1 ..= 1`.
    pub(crate) y: f64,
    /// How the segment arriving here bends.
    #[serde(default)]
    pub(crate) law: Law,
}

/// ⛔⛔ **WHAT THE CONTROLS CANNOT HOLD** — the device's `load_state` bytes:
/// UTF-8 JSON, every field optional.
///
/// ```json
/// { "pattern": [true, false, true, true],
///   "steps": [{ "value": 0.5 }, { "value": -1.0, "random": true }],
///   "drawn": [{ "x": 0.0, "y": -1.0 }, { "x": 0.5, "y": 1.0, "law": "exponential" }] }
/// ```
///
/// ⚠ **Untrusted**: anything out of range, unsorted or too long is refused
/// whole and the device keeps what it had.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct MotionState {
    /// Which slots of the rhythm fire, from the bar's start; empty is every one.
    pub(crate) pattern: Vec<bool>,
    /// The sequencer's steps; empty is the default ramp.
    pub(crate) steps: Vec<Step>,
    /// The drawn cycle's points, by `x`; empty is a sine-like default.
    pub(crate) drawn: Vec<DrawnPoint>,
}

impl MotionState {
    /// ⛔ **The bytes, read whole, or `None`.**
    pub(crate) fn read(bytes: &[u8]) -> Option<Self> {
        let state: Self = serde_json::from_slice(bytes).ok()?;
        state.is_sound().then_some(state)
    }

    /// Whether every number keeps its bounds.
    fn is_sound(&self) -> bool {
        let finite = |v: f64, low: f64, high: f64| v.is_finite() && (low..=high).contains(&v);
        self.pattern.len() <= MAX_SLOTS
            && self.steps.len() <= MAX_STEPS
            && self.drawn.len() <= MAX_POINTS
            && self.steps.iter().all(|step| finite(step.value, -1.0, 1.0))
            && self.drawn.iter().all(|point| {
                finite(point.x, 0.0, 1.0) && point.x < 1.0 && finite(point.y, -1.0, 1.0)
            })
            && self.drawn.windows(2).all(|pair| pair[0].x < pair[1].x)
    }
}

/// ⛔ **The ADSR's stage.**
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// At rest.
    Idle,
    /// Rising.
    Attack,
    /// Falling to the sustain.
    Decay,
    /// Held.
    Sustain,
    /// Falling to rest.
    Release,
}

/// The default sequence, before a producer draws one: a rising stair.
const DEFAULT_STEPS: [f64; MAX_STEPS] = [
    -1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0, 0.75, 0.5, 0.25, 0.0, -0.25, -0.5, -0.75,
];

/// ⛔ **The modulation source**, its state, and what it was handed.
#[derive(Clone, Debug)]
pub(crate) struct Motion {
    /// The rate it runs at.
    sample_rate: f64,
    /// The free LFO's place, in turns.
    lfo_phase: f64,
    /// ⚠ The beat clock when the transport is stopped, in quarter notes.
    free_beats: f64,
    /// The playhead the last rolling block began at.
    last_ticks: Option<u64>,
    /// The beat this block began on, and the beats a sample.
    beat: f64,
    /// Quarter notes a sample.
    beat_step: f64,
    /// The meter's beats a bar.
    beats_per_bar: f64,
    /// The level follower.
    follower: Follower,
    /// A slower one, for the transient reading.
    slow: Follower,
    /// The smoothed output of the stepped sources.
    smoothed: f64,
    /// Where a stepped source is heading.
    target: f64,
    /// The last grid step a stepped source rolled on.
    last_slot: i64,
    /// Whether the input is over the threshold (the trigger's state, with
    /// hysteresis).
    over: bool,
    /// The ADSR's stage and level.
    stage: Stage,
    /// Its level.
    level: f64,
    /// How many MIDI notes are held.
    held: u32,
    /// The last note's velocity and pitch, the wheels and the controller.
    velocity: f64,
    /// The last note's pitch.
    pitch: f64,
    /// The pitch wheel, `-1 ..= 1`.
    bend: f64,
    /// The mod wheel.
    wheel: f64,
    /// Channel pressure.
    pressure: f64,
    /// The followed controller's value.
    cc: f64,
    /// ⚠ The beat a MIDI note restarted the steps on, if one did.
    restarted_at: Option<f64>,
    /// The random draws.
    stream: crate::rng::Stream,
    /// What the controls cannot hold.
    pattern: [bool; MAX_SLOTS],
    /// How many pattern slots were given; zero is every one firing.
    pattern_len: usize,
    /// The steps.
    steps: [Step; MAX_STEPS],
    /// How many steps were given; zero is [`DEFAULT_STEPS`].
    steps_len: usize,
    /// The value each random step rolled this pass.
    rolled: [f64; MAX_STEPS],
    /// The drawn cycle.
    drawn: [DrawnPoint; MAX_POINTS],
    /// How many drawn points; zero is the default.
    drawn_len: usize,
    /// What it put out last.
    last: f64,
}

impl Motion {
    /// At rest, at 48 kHz, seeded from nothing.
    pub(crate) fn new() -> Self {
        Self {
            sample_rate: 48_000.0,
            lfo_phase: 0.0,
            free_beats: 0.0,
            last_ticks: None,
            beat: 0.0,
            beat_step: 0.0,
            beats_per_bar: 4.0,
            follower: Follower::new(Detection::Peak, 0.01, 0.2, 48_000.0),
            slow: Follower::new(Detection::Peak, 0.05, 0.4, 48_000.0),
            smoothed: 0.0,
            target: 0.0,
            last_slot: -1,
            over: false,
            stage: Stage::Idle,
            level: 0.0,
            held: 0,
            velocity: 0.0,
            pitch: 60.0,
            bend: 0.0,
            wheel: 0.0,
            pressure: 0.0,
            cc: 0.0,
            restarted_at: None,
            stream: crate::rng::stream(0, "fx/motion"),
            pattern: [true; MAX_SLOTS],
            pattern_len: 0,
            steps: [Step::default(); MAX_STEPS],
            steps_len: 0,
            rolled: [0.0; MAX_STEPS],
            drawn: [DrawnPoint::default(); MAX_POINTS],
            drawn_len: 0,
            last: 0.0,
        }
    }

    /// At `sample_rate`.
    pub(crate) fn prepare(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate.max(1.0);
        self.follower = Follower::new(Detection::Peak, 0.01, 0.2, self.sample_rate);
        self.slow = Follower::new(Detection::Peak, 0.05, 0.4, self.sample_rate);
        self.reset();
    }

    /// ⛔ Back to rest. ⚠ The MIDI it last heard and what the controls cannot
    /// hold are kept: a reset empties buffers, it does not move a wheel.
    pub(crate) fn reset(&mut self) {
        self.lfo_phase = 0.0;
        self.free_beats = 0.0;
        self.last_ticks = None;
        self.follower.reset();
        self.slow.reset();
        self.smoothed = 0.0;
        self.target = 0.0;
        self.last_slot = -1;
        self.over = false;
        self.stage = Stage::Idle;
        self.level = 0.0;
        self.held = 0;
        self.restarted_at = None;
        self.last = 0.0;
    }

    /// ⛔ **The random draws started again from `seed`**, in `domain` — the
    /// device's own, so re-rolling it moves nothing else.
    pub(crate) fn reseed(&mut self, seed: u64, domain: &str) {
        self.stream = crate::rng::stream(seed, domain);
        self.rolled = [0.0; MAX_STEPS];
    }

    /// ⛔ **What the controls cannot hold, taken.** Off the audio thread.
    pub(crate) fn take(&mut self, state: &MotionState) {
        self.pattern = [false; MAX_SLOTS];
        for (slot, fires) in self.pattern.iter_mut().zip(&state.pattern) {
            *slot = *fires;
        }
        self.pattern_len = state.pattern.len();
        if self.pattern_len == 0 {
            self.pattern = [true; MAX_SLOTS];
        }
        for (slot, step) in self.steps.iter_mut().zip(&state.steps) {
            *slot = *step;
        }
        self.steps_len = state.steps.len();
        for (slot, point) in self.drawn.iter_mut().zip(&state.drawn) {
            *slot = *point;
        }
        self.drawn_len = state.drawn.len();
    }

    /// What it put out last, for a face's indicator.
    pub(crate) const fn value(&self) -> f64 {
        self.last
    }

    /// The level the follower reads, for a face's input ring.
    pub(crate) fn input_level(&self) -> f64 {
        self.follower.value()
    }

    /// ⛔ **Ready for a block**: where the beat is, and how fast it moves.
    pub(crate) fn begin(&mut self, settings: &MotionSettings, context: &Context) {
        let tempo = if context.tempo_bpm.is_finite() && context.tempo_bpm > 0.0 {
            context.tempo_bpm
        } else {
            120.0
        };
        self.beat_step = tempo / 60.0 / self.sample_rate;
        self.beats_per_bar = if context.time_sig.1 == 0 {
            4.0
        } else {
            f64::from(context.time_sig.0.max(1)) * 4.0 / f64::from(context.time_sig.1)
        };
        // ⛔ Locked to the playhead while the transport rolls and the playhead
        // moves, so a pattern lands on the bar; its own clock while it is
        // stopped — or held, as a render that never moves it holds it.
        let moved =
            context.rolling && context.ppq > 0 && self.last_ticks != Some(context.playhead_ticks);
        self.beat = if moved {
            #[allow(clippy::cast_precision_loss)]
            let beats = context.playhead_ticks as f64 / f64::from(context.ppq);
            beats
        } else {
            self.free_beats
        };
        self.last_ticks = context.rolling.then_some(context.playhead_ticks);
        self.follower.set_times(
            settings.attack_s.max(1e-4),
            settings.release_s.max(1e-4),
            self.sample_rate,
        );
    }

    /// ⛔ **One MIDI event, heard**: a note fires the triggers and restarts the
    /// steps; a wheel, the pressure or the followed controller moves the MIDI
    /// source.
    fn hear(&mut self, settings: &MotionSettings, message: NoteMessage) {
        match message {
            NoteMessage::On { note, velocity, .. } => {
                self.held = self.held.saturating_add(1);
                self.velocity = f64::from(velocity).clamp(0.0, 1.0);
                self.pitch = f64::from(note);
                if settings.trigger.midi() {
                    self.fire(settings);
                }
                self.restarted_at = Some(self.beat);
            }
            NoteMessage::Off { .. } => {
                self.held = self.held.saturating_sub(1);
                if settings.trigger.midi() && self.held == 0 && self.stage != Stage::Idle {
                    self.stage = Stage::Release;
                }
            }
            NoteMessage::AllOff => {
                self.held = 0;
                if self.stage != Stage::Idle {
                    self.stage = Stage::Release;
                }
            }
            NoteMessage::Channel(expression) => match expression {
                Expression::Bend { position, .. } if position.is_finite() => {
                    self.bend = f64::from(position).clamp(-1.0, 1.0);
                }
                Expression::Modulation { amount } if amount.is_finite() => {
                    self.wheel = f64::from(amount).clamp(0.0, 1.0);
                }
                Expression::Pressure { amount } if amount.is_finite() => {
                    self.pressure = f64::from(amount).clamp(0.0, 1.0);
                }
                Expression::Controller { controller, value }
                    if controller == settings.controller =>
                {
                    self.cc = f64::from(value) / 127.0;
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// ⛔ **A trigger**: a new random step, and the ADSR from its start.
    fn fire(&mut self, settings: &MotionSettings) {
        if settings.source == Source::TriggerStep {
            self.target = self.stream.bipolar();
            if settings.smoothing_s <= 0.0 {
                self.smoothed = self.target;
            }
        }
        self.stage = Stage::Attack;
    }

    /// ⛔⛔ **One sample of modulation** — `detector` is what the follower and
    /// the input trigger hear (the input, or a key), `notes` the block's MIDI
    /// and `frame` this sample's place in it; `next_note` is where the walk
    /// through `notes` has got to.
    ///
    /// Answers `-1 ..= 1` for a bipolar source and `0 ..= 1` for the rest.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn next(
        &mut self,
        settings: &MotionSettings,
        detector: f64,
        notes: &[TimedNote],
        frame: usize,
        next_note: &mut usize,
    ) -> f64 {
        while *next_note < notes.len() && notes[*next_note].frame as usize <= frame {
            let message = notes[*next_note].message;
            self.hear(settings, message);
            *next_note += 1;
        }
        let detector = if detector.is_finite() { detector } else { 0.0 };
        let level = self.follower.process(detector);
        let slow = self.slow.process(detector);
        let level_db = crate::level::to_db(level.max(1e-9));
        // ⛔ The input trigger, with 6 dB of hysteresis so a level hovering at
        // the threshold fires once, not every sample.
        if settings.trigger.input() {
            if !self.over && level_db > settings.threshold_db {
                self.over = true;
                self.fire(settings);
            } else if self.over && level_db < settings.threshold_db - 6.0 {
                self.over = false;
                if self.stage != Stage::Idle && self.held == 0 {
                    self.stage = Stage::Release;
                }
            }
        }

        let beat = self.beat;
        let value = match settings.source {
            Source::Lfo => {
                self.lfo_phase = (self.lfo_phase + settings.lfo_hz / self.sample_rate).fract();
                settings.wave.value(self.lfo_phase)
            }
            Source::Drawn => {
                self.lfo_phase = (self.lfo_phase + settings.lfo_hz / self.sample_rate).fract();
                // ⛔ The Smoothing takes a drawn shape from stepped to smooth,
                // as it does a stepped source.
                self.target = self.drawn_at(self.lfo_phase);
                self.smooth(settings)
            }
            Source::Rhythm => {
                let (slot, within) = self.slot_at(settings, beat);
                if self.fires(settings, slot) {
                    settings.wave.value(within)
                } else {
                    0.0
                }
            }
            Source::Random => {
                let (slot, _) = self.slot_at(settings, beat);
                if slot != self.last_slot {
                    self.last_slot = slot;
                    self.target = self.stream.bipolar();
                }
                self.smooth(settings)
            }
            Source::TriggerStep => self.smooth(settings),
            Source::Envelope => {
                let reading = if settings.transient {
                    (level - slow).max(0.0) * 4.0
                } else {
                    level
                };
                let over = crate::level::to_db(reading.max(1e-9)) - settings.threshold_db;
                let range = 48.0 * 0.98f64.mul_add(-settings.sensitivity.clamp(0.0, 1.0), 1.0);
                (over / range).clamp(0.0, 1.0)
            }
            Source::Adsr => self.adsr(settings),
            Source::Steps => self.step_value(settings, beat),
            Source::Midi => {
                let raw = match settings.midi {
                    MidiValue::Velocity => self.velocity,
                    MidiValue::Note => (self.pitch / 127.0).clamp(0.0, 1.0),
                    MidiValue::Bend => 0.5f64.mul_add(self.bend, 0.5),
                    MidiValue::ModWheel => self.wheel,
                    MidiValue::Pressure => self.pressure,
                    MidiValue::Controller => self.cc,
                };
                curve(raw, settings.curve)
            }
        };
        self.beat += self.beat_step;
        self.free_beats = self.beat;
        let value = if value.is_finite() { value } else { 0.0 };
        self.last = value;
        value
    }

    /// The grid step `beat` falls in, and how far through it, with the swing
    /// moving every second step's start.
    fn slot_at(&self, settings: &MotionSettings, beat: f64) -> (i64, f64) {
        let length = settings.grid_beats.max(1.0 / 64.0);
        let pair = 2.0 * length;
        let into_pair = beat.rem_euclid(pair);
        #[allow(clippy::cast_possible_truncation)]
        let pairs = (beat / pair).floor() as i64;
        let swing = settings.swing.clamp(-0.75, 0.75);
        let first = length * (1.0 + swing);
        if into_pair < first {
            (pairs * 2, into_pair / first)
        } else {
            (
                pairs * 2 + 1,
                (into_pair - first) / (pair - first).max(1e-9),
            )
        }
    }

    /// ⛔ Whether the rhythm pattern fires `slot`. ⚠ The pattern repeats every
    /// `bars` bars; a slot past what was drawn repeats the drawing.
    fn fires(&self, settings: &MotionSettings, slot: i64) -> bool {
        if self.pattern_len == 0 {
            return true;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let per_bar = (self.beats_per_bar / settings.grid_beats.max(1.0 / 64.0)).round() as usize;
        let span = (per_bar.max(1) * settings.bars.max(1)).min(MAX_SLOTS);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = slot.rem_euclid(span.max(1) as i64) as usize;
        self.pattern[index % self.pattern_len.max(1)]
    }

    /// The stepped sources' output, smoothed toward their target.
    fn smooth(&mut self, settings: &MotionSettings) -> f64 {
        if settings.smoothing_s <= 0.0 {
            self.smoothed = self.target;
        } else {
            let coefficient =
                crate::filter::time_coefficient(settings.smoothing_s, self.sample_rate);
            self.smoothed = coefficient.mul_add(self.smoothed - self.target, self.target);
        }
        self.smoothed
    }

    /// ⛔ The ADSR, one sample on.
    fn adsr(&mut self, settings: &MotionSettings) -> f64 {
        let rate = |seconds: f64| 1.0 / (seconds.max(1e-4) * self.sample_rate);
        match self.stage {
            Stage::Idle => self.level = 0.0,
            Stage::Attack => {
                self.level += rate(settings.attack_s);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let sustain = settings.sustain.clamp(0.0, 1.0);
                self.level -= rate(settings.decay_s) * (1.0 - sustain).max(1e-6);
                if self.level <= sustain {
                    self.level = sustain;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level = settings.sustain.clamp(0.0, 1.0),
            Stage::Release => {
                self.level -= rate(settings.release_s);
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }

    /// ⛔ The step sequencer at `beat`: one step a grid step, gliding into each
    /// over the Glide's share of it; a MIDI note starts it from step one.
    fn step_value(&mut self, settings: &MotionSettings, beat: f64) -> f64 {
        let count = settings.steps.clamp(1, MAX_STEPS);
        let from = self.restarted_at.map_or(beat, |start| beat - start);
        let length = settings.grid_beats.max(1.0 / 64.0);
        #[allow(clippy::cast_possible_truncation)]
        let slot = (from / length).floor() as i64;
        let within = (from / length).fract();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let index = slot.rem_euclid(count as i64) as usize;
        let previous = (index + count - 1) % count;
        if slot != self.last_slot {
            self.last_slot = slot;
            if self.step_at(index).random {
                self.rolled[index] = self.stream.bipolar();
            }
        }
        let now = self.step_level(index);
        let before = self.step_level(previous);
        let glide = settings.glide.clamp(0.0, 1.0);
        if glide > 0.0 && within < glide {
            let ease = within / glide;
            (now - before).mul_add(ease, before)
        } else {
            now
        }
    }

    /// The step at `index`: drawn, or the default stair.
    fn step_at(&self, index: usize) -> Step {
        if self.steps_len == 0 {
            Step {
                value: DEFAULT_STEPS[index % MAX_STEPS],
                random: false,
            }
        } else {
            self.steps[index % self.steps_len.max(1)]
        }
    }

    /// The level the step at `index` plays at.
    fn step_level(&self, index: usize) -> f64 {
        let step = self.step_at(index);
        if step.random {
            self.rolled[index % MAX_STEPS]
        } else {
            step.value
        }
    }

    /// ⛔ **The drawn cycle at `turns`**, its segments bent by the crate's one
    /// curve model ([`crate::contour::bent`]). ⚠ The cycle wraps: the last
    /// point runs into the first.
    fn drawn_at(&self, turns: f64) -> f64 {
        if self.drawn_len == 0 {
            // ⚠ Undrawn: a sine, so the source is never silent by accident.
            return (core::f64::consts::TAU * turns).sin();
        }
        let points = &self.drawn[..self.drawn_len];
        if points.len() == 1 {
            return points[0].y;
        }
        // The segment `turns` falls in: from the last point at or before it.
        let mut index = points.len() - 1;
        for (at, point) in points.iter().enumerate() {
            if point.x <= turns {
                index = at;
            }
        }
        let start = points[index];
        let (end, length) = if index + 1 < points.len() {
            (points[index + 1], points[index + 1].x - start.x)
        } else {
            (points[0], 1.0 - start.x + points[0].x)
        };
        let travelled = if turns >= start.x {
            turns - start.x
        } else {
            turns + 1.0 - start.x
        };
        let x = if length > 0.0 {
            (travelled / length).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (bend, tension) = match end.law {
            Law::Linear => (Bend::Tension, 0.0_f32),
            Law::Sine => (Bend::SCurve, 1.0),
            Law::Symmetrical => (Bend::SCurve, 0.0),
            Law::Exponential => (Bend::Tension, 0.6),
            Law::ReverseExponential => (Bend::Tension, -0.6),
            Law::Step => (Bend::Step, 0.0),
        };
        let point = Point {
            time: 0.0,
            level: 0.0,
            tension,
            bend,
        };
        #[allow(clippy::cast_possible_truncation)]
        let along = f64::from(bent(&point, tension_curve(tension), x as f32));
        (end.y - start.y).mul_add(along, start.y)
    }
}

/// ⛔ **A MIDI value through the response curve**: straight at zero, bowed
/// toward the top (positive) or the bottom (negative).
fn curve(value: f64, bow: f64) -> f64 {
    let value = value.clamp(0.0, 1.0);
    let bow = bow.clamp(-1.0, 1.0);
    if bow.abs() < 1e-9 {
        value
    } else {
        // `x^(4^-bow)`: a bow of +1 is `x^0.25` (quick to rise), −1 is `x^4`.
        value.powf(4f64.powf(-bow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn run(motion: &mut Motion, settings: &MotionSettings, frames: usize, input: f64) -> Vec<f64> {
        let context = Context {
            rolling: true,
            ..Context::default()
        };
        motion.begin(settings, &context);
        let mut at = 0;
        (0..frames)
            .map(|frame| motion.next(settings, input, &[], frame, &mut at))
            .collect()
    }

    #[test]
    fn the_rhythm_fires_one_cycle_per_event_and_rests_between() {
        // ⛔ One LFO cycle per event of the grid's length, on the beat; a slot
        // the pattern leaves out rests at zero.
        let mut motion = Motion::new();
        motion.prepare(RATE);
        motion.take(&MotionState {
            pattern: vec![true, false],
            ..MotionState::default()
        });
        let settings = MotionSettings {
            source: Source::Rhythm,
            grid_beats: 1.0,
            wave: Wave::Ramp,
            ..MotionSettings::default()
        };
        // 120 BPM: a beat is 24 000 samples.
        let out = run(&mut motion, &settings, 48_000, 0.0);
        assert!((out[0] + 1.0).abs() < 1e-3, "the event began at {}", out[0]);
        assert!(
            (out[23_999] - 1.0).abs() < 1e-3,
            "it ended at {}",
            out[23_999]
        );
        assert!(out[24_000..].iter().all(|v| *v == 0.0), "the rest moved");
    }

    #[test]
    fn swing_moves_every_second_step() {
        let motion = Motion::new();
        let straight = MotionSettings {
            grid_beats: 0.5,
            ..MotionSettings::default()
        };
        let swung = MotionSettings {
            swing: 0.5,
            ..straight
        };
        assert_eq!(motion.slot_at(&straight, 0.5).0, 1);
        // ⚠ Swung, the second step starts three quarters of a beat in.
        assert_eq!(motion.slot_at(&swung, 0.6).0, 0);
        assert_eq!(motion.slot_at(&swung, 0.8).0, 1);
    }

    #[test]
    fn the_random_source_reprints_from_its_seed_and_holds_each_step() {
        let settings = MotionSettings {
            source: Source::Random,
            grid_beats: 0.25,
            ..MotionSettings::default()
        };
        let take = |seed: u64| {
            let mut motion = Motion::new();
            motion.prepare(RATE);
            motion.reseed(seed, "test/motion");
            run(&mut motion, &settings, 48_000, 0.0)
        };
        let first = take(3);
        assert_eq!(first, take(3));
        assert_ne!(first, take(4));
        // A sixteenth at 120 BPM is 6 000 samples, held flat. ⚠ Read either side
        // of the boundary, which the beat clock's sums land on within a sample.
        assert!(first[..5_990].windows(2).all(|pair| pair[0] == pair[1]));
        assert_ne!(first[5_990], first[6_010]);
    }

    #[test]
    fn the_adsr_rises_holds_and_releases() {
        let mut motion = Motion::new();
        motion.prepare(RATE);
        let settings = MotionSettings {
            source: Source::Adsr,
            trigger: TriggerFrom::Midi,
            attack_s: 0.01,
            decay_s: 0.01,
            sustain: 0.5,
            release_s: 0.01,
            ..MotionSettings::default()
        };
        let notes = [
            TimedNote {
                frame: 0,
                message: NoteMessage::On {
                    note: 60,
                    velocity: 1.0,
                    place: crate::device::Place::CENTRE,
                },
            },
            TimedNote {
                frame: 4_800,
                message: NoteMessage::Off {
                    note: 60,
                    velocity: 0.5,
                },
            },
        ];
        motion.begin(&settings, &Context::default());
        let mut at = 0;
        let out: Vec<f64> = (0..9_600)
            .map(|frame| motion.next(&settings, 0.0, &notes, frame, &mut at))
            .collect();
        let peak = out[..960].iter().copied().fold(0.0_f64, f64::max);
        assert!(peak > 0.99, "it never reached the top: {peak}");
        assert!(
            (out[4_000] - 0.5).abs() < 1e-6,
            "it did not hold the sustain"
        );
        assert!(out[9_599] < 1e-9, "it did not release");
    }

    #[test]
    fn the_follower_opens_over_its_threshold_and_not_under() {
        let settings = MotionSettings {
            source: Source::Envelope,
            threshold_db: -20.0,
            ..MotionSettings::default()
        };
        let mut motion = Motion::new();
        motion.prepare(RATE);
        let quiet = run(&mut motion, &settings, 4_800, 0.05);
        assert!(quiet.iter().all(|v| *v == 0.0), "it opened at −26 dB");
        let loud = run(&mut motion, &settings, 4_800, 0.5);
        assert!(
            loud[4_799] > 0.1,
            "it stayed shut at −6 dB: {}",
            loud[4_799]
        );
    }

    #[test]
    fn the_drawn_shape_passes_through_its_points_with_their_laws() {
        let mut motion = Motion::new();
        motion.take(&MotionState {
            drawn: vec![
                DrawnPoint {
                    x: 0.0,
                    y: -1.0,
                    law: Law::Linear,
                },
                DrawnPoint {
                    x: 0.5,
                    y: 1.0,
                    law: Law::Linear,
                },
            ],
            ..MotionState::default()
        });
        assert!((motion.drawn_at(0.0) + 1.0).abs() < 1e-9);
        assert!((motion.drawn_at(0.25)).abs() < 1e-6);
        assert!((motion.drawn_at(0.5) - 1.0).abs() < 1e-9);
        assert!(
            (motion.drawn_at(0.75)).abs() < 1e-6,
            "{}",
            motion.drawn_at(0.75)
        );
        // An exponential arrival is slow, then fast.
        motion.drawn[1].law = Law::Exponential;
        assert!(motion.drawn_at(0.25) < -0.2, "{}", motion.drawn_at(0.25));
    }

    #[test]
    fn the_steps_play_in_order_and_glide() {
        let mut motion = Motion::new();
        motion.prepare(RATE);
        motion.take(&MotionState {
            steps: vec![
                Step {
                    value: -1.0,
                    random: false,
                },
                Step {
                    value: 1.0,
                    random: false,
                },
            ],
            ..MotionState::default()
        });
        let settings = MotionSettings {
            source: Source::Steps,
            steps: 2,
            grid_beats: 0.5,
            glide: 0.5,
            ..MotionSettings::default()
        };
        let out = run(&mut motion, &settings, 24_000, 0.0);
        // An eighth is 12 000 samples; the glide takes the first 6 000 of each.
        assert!((out[11_000] + 1.0).abs() < 1e-9);
        assert!(
            out[15_000] > -0.5 && out[15_000] < 0.5,
            "mid-glide: {}",
            out[15_000]
        );
        assert!((out[20_000] - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_state_out_of_bounds_is_refused_whole() {
        assert!(MotionState::read(br#"{"steps":[{"value":2.0}]}"#).is_none());
        assert!(MotionState::read(br#"{"drawn":[{"x":0.5,"y":0},{"x":0.2,"y":0}]}"#).is_none());
        assert!(MotionState::read(b"not json").is_none());
        let read = MotionState::read(br#"{"pattern":[true,false]}"#).expect("sound");
        assert_eq!(read.pattern, vec![true, false]);
    }

    #[test]
    fn the_midi_curve_bows_and_stays_in_range() {
        assert!((curve(0.5, 0.0) - 0.5).abs() < 1e-12);
        assert!(curve(0.5, 1.0) > 0.8);
        assert!(curve(0.5, -1.0) < 0.1);
        assert!((curve(1.0, 1.0) - 1.0).abs() < 1e-12);
    }
}
