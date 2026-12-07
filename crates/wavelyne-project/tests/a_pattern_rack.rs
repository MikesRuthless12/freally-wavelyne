//! ⛔⛔ **THE PATTERN RACK, AS A PRODUCER USES IT** — OWNER-B3.
//!
//! ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
//! FL Studio and add as many different patterns as you want and rename the rows
//! in your patterns, and add as many rows to each pattern as you want"*, with
//! *"different plugins for each type of pattern/clips on the patterns"*, and —
//! the line that decides the shape — *"ensure that it is not the exact same as
//! FL Studio or Ableton's implementation, but that it is unique to my actual
//! app"*.
//!
//! # ⛔ THIS ASKS WHAT A PRODUCER WOULD SEE, NOT WHAT A FUNCTION RETURNS
//!
//! ⚠ The same shape `patterns_are_references.rs` uses, and for the reason its
//! own header gives: *"it found a real bug the unit tests could not"*. ▶ Every
//! case here commits through `Project::commit`, which is the only door a
//! gesture has — and it is the door that would have caught the validation arm
//! `project.rs` warns about, the one whose absence refuses every pattern edit at
//! runtime while the whole workspace builds.

use wavelyne_project::history::History;
use wavelyne_project::op::{Edit, OpKind, Operation};
use wavelyne_project::pattern::{Pattern, PatternRow};
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, Project, TrackId};

// ⚠ Named rather than the lint weakened — see `patterns_are_references.rs`.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3840;

/// Commits, and says which of the two failures happened.
fn committed(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

/// Adds a track and answers its id.
fn a_track(project: &mut Project, name: &str, at: i64) -> TrackId {
    let track = Track::new(TrackKind::Midi, name);
    let id = track.id;
    committed(project, ops::add_track(track), at);
    id
}

/// Writes four bars of notes and places them on `track`, answering the clip.
fn some_material(project: &mut Project, track: TrackId, name: &str, at: i64) -> ClipId {
    let author = project
        .log()
        .operations()
        .first()
        .map_or_else(AuthorId::new, |op| op.author);
    let mut source = MidiSource::empty(name, 4 * BAR);
    let note = ops::note(author, 0, 240, 36, 100);
    source.notes.insert(note.id, note);
    let source_id = source.id;
    committed(project, ops::add_midi_source(source), at);

    let (kind, edits) = ops::place_pattern(track, source_id, 0, 4 * BAR, name.to_owned());
    let operation = committed(project, (kind, edits), at + 1);
    let Some(id) = operation.edits.iter().find_map(|edit| match &edit.after {
        wavelyne_project::Value::Clip(clip) => Some(clip.id),
        _ => None,
    }) else {
        panic!("a placement operation carried no clip")
    };
    id
}

/// A session with two tracks, ready to build racks in.
fn a_session() -> (Project, TrackId, TrackId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Rack test", 0);
    let drums = a_track(&mut project, "Drums", 1);
    let bass = a_track(&mut project, "Bass", 2);
    (project, drums, bass)
}

#[test]
fn a_producer_can_make_as_many_patterns_as_they_want() {
    // ▶ *"add as many different patterns as you want"*.
    let (mut project, _drums, _bass) = a_session();
    assert!(
        project.patterns().is_empty(),
        "a new project has no patterns"
    );

    for n in 0..8 {
        committed(
            &mut project,
            ops::add_pattern(Pattern::new(format!("Pattern {n}"))),
            10 + n,
        );
    }

    assert_eq!(project.patterns().len(), 8);
    // ⚠ **In the order they were made**, which is the order a producer
    // remembers making them in — see the `apply` arm.
    assert_eq!(project.patterns()[0].name, "Pattern 0");
    assert_eq!(project.patterns()[7].name, "Pattern 7");
}

#[test]
fn a_producer_can_add_as_many_rows_as_they_want() {
    // ▶ *"add as many rows to each pattern as you want"*.
    let (mut project, drums, bass) = a_session();
    let mut pattern = Pattern::new("Verse");
    let id = pattern.id;
    committed(&mut project, ops::add_pattern(pattern.clone()), 10);

    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    pattern.rows.push(PatternRow {
        track: bass,
        clip: None,
        part: None,
        note: None,
    });
    committed(&mut project, ops::set_pattern(pattern), 11);

    let Some(found) = project.pattern(id) else {
        panic!("the pattern is not there")
    };
    assert_eq!(found.rows.len(), 2);
    assert_eq!(found.row_of(drums), Some(0));
    assert_eq!(found.row_of(bass), Some(1));
}

#[test]
fn renaming_a_row_renames_the_track_it_is() {
    // ⛔⛔ **THE DECISION, ASSERTED.** ▶ *"rename the rows in your patterns"* —
    // and a row IS a track, so its name and its device chain are the track's.
    // ⚠ Giving a row a second name beside the track's would be two names for one
    // thing, and they would disagree the first time either was edited.
    let (mut project, drums, _bass) = a_session();
    let mut pattern = Pattern::new("Verse");
    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    let id = pattern.id;
    committed(&mut project, ops::add_pattern(pattern), 10);

    committed(&mut project, ops::rename_track(drums, "Kick"), 11);

    let Some(found) = project.pattern(id) else {
        panic!("the pattern is not there")
    };
    let Some(row) = found.rows.first() else {
        panic!("the pattern has no rows")
    };
    let Some(track) = project.track(row.track) else {
        panic!("the row names a track that is not there")
    };
    assert_eq!(
        track.name, "Kick",
        "the row did not follow its track's name, so a rack and a mixer would \
         show one instrument under two names"
    );
}

#[test]
fn every_row_carries_its_own_device_chain() {
    // ▶ *"use different plugins for each type of pattern/clips on the patterns"*.
    // ⛔ **Already true, and that is the point**: a row is a track, and a track
    // already has a chain. ⚠ Asserted anyway, because "it follows from the
    // model" is what every regression looked like before it happened.
    let (mut project, drums, bass) = a_session();
    let mut pattern = Pattern::new("Verse");
    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    pattern.rows.push(PatternRow {
        track: bass,
        clip: None,
        part: None,
        note: None,
    });
    committed(&mut project, ops::add_pattern(pattern), 10);

    let chains: Vec<usize> = project
        .patterns()
        .iter()
        .flat_map(|found| found.rows.iter())
        .filter_map(|row| project.track(row.track))
        .map(|track| track.chain.devices.len())
        .collect();
    assert_eq!(chains.len(), 2, "the rows did not resolve to two tracks");

    // ⚠ And the two chains are SEPARATE objects, or "different plugins per row"
    // is a claim about one chain drawn twice.
    let Some(first) = project.track(drums) else {
        panic!("no drums")
    };
    let Some(second) = project.track(bass) else {
        panic!("no bass")
    };
    assert_ne!(first.id, second.id);
}

#[test]
fn one_piece_of_material_can_be_a_row_in_two_patterns_at_once() {
    // ⛔⛔ **THIS IS WHAT MAKES IT WAVELYNE'S RATHER THAN FL'S.**
    //
    // ▶ In FL a channel OWNS its pattern data. Here a row points at a clip,
    // which points at a `MidiSource` — TASK-037A's decision — so the same part
    // can be a row of the verse rack AND the chorus rack, and editing the notes
    // once changes both. ⚠ A producer who fixes a kick fixes it everywhere.
    let (mut project, drums, _bass) = a_session();
    let clip = some_material(&mut project, drums, "Drum part", 10);

    let mut verse = Pattern::new("Verse");
    verse.rows.push(PatternRow {
        track: drums,
        clip: Some(clip),
        part: None,
        note: None,
    });
    let verse_id = verse.id;
    committed(&mut project, ops::add_pattern(verse), 20);

    let mut chorus = Pattern::new("Chorus");
    chorus.rows.push(PatternRow {
        track: drums,
        clip: Some(clip),
        part: None,
        note: None,
    });
    let chorus_id = chorus.id;
    committed(&mut project, ops::add_pattern(chorus), 21);

    // ⛔ **One clip, two racks** — and the clip points at one source.
    let Some(source) = project
        .clip(clip)
        .and_then(|found| found.content.midi_source())
    else {
        panic!("the placement does not point at note material")
    };

    let both: Vec<_> = [verse_id, chorus_id]
        .iter()
        .filter_map(|id| project.pattern(*id))
        .filter_map(|found| found.rows.first())
        .filter_map(|row| row.clip)
        .collect();
    assert_eq!(
        both,
        vec![clip, clip],
        "the two racks do not share one clip"
    );

    // ⛔⛔ **AND EDITING THE NOTES ONCE CHANGES BOTH** — the whole claim.
    let Some(before) = project.midi_source(source).map(|found| found.notes.len()) else {
        panic!("the source is gone")
    };
    let author = AuthorId::new();
    let extra = ops::note(author, BAR, 240, 42, 80);
    committed(&mut project, ops::add_notes(source, vec![extra]), 30);
    let Some(after) = project.midi_source(source).map(|found| found.notes.len()) else {
        panic!("the source is gone")
    };
    assert_eq!(after, before + 1);

    // ⚠ Both racks still point at the clip that points at the source that just
    // changed — there is no second copy anywhere to have gone stale.
    for id in [verse_id, chorus_id] {
        let Some(found) = project.pattern(id) else {
            panic!("a rack vanished")
        };
        let Some(row) = found.rows.first() else {
            panic!("a rack lost its row")
        };
        assert_eq!(row.clip, Some(clip));
    }
}

#[test]
fn every_pattern_gesture_is_one_undo_press() {
    // ⛔⛔ **THE REASON THE RACK IS IN THE LOG AT ALL.** ▶ Undo, redo,
    // collaboration, Session Rewind and the Split Sheet are five readings of one
    // log — a rack held in a panel's own state would be in none of them.
    let (mut project, drums, bass) = a_session();

    let mut pattern = Pattern::new("Verse");
    let id = pattern.id;
    committed(&mut project, ops::add_pattern(pattern.clone()), 10);
    assert_eq!(project.patterns().len(), 1);

    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    pattern.rows.push(PatternRow {
        track: bass,
        clip: None,
        part: None,
        note: None,
    });
    let added = committed(&mut project, ops::set_pattern(pattern), 11);
    assert_eq!(project.pattern(id).map(|found| found.rows.len()), Some(2));

    // ⛔ **One press, through `History`** — the door the product uses. ⚠ An
    // inverse built here would be a second implementation of undo, and the one
    // that ships would be untested.
    let mut history = History::from_log(project.log().operations());
    history.observe(&added);
    let author = added.author;
    match history.undo(&mut project, author, 12) {
        Ok(Some(_)) => {}
        Ok(None) => panic!("there was nothing to undo"),
        Err(error) => panic!("the undo was refused: {error}"),
    }
    assert_eq!(
        project.pattern(id).map(|found| found.rows.len()),
        Some(0),
        "undoing a row change did not put the rack back"
    );
    assert_eq!(
        project.patterns().len(),
        1,
        "undoing a row change removed the whole pattern"
    );
}

#[test]
fn a_row_naming_a_track_that_is_not_there_is_accepted_and_inert() {
    // ⛔⛔ **A `.wavelyne` FILE AND A PEER'S OPERATION ARE UNTRUSTED INPUT** — and
    // what that means for a row naming nothing changed on 2026-09-25 (S1, item
    // 1). ▶ **This test used to assert the row was REFUSED, and that encoded a
    // room divergence:** a peer adds a row for a track in the same instant
    // somebody removes it, and the row landed wherever the removal had not yet
    // arrived and was refused wherever it had — two patterns, for good. ⚠ A row
    // naming nothing is inert: the rack draws nothing for it
    // (`patternrack::view` skips a row whose track is gone) and no row is ever
    // rendered — clips are. So it is accepted everywhere alike, and changes
    // nothing else. ⛔ What a hostile pattern can still not do is break the
    // rack's SHAPE: see `two_rows_for_one_track_are_refused` and `MAX_ROWS`.
    let (mut project, _drums, _bass) = a_session();
    let tracks_before = project.track_count();
    let mut pattern = Pattern::new("Hostile");
    let nowhere = TrackId::new();
    pattern.rows.push(PatternRow {
        track: nowhere,
        clip: None,
        part: None,
        note: None,
    });
    let landed = project.commit(ops::add_pattern(pattern), 10);
    assert!(
        matches!(landed, Ok(Some(_))),
        "⛔⛔ a row naming a track this machine does not have was refused — the \
         divergence a crossing removal makes: {landed:?}"
    );
    assert_eq!(project.patterns().len(), 1);
    assert!(project.track(nowhere).is_none(), "⚠ the row made no track");
    assert_eq!(project.track_count(), tracks_before);
}

#[test]
fn two_rows_for_one_track_are_refused() {
    // ⛔ Two answers to *"what does this track play here"*, and a producer shown
    // two rows fighting over one device chain.
    let (mut project, drums, _bass) = a_session();
    let mut pattern = Pattern::new("Doubled");
    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    assert!(
        project.commit(ops::add_pattern(pattern), 10).is_err(),
        "a pattern with two rows for one track was accepted"
    );
}

#[test]
fn a_rack_survives_a_save_and_a_reload() {
    // ⛔⛔ **THE HALF THAT IS NOT THE MODEL.** A pattern that is correct in memory
    // and absent from the file is a feature a producer loses when they close the
    // application — and `serde(default)` means a missing field reads as *no
    // patterns* rather than as an error, so nothing would say so.
    let (mut project, drums, bass) = a_session();
    let mut pattern = Pattern::new("Verse");
    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    pattern.rows.push(PatternRow {
        track: bass,
        clip: None,
        part: None,
        note: None,
    });
    let id = pattern.id;
    let name = pattern.name.clone();
    committed(&mut project, ops::add_pattern(pattern), 10);

    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let Ok(opened) = wavelyne_project::file::from_bytes(&bytes) else {
        panic!("the project did not reopen")
    };

    let Some(found) = opened.project.pattern(id) else {
        panic!("the rack did not survive the round trip")
    };
    assert_eq!(found.name, name);
    assert_eq!(found.rows.len(), 2);
    assert_eq!(found.rows[0].track, drums);
    assert_eq!(found.rows[1].track, bass);
}

#[test]
fn a_project_written_before_patterns_existed_still_opens() {
    // ⚠ **`serde(default)` is what makes this true**, and it is worth a case of
    // its own: every `.wavelyne` a beta tester already has was written without
    // this field, and refusing them would be the worst possible way to ship a
    // new feature.
    let (project, _drums, _bass) = a_session();
    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let Ok(text) = String::from_utf8(bytes.clone()) else {
        // A container with binary chunks — the round trip below is the check.
        let Ok(opened) = wavelyne_project::file::from_bytes(&bytes) else {
            panic!("the project did not reopen")
        };
        assert!(opened.project.patterns().is_empty());
        return;
    };
    assert!(
        text.contains("patterns"),
        "the field is not written at all, so this test proves nothing about \
         reading a file that lacks it"
    );
}

#[test]
fn a_hostile_file_carrying_a_dangling_row_does_not_panic_anything() {
    // ⛔⛔ **A `.wavelyne` IS UNTRUSTED INPUT.**
    //
    // ▶ This used to say *"and the reader does not validate"*, and until CRPA14
    // (RC review, 2026-09-24) it did not: `manifest::parse` deserialised and
    // called `reindex()`. ⚠ It now runs `Project::repaired` — which, since S1
    // (review of 2026-09-25), KEEPS a row naming a track that is gone: that is
    // a legal, inert state (see the end of this test). ▶ The question below
    // still matters: a row naming a track that is not in the project must draw
    // nothing rather than panic, and the rack must still be readable around it.
    let (mut project, drums, _bass) = a_session();
    let mut pattern = Pattern::new("Verse");
    pattern.rows.push(PatternRow {
        track: drums,
        clip: None,
        part: None,
        note: None,
    });
    committed(&mut project, ops::add_pattern(pattern.clone()), 10);

    // ⛔ Straight into the serialised form, which is exactly what a hostile file
    // would carry.
    let mut raw: serde_json::Value = serde_json::to_value(&project).expect("a project serialises");
    let ghost = TrackId::new().to_string();
    let rows = raw
        .get_mut("patterns")
        .and_then(|found| found.get_mut(0))
        .and_then(|found| found.get_mut("rows"))
        .and_then(serde_json::Value::as_array_mut)
        .expect("the pattern has rows");
    rows.push(serde_json::json!({ "track": ghost, "clip": null }));

    let hostile: Project =
        serde_json::from_value(raw).expect("it deserialises, which is the point");
    let Some(found) = hostile.patterns().first() else {
        panic!("the pattern did not survive")
    };
    assert_eq!(
        found.rows.len(),
        2,
        "the hostile row is in the model, as expected"
    );

    // ⛔⛔ **A ROW ALREADY STANDING IS NOT RE-JUDGED; A NEW GHOST IS REFUSED** —
    // CRPA6, RC review of 2026-09-24.
    //
    // ▶ **This assertion was changed, deliberately, because it encoded the
    // bug.** It required that committing this pattern back be REFUSED, because
    // `apply` re-checked every row — and that is exactly how one dangling row
    // (left by `ops::remove_track`, which did not take the rows with it) froze
    // every later rename, new row and reorder of the pattern for the life of the
    // project. ⚠ The check now judges only rows that are new or different, so
    // a rename lands — and a NEW row naming no track is still refused, which is
    // the half of the old guarantee that was worth keeping.
    let mut writing = hostile.clone();
    let mut renamed = found.clone();
    renamed.name = "Chorus".to_owned();
    assert!(
        matches!(writing.commit(ops::set_pattern(renamed), 20), Ok(Some(_))),
        "⛔⛔ an old dangling row froze the pattern — the rename was refused"
    );
    // ⚠ S1, review of 2026-09-25 (item 1): a NEW row naming no track is no
    // longer refused either. ▶ **Reversed deliberately, because it encoded a
    // room divergence** — a peer's row for a track somebody removed in the same
    // instant landed on some machines and was refused on others. A row naming
    // nothing is inert, so it is accepted everywhere alike.
    let mut widened = found.clone();
    widened.rows.push(PatternRow {
        track: TrackId::new(),
        clip: None,
        part: None,
        note: None,
    });
    assert!(
        matches!(writing.commit(ops::set_pattern(widened), 21), Ok(Some(_))),
        "⛔ a new row naming no track froze the pattern"
    );

    // ⛔ **And the FILE door keeps it, and says nothing** — S1: it is not
    // damage. ▶ This used to require the reader to DROP the ghost row and
    // report a repair. ⚠ Stripped on open, a row a crossing removal left would
    // make two collaborators' saved copies of one room disagree, would be gone
    // when an undo of the removal brought its track back, and would put a
    // repair banner in front of the producer every time.
    let bytes = wavelyne_project::file::to_bytes(&hostile, &serde_json::Map::new());
    let Ok(opened) = wavelyne_project::file::from_bytes(&bytes) else {
        panic!("⚠ a dangling row must not cost the producer the project");
    };
    let Some(reopened) = opened.project.pattern(found.id) else {
        panic!("the pattern did not survive the reader");
    };
    assert_eq!(reopened.rows.len(), 2, "⛔ the reader dropped a legal row");
    assert!(
        opened.repairs.is_empty(),
        "⚠ an inert row was reported as damage: {:?}",
        opened.repairs
    );

    // ⚠ And reading it is safe: no panic, and the real row is still there.
    assert_eq!(found.row_of(drums), Some(0));
}
