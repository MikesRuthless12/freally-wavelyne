//! ⛔⛔ **`Wavelyne Shaper`'s controls** — the roster's [`ParamSpec`]s, in panel order, and the
//! index of each, so the DSP reads a control by a constant and a test holds every constant to the
//! table (`the_control_indices_name_the_registrys_controls`).
//!
//! ## The layout
//!
//! 1. **The whole device's** ([`GLOBALS`] of them): the master mix, the output, the swing and
//!    pulse width every curve is read through, the transient detector every shaper shares, the
//!    follower's source, the curve bank and the seed.
//! 2. **One block per shaper**, [`STRIDE`] controls each, the same offsets for every kind
//!    ([`common`]): on, timing, trigger, one-shot, smoothing, depth, mix, the three bands, and the
//!    envelope follower. [`at`] is a kind's control at an offset.
//! 3. **Each kind's own**, after every block ([`specific`]).
//!
//! ⛔ **A project stores these positionally.** A control added later goes after the last one,
//! never between: the blocks' offsets are fixed for ever.
//!
//! ⚠ Every label is the kind's name then the control's (`Volume Mix`, `Filter Sync`), so an
//! automation lane or a recipe line says which shaper it moves.

use crate::device::{ParamSpec, Taper, Unit};

/// How many shapers the stack has — one of each kind.
pub const KINDS: usize = 11;

/// ⛔ The kinds, in the blocks' order (and the default chain's names). Their display names are
/// the labels' first word.
pub mod kind {
    /// Gain, drawn: gates, pumps and tremolo.
    pub const VOLUME: usize = 0;
    /// Where it sits, drawn: auto-pan.
    pub const PAN: usize = 1;
    /// How wide, drawn: the side signal from mono to twice its width.
    pub const WIDTH: usize = 2;
    /// A multimode filter's cutoff (lane A) and resonance (lane B), drawn.
    pub const FILTER: usize = 3;
    /// Where in the recent past it plays from, drawn: half time, stutter, reverse, tape stop.
    pub const TIME: usize = 4;
    /// A noise layer's level (lane A) and pitch (lane B), drawn.
    pub const NOISE: usize = 5;
    /// Bit depth (lane A) and sample rate (lane B), drawn.
    pub const CRUSH: usize = 6;
    /// Drive into a transfer curve, drawn.
    pub const DRIVE: usize = 7;
    /// Transposition, drawn.
    pub const PITCH: usize = 8;
    /// A flanger's or phaser's centre (lane A) and feedback (lane B), drawn.
    pub const COMB: usize = 9;
    /// A reverb's send (lane A) and return (lane B), drawn.
    pub const REVERB: usize = 10;
}

/// Each kind's id — the word a project's chain order and curves are stored under.
pub const KIND_IDS: [&str; KINDS] = [
    "volume", "pan", "width", "filter", "time", "noise", "crush", "drive", "pitch", "comb",
    "reverb",
];

/// ⛔ Which kinds draw a second curve (lane B): the filter's resonance, the noise's pitch, the
/// crusher's rate, the comb's feedback and the reverb's return.
pub const HAS_LANE_B: [bool; KINDS] = [
    false, false, false, true, false, true, true, false, false, true, true,
];

// ─────────────────────────────────────────────────────────────────────────────
// The whole device's
// ─────────────────────────────────────────────────────────────────────────────

/// Scales every shaper's mix at once — a whole chain morphed in and out.
pub const MASTER_MIX: usize = 0;
/// The last gain, dB.
pub const OUTPUT: usize = 1;
/// The off-steps of every curve's sixteen-step grid pushed late, %.
pub const SWING: usize = 2;
/// Where the middle of every cycle falls, %: 50 is even.
pub const PULSE_WIDTH: usize = 3;
/// How far a MIDI note's velocity moves the pulse width, %.
pub const VELOCITY_WIDTH: usize = 4;
/// A `Note` rate's transposition, semitones.
pub const NOTE_TRANSPOSE: usize = 5;
/// The transient detector's law: drums, general or dense.
pub const DETECTOR: usize = 6;
/// ⛔ What the detector listened to — retired 2026-12-05 (the owner: no live patent): a hit marked
/// in the shaper's own input and its curve restarted on it is what Dolby's 2006 family claims
/// (US 9,450,551 B2 …, `docs/legal-review.md`). The detector hears the side-chain only.
pub const DETECTOR_SOURCE: usize = 7;
/// How loud a hit must be to restart a curve, dB.
pub const DETECTOR_THRESHOLD: usize = 8;
/// The detector's band, its low edge, Hz.
pub const DETECTOR_LOW_CUT: usize = 9;
/// The detector's band, its high edge, Hz.
pub const DETECTOR_HIGH_CUT: usize = 10;
/// How late a restart lands after the hit, ms.
pub const DETECTOR_SHIFT: usize = 11;
/// The shortest time between two restarts, ms.
pub const DETECTOR_HOLD: usize = 12;
/// What every follower listens to: this track, or the side-chain.
pub const FOLLOW_SOURCE: usize = 13;
/// The curve bank: off, a note latches its curve, or holds it while down.
pub const BANK: usize = 14;
/// Where a bank change lands: at once, or on the next grid line.
pub const BANK_SYNC: usize = 15;
/// The random pan's, the noise's and the jitter's seed.
pub const SEED: usize = 16;
/// How many whole-device controls there are.
pub const GLOBALS: usize = SEED + 1;

// ─────────────────────────────────────────────────────────────────────────────
// One block per shaper
// ─────────────────────────────────────────────────────────────────────────────

/// ⛔ The offsets inside a shaper's block — the same for every kind.
pub mod common {
    /// Whether this shaper is in the chain.
    pub const ON: usize = 0;
    /// Its cycle: free, a note value (straight, dotted or triplet) or the played note's pitch.
    pub const SYNC: usize = 1;
    /// Its free rate, Hz.
    pub const RATE: usize = 2;
    /// What restarts it: the song's position, MIDI notes or audio transients.
    pub const TRIGGER: usize = 3;
    /// Loop, or once per restart.
    pub const LOOP: usize = 4;
    /// Where a one-shot stops and holds, % of the cycle.
    pub const END: usize = 5;
    /// The curve's start shifted along the cycle, %.
    pub const PHASE: usize = 6;
    /// Hard corners rounded, ms.
    pub const SMOOTHING: usize = 7;
    /// How far the curve moves what it moves, %.
    pub const DEPTH: usize = 8;
    /// Dry/wet, %.
    pub const MIX: usize = 9;
    /// One band, or three.
    pub const BANDS: usize = 10;
    /// The low split, Hz.
    pub const CROSSOVER_1: usize = 11;
    /// The high split, Hz.
    pub const CROSSOVER_2: usize = 12;
    /// The splits' slope: 6, 12 or 24 dB/oct.
    pub const BAND_SLOPE: usize = 13;
    /// The low band's dry/wet, %.
    pub const LOW_MIX: usize = 14;
    /// The mid band's dry/wet, %.
    pub const MID_MIX: usize = 15;
    /// The high band's dry/wet, %.
    pub const HIGH_MIX: usize = 16;
    /// One band heard alone.
    pub const BAND_SOLO: usize = 17;
    /// How far the envelope follower moves the curve, %.
    pub const FOLLOW: usize = 18;
    /// The follower's attack, ms.
    pub const FOLLOW_ATTACK: usize = 19;
    /// The follower's release, ms.
    pub const FOLLOW_RELEASE: usize = 20;
    /// Added to the curve, or multiplied with it.
    pub const FOLLOW_MODE: usize = 21;
}

/// How many controls a shaper's block has.
pub const STRIDE: usize = common::FOLLOW_MODE + 1;

/// ⛔ **Kind `kind`'s control at `offset`** (one of [`common`]).
#[must_use]
pub const fn at(kind: usize, offset: usize) -> usize {
    GLOBALS + kind * STRIDE + offset
}

// ─────────────────────────────────────────────────────────────────────────────
// Each kind's own
// ─────────────────────────────────────────────────────────────────────────────

/// Where the kinds' own controls start.
const SPECIFIC_BASE: usize = GLOBALS + KINDS * STRIDE;

/// ⛔ The kinds' own controls, after every block.
pub mod specific {
    use super::SPECIFIC_BASE as B;
    /// The volume's output trim, dB.
    pub const VOLUME_TRIM: usize = B;
    /// A one-knob duck shape in place of the drawn curve, or off.
    pub const VOLUME_DUCK: usize = B + 1;
    /// How much of the cycle the duck lasts, %.
    pub const VOLUME_DUCK_LENGTH: usize = B + 2;
    /// The pan law.
    pub const PAN_LAW: usize = B + 3;
    /// The short delay that pans by time, ms.
    pub const PAN_DELAY: usize = B + 4;
    /// Level panning against time panning, %.
    pub const PAN_DELAY_MIX: usize = B + 5;
    /// Where the pan's centre sits, %.
    pub const PAN_OFFSET: usize = B + 6;
    /// A seeded new place each cycle, %.
    pub const PAN_RANDOM: usize = B + 7;
    /// The width's level held as it widens.
    pub const WIDTH_COMPENSATION: usize = B + 8;
    /// Low pass, high pass, band pass, notch or peak.
    pub const FILTER_TYPE: usize = B + 9;
    /// 6, 12 or 24 dB/oct.
    pub const FILTER_SLOPE: usize = B + 10;
    /// Clean, or warm (saturation inside the resonance).
    pub const FILTER_CHARACTER: usize = B + 11;
    /// The cutoff the curve's bottom reaches, Hz.
    pub const FILTER_LOW: usize = B + 12;
    /// The cutoff the curve's top reaches, Hz.
    pub const FILTER_HIGH: usize = B + 13;
    /// The resonance lane B's top reaches, %.
    pub const FILTER_RESONANCE: usize = B + 14;
    /// The left and right cutoffs apart, semitones.
    pub const FILTER_SPREAD: usize = B + 15;
    /// Drive inside the resonance, dB.
    pub const FILTER_DRIVE: usize = B + 16;
    /// Let the resonance ring on its own.
    pub const FILTER_SELF_OSCILLATION: usize = B + 17;
    /// The cutoff following the played note, %.
    pub const FILTER_KEY_TRACK: usize = B + 18;
    /// The peak type's lift, dB.
    pub const FILTER_PEAK_GAIN: usize = B + 19;
    /// How far back the time curve's bottom reaches.
    pub const TIME_RANGE: usize = B + 20;
    /// The fade at every jump, ms (0 is instant).
    pub const TIME_FADE: usize = B + 21;
    /// The read head: standard or high.
    pub const TIME_QUALITY: usize = B + 22;
    /// A tape-style slow-down in place of the drawn curve, or off.
    pub const HALF_TIME: usize = B + 23;
    /// Which noise.
    pub const NOISE_TYPE: usize = B + 24;
    /// The noise's level at the curve's top, dB.
    pub const NOISE_TRIM: usize = B + 25;
    /// The noise's low edge, Hz.
    pub const NOISE_LOW_CUT: usize = B + 26;
    /// The noise's high edge, Hz.
    pub const NOISE_HIGH_CUT: usize = B + 27;
    /// How far lane B pitches the noise, semitones either way.
    pub const NOISE_PITCH: usize = B + 28;
    /// One noise in both channels.
    pub const NOISE_MONO: usize = B + 29;
    /// The noise alone, the input out.
    pub const NOISE_ONLY: usize = B + 30;
    /// The fewest bits the curve's bottom reaches.
    pub const CRUSH_BITS: usize = B + 31;
    /// The lowest rate lane B's bottom reaches, Hz.
    pub const CRUSH_RATE: usize = B + 32;
    /// A push off centre before the steps, %.
    pub const CRUSH_BIAS: usize = B + 33;
    /// Dither before the steps, %.
    pub const CRUSH_DITHER: usize = B + 34;
    /// The rate's clock wandering, %.
    pub const CRUSH_JITTER: usize = B + 35;
    /// A low-pass before the rate drops.
    pub const CRUSH_ANTI_ALIAS: usize = B + 36;
    /// The top taken off as it crushes, %.
    pub const CRUSH_DARKEN: usize = B + 37;
    /// Which transfer curve.
    pub const DRIVE_CURVE: usize = B + 38;
    /// The gain the curve's top drives in with, dB.
    pub const DRIVE_GAIN: usize = B + 39;
    /// The drive's output, dB.
    pub const DRIVE_OUTPUT: usize = B + 40;
    /// A push off centre for even harmonics, %.
    pub const DRIVE_BIAS: usize = B + 41;
    /// A tilt mixed in with the drive, %.
    pub const DRIVE_TONE: usize = B + 42;
    /// How much louder the peaks of the drive come out, %.
    pub const DRIVE_ACCENT: usize = B + 43;
    /// The quiet parts pushed down before the drive, %.
    pub const DRIVE_EXPAND: usize = B + 44;
    /// How far the curve's top and bottom transpose, semitones.
    pub const PITCH_RANGE: usize = B + 45;
    /// The grain: short, medium or long.
    pub const PITCH_GRAIN: usize = B + 46;
    /// Whole semitones only.
    pub const PITCH_SNAP: usize = B + 47;
    /// A flanger (feedback either way) or a phaser of 2–8 notches.
    pub const COMB_MODE: usize = B + 48;
    /// How far the curve sweeps the centre, %.
    pub const COMB_RANGE: usize = B + 49;
    /// The feedback lane B's top reaches, %.
    pub const COMB_FEEDBACK: usize = B + 50;
    /// The reverb's size.
    pub const REVERB_SIZE: usize = B + 51;
    /// The reverb's decay, seconds.
    pub const REVERB_DECAY: usize = B + 52;
    /// The reverb's pre-delay, ms.
    pub const REVERB_PRE_DELAY: usize = B + 53;
    /// The reverb's width, %.
    pub const REVERB_WIDTH: usize = B + 54;
    /// The tail cleared where the return curve drops to silence.
    pub const REVERB_CLEAR: usize = B + 55;
    /// ⛔ The curve bank's slot chosen by automation: off (the drawn curves), or a slot loaded
    /// the moment it is chosen — what a note does, from an automation lane.
    pub const BANK_SLOT: usize = B + 56;
    /// ⛔ The bar's first beat stressed (up to 100 %: every other beat's movement taken away) or
    /// dropped (down to −100 %: the first beat's taken away), %.
    pub const ACCENT: usize = B + 57;
    /// ⛔ How many MIDI or audio triggers make one move (1 → 12): every one, or every second …
    pub const TRIGGER_DIVIDE: usize = B + 58;
    /// ⛔ What a MIDI or audio trigger does: 1 restarts the curve; 2 → 16 moves it on by one of
    /// that many steps and holds it there (2 is a ping-pong between the curve's two halves).
    pub const TRIGGER_STEPS: usize = B + 59;
    /// ⛔ The level every follower starts moving at, dB: under it a follower reads nothing, and
    /// from it up to full scale it reads 0 → 1.
    pub const FOLLOW_THRESHOLD: usize = B + 60;
    /// ⛔ How a follower reads its level: in proportion, or all or nothing at the threshold.
    pub const FOLLOW_RESPONSE: usize = B + 61;
    /// ⛔ Added to every follower's reading before it meets the curve, %.
    pub const FOLLOW_OFFSET: usize = B + 62;
    /// ⛔ Every follower's amount multiplied by 1, 2, 4 or 8.
    pub const FOLLOW_RANGE: usize = B + 63;
    /// ⛔ How far a follower pushes a free or note cycle's rate, octaves at its full reading.
    pub const FOLLOW_RATE: usize = B + 64;
    /// ⛔ How long a follower holds its peak before it releases, ms.
    pub const FOLLOW_HOLD: usize = B + 65;
    /// ⛔ The output replaced by what the detector hears (its band), or by what the followers
    /// hear (the side-chain, or the input), to set them by ear.
    pub const LISTEN: usize = B + 66;
    /// ⛔ The volume's rises slowed, ms: how long a step up of the whole graph takes.
    pub const VOLUME_ATTACK: usize = B + 67;
    /// ⛔ The volume's falls slowed, ms: how long a step down of the whole graph takes.
    pub const VOLUME_RELEASE: usize = B + 68;
    /// ⛔ The shape of those rises and falls, %: −100 fast then slow, 0 straight, 100 slow then
    /// fast.
    pub const VOLUME_TENSION: usize = B + 69;
    /// ⛔ How long the slow-down takes to come in when it is chosen, and to go when it is
    /// turned off (instant → 16 bars) — reversible half way.
    pub const HALF_TIME_FADE: usize = B + 70;
    /// ⛔ The reverb shaper's dry level, % — the return is added to it.
    pub const REVERB_DRY: usize = B + 71;
    /// ⛔ The noise in the mid band, when the noise shaper runs in three bands: the same as the
    /// low band's, or another.
    pub const NOISE_MID_TYPE: usize = B + 72;
    /// ⛔ The noise in the high band.
    pub const NOISE_HIGH_TYPE: usize = B + 73;
    /// ⛔ A bank change restarts the curve it loads, so a slot plays from its start.
    pub const BANK_RESTART: usize = B + 74;
    /// ⛔ The comb's left and right centres apart, semitones (the right the higher).
    pub const COMB_SPREAD: usize = B + 75;
}

/// How many controls `Wavelyne Shaper` has.
pub const COUNT: usize = specific::COMB_SPREAD + 1;

/// ⛔ **Where each kind's lane A does nothing** — what the accent pulls a curve towards: full
/// volume, the centre, the input's own width, the filter open, now, no noise, no crush, no drive,
/// no transposition, the comb's middle, no send.
pub const NEUTRAL: [f64; KINDS] = [1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 1.0, 0.0, 0.5, 0.5, 0.0];

// ─────────────────────────────────────────────────────────────────────────────
// The choices
// ─────────────────────────────────────────────────────────────────────────────

/// Off, on.
const OFF_ON: &[&str] = &["Off", "On"];

/// ⛔ **The cycles a curve plays over**: free (Hz), each note value from 1/128 to 32 bars
/// straight, dotted (D) and triplet (T), or the pitch of the played note. See
/// [`super::timing::cycle_of`], which reads these by position.
pub const SYNCS: &[&str] = &[
    "Free",
    "1/128",
    "1/128D",
    "1/128T",
    "1/64",
    "1/64D",
    "1/64T",
    "1/32",
    "1/32D",
    "1/32T",
    "1/16",
    "1/16D",
    "1/16T",
    "1/8",
    "1/8D",
    "1/8T",
    "1/4",
    "1/4D",
    "1/4T",
    "1/2",
    "1/2D",
    "1/2T",
    "1 bar",
    "1 bar D",
    "1 bar T",
    "2 bars",
    "2 bars D",
    "2 bars T",
    "4 bars",
    "4 bars D",
    "4 bars T",
    "8 bars",
    "8 bars D",
    "8 bars T",
    "16 bars",
    "16 bars D",
    "16 bars T",
    "32 bars",
    "32 bars D",
    "32 bars T",
    "Note",
];

/// [`SYNCS`] position of a straight 1/16.
pub const SYNC_SIXTEENTH: f64 = 10.0;
/// [`SYNCS`] position of a straight 1/8.
pub const SYNC_EIGHTH: f64 = 13.0;
/// [`SYNCS`] position of a straight 1/4.
pub const SYNC_QUARTER: f64 = 16.0;
/// [`SYNCS`] position of a straight 1/2.
pub const SYNC_HALF: f64 = 19.0;
/// [`SYNCS`] position of one bar.
pub const SYNC_BAR: f64 = 22.0;
/// [`SYNCS`] position of two bars.
pub const SYNC_TWO_BARS: f64 = 25.0;

/// What restarts a curve.
const TRIGGERS: &[&str] = &["Song", "MIDI", "Audio"];
/// Loop, once, or loop only while a note is held (and hold the end when it is let go).
const LOOPS: &[&str] = &["Loop", "One Shot", "Note Gate"];
/// One band or three.
const BAND_COUNTS: &[&str] = &["One Band", "Three Bands"];
/// The splits' slopes.
const SLOPES: &[&str] = &["6 dB/oct", "12 dB/oct", "24 dB/oct"];
/// A band heard alone.
const SOLOS: &[&str] = &["Off", "Low", "Mid", "High"];
/// How the follower meets the curve.
const FOLLOW_MODES: &[&str] = &["Add", "Multiply"];
/// The detector's laws.
const DETECTORS: &[&str] = &["Drums", "General", "Dense"];
/// What a detector or follower listens to.
const SOURCES: &[&str] = &["Input", "Sidechain"];
/// The curve bank: a note latches its slot, holds it while down, or plays it for one cycle.
const BANKS: &[&str] = &["Off", "Latch", "Momentary", "One Shot"];
/// How a follower reads its level.
const FOLLOW_RESPONSES: &[&str] = &["Proportional", "Gate"];
/// Every follower's amount, multiplied.
const FOLLOW_RANGES: &[&str] = &["x1", "x2", "x4", "x8"];
/// What the output is replaced by, to set the detector or the followers by ear.
const LISTENS: &[&str] = &["Off", "Detector", "Follower"];
/// How long the slow-down takes to come and go.
pub const HALF_TIME_FADES: &[&str] = &[
    "Instant", "1/4", "1/2", "1 bar", "2 bars", "4 bars", "8 bars", "16 bars",
];
/// Where a bank change lands.
const BANK_SYNCS: &[&str] = &["Off", "1/16", "1/8", "1/4", "1/2", "1 bar"];
/// The bank's slots by automation: off, or slots one to eleven.
const BANK_SLOT_CHOICES: &[&str] = &[
    "Off", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11",
];

/// ⛔ **The sixteen one-knob duck shapes**, in five families: standard ducks, sub-bass ducks,
/// kick trims, inverse swells and rhythmic pulses. See [`super::shapes::duck`].
pub const DUCKS: &[&str] = &[
    "Off",
    "Soft Pump",
    "Hard Pump",
    "Quick Dip",
    "Long Dip",
    "Smooth Dip",
    "Late Release",
    "Punch Gap",
    "Gentle Breath",
    "Sub Clear",
    "Sub Tuck",
    "Click Trim",
    "Tail Trim",
    "Rise",
    "Late Rise",
    "Double Pulse",
    "Triple Pulse",
];

/// The pan laws.
const PAN_LAWS: &[&str] = &["Equal Power", "Compromise", "Linear", "Balance", "Rotate"];
/// The filter's types.
const FILTER_TYPES: &[&str] = &["Low Pass", "High Pass", "Band Pass", "Notch", "Peak"];
/// The filter's slopes.
const FILTER_SLOPES: &[&str] = &["6 dB/oct", "12 dB/oct", "24 dB/oct"];
/// The filter's characters: clean, or driven into a resonance saturated softly or clipped hard.
const CHARACTERS: &[&str] = &["Clean", "Warm", "Hard"];
/// How far back the time curve's bottom reaches.
const TIME_RANGES: &[&str] = &[
    "Cycle", "1 bar", "2 bars", "4 bars", "8 bars", "2.5 ms", "10 ms", "20 ms",
];
/// The time shaper's read head.
const QUALITIES: &[&str] = &["Standard", "High"];
/// The tape-style slow-downs: half speed (an octave down), two thirds (a fifth down) and a
/// quarter (two octaves down).
const HALF_TIMES: &[&str] = &["Off", "Half", "Two Thirds", "Quarter"];
/// ⛔ **The noises' names, in the selector's order** — with `$first` before them (the mid and high
/// bands' selectors start with "Same"). One list, so the three selectors never drift apart.
macro_rules! noise_names {
    ($($first:literal),*) => {
        &[
            $($first,)*
            "White",
            "Pink",
            "Brown",
            "Blue",
            "Violet",
            "Velvet",
            "Air",
            "Breath",
            "Rain",
            "Hiss",
            "Crackle",
            "Static",
            "Digital",
            "Metal",
            "Sizzle",
            "Snare Body",
            "Shaker",
            "Surf",
            "Steam",
            "Fire",
            "Surface",
            "Rumble",
            "Hats",
            "Clap Body",
            "Brush",
            // ⛔ The recipe noises (`super::noise::RECIPES`), family by family.
            "Low Band",
            "Mid Band",
            "High Band",
            "Narrow",
            "Sample Hold",
            "Ticks",
            "Chopped",
            "Dark",
            "Wind",
            "Gusts",
            "Stream",
            "Waterfall",
            "Leaves",
            "Gravel",
            "Murmur",
            "Applause",
            "Bubbles",
            "Tape",
            "Hum 50",
            "Hum 60",
            "Buzz",
            "Fan",
            "Radio",
            "Dropouts",
            "Crunch",
            "Ride Body",
            "Crash Body",
            "Swish Body",
            "Splash Body",
            "Bell Body",
            "Kick Body",
            "Tom Body",
            "Rim Body",
            "Hand Drum Body",
            "Tambourine",
            "Cabasa",
            "Your File",
        ]
    };
}

/// ⛔ **The noises, made in code** (no recording anywhere): synthetic, organic, hardware, cymbal
/// and percussion bodies — and the producer's own file, always last. See
/// [`super::noise::NoiseKind`].
pub const NOISES: &[&str] = noise_names!();
/// ⛔ The mid and high bands' noises: the low band's ("Same"), or one of [`NOISES`].
const BAND_NOISES: &[&str] = noise_names!("Same");
/// ⛔ **The drive's twelve transfer curves**, named ours. See [`super::drive::law_of`].
pub const DRIVE_CURVES: &[&str] = &[
    "Soft",
    "Smooth",
    "Hard",
    "Round",
    "Square",
    "Parabolic",
    "Half Rectify",
    "Full Rectify",
    "Fold",
    "Sine Fold",
    "Wrap",
    "Triple Fold",
];
/// The pitch shaper's grains.
const GRAINS: &[&str] = &["Short", "Medium", "Long"];
/// The comb's modes.
const COMB_MODES: &[&str] = &[
    "Flanger",
    "Flanger Inverted",
    "Phaser 2",
    "Phaser 4",
    "Phaser 6",
    "Phaser 8",
];

// ─────────────────────────────────────────────────────────────────────────────
// The table
// ─────────────────────────────────────────────────────────────────────────────

/// The whole device's controls.
const GLOBAL_PARAMS: [ParamSpec; GLOBALS] = [
    ParamSpec::new(
        "master_mix",
        "Master Mix",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "output",
        "Output",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "swing",
        "Swing",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pulse_width",
        "Pulse Width",
        Unit::Percent,
        1.0,
        99.0,
        50.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "velocity_width",
        "Velocity Width",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "note_transpose",
        "Note Transpose",
        Unit::Semitones,
        -36.0,
        36.0,
        0.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("detector", "Detector", DETECTORS, 1.0),
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): *Input* marked hits in
    // the shaper's own input and restarted its curves on them — Dolby's 2006 family (US 9,450,551
    // B2 …, `docs/legal-review.md`). The detector hears the side-chain only; its place is kept
    // (`ParamSpec::retired`).
    ParamSpec::choice("detector_source", "Detector Source", SOURCES, 0.0).retired(),
    ParamSpec::new(
        "detector_threshold",
        "Detector Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -30.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "detector_low_cut",
        "Detector Low Cut",
        Unit::Hertz,
        20.0,
        20_000.0,
        20.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "detector_high_cut",
        "Detector High Cut",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "detector_shift",
        "Detector Shift",
        Unit::Milliseconds,
        0.0,
        10.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "detector_hold",
        "Detector Hold",
        Unit::Milliseconds,
        10.0,
        1_000.0,
        60.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::choice("follow_source", "Follow Source", SOURCES, 0.0),
    ParamSpec::choice("bank", "Curve Bank", BANKS, 0.0),
    ParamSpec::choice("bank_sync", "Curve Bank Sync", BANK_SYNCS, 0.0),
    ParamSpec::new(
        "seed",
        "Seed",
        Unit::Count,
        0.0,
        9_999.0,
        0.0,
        Taper::Stepped,
        0,
    ),
];

/// ⛔ **One shaper's block**: `$name` is the kind's display word, `$id` its id; then its
/// defaults — on, cycle and smoothing.
macro_rules! block {
    ($name:literal, $id:literal, $on:expr, $sync:expr, $smoothing:expr) => {
        [
            ParamSpec::choice(concat!($id, "_on"), concat!($name, " On"), OFF_ON, $on),
            ParamSpec::choice(concat!($id, "_sync"), concat!($name, " Sync"), SYNCS, $sync),
            ParamSpec::new(
                concat!($id, "_rate"),
                // ⚠ "Free Rate", not "Rate": `Crush Rate` is already a crusher's sample rate.
                concat!($name, " Free Rate"),
                Unit::Hertz,
                // ⚠ The slowest pan drift to an audio-rate wobble: 0.01 Hz → 5.24 kHz.
                0.01,
                5_240.0,
                1.0,
                Taper::Logarithmic,
                2,
            ),
            ParamSpec::choice(
                concat!($id, "_trigger"),
                concat!($name, " Trigger"),
                TRIGGERS,
                0.0,
            ),
            ParamSpec::choice(
                concat!($id, "_loop"),
                concat!($name, " Loop Mode"),
                LOOPS,
                0.0,
            ),
            ParamSpec::new(
                concat!($id, "_end"),
                concat!($name, " End"),
                Unit::Percent,
                1.0,
                100.0,
                100.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_phase"),
                concat!($name, " Phase"),
                Unit::Percent,
                0.0,
                100.0,
                0.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_smoothing"),
                concat!($name, " Smoothing"),
                Unit::Milliseconds,
                0.0,
                100.0,
                $smoothing,
                Taper::Squared,
                1,
            ),
            ParamSpec::new(
                concat!($id, "_depth"),
                concat!($name, " Depth"),
                Unit::Percent,
                0.0,
                100.0,
                100.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_mix"),
                concat!($name, " Mix"),
                Unit::Percent,
                0.0,
                100.0,
                100.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::choice(
                concat!($id, "_bands"),
                concat!($name, " Bands"),
                BAND_COUNTS,
                0.0,
            ),
            ParamSpec::new(
                concat!($id, "_crossover_1"),
                concat!($name, " Crossover 1"),
                Unit::Hertz,
                20.0,
                20_000.0,
                200.0,
                Taper::Logarithmic,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_crossover_2"),
                concat!($name, " Crossover 2"),
                Unit::Hertz,
                20.0,
                20_000.0,
                2_500.0,
                Taper::Logarithmic,
                0,
            ),
            ParamSpec::choice(
                concat!($id, "_band_slope"),
                concat!($name, " Band Slope"),
                SLOPES,
                2.0,
            ),
            ParamSpec::new(
                concat!($id, "_low_mix"),
                concat!($name, " Low Mix"),
                Unit::Percent,
                0.0,
                100.0,
                100.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_mid_mix"),
                concat!($name, " Mid Mix"),
                Unit::Percent,
                0.0,
                100.0,
                100.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_high_mix"),
                concat!($name, " High Mix"),
                Unit::Percent,
                0.0,
                100.0,
                100.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::choice(
                concat!($id, "_band_solo"),
                concat!($name, " Band Solo"),
                SOLOS,
                0.0,
            ),
            ParamSpec::new(
                concat!($id, "_follow"),
                concat!($name, " Follow"),
                Unit::Percent,
                -200.0,
                200.0,
                0.0,
                Taper::Linear,
                0,
            ),
            ParamSpec::new(
                concat!($id, "_follow_attack"),
                concat!($name, " Follow Attack"),
                Unit::Milliseconds,
                0.1,
                500.0,
                5.0,
                Taper::Logarithmic,
                1,
            ),
            ParamSpec::new(
                concat!($id, "_follow_release"),
                concat!($name, " Follow Release"),
                Unit::Milliseconds,
                1.0,
                5_000.0,
                150.0,
                Taper::Logarithmic,
                0,
            ),
            ParamSpec::choice(
                concat!($id, "_follow_mode"),
                concat!($name, " Follow Mode"),
                FOLLOW_MODES,
                0.0,
            ),
        ]
    };
}

/// ⛔ Every shaper's block, in [`kind`]'s order. ⚠ Only the volume is on at the defaults: a
/// quarter-note pump.
// ⚠ Large, and a `const` on purpose: it is only read while [`TABLE`] is built, at compile time —
// never copied at run time.
#[allow(clippy::large_const_arrays)]
const BLOCKS: [[ParamSpec; STRIDE]; KINDS] = [
    block!("Volume", "volume", 1.0, SYNC_QUARTER, 1.0),
    block!("Pan", "pan", 0.0, SYNC_BAR, 0.0),
    block!("Width", "width", 0.0, SYNC_HALF, 0.0),
    block!("Filter", "filter", 0.0, SYNC_BAR, 0.0),
    block!("Time", "time", 0.0, SYNC_BAR, 0.0),
    block!("Noise", "noise", 0.0, SYNC_QUARTER, 0.0),
    block!("Crush", "crush", 0.0, SYNC_HALF, 0.0),
    block!("Drive", "drive", 0.0, SYNC_QUARTER, 0.0),
    block!("Pitch", "pitch", 0.0, SYNC_BAR, 0.0),
    block!("Comb", "comb", 0.0, SYNC_TWO_BARS, 0.0),
    block!("Reverb", "reverb", 0.0, SYNC_HALF, 0.0),
];

/// How many kind-specific controls there are.
const SPECIFICS: usize = COUNT - SPECIFIC_BASE;

/// The kinds' own controls, in [`specific`]'s order.
const SPECIFIC_PARAMS: [ParamSpec; SPECIFICS] = [
    // Volume
    ParamSpec::new(
        "volume_trim",
        "Volume Trim",
        Unit::Decibels,
        -24.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("volume_duck", "Volume Duck", DUCKS, 0.0),
    ParamSpec::new(
        "volume_duck_length",
        "Volume Duck Length",
        Unit::Percent,
        5.0,
        100.0,
        60.0,
        Taper::Linear,
        0,
    ),
    // Pan
    ParamSpec::choice("pan_law", "Pan Law", PAN_LAWS, 0.0),
    ParamSpec::new(
        "pan_delay",
        "Pan Delay",
        Unit::Milliseconds,
        0.0,
        40.0,
        2.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "pan_delay_mix",
        "Pan Delay Mix",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pan_offset",
        "Pan Offset",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "pan_random",
        "Pan Random",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // Width
    ParamSpec::choice("width_compensation", "Width Compensation", OFF_ON, 0.0),
    // Filter
    ParamSpec::choice("filter_type", "Filter Type", FILTER_TYPES, 0.0),
    ParamSpec::choice("filter_slope", "Filter Slope", FILTER_SLOPES, 1.0),
    ParamSpec::choice("filter_character", "Filter Character", CHARACTERS, 0.0),
    ParamSpec::new(
        "filter_low",
        "Filter Floor",
        Unit::Hertz,
        20.6,
        21_100.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter_high",
        "Filter Ceiling",
        Unit::Hertz,
        20.6,
        21_100.0,
        12_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "filter_resonance",
        "Filter Resonance",
        Unit::Percent,
        0.0,
        100.0,
        30.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "filter_spread",
        "Filter Spread",
        Unit::Semitones,
        -60.0,
        60.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "filter_drive",
        "Filter Drive",
        Unit::Decibels,
        0.0,
        24.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice(
        "filter_self_oscillation",
        "Filter Self-Oscillation",
        OFF_ON,
        0.0,
    ),
    ParamSpec::new(
        "filter_key_track",
        "Filter Key Track",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "filter_peak_gain",
        "Filter Peak Gain",
        Unit::Decibels,
        0.0,
        24.0,
        12.0,
        Taper::Linear,
        1,
    ),
    // Time
    ParamSpec::choice("time_range", "Time Range", TIME_RANGES, 0.0),
    ParamSpec::new(
        "time_fade",
        "Time Fade",
        Unit::Milliseconds,
        0.0,
        20.0,
        2.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("time_quality", "Time Quality", QUALITIES, 0.0),
    ParamSpec::choice("half_time", "Half Time", HALF_TIMES, 0.0),
    // Noise
    ParamSpec::choice("noise_type", "Noise Type", NOISES, 1.0),
    ParamSpec::new(
        "noise_trim",
        "Noise Trim",
        Unit::Decibels,
        -48.0,
        12.0,
        -18.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "noise_low_cut",
        "Noise Low Cut",
        Unit::Hertz,
        20.0,
        20_000.0,
        120.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "noise_high_cut",
        "Noise High Cut",
        Unit::Hertz,
        20.0,
        20_000.0,
        20_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "noise_pitch",
        "Noise Pitch Range",
        Unit::Semitones,
        0.0,
        24.0,
        12.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("noise_mono", "Noise Mono", OFF_ON, 0.0),
    ParamSpec::choice("noise_only", "Noise Only", OFF_ON, 0.0),
    // Crush
    ParamSpec::new(
        "crush_bits",
        "Crush Bits",
        Unit::Count,
        1.0,
        16.0,
        4.0,
        Taper::Linear,
        1,
    ),
    // ⚠ Not `crush_rate`: that is the crush shaper's cycle rate, in its block.
    ParamSpec::new(
        "crush_sample_rate",
        "Crush Sample Rate",
        Unit::Hertz,
        8.82,
        44_100.0,
        4_000.0,
        Taper::Logarithmic,
        0,
    ),
    ParamSpec::new(
        "crush_bias",
        "Crush Bias",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "crush_dither",
        "Crush Dither",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "crush_jitter",
        "Crush Jitter",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("crush_anti_alias", "Crush Anti-Alias", OFF_ON, 0.0),
    ParamSpec::new(
        "crush_darken",
        "Crush Darken",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // Drive
    ParamSpec::choice("drive_curve", "Drive Curve", DRIVE_CURVES, 0.0),
    ParamSpec::new(
        "drive_gain",
        "Drive Gain",
        Unit::Decibels,
        -12.0,
        36.0,
        12.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "drive_output",
        "Drive Output",
        Unit::Decibels,
        -24.0,
        12.0,
        0.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::new(
        "drive_bias",
        "Drive Bias",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive_tone",
        "Drive Tone",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive_accent",
        "Drive Accent",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "drive_expand",
        "Drive Expand",
        Unit::Percent,
        0.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // Pitch
    ParamSpec::new(
        "pitch_range",
        "Pitch Range",
        Unit::Semitones,
        1.0,
        24.0,
        12.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::choice("pitch_grain", "Pitch Grain", GRAINS, 1.0),
    ParamSpec::choice("pitch_snap", "Pitch Snap", OFF_ON, 1.0),
    // Comb
    ParamSpec::choice("comb_mode", "Comb Mode", COMB_MODES, 0.0),
    ParamSpec::new(
        "comb_range",
        "Comb Range",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "comb_feedback",
        "Comb Feedback",
        Unit::Percent,
        0.0,
        95.0,
        60.0,
        Taper::Linear,
        0,
    ),
    // Reverb — the same ranges as `Wavelyne Reverb`'s own, which it hosts (Decay to 100 s and
    // Pre-Delay to 500 ms since TASK-643 widened them).
    // ⛔⛔ **Retired** (the owner, 2026-12-05: no live patent in any app): its hosted reverb's size (US 10,559,295 B1, claim 10). Its place is
    // kept so a saved project's later controls stay theirs (`ParamSpec::retired`).
    ParamSpec::new(
        "reverb_size",
        "Reverb Size",
        Unit::None,
        2.0,
        60.0,
        20.0,
        Taper::Logarithmic,
        1,
    )
    .retired(),
    ParamSpec::new(
        "reverb_decay",
        "Reverb Decay",
        Unit::Seconds,
        0.2,
        100.0,
        1.8,
        Taper::Logarithmic,
        2,
    ),
    ParamSpec::new(
        "reverb_pre_delay",
        "Reverb Pre-Delay",
        Unit::Milliseconds,
        0.0,
        500.0,
        20.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::new(
        "reverb_width",
        "Reverb Width",
        Unit::Percent,
        0.0,
        200.0,
        100.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("reverb_clear", "Reverb Clear", OFF_ON, 0.0),
    // The bank, by automation.
    ParamSpec::choice("bank_slot", "Curve Bank Slot", BANK_SLOT_CHOICES, 0.0),
    // The bar's first beat, stressed or dropped.
    ParamSpec::new(
        "accent",
        "Accent",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // The triggers: divided, and stepping rather than restarting.
    ParamSpec::new(
        "trigger_divide",
        "Trigger Divide",
        Unit::Count,
        1.0,
        12.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    ParamSpec::new(
        "trigger_steps",
        "Trigger Steps",
        Unit::Count,
        1.0,
        16.0,
        1.0,
        Taper::Stepped,
        0,
    ),
    // Every follower's reading.
    ParamSpec::new(
        "follow_threshold",
        "Follow Threshold",
        Unit::Decibels,
        -60.0,
        0.0,
        -60.0,
        Taper::Linear,
        1,
    ),
    ParamSpec::choice("follow_response", "Follow Response", FOLLOW_RESPONSES, 0.0),
    ParamSpec::new(
        "follow_offset",
        "Follow Offset",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    ParamSpec::choice("follow_range", "Follow Range", FOLLOW_RANGES, 0.0),
    ParamSpec::new(
        "follow_rate",
        "Follow Rate",
        Unit::Octaves,
        -4.0,
        4.0,
        0.0,
        Taper::Linear,
        2,
    ),
    ParamSpec::new(
        "follow_hold",
        "Follow Hold",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Squared,
        0,
    ),
    // To set the detector and the followers by ear.
    ParamSpec::choice("listen", "Listen", LISTENS, 0.0),
    // The volume's rises and falls slowed.
    ParamSpec::new(
        "volume_attack",
        "Volume Attack",
        Unit::Milliseconds,
        0.0,
        500.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "volume_release",
        "Volume Release",
        Unit::Milliseconds,
        0.0,
        1_000.0,
        0.0,
        Taper::Squared,
        1,
    ),
    ParamSpec::new(
        "volume_tension",
        "Volume Tension",
        Unit::Percent,
        -100.0,
        100.0,
        0.0,
        Taper::Linear,
        0,
    ),
    // The slow-down's fade.
    ParamSpec::choice("half_time_fade", "Half Time Fade", HALF_TIME_FADES, 0.0),
    // The reverb shaper's dry.
    ParamSpec::new(
        "reverb_dry",
        "Reverb Dry",
        Unit::Percent,
        0.0,
        100.0,
        100.0,
        Taper::Linear,
        0,
    ),
    // A noise per band.
    ParamSpec::choice("noise_mid_type", "Noise Mid Type", BAND_NOISES, 0.0),
    ParamSpec::choice("noise_high_type", "Noise High Type", BAND_NOISES, 0.0),
    // A bank change restarts its curve.
    ParamSpec::choice("bank_restart", "Curve Bank Restart", OFF_ON, 0.0),
    // The comb's sides apart.
    ParamSpec::new(
        "comb_spread",
        "Comb Spread",
        Unit::Semitones,
        -60.0,
        60.0,
        0.0,
        Taper::Linear,
        1,
    ),
];

/// Every control, in panel order.
// ⚠ Large, and a `const` on purpose: built at compile time and only ever borrowed whole
// ([`PARAMS`], which the roster's own `const` reads) — never copied at run time.
#[allow(clippy::large_const_arrays)]
const TABLE: [ParamSpec; COUNT] = {
    let mut out = [GLOBAL_PARAMS[0]; COUNT];
    let mut at = 0;
    while at < GLOBALS {
        out[at] = GLOBAL_PARAMS[at];
        at += 1;
    }
    let mut kind = 0;
    while kind < KINDS {
        let mut offset = 0;
        while offset < STRIDE {
            out[GLOBALS + kind * STRIDE + offset] = BLOCKS[kind][offset];
            offset += 1;
        }
        kind += 1;
    }
    let mut own = 0;
    while own < SPECIFICS {
        out[SPECIFIC_BASE + own] = SPECIFIC_PARAMS[own];
        own += 1;
    }
    out
};

/// ⛔ **The roster's view of every control** — `DeviceSpec::params` for `shaper`.
pub const PARAMS: &[ParamSpec] = &TABLE;
