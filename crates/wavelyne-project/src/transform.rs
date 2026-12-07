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

use crate::project::{Scale, TimeSigMark};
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

/// ⛔⛔ **THE GRID THE PIANO ROLL DRAWS, AS A TRANSFORM READS IT** — R2-12 (488.2).
///
/// ▶ The roll draws the SONG's grid (`src/components/editors/pianoroll/grid.ts`, `spansOf` and
/// `stepCell`): bars from the time signature map — the first mark's metre from the song's
/// start, and back before it; a mark that falls mid-bar taking over at the NEXT bar line, as the
/// ruler counts (`barsBetween`) — the snap's steps counted from each bar's start, the last cut
/// short at the next bar line, and the source's tick 0 at `offset` on the song (the clip's start
/// less its window's; 0 for a rack part). ⚠ [`quantize`] counts multiples of one step from the
/// source's own tick 0, which is this grid only for a source placed on a multiple of the step
/// in a song whose every bar is one: in a clip placed off the step, under the bar snap, across a
/// metre change or with triplets in an odd bar, it landed every note between the lines.
#[derive(Clone, Copy, Debug)]
pub struct Grid<'a> {
    /// The snap's step, in ticks, counted from each bar's start; 0 for the bars alone.
    step: u64,
    /// The song tick the source's tick 0 sits at.
    offset: i64,
    /// The project's ticks per quarter note.
    ppq: u32,
    /// The song's time signature map.
    metres: &'a [TimeSigMark],
}

impl<'a> Grid<'a> {
    /// The grid of a source whose tick 0 sits at song tick `offset`.
    #[must_use]
    pub const fn new(step: u64, offset: i64, ppq: u32, metres: &'a [TimeSigMark]) -> Self {
        Self {
            step,
            offset,
            ppq,
            metres,
        }
    }

    /// ⚠ Each metre's run of whole bars, in song ticks — `(begins, ends, bar)`, the last
    /// reaching on for ever — walked ONCE per transform, as the roll's `spansOf` walks it. A
    /// run of no bars (a mark on the very line the run before began) is left out, as the
    /// roll's `spanAt` passes over it.
    fn spans(&self) -> Vec<(i128, i128, i128)> {
        const FOUR_FOUR: [TimeSigMark; 1] = [TimeSigMark {
            tick: 0,
            numerator: 4,
            denominator: 4,
        }];
        let marks: &[TimeSigMark] = if self.metres.is_empty() {
            &FOUR_FOUR
        } else {
            self.metres
        };
        let mut spans = Vec::with_capacity(marks.len());
        let mut begins: i128 = 0;
        for (at, mark) in marks.iter().enumerate() {
            let bar = i128::from(crate::timeline::ticks_per_bar(*mark, self.ppq)).max(1);
            let ends = marks.get(at + 1).map_or(i128::MAX, |next| {
                // ⚠ The bar in progress at the mark finishes first: the next whole bar line.
                let into = (i128::from(next.tick) - begins).max(0);
                begins + (into / bar + i128::from(into % bar != 0)) * bar
            });
            if ends > begins {
                spans.push((begins, ends, bar));
            }
            begins = ends;
        }
        spans
    }

    /// ⛔ **The line `tick` (a source tick) is pulled to**, in song ticks — the nearer edge of
    /// the cell it is in (a tie goes later, as [`quantize`]'s does) — and whether it is an ODD
    /// step of its bar, which a swing pushes. ⚠ The next bar's line is its step 0: even.
    fn nearest(&self, spans: &[(i128, i128, i128)], tick: u64) -> (i128, bool) {
        let song = i128::from(tick) + i128::from(self.offset);
        let at = spans
            .partition_point(|(_, ends, _)| *ends <= song)
            .min(spans.len().saturating_sub(1));
        let Some(&(begins, _, bar)) = spans.get(at) else {
            return (song, false);
        };
        let from = begins + (song - begins).div_euclid(bar) * bar;
        let to = from + bar;
        let step = if self.step == 0 {
            bar
        } else {
            i128::from(self.step).min(bar)
        };
        let index = (song - from) / step;
        let before = from + index * step;
        let after = (before + step).min(to);
        if song - before >= after - song {
            (after, after < to && (index + 1) % 2 == 1)
        } else {
            (before, index % 2 == 1)
        }
    }
}

/// ⛔⛔ **[`quantize`] ONTO THE LINES THE ROLL DRAWS** — R2-12 (488.2): the same strength and
/// swing (see [`quantize`]), the lines [`Grid`]'s. ⚠ A note never lands before the source's own
/// start; a strength or a swing that is not a number moves nothing.
#[must_use]
pub fn quantize_on(notes: &[Note], grid: &Grid<'_>, strength: f64, swing: f64) -> Vec<Note> {
    let strength = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let swing = if swing.is_finite() {
        swing.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let spans = grid.spans();
    let offset = i128::from(grid.offset);
    notes
        .iter()
        .map(|note| {
            let (line, odd) = grid.nearest(&spans, note.start_tick);
            let step = if grid.step == 0 {
                0
            } else {
                i128::from(grid.step)
            };
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let push = if odd {
                (step as f64 * swing / 3.0) as i128
            } else {
                0
            };
            let target = line + push - offset;
            let here = i128::from(note.start_tick);
            // ⚠ Partway there from where the note was, as `pulled` reckons it.
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let moved = if strength >= 1.0 {
                target
            } else {
                ((here as f64) + ((target - here) as f64) * strength).max(0.0) as i128
            };
            Note {
                start_tick: u64::try_from(moved.max(0)).unwrap_or(u64::MAX),
                ..note.clone()
            }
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
            pitch: nearest_in_scale(note.pitch, scale),
            ..note.clone()
        })
        .collect()
}

/// ⛔ **The nearest pitch in `scale` to `pitch`** — the one rounding rule.
///
/// ⚠ **Public since B5-9**, because scale lock has to round a drawn or played
/// note exactly as `ToScale` rounds a transformed one. ▶ A second
/// implementation would put a note a producer drew and the same note after
/// *Move to scale* on different degrees, which reads as the transform being
/// broken.
#[must_use]
pub fn nearest_in_scale(pitch: u8, scale: &Scale) -> u8 {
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

/// ⛔ **The most notes one tool may make from one note.**
///
/// ⚠ **A bound, because three of these MULTIPLY.** ▶ *Chop* at a one-tick piece
/// size over a four-bar note is 3 840 notes from one, and *chord* over a marquee
/// of four hundred is four hundred chords. A producer who mistypes a setting
/// should get a pattern they can still read, not one they have to undo and a
/// window that stopped answering while it drew it.
pub const MAX_MADE_PER_NOTE: usize = 64;

/// ⛔⛔ **A CHORD BECOMES A LINE** — B5-4, *arpeggiate*.
///
/// ▶ FL has this as a piano-roll tool; here it was only ever a *device*, which
/// is a different thing: a device arpeggiates what passes through it and leaves
/// the written notes alone, so a producer cannot then edit the result.
///
/// ⛔ **Notes are grouped by the tick they START on, and each group is spread.**
/// ▶ That is what makes it an arpeggio rather than a delay: two chords a bar
/// apart each roll out from their own beat, and a melody line — one note per
/// tick — is left exactly as it was, because a group of one has nothing to
/// spread.
///
/// ⚠ **Low to high**, and each note takes the step as its length, so the line is
/// legato rather than a row of clicks. ⛔ Identity is kept: these are the same
/// notes moved, so velocities, chances and deviations survive.
#[must_use]
pub fn arpeggiate(notes: &[Note], step_ticks: u64) -> Vec<Note> {
    let step = step_ticks.max(1);
    let mut out = notes.to_vec();
    // ⚠ By start, then by pitch: the next note of a chord is the next element,
    // and low comes first.
    out.sort_by_key(|note| (note.start_tick, note.pitch, note.id));

    let mut at = 0;
    while at < out.len() {
        let start = out[at].start_tick;
        let mut end = at;
        while end < out.len() && out[end].start_tick == start {
            end += 1;
        }
        // ⚠ A group of one is a melody note, not a chord — left alone.
        if end - at > 1 {
            for (index, note) in out[at..end].iter_mut().enumerate() {
                let offset = step.saturating_mul(index as u64);
                note.start_tick = start.saturating_add(offset);
                note.length_ticks = step;
            }
        }
        at = end;
    }
    out
}

/// ⛔ **A CHORD ROLLED, KEEPING ITS SHAPE** — B5-4, *strum*.
///
/// ⚠ **Not [`arpeggiate`] with a small step**, and the difference is the whole
/// point: a strum moves each note's START and leaves its END where it was, so
/// the chord still lands together and only its attack is spread. ▶ An arpeggio
/// with a small step would give every note the same short length and turn a held
/// chord into a row of ticks.
///
/// ⛔ **A negative spread strums DOWNWARDS**, high note first — the other half
/// of the gesture on a real instrument, which would otherwise need a second
/// tool.
#[must_use]
pub fn strum(notes: &[Note], spread_ticks: i64) -> Vec<Note> {
    let mut out = notes.to_vec();
    out.sort_by_key(|note| (note.start_tick, note.pitch, note.id));
    let down = spread_ticks < 0;
    let spread = spread_ticks.unsigned_abs();

    let mut at = 0;
    while at < out.len() {
        let start = out[at].start_tick;
        let mut end = at;
        while end < out.len() && out[end].start_tick == start {
            end += 1;
        }
        let size = end - at;
        if size > 1 {
            for (index, note) in out[at..end].iter_mut().enumerate() {
                let place = if down { size - 1 - index } else { index };
                let offset = spread.saturating_mul(place as u64);
                let was_end = note.end_tick();
                note.start_tick = start.saturating_add(offset);
                // ⛔ **The end stays put**, which is what makes this a strum.
                // ⚠ Floored at one tick: a note whose start was pushed past its
                // own end would otherwise be refused by `check`.
                note.length_ticks = was_end.saturating_sub(note.start_tick).max(1);
            }
        }
        at = end;
    }
    out
}

/// ⛔ **A GRACE NOTE BEFORE EACH ONE** — B5-4, *flam*.
///
/// ⚠ **It ADDS notes**, which is why these tools needed `ops::replace_notes`.
///
/// ⛔ **The grace note is quieter and shorter**, and never before tick zero. ▶ A
/// flam at the same velocity is a doubled note, which is the one thing it must
/// not sound like.
#[must_use]
pub fn flam(notes: &[Note], before_ticks: u64, author: crate::AuthorId) -> Vec<Note> {
    let before = before_ticks.max(1);
    let mut out = notes.to_vec();
    for note in notes {
        // ⚠ **Dropped rather than clamped to zero.** A grace note piled onto
        // tick zero would land ON its principal, which is a doubled note.
        let Some(start) = note.start_tick.checked_sub(before) else {
            continue;
        };
        #[allow(clippy::cast_possible_truncation)]
        let velocity = (u32::from(note.velocity) * 2 / 3).clamp(1, 127) as u8;
        out.push(Note {
            id: crate::NoteId::new(),
            start_tick: start,
            length_ticks: before,
            velocity,
            author,
            ..note.clone()
        });
    }
    out
}

/// ⛔ **ONE NOTE BECOMES SEVERAL** — B5-4, *chop*.
///
/// ⚠ **Every piece is a real note**, so a producer can then delete, move or
/// quantize any of them — the difference between a tool and a device.
///
/// ⛔ Bounded by [`MAX_MADE_PER_NOTE`]: a one-tick piece size over a four-bar
/// note is 3 840 notes from one gesture.
#[must_use]
pub fn chop(notes: &[Note], piece_ticks: u64, author: crate::AuthorId) -> Vec<Note> {
    let piece = piece_ticks.max(1);
    let mut out = Vec::new();
    for note in notes {
        // ⚠ A note shorter than one piece is already one piece — left exactly
        // as it is rather than shortened to the piece size.
        if note.length_ticks <= piece {
            out.push(note.clone());
            continue;
        }
        // ⚠ Counted in `u64` and capped there, so there is no fallible
        // conversion whose fallback the cap would immediately overwrite.
        // ⚠ Counted in `u64` and capped there, so there is no fallible
        // conversion whose fallback the cap would immediately overwrite.
        let pieces = note
            .length_ticks
            .div_ceil(piece)
            .min(MAX_MADE_PER_NOTE as u64);
        for index in 0..pieces {
            let offset = piece.saturating_mul(index);
            let start = note.start_tick.saturating_add(offset);
            let rest = note.end_tick().saturating_sub(start);
            // ⛔⛔ **THE LAST PIECE ABSORBS EVERYTHING LEFT, AND THAT IS NOT A
            // ROUNDING DETAIL — IT IS THE DIFFERENCE BETWEEN A CHOP AND A
            // DELETION.**
            //
            // ▶ The first draft wrote `.min(piece)` on every piece including
            // the last. Whenever `MAX_MADE_PER_NOTE` capped the count, the loop
            // stopped at piece 64 and **the rest of the note was simply not
            // emitted** — and because piece 0 carries the original `note.id`
            // with a short length, the material was gone rather than merely
            // unchopped. ⚠ A one-bar note chopped at a 10-tick piece lost
            // everything past tick 640, silently. At `piece = 1` over four bars
            // it lost 98% of the note.
            //
            // ⚠ So the final piece runs to the note's true end. A producer who
            // asked for pieces finer than the cap allows gets 63 of them and one
            // long tail — which is visible, editable and honest — rather than a
            // note with most of itself missing.
            let last = index + 1 == pieces;
            let length = if last {
                rest.max(1)
            } else {
                rest.min(piece).max(1)
            };
            out.push(Note {
                // ⛔ **The FIRST piece keeps the note's identity.** ▶ A chop that
                // minted a new id for every piece would leave the producer's
                // original note absent from the pattern, so anything that
                // referred to it — a peer's edit, an undo — would have nothing
                // to put back.
                id: if index == 0 {
                    note.id
                } else {
                    crate::NoteId::new()
                },
                start_tick: start,
                length_ticks: length,
                author: if index == 0 { note.author } else { author },
                ..note.clone()
            });
        }
    }
    out
}

/// ⛔⛔ **EVERY NOTE BECOMES A CHORD** — B5-5.
///
/// ▶ Absent from this product until Phase 13. ⚠ `intervals` is semitones above
/// the note, so `[0, 4, 7]` is a major triad and `[0]` changes nothing.
///
/// ⛔ **A pitch that lands off the keyboard is DROPPED, never wrapped** — the
/// same rule `playback` and the ghosts follow, and for the same reason.
///
/// ⚠ **The root keeps its identity**, so the note a producer clicked is still
/// theirs, with its velocity, its chance and its deviation.
#[must_use]
pub fn chord(notes: &[Note], intervals: &[i8], author: crate::AuthorId) -> Vec<Note> {
    let mut out = Vec::new();
    for note in notes {
        let mut first = true;
        for interval in intervals.iter().take(MAX_MADE_PER_NOTE) {
            // ⚠ **Compared as an `i32` against the file's own `MAX_PITCH`**,
            // rather than converting first and testing a second copy of 127.
            let sounding = i32::from(note.pitch).saturating_add(i32::from(*interval));
            if !(0..=MAX_PITCH).contains(&sounding) {
                continue;
            }
            let Ok(pitch) = u8::try_from(sounding) else {
                continue;
            };
            out.push(Note {
                id: if first { note.id } else { crate::NoteId::new() },
                pitch,
                author: if first { note.author } else { author },
                ..note.clone()
            });
            first = false;
        }
        // ⚠ Every interval landed off the keyboard — the note is kept rather
        // than silently deleted.
        if first {
            out.push(note.clone());
        }
    }
    out
}

/// ⛔⛔ **CONSECUTIVE NOTES ON ONE PITCH BECOME ONE** — B5-6.
///
/// ▶ *split* has existed since Phase 5; *glue* had **zero** hits until now.
///
/// ⛔ **Per PITCH, and only where they actually MEET.** ▶ Gluing across a gap
/// would invent a note the producer never played, and gluing across pitches
/// would be a truncation. ⚠ The same argument [`legato`] makes, which is why
/// the two walk the same ordering.
///
/// ⚠ **The first note of a run keeps its identity** and grows to the last one's
/// end; the rest are absent from the answer, which is how `ops::replace_notes`
/// learns to remove them.
#[must_use]
pub fn glue(notes: &[Note], gap_ticks: u64) -> Vec<Note> {
    let mut ordered = notes.to_vec();
    ordered.sort_by_key(|note| (note.pitch, note.start_tick, note.id));

    let mut out: Vec<Note> = Vec::new();
    for note in ordered {
        match out.last_mut() {
            // ⚠ **`<=` on the gap**, so notes that merely touch are glued —
            // which is what a producer means by two notes being next to each
            // other. A strict `<` would leave a seam nobody can see.
            Some(last)
                if last.pitch == note.pitch
                    && note.start_tick <= last.end_tick().saturating_add(gap_ticks) =>
            {
                let reach = note.end_tick();
                if reach > last.end_tick() {
                    last.length_ticks = reach.saturating_sub(last.start_tick);
                }
            }
            _ => out.push(note),
        }
    }
    out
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
