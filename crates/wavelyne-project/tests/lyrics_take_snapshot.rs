//! ⛔⛔ **A COMP CARRIES THE RIGHT LYRICS PER REGION** — TASK-118, FR-025,
//! § F-14's second named test.
//!
//! § F-14, twice: *"the words for a take are stored with the take, so a comp
//! carries its own lyrics"*, and *"Never lose the lyric a take was cut
//! against."*
//!
//! ⛔ **There is no `Take` struct in this crate, and the spec's
//! `Take.lyricSnapshot` is therefore `Clip::lyric_snapshot`.** A take is a clip
//! on a numbered `take_lane` (`clip.rs`, `takes.rs`), so the words live on the
//! clip — which is what makes the comp claim free rather than something extra to
//! build: [`takes::comp_at`] already answers *"which lane plays here"*, and each
//! lane's clip already carries its own sheet.
//!
//! ⛔ **It asks `takes::comp_at`, not a copy of it.** `arrangement::shadow_takes`
//! had to be told to ask that one function; a second comp reader in a test would
//! be green over a first one that had stopped agreeing with the planner.
//!
//! ▶ **Watch it go red**: add `#[serde(skip)]` beside `lyric_snapshot` in
//! `src/clip.rs`. The in-memory half of
//! [`a_comp_carries_the_words_each_region_was_sung_to`] still passes and the
//! assertion after the reload goes red — which is precisely the half that would
//! have shipped silently.

use wavelyne_project::clip::ClipContent;
use wavelyne_project::history::History;
use wavelyne_project::lyrics::{LyricLine, LyricTrack};
use wavelyne_project::project::Project;
use wavelyne_project::takes;
use wavelyne_project::track::{Track, TrackKind};
use wavelyne_project::{ops, AudioSource, AuthorId, ClipId, LyricTrackId, TrackId};

// ⚠ Workspace dependencies this test binary does not use directly.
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
    let mut project = Project::new(AuthorId::nil(), "Comp", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    (project, id)
}

/// A sheet whose one line covers the whole four bars, so which words a region
/// carries is decided by the take and by nothing else.
fn sheet(track: TrackId, name: &str) -> LyricTrack {
    LyricTrack {
        id: LyricTrackId::new(),
        linked_track_id: track,
        name: name.to_owned(),
        lines: vec![LyricLine {
            start_tick: 0,
            end_tick: BAR * 4,
            text: name.to_owned(),
            syllables: Vec::new(),
        }],
    }
}

/// A silent audio source with a real-looking hash. ⚠ Non-zero, for the reason
/// `a_room_never_sends_a_sample.rs` gives: a gate that asserted against zero
/// would pass on an empty field.
fn source() -> AudioSource {
    let mut sha256 = [0_u8; 32];
    for (index, slot) in sha256.iter_mut().enumerate() {
        *slot = (index as u8).wrapping_mul(7).wrapping_add(3);
    }
    AudioSource {
        id: wavelyne_project::AudioSourceId::new(),
        name: "Vocal take".to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000 * 8,
        peaks_chunk: None,
        sha256,
        need: None,
        recorded: true,
    }
}

/// Puts a take on the track and hands back its clip id.
fn take(project: &mut Project, track: TrackId, at: i64) -> ClipId {
    let operation = commit(
        project,
        ops::record_take(project, source(), track, 0, BAR * 4, "Take"),
        at,
    );
    for edit in &operation.edits {
        if let wavelyne_project::Value::Clip(clip) = &edit.after {
            return clip.id;
        }
    }
    panic!("the take carried no clip");
}

#[test]
fn a_landed_take_remembers_the_words_it_was_sung_to() {
    // ⛔⛔ **THE PRODUCTION PATH, AND IT IS NOT A BUTTON.** A snapshot a producer
    // had to remember to take is one they will not have when they need it, and
    // § F-14's rule is absolute. `ops::record_take` is what the recorder and the
    // importer both go through, so that is where it is stamped.
    let (mut project, track) = session();
    let words = sheet(track, "Verse A");
    let id = words.id;
    commit(&mut project, ops::set_lyrics(words), 2);

    let clip = take(&mut project, track, 3);
    assert_eq!(
        project.clip(clip).and_then(|found| found.lyric_snapshot),
        Some(id),
        "the take landed with no idea what it was sung to"
    );

    // ⚠ And a track with no sheet stamps nothing rather than guessing.
    let bare = Track::new(TrackKind::Audio, "Guitar");
    let bare_id = bare.id;
    commit(&mut project, ops::add_track(bare), 4);
    let other = take(&mut project, bare_id, 5);
    assert_eq!(
        project.clip(other).and_then(|found| found.lyric_snapshot),
        None,
        "a take with no lyric track invented one"
    );
}

#[test]
fn a_comp_carries_the_words_each_region_was_sung_to() {
    // ⛔ Two sheets, two takes on two lanes over the same four bars, and a comp
    // that plays lane 1 for bars 1-2 and lane 0 for bars 3-4.
    let (mut project, track) = session();
    let verse_a = sheet(track, "Verse A");
    let verse_b = sheet(track, "Verse B");

    // ⚠ **Both routes to a snapshot are exercised here**, deliberately. The
    // first take is recorded before any words exist and is stamped by hand
    // afterwards — the *"I wrote it down after singing it"* case; the second is
    // stamped by `record_take` itself, from the sheet that was on screen.
    let first = take(&mut project, track, 2);
    assert_eq!(
        project.clip(first).and_then(|found| found.lyric_snapshot),
        None,
        "a take invented a sheet that did not exist yet"
    );
    commit(&mut project, ops::set_lyrics(verse_a.clone()), 3);
    let gesture = match ops::set_lyric_snapshot(&project, first, Some(verse_a.id)) {
        Some(gesture) => gesture,
        None => panic!("there is no such clip"),
    };
    commit(&mut project, gesture, 4);

    commit(&mut project, ops::set_lyrics(verse_b.clone()), 5);
    let second = take(&mut project, track, 6);
    assert_ne!(first, second);
    assert_eq!(
        project.clip(second).and_then(|found| found.lyric_snapshot),
        Some(verse_b.id),
        "the second take did not remember the words on screen"
    );

    let lane_of = |project: &Project, clip: ClipId| {
        project
            .clip(clip)
            .map(|found| found.take_lane)
            .unwrap_or_default()
    };
    let (first_lane, second_lane) = (lane_of(&project, first), lane_of(&project, second));
    assert_ne!(first_lane, second_lane, "both takes landed on one lane");

    // Swipe: the SECOND take for bars 1-2, the FIRST for bars 3-4.
    let held = match project.track(track) {
        Some(found) => found.comp.clone(),
        None => panic!("the track went away"),
    };
    let swiped = takes::swipe(&held, 0, BAR * 2, second_lane);
    let swiped = takes::swipe(&swiped, BAR * 2, BAR * 4, first_lane);
    commit(&mut project, ops::set_comp(track, swiped), 7);

    // ⛔ **The assertion, through `takes::comp_at` — the planner's own reader.**
    let words_at = |project: &Project, tick: u64| -> Option<String> {
        let comp = project.track(track).map(|found| found.comp.clone())?;
        let lane = takes::comp_at(&comp, tick)?;
        let clip = project
            .clips_on(track)
            .into_iter()
            .find(|clip| clip.take_lane == lane && clip.covers(tick))?;
        let snapshot = clip.lyric_snapshot?;
        project
            .lyric_track(snapshot)
            .map(|found| found.name.clone())
    };

    assert_eq!(
        words_at(&project, BAR),
        Some("Verse B".to_owned()),
        "bars 1-2 drew the wrong verse"
    );
    assert_eq!(
        words_at(&project, BAR * 3),
        Some("Verse A".to_owned()),
        "bars 3-4 drew the wrong verse"
    );

    // ⛔⛔ **AND AGAIN AFTER THE FILE.** `Clip::lyric_snapshot` is a new
    // `serde(default)` field; "the field that did not survive the file" is this
    // project's recorded shape of failure, and it is the half a `#[serde(skip)]`
    // would leave green above.
    let bytes = wavelyne_project::file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match wavelyne_project::file::from_bytes(&bytes) {
        Ok(opened) => opened.project,
        Err(error) => panic!("the project would not read back: {error}"),
    };
    assert_eq!(
        words_at(&reopened, BAR),
        Some("Verse B".to_owned()),
        "the reopened comp lost the words for bars 1-2"
    );
    assert_eq!(
        words_at(&reopened, BAR * 3),
        Some("Verse A".to_owned()),
        "the reopened comp lost the words for bars 3-4"
    );
}

#[test]
fn one_press_of_undo_takes_a_snapshot_back() {
    // ⛔ Build Philosophy § 4: every mutation is an operation, and one gesture is
    // one press. A snapshot that took two presses to reverse would be one that
    // left a take pointing at words the producer had already undone away.
    let (mut project, track) = session();
    let words = sheet(track, "Verse A");
    let id = words.id;
    commit(&mut project, ops::set_lyrics(words), 2);

    // ⚠ A clip that is NOT a recorded take, so the stamp under test is the
    // builder's and not `record_take`'s.
    let clip = ops::blank_clip(track, 0, BAR, "Punch");
    let clip_id = clip.id;
    commit(&mut project, ops::add_clip(clip), 3);
    assert!(matches!(
        project.clip(clip_id).map(|found| &found.content),
        Some(ClipContent::Blank)
    ));

    let gesture = match ops::set_lyric_snapshot(&project, clip_id, Some(id)) {
        Some(gesture) => gesture,
        None => panic!("there is no such clip"),
    };
    let operation = commit(&mut project, gesture, 4);
    assert_eq!(
        project.clip(clip_id).and_then(|found| found.lyric_snapshot),
        Some(id)
    );

    let mut history = History::new();
    history.observe(&operation);
    match history.undo(&mut project, AuthorId::nil(), 5) {
        Ok(Some(_)) => {}
        other => panic!("the undo did not happen: {other:?}"),
    }
    assert_eq!(
        project.clip(clip_id).and_then(|found| found.lyric_snapshot),
        None,
        "one press of undo did not take the snapshot back"
    );
}

#[test]
fn deleting_a_sheet_a_take_points_at_is_countable_first() {
    // ⛔ § F-14: *"Never lose the lyric a take was cut against."* The model does
    // not refuse the deletion — the surface does — so what has to exist here is
    // the number that lets the surface ask.
    let (mut project, track) = session();
    let words = sheet(track, "Verse A");
    let id = words.id;
    commit(&mut project, ops::set_lyrics(words), 2);
    assert_eq!(project.snapshots_of(id), 0);

    take(&mut project, track, 3);
    take(&mut project, track, 4);
    assert_eq!(
        project.snapshots_of(id),
        2,
        "the delete guard cannot see the takes that were cut against these words"
    );

    commit(&mut project, ops::remove_lyrics(id), 5);
    assert!(
        project.lyric_track(id).is_none(),
        "the sheet was not deleted"
    );
}
