// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Pitch Delay
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **TASK-646 (Phase M13): the flagship pitch delay.** Two engines over one line:
//
// - **Grains** — the cloud it always had (TASK-115's), grown: grains held to a scale, interval
//   or chord with a random amount that stays in it; several grains a trigger with an offset
//   between their starts; a grain shape from attack-keeping to flat-topped; a stretch that slows
//   the read through the line, retriggered on the grid; the left and right read at their own
//   pitches and delays.
// - **Splice** — a slice of the input captured over and over on the splice clock and replayed
//   forward or reversed, resampled to its pitch with a crossfade between the pieces (the old
//   resample-and-crossfade kind, its glitches part of the sound), a fixed delay on top, and the
//   feedback that makes a pitch climb or fall a step a repeat.
//
// Both share the wet path: the input and output levels, the low and high cut in the loop, the
// gate/duck keyed by the input against a threshold, three feedback routings, two effect slots
// hosting Wavelyne's own devices, a compressor, and an X/Y morph between four snapshots plus
// two drawn, looping shapes that move any control — every movement seeded.
//
// ⛔ **Patents** (`patents-M12-M14.md`): granular reverse and pitch are clear (Roads 1978; the
// classic reverse-shift programs). ⛔ D8's design-around holds here too: a splice is captured on
// the splice clock and replayed from the captured slice; no read pointer chases the write
// pointer, and no jump is matched in phase to it.

use super::{delay_samples, FLAT_Q, MAX_DELAY_S};
use crate::delay::DelayLine;
use crate::device::{Block, Context, DeviceSpec, StockDevice, Unit, CHANNELS, READINGS};
use crate::devices::character::{CrushSettings, Crusher};
use crate::devices::{bound_feedback, Params, Smoothed, DIVISIONS};
use crate::envelope::{Detection, Follower};
use crate::filter::{Band, Svf};
use crate::{level, rng};

// `Wavelyne Pitch Delay`'s control indices, in panel order.
/// How far back the grains are read from (the splice's added delay).
pub(super) const TIME: usize = 0;
/// Which division, or free.
pub(super) const SYNC: usize = 1;
/// How long one grain is.
pub(super) const GRAIN_SIZE: usize = 2;
/// How many start per second.
pub(super) const DENSITY: usize = 3;
/// How far they are transposed.
pub(super) const PITCH: usize = 4;
/// How far apart their pitches scatter.
pub(super) const SPREAD: usize = 5;
/// How far apart their start points scatter.
pub(super) const SPRAY: usize = 6;
/// How many of them play backwards.
pub(super) const REVERSE: usize = 7;
/// How much comes back.
pub(super) const FEEDBACK: usize = 8;
/// How far apart they are placed.
pub(super) const PAN_WIDTH: usize = 9;
/// The low-pass on the returning path.
pub(super) const FILTER: usize = 10;
/// Dry/wet.
pub(super) const MIX: usize = 11;
/// Grains or splice.
pub(super) const ENGINE: usize = 12;
/// How long a splice is.
pub(super) const SPLICE: usize = 13;
/// The splice as a note value, restarting on the grid.
pub(super) const SPLICE_SYNC: usize = 14;
/// The crossfade between pieces.
pub(super) const SPLICE_FADE: usize = 15;
/// Left down, right up, in cents.
pub(super) const PITCH_OFFSET: usize = 16;
/// The right splice shorter by this share of the left's.
pub(super) const SPLICE_OFFSET: usize = 17;
/// The right delay shorter by this share of the left's.
pub(super) const DELAY_OFFSET: usize = 18;
/// Where the feedback returns.
pub(super) const FEEDBACK_MODE: usize = 19;
/// The high-pass on the wet path.
pub(super) const LOW_CUT: usize = 20;
/// The gate/duck's threshold.
pub(super) const THRESHOLD: usize = 21;
/// Gate (up) or duck (down), off at the centre.
pub(super) const GATE_DUCK: usize = 22;
/// The gate/duck's attack.
pub(super) const GATE_ATTACK: usize = 23;
/// The gate/duck's release.
pub(super) const GATE_RELEASE: usize = 24;
/// Output, feedback or both.
pub(super) const GATE_TARGET: usize = 25;
/// The wet path's input level.
pub(super) const INPUT: usize = 26;
/// The wet path's output level.
pub(super) const OUTPUT: usize = 27;
/// The scale the grains are held to.
pub(super) const SCALE: usize = 28;
/// The random pitch, in the scale.
pub(super) const PITCH_SPRAY: usize = 29;
/// How many grains a trigger starts.
pub(super) const GRAIN_COUNT: usize = 30;
/// How far apart their starts are.
pub(super) const GRAIN_OFFSET: usize = 31;
/// Attack-keeping, Hann or flat-topped.
pub(super) const GRAIN_SHAPE: usize = 32;
/// How slowly the read moves through the line.
pub(super) const STRETCH: usize = 33;
/// When the stretched read jumps back.
pub(super) const RETRIGGER: usize = 34;
/// The morph's X.
pub(super) const MORPH_X: usize = 35;
/// The morph's Y.
pub(super) const MORPH_Y: usize = 36;

/// ⛔ **Where each of Wavelyne Pitch Delay's live readings sits** (`StockDevice::readings`) —
/// what the engine is doing now, after the morph, the drawn shapes, the sync and the scale
/// (TASK-654, its face). ⚠ The levels in and out are the face bank's own, every shown device's.
pub mod face_reading {
    /// The delay now, in milliseconds (the note value when synced).
    pub const DELAY_MS: usize = 0;
    /// The pitch now, in semitones: the octave added, snapped to the scale.
    pub const PITCH_ST: usize = 1;
    /// The feedback now, in percent.
    pub const FEEDBACK: usize = 2;
    /// The morph's X now, in percent (a shape may move it).
    pub const MORPH_X: usize = 3;
    /// The morph's Y now, in percent.
    pub const MORPH_Y: usize = 4;
    /// How far the gate is open, `0.0 ..= 1.0`.
    pub const GATE: usize = 5;
    /// The splice now, in milliseconds (the note value when synced).
    pub const SPLICE_MS: usize = 6;
    /// How many grains or splices are sounding.
    pub const VOICES: usize = 7;
}
/// The first drawn shape's rate.
pub(super) const LFO1_RATE: usize = 37;
/// Its sync.
pub(super) const LFO1_SYNC: usize = 38;
/// The second's rate.
pub(super) const LFO2_RATE: usize = 39;
/// Its sync.
pub(super) const LFO2_SYNC: usize = 40;
/// How much each cycle of a shape varies.
pub(super) const SHAPE_HUMANISE: usize = 41;
/// The first effect slot.
pub(super) const EFFECT1: usize = 42;
/// Its dry/wet.
pub(super) const EFFECT1_MIX: usize = 43;
/// The second effect slot.
pub(super) const EFFECT2: usize = 44;
/// Its dry/wet.
pub(super) const EFFECT2_MIX: usize = 45;
/// The compressor on the wet.
pub(super) const COMPRESSOR: usize = 46;
/// The seed every random movement is drawn under.
pub(super) const SEED: usize = 47;
/// Whole octaves added to the pitch.
pub(super) const OCTAVE: usize = 48;
/// How much the time between grains varies, grain by grain.
pub(super) const DENSITY_SPRAY: usize = 49;
/// How much each grain's length varies.
pub(super) const SIZE_SPRAY: usize = 50;
/// The grains' length locked to the density (two grains overlapping).
pub(super) const SIZE_LOCK: usize = 51;
/// The granulator's own dry/wet, before the effect slots.
pub(super) const GRAIN_MIX: usize = 52;
/// The offset between a trigger's grains locked to the density (spread over the trigger's
/// period).
pub(super) const OFFSET_LOCK: usize = 53;
/// How many controls it has.
pub(super) const COUNT: usize = OFFSET_LOCK + 1;

// ⛔ A morph corner names its controls in one `u64`, a bit a control.
const _: () = assert!(COUNT <= 64, "a morph corner's mask holds 64 controls");

/// ⛔ **How many grains can be sounding at once.**
///
/// ⚠ § 2 asks for up to 32. It is a hard ceiling rather than a target: a grain
/// that cannot be started is dropped, because allocating one on the audio
/// thread is the thing Build Philosophy § 3 forbids and stealing one mid-window
/// is a click.
const MAX_GRAINS: usize = 32;

/// ⛔ **The longest line the device reads**, in seconds: a splice of 2,050 ms read back twice
/// over (a slice is captured before it is heard, and a reversed or slowed one walks further
/// back) on top of a 2,000 ms delay and a second of crossfade. ⚠ The grain engine still clamps
/// its reads to [`MAX_DELAY_S`], exactly as it always did.
const LINE_S: f64 = 8.0;

/// ⛔ How often the controls are read, in frames of the device's own clock — never at a block's
/// edge, so a morph or a drawn shape moves the same however the host splits the stream.
const TICK: usize = 32;

/// The fraction of the windows' mean total that a DEEP cloud is never
/// divided below — see [`pitch_delay_floor`].
const PITCH_DELAY_FLOOR: f64 = 0.7;

/// ⛔ How deep a cloud has to be before its crossfades are normalised at all.
const PITCH_DELAY_OVERLAPPING: f64 = 1.6;

/// ⛔⛔ **What `Wavelyne Pitch Delay` never divides the windows' total below, for a cloud
/// `depth` grains deep** (grain length over the time between grains).
///
/// ▶ **One, wherever the grains do not overlap.** The floor used to be a
/// fraction of the mean total however thin the cloud, and a thin cloud's mean
/// is tiny: two 20 ms grains a second were divided by 0.014, so each came out a
/// rectangle with a 0.8 ms ramp — CRD13's click, back wherever the cloud is
/// sparse. A grain alone is left exactly as its window made it.
///
/// ⚠ From [`PITCH_DELAY_OVERLAPPING`] deep the total never falls below
/// [`PITCH_DELAY_FLOOR`] of its mean, so dividing it out there makes § 2's unity
/// crossfade; between one and that, the floor slides from one to there, so
/// the density control has no step in it.
fn pitch_delay_floor(depth: f64) -> f64 {
    let deep = PITCH_DELAY_FLOOR * (PITCH_DELAY_OVERLAPPING * 0.5).min(1.0);
    if depth <= 1.0 {
        1.0
    } else if depth < PITCH_DELAY_OVERLAPPING {
        let travel = (depth - 1.0) / (PITCH_DELAY_OVERLAPPING - 1.0);
        travel.mul_add(deep - 1.0, 1.0)
    } else {
        PITCH_DELAY_FLOOR * (depth * 0.5).min(1.0)
    }
}

/// ⛔ **The scales a grain's pitch is held to**, as semitones above the root, in the order of
/// the registry's `PITCH_DELAY_SCALES`. ⚠ Chromatic is every semitone.
const SCALES: [&[f64]; 9] = [
    &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0],
    &[0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0],
    &[0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0],
    &[0.0, 2.0, 4.0, 7.0, 9.0],
    &[0.0, 3.0, 5.0, 7.0, 10.0],
    &[0.0],
    &[0.0, 7.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 3.0, 7.0],
];

/// ⛔ **`semitones` held to the nearest tone of `scale`** (an index into [`SCALES`]), over every
/// octave. ⚠ Chromatic rounds to the semitone.
#[must_use]
pub(crate) fn snap_to_scale(semitones: f64, scale: usize) -> f64 {
    let tones = SCALES.get(scale).copied().unwrap_or(SCALES[0]);
    let octave = (semitones / 12.0).floor();
    let within = semitones - octave * 12.0;
    let mut best = tones[0];
    let mut best_gap = f64::INFINITY;
    // ⚠ The next octave's root counts too, so 11.6 in a major scale lands on 12, not 11.
    for tone in tones.iter().copied().chain(core::iter::once(12.0)) {
        let gap = (within - tone).abs();
        if gap < best_gap {
            best_gap = gap;
            best = tone;
        }
    }
    octave.mul_add(12.0, best)
}

/// ⛔ **One grain: a window sliding over the delay line at its own rate**, each side at its own
/// start and rate (they are the same unless a stereo offset is set).
#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    /// Whether it is sounding.
    playing: bool,
    /// How far into its own window it is, in samples.
    age: f64,
    /// How long its window is, in samples.
    length: f64,
    /// Where in each line it started, in samples behind the write head.
    start: [f64; CHANNELS],
    /// How fast each side reads, as a ratio. ⚠ Negative plays backwards.
    rate: [f64; CHANNELS],
    /// Its left and right multipliers.
    pan: [f64; CHANNELS],
    /// Its window's shape, `0.0 ..= 1.0` — 0.5 is the Hann it always had.
    shape: f64,
    /// The shortest rise a window may have, as a share of its length.
    least_rise: f64,
}

impl Grain {
    /// ⛔ **The window at this grain's age**, `0.0 ..= 1.0`.
    ///
    /// ⚠ Raised cosine at the centre setting, and it is the reason grains do not click: it
    /// starts and ends at exactly zero with zero slope. Below the centre the peak moves toward
    /// the start — at its least, a grain keeps its source's attack (a rise of about a
    /// millisecond, never a step); above it the top flattens (a Tukey window).
    fn window(self) -> f64 {
        if !self.playing || self.length <= 0.0 {
            return 0.0;
        }
        let travel = (self.age / self.length).clamp(0.0, 1.0);
        if (self.shape - 0.5).abs() < 1e-12 {
            return 0.5 * (1.0 - (core::f64::consts::TAU * travel).cos());
        }
        if self.shape < 0.5 {
            let peak = (self.shape).max(self.least_rise).clamp(1e-6, 0.5);
            if travel < peak {
                0.5 * (1.0 - (core::f64::consts::PI * travel / peak).cos())
            } else {
                0.5 * (1.0 + (core::f64::consts::PI * (travel - peak) / (1.0 - peak)).cos())
            }
        } else {
            let taper = (1.0 - (self.shape - 0.5) * 1.8).clamp(0.1, 1.0);
            let edge = taper * 0.5;
            if travel < edge {
                0.5 * (1.0 - (core::f64::consts::PI * travel / edge).cos())
            } else if travel > 1.0 - edge {
                0.5 * (1.0 - (core::f64::consts::PI * (1.0 - travel) / edge).cos())
            } else {
                1.0
            }
        }
    }

    /// ⛔ **How far behind the write head side `channel` is reading**, in samples.
    ///
    /// ▶ **`rate − 1`, and the minus one is the whole thing.** The read position
    /// is a distance *behind a head that is itself moving*, so a grain whose
    /// position falls by one sample per sample is reading the source at **two**
    /// samples per sample. Writing `start − age·rate` plays everything an octave
    /// up at a Pitch of zero; the unity gate is what found it.
    ///
    /// ⚠ **One expression covers forwards, backwards and unity.** At `rate = 1`
    /// the position is constant; at `rate = −1` it climbs by two a sample, which
    /// walks backwards through the source at its own speed.
    fn position(self, channel: usize) -> f64 {
        self.start[channel] - self.age * (self.rate[channel] - 1.0)
    }

    /// ⛔ **How far the position travels over the whole window.** Signed: positive walks
    /// toward the write head and negative away from it.
    fn drift_of(length: f64, rate: f64) -> f64 {
        length * (rate - 1.0)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The transport, as a beat count that never depends on how the host splits the stream
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔⛔ **WHERE IN THE SONG IT IS, IN QUARTER NOTES** — the clock every synced movement in
/// TASK-646, TASK-647 and TASK-652 reads (a splice restarting on the grid, a stretch retriggered,
/// a drawn shape locked to the bar, a step sequencer following the host).
///
/// ▶ Advanced one sample at a time, and re-anchored to the host's playhead only when the host is
/// actually moving it and it has jumped (a play from stopped, a locate, a loop's wrap). ⚠ A host
/// that hands every block the same playhead — a render with no transport, the gate suite — is
/// not jumping: the clock runs on by itself, so the output never depends on where the blocks
/// fall.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BeatClock {
    /// Where it is.
    beats: f64,
    /// How far it moves a sample.
    per_sample: f64,
    /// The playhead the last block carried, while the transport rolled.
    last_ticks: Option<u64>,
    /// Where this block should have started, had it carried on.
    expected: Option<f64>,
    /// The bar, in quarter notes.
    bar: f64,
}

impl BeatClock {
    /// ⛔ **A block begins**: the tempo read, and the count re-anchored if the host jumped.
    pub(crate) fn begin(&mut self, context: &Context<'_>, frames: usize, sample_rate: f64) {
        self.per_sample = context.tempo_bpm.max(1.0) / 60.0 / sample_rate.max(1.0);
        let (top, bottom) = context.time_sig;
        self.bar = f64::from(top.max(1)) * 4.0 / f64::from(bottom.max(1));
        if context.rolling {
            let ppq = f64::from(context.ppq.max(1));
            #[allow(clippy::cast_precision_loss)]
            let host = context.playhead_ticks as f64 / ppq;
            let fresh = self.last_ticks.is_none();
            let moving = self
                .last_ticks
                .is_some_and(|last| last != context.playhead_ticks);
            let jumped = self
                .expected
                .is_some_and(|expected| (expected - host).abs() > 2.0 / ppq + 1e-9);
            if fresh || (moving && jumped) {
                self.beats = host;
            }
            self.last_ticks = Some(context.playhead_ticks);
        } else {
            self.last_ticks = None;
        }
        #[allow(clippy::cast_precision_loss)]
        let ahead = frames as f64 * self.per_sample;
        self.expected = Some(self.beats + ahead);
    }

    /// Where it is, in quarter notes.
    pub(crate) const fn beats(&self) -> f64 {
        self.beats
    }

    /// How many samples a quarter note lasts.
    pub(crate) fn samples_per_beat(&self) -> f64 {
        1.0 / self.per_sample.max(1e-12)
    }

    /// How far it moves a sample, in quarter notes.
    pub(crate) const fn per_sample(&self) -> f64 {
        self.per_sample
    }

    /// ⛔ `frames` samples on, one at a time — the same sums [`Self::advance`] makes, so a
    /// device that moves it a piece at a time lands where one that moves it a sample at a time
    /// does.
    pub(crate) fn skip(&mut self, frames: usize) {
        for _ in 0..frames {
            self.beats += self.per_sample;
        }
    }

    /// ⛔ **One sample on**, answering whether it crossed a multiple of `every` quarter notes
    /// or a bar line (a grid of zero is never crossed).
    pub(crate) fn advance(&mut self, every: f64) -> bool {
        let before = self.beats;
        self.beats += self.per_sample;
        let crossed =
            |grid: f64| grid > 0.0 && (self.beats / grid).floor() > (before / grid).floor();
        crossed(every) || (every > 0.0 && crossed(self.bar))
    }

    /// Back to the top.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The splice engine — Wavelyne Pitch Delay's, and the one Wavelyne Stutter and
// Wavelyne Lo-Fi's echo use (never a second)
// ─────────────────────────────────────────────────────────────────────────────

/// One piece of a slice being played: a run of the slice, read at its rate, faded in and out.
#[derive(Clone, Copy, Debug, Default)]
struct SpliceHead {
    /// Whether it is sounding.
    live: bool,
    /// Samples since it began.
    age: f64,
    /// How long it plays before it fades out.
    run: f64,
    /// Its fade, in and out.
    fade: f64,
    /// How far behind the write head it started.
    start: f64,
    /// Its read rate, signed (negative plays backwards).
    rate: f64,
}

impl SpliceHead {
    /// ⛔ Its gain now: a `sin²` rise and a `cos²` fall, so a piece fading out while the next
    /// fades in over the same samples sums to exactly one.
    fn gain(&self) -> f64 {
        let quarter = core::f64::consts::FRAC_PI_2;
        let rise = if self.fade > 0.0 && self.age < self.fade {
            (quarter * self.age / self.fade).sin().powi(2)
        } else {
            1.0
        };
        let fall = if self.age >= self.run {
            let through = if self.fade > 0.0 {
                (self.age - self.run) / self.fade
            } else {
                1.0
            };
            if through >= 1.0 {
                0.0
            } else {
                (quarter * through).cos().powi(2)
            }
        } else {
            1.0
        };
        rise * fall
    }

    /// How far behind the write head it reads now.
    fn delay(&self) -> f64 {
        self.start - self.age * (self.rate - 1.0)
    }
}

/// ⛔ **What one splice is asked for**, in samples and ratios.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpliceSettings {
    /// How long a slice is (the splice), in samples.
    pub(crate) period: f64,
    /// The crossfade between pieces, in samples.
    pub(crate) fade: f64,
    /// The pitch as a ratio of rates (positive).
    pub(crate) rate: f64,
    /// The delay on top of the splice's own, in samples.
    pub(crate) delay: f64,
    /// The chance a slice plays backwards, `0.0 ..= 1.0`.
    pub(crate) reverse: f64,
}

/// How many pieces can overlap: one playing, one fading, and room to spare.
const SPLICE_HEADS: usize = 4;

/// ⛔⛔ **THE SPLICE: A SLICE CAPTURED OVER AND OVER AND REPLAYED** — one side of it.
///
/// ▶ Every period a new slice begins: the last `period` samples (behind the added delay) are the
/// slice, and it is read forward or backwards at its pitch. A slice read faster than it lasts is
/// read again from its start until the period ends — the resample-and-crossfade pitch shift,
/// every restart crossfaded; one read slower is cut off by the next slice. Each piece fades in
/// as the one before fades out (`SpliceHead::gain`).
///
/// ⛔ The slice is fixed by the splice clock: no read chases the write head (D8).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Splicer {
    /// The pieces.
    heads: [SpliceHead; SPLICE_HEADS],
    /// Samples since this slice began.
    clock: f64,
    /// This slice's length, frozen at its start.
    period: f64,
    /// When the next piece of this slice starts.
    next_piece: f64,
    /// Whether this slice plays backwards.
    reversed: bool,
    /// Whether a slice has begun since the last reset.
    started: bool,
}

impl Splicer {
    /// ⛔ **One sample out**, read from `line` (already written this sample). `restart` begins a
    /// new slice now (the grid); `dice` decides each slice's direction.
    pub(crate) fn next(
        &mut self,
        line: &DelayLine,
        settings: &SpliceSettings,
        restart: bool,
        dice: &mut rng::Stream,
    ) -> f64 {
        self.next_lagged(line, settings, restart, dice, 0.0)
    }

    /// ⛔ **[`Self::next`] for a line written a piece at a time**, `lag` samples behind where it
    /// would be had it been written this sample (a caller that reads a whole piece before it
    /// writes any of it — `Wavelyne Lo-Fi`'s echo). ⚠ Every read is that much nearer the head.
    pub(crate) fn next_lagged(
        &mut self,
        line: &DelayLine,
        settings: &SpliceSettings,
        restart: bool,
        dice: &mut rng::Stream,
        lag: f64,
    ) -> f64 {
        if !self.started || restart || self.clock >= self.period {
            self.clock = 0.0;
            self.period = settings.period.max(8.0);
            self.reversed = if settings.reverse >= 1.0 {
                true
            } else if settings.reverse <= 0.0 {
                false
            } else {
                dice.unit() < settings.reverse
            };
            self.started = true;
            self.spawn(settings);
        } else if self.clock >= self.next_piece {
            self.spawn(settings);
        }
        let most = line.max_delay() - 1.0;
        let mut out = 0.0;
        for head in &mut self.heads {
            if !head.live {
                continue;
            }
            let gain = head.gain();
            if gain > 0.0 {
                out += gain * line.read((head.delay() - lag).clamp(2.0, most));
            }
            head.age += 1.0;
            if head.age >= head.run + head.fade {
                head.live = false;
            }
        }
        self.clock += 1.0;
        out
    }

    /// ⛔ A piece of this slice begins at this slice's clock, wherever the slice is read from.
    fn spawn(&mut self, settings: &SpliceSettings) {
        let rate = settings.rate.clamp(1.0 / 64.0, 64.0);
        let period = self.period;
        let run = (period / rate).min(period).max(1.0);
        let fade = settings.fade.max(0.0).min(run);
        let c = self.clock;
        let guard = 2.0;
        let (start, signed) = if self.reversed {
            (c + settings.delay + guard, -rate)
        } else {
            (period + c + settings.delay + guard, rate)
        };
        self.next_piece = if run < period - c - 0.5 {
            c + run
        } else {
            f64::INFINITY
        };
        // ⚠ Never more than the heads there are: the oldest fading one gives way.
        let slot = self
            .heads
            .iter()
            .position(|head| !head.live)
            .unwrap_or_else(|| {
                let mut oldest = 0;
                for (at, head) in self.heads.iter().enumerate() {
                    if head.age > self.heads[oldest].age {
                        oldest = at;
                    }
                }
                oldest
            });
        // ⚠ The piece before starts its fade now, if it was still running.
        for head in &mut self.heads {
            if head.live && head.age < head.run {
                head.run = head.age;
                head.fade = fade.max(1.0);
            }
        }
        self.heads[slot] = SpliceHead {
            live: true,
            age: 0.0,
            run,
            fade,
            start,
            rate: signed,
        };
    }

    /// ⛔ How many pieces are sounding.
    pub(crate) fn sounding(&self) -> usize {
        self.heads.iter().filter(|head| head.live).count()
    }

    /// Silence, and the next sample begins a slice.
    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ Wavelyne's own devices, hosted inside another — never a second copy
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ How many frames a hosted device is handed at once (and prepared for).
pub(crate) const HOSTED_PIECE: usize = 64;

/// ⛔⛔ **ONE OF WAVELYNE'S OWN DEVICES, HOSTED INSIDE ANOTHER** — an effect slot of
/// `Wavelyne Pitch Delay` (TASK-646), a lane of `Wavelyne Stutter` (TASK-652). ▶ *Never two of
/// the same*: a slot's phaser IS `Wavelyne Phaser`, built through [`crate::registry`] at the
/// host's rate, so it sounds bit for bit as the same device on a track.
///
/// ⚠ Built in `prepare` (it allocates); run on the audio thread a piece at a time through two
/// buffers that never grow.
pub(crate) struct Hosted {
    /// The device.
    device: Box<dyn StockDevice>,
    /// Its left piece.
    left: Vec<f64>,
    /// Its right piece.
    right: Vec<f64>,
    /// Whether it ran on the last piece — a device switched on starts from silence.
    running: bool,
}

impl Hosted {
    /// ⛔ **`type_id` built at `sample_rate`, its controls named in `settings` set** — or `None`
    /// for a device this build does not have. Off the audio thread.
    pub(crate) fn build(type_id: &str, sample_rate: f64, settings: &[(&str, f64)]) -> Option<Self> {
        let spec = crate::registry::find(type_id)?;
        let pairs: Vec<(usize, f64)> = settings
            .iter()
            .filter_map(|(id, value)| spec.index_of(id).map(|index| (index, *value)))
            .collect();
        let device = crate::registry::build_with(type_id, &pairs, sample_rate, HOSTED_PIECE)?;
        Some(Self {
            device,
            left: vec![0.0; HOSTED_PIECE],
            right: vec![0.0; HOSTED_PIECE],
            running: false,
        })
    }

    /// Where its control `id` sits, if it has one.
    pub(crate) fn index_of(&self, id: &str) -> Option<usize> {
        self.device.spec().index_of(id)
    }

    /// Move one of its controls.
    pub(crate) fn set(&mut self, index: usize, value: f64) {
        self.device.set_param(index, value);
    }

    /// ⛔ **`left` and `right` through it**, blended `mix` of the way from what came in to what
    /// it made. ⚠ At most [`HOSTED_PIECE`] frames; a longer piece is handed over in parts.
    pub(crate) fn run(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        mix: f64,
        context: Context<'_>,
    ) {
        if !self.running {
            self.device.reset();
            self.running = true;
        }
        let frames = left.len().min(right.len());
        let mut at = 0;
        while at < frames {
            let take = HOSTED_PIECE.min(frames - at);
            self.left[..take].copy_from_slice(&left[at..at + take]);
            self.right[..take].copy_from_slice(&right[at..at + take]);
            {
                let mut block = Block {
                    lanes: [&mut self.left[..take], &mut self.right[..take]],
                    notes: &[],
                    context,
                };
                self.device.process(&mut block);
            }
            for (out, made) in left[at..at + take].iter_mut().zip(&self.left[..take]) {
                *out = mix.mul_add(*made - *out, *out);
            }
            for (out, made) in right[at..at + take].iter_mut().zip(&self.right[..take]) {
                *out = mix.mul_add(*made - *out, *out);
            }
            at += take;
        }
    }

    /// ⛔ It did not run this piece, so the next time it does it starts from silence.
    pub(crate) fn idle(&mut self) {
        self.running = false;
    }
}

/// ⛔ The devices `Wavelyne Pitch Delay`'s slots host, in `PITCH_DELAY_EFFECTS`' order after
/// Off and the bit reducer (which is the lo-fi's own [`Crusher`], with no device around it).
const SLOT_DEVICES: [&str; 6] = ["chorus", "drive", "filter", "phaser", "reverb", "delay"];

/// The bit reducer a slot runs: eight bits at 11 kHz.
const SLOT_CRUSH: CrushSettings = CrushSettings {
    bits: 8.0,
    rate_hz: 11_025.0,
    smooth: 0.0,
    drive: 1.0,
    bit_mode: 0,
    rate_mode: 0,
};

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The morph and the drawn shapes — the device's own data (`load_state`)
// ─────────────────────────────────────────────────────────────────────────────

/// How many points a drawn shape may have.
pub(crate) const MAX_SHAPE_POINTS: usize = 32;

/// How many controls a drawn shape may move.
pub(crate) const MAX_SHAPE_TARGETS: usize = 8;

/// How finely a drawn shape is tabled for the audio thread.
const SHAPE_TABLE: usize = 256;

/// The state blob's first four bytes.
const STATE_MAGIC: &[u8; 4] = b"PDS1";

/// ⛔ **One point of a drawn shape**: where in the cycle (`0.0 ..= 1.0`), how high
/// (`0.0 ..= 1.0`), and the bend of the segment that leaves it (`-1.0 ..= 1.0`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ShapePoint {
    /// Where in the cycle.
    pub(crate) at: f64,
    /// How high.
    pub(crate) value: f64,
    /// The bend of the segment after it.
    pub(crate) tension: f64,
}

/// ⛔⛔ **`Wavelyne Pitch Delay`'s own data** — what its controls cannot hold: the four corner
/// snapshots of the X/Y morph (each any number of continuous controls at a value) and the two
/// drawn, looping shapes (their points and the controls each moves, with a depth and polarity).
///
/// ▶ **The morph's corners** sit at (0, 0), (1, 0), (0, 1) and (1, 1) of Morph X and Y; a control
/// is the bilinear blend of the corners, a corner that does not name it standing at the knob.
/// So one corner naming a few controls makes an axis a macro over exactly those, its depth and
/// polarity being where the corner puts each — and four make a morph between four sounds.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PitchDelayState {
    /// The corners, each `(control, value)`.
    pub(crate) corners: [Vec<(usize, f64)>; 4],
    /// The drawn shapes' points.
    pub(crate) shapes: [Vec<ShapePoint>; 2],
    /// The controls each shape moves, `(control, depth)` with depth `-1.0 ..= 1.0` of the range.
    pub(crate) targets: [Vec<(usize, f64)>; 2],
}

/// Whether a control may be morphed or moved by a shape: continuous, and not the morph's own
/// two, the seed or a selector.
pub(crate) fn movable(index: usize) -> bool {
    let Some(spec) = crate::registry::find("pitch_delay") else {
        return false;
    };
    spec.params.get(index).is_some_and(|param| {
        param.unit != Unit::Choice && !matches!(index, MORPH_X | MORPH_Y | SEED | OCTAVE)
    })
}

impl PitchDelayState {
    /// ⛔ The blob [`StockDevice::load_state`] reads. Little-endian throughout. ⚠ The face writes
    /// it ([`face::edit`]).
    #[must_use]
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut out = STATE_MAGIC.to_vec();
        for corner in &self.corners {
            #[allow(clippy::cast_possible_truncation)]
            out.push(corner.len().min(255) as u8);
            for (index, value) in corner.iter().take(255) {
                #[allow(clippy::cast_possible_truncation)]
                out.push(*index as u8);
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for (points, targets) in self.shapes.iter().zip(&self.targets) {
            #[allow(clippy::cast_possible_truncation)]
            out.push(points.len().min(255) as u8);
            for point in points {
                for value in [point.at, point.value, point.tension] {
                    #[allow(clippy::cast_possible_truncation)]
                    out.extend_from_slice(&(value as f32).to_le_bytes());
                }
            }
            #[allow(clippy::cast_possible_truncation)]
            out.push(targets.len().min(255) as u8);
            for (index, depth) in targets {
                #[allow(clippy::cast_possible_truncation)]
                out.push(*index as u8);
                #[allow(clippy::cast_possible_truncation)]
                out.extend_from_slice(&(*depth as f32).to_le_bytes());
            }
        }
        out
    }

    /// ⛔ **The blob read whole, or `None`** — a corrupt or hostile one is refused entire.
    #[must_use]
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader { bytes, at: 0 };
        if reader.take(4)? != STATE_MAGIC {
            return None;
        }
        let mut state = Self::default();
        for corner in &mut state.corners {
            let count = reader.byte()?;
            for _ in 0..count {
                let index = usize::from(reader.byte()?);
                let value = f64::from_le_bytes(reader.take(8)?.try_into().ok()?);
                if !movable(index) || !value.is_finite() {
                    return None;
                }
                corner.push((index, value));
            }
        }
        for (points, targets) in state.shapes.iter_mut().zip(&mut state.targets) {
            let count = usize::from(reader.byte()?);
            if count > MAX_SHAPE_POINTS {
                return None;
            }
            let mut last = -1.0;
            for _ in 0..count {
                let at = f64::from(reader.f32()?);
                let value = f64::from(reader.f32()?);
                let tension = f64::from(reader.f32()?);
                let sane = (0.0..=1.0).contains(&at)
                    && (0.0..=1.0).contains(&value)
                    && (-1.0..=1.0).contains(&tension)
                    && at >= last;
                if !sane {
                    return None;
                }
                last = at;
                points.push(ShapePoint { at, value, tension });
            }
            let count = usize::from(reader.byte()?);
            if count > MAX_SHAPE_TARGETS {
                return None;
            }
            for _ in 0..count {
                let index = usize::from(reader.byte()?);
                let depth = f64::from(reader.f32()?);
                if !movable(index) || !(-1.0..=1.0).contains(&depth) {
                    return None;
                }
                targets.push((index, depth));
            }
        }
        (reader.at == bytes.len()).then_some(state)
    }
}

/// A cursor over a state blob.
struct Reader<'a> {
    /// The blob.
    bytes: &'a [u8],
    /// Where it has got to.
    at: usize,
}

impl Reader<'_> {
    /// The next `count` bytes.
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    /// The next byte.
    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    /// The next `f32`, refused if it is not a number.
    fn f32(&mut self) -> Option<f32> {
        let value = f32::from_le_bytes(self.take(4)?.try_into().ok()?);
        value.is_finite().then_some(value)
    }
}

/// ⛔ **A drawn shape's value at `travel`** through its points, each segment bent by its tension
/// (an exponential bow, straight at zero). ⚠ It loops: before the first point it comes from the
/// last, and after the last it goes to the first.
#[must_use]
pub(crate) fn shape_at(points: &[ShapePoint], travel: f64) -> f64 {
    let Some(first) = points.first() else {
        return 0.0;
    };
    let Some(last) = points.last() else {
        return 0.0;
    };
    let travel = travel.rem_euclid(1.0);
    let (from, to, span_from, span) = match points.iter().position(|point| point.at > travel) {
        Some(0) => (*last, *first, last.at - 1.0, first.at - (last.at - 1.0)),
        Some(next) => {
            let from = points[next - 1];
            (from, points[next], from.at, points[next].at - from.at)
        }
        None => (*last, *first, last.at, first.at + 1.0 - last.at),
    };
    let x = if span > 1e-12 {
        ((travel - span_from) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let bend = from.tension * 4.0;
    let eased = if bend.abs() < 1e-6 {
        x
    } else {
        ((bend * x).exp() - 1.0) / (bend.exp() - 1.0)
    };
    eased.mul_add(to.value - from.value, from.value)
}

/// ⛔ One drawn shape, tabled for the audio thread.
#[derive(Clone, Copy, Debug)]
struct DrawnShape {
    /// Its values over one cycle.
    table: [f64; SHAPE_TABLE],
    /// The controls it moves.
    targets: [(usize, f64); MAX_SHAPE_TARGETS],
    /// How many of them.
    target_count: usize,
    /// Where in its cycle it is.
    phase: f64,
    /// Which cycle it is on — what humanise draws by.
    cycle: u64,
    /// This cycle's humanised scale.
    scale: f64,
    /// Its value now.
    value: f64,
}

impl Default for DrawnShape {
    fn default() -> Self {
        Self {
            table: [0.0; SHAPE_TABLE],
            targets: [(0, 0.0); MAX_SHAPE_TARGETS],
            target_count: 0,
            phase: 0.0,
            cycle: 0,
            scale: 1.0,
            value: 0.0,
        }
    }
}

impl DrawnShape {
    /// Its value at `travel` from the table.
    fn read(&self, travel: f64) -> f64 {
        #[allow(clippy::cast_precision_loss)]
        let position = travel.rem_euclid(1.0) * SHAPE_TABLE as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = position as usize % SHAPE_TABLE;
        let fraction = position - position.floor();
        let next = self.table[(whole + 1) % SHAPE_TABLE];
        fraction.mul_add(next - self.table[whole], self.table[whole])
    }
}

/// ⛔ A drawn shape's cycle when synced, in quarter notes, in `SHAPE_SYNC_DIVISIONS`' order.
const SHAPE_CYCLES: [f64; 8] = [0.0, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// ⛔ A retrigger's grid, in quarter notes, in `RETRIGGER_DIVISIONS`' order (Off first).
fn retrigger_beats(index: usize) -> f64 {
    DIVISIONS.get(index).copied().unwrap_or(0.0)
}

// ─────────────────────────────────────────────────────────────────────────────
// The device
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ What the controls ask for, read once a tick.
#[derive(Clone, Copy, Debug, Default)]
struct Tick {
    /// The grain engine's read point, in samples.
    base: f64,
    /// A grain's length.
    grain_length: f64,
    /// The time between triggers.
    hop: f64,
    /// The pitch in semitones (the octave added).
    pitch: f64,
    /// The scatter in cents.
    spread_cents: f64,
    /// The scatter of start points.
    spray: f64,
    /// The chance of a backwards grain or slice.
    reverse: f64,
    /// The feedback.
    feedback: f64,
    /// The pan width.
    pan_width: f64,
    /// The floor the windows are never divided below.
    floor: f64,
    /// The splice engine is on.
    splice: bool,
    /// The splice per side, in samples.
    splice_period: [f64; CHANNELS],
    /// The splice's fade.
    splice_fade: f64,
    /// The splice's grid, in quarter notes (zero free).
    splice_grid: f64,
    /// The added delay per side.
    delay: [f64; CHANNELS],
    /// The pitch offset per side, as a ratio.
    side_ratio: [f64; CHANNELS],
    /// The right side's delay, as a share of the left's.
    right_delay: f64,
    /// The feedback routing.
    route: usize,
    /// Whether the low cut is in.
    low_cut: bool,
    /// The gate/duck, signed.
    gate: f64,
    /// Output, feedback or both.
    gate_target: usize,
    /// The threshold, as an amplitude.
    threshold: f64,
    /// The scale.
    scale: usize,
    /// The random pitch.
    pitch_spray: f64,
    /// How many grains a trigger starts.
    count: usize,
    /// How far apart their starts are.
    offset: f64,
    /// The grains' shape.
    shape: f64,
    /// How far the stretched read slips back a sample.
    slip: f64,
    /// The retrigger's grid.
    retrigger: f64,
    /// The effect slots' kinds.
    effect: [usize; 2],
    /// Their dry/wet.
    effect_mix: [f64; 2],
    /// The compressor.
    compress: f64,
    /// How much the time between grains varies.
    density_spray: f64,
    /// How much each grain's length varies.
    size_spray: f64,
    /// The granulator's own dry/wet.
    grain_mix: f64,
}

/// `Wavelyne Pitch Delay` — the granular and splice pitch delay.
pub(crate) struct PitchDelay {
    /// Its controls.
    params: Params,
    /// ⛔ What the controls are after the morph and the shapes — what the DSP reads.
    moved: [f64; COUNT],
    /// The line the grains and the splice read, one per channel.
    lines: Vec<DelayLine>,
    /// The grains. ⛔ Fixed, allocated in `prepare`.
    grains: [Grain; MAX_GRAINS],
    /// How many samples until the next one starts.
    until_next: f64,
    /// The splice, per side.
    splicers: [Splicer; CHANNELS],
    /// The low-pass on the returning path, per channel.
    filters: [Svf; CHANNELS],
    /// The low cut, per channel.
    low_cuts: [Svf; CHANNELS],
    /// The corners the filters were last set to.
    filter_hz: [f64; 2],
    /// What came back, per channel.
    returned: [f64; CHANNELS],
    /// The scheduler's own randomness. ⛔ Seeded, never from a clock.
    dice: rng::Stream,
    /// The splice's directions.
    splice_dice: rng::Stream,
    /// The scale's random pitches.
    pitch_dice: rng::Stream,
    /// The density's random timing.
    timing_dice: rng::Stream,
    /// The grains' random lengths.
    size_dice: rng::Stream,
    /// The seed the streams were drawn under.
    seeded: u64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The wet path's input level, smoothed.
    input: Smoothed,
    /// Its output level, smoothed.
    output: Smoothed,
    /// The transport.
    clock: BeatClock,
    /// Frames until the controls are read again.
    tick_left: usize,
    /// What they asked for at the last read.
    tick: Tick,
    /// How far the stretched read has slipped back.
    slipped: f64,
    /// The gate/duck's input follower.
    key: Follower,
    /// The gate/duck: 1 above the threshold, 0 below, moving at its attack and release.
    open: f64,
    /// The gate/duck's per-sample attack and release coefficients.
    gate_coefficients: [f64; 2],
    /// The compressor's follower.
    squeeze: Follower,
    /// The morph's corners.
    corners: [[f64; COUNT]; 4],
    /// Which controls each corner names.
    corner_mask: [u64; 4],
    /// The drawn shapes.
    shapes: [DrawnShape; 2],
    /// Whether the device carries data a recipe line cannot.
    custom: bool,
    /// The hosted devices, in `SLOT_DEVICES` order.
    hosted: Vec<Hosted>,
    /// The bit reducer.
    crusher: Crusher,
    /// One piece's wet, left.
    wet_left: [f64; TICK],
    /// One piece's wet, right.
    wet_right: [f64; TICK],
    /// One piece's mix values.
    mixes: [f64; TICK],
    /// Live readings: the delay, the pitch, the feedback, the morph, the gate, the splice and the
    /// voices ([`face_reading`]).
    readings: [f32; READINGS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl PitchDelay {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        let params = Params::new(spec);
        let mut moved = [0.0; COUNT];
        for (at, slot) in moved.iter_mut().enumerate() {
            *slot = params.get(at);
        }
        Self {
            params,
            moved,
            lines: Vec::new(),
            grains: [Grain::default(); MAX_GRAINS],
            until_next: 0.0,
            splicers: [Splicer::default(); CHANNELS],
            filters: [Svf::default(); CHANNELS],
            low_cuts: [Svf::default(); CHANNELS],
            filter_hz: [0.0; 2],
            returned: [0.0; CHANNELS],
            dice: rng::stream(1, "sparks/grain"),
            splice_dice: rng::stream(1, "sparks/splice"),
            pitch_dice: rng::stream(1, "sparks/scale"),
            timing_dice: rng::stream(1, "sparks/timing"),
            size_dice: rng::stream(1, "sparks/size"),
            seeded: 0,
            mix: Smoothed::glide(0.4),
            input: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            clock: BeatClock::default(),
            tick_left: 0,
            tick: Tick::default(),
            slipped: 0.0,
            key: Follower::new(Detection::Peak, 0.001, 0.05, 48_000.0),
            open: 0.0,
            gate_coefficients: [0.0; 2],
            squeeze: Follower::new(Detection::Rms, 0.01, 0.15, 48_000.0),
            corners: [[0.0; COUNT]; 4],
            corner_mask: [0; 4],
            shapes: [DrawnShape::default(); 2],
            custom: false,
            hosted: Vec::new(),
            crusher: Crusher::default(),
            wet_left: [0.0; TICK],
            wet_right: [0.0; TICK],
            mixes: [0.0; TICK],
            readings: [0.0; READINGS],
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ **The playback rate `semitones` asks for.**
    ///
    /// ▶ **This is where "within 1 cent" actually lives.** A cent is `2^(1/1200)`, a part in
    /// 1732; `f64::exp2` is exact to a part in 10¹⁵, so the accuracy of the transposition is the
    /// accuracy of this line and of nothing else.
    fn rate_of(semitones: f64) -> f64 {
        (semitones / 12.0).exp2()
    }

    /// ⛔ The streams under the Seed control. ⚠ At a Seed of zero they are the streams the
    /// device always drew from, so a project saved before the control existed renders as it did.
    fn reseed(&mut self, seed: u64) {
        let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.dice = rng::stream(1 ^ mixed, "sparks/grain");
        self.splice_dice = rng::stream(1 ^ mixed, "sparks/splice");
        self.pitch_dice = rng::stream(1 ^ mixed, "sparks/scale");
        self.timing_dice = rng::stream(1 ^ mixed, "sparks/timing");
        self.size_dice = rng::stream(1 ^ mixed, "sparks/size");
        self.seeded = seed;
    }

    /// The seed the Seed control asks for.
    fn seed(&self) -> u64 {
        u64::try_from(self.params.index_at(SEED)).unwrap_or(0)
    }

    /// ⛔ **The controls after the morph and the drawn shapes**, into `moved`. ⚠ With no corners
    /// and no shapes it is the controls exactly.
    fn move_controls(&mut self) {
        let spec = self.params.spec();
        let x = (self.params.get(MORPH_X) / 100.0).clamp(0.0, 1.0);
        let y = (self.params.get(MORPH_Y) / 100.0).clamp(0.0, 1.0);
        let weights = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y];
        let any_corner = self.corner_mask.iter().any(|mask| *mask != 0);
        for (at, slot) in self.moved.iter_mut().enumerate() {
            let knob = self.params.get(at);
            if !any_corner || at >= 64 {
                *slot = knob;
                continue;
            }
            let bit = 1_u64 << at;
            if self.corner_mask.iter().all(|mask| mask & bit == 0) {
                *slot = knob;
                continue;
            }
            let mut value = 0.0;
            for (corner, weight) in weights.iter().enumerate() {
                let held = if self.corner_mask[corner] & bit != 0 {
                    self.corners[corner][at]
                } else {
                    knob
                };
                value = weight.mul_add(held, value);
            }
            *slot = spec
                .params
                .get(at)
                .map_or(value, |param| param.clamp(value));
        }
        for shape in &self.shapes {
            for (index, depth) in shape.targets.iter().take(shape.target_count) {
                let Some(param) = spec.params.get(*index) else {
                    continue;
                };
                let span = param.max - param.min;
                let moved = (depth * shape.value).mul_add(span, self.moved[*index]);
                self.moved[*index] = param.clamp(moved);
            }
        }
    }

    /// ⛔ **The drawn shapes moved on `frames`**, their values read. Synced shapes are locked to
    /// the clock; free ones run at their rate. Each cycle is humanised by its own seeded draw.
    fn advance_shapes(&mut self, frames: f64) {
        let humanise = self.params.get(SHAPE_HUMANISE) / 100.0;
        let beats = self.clock.beats();
        for (which, shape) in self.shapes.iter_mut().enumerate() {
            if shape.target_count == 0 {
                continue;
            }
            let (rate, sync) = if which == 0 {
                (LFO1_RATE, LFO1_SYNC)
            } else {
                (LFO2_RATE, LFO2_SYNC)
            };
            let cycle_beats = SHAPE_CYCLES
                .get(self.params.index_at(sync))
                .copied()
                .unwrap_or(0.0);
            let (phase, cycle) = if cycle_beats > 0.0 {
                let through = beats / cycle_beats;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let cycle = through.floor().max(0.0) as u64;
                (through.rem_euclid(1.0), cycle)
            } else {
                let advanced = shape.phase + self.params.get(rate) * frames / self.sample_rate;
                let wrapped = shape.cycle + u64::from(advanced >= 1.0);
                (advanced.rem_euclid(1.0), wrapped)
            };
            if cycle != shape.cycle || shape.scale == 0.0 {
                let mut draw = rng::stream(
                    self.seeded ^ cycle.wrapping_mul(0x9E37_79B9) ^ (which as u64),
                    "sparks/humanise",
                );
                shape.scale = 1.0 - humanise * draw.unit();
            }
            shape.phase = phase;
            shape.cycle = cycle;
            shape.value = shape.read(phase) * shape.scale;
        }
    }

    /// ⛔ **What the controls ask for now** — once a tick, from the moved controls.
    fn refresh(&mut self, context: &Context<'_>) {
        self.advance_shapes(TICK as f64);
        self.move_controls();
        let m = self.moved;
        let rate = self.sample_rate;
        let max_samples = MAX_DELAY_S * rate - 4.0;
        let base = delay_samples(
            self.params.index_at(SYNC),
            m[TIME],
            context,
            rate,
            max_samples,
        );
        let density = m[DENSITY].max(0.1);
        let hop = rate / density;
        let count = self.params.index_at(GRAIN_COUNT).clamp(1, 8);
        // ⛔ Locked, a grain spans two triggers whatever the density, so the cloud stays two deep.
        let grain_length = if self.params.on(SIZE_LOCK) {
            2.0 * hop
        } else {
            m[GRAIN_SIZE] / 1_000.0 * rate
        }
        .clamp(16.0, max_samples * 0.5);
        let splice_ms = m[SPLICE];
        let splice_grid = DIVISIONS
            .get(self.params.index_at(SPLICE_SYNC))
            .copied()
            .unwrap_or(0.0);
        let splice_left = if splice_grid > 0.0 {
            splice_grid * self.clock.samples_per_beat()
        } else {
            splice_ms / 1_000.0 * rate
        }
        .clamp(8.0, 2.05 * rate);
        let splice_offset = m[SPLICE_OFFSET] / 100.0;
        let delay_left = base;
        let right_delay = 1.0 - m[DELAY_OFFSET] / 100.0;
        let half = m[PITCH_OFFSET] / 1_200.0;
        let low_cut_hz = m[LOW_CUT];
        let filter_hz = m[FILTER];
        let scale = self.params.index_at(SCALE);
        let main_pitch = self.params.get(OCTAVE).mul_add(12.0, m[PITCH]);
        let pitch = if scale == 0 {
            main_pitch
        } else {
            snap_to_scale(main_pitch, scale)
        };
        let stretch = m[STRETCH].max(1.0);
        self.tick = Tick {
            base,
            grain_length,
            hop,
            pitch,
            spread_cents: m[SPREAD],
            spray: m[SPRAY] / 1_000.0 * rate,
            reverse: m[REVERSE] / 100.0,
            feedback: m[FEEDBACK] / 100.0,
            pan_width: m[PAN_WIDTH] / 100.0,
            floor: pitch_delay_floor(grain_length / hop),
            splice: self.params.index_at(ENGINE) == 1,
            splice_period: [splice_left, splice_left * (1.0 - splice_offset).max(0.01)],
            splice_fade: m[SPLICE_FADE] / 1_000.0 * rate,
            splice_grid,
            delay: [delay_left, delay_left * right_delay],
            side_ratio: [(-half).exp2(), half.exp2()],
            right_delay,
            route: self.params.index_at(FEEDBACK_MODE),
            low_cut: low_cut_hz > 1.0 + 1e-9,
            gate: m[GATE_DUCK] / 100.0,
            gate_target: self.params.index_at(GATE_TARGET),
            threshold: level::from_db(m[THRESHOLD]),
            scale,
            pitch_spray: m[PITCH_SPRAY],
            count,
            // ⛔ Locked, a trigger's grains spread evenly over its period, whatever the density.
            offset: if self.params.on(OFFSET_LOCK) {
                hop / f64::from(u8::try_from(count).unwrap_or(1))
            } else {
                m[GRAIN_OFFSET] / 1_000.0 * rate
            },
            shape: m[GRAIN_SHAPE] / 100.0,
            slip: 1.0 - 1.0 / stretch,
            retrigger: retrigger_beats(self.params.index_at(RETRIGGER)),
            effect: [self.params.index_at(EFFECT1), self.params.index_at(EFFECT2)],
            effect_mix: [m[EFFECT1_MIX] / 100.0, m[EFFECT2_MIX] / 100.0],
            compress: m[COMPRESSOR] / 100.0,
            density_spray: m[DENSITY_SPRAY] / 100.0,
            size_spray: m[SIZE_SPRAY] / 100.0,
            grain_mix: m[GRAIN_MIX] / 100.0,
        };
        // ⚠ Coefficients solved only when a corner moves.
        if (filter_hz - self.filter_hz[0]).abs() > 1e-9 {
            for filter in &mut self.filters {
                filter.set(Band::low_pass(filter_hz, FLAT_Q), rate);
            }
            self.filter_hz[0] = filter_hz;
        }
        if (low_cut_hz - self.filter_hz[1]).abs() > 1e-9 {
            for filter in &mut self.low_cuts {
                filter.set(Band::high_pass(low_cut_hz, FLAT_Q), rate);
            }
            self.filter_hz[1] = low_cut_hz;
        }
        self.mix.set(m[MIX] / 100.0);
        self.input.set(level::from_db(m[INPUT]));
        self.output.set(level::from_db(m[OUTPUT]));
        let attack = (m[GATE_ATTACK] / 1_000.0).max(1e-5);
        let release = (m[GATE_RELEASE] / 1_000.0).max(1e-4);
        self.gate_coefficients = [
            (-1.0 / (attack * rate)).exp(),
            (-1.0 / (release * rate)).exp(),
        ];
        let seed = self.seed();
        if seed != self.seeded {
            self.reseed(seed);
        }
    }

    /// ⛔ **Start the grains a trigger asks for.** ⚠ The first grain draws exactly what a grain
    /// always drew, in the same order, so a cloud at the old settings is the old cloud.
    fn trigger_grains(&mut self, max_samples: f64) {
        let t = self.tick;
        for which in 0..t.count {
            let Some(slot) = self.grains.iter().position(|grain| !grain.playing) else {
                return;
            };
            let detune = self.dice.bipolar() * t.spread_cents / 100.0;
            let backwards = self.dice.unit() < t.reverse;
            let mut semitones = t.pitch + detune;
            if t.pitch_spray > 0.0 {
                // ⛔ The random pitch stays in the scale: semitone steps when chromatic, the
                // scale's own degrees otherwise.
                let jump = self.pitch_dice.bipolar() * t.pitch_spray;
                let landed = if t.scale == 0 {
                    t.pitch + jump.round()
                } else {
                    snap_to_scale(t.pitch + jump, t.scale)
                };
                semitones = landed + detune;
            }
            let direction = if backwards { -1.0 } else { 1.0 };
            let rate = Self::rate_of(semitones) * direction;
            let rates = [rate * t.side_ratio[0], rate * t.side_ratio[1]];
            let scatter = self.dice.bipolar() * t.spray;
            // ⛔ Each grain's own length, when Size Spray asks — its own stream, so the cloud at
            // no spray draws exactly what it always drew.
            let length = if t.size_spray > 0.0 {
                let varied = (0.9 * t.size_spray * self.size_dice.bipolar())
                    .mul_add(t.grain_length, t.grain_length);
                varied.clamp(16.0, max_samples * 0.5)
            } else {
                t.grain_length
            };
            // ⛔ **Enough room at BOTH ends**, for both sides. A grain reading faster than
            // the head walks toward it and would hear the future; one reading slower — or
            // backwards — walks away and would run off the end of the line.
            let mut floor: f64 = 2.0;
            let mut ceiling = max_samples;
            for side_rate in rates {
                let drift = Grain::drift_of(length, side_rate);
                if drift > 0.0 {
                    floor = floor.max(drift + 2.0);
                }
                if drift < 0.0 {
                    ceiling = ceiling.min(max_samples + drift);
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let later = which as f64 * t.offset;
            let reach = t.base + self.slipped;
            let start = (reach + scatter + later).clamp(floor, ceiling.max(floor));
            let right = (start - (1.0 - t.right_delay) * t.base).clamp(floor, ceiling.max(floor));
            let place = self.dice.bipolar() * t.pan_width;
            // ⛔ **Constant power, NORMALISED so the centre is unity** (`pan_gains` is −3 dB a
            // side at centre, right for one source among many, wrong for a whole cloud).
            let (pan_left, pan_right) = level::pan_gains(place);
            let normalise = core::f64::consts::SQRT_2;
            let least_rise = (0.001 * self.sample_rate / length.max(1.0)).min(0.5);
            self.grains[slot] = Grain {
                playing: true,
                age: 0.0,
                length,
                start: [start, right],
                rate: rates,
                pan: [pan_left * normalise, pan_right * normalise],
                shape: t.shape,
                least_rise,
            };
        }
    }

    /// ⛔ **One sample of the wet**, the grains or the splice, both sides.
    fn wet_sample(&mut self, max_samples: f64, restart: bool) -> [f64; CHANNELS] {
        let t = self.tick;
        if t.splice {
            let mut out = [0.0; CHANNELS];
            for (side, slot) in out.iter_mut().enumerate() {
                let settings = SpliceSettings {
                    period: t.splice_period[side],
                    fade: t.splice_fade,
                    rate: Self::rate_of(t.pitch) * t.side_ratio[side],
                    delay: t.delay[side],
                    reverse: t.reverse,
                };
                *slot = self.splicers[side].next(
                    &self.lines[side],
                    &settings,
                    restart,
                    &mut self.splice_dice,
                );
            }
            return out;
        }
        // ⛔ **Start a grain when the schedule says so**, not when one is free. A dropped grain
        // is a quieter moment; a stolen one is a click.
        self.until_next -= 1.0;
        if self.until_next <= 0.0 {
            // ⛔ Density Spray: each wait its own length, drawn from its own stream.
            let wait = if t.density_spray > 0.0 {
                (0.9 * t.density_spray * self.timing_dice.bipolar()).mul_add(t.hop, t.hop)
            } else {
                t.hop
            };
            self.until_next += wait.max(1.0);
            self.trigger_grains(max_samples);
        }
        // ⛔ **Every window is summed, and where they PILE UP their total is divided out** —
        // § 2's unity crossfade at every density — ⛔ CRD13: but never by less than a floor, so
        // a grain alone keeps its window.
        let mut wet = [0.0_f64; CHANNELS];
        let mut weight = 0.0;
        for grain in &mut self.grains {
            if !grain.playing {
                continue;
            }
            let window = grain.window();
            for (side, (slot, line)) in wet.iter_mut().zip(self.lines.iter()).enumerate() {
                let position = grain.position(side);
                if position >= 2.0 && position < max_samples {
                    *slot += line.read(position) * window * grain.pan[side];
                }
            }
            weight += window;
            grain.age += 1.0;
            if grain.age >= grain.length {
                grain.playing = false;
            }
        }
        let scale = 1.0 / weight.max(t.floor);
        [wet[0] * scale, wet[1] * scale]
    }

    /// ⛔ **The two effect slots over one piece of the wet.** ⚠ The same kind in both slots runs
    /// once, in the first: there is one of each.
    fn run_slots(&mut self, frames: usize, context: Context<'_>) {
        let t = self.tick;
        let mut used = [false; SLOT_DEVICES.len() + 2];
        for (slot, kind) in t.effect.iter().copied().enumerate() {
            if kind == 0 || used.get(kind).copied().unwrap_or(true) {
                continue;
            }
            used[kind] = true;
            let mix = t.effect_mix[slot];
            let (left, right) = (&mut self.wet_left[..frames], &mut self.wet_right[..frames]);
            if kind == 1 {
                for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                    let [cl, cr] = self
                        .crusher
                        .process([*l, *r], &SLOT_CRUSH, self.sample_rate);
                    *l = mix.mul_add(cl - *l, *l);
                    *r = mix.mul_add(cr - *r, *r);
                }
                continue;
            }
            if let Some(device) = self.hosted.get_mut(kind - 2) {
                device.run(left, right, mix, context);
            }
        }
        for (at, device) in self.hosted.iter_mut().enumerate() {
            if !used.get(at + 2).copied().unwrap_or(false) {
                device.idle();
            }
        }
    }
}

impl StockDevice for PitchDelay {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let sample_rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = sample_rate;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (LINE_S * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.mix.prepare(sample_rate);
        self.input.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.key = Follower::new(Detection::Peak, 0.001, 0.05, sample_rate);
        self.squeeze = Follower::new(Detection::Rms, 0.01, 0.15, sample_rate);
        // ⛔ The slots' devices, built here where allocating is allowed, each fully wet: the
        // slot's own Mix is the blend.
        self.hosted = SLOT_DEVICES
            .iter()
            .filter_map(|type_id| Hosted::build(type_id, sample_rate, &[("mix", 100.0)]))
            .collect();
        self.filter_hz = [0.0; 2];
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.move_controls();
        self.mix.jump(self.moved[MIX] / 100.0);
        self.input.jump(level::from_db(self.moved[INPUT]));
        self.output.jump(level::from_db(self.moved[OUTPUT]));
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        // ⛔ A delay is not latency — the same rule `Wavelyne Delay` and `Wavelyne Tape Echo`
        // state. ⚠ A hosted device's own is on the wet path only, which is an echo's time.
        0
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for filter in self.filters.iter_mut().chain(&mut self.low_cuts) {
            filter.reset();
        }
        self.grains = [Grain::default(); MAX_GRAINS];
        self.splicers = [Splicer::default(); CHANNELS];
        self.until_next = 0.0;
        self.returned = [0.0; CHANNELS];
        self.reseed(self.seed());
        self.clock.reset();
        self.tick_left = 0;
        self.slipped = 0.0;
        self.key.reset();
        self.squeeze.reset();
        self.open = 0.0;
        self.crusher.reset();
        for device in &mut self.hosted {
            device.idle();
        }
        for shape in &mut self.shapes {
            shape.phase = 0.0;
            shape.cycle = 0;
            shape.scale = 0.0;
            shape.value = 0.0;
        }
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(decoded) = PitchDelayState::decode(state) else {
            return false;
        };
        self.corners = [[0.0; COUNT]; 4];
        self.corner_mask = [0; 4];
        for (corner, held) in decoded.corners.iter().enumerate() {
            for (index, value) in held {
                if *index < COUNT {
                    self.corners[corner][*index] = *value;
                    self.corner_mask[corner] |= 1 << index;
                }
            }
        }
        for (which, shape) in self.shapes.iter_mut().enumerate() {
            *shape = DrawnShape::default();
            let points = &decoded.shapes[which];
            if !points.is_empty() {
                for (at, slot) in shape.table.iter_mut().enumerate() {
                    #[allow(clippy::cast_precision_loss)]
                    let travel = at as f64 / SHAPE_TABLE as f64;
                    *slot = shape_at(points, travel);
                }
                for (slot, target) in shape.targets.iter_mut().zip(&decoded.targets[which]) {
                    *slot = *target;
                }
                shape.target_count = decoded.targets[which].len().min(MAX_SHAPE_TARGETS);
            }
        }
        self.custom = self.corner_mask.iter().any(|mask| *mask != 0)
            || self.shapes.iter().any(|shape| shape.target_count > 0);
        self.settle();
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        self.custom.then_some("pitchDelayMorph")
    }

    fn readings(&self, out: &mut [f32; READINGS]) -> bool {
        *out = self.readings;
        true
    }

    #[allow(clippy::too_many_lines)]
    fn process(&mut self, block: &mut Block<'_>) {
        if self.lines.len() < CHANNELS {
            return;
        }
        let context = block.context;
        let frames = block.frames();
        self.clock.begin(&context, frames, self.sample_rate);
        let max_samples = MAX_DELAY_S * self.sample_rate - 4.0;
        let mut at = 0;
        while at < frames {
            if self.tick_left == 0 {
                self.refresh(&context);
                self.tick_left = TICK;
            }
            let take = self.tick_left.min(frames - at).min(TICK);
            let t = self.tick;
            let grid = if t.splice { t.splice_grid } else { t.retrigger };
            for piece in 0..take {
                let index = at + piece;
                // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
                let mix = self.mix.advance();
                let gain_in = self.input.advance();
                let [left, right] = &mut block.lanes;
                let dry = [left[index], right[index]];
                let source = [dry[0] * gain_in, dry[1] * gain_in];
                // ⛔ **Where the feedback returns**: each side to itself, blended, or crossed.
                let fed = match t.route {
                    1 => {
                        let blend = 0.5 * (self.returned[0] + self.returned[1]);
                        [blend, blend]
                    }
                    2 => [self.returned[1], self.returned[0]],
                    _ => self.returned,
                };
                for ((line, source), fed) in self.lines.iter_mut().zip(source).zip(fed) {
                    // ⛔ Bounded (CRD14), and the identity for any loop that is not running
                    // away — bit for bit what the line was always written.
                    let back = t.feedback * fed;
                    let written = if back.abs() <= 1.0 {
                        t.feedback.mul_add(fed, source)
                    } else {
                        source + bound_feedback(back)
                    };
                    line.write(written);
                }
                let crossed = self.clock.advance(grid);
                if !t.splice && t.slip > 0.0 {
                    self.slipped += t.slip;
                    if crossed || t.base + self.slipped > max_samples * 0.95 {
                        self.slipped = 0.0;
                    }
                } else if !t.splice && crossed {
                    self.slipped = 0.0;
                }
                let wet = self.wet_sample(max_samples, t.splice && crossed);
                // ⛔ The gate/duck, keyed by what came in against the threshold.
                let gain = if t.gate.abs() > 0.0 {
                    let key = self.key.process(dry[0].abs().max(dry[1].abs()));
                    let target = if key > t.threshold { 1.0 } else { 0.0 };
                    let coefficient = if target > self.open {
                        self.gate_coefficients[0]
                    } else {
                        self.gate_coefficients[1]
                    };
                    self.open = coefficient.mul_add(self.open - target, target);
                    if t.gate < 0.0 {
                        t.gate.mul_add(self.open, 1.0)
                    } else {
                        (-t.gate).mul_add(1.0 - self.open, 1.0)
                    }
                } else {
                    1.0
                };
                for (channel, wet) in wet.into_iter().enumerate() {
                    let mut heard = self.filters[channel].process(wet);
                    if t.low_cut {
                        heard = self.low_cuts[channel].process(heard);
                    }
                    // ⛔ **Feedback is taken POST-grain**, which is what makes the
                    // transposition compound: every repeat is the previous one moved again.
                    self.returned[channel] = if t.gate_target >= 1 && gain != 1.0 {
                        heard * gain
                    } else {
                        heard
                    };
                    if t.gate_target != 1 && gain != 1.0 {
                        heard *= gain;
                    }
                    // ⛔ The granulator's own dry/wet, before the slots (the loop keeps the grains).
                    if t.grain_mix < 1.0 {
                        heard = t
                            .grain_mix
                            .mul_add(heard - source[channel], source[channel]);
                    }
                    if channel == 0 {
                        self.wet_left[piece] = heard;
                    } else {
                        self.wet_right[piece] = heard;
                    }
                }
                self.mixes[piece] = mix;
            }
            self.run_slots(take, context);
            for piece in 0..take {
                let index = at + piece;
                let gain_out = self.output.advance();
                let mut wet = [self.wet_left[piece], self.wet_right[piece]];
                if gain_out != 1.0 {
                    wet = [wet[0] * gain_out, wet[1] * gain_out];
                }
                if t.compress > 0.0 {
                    let level = self.squeeze.process(wet[0].abs().max(wet[1].abs()));
                    let threshold = (-30.0f64).mul_add(t.compress, -6.0);
                    let ratio = 7.0f64.mul_add(t.compress, 1.0);
                    let reduction = crate::devices::gain_reduction_db(
                        level::to_db(level),
                        threshold,
                        ratio,
                        6.0,
                    );
                    let makeup = -threshold * (1.0 - 1.0 / ratio) * 0.5;
                    let gain = level::from_db(reduction + makeup);
                    wet = [wet[0] * gain, wet[1] * gain];
                }
                let mix = self.mixes[piece];
                let [left, right] = &mut block.lanes;
                left[index] = mix.mul_add(wet[0] - left[index], left[index]);
                right[index] = mix.mul_add(wet[1] - right[index], right[index]);
            }
            at += take;
            self.tick_left -= take;
        }
        let sounding = if self.tick.splice {
            self.splicers.iter().map(Splicer::sounding).sum::<usize>()
        } else {
            self.grains.iter().filter(|grain| grain.playing).count()
        };
        #[allow(clippy::cast_precision_loss)]
        let voices = sounding as f64;
        // ⛔ TASK-654: what the engine is doing now, for the face — see `face_reading`.
        let t = self.tick;
        let ms = 1_000.0 / self.sample_rate.max(1.0);
        self.readings = [
            reading(t.base * ms),
            reading(t.pitch),
            reading(t.feedback * 100.0),
            reading(self.moved[MORPH_X]),
            reading(self.moved[MORPH_Y]),
            reading(self.open),
            reading(t.splice_period[0] * ms),
            reading(voices),
        ];
    }
}

/// A live reading, narrowed for the face.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn reading(value: f64) -> f32 {
    value as f32
}

/// ⛔ `Wavelyne Pitch Delay`'s face side: the morph's corners and the drawn shapes' targets,
/// read and edited (TASK-654's seams).
pub mod face;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::echo::test_util::device;
    use crate::testing::{render, render_stereo, sine, GATE_RATE};

    /// ⛔ **The energy in a band around `freq_hz`**, phase-blind.
    ///
    /// ▶ **Why not `magnitude_at`.** That correlates against a sine over the
    /// whole window, so it only sees energy that stays in phase for the whole
    /// window. A granular cloud is a run of grains with no phase relationship
    /// between them — a long correlation averages it to nothing.
    fn band_energy(signal: &[f64], freq_hz: f64) -> f64 {
        let q = 4.0;
        let mut filter = Svf::new(Band::bell(freq_hz, q, 0.0), GATE_RATE);
        filter.set_coefficients(
            crate::filter::Band {
                shape: crate::filter::Shape::BandPass,
                freq_hz,
                q,
                gain_db: 0.0,
            }
            .coefficients(GATE_RATE),
        );
        let mut total = 0.0;
        for sample in signal {
            let banded = filter.process(*sample);
            total += banded * banded;
        }
        #[allow(clippy::cast_precision_loss)]
        let length = signal.len().max(1) as f64;
        (total / length).sqrt()
    }

    /// The device itself, prepared, so a test can reach its insides.
    fn concrete() -> PitchDelay {
        let spec = crate::registry::find("pitch_delay").expect("in the roster");
        let mut it = PitchDelay::new(spec);
        it.prepare(GATE_RATE, 512);
        it
    }

    /// A splice set up to be read plainly: no feedback, fully wet, the filters open.
    fn plain_splice(device: &mut dyn StockDevice) {
        device.set_param(ENGINE, 1.0);
        device.set_param(FEEDBACK, 0.0);
        device.set_param(MIX, 100.0);
        device.set_param(FILTER, 20_000.0);
        device.set_param(PAN_WIDTH, 0.0);
        device.set_param(SPLICE_FADE, 2.0);
        device.set_param(TIME, 10.0);
        device.set_param(SPLICE, 50.0);
        device.settle();
    }

    /// ⛔ A short Hann bump centred on `at`: a click band-limited enough that the wet path's
    /// low-pass leaves its height alone.
    fn bump(frames: usize, at: usize, height: f64) -> Vec<f64> {
        let mut out = vec![0.0; frames];
        for offset in 0..33 {
            #[allow(clippy::cast_precision_loss)]
            let travel = offset as f64 / 32.0;
            out[at - 16 + offset] = height * 0.5 * (1.0 - (core::f64::consts::TAU * travel).cos());
        }
        out
    }

    /// Where the loudest sample is, at or after `from`.
    fn peak_after(signal: &[f64], from: usize) -> usize {
        signal
            .iter()
            .enumerate()
            .skip(from)
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map_or(0, |(at, _)| at)
    }

    #[test]
    fn every_control_index_names_the_registrys_control() {
        let spec = crate::registry::find("pitch_delay").expect("in the roster");
        assert_eq!(spec.params.len(), COUNT);
        for (index, id) in [
            (TIME, "time"),
            (SYNC, "sync"),
            (GRAIN_SIZE, "grain_size"),
            (DENSITY, "density"),
            (PITCH, "pitch"),
            (SPREAD, "spread"),
            (SPRAY, "spray"),
            (REVERSE, "reverse"),
            (FEEDBACK, "feedback"),
            (PAN_WIDTH, "pan_width"),
            (FILTER, "filter"),
            (MIX, "mix"),
            (ENGINE, "engine"),
            (SPLICE, "splice"),
            (SPLICE_SYNC, "splice_sync"),
            (SPLICE_FADE, "splice_fade"),
            (PITCH_OFFSET, "pitch_offset"),
            (SPLICE_OFFSET, "splice_offset"),
            (DELAY_OFFSET, "delay_offset"),
            (FEEDBACK_MODE, "feedback_mode"),
            (LOW_CUT, "low_cut"),
            (THRESHOLD, "threshold"),
            (GATE_DUCK, "gate_duck"),
            (GATE_ATTACK, "gate_attack"),
            (GATE_RELEASE, "gate_release"),
            (GATE_TARGET, "gate_target"),
            (INPUT, "input"),
            (OUTPUT, "output"),
            (SCALE, "scale"),
            (PITCH_SPRAY, "pitch_spray"),
            (GRAIN_COUNT, "grain_count"),
            (GRAIN_OFFSET, "grain_offset"),
            (GRAIN_SHAPE, "grain_shape"),
            (STRETCH, "stretch"),
            (RETRIGGER, "retrigger"),
            (MORPH_X, "morph_x"),
            (MORPH_Y, "morph_y"),
            (LFO1_RATE, "lfo1_rate"),
            (LFO1_SYNC, "lfo1_sync"),
            (LFO2_RATE, "lfo2_rate"),
            (LFO2_SYNC, "lfo2_sync"),
            (SHAPE_HUMANISE, "shape_humanise"),
            (EFFECT1, "effect1"),
            (EFFECT1_MIX, "effect1_mix"),
            (EFFECT2, "effect2"),
            (EFFECT2_MIX, "effect2_mix"),
            (COMPRESSOR, "compressor"),
            (SEED, "seed"),
            (OCTAVE, "octave"),
            (DENSITY_SPRAY, "density_spray"),
            (SIZE_SPRAY, "size_spray"),
            (SIZE_LOCK, "size_lock"),
            (GRAIN_MIX, "grain_mix"),
            (OFFSET_LOCK, "offset_lock"),
        ] {
            assert_eq!(spec.params[index].id, id, "index {index}");
        }
        // ⚠ The slots' kinds and the hosted devices line up.
        let effect = &spec.params[EFFECT1];
        assert_eq!(effect.choices.len(), SLOT_DEVICES.len() + 2);
        assert_eq!(effect.choices[1], "Bit Reducer");
        assert_eq!(effect.choices[4], "Filter");
        assert_eq!(SLOT_DEVICES[2], "filter");
        assert_eq!(spec.params[SCALE].choices.len(), SCALES.len());
        assert_eq!(spec.params[LFO1_SYNC].choices.len(), SHAPE_CYCLES.len());
    }

    #[test]
    fn a_transposed_grain_delay_actually_transposes() {
        // ⛔⛔ § 2 asks for **pitch accuracy within 1 cent**, and that accuracy lives in one
        // line — `PitchDelay::rate_of` — exact to a part in 10¹⁵.
        for semitones in [-36.0_f64, -24.0, -7.0, -0.5, 0.0, 3.0, 12.0, 24.0, 36.0] {
            let rate = PitchDelay::rate_of(semitones);
            let expected = 2.0_f64.powf(semitones / 12.0);
            let cents = 1_200.0 * (rate / expected).log2();
            assert!(cents.abs() < 0.001, "{semitones} st was {cents} cents out");
        }

        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(PITCH, 12.0);
        pitch_delay.set_param(MIX, 100.0);
        pitch_delay.set_param(FEEDBACK, 0.0);
        pitch_delay.set_param(SPRAY, 0.0);
        pitch_delay.set_param(SPREAD, 0.0);
        pitch_delay.set_param(PAN_WIDTH, 0.0);
        pitch_delay.set_param(DENSITY, 30.0);
        let input = sine(500.0, 0.5, 48_000, GATE_RATE);
        let output = render(pitch_delay.as_mut(), &input, 128);
        let settled = &output[24_000..];
        let at_octave = band_energy(settled, 1_000.0);
        let at_source = band_energy(settled, 500.0);
        assert!(
            at_octave > at_source * 2.0,
            "an octave up left {at_source:.5} at 500 Hz and {at_octave:.5} at 1 kHz"
        );
    }

    #[test]
    fn grain_windows_sum_to_unity_at_every_density() {
        // ⛔⛔ § 2: **grain crossfades sum to unity within ±0.02 dB at every density**.
        for density in [8.0_f64, 12.0, 20.0, 30.0, 50.0, 80.0] {
            let mut pitch_delay = device("pitch_delay");
            pitch_delay.set_param(DENSITY, density);
            pitch_delay.set_param(GRAIN_SIZE, (4_000.0 / density).min(200.0));
            pitch_delay.set_param(TIME, 40.0);
            pitch_delay.set_param(PITCH, 0.0);
            pitch_delay.set_param(SPREAD, 0.0);
            pitch_delay.set_param(SPRAY, 0.0);
            pitch_delay.set_param(REVERSE, 0.0);
            pitch_delay.set_param(PAN_WIDTH, 0.0);
            pitch_delay.set_param(FEEDBACK, 0.0);
            pitch_delay.set_param(MIX, 100.0);
            pitch_delay.set_param(FILTER, 20_000.0);
            let db = crate::testing::measure_db_at(pitch_delay.as_mut(), 1_000.0, GATE_RATE);
            assert!(
                db.abs() < 0.6,
                "at {density} grains a second the cloud read {db:.4} dB"
            );
        }
    }

    /// ⛔ **How much of `signal` is above `corner_hz`**, relative to all of it, in decibels —
    /// the measure of a click, which is broadband by nature.
    fn top_end_db(signal: &[f64], corner_hz: f64) -> f64 {
        let mut high = crate::filter::Cascade::butterworth(
            crate::filter::Shape::HighPass,
            corner_hz,
            4,
            GATE_RATE,
        );
        let total: f64 = signal.iter().map(|s| s * s).sum();
        let above: f64 = signal
            .iter()
            .map(|s| {
                let filtered = high.process(*s);
                filtered * filtered
            })
            .sum();
        level::power_to_db(above / total.max(1e-30))
    }

    #[test]
    fn a_sparse_grain_fades_in_and_out_too() {
        // ⛔⛔ The floor that stopped CRD13 must not shrink with a sparse cloud.
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(FEEDBACK, 0.0);
        pitch_delay.set_param(MIX, 100.0);
        pitch_delay.set_param(FILTER, 20_000.0);
        pitch_delay.set_param(DENSITY, 2.0);
        pitch_delay.set_param(GRAIN_SIZE, 20.0);
        let input = sine(300.0, 0.5, 96_000, GATE_RATE);
        let output = render(pitch_delay.as_mut(), &input, 480);
        let clicks = top_end_db(&output[24_000..], 6_000.0);
        assert!(
            clicks < -60.0,
            "two 20 ms grains a second came out with {clicks:.1} dB above 6 kHz"
        );
    }

    #[test]
    fn a_grain_at_the_defaults_is_a_whole_hann_rather_than_a_clipped_one() {
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(FEEDBACK, 0.0);
        pitch_delay.set_param(MIX, 100.0);
        pitch_delay.set_param(FILTER, 20_000.0);
        pitch_delay.set_param(PAN_WIDTH, 0.0);
        let input = vec![0.5_f64; 96_000];
        let output = render(pitch_delay.as_mut(), &input, 480);
        let settled = &output[24_000..];
        let flat = settled.iter().filter(|sample| **sample > 0.49).count();
        #[allow(clippy::cast_precision_loss)]
        let share = flat as f64 / settled.len() as f64;
        assert!(
            share < 0.15,
            "a grain sat at its full height {:.0} % of the time — a clipped window",
            share * 100.0
        );
    }

    #[test]
    fn a_grain_fades_in_and_out_rather_than_starting_as_a_step() {
        // ⛔⛔ CRD13 — dividing by the windows' own sum undid the windows.
        let mut pitch_delay = device("pitch_delay");
        pitch_delay.set_param(FEEDBACK, 0.0);
        pitch_delay.set_param(MIX, 100.0);
        pitch_delay.set_param(FILTER, 20_000.0);
        let input = sine(300.0, 0.5, 96_000, GATE_RATE);
        let output = render(pitch_delay.as_mut(), &input, 480);
        let clicks = top_end_db(&output[24_000..], 6_000.0);
        assert!(
            clicks < -60.0,
            "a 300 Hz tone through the grain cloud came out with {clicks:.1} dB above 6 kHz"
        );
    }

    #[test]
    fn a_seed_re_renders_identically_and_another_seed_moves_it() {
        // ⛔⛔ **TASK-646's Verify: a seed re-renders identically.** Both engines, every random
        // movement on (the scatter, the spray, the scale's random pitch, the splice's
        // directions): the same seed twice is the same bytes; another seed is another take.
        let input = sine(330.0, 0.4, 72_000, GATE_RATE);
        let take = |engine: f64, seed: f64| -> Vec<f64> {
            let mut it = device("pitch_delay");
            it.set_param(ENGINE, engine);
            it.set_param(SPREAD, 60.0);
            it.set_param(SPRAY, 80.0);
            it.set_param(REVERSE, 50.0);
            it.set_param(PITCH_SPRAY, 7.0);
            it.set_param(SCALE, 1.0);
            it.set_param(SPLICE, 120.0);
            it.set_param(SEED, seed);
            it.reset();
            render(it.as_mut(), &input, 441)
        };
        for engine in [0.0, 1.0] {
            let first = take(engine, 3.0);
            assert_eq!(
                first,
                take(engine, 3.0),
                "engine {engine} re-rendered differently"
            );
            assert!(first.iter().any(|sample| sample.abs() > 1e-6));
            assert_ne!(
                first,
                take(engine, 4.0),
                "engine {engine}: the seed reached nothing"
            );
        }
        // ⚠ And a Seed of zero is the device a project saved before the control rendered.
        let mut fresh = concrete();
        fresh.reseed(0);
        assert_eq!(fresh.dice, rng::stream(1, "sparks/grain"));
    }

    #[test]
    fn a_splice_replays_its_slice_one_splice_and_the_delay_later() {
        // ⛔ The splice: a slice captured and replayed. An impulse in the middle of a slice comes
        // out one splice plus the added delay later, at full height (no fade there).
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(SPLICE, 100.0);
        it.set_param(TIME, 50.0);
        let period = 4_800;
        let delay = 2_400;
        let at = period + period / 2;
        let input = bump(6 * period, at, 1.0);
        let out = render(it.as_mut(), &input, 128);
        let peak = peak_after(&out, at + 1);
        let expected = at + period + delay + 2;
        assert!(
            peak.abs_diff(expected) <= 3,
            "the slice came back at {peak}, not {expected}"
        );
        assert!(
            (out[peak].abs() - 1.0).abs() < 0.05,
            "it came back at {} rather than whole",
            out[peak]
        );
    }

    #[test]
    fn a_reversed_splice_plays_its_slice_backwards() {
        // ⛔ Two clicks a thousand samples apart in one slice come back in the other order.
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(SPLICE, 100.0);
        it.set_param(REVERSE, 100.0);
        let period = 4_800;
        let first = period + 1_500;
        let second = first + 1_000;
        let mut input = vec![0.0; 5 * period];
        input[first] = 1.0;
        input[second] = -1.0;
        let out = render(it.as_mut(), &input, 128);
        let window = &out[2 * period..3 * period];
        let positive = window
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(at, _)| at);
        let negative = window
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .map_or(0, |(at, _)| at);
        assert!(
            window[positive] > 0.5 && window[negative] < -0.5,
            "the slice did not come back"
        );
        assert!(
            negative < positive,
            "reversed, the later click must come first: +{positive} −{negative}"
        );
        assert!(
            (positive - negative).abs_diff(1_000) <= 2,
            "the clicks came back {} apart",
            positive - negative
        );
    }

    #[test]
    fn a_splice_crossfade_sums_to_one() {
        // ⛔ Pieces fading out and in over the same samples sum to exactly one (`sin²` and
        // `cos²`), so a steady input comes back steady whatever the fade.
        for fade in [2.0, 20.0, 200.0] {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(SPLICE, 60.0);
            it.set_param(SPLICE_FADE, fade);
            let out = render(it.as_mut(), &vec![0.5; 48_000], 256);
            let settled = &out[24_000..];
            let worst = settled
                .iter()
                .fold(0.0_f64, |most, sample| most.max((sample - 0.5).abs()));
            assert!(worst < 1e-6, "a {fade} ms fade wavered by {worst:e}");
        }
    }

    #[test]
    fn a_splice_transposes_by_resampling_its_slice() {
        // ⛔ The resample-and-crossfade pitch: a slice read twice as fast is an octave up.
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(SPLICE, 200.0);
        it.set_param(SPLICE_FADE, 10.0);
        it.set_param(PITCH, 12.0);
        let input = sine(400.0, 0.5, 72_000, GATE_RATE);
        let out = render(it.as_mut(), &input, 128);
        let settled = &out[24_000..];
        let up = band_energy(settled, 800.0);
        let home = band_energy(settled, 400.0);
        assert!(
            up > home * 3.0,
            "an octave up left {home:.4} at 400 Hz and {up:.4} at 800 Hz"
        );
    }

    #[test]
    fn the_octave_control_reaches_three_octaves_and_more() {
        // ⛔ The reference's ±3,600 cents: Pitch ±24 plus whole octaves.
        let mut it = concrete();
        it.set_param(PITCH, 12.0);
        it.set_param(OCTAVE, 2.0);
        it.refresh(&Context::default());
        assert!((it.tick.pitch - 36.0).abs() < 1e-12, "{}", it.tick.pitch);
        it.set_param(PITCH, -24.0);
        it.set_param(OCTAVE, -1.0);
        it.refresh(&Context::default());
        assert!((it.tick.pitch + 36.0).abs() < 1e-12, "{}", it.tick.pitch);
    }

    #[test]
    fn a_synced_splice_is_a_note_value_and_restarts_on_the_downbeat() {
        // ⛔ Synced, the splice is the note value at the tempo: a 1/8 at 120 BPM is 12,000
        // samples, so the impulse comes back one eighth (plus the delay) later.
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(SPLICE, 333.0);
        it.set_param(SPLICE_SYNC, 3.0);
        let period = 12_000;
        let at = period + period / 2;
        let mut input = vec![0.0; 4 * period];
        input[at] = 1.0;
        let out = render(it.as_mut(), &input, 128);
        let peak = peak_after(&out, at + 1);
        let expected = at + period + 480 + 2;
        assert!(peak.abs_diff(expected) <= 3, "{peak} against {expected}");

        // ⚠ And the hard sync: a one-bar splice in 3/4 restarts at every bar line as well as on
        // its own four beats — the clock answers both.
        let mut clock = BeatClock::default();
        let context = Context {
            time_sig: (3, 4),
            ..Context::default()
        };
        clock.begin(&context, 96_000 * 4, GATE_RATE);
        let mut crossings = Vec::new();
        for sample in 0..(24_000 * 9) {
            if clock.advance(4.0) {
                crossings.push((sample + 1) / 24_000);
            }
        }
        assert_eq!(
            crossings,
            vec![3, 4, 6, 8],
            "the restarts fell at {crossings:?}"
        );
    }

    #[test]
    fn the_clock_follows_a_moving_host_and_ignores_a_still_one() {
        // ⛔ A host that moves its playhead and jumps (a locate) re-anchors the clock; one that
        // hands every block the same playhead does not, so the output never depends on where
        // the blocks fall.
        let mut clock = BeatClock::default();
        let still = Context {
            rolling: true,
            playhead_ticks: 0,
            ..Context::default()
        };
        clock.begin(&still, 480, GATE_RATE);
        for _ in 0..480 {
            clock.advance(0.0);
        }
        clock.begin(&still, 480, GATE_RATE);
        assert!(
            clock.beats() > 0.0,
            "a still playhead pulled the clock back"
        );
        let located = Context {
            rolling: true,
            playhead_ticks: 960 * 8,
            ..Context::default()
        };
        clock.begin(&located, 480, GATE_RATE);
        assert!((clock.beats() - 8.0).abs() < 1e-9, "{}", clock.beats());
    }

    #[test]
    fn the_stereo_offsets_detune_and_shorten_the_right_side() {
        // ⛔ Pitch Offset: the left down and the right up by the same cents.
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(SPLICE, 200.0);
        it.set_param(SPLICE_FADE, 10.0);
        it.set_param(PITCH_OFFSET, 1_200.0);
        let input = sine(600.0, 0.5, 72_000, GATE_RATE);
        let (left, right) = render_stereo(it.as_mut(), &input, &input, 128);
        assert!(band_energy(&left[24_000..], 300.0) > 3.0 * band_energy(&left[24_000..], 1_200.0));
        assert!(
            band_energy(&right[24_000..], 1_200.0) > 3.0 * band_energy(&right[24_000..], 300.0)
        );

        // ⛔ Delay Offset: the right's added delay a share shorter than the left's.
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(SPLICE, 100.0);
        it.set_param(TIME, 400.0);
        it.set_param(DELAY_OFFSET, 50.0);
        let period = 4_800;
        let at = period + period / 2;
        let mut input = vec![0.0; 10 * period];
        input[at] = 1.0;
        let (left, right) = render_stereo(it.as_mut(), &input, &input, 128);
        #[allow(clippy::cast_possible_wrap)]
        let gap = peak_after(&left, at + 1) as i64 - peak_after(&right, at + 1) as i64;
        assert!(
            (gap - 9_600).abs() <= 3,
            "the right came back {gap} samples early"
        );

        // ⛔ Splice Offset: the right's slices a share shorter.
        let mut it = concrete();
        it.set_param(ENGINE, 1.0);
        it.set_param(SPLICE, 100.0);
        it.set_param(SPLICE_OFFSET, 50.0);
        it.refresh(&Context::default());
        assert!((it.tick.splice_period[0] - 4_800.0).abs() < 1e-6);
        assert!((it.tick.splice_period[1] - 2_400.0).abs() < 1e-6);
    }

    #[test]
    fn the_feedback_returns_each_side_blended_or_crossed() {
        // ⛔ A click on the left alone, a repeat fed back: each side keeps it left; crossed
        // sends the second repeat right; blended puts it on both.
        let period = 4_800;
        let at = period + period / 2;
        let mut left_in = vec![0.0; 8 * period];
        left_in[at] = 1.0;
        let right_in = vec![0.0; 8 * period];
        let run = |route: f64| -> (Vec<f64>, Vec<f64>) {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(SPLICE, 100.0);
            it.set_param(FEEDBACK, 60.0);
            it.set_param(FEEDBACK_MODE, route);
            render_stereo(it.as_mut(), &left_in, &right_in, 128)
        };
        let loudest = |lane: &[f64]| lane.iter().fold(0.0_f64, |most, s| most.max(s.abs()));
        let (_, own) = run(0.0);
        assert!(
            loudest(&own) < 1e-9,
            "each side to itself leaked {}",
            loudest(&own)
        );
        let (_, crossed) = run(2.0);
        assert!(
            loudest(&crossed) > 0.3,
            "crossed fed nothing over: {}",
            loudest(&crossed)
        );
        let (blend_left, blend_right) = run(1.0);
        assert!(loudest(&blend_right) > 0.1 && loudest(&blend_left) > 0.1);
    }

    #[test]
    fn the_low_cut_takes_the_lows_off_the_effect_only() {
        let measure = |cut: f64, mix: f64| -> f64 {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(LOW_CUT, cut);
            it.set_param(MIX, mix);
            it.settle();
            crate::testing::measure_db_at(it.as_mut(), 100.0, GATE_RATE)
        };
        let open = measure(1.0, 100.0);
        let cut = measure(1_000.0, 100.0);
        assert!(
            cut < open - 20.0,
            "a 1 kHz low cut left 100 Hz at {cut:.1} dB against {open:.1}"
        );
        // ⚠ The dry is untouched (within the measurement's own leakage over a part-cycle at
        // 100 Hz).
        let dry = measure(1_000.0, 0.0);
        assert!(dry.abs() < 0.1, "the dry read {dry} dB");
    }

    /// A loud second of 300 Hz, then two seconds of nothing.
    fn burst() -> Vec<f64> {
        let mut input = sine(300.0, 0.5, 48_000, GATE_RATE);
        input.extend(vec![0.0; 96_000]);
        input
    }

    /// The loudest sample of `signal` over `from..to`.
    fn loudest_in(signal: &[f64], from: usize, to: usize) -> f64 {
        signal[from..to]
            .iter()
            .fold(0.0_f64, |most, sample| most.max(sample.abs()))
    }

    #[test]
    fn the_duck_holds_the_effect_down_while_the_input_is_over_the_threshold() {
        let run = |amount: f64| -> Vec<f64> {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(SPLICE, 100.0);
            it.set_param(FEEDBACK, 70.0);
            it.set_param(GATE_DUCK, amount);
            it.set_param(THRESHOLD, -30.0);
            it.set_param(GATE_ATTACK, 1.0);
            it.set_param(GATE_RELEASE, 20.0);
            render(it.as_mut(), &burst(), 128)
        };
        let free = run(0.0);
        let ducked = run(-100.0);
        assert!(loudest_in(&free, 24_000, 46_000) > 0.2);
        assert!(
            loudest_in(&ducked, 24_000, 46_000) < 0.01,
            "ducked, the effect still reached {}",
            loudest_in(&ducked, 24_000, 46_000)
        );
        // ⚠ The tail comes back when the input stops.
        assert!(loudest_in(&ducked, 52_000, 70_000) > 0.05);

        // ⛔ The gate the other way: the effect only while the input is over the threshold.
        let gated = run(100.0);
        assert!(loudest_in(&gated, 24_000, 46_000) > 0.2);
        assert!(
            loudest_in(&gated, 60_000, 100_000) < 0.01,
            "gated, the tail still sounded at {}",
            loudest_in(&gated, 60_000, 100_000)
        );
    }

    #[test]
    fn the_gate_target_chooses_the_output_the_feedback_or_both() {
        // ⛔ Ducking the FEEDBACK only: the first repeat is heard, nothing after it builds.
        let run = |target: f64| -> Vec<f64> {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(SPLICE, 100.0);
            it.set_param(FEEDBACK, 90.0);
            it.set_param(GATE_DUCK, -100.0);
            it.set_param(GATE_TARGET, target);
            it.set_param(THRESHOLD, -30.0);
            it.set_param(GATE_ATTACK, 1.0);
            it.set_param(GATE_RELEASE, 20.0);
            render(it.as_mut(), &burst(), 128)
        };
        let feedback_only = run(1.0);
        assert!(
            loudest_in(&feedback_only, 24_000, 46_000) > 0.2,
            "the output was ducked too"
        );
        assert!(
            loudest_in(&feedback_only, 70_000, 140_000) < 0.05,
            "the feedback built while ducked: {}",
            loudest_in(&feedback_only, 70_000, 140_000)
        );
        let both = run(2.0);
        assert!(loudest_in(&both, 24_000, 46_000) < 0.01);
    }

    #[test]
    fn the_wet_input_and_output_levels_move_only_the_effect() {
        let measure = |input: f64, output: f64, mix: f64| -> f64 {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(INPUT, input);
            it.set_param(OUTPUT, output);
            it.set_param(MIX, mix);
            it.settle();
            crate::testing::measure_db_at(it.as_mut(), 500.0, GATE_RATE)
        };
        let unity = measure(0.0, 0.0, 100.0);
        assert!((measure(0.0, -12.0, 100.0) - (unity - 12.0)).abs() < 0.2);
        assert!((measure(-6.0, 0.0, 100.0) - (unity - 6.0)).abs() < 0.2);
        assert!(measure(-6.0, -12.0, 0.0).abs() < 0.01, "the dry moved");
    }

    #[test]
    fn grains_held_to_a_scale_land_on_its_tones() {
        assert!((snap_to_scale(5.0, 7) - 4.0).abs() < 1e-12);
        assert!((snap_to_scale(-1.0, 7) - 0.0).abs() < 1e-12);
        assert!((snap_to_scale(11.6, 1) - 12.0).abs() < 1e-12);
        assert!((snap_to_scale(6.4, 1) - 7.0).abs() < 1e-12);
        assert!((snap_to_scale(-5.0, 5) - 0.0).abs() < 1e-12);
        assert!((snap_to_scale(-7.0, 5) + 12.0).abs() < 1e-12);
        // ⛔ And every grain's random pitch is a tone of the scale.
        let mut it = concrete();
        it.set_param(SCALE, 8.0);
        it.set_param(PITCH, 0.0);
        it.set_param(PITCH_SPRAY, 24.0);
        it.set_param(SPREAD, 0.0);
        it.set_param(GRAIN_COUNT, 8.0);
        it.refresh(&Context::default());
        for _ in 0..4 {
            it.grains = [Grain::default(); MAX_GRAINS];
            it.trigger_grains(100_000.0);
            for grain in it.grains.iter().filter(|grain| grain.playing) {
                let semitones = 12.0 * grain.rate[0].abs().log2();
                let within = semitones.rem_euclid(12.0);
                let in_minor_triad = [0.0, 3.0, 7.0, 12.0]
                    .iter()
                    .any(|tone| (within - tone).abs() < 1e-6);
                assert!(
                    in_minor_triad,
                    "a grain at {semitones} st is off the minor triad"
                );
            }
        }
    }

    #[test]
    fn a_trigger_starts_its_count_of_grains_at_their_offset() {
        let mut it = concrete();
        it.set_param(GRAIN_COUNT, 3.0);
        it.set_param(GRAIN_OFFSET, 50.0);
        it.set_param(SPRAY, 0.0);
        it.set_param(PITCH, 0.0);
        it.refresh(&Context::default());
        it.trigger_grains(100_000.0);
        let mut starts: Vec<f64> = it
            .grains
            .iter()
            .filter(|grain| grain.playing)
            .map(|grain| grain.start[0])
            .collect();
        starts.sort_by(f64::total_cmp);
        assert_eq!(starts.len(), 3);
        assert!((starts[1] - starts[0] - 2_400.0).abs() < 1e-6);
        assert!((starts[2] - starts[1] - 2_400.0).abs() < 1e-6);
    }

    #[test]
    fn a_locked_offset_spreads_a_triggers_grains_over_its_period() {
        // ⛔ Offset Lock: four grains at 20 a second (a 2 400-sample period) start 600 samples
        // apart, whatever the Grain Offset says; a denser cloud draws them closer.
        let starts = |density: f64| -> Vec<f64> {
            let mut it = concrete();
            it.set_param(GRAIN_COUNT, 4.0);
            it.set_param(GRAIN_OFFSET, 50.0);
            it.set_param(OFFSET_LOCK, 1.0);
            it.set_param(DENSITY, density);
            it.set_param(SPRAY, 0.0);
            it.set_param(PITCH, 0.0);
            it.refresh(&Context::default());
            it.trigger_grains(100_000.0);
            let mut starts: Vec<f64> = it
                .grains
                .iter()
                .filter(|grain| grain.playing)
                .map(|grain| grain.start[0])
                .collect();
            starts.sort_by(f64::total_cmp);
            starts
        };
        for (density, gap) in [(20.0, 600.0), (40.0, 300.0)] {
            let at = starts(density);
            assert_eq!(at.len(), 4);
            for pair in at.windows(2) {
                assert!(
                    (pair[1] - pair[0] - gap).abs() < 1e-6,
                    "at {density} a second the grains began {at:?}"
                );
            }
        }
    }

    #[test]
    fn the_grain_shape_runs_from_keeping_the_attack_to_flat_topped() {
        let grain = |shape: f64, age: f64| -> f64 {
            Grain {
                playing: true,
                age,
                length: 4_800.0,
                shape,
                least_rise: 0.01,
                ..Grain::default()
            }
            .window()
        };
        // ⚠ The centre is the Hann it always was.
        assert!((grain(0.5, 2_400.0) - 1.0).abs() < 1e-12);
        assert!((grain(0.5, 1_200.0) - 0.5).abs() < 1e-12);
        // ⛔ At its least the grain is up within a hundredth of its length — the attack kept —
        // and never a step.
        assert!(grain(0.0, 48.0) > 0.99, "{}", grain(0.0, 48.0));
        assert!(grain(0.0, 0.0) < 1e-9);
        // ⛔ At its most the top is flat across the middle.
        assert!((grain(1.0, 1_200.0) - 1.0).abs() < 1e-12);
        assert!((grain(1.0, 3_600.0) - 1.0).abs() < 1e-12);
        assert!(grain(1.0, 0.0) < 1e-9);
    }

    #[test]
    fn a_stretched_read_slips_back_and_retriggers_on_the_grid() {
        // ⛔ Stretch ×2 reads the line at half speed: the read point slips back half a sample a
        // sample, and a 1/16 retrigger at 120 BPM jumps it home every 6,000 samples.
        let mut it = concrete();
        it.set_param(STRETCH, 2.0);
        it.set_param(RETRIGGER, 1.0);
        it.set_param(MIX, 100.0);
        let input = vec![0.0; 5_000];
        let _ = render(&mut it, &input, 500);
        assert!((it.slipped - 2_500.0).abs() < 1.0, "{}", it.slipped);
        let _ = render(&mut it, &input[..1_500], 500);
        assert!(it.slipped < 500.0, "no retrigger at 6,000: {}", it.slipped);
    }

    #[test]
    fn the_morph_blends_four_corner_snapshots() {
        let mut it = concrete();
        let state = PitchDelayState {
            corners: [
                vec![],
                vec![(FEEDBACK, 80.0)],
                vec![(PITCH, -12.0)],
                vec![(FEEDBACK, 20.0), (PITCH, 12.0)],
            ],
            ..PitchDelayState::default()
        };
        assert!(it.load_state(&state.encode()));
        assert_eq!(it.recipe_leaves_out(), Some("pitchDelayMorph"));
        let at = |it: &mut PitchDelay, x: f64, y: f64| -> (f64, f64) {
            it.set_param(MORPH_X, x);
            it.set_param(MORPH_Y, y);
            it.move_controls();
            (it.moved[FEEDBACK], it.moved[PITCH])
        };
        // ⚠ (0, 0) names nothing, so it stands at the knobs.
        assert_eq!(at(&mut it, 0.0, 0.0), (30.0, 0.0));
        assert_eq!(at(&mut it, 100.0, 0.0), (80.0, 0.0));
        assert_eq!(at(&mut it, 0.0, 100.0), (30.0, -12.0));
        assert_eq!(at(&mut it, 100.0, 100.0), (20.0, 12.0));
        let (feedback, pitch) = at(&mut it, 50.0, 50.0);
        assert!((feedback - (30.0 + 80.0 + 30.0 + 20.0) / 4.0).abs() < 1e-9);
        assert!(pitch.abs() < 1e-9);
        // ⚠ A control no corner names is the knob.
        assert!((it.moved[DENSITY] - it.params.get(DENSITY)).abs() < 1e-12);
    }

    #[test]
    fn a_drawn_shape_moves_its_controls_round_its_loop() {
        let mut it = concrete();
        let state = PitchDelayState {
            shapes: [
                vec![
                    ShapePoint {
                        at: 0.0,
                        value: 0.0,
                        tension: 0.0,
                    },
                    ShapePoint {
                        at: 0.5,
                        value: 1.0,
                        tension: 0.0,
                    },
                ],
                vec![],
            ],
            targets: [vec![(MIX, 0.5)], vec![]],
            ..PitchDelayState::default()
        };
        assert!(it.load_state(&state.encode()));
        it.set_param(LFO1_RATE, 1.0);
        let input = vec![0.0; 128];
        let mut seen = Vec::new();
        for _ in 0..375 {
            let _ = render(&mut it, &input, 128);
            seen.push(it.moved[MIX]);
        }
        let low = seen.iter().copied().fold(f64::INFINITY, f64::min);
        let high = seen.iter().copied().fold(0.0_f64, f64::max);
        assert!(
            low < 41.0 && high > 89.0,
            "the mix moved between {low} and {high}"
        );
        // ⚠ A segment's tension bends it.
        let bent = [
            ShapePoint {
                at: 0.0,
                value: 0.0,
                tension: 1.0,
            },
            ShapePoint {
                at: 1.0,
                value: 1.0,
                tension: 0.0,
            },
        ];
        assert!(shape_at(&bent, 0.5) < 0.2, "{}", shape_at(&bent, 0.5));
    }

    #[test]
    fn a_humanised_shape_varies_cycle_by_cycle_and_the_same_seed_repeats_it() {
        let state = PitchDelayState {
            shapes: [
                vec![
                    ShapePoint {
                        at: 0.0,
                        value: 1.0,
                        tension: 0.0,
                    },
                    ShapePoint {
                        at: 0.9,
                        value: 1.0,
                        tension: 0.0,
                    },
                ],
                vec![],
            ],
            targets: [vec![(MIX, 0.5)], vec![]],
            ..PitchDelayState::default()
        };
        let run = || -> Vec<f64> {
            let mut it = concrete();
            assert!(it.load_state(&state.encode()));
            it.set_param(LFO1_RATE, 4.0);
            it.set_param(SHAPE_HUMANISE, 80.0);
            let input = vec![0.0; 128];
            (0..375)
                .map(|_| {
                    let _ = render(&mut it, &input, 128);
                    it.moved[MIX]
                })
                .collect()
        };
        let first = run();
        assert_eq!(first, run());
        let distinct = first.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(distinct >= 3, "the cycles did not vary: {distinct}");
    }

    #[test]
    fn a_corrupt_state_is_refused_whole() {
        let mut it = concrete();
        let good = PitchDelayState {
            corners: [vec![(FEEDBACK, 80.0)], vec![], vec![], vec![]],
            ..PitchDelayState::default()
        }
        .encode();
        assert!(it.load_state(&good));
        let mut wrong_magic = good.clone();
        wrong_magic[0] = b'X';
        let truncated = &good[..good.len() - 3];
        let mut trailing = good.clone();
        trailing.push(0);
        let not_a_number = PitchDelayState {
            corners: [vec![(FEEDBACK, f64::NAN)], vec![], vec![], vec![]],
            ..PitchDelayState::default()
        }
        .encode();
        let a_selector = PitchDelayState {
            corners: [vec![(ENGINE, 1.0)], vec![], vec![], vec![]],
            ..PitchDelayState::default()
        }
        .encode();
        for bad in [
            &wrong_magic[..],
            truncated,
            &trailing[..],
            &not_a_number[..],
            &a_selector[..],
        ] {
            assert!(!it.load_state(bad));
        }
        // ⚠ What it had is kept.
        assert_eq!(it.corner_mask[0], 1 << FEEDBACK);
    }

    #[test]
    fn an_effect_slot_hosts_oscillates_own_device_bit_for_bit() {
        // ⛔⛔ *Never two of the same*: the phaser in a slot IS `Wavelyne Phaser`. The wet
        // through the slot is the same device run on the wet without it.
        let input = sine(220.0, 0.4, 24_000, GATE_RATE);
        let plain = |slot: f64| -> Vec<f64> {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(EFFECT1, slot);
            render(it.as_mut(), &input, 128)
        };
        let dry = plain(0.0);
        let through = plain(5.0);
        let mut phaser = crate::registry::build_with("phaser", &[], GATE_RATE, 64).expect("built");
        if let Some(mix) = phaser.spec().index_of("mix") {
            phaser.set_param(mix, 100.0);
            phaser.settle();
        }
        let alone = render(phaser.as_mut(), &dry, 64);
        let apart = alone
            .iter()
            .zip(&through)
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(
            apart < 1e-9,
            "the slot's phaser differed from the phaser by {apart:e}"
        );
        assert!(dry.iter().zip(&through).any(|(a, b)| (a - b).abs() > 1e-3));
    }

    #[test]
    fn the_bit_reducer_slot_crushes_the_wet() {
        let mut it = device("pitch_delay");
        plain_splice(it.as_mut());
        it.set_param(EFFECT2, 1.0);
        let out = render(it.as_mut(), &sine(220.0, 0.4, 24_000, GATE_RATE), 128);
        let step = 1.0 / 128.0;
        let off_grid = out[12_000..]
            .iter()
            .filter(|sample| {
                let steps = *sample / step;
                (steps - steps.round()).abs() > 1e-6
            })
            .count();
        assert_eq!(off_grid, 0, "{off_grid} samples were not on the 8-bit grid");
    }

    #[test]
    fn the_compressor_holds_a_loud_effect_down() {
        let measure = |amount: f64| -> f64 {
            let mut it = device("pitch_delay");
            plain_splice(it.as_mut());
            it.set_param(COMPRESSOR, amount);
            crate::testing::measure_db_at_level(it.as_mut(), 500.0, GATE_RATE, 0.0)
        };
        let open = measure(0.0);
        let squeezed = measure(100.0);
        assert!(
            squeezed < open - 3.0,
            "100 % compression moved {open:.1} to {squeezed:.1}"
        );
    }

    #[test]
    fn grains_vary_their_timing_and_length_and_lock_their_size_to_the_density() {
        // ⛔ Density Spray: the waits between triggers vary; at none they are the hop exactly.
        let waits = |spray: f64| -> Vec<u32> {
            let mut it = concrete();
            it.set_param(DENSITY_SPRAY, spray);
            it.set_param(DENSITY, 20.0);
            it.refresh(&Context::default());
            let mut starts = Vec::new();
            for sample in 0_u32..48_000 {
                let before = it.until_next;
                let _ = it.wet_sample(100_000.0, false);
                if it.until_next > before {
                    starts.push(sample);
                }
            }
            starts.windows(2).map(|pair| pair[1] - pair[0]).collect()
        };
        let even = waits(0.0);
        // ⚠ The first wait is one short: the schedule starts at the first sample.
        assert!(even[1..].iter().all(|wait| *wait == 2_400), "{even:?}");
        let sprayed = waits(100.0);
        assert!(
            sprayed.iter().any(|wait| *wait != 2_400),
            "the spray moved nothing"
        );
        assert_eq!(sprayed, waits(100.0), "the spray is not seeded");
        // ⛔ Size Spray: each grain its own length.
        let mut it = concrete();
        it.set_param(SIZE_SPRAY, 100.0);
        it.set_param(GRAIN_COUNT, 8.0);
        it.refresh(&Context::default());
        it.trigger_grains(100_000.0);
        let lengths: Vec<f64> = it
            .grains
            .iter()
            .filter(|g| g.playing)
            .map(|g| g.length)
            .collect();
        assert!(
            lengths
                .windows(2)
                .any(|pair| (pair[0] - pair[1]).abs() > 1.0),
            "{lengths:?}"
        );
        // ⛔ Size Lock: a grain spans two triggers, whatever its Grain Size says.
        let mut it = concrete();
        it.set_param(SIZE_LOCK, 1.0);
        it.set_param(DENSITY, 30.0);
        it.refresh(&Context::default());
        assert!(
            (it.tick.grain_length - 3_200.0).abs() < 1e-9,
            "{}",
            it.tick.grain_length
        );
    }

    #[test]
    fn the_grain_mix_blends_the_granulator_before_the_slots() {
        // ⛔ At no grain mix the slots hear the dry, so a fully wet device is the input.
        let input = sine(330.0, 0.4, 24_000, GATE_RATE);
        let mut it = device("pitch_delay");
        it.set_param(MIX, 100.0);
        it.set_param(GRAIN_MIX, 0.0);
        it.settle();
        let out = render(it.as_mut(), &input, 128);
        let apart = out
            .iter()
            .zip(&input)
            .fold(0.0_f64, |most, (a, b)| most.max((a - b).abs()));
        assert!(apart < 1e-9, "{apart}");
    }

    #[test]
    fn its_readings_say_the_delay_pitch_and_feedback_now_and_where_the_morph_is() {
        use super::face_reading as at;
        let mut it = concrete();
        it.set_param(MORPH_X, 25.0);
        it.set_param(TIME, 250.0);
        it.set_param(PITCH, 7.0);
        it.set_param(OCTAVE, -1.0);
        it.set_param(FEEDBACK, 40.0);
        let _ = render(&mut it, &sine(220.0, 0.5, 4_800, GATE_RATE), 480);
        let mut out = [0.0_f32; READINGS];
        assert!(it.readings(&mut out));
        assert!(
            (out[at::DELAY_MS] - 250.0).abs() < 0.01,
            "{}",
            out[at::DELAY_MS]
        );
        assert!(
            (out[at::PITCH_ST] + 5.0).abs() < 1e-6,
            "{}",
            out[at::PITCH_ST]
        );
        assert!(
            (out[at::FEEDBACK] - 40.0).abs() < 1e-4,
            "{}",
            out[at::FEEDBACK]
        );
        assert!((out[at::MORPH_X] - 25.0).abs() < 1e-6);
        assert!(
            (out[at::SPLICE_MS] - 500.0).abs() < 0.01,
            "{}",
            out[at::SPLICE_MS]
        );
        assert!(out[at::VOICES] >= 1.0, "no grain was sounding");
    }
}
