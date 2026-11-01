//! ⛔⛔ **THE DRUM MAP, AS THE APP PLAYS AND EDITS IT** — TASK-380B (Freally
//! Handscore's FR-152, `wavelyne_score::drummap`).
//!
//! A track's map (`Track::drum_map`) says which kit piece each row of an
//! imported drum part plays — **non-destructively**: the notes stay as they
//! came, and [`table`] is what `clipwindow::placed_notes`, the one placement
//! rule, sounds each through. So playback, the export, the preview and the
//! stage hear and see the same piece, and taking the map away (`None`) gives
//! the part back exactly as it was.
//!
//! - [`to_score`]: the model's map as the score crate's, where every rule
//!   lives — a preset's reading, a piece's General MIDI note, six toms folded
//!   onto four. ⚠ The model's types are the same JSON; the two lists are held
//!   together by this module's tests, so a piece added to one fails here.
//! - [`map_view`]: what the Drum Map panel draws for the open pattern — a row
//!   per note found, its hits and what it plays — and what every raw note
//!   sounds as, so the drum grid draws the rows that are heard.
//! - [`map_gesture`]: a whole new map, one undo step, rows kept only where
//!   they change the preset's reading.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::id::TrackId;
use wavelyne_project::ops::{self, Gesture};
use wavelyne_project::project::Project;
use wavelyne_project::source::MidiSource;
use wavelyne_project::track::{
    DrumMap, DrumMapPreset, DrumMapRow, DrumMapTarget, DrumPiece, Track,
};
use wavelyne_score::drummap::{self as score, KitPiece, Preset, Target};

use crate::arrangement::EditError;

/// ⛔ **The Drum Map panel's view of one pattern** — TASK-380B.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorDrumMap {
    /// ⚠ Whether the track has a map at all. Off, every note plays its own
    /// pitch and the rows below read as General MIDI would.
    pub on: bool,
    /// The layout the part is read by.
    pub preset: DrumMapPreset,
    /// A row per note the pattern holds, low to high.
    pub rows: Vec<EditorMapRow>,
    /// ⛔ **What each of the 128 notes sounds as** under the map (empty when
    /// it is off) — what the drum grid draws its rows by, so the grid shows
    /// the rows that are heard.
    pub plays: Vec<u8>,
}

/// One row of the panel: a note of the part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorMapRow {
    /// The note, as the part holds it.
    pub note: u8,
    /// How many hits it has in this pattern.
    pub hits: u32,
    /// What it plays.
    pub target: DrumMapTarget,
    /// ⚠ The producer changed it from the preset's reading.
    pub changed: bool,
}

/// ⛔ A model piece as the score crate's — exhaustive both ways.
#[must_use]
pub const fn piece_to_score(piece: DrumPiece) -> KitPiece {
    match piece {
        DrumPiece::Kick => KitPiece::Kick,
        DrumPiece::Snare => KitPiece::Snare,
        DrumPiece::CrossStick => KitPiece::CrossStick,
        DrumPiece::Rimshot => KitPiece::Rimshot,
        DrumPiece::HatClosed => KitPiece::HatClosed,
        DrumPiece::HatOpen => KitPiece::HatOpen,
        DrumPiece::HatPedal => KitPiece::HatPedal,
        DrumPiece::Tom1 => KitPiece::Tom1,
        DrumPiece::Tom2 => KitPiece::Tom2,
        DrumPiece::Tom3 => KitPiece::Tom3,
        DrumPiece::Tom4 => KitPiece::Tom4,
        DrumPiece::CrashLeft => KitPiece::CrashLeft,
        DrumPiece::CrashRight => KitPiece::CrashRight,
        DrumPiece::Ride => KitPiece::Ride,
        DrumPiece::RideBell => KitPiece::RideBell,
        DrumPiece::China => KitPiece::China,
        DrumPiece::Splash => KitPiece::Splash,
        DrumPiece::Cowbell => KitPiece::Cowbell,
    }
}

/// The score crate's piece as the model's.
#[must_use]
pub const fn piece_of_score(piece: KitPiece) -> DrumPiece {
    match piece {
        KitPiece::Kick => DrumPiece::Kick,
        KitPiece::Snare => DrumPiece::Snare,
        KitPiece::CrossStick => DrumPiece::CrossStick,
        KitPiece::Rimshot => DrumPiece::Rimshot,
        KitPiece::HatClosed => DrumPiece::HatClosed,
        KitPiece::HatOpen => DrumPiece::HatOpen,
        KitPiece::HatPedal => DrumPiece::HatPedal,
        KitPiece::Tom1 => DrumPiece::Tom1,
        KitPiece::Tom2 => DrumPiece::Tom2,
        KitPiece::Tom3 => DrumPiece::Tom3,
        KitPiece::Tom4 => DrumPiece::Tom4,
        KitPiece::CrashLeft => DrumPiece::CrashLeft,
        KitPiece::CrashRight => DrumPiece::CrashRight,
        KitPiece::Ride => DrumPiece::Ride,
        KitPiece::RideBell => DrumPiece::RideBell,
        KitPiece::China => DrumPiece::China,
        KitPiece::Splash => DrumPiece::Splash,
        KitPiece::Cowbell => DrumPiece::Cowbell,
    }
}

const fn preset_to_score(preset: DrumMapPreset) -> Preset {
    match preset {
        DrumMapPreset::GeneralMidi => Preset::GeneralMidi,
        DrumMapPreset::AbletonDrumRack => Preset::AbletonDrumRack,
        DrumMapPreset::FlStudioFpc => Preset::FlStudioFpc,
        DrumMapPreset::LogicDrummer => Preset::LogicDrummer,
        DrumMapPreset::Toontrack => Preset::Toontrack,
        DrumMapPreset::AddictiveDrums => Preset::AddictiveDrums,
    }
}

const fn target_to_score(target: DrumMapTarget) -> Target {
    match target {
        DrumMapTarget::Piece(piece) => Target::Piece(piece_to_score(piece)),
        DrumMapTarget::NotOnKit => Target::NotOnKit,
        DrumMapTarget::Bassline => Target::Bassline,
    }
}

const fn target_of_score(target: Target) -> DrumMapTarget {
    match target {
        Target::Piece(piece) => DrumMapTarget::Piece(piece_of_score(piece)),
        Target::NotOnKit => DrumMapTarget::NotOnKit,
        Target::Bassline => DrumMapTarget::Bassline,
    }
}

/// ⛔ **The model's map as the score crate's**, where its rules live.
#[must_use]
pub fn to_score(map: &DrumMap) -> score::DrumMap {
    score::DrumMap {
        preset: preset_to_score(map.preset),
        rows: map
            .rows
            .iter()
            .map(|row| (row.note, target_to_score(row.target)))
            .collect(),
    }
}

/// ⛔⛔ **WHAT EACH NOTE SOUNDS AS UNDER A MAP** — 128 notes, the table
/// `clipwindow::placed_notes` reads. ⚠ Built once per clip a reader places,
/// never per note, and nothing in it allocates past the map's own rows.
#[must_use]
pub fn table(map: &DrumMap) -> [u8; 128] {
    plays_of(&to_score(map))
}

/// [`table`] of a map already read as the score crate's.
fn plays_of(read: &score::DrumMap) -> [u8; 128] {
    let mut out = [0_u8; 128];
    for (note, slot) in (0_u8..=127).zip(out.iter_mut()) {
        *slot = read.plays(note);
    }
    out
}

/// ⛔ **The panel's view of `pattern` on `track`** — `None` for a track that
/// is not a drum kit, which has no map to draw.
#[must_use]
pub fn map_view(track: &Track, pattern: &MidiSource) -> Option<EditorDrumMap> {
    if !track.drum_kit {
        return None;
    }
    let held = track.drum_map.clone().unwrap_or_default();
    let read = to_score(&held);
    let mut hits = [0_u32; 128];
    for note in pattern.notes.values() {
        if let Some(count) = hits.get_mut(usize::from(note.pitch)) {
            *count = count.saturating_add(1);
        }
    }
    let rows = (0_u8..=127)
        .zip(hits)
        .filter(|(_, count)| *count > 0)
        .map(|(note, count)| EditorMapRow {
            note,
            hits: count,
            target: target_of_score(read.target(note)),
            changed: held.rows.iter().any(|row| row.note == note),
        })
        .collect();
    Some(EditorDrumMap {
        on: track.drum_map.is_some(),
        preset: held.preset,
        rows,
        // ⚠ From the map already read above, rather than reading it again.
        plays: if track.drum_map.is_some() {
            plays_of(&read).to_vec()
        } else {
            Vec::new()
        },
    })
}

/// ⛔⛔ **A TRACK'S WHOLE MAP, ONE UNDO STEP** — TASK-380B.
///
/// ⚠ The rows are put in note order, one per note (the last named wins), and a
/// row that reads as the preset already does is dropped: a *changed* mark that
/// changes nothing would be a lie on the panel.
///
/// # Errors
/// A sentence the panel can show: no such track, or a note past 127.
pub fn map_gesture(
    project: &Project,
    track: TrackId,
    map: Option<&DrumMap>,
) -> Result<Gesture, EditError> {
    if project.track(track).is_none() {
        return Err("there is no such track".to_owned());
    }
    let Some(map) = map else {
        return Ok(ops::set_drum_map(track, None));
    };
    if map.rows.iter().any(|row| row.note > 127) {
        return Err("a drum map's notes run from 0 to 127".to_owned());
    }
    let preset = preset_to_score(map.preset);
    let mut rows: Vec<DrumMapRow> = Vec::with_capacity(map.rows.len());
    for row in &map.rows {
        rows.retain(|kept| kept.note != row.note);
        if target_to_score(row.target) != score::preset_target(preset, row.note) {
            rows.push(*row);
        }
    }
    rows.sort_by_key(|row| row.note);
    Ok(ops::set_drum_map(
        track,
        Some(DrumMap {
            preset: map.preset,
            rows,
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ **The two lists are one**: every piece and every target round-trips,
    /// and the model's JSON is the score crate's, so a map saved by either
    /// reads in the other.
    #[test]
    fn the_models_map_is_the_score_crates() {
        for piece in KitPiece::ALL {
            assert_eq!(piece_to_score(piece_of_score(piece)), piece);
            let ours = serde_json::to_value(DrumMapTarget::Piece(piece_of_score(piece)))
                .unwrap_or_default();
            let theirs = serde_json::to_value(Target::Piece(piece)).unwrap_or_default();
            assert_eq!(ours, theirs, "{piece:?}");
        }
        for preset in [
            DrumMapPreset::GeneralMidi,
            DrumMapPreset::AbletonDrumRack,
            DrumMapPreset::FlStudioFpc,
            DrumMapPreset::LogicDrummer,
            DrumMapPreset::Toontrack,
            DrumMapPreset::AddictiveDrums,
        ] {
            assert_eq!(
                serde_json::to_value(preset).unwrap_or_default(),
                serde_json::to_value(preset_to_score(preset)).unwrap_or_default()
            );
        }
    }

    /// ⛔ **The table is the score crate's reading**: Toontrack's closed-hat
    /// edge plays the closed hat, a changed row wins, and no map plays nothing
    /// else.
    #[test]
    fn a_map_sounds_each_row_as_its_piece() {
        let map = DrumMap {
            preset: DrumMapPreset::Toontrack,
            rows: vec![DrumMapRow {
                note: 38,
                target: DrumMapTarget::Piece(DrumPiece::Rimshot),
            }],
        };
        let plays = table(&map);
        assert_eq!(plays[22], 42, "Toontrack's 22 is the closed hat");
        assert_eq!(plays[38], 40, "the changed row plays the rimshot");
        assert_eq!(plays[54], 54, "a tambourine is not on the kit: as it came");
    }

    /// ⛔ **A row that reads as the preset does is not kept**, and the rows are
    /// put in note order, the last named winning.
    #[test]
    fn a_map_keeps_only_the_rows_it_changes() {
        let mut project = Project::new(wavelyne_project::AuthorId::nil(), "Kit", 0);
        let track = Track::new(wavelyne_project::track::TrackKind::Midi, "Drums");
        let id = track.id;
        if project.commit(ops::add_track(track), 1).is_err() {
            panic!("the track did not land");
        }
        let asked = DrumMap {
            preset: DrumMapPreset::GeneralMidi,
            rows: vec![
                DrumMapRow {
                    note: 40,
                    target: DrumMapTarget::Piece(DrumPiece::Snare),
                },
                DrumMapRow {
                    note: 36,
                    target: DrumMapTarget::Piece(DrumPiece::Kick),
                },
                DrumMapRow {
                    note: 22,
                    target: DrumMapTarget::Piece(DrumPiece::HatClosed),
                },
            ],
        };
        let (_, edits) = map_gesture(&project, id, Some(&asked)).expect("a map");
        let wavelyne_project::Value::DrumMap(Some(kept)) = &edits[0].after else {
            panic!("not a map: {:?}", edits[0].after);
        };
        let notes: Vec<u8> = kept.rows.iter().map(|row| row.note).collect();
        assert_eq!(notes, vec![22, 40], "36 is General MIDI's kick already");
    }
}
