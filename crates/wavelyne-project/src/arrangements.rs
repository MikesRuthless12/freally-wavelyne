//! ⛔⛔ **SEVERAL ARRANGEMENTS IN ONE PROJECT, AND MERGING THEM** — TASK-437S
//! (FL Studio's playlist arrangements, by function; the owner, 2026-11-04:
//! *build them all now*).
//!
//! An arrangement is a timeline of its own — its clips and its markers — over
//! the project's shared tracks, patterns, sources and mixer. One is current:
//! the one the timeline draws, the transport plays, a bounce and an export
//! render.
//!
//! # ⛔ The model: the current one IS the project's timeline
//!
//! The current arrangement's clips are the project's own clips and its markers
//! the project's own markers — the very maps every reader already reads (the
//! arrangement view, the playback worker, the note planner, the lookahead, the
//! bounce, the export, the companion files). So *"the transport plays the
//! current one"* and *"bounce and export follow it"* are true by construction,
//! with no reader taught a second answer. Every OTHER arrangement holds its
//! clips and markers **parked** in its [`Arrangement`] value
//! ([`crate::op::Target::Arrangement`]).
//!
//! A switch ([`switch_to`]) is one operation of ordinary edits: the current
//! clips leave the timeline (`Target::Clip` → absent) into the outgoing
//! arrangement's value, the incoming one's come out onto it, and the markers
//! change places. ⚠ Undo, the room, the journal and the save all see plain
//! edits they already understand.
//!
//! # ⛔ Backwards compatible
//!
//! A project with no list is ONE arrangement: the timeline as it always was,
//! unnamed. The list is written into a file only once a second arrangement is
//! made (or the first one named), and a file from before this opens exactly as
//! it was — `serde(default)` on `Project::arrangements`, no schema bump
//! (FR-010).
//!
//! # ⛔ Each arrangement keeps its own undo steps
//!
//! A switch, a new arrangement and a copy are [`OpKind::SwitchArrangement`]:
//! **nobody's undo step** (`History::observe`), so `Ctrl+Z` never flips the
//! timeline under a producer. And every step that touches clips or markers
//! belongs to the arrangement it was made in: `History` undoes, in each
//! arrangement, only that arrangement's steps and the shared ones (tracks,
//! mixer, patterns). ⚠ So an undo never changes something you cannot see.
//!
//! # ⚠ A parked clip whose track is gone
//!
//! It stays parked — in the arrangement's value even while that arrangement is
//! current — and comes back out onto the timeline at the next switch into it
//! once its track is back (an undo of the removal). ⚠ Nothing is lost; it is
//! simply not drawn while it has nowhere to be.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::clip::Clip;
use crate::id::{ArrangementId, ClipId};
use crate::op::{Edit, OpKind, ProjectField, Target, Value};
use crate::ops::Gesture;
use crate::project::{Marker, Project};

/// ⛔ **The most arrangements one project may hold.** A bound against an
/// untrusted file or peer, not a product limit: every one is a timeline's worth
/// of clips held in memory.
pub const MAX_ARRANGEMENTS: usize = 128;

/// ⛔ **The most clips one parked arrangement may hold** — FR-013's whole
/// project (200 tracks × 2 000 clips), so no honest arrangement reaches it.
pub const MAX_ARRANGEMENT_CLIPS: usize = 400_000;

/// ⛔ **The most markers one parked arrangement may hold.** The tempo map's
/// bound, for the same reason: a list read by every bar-counting routine.
pub const MAX_ARRANGEMENT_MARKERS: usize = 16_384;

/// ⛔ **One arrangement** — a timeline of its own. See the module note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Arrangement {
    /// Its identity.
    pub id: ArrangementId,
    /// What the producer calls it.
    pub name: String,
    /// ⛔ **Whether it is the one on the timeline.** At most one is.
    pub current: bool,
    /// ⛔ **Its clips, parked** — empty while it is current (its clips are the
    /// project's), except for a clip whose track is gone (see the module note).
    #[serde(default)]
    pub clips: Vec<Clip>,
    /// Its markers, parked — empty while it is current.
    #[serde(default)]
    pub markers: Vec<Marker>,
}

/// ⚠ Why a gesture over the arrangements could not be built.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArrangementError {
    /// No arrangement has that id.
    #[error("that arrangement is not in this project")]
    NotFound,
    /// It is the one on the timeline already.
    #[error("that arrangement is already the one on the timeline")]
    AlreadyCurrent,
    /// The one on the timeline cannot be deleted or merged into itself.
    #[error("switch to another arrangement first: this one is on the timeline")]
    IsCurrent,
    /// The list is full.
    #[error("a project holds at most {MAX_ARRANGEMENTS} arrangements")]
    TooMany,
}

/// Every arrangement, in the order they were made. ⚠ Empty for a project that
/// has only ever had one — see the module note.
#[must_use]
pub fn list(project: &Project) -> &[Arrangement] {
    project.arrangements()
}

/// The one on the timeline, if the list exists.
#[must_use]
pub fn current(project: &Project) -> Option<&Arrangement> {
    project.arrangements().iter().find(|each| each.current)
}

/// One arrangement by id.
#[must_use]
pub fn find(project: &Project, id: ArrangementId) -> Option<&Arrangement> {
    project.arrangements().iter().find(|each| each.id == id)
}

/// ⛔ **A clip anywhere in the project** — on the timeline, or parked in any
/// arrangement. ⚠ What a launcher slot reads (`wavelyne_app::launch`): a scene
/// may hold a clip of an arrangement that is not on the timeline.
#[must_use]
pub fn find_clip(project: &Project, id: ClipId) -> Option<&Clip> {
    project.clip(id).or_else(|| {
        project
            .arrangements()
            .iter()
            .flat_map(|each| &each.clips)
            .find(|clip| clip.id == id)
    })
}

/// ⛔ **What an arrangement holds**: its clips and markers — the timeline's
/// (and any clip still parked in it) when it is current, its parked ones
/// otherwise.
#[must_use]
pub fn content_of(project: &Project, id: ArrangementId) -> Option<(Vec<Clip>, Vec<Marker>)> {
    let found = find(project, id)?;
    if !found.current {
        return Some((found.clips.clone(), found.markers.clone()));
    }
    let mut clips: Vec<Clip> = project.all_clips().cloned().collect();
    clips.extend(found.clips.iter().cloned());
    Some((clips, project.markers().to_vec()))
}

/// ⛔ **Whether a parked clip can stand on the timeline** — its track is there
/// and it ends inside the two-hour ceiling. ⚠ One that cannot stays parked
/// rather than refusing the whole switch (see the module note).
fn can_stand(project: &Project, clip: &Clip) -> bool {
    project.track(clip.track_id).is_some() && clip.end_tick() <= project.max_length_ticks()
}

/// The edits that take the timeline's clips and markers into `from`'s value,
/// parked. `from` is `None` for the first arrangement of a project with no list
/// yet — `first` names and identifies it.
fn park_current(
    project: &Project,
    from: Option<&Arrangement>,
    first: (ArrangementId, &str),
    edits: &mut Vec<Edit>,
) {
    let live: Vec<Clip> = project.all_clips().cloned().collect();
    for clip in &live {
        edits.push(Edit::new(
            Target::Clip { id: clip.id },
            Value::Clip(Box::new(clip.clone())),
            Value::Absent,
        ));
    }
    let (id, name, kept) = from.map_or_else(
        || (first.0, first.1.to_owned(), Vec::new()),
        |held| (held.id, held.name.clone(), held.clips.clone()),
    );
    let mut clips = live;
    clips.extend(kept);
    edits.push(Edit::new(
        Target::Arrangement { id },
        from.map_or(Value::Absent, |held| {
            Value::Arrangement(Box::new(held.clone()))
        }),
        Value::Arrangement(Box::new(Arrangement {
            id,
            name,
            current: false,
            clips,
            markers: project.markers().to_vec(),
        })),
    ));
}

/// The edits that bring `incoming`'s clips and markers onto the timeline,
/// making it current. `before` is what stood at its target (absent for a new
/// one).
fn bring_out(project: &Project, incoming: Arrangement, before: Value, edits: &mut Vec<Edit>) {
    let (out, kept): (Vec<Clip>, Vec<Clip>) = incoming
        .clips
        .into_iter()
        .partition(|clip| can_stand(project, clip));
    edits.push(Edit::new(
        Target::Arrangement { id: incoming.id },
        before,
        Value::Arrangement(Box::new(Arrangement {
            id: incoming.id,
            name: incoming.name,
            current: true,
            clips: kept,
            markers: Vec::new(),
        })),
    ));
    for clip in out {
        edits.push(Edit::new(
            Target::Clip { id: clip.id },
            Value::Absent,
            Value::Clip(Box::new(clip)),
        ));
    }
    edits.push(Edit::new(
        Target::ProjectField {
            field: ProjectField::Markers,
        },
        Value::Markers(project.markers().to_vec()),
        Value::Markers(incoming.markers),
    ));
}

/// ⛔⛔ **PUTS ANOTHER ARRANGEMENT ON THE TIMELINE** — one operation, nobody's
/// undo step ([`OpKind::SwitchArrangement`]).
///
/// # Errors
/// [`ArrangementError::NotFound`] or [`ArrangementError::AlreadyCurrent`].
pub fn switch_to(project: &Project, to: ArrangementId) -> Result<Gesture, ArrangementError> {
    let incoming = find(project, to).ok_or(ArrangementError::NotFound)?;
    if incoming.current {
        return Err(ArrangementError::AlreadyCurrent);
    }
    let mut edits = Vec::new();
    // ⚠ A list with no current one (a peer's half-made list) parks the
    // timeline into a new entry rather than losing it.
    park_current(
        project,
        current(project),
        (ArrangementId::new(), ""),
        &mut edits,
    );
    bring_out(
        project,
        incoming.clone(),
        Value::Arrangement(Box::new(incoming.clone())),
        &mut edits,
    );
    Ok((OpKind::SwitchArrangement, edits))
}

/// ⛔ **A new, empty arrangement, put on the timeline** — FL's *new
/// arrangement*. `first_name` names the arrangement the timeline held until
/// now, when the project has no list yet (the page's *"Arrangement 1"*, in the
/// producer's language — Rust has no locale).
///
/// # Errors
/// [`ArrangementError::TooMany`].
pub fn add(project: &Project, name: &str, first_name: &str) -> Result<Gesture, ArrangementError> {
    let made = Arrangement {
        id: ArrangementId::new(),
        name: name.to_owned(),
        current: false,
        clips: Vec::new(),
        markers: Vec::new(),
    };
    put_on(project, made, first_name)
}

/// ⛔ **A copy of an arrangement, put on the timeline** — FL's *clone
/// arrangement*. ⚠ Every clip copied under a new id, pointing at the same
/// patterns and samples (a copy is a placement, never a copy of the material).
///
/// # Errors
/// [`ArrangementError::NotFound`] or [`ArrangementError::TooMany`].
pub fn duplicate(
    project: &Project,
    of: ArrangementId,
    name: &str,
    first_name: &str,
) -> Result<Gesture, ArrangementError> {
    let (clips, markers) = if project.arrangements().is_empty() {
        // ⚠ The project's one arrangement, with no list yet: the timeline.
        (
            project.all_clips().cloned().collect(),
            project.markers().to_vec(),
        )
    } else {
        content_of(project, of).ok_or(ArrangementError::NotFound)?
    };
    let made = Arrangement {
        id: ArrangementId::new(),
        name: name.to_owned(),
        current: false,
        clips: clips.into_iter().map(fresh).collect(),
        markers,
    };
    put_on(project, made, first_name)
}

/// A copy of a clip under a new id.
fn fresh(clip: Clip) -> Clip {
    Clip {
        id: ClipId::new(),
        ..clip
    }
}

/// The body of [`add`] and [`duplicate`]: the timeline parked, `made` brought
/// out.
fn put_on(
    project: &Project,
    made: Arrangement,
    first_name: &str,
) -> Result<Gesture, ArrangementError> {
    let held = project.arrangements().len();
    // ⚠ A project with no list gains two: the one it had, and this.
    let after = if held == 0 { 2 } else { held + 1 };
    if after > MAX_ARRANGEMENTS {
        return Err(ArrangementError::TooMany);
    }
    let mut edits = Vec::new();
    park_current(
        project,
        current(project),
        (ArrangementId::new(), first_name),
        &mut edits,
    );
    bring_out(project, made, Value::Absent, &mut edits);
    Ok((OpKind::SwitchArrangement, edits))
}

/// ⛔ **The project's one arrangement, given its entry** — for a rename of it
/// before a second exists. ⚠ `None` when the list already exists. Nobody's undo
/// step: it changes nothing a producer sees.
#[must_use]
pub fn materialise(project: &Project, first_name: &str) -> Option<Gesture> {
    if !project.arrangements().is_empty() {
        return None;
    }
    let id = ArrangementId::new();
    Some((
        OpKind::SwitchArrangement,
        vec![Edit::new(
            Target::Arrangement { id },
            Value::Absent,
            Value::Arrangement(Box::new(Arrangement {
                id,
                name: first_name.to_owned(),
                current: true,
                clips: Vec::new(),
                markers: Vec::new(),
            })),
        )],
    ))
}

/// ⛔ **Renames an arrangement** — the name alone
/// ([`Target::ArrangementName`]), one undo step.
///
/// # Errors
/// [`ArrangementError::NotFound`].
pub fn rename(
    project: &Project,
    id: ArrangementId,
    name: &str,
) -> Result<Gesture, ArrangementError> {
    let found = find(project, id).ok_or(ArrangementError::NotFound)?;
    Ok((
        OpKind::EditArrangements,
        vec![Edit::new(
            Target::ArrangementName { id },
            Value::Text(found.name.clone()),
            Value::Text(name.to_owned()),
        )],
    ))
}

/// ⛔ **Deletes an arrangement that is not on the timeline**, with everything
/// parked in it — one undo step brings it all back.
///
/// # Errors
/// [`ArrangementError::NotFound`] or [`ArrangementError::IsCurrent`].
pub fn remove(project: &Project, id: ArrangementId) -> Result<Gesture, ArrangementError> {
    let found = find(project, id).ok_or(ArrangementError::NotFound)?;
    if found.current {
        return Err(ArrangementError::IsCurrent);
    }
    Ok((
        OpKind::EditArrangements,
        vec![Edit::new(
            Target::Arrangement { id },
            Value::Arrangement(Box::new(found.clone())),
            Value::Absent,
        )],
    ))
}

/// ⛔⛔ **MERGES ONE ARRANGEMENT INTO THE ONE ON THE TIMELINE** — FL's merge,
/// by function: every clip of `from` copied onto the timeline where it sits
/// (a new id each, the same material), and its markers added where none
/// stands on that tick. ONE operation, one undo step, in the arrangement it
/// landed in. ⚠ `from` itself is left as it was.
///
/// # Errors
/// [`ArrangementError::NotFound`] or [`ArrangementError::IsCurrent`].
pub fn merge_into_current(
    project: &Project,
    from: ArrangementId,
) -> Result<Gesture, ArrangementError> {
    let source = find(project, from).ok_or(ArrangementError::NotFound)?;
    if source.current {
        return Err(ArrangementError::IsCurrent);
    }
    let mut edits: Vec<Edit> = source
        .clips
        .iter()
        .filter(|clip| can_stand(project, clip))
        .cloned()
        .map(fresh)
        .map(|clip| {
            Edit::new(
                Target::Clip { id: clip.id },
                Value::Absent,
                Value::Clip(Box::new(clip)),
            )
        })
        .collect();
    let mut markers = project.markers().to_vec();
    let mut grew = false;
    for marker in &source.markers {
        if !markers.iter().any(|held| held.tick == marker.tick) {
            markers.push(marker.clone());
            grew = true;
        }
    }
    if grew {
        markers.sort_by_key(|marker| marker.tick);
        edits.push(Edit::new(
            Target::ProjectField {
                field: ProjectField::Markers,
            },
            Value::Markers(project.markers().to_vec()),
            Value::Markers(markers),
        ));
    }
    Ok((OpKind::MergeArrangements, edits))
}
