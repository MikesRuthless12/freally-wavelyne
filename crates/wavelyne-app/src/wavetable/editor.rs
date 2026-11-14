//! ⛔⛔ **The wavetable editor's sessions** — TASK-663's editor (`tables::editor::TableEditor`),
//! driven by Wavelyne Wavetable's face (TASK-674).
//!
//! - **Opened** ([`open`]) on the table an oscillator plays now — the factory's or its own
//!   file's, read from the table's fullest level at the editor's frame size — with the patch's
//!   recipe for it (`TBLS`), so a table made here opens as it was made.
//! - **Every command** ([`apply`]) crosses the seam as the editor's own serialisable `Command`;
//!   a refused one changes nothing and answers its key (`wavetableEditor.errors|formula|import|
//!   image.<key>`), which the face says in the producer's language.
//! - **Audio and pictures** come in through the system's dialog, decoded by the app
//!   ([`import_audio`], [`import_image`]).
//! - **Kept** ([`save_gesture`]): the table written as a `.wav` beside the app's renders, put on
//!   the oscillator's own table slot and chosen (*From File*), its recipe in the patch — one undo
//!   step — so the synth plays it exactly as edited (the slot builds it by the editor's own path).
//!
//! ⚠ A session lives in the app while the face has it open, one per device and oscillator; it
//! is the editor's own undo, apart from the project's (which takes the kept table as one step).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::wavetable::engine::params::osc;
use wavelyne_dsp::devices::wavetable::engine::state::PatchState;
use wavelyne_dsp::devices::wavetable::engine::table::edit::Frames;
use wavelyne_dsp::devices::wavetable::engine::table::{Wavetable, FRAME};
use wavelyne_dsp::devices::wavetable::engine::OSCILLATORS;
use wavelyne_dsp::devices::wavetable::tables::editor::{Command, ImportBy, TableEditor};
use wavelyne_dsp::devices::wavetable::SAMPLE_SLOTS;
use wavelyne_dsp::sample::SampleData;
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::project::Project;

use super::patch::patch_of;
use super::{controls_of, found};

/// How many points each frame of the strip is drawn with.
pub const STRIP_POINTS: usize = 48;
/// How many points the frame being edited is drawn with.
pub const FRAME_POINTS: usize = 512;
/// How many harmonics the face draws and edits.
pub const HARMONICS: usize = 64;
/// The most frames an import makes.
pub const IMPORT_FRAMES: u16 = 256;
/// The widest picture the editor reads, in pixels (one frame's samples).
const IMAGE_COLUMNS: usize = FRAME;
/// The tallest, in pixels (the most frames).
const IMAGE_ROWS: usize = 256;

/// ⛔ **The table being edited, as the face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TableEditorView {
    /// Which oscillator, `0 ..= 2`.
    pub oscillator: u8,
    /// How many frames.
    pub frames: u32,
    /// Which are keyframes.
    pub keys: Vec<u16>,
    /// The frame the face is on.
    pub frame: u16,
    /// That frame's samples, [`FRAME_POINTS`] of them, `-1 ..= 1` (louder if it is).
    pub samples: Vec<f32>,
    /// Every frame at [`STRIP_POINTS`] points, frame after frame — the strip of frames.
    pub strip: Vec<f32>,
    /// The frame's first [`HARMONICS`] harmonics' magnitudes (the fundamental first).
    pub magnitudes: Vec<f32>,
    /// Their phases, radians.
    pub phases: Vec<f32>,
    /// Whether there is anything to undo.
    pub can_undo: bool,
    /// And to redo.
    pub can_redo: bool,
    /// The formula the table was last filled by, if it was.
    pub formula: Option<String>,
}

/// The open sessions, by device and oscillator.
type Sessions = Mutex<HashMap<(DeviceId, usize), TableEditor>>;

fn sessions() -> &'static Sessions {
    static SESSIONS: OnceLock<Sessions> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// An oscillator's place, checked.
fn oscillator(index: usize) -> Result<usize, String> {
    if index < OSCILLATORS {
        Ok(index)
    } else {
        Err("Wavelyne Wavetable has three oscillators".to_owned())
    }
}

/// `points` of `samples`, evenly.
fn thinned(samples: &[f32], points: usize) -> Vec<f32> {
    if samples.is_empty() {
        return vec![0.0; points];
    }
    (0..points)
        .map(|at| samples[(at * samples.len() / points).min(samples.len() - 1)])
        .collect()
}

/// ⛔ The view of `editor` on frame `frame` (held to the table).
fn view_of(editor: &mut TableEditor, oscillator: usize, frame: usize) -> TableEditorView {
    let count = editor.frames().count();
    let frame = frame.min(count.saturating_sub(1));
    let samples = editor
        .frames()
        .frame(frame)
        .map(|samples| thinned(samples, FRAME_POINTS))
        .unwrap_or_default();
    let strip = (0..count)
        .flat_map(|at| {
            editor
                .frames()
                .frame(at)
                .map(|samples| thinned(samples, STRIP_POINTS))
                .unwrap_or_default()
        })
        .collect();
    let bins = editor.bins(frame).unwrap_or_default();
    #[allow(clippy::cast_possible_truncation)]
    let narrow = |values: &[f64]| -> Vec<f32> {
        values
            .iter()
            .take(HARMONICS)
            .map(|value| *value as f32)
            .collect()
    };
    let (can_undo, can_redo) = editor.history();
    let recipe = editor.recipe();
    TableEditorView {
        oscillator: u8::try_from(oscillator).unwrap_or(0),
        frames: u32::try_from(count).unwrap_or(0),
        keys: recipe.keys,
        frame: u16::try_from(frame).unwrap_or(0),
        samples,
        strip,
        magnitudes: narrow(&bins.magnitude),
        phases: narrow(&bins.phase),
        can_undo,
        can_redo,
        formula: recipe.formula.map(|formula| formula.text),
    }
}

/// ⛔ A built table's frames at the editor's size: its fullest level (sixteen samples a harmonic)
/// read every fourth sample — exact, its harmonics all below the editor's own Nyquist.
fn frames_of(table: &Wavetable) -> Option<Frames> {
    let level = table.level(0)?;
    let frames: Vec<Vec<f64>> = (0..table.frames())
        .map(|frame| {
            let samples = level.frame(frame);
            (0..FRAME)
                .map(|at| {
                    samples
                        .get(at * samples.len() / FRAME)
                        .map_or(0.0, |value| f64::from(*value))
                })
                .collect()
        })
        .collect();
    Frames::from_frames(&frames).ok()
}

/// The table slot of `oscillator`.
fn table_slot(oscillator: usize) -> Option<usize> {
    let id = format!("osc{}_table", oscillator + 1);
    SAMPLE_SLOTS.iter().position(|slot| slot.id == id)
}

/// ⛔ The table `oscillator` plays now, at the editor's frame size — or one silent frame when it
/// plays none (*From File* with nothing on the slot).
fn current_frames(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator: usize,
) -> Frames {
    let built = super::view::table(project, track, device, oscillator, 0, 8)
        .ok()
        .filter(|view| view.frames > 0)
        .and_then(|_| {
            let (_, held) = found(project, track, device).ok()?;
            let params = controls_of(held);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let selector = params
                .get(osc::index(oscillator, osc::TABLE))
                .map_or(1, |value| value.round().max(0.0) as usize);
            if selector == 0 {
                let slot = table_slot(oscillator)?;
                let sample = crate::samples::decoded_slots(project, held)
                    .get(slot)
                    .cloned()
                    .flatten()?;
                wavelyne_dsp::devices::wavetable::tables::from_file(&sample)
                    .as_ref()
                    .and_then(frames_of)
            } else {
                wavelyne_dsp::devices::wavetable::tables::factory()
                    .tables
                    .get(selector - 1)
                    .and_then(|table| frames_of(table))
            }
        });
    built.unwrap_or_else(|| Frames::silent(1))
}

/// ⛔⛔ **The editor opened on oscillator `oscillator`'s table** — the session already open kept
/// (its undo with it), else a new one on the table it plays now and its recipe.
///
/// # Errors
/// No such track, device or oscillator, or a patch that does not read.
pub fn open(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator_index: usize,
    frame: usize,
) -> Result<TableEditorView, String> {
    let at = oscillator(oscillator_index)?;
    let (_, held) = found(project, track, device)?;
    let mut open = sessions().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(editor) = open.get_mut(&(device, at)) {
        return Ok(view_of(editor, at, frame));
    }
    drop(open);
    let patch = patch_of(held)?;
    let frames = current_frames(project, track, device, at);
    let mut editor = match &patch.tables.recipes[at] {
        Some(recipe) => TableEditor::reopen(frames, recipe),
        None => TableEditor::new(frames),
    };
    let view = view_of(&mut editor, at, frame);
    sessions()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert((device, at), editor);
    Ok(view)
}

/// ⛔ The session `device`'s `oscillator` has open, to work on.
fn with_session<T>(
    device: DeviceId,
    oscillator_index: usize,
    work: impl FnOnce(&mut TableEditor, usize) -> Result<T, String>,
) -> Result<T, String> {
    let at = oscillator(oscillator_index)?;
    let mut open = sessions().lock().unwrap_or_else(PoisonError::into_inner);
    let editor = open
        .get_mut(&(device, at))
        .ok_or_else(|| "wavetableEditor.closed".to_owned())?;
    work(editor, at)
}

/// ⛔⛔ **A command to an open editor** — its view after, or the refusal's key
/// (`wavetableEditor.<area>.<key>`), the table then as it was.
///
/// # Errors
/// The refusal's key, or `wavetableEditor.closed` for an editor not open.
pub fn apply(
    device: DeviceId,
    oscillator_index: usize,
    command: Command,
    frame: usize,
) -> Result<TableEditorView, String> {
    with_session(device, oscillator_index, |editor, at| {
        editor.apply(command).map_err(|error| error.key())?;
        Ok(view_of(editor, at, frame))
    })
}

/// ⛔ The editor's view on another frame.
///
/// # Errors
/// `wavetableEditor.closed` for an editor not open.
pub fn show(
    device: DeviceId,
    oscillator_index: usize,
    frame: usize,
) -> Result<TableEditorView, String> {
    with_session(device, oscillator_index, |editor, at| {
        Ok(view_of(editor, at, frame))
    })
}

/// ⛔ **Audio into an open editor**, cut by `method`, at most [`IMPORT_FRAMES`] frames.
///
/// # Errors
/// The refusal's key.
pub fn import_audio(
    device: DeviceId,
    oscillator_index: usize,
    sample: &SampleData,
    method: ImportBy,
) -> Result<TableEditorView, String> {
    with_session(device, oscillator_index, |editor, at| {
        editor
            .import_audio(sample, method, IMPORT_FRAMES)
            .map_err(|error| error.key())?;
        Ok(view_of(editor, at, 0))
    })
}

/// ⛔ **A picture into an open editor** — its rows the frames, read as waveforms or as spectra.
///
/// # Errors
/// The refusal's key, or the picture's own refusal in words.
pub fn import_image(
    device: DeviceId,
    oscillator_index: usize,
    png: &[u8],
    spectrum: bool,
) -> Result<TableEditorView, String> {
    let (pixels, width, height) =
        wavelyne_dsp::devices::wavetable::spectral::luminance(png, IMAGE_COLUMNS, IMAGE_ROWS)
            .map_err(|error| error.to_string())?;
    with_session(device, oscillator_index, |editor, at| {
        editor
            .import_image(&pixels, width, height, spectrum)
            .map_err(|error| error.key())?;
        Ok(view_of(editor, at, 0))
    })
}

/// ⛔ An open editor let go (its undo with it). ⚠ Nothing is kept that was not saved.
pub fn close(device: DeviceId, oscillator_index: usize) {
    if let Ok(at) = oscillator(oscillator_index) {
        sessions()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(device, at));
    }
}

/// The folder kept tables are written into, beside the app's renders.
#[must_use]
pub fn tables_dir() -> Option<PathBuf> {
    crate::store::sub_dir("Wavetables")
}

/// ⛔ **The table an open editor holds, written out** as a `.wav` in the common layout, into
/// [`tables_dir`] — and its recipe, for the patch. Off the session lock: it writes a file.
///
/// # Errors
/// An editor not open, or a file that could not be written.
pub fn export(
    device: DeviceId,
    oscillator_index: usize,
    name: &str,
) -> Result<
    (
        PathBuf,
        wavelyne_dsp::devices::wavetable::engine::state::Recipe,
    ),
    String,
> {
    let (bytes, recipe) = with_session(device, oscillator_index, |editor, _| {
        Ok((editor.export_wav(), editor.recipe()))
    })?;
    let folder = tables_dir().ok_or_else(|| "there is nowhere to write".to_owned())?;
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let stem: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(48)
        .collect();
    let stem = if stem.trim().is_empty() {
        "Table".to_owned()
    } else {
        stem.trim().to_owned()
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let path = folder.join(format!("{stem} {stamp}.wav"));
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    Ok((path, recipe))
}

/// ⛔⛔ **A kept table onto its oscillator — one undo step**: the file on the oscillator's table
/// slot, the oscillator's *Table* on *From File*, and the recipe in the patch, so the editor
/// opens it again as it was made.
///
/// # Errors
/// No such track, device or oscillator, or a patch that does not read.
pub fn save_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator_index: usize,
    file: crate::samples::Prepared,
    recipe: wavelyne_dsp::devices::wavetable::engine::state::Recipe,
) -> Result<Gesture, String> {
    let at = oscillator(oscillator_index)?;
    let slot = table_slot(at).ok_or_else(|| "that oscillator has no table slot".to_owned())?;
    let (_, mut edits) = crate::samples::assign_gesture(project, track, device, slot, vec![file])?;
    let (held_track, held) = found(project, track, device)?;
    let mut patch: PatchState = patch_of(held)?;
    patch.tables.recipes[at] = Some(recipe);
    let bytes = patch.encode();
    edits.push(
        wavelyne_project::chain::set_device_state(held_track, device, bytes)
            .ok_or_else(|| "the synth's patch data is full".to_owned())?,
    );
    if let Some((_, more)) =
        crate::panel::set_param(held_track, device, osc::index(at, osc::TABLE), 0.0)
    {
        edits.extend(more);
    }
    Ok((OpKind::EditDeviceParam, edits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::wavetable::engine::table::factory;

    /// ⛔ A factory table opens in the editor as its own samples: the Basic Shapes' first frame
    /// (a sine) holds one harmonic, and the frame count is the table's.
    #[test]
    fn a_factory_table_opens_as_itself() {
        let index = factory::NAMES
            .iter()
            .position(|name| *name == "Basic Shapes")
            .expect("Basic Shapes");
        let table = &wavelyne_dsp::devices::wavetable::tables::factory().tables[index];
        let frames = frames_of(table).expect("frames");
        assert_eq!(frames.count(), table.frames());
        let mut editor = TableEditor::new(frames);
        let view = view_of(&mut editor, 0, 0);
        assert_eq!(view.samples.len(), FRAME_POINTS);
        assert_eq!(view.strip.len(), table.frames() * STRIP_POINTS);
        let fundamental = view.magnitudes[0];
        assert!(fundamental > 0.5, "{fundamental}");
        assert!(view.magnitudes[1..].iter().all(|m| *m < fundamental * 0.01));
    }

    /// ⛔ A refused command answers its key and leaves the table as it was; a good one is
    /// undoable.
    #[test]
    fn a_refused_command_says_its_key_and_changes_nothing() {
        let device = DeviceId::new();
        sessions()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((device, 1), TableEditor::new(Frames::silent(2)));
        let refused = apply(
            device,
            1,
            Command::Formula {
                text: "sin(".to_owned(),
                harmonics: false,
                frame: None,
            },
            0,
        );
        let key = refused.expect_err("a formula cut short is refused");
        assert!(key.starts_with("wavetableEditor.formula."), "{key}");
        let made = apply(
            device,
            1,
            Command::Formula {
                text: "sin(2*pi*x)".to_owned(),
                harmonics: false,
                frame: None,
            },
            1,
        )
        .expect("a sine");
        assert!(made.can_undo);
        assert_eq!(made.formula.as_deref(), Some("sin(2*pi*x)"));
        assert!(made.samples.iter().any(|v| *v > 0.9));
        close(device, 1);
        assert_eq!(show(device, 1, 0), Err("wavetableEditor.closed".to_owned()));
    }
}
