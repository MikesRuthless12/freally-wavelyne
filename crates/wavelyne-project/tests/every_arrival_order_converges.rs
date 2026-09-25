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
use wavelyne_project::sync::{Permissions, Sync, Verdict};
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

    /// A peer's operation arriving, exactly as `Session::admit` handles it.
    fn receive(&mut self, operation: &Operation) {
        let Ok(raw) = serde_json::to_string(operation) else {
            panic!("an operation serialises");
        };
        let grants = Grants::default();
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
                grants: &grants,
                tracks: &self.project,
                battle: &battle,
                clips: &self.project,
            },
        );
        let verdict = match verdict {
            Ok(verdict) => verdict,
            Err(error) => {
                self.refused.push(format!("admit: {error}"));
                return;
            }
        };
        self.project.observe(verdict.operation().lamport);
        if let Verdict::Apply(operation) = verdict {
            if let Err(error) = self.project.accept(&operation) {
                self.refused.push(format!("apply: {error}"));
            }
        }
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
        },
        PatternRow {
            track: lead_id,
            clip: Some(lead_clip),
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
