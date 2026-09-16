//! ⛔⛔ **PER-NOTE CHANCE AND PER-NOTE VELOCITY DEVIATION** — B5-2 and B5-3.
//!
//! ▶ Owner, 2026-09-16: *"ensure that it has any and all other features that
//! Ableton/FL Studio has for their piano rolls across my DAW"*. Ableton has had
//! both since 11; FL has neither.
//!
//! # ⛔⛔ THE PROPERTY THIS FILE EXISTS FOR IS DETERMINISM, AND IT IS A
//! # CORRECTNESS REQUIREMENT RATHER THAN A PREFERENCE
//!
//! ⚠ The obvious implementation — roll a global RNG at the note-on — is broken
//! three ways, and the first one puts a stuck note on the audio thread:
//!
//! 1. ⛔⛔ **A note's ON and its OFF are scheduled in DIFFERENT PASSES.**
//!    `playback` pushes each event only when its own subtick falls inside the
//!    look-ahead window, so a note longer than one window is asked twice
//!    whether it plays. A coin tossed twice gives *note-on, no note-off* one
//!    time in four — a note that sounds for ever until the program is
//!    restarted. ▶ `plays_at` is a pure function of `(note, subtick)`, so the
//!    two passes cannot disagree.
//! 2. ⛔ **Two peers in a room must hear the same take.** Chance is part of the
//!    music, not of the machine.
//! 3. ⛔ **A bounce must be reproducible.** Exporting twice and getting two
//!    different files is a bug report nobody can act on.
//!
//! ⚠ **And it must still VARY**, or the feature is a mute switch. The
//! coordinate is the position on the TIMELINE, so the thirty-second repeat of a
//! loop asks a different question from the first.

use wavelyne_project::source::{Note, FULL_CHANCE};
use wavelyne_project::{ops, AuthorId};

// ⚠ Workspace dependencies this test binary does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// A note with a chance and a deviation, and nothing else unusual.
fn note(chance: u8, deviation: u8) -> Note {
    let mut note = ops::note(AuthorId::nil(), 0, 480, 60, 64);
    note.chance = chance;
    note.velocity_deviation = deviation;
    note
}

#[test]
fn a_note_written_before_this_feature_existed_plays_every_time() {
    // ⛔⛔ **THE MIGRATION, AND IT IS THE MOST EXPENSIVE THING HERE TO GET
    // WRONG.** ▶ A bare `serde(default)` on a `u8` is ZERO, and zero chance
    // means *never plays*. Every note in every `.wavelyne` saved before today
    // would have opened silent — a project that loads, draws correctly and
    // makes no sound. ⚠ `ops::note` is the builder every other path funnels
    // through, so this asserts the default that a file's `serde(default =
    // "always")` also produces.
    let plain = ops::note(AuthorId::nil(), 0, 480, 60, 100);
    assert_eq!(plain.chance, FULL_CHANCE);
    assert_eq!(plain.velocity_deviation, 0);
    for subtick in [0_u64, 1, 999, 1_000_000, u64::MAX] {
        assert!(
            plain.plays_at(subtick, 0),
            "a plain note fell silent at {subtick}"
        );
    }
}

#[test]
fn a_file_written_before_this_feature_opens_with_its_notes_certain() {
    // ⛔⛔ **THE SAME PROPERTY, THROUGH THE DOOR IT ACTUALLY ARRIVES BY.** ▶ The
    // test above asserts the BUILDER's default; this one asserts serde's, which
    // is the one an old `.wavelyne` goes through. They are different code
    // paths, and only this one would have caught a `#[serde(default)]` that
    // somebody "tidied up" later.
    let json = serde_json::json!({
        "id": "00000000-0000-4000-8000-000000000001",
        "startTick": 0,
        "lengthTicks": 480,
        "pitch": 60,
        "velocity": 100,
        "releaseVelocity": 64,
        "channel": 0,
        "author": "00000000-0000-0000-0000-000000000000",
    });
    let note: Note = serde_json::from_value(json).expect("an older note still opens");
    assert_eq!(
        note.chance, FULL_CHANCE,
        "a note from an older file opened silent",
    );
    assert_eq!(note.velocity_deviation, 0);
    assert!(note.plays_at(0, 0));
}

#[test]
fn a_certain_note_never_asks_the_dice() {
    // ⚠ The positive control for the whole mechanism: chance 100 is *always*,
    // at every position, for ever.
    let certain = note(FULL_CHANCE, 0);
    assert!((0_u64..5_000).all(|beat| certain.plays_at(beat * 960, 0)));
}

#[test]
fn a_note_with_no_chance_at_all_never_plays() {
    // ⛔ **Zero means never, and `< chance` over 0..99 is what makes that
    // exact.** ⚠ A `<=` would let chance 0 play one time in a hundred — the
    // kind of off-by-one nobody reports and everybody notices.
    let never = note(0, 0);
    assert!((0_u64..5_000).all(|beat| !never.plays_at(beat * 960, 0)));
}

#[test]
fn the_same_note_at_the_same_position_always_answers_the_same() {
    // ⛔⛔ **THE STUCK-NOTE GATE.** ▶ The on and the off are decided in two
    // separate scheduling passes, from the same coordinate. If this is ever
    // false, a note sounds for ever.
    let sometimes = note(50, 0);
    for subtick in [0_u64, 1, 960, 123_456, 9_999_999_999] {
        let first = sometimes.plays_at(subtick, 0);
        for _ in 0..64 {
            assert_eq!(
                sometimes.plays_at(subtick, 0),
                first,
                "the same note at subtick {subtick} answered two ways — that is a stuck note",
            );
        }
    }
}

#[test]
fn the_same_note_at_a_different_position_may_answer_differently() {
    // ⛔ **The other half, and without it the test above passes on a function
    // that always says yes.** ▶ A chance that never varied would be a mute
    // switch with a percentage on it.
    let sometimes = note(50, 0);
    let played: Vec<bool> = (0_u64..200)
        .map(|beat| sometimes.plays_at(beat * 960, 0))
        .collect();
    assert!(played.iter().any(|it| *it), "it never played");
    assert!(played.iter().any(|it| !*it), "it always played");
}

#[test]
fn a_chance_is_roughly_the_percentage_it_says_it_is() {
    // ⚠ **A wide band on purpose.** This is not a test of the hash's
    // statistical quality — it is a test that the number a producer typed
    // means what it says, which would catch a reversed comparison, a `% 127`
    // where `% 100` was meant, or a salt that collapsed the distribution.
    for asked in [10_u8, 25, 50, 75, 90] {
        let sometimes = note(asked, 0);
        let played = (0_u64..4_000)
            .filter(|beat| sometimes.plays_at(*beat * 240, 0))
            .count();
        #[allow(clippy::cast_precision_loss)]
        let rate = played as f64 / 4_000.0;
        let wanted = f64::from(asked) / 100.0;
        assert!(
            (rate - wanted).abs() < 0.05,
            "a chance of {asked} played {rate:.3} of the time",
        );
    }
}

#[test]
fn two_notes_of_one_chord_do_not_agree_by_accident() {
    // ⛔ **The collision this could plausibly have.** ▶ Every note of a chord
    // shares a start tick, so the coordinate differs only by the note id — and
    // an implementation that mixed in too few of the id's bits would make a
    // whole chord play or fall silent together, which is not the feature.
    let subtick = 960 * 4;
    let notes: Vec<Note> = (0..64).map(|_| note(50, 0)).collect();
    let played = notes
        .iter()
        .filter(|each| each.plays_at(subtick, 0))
        .count();
    assert!(
        (8..56).contains(&played),
        "{played} of 64 notes at one tick agreed — the id is barely reaching the roll",
    );
}

#[test]
fn a_note_with_no_deviation_is_struck_exactly_as_it_was_written() {
    // ⚠ The negative control for B5-3: zero wanders nowhere.
    let steady = note(FULL_CHANCE, 0);
    assert!((0_u64..2_000).all(|beat| steady.struck_at(beat * 240, 0) == 64));
}

#[test]
fn a_deviation_wanders_both_ways_around_the_written_velocity() {
    // ⛔ **Symmetric, which is what "deviation" means.** ▶ An implementation
    // that only ever added would make every phrase get louder the moment a
    // producer touched the lane, and one that only subtracted would make it
    // quieter — both are one-line mistakes and both are audible.
    let wandering = note(FULL_CHANCE, 20);
    let struck: Vec<u8> = (0_u64..2_000)
        .map(|beat| wandering.struck_at(beat * 240, 0))
        .collect();
    assert!(struck.iter().any(|it| *it > 64), "it never got louder");
    assert!(struck.iter().any(|it| *it < 64), "it never got quieter");
    assert!(
        struck.iter().all(|it| (44..=84).contains(it)),
        "it wandered outside the window it was given",
    );
}

#[test]
fn a_deviation_never_reaches_zero_however_wide_it_is() {
    // ⛔ **Zero velocity is a note-OFF**, so a deviation that reached it would
    // be a deletion dressed as a quiet note — the same clamp
    // `transform::humanize` makes, for the same reason.
    let quiet = {
        let mut note = note(FULL_CHANCE, 127);
        note.velocity = 1;
        note
    };
    assert!((0_u64..4_000).all(|beat| quiet.struck_at(beat * 240, 0) >= 1));

    let loud = {
        let mut note = note(FULL_CHANCE, 127);
        note.velocity = 127;
        note
    };
    assert!((0_u64..4_000).all(|beat| loud.struck_at(beat * 240, 0) <= 127));
}

#[test]
fn the_same_note_is_struck_the_same_way_twice_at_one_position() {
    // ⛔ Reproducible for the same three reasons chance is: a bounce, a room,
    // and the two scheduling passes.
    let wandering = note(FULL_CHANCE, 30);
    for subtick in [0_u64, 960, 88_888] {
        let first = wandering.struck_at(subtick, 0);
        assert!((0..32).all(|_| wandering.struck_at(subtick, 0) == first));
    }
}

#[test]
fn neither_question_reads_the_other_ones_field() {
    // ⛔⛔ **THE REAL, CHECKABLE INDEPENDENCE — AND A CORRECTION.**
    //
    // ⚠ **This test used to claim it caught a SHARED SALT, and it did not.**
    // ▶ Run against a build where `struck_at` used `CHANCE_SALT`, it stayed
    // green: the two answers are taken modulo different numbers (100 and
    // `2 * deviation + 1`), which decorrelates them whatever roll they came
    // from. A gate whose sabotage passes is a gate matching its own text, so it
    // was replaced rather than kept as decoration. ⛔ The two salts stay —
    // they are correct by construction and cost nothing — but they are
    // **not behaviourally observable**, and nothing here pretends otherwise.
    //
    // ▶ What IS observable, and what a one-line slip would actually cause, is
    // one question reading the other's FIELD: `plays_at` looking at
    // `velocity_deviation`, or `struck_at` looking at `chance`. Both would be
    // invisible in ordinary use and audible in a specific one.
    let subticks = [0_u64, 240, 960, 45_678, 7_777_777];

    // ⚠ Changing the deviation must not change WHETHER a note plays.
    let mut sometimes = note(50, 0);
    let without: Vec<bool> = subticks
        .iter()
        .map(|at| sometimes.plays_at(*at, 0))
        .collect();
    sometimes.velocity_deviation = 64;
    let with: Vec<bool> = subticks
        .iter()
        .map(|at| sometimes.plays_at(*at, 0))
        .collect();
    assert_eq!(
        without, with,
        "the velocity deviation changed whether the note played",
    );

    // ⚠ And changing the chance must not change HOW HARD it is struck.
    let mut wandering = note(FULL_CHANCE, 30);
    let certain: Vec<u8> = subticks
        .iter()
        .map(|at| wandering.struck_at(*at, 0))
        .collect();
    wandering.chance = 1;
    let doubtful: Vec<u8> = subticks
        .iter()
        .map(|at| wandering.struck_at(*at, 0))
        .collect();
    assert_eq!(
        certain, doubtful,
        "the chance changed how hard the note was struck",
    );
}

#[test]
fn the_same_position_on_a_later_pass_may_answer_differently() {
    // ⛔⛔ **THE CASE WHERE THIS FEATURE LOOKED BROKEN.**
    //
    // ▶ A transport LOOP rewinds the playhead to the same subticks every time
    // round, so a coordinate of position alone gave the same answer for ever: a
    // hat at `chance: 50` was present on every pass or absent on every pass, for
    // as long as the loop ran. ⚠ That is the primary way a producer auditions a
    // chance lane — and `plays_at`'s own doc used to claim the opposite.
    let sometimes = note(50, 0);
    let at = 960_u64 * 4;
    let played: Vec<bool> = (0_u64..200)
        .map(|pass| sometimes.plays_at(at, pass))
        .collect();
    assert!(played.iter().any(|it| *it), "it never played on any pass");
    assert!(played.iter().any(|it| !*it), "it played on every pass");
}

#[test]
fn one_pass_is_still_one_answer_however_often_it_is_asked() {
    // ⛔⛔ **AND THE STUCK-NOTE PROPERTY SURVIVES THE PASS COUNTER.** ▶ The pass
    // changes only at a SEEK, which is where the scheduler abandons the events
    // it had queued — so a note's ON and its OFF can never straddle a change.
    // ⚠ Within one pass the answer must still be fixed, or the two scheduling
    // windows disagree and the note sounds for ever.
    let sometimes = note(50, 0);
    for pass in [0_u64, 1, 7, 9_999] {
        let first = sometimes.plays_at(960, pass);
        assert!((0..32).all(|_| sometimes.plays_at(960, pass) == first));
    }
}

#[test]
fn a_certain_note_is_certain_on_every_pass() {
    // ⚠ The negative control: the pass counter must not make `chance: 100`
    // occasionally silent.
    let certain = note(FULL_CHANCE, 0);
    assert!((0_u64..500).all(|pass| certain.plays_at(960, pass)));
    let never = note(0, 0);
    assert!((0_u64..500).all(|pass| !never.plays_at(960, pass)));
}
