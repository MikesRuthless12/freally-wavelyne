//! ⛔⛔ **The echoes' kit — written once for `Wavelyne Tape Echo` and `Wavelyne Delay`**
//! (TASK-642).
//!
//! ▶ Both devices grew the same parts at once: a Sync selector reaching 1/64 with dotted and
//! triplet values, a choice of how a time change sounds, the saturation types, a wobble, a
//! size you can turn on the diffuser, the stereo stages and the feedback routings. Two copies
//! would be two answers to what a dotted sixteenth is, found by putting both on one track —
//! *never two of the same*. So they are here, and each device holds the parts it needs.
//!
//! - [`NOTE_BEATS`] — every Sync choice's length in beats: [`DIVISIONS`](crate::devices::DIVISIONS) first, unchanged, then
//!   the values TASK-642 added, so a project saved before them recalls the same note.
//! - [`TimeHead`] — where a read head is, and how it moves when its time does: bent like tape,
//!   faded like a clean digital unit, or jumped on purpose ([`TimeChange`]).
//! - [`Saturator`] — the nine saturation types ([`SatKind`]), small signals at unity.
//! - [`WobbleLfo`] — six shapes, the random ones seeded.
//! - [`Memory`] — a line that can run at a half, a quarter or an eighth of the rate, with its
//!   guard filters: a time multiplier that drops what is already in it by octaves.
//! - [`Diffuser`] — four all-passes whose size can be turned, at whole-sample lengths.
//! - [`widen`], [`POLARITY`], [`Routing`], [`feedback_pair`], [`auto_gain`].

use crate::delay::{AllPass, DelayLine};
use crate::devices::Smoothed;
use crate::filter::{flush_denormal, Cascade, Shape};
use crate::rng;
use crate::shaper::{Curve, Shaper};

/// ⛔ **Every Sync choice's length in beats** (a beat is a quarter note), in the selectors'
/// order. Index 0 is Free.
///
/// ⚠ **The first eight are [`DIVISIONS`](crate::devices::DIVISIONS)**, unchanged, because a project stores a choice by
/// its index: an old project's 1/8 is still 1/8. TASK-642's values follow, appended —
/// `the_first_eight_note_values_are_the_shared_divisions` holds both.
pub(crate) const NOTE_BEATS: [f64; 20] = [
    0.0,
    0.25,
    1.0 / 3.0,
    0.5,
    2.0 / 3.0,
    1.0,
    2.0,
    4.0,
    // 1/64T, 1/64, 1/32T, 1/64D
    1.0 / 24.0,
    1.0 / 16.0,
    1.0 / 12.0,
    3.0 / 32.0,
    // 1/32, 1/16T, 1/32D, 1/16D
    1.0 / 8.0,
    1.0 / 6.0,
    3.0 / 16.0,
    3.0 / 8.0,
    // 1/8D, 1/2T, 1/4D, 1/2D
    3.0 / 4.0,
    4.0 / 3.0,
    3.0 / 2.0,
    3.0,
];

/// The labels TASK-642 appended to a Sync selector, in [`NOTE_BEATS`]' order after the first
/// eight. ⚠ The registry spells each device's whole list; this is what both lists end with (the
/// tests hold them together).
#[cfg(test)]
pub(crate) const NOTE_EXTENSION: [&str; 12] = [
    "1/64T", "1/64", "1/32T", "1/64D", "1/32", "1/16T", "1/32D", "1/16D", "1/8D", "1/2T", "1/4D",
    "1/2D",
];

/// ⛔ **A Sync choice's length in beats** — zero for Free and for a choice not in the table.
pub(crate) fn note_beats(choice: usize) -> f64 {
    NOTE_BEATS.get(choice).copied().unwrap_or(0.0)
}

/// ⛔ **The time a Sync choice and a free time ask for, in seconds**, at `tempo_bpm`.
///
/// ⚠ The tempo is the session's, read every block, so a tempo change moves a synced echo
/// without anybody touching the device; clamped to 20–400 bpm, the range a session runs at.
pub(crate) fn note_seconds(choice: usize, free_ms: f64, tempo_bpm: f64) -> f64 {
    let beats = note_beats(choice);
    if beats <= 0.0 {
        free_ms / 1_000.0
    } else {
        beats * 60.0 / tempo_bpm.clamp(20.0, 400.0)
    }
}

/// ⛔ **How a moved time sounds.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TimeChange {
    /// The read glides to the new time, bending the pitch the way tape does.
    #[default]
    Bend,
    /// The old read fades out as the new one fades in: no pitch, no click.
    Fade,
    /// The read jumps, glitching on purpose (a memory unit's own sound).
    Jump,
}

impl TimeChange {
    /// The Time Change selector's choice.
    pub(crate) const fn from_choice(choice: usize) -> Self {
        match choice {
            1 => Self::Fade,
            2 => Self::Jump,
            _ => Self::Bend,
        }
    }
}

/// ⛔ How long a fade between two read positions takes, in seconds.
pub(crate) const FADE_S: f64 = 0.03;

/// ⛔⛔ **A read head's position, in samples, and how it moves.**
///
/// ▶ Aimed once a block ([`Self::aim`]) and advanced once a frame ([`Self::advance`]), which
/// answers where to read and, while a fade runs, where the old read still is and how much of
/// it is left. ⚠ The first aim after [`Self::prepare`] or [`Self::reset`] lands at once: the
/// session's tempo arrives with the first block, so the head starts where it belongs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TimeHead {
    /// Where the head is (a bend glides it; a fade or a jump puts it there).
    glide: Smoothed,
    /// Where the fade's old read is.
    from: f64,
    /// How far the fade has run, `0.0 ..= 1.0`; `1.0` is no fade.
    fade: f64,
    /// The fade's step a sample.
    step: f64,
    /// Whether the next aim lands rather than moves.
    fresh: bool,
}

impl TimeHead {
    /// A head whose bend reaches 63 % of a move in `glide_s`.
    pub(crate) fn new(glide_s: f64) -> Self {
        Self {
            glide: Smoothed::seconds(1.0, glide_s),
            from: 1.0,
            fade: 1.0,
            step: 1.0 / (FADE_S * 48_000.0),
            fresh: true,
        }
    }

    /// Solve for `sample_rate`.
    pub(crate) fn prepare(&mut self, sample_rate: f64) {
        self.glide.prepare(sample_rate);
        self.step = 1.0 / (FADE_S * sample_rate.max(1.0));
        self.reset();
    }

    /// Land at the next aim.
    pub(crate) fn reset(&mut self) {
        self.fresh = true;
        self.fade = 1.0;
    }

    /// Where it is now, a fade's old read aside.
    pub(crate) const fn now(&self) -> f64 {
        self.glide.now()
    }

    /// ⛔ **Aim at `target` samples**, once a block, the way `change` says — or by a fade
    /// whatever it says when `crossfade` (a Sync choice changed: a note value crossfades
    /// rather than bends).
    pub(crate) fn aim(&mut self, target: f64, change: TimeChange, crossfade: bool) {
        if self.fresh {
            self.glide.jump(target);
            self.fade = 1.0;
            self.fresh = false;
            return;
        }
        let now = self.glide.now();
        match change {
            TimeChange::Jump if !crossfade => {
                self.glide.jump(target);
                self.fade = 1.0;
            }
            TimeChange::Bend if !crossfade => self.glide.set(target),
            _ => {
                if (target - now).abs() > 0.5 {
                    // ⚠ A fade from where the head is heard now: the old read while one is
                    // still running, else the head itself.
                    self.from = if self.fade < 0.5 { self.from } else { now };
                    self.glide.jump(target);
                    self.fade = 0.0;
                } else {
                    self.glide.jump(target);
                }
            }
        }
    }

    /// ⛔ **One frame on**: the read position, the old read's position, and how much of the
    /// old read is heard (`0.0` when no fade runs).
    pub(crate) fn advance(&mut self) -> (f64, f64, f64) {
        let now = self.glide.advance();
        if self.fade >= 1.0 {
            return (now, now, 0.0);
        }
        self.fade = (self.fade + self.step).min(1.0);
        // ⚠ A raised cosine: the two weights always sum to one.
        let old = 0.5 * (1.0 + (core::f64::consts::PI * self.fade).cos());
        (now, self.from, old)
    }
}

/// ⛔ **The saturation types** — the nine a style editor offers, and one the device keeps for
/// its own machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SatKind {
    /// No saturation at all.
    #[default]
    Clean,
    /// Odd harmonics and the treble squashed as the level rises.
    Tape,
    /// A soft, asymmetric curve: even harmonics too.
    Warm,
    /// A compressor that pumps, then a soft knee.
    Pumping,
    /// A hard, biased clip: grit.
    Dirty,
    /// A limiter whose threshold the drive lowers, and a hard ceiling.
    HardLimit,
    /// A limiter with a soft ceiling.
    SoftLimit,
    /// A limiter that darkens what it limits.
    WarmLimit,
    /// A limiter that listens to the lows and lets the highs past.
    BrightLimit,
    /// ⚠ **Not on any menu**: the plain `tanh` `Wavelyne Tape Echo`'s own machine always ran.
    Classic,
}

/// The nine a Saturation Type selector offers after its first choice (the style's own).
pub(crate) const SAT_KINDS: [SatKind; 9] = [
    SatKind::Clean,
    SatKind::Tape,
    SatKind::Warm,
    SatKind::Pumping,
    SatKind::Dirty,
    SatKind::HardLimit,
    SatKind::SoftLimit,
    SatKind::WarmLimit,
    SatKind::BrightLimit,
];

/// ⛔ **A saturator's time constants, solved for a rate once a block.**
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SatTimes {
    /// A detector's fall a sample, 60 ms.
    fast: f64,
    /// A detector's fall a sample, 300 ms (a pump).
    slow: f64,
    /// The rise of the pump's detector a sample, 3 ms.
    rise: f64,
    /// A one-pole's coefficient at 2 kHz.
    split: f64,
    /// The rate, for the tape's moving treble corner.
    rate: f64,
}

impl SatTimes {
    /// Solved for `sample_rate`.
    pub(crate) fn new(sample_rate: f64) -> Self {
        let rate = sample_rate.max(1.0);
        let fall = |seconds: f64| (-1.0 / (seconds * rate)).exp();
        Self {
            fast: fall(0.06),
            slow: fall(0.3),
            rise: 1.0 - fall(0.003),
            split: (-core::f64::consts::TAU * 2_000.0 / rate).exp(),
            rate,
        }
    }
}

/// ⛔⛔ **One channel's saturator.** ⚠ Every type passes a small signal at unity, so a drive
/// changes the character and not the level; and silence in is exactly silence out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Saturator {
    /// The antiderivative-anti-aliased curve.
    shaper: Shaper,
    /// The detector.
    level: f64,
    /// A one-pole's memory.
    low: f64,
}

impl Default for Saturator {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the warm curve is biased.
const WARM_BIAS: f64 = 0.25;
/// Where the dirty clip is biased.
const DIRTY_BIAS: f64 = 0.15;

impl Saturator {
    /// An empty one.
    pub(crate) fn new() -> Self {
        Self {
            shaper: Shaper::new(Curve::Tanh),
            level: 0.0,
            low: 0.0,
        }
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        self.shaper.reset();
        self.level = 0.0;
        self.low = 0.0;
    }

    /// The curve through the shaper, its bias taken back out, at unity slope.
    fn curved(&mut self, curve: Curve, x: f64, gain: f64, bias: f64) -> f64 {
        self.shaper.set_curve(curve);
        let input = gain.mul_add(x, bias);
        if x == 0.0 {
            // ⚠ Exactly silence: no antiderivative step across the bias.
            self.shaper.prime(input);
            return 0.0;
        }
        let slope = match curve {
            Curve::Tanh => 1.0 - bias.tanh().powi(2),
            _ => 1.0,
        };
        (self.shaper.process(input) - curve.evaluate(bias)) / (gain * slope).max(1e-9)
    }

    /// ⛔ **One sample of `kind` at `drive`** (an amplitude, at least one).
    pub(crate) fn process(&mut self, x: f64, kind: SatKind, drive: f64, times: &SatTimes) -> f64 {
        if !x.is_finite() {
            return 0.0;
        }
        let drive = drive.max(1.0);
        let magnitude = x.abs();
        match kind {
            SatKind::Clean => x,
            SatKind::Classic => self.curved(Curve::Tanh, x, drive, 0.0),
            SatKind::Tape => {
                // ⛔ The treble squash: the hotter the tape, the lower the corner.
                self.level = magnitude.max(self.level * times.fast);
                let corner = 16_000.0 / (1.0 + 3.0 * self.level * drive);
                let pole = (-core::f64::consts::TAU * corner / times.rate).exp();
                self.low = flush_denormal(pole.mul_add(self.low - x, x));
                let high = x - self.low;
                let squashed = high.mul_add(1.0 / (1.0 + 2.0 * self.level * drive), self.low);
                self.curved(Curve::Tanh, squashed, drive, 0.0)
            }
            SatKind::Warm => self.curved(Curve::Tanh, x, drive, WARM_BIAS),
            SatKind::Pumping => {
                let rising = magnitude > self.level;
                self.level = if rising {
                    self.level + (magnitude - self.level) * times.rise
                } else {
                    magnitude.max(self.level * times.slow)
                };
                let threshold = 1.0 / drive;
                let gain = if self.level > threshold {
                    (threshold / self.level).powf(0.75)
                } else {
                    1.0
                };
                self.curved(Curve::Tanh, x * gain, 1.0, 0.0)
            }
            SatKind::Dirty => self.curved(Curve::HardClip, x, drive * 1.4, DIRTY_BIAS),
            SatKind::HardLimit | SatKind::SoftLimit | SatKind::WarmLimit | SatKind::BrightLimit => {
                self.limit(x, kind, drive, times)
            }
        }
    }

    /// The four limiters: the drive lowers the threshold.
    fn limit(&mut self, x: f64, kind: SatKind, drive: f64, times: &SatTimes) -> f64 {
        let threshold = 1.0 / drive;
        // ⚠ The bright one listens to the lows only, so the highs get past.
        self.low = flush_denormal(times.split.mul_add(self.low - x, x));
        let heard = if kind == SatKind::BrightLimit {
            self.low.abs()
        } else {
            x.abs()
        };
        let fall = if kind == SatKind::HardLimit {
            times.fast
        } else {
            times.slow
        };
        self.level = heard.max(self.level * fall);
        let gain = if self.level > threshold {
            threshold / self.level
        } else {
            1.0
        };
        let limited = x * gain;
        match kind {
            SatKind::HardLimit => limited.clamp(-threshold, threshold),
            SatKind::BrightLimit => {
                // ⚠ Only the lows are turned down: the top goes past at full level, under a
                // ceiling an octave of headroom higher.
                let bright = self.low.mul_add(gain, x - self.low);
                let ceiling = 2.0 * threshold;
                ceiling * (bright / ceiling).tanh()
            }
            SatKind::WarmLimit => {
                // ⚠ The more it limits, the darker: the low part kept, the top let go.
                let dark = 1.0 - gain;
                let toned = (self.low * gain).mul_add(dark, limited * (1.0 - dark));
                threshold * (toned / threshold).tanh()
            }
            _ => threshold * (limited / threshold).tanh(),
        }
    }
}

/// ⛔ **The wobble's shapes.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum WobbleShape {
    /// Up and down in straight lines.
    Triangle,
    /// A sine.
    #[default]
    Sine,
    /// Up, then down (its corners rounded so a read does not click).
    Square,
    /// A rising ramp that falls back at once.
    Ramp,
    /// A new seeded value each cycle, glided to.
    SmoothRandom,
    /// A new seeded value each cycle, held.
    SteppedRandom,
}

impl WobbleShape {
    /// A Wobble Shape selector's choice.
    pub(crate) const fn from_choice(choice: usize) -> Self {
        match choice {
            0 => Self::Triangle,
            2 => Self::Square,
            3 => Self::Ramp,
            4 => Self::SmoothRandom,
            5 => Self::SteppedRandom,
            _ => Self::Sine,
        }
    }

    /// ⛔ **A periodic shape at `phase` turns**, `-1 ..= 1`. ⚠ The random shapes answer zero
    /// here: they are drawn by [`WobbleLfo`].
    pub(crate) fn at(self, phase: f64) -> f64 {
        let phase = phase - phase.floor();
        match self {
            Self::Triangle => 4.0 * (phase - (phase + 0.5).floor()).abs() - 1.0,
            Self::Sine => (core::f64::consts::TAU * phase).sin(),
            // ⚠ A tanh-rounded square: steep, never a step.
            Self::Square => ((core::f64::consts::TAU * phase).sin() * 8.0).tanh(),
            Self::Ramp => 2.0f64.mul_add(phase, -1.0),
            Self::SmoothRandom | Self::SteppedRandom => 0.0,
        }
    }
}

/// ⛔⛔ **A wobble: an LFO of six shapes, its random ones drawn from a seeded stream.**
///
/// ⚠ **Seeded, never from a clock**, and [`Self::reset`] puts the stream back where it
/// started — so a reset device re-renders what it rendered (§ F-43: no non-determinism).
#[derive(Clone, Copy, Debug)]
pub(crate) struct WobbleLfo {
    /// Where it is, in turns.
    phase: f64,
    /// Where it starts after a reset, in turns.
    start: f64,
    /// The random value it is leaving.
    from: f64,
    /// The random value it is going to.
    to: f64,
    /// The stream, as it runs.
    stream: rng::Stream,
    /// The stream as it was made.
    origin: rng::Stream,
}

impl WobbleLfo {
    /// A wobble drawing from `seed` under `domain`, starting at `start` turns.
    pub(crate) fn new(seed: u64, domain: &str, start: f64) -> Self {
        let stream = rng::stream(seed, domain);
        let mut lfo = Self {
            phase: start,
            start,
            from: 0.0,
            to: 0.0,
            stream,
            origin: stream,
        };
        lfo.reset();
        lfo
    }

    /// Back to its start, the stream with it.
    pub(crate) fn reset(&mut self) {
        self.phase = self.start;
        self.stream = self.origin;
        self.from = self.stream.bipolar();
        self.to = self.stream.bipolar();
    }

    /// ⛔ **One sample on at `hz`**, answering `-1 ..= 1`. `offset` (turns) moves where this
    /// read sits against the others on the same rate.
    pub(crate) fn advance(&mut self, hz: f64, shape: WobbleShape, sample_rate: f64, offset: f64) -> f64 {
        let step = (hz / sample_rate.max(1.0)).clamp(0.0, 0.5);
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            self.from = self.to;
            self.to = self.stream.bipolar();
        }
        match shape {
            WobbleShape::SmoothRandom => {
                let blend = 0.5 * (1.0 - (core::f64::consts::PI * self.phase).cos());
                (self.to - self.from).mul_add(blend, self.from)
            }
            WobbleShape::SteppedRandom => self.from,
            _ => shape.at(self.phase + offset),
        }
    }

    /// The phase, in turns — for a second voice reading the same LFO elsewhere.
    pub(crate) const fn phase(&self) -> f64 {
        self.phase
    }
}

/// ⛔ The time multipliers a Multiplier selector offers.
pub(crate) const MULTIPLIERS: [usize; 4] = [1, 2, 4, 8];

/// ⛔ **The bandwidth each multiplier keeps**, in hertz: halved with the rate at every step.
pub(crate) const GUARD_HZ: [f64; 4] = [12_000.0, 6_000.0, 3_000.0, 1_500.0];

/// How many second-order sections each guard filter has: 48 dB an octave.
const GUARD_SECTIONS: usize = 4;

/// ⛔⛔ **A memory that can run slower than the rate** — the time multiplier.
///
/// ▶ At ×2 it keeps one sample in two (after a steep guard filter) and plays them back at
/// half speed, so the same memory holds twice the time at half the bandwidth; the reads
/// interpolate between the kept samples and a second guard rebuilds the signal. ⛔ **Switched
/// while it plays, what is already in it drops an octave**, because it is now read at the new
/// speed — the memory unit's own sound, not a glide.
///
/// ⚠ At ×1 it is the line, bit for bit: no guard, every sample kept.
#[derive(Clone, Debug)]
pub(crate) struct Memory {
    /// The kept samples.
    line: DelayLine,
    /// One kept in this many.
    factor: usize,
    /// Frames since the last one was kept.
    since: usize,
    /// The guard in front.
    guard_in: Cascade,
    /// The guard behind.
    guard_out: Cascade,
}

impl Memory {
    /// ⛔ A memory of `capacity` kept samples, its guards at `sample_rate`. Allocates.
    pub(crate) fn new(capacity: usize, sample_rate: f64) -> Self {
        let guard = || Cascade::butterworth(Shape::LowPass, GUARD_HZ[0], GUARD_SECTIONS, sample_rate);
        Self {
            line: DelayLine::new(capacity),
            factor: 1,
            since: 0,
            guard_in: guard(),
            guard_out: guard(),
        }
    }

    /// ⛔ **The multiplier**, a [`MULTIPLIERS`] choice, at `sample_rate` — once a block.
    pub(crate) fn set_factor(&mut self, choice: usize, sample_rate: f64) {
        let choice = choice.min(MULTIPLIERS.len() - 1);
        let factor = MULTIPLIERS[choice];
        if factor != self.factor {
            self.factor = factor;
            self.since = 0;
            let corner = GUARD_HZ[choice].min(sample_rate * 0.45);
            self.guard_in.set(Shape::LowPass, corner, sample_rate);
            self.guard_out.set(Shape::LowPass, corner, sample_rate);
        }
    }

    /// The multiplier in force.
    pub(crate) const fn factor(&self) -> usize {
        self.factor
    }

    /// The longest time it can read, in kept samples.
    pub(crate) fn max_time(&self) -> f64 {
        self.line.max_delay()
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        self.line.reset();
        self.guard_in.reset();
        self.guard_out.reset();
        self.since = 0;
    }

    /// ⛔ **One frame in** — kept when its turn comes, after the guard.
    pub(crate) fn write(&mut self, sample: f64) {
        if self.factor == 1 {
            self.line.write(sample);
            return;
        }
        let guarded = self.guard_in.process(sample);
        self.since += 1;
        if self.since >= self.factor {
            self.since = 0;
            self.line.write(guarded);
        }
    }

    /// ⛔ **A frame in with no guard and no decimation** — a frozen loop's pass, which must
    /// not darken each time round.
    pub(crate) fn write_raw(&mut self, sample: f64) {
        if self.factor == 1 {
            self.line.write(sample);
        } else {
            self.since += 1;
            if self.since >= self.factor {
                self.since = 0;
                self.line.write(sample);
            }
        }
    }

    /// ⛔ **What it holds `time` kept samples back** — the time a ×1 memory would delay by, so
    /// the delay heard is `time × factor` frames. ⚠ Read BEFORE this frame's write: a ×1 read of
    /// `time` is `time` frames late.
    pub(crate) fn read(&self, time: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let elapsed = (self.since + 1) as f64 / self.factor as f64;
        self.line.read((time - elapsed).max(0.0))
    }

    /// ⛔ **The guard behind**, once on what a line's reads summed to. ⚠ Nothing at ×1.
    pub(crate) fn rebuild(&mut self, heard: f64) -> f64 {
        if self.factor == 1 {
            heard
        } else {
            self.guard_out.process(heard)
        }
    }
}

/// ⛔ **The four diffusers' lengths at 48 kHz** — mutually prime, so they never reinforce into
/// a pitched ring: `Wavelyne Delay`'s since CRD20.
pub(crate) const DIFFUSER_LENGTHS: [f64; 4] = [142.0, 107.0, 379.0, 277.0];

/// The largest a Diffusion Size can make them.
pub(crate) const DIFFUSER_MAX_SCALE: f64 = 4.0;

/// ⛔⛔ **Four all-passes whose size turns** — smear, never a tone change.
///
/// ⚠ **Whole-sample lengths**, so each all-pass reads its line without the interpolator, and
/// a size of one is exactly the lengths `Wavelyne Delay` always had.
#[derive(Clone, Debug)]
pub(crate) struct Diffuser {
    /// The four.
    stages: [AllPass; 4],
    /// The rate the lengths are scaled to.
    sample_rate: f64,
    /// The scale they are at.
    scale: f64,
    /// Their gain.
    gain: f64,
}

impl Diffuser {
    /// ⛔ Four all-passes able to reach [`DIFFUSER_MAX_SCALE`]. Allocates.
    pub(crate) fn new(sample_rate: f64) -> Self {
        let mut diffuser = Self {
            stages: core::array::from_fn(|index| {
                AllPass::new(
                    (DIFFUSER_LENGTHS[index] * sample_rate / 48_000.0 * DIFFUSER_MAX_SCALE).ceil(),
                    0.0,
                )
            }),
            sample_rate,
            scale: 0.0,
            gain: 0.0,
        };
        diffuser.set(0.0, 1.0);
        diffuser
    }

    /// The length of stage `index` at `scale`, whole samples.
    fn length(&self, index: usize, scale: f64) -> f64 {
        (DIFFUSER_LENGTHS[index] * self.sample_rate / 48_000.0 * scale)
            .round()
            .max(1.0)
    }

    /// ⛔ **The amount (`0 ..= 1`) and the size (a scale on the lengths)** — once a block.
    pub(crate) fn set(&mut self, amount: f64, scale: f64) {
        let scale = scale.clamp(0.05, DIFFUSER_MAX_SCALE);
        if (scale - self.scale).abs() > 1e-12 {
            self.scale = scale;
            for index in 0..4 {
                let length = self.length(index, scale);
                self.stages[index].set_delay(length);
            }
        }
        let gain = 0.7 * amount.clamp(0.0, 1.0);
        if (gain - self.gain).abs() > 1e-15 {
            self.gain = gain;
            for stage in &mut self.stages {
                stage.set_gain(gain);
            }
        }
    }

    /// ⛔ **How late it makes a sample at a gain of zero**, in samples: each all-pass reads
    /// before it writes, so a length of `n` is `n + 1` late.
    pub(crate) fn delay(&self) -> f64 {
        (0..4).map(|index| self.length(index, self.scale) + 1.0).sum()
    }

    /// Whether it does anything at all.
    pub(crate) fn active(&self) -> bool {
        self.gain > 0.0
    }

    /// Empty it.
    pub(crate) fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    /// One sample through.
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        self.stages
            .iter_mut()
            .fold(input, |signal, stage| stage.process(signal))
    }
}

/// ⛔ **A Diffusion Size control (`0 ..= 100` %) as a scale on the lengths** — 50 % is one, so
/// the default is the old diffuser; every 25 % doubles or halves.
pub(crate) fn size_scale(percent: f64) -> f64 {
    2f64.powf((percent - 50.0) / 25.0)
}

/// ⛔ **A stereo pair widened by `width`** — `0` mono, `1` as it was, `2` its side doubled
/// (out of phase past the speakers). ⚠ At exactly one it hands the pair back untouched.
pub(crate) fn widen(left: f64, right: f64, width: f64) -> (f64, f64) {
    if width == 1.0 {
        return (left, right);
    }
    let mid = 0.5 * (left + right);
    let side = 0.5 * (left - right) * width;
    (mid + side, mid - side)
}

/// ⛔ **A Polarity selector's gains**: normal, line one inverted, line two, both.
pub(crate) const POLARITY: [[f64; 2]; 4] = [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];

/// The gains for a Polarity choice.
pub(crate) fn polarity(choice: usize) -> [f64; 2] {
    POLARITY.get(choice).copied().unwrap_or([1.0, 1.0])
}

/// ⛔ **The feedback routings between two lines.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Routing {
    /// Each line to itself, crossed by the Cross Feedback control.
    #[default]
    Own,
    /// Each line to the other.
    Crossed,
    /// Both lines mixed and fed to both — at full strength, so it runs away (bounded).
    Mixed,
    /// Both mixed at half each: the washes that stay put.
    MixedStable,
    /// Line one into line two, each to itself as well.
    Series,
}

impl Routing {
    /// A Feedback Routing selector's choice.
    pub(crate) const fn from_choice(choice: usize) -> Self {
        match choice {
            1 => Self::Crossed,
            2 => Self::Mixed,
            3 => Self::MixedStable,
            4 => Self::Series,
            _ => Self::Own,
        }
    }

    /// ⛔ **Where each line's return goes**: `matrix[to][from]`. `cross` (`0 ..= 1`) crosses
    /// the [`Self::Own`] routing — half each at 0.5, fully crossed at one.
    pub(crate) fn matrix(self, cross: f64) -> [[f64; 2]; 2] {
        let cross = cross.clamp(0.0, 1.0);
        match self {
            Self::Own => [[1.0 - cross, cross], [cross, 1.0 - cross]],
            Self::Crossed => [[0.0, 1.0], [1.0, 0.0]],
            Self::Mixed => [[1.0, 1.0], [1.0, 1.0]],
            Self::MixedStable => [[0.5, 0.5], [0.5, 0.5]],
            Self::Series => [[1.0, 0.0], [1.0, 1.0]],
        }
    }
}

/// ⛔ **Two lines' feedback from one Feedback and a Feedback Balance** (`-1 ..= 1`): the
/// balance turns one line down and leaves the other as it was.
pub(crate) fn feedback_pair(feedback: f64, balance: f64) -> [f64; 2] {
    let balance = balance.clamp(-1.0, 1.0);
    [
        feedback * (1.0 - balance.max(0.0)),
        feedback * (1.0 + balance.min(0.0)),
    ]
}

/// ⛔ **The auto gain**: the echoes' level brought back as the feedback piles them up — the
/// power of a geometric series of repeats is `1 / (1 − f²)`, so this is its inverse root.
pub(crate) fn auto_gain(feedback: f64) -> f64 {
    let feedback = feedback.abs().min(0.98);
    (1.0 - feedback * feedback).sqrt()
}

/// ⛔ **The prime spacing**: each line's time stretched by a small prime ratio (two, three and
/// five parts in a thousand, and none for the first), so their combs never line up.
pub(crate) const PRIME_STRETCH: [f64; 4] = [1.0, 1.002, 1.003, 1.005];

/// ⛔ The primes a rhythm's or a tap pattern's taps are stretched by, in parts in two thousand.
pub(crate) const TAP_PRIMES: [f64; 16] = [
    2.0, 3.0, 5.0, 7.0, 11.0, 13.0, 17.0, 19.0, 23.0, 29.0, 31.0, 37.0, 41.0, 43.0, 47.0, 53.0,
];

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::device::{Block, Context, StockDevice, CHANNELS};
    use crate::devices::DIVISIONS;

    /// ⛔ **Render a stereo pair through `device` at `tempo_bpm`**, in blocks of `block`.
    pub(crate) fn render_at(
        device: &mut dyn StockDevice,
        left: &[f64],
        right: &[f64],
        tempo_bpm: f64,
        block: usize,
    ) -> (Vec<f64>, Vec<f64>) {
        let frames = left.len().min(right.len());
        let context = Context {
            sample_rate: crate::testing::GATE_RATE,
            tempo_bpm,
            rolling: true,
            ..Context::default()
        };
        let mut scratch = vec![0.0_f64; block * CHANNELS];
        let mut out = (Vec::with_capacity(frames), Vec::with_capacity(frames));
        let mut at = 0;
        while at < frames {
            let take = block.min(frames - at);
            scratch[..take].copy_from_slice(&left[at..at + take]);
            scratch[block..block + take].copy_from_slice(&right[at..at + take]);
            {
                let (head, rest) = scratch.split_at_mut(block);
                let mut frame = Block {
                    lanes: [&mut head[..take], &mut rest[..take]],
                    notes: &[],
                    context,
                };
                device.process(&mut frame);
            }
            out.0.extend_from_slice(&scratch[..take]);
            out.1.extend_from_slice(&scratch[block..block + take]);
            at += take;
        }
        out
    }

    /// The `n` loudest, separated peaks of `signal` after `from`, in time order.
    pub(crate) fn peaks(signal: &[f64], from: usize, n: usize, guard: usize) -> Vec<usize> {
        let mut found: Vec<(usize, f64)> = Vec::new();
        let mut order: Vec<usize> = (from..signal.len()).collect();
        order.sort_by(|a, b| signal[*b].abs().total_cmp(&signal[*a].abs()));
        for at in order {
            if found.len() >= n {
                break;
            }
            if found.iter().all(|(other, _)| other.abs_diff(at) > guard) {
                found.push((at, signal[at].abs()));
            }
        }
        let mut places: Vec<usize> = found.into_iter().map(|(at, _)| at).collect();
        places.sort_unstable();
        places
    }

    #[test]
    fn the_first_eight_note_values_are_the_shared_divisions() {
        // ⛔ A project stores a Sync choice by its index: the first eight must mean what they
        // always meant, in every device that reads this table.
        for (index, beats) in DIVISIONS.iter().enumerate() {
            assert!((NOTE_BEATS[index] - beats).abs() < 1e-15, "choice {index}");
        }
        // ⚠ And every appended value is the note its label names.
        let named: [(&str, f64); 12] = [
            ("1/64T", 1.0 / 16.0 * 2.0 / 3.0),
            ("1/64", 1.0 / 16.0),
            ("1/32T", 1.0 / 8.0 * 2.0 / 3.0),
            ("1/64D", 1.0 / 16.0 * 1.5),
            ("1/32", 1.0 / 8.0),
            ("1/16T", 0.25 * 2.0 / 3.0),
            ("1/32D", 1.0 / 8.0 * 1.5),
            ("1/16D", 0.25 * 1.5),
            ("1/8D", 0.5 * 1.5),
            ("1/2T", 2.0 * 2.0 / 3.0),
            ("1/4D", 1.5),
            ("1/2D", 3.0),
        ];
        for (at, (label, beats)) in named.iter().enumerate() {
            assert_eq!(NOTE_EXTENSION[at], *label);
            assert!((NOTE_BEATS[8 + at] - beats).abs() < 1e-15, "{label}");
        }
    }

    #[test]
    fn a_bent_head_glides_a_faded_one_crossfades_and_a_jumped_one_lands() {
        let mut head = TimeHead::new(0.05);
        head.prepare(48_000.0);
        head.aim(1_000.0, TimeChange::Bend, false);
        assert_eq!(head.advance(), (1_000.0, 1_000.0, 0.0), "the first aim lands");
        head.aim(2_000.0, TimeChange::Bend, false);
        let (bent, _, old) = head.advance();
        assert!(bent > 1_000.0 && bent < 1_100.0 && old == 0.0, "a bend glides: {bent}");
        head.aim(3_000.0, TimeChange::Fade, false);
        let (now, from, old) = head.advance();
        assert!((now - 3_000.0).abs() < 1e-9, "a fade reads the new place at once");
        assert!(from < 1_100.0 && old > 0.99, "and starts from the old: {from}, {old}");
        for _ in 0..2_000 {
            head.advance();
        }
        assert_eq!(head.advance().2, 0.0, "the fade is over in {FADE_S} s");
        head.aim(500.0, TimeChange::Jump, false);
        assert_eq!(head.advance(), (500.0, 500.0, 0.0), "a jump lands");
        // ⚠ A Sync choice moved fades whatever the selector says.
        head.aim(900.0, TimeChange::Bend, true);
        assert!(head.advance().2 > 0.99);
    }

    #[test]
    fn every_saturation_type_is_its_own_and_none_moves_a_small_signal() {
        let times = SatTimes::new(48_000.0);
        let mut curves = Vec::new();
        for kind in SAT_KINDS {
            let mut saturator = Saturator::new();
            // ⚠ A quiet sine comes through at unity (within 2 %) whatever the drive.
            let mut worst = 0.0_f64;
            for n in 0..4_800 {
                #[allow(clippy::cast_precision_loss)]
                let x = 0.001 * (core::f64::consts::TAU * 220.0 * n as f64 / 48_000.0).sin();
                let y = saturator.process(x, kind, 2.0, &times);
                if n > 2_400 {
                    worst = worst.max((y - x).abs() / 0.001);
                }
            }
            assert!(worst < 0.05, "{kind:?} moved a small signal by {worst}");
            // ⚠ A loud one is bent, and each type bends it its own way.
            let mut saturator = Saturator::new();
            let loud: Vec<f64> = (0..9_600)
                .map(|n| {
                    #[allow(clippy::cast_precision_loss)]
                    let t = n as f64 / 48_000.0;
                    // ⚠ A low and a high together, so a type that treats them apart is heard.
                    let x = 0.6f64.mul_add(
                        (core::f64::consts::TAU * 220.0 * t).sin(),
                        0.3 * (core::f64::consts::TAU * 3_000.0 * t).sin(),
                    );
                    saturator.process(x, kind, 8.0, &times)
                })
                .collect();
            curves.push((kind, loud));
        }
        for (at, (kind, curve)) in curves.iter().enumerate() {
            for (other, other_curve) in curves.iter().skip(at + 1) {
                let difference: f64 = curve
                    .iter()
                    .zip(other_curve)
                    .skip(4_800)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f64>()
                    / 4_800.0;
                assert!(difference > 1e-3, "{kind:?} and {other:?} are one type: {difference}");
            }
        }
        // ⚠ Silence in is exactly silence out from an empty saturator, and after a reset.
        for kind in SAT_KINDS {
            let mut saturator = Saturator::new();
            assert!((0..100).all(|_| saturator.process(0.0, kind, 4.0, &times) == 0.0));
            saturator.process(0.8, kind, 4.0, &times);
            saturator.reset();
            assert_eq!(saturator.process(0.0, kind, 4.0, &times), 0.0, "{kind:?}");
        }
    }

    #[test]
    fn a_wobble_is_seeded_and_a_reset_replays_it() {
        let mut lfo = WobbleLfo::new(7, "test/wobble", 0.0);
        let first: Vec<f64> = (0..48_000)
            .map(|_| lfo.advance(3.0, WobbleShape::SmoothRandom, 48_000.0, 0.0))
            .collect();
        lfo.reset();
        let again: Vec<f64> = (0..48_000)
            .map(|_| lfo.advance(3.0, WobbleShape::SmoothRandom, 48_000.0, 0.0))
            .collect();
        assert_eq!(first, again, "a reset did not replay the wobble");
        let mut other = WobbleLfo::new(8, "test/wobble", 0.0);
        let moved: Vec<f64> = (0..48_000)
            .map(|_| other.advance(3.0, WobbleShape::SmoothRandom, 48_000.0, 0.0))
            .collect();
        assert_ne!(first, moved, "another seed drew the same wobble");
        assert!(first.iter().all(|v| v.abs() <= 1.0));
        for shape in [
            WobbleShape::Triangle,
            WobbleShape::Sine,
            WobbleShape::Square,
            WobbleShape::Ramp,
        ] {
            for step in 0..100 {
                let value = shape.at(f64::from(step) / 100.0);
                assert!(value.abs() <= 1.0 + 1e-12, "{shape:?}");
            }
        }
    }

    #[test]
    fn a_multiplied_memory_holds_twice_the_time_and_drops_an_octave_when_switched() {
        let rate = 48_000.0;
        let mut memory = Memory::new(8_192, rate);
        // ⚠ At ×1 a read of `t` is `t` frames late, exactly.
        let mut out = Vec::new();
        for n in 0..2_000 {
            out.push(memory.read(500.0));
            memory.write(if n == 100 { 1.0 } else { 0.0 });
        }
        assert_eq!(out.iter().position(|s| (*s - 1.0).abs() < 1e-12), Some(600));
        // ⚠ At ×2 the same read is 1000 frames late.
        memory.reset();
        memory.set_factor(1, rate);
        let tone: Vec<f64> = (0..20_000)
            .map(|n| {
                #[allow(clippy::cast_precision_loss)]
                let t = n as f64 / rate;
                (core::f64::consts::TAU * 400.0 * t).sin()
            })
            .collect();
        let mut heard = Vec::new();
        for sample in &tone {
            let read = memory.read(500.0);
            heard.push(memory.rebuild(read));
            memory.write(*sample);
        }
        let lag = (900..1_100)
            .max_by(|a, b| {
                let score = |lag: usize| -> f64 {
                    (10_000..14_000).map(|n| heard[n] * tone[n - lag]).sum()
                };
                score(*a).total_cmp(&score(*b))
            })
            .expect("a lag");
        // ⚠ The guards add their own group delay; the time is the memory's.
        assert!(lag.abs_diff(1_000) < 40, "×2 heard at {lag}");
        // ⛔ Switched to ×4 with the tone stopped: what is held now plays an octave lower.
        memory.set_factor(2, rate);
        let mut dropped = Vec::new();
        for _ in 0..1_600 {
            let read = memory.read(500.0);
            dropped.push(memory.rebuild(read));
            memory.write(0.0);
        }
        let at = |hz: f64| crate::testing::magnitude_at(&dropped[200..1_400], hz, rate);
        assert!(at(200.0) > 4.0 * at(400.0), "no octave drop: 200 Hz {} vs 400 Hz {}", at(200.0), at(400.0));
    }

    #[test]
    fn a_diffuser_at_size_one_is_the_old_lengths_and_its_delay_is_counted() {
        let mut diffuser = Diffuser::new(48_000.0);
        diffuser.set(0.0, size_scale(50.0));
        let expected: f64 = DIFFUSER_LENGTHS.iter().map(|l| l + 1.0).sum();
        assert!((diffuser.delay() - expected).abs() < 1e-12);
        let mut out = Vec::new();
        for n in 0..2_000 {
            out.push(diffuser.process(if n == 0 { 1.0 } else { 0.0 }));
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = expected as usize;
        assert!((out[at] - 1.0).abs() < 1e-12, "a gain of zero is a pure delay");
        diffuser.set(0.0, size_scale(100.0));
        assert!((diffuser.delay() - DIFFUSER_LENGTHS.iter().map(|l| l * 4.0 + 1.0).sum::<f64>()).abs() < 1e-9);
    }

    #[test]
    fn the_routings_send_each_return_where_they_say() {
        assert_eq!(Routing::Own.matrix(0.0), [[1.0, 0.0], [0.0, 1.0]]);
        assert_eq!(Routing::Own.matrix(0.5), [[0.5, 0.5], [0.5, 0.5]]);
        assert_eq!(Routing::Own.matrix(1.0), Routing::Crossed.matrix(0.3));
        assert_eq!(Routing::Series.matrix(0.0), [[1.0, 0.0], [1.0, 1.0]]);
        assert_eq!(feedback_pair(0.8, 0.5), [0.4, 0.8]);
        assert_eq!(feedback_pair(0.8, -1.0), [0.8, 0.0]);
        assert!((auto_gain(0.0) - 1.0).abs() < 1e-15);
        assert_eq!(widen(0.3, -0.2, 1.0), (0.3, -0.2));
        let (l, r) = widen(0.3, -0.2, 0.0);
        assert!((l - r).abs() < 1e-15, "width zero is mono");
    }
}
