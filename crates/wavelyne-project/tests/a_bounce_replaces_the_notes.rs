//! ⛔⛔ **BOUNCING A MIDI CLIP TO AUDIO REPLACES IT** — OWNER-D3.
//!
//! ▶ Owner, 2026-09-16: *"can i have a button or something to automatically
//! change all midi clips that are selected into audio files all at once and only
//! change them back to their original midi clips with 'Undo'"*.
//!
//! # ⛔ TWO VERBS, AND THIS FILE IS ABOUT THE DIFFERENCE
//!
//! ⚠ `convert::midi_to_audio` puts the audio **beside** the notes and leaves
//! them — the right-click *Convert*, which a producer uses to audition a render.
//! ▶ `midi_to_audio_replacing` is what the owner asked for: *"change them INTO
//! audio files"*, with *"only change them back with Undo"* saying plainly that
//! the MIDI is expected to be gone until then.
//!
//! ⛔ **The ORDER inside the gesture is the part that would break silently.**
//! The placement is planned by reading the clip that is being replaced — where
//! it starts, how long it is, what it is called — so a removal that came first
//! would plan against a project that no longer had it.

use wavelyne_project::clip::ClipContent;
use wavelyne_project::convert::{midi_to_audio, midi_to_audio_replacing, Beside};
use wavelyne_project::pattern::{Pattern, PatternRow};
use wavelyne_project::project::Project;
use wavelyne_project::source::{AudioSource, MidiSource};
use wavelyne_project::sync::writes_a_place_twice;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSourceId, AuthorId, ClipId};

// ⚠ Workspace dependencies this test binary does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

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

/// A project with one placed MIDI clip.
fn session() -> (Project, ClipId) {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Bounce", 0);
    let track = Track::new(TrackKind::Midi, "Keys");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let mut pattern = MidiSource::empty("Verse", BAR);
    let source_id = pattern.id;
    let note = ops::note(author, 0, 480, 60, 100);
    pattern.notes.insert(note.id, note);
    commit(&mut project, ops::add_midi_source(pattern), 2);

    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, source_id, BAR * 2, BAR, "Verse 1"),
        3,
    );
    (project, clip_of(&placed))
}

/// A rendered file, as the command would hand one over.
fn rendered() -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: "Verse 1".to_owned(),
        path: Some("C:/renders/verse.wav".to_owned()),
        embedded: false,
        channels: 2,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

#[test]
fn the_midi_clip_is_gone_and_the_audio_is_there() {
    let (mut project, clip) = session();
    let gesture = match midi_to_audio_replacing(&project, clip, rendered(), Beside::NewTrack) {
        Ok(gesture) => gesture,
        Err(why) => panic!("the bounce was refused: {why:?}"),
    };
    commit(&mut project, gesture, 10);

    assert!(
        project.clip(clip).is_none(),
        "the MIDI clip is still there — this is the verb that replaces",
    );
    let audio = project
        .tracks()
        .iter()
        .flat_map(|track| project.clips_on(track.id))
        .filter(|each| matches!(each.content, ClipContent::Audio { .. }))
        .count();
    assert_eq!(audio, 1, "no audio clip was placed");
}

#[test]
fn the_audio_lands_where_the_notes_were() {
    // ⛔ **The clip is read to plan the placement**, so a removal planned first
    // would leave the audio at tick zero — two bars from where the producer had
    // their part. ⚠ That is exactly the kind of wrong that looks like a bug in
    // the render rather than in the edit order.
    let (mut project, clip) = session();
    let gesture = match midi_to_audio_replacing(&project, clip, rendered(), Beside::NewTrack) {
        Ok(gesture) => gesture,
        Err(why) => panic!("the bounce was refused: {why:?}"),
    };
    commit(&mut project, gesture, 10);

    let placed = project
        .tracks()
        .iter()
        .flat_map(|track| project.clips_on(track.id))
        .find(|each| matches!(each.content, ClipContent::Audio { .. }))
        .map(|each| (each.start_tick, each.length_ticks));
    assert_eq!(placed, Some((BAR * 2, BAR)));
}

#[test]
fn it_is_one_operation_so_one_undo_brings_the_notes_back() {
    // ▶ *"only change them back to their original midi clips with 'Undo'"* is a
    // promise about ONE press. ⚠ A gesture per half would make it two, and the
    // state in between — audio placed, MIDI still there — is a song that never
    // existed.
    let (project, clip) = session();
    let (kind, edits) = match midi_to_audio_replacing(&project, clip, rendered(), Beside::NewTrack)
    {
        Ok(gesture) => gesture,
        Err(why) => panic!("the bounce was refused: {why:?}"),
    };
    assert_eq!(kind, wavelyne_project::OpKind::AddClip);
    // ⚠ The track, the source, the clip and the removal — all in one list.
    assert!(edits.len() >= 3, "{edits:?}");
    assert!(
        matches!(
            edits.last().map(|edit| &edit.after),
            Some(wavelyne_project::op::Value::Absent)
        ),
        "the removal is not last, so the placement was planned against a project without the clip",
    );
}

#[test]
fn the_older_convert_still_leaves_the_notes_alone() {
    // ⛔⛔ **THE NEGATIVE CONTROL, AND IT GUARDS A FEATURE SOMEBODY ELSE USES.**
    // ▶ The right-click *Convert* has put the audio BESIDE the notes since
    // TASK-099A. If the two verbs ever collapsed into one, a producer
    // auditioning a render would find their MIDI deleted — with the only way
    // back being an undo they may not realise they need until much later.
    let (mut project, clip) = session();
    let gesture = match midi_to_audio(&project, clip, rendered(), Beside::NewTrack) {
        Ok(gesture) => gesture,
        Err(why) => panic!("the convert was refused: {why:?}"),
    };
    commit(&mut project, gesture, 10);

    assert!(
        project.clip(clip).is_some(),
        "the gentler verb deleted the producer's notes",
    );
}

#[test]
fn an_audio_clip_cannot_be_bounced() {
    // ⚠ There is nothing to render, and the refusal says so rather than writing
    // a file of silence.
    let (mut project, _) = session();
    let track = Track::new(TrackKind::Audio, "Take");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 20);
    let placed = commit(
        &mut project,
        ops::import_audio(rendered(), track_id, 0, BAR, "Take 1".to_owned()),
        21,
    );
    let audio_clip = clip_of(&placed);

    assert!(midi_to_audio_replacing(&project, audio_clip, rendered(), Beside::NewTrack).is_err());
}

#[test]
fn a_clip_that_is_not_there_is_refused_rather_than_ignored() {
    let (project, _) = session();
    assert!(
        midi_to_audio_replacing(&project, ClipId::new(), rendered(), Beside::NewTrack).is_err()
    );
}

/// ⛔⛔ **TWO CLIPS ONE PATTERN PLAYS, BOUNCED AT ONCE, WRITE THE PATTERN ONCE**
/// — final review of F1, 2026-09-25.
///
/// ▶ The bulk bounce planned `midi_to_audio_replacing` per clip against one
/// unchanged snapshot, so each clip's removal wrote the WHOLE pattern: the
/// second write named the first clip again, a row went on playing a clip that
/// had left, and in a room `Sync::publish` refused to send the operation at all
/// — the bounce applied here and reached nobody. ⚠ The command now plans the
/// audio per clip and ONE removal for all of them; this is that composition,
/// beside the old one as a control.
#[test]
fn two_clips_one_pattern_plays_are_bounced_in_one_write_to_it() {
    let author = AuthorId::nil();
    let mut project = Project::new(author, "Bounce", 0);
    let mut clips = Vec::new();
    let mut pattern = Pattern::new("Chorus");
    for (at, name) in [(1, "Keys"), (4, "Bass")] {
        let track = Track::new(TrackKind::Midi, name);
        let track_id = track.id;
        commit(&mut project, ops::add_track(track), at);
        let source = MidiSource::empty(name, BAR);
        let source_id = source.id;
        commit(&mut project, ops::add_midi_source(source), at + 1);
        let placed = commit(
            &mut project,
            ops::place_pattern(track_id, source_id, 0, BAR, name),
            at + 2,
        );
        let clip = clip_of(&placed);
        pattern.rows.push(PatternRow {
            track: track_id,
            clip: Some(clip),
            part: None,
            note: None,
        });
        clips.push(clip);
    }
    let pattern_id = pattern.id;
    commit(&mut project, ops::add_pattern(pattern), 7);

    // ⚠ The control: the old composition wrote the pattern twice.
    let mut old = Vec::new();
    for clip in &clips {
        match midi_to_audio_replacing(&project, *clip, rendered(), Beside::NewTrack) {
            Ok((_, edits)) => old.extend(edits),
            Err(refusal) => panic!("the bounce was refused: {refusal:?}"),
        }
    }
    assert!(
        writes_a_place_twice(&old),
        "the old composition no longer writes the pattern twice — this control is stale"
    );

    // ▶ What the command does now: the audio per clip, then one removal.
    let mut edits = Vec::new();
    for clip in &clips {
        match midi_to_audio(&project, *clip, rendered(), Beside::NewTrack) {
            Ok((_, share)) => edits.extend(share),
            Err(refusal) => panic!("the bounce was refused: {refusal:?}"),
        }
    }
    edits.extend(ops::remove_clips_from(&project, &clips).1);
    assert!(
        !writes_a_place_twice(&edits),
        "the bounce writes one place twice, and a room refuses to send it"
    );

    commit(&mut project, (wavelyne_project::OpKind::AddClip, edits), 8);
    for clip in &clips {
        assert!(project.clip(*clip).is_none(), "a bounced MIDI clip stayed");
    }
    let Some(after) = project.pattern(pattern_id) else {
        panic!("the pattern went with the clips");
    };
    assert!(
        after.rows.iter().all(|row| row.clip.is_none()),
        "a pattern row still plays a bounced clip: {after:?}"
    );
}
