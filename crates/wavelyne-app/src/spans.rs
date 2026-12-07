//! ⛔⛔ **TIME OPENED AND CLOSED ACROSS THE WHOLE SONG** — TASK-437Q (FL Studio's
//! playlist, by function: *insert space* and *delete space*).
//!
//! - [`insert_time`]: every clip and marker at or after a tick moves later by a
//!   length — room for a new section, everything after it kept in step.
//! - [`delete_time`]: every clip wholly inside a span is taken away, and every
//!   clip and marker after it moves earlier to close the gap.
//!
//! ⛔ Each ONE operation, so one undo puts the whole song back. ⚠ A clip that
//! straddles the edge stays where it is — cutting it is the blade's, and a span
//! edit that quietly split a part would be one nobody asked for. ⚠ The tempo
//! and metre maps are not moved: they are the ruler's, edited on it.
//!
//! And [`set_tracks_height`]: every track's height at once, the size presets.

use wavelyne_project::id::{ClipId, TrackId};
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::ops;
use wavelyne_project::project::Marker;
use wavelyne_project::Project;

use crate::arrangement::{track_id, EditError};

/// Every clip on the timeline, with its track and its span.
fn every_clip(project: &Project) -> Vec<(ClipId, TrackId, u64, u64)> {
    project
        .all_clips()
        .map(|clip| (clip.id, clip.track_id, clip.start_tick, clip.end_tick()))
        .collect()
}

/// ⛔ **Opens `ticks` of room at `at`.**
///
/// # Errors
/// No length, or nothing after `at` to move.
pub fn insert_time(
    project: &Project,
    at: u64,
    ticks: u64,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    if ticks == 0 {
        return Err("there is no length to insert".to_owned());
    }
    let moves: Vec<(ClipId, TrackId, u64)> = every_clip(project)
        .into_iter()
        .filter(|&(_, _, start, _)| start >= at)
        .map(|(clip, track, start, _)| (clip, track, start.saturating_add(ticks)))
        .collect();
    let markers: Vec<Marker> = project
        .markers()
        .iter()
        .map(|marker| Marker {
            tick: if marker.tick >= at {
                marker.tick.saturating_add(ticks)
            } else {
                marker.tick
            },
            ..marker.clone()
        })
        .collect();
    let moved_marker = markers.as_slice() != project.markers();
    if moves.is_empty() && !moved_marker {
        return Err("there is nothing after that point to move".to_owned());
    }
    let mut edits = ops::move_clips_to(project, &moves).1;
    if moved_marker {
        edits.extend(ops::set_markers(markers).1);
    }
    Ok((OpKind::MoveClips, edits))
}

/// ⛔ **Takes `[from, to)` out of the song.**
///
/// # Errors
/// An empty span, or nothing in or after it.
pub fn delete_time(
    project: &Project,
    from: u64,
    to: u64,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    if to <= from {
        return Err("that span has no length".to_owned());
    }
    let gap = to - from;
    let clips = every_clip(project);
    let removed: Vec<ClipId> = clips
        .iter()
        .filter(|&&(_, _, start, end)| start >= from && end <= to)
        .map(|&(clip, ..)| clip)
        .collect();
    let moves: Vec<(ClipId, TrackId, u64)> = clips
        .iter()
        .filter(|&&(_, _, start, _)| start >= to)
        .map(|&(clip, track, start, _)| (clip, track, start - gap))
        .collect();
    let markers: Vec<Marker> = project
        .markers()
        .iter()
        .filter(|marker| marker.tick < from || marker.tick >= to)
        .map(|marker| Marker {
            tick: if marker.tick >= to {
                marker.tick - gap
            } else {
                marker.tick
            },
            ..marker.clone()
        })
        .collect();
    let markers_moved = markers.as_slice() != project.markers();
    if removed.is_empty() && moves.is_empty() && !markers_moved {
        return Err("there is nothing in or after that span".to_owned());
    }
    let mut edits = Vec::new();
    if !removed.is_empty() {
        edits.extend(ops::remove_clips_from(project, &removed).1);
    }
    if !moves.is_empty() {
        edits.extend(ops::move_clips_to(project, &moves).1);
    }
    if markers_moved {
        edits.extend(ops::set_markers(markers).1);
    }
    Ok((OpKind::MoveClips, edits))
}

/// ⛔ **Every named track at one height, as ONE step** — the size presets.
///
/// # Errors
/// No tracks, or one that is not an id.
pub fn set_tracks_height(tracks: &[String], height: u32) -> Result<(OpKind, Vec<Edit>), EditError> {
    if tracks.is_empty() {
        return Err("there are no tracks to size".to_owned());
    }
    let mut edits = Vec::new();
    for track in tracks {
        edits.extend(ops::set_track_height(track_id(track)?, height).1);
    }
    Ok((OpKind::EditTrack, edits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrangement::{gesture, ArrangementEdit};
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::{Track, TrackKind};

    const BAR: u64 = 3840;

    /// A track with a pattern placed at bars 1, 3 and 5, and a marker at bar 5.
    fn song() -> (Project, TrackId) {
        let mut project = Project::new(AuthorId::new(), "Spans", 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        let source = MidiSource::empty("Hook", BAR);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .unwrap()
            .unwrap();
        for (at, start) in [(3, 0), (4, 2 * BAR), (5, 4 * BAR)] {
            project
                .commit(ops::place_pattern(id, source_id, start, BAR, "Hook"), at)
                .unwrap()
                .unwrap();
        }
        project
            .commit(
                ops::set_markers(vec![Marker {
                    tick: 4 * BAR,
                    name: "Drop".to_owned(),
                    color: 0,
                    action: wavelyne_project::project::MarkerAction::None,
                }]),
                6,
            )
            .unwrap()
            .unwrap();
        (project, id)
    }

    fn starts(project: &Project, track: TrackId) -> Vec<u64> {
        let mut found: Vec<u64> = project
            .clips_on(track)
            .iter()
            .map(|clip| clip.start_tick)
            .collect();
        found.sort_unstable();
        found
    }

    fn commit(project: &mut Project, edit: &ArrangementEdit) {
        let before = project.log().len();
        let planned = gesture(project, edit).expect("a gesture");
        project.commit(planned, 10).unwrap().unwrap();
        assert_eq!(
            project.log().len(),
            before + 1,
            "⛔ one operation, one undo"
        );
    }

    #[test]
    fn inserting_time_moves_everything_after_it_and_nothing_before() {
        let (mut project, track) = song();
        commit(
            &mut project,
            &ArrangementEdit::InsertTime {
                at: 2 * BAR,
                ticks: BAR,
            },
        );
        assert_eq!(starts(&project, track), vec![0, 3 * BAR, 5 * BAR]);
        assert_eq!(project.markers()[0].tick, 5 * BAR);
    }

    #[test]
    fn deleting_time_removes_what_is_inside_and_closes_the_gap() {
        let (mut project, track) = song();
        commit(
            &mut project,
            &ArrangementEdit::DeleteTime {
                from: 2 * BAR,
                to: 3 * BAR,
            },
        );
        assert_eq!(starts(&project, track), vec![0, 3 * BAR]);
        assert_eq!(project.markers()[0].tick, 3 * BAR);
    }

    #[test]
    fn a_straddling_clip_stays_where_it_is() {
        let (mut project, track) = song();
        commit(
            &mut project,
            &ArrangementEdit::DeleteTime {
                from: BAR / 2,
                to: BAR * 2,
            },
        );
        // The first clip starts before the span: kept. The others close up.
        assert_eq!(starts(&project, track), vec![0, BAR / 2, 5 * BAR / 2]);
    }

    #[test]
    fn empty_spans_are_refused() {
        let (project, _) = song();
        assert!(insert_time(&project, 0, 0).is_err());
        assert!(delete_time(&project, BAR, BAR).is_err());
        assert!(delete_time(&project, 100 * BAR, 101 * BAR).is_err());
    }

    #[test]
    fn every_track_is_sized_in_one_step() {
        let (mut project, track) = song();
        commit(
            &mut project,
            &ArrangementEdit::SetTracksHeight {
                tracks: vec![track.to_string()],
                height: 120,
            },
        );
        assert_eq!(project.track(track).expect("the track").height, 120);
        assert!(set_tracks_height(&[], 120).is_err());
    }
}
