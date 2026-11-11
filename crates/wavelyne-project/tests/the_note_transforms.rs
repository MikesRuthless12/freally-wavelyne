//! ⛔ **The seven note transforms** — TASK-056, FR-021.
//!
//! ⛔ **Every one of these asserts on a TICK or a PITCH**, never on "it changed".
//! That is the whole reason the roadmap insists generation writes on the grid and
//! feel is applied after: a test can say *"the snare is on beat 3"* and mean it.

use wavelyne_project::project::{Scale, ScaleKind, TimeSigMark};
use wavelyne_project::source::Note;
use wavelyne_project::transform::{
    humanize, invert, legato, quantize, quantize_on, reverse, stretch, transpose_to_scale, Grid,
    MAX_STRETCH,
};
use wavelyne_project::{AuthorId, NoteId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BEAT: u64 = 960;

/// One note. ⚠ Ids are deterministic by index, so a failure names which note.
fn note(at: u64, length: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick: at,
        length_ticks: length,
        pitch,
        velocity: 64,
        release_velocity: 64,
        // ⚠ B5-2/B5-3: a fixture note plays every time, at the
        // velocity it was written at — see `ops::note`.
        chance: 100,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        channel: 0,
        expression: Default::default(),
        group: 0,
        author: AuthorId::nil(),
    }
}

/// The starts of some notes, in order.
fn starts(notes: &[Note]) -> Vec<u64> {
    notes.iter().map(|each| each.start_tick).collect()
}

/// The pitches.
fn pitches(notes: &[Note]) -> Vec<u8> {
    notes.iter().map(|each| each.pitch).collect()
}

#[test]
fn invert_folds_about_the_axis_and_leaves_the_axis_alone() {
    let notes = vec![
        note(0, BEAT, 60),
        note(BEAT, BEAT, 64),
        note(BEAT * 2, BEAT, 67),
    ];
    let flipped = invert(&notes, 60);
    assert_eq!(pitches(&flipped), vec![60, 56, 53]);
}

#[test]
fn invert_clamps_rather_than_wrapping() {
    // ⛔ A wrap moves a note by an octave, which is a different note in a way a
    // clamp is not.
    let notes = vec![note(0, BEAT, 10)];
    assert_eq!(pitches(&invert(&notes, 120)), vec![127]);
    let high = vec![note(0, BEAT, 120)];
    assert_eq!(pitches(&invert(&high, 10)), vec![0]);
}

#[test]
fn invert_leaves_the_timing_alone() {
    // ⚠ Otherwise it is a transform that does two things, and one press of undo
    // takes back a change the producer did not ask for.
    let notes = vec![note(BEAT, BEAT / 2, 72)];
    assert_eq!(starts(&invert(&notes, 60)), vec![BEAT]);
    assert_eq!(invert(&notes, 60)[0].length_ticks, BEAT / 2);
}

#[test]
fn reverse_mirrors_the_phrase_inside_its_own_span() {
    // ⛔ The notes' OWN span, not the pattern's. A phrase in the first two bars
    // of a four-bar pattern must not end up in the last two.
    let notes = vec![
        note(0, BEAT, 60),
        note(BEAT, BEAT, 62),
        note(BEAT * 2, BEAT, 64),
    ];
    let back = reverse(&notes);
    assert_eq!(starts(&back), vec![BEAT * 2, BEAT, 0]);
    assert_eq!(pitches(&back), vec![60, 62, 64], "a note keeps its pitch");
}

#[test]
fn reversing_twice_gives_back_what_it_started_with() {
    // ⚠ The property that catches an off-by-one nothing else would: a mirror
    // that is a tick out passes every single-direction assertion.
    let notes = vec![
        note(240, BEAT, 60),
        note(BEAT + 120, BEAT / 2, 62),
        note(BEAT * 3, BEAT * 2, 64),
    ];
    assert_eq!(starts(&reverse(&reverse(&notes))), starts(&notes));
}

#[test]
fn reverse_leaves_lengths_alone() {
    let notes = vec![note(0, 120, 60), note(BEAT, BEAT * 2, 62)];
    let back = reverse(&notes);
    let lengths: Vec<u64> = back.iter().map(|each| each.length_ticks).collect();
    assert_eq!(lengths, vec![120, BEAT * 2]);
}

#[test]
fn stretch_scales_the_starts_and_the_lengths_together() {
    // ⚠ Both, or a stretch is a spread — notes moving apart and keeping their
    // durations sounds like a mistake rather than a slower phrase.
    let notes = vec![note(0, BEAT, 60), note(BEAT, BEAT, 62)];
    let slower = stretch(&notes, 2.0);
    assert_eq!(starts(&slower), vec![0, BEAT * 2]);
    assert_eq!(slower[0].length_ticks, BEAT * 2);
}

#[test]
fn stretch_is_about_the_first_note_rather_than_about_tick_zero() {
    // ⛔ Otherwise stretching a phrase that starts at bar 5 walks it away from
    // where the producer put it.
    let notes = vec![note(BEAT * 4, BEAT, 60), note(BEAT * 5, BEAT, 62)];
    let slower = stretch(&notes, 2.0);
    assert_eq!(starts(&slower), vec![BEAT * 4, BEAT * 6]);
}

#[test]
fn a_squeeze_never_shortens_a_note_to_nothing() {
    // ⛔ `check` refuses a zero-length note, so the alternative to the floor is a
    // refusal the producer cannot act on.
    let notes = vec![note(0, 2, 60)];
    assert_eq!(stretch(&notes, 0.01)[0].length_ticks, 1);
}

#[test]
fn a_stretch_past_the_bound_is_clamped_rather_than_overflowing() {
    let notes = vec![note(0, BEAT, 60), note(BEAT, BEAT, 62)];
    let huge = stretch(&notes, 1e12);
    let capped = stretch(&notes, MAX_STRETCH);
    assert_eq!(starts(&huge), starts(&capped));
}

#[test]
fn legato_reaches_the_next_note_on_the_same_pitch() {
    let notes = vec![note(0, 100, 60), note(BEAT, 100, 60)];
    let joined = legato(&notes);
    let lengths: Vec<u64> = joined.iter().map(|each| each.length_ticks).collect();
    assert_eq!(lengths, vec![BEAT, 100], "the last note keeps its length");
}

#[test]
fn legato_does_not_cut_a_chord_at_the_next_melody_note() {
    // ⛔ Per PITCH, not across the phrase. A legato that ran each voice of a
    // chord to the next note *anywhere* would truncate every one of them.
    let notes = vec![
        note(0, BEAT * 4, 60),
        note(0, BEAT * 4, 64),
        note(0, BEAT * 4, 67),
        note(BEAT, 100, 72),
    ];
    let joined = legato(&notes);
    for each in joined.iter().filter(|each| each.pitch != 72) {
        assert_eq!(
            each.length_ticks,
            BEAT * 4,
            "pitch {} was cut short",
            each.pitch
        );
    }
}

#[test]
fn legato_never_shortens_a_note_that_already_overlaps() {
    // ⚠ An overlap was written on purpose, and legato is not a cleanup.
    let notes = vec![note(0, BEAT * 4, 60), note(BEAT, 100, 60)];
    assert_eq!(legato(&notes)[0].length_ticks, BEAT * 4);
}

#[test]
fn quantize_at_full_strength_puts_every_note_on_the_grid() {
    let notes = vec![note(37, BEAT, 60), note(BEAT - 40, BEAT, 62)];
    let tight = quantize(&notes, BEAT, 1.0, 0.0);
    assert_eq!(starts(&tight), vec![0, BEAT]);
}

#[test]
fn quantize_at_half_strength_moves_a_note_halfway() {
    // ⛔ Not a switch. This is how a take is tightened without flattening the
    // performance that made it worth keeping.
    let notes = vec![note(100, BEAT, 60)];
    assert_eq!(starts(&quantize(&notes, BEAT, 0.5, 0.0)), vec![50]);
}

#[test]
fn quantize_at_zero_strength_changes_nothing() {
    let notes = vec![note(137, BEAT, 60)];
    assert_eq!(starts(&quantize(&notes, BEAT, 0.0, 0.0)), vec![137]);
}

#[test]
fn quantize_leaves_the_lengths_alone() {
    // ⛔ Quantizing lengths too turns every phrase into blocks of one grid unit.
    let notes = vec![note(37, 123, 60)];
    assert_eq!(quantize(&notes, BEAT, 1.0, 0.0)[0].length_ticks, 123);
}

#[test]
fn swing_pushes_the_odd_positions_later_and_leaves_the_even_ones() {
    // ⛔ That is what makes it a swing rather than a delay: a shuffle that moved
    // everything is a phrase that arrives late.
    let notes = vec![
        note(0, BEAT, 60),
        note(BEAT, BEAT, 62),
        note(BEAT * 2, BEAT, 64),
        note(BEAT * 3, BEAT, 65),
    ];
    let swung = quantize(&notes, BEAT, 1.0, 1.0);
    assert_eq!(swung[0].start_tick, 0);
    assert_eq!(swung[2].start_tick, BEAT * 2);
    assert!(swung[1].start_tick > BEAT, "the second should be pushed");
    assert!(swung[3].start_tick > BEAT * 3);
    assert_eq!(swung[1].start_tick - BEAT, swung[3].start_tick - BEAT * 3);
}

/// A metre mark.
fn metre(tick: u64, numerator: u8, denominator: u8) -> TimeSigMark {
    TimeSigMark {
        tick,
        numerator,
        denominator,
    }
}

/// Where one note lands, quantized at full strength onto the grid the roll draws.
fn on_the_drawn_grid(at: u64, step: u64, offset: i64, metres: &[TimeSigMark], swing: f64) -> u64 {
    let grid = Grid::new(step, offset, 960, metres);
    quantize_on(&[note(at, BEAT, 60)], &grid, 1.0, swing)[0].start_tick
}

/// ⛔⛔ **R2-12 (488.2): A QUANTIZE LANDS ON THE LINES THE ROLL DRAWS.** ▶ The roll draws the
/// SONG's grid — its bars from the time signature map, the snap's steps counted from each bar's
/// start, the source's tick 0 at the clip's place on the song (`pianoroll/grid.ts`) — and the
/// quantize counted multiples of the step from the source's own tick 0: in a clip placed off the
/// step, under the bar snap, across a metre change or with triplets in an odd bar, every note
/// landed between the lines.
#[test]
fn a_quantize_lands_on_the_lines_the_roll_draws() {
    let four = [metre(0, 4, 4)];
    // A clip placed 100 ticks into the song: the beat lines are at source 860, 1820, ...
    assert_eq!(on_the_drawn_grid(870, BEAT, 100, &four, 0.0), 860);
    // The bar snap (no step) in 3/4, a clip on beat 2: the bar line is at source 1920.
    let three = [metre(0, 3, 4)];
    assert_eq!(on_the_drawn_grid(1950, 0, 960, &three, 0.0), 1920);
    // A bar of 7/8, then 4/4: the second bar's beats run from 3360.
    let changed = [metre(0, 7, 8), metre(3360, 4, 4)];
    assert_eq!(on_the_drawn_grid(4300, BEAT, 0, &changed, 0.0), 4320);
    // Eighth triplets in 7/8: counted from each bar's start, so the second bar's first is 3680.
    let seven = [metre(0, 7, 8)];
    assert_eq!(on_the_drawn_grid(3670, 320, 0, &seven, 0.0), 3680);
    // ⛔ And the swing pushes the bar's odd steps, as the roll counts them.
    assert_eq!(on_the_drawn_grid(480, BEAT, 480, &four, 1.0), 800);
    assert_eq!(on_the_drawn_grid(1440, BEAT, 480, &four, 1.0), 1440);
    // ⚠ Before the song's start (a window opened earlier than the clip), the first metre's
    // bars reach back; and a note never lands before the source's own start.
    assert_eq!(on_the_drawn_grid(100, BEAT, -960, &four, 0.0), 0);
    assert_eq!(on_the_drawn_grid(10, BEAT, 100, &four, 0.0), 0);
    // ⚠ A song with no map is 4/4 from its start; with no offset, the old answer.
    assert_eq!(on_the_drawn_grid(BEAT - 40, BEAT, 0, &[], 0.0), BEAT);
}

#[test]
fn a_quantize_with_no_grid_changes_nothing_rather_than_dividing_by_zero() {
    let notes = vec![note(137, BEAT, 60)];
    assert_eq!(starts(&quantize(&notes, 0, 1.0, 0.0)), vec![137]);
}

#[test]
fn humanize_with_the_same_seed_gives_the_same_notes() {
    // ⛔ Two peers running one gesture must get one piece of music, and every
    // test about this would otherwise be a coin toss.
    let notes = vec![note(BEAT, BEAT, 60), note(BEAT * 2, BEAT, 62)];
    assert_eq!(
        starts(&humanize(&notes, 30, 20, 7)),
        starts(&humanize(&notes, 30, 20, 7))
    );
}

#[test]
fn humanize_with_a_different_seed_gives_different_notes() {
    // ⚠ The control. Without it, a humanize that did nothing at all would pass
    // the test above.
    let notes: Vec<Note> = (0..16).map(|at| note(at * BEAT, BEAT, 60)).collect();
    assert_ne!(
        starts(&humanize(&notes, 30, 20, 1)),
        starts(&humanize(&notes, 30, 20, 2))
    );
}

#[test]
fn humanize_stays_inside_the_reach_it_was_given() {
    let notes: Vec<Note> = (0..64).map(|at| note((at + 1) * BEAT, BEAT, 60)).collect();
    for (before, after) in notes.iter().zip(humanize(&notes, 30, 20, 99)) {
        let moved = after.start_tick.abs_diff(before.start_tick);
        assert!(
            moved <= 30,
            "a note moved {moved} ticks, past the 30 asked for"
        );
        assert!(after.velocity.abs_diff(before.velocity) <= 20);
    }
}

#[test]
fn humanize_never_moves_a_note_before_the_start_or_silences_it() {
    // ⛔ A velocity of zero is a note-off — a deletion rather than a quiet note.
    let notes: Vec<Note> = (0..64).map(|_| note(0, BEAT, 60)).collect();
    let quiet: Vec<Note> = notes
        .iter()
        .map(|each| Note {
            velocity: 2,
            ..each.clone()
        })
        .collect();
    for each in humanize(&quiet, 500, 120, 5) {
        assert!(each.velocity >= 1, "a note was silenced");
    }
    // ⚠ `start_tick` is unsigned, so "before zero" is only observable as a wrap.
    // Every note started at 0 and none may have wrapped to a huge number.
    for each in humanize(&notes, 500, 0, 5) {
        assert!(each.start_tick < BEAT, "a note wrapped past the start");
    }
}

#[test]
fn humanize_with_no_reach_changes_nothing() {
    let notes = vec![note(BEAT, BEAT, 60)];
    let same = humanize(&notes, 0, 0, 12345);
    assert_eq!(starts(&same), vec![BEAT]);
    assert_eq!(same[0].velocity, 64);
}

#[test]
fn to_scale_moves_a_note_out_of_key_to_the_nearest_degree() {
    // In C major, C#(61) and F#(66) are both a semitone from a degree on EITHER
    // side — C/D and F/G. ⛔ **Ties go UP**, and that is a rule rather than a
    // preference: the same phrase transposed twice has to land in the same
    // place, and a coin toss would put it somewhere new each time.
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    let notes = vec![note(0, BEAT, 61), note(BEAT, BEAT, 66)];
    assert_eq!(pitches(&transpose_to_scale(&notes, &scale)), vec![62, 67]);

    // ⛔ And running it again changes nothing — the property the tie rule buys.
    let twice = transpose_to_scale(&transpose_to_scale(&notes, &scale), &scale);
    assert_eq!(pitches(&twice), vec![62, 67]);
}

#[test]
fn to_scale_leaves_a_note_already_in_key_exactly_where_it_is() {
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    let notes = vec![note(0, BEAT, 60), note(BEAT, BEAT, 67)];
    assert_eq!(pitches(&transpose_to_scale(&notes, &scale)), vec![60, 67]);
}

#[test]
fn a_chromatic_scale_changes_nothing_rather_than_refusing() {
    // ⚠ Chromatic contains everything, so the honest answer is "no change".
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Chromatic,
    };
    let notes: Vec<Note> = (55..=70).map(|pitch| note(0, BEAT, pitch)).collect();
    assert_eq!(
        pitches(&transpose_to_scale(&notes, &scale)),
        pitches(&notes)
    );
}

#[test]
fn to_scale_leaves_the_timing_alone() {
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    let notes = vec![note(137, 411, 61)];
    let moved = transpose_to_scale(&notes, &scale);
    assert_eq!(moved[0].start_tick, 137);
    assert_eq!(moved[0].length_ticks, 411);
}

#[test]
fn every_transform_over_nothing_answers_with_nothing_rather_than_panicking() {
    // ⚠ The seam refuses an empty transform, but these are public functions and
    // a caller that got there must not take the process with it.
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    let none: Vec<Note> = Vec::new();
    assert!(invert(&none, 60).is_empty());
    assert!(reverse(&none).is_empty());
    assert!(stretch(&none, 2.0).is_empty());
    assert!(legato(&none).is_empty());
    assert!(quantize(&none, BEAT, 1.0, 0.0).is_empty());
    assert!(humanize(&none, 10, 10, 1).is_empty());
    assert!(transpose_to_scale(&none, &scale).is_empty());
}

#[test]
fn no_transform_changes_a_note_s_identity() {
    // ⛔ A note that was selected before a transform is still selected after it.
    // A transform that rewrote ids would silently clear the selection, and the
    // second of two transforms would apply to nothing.
    let notes = vec![note(37, BEAT, 61), note(BEAT + 11, BEAT, 66)];
    let ids: Vec<NoteId> = notes.iter().map(|each| each.id).collect();
    let scale = Scale {
        root: 0,
        kind: ScaleKind::Major,
    };
    for made in [
        invert(&notes, 60),
        reverse(&notes),
        stretch(&notes, 1.5),
        legato(&notes),
        quantize(&notes, BEAT, 1.0, 0.3),
        humanize(&notes, 10, 10, 3),
        transpose_to_scale(&notes, &scale),
    ] {
        assert_eq!(
            made.iter().map(|each| each.id).collect::<Vec<NoteId>>(),
            ids
        );
    }
}
