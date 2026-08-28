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

use crate::clip::{Clip, ClipContent, Fade, GainPoint, StretchMode};
use crate::id::{AudioSourceId, AuthorId, ClipId, MidiSourceId, NoteId, TrackId};
use crate::op::{
    ClipField, Edit, MidiSourceField, NoteField, OpKind, ProjectField, Target, TrackField, Value,
};
use crate::project::{Marker, Project, ProjectSettings, TempoMark, TimeSigMark};
use crate::source::{AudioSource, CcLane, CcPoint, MidiSource, Note};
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

/// ⛔ **Drags the end of the timeline** — TASK-045A.
///
/// ⚠ The ceiling is two hours and it is **not** applied here. A builder never
/// validates: [`crate::Project::apply`] is the one place that refuses a value,
/// and it refuses this one with a sentence naming the limit. A clamp here would
/// silently move the producer's drag somewhere they did not put it.
#[must_use]
pub fn set_length(ticks: u64) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::Length,
            },
            Value::Ticks(ticks),
        )],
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

/// Moves the master fader. ⚠ [`OpKind::Mix`], so a drag is one undo press.
#[must_use]
pub fn set_master_gain(gain_db: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::MasterGainDb,
            },
            Value::Real(f64::from(gain_db)),
        )],
    )
}

/// Moves the master pan. ⚠ Coalescing, like the fader.
#[must_use]
pub fn set_master_pan(pan: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::MasterPan,
            },
            Value::Real(f64::from(pan)),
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

/// ⛔ **Replaces a whole track**, for the compound fields.
///
/// ⚠ Routing, sends and the device chain are not `TrackField`s — that list is
/// deliberately only the scalars that get dragged, because a whole-track value
/// costs more bytes and a fader move is not rare. This is the general door, and
/// `apply` validates the replacement exactly as it validates an add.
#[must_use]
pub fn replace_track(track: Track) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::Track { id: track.id },
            Value::Track(Box::new(track)),
        )],
    )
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

    // ⛔ **Its children come out of the group with it.**
    //
    // ⚠ Deleting a group used to leave every track inside it carrying a
    // `parent_id` pointing at a track that no longer existed. Nothing crashed —
    // `Projection::apply` falls back to the master when a route fails, so the
    // audio stayed right — and **both views drew a hierarchy that was not in
    // the model**: `arrangement::depth_of` walks one step, finds nothing, and
    // reports depth 1, so the headers stayed indented under a group that had
    // been deleted, and the mixer reported the same phantom parent.
    //
    // ⚠ They are lifted to the removed track's own parent rather than to the
    // top, so deleting a middle group leaves the nesting a producer built
    // otherwise intact. Found by the Phase Gate 4 code review.
    let grandparent = project.track(id).and_then(|track| track.parent_id);
    for child in project.tracks() {
        if child.parent_id == Some(id) {
            edits.push(edit(
                Target::Track { id: child.id },
                Value::Track(Box::new(Track {
                    parent_id: grandparent,
                    ..child.clone()
                })),
            ));
        }
    }

    // ⛔ **The order goes with it, so undo puts the track BACK where it was.**
    //
    // ⛔ Removing a track drops it out of `track_order` and records no
    // position; the restore arm can only `push`, so it landed at the bottom.
    // A, B, C — delete B — Ctrl+Z gave A, C, B, in the arrangement *and* the
    // rack. Undo is the one thing a producer has to be able to trust
    // absolutely, and it was quietly rearranging their session. Found by the
    // Phase Gate review.
    //
    // ⛔ **FIRST, so the order it displaces is the one that still names the
    // track.** Written after the removal instead, the previous value it records
    // is the order the `Track` arm's own `retain` has *already* pruned — so the
    // inverse restores a list without the track in it and the restore then
    // appends. That is the same bottom-of-the-list answer, arrived at through
    // two more steps, and it is what the first version of this fix did.
    edits.insert(
        0,
        edit(
            Target::ProjectField {
                field: ProjectField::TrackOrder,
            },
            Value::TrackOrder(
                project
                    .tracks()
                    .iter()
                    .map(|track| track.id)
                    .filter(|other| *other != id)
                    .collect(),
            ),
        ),
    );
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

/// Sets how tall a track draws. ⚠ [`OpKind::EditTrack`] — a height drag is one
/// undo press because the gesture is one drag, not because heights coalesce.
#[must_use]
pub fn set_track_height(id: TrackId, height: u32) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::Height,
            },
            Value::Int(i64::from(height)),
        )],
    )
}

/// ⛔ **Folds a track into a group, or takes it out of one** — TASK-050.
///
/// ⚠ **A whole-track replace rather than a scalar field**, and that is a
/// decision rather than a shortcut. `parent_id` is an `Option<TrackId>` and
/// [`Value`] has no variant that can carry one; adding a reference variant
/// would widen the wire format Phase 9 reads, for a field that changes only
/// when somebody drags a track into a folder. `Target::Track` already replaces
/// a whole track including its chain, routing and sends, and undo is generic
/// over it.
///
/// ⚠ Returns `None` when the track is not in the project, or when the move
/// would make a track its own ancestor — a cycle is silence plus an unbounded
/// walk in the mixer's `audible`, and it is refused here rather than discovered
/// there.
#[must_use]
pub fn set_track_parent(
    project: &Project,
    id: TrackId,
    parent: Option<TrackId>,
) -> Option<Gesture> {
    let track = project.track(id)?;
    if let Some(parent_id) = parent {
        if parent_id == id || is_descendant(project, parent_id, id) {
            return None;
        }
        project.track(parent_id)?;
    }
    Some((
        OpKind::EditTrack,
        vec![edit(
            Target::Track { id },
            Value::Track(Box::new(Track {
                parent_id: parent,
                ..track.clone()
            })),
        )],
    ))
}

/// Whether `candidate` sits anywhere under `ancestor`.
///
/// ⚠ Bounded by the track count rather than by "until the parent is `None`". A
/// project file is untrusted input and can carry a cycle already; walking one
/// without a bound is a hang on open.
fn is_descendant(project: &Project, candidate: TrackId, ancestor: TrackId) -> bool {
    let mut at = Some(candidate);
    for _ in 0..project.track_count() {
        let Some(current) = at else {
            return false;
        };
        if current == ancestor {
            return true;
        }
        at = project.track(current).and_then(|track| track.parent_id);
    }
    false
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
        gain_points: Vec::new(),
        dc_offset: 0.0,
        content: ClipContent::Midi {
            source_id: source,
            transpose_semis: 0,
        },
    })
}

/// ⛔ **An audio clip with Ronin's defaults**, playing a source from its start.
#[must_use]
pub fn audio_clip(
    track_id: TrackId,
    source: AudioSourceId,
    start_tick: u64,
    length_ticks: u64,
    name: impl Into<String>,
) -> Clip {
    Clip {
        id: ClipId::new(),
        track_id,
        start_tick,
        length_ticks,
        content_offset_ticks: 0,
        // ⛔ Audio does not loop by default. A sample that repeated to fill the
        // clip the moment it landed would be a producer's vocal take stuttering
        // on the first drop.
        loop_enabled: false,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: name.into(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        content: ClipContent::Audio {
            source_id: source,
            source_start_frame: 0,
            stretch: StretchMode::Off,
            transpose_semis: 0,
            warp_markers: Vec::new(),
            reversed: false,
            normalized: false,
        },
    }
}

/// Places a set of samples already in the project on a track.
#[must_use]
pub fn place_audio(
    track_id: TrackId,
    source: AudioSourceId,
    start_tick: u64,
    length_ticks: u64,
    name: impl Into<String>,
) -> Gesture {
    add_clip(audio_clip(track_id, source, start_tick, length_ticks, name))
}

/// ⛔ **A dropped file, as one gesture** — TASK-049: the source arrives and the
/// clip that plays it lands on the track, in one operation and one undo press.
///
/// ⚠ **The order of the two edits is load-bearing.** A clip pointing at a
/// source that is not in the project is refused, and `Staged` is what lets the
/// second edit see the first — see `Project::apply`. Reversed, this operation
/// would not apply at all.
#[must_use]
pub fn import_audio(
    source: AudioSource,
    track_id: TrackId,
    start_tick: u64,
    length_ticks: u64,
    name: impl Into<String>,
) -> Gesture {
    let source_id = source.id;
    let clip = audio_clip(track_id, source_id, start_tick, length_ticks, name);
    (
        OpKind::AddClip,
        vec![
            edit(
                Target::AudioSource { id: source_id },
                Value::AudioSource(Box::new(source)),
            ),
            edit(Target::Clip { id: clip.id }, Value::Clip(Box::new(clip))),
        ],
    )
}

/// ⛔ **Moves clips between tracks, and along the timeline, in one gesture.**
///
/// ⚠ A whole-clip replace rather than a `ClipField`, because the track a clip
/// sits on is not one of the scalar fields that get dragged as numbers — see
/// `op::ClipField` for why that list is deliberately short.
///
/// ⚠ Clips that are not in the project are skipped rather than refused: a
/// selection can outlive one of its members when a peer removes it mid-drag,
/// and dropping seven clips because the eighth went away is worse.
#[must_use]
pub fn move_clips_to(project: &Project, moves: &[(ClipId, TrackId, u64)]) -> Gesture {
    (
        OpKind::MoveClips,
        moves
            .iter()
            .filter_map(|(id, track, start)| {
                let clip = project.clip(*id)?;
                Some(edit(
                    Target::Clip { id: *id },
                    Value::Clip(Box::new(Clip {
                        track_id: *track,
                        start_tick: *start,
                        ..clip.clone()
                    })),
                ))
            })
            .collect(),
    )
}

/// ⛔ **The part of a clip BEFORE a tick.**
///
/// ⛔ **The fade out belonged to the edge that is being cut away.** Carrying it
/// onto the half that no longer ends there puts a fade in the middle of a
/// continuous take — which is what a split sounds like when this is wrong.
fn head_of(clip: &Clip, at_tick: u64) -> Clip {
    Clip {
        length_ticks: at_tick.saturating_sub(clip.start_tick),
        fade_out: Fade::default(),
        ..clip.clone()
    }
}

/// ⛔ **The part of a clip AFTER a tick**, under a given id.
///
/// ⛔ **The material moves with the edge.** `content_offset_ticks` advances by
/// exactly as much as the start did, or the tail replays the clip's opening —
/// the single thing that makes a split a split rather than two truncations.
///
/// ⚠ `id` is the caller's: `split_clip` mints a new one for the right half,
/// and `clear_span` reuses the original when the head is being thrown away.
fn tail_of(clip: &Clip, at_tick: u64, id: ClipId) -> Clip {
    let moved = at_tick.saturating_sub(clip.start_tick);
    Clip {
        id,
        start_tick: at_tick,
        length_ticks: clip.end_tick().saturating_sub(at_tick),
        content_offset_ticks: clip.content_offset_ticks.saturating_add(moved),
        // ⚠ And the fade in belonged to the other edge.
        fade_in: Fade::default(),
        ..clip.clone()
    }
}

/// ⛔ **Empties a span on one track**, as edits.
///
/// Whatever occupies `[from, to)` is trimmed, split, or removed if the span
/// swallows it whole. ⛔ **Nothing is destroyed**: every sample stays in its
/// source file, the surviving pieces keep their content offsets, and the caller
/// commits this as part of ONE operation so a single Undo puts it all back.
///
/// ⚠ Written as its own builder because more than one feature wants it:
/// recording over a take is the first, and comping (TASK-059), loop-record and
/// dropping a file onto occupied bars all clear a span the same way.
///
/// ⚠ **Whole-clip replaces, so the order of the edits cannot matter** — see
/// `trim_clip`, which has to think about it.
#[must_use]
pub fn clear_span(project: &Project, track_id: TrackId, from: u64, to: u64) -> Vec<Edit> {
    let mut edits = Vec::new();
    // ⚠ `clips_between` is half-open and already excludes a clip that merely
    // TOUCHES `from` — see its own note. Back-to-back takes are the ordinary
    // case, so that matters more than it looks.
    for clip in project.clips_between(track_id, from, to) {
        let keeps_head = clip.start_tick < from;
        let keeps_tail = clip.end_tick() > to;

        if !keeps_head && !keeps_tail {
            edits.push(edit(Target::Clip { id: clip.id }, Value::Absent));
            continue;
        }
        if keeps_tail {
            // ⚠ A new id only when the head survives too, because then this is
            // a split and there are two clips where there was one.
            let id = if keeps_head { ClipId::new() } else { clip.id };
            let tail = tail_of(clip, to, id);
            edits.push(edit(Target::Clip { id }, Value::Clip(Box::new(tail))));
        }
        if keeps_head {
            let head = head_of(clip, from);
            edits.push(edit(
                Target::Clip { id: clip.id },
                Value::Clip(Box::new(head)),
            ));
        }
    }
    edits
}

/// ⛔ **Every non-destructive audio edit, as one whole-clip replace** — TASK-055A.
///
/// ⛔ **NON-DESTRUCTIVE, and that is the rule the whole audio editor is built
/// on.** Reverse, normalise and the gain envelope are all fields on the
/// PLACEMENT — never a rewrite of the file on disk. A producer's sample library
/// is not ours to edit, and every one of these has to be one press of undo
/// rather than a lost original.
///
/// ⚠ A whole-clip replace, so the order of the edits cannot matter — see
/// `trim_clip`, which has to think about it.
#[must_use]
pub fn edit_audio_clip(project: &Project, id: ClipId, change: AudioClipEdit) -> Option<Gesture> {
    let clip = project.clip(id)?;
    let mut fresh = clip.clone();

    match change {
        AudioClipEdit::Reversed(on) => {
            let ClipContent::Audio {
                ref mut reversed, ..
            } = fresh.content
            else {
                return None;
            };
            *reversed = on;
        }
        AudioClipEdit::Normalized(on) => {
            let ClipContent::Audio {
                ref mut normalized, ..
            } = fresh.content
            else {
                return None;
            };
            *normalized = on;
        }
        AudioClipEdit::SourceStartFrame(frame) => {
            let ClipContent::Audio {
                ref mut source_start_frame,
                ..
            } = fresh.content
            else {
                return None;
            };
            *source_start_frame = frame;
        }
        AudioClipEdit::DcOffset(offset) => {
            // ⚠ Only an audio clip has samples with a mean. Refused rather
            // than ignored, so the seam can say which editor the producer wanted.
            if !matches!(fresh.content, ClipContent::Audio { .. }) {
                return None;
            }
            fresh.dc_offset = offset;
        }
        AudioClipEdit::GainPoints(points) => {
            // ⚠ Sorted here rather than by a caller remembering to: a drawing
            // gesture produces them in whatever order the pointer moved, and an
            // unsorted envelope is one the renderer walks wrongly.
            let mut points = points;
            points.sort_by_key(|point| point.tick);
            fresh.gain_points = points;
        }
    }

    Some((
        OpKind::EditClip,
        vec![edit(Target::Clip { id }, Value::Clip(Box::new(fresh)))],
    ))
}

/// What [`edit_audio_clip`] can change.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioClipEdit {
    /// Play it backwards.
    Reversed(bool),
    /// Bring it to a peak of 0 dBFS on playback.
    Normalized(bool),
    /// Move where in the source the clip begins, in frames.
    SourceStartFrame(u64),
    /// Replace the gain envelope. ⚠ Empty is unity everywhere.
    GainPoints(Vec<GainPoint>),
    /// ⛔ Subtract this constant on playback. ⚠ Zero is no removal.
    DcOffset(f32),
}

/// ⛔ **A take lands, and what it covers gets out of the way** — one gesture.
///
/// Owner's requirement, 2026-08-27: *"when you start a new recording it should
/// overwrite the old recording in real-time"*. Before this, a second take over
/// the same bars committed a clip **on top of** the first and both played: a
/// producer who punched in heard their old vocal underneath the new one, which
/// is the one thing a punch-in must never do.
///
/// ⛔ **Nothing is destroyed.** The displaced clips are trimmed and split, not
/// erased — every sample stays in its source file and in the project, and one
/// press of Undo puts the old clip back exactly as it was, because the whole
/// thing is a single [`Operation`](crate::op::Operation). ⚠ A clip the take
/// covers **completely** has no edge left to keep and is removed; its source and
/// its file are untouched, so a take lane can bring it back — that is TASK-059,
/// and this is the half of it that stops the doubling today.
///
/// ⚠ **Whole-clip replaces, so the order of the edits cannot matter.** A
/// field-by-field version would have to worry about what `Staged::check` sees
/// half-way through — see `trim_clip`, which does.
#[must_use]
pub fn record_over(
    project: &Project,
    source: AudioSource,
    track_id: TrackId,
    start_tick: u64,
    length_ticks: u64,
    name: impl Into<String>,
) -> Gesture {
    let mut edits = clear_span(
        project,
        track_id,
        start_tick,
        start_tick.saturating_add(length_ticks),
    );
    // ⚠ **`import_audio`, not a copy of it.** Its two edits go source before
    // clip and that order is load-bearing — a rule that belongs in one place,
    // stated once, in the builder that owns it.
    let (_, mut landing) = import_audio(source, track_id, start_tick, length_ticks, name);
    edits.append(&mut landing);
    (OpKind::AddClip, edits)
}

/// ⛔ **Cuts a clip in two at a tick** — the blade, TASK-048.
///
/// One operation: the left half is the original clip trimmed, the right half is
/// a new clip whose content offset has moved by exactly as much as its start
/// did. ⚠ That second half is what makes a split a split rather than two
/// truncations — without it the right-hand piece replays the material from the
/// beginning.
///
/// ⚠ Returns `None` when the tick is not strictly inside the clip. A cut on an
/// edge is not an error, it is a gesture that does nothing.
#[must_use]
pub fn split_clip(project: &Project, id: ClipId, at_tick: u64) -> Option<Gesture> {
    let clip = project.clip(id)?;
    if at_tick <= clip.start_tick || at_tick >= clip.end_tick() {
        return None;
    }
    // ⚠ **The two halves come from `head_of`/`tail_of`**, which `clear_span`
    // also uses. The content-offset rule and the fade ownership are the pair
    // most easily got wrong, so they live in exactly one place.
    let left = head_of(clip, at_tick);
    let right = tail_of(clip, at_tick, ClipId::new());
    Some((
        OpKind::TrimClip,
        vec![
            edit(Target::Clip { id }, Value::Clip(Box::new(left))),
            edit(Target::Clip { id: right.id }, Value::Clip(Box::new(right))),
        ],
    ))
}

/// ⛔ **Copies clips**, as `Ctrl`/`Cmd`-drag does — one operation for the whole
/// selection.
#[must_use]
pub fn duplicate_clips(project: &Project, copies: &[(ClipId, TrackId, u64)]) -> Gesture {
    (
        OpKind::AddClip,
        copies
            .iter()
            .filter_map(|(id, track, start)| {
                let clip = project.clip(*id)?;
                let copy = Clip {
                    id: ClipId::new(),
                    track_id: *track,
                    start_tick: *start,
                    ..clip.clone()
                };
                Some(edit(
                    Target::Clip { id: copy.id },
                    Value::Clip(Box::new(copy)),
                ))
            })
            .collect(),
    )
}

/// Sets a clip's gain. ⚠ [`OpKind::Mix`], so a drag is one undo press.
#[must_use]
pub fn set_clip_gain(id: ClipId, gain_db: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::ClipField {
                id,
                field: ClipField::GainDb,
            },
            Value::Real(f64::from(gain_db)),
        )],
    )
}

/// Mutes or unmutes a clip.
#[must_use]
pub fn set_clip_muted(id: ClipId, muted: bool) -> Gesture {
    (
        OpKind::EditClip,
        vec![edit(
            Target::ClipField {
                id,
                field: ClipField::Muted,
            },
            Value::Bool(muted),
        )],
    )
}

/// Turns a clip's content repeat on or off.
#[must_use]
pub fn set_clip_loop(id: ClipId, looping: bool) -> Gesture {
    (
        OpKind::EditClip,
        vec![edit(
            Target::ClipField {
                id,
                field: ClipField::LoopEnabled,
            },
            Value::Bool(looping),
        )],
    )
}

/// Recolours a clip, or gives it back its track's colour with `None`.
///
/// ⚠ A whole-clip replace: the colour is an `Option<u32>` and [`Value`] has no
/// variant for "a number, or nothing". See [`set_track_parent`] for the same
/// argument one level up.
#[must_use]
pub fn set_clip_color(project: &Project, id: ClipId, color: Option<u32>) -> Option<Gesture> {
    let clip = project.clip(id)?;
    Some((
        OpKind::EditClip,
        vec![edit(
            Target::Clip { id },
            Value::Clip(Box::new(Clip {
                color,
                ..clip.clone()
            })),
        )],
    ))
}

/// ⛔ **Drags a fade from a clip's top corner** — TASK-048.
///
/// ⚠ Both fades in one gesture, because a crossfade moves two edges at once and
/// undoing it has to put both back.
#[must_use]
pub fn set_clip_fades(
    project: &Project,
    id: ClipId,
    fade_in: Fade,
    fade_out: Fade,
) -> Option<Gesture> {
    let clip = project.clip(id)?;
    Some((
        OpKind::EditClip,
        vec![edit(
            Target::Clip { id },
            Value::Clip(Box::new(Clip {
                fade_in,
                fade_out,
                ..clip.clone()
            })),
        )],
    ))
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
/// ⛔ **Moves a clip's edges, in one gesture.**
///
/// ⛔ **The edit that SHRINKS the clip goes first, and that is not tidiness.**
/// `check` validates every edit against the clip the ones before it built, so an
/// operation whose intermediate state is illegal is refused even when the state
/// it lands on is fine. Trimming the left edge of a clip that ends on the
/// two-hour ceiling moves the start with the old length still staged — a
/// prospective end past the ceiling — and a producer could not shorten the one
/// clip that most needed it. Emitting the shorter length first makes every
/// intermediate no longer than the longer of the two ends.
///
/// ⚠ **It reads the clip's current start itself**, like `split_clip`,
/// `move_clips_to`, `duplicate_clips` and `record_over` do — a builder that
/// cannot see what it is editing cannot order its own edits, and making the
/// caller fetch it leaks that reasoning out of the one place it belongs. ⚠ A
/// clip that is not in the project keeps the old order; the edit will be refused
/// by `check` anyway, which is where a missing clip should be reported.
///
/// ⚠ **The deeper fix is in `apply`, and is deliberately not taken here.**
/// `Project::apply` runs `check` then `absorb` per edit, so it demands every
/// INTERMEDIATE state be legal when the invariant the model needs is that the
/// state after the whole gesture is. Two builders now carry hand-reasoned edit
/// order — this one and `remove_track`. Recorded in HANDOFF.
#[must_use]
pub fn trim_clip(
    project: &Project,
    id: ClipId,
    start_tick: u64,
    length_ticks: u64,
    content_offset: u64,
) -> Gesture {
    let from_start_tick = project
        .clip(id)
        .map_or(start_tick, |found| found.start_tick);
    let start = edit(
        Target::ClipField {
            id,
            field: ClipField::StartTick,
        },
        Value::Ticks(start_tick),
    );
    let length = edit(
        Target::ClipField {
            id,
            field: ClipField::LengthTicks,
        },
        Value::Ticks(length_ticks),
    );
    let offset = edit(
        Target::ClipField {
            id,
            field: ClipField::ContentOffsetTicks,
        },
        Value::Ticks(content_offset),
    );

    // ⚠ Moving the start to the RIGHT shortens the clip from the left, so the
    // new length is the smaller of the two and belongs first. Moving it left
    // lengthens, and the start belongs first.
    let edits = if start_tick > from_start_tick {
        vec![length, start, offset]
    } else {
        vec![start, length, offset]
    };
    (OpKind::TrimClip, edits)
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

/// ⛔ **Writes one controller lane of a pattern** — TASK-055, FR-021.
///
/// ⛔ **A whole lane, one target.** The conflict grain is the CONTROLLER: two
/// producers shaping the modwheel and the expression of the same phrase must
/// not contend, and a target per point would make a swept curve hundreds of
/// targets — one of which a peer could win in the middle of somebody else's
/// line. See `Target::CcLane`.
///
/// ⚠ The points are sorted here rather than by a caller remembering to. The
/// model refuses an unsorted lane, and a drawing gesture produces them in
/// whatever order the pointer moved.
#[must_use]
pub fn set_cc_lane(source: MidiSourceId, controller: u8, points: Vec<CcPoint>) -> Gesture {
    let mut points = points;
    points.sort_by_key(|point| point.tick);
    (
        OpKind::EditNotes,
        vec![edit(
            Target::CcLane { source, controller },
            Value::CcLane(Box::new(CcLane { controller, points })),
        )],
    )
}

/// ⛔ **Takes a controller lane out of a pattern.**
///
/// ⚠ Removing one that is not there changes nothing rather than failing —
/// two peers deleting the same curve must not make one of them fail.
#[must_use]
pub fn remove_cc_lane(source: MidiSourceId, controller: u8) -> Gesture {
    (
        OpKind::EditNotes,
        vec![edit(Target::CcLane { source, controller }, Value::Absent)],
    )
}

/// ⛔ **Writes a set of notes back into a pattern, whole** — TASK-056.
///
/// ⛔ **ONE operation, however many notes it touched.** A transform over forty
/// notes is one press of undo. That is not a convention the caller has to
/// remember: it is what "one gesture" means here, and the whole reason the
/// transforms in [`crate::transform`] are pure functions that hand back notes.
///
/// ⚠ **The ids do not change**, so a note that was selected before a transform
/// is still selected after it. A transform that rewrote identities would
/// silently clear the selection and make the second of two transforms apply to
/// nothing.
#[must_use]
pub fn write_notes(source: MidiSourceId, notes: Vec<Note>) -> Gesture {
    (
        OpKind::EditNotes,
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
