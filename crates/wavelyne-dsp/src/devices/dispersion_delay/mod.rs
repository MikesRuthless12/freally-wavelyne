//! ⛔⛔ **`Wavelyne Dispersion Delay` — a dispersive all-pass ladder into a tape delay** (TASK-462,
//! FR-141; Freally Klaxon's plan, its FR-005–FR-008 and § 8, read in that plan's own folder).
//!
//! ▶ **A sound smeared in time by frequency, then echoed.** Up to 512 all-pass stages ([`design`])
//! delay each frequency by the amount the **dispersion curve** says — Down: the lows late, so a
//! click becomes a falling laser zap; Up: the highs late, a rising one — and a **feedback loop with
//! a limiter inside it** sends the result round again, each pass dispersed once more, so a zap
//! re-triggers into a spring. The **stereo offset** shifts the right channel's band (up to an
//! octave either way), so the two sides chirp apart. After the ladder a **tape delay**: 1 ms to 2 s,
//! wow and flutter, its repeats darkened, bumped and saturated on the way round.
//!
//! ## ⛔ Bounded, both loops
//!
//! - The ladder's output is limited (a soft knee, never past 0 dBFS) before it is heard or fed
//!   back, the feedback held to 98 %: a loop that can never run away (FR-007).
//! - The tape writes through a saturator that can never pass 1.5, and what is heard of the two is
//!   bounded again ([`crate::devices::bound_feedback`]): at 100 % repeats, under +3.5 dBFS (FR-005).
//!
//! ## ⛔ Glitch-free, whatever moves
//!
//! A control turned redesigns the stages (once a block, however many moved), and the stages GLIDE
//! to their new places on a fixed 32-sample grid — counted from the device's own sample count, so
//! the output never depends on how the host splits the stream. A stage the new count does not need
//! glides to Nyquist ([`design::Section::parked`]), where it turns nothing, and is let go there; a
//! stage it needs glides out from there. The tape's time slews like a capstan, so a swept Time
//! bends the pitch rather than clicking.
//!
//! ## ⛔ Its latency
//!
//! None: an all-pass is causal from its first sample, and the delay is the effect.

pub mod design;

use design::{Curve, Section, Shape, MAX_STAGES};

use crate::device::{Block, DeviceSpec, StockDevice, CHANNELS};
use crate::devices::{bound_feedback, Params, Smoothed, Wobble, DIVISIONS};

/// `Wavelyne Dispersion Delay`'s control indices.
pub(crate) mod controls {
    /// How many stages, 1 to 512.
    pub(crate) const STAGES: usize = 0;
    /// Linear, Per Octave or Bell.
    pub(crate) const CURVE: usize = 1;
    /// Down or Up.
    pub(crate) const DIRECTION: usize = 2;
    /// The band's low edge.
    pub(crate) const LOW: usize = 3;
    /// Its high edge.
    pub(crate) const HIGH: usize = 4;
    /// The ladder's feedback, in percent.
    pub(crate) const FEEDBACK: usize = 5;
    /// The ladder loop's low-pass, in hertz.
    pub(crate) const DAMPING: usize = 6;
    /// The right channel's band offset, in percent of an octave.
    pub(crate) const STEREO_OFFSET: usize = 7;
    /// The tape's time, in milliseconds.
    pub(crate) const TIME: usize = 8;
    /// Free, or a division.
    pub(crate) const SYNC: usize = 9;
    /// The tape's repeats, in percent.
    pub(crate) const ECHO_FEEDBACK: usize = 10;
    /// Wow, in percent.
    pub(crate) const WOW: usize = 11;
    /// Flutter, in percent.
    pub(crate) const FLUTTER: usize = 12;
    /// Each repeat's high-frequency loss, as a low-pass in hertz.
    pub(crate) const HF_LOSS: usize = 13;
    /// The tape's drive, in decibels.
    pub(crate) const SATURATION: usize = 14;
    /// The head bump, in decibels.
    pub(crate) const HEAD_BUMP: usize = 15;
    /// The right channel's extra time, in milliseconds.
    pub(crate) const SPREAD: usize = 16;
    /// How much of the echo is heard, in percent.
    pub(crate) const ECHO_MIX: usize = 17;
    /// Wet against dry, in percent.
    pub(crate) const MIX: usize = 18;
    /// The output, in decibels.
    pub(crate) const OUTPUT: usize = 19;
    /// How many controls it has.
    #[cfg(test)]
    pub(crate) const COUNT: usize = OUTPUT + 1;
}

/// The stages glide on a grid this many samples apart.
const GRID: u64 = 32;
/// Their glide's time constant, in seconds.
const GLIDE_S: f64 = 0.12;
/// The tape's time slews with this time constant, in seconds — the capstan finding its speed.
const SLEW_S: f64 = 0.05;
/// The longest the tape reaches, in seconds: Time, Spread and the wobble at its widest.
const LONGEST_S: f64 = 2.0 + 0.05 + 0.02;
/// ⚠ The wobble moves the read by this share of the time at its widest.
const WOBBLE_DEPTH: f64 = 0.004;
/// The ladder loop's own delay at 48 kHz, in samples — the least that keeps it causal.
const LOOP_SAMPLES: f64 = 32.0;
/// ⛔ The ceiling of the ladder's limiter — what it is heard at and fed back at, never more.
const CEILING: f64 = 1.0;
/// The tape saturator's ceiling.
const TAPE_CEILING: f64 = 1.5;
/// Below this a state is let go to zero, so a ringing tail never reaches the subnormals.
const FLUSH: f64 = 1e-30;

/// Where the limiter's knee starts, as a share of its ceiling.
const KNEE: f64 = 0.7;

/// ⛔ **The ladder's limiter**: the identity under 70 % of its ceiling, a tanh knee above it with a
/// continuous slope, never past the ceiling.
#[inline]
fn limit(x: f64) -> f64 {
    let knee = KNEE * CEILING;
    let room = CEILING - knee;
    let size = x.abs();
    if size <= knee {
        x
    } else {
        (room * ((size - knee) / room).tanh() + knee).copysign(x)
    }
}

/// ⛔ **The tape's saturator**: `drive` in, a tanh that can never pass [`TAPE_CEILING`], and the
/// drive taken back out so a quiet repeat keeps its level.
#[inline]
fn saturate(x: f64, drive: f64) -> f64 {
    (TAPE_CEILING * (drive * x / TAPE_CEILING).tanh() / drive).clamp(-TAPE_CEILING, TAPE_CEILING)
}

/// A sample that is not a number is silence.
#[inline]
fn sanitise(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

/// ⛔ **One stage, both channels**: each side's coefficients and states, side by side — so the
/// two chains walk one array together and the compiler can run them as a pair.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stage {
    /// `a1` of each side.
    a1: [f64; CHANNELS],
    /// `a2` of each side.
    a2: [f64; CHANNELS],
    /// The first state of each side.
    s1: [f64; CHANNELS],
    /// The second.
    s2: [f64; CHANNELS],
}

/// ⛔ **The two ladders**: up to 512 stages, in the order they are cascaded, and where each glides to.
///
/// ⚠ **In cascade order, and nothing in the list ever moves past another**, which is what keeps a
/// count change clean. The stages commute only at rest: moving one whose state is ringing to
/// another place in the chain is a click. So a stage the new design does not need narrows where
/// it is and is taken out (the rest close up behind it, still in order), and a stage it needs is
/// put on the end. ⚠ Each side is matched on its own (the right side's band is offset), so a
/// position may hold a stage at a different place in each — but both sides always run the same
/// number, which is what lets one array hold the two.
#[derive(Clone, Debug)]
struct Ladders {
    /// The stages, first to last.
    stages: [Stage; MAX_STAGES],
    /// Where each side of each glides to.
    goal: [[Section; CHANNELS]; MAX_STAGES],
    /// Whether each side of each is narrowing away, to be taken out when it gets there.
    dying: [[bool; CHANNELS]; MAX_STAGES],
    /// How many run.
    live: usize,
}

impl Ladders {
    /// Nothing running.
    fn new() -> Self {
        Self {
            stages: [Stage::default(); MAX_STAGES],
            goal: [[Section::parked(); CHANNELS]; MAX_STAGES],
            dying: [[false; CHANNELS]; MAX_STAGES],
            live: 0,
        }
    }

    /// Every state to zero.
    fn still(&mut self) {
        for stage in &mut self.stages {
            stage.s1 = [0.0; CHANNELS];
            stage.s2 = [0.0; CHANNELS];
        }
    }

    /// One side of one stage, as coefficients.
    fn section(&self, at: usize, side: usize) -> Section {
        Section {
            a1: self.stages[at].a1[side],
            a2: self.stages[at].a2[side],
        }
    }

    /// Set one side of one stage's coefficients.
    fn set(&mut self, at: usize, side: usize, section: Section) {
        self.stages[at].a1[side] = section.a1;
        self.stages[at].a2[side] = section.a2;
    }

    /// ⛔⛔ **A side's new design, handed to the stages that move least to reach it** — the audio
    /// thread may run this: arrays on the stack, an in-place sort.
    ///
    /// ▶ The running stages, by where they are now, are matched to the design's centres by rank
    /// (each design is in rising frequency), so a stage keeps its place in the band and glides only
    /// as far as the curve moved. ⚠ Fewer running than wanted: each is matched at its own rank and
    /// the design's other centres are BORN in place, at the narrowest radius
    /// ([`design::MAX_RADIUS`]), where a stage turns nothing but its own frequency — so starting
    /// one from silence is silent. More running than wanted: the unmatched narrow in place, and
    /// are taken out once there. Answers how many it put on the end.
    fn retarget(&mut self, side: usize, design: &[Section; MAX_STAGES], count: usize) -> usize {
        let running = self.live;
        let mut angles = [0.0_f64; MAX_STAGES];
        let mut ranked = [0_u16; MAX_STAGES];
        for (at, (slot, angle)) in ranked
            .iter_mut()
            .zip(angles.iter_mut())
            .enumerate()
            .take(running)
        {
            *slot = u16::try_from(at).unwrap_or(0);
            *angle = self.section(at, side).pole().1;
        }
        ranked[..running]
            .sort_unstable_by(|a, b| angles[usize::from(*a)].total_cmp(&angles[usize::from(*b)]));
        let at = |index: usize, of: usize, into: usize| -> usize {
            #[allow(clippy::cast_precision_loss)]
            let place = ((index as f64 + 0.5) * into as f64 / of as f64 - 0.5).round();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let place = place.max(0.0) as usize;
            place.min(into - 1)
        };
        if running >= count {
            let mut matched = [false; MAX_STAGES];
            for (j, target) in design.iter().enumerate().take(count) {
                let rank = at(j, count, running);
                matched[rank] = true;
                let position = usize::from(ranked[rank]);
                self.goal[position][side] = *target;
                self.dying[position][side] = false;
            }
            for (rank, matched) in matched.iter().enumerate().take(running) {
                if !matched {
                    let position = usize::from(ranked[rank]);
                    self.goal[position][side] = Section::at(design::MAX_RADIUS, angles[position]);
                    self.dying[position][side] = true;
                }
            }
            return 0;
        }
        let mut used = [false; MAX_STAGES];
        for (rank, position) in ranked.iter().enumerate().take(running) {
            let j = at(rank, running, count);
            used[j] = true;
            let position = usize::from(*position);
            self.goal[position][side] = design[j];
            self.dying[position][side] = false;
        }
        let mut added = 0;
        for (j, target) in design.iter().enumerate().take(count) {
            if used[j] {
                continue;
            }
            let position = running + added;
            let (_, angle) = target.pole();
            self.set(position, side, Section::at(design::MAX_RADIUS, angle));
            self.stages[position].s1[side] = 0.0;
            self.stages[position].s2[side] = 0.0;
            self.goal[position][side] = *target;
            self.dying[position][side] = false;
            added += 1;
        }
        added
    }

    /// ⛔ The stages that have narrowed away, taken out — each side closing up in order.
    fn bury(&mut self) {
        let mut kept = [0_usize; CHANNELS];
        for at in 0..self.live {
            for (side, kept) in kept.iter_mut().enumerate() {
                if self.dying[at][side] {
                    self.dying[at][side] = false;
                    continue;
                }
                let stage = self.stages[at];
                let to = &mut self.stages[*kept];
                to.a1[side] = stage.a1[side];
                to.a2[side] = stage.a2[side];
                to.s1[side] = stage.s1[side];
                to.s2[side] = stage.s2[side];
                self.goal[*kept][side] = self.goal[at][side];
                *kept += 1;
            }
        }
        // ⚠ Both sides lose the same number — each was matched against the same count.
        self.live = kept[0].min(kept[1]);
    }

    /// ⛔ **One sample through every stage, both sides at once.** ⚠ Each stage is the transposed
    /// direct form of `(a2 + a1 z⁻¹ + z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)`, one multiply and one add from
    /// its input to its output; written out rather than `mul_add`, which without the FMA
    /// instructions is a library call — six a stage, and the cost of the whole ladder.
    #[inline]
    fn run(&mut self, input: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let mut x = input;
        for stage in &mut self.stages[..self.live] {
            let out = [
                stage.a2[0] * x[0] + stage.s1[0],
                stage.a2[1] * x[1] + stage.s1[1],
            ];
            stage.s1 = [
                stage.a1[0] * (x[0] - out[0]) + stage.s2[0],
                stage.a1[1] * (x[1] - out[1]) + stage.s2[1],
            ];
            stage.s2 = [x[0] - stage.a2[0] * out[0], x[1] - stage.a2[1] * out[1]];
            x = out;
        }
        x
    }
}

/// ⛔ **One channel's tape**: its line, written through the saturator, read by a four-point Hermite.
#[derive(Clone, Debug, Default)]
struct Tape {
    /// The line, a power of two long.
    line: Vec<f64>,
    /// Where it is written next.
    write: usize,
    /// The time it reads at now, in samples, slewing.
    time: f64,
    /// What came back last, filtered, for the next write.
    back: f64,
    /// The HF loss's state.
    loss: f64,
    /// The head bump's two states.
    bump: [f64; 2],
    /// Where it read last, in samples — what the tests see the wobble move.
    reading: f64,
}

impl Tape {
    /// A line able to hold `samples`.
    fn sized(samples: usize) -> Self {
        Self {
            line: vec![0.0; samples.max(8).next_power_of_two()],
            ..Self::default()
        }
    }

    /// Empty.
    fn still(&mut self) {
        self.line.fill(0.0);
        self.write = 0;
        self.back = 0.0;
        self.loss = 0.0;
        self.bump = [0.0; 2];
    }

    /// ⛔ What was written `delay` samples ago, by a four-point Hermite — read before this sample
    /// is written, so the newest in the line is one sample old.
    #[inline]
    fn read(&mut self, delay: f64) -> f64 {
        self.reading = delay;
        let length = self.line.len();
        let mask = length - 1;
        #[allow(clippy::cast_precision_loss)]
        let delay = (delay - 1.0).clamp(1.0, (length - 4) as f64);
        let whole = delay.floor();
        let t = delay - whole;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let back = whole as usize;
        let at = |behind: usize| self.line[(self.write + length - behind) & mask];
        // ⚠ `y1` is `back` behind the head, `y2` one further into the past.
        let (y0, y1, y2, y3) = (at(back - 1), at(back), at(back + 1), at(back + 2));
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + y1
    }

    /// Write one sample at the head and move it on.
    #[inline]
    fn push(&mut self, sample: f64) {
        self.write = (self.write + 1) & (self.line.len() - 1);
        self.line[self.write] = sample;
    }
}

/// `Wavelyne Dispersion Delay`.
pub(crate) struct DispersionDelay {
    params: Params,
    rate: f64,
    /// The two ladders. ⚠ Boxed: 64 kB, built once, never on the audio thread.
    ladders: Box<Ladders>,
    /// Whether a control has moved since the stages were designed.
    dirty: bool,
    /// Whether the stages are still gliding.
    moving: bool,
    /// The glide's pole on the grid.
    glide: f64,
    /// The sample count, for the grid.
    clock: u64,
    /// The ladder loop's delay lines, one a channel.
    loops: [Vec<f64>; CHANNELS],
    /// Where each loop is written.
    loop_write: usize,
    /// The ladder loop's own delay, in samples.
    loop_delay: usize,
    /// The ladder loop's damping states.
    damp: [f64; CHANNELS],
    /// The ladder loop's DC blockers: last input, last output.
    blocker: [(f64, f64); CHANNELS],
    /// The tapes.
    tapes: [Tape; CHANNELS],
    /// The tape's transport.
    wobble: Wobble,
    /// Mix, gliding.
    mix: Smoothed,
    /// The echo's level, gliding.
    echo: Smoothed,
    /// Output, gliding.
    output: Smoothed,
    /// The meter's `L·R`, `L²`, `R²`.
    meter: [f64; 3],
    /// The meter's pole.
    meter_pole: f64,
}

/// ⛔ **The two channels' shapes, from the controls** — the right one's band moved by the stereo
/// offset, up to an octave either way.
pub fn shapes_of(values: &[f64]) -> [Shape; CHANNELS] {
    let get = |index: usize| values.get(index).copied().unwrap_or(0.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let curve = Curve::at(get(controls::CURVE).round().max(0.0) as usize);
    let down = get(controls::DIRECTION) < 0.5;
    let low = get(controls::LOW);
    let high = get(controls::HIGH).max(low * 1.19);
    let shift = (get(controls::STEREO_OFFSET) / 100.0).exp2();
    let left = Shape {
        curve,
        down,
        low_hz: low,
        high_hz: high,
    };
    let right = Shape {
        low_hz: low * shift,
        high_hz: high * shift,
        ..left
    };
    [left, right]
}

/// ⛔⛔ **The curve the face draws** — each channel's group delay at each of `points` (hertz), in
/// milliseconds, from the stages these controls design: the same [`design::design`] the audio
/// runs, so the picture is the sound. ⚠ Allocates; off the audio thread.
#[must_use]
pub fn dispersion_curve(values: &[f64], rate: f64, points: &[f64]) -> [Vec<f64>; CHANNELS] {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = (values
        .get(controls::STAGES)
        .copied()
        .unwrap_or(1.0)
        .round()
        .max(1.0) as usize)
        .min(MAX_STAGES);
    let mut sections = Box::new([Section::default(); MAX_STAGES]);
    shapes_of(values).map(|shape| {
        design::design(&shape, count, rate, &mut sections);
        points
            .iter()
            .map(|hz| design::group_delay(&sections[..count], *hz, rate) * 1_000.0 / rate)
            .collect()
    })
}

impl DispersionDelay {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let mut device = Self {
            params: Params::new(spec),
            rate: 48_000.0,
            ladders: Box::new(Ladders::new()),
            dirty: true,
            moving: false,
            glide: 0.0,
            clock: 0,
            loops: [Vec::new(), Vec::new()],
            loop_write: 0,
            loop_delay: 32,
            damp: [0.0; CHANNELS],
            blocker: [(0.0, 0.0); CHANNELS],
            tapes: [Tape::default(), Tape::default()],
            wobble: Wobble::default(),
            mix: Smoothed::glide(0.5),
            echo: Smoothed::glide(0.35),
            output: Smoothed::glide(1.0),
            meter: [0.0; 3],
            meter_pole: 0.0,
        };
        device.prepare(48_000.0, 512);
        device
    }

    /// ⛔ **The stages, designed again for the controls as they stand** — the goals only; the
    /// stages glide there ([`Ladders::retarget`]). ⚠ The audio thread may run this: arithmetic and
    /// the stack.
    fn redesign(&mut self) {
        let mut values = [0.0; controls::OUTPUT + 1];
        for (slot, index) in values.iter_mut().zip(0..) {
            *slot = self.params.get(index);
        }
        let count = self.params.index_at(controls::STAGES).clamp(1, MAX_STAGES);
        let shapes = shapes_of(&values);
        let mut sections = [Section::default(); MAX_STAGES];
        let mut added = [0; CHANNELS];
        for (side, shape) in shapes.iter().enumerate() {
            design::design(shape, count, self.rate, &mut sections);
            added[side] = self.ladders.retarget(side, &sections, count);
        }
        self.ladders.live += added[0].min(added[1]);
        self.dirty = false;
        self.moving = true;
    }

    /// The stages at their goals, now — a build or a recall, never a knob being turned.
    fn arrive(&mut self) {
        let ladders = &mut *self.ladders;
        for at in 0..ladders.live {
            for side in 0..CHANNELS {
                let goal = ladders.goal[at][side];
                ladders.set(at, side, goal);
            }
        }
        ladders.bury();
        self.moving = false;
    }

    /// ⛔ One step of the glide, on the grid; and the stages narrowing away taken out once there.
    fn glide_on(&mut self) {
        let pole = self.glide;
        let mut still = true;
        let ladders = &mut *self.ladders;
        for at in 0..ladders.live {
            for side in 0..CHANNELS {
                let goal = ladders.goal[at][side];
                let stage = &mut ladders.stages[at];
                let (a1, a2) = (&mut stage.a1[side], &mut stage.a2[side]);
                *a1 = pole * (*a1 - goal.a1) + goal.a1;
                *a2 = pole * (*a2 - goal.a2) + goal.a2;
                if (*a1 - goal.a1).abs() > 1e-9 || (*a2 - goal.a2).abs() > 1e-9 {
                    still = false;
                } else {
                    *a1 = goal.a1;
                    *a2 = goal.a2;
                }
            }
        }
        if still {
            ladders.bury();
            self.moving = false;
        }
    }

    /// ⛔ Every state that has rung down past hearing, to zero.
    fn flush(&mut self) {
        let live = self.ladders.live;
        for stage in &mut self.ladders.stages[..live] {
            for state in stage.s1.iter_mut().chain(stage.s2.iter_mut()) {
                if state.abs() < FLUSH {
                    *state = 0.0;
                }
            }
        }
    }

    /// The tape's time now, in samples, for `tempo`.
    fn tape_samples(&self, tempo: f64) -> f64 {
        let sync = self
            .params
            .index_at(controls::SYNC)
            .min(DIVISIONS.len() - 1);
        let seconds = if sync == 0 {
            self.params.get(controls::TIME) / 1_000.0
        } else {
            DIVISIONS[sync] * 60.0 / tempo.max(1.0)
        };
        seconds.clamp(0.001, 2.0) * self.rate
    }

    /// The correlation the meter heard.
    fn measured(&self) -> f64 {
        let [cross, left, right] = self.meter;
        let power = (left * right).sqrt();
        if power < 1e-12 {
            0.0
        } else {
            (cross / power).clamp(-1.0, 1.0)
        }
    }

    /// The smoothed controls' goals.
    fn aim(&mut self) {
        self.mix.set(self.params.get(controls::MIX) / 100.0);
        self.echo.set(self.params.get(controls::ECHO_MIX) / 100.0);
        self.output
            .set(crate::level::from_db(self.params.get(controls::OUTPUT)));
    }
}

impl StockDevice for DispersionDelay {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        self.rate = crate::devices::usable_rate(sample_rate);
        #[allow(clippy::cast_precision_loss)]
        let grid = GRID as f64;
        self.glide = (-grid / (GLIDE_S * self.rate)).exp();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.loop_delay = (LOOP_SAMPLES * self.rate / 48_000.0)
                .round()
                .max(LOOP_SAMPLES) as usize;
            let longest = (LONGEST_S * self.rate).ceil() as usize + 8;
            self.tapes = [Tape::sized(longest), Tape::sized(longest)];
        }
        let loop_length = (self.loop_delay + 2).next_power_of_two();
        self.loops = [vec![0.0; loop_length], vec![0.0; loop_length]];
        self.meter_pole = crate::filter::time_coefficient(0.05, self.rate);
        for smoothed in [&mut self.mix, &mut self.echo, &mut self.output] {
            smoothed.prepare(self.rate);
        }
        self.redesign();
        self.arrive();
        self.aim();
        self.settle_levels();
        self.reset();
    }

    fn settle(&mut self) {
        if self.dirty {
            self.redesign();
        }
        self.arrive();
        self.aim();
        self.settle_levels();
        let time = self.tape_samples(120.0);
        for tape in &mut self.tapes {
            tape.time = time;
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
        self.dirty = true;
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn correlation(&self) -> Option<f64> {
        Some(self.measured())
    }

    fn reset(&mut self) {
        self.ladders.still();
        for line in &mut self.loops {
            line.fill(0.0);
        }
        self.loop_write = 0;
        self.damp = [0.0; CHANNELS];
        self.blocker = [(0.0, 0.0); CHANNELS];
        let time = self.tape_samples(120.0);
        for tape in &mut self.tapes {
            tape.still();
            tape.time = time;
        }
        self.wobble.reset();
        self.meter = [0.0; 3];
        self.clock = 0;
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.dirty {
            self.redesign();
        }
        self.aim();
        let frames = block.frames();
        let tempo = block.context.tempo_bpm;
        let feedback = (self.params.get(controls::FEEDBACK) / 100.0).clamp(0.0, 0.98);
        let damp_pole =
            (-core::f64::consts::TAU * self.params.get(controls::DAMPING) / self.rate).exp();
        let block_pole = (-core::f64::consts::TAU * 10.0 / self.rate).exp();
        let repeats = (self.params.get(controls::ECHO_FEEDBACK) / 100.0).clamp(0.0, 1.0);
        let wow = self.params.get(controls::WOW) / 100.0;
        let flutter = self.params.get(controls::FLUTTER) / 100.0;
        let loss_pole =
            (-core::f64::consts::TAU * self.params.get(controls::HF_LOSS) / self.rate).exp();
        let drive = crate::level::from_db(self.params.get(controls::SATURATION));
        // ⛔ The head bump: a resonant low boost at 100 Hz, `HEAD_BUMP` decibels at its peak.
        let bump = crate::level::from_db(self.params.get(controls::HEAD_BUMP)) - 1.0;
        let bump_f = 2.0 * (core::f64::consts::PI * 100.0 / self.rate).sin();
        let spread = self.params.get(controls::SPREAD) / 1_000.0 * self.rate;
        let base = self.tape_samples(tempo);
        let times = [base, (base + spread).min(LONGEST_S * self.rate - 8.0)];
        let slew = 1.0 - crate::filter::time_coefficient(SLEW_S, self.rate);
        let mask = self.loops[0].len() - 1;
        let [left, right] = &mut block.lanes;
        for n in 0..frames {
            if self.clock.is_multiple_of(GRID) {
                if self.moving {
                    self.glide_on();
                }
                if self.clock.is_multiple_of(GRID * 8) {
                    self.flush();
                }
            }
            self.clock += 1;
            let dry = [sanitise(left[n]), sanitise(right[n])];

            // ── The ladder, its loop bounded ────────────────────────────────────────────────
            let read_at = (self.loop_write + mask + 1 - self.loop_delay) & mask;
            let fed = [
                dry[0] + feedback * self.loops[0][read_at],
                dry[1] + feedback * self.loops[1][read_at],
            ];
            let dispersed = self.ladders.run(fed);
            let heard = [limit(dispersed[0]), limit(dispersed[1])];
            self.loop_write = (self.loop_write + 1) & mask;
            for (channel, &value) in heard.iter().enumerate() {
                // ⚠ A DC blocker and the damping, so a loop at 98 % cannot sit on an offset.
                let (last_in, last_out) = self.blocker[channel];
                let blocked = block_pole * last_out + (value - last_in);
                self.blocker[channel] = (value, if blocked.abs() < FLUSH { 0.0 } else { blocked });
                let damped = damp_pole * (self.damp[channel] - blocked) + blocked;
                self.damp[channel] = if damped.abs() < FLUSH { 0.0 } else { damped };
                self.loops[channel][self.loop_write] = self.damp[channel];
            }

            // ── The tape ────────────────────────────────────────────────────────────────────
            let wobble = self.wobble.advance(wow, flutter, self.rate);
            let mut echoed = [0.0; CHANNELS];
            for channel in 0..CHANNELS {
                let tape = &mut self.tapes[channel];
                tape.time = slew * (times[channel] - tape.time) + tape.time;
                let delay = tape.time * (WOBBLE_DEPTH * wobble + 1.0);
                let read = tape.read(delay);
                echoed[channel] = read;
                // ⚠ What goes round: darkened, bumped, then written through the saturator.
                tape.loss = loss_pole * (tape.loss - read) + read;
                let [low, band] = tape.bump;
                let high = tape.loss - low - band;
                let band = bump_f * high + band;
                let low = bump_f * band + low;
                tape.bump = [
                    if low.abs() < FLUSH { 0.0 } else { low },
                    if band.abs() < FLUSH { 0.0 } else { band },
                ];
                tape.back = bump * band + tape.loss;
                let written = saturate(heard[channel] + repeats * tape.back, drive);
                tape.push(if written.abs() < FLUSH { 0.0 } else { written });
            }

            // ── What is heard ───────────────────────────────────────────────────────────────
            let mix = self.mix.advance();
            let echo = self.echo.advance();
            let output = self.output.advance();
            let mut out = [0.0; CHANNELS];
            for channel in 0..CHANNELS {
                let wet = bound_feedback(echo * echoed[channel] + heard[channel]);
                out[channel] = (mix * (wet - dry[channel]) + dry[channel]) * output;
            }
            left[n] = out[0];
            right[n] = out[1];
            let pole = self.meter_pole;
            self.meter[0] = pole * (self.meter[0] - out[0] * out[1]) + out[0] * out[1];
            self.meter[1] = pole * (self.meter[1] - out[0] * out[0]) + out[0] * out[0];
            self.meter[2] = pole * (self.meter[2] - out[1] * out[1]) + out[1] * out[1];
        }
    }
}

impl DispersionDelay {
    /// The smoothed controls at their goals, now.
    fn settle_levels(&mut self) {
        self.mix.jump(self.params.get(controls::MIX) / 100.0);
        self.echo.jump(self.params.get(controls::ECHO_MIX) / 100.0);
        self.output
            .jump(crate::level::from_db(self.params.get(controls::OUTPUT)));
    }
}

#[cfg(test)]
mod tests;
