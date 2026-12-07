//! ⛔⛔ **WHAT THE ROLL SOUNDS WHEN A NOTE IS PRESSED** — B5-7.
//!
//! ▶ Owner, 2026-09-16: *"when you click a 'midi note' in the piano roll that it
//! plays that clip until you let up or until the end of the note if you hold on
//! to it with left click after it has already been drawn in"*.
//!
//! # ⛔ THE HALF THAT COULD ONLY BE WRONG HERE
//!
//! ⚠ `audition.test.ts` next door owns the four ways a press ENDS. This file
//! owns the two things only the model can answer, and both are silently wrong
//! if guessed:
//!
//! 1. ⛔ **Which pitch actually sounds** — the clip's `transpose_semis` is on
//!    the placement, so a clip sitting a fifth up sounds a fifth up. A preview
//!    at the written pitch would be a demonstration of something nobody hears.
//! 2. ⛔⛔ **How long the note is, in MILLISECONDS** — which needs the tempo map
//!    at the clip's own position. ▶ A page that multiplied ticks by one BPM
//!    would be a second opinion about where a tick falls, and would be wrong for
//!    every project with a tempo change in it.

use wavelyne_app::editor::{self, MAX_AUDITION_MS};
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AuthorId, ClipId, NoteId};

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

/// A project at 120 bpm with one clip holding one note.
///
/// ⚠ **120 bpm makes the arithmetic legible**: a quarter note is 500 ms, so a
/// wrong answer reads as a wrong number rather than as a rounding argument.
fn session(length_ticks: u64, velocity: u8) -> (Project, ClipId, NoteId) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Roll", 0);

    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let mut pattern = MidiSource::empty("Verse", BAR);
    let source_id = pattern.id;
    let note = ops::note(author, 0, length_ticks, 60, velocity);
    let note_id = note.id;
    pattern.notes.insert(note.id, note);
    commit(&mut project, ops::add_midi_source(pattern), 2);

    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, source_id, 0, BAR, "Verse 1"),
        3,
    );
    (project, clip_of(&placed), note_id)
}

/// The audition, or a panic saying which piece was missing.
fn audition(project: &Project, clip: ClipId, note: NoteId) -> editor::Auditioned {
    match editor::audition(project, &clip.to_string(), &note.to_string()) {
        Some(sounding) => sounding,
        None => panic!("the roll would have made no sound"),
    }
}

#[test]
fn a_quarter_note_at_120_holds_for_half_a_second() {
    // ⛔⛔ **THE TEMPO MAP IS WHY THIS LIVES IN RUST.** 960 ticks is a quarter
    // note; at 120 bpm that is exactly 500 ms.
    let (project, clip, note) = session(960, 100);
    assert_eq!(audition(&project, clip, note).hold_ms, 500);
}

#[test]
fn the_same_note_in_a_slower_session_holds_for_longer() {
    // ⛔ **The half that proves the map is being READ**, not a constant. ▶ At
    // 60 bpm the same quarter note is a whole second — an implementation that
    // hard-coded 120, or that divided ticks by a fixed number, passes the test
    // above and fails this one.
    let (mut project, clip, note) = session(960, 100);
    commit(&mut project, ops::set_tempo(60.0), 10);
    assert_eq!(audition(&project, clip, note).hold_ms, 1_000);
}

#[test]
fn it_sounds_at_the_pitch_the_placement_plays() {
    // ⛔ **`transpose_semis` is on the PLACEMENT.** A preview at the written
    // pitch is a demonstration of something nobody hears.
    let (mut project, clip, note) = session(960, 100);
    assert_eq!(audition(&project, clip, note).pitch, 60);

    commit(&mut project, ops::transpose_clip(clip, 7), 10);
    assert_eq!(audition(&project, clip, note).pitch, 67);
}

#[test]
fn a_note_transposed_off_the_keyboard_makes_no_sound_rather_than_wrapping() {
    // ⚠ The same rule `playback` and the ghosts follow: a note that wrapped
    // from 127 to 0 is a bass note where a cymbal was.
    let (mut project, clip, note) = session(960, 100);
    commit(&mut project, ops::transpose_clip(clip, 96), 10);
    assert!(editor::audition(&project, &clip.to_string(), &note.to_string()).is_none());
}

#[test]
fn it_strikes_at_the_velocity_the_producer_wrote() {
    // ⛔ **Never a roll of B5-3's deviation.** An audition answers *"what did I
    // put here"*, and a preview that came back different every press would be
    // useless for the one job it has.
    let (project, clip, note) = session(960, 42);
    let heard: Vec<u8> = (0..16)
        .map(|_| audition(&project, clip, note).velocity)
        .collect();
    assert_eq!(heard, vec![42_u8; 16]);
}

#[test]
fn a_very_long_note_is_capped_rather_than_droning() {
    // ⚠ **A safety net, not a musical decision.** The roll captures the
    // pointer, so the release normally arrives — but a window that loses focus
    // mid-press can swallow it, and a whole note in a slow session is minutes of
    // drone with no obvious way to stop it.
    let (mut project, clip, note) = session(BAR * 64, 100);
    commit(&mut project, ops::set_tempo(30.0), 10);
    assert_eq!(audition(&project, clip, note).hold_ms, MAX_AUDITION_MS);
}

#[test]
fn a_note_of_no_length_still_sounds_for_a_moment() {
    // ⚠ A hold of zero is a note-on and a note-off in the same frame, which a
    // producer hears as a click rather than as a note.
    let (project, clip, note) = session(1, 100);
    assert!(audition(&project, clip, note).hold_ms >= 1);
}

#[test]
fn a_note_that_is_not_there_makes_no_sound_and_no_refusal() {
    // ⛔ Every one of these is a race with the producer's own editing — a note
    // deleted between the press and the lookup — rather than something to
    // refuse out loud.
    let (project, clip, _) = session(960, 100);
    assert!(editor::audition(&project, &clip.to_string(), &NoteId::new().to_string()).is_none());
    assert!(editor::audition(&project, &ClipId::new().to_string(), "nonsense").is_none());
    assert!(editor::audition(&project, "not-a-clip", "not-a-note").is_none());
}
