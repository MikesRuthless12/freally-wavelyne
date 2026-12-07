//! ⛔⛔ **THE PICKER AND THE PAINT** — TASK-437O (the owner, 2026-11-04: *"i also
//! want to ensure that the patterns you can click and put into the actual
//! arrangement view like you can in FL Studio"*).
//!
//! [`palette`] lists what a producer can paint into the arrangement:
//!
//! - **the Pattern Rack's patterns**, each placed as *Place pattern* puts it —
//!   every row on its own track (`patternrack::place_many`);
//! - **the MIDI patterns** the arrangement's clips point at — the sources that
//!   are not a rack row's part, so a rack pattern is not listed twice;
//! - **the audio clips** — one per recording, its first clip the template.
//!
//! [`paint`] puts copies of one end to end — ⛔ in ONE operation, so one undo
//! takes the whole stroke back. ⚠ A MIDI pattern's copies are placements of the
//! one source (edit it and every copy changes; *Make unique* splits one off),
//! and an audio clip's are new clips on the same samples.
//!
//! ⚠ **No automation entries.** Automation in Wavelyne is a track's lanes, not
//! a clip (the owner, 2026-11-04: *"the Automation lanes are great"*).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::id::{ClipId, MidiSourceId};
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::ops;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::TrackKind;
use wavelyne_project::{Clip, Project};

use crate::arrangement::{clip_id, track_id, EditError};

/// ⚠ The most copies one stroke may paint: a stroke across a two-hour song at a
/// sixteenth's length is a hand that slipped, not a request for ten thousand.
pub const MAX_PAINT: usize = 512;

/// What kind of thing a picker entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum PaletteKind {
    /// A Pattern Rack pattern: every row on its own track.
    Rack,
    /// A MIDI pattern: placements of one source, on a MIDI track.
    Pattern,
    /// An audio clip: copies on the same samples, on an audio track.
    Audio,
}

/// One entry of the picker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PaletteItem {
    /// What it is.
    pub kind: PaletteKind,
    /// ⚠ Its id, by kind: the rack pattern's, the MIDI source's, or the audio
    /// clip's that copies are made from.
    pub id: String,
    /// What the producer calls it.
    pub name: String,
    /// How long one copy is, in ticks.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// ⚠ The tracks it lands on: a rack pattern's rows. Empty for the others,
    /// which go on the lane they are painted on.
    pub tracks: Vec<String>,
    /// ⛔ **What its placements point at** — a rack pattern's parts, a MIDI
    /// pattern itself, a recording's samples — so a clip pressed in the
    /// arrangement can make its entry the current one (*selection follows*).
    pub sources: Vec<String>,
    /// How many times it is in the arrangement now.
    pub placements: u32,
}

/// ⛔ **Everything the picker lists**, in the rack's order, then the patterns',
/// then the recordings'.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ClipPalette {
    /// The entries.
    pub items: Vec<PaletteItem>,
}

/// ⛔ **What can be painted, read from the model.**
#[must_use]
pub fn palette(project: &Project) -> ClipPalette {
    let mut items = Vec::new();
    let mut parts = BTreeSet::new();
    for pattern in project.patterns() {
        let made_of = crate::patternrack::parts_of(project, pattern);
        parts.extend(made_of.iter().map(|part| part.source));
        let placements = made_of
            .first()
            .map_or(0, |part| project.placements_of(part.source));
        items.push(PaletteItem {
            kind: PaletteKind::Rack,
            id: pattern.id.to_string(),
            name: pattern.name.clone(),
            length_ticks: crate::patternrack::shape_of(project, pattern).length_ticks,
            tracks: pattern
                .rows
                .iter()
                .map(|row| row.track.to_string())
                .collect(),
            sources: made_of.iter().map(|part| part.source.to_string()).collect(),
            placements: u32::try_from(placements).unwrap_or(u32::MAX),
        });
    }
    for source in project.midi_sources() {
        if parts.contains(&source.id) {
            continue;
        }
        items.push(PaletteItem {
            kind: PaletteKind::Pattern,
            id: source.id.to_string(),
            name: source.name.clone(),
            length_ticks: source.length_ticks.max(1),
            tracks: Vec::new(),
            sources: vec![source.id.to_string()],
            placements: u32::try_from(project.placements_of(source.id)).unwrap_or(u32::MAX),
        });
    }
    // ⚠ One entry per recording, its first clip in track order the template.
    let mut audio: BTreeMap<String, (usize, PaletteItem)> = BTreeMap::new();
    for track in project.tracks() {
        for clip in project.clips_on(track.id) {
            let Some(source) = clip.content.audio_source() else {
                continue;
            };
            let order = audio.len();
            audio
                .entry(source.to_string())
                .and_modify(|(_, item)| item.placements = item.placements.saturating_add(1))
                .or_insert_with(|| {
                    (
                        order,
                        PaletteItem {
                            kind: PaletteKind::Audio,
                            id: clip.id.to_string(),
                            name: clip.name.clone(),
                            length_ticks: clip.length_ticks.max(1),
                            tracks: Vec::new(),
                            sources: vec![source.to_string()],
                            placements: 1,
                        },
                    )
                });
        }
    }
    let mut recordings: Vec<(usize, PaletteItem)> = audio.into_values().collect();
    recordings.sort_by_key(|(order, _)| *order);
    items.extend(recordings.into_iter().map(|(_, item)| item));
    ClipPalette { items }
}

/// ⛔⛔ **PAINT: COPIES OF ONE PICKED ITEM, ONE OPERATION** — TASK-437O.
///
/// # Errors
/// Nothing to paint, too many copies, no such item, or an item on the wrong
/// kind of track — each a sentence a producer can act on.
pub fn paint(
    project: &Project,
    kind: PaletteKind,
    id: &str,
    track: &str,
    starts: &[u64],
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let starts: Vec<u64> = starts
        .iter()
        .copied()
        .collect::<BTreeSet<u64>>()
        .into_iter()
        .collect();
    if starts.is_empty() {
        return Err("there is nothing to paint".to_owned());
    }
    if starts.len() > MAX_PAINT {
        return Err(format!("one stroke paints at most {MAX_PAINT} copies"));
    }
    match kind {
        PaletteKind::Rack => crate::patternrack::place_many(project, id, &starts),
        PaletteKind::Pattern => {
            let track = on_track(project, track, TrackKind::Midi, "a pattern")?;
            let source = pattern_entry(project, id)?;
            let length = source.length_ticks.max(1);
            let edits = starts
                .iter()
                .flat_map(|&start| {
                    ops::place_pattern(track, source.id, start, length, source.name.clone()).1
                })
                .collect();
            Ok((OpKind::AddClip, edits))
        }
        PaletteKind::Audio => {
            let track = on_track(project, track, TrackKind::Audio, "an audio clip")?;
            let template = project
                .clip(clip_id(id)?)
                .filter(|clip| clip.content.audio_source().is_some())
                .ok_or_else(|| "that audio clip is no longer in the project".to_owned())?;
            let edits = starts
                .iter()
                .flat_map(|&start_tick| {
                    ops::add_clip(Clip {
                        id: ClipId::new(),
                        track_id: track,
                        start_tick,
                        take_lane: 0,
                        ..template.clone()
                    })
                    .1
                })
                .collect();
            Ok((OpKind::AddClip, edits))
        }
    }
}

/// ⛔ **The MIDI pattern a [`PaletteKind::Pattern`] entry names** — what a stroke paints and
/// the list auditions (`clipaudition::palette_audition`).
///
/// # Errors
/// An id that is not one, or a pattern deleted since the list was read.
pub(crate) fn pattern_entry<'a>(
    project: &'a Project,
    id: &str,
) -> Result<&'a MidiSource, EditError> {
    MidiSourceId::parse(id)
        .and_then(|source| project.midi_source(source))
        .ok_or_else(|| "that pattern is no longer in the project".to_owned())
}

/// The track a copy goes on, refused with a sentence when it is the wrong kind.
fn on_track(
    project: &Project,
    track: &str,
    kind: TrackKind,
    what: &str,
) -> Result<wavelyne_project::TrackId, EditError> {
    let id = track_id(track)?;
    let found = project
        .track(id)
        .ok_or_else(|| "there is no such track".to_owned())?;
    if found.kind != kind {
        let wanted = if kind == TrackKind::Midi {
            "MIDI"
        } else {
            "audio"
        };
        return Err(format!("{what} can only be painted on an {wanted} track"));
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrangement::{gesture, ArrangementEdit};
    use wavelyne_project::id::AuthorId;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::Track;

    const BAR: u64 = 3840;

    fn rack_id(text: &str) -> wavelyne_project::id::PatternId {
        wavelyne_project::id::PatternId::parse(text).expect("a pattern id")
    }

    fn project_with(kind: TrackKind) -> (Project, wavelyne_project::TrackId) {
        let mut project = Project::new(AuthorId::new(), "Paint", 0);
        let track = Track::new(kind, "Lane");
        let id = track.id;
        project.commit(ops::add_track(track), 1).unwrap().unwrap();
        (project, id)
    }

    fn commit(project: &mut Project, edit: &ArrangementEdit, at: i64) {
        let planned = gesture(project, edit).expect("the edit becomes a gesture");
        project.commit(planned, at).unwrap().unwrap();
    }

    fn starts_on(project: &Project, track: wavelyne_project::TrackId) -> Vec<u64> {
        let mut starts: Vec<u64> = project
            .clips_on(track)
            .iter()
            .map(|clip| clip.start_tick)
            .collect();
        starts.sort_unstable();
        starts
    }

    #[test]
    fn a_painted_stroke_is_linked_copies_and_one_undo_step() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let source = MidiSource::empty("Hook", BAR);
        let source_id = source.id;
        project
            .commit(ops::add_midi_source(source), 2)
            .unwrap()
            .unwrap();

        let listed = palette(&project);
        let entry = listed
            .items
            .iter()
            .find(|item| item.kind == PaletteKind::Pattern)
            .expect("the pattern is in the picker");
        assert_eq!(entry.id, source_id.to_string());
        assert_eq!(entry.length_ticks, BAR);

        commit(
            &mut project,
            &ArrangementEdit::PaintClips {
                kind: PaletteKind::Pattern,
                id: entry.id.clone(),
                track: track.to_string(),
                starts: vec![0, BAR, 2 * BAR],
            },
            3,
        );
        assert_eq!(starts_on(&project, track), vec![0, BAR, 2 * BAR]);
        // ⛔ Linked: every copy points at the one pattern.
        assert!(project
            .clips_on(track)
            .iter()
            .all(|clip| clip.content.midi_source() == Some(source_id)));
        assert_eq!(project.placements_of(source_id), 3);
    }

    #[test]
    fn a_stroke_is_one_operation_so_one_undo() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let source = MidiSource::empty("Hook", BAR);
        let id = source.id.to_string();
        project
            .commit(ops::add_midi_source(source), 2)
            .unwrap()
            .unwrap();
        let before = project.log().len();
        commit(
            &mut project,
            &ArrangementEdit::PaintClips {
                kind: PaletteKind::Pattern,
                id,
                track: track.to_string(),
                starts: vec![0, BAR, 2 * BAR, 3 * BAR],
            },
            3,
        );
        assert_eq!(
            project.log().len(),
            before + 1,
            "⛔ one stroke, one operation, one undo"
        );
    }

    #[test]
    fn an_audio_clip_paints_copies_on_the_same_samples() {
        let (mut project, track) = project_with(TrackKind::Audio);
        let source = wavelyne_project::AudioSource {
            id: wavelyne_project::AudioSourceId::new(),
            name: "Vox".to_owned(),
            path: None,
            embedded: false,
            channels: 1,
            sample_rate: 48_000,
            frames: 96_000,
            peaks_chunk: None,
            sha256: [0; 32],
            need: None,
            recorded: false,
        };
        project
            .commit(ops::import_audio(source, track, 0, BAR, "Vox"), 2)
            .unwrap()
            .unwrap();
        let template = project.clips_on(track)[0].id;
        project
            .commit(ops::set_clip_gain(template, -3.0), 3)
            .unwrap()
            .unwrap();
        let listed = palette(&project);
        let entry = listed
            .items
            .iter()
            .find(|item| item.kind == PaletteKind::Audio)
            .expect("the recording is in the picker");
        assert_eq!(entry.id, template.to_string());

        commit(
            &mut project,
            &ArrangementEdit::PaintClips {
                kind: PaletteKind::Audio,
                id: entry.id.clone(),
                track: track.to_string(),
                starts: vec![2 * BAR, 3 * BAR],
            },
            4,
        );
        assert_eq!(starts_on(&project, track), vec![0, 2 * BAR, 3 * BAR]);
        let gains: Vec<f32> = project
            .clips_on(track)
            .iter()
            .map(|clip| clip.gain_db)
            .collect();
        assert!(gains.iter().all(|gain| (*gain - -3.0).abs() < f32::EPSILON));
    }

    #[test]
    fn the_wrong_lane_is_refused_with_a_sentence() {
        let (mut project, track) = project_with(TrackKind::Audio);
        let source = MidiSource::empty("Hook", BAR);
        let id = source.id.to_string();
        project
            .commit(ops::add_midi_source(source), 2)
            .unwrap()
            .unwrap();
        let refused = gesture(
            &project,
            &ArrangementEdit::PaintClips {
                kind: PaletteKind::Pattern,
                id,
                track: track.to_string(),
                starts: vec![0],
            },
        )
        .expect_err("a pattern on an audio track is refused");
        assert!(refused.contains("MIDI"), "{refused}");
    }

    #[test]
    fn nothing_and_too_much_are_refused() {
        let (project, track) = project_with(TrackKind::Midi);
        let empty = paint(&project, PaletteKind::Pattern, "x", &track.to_string(), &[]);
        assert!(empty.is_err());
        let many: Vec<u64> = (0..=MAX_PAINT as u64).collect();
        let flood = paint(
            &project,
            PaletteKind::Pattern,
            "x",
            &track.to_string(),
            &many,
        );
        assert!(flood.expect_err("refused").contains("at most"));
    }

    #[test]
    fn a_rack_pattern_paints_every_row_at_every_start() {
        let (mut project, track) = project_with(TrackKind::Midi);
        let pattern = wavelyne_project::pattern::Pattern::new("Beat");
        let id = pattern.id;
        project
            .commit(ops::add_pattern(pattern), 2)
            .unwrap()
            .unwrap();
        let row = crate::patternrack::gesture(
            &project,
            AuthorId::nil(),
            &crate::patternrack::PatternRackEdit::AddRow {
                pattern: id.to_string(),
                track: track.to_string(),
            },
        )
        .expect("a row");
        project.commit(row, 3).unwrap().unwrap();
        let listed = palette(&project);
        let entry = listed
            .items
            .iter()
            .find(|item| item.kind == PaletteKind::Rack)
            .expect("the rack pattern is in the picker");
        assert_eq!(rack_id(&entry.id), id);
        assert_eq!(entry.tracks, vec![track.to_string()]);
        let length = entry.length_ticks;

        commit(
            &mut project,
            &ArrangementEdit::PaintClips {
                kind: PaletteKind::Rack,
                id: entry.id.clone(),
                track: track.to_string(),
                starts: vec![0, length],
            },
            4,
        );
        assert_eq!(starts_on(&project, track), vec![0, length]);
        // ⛔ The empty row got ONE new part, and both copies point at it.
        let sources: BTreeSet<_> = project
            .clips_on(track)
            .iter()
            .filter_map(|clip| clip.content.midi_source())
            .collect();
        assert_eq!(sources.len(), 1);
        // ⚠ And the rack's patterns are not listed again as MIDI patterns.
        assert!(!palette(&project)
            .items
            .iter()
            .any(|item| item.kind == PaletteKind::Pattern));
    }
}
