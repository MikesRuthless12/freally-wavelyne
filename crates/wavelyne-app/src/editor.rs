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

use wavelyne_explorer::onsets;
use wavelyne_explorer::stream::Source;
use wavelyne_project::automation::{
    AutomationLane, AutomationMode, AutomationPoint, AutomationTarget,
};
use wavelyne_project::id::{ClipId, MidiSourceId, NoteId};
use wavelyne_project::op::{Edit, OpKind};
use wavelyne_project::project::{Project, Scale, ScaleKind};
use wavelyne_project::source::Note;
use wavelyne_project::transform;
use wavelyne_project::{clip::ClipContent, ops, AuthorId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::arrangement::EditError;

/// ⛔ **The most notes one view will carry.**
///
/// ⚠ A pattern is a producer's, and a hostile or generated file can hold a
/// million notes. The piano roll draws what a screen can show; sending every
/// note of a million-note pattern over the IPC bridge would freeze the window
/// before anything was drawn. ⚠ `truncated` says so out loud rather than
/// quietly showing part of a phrase.
pub const MAX_NOTES: usize = 20_000;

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
    /// Which clip was opened.
    pub clip: String,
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
    /// Ticks per quarter note, so the roll can draw a grid.
    pub ppq: u32,
    /// The session's scale, for highlighting and folding.
    pub scale: Scale,
    /// The notes, in time order.
    pub notes: Vec<EditorNote>,
    /// ⛔ **The controller lanes**, in controller order — FR-021's *CC lanes*.
    pub cc_lanes: Vec<EditorCcLane>,
    /// ⛔ Were there more notes than [`MAX_NOTES`]? ⚠ Said, never hidden.
    pub truncated: bool,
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
    /// ⛔ **Sets the session's scale.** See `Scale` — it lives on the project.
    SetScale {
        /// The tonic, 0–11.
        root: u8,
        /// Which set of intervals.
        kind: ScaleKind,
    },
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
        /// The pitch to fold about.
        axis: u8,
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
    Quantize {
        /// The grid, in ticks.
        #[ts(type = "number")]
        grid: u64,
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
    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;

    let ClipContent::Audio {
        source_id,
        source_start_frame,
        reversed,
        normalized,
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
        clip_frames: frames_between(
            project,
            found.start_tick,
            found.start_tick.saturating_add(found.length_ticks),
            session_rate,
        ),
        source_start_frame,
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
    })
}

/// How many frames sit between two ticks, at `rate`.
///
/// ⚠ `timeline::seconds_at` is the ONE place a tick becomes a time in this
/// product — the same function the playback worker calls. See `Piece`.
fn frames_between(project: &Project, from_tick: u64, to_tick: u64, rate: u32) -> u64 {
    let map = project.tempo_map();
    let ppq = project.ppq();
    let span = wavelyne_project::timeline::seconds_at(to_tick, ppq, map)
        - wavelyne_project::timeline::seconds_at(from_tick, ppq, map);
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let frames = (span.max(0.0) * f64::from(rate)) as u64;
    frames
}

/// How many points a detached stamp becomes.
///
/// ⛔ **Enough that the detached points render the same line.** A Kata's shape
/// can be bent and an automation point carries one bend per segment; sampling
/// finely enough makes the two the same curve, which is what makes *Detach*
/// safe. ⚠ 128 across a stamp is far finer than a fader can be heard moving.
const DETACH_POINTS: usize = 128;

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
        AudioEditorEdit::Reverse { clip, on } => (clip, ops::AudioClipEdit::Reversed(*on)),
        AudioEditorEdit::Normalize { clip, on } => (clip, ops::AudioClipEdit::Normalized(*on)),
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

    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;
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
    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;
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
    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    if from_tick >= to_tick {
        return Err("a silence needs a span with something in it".to_owned());
    }

    // ⚠ A point ONE tick outside the span each side, so the silence has an
    // edge rather than a slope across the rest of the clip.
    let edges = [
        (from_tick.saturating_sub(1), 1.0_f32),
        (from_tick, 0.0),
        (to_tick, 0.0),
        (to_tick.saturating_add(1), 1.0),
    ];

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
    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;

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
    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;
    let found = project
        .clip(id)
        .ok_or_else(|| "there is no such clip".to_owned())?;
    let ClipContent::Audio {
        source_id,
        source_start_frame,
        ..
    } = found.content
    else {
        return Err("that clip holds notes, not audio".to_owned());
    };
    let path = project
        .audio_source(source_id)
        .and_then(|source| source.path.clone())
        .ok_or_else(|| "that recording is not where it was".to_owned())?;

    let mut open = Source::open(PathBuf::from(&path))
        .map_err(|_| "that recording could not be read".to_owned())?;
    let channels = open.channels() as usize;
    if channels == 0 {
        return Err("that recording has no channels".to_owned());
    }
    let available = open.frames().saturating_sub(source_start_frame);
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
    /// Its identity.
    pub id: String,
    /// `audio` or `midi`.
    pub content: String,
    /// Whether the track it sits on is a drum kit.
    pub drum_kit: bool,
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
/// # Errors
/// Names what was not there, or what was asked for that cannot be drawn.
pub fn wave_window(
    project: &Project,
    source: &str,
    from_frame: u64,
    frames: u64,
    buckets: usize,
) -> Result<WaveWindow, EditError> {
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

/// ⛔ **What one clip's contents look like.**
///
/// # Errors
/// Names what was not there, in the producer's words — a clip this project does
/// not have, or one that holds audio rather than notes.
pub fn view(project: &Project, clip: &str) -> Result<EditorView, EditError> {
    let id = ClipId::parse(clip).ok_or_else(|| "that is not a clip identifier".to_owned())?;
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

    let ordered = pattern.notes_in_time_order();
    let truncated = ordered.len() > MAX_NOTES;
    let notes = ordered
        .iter()
        .take(MAX_NOTES)
        .map(|note| EditorNote {
            id: note.id.to_string(),
            start_tick: note.start_tick,
            length_ticks: note.length_ticks,
            pitch: note.pitch,
            velocity: note.velocity,
        })
        .collect();

    Ok(EditorView {
        clip: id.to_string(),
        source_id: source_id.to_string(),
        name: found.name.clone(),
        length_ticks: pattern.length_ticks,
        window_start_tick: found.content_offset_ticks,
        window_length_ticks: found.length_ticks,
        looping: found.loop_enabled,
        ppq: project.ppq(),
        scale: project.settings().scale,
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
        track: found.track_id.to_string(),
        drum_kit: track.drum_kit,
        drum_lanes: track
            .drum_lanes
            .iter()
            .map(|lane| EditorDrumLane {
                pitch: lane.pitch,
                name: lane.name.clone(),
                muted: lane.muted,
                choke_group: lane.choke_group,
            })
            .collect(),
        automation: track.automation.clone(),
        // ⛔ **Resolved through the engine's own function.** See
        // `EditorView::resolved`.
        resolved: track
            .automation
            .iter()
            .map(|lane| resolve_lane(project, lane, found.start_tick, found.length_ticks))
            .collect(),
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
    })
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
                        fresh.pitch.min(127),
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
            let pattern = project
                .midi_source(id)
                .ok_or_else(|| "there is no such pattern".to_owned())?;

            // ⚠ An EMPTY selection means the whole pattern. A producer who
            // presses Quantize with nothing selected means "this phrase", and a
            // refusal there is a refusal for the commonest case.
            let wanted: Vec<Note> = if notes.is_empty() {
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
            // ⛔ Sorted, so a transform that reads its neighbours — legato —
            // sees the phrase in the order it is played rather than in whatever
            // order a map iterated.
            let mut wanted = wanted;
            wanted.sort_by_key(|note| (note.start_tick, note.pitch));

            let made = match transform {
                NoteTransform::Invert { axis } => transform::invert(&wanted, *axis),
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
                    strength,
                    swing,
                } => {
                    if *grid == 0 {
                        return Err("a quantize needs a grid".to_owned());
                    }
                    if !strength.is_finite() || !swing.is_finite() {
                        return Err("a quantize needs real numbers".to_owned());
                    }
                    transform::quantize(&wanted, *grid, *strength, *swing)
                }
                NoteTransform::Humanize {
                    timing,
                    velocity,
                    seed,
                } => transform::humanize(&wanted, *timing, *velocity, u64::from(*seed)),
                NoteTransform::ToScale => {
                    transform::transpose_to_scale(&wanted, &project.settings().scale)
                }
            };

            Ok(ops::write_notes(id, made))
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
        } => Ok(ops::set_drum_lane(
            track_id(project, track)?,
            wavelyne_project::track::DrumLane {
                pitch: *pitch,
                name: name.clone(),
                muted: *muted,
                choke_group: *choke_group,
            },
        )),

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
            Ok(ops::move_notes(id, &landings))
        }

        EditorEdit::TransposeNotes { source, pitches } => {
            let id = pattern_id(source)?;
            let wanted = pitches
                .iter()
                .map(|moved| Ok((note_id(&moved.note)?, moved.pitch.min(127))))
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
    }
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
