//! ⛔ **A new take overwrites the old one, and the old one survives.**
//!
//! Owner's requirement, 2026-08-27: *"when you start a new recording it should
//! overwrite the old recording in real-time"*. Before `ops::record_over`, a
//! second take over the same bars committed a clip **on top of** the first and
//! both played — a producer punching in heard their old vocal underneath the
//! new one, which is the one thing a punch-in must never do.
//!
//! ⚠ Every case here is about an EDGE. Trimming and splitting is what keeps the
//! displaced audio in the project: the source file is untouched, the remaining
//! clip still points at it, and one Undo puts the whole thing back.

use wavelyne_project::clip::ClipContent;
use wavelyne_project::history::History;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AudioSourceId, AuthorId, TrackId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3840;

/// A project with one audio track.
fn session() -> (Project, History, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Punch in", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    match project.commit(ops::add_track(track), 1) {
        Ok(Some(_)) => {}
        other => panic!("the track was not added: {other:?}"),
    }
    (project, History::new(), id)
}

/// A take of `length` ticks starting at `start`, observed by `history`.
fn take(
    project: &mut Project,
    history: &mut History,
    track: TrackId,
    start: u64,
    length: u64,
    at: i64,
) {
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: format!("Take at {start}"),
        path: Some(format!("/takes/{start}.wav")),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let gesture = ops::record_over(project, source, track, start, length, "Take");
    match project.commit(gesture, at) {
        Ok(Some(op)) => history.observe(&op),
        other => panic!("the take did not land: {other:?}"),
    }
}

/// Every clip on the track, by start tick.
fn clips(project: &Project, track: TrackId) -> Vec<(u64, u64, u64)> {
    let mut found: Vec<_> = project
        .clips_between(track, 0, u64::from(u32::MAX))
        .into_iter()
        .map(|clip| {
            (
                clip.start_tick,
                clip.length_ticks,
                clip.content_offset_ticks,
            )
        })
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn a_take_that_covers_another_completely_leaves_one_clip() {
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, BAR, BAR, 2);
    take(&mut project, &mut history, track, 0, BAR * 4, 3);

    assert_eq!(
        clips(&project, track),
        vec![(0, BAR * 4, 0)],
        "the covered take is still playing underneath the new one"
    );
}

#[test]
fn a_take_that_covers_the_end_of_another_trims_it() {
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, 0, BAR * 4, 2);
    take(&mut project, &mut history, track, BAR * 2, BAR * 4, 3);

    assert_eq!(
        clips(&project, track),
        vec![(0, BAR * 2, 0), (BAR * 2, BAR * 4, 0)],
        "the first take was not trimmed back to where the second one starts"
    );
}

#[test]
fn a_take_that_covers_the_start_of_another_moves_its_material_with_it() {
    // ⛔ The content offset is the whole point. A piece that kept its old offset
    // replays its material from the beginning, which is what a punch-in sounds
    // like when this is wrong: the tail of the old take repeats its own opening.
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, BAR * 2, BAR * 4, 2);
    take(&mut project, &mut history, track, 0, BAR * 4, 3);

    assert_eq!(
        clips(&project, track),
        vec![(0, BAR * 4, 0), (BAR * 4, BAR * 2, BAR * 2)],
        "the surviving tail did not carry its content offset"
    );
}

#[test]
fn a_take_punched_into_the_middle_of_another_splits_it() {
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, 0, BAR * 8, 2);
    take(&mut project, &mut history, track, BAR * 2, BAR * 2, 3);

    assert_eq!(
        clips(&project, track),
        vec![
            (0, BAR * 2, 0),
            (BAR * 2, BAR * 2, 0),
            (BAR * 4, BAR * 4, BAR * 4),
        ],
        "a punch into the middle did not leave both ends of the old take"
    );
}

#[test]
fn a_take_that_only_touches_an_edge_leaves_it_alone() {
    // ⚠ Back-to-back takes are the ordinary case, and a builder that treated
    // touching as overlapping would eat the previous one every time.
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, 0, BAR * 2, 2);
    take(&mut project, &mut history, track, BAR * 2, BAR * 2, 3);

    assert_eq!(
        clips(&project, track),
        vec![(0, BAR * 2, 0), (BAR * 2, BAR * 2, 0)],
        "a take that starts where the last one ended trimmed it anyway"
    );
}

#[test]
fn the_displaced_audio_is_still_in_the_project_and_one_undo_restores_it() {
    // ⛔ **Nothing is destroyed.** The old take's SOURCE stays, so a take lane can
    // bring it back — TASK-059 — and the whole punch is ONE operation, so one
    // press of Undo puts the clip back exactly as it was.
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, 0, BAR * 4, 2);
    let before = clips(&project, track);
    let sources = project.audio_sources().count();

    take(&mut project, &mut history, track, BAR, BAR, 3);
    assert_ne!(clips(&project, track), before, "the punch changed nothing");
    assert_eq!(
        project.audio_sources().count(),
        sources + 1,
        "the displaced take's source was thrown away"
    );

    match history.undo(&mut project, AuthorId::nil(), 4) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not put the take back: {other:?}"),
    }
    assert_eq!(
        clips(&project, track),
        before,
        "undo left the punched-out clip cut"
    );
}

#[test]
fn a_take_over_silence_still_lands() {
    // ⚠ The ordinary case, and the one that would break if the replacement path
    // refused an empty span.
    let (mut project, mut history, track) = session();
    take(&mut project, &mut history, track, BAR * 4, BAR, 2);

    let found = project.clips_between(track, 0, BAR * 8);
    assert_eq!(found.len(), 1);
    assert!(matches!(found[0].content, ClipContent::Audio { .. }));
}
