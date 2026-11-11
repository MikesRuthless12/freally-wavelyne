//! ⛔⛔ **`Wavelyne Groove Kit` — twelve synthesized lanes, and its own patterns in a feel**
//! (TASK-446; Freally Feel's plan, its FR-008 and FR-010).
//!
//! ▶ The kit a feel is heard on. Every lane is made here from oscillators and seeded noise — no
//! sample, no recording: a kick's sine falling in pitch, a snare's body and its wires, a clap's
//! three bursts, a rim's knock, metallic hats and cymbals from six detuned squares, three toms
//! and a cowbell. It plays **General MIDI drum notes** (`feel::lane_of`), and a closed hat
//! chokes an open one.
//!
//! ## ⛔ Its own patterns, early with no latency
//!
//! **Pattern** plays one of seven written bars with the transport, through **Feel A**, **Feel
//! B**, **Blend** and **Depth**. ⚠ The pattern is the kit's own, so it knows every note ahead
//! and plays a feel's early notes early — at no latency and with no read-ahead at all. Notes
//! played into the kit sound where they arrive; put `Wavelyne Groove` before it to move them.

use crate::device::{Block, DeviceSpec, NoteMessage, StockDevice};
use crate::devices::{Params, Smoothed};
use crate::rng::{self, Stream};
use wavelyne_studio::lowend::Svf;

use super::feel::{self, Feel, Settings, LANE_COUNT};

/// `Wavelyne Groove Kit`'s control indices.
pub(crate) mod controls {
    /// Off, or one of the seven patterns.
    pub(crate) const PATTERN: usize = 0;
    /// Feel A.
    pub(crate) const FEEL_A: usize = 1;
    /// Feel B.
    pub(crate) const FEEL_B: usize = 2;
    /// A to B, in percent.
    pub(crate) const BLEND: usize = 3;
    /// The whole, in percent.
    pub(crate) const DEPTH: usize = 4;
    /// The kit's level, in decibels.
    pub(crate) const LEVEL: usize = 5;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = LEVEL + 1;
}

/// ⛔ **One lane's sound** — every number a choice made here.
#[derive(Clone, Copy, Debug)]
struct Sound {
    /// The body's pitch at the strike and where it falls to, in hertz, and how fast (s).
    tone: (f64, f64, f64),
    /// The body's level and its decay, in seconds.
    tone_level: f64,
    /// See `tone_level`.
    tone_decay: f64,
    /// The noise's filter: centre (Hz) and Q, a band-pass.
    noise_filter: (f64, f64),
    /// The noise's level and decay.
    noise_level: f64,
    /// See `noise_level`.
    noise_decay: f64,
    /// The metal's scale (1.0 the hat's) and level, and its decay.
    metal: (f64, f64),
    /// See `metal`.
    metal_decay: f64,
    /// Whether the noise comes in three claps.
    clap: bool,
    /// Where it sits, `-1.0 ..= 1.0`.
    pan: f64,
}

/// The six squares' ratios a hat and a cymbal are made of — inharmonic on purpose.
const METAL: [f64; 6] = [1.0, 1.483, 1.932, 2.546, 2.630, 3.897];
/// The lowest of them, for a scale of one, in hertz.
const METAL_HZ: f64 = 205.0;
/// ⚠ The perc lane — a cowbell, two of the squares through a 600 Hz high-pass, not six.
const COWBELL: usize = LANE_COUNT - 1;
/// The closed hat, which chokes [`OPEN_HAT`].
const CLOSED_HAT: usize = 4;
/// The open hat.
const OPEN_HAT: usize = 5;

/// ⛔ The twelve, in `feel::LANES`' order.
const SOUNDS: [Sound; LANE_COUNT] = [
    // kick
    Sound {
        tone: (150.0, 48.0, 0.025),
        tone_level: 1.0,
        tone_decay: 0.32,
        noise_filter: (3_500.0, 0.7),
        noise_level: 0.25,
        noise_decay: 0.004,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: false,
        pan: 0.0,
    },
    // snare
    Sound {
        tone: (230.0, 185.0, 0.02),
        tone_level: 0.5,
        tone_decay: 0.09,
        noise_filter: (2_600.0, 0.8),
        noise_level: 0.8,
        noise_decay: 0.16,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: false,
        pan: 0.0,
    },
    // clap
    Sound {
        tone: (0.0, 0.0, 1.0),
        tone_level: 0.0,
        tone_decay: 0.0,
        noise_filter: (1_600.0, 1.2),
        noise_level: 1.0,
        noise_decay: 0.13,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: true,
        pan: 0.05,
    },
    // rim
    Sound {
        tone: (1_700.0, 1_650.0, 0.01),
        tone_level: 0.6,
        tone_decay: 0.02,
        noise_filter: (4_000.0, 1.0),
        noise_level: 0.3,
        noise_decay: 0.01,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: false,
        pan: -0.1,
    },
    // hat_closed
    Sound {
        tone: (0.0, 0.0, 1.0),
        tone_level: 0.0,
        tone_decay: 0.0,
        noise_filter: (9_000.0, 0.8),
        noise_level: 0.25,
        noise_decay: 0.035,
        metal: (1.0, 0.45),
        metal_decay: 0.045,
        clap: false,
        pan: 0.3,
    },
    // hat_open
    Sound {
        tone: (0.0, 0.0, 1.0),
        tone_level: 0.0,
        tone_decay: 0.0,
        noise_filter: (9_000.0, 0.8),
        noise_level: 0.25,
        noise_decay: 0.3,
        metal: (1.0, 0.45),
        metal_decay: 0.38,
        clap: false,
        pan: 0.3,
    },
    // ride
    Sound {
        tone: (3_150.0, 3_150.0, 1.0),
        tone_level: 0.12,
        tone_decay: 0.6,
        noise_filter: (6_500.0, 0.7),
        noise_level: 0.12,
        noise_decay: 0.9,
        metal: (0.82, 0.32),
        metal_decay: 1.3,
        clap: false,
        pan: -0.35,
    },
    // crash
    Sound {
        tone: (0.0, 0.0, 1.0),
        tone_level: 0.0,
        tone_decay: 0.0,
        noise_filter: (5_000.0, 0.5),
        noise_level: 0.5,
        noise_decay: 1.4,
        metal: (1.12, 0.3),
        metal_decay: 1.1,
        clap: false,
        pan: 0.4,
    },
    // tom_lo
    Sound {
        tone: (120.0, 84.0, 0.04),
        tone_level: 0.9,
        tone_decay: 0.32,
        noise_filter: (1_200.0, 0.8),
        noise_level: 0.1,
        noise_decay: 0.02,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: false,
        pan: -0.3,
    },
    // tom_mid
    Sound {
        tone: (165.0, 118.0, 0.035),
        tone_level: 0.85,
        tone_decay: 0.27,
        noise_filter: (1_500.0, 0.8),
        noise_level: 0.1,
        noise_decay: 0.02,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: false,
        pan: 0.0,
    },
    // tom_hi
    Sound {
        tone: (220.0, 162.0, 0.03),
        tone_level: 0.8,
        tone_decay: 0.23,
        noise_filter: (1_800.0, 0.8),
        noise_level: 0.1,
        noise_decay: 0.02,
        metal: (1.0, 0.0),
        metal_decay: 0.0,
        clap: false,
        pan: 0.3,
    },
    // perc — a cowbell: two squares through a band-pass
    Sound {
        tone: (0.0, 0.0, 1.0),
        tone_level: 0.0,
        tone_decay: 0.0,
        noise_filter: (900.0, 2.0),
        noise_level: 0.0,
        noise_decay: 0.0,
        metal: (2.63, 0.6),
        metal_decay: 0.12,
        clap: false,
        pan: -0.2,
    },
];

/// ⛔ One lane's voice: strike it and it rings out. ⚠ One per lane, like a drum machine: a
/// strike restarts it.
#[derive(Clone, Debug)]
struct Voice {
    /// Samples since the strike; `None` when silent.
    age: Option<u64>,
    /// How hard it was struck, `0.0 ..= 1.0`.
    velocity: f64,
    /// The body's phase, in turns.
    phase: f64,
    /// The six squares' phases.
    metal_phase: [f64; 6],
    /// The noise's filter.
    noise_filter: Svf,
    /// The metal's high-pass.
    metal_filter: Svf,
    /// How many of the six squares its metal sounds.
    squares: usize,
    /// ⛔ Its pan's equal-power pair, `(cos, sin)` of its angle — worked out once, not per
    /// sample.
    pan: (f64, f64),
    /// Its own noise.
    noise: Stream,
}

impl Voice {
    /// Silent, with its noise from its lane's own stream.
    fn new(lane: usize, rate: f64) -> Self {
        let sound = SOUNDS[lane];
        let cowbell = lane == COWBELL;
        let angle = (sound.pan + 1.0) * core::f64::consts::FRAC_PI_4;
        Self {
            age: None,
            velocity: 0.0,
            phase: 0.0,
            metal_phase: [0.0; 6],
            noise_filter: Svf::new(sound.noise_filter.0, sound.noise_filter.1, rate),
            metal_filter: Svf::new(if cowbell { 600.0 } else { 6_500.0 }, 0.7, rate),
            squares: if cowbell { 2 } else { METAL.len() },
            pan: (angle.cos(), angle.sin()),
            noise: rng::stream(lane as u64, "groove/kit"),
        }
    }

    /// Struck at `velocity`.
    fn strike(&mut self, velocity: f64) {
        self.age = Some(0);
        self.velocity = velocity.clamp(0.0, 1.0);
        self.phase = 0.0;
    }

    /// ⛔ **One sample**, or silence.
    fn tick(&mut self, sound: &Sound, rate: f64) -> f64 {
        let Some(age) = self.age else {
            return 0.0;
        };
        #[allow(clippy::cast_precision_loss)]
        let t = age as f64 / rate;
        let mut out = 0.0;
        if sound.tone_level > 0.0 {
            let (from, to, tau) = sound.tone;
            let hz = (from - to).mul_add((-t / tau).exp(), to);
            self.phase = (self.phase + hz / rate).fract();
            out += sound.tone_level
                * (core::f64::consts::TAU * self.phase).sin()
                * (-t / sound.tone_decay).exp();
        }
        if sound.noise_level > 0.0 {
            let white = self.noise.bipolar();
            let shaped = self.noise_filter.tick(white).band * self.noise_filter.k();
            let envelope = if sound.clap {
                // ⚠ Three quick bursts, then the tail.
                let burst = |start: f64| {
                    if t >= start {
                        (-(t - start) / 0.006).exp()
                    } else {
                        0.0
                    }
                };
                (burst(0.0) + burst(0.011) + burst(0.022))
                    .max((-(t - 0.022).max(0.0) / sound.noise_decay).exp() * 0.6)
            } else {
                (-t / sound.noise_decay).exp()
            };
            out += sound.noise_level * shaped * envelope * 2.0;
        }
        let (scale, level) = sound.metal;
        if level > 0.0 {
            let mut sum = 0.0;
            let squares = self.squares;
            for (phase, ratio) in self.metal_phase.iter_mut().zip(METAL).take(squares) {
                *phase = (*phase + METAL_HZ * scale * ratio / rate).fract();
                sum += if *phase < 0.5 { 1.0 } else { -1.0 };
            }
            #[allow(clippy::cast_precision_loss)]
            let shaped = self.metal_filter.tick(sum / squares as f64).high;
            out += level * shaped * (-t / sound.metal_decay).exp();
        }
        let longest = sound
            .tone_decay
            .max(sound.noise_decay)
            .max(sound.metal_decay);
        // ⚠ Seven time constants on (−60 dB), the voice falls silent and costs nothing.
        self.age = if t > longest * 7.0 + 0.03 {
            None
        } else {
            Some(age + 1)
        };
        out * self.velocity
    }
}

/// One written bar: its steps, and each strike as `(step, lane, velocity)`.
type Pattern = (usize, &'static [(u8, u8, f32)]);

/// ⛔ **The seven patterns** — one bar each: `(step, lane, velocity)`, sixteen steps a bar
/// (twelve for Shuffle). ⚠ Written here, for the kit; no pattern is anybody else's.
const PATTERNS: [Pattern; 7] = [
    // Backbeat
    (
        16,
        &[
            (0, 0, 1.0),
            (8, 0, 0.9),
            (10, 0, 0.7),
            (4, 1, 0.95),
            (12, 1, 1.0),
            (0, 4, 0.8),
            (2, 4, 0.55),
            (4, 4, 0.8),
            (6, 4, 0.55),
            (8, 4, 0.8),
            (10, 4, 0.55),
            (12, 4, 0.8),
            (14, 4, 0.55),
        ],
    ),
    // Half-Time
    (
        16,
        &[
            (0, 0, 1.0),
            (14, 0, 0.6),
            (8, 1, 1.0),
            (0, 4, 0.8),
            (2, 4, 0.5),
            (4, 4, 0.75),
            (6, 4, 0.5),
            (8, 4, 0.8),
            (10, 4, 0.5),
            (12, 4, 0.75),
            (14, 4, 0.5),
            (0, 7, 0.7),
        ],
    ),
    // Four on the Floor
    (
        16,
        &[
            (0, 0, 1.0),
            (4, 0, 1.0),
            (8, 0, 1.0),
            (12, 0, 1.0),
            (4, 2, 0.85),
            (12, 2, 0.9),
            (2, 5, 0.75),
            (6, 5, 0.75),
            (10, 5, 0.75),
            (14, 5, 0.75),
            (1, 4, 0.4),
            (3, 4, 0.45),
            (5, 4, 0.4),
            (7, 4, 0.45),
            (9, 4, 0.4),
            (11, 4, 0.45),
            (13, 4, 0.4),
            (15, 4, 0.45),
        ],
    ),
    // Boom Bap
    (
        16,
        &[
            (0, 0, 1.0),
            (7, 0, 0.75),
            (10, 0, 0.9),
            (4, 1, 1.0),
            (12, 1, 1.0),
            (15, 1, 0.35),
            (0, 4, 0.75),
            (2, 4, 0.6),
            (4, 4, 0.75),
            (6, 4, 0.6),
            (8, 4, 0.75),
            (10, 4, 0.6),
            (12, 4, 0.75),
            (14, 4, 0.6),
        ],
    ),
    // Shuffle (twelve steps: eighth-note triplets)
    (
        12,
        &[
            (0, 0, 1.0),
            (6, 0, 0.85),
            (3, 1, 0.95),
            (9, 1, 1.0),
            (0, 6, 0.8),
            (2, 6, 0.55),
            (3, 6, 0.8),
            (5, 6, 0.55),
            (6, 6, 0.8),
            (8, 6, 0.55),
            (9, 6, 0.8),
            (11, 6, 0.55),
        ],
    ),
    // Two-Step
    (
        16,
        &[
            (0, 0, 1.0),
            (10, 0, 0.85),
            (4, 1, 1.0),
            (12, 1, 1.0),
            (7, 1, 0.35),
            (14, 1, 0.3),
            (0, 4, 0.7),
            (1, 4, 0.4),
            (2, 4, 0.6),
            (3, 4, 0.4),
            (4, 4, 0.7),
            (5, 4, 0.4),
            (6, 4, 0.6),
            (7, 4, 0.4),
            (8, 4, 0.7),
            (9, 4, 0.4),
            (10, 4, 0.6),
            (11, 4, 0.4),
            (12, 4, 0.7),
            (13, 4, 0.4),
            (14, 4, 0.6),
            (15, 4, 0.4),
        ],
    ),
    // Sixteenths
    (
        16,
        &[
            (0, 0, 1.0),
            (8, 0, 0.95),
            (4, 1, 1.0),
            (12, 1, 1.0),
            (0, 4, 1.0),
            (1, 4, 0.45),
            (2, 4, 0.7),
            (3, 4, 0.45),
            (4, 4, 0.95),
            (5, 4, 0.45),
            (6, 4, 0.7),
            (7, 4, 0.45),
            (8, 4, 1.0),
            (9, 4, 0.45),
            (10, 4, 0.7),
            (11, 4, 0.45),
            (12, 4, 0.95),
            (13, 4, 0.45),
            (14, 4, 0.7),
            (15, 4, 0.45),
        ],
    ),
];

/// A bar, in quarter notes — the patterns are 4/4.
const BAR_QUARTERS: f64 = 4.0;
/// How far before a block a strike not yet made is still made, in frames (a tick and more).
const LATE_MARGIN: f64 = 64.0;
/// No bar's notes struck yet: what [`GrooveKit::struck`] and [`GrooveKit::ahead`] start from.
const UNSTRUCK: [(i64, u64); 2] = [(-1, 0), (-1, 0)];

/// `Wavelyne Groove Kit`.
pub(crate) struct GrooveKit {
    /// Its controls.
    params: Params,
    /// Samples per second.
    rate: f64,
    /// The twelve voices.
    voices: [Voice; LANE_COUNT],
    /// The device's own feel — Custom (the grid until a state is loaded).
    custom: Feel,
    /// The level, gliding.
    level: Smoothed,
    /// ⛔ Which of each bar's notes have been struck — two bars, by parity, so a note shifted
    /// across a block's edge is struck once.
    struck: [(i64, u64); 2],
    /// ⛔ VB-1 (488.2): near a loop's end, which of the NEXT pass's opening notes — the loop's
    /// start, laid past its end — have been struck ahead of the wrap, kept as `struck` is.
    /// They become `struck` at the wrap.
    ahead: [(i64, u64); 2],
    /// ⛔ VB-1: whether this pass of the loop began at its wrap — so what is written before the
    /// loop's start was not played just now, and is not struck. ⚠ A pass the playhead played
    /// into from before the loop strikes the notes before it as it always did.
    lapped: bool,
    /// ⛔ Where the next block should start, in quarter notes, while the pattern rolls — so a
    /// block that does not carry on from the last (a play from stopped, a locate, a loop's
    /// wrap) is known, and its bars struck afresh.
    expected: Option<f64>,
}

impl GrooveKit {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let _ = super::factory();
        let mut kit = Self {
            params: Params::new(spec),
            rate: 48_000.0,
            voices: core::array::from_fn(|lane| Voice::new(lane, 48_000.0)),
            custom: Feel::grid(),
            level: Smoothed::glide(1.0),
            struck: UNSTRUCK,
            ahead: UNSTRUCK,
            lapped: false,
            expected: None,
        };
        kit.prepare(48_000.0, 512);
        kit
    }

    /// The level's gain now.
    fn level_gain(&self) -> f64 {
        10f64.powf(self.params.get(controls::LEVEL) / 20.0)
    }

    /// ⛔ **Strike `lane` at `velocity`** — a closed hat choking an open one.
    fn strike(&mut self, lane: usize, velocity: f64) {
        if lane == CLOSED_HAT {
            self.voices[OPEN_HAT].age = None;
        }
        if let Some(voice) = self.voices.get_mut(lane) {
            voice.strike(velocity);
        }
    }

    /// The controls, as the maths takes them.
    fn settings(&self) -> Settings {
        Settings {
            blend: self.params.get(controls::BLEND) / 100.0,
            depth: self.params.get(controls::DEPTH) / 100.0,
            interpolate: true,
            // ⚠ The kit knows its own pattern ahead, so a note can go as early as any feel asks.
            earliest_ms: feel::LATEST_MS,
            lane_depth: [1.0; LANE_COUNT],
            lane_offset_ms: [0.0; LANE_COUNT],
        }
    }

    /// ⛔⛔ **The pattern's strikes due in this block**: `(frame, lane, velocity)`, at most
    /// `out.len()`, into `out`; answers how many.
    fn due(&mut self, block: &Block<'_>, out: &mut [(usize, usize, f64)]) -> usize {
        let context = block.context;
        let pattern = self.params.index_at(controls::PATTERN);
        let playing = pattern
            .checked_sub(1)
            .and_then(|at| PATTERNS.get(at))
            .filter(|_| context.rolling);
        let Some((steps, notes)) = playing else {
            // ⚠ Stopped, or no pattern: the next block played starts its bars afresh.
            self.expected = None;
            return 0;
        };
        let frames = block.frames();
        let per_quarter = self.rate * 60.0 / context.tempo_bpm.max(1.0);
        let ppq = f64::from(context.ppq.max(1));
        #[allow(clippy::cast_precision_loss)]
        let start = context.playhead_ticks as f64 / ppq;
        #[allow(clippy::cast_precision_loss)]
        let end = start + frames as f64 / per_quarter;
        // ⛔⛔ VB-1 (488.2): **THE LOOP THE TRANSPORT WRAPS AT**, in quarter notes, while the
        // playhead is inside it (the only place it wraps). ▶ The kit read straight on past the
        // loop's end: just before each wrap it struck the bar AFTER the end where the feel
        // pushes notes early, and just after it — the jump clearing what was struck — the loop's
        // own start again. A downbeat pushed early by under `LATE_MARGIN` flammed on every
        // pass; a loop not a whole number of bars struck notes it never reaches and lost its
        // own early ones. ⚠ The engine cuts a block at the wrap and hands each span on its own
        // (`engine::render_block`), so a block never crosses the loop's end.
        #[allow(clippy::cast_precision_loss)]
        let looped = context
            .loop_span
            .filter(|&(from, to)| (from..to).contains(&context.playhead_ticks))
            .map(|(from, to)| (from as f64 / ppq, to as f64 / ppq));
        // ⚠ Groove's own allowance for a playhead counted in whole ticks: two ticks and a
        // twentieth of the block.
        let near = |a: f64, b: f64| (a - b).abs() <= (2.0 / ppq) + 0.05 * (end - start);
        // ⛔ R4-6: a block that does not carry on from the last — a play from stopped, a locate,
        // a loop's wrap — strikes its bars afresh, so a bar played again is struck again. ▶ What
        // had been struck was kept by the bar's number alone and never forgotten: after a stop
        // the first bar played from the top was silent, and a one-bar loop played once.
        let carried_on = self.expected.is_some_and(|expected| near(start, expected));
        if !carried_on {
            // ⛔ VB-1: round the loop's wrap, what was struck ahead of it — this pass's opening
            // notes the feel pushed early — is this pass's, and struck already.
            let wrapped = looped.is_some_and(|(from, to)| {
                near(start, from) && self.expected.is_some_and(|expected| near(expected, to))
            });
            self.struck = if wrapped { self.ahead } else { UNSTRUCK };
            self.ahead = UNSTRUCK;
            self.lapped = wrapped;
        }
        self.lapped &= looped.is_some();
        self.expected = Some(end);
        let reach = feel::LATEST_MS * 0.001 * self.rate / per_quarter;
        let settings = self.settings();
        let feel_a = self.params.index_at(controls::FEEL_A);
        let feel_b = self.params.index_at(controls::FEEL_B);
        let mut count = 0;
        #[allow(clippy::cast_precision_loss)]
        let step_quarters = BAR_QUARTERS / *steps as f64;
        for pass in 0..2 {
            // ⚠ The notes written in `[from, to)`, heard `shift` quarter notes later: first the
            // pass playing now (inside a loop, nothing past its end, and — on a pass begun at
            // the wrap — nothing before its start); then, near a loop's end, the next pass's
            // opening — the loop's start, laid past its end — kept apart.
            let (from, to, shift) = match (pass, looped) {
                (0, Some((from, to))) => {
                    let from = if self.lapped { from } else { f64::NEG_INFINITY };
                    (from, to, 0.0)
                }
                (0, None) => (f64::NEG_INFINITY, f64::INFINITY, 0.0),
                (_, Some((from, to))) if end + reach > to => (from, to, to - from),
                _ => {
                    self.ahead = UNSTRUCK;
                    continue;
                }
            };
            let marks = if pass == 0 {
                &mut self.struck
            } else {
                &mut self.ahead
            };
            #[allow(clippy::cast_possible_truncation)]
            let first_bar = ((start - reach - shift).max(from) / BAR_QUARTERS).floor() as i64;
            #[allow(clippy::cast_possible_truncation)]
            let last_bar = ((end + reach - shift).min(to) / BAR_QUARTERS).floor() as i64;
            for bar in first_bar.max(0)..=last_bar.max(0) {
                #[allow(clippy::cast_precision_loss)]
                let bar_at = bar as f64 * BAR_QUARTERS;
                if bar_at >= to {
                    break;
                }
                let parity = usize::try_from(bar.rem_euclid(2)).unwrap_or(0);
                if marks[parity].0 != bar {
                    marks[parity] = (bar, 0);
                }
                for (index, (step, lane, velocity)) in notes.iter().enumerate() {
                    if marks[parity].1 & (1 << index) != 0 || count >= out.len() {
                        continue;
                    }
                    let at = bar_at + f64::from(*step) * step_quarters;
                    // ⚠ Inside a loop the transport never reaches what lies past its end, nor
                    // what lies before its start.
                    if at < from || at >= to {
                        continue;
                    }
                    let lane = usize::from(*lane);
                    let (offset, ratio) = super::shape_in(
                        &self.custom,
                        feel_a,
                        feel_b,
                        &settings,
                        lane,
                        at,
                        context.tempo_bpm,
                    );
                    let due = (at + shift - start) * per_quarter + offset * 0.001 * self.rate;
                    // ⚠ A note due a hair before this block and not yet struck — the playhead is
                    // a whole tick, so two blocks can disagree by less than one about where an
                    // edge is — is struck at its first frame; one long past is not (a start
                    // mid-bar).
                    //
                    // ⛔ VB-7 (488.2): **and on a block that begins the playing — a Play, a
                    // locate, a wrap — a note written at or after where it starts is struck on
                    // its first frame however early the feel pushed it.** ▶ It was dropped as
                    // long past: Play from the top in Punk Rush or Doom Drag lost the song's
                    // first kick and crash, and a loop's first pass its downbeat. ⚠ Only a note
                    // written before the start (a start mid-bar) is dropped.
                    let in_time =
                        due >= -LATE_MARGIN || (!carried_on && at + shift + 1e-9 >= start);
                    #[allow(clippy::cast_precision_loss)]
                    if in_time && due < frames as f64 {
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let frame = due.max(0.0) as usize;
                        out[count] = (frame, lane, (f64::from(*velocity) * ratio).clamp(0.0, 1.0));
                        count += 1;
                        marks[parity].1 |= 1 << index;
                    }
                }
            }
        }
        count
    }
}

impl StockDevice for GrooveKit {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        self.level.prepare(self.rate);
        // ⚠ The voices are made again at the new rate by the reset.
        self.reset();
    }

    fn settle(&mut self) {
        self.level.jump(self.level_gain());
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.level.set(self.level_gain());
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for (lane, voice) in self.voices.iter_mut().enumerate() {
            *voice = Voice::new(lane, self.rate);
        }
        self.struck = UNSTRUCK;
        self.ahead = UNSTRUCK;
        self.lapped = false;
        self.expected = None;
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match super::custom_from_state(state) {
            Some(feel) => {
                self.custom = feel;
                true
            }
            None => false,
        }
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        let mut strikes = [(0_usize, 0_usize, 0.0_f64); 64];
        let count = self.due(block, &mut strikes);
        // ⛔ R4-5: struck in the order they are due (ties by lane), in place — no allocation.
        // ▶ They were struck in the pattern's written order, and a strike waits for the one
        // before it: Laid-Back Backbeat's hat on two, 4 ms late, waited for the snare written
        // ahead of it, 20 ms late, and was struck with it.
        strikes[..count].sort_unstable_by_key(|&(frame, lane, _)| (frame, lane));
        let notes = block.notes;
        let (mut next_strike, mut next_note) = (0, 0);
        let [left, right] = &mut block.lanes;
        for n in 0..frames {
            while next_strike < count && strikes[next_strike].0 <= n {
                let (_, lane, velocity) = strikes[next_strike];
                self.strike(lane, velocity);
                next_strike += 1;
            }
            while next_note < notes.len() && notes[next_note].frame as usize <= n {
                match notes[next_note].message {
                    NoteMessage::On { note, velocity, .. } => {
                        if let Some(lane) = feel::lane_of(note) {
                            self.strike(lane, f64::from(velocity));
                        }
                    }
                    NoteMessage::AllOff => {
                        for voice in &mut self.voices {
                            voice.age = None;
                        }
                    }
                    // ⚠ A drum is struck and rings out: an Off, the pedal, expression and the
                    // wheels change nothing here.
                    NoteMessage::Off { .. }
                    | NoteMessage::ChangePedal
                    | NoteMessage::Pressure { .. }
                    | NoteMessage::Timbre { .. }
                    | NoteMessage::Bend { .. }
                    | NoteMessage::Channel(_) => {}
                }
                next_note += 1;
            }
            let level = self.level.advance();
            let (mut out_left, mut out_right) = (0.0, 0.0);
            for (voice, sound) in self.voices.iter_mut().zip(&SOUNDS) {
                if voice.age.is_none() {
                    continue;
                }
                let sample = voice.tick(sound, self.rate) * level * 0.6;
                let (cos, sin) = voice.pan;
                out_left += sample * cos * core::f64::consts::SQRT_2;
                out_right += sample * sin * core::f64::consts::SQRT_2;
            }
            left[n] = out_left;
            right[n] = out_right;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Context, TimedNote, CHANNELS};
    use crate::registry;

    const RATE: f64 = 48_000.0;

    fn kit(controls: &[(&str, f64)]) -> Box<dyn StockDevice> {
        let spec = registry::find("groove_kit").expect("on the roster");
        let saved: Vec<(usize, f64)> = controls
            .iter()
            .map(|(id, value)| (spec.index_of(id).expect("a control"), *value))
            .collect();
        registry::build_with("groove_kit", &saved, RATE, 512).expect("it builds")
    }

    /// Renders `frames` rolling from the top, in blocks of `size`, with `notes` at frame 0.
    fn render(
        device: &mut dyn StockDevice,
        frames: usize,
        size: usize,
        notes: &[TimedNote],
    ) -> Vec<f64> {
        let mut out = Vec::with_capacity(frames);
        let mut scratch = vec![0.0; size * CHANNELS];
        let mut at = 0;
        while at < frames {
            let take = size.min(frames - at);
            let context = Context {
                sample_rate: RATE,
                tempo_bpm: 90.0,
                ppq: 960,
                rolling: true,
                playhead_ticks: (at as f64 * 960.0 * 90.0 / 60.0 / RATE).round() as u64,
                ..Context::default()
            };
            let (head, rest) = scratch.split_at_mut(size);
            let mut block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: if at == 0 { notes } else { &[] },
                context,
            };
            device.process(&mut block);
            out.extend_from_slice(&head[..take]);
            at += take;
        }
        out
    }

    #[test]
    fn every_lane_sounds_and_none_sounds_twice_the_same() {
        let mut heard = Vec::new();
        for lane in 0..LANE_COUNT {
            let mut device = kit(&[]);
            let note = TimedNote {
                frame: 0,
                message: NoteMessage::on(feel::note_of(lane), 0.9),
            };
            let out = render(device.as_mut(), 24_000, 256, &[note]);
            let loudest = out.iter().fold(0.0_f64, |a, b| a.max(b.abs()));
            assert!(
                loudest > 0.02 && loudest < 2.0,
                "lane {lane} peaked at {loudest}"
            );
            heard.push(out);
        }
        for (a, one) in heard.iter().enumerate() {
            for two in &heard[..a] {
                assert_ne!(one, two, "two lanes sound alike");
            }
        }
    }

    /// The pattern's strikes over `frames`, in blocks of `size`: `(frame, lane)`.
    fn strikes(controls: &[(&str, f64)], frames: usize, size: usize) -> Vec<(usize, usize)> {
        let spec = registry::find("groove_kit").expect("on the roster");
        let mut device = GrooveKit::new(spec);
        for (id, value) in controls {
            device.set_param(spec.index_of(id).expect("a control"), *value);
        }
        let mut heard = Vec::new();
        let mut scratch = vec![0.0; size * CHANNELS];
        let mut at = 0;
        while at < frames {
            let take = size.min(frames - at);
            let context = Context {
                sample_rate: RATE,
                tempo_bpm: 90.0,
                ppq: 960,
                rolling: true,
                playhead_ticks: (at as f64 * 960.0 * 90.0 / 60.0 / RATE).round() as u64,
                ..Context::default()
            };
            let (head, rest) = scratch.split_at_mut(size);
            let block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context,
            };
            let mut out = [(0, 0, 0.0); 64];
            let count = device.due(&block, &mut out);
            heard.extend(
                out[..count]
                    .iter()
                    .map(|(frame, lane, _)| (at + frame, *lane)),
            );
            at += take;
        }
        heard
    }

    /// ⛔⛔ With the pattern on, the kit plays in the feel — the snare on two moved as the feel
    /// moves it — at no latency: the kit reads its own pattern ahead.
    #[test]
    fn its_pattern_plays_in_the_feel_with_no_latency() {
        let spec = registry::find("groove_kit").expect("on the roster");
        let choices = spec.params[controls::FEEL_A].choices;
        let grid = choices
            .iter()
            .position(|c| *c == "Grid Tight")
            .expect("a feel") as f64;
        let pushed = choices
            .iter()
            .position(|c| *c == "Pushed Backbeat")
            .expect("a feel") as f64;
        // ⚠ 90 BPM: a beat is 32,000 frames, so the snare on two is struck at 32,000.
        let snare = |controls: &[(&str, f64)]| {
            strikes(controls, 48_000, 128)
                .into_iter()
                .find(|(_, lane)| *lane == 1)
                .expect("the snare was struck")
                .0
        };
        let on_grid = snare(&[("pattern", 1.0), ("feel_a", grid)]);
        assert!(
            on_grid.abs_diff(32_000) <= 1,
            "on the grid the snare was struck at {on_grid}"
        );
        let early = 32_000.0 - snare(&[("pattern", 1.0), ("feel_a", pushed)]) as f64;
        let want = 12.0 * (120.0_f64 / 90.0).powf(0.4) * 48.0;
        assert!(
            (early - want).abs() <= 2.0,
            "Pushed Backbeat moved the snare {early} frames, not {want}"
        );
        assert_eq!(kit(&[]).latency_samples(), 0);
        // ⚠ And it sounds: the struck snare is heard.
        let out = render(
            kit(&[("pattern", 1.0), ("feel_a", grid)]).as_mut(),
            40_000,
            128,
            &[],
        );
        assert!(out[32_000..33_000].iter().any(|x| x.abs() > 0.05));
    }

    /// ⛔ Every note of the bar struck once, wherever the blocks fall — a sample, a short block,
    /// a long one — and within a millisecond of the same place.
    #[test]
    fn a_pattern_note_is_struck_once_whatever_the_block_size() {
        let reference = strikes(&[("pattern", 7.0)], 96_000, 512);
        assert!(
            reference.len() > 10,
            "the pattern struck {} notes",
            reference.len()
        );
        for size in [1, 64, 333, 2_048] {
            let other = strikes(&[("pattern", 7.0)], 96_000, size);
            assert_eq!(other.len(), reference.len(), "at blocks of {size}");
            for ((a, lane_a), (b, lane_b)) in reference.iter().zip(&other) {
                assert_eq!(lane_a, lane_b, "at blocks of {size}");
                assert!(a.abs_diff(*b) <= 48, "at blocks of {size}: {a} against {b}");
            }
        }
    }

    /// A context at `at` frames into the song, at 90 BPM.
    fn context_at(at: usize, rolling: bool) -> Context<'static> {
        Context {
            sample_rate: RATE,
            tempo_bpm: 90.0,
            ppq: 960,
            rolling,
            playhead_ticks: (at as f64 * 960.0 * 90.0 / 60.0 / RATE).round() as u64,
            ..Context::default()
        }
    }

    /// The pattern's strikes from frame `from` for `frames`, in blocks of `size`, rolling or
    /// stopped: `(frame, lane)`.
    fn strikes_from(
        device: &mut GrooveKit,
        from: usize,
        frames: usize,
        size: usize,
        rolling: bool,
    ) -> Vec<(usize, usize)> {
        let mut heard = Vec::new();
        let mut scratch = vec![0.0; size * CHANNELS];
        let mut at = from;
        while at < from + frames {
            let take = size.min(from + frames - at);
            let (head, rest) = scratch.split_at_mut(size);
            let block = Block {
                lanes: [&mut head[..take], &mut rest[..take]],
                notes: &[],
                context: context_at(at, rolling),
            };
            let mut out = [(0, 0, 0.0); 64];
            let count = device.due(&block, &mut out);
            heard.extend(
                out[..count]
                    .iter()
                    .map(|(frame, lane, _)| (at + frame, *lane)),
            );
            at += take;
        }
        heard
    }

    /// ⛔ R4-5: two strikes due in one block are struck in the order they are due. ▶ They were
    /// struck in the pattern's written order: Laid-Back Backbeat's hat on two (4 ms late) waited
    /// for the snare written before it (20 ms late) and was struck with it, 16 ms late.
    #[test]
    fn the_strikes_of_one_block_land_in_time_order() {
        let spec = registry::find("groove_kit").expect("on the roster");
        let laid_back = spec.params[controls::FEEL_A]
            .choices
            .iter()
            .position(|c| *c == "Laid-Back Backbeat")
            .expect("a feel") as f64;
        let mut device = GrooveKit::new(spec);
        device.set_param(controls::PATTERN, 1.0);
        device.set_param(controls::FEEL_A, laid_back);
        let size = 1_500;
        let mut scratch = vec![0.0; size * CHANNELS];
        let mut at = 0;
        while at < 33_000 {
            let (head, rest) = scratch.split_at_mut(size);
            let mut block = Block {
                lanes: [head, &mut rest[..size]],
                notes: &[],
                context: context_at(at, true),
            };
            device.process(&mut block);
            at += size;
        }
        // ⚠ 90 BPM: two is at 32,000; the hat 4 ms (192 frames) after it, the snare 20 ms (960)
        // — both in the block of 31,500 to 33,000.
        let age = device.voices[CLOSED_HAT].age.expect("the hat rings");
        assert_eq!(
            age,
            33_000 - 32_192,
            "the hat on two was struck at {}, not 32,192",
            33_000 - age
        );
    }

    /// ⛔ R4-6: a bar played again is struck again — after a stop and a play from the top, and
    /// round a one-bar loop. ▶ Which notes of a bar were struck was kept by the bar's number
    /// alone and never forgotten, so the first bar played again after a stop was silent, and a
    /// one-bar loop played once.
    #[test]
    fn a_bar_played_again_is_struck_again() {
        let spec = registry::find("groove_kit").expect("on the roster");
        let grid = spec.params[controls::FEEL_A]
            .choices
            .iter()
            .position(|c| *c == "Grid Tight")
            .expect("a feel") as f64;
        let fresh = || {
            let mut device = GrooveKit::new(spec);
            device.set_param(controls::PATTERN, 1.0);
            device.set_param(controls::FEEL_A, grid);
            device
        };
        let mut device = fresh();
        let first = strikes_from(&mut device, 0, 48_000, 512, true);
        assert!(first.contains(&(0, 0)), "the kick on one: {first:?}");
        assert!(strikes_from(&mut device, 48_000, 4_096, 512, false).is_empty());
        let again = strikes_from(&mut device, 0, 48_000, 512, true);
        assert_eq!(again, first, "played from the top again after a stop");

        // ⚠ 90 BPM: a bar is 128,000 frames.
        let bar = 128_000;
        let mut looped = fresh();
        let once = strikes_from(&mut looped, 0, bar, 512, true);
        let twice = strikes_from(&mut looped, 0, bar, 512, true);
        assert_eq!(twice, once, "a one-bar loop's second time round");
    }

    /// The pattern's strikes over `frames` of the loop `[from, to)` (ticks) played from its
    /// start: [`played_strikes`].
    fn looped_strikes(
        device: &mut GrooveKit,
        (from, to): (u64, u64),
        frames: usize,
        size: usize,
    ) -> Vec<(usize, usize)> {
        played_strikes(device, from, Some((from, to)), frames, size)
    }

    /// The pattern's strikes over `frames` played from tick `begin` at 90 BPM, round the loop
    /// `looping` (ticks) if there is one, in blocks of `size` cut at the loop's end as the
    /// engine cuts them: `(frame heard, lane)`.
    ///
    /// ⚠ `Transport::advance`'s own arithmetic — 65 536 subticks a tick, the fraction carried,
    /// a wrap only from inside the loop, the span before it ending on the frame that first
    /// reaches the loop's end (rounded up), the overshoot carried past the start — and each
    /// span handed to the kit on its own, with the loop in its context, as
    /// `engine::render_block` renders one.
    fn played_strikes(
        device: &mut GrooveKit,
        begin: u64,
        looping: Option<(u64, u64)>,
        frames: usize,
        size: usize,
    ) -> Vec<(usize, usize)> {
        const SUBTICKS: u64 = 65_536;
        let rate = 960.0 * SUBTICKS as f64 * 90.0 / 60.0 / RATE;
        let (start, end) =
            looping.map_or((0, u64::MAX), |(from, to)| (from * SUBTICKS, to * SUBTICKS));
        let (mut position, mut remainder) = (begin * SUBTICKS, 0.0_f64);
        let mut heard = Vec::new();
        let mut scratch = vec![0.0; size * CHANNELS];
        let mut at = 0;
        while at < frames {
            let take = size.min(frames - at);
            let mut cursor = 0;
            while cursor < take {
                let remaining = take - cursor;
                let to_end = end.saturating_sub(position) as f64;
                let wraps = looping.is_some()
                    && (start..end).contains(&position)
                    && to_end <= rate * remaining as f64 + remainder;
                let used = if wraps {
                    (((to_end - remainder) / rate).ceil() as usize).clamp(1, remaining)
                } else {
                    remaining
                };
                let (head, rest) = scratch.split_at_mut(size);
                let block = Block {
                    lanes: [&mut head[..used], &mut rest[..used]],
                    notes: &[],
                    context: Context {
                        sample_rate: RATE,
                        tempo_bpm: 90.0,
                        ppq: 960,
                        rolling: true,
                        playhead_ticks: position / SUBTICKS,
                        loop_span: looping,
                        ..Context::default()
                    },
                };
                let mut out = [(0, 0, 0.0); 64];
                let count = device.due(&block, &mut out);
                heard.extend(
                    out[..count]
                        .iter()
                        .map(|(frame, lane, _)| (at + cursor + frame, *lane)),
                );
                let moved = rate * used as f64 + remainder;
                position += moved as u64;
                remainder = moved.fract();
                if wraps {
                    position = start + (position.saturating_sub(end)) % (end - start);
                }
                cursor += used;
            }
            at += take;
        }
        heard
    }

    /// The kit with `pattern` in Feel A `feel` at `depth` percent.
    fn kit_in(pattern: f64, feel: &str, depth: f64) -> GrooveKit {
        let spec = registry::find("groove_kit").expect("on the roster");
        let feel = spec.params[controls::FEEL_A]
            .choices
            .iter()
            .position(|c| *c == feel)
            .expect("a feel") as f64;
        let mut device = GrooveKit::new(spec);
        device.set_param(controls::PATTERN, pattern);
        device.set_param(controls::FEEL_A, feel);
        device.set_param(controls::DEPTH, depth);
        device
    }

    /// Each pass's strikes after the first, `(pass, lanes struck, sorted)`, a pass being the
    /// `length` frames from a little before its start (the feel's earliest strikes are its own).
    fn by_pass(heard: &[(usize, usize)], length: usize, passes: usize) -> Vec<Vec<usize>> {
        (1..passes)
            .map(|pass| {
                let (from, to) = (pass * length - 6_000, (pass + 1) * length - 6_000);
                let mut lanes: Vec<usize> = heard
                    .iter()
                    .filter(|(frame, _)| (from..to).contains(frame))
                    .map(|(_, lane)| *lane)
                    .collect();
                lanes.sort_unstable();
                lanes
            })
            .collect()
    }

    /// ⛔⛔ **VB-1 (488.2): ROUND A ONE-BAR LOOP, ITS DOWNBEAT IS STRUCK ONCE A PASS.** ▶ The kit
    /// did not know the loop: just before each wrap it struck the bar AFTER the loop's end (its
    /// downbeat, a hair early in the feel), and just after it — the jump clearing what was
    /// struck — the loop's own downbeat again, at the wrap's first frame: a flam on every pass
    /// whose feel pushes the downbeat early by less than `LATE_MARGIN`.
    #[test]
    fn round_a_one_bar_loop_its_downbeat_is_struck_once_a_pass() {
        // ⚠ Punk Rush at 15 %: the kick on one about 40 frames early, the hats about 80.
        let backbeat = {
            let mut lanes: Vec<usize> = PATTERNS[0].1.iter().map(|n| usize::from(n.1)).collect();
            lanes.sort_unstable();
            lanes
        };
        // ⚠ 90 BPM: a bar is 128,000 frames — 500-frame blocks wrap on a block's edge, 333-frame
        // ones in the middle of a block, cut there.
        let bar = 128_000;
        for size in [500, 333] {
            let mut device = kit_in(1.0, "Punk Rush", 15.0);
            let heard = looped_strikes(&mut device, (0, 3_840), 5 * bar + 1_000, size);
            for lane in 0..LANE_COUNT {
                let frames: Vec<usize> = heard
                    .iter()
                    .filter(|(_, struck)| *struck == lane)
                    .map(|(frame, _)| *frame)
                    .collect();
                for pair in frames.windows(2) {
                    assert!(
                        pair[1] - pair[0] > 1_000,
                        "⛔ in blocks of {size}, lane {lane} struck twice {} frames apart, at {} \
                         and {}",
                        pair[1] - pair[0],
                        pair[0],
                        pair[1]
                    );
                }
            }
            for (pass, lanes) in by_pass(&heard, bar, 5).iter().enumerate() {
                assert_eq!(
                    lanes,
                    &backbeat,
                    "in blocks of {size}, pass {} of the loop",
                    pass + 2
                );
            }
        }
    }

    /// ⛔⛔ **VB-1 (488.2): A LOOP OF HALF A BAR PLAYS ITS OWN NOTES, EVERY PASS.** ▶ Round the
    /// wrap the kit read straight on into the bar's second half: the notes there that the feel
    /// pushes early (Half-Time's snare on three) were struck before each wrap though the loop
    /// never reaches them, and the loop's own downbeat — pushed earlier than `LATE_MARGIN`, so
    /// due before the wrap's first frame — was never struck after the first pass.
    #[test]
    fn a_loop_of_half_a_bar_plays_its_own_notes_every_pass() {
        // ⚠ Two beats of Half-Time: the kick, the crash and four hats; the snare is on three.
        let half = 64_000;
        let own = {
            let mut lanes: Vec<usize> = PATTERNS[1]
                .1
                .iter()
                .filter(|n| n.0 < 8)
                .map(|n| usize::from(n.1))
                .collect();
            lanes.sort_unstable();
            lanes
        };
        for size in [500, 333] {
            let mut device = kit_in(2.0, "Punk Rush", 100.0);
            let heard = looped_strikes(&mut device, (0, 1_920), 5 * half + 1_000, size);
            for (pass, lanes) in by_pass(&heard, half, 5).iter().enumerate() {
                assert_eq!(
                    lanes,
                    &own,
                    "⛔ in blocks of {size}, pass {} of the half-bar loop struck {lanes:?}, not \
                     its own {own:?}",
                    pass + 2
                );
            }
        }
    }

    /// ⛔ VB-1's limit: **played into from before it, a loop changes nothing until its end
    /// comes near** — a note written just before the loop's start that the feel drags across it
    /// is still struck. Only a pass begun at the wrap leaves out what lies before the start.
    #[test]
    fn a_loop_played_into_changes_nothing_before_its_end() {
        // ⚠ Doom Drag drags Backbeat's snare on two about 32 ms; the loop starts a tick after it.
        let looping = (961, 961 + 3_840);
        // ⚠ Its first wrap, at 90 BPM: tick 4,801 is frame 160,033; the feel reaches 12,000
        // frames either side of a note.
        let before_its_end = 148_000;
        for size in [500, 333] {
            let straight = played_strikes(
                &mut kit_in(1.0, "Doom Drag", 100.0),
                0,
                None,
                before_its_end,
                size,
            );
            let looped = played_strikes(
                &mut kit_in(1.0, "Doom Drag", 100.0),
                0,
                Some(looping),
                before_its_end,
                size,
            );
            assert!(
                straight
                    .iter()
                    .any(|&(frame, lane)| lane == 1 && frame > 32_033),
                "the fixture's snare on two is not dragged across the loop's start: {straight:?}"
            );
            assert_eq!(looped, straight, "⛔ in blocks of {size}");
        }
    }

    /// ⛔⛔ **VB-7 (488.2): PLAYED FROM A BAR LINE, ITS FIRST NOTES ARE STRUCK.** ▶ A note the
    /// feel pushes earlier than `LATE_MARGIN` was due before the block a Play (or a locate, or a
    /// loop's first pass) begins with, and was dropped as though it were long past: Play from
    /// the top in Punk Rush or Doom Drag lost the song's first kick and crash. ⚠ Written at or
    /// after where the playhead starts, it is struck on the first frame; written before it (a
    /// start mid-bar), it is still dropped.
    #[test]
    fn played_from_a_bar_line_its_first_notes_are_struck() {
        let first = |pattern: f64, feel: &str, begin: u64, looping: Option<(u64, u64)>| {
            let mut device = kit_in(pattern, feel, 100.0);
            let mut lanes: Vec<usize> = played_strikes(&mut device, begin, looping, 3_000, 512)
                .into_iter()
                .filter(|(frame, _)| *frame == 0)
                .map(|(_, lane)| lane)
                .collect();
            lanes.sort_unstable();
            lanes
        };
        // ⚠ Half-Time opens on a kick, a hat and a crash; Backbeat on a kick and a hat.
        assert_eq!(
            first(2.0, "Punk Rush", 0, None),
            vec![0, 4, 7],
            "⛔ Play from the top in Punk Rush"
        );
        assert!(
            first(1.0, "Doom Drag", 0, None).contains(&0),
            "⛔ Play from the top in Doom Drag lost the kick"
        );
        assert_eq!(
            first(2.0, "Punk Rush", 3_840, Some((3_840, 7_680))),
            vec![0, 4, 7],
            "⛔ a loop's first pass, played from its start"
        );
        // ⚠ A start a tick past the bar line: its downbeat was written before it, and stays
        // unstruck.
        let mut device = kit_in(2.0, "Punk Rush", 100.0);
        let mid_bar = played_strikes(&mut device, 1, None, 3_000, 512);
        assert!(
            !mid_bar.iter().any(|(_, lane)| [0, 4, 7].contains(lane)),
            "a start mid-bar struck the downbeat it began after: {mid_bar:?}"
        );
    }

    #[test]
    fn the_indices_name_the_controls_the_registry_has() {
        let spec = registry::find("groove_kit").expect("on the roster");
        assert_eq!(spec.params.len(), controls::COUNT);
        assert_eq!(spec.index_of("pattern"), Some(controls::PATTERN));
        assert_eq!(spec.index_of("feel_a"), Some(controls::FEEL_A));
        assert_eq!(spec.index_of("feel_b"), Some(controls::FEEL_B));
        assert_eq!(spec.index_of("blend"), Some(controls::BLEND));
        assert_eq!(spec.index_of("depth"), Some(controls::DEPTH));
        assert_eq!(spec.index_of("level"), Some(controls::LEVEL));
        assert_eq!(
            spec.params[controls::PATTERN].choices.len(),
            PATTERNS.len() + 1
        );
    }
}
