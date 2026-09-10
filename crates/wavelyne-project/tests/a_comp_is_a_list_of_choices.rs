//! ⛔ **Comping with take lanes** — TASK-059, FR-021.
//!
//! ⛔ **A COMP IS A LIST OF CHOICES, NOT A COPY.** Every assertion here is about
//! that: nothing is trimmed, nothing is duplicated, no audio moves. What changes
//! is which lane is *heard*, and one press of undo takes the decision back.

use wavelyne_project::project::Project;
use wavelyne_project::takes::{
    clear, comp_at, seams, swipe, CompRegion, DEFAULT_COMP_CROSSFADE, MAX_COMP_CROSSFADE,
    MAX_COMP_REGIONS, MAX_TAKE_LANES,
};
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
    let mut project = Project::new(AuthorId::nil(), "Comp", 0);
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
        channels: 1,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    }
}

fn region(from: u64, to: u64, lane: u32) -> CompRegion {
    CompRegion {
        from_tick: from,
        to_tick: to,
        lane,
    }
}

/// The comp a track carries.
fn comp(project: &Project, id: TrackId) -> Vec<CompRegion> {
    match project.track(id) {
        Some(track) => track.comp.clone(),
        None => panic!("the track went away"),
    }
}

#[test]
fn nothing_is_chosen_until_something_is() {
    // ⛔ `None` is not "lane 0": a span nobody has comped plays whatever was
    // recorded there in the ordinary way. Treating it as a choice would make
    // every untouched track silently a comp of its own first lane.
    assert_eq!(comp_at(&[], 0), None);
    assert_eq!(comp_at(&[region(BAR, BAR * 2, 1)], 0), None);
    assert_eq!(comp_at(&[region(BAR, BAR * 2, 1)], BAR * 3), None);
}

#[test]
fn a_swipe_chooses_the_lane_it_covered_and_nothing_else() {
    let made = swipe(&[], BAR, BAR * 2, 3);
    assert_eq!(made, vec![region(BAR, BAR * 2, 3)]);
    assert_eq!(comp_at(&made, BAR), Some(3));
    assert_eq!(comp_at(&made, BAR * 2 - 1), Some(3));
    assert_eq!(comp_at(&made, BAR * 2), None, "the end is exclusive");
}

#[test]
fn a_swipe_through_the_middle_of_a_region_leaves_both_halves() {
    // ⛔ *"Choose per region with a drag."* What the swipe did not cover is left
    // exactly as it was — including the region it cut in half.
    let held = [region(0, BAR * 4, 1)];
    let made = swipe(&held, BAR, BAR * 2, 2);
    assert_eq!(
        made,
        vec![
            region(0, BAR, 1),
            region(BAR, BAR * 2, 2),
            region(BAR * 2, BAR * 4, 1),
        ]
    );
}

#[test]
fn a_swipe_that_covers_a_region_exactly_replaces_it_without_leaving_a_husk() {
    // ⚠ A region with nothing in it is a row in the list that can never be
    // heard, and the list has a bound.
    let held = [region(BAR, BAR * 2, 1)];
    let made = swipe(&held, BAR, BAR * 2, 2);
    assert_eq!(made, vec![region(BAR, BAR * 2, 2)]);
}

#[test]
fn swiping_the_same_lane_twice_joins_rather_than_stacking() {
    // ⛔ Otherwise a producer swiping back and forth over one take walks the
    // list towards its bound.
    let made = swipe(&swipe(&[], 0, BAR, 1), BAR, BAR * 2, 1);
    assert_eq!(made, vec![region(0, BAR * 2, 1)], "{made:?}");
}

#[test]
fn a_swipe_of_nothing_changes_nothing() {
    // ⚠ A click rather than a drag chooses nothing, and a region of zero length
    // is not a choice.
    let held = [region(0, BAR, 1)];
    assert_eq!(swipe(&held, BAR * 2, BAR * 2, 3), held.to_vec());
}

#[test]
fn a_backwards_swipe_is_the_same_as_a_forwards_one() {
    // ⚠ A producer dragging right to left meant the same span.
    assert_eq!(swipe(&[], BAR * 2, BAR, 1), swipe(&[], BAR, BAR * 2, 1));
}

#[test]
fn a_swipe_always_answers_sorted_and_without_overlaps() {
    // ⛔ Two regions covering one tick are two answers to what is heard there,
    // and `comp_at` binary-searches this list.
    let mut made = swipe(&[], 0, BAR * 8, 1);
    for (at, lane) in [(BAR * 3, 2), (BAR, 3), (BAR * 5, 2), (BAR * 2, 4)] {
        made = swipe(&made, at, at + BAR, lane);
    }
    for pair in made.windows(2) {
        assert!(
            pair[0].to_tick <= pair[1].from_tick,
            "regions overlap or are out of order: {made:?}"
        );
    }
}

#[test]
fn clearing_a_span_leaves_it_unchosen_rather_than_on_lane_zero() {
    // ⛔ Two different things. Unchosen plays what is there; lane 0 is a choice.
    let held = swipe(&[], 0, BAR * 4, 2);
    let made = clear(&held, BAR, BAR * 2);
    assert_eq!(comp_at(&made, BAR), None);
    assert_eq!(comp_at(&made, 0), Some(2));
    assert_eq!(comp_at(&made, BAR * 3), Some(2));
}

#[test]
fn a_seam_is_where_the_lane_changes_and_nowhere_else() {
    // ⛔ Two touching regions on ONE lane are not a seam. Crossfading there
    // would duck the middle of a take for no reason at all.
    let same = vec![region(0, BAR, 1), region(BAR, BAR * 2, 1)];
    assert!(seams(&same).is_empty());

    let changed = vec![region(0, BAR, 1), region(BAR, BAR * 2, 2)];
    assert_eq!(seams(&changed), vec![BAR]);
}

#[test]
fn a_gap_between_regions_is_not_a_seam() {
    // ⚠ Nothing plays across a gap, so there is nothing to fade between.
    let apart = vec![region(0, BAR, 1), region(BAR * 2, BAR * 3, 2)];
    assert!(seams(&apart).is_empty());
}

#[test]
fn a_comp_survives_a_round_trip_through_the_project_and_one_undo() {
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();

    let Some(gesture) = ops::comp_swipe(&project, id, BAR, BAR * 2, 2) else {
        panic!("the swipe was refused");
    };
    let op = commit(&mut project, gesture, 2);
    assert_eq!(op.edits.len(), 1, "a swipe is ONE edit");
    history.observe(&op);
    assert_eq!(comp(&project, id), vec![region(BAR, BAR * 2, 2)]);

    match history.undo(&mut project, AuthorId::nil(), 3) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not take it back: {other:?}"),
    }
    assert!(comp(&project, id).is_empty());
}

#[test]
fn an_overlapping_comp_is_refused_on_the_way_in() {
    let (mut project, id) = session();
    let refused = project.commit(
        ops::set_comp(id, vec![region(0, BAR * 2, 1), region(BAR, BAR * 3, 2)]),
        2,
    );
    match refused {
        Err(error) => assert!(error.to_string().contains("overlap"), "{error}"),
        Ok(_) => panic!("an overlapping comp was accepted"),
    }
}

#[test]
fn an_empty_region_is_refused() {
    let (mut project, id) = session();
    assert!(project
        .commit(ops::set_comp(id, vec![region(BAR, BAR, 1)]), 2)
        .is_err());
}

#[test]
fn a_lane_past_the_bound_is_refused() {
    let (mut project, id) = session();
    assert!(project
        .commit(ops::set_comp(id, vec![region(0, BAR, MAX_TAKE_LANES)]), 2)
        .is_err());
}

#[test]
fn a_comp_with_more_regions_than_the_bound_is_refused() {
    let (mut project, id) = session();
    let huge: Vec<CompRegion> = (0..=MAX_COMP_REGIONS as u64)
        .map(|at| region(at * 2, at * 2 + 1, 0))
        .collect();
    assert!(project.commit(ops::set_comp(id, huge), 2).is_err());
}

#[test]
fn a_crossfade_past_the_bound_is_refused_and_the_default_is_not_zero() {
    // ⛔ Not zero by default: a hard cut between two takes of one line clicks.
    let (mut project, id) = session();
    assert_eq!(
        project.track(id).map(|track| track.comp_crossfade_ticks),
        Some(DEFAULT_COMP_CROSSFADE)
    );
    // ⛔ Not zero — see the comment on `DEFAULT_COMP_CROSSFADE`. Compared
    // against a runtime value so clippy sees an assertion rather than a
    // constant, and so the claim is about what a TRACK opens with.
    let opened = project
        .track(id)
        .map_or(0, |track| track.comp_crossfade_ticks);
    assert!(opened > 0, "a new track should open with a real crossfade");

    commit(&mut project, ops::set_comp_crossfade(id, 240), 2);
    assert_eq!(
        project.track(id).map(|track| track.comp_crossfade_ticks),
        Some(240)
    );
    assert!(project
        .commit(ops::set_comp_crossfade(id, MAX_COMP_CROSSFADE + 1), 3)
        .is_err());
}

#[test]
fn a_second_take_lands_on_its_own_lane_and_nothing_is_trimmed() {
    // ⛔ **THE WHOLE POINT.** `record_over` trims what a take covers;
    // `record_take` does not touch it. Both takes survive, on their own lanes,
    // and what changes is which is heard.
    let (mut project, id) = session();
    // ⚠ The gesture is built BEFORE the commit: `record_take` reads the
    // project to find a free lane, and a commit borrows it mutably.
    let take = ops::record_take(&project, source("one"), id, 0, BAR, "Take 1");
    commit(&mut project, take, 2);
    let after_first: Vec<u64> = project
        .clips_between(id, 0, BAR * 4)
        .iter()
        .map(|clip| clip.length_ticks)
        .collect();

    // ⚠ The gesture is built BEFORE the commit: `record_take` reads the
    // project to find a free lane, and a commit borrows it mutably.
    let take = ops::record_take(&project, source("two"), id, 0, BAR, "Take 2");
    commit(&mut project, take, 3);
    let clips = project.clips_between(id, 0, BAR * 4);
    assert_eq!(clips.len(), 2, "both takes should be there");
    let lengths: Vec<u64> = clips.iter().map(|clip| clip.length_ticks).collect();
    assert_eq!(
        lengths,
        vec![after_first[0], after_first[0]],
        "neither take was trimmed"
    );

    let lanes: std::collections::BTreeSet<u32> = clips.iter().map(|clip| clip.take_lane).collect();
    assert_eq!(lanes.len(), 2, "they should be on different lanes");
    // ⚠ The new take is chosen, because a producer who has just sung something
    // wants to hear it — and every earlier take is one swipe away.
    assert_eq!(comp_at(&comp(&project, id), 0), Some(1));
}

#[test]
fn one_press_of_undo_takes_back_a_whole_take_and_its_choice() {
    let (mut project, id) = session();
    let mut history = wavelyne_project::history::History::new();
    let take = ops::record_take(&project, source("one"), id, 0, BAR, "Take 1");
    let op = commit(&mut project, take, 2);
    history.observe(&op);

    match history.undo(&mut project, AuthorId::nil(), 3) {
        Ok(Some(_)) => {}
        other => panic!("one press of undo did not take it back: {other:?}"),
    }
    assert!(project.clips_between(id, 0, BAR * 4).is_empty());
    assert!(comp(&project, id).is_empty());
}

#[test]
fn two_takes_of_different_lines_can_share_a_lane() {
    // ⚠ Otherwise a session of thirty punch-ins is thirty rows a producer has
    // to scroll past. The lane is free where the new take goes, which is what
    // `next_take_lane` asks.
    let (mut project, id) = session();
    // ⚠ The gesture is built BEFORE the commit: `record_take` reads the
    // project to find a free lane, and a commit borrows it mutably.
    let take = ops::record_take(&project, source("one"), id, 0, BAR, "Take 1");
    commit(&mut project, take, 2);
    // ⚠ The gesture is built BEFORE the commit: `record_take` reads the
    // project to find a free lane, and a commit borrows it mutably.
    let take = ops::record_take(&project, source("two"), id, BAR * 4, BAR, "Take 2");
    commit(&mut project, take, 3);
    let lanes: Vec<u32> = project
        .clips_between(id, 0, BAR * 8)
        .iter()
        .map(|clip| clip.take_lane)
        .collect();
    assert_eq!(lanes, vec![0, 0], "different bars, same lane");
}

#[test]
fn a_project_written_before_comping_still_opens() {
    // ⛔ A `.wavelyne` is a document a producer may have made months ago.
    let track = Track::new(TrackKind::Audio, "Vocal");
    let mut written = match serde_json::to_value(&track) {
        Ok(serde_json::Value::Object(map)) => map,
        other => panic!("a track should serialise to an object: {other:?}"),
    };
    assert!(
        written.remove("comp").is_some() && written.remove("compCrossfadeTicks").is_some(),
        "the fields this test is about should have been there to remove"
    );
    let older: Track = match serde_json::from_value(serde_json::Value::Object(written)) {
        Ok(track) => track,
        Err(error) => panic!("an older track should still parse: {error}"),
    };
    assert!(older.comp.is_empty());
    // ⛔ And it opens with a real crossfade rather than a zero one, or every
    // older session would click the first time it was comped.
    assert_eq!(older.comp_crossfade_ticks, DEFAULT_COMP_CROSSFADE);
}
