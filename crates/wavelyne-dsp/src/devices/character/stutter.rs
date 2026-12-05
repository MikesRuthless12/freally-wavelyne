// ─────────────────────────────────────────────────────────────────────────────
// Wavelyne Stutter
// ─────────────────────────────────────────────────────────────────────────────
//
// ⛔⛔ **TASK-652 (Phase M13): the step-sequenced glitch.** Two layers:
//
// - **The random layer** it always had — slices fired by chance at the Slice division,
//   reversed, transposed, gated, repeated from up to four back, filtered — bit for bit what it
//   always rendered.
// - **The step lanes**: nineteen effect lanes in series (the order its own data), each a row of
//   up to 32 steps whose blocks switch the lane on: Repeat (a looper whose size, speed and pitch
//   ramp, nine direction patterns, decay, scatter, captured each block, endless or from just
//   before the block, held so it outlasts the rolling ring), Reverse, Gate (a pattern inside the
//   block), Tape Stop (four orders), Half Time (a granular stretch, seven windows), Scratch (four
//   strokes or by hand, three fader patterns), Pitch (the splice engine), Shuffle (random slices:
//   shuffled, repeated, reversed), Ring, Crush (the lo-fi's crusher), Distortion, Filter (`Wavelyne
//   Filter` hosted, crossfaded with a vowel formant), Phaser (`Wavelyne Phaser`), Modulation
//   (`Wavelyne Chorus` or `Wavelyne Flanger`), Delay (`Wavelyne Delay`), Reverb (`Wavelyne
//   Reverb`), Tuned (a chord of tuned combs), Spectral (filtered lines) and Level (volume, gain,
//   pan, width, a limiter). A bank of twelve patterns, picked by a control or by MIDI notes,
//   following the host, held, latched or free; per-lane mixers; per-step parameter locks with a
//   modulation source each; seeded randomise and mutate; four mix laws.
//
// ⛔ Never two of the same: Wavelyne Shaper keeps the drawn-curve side (TASK-649); every hosted
// lane IS the device it names. ⛔ Every random draw is seeded — the same seed re-renders
// identically.

use super::FLAT_Q;
use crate::delay::{DampedComb, DelayLine};
use crate::device::{Block, Context, DeviceSpec, NoteMessage, StockDevice, CHANNELS, READINGS};
use crate::devices::character::{CrushSettings, Crusher, TapeStop};
use crate::devices::echo::{reading, BeatClock, Hosted, SpliceSettings, Splicer};
use crate::devices::{Params, Smoothed};
use crate::envelope::{Detection, Follower};
use crate::filter::{flush_denormal, Band, Coefficients, Svf};
use crate::shaper::Curve;
use crate::{level, rng};

// `Wavelyne Stutter`'s control indices, in panel order.
/// How often it fires.
pub(super) const DENSITY: usize = 0;
/// How long a slice is.
pub(super) const SLICE: usize = 1;
/// How many play backwards.
pub(super) const REVERSE: usize = 2;
/// How far they may jump in pitch.
pub(super) const PITCH: usize = 3;
/// How much of a slice is heard.
pub(super) const GATE: usize = 4;
/// How many times one repeats.
pub(super) const REPEAT: usize = 5;
/// A filter on the stutter.
pub(super) const FILTER: usize = 6;
/// Dry/wet.
pub(super) const MIX: usize = 7;
/// The pattern's length, in steps.
pub(super) const STEPS: usize = 8;
/// How long a step is.
pub(super) const STEP_LENGTH: usize = 9;
/// The swing of every second step.
pub(super) const SWING: usize = 10;
/// Which of the twelve patterns plays.
pub(super) const PATTERN_SLOT: usize = 11;
/// Host, held, latched or free.
pub(super) const TRIGGER: usize = 12;
/// The octave whose notes pick the patterns.
pub(super) const PATTERN_OCTAVE: usize = 13;
/// How the dry and the wet are mixed.
pub(super) const MIX_LAW: usize = 14;
/// The master pan.
pub(super) const PAN: usize = 15;
/// The master level.
pub(super) const OUTPUT: usize = 16;
/// The seed every random draw is made under.
pub(super) const SEED: usize = 17;
/// Repeat's slice at the block's start.
pub(super) const REPEAT_SIZE: usize = 18;
/// Its slice at the block's end.
pub(super) const REPEAT_END: usize = 19;
/// How much each repeat loses.
pub(super) const REPEAT_DECAY: usize = 20;
/// How far each repeat moves in pitch.
pub(super) const REPEAT_PITCH: usize = 21;
/// The speed it ramps to.
pub(super) const REPEAT_SPEED: usize = 22;
/// Its direction pattern.
pub(super) const REPEAT_PATTERN: usize = 23;
/// How far each repeat is thrown across the field.
pub(super) const REPEAT_SCATTER: usize = 24;
/// Recaptured each block, or endless.
pub(super) const REPEAT_CAPTURE: usize = 25;
/// Reverse's segment.
pub(super) const REVERSE_SIZE: usize = 26;
/// Backward, or back and forth.
pub(super) const REVERSE_MODE: usize = 27;
/// The gate's sixteen steps, as bits.
pub(super) const GATE_PATTERN: usize = 28;
/// The gate's step.
pub(super) const GATE_RATE: usize = 29;
/// The gate's smoothing.
pub(super) const GATE_SMOOTH: usize = 30;
/// How much of the block the stop takes.
pub(super) const STOP_TIME: usize = 31;
/// How much the start takes.
pub(super) const START_TIME: usize = 32;
/// Which way round.
pub(super) const STOP_ORDER: usize = 33;
/// The ramp's bend.
pub(super) const STOP_CURVE: usize = 34;
/// Half Time's speed.
pub(super) const STRETCH_SPEED: usize = 35;
/// Its grain.
pub(super) const STRETCH_GRAIN: usize = 36;
/// Its jitter.
pub(super) const STRETCH_JITTER: usize = 37;
/// Its window.
pub(super) const STRETCH_WINDOW: usize = 38;
/// How far the scratch pulls back.
pub(super) const SCRATCH_AMOUNT: usize = 39;
/// How many strokes a block.
pub(super) const SCRATCH_SPEED: usize = 40;
/// The stroke's shape.
pub(super) const SCRATCH_CURVE: usize = 41;
/// The fader's pattern.
pub(super) const SCRATCH_FADER: usize = 42;
/// The pitch lane's shift.
pub(super) const PITCH_SHIFT: usize = 43;
/// How long it takes to get there.
pub(super) const PITCH_GLIDE: usize = 44;
/// Shuffle's shortest slice.
pub(super) const SHUFFLE_MIN: usize = 45;
/// Its longest.
pub(super) const SHUFFLE_MAX: usize = 46;
/// How far back it reaches.
pub(super) const SHUFFLE_RANGE: usize = 47;
/// The chance a slice is shuffled.
pub(super) const SHUFFLE_CHANCE: usize = 48;
/// The chance it repeats the last.
pub(super) const SHUFFLE_REPEAT: usize = 49;
/// The chance it plays backwards.
pub(super) const SHUFFLE_REVERSE: usize = 50;
/// The ring's carrier.
pub(super) const RING_FREQUENCY: usize = 51;
/// Ring to plain.
pub(super) const RING_DEPTH: usize = 52;
/// The carrier's wave.
pub(super) const RING_SHAPE: usize = 53;
/// The right carrier's phase.
pub(super) const RING_SPREAD: usize = 54;
/// The carrier following the input.
pub(super) const RING_FOLLOW: usize = 55;
/// The carrier's own movement.
pub(super) const RING_LFO_RATE: usize = 56;
/// How far it moves.
pub(super) const RING_LFO_AMOUNT: usize = 57;
/// The crush's bits.
pub(super) const CRUSH_BITS: usize = 58;
/// Its rate.
pub(super) const CRUSH_RATE: usize = 59;
/// Its depth law.
pub(super) const CRUSH_BIT_MODE: usize = 60;
/// Its rate law.
pub(super) const CRUSH_RATE_MODE: usize = 61;
/// Its drive.
pub(super) const CRUSH_DRIVE: usize = 62;
/// The distortion's curve.
pub(super) const DISTORTION_MODE: usize = 63;
/// Its drive.
pub(super) const DISTORTION_DRIVE: usize = 64;
/// Its tone.
pub(super) const DISTORTION_TONE: usize = 65;
/// The filter lane's mode.
pub(super) const LANE_FILTER_TYPE: usize = 66;
/// Its corner.
pub(super) const LANE_CUTOFF: usize = 67;
/// Its resonance.
pub(super) const LANE_RESONANCE: usize = 68;
/// The formant's vowel.
pub(super) const VOWEL: usize = 69;
/// Filter to formant.
pub(super) const VOWEL_BLEND: usize = 70;
/// The phaser lane's rate.
pub(super) const PHASER_RATE: usize = 71;
/// Its depth.
pub(super) const PHASER_DEPTH: usize = 72;
/// Chorus or flanger.
pub(super) const MOD_MODE: usize = 73;
/// Its rate.
pub(super) const MOD_RATE: usize = 74;
/// Its depth.
pub(super) const MOD_DEPTH: usize = 75;
/// The delay lane's time.
pub(super) const DELAY_TIME: usize = 76;
/// Its feedback.
pub(super) const DELAY_FEEDBACK: usize = 77;
/// The reverb lane's size.
pub(super) const REVERB_SIZE: usize = 78;
/// Its decay.
pub(super) const REVERB_DECAY: usize = 79;
/// The tuned lane's root note.
pub(super) const TUNED_NOTE: usize = 80;
/// Its chord.
pub(super) const TUNED_CHORD: usize = 81;
/// Its feedback, signed.
pub(super) const TUNED_FEEDBACK: usize = 82;
/// How many spectral lines.
pub(super) const SPECTRAL_LINES: usize = 83;
/// Their longest time.
pub(super) const SPECTRAL_TIME: usize = 84;
/// Their feedback.
pub(super) const SPECTRAL_FEEDBACK: usize = 85;
/// How their bands are spread.
pub(super) const SPECTRAL_SPREAD: usize = 86;
/// The level lane's volume.
pub(super) const LEVEL_VOLUME: usize = 87;
/// Its gain.
pub(super) const LEVEL_GAIN: usize = 88;
/// Its pan.
pub(super) const LEVEL_PAN: usize = 89;
/// Its width.
pub(super) const LEVEL_WIDTH: usize = 90;
/// Its limiter.
pub(super) const LEVEL_LIMITER: usize = 91;
/// Where a Manual scratch pulls the record to, a share of its amount.
pub(super) const SCRATCH_POSITION: usize = 92;
/// How many controls it has.
#[cfg(test)]
pub(super) const COUNT: usize = SCRATCH_POSITION + 1;

/// How many bars `Wavelyne Stutter`'s ring holds. ⚠ § 2 asks for four.
const STUTTER_BARS: f64 = 4.0;

/// The slice lengths it offers, in beats.
///
/// ⛔⛔ **THE LAST TWO WERE WRONG BY A FACTOR OF TWO** until 2026-09-17 — an eighth triplet is
/// a third of a beat. `feints_slices_are_the_beats_its_labels_name` holds it.
const STUTTER_SLICES: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 1.0 / 3.0, 1.0 / 6.0];

/// ⛔ How often the lanes read their controls, in frames of the device's own clock.
const TICK: usize = 32;

/// ⛔ The lanes, in their default order.
pub(crate) const LANES: usize = 19;

/// The most steps a pattern has.
pub(crate) const MAX_STEPS: usize = 32;

/// How many patterns a bank holds.
pub(crate) const PATTERNS: usize = 12;

/// How long a lane's own ring is, in seconds.
const LANE_RING_S: f64 = 2.5;

/// ⛔ How long the repeat's ring is, in seconds: a whole bar at 30 BPM, so the longest repeat
/// it offers fits at any tempo a project plays at (one longer is shortened to the ring).
const REPEAT_RING_S: f64 = 8.5;

/// The lanes by number.
mod lane {
    /// The looper.
    pub(super) const REPEAT: usize = 0;
    /// Backwards.
    pub(super) const REVERSE: usize = 1;
    /// A pattern of cuts.
    pub(super) const GATE: usize = 2;
    /// Slowing to a stop.
    pub(super) const TAPE_STOP: usize = 3;
    /// The granular stretch.
    pub(super) const HALF_TIME: usize = 4;
    /// The record pulled back and forth.
    pub(super) const SCRATCH: usize = 5;
    /// The splice engine's pitch.
    pub(super) const PITCH: usize = 6;
    /// Random slices.
    pub(super) const SHUFFLE: usize = 7;
    /// The ring modulator.
    pub(super) const RING: usize = 8;
    /// The crusher.
    pub(super) const CRUSH: usize = 9;
    /// The distortion.
    pub(super) const DISTORTION: usize = 10;
    /// `Wavelyne Filter` and the vowels.
    pub(super) const FILTER: usize = 11;
    /// `Wavelyne Phaser`.
    pub(super) const PHASER: usize = 12;
    /// `Wavelyne Chorus` or `Wavelyne Flanger`.
    pub(super) const MODULATION: usize = 13;
    /// `Wavelyne Delay`.
    pub(super) const DELAY: usize = 14;
    /// `Wavelyne Reverb`.
    pub(super) const REVERB: usize = 15;
    /// The tuned combs.
    pub(super) const TUNED: usize = 16;
    /// The filtered lines.
    pub(super) const SPECTRAL: usize = 17;
    /// Volume, pan, width and the limiter.
    pub(super) const LEVEL: usize = 18;
}

/// ⛔ The lanes that capture their own input and read it back (each has a ring).
const CAPTURING: [usize; 7] = [
    lane::REPEAT,
    lane::REVERSE,
    lane::TAPE_STOP,
    lane::HALF_TIME,
    lane::SCRATCH,
    lane::PITCH,
    lane::SHUFFLE,
];

/// ⛔ The lanes whose tails ring past their blocks: the block feeds them, and they are heard.
const SENDS: [usize; 4] = [lane::DELAY, lane::REVERB, lane::TUNED, lane::SPECTRAL];

/// ⛔ The controls each lane owns, its parameter-lock slots in order.
#[must_use]
pub(crate) fn lane_controls(which: usize) -> &'static [usize] {
    const TABLE: [&[usize]; LANES] = [
        &[
            REPEAT_SIZE,
            REPEAT_END,
            REPEAT_DECAY,
            REPEAT_PITCH,
            REPEAT_SPEED,
            REPEAT_PATTERN,
            REPEAT_SCATTER,
            REPEAT_CAPTURE,
        ],
        &[REVERSE_SIZE, REVERSE_MODE],
        &[GATE_PATTERN, GATE_RATE, GATE_SMOOTH],
        &[STOP_TIME, START_TIME, STOP_ORDER, STOP_CURVE],
        &[STRETCH_SPEED, STRETCH_GRAIN, STRETCH_JITTER, STRETCH_WINDOW],
        &[
            SCRATCH_AMOUNT,
            SCRATCH_SPEED,
            SCRATCH_CURVE,
            SCRATCH_FADER,
            SCRATCH_POSITION,
        ],
        &[PITCH_SHIFT, PITCH_GLIDE],
        &[
            SHUFFLE_MIN,
            SHUFFLE_MAX,
            SHUFFLE_RANGE,
            SHUFFLE_CHANCE,
            SHUFFLE_REPEAT,
            SHUFFLE_REVERSE,
        ],
        &[
            RING_FREQUENCY,
            RING_DEPTH,
            RING_SHAPE,
            RING_SPREAD,
            RING_FOLLOW,
            RING_LFO_RATE,
            RING_LFO_AMOUNT,
        ],
        &[
            CRUSH_BITS,
            CRUSH_RATE,
            CRUSH_BIT_MODE,
            CRUSH_RATE_MODE,
            CRUSH_DRIVE,
        ],
        &[DISTORTION_MODE, DISTORTION_DRIVE, DISTORTION_TONE],
        &[
            LANE_FILTER_TYPE,
            LANE_CUTOFF,
            LANE_RESONANCE,
            VOWEL,
            VOWEL_BLEND,
        ],
        &[PHASER_RATE, PHASER_DEPTH],
        &[MOD_MODE, MOD_RATE, MOD_DEPTH],
        &[DELAY_TIME, DELAY_FEEDBACK],
        &[REVERB_SIZE, REVERB_DECAY],
        &[TUNED_NOTE, TUNED_CHORD, TUNED_FEEDBACK],
        &[
            SPECTRAL_LINES,
            SPECTRAL_TIME,
            SPECTRAL_FEEDBACK,
            SPECTRAL_SPREAD,
        ],
        &[
            LEVEL_VOLUME,
            LEVEL_GAIN,
            LEVEL_PAN,
            LEVEL_WIDTH,
            LEVEL_LIMITER,
        ],
    ];
    TABLE.get(which).copied().unwrap_or(&[])
}

/// ⛔ The divisions the lanes' sizes and the step length offer, in quarter notes, in the
/// registry's `STUTTER_DIVISIONS` order. ⚠ A whole bar first: the repeat that holds the last bar.
const DIVISIONS: [f64; 10] = [
    4.0,
    2.0,
    1.0,
    0.5,
    1.0 / 3.0,
    0.25,
    1.0 / 6.0,
    0.125,
    1.0 / 12.0,
    0.0625,
];

/// The division `index` names, in quarter notes.
fn division(index: usize) -> f64 {
    DIVISIONS.get(index).copied().unwrap_or(0.25)
}

/// ⛔ The tuned lane's chords: semitones above the root, in `STUTTER_CHORDS` order.
const CHORDS: [[f64; 4]; 11] = [
    [0.0, 0.0, 0.0, 0.0],
    [0.0, 12.0, 24.0, -12.0],
    [0.0, 7.0, 12.0, 19.0],
    [0.0, 4.0, 7.0, 12.0],
    [0.0, 3.0, 7.0, 12.0],
    [0.0, 2.0, 7.0, 12.0],
    [0.0, 5.0, 7.0, 12.0],
    [0.0, 4.0, 7.0, 11.0],
    [0.0, 3.0, 7.0, 10.0],
    [0.0, 4.0, 7.0, 10.0],
    [0.0, 3.0, 6.0, 9.0],
];

/// ⛔ The spectral lines' band-passes' Q.
const SPECTRAL_Q: f64 = 6.0;
/// ⛔⛔ **The most the spectral loop gives back a pass** — Feedback at its most, and the ceiling on
/// whatever a lock or a modulation asks of it (TASK-653's fault).
const SPECTRAL_MOST: f64 = 0.95;
/// ⛔⛔ **The spectral lines' ceiling over what came in**: twice (+6 dB) the input's held peak.
/// ⚠ A safety, not a sound: a stable loop at an ordinary setting never reaches it; it holds a
/// sustained tone sitting on a line's resonance at the top of the Feedback, which a loop under
/// unity still builds up by its `1/(1 − feedback)`.
const SPECTRAL_CEILING: f64 = 2.0;
/// How finely [`spectral_overlap`] cuts each gap between two lines' centres.
const SPECTRAL_STRETCHES: u32 = 8;

/// ⛔ One spectral line's band-pass at `centre`: [`SPECTRAL_Q`] wide, ⛔ **its peak one**. ▶ It
/// peaked at its Q (+15.6 dB), and the loop passed unity at ordinary Feedback (TASK-653's fault).
fn spectral_band(centre: f64, rate: f64) -> Coefficients {
    Band::band_pass(centre, SPECTRAL_Q)
        .coefficients(rate)
        .normalised_band_pass(SPECTRAL_Q)
}

/// ⛔⛔ **The most the spectral lines' band-passes can add up to at any frequency — never under
/// it.** The loop is scaled by its inverse, so a pass gives back no more than its Feedback at any
/// frequency, however many lines there are and however they bunch (a scattered spread can lay
/// several on one frequency) — TASK-653's fault, the lane that rang at +40 LU.
///
/// ⚠ On the prewarped axis `w = tan(πf / rate)` each line's TPT band-pass is exactly its analog
/// prototype: `|H| = 1/√(1 + Q²(ρ − 1/ρ)²)` with `ρ = w / w_k`, one at its centre and falling
/// away either side. Beyond the outermost centres every term only falls, so the sum's most lies
/// between them; each gap between neighbouring centres is cut into [`SPECTRAL_STRETCHES`]
/// stretches, and over a stretch no term is above its value at the stretch's nearest point to
/// its centre — so the largest such sum bounds the sum from above. A delay's phase only takes
/// from a sum of magnitudes, never adds. ⚠ Allocates nothing: the centres are sorted in a copy
/// on the stack.
fn spectral_overlap(centres: &[f64], rate: f64) -> f64 {
    let mut warped = [0.0_f64; 32];
    let count = centres.len().min(warped.len());
    for (w, hz) in warped.iter_mut().zip(&centres[..count]) {
        *w = (core::f64::consts::PI * hz.clamp(1.0, rate * 0.4995) / rate).tan();
    }
    let warped = &mut warped[..count];
    warped.sort_unstable_by(f64::total_cmp);
    let q2 = SPECTRAL_Q * SPECTRAL_Q;
    let gain = |w: f64, centre: f64| {
        let ratio = w / centre;
        let off = ratio - ratio.recip();
        q2.mul_add(off * off, 1.0).sqrt().recip()
    };
    let mut most = 1.0_f64;
    for gap in warped.windows(2) {
        let (low, high) = (gap[0], gap[1]);
        let step = (high / low).powf(1.0 / f64::from(SPECTRAL_STRETCHES));
        let mut from = low;
        for _ in 0..SPECTRAL_STRETCHES {
            let to = (from * step).min(high);
            let sum: f64 = warped
                .iter()
                .map(|&centre| gain(centre.clamp(from, to), centre))
                .sum();
            most = most.max(sum);
            from = to;
        }
    }
    most
}

/// ⛔⛔ **The vowels' level before they are matched** (TASK-653's fault): their three formants,
/// weighted 1, ½ and ⅓, summed at the level that sits a vowel on pink noise — the long-term
/// spectrum of music — at the noise's own loudness (measured over the nine: within 0.6 LU). ▶
/// They were summed ×3, every vowel about 12.5 LU over pink noise, up to 15 over a mix and 25
/// over a sung line.
const VOWEL_LEVEL: f64 = 0.71;
/// ⛔ How long [`VowelMatch`] averages the two levels it matches, seconds: long enough that the
/// gain barely moves with the beat (a kit's kick and snare take different shares of a vowel).
const VOWEL_MATCH_S: f64 = 2.0;
/// ⛔ The momentary window [`VowelMatch`] never lets a vowel past its input over, seconds —
/// BS.1770's 400 ms.
const VOWEL_MOMENT_S: f64 = 0.4;
/// ⛔ How far [`VowelMatch`] moves a vowel from [`VOWEL_LEVEL`], either way, in decibels.
const VOWEL_MATCH_DB: f64 = 24.0;
/// How quickly [`VowelMatch`]'s gain glides to where it is going, seconds: down at once, so a
/// hit that rings a formant is not let past its input while the gain catches up, and up slowly.
const VOWEL_GLIDE_S: (f64, f64) = (0.005, 0.05);
/// ⛔ The vowels' ceiling over what came in: twice (+6 dB) the input's held peak.
const VOWEL_CEILING: f64 = 2.0;

/// ⛔⛔ **A vowel held to the level of what it filters** (TASK-653's fault). ▶ Narrow formants take
/// very different shares of different material — a kit has little where "Ah" rings, a sung line
/// lays its harmonics right on a formant — so no one level sits a vowel at the dry's on all of
/// them: at [`VOWEL_LEVEL`] they measured from 11 LU under a drum phrase to 12 over a sung line.
/// ⛔ So the vowel's loudness is held to the lane's input's, both K-weighted (BS.1770's two
/// stages, as `Svf`s): their powers averaged over [`VOWEL_MATCH_S`] — a running mean until that
/// much has been heard, so a first block is matched from its first hits — set the gain, and over
/// the momentary window ([`VOWEL_MOMENT_S`]) the vowel is never let past its input. The gain is
/// kept within ±[`VOWEL_MATCH_DB`] and glided ([`VOWEL_GLIDE_S`]); silence holds it. ⛔
/// And a ceiling for the moment the material changes faster than the average follows: the
/// vowel's peak is never over [`VOWEL_CEILING`] times the input's held peak.
#[derive(Clone, Copy, Debug)]
struct VowelMatch {
    /// The K-weighting's two stages, `[side][0 the input, 1 the vowel][stage]`.
    weighting: [[[Svf; 2]; 2]; CHANNELS],
    /// The input's and the vowel's K-weighted power over the momentary window.
    moment: [f64; 2],
    /// The input's and the vowel's K-weighted power, averaged over [`VOWEL_MATCH_S`].
    power: [f64; 2],
    /// Frames of signal heard, up to the average's length.
    heard: f64,
    /// The gain now, over [`VOWEL_LEVEL`].
    gain: f64,
    /// The ceiling's held input peak, and the frames left in its hold.
    held: (f64, f64),
    /// The ceiling's follower of the vowel's peak.
    answered: f64,
    /// Its rates, built for the rate: the average's length in frames, the momentary window's and
    /// the glide's shares a frame, the most it moves (a gain), the ceiling's hold in frames, its
    /// release and its follower's fall a frame.
    rates: VowelRates,
}

/// [`VowelMatch`]'s rates at one sample rate.
#[derive(Clone, Copy, Debug, Default)]
struct VowelRates {
    length: f64,
    moment: f64,
    glide: (f64, f64),
    most: f64,
    span: f64,
    release: f64,
    fall: f64,
}

impl VowelMatch {
    /// Unmatched, its weighting not yet built for a rate.
    fn new() -> Self {
        Self {
            weighting: [[[Svf::default(); 2]; 2]; CHANNELS],
            moment: [0.0; 2],
            power: [0.0; 2],
            heard: 0.0,
            gain: 1.0,
            held: (0.0, 0.0),
            answered: 0.0,
            rates: VowelRates::default(),
        }
    }

    /// ⛔ Built for `rate` — off the audio thread.
    fn prepare(&mut self, rate: f64) {
        // BS.1770's pre-filter (a shelf of +4 dB from 1.68 kHz) and its high-pass at 38 Hz.
        let shelf = Band::high_shelf(1_681.97, 0.7072, 4.0);
        let high_pass = Band::high_pass(38.135, 0.5003);
        for signal in self.weighting.iter_mut().flatten() {
            *signal = [Svf::new(shelf, rate), Svf::new(high_pass, rate)];
        }
        let span = 0.05 * rate;
        self.rates = VowelRates {
            length: VOWEL_MATCH_S * rate,
            moment: 1.0 - crate::filter::time_coefficient(VOWEL_MOMENT_S, rate),
            glide: (
                1.0 - crate::filter::time_coefficient(VOWEL_GLIDE_S.0, rate),
                1.0 - crate::filter::time_coefficient(VOWEL_GLIDE_S.1, rate),
            ),
            most: 10f64.powf(VOWEL_MATCH_DB / 20.0),
            span,
            release: 0.5f64.powf(span.recip()),
            fall: (-span.recip()).exp(),
        };
        self.reset();
    }

    /// Unmatched again.
    fn reset(&mut self) {
        for stage in self.weighting.iter_mut().flatten().flatten() {
            stage.reset();
        }
        self.moment = [0.0; 2];
        self.power = [0.0; 2];
        self.heard = 0.0;
        self.gain = 1.0;
        self.held = (0.0, 0.0);
        self.answered = 0.0;
    }

    /// ⛔ **One frame**: the lane's `input` and its `vowel`, both sides; the vowel back, matched
    /// and under its ceiling.
    fn process(&mut self, input: [f64; CHANNELS], vowel: [f64; CHANNELS]) -> [f64; CHANNELS] {
        let rates = self.rates;
        let mut weighed = [0.0; 2];
        for (side, filters) in self.weighting.iter_mut().enumerate() {
            for (signal, (stages, x)) in filters
                .iter_mut()
                .zip([input[side], vowel[side]])
                .enumerate()
            {
                let [shelf, high_pass] = stages;
                let k = high_pass.process(shelf.process(x));
                weighed[signal] = k.mul_add(k, weighed[signal]);
            }
        }
        let share = (self.heard + 1.0).recip().max(rates.length.recip());
        for ((moment, power), now) in self.moment.iter_mut().zip(&mut self.power).zip(weighed) {
            *moment = flush_denormal(rates.moment.mul_add(now - *moment, *moment));
            *power = flush_denormal(share.mul_add(now - *power, *power));
        }
        // ⚠ Only signal counts towards the running mean's start: −100 dB is none.
        if weighed[0] > 1e-10 {
            self.heard = (self.heard + 1.0).min(rates.length);
        }
        if self.power[0] > 1e-12 && self.power[1] > 1e-18 && self.moment[1] > 1e-18 {
            // ⛔ The long average sets the level; the momentary one is a ceiling on it. ▶ Matched
            // on the long average alone, a vowel that rings on some notes and not others came out
            // up to 4 LU over a sung line: the average answers a passage late, so its loud
            // passages began at the quiet ones' gain.
            let target = (self.power[0] / self.power[1])
                .min(self.moment[0] / self.moment[1])
                .sqrt()
                .clamp(rates.most.recip(), rates.most);
            let glide = if target < self.gain {
                rates.glide.0
            } else {
                rates.glide.1
            };
            self.gain = glide.mul_add(target - self.gain, self.gain);
        }
        let matched = [vowel[0] * self.gain, vowel[1] * self.gain];
        // ⛔ The ceiling: the input's peak held 50 ms, then halving every 50 ms; the vowel's
        // followed, at once up and 50 ms down.
        let coming = input[0].abs().max(input[1].abs());
        let (mut held, mut holding) = self.held;
        if coming >= held {
            held = coming;
            holding = rates.span;
        } else if holding > 0.0 {
            holding -= 1.0;
        } else {
            held = flush_denormal(held * rates.release);
        }
        self.held = (held, holding);
        let answer = matched[0].abs().max(matched[1].abs());
        self.answered = flush_denormal(answer.max(self.answered * rates.fall));
        let ceiling = VOWEL_CEILING * held;
        let under = if self.answered > ceiling {
            ceiling / self.answered
        } else {
            1.0
        };
        [matched[0] * under, matched[1] * under]
    }
}

/// ⛔ Nine vowels' first three formants, in hertz, in `STUTTER_VOWELS` order.
const VOWELS: [[f64; 3]; 9] = [
    [800.0, 1_150.0, 2_900.0],
    [400.0, 1_600.0, 2_700.0],
    [350.0, 1_700.0, 2_700.0],
    [270.0, 2_300.0, 3_000.0],
    [450.0, 800.0, 2_830.0],
    [325.0, 700.0, 2_530.0],
    [600.0, 1_000.0, 2_400.0],
    [500.0, 1_400.0, 2_500.0],
    [300.0, 870.0, 2_250.0],
];

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The bank — the device's own data
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ **One lane's mixer**: Glitch's filter and mixer on every module, and Effectrix's timing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaneMixer {
    /// 0 off, 1 low-pass, 2 high-pass, 3 band-pass, 4 notch.
    pub(crate) filter: u8,
    /// Its corner, in hertz.
    pub(crate) frequency: f64,
    /// Its Q.
    pub(crate) q: f64,
    /// The lane's dry/wet, `0.0 ..= 1.0`.
    pub(crate) mix: f64,
    /// Its pan, `-1.0 ..= 1.0`.
    pub(crate) pan: f64,
    /// Its level, `0.0 ..= 2.0`.
    pub(crate) volume: f64,
    /// 0 even, 1 triplet, 2 dotted, 3 free (its sizes at 120 BPM whatever the tempo).
    pub(crate) timing: u8,
}

impl Default for LaneMixer {
    fn default() -> Self {
        Self {
            filter: 0,
            frequency: 1_000.0,
            q: 0.707,
            mix: 1.0,
            pan: 0.0,
            volume: 1.0,
            timing: 0,
        }
    }
}

/// ⛔ **One per-step lock**: on this pattern's lane's step, the lane's control in `slot` is
/// moved by a source of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StepLock {
    /// Which pattern.
    pub(crate) pattern: u8,
    /// Which lane.
    pub(crate) lane: u8,
    /// Which step.
    pub(crate) step: u8,
    /// Which of the lane's controls (its place in [`lane_controls`]).
    pub(crate) slot: u8,
    /// 0 a fixed value, 1 a ramp, 2 a step sequence, 3 decaying pulses, 4 the input's
    /// envelope, 5 an attack-release envelope, 6 a sine, 7 a square, 8 a triangle, 9 a saw,
    /// 10 smoothed random.
    pub(crate) source: u8,
    /// The source's first number (`0.0 ..= 1.0` of the control's range).
    pub(crate) a: f64,
    /// Its second.
    pub(crate) b: f64,
    /// Its third (repeats, a rate, a count).
    pub(crate) c: f64,
}

/// The lock sources there are.
const LOCK_SOURCES: u8 = 11;

/// ⛔ **One pattern**: its length, its seed, and each lane's blocks — the steps covered and the
/// steps a block starts on, a bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pattern {
    /// Its own seed, so its randomness repeats.
    pub(crate) seed: u32,
    /// The steps each lane covers.
    pub(crate) on: [u32; LANES],
    /// The steps each lane's blocks start on.
    pub(crate) start: [u32; LANES],
}

/// ⛔⛔ **`Wavelyne Stutter`'s own data** — the bank of twelve patterns, the lanes' order, their
/// mixers and the per-step locks. ▶ The editor's moves are here too, as pure functions (fill,
/// clear, copy, randomise, mutate), each seeded, so the face's operations are one call and a
/// test.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StutterState {
    /// The patterns.
    pub(crate) patterns: [Pattern; PATTERNS],
    /// The lanes' processing order, a permutation.
    pub(crate) order: [u8; LANES],
    /// Each lane's mixer.
    pub(crate) mixers: [LaneMixer; LANES],
    /// The locks.
    pub(crate) locks: Vec<StepLock>,
}

impl Default for StutterState {
    fn default() -> Self {
        let mut order = [0_u8; LANES];
        for (at, slot) in order.iter_mut().enumerate() {
            *slot = u8::try_from(at).unwrap_or(0);
        }
        Self {
            patterns: [Pattern::default(); PATTERNS],
            order,
            mixers: [LaneMixer::default(); LANES],
            locks: Vec::new(),
        }
    }
}

/// The state blob's first four bytes.
const STATE_MAGIC: &[u8; 4] = b"STS1";

impl StutterState {
    /// ⛔ **The lanes some pattern plays** (TASK-679F) — a lane with no block in any pattern is
    /// never started, so its ring need hold nothing.
    pub(crate) fn lanes_played(&self) -> [bool; LANES] {
        core::array::from_fn(|lane| self.patterns.iter().any(|pattern| pattern.on[lane] != 0))
    }
}

/// ⛔ The ring a lane no pattern plays keeps (TASK-679F): a token, never read.
const IDLE_RING: usize = 8;

/// The most locks a bank holds.
pub(crate) const MAX_LOCKS: usize = 4_096;

/// ⚠ The editor's moves and the blob's writer are the face's to call (TASK-654), through
/// [`face::edit`].
impl StutterState {
    /// ⛔ A block on `lane` of `pattern` from `step` for `length` steps.
    pub(crate) fn paint(&mut self, pattern: usize, lane: usize, step: usize, length: usize) {
        let Some(it) = self.patterns.get_mut(pattern) else {
            return;
        };
        if lane >= LANES || step >= MAX_STEPS {
            return;
        }
        for at in step..(step + length.max(1)).min(MAX_STEPS) {
            it.on[lane] |= 1 << at;
        }
        it.start[lane] |= 1 << step;
    }

    /// ⛔ Empty `lane` of `pattern`.
    pub(crate) fn clear(&mut self, pattern: usize, lane: usize) {
        if let Some(it) = self.patterns.get_mut(pattern) {
            if lane < LANES {
                it.on[lane] = 0;
                it.start[lane] = 0;
            }
        }
    }

    /// ⛔ Fill `lane` of `pattern` with one-step blocks every `every` steps (1, 2, 4 or 8).
    pub(crate) fn fill(&mut self, pattern: usize, lane: usize, every: usize) {
        self.clear(pattern, lane);
        let every = every.clamp(1, 8);
        for step in (0..MAX_STEPS).step_by(every) {
            self.paint(pattern, lane, step, 1);
        }
    }

    /// ⛔ `from` copied over `to`, its locks with it. ⚠ A pattern copied onto itself is
    /// itself: nothing moves (it used to drop every lock it had, review of M13 slice 6).
    pub(crate) fn copy(&mut self, from: usize, to: usize) {
        if from >= PATTERNS || to >= PATTERNS || from == to {
            return;
        }
        self.patterns[to] = self.patterns[from];
        self.locks.retain(|lock| usize::from(lock.pattern) != to);
        let copied: Vec<StepLock> = self
            .locks
            .iter()
            .filter(|lock| usize::from(lock.pattern) == from)
            .map(|lock| StepLock {
                pattern: u8::try_from(to).unwrap_or(0),
                ..*lock
            })
            .collect();
        self.locks.extend(copied);
    }

    /// ⛔⛔ **Randomise `pattern`, seeded**: `strength` lanes (one, two or three at once) chosen
    /// by `weights` (each lane's likelihood, Glitch's weighting randomiser), each given blocks of
    /// one to four steps. ⚠ The same seed is the same pattern; another is another.
    pub(crate) fn randomise(
        &mut self,
        pattern: usize,
        seed: u64,
        strength: usize,
        weights: &[u8; LANES],
    ) {
        if pattern >= PATTERNS {
            return;
        }
        let mut dice = rng::stream(seed, "fx/feint/randomise");
        let total: u64 = weights.iter().map(|weight| u64::from(*weight)).sum();
        if total == 0 {
            return;
        }
        for which in 0..LANES {
            self.clear(pattern, which);
        }
        for _ in 0..strength.clamp(1, 3) {
            let mut pick = dice.below(total);
            let mut chosen = 0;
            for (at, weight) in weights.iter().enumerate() {
                let weight = u64::from(*weight);
                if pick < weight {
                    chosen = at;
                    break;
                }
                pick -= weight;
            }
            let mut step = 0;
            while step < MAX_STEPS {
                let length = usize::try_from(dice.below(4)).unwrap_or(0) + 1;
                if dice.unit() < 0.4 {
                    self.paint(pattern, chosen, step, length);
                }
                step += length;
            }
        }
        self.patterns[pattern].seed = u32::try_from(seed & 0xFFFF_FFFF).unwrap_or(0);
    }

    /// ⛔⛔ **Mutate `pattern`, seeded** — small moves of its blocks: each block shifted a step
    /// either way, or left, by a seeded draw. ⚠ Each lane's locks move with its blocks (a lock is
    /// read on its block's start), round the same 32 steps.
    pub(crate) fn mutate(&mut self, pattern: usize, seed: u64) {
        let Some(it) = self.patterns.get_mut(pattern) else {
            return;
        };
        let mut dice = rng::stream(seed, "fx/feint/mutate");
        let mut shifts = [0_i64; LANES];
        for (which, moved) in shifts.iter_mut().enumerate() {
            let (on, start) = (it.on[which], it.start[which]);
            let shift = dice.between(1);
            let rotate = |mask: u32| -> u32 {
                match shift {
                    1 => mask.rotate_left(1),
                    -1 => mask.rotate_right(1),
                    _ => mask,
                }
            };
            it.on[which] = rotate(on);
            it.start[which] = rotate(start);
            *moved = shift;
        }
        for lock in &mut self.locks {
            if usize::from(lock.pattern) != pattern {
                continue;
            }
            let shift = shifts.get(usize::from(lock.lane)).copied().unwrap_or(0);
            #[allow(clippy::cast_possible_wrap)]
            let steps = MAX_STEPS as i64;
            let moved = (i64::from(lock.step) + shift).rem_euclid(steps);
            lock.step = u8::try_from(moved).unwrap_or(lock.step);
        }
    }

    /// The blob.
    #[must_use]
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut out = STATE_MAGIC.to_vec();
        for pattern in &self.patterns {
            out.extend_from_slice(&pattern.seed.to_le_bytes());
            for (on, start) in pattern.on.iter().zip(&pattern.start) {
                out.extend_from_slice(&on.to_le_bytes());
                out.extend_from_slice(&start.to_le_bytes());
            }
        }
        out.extend_from_slice(&self.order);
        for mixer in &self.mixers {
            out.push(mixer.filter);
            for value in [mixer.frequency, mixer.q, mixer.mix, mixer.pan, mixer.volume] {
                #[allow(clippy::cast_possible_truncation)]
                out.extend_from_slice(&(value as f32).to_le_bytes());
            }
            out.push(mixer.timing);
        }
        let count = u16::try_from(self.locks.len().min(MAX_LOCKS)).unwrap_or(0);
        out.extend_from_slice(&count.to_le_bytes());
        for lock in self.locks.iter().take(MAX_LOCKS) {
            out.extend_from_slice(&[lock.pattern, lock.lane, lock.step, lock.slot, lock.source]);
            for value in [lock.a, lock.b, lock.c] {
                #[allow(clippy::cast_possible_truncation)]
                out.extend_from_slice(&(value as f32).to_le_bytes());
            }
        }
        out
    }

    /// ⛔ **The blob read whole, or `None`** — a corrupt or hostile one refused entire.
    #[must_use]
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        let mut at = 0_usize;
        let mut take = |count: usize| -> Option<&[u8]> {
            let end = at.checked_add(count)?;
            let slice = bytes.get(at..end)?;
            at = end;
            Some(slice)
        };
        if take(4)? != STATE_MAGIC {
            return None;
        }
        let mut state = Self::default();
        let u32_of =
            |slice: &[u8]| -> Option<u32> { Some(u32::from_le_bytes(slice.try_into().ok()?)) };
        let f32_of = |slice: &[u8]| -> Option<f64> {
            let value = f32::from_le_bytes(slice.try_into().ok()?);
            value.is_finite().then_some(f64::from(value))
        };
        for pattern in &mut state.patterns {
            pattern.seed = u32_of(take(4)?)?;
            for which in 0..LANES {
                pattern.on[which] = u32_of(take(4)?)?;
                pattern.start[which] = u32_of(take(4)?)?;
            }
        }
        state.order.copy_from_slice(take(LANES)?);
        let mut seen = [false; LANES];
        for which in state.order {
            let slot = seen.get_mut(usize::from(which))?;
            if *slot {
                return None;
            }
            *slot = true;
        }
        for mixer in &mut state.mixers {
            let filter = take(1)?[0];
            let frequency = f32_of(take(4)?)?;
            let q = f32_of(take(4)?)?;
            let mix = f32_of(take(4)?)?;
            let pan = f32_of(take(4)?)?;
            let volume = f32_of(take(4)?)?;
            let timing = take(1)?[0];
            let sane = filter <= 4
                && (20.0..=20_000.0).contains(&frequency)
                && (0.1..=20.0).contains(&q)
                && (0.0..=1.0).contains(&mix)
                && (-1.0..=1.0).contains(&pan)
                && (0.0..=2.0).contains(&volume)
                && timing <= 3;
            if !sane {
                return None;
            }
            *mixer = LaneMixer {
                filter,
                frequency,
                q,
                mix,
                pan,
                volume,
                timing,
            };
        }
        let count = usize::from(u16::from_le_bytes(take(2)?.try_into().ok()?));
        if count > MAX_LOCKS {
            return None;
        }
        for _ in 0..count {
            let head = take(5)?;
            let lock = StepLock {
                pattern: head[0],
                lane: head[1],
                step: head[2],
                slot: head[3],
                source: head[4],
                a: f32_of(take(4)?)?,
                b: f32_of(take(4)?)?,
                c: f32_of(take(4)?)?,
            };
            let sane = usize::from(lock.pattern) < PATTERNS
                && usize::from(lock.lane) < LANES
                && usize::from(lock.step) < MAX_STEPS
                && usize::from(lock.slot) < lane_controls(usize::from(lock.lane)).len()
                && lock.source < LOCK_SOURCES
                && (0.0..=1.0).contains(&lock.a)
                && (0.0..=1.0).contains(&lock.b)
                && (0.0..=64.0).contains(&lock.c);
            if !sane {
                return None;
            }
            state.locks.push(lock);
        }
        (at == bytes.len()).then_some(state)
    }
}

/// ⛔ **Where a lane's block is at `step`** of a pattern `steps` long: the step it began on and
/// how many steps it lasts, or `None` where the lane is off. ⚠ A block begins where its start
/// bit is, or where the lane comes on after a step off.
#[must_use]
pub(crate) fn block_at(on: u32, start: u32, step: usize, steps: usize) -> Option<(usize, usize)> {
    let steps = steps.clamp(1, MAX_STEPS);
    if step >= steps || on & (1 << step) == 0 {
        return None;
    }
    let begins = |at: usize| start & (1 << at) != 0 || at == 0 || on & (1 << (at - 1)) == 0;
    let mut first = step;
    while !begins(first) {
        first -= 1;
    }
    let mut last = step;
    while last + 1 < steps && on & (1 << (last + 1)) != 0 && start & (1 << (last + 1)) == 0 {
        last += 1;
    }
    Some((first, last - first + 1))
}

// ─────────────────────────────────────────────────────────────────────────────
// The lanes' state
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ Where a lane is in its block this sample.
#[derive(Clone, Copy, Debug, Default)]
struct Event {
    /// Whether its block is playing.
    active: bool,
    /// Samples since the block began.
    age: f64,
    /// The block's length, in samples.
    length: f64,
    /// Whether this is the block's first sample.
    fresh: bool,
    /// The block's number, for its seeded draws.
    index: u64,
    /// The step (within the pattern) the block began on.
    first_step: usize,
}

/// ⛔ One pattern's block table: for each lane and step, where its block began and how long
/// it is, in steps.
type BlockTable = [[Option<(u8, u8)>; MAX_STEPS]; LANES];

/// The looper's state.
#[derive(Clone, Copy, Debug, Default)]
struct Looper {
    /// Where the capture began, in absolute samples.
    origin: f64,
    /// Which repeat it is on.
    repeat: u32,
    /// How far into the repeat.
    position: f64,
    /// This repeat's length.
    length: f64,
    /// Its gain.
    gain: f64,
    /// Its pan.
    pan: f64,
    /// Whether this repeat plays backwards.
    backward: bool,
    /// Whether anything has been captured (for the endless capture).
    captured: bool,
    /// ⛔ Whether the ring holds what it caught: nothing is written to it, so a repeat longer
    /// than the rolling ring, or an endless one blocks later, still reads its capture.
    held: bool,
    /// ⛔ The repeat's ring's own clock, in samples written to it — what `origin` is counted
    /// in. It stands still while the ring is held.
    head: f64,
}

/// The shuffler's state.
#[derive(Clone, Copy, Debug, Default)]
struct Shuffler {
    /// Where the slice reads from, in absolute samples.
    source: f64,
    /// The slice before it.
    last_source: f64,
    /// When the next slice begins (age).
    next: f64,
    /// This slice's length.
    length: f64,
    /// How far into it.
    position: f64,
    /// Whether it plays backwards.
    backward: bool,
    /// Whether it is live (unshuffled).
    live: bool,
    /// Which slice it is.
    count: u64,
}

/// The half-time grains: two, half a grain apart.
#[derive(Clone, Copy, Debug, Default)]
struct Stretch {
    /// Each grain's start (age) and source (absolute).
    grains: [(f64, f64); 2],
    /// Which grain starts next.
    turn: usize,
    /// The next start, in age.
    next: f64,
}

/// ⛔ The lanes and everything they keep.
struct Lanes {
    /// Each capturing lane's ring, two sides.
    rings: Vec<[DelayLine; CHANNELS]>,
    /// Each lane's current event.
    events: [Event; LANES],
    /// Each lane's crossfade gain.
    gains: [f64; LANES],
    /// The looper.
    looper: Looper,
    /// The tape stop, per side.
    tape: [TapeStop; CHANNELS],
    /// The stretch.
    stretch: Stretch,
    /// The pitch lane's splice, per side.
    splice: [Splicer; CHANNELS],
    /// The shuffler.
    shuffler: Shuffler,
    /// The gate's smoothed gain.
    gate: f64,
    /// The scratch's last pull and fader gain.
    scratch: (f64, f64),
    /// ⛔ Where a Manual scratch has the record now, slewed toward its Scratch Position.
    scratch_hand: f64,
    /// The ring's carrier phases and its LFO's.
    ring: ([f64; CHANNELS], f64),
    /// The ring's follower.
    ring_follow: Follower,
    /// The crusher.
    crusher: Crusher,
    /// The distortion's tone, per side.
    tone: [Svf; CHANNELS],
    /// The vowel formants, per side.
    vowels: [[Svf; 3]; CHANNELS],
    /// ⛔ The vowels held to the level of what they filter.
    vowel_match: VowelMatch,
    /// The tuned combs, per side.
    combs: Vec<[DampedComb; 4]>,
    /// The spectral lines' delay, per side.
    spectral: Vec<DelayLine>,
    /// The spectral lines' bands, per side.
    spectral_bands: Vec<[Svf; 32]>,
    /// The spectral loop's last output, per side.
    spectral_back: [f64; CHANNELS],
    /// ⛔ The spectral loop's gain — one over the most its band-passes add up to
    /// ([`spectral_overlap`]) — and the lines, spread and seed it was found for.
    spectral_loop: (f64, Option<(usize, usize, u64)>),
    /// ⛔ The spectral ceiling's held input peak, and the frames left in its hold.
    spectral_held: (f64, f64),
    /// ⛔ The spectral ceiling's follower of what the lines answer.
    spectral_answer: f64,
    /// The level lane's limiter follower.
    limiter: Follower,
    /// Each lane's mixer filter, per side.
    mixer_filters: [[Svf; CHANNELS]; LANES],
    /// The hosted devices: Filter, Phaser, Chorus, Flanger, Delay, Reverb.
    hosted: Vec<Hosted>,
    /// What each hosted device's controls were last set to.
    hosted_set: [[f64; 3]; 6],
    /// The splice's direction stream (never drawn: its slices never reverse).
    splice_dice: rng::Stream,
}

/// Which hosted device each hosted lane runs.
const HOSTED: [&str; 6] = ["filter", "phaser", "chorus", "flanger", "delay", "reverb"];

impl Lanes {
    /// Empty.
    fn new() -> Self {
        Self {
            rings: Vec::new(),
            events: [Event::default(); LANES],
            gains: [0.0; LANES],
            looper: Looper::default(),
            tape: [TapeStop::default(); CHANNELS],
            stretch: Stretch::default(),
            splice: [Splicer::default(); CHANNELS],
            shuffler: Shuffler::default(),
            gate: 0.0,
            scratch: (0.0, 0.0),
            scratch_hand: 0.0,
            ring: ([0.0, 0.0], 0.0),
            ring_follow: Follower::new(Detection::Peak, 0.005, 0.1, 48_000.0),
            crusher: Crusher::default(),
            tone: [Svf::default(); CHANNELS],
            vowels: [[Svf::default(); 3]; CHANNELS],
            vowel_match: VowelMatch::new(),
            combs: Vec::new(),
            spectral: Vec::new(),
            spectral_bands: Vec::new(),
            spectral_back: [0.0; CHANNELS],
            spectral_loop: (1.0, None),
            spectral_held: (0.0, 0.0),
            spectral_answer: 0.0,
            limiter: Follower::new(Detection::Peak, 0.0005, 0.08, 48_000.0),
            mixer_filters: [[Svf::default(); CHANNELS]; LANES],
            hosted: Vec::new(),
            hosted_set: [[f64::NAN; 3]; 6],
            splice_dice: rng::stream(0, "fx/feint/splice"),
        }
    }

    /// ⛔⛔ **Each capturing lane's ring as long as its lane needs — if a pattern plays it**
    /// (TASK-679F: the census found every ring built whether or not a block ever used it, 20 MB a
    /// Stutter). A lane no pattern plays keeps a token ring it never reads; a ring is rebuilt only
    /// when what its lane needs changed. ⚠ Off the audio thread: `prepare` and `load_state`.
    fn size_rings(&mut self, sample_rate: f64, played: &[bool; LANES]) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ring = (LANE_RING_S * sample_rate) as usize + 64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let repeat_ring = (REPEAT_RING_S * sample_rate) as usize + 64;
        if self.rings.len() != CAPTURING.len() {
            self.rings = CAPTURING
                .iter()
                .map(|_| [DelayLine::new(IDLE_RING), DelayLine::new(IDLE_RING)])
                .collect();
        }
        for (rings, which) in self.rings.iter_mut().zip(CAPTURING) {
            let length = match (played[which], which == lane::REPEAT) {
                (false, _) => IDLE_RING,
                (true, true) => repeat_ring,
                (true, false) => ring,
            };
            if rings[0].len() != DelayLine::new(length).len() {
                *rings = [DelayLine::new(length), DelayLine::new(length)];
            }
        }
    }

    /// ⛔ Sized and built for `sample_rate` — off the audio thread. ⚠ The rings are
    /// [`Self::size_rings`]'s, from the bank.
    fn prepare(&mut self, sample_rate: f64) {
        // ⚠ Each comb's line is built for the lowest note the lane offers (24, 32.7 Hz, and an
        // octave below it for the chords that reach down), so tuning one never grows it.
        let longest = sample_rate / 16.0;
        let comb = || DampedComb::new(longest, 0.5, 8_000.0, sample_rate);
        self.combs = (0..CHANNELS)
            .map(|_| [comb(), comb(), comb(), comb()])
            .collect();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let spectral = (2.1 * sample_rate) as usize + 64;
        self.spectral = (0..CHANNELS).map(|_| DelayLine::new(spectral)).collect();
        self.spectral_bands = (0..CHANNELS).map(|_| [Svf::default(); 32]).collect();
        // ⚠ The loop's gain was found at the old rate.
        self.spectral_loop = (1.0, None);
        self.vowel_match.prepare(sample_rate);
        self.ring_follow = Follower::new(Detection::Peak, 0.005, 0.1, sample_rate);
        self.limiter = Follower::new(Detection::Peak, 0.0005, 0.08, sample_rate);
        self.hosted = HOSTED
            .iter()
            .filter_map(|type_id| Hosted::build(type_id, sample_rate, &[("mix", 100.0)]))
            .collect();
        self.hosted_set = [[f64::NAN; 3]; 6];
    }

    /// Silence.
    fn reset(&mut self) {
        for pair in &mut self.rings {
            for line in pair {
                line.reset();
            }
        }
        for pair in &mut self.combs {
            for comb in pair {
                comb.reset();
            }
        }
        for line in &mut self.spectral {
            line.reset();
        }
        for bands in &mut self.spectral_bands {
            for band in bands {
                band.reset();
            }
        }
        for filters in self.mixer_filters.iter_mut() {
            for filter in filters {
                filter.reset();
            }
        }
        for filter in self.tone.iter_mut() {
            filter.reset();
        }
        for side in &mut self.vowels {
            for filter in side {
                filter.reset();
            }
        }
        self.vowel_match.reset();
        self.events = [Event::default(); LANES];
        self.gains = [0.0; LANES];
        self.looper = Looper::default();
        self.tape = [TapeStop::default(); CHANNELS];
        self.stretch = Stretch::default();
        self.splice = [Splicer::default(); CHANNELS];
        self.shuffler = Shuffler::default();
        self.gate = 0.0;
        self.scratch = (0.0, 0.0);
        self.scratch_hand = 0.0;
        self.ring = ([0.0, 0.0], 0.0);
        self.ring_follow.reset();
        self.crusher.reset();
        self.spectral_back = [0.0; CHANNELS];
        self.spectral_held = (0.0, 0.0);
        self.spectral_answer = 0.0;
        self.limiter.reset();
        for device in &mut self.hosted {
            device.idle();
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// The device
// ─────────────────────────────────────────────────────────────────────────────

/// `Wavelyne Stutter` — the stutter that re-rolls identically, and the step-sequenced glitch.
pub(crate) struct Stutter {
    /// Its controls.
    params: Params,
    /// The ring the random layer's slices come from.
    lines: Vec<DelayLine>,
    /// The random layer's filter, per channel.
    filter: [Svf; CHANNELS],
    /// ⛔ The seeded stream.
    dice: rng::Stream,
    /// How far into the current slice it is.
    into_slice: f64,
    /// How long the slice is, in samples.
    slice_length: f64,
    /// Whether the current slice is firing.
    firing: bool,
    /// How far back it reads.
    offset: f64,
    /// At what rate.
    rate: f64,
    /// How far into the read it is.
    read: f64,
    /// How much of the slice is heard.
    gate: f64,
    /// Which slice the layer is on, so the draw is indexed rather than streamed.
    step: u64,
    /// Dry/wet, smoothed.
    mix: Smoothed,
    /// The master level, smoothed.
    output: Smoothed,
    /// The bank.
    state: StutterState,
    /// ⛔ Where each pattern's lane's block is at each step, for the pattern's own length —
    /// solved off the audio thread when the bank or the length changes.
    blocks: Vec<BlockTable>,
    /// The length the block table was solved for.
    blocks_for: usize,
    /// ⛔ Which lock (an index into the bank's) sits on each pattern's lane's step.
    lock_at: Vec<[[u16; MAX_STEPS]; LANES]>,
    /// The lanes.
    lanes: Lanes,
    /// Whether any pattern has a block anywhere.
    any_blocks: bool,
    /// The transport.
    clock: BeatClock,
    /// Every sample since the device began — what the lanes' captures are counted in.
    now: f64,
    /// The pattern a MIDI note chose, if one did.
    midi_pattern: Option<usize>,
    /// How many notes are held.
    held: u32,
    /// Where a held or latched pattern began, in quarter notes.
    origin: Option<f64>,
    /// The seed the streams were drawn under.
    seeded: u64,
    /// Frames until the controls are read again.
    tick_left: usize,
    /// Live readings for the face: the step, the lanes playing, the pattern.
    readings: [f32; READINGS],
    /// The rate it was prepared at.
    sample_rate: f64,
}

impl Stutter {
    /// A new one at its defaults.
    pub(crate) fn new(spec: &'static DeviceSpec) -> Self {
        Self {
            params: Params::new(spec),
            lines: Vec::new(),
            filter: [Svf::default(); CHANNELS],
            dice: rng::stream(0, "fx/feint"),
            into_slice: 0.0,
            slice_length: 1.0,
            firing: false,
            offset: 0.0,
            rate: 1.0,
            read: 0.0,
            gate: 1.0,
            step: 0,
            mix: Smoothed::glide(1.0),
            output: Smoothed::glide(1.0),
            state: StutterState::default(),
            blocks: Vec::new(),
            blocks_for: 0,
            lock_at: Vec::new(),
            lanes: Lanes::new(),
            any_blocks: false,
            clock: BeatClock::default(),
            now: 0.0,
            midi_pattern: None,
            held: 0,
            origin: None,
            seeded: 0,
            tick_left: 0,
            readings: [0.0; READINGS],
            sample_rate: 48_000.0,
        }
    }

    /// ⛔ The seed under the Seed control, mixed so that zero is the stream the layer always
    /// drew — a project saved before the control renders as it did.
    fn seed(&self) -> u64 {
        u64::try_from(self.params.index_at(SEED)).unwrap_or(0)
    }

    /// The seed's mix into a stream's own.
    fn mixed(seed: u64) -> u64 {
        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// ⛔ **The block table and the lock table**, solved for the bank and a pattern length.
    /// Off the audio thread (`load_state`, `prepare`, `settle`).
    fn solve(&mut self) {
        // ⚠ Sized once (off the audio thread); after that solved in place, so a Steps control
        // moved by automation re-solves without an allocation.
        if self.blocks.len() != PATTERNS {
            self.blocks = vec![[[None; MAX_STEPS]; LANES]; PATTERNS];
        }
        if self.lock_at.len() != PATTERNS {
            self.lock_at = vec![[[u16::MAX; MAX_STEPS]; LANES]; PATTERNS];
        }
        let steps = self.params.index_at(STEPS).clamp(1, MAX_STEPS);
        for (pattern, table) in self.state.patterns.iter().zip(self.blocks.iter_mut()) {
            for (which, row) in table.iter_mut().enumerate() {
                for (step, slot) in row.iter_mut().enumerate() {
                    *slot = block_at(pattern.on[which], pattern.start[which], step, steps).map(
                        |(first, length)| {
                            (
                                u8::try_from(first).unwrap_or(0),
                                u8::try_from(length).unwrap_or(1),
                            )
                        },
                    );
                }
            }
        }
        self.blocks_for = steps;
        for lanes in &mut self.lock_at {
            for steps in lanes.iter_mut() {
                steps.fill(u16::MAX);
            }
        }
        for (index, lock) in self.state.locks.iter().enumerate() {
            if let Some(slot) = self
                .lock_at
                .get_mut(usize::from(lock.pattern))
                .and_then(|lanes| lanes.get_mut(usize::from(lock.lane)))
                .and_then(|steps| steps.get_mut(usize::from(lock.step)))
            {
                *slot = u16::try_from(index).unwrap_or(u16::MAX);
            }
        }
        self.any_blocks = self
            .state
            .patterns
            .iter()
            .any(|pattern| pattern.on.iter().any(|on| *on != 0));
    }

    /// The pattern playing: a MIDI note's choice, or the control's.
    fn pattern(&self) -> usize {
        self.midi_pattern
            .unwrap_or_else(|| self.params.index_at(PATTERN_SLOT))
            .min(PATTERNS - 1)
    }

    /// ⛔ **The notes of this block**: a note in the pattern octave picks its pattern (C the
    /// first); Held plays while a note is down, Latched plays one pass from a note.
    fn hear_notes(&mut self, notes: &[crate::device::TimedNote]) {
        let base = self.params.index_at(PATTERN_OCTAVE) * 12;
        for note in notes {
            match note.message {
                NoteMessage::On { note: pitch, .. } => {
                    let pitch = usize::from(pitch);
                    if (base..base + PATTERNS).contains(&pitch) {
                        self.midi_pattern = Some(pitch - base);
                    }
                    self.held = self.held.saturating_add(1);
                    // ⛔ Live notes are quantised: the pattern starts on the nearest step of
                    // the grid (`position` plays a note a hair early from its step's top).
                    let step = division(self.params.index_at(STEP_LENGTH)).max(1e-9);
                    self.origin = Some((self.clock.beats() / step).round() * step);
                }
                NoteMessage::Off { .. } => {
                    self.held = self.held.saturating_sub(1);
                }
                NoteMessage::AllOff => self.held = 0,
                _ => {}
            }
        }
    }

    /// ⛔ **Where the pattern is**, this sample: the step, and how far into the pattern in
    /// quarter notes — or `None` while the pattern is not playing.
    fn position(&self, beats: f64, rolling: bool) -> Option<(usize, f64, f64)> {
        let trigger = self.params.index_at(TRIGGER);
        let steps = self.blocks_for.max(1);
        #[allow(clippy::cast_precision_loss)]
        let step_beats = division(self.params.index_at(STEP_LENGTH));
        #[allow(clippy::cast_precision_loss)]
        let pattern_beats = step_beats * steps as f64;
        let from = match trigger {
            0 => rolling.then_some(0.0)?,
            1 => (self.held > 0).then_some(self.origin?)?,
            2 => {
                let origin = self.origin?;
                (beats - origin < pattern_beats).then_some(origin)?
            }
            _ => 0.0,
        };
        // ⚠ A note quantised to a step just ahead of it plays that step from its top.
        let since = if matches!(trigger, 1 | 2) {
            (beats - from).max(0.0)
        } else {
            beats - from
        };
        let into = since.rem_euclid(pattern_beats.max(1e-9));
        // ⛔ The swing: every second step starts late by up to three quarters of half a step.
        let swing = self.params.get(SWING) / 100.0 * 0.75;
        let pair = 2.0 * step_beats;
        let within = into.rem_euclid(pair);
        let late = step_beats * (1.0 + swing * 0.5);
        let (offset, local) = if within < late {
            (0, within)
        } else {
            (1, within - late)
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pairs = (into / pair).floor() as usize;
        let step = (pairs * 2 + offset).min(steps - 1);
        let length = if offset == 0 { late } else { pair - late };
        Some((step, local, length))
    }

    /// ⛔ **The control `index` of `which` lane now** — its knob, or a lock's source on this step.
    fn lane_value(&self, which: usize, slot: usize, event: &Event, envelope: f64) -> f64 {
        let Some(index) = lane_controls(which).get(slot).copied() else {
            return 0.0;
        };
        let knob = self.params.get(index);
        if !event.active {
            return knob;
        }
        let pattern = self.pattern();
        let lock = self
            .lock_at
            .get(pattern)
            .and_then(|lanes| lanes.get(which))
            .and_then(|steps| steps.get(event.first_step))
            .copied()
            .unwrap_or(u16::MAX);
        let Some(lock) = self.state.locks.get(usize::from(lock)) else {
            return knob;
        };
        if usize::from(lock.slot) != slot {
            return knob;
        }
        let Some(param) = self.params.spec().params.get(index) else {
            return knob;
        };
        let travel = (event.age / event.length.max(1.0)).clamp(0.0, 1.0);
        let unit = lock_value(lock, travel, envelope);
        param.from_travel(unit)
    }
}

/// ⛔ **A lock's source at `travel` through its step** (`0.0 ..= 1.0`), as a travel of the
/// control's range: a fixed value, a ramp (repeated `c` times), a step sequence between `a` and
/// `b` (`c` steps), decaying pulses, the input's envelope, an attack-release envelope, or an LFO.
#[must_use]
pub(crate) fn lock_value(lock: &StepLock, travel: f64, envelope: f64) -> f64 {
    let (a, b, c) = (lock.a, lock.b, lock.c.max(1.0));
    let cycle = (travel * c).rem_euclid(1.0);
    let value = match lock.source {
        1 => cycle * (b - a) + a,
        2 => {
            let index = (travel * c).floor();
            if index % 2.0 == 0.0 {
                a
            } else {
                b
            }
        }
        3 => (-6.0 * cycle).exp() * (a - b) + b,
        4 => (envelope * 4.0).min(1.0) * (b - a) + a,
        5 => {
            let attack = (b * 0.5).max(1e-3);
            let shape = if travel < attack {
                travel / attack
            } else {
                (1.0 - (travel - attack) / (1.0 - attack).max(1e-3)).max(0.0)
            };
            shape * a
        }
        6 => (core::f64::consts::TAU * cycle).sin() * (0.5 * a) + b,
        7 => {
            if cycle < 0.5 {
                b + 0.5 * a
            } else {
                b - 0.5 * a
            }
        }
        8 => (1.0 - 4.0 * (cycle - 0.5).abs()) * (0.5 * a) + b,
        9 => (2.0 * cycle + -1.0) * (0.5 * a) + b,
        10 => {
            let index = (travel * c).floor();
            let mut draw = rng::stream(index.to_bits(), "fx/feint/lock");
            let from = draw.unit();
            let to = draw.unit();
            let eased = cycle * cycle * (2.0 * -cycle + 3.0);
            (eased * (to - from) + from) * a + (b * (1.0 - a))
        }
        _ => a,
    };
    value.clamp(0.0, 1.0)
}

/// ⛔ A window over `x` in `0.0 ..= 1.0`, one of Half Time's seven.
fn window(shape: usize, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let tau = core::f64::consts::TAU;
    match shape {
        1 => 1.0 - (2.0 * x + -1.0).abs(),
        2 => {
            if x < 0.15 {
                0.5 * (1.0 - (core::f64::consts::PI * x / 0.15).cos())
            } else if x > 0.85 {
                0.5 * (1.0 - (core::f64::consts::PI * (1.0 - x) / 0.15).cos())
            } else {
                1.0
            }
        }
        3 => (-0.5 * ((x - 0.5) / 0.18).powi(2)).exp(),
        4 => 0.08 * (2.0 * tau * x).cos() + (0.5 * -(tau * x).cos() + 0.42),
        5 => (core::f64::consts::PI * x).sin(),
        6 => (x / 0.25).min(1.0).min((1.0 - x) / 0.25),
        _ => 0.5 * (1.0 - (tau * x).cos()),
    }
}

/// ⛔ The repeat's direction for repeat `repeat` under pattern `pattern` (true backwards), and
/// its speed scale.
fn direction(pattern: usize, repeat: u32, draw: f64) -> (bool, f64) {
    let k = repeat;
    match pattern {
        1 => (k % 2 == 1, 1.0),
        2 => ((k / 2) % 2 == 1, 1.0),
        3 => (!k.is_multiple_of(4), 1.0),
        4 => (false, 1.0 / (0.15 * f64::from(k) + 1.0)),
        5 => (false, 0.15 * f64::from(k) + 1.0),
        6 => (draw < 0.5, 1.0),
        7 => (
            [false, false, true, false, true, true, false, true][(k % 8) as usize],
            1.0,
        ),
        8 => (k > 0, 1.0),
        _ => (false, 1.0),
    }
}

/// The carrier at `phase`, one of the ring's four waves.
fn carrier(shape: usize, phase: f64) -> f64 {
    let phase = phase.rem_euclid(1.0);
    match shape {
        1 => 1.0 - 4.0 * (phase - 0.5).abs(),
        2 => 2.0 * phase + -1.0,
        3 => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => (core::f64::consts::TAU * phase).sin(),
    }
}

impl StockDevice for Stutter {
    fn spec(&self) -> &'static DeviceSpec {
        self.params.spec()
    }

    fn prepare(&mut self, sample_rate: f64, _max_block: usize) {
        let sample_rate = crate::devices::usable_rate(sample_rate);
        self.sample_rate = sample_rate;
        // ⚠ Four bars at the slowest tempo the transport offers.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let reserve = (STUTTER_BARS * 4.0 * 60.0 / 20.0 * sample_rate) as usize + 8;
        self.lines = (0..CHANNELS).map(|_| DelayLine::new(reserve)).collect();
        self.lanes.prepare(sample_rate);
        self.lanes
            .size_rings(sample_rate, &self.state.lanes_played());
        self.mix.prepare(sample_rate);
        self.output.prepare(sample_rate);
        self.solve();
        self.settle();
        self.reset();
    }

    fn settle(&mut self) {
        self.mix.jump(self.params.get(MIX) / 100.0);
        self.output.jump(level::from_db(self.params.get(OUTPUT)));
        if self.params.index_at(STEPS).clamp(1, MAX_STEPS) != self.blocks_for {
            self.solve();
        }
    }

    fn set_param(&mut self, index: usize, value: f64) {
        self.params.set(index, value);
    }

    fn param(&self, index: usize) -> f64 {
        self.params.get(index)
    }

    fn latency_samples(&self) -> u32 {
        0
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.reset();
        }
        for filter in &mut self.filter {
            filter.reset();
        }
        // ⛔ **Back to the start.** § 2: *"a render is reproducible and a re-roll is a seed
        // change written as one undoable Operation."*
        let seed = self.seed();
        self.dice = rng::stream(Self::mixed(seed), "fx/feint");
        self.seeded = seed;
        // ⛔ **Every field a fresh device starts with**, not only the counters.
        self.into_slice = 0.0;
        self.slice_length = 1.0;
        self.firing = false;
        self.offset = 0.0;
        self.rate = 1.0;
        self.read = 0.0;
        self.gate = 1.0;
        self.step = 0;
        self.lanes.reset();
        self.clock.reset();
        self.now = 0.0;
        self.midi_pattern = None;
        self.held = 0;
        self.origin = None;
        self.tick_left = 0;
    }

    fn load_state(&mut self, state: &[u8]) -> bool {
        let Some(decoded) = StutterState::decode(state) else {
            return false;
        };
        self.state = decoded;
        self.solve();
        // ⛔ TASK-679F: the rings the bank's lanes need, here, off the audio thread.
        self.lanes
            .size_rings(self.sample_rate, &self.state.lanes_played());
        true
    }

    fn recipe_leaves_out(&self) -> Option<&'static str> {
        (self.state != StutterState::default()).then_some("stutterPatterns")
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
        self.hear_notes(block.notes);
        if self.params.index_at(STEPS).clamp(1, MAX_STEPS) != self.blocks_for {
            self.solve();
        }
        // ⛔ **Seeded from the Seed control.** Two sessions with the same seed stutter
        // identically, on any machine.
        let per_beat = self.sample_rate * 60.0 / context.tempo_bpm.max(1.0);
        let beats = STUTTER_SLICES
            .get(self.params.index_at(SLICE))
            .copied()
            .unwrap_or(0.25);
        let length = (beats * per_beat).max(16.0);
        let density = self.params.get(DENSITY) / 100.0;
        let reverse = self.params.get(REVERSE) / 100.0;
        let jump = self.params.get(PITCH);
        let gate = self.params.get(GATE) / 100.0;
        let repeats = self.params.index_at(REPEAT) + 1;
        self.mix.set(self.params.get(MIX) / 100.0);
        self.output.set(level::from_db(self.params.get(OUTPUT)));
        for channel in 0..CHANNELS {
            self.filter[channel].set(
                Band::low_pass(self.params.get(FILTER), FLAT_Q),
                self.sample_rate,
            );
        }
        let seed = self.seed();
        if seed != self.seeded {
            self.dice = rng::stream(Self::mixed(seed), "fx/feint");
            self.seeded = seed;
        }
        let mixed = Self::mixed(seed);
        let law = self.params.index_at(MIX_LAW);
        let pan = self.params.get(PAN) / 100.0;
        let (pan_left, pan_right) = level::balance_gains(pan);
        let mut lanes_playing = 0_u32;
        let mut shown_step = 0_usize;
        let mut placed = false;

        let mut at = 0;
        while at < frames {
            if self.tick_left == 0 {
                self.tick_left = TICK;
            }
            let take = self.tick_left.min(frames - at);
            let mut dry = [[0.0; TICK]; CHANNELS];
            let mut wet = [[0.0; TICK]; CHANNELS];
            let mut mixes = [0.0; TICK];
            {
                let [left, right] = &mut block.lanes;
                for piece in 0..take {
                    let index = at + piece;
                    // ⛔ Per SAMPLE — see `Smoothed` (CRD16).
                    let mix = self.mix.advance();
                    mixes[piece] = mix;
                    self.into_slice += 1.0;
                    if self.into_slice >= self.slice_length {
                        self.into_slice = 0.0;
                        self.slice_length = length;
                        self.step += 1;
                        // ⛔ **Indexed by the step, not streamed** — the hundredth slice is the
                        // hundredth slice however it was reached.
                        let mut draw = rng::stream(self.step ^ mixed, "fx/feint/slice");
                        self.firing = draw.unit() < density;
                        self.gate = gate;
                        let backwards = draw.unit() < reverse;
                        let semitones = if jump > 0.0 {
                            draw.range(-jump, jump).round()
                        } else {
                            0.0
                        };
                        self.rate = (semitones / 12.0).exp2() * if backwards { -1.0 } else { 1.0 };
                        #[allow(clippy::cast_precision_loss)]
                        let which = draw.below(repeats as u64) as f64;
                        self.offset = length * (which + 1.0);
                        self.read = 0.0;
                    }
                    let heard = self.into_slice < self.slice_length * self.gate;
                    for (channel, lane) in [&mut *left, &mut *right].into_iter().enumerate() {
                        let input = lane[index];
                        dry[channel][piece] = input;
                        self.lines[channel].write(input);
                        wet[channel][piece] = if !self.firing {
                            input
                        } else if !heard {
                            // ⛔ **A stutter's gate SILENCES.**
                            0.0
                        } else {
                            // ⚠ A backwards slice walks toward the head; a transposed one walks
                            // at its own rate. Same arithmetic as a grain.
                            let position = (self.offset - self.read * (self.rate - 1.0))
                                .clamp(2.0, self.lines[channel].max_delay());
                            let slice = self.lines[channel].read(position);
                            self.filter[channel].process(slice)
                        };
                    }
                    if self.firing && heard {
                        self.read += 1.0;
                    }
                }
            }
            if self.any_blocks {
                let [first, second] = &mut wet;
                let (playing, step, here) =
                    self.run_lanes(&mut first[..take], &mut second[..take], context);
                lanes_playing = lanes_playing.max(playing);
                shown_step = step;
                placed = here;
            } else {
                // ⛔ TASK-654: an empty pattern still runs on the clock — the face's playhead
                // crosses it while a producer paints the first block.
                match self.position(self.clock.beats(), context.rolling) {
                    Some((step, _, _)) => {
                        shown_step = step;
                        placed = true;
                    }
                    None => placed = false,
                }
                self.clock.skip(take);
                self.now += frames_of(take);
            }
            let [left, right] = &mut block.lanes;
            for piece in 0..take {
                let index = at + piece;
                let mix = mixes[piece];
                let (d, w) = (
                    [dry[0][piece], dry[1][piece]],
                    [wet[0][piece], wet[1][piece]],
                );
                let mut out = match law {
                    // ⛔ Equal power, dry plus wet, wet only.
                    1 => {
                        let angle = mix * core::f64::consts::FRAC_PI_2;
                        let (keep, add) = (angle.cos(), angle.sin());
                        [keep * d[0] + (add * w[0]), keep * d[1] + (add * w[1])]
                    }
                    2 => [mix * w[0] + d[0], mix * w[1] + d[1]],
                    3 => [mix * w[0], mix * w[1]],
                    // ⛔ Linear, as it always was.
                    _ => [mix * (w[0] - d[0]) + d[0], mix * (w[1] - d[1]) + d[1]],
                };
                let gain = self.output.advance();
                if gain != 1.0 {
                    out = [out[0] * gain, out[1] * gain];
                }
                if pan != 0.0 {
                    out = [out[0] * pan_left, out[1] * pan_right];
                }
                left[index] = out[0];
                right[index] = out[1];
            }
            at += take;
            self.tick_left -= take;
        }
        self.readings[0] = reading(frames_of(shown_step));
        self.readings[1] = reading(f64::from(lanes_playing));
        self.readings[2] = reading(frames_of(self.pattern()));
        // ⛔ TASK-654: whether the step above is a place on the clock, or a stopped pattern's.
        self.readings[face::reading::PLACED] = if placed { 1.0 } else { 0.0 };
    }
}

/// A count as a number of frames.
#[allow(clippy::cast_precision_loss)]
const fn frames_of(count: usize) -> f64 {
    count as f64
}

impl Stutter {
    /// ⛔⛔ **THE LANES OVER ONE PIECE**, in their order, each where its own pattern row says.
    /// Answers how many lanes played, the step it ended on, and whether the piece was placed on
    /// the clock at all.
    // ⚠ `side` indexes a lane's per-side lines, bands and outputs together.
    #[allow(clippy::too_many_lines, clippy::needless_range_loop)]
    fn run_lanes(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        context: Context<'_>,
    ) -> (u32, usize, bool) {
        let take = left.len();
        let rate = self.sample_rate;
        let pattern = self.pattern();
        let spb = self.clock.samples_per_beat();
        let fade = 0.002 * rate;
        // ⛔ Each sample's place in the pattern, for every lane at once.
        let mut places = [None; TICK];
        for place in places.iter_mut().take(take) {
            *place = self.position(self.clock.beats(), context.rolling);
            self.clock.advance(0.0);
        }
        let start_now = self.now;
        // ⛔ TASK-654: whether this piece is placed on the clock at all — the face's playhead.
        let placed = places.iter().take(take).any(Option::is_some);
        let mut playing = 0_u32;
        let mut last_step = 0;
        let order = self.state.order;
        let blocks = self.blocks.get(pattern).copied();
        let Some(blocks) = blocks else {
            self.now += frames_of(take);
            return (0, 0, placed);
        };
        let envelope_in = left
            .iter()
            .chain(right.iter())
            .fold(0.0_f64, |most, x| most.max(x.abs()));
        for which in order.iter().map(|lane| usize::from(*lane)) {
            if which >= LANES {
                continue;
            }
            let row = &blocks[which];
            let mut events = [Event::default(); TICK];
            let mut any = false;
            let previous = self.lanes.events[which];
            let mut carried = previous;
            for (piece, place) in places.iter().take(take).enumerate() {
                let Some((step, local, step_len)) = *place else {
                    carried.active = false;
                    events[piece] = carried;
                    continue;
                };
                last_step = step;
                if let Some((first, steps)) = row[step] {
                    let first = usize::from(first);
                    #[allow(clippy::cast_precision_loss)]
                    let into_steps = (step - first) as f64;
                    let age_beats = into_steps * step_len + local;
                    #[allow(clippy::cast_precision_loss)]
                    let length = f64::from(steps) * step_len * spb;
                    let fresh = !carried.active
                        || carried.first_step != first
                        || age_beats * spb < carried.age;
                    let index = if fresh {
                        carried.index + 1
                    } else {
                        carried.index
                    };
                    carried = Event {
                        active: true,
                        age: age_beats * spb,
                        length: length.max(1.0),
                        fresh,
                        index,
                        first_step: first,
                    };
                    any = true;
                } else {
                    carried.active = false;
                    carried.fresh = false;
                }
                events[piece] = carried;
            }
            self.lanes.events[which] = carried;
            let send = SENDS.contains(&which);
            let used = row.iter().any(Option::is_some);
            let capturing = CAPTURING.iter().position(|lane| *lane == which);
            // ⚠ A lane with no block in this piece still keeps its ring, and a send used in the
            // pattern keeps ringing out past its block.
            if !any && self.lanes.gains[which] <= 0.0 && !(send && used) {
                if let Some(ring) = capturing {
                    // ⛔ The repeat out of its block lets go of its capture (unless it is
                    // endless), and its ring's clock counts only what is written.
                    let looping = which == lane::REPEAT;
                    if looping && self.params.index_at(REPEAT_CAPTURE) != 1 {
                        self.lanes.looper.held = false;
                    }
                    if !(looping && self.lanes.looper.held) {
                        for (l, r) in left.iter().zip(right.iter()) {
                            self.lanes.rings[ring][0].write(*l);
                            self.lanes.rings[ring][1].write(*r);
                        }
                        if looping {
                            self.lanes.looper.head += frames_of(take);
                        }
                    }
                }
                continue;
            }
            if any {
                playing += 1;
            }
            let mixer = self.state.mixers[which];
            let mut out = [[0.0; TICK]; CHANNELS];
            let mut gains = [0.0; TICK];
            for piece in 0..take {
                let event = events[piece];
                let target = if event.active {
                    (event.age / fade)
                        .min(1.0)
                        .min((event.length - event.age) / fade)
                        .clamp(0.0, 1.0)
                } else {
                    0.0
                };
                // ⚠ The crossfade follows the block's edges, and closes in a few milliseconds
                // where a block is cut short.
                let gain = &mut self.lanes.gains[which];
                *gain = if target > *gain {
                    target
                } else {
                    (*gain - 1.0 / fade).max(target)
                };
                gains[piece] = *gain;
            }
            let timing = match mixer.timing {
                1 => 2.0 / 3.0,
                2 => 1.5,
                _ => 1.0,
            };
            let spb_lane = if mixer.timing == 3 { rate * 0.5 } else { spb } * timing;
            match which {
                lane::REPEAT
                | lane::REVERSE
                | lane::TAPE_STOP
                | lane::HALF_TIME
                | lane::SCRATCH
                | lane::PITCH
                | lane::SHUFFLE => {
                    let ring = capturing.unwrap_or(0);
                    let looping = which == lane::REPEAT;
                    for piece in 0..take {
                        // ⛔ The repeat's ring keeps its own clock: while it holds what it
                        // caught nothing is written and its clock stands still.
                        let now = if looping {
                            let looper = &mut self.lanes.looper;
                            if !looper.held {
                                self.lanes.rings[ring][0].write(left[piece]);
                                self.lanes.rings[ring][1].write(right[piece]);
                                looper.head += 1.0;
                            }
                            looper.head
                        } else {
                            self.lanes.rings[ring][0].write(left[piece]);
                            self.lanes.rings[ring][1].write(right[piece]);
                            start_now + piece as f64
                        };
                        let event = events[piece];
                        if !event.active && gains[piece] <= 0.0 {
                            // ⚠ Out of its block the repeat lets go of its capture — unless it
                            // is endless, which never recaptures.
                            if looping && self.params.index_at(REPEAT_CAPTURE) != 1 {
                                self.lanes.looper.held = false;
                            }
                            out[0][piece] = left[piece];
                            out[1][piece] = right[piece];
                            continue;
                        }
                        let frame = self.capture_lane(
                            which,
                            ring,
                            &event,
                            now,
                            spb_lane,
                            [left[piece], right[piece]],
                            envelope_in,
                        );
                        out[0][piece] = frame[0];
                        out[1][piece] = frame[1];
                    }
                }
                lane::GATE => {
                    let event = events[0];
                    let pattern_bits = self.lane_value(which, 0, &event, envelope_in).round();
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let bits = pattern_bits.max(0.0) as u32;
                    let step = division(
                        self.lane_value(which, 1, &event, envelope_in)
                            .round()
                            .max(0.0) as usize,
                    ) * spb_lane;
                    let smooth = self.lane_value(which, 2, &event, envelope_in) / 1_000.0 * rate;
                    let pole = if smooth > 1.0 {
                        (-1.0 / smooth).exp()
                    } else {
                        0.0
                    };
                    for piece in 0..take {
                        let event = events[piece];
                        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                        let bit = ((event.age / step.max(1.0)).floor() as u32) % 16;
                        let open = if bits & (1 << bit) != 0 { 1.0 } else { 0.0 };
                        self.lanes.gate = pole * (self.lanes.gate - open) + open;
                        out[0][piece] = left[piece] * self.lanes.gate;
                        out[1][piece] = right[piece] * self.lanes.gate;
                    }
                }
                lane::RING => {
                    let event = events[0];
                    let frequency = self.lane_value(which, 0, &event, envelope_in);
                    let depth = self.lane_value(which, 1, &event, envelope_in) / 100.0;
                    let shape = self
                        .lane_value(which, 2, &event, envelope_in)
                        .round()
                        .max(0.0) as usize;
                    let spread = self.lane_value(which, 3, &event, envelope_in) / 360.0;
                    let follow = self.lane_value(which, 4, &event, envelope_in) / 100.0;
                    let lfo_rate = self.lane_value(which, 5, &event, envelope_in);
                    let lfo_amount = self.lane_value(which, 6, &event, envelope_in) / 100.0;
                    for piece in 0..take {
                        let held = self
                            .lanes
                            .ring_follow
                            .process(left[piece].abs().max(right[piece].abs()));
                        self.lanes.ring.1 = (self.lanes.ring.1 + lfo_rate / rate).rem_euclid(1.0);
                        let wobble =
                            (core::f64::consts::TAU * self.lanes.ring.1).sin() * lfo_amount * 2.0;
                        let hz = frequency * wobble.exp2() * (follow * (held * 4.0) + 1.0);
                        self.lanes.ring.0[0] = (self.lanes.ring.0[0] + hz / rate).rem_euclid(1.0);
                        self.lanes.ring.0[1] = self.lanes.ring.0[0] + spread;
                        for (side, input) in [left[piece], right[piece]].into_iter().enumerate() {
                            let wave = carrier(shape, self.lanes.ring.0[side]);
                            out[side][piece] = input * (depth * (wave - 1.0) + 1.0);
                        }
                    }
                }
                lane::CRUSH => {
                    let event = events[0];
                    let settings = CrushSettings {
                        bits: self.lane_value(which, 0, &event, envelope_in),
                        rate_hz: self.lane_value(which, 1, &event, envelope_in),
                        smooth: 0.0,
                        drive: level::from_db(self.lane_value(which, 4, &event, envelope_in)),
                        bit_mode: self
                            .lane_value(which, 2, &event, envelope_in)
                            .round()
                            .max(0.0) as usize,
                        rate_mode: self
                            .lane_value(which, 3, &event, envelope_in)
                            .round()
                            .max(0.0) as usize,
                    };
                    for piece in 0..take {
                        let frame = self.lanes.crusher.process(
                            [left[piece], right[piece]],
                            &settings,
                            rate,
                        );
                        out[0][piece] = frame[0];
                        out[1][piece] = frame[1];
                    }
                }
                lane::DISTORTION => {
                    let event = events[0];
                    let mode = self
                        .lane_value(which, 0, &event, envelope_in)
                        .round()
                        .max(0.0) as usize;
                    let drive = level::from_db(self.lane_value(which, 1, &event, envelope_in));
                    let tone = self.lane_value(which, 2, &event, envelope_in);
                    for filter in &mut self.lanes.tone {
                        filter.set(Band::low_pass(tone.min(rate * 0.45), FLAT_Q), rate);
                    }
                    for piece in 0..take {
                        for (side, input) in [left[piece], right[piece]].into_iter().enumerate() {
                            let pushed = input * drive;
                            // ⛔ Four curves: a sharp clip, a shaper, a folder, and a shifter (the
                            // wave folded onto itself, an octave up).
                            let shaped = match mode {
                                1 => Curve::Tanh.evaluate(pushed),
                                2 => Curve::Fold.evaluate(pushed),
                                3 => Curve::Tanh.evaluate(2.0 * pushed.abs() + -0.5),
                                _ => Curve::HardClip.evaluate(pushed),
                            };
                            out[side][piece] = self.lanes.tone[side].process(shaped);
                        }
                    }
                }
                lane::FILTER => {
                    let event = events[0];
                    let kind = self.lane_value(which, 0, &event, envelope_in);
                    let cutoff = self.lane_value(which, 1, &event, envelope_in);
                    let resonance = self.lane_value(which, 2, &event, envelope_in);
                    let vowel = self
                        .lane_value(which, 3, &event, envelope_in)
                        .round()
                        .max(0.0) as usize;
                    let blend = self.lane_value(which, 4, &event, envelope_in) / 100.0;
                    self.set_hosted(
                        0,
                        [("mode", kind), ("cutoff", cutoff), ("resonance", resonance)],
                    );
                    let formants = VOWELS.get(vowel).copied().unwrap_or(VOWELS[0]);
                    for side in &mut self.lanes.vowels {
                        for (filter, formant) in side.iter_mut().zip(formants) {
                            filter.set(Band::band_pass(formant, 8.0), rate);
                        }
                    }
                    let mut voiced = [[0.0; TICK]; CHANNELS];
                    for piece in 0..take {
                        let input = [left[piece], right[piece]];
                        let mut vowel = [0.0; CHANNELS];
                        for (side, sum) in vowel.iter_mut().enumerate() {
                            for (rank, filter) in self.lanes.vowels[side].iter_mut().enumerate() {
                                #[allow(clippy::cast_precision_loss)]
                                let weight = 1.0 / (rank as f64 + 1.0);
                                *sum += filter.process(input[side]) * weight * VOWEL_LEVEL;
                            }
                        }
                        let matched = self.lanes.vowel_match.process(input, vowel);
                        for (side, sample) in matched.into_iter().enumerate() {
                            voiced[side][piece] = sample;
                        }
                    }
                    out[0][..take].copy_from_slice(&left[..take]);
                    out[1][..take].copy_from_slice(&right[..take]);
                    if let Some(device) = self.lanes.hosted.get_mut(0) {
                        let [first, second] = &mut out;
                        device.run(&mut first[..take], &mut second[..take], 1.0, context);
                    }
                    for side in 0..CHANNELS {
                        for piece in 0..take {
                            out[side][piece] =
                                blend * (voiced[side][piece] - out[side][piece]) + out[side][piece];
                        }
                    }
                }
                lane::PHASER | lane::MODULATION => {
                    let event = events[0];
                    let (slot, rate_value, depth) = if which == lane::PHASER {
                        (
                            1,
                            self.lane_value(which, 0, &event, envelope_in),
                            self.lane_value(which, 1, &event, envelope_in),
                        )
                    } else {
                        let flanger = self.lane_value(which, 0, &event, envelope_in) >= 0.5;
                        let depth = self.lane_value(which, 2, &event, envelope_in);
                        (
                            if flanger { 3 } else { 2 },
                            self.lane_value(which, 1, &event, envelope_in),
                            // ⚠ The chorus's depth is in milliseconds, the flanger's in percent.
                            if flanger {
                                depth
                            } else {
                                (depth / 100.0) * 7.9 + 0.1
                            },
                        )
                    };
                    self.set_hosted(slot, [("rate", rate_value), ("depth", depth), ("", 0.0)]);
                    out[0][..take].copy_from_slice(&left[..take]);
                    out[1][..take].copy_from_slice(&right[..take]);
                    if let Some(device) = self.lanes.hosted.get_mut(slot) {
                        let [first, second] = &mut out;
                        device.run(&mut first[..take], &mut second[..take], 1.0, context);
                    }
                }
                lane::DELAY | lane::REVERB => {
                    let event = events[0];
                    let first = self.lane_value(which, 0, &event, envelope_in);
                    let second = self.lane_value(which, 1, &event, envelope_in);
                    let slot = if which == lane::DELAY { 4 } else { 5 };
                    let ids = if which == lane::DELAY {
                        [("time", first), ("feedback", second), ("", 0.0)]
                    } else {
                        // ⛔ The lane's first control, Reverb Size, is retired (no live patent,
                        // 2026-12-05): its knob and its locks reach nothing.
                        [("decay", second), ("", 0.0), ("", 0.0)]
                    };
                    self.set_hosted(slot, ids);
                    for piece in 0..take {
                        out[0][piece] = left[piece] * gains[piece];
                        out[1][piece] = right[piece] * gains[piece];
                    }
                    if let Some(device) = self.lanes.hosted.get_mut(slot) {
                        let [first, second] = &mut out;
                        device.run(&mut first[..take], &mut second[..take], 1.0, context);
                    }
                }
                lane::TUNED => {
                    let event = events[0];
                    let root = self.lane_value(which, 0, &event, envelope_in);
                    let chord = self
                        .lane_value(which, 1, &event, envelope_in)
                        .round()
                        .max(0.0) as usize;
                    let feedback = self.lane_value(which, 2, &event, envelope_in) / 100.0;
                    let intervals = CHORDS.get(chord).copied().unwrap_or(CHORDS[0]);
                    for (voice, interval) in intervals.iter().enumerate() {
                        let hz = 440.0 * ((root + interval - 69.0) / 12.0).exp2();
                        for side in &mut self.lanes.combs {
                            side[voice].set_feedback(feedback.clamp(-0.98, 0.98));
                            side[voice].set_delay(rate / hz.max(10.0));
                        }
                    }
                    for piece in 0..take {
                        for (side, input) in [left[piece], right[piece]].into_iter().enumerate() {
                            let fed = input * gains[piece];
                            let mut sum = 0.0;
                            for (voice, comb) in self.lanes.combs[side].iter_mut().enumerate() {
                                // ⚠ The chord panned across the field: low notes left, high right.
                                #[allow(clippy::cast_precision_loss)]
                                let place = voice as f64 / 3.0;
                                let weight = if side == 0 {
                                    1.0 - place * 0.6
                                } else {
                                    0.4 * place + 0.6
                                };
                                sum += comb.process(fed) * weight * 0.4;
                            }
                            out[side][piece] = sum;
                        }
                    }
                }
                lane::SPECTRAL => {
                    let event = events[0];
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let lines = (self.lane_value(which, 0, &event, envelope_in).round() as usize)
                        .clamp(1, 32);
                    let longest = self.lane_value(which, 1, &event, envelope_in) / 1_000.0 * rate;
                    // ⛔ Never past its most, whatever a lock or a modulation asks.
                    let feedback = (self.lane_value(which, 2, &event, envelope_in) / 100.0)
                        .clamp(0.0, SPECTRAL_MOST);
                    let spread = self
                        .lane_value(which, 3, &event, envelope_in)
                        .round()
                        .max(0.0) as usize;
                    let mut centres = [0.0_f64; 32];
                    for (line, at) in centres.iter_mut().enumerate().take(lines) {
                        #[allow(clippy::cast_precision_loss)]
                        let travel = (line as f64 + 0.5) / lines as f64;
                        let place = match spread {
                            1 => 1.0 - travel,
                            2 => {
                                let mut draw =
                                    rng::stream(line as u64 ^ self.seed(), "fx/feint/spectral");
                                draw.unit()
                            }
                            _ => travel,
                        };
                        *at = (100.0 * (place * 6.6).exp2()).min(rate * 0.45);
                        let band = spectral_band(*at, rate);
                        for bands in &mut self.lanes.spectral_bands {
                            bands[line].set_coefficients(band);
                        }
                    }
                    // ⛔ The loop scaled so a pass gives back at most its Feedback at any
                    // frequency — found again only when the lines move.
                    let key = (lines, spread, if spread == 2 { self.seed() } else { 0 });
                    if self.lanes.spectral_loop.1 != Some(key) {
                        self.lanes.spectral_loop =
                            (spectral_overlap(&centres[..lines], rate).recip(), Some(key));
                    }
                    let around = self.lanes.spectral_loop.0;
                    #[allow(clippy::cast_precision_loss)]
                    let scale = 2.0 / (lines as f64).sqrt();
                    // ⛔ The ceiling: the input's peak held for the longest line (every line has
                    // answered by then), then let go no faster than the slowest tail the loop
                    // can have — its Feedback a pass of the longest line, or a halving — and
                    // what the lines answer followed, at once up and 50 ms down.
                    let hold = longest.max(1.0);
                    let release = feedback.max(0.5).powf(hold.recip());
                    let fall = crate::filter::time_coefficient(0.05, rate);
                    let (mut held, mut holding) = self.lanes.spectral_held;
                    let mut answered = self.lanes.spectral_answer;
                    for piece in 0..take {
                        let coming = left[piece].abs().max(right[piece].abs()) * gains[piece];
                        if coming >= held {
                            held = coming;
                            holding = hold;
                        } else if holding > 0.0 {
                            holding -= 1.0;
                        } else {
                            held = flush_denormal(held * release);
                        }
                        let mut sums = [0.0; CHANNELS];
                        for (side, sum) in sums.iter_mut().enumerate() {
                            let input = if side == 0 { left[piece] } else { right[piece] };
                            let fed = input * gains[piece]
                                + crate::devices::bound_feedback(
                                    feedback * self.lanes.spectral_back[side],
                                );
                            self.lanes.spectral[side].write(fed);
                            for line in 0..lines {
                                #[allow(clippy::cast_precision_loss)]
                                let delay = longest * (line as f64 + 1.0) / lines as f64;
                                let tap = self.lanes.spectral[side].read(delay.max(2.0));
                                *sum += self.lanes.spectral_bands[side][line].process(tap);
                            }
                        }
                        let answer = sums[0].abs().max(sums[1].abs()) * scale;
                        answered = flush_denormal(answer.max(answered * fall));
                        let ceiling = SPECTRAL_CEILING * held;
                        let under = if answered > ceiling {
                            ceiling / answered
                        } else {
                            1.0
                        };
                        for (side, sum) in sums.into_iter().enumerate() {
                            self.lanes.spectral_back[side] = flush_denormal(sum * around * under);
                            out[side][piece] = sum * scale * under;
                        }
                    }
                    self.lanes.spectral_held = (held, holding);
                    self.lanes.spectral_answer = answered;
                }
                lane::LEVEL => {
                    let event = events[0];
                    let volume = self.lane_value(which, 0, &event, envelope_in) / 100.0;
                    let gain = level::from_db(self.lane_value(which, 1, &event, envelope_in));
                    let place = self.lane_value(which, 2, &event, envelope_in) / 100.0;
                    let width = self.lane_value(which, 3, &event, envelope_in) / 100.0;
                    let limiter = self
                        .lane_value(which, 4, &event, envelope_in)
                        .round()
                        .max(0.0) as usize;
                    let release = match limiter {
                        1 => 0.02,
                        3 => 0.3,
                        _ => 0.08,
                    };
                    self.lanes.limiter.set_times(0.0005, release, rate);
                    let (pan_left, pan_right) = level::balance_gains(place);
                    for piece in 0..take {
                        let mut frame = [left[piece] * volume * gain, right[piece] * volume * gain];
                        let mid = 0.5 * (frame[0] + frame[1]);
                        let side = 0.5 * (frame[0] - frame[1]) * width;
                        frame = [(mid + side) * pan_left, (mid - side) * pan_right];
                        if limiter > 0 {
                            let held = self
                                .lanes
                                .limiter
                                .process(frame[0].abs().max(frame[1].abs()));
                            if held > 1.0 {
                                frame = [frame[0] / held, frame[1] / held];
                            }
                        }
                        out[0][piece] = frame[0];
                        out[1][piece] = frame[1];
                    }
                }
                _ => {
                    out[0][..take].copy_from_slice(&left[..take]);
                    out[1][..take].copy_from_slice(&right[..take]);
                }
            }
            // ⛔ The lane's mixer: its filter, level and pan, then its mix, crossfaded by its
            // block (a send's tail is heard whole, its block having fed it).
            if mixer.filter > 0 {
                let band = match mixer.filter {
                    1 => Band::low_pass(mixer.frequency, mixer.q),
                    2 => Band::high_pass(mixer.frequency, mixer.q),
                    3 => Band::band_pass(mixer.frequency, mixer.q),
                    _ => Band {
                        shape: crate::filter::Shape::Notch,
                        freq_hz: mixer.frequency,
                        q: mixer.q,
                        gain_db: 0.0,
                    },
                };
                for (side, filter) in self.lanes.mixer_filters[which].iter_mut().enumerate() {
                    filter.set(band, rate);
                    for sample in &mut out[side][..take] {
                        *sample = filter.process(*sample);
                    }
                }
            }
            let (mixer_left, mixer_right) = level::balance_gains(mixer.pan);
            for piece in 0..take {
                let lane_out = [
                    out[0][piece] * mixer.volume * mixer_left,
                    out[1][piece] * mixer.volume * mixer_right,
                ];
                if send {
                    left[piece] += mixer.mix * lane_out[0];
                    right[piece] += mixer.mix * lane_out[1];
                } else {
                    let blend = gains[piece] * mixer.mix;
                    left[piece] = blend * (lane_out[0] - left[piece]) + left[piece];
                    right[piece] = blend * (lane_out[1] - right[piece]) + right[piece];
                }
            }
        }
        self.now += frames_of(take);
        (playing, last_step, placed)
    }

    /// ⛔ A hosted lane's controls, set only when they moved.
    fn set_hosted(&mut self, slot: usize, controls: [(&str, f64); 3]) {
        for (at, (id, value)) in controls.iter().enumerate() {
            if id.is_empty() {
                continue;
            }
            let Some(device) = self.lanes.hosted.get_mut(slot) else {
                return;
            };
            if self.lanes.hosted_set[slot][at].to_bits() == value.to_bits() {
                continue;
            }
            if let Some(index) = device.index_of(id) {
                device.set(index, *value);
            }
            self.lanes.hosted_set[slot][at] = *value;
        }
    }

    /// ⛔⛔ **ONE FRAME OF A CAPTURING LANE**: the looper, the reverse, the tape stop, the stretch,
    /// the scratch, the pitch and the shuffle, each reading its own ring.
    #[allow(clippy::too_many_lines, clippy::too_many_arguments)]
    fn capture_lane(
        &mut self,
        which: usize,
        ring: usize,
        event: &Event,
        now: f64,
        spb: f64,
        input: [f64; CHANNELS],
        envelope: f64,
    ) -> [f64; CHANNELS] {
        let rate = self.sample_rate;
        let read = |lanes: &Lanes, side: usize, behind: f64| -> f64 {
            let line = &lanes.rings[ring][side];
            line.read(behind.clamp(2.0, line.max_delay() - 2.0))
        };
        let travel = (event.age / event.length.max(1.0)).clamp(0.0, 1.0);
        match which {
            lane::REPEAT => {
                let size =
                    division(self.lane_value(which, 0, event, envelope).round().max(0.0) as usize)
                        * spb;
                let end_index =
                    self.lane_value(which, 1, event, envelope).round().max(0.0) as usize;
                let end = if end_index == 0 {
                    size
                } else {
                    division(end_index - 1) * spb
                };
                let decay = self.lane_value(which, 2, event, envelope) / 100.0;
                let pitch = self.lane_value(which, 3, event, envelope);
                let speed_end = self.lane_value(which, 4, event, envelope);
                let pattern = self.lane_value(which, 5, event, envelope).round().max(0.0) as usize;
                let scatter = self.lane_value(which, 6, event, envelope) / 100.0;
                // ⛔ Each Block captures from the block's start, Endless never recaptures, and
                // Previous replays what came just before the block (the hold of the last bar).
                let capture = self.lane_value(which, 7, event, envelope).round();
                let endless = (capture - 1.0).abs() < 0.5;
                let previous = capture >= 1.5;
                // ⚠ Never longer than the ring holds (a bar below 30 BPM).
                let room = self.lanes.rings[ring][0].max_delay() - 8.0;
                let (size, end) = (size.min(room), end.min(room));
                let seed = Self::mixed(self.seed());
                let mut looper = self.lanes.looper;
                if event.fresh {
                    if !(endless && looper.captured) {
                        looper.held = false;
                        looper.origin = if previous { now - size } else { now };
                    }
                    looper.repeat = 0;
                    looper.position = 0.0;
                    looper.length = size.max(32.0);
                    looper.gain = 1.0;
                    looper.pan = 0.0;
                    looper.backward = false;
                    looper.captured = true;
                }
                let (_, speed_scale) = direction(pattern, looper.repeat, 0.0);
                let speed = (travel * (speed_end - 1.0) + 1.0) * speed_scale;
                let step = speed * (f64::from(looper.repeat) * pitch / 12.0).exp2();
                looper.position += step.max(0.0);
                if looper.position >= looper.length {
                    looper.position -= looper.length;
                    looper.repeat += 1;
                    looper.length = (travel * (end - size) + size).max(32.0);
                    looper.gain *= 1.0 - decay;
                    let mut draw = rng::stream(
                        seed ^ event.index ^ u64::from(looper.repeat),
                        "fx/feint/repeat",
                    );
                    let (backward, _) = direction(pattern, looper.repeat, draw.unit());
                    looper.backward = backward;
                    looper.pan = draw.bipolar() * scatter;
                }
                // ⛔ Once the ring has caught all any pass can read — the longer of the start
                // and end sizes past the origin — it holds it.
                if !looper.held && now - looper.origin >= size.max(end).max(32.0) + 4.0 {
                    looper.held = true;
                }
                self.lanes.looper = looper;
                let source = if looper.backward {
                    looper.origin + looper.length - looper.position
                } else {
                    looper.origin + looper.position
                };
                let behind = now - source;
                let (pan_left, pan_right) = level::balance_gains(looper.pan);
                let gain = looper.gain;
                // ⚠ The first pass plays as it is captured.
                if looper.repeat == 0 && !looper.backward && behind < 2.0 {
                    return [input[0] * gain * pan_left, input[1] * gain * pan_right];
                }
                [
                    read(&self.lanes, 0, behind) * gain * pan_left,
                    read(&self.lanes, 1, behind) * gain * pan_right,
                ]
            }
            lane::REVERSE => {
                let size =
                    (division(self.lane_value(which, 0, event, envelope).round().max(0.0) as usize)
                        * spb)
                        .max(64.0);
                let back_and_forth = self.lane_value(which, 1, event, envelope) >= 0.5;
                let segment = (event.age / size).floor();
                let within = event.age - segment * size;
                let edge = (within / 64.0).min((size - within) / 64.0).clamp(0.0, 1.0);
                let forward = back_and_forth && segment % 2.0 == 1.0;
                let behind = if forward { size } else { 2.0 * within + 2.0 };
                [
                    read(&self.lanes, 0, behind) * edge,
                    read(&self.lanes, 1, behind) * edge,
                ]
            }
            lane::TAPE_STOP => {
                let stop = (self.lane_value(which, 0, event, envelope) / 100.0).max(0.01);
                let start = (self.lane_value(which, 1, event, envelope) / 100.0).max(0.01);
                let order = self.lane_value(which, 2, event, envelope).round().max(0.0) as usize;
                let curve = (self.lane_value(which, 3, event, envelope) / 100.0 * 2.0).exp2();
                if event.fresh {
                    for tape in &mut self.lanes.tape {
                        tape.home();
                    }
                }
                let slowing = |t: f64, span: f64| (1.0 - (t / span).min(1.0)).powf(curve);
                let rising = |t: f64, span: f64| (t / span).min(1.0).powf(curve);
                // ⛔ Four orders: stop, start, stop then start, start then stop.
                let speed = match order {
                    1 => rising(travel, start),
                    2 => {
                        if travel < 0.5 {
                            slowing(travel * 2.0, stop)
                        } else {
                            rising(travel * 2.0 + -1.0, start)
                        }
                    }
                    3 => {
                        if travel < 0.5 {
                            rising(travel * 2.0, start)
                        } else {
                            slowing(travel * 2.0 + -1.0, stop)
                        }
                    }
                    _ => slowing(travel, stop),
                };
                [
                    self.lanes.tape[0].read(&self.lanes.rings[ring][0], speed),
                    self.lanes.tape[1].read(&self.lanes.rings[ring][1], speed),
                ]
            }
            lane::HALF_TIME => {
                let speed = self.lane_value(which, 0, event, envelope).clamp(0.1, 1.0);
                let grain = (self.lane_value(which, 1, event, envelope) / 1_000.0 * rate).max(64.0);
                let jitter = self.lane_value(which, 2, event, envelope) / 100.0;
                let shape = self.lane_value(which, 3, event, envelope).round().max(0.0) as usize;
                let seed = Self::mixed(self.seed());
                let stretch = &mut self.lanes.stretch;
                if event.fresh {
                    *stretch = Stretch::default();
                }
                if event.age >= stretch.next {
                    let mut draw = rng::stream(
                        seed ^ event.index ^ stretch.next.to_bits(),
                        "fx/feint/stretch",
                    );
                    let back = draw.unit() * jitter * grain;
                    let origin = now - event.age;
                    stretch.grains[stretch.turn] = (event.age, (event.age * speed + origin) - back);
                    stretch.turn = 1 - stretch.turn;
                    stretch.next = event.age + grain * 0.5;
                }
                let grains = stretch.grains;
                let mut frame = [0.0; CHANNELS];
                let mut weight = 0.0;
                for (begun, source) in grains {
                    let age = event.age - begun;
                    if !(0.0..grain).contains(&age) {
                        continue;
                    }
                    let w = window(shape, age / grain);
                    let behind = now - (source + age);
                    frame[0] += read(&self.lanes, 0, behind) * w;
                    frame[1] += read(&self.lanes, 1, behind) * w;
                    weight += w;
                }
                let scale = 1.0 / weight.max(1.0);
                [frame[0] * scale, frame[1] * scale]
            }
            lane::SCRATCH => {
                let amount = self.lane_value(which, 0, event, envelope) / 1_000.0 * rate;
                let speed = self.lane_value(which, 1, event, envelope);
                let curve = self.lane_value(which, 2, event, envelope).round().max(0.0) as usize;
                let fader = self.lane_value(which, 3, event, envelope).round().max(0.0) as usize;
                let phase = (travel * speed).rem_euclid(1.0);
                // ⛔ How far back the record is pulled: a sine, a triangle, a drag and snap,
                // or a hand's quick push and slow return.
                let pulled = match curve {
                    1 => 1.0 - (2.0 * phase + -1.0).abs(),
                    2 => phase,
                    3 => {
                        if phase < 0.3 {
                            phase / 0.3
                        } else {
                            1.0 - (phase - 0.3) / 0.7
                        }
                    }
                    // ⛔ Manual: where Scratch Position pulls it — a controller or a step lock
                    // scratches by hand — slewed (a whole pull in 25 ms) so a stepped control
                    // moves the record as a hand would, never in a jump.
                    4 => {
                        let target =
                            (self.lane_value(which, 4, event, envelope) / 100.0).clamp(0.0, 1.0);
                        let most = 1.0 / (0.025 * rate);
                        let hand = &mut self.lanes.scratch_hand;
                        *hand += (target - *hand).clamp(-most, most);
                        *hand
                    }
                    _ => 0.5 * (1.0 - (core::f64::consts::TAU * phase).cos()),
                };
                let forward = pulled <= self.lanes.scratch.0;
                self.lanes.scratch.0 = pulled;
                // ⛔ Three fader patterns, abrupt to very smooth: open on the forward stroke.
                let ramp = match fader {
                    1 => 0.002 * rate,
                    2 => 0.01 * rate,
                    _ => 1.0,
                };
                let target = if forward { 1.0 } else { 0.0 };
                let fade = &mut self.lanes.scratch.1;
                *fade = if target > *fade {
                    (*fade + 1.0 / ramp).min(target)
                } else {
                    (*fade - 1.0 / ramp).max(target)
                };
                let behind = pulled * amount + 2.0;
                let gain = self.lanes.scratch.1;
                [
                    read(&self.lanes, 0, behind) * gain,
                    read(&self.lanes, 1, behind) * gain,
                ]
            }
            lane::PITCH => {
                let shift = self.lane_value(which, 0, event, envelope);
                let glide = self.lane_value(which, 1, event, envelope) / 100.0;
                let now_shift = if glide > 0.0 {
                    shift * (travel / glide).min(1.0)
                } else {
                    shift
                };
                if event.fresh {
                    for splice in &mut self.lanes.splice {
                        splice.reset();
                    }
                }
                let settings = SpliceSettings {
                    period: 0.04 * rate,
                    fade: 0.01 * rate,
                    rate: (now_shift / 12.0).exp2(),
                    delay: 0.0,
                    reverse: 0.0,
                };
                let lanes = &mut self.lanes;
                [
                    lanes.splice[0].next(
                        &lanes.rings[ring][0],
                        &settings,
                        false,
                        &mut lanes.splice_dice,
                    ),
                    lanes.splice[1].next(
                        &lanes.rings[ring][1],
                        &settings,
                        false,
                        &mut lanes.splice_dice,
                    ),
                ]
            }
            _ => {
                let shortest = self.lane_value(which, 0, event, envelope) / 1_000.0 * rate;
                let longest =
                    (self.lane_value(which, 1, event, envelope) / 1_000.0 * rate).max(shortest);
                let reach = self.lane_value(which, 2, event, envelope) * spb;
                let chance = self.lane_value(which, 3, event, envelope) / 100.0;
                let again = self.lane_value(which, 4, event, envelope) / 100.0;
                let backwards = self.lane_value(which, 5, event, envelope) / 100.0;
                let seed = Self::mixed(self.seed());
                let shuffler = &mut self.lanes.shuffler;
                if event.fresh {
                    *shuffler = Shuffler {
                        source: now,
                        last_source: now,
                        live: true,
                        ..Shuffler::default()
                    };
                }
                if event.age >= shuffler.next {
                    shuffler.count += 1;
                    let mut draw =
                        rng::stream(seed ^ event.index ^ shuffler.count, "fx/feint/shuffle");
                    shuffler.length = draw.range(shortest, longest).max(64.0);
                    shuffler.next = event.age + shuffler.length;
                    shuffler.position = 0.0;
                    let roll = draw.unit();
                    let previous = shuffler.source;
                    if roll < chance {
                        shuffler.source =
                            now - draw.range(shuffler.length, reach.max(shuffler.length + 1.0));
                        shuffler.live = false;
                    } else if roll < chance + again {
                        shuffler.source = shuffler.last_source;
                        shuffler.live = false;
                    } else {
                        shuffler.source = now;
                        shuffler.live = true;
                    }
                    shuffler.last_source = previous;
                    shuffler.backward = !shuffler.live && draw.unit() < backwards;
                }
                shuffler.position += 1.0;
                let within = shuffler.position;
                let edge = (within / 48.0)
                    .min((shuffler.length - within) / 48.0)
                    .clamp(0.0, 1.0);
                if shuffler.live {
                    return [input[0], input[1]];
                }
                let source = if shuffler.backward {
                    shuffler.source + shuffler.length - within
                } else {
                    shuffler.source + within
                };
                let behind = now - source;
                [
                    read(&self.lanes, 0, behind) * edge,
                    read(&self.lanes, 1, behind) * edge,
                ]
            }
        }
    }
}

/// ⛔ The face's side: the bank as a grid, the editor's moves, where each reading sits (TASK-654).
pub mod face;

#[cfg(test)]
mod tests;
