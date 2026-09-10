//! ⛔ **Note transforms** — TASK-056, FR-021.
//!
//! Invert, reverse, stretch, legato, quantize, humanize and transpose-to-scale.
//!
//! ⛔ **PURE FUNCTIONS OVER NOTES.** Nothing here touches a project, a log or a
//! lock: each takes the notes it is given and answers with what they become. The
//! caller turns that into one gesture — which is what makes *"each is one undo
//! step"* structural rather than a rule somebody has to remember.
//!
//! ⛔ **GENERATION WRITES ON THE GRID; FEEL IS APPLIED AFTER.** [`quantize`] then
//! [`humanize`], in that order, always. The reason is testability: a test can say
//! *"the snare is on beat 3"* and mean the tick, because the thing that moved it
//! off the tick ran afterwards and is separately switchable. A generator that
//! wrote humanised timing in the first place would leave nothing that could ever
//! assert the grid.
//!
//! ⛔ **HUMANIZE IS SEEDED, AND THE SEED IS AN ARGUMENT.** A transform that
//! called a global random number generator would give two peers different music
//! from the same gesture, and would make every test about it a coin toss. The
//! seed comes in; the same seed gives the same notes on every machine, for ever.

use crate::project::Scale;
use crate::source::Note;

/// The most a note may be stretched or squeezed in one gesture.
///
/// ⛔ **A bound, because this multiplies a tick.** A factor of a million turns a
/// four-bar phrase into one that ends past the two-hour ceiling, and the failure
/// a producer would see is an operation refused *after* it looked like it worked.
pub const MAX_STRETCH: f64 = 64.0;

/// The least. ⚠ The reciprocal of [`MAX_STRETCH`], so the two are one rule.
pub const MIN_STRETCH: f64 = 1.0 / MAX_STRETCH;

/// The highest MIDI pitch. ⚠ Not 128 — a pitch is 0 to 127 inclusive.
const MAX_PITCH: i32 = 127;

/// The highest velocity. ⚠ 1 is the floor: zero would be a note-off.
const MAX_VELOCITY: i32 = 127;

/// ⛔ **Turns the phrase upside down about a pitch.**
///
/// ⚠ **The axis is a pitch, not "the middle".** Inverting about the average of
/// what happens to be selected gives a different answer every time the selection
/// changes by one note, which is not a transform a producer can aim.
///
/// ⚠ Pitches are clamped rather than wrapped: a wrap moves a note by an octave,
/// which is a different note in a way a clamp is not.
#[must_use]
pub fn invert(notes: &[Note], axis: u8) -> Vec<Note> {
    let axis = i32::from(axis);
    notes
        .iter()
        .map(|note| {
            let pitch = (axis * 2 - i32::from(note.pitch)).clamp(0, MAX_PITCH);
            Note {
                pitch: u8::try_from(pitch).unwrap_or(0),
                ..note.clone()
            }
        })
        .collect()
}

/// ⛔ **Plays the phrase backwards, in place.**
///
/// ⛔ **The span is the notes' OWN span**, first start to last end — not the
/// pattern's length. Reversing against a pattern that is four bars long when the
/// notes fill two would push every note into the empty half, which is a move
/// dressed up as a reversal.
///
/// ⚠ A note keeps its length. What is mirrored is where it begins, so the last
/// note becomes the first and lands where the phrase started.
#[must_use]
pub fn reverse(notes: &[Note]) -> Vec<Note> {
    let Some(span) = span_of(notes) else {
        return notes.to_vec();
    };
    let (first, last) = span;
    notes
        .iter()
        .map(|note| {
            let end = note.start_tick.saturating_add(note.length_ticks);
            Note {
                start_tick: first.saturating_add(last.saturating_sub(end)),
                ..note.clone()
            }
        })
        .collect()
}

/// ⛔ **Scales the phrase in time about its own first note.**
///
/// ⚠ **Both the starts and the lengths**, or a stretch is a spread: the notes
/// would move apart and keep their old durations, which sounds like a mistake
/// rather than a slower phrase.
///
/// ⚠ Every length keeps a floor of one tick. A squeeze that rounded a short note
/// to zero would delete it, and `check` refuses a zero-length note anyway — so
/// the alternative to the floor is a refusal a producer cannot act on.
#[must_use]
pub fn stretch(notes: &[Note], factor: f64) -> Vec<Note> {
    let factor = factor.clamp(MIN_STRETCH, MAX_STRETCH);
    let Some((first, _)) = span_of(notes) else {
        return notes.to_vec();
    };
    notes
        .iter()
        .map(|note| {
            let into = note.start_tick.saturating_sub(first);
            Note {
                start_tick: first.saturating_add(scaled(into, factor)),
                length_ticks: scaled(note.length_ticks, factor).max(1),
                ..note.clone()
            }
        })
        .collect()
}

/// ⛔ **Stretches every note to meet the next one on its own pitch.**
///
/// ⛔ **Per PITCH, not across the whole phrase.** A chord is several notes at one
/// tick; a legato that ran each of them to the next note *anywhere* would cut
/// every voice of the chord at the next melody note. Following the same pitch is
/// what makes this a legato rather than a truncation.
///
/// ⚠ The last note on each pitch keeps the length it had — there is nothing to
/// reach, and shortening it would be a decision nobody asked for.
#[must_use]
pub fn legato(notes: &[Note]) -> Vec<Note> {
    let mut out = notes.to_vec();
    // ⚠ By pitch, then by start: the next note on a pitch is the next element.
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by_key(|at| (out[*at].pitch, out[*at].start_tick));

    for pair in order.windows(2) {
        let (here, next) = (pair[0], pair[1]);
        if out[here].pitch != out[next].pitch {
            continue;
        }
        let reach = out[next].start_tick;
        // ⚠ Only ever LONGER. A note that already overlaps the next one was
        // written that way on purpose, and legato is not a cleanup.
        if reach > out[here].start_tick {
            out[here].length_ticks = out[here]
                .length_ticks
                .max(reach.saturating_sub(out[here].start_tick));
        }
    }
    out
}

/// ⛔ **Pulls notes towards the grid** — with strength and swing.
///
/// - `grid` is the spacing in ticks. ⚠ Zero changes nothing rather than dividing
///   by zero.
/// - `strength` is 0.0 to 1.0. ⛔ **Not a switch.** At 0.5 a note moves halfway
///   to the grid, which is how a producer tightens a take without flattening the
///   performance that made it worth keeping.
/// - `swing` is 0.0 to 1.0, and pushes every **odd** grid position later — the
///   familiar shuffle. At 1.0 the odd positions land two-thirds of the way
///   through the pair, which is a triplet feel.
///
/// ⚠ **Only the starts move.** Quantizing lengths as well turns every phrase
/// into blocks of one grid unit, which is a different feature (and a destructive
/// one).
#[must_use]
pub fn quantize(notes: &[Note], grid: u64, strength: f64, swing: f64) -> Vec<Note> {
    if grid == 0 {
        return notes.to_vec();
    }
    let strength = strength.clamp(0.0, 1.0);
    let swing = swing.clamp(0.0, 1.0);

    notes
        .iter()
        .map(|note| Note {
            start_tick: pulled(note.start_tick, grid, strength, swing),
            ..note.clone()
        })
        .collect()
}

/// Where one tick lands after a quantize.
fn pulled(tick: u64, grid: u64, strength: f64, swing: f64) -> u64 {
    let step = tick.div_euclid(grid);
    let into = tick.rem_euclid(grid);
    // ⚠ Rounds to the NEARER line, so a note a hair early snaps forward rather
    // than back a whole step.
    let line = if into * 2 >= grid { step + 1 } else { step };

    // ⛔ The swing pushes ODD lines later, by up to a third of a grid step. Even
    // lines never move — that is what makes it a swing rather than a delay.
    let mut target = line.saturating_mul(grid);
    if line % 2 == 1 {
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let push = ((grid as f64) * swing / 3.0) as u64;
        target = target.saturating_add(push);
    }

    if strength >= 1.0 {
        return target;
    }
    // ⚠ Partway there, from where the note actually was — which is what makes
    // strength a dial rather than a switch.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let moved = ((tick as f64) + (target as f64 - tick as f64) * strength).max(0.0) as u64;
    moved
}

/// ⛔ **Puts the feel back**, after the grid.
///
/// ⛔ **Seeded.** The same seed gives the same notes on every machine — see the
/// module header. `timing` is the most a note may move, in ticks; `velocity` is
/// the most it may change, 0 to 127.
///
/// ⚠ A note never moves before tick 0, and a velocity never reaches 0 — that
/// would be a note-off, which is a deletion rather than a quiet note.
#[must_use]
pub fn humanize(notes: &[Note], timing: u64, velocity: u8, seed: u64) -> Vec<Note> {
    let mut rng = Rng::new(seed);
    notes
        .iter()
        .map(|note| {
            let shift = rng.between(timing);
            let touch = rng.between(u64::from(velocity));
            #[allow(clippy::cast_possible_wrap)]
            let start = i64::try_from(note.start_tick).unwrap_or(i64::MAX) + shift;
            #[allow(clippy::cast_possible_truncation)]
            let level = i32::from(note.velocity) + touch as i32;
            Note {
                start_tick: u64::try_from(start.max(0)).unwrap_or(0),
                velocity: u8::try_from(level.clamp(1, MAX_VELOCITY)).unwrap_or(1),
                ..note.clone()
            }
        })
        .collect()
}

/// ⛔ **Moves every note to the nearest pitch in the scale.**
///
/// ⚠ **The NEAREST, and ties go up.** A note exactly between two scale degrees
/// has to go somewhere, and "up" is one rule rather than a coin toss — which
/// matters because the same phrase transposed twice must land in the same place.
///
/// ⚠ A chromatic scale contains everything, so this changes nothing — which is
/// the honest answer rather than a refusal.
#[must_use]
pub fn transpose_to_scale(notes: &[Note], scale: &Scale) -> Vec<Note> {
    notes
        .iter()
        .map(|note| Note {
            pitch: nearest_in(note.pitch, scale),
            ..note.clone()
        })
        .collect()
}

/// The nearest pitch in `scale` to `pitch`.
fn nearest_in(pitch: u8, scale: &Scale) -> u8 {
    if scale.contains(pitch) {
        return pitch;
    }
    // ⚠ Six semitones each way is enough: no scale in `ScaleKind` has a gap
    // wider than four, so a search that found nothing would be a scale with no
    // degrees at all.
    for step in 1..=6_i32 {
        let up = i32::from(pitch) + step;
        if up <= MAX_PITCH {
            if let Ok(candidate) = u8::try_from(up) {
                if scale.contains(candidate) {
                    return candidate;
                }
            }
        }
        let down = i32::from(pitch) - step;
        if down >= 0 {
            if let Ok(candidate) = u8::try_from(down) {
                if scale.contains(candidate) {
                    return candidate;
                }
            }
        }
    }
    pitch
}

/// The first start and the last end of a set of notes.
fn span_of(notes: &[Note]) -> Option<(u64, u64)> {
    let first = notes.iter().map(|note| note.start_tick).min()?;
    let last = notes
        .iter()
        .map(|note| note.start_tick.saturating_add(note.length_ticks))
        .max()?;
    Some((first, last))
}

/// `value * factor`, saturating rather than wrapping.
fn scaled(value: u64, factor: f64) -> u64 {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let out = ((value as f64) * factor).max(0.0) as u64;
    out
}

/// ⛔ **A seeded generator, so a humanize is reproducible.**
///
/// ⚠ **Written out rather than pulled in.** The product takes no dependency it
/// does not need, and what is needed here is a few dozen bits of noise per note
/// — not a cryptographic generator, and not a crate in the licence audit.
/// SplitMix64, which is the standard seeding companion to xoshiro and passes the
/// statistical tests that matter for this.
struct Rng {
    state: u64,
}

impl Rng {
    const fn new(seed: u64) -> Self {
        // ⚠ A seed of zero is a legal seed for SplitMix64 — unlike xorshift,
        // where it is a fixed point that emits zero for ever.
        Self { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `-reach ..= reach`. ⚠ Zero reach gives zero, not a panic.
    #[allow(clippy::cast_possible_wrap)]
    fn between(&mut self, reach: u64) -> i64 {
        if reach == 0 {
            return 0;
        }
        let span = reach.saturating_mul(2).saturating_add(1);
        (self.next() % span) as i64 - reach as i64
    }
}
