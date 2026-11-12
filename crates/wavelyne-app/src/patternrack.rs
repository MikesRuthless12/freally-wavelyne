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
//!
//! # ⛔⛔ THE WAY FL STUDIO'S RACK WORKS — TASK-387B
//!
//! ▶ Owner, 2026-10-31: *"can you ensure that the "New Patterns" are added and
//! switched to more like FL Studio's"*, and *"where do i go to edit it or place
//! it on the actual "Arrangement View"?"*. His answers: drums are **one step row
//! per sound**; Place is **the whole pattern AND per row**, linked.
//!
//! - **Every MIDI row owns a part from the start** ([`PatternRow::part`]): a new
//!   pattern's rows and a row added to one get an empty part of the pattern's
//!   length, so Edit and Place work at once. The dropdown links another part.
//! - **Steps in the rack** ([`PatternRackEdit::Steps`]): a click or a drag is one
//!   operation; the page lays the steps out with the drum grid's own rules.
//! - **Place pattern** ([`place`], through the arrangement's door): every row on
//!   its own track at the playhead, one operation, each MIDI clip a reference
//!   to its part — edit the pattern and every placement changes.
//! - **The length and the grid** are the pattern's ([`Pattern::bars`],
//!   [`Pattern::grid`]).
//!
//! ⛔ **What plays a pattern is [`parts_of`]** — one function from a pattern to
//! its rows' parts and the length they run. Place builds its clips from those
//! rows, and pattern mode (TASK-387C, `crate::patternplay`) plays [`placements`]
//! — the same rows through the same builders, so the two cannot disagree.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_project::arrangements::find_clip;
use wavelyne_project::clip::{Clip, ClipContent};
use wavelyne_project::id::{MidiSourceId, PatternId, TrackId};
use wavelyne_project::op::{Edit, MidiSourceField, NoteField, OpKind, Target, Value};
use wavelyne_project::ops;
use wavelyne_project::pattern::{
    self, Pattern, PatternRow, RowPlays, GRIDS, MAX_BARS, MAX_PATTERNS, MAX_ROWS, MAX_STEPS,
};
use wavelyne_project::source::{MidiSource, Note, MAX_FINE_CENTS, MAX_NOTE_PAN};
use wavelyne_project::track::{Device, Domain, Track, TrackKind};
use wavelyne_project::{AuthorId, Project};

use crate::arrangement::{track_id, EditError};
use crate::editor::{EditorDrumLane, EditorNote, NewNote, NoteVelocity};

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
    /// ⚠ **How long the row's material is**, so a placement of it is the same
    /// length rather than a guessed bar. `None` when there is nothing to place.
    #[ts(type = "number | null")]
    pub length_ticks: Option<u64>,
    /// ⛔⛔ **THE ROW'S PART** — TASK-387B: the notes it owns, whether or not
    /// anything is placed. `None` for an audio row, and for a row from before
    /// parts (which plays its [`Self::clip`]).
    ///
    /// ⚠ When this is set, Edit opens THIS (`routing.ts`, `content: 'part'`),
    /// and [`Self::source`] is it.
    pub part: Option<String>,
    /// ⛔ **The parts this row could play instead** — TASK-387B's dropdown: the
    /// notes played on this track, by a placed clip or by this track's row in
    /// another pattern, its own included. ⚠ Empty for an audio row, which
    /// offers [`Self::choices`].
    pub parts: Vec<PatternRackClip>,
    /// ⛔ **What the steps draw and write** — only on the OPEN pattern's MIDI
    /// rows (see [`view`]'s note on why). `None` elsewhere.
    pub steps: Option<PatternRackSteps>,
    /// ⛔ **Its clip is PARKED in another arrangement** — C14 (488.2): the row
    /// plays it (C11), but it is not on this arrangement's timeline, so *Edit*
    /// cannot open it (`editor::view` finds clips on the timeline only). The page
    /// disables *Edit* and says why. `false` for a part, an empty row, and a clip
    /// on the timeline.
    pub parked: bool,
}

/// ⛔⛔ **WHAT ONE ROW'S STEPS NEED** — TASK-387B.
///
/// ▶ The drum grid's inputs, for one row: the page lays the steps out with the
/// grid's own `layout.ts` (`hitsByCell`, `swungStepTick`, `rawFor`, `rowsOf`),
/// so the rack and the grid cannot disagree about which step a hit is in.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackSteps {
    /// The notes the steps are read from: the row's part, from its start.
    pub notes: Vec<EditorNote>,
    /// ⚠ More notes than [`MAX_STEP_NOTES`] — said, never hidden.
    pub truncated: bool,
    /// ⛔ **A melodic row's step note**: the row's choice, else its part's
    /// most-used pitch, else middle C — moved into key when the lock is on.
    pub note: u8,
    /// Whether the track is a drum kit — one step row per sound.
    pub drum_kit: bool,
    /// The kit's lanes (names, mutes), as the grid reads them.
    pub lanes: Vec<EditorDrumLane>,
    /// The track's drum machine, whose pads name the sounds.
    pub machine: Option<crate::drumgrid::EditorDrumMachine>,
    /// ⛔ What each note sounds as through the track's Drum Map — empty when
    /// it has none (TASK-380B).
    pub plays: Vec<u8>,
    /// The part's swing, 0–25 (TASK-380A).
    pub swing: u8,
}

/// ⛔ **The most notes one row's steps carry**: 256 steps × 16 sounds.
pub const MAX_STEP_NOTES: usize = 4_096;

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
    /// ⛔ **Its length, in bars** — TASK-387B; for a pattern from before
    /// lengths, its longest row's.
    pub bars: u16,
    /// ⛔ **Its step grid**: 4, 8, 16 or 32.
    pub grid: u8,
    /// Its length, in ticks — what Place puts on the timeline.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// How many ticks one step is.
    #[ts(type = "number")]
    pub step_ticks: u64,
    /// ⛔ How many steps a row draws (at most [`MAX_STEPS`]).
    pub steps: u32,
    /// ⛔ **The swing its parts are laid at** — the first row's part's; the
    /// knob writes every part's (TASK-380A's rule).
    pub swing: u8,
    /// ⛔ **The most steps it may be at its grid** — TASK-398C: what a row
    /// draws ([`MAX_STEPS`]) and no more than [`MAX_BARS`] bars. The rack's
    /// dimmed steps stop here, and so does its steps control.
    pub max_steps: u32,
    /// ⛔ **How many steps one bar is**, in the song's first metre — TASK-398C:
    /// the dimmed steps past the end run to the next bar and one more.
    pub bar_steps: u32,
}

/// ⛔⛔ **WHICH PER-STEP VALUE A LANE OF THE GRAPH WRITES** — TASK-398C (owner,
/// 2026-10-31: *"with the ability to see the velocity's, etc."*).
///
/// ⚠ Velocity is not here: it goes through [`PatternRackEdit::Steps`]'
/// `velocities`, the lane the rack already had, so a sweep of it is one edit
/// exactly as before. These are the note's other values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum StepLane {
    /// Left to right, −100 to 100 (`Note::pan`).
    Pan,
    /// Fine pitch, −100 to 100 cents (`Note::fine`).
    Fine,
    /// How often it plays, 0–100 % (`Note::chance`, B5-2).
    Chance,
    /// How far its velocity may wander, 0–127 (`Note::velocity_deviation`, B5-3).
    Spread,
}

/// ⛔ **One step's new value in a lane** — its note, by id, and the value.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct StepValue {
    /// The note, by id.
    pub note: String,
    /// Its value in the lane's own units — held to the lane's range here.
    pub value: i16,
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
    /// ⛔ **Ticks per quarter note** — TASK-387B: the steps' swing is a share of
    /// a sixteenth, and the page lays it out with the drum grid's own rule,
    /// which asks for it.
    pub ppq: u32,
}

/// ⛔ **Every edit the rack can make.** One door, one operation.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
// ⚠ `rename_all_fields` too: `start_tick` is the first field of more than one
// word on this enum, and the wire is camelCase throughout (see `EditorEdit`).
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum PatternRackEdit {
    /// ⛔ **Makes a pattern, rows and all** — TASK-387B.
    ///
    /// ▶ FL's rack is one set of channels that every pattern shares, so a new
    /// pattern has the open one's rows — the same tracks, each with a FRESH
    /// empty part, at its length and grid. With nothing open, a row for every
    /// MIDI track.
    AddPattern {
        /// What to call it.
        name: String,
        /// ⚠ The pattern whose rows it takes — the open one. Optional on the
        /// wire, so a caller without one gets every MIDI track.
        #[serde(default)]
        #[ts(optional)]
        like: Option<String>,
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
    /// ⛔ **Points a row at a placed clip, or clears it** — an AUDIO row's
    /// material. ⚠ A row given a clip plays the clip, so its part (if any) is
    /// let go of in the same write: one answer to what a row plays.
    SetRowClip {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// The clip, or `None` to empty the row.
        clip: Option<String>,
    },
    /// ⛔⛔ **WHICH PART A MIDI ROW PLAYS** — TASK-387B's dropdown.
    ///
    /// ⚠ `Some` links a part already played on this track (by a placed clip, or
    /// by this track's row in another pattern) — one part in two patterns, and
    /// one edit changes both. `None` gives the row a fresh empty part.
    SetRowPart {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// The part, or `None` for a new empty one.
        part: Option<String>,
    },
    /// ⛔ **The note a melodic row's steps sit on** — TASK-387B.
    SetRowNote {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// The MIDI note, 0–127.
        note: u8,
    },
    /// ⛔⛔ **THE PATTERN'S LENGTH AND STEP GRID** — TASK-387B, one undo step:
    /// the pattern and every part of its rows, resized together.
    SetShape {
        /// Which pattern.
        pattern: String,
        /// How many bars, 1 to `MAX_BARS`.
        bars: u16,
        /// The step grid: 4, 8, 16 or 32.
        grid: u8,
    },
    /// ⛔⛔ **STEPS SWITCHED ON AND OFF, OR THEIR VELOCITIES** — TASK-387B.
    ///
    /// ▶ One click, one drag, one velocity sweep: ONE operation. The page lays
    /// the steps out with the drum grid's rules and names the notes; this
    /// writes them to the row's part, through the scale lock (a kit is exempt,
    /// `Project::in_key`). ⚠ A row with nothing yet gets its part in the same
    /// operation, so the first step of a row from before parts is one undo.
    Steps {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// Notes to add, in the part's ticks.
        add: Vec<NewNote>,
        /// Notes to take away, by id.
        remove: Vec<String>,
        /// Velocities to set, by note.
        velocities: Vec<NoteVelocity>,
    },
    /// ⛔ **The pattern's swing** — TASK-380A's rule (`drumgrid::swing_gesture`)
    /// on every part of its rows, one undo step.
    Swing {
        /// Which pattern.
        pattern: String,
        /// Whole percent past straight, 0–25.
        swing: u8,
    },
    /// ⛔⛔ **THE PATTERN'S LENGTH IN STEPS** — TASK-398C (owner, 2026-10-31:
    /// *"the same way to change the number of steps"*): the rack's row of
    /// steps dragged longer or shorter, or its steps control, one undo step —
    /// every part of its rows resized with it, as [`Self::SetShape`] does.
    ///
    /// ⚠ A whole number of bars is written as bars (`Pattern::bars`); any
    /// other count as `Pattern::length_steps`.
    SetSteps {
        /// Which pattern.
        pattern: String,
        /// How many steps, 1 to the pattern's `maxSteps`.
        steps: u16,
    },
    /// ⛔⛔ **A LANE OF THE GRAPH, DRAWN** — TASK-398C: each step's pan, fine
    /// pitch, chance or spread, the sweep as ONE operation on the row's part.
    Values {
        /// Which pattern.
        pattern: String,
        /// Which track's row.
        track: String,
        /// Which value.
        lane: StepLane,
        /// Each step's note and its new value.
        values: Vec<StepValue>,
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
///
/// ⛔⛔ **The steps are drawn for the OPEN pattern only** — TASK-387B. ▶ A row's
/// steps need its notes, and every row of every pattern on every read (the
/// rack re-reads on every change to the project) would be the whole song on the
/// wire after each note. ⚠ `open` is the page's selection, handed in the way the
/// editor is handed its ghost choice — this view still holds no selection of its
/// own, and a pattern that is not open draws as it always did.
#[must_use]
pub fn view(project: &Project, open: Option<PatternId>) -> PatternRackView {
    let patterns = project
        .patterns()
        .iter()
        .map(|pattern| {
            let shape = shape_of(project, pattern);
            let stepping = open == Some(pattern.id);
            PatternRackPattern {
                id: pattern.id.to_string(),
                name: pattern.name.clone(),
                rows: pattern
                    .rows
                    .iter()
                    .filter_map(|row| row_view(project, row, stepping, &shape))
                    .collect(),
                bars: shape.bars,
                grid: pattern.grid,
                length_ticks: shape.length_ticks,
                step_ticks: shape.step_ticks,
                steps: shape.steps,
                swing: pattern
                    .rows
                    .iter()
                    .find_map(|row| row.source(project))
                    .and_then(|id| project.midi_source(id))
                    .map_or(0, |found| found.swing),
                max_steps: shape.most,
                bar_steps: shape.bar_steps,
            }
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
        ppq: project.ppq(),
    }
}

/// One row, as the rack draws it. ⚠ `None` for a row whose track is gone.
fn row_view(
    project: &Project,
    row: &PatternRow,
    stepping: bool,
    shape: &Shape,
) -> Option<PatternRackRow> {
    // ⚠ **A row whose track is gone draws nothing** rather than drawing an
    // empty row. ⛔ Since the RC review (2026-09-25) a row naming a missing
    // track or clip is TOLERATED, not refused — a peer's row can arrive after
    // the removal it raced, and refusing it split the room — so such rows are
    // inert: skipped here and never rendered.
    let track = project.track(row.track)?;
    let plays = row.plays(project);
    // ⛔ And a row whose CLIP is gone draws as a row with no clip, not as a
    // nameless clip `Edit` cannot open (`PatternRow::plays` drops it).
    // ⛔ C11 (488.2): one parked in another arrangement is not gone — the row
    // plays it, so it draws it.
    let clip = match plays {
        RowPlays::Clip(id) => find_clip(project, id),
        _ => None,
    };
    // ⚠ C14: the row's clip when it is parked, off this arrangement's timeline.
    let parked = clip.filter(|held| project.clip(held.id).is_none());
    let part = match plays {
        RowPlays::Part(id) => project.midi_source(id),
        _ => None,
    };
    let source = row.source(project);
    let midi = track.kind == TrackKind::Midi;
    Some(PatternRackRow {
        track: row.track.to_string(),
        name: track.name.clone(),
        kind: crate::mixer::kind_name(track.kind).to_owned(),
        devices: u32::try_from(track.chain.devices.len()).unwrap_or(u32::MAX),
        clip: clip.map(|found| found.id.to_string()),
        // ⚠ **What the row plays, called** — its part's name, or its clip's.
        clip_name: part
            .map(|found| found.name.clone())
            .or_else(|| clip.map(|found| found.name.clone())),
        // ⚠ The same three words `arrangement.rs` puts on the wire, because
        // the router reads one vocabulary.
        clip_content: clip.map(|found| crate::arrangement::content_word(&found.content).to_owned()),
        sketch: match (part, clip) {
            (Some(found), _) => sketch_window(found, 0, found.length_ticks),
            (None, Some(found)) => sketch_of(project, found),
            (None, None) => Vec::new(),
        },
        drum_kit: track.drum_kit,
        choices: if midi {
            Vec::new()
        } else {
            let mut choices: Vec<PatternRackClip> = project
                .clips_on(row.track)
                .iter()
                .map(|found| PatternRackClip {
                    id: found.id.to_string(),
                    name: found.name.clone(),
                })
                .collect();
            // ⚠ C11: the row's own clip, parked in another arrangement, is still
            // what its picker shows it playing.
            if let Some(held) = parked {
                choices.push(PatternRackClip {
                    id: held.id.to_string(),
                    name: held.name.clone(),
                });
            }
            choices
        },
        // ⚠ Both read off what the row plays, so they cannot disagree with
        // what the strip above them draws.
        source: source.map(|id| id.to_string()),
        length_ticks: part
            .map(|found| found.length_ticks)
            .or_else(|| clip.map(|found| found.length_ticks)),
        part: part.map(|found| found.id.to_string()),
        parts: if midi {
            parts_on(project, row.track, source)
        } else {
            Vec::new()
        },
        steps: (stepping && midi).then(|| steps_of(project, row, track, source, shape)),
        parked: parked.is_some(),
    })
}

/// ⛔ **The parts a MIDI row on `track` could play** — its own (`current`), the
/// sources of the MIDI clips placed on the track, and this track's rows' parts
/// in every pattern; each once, in that order.
fn parts_on(
    project: &Project,
    track: TrackId,
    current: Option<MidiSourceId>,
) -> Vec<PatternRackClip> {
    let mut seen: Vec<MidiSourceId> = Vec::new();
    let mut add = |id: MidiSourceId| {
        if !seen.contains(&id) && project.midi_source(id).is_some() {
            seen.push(id);
        }
    };
    if let Some(id) = current {
        add(id);
    }
    for clip in project.clips_on(track) {
        if let Some(id) = clip.content.midi_source() {
            add(id);
        }
    }
    for pattern in project.patterns() {
        if let Some(id) = pattern
            .row_of(track)
            .and_then(|at| pattern.rows.get(at))
            .and_then(|row| row.part)
        {
            add(id);
        }
    }
    seen.into_iter()
        .filter_map(|id| project.midi_source(id))
        .map(|found| PatternRackClip {
            id: found.id.to_string(),
            name: found.name.clone(),
        })
        .collect()
}

/// ⛔ **What one row's steps need** — see [`PatternRackSteps`].
fn steps_of(
    project: &Project,
    row: &PatternRow,
    track: &wavelyne_project::track::Track,
    source: Option<MidiSourceId>,
    shape: &Shape,
) -> PatternRackSteps {
    let found = source.and_then(|id| project.midi_source(id));
    // ⚠ The notes inside the pattern's length, from the part's start: the
    // steps are the pattern, and a part longer than it draws only what plays.
    let inside: Vec<&Note> = found
        .map(|part| {
            part.notes_in_time_order()
                .into_iter()
                .filter(|note| note.start_tick < shape.length_ticks)
                .collect()
        })
        .unwrap_or_default();
    let truncated = inside.len() > MAX_STEP_NOTES;
    let empty = MidiSource::empty("", 1);
    PatternRackSteps {
        notes: inside
            .iter()
            .take(MAX_STEP_NOTES)
            .map(|note| EditorNote::from(*note))
            .collect(),
        truncated,
        note: project.in_key(row.track, row.note.unwrap_or_else(|| usual_pitch(&inside))),
        drum_kit: track.drum_kit,
        lanes: track
            .drum_lanes
            .iter()
            .map(|lane| EditorDrumLane {
                pitch: lane.pitch,
                name: lane.name.clone(),
                muted: lane.muted,
                choke_group: lane.choke_group,
                soloed: lane.soloed,
            })
            .collect(),
        machine: track
            .drum_kit
            .then(|| crate::drumgrid::machine_of(project, track))
            .flatten(),
        plays: crate::drummap::map_view(track, found.unwrap_or(&empty))
            .map(|map| map.plays)
            .unwrap_or_default(),
        swing: found.map_or(0, |part| part.swing),
    }
}

/// ⛔ **The note a melodic row's steps sit on when the producer has not said**:
/// the part's most-used pitch (the lowest of a tie), else middle C.
fn usual_pitch(notes: &[&Note]) -> u8 {
    let mut counts = [0_u32; 128];
    for note in notes {
        counts[usize::from(note.pitch.min(127))] += 1;
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    if most == 0 {
        return MIDDLE_C;
    }
    counts
        .iter()
        .position(|count| *count == most)
        .and_then(|at| u8::try_from(at).ok())
        .unwrap_or(MIDDLE_C)
}

/// ⚠ An empty melodic row's step note: middle C, MIDI 60.
const MIDDLE_C: u8 = 60;

/// ⛔ **A pattern's length and step, worked out once** — see [`shape_of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Its length in bars — said, or its longest row's.
    pub bars: u16,
    /// How many ticks a bar is, in the metre at the song's start.
    pub bar_ticks: u64,
    /// Its length in ticks.
    pub length_ticks: u64,
    /// How many ticks a step is.
    pub step_ticks: u64,
    /// How many steps a row draws, at most [`MAX_STEPS`].
    pub steps: u32,
    /// ⛔ **The most steps it may be at its grid** — TASK-398C: [`MAX_STEPS`],
    /// and no more than [`MAX_BARS`] bars of the song's first metre.
    pub most: u32,
    /// ⛔ How many whole steps one bar is — TASK-398C, at least one.
    pub bar_steps: u32,
}

/// ⛔ **The most steps a pattern may be at a step of `step_ticks`** — TASK-398C:
/// what a row draws ([`MAX_STEPS`]), and no longer than [`MAX_BARS`] bars.
fn most_steps(bar_ticks: u64, step_ticks: u64) -> u32 {
    let in_bars = u64::from(MAX_BARS) * bar_ticks / step_ticks.max(1);
    u32::try_from(in_bars)
        .unwrap_or(MAX_STEPS)
        .clamp(1, MAX_STEPS)
}

/// ⛔ **The metre a pattern's bars are counted in**: the song's first — 4/4
/// when a project somehow has none.
fn metre(project: &Project) -> (u8, u8) {
    project
        .time_sig_map()
        .first()
        .map_or((4, 4), |mark| (mark.numerator, mark.denominator))
}

/// ⛔ **How many ticks a bar and a step of `grid` are** — the two rulers a
/// pattern's length is measured with, the bar in [`metre`]'s. Each at least one.
fn rulers(project: &Project, grid: u8) -> (u64, u64) {
    let (numerator, denominator) = metre(project);
    let ppq = u64::from(project.ppq());
    let bar_ticks = (u64::from(numerator) * ppq * 4 / u64::from(denominator.max(1))).max(1);
    (bar_ticks, pattern::step_ticks(grid, project.ppq()).max(1))
}

/// ⛔⛔ **A PATTERN'S LENGTH, WRITTEN THE ONE WAY** — every rack gesture that
/// sets one (`SetShape`, `SetSteps`, a pattern made like another) writes it
/// here, never a field of its own.
///
/// ▶ The length is `length_ticks` at the pattern's grid — what [`shape_of`]
/// answers, the one reading. A file holds it in two fields, and this is the
/// one rule for them: **a whole number of bars is `bars` alone**
/// (`length_steps` 0, which every build reads), **any other length is its
/// steps** (`length_steps`) with `bars` rounded up for a build from before
/// steps. ⚠ So no gesture has to remember the sentinel, and a stale count of
/// steps can never outlive the bars a gesture just set.
fn set_length(project: &Project, pattern: &mut Pattern, length_ticks: u64) {
    let (bar_ticks, step_ticks) = rulers(project, pattern.grid);
    pattern.bars = u16::try_from(length_ticks.div_ceil(bar_ticks))
        .unwrap_or(MAX_BARS)
        .min(MAX_BARS);
    pattern.length_steps = if length_ticks.is_multiple_of(bar_ticks) {
        0
    } else {
        u16::try_from(length_ticks / step_ticks).unwrap_or(0)
    };
}

/// ⛔⛔ **A PATTERN'S LENGTH AND STEP, IN TICKS** — TASK-387B.
///
/// ⚠ **Bars through the metre at the song's start**: a pattern has no metre of
/// its own (the roll's own note on `snapTicks`), and where it will be placed is
/// not known yet. ⚠ A pattern from before lengths (`bars == 0`) is as long as
/// its longest row, in whole bars, at least one and at most [`MAX_BARS`].
///
/// ⛔⛔ **AND NO LONGER THAN THE STEPS A ROW DRAWS** — R5A-6/R5B-6, the M3
/// closeout's fifth review round (387.2, 2026-10-31). ▶ The steps were cut at
/// [`MAX_STEPS`] while the length stayed what the bars said: sixteen bars of
/// sixteenths, drawn as 256 steps in 4/4, became 320 once the song went to
/// 5/4 — and a peer's or a file's sixteen bars of thirty-seconds were 512 —
/// so the rest of the loop played where nobody could see or edit it. ⚠ The
/// bars are cut to the whole bars whose steps fit, so `steps × step_ticks`
/// is the length. ⚠ One case cannot be: a metre one bar of which is more
/// steps than a row draws (33/4 in thirty-seconds) is one bar long and drawn
/// in part.
#[must_use]
pub fn shape_of(project: &Project, pattern: &Pattern) -> Shape {
    let (bar_ticks, step_ticks) = rulers(project, pattern.grid);
    // ⛔ The most whole bars a row's steps cover — at least one.
    let fits = u16::try_from(u64::from(MAX_STEPS) * step_ticks / bar_ticks)
        .unwrap_or(MAX_BARS)
        .max(1);
    let most = most_steps(bar_ticks, step_ticks);
    let bar_steps = u32::try_from(bar_ticks / step_ticks)
        .unwrap_or(MAX_STEPS)
        .max(1);
    // ⛔⛔ TASK-398C: **a length said in steps** — twelve sixteenths, twenty —
    // is that many steps, cut to what a row draws and to sixteen bars.
    if pattern.length_steps > 0 {
        let steps = u32::from(pattern.length_steps).clamp(1, most);
        let length_ticks = u64::from(steps) * step_ticks;
        return Shape {
            bars: u16::try_from(length_ticks.div_ceil(bar_ticks))
                .unwrap_or(MAX_BARS)
                .clamp(1, MAX_BARS),
            bar_ticks,
            length_ticks,
            step_ticks,
            steps,
            most,
            bar_steps,
        };
    }
    let bars = if pattern.bars == 0 {
        let longest = pattern
            .rows
            .iter()
            .filter_map(|row| match row.plays(project) {
                RowPlays::Part(id) => project.midi_source(id).map(|found| found.length_ticks),
                // ⛔ C11: wherever it is parked.
                RowPlays::Clip(id) => find_clip(project, id).map(|found| found.length_ticks),
                RowPlays::Nothing => None,
            })
            .max()
            .unwrap_or(bar_ticks);
        u16::try_from(longest.div_ceil(bar_ticks))
            .unwrap_or(MAX_BARS)
            .clamp(1, MAX_BARS)
    } else {
        pattern.bars.min(MAX_BARS)
    }
    .min(fits);
    let length_ticks = u64::from(bars) * bar_ticks;
    Shape {
        bars,
        bar_ticks,
        length_ticks,
        step_ticks,
        steps: u32::try_from(length_ticks.div_ceil(step_ticks))
            .unwrap_or(MAX_STEPS)
            .clamp(1, MAX_STEPS),
        most,
        bar_steps,
    }
}

/// ⛔ **One row's part, and how long the pattern plays it** — [`parts_of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternPart {
    /// The row's track.
    pub track: TrackId,
    /// The notes it plays.
    pub source: MidiSourceId,
    /// How long the pattern runs, in ticks.
    pub length_ticks: u64,
}

/// ⛔⛔ **WHAT PLAYS A PATTERN: EVERY MIDI ROW'S PART, AND THE PATTERN'S
/// LENGTH** — TASK-387B, in the rack's order.
///
/// ▶ The one place that says which notes a pattern is made of. *Place pattern*
/// places these rows, and pattern mode (TASK-387C: hearing the open pattern loop
/// without placing it) plays them through [`placements`], so the two cannot
/// disagree. ⚠ A
/// row with nothing yet, an audio row and a row whose track is gone are not in
/// it: none of them has notes to play.
#[must_use]
pub fn parts_of(project: &Project, pattern: &Pattern) -> Vec<PatternPart> {
    let length_ticks = shape_of(project, pattern).length_ticks;
    pattern
        .rows
        .iter()
        .filter(|row| {
            project
                .track(row.track)
                .is_some_and(|track| track.kind == TrackKind::Midi)
        })
        .filter_map(|row| {
            Some(PatternPart {
                track: row.track,
                source: row.source(project)?,
                length_ticks,
            })
        })
        .collect()
}

/// ⛔⛔ **THE ROW'S THUMBNAIL: ITS NOTES, NORMALISED INTO 0..1.**
///
/// ▶ Only what a strip can draw. Audio and blank clips answer an empty sketch;
/// the strip draws those as a block, because a waveform at 200px that is not the
/// audio editor's waveform would be a second, worse answer to the same question.
fn sketch_of(project: &Project, clip: &Clip) -> Vec<PatternRowNote> {
    let ClipContent::Midi { source_id, .. } = clip.content else {
        return Vec::new();
    };
    let Some(source) = project.midi_source(source_id) else {
        return Vec::new();
    };
    // ⚠ The clip's length, not the source's: the strip is the width of what
    // this row PLAYS, and a clip can be a window onto a longer part.
    sketch_window(source, clip.content_offset_ticks, clip.length_ticks)
}

/// ⛔ **A window of a part, as the strip draws it** — a clip's window, or a
/// part's whole length (TASK-387B).
///
/// ⚠ **The pitch span is the WINDOW'S own, not 0..127.** A bassline normalised
/// against the whole MIDI range is a flat line at the bottom of the strip; the
/// thing a producer recognises is the SHAPE, which only appears when the span is
/// the notes that are actually there. ⚠ A window whose notes are all one pitch
/// has no span at all, so it sits at the middle rather than dividing by zero.
fn sketch_window(source: &MidiSource, from: u64, length: u64) -> Vec<PatternRowNote> {
    let span = length.max(1) as f32;
    let to = from.saturating_add(length);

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

/// ⛔ **A fresh, empty part for a row of `pattern`** — TASK-387B: named after
/// the pattern (a placement of it reads as the pattern on the timeline, as FL's
/// pattern clips do) and as long as the pattern.
fn new_part(project: &Project, pattern: &Pattern) -> MidiSource {
    MidiSource::empty(
        pattern.name.clone(),
        shape_of(project, pattern).length_ticks,
    )
}

/// Where `track`'s row sits in `pattern`, or says it is not a row of it.
fn the_row(pattern: &Pattern, track: TrackId) -> Result<usize, EditError> {
    pattern
        .row_of(track)
        .ok_or_else(|| "that track is not a row of this pattern".to_owned())
}

/// ⛔ **A MIDI track, or a sentence** — only a MIDI row has a part and steps.
fn a_midi_track(project: &Project, track: TrackId) -> Result<(), EditError> {
    match project.track(track) {
        Some(found) if found.kind == TrackKind::Midi => Ok(()),
        Some(_) => Err("only a MIDI row has a part and steps".to_owned()),
        None => Err("there is no such track".to_owned()),
    }
}

/// Parses a note id, in the producer's words.
fn note_id(text: &str) -> Result<wavelyne_project::id::NoteId, EditError> {
    wavelyne_project::id::NoteId::parse(text).ok_or_else(|| "that is not a note".to_owned())
}

/// ⛔⛔ **Turns one rack gesture into one operation.**
///
/// ⚠ `author` signs the notes a step writes — the ledger reads who wrote what
/// off the note itself (`Note::author`).
///
/// # Errors
/// Names the thing that was not there, in the producer's words.
pub fn gesture(
    project: &Project,
    author: AuthorId,
    edit: &PatternRackEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    match edit {
        PatternRackEdit::AddPattern { name, like } => {
            // ⛔ **The bound is enforced HERE as well as in the model**, because
            // a producer who has hit it needs a sentence rather than a refusal.
            if project.patterns().len() >= MAX_PATTERNS {
                return Err(format!("a project holds up to {MAX_PATTERNS} patterns"));
            }
            Ok(new_pattern(project, name, like.as_deref())?)
        }
        PatternRackEdit::RemovePattern { pattern } => {
            let id = pattern_id(pattern)?;
            if project.pattern(id).is_none() {
                return Err("there is no such pattern".to_owned());
            }
            // ⛔ **Its parts stay**, deliberately: a peer may be placing one in
            // the same moment, and a removal racing that placement is the
            // dangling reference that splits a room (S1). Unplayed, a part is
            // a few bytes in the file and plays nothing.
            Ok(ops::remove_pattern(id))
        }
        PatternRackEdit::RenamePattern { pattern, name } => {
            let mut found = a_pattern(project, pattern)?;
            let old = std::mem::replace(&mut found.name, name.clone());
            // ⚠ TASK-387B: its own parts still called by the old name follow it,
            // so the next placement reads as the pattern it is.
            let mut renamed: Vec<MidiSourceId> = Vec::new();
            let mut edits = Vec::new();
            for part in found.rows.iter().filter_map(|row| row.part) {
                let called = project
                    .midi_source(part)
                    .is_some_and(|held| held.name == old);
                if called && !renamed.contains(&part) {
                    renamed.push(part);
                    edits.extend(ops::rename_midi_source(part, name.clone()).1);
                }
            }
            edits.extend(ops::set_pattern(found).1);
            Ok((OpKind::EditPattern, edits))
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
            // ⛔⛔ TASK-387B: **a MIDI row gets its part NOW**, so Edit and
            // Place work the moment the row exists — the dead end the owner
            // reported. ⚠ The part first, then the pattern naming it: one
            // operation, so one undo takes both away.
            let mut row = PatternRow::new(id);
            let mut edits = Vec::new();
            if found_track.kind == TrackKind::Midi {
                let part = new_part(project, &found);
                row.part = Some(part.id);
                edits.extend(ops::add_midi_source(part).1);
            }
            found.rows.push(row);
            edits.extend(ops::set_pattern(found).1);
            Ok((OpKind::EditPattern, edits))
        }
        PatternRackEdit::RemoveRow { pattern, track } => {
            let mut found = a_pattern(project, pattern)?;
            let at = the_row(&found, track_id(track)?)?;
            // ⚠ Its part stays — see `RemovePattern`.
            found.rows.remove(at);
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::MoveRow { pattern, track, to } => {
            let mut found = a_pattern(project, pattern)?;
            let at = the_row(&found, track_id(track)?)?;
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
            let at = the_row(&found, track_id(track)?)?;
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
            // ⛔ One answer to what a row plays: given a clip, it lets go of
            // its part (`PatternRow::plays`).
            row.part = None;
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::SetRowPart {
            pattern,
            track,
            part,
        } => {
            let mut found = a_pattern(project, pattern)?;
            let id = track_id(track)?;
            let at = the_row(&found, id)?;
            a_midi_track(project, id)?;
            let mut edits = Vec::new();
            let chosen = match part {
                Some(text) => {
                    let source =
                        MidiSourceId::parse(text).ok_or_else(|| "that is not a part".to_owned())?;
                    if project.midi_source(source).is_none() {
                        return Err("there is no such part".to_owned());
                    }
                    source
                }
                None => {
                    let fresh = new_part(project, &found);
                    let source = fresh.id;
                    edits.extend(ops::add_midi_source(fresh).1);
                    source
                }
            };
            let Some(row) = found.rows.get_mut(at) else {
                return Err("that track is not a row of this pattern".to_owned());
            };
            row.part = Some(chosen);
            row.clip = None;
            edits.extend(ops::set_pattern(found).1);
            Ok((OpKind::EditPattern, edits))
        }
        PatternRackEdit::SetRowNote {
            pattern,
            track,
            note,
        } => {
            let mut found = a_pattern(project, pattern)?;
            let at = the_row(&found, track_id(track)?)?;
            let Some(row) = found.rows.get_mut(at) else {
                return Err("that track is not a row of this pattern".to_owned());
            };
            row.note = Some((*note).min(127));
            Ok(ops::set_pattern(found))
        }
        PatternRackEdit::SetShape {
            pattern,
            bars,
            grid,
        } => shape_gesture(project, pattern, *bars, *grid),
        PatternRackEdit::Steps {
            pattern,
            track,
            add,
            remove,
            velocities,
        } => steps_gesture(project, author, pattern, track, add, remove, velocities),
        PatternRackEdit::Swing { pattern, swing } => {
            let found = a_pattern(project, pattern)?;
            let mut parts: Vec<MidiSourceId> = Vec::new();
            for source in found.rows.iter().filter_map(|row| row.source(project)) {
                if !parts.contains(&source) {
                    parts.push(source);
                }
            }
            if parts.is_empty() {
                return Err("this pattern has no parts to swing yet".to_owned());
            }
            // ⛔ TASK-380A's rule, once per part — the field and the off-beat
            // hits it moves — in ONE operation.
            let mut edits = Vec::new();
            for source in parts {
                edits.extend(crate::drumgrid::swing_gesture(project, source, *swing)?.1);
            }
            Ok((OpKind::EditNotes, edits))
        }
        PatternRackEdit::SetSteps { pattern, steps } => {
            steps_length_gesture(project, pattern, *steps)
        }
        PatternRackEdit::Values {
            pattern,
            track,
            lane,
            values,
        } => values_gesture(project, pattern, track, *lane, values),
    }
}

/// ⛔ **A new pattern, rows and all** — see [`PatternRackEdit::AddPattern`].
fn new_pattern(
    project: &Project,
    name: &str,
    like: Option<&str>,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let mut made = Pattern::new(name);
    let rows: Vec<PatternRow> = match like {
        Some(text) => {
            let model = a_pattern(project, text)?;
            // ⛔ R5B-6: its length as `shape_of` plays it — cut to what a row
            // draws, a length in steps kept as the rack draws it (TASK-398C) —
            // and held to `SetShape`'s rule, which this copied past.
            made.grid = model.grid;
            set_length(project, &mut made, shape_of(project, &model).length_ticks);
            let (numerator, denominator) = metre(project);
            if made.length_steps == 0
                && pattern::steps_in(made.bars, made.grid, numerator, denominator) > MAX_STEPS
            {
                return Err(format!(
                    "that is more than {MAX_STEPS} steps a row — fewer bars, or a coarser grid"
                ));
            }
            model
                .rows
                .iter()
                .filter(|row| project.track(row.track).is_some())
                .map(|row| PatternRow {
                    // ⚠ The note a producer chose carries over; an audio row
                    // keeps its clip, which IS its material.
                    note: row.note,
                    clip: match row.plays(project) {
                        RowPlays::Clip(clip) => Some(clip),
                        _ => None,
                    },
                    ..PatternRow::new(row.track)
                })
                .collect()
        }
        None => project
            .tracks()
            .iter()
            .filter(|track| track.kind == TrackKind::Midi)
            .take(MAX_ROWS)
            .map(|track| PatternRow::new(track.id))
            .collect(),
    };
    let mut edits = Vec::new();
    for mut row in rows {
        // ⛔ A MIDI row gets a FRESH part — FL's channels are shared, their
        // notes are each pattern's own.
        if project
            .track(row.track)
            .is_some_and(|track| track.kind == TrackKind::Midi)
        {
            let part = new_part(project, &made);
            row.part = Some(part.id);
            row.clip = None;
            edits.extend(ops::add_midi_source(part).1);
        }
        made.rows.push(row);
    }
    edits.extend(ops::add_pattern(made).1);
    Ok((OpKind::AddPattern, edits))
}

/// ⛔ **The pattern's length and grid, its parts resized with it** — one undo
/// step. See [`PatternRackEdit::SetShape`].
fn shape_gesture(
    project: &Project,
    pattern: &str,
    bars: u16,
    grid: u8,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let mut found = a_pattern(project, pattern)?;
    if !(1..=MAX_BARS).contains(&bars) {
        return Err(format!("a pattern is 1 to {MAX_BARS} bars long"));
    }
    if !GRIDS.contains(&grid) {
        return Err("a step is a quarter, an eighth, a sixteenth or a thirty-second".to_owned());
    }
    let (numerator, denominator) = metre(project);
    if pattern::steps_in(bars, grid, numerator, denominator) > MAX_STEPS {
        return Err(format!(
            "that is more than {MAX_STEPS} steps a row — fewer bars, or a coarser grid"
        ));
    }
    // ⚠ TASK-398C: whole bars at the new grid — a length in steps was counted
    // at the old one, so Bars and Step say whole bars again.
    found.grid = grid;
    let (bar_ticks, _) = rulers(project, grid);
    set_length(project, &mut found, u64::from(bars) * bar_ticks);
    Ok((OpKind::EditPattern, resized(project, found)))
}

/// ⛔ **The pattern as it will be, and every part of its rows at its length** —
/// [`shape_gesture`]'s rule and `SetSteps`', one copy. ⚠ The parts first, then
/// the pattern; a part two rows share is resized once.
fn resized(project: &Project, found: Pattern) -> Vec<Edit> {
    let length = shape_of(project, &found).length_ticks;
    let mut done: Vec<MidiSourceId> = Vec::new();
    let mut edits = Vec::new();
    for row in &found.rows {
        let RowPlays::Part(part) = row.plays(project) else {
            continue;
        };
        let held = project.midi_source(part).map(|found| found.length_ticks);
        if held != Some(length) && !done.contains(&part) {
            done.push(part);
            edits.push(ops::edit(
                Target::MidiSourceField {
                    id: part,
                    field: MidiSourceField::LengthTicks,
                },
                Value::Ticks(length),
            ));
        }
    }
    edits.extend(ops::set_pattern(found).1);
    edits
}

/// ⛔⛔ **THE PATTERN'S LENGTH IN STEPS** — see [`PatternRackEdit::SetSteps`].
///
/// ⚠ A whole number of bars is written as bars, so a pattern dragged back to
/// sixteen sixteenths is the one-bar pattern it was, in every older build too.
fn steps_length_gesture(
    project: &Project,
    pattern: &str,
    steps: u16,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let mut found = a_pattern(project, pattern)?;
    let shape = shape_of(project, &found);
    if steps == 0 || u32::from(steps) > shape.most {
        return Err(format!(
            "a pattern is 1 to {} steps long at this grid",
            shape.most
        ));
    }
    if u32::from(steps) == shape.steps {
        return Err(format!("the pattern is already {steps} steps long"));
    }
    set_length(project, &mut found, u64::from(steps) * shape.step_ticks);
    Ok((OpKind::EditPattern, resized(project, found)))
}

/// ⛔⛔ **A LANE OF THE GRAPH, ONE OPERATION** — see [`PatternRackEdit::Values`].
///
/// ⚠ Each value is held to its lane's range rather than refused: a drag past a
/// column's end means *all the way*. ⛔ A note that is not in the row's part is
/// refused, whole — the page can send any id it likes.
fn values_gesture(
    project: &Project,
    pattern: &str,
    track: &str,
    lane: StepLane,
    values: &[StepValue],
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let found = a_pattern(project, pattern)?;
    let id = track_id(track)?;
    let at = the_row(&found, id)?;
    a_midi_track(project, id)?;
    if values.is_empty() {
        return Err("there are no values to change".to_owned());
    }
    if values.len() > MAX_STEP_NOTES {
        return Err(format!(
            "that is more than {MAX_STEP_NOTES} steps in one go"
        ));
    }
    let source = found
        .rows
        .get(at)
        .and_then(|row| row.source(project))
        .ok_or_else(|| "this row has no part yet".to_owned())?;
    let held = project
        .midi_source(source)
        .ok_or_else(|| "this row's part is gone".to_owned())?;
    let (field, lowest, highest) = lane.field();
    let mut chosen = Vec::with_capacity(values.len());
    for each in values {
        let note = note_id(&each.note)?;
        if !held.notes.contains_key(&note) {
            return Err("that note is not in this row's part".to_owned());
        }
        chosen.push((note, each.value.clamp(lowest, highest)));
    }
    Ok(ops::set_note_field(source, field, &chosen))
}

impl StepLane {
    /// ⛔ **The note field a lane draws, and its range** — one row a lane, so a
    /// new lane is one line here (`ops::set_note_field` writes them all).
    fn field(self) -> (NoteField, i16, i16) {
        let either_side = |reach: i8| (-i16::from(reach), i16::from(reach));
        match self {
            Self::Pan => {
                let (lowest, highest) = either_side(MAX_NOTE_PAN);
                (NoteField::Pan, lowest, highest)
            }
            Self::Fine => {
                let (lowest, highest) = either_side(MAX_FINE_CENTS);
                (NoteField::Fine, lowest, highest)
            }
            Self::Chance => (
                NoteField::Chance,
                0,
                i16::from(wavelyne_project::source::FULL_CHANCE),
            ),
            Self::Spread => (NoteField::VelocityDeviation, 0, 127),
        }
    }
}

/// ⛔⛔ **THE "+" KEY: A NEW INSTRUMENT ROW** — TASK-398C (owner, 2026-10-31:
/// *"the same way to add patterns with the "+" button on the bottom left"*;
/// 2026-11-02: *a NEW MIDI track with the instrument chosen in the browser,
/// in the arrangement and the mixer like any track, and a row in the open
/// pattern, all as one undo step*).
///
/// ▶ A MIDI track named `name`, `instrument` first in its chain (the browser's
/// choice, built by the command the way `device_add` builds one), its row at
/// the foot of `pattern` and the row's empty part — ONE operation, so one undo
/// takes all of it away. ⚠ Through the chain's own rule (`chain::add_device`),
/// so an effect or a note device offered here is refused in its sentence.
///
/// ⛔ **Answers the track it makes beside the gesture**, so the command can
/// name it to the page ([`PatternRackNewRow`]) — never found again by reading
/// the edits, nor by the page diffing its track list.
///
/// # Errors
/// No such pattern, a full rack, a blank name, or a device that is not an
/// instrument.
pub fn new_row(
    project: &Project,
    pattern: &str,
    name: &str,
    instrument: Option<Device>,
) -> Result<((OpKind, Vec<Edit>), TrackId), EditError> {
    let mut found = a_pattern(project, pattern)?;
    if found.rows.len() >= MAX_ROWS {
        return Err(format!("a pattern holds up to {MAX_ROWS} rows"));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err("a new row needs a name".to_owned());
    }
    let mut track = Track::new(TrackKind::Midi, name);
    if let Some(device) = instrument {
        if device.domain != Domain::Instrument {
            return Err("the + key takes an instrument".to_owned());
        }
        let (_, chained) = wavelyne_project::chain::add_device(&track, device, 0)
            .map_err(|refusal| refusal.to_string())?;
        track = chained
            .into_iter()
            .find_map(|edit| match edit.after {
                Value::Track(next) => Some(*next),
                _ => None,
            })
            .ok_or_else(|| "the instrument did not go on the new track".to_owned())?;
    }
    let id = track.id;
    let mut edits = ops::add_track(track).1;
    let part = new_part(project, &found);
    let mut row = PatternRow::new(id);
    row.part = Some(part.id);
    edits.extend(ops::add_midi_source(part).1);
    found.rows.push(row);
    edits.extend(ops::set_pattern(found).1);
    Ok(((OpKind::AddTrack, edits), id))
}

/// ⛔ **What `pattern_rack_new_row` answers** — the seam after the one
/// operation, and the track it made, so the page selects that track by name
/// (`selectStrip`) rather than by diffing its list of tracks.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternRackNewRow {
    /// The new track's id.
    pub track: String,
    /// The seam after the change, as every committing command answers.
    pub seam: crate::SeamState,
}

/// ⛔⛔ **STEPS, ONE OPERATION** — see [`PatternRackEdit::Steps`].
fn steps_gesture(
    project: &Project,
    author: AuthorId,
    pattern: &str,
    track: &str,
    add: &[NewNote],
    remove: &[String],
    velocities: &[NoteVelocity],
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let mut found = a_pattern(project, pattern)?;
    let id = track_id(track)?;
    let at = the_row(&found, id)?;
    a_midi_track(project, id)?;
    if add.len() + remove.len() + velocities.len() > MAX_STEP_NOTES {
        return Err(format!(
            "that is more than {MAX_STEP_NOTES} steps in one go"
        ));
    }
    let mut edits = Vec::new();
    let source = match found.rows.get(at).and_then(|row| row.source(project)) {
        Some(source) => source,
        None => {
            // ⛔ A row with nothing yet — one from before parts — gets its part
            // in THIS operation, so the step that made it is one undo.
            if add.is_empty() {
                return Err("there are no steps to change".to_owned());
            }
            let fresh = new_part(project, &found);
            let source = fresh.id;
            edits.extend(ops::add_midi_source(fresh).1);
            if let Some(row) = found.rows.get_mut(at) {
                row.part = Some(source);
                row.clip = None;
            }
            edits.extend(ops::set_pattern(found).1);
            source
        }
    };
    if !remove.is_empty() {
        let gone = remove
            .iter()
            .map(|text| note_id(text))
            .collect::<Result<Vec<_>, EditError>>()?;
        edits.extend(ops::remove_notes(source, &gone).1);
    }
    if !add.is_empty() {
        let made: Vec<Note> = add
            .iter()
            .map(|fresh| {
                ops::note(
                    author,
                    fresh.start_tick,
                    fresh.length_ticks.max(1),
                    // ⛔ **B5-9 — nothing may be written out of key**, by the
                    // ROW's track: a kit is exempt (`Project::in_key`).
                    project.in_key(id, fresh.pitch.min(127)),
                    fresh.velocity.clamp(1, 127),
                )
            })
            .collect();
        edits.extend(ops::add_notes(source, made).1);
    }
    if !velocities.is_empty() {
        let struck = velocities
            .iter()
            .map(|each| Ok((note_id(&each.note)?, each.velocity.clamp(1, 127))))
            .collect::<Result<Vec<_>, EditError>>()?;
        edits.extend(ops::set_velocities(source, &struck).1);
    }
    if edits.is_empty() {
        return Err("there are no steps to change".to_owned());
    }
    Ok((OpKind::EditNotes, edits))
}

/// ⛔⛔ **PLACE PATTERN: EVERY ROW ON ITS OWN TRACK, AT ONCE** — TASK-387B,
/// through the arrangement's door (`ArrangementEdit::PlaceRackPattern`).
///
/// ▶ Owner, 2026-10-31: *"Place pattern puts every row's part on its own track
/// at the playhead as one undo step, linked so editing the pattern changes every
/// placement"*. ⚠ A MIDI row's clip points at its PART ([`parts_of`]'s rows),
/// so it is a reference and not a copy; a row with nothing yet gets its part in
/// the same operation. ⚠ The owner's call for audio: an audio row's clip is
/// placed as a new clip on the same samples, and an audio row with nothing is
/// skipped.
///
/// ⚠ The order matters: new parts first, then the pattern naming them, then the
/// clips pointing at them — each edit sees the ones before it.
///
/// # Errors
/// No such pattern, or nothing in it to place.
pub(crate) fn place(
    project: &Project,
    pattern: &str,
    start_tick: u64,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    place_many(project, pattern, &[start_tick])
}

/// ⛔⛔ **[`place`] at every start of a painted stroke, as ONE operation** —
/// TASK-437O (the arrangement's picker, `palette::paint`). ⚠ A row with nothing
/// yet gets ONE new part, and every copy points at it — never a part per copy.
///
/// # Errors
/// As [`place`].
pub(crate) fn place_many(
    project: &Project,
    pattern: &str,
    starts: &[u64],
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let mut found = a_pattern(project, pattern)?;
    let length = shape_of(project, &found).length_ticks;
    let mut parts = Vec::new();
    let mut clips = Vec::new();
    let mut rewritten = false;
    for at in 0..found.rows.len() {
        let Some(row) = found.rows.get(at).cloned() else {
            continue;
        };
        let Some(track) = project.track(row.track) else {
            continue;
        };
        match track.kind {
            TrackKind::Midi => {
                // ⛔ A reference to the row's part — edit the pattern and this
                // placement changes too.
                let source = match row.source(project) {
                    Some(source) => source,
                    None => {
                        // ⚠ A row with nothing yet is placed as its new,
                        // empty part, so the steps drawn later are heard here.
                        let fresh = MidiSource::empty(found.name.clone(), length);
                        let source = fresh.id;
                        parts.extend(ops::add_midi_source(fresh).1);
                        if let Some(held) = found.rows.get_mut(at) {
                            held.part = Some(source);
                            held.clip = None;
                        }
                        rewritten = true;
                        source
                    }
                };
                let part = PatternPart {
                    track: row.track,
                    source,
                    length_ticks: length,
                };
                for &start_tick in starts {
                    clips.extend(
                        ops::add_clip(part_clip(project, &part, start_tick, &found.name)).1,
                    );
                }
            }
            TrackKind::Audio => {
                // ⚠ The owner's call (2026-10-31): an audio row is placed too,
                // as a new clip on the SAME samples; with nothing, skipped.
                for &start_tick in starts {
                    if let Some(clip) = audio_row_clip(project, &row, start_tick) {
                        clips.extend(ops::add_clip(clip).1);
                    }
                }
            }
            _ => {}
        }
    }
    if clips.is_empty() {
        return Err("this pattern has nothing to place yet".to_owned());
    }
    let mut edits = parts;
    if rewritten {
        edits.extend(ops::set_pattern(found).1);
    }
    edits.extend(clips);
    Ok((OpKind::AddClip, edits))
}

/// ⛔ **A MIDI row's placement: a clip pointing at its part** — [`place`]'s
/// rule and pattern mode's ([`placements`]), one copy.
///
/// ⚠ Named as the part is (as `ArrangementEdit::PlacePattern` names a
/// placement), or as the pattern while the part is still being made.
fn part_clip(project: &Project, part: &PatternPart, start_tick: u64, pattern: &str) -> Clip {
    let name = project
        .midi_source(part.source)
        .map_or_else(|| pattern.to_owned(), |held| held.name.clone());
    ops::pattern_clip(part.track, part.source, start_tick, part.length_ticks, name)
}

/// ⛔ **An audio row's placement: a new clip on the SAME samples** — the
/// owner's call for [`place`] (2026-10-31), and pattern mode's too. `None` for
/// a row with no audio clip (or one whose clip is gone).
///
/// ⚠ On the main lane: a copy placed from the rack is a take, not an
/// alternate. ⚠ Placed in the SONG under a comp that chooses another lane over
/// those bars, it is silent there, as any main-lane clip is; pattern mode's
/// copy has no comp (`Track::to_listen`, R5B-4), so there it is always heard.
fn audio_row_clip(project: &Project, row: &PatternRow, start_tick: u64) -> Option<Clip> {
    let RowPlays::Clip(clip) = row.plays(project) else {
        return None;
    };
    // ⛔ C11 (488.2): a clip parked in another arrangement is still the row's samples.
    let held = find_clip(project, clip).filter(|held| held.content.audio_source().is_some())?;
    Some(Clip {
        id: wavelyne_project::ClipId::new(),
        track_id: row.track,
        start_tick,
        take_lane: 0,
        ..held.clone()
    })
}

/// ⛔⛔ **WHAT PATTERN MODE PLAYS: THE PATTERN AS *PLACE PATTERN* WOULD PUT IT
/// AT `start_tick`** — TASK-387C.
///
/// ▶ Every MIDI row's part ([`parts_of`], the seam TASK-387B left for this) and
/// every audio row's clip, through the very builders [`place`] uses — so what
/// pattern mode plays and what *Place pattern* puts on the timeline cannot
/// disagree. ⚠ A MIDI row with nothing yet is not here: *Place pattern* gives it
/// a new empty part, which plays nothing either.
///
/// ⚠ An audio row plays its clip from the clip's own start, at the pattern's
/// start — and for as long as the clip runs, cut where the loop wraps.
#[must_use]
pub fn placements(project: &Project, pattern: &Pattern, start_tick: u64) -> Vec<Clip> {
    let mut clips: Vec<Clip> = parts_of(project, pattern)
        .iter()
        .map(|part| part_clip(project, part, start_tick, &pattern.name))
        .collect();
    clips.extend(
        pattern
            .rows
            .iter()
            .filter(|row| {
                project
                    .track(row.track)
                    .is_some_and(|track| track.kind == TrackKind::Audio)
            })
            .filter_map(|row| audio_row_clip(project, row, start_tick)),
    );
    clips
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::template::Template;
    // ⚠ `Track` and `TrackKind` come with `super::*` since TASK-398C.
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
        let offered = view(&project, None);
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
            part: None,
            note: None,
        });
        project
            .commit(ops::add_pattern(pattern), 2)
            .expect("a pattern whose row names a missing clip is tolerated");

        let drawn = view(&project, None);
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
            AuthorId::nil(),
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
                AuthorId::nil(),
                &PatternRackEdit::AddRow {
                    pattern: id,
                    track: ordinary.to_string(),
                },
            )
            .is_ok(),
            "an ordinary track was refused as a row"
        );
    }

    // ─────────────────────────────────────────────────────────────────────
    // ⛔⛔ TASK-387B — the rack the way FL Studio's works
    // ─────────────────────────────────────────────────────────────────────

    use wavelyne_project::history::History;
    use wavelyne_project::op::Operation;

    /// One bar of 4/4 at 960 PPQ.
    const BAR: u64 = 3_840;

    /// A melodic track, a drum-kit track playing the drum machine, and an
    /// audio track with one clip on it.
    struct Rack {
        project: Project,
        keys: TrackId,
        drums: TrackId,
        vox: TrackId,
        vox_clip: wavelyne_project::ClipId,
    }

    fn landed(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) -> Operation {
        match project.commit(gesture, at) {
            Ok(Some(operation)) => operation,
            Ok(None) => panic!("the gesture changed nothing"),
            Err(error) => panic!("the gesture was refused: {error}"),
        }
    }

    /// Runs one rack gesture through the door and commits it.
    fn rack(project: &mut Project, edit: &PatternRackEdit, at: i64) -> Operation {
        let made = gesture(project, AuthorId::nil(), edit)
            .unwrap_or_else(|refused| panic!("{edit:?} was refused: {refused}"));
        landed(project, made, at)
    }

    fn a_rack() -> Rack {
        let mut project = Project::new(AuthorId::nil(), "Beat", 0);
        let keys = Track::new(TrackKind::Midi, "Keys");
        let keys_id = keys.id;
        landed(&mut project, ops::add_track(keys), 1);
        let mut drums = Track::new(TrackKind::Midi, "Drums");
        drums.drum_kit = true;
        drums.chain.devices.push(crate::plugins::device_from(
            crate::plugins::stock_descriptor(crate::drumpads::TYPE_ID).expect("the drum machine"),
        ));
        let drums_id = drums.id;
        landed(&mut project, ops::add_track(drums), 2);
        let vox = Track::new(TrackKind::Audio, "Vox");
        let vox_id = vox.id;
        landed(&mut project, ops::add_track(vox), 3);
        let take = ops::import_audio(
            wavelyne_project::AudioSource {
                id: wavelyne_project::AudioSourceId::new(),
                name: "Take".to_owned(),
                path: None,
                embedded: false,
                channels: 2,
                sample_rate: 48_000,
                frames: 48_000,
                peaks_chunk: None,
                sha256: [0; 32],
                need: None,
                recorded: false,
            },
            vox_id,
            0,
            BAR,
            "Take",
        );
        let vox_clip = take
            .1
            .iter()
            .find_map(|edit| match edit.target {
                Target::Clip { id } => Some(id),
                _ => None,
            })
            .expect("import_audio makes a clip");
        landed(&mut project, take, 4);
        Rack {
            project,
            keys: keys_id,
            drums: drums_id,
            vox: vox_id,
            vox_clip,
        }
    }

    /// A pattern called `name` with no rows, committed; answers its id.
    fn an_empty_pattern(project: &mut Project, name: &str, at: i64) -> PatternId {
        let pattern = Pattern::new(name);
        let id = pattern.id;
        landed(project, ops::add_pattern(pattern), at);
        id
    }

    fn row_of(project: &Project, pattern: PatternId, track: TrackId) -> PatternRow {
        let found = project.pattern(pattern).expect("the pattern");
        let at = found.row_of(track).expect("the row");
        found.rows[at].clone()
    }

    fn undo(project: &mut Project, op: &Operation, at: i64) {
        let mut history = History::from_log(project.log().operations());
        history.observe(op);
        match history.undo(project, op.author, at) {
            Ok(Some(_)) => {}
            Ok(None) => panic!("there was nothing to undo"),
            Err(error) => panic!("the undo was refused: {error}"),
        }
    }

    /// ⛔ *Place pattern*, through the ARRANGEMENT's door — where every
    /// placement goes (OWNER-B3's rule, kept by TASK-387B).
    fn place_it(project: &mut Project, pattern: PatternId, start_tick: u64, at: i64) -> Operation {
        let made = crate::arrangement::gesture(
            project,
            &crate::arrangement::ArrangementEdit::PlaceRackPattern {
                pattern: pattern.to_string(),
                start_tick,
            },
        )
        .unwrap_or_else(|refused| panic!("Place pattern was refused: {refused}"));
        landed(project, made, at)
    }

    fn step(start_tick: u64, pitch: u8) -> NewNote {
        NewNote {
            start_tick,
            length_ticks: 240,
            pitch,
            velocity: 100,
        }
    }

    /// ⛔⛔ **A NEW ROW CAN BE EDITED AND PLACED AT ONCE** — the owner's report:
    /// *"when i go to edit a Guitar or Place a Guitar the button does nothing"*.
    #[test]
    fn a_new_row_owns_a_part_it_can_edit_and_place_at_once() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        let added = rack(
            &mut project,
            &PatternRackEdit::AddRow {
                pattern: verse.to_string(),
                track: keys.to_string(),
            },
            11,
        );
        let row = row_of(&project, verse, keys);
        let part = row.part.expect("⛔ a new MIDI row has no part of its own");
        let held = project
            .midi_source(part)
            .expect("the part is in the project");
        assert_eq!(held.length_ticks, BAR, "the part is the pattern's length");
        assert_eq!(project.placements_of(part), 0, "nothing was placed");

        let drawn = view(&project, Some(verse));
        let shown = &drawn.patterns[0].rows[0];
        assert_eq!(shown.part.as_deref(), Some(part.to_string().as_str()));
        assert_eq!(shown.source.as_deref(), Some(part.to_string().as_str()));
        assert_eq!(shown.length_ticks, Some(BAR), "Place has a length to place");

        // ⚠ One undo step: the row and its part go together.
        undo(&mut project, &added, 12);
        assert!(project.pattern(verse).expect("verse").rows.is_empty());
        assert!(
            project.midi_source(part).is_none(),
            "the part outlived its undo"
        );
    }

    /// ⛔ **A new pattern has the open one's rows, each with a FRESH part** —
    /// FL's rack is one set of channels every pattern shares.
    #[test]
    fn a_new_pattern_takes_the_open_ones_rows_each_with_a_fresh_part() {
        let Rack {
            mut project,
            keys,
            drums,
            vox,
            ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [keys, drums, vox].into_iter().enumerate() {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                11 + i64::try_from(at).unwrap_or(0),
            );
        }
        rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 2,
                grid: 8,
            },
            20,
        );
        rack(
            &mut project,
            &PatternRackEdit::AddPattern {
                name: "Chorus".to_owned(),
                like: Some(verse.to_string()),
            },
            21,
        );
        let chorus = project
            .patterns()
            .iter()
            .find(|found| found.name == "Chorus")
            .expect("the chorus")
            .clone();
        let tracks: Vec<TrackId> = chorus.rows.iter().map(|row| row.track).collect();
        assert_eq!(tracks, vec![keys, drums, vox], "⛔ the open pattern's rows");
        assert_eq!((chorus.bars, chorus.grid), (2, 8), "its length and grid");
        let verse_keys = row_of(&project, verse, keys).part;
        let chorus_keys = row_of(&project, chorus.id, keys).part;
        assert!(
            chorus_keys.is_some(),
            "a MIDI row of a new pattern has a part"
        );
        assert_ne!(chorus_keys, verse_keys, "⛔ a FRESH part, not the verse's");
        assert_eq!(
            chorus_keys
                .and_then(|id| project.midi_source(id))
                .map(|p| p.length_ticks),
            Some(2 * BAR)
        );
        assert_eq!(
            row_of(&project, chorus.id, vox).part,
            None,
            "audio has no part"
        );

        // ⚠ With nothing open: a row for every MIDI track.
        rack(
            &mut project,
            &PatternRackEdit::AddPattern {
                name: "Bridge".to_owned(),
                like: None,
            },
            22,
        );
        let bridge = project
            .patterns()
            .iter()
            .find(|found| found.name == "Bridge")
            .expect("the bridge");
        let tracks: Vec<TrackId> = bridge.rows.iter().map(|row| row.track).collect();
        assert_eq!(tracks, vec![keys, drums], "every MIDI track, in order");
        assert!(bridge.rows.iter().all(|row| row.part.is_some()));
    }

    /// ⛔⛔ **A STEP LANDS IN THE PART, AND A CLICK OR A DRAG IS ONE STEP OF
    /// UNDO.**
    #[test]
    fn steps_land_in_the_part_as_one_operation() {
        let Rack {
            mut project, drums, ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        rack(
            &mut project,
            &PatternRackEdit::AddRow {
                pattern: verse.to_string(),
                track: drums.to_string(),
            },
            11,
        );
        let part = row_of(&project, verse, drums).part.expect("a part");
        let before = project.log().len();
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: drums.to_string(),
                add: vec![step(0, 36), step(960, 36), step(1_920, 36), step(2_880, 36)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            12,
        );
        assert_eq!(
            project.log().len(),
            before + 1,
            "⛔ a drag of four steps is ONE operation"
        );
        let notes = &project.midi_source(part).expect("the part").notes;
        assert_eq!(notes.len(), 4, "the steps did not land in the part");
        let first = notes
            .values()
            .find(|note| note.start_tick == 0)
            .expect("the first step")
            .id;

        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: drums.to_string(),
                add: Vec::new(),
                remove: vec![first.to_string()],
                velocities: Vec::new(),
            },
            13,
        );
        let second = project
            .midi_source(part)
            .and_then(|held| held.notes.values().find(|note| note.start_tick == 960))
            .map(|note| note.id)
            .expect("the second step");
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: drums.to_string(),
                add: Vec::new(),
                remove: Vec::new(),
                velocities: vec![NoteVelocity {
                    note: second.to_string(),
                    velocity: 40,
                }],
            },
            14,
        );
        let held = project.midi_source(part).expect("the part");
        assert_eq!(held.notes.len(), 3, "the step switched off is gone");
        assert_eq!(held.notes.get(&second).map(|note| note.velocity), Some(40));
    }

    /// ⛔ **The first step of a row from before parts gives it one — in the
    /// same operation**, so that step is one undo too.
    #[test]
    fn the_first_step_of_a_row_with_nothing_gives_it_a_part_in_the_same_step() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let mut old = Pattern::new("Old");
        old.bars = 0;
        old.rows.push(PatternRow::new(keys));
        let id = old.id;
        landed(&mut project, ops::add_pattern(old), 10);
        assert_eq!(
            row_of(&project, id, keys).plays(&project),
            RowPlays::Nothing
        );

        let before = project.log().len();
        let op = rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: id.to_string(),
                track: keys.to_string(),
                add: vec![step(0, 60)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            11,
        );
        assert_eq!(project.log().len(), before + 1, "one operation");
        let part = row_of(&project, id, keys)
            .part
            .expect("⛔ the row got no part");
        assert_eq!(
            project.midi_source(part).map(|held| held.notes.len()),
            Some(1)
        );

        undo(&mut project, &op, 12);
        assert_eq!(row_of(&project, id, keys).part, None);
        assert!(project.midi_source(part).is_none());
    }

    /// ⛔ **B5-9 reaches a step**: a melodic row's step is written in key, a
    /// kit's is not (`Project::in_key`'s exemption).
    #[test]
    fn a_melodic_step_is_written_in_key_and_a_kits_is_not() {
        let Rack {
            mut project,
            keys,
            drums,
            ..
        } = a_rack();
        let settings = wavelyne_project::project::ProjectSettings {
            scale_lock: true,
            ..project.settings().clone()
        };
        landed(&mut project, ops::set_settings(settings), 5);
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [(11, keys), (12, drums)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                at,
            );
            rack(
                &mut project,
                &PatternRackEdit::Steps {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                    // ⚠ C♯ — out of C major.
                    add: vec![step(0, 61)],
                    remove: Vec::new(),
                    velocities: Vec::new(),
                },
                at + 10,
            );
        }
        let pitch = |track| {
            let part = row_of(&project, verse, track).part.expect("a part");
            project
                .midi_source(part)
                .and_then(|held| held.notes.values().next().map(|note| note.pitch))
        };
        assert_ne!(
            pitch(keys),
            Some(61),
            "⛔ a melodic step was written out of key"
        );
        assert_eq!(
            pitch(drums),
            Some(61),
            "⛔ a drum step was moved into a key"
        );
    }

    /// ⛔⛔ **PLACE PATTERN: EVERY ROW ON ITS OWN TRACK, ONE UNDO STEP,
    /// LINKED.**
    #[test]
    fn place_pattern_puts_every_row_on_its_track_as_one_undo_step() {
        let Rack {
            mut project,
            keys,
            drums,
            vox,
            vox_clip,
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [(11, keys), (12, drums), (13, vox)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                at,
            );
        }
        rack(
            &mut project,
            &PatternRackEdit::SetRowClip {
                pattern: verse.to_string(),
                track: vox.to_string(),
                clip: Some(vox_clip.to_string()),
            },
            14,
        );
        let before = project.log().len();
        let placed = place_it(&mut project, verse, 4 * BAR, 15);
        assert_eq!(
            project.log().len(),
            before + 1,
            "⛔ one operation, one undo"
        );
        for track in [keys, drums] {
            let part = row_of(&project, verse, track).part.expect("a part");
            let at_playhead: Vec<_> = project
                .clips_on(track)
                .into_iter()
                .filter(|clip| clip.start_tick == 4 * BAR)
                .collect();
            assert_eq!(at_playhead.len(), 1, "a row was not placed on its track");
            assert_eq!(
                at_playhead[0].content.midi_source(),
                Some(part),
                "⛔ the placement is not a REFERENCE to the row's part"
            );
            assert_eq!(at_playhead[0].length_ticks, BAR, "the pattern's length");
        }
        let audio = project
            .clip(vox_clip)
            .expect("the take")
            .content
            .audio_source();
        let copies: Vec<_> = project
            .clips_on(vox)
            .into_iter()
            .filter(|clip| clip.start_tick == 4 * BAR)
            .collect();
        assert_eq!(copies.len(), 1, "the audio row was not placed");
        assert_eq!(copies[0].content.audio_source(), audio, "the same samples");

        undo(&mut project, &placed, 16);
        for track in [keys, drums, vox] {
            assert!(
                project
                    .clips_on(track)
                    .iter()
                    .all(|clip| clip.start_tick != 4 * BAR),
                "the undo left a placement behind"
            );
        }
    }

    /// ⛔⛔ **EDITING THE PATTERN CHANGES EVERY PLACEMENT** — the owner's
    /// *"linked so editing the pattern changes every placement"*.
    #[test]
    fn editing_the_pattern_changes_every_placement() {
        let Rack {
            mut project, drums, ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        rack(
            &mut project,
            &PatternRackEdit::AddRow {
                pattern: verse.to_string(),
                track: drums.to_string(),
            },
            11,
        );
        for (at, start) in [(12, 0), (13, 2 * BAR)] {
            place_it(&mut project, verse, start, at);
        }
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: drums.to_string(),
                add: vec![step(0, 36)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            14,
        );
        let clips = project.clips_on(drums);
        assert_eq!(clips.len(), 2);
        for clip in clips {
            let notes = clip
                .content
                .midi_source()
                .and_then(|id| project.midi_source(id))
                .map_or(0, |held| held.notes.len());
            assert_eq!(notes, 1, "⛔ a placement did not change with the pattern");
        }
    }

    /// ⛔ **The length and the grid**, and the parts resized in the same step.
    #[test]
    fn the_shape_resizes_every_part_and_refuses_too_many_steps() {
        let Rack {
            mut project,
            keys,
            drums,
            ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [(11, keys), (12, drums)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                at,
            );
        }
        let before = project.log().len();
        rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 4,
                grid: 16,
            },
            13,
        );
        assert_eq!(project.log().len(), before + 1, "one operation");
        for track in [keys, drums] {
            let part = row_of(&project, verse, track).part.expect("a part");
            assert_eq!(
                project.midi_source(part).map(|held| held.length_ticks),
                Some(4 * BAR),
                "⛔ a row's part was not resized with the pattern"
            );
        }
        let drawn = view(&project, None);
        assert_eq!(drawn.patterns[0].steps, 64);
        assert_eq!(drawn.patterns[0].length_ticks, 4 * BAR);
        // ⚠ Sixteen bars of 1/32 is 512 steps a row: refused, with a sentence.
        assert!(gesture(
            &project,
            AuthorId::nil(),
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 16,
                grid: 32,
            },
        )
        .is_err());
    }

    /// ⛔ **The dropdown links another part, or gives a fresh one.**
    #[test]
    fn a_row_links_another_part_or_takes_a_fresh_one() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        let chorus = an_empty_pattern(&mut project, "Chorus", 11);
        for (at, pattern) in [(12, verse), (13, chorus)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: pattern.to_string(),
                    track: keys.to_string(),
                },
                at,
            );
        }
        let verse_part = row_of(&project, verse, keys).part.expect("a part");
        // ⚠ The verse's part is offered to the chorus's row.
        let drawn = view(&project, None);
        let offered: Vec<&str> = drawn.patterns[1].rows[0]
            .parts
            .iter()
            .map(|part| part.id.as_str())
            .collect();
        assert!(offered.contains(&verse_part.to_string().as_str()));

        rack(
            &mut project,
            &PatternRackEdit::SetRowPart {
                pattern: chorus.to_string(),
                track: keys.to_string(),
                part: Some(verse_part.to_string()),
            },
            14,
        );
        assert_eq!(
            row_of(&project, chorus, keys).part,
            Some(verse_part),
            "linked"
        );
        rack(
            &mut project,
            &PatternRackEdit::SetRowPart {
                pattern: chorus.to_string(),
                track: keys.to_string(),
                part: None,
            },
            15,
        );
        let fresh = row_of(&project, chorus, keys).part.expect("a fresh part");
        assert_ne!(fresh, verse_part, "a fresh part, not the linked one");
    }

    /// ⛔ **The steps are the OPEN pattern's**, and a melodic row's note is its
    /// part's most-used pitch, or middle C, or the producer's.
    #[test]
    fn the_open_patterns_rows_carry_their_steps() {
        let Rack {
            mut project,
            keys,
            drums,
            ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [(11, keys), (12, drums)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                at,
            );
        }
        let closed = view(&project, None);
        assert!(closed.patterns[0]
            .rows
            .iter()
            .all(|row| row.steps.is_none()));
        let open = view(&project, Some(verse));
        let keys_steps = open.patterns[0].rows[0].steps.as_ref().expect("steps");
        assert_eq!(
            keys_steps.note, 60,
            "an empty melodic row steps on middle C"
        );
        assert!(!keys_steps.drum_kit);
        let drum_steps = open.patterns[0].rows[1].steps.as_ref().expect("steps");
        assert!(drum_steps.drum_kit);
        assert_eq!(
            drum_steps
                .machine
                .as_ref()
                .map(|machine| machine.pads.len()),
            Some(16),
            "a drum row opens out into its machine's pads"
        );

        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: keys.to_string(),
                add: vec![step(0, 67), step(240, 67), step(480, 64)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            13,
        );
        let open = view(&project, Some(verse));
        let keys_steps = open.patterns[0].rows[0].steps.as_ref().expect("steps");
        assert_eq!(keys_steps.note, 67, "the part's most-used pitch");
        assert_eq!(keys_steps.notes.len(), 3);
        rack(
            &mut project,
            &PatternRackEdit::SetRowNote {
                pattern: verse.to_string(),
                track: keys.to_string(),
                note: 48,
            },
            14,
        );
        let open = view(&project, Some(verse));
        assert_eq!(
            open.patterns[0].rows[0].steps.as_ref().map(|s| s.note),
            Some(48)
        );
    }

    /// ⛔ **A row from before parts still plays its clip** — no migration.
    #[test]
    fn a_row_from_before_parts_still_plays_its_clip() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let source = MidiSource::empty("Riff", BAR);
        let source_id = source.id;
        landed(&mut project, ops::add_midi_source(source), 5);
        let place = ops::place_pattern(keys, source_id, 0, BAR, "Riff");
        let clip = place
            .1
            .iter()
            .find_map(|edit| match edit.target {
                Target::Clip { id } => Some(id),
                _ => None,
            })
            .expect("a clip");
        landed(&mut project, place, 6);
        let mut old = Pattern::new("Old");
        old.rows.push(PatternRow {
            clip: Some(clip),
            ..PatternRow::new(keys)
        });
        let id = old.id;
        landed(&mut project, ops::add_pattern(old), 7);
        let drawn = view(&project, Some(id));
        let row = &drawn.patterns[0].rows[0];
        assert_eq!(
            row.clip.as_deref(),
            Some(clip.to_string().as_str()),
            "Edit opens the clip"
        );
        assert_eq!(row.part, None);
        assert_eq!(row.source.as_deref(), Some(source_id.to_string().as_str()));
        assert!(row.steps.is_some(), "its steps read the clip's notes");
    }

    /// ⛔⛔ C11 (488.2): **A ROW WHOSE CLIP IS PARKED IN ANOTHER ARRANGEMENT STILL PLAYS IT.**
    /// ▶ A rack row's clip was looked up on the timeline only: after a switch of
    /// arrangement a row bound to a clip the first one holds drew empty, pattern mode
    /// played nothing for it, and *Place pattern* gave the MIDI row a NEW EMPTY part —
    /// so back in the first arrangement the row played nothing there either.
    #[test]
    fn a_row_whose_clip_is_parked_in_another_arrangement_still_plays_it() {
        use wavelyne_project::arrangements;
        let Rack {
            mut project,
            keys,
            vox,
            vox_clip,
            ..
        } = a_rack();
        let mut riff = MidiSource::empty("Riff", BAR * 2);
        let note = ops::note(AuthorId::nil(), 0, 240, 60, 100);
        riff.notes.insert(note.id, note);
        let riff_id = riff.id;
        landed(&mut project, ops::add_midi_source(riff), 5);
        let place = ops::place_pattern(keys, riff_id, 0, BAR * 2, "Riff");
        let clip = place
            .1
            .iter()
            .find_map(|edit| match edit.target {
                Target::Clip { id } => Some(id),
                _ => None,
            })
            .expect("a clip");
        landed(&mut project, place, 6);
        // ⚠ Rows from before parts (a clip each), and a length "not said": its longest row's.
        let mut old = Pattern::new("Old");
        old.bars = 0;
        old.rows.push(PatternRow {
            clip: Some(clip),
            ..PatternRow::new(keys)
        });
        old.rows.push(PatternRow {
            clip: Some(vox_clip),
            ..PatternRow::new(vox)
        });
        let id = old.id;
        landed(&mut project, ops::add_pattern(old), 7);
        let bound = row_of(&project, id, keys);

        // A second arrangement on the timeline: both clips are parked in the first.
        let made = arrangements::add(&project, "Live", "Album").expect("a second arrangement");
        landed(&mut project, made, 8);
        assert!(
            project.clip(clip).is_none() && project.clip(vox_clip).is_none(),
            "the fixture parks the clips"
        );

        // ⛔ The rack draws what each row plays, and the pattern its longest row's length.
        assert_eq!(bound.plays(&project), RowPlays::Clip(clip));
        let drawn = view(&project, Some(id));
        let pattern = &drawn.patterns[0];
        assert_eq!(
            pattern.bars, 2,
            "⛔ the pattern's length lost its parked row"
        );
        assert_eq!(
            pattern.rows[0].source.as_deref(),
            Some(riff_id.to_string().as_str()),
            "⛔ the MIDI row draws empty"
        );
        assert_eq!(pattern.rows[0].clip_name.as_deref(), Some("Riff"));
        assert_eq!(pattern.rows[1].clip_name.as_deref(), Some("Take"));
        assert!(
            pattern.rows[1]
                .choices
                .iter()
                .any(|choice| choice.id == vox_clip.to_string()),
            "⛔ the audio row's picker does not hold the clip it plays"
        );

        // ⛔ Pattern mode plays both rows.
        let playing = placements(&project, &the_pattern(&project, id), 0);
        assert!(
            playing
                .iter()
                .any(|each| each.content.midi_source() == Some(riff_id)),
            "⛔ pattern mode plays nothing for the MIDI row: {playing:?}"
        );
        assert!(
            playing
                .iter()
                .any(|each| each.track_id == vox && each.content.audio_source().is_some()),
            "⛔ pattern mode plays nothing for the audio row"
        );

        // ⛔ Place pattern places the row's notes and leaves the row as it was.
        place_it(&mut project, id, 0, 9);
        assert_eq!(
            row_of(&project, id, keys),
            bound,
            "⛔ Place pattern rewrote the row onto a new empty part"
        );
        assert!(project
            .clips_on(keys)
            .iter()
            .any(|each| each.content.midi_source() == Some(riff_id)));
        assert!(
            project
                .clips_on(vox)
                .iter()
                .any(|each| each.content.audio_source().is_some()),
            "⛔ Place pattern left the audio row out"
        );

        // ⛔ And back in the first arrangement the row plays its clip, as it always did.
        let album = arrangements::list(&project)
            .iter()
            .find(|entry| entry.name == "Album")
            .map(|entry| entry.id)
            .expect("the first arrangement");
        let back = arrangements::switch_to(&project, album).expect("the switch back");
        landed(&mut project, back, 10);
        assert_eq!(
            row_of(&project, id, keys).plays(&project),
            RowPlays::Clip(clip)
        );
        assert_eq!(row_of(&project, id, keys).source(&project), Some(riff_id));
    }

    /// ⛔ C14 (488.2): **A ROW WHOSE CLIP IS PARKED SAYS SO.** ▶ After C11 such a
    /// row draws its clip, so the page's *Edit* was live, but *Edit* opens the
    /// clip by id and the editor finds clips on the timeline only: it answered
    /// *"there is no such clip"*. The view now says which rows are parked, and a
    /// part, an empty row and a clip on the timeline never are.
    #[test]
    fn a_row_whose_clip_is_parked_says_it_is_parked() {
        use wavelyne_project::arrangements;
        let Rack {
            mut project,
            keys,
            drums,
            vox,
            vox_clip,
        } = a_rack();
        let riff = MidiSource::empty("Riff", BAR);
        let riff_id = riff.id;
        landed(&mut project, ops::add_midi_source(riff), 5);
        let place = ops::place_pattern(keys, riff_id, 0, BAR, "Riff");
        let clip = place
            .1
            .iter()
            .find_map(|edit| match edit.target {
                Target::Clip { id } => Some(id),
                _ => None,
            })
            .expect("a clip");
        landed(&mut project, place, 6);
        let groove = MidiSource::empty("Groove", BAR);
        let groove_id = groove.id;
        landed(&mut project, ops::add_midi_source(groove), 7);
        // Two rows that play a clip each (from before parts), and one that plays a part.
        let mut old = Pattern::new("Old");
        old.rows.push(PatternRow {
            clip: Some(clip),
            ..PatternRow::new(keys)
        });
        old.rows.push(PatternRow {
            clip: Some(vox_clip),
            ..PatternRow::new(vox)
        });
        old.rows.push(PatternRow {
            part: Some(groove_id),
            ..PatternRow::new(drums)
        });
        let id = old.id;
        landed(&mut project, ops::add_pattern(old), 8);
        let parked = |project: &Project| -> Vec<(String, bool)> {
            view(project, Some(id)).patterns[0]
                .rows
                .iter()
                .map(|row| (row.name.clone(), row.parked))
                .collect()
        };
        let none = vec![
            ("Keys".to_owned(), false),
            ("Vox".to_owned(), false),
            ("Drums".to_owned(), false),
        ];
        assert_eq!(parked(&project), none, "nothing is parked on the timeline");

        // A second arrangement on the timeline: both clips are parked in the first.
        let made = arrangements::add(&project, "Live", "Album").expect("a second arrangement");
        landed(&mut project, made, 9);
        assert!(project.clip(clip).is_none() && project.clip(vox_clip).is_none());
        assert_eq!(
            parked(&project),
            vec![
                ("Keys".to_owned(), true),
                ("Vox".to_owned(), true),
                ("Drums".to_owned(), false),
            ],
            "⛔ a row whose clip is parked does not say so (a part never is)"
        );
        let drawn = view(&project, Some(id));
        assert_eq!(
            drawn.patterns[0].rows[0].clip.as_deref(),
            Some(clip.to_string().as_str()),
            "the parked row still draws its clip (C11)"
        );

        // ⛔ Back in the first arrangement, nothing is parked.
        let album = arrangements::list(&project)
            .iter()
            .find(|entry| entry.name == "Album")
            .map(|entry| entry.id)
            .expect("the first arrangement");
        let back = arrangements::switch_to(&project, album).expect("the switch back");
        landed(&mut project, back, 10);
        assert_eq!(parked(&project), none, "the switch back still says parked");
    }

    /// ⛔ **The pattern's swing reaches every part, in one step.**
    #[test]
    fn the_swing_reaches_every_part_in_one_step() {
        let Rack {
            mut project,
            keys,
            drums,
            ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [(11, keys), (12, drums)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                at,
            );
        }
        let before = project.log().len();
        rack(
            &mut project,
            &PatternRackEdit::Swing {
                pattern: verse.to_string(),
                swing: 16,
            },
            13,
        );
        assert_eq!(project.log().len(), before + 1);
        for track in [keys, drums] {
            let part = row_of(&project, verse, track).part.expect("a part");
            assert_eq!(project.midi_source(part).map(|held| held.swing), Some(16));
        }
        assert_eq!(view(&project, None).patterns[0].swing, 16);
    }

    /// ⛔ **`parts_of` — the seam TASK-387C's pattern-mode playback reads**: every
    /// MIDI row's part and the pattern's length, in the rack's order.
    #[test]
    fn parts_of_lists_the_rows_parts_and_the_length() {
        let Rack {
            mut project,
            keys,
            drums,
            vox,
            ..
        } = a_rack();
        let verse = an_empty_pattern(&mut project, "Verse", 10);
        for (at, track) in [(11, drums), (12, vox), (13, keys)] {
            rack(
                &mut project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                at,
            );
        }
        let pattern = project.pattern(verse).expect("verse").clone();
        let parts = parts_of(&project, &pattern);
        let tracks: Vec<TrackId> = parts.iter().map(|part| part.track).collect();
        assert_eq!(tracks, vec![drums, keys], "MIDI rows only, in order");
        assert!(parts.iter().all(|part| part.length_ticks == BAR));
    }

    /// ⚠ Renaming a pattern renames the parts still called by its old name.
    #[test]
    fn renaming_a_pattern_renames_its_own_parts() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        rack(
            &mut project,
            &PatternRackEdit::AddPattern {
                name: "Verse".to_owned(),
                like: None,
            },
            10,
        );
        let id = project.patterns()[0].id;
        rack(
            &mut project,
            &PatternRackEdit::RenamePattern {
                pattern: id.to_string(),
                name: "Hook".to_owned(),
            },
            11,
        );
        let part = row_of(&project, id, keys).part.expect("a part");
        assert_eq!(
            project.midi_source(part).map(|held| held.name.as_str()),
            Some("Hook")
        );
    }

    // ─────────────────────────────────────────────────────────────────────
    // ⛔⛔ TASK-387B — a row's part, open in the editor
    // ─────────────────────────────────────────────────────────────────────

    /// A pattern with a row for each of `tracks`; answers its id.
    fn a_pattern_of(project: &mut Project, tracks: &[TrackId]) -> PatternId {
        let verse = an_empty_pattern(project, "Verse", 10);
        for (at, track) in tracks.iter().enumerate() {
            rack(
                project,
                &PatternRackEdit::AddRow {
                    pattern: verse.to_string(),
                    track: track.to_string(),
                },
                11 + i64::try_from(at).unwrap_or(0),
            );
        }
        verse
    }

    /// ⛔⛔ **Edit opens a new row's part at once** — no clip, the whole part,
    /// the row's track deciding the roll or the grid.
    #[test]
    fn a_rows_part_opens_in_the_editor_with_no_clip() {
        let Rack {
            mut project,
            keys,
            drums,
            vox,
            ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys, drums]);
        let part = row_of(&project, verse, keys).part.expect("a part");
        let open = crate::editor::part_view(
            &project,
            &part.to_string(),
            &keys.to_string(),
            &crate::editor::GhostSource::None,
        )
        .unwrap_or_else(|refused| panic!("⛔ a row's part did not open: {refused}"));
        assert_eq!(open.clip, None, "a part has no clip");
        assert_eq!(open.source_id, part.to_string());
        assert_eq!((open.window_start_tick, open.window_length_ticks), (0, BAR));
        assert!(!open.drum_kit);
        assert!(open.automation.is_empty(), "a part is on no timeline");

        let kit = row_of(&project, verse, drums).part.expect("a part");
        let grid = crate::editor::part_view(
            &project,
            &kit.to_string(),
            &drums.to_string(),
            &crate::editor::GhostSource::None,
        )
        .expect("the kit's part opens");
        assert!(grid.drum_kit, "a kit's part opens the GRID");
        assert!(grid.drum_machine.is_some());
        assert!(
            crate::editor::part_view(
                &project,
                &part.to_string(),
                &vox.to_string(),
                &crate::editor::GhostSource::None,
            )
            .is_err(),
            "a part on an audio track"
        );
    }

    /// ⛔ **A step switched on plays its sound** — the owner's call: the part's
    /// note, through the row's track.
    #[test]
    fn a_parts_note_auditions_through_its_track() {
        let Rack {
            mut project, drums, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[drums]);
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: drums.to_string(),
                add: vec![step(240, 38)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            20,
        );
        let part = row_of(&project, verse, drums).part.expect("a part");
        let note = project
            .midi_source(part)
            .and_then(|held| held.notes.values().next().map(|note| note.id))
            .expect("the step");
        let heard = crate::editor::audition_part(
            &project,
            &part.to_string(),
            &drums.to_string(),
            &note.to_string(),
        )
        .expect("⛔ the step's note did not audition");
        assert_eq!(heard.pitch, 38);
        assert_eq!(heard.velocity, 100);
        assert!(heard.hold_ms > 0 && heard.hold_ms <= crate::editor::MAX_AUDITION_MS);
    }

    /// ⛔ **B5-9 reaches a part open in the roll** — a melodic row's, written in
    /// key though nothing plays it on the timeline yet.
    #[test]
    fn the_roll_on_an_unplaced_part_writes_in_key() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let settings = wavelyne_project::project::ProjectSettings {
            scale_lock: true,
            ..project.settings().clone()
        };
        landed(&mut project, ops::set_settings(settings), 5);
        let verse = a_pattern_of(&mut project, &[keys]);
        let part = row_of(&project, verse, keys).part.expect("a part");
        let drawn = crate::editor::gesture(
            &project,
            AuthorId::nil(),
            &crate::editor::EditorEdit::AddNotes {
                source: part.to_string(),
                notes: vec![step(0, 61)],
            },
        )
        .expect("a note");
        landed(&mut project, drawn, 20);
        let pitch = project
            .midi_source(part)
            .and_then(|held| held.notes.values().next().map(|note| note.pitch));
        assert_ne!(
            pitch,
            Some(61),
            "⛔ the roll wrote an unplaced part out of key"
        );
    }

    /// ⛔ **The rack's ghosts reach a part** — the other rows of its pattern.
    #[test]
    fn a_parts_rack_ghosts_are_the_other_rows() {
        let Rack {
            mut project,
            keys,
            drums,
            ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys, drums]);
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: drums.to_string(),
                add: vec![step(0, 36), step(960, 38)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            20,
        );
        let part = row_of(&project, verse, keys).part.expect("a part");
        let open = crate::editor::part_view(
            &project,
            &part.to_string(),
            &keys.to_string(),
            &crate::editor::GhostSource::Rack,
        )
        .expect("opens");
        let mut drawn: Vec<(i64, u8)> = open
            .ghosts
            .iter()
            .map(|ghost| (ghost.start_tick, ghost.pitch))
            .collect();
        drawn.sort_unstable();
        assert_eq!(
            drawn,
            vec![(0, 36), (960, 38)],
            "⛔ the drums were not behind the keys"
        );
    }

    // ─────────────────────────────────────────────────────────────────────
    // ⛔⛔ TASK-398C — the rack polished the way FL Studio's Channel Rack is
    // ─────────────────────────────────────────────────────────────────────

    /// The pattern as the model holds it now.
    fn the_pattern(project: &Project, id: PatternId) -> Pattern {
        project.pattern(id).cloned().expect("the pattern")
    }

    /// ⛔⛔ **The row of steps dragged to twelve: one edit, every part with it.**
    #[test]
    fn task_398c_a_pattern_is_dragged_to_twelve_steps_in_one_undo() {
        let Rack {
            mut project,
            keys,
            drums,
            ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys, drums]);
        let dragged = rack(
            &mut project,
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 12,
            },
            20,
        );
        let held = the_pattern(&project, verse);
        assert_eq!(held.length_steps, 12, "the length in steps was not kept");
        let shape = shape_of(&project, &held);
        assert_eq!((shape.steps, shape.length_ticks), (12, 12 * 240));
        for track in [keys, drums] {
            let part = row_of(&project, verse, track).part.expect("a part");
            assert_eq!(
                project.midi_source(part).map(|found| found.length_ticks),
                Some(12 * 240),
                "a row's part was not resized with the pattern"
            );
        }
        let drawn = view(&project, Some(verse));
        assert_eq!(drawn.patterns[0].steps, 12, "the rack draws twelve steps");
        assert_eq!(drawn.patterns[0].length_ticks, 12 * 240);
        // ⛔ What Place puts down and pattern mode plays is twelve steps long.
        assert!(placements(&project, &held, 0)
            .iter()
            .all(|clip| clip.length_ticks == 12 * 240));

        undo(&mut project, &dragged, 21);
        let back = the_pattern(&project, verse);
        assert_eq!((back.length_steps, back.bars), (0, 1), "one undo, one drag");
        assert_eq!(shape_of(&project, &back).steps, 16);
    }

    /// ⛔ **A whole number of bars is written as bars** — one way to say it.
    #[test]
    fn task_398c_a_whole_number_of_bars_is_written_as_bars() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        rack(
            &mut project,
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 32,
            },
            20,
        );
        let held = the_pattern(&project, verse);
        assert_eq!((held.bars, held.length_steps), (2, 0));
        assert_eq!(shape_of(&project, &held).steps, 32);
    }

    /// ⛔ **A length is written one way, by every gesture that sets one**
    /// (ALT#13): twelve sixteenths are twelve steps with their bar rounded up
    /// for an older build — dragged, and in a pattern made like that one —
    /// and Bars and Step say whole bars again, the steps gone.
    #[test]
    fn a_patterns_length_is_written_one_way_by_every_gesture() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        rack(
            &mut project,
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 12,
            },
            20,
        );
        let held = the_pattern(&project, verse);
        assert_eq!((held.bars, held.length_steps), (1, 12));
        rack(
            &mut project,
            &PatternRackEdit::AddPattern {
                name: "Chorus".to_owned(),
                like: Some(verse.to_string()),
            },
            21,
        );
        let chorus = project
            .patterns()
            .iter()
            .find(|pattern| pattern.name == "Chorus")
            .cloned()
            .expect("the chorus");
        assert_eq!((chorus.bars, chorus.length_steps), (1, 12), "made like it");
        assert_eq!(shape_of(&project, &chorus).length_ticks, 12 * 240);
        rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 2,
                grid: pattern::SIXTEENTH,
            },
            22,
        );
        let held = the_pattern(&project, verse);
        assert_eq!((held.bars, held.length_steps), (2, 0), "Bars and Step");
        assert_eq!(shape_of(&project, &held).steps, 32);
    }

    /// ⛔ **The steps stop where a row can draw them, and at sixteen bars.**
    #[test]
    fn task_398c_the_steps_stop_at_the_models_caps() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        let drawn = view(&project, Some(verse));
        assert_eq!(
            (drawn.patterns[0].max_steps, drawn.patterns[0].bar_steps),
            (256, 16),
            "sixteenths in 4/4: 256 steps at most, sixteen a bar"
        );
        for steps in [0, 257] {
            assert!(
                gesture(
                    &project,
                    AuthorId::nil(),
                    &PatternRackEdit::SetSteps {
                        pattern: verse.to_string(),
                        steps,
                    },
                )
                .is_err(),
                "{steps} steps were taken"
            );
        }
        // ⚠ Quarters: sixteen bars is 64 steps, under 256 — the bars cap.
        rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 1,
                grid: 4,
            },
            21,
        );
        let quarters = view(&project, Some(verse));
        assert_eq!(
            (
                quarters.patterns[0].max_steps,
                quarters.patterns[0].bar_steps
            ),
            (64, 4)
        );
        assert!(gesture(
            &project,
            AuthorId::nil(),
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 65,
            },
        )
        .is_err());
        // ⚠ The negative control: just under the cap.
        rack(
            &mut project,
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 63,
            },
            22,
        );
        assert_eq!(shape_of(&project, &the_pattern(&project, verse)).steps, 63);
    }

    /// ⚠ **A new grid goes back to whole bars** — a step is one grid division.
    #[test]
    fn task_398c_a_new_grid_goes_back_to_whole_bars() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        rack(
            &mut project,
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 12,
            },
            20,
        );
        rack(
            &mut project,
            &PatternRackEdit::SetShape {
                pattern: verse.to_string(),
                bars: 1,
                grid: 8,
            },
            21,
        );
        let held = the_pattern(&project, verse);
        assert_eq!((held.length_steps, held.bars, held.grid), (0, 1, 8));
    }

    /// ⛔ **A new pattern keeps the open one's length in steps.**
    #[test]
    fn task_398c_a_new_pattern_keeps_the_open_ones_steps() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        rack(
            &mut project,
            &PatternRackEdit::SetSteps {
                pattern: verse.to_string(),
                steps: 20,
            },
            20,
        );
        rack(
            &mut project,
            &PatternRackEdit::AddPattern {
                name: "Hook".to_owned(),
                like: Some(verse.to_string()),
            },
            21,
        );
        let hook = project
            .patterns()
            .iter()
            .find(|found| found.name == "Hook")
            .cloned()
            .expect("the new pattern");
        assert_eq!(shape_of(&project, &hook).steps, 20);
        let part = hook.rows[0].part.expect("a fresh part");
        assert_eq!(
            project.midi_source(part).map(|found| found.length_ticks),
            Some(20 * 240)
        );
    }

    /// ⛔⛔ **A lane of the graph drawn: ONE operation, held to its range.**
    #[test]
    fn task_398c_a_lane_sweep_is_one_operation_held_to_its_range() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        rack(
            &mut project,
            &PatternRackEdit::Steps {
                pattern: verse.to_string(),
                track: keys.to_string(),
                add: vec![step(0, 60), step(240, 60)],
                remove: Vec::new(),
                velocities: Vec::new(),
            },
            20,
        );
        let part = row_of(&project, verse, keys).part.expect("a part");
        let ids: Vec<String> = project
            .midi_source(part)
            .expect("the part")
            .notes_in_time_order()
            .iter()
            .map(|note| note.id.to_string())
            .collect();
        let sweep = |lane: StepLane, values: [i16; 2]| PatternRackEdit::Values {
            pattern: verse.to_string(),
            track: keys.to_string(),
            lane,
            values: ids
                .iter()
                .zip(values)
                .map(|(note, value)| StepValue {
                    note: note.clone(),
                    value,
                })
                .collect(),
        };
        let panned = rack(&mut project, &sweep(StepLane::Pan, [-50, 300]), 21);
        assert_eq!(panned.edits.len(), 2, "two steps, one operation");
        rack(&mut project, &sweep(StepLane::Fine, [-200, 25]), 22);
        rack(&mut project, &sweep(StepLane::Chance, [40, 120]), 23);
        rack(&mut project, &sweep(StepLane::Spread, [-3, 30]), 24);
        let read = |project: &Project| -> Vec<(i8, i8, u8, u8)> {
            project
                .midi_source(part)
                .expect("the part")
                .notes_in_time_order()
                .iter()
                .map(|note| (note.pan, note.fine, note.chance, note.velocity_deviation))
                .collect()
        };
        assert_eq!(
            read(&project),
            vec![(-50, -100, 40, 0), (100, 25, 100, 30)],
            "each value held to its lane's range"
        );
        let drawn = view(&project, Some(verse));
        let notes = &drawn.patterns[0].rows[0]
            .steps
            .as_ref()
            .expect("steps")
            .notes;
        assert_eq!(
            (notes[0].pan, notes[0].fine),
            (-50, -100),
            "the steps carry what the graph draws"
        );

        // ⛔ A note that is not in this row's part is refused, whole.
        let stray = PatternRackEdit::Values {
            pattern: verse.to_string(),
            track: keys.to_string(),
            lane: StepLane::Pan,
            values: vec![StepValue {
                note: wavelyne_project::id::NoteId::new().to_string(),
                value: 10,
            }],
        };
        assert!(gesture(&project, AuthorId::nil(), &stray).is_err());
        assert!(
            gesture(&project, AuthorId::nil(), &sweep(StepLane::Pan, [-50, 100]))
                .map(|(_, edits)| !edits.is_empty())
                .unwrap_or(false),
            "the negative control: the row's own notes are taken"
        );
    }

    /// ⛔⛔ **The "+" key: a new track, its row and its part — ONE undo.**
    #[test]
    fn task_398c_the_plus_key_makes_a_track_a_row_and_a_part_in_one_undo() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        let before = project.tracks().len();
        let (gesture, named) = new_row(&project, &verse.to_string(), "Instrument 1", None)
            .unwrap_or_else(|refused| panic!("the + key was refused: {refused}"));
        let made = landed(&mut project, gesture, 20);
        assert_eq!(project.tracks().len(), before + 1, "no track was made");
        let track = project
            .tracks()
            .iter()
            .find(|track| track.name == "Instrument 1")
            .map(|track| (track.id, track.kind))
            .expect("the new track");
        assert_eq!(named, track.0, "⛔ the answer names the track it made");
        assert_eq!(track.1, TrackKind::Midi, "an instrument row is MIDI");
        let row = row_of(&project, verse, track.0);
        let part = row
            .part
            .expect("⛔ the new row has no part to edit or place");
        assert_eq!(
            project.midi_source(part).map(|found| found.length_ticks),
            Some(BAR)
        );
        assert_eq!(
            the_pattern(&project, verse)
                .rows
                .last()
                .map(|last| last.track),
            Some(track.0),
            "the new row goes at the foot of the rack"
        );

        undo(&mut project, &made, 21);
        assert_eq!(
            project.tracks().len(),
            before,
            "the track outlived its undo"
        );
        assert_eq!(the_pattern(&project, verse).rows.len(), 1);
        assert!(project.midi_source(part).is_none(), "and so did its part");

        // ⚠ A blank name is a sentence, not a nameless track.
        assert!(new_row(&project, &verse.to_string(), "   ", None).is_err());
    }

    /// ⛔⛔ **The + key's instrument is on the new track, in the same undo.**
    #[test]
    fn task_398c_the_plus_keys_instrument_is_on_its_track() {
        let Rack {
            mut project, keys, ..
        } = a_rack();
        let verse = a_pattern_of(&mut project, &[keys]);
        let instrument = crate::plugins::device_from(
            crate::plugins::stock_descriptor(crate::drumpads::TYPE_ID).expect("the drum machine"),
        );
        let device = instrument.id;
        let (gesture, named) = new_row(
            &project,
            &verse.to_string(),
            "Wavelyne Drum Machine",
            Some(instrument),
        )
        .unwrap_or_else(|refused| panic!("the + key was refused: {refused}"));
        let made = landed(&mut project, gesture, 20);
        let track = project
            .tracks()
            .iter()
            .find(|track| track.name == "Wavelyne Drum Machine")
            .map(|track| (track.id, track.chain.devices.first().map(|first| first.id)))
            .expect("the new track");
        assert_eq!(named, track.0);
        assert_eq!(
            track.1,
            Some(device),
            "⛔ the chosen instrument is not on it"
        );
        assert!(row_of(&project, verse, track.0).part.is_some());
        undo(&mut project, &made, 21);
        assert!(
            project.track(track.0).is_none(),
            "one undo takes the track, its instrument and its row"
        );
    }
}
