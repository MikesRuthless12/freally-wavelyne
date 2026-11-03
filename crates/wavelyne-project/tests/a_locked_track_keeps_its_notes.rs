//! ⛔⛔ **A LOCKED TRACK'S NOTES AND CLIPS CANNOT BE CHANGED, ANYWHERE, UNTIL
//! IT IS UNLOCKED** — TASK-393A (owner, 2026-11-02, TASK-390: the sheet tray
//! chip's *Lock* "locks the track").
//!
//! ▶ The owner's sentence has three halves, and each is held here against the
//! model — `Project::commit` and `History`, the doors every gesture of this
//! machine's own, and its undo and redo, pass:
//!
//! 1. **Refused everywhere an edit starts** — every note edit (the piano roll,
//!    the drum grid, the rack's steps), every clip edit (place, move, trim,
//!    split, delete, copy, transpose, make unique), a rack row's part, a
//!    removal of the whole track and an undo that would reach into it. Each
//!    refusal is `ApplyError::Locked`, which names the track: said, never
//!    silent. ⛔⛔ R1, the M4 code review (398.2): **a peer's edit is
//!    admitted**, because it was asked where it started — on the peer, whose
//!    own UI refuses it once the lock arrives — and refusing it here as well
//!    split the room for good.
//! 2. **Until it is unlocked** — the same edits land again the moment it is.
//! 3. **The lock is the track's** — saved with the project, one undo press,
//!    carried to a room's peers — and it leaves the mix free: the name, the
//!    colour, the fader, the pan, mute, solo and the strip's knobs.

use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, ClipId, MidiSourceId, NoteId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{OpKind, Operation, TrackField};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::pattern::{Pattern, PatternRow};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::source::{CcPoint, MidiSource};
use wavelyne_project::sync::{Permissions, Sync, SyncError, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{StripFxField, Track};
use wavelyne_project::{file, ApplyError, Target, TrackKind, Value};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3840;

fn commit(project: &mut Project, gesture: Gesture, at: i64) -> Operation {
    match project.commit(gesture, at) {
        Ok(Some(operation)) => operation,
        other => panic!("the gesture did not land: {other:?}"),
    }
}

/// The id of the clip an operation added.
fn added_clip(operation: &Operation) -> ClipId {
    for edit in &operation.edits {
        if let Value::Clip(clip) = &edit.after {
            return clip.id;
        }
    }
    panic!("the operation carried no clip");
}

/// ⚠ A song: a Bass part (its pattern placed once), a Keys part, and a Vocal.
struct Song {
    project: Project,
    history: History,
    author: AuthorId,
    bass: TrackId,
    keys: TrackId,
    vocal: TrackId,
    /// The Bass's notes.
    line: MidiSourceId,
    /// The one note in them.
    note: NoteId,
    /// Where the Bass's notes sit on the timeline.
    clip: ClipId,
    /// The Keys' notes, and their clip.
    chords: MidiSourceId,
    keys_clip: ClipId,
}

fn a_song() -> Song {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Locks", 0);
    let mut history = History::new();
    let bass = Track::new(TrackKind::Midi, "Bass");
    let keys = Track::new(TrackKind::Midi, "Keys");
    let vocal = Track::new(TrackKind::Audio, "Vocal");
    let (bass_id, keys_id, vocal_id) = (bass.id, keys.id, vocal.id);
    for (at, track) in [bass, keys, vocal].into_iter().enumerate() {
        #[allow(clippy::cast_possible_wrap)]
        history.observe(&commit(&mut project, ops::add_track(track), at as i64 + 1));
    }

    let line = MidiSource::empty("Bass line", BAR);
    let line_id = line.id;
    history.observe(&commit(&mut project, ops::add_midi_source(line), 10));
    let note = ops::note(author, 0, 240, 36, 100);
    let note_id = note.id;
    history.observe(&commit(
        &mut project,
        ops::add_notes(line_id, vec![note]),
        11,
    ));
    let placed = commit(
        &mut project,
        ops::place_pattern(bass_id, line_id, 0, BAR, "Bass line"),
        12,
    );
    let clip = added_clip(&placed);
    history.observe(&placed);

    let chords = MidiSource::empty("Chords", BAR);
    let chords_id = chords.id;
    history.observe(&commit(&mut project, ops::add_midi_source(chords), 13));
    let placed = commit(
        &mut project,
        ops::place_pattern(keys_id, chords_id, 0, BAR, "Chords"),
        14,
    );
    let keys_clip = added_clip(&placed);
    history.observe(&placed);

    Song {
        project,
        history,
        author,
        bass: bass_id,
        keys: keys_id,
        vocal: vocal_id,
        line: line_id,
        note: note_id,
        clip,
        chords: chords_id,
        keys_clip,
    }
}

impl Song {
    fn lock(&mut self, track: TrackId, locked: bool) {
        let operation = commit(&mut self.project, ops::set_track_locked(track, locked), 20);
        self.history.observe(&operation);
    }

    fn locked(&self, track: TrackId) -> bool {
        match self.project.track(track) {
            Some(held) => held.locked,
            None => panic!("the track went away"),
        }
    }
}

/// ⛔ **Refused, AS LOCKED, naming the track — and nothing recorded.**
fn refused(project: &mut Project, gesture: Gesture, what: &str) {
    let before = project.log().operations().len();
    let snapshot = project.clone();
    match project.commit(gesture, 100) {
        Err(ApplyError::Locked { name, .. }) => {
            assert_eq!(name, "Bass", "{what}: the refusal named the wrong track");
        }
        other => panic!("⛔⛔ {what} on a locked track was not refused as locked: {other:?}"),
    }
    assert_eq!(
        project.log().operations().len(),
        before,
        "{what}: a refusal was logged"
    );
    assert!(
        project.tracks() == snapshot.tracks()
            && project.clip_count() == snapshot.clip_count()
            && project.midi_sources().eq(snapshot.midi_sources()),
        "{what}: a refusal changed the project"
    );
}

/// ✅ Lands.
fn lands(project: &mut Project, gesture: Gesture, what: &str) -> Operation {
    match project.commit(gesture, 200) {
        Ok(Some(operation)) => operation,
        other => panic!("{what} did not land: {other:?}"),
    }
}

/// ⛔⛔ **EVERY NOTE EDIT ON A LOCKED TRACK IS REFUSED, AND SAID.** The piano
/// roll's and the drum grid's gestures all reach the notes through these.
#[test]
fn every_note_edit_on_a_locked_track_is_refused_and_named() {
    let mut song = a_song();
    song.lock(song.bass, true);
    assert!(song.locked(song.bass));

    let (line, note, author) = (song.line, song.note, song.author);
    let p = &mut song.project;
    refused(
        p,
        ops::add_notes(line, vec![ops::note(author, 480, 240, 38, 90)]),
        "drawing a note",
    );
    refused(p, ops::move_notes(line, &[(note, 960)]), "moving a note");
    refused(p, ops::remove_notes(line, &[note]), "deleting a note");
    refused(
        p,
        ops::transpose_notes(line, &[(note, 40)]),
        "transposing a note",
    );
    refused(p, ops::set_velocities(line, &[(note, 30)]), "a velocity");
    refused(
        p,
        ops::write_notes(line, vec![ops::note(author, 0, 120, 36, 100)]),
        "a paste over the notes",
    );
    refused(
        p,
        ops::set_cc_lane(line, 1, vec![CcPoint { tick: 0, value: 64 }]),
        "a controller lane",
    );
    refused(p, ops::set_pattern_swing(line, 20), "the drum grid's swing");
    refused(
        p,
        ops::rename_midi_source(line, "Other"),
        "renaming the notes",
    );

    // ⛔⛔ R6, the M4 code review (398.2): and what the page is handed is a
    // catalog key and the track's name — the score bridge's `{ key, args }` —
    // which it says in the producer's language, never an English sentence.
    let said = ApplyError::Locked {
        track: song.bass,
        name: "Bass".to_owned(),
    }
    .to_string();
    assert_eq!(
        said, r#"{"key":"trackLock.refused","args":{"name":"Bass"}}"#,
        "⛔⛔ the lock's refusal is not the key the page translates"
    );
    // ⚠ A name is a value, escaped as one, whatever a producer typed.
    let odd = "Bass \"808\" \\ ♯ 🎸";
    let said = ApplyError::locked(song.bass, odd).to_string();
    let read: serde_json::Value = match serde_json::from_str(&said) {
        Ok(read) => read,
        Err(error) => panic!("⛔⛔ the refusal is not the shape the page reads ({error}): {said}"),
    };
    assert_eq!(
        read,
        serde_json::json!({ "key": "trackLock.refused", "args": { "name": odd } })
    );
}

/// ⛔⛔ **EVERY CLIP EDIT ON A LOCKED TRACK IS REFUSED** — the arrangement's
/// place, move, trim, split, delete, copy, transpose, rename, gain, mute and
/// make-unique; a clip dragged ONTO it; and the track's own removal.
#[test]
fn every_clip_edit_on_a_locked_track_is_refused() {
    let mut song = a_song();
    song.lock(song.bass, true);
    let (bass, keys, clip, keys_clip, line) =
        (song.bass, song.keys, song.clip, song.keys_clip, song.line);
    let p = &mut song.project;

    let moved = ops::move_clips_to(p, &[(clip, bass, BAR)]);
    refused(p, moved, "moving a clip along the track");
    let away = ops::move_clips_to(p, &[(clip, keys, BAR)]);
    refused(p, away, "moving a clip off the track");
    let onto = ops::move_clips_to(p, &[(keys_clip, bass, BAR)]);
    refused(p, onto, "dragging a clip ONTO the track");
    let copy = ops::duplicate_clips(p, &[(keys_clip, bass, BAR)]);
    refused(p, copy, "copying a clip onto the track");
    refused(
        p,
        ops::place_pattern(bass, line, BAR, BAR, "Again"),
        "placing a pattern on the track",
    );
    let trim = ops::trim_clip(p, clip, 0, BAR / 2, 0);
    refused(p, trim, "trimming a clip");
    let Some(split) = ops::split_clip(p, clip, BAR / 2) else {
        panic!("the split falls inside the clip");
    };
    refused(p, split, "splitting a clip");
    let remove = ops::remove_clips_from(p, &[clip]);
    refused(p, remove, "deleting a clip");
    refused(p, ops::transpose_clip(clip, 5), "transposing a clip");
    refused(p, ops::rename_clip(clip, "Renamed"), "renaming a clip");
    refused(p, ops::set_clip_gain(clip, -6.0), "a clip's gain");
    refused(p, ops::set_clip_muted(clip, true), "muting a clip");
    let Some(unique) = ops::make_clip_unique(p, clip) else {
        panic!("a MIDI clip can be made unique");
    };
    refused(p, unique, "making a clip unique");
    let gone = ops::remove_track(p, bass);
    refused(p, gone, "deleting the locked track, with its clip");

    // ⚠ A take recorded into an audio track is a clip on it, and refused too.
    let vocal = song.vocal;
    song.lock(vocal, true);
    let take = ops::add_clip(ops::blank_clip(vocal, 0, BAR, "Take"));
    let before = song.project.log().operations().len();
    assert!(
        matches!(
            song.project.commit(take, 101),
            Err(ApplyError::Locked { .. })
        ),
        "a take recorded into a locked audio track landed"
    );
    assert_eq!(song.project.log().operations().len(), before);
}

/// A render a conversion would bring.
fn rendered() -> wavelyne_project::AudioSource {
    wavelyne_project::AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "Rendered".to_owned(),
        path: None,
        embedded: true,
        channels: 2,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

/// ⛔⛔ **A CONVERSION INTO A LOCKED TRACK, OR ONE THAT TAKES A LOCKED TRACK'S
/// CLIP AWAY, IS REFUSED** — the arrangement's *Convert* and the bulk bounce.
/// ⚠ One that only READS a locked track's clip and lands beside it elsewhere
/// changes nothing on it, and lands.
#[test]
fn a_conversion_into_or_over_a_locked_track_is_refused() {
    use wavelyne_project::convert::{midi_to_audio, midi_to_audio_replacing, Beside};
    let mut song = a_song();
    let (bass, vocal, clip, keys_clip) = (song.bass, song.vocal, song.clip, song.keys_clip);
    song.lock(bass, true);
    song.lock(vocal, true);
    let p = &mut song.project;

    let Ok(over) = midi_to_audio_replacing(p, clip, rendered(), Beside::NewTrack) else {
        panic!("the bounce plans");
    };
    refused(
        p,
        over,
        "bouncing the locked track's clip into audio in its place",
    );
    let Ok(into) = midi_to_audio(p, keys_clip, rendered(), Beside::Track(vocal)) else {
        panic!("the conversion plans");
    };
    match p.commit(into, 101) {
        Err(ApplyError::Locked { name, .. }) => assert_eq!(name, "Vocal"),
        other => panic!("⛔⛔ a conversion landed on a locked track: {other:?}"),
    }
    let Ok(beside) = midi_to_audio(p, clip, rendered(), Beside::NewTrack) else {
        panic!("the conversion plans");
    };
    lands(
        p,
        beside,
        "the locked track's clip converted onto a new track",
    );
}

/// ⛔ **The lock guards the music, not the mix.** Everything else about the
/// track — and every other track — stays free.
#[test]
fn the_lock_leaves_the_mix_and_the_other_tracks_free() {
    let mut song = a_song();
    song.lock(song.bass, true);
    let (bass, keys, clip, chords, author) =
        (song.bass, song.keys, song.clip, song.chords, song.author);
    let p = &mut song.project;

    lands(
        p,
        ops::rename_track(bass, "Sub"),
        "renaming the locked track",
    );
    lands(p, ops::set_track_color(bass, 0x00aa_3300), "recolouring it");
    lands(p, ops::set_track_gain(bass, -6.0), "its fader");
    lands(p, ops::set_track_pan(bass, 0.25), "its pan");
    lands(
        p,
        ops::set_track_flag(bass, TrackField::Muted, true),
        "its mute",
    );
    lands(
        p,
        ops::set_track_flag(bass, TrackField::Soloed, true),
        "its solo",
    );
    lands(
        p,
        ops::set_track_fx(bass, StripFxField::Room, 0.4),
        "a strip knob",
    );
    let Some(held) = p.track(bass).cloned() else {
        panic!("the track is there");
    };
    let mut taller = held;
    taller.height = 140;
    lands(p, ops::replace_track(taller), "a whole-track write");

    // ⚠ Another track's notes and clips are untouched by the lock.
    lands(
        p,
        ops::add_notes(chords, vec![ops::note(author, 0, 480, 60, 90)]),
        "the Keys' notes",
    );
    let nudge = ops::move_clips_to(p, &[(song.keys_clip, keys, BAR)]);
    lands(p, nudge, "the Keys' clip");
    // ⚠ And copying the locked track's clip to ANOTHER track changes nothing
    // on the locked one.
    let copy = ops::duplicate_clips(p, &[(clip, keys, 2 * BAR)]);
    lands(p, copy, "a copy of the locked clip onto the Keys");
    assert!(song.locked(bass), "a mix gesture took the lock off");
}

/// ⛔⛔ **A PATTERN TWO TRACKS PLAY IS LOCKED BY EITHER** — editing it would
/// change the locked track's notes, whichever clip the editor was opened on.
#[test]
fn notes_a_locked_track_plays_are_locked_wherever_they_are_edited() {
    let mut song = a_song();
    let (bass, keys, line, author) = (song.bass, song.keys, song.line, song.author);
    lands(
        &mut song.project,
        ops::place_pattern(keys, line, 2 * BAR, BAR, "Shared"),
        "the bass line placed on the Keys too",
    );
    song.lock(bass, true);
    refused(
        &mut song.project,
        ops::add_notes(line, vec![ops::note(author, 960, 240, 40, 90)]),
        "a note drawn through the Keys' placement of the Bass's notes",
    );
}

/// ⛔⛔ **THE RACK KEEPS A LOCKED ROW AS IT IS** — its steps (its part's
/// notes), its part, its note; and the pattern it is in cannot be deleted
/// from under it. Another row of the same pattern stays free.
#[test]
fn the_rack_keeps_a_locked_row_as_it_is() {
    let mut song = a_song();
    let (bass, keys, author) = (song.bass, song.keys, song.author);
    // ⚠ A row's part is notes nothing has placed yet — FL's channel data.
    let part = MidiSource::empty("Bass steps", BAR);
    let part_id = part.id;
    lands(&mut song.project, ops::add_midi_source(part), "the part");
    let mut pattern = Pattern::new("Groove");
    let mut row = PatternRow::new(bass);
    row.part = Some(part_id);
    pattern.rows.push(row);
    pattern.rows.push(PatternRow::new(keys));
    lands(
        &mut song.project,
        ops::add_pattern(pattern.clone()),
        "the pattern",
    );
    song.lock(bass, true);
    let p = &mut song.project;

    refused(
        p,
        ops::add_notes(part_id, vec![ops::note(author, 0, 240, 36, 100)]),
        "a step on the locked row (its part's notes)",
    );
    let mut renote = pattern.clone();
    renote.rows[0].note = Some(40);
    refused(p, ops::set_pattern(renote), "the locked row's note");
    let mut unparted = pattern.clone();
    unparted.rows[0].part = None;
    refused(p, ops::set_pattern(unparted), "the locked row's part");
    let mut dropped = pattern.clone();
    dropped.rows.remove(0);
    refused(p, ops::set_pattern(dropped), "taking the locked row out");
    refused(
        p,
        ops::remove_pattern(pattern.id),
        "deleting the pattern under it",
    );

    // ✅ The other row, the pattern's name and its rows' order stay free.
    let mut free = pattern.clone();
    free.rows[1].note = Some(64);
    free.name = "Groove 2".to_owned();
    lands(
        p,
        ops::set_pattern(free.clone()),
        "the Keys row and the name",
    );
    let mut swapped = free;
    swapped.rows.swap(0, 1);
    lands(p, ops::set_pattern(swapped), "the rows' order");
}

/// ⛔⛔ **UNLOCKED, EVERY EDIT LANDS AGAIN.**
#[test]
fn unlocking_allows_every_edit_again() {
    let mut song = a_song();
    song.lock(song.bass, true);
    let (bass, keys, line, note, clip, author) = (
        song.bass,
        song.keys,
        song.line,
        song.note,
        song.clip,
        song.author,
    );
    refused(
        &mut song.project,
        ops::move_notes(line, &[(note, 480)]),
        "moving a note while locked",
    );
    song.lock(bass, false);
    assert!(!song.locked(bass));
    let p = &mut song.project;
    lands(p, ops::move_notes(line, &[(note, 480)]), "moving a note");
    lands(
        p,
        ops::add_notes(line, vec![ops::note(author, 960, 240, 40, 90)]),
        "drawing a note",
    );
    let trim = ops::trim_clip(p, clip, 0, BAR / 2, 0);
    lands(p, trim, "trimming the clip");
    let away = ops::move_clips_to(p, &[(clip, keys, BAR)]);
    lands(p, away, "moving the clip to the Keys");
}

/// ⛔ **Locking is ONE press of undo, a click and never a drag.**
#[test]
fn a_lock_is_one_undo_step() {
    let mut song = a_song();
    let target = Target::TrackField {
        id: song.bass,
        field: TrackField::Locked,
    };
    assert!(
        !target.is_continuous(),
        "a lock would coalesce like a fader"
    );
    assert_eq!(ops::set_track_locked(song.bass, true).0, OpKind::EditTrack);
    let depth = song.history.undo_depth(song.author);
    song.lock(song.bass, true);
    assert_eq!(song.history.undo_depth(song.author), depth + 1);
    match song.history.undo(&mut song.project, song.author, 30) {
        Ok(Some(_)) => {}
        other => panic!("the lock did not undo: {other:?}"),
    }
    assert!(
        !song.locked(song.bass),
        "one press of undo did not unlock it"
    );
}

/// ⛔⛔ **AN UNDO CANNOT REACH INTO A LOCKED TRACK EITHER.** My note, then
/// somebody else's lock: my undo of the note is refused, and said — until the
/// track is unlocked.
#[test]
fn an_undo_cannot_reach_into_a_locked_track() {
    let mut song = a_song();
    let (bass, line, author) = (song.bass, song.line, song.author);
    let drawn = commit(
        &mut song.project,
        ops::add_notes(line, vec![ops::note(author, 480, 240, 38, 90)]),
        30,
    );
    song.history.observe(&drawn);
    let somebody = AuthorId::new();
    let lock = song
        .project
        .commit_as(somebody, ops::set_track_locked(bass, true), 31);
    assert!(
        matches!(lock, Ok(Some(_))),
        "the other author's lock: {lock:?}"
    );

    let before = song.project.midi_source(line).map(|held| held.notes.len());
    match song.history.undo(&mut song.project, author, 32) {
        Err(ApplyError::Locked { name, .. }) => assert_eq!(name, "Bass"),
        other => panic!("⛔⛔ an undo reached into a locked track: {other:?}"),
    }
    assert_eq!(
        song.project.midi_source(line).map(|held| held.notes.len()),
        before,
        "the refused undo took the note away"
    );

    let unlock = song
        .project
        .commit_as(somebody, ops::set_track_locked(bass, false), 33);
    assert!(matches!(unlock, Ok(Some(_))));
    match song.history.undo(&mut song.project, author, 34) {
        Ok(Some(_)) => {}
        other => panic!("unlocked, the undo still did not land: {other:?}"),
    }
}

/// ⛔⛔ **THE LOCK IS SAVED WITH THE PROJECT AND COMES BACK** — and a file
/// written before it opens with every track unlocked, and says nothing.
#[test]
fn the_lock_is_saved_and_reopened() {
    let mut song = a_song();
    song.lock(song.bass, true);
    let bytes = file::to_bytes(&song.project, &serde_json::Map::new());
    let opened = match file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("the saved project did not reopen: {error}"),
    };
    let held = |project: &Project, id: TrackId| project.track(id).map(|track| track.locked);
    assert_eq!(
        held(&opened.project, song.bass),
        Some(true),
        "the lock was lost"
    );
    assert_eq!(held(&opened.project, song.keys), Some(false));
    // ⚠ And the reopened lock still refuses.
    let mut reopened = opened.project;
    refused(
        &mut reopened,
        ops::move_notes(song.line, &[(song.note, 480)]),
        "a note on the reopened locked track",
    );

    // ⚠ A file from before the lock: no `locked` key on any track.
    let mut manifest: serde_json::Value = match serde_json::from_slice(&file::manifest::write(
        &song.project,
        &serde_json::Map::new(),
    )) {
        Ok(value) => value,
        Err(error) => panic!("the manifest is JSON: {error}"),
    };
    let mut removed = 0;
    if let Some(tracks) = manifest.get_mut("tracks").and_then(|v| v.as_object_mut()) {
        for track in tracks.values_mut() {
            if track
                .as_object_mut()
                .and_then(|t| t.remove("locked"))
                .is_some()
            {
                removed += 1;
            }
        }
    }
    assert_eq!(
        removed, 3,
        "the manifest did not carry `locked` on each track"
    );
    let bytes = serde_json::to_vec(&manifest).unwrap_or_default();
    let old = match file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ a project from before the lock did not open: {error}"),
    };
    assert!(old.repairs.is_empty(), "an honest old file was repaired");
    assert_eq!(held(&old.project, song.bass), Some(false));
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The room
// ─────────────────────────────────────────────────────────────────────────────

struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
}

impl Machine {
    fn from(base: &Project) -> Self {
        let me = AuthorId::new();
        let mut project = base.clone();
        project.reauthor(me);
        let mut sync = Sync::new();
        for operation in project.log().operations() {
            sync.wrote(operation);
        }
        Self { project, sync, me }
    }

    fn commit(&mut self, gesture: Gesture) -> Result<Operation, ApplyError> {
        match self.project.commit(gesture, 1) {
            Ok(Some(operation)) => {
                self.sync.wrote(&operation);
                Ok(operation)
            }
            Ok(None) => panic!("the gesture changed nothing"),
            Err(error) => Err(error),
        }
    }

    /// A peer's operation arriving on the wire, as `Session::admit` takes it.
    fn receive(&mut self, operation: &Operation, from: &PeerId) -> Result<(), SyncError> {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
        let battle = Battle::default();
        let clock = self.project.log().lamport();
        let verdict = self.sync.admit(
            &raw,
            from,
            self.me,
            clock,
            Permissions {
                grants: &grants,
                tracks: &self.project,
                battle: &battle,
                clips: &self.project,
            },
        )?;
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                panic!("an admitted operation would not apply: {error}");
            }
        }
        Ok(())
    }
}

/// ⛔ **The project, less what legitimately differs between machines** — the
/// log (its order IS the arrival order) and the modified stamp, as
/// `every_arrival_order_converges.rs` reads it.
fn state(project: &Project) -> serde_json::Value {
    let Ok(mut value) = serde_json::to_value(project) else {
        panic!("a project serialises");
    };
    if let Some(object) = value.as_object_mut() {
        object.remove("log");
        object.remove("modifiedAt");
    }
    value
}

/// Where the Bass's one note starts on `project`.
fn note_at(project: &Project, line: MidiSourceId, note: NoteId) -> Option<u64> {
    project
        .midi_source(line)
        .and_then(|held| held.notes.get(&note))
        .map(|held| held.start_tick)
}

/// ⛔⛔ **THE LOCK CROSSES A ROOM, AND EVERY MACHINE ENDS THE SAME** — R1, the
/// M4 code review (398.2, 2026-11-02).
///
/// ▶ The lock is enforced where an edit STARTS: this machine's own gestures,
/// and its own undo and redo of them. ⚠ It used to be asked of a peer's
/// operation too, against THIS machine's lock — so Ben's note, moved before he
/// heard of Ana's lock, landed on his machine and was refused on hers, for
/// good: no last-writer-wins can mend an operation one machine never took (the
/// divergence CRB5/S1 removed for battles). ✅ Admitted everywhere, the room
/// converges; Ben's own UI refuses him once the lock reaches him; and a
/// journal replay of Ana's log lands what she admitted.
#[test]
fn a_lock_crosses_a_room_and_every_machine_ends_the_same() {
    let song = a_song();
    let (bass, line, note) = (song.bass, song.line, song.note);
    let base = song.project.clone();
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));

    // Ben moves a note before he has heard of any lock; Ana locks the Bass.
    let moved = match ben.commit(ops::move_notes(line, &[(note, 960)])) {
        Ok(operation) => operation,
        Err(error) => panic!("Ben's own note did not land: {error}"),
    };
    let lock = match ana.commit(ops::set_track_locked(bass, true)) {
        Ok(operation) => operation,
        Err(error) => panic!("Ana's lock did not land: {error}"),
    };

    // ⛔ The lock reaches Ben.
    if let Err(error) = ben.receive(&lock, &from_ana) {
        panic!("Ana's lock was refused on Ben's machine: {error}");
    }
    assert_eq!(
        ben.project.track(bass).map(|track| track.locked),
        Some(true),
        "the lock did not cross the room"
    );
    // ⛔ And Ben, now, is refused locally, as a lock that names the track.
    match ben.commit(ops::move_notes(line, &[(note, 0)])) {
        Err(ApplyError::Locked { name, .. }) => assert_eq!(name, "Bass"),
        other => panic!("⛔⛔ Ben edited a track the room had locked: {other:?}"),
    }

    // ⛔⛔ Ben's note, arriving after the lock, is admitted on Ana's machine —
    // it was asked where it started, on Ben's, before he heard of the lock.
    if let Err(error) = ana.receive(&moved, &from_ben) {
        panic!(
            "⛔⛔ a peer's edit made before it heard of the lock was refused here, \
             and kept there — the room split: {error}"
        );
    }
    assert_eq!(note_at(&ana.project, line, note), Some(960));
    assert_eq!(note_at(&ben.project, line, note), Some(960));
    assert!(
        state(&ana.project) == state(&ben.project),
        "⛔⛔ the room split over a lock"
    );

    // ⛔ Ana's own edit is still refused, and said.
    match ana.commit(ops::move_notes(line, &[(note, 0)])) {
        Err(ApplyError::Locked { name, .. }) => assert_eq!(name, "Bass"),
        other => panic!("⛔⛔ Ana edited her own locked track: {other:?}"),
    }

    // ⛔ And a journal replay of Ana's session — her log after the file,
    // accepted in order onto it, as `journal::recover` does — lands what she
    // admitted: the lock, then Ben's note.
    let mut replayed = base.clone();
    for operation in ana.project.log().operations().iter().skip(base.log().len()) {
        if let Err(error) = replayed.accept(operation) {
            panic!("⛔⛔ a replay refused what this machine admitted: {error}");
        }
    }
    assert!(
        state(&replayed) == state(&ana.project),
        "⛔⛔ a journal replay did not reproduce what was admitted"
    );
}
