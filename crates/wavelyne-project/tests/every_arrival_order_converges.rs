//! ⛔⛔ **EVERY MACHINE ENDS AT THE SAME PROJECT, WHATEVER ORDER THE ROOM'S
//! OPERATIONS ARRIVE IN** — S1, review of 2026-09-25 (item 1).
//!
//! ▶ Last-writer-wins used to decide a WHOLE operation: if any one of its edits
//! had a newer writer, every edit was dropped — but only on the machines where
//! that newer write happened to arrive first. ⚠ A producer moving c1 and c2
//! while a peer recoloured c1 ended with c2 moved on one machine and not on
//! another, for good, with no error anywhere. A track removal that carried a
//! pattern cleanup was dropped whole wherever a newer pattern write had landed,
//! so the track survived on one machine only; and where the removal DID land, a
//! peer's pattern row for that track was refused as naming nothing.
//!
//! ⛔ **The gate.** Three machines each make one operation against the same
//! project without having seen the others' — concurrent, as a room produces
//! them. Every machine applies its own first and then the other two in BOTH
//! orders; a fourth machine that made nothing receives all three in all SIX
//! orders. And the whole thing is repeated for every one of the six ways the
//! three Lamport stamps can rank. ⛔ Every resulting project must be identical.
//!
//! ⚠ The sets are chosen to be the ones that diverged: multi-target operations
//! against whole-entity writes, a removal against a pattern edit naming what it
//! removes, and a field write against a whole write on the same entity.

use wavelyne_project::clip::{Fade, FadeCurve};
use wavelyne_project::history::History;
use wavelyne_project::id::{AudioSourceId, AuthorId, ClipId, DeviceId, PatternId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{OpKind, Operation};
use wavelyne_project::pattern::{Pattern, PatternRow};
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::Project;
use wavelyne_project::source::{AudioSource, MidiSource};
use wavelyne_project::sync::{
    writes_a_place_twice, Permissions, Sync, SyncError, Verdict, MAX_EDITS,
};
use wavelyne_project::takeover::Grants;
use wavelyne_project::track::{Device, DeviceKind, Domain, Track};
use wavelyne_project::{chain, ops, Edit, TrackId, TrackKind, Value};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// One bar of 4/4.
const BAR: u64 = 3840;

type Gesture = (OpKind, Vec<Edit>);

/// One machine in the room: its project, its last-writer-wins table, and who
/// is sitting at it.
struct Machine {
    project: Project,
    sync: Sync,
    me: AuthorId,
    /// ⚠ Everything this machine refused, for the failure message.
    refused: Vec<String>,
    /// ⚠ What this machine has handed to whom — empty unless a gate gives a
    /// track away (F3-1).
    grants: Grants,
}

impl Machine {
    /// ⚠ What `Session::set_sharing` does when a room opens.
    fn from(base: &Project, me: AuthorId) -> Self {
        let mut project = base.clone();
        project.reauthor(me);
        let mut sync = Sync::new();
        for operation in project.log().operations() {
            sync.wrote(operation);
        }
        Self {
            project,
            sync,
            me,
            refused: Vec::new(),
            grants: Grants::default(),
        }
    }

    /// ⚠ A local gesture, recorded in the table like `Session::share` does.
    fn commit(&mut self, gesture: Gesture) -> Operation {
        let operation = match self.project.commit(gesture, 1) {
            Ok(Some(operation)) => operation,
            other => panic!("the local gesture did not land: {other:?}"),
        };
        self.sync.wrote(&operation);
        operation
    }

    /// ⚠ This machine's OWN operation, replayed exactly as it first landed —
    /// so every arrival order starts from the same local state.
    fn own(&mut self, operation: &Operation) {
        if let Err(error) = self.project.accept(operation) {
            panic!("this machine's own operation would not replay: {error}");
        }
        self.sync.wrote(operation);
    }

    /// A peer's operation arriving, exactly as `Session::admit` handles it. ⚠
    /// Answers `admit`'s refusal, when it refused.
    fn receive(&mut self, operation: &Operation) -> Option<SyncError> {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let battle = Battle::default();
        let clock = self.project.log().lamport();
        // ⚠ One channel per author, which is what a real room has.
        let from = PeerId::new(&operation.author.to_string());
        let verdict = self.sync.admit(
            &raw,
            &from,
            self.me,
            clock,
            Permissions {
                grants: &self.grants,
                tracks: &self.project,
                battle: &battle,
                clips: &self.project,
            },
        );
        let verdict = match verdict {
            Ok(verdict) => verdict,
            Err(error) => {
                self.refused.push(format!("admit: {error}"));
                return Some(error);
            }
        };
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                self.refused.push(format!("apply: {error}"));
            }
        }
        None
    }

    /// ⛔ **The project, less what legitimately differs between machines** —
    /// the log (its order IS the arrival order) and the modified stamp.
    fn state(&self) -> serde_json::Value {
        let Ok(mut value) = serde_json::to_value(&self.project) else {
            panic!("a project serialises");
        };
        if let Some(object) = value.as_object_mut() {
            object.remove("log");
            object.remove("modifiedAt");
        }
        value
    }
}

/// Every ordering of `items`.
fn permutations<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut all = Vec::new();
    for (at, first) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(at);
        for mut tail in permutations(&rest) {
            tail.insert(0, first.clone());
            all.push(tail);
        }
    }
    all
}

/// What one machine's gesture is, built against the project it sees.
type Builder = fn(&Project) -> Gesture;

/// ⛔⛔ **THE GATE.** Runs three concurrent gestures through every stamp ranking
/// and every arrival order. ⚠ Within ONE ranking every machine must hold the
/// same project, whatever order the three arrived in; a different ranking is a
/// different history — a different write is the newest — and may end
/// elsewhere. Answers, per ranking, the project every machine agreed on, or
/// fails naming the first pair that did not.
fn every_order_agrees(base: &Project, builders: [Builder; 3]) -> Vec<Project> {
    let authors = [AuthorId::new(), AuthorId::new(), AuthorId::new()];
    let start = base.log().lamport();
    let mut per_ranking = Vec::new();

    for ranks in permutations(&[0_u64, 1, 2]) {
        let mut agreed: Option<(serde_json::Value, String, Project)> = None;
        // ⚠ Each machine builds its gesture against the SAME base — none has
        // seen the others' — and its clock is set so the three stamps rank in
        // this permutation's order.
        let mut operations = Vec::new();
        for (index, builder) in builders.iter().enumerate() {
            let mut maker = Machine::from(base, authors[index]);
            maker.project.observe(start + 10 * (ranks[index] + 1));
            let gesture = builder(&maker.project);
            operations.push(maker.commit(gesture));
        }

        let mut runs: Vec<(String, Machine)> = Vec::new();
        // Each maker: its own first, then the other two in both orders.
        for (index, own) in operations.iter().enumerate() {
            let others: Vec<usize> = (0..3).filter(|other| *other != index).collect();
            for order in permutations(&others) {
                let mut machine = Machine::from(base, authors[index]);
                machine.own(own);
                for other in &order {
                    machine.receive(&operations[*other]);
                }
                runs.push((
                    format!("ranks {ranks:?}, maker {index}, then {order:?}"),
                    machine,
                ));
            }
        }
        // ⛔ And a machine that made nothing, in all six orders.
        for order in permutations(&[0_usize, 1, 2]) {
            let mut machine = Machine::from(base, AuthorId::new());
            for index in &order {
                machine.receive(&operations[*index]);
            }
            runs.push((format!("ranks {ranks:?}, watcher, {order:?}"), machine));
        }

        for (said, machine) in runs {
            let state = machine.state();
            match &agreed {
                None => agreed = Some((state, said, machine.project.clone())),
                Some((first, first_said, _)) => assert!(
                    *first == state,
                    "⛔⛔ two machines hold different projects, permanently.\n\
                     first: {first_said}\nthen:  {said}\nrefused there: {:?}\n\
                     first state: {first}\nthen state:  {state}",
                    machine.refused
                ),
            }
        }
        match agreed {
            Some((_, _, project)) => per_ranking.push(project),
            None => panic!("no machine ran"),
        }
    }
    per_ranking
}

// ── The base project ────────────────────────────────────────────────────────

fn commit(project: &mut Project, gesture: Gesture) -> Operation {
    match project.commit(gesture, 0) {
        Ok(Some(operation)) => operation,
        other => panic!("the base did not build: {other:?}"),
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

/// The first track called `name`.
fn track_named(project: &Project, name: &str) -> TrackId {
    match project.tracks().iter().find(|track| track.name == name) {
        Some(track) => track.id,
        None => panic!("there is no track called {name}"),
    }
}

/// The first clip called `name`.
fn clip_named(project: &Project, name: &str) -> ClipId {
    let found = project
        .tracks()
        .iter()
        .flat_map(|track| project.clips_on(track.id))
        .find(|clip| clip.name == name)
        .map(|clip| clip.id);
    match found {
        Some(id) => id,
        None => panic!("there is no clip called {name}"),
    }
}

fn only_pattern(project: &Project) -> Pattern {
    match project.patterns().first() {
        Some(pattern) => pattern.clone(),
        None => panic!("the base has a pattern"),
    }
}

/// ▶ Kick and Lead (MIDI, Lead with a compressor), two clips on Kick (`c1`,
/// `c2`), one on Lead (`cLead`), and a pattern *Verse* holding Kick's row and
/// Lead's row.
fn a_room() -> Project {
    let mut project = Project::new(AuthorId::new(), "Room", 0);
    let kick = Track::new(TrackKind::Midi, "Kick");
    let kick_id = kick.id;
    let _ = commit(&mut project, ops::add_track(kick));
    let mut lead = Track::new(TrackKind::Midi, "Lead");
    lead.chain.devices.push(Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "compressor".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    });
    let lead_id = lead.id;
    let _ = commit(&mut project, ops::add_track(lead));

    let notes = MidiSource::empty("Loop", BAR);
    let notes_id = notes.id;
    let _ = commit(&mut project, ops::add_midi_source(notes));
    let c1 = clip_in(&commit(
        &mut project,
        ops::place_pattern(kick_id, notes_id, 0, BAR, "c1"),
    ));
    let _c2 = clip_in(&commit(
        &mut project,
        ops::place_pattern(kick_id, notes_id, 2 * BAR, BAR, "c2"),
    ));
    let lead_clip = clip_in(&commit(
        &mut project,
        ops::place_pattern(lead_id, notes_id, 0, BAR, "cLead"),
    ));

    let mut verse = Pattern::new("Verse");
    verse.rows = vec![
        PatternRow {
            track: kick_id,
            clip: Some(c1),
            part: None,
            note: None,
        },
        PatternRow {
            track: lead_id,
            clip: Some(lead_clip),
            part: None,
            note: None,
        },
    ];
    let _ = commit(&mut project, ops::add_pattern(verse));
    project
}

// ── The sets ────────────────────────────────────────────────────────────────

/// ⛔⛔ **A TWO-CLIP MOVE, A WHOLE-CLIP RECOLOUR OF ONE OF THEM, AND A MOVE OF
/// THE OTHER** — the finding's own scenario A. ⚠ The recolour is a whole-clip
/// write, so it covers c1's start; it must never take c2's move down with it.
#[test]
fn a_two_clip_move_a_recolour_and_a_second_move_converge() {
    let base = a_room();
    let projects = every_order_agrees(
        &base,
        [
            |seen| {
                let (c1, c2) = (clip_named(seen, "c1"), clip_named(seen, "c2"));
                ops::move_clips(&[(c1, 4 * BAR), (c2, 6 * BAR)])
            },
            |seen| match ops::set_clip_color(seen, clip_named(seen, "c1"), Some(0x00FF_0000)) {
                Some(gesture) => gesture,
                None => panic!("c1 is there"),
            },
            |seen| ops::move_clips(&[(clip_named(seen, "c2"), 9 * BAR)]),
        ],
    );
    // ⚠ And the colour stood everywhere, in every history: nothing newer
    // covers it but a move of c1's start, which never touches the colour.
    for project in projects {
        let c1 = clip_named(&project, "c1");
        assert_eq!(
            project.clip(c1).and_then(|clip| clip.color),
            Some(0x00FF_0000)
        );
    }
}

/// ⛔⛔ **A TRACK REMOVED, A PATTERN ROW ADDED FOR IT, AND ITS FADER MOVED** —
/// the finding's scenario B.
///
/// ⚠ The row names a track the remover has already taken away; a pattern row
/// naming a missing track is inert, so it must land there too — refusing it
/// is the divergence. The fader names a track that is gone: a removal wins
/// over a field write on what it removed, on every machine alike.
#[test]
fn a_removed_track_a_new_row_for_it_and_its_fader_converge() {
    let mut base = a_room();
    // ⚠ A third track with no row yet, and nothing on it, so the row is new.
    let _ = commit(
        &mut base,
        ops::add_track(Track::new(TrackKind::Midi, "Pad")),
    );
    let projects = every_order_agrees(
        &base,
        [
            |seen| ops::remove_track(seen, track_named(seen, "Pad")),
            |seen| {
                let mut verse = only_pattern(seen);
                verse.rows.push(PatternRow {
                    track: track_named(seen, "Pad"),
                    clip: None,
                    part: None,
                    note: None,
                });
                ops::set_pattern(verse)
            },
            |seen| ops::set_track_gain(track_named(seen, "Pad"), -6.0),
        ],
    );
    for project in projects {
        assert!(
            project.tracks().iter().all(|track| track.name != "Pad"),
            "⛔ the removed track came back"
        );
    }
}

/// ⛔⛔ **A FADER, A BYPASS (A WHOLE-TRACK WRITE) AND A RENAME, ON ONE TRACK.**
#[test]
fn a_fader_a_bypass_and_a_rename_on_one_track_converge() {
    let base = a_room();
    let projects = every_order_agrees(
        &base,
        [
            |seen| ops::set_track_gain(track_named(seen, "Lead"), -9.0),
            |seen| {
                let Some(lead) = seen.track(track_named(seen, "Lead")) else {
                    panic!("Lead is there");
                };
                let device = lead.chain.devices[0].id;
                match chain::set_enabled(lead, device, false) {
                    Some(gesture) => gesture,
                    None => panic!("the compressor is there"),
                }
            },
            |seen| ops::rename_track(track_named(seen, "Lead"), "Lead vox"),
        ],
    );
    // ⚠ Whoever won each field, the bypass is only ever in the whole write,
    // so it stands everywhere.
    for project in projects {
        let Some(lead) = project
            .tracks()
            .iter()
            .find(|track| !track.chain.devices.is_empty())
            .cloned()
        else {
            panic!("Lead is there");
        };
        assert!(!lead.chain.devices[0].enabled, "⛔ the bypass was lost");
    }
}

/// ⛔⛔ **A TRACK REMOVED WITH ITS ROW, THE PATTERN RENAMED, AND ITS CLIP
/// MOVED** — a removal's pattern cleanup against a rack edit, whole-pattern
/// last-writer-wins, and a field write on a clip the removal takes away.
#[test]
fn a_removal_with_a_row_a_pattern_rename_and_a_move_of_its_clip_converge() {
    let base = a_room();
    let projects = every_order_agrees(
        &base,
        [
            |seen| ops::remove_track(seen, track_named(seen, "Lead")),
            |seen| {
                let mut verse = only_pattern(seen);
                verse.name = "Chorus".to_owned();
                ops::set_pattern(verse)
            },
            |seen| ops::move_clips(&[(clip_named(seen, "cLead"), 5 * BAR)]),
        ],
    );
    for project in projects {
        assert!(project.tracks().iter().all(|track| track.name != "Lead"));
        let _: PatternId = only_pattern(&project).id;
    }
}

/// ⛔⛔ **A CLIP REMOVED, BOTH CLIPS MOVED, AND THE OTHER ONE RECOLOURED.**
#[test]
fn a_removed_clip_a_two_clip_move_and_a_recolour_converge() {
    let base = a_room();
    let projects = every_order_agrees(
        &base,
        [
            |seen| ops::remove_clips_from(seen, &[clip_named(seen, "c1")]),
            |seen| {
                let (c1, c2) = (clip_named(seen, "c1"), clip_named(seen, "c2"));
                ops::move_clips(&[(c1, 4 * BAR), (c2, 6 * BAR)])
            },
            |seen| match ops::set_clip_color(seen, clip_named(seen, "c2"), Some(0x0000_FF00)) {
                Some(gesture) => gesture,
                None => panic!("c2 is there"),
            },
        ],
    );
    for project in projects {
        let c2 = clip_named(&project, "c2");
        assert_eq!(
            project.clip(c2).and_then(|clip| clip.color),
            Some(0x0000_FF00),
            "⛔ the recolour of the clip nobody removed was lost"
        );
    }
}

// ── F1, final review of 2026-09-25 (B #1): a removal against a change ────────

/// Half a bar of fade, the shape a drag from a clip's corner makes.
fn a_fade() -> Fade {
    Fade {
        length_ticks: BAR / 2,
        curve: FadeCurve::EqualPower,
    }
}

/// ⛔⛔ **A TRACK REMOVED, AND ITS CLIP RECOLOURED AND FADED** — F1, final
/// review of 2026-09-25 (B #1).
///
/// ▶ `remove_track` removes the track's clips and then the track, and
/// `Project::apply` refuses a track that still has clips. ⚠ A recolour and a
/// fade are WHOLE-CLIP writes; newer than the removal, either covered the
/// clip's removal wherever it arrived first, so the track's removal was
/// refused there as not empty — and everywhere else the recolour was refused
/// for naming a track that had gone. Lead stood on some machines and not on
/// others, for good.
#[test]
fn a_removed_track_and_a_recolour_and_a_fade_of_its_clip_converge() {
    let base = a_room();
    let projects = every_order_agrees(
        &base,
        [
            |seen| ops::remove_track(seen, track_named(seen, "Lead")),
            |seen| match ops::set_clip_color(seen, clip_named(seen, "cLead"), Some(0x00FF_00FF)) {
                Some(gesture) => gesture,
                None => panic!("cLead is there"),
            },
            |seen| match ops::set_clip_fades(seen, clip_named(seen, "cLead"), a_fade(), a_fade()) {
                Some(gesture) => gesture,
                None => panic!("cLead is there"),
            },
        ],
    );
    // ⛔ A removal wins over a change to what it removed, whichever is newer.
    for project in projects {
        assert!(
            project.tracks().iter().all(|track| track.name != "Lead"),
            "⛔ the removed track stood"
        );
        assert!(
            project
                .tracks()
                .iter()
                .flat_map(|track| project.clips_on(track.id))
                .all(|clip| clip.name != "cLead"),
            "⛔ the removed track's clip stood"
        );
    }
}

/// ▶ [`a_room`], with an audio track holding one recorded take.
fn a_room_with_a_take() -> Project {
    let mut project = a_room();
    let vox = Track::new(TrackKind::Audio, "Vox");
    let vox_id = vox.id;
    let _ = commit(&mut project, ops::add_track(vox));
    let source = AudioSource {
        id: AudioSourceId::new(),
        name: "Take 1".to_owned(),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 48_000,
        peaks_chunk: None,
        sha256: [5; 32],
        need: None,
        recorded: false,
    };
    let _ = commit(
        &mut project,
        ops::import_audio(source, vox_id, 0, BAR, "take"),
    );
    project
}

/// ⛔⛔ **A TAKE DELETED, AND RECOLOURED AND FADED** — F1, final review of
/// 2026-09-25 (B #1). ▶ `delete_take` removes the clip and then its audio, and
/// a source a clip still plays is refused (`InUse`): the same shape as the
/// track above, through the source.
#[test]
fn a_deleted_take_and_a_recolour_and_a_fade_of_it_converge() {
    let base = a_room_with_a_take();
    let projects = every_order_agrees(
        &base,
        [
            |seen| match ops::delete_take(seen, clip_named(seen, "take")) {
                Some(gesture) => gesture,
                None => panic!("the take is there"),
            },
            |seen| match ops::set_clip_color(seen, clip_named(seen, "take"), Some(0x0000_00FF)) {
                Some(gesture) => gesture,
                None => panic!("the take is there"),
            },
            |seen| match ops::set_clip_fades(seen, clip_named(seen, "take"), a_fade(), a_fade()) {
                Some(gesture) => gesture,
                None => panic!("the take is there"),
            },
        ],
    );
    for project in projects {
        assert!(
            project
                .tracks()
                .iter()
                .flat_map(|track| project.clips_on(track.id))
                .all(|clip| clip.name != "take"),
            "⛔ the deleted take stood"
        );
        assert_eq!(
            project.audio_sources().count(),
            0,
            "⛔ the deleted take's audio stood"
        );
    }
}

// ── Final review of F1, 2026-09-25: a causal chain, not three concurrent ─────

/// ⛔⛔ **A REMOVAL, ITS UNDO, AND A RECOLOUR MADE BETWEEN THEM** — final review
/// of F1, 2026-09-25.
///
/// ▶ [`every_order_agrees`] builds three CONCURRENT gestures from one base, so
/// it cannot make a causal chain. Here Ana removes c2 and then undoes it, while
/// Ben — who has seen neither — recolours c2 at a newer stamp. Ana's two
/// operations reach every machine in her order (one ordered channel); Ben's
/// lands anywhere among them.
///
/// ⛔ The undo's re-add was COVERED by the newer recolour. Wherever the
/// recolour arrived first, the removal landed (a removal is never covered) and
/// then the undo was dropped — c2 was gone there and present everywhere else,
/// for good. ⚠ It must exist on every machine. Its colour may still differ —
/// see the KNOWN LIMIT on `Sync::lands`.
#[test]
fn a_removal_its_undo_and_a_recolour_between_them_agree_that_the_clip_exists() {
    let base = a_room();
    let c2 = clip_named(&base, "c2");
    let (ana, ben) = (AuthorId::new(), AuthorId::new());
    let start = base.log().lamport();

    let mut anas = Machine::from(&base, ana);
    anas.project.observe(start + 10);
    let removal = anas.commit(ops::remove_clips_from(&anas.project, &[c2]));
    let mut history = History::from_log(anas.project.log().operations());
    let undo = match history.undo(&mut anas.project, ana, 2) {
        Ok(Some(step)) => step.operation,
        other => panic!("the undo did not happen: {other:?}"),
    };
    anas.sync.wrote(&undo);

    let mut bens = Machine::from(&base, ben);
    bens.project.observe(start + 20);
    let recolour = match ops::set_clip_color(&bens.project, c2, Some(0x00AB_CDEF)) {
        Some(gesture) => bens.commit(gesture),
        None => panic!("c2 is there"),
    };
    assert!(
        recolour.lamport > undo.lamport,
        "the recolour has to be the newest write for this to test anything"
    );

    // ⚠ Ana's own machine, and Ben's: each saw its own first.
    anas.receive(&recolour);
    bens.receive(&removal);
    bens.receive(&undo);
    let mut runs = vec![("Ana's", anas), ("Ben's", bens)];
    // ⛔ And a watcher in every order Ana's channel allows.
    for (said, order) in [
        ("recolour, removal, undo", [&recolour, &removal, &undo]),
        ("removal, recolour, undo", [&removal, &recolour, &undo]),
        ("removal, undo, recolour", [&removal, &undo, &recolour]),
    ] {
        let mut watcher = Machine::from(&base, AuthorId::new());
        for operation in order {
            watcher.receive(operation);
        }
        runs.push((said, watcher));
    }
    for (said, machine) in &runs {
        assert!(
            machine.project.clip(c2).is_some(),
            "⛔⛔ {said}: the clip Ana's undo brought back is gone on this machine and present on others — refused here: {:?}",
            machine.refused
        );
    }
}

// ── F2-6: a pad's sample, undone while a peer writes its track ──────────────

/// A stock device of `type_id`, in `domain`, at its defaults.
fn a_stock(type_id: &str, domain: Domain) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: type_id.to_owned(),
        },
        domain,
        enabled: true,
        state: Vec::new(),
        params: Vec::new(),
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// A sample set, one of a kind — `seed` sets it apart.
fn a_sample(seed: usize) -> AudioSource {
    AudioSource {
        id: AudioSourceId::new(),
        name: format!("One-shot {seed}"),
        path: None,
        embedded: false,
        channels: 1,
        sample_rate: 48_000,
        frames: 4_800,
        peaks_chunk: None,
        sha256: [u8::try_from(seed % 256).unwrap_or(0); 32],
        need: None,
        recorded: false,
    }
}

/// ▶ [`a_room`] with a drum machine and a bus compressor on Kick, and — as
/// `author`'s last gesture, so it is the one their Ctrl+Z takes back — `count`
/// samples on the drum machine's first pads (*Add samples…* with that many
/// files): the sources and the slots together. Answers the drum machine too.
fn a_room_with_pads(author: AuthorId, count: usize) -> (Project, DeviceId, Vec<AudioSourceId>) {
    let mut project = a_room();
    project.reauthor(author);
    let kick = track_named(&project, "Kick");
    let Some(mut held) = project.track(kick).cloned() else {
        panic!("Kick is there");
    };
    let pads = a_stock("drums", Domain::Instrument);
    let pads_id = pads.id;
    held.chain.devices.push(pads);
    held.chain
        .devices
        .push(a_stock("compressor", Domain::Audio));
    let _ = commit(&mut project, ops::replace_track(held));

    let sources: Vec<AudioSource> = (0..count).map(a_sample).collect();
    let ids: Vec<AudioSourceId> = sources.iter().map(|source| source.id).collect();
    let mut edits = Vec::new();
    for source in sources {
        edits.extend(ops::add_audio_source(source).1);
    }
    let Some(held) = project.track(kick) else {
        panic!("Kick is there");
    };
    let Some(assign) =
        chain::set_device_samples(held, pads_id, ids.iter().copied().map(Some).collect())
    else {
        panic!("the pad took no sample");
    };
    edits.push(assign);
    let _ = commit(&mut project, (OpKind::EditDeviceParam, edits));
    (project, pads_id, ids)
}

/// [`a_room_with_pads`] with one sample on the first pad.
fn a_room_with_a_pad(author: AuthorId) -> (Project, AudioSourceId) {
    let (project, _, ids) = a_room_with_pads(author, 1);
    match ids.first() {
        Some(id) => (project, *id),
        None => panic!("the pad took no sample"),
    }
}

/// ⛔⛔ **A PAD'S SAMPLE UNDONE WHILE A PEER WRITES ITS TRACK: EVERY MACHINE
/// AGREES** — F2-6, the M3 review's second round, 2026-10-31 (decided:
/// repair, don't refuse).
///
/// ▶ R3-5 refuses the removal of a source a pad still plays, and R3-6 a
/// whole track naming a source that is not here — right for a producer's own
/// gesture, and arrival order for a room's. Ana undoes putting a sample on a
/// pad (the slot back, then the source out) while Ben bypasses the bus
/// compressor — a whole-track write carrying the slot. ⚠ Where Ben's was
/// newer it covered Ana's slot write, so on Ben's machine her removal found
/// the pad still playing the source and was refused; on Ana's, his track
/// named a source that had gone and was refused. Ana's machine lost the
/// bypass, Ben's kept the sample, for good. ⛔ A PEER's edit is mended to
/// what this machine can hold, as an opened file is: a slot naming a source
/// that is not here is emptied, and a removal empties the slots still
/// playing it. A local gesture is still refused
/// (`a_devices_own_data_is_its_own_edit.rs`).
#[test]
fn a_pads_sample_undone_while_a_peer_writes_its_track_converges() {
    pads_samples_undone_while_a_peer_writes_their_track(1);
}

/// ⛔⛔ **AND TWO SAMPLES ON ONE DRUM MACHINE, UNDONE TOGETHER: ITS SLOTS ARE
/// WRITTEN ONCE** — F3-2, the M3 review's third round (2026-10-31).
///
/// ▶ The mend put in one `DeviceSamples` edit PER removed source, so where
/// Ben's whole track covered Ana's slot write, her undo of *Add samples…*
/// with two files was admitted as `[slots, out, slots, out]` — one place
/// written twice. ⚠ Applied and logged that way: the snapshot carries the
/// log, and `Sync::publish` refuses such an operation as a strike. ⛔ A
/// second removal on the same device mends the edit the first one put in.
#[test]
fn two_samples_on_one_pad_undone_while_a_peer_writes_its_track_converge() {
    pads_samples_undone_while_a_peer_writes_their_track(2);
}

/// ▶ The F2-6 room, with `count` samples on the pad Ana's undo takes back.
fn pads_samples_undone_while_a_peer_writes_their_track(count: usize) {
    let (ana, ben) = (AuthorId::new(), AuthorId::new());
    let (base, _, sources) = a_room_with_pads(ana, count);
    let kick = track_named(&base, "Kick");
    let start = base.log().lamport();

    for (ana_at, ben_at) in [(20, 10), (10, 20)] {
        let mut anas = Machine::from(&base, ana);
        anas.project.observe(start + ana_at);
        let mut history = History::from_log(anas.project.log().operations());
        let undo = match history.undo(&mut anas.project, ana, 2) {
            Ok(Some(step)) => step.operation,
            other => panic!("the undo did not happen: {other:?}"),
        };
        anas.sync.wrote(&undo);

        let mut bens = Machine::from(&base, ben);
        bens.project.observe(start + ben_at);
        let Some(held) = bens.project.track(kick) else {
            panic!("Kick is there");
        };
        let Some(bus) = held
            .chain
            .devices
            .iter()
            .find(|device| device.domain == Domain::Audio)
            .map(|device| device.id)
        else {
            panic!("the compressor is there");
        };
        let Some(bypass) = chain::set_enabled(held, bus, false) else {
            panic!("the compressor is there");
        };
        let bypassed = bens.commit(bypass);

        anas.receive(&bypassed);
        bens.receive(&undo);
        let mut runs = vec![("Ana's".to_owned(), anas), ("Ben's".to_owned(), bens)];
        for (said, order) in [
            ("undo, bypass", [&undo, &bypassed]),
            ("bypass, undo", [&bypassed, &undo]),
        ] {
            let mut watcher = Machine::from(&base, AuthorId::new());
            for operation in order {
                watcher.receive(operation);
            }
            runs.push((format!("a watcher, {said}"), watcher));
        }

        let first = runs[0].1.state();
        for (said, machine) in &runs {
            let when = format!("Ana at {ana_at}, Ben at {ben_at}, {said}");
            assert!(
                machine.refused.is_empty(),
                "⛔⛔ {when}: a peer's edit was refused here and landed elsewhere: {:?}",
                machine.refused
            );
            assert!(
                machine.state() == first,
                "⛔⛔ {when}: two machines hold different projects, permanently.\n\
                 first: {first}\nthen:  {}",
                machine.state()
            );
            // ⛔ F3-2: what landed is what a snapshot's log carries on.
            for logged in machine.project.log().operations() {
                assert!(
                    !writes_a_place_twice(&logged.edits),
                    "⛔⛔ {when}: a logged operation writes one place twice: {:?}",
                    logged
                        .edits
                        .iter()
                        .map(|edit| edit.target)
                        .collect::<Vec<_>>()
                );
            }
            let Some(track) = machine.project.track(kick) else {
                panic!("Kick is gone");
            };
            for source in &sources {
                assert!(
                    machine.project.audio_source(*source).is_none(),
                    "⛔ {when}: a sample Ana's undo removed stood"
                );
                assert!(
                    track
                        .chain
                        .devices
                        .iter()
                        .all(|device| !device.samples.contains(&Some(*source))),
                    "⛔ {when}: a pad names a sample that is not here"
                );
            }
            assert!(
                track
                    .chain
                    .devices
                    .iter()
                    .filter(|device| device.domain == Domain::Audio)
                    .all(|device| !device.enabled),
                "⛔ {when}: Ben's bypass was lost"
            );
        }
    }
}

/// ⛔ **A PEER'S SLOT NAMING A SAMPLE THIS MACHINE DOES NOT HAVE IS EMPTIED,
/// NOT REFUSED** — F2-6, at the one-device door (`Target::DeviceSamples`).
#[test]
fn a_peers_slot_naming_a_sample_not_here_is_emptied() {
    let (base, source) = a_room_with_a_pad(AuthorId::new());
    let kick = track_named(&base, "Kick");
    let Some(held) = base.track(kick) else {
        panic!("Kick is there");
    };
    let Some(pads) = held
        .chain
        .devices
        .iter()
        .find(|device| device.domain == Domain::Instrument)
        .map(|device| device.id)
    else {
        panic!("the drum machine is there");
    };
    // ⚠ A sample this machine never heard of, beside one it has.
    let elsewhere = AudioSourceId::new();
    let Some(slots) = chain::set_device_samples(held, pads, vec![Some(source), Some(elsewhere)])
    else {
        panic!("the slots were refused");
    };
    let operation = Operation::new(
        AuthorId::new(),
        base.log().lamport() + 1,
        OpKind::EditDeviceParam,
        vec![slots],
        0,
    );
    let mut here = Machine::from(&base, AuthorId::new());
    here.receive(&operation);
    assert!(
        here.refused.is_empty(),
        "⛔ the peer's slots were refused: {:?}",
        here.refused
    );
    let Some(now) = here.project.track(kick).and_then(|found| {
        found
            .chain
            .devices
            .iter()
            .find(|device| device.id == pads)
            .map(|device| device.samples.clone())
    }) else {
        panic!("the drum machine is gone");
    };
    assert_eq!(
        now,
        vec![Some(source), None],
        "⛔ the slot naming nothing here was not emptied, or the other one moved"
    );
}

// ── F3: what a mend may add to a peer's operation ───────────────────────────

/// A peer's bare removal of `sources` — what a modified build sends, or an
/// honest undo whose slot write a newer whole track covered. ⚠ Only the first
/// carries the source as its `before`: the rest stay small, as a hostile list
/// inside the byte bound would.
fn a_removal_of(author: AuthorId, lamport: u64, sources: &[AudioSource]) -> Operation {
    let edits = sources
        .iter()
        .enumerate()
        .map(|(at, source)| {
            let before = if at == 0 {
                Value::AudioSource(Box::new(source.clone()))
            } else {
                Value::Absent
            };
            Edit::new(
                wavelyne_project::op::Target::AudioSource { id: source.id },
                before,
                Value::Absent,
            )
        })
        .collect();
    Operation::new(author, lamport, OpKind::EditTrack, edits, 0)
}

/// The slots of the drum machine `pads` on Kick.
fn pads_of(project: &Project, pads: DeviceId) -> Vec<Option<AudioSourceId>> {
    let kick = track_named(project, "Kick");
    match project
        .track(kick)
        .and_then(|held| held.chain.devices.iter().find(|each| each.id == pads))
    {
        Some(device) => device.samples.clone(),
        None => panic!("the drum machine is gone"),
    }
}

/// ⛔⛔ **A PEER WHO HOLDS NOTHING NEVER EMPTIES A PAD ON A TRACK THIS MACHINE
/// HANDED TO SOMEBODY ELSE** — F3-1, the M3 review's third round (2026-10-31).
///
/// ▶ The grants and the battles were asked of the operation as it ARRIVED —
/// a bare removal of a sample, which is about no track and so is free — and
/// the mend then put in a write to the pad playing it, on Kick, which this
/// machine had handed to P. ⚠ Nobody asked again, so Q emptied P's pad.
/// SECURITY.md: *"While somebody holds a track they are the only writer for
/// it."* ⛔ What the mend adds is permitted as what arrived was: Q's removal
/// is refused as outside their scope — not a strike, since an honest Q can
/// race P's assignment — and the pad keeps its sample.
#[test]
fn a_peer_holding_nothing_never_empties_a_pad_on_a_track_handed_to_somebody_else() {
    let (me, q) = (AuthorId::new(), AuthorId::new());
    let (base, pads, ids) = a_room_with_pads(me, 1);
    let kick = track_named(&base, "Kick");
    let Some(source) = ids.first().and_then(|id| base.audio_source(*id)).cloned() else {
        panic!("the pad's sample is there");
    };
    let removal = a_removal_of(q, base.log().lamport() + 1, std::slice::from_ref(&source));

    // ⚠ The control: with nothing handed over, the mend empties the pad
    // (F2-6) — so what is refused below is refused for the grant.
    let mut free = Machine::from(&base, me);
    assert_eq!(free.receive(&removal), None, "{:?}", free.refused);
    assert_eq!(pads_of(&free.project, pads), vec![None]);

    let mut here = Machine::from(&base, me);
    here.grants
        .give(kick, PeerId::new(&AuthorId::new().to_string()));
    let refused = here.receive(&removal);
    assert_eq!(
        refused,
        Some(SyncError::OutsideYourScope),
        "⛔⛔ a peer holding nothing wrote, through the mend, a track this machine handed to \
         somebody else"
    );
    assert!(
        refused.is_some_and(|error| !error.is_hostile()),
        "⚠ an honest peer can race the holder: a scope refusal is not a strike"
    );
    assert_eq!(
        pads_of(&here.project, pads),
        vec![Some(source.id)],
        "⛔⛔ the held track's pad lost its sample"
    );
    assert!(
        here.project.audio_source(source.id).is_some(),
        "⛔ the removal landed without its mend"
    );
}

/// ⛔⛔ **A BARE REMOVAL OF TWO SAMPLES ONE PAD PLAYS MENDS THAT PAD ONCE** —
/// F3-2: the hostile shape of the undo above, at the one-device door.
#[test]
fn a_bare_removal_of_two_samples_one_pad_plays_mends_the_pad_once() {
    let (me, them) = (AuthorId::new(), AuthorId::new());
    let (base, pads, ids) = a_room_with_pads(me, 2);
    let sources: Vec<AudioSource> = ids
        .iter()
        .filter_map(|id| base.audio_source(*id).cloned())
        .collect();
    let mut here = Machine::from(&base, me);
    let refused = here.receive(&a_removal_of(them, base.log().lamport() + 1, &sources));
    assert_eq!(refused, None, "{:?}", here.refused);
    assert!(here.refused.is_empty(), "{:?}", here.refused);
    let Some(logged) = here.project.log().operations().last() else {
        panic!("nothing was logged");
    };
    assert!(
        !writes_a_place_twice(&logged.edits),
        "⛔⛔ the mend wrote one drum machine's slots twice in one operation: {:?}",
        logged
            .edits
            .iter()
            .map(|edit| edit.target)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        logged.edits.len(),
        3,
        "⛔ one write to the pad and the two removals"
    );
    assert_eq!(pads_of(&here.project, pads), vec![None, None]);
}

/// ⛔⛔ **WHAT A MEND ADDS IS ONE WRITE PER DEVICE** — F3-2.
///
/// ▶ `MAX_EDITS` was checked on what arrived, and the mend added an edit per
/// removed sample — so a hostile list of 1,024 removals, each a sample some
/// pad plays, landed as 2,048 edits, every pad's slots copied over and over
/// under the session lock. ⛔ The mend writes each device once.
///
/// ⛔⛔ **…NOT A STRIKE, AND NOT A REFUSAL** — F4-2, then R5A-2 (the M3
/// closeout's fifth review round, 2026-10-31). ▶ It was refused as
/// `TooManyEdits`, a strike — but the sender's operation was inside the
/// bound: THIS machine's mend grew it. F4-2 made that a refusal and no strike;
/// R5A-2 found the refusal itself split the room, since what a mend adds
/// depends on what each machine holds — so it lands, here eight writes past
/// the bound, each kit written once. ⚠ A list that ARRIVES past the bound is
/// still a strike (below): no honest build sends one.
#[test]
fn a_removal_list_mended_past_the_edit_bound_lands_with_one_write_per_kit() {
    let me = AuthorId::new();
    // ⚠ Eight drum machines, each with every slot full: 1,024 samples.
    let mut base = Project::new(me, "Kits", 0);
    let mut sources = Vec::new();
    let mut edits = Vec::new();
    for kit in 0..8 {
        let mut track = Track::new(TrackKind::Midi, format!("Kit {kit}"));
        let mut pads = a_stock("drums", Domain::Instrument);
        for slot in 0..chain::MAX_DEVICE_SAMPLES {
            let source = a_sample(kit * chain::MAX_DEVICE_SAMPLES + slot);
            pads.samples.push(Some(source.id));
            edits.extend(ops::add_audio_source(source.clone()).1);
            sources.push(source);
        }
        track.chain.devices.push(pads);
        edits.extend(ops::add_track(track).1);
    }
    let _ = commit(&mut base, (OpKind::AddTrack, edits));
    assert_eq!(sources.len(), MAX_EDITS, "⚠ the fixture fills the bound");
    let at = base.log().lamport() + 1;

    let mut here = Machine::from(&base, me);
    let refused = here.receive(&a_removal_of(AuthorId::new(), at, &sources));
    assert_eq!(
        refused, None,
        "⛔⛔ 1,024 removals, grown past the edit bound by this machine's own mend, were refused"
    );
    assert!(here.refused.is_empty(), "{:?}", here.refused);
    let Some(logged) = here.project.log().operations().last() else {
        panic!("nothing was logged");
    };
    assert!(
        !writes_a_place_twice(&logged.edits),
        "⛔⛔ the mend wrote one drum machine's slots twice"
    );
    assert_eq!(
        logged.edits.len(),
        MAX_EDITS + 8,
        "⛔ not one write per kit: eight kits, 1,024 removals"
    );
    assert_eq!(
        here.project.audio_sources().count(),
        0,
        "⛔ the removals did not land"
    );

    // ⛔ The guard: one removal more than the bound, as it ARRIVES, is still
    // too many edits — and a strike, since no honest build sends it.
    let mut past = sources.clone();
    past.push(a_sample(MAX_EDITS));
    let mut sent = Machine::from(&base, me);
    let refused = sent.receive(&a_removal_of(AuthorId::new(), at, &past));
    assert!(
        matches!(refused, Some(SyncError::TooManyEdits { .. })),
        "⛔ {} removals arrived past the edit bound: {refused:?}",
        past.len()
    );
    assert!(
        refused.as_ref().is_some_and(SyncError::is_hostile),
        "⛔⛔ a list that ARRIVED past the edit bound cost its sender no strike: {refused:?}"
    );

    // ⚠ Eight fewer: the mend's eight writes bring it to the bound exactly.
    let fewer = &sources[..MAX_EDITS - 8];
    let mut there = Machine::from(&base, me);
    let refused = there.receive(&a_removal_of(AuthorId::new(), at, fewer));
    assert_eq!(
        refused, None,
        "⛔ a mended operation at the bound was refused: {:?}",
        there.refused
    );
    assert!(there.refused.is_empty(), "{:?}", there.refused);
}

// ── R5A: the M3 closeout's fifth review round (387.2, 2026-10-31) ───────────

/// [`a_room`], holding `samples` too.
fn a_room_holding(samples: &[AudioSource]) -> Project {
    let mut project = a_room();
    let mut edits = Vec::new();
    for source in samples {
        edits.extend(ops::add_audio_source(source.clone()).1);
    }
    let _ = commit(&mut project, (OpKind::EditSource, edits));
    project
}

/// A drum machine whose slots play `samples`, one each.
fn a_kit_playing(samples: &[AudioSourceId]) -> Device {
    let mut kit = a_stock("drums", Domain::Audio);
    kit.samples = samples.iter().copied().map(Some).collect();
    kit
}

/// ⚠ X's gesture: fifteen tracks of sixty-four drum machines, every one
/// playing `kit` — 960 devices, inside one message.
fn fifteen_tracks_of_kits(author: AuthorId, lamport: u64, kit: AudioSourceId) -> Operation {
    let adds: Vec<Edit> = (0..15)
        .map(|at| {
            let mut track = Track::new(TrackKind::Audio, format!("Kits {at}"));
            track.chain.devices = (0..64).map(|_| a_kit_playing(&[kit])).collect();
            ops::add_track(track).1.remove(0)
        })
        .collect();
    Operation::new(author, lamport, OpKind::AddTrack, adds, 0)
}

/// ⚠ Y's, concurrent: the kit out, and a hundred more removals — of sounds
/// this room never held, as an undo of a big import can carry.
fn the_kit_and_a_hundred_more_out(author: AuthorId, lamport: u64, kit: &AudioSource) -> Operation {
    let mut out = vec![kit.clone()];
    out.extend((2..102).map(a_sample));
    a_removal_of(author, lamport, &out)
}

/// ⛔⛔ **A MEND PAST THE EDIT BOUND LANDS, IN EVERY ORDER** — R5A-2.
///
/// ▶ F4-2 asked the bound again of the MENDED operation, and what a mend adds
/// is a function of what this machine holds. ⚠ X adds 960 drum machines
/// playing the kit while Y removes it with a hundred more: where X's arrived
/// first, Y's mend made 1,061 edits and was refused — the kit stayed; where
/// Y's arrived first, it landed and X's machines were mended empty — the kit
/// went. Two songs, for good, without a word. ⛔ A mend is never refused for
/// its size: it adds at most one edit per stock device here, and costs a walk
/// of the project (`project/removal_cost.rs`).
#[test]
fn a_mend_past_the_edit_bound_lands_in_every_order() {
    let kit = a_sample(1);
    let base = a_room_holding(std::slice::from_ref(&kit));
    let clock = base.log().lamport();
    let from_x = fifteen_tracks_of_kits(AuthorId::new(), clock + 1, kit.id);
    let from_y = the_kit_and_a_hundred_more_out(AuthorId::new(), clock + 1, &kit);

    let mut ends: Vec<Machine> = Vec::new();
    for order in [[&from_x, &from_y], [&from_y, &from_x]] {
        let mut machine = Machine::from(&base, AuthorId::new());
        for operation in order {
            let _ = machine.receive(operation);
        }
        ends.push(machine);
    }
    let (x_first, y_first) = (&ends[0], &ends[1]);
    assert_eq!(
        x_first.project.audio_source(kit.id).is_some(),
        y_first.project.audio_source(kit.id).is_some(),
        "⛔⛔ the kit is in one machine's song and not the other's: X then Y refused {:?}, Y \
         then X refused {:?}",
        x_first.refused,
        y_first.refused
    );
    assert!(
        x_first.state() == y_first.state(),
        "⛔⛔ two arrival orders, two songs"
    );
    for machine in &ends {
        assert!(machine.refused.is_empty(), "⛔ {:?}", machine.refused);
        assert!(
            machine.project.audio_source(kit.id).is_none(),
            "⛔ Y's removal of the kit did not land"
        );
    }
    let mended = x_first
        .project
        .log()
        .operations()
        .last()
        .map_or(0, |logged| logged.edits.len());
    assert!(
        mended > MAX_EDITS,
        "⚠ the fixture never took the mend past the bound ({mended} edits logged), so it \
         proved nothing"
    );
}

/// ⛔⛔ **A NEWCOMER WHO JOINS AFTER A MEND PAST THE BOUND HOLDS THE SAME SONG,
/// AND HEARS WHAT COMES NEXT AS EVERYBODY DOES** — R5A-2's log and snapshot
/// path, with R5A-3's rule.
///
/// ▶ The mended operation is what is logged — the journal and a replay hold
/// exactly what landed — so the snapshot a newcomer adopts carries an
/// operation of more than `MAX_EDITS` edits. ⚠ Adopting replays nothing
/// through `admit`, so nothing is refused; but the newcomer's last-writer-wins
/// table is relearned from that log (`Sync::rebuilt`), and a mend's own
/// writes decide nothing (R5A-3) — so the log must say which they are. ⛔ Z,
/// concurrent with Y and still in flight when the newcomer joins, puts a
/// sample on one of X's drum machines: it lands everywhere, or nowhere.
#[test]
fn a_newcomer_after_a_mend_past_the_bound_holds_the_same_song_and_hears_the_same_next() {
    let (kit, other) = (a_sample(1), a_sample(2));
    let base = a_room_holding(&[kit.clone(), other.clone()]);
    let clock = base.log().lamport();
    let from_x = fifteen_tracks_of_kits(AuthorId::new(), clock + 1, kit.id);
    let from_y = the_kit_and_a_hundred_more_out(AuthorId::new(), clock + 10, &kit);

    let mut host = Machine::from(&base, AuthorId::new());
    let _ = host.receive(&from_x);
    let _ = host.receive(&from_y);
    let mut other_way = Machine::from(&base, AuthorId::new());
    let _ = other_way.receive(&from_y);
    let _ = other_way.receive(&from_x);

    // ▶ The newcomer adopts the host's snapshot, as `Session::adopt_snapshot`
    // does: the shared manifest, read through the one reader, stripped again.
    let bytes = wavelyne_project::file::manifest::write_shared(&host.project);
    let opened = match wavelyne_project::file::manifest::read(&bytes) {
        Ok(opened) => opened,
        Err(error) => panic!("⛔⛔ the newcomer could not read the host's snapshot: {error}"),
    };
    let mut newcomer = Machine::from(&opened.project.into_shared(), AuthorId::new());

    // ⚠ Z: stamped between X and Y — made before Z had heard Y — puts the
    // other sample on the first drum machine X added.
    let Some((track, device)) = host
        .project
        .tracks()
        .iter()
        .find(|track| track.name == "Kits 0")
        .and_then(|track| {
            track
                .chain
                .devices
                .first()
                .map(|device| (track.id, device.id))
        })
    else {
        panic!("X's tracks are not here");
    };
    let from_z = Operation::new(
        AuthorId::new(),
        clock + 5,
        OpKind::EditDeviceParam,
        vec![Edit::new(
            wavelyne_project::op::Target::DeviceSamples { track, device },
            Value::Absent,
            Value::Samples(vec![Some(other.id)]),
        )],
        0,
    );
    for machine in [&mut host, &mut other_way, &mut newcomer] {
        let _ = machine.receive(&from_z);
    }

    assert!(
        newcomer.state() == other_way.state(),
        "⛔⛔ the newcomer and a machine that heard Y before X hold different songs (newcomer \
         refused {:?}; other refused {:?})",
        newcomer.refused,
        other_way.refused
    );
    assert!(
        newcomer.state() == host.state(),
        "⛔⛔ the newcomer and the host it joined hold different songs, once Z arrived (newcomer \
         refused {:?}; host refused {:?})",
        newcomer.refused,
        host.refused
    );
    let pad = newcomer.project.track(track).and_then(|held| {
        held.chain
            .devices
            .iter()
            .find(|each| each.id == device)
            .map(|each| each.samples.clone())
    });
    assert_eq!(
        pad,
        Some(vec![Some(other.id)]),
        "⛔ Z's sample, newer than X's kit and concurrent with Y, did not land"
    );
}

/// ⛔⛔ **THREE HONEST WRITES TO ONE PAD END THE SAME IN EVERY ORDER** —
/// R5A-3 (older code, F2-6).
///
/// ▶ X puts sample s on a pad (stamp 5), Z puts s3 there a moment later (7),
/// and Y — who has seen neither — removes s (10). ⚠ The mend's own write —
/// emptying the pad where it played s when Y's arrived — was recorded for
/// last-writer-wins at Y's stamp, so Z's newer assignment was dropped on the
/// machines that heard X before Y, and kept everywhere else. ⛔ What decides
/// last-writer-wins is what the sender wrote; the mend's own writes decide
/// nothing — they follow from the removal, and every machine reaches the
/// same slots by its own mend or by the arrival of what it mended.
#[test]
fn three_honest_writes_to_one_pad_and_a_removal_end_the_same_in_every_order() {
    let (s, s3) = (a_sample(1), a_sample(3));
    let mut base = a_room_holding(&[s.clone(), s3.clone()]);
    let mut track = Track::new(TrackKind::Audio, "Pads");
    let pad = a_stock("drums", Domain::Audio);
    let (t, d) = (track.id, pad.id);
    track.chain.devices = vec![pad];
    let _ = commit(&mut base, ops::add_track(track));
    let clock = base.log().lamport();
    let assign = |lamport: u64, to: AudioSourceId| {
        Operation::new(
            AuthorId::new(),
            lamport,
            OpKind::EditDeviceParam,
            vec![Edit::new(
                wavelyne_project::op::Target::DeviceSamples {
                    track: t,
                    device: d,
                },
                Value::Absent,
                Value::Samples(vec![Some(to)]),
            )],
            0,
        )
    };
    let sent = [
        assign(clock + 5, s.id),
        a_removal_of(AuthorId::new(), clock + 10, std::slice::from_ref(&s)),
        assign(clock + 7, s3.id),
    ];
    let mut agreed: Option<(Vec<usize>, Vec<Option<AudioSourceId>>)> = None;
    for order in permutations(&[0_usize, 1, 2]) {
        let mut machine = Machine::from(&base, AuthorId::new());
        for at in &order {
            let _ = machine.receive(&sent[*at]);
        }
        let slots = machine
            .project
            .track(t)
            .and_then(|held| held.chain.devices.first())
            .map(|held| held.samples.clone())
            .unwrap_or_default();
        match &agreed {
            None => agreed = Some((order, slots)),
            Some((first, was)) => assert_eq!(
                *was, slots,
                "⛔⛔ one pad, three honest edits, two answers — order {first:?} (X, Y, Z = 0, \
                 1, 2) against {order:?}; refused there: {:?}",
                machine.refused
            ),
        }
    }
    assert_eq!(
        agreed.map(|(_, slots)| slots),
        Some(vec![Some(s3.id)]),
        "⛔ the newest assignment, of a sample nobody removed, is not what the pad plays"
    );
}
