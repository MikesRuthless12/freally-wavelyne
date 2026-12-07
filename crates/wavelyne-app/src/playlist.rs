//! ⛔⛔ **FL STUDIO'S PLAYLIST, BY FUNCTION: THE OPERATIONS THE ARRANGEMENT DID NOT HAVE** —
//! TASK-437S (the owner, 2026-11-04: *build them all now*). Each is ONE operation, so one undo:
//!
//! - [`merge_patterns`] — the selected pattern clips of one track become one new pattern, placed
//!   where they were (FL's *merge pattern clips*);
//! - [`stretch_clip`] — an audio clip's edge, dragged, fits its material to the new length
//!   through the warp (FL's stretch mode; TASK-055A's modes, TASK-413's renditions);
//! - [`clone_track`], [`auto_name_track`], [`move_track`] — a track copied with its device chain
//!   and its clips, named after its first clip, moved up or down past its neighbour;
//! - [`chop_points`] — where a clip is cut by the audio editor's transient detector, or by the
//!   file's own regions (`wavelyne_explorer::regions`); ⚠ a file read, so it answers the cuts
//!   and the page sends them as one `cut`;
//! - [`overview`] — the whole song's clips, coarsely, for the zoom bar's mini preview.
//!
//! ⚠ Beat-random chopping (shuffling the pieces) composes for you, so it is MIDI Master's, never
//! here.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::automation::AutomationTarget;
use wavelyne_project::clip::{Clip, ClipContent, StretchMode, WarpMarker};
use wavelyne_project::cut::CutAt;
use wavelyne_project::id::{ClipId, DeviceId, NoteId, TrackId};
use wavelyne_project::op::{OpKind, Target, Value};
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::ClipGroup;
use wavelyne_project::source::{MidiSource, Note};
use wavelyne_project::Project;

use crate::arrangement::{clip_id, track_id, EditError};

/// ⚠ The most pieces one chop makes of one clip: past this it is noise, not a chop.
pub const MAX_CHOP_PIECES: usize = 256;

/// ⚠ How many cells the zoom bar's preview divides the song into: a bound on what one read
/// costs, whatever the song holds, and finer than any zoom bar is wide.
pub const OVERVIEW_CELLS: u64 = 1_024;

/// ⛔⛔ **MERGE: THE SELECTED PATTERN CLIPS OF ONE TRACK, ONE NEW PATTERN** — FL's *merge pattern
/// clips*. Every note each clip plays (its trim, its repeats, its transposition baked in) goes
/// into one new pattern spanning them all, placed at the first one's start; the originals go.
///
/// # Errors
/// Fewer than two clips, a clip that holds no notes, or clips on more than one track.
pub fn merge_patterns(project: &Project, clips: &[String]) -> Result<Gesture, EditError> {
    if clips.len() < 2 {
        return Err("merging takes two pattern clips or more".to_owned());
    }
    let mut found: Vec<&Clip> = Vec::with_capacity(clips.len());
    for text in clips {
        let clip = project
            .clip(clip_id(text)?)
            .ok_or_else(|| "there is no such clip".to_owned())?;
        if clip.content.midi_source().is_none() {
            return Err("only pattern clips merge into a pattern".to_owned());
        }
        found.push(clip);
    }
    let track = found[0].track_id;
    if found.iter().any(|clip| clip.track_id != track) {
        return Err("the clips to merge have to be on one track".to_owned());
    }
    let start = found.iter().map(|clip| clip.start_tick).min().unwrap_or(0);
    let end = found
        .iter()
        .map(|clip| clip.start_tick.saturating_add(clip.length_ticks))
        .max()
        .unwrap_or(start);
    let length = end.saturating_sub(start).max(1);
    let mut source = MidiSource::empty(format!("{} merged", found[0].name), length);
    for clip in &found {
        // ⚠ The note as the PATTERN holds it, the placement's transposition baked in — never the
        // drum map's piece, which the track still applies to the merged pattern as it plays.
        let transpose = i16::from(clip.content.transpose_semis());
        for placed in crate::clipwindow::notes_in_window(project, clip) {
            let id = NoteId::new();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pitch = (i16::from(placed.note.pitch) + transpose).clamp(0, 127) as u8;
            source.notes.insert(
                id,
                Note {
                    id,
                    start_tick: placed.on_tick.saturating_sub(start),
                    length_ticks: placed.off_tick.saturating_sub(placed.on_tick).max(1),
                    pitch,
                    ..placed.note.clone()
                },
            );
        }
    }
    let source_id = source.id;
    let name = source.name.clone();
    let gone: Vec<ClipId> = found.iter().map(|clip| clip.id).collect();
    // ⚠ The pattern first, then the clip that points at it — see `PlacePattern`.
    let mut edits = ops::add_midi_source(source).1;
    edits.extend(ops::remove_clips_from(project, &gone).1);
    edits.extend(ops::place_pattern(track, source_id, start, length, name).1);
    Ok((OpKind::AddClip, edits))
}

/// ⛔⛔ **STRETCH: AN AUDIO CLIP FITTED TO A NEW SPAN** — the material it plays now, tied by two
/// warp marks to `[start_tick, start_tick + length_ticks)`, in the *Stretch* mode (its pitch
/// kept) unless it already repitches.
///
/// # Errors
/// Not an audio clip, a reversed or repeating one, no length, or a stretch past the warp's
/// range (four times either way).
pub fn stretch_clip(
    project: &Project,
    clip: &str,
    start_tick: u64,
    length_ticks: u64,
) -> Result<Gesture, EditError> {
    let id = clip_id(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    let ClipContent::Audio {
        source_id,
        reversed,
        ..
    } = found.content
    else {
        return Err(
            "only an audio clip stretches; a pattern's notes are stretched in the piano roll"
                .to_owned(),
        );
    };
    if reversed || found.loop_enabled {
        return Err(
            "a reversed or repeating clip plays at its own rate, so it cannot be stretched"
                .to_owned(),
        );
    }
    if length_ticks == 0 {
        return Err("that span has no length".to_owned());
    }
    let source = project
        .audio_source(source_id)
        .ok_or_else(|| "that recording is not where it was".to_owned())?;
    let rate = source.sample_rate;
    // ⛔ What it plays NOW — from where its material starts, for as long as it plays it at its
    // own rate (a clip stretched once before is stretched again from what it plays).
    let from = crate::clipwindow::source_start_of(project, found, rate);
    let played = frames_played(project, found, rate);
    if played == 0 || rate == 0 {
        return Err("that clip plays nothing to stretch".to_owned());
    }
    let map = project.tempo_map();
    let seconds =
        wavelyne_project::timeline::seconds_at(start_tick + length_ticks, project.ppq(), map)
            - wavelyne_project::timeline::seconds_at(start_tick, project.ppq(), map);
    #[allow(clippy::cast_precision_loss)]
    let ratio = played as f64 / f64::from(rate) / seconds;
    if !ratio.is_finite() || !crate::clipwindow::REPITCH_RANGE.contains(&ratio) {
        return Err("a stretch goes at most four times as long, or a quarter as long".to_owned());
    }
    let mut fresh = found.clone();
    fresh.start_tick = start_tick;
    fresh.length_ticks = length_ticks;
    fresh.content_offset_ticks = 0;
    // ⚠ The fades kept, and held inside the new length.
    fresh.fade_in.length_ticks = fresh.fade_in.length_ticks.min(length_ticks);
    fresh.fade_out.length_ticks = fresh
        .fade_out
        .length_ticks
        .min(length_ticks.saturating_sub(fresh.fade_in.length_ticks));
    if let ClipContent::Audio {
        ref mut source_start_frame,
        ref mut warp_markers,
        ref mut stretch,
        ..
    } = fresh.content
    {
        *source_start_frame = from;
        *warp_markers = vec![
            WarpMarker {
                source_frame: from,
                tick: start_tick,
            },
            WarpMarker {
                source_frame: from.saturating_add(played),
                tick: start_tick.saturating_add(length_ticks),
            },
        ];
        // ⛔ Its pitch kept, unless the producer chose to repitch it.
        if *stretch == StretchMode::Off {
            *stretch = StretchMode::Stretch;
        }
    }
    Ok((
        OpKind::TrimClip,
        vec![ops::edit(Target::Clip { id }, Value::Clip(Box::new(fresh)))],
    ))
}

/// ⛔ **How many of its file's frames an audio clip plays over its span**, at `rate` (the file's
/// own) — its span's frames through its warp. What a stretch refits and an audition reads.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub(crate) fn frames_played(project: &Project, clip: &Clip, rate: u32) -> u64 {
    let span = crate::clipwindow::frames_between(project, clip.start_tick, clip.end_tick(), rate);
    (span as f64 * crate::clipwindow::warp_rate(project, clip, rate)).round() as u64
}

/// ⛔⛔ **CLONE: A TRACK, ITS DEVICE CHAIN AND ITS CLIPS, RIGHT UNDER IT** — every device a new
/// one (its own id, its automation following it), every clip a copy (a pattern clip a linked
/// placement), named as a copy; ⚠ not armed, soloed, frozen or locked.
///
/// # Errors
/// There is no such track.
pub fn clone_track(project: &Project, track: &str) -> Result<Gesture, EditError> {
    let id = track_id(track)?;
    let found = project
        .track(id)
        .ok_or_else(|| "there is no such track".to_owned())?;
    let mut fresh = found.clone();
    fresh.id = TrackId::new();
    fresh.name = clone_name(project, &found.name);
    fresh.armed = false;
    fresh.soloed = false;
    fresh.frozen = false;
    fresh.locked = false;
    // ⛔ Every device a new one — two tracks sharing a device id would be one plugin instance
    // answering to both — and the automation on a device follows it to its new id.
    let mut renamed: BTreeMap<DeviceId, DeviceId> = BTreeMap::new();
    for device in &mut fresh.chain.devices {
        let new = DeviceId::new();
        renamed.insert(device.id, new);
        device.id = new;
    }
    for lane in &mut fresh.automation {
        if let AutomationTarget::Device { device, .. } = &mut lane.target {
            if let Some(new) = renamed.get(device) {
                *device = *new;
            }
        }
    }
    let new_id = fresh.id;
    let mut edits = ops::add_track(fresh).1;
    for clip in project.clips_on(id) {
        edits.extend(
            ops::add_clip(Clip {
                id: ClipId::new(),
                track_id: new_id,
                ..clip.clone()
            })
            .1,
        );
    }
    // ⚠ Right under the original, not at the bottom of a long session.
    let mut order: Vec<TrackId> = project.tracks().iter().map(|each| each.id).collect();
    let at = order
        .iter()
        .position(|each| *each == id)
        .map_or(order.len(), |at| at + 1);
    order.insert(at, new_id);
    edits.extend(ops::reorder_tracks(order).1);
    Ok((OpKind::AddTrack, edits))
}

/// ⚠ A copy's name: the next free number — *Keys* becomes *Keys 2*, *Keys 2* becomes *Keys 3*.
fn clone_name(project: &Project, name: &str) -> String {
    let (stem, number) = match name.rsplit_once(' ') {
        Some((stem, digits)) if !stem.is_empty() => digits
            .parse::<u32>()
            .map_or((name, 1), |number| (stem, number)),
        _ => (name, 1),
    };
    let taken = |candidate: &str| project.tracks().iter().any(|each| each.name == candidate);
    // ⛔ R2-10 (488.2): closed at `u32::MAX` — an open range from there overflows on its first
    // step (a panic wherever overflow is checked) for a name ending in the largest number.
    (number.saturating_add(1)..=u32::MAX)
        .take(1_000)
        .map(|next| format!("{stem} {next}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| format!("{name} copy"))
}

/// ⛔ **AUTO-NAME: A TRACK NAMED AFTER ITS FIRST CLIP.**
///
/// # Errors
/// There is no such track, or nothing on it to name it after.
pub fn auto_name_track(project: &Project, track: &str) -> Result<Gesture, EditError> {
    let id = track_id(track)?;
    if project.track(id).is_none() {
        return Err("there is no such track".to_owned());
    }
    let first = project
        .clips_on(id)
        .into_iter()
        .filter(|clip| !clip.name.trim().is_empty())
        .min_by_key(|clip| (clip.start_tick, clip.take_lane))
        .ok_or_else(|| "there are no clips on that track to name it after".to_owned())?;
    Ok(ops::rename_track(id, first.name.clone()))
}

/// ⛔ **MOVE UP OR DOWN: A TRACK PAST THE NEIGHBOUR IN ITS GROUP** (`step` −1 up, +1 down) —
/// a group track with its members, as one block.
///
/// # Errors
/// There is no such track, or no neighbour that way.
pub fn move_track(project: &Project, track: &str, step: i32) -> Result<Gesture, EditError> {
    let id = track_id(track)?;
    let found = project
        .track(id)
        .ok_or_else(|| "there is no such track".to_owned())?;
    let order: Vec<TrackId> = project.tracks().iter().map(|each| each.id).collect();
    let at = order
        .iter()
        .position(|each| *each == id)
        .ok_or_else(|| "there is no such track".to_owned())?;
    // ⚠ A track and the members under it, as drawn: they move as one.
    let block = |from: usize| -> std::ops::Range<usize> {
        let head = order[from];
        let mut end = from + 1;
        while end < order.len() && is_under(project, order[end], head) {
            end += 1;
        }
        from..end
    };
    let sibling = |each: &usize| {
        project
            .track(order[*each])
            .is_some_and(|other| other.parent_id == found.parent_id)
    };
    let mine = block(at);
    let theirs = if step < 0 {
        (0..at).rev().find(sibling)
    } else {
        (mine.end..order.len()).find(sibling)
    }
    .map(block)
    .ok_or_else(|| {
        if step < 0 {
            "it is already the top track there".to_owned()
        } else {
            "it is already the bottom track there".to_owned()
        }
    })?;
    let (first, second) = if step < 0 {
        (theirs, mine)
    } else {
        (mine, theirs)
    };
    let mut next = Vec::with_capacity(order.len());
    next.extend_from_slice(&order[..first.start]);
    next.extend_from_slice(&order[second.clone()]);
    next.extend_from_slice(&order[first.end..second.start]);
    next.extend_from_slice(&order[first]);
    next.extend_from_slice(&order[second.end..]);
    Ok(ops::reorder_tracks(next))
}

/// Whether `track` sits inside `group`, at any depth. ⚠ Bounded against a cyclic file.
fn is_under(project: &Project, track: TrackId, group: TrackId) -> bool {
    let mut at = project.track(track).and_then(|each| each.parent_id);
    for _ in 0..64 {
        match at {
            Some(parent) if parent == group => return true,
            Some(parent) => at = project.track(parent).and_then(|each| each.parent_id),
            None => return false,
        }
    }
    false
}

/// ⛔⛔ **GROUP: CLIPS THAT MOVE, MUTE AND DELETE AS ONE** — FL's *group*, by function. A new
/// group of `clips` (two or more), each leaving any group it was in; one edit.
///
/// # Errors
/// Fewer than two clips, or one that is not in the project.
pub fn group_clips(project: &Project, clips: &[String]) -> Result<Gesture, EditError> {
    let chosen = known_clips(project, clips)?;
    if chosen.len() < 2 {
        return Err("a group takes two clips or more".to_owned());
    }
    let taken: BTreeSet<ClipId> = chosen.iter().copied().collect();
    let mut groups = groups_left(project, &taken);
    groups.push(ClipGroup { clips: chosen });
    Ok(ops::set_clip_groups(groups))
}

/// ⛔ **UNGROUP** — every group one of `clips` is in, undone; one edit.
///
/// # Errors
/// None of them is in a group, or one is not in the project.
pub fn ungroup_clips(project: &Project, clips: &[String]) -> Result<Gesture, EditError> {
    let chosen: BTreeSet<ClipId> = known_clips(project, clips)?.into_iter().collect();
    let grouped = project
        .clip_groups()
        .iter()
        .any(|group| group.clips.iter().any(|clip| chosen.contains(clip)));
    if !grouped {
        return Err("none of those clips is in a group".to_owned());
    }
    // ⚠ Every group one of them is in goes whole, as FL's *ungroup* does.
    let groups = project
        .clip_groups()
        .iter()
        .filter(|group| !group.clips.iter().any(|clip| chosen.contains(clip)))
        .cloned()
        .collect::<Vec<_>>();
    Ok(ops::set_clip_groups(pruned(project, groups)))
}

/// The clips named, each one in the project, in order and once.
fn known_clips(project: &Project, clips: &[String]) -> Result<Vec<ClipId>, EditError> {
    let mut seen = BTreeSet::new();
    let mut known = Vec::new();
    for text in clips {
        let id = clip_id(text)?;
        if project.clip(id).is_none() {
            return Err("there is no such clip".to_owned());
        }
        if seen.insert(id) {
            known.push(id);
        }
    }
    Ok(known)
}

/// ⚠ The groups as they stand with `taken` out of them — and a group left with one clip, or
/// none, is no group.
fn groups_left(project: &Project, taken: &BTreeSet<ClipId>) -> Vec<ClipGroup> {
    let groups = project
        .clip_groups()
        .iter()
        .map(|group| ClipGroup {
            clips: group
                .clips
                .iter()
                .copied()
                .filter(|clip| !taken.contains(clip))
                .collect(),
        })
        .collect();
    pruned(project, groups)
}

/// ⚠ Clips deleted since taken out, and groups of fewer than two dropped.
///
/// ⛔ R2-1 (488.2): a clip another arrangement holds parked is not deleted — it is looked for
/// anywhere in the project (`arrangements::find_clip`), never on the timeline alone, or a group
/// made in one arrangement dropped every other arrangement's groups.
fn pruned(project: &Project, groups: Vec<ClipGroup>) -> Vec<ClipGroup> {
    groups
        .into_iter()
        .map(|group| ClipGroup {
            clips: group
                .clips
                .into_iter()
                .filter(|clip| wavelyne_project::arrangements::find_clip(project, *clip).is_some())
                .collect(),
        })
        .filter(|group| group.clips.len() > 1)
        .collect()
}

/// What a chop cuts at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ChopBy {
    /// The hits the audio editor's detector finds.
    Transients,
    /// The file's own cue points and regions.
    Regions,
}

/// ⛔⛔ **WHERE A CHOP CUTS** — each audio clip's transients, or its file's regions, as ticks
/// strictly inside it. ⚠ A pattern, a blank or a reversed clip has none.
///
/// # Errors
/// A clip id that is not one.
pub fn chop_points(
    project: &Project,
    clips: &[String],
    by: ChopBy,
) -> Result<Vec<CutAt>, EditError> {
    let mut cuts = Vec::new();
    let mut audio = 0_usize;
    for text in clips {
        let id = clip_id(text)?;
        let clip = project
            .clip(id)
            .ok_or_else(|| "there is no such clip".to_owned())?;
        let ClipContent::Audio {
            source_id,
            reversed,
            ..
        } = clip.content
        else {
            continue;
        };
        // ⚠ A reversed clip walks its file backwards; its hits would land mirrored.
        if reversed {
            continue;
        }
        let Some(source) = project.audio_source(source_id) else {
            continue;
        };
        let rate = source.sample_rate;
        if rate == 0 {
            continue;
        }
        audio += 1;
        // ⚠ In the file's frames from where the clip's material starts.
        let frames: Vec<u64> = match by {
            ChopBy::Transients => crate::editor::transients(project, text)?,
            ChopBy::Regions => {
                let Some(path) = source.path.as_ref() else {
                    continue;
                };
                let from = crate::clipwindow::source_start_of(project, clip, rate);
                wavelyne_explorer::regions::cues(path)
                    .map_err(|_| "that recording could not be read".to_owned())?
                    .into_iter()
                    .flat_map(|cue| {
                        let end = (cue.length > 0).then(|| cue.frame.saturating_add(cue.length));
                        std::iter::once(cue.frame).chain(end)
                    })
                    .filter(|frame| *frame > from)
                    .map(|frame| frame - from)
                    .collect()
            }
        };
        let ratio = crate::clipwindow::warp_rate(project, clip, rate);
        let origin = project.seconds_at(clip.start_tick);
        let end = clip.start_tick.saturating_add(clip.length_ticks);
        let mut ticks: Vec<u64> = frames
            .into_iter()
            .map(|frame| {
                #[allow(clippy::cast_precision_loss)]
                let seconds = frame as f64 / (f64::from(rate) * ratio);
                wavelyne_project::timeline::tick_at(
                    origin + seconds,
                    project.ppq(),
                    project.tempo_map(),
                )
            })
            .filter(|tick| *tick > clip.start_tick && *tick < end)
            .collect();
        ticks.sort_unstable();
        ticks.dedup();
        ticks.truncate(MAX_CHOP_PIECES);
        cuts.extend(ticks.into_iter().map(|tick| CutAt {
            clip: id,
            tick,
            crossfade_ms: 0,
        }));
    }
    if audio == 0 {
        return Err(
            "only an audio clip is chopped at its transients or its file's regions".to_owned(),
        );
    }
    if cuts.is_empty() {
        return Err(match by {
            ChopBy::Transients => "no hits were found in the selected audio".to_owned(),
            ChopBy::Regions => {
                "the selected audio's files hold no regions or cue points".to_owned()
            }
        });
    }
    Ok(cuts)
}

/// ⛔ **THE WHOLE SONG'S CLIPS, COARSELY** — per track, the runs of [`OVERVIEW_CELLS`] cells a
/// clip covers, for the zoom bar's mini preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ArrangementOverview {
    /// Where the song ends, in ticks — the bar's whole width.
    #[ts(type = "number")]
    pub end_tick: u64,
    /// One lane per track, in the order they are drawn.
    pub lanes: Vec<OverviewLane>,
}

/// One track's runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct OverviewLane {
    /// The track.
    pub track: String,
    /// Its colour, `0x00RRGGBB`.
    pub color: u32,
    /// `[from, to)` in ticks, in order.
    #[ts(type = "Array<[number, number]>")]
    pub spans: Vec<(u64, u64)>,
}

/// ⛔ **The overview** — see [`ArrangementOverview`].
#[must_use]
pub fn overview(project: &Project) -> ArrangementOverview {
    let end = project
        .length_ticks()
        .max(project.content_end_tick())
        .max(1);
    let cell = end.div_ceil(OVERVIEW_CELLS).max(1);
    let cells = usize::try_from(end.div_ceil(cell)).unwrap_or(0);
    let lanes = project
        .tracks()
        .iter()
        .map(|track| {
            let mut busy = vec![false; cells];
            for clip in project.clips_on(track.id) {
                let from = usize::try_from(clip.start_tick / cell).unwrap_or(cells);
                let to = usize::try_from(
                    clip.start_tick
                        .saturating_add(clip.length_ticks)
                        .div_ceil(cell),
                )
                .unwrap_or(cells)
                .min(cells);
                for flag in busy.iter_mut().take(to).skip(from) {
                    *flag = true;
                }
            }
            let mut spans = Vec::new();
            let mut at = 0;
            while at < cells {
                if !busy[at] {
                    at += 1;
                    continue;
                }
                let begin = at;
                while at < cells && busy[at] {
                    at += 1;
                }
                spans.push((begin as u64 * cell, (at as u64 * cell).min(end)));
            }
            OverviewLane {
                track: track.id.to_string(),
                color: track.color,
                spans,
            }
        })
        .collect();
    ArrangementOverview {
        end_tick: end,
        lanes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::track::{Track, TrackKind};

    const BAR: u64 = 3_840;

    fn project_with(kind: TrackKind) -> (Project, TrackId) {
        let mut project = Project::new(AuthorId::new(), "Playlist", 0);
        let track = Track::new(kind, "Keys");
        let id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        (project, id)
    }

    fn commit(project: &mut Project, gesture: Gesture, at: i64) {
        project.commit(gesture, at).unwrap().unwrap();
    }

    /// A pattern of `notes` (start, pitch), one beat each, placed at `start`.
    fn placed(
        project: &mut Project,
        track: TrackId,
        start: u64,
        notes: &[(u64, u8)],
        at: i64,
    ) -> ClipId {
        let mut source = MidiSource::empty("Hook", BAR);
        for &(tick, pitch) in notes {
            let note = ops::note(AuthorId::nil(), tick, 960, pitch, 100);
            source.notes.insert(note.id, note);
        }
        let source_id = source.id;
        commit(project, ops::add_midi_source(source), at);
        let (kind, edits) = ops::place_pattern(track, source_id, start, BAR, "Hook");
        let clip = match &edits[0].target {
            Target::Clip { id } => *id,
            _ => unreachable!(),
        };
        commit(project, (kind, edits), at + 1);
        clip
    }

    fn audio_clip(project: &mut Project, track: TrackId, frames: u64) -> ClipId {
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "Vox".to_owned(),
            path: None,
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        commit(
            project,
            ops::import_audio(source, track, BAR, BAR * 2, "Vox"),
            5,
        );
        project.clips_on(track)[0].id
    }

    #[test]
    fn two_pattern_clips_merge_into_one_pattern_in_one_step() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let first = placed(&mut project, track, 0, &[(0, 60)], 2);
        let second = placed(&mut project, track, BAR * 2, &[(960, 64)], 4);
        let before = project.log().len();
        let planned = merge_patterns(&project, &[first.to_string(), second.to_string()]).unwrap();
        commit(&mut project, planned, 6);
        assert_eq!(
            project.log().len(),
            before + 1,
            "⛔ one operation, one undo"
        );
        let clips = project.clips_on(track);
        assert_eq!(clips.len(), 1, "the two became one");
        let merged = clips[0];
        assert_eq!(merged.start_tick, 0);
        assert_eq!(merged.length_ticks, BAR * 3);
        let source = project
            .midi_source(merged.content.midi_source().unwrap())
            .unwrap();
        let mut notes: Vec<(u64, u8)> = source
            .notes
            .values()
            .map(|n| (n.start_tick, n.pitch))
            .collect();
        notes.sort_unstable();
        assert_eq!(notes, vec![(0, 60), (BAR * 2 + 960, 64)]);
    }

    #[test]
    fn a_merge_across_tracks_is_refused() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let other = Track::new(TrackKind::Midi, "Bass");
        let other_id = other.id;
        commit(&mut project, ops::add_track(other), 2);
        let first = placed(&mut project, track, 0, &[(0, 60)], 3);
        let second = placed(&mut project, other_id, 0, &[(0, 40)], 5);
        let refused = merge_patterns(&project, &[first.to_string(), second.to_string()]);
        assert!(refused.expect_err("refused").contains("one track"));
    }

    #[test]
    fn a_stretched_clip_plays_its_material_over_the_new_span() {
        let (mut project, track) = project_with(TrackKind::Audio);
        // ⚠ Two bars at 120 BPM is four seconds: 192 000 frames, all of which it plays.
        let clip = audio_clip(&mut project, track, 192_000);
        let planned = stretch_clip(&project, &clip.to_string(), BAR, BAR * 4).unwrap();
        commit(&mut project, planned, 6);
        let stretched = project.clip(clip).unwrap();
        assert_eq!(
            (stretched.start_tick, stretched.length_ticks),
            (BAR, BAR * 4)
        );
        let ClipContent::Audio {
            stretch,
            warp_markers,
            ..
        } = &stretched.content
        else {
            panic!("still audio");
        };
        assert_eq!(*stretch, StretchMode::Stretch, "its pitch kept");
        assert_eq!(
            warp_markers.as_slice(),
            &[
                WarpMarker {
                    source_frame: 0,
                    tick: BAR
                },
                WarpMarker {
                    source_frame: 192_000,
                    tick: BAR * 5
                },
            ]
        );
        // ⛔ Half speed: the warp's rate is the material over the span.
        let rate = crate::clipwindow::stretch_rate(&project, stretched).unwrap();
        assert!((rate - 0.5).abs() < 1e-6, "{rate}");
    }

    #[test]
    fn a_pattern_and_a_wild_stretch_are_refused() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let pattern = placed(&mut project, track, 0, &[(0, 60)], 2);
        assert!(stretch_clip(&project, &pattern.to_string(), 0, BAR * 2).is_err());
        let (mut project, track) = project_with(TrackKind::Audio);
        let clip = audio_clip(&mut project, track, 192_000);
        let wild = stretch_clip(&project, &clip.to_string(), BAR, BAR * 40);
        assert!(wild.expect_err("refused").contains("four times"));
    }

    #[test]
    fn a_cloned_track_has_its_own_devices_and_copies_of_its_clips() {
        let (mut project, track) = project_with(TrackKind::Midi);
        placed(&mut project, track, 0, &[(0, 60)], 2);
        let mut with_chain = project.track(track).unwrap().clone();
        with_chain
            .chain
            .devices
            .push(wavelyne_project::track::Device {
                id: DeviceId::new(),
                kind: wavelyne_project::track::DeviceKind::Stock {
                    type_id: "factory.grandpiano".to_owned(),
                },
                domain: wavelyne_project::track::Domain::Instrument,
                enabled: true,
                state: Vec::new(),
                params: vec![0.5],
                samples: Vec::new(),
                group: None,
                preset_name: None,
                latency_samples: 0,
            });
        commit(&mut project, ops::replace_track(with_chain), 4);
        let before = project.log().len();
        let planned = clone_track(&project, &track.to_string()).unwrap();
        commit(&mut project, planned, 5);
        assert_eq!(project.log().len(), before + 1, "⛔ one operation");
        let order: Vec<_> = project.tracks().iter().map(|each| each.id).collect();
        assert_eq!(order.len(), 2);
        assert_eq!(
            order[0], track,
            "the original first, the clone right under it"
        );
        let clone = project.track(order[1]).unwrap();
        assert_eq!(clone.name, "Keys 2");
        let original = project.track(track).unwrap();
        assert_eq!(clone.chain.devices.len(), 1);
        assert_ne!(
            clone.chain.devices[0].id, original.chain.devices[0].id,
            "its own device"
        );
        assert_eq!(
            clone.chain.devices[0].params,
            original.chain.devices[0].params
        );
        let copies = project.clips_on(clone.id);
        assert_eq!(copies.len(), 1);
        assert_eq!(
            copies[0].content.midi_source(),
            project.clips_on(track)[0].content.midi_source(),
            "a linked placement of the same pattern"
        );
    }

    /// ⛔ **R2-10 (488.2): A NAME ENDING IN THE LARGEST NUMBER CLONES WITHOUT A PANIC.** ▶ The
    /// next number was counted on an open range from `number + 1`, saturated at `u32::MAX`, whose
    /// first step past it overflowed — a panic in every build with overflow checks, from a track
    /// name a hostile file (or a producer) chose.
    #[test]
    fn a_name_ending_in_the_largest_number_clones_without_a_panic() {
        let (mut project, track) = project_with(TrackKind::Midi);
        for (at, name) in [(2, "Keys 4294967295"), (3, "Keys 4294967294")] {
            commit(&mut project, ops::rename_track(track, name), at);
            let named = clone_name(&project, name);
            assert!(
                !project.tracks().iter().any(|each| each.name == named),
                "a clone's name is one no track has: {named}"
            );
        }
    }

    #[test]
    fn a_track_is_named_after_its_first_clip() {
        let (mut project, track) = project_with(TrackKind::Midi);
        placed(&mut project, track, BAR * 4, &[(0, 60)], 2);
        let planned = auto_name_track(&project, &track.to_string()).unwrap();
        commit(&mut project, planned, 4);
        assert_eq!(project.track(track).unwrap().name, "Hook");
        let (empty, bare) = project_with(TrackKind::Midi);
        assert!(auto_name_track(&empty, &bare.to_string()).is_err());
    }

    #[test]
    fn a_track_moves_down_and_back_up() {
        let (mut project, first) = project_with(TrackKind::Midi);
        let second = Track::new(TrackKind::Midi, "Bass");
        let second_id = second.id;
        commit(&mut project, ops::add_track(second), 2);
        let planned = move_track(&project, &first.to_string(), 1).unwrap();
        commit(&mut project, planned, 3);
        let order: Vec<_> = project.tracks().iter().map(|each| each.id).collect();
        assert_eq!(order, vec![second_id, first]);
        assert!(
            move_track(&project, &first.to_string(), 1).is_err(),
            "nothing below it"
        );
        let planned = move_track(&project, &first.to_string(), -1).unwrap();
        commit(&mut project, planned, 4);
        let order: Vec<_> = project.tracks().iter().map(|each| each.id).collect();
        assert_eq!(order, vec![first, second_id]);
    }

    #[test]
    fn a_pattern_has_no_chop_points_and_says_so() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let pattern = placed(&mut project, track, 0, &[(0, 60)], 2);
        let refused = chop_points(&project, &[pattern.to_string()], ChopBy::Transients);
        assert!(refused.expect_err("refused").contains("audio"));
    }

    #[test]
    fn a_files_regions_become_cuts_inside_the_clip() {
        // ⚠ A real file with two cue points, one of them a region: 1 s and 2 s→2.5 s in.
        let dir = std::env::temp_dir().join("wavelyne-playlist-chop");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cued.wav");
        std::fs::write(
            &path,
            cued_wave(&[(1, 48_000), (2, 96_000)], Some((2, 24_000))),
        )
        .unwrap();
        let (mut project, track) = project_with(TrackKind::Audio);
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "Vox".to_owned(),
            path: Some(path.to_string_lossy().into_owned()),
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 192_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        commit(
            &mut project,
            ops::import_audio(source, track, 0, BAR * 2, "Vox"),
            2,
        );
        let clip = project.clips_on(track)[0].id;
        let cuts = chop_points(&project, &[clip.to_string()], ChopBy::Regions).unwrap();
        // ⛔ At 120 BPM a second is half a bar: 1 s, 2 s and 2.5 s.
        let ticks: Vec<u64> = cuts.iter().map(|cut| cut.tick).collect();
        assert_eq!(ticks, vec![BAR / 2, BAR, BAR * 5 / 4]);
        assert!(cuts
            .iter()
            .all(|cut| cut.clip == clip && cut.crossfade_ms == 0));
    }

    /// A mono 16-bit `.wav` of four seconds' silence with `points` cued and one region.
    fn cued_wave(points: &[(u32, u32)], region: Option<(u32, u32)>) -> Vec<u8> {
        let frames = 192_000_u32;
        let mut body = b"WAVEfmt ".to_vec();
        body.extend_from_slice(&16_u32.to_le_bytes());
        body.extend_from_slice(&1_u16.to_le_bytes());
        body.extend_from_slice(&1_u16.to_le_bytes());
        body.extend_from_slice(&48_000_u32.to_le_bytes());
        body.extend_from_slice(&96_000_u32.to_le_bytes());
        body.extend_from_slice(&2_u16.to_le_bytes());
        body.extend_from_slice(&16_u16.to_le_bytes());
        body.extend_from_slice(b"data");
        body.extend_from_slice(&(frames * 2).to_le_bytes());
        body.resize(body.len() + (frames as usize) * 2, 0);
        let mut cue = u32::try_from(points.len()).unwrap().to_le_bytes().to_vec();
        for &(id, frame) in points {
            cue.extend_from_slice(&id.to_le_bytes());
            cue.extend_from_slice(&frame.to_le_bytes());
            cue.extend_from_slice(b"data");
            cue.extend_from_slice(&[0; 8]);
            cue.extend_from_slice(&frame.to_le_bytes());
        }
        body.extend_from_slice(b"cue ");
        body.extend_from_slice(&u32::try_from(cue.len()).unwrap().to_le_bytes());
        body.extend_from_slice(&cue);
        if let Some((id, length)) = region {
            let mut list = b"adtlltxt".to_vec();
            list.extend_from_slice(&20_u32.to_le_bytes());
            list.extend_from_slice(&id.to_le_bytes());
            list.extend_from_slice(&length.to_le_bytes());
            list.extend_from_slice(b"rgn ");
            list.extend_from_slice(&[0; 8]);
            body.extend_from_slice(b"LIST");
            body.extend_from_slice(&u32::try_from(list.len()).unwrap().to_le_bytes());
            body.extend_from_slice(&list);
        }
        let mut file = b"RIFF".to_vec();
        file.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        file.extend_from_slice(&body);
        file
    }

    #[test]
    fn grouped_clips_share_a_group_in_the_view_and_one_undo_takes_it_back() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let first = placed(&mut project, track, 0, &[(0, 60)], 2);
        let second = placed(&mut project, track, BAR * 2, &[(0, 60)], 4);
        let loner = placed(&mut project, track, BAR * 4, &[(0, 60)], 6);
        let before = project.log().len();
        let planned = group_clips(&project, &[first.to_string(), second.to_string()]).unwrap();
        commit(&mut project, planned, 8);
        assert_eq!(project.log().len(), before + 1, "⛔ one operation");
        let view = crate::arrangement::clips(&project, &[track], 0, BAR * 8);
        let group = |id: ClipId| {
            view.iter()
                .find(|clip| clip.id == id.to_string())
                .and_then(|clip| clip.group)
        };
        assert!(group(first).is_some());
        assert_eq!(group(first), group(second));
        assert_eq!(group(loner), None);
    }

    #[test]
    fn a_clip_regrouped_leaves_its_old_group_and_ungrouping_undoes_it() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let a = placed(&mut project, track, 0, &[(0, 60)], 2);
        let b = placed(&mut project, track, BAR, &[(0, 60)], 4);
        let c = placed(&mut project, track, BAR * 2, &[(0, 60)], 6);
        let planned = group_clips(&project, &[a.to_string(), b.to_string()]).unwrap();
        commit(&mut project, planned, 8);
        let planned = group_clips(&project, &[b.to_string(), c.to_string()]).unwrap();
        commit(&mut project, planned, 9);
        // ⚠ The old group was left with one clip, so it is no group.
        assert_eq!(project.clip_groups().len(), 1);
        assert_eq!(project.clip_groups()[0].clips, vec![b, c]);
        let planned = ungroup_clips(&project, &[c.to_string()]).unwrap();
        commit(&mut project, planned, 10);
        assert!(project.clip_groups().is_empty());
        assert!(
            ungroup_clips(&project, &[a.to_string()]).is_err(),
            "nothing to ungroup"
        );
        assert!(
            group_clips(&project, &[a.to_string()]).is_err(),
            "one clip is no group"
        );
    }

    /// ⛔⛔ **R2-1 (488.2): A GROUP OR UNGROUP IN ONE ARRANGEMENT KEEPS EVERY OTHER
    /// ARRANGEMENT'S GROUPS.** ▶ `pruned` kept only the clips on the timeline, so the
    /// clips another arrangement holds parked counted as deleted: grouping (or ungrouping)
    /// anything in the second arrangement dropped every group of the first.
    #[test]
    fn a_group_made_in_one_arrangement_keeps_the_other_arrangements_groups() {
        use wavelyne_project::arrangements;
        let (mut project, track) = project_with(TrackKind::Midi);
        let a = placed(&mut project, track, 0, &[(0, 60)], 2);
        let b = placed(&mut project, track, BAR * 2, &[(0, 62)], 4);
        let planned = group_clips(&project, &[a.to_string(), b.to_string()]).unwrap();
        commit(&mut project, planned, 6);
        // A second arrangement on the timeline: `a` and `b` are parked in the first.
        let made = arrangements::add(&project, "Live", "Album").unwrap();
        commit(&mut project, made, 7);
        let c = placed(&mut project, track, 0, &[(0, 64)], 8);
        let d = placed(&mut project, track, BAR * 2, &[(0, 65)], 10);
        let e = placed(&mut project, track, BAR * 4, &[(0, 67)], 12);
        let planned = group_clips(&project, &[c.to_string(), d.to_string()]).unwrap();
        commit(&mut project, planned, 14);
        let held = |project: &Project| -> Vec<Vec<ClipId>> {
            project
                .clip_groups()
                .iter()
                .map(|group| group.clips.clone())
                .collect()
        };
        assert!(
            held(&project).contains(&vec![a, b]),
            "⛔⛔ grouping in the second arrangement dropped the first's group: {:?}",
            held(&project)
        );
        let planned = ungroup_clips(&project, &[c.to_string(), e.to_string()]).unwrap();
        commit(&mut project, planned, 15);
        assert_eq!(
            held(&project),
            vec![vec![a, b]],
            "⛔⛔ an ungroup in the second arrangement dropped the first's group"
        );
        // ⛔ And the first arrangement's clips come back grouped.
        let album = arrangements::list(&project)
            .iter()
            .find(|entry| entry.name == "Album")
            .map(|entry| entry.id)
            .expect("the first arrangement");
        let back = arrangements::switch_to(&project, album).unwrap();
        commit(&mut project, back, 16);
        let view = crate::arrangement::clips(&project, &[track], 0, BAR * 8);
        assert_eq!(view.len(), 2);
        assert!(view.iter().all(|clip| clip.group.is_some()), "{view:?}");
    }

    #[test]
    fn the_overview_marks_where_each_track_has_clips() {
        let (mut project, track) = project_with(TrackKind::Midi);
        placed(&mut project, track, 0, &[(0, 60)], 2);
        placed(&mut project, track, BAR, &[(0, 60)], 4);
        let seen = overview(&project);
        assert!(seen.end_tick >= BAR * 2);
        assert_eq!(seen.lanes.len(), 1);
        let spans = &seen.lanes[0].spans;
        // ⛔ Two clips end to end are one run, from the song's start.
        assert_eq!(spans.len(), 1, "{spans:?}");
        assert_eq!(spans[0].0, 0);
        assert!(spans[0].1 >= BAR * 2);
    }
}
