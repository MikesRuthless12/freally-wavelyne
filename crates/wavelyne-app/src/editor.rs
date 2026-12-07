//! ⛔ **The editor seam — what a clip's contents look like, and how they change.**
//!
//! TASK-055. The arrangement edits a clip's *placement*; this edits what is
//! **inside** one.
//!
//! ⛔ **It reads the project and never writes to it.** `Session::commit` applies
//! the gesture, exactly as `arrangement::gesture` does — one direction, and no
//! path by which the model and a panel can disagree.
//!
//! ⚠ **Everything is in ticks from the start of the SOURCE**, not from the start
//! of the timeline. A pattern placed thirty-two times is one source; a note
//! addressed from the timeline would belong to whichever placement the producer
//! happened to open, and editing it through another would move a different note.
//! See `MidiSource` and § 2.4b.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use wavelyne_explorer::onsets;
use wavelyne_explorer::stream::Source;
use wavelyne_project::automation::{
    AutomationLane, AutomationMode, AutomationPoint, AutomationTarget,
};
use wavelyne_project::id::{ClipId, MidiSourceId, NoteId};
use wavelyne_project::op::{Edit, MidiSourceField, NoteField, OpKind, Target, Value};
use wavelyne_project::pattern::RowPlays;
use wavelyne_project::project::{Project, Scale, ScaleKind};
use wavelyne_project::source::{Note, NoteExpression, FULL_CHANCE, MAX_FINE_CENTS, MAX_NOTE_PAN};
use wavelyne_project::timeline::{signature_at, ticks_per_bar};
use wavelyne_project::transform;
use wavelyne_project::{
    clip::{Clip, ClipContent},
    ops, AuthorId,
};

use crate::arrangement::EditError;

/// ⛔ **The most notes one view will carry.**
///
/// ⚠ A pattern is a producer's, and a hostile or generated file can hold a
/// million notes. The piano roll draws what a screen can show; sending every
/// note of a million-note pattern over the IPC bridge would freeze the window
/// before anything was drawn. ⚠ `truncated` says so out loud rather than
/// quietly showing part of a phrase.
pub const MAX_NOTES: usize = 20_000;

/// ⛔ **The most GHOST notes one view will carry** — B5-1.
///
/// ⚠ **A fifth of [`MAX_NOTES`], and deliberately smaller.** A ghost is
/// context, not material: it is drawn behind what a producer is editing and
/// cannot be selected, moved or deleted. ▶ So the cost of one has to be lower
/// than the cost of a real note, and twenty thousand shadows behind a phrase
/// would be a roll that stutters to show something nobody asked to see.
pub const MAX_GHOST_NOTES: usize = 4_000;

/// ⛔ **How many clips the ghost picker offers.**
///
/// ⚠ A bound because a project may hold thousands, and a `<select>` with three
/// thousand rows in it is a control nobody can use. ▶ The cap is stated rather
/// than felt: see `EditorView::ghost_choices`.
pub const MAX_GHOST_CHOICES: usize = 256;

/// ⛔ **How many patterns one gesture may transform** — B5-8.
///
/// ⚠ **A bound because the edits are a `Vec` in one operation.** ▶ A producer
/// who selects every clip in a 400 000-clip project would otherwise build a
/// single operation with millions of edits in it — which has to be held in
/// memory, written into the `.wavelyne`, and sent to every peer. ⛔ The refusal
/// says the number, so it is a sentence rather than a hang.
pub const MAX_SOURCES_AT_ONCE: usize = 256;

/// ⛔⛔ **HOW MANY NOTE CHANGES ONE GESTURE MAY MAKE.**
///
/// ▶ **[`MAX_SOURCES_AT_ONCE`] bounds the wrong axis on its own.** It counts
/// patterns — but *chop*, *chord* and *flam* MULTIPLY the notes inside each one,
/// and nothing bounds a pattern's note count in the model (`MAX_NOTES` truncates
/// the *view*, not the project). ⚠ 256 patterns of 512 notes chopped into 64
/// pieces is **8.4 million** edits in a single operation — held in memory,
/// appended to the log, written into the `.wavelyne` and sent to every peer.
///
/// ⛔ The refusal names the number, so a producer can act on it.
pub const MAX_EDITS_AT_ONCE: usize = 200_000;

/// One note, as the piano roll draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorNote {
    /// Its identity, so a gesture can name it.
    pub id: String,
    /// Where it starts, in ticks from the start of its **source**.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it lasts.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// MIDI pitch, 0–127.
    pub pitch: u8,
    /// How hard it was struck, 1–127.
    pub velocity: u8,
    /// ⛔ **How often it plays**, 0–100 — B5-2. ⚠ 100 is *always*.
    pub chance: u8,
    /// ⛔ **How far its velocity may wander**, 0–127 — B5-3. ⚠ 0 is *never*.
    pub velocity_deviation: u8,
    /// ⛔ **Where it sits, left to right**, −100 to 100 — TASK-398C, drawn in
    /// the Pattern Rack's graph (`Note::pan`).
    pub pan: i8,
    /// ⛔ **How far off its pitch it is tuned**, in cents — TASK-398C.
    pub fine: i8,
    /// ⛔ **Its colour, 1–15**, or absent for the first — TASK-437R: the note's MIDI
    /// channel, as FL Studio's sixteen colour groups are.
    ///
    /// ⚠ Absent rather than 0, so every surface that builds a note of its own (the
    /// rack's steps, a test's fixture) is still a whole note without knowing colours exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub colour: Option<u8>,
    /// ⛔ **How hard it is let go**, 0–127, or absent at MIDI's 64 — TASK-437T.
    ///
    /// ⚠ This and the five below are absent at their defaults, for `colour`'s reason: every
    /// surface that builds a note of its own is still a whole note without knowing them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub release_velocity: Option<u8>,
    /// ⛔ **A slide note** — TASK-437T (`NoteExpression::slide`), absent when not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slide: Option<bool>,
    /// ⛔ **A portamento note** — TASK-437T, absent when not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub portamento: Option<bool>,
    /// ⛔ **Mod X**, 1–127, or absent at 0 — TASK-437T.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mod_x: Option<u8>,
    /// ⛔ **Mod Y**, 1–127, or absent at 0 — TASK-437T.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mod_y: Option<u8>,
    /// ⛔ **The group it is in**, or absent for none — TASK-437T (`Note::group`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub group: Option<u32>,
}

/// ⛔ **A note as the roll draws it — and the rack's steps** (TASK-387B), from
/// one conversion, so the two surfaces read one note the same way.
impl From<&Note> for EditorNote {
    fn from(note: &Note) -> Self {
        Self {
            id: note.id.to_string(),
            start_tick: note.start_tick,
            length_ticks: note.length_ticks,
            pitch: note.pitch,
            velocity: note.velocity,
            // ⛔ **B5-2 and B5-3, as DECLARED — never as rolled.** ▶ The roll
            // draws what a producer asked for; what actually sounds is decided
            // per occurrence by `Note::plays_at` and `Note::struck_at`. A lane
            // that drew the roll would flicker, and would be asking the model a
            // question about a playhead position it does not have.
            chance: note.chance,
            velocity_deviation: note.velocity_deviation,
            pan: note.pan,
            fine: note.fine,
            colour: (note.channel != 0).then_some(note.channel),
            release_velocity: (note.release_velocity != DEFAULT_RELEASE)
                .then_some(note.release_velocity),
            slide: note.expression.slide.then_some(true),
            portamento: note.expression.portamento.then_some(true),
            mod_x: (note.expression.mod_x != 0).then_some(note.expression.mod_x),
            mod_y: (note.expression.mod_y != 0).then_some(note.expression.mod_y),
            group: (note.group != 0).then_some(note.group),
        }
    }
}

/// ⛔ **The release velocity a note is drawn with** — MIDI's own "no particular speed", 64.
pub const DEFAULT_RELEASE: u8 = 64;

/// ⛔⛔ **ONE NOTE A PRODUCER IS NOT EDITING, DRAWN BEHIND THE ONES THEY ARE** —
/// B5-1, the first of the eight gaps and the one the owner named first.
///
/// ⛔⛔ **IT HAS NO `id`, AND THAT IS THE WHOLE DESIGN.** ▶ Every gesture in the
/// roll addresses a note by its id — `hitTest`, the marquee, `removeNotes`,
/// `moveNotes`, `transposeNotes`. A ghost that carried one could be grabbed,
/// dragged and deleted through a surface that never meant to offer it, and the
/// edit would land in **somebody else's clip**. ⚠ Leaving the field off makes
/// that a compile error at every call site rather than a rule a reviewer has to
/// remember — the type system as the gate, which this codebase prefers to a
/// test.
///
/// ⚠ **`start_tick` is SIGNED**, unlike a real note's. A ghost is aligned by
/// where it sits on the TIMELINE (see [`ghost_notes`]), so a clip that starts
/// earlier than the one being edited has notes before this source's tick zero.
/// ▶ Clamping them to zero would pile a bar of somebody else's part onto the
/// first beat, which is a drawing that says something false.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorGhost {
    /// Where it starts, in ticks from the start of the **open clip's** source.
    /// ⚠ May be negative — see the note on the struct.
    #[ts(type = "number")]
    pub start_tick: i64,
    /// How long it lasts.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// MIDI pitch, 0–127. ⚠ The pitch it SOUNDS at — its clip's transposition
    /// is already in it, because a ghost drawn at the written pitch of a clip
    /// transposed a fifth is a picture of something nobody hears.
    pub pitch: u8,
    /// How hard it was struck, 1–127.
    pub velocity: u8,
}

/// One clip a producer could put behind the one they are editing.
///
/// ⚠ Named by its track as well as itself: two rows of a rack are very often
/// both called *"Pattern 1"*, and a picker offering that twice is one a
/// producer has to guess at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorGhostChoice {
    /// Which clip.
    pub clip: String,
    /// What the producer calls it.
    pub name: String,
    /// What the producer calls the track it is on.
    pub track_name: String,
}

/// ⛔ **What is drawn behind the notes** — B5-1.
///
/// ⚠ **A SELECTION, not project content.** It is never committed, never in the
/// `.wavelyne` and never sent to a peer — `state/across.ts` records the rule
/// and the Pattern Rack's open pattern already follows it. ▶ So it arrives as an
/// argument to [`view`] rather than living on the project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "of")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum GhostSource {
    /// Nothing behind them.
    #[default]
    None,
    /// ⛔⛔ **EVERY OTHER ROW OF THE PATTERN THIS CLIP IS A ROW OF.**
    ///
    /// ▶ **This is the one the Pattern Rack is for**, and the roadmap says so:
    /// the point of a rack is editing one row against the others. ⚠ A clip that
    /// is in no pattern gets nothing, which is the honest answer rather than a
    /// refusal — the picker still offers the clips.
    Rack,
    /// One named clip, wherever it is.
    Clip {
        /// Which one.
        clip: String,
    },
}

/// One controller lane, as the roll draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorCcLane {
    /// Which controller, 0-127. ⚠ 1 is the modwheel, 11 is expression.
    pub controller: u8,
    /// Its points, in tick order.
    pub points: Vec<EditorCcPoint>,
}

/// One point on a controller lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorCcPoint {
    /// Where it sits, in ticks from the start of the source.
    #[ts(type = "number")]
    pub tick: u64,
    /// The value, 0-127.
    pub value: u8,
}

/// ⛔ **Everything the piano roll needs to draw one clip's contents.**
// ⚠ `PartialEq` without `Eq`: an automation point carries a value and a curve
// handle, which are fractions. `Eq` bought this wire type nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorView {
    /// ⛔ **Which clip was opened — or `None` for a Pattern Rack row's PART**
    /// (TASK-387B): notes that are not placed anywhere yet, so there is no clip,
    /// no window onto them and no place on the timeline. ⚠ Every surface that
    /// addresses the CLIP (Repeat, the automation lane, a take's comp, an
    /// audition) asks this first; the notes are [`Self::source_id`]'s either way.
    pub clip: Option<String>,
    /// The source it plays. ⚠ Note edits address THIS, not the clip.
    pub source_id: String,
    /// What the producer calls it.
    pub name: String,
    /// How long the source is, in ticks.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// ⛔ Where the clip's window over the source begins — `content_offset_ticks`.
    ///
    /// ⚠ A trimmed clip shows part of its source, and the roll draws the whole
    /// source with that part marked. Hiding the rest would make a trim
    /// irreversible from the one surface that should be able to undo it.
    #[ts(type = "number")]
    pub window_start_tick: u64,
    /// How much of the source the clip plays.
    #[ts(type = "number")]
    pub window_length_ticks: u64,
    /// ⛔⛔ **WHERE THE CLIP SITS ON THE TIMELINE** — CRA3.
    ///
    /// ▶ Everything else here is in the SOURCE's ticks, but a track's automation
    /// is in the TIMELINE's. The panel under the roll drew and committed lane
    /// points on the source axis, so a clip at bar 9 put its point at bar 1.
    /// ⚠ With this and [`Self::window_start_tick`], source tick `s` is timeline
    /// tick `clip_start_tick + s − window_start_tick`, both ways.
    #[ts(type = "number")]
    pub clip_start_tick: u64,
    /// Ticks per quarter note, so the roll can draw a grid.
    pub ppq: u32,
    /// The session's scale, for highlighting and folding.
    pub scale: Scale,
    /// ⛔ **Is the session locked to that scale?** — B5-9. ⚠ The roll draws the
    /// control; the MODEL enforces it. See `Project::in_key`.
    pub scale_lock: bool,
    /// The notes, in time order.
    pub notes: Vec<EditorNote>,
    /// ⛔ **The controller lanes**, in controller order — FR-021's *CC lanes*.
    pub cc_lanes: Vec<EditorCcLane>,
    /// ⛔ Were there more notes than [`MAX_NOTES`]? ⚠ Said, never hidden.
    pub truncated: bool,
    /// ⛔⛔ **THE NOTES OF SOMEBODY ELSE'S CLIP, BEHIND THESE** — B5-1.
    ///
    /// ⚠ Empty whenever [`GhostSource::None`] was asked for, which is what the
    /// roll opens on. See [`EditorGhost`] for why they carry no identity.
    pub ghosts: Vec<EditorGhost>,
    /// ⛔ **Which clips could be put behind this one** — what the picker offers.
    ///
    /// ⚠ **Answered by the model rather than assembled by the panel.** A list
    /// the front end built from the arrangement would be a second opinion about
    /// which clips hold notes, and it would be wrong for exactly the clips a
    /// producer just made.
    pub ghost_choices: Vec<EditorGhostChoice>,
    /// ⛔ **Whether the clip repeats its pattern to fill itself** —
    /// `loop_enabled`, the same field the audio editor toggles.
    pub looping: bool,
    /// The track this clip sits on. ⚠ Kit edits address THIS, not the pattern.
    pub track: String,
    /// ⛔ **Is this track a drum kit?** — TASK-057. Decides which editor opens.
    pub drum_kit: bool,
    /// ⛔ **The kit's lanes**, in pitch order — TASK-057, FR-021.
    ///
    /// ⚠ Only the lanes a producer has touched. A pitch with no entry is an
    /// ordinary unnamed, unmuted, unchoked voice — see `Track::drum_lanes`.
    pub drum_lanes: Vec<EditorDrumLane>,
    /// ⛔ **The pattern's swing** — TASK-380A: whole percent past straight,
    /// 0–25 (50–75 %). The grid's off-beat sixteenths sit this far late.
    pub swing: u8,
    /// ⛔ **The track's drum machine**, when its instrument is one (`drum_machine`)
    /// — TASK-380A: the grid's rows are named by its pads, and its choke
    /// picker writes their Choke controls.
    pub drum_machine: Option<crate::drumgrid::EditorDrumMachine>,
    /// ⛔ **The track's Drum Map, as the panel draws it for this pattern** —
    /// TASK-380B; `None` for a track that is not a drum kit.
    pub drum_map: Option<crate::drummap::EditorDrumMap>,
    /// ⛔ **The track's automation**, in target order — TASK-058, FR-021.
    pub automation: Vec<AutomationLane>,
    /// ⛔ **What each lane ACTUALLY DOES**, sampled across the clip — TASK-062.
    ///
    /// ⛔ **Because a lane's points are not the whole story.** A Kata stamp
    /// overrides the points where it covers them, and the engine resolves the
    /// two through `automation::value_at_with`. A panel that drew the points
    /// alone would show a producer a straight line where the shape they stamped
    /// is — and Build Philosophy §5 is that a readout which can disagree with
    /// the engine will. So the SAME function answers both, and this is its
    /// answer.
    ///
    /// ⚠ One entry per lane, in the same order as [`Self::automation`], each
    /// [`RESOLVED_SAMPLES`] values evenly across the clip's own window. A curve
    /// drawn from more points than a canvas has columns is work for nothing.
    pub resolved: Vec<Vec<f32>>,
    /// ⛔ How the track follows it while a control is touched — TASK-058.
    pub automation_mode: AutomationMode,
    /// ⛔ **Every saved shape in the session** — TASK-062, FR-023.
    ///
    /// ⚠ With the count of stamps that refer to it, because § F-12 says a
    /// delete must offer *Detach all* — and a surface cannot offer a choice it
    /// does not know it has to make.
    pub katas: Vec<EditorKata>,
}

/// One saved automation shape, as the browser draws it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorKata {
    /// Its identity. ⛔ What a stamp refers to.
    pub id: String,
    /// What the producer calls it.
    pub name: String,
    /// How long it is, in beats.
    pub length_beats: f32,
    /// ⛔ How many stamps refer to it — § F-12's delete guard.
    pub stamps: u32,
}

/// One voice of a drum kit, as the grid draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorDrumLane {
    /// Which MIDI pitch this voice is.
    pub pitch: u8,
    /// What the producer calls it. ⚠ Empty means "use the pitch's name".
    pub name: String,
    /// ⛔ Silenced. ⚠ A LANE mute — the rest of the kit still plays.
    pub muted: bool,
    /// ⛔ Which choke group it is in, or `None`.
    pub choke_group: Option<u8>,
    /// ⛔ Soloed — TASK-380A. ⚠ While any lane is, only the soloed play.
    pub soloed: bool,
}

/// ⛔ **Every gesture that changes what is inside a clip.**
///
/// ⚠ One enum, mirroring `ArrangementEdit`, so the front end has one door per
/// surface rather than one command per verb — and every arm is **one operation
/// and one undo press**, as FR-021 requires of every item in its list.
// ⚠ `PartialEq` without `Eq`: `NoteTransform` carries a quantize strength and
// a stretch factor, which are fractions. `Eq` bought this wire type nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
// ⚠ `rename_all_fields` as well as `rename_all`: every arm's fields were one
// word until TASK-057's `choke_group`, which crossed the seam in snake_case
// while every other field on it was camel. One convention, decided once.
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "do")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum EditorEdit {
    /// Draws notes. ⚠ Several at once, so a chord is one press of undo.
    AddNotes {
        /// Which pattern they go in.
        source: String,
        /// The notes to add.
        notes: Vec<NewNote>,
    },
    /// ⛔ **Runs one transform over some notes** — TASK-056, FR-021.
    ///
    /// ⛔ **One transform, one operation, one press of undo**, however many
    /// notes it touched. ⚠ An EMPTY `notes` means *the whole pattern* — which
    /// is what a producer means by "quantize this" with nothing selected, and
    /// avoids a refusal for the commonest case.
    Transform {
        /// Which pattern.
        source: String,
        /// Which notes, or none for all of them.
        notes: Vec<String>,
        /// What to do to them.
        transform: NoteTransform,
    },
    /// ⛔⛔ **ONE TRANSFORM ACROSS SEVERAL CLIPS AT ONCE** — B5-8.
    ///
    /// ▶ Owner, 2026-09-16: *"ensure that it has any and all other features that
    /// Ableton/FL Studio has for their piano rolls"* — Ableton edits several
    /// clips at once, and this is the editing half. (The *reading* half is
    /// B5-1's ghost notes, which draw the other clips behind this one.)
    ///
    /// ⛔ **Per pattern, not over the union.** ▶ *Reverse*, *stretch*, *legato*
    /// and *glue* all work across a SPAN — reversing the union of two clips
    /// would swap their contents, which is not what selecting both of them
    /// means. Each pattern is transformed inside itself.
    ///
    /// ⛔ **De-duplicated**, because a pattern can be placed many times and
    /// transforming it once per placement is how *reverse* becomes a no-op.
    TransformMany {
        /// ⛔⛔ **CLIPS, NOT PATTERNS, AND THAT IS NOT A DETAIL.**
        ///
        /// ▶ The page used to map the selection to `sourceId`s itself — reading
        /// `useArrangement.clips`, which holds only the clips inside the VISIBLE
        /// tick window. So a producer who selected eight clips and then scrolled
        /// away got a transform that reached however many happened to still be
        /// on screen, silently, with the count on the toolbar agreeing with the
        /// wrong answer. ⚠ A selection is not windowed; the clip list is.
        ///
        /// ⛔ The model holds the whole project, so it is the only place that
        /// can turn a selection into patterns without being wrong about it.
        clips: Vec<String>,
        /// What to do to each of them.
        transform: NoteTransform,
    },
    /// ⛔ **Repeat the clip's pattern to fill it**, or stop — `loop_enabled`.
    ///
    /// ⚠ **The same gesture the audio editor has**, and the same operation.
    /// Looping belongs to the CLIP; a pattern repeats exactly as a sample does,
    /// and two doors onto one field is how the two start disagreeing.
    SetRepeat {
        /// Which clip.
        clip: String,
        /// Whether it repeats.
        on: bool,
    },
    /// ⛔ **Says a track's notes are a drum kit** — TASK-057.
    SetDrumKit {
        /// Which track.
        track: String,
        /// Whether it is a kit.
        on: bool,
    },
    /// ⛔ **Writes one lane of a kit** — its name, its mute, its choke group.
    SetDrumLane {
        /// Which track's kit.
        track: String,
        /// Which pitch.
        pitch: u8,
        /// What the producer calls it. ⚠ Empty means "use the pitch's name".
        name: String,
        /// ⛔ Silenced. ⚠ A LANE mute — the rest of the kit still plays.
        muted: bool,
        /// Which choke group, or none.
        choke_group: Option<u8>,
        /// ⛔ Soloed — TASK-380A: while any lane is, only the soloed play.
        soloed: bool,
    },
    /// ⛔⛔ **THE DRUM GRID'S SWING** — TASK-380A (Handscore's FR-147), 0
    /// (straight, 50 %) to `source::MAX_SWING` (75 %).
    ///
    /// ⛔ **One gesture, one undo step: the pattern's swing AND the off-beat
    /// hits it moves** (`crate::drumgrid::swing_gesture`, on
    /// `wavelyne_score::drums::edit`'s rule): a hit exactly on an off-beat
    /// sixteenth moves with the swing, one played off the grid stays where it
    /// was played, and swinging back returns every moved hit exactly.
    SetSwing {
        /// Which pattern.
        source: String,
        /// Whole percent past straight.
        swing: u8,
    },
    /// ⛔⛔ **A TRACK'S WHOLE DRUM MAP** — TASK-380B (Handscore's FR-152):
    /// which kit piece each imported row plays, **non-destructively** — the
    /// notes stay as they came and `clipwindow::placed_notes` sounds them
    /// through it. `None` takes the map away. ⚠ One undo step, whatever it
    /// changed (`crate::drummap::map_gesture`).
    SetDrumMap {
        /// Which track.
        track: String,
        /// The map, or none.
        map: Option<wavelyne_project::track::DrumMap>,
    },
    /// ⛔⛔ **THE CHOKE PICKER ON A DRUM-MACHINE TRACK** — TASK-380A (the
    /// main session's decision in TASK-380): a row a pad of the track's drum
    /// machine plays writes that pad's **Choke** control, the machine's own
    /// choke, rather than the lane's group — one choke, one home. A group the
    /// lane already had is cleared in the same undo step.
    SetPadChoke {
        /// Which track.
        track: String,
        /// The row's pitch: the pad is `pitch − Root Note`.
        pitch: u8,
        /// The group, 1–15, or none.
        group: Option<u8>,
    },
    /// Takes a lane back to being an ordinary voice.
    RemoveDrumLane {
        /// Which track's kit.
        track: String,
        /// Which pitch.
        pitch: u8,
    },
    /// ⛔ **Draws one automation lane** — TASK-058, FR-021.
    ///
    /// ⛔ **A whole lane, one operation, one press of undo**, however many
    /// points the pointer laid down. See `ops::set_automation`.
    SetAutomation {
        /// Which track.
        track: String,
        /// Which parameter.
        target: AutomationTarget,
        /// The points. ⚠ Sorted by the builder underneath.
        points: Vec<AutomationPoint>,
    },
    /// ⛔ **Stops a parameter being automated at all.**
    RemoveAutomation {
        /// Which track.
        track: String,
        /// Which parameter.
        target: AutomationTarget,
    },
    /// ⛔ **Saves the lane's points over a span as a named Kata** — TASK-062.
    ///
    /// ⛔ A shape, not a copy: every stamp of it refers to it by id, and
    /// editing it reaches all of them. § F-12.
    SaveKata {
        /// Which track's lane the points come from.
        track: String,
        /// Which parameter.
        target: AutomationTarget,
        /// Where the span starts.
        #[ts(type = "number")]
        from_tick: u64,
        /// Where it ends.
        #[ts(type = "number")]
        to_tick: u64,
        /// What to call it.
        name: String,
        /// How long it is, in beats.
        length_beats: f32,
    },
    /// ⛔ **Stamps a saved shape onto a lane** — TASK-062, FR-023.
    StampKata {
        /// Which track.
        track: String,
        /// Which parameter.
        target: AutomationTarget,
        /// The stamp. ⚠ It carries the Kata's ID, never its points.
        stamp: wavelyne_project::kata::Stamp,
    },
    /// ⛔ **Turns every stamp on a lane into plain points** — § F-12's *Detach*.
    DetachStamps {
        /// Which track.
        track: String,
        /// Which parameter.
        target: AutomationTarget,
    },
    /// ⛔ **Deletes a saved shape.**
    ///
    /// ⚠ The surface offers *Detach all* first when stamps still refer to it —
    /// see `EditorView::katas`, which carries the count.
    RemoveKata {
        /// Which shape.
        kata: String,
    },
    /// ⛔ **Sets how a track follows its automation** — TASK-058.
    SetAutomationMode {
        /// Which track.
        track: String,
        /// Which mode.
        mode: AutomationMode,
    },
    /// Removes notes.
    RemoveNotes {
        /// Which pattern.
        source: String,
        /// Which notes.
        notes: Vec<String>,
    },
    /// Moves notes along the timeline.
    MoveNotes {
        /// Which pattern.
        source: String,
        /// Where each one starts now.
        moves: Vec<NoteMove>,
    },
    /// Moves notes in pitch.
    TransposeNotes {
        /// Which pattern.
        source: String,
        /// What each one's pitch is now.
        pitches: Vec<NotePitch>,
    },
    /// Changes how hard notes were struck.
    SetVelocities {
        /// Which pattern.
        source: String,
        /// What each one's velocity is now.
        velocities: Vec<NoteVelocity>,
    },
    /// ⛔ **How often notes play**, 0–100 — B5-2.
    ///
    /// ⚠ One operation for the whole sweep, like [`Self::SetVelocities`]: a
    /// drag across twelve notes is one press of undo.
    SetChances {
        /// Which pattern.
        source: String,
        /// What each one's chance is now.
        chances: Vec<NoteChance>,
    },
    /// ⛔ **How far notes' velocities may wander**, 0–127 — B5-3.
    SetVelocityDeviations {
        /// Which pattern.
        source: String,
        /// What each one's deviation is now.
        deviations: Vec<NoteDeviation>,
    },
    /// ⛔⛔ **COPIES NOTES, HERE RATHER THAN IN THE PANEL** — B5-2's real cost.
    ///
    /// ⛔ **Because a copy assembled field by field is a copy that drops the
    /// field somebody adds next.** ▶ Duplicate used to be
    /// [`Self::AddNotes`] with a `NewNote` built in TypeScript out of four
    /// fields — so the moment `chance` and `velocity_deviation` existed, every
    /// duplicated note silently lost both, and nothing would have failed.
    /// ⚠ Here the copy is `Note { id: NoteId::new(), ..note.clone() }`, so a
    /// field added to `Note` is carried **by construction**. It is the same
    /// argument `AudioSource::shared` makes from the other direction, where
    /// spelling every field is what makes a new one a compile error.
    DuplicateNotes {
        /// Which pattern.
        source: String,
        /// Which notes. ⚠ Empty is nothing, never *all of them*: a duplicate is
        /// aimed at a selection, and "everything" is a gesture nobody made.
        notes: Vec<String>,
        /// How far along to put the copies. ⚠ Zero is *in place*.
        #[ts(type = "number")]
        offset_ticks: i64,
        /// ⛔⛔ **THE PITCH EACH COPY LANDS ON, BY THE NOTE IT IS A COPY OF** —
        /// CRA4.
        ///
        /// ▶ A diagonal `Ctrl`/`Alt`-drag was a duplicate and then a transpose
        /// of the copies: two operations, two presses of undo, and a first
        /// press that left the copies sitting on top of the originals. ⚠ Per
        /// note rather than one offset, because in a roll folded to a scale a
        /// row is not a semitone. A note with no entry keeps its pitch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pitches: Option<Vec<NotePitch>>,
    },
    /// ⛔⛔ **CHANGES HOW LONG NOTES ARE — AND, FOR THE LEFT EDGE, WHERE THEY
    /// START** — IB1.
    ///
    /// ▶ `EditorEdit` had no edit that set a length, so dragging a note's end
    /// in the roll could not change it, and dragging its start re-timed the
    /// whole note instead of moving one edge. ⚠ One operation, one press of
    /// undo, however many notes the edge-drag carried.
    SetNoteLengths {
        /// Which pattern.
        source: String,
        /// What each one's length — and, from the left edge, start — is now.
        lengths: Vec<NoteLength>,
    },
    /// ⛔ **Writes one controller lane, whole** — FR-021's *CC lanes*.
    ///
    /// ⚠ The whole lane rather than a point, because the conflict grain is
    /// the controller — see `Target::CcLane`. An empty list removes it, which is
    /// what erasing a curve means.
    SetCcLane {
        /// Which pattern.
        source: String,
        /// Which controller, 0-127.
        controller: u8,
        /// Its points. ⚠ Empty removes the lane.
        points: Vec<EditorCcPoint>,
    },
    /// ⛔⛔ **LOCKS EVERY NOTE TO THE SESSION'S SCALE** — B5-9.
    ///
    /// ▶ Owner, 2026-09-16: *"only be able to play in keys with their midi
    /// keyboard or by drawing them in only within the scale that they are in"*.
    /// ⚠ A project setting rather than a preference — see `ProjectSettings`.
    SetScaleLock {
        /// Whether it is on.
        on: bool,
    },
    /// ⛔ **Sets the session's scale.** See `Scale` — it lives on the project.
    SetScale {
        /// The tonic, 0–11.
        root: u8,
        /// Which set of intervals.
        kind: ScaleKind,
    },
    /// ⛔⛔ **NOTES PLACED WHOLE, WITH EVERY NUMBER A NOTE CARRIES** — TASK-437R (the
    /// roll's paste, its paint tool and its colours, at FL Studio's piano roll's bar).
    ///
    /// ▶ [`Self::AddNotes`] carries four fields, so a paste built from it would land
    /// every copied note at full chance, centred, in tune and in the first colour —
    /// the loss [`Self::DuplicateNotes`] was written against, from a clipboard this
    /// time, where the originals may be gone (a cut) or in another pattern. ⚠ One
    /// operation, one press of undo, through the scale lock like every other door.
    PlaceNotes {
        /// Which pattern they go in.
        source: String,
        /// The notes, whole.
        notes: Vec<PlacedNote>,
    },
    /// ⛔⛔ **NOTES CUT IN TWO WHERE A LINE CROSSES THEM** — TASK-437R (the slice
    /// tool).
    ///
    /// ⚠ The front half keeps the note's identity; the back half is a new note with
    /// every field of the old one, by construction (`..note.clone()`), so a field
    /// added to `Note` is carried. A cut on a note's edge or outside it cuts
    /// nothing. One operation, one press of undo, however many notes the line crossed.
    SliceNotes {
        /// Which pattern.
        source: String,
        /// Where each note is cut. ⚠ A note named twice is cut at the first.
        cuts: Vec<NoteCut>,
    },
    /// ⛔ **One of a note's own numbers, for several notes at once** — TASK-437R: the
    /// pan and fine-pitch lanes under the roll, and the colour a selection is given.
    ///
    /// ⚠ Clamped rather than refused, like a velocity: a lane dragged past its own
    /// top asked for the top.
    SetNoteValues {
        /// Which pattern.
        source: String,
        /// Which number.
        field: NoteValueField,
        /// What each note's number is now.
        values: Vec<NoteValue>,
    },
    /// ⛔⛔ **SPACE INSERTED AT A TIME SELECTION** — TASK-437T (FL Studio's piano roll's
    /// *insert space*): every note starting at or after `at_tick` moves later by
    /// `length_ticks`, and the pattern grows by as much, so what followed still follows. ⚠ A
    /// note already sounding across `at_tick` is left as it is. One operation.
    InsertSpace {
        /// Which pattern.
        source: String,
        /// Where the space opens, in ticks from the start of the source.
        #[ts(type = "number")]
        at_tick: u64,
        /// How long it is. ⚠ At least one tick.
        #[ts(type = "number")]
        length_ticks: u64,
        /// ⛔ **Slice and insert** (FL Studio's): a note sounding across `at_tick` is cut
        /// there, and its back half moves with what follows. ⚠ Absent, it is left whole.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        slice: Option<bool>,
    },
    /// ⛔⛔ **A TIME SELECTION TAKEN OUT** — TASK-437T (*delete space*): every note starting
    /// inside `[at_tick, at_tick + length_ticks)` goes, every note after moves earlier by the
    /// length, a note running into it from before is shortened by what it overlapped, and the
    /// pattern shrinks by the length (never under one bar's worth of what is left). One
    /// operation.
    DeleteSpace {
        /// Which pattern.
        source: String,
        /// Where the space starts.
        #[ts(type = "number")]
        at_tick: u64,
        /// How long it is.
        #[ts(type = "number")]
        length_ticks: u64,
    },
    /// ⛔⛔ **THE NOTES TRIMMED TO A TIME SELECTION** — TASK-437T (*trim*): every note outside
    /// `[from_tick, to_tick)` goes, and a note across either edge is cut at it. ⚠ The pattern
    /// keeps its length. One operation.
    TrimNotes {
        /// Which pattern.
        source: String,
        /// The selection's start.
        #[ts(type = "number")]
        from_tick: u64,
        /// Its end. ⚠ After the start.
        #[ts(type = "number")]
        to_tick: u64,
    },
}

/// ⛔ **A note placed whole** — TASK-437R, see [`EditorEdit::PlaceNotes`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PlacedNote {
    /// Where it starts, in ticks from the start of the source.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it lasts. ⚠ At least one tick.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// MIDI pitch, 0–127.
    pub pitch: u8,
    /// How hard it was struck, 1–127.
    pub velocity: u8,
    /// How often it plays, 0–100 — B5-2.
    pub chance: u8,
    /// How far its velocity may wander, 0–127 — B5-3.
    pub velocity_deviation: u8,
    /// Where it sits, left to right, −100 to 100 — TASK-398C.
    pub pan: i8,
    /// How far off its pitch it is tuned, in cents — TASK-398C.
    pub fine: i8,
    /// ⛔ Its colour, 0–15 — the note's MIDI channel (TASK-437R). ⚠ 0 is the first.
    pub colour: u8,
    /// ⛔ TASK-437T: how hard it is let go, or MIDI's 64 when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub release_velocity: Option<u8>,
    /// ⛔ TASK-437T: a slide note — absent, not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slide: Option<bool>,
    /// ⛔ TASK-437T: a portamento note — absent, not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub portamento: Option<bool>,
    /// ⛔ TASK-437T: Mod X, 0–127 — absent, 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mod_x: Option<u8>,
    /// ⛔ TASK-437T: Mod Y, 0–127 — absent, 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mod_y: Option<u8>,
}

/// ⛔ **Where one note is cut** — TASK-437R, see [`EditorEdit::SliceNotes`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteCut {
    /// Which note.
    pub note: String,
    /// The tick it is cut at, in ticks from the start of the source. ⚠ Strictly
    /// inside the note, or nothing is cut.
    #[ts(type = "number")]
    pub at_tick: u64,
}

/// ⛔ **Which of a note's own numbers** [`EditorEdit::SetNoteValues`] writes — TASK-437R.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum NoteValueField {
    /// Where it sits, left to right, −100 to 100.
    Pan,
    /// How far off its pitch it is tuned, −100 to 100 cents.
    Fine,
    /// ⛔ Its colour, 0–15: the note's MIDI channel, as FL Studio's colour groups are.
    Colour,
    /// ⛔ TASK-437T: how hard it is let go, 0–127.
    ReleaseVelocity,
    /// ⛔ TASK-437T: Mod X, 0–127.
    ModX,
    /// ⛔ TASK-437T: Mod Y, 0–127.
    ModY,
    /// ⛔ TASK-437T: a slide note, 0 or 1.
    Slide,
    /// ⛔ TASK-437T: a portamento note, 0 or 1.
    Portamento,
    /// ⛔ TASK-437T: its group, 0 for none.
    Group,
}

impl NoteValueField {
    /// ⛔ The note field it writes, and the range a value is clamped into.
    const fn field(self) -> (NoteField, i16, i16) {
        match self {
            // ⚠ `i16` from `i8` by hand: `From` is not `const`.
            Self::Pan => (NoteField::Pan, -(MAX_NOTE_PAN as i16), MAX_NOTE_PAN as i16),
            Self::Fine => (
                NoteField::Fine,
                -(MAX_FINE_CENTS as i16),
                MAX_FINE_CENTS as i16,
            ),
            Self::Colour => (NoteField::Channel, 0, MAX_COLOUR as i16),
            Self::ReleaseVelocity => (NoteField::ReleaseVelocity, 0, 127),
            Self::ModX => (NoteField::ModX, 0, 127),
            Self::ModY => (NoteField::ModY, 0, 127),
            Self::Slide => (NoteField::Slide, 0, 1),
            Self::Portamento => (NoteField::Portamento, 0, 1),
            Self::Group => (NoteField::Group, 0, i16::MAX),
        }
    }
}

/// ⛔ **The last of the sixteen colours** — a MIDI channel's range (TASK-437R).
pub const MAX_COLOUR: u8 = 15;

/// ⛔ **What one note's number becomes** — TASK-437R, see [`EditorEdit::SetNoteValues`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteValue {
    /// Which note.
    pub note: String,
    /// Its number now. ⚠ Clamped into the field's range.
    pub value: i16,
}

/// A note to draw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NewNote {
    /// Where it starts, in ticks from the start of the source.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// How long it lasts.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// MIDI pitch, 0–127.
    pub pitch: u8,
    /// How hard it was struck, 1–127.
    pub velocity: u8,
}

/// Where one note lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteMove {
    /// Which note.
    pub note: String,
    /// Where it starts now.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// ⛔ **Its pitch now, when the drag was diagonal** — CRA15.
    ///
    /// ▶ A diagonal drag was `moveNotes` then `transposeNotes`: two operations,
    /// and the first press of undo left the notes at the new time on the old
    /// pitch — a state the producer never made. ⚠ `None` leaves the pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pitch: Option<u8>,
}

/// ⛔ **What one note's length becomes, and where it starts when the LEFT edge
/// was dragged** — IB1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteLength {
    /// Which note.
    pub note: String,
    /// How long it lasts now. ⚠ At least one tick — see the arm.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// ⛔ **Where it starts now, for a drag of the START edge.** ⚠ `None` keeps
    /// the start — the end edge's drag. With it, the caller keeps the END where
    /// it was by sending `old end − new start` as the length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub start_tick: Option<u64>,
}

/// What one note's pitch becomes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NotePitch {
    /// Which note.
    pub note: String,
    /// Its pitch now.
    pub pitch: u8,
}

/// What one note's velocity becomes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteVelocity {
    /// Which note.
    pub note: String,
    /// Its velocity now.
    pub velocity: u8,
}

/// What one note's chance becomes — B5-2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteChance {
    /// Which note.
    pub note: String,
    /// How often it plays now, 0–100.
    pub chance: u8,
}

/// What one note's velocity deviation becomes — B5-3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct NoteDeviation {
    /// Which note.
    pub note: String,
    /// How far its velocity may wander now, 0–127.
    pub deviation: u8,
}

/// ⛔ **What one AUDIO clip looks like** — TASK-055A.
///
/// ⚠ The peaks are NOT here. They come from the same cache the arrangement
/// draws from (`arrangement_peaks`), keyed by source — one read per file rather
/// than one per surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct AudioEditorView {
    /// Which clip is open.
    pub clip: String,
    /// The samples it plays, so the peaks can be fetched.
    pub source_id: String,
    /// What the producer calls it.
    pub name: String,
    /// How long the clip is, in ticks.
    #[ts(type = "number")]
    pub length_ticks: u64,
    /// Where it sits on the timeline, so the playhead can be drawn over it.
    #[ts(type = "number")]
    pub start_tick: u64,
    /// ⛔ **Whether the material repeats to fill the clip** — `loop_enabled`.
    pub looping: bool,
    /// ⛔ **How many source frames the clip's length covers.**
    ///
    /// ⛔ **Computed HERE, over the project's tempo map, by the same
    /// conversion playback uses.** A panel that worked it out from the tempo
    /// would be a second answer to "where in the file is this tick", and § 5 is
    /// written against exactly that. ⚠ A clip spanning a tempo change is
    /// linearised across its own length, which is what the arrangement's
    /// waveform already does.
    #[ts(type = "number")]
    pub clip_frames: u64,
    /// Where in the source it begins, in FRAMES.
    #[ts(type = "number")]
    pub source_start_frame: u64,
    /// ⛔⛔ **HOW FAR A TRIM HAS ALREADY MOVED THE CLIP'S WINDOW** — IB3,
    /// `content_offset_ticks`.
    ///
    /// ▶ A trim from this panel has to ADD to the offset an earlier trim left,
    /// or the audio slides. The page read it off the arrangement's loaded clips,
    /// which a detached window or a far-scrolled arrangement does not have — so
    /// it fell back to zero and the trim threw the earlier one away.
    #[ts(type = "number")]
    pub content_offset_ticks: u64,
    /// How many frames the source has.
    #[ts(type = "number")]
    pub source_frames: u64,
    /// The rate the file is at. ⛔ See the note on sample-rate conversion.
    pub source_rate: u32,
    /// The session's rate, so a mismatch can be SAID rather than discovered.
    pub session_rate: u32,
    /// Ticks per quarter note.
    pub ppq: u32,
    /// The fade in, in ticks, and its curve.
    #[ts(type = "number")]
    pub fade_in_ticks: u64,
    /// The fade out.
    #[ts(type = "number")]
    pub fade_out_ticks: u64,
    /// The clip's fixed gain, in decibels. ⚠ Distinct from the envelope.
    pub gain_db: f32,
    /// ⛔ Plays backwards.
    pub reversed: bool,
    /// ⛔ Brought to a peak of 0 dBFS on playback.
    pub normalized: bool,
    /// The gain envelope, in ticks from the start of the clip.
    pub gain_points: Vec<EditorGainPoint>,
    /// ⛔ The DC offset being subtracted. ⚠ Zero is no removal.
    pub dc_offset: f32,
    /// ⛔⛔ **HOW THIS CLIP IS FITTED TO THE TEMPO MAP** -- `off`, `repitch` or
    /// `stretch`.
    ///
    /// ▶ A field nothing read until 2026-09-16: the playback piece had no rate
    /// and every read was 1:1, so the mode changed the project file and not the
    /// sound. `playback::rate_of` is what reads it now.
    pub stretch: String,
    /// ⛔⛔ **HOW MANY BARS THE MATERIAL IS SAID TO BE**, or 0 for unwarped.
    ///
    /// ⚠ Derived from the warp marks rather than stored twice: the marks ARE
    /// the mapping, and a second number beside them is one that can disagree.
    /// ▶ Zero means no marks, which is what a clip is dropped in with.
    pub warp_bars: u32,
    /// ⛔⛔ **WHETHER REPITCH CAN BE USED ON THIS CLIP AT ALL.**
    ///
    /// ⚠ False for a reversed or a looping clip: both of those choose WHICH
    /// frames to read, and combining either with a fractional cursor is a second
    /// mapping that is not built. ▶ The panel disables the control and says
    /// why -- § F-34 -- rather than letting a producer set it and hear nothing.
    /// ⚠ And `Stretch` (TASK-413) with it, for the same two reasons.
    pub can_repitch: bool,
    /// ⛔⛔ **THE SPANS MOVED IN PITCH, AS THE WAVEFORM DRAWS THEM** — TASK-412.
    ///
    /// ⚠ In ticks from the clip's start, worked out HERE from the source frames
    /// the moves are kept in, through the same window playback reads — a page
    /// that converted them would be a second answer to "where in the file is
    /// this tick". A move on material the clip no longer shows (trimmed away)
    /// is left out; on a repeating clip, its first pass.
    pub pitch_moves: Vec<EditorPitchMove>,
}

/// ⛔ **One pitch move, as the audio editor draws it** — TASK-412.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorPitchMove {
    /// Where it starts, in ticks from the start of the clip.
    #[ts(type = "number")]
    pub from_tick: u64,
    /// Where it ends. ⚠ Exclusive.
    #[ts(type = "number")]
    pub to_tick: u64,
    /// Up or down by semitones.
    pub semitones: i8,
    /// Then by cents.
    pub cents: i8,
}

/// One point on a clip's gain envelope, as the editor draws it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorGainPoint {
    /// Where it sits, in ticks from the start of the clip.
    #[ts(type = "number")]
    pub tick: u64,
    /// The gain there, 0.0 to 1.0. ⚠ Zero is silence.
    pub gain: f32,
}

/// ⛔ **The seven note transforms** — TASK-056, FR-021.
///
/// ⚠ Each carries its own arguments rather than sharing one bag of optional
/// numbers: a `strength` that means nothing to `Invert` is a field every reader
/// has to know to ignore, and a caller can set by accident.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "do")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum NoteTransform {
    /// ⛔ Upside down about a pitch. ⚠ A pitch, never "the middle".
    Invert {
        /// ⛔⛔ **`None` MEANS *THE LOWEST NOTE OF THE PATTERN BEING
        /// TRANSFORMED*, AND IT IS RESOLVED HERE RATHER THAN BY THE PANEL.**
        ///
        /// ▶ The roll used to send the lowest note of the **open clip**, and
        /// `TransformMany` then folded seven other patterns about that pitch —
        /// so inverting a lead clip about a bass clip's floor flattened whole
        /// patterns onto pitch 127, silently, from a control that looked like
        /// it did one thing. ⚠ An intent resolved into a value before the model
        /// can see how many patterns it applies to is the same mistake
        /// `Project::in_key` is written against, one layer up.
        axis: Option<u8>,
    },
    /// ⛔ Backwards, across the notes' own span.
    Reverse,
    /// ⛔ Scaled in time about the first note.
    Stretch {
        /// How much. ⚠ Bounded — see `transform::MAX_STRETCH`.
        factor: f64,
    },
    /// ⛔ Every note reaches the next one on its own pitch.
    Legato,
    /// ⛔ Pulled towards the grid, by `strength`, with `swing`.
    ///
    /// ⛔⛔ C10 (488.2): **the grid the roll DRAWS** — the song's bars, the step counted
    /// from each bar's start (`transform::Grid`), not multiples of the step from the
    /// pattern's own tick 0.
    Quantize {
        /// The snap's step, in ticks, counted from each bar's start. ⚠ 0 is the bars
        /// alone (the bar snap: a bar's length is the metre's where the note is).
        #[ts(type = "number")]
        grid: u64,
        /// ⛔ C10: the song tick the pattern's tick 0 sits at — the open clip's start
        /// less its window's start, 0 for a rack part. ⚠ `TransformMany` reads each
        /// clip's own from the project and ignores this.
        #[ts(type = "number")]
        offset: i64,
        /// How far towards it, 0.0 to 1.0.
        strength: f64,
        /// How far the odd positions are pushed later, 0.0 to 1.0.
        swing: f64,
    },
    /// ⛔ The feel put back. ⚠ Seeded, so it is reproducible.
    Humanize {
        /// The most a note may move, in ticks.
        #[ts(type = "number")]
        timing: u64,
        /// The most a velocity may change.
        velocity: u8,
        /// ⛔ The seed. ⚠ The SAME seed gives the same notes everywhere.
        #[ts(type = "number")]
        seed: u32,
    },
    /// ⛔ Every note to the nearest pitch in the project's scale.
    ToScale,
    /// ⛔⛔ **A chord becomes a line** — B5-4. ⚠ A group of one is left alone.
    Arpeggiate {
        /// How far apart the notes land, in ticks.
        #[ts(type = "number")]
        step: u64,
    },
    /// ⛔ **A chord rolled, keeping its shape** — B5-4.
    Strum {
        /// How far apart the attacks are. ⚠ **Negative strums downwards.**
        #[ts(type = "number")]
        spread: i64,
    },
    /// ⛔ **A grace note before each one** — B5-4. ⚠ It ADDS notes.
    Flam {
        /// How far before, in ticks.
        #[ts(type = "number")]
        before: u64,
    },
    /// ⛔ **One note becomes several** — B5-4. ⚠ It ADDS notes.
    Chop {
        /// How long each piece is, in ticks.
        #[ts(type = "number")]
        piece: u64,
    },
    /// ⛔⛔ **Every note becomes a chord** — B5-5. ⚠ It ADDS notes.
    Chord {
        /// The semitones above each note. ⚠ `[0, 4, 7]` is a major triad.
        intervals: Vec<i8>,
    },
    /// ⛔⛔ **Consecutive notes on one pitch become one** — B5-6. ⚠ It REMOVES
    /// notes, which is the half `write_notes` could not express.
    Glue {
        /// How wide a gap still counts as touching, in ticks.
        #[ts(type = "number")]
        gap: u64,
    },
    /// ⛔⛔ **Every note folded into a range of pitches, by whole octaves** —
    /// TASK-437R (FL Studio's *Limit*). ⚠ A note keeps its pitch class; where no
    /// octave of it fits (a range under an octave), it lands on the octave nearest.
    Limit {
        /// The lowest pitch kept, 0–127.
        low: u8,
        /// The highest, 0–127. ⚠ At or above `low`.
        high: u8,
    },
    /// ⛔ **Every length scaled** — TASK-437R, articulation (staccato, portato).
    /// ⚠ Never shorter than one tick; the starts stay.
    ScaleLengths {
        /// How long, as a percentage of each note's own length, 1–1000.
        percent: u16,
    },
    /// ⛔ **Every length set to one value** — TASK-437R (*discard lengths*: one step).
    FixLengths {
        /// The length, in ticks. ⚠ At least one.
        #[ts(type = "number")]
        ticks: u64,
    },
    /// ⛔ **Every END pulled to the nearest grid line** — TASK-437R. ▶ Quantize moves
    /// the starts only (on purpose); this is the other half, for a phrase whose
    /// lengths were played loose. ⚠ A note never ends on or before its start.
    /// ⛔ C10 (488.2): on the lines the roll draws, as [`NoteTransform::Quantize`].
    QuantizeEnds {
        /// The snap's step, in ticks, counted from each bar's start; 0 the bars alone.
        #[ts(type = "number")]
        grid: u64,
        /// ⛔ C10: where the pattern's tick 0 sits on the song — see
        /// [`NoteTransform::Quantize`]'s.
        #[ts(type = "number")]
        offset: i64,
    },
    /// ⛔ **Every velocity scaled, then moved** — TASK-437R (FL Studio's *scale
    /// levels*): louder or softer with the differences between the notes kept.
    /// ⚠ Clamped into 1–127, so a note never becomes a note-off.
    ScaleVelocities {
        /// How much, as a percentage of each velocity, 0–400.
        percent: u16,
        /// Then added, −127 to 127.
        offset: i16,
    },
}

impl NoteTransform {
    /// ⛔ C10 (488.2): **this transform as one clip runs it** — a quantize's grid moved to
    /// `zero`, the song tick where THAT clip puts its pattern's tick 0. ⚠ What
    /// `TransformMany` runs per pattern: the page knows only the open clip's place.
    fn placed_at(&self, zero: i64) -> Self {
        match *self {
            Self::Quantize {
                grid,
                strength,
                swing,
                ..
            } => Self::Quantize {
                grid,
                offset: zero,
                strength,
                swing,
            },
            Self::QuantizeEnds { grid, .. } => Self::QuantizeEnds { grid, offset: zero },
            _ => self.clone(),
        }
    }
}

/// ⛔ **Every gesture the audio clip editor makes.**
///
/// ⚠ The variants are verbs without a shared `Set` prefix, because the serde
/// tag is `do` — `do: "setGainPoints"` says "set" twice and the tag is already
/// the verb.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "do")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum AudioEditorEdit {
    /// Play it backwards, or stop.
    Reverse {
        /// Which clip.
        clip: String,
        /// Whether it plays backwards.
        on: bool,
    },
    /// Bring it to a peak of 0 dBFS on playback, or stop.
    Normalize {
        /// Which clip.
        clip: String,
        /// Whether it is normalised.
        on: bool,
    },
    /// ⛔⛔ **How this clip is fitted to the tempo map.**
    Stretch {
        /// Which clip.
        clip: String,
        /// `off`, `repitch` or `stretch`.
        mode: String,
    },
    /// ⛔⛔ **How many bars the material is** -- 0 clears the warp.
    ///
    /// ▶ The marks themselves are worked out in Rust, where the tempo and
    /// time-signature maps are. A page that computed a tick would be a second
    /// answer to "where in the file is this tick".
    WarpBars {
        /// Which clip.
        clip: String,
        /// How many bars the source material lasts.
        bars: u32,
    },
    /// Move where in the source the clip begins.
    MoveStart {
        /// Which clip.
        clip: String,
        /// The frame it begins at.
        #[ts(type = "number")]
        frame: u64,
    },
    /// Replace the gain envelope. ⚠ Empty is unity everywhere.
    DrawEnvelope {
        /// Which clip.
        clip: String,
        /// Its points.
        points: Vec<EditorGainPoint>,
    },
    /// ⛔ **Silence one span of the clip**, in ticks from its start.
    Silence {
        /// Which clip.
        clip: String,
        /// Where the silence begins.
        #[ts(type = "number")]
        from_tick: u64,
        /// Where it ends. ⚠ Exclusive.
        #[ts(type = "number")]
        to_tick: u64,
    },
    /// ⛔ **Repeat the material to fill the clip**, or stop — `loop_enabled`.
    ///
    /// ⛔ **The field has existed since Phase 3 and nothing could set it.** The
    /// arrangement already drew the repeat marks; a producer had no way to ask
    /// for them. Trap 10, and this is the door.
    Repeat {
        /// Which clip.
        clip: String,
        /// Whether the material repeats.
        on: bool,
    },
    /// ⛔ **Subtract the file's mean from every sample**, or stop.
    RemoveDc {
        /// Which clip.
        clip: String,
        /// Whether the offset is removed.
        on: bool,
    },
    /// ⛔ **Take every pitch move off the clip** — TASK-412. ⚠ One press of
    /// undo puts them all back. (A move is ADDED through `audio_pitch_move`,
    /// which makes the moved audio before it commits — see
    /// [`pitch_move_gesture`].)
    ClearPitchMoves {
        /// Which clip.
        clip: String,
    },
}

/// ⛔ **What one audio clip looks like.**
///
/// # Errors
/// Names what was not there — a clip this project does not have, or one that
/// holds notes rather than audio.
pub fn audio_view(
    project: &Project,
    clip: &str,
    session_rate: u32,
) -> Result<AudioEditorView, EditError> {
    let id = parse_clip(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;

    // ⚠ `source_start_frame` is deliberately NOT taken here: the window this
    // view draws is `clipwindow::source_start_of`, which folds in the trim.
    let ClipContent::Audio {
        source_id,
        reversed,
        normalized,
        stretch,
        ref warp_markers,
        ..
    } = found.content
    else {
        // ⚠ The mirror of the piano roll's refusal: a MIDI clip has an editor
        // too, and the sentence says which.
        return Err("that clip holds notes, not audio".to_owned());
    };

    let source = project
        .audio_source(source_id)
        .ok_or_else(|| "the samples this clip plays are missing".to_owned())?;

    Ok(AudioEditorView {
        clip: id.to_string(),
        source_id: source_id.to_string(),
        name: found.name.clone(),
        length_ticks: found.length_ticks,
        start_tick: found.start_tick,
        clip_frames: crate::clipwindow::frames_between(
            project,
            found.start_tick,
            found.start_tick.saturating_add(found.length_ticks),
            session_rate,
        ),
        // ⛔⛔ **`source_start_of`, NOT the bare field** — see `clipwindow`.
        // A trim from the left, a split and a cut all move
        // `content_offset_ticks`; reading `source_start_frame` alone drew the
        // waveform of a window the engine was not playing, so the producer saw
        // the head of the take and heard it too, on the clip that is supposed
        // to be the TAIL.
        source_start_frame: crate::clipwindow::source_start_of(project, found, source.sample_rate),
        // ⛔ IB3 — what a trim from this panel adds to rather than replaces.
        content_offset_ticks: found.content_offset_ticks,
        // ⛔ **Whether the material repeats** — `loop_enabled`, which nothing
        // could set until TASK-063A's neighbourhood. The arrangement has drawn
        // the repeat marks since Phase 4.
        looping: found.loop_enabled,
        source_frames: source.frames,
        source_rate: source.sample_rate,
        session_rate,
        ppq: project.ppq(),
        fade_in_ticks: found.fade_in.length_ticks,
        fade_out_ticks: found.fade_out.length_ticks,
        gain_db: found.gain_db,
        reversed,
        normalized,
        gain_points: found
            .gain_points
            .iter()
            .map(|point| EditorGainPoint {
                tick: point.tick,
                gain: point.gain,
            })
            .collect(),
        dc_offset: found.dc_offset,
        stretch: match stretch {
            wavelyne_project::clip::StretchMode::Repitch => "repitch",
            wavelyne_project::clip::StretchMode::Stretch => "stretch",
            wavelyne_project::clip::StretchMode::Off => "off",
        }
        .to_owned(),
        // ⚠ **Derived from the marks, not stored beside them.** The marks are
        // the mapping; a second number would be one that can disagree with it.
        // ▶ The span between the two marks, divided by a bar, is how many bars
        // the producer said the material was.
        warp_bars: {
            let bars = warp_markers
                .first()
                .zip(warp_markers.last())
                .map_or(0, |(first, last)| {
                    let per_bar = ticks_per_bar(
                        signature_at(found.start_tick, project.time_sig_map()),
                        wavelyne_project::project::PPQ,
                    );
                    last.tick.saturating_sub(first.tick) / per_bar.max(1)
                });
            u32::try_from(bars).unwrap_or(u32::MAX)
        },
        // ⛔ **Reversed and looping both rule it out** -- see the field.
        can_repitch: !reversed && !found.loop_enabled,
        pitch_moves: drawn_moves(project, found),
    })
}

/// ⛔⛔ **WHERE A CLIP'S TICKS FALL IN ITS SOURCE'S FRAMES** — TASK-412: the
/// window a pitch move drawn on the waveform is written through, and read back
/// through to be drawn.
///
/// ⚠ **The mapping playback reads by, in the source's own frames**:
/// `clipwindow::source_start_of` where tick zero is, and the material walked at
/// `clipwindow::warp_rate` (a repitched or stretched clip skips `r` source
/// frames per frame of timeline). A reversed clip reads its window backwards
/// from the far end; a repeating one wraps at its material's end.
struct SourceWindow {
    /// The source frame under the clip's tick zero.
    start: u64,
    /// Source frames walked per frame of timeline.
    rate: f64,
    /// The source's own rate, which every frame here is at.
    source_rate: u32,
    /// How many frames the source has.
    source_frames: u64,
    /// How long the clip is, in timeline frames at the source's rate.
    clip_frames: u64,
    reversed: bool,
    /// The material a repeating clip wraps at, or `None`.
    material: Option<u64>,
    /// Where the clip starts on the timeline, for the tempo map.
    start_tick: u64,
}

impl SourceWindow {
    fn of(project: &Project, clip: &Clip) -> Option<Self> {
        let ClipContent::Audio {
            source_id,
            reversed,
            ..
        } = clip.content
        else {
            return None;
        };
        let source = project.audio_source(source_id)?;
        let source_rate = source.sample_rate.max(1);
        let start = crate::clipwindow::source_start_of(project, clip, source_rate);
        Some(Self {
            start,
            rate: crate::clipwindow::warp_rate(project, clip, source_rate),
            source_rate,
            source_frames: source.frames,
            clip_frames: crate::clipwindow::frames_between(
                project,
                clip.start_tick,
                clip.end_tick(),
                source_rate,
            ),
            reversed,
            material: clip
                .loop_enabled
                .then(|| source.frames.saturating_sub(start))
                .filter(|material| *material > 0),
            start_tick: clip.start_tick,
        })
    }

    /// Timeline frames (at the source's rate) from the clip's start to `tick`
    /// into it.
    fn frames_to(&self, project: &Project, tick: u64) -> u64 {
        crate::clipwindow::frames_between(
            project,
            self.start_tick,
            self.start_tick.saturating_add(tick),
            self.source_rate,
        )
    }

    /// The source spans `from..to` ticks into the clip plays, in the source's
    /// frames, held to the file — one, or two where a repeat wraps inside it.
    fn spans(&self, project: &Project, from: u64, to: u64) -> Vec<(u64, u64)> {
        let (a, b) = (self.frames_to(project, from), self.frames_to(project, to));
        // ⛔ **Two ends on one frame are no span** (425.2). ▶ On a repeating
        // clip they were the same place in the material, so the span wrapped
        // as a whole repeat and moved every frame of it — a tick's selection at
        // a fast tempo over a low-rate take.
        if b <= a {
            return Vec::new();
        }
        let spans = if self.reversed {
            let end = self.start.saturating_add(self.clip_frames);
            vec![(end.saturating_sub(b), end.saturating_sub(a))]
        } else if let Some(material) = self.material {
            if b - a >= material {
                vec![(self.start, self.start + material)]
            } else {
                let (p, q) = (a % material, b % material);
                if p < q {
                    vec![(self.start + p, self.start + q)]
                } else {
                    vec![
                        (self.start + p, self.start + material),
                        (self.start, self.start + q),
                    ]
                }
            }
        } else {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let walk = |frames: u64| (frames as f64 * self.rate).round() as u64;
            vec![(self.start + walk(a), self.start + walk(b))]
        };
        spans
            .into_iter()
            .map(|(p, q)| (p.min(self.source_frames), q.min(self.source_frames)))
            .filter(|(p, q)| p < q)
            .collect()
    }

    /// The ticks into the clip where source frame `frame` is first heard, or
    /// `None` when the clip does not show it.
    fn tick_of(&self, project: &Project, frame: u64) -> Option<u64> {
        let into = if self.reversed {
            self.start
                .saturating_add(self.clip_frames)
                .checked_sub(frame)?
        } else {
            let past = frame.checked_sub(self.start)?;
            if self.material.is_some() {
                past
            } else {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let timeline = (past as f64 / self.rate.max(f64::EPSILON)).round() as u64;
                timeline
            }
        };
        if into > self.clip_frames {
            return None;
        }
        let map = project.tempo_map();
        let ppq = project.ppq();
        let begins = wavelyne_project::timeline::seconds_at(self.start_tick, ppq, map);
        #[allow(clippy::cast_precision_loss)]
        let seconds = begins + into as f64 / f64::from(self.source_rate);
        let tick = wavelyne_project::timeline::tick_at(seconds, ppq, map);
        Some(tick.saturating_sub(self.start_tick))
    }
}

/// ⛔ **The clip's pitch moves, in ticks from its start** — see
/// `AudioEditorView::pitch_moves`.
fn drawn_moves(project: &Project, clip: &Clip) -> Vec<EditorPitchMove> {
    let ClipContent::Audio {
        ref pitch_moves, ..
    } = clip.content
    else {
        return Vec::new();
    };
    let Some(window) = SourceWindow::of(project, clip) else {
        return Vec::new();
    };
    pitch_moves
        .iter()
        .filter_map(|step| {
            let a = window.tick_of(project, step.start_frame);
            let b = window.tick_of(project, step.end_frame);
            // ⚠ Held to the clip where only one end is inside it; a reversed
            // clip hears the end first.
            let (from, to) = match (a, b) {
                (Some(a), Some(b)) => (a.min(b), a.max(b)),
                (Some(a), None) if window.reversed => (0, a),
                (Some(a), None) => (a, clip.length_ticks),
                (None, Some(b)) if window.reversed => (b, clip.length_ticks),
                (None, Some(b)) => (0, b),
                (None, None) => return None,
            };
            (from < to).then_some(EditorPitchMove {
                from_tick: from,
                to_tick: to.min(clip.length_ticks),
                semitones: step.semitones,
                cents: step.cents,
            })
        })
        .collect()
}

/// ⛔⛔ **A SPAN OF A CLIP MOVED IN PITCH, FORMANTS KEPT** — TASK-412, FR-120.
///
/// `from_tick..to_tick` is the span chosen on the waveform, in ticks from the
/// clip's start; it is written into the clip's moves in the SOURCE's frames
/// ([`SourceWindow`]), after every move already there, so where two overlap the
/// new one wins. `semitones` is held to ±12 and `cents` to ±50.
///
/// Answers the gesture and the rendition the clip will need once it lands
/// (`None` when the source has no file here to make one from): the command
/// makes that rendition with the bar BEFORE it commits, so the move is heard the
/// moment it is in the project.
///
/// # Errors
/// Names what was not there, or a move of nothing, in the producer's words.
pub fn pitch_move_gesture(
    project: &Project,
    clip: &str,
    from_tick: u64,
    to_tick: u64,
    semitones: i32,
    cents: i32,
) -> Result<(ops::Gesture, Option<crate::rendition::Plan>), EditError> {
    use wavelyne_project::clip::{PitchMove, MAX_PITCH_CENTS, MAX_PITCH_SEMITONES};
    let id = parse_clip(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    let ClipContent::Audio {
        ref pitch_moves, ..
    } = found.content
    else {
        return Err("that clip holds notes, not audio".to_owned());
    };
    let semitones = i8::try_from(semitones.clamp(
        i32::from(-MAX_PITCH_SEMITONES),
        i32::from(MAX_PITCH_SEMITONES),
    ))
    .unwrap_or(0);
    let cents = i8::try_from(cents.clamp(i32::from(-MAX_PITCH_CENTS), i32::from(MAX_PITCH_CENTS)))
        .unwrap_or(0);
    if semitones == 0 && cents == 0 {
        return Err("a move of no semitones and no cents changes nothing".to_owned());
    }
    let to_tick = to_tick.min(found.length_ticks);
    if from_tick >= to_tick {
        return Err("a pitch move needs a span with something in it".to_owned());
    }
    let window = SourceWindow::of(project, found)
        .ok_or_else(|| "the samples this clip plays are missing".to_owned())?;
    let spans = window.spans(project, from_tick, to_tick);
    if spans.is_empty() {
        return Err("that span is past the end of the clip's audio".to_owned());
    }
    let mut moves = pitch_moves.clone();
    moves.extend(spans.into_iter().map(|(start_frame, end_frame)| PitchMove {
        start_frame,
        end_frame,
        semitones,
        cents,
    }));
    let gesture = ops::edit_audio_clip(project, id, ops::AudioClipEdit::PitchMoves(moves))
        .ok_or_else(|| "that clip holds notes, not audio".to_owned())?;

    // ⛔ **The rendition of the clip AS THE GESTURE WRITES IT** (425.2), never of the moves as
    // asked: past `MAX_PITCH_MOVES` the builder lets the oldest go, and a plan named from all of
    // them made, with the bar, a rendition of a clip that never existed — while the committed
    // move played unmoved until the background worker reached the real one.
    let plan = gesture
        .1
        .iter()
        .find_map(|edit| match &edit.after {
            Value::Clip(after) if after.id == id => Some(after),
            _ => None,
        })
        .and_then(|after| crate::rendition::plan(project, after));
    Ok((gesture, plan))
}

/// ⛔ **The rendition this clip needs now, if any** — TASK-413: what *Stretch*
/// asks to be made with the bar once the mode, or the bars, have changed.
///
/// # Errors
/// Names a clip that is not there.
pub fn rendition_of(
    project: &Project,
    clip: &str,
) -> Result<Option<crate::rendition::Plan>, EditError> {
    let id = parse_clip(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    Ok(crate::rendition::plan(project, found))
}

/// How many points a detached stamp becomes.
///
/// ⛔ **Enough that the detached points render the same line.** A Kata's shape
/// can be bent and an automation point carries one bend per segment; sampling
/// finely enough makes the two the same curve, which is what makes *Detach*
/// safe. ⚠ 128 across a stamp is far finer than a fader can be heard moving.
const DETACH_POINTS: usize = 128;

/// The clip this identifier names. ⛔ Garbage is an error, never a nil id.
///
/// ⚠ **One parser and one message for the editor.** The wording is the
/// editor's own — `arrangement::clip_id` says *"clip id"* — and was kept as it
/// was, because a refusal is text the page shows.
fn parse_clip(text: &str) -> Result<ClipId, EditError> {
    ClipId::parse(text).ok_or_else(|| "that is not a clip identifier".to_owned())
}

/// The track this identifier names, if the project has it.
///
/// ⚠ Checked rather than parsed and trusted: a kit edit for a track that is
/// gone would commit an operation against nothing and report success.
fn track_id(project: &Project, track: &str) -> Result<wavelyne_project::TrackId, EditError> {
    let id = wavelyne_project::TrackId::parse(track)
        .ok_or_else(|| "that is not a track identifier".to_owned())?;
    if project.track(id).is_none() {
        return Err("there is no such track".to_owned());
    }
    Ok(id)
}

/// ⛔ **Turns one audio-editor edit into one gesture.**
///
/// # Errors
/// Names what was not there, in the producer's words.
pub fn audio_gesture(
    project: &Project,
    edit: &AudioEditorEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    // ⚠ **Silence and DC leave through their own doors**, because one reads
    // the clip's own envelope and the other reads the FILE. They are arms of
    // this match rather than a pre-pass, so a variant added later cannot be
    // forgotten — the compiler asks about it here.
    let (clip, change) = match edit {
        AudioEditorEdit::Silence {
            clip,
            from_tick,
            to_tick,
        } => return silence_gesture(project, clip, *from_tick, *to_tick),
        AudioEditorEdit::RemoveDc { clip, on } => return dc_gesture(project, clip, *on),
        AudioEditorEdit::Repeat { clip, on } => return repeat_gesture(project, clip, *on),
        AudioEditorEdit::ClearPitchMoves { clip } => {
            (clip, ops::AudioClipEdit::PitchMoves(Vec::new()))
        }
        AudioEditorEdit::Reverse { clip, on } => (clip, ops::AudioClipEdit::Reversed(*on)),
        AudioEditorEdit::Normalize { clip, on } => (clip, ops::AudioClipEdit::Normalized(*on)),
        AudioEditorEdit::Stretch { clip, mode } => (
            clip,
            ops::AudioClipEdit::Stretch(match mode.as_str() {
                "repitch" => wavelyne_project::clip::StretchMode::Repitch,
                "stretch" => wavelyne_project::clip::StretchMode::Stretch,
                // ⚠ Anything else is Off rather than a refusal: the page sends
                // one of three words and an unknown one means "do not fit".
                _ => wavelyne_project::clip::StretchMode::Off,
            }),
        ),
        AudioEditorEdit::WarpBars { clip, bars } => (clip, ops::AudioClipEdit::WarpBars(*bars)),
        AudioEditorEdit::MoveStart { clip, frame } => {
            (clip, ops::AudioClipEdit::SourceStartFrame(*frame))
        }
        AudioEditorEdit::DrawEnvelope { clip, points } => (
            clip,
            ops::AudioClipEdit::GainPoints(
                points
                    .iter()
                    .map(|point| wavelyne_project::clip::GainPoint {
                        tick: point.tick,
                        // ⚠ Clamped, like a note's velocity: a curve dragged
                        // past the top of its own lane asked for the top.
                        gain: point.gain.clamp(0.0, 1.0),
                    })
                    .collect(),
            ),
        ),
    };

    let id = parse_clip(clip)?;
    ops::edit_audio_clip(project, id, change)
        .ok_or_else(|| "that clip holds notes, not audio".to_owned())
}

/// ⛔ **Repeating a clip, from either editor.**
///
/// ⛔ **One function, because there are two doors and one field.** The audio
/// editor and the piano roll both offer the button — a pattern repeats exactly
/// as a sample does — and two arms building the same gesture had already
/// diverged: one checked that the clip existed and the other did not, so the
/// same press on a deleted clip reported differently depending on which panel
/// was open. Found by the Phase Gate 5 review.
///
/// ⚠ **Not an `AudioClipEdit`.** Looping belongs to the CLIP rather than to
/// its audio content, so it goes through the same `ops::set_clip_loop` the
/// arrangement would.
///
/// # Errors
/// Names what was not there, in the producer's words.
fn repeat_gesture(
    project: &Project,
    clip: &str,
    on: bool,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = parse_clip(clip)?;
    if project.clip(id).is_none() {
        return Err("there is no such clip".to_owned());
    }
    Ok(ops::set_clip_loop(id, on))
}

/// ⛔ **Silence is the ENVELOPE at zero**, not a fifth kind of edit.
///
/// ⛔ **Four points, not two.** A span written as two points would ramp the
/// whole clip down into it and back out — a fade, not a silence. The two extra
/// points hold unity at the edges of the span, so what is silenced is exactly
/// what was asked for.
///
/// ⚠ And silence is a gain of **zero**, never a level in decibels: silence in
/// decibels is negative infinity, which no file format round-trips and no
/// interpolation passes through. See `GainPoint`.
///
/// # Errors
/// Names what was not there, in the producer's words.
fn silence_gesture(
    project: &Project,
    clip: &str,
    from_tick: u64,
    to_tick: u64,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = parse_clip(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    if from_tick >= to_tick {
        return Err("a silence needs a span with something in it".to_owned());
    }

    // ⚠ A point ONE tick outside the span each side, so the silence has an
    // edge rather than a slope across the rest of the clip.
    //
    // ⛔⛔ CRAPP9 — **AND THE EDGE HOLDS WHAT THE ENVELOPE WAS THERE, NOT UNITY.**
    // ▶ Both outer points were written at 1.0, so silencing a word in a take
    // whose envelope sat at 0.3 ramped the neighbourhood up to full level: a
    // +10 dB swell into and out of every silence. ⚠ Read from the envelope as it
    // was, before any of its points in the span are dropped below.
    let before = envelope_at(&found.gain_points, from_tick.saturating_sub(1));
    let after = envelope_at(&found.gain_points, to_tick.saturating_add(1));
    let mut edges = vec![(from_tick, 0.0_f32), (to_tick, 0.0)];
    // ⚠ A span from tick 0 has no "before": an edge point there would sit on the
    // same tick as the silence and hold the first frame at its old level.
    if from_tick > 0 {
        edges.insert(0, (from_tick - 1, before));
    }
    edges.push((to_tick.saturating_add(1), after));

    let mut points: Vec<wavelyne_project::clip::GainPoint> = found
        .gain_points
        .iter()
        .filter(|point| point.tick + 1 < from_tick || point.tick > to_tick + 1)
        .copied()
        .collect();
    for (tick, gain) in edges {
        points.push(wavelyne_project::clip::GainPoint { tick, gain });
    }

    ops::edit_audio_clip(project, id, ops::AudioClipEdit::GainPoints(points))
        .ok_or_else(|| "that clip holds notes, not audio".to_owned())
}

/// ⛔ **The envelope's gain at a tick into the clip** — CRAPP9.
///
/// ⚠ **The renderer's rule, in the clip's own ticks**: linear between points,
/// flat outside them, and an empty envelope is unity. `playback::envelope_at`
/// answers the same question in frames, after the tempo map; within one
/// segment the two agree, and the only place this is asked is the two ticks
/// either side of a silence.
fn envelope_at(points: &[wavelyne_project::clip::GainPoint], at: u64) -> f32 {
    let Some(first) = points.first() else {
        return 1.0;
    };
    if at <= first.tick {
        return first.gain;
    }
    let mut previous = *first;
    for point in points.iter().skip(1) {
        if at <= point.tick {
            let span = point.tick.saturating_sub(previous.tick);
            if span == 0 {
                return point.gain;
            }
            #[allow(clippy::cast_precision_loss)]
            let progress = (at - previous.tick) as f32 / span as f32;
            return previous.gain + (point.gain - previous.gain) * progress;
        }
        previous = *point;
    }
    previous.gain
}

/// ⛔ **Measures the file's mean and stores it**, or puts it back to zero.
///
/// ⛔ **The measurement happens HERE, once, when the producer presses the
/// button** — never on the audio thread, and never again at playback. What is
/// stored is the number, so the same clip subtracts the same constant on every
/// machine that opens the project, whether or not the samples are still on that
/// disk. See `Clip::dc_offset`.
///
/// # Errors
/// Names what was not there — a clip with no samples on this machine included,
/// because a removal that silently did nothing would be worse than a refusal.
fn dc_gesture(project: &Project, clip: &str, on: bool) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = parse_clip(clip)?;

    let offset = if on {
        let found = project
            .clip(id)
            .ok_or_else(|| "there is no such clip".to_owned())?;
        let source_id = found
            .content
            .audio_source()
            .ok_or_else(|| "that clip holds notes, not audio".to_owned())?;
        let path = project
            .audio_source(source_id)
            .and_then(|source| source.path.clone())
            .ok_or_else(|| "the samples this clip plays are not on this machine".to_owned())?;
        measure_dc(&path)
            .ok_or_else(|| "the samples this clip plays could not be read".to_owned())?
    } else {
        0.0
    };

    ops::edit_audio_clip(project, id, ops::AudioClipEdit::DcOffset(offset))
        .ok_or_else(|| "that clip holds notes, not audio".to_owned())
}

/// ⛔ **One window of a waveform, read from the FILE** — TASK-055A.
///
/// ⛔ **What the peak cache cannot answer.** The cache holds one bucket per
/// `frames_per_peak` frames, which is the arrangement's zoom. *"The clip's own
/// waveform at its own zoom — down to the sample"* means a window narrower than
/// one of those buckets draws as a flat line unless something reads the samples,
/// and this is that something.
///
/// ⚠ Bucketed here rather than sent whole: a second of stereo audio is
/// 384 000 numbers and a canvas has hundreds of columns. What crosses the seam
/// is what is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct WaveWindow {
    /// The first frame this window covers.
    #[ts(type = "number")]
    pub from_frame: u64,
    /// How many frames it covers.
    #[ts(type = "number")]
    pub frames: u64,
    /// The lowest sample in each bucket, -1.0 to 1.0.
    pub low: Vec<f32>,
    /// The highest sample in each bucket.
    pub high: Vec<f32>,
}

/// The most buckets one window may be asked for.
///
/// ⚠ A canvas column is one bucket, and no window in this product is wider
/// than a screen. The bound is what stops a malformed request asking for an
/// allocation the size of the file.
pub const MAX_BUCKETS: usize = 4_096;

/// The most frames one window may cover.
///
/// ⛔ **This read blocks the caller**, so it is bounded by what a producer can
/// wait for rather than by what a file can hold. ⚠ Sixty seconds at 48 kHz —
/// past that the peak cache is the right answer, because past that a bucket is
/// wider than a peak.
pub const MAX_WINDOW_FRAMES: u64 = 2_880_000;

/// ⛔ **How far into a source the transient scan will read.**
///
/// ⚠ A bound because a source can be two hours long and this runs while a
/// producer waits. Ten minutes at 48 kHz is far longer than any take somebody
/// asks for markers on, and it is what stops a pathological file from freezing
/// the panel. ⚠ The scan is `#[tauri::command(async)]` at the seam for the same
/// reason `audio_editor_window` is: it reads a file.
pub const MAX_SCAN_FRAMES: u64 = 28_800_000;

/// ⛔ **Where the hits are in a clip** — transient markers, carried from
/// TASK-055A.
///
/// ⛔ **The detector is `wavelyne_explorer::onsets` and there is one of it.**
/// TASK-055A pointed its transients at TASK-094's onset code and carried them
/// rather than writing a second detector; this is that one, called from here.
///
/// ⚠ **Answered in frames from the START OF THE CLIP**, not of the source, so
/// the panel draws them against the same axis as its waveform and a trim from
/// the left moves them with everything else.
///
/// # Errors
/// Names what was not there, in the producer's words.
pub fn transients(project: &Project, clip: &str) -> Result<Vec<u64>, EditError> {
    transients_in(&transient_scan(project, clip)?)
}

/// ⛔ Gemini's review, B-9: **what a clip's transient scan needs from the project** (its file,
/// where the clip starts in it, how much of it plays), read under the session's lock; the file is
/// scanned after the lock is given back ([`transients_in`]).
#[derive(Clone, Debug)]
pub struct TransientScan {
    path: String,
    source_start_frame: u64,
    clip_frames: u64,
}

/// The project's half of [`transients`].
///
/// # Errors
/// Names a clip that is not there or holds no audio.
pub fn transient_scan(project: &Project, clip: &str) -> Result<TransientScan, EditError> {
    let id = parse_clip(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    let ClipContent::Audio { source_id, .. } = found.content else {
        return Err("that clip holds notes, not audio".to_owned());
    };
    let source = project
        .audio_source(source_id)
        .ok_or_else(|| "that recording is not where it was".to_owned())?;
    let path = source
        .path
        .clone()
        .ok_or_else(|| "that recording is not where it was".to_owned())?;
    // ⛔⛔ IA4 — **`source_start_of`, NOT the bare field**, exactly as
    // `audio_view` draws the waveform. A split, a cut or a trim from the left
    // moves `content_offset_ticks` and leaves `source_start_frame` alone, so
    // the bare field scanned the head of the take for the clip that is its
    // TAIL — markers over hits the producer cut away. See `clipwindow`.
    let source_start_frame = crate::clipwindow::source_start_of(project, found, source.sample_rate);
    // ⛔⛔ Review of 2026-09-25 (item 7) — **TO THE END OF THE CLIP, NOT OF THE
    // FILE.** `frames − source_start_frame` is everything after the clip's
    // start, so the HEAD of a split answered with the tail's hits too — markers
    // past its own end — and a short clip over a long take read up to
    // `MAX_SCAN_FRAMES` it does not play. ⚠ The clip's length in SOURCE frames:
    // its span on the timeline at the file's rate, times the rate it plays the
    // file at (`repitch_rate`), which is how `source_start_of` measures a trim.
    let clip_frames = {
        let span = crate::clipwindow::frames_between(
            project,
            found.start_tick,
            found.start_tick.saturating_add(found.length_ticks),
            source.sample_rate,
        );
        let ratio = crate::clipwindow::repitch_rate(project, found, source.sample_rate);
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let played = (span as f64 * ratio).ceil() as u64;
        played
    };
    Ok(TransientScan {
        path,
        source_start_frame,
        clip_frames,
    })
}

/// The file's half of [`transients`]: no project, no lock.
///
/// # Errors
/// Names a file that could not be read.
pub fn transients_in(scan: &TransientScan) -> Result<Vec<u64>, EditError> {
    let TransientScan {
        path,
        source_start_frame,
        clip_frames,
    } = scan.clone();
    let mut open = Source::open(PathBuf::from(&path))
        .map_err(|_| "that recording could not be read".to_owned())?;
    let channels = open.channels() as usize;
    if channels == 0 {
        return Err("that recording has no channels".to_owned());
    }
    let available = open
        .frames()
        .saturating_sub(source_start_frame)
        .min(clip_frames);
    let frames = available.min(MAX_SCAN_FRAMES);
    let Ok(wanted) = usize::try_from(frames) else {
        return Err("that recording is longer than this machine can hold".to_owned());
    };
    if wanted < onsets::HOP {
        return Ok(Vec::new());
    }

    // ⚠ **One hop at a time, into a buffer sized once.** The scan walks a whole
    // take; a read per hop into a fresh `Vec` would be a heap allocation every
    // five milliseconds of audio.
    let mut hop = vec![0.0_f32; onsets::HOP * channels];
    let mut energy = Vec::with_capacity(wanted / onsets::HOP + 1);
    let mut at = 0_u64;
    while at + onsets::HOP as u64 <= frames {
        let read = open
            .read_at(source_start_frame.saturating_add(at), &mut hop)
            .map_err(|_| "that recording could not be read".to_owned())?;
        if read == 0 {
            break;
        }
        energy.push(onsets::energy_of(&hop[..read * channels], channels));
        at += onsets::HOP as u64;
    }

    // ⚠ `0` rather than `source_start_frame`: the answer is in frames from the
    // start of the CLIP — see the note on this function.
    Ok(onsets::onsets_at(&energy, 0))
}

/// ⛔ **A Pattern Rack row's part, as the editor opens and sounds it** —
/// TASK-387B: its notes, and the track it plays on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EditorPart {
    /// The part — a `MidiSourceId`.
    pub source: String,
    /// The row's track.
    pub track: String,
}

/// ⛔ **What one window tells the others to open** — TASK-063A, FR-008.
///
/// ⚠ **The clip, not its id.** The routing rule needs its kind and whether
/// its track is a drum kit to decide which editor opens, and a window that had
/// only an id would have to ask — a second round trip, and a second chance for
/// two windows to route the same clip differently. See
/// `src/components/editors/routing.ts`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct OpenedClip {
    /// Its identity — ⚠ a PART's source id when `content` is `part`.
    pub id: String,
    /// `audio` or `midi` — ⛔ or `part`, a Pattern Rack row's notes with no
    /// clip (TASK-387B), which `routing.ts` opens on [`Self::track`].
    pub content: String,
    /// Whether the track it sits on is a drum kit.
    pub drum_kit: bool,
    /// ⛔ **The track a part plays on** — TASK-387B; `None` for a clip, whose
    /// track is its own. ⚠ `serde(default)`: an older window's message has none.
    #[serde(default)]
    #[ts(optional)]
    pub track: Option<String>,
}

/// ⛔ **Where the producer's attention is** — TASK-063A, FR-008.
///
/// ⛔ **Neither half belongs in the `.wavelyne`.** A selection is not a property
/// of the song: saving it would make opening a project on another machine change
/// what that machine is looking at, and would put a cursor position in a document
/// two people are editing at once. So it lives for the length of the session,
/// and every window reads the same copy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Attention {
    /// Which track, as an id. ⚠ `None` is nothing selected.
    pub selected: Option<String>,
    /// Which clip the editor has open. ⚠ `None` is nothing open.
    pub clip: Option<OpenedClip>,
    /// ⛔ **A lesson's ask for the Lyric Lane** — 425.2 (F2R6). See [`LyricLaneAsk`].
    /// ⚠ `serde(default)`: an attention with none in it reads as none asked.
    #[serde(default)]
    pub lyric_lane: LyricLaneAsk,
    /// ⛔ **What the arrangement's tools paint**, picked in any window — TASK-901. See
    /// [`PaintPick`]. ⚠ `serde(default)`: an attention with none in it reads as none picked.
    #[serde(default)]
    pub paint: PaintPick,
}

impl Attention {
    /// ⛔ **Where the producer looks now** — the selection and the open clip, the lyric ask
    /// kept: a look moved is not an ask taken back.
    pub fn look(&mut self, selected: Option<String>, clip: Option<OpenedClip>) {
        self.selected = selected;
        self.clip = clip;
    }

    /// ⛔ **One more ask for the Lyric Lane** — with `flow`, its flow grid too. Answers the
    /// ask's number, so the window that asked knows its own when it comes back.
    pub fn ask_lyric_lane(&mut self, flow: bool) -> u32 {
        self.lyric_lane = LyricLaneAsk {
            asked: self.lyric_lane.asked.wrapping_add(1),
            flow,
        };
        self.lyric_lane.asked
    }

    /// ⛔ **One more pick to paint** — a picker entry's key, or `None` for nothing picked.
    /// Answers the pick's number, so the window that picked knows its own when it comes back.
    ///
    /// # Errors
    /// A key that is no picker entry's: a command can arrive from anywhere, and what is kept
    /// here is handed to every window.
    pub fn pick_to_paint(&mut self, key: Option<String>) -> Result<u32, String> {
        if let Some(key) = &key {
            if !PaintPick::is_a_key(key) {
                return Err("that is not something the picker lists".to_owned());
            }
        }
        self.paint = PaintPick {
            picked: self.paint.picked.wrapping_add(1),
            key,
        };
        Ok(self.paint.picked)
    }
}

/// ⛔⛔ **WHAT THE ARRANGEMENT'S TOOLS PAINT, KEPT FOR EVERY WINDOW** — TASK-901 (the owner,
/// 2026-11-16: *"ensure that when you add a pattern, that when you click it in the history,
/// that you can always click to draw it in the arrangement view when the drawing tool is
/// selected"*).
///
/// ▶ The pick was one window's store (`src/state/picker.ts`), so a pattern pressed in a
/// Pattern Rack popped out into a window of its own was never what the arrangement in the
/// main window drew. ⚠ Kept beside the attention and carried on its counter, as a lesson's
/// lyric ask is ([`LyricLaneAsk`]): every window that draws an arrangement reads the
/// attention when the counter moves, and takes a pick newer than the last it took. ⚠ Not in
/// the `.wavelyne`, as nothing of the attention is: what a hand is about to draw is not
/// the song.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PaintPick {
    /// How many picks there have been this session — each new number is a pick to take.
    pub picked: u32,
    /// The picker entry's key: its kind and its id (`rack:…`, `pattern:…`, `audio:…`), as
    /// `keyOf` in `src/state/picker.ts` writes it. ⚠ `None` is nothing picked.
    pub key: Option<String>,
}

impl PaintPick {
    /// ⚠ The longest key kept: a kind, a colon and an id, with room to spare.
    pub const MAX_KEY: usize = 128;

    /// ⛔ Whether `key` is the shape the picker writes: one of its three kinds, a colon, and
    /// an id of plain id characters.
    #[must_use]
    pub fn is_a_key(key: &str) -> bool {
        if key.len() > Self::MAX_KEY {
            return false;
        }
        let Some((kind, id)) = key.split_once(':') else {
            return false;
        };
        matches!(kind, "rack" | "pattern" | "audio")
            && !id.is_empty()
            && id
                .chars()
                .all(|each| each.is_ascii_alphanumeric() || each == '-' || each == '_')
    }
}

/// ⛔⛔ **A LESSON'S ASK FOR THE LYRIC LANE, KEPT FOR EVERY WINDOW** — 425.2 (F2R6).
///
/// ▶ A making step that writes words or raps a flow asks for the lane
/// (`src/state/lyricLane.ts`), and the ask was the asking window's store alone —
/// so with the arrangement popped out into a window of its own, the lane never
/// showed. ⚠ Kept beside the attention and carried on its counter: every window
/// drawing an arrangement reads the attention when the counter moves, and takes
/// an ask newer than the last it took. ⚠ Not in the `.wavelyne`, as nothing of
/// the attention is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LyricLaneAsk {
    /// How many asks there have been this session — each new number shows the lane.
    pub asked: u32,
    /// Whether the newest wanted the flow grid as well.
    pub flow: bool,
}

/// ⛔ **How many points a resolved lane carries across a clip.**
///
/// ⚠ A canvas column is a sample, and no automation lane in this product is
/// drawn wider than a screen. More than this is work for nothing; fewer and a
/// stamped shape draws as a polygon.
pub const RESOLVED_SAMPLES: usize = 256;

/// ⛔ **What a lane actually does across a clip**, points and stamps together.
///
/// ⚠ `automation::value_at_with` is the one function that resolves the two —
/// the engine calls it to build the curve it plays, and this calls it to build
/// the curve the panel draws. Two answers to *"what is this fader doing"* is
/// exactly what Build Philosophy §5 forbids.
fn resolve_lane(
    project: &Project,
    lane: &AutomationLane,
    start_tick: u64,
    length_ticks: u64,
) -> Vec<f32> {
    let span = length_ticks.max(1);
    (0..RESOLVED_SAMPLES)
        .map(|step| {
            let at = start_tick + span * step as u64 / RESOLVED_SAMPLES as u64;
            wavelyne_project::automation::value_at_with(lane, project.katas(), at).unwrap_or(1.0)
        })
        .collect()
}

/// ⛔ **Reads one window of a file and buckets it for drawing.**
///
/// ⚠ [`wave_window_plan`] and [`wave_window_read`] in one, for a caller that holds no lock.
///
/// # Errors
/// Names what was not there, or what was asked for that cannot be drawn.
pub fn wave_window(
    project: &Project,
    source: &str,
    from_frame: u64,
    frames: u64,
    buckets: usize,
) -> Result<WaveWindow, EditError> {
    wave_window_read(&wave_window_plan(
        project, source, from_frame, frames, buckets,
    )?)
}

/// ⛔ Gemini's review, B-9: **what a window needs from the project**, read under the session's
/// lock; the file is opened and read after the lock is given back ([`wave_window_read`]). Reading
/// it under the lock held the playback worker and every other command for as long as the disk
/// took.
#[derive(Clone, Debug)]
pub struct WindowPlan {
    path: String,
    from_frame: u64,
    frames: u64,
    buckets: usize,
}

/// The project's half of [`wave_window`].
///
/// # Errors
/// Names what was not there, or what was asked for that cannot be drawn.
pub fn wave_window_plan(
    project: &Project,
    source: &str,
    from_frame: u64,
    frames: u64,
    buckets: usize,
) -> Result<WindowPlan, EditError> {
    if buckets == 0 || buckets > MAX_BUCKETS {
        return Err(format!("a window is drawn in 1 to {MAX_BUCKETS} columns"));
    }
    if frames == 0 || frames > MAX_WINDOW_FRAMES {
        return Err(format!(
            "a window covers 1 to {MAX_WINDOW_FRAMES} frames; past that the peak cache is the answer"
        ));
    }

    let id = wavelyne_project::AudioSourceId::parse(source)
        .ok_or_else(|| "that is not a source id".to_owned())?;
    let path = project
        .audio_source(id)
        .and_then(|found| found.path.clone())
        .ok_or_else(|| "that recording is not where it was".to_owned())?;
    Ok(WindowPlan {
        path,
        from_frame,
        frames,
        buckets,
    })
}

/// The file's half of [`wave_window`]: no project, no lock.
///
/// # Errors
/// Names a file that could not be read.
pub fn wave_window_read(plan: &WindowPlan) -> Result<WaveWindow, EditError> {
    let WindowPlan {
        path,
        from_frame,
        frames,
        buckets,
    } = plan.clone();
    let mut open = Source::open(PathBuf::from(&path))
        .map_err(|_| "that recording could not be read".to_owned())?;
    let channels = open.channels() as usize;
    if channels == 0 {
        return Err("that recording has no channels".to_owned());
    }
    let frames = frames.min(open.frames().saturating_sub(from_frame));
    let Ok(wanted) = usize::try_from(frames) else {
        return Err("that window is longer than this machine can hold".to_owned());
    };
    if wanted == 0 {
        // ⚠ Past the end is not an error — it is a window a producer scrolled
        // to, and it draws as silence.
        return Ok(WaveWindow {
            from_frame,
            frames: 0,
            low: vec![0.0; buckets],
            high: vec![0.0; buckets],
        });
    }

    let mut samples = vec![0.0_f32; wanted * channels];
    let read = open
        .read_at(from_frame, &mut samples)
        .map_err(|_| "that recording could not be read".to_owned())?;
    let taken = read.min(wanted);

    let mut low = vec![0.0_f32; buckets];
    let mut high = vec![0.0_f32; buckets];
    for bucket in 0..buckets {
        let first = taken * bucket / buckets;
        // ⚠ At least one frame per bucket, or a window narrower than the
        // canvas leaves empty columns between the ones it filled.
        let last = (taken * (bucket + 1) / buckets).max(first + 1).min(taken);
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        for frame in first..last {
            for channel in 0..channels {
                let value = samples[frame * channels + channel];
                least = least.min(value);
                most = most.max(value);
            }
        }
        if least <= most {
            low[bucket] = least;
            high[bucket] = most;
        }
    }

    Ok(WaveWindow {
        from_frame,
        frames,
        low,
        high,
    })
}

/// How many frames [`measure_dc`] reads before it answers.
///
/// ⛔ **A bound, because this runs on the press of a button.** A producer
/// waiting on a twenty-minute stem for a number that has converged after a
/// second is a frozen window. ⚠ Ten seconds at 48 kHz — long enough that a
/// bass note cannot masquerade as an offset, short enough to be instant.
const DC_FRAMES: u64 = 480_000;

/// The mean sample value of a file, over its first [`DC_FRAMES`] frames.
///
/// ⚠ Averaged across channels as well as time, because the offset is
/// subtracted from the downmix the renderer builds — see `Piece::dc_offset`.
fn measure_dc(path: &str) -> Option<f32> {
    let mut source = Source::open(PathBuf::from(path)).ok()?;
    let channels = source.channels() as usize;
    if channels == 0 {
        return None;
    }
    let wanted = usize::try_from(DC_FRAMES.min(source.frames())).ok()?;
    if wanted == 0 {
        return None;
    }

    let mut samples = vec![0.0_f32; wanted.checked_mul(channels)?];
    let read = source.read_at(0, &mut samples).ok()?;
    if read == 0 {
        return None;
    }
    let taken = read.checked_mul(channels)?.min(samples.len());
    // ⚠ Summed as `f64`. Half a million `f32` additions lose the last bits of
    // the very number this is measuring.
    let total: f64 = samples[..taken].iter().map(|value| f64::from(*value)).sum();
    #[allow(clippy::cast_possible_truncation)]
    let mean = (total / taken as f64) as f32;
    mean.is_finite().then_some(mean)
}

/// ⛔ **Where the open notes are** — B5-1's frame, for a clip and for a
/// TASK-387B part alike.
struct Here {
    /// The open clip, or `None` for a part.
    clip: Option<ClipId>,
    /// The open notes.
    source: MidiSourceId,
    /// ⚠ Where their tick zero sits on the timeline — zero for a part.
    /// **Saturating**, like everything else on this path: a note's `start_tick`
    /// has no timeline ceiling in the model, so a raw `-` panics in a test
    /// build and wraps in a shipped one.
    at: i64,
}

impl Here {
    /// Whether `row` plays what is open: its part, or (for a row from before
    /// parts) the open clip.
    fn is(&self, row: &wavelyne_project::pattern::PatternRow) -> bool {
        match row.part {
            Some(part) => part == self.source,
            None => self.clip.is_some() && row.clip == self.clip,
        }
    }
}

/// ⛔ **One source drawn behind**: its notes, transposed by its placement, with
/// its tick zero at `at` on the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Behind {
    source: MidiSourceId,
    transpose: i32,
    at: i64,
}

/// A MIDI clip, as something drawn behind — `None` for audio or a clip gone.
fn behind_clip(project: &Project, id: ClipId) -> Option<Behind> {
    let other = project.clip(id)?;
    // ⚠ An audio clip has no notes to ghost. Not a refusal — a producer may well
    // have picked one, and the answer is that it draws nothing.
    let ClipContent::Midi {
        source_id,
        transpose_semis,
    } = other.content
    else {
        return None;
    };
    Some(Behind {
        source: source_id,
        transpose: i32::from(transpose_semis),
        at: tick_zero_of(other),
    })
}

/// ⛔⛔ **WHAT IS DRAWN BEHIND THE OPEN CLIP** — B5-1.
///
/// # ⛔ ONE ALIGNMENT RULE, AND IT IS THE TIMELINE
///
/// ⚠ **Not "source tick zero to source tick zero".** Two rows of one rack
/// usually start together, so that shortcut would look right for the case this
/// feature is most for — and then be silently wrong for every clip a producer
/// dragged. ▶ A ghost's note sits where it sits in TIME, converted into the open
/// clip's own source frame, so what is drawn behind a phrase is what actually
/// sounds under it.
///
/// ⛔ **Transposed by the ghost's own placement, and DROPPED off the keyboard
/// rather than clamped** — the same two rules `playback::` follows, because a
/// ghost is a picture of what a producer will hear. ⚠ A clamp would draw a wall
/// of notes on pitch 127 that nothing plays.
///
/// ⚠ **A row's PART has no place on the timeline** (TASK-387B), so a part —
/// open, or behind — is aligned at its tick zero with the open notes' tick zero:
/// the rows of a pattern start together, which is the one alignment a pattern
/// that is not placed has.
fn ghost_notes(project: &Project, here: &Here, ghost_of: &GhostSource) -> Vec<EditorGhost> {
    let wanted: Vec<Behind> = match ghost_of {
        GhostSource::None => return Vec::new(),
        GhostSource::Clip { clip } => match ClipId::parse(clip) {
            // ⚠ A clip that has gone is nothing behind the notes, never a
            // refusal: the roll must still open.
            Some(id) if Some(id) != here.clip => behind_clip(project, id).into_iter().collect(),
            _ => return Vec::new(),
        },
        // ⛔ **Every OTHER row of every pattern the open notes are a row of.**
        // ⚠ One part may be a row of several patterns — that is what made the
        // rack worth building — so the rows are de-duplicated rather than drawn
        // twice at the same opacity, which would make a shared row look louder.
        GhostSource::Rack => {
            let mut seen: Vec<Behind> = Vec::new();
            for pattern in project.patterns() {
                if !pattern.rows.iter().any(|row| here.is(row)) {
                    continue;
                }
                for row in pattern.rows.iter().filter(|row| !here.is(row)) {
                    let found = match row.plays(project) {
                        RowPlays::Part(part) => Some(Behind {
                            source: part,
                            transpose: 0,
                            at: here.at,
                        }),
                        RowPlays::Clip(clip) => behind_clip(project, clip),
                        RowPlays::Nothing => None,
                    };
                    if let Some(found) = found.filter(|found| !seen.contains(found)) {
                        seen.push(found);
                    }
                }
            }
            seen
        }
    };

    // ⚠ How many sources are sharing the budget — see the loop below.
    let wanted_len = wanted.len();
    let mut ghosts = Vec::new();
    for Behind {
        source: source_id,
        transpose: transpose_semis,
        at: there,
    } in wanted
    {
        let Some(pattern) = project.midi_source(source_id) else {
            continue;
        };
        let offset = there.saturating_sub(here.at);

        // ⛔⛔ **A SHARE OF THE BUDGET PER CLIP, NOT FIRST COME FIRST SERVED.**
        //
        // ▶ The cap used to `return` from the whole function the moment the
        // total was reached — so a rack whose FIRST row held a five-thousand
        // note hat pattern spent the entire budget on it, and rows two to eight
        // drew **nothing**. Those are the parts a producer opened the rack to
        // edit against, and there was no flag on the view to say they were
        // missing. ⚠ Every row now gets its own share.
        //
        // ⛔ **And in TIME order.** `values()` walks a `BTreeMap<NoteId, _>`,
        // which is UUID order — so the 4 000 that survived a cap were an
        // arbitrary scatter across the pattern rather than a run of it, and
        // adding one note could swap which ghosts were visible.
        let share = MAX_GHOST_NOTES / wanted_len.max(1);
        let mut taken = 0;
        for note in pattern.notes_in_time_order() {
            if taken >= share.max(1) {
                break;
            }
            // ⛔ Dropped off the keyboard, never wrapped — see the doc above.
            let Ok(pitch) = u8::try_from(i32::from(note.pitch).saturating_add(transpose_semis))
            else {
                continue;
            };
            if pitch > 127 {
                continue;
            }
            let start = i64::try_from(note.start_tick)
                .unwrap_or(i64::MAX)
                .saturating_add(offset);
            // ⚠ A ghost that has already finished before this clip's material
            // begins is not drawn. It is not "at tick zero"; it is not here.
            if start.saturating_add(i64::try_from(note.length_ticks).unwrap_or(0)) <= 0 {
                continue;
            }
            ghosts.push(EditorGhost {
                start_tick: start,
                length_ticks: note.length_ticks,
                pitch,
                velocity: note.velocity,
            });
            taken += 1;
        }
    }
    ghosts
}

/// ⛔ **Which clips the ghost picker offers** — B5-1.
///
/// ⚠ **Every MIDI clip in the project except this one**, by track and then in
/// tick order, capped. ▶ Offering only the rack's own rows would be the smaller
/// feature: a producer who has never built a pattern still has two clips
/// sounding together on two tracks, and that is the Ableton case.
///
/// ⚠ **A clip is offered whether or not anything of it lands under this one.**
/// *"Nothing sounds there"* is an answer a producer is allowed to discover by
/// asking, and pre-filtering the list would hide the clips they most want to
/// check for.
fn ghost_choices(project: &Project, open: Option<ClipId>) -> Vec<EditorGhostChoice> {
    let mut choices = Vec::new();
    // ⛔ **Track by track, through the index** — `Project::clips_on` is O(the
    // clips on that track) and answers in tick order. ⚠ A walk over every clip
    // in the project would be O(400 000) on FR-013's project, once per view,
    // and the view is re-read after every note a producer draws.
    for track in project.tracks() {
        for each in project.clips_on(track.id) {
            if choices.len() >= MAX_GHOST_CHOICES {
                return choices;
            }
            if Some(each.id) == open || !matches!(each.content, ClipContent::Midi { .. }) {
                continue;
            }
            choices.push(EditorGhostChoice {
                clip: each.id.to_string(),
                name: each.name.clone(),
                track_name: track.name.clone(),
            });
        }
    }
    choices
}

/// ⛔ **One note of a clip, as the roll is about to sound it** — B5-7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Auditioned {
    /// ⛔ **The pitch it SOUNDS at** — the clip's transposition is already in
    /// it, the same rule a ghost follows and the same one `playback` applies.
    pub pitch: u8,
    /// How hard to strike it. ⚠ The velocity the producer WROTE, never a roll of
    /// B5-3's deviation: an audition answers *"what did I put here"*, and a
    /// preview that came back different every press would be unusable for the
    /// one job it has.
    pub velocity: u8,
    /// ⛔ **How long the note lasts, in milliseconds.**
    ///
    /// ⚠ Measured through `timeline::seconds_at` at the clip's own position, so
    /// a tempo map is honoured. ⛔ Capped — see [`MAX_AUDITION_MS`].
    pub hold_ms: u32,
}

/// ⛔ **The longest an audition may sound.**
///
/// ⚠ **A safety net, not a musical decision.** The roll captures the pointer, so
/// the release normally arrives — but a window that loses focus mid-press, or an
/// OS that takes the pointer, can swallow it, and a whole note at 60 bpm in a
/// slow session is minutes of drone with no obvious way to stop it. ▶ Ten
/// seconds is longer than any note a producer auditions to hear its character
/// and far shorter than a stuck note is tolerable.
pub const MAX_AUDITION_MS: u32 = 10_000;

/// ⛔⛔ **WHAT THE ROLL SHOULD SOUND WHEN A NOTE IS PRESSED** — B5-7.
///
/// ▶ Owner, 2026-09-16: *"when you click a 'midi note' in the piano roll that it
/// plays that clip until you let up or until the end of the note"*.
///
/// ⚠ `None` for a clip that is not there, is not MIDI, has lost its pattern, or
/// does not hold that note — every one of which is a race with the producer's
/// own editing rather than something to refuse out loud.
#[must_use]
pub fn audition(project: &Project, clip: &str, note: &str) -> Option<Auditioned> {
    let clip_id = ClipId::parse(clip)?;
    let found = project.clip(clip_id)?;
    let ClipContent::Midi {
        source_id,
        transpose_semis,
    } = found.content
    else {
        return None;
    };
    let note = project
        .midi_source(source_id)?
        .notes
        .get(&NoteId::parse(note)?)?;

    // ⛔ Transposed by the placement and DROPPED off the keyboard, never
    // wrapped — the same two rules `playback` and `ghost_notes` follow.
    let pitch =
        u8::try_from(i32::from(note.pitch).saturating_add(i32::from(transpose_semis))).ok()?;
    if pitch > 127 {
        return None;
    }

    // ⚠ **Measured where the note actually SITS on the timeline**, because the
    // same number of ticks is a different number of seconds in different bars.
    let at = found
        .start_tick
        .saturating_add(note.start_tick.saturating_sub(found.content_offset_ticks));
    Some(struck(project, note, pitch, at))
}

/// ⛔⛔ **A PART'S NOTE, AS THE ROLL OR THE RACK SOUNDS IT** — TASK-387B: a
/// note of a Pattern Rack row's part, through the row's track.
///
/// ▶ Owner's call (2026-10-31): *a step switched on plays its sound*, as FL's
/// does — and the roll open on a part sounds a pressed note, as it does on a
/// clip. ⚠ **Through the track's Drum Map** (TASK-380B), because playback
/// sounds a kit's notes through it (`clipwindow::drum_map`): the rack writes
/// a row's RAW note, and the producer must hear the sound the row is named by.
/// ⚠ No placement, so no transposition; its length is measured from the song's
/// start, the only place a part has.
///
/// ⚠ `None` for a part, a track or a note that is not there — a race with the
/// producer's own editing, as for [`audition`].
#[must_use]
pub fn audition_part(
    project: &Project,
    source: &str,
    track: &str,
    note: &str,
) -> Option<Auditioned> {
    let held = project.track(wavelyne_project::TrackId::parse(track)?)?;
    let note = project
        .midi_source(MidiSourceId::parse(source)?)?
        .notes
        .get(&NoteId::parse(note)?)?;
    let pitch = crate::clipwindow::drum_map(held).map_or(note.pitch, |map| {
        crate::drummap::table(map)[usize::from(note.pitch.min(127))]
    });
    Some(struck(project, note, pitch.min(127), note.start_tick))
}

/// ⛔ **How a note is struck for an audition**: `pitch`, its velocity, and its
/// length in milliseconds at timeline tick `at` (capped — [`MAX_AUDITION_MS`]).
fn struck(project: &Project, note: &Note, pitch: u8, at: u64) -> Auditioned {
    let seconds =
        project.seconds_at(at.saturating_add(note.length_ticks.max(1))) - project.seconds_at(at);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let hold_ms = (seconds.max(0.0) * 1000.0).min(f64::from(MAX_AUDITION_MS)) as u32;

    Auditioned {
        pitch,
        velocity: note.velocity.clamp(1, 127),
        // ⚠ Never zero: a hold of nothing is a note-on and a note-off in the
        // same frame, which a producer hears as a click rather than as a note.
        hold_ms: hold_ms.max(1),
    }
}

/// ⛔⛔ **ONE PATTERN'S SHARE OF A TRANSFORM** — the body both transform arms
/// run.
///
/// ▶ **Lifted out for B5-8.** `Transform` runs it once and `TransformMany` runs
/// it per pattern, so a tool cannot behave one way on a single clip and another
/// across a selection. ⚠ A second copy would have been a third place in this
/// file that knows how a transform is committed.
///
/// ⚠ Answers `(gone, made)`: the note ids the transform did not account for, and
/// the notes it did. The caller turns those into edits — **one gesture per
/// press**, however many patterns it touched.
///
/// ⚠ `track` is [`track_of_source`]'s answer for `id`, asked by the caller so a
/// selection of many patterns can ask for all of them in one walk.
///
/// # Errors
/// Names the pattern, the note or the argument that was not usable.
fn transformed(
    project: &Project,
    author: AuthorId,
    id: MidiSourceId,
    track: Option<wavelyne_project::TrackId>,
    notes: &[String],
    transform: &NoteTransform,
) -> Result<(Vec<NoteId>, Vec<Note>), EditError> {
    let pattern = project
        .midi_source(id)
        .ok_or_else(|| "there is no such pattern".to_owned())?;

    // ⚠ An EMPTY selection means the whole pattern. A producer who presses
    // Quantize with nothing selected means "this phrase", and a refusal there is
    // a refusal for the commonest case.
    let mut wanted: Vec<Note> = if notes.is_empty() {
        pattern.notes.values().cloned().collect()
    } else {
        let ids = note_ids(notes)?;
        ids.iter()
            .map(|each| {
                pattern
                    .notes
                    .get(each)
                    .cloned()
                    .ok_or_else(|| "one of those notes is not there".to_owned())
            })
            .collect::<Result<Vec<Note>, EditError>>()?
    };
    if wanted.is_empty() {
        return Err("there are no notes to transform".to_owned());
    }
    // ⛔ Sorted, so a transform that reads its neighbours — legato, glue — sees
    // the phrase in the order it is played rather than in whatever order a map
    // iterated.
    wanted.sort_by_key(|note| (note.start_tick, note.pitch));

    let made = match transform {
        NoteTransform::Invert { axis } => {
            // ⚠ **Per PATTERN.** `wanted` is non-empty — checked above — so the
            // floor always exists.
            let about =
                axis.unwrap_or_else(|| wanted.iter().map(|note| note.pitch).min().unwrap_or(0));
            transform::invert(&wanted, about)
        }
        NoteTransform::Reverse => transform::reverse(&wanted),
        NoteTransform::Stretch { factor } => {
            if !factor.is_finite() || *factor <= 0.0 {
                return Err("a stretch needs a factor above zero".to_owned());
            }
            transform::stretch(&wanted, *factor)
        }
        NoteTransform::Legato => transform::legato(&wanted),
        NoteTransform::Quantize {
            grid,
            offset,
            strength,
            swing,
        } => {
            if !strength.is_finite() || !swing.is_finite() {
                return Err("a quantize needs real numbers".to_owned());
            }
            // ⛔⛔ C10 (488.2): ON THE LINES THE ROLL DRAWS — the song's bars, the step from
            // each bar's start, the pattern's 0 where the clip puts it. ⚠ A grid of 0 is no
            // longer a refusal: it is the bar snap, the bars alone.
            transform::quantize_on(
                &wanted,
                &drawn_grid(project, *grid, *offset),
                *strength,
                *swing,
            )
        }
        NoteTransform::Humanize {
            timing,
            velocity,
            seed,
        } => {
            // ⛔⛔ **THE SEED IS PERTURBED BY THE PATTERN, AND WITHOUT THAT
            // `TransformMany` HUMANISES NOTHING.**
            //
            // ▶ One press sends one seed, and `humanize` builds a fresh RNG from
            // it per call — so every selected pattern received the *same*
            // sequence of shifts in note order. ⚠ Humanising the kick, snare,
            // hat and bass of one bar together moved the first note of each by
            // the same number of ticks, the second by the same, and so on: the
            // parts stayed in perfect lockstep and the take sounded exactly as
            // quantized as before.
            //
            // ⚠ Still deterministic and still reproducible — the operation
            // carries the seed, and the pattern's id is already in the file.
            let mixed = u64::from(*seed) ^ pattern_seed(id);
            transform::humanize(&wanted, *timing, *velocity, mixed)
        }
        NoteTransform::ToScale => transform::transpose_to_scale(&wanted, &project.settings().scale),
        // ⛔⛔ **B5-4, B5-5 AND B5-6 — THE TOOLS THAT CHANGE THE NOTE SET.**
        // ▶ Everything above answers the same notes with different values; these
        // six may answer MORE notes (flam, chop, chord), FEWER (glue) or the
        // same ones at different positions (arpeggiate, strum). ⚠ That is why
        // the caller commits with `replace_notes` rather than `write_notes`.
        NoteTransform::Arpeggiate { step } => transform::arpeggiate(&wanted, *step),
        NoteTransform::Strum { spread } => transform::strum(&wanted, *spread),
        NoteTransform::Flam { before } => transform::flam(&wanted, *before, author),
        NoteTransform::Chop { piece } => transform::chop(&wanted, *piece, author),
        NoteTransform::Chord { intervals } => {
            if intervals.is_empty() {
                return Err("a chord needs at least one interval".to_owned());
            }
            transform::chord(&wanted, intervals, author)
        }
        NoteTransform::Glue { gap } => transform::glue(&wanted, *gap),
        // ⛔⛔ TASK-437R — the tools FL Studio's piano roll has and this one lacked.
        NoteTransform::Limit { low, high } => {
            if low > high || *high > 127 {
                return Err("a range needs its lowest pitch at or below its highest".to_owned());
            }
            limited(&wanted, *low, *high)
        }
        NoteTransform::ScaleLengths { percent } => {
            if !(1..=MAX_LENGTH_PERCENT).contains(percent) {
                return Err(format!(
                    "a length is scaled by 1 to {MAX_LENGTH_PERCENT} percent"
                ));
            }
            scaled_lengths(&wanted, *percent)
        }
        NoteTransform::FixLengths { ticks } => {
            if *ticks == 0 {
                return Err("a note needs a length".to_owned());
            }
            wanted
                .iter()
                .map(|note| Note {
                    length_ticks: *ticks,
                    ..note.clone()
                })
                .collect()
        }
        NoteTransform::QuantizeEnds { grid, offset } => {
            quantized_ends(&wanted, &drawn_grid(project, *grid, *offset))
        }
        NoteTransform::ScaleVelocities { percent, offset } => {
            if *percent > MAX_LEVEL_PERCENT || !(-127..=127).contains(offset) {
                return Err(format!(
                    "a velocity is scaled by 0 to {MAX_LEVEL_PERCENT} percent and moved by up to 127"
                ));
            }
            scaled_velocities(&wanted, *percent, *offset)
        }
    };

    // ⛔⛔ **B5-9 REACHES EVERY TRANSFORM, NOT JUST THE DRAWING.**
    //
    // ▶ A lock that caught a drawn note and let *invert* or *chord* write out of
    // key would be a lock with a hole in it — and the hole would be in the tools
    // a producer uses to write the parts they most want in key. ⚠ With the lock
    // off this is the identity, so nothing changes for anybody who has not asked
    // for it.
    // ⛔⛔ **ONLY THE PITCHES THE TRANSFORM ITSELF MOVED.**
    //
    // ▶ The first draft snapped every note the transform answered — and an empty
    // selection means the WHOLE pattern, so pressing *Quantize* on a dropped
    // `.mid` rewrote every accidental in it. `Project::in_key`'s own table says
    // an imported file is deliberately left alone; a timing transform undid that
    // exemption, in a gesture whose control says "quantize" and whose readout
    // says nothing about pitch.
    //
    // ⚠ A note whose pitch the tool did not touch is left exactly as it was,
    // whatever the lock says — the lock is about what a producer WRITES, not a
    // licence to rewrite what is already there.
    let before: std::collections::BTreeMap<NoteId, u8> =
        wanted.iter().map(|note| (note.id, note.pitch)).collect();
    let made: Vec<Note> = made
        .into_iter()
        .map(|note| match track {
            // ⚠ A note the transform MADE has no entry, so it is new — and a new
            // note is exactly what the lock is for.
            Some(on) if before.get(&note.id) != Some(&note.pitch) => Note {
                pitch: project.in_key(on, note.pitch),
                ..note
            },
            _ => note,
        })
        .collect();

    // ⛔⛔ **WHAT THE TRANSFORM DID NOT ANSWER FOR IS REMOVED.**
    //
    // ▶ This is how *glue* deletes the notes it swallowed without a second
    // gesture. ⚠ **Only notes that were IN the selection** can go: `wanted` is
    // what was handed to the transform, so a tool can never remove a note the
    // producer did not have selected — which would be a deletion nobody asked
    // for, in a pattern that may be playing in thirty other places.
    let kept: std::collections::BTreeSet<NoteId> = made.iter().map(|note| note.id).collect();
    let gone: Vec<NoteId> = wanted
        .iter()
        .map(|note| note.id)
        .filter(|id| !kept.contains(id))
        .collect();

    Ok((gone, made))
}

/// ⛔ The most a length is scaled by — ten times — TASK-437R.
pub const MAX_LENGTH_PERCENT: u16 = 1000;

/// ⛔ The most a velocity is scaled by — four times — TASK-437R.
pub const MAX_LEVEL_PERCENT: u16 = 400;

/// ⛔ **Every note into `low..=high` by whole octaves** — TASK-437R's *Limit*.
fn limited(notes: &[Note], low: u8, high: u8) -> Vec<Note> {
    notes
        .iter()
        .map(|note| Note {
            pitch: into_range(note.pitch, low, high),
            ..note.clone()
        })
        .collect()
}

/// ⛔ **The octave of `pitch` nearest the range** — inside it whenever one fits, and
/// of those the one nearest where the note was (a note already inside stays put).
///
/// ⚠ A pitch class, kept: clamping to the range's edge would land a C♯ on a D, a
/// note nobody wrote. With a range under an octave some pitches have no octave
/// inside it, and the nearest is the honest answer. ⚠ A tie goes to the lower.
fn into_range(pitch: u8, low: u8, high: u8) -> u8 {
    let class = pitch % 12;
    let distance = |candidate: u8| -> (u8, u8) {
        // ⚠ At most one of the two is non-zero: below the range, or above it.
        let outside = low
            .saturating_sub(candidate)
            .saturating_add(candidate.saturating_sub(high));
        (outside, candidate.abs_diff(pitch))
    };
    let mut best = pitch;
    let mut best_distance = (u8::MAX, u8::MAX);
    let mut candidate = class;
    loop {
        let away = distance(candidate);
        if away < best_distance {
            best = candidate;
            best_distance = away;
        }
        match candidate.checked_add(12) {
            Some(next) if next <= 127 => candidate = next,
            _ => break,
        }
    }
    best
}

/// ⛔ **Every length as a share of itself** — TASK-437R's articulation.
fn scaled_lengths(notes: &[Note], percent: u16) -> Vec<Note> {
    let percent = u64::from(percent);
    notes
        .iter()
        .map(|note| Note {
            // ⚠ Rounded to the nearer tick, and never zero: the model refuses a
            // zero-length note.
            length_ticks: (note.length_ticks.saturating_mul(percent).saturating_add(50) / 100)
                .max(1),
            ..note.clone()
        })
        .collect()
}

/// ⛔⛔ C10 (488.2): **the grid the roll draws over a pattern** whose tick 0 sits at song tick
/// `offset` — the song's metre map, the snap's `step` counted from each bar's start (0: the
/// bars alone). The one grid both quantizes land on.
fn drawn_grid(project: &Project, step: u64, offset: i64) -> transform::Grid<'_> {
    transform::Grid::new(step, offset, project.ppq(), project.time_sig_map())
}

/// ⛔ **Where the pattern's tick 0 sits on the song in `clip`** — its start less its window's.
fn tick_zero_of(clip: &Clip) -> i64 {
    i64::try_from(clip.start_tick)
        .unwrap_or(i64::MAX)
        .saturating_sub(i64::try_from(clip.content_offset_ticks).unwrap_or(0))
}

/// ⛔ **Every end on its nearest grid line**, never on or before the start — TASK-437R.
///
/// ⛔⛔ C10 (488.2): the lines [`transform::quantize_on`] lands a START on (each end asked of
/// it as a start would be, in one walk of the metres), so the two quantizes and the roll's
/// drawn grid agree. ▶ Counted as multiples of the step from the pattern's own 0, an end
/// landed off the lines in a clip placed off the step, under the bar snap or in an odd metre.
fn quantized_ends(notes: &[Note], grid: &transform::Grid<'_>) -> Vec<Note> {
    let ends: Vec<Note> = notes
        .iter()
        .map(|note| Note {
            start_tick: note.start_tick.saturating_add(note.length_ticks),
            ..note.clone()
        })
        .collect();
    let lines = transform::quantize_on(&ends, grid, 1.0, 0.0);
    // ⚠ A note shorter than half a step would round to nothing: it reaches the first line
    // past its start instead — all of those found together.
    let short: Vec<&Note> = notes
        .iter()
        .zip(&lines)
        .filter(|(note, end)| end.start_tick <= note.start_tick)
        .map(|(note, _)| note)
        .collect();
    let mut past = lines_past(grid, &short).into_iter();
    notes
        .iter()
        .zip(lines)
        .map(|(note, end)| {
            let line = if end.start_tick > note.start_tick {
                end.start_tick
            } else {
                past.next()
                    .unwrap_or_else(|| note.start_tick.saturating_add(1))
            };
            Note {
                length_ticks: line.saturating_sub(note.start_tick).max(1),
                ..note.clone()
            }
        })
        .collect()
}

/// ⚠ **The first line of `grid` past each note's start**, in order.
///
/// ⚠ `quantize_on` pulls a tick to its NEARER line, so the line a tick lands on never goes
/// back as the tick goes on, and every line lands on itself: the first tick whose line is past
/// the start lands on the first line past it. Found by doubling the reach from the start until
/// one does, then halving back. ⛔ Every note's search takes its step in the SAME
/// `quantize_on` call — one walk of the metres a step, a few dozen steps in all, however many
/// notes (a map may hold thousands of marks; a walk per note per step would be millions).
fn lines_past(grid: &transform::Grid<'_>, notes: &[&Note]) -> Vec<u64> {
    /// One note's search: `below` lands on or before its start; `above`, once found, past
    /// it, on `landed`.
    struct Search {
        start: u64,
        below: u64,
        reach: u64,
        above: Option<(u64, u64)>,
        done: bool,
    }
    let mut searches: Vec<Search> = notes
        .iter()
        .map(|note| Search {
            start: note.start_tick,
            below: note.start_tick,
            reach: 1,
            above: None,
            done: false,
        })
        .collect();
    // ⚠ At most 64 doublings and 64 halvings.
    for _ in 0..=2 * u64::BITS {
        let asked: Vec<(usize, u64)> = searches
            .iter()
            .enumerate()
            .filter(|(_, search)| !search.done)
            .map(|(at, search)| {
                let tick = match search.above {
                    None => search.start.saturating_add(search.reach),
                    Some((above, _)) => search.below + (above - search.below) / 2,
                };
                (at, tick)
            })
            .collect();
        if asked.is_empty() {
            break;
        }
        let probes: Vec<Note> = asked
            .iter()
            .filter_map(|&(at, tick)| {
                notes.get(at).map(|note| Note {
                    start_tick: tick,
                    ..(*note).clone()
                })
            })
            .collect();
        let lines = transform::quantize_on(&probes, grid, 1.0, 0.0);
        for (&(at, tick), line) in asked.iter().zip(&lines) {
            let Some(search) = searches.get_mut(at) else {
                continue;
            };
            if line.start_tick > search.start {
                search.above = Some((tick, line.start_tick));
            } else if search.above.is_none() && tick == u64::MAX {
                // ⚠ No line past it before the end of time.
                search.done = true;
            } else {
                search.below = tick;
                search.reach = search.reach.saturating_mul(2);
            }
            if let Some((above, _)) = search.above {
                search.done |= above - search.below <= 1;
            }
        }
    }
    searches
        .iter()
        .map(|search| {
            search
                .above
                .map_or_else(|| search.start.saturating_add(1), |(_, landed)| landed)
        })
        .collect()
}

/// ⛔ **Every velocity scaled, then moved, in 1–127** — TASK-437R's *scale levels*.
fn scaled_velocities(notes: &[Note], percent: u16, offset: i16) -> Vec<Note> {
    let percent = i32::from(percent);
    let offset = i32::from(offset);
    notes
        .iter()
        .map(|note| {
            let scaled = (i32::from(note.velocity) * percent + 50) / 100 + offset;
            Note {
                // ⚠ The clamp keeps it in a byte, so the conversion cannot fail.
                velocity: u8::try_from(scaled.clamp(1, 127)).unwrap_or(127),
                ..note.clone()
            }
        })
        .collect()
}

/// ⛔ **What one clip's contents look like.**
///
/// # Errors
/// Names what was not there, in the producer's words — a clip this project does
/// not have, or one that holds audio rather than notes.
pub fn view(
    project: &Project,
    clip: &str,
    ghost_of: &GhostSource,
) -> Result<EditorView, EditError> {
    let id = parse_clip(clip)?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;

    let ClipContent::Midi {
        source_id,
        transpose_semis: _,
    } = found.content
    else {
        // ⚠ Not a failure of the producer's: an audio clip has an editor too,
        // it is just a different one — TASK-055A. The sentence says which.
        return Err("that clip holds audio, not notes".to_owned());
    };

    let pattern = project
        .midi_source(source_id)
        .ok_or_else(|| "the pattern this clip plays is missing".to_owned())?;

    // ⚠ **The kit belongs to the TRACK**, so the view reads it there — see
    // `Track::drum_kit`. A clip on a track that has gone is a project that is
    // already inconsistent, and the refusal says so rather than drawing a kit
    // with no lanes.
    let track = project
        .track(found.track_id)
        .ok_or_else(|| "the track this clip sits on is missing".to_owned())?;

    Ok(view_of(
        project,
        &Opened {
            clip: Some(found),
            source_id,
            pattern,
            track,
        },
        ghost_of,
    ))
}

/// ⛔⛔ **A PATTERN RACK ROW'S PART, OPEN IN THE EDITOR** — TASK-387B.
///
/// ▶ Owner, 2026-10-31: *"how can i edit them because when i go to edit a
/// Guitar … the button does nothing"*. A row's part exists before anything is
/// placed, so there is no clip to open — the roll opens the NOTES, on the row's
/// track (whose kit, lanes and instrument decide the grid and the sound).
///
/// ⚠ **The whole part is the window**, at tick zero, not repeating: it has no
/// placement. ⚠ No automation: a track's automation is on the timeline, and a
/// part is not on it yet — drawing the lane here would put points at the
/// song's start. Everything else is the clip view's, from one body.
///
/// # Errors
/// Names what was not there, in the producer's words.
pub fn part_view(
    project: &Project,
    source: &str,
    track: &str,
    ghost_of: &GhostSource,
) -> Result<EditorView, EditError> {
    let source_id = pattern_id(source)?;
    let pattern = project
        .midi_source(source_id)
        .ok_or_else(|| "there is no such part".to_owned())?;
    let held = project
        .track(track_id(project, track)?)
        .ok_or_else(|| "there is no such track".to_owned())?;
    if held.kind != wavelyne_project::track::TrackKind::Midi {
        return Err("a part plays on a MIDI track".to_owned());
    }
    Ok(view_of(
        project,
        &Opened {
            clip: None,
            source_id,
            pattern,
            track: held,
        },
        ghost_of,
    ))
}

/// ⛔ **What the editor has open** — a placed clip, or a row's part with none.
struct Opened<'a> {
    /// The clip, or `None` for a part.
    clip: Option<&'a Clip>,
    /// The notes.
    source_id: MidiSourceId,
    /// …and what they are.
    pattern: &'a wavelyne_project::source::MidiSource,
    /// The track they play on.
    track: &'a wavelyne_project::track::Track,
}

/// ⛔ **The view's one body**, for a clip and for a part alike.
fn view_of(project: &Project, opened: &Opened<'_>, ghost_of: &GhostSource) -> EditorView {
    let Opened {
        clip,
        source_id,
        pattern,
        track,
    } = *opened;
    let ordered = pattern.notes_in_time_order();
    let truncated = ordered.len() > MAX_NOTES;
    // ⛔ B5-2 and B5-3 as declared — see `From<&Note> for EditorNote`.
    let notes = ordered
        .iter()
        .take(MAX_NOTES)
        .map(|note| EditorNote::from(*note))
        .collect();
    // ⚠ A part's window is all of it, from tick zero, at no place on the timeline.
    let (window_start, window_length, clip_start, looping) =
        clip.map_or((0, pattern.length_ticks, 0, false), |found| {
            (
                found.content_offset_ticks,
                found.length_ticks,
                found.start_tick,
                found.loop_enabled,
            )
        });
    // ⚠ Where source tick zero sits on the timeline, for the ghosts — a part
    // has no place, so its tick zero is the ghosts' too.
    let here = Here {
        clip: clip.map(|found| found.id),
        source: source_id,
        at: clip.map_or(0, tick_zero_of),
    };
    // ⛔ A part has no automation to draw — see `part_view`.
    let automation = if clip.is_some() {
        track.automation.clone()
    } else {
        Vec::new()
    };

    EditorView {
        clip: clip.map(|found| found.id.to_string()),
        source_id: source_id.to_string(),
        name: clip.map_or_else(|| pattern.name.clone(), |found| found.name.clone()),
        length_ticks: pattern.length_ticks,
        window_start_tick: window_start,
        window_length_ticks: window_length,
        // ⛔ CRA3 — the one number that turns a source tick into a timeline one.
        clip_start_tick: clip_start,
        looping,
        ppq: project.ppq(),
        scale: project.settings().scale,
        scale_lock: project.settings().scale_lock,
        notes,
        cc_lanes: pattern
            .cc_lanes
            .iter()
            .map(|lane| EditorCcLane {
                controller: lane.controller,
                points: lane
                    .points
                    .iter()
                    .map(|point| EditorCcPoint {
                        tick: point.tick,
                        value: point.value,
                    })
                    .collect(),
            })
            .collect(),
        truncated,
        // ⛔ **B5-1.** ⚠ Read from the SAME project this view came from, so a
        // ghost can never be of a clip that has just been deleted.
        ghosts: ghost_notes(project, &here, ghost_of),
        // ⛔⛔ **UNCONDITIONAL, AND A CHEAPER-LOOKING GATE WAS TRIED AND
        // REVERTED.**
        //
        // ▶ `/simplify` rightly pointed out that this walks the project's clips
        // on **every** `editor_view` — which is after every drawn note. The
        // obvious saving is to skip it while `ghost_of` is `None`. ⛔ That is
        // wrong, and the way it is wrong is the point: `None` is what the roll
        // OPENS on, so the picker would be empty exactly when a producer goes to
        // it, and there would be no way to ever choose a clip. A feature whose
        // control cannot be reached is the defect this codebase has found
        // eighteen times.
        //
        // ⚠ **The cost is bounded and stated**: one `Vec` per track and at most
        // `MAX_GHOST_CHOICES` strings, against an in-memory index. It is real on
        // a project far larger than any that exists, and paying it is the price
        // of a picker that works.
        ghost_choices: ghost_choices(project, here.clip),
        track: track.id.to_string(),
        drum_kit: track.drum_kit,
        drum_lanes: track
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
        // ⛔ TASK-380A: the pattern's swing, so the grid knows where its
        // off-beat steps sit.
        swing: pattern.swing,
        // ⛔ TASK-380A: the track's drum machine, which names the grid's rows
        // and takes its choke picker.
        drum_machine: crate::drumgrid::machine_of(project, track),
        // ⛔ TASK-380B: the map's rows for this pattern, and what each note
        // sounds as — the grid draws the rows that are heard.
        drum_map: crate::drummap::map_view(track, pattern),
        // ⛔ **Resolved through the engine's own function.** See
        // `EditorView::resolved`.
        resolved: automation
            .iter()
            .map(|lane| resolve_lane(project, lane, clip_start, window_length))
            .collect(),
        automation,
        automation_mode: track.automation_mode,
        katas: project
            .katas()
            .iter()
            .map(|kata| EditorKata {
                id: kata.id.to_string(),
                name: kata.name.clone(),
                length_beats: kata.length_beats,
                stamps: u32::try_from(project.stamps_of(kata.id)).unwrap_or(u32::MAX),
            })
            .collect(),
    }
}

/// ⛔ **Turns one editor edit into one gesture.**
///
/// # Errors
/// Names the thing that was not there, in the producer's words.
pub fn gesture(
    project: &Project,
    author: AuthorId,
    edit: &EditorEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    match edit {
        EditorEdit::AddNotes { source, notes } => {
            let id = pattern_id(source)?;
            // ⛔ **B5-9.** ⚠ The TRACK, because the lock exempts a drum kit —
            // see `Project::in_key`. A pattern can be played by clips on
            // several tracks; the one being edited is the one whose rule
            // applies, and `track_of_source` is where that is decided.
            let track = track_of_source(project, id);
            let made = notes
                .iter()
                .map(|fresh| {
                    // ⚠ Clamped here rather than refused: a roll that draws a
                    // note at pitch 200 has a bug, and a producer who dragged
                    // one off the top of the keyboard asked for the top.
                    ops::note(
                        author,
                        fresh.start_tick,
                        fresh.length_ticks.max(1),
                        // ⛔ **B5-9 — nothing may be written out of key.**
                        track.map_or(fresh.pitch.min(127), |on| {
                            project.in_key(on, fresh.pitch.min(127))
                        }),
                        fresh.velocity.clamp(1, 127),
                    )
                })
                .collect::<Vec<Note>>();
            Ok(ops::add_notes(id, made))
        }

        EditorEdit::Transform {
            source,
            notes,
            transform,
        } => {
            let id = pattern_id(source)?;
            let track = track_of_source(project, id);
            let (gone, made) = transformed(project, author, id, track, notes, transform)?;
            Ok(ops::replace_notes(id, &gone, made))
        }

        EditorEdit::TransformMany { clips, transform } => {
            if clips.is_empty() {
                return Err("no clips were chosen".to_owned());
            }
            if clips.len() > MAX_SOURCES_AT_ONCE {
                return Err(format!(
                    "that is {} clips at once, and {MAX_SOURCES_AT_ONCE} is the most",
                    clips.len(),
                ));
            }

            // ⛔⛔ **DE-DUPLICATED, AND THE REASON IS NOT THE OBVIOUS ONE.**
            //
            // ⚠ A pattern can be placed thirty times — that is what a
            // `MidiSource` is for — so a selection of four clips can name one
            // pattern four times.
            //
            // ▶ **It would NOT be transformed four times, and a comment here
            // used to claim it would.** `transformed` reads the project, which
            // this loop never mutates, so four passes compute the same answer
            // from the same notes and the last write wins. ⛔ Proved by
            // sabotage: removing this check leaves
            // `several_clips_at_once.rs`'s behaviour assertions green.
            //
            // ⛔ **What it actually costs is FOUR TIMES THE EDITS** — in the
            // operation, in the `.wavelyne`'s log for ever, and on the wire to
            // every peer. ▶ `[[wavelyne-a-killed-driver-is-not-a-failed-run]]`
            // records that this project's file already grows linearly with the
            // log; quadrupling a gesture that a producer may repeat all evening
            // is a real cost for nothing. ⚠ That is what the gate asserts.
            // ⛔ C10 (488.2): each pattern with where its FIRST chosen clip puts its tick 0
            // on the song, the grid a quantize of it lands on (`NoteTransform::placed_at`).
            let mut unique: Vec<(MidiSourceId, i64)> = Vec::new();
            for named in clips {
                let clip = parse_clip(named)?;
                // ⚠ **A clip that has gone, or that holds audio, is SKIPPED.**
                // ▶ A marquee over a mixed selection means the MIDI ones;
                // refusing the gesture would make a producer undo their own
                // selection to use the control.
                let Some((source, zero)) = project.clip(clip).and_then(|found| {
                    found
                        .content
                        .midi_source()
                        .map(|source| (source, tick_zero_of(found)))
                }) else {
                    continue;
                };
                if !unique.iter().any(|(each, _)| *each == source) {
                    unique.push((source, zero));
                }
            }
            if unique.is_empty() {
                return Err("none of those clips hold notes".to_owned());
            }

            // ⚠ **Every pattern's track in ONE walk over the clips**, not one
            // walk per pattern — see `lock_tracks`.
            let asked: std::collections::BTreeSet<MidiSourceId> =
                unique.iter().map(|(id, _)| *id).collect();
            let locks = lock_tracks(project, |source| asked.contains(&source));

            let mut edits: Vec<Edit> = Vec::new();
            for (id, zero) in unique {
                // ⚠ **An empty note list per pattern**, always: a selection of
                // clips means *"all of these, whole"*. The roll's own note
                // selection belongs to the one clip it has open — which is why
                // the page does not take this path while notes are selected.
                //
                // ⛔⛔ **A PATTERN THAT CANNOT BE TRANSFORMED IS SKIPPED, NOT A
                // REFUSAL FOR THE WHOLE GESTURE.** ▶ One empty clip among eight
                // — a MIDI clip drawn and not yet written into, which is an
                // ordinary thing to have — used to refuse all eight, with a
                // message naming neither the clip nor the seven that were fine.
                let track = locks.get(&id).copied();
                let here = transform.placed_at(zero);
                let Ok((gone, made)) = transformed(project, author, id, track, &[], &here) else {
                    continue;
                };
                // ⛔ **The bound is on the EDITS, not on the pattern count.**
                // ▶ `MAX_SOURCES_AT_ONCE` bounds patterns, and three of the new
                // tools MULTIPLY notes — 256 patterns of 512 notes chopped into
                // 64 pieces is 8.4 million edits in one operation, held in
                // memory, written into the `.wavelyne` and sent to every peer.
                if edits
                    .len()
                    .saturating_add(gone.len())
                    .saturating_add(made.len())
                    > MAX_EDITS_AT_ONCE
                {
                    return Err(format!(
                        "that would make more than {MAX_EDITS_AT_ONCE} changes in one step — \
                         choose fewer clips, or a larger step",
                    ));
                }
                let (_, share) = ops::replace_notes(id, &gone, made);
                edits.extend(share);
            }
            if edits.is_empty() {
                return Err("there are no notes to transform".to_owned());
            }
            // ⛔ **ONE operation, however many patterns.** ▶ A producer who
            // quantizes eight clips presses undo once. Committing per pattern
            // would make it eight, and the first seven presses would leave the
            // song in a state that never existed.
            Ok((OpKind::EditNotes, edits))
        }

        EditorEdit::SetAutomation {
            track,
            target,
            points,
        } => {
            // ⚠ Clamped here rather than refused, like a note's velocity: a
            // pointer dragged past the top of its own lane asked for the top,
            // and throwing the whole sweep away for its last pixel is a gesture
            // a producer has to repeat.
            let held: Vec<AutomationPoint> = points
                .iter()
                .map(|point| AutomationPoint {
                    tick: point.tick,
                    value: if point.value.is_finite() {
                        point.value.clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                    curve: if point.curve.is_finite() {
                        point.curve.clamp(
                            -wavelyne_project::automation::MAX_CURVE,
                            wavelyne_project::automation::MAX_CURVE,
                        )
                    } else {
                        0.0
                    },
                })
                .collect();
            Ok(ops::set_automation(
                project,
                track_id(project, track)?,
                *target,
                held,
            ))
        }

        EditorEdit::RemoveAutomation { track, target } => {
            Ok(ops::remove_automation(track_id(project, track)?, *target))
        }

        EditorEdit::SaveKata {
            track,
            target,
            from_tick,
            to_tick,
            name,
            length_beats,
        } => {
            let id = track_id(project, track)?;
            let lane = project
                .track(id)
                .and_then(|held| held.automation.iter().find(|lane| lane.target == *target))
                .ok_or_else(|| "that parameter is not automated yet".to_owned())?;
            let made = ops::kata_from(&lane.points, *from_tick, *to_tick, name, *length_beats)
                .ok_or_else(|| "there are no points in that span to save".to_owned())?;
            // ⚠ Refused BEFORE the operation is built, so a producer naming a
            // shape is told at once rather than after a commit fails.
            if !wavelyne_project::kata::is_valid(&made) {
                return Err("that shape cannot be saved".to_owned());
            }
            Ok(ops::set_kata(made))
        }

        EditorEdit::StampKata {
            track,
            target,
            stamp,
        } => {
            let id = track_id(project, track)?;
            if project.kata(stamp.kata).is_none() {
                return Err("there is no such shape".to_owned());
            }
            Ok(ops::stamp_kata(project, id, *target, *stamp))
        }

        EditorEdit::DetachStamps { track, target } => {
            let id = track_id(project, track)?;
            ops::detach_stamps(project, id, *target, DETACH_POINTS)
                .ok_or_else(|| "that parameter is not automated".to_owned())
        }

        EditorEdit::RemoveKata { kata } => {
            let id = wavelyne_project::KataId::parse(kata)
                .ok_or_else(|| "that is not a shape identifier".to_owned())?;
            if project.kata(id).is_none() {
                return Err("there is no such shape".to_owned());
            }
            Ok(ops::remove_kata(id))
        }

        EditorEdit::SetAutomationMode { track, mode } => {
            Ok(ops::set_automation_mode(track_id(project, track)?, *mode))
        }

        EditorEdit::SetRepeat { clip, on } => repeat_gesture(project, clip, *on),

        EditorEdit::SetDrumKit { track, on } => {
            Ok(ops::set_drum_kit(track_id(project, track)?, *on))
        }

        EditorEdit::SetDrumLane {
            track,
            pitch,
            name,
            muted,
            choke_group,
            soloed,
        } => Ok(ops::set_drum_lane(
            track_id(project, track)?,
            wavelyne_project::track::DrumLane {
                pitch: *pitch,
                name: name.clone(),
                muted: *muted,
                choke_group: *choke_group,
                soloed: *soloed,
            },
        )),

        EditorEdit::SetDrumMap { track, map } => {
            crate::drummap::map_gesture(project, track_id(project, track)?, map.as_ref())
        }

        EditorEdit::SetSwing { source, swing } => {
            crate::drumgrid::swing_gesture(project, pattern_id(source)?, *swing)
        }

        EditorEdit::SetPadChoke {
            track,
            pitch,
            group,
        } => crate::drumgrid::pad_choke_gesture(project, track_id(project, track)?, *pitch, *group),

        EditorEdit::RemoveDrumLane { track, pitch } => {
            Ok(ops::remove_drum_lane(track_id(project, track)?, *pitch))
        }

        EditorEdit::RemoveNotes { source, notes } => {
            let id = pattern_id(source)?;
            Ok(ops::remove_notes(id, &note_ids(notes)?))
        }

        EditorEdit::MoveNotes { source, moves } => {
            let id = pattern_id(source)?;
            let landings = moves
                .iter()
                .map(|landing| Ok((note_id(&landing.note)?, landing.start_tick)))
                .collect::<Result<Vec<_>, EditError>>()?;
            let (kind, mut edits) = ops::move_notes(id, &landings);
            // ⛔⛔ CRA15 — **a diagonal drag is ONE operation.** The pitches ride
            // in the same gesture as the starts, through the same scale lock
            // `TransposeNotes` applies, so one press of undo puts both back.
            if moves.iter().any(|landing| landing.pitch.is_some()) {
                let locked = track_of_source(project, id);
                let pitches = moves
                    .iter()
                    .filter_map(|landing| landing.pitch.map(|pitch| (&landing.note, pitch)))
                    .map(|(note, pitch)| {
                        let pitch = pitch.min(127);
                        Ok((
                            note_id(note)?,
                            locked.map_or(pitch, |on| project.in_key(on, pitch)),
                        ))
                    })
                    .collect::<Result<Vec<_>, EditError>>()?;
                edits.extend(ops::transpose_notes(id, &pitches).1);
            }
            Ok((kind, edits))
        }

        EditorEdit::SetNoteLengths { source, lengths } => {
            let id = pattern_id(source)?;
            if lengths.is_empty() {
                return Err("there are no notes to resize".to_owned());
            }
            let mut edits = Vec::with_capacity(lengths.len() * 2);
            for each in lengths {
                let note = note_id(&each.note)?;
                // ⚠ The start first, so the whole note — new start, new length —
                // is what `check_note` sees on the second edit.
                if let Some(start) = each.start_tick {
                    edits.push(ops::edit(
                        Target::NoteField {
                            source: id,
                            id: note,
                            field: NoteField::StartTick,
                        },
                        Value::Ticks(start),
                    ));
                }
                edits.push(ops::edit(
                    Target::NoteField {
                        source: id,
                        id: note,
                        field: NoteField::LengthTicks,
                    },
                    // ⚠ Never zero: the model refuses a zero-length note, and an
                    // edge dragged past its other edge asked for the shortest.
                    Value::Ticks(each.length_ticks.max(1)),
                ));
            }
            Ok((OpKind::EditNotes, edits))
        }

        EditorEdit::TransposeNotes { source, pitches } => {
            // ⛔ **B5-9 reaches a DRAG as well as a draw.** ▶ A lock that only
            // caught newly drawn notes would let a producer drag any note
            // anywhere, which is the same hole with a different gesture.
            let id = pattern_id(source)?;
            let locked = track_of_source(project, id);
            let wanted = pitches
                .iter()
                .map(|moved| {
                    let pitch = moved.pitch.min(127);
                    Ok((
                        note_id(&moved.note)?,
                        locked.map_or(pitch, |on| project.in_key(on, pitch)),
                    ))
                })
                .collect::<Result<Vec<_>, EditError>>()?;
            Ok(ops::transpose_notes(id, &wanted))
        }

        EditorEdit::SetVelocities { source, velocities } => {
            let id = pattern_id(source)?;
            let wanted = velocities
                .iter()
                .map(|struck| Ok((note_id(&struck.note)?, struck.velocity.clamp(1, 127))))
                .collect::<Result<Vec<_>, EditError>>()?;
            Ok(ops::set_velocities(id, &wanted))
        }

        EditorEdit::SetChances { source, chances } => {
            let id = pattern_id(source)?;
            // ⚠ **Clamped rather than refused**, like a velocity: a lane
            // dragged past the top of itself asked for the top, and throwing
            // away a twelve-note sweep for its last pixel is a gesture the
            // producer has to make again.
            let wanted = chances
                .iter()
                .map(|each| {
                    Ok((
                        note_id(&each.note)?,
                        each.chance.min(wavelyne_project::source::FULL_CHANCE),
                    ))
                })
                .collect::<Result<Vec<_>, EditError>>()?;
            Ok(ops::set_chances(id, &wanted))
        }

        EditorEdit::DuplicateNotes {
            source,
            notes,
            offset_ticks,
            pitches,
        } => {
            let id = pattern_id(source)?;
            let pattern = project
                .midi_source(id)
                .ok_or_else(|| "there is no such pattern".to_owned())?;
            // ⛔ **B5-9 reaches a COPY too.** ▶ The gate's own header named a
            // duplicated note as one of the doors the lock catches, and this
            // arm did not ask — a claim asserted in prose and tested nowhere.
            let locked = track_of_source(project, id);
            // ⛔ CRA4 — where each copy lands in pitch, by the note it copies.
            let landed: std::collections::HashMap<NoteId, u8> = pitches
                .iter()
                .flatten()
                .map(|each| Ok((note_id(&each.note)?, each.pitch.min(127))))
                .collect::<Result<_, EditError>>()?;
            // ⛔ TASK-437T: **a copy of a group is a NEW group** — each group copied takes the
            // next free number, so the copies choose and move as one, apart from the originals.
            let mut regrouped: std::collections::HashMap<u32, u32> =
                std::collections::HashMap::new();
            let mut free = pattern
                .notes
                .values()
                .map(|note| note.group)
                .max()
                .unwrap_or(0);
            let made = note_ids(notes)?
                .iter()
                .map(|each| {
                    let note = pattern
                        .notes
                        .get(each)
                        .ok_or_else(|| "one of those notes is not there".to_owned())?;
                    // ⚠ **Saturating, and `offset_ticks` is UNVALIDATED** — it
                    // arrives straight off the IPC as an `i64`, so a page
                    // sending `i64::MAX` would otherwise panic a test build and
                    // silently land the copy at tick 0 in a shipped one.
                    let start = i64::try_from(note.start_tick)
                        .unwrap_or(i64::MAX)
                        .saturating_add(*offset_ticks);
                    Ok(Note {
                        // ⛔ **A copy is a NEW note.** Reusing the id would make
                        // the copy and the original one target, so the next edit
                        // to either would resolve against the other.
                        id: NoteId::new(),
                        // ⚠ Never before the start of the source, which the
                        // model refuses.
                        start_tick: u64::try_from(start.max(0)).unwrap_or(0),
                        pitch: {
                            let pitch = landed.get(each).copied().unwrap_or(note.pitch);
                            locked.map_or(pitch, |on| project.in_key(on, pitch))
                        },
                        group: if note.group == 0 {
                            0
                        } else {
                            *regrouped.entry(note.group).or_insert_with(|| {
                                free = free.saturating_add(1);
                                free
                            })
                        },
                        // ⛔ **Everything else, by construction.** See the arm's
                        // documentation for why this is not a field list.
                        ..note.clone()
                    })
                })
                .collect::<Result<Vec<Note>, EditError>>()?;
            if made.is_empty() {
                return Err("there are no notes to duplicate".to_owned());
            }
            Ok(ops::add_notes(id, made))
        }

        EditorEdit::SetVelocityDeviations { source, deviations } => {
            let id = pattern_id(source)?;
            let wanted = deviations
                .iter()
                .map(|each| Ok((note_id(&each.note)?, each.deviation.min(127))))
                .collect::<Result<Vec<_>, EditError>>()?;
            Ok(ops::set_velocity_deviations(id, &wanted))
        }

        EditorEdit::SetCcLane {
            source,
            controller,
            points,
        } => {
            let id = pattern_id(source)?;
            if points.is_empty() {
                // ⚠ Erasing a curve is removing the lane, not leaving an empty
                // one — an empty lane is a lane a producer can see and cannot
                // use.
                return Ok(ops::remove_cc_lane(id, (*controller).min(127)));
            }
            Ok(ops::set_cc_lane(
                id,
                (*controller).min(127),
                points
                    .iter()
                    .map(|point| wavelyne_project::source::CcPoint {
                        tick: point.tick,
                        // ⚠ Clamped, like a note's velocity: a lane drawn past
                        // the top of its own gutter asked for the top.
                        value: point.value.min(127),
                    })
                    .collect(),
            ))
        }

        EditorEdit::SetScaleLock { on } => {
            // ⛔ **A whole-settings write**, like the scale it locks to: the
            // project header is one entity. See `ProjectField::Settings`.
            Ok(ops::set_settings(
                wavelyne_project::project::ProjectSettings {
                    scale_lock: *on,
                    ..project.settings().clone()
                },
            ))
        }

        EditorEdit::SetScale { root, kind } => {
            // ⛔ **A whole-settings write**, so the scale cannot arrive without
            // the snap grid and the metronome that were already there. The
            // project header is one entity — see `ProjectField::Settings`.
            let settings = wavelyne_project::project::ProjectSettings {
                scale: Scale {
                    // ⚠ A pitch CLASS, so anything else is a root nobody can
                    // name. Wrapped rather than refused: a picker that sent 12
                    // means C, and saying no to it helps nobody.
                    root: root % 12,
                    kind: *kind,
                },
                ..project.settings().clone()
            };
            Ok(ops::set_settings(settings))
        }

        EditorEdit::PlaceNotes { source, notes } => place_gesture(project, author, source, notes),

        EditorEdit::SliceNotes { source, cuts } => slice_gesture(project, source, cuts),

        EditorEdit::SetNoteValues {
            source,
            field,
            values,
        } => {
            let id = pattern_id(source)?;
            if values.is_empty() {
                return Err("there are no notes to change".to_owned());
            }
            let (written, lowest, highest) = field.field();
            let wanted = values
                .iter()
                .map(|each| Ok((note_id(&each.note)?, each.value.clamp(lowest, highest))))
                .collect::<Result<Vec<_>, EditError>>()?;
            Ok(ops::set_note_field(id, written, &wanted))
        }

        EditorEdit::InsertSpace {
            source,
            at_tick,
            length_ticks,
            slice,
        } => space_gesture(
            project,
            source,
            *at_tick,
            *length_ticks,
            if slice.unwrap_or(false) {
                Space::SliceInsert
            } else {
                Space::Insert
            },
        ),

        EditorEdit::DeleteSpace {
            source,
            at_tick,
            length_ticks,
        } => space_gesture(project, source, *at_tick, *length_ticks, Space::Delete),

        EditorEdit::TrimNotes {
            source,
            from_tick,
            to_tick,
        } => space_gesture(
            project,
            source,
            *from_tick,
            to_tick.saturating_sub(*from_tick),
            Space::Trim,
        ),
    }
}

/// ⛔ Which of TASK-437T's three time-selection edits [`space_gesture`] makes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Space {
    Insert,
    SliceInsert,
    Delete,
    Trim,
}

/// ⛔⛔ **[`EditorEdit::InsertSpace`], [`EditorEdit::DeleteSpace`] and
/// [`EditorEdit::TrimNotes`]: the notes over a time selection, as ONE operation** —
/// TASK-437T.
///
/// ⚠ Each changed note is written whole (`..note.clone()`), so every field a note carries
/// survives the move by construction; the pattern's length rides in the same operation.
fn space_gesture(
    project: &Project,
    source: &str,
    at: u64,
    length: u64,
    space: Space,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = pattern_id(source)?;
    let pattern = project
        .midi_source(id)
        .ok_or_else(|| "there is no such pattern".to_owned())?;
    if length == 0 {
        return Err("the time selection has no length".to_owned());
    }
    let end = at.saturating_add(length);
    let mut gone: Vec<NoteId> = Vec::new();
    let mut made: Vec<Note> = Vec::new();
    // ⚠ Where the last note left playing ends, for delete space's floor on the length.
    let mut last = 0_u64;
    for note in pattern.notes.values() {
        let note_end = note.start_tick.saturating_add(note.length_ticks);
        if space == Space::Delete && note_end <= at {
            last = last.max(note_end);
        }
        match space {
            Space::Insert | Space::SliceInsert => {
                if note.start_tick >= at {
                    made.push(Note {
                        start_tick: note.start_tick.saturating_add(length),
                        ..note.clone()
                    });
                } else if space == Space::SliceInsert && note_end > at {
                    // ⚠ Cut where the space opens, its back half moved on with what follows.
                    let [front, back] = cut_in_two(note, at);
                    made.push(front);
                    made.push(Note {
                        start_tick: end,
                        ..back
                    });
                }
            }
            Space::Delete => {
                if (at..end).contains(&note.start_tick) {
                    gone.push(note.id);
                } else if note.start_tick >= end {
                    made.push(Note {
                        start_tick: note.start_tick - length,
                        ..note.clone()
                    });
                } else if note_end > at {
                    // ⚠ From before, into the space: shorter by what it overlapped.
                    let overlap = note_end.min(end) - at;
                    made.push(Note {
                        length_ticks: (note.length_ticks - overlap).max(1),
                        ..note.clone()
                    });
                }
            }
            Space::Trim => {
                if note_end <= at || note.start_tick >= end {
                    gone.push(note.id);
                } else if note.start_tick < at || note_end > end {
                    let start = note.start_tick.max(at);
                    made.push(Note {
                        start_tick: start,
                        length_ticks: note_end.min(end) - start,
                        ..note.clone()
                    });
                }
            }
        }
    }
    if gone.len() + made.len() > MAX_EDITS_AT_ONCE {
        return Err(format!(
            "that is more than {MAX_EDITS_AT_ONCE} notes in one step"
        ));
    }
    let resized = match space {
        Space::Insert | Space::SliceInsert => Some(pattern.length_ticks.saturating_add(length)),
        Space::Delete => {
            // ⚠ Never shorter than what is left playing, nor than one tick.
            let last = made
                .iter()
                .map(|note| note.start_tick.saturating_add(note.length_ticks))
                .fold(last, u64::max);
            Some(
                pattern
                    .length_ticks
                    .saturating_sub(length.min(pattern.length_ticks.saturating_sub(at)))
                    .max(last)
                    .max(1),
            )
        }
        Space::Trim => None,
    }
    .filter(|length| *length != pattern.length_ticks);
    if gone.is_empty() && made.is_empty() && resized.is_none() {
        return Err("there are no notes in that time".to_owned());
    }
    let (kind, mut edits) = ops::replace_notes(id, &gone, made);
    if let Some(length) = resized {
        edits.push(ops::edit(
            Target::MidiSourceField {
                id,
                field: MidiSourceField::LengthTicks,
            },
            Value::Ticks(length),
        ));
    }
    Ok((kind, edits))
}

/// ⛔ **A note cut in two at `at`**, which lies strictly inside it — the front keeps its
/// identity, the back is a NEW note with every field of the old (`..note.clone()`), so a
/// field added to `Note` is carried by construction. ⚠ The slice tool's cut and *slice and
/// insert*'s, one rule.
fn cut_in_two(note: &Note, at: u64) -> [Note; 2] {
    let end = note.start_tick.saturating_add(note.length_ticks);
    [
        Note {
            length_ticks: at - note.start_tick,
            ..note.clone()
        },
        Note {
            id: NoteId::new(),
            start_tick: at,
            length_ticks: end - at,
            ..note.clone()
        },
    ]
}

/// ⛔⛔ **[`EditorEdit::PlaceNotes`]: every field, spelled** — TASK-437R.
///
/// ⚠ **A struct literal with every field named and no `..`**, so a field added to
/// `Note` is a compile error HERE rather than a paste that silently drops it — the
/// argument `AudioSource::shared` makes. ⚠ Through the scale lock (B5-9), like a draw.
fn place_gesture(
    project: &Project,
    author: AuthorId,
    source: &str,
    notes: &[PlacedNote],
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = pattern_id(source)?;
    if notes.is_empty() {
        return Err("there are no notes to place".to_owned());
    }
    if notes.len() > MAX_EDITS_AT_ONCE {
        return Err(format!(
            "that is more than {MAX_EDITS_AT_ONCE} notes in one step"
        ));
    }
    let track = track_of_source(project, id);
    let made = notes
        .iter()
        .map(|placed| {
            let pitch = placed.pitch.min(127);
            Note {
                id: NoteId::new(),
                start_tick: placed.start_tick,
                length_ticks: placed.length_ticks.max(1),
                pitch: track.map_or(pitch, |on| project.in_key(on, pitch)),
                velocity: placed.velocity.clamp(1, 127),
                release_velocity: placed.release_velocity.unwrap_or(DEFAULT_RELEASE).min(127),
                channel: placed.colour.min(MAX_COLOUR),
                chance: placed.chance.min(FULL_CHANCE),
                velocity_deviation: placed.velocity_deviation.min(127),
                pan: placed.pan.clamp(-MAX_NOTE_PAN, MAX_NOTE_PAN),
                fine: placed.fine.clamp(-MAX_FINE_CENTS, MAX_FINE_CENTS),
                // ⛔ TASK-437T: what it does past its strike, as copied. ⚠ Never its group: a
                // pasted phrase is not the group it was copied from.
                expression: NoteExpression {
                    slide: placed.slide.unwrap_or(false),
                    portamento: placed.portamento.unwrap_or(false),
                    mod_x: placed.mod_x.unwrap_or(0).min(127),
                    mod_y: placed.mod_y.unwrap_or(0).min(127),
                },
                group: 0,
                author,
            }
        })
        .collect::<Vec<Note>>();
    Ok(ops::add_notes(id, made))
}

/// ⛔⛔ **[`EditorEdit::SliceNotes`]: each crossed note in two, as one operation** —
/// TASK-437R.
fn slice_gesture(
    project: &Project,
    source: &str,
    cuts: &[NoteCut],
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let id = pattern_id(source)?;
    let pattern = project
        .midi_source(id)
        .ok_or_else(|| "there is no such pattern".to_owned())?;
    if cuts.len() > MAX_EDITS_AT_ONCE / 2 {
        return Err(format!(
            "that is more than {} cuts in one step",
            MAX_EDITS_AT_ONCE / 2
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut made: Vec<Note> = Vec::with_capacity(cuts.len() * 2);
    for cut in cuts {
        let named = note_id(&cut.note)?;
        let note = pattern
            .notes
            .get(&named)
            .ok_or_else(|| "one of those notes is not there".to_owned())?;
        let end = note.start_tick.saturating_add(note.length_ticks);
        // ⚠ Strictly inside, or there would be a half of no length.
        if cut.at_tick <= note.start_tick || cut.at_tick >= end || !seen.insert(named) {
            continue;
        }
        made.extend(cut_in_two(note, cut.at_tick));
    }
    if made.is_empty() {
        return Err("the cut crosses no note".to_owned());
    }
    // ⚠ `replace_notes` with nothing gone: the front half rewrites its note whole,
    // the back half is added — one operation.
    Ok(ops::replace_notes(id, &[], made))
}

/// ⛔ **Which track's rules apply to an edit of this pattern** — B5-9.
///
/// ⚠ **A pattern can be played by clips on several tracks**, which is the whole
/// point of a shared `MidiSource`. ▶ So *"is this a drum kit"* has no single
/// answer in general — and the honest rule is the one a producer would expect:
/// **if ANY clip of this pattern sits on a kit, the lock does not apply**.
/// Snapping a kick because one other placement happens to be melodic is the
/// failure that would ruin a session; leaving one melodic placement unlocked is
/// a note they can still move themselves.
///
/// ⛔ **And a Pattern Rack row's part with no placement yet is its ROW's track's**
/// (TASK-387B): the roll opened on a part writes through the lock exactly as on a
/// clip — the part of a melodic row in key, a kit's left alone. ⚠ `None` only
/// when neither a clip nor a row plays the pattern, so there is nothing to lock
/// against.
fn track_of_source(project: &Project, source: MidiSourceId) -> Option<wavelyne_project::TrackId> {
    lock_tracks(project, |each| each == source)
        .get(&source)
        .copied()
        .or_else(|| row_track_of(project, source))
}

/// ⛔ **The track of a Pattern Rack row whose part is `source`** — a kit's first,
/// for [`track_of_source`]'s rule that a kit wins.
fn row_track_of(project: &Project, source: MidiSourceId) -> Option<wavelyne_project::TrackId> {
    if !project.settings().scale_lock {
        return None;
    }
    let mut found = None;
    for row in project
        .patterns()
        .iter()
        .flat_map(|pattern| pattern.rows.iter())
        .filter(|row| row.part == Some(source))
    {
        let Some(track) = project.track(row.track) else {
            continue;
        };
        if track.drum_kit {
            return Some(track.id);
        }
        found = found.or(Some(track.id));
    }
    found
}

/// ⛔ **[`track_of_source`] for every pattern `wanted` accepts, in one walk.**
///
/// ⚠ A pattern nothing plays has no entry — the `None` above.
fn lock_tracks(
    project: &Project,
    wanted: impl Fn(MidiSourceId) -> bool,
) -> std::collections::BTreeMap<MidiSourceId, wavelyne_project::TrackId> {
    // ⛔⛔ **NOTHING TO ASK WHEN THE LOCK IS OFF, AND THAT IS ALMOST ALWAYS.**
    //
    // ▶ This walks every track and materialises a `Vec<&Clip>` per track. On
    // FR-013's project — 400 000 clips over 200 tracks — that is two hundred
    // allocations and four hundred thousand lookups, and it ran **once per
    // drawn note**, once per drag, and — until `TransformMany` asked for all of
    // its patterns at once — once per pattern there (up to 256 in one press).
    //
    // ⚠ **And the answer was then thrown away**, because `Project::in_key`
    // returns the pitch unchanged on its first line when `scale_lock` is false —
    // the default for every project and every `.wavelyne` ever saved. ⛔ The
    // early-out is behaviour-identical: no entry means *do not snap*, which is
    // exactly what the lock being off means.
    if !project.settings().scale_lock {
        return std::collections::BTreeMap::new();
    }
    // ⚠ The first track that plays each pattern, and whether it is a kit.
    let mut found: std::collections::BTreeMap<MidiSourceId, (wavelyne_project::TrackId, bool)> =
        std::collections::BTreeMap::new();
    for track in project.tracks() {
        for clip in project.clips_on(track.id) {
            let Some(source) = clip.content.midi_source().filter(|each| wanted(*each)) else {
                continue;
            };
            let held = found.entry(source).or_insert((track.id, track.drum_kit));
            // ⛔ A kit wins outright — see `track_of_source` — and the first
            // kit is the one that wins.
            if track.drum_kit && !held.1 {
                *held = (track.id, true);
            }
        }
    }
    found
        .into_iter()
        .map(|(source, (track, _))| (source, track))
        .collect()
}

/// ⛔ **A pattern's own contribution to a seed** — see the `Humanize` arm.
///
/// ⚠ **Stable for the life of the pattern**, because it is the id's own bytes:
/// the same gesture on the same pattern gives the same jitter on every machine
/// and after every reload.
fn pattern_seed(id: MidiSourceId) -> u64 {
    let bytes = id.to_bytes();
    u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

/// A pattern id, or a sentence.
fn pattern_id(source: &str) -> Result<MidiSourceId, EditError> {
    MidiSourceId::parse(source).ok_or_else(|| "that is not a pattern identifier".to_owned())
}

/// A note id, or a sentence.
fn note_id(note: &str) -> Result<NoteId, EditError> {
    NoteId::parse(note).ok_or_else(|| "that is not a note identifier".to_owned())
}

/// Several note ids, refusing on the first that is not one.
fn note_ids(notes: &[String]) -> Result<Vec<NoteId>, EditError> {
    notes.iter().map(|note| note_id(note)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔⛔ **The attention every window reads carries the lyric ask** — 425.2 (F2R6). ▶ The
    /// page asks Rust to keep a lesson's ask for the Lyric Lane beside the attention, so the
    /// arrangement takes it in whichever window draws it, and reads it as `lyricLane` — which
    /// Rust never kept: the ask reached the window that made it and no other.
    #[test]
    fn the_attention_every_window_reads_carries_the_lyric_ask() {
        let read = serde_json::to_value(Attention::default()).expect("serialises");
        assert_eq!(
            read.get("lyricLane"),
            Some(&serde_json::json!({ "asked": 0, "flow": false })),
            "⛔ the attention a window reads carries no lyric ask: {read}"
        );
        let asked: Attention = serde_json::from_value(serde_json::json!({
            "selected": "track-1",
            "clip": null,
            "lyricLane": { "asked": 3, "flow": true },
        }))
        .expect("reads");
        assert_eq!(
            serde_json::to_value(&asked).expect("serialises")["lyricLane"],
            serde_json::json!({ "asked": 3, "flow": true })
        );
        // ⚠ An attention with no ask in it still reads.
        let older: Attention =
            serde_json::from_value(serde_json::json!({ "selected": null, "clip": null }))
                .expect("an attention with no ask still reads");
        assert_eq!(older, Attention::default());
    }

    fn a_clip() -> OpenedClip {
        OpenedClip {
            id: "clip-1".to_owned(),
            content: "midi".to_owned(),
            drum_kit: false,
            track: None,
        }
    }

    /// ⛔ **Each ask counts up, says whether it wanted the flow grid, and moves nothing of where
    /// the producer looks** (F2R6).
    #[test]
    fn a_lyric_ask_counts_up_and_leaves_where_the_producer_looks() {
        let mut held = Attention {
            selected: Some("track-1".to_owned()),
            clip: Some(a_clip()),
            ..Attention::default()
        };
        assert_eq!(held.ask_lyric_lane(true), 1);
        assert_eq!(held.ask_lyric_lane(false), 2);
        assert_eq!(
            held.lyric_lane,
            LyricLaneAsk {
                asked: 2,
                flow: false
            }
        );
        assert_eq!(held.selected.as_deref(), Some("track-1"));
        assert_eq!(held.clip, Some(a_clip()));
        // ⚠ A session of asks past the counter's end wraps; it never panics.
        held.lyric_lane.asked = u32::MAX;
        assert_eq!(held.ask_lyric_lane(true), 0);
    }

    /// ⛔ **A look moved keeps the ask** (F2R6): `set_attention` replaced the whole attention,
    /// so a track selected after a making step's ask would have taken the ask back — and the
    /// next window to read it would have shown the lane again from a count gone backwards.
    #[test]
    fn a_look_moved_keeps_the_lyric_ask() {
        let mut held = Attention::default();
        held.ask_lyric_lane(true);
        held.look(Some("track-2".to_owned()), Some(a_clip()));
        assert_eq!(
            held.lyric_lane,
            LyricLaneAsk {
                asked: 1,
                flow: true
            }
        );
        assert_eq!(held.selected.as_deref(), Some("track-2"));
        held.look(None, None);
        assert_eq!(held.clip, None);
        assert_eq!(held.lyric_lane.asked, 1);
    }

    /// ⛔⛔ **The attention every window reads carries the pick to paint** — TASK-901. ▶ A
    /// pattern pressed in a Pattern Rack in a window of its own was that window's store alone,
    /// so the arrangement in the main window drew nothing.
    #[test]
    fn the_attention_every_window_reads_carries_the_pick_to_paint() {
        let read = serde_json::to_value(Attention::default()).expect("serialises");
        assert_eq!(
            read.get("paint"),
            Some(&serde_json::json!({ "picked": 0, "key": null })),
            "⛔ the attention a window reads carries no pick: {read}"
        );
        // ⚠ An attention from before there was one still reads, as nothing picked.
        let older: Attention = serde_json::from_value(serde_json::json!({
            "selected": null,
            "clip": null,
            "lyricLane": { "asked": 2, "flow": false },
        }))
        .expect("an attention with no pick still reads");
        assert_eq!(older.paint, PaintPick::default());
    }

    /// ⛔ **Each pick counts up and is kept, and moves nothing of where the producer looks.**
    #[test]
    fn a_pick_to_paint_counts_up_and_leaves_where_the_producer_looks() {
        let mut held = Attention {
            selected: Some("track-1".to_owned()),
            clip: Some(a_clip()),
            ..Attention::default()
        };
        assert_eq!(held.pick_to_paint(Some("rack:pattern-1".to_owned())), Ok(1));
        assert_eq!(held.pick_to_paint(Some("pattern:hook_2".to_owned())), Ok(2));
        assert_eq!(
            held.paint,
            PaintPick {
                picked: 2,
                key: Some("pattern:hook_2".to_owned())
            }
        );
        assert_eq!(held.selected.as_deref(), Some("track-1"));
        assert_eq!(held.clip, Some(a_clip()));
        // ⚠ Nothing picked is a pick too: it counts, so every window lets go.
        assert_eq!(held.pick_to_paint(None), Ok(3));
        assert_eq!(held.paint.key, None);
        // ⚠ A session of picks past the counter's end wraps; it never panics.
        held.paint.picked = u32::MAX;
        assert_eq!(held.pick_to_paint(None), Ok(0));
    }

    /// ⛔ **A look moved, and a lyric ask, keep the pick**: `set_attention` and
    /// `lyric_lane_ask` change their own half and nothing else.
    #[test]
    fn a_look_moved_and_a_lyric_ask_keep_the_pick() {
        let mut held = Attention::default();
        held.pick_to_paint(Some("rack:pattern-1".to_owned()))
            .expect("a picker's key");
        held.look(Some("track-2".to_owned()), Some(a_clip()));
        held.ask_lyric_lane(true);
        assert_eq!(
            held.paint,
            PaintPick {
                picked: 1,
                key: Some("rack:pattern-1".to_owned())
            }
        );
    }

    /// ⛔ **Only a picker's key is kept**: what is held here is handed to every window, and a
    /// command can arrive from anywhere. A refused pick changes nothing and counts nothing.
    #[test]
    fn a_pick_that_is_no_picker_entry_is_refused() {
        let mut held = Attention::default();
        held.pick_to_paint(Some("audio:take-1".to_owned()))
            .expect("a picker's key");
        let long = format!("rack:{}", "a".repeat(PaintPick::MAX_KEY));
        for wrong in [
            "",
            "rack",
            "rack:",
            ":pattern-1",
            "device:pattern-1",
            "rack:pattern 1",
            "rack:<script>",
            "rack:pattern-1:again",
            long.as_str(),
        ] {
            assert!(
                held.pick_to_paint(Some(wrong.to_owned())).is_err(),
                "⛔ {wrong:?} was kept as a pick"
            );
        }
        assert_eq!(
            held.paint,
            PaintPick {
                picked: 1,
                key: Some("audio:take-1".to_owned())
            }
        );
    }
}

/// ⛔⛔ **THE PIANO ROLL AT FL STUDIO'S PIANO ROLL'S BAR — THE EDITS IT NEEDED** —
/// TASK-437R: a paste that keeps every number, the slice tool, the pan, fine-pitch and
/// colour lanes, and the tools menu's Limit, articulation, end-quantize and levels. Each
/// is ONE operation (one press of undo).
#[cfg(test)]
mod roll_parity {
    use super::*;
    use wavelyne_project::source::MidiSource;
    use wavelyne_project::track::{Track, TrackKind};

    pub(super) const BAR: u64 = 3840;

    fn commit(project: &mut Project, gesture: (OpKind, Vec<Edit>), at: i64) {
        match project.commit(gesture, at) {
            Ok(Some(_)) => {}
            other => panic!("the gesture did not commit as one operation: {other:?}"),
        }
    }

    /// A pattern holding `notes` (start, length, pitch), on a MIDI track.
    pub(super) fn session(notes: &[(u64, u64, u8)]) -> (Project, MidiSourceId) {
        let author = AuthorId::nil();
        let mut project = Project::new(author, "Roll", 0);
        commit(
            &mut project,
            ops::add_track(Track::new(TrackKind::Midi, "Keys")),
            1,
        );
        let mut pattern = MidiSource::empty("Verse", BAR);
        let source = pattern.id;
        for &(start, length, pitch) in notes {
            let note = ops::note(author, start, length, pitch, 100);
            pattern.notes.insert(note.id, note);
        }
        commit(&mut project, ops::add_midi_source(pattern), 2);
        (project, source)
    }

    /// Applies one edit as one operation, or says why it was refused.
    pub(super) fn apply(project: &mut Project, edit: &EditorEdit) {
        let gesture = match gesture(project, AuthorId::nil(), edit) {
            Ok(gesture) => gesture,
            Err(error) => panic!("the editor refused the edit: {error}"),
        };
        commit(project, gesture, 10);
    }

    /// The pattern's notes, in time order then pitch.
    pub(super) fn notes_of(project: &Project, source: MidiSourceId) -> Vec<Note> {
        let mut notes: Vec<Note> = project
            .midi_source(source)
            .expect("the pattern is there")
            .notes
            .values()
            .cloned()
            .collect();
        notes.sort_by_key(|note| (note.start_tick, note.pitch));
        notes
    }

    fn transform_all(project: &mut Project, source: MidiSourceId, transform: NoteTransform) {
        apply(
            project,
            &EditorEdit::Transform {
                source: source.to_string(),
                notes: Vec::new(),
                transform,
            },
        );
    }

    #[test]
    fn a_paste_places_every_number_a_note_carries_in_one_operation() {
        let (mut project, source) = session(&[]);
        let whole = PlacedNote {
            start_tick: 960,
            length_ticks: 480,
            pitch: 64,
            velocity: 90,
            chance: 40,
            velocity_deviation: 7,
            pan: -30,
            fine: 12,
            colour: 3,
            release_velocity: None,
            slide: None,
            portamento: None,
            mod_x: None,
            mod_y: None,
        };
        apply(
            &mut project,
            &EditorEdit::PlaceNotes {
                source: source.to_string(),
                notes: vec![
                    whole.clone(),
                    // ⚠ Clamped, never refused: past the ends asked for the ends.
                    PlacedNote {
                        start_tick: 0,
                        colour: 40,
                        pan: 120,
                        velocity: 0,
                        chance: 200,
                        ..whole
                    },
                ],
            },
        );
        let notes = notes_of(&project, source);
        assert_eq!(notes.len(), 2);
        let [clamped, placed] = [&notes[0], &notes[1]];
        assert_eq!(
            (
                placed.start_tick,
                placed.length_ticks,
                placed.pitch,
                placed.velocity
            ),
            (960, 480, 64, 90)
        );
        assert_eq!(
            (
                placed.chance,
                placed.velocity_deviation,
                placed.pan,
                placed.fine,
                placed.channel
            ),
            (40, 7, -30, 12, 3),
            "⛔ a pasted note lost a number it was copied with"
        );
        assert_eq!(EditorNote::from(placed).colour, Some(3));
        assert_eq!(
            (
                clamped.channel,
                clamped.pan,
                clamped.velocity,
                clamped.chance
            ),
            (15, 100, 1, 100)
        );
        // ⚠ The first colour is said by saying nothing.
        assert_eq!(
            EditorNote::from(&ops::note(AuthorId::nil(), 0, 1, 60, 100)).colour,
            None
        );
    }

    #[test]
    fn a_slice_cuts_each_crossed_note_in_two_keeping_its_numbers() {
        let (mut project, source) = session(&[(0, 960, 60), (960, 960, 64)]);
        let before = notes_of(&project, source);
        let [first, second] = [&before[0], &before[1]];
        apply(
            &mut project,
            &EditorEdit::SetChances {
                source: source.to_string(),
                chances: vec![NoteChance {
                    note: first.id.to_string(),
                    chance: 50,
                }],
            },
        );
        apply(
            &mut project,
            &EditorEdit::SliceNotes {
                source: source.to_string(),
                cuts: vec![
                    NoteCut {
                        note: first.id.to_string(),
                        at_tick: 240,
                    },
                    // ⚠ On its own edge: nothing to cut.
                    NoteCut {
                        note: second.id.to_string(),
                        at_tick: 960,
                    },
                ],
            },
        );
        let after = notes_of(&project, source);
        let spans: Vec<(u64, u64, u8, u8)> = after
            .iter()
            .map(|note| (note.start_tick, note.length_ticks, note.pitch, note.chance))
            .collect();
        assert_eq!(
            spans,
            vec![(0, 240, 60, 50), (240, 720, 60, 50), (960, 960, 64, 100)]
        );
        // ⛔ The front half is the same note; the back half a new one.
        assert_eq!(after[0].id, first.id);
        assert_ne!(after[1].id, first.id);
        // ⚠ A cut that crosses nothing is said, not committed.
        let missed = gesture(
            &project,
            AuthorId::nil(),
            &EditorEdit::SliceNotes {
                source: source.to_string(),
                cuts: vec![NoteCut {
                    note: second.id.to_string(),
                    at_tick: 5000,
                }],
            },
        );
        assert!(missed.is_err());
    }

    #[test]
    fn the_pan_fine_and_colour_lanes_write_their_numbers_clamped() {
        let (mut project, source) = session(&[(0, 480, 60)]);
        let note = notes_of(&project, source)[0].id.to_string();
        for (field, value) in [
            (NoteValueField::Pan, -250_i16),
            (NoteValueField::Fine, 33),
            (NoteValueField::Colour, 99),
        ] {
            apply(
                &mut project,
                &EditorEdit::SetNoteValues {
                    source: source.to_string(),
                    field,
                    values: vec![NoteValue {
                        note: note.clone(),
                        value,
                    }],
                },
            );
        }
        let written = &notes_of(&project, source)[0];
        assert_eq!((written.pan, written.fine, written.channel), (-100, 33, 15));
    }

    #[test]
    fn limit_folds_every_note_into_the_range_by_octaves() {
        let (mut project, source) = session(&[(0, 480, 84), (480, 480, 30), (960, 480, 62)]);
        transform_all(
            &mut project,
            source,
            NoteTransform::Limit { low: 48, high: 71 },
        );
        let pitches: Vec<u8> = notes_of(&project, source)
            .iter()
            .map(|note| note.pitch)
            .collect();
        // ⚠ 84 → 72 is out, so 60; 30 → 54; 62 is inside and stays.
        assert_eq!(pitches, vec![60, 54, 62]);
        // ⚠ A range under an octave: the octave nearest it.
        assert_eq!(
            into_range(61, 64, 67),
            61,
            "a C♯ has no octave in E–G; 61 is nearest"
        );
        assert_eq!(into_range(76, 64, 67), 64);
        let refused = gesture(
            &project,
            AuthorId::nil(),
            &EditorEdit::Transform {
                source: source.to_string(),
                notes: Vec::new(),
                transform: NoteTransform::Limit { low: 70, high: 60 },
            },
        );
        assert!(refused.is_err());
    }

    #[test]
    fn the_lengths_tools_scale_fix_and_quantize_the_ends() {
        let (mut project, source) = session(&[(0, 900, 60), (1000, 100, 62)]);
        transform_all(
            &mut project,
            source,
            NoteTransform::ScaleLengths { percent: 50 },
        );
        let lengths = |project: &Project| -> Vec<u64> {
            notes_of(project, source)
                .iter()
                .map(|note| note.length_ticks)
                .collect()
        };
        assert_eq!(lengths(&project), vec![450, 50]);
        transform_all(
            &mut project,
            source,
            NoteTransform::QuantizeEnds {
                grid: 240,
                offset: 0,
            },
        );
        // ⚠ 450 ends at 480; 1000+50 ends nearest 960 — before its start — so the first
        // line past it, 1200.
        assert_eq!(lengths(&project), vec![480, 200]);
        transform_all(
            &mut project,
            source,
            NoteTransform::FixLengths { ticks: 240 },
        );
        assert_eq!(lengths(&project), vec![240, 240]);
        // ⚠ The starts never moved.
        let starts: Vec<u64> = notes_of(&project, source)
            .iter()
            .map(|note| note.start_tick)
            .collect();
        assert_eq!(starts, vec![0, 1000]);
    }

    #[test]
    fn levels_scale_the_velocities_keeping_them_notes() {
        let (mut project, source) = session(&[(0, 480, 60), (480, 480, 62)]);
        transform_all(
            &mut project,
            source,
            NoteTransform::ScaleVelocities {
                percent: 50,
                offset: 10,
            },
        );
        let velocities: Vec<u8> = notes_of(&project, source)
            .iter()
            .map(|note| note.velocity)
            .collect();
        assert_eq!(velocities, vec![60, 60]);
        transform_all(
            &mut project,
            source,
            NoteTransform::ScaleVelocities {
                percent: 0,
                offset: -127,
            },
        );
        // ⚠ Never zero — that would be a note-off.
        assert!(notes_of(&project, source)
            .iter()
            .all(|note| note.velocity == 1));
    }
}

/// ⛔⛔ C10 (488.2): **QUANTIZE LANDS ON THE LINES THE ROLL DRAWS.** The roll draws the song's
/// grid (its metre, the step counted from each bar's start, the pattern's tick 0 where the clip
/// puts it); Quantize and Quantize ends counted multiples of the step from the pattern's own
/// tick 0, so in a clip off the step, under the bar snap or in an odd metre they landed notes
/// between the lines.
#[cfg(test)]
mod quantize_drawn {
    use super::roll_parity::{apply, notes_of, session, BAR};
    use super::*;
    use wavelyne_project::project::TimeSigMark;

    /// A 3/4 song (a bar is 2 880) with the pattern holding `notes` placed on bar 1's
    /// SECOND beat: the pattern's tick 0 is the song's 960, so its drawn lines (song
    /// 0, 1 920, 2 880, 4 800, 5 760 under the half snap) are the source's −960, 960,
    /// 1 920, 3 840, 4 800.
    fn a_waltz_clip_on_beat_two(notes: &[(u64, u64, u8)]) -> (Project, MidiSourceId, ClipId) {
        let (mut project, source) = session(notes);
        let track = project.tracks()[0].id;
        let metre = ops::set_time_sig_map(vec![TimeSigMark {
            tick: 0,
            numerator: 3,
            denominator: 4,
        }]);
        assert!(matches!(project.commit(metre, 3), Ok(Some(_))));
        let place = ops::place_pattern(track, source, 960, BAR, "Verse");
        let clip = place
            .1
            .iter()
            .find_map(|edit| match edit.target {
                Target::Clip { id } => Some(id),
                _ => None,
            })
            .expect("a clip");
        assert!(matches!(project.commit(place, 4), Ok(Some(_))));
        (project, source, clip)
    }

    fn quantize(grid: u64, offset: i64) -> NoteTransform {
        NoteTransform::Quantize {
            grid,
            offset,
            strength: 1.0,
            swing: 0.0,
        }
    }

    fn whole(source: MidiSourceId, transform: NoteTransform) -> EditorEdit {
        EditorEdit::Transform {
            source: source.to_string(),
            notes: Vec::new(),
            transform,
        }
    }

    fn starts(project: &Project, source: MidiSourceId) -> Vec<u64> {
        notes_of(project, source)
            .iter()
            .map(|note| note.start_tick)
            .collect()
    }

    fn lengths(project: &Project, source: MidiSourceId) -> Vec<u64> {
        notes_of(project, source)
            .iter()
            .map(|note| note.length_ticks)
            .collect()
    }

    #[test]
    fn a_quantize_in_a_clip_on_beat_two_of_a_waltz_lands_on_the_drawn_lines() {
        // 100 is the song's 1 060: the drawn lines either side are 0 and 1 920, so 1 920
        // (the source's 960). Counted from the source's 0, it went to 0 — the song's 960,
        // no line at all. 2 000 is the song's 2 960, nearest the bar line at 2 880.
        let (mut project, source, _) = a_waltz_clip_on_beat_two(&[(100, 240, 60), (2000, 240, 62)]);
        apply(&mut project, &whole(source, quantize(1920, 960)));
        assert_eq!(
            starts(&project, source),
            vec![960, 1920],
            "⛔ a quantize landed between the lines the roll draws"
        );
    }

    #[test]
    fn the_bar_snap_quantizes_to_the_waltzs_bars() {
        // ⚠ A grid of 0 is the bars alone: 2 300 is the song's 3 260, in the bar from
        // 2 880 to 5 760, so the bar line 2 880 (the source's 1 920).
        let (mut project, source, _) = a_waltz_clip_on_beat_two(&[(2300, 240, 60)]);
        apply(&mut project, &whole(source, quantize(0, 960)));
        assert_eq!(starts(&project, source), vec![1920]);
    }

    #[test]
    fn quantize_across_clips_reads_each_clips_own_place() {
        // ⛔ `TransformMany` names clips, so the model knows where each one puts its
        // pattern; the page's offset (one clip's) is not the others'.
        let (mut project, source, clip) = a_waltz_clip_on_beat_two(&[(100, 240, 60)]);
        apply(
            &mut project,
            &EditorEdit::TransformMany {
                clips: vec![clip.to_string()],
                transform: quantize(1920, 0),
            },
        );
        assert_eq!(starts(&project, source), vec![960]);
    }

    #[test]
    fn quantize_ends_lands_each_end_on_the_drawn_lines() {
        // (0, 1 100) ends at the song's 2 060: nearest 1 920, the source's 960. Counted
        // from the source's 0 it ended at 1 920 — the song's 2 880, not the nearer line.
        let (mut project, source, _) = a_waltz_clip_on_beat_two(&[(0, 1100, 60)]);
        apply(
            &mut project,
            &whole(
                source,
                NoteTransform::QuantizeEnds {
                    grid: 1920,
                    offset: 960,
                },
            ),
        );
        assert_eq!(lengths(&project, source), vec![960]);
    }

    #[test]
    fn quantize_ends_on_the_bars_and_past_a_short_notes_start() {
        // ⚠ The bars alone. (0, 2 500) ends at the song's 3 460: the bar line 2 880 (the
        // source's 1 920). (2 000, 100) ends at the song's 3 060, nearest 2 880 — on or
        // before its start — so it reaches the first line past it: 5 760 (the source's
        // 4 800).
        let (mut project, source, _) = a_waltz_clip_on_beat_two(&[(0, 2500, 60), (2000, 100, 62)]);
        apply(
            &mut project,
            &whole(
                source,
                NoteTransform::QuantizeEnds {
                    grid: 0,
                    offset: 960,
                },
            ),
        );
        assert_eq!(lengths(&project, source), vec![1920, 2800]);
    }

    #[test]
    fn quantize_ends_takes_every_short_note_to_the_next_line_past_its_start() {
        // ⚠ Several at once, one in a step cut short at the bar line. (1 000, 100) starts at
        // the song's 1 960, in the cell 1 920–2 880: its end is nearest 1 920, before it, so
        // 2 880 (the source's 1 920). (2 000, 100) starts at 2 960, in 2 880–4 800: so 4 800
        // (the source's 3 840). (2 200, 100) starts at 3 160, in the same cell: 4 800 as well.
        let (mut project, source, _) =
            a_waltz_clip_on_beat_two(&[(1000, 100, 60), (2000, 100, 62), (2200, 100, 64)]);
        apply(
            &mut project,
            &whole(
                source,
                NoteTransform::QuantizeEnds {
                    grid: 1920,
                    offset: 960,
                },
            ),
        );
        assert_eq!(lengths(&project, source), vec![920, 1840, 1640]);
    }
}

/// ⛔⛔ **TASK-437T — THE PIANO ROLL'S LAST GAPS AT FL STUDIO'S BAR**: the time selection's
/// insert space, delete space and trim; a note's release, slide, glide, two mods and group;
/// and a copied group made a group of its own. Each one operation, one press of undo.
#[cfg(test)]
mod roll_gaps {
    use super::roll_parity::{apply, notes_of, session, BAR};
    use super::*;

    fn spans(project: &Project, source: MidiSourceId) -> Vec<(u64, u64, u8)> {
        notes_of(project, source)
            .iter()
            .map(|note| (note.start_tick, note.length_ticks, note.pitch))
            .collect()
    }

    fn length_of(project: &Project, source: MidiSourceId) -> u64 {
        project
            .midi_source(source)
            .map_or(0, |found| found.length_ticks)
    }

    #[test]
    fn insert_space_moves_what_follows_and_grows_the_pattern() {
        let (mut project, source) = session(&[(0, 240, 60), (960, 240, 62), (1920, 240, 64)]);
        apply(
            &mut project,
            &EditorEdit::InsertSpace {
                source: source.to_string(),
                at_tick: 960,
                length_ticks: 480,
                slice: None,
            },
        );
        assert_eq!(
            spans(&project, source),
            vec![(0, 240, 60), (1440, 240, 62), (2400, 240, 64)]
        );
        assert_eq!(length_of(&project, source), BAR + 480);
    }

    #[test]
    fn slice_and_insert_cuts_what_crosses_the_space() {
        let (mut project, source) = session(&[(0, 1_440, 60), (1_920, 240, 64)]);
        apply(
            &mut project,
            &EditorEdit::InsertSpace {
                source: source.to_string(),
                at_tick: 960,
                length_ticks: 480,
                slice: Some(true),
            },
        );
        // ⚠ The long note cut at the space: its front where it was, its back after the space.
        assert_eq!(
            spans(&project, source),
            vec![(0, 960, 60), (1_440, 480, 60), (2_400, 240, 64)]
        );
    }

    #[test]
    fn delete_space_takes_the_time_out_and_closes_the_gap() {
        let (mut project, source) = session(&[(0, 1200, 60), (960, 240, 62), (1920, 240, 64)]);
        apply(
            &mut project,
            &EditorEdit::DeleteSpace {
                source: source.to_string(),
                at_tick: 960,
                length_ticks: 480,
            },
        );
        // ⚠ The long note ran 240 ticks into the space: it is that much shorter.
        assert_eq!(spans(&project, source), vec![(0, 960, 60), (1440, 240, 64)]);
        assert_eq!(length_of(&project, source), BAR - 480);
    }

    #[test]
    fn trim_keeps_only_the_time_selection() {
        let (mut project, source) = session(&[(0, 480, 60), (960, 960, 62), (3000, 240, 64)]);
        apply(
            &mut project,
            &EditorEdit::TrimNotes {
                source: source.to_string(),
                from_tick: 480,
                to_tick: 1440,
            },
        );
        assert_eq!(spans(&project, source), vec![(960, 480, 62)]);
        assert_eq!(
            length_of(&project, source),
            BAR,
            "trim keeps the pattern's length"
        );
    }

    #[test]
    fn the_new_numbers_are_written_clamped_and_drawn() {
        let (mut project, source) = session(&[(0, 240, 60)]);
        let id = notes_of(&project, source)[0].id.to_string();
        for (field, value) in [
            (NoteValueField::ReleaseVelocity, 20),
            (NoteValueField::ModX, 300),
            (NoteValueField::ModY, 30),
            (NoteValueField::Slide, 1),
            (NoteValueField::Portamento, 5),
            (NoteValueField::Group, 4),
        ] {
            apply(
                &mut project,
                &EditorEdit::SetNoteValues {
                    source: source.to_string(),
                    field,
                    values: vec![NoteValue {
                        note: id.clone(),
                        value,
                    }],
                },
            );
        }
        let drawn = EditorNote::from(&notes_of(&project, source)[0]);
        assert_eq!(drawn.release_velocity, Some(20));
        assert_eq!(drawn.mod_x, Some(127), "past the top asked for the top");
        assert_eq!(drawn.mod_y, Some(30));
        assert_eq!(drawn.slide, Some(true));
        assert_eq!(drawn.portamento, Some(true));
        assert_eq!(drawn.group, Some(4));

        // ⚠ A plain note says none of it.
        let plain = EditorNote::from(&ops::note(AuthorId::nil(), 0, 240, 60, 100));
        assert_eq!(
            (
                plain.release_velocity,
                plain.slide,
                plain.mod_x,
                plain.group
            ),
            (None, None, None, None)
        );
    }

    #[test]
    fn a_copied_group_is_a_new_group_and_a_paste_keeps_the_expression() {
        let (mut project, source) = session(&[(0, 240, 60), (240, 240, 62)]);
        let ids: Vec<String> = notes_of(&project, source)
            .iter()
            .map(|note| note.id.to_string())
            .collect();
        apply(
            &mut project,
            &EditorEdit::SetNoteValues {
                source: source.to_string(),
                field: NoteValueField::Group,
                values: ids
                    .iter()
                    .map(|note| NoteValue {
                        note: note.clone(),
                        value: 1,
                    })
                    .collect(),
            },
        );
        apply(
            &mut project,
            &EditorEdit::DuplicateNotes {
                source: source.to_string(),
                notes: ids.clone(),
                offset_ticks: 960,
                pitches: None,
            },
        );
        let groups: Vec<u32> = notes_of(&project, source)
            .iter()
            .map(|note| note.group)
            .collect();
        assert_eq!(groups, vec![1, 1, 2, 2], "the copies are one new group");

        apply(
            &mut project,
            &EditorEdit::PlaceNotes {
                source: source.to_string(),
                notes: vec![PlacedNote {
                    start_tick: 3000,
                    length_ticks: 240,
                    pitch: 67,
                    velocity: 100,
                    chance: 100,
                    velocity_deviation: 0,
                    pan: 0,
                    fine: 0,
                    colour: 0,
                    release_velocity: Some(10),
                    slide: Some(true),
                    portamento: None,
                    mod_x: Some(50),
                    mod_y: None,
                }],
            },
        );
        let pasted = notes_of(&project, source)
            .into_iter()
            .find(|note| note.start_tick == 3000)
            .expect("the paste landed");
        assert_eq!(pasted.release_velocity, 10);
        assert!(pasted.expression.slide);
        assert_eq!(pasted.expression.mod_x, 50);
        assert_eq!(pasted.group, 0, "a paste is in no group");
    }
}
