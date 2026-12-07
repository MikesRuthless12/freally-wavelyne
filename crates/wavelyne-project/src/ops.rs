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

use crate::automation::{AutomationLane, AutomationMode, AutomationPoint, AutomationTarget};
use crate::clip::{
    Clip, ClipContent, Fade, FadeCurve, GainPoint, PitchMove, StretchMode, WarpMarker,
    MAX_PITCH_CENTS, MAX_PITCH_MOVES, MAX_PITCH_SEMITONES,
};
use crate::id::{AudioSourceId, AuthorId, ClipId, MidiSourceId, NoteId, TrackId};
use crate::op::{
    ClipField, Edit, MidiSourceField, NoteField, OpKind, ProjectField, Target, TrackField, Value,
};
use crate::project::PPQ;
use crate::project::{Marker, Project, ProjectSettings, TempoMark, TimeSigMark};
use crate::source::{AudioSource, CcLane, CcPoint, MidiSource, Note};
use crate::timeline::{signature_at, ticks_per_bar};
use crate::track::{DeviceChain, DrumLane, Track, TrackKind};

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
///
/// ⛔ **Sorted, one mark per tick, the LATER of two kept** — IPA5, RC review of
/// 2026-09-24. ▶ The model now refuses a map out of tick order (the transport
/// and `tempo_at` walk it in order, and answered the wrong tempo after the first
/// inversion), so the builder a page calls tidies what the page sent rather than
/// having a producer's edit refused for the order they clicked in.
#[must_use]
pub fn set_tempo_map(mut map: Vec<TempoMark>) -> Gesture {
    let _ = crate::project::sort_marks(&mut map, |mark| mark.tick);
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
///
/// ⛔ Tidied as [`set_tempo_map`] is — IPA5's twin.
#[must_use]
pub fn set_time_sig_map(mut map: Vec<TimeSigMark>) -> Gesture {
    let _ = crate::project::sort_marks(&mut map, |mark| mark.tick);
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

/// ⛔ **Replaces the clip groups** — TASK-437S. ⚠ One operation, so grouping and ungrouping
/// are one undo each.
#[must_use]
pub fn set_clip_groups(groups: Vec<crate::project::ClipGroup>) -> Gesture {
    (
        OpKind::EditClip,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::ClipGroups,
            },
            Value::ClipGroups(groups),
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

/// ⛔⛔ **RE-ROLL THE PROJECT'S SEED — one operation, one undo press.**
///
/// ▶ **This is what makes a re-roll addressable.** `build-audio-midi-prompts.md`
/// § 2.2: *"a re-roll is a seed change, which is one undoable Operation rather
/// than a render you cannot get back."* Every seeded device — `Wavelyne Arpeggiator`,
/// `Wavelyne Velocity`, `Wavelyne Randomizer`, `Wavelyne Humanizer`, `Wavelyne Phrase Mutate`, `Wavelyne Fill Builder` — draws from
/// `rng::stream(context.seed, …)`, so moving this number moves all of them
/// together and `Ctrl+Z` puts the take back exactly.
///
/// ⛔ **Below 2⁵³, and that is not arbitrary.** The seed crosses the Tauri seam
/// as a JavaScript `number`, which is an `f64`: a value above 2⁵³ would come
/// back from the interface changed, and a project saved from the panel would
/// render differently from the one that was open. ⚠ 2⁵³ is still nine thousand
/// million million seeds, which is not a limit anybody reaches.
///
/// ⚠ **The caller supplies the number.** This crate holds no clock and no
/// generator — a model that drew its own randomness would make `apply` produce
/// a different project each time it ran, which is the whole thing the operation
/// log exists to prevent.
#[must_use]
pub fn reroll_seed(settings: &ProjectSettings, seed: u64) -> Gesture {
    /// The most a JavaScript `number` holds exactly.
    const SAFE: u64 = (1_u64 << 53) - 1;
    let mut next = settings.clone();
    next.seed = seed & SAFE;
    set_settings(next)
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

/// ⛔ **Turns the master's Granular** — TASK-423. ⚠ Coalescing, like the
/// fader: a drag is one undo press.
#[must_use]
pub fn set_master_granular(amount: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::MasterGranular,
            },
            Value::Real(f64::from(amount)),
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

/// ⛔⛔ **Moves the Audio ↔ MIDI balance** — TASK-393B: −1 only the audio
/// tracks, 0 both at full, +1 only the MIDI tracks.
///
/// ⚠ [`OpKind::Mix`] on a continuous target, so a slider drag is one undo
/// press, the way the master fader's is. ⚠ Clamped to its travel here, so a
/// page that overshoots lands on the end; a value that is not a number is not
/// clamped into one — `apply` refuses it.
#[must_use]
pub fn set_audio_midi_balance(balance: f32) -> Gesture {
    let balance = if balance.is_finite() {
        balance.clamp(-1.0, 1.0)
    } else {
        balance
    };
    (
        OpKind::Mix,
        vec![edit(
            Target::ProjectField {
                field: ProjectField::AudioMidiBalance,
            },
            Value::Real(f64::from(balance)),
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
    (OpKind::RemoveTrack, with_patterns_unlinked(project, edits))
}

/// ⛔⛔ **THE PATTERN ROWS A REMOVAL WOULD LEAVE NAMING NOTHING** — CRPA6, RC
/// review of 2026-09-24.
///
/// ▶ A pattern row names a track and, optionally, a clip. [`remove_track`] and
/// the clip removals took the track or the clip away and left every row naming
/// it standing. ⚠ Nothing broke at once: the next rack gesture on that pattern
/// wrote it whole, `check` re-validated every row, the dangling one answered
/// *"no such track"*, and the pattern was frozen for the rest of the project's
/// life.
///
/// ⛔ So every builder that removes a track or a clip gets these edits IN THE
/// SAME OPERATION: a row naming a removed track goes; a row playing a removed
/// clip keeps its track and plays nothing. One press of undo puts them back.
///
/// ⚠ **They go FIRST**, so the inverse — which runs backwards — restores the
/// track and its clips before the rows that name them.
///
/// ⚠ **Tidiness, not correctness** — S1, review of 2026-09-25. A row naming a
/// track or a clip that is gone is a legal, inert state (a peer's rack edit
/// crossing this removal makes one), so these edits are ordinary whole-pattern
/// writes that `Sync::admit` resolves edit by edit like any other: in a race,
/// the newer of this cleanup and a peer's rack edit stands on every machine.
fn with_patterns_unlinked(project: &Project, edits: Vec<Edit>) -> Vec<Edit> {
    let mut tracks = std::collections::BTreeSet::new();
    let mut clips = std::collections::BTreeSet::new();
    for edit in &edits {
        match (&edit.target, &edit.after) {
            (Target::Track { id }, Value::Absent) => {
                tracks.insert(*id);
            }
            (Target::Clip { id }, Value::Absent) => {
                clips.insert(*id);
            }
            _ => {}
        }
    }
    if tracks.is_empty() && clips.is_empty() {
        return edits;
    }
    let mut unlinked: Vec<Edit> = project
        .patterns()
        .iter()
        .filter_map(|pattern| {
            let mut next = pattern.clone();
            next.rows.retain(|row| !tracks.contains(&row.track));
            for row in &mut next.rows {
                if row.clip.is_some_and(|clip| clips.contains(&clip)) {
                    row.clip = None;
                }
            }
            (next != *pattern).then(|| {
                edit(
                    Target::Pattern { id: pattern.id },
                    Value::Pattern(Box::new(next)),
                )
            })
        })
        .collect();
    unlinked.extend(edits);
    unlinked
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

/// ⛔⛔ **Turns one of the strip's seven knobs** — Low, Mid, High, Room, Echo,
/// Heat or Pitch Mod. See [`crate::track::StripFx`].
///
/// ⚠ [`OpKind::Mix`] and one [`TrackField`] per knob, exactly as
/// [`set_track_pan`] — so a drag coalesces into one undo press, two different
/// knobs stay two, and in a room the knob is the grain of last-writer-wins.
/// The range is `apply`'s to refuse, as it is for the pan.
#[must_use]
pub fn set_track_fx(id: TrackId, knob: crate::track::StripFxField, value: f32) -> Gesture {
    (
        OpKind::Mix,
        vec![edit(
            Target::TrackField {
                id,
                field: knob.track_field(),
            },
            Value::Real(f64::from(value)),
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

/// ⛔⛔ **Locks a track, or unlocks it** — TASK-393A. See
/// [`crate::track::Track::locked`].
///
/// ⚠ [`OpKind::EditTrack`], not `Mix`: a lock is a decision about what may be
/// edited, one press of undo each, and the Undo menu says *Edit track*.
#[must_use]
pub fn set_track_locked(id: TrackId, locked: bool) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::Locked,
            },
            Value::Bool(locked),
        )],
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

/// ⛔ **A pattern's swing** — TASK-380A, 0 (straight) to
/// [`crate::source::MAX_SWING`].
///
/// ⚠ **The field only.** The drum grid's swing also moves the off-beat hits,
/// and that gesture — this edit and the notes' moves, one undo step — is
/// assembled where the rule lives (`wavelyne_app::editor`); this is the half
/// every pattern edit shares.
#[must_use]
pub fn set_pattern_swing(id: MidiSourceId, swing: u8) -> Gesture {
    (
        OpKind::EditSource,
        vec![edit(
            Target::MidiSourceField {
                id,
                field: MidiSourceField::Swing,
            },
            Value::Int(i64::from(swing)),
        )],
    )
}

// ── Clips ───────────────────────────────────────────────────────────────────

/// ⛔⛔ **A RECORDED TAKE OF NOTES, AS ONE OPERATION** — TASK-089.
///
/// ▶ **The pattern AND the clip that places it, in one gesture.** A `Gesture` is
/// `(OpKind, Vec<Edit>)`, so this is one undo step and one line in the ledger —
/// which is the rule the roadmap has carried for this task since it was written.
///
/// ⚠ **Two gestures would be a real defect, not a style choice.** Undo would
/// remove the clip and leave the pattern behind, so a second undo would be
/// needed to finish the job and a producer would see their take half-vanish.
///
/// ⛔ **The source comes FIRST.** Edits apply in order and the clip names the
/// source; the other way round is a clip pointing at a pattern that does not
/// exist yet.
#[must_use]
pub fn capture_take(source: MidiSource, clip: Clip) -> Gesture {
    (
        OpKind::AddClip,
        vec![
            edit(
                Target::MidiSource { id: source.id },
                Value::MidiSource(Box::new(source)),
            ),
            edit(Target::Clip { id: clip.id }, Value::Clip(Box::new(clip))),
        ],
    )
}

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
    add_clip(pattern_clip(
        track_id,
        source,
        start_tick,
        length_ticks,
        name,
    ))
}

/// ⛔ **The clip [`place_pattern`] places**, before it is an operation —
/// TASK-387C.
///
/// ▶ Pattern mode plays the open pattern exactly as *Place pattern* would put
/// it at bar 1, without placing it (`wavelyne_app::patternplay`), so it needs
/// the very clip this places — one builder, or the two could disagree about
/// whether a placement loops.
#[must_use]
pub fn pattern_clip(
    track_id: TrackId,
    source: MidiSourceId,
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
        loop_enabled: true,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: name.into(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        take_lane: 0,
        lyric_snapshot: None,
        content: ClipContent::Midi {
            source_id: source,
            transpose_semis: 0,
        },
    }
}

/// ⛔ **A blank audio clip — the span a take is going to be recorded into.**
///
/// ▶ **Owner instruction, 2026-08-29:** *"draw in a blank audio clip that i can
/// use to fill with a recording in a loop so that you don't go over that loop
/// point or the end of the audio clip when recording."* The producer draws the
/// span first; [`crate::clip::ClipContent::Blank`] holds it until a take lands,
/// and `wavelyne_audio::record::Punch` is set from it so the recorder physically
/// cannot write past either end.
///
/// ⚠ **It does not loop**, for the same reason an audio clip does not: a blank
/// span that repeated to fill itself would be a punch range that moved.
#[must_use]
pub fn blank_clip(
    track_id: TrackId,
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
        loop_enabled: false,
        fade_in: Fade::default(),
        fade_out: Fade::default(),
        gain_db: 0.0,
        color: None,
        name: name.into(),
        muted: false,
        gain_points: Vec::new(),
        dc_offset: 0.0,
        take_lane: 0,
        lyric_snapshot: None,
        content: ClipContent::Blank,
    }
}

/// ⛔ **An audio clip with Wavelyne's defaults**, playing a source from its start.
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
        take_lane: 0,
        lyric_snapshot: None,
        content: ClipContent::Audio {
            source_id: source,
            source_start_frame: 0,
            stretch: StretchMode::Off,
            transpose_semis: 0,
            warp_markers: Vec::new(),
            reversed: false,
            normalized: false,
            pitch_moves: Vec::new(),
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
/// ⛔⛔ **AND IT IS THE ONLY FIELD THIS TOUCHES, INCLUDING FOR AUDIO.** An
/// audio clip also carries `source_start_frame`, in the file's own frames, and
/// this deliberately leaves it alone: converting ticks to frames here would need
/// the tempo map *and* the source's sample rate at the moment the edit is built,
/// and would leave two fields to keep in step for ever.
///
/// ⚠ `wavelyne_app::clipwindow::source_start_of` is what adds the two up, and
/// it is the ONE place that does. ▶ Until 2026-09-17 nothing did: the engine
/// read `source_start_frame` alone, so the sentence above was a description of
/// what was supposed to happen rather than of what did. See
/// `a_split_take_plays_its_own_half.rs`.
///
/// ⚠ `id` is the caller's: `split_clip` mints a new one for the right half,
/// and `clear_span` reuses the original when the head is being thrown away.
fn tail_of(clip: &Clip, at_tick: u64, id: ClipId) -> Clip {
    let moved = at_tick.saturating_sub(clip.start_tick);
    let offset = clip.content_offset_ticks.saturating_add(moved);
    Clip {
        id,
        start_tick: at_tick,
        length_ticks: clip.end_tick().saturating_sub(at_tick),
        content_offset_ticks: offset,
        // ⚠ And the fade in belonged to the other edge.
        fade_in: Fade::default(),
        // ⛔⛔ **AND THE ENVELOPE STAYS ON THE MATERIAL** — CRPA13, RC review
        // of 2026-09-24. ▶ Its ticks are from the clip's start, and this half
        // starts `moved` ticks into what the whole clip played: carried as they
        // were, a duck drawn under one word landed `moved` ticks later, on
        // another. See `clip::rebased_envelope`.
        gain_points: crate::clip::rebased_envelope(
            &clip.gain_points,
            clip.content_offset_ticks,
            offset,
        ),
        ..clip.clone()
    }
}

/// ⛔ **The part of a clip inside `[from, to)`**, under a new id — or `None`
/// when nothing of it is inside.
///
/// ⚠ `tail_of` for a cut start and `head_of` for a cut end, so the
/// content-offset rule, the envelope and the fade ownership stay in the one
/// place they live (`wavelyne_app::launch` lays the launcher's copies and
/// carves a recorded take with it).
#[must_use]
pub fn window_of(clip: &Clip, from: u64, to: u64) -> Option<Clip> {
    let start = clip.start_tick.max(from);
    let end = clip.end_tick().min(to);
    if end <= start {
        return None;
    }
    let cut = if start > clip.start_tick {
        tail_of(clip, start, ClipId::new())
    } else {
        Clip {
            id: ClipId::new(),
            ..clip.clone()
        }
    };
    Some(if end < clip.end_tick() {
        head_of(&cut, end)
    } else {
        cut
    })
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
        AudioClipEdit::Stretch(mode) => {
            let ClipContent::Audio {
                ref mut stretch, ..
            } = fresh.content
            else {
                return None;
            };
            *stretch = mode;
        }
        AudioClipEdit::WarpMarkers(markers) => {
            let ClipContent::Audio {
                ref mut warp_markers,
                ..
            } = fresh.content
            else {
                return None;
            };
            // ⚠ Sorted by source position, and deduplicated on it. The mapping
            // below reads consecutive pairs, so two marks on one frame would be
            // a zero-wide span and a division by zero in the rate.
            let mut markers = markers;
            markers.sort_by_key(|mark| mark.source_frame);
            markers.dedup_by_key(|mark| mark.source_frame);
            *warp_markers = markers;
        }
        AudioClipEdit::WarpBars(bars) => {
            let ClipContent::Audio {
                source_id,
                source_start_frame,
                ref mut warp_markers,
                ..
            } = fresh.content
            else {
                return None;
            };
            // ⛔ **Zero clears the warp**, which is how a producer says "I was
            // wrong about the length" without deleting the clip.
            if bars == 0 {
                warp_markers.clear();
            } else {
                let source = project.audio_source(source_id)?;
                // ⚠ The material the CLIP plays, not the whole file: a clip
                // trimmed from the left warps the part it uses.
                let frames = source.frames.saturating_sub(source_start_frame);
                if frames == 0 {
                    return None;
                }
                // ⛔⛔ **THE GRID SIDE IS COMPUTED HERE, WHERE THE MAPS ARE.**
                // ▶ `AudioEditorView::clip_frames` already records the rule:
                // a panel that worked a tick out from the tempo would be a
                // second answer to "where in the file is this tick". The same
                // applies to bars, which need the time-signature map as well.
                let signature = signature_at(clip.start_tick, project.time_sig_map());
                let per_bar = ticks_per_bar(signature, PPQ);
                let span = per_bar.saturating_mul(u64::from(bars));
                *warp_markers = vec![
                    WarpMarker {
                        source_frame: source_start_frame,
                        tick: clip.start_tick,
                    },
                    WarpMarker {
                        source_frame: source_start_frame.saturating_add(frames),
                        tick: clip.start_tick.saturating_add(span),
                    },
                ];
            }
        }
        AudioClipEdit::GainPoints(points) => {
            // ⚠ Sorted here rather than by a caller remembering to: a drawing
            // gesture produces them in whatever order the pointer moved, and an
            // unsorted envelope is one the renderer walks wrongly.
            let mut points = points;
            points.sort_by_key(|point| point.tick);
            fresh.gain_points = points;
        }
        AudioClipEdit::PitchMoves(moves) => {
            let ClipContent::Audio {
                ref mut pitch_moves,
                ..
            } = fresh.content
            else {
                return None;
            };
            // ⚠ **NOT sorted, unlike the envelope**: the order IS the meaning —
            // where two overlap, the later wins. ⚠ Held to the knobs' travel and
            // an empty span dropped, so the builder never hands the model a move
            // it would refuse; past `MAX_PITCH_MOVES` the oldest go first.
            let mut moves: Vec<PitchMove> = moves
                .into_iter()
                .filter(|step| step.start_frame < step.end_frame)
                .map(|step| PitchMove {
                    semitones: step
                        .semitones
                        .clamp(-MAX_PITCH_SEMITONES, MAX_PITCH_SEMITONES),
                    cents: step.cents.clamp(-MAX_PITCH_CENTS, MAX_PITCH_CENTS),
                    ..step
                })
                .collect();
            let over = moves.len().saturating_sub(MAX_PITCH_MOVES);
            moves.drain(..over);
            *pitch_moves = moves;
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
    /// ⛔⛔ **The clip's pitch moves, replaced whole** — TASK-412. ⚠ Empty takes
    /// every move away. See [`PitchMove`]: in the source's frames, laid in order.
    PitchMoves(Vec<PitchMove>),
    /// ⛔⛔ **How this clip is fitted to the tempo map** -- see [`StretchMode`].
    ///
    /// ⚠ `Repitch` needs at least two warp markers to define a ratio; with
    /// fewer it plays at its own rate, which is what `Off` does. The engine
    /// decides that, not this: an op that silently refused would leave the
    /// control lit and the sound unchanged.
    Stretch(StretchMode),
    /// ⛔⛔ **The marks tying the samples to the grid.**
    ///
    /// ▶ Two of them define a linear mapping -- which frame of the source
    /// lands on which tick -- and that is what makes "follow the tempo" a
    /// number rather than a wish. ⚠ Replaced whole, like `GainPoints`, so a
    /// gesture that moved several cannot land half-applied.
    WarpMarkers(Vec<WarpMarker>),
    /// ⛔⛔ **SAY HOW MANY BARS THE MATERIAL IS, AND LET RUST WORK OUT THE MARKS.**
    ///
    /// ▶ This is what "follow the tempo" needs to be a number: the source's
    /// own length tied to a span of grid. Two marks come out of it, and the
    /// engine's ratio is one divided by the other.
    ///
    /// ⚠ **Zero clears the warp.** A producer who guessed the length wrongly
    /// needs a way back to no mapping that is not deleting the clip.
    WarpBars(u32),
}

/// ⛔ **A take lands and what it covers is CLEARED** — the destructive landing.
///
/// ⛔ **SUPERSEDED BY [`record_take`], and kept for one reason.** Recording no
/// longer calls this: a take goes on its own lane and the comp chooses it, so
/// the earlier take survives whole rather than being trimmed and split. This is
/// still the right builder for *"put this here and make room"* — a drag that
/// drops a clip onto occupied bars — and `clear_span` underneath it is what
/// every one of those wants.
///
/// ⚠ If a second caller never appears, this is dead weight and should go. It
/// is named here rather than quietly kept.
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
    // ⛔ CRPA6: a take the span swallowed whole leaves no row playing it.
    (OpKind::AddClip, with_patterns_unlinked(project, edits))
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

/// ⛔ **THE CUT** — one blade stroke, one operation — TASK-061, FR-020.
///
/// *"A blade stroke across the arrangement splits **every clip it crosses** at
/// the exact intersection, and the stroke's angle sets the crossfade slope."*
///
/// ⛔ **ONE UNDO STEP, however many clips it crossed.** § F-09: *"Never produce
/// more than one undo step."* That is why the whole stroke arrives here as a
/// list and leaves as one gesture — a caller looping over `split_clip` would
/// give a producer thirty presses of undo for one stroke.
///
/// ⛔ **The crossfade is clamped PER CLIP** to what that clip's two halves can
/// support, by `cut::supportable`. A fade longer than either side reaches past
/// the material it is fading.
///
/// ⚠ **Locked or muted clips are skipped**, and a cut that would fall on an
/// edge is skipped too — a split at a clip's own boundary is not a split. What
/// was skipped is the difference between what was asked for and the answer's
/// length, which is what the readout reports.
#[must_use]
pub fn cut(project: &Project, cuts: &[crate::cut::CutAt]) -> Gesture {
    let mut edits = Vec::with_capacity(cuts.len() * 2);
    for at in cuts {
        let Some(clip) = project.clip(at.clip) else {
            continue;
        };
        // ⚠ A muted clip is one a producer has set aside; slicing it would be
        // an edit they did not ask for and cannot see.
        if clip.muted {
            continue;
        }
        if at.tick <= clip.start_tick || at.tick >= clip.end_tick() {
            continue;
        }

        // ⚠ **Milliseconds to ticks HERE**, over the project's own tempo map.
        // The page sends a duration because a tick is only a time once a map
        // says so, and the map is on this side — § 5.
        //
        // ⛔ **And the duration is CLAMPED, because the page is untrusted.**
        // The stroke's geometry is worked out on the page — it is the surface
        // that knows where the pointer went — so this side cannot re-derive it.
        // What it can do is refuse a length no stroke could have produced:
        // `MAX_CROSSFADE_MS` is the ceiling `crossfade_ms` itself observes, and
        // a `.wavelyne` or a compromised page could otherwise ask for a fade of any
        // length at all. ⚠ Named by the Phase Gate 5 review, which pointed out
        // that the Rust copy of the geometry had no caller while the page's did.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let asked = f64::from(at.crossfade_ms).clamp(0.0, crate::cut::MAX_CROSSFADE_MS);
        let wanted = crate::timeline::tick_at(
            project.seconds_at(at.tick) + asked / 1_000.0,
            project.ppq(),
            project.tempo_map(),
        )
        .saturating_sub(at.tick);

        // ⛔ **Clamped to what BOTH halves can hold**, per clip.
        let room = crate::cut::supportable(
            wanted,
            at.tick.saturating_sub(clip.start_tick),
            clip.end_tick().saturating_sub(at.tick),
        );
        let half = room / 2;

        // ⚠ The fade is CENTRED on the split: the left half ends with a fade
        // out and the right begins with a fade in, each of half the length. An
        // equal-power pair is what stops the join dipping — see `FadeCurve`.
        let mut left = head_of(clip, at.tick);
        left.fade_out = Fade {
            length_ticks: half,
            curve: FadeCurve::EqualPower,
        };
        let mut right = tail_of(clip, at.tick, ClipId::new());
        right.fade_in = Fade {
            length_ticks: half,
            curve: FadeCurve::EqualPower,
        };

        edits.push(edit(
            Target::Clip { id: at.clip },
            Value::Clip(Box::new(left)),
        ));
        edits.push(edit(
            Target::Clip { id: right.id },
            Value::Clip(Box::new(right)),
        ));
    }
    (OpKind::TrimClip, edits)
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
///
/// ⚠ It cannot see the project, so a pattern row playing one of these clips is
/// left naming it — see [`remove_clips_from`], which is the one a surface that
/// holds the project should call.
#[must_use]
pub fn remove_clips(ids: &[ClipId]) -> Gesture {
    (
        OpKind::RemoveClip,
        ids.iter()
            .map(|id| edit(Target::Clip { id: *id }, Value::Absent))
            .collect(),
    )
}

/// ⛔ **Removes clips, and stops every pattern row playing them** — CRPA6, RC
/// review of 2026-09-24.
///
/// ▶ [`remove_clips`] takes no project, so it could not see the rack: a row
/// kept playing a clip that was gone. ⚠ The same removals, with the pattern
/// edits that clear those rows' clips in the same operation — one undo puts
/// both back.
#[must_use]
pub fn remove_clips_from(project: &Project, ids: &[ClipId]) -> Gesture {
    let (kind, edits) = remove_clips(ids);
    (kind, with_patterns_unlinked(project, edits))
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

/// ⛔ **Trims a clip from one end or the other — its edges moved in one
/// gesture.**
///
/// ⚠ **A trim from the left moves the content offset as well as the start**, or
/// the material slides along with the edge — which is a move, not a trim.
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
    // ⛔⛔ **A TRIM THAT MOVES THE MATERIAL UNDER AN ENVELOPE CARRIES THE
    // ENVELOPE WITH IT** — CRPA13, RC review of 2026-09-24. ▶ There is no field
    // for the envelope, so the three field edits below left it where it was and
    // a left trim slid every duck onto different material. ⚠ One whole-clip
    // replace instead, and only when there is an envelope to move: a whole
    // write is checked in its final state, so the edit-order care below is not
    // needed for it.
    if let Some(clip) = project.clip(id) {
        if !clip.gain_points.is_empty() && content_offset != clip.content_offset_ticks {
            let trimmed = Clip {
                start_tick,
                length_ticks,
                content_offset_ticks: content_offset,
                gain_points: crate::clip::rebased_envelope(
                    &clip.gain_points,
                    clip.content_offset_ticks,
                    content_offset,
                ),
                ..clip.clone()
            };
            return (
                OpKind::TrimClip,
                vec![edit(Target::Clip { id }, Value::Clip(Box::new(trimmed)))],
            );
        }
    }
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

/// ⛔ **Writes one automation lane, whole** — TASK-058, FR-021.
///
/// ⛔ **A drawn curve is ONE operation and ONE press of undo**, however many
/// points the pointer laid down. That is why the lane is written whole rather
/// than point by point, and it is the same rule a controller lane follows.
///
/// ⚠ Sorted here rather than by a caller remembering to: a drawing gesture
/// produces points in whatever order the pointer moved, and `check` refuses an
/// unsorted lane because the audio thread binary-searches it.
#[must_use]
pub fn set_automation(
    project: &Project,
    track: TrackId,
    target: AutomationTarget,
    points: Vec<AutomationPoint>,
) -> Gesture {
    let mut points = points;
    points.sort_by_key(|point| point.tick);
    // ⛔ **The lane's Kata stamps SURVIVE a redraw of its points.** Drawing
    // over a lane must not silently unstamp the shapes on it — that is the
    // copy-versus-reference bug wearing a different hat.
    let stamps = project
        .track(track)
        .and_then(|held| held.automation.iter().find(|lane| lane.target == target))
        .map(|lane| lane.stamps.clone())
        .unwrap_or_default();
    (
        OpKind::EditTrack,
        vec![edit(
            Target::Automation { track, target },
            Value::Automation(Box::new(AutomationLane {
                target,
                points,
                stamps,
            })),
        )],
    )
}

/// ⛔ **Forks the session from a moment** — TASK-063, FR-024.
///
/// ⛔ **NOTHING IS DISCARDED.** § F-10: *"Never silently discard the future
/// when a branch is made — both survive, and the branch records where it
/// forked."* This writes a record of the fork; the log it forked from is
/// untouched, which is what makes *"still have the ruined version to compare"*
/// true rather than a promise.
#[must_use]
pub fn branch(
    name: impl Into<String>,
    forked_from_lamport: u64,
    created_at: i64,
) -> (crate::rewind::Branch, Gesture) {
    let made = crate::rewind::Branch {
        id: crate::id::BranchId::new(),
        name: name.into(),
        forked_from_lamport,
        created_at,
    };
    let gesture = (
        OpKind::EditProject,
        vec![edit(
            Target::Branch { id: made.id },
            Value::Branch(Box::new(made.clone())),
        )],
    );
    (made, gesture)
}

/// ⛔ **Removes a branch record.**
///
/// ⚠ It removes the RECORD, not the work: the operations that branch forked
/// from are in the log either way. A branch is a bookmark on the session's own
/// history.
#[must_use]
pub fn remove_branch(id: crate::id::BranchId) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(Target::Branch { id }, Value::Absent)],
    )
}

// ── Patterns — OWNER-B3 ─────────────────────────────────────────────────────

/// ⛔⛔ **Makes a pattern, or writes one whole** — OWNER-B3.
///
/// ⚠ **One builder for making, renaming and changing the rows**, because
/// `Target::Pattern` is a whole-object write and a builder per field would be
/// three doors to one value. ▶ The caller reads the pattern, changes it, and
/// hands it back — the same shape `set_kata` uses.
///
/// ⛔ **[`OpKind::AddPattern`] is the caller's to choose**, and it matters: it is
/// what the Undo menu says. Use [`add_pattern`] for a rack that did not exist
/// and this for one that did.
#[must_use]
pub fn set_pattern(pattern: crate::pattern::Pattern) -> Gesture {
    (
        OpKind::EditPattern,
        vec![edit(
            Target::Pattern { id: pattern.id },
            Value::Pattern(Box::new(pattern)),
        )],
    )
}

/// ⛔ **Makes a new pattern.** ⚠ Identical to [`set_pattern`] but for the kind,
/// so *Undo* says *"Add pattern"* rather than *"Edit pattern"*.
#[must_use]
pub fn add_pattern(pattern: crate::pattern::Pattern) -> Gesture {
    (
        OpKind::AddPattern,
        vec![edit(
            Target::Pattern { id: pattern.id },
            Value::Pattern(Box::new(pattern)),
        )],
    )
}

/// ⛔ **Deletes a pattern.**
///
/// ⚠ **The clips it named are NOT deleted**, and that is the decision: a row
/// points at a clip, and a clip is material that may be a row of another
/// pattern or a placement on the timeline. ▶ The same rule TASK-037A already
/// wrote down — *"removing a track takes its clips with it, and the pattern
/// stays. Clips are placements; a pattern is material, and a producer who
/// deletes a track has not asked to lose the part they wrote."*
#[must_use]
pub fn remove_pattern(id: crate::id::PatternId) -> Gesture {
    (
        OpKind::RemovePattern,
        vec![edit(Target::Pattern { id }, Value::Absent)],
    )
}

/// ⛔ **Saves a drawn shape as a named Kata** — TASK-062, FR-023.
///
/// ⛔ **Editing it later reaches every stamp**, because a stamp holds the id
/// rather than a copy. That is the whole feature, and it costs nothing at the
/// call site — the same builder writes both the first save and every edit.
#[must_use]
pub fn set_kata(kata: crate::kata::Kata) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::Kata { id: kata.id },
            Value::Kata(Box::new(kata)),
        )],
    )
}

/// ⛔ **Deletes a Kata.**
///
/// ⚠ **The GUARD is the surface's**, not this builder's. § F-12: *"Never
/// delete a Kata that stamps reference without offering Detach all."* Ask
/// `Project::stamps_of` first; this does what it is told.
#[must_use]
pub fn remove_kata(id: crate::id::KataId) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(Target::Kata { id }, Value::Absent)],
    )
}

/// ⛔ **Writes a lyric sheet** — TASK-118, FR-025, § F-14.
///
/// ⛔ **The same builder writes the first import and every later edit**, so
/// there is no second path from the lane to the words — and every one of them
/// lands in the log, which is what makes a mistyped line one press of undo. ⚠
/// [`crate::OpKind::EditLyrics`] rather than `EditTrack`, so the Undo label says
/// *"Lyrics"* and the Split Sheet can tell a written line from a moved clip.
#[must_use]
pub fn set_lyrics(lyrics: crate::lyrics::LyricTrack) -> Gesture {
    (
        OpKind::EditLyrics,
        vec![edit(
            Target::Lyrics { id: lyrics.id },
            Value::Lyrics(Box::new(lyrics)),
        )],
    )
}

/// ⛔ **Deletes a lyric sheet.**
///
/// ⚠ **The GUARD is the surface's**, not this builder's — the same split
/// [`remove_kata`] makes. § F-14: *"Never lose the lyric a take was cut
/// against."* Ask `Project::snapshots_of` first; this does what it is told.
#[must_use]
pub fn remove_lyrics(id: crate::id::LyricTrackId) -> Gesture {
    (
        OpKind::EditLyrics,
        vec![edit(Target::Lyrics { id }, Value::Absent)],
    )
}

/// ⛔⛔ **OPENS THE ROOM'S BATTLE — ONE OPERATION, SO EVERY MACHINE HOLDS THE
/// SAME ONE** — CRB5, RC review of 2026-09-24.
///
/// ▶ A Kumite battle lived on the one machine that pressed Start, and every
/// other machine either held none — so a clip in somebody else's bars landed
/// there — or built its own turn order from its own roster. ⛔ This is the
/// battle as project state: committed like any edit, it reaches every peer,
/// the journal and a joiner's snapshot, and `Sync::admit` reads it on every
/// machine alike. The turn order is the one in `arena.order`, so it is the same
/// everywhere by construction.
///
/// ⚠ `arena.host` must be the author committing it — `Project::apply` refuses
/// an arena opened *as* somebody else. ⚠ S1, review of 2026-09-25: two opens
/// at once are two writes to one target and resolve by stamp, like any other.
/// ⚠ `OpKind::EditProject`, but **never on anybody's undo stack** — F1, final
/// review of 2026-09-25: `History::observe` skips every operation that touches
/// `Target::Battle`, so a battle is ended with End, not `Ctrl+Z`, and ending
/// somebody else's battle cannot leave an undo that the wire refuses. ⚠ A file
/// never keeps it — see `Project::without_battle`.
#[must_use]
pub fn open_battle(arena: crate::kumite::Arena) -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(Target::Battle, Value::Battle(Box::new(arena)))],
    )
}

/// ⛔ **Closes the room's battle** — CRB5. ⛔ **Anybody may** — S1, review of
/// 2026-09-25: closing only removes a restriction, and a battle whose host
/// has gone must still be endable. Everything written during it stays
/// written: a battle is a permission, not a container.
#[must_use]
pub fn close_battle() -> Gesture {
    (
        OpKind::EditProject,
        vec![edit(Target::Battle, Value::Absent)],
    )
}

/// ⛔ **Records which sheet a take was cut against** — § F-14, TASK-118.
///
/// ⚠ **A whole-clip replace**, for exactly the reason [`set_clip_color`] is one:
/// the field is an `Option`, and [`Value`] has no variant meaning "an id, or
/// nothing". ⛔ A new [`ClipField`] could not express it either —
/// [`Value::Absent`] on a `ClipField` already means *remove the clip's field*,
/// so `None` and "unset" would be the same message.
#[must_use]
pub fn set_lyric_snapshot(
    project: &Project,
    id: ClipId,
    snapshot: Option<crate::id::LyricTrackId>,
) -> Option<Gesture> {
    let clip = project.clip(id)?;
    Some((
        OpKind::EditLyrics,
        vec![edit(
            Target::Clip { id },
            Value::Clip(Box::new(Clip {
                lyric_snapshot: snapshot,
                ..clip.clone()
            })),
        )],
    ))
}

/// ⛔ **A shape drawn from a lane's own points** — § F-12's *Save as Kata…*.
///
/// ⚠ The span's points are normalised to 0-to-1 on both axes, which is what
/// lets one shape stamp onto a fader, a filter and a send without meaning three
/// different things.
///
/// # Errors
/// Returns `None` when the span holds no points to save.
#[must_use]
pub fn kata_from(
    points: &[AutomationPoint],
    from_tick: u64,
    to_tick: u64,
    name: impl Into<String>,
    length_beats: f32,
) -> Option<crate::kata::Kata> {
    if to_tick <= from_tick {
        return None;
    }
    let span = to_tick - from_tick;
    let inside: Vec<crate::kata::KataPoint> = points
        .iter()
        .filter(|point| point.tick >= from_tick && point.tick <= to_tick)
        .map(|point| {
            #[allow(clippy::cast_precision_loss)]
            let t = (point.tick - from_tick) as f32 / span as f32;
            crate::kata::KataPoint {
                t: t.clamp(0.0, 1.0),
                v: point.value.clamp(0.0, 1.0),
                curve: point.curve,
            }
        })
        .collect();
    if inside.is_empty() {
        return None;
    }
    Some(crate::kata::Kata {
        id: crate::id::KataId::new(),
        name: name.into(),
        points: inside,
        length_beats: if length_beats.is_finite() && length_beats > 0.0 {
            length_beats.min(crate::kata::MAX_LENGTH_BEATS)
        } else {
            4.0
        },
        sync: crate::kata::KataSync::Beats,
    })
}

/// ⛔ **Stamps a Kata onto a lane** — TASK-062, FR-023.
///
/// ⛔ **A REFERENCE, not a copy.** The stamp carries the Kata's id; editing the
/// shape changes every stamp of it everywhere, with no other work. § F-12 names
/// the copy-on-stamp implementation as the bug this exists to avoid.
#[must_use]
pub fn stamp_kata(
    project: &Project,
    track: TrackId,
    target: AutomationTarget,
    stamp: crate::kata::Stamp,
) -> Gesture {
    let held = project
        .track(track)
        .and_then(|held| held.automation.iter().find(|lane| lane.target == target));
    let points = held.map(|lane| lane.points.clone()).unwrap_or_default();
    let mut stamps = held.map(|lane| lane.stamps.clone()).unwrap_or_default();
    stamps.push(stamp);
    (
        OpKind::EditTrack,
        vec![edit(
            Target::Automation { track, target },
            Value::Automation(Box::new(AutomationLane {
                target,
                points,
                stamps,
            })),
        )],
    )
}

/// ⛔ **Detaches every stamp on a lane into plain points** — § F-12's *Detach*.
///
/// ⚠ The points render identically, which is what makes detaching safe: a
/// producer who wants the shape without the link keeps the sound.
#[must_use]
pub fn detach_stamps(
    project: &Project,
    track: TrackId,
    target: AutomationTarget,
    resolution: usize,
) -> Option<Gesture> {
    let lane = project
        .track(track)?
        .automation
        .iter()
        .find(|lane| lane.target == target)?;

    let mut points = lane.points.clone();
    for stamp in &lane.stamps {
        let Some(kata) = project.kata(stamp.kata) else {
            continue;
        };
        points.extend(crate::kata::detach(kata, stamp, resolution));
    }
    points.sort_by_key(|point| point.tick);
    // ⚠ Two points at one tick is a legal STEP everywhere else, but a detach
    // that produced one would be a step nobody drew.
    points.dedup_by_key(|point| point.tick);

    Some((
        OpKind::EditTrack,
        vec![edit(
            Target::Automation { track, target },
            Value::Automation(Box::new(AutomationLane {
                target,
                points,
                stamps: Vec::new(),
            })),
        )],
    ))
}

/// ⛔ **Stops a parameter being automated at all.**
///
/// ⚠ Different from automating it to zero, and removing a lane that is not
/// there changes nothing rather than failing — two peers clearing the same curve
/// must not make one of them fail.
#[must_use]
pub fn remove_automation(track: TrackId, target: AutomationTarget) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(Target::Automation { track, target }, Value::Absent)],
    )
}

/// ⛔ **Sets how a track follows its automation** — read, write, latch, touch.
#[must_use]
pub fn set_automation_mode(id: TrackId, mode: AutomationMode) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::AutomationMode,
            },
            Value::Text(
                serde_json::to_value(mode)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default(),
            ),
        )],
    )
}

/// ⛔ **Deletes ONE take, and its audio with it** — TASK-060, FR-019.
///
/// ⛔ **The ONLY way a take is ever lost.** F-13: *"Never prune automatically,
/// by age, by count or by size."* Comping does not delete, re-recording does
/// not delete, flattening does not delete, saving does not delete. This does,
/// and the surface that calls it confirms first.
///
/// ⛔ **The audio goes too, and only when nothing else plays it.** A source
/// still referenced by another clip stays: a take a producer deleted must not
/// silence a clip they kept.
///
/// ⚠ It also takes the deleted take's span back OUT of the comp when the comp
/// was pointing at it — otherwise the choice would name a lane whose take is
/// gone, and the span would fall through to whatever else is there.
///
/// # Errors
/// Returns `None` when there is no such clip.
#[must_use]
pub fn delete_take(project: &Project, id: ClipId) -> Option<Gesture> {
    let clip = project.clip(id)?;
    let track_id = clip.track_id;
    let lane = clip.take_lane;
    let (from, to) = (clip.start_tick, clip.end_tick());
    let source = clip.content.audio_source();

    let mut edits = vec![edit(Target::Clip { id }, Value::Absent)];

    // ⚠ The comp first, so the span stops naming a lane that is about to be
    // empty. Same operation, so one press of undo puts both back.
    if let Some(track) = project.track(track_id) {
        if crate::takes::comp_at(&track.comp, from) == Some(lane) {
            let (_, mut cleared) = set_comp(track_id, crate::takes::clear(&track.comp, from, to));
            edits.append(&mut cleared);
        }
    }

    // ⛔ **Only when nothing else plays it.** A source shared with another clip
    // is one another clip needs.
    if let Some(source) = source {
        // ⛔⛔ **ON EVERY TRACK** — CRPA12, RC review of 2026-09-24. ▶ This
        // counted the other users on the take's own track, on the stated grounds
        // that *"a source shared across tracks is a case the model allows and
        // nothing in the product creates"* — and `duplicate_clips` and
        // `move_clips_to` both create it. A `Ctrl`-dragged copy on the next
        // track lost its audio, silent and unrelinkable. ⚠ The project keeps the
        // count in an index (`Project::audio_placements_of`), so this is not the
        // 119 ms walk of every clip the old comment was avoiding.
        if project.audio_placements_of(source) <= 1 {
            edits.push(edit(Target::AudioSource { id: source }, Value::Absent));
        }
    }

    Some((OpKind::RemoveClip, with_patterns_unlinked(project, edits)))
}

/// ⛔ **One swipe across the take lanes** — TASK-059, FR-021.
///
/// *"Choose per region with a drag."* ⛔ **One operation and one press of undo**,
/// however many regions the swipe split, replaced or joined — see
/// `takes::swipe`, which is the only thing that builds a comp.
///
/// # Errors
/// Returns `None` when the track is not there.
#[must_use]
pub fn comp_swipe(
    project: &Project,
    track: TrackId,
    from_tick: u64,
    to_tick: u64,
    lane: u32,
) -> Option<Gesture> {
    let held = project.track(track)?;
    let regions = crate::takes::swipe(&held.comp, from_tick, to_tick, lane);
    Some(set_comp(track, regions))
}

/// ⛔ **Takes one span back out of the comp**, leaving it unchosen.
///
/// ⚠ Different from choosing lane 0 — see `takes::comp_at`.
#[must_use]
pub fn comp_clear(
    project: &Project,
    track: TrackId,
    from_tick: u64,
    to_tick: u64,
) -> Option<Gesture> {
    let held = project.track(track)?;
    Some(set_comp(
        track,
        crate::takes::clear(&held.comp, from_tick, to_tick),
    ))
}

/// Writes a comp, whole. ⚠ Prefer `comp_swipe`, which keeps the rules.
#[must_use]
pub fn set_comp(id: TrackId, regions: Vec<crate::takes::CompRegion>) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::Comp,
            },
            Value::Comp(regions),
        )],
    )
}

/// ⛔ **Sets how long a crossfade sits at each comp seam.**
#[must_use]
pub fn set_comp_crossfade(id: TrackId, ticks: u64) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::CompCrossfade,
            },
            Value::Ticks(ticks),
        )],
    )
}

/// ⛔ **Moves a clip to a take lane.**
#[must_use]
pub fn set_take_lane(id: ClipId, lane: u32) -> Gesture {
    (
        OpKind::EditClip,
        vec![edit(
            Target::ClipField {
                id,
                field: ClipField::TakeLane,
            },
            Value::Int(i64::from(lane)),
        )],
    )
}

/// ⛔ **The first take lane on this track that is free over a span.**
///
/// ⚠ **Free over the SPAN, not free everywhere.** Two takes of different
/// lines can share a lane, which is what stops a session of thirty punch-ins
/// becoming thirty rows a producer has to scroll past.
#[must_use]
pub fn next_take_lane(project: &Project, track: TrackId, from_tick: u64, to_tick: u64) -> u32 {
    let mut taken = std::collections::BTreeSet::new();
    for clip in project.clips_between(track, from_tick, to_tick) {
        taken.insert(clip.take_lane);
    }
    (0..crate::takes::MAX_TAKE_LANES)
        .find(|lane| !taken.contains(lane))
        // ⚠ Every lane is full, which needs a hundred and twenty-eight takes
        // of one line. The last one is reused rather than the take being lost.
        .unwrap_or(crate::takes::MAX_TAKE_LANES - 1)
}

/// ⛔ **A take lands on its own lane, and the comp chooses it** — TASK-059.
///
/// ⛔ **NOTHING IS TRIMMED, SPLIT OR REPLACED.** That is the whole difference
/// from `record_over`: the earlier takes stay exactly where they were, on the
/// lanes they were recorded into, and what changes is which lane is *heard*.
/// One operation, and one press of undo puts the choice back.
///
/// ⚠ The new take is chosen automatically, because a producer who has just
/// sung something wants to hear it — but every earlier take is one swipe away.
#[must_use]
pub fn record_take(
    project: &Project,
    source: AudioSource,
    track_id: TrackId,
    start_tick: u64,
    length_ticks: u64,
    name: impl Into<String>,
) -> Gesture {
    let end_tick = start_tick.saturating_add(length_ticks);
    let lane = next_take_lane(project, track_id, start_tick, end_tick);

    let (_, mut edits) = import_audio(source, track_id, start_tick, length_ticks, name);
    // ⚠ The clip's lane is set in the SAME operation, so a take is never
    // momentarily on lane 0 competing with what is already there.
    if let Some(id) = edits.iter().find_map(|edit| match &edit.target {
        Target::Clip { id } => Some(*id),
        _ => None,
    }) {
        let (_, mut lane_edit) = set_take_lane(id, lane);
        edits.append(&mut lane_edit);
    }

    // ⛔⛔ **THE TAKE REMEMBERS THE WORDS IT WAS SUNG AGAINST** — TASK-118,
    // FR-025, § F-14: *"the words for a take are stored with the take, so a comp
    // carries its own lyrics."*
    //
    // ⛔ **Here, and not at a button.** A snapshot a producer had to remember to
    // take is a snapshot they will not have when they need it — and § F-14's
    // rule is absolute: *"Never lose the lyric a take was cut against."* The one
    // moment the sheet on screen and the performance are certainly the same
    // thing is the moment the take lands, so that is where it is recorded.
    //
    // ⚠ It stamps the clip in the SAME operation, so undoing a take does not
    // leave a snapshot behind and does not cost a second press.
    if let Some(sheet) = project.lyrics_for(track_id) {
        for held in &mut edits {
            if let Value::Clip(clip) = &mut held.after {
                clip.lyric_snapshot = Some(sheet.id);
            }
        }
    }

    if let Some(held) = project.track(track_id) {
        let (_, mut comp) = set_comp(
            track_id,
            crate::takes::swipe(&held.comp, start_tick, end_tick, lane),
        );
        edits.append(&mut comp);
    }
    (OpKind::AddClip, edits)
}

/// ⛔ **Says a track's notes are a drum kit** — TASK-057, FR-021.
///
/// ⚠ It changes which editor a clip on this track opens, and nothing else
/// about the music. See `Track::drum_kit`.
#[must_use]
pub fn set_drum_kit(id: TrackId, on: bool) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::DrumKit,
            },
            Value::Bool(on),
        )],
    )
}

/// ⛔ **Writes one lane of a kit** — its name, its mute and its choke group.
///
/// ⚠ One target per PITCH, so two producers naming two voices of one kit do
/// not contend — see `Target::DrumLane`.
#[must_use]
pub fn set_drum_lane(track: TrackId, lane: DrumLane) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::DrumLane {
                track,
                pitch: lane.pitch,
            },
            Value::DrumLane(Box::new(lane)),
        )],
    )
}

/// ⛔ **A track's Drum Map, whole** — TASK-380B. `None` takes it away: every
/// note plays its own pitch again. ⚠ One field, one undo step — a preset and
/// every row it changes are one decision.
#[must_use]
pub fn set_drum_map(id: TrackId, map: Option<crate::track::DrumMap>) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(
            Target::TrackField {
                id,
                field: TrackField::DrumMap,
            },
            Value::DrumMap(map.map(Box::new)),
        )],
    )
}

/// ⛔ **Takes a lane out**, back to being an ordinary voice.
///
/// ⚠ Removing one that is not there changes nothing rather than failing —
/// two peers clearing the same voice must not make one of them fail.
#[must_use]
pub fn remove_drum_lane(track: TrackId, pitch: u8) -> Gesture {
    (
        OpKind::EditTrack,
        vec![edit(Target::DrumLane { track, pitch }, Value::Absent)],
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

/// ⛔⛔ **SWAPS ONE SET OF NOTES FOR ANOTHER, IN ONE OPERATION** — B5-4 to B5-6.
///
/// ▶ **`write_notes` could not express the new tools.** It writes a note per
/// id, so it can change notes and it can add them — but it cannot **take one
/// away**, and three of Phase 13's tools have to: *flam* and *chop* end with
/// more notes than they started with, *glue* ends with fewer, and *arpeggiate*
/// may end with the same count at entirely different ids.
///
/// ⛔ **One gesture, so one press of undo.** ▶ Committing a removal and an
/// addition separately would make *glue* two undo steps — and the first press
/// would put the swallowed notes back **on top of** the glued one, which is a
/// state the producer never had and cannot get out of except by pressing again.
///
/// ⚠ **The removals go first.** `Project::apply` walks the edits in order, and
/// putting them last would let a tool that reuses an id delete what it had just
/// written.
#[must_use]
pub fn replace_notes(source: MidiSourceId, gone: &[NoteId], made: Vec<Note>) -> Gesture {
    let mut edits: Vec<Edit> = gone
        .iter()
        .map(|id| edit(Target::Note { source, id: *id }, Value::Absent))
        .collect();
    edits.extend(made.into_iter().map(|note| {
        edit(
            Target::Note {
                source,
                id: note.id,
            },
            Value::Note(Box::new(note)),
        )
    }));
    (OpKind::EditNotes, edits)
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
    set_note_field(source, NoteField::Velocity, velocities)
}

/// ⛔ **How often each of these notes plays**, 0–100 — B5-2.
///
/// ⚠ **One operation for the whole sweep**, like [`set_velocities`]: a drag
/// across twelve notes is one press of undo, which FR-021 asks of every item in
/// its list. ⛔ The grain is [`NoteField`], so two producers shaping the chance
/// and the velocity of one note do not contend.
#[must_use]
pub fn set_chances(source: MidiSourceId, chances: &[(NoteId, u8)]) -> Gesture {
    set_note_field(source, NoteField::Chance, chances)
}

/// ⛔ **How far each of these notes' velocity may wander**, 0–127 — B5-3.
#[must_use]
pub fn set_velocity_deviations(source: MidiSourceId, spreads: &[(NoteId, u8)]) -> Gesture {
    set_note_field(source, NoteField::VelocityDeviation, spreads)
}

/// ⛔ **Where each of these notes sits, left to right**, −100 to 100 —
/// TASK-398C, the Pattern Rack's graph. ⚠ One operation for the whole sweep,
/// as [`set_chances`] is; the grain is [`NoteField`], one target per note.
#[must_use]
pub fn set_note_pans(source: MidiSourceId, pans: &[(NoteId, i8)]) -> Gesture {
    set_note_field(source, NoteField::Pan, pans)
}

/// ⛔ **How far off its pitch each of these notes is tuned**, −100 to 100
/// cents — TASK-398C, the graph's *Fine pitch*. One operation, as above.
#[must_use]
pub fn set_note_fines(source: MidiSourceId, cents: &[(NoteId, i8)]) -> Gesture {
    set_note_field(source, NoteField::Fine, cents)
}

/// ⛔ **One whole-number field of several notes, as ONE operation** — the edit
/// loop every setter above is (velocity, chance, spread, pan, fine), and the
/// Pattern Rack's graph's one door (`patternrack`'s lanes).
///
/// ⚠ For a field whose value is a number (`Value::Int`); a note's start and
/// length are ticks and have their own builders. ⚠ Nothing is held to a range
/// here: `Project::apply` refuses a value the field cannot hold, and a caller
/// that means *"all the way"* clamps first (the rack's lanes do).
#[must_use]
pub fn set_note_field<T: Copy + Into<i64>>(
    source: MidiSourceId,
    field: NoteField,
    values: &[(NoteId, T)],
) -> Gesture {
    (
        OpKind::EditNotes,
        values
            .iter()
            .map(|&(id, value)| {
                edit(
                    Target::NoteField { source, id, field },
                    Value::Int(value.into()),
                )
            })
            .collect(),
    )
}

/// A note with Wavelyne's defaults, for a caller that only cares about the four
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
        // ⛔ **A drawn note always plays, at the velocity it was drawn at.**
        // B5-2's chance and B5-3's deviation are what a producer adds to a note
        // afterwards; a builder that guessed either would be writing music
        // nobody asked for. ⚠ `set_chances` and `set_velocity_deviations` are
        // the doors.
        chance: crate::source::FULL_CHANCE,
        velocity_deviation: 0,
        pan: 0,
        fine: 0,
        expression: Default::default(),
        group: 0,
        author,
    }
}
