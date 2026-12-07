//! ⛔⛔ **THE STRIP'S SEVEN KNOBS ARE SAVED, UNDONE AND SHARED LIKE THE PAN** —
//! the owner's decision of 2026-10-06: *"Add Flipcopy's seven per-strip effects
//! to Wavelyne's mixer engine: 3-band EQ, Room, Echo, Heat and Pitch Mod, each
//! saved, undoable, synced in rooms and automatable."*
//!
//! ▶ Each knob is one `TrackField`, committed as `OpKind::Mix` the way
//! `ops::set_track_pan` commits a pan. These are the four promises that makes,
//! each proved against the model rather than assumed from the shape:
//!
//! 1. **Undo** — a drag is ONE press, and two knobs are two.
//! 2. **Refusal** — a value past the knob's travel, or not a number, decides
//!    nothing.
//! 3. **Save** — a project written before the knobs existed opens with every
//!    knob at zero, and one written with them reads them back.
//! 4. **Room** — a peer's knob arrives, and converges with a concurrent
//!    whole-track write on the same strip.

use wavelyne_project::automation::AutomationTarget;
use wavelyne_project::history::History;
use wavelyne_project::id::{AuthorId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Edit, OpKind, Operation, TrackField};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{StripFx, StripFxField, Track, STRIP_EQ_RANGE_DB};
use wavelyne_project::{file, ops, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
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

/// A session with one track, its history fed the way `Session::commit` feeds it.
fn a_session() -> (Project, History, AuthorId, TrackId) {
    let author = AuthorId::new();
    let mut project = Project::new(author, "Strip", 0);
    let mut history = History::new();
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    history.observe(&commit(&mut project, ops::add_track(track), 1));
    (project, history, author, id)
}

fn fx(project: &Project, track: TrackId) -> StripFx {
    match project.track(track) {
        Some(held) => held.fx,
        None => panic!("the track went away"),
    }
}

/// ⛔ **The three that are pressed, not dragged**: the compressor's switch
/// (TASK-423), Heat's character (TASK-864) and the compressor's source
/// (TASK-867). Each press is its own decision.
fn pressed(knob: StripFxField) -> bool {
    matches!(
        knob,
        StripFxField::CompressorOn | StripFxField::HeatCharacter | StripFxField::CompressorSource
    )
}

/// Somewhere inside each knob's travel that is not its default, three frames
/// apart. ⚠ Across the whole travel, low to high, since TASK-423: the
/// compressor's threshold tops out at 0 dB, where a fraction of the top is
/// three times the same 0.
fn a_setting(knob: StripFxField) -> [f32; 3] {
    let (low, high) = knob.range();
    [0.25, 0.5, 0.75].map(|at| (high - low).mul_add(at, low))
}

/// ⛔⛔ **EVERY KNOB LANDS ON ITS OWN FIELD, AND A DRAG IS ONE UNDO PRESS.**
/// ⚠ Every knob, Granular and the compressor's five settings included
/// (TASK-423); the compressor's SWITCH and Heat's character (TASK-864) are
/// presses, not drags — see `the_compressor_switch_is_one_press_a_press` and
/// `heats_character_is_one_press_a_choice`.
#[test]
fn every_knob_lands_on_its_own_field_and_a_drag_is_one_undo_press() {
    for knob in StripFxField::ALL.into_iter().filter(|knob| !pressed(*knob)) {
        let (mut project, mut history, author, track) = a_session();
        assert!(
            fx(&project, track).is_default(),
            "a new track opened with a knob turned"
        );

        let frames = a_setting(knob);
        for (frame, value) in frames.iter().enumerate() {
            #[allow(clippy::cast_possible_wrap)]
            let at = 10 + frame as i64;
            history.observe(&commit(
                &mut project,
                ops::set_track_fx(track, knob, *value),
                at,
            ));
        }
        let held = fx(&project, track);
        assert!(
            (knob.get(&held) - frames[2]).abs() < f32::EPSILON,
            "{knob:?} did not land: {held:?}"
        );
        // ⚠ And it landed on ITS field and nobody else's.
        for other in StripFxField::ALL.iter().filter(|other| **other != knob) {
            assert!(
                other.get(&held) == other.default_value(),
                "{knob:?} also moved {other:?}"
            );
        }
        assert_eq!(
            history.undo_depth(author),
            2,
            "{knob:?}: the add, and ONE drag — not one press per frame"
        );
        match history.undo(&mut project, author, 20) {
            Ok(Some(_)) => {}
            other => panic!("the undo did not happen: {other:?}"),
        }
        assert!(
            fx(&project, track).is_default(),
            "{knob:?}: one press of undo did not put the knob back where the drag started"
        );
        match history.redo(&mut project, author, 21) {
            Ok(Some(_)) => {}
            other => panic!("the redo did not happen: {other:?}"),
        }
        assert!((knob.get(&fx(&project, track)) - frames[2]).abs() < f32::EPSILON);
    }
}

/// ⛔ **Two different knobs are two decisions**, and two presses take them back
/// one at a time.
#[test]
fn turning_two_knobs_is_two_undo_steps() {
    let (mut project, mut history, author, track) = a_session();
    history.observe(&commit(
        &mut project,
        ops::set_track_fx(track, StripFxField::Room, 0.4),
        10,
    ));
    history.observe(&commit(
        &mut project,
        ops::set_track_fx(track, StripFxField::EqLowDb, -6.0),
        11,
    ));
    assert_eq!(history.undo_depth(author), 3);
    let _ = history.undo(&mut project, author, 20);
    let held = fx(&project, track);
    assert!(held.eq_low_db == 0.0, "the low EQ did not come back first");
    assert!(
        (held.room - 0.4).abs() < f32::EPSILON,
        "the room went with it"
    );
}

/// ⛔ **The knobs coalesce, the way the pan does** — and a click target does
/// not, which is the line `Target::is_continuous` draws: the compressor's
/// switch (TASK-423) is a click.
#[test]
fn every_knob_is_a_dragged_target() {
    let id = TrackId::new();
    for knob in StripFxField::ALL {
        let target = wavelyne_project::Target::TrackField {
            id,
            field: knob.track_field(),
        };
        assert_eq!(
            target.is_continuous(),
            !pressed(knob),
            "{knob:?}: a knob is dragged; the compressor's switch and Heat's character are pressed"
        );
        assert_eq!(knob.track_field().strip_fx(), Some(knob));
    }
    assert_eq!(TrackField::Muted.strip_fx(), None);
}

/// ⛔ **The compressor's switch: each press its own undo step** — TASK-423.
/// On, off and on again is three presses, and three presses of undo put it
/// back to off one at a time.
#[test]
fn the_compressor_switch_is_one_press_a_press() {
    let (mut project, mut history, author, track) = a_session();
    for (at, value) in [(10, 1.0), (11, 0.0), (12, 1.0)] {
        history.observe(&commit(
            &mut project,
            ops::set_track_fx(track, StripFxField::CompressorOn, value),
            at,
        ));
    }
    assert!((fx(&project, track).compressor_on - 1.0).abs() < f32::EPSILON);
    assert_eq!(history.undo_depth(author), 4, "the add and three presses");
    let _ = history.undo(&mut project, author, 20);
    assert!(fx(&project, track).compressor_on == 0.0, "one press undone");
    let _ = history.undo(&mut project, author, 21);
    assert!((fx(&project, track).compressor_on - 1.0).abs() < f32::EPSILON);
}

/// ⛔ **The compressor's source: each choice its own undo step** — TASK-867.
/// Vocal, then Drums, then Bass is three choices, and three presses of undo
/// take them back one at a time, to the General every strip starts on. It
/// lands on its own field, and it survives a save.
#[test]
fn the_compressors_source_is_one_press_a_choice() {
    let (mut project, mut history, author, track) = a_session();
    assert!(
        fx(&project, track).compressor_source == 0.0,
        "a new strip's compressor is on General"
    );
    for (at, value) in [(10, 1.0), (11, 5.0), (12, 3.0)] {
        history.observe(&commit(
            &mut project,
            ops::set_track_fx(track, StripFxField::CompressorSource, value),
            at,
        ));
    }
    let held = fx(&project, track);
    assert!((held.compressor_source - 3.0).abs() < f32::EPSILON);
    for other in StripFxField::ALL
        .iter()
        .filter(|other| **other != StripFxField::CompressorSource)
    {
        assert!(
            other.get(&held) == other.default_value(),
            "the source also moved {other:?}"
        );
    }
    assert_eq!(history.undo_depth(author), 4, "the add and three choices");

    // ⚠ Saved and read back as chosen.
    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("the saved project did not open: {error}"),
    };
    assert!((fx(&reopened.project, track).compressor_source - 3.0).abs() < f32::EPSILON);

    let _ = history.undo(&mut project, author, 20);
    assert!((fx(&project, track).compressor_source - 5.0).abs() < f32::EPSILON);
    let _ = history.undo(&mut project, author, 21);
    assert!((fx(&project, track).compressor_source - 1.0).abs() < f32::EPSILON);
    let _ = history.undo(&mut project, author, 22);
    assert!(fx(&project, track).compressor_source == 0.0);
}

/// ⛔ **A strip written before the sources and Tame opens on General with Tame
/// off** — TASK-867, the roadmap's *General nulls against an old project*: the
/// two fields are absent from every file written before them, and absent
/// means the compressor it always was and no engine.
#[test]
fn a_strip_from_before_the_sources_opens_on_general_with_tame_off() {
    let mut written = match serde_json::to_value(StripFx {
        compressor_on: 1.0,
        heat: 0.4,
        ..StripFx::default()
    }) {
        Ok(serde_json::Value::Object(fields)) => fields,
        other => panic!("a strip is written as an object: {other:?}"),
    };
    assert!(written.remove("compressorSource").is_some());
    assert!(written.remove("tame").is_some());
    let old: StripFx = match serde_json::from_value(serde_json::Value::Object(written)) {
        Ok(fx) => fx,
        Err(error) => panic!("an old strip did not open: {error}"),
    };
    assert!(old.compressor_source == 0.0 && old.tame == 0.0);
    assert!(old.compressor_on == 1.0 && (old.heat - 0.4).abs() < f32::EPSILON);
    // ⚠ And the travel is the six sources, and Tame's whole knob.
    assert_eq!(StripFxField::CompressorSource.range(), (0.0, 5.0));
    assert_eq!(StripFxField::Tame.range(), (0.0, 1.0));
}

/// ⛔ **Heat's character: each choice its own undo step** — TASK-864. Tape,
/// then Clip, then Soft is three choices, and three presses of undo take them
/// back one at a time, to the Heat every strip starts on. It lands on its own
/// field, and it survives a save.
#[test]
fn heats_character_is_one_press_a_choice() {
    let (mut project, mut history, author, track) = a_session();
    assert!(
        fx(&project, track).heat_character == 0.0,
        "a new strip is on Heat"
    );
    for (at, value) in [(10, 1.0), (11, 4.0), (12, 3.0)] {
        history.observe(&commit(
            &mut project,
            ops::set_track_fx(track, StripFxField::HeatCharacter, value),
            at,
        ));
    }
    let held = fx(&project, track);
    assert!((held.heat_character - 3.0).abs() < f32::EPSILON);
    for other in StripFxField::ALL
        .iter()
        .filter(|other| **other != StripFxField::HeatCharacter)
    {
        assert!(
            other.get(&held) == other.default_value(),
            "the character also moved {other:?}"
        );
    }
    assert_eq!(history.undo_depth(author), 4, "the add and three choices");

    // ⚠ Saved and read back as chosen.
    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let reopened = match file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("the saved project did not open: {error}"),
    };
    assert!((fx(&reopened.project, track).heat_character - 3.0).abs() < f32::EPSILON);

    let _ = history.undo(&mut project, author, 20);
    assert!((fx(&project, track).heat_character - 4.0).abs() < f32::EPSILON);
    let _ = history.undo(&mut project, author, 21);
    assert!((fx(&project, track).heat_character - 1.0).abs() < f32::EPSILON);
    let _ = history.undo(&mut project, author, 22);
    assert!(fx(&project, track).heat_character == 0.0);
}

/// ⛔⛔ **A VALUE PAST THE TRAVEL, OR NOT A NUMBER, IS REFUSED — AND DECIDES
/// NOTHING.**
#[test]
fn a_knob_past_its_travel_or_not_a_number_is_refused() {
    let (mut project, _, _, track) = a_session();
    for knob in StripFxField::ALL {
        let (low, high) = knob.range();
        for bad in [
            high + 0.01,
            low - 0.01,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            let before = project.log().operations().len();
            assert!(
                project
                    .commit(ops::set_track_fx(track, knob, bad), 30)
                    .is_err(),
                "{knob:?} accepted {bad}"
            );
            assert_eq!(
                project.log().operations().len(),
                before,
                "a refusal was logged"
            );
            assert!(fx(&project, track).is_default(), "a refusal moved {knob:?}");
        }
        // ⚠ And both ends of the travel are allowed — the range is inclusive.
        for good in [low, high] {
            assert!(
                project
                    .commit(ops::set_track_fx(track, knob, good), 31)
                    .is_ok(),
                "{knob:?} refused its own end {good}"
            );
        }
        let _ = project.commit(ops::set_track_fx(track, knob, knob.default_value()), 32);
    }
    assert!(
        (STRIP_EQ_RANGE_DB - 18.0).abs() < f32::EPSILON,
        "Flipcopy's EQ is ±18 dB"
    );
}

/// ⛔ **A whole-track write is a door to the knobs too**, and it is held to the
/// same travel.
#[test]
fn a_whole_track_write_cannot_smuggle_a_knob_past_its_travel() {
    let (mut project, _, _, track) = a_session();
    let Some(held) = project.track(track).cloned() else {
        panic!("the track is there");
    };
    let mut louder = held.clone();
    louder.fx.heat = 7.0;
    assert!(project.commit(ops::replace_track(louder), 40).is_err());
    let mut fine = held.clone();
    fine.fx.heat = 0.7;
    assert!(project.commit(ops::replace_track(fine), 41).is_ok());
}

/// ⛔⛔ **A PROJECT WRITTEN BEFORE THE KNOBS EXISTED OPENS WITH EVERY KNOB AT
/// ZERO** — and zero is exact bypass, so it sounds as it always did.
#[test]
fn an_old_project_opens_with_every_knob_at_zero() {
    let (project, _, _, track) = a_session();
    let mut manifest: serde_json::Value =
        match serde_json::from_slice(&file::manifest::write(&project, &serde_json::Map::new())) {
            Ok(value) => value,
            Err(error) => panic!("the manifest is JSON: {error}"),
        };
    // ⚠ Take the key out of every track, which is exactly what a file from
    // before this change holds.
    let mut removed = 0;
    if let Some(tracks) = manifest.get_mut("tracks").and_then(|v| v.as_object_mut()) {
        for held in tracks.values_mut() {
            if held.as_object_mut().and_then(|t| t.remove("fx")).is_some() {
                removed += 1;
            }
        }
    }
    assert_eq!(
        removed, 1,
        "the manifest did not carry the knobs where this test looks"
    );
    let bytes = match serde_json::to_vec(&manifest) {
        Ok(bytes) => bytes,
        Err(error) => panic!("it serialises: {error}"),
    };
    let opened = match file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ a project from before the strip knobs did not open: {error}"),
    };
    assert!(
        opened.repairs.is_empty(),
        "an honest old file was repaired: {:?}",
        opened.repairs
    );
    assert!(fx(&opened.project, track).is_default());

    // ⚠ And a file that names only SOME knobs reads the rest as zero rather
    // than refusing the project.
    let partial: StripFx = match serde_json::from_str(r#"{"room":0.5}"#) {
        Ok(value) => value,
        Err(error) => panic!("a partial set of knobs did not read: {error}"),
    };
    assert!((partial.room - 0.5).abs() < f32::EPSILON);
    assert!(partial.eq_low_db == 0.0 && partial.pitch_mod == 0.0);
}

/// ⛔ **What is saved is what comes back**, through the real container.
#[test]
fn the_knobs_survive_a_save_and_a_reopen() {
    let (mut project, _, _, track) = a_session();
    let _ = commit(
        &mut project,
        ops::set_track_fx(track, StripFxField::EqHighDb, -4.5),
        10,
    );
    let _ = commit(
        &mut project,
        ops::set_track_fx(track, StripFxField::PitchMod, 0.3),
        11,
    );
    let bytes = file::to_bytes(&project, &serde_json::Map::new());
    let opened = match file::from_bytes(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("the saved project did not reopen: {error}"),
    };
    let held = fx(&opened.project, track);
    assert!((held.eq_high_db + 4.5).abs() < f32::EPSILON);
    assert!((held.pitch_mod - 0.3).abs() < f32::EPSILON);
}

/// ⛔ **A file holding a knob past its travel is clamped and SAID**, not
/// refused — a producer's project is never lost over one value.
#[test]
fn a_file_with_a_knob_past_its_travel_is_repaired_and_says_so() {
    let (project, _, _, track) = a_session();
    let mut manifest: serde_json::Value =
        match serde_json::from_slice(&file::manifest::write(&project, &serde_json::Map::new())) {
            Ok(value) => value,
            Err(error) => panic!("the manifest is JSON: {error}"),
        };
    if let Some(tracks) = manifest.get_mut("tracks").and_then(|v| v.as_object_mut()) {
        for held in tracks.values_mut() {
            if let Some(knobs) = held.get_mut("fx").and_then(|v| v.as_object_mut()) {
                knobs.insert("echo".to_owned(), serde_json::json!(40.0));
            }
        }
    }
    let bytes = serde_json::to_vec(&manifest).unwrap_or_default();
    let opened = match file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("a file with one knob out of range was refused whole: {error}"),
    };
    assert!((fx(&opened.project, track).echo - 1.0).abs() < f32::EPSILON);
    assert!(
        opened.repairs.iter().any(|said| said.contains("echo")),
        "the clamp was not named: {:?}",
        opened.repairs
    );
}

/// ⛔ **A lane can name each knob**, and a lane's 0..1 is the knob's travel —
/// the EQ's flat centre is a lane at one half.
#[test]
fn a_lane_names_each_knob_and_spans_its_travel() {
    for knob in StripFxField::ALL {
        let target = AutomationTarget::for_strip(knob);
        assert_eq!(target.strip_fx(), Some(knob));
        let (low, high) = knob.range();
        assert!((knob.at_lane(0.0) - low).abs() < 1e-6);
        assert!((knob.at_lane(1.0) - high).abs() < 1e-6);
        assert!((knob.to_lane(knob.at_lane(0.3)) - 0.3).abs() < 1e-6);
    }
    assert!(StripFxField::EqMidDb.at_lane(0.5).abs() < 1e-6);
    assert!(StripFxField::Room.at_lane(f32::NAN) == 0.0);
    assert_eq!(AutomationTarget::Volume.strip_fx(), None);
    let Ok(wire) = serde_json::to_string(&AutomationTarget::Room) else {
        panic!("a target serialises");
    };
    assert_eq!(wire, r#"{"on":"room"}"#);

    // ⚠ And a lane on a knob is a lane the model accepts and keeps.
    let (mut project, _, _, track) = a_session();
    let point = wavelyne_project::automation::AutomationPoint {
        tick: 0,
        value: 0.75,
        curve: 0.0,
    };
    let gesture = ops::set_automation(&project, track, AutomationTarget::Heat, vec![point]);
    let _ = commit(&mut project, gesture, 50);
    let Some(held) = project.track(track) else {
        panic!("the track is there");
    };
    assert!(held
        .automation
        .iter()
        .any(|lane| lane.target == AutomationTarget::Heat));
}

// ─────────────────────────────────────────────────────────────────────────────
// ⛔ The room
// ─────────────────────────────────────────────────────────────────────────────

/// One machine in the room, as `a_whole_write_and_a_field_write_converge.rs`
/// builds it.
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

    fn commit(&mut self, gesture: ops::Gesture) -> Operation {
        let operation = match self.project.commit(gesture, 1) {
            Ok(Some(operation)) => operation,
            other => panic!("the local gesture did not land: {other:?}"),
        };
        self.sync.wrote(&operation);
        operation
    }

    /// A peer's operation arriving ON THE WIRE, exactly as `Session::admit`
    /// handles it.
    fn receive(&mut self, operation: &Operation, from: &PeerId) {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
        let battle = Battle::default();
        let clock = self.project.log().lamport();
        let verdict = match self.sync.admit(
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
        ) {
            Ok(verdict) => verdict,
            Err(error) => panic!("the peer's knob was refused: {error}"),
        };
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                panic!("the admitted knob would not apply: {error}");
            }
        }
    }
}

/// ⛔⛔ **A PEER'S KNOB ARRIVES** — and a concurrent whole-track write on the
/// same strip converges on both machines, whichever order they arrive in.
#[test]
fn a_knob_turned_in_a_room_reaches_the_peer_and_converges() {
    let mut base = Project::new(AuthorId::new(), "Room", 0);
    let track = Track::new(TrackKind::Audio, "Vocal");
    let id = track.id;
    let _ = commit(&mut base, ops::add_track(track), 1);

    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));

    // Ana turns the room up; Ben, at the same moment, renames the track with a
    // whole-track write (which carries Ben's stale room of zero).
    let knob = ana.commit(ops::set_track_fx(id, StripFxField::Room, 0.6));
    let Some(held) = ben.project.track(id) else {
        panic!("the track is there");
    };
    let mut renamed = held.clone();
    renamed.name = "Lead".to_owned();
    let whole = ben.commit(ops::replace_track(renamed));

    ana.receive(&whole, &from_ben);
    ben.receive(&knob, &from_ana);

    for machine in [&ana, &ben] {
        let Some(held) = machine.project.track(id) else {
            panic!("the track is there");
        };
        assert_eq!(held.name, "Lead", "the rename was lost on one machine");
    }
    let (a, b) = (fx(&ana.project, id), fx(&ben.project, id));
    assert_eq!(
        a, b,
        "⛔⛔ the two machines disagree about the strip's knobs: {a:?} against {b:?}"
    );
}

/// ⛔ **And a knob alone, sent and received, is the knob on the other side.**
#[test]
fn a_peer_hears_the_knob_that_was_turned() {
    let mut base = Project::new(AuthorId::new(), "Room", 0);
    let track = Track::new(TrackKind::Audio, "Keys");
    let id = track.id;
    let _ = commit(&mut base, ops::add_track(track), 1);
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    for (knob, value) in [
        (StripFxField::EqLowDb, 9.0),
        (StripFxField::Echo, 0.35),
        (StripFxField::Heat, 0.8),
    ] {
        let operation = ana.commit(ops::set_track_fx(id, knob, value));
        ben.receive(&operation, &PeerId::new("ana"));
        assert!(
            (knob.get(&fx(&ben.project, id)) - value).abs() < f32::EPSILON,
            "{knob:?} did not reach the peer"
        );
    }
    assert_eq!(fx(&ana.project, id), fx(&ben.project, id));
}
