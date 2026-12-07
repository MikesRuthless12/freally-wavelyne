//! ⛔ **The drum kit** — TASK-057, FR-021.
//!
//! ⛔ **It lives on the TRACK, not on a pattern.** A choke group says *"the open
//! hat silences the closed hat"*, which is a fact about the kit — and two
//! patterns on one track that disagreed about the kit would be two answers to
//! the same question.

use wavelyne_project::op::{Target, Value};
use wavelyne_project::project::{Project, MAX_DRUM_LANES, MAX_LANE_NAME};
use wavelyne_project::source::Note;
use wavelyne_project::track::{
    choked_ends, kit_plays, lane_for, DrumLane, DrumMap, DrumMapPreset, DrumMapRow, DrumMapTarget,
    DrumPiece, Track, TrackKind,
};
use wavelyne_project::{ops, AuthorId, NoteId, TrackId};

// ⚠ Workspace dependencies this test does not use.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BEAT: u64 = 960;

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

/// A project with one MIDI track.
fn session() -> (Project, TrackId) {
    let mut project = Project::new(AuthorId::nil(), "Kit", 0);
    let track = Track::new(TrackKind::Midi, "Drums");
    let id = track.id;
    commit(&mut project, ops::add_track(track), 1);
    (project, id)
}

/// The lanes a track carries.
fn lanes(project: &Project, id: TrackId) -> Vec<DrumLane> {
    match project.track(id) {
        Some(track) => track.drum_lanes.clone(),
        None => panic!("the track went away"),
    }
}

fn lane(pitch: u8, muted: bool, choke: Option<u8>) -> DrumLane {
    DrumLane {
        pitch,
        name: String::new(),
        muted,
        choke_group: choke,
        soloed: false,
    }
}

fn note(at: u64, length: u64, pitch: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick: at,
        length_ticks: length,
        pitch,
        velocity: 100,
        release_velocity: 64,
        // ⚠ B5-2/B5-3: a fixture note plays every time, at the
        // velocity it was written at — see `ops::note`.
        chance: 100,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        channel: 0,
        expression: Default::default(),
        group: 0,
        author: AuthorId::nil(),
    }
}

#[test]
fn a_track_is_not_a_drum_kit_until_it_is_said_to_be() {
    let (mut project, id) = session();
    assert_eq!(project.track(id).map(|track| track.drum_kit), Some(false));

    commit(&mut project, ops::set_drum_kit(id, true), 2);
    assert_eq!(project.track(id).map(|track| track.drum_kit), Some(true));

    commit(&mut project, ops::set_drum_kit(id, false), 3);
    assert_eq!(project.track(id).map(|track| track.drum_kit), Some(false));
}

#[test]
fn lanes_are_kept_in_pitch_order_however_they_arrive() {
    // ⚠ Two peers naming two voices in either order must end up with the same
    // file — the rule a controller lane already follows.
    let (mut project, id) = session();
    commit(
        &mut project,
        ops::set_drum_lane(id, lane(42, false, None)),
        2,
    );
    commit(
        &mut project,
        ops::set_drum_lane(id, lane(36, false, None)),
        3,
    );
    commit(
        &mut project,
        ops::set_drum_lane(id, lane(38, false, None)),
        4,
    );

    let held: Vec<u8> = lanes(&project, id).iter().map(|each| each.pitch).collect();
    assert_eq!(held, vec![36, 38, 42]);
}

#[test]
fn writing_the_same_pitch_twice_replaces_rather_than_stacking() {
    let (mut project, id) = session();
    commit(
        &mut project,
        ops::set_drum_lane(id, lane(36, false, None)),
        2,
    );
    commit(
        &mut project,
        ops::set_drum_lane(id, lane(36, true, Some(1))),
        3,
    );

    let held = lanes(&project, id);
    assert_eq!(held.len(), 1, "one pitch is one lane");
    assert!(held[0].muted);
    assert_eq!(held[0].choke_group, Some(1));
}

#[test]
fn removing_a_lane_takes_it_out_and_removing_a_missing_one_is_not_an_error() {
    let (mut project, id) = session();
    commit(
        &mut project,
        ops::set_drum_lane(id, lane(36, true, None)),
        2,
    );
    commit(&mut project, ops::remove_drum_lane(id, 36), 3);
    assert!(lanes(&project, id).is_empty());

    match project.commit(ops::remove_drum_lane(id, 36), 4) {
        Ok(_) => {}
        Err(error) => panic!("clearing a voice twice should not fail: {error}"),
    }
}

/// ⛔⛔ **TASK-380B: the Drum Map is the track's, kept whole, undone whole,
/// and checked** — a row per note, in note order.
#[test]
fn a_drum_map_is_kept_undone_and_checked_whole() {
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();
    let map = DrumMap {
        preset: DrumMapPreset::Toontrack,
        rows: vec![
            DrumMapRow {
                note: 22,
                target: DrumMapTarget::Piece(DrumPiece::HatClosed),
            },
            DrumMapRow {
                note: 38,
                target: DrumMapTarget::NotOnKit,
            },
        ],
    };
    let set = commit(&mut project, ops::set_drum_map(id, Some(map.clone())), 2);
    history.observe(&set);
    assert_eq!(
        project.track(id).and_then(|track| track.drum_map.clone()),
        Some(map.clone()),
        "the map was not kept"
    );
    match history.undo(&mut project, AuthorId::nil(), 3) {
        Ok(Some(_)) => {}
        other => panic!("undo did not run: {other:?}"),
    }
    assert_eq!(
        project.track(id).and_then(|track| track.drum_map.clone()),
        None,
        "undo did not take the map away"
    );

    let backwards = DrumMap {
        rows: map.rows.iter().rev().copied().collect(),
        ..map.clone()
    };
    assert!(
        project
            .commit(ops::set_drum_map(id, Some(backwards)), 4)
            .is_err(),
        "rows out of note order were taken"
    );
    // ⚠ The same JSON as `wavelyne_score::drummap::DrumMap`.
    let json = serde_json::to_value(&map).unwrap_or_default();
    assert_eq!(json["preset"], "toontrack");
    assert_eq!(
        json["rows"][0]["target"],
        serde_json::json!({ "type": "piece", "piece": "hatClosed" })
    );
}

#[test]
fn undo_puts_back_the_lane_that_was_there_and_removes_a_first_one() {
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();

    let first = commit(
        &mut project,
        ops::set_drum_lane(id, lane(36, false, None)),
        2,
    );
    history.observe(&first);
    let second = commit(
        &mut project,
        ops::set_drum_lane(id, lane(36, true, None)),
        3,
    );
    history.observe(&second);

    match history.undo(&mut project, AuthorId::nil(), 4) {
        Ok(Some(_)) => {}
        other => panic!("undo did not run: {other:?}"),
    }
    assert!(
        !lanes(&project, id)[0].muted,
        "the first state should be back"
    );

    match history.undo(&mut project, AuthorId::nil(), 5) {
        Ok(Some(_)) => {}
        other => panic!("undo did not run: {other:?}"),
    }
    assert!(
        lanes(&project, id).is_empty(),
        "undoing the first write should leave no lane at all"
    );
}

#[test]
fn a_lane_whose_pitch_disagrees_with_where_it_lands_is_refused() {
    // ⛔ Otherwise a hostile file leaves a lane nothing can address — a voice
    // muted by a control that cannot unmute it.
    let (mut project, id) = session();
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(
                Target::DrumLane {
                    track: id,
                    pitch: 36,
                },
                Value::DrumLane(Box::new(lane(38, false, None))),
            )],
        ),
        2,
    );
    assert!(refused.is_err());
}

#[test]
fn a_lane_name_past_the_bound_is_refused() {
    let (mut project, id) = session();
    let long = DrumLane {
        name: "x".repeat(MAX_LANE_NAME + 1),
        ..lane(36, false, None)
    };
    assert!(project.commit(ops::set_drum_lane(id, long), 2).is_err());
}

#[test]
fn a_kit_with_more_lanes_than_pitches_is_refused() {
    // ⛔ A `.wavelyne` is untrusted input, and a lane is a MIDI pitch — there are
    // 128 of them and no honest file has more.
    let (mut project, id) = session();
    let track = match project.track(id) {
        Some(track) => track.clone(),
        None => panic!("the track went away"),
    };
    let bad = Track {
        drum_lanes: (0..=u8::try_from(MAX_DRUM_LANES).unwrap_or(u8::MAX))
            .map(|pitch| lane(pitch, false, None))
            .collect(),
        ..track
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(Target::Track { id }, Value::Track(Box::new(bad)))],
        ),
        2,
    );
    assert!(refused.is_err());
}

#[test]
fn a_kit_carrying_two_lanes_for_one_pitch_is_refused() {
    // ⛔ Two answers to "is this muted", and whichever a reader found first
    // would be the one that won.
    let (mut project, id) = session();
    let track = match project.track(id) {
        Some(track) => track.clone(),
        None => panic!("the track went away"),
    };
    let bad = Track {
        drum_lanes: vec![lane(36, false, None), lane(36, true, None)],
        ..track
    };
    let refused = project.commit(
        (
            wavelyne_project::OpKind::EditTrack,
            vec![ops::edit(Target::Track { id }, Value::Track(Box::new(bad)))],
        ),
        2,
    );
    match refused {
        Err(error) => assert!(error.to_string().contains("pitch order"), "{error}"),
        Ok(_) => panic!("two lanes for one pitch were accepted"),
    }
}

#[test]
fn a_muted_lane_does_not_play_and_the_rest_of_the_kit_does() {
    // ⛔ A LANE mute, not a track mute. Muting the hat must leave the kick.
    let kit = vec![lane(42, true, None)];
    assert!(!kit_plays(&kit, 42));
    assert!(kit_plays(&kit, 36), "the kick is not the hat");
    // ⚠ A pitch with no lane at all is an ordinary voice.
    assert!(kit_plays(&[], 42));
}

/// ⛔ **TASK-380A: a soloed lane plays alone** — every other voice of the kit,
/// with a lane or without one, is silent while any lane is soloed; and a lane
/// both soloed and muted stays silent, as a mixer's channel does.
#[test]
fn a_soloed_lane_plays_alone_and_a_muted_one_stays_silent() {
    let solo = |pitch: u8, muted: bool| DrumLane {
        soloed: true,
        ..lane(pitch, muted, None)
    };
    let kit = vec![solo(38, false), lane(42, false, None)];
    assert!(kit_plays(&kit, 38), "the soloed snare is silent");
    assert!(
        !kit_plays(&kit, 42),
        "the hat played through the snare's solo"
    );
    assert!(
        !kit_plays(&kit, 36),
        "a voice with no lane played through the snare's solo"
    );

    let both = vec![solo(38, true), solo(42, false)];
    assert!(
        !kit_plays(&both, 38),
        "a muted lane sounded because it was soloed"
    );
    assert!(kit_plays(&both, 42));

    // ⚠ The negative control: a solo that is off changes nothing.
    assert!(kit_plays(&[lane(38, false, None)], 36));
}

#[test]
fn a_lane_is_found_by_its_pitch_and_only_by_its_pitch() {
    let kit = vec![
        DrumLane {
            name: "Kick".to_owned(),
            ..lane(36, false, None)
        },
        lane(42, false, Some(1)),
    ];
    assert_eq!(
        lane_for(&kit, 36).map(|found| found.name.as_str()),
        Some("Kick")
    );
    assert_eq!(lane_for(&kit, 38), None);
}

#[test]
fn a_choke_group_cuts_the_note_before_it_short() {
    // ⛔ The whole point: a closed hat stops an open one. The open hat's note
    // ends where the closed hat's begins, and the closed hat keeps its length.
    let kit = vec![lane(46, false, Some(1)), lane(42, false, Some(1))];
    let open = note(0, BEAT * 4, 46);
    let closed = note(BEAT, BEAT / 4, 42);
    let ends = choked_ends(&kit, &[open.clone(), closed.clone()]);

    let found: std::collections::HashMap<NoteId, u64> = ends.into_iter().collect();
    assert_eq!(
        found.get(&open.id),
        Some(&BEAT),
        "the open hat was not choked"
    );
    assert_eq!(
        found.get(&closed.id),
        Some(&(BEAT + BEAT / 4)),
        "the closed hat kept its own length"
    );
}

#[test]
fn a_note_in_no_choke_group_is_never_cut() {
    let kit = vec![lane(42, false, Some(1))];
    let kick = note(0, BEAT * 4, 36);
    let hat = note(BEAT, BEAT / 4, 42);
    let found: std::collections::HashMap<NoteId, u64> = choked_ends(&kit, &[kick.clone(), hat])
        .into_iter()
        .collect();
    assert_eq!(found.get(&kick.id), Some(&(BEAT * 4)));
}

#[test]
fn a_note_in_a_different_choke_group_does_not_cut_it() {
    // ⚠ Groups are separate: the hats choking each other must not touch the
    // cymbals, which is the whole reason there is more than one group.
    let kit = vec![lane(46, false, Some(1)), lane(49, false, Some(2))];
    let open_hat = note(0, BEAT * 4, 46);
    let crash = note(BEAT, BEAT, 49);
    let found: std::collections::HashMap<NoteId, u64> =
        choked_ends(&kit, &[open_hat.clone(), crash])
            .into_iter()
            .collect();
    assert_eq!(found.get(&open_hat.id), Some(&(BEAT * 4)));
}

#[test]
fn a_choke_never_lengthens_a_note() {
    // ⛔ A choke can only cut something short. A note that already ends before
    // the next hit in its group must keep its own end.
    let kit = vec![lane(42, false, Some(1))];
    let first = note(0, BEAT / 8, 42);
    let second = note(BEAT, BEAT / 8, 42);
    let found: std::collections::HashMap<NoteId, u64> = choked_ends(&kit, &[first.clone(), second])
        .into_iter()
        .collect();
    assert_eq!(found.get(&first.id), Some(&(BEAT / 8)));
}

#[test]
fn a_note_at_the_same_tick_does_not_choke_its_neighbour() {
    // ⛔ Two voices of one group struck together is a producer layering them,
    // not one silencing the other — and a choke to zero length would make one
    // of the two silent depending on which order a map happened to iterate.
    let kit = vec![lane(42, false, Some(1)), lane(46, false, Some(1))];
    let one = note(0, BEAT, 42);
    let two = note(0, BEAT, 46);
    let found: std::collections::HashMap<NoteId, u64> =
        choked_ends(&kit, &[one.clone(), two.clone()])
            .into_iter()
            .collect();
    assert_eq!(found.get(&one.id), Some(&BEAT));
    assert_eq!(found.get(&two.id), Some(&BEAT));
}

#[test]
fn a_choke_reads_the_notes_in_time_order_however_they_arrive() {
    // ⚠ Notes live in a map, and a map iterates in whatever order it likes.
    let kit = vec![lane(42, false, Some(1))];
    let early = note(0, BEAT * 4, 42);
    let late = note(BEAT, BEAT, 42);
    let backwards = choked_ends(&kit, &[late.clone(), early.clone()]);
    let found: std::collections::HashMap<NoteId, u64> = backwards.into_iter().collect();
    assert_eq!(found.get(&early.id), Some(&BEAT));
}

#[test]
fn a_project_written_before_drum_kits_still_opens() {
    // ⛔ A `.wavelyne` is a document a producer may have made months ago.
    //
    // ⚠ **Built by taking the two fields OFF a real track**, not by hand: a
    // hand-written fixture drifts from the shape it is meant to be older than,
    // and then tests nothing but itself.
    let track = Track::new(TrackKind::Midi, "Drums");
    let mut written = match serde_json::to_value(&track) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("a track should serialise to an object: {other:?}"),
    };
    assert!(
        written.remove("drumKit").is_some() && written.remove("drumLanes").is_some(),
        "the fields this test is about should have been there to remove"
    );

    let older: Track = match serde_json::from_value(serde_json::Value::Object(written)) {
        Ok(track) => track,
        Err(error) => panic!("an older track should still parse: {error}"),
    };
    assert!(!older.drum_kit);
    assert!(older.drum_lanes.is_empty());
}
