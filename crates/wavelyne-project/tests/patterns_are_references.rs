//! ⛔ **TASK-037A, as the thing a producer would actually do.**
//!
//! Build a four-bar drum part, place it thirty-two times, change one note, and
//! hear the change in all thirty-two. Then *Make unique* one of them and change
//! it again, and hear the difference in exactly one.
//!
//! ⚠ **The unit tests in `source.rs` and `clip.rs` cover the pieces. This covers
//! the seam**, which is the lesson Phase Gate 2 paid for: three features were
//! fully built, fully unit-tested, and did not work at all, because nothing
//! exercised the join between them. The question here is not "does `forked`
//! mint new ids" but "what would a producer see".

use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, NoteId};
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::ops;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::Project;

// ⚠ Linked, deliberately unnamed here — see `every_mutation_is_an_op.rs`.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// Commits a gesture, or says exactly what went wrong.
///
/// ⚠ `unwrap`/`expect` are denied by the workspace lints and `clippy.toml`'s
/// test exemption does not reach a free function in an integration test binary.
/// ⛔ The explicit `panic!` is better anyway: `Ok(None)` means the gesture
/// changed nothing, which is a *different* bug from a refusal and used to look
/// identical in the failure output.
fn committed(project: &mut Project, gesture: (OpKind, Vec<Edit>), timestamp: i64) -> Operation {
    match project.commit(gesture, timestamp) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

const BAR: u64 = 3840;

/// A four-bar drum part, thirty-two placements of it, and the session to edit in.
struct Session {
    project: Project,
    author: AuthorId,
    pattern: MidiSourceId,
    placements: Vec<ClipId>,
    kick: NoteId,
}

fn four_bar_drums_placed_thirty_two_times() -> Session {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Pattern test", 0);

    let track = Track::new(TrackKind::Midi, "Drums");
    let track_id = track.id;
    committed(&mut project, ops::add_track(track), 1);

    let mut pattern = MidiSource::empty("Verse drums", 4 * BAR);
    let kick = ops::note(author, 0, 240, 36, 100);
    let kick_id = kick.id;
    let snare = ops::note(author, BAR / 2, 240, 38, 90);
    pattern.notes.insert(kick.id, kick);
    pattern.notes.insert(snare.id, snare);
    let pattern_id = pattern.id;
    committed(&mut project, ops::add_midi_source(pattern), 2);

    let mut placements = Vec::new();
    for n in 0..32_u64 {
        let (kind, edits) = ops::place_pattern(
            track_id,
            pattern_id,
            n * 4 * BAR,
            4 * BAR,
            format!("Verse drums {n}"),
        );
        let op = committed(&mut project, (kind, edits), 3 + n as i64);
        // ⚠ The clip's id is inside the operation, which is what a real caller
        // would read too — nothing here reaches around the log.
        let Some(id) = op.edits.iter().find_map(|edit| match &edit.after {
            wavelyne_project::Value::Clip(clip) => Some(clip.id),
            _ => None,
        }) else {
            panic!("a placement operation carried no clip");
        };
        placements.push(id);
    }

    Session {
        project,
        author,
        pattern: pattern_id,
        placements,
        kick: kick_id,
    }
}

#[test]
fn thirty_two_placements_are_thirty_two_clips_and_one_pattern() {
    let session = four_bar_drums_placed_thirty_two_times();

    assert_eq!(session.project.clip_count(), 32);
    assert_eq!(session.project.midi_sources().count(), 1);
    // ⛔ The number the piano roll shows so a producer knows an edit is about to
    // change thirty-two placements rather than one.
    assert_eq!(session.project.placements_of(session.pattern), 32);
}

#[test]
fn editing_the_pattern_once_changes_every_placement() {
    // ⛔ This is what a pattern IS. Under the old inline-notes model each clip
    // carried its own copy and no edit could ever reach the other thirty-one.
    let mut session = four_bar_drums_placed_thirty_two_times();

    session
        .project
        .commit(
            ops::transpose_notes(session.pattern, &[(session.kick, 41)]),
            100,
        )
        .unwrap()
        .unwrap();

    let pitch = session
        .project
        .midi_source(session.pattern)
        .unwrap()
        .notes
        .get(&session.kick)
        .unwrap()
        .pitch;
    assert_eq!(pitch, 41);

    // Every placement reads the same pattern, so every placement hears it.
    for id in &session.placements {
        let clip = session.project.clip(*id).unwrap();
        let source = clip.content.midi_source().unwrap();
        assert_eq!(source, session.pattern);
        assert_eq!(
            session
                .project
                .midi_source(source)
                .unwrap()
                .notes
                .get(&session.kick)
                .unwrap()
                .pitch,
            41
        );
    }
}

#[test]
fn make_unique_forks_exactly_one_placement_and_leaves_the_rest_linked() {
    let mut session = four_bar_drums_placed_thirty_two_times();
    let odd_one_out = session.placements[7];

    let gesture = ops::make_clip_unique(&session.project, odd_one_out)
        .expect("a MIDI clip with a pattern in the project");
    session.project.commit(gesture, 200).unwrap().unwrap();

    // Two patterns now, and thirty-one placements still share the first.
    assert_eq!(session.project.midi_sources().count(), 2);
    assert_eq!(session.project.placements_of(session.pattern), 31);

    let forked_source = session
        .project
        .clip(odd_one_out)
        .unwrap()
        .content
        .midi_source()
        .unwrap();
    assert_ne!(forked_source, session.pattern);
    assert_eq!(session.project.placements_of(forked_source), 1);

    // ⛔ And the fork is genuinely independent: editing the original must not
    // reach it. This is the assertion that fails if `forked` ever became a
    // shallow copy — which looks identical until the first edit.
    session
        .project
        .commit(
            ops::transpose_notes(session.pattern, &[(session.kick, 48)]),
            201,
        )
        .unwrap()
        .unwrap();

    let forked = session.project.midi_source(forked_source).unwrap();
    assert!(
        forked.notes.values().all(|note| note.pitch != 48),
        "the fork heard an edit to the pattern it was forked off"
    );
    assert_eq!(
        session
            .project
            .midi_source(session.pattern)
            .unwrap()
            .notes
            .get(&session.kick)
            .unwrap()
            .pitch,
        48
    );
}

#[test]
fn transposing_one_placement_never_transposes_the_others() {
    // ⚠ The other half of the line: `transpose_clip` is the placement,
    // `transpose_notes` is the material, and both are wanted.
    let mut session = four_bar_drums_placed_thirty_two_times();
    let one = session.placements[3];

    session
        .project
        .commit(ops::transpose_clip(one, 5), 300)
        .unwrap()
        .unwrap();

    assert_eq!(
        session.project.clip(one).unwrap().content.transpose_semis(),
        5
    );
    for id in session.placements.iter().filter(|id| **id != one) {
        assert_eq!(
            session.project.clip(*id).unwrap().content.transpose_semis(),
            0
        );
    }
    // ⛔ And the pattern itself is untouched — the transposition is not stored
    // on the material.
    assert_eq!(
        session
            .project
            .midi_source(session.pattern)
            .unwrap()
            .notes
            .get(&session.kick)
            .unwrap()
            .pitch,
        36
    );
}

#[test]
fn make_unique_is_one_undo_press() {
    // ⚠ Granularity. A fork is two edits — the new pattern, and the clip that
    // now points at it — and it has to come back in one press.
    let mut session = four_bar_drums_placed_thirty_two_times();
    let mut history = History::from_log(session.project.log().operations());
    let odd_one_out = session.placements[7];

    let gesture = ops::make_clip_unique(&session.project, odd_one_out).unwrap();
    let op = session.project.commit(gesture, 200).unwrap().unwrap();
    history.observe(&op);
    assert_eq!(op.target_count(), 2);
    assert_eq!(session.project.midi_sources().count(), 2);

    history
        .undo(&mut session.project, session.author, 201)
        .unwrap()
        .unwrap();

    assert_eq!(session.project.midi_sources().count(), 1);
    assert_eq!(session.project.placements_of(session.pattern), 32);
    assert_eq!(
        session
            .project
            .clip(odd_one_out)
            .unwrap()
            .content
            .midi_source(),
        Some(session.pattern)
    );
}

#[test]
fn a_clip_pointing_at_a_pattern_that_is_not_here_is_refused() {
    // ⛔ A dangling reference draws as nothing, plays as nothing, and survives a
    // save — a permanent hole in somebody's arrangement that no error mentioned.
    let author = AuthorId::new();
    let mut project = Project::new(author, "Dangling", 0);
    let track = Track::new(TrackKind::Midi, "Drums");
    let track_id = track.id;
    committed(&mut project, ops::add_track(track), 1);

    let result = project.commit(
        ops::place_pattern(track_id, MidiSourceId::new(), 0, BAR, "Nowhere"),
        2,
    );
    assert!(result.is_err(), "{result:?}");
    assert_eq!(project.clip_count(), 0);
}

#[test]
fn removing_a_track_takes_its_clips_and_undo_brings_both_back() {
    let mut session = four_bar_drums_placed_thirty_two_times();
    let mut history = History::from_log(session.project.log().operations());
    let track = session.project.tracks()[0].id;

    let gesture = ops::remove_track(&session.project, track);
    let op = session.project.commit(gesture, 400).unwrap().unwrap();
    history.observe(&op);

    assert_eq!(session.project.track_count(), 0);
    assert_eq!(session.project.clip_count(), 0);
    // ⚠ The pattern stays — it is material, not a placement, and a producer who
    // deletes a track has not asked to lose the part they wrote.
    assert_eq!(session.project.midi_sources().count(), 1);

    history
        .undo(&mut session.project, session.author, 401)
        .unwrap()
        .unwrap();

    assert_eq!(session.project.track_count(), 1);
    assert_eq!(session.project.clip_count(), 32);
    assert_eq!(session.project.placements_of(session.pattern), 32);
}
