//! ⛔⛔ **A PEER'S FIELD EDIT COPIES NOTHING WHOLE** — R5A-4, the M3
//! closeout's fifth review round (387.2, 2026-10-31).
//!
//! ▶ `Sync::lands` asks, of every edit, whether an entity it sits inside has
//! been removed here (`removed_around`), and of an entity's own edit whether it
//! stands here (`present_here`, `removed_here`). ⚠ Each asked
//! `TrackLookup::current` — `Project::value_at`, which CLONES the value — so
//! every note edit copied its whole part and every knob, track-field, slots or
//! automation edit copied its whole track, this machine's plugin blobs with
//! it, once per edit, before any check. Measured by the reviewer: 1,024
//! velocity edits on a 50,000-note part took 1.96 s against 13.9 ms on a
//! 1,024-note part; 1,024 knob edits on a track holding a 32 MiB plugin state
//! took 6.32 s against 2.2 ms — and an honest knob frame 6.8 ms.
//!
//! ⛔ **Counted, not timed**: the lookup below counts every value it is asked
//! for whose answer is a whole track, clip, part, sample set or pattern. A
//! question of existence has its own door (`TrackLookup::holds`), which copies
//! nothing.

use std::cell::Cell;
use std::collections::BTreeSet;

use wavelyne_project::id::{AuthorId, ClipId, DeviceId, NoteId, TrackId};
use wavelyne_project::kumite::Battle;
use wavelyne_project::op::{Edit, NoteField, OpKind, Operation, Target, Value};
use wavelyne_project::ops;
use wavelyne_project::peer::PeerId;
use wavelyne_project::project::{ApplyError, Project};
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::sync::{Permissions, Sync, Verdict, MAX_EDITS};
use wavelyne_project::takeover::{Grants, Mend, TrackLookup};
use wavelyne_project::track::{Device, DeviceKind, Domain, PluginIdentity, Track, TrackKind};

// ⚠ Workspace dependencies this test does not use directly.
use serde as _;
use syn as _;
use thiserror as _;
use ts_rs as _;
use uuid as _;

/// ⛔ **This machine's project, counting every whole entity it is asked to
/// hand over** — everything else it answers exactly as the project does.
struct Counting<'a> {
    project: &'a Project,
    /// How many times `current` was asked for a whole entity.
    whole: Cell<usize>,
}

impl<'a> Counting<'a> {
    const fn of(project: &'a Project) -> Self {
        Self {
            project,
            whole: Cell::new(0),
        }
    }
}

impl TrackLookup for Counting<'_> {
    fn track_of_clip(&self, clip: ClipId) -> Option<TrackId> {
        self.project.track_of_clip(clip)
    }

    fn current(&self, target: &Target) -> Option<Value> {
        if matches!(
            target,
            Target::Track { .. }
                | Target::Clip { .. }
                | Target::MidiSource { .. }
                | Target::AudioSource { .. }
                | Target::Pattern { .. }
        ) {
            self.whole.set(self.whole.get() + 1);
        }
        self.project.current(target)
    }

    fn holds(&self, target: &Target) -> Option<bool> {
        self.project.holds(target)
    }

    fn admissible(&self, operation: &Operation) -> Result<(), ApplyError> {
        self.project.admissible(operation)
    }

    fn mend(
        &self,
        operation: &mut Operation,
        barred: &BTreeSet<TrackId>,
    ) -> Result<Mend, ApplyError> {
        self.project.mend(operation, barred)
    }
}

/// `operation` arriving from its author through `lookup`, as `Session::admit`
/// hands it over.
fn admitted(sync: &mut Sync, lookup: &Counting<'_>, operation: &Operation) -> Verdict {
    let raw = match serde_json::to_string(operation) {
        Ok(raw) => raw,
        Err(error) => panic!("an operation serialises: {error}"),
    };
    let grants = Grants::default();
    let battle = Battle::default();
    let said = sync.admit(
        &raw,
        &PeerId::new(&operation.author.to_string()),
        lookup.project.log().author(),
        lookup.project.log().lamport(),
        Permissions {
            grants: &grants,
            tracks: lookup,
            battle: &battle,
            clips: lookup.project,
        },
    );
    match said {
        Ok(verdict) => verdict,
        Err(error) => panic!("the peer's edits were refused: {error}"),
    }
}

/// A note of a long part.
fn a_note(at: usize, author: AuthorId) -> Note {
    Note {
        id: NoteId::new(),
        start_tick: (at as u64 % 240) * 960,
        length_ticks: 240,
        pitch: 60,
        velocity: 100,
        release_velocity: 64,
        channel: 0,
        chance: 100,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        expression: Default::default(),
        group: 0,
        author,
    }
}

/// A stock device with `params` controls.
fn a_device(params: usize) -> Device {
    Device {
        id: DeviceId::new(),
        kind: DeviceKind::Stock {
            type_id: "eq".to_owned(),
        },
        domain: Domain::Audio,
        enabled: true,
        state: Vec::new(),
        params: vec![0.0; params],
        samples: Vec::new(),
        group: None,
        preset_name: None,
        latency_samples: 0,
    }
}

/// ⛔⛔ **ONE FRAME OF A PEER'S VELOCITY DRAG OVER 1,024 NOTES COPIES NO
/// PART.** ▶ Each note edit asked whether the part it sits in had been
/// removed — by copying the part.
#[test]
fn a_thousand_note_edits_from_a_peer_copy_no_whole_part() {
    let mut project = Project::new(AuthorId::new(), "Part", 0);
    let author = project.log().author();
    let mut part = MidiSource::empty("Long part", 960 * 4 * 64);
    let mut ids = Vec::new();
    for at in 0..4_096 {
        let note = a_note(at, author);
        ids.push(note.id);
        part.notes.insert(note.id, note);
    }
    let source = part.id;
    if let Err(error) = project.commit(ops::add_midi_source(part), 0) {
        panic!("the part is refused: {error}");
    }
    let mut sync = Sync::new().rebuilt(project.log().operations());
    let edits: Vec<Edit> = ids
        .iter()
        .take(MAX_EDITS)
        .map(|id| {
            Edit::new(
                Target::NoteField {
                    source,
                    id: *id,
                    field: NoteField::Velocity,
                },
                Value::Absent,
                Value::Int(64),
            )
        })
        .collect();
    let drag = Operation::new(
        AuthorId::new(),
        project.log().lamport() + 1,
        OpKind::MoveNotes,
        edits,
        0,
    );

    let lookup = Counting::of(&project);
    let verdict = admitted(&mut sync, &lookup, &drag);
    let copied = lookup.whole.get();
    let Verdict::Apply(landed) = verdict else {
        panic!("⛔ the peer's drag was superseded by nothing");
    };
    assert_eq!(
        landed.edits.len(),
        MAX_EDITS,
        "⛔ an edit of the drag was dropped"
    );
    assert_eq!(
        copied, 0,
        "⛔⛔ a peer's {MAX_EDITS} note edits copied a whole entity {copied} times — the part, \
         once per edit, to ask whether it was still here"
    );
}

/// ⛔⛔ **A PEER'S 1,024 KNOB EDITS COPY NO TRACK** — the track half. ▶ Each
/// asked whether its track had been removed by copying it, and with it this
/// machine's hosted plugin's state.
#[test]
fn a_thousand_knob_edits_from_a_peer_copy_no_whole_track() {
    let mut project = Project::new(AuthorId::new(), "Knobs", 0);
    let mut track = Track::new(TrackKind::Audio, "Synth");
    let mut plugin = a_device(0);
    plugin.kind = DeviceKind::Vst3 {
        identity: PluginIdentity {
            uid: "ABCD".to_owned(),
            name: "Alpha".to_owned(),
            vendor: "V".to_owned(),
            version: "1".to_owned(),
        },
    };
    let knobs: Vec<Device> = (0..4).map(|_| a_device(256)).collect();
    let ids: Vec<DeviceId> = knobs.iter().map(|device| device.id).collect();
    track.chain.devices = std::iter::once(plugin).chain(knobs).collect();
    let id = track.id;
    if let Err(error) = project.commit(ops::add_track(track), 0) {
        panic!("the track is refused: {error}");
    }
    // ⚠ This machine's own capture of the plugin, as Save keeps it — the blob
    // every copy of the track carried.
    let plugin_id = project
        .track(id)
        .and_then(|held| held.chain.devices.first())
        .map(|device| device.id);
    if let Some(plugin_id) = plugin_id {
        let kind = DeviceKind::Vst3 {
            identity: PluginIdentity {
                uid: "ABCD".to_owned(),
                name: "Alpha".to_owned(),
                vendor: "V".to_owned(),
                version: "1".to_owned(),
            },
        };
        let kept = project.keep_device_state(id, plugin_id, &kind, vec![7; 1 << 20]);
        assert!(
            matches!(kept, Ok(true)),
            "the capture was not kept: {kept:?}"
        );
    }
    let mut sync = Sync::new().rebuilt(project.log().operations());
    let edits: Vec<Edit> = ids
        .iter()
        .flat_map(|device| (0..256_u32).map(move |index| (*device, index)))
        .take(MAX_EDITS)
        .map(|(device, index)| {
            Edit::new(
                Target::DeviceParam {
                    track: id,
                    device,
                    index,
                },
                Value::Absent,
                Value::Real(0.5),
            )
        })
        .collect();
    let turn = Operation::new(
        AuthorId::new(),
        project.log().lamport() + 1,
        OpKind::EditTrack,
        edits,
        0,
    );

    let lookup = Counting::of(&project);
    let verdict = admitted(&mut sync, &lookup, &turn);
    let copied = lookup.whole.get();
    let Verdict::Apply(landed) = verdict else {
        panic!("⛔ the peer's knob turns were superseded by nothing");
    };
    assert_eq!(landed.edits.len(), MAX_EDITS, "⛔ a knob edit was dropped");
    assert_eq!(
        copied, 0,
        "⛔⛔ a peer's {MAX_EDITS} knob edits copied a whole entity {copied} times — the track, \
         its 1 MiB plugin state with it, once per edit"
    );
}
