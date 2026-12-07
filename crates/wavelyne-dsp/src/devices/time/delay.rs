//! ⛔⛔ **`Wavelyne Delay` — the clean tempo-synced delay, raised to the flagship class**
//! (TASK-642).
//!
//! ▶ **Two lines** (left and right, mid and side, or a mono input to both), the second at the
//! first's time scaled by Time Offset or at its own; **up to six filters in the feedback**
//! ([`filters`]); **feedback routings** (each to itself, crossed, mixed, in series, ping-pong
//! from either side) with a balance and a polarity per line; **up to sixty-four taps** with
//! spread, taper and chop ([`taps`]); drive, lo-fi, diffusion, dynamics and a pitch shift in or
//! after the loop; and **modulation sources dragged onto any knob** — the shared matrix
//! ([`crate::devices::mod_matrix`]), its fifty slots stored as controls.
//!
//! ⛔ **At its defaults it is the delay it was**: one tap, no filter, no effect, the routing each
//! line to itself — every new stage is skipped rather than run at unity, so an old project's
//! delay renders the samples it always rendered.
//!
//! ⛔ **A delay is not latency** (the dry path is immediate), and every random movement is seeded
//! (§ F-43).

mod filters;
mod taps;

pub(crate) use filters::{
    ROUTINGS as FILTER_ROUTINGS, SLOPES as FILTER_SLOPES, STYLES as FILTER_STYLES,
    TYPES as FILTER_TYPES,
};
pub(crate) use taps::{CHOP_SHAPES, TAP_FEEDBACK};

use crate::delay::{DelayLine, LagrangeKernel, SincKernel};
use crate::device::{Block, Context, DeviceSpec, StockDevice, READINGS};
use crate::devices::echo_kit::{
    feedback_pair, note_beats, polarity, size_scale, widen, Diffuser, Routing, SatKind, SatTimes,
    Saturator, TimeChange, TimeHead, GRAIN_S,
};
use crate::devices::mod_matrix::{self, Layout, Modulation};
use crate::devices::{bound_feedback, gain_reduction_db, Params};
use crate::envelope::{Detection, Follower};
use crate::filter::{flush_denormal, Band, Svf};
use crate::level;

use filters::{FilterControls, FilterSet, FilterState, FILTERS};
use taps::{Chop, Drawn, MAX_TAPS};

/// The longest delay `Wavelyne Delay` offers, in seconds. ⚠ The line is reserved from
/// this once, at `prepare`.
const MAX_DELAY_S: f64 = 4.0;

/// ⚠ The shortest read the line's sinc head can make, in samples: the kernel
/// reaches fifteen samples either side.
const SHORTEST_READ: f64 = 15.0;

/// ⛔ How long `Wavelyne Delay`'s time takes to glide to a new setting, in seconds —
/// per SAMPLE, so it is the same glide at every period (CRD16). ⚠ About what
/// it was at a 480-frame period when it was counted in blocks.
const TIME_GLIDE_S: f64 = 0.64;

/// ⛔ How many frames the modulation sources move once — two-thirds of a millisecond.
const TICK: usize = 32;

/// How long the input must be silent before Oscillation Mute holds the filters back.
const MUTE_AFTER_S: f64 = 0.25;

// `Wavelyne Delay`'s control indices, in panel order.
/// Free-running time.
pub(super) const TIME: usize = 0;
/// Which division, or Free.
pub(super) const SYNC: usize = 1;
/// Feedback.
pub(super) const FEEDBACK: usize = 2;
/// Diffusion.
pub(super) const DIFFUSION: usize = 3;
/// How far the dry input ducks the wet return.
pub(super) const DUCK: usize = 4;
/// How fast the ducking lets go.
pub(super) const DUCK_RELEASE: usize = 5;
/// Low cut in the feedback path.
pub(super) const LOW_CUT: usize = 6;
/// High cut in the feedback path.
pub(super) const HIGH_CUT: usize = 7;
/// Hold what is in the line.
pub(super) const FREEZE: usize = 8;
/// Dry/wet.
pub(super) const MIX: usize = 9;
/// A synced time's scale, percent.
pub(super) const SYNC_OFFSET: usize = 10;
/// Line 2 follows line 1.
pub(super) const LINK: usize = 11;
/// Line 2's time against line 1's, percent, when linked.
pub(super) const TIME_OFFSET: usize = 12;
/// Line 2's own free time.
pub(super) const TIME2: usize = 13;
/// Line 2's own division.
pub(super) const SYNC2: usize = 14;
/// Bend, fade or jump.
pub(super) const TIME_CHANGE: usize = 15;
/// Stereo, mid/side or a mono input.
pub(super) const CHANNELS_MODE: usize = 16;
/// Where each line's return goes.
pub(super) const ROUTING: usize = 17;
/// How far the Own routing crosses.
pub(super) const CROSS_FEEDBACK: usize = 18;
/// The two lines' feedback against each other.
pub(super) const FEEDBACK_BALANCE: usize = 19;
/// Which line's polarity is flipped.
pub(super) const POLARITY: usize = 20;
/// The filters on the echoes, or on what is fed back only.
pub(super) const FILTER_PLACE: usize = 21;
/// Serial, parallel or per channel.
pub(super) const FILTER_ROUTING: usize = 22;
/// A self-oscillating filter held back when the input goes quiet.
pub(super) const OSCILLATION_MUTE: usize = 23;
/// The first filter's first control.
pub(super) const FILTER_BASE: usize = 24;
/// How many controls a filter has.
pub(super) const FILTER_FIELDS: usize = 7;
/// A filter's Type.
pub(super) const F_TYPE: usize = 0;
/// Its Style.
pub(super) const F_STYLE: usize = 1;
/// Its Frequency.
pub(super) const F_FREQUENCY: usize = 2;
/// Its Gain.
pub(super) const F_GAIN: usize = 3;
/// Its Q.
pub(super) const F_Q: usize = 4;
/// Its Slope.
pub(super) const F_SLOPE: usize = 5;
/// Its Pan.
pub(super) const F_PAN: usize = 6;
/// The input pushed into the loop's saturation.
pub(super) const DRIVE: usize = FILTER_BASE + FILTERS * FILTER_FIELDS;
/// Rate and bits reduced together, in the loop.
pub(super) const LO_FI: usize = DRIVE + 1;
/// The diffusers' size.
pub(super) const DIFFUSION_SIZE: usize = DRIVE + 2;
/// Gate one way, pump the other, on the delay's input.
pub(super) const DYNAMICS: usize = DRIVE + 3;
/// The pitch shift, semitones.
pub(super) const PITCH: usize = DRIVE + 4;
/// In the loop or after it.
pub(super) const PITCH_PLACE: usize = DRIVE + 5;
/// Line 2 shifted the other way.
pub(super) const MIRROR: usize = DRIVE + 6;
/// The echoes' width.
pub(super) const WIDTH: usize = DRIVE + 7;
/// The echoes' left against their right.
pub(super) const BALANCE: usize = DRIVE + 8;
/// The delay's input level.
pub(super) const INPUT: usize = DRIVE + 9;
/// The delay's input, left against right.
pub(super) const INPUT_PAN: usize = DRIVE + 10;
/// The whole output's level.
pub(super) const OUTPUT: usize = DRIVE + 11;
/// How many taps.
pub(super) const TAPS: usize = DRIVE + 12;
/// Where the first tap may start.
pub(super) const PRE_DELAY: usize = DRIVE + 13;
/// Even, bunched early or late.
pub(super) const SPREAD: usize = DRIVE + 14;
/// Faded up or down.
pub(super) const TAPER: usize = DRIVE + 15;
/// The chop's depth.
pub(super) const CHOP: usize = DRIVE + 16;
/// Its shape.
pub(super) const CHOP_SHAPE: usize = DRIVE + 17;
/// Its rate, free.
pub(super) const CHOP_RATE: usize = DRIVE + 18;
/// Its rate, synced.
pub(super) const CHOP_SYNC: usize = DRIVE + 19;
/// The taps blurred together.
pub(super) const SMEAR: usize = DRIVE + 20;
/// Dark or bright taps.
pub(super) const TONE: usize = DRIVE + 21;
/// Alternate taps left and right.
pub(super) const TAP_WIDTH: usize = DRIVE + 22;
/// The last tap or the whole pattern fed back.
pub(super) const TAP_FEEDBACK_MODE: usize = DRIVE + 23;
/// ⛔ Where the modulation matrix's block starts.
pub(crate) const MOD_BASE: usize = DRIVE + 24;
/// How many controls it has.
pub(crate) const COUNT: usize = MOD_BASE + mod_matrix::BLOCK;

/// ⛔ **Where the shared matrix sits in `Wavelyne Delay`, and what its targets move** — the
/// registry's `DELAY_TARGETS`, each pinned to the control its name names by a test.
pub(crate) const LAYOUT: Layout = Layout {
    base: MOD_BASE,
    targets: &crate::registry::DELAY_TARGETS,
    midi_trigger: 2,
};

/// The levels the matrix's followers and envelopes hear: the input and the echoes.
const LEVEL_INPUT: usize = 0;
/// See [`LEVEL_INPUT`].
const LEVEL_ECHOES: usize = 1;

/// The Channels choices past Stereo (0): mid and side on the two lines, or a mono input to both.
const MID_SIDE: usize = 1;
/// See [`MID_SIDE`].
const MONO: usize = 2;

/// The Feedback Routing choices past the shared five: ping-pong from the left, then the right.
const PING_PONG_LEFT: usize = 5;
/// See [`PING_PONG_LEFT`].
const PING_PONG_RIGHT: usize = 6;

/// ⛔ **One line's memory and everything that hangs off it.**
#[derive(Clone, Debug)]
struct Line {
    /// The line.
    line: DelayLine,
    /// The diffusion all-passes (the kit's, at a size of one the lengths it always had).
    diffuser: Diffuser,
    /// The feedback path's low cut.
    low_cut: Svf,
    /// The feedback path's high cut.
    high_cut: Svf,
    /// The six filters.
    filters: [FilterState; FILTERS],
    /// ⛔ The sinc head's weights, kept while the read's fraction holds (TASK-424): the read
    /// through the diffusers, and the direct read.
    sinc: [SincKernel; 2],
    /// ⚠ The read's Lagrange weights while a slot moves the time (a sinc kernel solved afresh
    /// every frame is a thousand transcendental steps a read).
    moving: LagrangeKernel,
    /// The taps' tone.
    tone: Svf,
    /// The taps' smear.
    smear: Diffuser,
    /// The lo-fi's held sample and its phase.
    crush: (f64, f64),
    /// The loop's saturation, when Drive is up.
    sat: Saturator,
    /// The pitch shifter's ring.
    ring: Vec<f64>,
    /// Where the ring is written next.
    write: usize,
    /// The shifter.
    shifter: crate::shift::Shifter,
    /// What goes back round, held for the shifter's latency when the shift is after the loop.
    back: DelayLine,
}

impl Line {
    /// A line with nothing reserved — `prepare` sizes it.
    fn empty() -> Self {
        Self {
            line: DelayLine::new(8),
            diffuser: Diffuser::new(48_000.0),
            low_cut: Svf::default(),
            high_cut: Svf::default(),
            filters: [FilterState::default(); FILTERS],
            sinc: [SincKernel::new(), SincKernel::new()],
            moving: LagrangeKernel::new(),
            tone: Svf::default(),
            smear: Diffuser::new(48_000.0),
            crush: (0.0, 0.0),
            sat: Saturator::new(),
            ring: Vec::new(),
            write: 0,
            shifter: crate::shift::Shifter::new(),
            back: DelayLine::new(8),
        }
    }

    /// ⛔ Sized for `rate`. Allocates.
    fn prepare(&mut self, rate: f64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let capacity = (MAX_DELAY_S * rate) as usize + 64;
        self.line = DelayLine::new(capacity);
        self.diffuser = Diffuser::new(rate);
        self.low_cut = Svf::new(Band::high_pass(120.0, 0.707), rate);
        self.high_cut = Svf::new(Band::low_pass(8_000.0, 0.707), rate);
        self.smear = Diffuser::new(rate);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let grain = (GRAIN_S * rate) as usize;
        self.ring = vec![0.0; (grain + 8).next_power_of_two()];
        self.back = DelayLine::new(grain + 8);
        self.reset();
    }

    /// Empty everything.
    fn reset(&mut self) {
        self.line.reset();
        self.diffuser.reset();
        self.low_cut.reset();
        self.high_cut.reset();
        for filter in &mut self.filters {
            filter.reset();
        }
        self.tone.reset();
        self.smear.reset();
        self.crush = (0.0, 0.0);
        self.sat.reset();
        self.ring.fill(0.0);
        self.write = 0;
        self.shifter.restart();
        self.back.reset();
    }

    /// ⛔ **The six filters on `x`**, routed.
    fn filtered(
        &mut self,
        x: f64,
        sets: &[FilterSet; FILTERS],
        routing: usize,
        line: usize,
    ) -> f64 {
        match routing {
            1 => {
                // Parallel: each on the same signal, averaged over the ones that run.
                let mut sum = 0.0;
                let mut running = 0.0;
                for (state, set) in self.filters.iter_mut().zip(sets) {
                    if set.active() {
                        sum += state.process(x, set);
                        running += 1.0;
                    }
                }
                if running > 0.0 {
                    sum / running
                } else {
                    x
                }
            }
            2 => {
                // Per channel: the odd filters on line one, the even on line two.
                let mut signal = x;
                for (index, (state, set)) in self.filters.iter_mut().zip(sets).enumerate() {
                    if index % 2 == line && set.active() {
                        signal = state.process(signal, set);
                    }
                }
                signal
            }
            _ => {
                let mut signal = x;
                for (state, set) in self.filters.iter_mut().zip(sets) {
                    if set.active() {
                        signal = state.process(signal, set);
                    }
                }
                signal
            }
        }
    }

    /// ⛔ **The pitch shifter on `x`** — half a grain late.
    fn shifted(&mut self, x: f64, grain: f64) -> f64 {
        let mask = self.ring.len() - 1;
        self.ring[self.write & mask] = x;
        self.write = self.write.wrapping_add(1);
        self.shifter.read(&self.ring, self.write, grain)
    }

    /// ⛔ **The lo-fi on `x`**: held for `hold` frames (fractional), stepped to `quantum`.
    fn crushed(&mut self, x: f64, hold: f64, quantum: f64) -> f64 {
        let (held, phase) = self.crush;
        let next = phase + 1.0 / hold.max(1.0);
        if next >= 1.0 || phase == 0.0 {
            let stepped = if quantum > 0.0 {
                (x / quantum).round() * quantum
            } else {
                x
            };
            self.crush = (stepped, (next - next.floor()).max(1e-12));
            stepped
        } else {
            self.crush = (held, next);
            held
        }
    }
}

/// ⛔ **What the controls ask for this tick** — solved once a block, or once a tick while a
/// slot moves something.
#[derive(Clone, Copy, Debug)]
struct Settings {
    /// Each line's time, samples, the modulation in it.
    times: [f64; 2],
    /// Each line's feedback.
    feeds: [f64; 2],
    /// Where each line's return goes, `[to][from]`; `None` is each to itself.
    matrix: Option<[[f64; 2]; 2]>,
    /// Which line the input goes to: both, or the left or the right alone (ping-pong).
    ping: Option<usize>,
    /// Each line's polarity.
    flips: [f64; 2],
    /// The diffusion amount.
    diffusion: f64,
    /// The diffusers' size.
    diffusion_scale: f64,
    /// The cuts' corners.
    cuts: [f64; 2],
    /// The six filters, each line.
    filters: [[FilterSet; FILTERS]; 2],
    /// Whether any filter runs.
    filtering: bool,
    /// Their routing.
    filter_routing: usize,
    /// The filters on what is fed back only.
    feedback_only: bool,
    /// The loop's drive (one is off).
    drive: f64,
    /// The lo-fi's hold and step (a hold of one and a step of zero are off).
    crush: (f64, f64),
    /// The dynamics, `-1 ..= 1`.
    dynamics: f64,
    /// Each line's pitch, cents (zero is off), and whether it is after the loop.
    pitch: ([f64; 2], bool),
    /// The width.
    width: f64,
    /// The echoes' balance.
    balance: (f64, f64),
    /// The input's gain, each side.
    input: (f64, f64),
    /// The output's gain.
    output: f64,
    /// The taps.
    taps: taps::Layout,
    /// The Pre-Delay, samples.
    pre: f64,
    /// The chop: shape, depth, rate.
    chop: (usize, f64, f64),
    /// The smear amount.
    smear: f64,
    /// The tone, `-1 ..= 1`.
    tone: f64,
    /// The whole pattern fed back.
    feed_all: bool,
    /// Dry/wet.
    mix: f64,
    /// The duck, dB.
    duck_db: f64,
}

/// ⛔ **Every control as the matrix leaves it** (or as set, while no slot runs).
#[derive(Clone, Copy)]
struct View<'a> {
    /// The set values.
    params: &'a Params,
    /// The modulated ones, while a slot runs.
    effective: Option<&'a [f64]>,
}

impl View<'_> {
    /// A control's value.
    fn get(&self, index: usize) -> f64 {
        match self.effective {
            Some(values) => values.get(index).copied().unwrap_or(0.0),
            None => self.params.get(index),
        }
    }

    /// A selector's choice.
    fn index_at(&self, index: usize) -> usize {
        self.params.index_at(index)
    }

    /// A switch.
    fn on(&self, index: usize) -> bool {
        self.params.on(index)
    }
}

/// `Wavelyne Delay` — the clean tempo-synced digital delay.
pub(crate) struct Delay {
    /// Its controls.
    params: Params,
    /// The two lines.
    lines: [Line; 2],
    /// ⛔ What the ducker listens to — **shared**, because the ducking is a
    /// property of the source rather than of a side. Two duckers would move the
    /// image every time a vocal favoured one channel.
    ducker: Follower,
    /// The dynamics' detector, on the delay's input.
    dynamics: Follower,
    /// Each line's read head (the kit's: bent, faded or jumped).
    heads: [TimeHead; 2],
    /// The modulation's offset on each line's time last tick, samples — ramped from.
    offsets: [f64; 2],
    /// The matrix.
    modulation: Modulation,
    /// Every control as the matrix leaves it.
    effective: Vec<f64>,
    /// The taps a producer drew.
    drawn: Drawn,
    /// Whether a pattern or steps were handed over (a recipe line cannot carry them).
    custom: bool,
    /// The chop.
    chop: Chop,
    /// How long the input has been quiet, seconds.
    quiet_for: f64,
    /// The input's and the echoes' peaks this tick, for the matrix.
    peaks: [f64; 2],
    /// The rate it was prepared at.
    sample_rate: f64,
    /// ⛔ TASK-679C: **what its face reads live** — each line's time and feedback now, the duck,
    /// the peaks in and of the echoes, the freeze (`crate::devices::delay_readings`). ⚠ Written
    /// at the end of each block, never allocated.
    readings: [f32; READINGS],
    /// This block's input peak, its echoes' peak and the duck's deepest, for the readings.
    heard: (f64, f64, f64),
}

impl Delay {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: [Line::empty(), Line::empty()],
            ducker: Follower::new(Detection::Peak, 0.002, 0.15, 48_000.0),
            dynamics: Follower::new(Detection::Peak, 0.001, 0.08, 48_000.0),
            heads: [TimeHead::new(TIME_GLIDE_S), TimeHead::new(TIME_GLIDE_S)],
            offsets: [0.0; 2],
            modulation: Modulation::new(["relay/lfo1", "relay/lfo2", "relay/lfo3", "relay/lfo4"]),
            effective: Vec::new(),
            drawn: Drawn::default(),
            custom: false,
            chop: Chop::new(1),
            quiet_for: 0.0,
            peaks: [0.0; 2],
            sample_rate: 48_000.0,
            readings: [0.0; READINGS],
            heard: (0.0, 0.0, 0.0),
        }
    }

    /// ⛔ **The two lines' times the controls and the session ask for**, samples.
    ///
    /// ⚠ The sync setting reads the *session's* tempo, so a tempo change moves the delay
    /// without anybody touching the device. A device that cached a tempo would be the second
    /// opinion this avoids.
    fn times(&self, view: &View<'_>, tempo_bpm: f64) -> [f64; 2] {
        let beat = 60.0 / tempo_bpm.clamp(20.0, 400.0);
        let scale = view.get(SYNC_OFFSET) / 100.0;
        let seconds = |time: usize, sync: usize| {
            let beats = note_beats(view.index_at(sync));
            if beats > 0.0 {
                beat * beats * scale
            } else {
                view.get(time) / 1_000.0
            }
        };
        let max = self.lines[0].line.max_delay();
        let one = (seconds(TIME, SYNC) * self.sample_rate).clamp(1.0, max);
        let two = if view.on(LINK) {
            one * view.get(TIME_OFFSET) / 100.0
        } else {
            seconds(TIME2, SYNC2) * self.sample_rate
        };
        [one, two.clamp(1.0, max)]
    }

    /// ⛔ **Everything the controls ask for, solved.**
    #[allow(clippy::too_many_lines)]
    fn settings(&self, view: &View<'_>, context: &Context<'_>, muted: bool) -> Settings {
        let rate = self.sample_rate;
        let routing = view.index_at(ROUTING);
        let cross = view.get(CROSS_FEEDBACK) / 100.0;
        let (matrix, ping) = match routing {
            PING_PONG_LEFT => (Some(Routing::Crossed.matrix(0.0)), Some(0)),
            PING_PONG_RIGHT => (Some(Routing::Crossed.matrix(0.0)), Some(1)),
            0 if cross == 0.0 => (None, None),
            choice => (Some(Routing::from_choice(choice).matrix(cross)), None),
        };
        let pitch = view.get(PITCH);
        let cents = if pitch.abs() < 1e-9 {
            [0.0; 2]
        } else if view.on(MIRROR) {
            [pitch * 100.0, -pitch * 100.0]
        } else {
            [pitch * 100.0; 2]
        };
        let filters: [[FilterSet; FILTERS]; 2] = core::array::from_fn(|line| {
            core::array::from_fn(|index| {
                let at = |field: usize| FILTER_BASE + index * FILTER_FIELDS + field;
                FilterSet::solve(
                    &FilterControls {
                        kind: view.index_at(at(F_TYPE)),
                        style: view.index_at(at(F_STYLE)),
                        frequency: view.get(at(F_FREQUENCY)),
                        gain_db: view.get(at(F_GAIN)),
                        q: view.get(at(F_Q)),
                        slope: view.index_at(at(F_SLOPE)),
                        stereo: view.get(at(F_PAN)),
                    },
                    line,
                    rate,
                    muted,
                )
            })
        });
        let filtering = filters.iter().flatten().any(FilterSet::active);
        let lo_fi = view.get(LO_FI) / 100.0;
        let crush = if lo_fi > 0.0 {
            // ⛔ From a faint edge to wrecked: the rate down to a sixteenth, the bits to four.
            (
                1.0 + 15.0 * lo_fi * lo_fi,
                (1.0 - (16.0 - 12.0 * lo_fi)).exp2(),
            )
        } else {
            (1.0, 0.0)
        };
        let input_pan = view.get(INPUT_PAN) / 100.0;
        let input_gain = level::from_db(view.get(INPUT));
        let input = if input_pan == 0.0 {
            (input_gain, input_gain)
        } else {
            let (left, right) = level::balance_gains(input_pan);
            (left * input_gain, right * input_gain)
        };
        let chop_sync = note_beats(view.index_at(CHOP_SYNC));
        let chop_hz = if chop_sync > 0.0 {
            context.tempo_bpm.clamp(20.0, 400.0) / 60.0 / chop_sync
        } else {
            view.get(CHOP_RATE)
        };
        Settings {
            times: self.times(view, context.tempo_bpm),
            feeds: feedback_pair(
                view.get(FEEDBACK) / 100.0,
                view.get(FEEDBACK_BALANCE) / 100.0,
            ),
            matrix,
            ping,
            flips: polarity(view.index_at(POLARITY)),
            diffusion: view.get(DIFFUSION) / 100.0,
            diffusion_scale: size_scale(view.get(DIFFUSION_SIZE)),
            cuts: [view.get(LOW_CUT), view.get(HIGH_CUT)],
            filters,
            filtering,
            filter_routing: view.index_at(FILTER_ROUTING),
            feedback_only: view.index_at(FILTER_PLACE) == 1,
            drive: level::from_db(view.get(DRIVE)),
            crush,
            dynamics: view.get(DYNAMICS) / 100.0,
            pitch: (cents, view.index_at(PITCH_PLACE) == 1),
            width: view.get(WIDTH) / 100.0,
            balance: level::balance_gains(view.get(BALANCE) / 100.0),
            input,
            output: level::from_db(view.get(OUTPUT)),
            taps: taps::layout(
                view.index_at(TAPS),
                view.get(SPREAD) / 100.0,
                view.get(TAPER) / 100.0,
                view.get(TAP_WIDTH) / 100.0,
                &self.drawn,
            ),
            pre: view.get(PRE_DELAY) / 1_000.0 * rate,
            chop: (view.index_at(CHOP_SHAPE), view.get(CHOP) / 100.0, chop_hz),
            smear: view.get(SMEAR) / 100.0,
            tone: view.get(TONE) / 100.0,
            feed_all: view.index_at(TAP_FEEDBACK_MODE) == 1,
            mix: view.get(MIX) / 100.0,
            duck_db: view.get(DUCK),
        }
    }

    /// ⛔ **One tick's settings set on the lines** — the cuts, the diffusers, the taps' tone.
    fn apply(&mut self, set: &Settings) {
        let rate = self.sample_rate;
        let tone = set.tone;
        for line in &mut self.lines {
            line.low_cut.set(Band::high_pass(set.cuts[0], 0.707), rate);
            line.high_cut.set(Band::low_pass(set.cuts[1], 0.707), rate);
            line.diffuser.set(set.diffusion, set.diffusion_scale);
            line.smear.set(set.smear, 0.5);
            // ⛔ Tone: dark below the middle (a low-pass falling from 20 kHz), bright above (a
            // high-pass rising from 20 Hz), six octaves each way.
            if tone < 0.0 {
                line.tone
                    .set(Band::low_pass(20_000.0 * (6.0 * tone).exp2(), 0.707), rate);
            } else if tone > 0.0 {
                line.tone
                    .set(Band::high_pass(20.0 * (6.0 * tone).exp2(), 0.707), rate);
            }
        }
        let grain = self.grain();
        for (line, cents) in self.lines.iter_mut().zip(set.pitch.0) {
            line.shifter.tune(cents, grain);
        }
    }

    /// The pitch shifter's grain at the rate, samples.
    fn grain(&self) -> f64 {
        (GRAIN_S * self.sample_rate).floor()
    }
}

impl StockDevice for Delay {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let sample_rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = sample_rate;
        for line in &mut self.lines {
            line.prepare(sample_rate);
        }
        self.ducker = Follower::new(Detection::Peak, 0.002, 0.15, sample_rate);
        self.dynamics = Follower::new(Detection::Peak, 0.001, 0.08, sample_rate);
        for head in &mut self.heads {
            head.prepare(sample_rate);
        }
        self.modulation.prepare(sample_rate, COUNT);
        self.effective = vec![0.0; COUNT];
        self.settle();
    }

    fn settle(&mut self) {
        // ⚠ The tempo is the session's and arrives with the first block, so
        // the time is put where it is THEN rather than at a guessed 120.
        for head in &mut self.heads {
            head.reset();
        }
        self.offsets = [0.0; 2];
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⚠ A delay is not latency. The dry path through this device is
        // instantaneous; the wet path is late on purpose and the producer set
        // how late. Reporting the delay time here would make the graph pull
        // every other track back by it, which is the opposite of what is
        // wanted.
        0
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        self.ducker.reset();
        self.dynamics.reset();
        for head in &mut self.heads {
            head.reset();
        }
        self.offsets = [0.0; 2];
        self.modulation.reset();
        self.chop.reset();
        self.quiet_for = 0.0;
        self.peaks = [0.0; 2];
        self.readings = [0.0; READINGS];
        self.heard = (0.0, 0.0, 0.0);
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        match taps::parse(state) {
            Some((drawn, steps)) => {
                self.custom = drawn.count > 0 || steps.is_some();
                self.drawn = drawn;
                self.modulation.steps = steps.unwrap_or_else(mod_matrix::default_steps);
                true
            }
            None => false,
        }
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.custom.then_some("delayPattern")
    }

    fn process(&mut self, block: &mut Block<'_>) {
        let frames = block.frames();
        let context = block.context;
        let modulated = Modulation::active(&self.params, &LAYOUT);
        self.heard = (0.0, 0.0, 0.0);
        let mut last = [0.0_f64; 2];
        let mut feeds = [0.0_f64; 2];
        for note in block.notes {
            self.modulation.hear(note.message);
        }
        let mut start = 0;
        while start < frames {
            let length = if modulated {
                TICK.min(frames - start)
            } else {
                frames - start
            };
            let muted = self.params.on(OSCILLATION_MUTE) && self.quiet_for > MUTE_AFTER_S;
            // ── The settings, the matrix in them while a slot runs ──
            let set_by_hand = View {
                params: &self.params,
                effective: None,
            };
            let base_times = self.times(&set_by_hand, context.tempo_bpm);
            let set = if modulated {
                self.modulation.levels[LEVEL_INPUT] = self.peaks[0];
                self.modulation.levels[LEVEL_ECHOES] = self.peaks[1];
                self.modulation
                    .advance(&self.params, &LAYOUT, &context, start, length);
                let mut effective = core::mem::take(&mut self.effective);
                self.modulation.apply(
                    &self.params,
                    &LAYOUT,
                    self.params.spec().params,
                    &mut effective,
                );
                let set = self.settings(
                    &View {
                        params: &self.params,
                        effective: Some(&effective),
                    },
                    &context,
                    muted,
                );
                self.effective = effective;
                set
            } else {
                self.settings(&set_by_hand, &context, muted)
            };
            self.peaks = [0.0; 2];
            self.apply(&set);
            // ⛔ The heads aim at the times as SET (and glide there as the Time Change says);
            // the matrix's movement rides on top, ramped across the tick, so an LFO on the time
            // is a vibrato and not a glide.
            let change = TimeChange::from_choice(self.params.index_at(TIME_CHANGE));
            for (head, time) in self.heads.iter_mut().zip(base_times) {
                head.aim(time, change, false);
            }
            let targets = [set.times[0] - base_times[0], set.times[1] - base_times[1]];
            self.run(block, start, length, &set, targets);
            self.offsets = targets;
            feeds = set.feeds;
            last = [
                self.heads[0].now() + targets[0],
                self.heads[1].now() + targets[1],
            ];
            start += length;
        }
        // ⛔ TASK-679C: the face's readings, as this block left the device.
        let rate = self.sample_rate.max(1.0);
        let (input, echoes, duck) = self.heard;
        #[allow(clippy::cast_possible_truncation)]
        {
            self.readings = [
                (last[0].max(0.0) / rate) as f32,
                (last[1].max(0.0) / rate) as f32,
                feeds[0] as f32,
                feeds[1] as f32,
                duck as f32,
                input as f32,
                echoes as f32,
                if self.params.on(FREEZE) { 1.0 } else { 0.0 },
            ];
        }
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }
}

impl Delay {
    /// ⛔⛔ **`length` frames from `start`, at `set`.** The audio thread: nothing allocated.
    #[allow(clippy::too_many_lines)]
    fn run(
        &mut self,
        block: &mut Block<'_>,
        start: usize,
        length: usize,
        set: &Settings,
        targets: [f64; 2],
    ) {
        let rate = self.sample_rate;
        let freeze = self.params.on(FREEZE);
        let channels = self.params.index_at(CHANNELS_MODE);
        let diffuser_delay = self.lines[0].diffuser.delay();
        let smear_delay = if set.smear > 0.0 {
            self.lines[0].smear.delay()
        } else {
            0.0
        };
        let grain = self.grain();
        let shifting = set.pitch.0 != [0.0; 2];
        // ⚠ A slot moving a line's time this tick (or the last).
        let modulating = targets != [0.0; 2] || self.offsets != [0.0; 2];
        // ⛔ The shifter is half a grain late: the line is read that much sooner, and when the
        // shift is after the loop what goes round is held back by as much again.
        let pitch_latency = if shifting { grain / 2.0 + 2.0 } else { 0.0 };
        let max = self.lines[0].line.max_delay();
        self.ducker
            .set_times(0.002, self.params.get(DUCK_RELEASE) / 1_000.0, rate);
        #[allow(clippy::cast_precision_loss)]
        let ramp_step = 1.0 / length.max(1) as f64;
        let times = SatTimes::new(rate);
        let taps = set.taps;
        let extra = taps.count.saturating_sub(1);
        // ⛔ Each extra tap's pan as a mix of the two lines' reads: `mixes[tap][line][side]`. ⚠
        // At the centre a tap stays on its own line, exactly.
        let mut mixes = [[[1.0, 0.0], [0.0, 1.0]]; MAX_TAPS];
        for (tap, mix) in mixes.iter_mut().enumerate().take(extra) {
            let pan = taps.pan[tap];
            if pan != 0.0 {
                let (to_left, to_right) = level::pan_gains(pan);
                let (gl, gr) = (
                    to_left * core::f64::consts::SQRT_2,
                    to_right * core::f64::consts::SQRT_2,
                );
                let keep = 1.0 - pan.abs();
                *mix = [
                    [0.5 * (gl + keep), 0.5 * (gr - keep)],
                    [0.5 * (gl - keep), 0.5 * (gr + keep)],
                ];
            }
        }
        let [left, right] = &mut block.lanes;
        for (offset, index) in (start..start + length).enumerate() {
            let inputs = [left[index], right[index]];
            // ⚠ A NaN on the input must not become a ducker stuck at NaN.
            let loudest = inputs[0].abs().max(inputs[1].abs());
            let loudest = if loudest.is_finite() { loudest } else { 0.0 };
            self.peaks[0] = self.peaks[0].max(loudest);
            self.quiet_for = if loudest > 1e-4 {
                0.0
            } else {
                self.quiet_for + 1.0 / rate
            };
            // ⛔ **The ducker's envelope comes from the DRY input, not from the wet return** —
            // the difference between a delay that gets out of the way of a vocal and one that
            // ducks itself into silence. ⚠ From the louder side, so the ducking does not move
            // the image.
            let envelope = self.ducker.process(loudest);
            let duck = if set.duck_db > 0.0 {
                level::from_db(-set.duck_db * envelope.min(1.0))
            } else {
                1.0
            };
            self.heard.0 = self.heard.0.max(loudest);
            if set.duck_db > 0.0 {
                self.heard.2 = self.heard.2.max(set.duck_db * envelope.min(1.0));
            }
            // ── What goes in: the input level and pan, the channels, the dynamics ──
            let finite = |sample: f64| if sample.is_finite() { sample } else { 0.0 };
            let mut into = [finite(inputs[0]), finite(inputs[1])];
            if set.input != (1.0, 1.0) {
                into = [into[0] * set.input.0, into[1] * set.input.1];
            }
            into = match channels {
                MID_SIDE => [0.5 * (into[0] + into[1]), 0.5 * (into[0] - into[1])],
                MONO => [0.5 * (into[0] + into[1]); 2],
                _ => into,
            };
            if set.dynamics != 0.0 {
                let level = self.dynamics.process(into[0].abs().max(into[1].abs()));
                let level_db = level::to_db(level.max(1e-9));
                let gain_db = if set.dynamics > 0.0 {
                    // ⛔ Pumping: a fast compressor on the delay's input, no make-up.
                    gain_reduction_db(level_db, -30.0, 1.0 + 19.0 * set.dynamics, 6.0)
                } else if level_db < -40.0 {
                    // ⛔ Gating: under −40 dBFS pushed down, harder the further the knob goes.
                    ((level_db + 40.0) * 3.0 * -set.dynamics).max(-80.0)
                } else {
                    0.0
                };
                let gain = level::from_db(gain_db);
                into = [into[0] * gain, into[1] * gain];
            }
            if let Some(line) = set.ping {
                // ⛔ Ping-pong: the input summed into one line; the crossing does the rest.
                let mono = 0.5 * (into[0] + into[1]);
                into = [0.0; 2];
                into[line] = mono;
            }
            // ── Each line: read, smear, filter ──
            let mut wets = [0.0_f64; 2];
            let mut loops = [0.0_f64; 2];
            let mut tapped = [0.0_f64; 2];
            #[allow(clippy::cast_precision_loss)]
            let ramp = (offset + 1) as f64 * ramp_step;
            for (which, line) in self.lines.iter_mut().enumerate() {
                let (now, from, old) = self.heads[which].advance();
                let moved =
                    (targets[which] - self.offsets[which]).mul_add(ramp, self.offsets[which]);
                let time = (now + moved).clamp(1.0, max) - pitch_latency;
                if freeze {
                    // ⛔ Frozen: the loop is the line read whole, exactly a period on, and
                    // nothing new comes in (below).
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let whole = (time.round().max(2.0) - 1.0) as usize;
                    loops[which] = line.line.read_integer(whole);
                }
                // ⛔ **The sinc head, because a moving read is what a delay does.** The Lagrange
                // head is 45 dB accurate; on a time knob being dragged that is audible as a dull
                // sweep.
                //
                // ⛔⛔ **CRD6 — THE DIFFUSERS ARE IN THE LOOP, SO THEIR DELAY COMES OFF THE
                // LINE'S.** An all-pass at a Diffusion of zero is a pure delay of its own length:
                // every repeat came back 909 samples late and the error ADDED UP. The line is
                // read that much sooner (and one sample sooner for its own read-before-write),
                // so the repeats land on the grid with the diffusers at any setting. ⚠ A time
                // shorter than the diffusers themselves cannot be shortened by them: at a
                // Diffusion of zero it reads the line direct instead.
                let compensated = time - 1.0 - diffuser_delay;
                let [through, direct] = &mut line.sinc;
                // ⚠ While a slot moves the time the read's fraction changes every frame: the
                // Lagrange head then, its six weights solved a frame, never the sinc's sixty-four.
                let mut diffused = if modulating {
                    line.line
                        .read_kept(compensated.max(SHORTEST_READ), &mut line.moving)
                } else {
                    line.line
                        .read_sinc_kept(compensated.max(SHORTEST_READ), through)
                };
                if old > 0.0 {
                    // ⚠ A fade's old read, while it lasts.
                    let earlier =
                        (from + moved).clamp(1.0, max) - pitch_latency - 1.0 - diffuser_delay;
                    let leaving = line.line.read(earlier.max(SHORTEST_READ));
                    diffused = diffused.mul_add(1.0 - old, leaving * old);
                }
                diffused = line.diffuser.process(diffused);
                let mut wet = if compensated >= SHORTEST_READ || set.diffusion > 0.0 {
                    diffused
                } else if modulating {
                    line.line.read_kept(time - 1.0, &mut line.moving)
                } else {
                    line.line.read_sinc_kept(time - 1.0, direct)
                };
                // ── The cuts and the six filters: on the echoes, or on what goes round ──
                let mut fed = wet;
                let cut = line.low_cut.process(fed);
                fed = line.high_cut.process(cut);
                if set.filtering {
                    fed = line.filtered(fed, &set.filters[which], set.filter_routing, which);
                }
                if !set.feedback_only {
                    wet = fed;
                }
                // ── The lo-fi and the pitch, in the loop ──
                if set.crush != (1.0, 0.0) {
                    fed = line.crushed(fed, set.crush.0, set.crush.1);
                    if !set.feedback_only {
                        wet = fed;
                    }
                }
                if shifting {
                    let shifted = line.shifted(fed, grain);
                    if set.pitch.1 {
                        // ⚠ After the loop: what is heard shifted, what goes round held back
                        // by the shifter's latency so the loop stays on time.
                        line.back.write(fed);
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let late = pitch_latency.round() as usize;
                        fed = line.back.read_integer(late.saturating_sub(1));
                        wet = shifted;
                    } else {
                        fed = shifted;
                        wet = shifted;
                    }
                }
                wets[which] = wet;
                if !freeze {
                    loops[which] = fed;
                }
                // ── The taps before the last: raw reads of the line, smear-early ──
                if extra > 0 {
                    let span = (time + pitch_latency - set.pre).max(0.0);
                    let (reach, start) = if taps.drawn {
                        (time + pitch_latency, 0.0)
                    } else {
                        (span, set.pre)
                    };
                    for ((at, gain), mix) in taps.at.iter().zip(taps.gain).zip(&mixes).take(extra) {
                        let place = reach.mul_add(*at, start);
                        let back = (place - 1.0 - smear_delay - pitch_latency).max(2.0);
                        let read = line.line.read_hermite(back) * gain;
                        tapped[0] += read * mix[which][0];
                        tapped[1] += read * mix[which][1];
                    }
                }
            }
            self.peaks[1] = self.peaks[1].max(wets[0].abs()).max(wets[1].abs());
            self.heard.1 = self.heard.1.max(self.peaks[1]);
            // ── The tap pattern: the extra taps panned, smeared, joined by the last ──
            let mut heard = wets;
            if extra > 0 {
                let last = taps.gain[taps.count - 1];
                for (which, line) in self.lines.iter_mut().enumerate() {
                    // ⚠ The smear blurs the extra taps (read early by its own delay); the last
                    // tap — the line's time — stays a clean read.
                    let smeared = if set.smear > 0.0 {
                        line.smear.process(tapped[which])
                    } else {
                        tapped[which]
                    };
                    heard[which] = wets[which].mul_add(last, smeared);
                    if set.feed_all {
                        // ⛔ The whole pattern fed back, not the last tap alone.
                        loops[which] = loops[which].mul_add(last, tapped[which]);
                    }
                }
            }
            if set.tone != 0.0 {
                for (which, line) in self.lines.iter_mut().enumerate() {
                    heard[which] = line.tone.process(heard[which]);
                }
            }
            if set.chop.1 > 0.0 {
                let level = 0.5 * (into[0].abs() + into[1].abs());
                let gain = self
                    .chop
                    .advance(set.chop.0, set.chop.1, set.chop.2, level, rate);
                heard = [heard[0] * gain, heard[1] * gain];
            }
            // ── Back round: routed, bounded, driven, written ──
            for (which, line) in self.lines.iter_mut().enumerate() {
                if freeze {
                    // ⚠ Freeze holds what is there at unity — nothing new arrives, nothing is
                    // filtered again, so the loop neither decays nor darkens.
                    line.line.write(loops[which]);
                    continue;
                }
                // ⛔⛔ **Only what RECIRCULATES is bounded — CRD14.** The input is written as it
                // came — only a non-finite sample is written as silence — and only the fed-back
                // part, which is what can run away, goes through [`bound_feedback`].
                let recirculating = match set.matrix {
                    None => set.feeds[which] * loops[which],
                    Some(matrix) => {
                        matrix[which][0] * set.feeds[0] * loops[0]
                            + matrix[which][1] * set.feeds[1] * loops[1]
                    }
                };
                let mut written = into[which] + bound_feedback(recirculating);
                if set.drive > 1.0 {
                    // ⛔ Drive: the input and the loop pushed into the saturation together.
                    written = line
                        .sat
                        .process(written, SatKind::Classic, set.drive, &times);
                }
                line.line.write(flush_denormal(written));
            }
            // ── Out: the polarity, the channels back, width, balance, level, mix ──
            let mut wet = [heard[0] * set.flips[0], heard[1] * set.flips[1]];
            if set.flips == [1.0, 1.0] {
                wet = heard;
            }
            if channels == MID_SIDE {
                wet = [wet[0] + wet[1], wet[0] - wet[1]];
            }
            let (wide_left, wide_right) = widen(wet[0], wet[1], set.width);
            wet = [wide_left, wide_right];
            if set.balance != (1.0, 1.0) {
                wet = [wet[0] * set.balance.0, wet[1] * set.balance.1];
            }
            let mut out = [
                set.mix.mul_add(wet[0] * duck - inputs[0], inputs[0]),
                set.mix.mul_add(wet[1] * duck - inputs[1], inputs[1]),
            ];
            if set.output != 1.0 {
                out = [out[0] * set.output, out[1] * set.output];
            }
            left[index] = out[0];
            right[index] = out[1];
        }
    }
}

#[cfg(test)]
mod tests;
