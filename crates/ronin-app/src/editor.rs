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

use ronin_project::id::{ClipId, MidiSourceId, NoteId};
use ronin_project::op::{Edit, OpKind};
use ronin_project::project::{Project, Scale, ScaleKind};
use ronin_project::source::Note;
use ronin_project::{clip::ClipContent, ops, AuthorId};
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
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
}

/// ⛔ **Every gesture that changes what is inside a clip.**
///
/// ⚠ One enum, mirroring `ArrangementEdit`, so the front end has one door per
/// surface rather than one command per verb — and every arm is **one operation
/// and one undo press**, as FR-021 requires of every item in its list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum EditorEdit {
    /// Draws notes. ⚠ Several at once, so a chord is one press of undo.
    AddNotes {
        /// Which pattern they go in.
        source: String,
        /// The notes to add.
        notes: Vec<NewNote>,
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

/// ⛔ **Every gesture the audio clip editor makes.**
///
/// ⚠ The variants are verbs without a shared `Set` prefix, because the serde
/// tag is `do` — `do: "setGainPoints"` says "set" twice and the tag is already
/// the verb.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "do", rename_all = "camelCase")]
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
        source_start_frame,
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
    })
}

/// ⛔ **Turns one audio-editor edit into one gesture.**
///
/// # Errors
/// Names what was not there, in the producer's words.
pub fn audio_gesture(
    project: &Project,
    edit: &AudioEditorEdit,
) -> Result<(OpKind, Vec<Edit>), EditError> {
    let (clip, change) = match edit {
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
                    .map(|point| ronin_project::clip::GainPoint {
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
                    .map(|point| ronin_project::source::CcPoint {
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
            let settings = ronin_project::project::ProjectSettings {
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
