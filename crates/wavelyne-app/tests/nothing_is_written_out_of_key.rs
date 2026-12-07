//! ⛔⛔ **SCALE LOCK** — B5-9.
//!
//! ▶ Owner, 2026-09-16: *"can i have an option to have end users only be able to
//! play in keys with their midi keyboard or by drawing them in only within the
//! scale that they are in so that way they never get out of key or scale?"*
//!
//! # ⛔⛔ THE TWO THINGS THIS FILE IS ACTUALLY DEFENDING
//!
//! 1. ⛔ **THE DRUM-KIT EXEMPTION.** On a kit a pitch is a **voice**. A lock
//!    that reached one would snap pitch 38 — the snare — to whatever the nearest
//!    degree of the scale is, silencing the lane a producer was writing and
//!    putting a second kick where their snare was. ▶ It is the one way this
//!    feature could ruin a session rather than merely annoy somebody, and it is
//!    invisible to every other test in the tree.
//! 2. ⛔ **EVERY DOOR THIS LOCK CLAIMS, AND NO MORE.** A drawn note is the door
//!    anybody would remember; a *dragged* note, a *duplicated* note, every
//!    transform and a *recorded* take are four more, and a lock that caught
//!    only the first is the same hole with a different gesture.
//!
//!    ⛔⛔ **This header used to name the duplicated note and test nothing.**
//!    ▶ It was asserted in prose, `DuplicateNotes` did not ask `in_key` at all,
//!    and the gate was green. ⚠ There is a case for it now — and the doors the
//!    lock deliberately does **not** reach (a peer's operation, an imported
//!    `.mid`) are named in `Project::in_key`'s own documentation rather than
//!    quietly implied here.
//!
//! ⚠ **And the negative control is load-bearing here.** With the lock OFF
//! nothing may move at all: a "fix" that snapped unconditionally would pass
//! every positive assertion in this file.

use wavelyne_app::editor::{self, EditorEdit, NewNote, NotePitch};
use wavelyne_project::project::{Project, ProjectSettings, Scale, ScaleKind};
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, MidiSourceId, TrackId};

// ⚠ Workspace dependencies this test binary does not use.
use engine as _;
use freally_extract as _;
use freally_library as _;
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
use wavelyne_audio as _;
use wavelyne_dsp as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const BAR: u64 = 3840;

fn commit(
    project: &mut Project,
    gesture: (wavelyne_project::OpKind, Vec<wavelyne_project::Edit>),
    at: i64,
) -> wavelyne_project::op::Operation {
    match project.commit(gesture, at) {
        Ok(Some(op)) => op,
        other => panic!("the gesture did not commit: {other:?}"),
    }
}

fn clip_of(op: &wavelyne_project::op::Operation) -> ClipId {
    let found = op.edits.iter().find_map(|edit| match &edit.target {
        wavelyne_project::op::Target::Clip { id } => Some(*id),
        _ => None,
    });
    match found {
        Some(id) => id,
        None => panic!("the operation named no clip: {op:?}"),
    }
}

/// A session in C major with one track, one pattern and one placement.
///
/// ⚠ **C major on purpose**: the black keys are exactly the out-of-key pitches,
/// so an assertion reads as music rather than as arithmetic.
fn session(kit: bool, locked: bool) -> (Project, TrackId, MidiSourceId, ClipId) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Key", 0);

    let mut track = Track::new(TrackKind::Midi, "Part");
    track.drum_kit = kit;
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let pattern = MidiSource::empty("Verse", BAR);
    let source_id = pattern.id;
    commit(&mut project, ops::add_midi_source(pattern), 2);

    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, source_id, 0, BAR, "Verse 1"),
        3,
    );

    // ⚠ Built before the call, so the settings read does not overlap the
    // mutable borrow the commit takes.
    let settings = ProjectSettings {
        scale: Scale {
            root: 0,
            kind: ScaleKind::Major,
        },
        scale_lock: locked,
        ..project.settings().clone()
    };
    // ⚠ **Not `commit`**: `session(false, false)` writes the settings a new
    // project already has, so the model correctly answers `Ok(None)` — nothing
    // changed. A helper that panicked on that would be asserting about the
    // fixture rather than about the feature.
    match project.commit(ops::set_settings(settings), 4) {
        Ok(_) => {}
        Err(why) => panic!("the settings did not commit: {why:?}"),
    }
    (project, track_id, source_id, clip_of(&placed))
}

/// Applies an editor edit, or says why it refused.
fn apply(project: &mut Project, edit: &EditorEdit, at: i64) {
    let gesture = match editor::gesture(project, AuthorId::nil(), edit) {
        Ok(gesture) => gesture,
        Err(error) => panic!("the editor refused the edit: {error}"),
    };
    commit(project, gesture, at);
}

/// Draws one note and answers the pitch that landed.
fn drew(project: &mut Project, source: MidiSourceId, pitch: u8, at: i64) -> u8 {
    apply(
        project,
        &EditorEdit::AddNotes {
            source: source.to_string(),
            notes: vec![NewNote {
                start_tick: 0,
                length_ticks: 480,
                pitch,
                velocity: 100,
            }],
        },
        at,
    );
    let pattern = match project.midi_source(source) {
        Some(found) => found,
        None => panic!("the pattern is gone"),
    };
    match pattern.notes_in_time_order().last() {
        Some(note) => note.pitch,
        None => panic!("nothing was drawn"),
    }
}

#[test]
fn with_the_lock_off_a_black_key_stays_exactly_where_it_was_put() {
    // ⛔⛔ **THE NEGATIVE CONTROL, AND IT IS LOAD-BEARING.** ▶ Every positive
    // assertion below would pass on an implementation that snapped
    // unconditionally — which would take the accidentals out of every project in
    // the world the moment they updated.
    let (mut project, _, source, _) = session(false, false);
    for (n, pitch) in [61_u8, 63, 66, 68, 70].into_iter().enumerate() {
        let at = 10 + i64::try_from(n).unwrap_or(0);
        assert_eq!(drew(&mut project, source, pitch, at), pitch);
    }
}

#[test]
fn with_the_lock_on_a_drawn_note_lands_in_the_scale() {
    // ▶ *"or by drawing them in only within the scale that they are in"*.
    let (mut project, _, source, _) = session(false, true);
    let scale = project.settings().scale;
    for (n, pitch) in [61_u8, 63, 66, 68, 70].into_iter().enumerate() {
        let at = 10 + i64::try_from(n).unwrap_or(0);
        let landed = drew(&mut project, source, pitch, at);
        assert!(
            scale.contains(landed),
            "a note drawn at {pitch} landed on {landed}, which is out of key",
        );
    }
}

#[test]
fn an_in_key_note_is_not_moved_by_the_lock() {
    // ⚠ The other half: a lock that nudged notes that were already right would
    // be one a producer could feel fighting them.
    let (mut project, _, source, _) = session(false, true);
    for (n, pitch) in [60_u8, 62, 64, 65, 67, 69, 71].into_iter().enumerate() {
        let at = 10 + i64::try_from(n).unwrap_or(0);
        assert_eq!(drew(&mut project, source, pitch, at), pitch);
    }
}

#[test]
fn a_note_dragged_out_of_key_is_brought_back() {
    // ⛔ **The second door.** ▶ A lock that only caught newly drawn notes would
    // let a producer drag any note anywhere — the same hole with a different
    // gesture, and the one they would find within a minute.
    let (mut project, _, source, _) = session(false, true);
    apply(
        &mut project,
        &EditorEdit::AddNotes {
            source: source.to_string(),
            notes: vec![NewNote {
                start_tick: 0,
                length_ticks: 480,
                pitch: 60,
                velocity: 100,
            }],
        },
        10,
    );
    let id = match project
        .midi_source(source)
        .map(MidiSource::notes_in_time_order)
    {
        Some(notes) => match notes.first() {
            Some(note) => note.id,
            None => panic!("nothing was drawn"),
        },
        None => panic!("the pattern is gone"),
    };

    apply(
        &mut project,
        &EditorEdit::TransposeNotes {
            source: source.to_string(),
            pitches: vec![NotePitch {
                note: id.to_string(),
                // ⚠ C sharp — a black key in C major.
                pitch: 61,
            }],
        },
        11,
    );
    let landed = match project.midi_source(source).and_then(|p| p.notes.get(&id)) {
        Some(note) => note.pitch,
        None => panic!("the note is gone"),
    };
    assert!(
        project.settings().scale.contains(landed),
        "a note dragged to 61 stayed on {landed}, which is out of key",
    );
}

#[test]
fn a_drum_kits_voices_are_never_snapped() {
    // ⛔⛔ **THE ASSERTION THIS FILE EXISTS FOR.** ▶ On a kit a pitch is a
    // VOICE. Snapping pitch 38 — the snare — to the nearest degree of C major
    // would silence the lane the producer was writing and put a second kick
    // where their snare was. ⚠ It is the one way this feature could ruin a
    // session rather than merely annoy somebody.
    let (mut project, _, source, _) = session(true, true);
    // ⚠ The General MIDI drum map, which is nearly all out of C major:
    // 35 acoustic kick, 37 side stick, 39 hand clap, 42 closed hat, 44 pedal
    // hat, 46 open hat.
    for (n, voice) in [35_u8, 37, 39, 42, 44, 46].into_iter().enumerate() {
        let at = 10 + i64::try_from(n).unwrap_or(0);
        assert_eq!(
            drew(&mut project, source, voice, at),
            voice,
            "the lock moved a drum VOICE, which is not a note",
        );
    }
}

#[test]
fn the_rule_is_read_from_the_project_rather_than_taken_on_trust() {
    // ⛔⛔ **DERIVED, NEVER PASSED** — `[[lesson-consent-is-derived-not-passed]]`.
    // ▶ `Project::in_key` is the single door, so turning the setting off makes
    // every caller stop snapping without any of them being told. ⚠ Asserted
    // through the METHOD rather than through a gesture, because that is the
    // surface a future caller will reach for.
    let (mut project, track, _, _) = session(false, true);
    // ⚠ **62, not 60.** C sharp sits exactly between C and D, and
    // `nearest_in_scale` breaks that tie **upwards** — one rule rather than a
    // coin toss, so the same phrase transposed twice lands in the same place.
    // See `transform::nearest_in`.
    assert_eq!(project.in_key(track, 61), 62);

    let unlocked = ProjectSettings {
        scale_lock: false,
        ..project.settings().clone()
    };
    commit(&mut project, ops::set_settings(unlocked), 20);
    assert_eq!(project.in_key(track, 61), 61);
}

#[test]
fn a_track_that_is_not_there_is_not_a_reason_to_move_a_pitch() {
    // ⛔⛔ **FAIL SAFE, AND THIS CAUGHT A REAL ONE.** ▶ The first draft used
    // `is_some_and`, so a track the project does not hold was treated as
    // *"definitely not a kit"* and its pitches were snapped. ⚠ A missing track
    // is a race with a delete, a pattern with no placement, or a peer's
    // operation arriving before the track it names — and it might well be a
    // drum lane. Moving somebody's pitch on the strength of not knowing is the
    // wrong way round.
    let (project, _, _, _) = session(false, true);
    assert_eq!(project.in_key(TrackId::new(), 61), 61);
}

#[test]
fn the_lock_rounds_exactly_as_the_to_scale_transform_does() {
    // ⛔ **One rounding rule.** ▶ If these two ever disagreed, a note a producer
    // DREW and the same note after *Move to scale* would sit on different
    // degrees — which reads as the transform being broken rather than as two
    // rules.
    let (project, track, _, _) = session(false, true);
    let scale = project.settings().scale;
    for pitch in 0..=127_u8 {
        // ⚠ A real, melodic track — the exemptions are asserted separately.
        assert_eq!(
            project.in_key(track, pitch),
            wavelyne_project::transform::nearest_in_scale(pitch, &scale),
            "the lock and the transform disagree about {pitch}",
        );
    }
}

#[test]
fn the_view_says_whether_the_lock_is_on() {
    // ⚠ The panel draws a control from this. A view that did not carry it would
    // leave the toolbar holding its own opinion about a project setting — the
    // defect Build Philosophy § 5 is written against.
    let (mut project, _, _, clip) = session(false, true);
    let open = match editor::view(&project, &clip.to_string(), &editor::GhostSource::None) {
        Ok(view) => view,
        Err(why) => panic!("the clip did not open: {why}"),
    };
    assert!(open.scale_lock);

    apply(&mut project, &EditorEdit::SetScaleLock { on: false }, 20);
    let after = match editor::view(&project, &clip.to_string(), &editor::GhostSource::None) {
        Ok(view) => view,
        Err(why) => panic!("the clip did not open: {why}"),
    };
    assert!(!after.scale_lock);
    // ⚠ **And the scale it locks to survived the write.** The settings are one
    // entity, so a partial write would silently reset the key.
    assert_eq!(after.scale.root, 0);
}

#[test]
fn a_duplicated_note_lands_in_the_scale_too() {
    // ⛔⛔ **THE DOOR THIS FILE CLAIMED AND DID NOT CHECK.** ▶ `DuplicateNotes`
    // copies a note with `..note.clone()`, which is right for every field except
    // the one a producer has asked the product to control. ⚠ A note drawn before
    // the lock was turned on, then duplicated after, would put an out-of-key
    // note into a locked session — and the copy would look exactly like
    // something the producer had done on purpose.
    let (mut project, _, source, _) = session(false, false);

    // ⚠ Drawn with the lock OFF, so it really is out of key to begin with.
    assert_eq!(drew(&mut project, source, 61, 10), 61);
    let id = match project
        .midi_source(source)
        .map(MidiSource::notes_in_time_order)
    {
        Some(notes) => match notes.first() {
            Some(note) => note.id,
            None => panic!("nothing was drawn"),
        },
        None => panic!("the pattern is gone"),
    };

    let locked = ProjectSettings {
        scale_lock: true,
        ..project.settings().clone()
    };
    commit(&mut project, ops::set_settings(locked), 11);

    apply(
        &mut project,
        &EditorEdit::DuplicateNotes {
            source: source.to_string(),
            notes: vec![id.to_string()],
            offset_ticks: 960,
            pitches: None,
        },
        12,
    );

    let copy = match project.midi_source(source) {
        Some(found) => found
            .notes_in_time_order()
            .iter()
            .find(|note| note.id != id)
            .map(|note| note.pitch),
        None => panic!("the pattern is gone"),
    };
    assert_eq!(copy, Some(62), "the copy kept an out-of-key pitch");
    // ⚠ **And the ORIGINAL is untouched.** A lock that retroactively moved notes
    // a producer had already written would be one they could not trust.
    let original = project
        .midi_source(source)
        .and_then(|found| found.notes.get(&id))
        .map(|note| note.pitch);
    assert_eq!(original, Some(61));
}
