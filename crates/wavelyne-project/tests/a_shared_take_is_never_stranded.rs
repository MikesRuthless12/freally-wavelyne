//! ⛔⛔ **DELETING A TAKE NEVER STRANDS ANOTHER CLIP THAT PLAYS ITS AUDIO** —
//! CRPA12, RC review of 2026-09-24.
//!
//! ▶ `ops::delete_take` removes the take's `AudioSource` when nothing else plays
//! it — and it counted the other users **on the take's own track only**, on the
//! stated grounds that *"a source shared across tracks is a case the model allows
//! and nothing in the product creates"*. ⚠ Two builders create it:
//! `ops::duplicate_clips` and `ops::move_clips_to` both put a clip on another
//! track and keep its source. So a `Ctrl`-drag of a take onto the next track,
//! then deleting the original take, removed the audio the copy was playing: a
//! clip pointing at a source that no longer exists — silent, and unrelinkable,
//! because the name and the hash it would be relinked by went with the source.
//!
//! ⛔ **Two fixes:** the count walks every track (through an index, so it is
//! not the 119 ms walk the old comment was avoiding), and `Project::check`
//! refuses to remove a source any clip — real or staged in the same operation —
//! still points at, so no builder and no peer can strand one again.

use wavelyne_project::id::{AudioSourceId, ClipId};
use wavelyne_project::op::{Edit, OpKind, Operation, Target};
use wavelyne_project::project::Project;
use wavelyne_project::source::AudioSource;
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

fn a_take() -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: "Take 1".to_owned(),
        path: Some("takes/take-1.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [1; 32],
        need: None,
        recorded: true,
    }
}

struct Session {
    project: Project,
    source: AudioSourceId,
    take: ClipId,
    copy: ClipId,
}

/// A take on Vocal, `Ctrl`-dragged onto Double.
fn a_take_and_its_copy_on_another_track() -> Session {
    let mut project = Project::new(AuthorId::new(), "Takes", 0);
    let vocal = Track::new(TrackKind::Audio, "Vocal");
    let double = Track::new(TrackKind::Audio, "Double");
    let (vocal_id, double_id): (TrackId, TrackId) = (vocal.id, double.id);
    let _ = commit(&mut project, ops::add_track(vocal), 1);
    let _ = commit(&mut project, ops::add_track(double), 2);

    let source = a_take();
    let source_id = source.id;
    let recorded = ops::record_take(&project, source, vocal_id, 0, 3840, "Take 1");
    let take = clip_in(&commit(&mut project, recorded, 3));
    let copied = ops::duplicate_clips(&project, &[(take, double_id, 0)]);
    let copy = clip_in(&commit(&mut project, copied, 4));
    Session {
        project,
        source: source_id,
        take,
        copy,
    }
}

/// ⛔⛔ **THE COPY ON THE OTHER TRACK KEEPS ITS AUDIO.**
#[test]
fn deleting_a_take_keeps_the_audio_a_copy_on_another_track_plays() {
    let mut session = a_take_and_its_copy_on_another_track();
    let Some(gesture) = ops::delete_take(&session.project, session.take) else {
        panic!("the take is there");
    };
    let result = session.project.commit(gesture, 10);
    assert!(
        result.is_ok(),
        "the delete itself is legitimate: {result:?}"
    );

    assert!(
        session.project.clip(session.take).is_none(),
        "the take went"
    );
    assert!(
        session.project.audio_source(session.source).is_some(),
        "⛔⛔ the take's audio went with it, and the copy on the other track now \
         points at a source that does not exist — silent and unrelinkable"
    );
}

/// ⛔⛔ **AND NOTHING CAN STRAND ONE BY HAND** — a file's log, or a peer.
#[test]
fn removing_a_source_a_clip_still_plays_is_refused() {
    let mut session = a_take_and_its_copy_on_another_track();
    let gesture = (
        OpKind::RemoveClip,
        vec![ops::edit(
            Target::AudioSource { id: session.source },
            Value::Absent,
        )],
    );
    let result = session.project.commit(gesture, 10);
    assert!(
        result.is_err(),
        "⛔⛔ a source two clips still play was removed: {result:?}"
    );
    assert!(session.project.audio_source(session.source).is_some());
    assert!(session.project.clip(session.copy).is_some());
}

/// ⚠ **THE NEGATIVE CONTROL.** When the take is the only user, its audio goes
/// with it — the rule is about stranding, not about keeping everything.
#[test]
fn deleting_the_only_user_of_a_take_removes_its_audio() {
    let mut session = a_take_and_its_copy_on_another_track();
    let _ = commit(&mut session.project, ops::remove_clips(&[session.copy]), 10);
    let Some(gesture) = ops::delete_take(&session.project, session.take) else {
        panic!("the take is there");
    };
    let _ = commit(&mut session.project, gesture, 11);
    assert!(session.project.audio_source(session.source).is_none());
}
