//! ⛔⛔ **REMOVING A TRACK OR A CLIP TAKES ITS PATTERN ROWS WITH IT, IN THE SAME
//! UNDO STEP** — CRPA6, RC review of 2026-09-24.
//!
//! ▶ A pattern row names a track and, optionally, a clip. `ops::remove_track`
//! and the clip removals took the track and the clips away and **left every row
//! naming them standing**. ⚠ Nothing broke at once. The next rack gesture on
//! that pattern — a rename, a new row, a reorder — writes the pattern whole, and
//! `check` re-validated **every** row of it: the dangling one answered *"no such
//! track"* and the whole gesture was refused. The pattern was frozen for the
//! rest of the project's life.
//!
//! ⛔ **Two fixes, because either alone leaves a hole:**
//!
//! 1. The removal builders emit the `Target::Pattern` edits themselves, in the
//!    SAME operation, so one press of undo puts the rows back with the track.
//! 2. The pattern check validates only rows that CHANGED, so a row left dangling
//!    by an older build — or by a peer's removal crossing this machine's rack
//!    edit — can never freeze a pattern again.

use wavelyne_project::history::History;
use wavelyne_project::id::{ClipId, MidiSourceId, PatternId};
use wavelyne_project::op::{Edit, OpKind, Operation, Target};
use wavelyne_project::pattern::{Pattern, PatternRow};
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::Track;
use wavelyne_project::{ops, AuthorId, TrackId, TrackKind, Value};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

fn clip_in(operation: &Operation) -> ClipId {
    for edit in &operation.edits {
        if let Value::Clip(clip) = &edit.after {
            return clip.id;
        }
    }
    panic!("the operation placed no clip");
}

struct Rack {
    project: Project,
    history: History,
    author: AuthorId,
    kick: TrackId,
    bass: TrackId,
    kick_clip: ClipId,
    bass_clip: ClipId,
    pattern: PatternId,
}

fn a_rack() -> Rack {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Rack", 0);
    let mut history = History::new();

    let mut track = |project: &mut Project, name: &str, at: i64| {
        let track = Track::new(TrackKind::Midi, name);
        let id = track.id;
        history.observe(&commit(project, ops::add_track(track), at));
        id
    };
    let kick = track(&mut project, "Kick", 1);
    let bass = track(&mut project, "Bass", 2);

    let notes = MidiSource::empty("Loop", 3840);
    let notes_id: MidiSourceId = notes.id;
    let _ = commit(&mut project, ops::add_midi_source(notes), 3);
    let kick_clip = clip_in(&commit(
        &mut project,
        ops::place_pattern(kick, notes_id, 0, 3840, "Kick"),
        4,
    ));
    let bass_clip = clip_in(&commit(
        &mut project,
        ops::place_pattern(bass, notes_id, 0, 3840, "Bass"),
        5,
    ));

    let mut pattern = Pattern::new("Verse");
    pattern.rows = vec![
        PatternRow {
            track: kick,
            clip: Some(kick_clip),
            part: None,
            note: None,
        },
        PatternRow {
            track: bass,
            clip: Some(bass_clip),
            part: None,
            note: None,
        },
    ];
    let id = pattern.id;
    history.observe(&commit(&mut project, ops::add_pattern(pattern), 6));

    Rack {
        project,
        history,
        author,
        kick,
        bass,
        kick_clip,
        bass_clip,
        pattern: id,
    }
}

fn rows(project: &Project, id: PatternId) -> Vec<PatternRow> {
    project
        .pattern(id)
        .map(|pattern| pattern.rows.clone())
        .unwrap_or_default()
}

/// ⛔⛔ **THE ROW GOES WITH THE TRACK, AND COMES BACK WITH IT.**
#[test]
fn removing_a_track_removes_its_row_and_one_undo_restores_both() {
    let mut rack = a_rack();
    let before = rows(&rack.project, rack.pattern);

    let removal = ops::remove_track(&rack.project, rack.kick);
    rack.history
        .observe(&commit(&mut rack.project, removal, 10));

    assert_eq!(
        rows(&rack.project, rack.pattern),
        vec![PatternRow {
            track: rack.bass,
            clip: Some(rack.bass_clip),
            part: None,
            note: None,
        }],
        "⛔⛔ the pattern still names a track that is gone"
    );

    match rack.history.undo(&mut rack.project, rack.author, 11) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not happen: {other:?}"),
    }
    assert!(rack.project.track(rack.kick).is_some());
    assert!(rack.project.clip(rack.kick_clip).is_some());
    assert_eq!(
        rows(&rack.project, rack.pattern),
        before,
        "⛔ one press of undo must put the row back with the track"
    );
}

/// ⛔⛔ **A ROW LEFT DANGLING BY AN OLDER BUILD MUST NOT FREEZE THE PATTERN.**
///
/// ⚠ The dangling state is built the way the pre-fix builder built it — the
/// track's own removal without any pattern edit — because that is exactly the
/// shape an older `.wavelyne`'s log carries, and a peer's removal crossing a
/// rack edit produces it today.
#[test]
fn a_rack_gesture_still_lands_on_a_pattern_with_an_old_dangling_row() {
    let mut rack = a_rack();
    let (kind, edits) = ops::remove_track(&rack.project, rack.kick);
    let old_shape: Vec<Edit> = edits
        .into_iter()
        .filter(|edit| !matches!(edit.target, Target::Pattern { .. }))
        .collect();
    let _ = commit(&mut rack.project, (kind, old_shape), 10);
    assert!(
        rows(&rack.project, rack.pattern)
            .iter()
            .any(|row| row.track == rack.kick),
        "the fixture must really leave the row dangling"
    );

    // ⚠ A rename — the lightest rack gesture there is.
    let Some(mut renamed) = rack.project.pattern(rack.pattern).cloned() else {
        panic!("the pattern is there");
    };
    renamed.name = "Chorus".to_owned();
    let result = rack.project.commit(ops::set_pattern(renamed), 11);
    assert!(
        matches!(result, Ok(Some(_))),
        "⛔⛔ an old dangling row froze the pattern — the rename was refused: {result:?}"
    );

    // ⛔⛔ **AND A NEW ROW NAMING A TRACK THAT IS GONE LANDS TOO** — S1, review of
    // 2026-09-25 (item 1). ▶ **This assertion was reversed, deliberately,
    // because it encoded a room divergence.** It required a new row naming a
    // missing track to be REFUSED — and a peer adding a row for a track in the
    // same instant somebody removes it sends exactly that: it landed on every
    // machine the removal had not reached and was refused where it had, so the
    // pattern differed for good. ⚠ A row naming nothing is inert — it draws
    // nothing and plays nothing — so it is accepted everywhere alike, and the
    // shape rules (bounds, one row per track) still hold: see `a_pattern_rack`.
    let Some(mut widened) = rack.project.pattern(rack.pattern).cloned() else {
        panic!("the pattern is there");
    };
    let nowhere = TrackId::new();
    widened.rows.push(PatternRow {
        track: nowhere,
        clip: None,
        part: None,
        note: None,
    });
    let landed = rack.project.commit(ops::set_pattern(widened), 12);
    assert!(
        matches!(landed, Ok(Some(_))),
        "⛔⛔ a row naming a track that is gone was refused here — and lands on \
         every machine a crossing removal has not reached: {landed:?}"
    );
    assert!(
        rack.project.track(nowhere).is_none(),
        "⚠ and it made no track: the row is inert"
    );
}

/// ⛔⛔ **A REMOVED CLIP LEAVES ITS ROW PLAYING NOTHING — AND COMES BACK WITH IT.**
///
/// ⚠ `ops::remove_clips` takes no project, so it cannot see the rack;
/// `ops::remove_clips_from` is the builder that can, and a row keeps its track
/// (the track is still there) and stops naming the clip that is not.
#[test]
fn removing_a_clip_clears_its_row_and_one_undo_restores_it() {
    let mut rack = a_rack();
    let before = rows(&rack.project, rack.pattern);

    let removal = ops::remove_clips_from(&rack.project, &[rack.kick_clip]);
    rack.history
        .observe(&commit(&mut rack.project, removal, 10));

    assert_eq!(
        rows(&rack.project, rack.pattern),
        vec![
            PatternRow {
                track: rack.kick,
                clip: None,
                part: None,
                note: None,
            },
            PatternRow {
                track: rack.bass,
                clip: Some(rack.bass_clip),
                part: None,
                note: None,
            },
        ],
        "⛔⛔ the pattern still plays a clip that is gone"
    );

    match rack.history.undo(&mut rack.project, rack.author, 11) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not happen: {other:?}"),
    }
    assert!(rack.project.clip(rack.kick_clip).is_some());
    assert_eq!(
        rows(&rack.project, rack.pattern),
        before,
        "⛔ one press of undo must put the clip back in its row"
    );
}
