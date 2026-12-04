//! ⛔⛔ **A FACTORY INSTRUMENT IS STILL ITSELF AFTER ITS FIRST KNOB TURN** —
//! IA5 / CRAPP5 / SP4 / CRAPP15.
//!
//! ▶ The 1,648 factory instruments (`factory.cello` …) are not `registry::ALL`
//! entries: `registry::build` resolves them onto `Wavelyne Modelled Synth`'s spec with an
//! authored patch installed, and the Engine selector set to the patch's engine.
//! Three things only asked `registry::find`, which misses every one of them:
//!
//! - `stock_defaults` added them with EMPTY params, so the first knob turn
//!   `resize`d the list with zeros — Engine 0, Wavetable — and a Cello became a
//!   default wavetable synth. Undo put back only the one knob.
//! - `device_panel` answered `None`, so neither the rack panel nor the macro row
//!   above the keyboard (`ArmedPanel`) existed for any of them.
//! - a recipe of one said `modelled_synth`, so it could not be pasted back onto the
//!   instrument it came from.

use wavelyne_app::panel::{device_panel, ArmedPanel};
use wavelyne_app::plugins::{device_from, PluginScan};
use wavelyne_project::history::History;
use wavelyne_project::id::DeviceId;
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Operation, Target};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::sync::{Permissions, Sync, Verdict};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{Device, Track, TrackKind};
use wavelyne_project::{chain, AuthorId, TrackId};

// ⚠ Workspace dependencies this test does not use directly.
use engine as _;
use freally_extract as _;
use freally_library as _;
use png as _;
use qrcode as _;
use rqrr as _;
use serde as _;
use serde_json as _;
use sha2 as _;
use synth as _;
use sysinfo as _;
use thiserror as _;
use ts_rs as _;
use wavelyne_audio as _;
use wavelyne_explorer as _;
use wavelyne_host as _;
use wavelyne_score as _;
use wavelyne_studio as _;

const CELLO: &str = "factory.cello";

/// What `device_add` builds for a browser row: the index's descriptor, through
/// the one door.
fn added(uid: &str) -> Device {
    let index = PluginScan::new().index();
    let Some(found) = index
        .plugins
        .iter()
        .find(|plugin| plugin.descriptor.identity.uid == uid)
    else {
        panic!("{uid} is not in the index");
    };
    device_from(&found.descriptor)
}

/// What a freshly BUILT factory instrument holds in every control — the
/// engine's own answer, which the seeded params must equal.
fn built_params(uid: &str) -> Vec<f64> {
    let Some(device) = wavelyne_dsp::registry::build(uid, 48_000.0, 512) else {
        panic!("{uid} does not build");
    };
    (0..device.spec().params.len())
        .map(|index| device.param(index))
        .collect()
}

fn on_a_track(device: Device) -> (Project, TrackId, wavelyne_project::id::DeviceId) {
    let mut project = Project::new(AuthorId::nil(), "Factory", 0);
    let track = Track::new(TrackKind::Midi, "Strings");
    let track_id = track.id;
    // ⚠ A `match` and a `panic!`, not `expect`: `allow-expect-in-tests` covers
    // a `#[test]` function and not a helper beside one.
    if !matches!(
        project.commit(wavelyne_project::ops::add_track(track), 1),
        Ok(Some(_))
    ) {
        panic!("the track did not commit");
    }
    let device_id = device.id;
    let Some(track) = project.track(track_id) else {
        panic!("the track is gone");
    };
    let Ok(gesture) = chain::add_device(track, device, 0) else {
        panic!("the instrument was refused");
    };
    if !matches!(project.commit(gesture, 2), Ok(Some(_))) {
        panic!("the instrument did not commit");
    }
    (project, track_id, device_id)
}

fn params_of(
    project: &Project,
    track: TrackId,
    device: wavelyne_project::id::DeviceId,
) -> Vec<f64> {
    project
        .track(track)
        .and_then(|found| found.chain.devices.iter().find(|held| held.id == device))
        .map(|held| held.params.clone())
        .unwrap_or_default()
}

#[test]
fn a_factory_instrument_is_added_with_the_values_its_device_really_has() {
    let device = added(CELLO);
    assert_eq!(
        device.params,
        built_params(CELLO),
        "⛔ the Cello was added with params that are not what its device holds"
    );
}

#[test]
fn turning_a_knob_on_a_cello_leaves_it_a_cello_and_undo_restores_it() {
    let (mut project, track, device) = on_a_track(added(CELLO));
    let seeded = params_of(&project, track, device);
    let engine_before = *seeded.first().expect("an engine control");

    // ⚠ The Reverb macro — index 3, past Engine, Glide and Output.
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    let Some(gesture) = chain::set_param(found, device, 3, 40.0) else {
        panic!("the knob was refused");
    };
    let op = project
        .commit(gesture, 3)
        .expect("commits")
        .expect("applies");

    let turned = params_of(&project, track, device);
    assert_eq!(
        turned.first().copied(),
        Some(engine_before),
        "⛔ turning Reverb moved the Engine selector — the Cello became a {:?}",
        turned.first()
    );
    assert!((turned[3] - 40.0).abs() < 1e-9);

    let inverse = op.undoing(AuthorId::nil(), op.lamport + 1_000, 4);
    project.apply(&inverse).expect("the undo applies");
    assert_eq!(
        params_of(&project, track, device),
        seeded,
        "one undo did not put the instrument back as it was added"
    );
}

#[test]
fn a_factory_instrument_has_a_panel_and_a_macro_row() {
    let device = added(CELLO);
    let panel = device_panel(&device, 48_000).expect("⛔ a factory instrument drew no panel");
    assert_eq!(panel.name, "Cello", "the panel is titled {}", panel.name);
    assert_eq!(panel.type_id, CELLO);
    let engine = panel
        .params
        .iter()
        .find(|param| param.id == "engine")
        .expect("an engine selector");
    assert_eq!(
        engine.readout, "Bowed",
        "the panel reads the engine as {}",
        engine.readout
    );

    let track = Track::new(TrackKind::Midi, "Strings");
    let armed = ArmedPanel::build(&track, &device, 48_000)
        .expect("⛔ the macro row above the keyboard has nothing for a factory instrument");
    assert!(armed
        .panel
        .params
        .iter()
        .any(|param| param.id == "macro_reverb"));
}

#[test]
fn a_factory_instrument_added_before_the_fix_still_reads_its_engine() {
    // ⚠ A project saved with EMPTY params: the panel reads what a freshly built
    // one holds, not Wavelyne Modelled Synth's Wavetable default.
    let mut device = added(CELLO);
    device.params.clear();
    let panel = device_panel(&device, 48_000).expect("a panel");
    let engine = panel
        .params
        .iter()
        .find(|param| param.id == "engine")
        .expect("an engine selector");
    assert_eq!(engine.readout, "Bowed");
}

#[test]
fn a_factory_instruments_recipe_names_the_instrument_and_pastes_back() {
    // ⛔ CRAPP15 — the recipe said `modelled_synth`, so pasting it onto the Cello it
    // was copied from was refused as a recipe for another device.
    let device = added(CELLO);
    let line = wavelyne_app::recipe::of(&device).expect("a stock device has a recipe");
    assert!(
        line.contains(&format!(":{CELLO}:")),
        "⛔ the Cello's recipe names another device: {line}"
    );
    let values = wavelyne_app::recipe::values_for(&line, &device)
        .unwrap_or_else(|refused| panic!("⛔ its own recipe was refused: {refused}"));
    assert_eq!(values, device.params);
    let preview = wavelyne_app::recipe::preview(&line, Some(&device)).expect("previews");
    assert!(preview.matches);
    assert_eq!(preview.type_id, CELLO);
    assert!(preview.changes.iter().all(|change| !change.moves));
}

/// ⛔ One frame of a knob drag, exactly as `device_set_param` commits it.
fn turn(
    project: &mut Project,
    track: TrackId,
    device: DeviceId,
    index: usize,
    value: f64,
) -> Operation {
    let Some(found) = project.track(track) else {
        panic!("the track is gone");
    };
    let Some(gesture) = wavelyne_app::panel::set_param(found, device, index, value) else {
        panic!("the knob was refused");
    };
    match project.commit(gesture, 3) {
        Ok(Some(operation)) => operation,
        other => panic!("the knob turn did not land: {other:?}"),
    }
}

/// A Cello as a project saved BEFORE `stock_defaults` seeded it: on the track
/// with an EMPTY list. ⚠ Committed by `author`, so undo can be asked for them.
fn legacy_cello(author: AuthorId) -> (Project, TrackId, DeviceId) {
    let mut legacy = added(CELLO);
    legacy.params.clear();
    let (mut project, track, device) = on_a_track(legacy);
    project.reauthor(author);
    assert!(params_of(&project, track, device).is_empty());
    (project, track, device)
}

#[test]
fn a_cello_saved_with_no_params_survives_its_first_knob_drag() {
    // ⛔ CRAPP5 for projects saved BEFORE the seeding. `chain::set_param` refuses
    // a control past the list; `panel::set_param` completes it with what the
    // device holds. ⚠ A DRAG, not one call — the frames after the first are
    // what the completion has to coalesce with.
    let (mut project, track, device) = legacy_cello(AuthorId::nil());
    for value in [10.0, 20.0, 30.0, 40.0] {
        turn(&mut project, track, device, 3, value);
    }
    let mut wanted = built_params(CELLO);
    wanted[3] = 40.0;
    assert_eq!(
        params_of(&project, track, device),
        wanted,
        "⛔ the first knob drag did not keep the Cello a Cello"
    );

    // ⚠ And a turn of ANOTHER knob afterwards, now the list is full, is the
    // small edit — and a separate one.
    let small = turn(&mut project, track, device, 4, 10.0);
    assert_eq!(small.kind, wavelyne_project::OpKind::EditDeviceParam);
    assert_eq!(
        small.edits.len(),
        1,
        "a turn on a full list carried more than its own control"
    );
}

#[test]
fn one_knob_drag_on_a_cello_saved_with_no_params_is_one_undo_step() {
    // ⛔⛔ Review of 2026-09-25 (item 3): completing the list was a whole-track
    // `EditTrack`, and the drag's later frames a coalescing `DeviceParam` — TWO
    // operations, so the first undo went to the first frame's value, a value
    // the producer never chose, and only the second put the Cello back.
    let author = AuthorId::new();
    let (mut project, track, device) = legacy_cello(author);
    let operations = project.log().len();
    let depth = History::from_log(project.log().operations()).undo_depth(author);

    for value in [10.0, 20.0, 30.0, 40.0] {
        turn(&mut project, track, device, 3, value);
    }
    let made = project.log().len() - operations;
    assert_eq!(
        made, 1,
        "⛔ one knob drag on a Cello saved with no params is {made} operations — {made} presses \
         of undo"
    );
    let mut history = History::from_log(project.log().operations());
    assert_eq!(history.undo_depth(author), depth + 1);

    let undone = history.undo(&mut project, author, 9);
    assert!(
        matches!(undone, Ok(Some(_))),
        "the undo did not apply: {undone:?}"
    );
    assert!(
        params_of(&project, track, device).is_empty(),
        "⛔ one undo left the Cello at {:?} rather than as it was saved",
        params_of(&project, track, device)
    );
    // ⚠ And redo is the whole drag again.
    let redone = history.redo(&mut project, author, 10);
    assert!(
        matches!(redone, Ok(Some(_))),
        "the redo did not apply: {redone:?}"
    );
    assert!((params_of(&project, track, device)[3] - 40.0).abs() < 1e-9);
}

#[test]
fn a_knob_turn_on_a_cello_saved_with_no_params_writes_no_whole_track() {
    // ⛔ Review of 2026-09-25 (item 3): a whole-track snapshot in a room
    // overwrites a peer's concurrent rename, bypass or device edit, and every
    // operation is journalled to disk as it happens.
    let (mut project, track, device) = legacy_cello(AuthorId::nil());
    let first = turn(&mut project, track, device, 3, 10.0);
    let second = turn(&mut project, track, device, 3, 20.0);
    for operation in [&first, &second] {
        assert_eq!(operation.kind, wavelyne_project::OpKind::EditDeviceParam);
        for edit in &operation.edits {
            assert!(
                !matches!(edit.target, Target::Track { .. }),
                "⛔ a knob turn wrote the whole track: {:?}",
                operation.kind
            );
        }
    }
}

// ⛔⛔ **A ROOM, TWO MACHINES** — what `Session::admit` does with a peer's
// operation, driven through the real `Sync` table. ⚠ The same harness as
// `wavelyne-project`'s `a_whole_write_and_a_field_write_converge.rs`.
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

    /// A local gesture: committed, and recorded in the table like the app does.
    ///
    /// ⚠ **The frame, not the merged drag** — F1, final review of 2026-09-25.
    /// `Session::commit` hands `Sync::wrote` and the room only what this frame
    /// changed; a harness that sent the merged operation would test a wire the
    /// app no longer speaks.
    fn commit(&mut self, gesture: wavelyne_project::ops::Gesture) -> Operation {
        let committed = match self.project.commit_sending(gesture, 1) {
            Ok(Some(committed)) => committed,
            other => panic!("the local gesture did not land: {other:?}"),
        };
        let sent = committed.sent().clone();
        self.sync.wrote(&sent);
        sent
    }

    /// One frame of a knob drag here.
    fn turn(&mut self, track: TrackId, device: DeviceId, index: usize, value: f64) -> Operation {
        let Some(found) = self.project.track(track) else {
            panic!("the track is gone");
        };
        let Some(gesture) = wavelyne_app::panel::set_param(found, device, index, value) else {
            panic!("the knob was refused");
        };
        self.commit(gesture)
    }

    /// A peer's operation arriving, exactly as `Session::admit` handles it.
    fn receive(&mut self, operation: &Operation, from: &PeerId) {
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
        );
        let verdict = match verdict {
            Ok(verdict) => verdict,
            Err(error) => panic!("the peer's operation was refused: {error}"),
        };
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                panic!("the admitted operation would not apply: {error}");
            }
        }
    }
}

#[test]
fn a_peers_rename_and_knob_survive_a_first_knob_drag_and_the_room_converges() {
    // ⛔⛔ Review of 2026-09-25 (item 3): completing a short list shipped a
    // WHOLE-TRACK snapshot, and last-writer-wins let it overwrite a peer's
    // concurrent rename — on every machine. ⚠ The knob turn is made the newer
    // write on purpose: that is the order in which a whole-track write wins.
    let (base, track, device) = legacy_cello(AuthorId::new());
    let mut ana = Machine::from(&base);
    let mut ben = Machine::from(&base);
    let (from_ana, from_ben) = (PeerId::new("ana"), PeerId::new("ben"));
    let later = ana.project.log().lamport() + 10;
    ana.project.observe(later);

    // Ben renames the track while Ana, not having seen it, starts a drag.
    let renamed = ben.commit(wavelyne_project::ops::rename_track(track, "Cellos"));
    let first = ana.turn(track, device, 3, 10.0);
    ana.receive(&renamed, &from_ben);
    ben.receive(&first, &from_ana);

    // Ben turns another knob of the same instrument; Ana drags on.
    let ben_knob = ben.turn(track, device, 5, 0.7);
    let second = ana.turn(track, device, 3, 20.0);
    ben.receive(&second, &from_ana);
    ana.receive(&ben_knob, &from_ben);
    let third = ana.turn(track, device, 3, 30.0);
    ben.receive(&third, &from_ana);

    let (Some(here), Some(there)) = (ana.project.track(track), ben.project.track(track)) else {
        panic!("a machine lost the track");
    };
    assert_eq!(
        here.name, "Cellos",
        "⛔ the peer's rename was overwritten by a knob turn on a short list"
    );
    assert_eq!(here, there, "⛔ the two machines hold different tracks");
    let params = params_of(&ana.project, track, device);
    let mut wanted = built_params(CELLO);
    wanted[3] = 30.0;
    wanted[5] = 0.7;
    assert_eq!(params, wanted, "the room did not keep both knobs");
}

/// ⛔⛔ **EVERY FACTORY INSTRUMENT IS SEEDED ON THE ENGINE ITS PATCH IS PINNED
/// TO** — review of 2026-09-25 (item 4).
///
/// ▶ `ModelledSynth::factory` sets the Engine selector from `patch_for(row).engine`
/// and installs the patch only while the selector agrees with it; `defaults_of`
/// answered from the catalogue's `row.engine`. Any row where the two disagree
/// is added with a selector that UN-PINS its own patch — a fresh Cello-shaped
/// add that plays a default engine. `secretarium`'s own gate checks 24 rows.
/// ⚠ Every row, and without building an `Wavelyne Modelled Synth`: a patch is cheap.
#[test]
fn every_factory_instrument_is_seeded_on_the_engine_its_patch_is_pinned_to() {
    let Some(spec) = wavelyne_dsp::registry::find("modelled_synth") else {
        panic!("crucible is not in the roster");
    };
    let Some(selector) = spec.params.iter().position(|param| param.id == "engine") else {
        panic!("crucible has no engine selector");
    };
    let defaults = spec.defaults();
    let mut wrong = Vec::new();
    let catalogue = wavelyne_dsp::secretarium::catalogue();
    for row in catalogue {
        let pinned = wavelyne_dsp::secretarium::patch_for(row).engine.name();
        let seeded = wavelyne_app::panel::defaults_of(&row.id);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let label = seeded
            .get(selector)
            .and_then(|at| spec.params[selector].choices.get(*at as usize))
            .copied();
        if label != Some(pinned) {
            wrong.push(format!("{} seeded {label:?}, pinned {pinned}", row.id));
        }
        // ⚠ And nothing else moves off the spec's defaults.
        for (at, (held, default)) in seeded.iter().zip(&defaults).enumerate() {
            if at != selector && (held - default).abs() > 1e-12 {
                wrong.push(format!("{} control {at} is {held}, not {default}", row.id));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "⛔ {} of {} factory instruments are seeded off their pinned patch: {:?}",
        wrong.len(),
        catalogue.len(),
        &wrong[..wrong.len().min(8)]
    );
}
