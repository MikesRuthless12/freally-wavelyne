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

use wavelyne_project::clip::{Clip, ClipContent};
use wavelyne_project::id::PatternId;
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::ops;
use wavelyne_project::pattern::{Pattern, PatternRow, MAX_PATTERNS, MAX_ROWS};
use wavelyne_project::source::Note;
use wavelyne_project::Project;

use crate::arrangement::{track_id, EditError};

/// ⛔⛔ **ONE NOTE OF A ROW'S SKETCH, NORMALISED.**
///
/// ▶ Owner, 2026-09-16: the rack should read like Ableton's or FL Studio's.
/// What makes those racks readable is that a row SHOWS its part -- a name and a
/// dropdown say what a row is called, not what it sounds like.
///
/// ⛔ **Normalised here rather than in the page**, because the page does not
/// know the clip's length or its pitch span and would have to ask for both to
/// draw a box. Everything is 0..1, so the strip is pure layout at any width.
///
/// ⚠ **This is a SKETCH and not the clip.** The piano roll is the editor and
/// this is a thumbnail; sending every field of every note so a 200px strip can
/// ignore them would put the whole project on the wire twice.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRowNote {
    /// Where it starts, as a fraction of the clip's length.
    pub at: f32,
    /// How long it lasts, as a fraction of the clip's length. ⚠ Never zero --
    /// a zero-width box draws nothing, and a note that exists should be visible.
    pub len: f32,
    /// Its pitch, as a fraction of the clip's own pitch span, 0 at the lowest.
    pub pitch: f32,
}

/// ⛔⛔ **HOW MANY NOTES A SKETCH CARRIES AT MOST.**
///
/// ⚠ A strip is around 200px wide and a bar of hi-hats is already more notes
/// than it has pixels. ▶ The cap is what stops a 100 000-note import putting
/// 100 000 objects through the IPC for a thumbnail nobody can count.
const MAX_SKETCH_NOTES: usize = 128;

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
    /// ⛔⛔ **WHAT KIND OF MATERIAL THE ROW'S CLIP IS** — `audio`, `midi` or
    /// `blank`, or `None` for a row with nothing in it.
    ///
    /// ▶ Owner, 2026-09-16: *"go right into the pattern's piano roll for that
    /// particular row"*, and *"the per-track individual editors"*. Which editor
    /// that is belongs to `components/editors/routing.ts` and to nowhere else —
    /// so the rack has to hand it the same three facts the arrangement does
    /// rather than deciding for itself.
    ///
    /// ⚠ **`blank` is its own word and it matters here.** A blank clip is a span
    /// waiting for a take: opening a waveform on it shows a file that does not
    /// exist, and opening a piano roll shows notes that cannot be there. The
    /// router answers `none` for it, which is why the word travels rather than
    /// an empty source id.
    pub clip_content: Option<String>,
    /// ⛔⛔ **A SKETCH OF WHAT THIS ROW PLAYS** -- see [`PatternRowNote`].
    ///
    /// ⚠ Empty for an audio row and for an empty one. Audio has no notes to
    /// sketch, and the strip draws it as a block with its name instead; the
    /// waveform belongs to the audio editor, which is one double-click away.
    pub sketch: Vec<PatternRowNote>,
    /// ⛔ **Whether the row's TRACK is a drum kit** — TASK-057.
    ///
    /// ⚠ The kit is a property of the track, not of the clip, so every clip on a
    /// drum track opens the grid rather than the roll. That is what a producer
    /// means by *"my drum track"*, and it is the third answer `editorFor` gives.
    pub drum_kit: bool,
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
    /// ⛔⛔ **THE NOTES THIS ROW PLAYS**, so the rack can put them on the
    /// timeline — `None` for an empty row or an audio one.
    ///
    /// ▶ Until 2026-09-19 a producer could build a pattern here and had **no
    /// way at all** to place it: `ArrangementEdit::PlacePattern` always made a
    /// brand new empty source. ⚠ This is the `MidiSourceId`, not the clip's
    /// id, because what gets placed is a **live reference to the notes** —
    /// place it twice, edit it once, and both placements change.
    pub source: Option<String>,
    /// ⚠ **How long the row's clip is**, so a placement of it is the same
    /// length rather than a guessed bar. `None` when there is nothing to place.
    #[ts(type = "number | null")]
    pub length_ticks: Option<u64>,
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
                    // drawing an empty row. ⛔ Since the RC review (2026-09-25) a
                    // row naming a missing track or clip is TOLERATED, not
                    // refused — a peer's row can arrive after the removal it
                    // raced, and refusing it split the room — so such rows are
                    // inert: skipped here and never rendered.
                    let track = project.track(row.track)?;
                    // ⛔ And a row whose CLIP is gone draws as a row with no
                    // clip, not as a nameless clip `Edit` cannot open.
                    let clip = row.clip.and_then(|id| project.clip(id));
                    Some(PatternRackRow {
                        track: row.track.to_string(),
                        name: track.name.clone(),
                        kind: crate::mixer::kind_name(track.kind).to_owned(),
                        devices: u32::try_from(track.chain.devices.len()).unwrap_or(u32::MAX),
                        clip: clip.map(|found| found.id.to_string()),
                        clip_name: clip.map(|found| found.name.clone()),
                        // ⚠ The same three words `arrangement.rs` puts on the wire,
                        // because the router reads one vocabulary.
                        clip_content: clip.map(|found| {
                            crate::arrangement::content_word(&found.content).to_owned()
                        }),
                        sketch: sketch_of(project, clip),
                        drum_kit: track.drum_kit,
                        choices: project
                            .clips_on(row.track)
                            .iter()
                            .map(|found| PatternRackClip {
                                id: found.id.to_string(),
                                name: found.name.clone(),
                            })
                            .collect(),
                        // ⚠ Both read off the row's own clip, so they cannot
                        // disagree with what the strip above them draws.
                        source: clip
                            .and_then(|found| found.content.midi_source())
                            .map(|id| id.to_string()),
                        length_ticks: clip.map(|found| found.length_ticks),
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
                kind: crate::mixer::kind_name(track.kind).to_owned(),
            })
            .collect(),
        max_rows: u32::try_from(MAX_ROWS).unwrap_or(u32::MAX),
        max_patterns: u32::try_from(MAX_PATTERNS).unwrap_or(u32::MAX),
    }
}

/// ⛔⛔ **THE ROW'S THUMBNAIL: ITS NOTES, NORMALISED INTO 0..1.**
///
/// ▶ Only what a strip can draw. Audio and blank clips answer an empty sketch;
/// the strip draws those as a block, because a waveform at 200px that is not the
/// audio editor's waveform would be a second, worse answer to the same question.
///
/// ⚠ **The pitch span is the CLIP'S own, not 0..127.** A bassline normalised
/// against the whole MIDI range is a flat line at the bottom of the strip; the
/// thing a producer recognises is the SHAPE, which only appears when the span is
/// the notes that are actually there. ⚠ A clip whose notes are all one pitch
/// has no span at all, so it sits at the middle rather than dividing by zero.
fn sketch_of(project: &Project, clip: Option<&Clip>) -> Vec<PatternRowNote> {
    let Some(clip) = clip else { return Vec::new() };
    let ClipContent::Midi { source_id, .. } = clip.content else {
        return Vec::new();
    };
    let Some(source) = project.midi_source(source_id) else {
        return Vec::new();
    };

    // ⚠ The clip's length, not the source's: the strip is the width of what
    // this row PLAYS, and a clip can be a window onto a longer part.
    let span = clip.length_ticks.max(1) as f32;
    let from = clip.content_offset_ticks;
    let to = from.saturating_add(clip.length_ticks);

    // ⛔ Only the notes inside the window. A source ten bars long behind a one
    // bar clip would otherwise draw nine bars of notes nobody hears.
    let mut inside: Vec<&Note> = source
        .notes
        .values()
        .filter(|note| {
            note.start_tick < to && note.start_tick.saturating_add(note.length_ticks) > from
        })
        .collect();
    inside.sort_by_key(|note| (note.start_tick, note.pitch));
    inside.truncate(MAX_SKETCH_NOTES);

    let lowest = inside.iter().map(|note| note.pitch).min().unwrap_or(0);
    let highest = inside.iter().map(|note| note.pitch).max().unwrap_or(0);
    let range = f32::from(highest.saturating_sub(lowest));

    inside
        .into_iter()
        .map(|note| {
            let at = (note.start_tick.saturating_sub(from)) as f32 / span;
            let len = note.length_ticks as f32 / span;
            PatternRowNote {
                at: at.clamp(0.0, 1.0),
                // ⚠ A floor rather than the raw fraction: a sixteenth inside a
                // sixteen bar clip rounds to zero pixels and vanishes.
                len: len.clamp(0.004, 1.0),
                pitch: if range == 0.0 {
                    0.5
                } else {
                    f32::from(note.pitch.saturating_sub(lowest)) / range
                },
            }
        })
        .collect()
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
    fn a_row_whose_clip_is_gone_offers_no_clip() {
        // ⛔ **RC review, 2026-09-25.** Rows naming something that is no longer
        // there are now TOLERATED rather than refused — a peer's row can arrive
        // after the removal it raced (see `every_arrival_order_converges`). ▶ A
        // row whose clip went must draw as a row with no clip, not as a clip
        // with no name that `Edit` then cannot open.
        let author = AuthorId::new();
        let mut project = Template::factory().open(author, 0);
        let track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        project
            .commit(ops::add_track(track), 1)
            .expect("a MIDI track commits");
        let mut pattern = Pattern::new("Verse");
        pattern.rows.push(PatternRow {
            track: track_id,
            clip: Some(wavelyne_project::ClipId::new()),
        });
        project
            .commit(ops::add_pattern(pattern), 2)
            .expect("a pattern whose row names a missing clip is tolerated");

        let drawn = view(&project);
        let Some(row) = drawn.patterns.first().and_then(|found| found.rows.first()) else {
            panic!("the row was not drawn at all: {drawn:?}");
        };
        assert_eq!(
            row.clip, None,
            "⛔ a row whose clip is gone still offered that clip's id"
        );
        assert_eq!(row.clip_name, None);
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
