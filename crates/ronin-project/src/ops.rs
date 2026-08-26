//! ⛔ **The mutation API — and not one function here mutates anything.**
//!
//! Every one of these builds the [`Edit`]s for a gesture and hands them back.
//! [`crate::Project::commit`] is what turns them into an [`Operation`] with a
//! Lamport stamp, applies it, and records it. That split is the whole reason the
//! rule "every mutation is an `Operation`" can be structural rather than
//! remembered: a builder has no `&mut Project` to misuse.
//!
//! ⚠ **A builder never fills in `before`.** [`crate::Project::apply`] reconciles
//! it from what was actually displaced at the moment of the change, so a guess
//! here would be dead weight at best and a wrong undo at worst. [`edit`] puts
//! [`Value::Absent`] in the slot and says so.
//!
//! ⚠ **Granularity lives here.** A marquee drag is one call to
//! [`move_notes`] with forty ids, which becomes one operation with forty edits
//! and one undo press — not forty calls to a single-note mover.

use crate::clip::{Clip, ClipContent, Fade};
use crate::id::{AuthorId, ClipId, MidiSourceId, NoteId, TrackId};
use crate::op::{
    ClipField, Edit, MidiSourceField, NoteField, OpKind, ProjectField, Target, TrackField, Value,
};
use crate::project::{Marker, Project, ProjectSettings, TempoMark, TimeSigMark};
use crate::source::{AudioSource, MidiSource, Note};
use crate::track::{DeviceChain, Track, TrackKind};

/// One edit, with the `before` left for [`crate::Project::apply`] to fill in.
///
/// ⛔ The placeholder is deliberate and it is documented at every call site in
/// this module. See the module note.
#[must_use]
pub fn edit(target: Target, after: Value) -> Edit {
    Edit::new(target, Value::Absent, after)
}

/// A gesture: what it is called, and what it changes.
///
/// ⚠ Returned rather than applied, so a caller can inspect a gesture before
/// committing it — which is what a drag preview is.
pub type Gesture = (OpKind, Vec<Edit>);

// ── The project itself ──────────────────────────────────────────────────────

/// Renames the project.
#[must_use]
pub fn rename_project(name: impl Into<String>) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::Name,
            },
            Value::Text(name.into()),
        )],
    )
}

/// Sets the tempo at tick zero.
#[must_use]
pub fn set_tempo(bpm: f64) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::Tempo,
            },
            Value::Real(bpm),
        )],
    )
}

/// Moves the loop brace.
///
/// ⚠ **One operation with three edits**, because a producer dragging a loop
/// brace performed one gesture. Three operations would take three undo presses
/// to put back.
#[must_use]
pub fn set_loop(start: u64, end: u64, enabled: bool) -> Gesture {
    (
        OpKind::EditProject,
        vec![
            edit(
                Target::ProjectField {
                    field: ProjectField::LoopStart,
                },
                Value::Ticks(start),
            ),
            edit(
                Target::ProjectField {
                    field: ProjectField::LoopEnd,
                },
                Value::Ticks(end),
            ),
            edit(
                Target::ProjectField {
                    field: ProjectField::LoopEnabled,
                },
                Value::Bool(enabled),
            ),
        ],
    )
}

/// Replaces the whole tempo map.
///
/// ⚠ Different from [`set_tempo`], which moves the mark at tick zero. This is
/// what an import, a template and a tempo-map editor use.
#[must_use]
pub fn set_tempo_map(map: Vec<TempoMark>) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::TempoMap,
            },
            Value::TempoMap(map),
        )],
    )
}

/// Replaces the whole time-signature map.
#[must_use]
pub fn set_time_sig_map(map: Vec<TimeSigMark>) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::TimeSigMap,
            },
            Value::TimeSigMap(map),
        )],
    )
}

/// Replaces every marker on the timeline.
#[must_use]
pub fn set_markers(markers: Vec<Marker>) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::Markers,
            },
            Value::Markers(markers),
        )],
    )
}

/// Replaces the project's own settings.
#[must_use]
pub fn set_settings(settings: ProjectSettings) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::Settings,
            },
            Value::Settings(Box::new(settings)),
        )],
    )
}

/// Replaces the master chain.
#[must_use]
pub fn set_master_chain(chain: DeviceChain) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::MasterChain,
            },
            Value::Chain(Box::new(chain)),
        )],
    )
}

// ── Tracks ──────────────────────────────────────────────────────────────────

/// Adds a track.
#[must_use]
pub fn add_track(track: Track) -> Gesture {
    (
        OpKind::AddTrack,
        vec![edit(
            Target::Track { id: track.id },
            Value::Track(Box::new(track)),
        )],
    )
}

/// Adds a plain track of the given kind.
#[must_use]
pub fn add_new_track(kind: TrackKind, name: impl Into<String>) -> Gesture {
    add_track(Track::new(kind, name))
}

/// Removes a track.
///
/// ⚠ Its clips go with it — see [`crate::Project::apply`]. Undo restores both,
/// because the removal's `before` carries the whole track and each clip's
/// removal is its own edit.
#[must_use]
pub fn remove_track(project: &Project, id: TrackId) -> Gesture {
    let mut edits: Vec<Edit> = project
        .clips_on(id)
        .iter()
        .map(|clip| edit(Target::Clip { id: clip.id }, Value::Absent))
        .collect();
    edits.push(edit(Target::Track { id }, Value::Absent));
    (OpKind::RemoveTrack, edits)
}

/// Renames a track.
#[must_use]
pub fn rename_track(id: TrackId, name: impl Into<String>) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::Name,
            },
            Value::Text(name.into()),
        )],
    )
}

/// Recolours a track.
#[must_use]
pub fn set_track_color(id: TrackId, color: u32) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::Color,
            },
            Value::Int(i64::from(color)),
        )],
    )
}

/// Moves a fader. ⚠ [`OpKind::Mix`], so a drag coalesces into one undo press.
#[must_use]
pub fn set_track_gain(id: TrackId, gain_db: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::GainDb,
            },
            Value::Real(f64::from(gain_db)),
        )],
    )
}

/// Moves a pan control. ⚠ Coalescing, like the fader.
#[must_use]
pub fn set_track_pan(id: TrackId, pan: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::Pan,
            },
            Value::Real(f64::from(pan)),
        )],
    )
}

/// Sets one of a track's flags.
#[must_use]
pub fn set_track_flag(id: TrackId, field: TrackField, on: bool) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(Target::TrackField { id, field }, Value::Bool(on))],
    )
}

/// Replaces the order tracks are drawn in.
#[must_use]
pub fn reorder_tracks(order: Vec<TrackId>) -> Gesture {
    (
        OpKind::ReorderTracks,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::TrackOrder,
            },
            Value::TrackOrder(order),
        )],
    )
}

// ── Sources ─────────────────────────────────────────────────────────────────

/// Puts a pattern in the project.
#[must_use]
pub fn add_midi_source(source: MidiSource) -> Gesture {
    (
        OpKind::EditSource,
        vec![edit(
            Target::MidiSource { id: source.id },
            Value::MidiSource(Box::new(source)),
        )],
    )
}

/// Puts a set of samples in the project.
#[must_use]
pub fn add_audio_source(source: AudioSource) -> Gesture {
    (
        OpKind::EditSource,
        vec![edit(
            Target::AudioSource { id: source.id },
            Value::AudioSource(Box::new(source)),
        )],
    )
}

/// Renames a pattern.
#[must_use]
pub fn rename_midi_source(id: MidiSourceId, name: impl Into<String>) -> Gesture {
    (
        OpKind::EditSource,
        vec![edit(
            Target::MidiSourceField {
                id,
                field: MidiSourceField::Name,
            },
            Value::Text(name.into()),
        )],
    )
}

// ── Clips ───────────────────────────────────────────────────────────────────

/// Places a clip.
#[must_use]
pub fn add_clip(clip: Clip) -> Gesture {
    (
        OpKind::AddClip,
        vec![edit(
            Target::Clip { id: clip.id },
            Value::Clip(Box::new(clip)),
        )],
    )
}

/// ⛔ **Places a pattern on a track — a *placement*, not a copy.**
///
/// Call it thirty-two times with the same `source` and there are thirty-two
/// clips and **one** pattern. Editing the pattern changes all of them, which is
/// the whole of TASK-037A.
#[must_use]
pub fn place_pattern(
    track_id: TrackId,
    source: MidiSourceId,
    start_tick: u64,
    length_ticks: u64,
    name: impl Into<String>,
) -> Gesture {
    add_clip(Clip {
        id: ClipId::new(),
        track_id,
        start_tick,
        length_ticks,
        content_offset_ticks: 0,
        loop_enabled: true,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: name.into(),
        muted: false,
        content: ClipContent::Midi {
            source_id: source,
            transpose_semis: 0,
        },
    })
}

/// Removes clips. ⚠ Plural — deleting a selection is one gesture.
#[must_use]
pub fn remove_clips(ids: &[ClipId]) -> Gesture {
    (
        OpKind::RemoveClip,
        ids.iter()
            .map(|id| edit(Target::Clip { id: *id }, Value::Absent))
            .collect(),
    )
}

/// Moves clips along the timeline.
///
/// ⚠ **One operation for the whole selection.** Dragging eight clips and
/// undoing it must take one press.
#[must_use]
pub fn move_clips(moves: &[(ClipId, u64)]) -> Gesture {
    (
        OpKind::MoveClips,
        moves
            .iter()
            .map(|(id, start)| {
                edit(
                    Target::ClipField {
                        id: *id,
                        field: ClipField::StartTick,
                    },
                    Value::Ticks(*start),
                )
            })
            .collect(),
    )
}

/// Trims a clip from one end or the other.
///
/// ⚠ **A trim from the left moves the content offset as well as the start**, or
/// the material slides along with the edge — which is a move, not a trim. Both
/// halves are one operation, so one undo press puts the edge back.
#[must_use]
pub fn trim_clip(id: ClipId, start_tick: u64, length_ticks: u64, content_offset: u64) -> Gesture {
    (
        OpKind::TrimClip,
        vec![
            edit(
                Target::ClipField {
                    id,
                    field: ClipField::StartTick,
                },
                Value::Ticks(start_tick),
            ),
            edit(
                Target::ClipField {
                    id,
                    field: ClipField::LengthTicks,
                },
                Value::Ticks(length_ticks),
            ),
            edit(
                Target::ClipField {
                    id,
                    field: ClipField::ContentOffsetTicks,
                },
                Value::Ticks(content_offset),
            ),
        ],
    )
}

/// Renames a clip.
#[must_use]
pub fn rename_clip(id: ClipId, name: impl Into<String>) -> Gesture {
    (
        OpKind::EditClip,
        vec![edit(
            Target::ClipField {
                id,
                field: ClipField::Name,
            },
            Value::Text(name.into()),
        )],
    )
}

/// Transposes one placement. ⚠ **The placement, never the pattern.**
#[must_use]
pub fn transpose_clip(id: ClipId, semis: i8) -> Gesture {
    (
        OpKind::EditClip,
        vec![edit(
            Target::ClipField {
                id,
                field: ClipField::TransposeSemis,
            },
            Value::Int(i64::from(semis)),
        )],
    )
}

/// ⛔ ***Make unique*** — forks a clip off the pattern it shares.
///
/// The explicit action § 2.4b names. Before it, editing the pattern changed
/// every placement; after it, this clip has a pattern of its own and the rest
/// are untouched.
///
/// ⚠ Returns `None` when the clip is not MIDI, or when its pattern is not in the
/// project. It is deliberately **not** an error to make a clip unique that is
/// already the only placement — a producer who presses it twice should get the
/// same answer both times, and the second fork simply has one reference like the
/// first did.
#[must_use]
pub fn make_clip_unique(project: &Project, id: ClipId) -> Option<Gesture> {
    let clip = project.clip(id)?;
    let source_id = clip.content.midi_source()?;
    let source = project.midi_source(source_id)?;

    let fork = source.forked(format!("{} copy", source.name));
    let fork_id = fork.id;
    let transpose_semis = clip.content.transpose_semis();

    Some((
        OpKind::MakeUnique,
        vec![
            // ⚠ The new pattern first. A clip pointing at a source that is not
            // in the project is refused by `apply`, so the order is not a style
            // choice — reversed, this operation would not apply at all.
            edit(
                Target::MidiSource { id: fork_id },
                Value::MidiSource(Box::new(fork)),
            ),
            edit(
                Target::Clip { id },
                Value::Clip(Box::new(Clip {
                    content: ClipContent::Midi {
                        source_id: fork_id,
                        transpose_semis,
                    },
                    ..clip.clone()
                })),
            ),
        ],
    ))
}

// ── Notes ───────────────────────────────────────────────────────────────────

/// Puts notes in a pattern. ⚠ Plural — a paste is one gesture.
#[must_use]
pub fn add_notes(source: MidiSourceId, notes: Vec<Note>) -> Gesture {
    (
        OpKind::AddNotes,
        notes
            .into_iter()
            .map(|note| {
                edit(
                    Target::Note {
                        source,
                        id: note.id,
                    },
                    Value::Note(Box::new(note)),
                )
            })
            .collect(),
    )
}

/// Takes notes out of a pattern.
#[must_use]
pub fn remove_notes(source: MidiSourceId, ids: &[NoteId]) -> Gesture {
    (
        OpKind::RemoveNotes,
        ids.iter()
            .map(|id| edit(Target::Note { source, id: *id }, Value::Absent))
            .collect(),
    )
}

/// ⛔ **Moves notes — the marquee drag.**
///
/// One operation with one edit per note. ⚠ The roadmap's example: forty notes
/// dragged is **one** undo press, and if it is forty the feature is wrong even
/// though the code is right.
#[must_use]
pub fn move_notes(source: MidiSourceId, moves: &[(NoteId, u64)]) -> Gesture {
    (
        OpKind::MoveNotes,
        moves
            .iter()
            .map(|(id, start)| {
                edit(
                    Target::NoteField {
                        source,
                        id: *id,
                        field: NoteField::StartTick,
                    },
                    Value::Ticks(*start),
                )
            })
            .collect(),
    )
}

/// Transposes notes inside a pattern.
///
/// ⚠ **Different from [`transpose_clip`], and both are wanted.** This changes
/// the material, so every placement of the pattern hears it. `transpose_clip`
/// changes one placement.
#[must_use]
pub fn transpose_notes(source: MidiSourceId, pitches: &[(NoteId, u8)]) -> Gesture {
    (
        OpKind::MoveNotes,
        pitches
            .iter()
            .map(|(id, pitch)| {
                edit(
                    Target::NoteField {
                        source,
                        id: *id,
                        field: NoteField::Pitch,
                    },
                    Value::Int(i64::from(*pitch)),
                )
            })
            .collect(),
    )
}

/// Sets velocities inside a pattern.
#[must_use]
pub fn set_velocities(source: MidiSourceId, velocities: &[(NoteId, u8)]) -> Gesture {
    (
        OpKind::EditNotes,
        velocities
            .iter()
            .map(|(id, velocity)| {
                edit(
                    Target::NoteField {
                        source,
                        id: *id,
                        field: NoteField::Velocity,
                    },
                    Value::Int(i64::from(*velocity)),
                )
            })
            .collect(),
    )
}

/// A note with Ronin's defaults, for a caller that only cares about the four
/// things a producer actually chooses.
#[must_use]
pub fn note(author: AuthorId, start_tick: u64, length_ticks: u64, pitch: u8, velocity: u8) -> Note {
    Note {
        id: NoteId::new(),
        start_tick,
        length_ticks,
        pitch,
        velocity,
        release_velocity: 64,
        channel: 0,
        author,
    }
}
