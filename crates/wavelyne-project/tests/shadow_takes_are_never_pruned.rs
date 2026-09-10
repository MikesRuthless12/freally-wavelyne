//! ⛔ **Shadow Takes** — TASK-060, FR-019, § F-13.
//!
//! ⛔ **WAVELYNE NEVER THROWS A TAKE AWAY.** *"Never prune automatically, by age, by
//! count or by size. Never lose shadows on save/reload, on flatten, or on
//! export."* Every assertion here is one of those sentences.

use wavelyne_project::file;
use wavelyne_project::project::Project;
use wavelyne_project::takes::{comp_at, take_bytes};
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

fn session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Shadows", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    (project, id)
}

fn source(name: &str) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: name.to_owned(),
        path: Some(format!("/takes/{name}.wav")),
        embedded: false,
        channels: 2,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

/// Records `count` takes over the same bar.
fn record(project: &mut Project, id: TrackId, count: usize) {
    for at in 0..count {
        let take = ops::record_take(
            project,
            source(&format!("take-{at}")),
            id,
            0,
            BAR,
            format!("Take {at}"),
        );
        commit(project, take, 10 + at as i64);
    }
}

#[test]
fn ten_takes_recorded_over_one_bar_are_ten_takes() {
    // ⛔ *"record 10, comp, save, reload: 10 remain"* — § F-13's own test, and
    // this is the first half of it.
    let (mut project, id) = session();
    record(&mut project, id, 10);
    assert_eq!(project.clips_on(id).len(), 10);
}

#[test]
fn comping_never_deletes_a_take() {
    // ⛔ Comping is CHOOSING. The nine takes nobody chose are still there.
    let (mut project, id) = session();
    record(&mut project, id, 10);
    let Some(swipe) = ops::comp_swipe(&project, id, 0, BAR, 3) else {
        panic!("the swipe was refused");
    };
    commit(&mut project, swipe, 30);

    assert_eq!(project.clips_on(id).len(), 10, "comping deleted a take");
    let chosen = project.track(id).and_then(|track| comp_at(&track.comp, 0));
    assert_eq!(chosen, Some(3));
}

#[test]
fn ten_takes_survive_a_save_and_a_reload() {
    // ⛔ *"Never lose shadows on save/reload."* The second half of F-13's test.
    let (mut project, id) = session();
    record(&mut project, id, 10);
    let Some(swipe) = ops::comp_swipe(&project, id, 0, BAR, 3) else {
        panic!("the swipe was refused");
    };
    commit(&mut project, swipe, 30);

    let written = file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match file::from_bytes(&written) {
        Ok(opened) => opened.project,
        Err(error) => panic!("the project did not open: {error}"),
    };

    assert_eq!(reopened.clips_on(id).len(), 10, "a reload lost a take");
    let lanes: std::collections::BTreeSet<u32> = reopened
        .clips_on(id)
        .iter()
        .map(|clip| clip.take_lane)
        .collect();
    assert_eq!(lanes.len(), 10, "the lanes did not survive");
    assert_eq!(
        reopened.track(id).and_then(|track| comp_at(&track.comp, 0)),
        Some(3),
        "the comp did not survive"
    );
}

#[test]
fn recording_an_eleventh_take_keeps_the_other_ten() {
    // ⛔ *"Never removed by comping, by flattening, or by re-recording."*
    let (mut project, id) = session();
    record(&mut project, id, 10);
    record(&mut project, id, 1);
    assert_eq!(project.clips_on(id).len(), 11);
}

#[test]
fn the_reported_size_is_the_bytes_the_audio_actually_holds() {
    // ⛔ *"the reported size matches actual bytes"* — § F-13. Frames × channels
    // × four, which is what a 32-bit float `.wav` holds.
    let one = source("one");
    assert_eq!(take_bytes(&one), 48_000 * 2 * 4);
}

#[test]
fn the_size_of_nothing_is_nothing() {
    let empty = AudioSource {
        frames: 0,
        ..source("empty")
    };
    assert_eq!(take_bytes(&empty), 0);
}

#[test]
fn deleting_a_take_is_the_only_thing_that_loses_one() {
    let (mut project, id) = session();
    record(&mut project, id, 3);
    let doomed = project.clips_on(id)[1].id;

    let Some(gesture) = ops::delete_take(&project, doomed) else {
        panic!("the delete was refused");
    };
    commit(&mut project, gesture, 40);
    assert_eq!(project.clips_on(id).len(), 2);
    assert!(project.clip(doomed).is_none());
}

#[test]
fn deleting_a_take_takes_its_audio_with_it() {
    // ⚠ Otherwise a project keeps paying for audio nothing plays, which is the
    // opposite of telling a producer what their takes cost.
    let (mut project, id) = session();
    record(&mut project, id, 2);
    let doomed = project.clips_on(id)[0].id;
    let Some(gone) = project
        .clip(doomed)
        .and_then(|clip| clip.content.audio_source())
    else {
        panic!("the take has no source");
    };
    assert!(project.audio_source(gone).is_some());

    let Some(gesture) = ops::delete_take(&project, doomed) else {
        panic!("the delete was refused");
    };
    commit(&mut project, gesture, 40);
    assert!(project.audio_source(gone).is_none());
}

#[test]
fn deleting_a_take_leaves_audio_another_clip_still_plays() {
    // ⛔ A take a producer deleted must not silence a clip they kept.
    let (mut project, id) = session();
    let shared = source("shared");
    let shared_id = shared.id;
    commit(
        &mut project,
        ops::import_audio(shared.clone(), id, 0, BAR, "First"),
        10,
    );
    // ⚠ A second clip on the SAME source — what a duplicate is.
    let second = project.clips_on(id)[0].clone();
    commit(
        &mut project,
        ops::add_clip(wavelyne_project::clip::Clip {
            id: wavelyne_project::ClipId::new(),
            start_tick: BAR * 2,
            ..second
        }),
        11,
    );

    let doomed = project.clips_on(id)[0].id;
    let Some(gesture) = ops::delete_take(&project, doomed) else {
        panic!("the delete was refused");
    };
    commit(&mut project, gesture, 12);
    assert!(
        project.audio_source(shared_id).is_some(),
        "a shared source was deleted with one of its clips"
    );
}

#[test]
fn deleting_the_chosen_take_takes_its_span_out_of_the_comp() {
    // ⚠ Otherwise the choice names a lane whose take is gone, and the span
    // falls through to whatever else happens to be there.
    let (mut project, id) = session();
    record(&mut project, id, 2);
    let chosen_lane = project.track(id).and_then(|track| comp_at(&track.comp, 0));
    let doomed = project
        .clips_on(id)
        .iter()
        .find(|clip| Some(clip.take_lane) == chosen_lane)
        .map(|clip| clip.id);
    let Some(doomed) = doomed else {
        panic!("nothing was chosen");
    };

    let Some(gesture) = ops::delete_take(&project, doomed) else {
        panic!("the delete was refused");
    };
    commit(&mut project, gesture, 40);
    assert_eq!(
        project.track(id).and_then(|track| comp_at(&track.comp, 0)),
        None,
        "the comp still points at a take that is gone"
    );
}

#[test]
fn one_press_of_undo_puts_a_deleted_take_back() {
    // ⚠ Deleting is deliberate and confirmed, and it is still one operation.
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();
    record(&mut project, id, 2);
    let doomed = project.clips_on(id)[0].id;

    let Some(gesture) = ops::delete_take(&project, doomed) else {
        panic!("the delete was refused");
    };
    let op = commit(&mut project, gesture, 40);
    history.observe(&op);

    match history.undo(&mut project, AuthorId::nil(), 41) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not put it back: {other:?}"),
    }
    assert!(project.clip(doomed).is_some());
}

#[test]
fn deleting_a_take_that_is_not_there_is_refused_rather_than_silent() {
    let (project, _) = session();
    assert!(ops::delete_take(&project, wavelyne_project::ClipId::new()).is_none());
}
