//! ⛔⛔ **WHAT A PIANO-ROLL DRAG DOES, IT DOES IN ONE STEP** — IB1, CRA4, CRA15,
//! and the two view fields the panels under the roll were missing (CRA3, IB3).
//!
//! ▶ Three gestures in the roll could not be expressed as one edit:
//!
//! - **IB1** — dragging a note's END could not change its length (`EditorEdit`
//!   had nothing that set one), and dragging its START re-timed the whole note.
//! - **CRA4** — a diagonal `Ctrl`/`Alt` copy-drag was a duplicate and then a
//!   transpose: two operations, and the first undo left the copies on top of the
//!   originals.
//! - **CRA15** — a diagonal move was `moveNotes` then `transposeNotes`: two
//!   operations, and the first undo left the notes at the new time on the old
//!   pitch, a state the producer never made.
//!
//! ⚠ "One step" is asserted the way undo works: ONE committed operation, whose
//! inverse puts every field back.

use wavelyne_app::editor::{self, EditorEdit, GhostSource, NoteLength, NoteMove, NotePitch};
use wavelyne_project::op::Operation;
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, MidiSourceId};

// ⚠ Workspace dependencies this test does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;

const BAR: u64 = 3840;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

fn clip_of(op: &Operation) -> String {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(id.to_string()),
        _ => None,
    });
    match found {
        Some(id) => id,
        None => panic!("the operation named no clip: {op:?}"),
    }
}

/// One MIDI track, one pattern of two notes, placed at `at`.
fn session(at: u64) -> (Project, MidiSourceId, String) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Roll", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let mut pattern = MidiSource::empty("Verse", BAR);
    let source_id = pattern.id;
    for (start, pitch) in [(0_u64, 60_u8), (960, 64)] {
        let note = ops::note(author, start, 480, pitch, 100);
        pattern.notes.insert(note.id, note);
    }
    commit(&mut project, ops::add_midi_source(pattern), 2);
    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, source_id, at, BAR, "Verse 1"),
        3,
    );
    (project, source_id, clip_of(&placed))
}

/// Runs one editor edit through the seam and commits it — ONE operation.
fn apply(project: &mut Project, edit: &EditorEdit, at: i64) -> Operation {
    let gesture = match editor::gesture(project, AuthorId::nil(), edit) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the editor refused the edit: {error}"),
    };
    commit(project, gesture, at)
}

/// One press of undo: the inverse of exactly one operation.
fn undo(project: &mut Project, op: &Operation, at: i64) {
    let inverse = op.undoing(AuthorId::nil(), op.lamport + 1_000, at);
    if let Err(error) = project.apply(&inverse) {
        panic!("the undo did not apply: {error:?}");
    }
}

fn notes(project: &Project, clip: &str) -> Vec<editor::EditorNote> {
    match editor::view(project, clip, &GhostSource::None) {
        Ok(view) => view.notes,
        Err(error) => panic!("the clip did not open: {error}"),
    }
}

// ── IB1 ────────────────────────────────────────────────────────────────────

#[test]
fn dragging_a_notes_end_changes_its_length_and_nothing_else() {
    let (mut project, source, clip) = session(0);
    let first = notes(&project, &clip)[0].clone();

    let op = apply(
        &mut project,
        &EditorEdit::SetNoteLengths {
            source: source.to_string(),
            lengths: vec![NoteLength {
                note: first.id.clone(),
                length_ticks: 1_440,
                start_tick: None,
            }],
        },
        4,
    );
    let after = notes(&project, &clip);
    let resized = after
        .iter()
        .find(|note| note.id == first.id)
        .expect("still there");
    assert_eq!(resized.length_ticks, 1_440, "the end edge did not move");
    assert_eq!(
        resized.start_tick, first.start_tick,
        "the start moved with it"
    );

    undo(&mut project, &op, 5);
    let back = notes(&project, &clip);
    let restored = back
        .iter()
        .find(|note| note.id == first.id)
        .expect("still there");
    assert_eq!(
        restored.length_ticks, first.length_ticks,
        "one undo did not restore it"
    );
}

#[test]
fn dragging_a_notes_start_keeps_its_end_where_it_was() {
    // ⛔ IB1's other half: the LEFT edge moves the start and the end stays put.
    let (mut project, source, clip) = session(0);
    let second = notes(&project, &clip)[1].clone(); // 960 .. 1440
    let end = second.start_tick + second.length_ticks;

    let op = apply(
        &mut project,
        &EditorEdit::SetNoteLengths {
            source: source.to_string(),
            lengths: vec![NoteLength {
                note: second.id.clone(),
                start_tick: Some(720),
                length_ticks: end - 720,
            }],
        },
        4,
    );
    let after = notes(&project, &clip);
    let resized = after
        .iter()
        .find(|note| note.id == second.id)
        .expect("still there");
    assert_eq!(resized.start_tick, 720);
    assert_eq!(
        resized.start_tick + resized.length_ticks,
        end,
        "the far end did not stay where it was"
    );

    undo(&mut project, &op, 5);
    let back = notes(&project, &clip);
    let restored = back
        .iter()
        .find(|note| note.id == second.id)
        .expect("still there");
    assert_eq!(
        (restored.start_tick, restored.length_ticks),
        (second.start_tick, second.length_ticks),
        "one undo did not put both the start and the length back"
    );
}

#[test]
fn an_edge_dragged_past_the_other_edge_is_the_shortest_note_not_a_refusal() {
    let (mut project, source, clip) = session(0);
    let first = notes(&project, &clip)[0].clone();
    apply(
        &mut project,
        &EditorEdit::SetNoteLengths {
            source: source.to_string(),
            lengths: vec![NoteLength {
                note: first.id.clone(),
                length_ticks: 0,
                start_tick: None,
            }],
        },
        4,
    );
    let after = notes(&project, &clip);
    assert_eq!(
        after
            .iter()
            .find(|note| note.id == first.id)
            .map(|note| note.length_ticks),
        Some(1)
    );
}

// ── CRA15 ──────────────────────────────────────────────────────────────────

#[test]
fn a_diagonal_move_is_one_operation_and_one_undo_puts_both_back() {
    let (mut project, source, clip) = session(0);
    let first = notes(&project, &clip)[0].clone();

    let op = apply(
        &mut project,
        &EditorEdit::MoveNotes {
            source: source.to_string(),
            moves: vec![NoteMove {
                note: first.id.clone(),
                start_tick: 480,
                pitch: Some(67),
            }],
        },
        4,
    );
    let moved = notes(&project, &clip);
    let landed = moved
        .iter()
        .find(|note| note.id == first.id)
        .expect("still there");
    assert_eq!((landed.start_tick, landed.pitch), (480, 67));

    undo(&mut project, &op, 5);
    let back = notes(&project, &clip);
    let restored = back
        .iter()
        .find(|note| note.id == first.id)
        .expect("still there");
    assert_eq!(
        (restored.start_tick, restored.pitch),
        (first.start_tick, first.pitch),
        "⛔ one undo left the note at a time or a pitch the producer never chose"
    );
}

#[test]
fn a_move_with_no_pitch_leaves_the_pitch_alone() {
    let (mut project, source, clip) = session(0);
    let first = notes(&project, &clip)[0].clone();
    apply(
        &mut project,
        &EditorEdit::MoveNotes {
            source: source.to_string(),
            moves: vec![NoteMove {
                note: first.id.clone(),
                start_tick: 240,
                pitch: None,
            }],
        },
        4,
    );
    let moved = notes(&project, &clip);
    let landed = moved
        .iter()
        .find(|note| note.id == first.id)
        .expect("still there");
    assert_eq!((landed.start_tick, landed.pitch), (240, first.pitch));
}

// ── CRA4 ───────────────────────────────────────────────────────────────────

#[test]
fn a_diagonal_copy_is_one_operation_and_one_undo_takes_the_copies_away() {
    let (mut project, source, clip) = session(0);
    let before = notes(&project, &clip);
    let first = before[0].clone();

    let op = apply(
        &mut project,
        &EditorEdit::DuplicateNotes {
            source: source.to_string(),
            notes: vec![first.id.clone()],
            offset_ticks: 1_920,
            pitches: Some(vec![NotePitch {
                note: first.id.clone(),
                pitch: 72,
            }]),
        },
        4,
    );
    let after = notes(&project, &clip);
    assert_eq!(after.len(), before.len() + 1, "no copy was made");
    let copy = after
        .iter()
        .find(|note| note.id != first.id && note.start_tick == 1_920)
        .expect("the copy landed at the offset");
    assert_eq!(
        copy.pitch, 72,
        "the copy did not land on the pitch it was dragged to"
    );
    // ⚠ And the original is where it was.
    let original = after.iter().find(|note| note.id == first.id).expect("kept");
    assert_eq!((original.start_tick, original.pitch), (0, 60));

    undo(&mut project, &op, 5);
    assert_eq!(
        notes(&project, &clip).len(),
        before.len(),
        "⛔ one undo did not take the copy away"
    );
}

// ── CRA3 / IB3: what the panels under the editors are told ─────────────────

#[test]
fn the_view_says_where_the_clip_sits_on_the_timeline() {
    // ⛔ CRA3 — a clip at bar 9. Its automation is in TIMELINE ticks and the
    // roll's axis is the SOURCE's; without this the panel put a point meant for
    // bar 9 at bar 1.
    let (mut project, _, clip) = session(8 * BAR);
    let view = editor::view(&project, &clip, &GhostSource::None).expect("opens");
    assert_eq!(view.clip_start_tick, 8 * BAR);
    assert_eq!(view.window_start_tick, 0);

    // ⚠ Review of 2026-09-25: a window that does NOT begin at the pattern's
    // start — the right half of a split, whose window begins where it was cut.
    // Source tick `s` is timeline tick `clip_start + s − window_start`, so the
    // second note (source 960) must sit exactly where that half begins.
    let id = wavelyne_project::ClipId::parse(&clip).expect("an id");
    let Some(split) = ops::split_clip(&project, id, 8 * BAR + 960) else {
        panic!("the split was refused");
    };
    let split = commit(&mut project, split, 4);
    let right = split
        .edits
        .iter()
        .find_map(|edit| match &edit.target {
            wavelyne_project::op::Target::Clip { id: other } if *other != id => {
                Some(other.to_string())
            }
            _ => None,
        })
        .expect("the split made a right half");
    let tail = editor::view(&project, &right, &GhostSource::None).expect("opens");
    assert_eq!(tail.window_start_tick, 960);
    assert_eq!(tail.window_length_ticks, BAR - 960);
    assert_eq!(tail.clip_start_tick, 8 * BAR + 960);
    let second = tail
        .notes
        .iter()
        .find(|note| note.pitch == 64)
        .expect("the second note is in the window");
    assert_eq!(
        tail.clip_start_tick + second.start_tick - tail.window_start_tick,
        8 * BAR + 960,
        "the source-to-timeline rule does not put the note where it plays"
    );
}

#[test]
fn the_audio_view_carries_the_offset_a_trim_left() {
    // ⛔ IB3 — the audio editor's trims add to this; a panel with no arrangement
    // loaded used to read zero and slide the audio.
    let mut project = Project::new(AuthorId::nil(), "Audio", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    let source = wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "Take".to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000 * 8,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let op = commit(
        &mut project,
        ops::import_audio(source, track_id, 0, 2 * BAR, "Take"),
        2,
    );
    let clip = clip_of(&op);
    let id = wavelyne_project::ClipId::parse(&clip).expect("an id");
    // ⚠ A split leaves the right half with an offset of exactly where it was cut.
    let Some(split) = ops::split_clip(&project, id, 960) else {
        panic!("the split was refused");
    };
    let split = commit(&mut project, split, 3);
    let right = split
        .edits
        .iter()
        .find_map(|edit| match &edit.target {
            wavelyne_project::op::Target::Clip { id: made } if *made != id => {
                Some(made.to_string())
            }
            _ => None,
        })
        .expect("the split made a right half");
    let view = editor::audio_view(&project, &right, 48_000).expect("opens");
    assert_eq!(view.content_offset_ticks, 960);
}
