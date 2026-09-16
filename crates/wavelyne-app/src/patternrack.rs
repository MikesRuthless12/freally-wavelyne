//! ⛔⛔ **THE PATTERN RACK, AT THE SEAM** — OWNER-B3.
//!
//! ▶ Owner instruction, 2026-09-15: *"create different patterns like you can in
//! FL Studio and add as many different patterns as you want and rename the rows
//! in your patterns, and add as many rows to each pattern as you want"*, with
//! *"different plugins for each type of pattern/clips on the patterns"*.
//!
//! # ⛔ ONE DOOR, AND IT IS `Session::commit`
//!
//! ⚠ **Every edit here becomes an `Operation`**, the same rule `lyrics.rs` states
//! and for the same reason: undo, redo, collaboration, Session Rewind and the
//! Split Sheet are five readings of one log, and a rack that wrote the project
//! directly would break all five while looking correct in the panel.
//!
//! ⛔ **[`gesture`] is an exhaustive match with no `_ =>` arm**, so a new
//! [`PatternRackEdit`] cannot be added without deciding what operation it becomes —
//! the type system doing the work a review would otherwise have to.
//!
//! # ⛔ "RACK" WAS ALREADY TAKEN, AND THE TYPE SYSTEM SAID SO
//!
//! ⚠ These types were called `RackView`, `RackRow` and so on for about ten
//! minutes. **`RackView` already exists** — it is the DEVICE rack's, the chain of
//! plugins on one track — and the generated binding silently overwrote it.
//! ▶ `tsc` named eight call sites in `DeviceRack.tsx` immediately, which is the
//! type system doing what a review would have missed. ■ The NEW names moved,
//! because the collision is the new thing.
//!
//! # ⚠ THE VIEW CARRIES WHAT THE ROW DRAWS, NOT WHAT IT IS
//!
//! ⛔ A row **is** a track — see `wavelyne_project::pattern` — so its name and
//! its device count are read from the track here rather than stored twice. ▶ The
//! panel draws what this answers and holds no second opinion about any of it.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::id::PatternId;
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::ops;
use wavelyne_project::pattern::{Pattern, PatternRow, MAX_PATTERNS, MAX_ROWS};
use wavelyne_project::Project;

use crate::arrangement::{track_id, EditError};

/// One piece of material a row could play.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackClip {
    /// Its identity.
    pub id: String,
    /// What the producer calls it.
    pub name: String,
}

/// One row, as the rack draws it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackRow {
    /// Which track this row is.
    pub track: String,
    /// ⛔ **What the producer calls it** — the TRACK's name, read here rather
    /// than stored on the row. See the module note.
    pub name: String,
    /// `audio` or `midi`, so the rack can offer the right editor.
    pub kind: String,
    /// ⛔ **How many devices are on it** — *"different plugins for each row"*,
    /// said as a number a producer can see without opening the rack.
    pub devices: u32,
    /// The clip it plays here, or `None` for a row with nothing in it yet.
    pub clip: Option<String>,
    /// What that clip is called, for the row's label.
    pub clip_name: Option<String>,
    /// ⛔⛔ **What this row COULD play** — the clips on its track.
    ///
    /// ⚠ **Without this a row can never be filled.** ▶ `SetRowClip` existed with
    /// the binding, the command, the validation and **no control anywhere that
    /// reached it** — the signature defect of this codebase, written into the
    /// feature that was meant to demonstrate the opposite. A producer added a
    /// row and it said *"Nothing yet"* for ever.
    ///
    /// ⚠ **The row's OWN track's clips**, because a row is a track: the pattern
    /// chooses which of that instrument's parts it plays, which is the gesture
    /// FL's rack has.
    pub choices: Vec<PatternRackClip>,
}

/// One pattern, as the rack draws it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackPattern {
    /// Its identity.
    pub id: String,
    /// What the producer calls it.
    pub name: String,
    /// Its rows, in the order they are drawn.
    pub rows: Vec<PatternRackRow>,
}

/// A track that could become a row.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackTrack {
    /// Its identity.
    pub id: String,
    /// What the producer calls it.
    pub name: String,
    /// `audio` or `midi`.
    pub kind: String,
}

/// ⛔ **Everything the rack panel draws.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackView {
    /// Every pattern, in the order they were made.
    pub patterns: Vec<PatternRackPattern>,
    /// ⛔ **Every track in the project**, so *Add row* can offer them.
    ///
    /// ⚠ **All of them, not the ones not yet in this pattern.** The panel knows
    /// which pattern is open and can subtract; answering a filtered list here
    /// would make this view depend on a selection it does not hold.
    pub tracks: Vec<PatternRackTrack>,
    /// ⛔ **How many rows and patterns are allowed**, so the panel can say why
    /// rather than refusing in silence.
    pub max_rows: u32,
    /// And how many patterns.
    pub max_patterns: u32,
}

/// ⛔ **Every edit the rack can make.** One door, one operation.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum PatternRackEdit {
    /// Makes a pattern.
    AddPattern {
        /// What to call it.
        name: String,
    },
    /// Deletes one.
    RemovePattern {
        /// Which.
        pattern: String,
    },
    /// Renames one.
    RenamePattern {
        /// Which.
        pattern: String,
        /// What to call it now.
        name: String,
    },
    /// Puts a track in a pattern.
    AddRow {
        /// Which pattern.
        pattern: String,
        /// Which track.
        track: String,
    },
    /// Takes one out.
    RemoveRow {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
    },
    /// Moves a row up or down the rack.
    MoveRow {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// Where it lands, from the top.
        to: u32,
    },
    /// ⛔ **Points a row at material, or clears it.**
    SetRowClip {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// The clip, or `None` to empty the row.
        clip: Option<String>,
    },
}

/// ⛔⛔ **WHETHER A TRACK CAN BE A ROW AT ALL.**
///
/// ⚠ **Audio and MIDI only.** ▶ `Project::tracks()` answers everything in the
/// order, and the factory template alone carries a **group** — *"Drum bus"*. A
/// bus holds no clips and plays no material, so a row for one would draw a name,
/// a device count and an *open* button that can never be pressed.
///
/// ⛔ **Checked in BOTH places on purpose**: the panel is offered only these, and
/// [`gesture`] refuses the rest — because the page can send any id it likes and
/// "the control did not offer it" is not a guard.
fn can_be_a_row(kind: wavelyne_project::track::TrackKind) -> bool {
    matches!(
        kind,
        wavelyne_project::track::TrackKind::Audio | wavelyne_project::track::TrackKind::Midi
    )
}

/// ⛔ **A track's kind as the page spells it** — the same four words
/// `arrangement::view` answers, so a rack and a timeline never disagree about
/// what a track is.
fn kind_of(kind: wavelyne_project::track::TrackKind) -> String {
    match kind {
        wavelyne_project::track::TrackKind::Audio => "audio",
        wavelyne_project::track::TrackKind::Midi => "midi",
        wavelyne_project::track::TrackKind::Group => "group",
        wavelyne_project::track::TrackKind::Master => "master",
    }
    .to_owned()
}

/// Parses a pattern id, in the producer's words.
fn pattern_id(text: &str) -> Result<PatternId, EditError> {
    PatternId::parse(text).ok_or_else(|| "that is not a pattern id".to_owned())
}

/// Reads a pattern out of the project, or says it is not there.
fn a_pattern(project: &Project, text: &str) -> Result<Pattern, EditError> {
    let id = pattern_id(text)?;
    project
        .pattern(id)
        .cloned()
        .ok_or_else(|| "there is no such pattern".to_owned())
}

/// ⛔ **Everything the rack draws**, read from the project and nothing else.
#[must_use]
pub fn view(project: &Project) -> PatternRackView {
    let patterns = project
        .patterns()
        .iter()
        .map(|pattern| PatternRackPattern {
            id: pattern.id.to_string(),
            name: pattern.name.clone(),
            rows: pattern
                .rows
                .iter()
                .filter_map(|row| {
                    // ⚠ **A row whose track is gone draws nothing** rather than
                    // drawing an empty row: the validation refuses a dangling
                    // row on the way in, so one here means the project changed
                    // underneath a view that is about to be rebuilt anyway.
                    let track = project.track(row.track)?;
                    let clip = row.clip.and_then(|id| project.clip(id));
                    Some(PatternRackRow {
                        track: row.track.to_string(),
                        name: track.name.clone(),
                        kind: kind_of(track.kind),
                        devices: u32::try_from(track.chain.devices.len()).unwrap_or(u32::MAX),
                        clip: row.clip.map(|id| id.to_string()),
                        clip_name: clip.map(|found| found.name.clone()),
                        choices: project
                            .clips_on(row.track)
                            .iter()
                            .map(|found| PatternRackClip {
                                id: found.id.to_string(),
                                name: found.name.clone(),
                            })
                            .collect(),
                    })
                })
                .collect(),
        })
        .collect();

    PatternRackView {
        patterns,
        tracks: project
            .tracks()
            .iter()
            .filter(|track| can_be_a_row(track.kind))
            .map(|track| PatternRackTrack {
                id: track.id.to_string(),
                name: track.name.clone(),
                kind: kind_of(track.kind),
            })
            .collect(),
        max_rows: u32::try_from(MAX_ROWS).unwrap_or(u32::MAX),
        max_patterns: u32::try_from(MAX_PATTERNS).unwrap_or(u32::MAX),
    }
}

/// ⛔⛔ **Turns one rack gesture into one operation.**
///
/// # Errors
/// Names the thing that was not there, in the producer's words.
pub fn gesture(
    project: &Project,
    edit: &PatternRackEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    match edit {
        PatternRackEdit::AddPattern { name } => {
            // ⛔ **The bound is enforced HERE as well as in the model**, because
            // a producer who has hit it needs a sentence rather than a refusal.
            if project.patterns().len() >= MAX_PATTERNS {
                return Err(format!("a project holds up to {MAX_PATTERNS} patterns"));
            }
            Ok(ops::add_pattern(Pattern::new(name.clone())))
        }
        PatternRackEdit::RemovePattern { pattern } => {
            let id = pattern_id(pattern)?;
            if project.pattern(id).is_none() {
                return Err("there is no such pattern".to_owned());
            }
            Ok(ops::remove_pattern(id))
        }
        PatternRackEdit::RenamePattern { pattern, name } => {
            let mut found = a_pattern(project, pattern)?;
            found.name = name.clone();
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::AddRow { pattern, track } => {
            let mut found = a_pattern(project, pattern)?;
            let id = track_id(track)?;
            let Some(found_track) = project.track(id) else {
                return Err("there is no such track".to_owned());
            };
            // ⛔ **A bus is not a row.** See `can_be_a_row`.
            if !can_be_a_row(found_track.kind) {
                return Err("only an audio or MIDI track can be a row".to_owned());
            }
            // ⛔ **Already a row IS an error, and it is a sentence.** ▶ The
            // model refuses two rows for one track, so this cannot be allowed
            // through — and the panel only offers tracks that are not already
            // rows, so a producer reaches this only by asking twice from two
            // windows. ⚠ *"That track is already a row"* tells them what
            // happened; a silent success would leave them looking for a row
            // that did not appear.
            if found.row_of(id).is_some() {
                return Err("that track is already a row of this pattern".to_owned());
            }
            if found.rows.len() >= MAX_ROWS {
                return Err(format!("a pattern holds up to {MAX_ROWS} rows"));
            }
            found.rows.push(PatternRow {
                track: id,
                clip: None,
            });
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::RemoveRow { pattern, track } => {
            let mut found = a_pattern(project, pattern)?;
            let id = track_id(track)?;
            let Some(at) = found.row_of(id) else {
                return Err("that track is not a row of this pattern".to_owned());
            };
            found.rows.remove(at);
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::MoveRow { pattern, track, to } => {
            let mut found = a_pattern(project, pattern)?;
            let id = track_id(track)?;
            let Some(at) = found.row_of(id) else {
                return Err("that track is not a row of this pattern".to_owned());
            };
            // ⚠ **Clamped rather than refused.** A drag that overshoots the end
            // of the rack means "put it last", which is what a producer doing it
            // intends — and refusing would make the row snap back.
            let landing = (*to as usize).min(found.rows.len().saturating_sub(1));
            let row = found.rows.remove(at);
            found.rows.insert(landing, row);
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::SetRowClip {
            pattern,
            track,
            clip,
        } => {
            let mut found = a_pattern(project, pattern)?;
            let id = track_id(track)?;
            let Some(at) = found.row_of(id) else {
                return Err("that track is not a row of this pattern".to_owned());
            };
            let landing = match clip {
                Some(text) => {
                    let clip_id = crate::arrangement::clip_id(text)?;
                    if project.clip(clip_id).is_none() {
                        return Err("there is no such clip".to_owned());
                    }
                    Some(clip_id)
                }
                None => None,
            };
            let Some(row) = found.rows.get_mut(at) else {
                return Err("that track is not a row of this pattern".to_owned());
            };
            row.clip = landing;
            Ok(ops::set_pattern(found))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::template::Template;
    use wavelyne_project::track::{Track, TrackKind};
    use wavelyne_project::AuthorId;

    /// ⛔ **A session with a GROUP on it, built here rather than assumed.**
    ///
    /// ⚠ The first version of these tests opened the factory template and
    /// expected a bus, because `template.rs` contains
    /// `Track::new(TrackKind::Group, "Drum bus")` — **which is a test fixture in
    /// that file, not part of the template.** ▶ The negative control below
    /// caught it immediately, which is what negative controls are for: the rule
    /// was right and the fixture was not.
    fn a_project_with_a_bus() -> (Project, wavelyne_project::TrackId) {
        let author = AuthorId::new();
        let mut project = Template::factory().open(author, 0);
        let bus = Track::new(TrackKind::Group, "Drum bus");
        let id = bus.id;
        project
            .commit(ops::add_track(bus), 1)
            .expect("a group track commits");
        (project, id)
    }

    #[test]
    fn a_bus_is_never_offered_as_a_row() {
        // ⛔⛔ **FOUND BY REVIEWING THIS FILE, NOT BY A FAILURE.** ▶ `tracks()`
        // answers everything in the order, groups included — so once a producer
        // groups two tracks, *Add row* offered the bus: a row that would draw a
        // name, a device count and an *open* button that can never be pressed.
        let (project, _bus) = a_project_with_a_bus();
        let offered = view(&project);
        assert!(
            !offered.tracks.is_empty(),
            "no tracks were offered at all, so this proves nothing"
        );
        for track in &offered.tracks {
            assert!(
                track.kind == "audio" || track.kind == "midi",
                "a {} track was offered as a row: {}",
                track.kind,
                track.name
            );
        }
    }

    #[test]
    fn the_fixture_really_has_a_bus_to_exclude() {
        // ⚠ **The negative control, and it has already earned its keep** — see
        // `a_project_with_a_bus`. Without it the case above passes on a project
        // that never had a group in it.
        let (project, _bus) = a_project_with_a_bus();
        let buses = project
            .tracks()
            .iter()
            .filter(|track| !can_be_a_row(track.kind))
            .count();
        assert!(
            buses > 0,
            "the fixture carries no bus, so `a_bus_is_never_offered_as_a_row` measures nothing"
        );
    }

    #[test]
    fn the_door_refuses_a_bus_even_though_the_panel_never_offers_one() {
        // ⛔ **The page can send any id it likes.** *"The control did not offer
        // it"* is not a guard — the same rule every other command here follows.
        let (mut project, bus) = a_project_with_a_bus();
        let pattern = Pattern::new("Verse");
        let id = pattern.id.to_string();
        project
            .commit(ops::add_pattern(pattern), 2)
            .expect("the pattern commits");

        let refused = gesture(
            &project,
            &PatternRackEdit::AddRow {
                pattern: id.clone(),
                track: bus.to_string(),
            },
        );
        assert!(
            refused.is_err(),
            "a bus was accepted as a row through the command door"
        );

        // ⚠ And an ordinary track still works, or the rule above is "refuse
        // everything" wearing a costume.
        let Some(ordinary) = project
            .tracks()
            .iter()
            .find(|track| can_be_a_row(track.kind))
            .map(|track| track.id)
        else {
            panic!("the factory template has no audio or MIDI track")
        };
        assert!(
            gesture(
                &project,
                &PatternRackEdit::AddRow {
                    pattern: id,
                    track: ordinary.to_string(),
                },
            )
            .is_ok(),
            "an ordinary track was refused as a row"
        );
    }
}
