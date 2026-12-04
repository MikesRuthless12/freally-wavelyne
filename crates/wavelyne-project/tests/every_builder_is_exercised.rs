//! ⛔ **Every builder in [`wavelyne_project::ops`] is committed at least once, and
//! the result is checked.**
//!
//! # Why this exists
//!
//! The review of this phase found that sixteen of the mutation builders had no
//! caller anywhere — and the cost was not the builders. It was what they were
//! the **only route to**: `ProjectField::TrackOrder` and `Target::AudioSource`
//! could be constructed by nothing else, so the arms of `Project::check` and
//! `Project::write` that handle them were unreachable, and **no test ran a line
//! of them.**
//!
//! ⚠ That is HANDOFF trap 15 wearing different clothes: a `match` arm nothing
//! selects looks exactly like one that works. `apply` is the only function in
//! the product that changes project state, so an arm of it that has never
//! executed is the single worst place in this crate for a bug to hide.
//!
//! ⛔ **So the rule is: a builder either has a caller, or it has a line here.**
//! Deleting them was the alternative and it is worse — Phase 4's arrangement
//! view is written against exactly this surface, and re-adding a builder later
//! means re-deciding its granularity, which is a product decision this phase
//! already made.

use wavelyne_project::clip::{Clip, ClipContent, Fade};
use wavelyne_project::history::History;
use wavelyne_project::id::{AudioSourceId, AuthorId, ClipId, MidiSourceId, NoteId, TrackId};
use wavelyne_project::op::{Edit, OpKind, Operation, TrackField};
use wavelyne_project::ops;
use wavelyne_project::project::{
    LoopSpan, Marker, Project, ProjectSettings, TempoCurve, TempoMark, TimeSigMark,
};
use wavelyne_project::source::{AudioSource, MidiSource};
use wavelyne_project::track::{
    Device, DeviceChain, DeviceKind, Domain, Track, TrackKind, DEFAULT_TRACK_HEIGHT,
};

// ⚠ Linked, deliberately unnamed here — see `every_mutation_is_an_op.rs`.
use serde as _;
use serde_json as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

const BAR: u64 = 3840;

/// The id of the entity an operation added.
///
/// ⚠ Read out of the operation, which is what a real caller does too — nothing
/// here reaches around the log. ⛔ `panic!` rather than `expect`:
/// `clippy::expect_used` is denied and its test exemption does not reach a free
/// function in an integration test binary.
fn added_track(operation: &Operation) -> TrackId {
    for edit in &operation.edits {
        if let wavelyne_project::Value::Track(track) = &edit.after {
            return track.id;
        }
    }
    panic!("the operation carried no track");
}

/// The same, for a clip.
fn added_clip(operation: &Operation) -> ClipId {
    for edit in &operation.edits {
        if let wavelyne_project::Value::Clip(clip) = &edit.after {
            return clip.id;
        }
    }
    panic!("the operation carried no clip");
}

/// Commits a gesture, or says exactly what went wrong.
fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), timestamp: i64) -> Operation {
    match project.commit(gesture, timestamp) {
        Ok(Some(operation)) => operation,
        Ok(None) => panic!("the gesture changed nothing, so it was not recorded"),
        Err(error) => panic!("the gesture was refused: {error}"),
    }
}

/// A project with one track, one pattern, one set of samples and one clip.
struct Fixture {
    project: Project,
    author: AuthorId,
    track: TrackId,
    second_track: TrackId,
    pattern: MidiSourceId,
    samples: AudioSourceId,
    clip: ClipId,
}

fn fixture() -> Fixture {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Builders", 0);

    let track = Track::new(TrackKind::Midi, "Drums");
    let track_id = track.id;
    commit(&mut project, ops::add_track(track), 1);

    let second = commit(
        &mut project,
        ops::add_new_track(TrackKind::Audio, "Vocal"),
        2,
    );
    let second_track = added_track(&second);

    let mut pattern = MidiSource::empty("Verse", BAR);
    let pattern_id = pattern.id;
    let note = ops::note(author, 0, 240, 36, 100);
    pattern.notes.insert(note.id, note);
    commit(&mut project, ops::add_midi_source(pattern), 3);

    let samples = AudioSource {
        id: AudioSourceId::new(),
        name: "Take 1".to_owned(),
        path: Some("/takes/one.wav".to_owned()),
        embedded: false,
        channels: 2,
        sample_rate: 48_000,
        frames: 480_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let samples_id = samples.id;
    commit(&mut project, ops::add_audio_source(samples), 4);

    let placed = commit(
        &mut project,
        ops::place_pattern(track_id, pattern_id, 0, BAR, "Verse 1"),
        5,
    );
    let clip = added_clip(&placed);

    Fixture {
        project,
        author,
        track: track_id,
        second_track,
        pattern: pattern_id,
        samples: samples_id,
        clip,
    }
}

#[test]
fn every_project_builder_reaches_the_project() {
    let mut f = fixture();

    commit(&mut f.project, ops::rename_project("Night session"), 10);
    assert_eq!(f.project.name(), "Night session");

    commit(&mut f.project, ops::set_tempo(142.0), 11);
    assert!((f.project.tempo() - 142.0).abs() < f64::EPSILON);

    commit(&mut f.project, ops::set_loop(BAR, BAR * 5, true), 12);
    assert_eq!(
        f.project.loop_span(),
        LoopSpan {
            start: BAR,
            end: BAR * 5,
            enabled: true,
        }
    );

    // ⛔ The compound header fields. Until this phase's review, NOTHING could
    // change any of these — `Template::open` silently dropped all of them.
    let map = vec![
        TempoMark {
            tick: 0,
            bpm: 90.0,
            curve: TempoCurve::Instant,
        },
        TempoMark {
            tick: BAR * 8,
            bpm: 174.0,
            curve: TempoCurve::Linear,
        },
    ];
    commit(&mut f.project, ops::set_tempo_map(map.clone()), 13);
    assert_eq!(f.project.tempo_map(), map.as_slice());

    let metre = vec![TimeSigMark {
        tick: 0,
        numerator: 7,
        denominator: 8,
    }];
    commit(&mut f.project, ops::set_time_sig_map(metre.clone()), 14);
    assert_eq!(f.project.time_sig_map(), metre.as_slice());

    let markers = vec![Marker {
        tick: BAR * 4,
        name: "Drop".to_owned(),
        color: 0x00FF_0055,
        action: wavelyne_project::project::MarkerAction::None,
    }];
    commit(&mut f.project, ops::set_markers(markers.clone()), 15);
    assert_eq!(f.project.markers(), markers.as_slice());

    let settings = ProjectSettings {
        snap: "sixteenth".to_owned(),
        metronome: true,
        //  The scale rides in the settings — one whole-entity write, so the
        // picker cannot turn snapping off on its way past.
        scale: wavelyne_project::project::Scale {
            root: 2,
            kind: wavelyne_project::project::ScaleKind::Dorian,
        },
        // ⚠ B5-9's lock, carried through the same whole-entity write.
        scale_lock: true,
        // ⛔ The seed rides in the same whole-entity write, so a re-roll cannot
        // turn snapping off on its way past.
        seed: 0x0BAD_C0DE,
        // ⚠ TASK-866: and the mixer's view, in the same whole-entity write.
        mixer_view: "simple".to_owned(),
        // ⚠ TASK-869: and the master's effects held off.
        master_effects_off: true,
    };
    commit(&mut f.project, ops::set_settings(settings.clone()), 16);
    assert_eq!(f.project.settings(), &settings);

    let chain = DeviceChain {
        devices: vec![Device {
            id: wavelyne_project::id::DeviceId::new(),
            kind: DeviceKind::Stock {
                type_id: "limiter".to_owned(),
            },
            domain: Domain::Audio,
            enabled: true,
            state: Vec::new(),
            params: Vec::new(),
            samples: Vec::new(),
            group: None,
            preset_name: None,
            latency_samples: 0,
        }],
    };
    commit(&mut f.project, ops::set_master_chain(chain.clone()), 17);
    assert_eq!(f.project.master_chain(), &chain);
}

#[test]
fn every_track_builder_reaches_the_track() {
    let mut f = fixture();

    commit(&mut f.project, ops::rename_track(f.track, "Kit"), 20);
    assert_eq!(f.project.track(f.track).unwrap().name, "Kit");

    commit(
        &mut f.project,
        ops::set_track_color(f.track, 0x0012_3456),
        21,
    );
    assert_eq!(f.project.track(f.track).unwrap().color, 0x0012_3456);

    commit(&mut f.project, ops::set_track_gain(f.track, -6.0), 22);
    assert!((f.project.track(f.track).unwrap().gain_db + 6.0).abs() < f32::EPSILON);

    commit(&mut f.project, ops::set_track_pan(f.track, -0.5), 23);
    assert!((f.project.track(f.track).unwrap().pan + 0.5).abs() < f32::EPSILON);

    for (field, read) in [
        (TrackField::Muted, 0_u8),
        (TrackField::Soloed, 1),
        (TrackField::Armed, 2),
        (TrackField::Monitor, 3),
        (TrackField::Frozen, 4),
    ] {
        commit(
            &mut f.project,
            ops::set_track_flag(f.track, field, true),
            24,
        );
        let track = f.project.track(f.track).unwrap();
        let on = match read {
            0 => track.muted,
            1 => track.soloed,
            2 => track.armed,
            3 => track.monitor,
            _ => track.frozen,
        };
        assert!(on, "{field:?} did not reach the track");
    }

    // ⛔ **The arm that nothing could reach.** `ProjectField::TrackOrder` is
    // constructible only through this builder, so `write`'s `mem::take` swap —
    // the one arm in the whole function with non-trivial logic — had never run.
    let reversed = vec![f.second_track, f.track];
    commit(&mut f.project, ops::reorder_tracks(reversed.clone()), 25);
    let order: Vec<TrackId> = f.project.tracks().iter().map(|track| track.id).collect();
    assert_eq!(order, reversed);

    // ⚠ And undo puts the order back, which is what the `before` it hands out
    // is for.
    let mut history = History::from_log(f.project.log().operations());
    history.undo(&mut f.project, f.author, 26).unwrap().unwrap();
    let order: Vec<TrackId> = f.project.tracks().iter().map(|track| track.id).collect();
    assert_eq!(order, vec![f.track, f.second_track]);
}

#[test]
fn an_order_naming_a_track_that_is_not_there_lands_without_it() {
    // ⛔⛔ **CHANGED, DELIBERATELY — CRPA2, RC review of 2026-09-24.** ▶ This
    // test was `an_order_naming_a_track_that_is_not_there_is_refused`, and the
    // refusal was the defect: a peer's reorder built before this machine's
    // delete reached them landed there and was refused here, so the two orders
    // differed for good. ⚠ What the refusal protected — `tracks()` never short
    // of a track — the write arm now guarantees for EVERY order: unknown ids are
    // dropped, and a track the order omits is appended. Both assertions below
    // are that guarantee.
    let mut f = fixture();
    let result = f.project.commit(
        ops::reorder_tracks(vec![f.second_track, TrackId::new()]),
        30,
    );
    assert!(result.is_ok(), "{result:?}");
    let order: Vec<TrackId> = f.project.tracks().iter().map(|track| track.id).collect();
    assert_eq!(
        order,
        vec![f.second_track, f.track],
        "⛔ the unknown id is dropped and the track the order omitted is still drawn"
    );
}

#[test]
fn every_source_and_clip_builder_reaches_the_project() {
    let mut f = fixture();

    commit(
        &mut f.project,
        ops::rename_midi_source(f.pattern, "Chorus"),
        40,
    );
    assert_eq!(f.project.midi_source(f.pattern).unwrap().name, "Chorus");

    // ⛔ TASK-380A: the drum grid's swing is the pattern's, kept, undone, and
    // refused past 75 %.
    commit(&mut f.project, ops::set_pattern_swing(f.pattern, 16), 41);
    assert_eq!(f.project.midi_source(f.pattern).unwrap().swing, 16);
    assert!(
        f.project
            .commit(ops::set_pattern_swing(f.pattern, 26), 42)
            .is_err(),
        "a swing past 75 % was taken"
    );
    assert_eq!(f.project.midi_source(f.pattern).unwrap().swing, 16);

    // ⛔ `Target::AudioSource` is constructible only through `add_audio_source`,
    // so this is the only thing that runs its write arm.
    assert_eq!(f.project.audio_source(f.samples).unwrap().channels, 2);

    // An audio clip, which is the other half of `ClipContent`.
    let audio_clip = Clip {
        id: ClipId::new(),
        track_id: f.second_track,
        start_tick: 0,
        length_ticks: BAR * 2,
        content_offset_ticks: 0,
        loop_enabled: false,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: "Take 1".to_owned(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        take_lane: 0,
        lyric_snapshot: None,
        content: ClipContent::Audio {
            source_id: f.samples,
            source_start_frame: 0,
            stretch: wavelyne_project::clip::StretchMode::Off,
            transpose_semis: 0,
            warp_markers: Vec::new(),
            reversed: false,
            normalized: false,
            pitch_moves: Vec::new(),
        },
    };
    let audio_id = audio_clip.id;
    commit(&mut f.project, ops::add_clip(audio_clip), 41);
    assert_eq!(f.project.clip_count(), 2);

    commit(&mut f.project, ops::rename_clip(f.clip, "Verse A"), 42);
    assert_eq!(f.project.clip(f.clip).unwrap().name, "Verse A");

    // ⚠ Plural on purpose: dragging a selection is one gesture.
    let moved = commit(
        &mut f.project,
        ops::move_clips(&[(f.clip, BAR * 4), (audio_id, BAR * 8)]),
        43,
    );
    assert_eq!(moved.target_count(), 2, "one operation, two targets");
    assert_eq!(f.project.clip(f.clip).unwrap().start_tick, BAR * 4);
    assert_eq!(f.project.clip(audio_id).unwrap().start_tick, BAR * 8);

    // ⚠ A trim moves the content offset with the edge, or the material slides.
    // ⚠ Built before the commit borrows the project mutably: `trim_clip`
    // reads the clip's current start itself now.
    let trim = ops::trim_clip(&f.project, f.clip, BAR * 4 + 240, BAR - 240, 240);
    let trimmed = commit(&mut f.project, trim, 44);
    assert_eq!(trimmed.target_count(), 3);
    let clip = f.project.clip(f.clip).unwrap();
    assert_eq!(clip.start_tick, BAR * 4 + 240);
    assert_eq!(clip.length_ticks, BAR - 240);
    assert_eq!(clip.content_offset_ticks, 240);

    commit(&mut f.project, ops::remove_clips(&[audio_id]), 45);
    assert_eq!(f.project.clip_count(), 1);
    assert!(f.project.clip(audio_id).is_none());
}

#[test]
fn every_note_builder_reaches_the_pattern() {
    let mut f = fixture();
    let author = f.author;

    let added = commit(
        &mut f.project,
        ops::add_notes(
            f.pattern,
            vec![
                ops::note(author, 960, 240, 38, 90),
                ops::note(author, 1920, 240, 42, 80),
            ],
        ),
        50,
    );
    assert_eq!(added.target_count(), 2);
    assert_eq!(f.project.midi_source(f.pattern).unwrap().notes.len(), 3);

    let ids: Vec<NoteId> = f
        .project
        .midi_source(f.pattern)
        .unwrap()
        .notes_in_time_order()
        .iter()
        .map(|note| note.id)
        .collect();

    let moved = commit(
        &mut f.project,
        ops::move_notes(f.pattern, &[(ids[0], 120), (ids[1], 1080)]),
        51,
    );
    assert_eq!(moved.target_count(), 2);
    let pattern = f.project.midi_source(f.pattern).unwrap();
    assert_eq!(pattern.notes[&ids[0]].start_tick, 120);
    assert_eq!(pattern.notes[&ids[1]].start_tick, 1080);

    commit(
        &mut f.project,
        ops::set_velocities(f.pattern, &[(ids[0], 127)]),
        52,
    );
    assert_eq!(
        f.project.midi_source(f.pattern).unwrap().notes[&ids[0]].velocity,
        127
    );

    commit(&mut f.project, ops::remove_notes(f.pattern, &[ids[2]]), 53);
    assert_eq!(f.project.midi_source(f.pattern).unwrap().notes.len(), 2);
}

#[test]
fn a_plain_new_track_opens_with_oscillates_defaults() {
    // ⚠ `add_new_track` is the convenience over `add_track`, and the defaults it
    // carries are the ones a producer would otherwise have to set every time.
    let mut project = Project::new(AuthorId::new(), "Defaults", 0);
    commit(
        &mut project,
        ops::add_new_track(TrackKind::Audio, "Vocal"),
        1,
    );

    let track = project.tracks()[0];
    assert_eq!(track.name, "Vocal");
    assert_eq!(track.height, DEFAULT_TRACK_HEIGHT);
    // ⛔ Never armed, never monitoring. Feedback the moment an input is chosen.
    assert!(!track.armed);
    assert!(!track.monitor);
}

// ─────────────────────────────────────────────────────────────────────────────
// Phase 4 — the arrangement view's own surface
//
// ⛔ Every builder added for TASK-045A and TASK-048 to TASK-050 is committed
// here, for the reason in this file's header: a builder with no caller is a
// `match` arm in `Project::apply` that has never executed.
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn the_timeline_can_be_dragged_longer_and_never_past_two_hours() {
    // ⛔ TASK-045A, owner's requirement. The length is not fixed at creation and
    // the ceiling is a product decision, said out loud.
    let mut f = fixture();
    let was = f.project.length_ticks();

    commit(&mut f.project, ops::set_length(BAR * 400), 60);
    assert_eq!(f.project.length_ticks(), BAR * 400);

    // ⚠ And it goes back, because the `before` was reconciled from what the
    // project actually held rather than guessed by the builder.
    let mut history = History::from_log(f.project.log().operations());
    history.undo(&mut f.project, f.author, 61).unwrap().unwrap();
    assert_eq!(f.project.length_ticks(), was);

    // ⛔ Past the ceiling is refused with a sentence naming the limit, not
    // clamped silently to somewhere the producer did not drag to.
    let refused = f.project.commit(ops::set_length(u64::MAX / 2), 62);
    let message = match refused {
        Err(error) => error.to_string(),
        other => panic!("a two-hundred-hour project was accepted: {other:?}"),
    };
    assert!(message.contains("120"), "{message}");
    assert_eq!(f.project.length_ticks(), was, "and nothing was written");
}

#[test]
fn a_clip_cannot_be_dropped_past_the_end_of_the_ceiling() {
    // ⚠ The same limit reached from the other direction — TASK-049's drop, and
    // the reason the check lives in `apply` rather than in the drop handler.
    let mut f = fixture();
    let beyond = f.project.max_length_ticks() + 1;
    let result = f.project.commit(ops::move_clips(&[(f.clip, beyond)]), 63);
    assert!(result.is_err(), "{result:?}");
    assert_eq!(f.project.clip(f.clip).unwrap().start_tick, 0);
}

#[test]
fn a_track_can_be_folded_into_a_group_and_never_into_itself() {
    // ⛔ TASK-050. A group is a real bus, and the relationship is on the track.
    let mut f = fixture();
    let group = added_track(&commit(
        &mut f.project,
        ops::add_new_track(TrackKind::Group, "Drums bus"),
        70,
    ));

    let gesture = ops::set_track_parent(&f.project, f.track, Some(group))
        .expect("a track can be folded into a group");
    commit(&mut f.project, gesture, 71);
    assert_eq!(f.project.track(f.track).unwrap().parent_id, Some(group));

    // ⛔ A cycle is refused by the builder, before anything can commit it. A
    // track that is its own ancestor is silence plus an unbounded walk.
    assert!(ops::set_track_parent(&f.project, group, Some(group)).is_none());
    assert!(ops::set_track_parent(&f.project, group, Some(f.track)).is_none());

    // And it comes back out again.
    let out = ops::set_track_parent(&f.project, f.track, None).expect("and out again");
    commit(&mut f.project, out, 72);
    assert_eq!(f.project.track(f.track).unwrap().parent_id, None);
}

#[test]
fn a_track_height_drag_reaches_the_track() {
    let mut f = fixture();
    commit(&mut f.project, ops::set_track_height(f.track, 220), 73);
    assert_eq!(f.project.track(f.track).unwrap().height, 220);
}

#[test]
fn a_dropped_file_is_one_operation_and_one_undo_press() {
    // ⛔ TASK-049. The source and the clip that plays it arrive together, and
    // the order of the two edits is what makes the second one legal — see
    // `ops::import_audio`.
    let mut f = fixture();
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Guitar DI".to_owned(),
        path: Some("/samples/guitar.wav".to_owned()),
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 96_000,
        peaks_chunk: None,
        sha256: [0; 32],
        need: None,
        recorded: false,
    };
    let source_id = source.id;
    let before = f.project.clip_count();

    let dropped = commit(
        &mut f.project,
        ops::import_audio(source, f.second_track, BAR * 2, BAR * 2, "Guitar DI"),
        80,
    );
    assert_eq!(dropped.target_count(), 2, "one gesture, two edits");
    assert_eq!(f.project.clip_count(), before + 1);
    assert!(f.project.audio_source(source_id).is_some());

    // ⚠ One press takes both back — the clip AND the source it brought with it.
    let mut history = History::from_log(f.project.log().operations());
    history.undo(&mut f.project, f.author, 81).unwrap().unwrap();
    assert_eq!(f.project.clip_count(), before);
    assert!(f.project.audio_source(source_id).is_none());
}

#[test]
fn a_clip_dropped_on_a_track_that_already_holds_the_source_needs_no_import() {
    let mut f = fixture();
    commit(
        &mut f.project,
        ops::place_audio(f.second_track, f.samples, BAR, BAR, "Take 1"),
        82,
    );
    assert_eq!(f.project.clips_on(f.second_track).len(), 1);
}

#[test]
fn moving_a_clip_to_another_track_takes_it_off_the_first_one() {
    // ⛔ The seam question, not the function question: `clips_on` is answered
    // from a derived index, so a move that updated the clip and not the index
    // would leave the clip drawn on BOTH tracks — and every unit test of the
    // clip itself would still pass.
    let mut f = fixture();
    let gesture = ops::move_clips_to(&f.project, &[(f.clip, f.second_track, BAR * 3)]);
    commit(&mut f.project, gesture, 90);
    assert!(
        f.project.clips_on(f.track).is_empty(),
        "still on the old track"
    );
    let landed = f.project.clips_on(f.second_track);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].id, f.clip);
    assert_eq!(landed[0].start_tick, BAR * 3);
}

#[test]
fn a_split_leaves_two_clips_that_play_the_material_continuously() {
    // ⛔ TASK-048's blade. The right-hand piece's content offset has to move by
    // exactly as much as its start did, or it replays from the beginning — the
    // bug that makes a split sound like a stutter.
    let mut f = fixture();
    let gesture = ops::split_clip(&f.project, f.clip, BAR / 2).expect("a cut inside the clip");
    let cut = commit(&mut f.project, gesture, 91);
    assert_eq!(cut.target_count(), 2);
    assert_eq!(f.project.clip_count(), 2);

    let pieces = f.project.clips_on(f.track);
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].length_ticks, BAR / 2);
    assert_eq!(pieces[1].start_tick, BAR / 2);
    assert_eq!(pieces[1].content_offset_ticks, BAR / 2);
    // ⚠ And together they still cover exactly what the one clip covered.
    assert_eq!(pieces[0].start_tick, 0);
    assert_eq!(pieces[1].end_tick(), BAR);

    // ⚠ A cut on an edge is a gesture that does nothing, not an error.
    assert!(ops::split_clip(&f.project, f.clip, 0).is_none());
    assert!(ops::split_clip(&f.project, f.clip, BAR * 99).is_none());
}

#[test]
fn a_copy_is_a_new_clip_pointing_at_the_same_pattern() {
    // ⛔ `Ctrl`-drag copies the PLACEMENT, never the material — § 2.4b.
    let mut f = fixture();
    let gesture = ops::duplicate_clips(&f.project, &[(f.clip, f.track, BAR * 4)]);
    let copied = commit(&mut f.project, gesture, 92);
    assert_eq!(copied.target_count(), 1);
    assert_eq!(f.project.clip_count(), 2);
    assert_eq!(f.project.placements_of(f.pattern), 2);
    assert_eq!(
        f.project.midi_sources().count(),
        1,
        "a copy must not fork the pattern"
    );
}

#[test]
fn every_clip_property_a_producer_edits_reaches_the_clip() {
    let mut f = fixture();

    commit(&mut f.project, ops::set_clip_gain(f.clip, -4.5), 93);
    assert!((f.project.clip(f.clip).unwrap().gain_db + 4.5).abs() < f32::EPSILON);

    commit(&mut f.project, ops::set_clip_muted(f.clip, true), 94);
    assert!(f.project.clip(f.clip).unwrap().muted);

    commit(&mut f.project, ops::set_clip_loop(f.clip, false), 95);
    assert!(!f.project.clip(f.clip).unwrap().loop_enabled);

    let colour = ops::set_clip_color(&f.project, f.clip, Some(0x00AB_CDEF)).expect("a colour");
    commit(&mut f.project, colour, 96);
    assert_eq!(f.project.clip(f.clip).unwrap().color, Some(0x00AB_CDEF));

    let fades = ops::set_clip_fades(
        &f.project,
        f.clip,
        Fade {
            length_ticks: 240,
            curve: wavelyne_project::clip::FadeCurve::EqualPower,
        },
        Fade {
            length_ticks: 480,
            curve: wavelyne_project::clip::FadeCurve::Logarithmic,
        },
    )
    .expect("both fades");
    commit(&mut f.project, fades, 97);
    let clip = f.project.clip(f.clip).unwrap();
    assert_eq!(clip.fade_in.length_ticks, 240);
    assert_eq!(clip.fade_out.length_ticks, 480);
    assert_eq!(
        clip.fade_out.curve,
        wavelyne_project::clip::FadeCurve::Logarithmic
    );
}

#[test]
fn the_window_query_finds_a_clip_that_started_before_the_window() {
    // ⛔ The one the naive filter drops. A two-bar clip beginning at bar 1 is
    // still playing at bar 2, and a window starting at bar 2 that misses it
    // draws a hole in the middle of somebody's arrangement.
    let mut f = fixture();
    commit(
        &mut f.project,
        ops::place_pattern(f.track, f.pattern, BAR * 4, BAR * 8, "Long"),
        100,
    );

    let visible = f.project.clips_between(f.track, BAR * 6, BAR * 7);
    assert_eq!(visible.len(), 1, "the long clip is playing at bar 7");
    assert_eq!(visible[0].start_tick, BAR * 4);

    // ⚠ And a window entirely past it finds nothing.
    assert!(f
        .project
        .clips_between(f.track, BAR * 20, BAR * 21)
        .is_empty());
    // ⚠ An empty window is empty, not everything.
    assert!(f.project.clips_between(f.track, BAR, BAR).is_empty());
}

#[test]
fn the_master_fader_is_a_project_field_so_it_is_undoable_and_saved() {
    // ⛔ It was neither. The master was the one control in the mixer with no
    // `Track` behind it, so a session mixed to −3 dB opened at unity the next
    // morning — see `op::ProjectField::MasterGainDb`.
    let mut f = fixture();

    commit(&mut f.project, ops::set_master_gain(-3.0), 110);
    commit(&mut f.project, ops::set_master_pan(0.25), 111);
    assert!((f.project.master_gain_db() + 3.0).abs() < f32::EPSILON);
    assert!((f.project.master_pan() - 0.25).abs() < f32::EPSILON);

    // ⚠ And it is in the file, which is the half that was actually missing.
    let bytes = wavelyne_project::file::to_bytes(&f.project, &serde_json::Map::new());
    let reopened = wavelyne_project::file::from_bytes(&bytes).unwrap().project;
    assert!((reopened.master_gain_db() + 3.0).abs() < f32::EPSILON);

    // ⛔ A `NaN` from a hostile file is refused, like every other gain.
    assert!(f
        .project
        .commit(ops::set_master_gain(f32::NAN), 112)
        .is_err());
}

#[test]
fn the_three_lyric_builders_are_committed_and_checked() {
    // ⛔ TASK-118, § F-14. `ops::set_lyrics`, `ops::remove_lyrics` and
    // `ops::set_lyric_snapshot` are the only route to `Target::Lyrics` and to
    // `Clip::lyric_snapshot`, so without a line here the `Project::write` and
    // `Project::check` arms behind them have never executed — which is exactly
    // the shape this file exists to prevent.
    let mut f = fixture();

    let sheet = wavelyne_project::lyrics::LyricTrack {
        id: wavelyne_project::LyricTrackId::new(),
        linked_track_id: f.second_track,
        name: "Verse A".to_owned(),
        lines: vec![wavelyne_project::lyrics::LyricLine {
            start_tick: 0,
            end_tick: BAR,
            text: "cold iron under the door".to_owned(),
            syllables: vec![wavelyne_project::lyrics::LyricSyllable {
                tick: 0,
                text: "cold".to_owned(),
            }],
        }],
    };
    let sheet_id = sheet.id;
    commit(&mut f.project, ops::set_lyrics(sheet), 120);
    assert_eq!(
        f.project
            .lyric_track(sheet_id)
            .map(|found| found.name.clone()),
        Some("Verse A".to_owned())
    );
    assert_eq!(
        f.project.lyrics_for(f.second_track).map(|found| found.id),
        Some(sheet_id)
    );

    // ⛔ The snapshot, and the count that guards the deletion.
    let gesture = ops::set_lyric_snapshot(&f.project, f.clip, Some(sheet_id))
        .expect("the clip is in the project");
    commit(&mut f.project, gesture, 121);
    assert_eq!(
        f.project.clip(f.clip).and_then(|clip| clip.lyric_snapshot),
        Some(sheet_id)
    );
    assert_eq!(f.project.snapshots_of(sheet_id), 1);

    // ⚠ And it survives the file, which is the half a `serde(skip)` would eat.
    let bytes = wavelyne_project::file::to_bytes(&f.project, &serde_json::Map::new());
    let reopened = wavelyne_project::file::from_bytes(&bytes).unwrap().project;
    assert_eq!(reopened.snapshots_of(sheet_id), 1);

    commit(&mut f.project, ops::remove_lyrics(sheet_id), 122);
    assert!(f.project.lyric_track(sheet_id).is_none());
    // ⚠ The take still names the sheet it was cut against. The model does not
    // clear it — see `Project::write`'s `Target::Lyrics` arm for why that would
    // make one deletion un-undoable in one press.
    assert_eq!(
        f.project.clip(f.clip).and_then(|clip| clip.lyric_snapshot),
        Some(sheet_id)
    );
}
