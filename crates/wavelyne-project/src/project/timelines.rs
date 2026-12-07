//! ⛔⛔ **THE ARRANGEMENTS AND THE LAUNCHER'S SCENES, INSIDE `apply`** —
//! TASK-437S. The reads, writes and checks of [`Target::Arrangement`],
//! [`Target::ArrangementName`] and [`ProjectField::Scenes`], kept here beside
//! the project so `project.rs` carries only the one line each arm needs. See
//! [`crate::arrangements`] for the model.
//!
//! ⚠ A child of `project`, as `whole.rs` is, so it can see the private fields
//! — and so every rule here is one `Staged::check` and `Project::validate`
//! both run.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    check_name, ApplyError, ClipIndex, Project, Scene, Staged, MAX_FOLLOW_BARS, MAX_TRACK_ORDER,
    MIN_FOLLOW_BARS,
};
use crate::arrangements::{
    Arrangement, MAX_ARRANGEMENTS, MAX_ARRANGEMENT_CLIPS, MAX_ARRANGEMENT_MARKERS,
};
use crate::clip::Clip;
use crate::id::{ArrangementId, ClipId, TrackId};
use crate::op::{Target, Value};

/// ⛔ **The most scenes one launcher may hold.** A bound against an untrusted
/// file or peer — a row of the launcher grid each.
pub const MAX_SCENES: usize = 256;

impl Project {
    /// ⛔ **Every arrangement**, in the order they were made — TASK-437S. ⚠
    /// Empty for a project that has only ever had one.
    #[must_use]
    pub fn arrangements(&self) -> &[Arrangement] {
        &self.arrangements
    }

    /// ⛔ **Every clip on the timeline** — the current arrangement's.
    pub fn all_clips(&self) -> impl Iterator<Item = &Clip> {
        self.clips.values()
    }

    /// ⛔ The parked clips' share of the index — what `reindex` adds: a
    /// parked clip still plays its material (CRPA12's rule, across
    /// arrangements).
    pub(super) fn index_parked(&self, index: &mut ClipIndex) {
        for clip in self.arrangements.iter().flat_map(|each| &each.clips) {
            index.count_sources(clip);
        }
    }

    /// What stands at [`Target::Arrangement`].
    pub(super) fn read_arrangement(&self, id: ArrangementId) -> Value {
        self.arrangements
            .iter()
            .find(|each| each.id == id)
            .map_or(Value::Absent, |each| {
                Value::Arrangement(Box::new(each.clone()))
            })
    }

    /// What stands at [`Target::ArrangementName`].
    pub(super) fn read_arrangement_name(&self, id: ArrangementId) -> Value {
        self.arrangements
            .iter()
            .find(|each| each.id == id)
            .map_or(Value::Absent, |each| Value::Text(each.name.clone()))
    }

    /// ⛔ **Writes or removes one arrangement**, keeping the index's counts of
    /// what its parked clips play in step. ⚠ Appended: the picker lists them
    /// in the order they were made.
    pub(super) fn write_arrangement(&mut self, id: ArrangementId, after: &Value) -> Value {
        let incoming = match after {
            Value::Arrangement(entry) => Some((**entry).clone()),
            _ => None,
        };
        if let Some(entry) = &incoming {
            for clip in &entry.clips {
                self.index.count_sources(clip);
            }
        }
        let at = self.arrangements.iter().position(|each| each.id == id);
        let displaced = match (incoming, at) {
            (Some(entry), Some(index)) => {
                Some(std::mem::replace(&mut self.arrangements[index], entry))
            }
            (Some(entry), None) => {
                self.arrangements.push(entry);
                None
            }
            (None, Some(index)) => Some(self.arrangements.remove(index)),
            (None, None) => None,
        };
        displaced.map_or(Value::Absent, |was| {
            for clip in &was.clips {
                self.index.release_sources(clip);
            }
            Value::Arrangement(Box::new(was))
        })
    }

    /// ⛔ **Renames one arrangement** and nothing else of it.
    pub(super) fn write_arrangement_name(&mut self, id: ArrangementId, after: &Value) -> Value {
        let Some(entry) = self.arrangements.iter_mut().find(|each| each.id == id) else {
            return Value::Absent;
        };
        let previous = entry.name.clone();
        if let Some(name) = after.as_text() {
            name.clone_into(&mut entry.name);
        }
        Value::Text(previous)
    }

    /// ⛔ **The arrangements, held to the rules an edit of one is** — for
    /// `Project::validate`: each one checked as its edit is, at most one on the
    /// timeline, and the list inside its bound.
    pub(super) fn validate_arrangements(&self) -> Result<(), ApplyError> {
        if self.arrangements.len() > MAX_ARRANGEMENTS {
            return Err(ApplyError::OutOfRange {
                what: "the arrangements".to_owned(),
                detail: format!("a session holds at most {MAX_ARRANGEMENTS}"),
            });
        }
        let mut ids = BTreeSet::new();
        let mut on = 0;
        let view = Staged::new(self);
        for entry in &self.arrangements {
            if !ids.insert(entry.id) {
                return Err(ApplyError::OutOfRange {
                    what: "the arrangements".to_owned(),
                    detail: format!("{} is listed twice", entry.id),
                });
            }
            on += usize::from(entry.current);
            view.check_entry(entry)?;
        }
        if on > 1 {
            return Err(ApplyError::OutOfRange {
                what: "the arrangements".to_owned(),
                detail: "more than one is on the timeline".to_owned(),
            });
        }
        Ok(())
    }

    /// ⛔ **The launcher's scenes**, as [`check_scenes`] holds an edit of them.
    pub(super) fn validate_scenes(&self) -> Result<(), ApplyError> {
        check_scenes(&self.scenes)
    }

    /// ⛔⛔ **A COPY TO PERFORM: THE SONG, WITH THESE TRACKS PLAYING THESE
    /// CLIPS INSTEAD** — TASK-437S, the clip launcher (`wavelyne_app::launch`).
    ///
    /// ⛔ **Never written into anything**, as pattern mode's copy is not
    /// (`Self::listening_copy`): no log, no undo, nothing a room sends or a
    /// save reads. It is a `Project` so the playback worker, the note planner,
    /// the transport's loop, the automation pass and the lookahead read a
    /// performance through the one API they read the song through.
    ///
    /// - **Every track is the song's, with its automation and comp** — the
    ///   launcher plays over the song's timeline, so its curves play — and its
    ///   chain without any device's own data ([`crate::track::Track::to_listen`]'s
    ///   reason: the devices that sound are built from the song, R5A-5).
    /// - **The clips are the song's**, except on every track `overrides` names,
    ///   which plays exactly the clips it is given (an empty list: silence).
    ///   ⚠ A given clip whose track is not here, or whose material is not in
    ///   the project, is dropped — the S1 rule: a reference to what is gone
    ///   plays nothing.
    /// - The header — tempo, metre, loop, markers, length, settings — is the
    ///   song's.
    /// - ⛔ **A comp `comps` names replaces the track's** (TASK-437S's second
    ///   round): a launched track's comp, cut where it is launched and carrying
    ///   each launched copy's own choices, so a comped clip plays its comp as
    ///   the timeline does. ⚠ Held sorted and apart by the caller.
    #[must_use]
    pub fn performance_copy(
        &self,
        overrides: &BTreeMap<TrackId, Vec<Clip>>,
        comps: &BTreeMap<TrackId, Vec<crate::takes::CompRegion>>,
    ) -> Self {
        let mut copy = self.without_history();
        copy.tracks = self
            .tracks
            .iter()
            .map(|(id, track)| {
                let mut heard = track.to_listen();
                heard.automation.clone_from(&track.automation);
                heard.comp.clone_from(comps.get(id).unwrap_or(&track.comp));
                (*id, heard)
            })
            .collect();
        copy.master_chain = self.master_chain.to_listen();
        copy.arrangements = Vec::new();
        copy.branches = Vec::new();
        copy.lyrics = Vec::new();
        copy.battle = None;
        copy.clips
            .retain(|_, clip| !overrides.contains_key(&clip.track_id));
        for clip in overrides.values().flatten() {
            let playable = copy.tracks.contains_key(&clip.track_id)
                && match &clip.content {
                    crate::clip::ClipContent::Midi { source_id, .. } => {
                        self.midi_sources.contains_key(source_id)
                    }
                    crate::clip::ClipContent::Audio { source_id, .. } => {
                        self.audio_sources.contains_key(source_id)
                    }
                    crate::clip::ClipContent::Blank => false,
                };
            if playable {
                copy.clips.insert(clip.id, clip.clone());
            }
        }
        copy.reindex();
        copy
    }
}

impl Staged<'_> {
    /// Whether an arrangement is in the list once the edits before this one
    /// land, and whether it is the current one: `Some(current)`, or `None`.
    fn staged_arrangement(&self, id: ArrangementId) -> Option<bool> {
        match self.arrangements.get(&id) {
            Some(staged) => *staged,
            None => self
                .project
                .arrangements
                .iter()
                .find(|each| each.id == id)
                .map(|each| each.current),
        }
    }

    /// How many arrangements the list holds once the edits before this one
    /// land.
    fn staged_arrangement_count(&self) -> usize {
        let real = self.project.arrangements.len();
        self.arrangements.iter().fold(real, |count, (id, staged)| {
            let was = self.project.arrangements.iter().any(|each| each.id == *id);
            match (was, staged.is_some()) {
                (false, true) => count + 1,
                (true, false) => count.saturating_sub(1),
                _ => count,
            }
        })
    }

    /// ⛔ **Whether another arrangement is on the timeline** once the edits
    /// before this one land.
    fn another_is_current(&self, id: ArrangementId) -> bool {
        let staged = self
            .arrangements
            .iter()
            .any(|(other, current)| *other != id && *current == Some(true));
        staged
            || self.project.arrangements.iter().any(|each| {
                each.id != id && each.current && !self.arrangements.contains_key(&each.id)
            })
    }

    /// ⛔ **One arrangement's own value**: its name, its bounds, and every
    /// parked clip held to a clip's rules — except that its track may be gone
    /// (see `crate::arrangements`' module note).
    fn check_entry(&self, entry: &Arrangement) -> Result<(), ApplyError> {
        check_name(&entry.name)?;
        if entry.clips.len() > MAX_ARRANGEMENT_CLIPS
            || entry.markers.len() > MAX_ARRANGEMENT_MARKERS
        {
            return Err(ApplyError::OutOfRange {
                what: "an arrangement".to_owned(),
                detail: format!(
                    "{} clips and {} markers, and one holds at most {MAX_ARRANGEMENT_CLIPS} and \
                     {MAX_ARRANGEMENT_MARKERS}",
                    entry.clips.len(),
                    entry.markers.len()
                ),
            });
        }
        let mut ids: BTreeSet<ClipId> = BTreeSet::new();
        for clip in &entry.clips {
            if !ids.insert(clip.id) {
                return Err(ApplyError::OutOfRange {
                    what: "an arrangement".to_owned(),
                    detail: format!("clip {} is in it twice", clip.id),
                });
            }
            self.check_clip_body(clip)?;
        }
        for marker in &entry.markers {
            check_name(&marker.name)?;
        }
        Ok(())
    }

    /// ⛔ **A whole arrangement written** — [`Self::check_entry`], the id it is
    /// filed under, the list's bound, and at most one on the timeline.
    pub(super) fn check_arrangement(
        &self,
        id: ArrangementId,
        entry: &Arrangement,
    ) -> Result<(), ApplyError> {
        super::check_identity(id, entry.id, "arrangement")?;
        if self.staged_arrangement(id).is_none()
            && self.staged_arrangement_count() >= MAX_ARRANGEMENTS
        {
            return Err(ApplyError::OutOfRange {
                what: "the arrangements".to_owned(),
                detail: format!("a session holds at most {MAX_ARRANGEMENTS}"),
            });
        }
        if entry.current && self.another_is_current(id) {
            return Err(ApplyError::OutOfRange {
                what: "the arrangements".to_owned(),
                detail: "another one is on the timeline: switch, rather than put two there"
                    .to_owned(),
            });
        }
        self.check_entry(entry)
    }

    /// ⛔ **The one on the timeline is never deleted** — its clips are the
    /// project's, and nothing would be left to draw. A switch comes first.
    pub(super) fn check_arrangement_removal(&self, id: ArrangementId) -> Result<(), ApplyError> {
        if self.staged_arrangement(id) == Some(true) {
            return Err(ApplyError::OutOfRange {
                what: "an arrangement".to_owned(),
                detail: "the one on the timeline cannot be deleted; switch to another first"
                    .to_owned(),
            });
        }
        Ok(())
    }

    /// ⛔ A rename lands on an arrangement that is there, and is a name.
    pub(super) fn check_arrangement_name(
        &self,
        id: ArrangementId,
        name: &str,
    ) -> Result<(), ApplyError> {
        if self.staged_arrangement(id).is_none() {
            return Err(ApplyError::NoSuchTarget(format!("arrangement {id}")));
        }
        check_name(name)
    }

    /// Stages an arrangement's presence for the edits after this one.
    pub(super) fn absorb_arrangement(&mut self, id: ArrangementId, after: &Value) {
        let staged = match after {
            Value::Arrangement(entry) => Some(entry.current),
            _ => None,
        };
        self.arrangements.insert(id, staged);
    }

    /// ⛔ **Whether this operation is a switch** — an arrangement put on the
    /// timeline. Its clip edits park and unpark, and change no clip: a lock
    /// does not refuse them (TASK-393A guards a track's material, and a switch
    /// leaves every clip exactly as it was in the arrangement it belongs to).
    pub(super) fn switches(edits: &[crate::op::Edit]) -> bool {
        edits.iter().any(|edit| {
            matches!(
                (&edit.target, &edit.after),
                (Target::Arrangement { .. }, Value::Arrangement(entry)) if entry.current
            )
        })
    }
}

/// ⛔ **The launcher's scenes, held to their bounds** — a name each, a slot per
/// track at most, and no more than [`MAX_SCENES`]. ⚠ A slot naming a track or
/// a clip that is gone is inert, not damage — the rack's rule (S1): it draws
/// empty and launches nothing.
pub(super) fn check_scenes(scenes: &[Scene]) -> Result<(), ApplyError> {
    if scenes.len() > MAX_SCENES {
        return Err(ApplyError::OutOfRange {
            what: "the scenes".to_owned(),
            detail: format!("a launcher holds at most {MAX_SCENES}"),
        });
    }
    for scene in scenes {
        check_name(&scene.name)?;
        if scene.slots.len() > MAX_TRACK_ORDER {
            return Err(ApplyError::OutOfRange {
                what: "a scene".to_owned(),
                detail: format!("a scene holds at most {MAX_TRACK_ORDER} slots"),
            });
        }
        let mut tracks = BTreeSet::new();
        if !scene.slots.iter().all(|(track, _)| tracks.insert(*track)) {
            return Err(ApplyError::OutOfRange {
                what: "a scene".to_owned(),
                detail: "it has two slots for one track".to_owned(),
            });
        }
        // ⛔ TASK-437S: a follow action waits one bar at least, 64 at most.
        if !(MIN_FOLLOW_BARS..=MAX_FOLLOW_BARS).contains(&scene.follow_bars) {
            return Err(ApplyError::OutOfRange {
                what: "a scene".to_owned(),
                detail: format!(
                    "its follow action waits {} bars, and one waits {MIN_FOLLOW_BARS} to \
                     {MAX_FOLLOW_BARS}",
                    scene.follow_bars
                ),
            });
        }
    }
    Ok(())
}

/// ⛔ **A scene's follow bars, held inside their bounds** — for an opened
/// file (`Project::repaired`): answers whether any moved.
pub(super) fn clamp_follow_bars(scenes: &mut [Scene]) -> bool {
    let mut moved = false;
    for scene in scenes {
        let held = scene.follow_bars.clamp(MIN_FOLLOW_BARS, MAX_FOLLOW_BARS);
        moved |= held != scene.follow_bars;
        scene.follow_bars = held;
    }
    moved
}
