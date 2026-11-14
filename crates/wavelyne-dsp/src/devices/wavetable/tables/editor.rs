//! ⛔⛔ **The wavetable editor's commands** (TASK-663) — what the app calls, off the audio
//! thread, for the face (TASK-674) to drive.
//!
//! ▶ A [`TableEditor`] holds one oscillator's table being edited ([`Frames`]), this crate's FFT
//! and a bounded undo history. The face sends it a [`Command`] (serialisable, so it crosses the
//! app's seam as it is) and reads back what it draws: a frame's samples, its harmonics
//! ([`TableEditor::bins`]). Audio, a producer's own table file and an image come in through their
//! own methods (they bring data a command does not carry). When the producer is done:
//!
//! 1. [`TableEditor::export_wav`] — the table as a `.wav` in the common layout, which the app
//!    writes into the project and loads into the oscillator's slot (`StockDevice::load_sample`),
//!    so it plays exactly as edited (the slot builds it by the same path, [`Frames::build`]);
//! 2. [`TableEditor::recipe`] — the formula or drawing, the keyframes and the morph, for the
//!    patch's `TBLS` section, so the editor opens it again as it was made.

use serde::{Deserialize, Serialize};

use wavelyne_wavetable::state::{Drawing, FormulaText, Recipe};
use wavelyne_wavetable::table::edit::draw::{
    self, Grid, Mirror, Node, Path, Segment, Stroke, Tool,
};
use wavelyne_wavetable::table::edit::formula::{self, Domain, Formula, FormulaError};
use wavelyne_wavetable::table::edit::image::{self, ImageError, ImageMode};
use wavelyne_wavetable::table::edit::import::{ImportError, Method};
use wavelyne_wavetable::table::edit::morph::{self, Morph};
use wavelyne_wavetable::table::edit::process::{self, Process, WithOther};
use wavelyne_wavetable::table::edit::spectrum::{self, Bins};
use wavelyne_wavetable::table::edit::{wav, EditError, Frames, SortKey, Target};
use wavelyne_wavetable::table::{Wavetable, MAX_FRAMES};

use super::{import, Fft};
use crate::sample::SampleData;

/// ⛔ The most memory the undo history keeps, in bytes (a full table is 2 MiB).
pub const UNDO_BYTES: usize = 32 << 20;

/// ⛔ Why a command was refused. The table is left as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorError {
    /// An edit the table cannot take.
    Edit(EditError),
    /// A formula that could not be read.
    Formula(FormulaError),
    /// Audio that could not become a table.
    Import(ImportError),
    /// An image that could not.
    Image(ImageError),
    /// Nothing to undo, redo or paste.
    Nothing,
}

impl EditorError {
    /// ⛔ The key the face says it by: `wavetableEditor.<area>.<key>`.
    #[must_use]
    pub fn key(self) -> String {
        match self {
            Self::Edit(error) => format!("wavetableEditor.errors.{}", error.key()),
            Self::Formula(error) => format!("wavetableEditor.formula.{}", error.key()),
            Self::Import(error) => format!("wavetableEditor.import.{}", error.key()),
            Self::Image(ImageError::BadSize) => "wavetableEditor.image.badSize".to_owned(),
            Self::Image(ImageError::WrongLength) => "wavetableEditor.image.wrongLength".to_owned(),
            Self::Nothing => "wavetableEditor.errors.nothing".to_owned(),
        }
    }
}

impl From<EditError> for EditorError {
    fn from(error: EditError) -> Self {
        Self::Edit(error)
    }
}

impl From<FormulaError> for EditorError {
    fn from(error: FormulaError) -> Self {
        Self::Formula(error)
    }
}

impl From<ImportError> for EditorError {
    fn from(error: ImportError) -> Self {
        Self::Import(error)
    }
}

impl From<ImageError> for EditorError {
    fn from(error: ImageError) -> Self {
        Self::Image(error)
    }
}

/// A frame index from the seam.
fn at(frame: u16) -> usize {
    usize::from(frame)
}

/// One frame, or every frame when `None`.
fn target(frame: Option<u16>) -> Target {
    frame.map_or(Target::Whole, |frame| Target::Frame(at(frame)))
}

// ── The seam's own copies of the engine's choices (the engine has no serde) ─────────────────

/// What frames are sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortBy {
    /// The spectral centroid.
    Brightness,
    /// The RMS.
    Loudness,
    /// The fundamental's share.
    Fundamental,
    /// How many partials.
    Richness,
}

impl From<SortBy> for SortKey {
    fn from(by: SortBy) -> Self {
        match by {
            SortBy::Brightness => Self::Brightness,
            SortBy::Loudness => Self::Loudness,
            SortBy::Fundamental => Self::Fundamental,
            SortBy::Richness => Self::Richness,
        }
    }
}

/// How frames between keyframes are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MorphBy {
    /// The samples mixed.
    Crossfade,
    /// Magnitudes and phases moved.
    Spectral,
    /// The same, the fundamental's phase zeroed first.
    Aligned,
    /// Magnitudes only.
    Magnitudes,
    /// A wipe up the spectrum.
    Harmonic,
}

impl From<MorphBy> for Morph {
    fn from(by: MorphBy) -> Self {
        match by {
            MorphBy::Crossfade => Self::Crossfade,
            MorphBy::Spectral => Self::Spectral,
            MorphBy::Aligned => Self::Aligned,
            MorphBy::Magnitudes => Self::Magnitudes,
            MorphBy::Harmonic => Self::Harmonic,
        }
    }
}

/// How a drawing is mirrored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MirrorBy {
    /// As drawn.
    #[default]
    None,
    /// An even shape.
    Mirrored,
    /// An odd shape.
    Inverted,
}

impl From<MirrorBy> for Mirror {
    fn from(by: MirrorBy) -> Self {
        match by {
            MirrorBy::None => Self::None,
            MirrorBy::Mirrored => Self::Mirrored,
            MirrorBy::Inverted => Self::Inverted,
        }
    }
}

/// A drawn segment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SegmentBy {
    /// A line or a curve.
    #[default]
    Line,
    /// A step.
    Hold,
    /// An S-curve.
    Smooth,
}

impl From<SegmentBy> for Segment {
    fn from(by: SegmentBy) -> Self {
        match by {
            SegmentBy::Line => Self::Line,
            SegmentBy::Hold => Self::Hold,
            SegmentBy::Smooth => Self::Smooth,
        }
    }
}

/// One drawn point.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    /// Where in the cycle.
    pub x: f64,
    /// Its level.
    pub y: f64,
    /// The bend of the segment after it.
    #[serde(default)]
    pub curve: f64,
    /// The segment after it.
    #[serde(default)]
    pub segment: SegmentBy,
}

/// A grid tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolBy {
    /// Flat.
    Flat,
    /// A sine.
    Sine,
    /// A half sine.
    HalfSine,
    /// A rising quarter sine.
    QuarterRise,
    /// A falling quarter sine.
    QuarterFall,
    /// A rising slope.
    SlopeUp,
    /// A falling slope.
    SlopeDown,
    /// Noise.
    Noise,
}

impl From<ToolBy> for Tool {
    fn from(by: ToolBy) -> Self {
        match by {
            ToolBy::Flat => Self::Flat,
            ToolBy::Sine => Self::Sine,
            ToolBy::HalfSine => Self::HalfSine,
            ToolBy::QuarterRise => Self::QuarterRise,
            ToolBy::QuarterFall => Self::QuarterFall,
            ToolBy::SlopeUp => Self::SlopeUp,
            ToolBy::SlopeDown => Self::SlopeDown,
            ToolBy::Noise => Self::Noise,
        }
    }
}

/// One harmonic edited.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HarmonicEdit {
    /// Which (1 = the fundamental).
    pub harmonic: u16,
    /// Its new magnitude, if it changes.
    #[serde(default)]
    pub magnitude: Option<f64>,
    /// Its new phase in radians, if it changes.
    #[serde(default)]
    pub phase: Option<f64>,
}

/// A process ([`Process`]), as the seam carries it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[allow(missing_docs)]
pub enum ProcessBy {
    NormaliseEach,
    NormaliseTogether,
    RemoveDc,
    Reverse,
    Invert,
    ZeroCrossing,
    FadeEdges { width: f64 },
    SmoothWrap { width: f64 },
    LowPass { keep: u16 },
    ReduceRate { factor: u16 },
    RemoveFundamental,
    RemoveBelow { harmonic: u16 },
    ZeroPhasesBelow { harmonic: u16 },
    HalveFrames,
    DoubleFrames,
    PulseWidth { frames: u16 },
    CopySpectrum { from: u16 },
    CopyPhases { from: u16 },
    BlurPartials { radius: u16 },
    BlurFrames { radius: u16 },
    BlurPhases { radius: u16 },
    BlurPhaseFrames { radius: u16 },
}

impl From<ProcessBy> for Process {
    fn from(by: ProcessBy) -> Self {
        match by {
            ProcessBy::NormaliseEach => Self::NormaliseEach,
            ProcessBy::NormaliseTogether => Self::NormaliseTogether,
            ProcessBy::RemoveDc => Self::RemoveDc,
            ProcessBy::Reverse => Self::Reverse,
            ProcessBy::Invert => Self::Invert,
            ProcessBy::ZeroCrossing => Self::ZeroCrossing,
            ProcessBy::FadeEdges { width } => Self::FadeEdges { width },
            ProcessBy::SmoothWrap { width } => Self::SmoothWrap { width },
            ProcessBy::LowPass { keep } => Self::LowPass { keep: at(keep) },
            ProcessBy::ReduceRate { factor } => Self::ReduceRate { factor: at(factor) },
            ProcessBy::RemoveFundamental => Self::RemoveFundamental,
            ProcessBy::RemoveBelow { harmonic } => Self::RemoveBelow {
                harmonic: at(harmonic),
            },
            ProcessBy::ZeroPhasesBelow { harmonic } => Self::ZeroPhasesBelow {
                harmonic: at(harmonic),
            },
            ProcessBy::HalveFrames => Self::HalveFrames,
            ProcessBy::DoubleFrames => Self::DoubleFrames,
            ProcessBy::PulseWidth { frames } => Self::PulseWidth { frames: at(frames) },
            ProcessBy::CopySpectrum { from } => Self::CopySpectrum { from: at(from) },
            ProcessBy::CopyPhases { from } => Self::CopyPhases { from: at(from) },
            ProcessBy::BlurPartials { radius } => Self::BlurPartials { radius: at(radius) },
            ProcessBy::BlurFrames { radius } => Self::BlurFrames { radius: at(radius) },
            ProcessBy::BlurPhases { radius } => Self::BlurPhases { radius: at(radius) },
            ProcessBy::BlurPhaseFrames { radius } => Self::BlurPhaseFrames { radius: at(radius) },
        }
    }
}

/// How audio becomes a table ([`Method`]), as the seam carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ImportBy {
    /// One detected cycle a frame.
    Cycles,
    /// One cycle a frame at the median period.
    Average,
    /// Four cycles a frame, resynthesised.
    Resynthesis,
    /// A window's spectrum a frame.
    Spectral,
    /// A constant frame size.
    Size {
        /// Samples a frame.
        samples: u32,
    },
    /// The whole file one cycle.
    SingleCycle,
}

impl From<ImportBy> for Method {
    fn from(by: ImportBy) -> Self {
        match by {
            ImportBy::Cycles => Self::Cycles,
            ImportBy::Average => Self::Average,
            ImportBy::Resynthesis => Self::Resynthesis,
            ImportBy::Spectral => Self::Spectral,
            ImportBy::Size { samples } => {
                Self::Size(usize::try_from(samples).unwrap_or(usize::MAX))
            }
            ImportBy::SingleCycle => Self::SingleCycle,
        }
    }
}

/// ⛔⛔ **A command to the editor.** Every frame number counts from 0; `frame: None` means the
/// whole table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    /// A new table of `frames` silent frames.
    New {
        /// How many (1 ..= 256).
        frames: u16,
    },
    /// A silent frame put in before `at` (`at` = the count appends).
    InsertFrame {
        /// Where.
        at: u16,
    },
    /// A frame copied in after itself.
    DuplicateFrame {
        /// Which.
        frame: u16,
    },
    /// A frame taken out.
    RemoveFrame {
        /// Which.
        frame: u16,
    },
    /// A frame dragged to another place.
    MoveFrame {
        /// From.
        from: u16,
        /// To.
        to: u16,
    },
    /// A frame copied to the editor's clipboard.
    CopyFrame {
        /// Which.
        frame: u16,
    },
    /// The clipboard's frame written over a frame.
    PasteFrame {
        /// Which.
        frame: u16,
    },
    /// The table played backwards.
    ReverseTable,
    /// The frames in a seeded random order.
    ShuffleFrames {
        /// The seed.
        seed: u64,
    },
    /// The frames sorted by a spectral property.
    SortFrames {
        /// By what.
        by: SortBy,
        /// Largest first.
        #[serde(default)]
        descending: bool,
    },
    /// A frame made a keyframe, or not.
    SetKey {
        /// Which.
        frame: u16,
        /// Whether.
        key: bool,
    },
    /// The keyframes spread over a table of `frames`.
    SpreadKeys {
        /// How many frames.
        frames: u16,
    },
    /// The frames between keyframes filled.
    Morph {
        /// How.
        by: MorphBy,
    },
    /// Only the keyframes kept.
    RemoveMorph,
    /// A frame drawn from points.
    Draw {
        /// Which.
        frame: u16,
        /// The points.
        points: Vec<Point>,
        /// Mirrored.
        #[serde(default)]
        mirror: MirrorBy,
    },
    /// A grid tool's stroke.
    Paint {
        /// Which frame.
        frame: u16,
        /// From, `0 ..= 1`.
        from: f64,
        /// To, `0 ..= 1`.
        to: f64,
        /// The tool.
        tool: ToolBy,
        /// The height, `−1 ..= 1`.
        height: f64,
        /// A grid's columns and rows to snap to.
        #[serde(default)]
        grid: Option<(u16, u16)>,
        /// Mirrored.
        #[serde(default)]
        mirror: MirrorBy,
        /// The noise's seed.
        #[serde(default)]
        seed: u64,
    },
    /// A stretch moved up or down.
    Nudge {
        /// Which frame.
        frame: u16,
        /// From.
        from: f64,
        /// To.
        to: f64,
        /// By how much.
        by: f64,
    },
    /// A frame drawn freehand: its 2,048 samples.
    Freehand {
        /// Which.
        frame: u16,
        /// The samples.
        samples: Vec<f32>,
    },
    /// A formula filling a frame or the table.
    Formula {
        /// The formula.
        text: String,
        /// In harmonics rather than samples.
        #[serde(default)]
        harmonics: bool,
        /// One frame, or the whole table.
        #[serde(default)]
        frame: Option<u16>,
    },
    /// Harmonics edited.
    Harmonics {
        /// One frame, or every frame.
        #[serde(default)]
        frame: Option<u16>,
        /// The edits.
        edits: Vec<HarmonicEdit>,
    },
    /// A process.
    Process {
        /// What.
        process: ProcessBy,
        /// One frame, or every frame.
        #[serde(default)]
        frame: Option<u16>,
    },
    /// The last change taken back.
    Undo,
    /// The last change taken back, put back.
    Redo,
}

/// ⛔⛔ **One oscillator's table, being edited.**
#[derive(Debug)]
pub struct TableEditor {
    /// The table.
    frames: Frames,
    /// The crate's FFT.
    fft: Fft,
    /// Tables before each change, oldest first.
    undo: Vec<Frames>,
    /// Tables taken back, to put back.
    redo: Vec<Frames>,
    /// A copied frame.
    clipboard: Option<Vec<f32>>,
    /// The last formula run over the whole table.
    formula: Option<FormulaText>,
    /// The last drawing.
    drawing: Option<Drawing>,
    /// The last morph.
    morph: Morph,
}

impl Default for TableEditor {
    fn default() -> Self {
        Self::new(Frames::default())
    }
}

impl TableEditor {
    /// ⛔ An editor over `frames`.
    #[must_use]
    pub fn new(frames: Frames) -> Self {
        Self {
            frames,
            fft: Fft::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            clipboard: None,
            formula: None,
            drawing: None,
            morph: Morph::default(),
        }
    }

    /// ⛔ An editor opened on a table as a recipe left it: `frames` (from the oscillator's file)
    /// with the recipe's keyframes, formula, drawing and morph.
    #[must_use]
    pub fn reopen(frames: Frames, recipe: &Recipe) -> Self {
        let mut editor = Self::new(frames);
        if usize::from(recipe.frames) == editor.frames.count() {
            for index in 0..editor.frames.count() {
                let key = recipe
                    .keys
                    .contains(&u16::try_from(index).unwrap_or(u16::MAX));
                let _ = editor.frames.set_key(index, key);
            }
        }
        editor.formula.clone_from(&recipe.formula);
        editor.drawing.clone_from(&recipe.drawing);
        editor.morph = recipe.morph;
        editor
    }

    /// The table.
    #[must_use]
    pub fn frames(&self) -> &Frames {
        &self.frames
    }

    /// ⛔ A frame's harmonics, for the face to draw.
    #[must_use]
    pub fn bins(&mut self, frame: usize) -> Option<Bins> {
        let samples = self.frames.frame(frame)?.to_vec();
        Some(spectrum::analyse(&samples, &mut self.fft))
    }

    /// ⛔ The table the oscillator plays — the slot's own build.
    #[must_use]
    pub fn table(&mut self) -> Wavetable {
        self.frames.build(&mut self.fft)
    }

    /// ⛔ The table as a `.wav` in the common layout.
    #[must_use]
    pub fn export_wav(&self) -> Vec<u8> {
        wav::encode(&self.frames)
    }

    /// ⛔ The recipe for the patch's `TBLS` section.
    #[must_use]
    pub fn recipe(&self) -> Recipe {
        Recipe {
            frames: u16::try_from(self.frames.count()).unwrap_or(1),
            keys: self
                .frames
                .keys()
                .into_iter()
                .filter_map(|key| u16::try_from(key).ok())
                .collect(),
            morph: self.morph,
            formula: self.formula.clone(),
            drawing: self.drawing.clone(),
        }
    }

    /// Whether there is anything to undo, and to redo.
    #[must_use]
    pub fn history(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    /// Keep the table as it is now, to undo to; let the oldest go past [`UNDO_BYTES`].
    fn remember(&mut self) {
        self.undo.push(self.frames.clone());
        self.redo.clear();
        let size = |frames: &Frames| frames.samples().len() * 4;
        while self.undo.iter().map(size).sum::<usize>() > UNDO_BYTES && self.undo.len() > 1 {
            self.undo.remove(0);
        }
    }

    /// ⛔ Replace the table with `made`, remembered for undo.
    fn replace(&mut self, made: Frames) {
        self.remember();
        self.frames = made;
    }

    /// ⛔⛔ **Run a command.** A refused one changes nothing (the history included).
    ///
    /// # Errors
    ///
    /// [`EditorError`]: what was refused, as its key says.
    pub fn apply(&mut self, command: Command) -> Result<(), EditorError> {
        match command {
            Command::Undo => {
                let back = self.undo.pop().ok_or(EditorError::Nothing)?;
                self.redo.push(std::mem::replace(&mut self.frames, back));
                return Ok(());
            }
            Command::Redo => {
                let forward = self.redo.pop().ok_or(EditorError::Nothing)?;
                self.undo.push(std::mem::replace(&mut self.frames, forward));
                return Ok(());
            }
            Command::CopyFrame { frame } => {
                let copied = self.frames.frame(at(frame)).ok_or(EditError::NoSuchFrame)?;
                self.clipboard = Some(copied.to_vec());
                return Ok(());
            }
            _ => {}
        }
        // ⚠ Every edit is made on a copy and kept only when it succeeds.
        let mut made = self.frames.clone();
        let fft = &mut self.fft;
        match command {
            Command::Undo | Command::Redo | Command::CopyFrame { .. } => {}
            Command::New { frames } => {
                if frames == 0 || usize::from(frames) > MAX_FRAMES {
                    return Err(EditError::OutOfRange.into());
                }
                made = Frames::silent(usize::from(frames));
                self.formula = None;
                self.drawing = None;
            }
            Command::InsertFrame { at: index } => made.insert(at(index), None)?,
            Command::DuplicateFrame { frame } => made.duplicate(at(frame))?,
            Command::RemoveFrame { frame } => made.remove(at(frame))?,
            Command::MoveFrame { from, to } => made.move_frame(at(from), at(to))?,
            Command::PasteFrame { frame } => {
                let copied = self.clipboard.as_ref().ok_or(EditorError::Nothing)?;
                let values: Vec<f64> = copied.iter().map(|v| f64::from(*v)).collect();
                made.write(at(frame), &values)?;
            }
            Command::ReverseTable => made.reverse(),
            Command::ShuffleFrames { seed } => made.shuffle(seed),
            Command::SortFrames { by, descending } => made.sort(by.into(), descending, fft),
            Command::SetKey { frame, key } => made.set_key(at(frame), key)?,
            Command::SpreadKeys { frames } => made.spread_keys(usize::from(frames))?,
            Command::Morph { by } => {
                morph::fill(&mut made, by.into(), fft)?;
                self.morph = by.into();
            }
            Command::RemoveMorph => made.keep_keys()?,
            Command::Draw {
                frame,
                points,
                mirror,
            } => {
                let path = Path {
                    nodes: points
                        .iter()
                        .map(|point| Node {
                            x: point.x,
                            y: point.y,
                            curve: point.curve,
                            segment: point.segment.into(),
                        })
                        .collect(),
                };
                draw::draw(&mut made, at(frame), &path, mirror.into())?;
                self.drawing = Some(Drawing {
                    path,
                    mirror: mirror.into(),
                });
            }
            Command::Paint {
                frame,
                from,
                to,
                tool,
                height,
                grid,
                mirror,
                seed,
            } => {
                let stroke = Stroke {
                    from,
                    to,
                    tool: tool.into(),
                    height,
                    grid: grid.map(|(columns, rows)| Grid { columns, rows }),
                    mirror: mirror.into(),
                    seed,
                };
                draw::paint(&mut made, at(frame), &stroke)?;
            }
            Command::Nudge {
                frame,
                from,
                to,
                by,
            } => draw::nudge(&mut made, at(frame), from, to, by)?,
            Command::Freehand { frame, samples } => draw::freehand(&mut made, at(frame), &samples)?,
            Command::Formula {
                text,
                harmonics,
                frame,
            } => {
                let domain = if harmonics {
                    Domain::Harmonics
                } else {
                    Domain::Samples
                };
                let formula = Formula::parse(&text, domain)?;
                formula::fill(&mut made, &formula, target(frame), fft)?;
                if frame.is_none() {
                    self.formula = Some(FormulaText { domain, text });
                }
            }
            Command::Harmonics { frame, edits } => {
                let edits: Vec<(usize, Option<f64>, Option<f64>)> = edits
                    .iter()
                    .map(|edit| (usize::from(edit.harmonic), edit.magnitude, edit.phase))
                    .collect();
                spectrum::edit(&mut made, target(frame), &edits, fft)?;
            }
            Command::Process { process, frame } => {
                process::apply(&mut made, process.into(), target(frame), fft)?;
            }
        }
        self.replace(made);
        Ok(())
    }

    /// ⛔ **A process reading another oscillator's table** (`other`): its spectrum taken, or
    /// subtracted.
    ///
    /// # Errors
    ///
    /// [`EditorError::Edit`].
    pub fn apply_with(
        &mut self,
        other: &Frames,
        take: bool,
        frame: Option<u16>,
    ) -> Result<(), EditorError> {
        let mut made = self.frames.clone();
        let process = if take {
            WithOther::TakeSpectrum
        } else {
            WithOther::SubtractSpectrum
        };
        process::with_other(&mut made, other, process, target(frame), &mut self.fft)?;
        self.replace(made);
        Ok(())
    }

    /// ⛔ **Audio into the table** — a decoded file (or a sample from the oscillator's sample
    /// mode) cut by `method`, at most `wanted` frames.
    ///
    /// # Errors
    ///
    /// [`EditorError::Import`].
    pub fn import_audio(
        &mut self,
        sample: &SampleData,
        method: ImportBy,
        wanted: u16,
    ) -> Result<(), EditorError> {
        let made = import::from_sample(sample, method.into(), usize::from(wanted))?;
        self.replace(made);
        self.formula = None;
        self.drawing = None;
        Ok(())
    }

    /// ⛔ **A producer's own table file** — its bytes (for the frame-size marker) and the app's
    /// decoding of it.
    ///
    /// # Errors
    ///
    /// [`EditorError::Import`].
    pub fn import_table_file(
        &mut self,
        bytes: &[u8],
        sample: &SampleData,
    ) -> Result<(), EditorError> {
        let made = import::from_table_file(bytes, sample)?;
        self.replace(made);
        self.formula = None;
        self.drawing = None;
        Ok(())
    }

    /// ⛔ **An image into the table**: `luminance` row after row, read as waveforms or spectra.
    ///
    /// # Errors
    ///
    /// [`EditorError::Image`].
    pub fn import_image(
        &mut self,
        luminance: &[u8],
        width: usize,
        height: usize,
        spectrum: bool,
    ) -> Result<(), EditorError> {
        let mode = if spectrum {
            ImageMode::Spectrum
        } else {
            ImageMode::Waveform
        };
        let made = image::from_luminance(luminance, width, height, mode, &mut self.fft)?;
        self.replace(made);
        self.formula = None;
        self.drawing = None;
        Ok(())
    }
}

/// ⛔ The factory formulas the face's menu lists: each one's name, whether it is in harmonics,
/// and its text.
#[must_use]
pub fn factory_formulas() -> Vec<(&'static str, bool, &'static str)> {
    formula::FACTORY
        .iter()
        .map(|preset| (preset.name, preset.domain == Domain::Harmonics, preset.text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::wavetable::tables::from_file;
    use wavelyne_wavetable::table::FRAME;

    fn json(command: &str) -> Command {
        serde_json::from_str(command).unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    #[test]
    fn commands_cross_the_seam_as_json() {
        assert_eq!(
            json(r#"{"op":"new","frames":8}"#),
            Command::New { frames: 8 }
        );
        assert_eq!(
            json(r#"{"op":"formula","text":"sin(2*pi*x)","frame":3}"#),
            Command::Formula {
                text: "sin(2*pi*x)".to_owned(),
                harmonics: false,
                frame: Some(3)
            }
        );
        assert_eq!(
            json(r#"{"op":"process","process":{"kind":"lowPass","keep":12}}"#),
            Command::Process {
                process: ProcessBy::LowPass { keep: 12 },
                frame: None
            }
        );
        assert_eq!(
            json(
                r#"{"op":"draw","frame":0,"points":[{"x":0,"y":-1},{"x":0.5,"y":1,"curve":0.3,"segment":"smooth"}],"mirror":"inverted"}"#
            ),
            Command::Draw {
                frame: 0,
                points: vec![
                    Point {
                        x: 0.0,
                        y: -1.0,
                        curve: 0.0,
                        segment: SegmentBy::Line
                    },
                    Point {
                        x: 0.5,
                        y: 1.0,
                        curve: 0.3,
                        segment: SegmentBy::Smooth
                    }
                ],
                mirror: MirrorBy::Inverted
            }
        );
        assert_eq!(
            json(r#"{"op":"morph","by":"harmonic"}"#),
            Command::Morph {
                by: MorphBy::Harmonic
            }
        );
        assert!(serde_json::from_str::<Command>(r#"{"op":"runScript","text":"x"}"#).is_err());
        // And back out the same.
        let command = Command::Paint {
            frame: 2,
            from: 0.1,
            to: 0.4,
            tool: ToolBy::QuarterRise,
            height: 0.5,
            grid: Some((16, 8)),
            mirror: MirrorBy::Mirrored,
            seed: 9,
        };
        let text = serde_json::to_string(&command).expect("it writes");
        assert_eq!(json(&text), command);
    }

    #[test]
    fn a_session_draws_morphs_and_exports_what_the_slot_then_plays() {
        // ⛔⛔ TASK-663's Verify, end to end on the device's own path: draw two keyframes,
        // spread and morph them, export, load the file as the slot loads it, and the table the
        // oscillator plays is the editor's to the bit.
        let mut editor = TableEditor::default();
        editor
            .apply(json(r#"{"op":"new","frames":2}"#))
            .expect("new");
        editor
            .apply(json(
                r#"{"op":"draw","frame":0,"points":[{"x":0,"y":-1},{"x":0.5,"y":1}]}"#,
            ))
            .expect("drawn");
        editor
            .apply(json(
                r#"{"op":"formula","text":"sin(2*pi*x) * 0.8","frame":1}"#,
            ))
            .expect("filled");
        editor
            .apply(json(r#"{"op":"spreadKeys","frames":64}"#))
            .expect("spread");
        editor
            .apply(json(r#"{"op":"morph","by":"spectral"}"#))
            .expect("morphed");
        assert_eq!(editor.frames().count(), 64);
        assert_eq!(editor.frames().keys(), vec![0, 63]);
        let bytes = editor.export_wav();
        // The slot's load: the file's float samples, as the app's decoder hands them over.
        let samples: Vec<f32> = bytes[bytes.len() - 64 * FRAME * 4..]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let sample = SampleData::from_lanes(samples.clone(), samples, 48_000.0);
        let played = from_file(&sample).expect("a table");
        assert_eq!(played, editor.table());
        // And the recipe says how it was made.
        let recipe = editor.recipe();
        assert_eq!((recipe.frames, recipe.keys.clone()), (64, vec![0, 63]));
        assert_eq!(recipe.morph, Morph::Spectral);
        assert!(recipe.drawing.is_some());
        assert!(
            recipe.formula.is_none(),
            "a one-frame formula is not the table's recipe"
        );
        // Reopened from the file and the recipe, it is the same session.
        let reopened = TableEditor::reopen(
            Frames::from_samples(sample.lane(0)).expect("whole frames"),
            &recipe,
        );
        assert_eq!(reopened.frames(), editor.frames());
        assert_eq!(reopened.recipe(), recipe);
    }

    #[test]
    fn a_refused_command_changes_nothing_and_undo_walks_back() {
        let mut editor = TableEditor::default();
        editor
            .apply(json(r#"{"op":"formula","text":"2*x-1"}"#))
            .expect("filled");
        let ramp = editor.frames().clone();
        assert_eq!(
            editor.apply(json(r#"{"op":"formula","text":"((x"}"#)),
            Err(EditorError::Formula(FormulaError::Unclosed { at: 1 }))
        );
        assert_eq!(
            editor.apply(json(r#"{"op":"removeFrame","frame":0}"#)),
            Err(EditorError::Edit(EditError::LastFrame))
        );
        assert_eq!(editor.frames(), &ramp);
        editor
            .apply(json(r#"{"op":"process","process":{"kind":"invert"}}"#))
            .expect("inverted");
        assert_ne!(editor.frames(), &ramp);
        editor.apply(Command::Undo).expect("undone");
        assert_eq!(editor.frames(), &ramp);
        editor.apply(Command::Redo).expect("redone");
        assert_ne!(editor.frames(), &ramp);
        assert_eq!(editor.apply(Command::Redo), Err(EditorError::Nothing));
        assert_eq!(
            editor.apply(json(r#"{"op":"pasteFrame","frame":0}"#)),
            Err(EditorError::Nothing)
        );
        assert_eq!(
            EditorError::Formula(FormulaError::TooDeep { at: 3 }).key(),
            "wavetableEditor.formula.tooDeep"
        );
        // The whole table's formula is the recipe's.
        assert_eq!(
            editor.recipe().formula,
            Some(FormulaText {
                domain: Domain::Samples,
                text: "2*x-1".to_owned()
            })
        );
    }

    #[test]
    fn the_undo_history_is_bounded() {
        let mut editor = TableEditor::default();
        editor.apply(Command::New { frames: 256 }).expect("new");
        for seed in 0..40 {
            editor
                .apply(Command::ShuffleFrames { seed })
                .expect("shuffled");
        }
        let kept: usize = editor.undo.iter().map(|f| f.samples().len() * 4).sum();
        assert!(kept <= UNDO_BYTES, "{kept}");
        assert!(editor.history().0);
    }

    #[test]
    fn frames_are_copied_pasted_and_another_tables_spectrum_taken() {
        let mut editor = TableEditor::default();
        editor.apply(Command::New { frames: 3 }).expect("new");
        editor
            .apply(json(r#"{"op":"formula","text":"sin(2*pi*x*3)","frame":0}"#))
            .expect("filled");
        editor
            .apply(Command::CopyFrame { frame: 0 })
            .expect("copied");
        editor
            .apply(Command::PasteFrame { frame: 2 })
            .expect("pasted");
        assert_eq!(editor.frames().frame(2), editor.frames().frame(0));
        let other = Frames::from_frames(&[(0..FRAME)
            .map(|n| 0.5 * (core::f64::consts::TAU * n as f64 / FRAME as f64).sin())
            .collect()])
        .expect("one frame");
        editor.apply_with(&other, true, Some(2)).expect("taken");
        let bins = editor.bins(2).expect("a frame");
        assert!((bins.magnitude[0] - 0.5).abs() < 1e-5 && bins.magnitude[2] < 1e-5);
        assert_eq!(factory_formulas().len(), formula::FACTORY.len());
    }
}
