//! ⛔⛔ **Wavelyne Wavetable's own data, as its face shows and changes it** (TASK-674).
//!
//! The patch's blob (`wavelyne_wavetable::state::PatchState`, the device's `state`) holds what a
//! control cannot: the matrix, the effects racks, the arpeggiator's patterns, the clips, a
//! tuning, the layers' names, each oscillator's sample zones, the spectral masks and image, the
//! drawn LFOs. [`view`] reads it for the face; [`gesture`] applies one [`PatchEdit`] to the blob
//! the project holds — read whole or refused, changed by the engine's own pure functions
//! (`Matrix::assign`, `Clip::new` …), written back whole — as ONE undo step.
//!
//! ⛔ **The blob is untrusted** (a file, a peer): a device whose blob does not read is refused an
//! edit in words, never overwritten with a fresh one that would lose what it held.
//!
//! ⛔⛔ **A library multisample is prepared before its edit lands** ([`prepare`]): rendered (or
//! found made) on the command's own worker and held here, so the plan the edit causes finds it
//! made and the device thread never renders one (`kinds::multisample::prepared`, the device's
//! seam: its `load_state` asks the same function, which answers what is held).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::device::ParamSpec;
use wavelyne_dsp::devices::wavetable::engine::modulation::mseg::{
    Mseg, Node, SegmentKind, MAX_NODES,
};
use wavelyne_dsp::devices::wavetable::engine::modulation::shape::{Point, Shape};
use wavelyne_dsp::devices::wavetable::engine::modulation::sources::{
    SourceId, SOURCE_IDS, SOURCE_NAMES,
};
use wavelyne_dsp::devices::wavetable::engine::modulation::{Shaping, Slot};
use wavelyne_dsp::devices::wavetable::engine::state::arpeggios::{Lane, Steps, LANES, PATTERNS};
use wavelyne_dsp::devices::wavetable::engine::state::clips::{CLIPS, MAX_TICKS};
use wavelyne_dsp::devices::wavetable::engine::state::granular::NO_TARGET;
use wavelyne_dsp::devices::wavetable::engine::state::rack::{
    Chain, Module, Route, MAX_MODULES, MAX_ROUTES, SOURCES,
};
use wavelyne_dsp::devices::wavetable::engine::state::sample::{Layout, MAX_SLICES};
use wavelyne_dsp::devices::wavetable::engine::state::{
    Clip, ClipNote, Layers, PatchState, SpectralImage, TuningData, MASK_POINTS, MAX_BYTES,
    VOICE_ROWS,
};
use wavelyne_dsp::devices::wavetable::engine::tuning::scala::{KeyboardMap, ScalaError, Scale};
use wavelyne_dsp::devices::wavetable::engine::OSCILLATORS;
use wavelyne_dsp::devices::wavetable::kinds::multisample::{self, Multisample};
use wavelyne_dsp::devices::wavetable::rack::units;
use wavelyne_dsp::registry;
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::project::Project;
use wavelyne_project::track::Device;

use crate::panel::{panel_param, PanelParam};

use super::found;

/// What the face says of a blob that does not read.
const UNREADABLE: &str = "this synth's patch data could not be read, so it was left as it is";

// ── What the face shows ─────────────────────────────────────────────────────────────────────

/// ⛔ **One matrix slot** — a routing and how it is shaped.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MatrixSlotView {
    /// The source's id (`modulation::sources`).
    pub source: u16,
    /// The control it moves, by index.
    pub destination: u16,
    /// How far, `-1 ..= 1` of the control's sweep.
    pub amount: f32,
    /// Its curve, `-1 ..= 1`.
    pub curve: f32,
    /// What scales it (0: nothing).
    pub aux: u16,
    /// A one-way source made two-way.
    pub bipolar: bool,
    /// A two-way source made one-way.
    pub unipolar: bool,
    /// The source's sign dropped.
    pub rectify: bool,
    /// Steps it is rounded to (0: none).
    pub quantize: u8,
    /// Seconds it eases up.
    pub rise: f32,
    /// Seconds it eases down.
    pub fall: f32,
    /// The aux source's own curve.
    pub aux_curve: f32,
    /// The aux source turned over.
    pub aux_invert: bool,
    /// Off, keeping its place.
    pub bypass: bool,
    /// Kept when a preset loads.
    pub locked: bool,
}

impl MatrixSlotView {
    fn of(slot: &Slot, shape: &Shaping) -> Self {
        Self {
            source: slot.source.0,
            destination: slot.destination,
            amount: slot.amount,
            curve: slot.curve,
            aux: slot.aux.0,
            bipolar: slot.bipolar,
            unipolar: shape.unipolar,
            rectify: shape.rectify,
            quantize: shape.quantize,
            rise: shape.rise,
            fall: shape.fall,
            aux_curve: shape.aux_curve,
            aux_invert: shape.aux_invert,
            bypass: shape.bypass,
            locked: shape.locked,
        }
    }

    fn parts(&self) -> (Slot, Shaping) {
        (
            Slot {
                source: SourceId(self.source),
                destination: self.destination,
                amount: self.amount,
                curve: self.curve,
                aux: SourceId(self.aux),
                bipolar: self.bipolar,
            },
            Shaping {
                unipolar: self.unipolar,
                rectify: self.rectify,
                quantize: self.quantize,
                rise: self.rise,
                fall: self.fall,
                aux_curve: self.aux_curve,
                aux_invert: self.aux_invert,
                bypass: self.bypass,
                locked: self.locked,
            },
        )
    }
}

/// One modulation route of a rack module: a macro, the mod wheel or pressure onto a control.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RouteView {
    /// The control, by position.
    pub control: u16,
    /// The source, by place in the rack's list (`state::rack::SOURCES`).
    pub source: u8,
    /// How far, `-1 ..= 1` of the control's sweep.
    pub amount: f64,
}

/// ⛔ **One module of an effects rack**, as its card shows it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ModuleView {
    /// Its kind: a roster device's id, or one of the rack's own units (`rack.split` …).
    pub kind: String,
    /// What it is called: a device's name, or the unit's (translated by the face).
    pub name: String,
    /// Whether this build has it (an unknown one passes the sound and keeps its data).
    pub known: bool,
    /// Whether it is one of the rack's own units.
    pub unit: bool,
    /// On or off.
    pub on: bool,
    /// Its controls, as a panel's.
    pub controls: Vec<PanelParam>,
    /// Its modulation routes.
    pub routes: Vec<RouteView>,
    /// A splitter's bands, each a chain of its own.
    pub bands: Vec<Vec<ModuleView>>,
}

/// One arpeggiator pattern: its seven lanes' steps.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatternView {
    /// Each lane's steps, in `Lane::ALL`'s order (trigger, velocity, chance, octave, transpose,
    /// length, key).
    pub lanes: Vec<Vec<i16>>,
}

/// One note of a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ClipNoteView {
    /// Where it starts, in ticks (96 a beat).
    pub start: u16,
    /// How long, in ticks.
    pub length: u16,
    /// Its pitch.
    pub pitch: u8,
    /// Its velocity, 1–127.
    pub velocity: u8,
}

/// One clip of the clip sequencer.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ClipView {
    /// Its length, in ticks (96 a beat).
    pub length: u16,
    /// Its notes, by start.
    pub notes: Vec<ClipNoteView>,
}

/// A library multisample's layout.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LayoutView {
    /// Semitones between zones, 1–12.
    pub step: u8,
    /// The lowest zone's root.
    pub low: u8,
    /// The highest a zone's root may be.
    pub high: u8,
    /// Velocity layers, 1–4.
    pub layers: u8,
    /// Takes of each zone, 1–4.
    pub takes: u8,
    /// Seconds each note is held for its render.
    pub hold: f32,
}

impl LayoutView {
    fn of(layout: &Layout) -> Self {
        Self {
            step: layout.step,
            low: layout.low,
            high: layout.high,
            layers: layout.layers,
            takes: layout.takes,
            hold: layout.hold,
        }
    }

    const fn layout(self) -> Layout {
        Layout {
            step: self.step,
            low: self.low,
            high: self.high,
            layers: self.layers,
            takes: self.takes,
            hold: self.hold,
        }
    }
}

/// The non-destructive edits on an oscillator's sample.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SampleEditsView {
    /// Seconds faded in.
    pub fade_in: f32,
    /// Seconds faded out.
    pub fade_out: f32,
    /// Its peak raised to full scale.
    pub normalise: bool,
    /// Played back to front.
    pub reverse: bool,
    /// Where it is cut to start, a share.
    pub trim_start: f32,
    /// Where it is cut to end, a share.
    pub trim_end: f32,
}

/// ⛔ One oscillator's sample data: its root, its slices, its edits, and the library instrument
/// its Multisample kind plays.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct OscSampleView {
    /// The note the sample sounds at its own speed (fractional), or 0 for not set.
    pub root: f32,
    /// How many slices it has.
    pub slices: u32,
    /// ⛔ Where each slice starts, a share of the sample as it plays (its edits applied),
    /// rising.
    pub slice_starts: Vec<f32>,
    /// Its edits.
    pub edits: SampleEditsView,
    /// The library instrument's id, empty for none.
    pub instrument: String,
    /// The library instrument's name, as the library calls it.
    pub instrument_name: String,
    /// How it is rendered into zones.
    pub layout: LayoutView,
}

/// The patch's tuning.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TuningView {
    /// The scale file's own description, or `None` for twelve equal steps.
    pub scale: Option<String>,
    /// How many degrees before it repeats (12 for none).
    pub degrees: u32,
    /// Whether a keyboard map came with it.
    pub mapped: bool,
}

/// One drawn point of an LFO's shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShapePointView {
    /// Where along the cycle, `0 ..= 1`.
    pub t: f32,
    /// Its value, `-1 ..= 1`.
    pub y: f32,
    /// How the segment after it bends, `-1 ..= 1`.
    pub curve: f32,
    /// Whether the segment after it holds.
    pub step: bool,
}

/// ⛔ One node of a multi-segment envelope: the segment that arrives at it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MsegNodeView {
    /// How long its segment takes, seconds (or beats with its *Tempo* on).
    pub duration: f32,
    /// The level it arrives at, `-1 ..= 1`.
    pub level: f32,
    /// What the segment does, by its place in the kinds (line, hold, S-curve, bump, sine,
    /// triangle, square, stairs, smooth stairs, random).
    pub kind: u8,
    /// Its curve, `-1 ..= 1`.
    pub curve: f32,
    /// Its kind's own setting, `0 ..= 1`.
    pub setting: f32,
}

/// ⛔ A multi-segment envelope as drawn: its start, its nodes and its loop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MsegDrawing {
    /// Where it starts, `-1 ..= 1`.
    pub start: f32,
    /// Its segments, in order.
    pub nodes: Vec<MsegNodeView>,
    /// The loop's first segment.
    pub loop_start: u8,
    /// The loop's last.
    pub loop_end: u8,
}

/// One multi-segment envelope as the face shows it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MsegView {
    /// Its drawing — the default shape's while none is drawn.
    pub drawing: MsegDrawing,
    /// Whether it is drawn (else the default shape plays).
    pub drawn: bool,
}

impl MsegDrawing {
    fn of(mseg: &Mseg) -> Self {
        let (loop_start, loop_end) = mseg.looped();
        Self {
            start: mseg.start(),
            nodes: mseg
                .nodes()
                .iter()
                .map(|node| MsegNodeView {
                    duration: node.duration,
                    level: node.level,
                    kind: SegmentKind::ALL
                        .iter()
                        .position(|kind| *kind == node.kind)
                        .and_then(|at| u8::try_from(at).ok())
                        .unwrap_or(0),
                    curve: node.curve,
                    setting: node.setting,
                })
                .collect(),
            loop_start,
            loop_end,
        }
    }

    /// ⛔ The envelope it draws, by the engine's own checks.
    fn mseg(&self) -> Result<Mseg, String> {
        if self.nodes.len() > MAX_NODES {
            return Err("a multi-segment envelope has at most 128 segments".to_owned());
        }
        let nodes = self
            .nodes
            .iter()
            .map(|node| {
                let kind = SegmentKind::ALL
                    .get(usize::from(node.kind))
                    .copied()
                    .ok_or_else(|| "there is no such segment kind".to_owned())?;
                Ok(Node {
                    duration: node.duration,
                    level: node.level,
                    kind,
                    curve: node.curve,
                    setting: node.setting,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Mseg::new(self.start, nodes, self.loop_start, self.loop_end)
            .map_err(|_| "that drawing cannot be a multi-segment envelope".to_owned())
    }
}

/// One row of the voice table: its two values.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct VoiceRowView {
    /// Its first value, `-1 ..= 1`.
    pub a: f32,
    /// Its second, `-1 ..= 1`.
    pub b: f32,
}

/// A drawn shape's points, as the face shows them.
fn points_of(shape: &Shape) -> Vec<ShapePointView> {
    shape
        .points()
        .iter()
        .map(|point| ShapePointView {
            t: point.t,
            y: point.y,
            curve: point.curve,
            step: point.step,
        })
        .collect()
}

/// ⛔ A shape from the face's points — fewer than two takes the drawing off (empty).
fn shape_of(points: &[ShapePointView], what: &str) -> Result<Shape, String> {
    if points.len() < 2 {
        return Ok(Shape::default());
    }
    Shape::new(
        points
            .iter()
            .map(|point| Point {
                curve: point.curve,
                step: point.step,
                ..Point::at(point.t, point.y)
            })
            .collect(),
    )
    .map_err(|_| format!("that drawing cannot be {what}"))
}

/// ⛔⛔ **The patch as the face shows it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct PatchView {
    /// The matrix, slot by slot.
    pub matrix: Vec<MatrixSlotView>,
    /// The master's, bus 1's and bus 2's racks.
    pub racks: Vec<Vec<ModuleView>>,
    /// The arpeggiator's twelve patterns.
    pub patterns: Vec<PatternView>,
    /// The clip sequencer's twelve clips.
    pub clips: Vec<ClipView>,
    /// The tuning.
    pub tuning: TuningView,
    /// The two layers' names (empty: unnamed).
    pub layers: Vec<String>,
    /// Each oscillator's sample data.
    pub samples: Vec<OscSampleView>,
    /// Each oscillator's drawn spectral mask, or `None`.
    pub masks: Vec<Option<Vec<u8>>>,
    /// How many columns the patch's spectral image has (0: none).
    pub image_columns: u32,
    /// Each LFO's drawing (empty: undrawn).
    pub drawn: Vec<Vec<ShapePointView>>,
    /// Whether each oscillator's table has an editor's recipe to open again.
    pub recipes: Vec<bool>,
    /// The control each oscillator's granular X/Y point drives up, or `None`.
    pub xy_targets: Vec<Option<u16>>,
    /// ⛔ The four multi-segment envelopes as drawn (TASK-674's node editor).
    pub msegs: Vec<MsegView>,
    /// The four trackers' drawn curves (empty: a straight line).
    pub trackers: Vec<Vec<ShapePointView>>,
    /// The voice table's rows (empty: none — eight rows of nothing).
    pub voice_table: Vec<VoiceRowView>,
    /// ⛔ Each oscillator's two warp slots' drawn Curve Map, oscillator by oscillator (`2·o + s`;
    /// empty: the fixed S-curve).
    pub warp_curves: Vec<Vec<ShapePointView>>,
}

/// A module's controls as panel knobs.
fn controls_view(specs: &[ParamSpec], values: &[f64]) -> Vec<PanelParam> {
    specs
        .iter()
        .enumerate()
        .map(|(at, spec)| panel_param(spec, values.get(at).copied().unwrap_or(spec.default)))
        .collect()
}

/// The name a module's kind goes by.
fn kind_name(kind: &str) -> (String, bool, bool) {
    if let Some((_, name, _)) = units::UNITS.iter().find(|(id, _, _)| *id == kind) {
        return ((*name).to_owned(), true, true);
    }
    match registry::find(registry::canonical_type_id(kind)).filter(|spec| units::hostable(spec)) {
        Some(spec) => (spec.name.to_owned(), true, false),
        None => (kind.to_owned(), false, false),
    }
}

fn module_view(module: &Module) -> ModuleView {
    let (name, known, unit) = kind_name(&module.kind);
    let controls = units::controls_of(&module.kind)
        .map(|specs| controls_view(specs, &module.controls))
        .unwrap_or_default();
    ModuleView {
        kind: module.kind.clone(),
        name,
        known,
        unit,
        on: module.on,
        controls,
        routes: module
            .routes
            .iter()
            .map(|route| RouteView {
                control: route.control,
                source: route.source,
                amount: route.amount,
            })
            .collect(),
        bands: module
            .bands
            .iter()
            .map(|band| band.modules.iter().map(module_view).collect())
            .collect(),
    }
}

/// The library instrument's name, or empty.
fn instrument_name(id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    wavelyne_dsp::secretarium::find(id)
        .map_or_else(|| id.to_owned(), |found| found.name.to_owned())
}

/// ⛔ **A patch's data as the face shows it.**
#[must_use]
pub fn view_of(patch: &PatchState) -> PatchView {
    PatchView {
        matrix: patch
            .matrix
            .slots()
            .iter()
            .zip(patch.matrix.shaping())
            .map(|(slot, shape)| MatrixSlotView::of(slot, shape))
            .collect(),
        racks: patch
            .rack
            .chains
            .iter()
            .map(|chain| chain.modules.iter().map(module_view).collect())
            .collect(),
        patterns: patch
            .arpeggios
            .patterns
            .iter()
            .map(|pattern| PatternView {
                lanes: Lane::ALL
                    .iter()
                    .map(|lane| pattern.lane(*lane).values().to_vec())
                    .collect(),
            })
            .collect(),
        clips: patch
            .clips
            .clips
            .iter()
            .map(|clip| ClipView {
                length: clip.length(),
                notes: clip
                    .notes()
                    .iter()
                    .map(|note| ClipNoteView {
                        start: note.start,
                        length: note.length,
                        pitch: note.pitch,
                        velocity: note.velocity,
                    })
                    .collect(),
            })
            .collect(),
        tuning: TuningView {
            scale: patch
                .tuning
                .scale
                .as_ref()
                .map(|scale| scale.description().to_owned()),
            degrees: patch
                .tuning
                .scale
                .as_ref()
                .map_or(12, |scale| u32::try_from(scale.len()).unwrap_or(12)),
            mapped: patch.tuning.map.is_some(),
        },
        layers: vec![
            patch.layers.name(0).to_owned(),
            patch.layers.name(1).to_owned(),
        ],
        samples: patch
            .samples
            .oscillators
            .iter()
            .map(|osc| OscSampleView {
                root: osc.root,
                slices: u32::try_from(osc.slices.len()).unwrap_or(0),
                slice_starts: osc.slices.clone(),
                edits: SampleEditsView {
                    fade_in: osc.operations.fade_in,
                    fade_out: osc.operations.fade_out,
                    normalise: osc.operations.normalise,
                    reverse: osc.operations.reverse,
                    trim_start: osc.operations.trim_start,
                    trim_end: osc.operations.trim_end,
                },
                instrument: osc.instrument.clone(),
                instrument_name: instrument_name(&osc.instrument),
                layout: LayoutView::of(&osc.layout),
            })
            .collect(),
        masks: patch
            .spectral
            .masks
            .iter()
            .map(|mask| mask.map(|points| points.to_vec()))
            .collect(),
        image_columns: patch
            .spectral
            .image
            .as_ref()
            .map_or(0, |image| u32::try_from(image.columns()).unwrap_or(0)),
        drawn: patch.lfos.drawn.iter().map(points_of).collect(),
        recipes: patch.tables.recipes.iter().map(Option::is_some).collect(),
        xy_targets: patch
            .granular
            .xy_targets
            .iter()
            .map(|target| (*target != NO_TARGET).then_some(*target))
            .collect(),
        msegs: patch
            .envelopes
            .msegs
            .iter()
            .map(|mseg| MsegView {
                drawing: MsegDrawing::of(mseg.as_ref().unwrap_or(&Mseg::default())),
                drawn: mseg.is_some(),
            })
            .collect(),
        trackers: patch.envelopes.trackers.iter().map(points_of).collect(),
        voice_table: patch
            .envelopes
            .voice_table
            .iter()
            .map(|row| VoiceRowView {
                a: row[0],
                b: row[1],
            })
            .collect(),
        warp_curves: patch
            .envelopes
            .warp_curves
            .iter()
            .flat_map(|slots| slots.iter().map(points_of))
            .collect(),
    }
}

/// The patch a device holds: its blob read, or the default for one that holds none.
///
/// # Errors
/// [`UNREADABLE`] for a blob that does not read.
pub fn patch_of(device: &Device) -> Result<PatchState, String> {
    if device.state.is_empty() {
        return Ok(PatchState::default());
    }
    PatchState::decode(&device.state).map_err(|_| UNREADABLE.to_owned())
}

/// ⛔⛔ **The patch on `device`, as its face shows it.**
///
/// # Errors
/// No such track or device, or a blob that does not read.
pub fn view(project: &Project, track: TrackId, device: DeviceId) -> Result<PatchView, String> {
    let (_, held) = found(project, track, device)?;
    Ok(view_of(&patch_of(held)?))
}

// ── What it can choose from ─────────────────────────────────────────────────────────────────

/// A modulation source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SourceEntry {
    /// Its id, what a slot stores.
    pub id: u16,
    /// Its name, our own plain English (choice labels are not translated).
    pub name: String,
}

/// Something a rack can hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct UnitEntry {
    /// Its kind.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// One of the rack's own units (else one of Wavelyne's devices, hosted).
    pub unit: bool,
}

/// A library instrument a Multisample oscillator can play.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct InstrumentEntry {
    /// Its id.
    pub id: String,
    /// What the library calls it.
    pub name: String,
    /// Its family.
    pub family: String,
}

/// A factory formula of the wavetable editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct FormulaEntry {
    /// Its name.
    pub name: String,
    /// Written in harmonics (else in samples).
    pub harmonics: bool,
    /// Its text.
    pub text: String,
}

/// ⛔ **Everything the face chooses from that is no control's choice list.**
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct WavetableCatalogue {
    /// The modulation sources, in their selector's order.
    pub sources: Vec<SourceEntry>,
    /// What a rack holds: the rack's own units first, then Wavelyne's devices.
    pub units: Vec<UnitEntry>,
    /// The sources a rack module's route reads.
    pub rack_sources: Vec<String>,
    /// The library's instruments, for a Multisample oscillator.
    pub instruments: Vec<InstrumentEntry>,
    /// The editor's factory formulas.
    pub formulas: Vec<FormulaEntry>,
    /// ⛔ The controls the matrix can move, by index — the knobs a source may be dropped on.
    pub destinations: Vec<u16>,
}

/// ⛔ **What the face chooses from** — the same for every instance, built once.
#[must_use]
pub fn catalogue() -> &'static WavetableCatalogue {
    static CATALOGUE: OnceLock<WavetableCatalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| WavetableCatalogue {
        sources: SOURCE_NAMES
            .iter()
            .zip(SOURCE_IDS)
            .skip(1)
            .map(|(name, id)| SourceEntry {
                id: id.0,
                name: (*name).to_owned(),
            })
            .collect(),
        units: units::UNITS
            .iter()
            .map(|(kind, name, _)| UnitEntry {
                kind: (*kind).to_owned(),
                name: (*name).to_owned(),
                unit: true,
            })
            .chain(units::hostable_devices().map(|spec| UnitEntry {
                kind: spec.type_id.to_owned(),
                name: spec.name.to_owned(),
                unit: false,
            }))
            .collect(),
        rack_sources: SOURCES.iter().map(|name| (*name).to_owned()).collect(),
        instruments: wavelyne_dsp::secretarium::catalogue()
            .iter()
            .filter(|instrument| instrument.pitched)
            .map(|instrument| InstrumentEntry {
                id: instrument.id.clone(),
                name: instrument.name.to_owned(),
                family: instrument.family.name().to_owned(),
            })
            .collect(),
        formulas: wavelyne_dsp::devices::wavetable::tables::editor::factory_formulas()
            .into_iter()
            .map(|(name, harmonics, text)| FormulaEntry {
                name: name.to_owned(),
                harmonics,
                text: text.to_owned(),
            })
            .collect(),
        destinations: wavelyne_dsp::devices::wavetable::engine::params::PARAMS
            .iter()
            .enumerate()
            .filter(|(_, param)| param.modulatable)
            .filter_map(|(at, _)| u16::try_from(at).ok())
            .collect(),
    })
}

// ── What the face changes ───────────────────────────────────────────────────────────────────

/// ⛔ Where a module is: its rack, its place, and — inside a splitter's band — the band and its
/// place there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ModulePath {
    /// 0 the master, 1 bus 1, 2 bus 2.
    pub rack: u8,
    /// Its place in the rack.
    pub module: u16,
    /// A splitter's band, and the place inside it.
    #[serde(default)]
    #[ts(optional)]
    pub band: Option<(u8, u16)>,
}

/// ⛔⛔ **One edit of the patch's own data** — each one undo step ([`gesture`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum PatchEdit {
    /// ⛔ A source dropped onto a control: a new slot, or the amount of the one already there.
    Assign {
        /// The source's id.
        source: u16,
        /// The control, by index.
        destination: u16,
        /// How far.
        amount: f32,
    },
    /// A slot replaced whole (its source, destination, amounts and shaping).
    SetSlot {
        /// Which slot.
        index: u16,
        /// What it becomes.
        slot: MatrixSlotView,
    },
    /// A slot taken out.
    RemoveSlot {
        /// Which.
        index: u16,
    },
    /// A module added to a rack (or a splitter's band), at its end.
    AddModule {
        /// Which rack.
        rack: u8,
        /// Its kind.
        kind: String,
        /// Inside a splitter's band: the splitter's place and the band.
        #[serde(default)]
        #[ts(optional)]
        band: Option<(u16, u8)>,
    },
    /// A module taken out.
    RemoveModule {
        /// Which.
        at: ModulePath,
    },
    /// A module moved to another place in its own list.
    MoveModule {
        /// Which.
        at: ModulePath,
        /// Where to.
        to: u16,
    },
    /// A module switched on or off.
    ModuleOn {
        /// Which.
        at: ModulePath,
        /// Whether.
        on: bool,
    },
    /// A module's control moved.
    ModuleControl {
        /// Which module.
        at: ModulePath,
        /// Which control, by position.
        control: u16,
        /// Its value, in its own units.
        value: f64,
    },
    /// A module's routes replaced.
    ModuleRoutes {
        /// Which module.
        at: ModulePath,
        /// The routes.
        routes: Vec<RouteView>,
    },
    /// One step of an arpeggiator pattern's lane set.
    PatternStep {
        /// Which pattern, `0 ..= 11`.
        pattern: u8,
        /// Which lane, `0 ..= 6`.
        lane: u8,
        /// Which step.
        step: u8,
        /// Its value.
        value: i16,
    },
    /// A pattern's lane made `length` steps long (new steps plain).
    PatternLength {
        /// Which pattern.
        pattern: u8,
        /// Which lane.
        lane: u8,
        /// How many steps.
        length: u8,
    },
    /// A clip replaced whole.
    SetClip {
        /// Which clip, `0 ..= 11`.
        clip: u8,
        /// Its length, in ticks.
        length: u16,
        /// Its notes.
        notes: Vec<ClipNoteView>,
    },
    /// A clip's notes moved by semitones.
    TransposeClip {
        /// Which clip.
        clip: u8,
        /// By how much.
        semitones: i16,
    },
    /// A clip's notes pulled onto a grid.
    QuantiseClip {
        /// Which clip.
        clip: u8,
        /// The grid, in ticks.
        grid: u16,
        /// How far, `0 ..= 1`.
        strength: f64,
    },
    /// The layers' names.
    LayerNames {
        /// Layer 1's.
        first: String,
        /// Layer 2's.
        second: String,
    },
    /// ⛔ A library instrument onto an oscillator's Multisample kind (empty takes it off) —
    /// prepared first ([`prepare`]).
    Instrument {
        /// Which oscillator.
        oscillator: u8,
        /// The instrument's id, or empty.
        instrument: String,
        /// How it is rendered.
        layout: LayoutView,
    },
    /// An oscillator's sample's root note.
    SampleRoot {
        /// Which oscillator.
        oscillator: u8,
        /// The note it sounds at its own speed.
        root: f32,
    },
    /// An oscillator's sample's edits.
    SampleEdits {
        /// Which oscillator.
        oscillator: u8,
        /// The edits.
        edits: SampleEditsView,
    },
    /// An oscillator's spectral mask drawn, or taken off.
    SpectralMask {
        /// Which oscillator.
        oscillator: u8,
        /// Its points, or none.
        #[serde(default)]
        #[ts(optional)]
        mask: Option<Vec<u8>>,
    },
    /// The patch's spectral image taken off.
    ClearImage,
    /// An LFO drawn (fewer than two points takes the drawing off).
    DrawLfo {
        /// Which LFO, `0 ..= 9`.
        lfo: u8,
        /// Its points.
        points: Vec<ShapePointView>,
    },
    /// The tuning taken off: twelve equal steps.
    ClearTuning,
    /// The control an oscillator's granular X/Y point drives up, or none.
    XyTarget {
        /// Which oscillator.
        oscillator: u8,
        /// The control, by index.
        #[serde(default)]
        #[ts(optional)]
        target: Option<u16>,
    },
    /// ⛔ A multi-segment envelope drawn (its nodes, curves and loop), or set back to the default
    /// shape (none).
    DrawMseg {
        /// Which, `0 ..= 3`.
        mseg: u8,
        /// Its drawing.
        #[serde(default)]
        #[ts(optional)]
        envelope: Option<MsegDrawing>,
    },
    /// A tracker's curve drawn (fewer than two points: the straight line again).
    DrawTracker {
        /// Which, `0 ..= 3`.
        tracker: u8,
        /// Its points; `t` the input `0 ..= 1`, `y` the output.
        points: Vec<ShapePointView>,
    },
    /// The voice table's rows (none takes it off).
    VoiceTable {
        /// Up to thirty-two rows.
        rows: Vec<VoiceRowView>,
    },
    /// ⛔ A warp slot's Curve Map drawn (fewer than two points: the fixed S-curve again).
    DrawWarpCurve {
        /// Which oscillator.
        oscillator: u8,
        /// Which of its two warp slots.
        slot: u8,
        /// Its points; `t` the input (`0` is −1, `1` is +1), `y` the output.
        points: Vec<ShapePointView>,
    },
    /// ⛔ An oscillator's sample's slices — found, laid on a grid or placed by hand.
    SetSlices {
        /// Which oscillator.
        oscillator: u8,
        /// Where each starts, a share of the sample as it plays; put in order here.
        slices: Vec<f32>,
    },
}

/// The chain a module path's list is in, to change.
fn chain_at(
    patch: &mut PatchState,
    rack: u8,
    band: Option<(u16, u8)>,
) -> Result<&mut Chain, String> {
    let chain = patch
        .rack
        .chains
        .get_mut(usize::from(rack))
        .ok_or_else(|| "there is no such rack".to_owned())?;
    match band {
        None => Ok(chain),
        Some((module, band)) => chain
            .modules
            .get_mut(usize::from(module))
            .and_then(|splitter| splitter.bands.get_mut(usize::from(band)))
            .ok_or_else(|| "there is no such band".to_owned()),
    }
}

/// The module a path names, to change.
fn module_at(patch: &mut PatchState, at: ModulePath) -> Result<&mut Module, String> {
    let (list, place) = match at.band {
        None => (chain_at(patch, at.rack, None)?, at.module),
        Some((band, place)) => (chain_at(patch, at.rack, Some((at.module, band)))?, place),
    };
    list.modules
        .get_mut(usize::from(place))
        .ok_or_else(|| "that effect is not in the rack".to_owned())
}

/// The list a path's module is in, and its place there.
fn list_of(patch: &mut PatchState, at: ModulePath) -> Result<(&mut Chain, usize), String> {
    match at.band {
        None => Ok((chain_at(patch, at.rack, None)?, usize::from(at.module))),
        Some((band, place)) => Ok((
            chain_at(patch, at.rack, Some((at.module, band)))?,
            usize::from(place),
        )),
    }
}

/// An oscillator's place, checked.
fn oscillator(index: u8) -> Result<usize, String> {
    let at = usize::from(index);
    if at < OSCILLATORS {
        Ok(at)
    } else {
        Err("Wavelyne Wavetable has three oscillators".to_owned())
    }
}

/// A clip's place, checked.
fn clip_at(index: u8) -> Result<usize, String> {
    let at = usize::from(index);
    if at < CLIPS {
        Ok(at)
    } else {
        Err("there is no such clip".to_owned())
    }
}

/// ⛔ **One edit applied to a patch** — the engine's own checks deciding what is sound.
///
/// # Errors
/// A sentence the face can show; the patch is then as it was.
#[allow(clippy::too_many_lines)]
pub fn apply(patch: &mut PatchState, edit: &PatchEdit) -> Result<(), String> {
    const REFUSED: &str = "that routing cannot be made";
    match edit {
        PatchEdit::Assign {
            source,
            destination,
            amount,
        } => {
            patch.matrix = patch
                .matrix
                .assign(SourceId(*source), *destination, amount.clamp(-1.0, 1.0))
                .map_err(|_| REFUSED.to_owned())?;
        }
        PatchEdit::SetSlot { index, slot } => {
            let (slot, shape) = slot.parts();
            patch.matrix = patch
                .matrix
                .with_slot(usize::from(*index), slot, shape)
                .map_err(|_| REFUSED.to_owned())?;
        }
        PatchEdit::RemoveSlot { index } => {
            patch.matrix = patch.matrix.remove(usize::from(*index));
        }
        PatchEdit::AddModule { rack, kind, band } => {
            let controls =
                units::controls_of(kind).ok_or_else(|| "a rack cannot hold that".to_owned())?;
            if kind == units::SPLIT && band.is_some() {
                return Err("a splitter's band cannot hold another splitter".to_owned());
            }
            let list = chain_at(patch, *rack, *band)?;
            if list.modules.len() >= MAX_MODULES {
                return Err("that rack is full".to_owned());
            }
            let mut module = Module::new(kind);
            module.controls = controls.iter().map(|spec| spec.default).collect();
            if kind == units::SPLIT {
                module.bands = vec![Chain::default(); 3];
            }
            list.modules.push(module);
        }
        PatchEdit::RemoveModule { at } => {
            let (list, place) = list_of(patch, *at)?;
            if place >= list.modules.len() {
                return Err("that effect is not in the rack".to_owned());
            }
            list.modules.remove(place);
        }
        PatchEdit::MoveModule { at, to } => {
            let (list, place) = list_of(patch, *at)?;
            let to = usize::from(*to);
            if place >= list.modules.len() || to >= list.modules.len() {
                return Err("that effect is not in the rack".to_owned());
            }
            let module = list.modules.remove(place);
            list.modules.insert(to, module);
        }
        PatchEdit::ModuleOn { at, on } => module_at(patch, *at)?.on = *on,
        PatchEdit::ModuleControl { at, control, value } => {
            let module = module_at(patch, *at)?;
            let specs = units::controls_of(&module.kind)
                .ok_or_else(|| "that effect is not in this build".to_owned())?;
            let control = usize::from(*control);
            let spec = specs
                .get(control)
                .ok_or_else(|| "that effect has no such control".to_owned())?;
            if module.controls.len() < specs.len() {
                let from = module.controls.len();
                module
                    .controls
                    .extend(specs[from..].iter().map(|spec| spec.default));
            }
            module.controls[control] = spec.clamp(*value);
        }
        PatchEdit::ModuleRoutes { at, routes } => {
            if routes.len() > MAX_ROUTES {
                return Err("an effect has at most sixteen routes".to_owned());
            }
            let module = module_at(patch, *at)?;
            let count = units::controls_of(&module.kind).map_or(0, <[ParamSpec]>::len);
            if routes.iter().any(|route| {
                usize::from(route.control) >= count
                    || usize::from(route.source) >= SOURCES.len()
                    || !route.amount.is_finite()
            }) {
                return Err("that route cannot be made".to_owned());
            }
            module.routes = routes
                .iter()
                .map(|route| Route {
                    control: route.control,
                    source: route.source,
                    amount: route.amount.clamp(-1.0, 1.0),
                })
                .collect();
        }
        PatchEdit::PatternStep {
            pattern,
            lane,
            step,
            value,
        } => {
            let (index, lane) = pattern_lane(*pattern, *lane)?;
            let held = patch.arpeggios.patterns[index];
            let mut values = held.lane(lane).values().to_vec();
            let step = usize::from(*step);
            let slot = values
                .get_mut(step)
                .ok_or_else(|| "that step is past the lane's end".to_owned())?;
            let (low, high) = lane.range();
            *slot = (*value).clamp(low, high);
            let steps =
                Steps::new(lane, &values).ok_or_else(|| "that step cannot hold that".to_owned())?;
            patch.arpeggios.patterns[index] = held.with(lane, steps);
        }
        PatchEdit::PatternLength {
            pattern,
            lane,
            length,
        } => {
            let (index, lane) = pattern_lane(*pattern, *lane)?;
            let held = patch.arpeggios.patterns[index];
            let mut values = held.lane(lane).values().to_vec();
            values.resize(usize::from(*length), lane.plain());
            let steps = Steps::new(lane, &values)
                .ok_or_else(|| "a lane has one to thirty-two steps".to_owned())?;
            patch.arpeggios.patterns[index] = held.with(lane, steps);
        }
        PatchEdit::SetClip {
            clip,
            length,
            notes,
        } => {
            let at = clip_at(*clip)?;
            let notes = notes
                .iter()
                .map(|note| ClipNote {
                    start: note.start,
                    length: note.length,
                    pitch: note.pitch,
                    velocity: note.velocity,
                })
                .collect();
            patch.clips.clips[at] = Clip::new((*length).min(MAX_TICKS), notes)
                .ok_or_else(|| "that clip cannot hold those notes".to_owned())?;
        }
        PatchEdit::TransposeClip { clip, semitones } => {
            let at = clip_at(*clip)?;
            patch.clips.clips[at] = patch.clips.clips[at].transposed(*semitones);
        }
        PatchEdit::QuantiseClip {
            clip,
            grid,
            strength,
        } => {
            let at = clip_at(*clip)?;
            patch.clips.clips[at] =
                patch.clips.clips[at].quantised(*grid, strength.clamp(0.0, 1.0));
        }
        PatchEdit::LayerNames { first, second } => {
            patch.layers = Layers::new(first.trim(), second.trim())
                .ok_or_else(|| "a layer's name is at most 32 letters".to_owned())?;
        }
        PatchEdit::Instrument {
            oscillator: index,
            instrument,
            layout,
        } => {
            let at = oscillator(*index)?;
            let layout = layout.layout();
            if !instrument.is_empty() {
                if !layout.is_sound() {
                    return Err("that layout cannot be rendered".to_owned());
                }
                if wavelyne_dsp::secretarium::find(instrument).is_none() {
                    return Err("that instrument is not in the library".to_owned());
                }
            }
            let osc = &mut patch.samples.oscillators[at];
            osc.instrument.clone_from(instrument);
            osc.layout = layout;
        }
        PatchEdit::SampleRoot {
            oscillator: index,
            root,
        } => {
            let at = oscillator(*index)?;
            if !root.is_finite() || !(0.0..=127.0).contains(root) {
                return Err("a root is a note from 0 to 127".to_owned());
            }
            patch.samples.oscillators[at].root = *root;
        }
        PatchEdit::SampleEdits {
            oscillator: index,
            edits,
        } => {
            let at = oscillator(*index)?;
            let operations = &mut patch.samples.oscillators[at].operations;
            operations.fade_in = edits.fade_in.clamp(0.0, 10.0);
            operations.fade_out = edits.fade_out.clamp(0.0, 10.0);
            operations.normalise = edits.normalise;
            operations.reverse = edits.reverse;
            let start = edits.trim_start.clamp(0.0, 1.0);
            operations.trim_start = start;
            operations.trim_end = edits.trim_end.clamp(start, 1.0);
        }
        PatchEdit::SpectralMask {
            oscillator: index,
            mask,
        } => {
            let at = oscillator(*index)?;
            patch.spectral.masks[at] = match mask {
                None => None,
                Some(points) => Some(
                    <[u8; MASK_POINTS]>::try_from(points.as_slice())
                        .map_err(|_| "a mask has sixty-four points".to_owned())?,
                ),
            };
        }
        PatchEdit::ClearImage => patch.spectral.image = None,
        PatchEdit::DrawLfo { lfo, points } => {
            let at = usize::from(*lfo);
            let slot = patch
                .lfos
                .drawn
                .get_mut(at)
                .ok_or_else(|| "there is no such LFO".to_owned())?;
            *slot = shape_of(points, "an LFO's shape")?;
        }
        PatchEdit::ClearTuning => patch.tuning = TuningData::default(),
        PatchEdit::XyTarget {
            oscillator: index,
            target,
        } => {
            let at = oscillator(*index)?;
            let target = target.unwrap_or(NO_TARGET);
            let sound = target == NO_TARGET
                || wavelyne_dsp::devices::wavetable::engine::params::PARAMS
                    .get(usize::from(target))
                    .is_some_and(|param| param.modulatable);
            if !sound {
                return Err("that control cannot be moved by the X/Y point".to_owned());
            }
            patch.granular.xy_targets[at] = target;
        }
        PatchEdit::DrawMseg { mseg, envelope } => {
            let slot = patch
                .envelopes
                .msegs
                .get_mut(usize::from(*mseg))
                .ok_or_else(|| "there is no such multi-segment envelope".to_owned())?;
            *slot = envelope.as_ref().map(MsegDrawing::mseg).transpose()?;
        }
        PatchEdit::DrawTracker { tracker, points } => {
            let curve = shape_of(points, "a tracker's curve")?;
            *patch
                .envelopes
                .trackers
                .get_mut(usize::from(*tracker))
                .ok_or_else(|| "there is no such tracker".to_owned())? = curve;
        }
        PatchEdit::VoiceTable { rows } => {
            if rows.len() > VOICE_ROWS {
                return Err("the voice table has at most thirty-two rows".to_owned());
            }
            if rows
                .iter()
                .any(|row| !row.a.is_finite() || !row.b.is_finite())
            {
                return Err("a voice table's value is a number".to_owned());
            }
            patch.envelopes.voice_table = rows
                .iter()
                .map(|row| [row.a.clamp(-1.0, 1.0), row.b.clamp(-1.0, 1.0)])
                .collect();
        }
        PatchEdit::DrawWarpCurve {
            oscillator: index,
            slot,
            points,
        } => {
            let at = oscillator(*index)?;
            let curve = shape_of(points, "a Curve Map")?;
            *patch.envelopes.warp_curves[at]
                .get_mut(usize::from(*slot))
                .ok_or_else(|| "an oscillator has two warp slots".to_owned())? = curve;
        }
        PatchEdit::SetSlices {
            oscillator: index,
            slices,
        } => {
            let at = oscillator(*index)?;
            patch.samples.oscillators[at].slices = slices_of(slices)?;
        }
    }
    Ok(())
}

/// ⛔ Slices as the sample keeps them: each a share `0 ..= 1`, in order, none twice, at most
/// [`MAX_SLICES`].
///
/// # Errors
/// A start that is no number, or too many.
pub fn slices_of(starts: &[f32]) -> Result<Vec<f32>, String> {
    if starts.len() > MAX_SLICES {
        return Err("a sample has at most 256 slices".to_owned());
    }
    if starts.iter().any(|start| !start.is_finite()) {
        return Err("a slice starts at a number".to_owned());
    }
    let mut kept: Vec<f32> = starts.iter().map(|start| start.clamp(0.0, 1.0)).collect();
    kept.sort_by(f32::total_cmp);
    kept.dedup_by(|later, earlier| *later <= *earlier);
    Ok(kept)
}

/// A pattern's place and a lane, checked.
fn pattern_lane(pattern: u8, lane: u8) -> Result<(usize, Lane), String> {
    let index = usize::from(pattern);
    if index >= PATTERNS {
        return Err("there is no such pattern".to_owned());
    }
    let lane = *Lane::ALL
        .get(usize::from(lane))
        .filter(|_| usize::from(lane) < LANES)
        .ok_or_else(|| "there is no such lane".to_owned())?;
    Ok((index, lane))
}

/// ⛔⛔ **A patch written back as `device`'s own data — one edit of the device's grain, and THE
/// ONE DOOR a patch is written through** (`a_patch_is_written_through_one_door`): held to the
/// synth's own cap, and read back once.
pub(super) fn write(
    track: &wavelyne_project::track::Track,
    device: DeviceId,
    patch: &PatchState,
) -> Result<wavelyne_project::op::Edit, String> {
    let bytes = patch.encode();
    if bytes.len() > MAX_BYTES {
        return Err("the synth's patch data is full".to_owned());
    }
    // ⚠ Read back once: what is written is what the device will read.
    PatchState::decode(&bytes).map_err(|_| UNREADABLE.to_owned())?;
    wavelyne_project::chain::set_device_state(track, device, bytes)
        .ok_or_else(|| "that device's data cannot be changed".to_owned())
}

/// ⛔⛔ **One edit of the patch on `device`, as one undo step.**
///
/// # Errors
/// No such track or device, a blob that does not read, or an edit the patch refuses.
pub fn gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    edit: &PatchEdit,
) -> Result<Gesture, String> {
    let (held_track, held) = found(project, track, device)?;
    let mut patch = patch_of(held)?;
    apply(&mut patch, edit)?;
    Ok((
        OpKind::EditDeviceParam,
        vec![write(held_track, device, &patch)?],
    ))
}

/// ⛔ A patch made whole from a tuning file's text — the scale, and a keyboard map's if given.
///
/// # Errors
/// The file's own refusal, in words.
pub fn tuning_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    scale: &str,
    map: Option<&str>,
) -> Result<Gesture, String> {
    let (scale, map) = scale_and_map(scale, map)?;
    let (held_track, held) = found(project, track, device)?;
    let mut patch = patch_of(held)?;
    let tuning = TuningData {
        scale: Some(scale),
        map,
    };
    tuning
        .tuning()
        .map_err(|_| super::refusals::tuning(&ScalaError::ReferenceUnmapped))?;
    patch.tuning = tuning;
    Ok((
        OpKind::EditDeviceParam,
        vec![write(held_track, device, &patch)?],
    ))
}

/// ⛔ **A scale file and its keyboard map, read** — each refusal keyed, its line as its argument
/// (TASK-676.2: it was Rust's debug text).
///
/// # Errors
/// The file's refusal ([`super::refusals::tuning`]).
pub fn scale_and_map(
    scale: &str,
    map: Option<&str>,
) -> Result<(Scale, Option<KeyboardMap>), String> {
    let scale = Scale::parse(scale).map_err(|error| super::refusals::tuning(&error))?;
    let map = map
        .map(KeyboardMap::parse)
        .transpose()
        .map_err(|error| super::refusals::tuning(&error))?;
    Ok((scale, map))
}

/// ⛔ A picture read for the patch's spectral image — off the session's lock: a PNG of up to
/// 32 MB is decoded here, before the edit is planned.
///
/// # Errors
/// The picture's own refusal, keyed ([`super::refusals::picture`]).
pub fn read_image(png: &[u8]) -> Result<SpectralImage, String> {
    wavelyne_dsp::devices::wavetable::spectral::read_png(png).map_err(super::refusals::picture)
}

/// ⛔ A patch with `image` as its spectral image — one undo step.
///
/// # Errors
/// No such track or device, or a blob that does not read.
pub fn image_gesture(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    image: SpectralImage,
) -> Result<Gesture, String> {
    let (held_track, held) = found(project, track, device)?;
    let mut patch = patch_of(held)?;
    patch.spectral.image = Some(image);
    Ok((
        OpKind::EditDeviceParam,
        vec![write(held_track, device, &patch)?],
    ))
}

/// The multisamples held for the faces' oscillators, by device and oscillator.
type Held = Mutex<HashMap<(DeviceId, usize), Arc<Multisample>>>;

fn held() -> &'static Held {
    static HELD: OnceLock<Held> = OnceLock::new();
    HELD.get_or_init(|| Mutex::new(HashMap::new()))
}

/// ⛔⛔ **A library multisample made before its edit lands** — rendered (seconds of the synth) on
/// the caller's worker, never the device thread, and held for `device`'s oscillator so the plan
/// the edit causes finds it made (`kinds::multisample::prepared` answers what anything still
/// holds). An edit that is not an instrument's, or takes one off, prepares nothing.
///
/// # Errors
/// An instrument the library cannot render with that layout.
pub fn prepare(device: DeviceId, edit: &PatchEdit) -> Result<(), String> {
    let PatchEdit::Instrument {
        oscillator: index,
        instrument,
        layout,
    } = edit
    else {
        return Ok(());
    };
    let at = oscillator(*index)?;
    let mut kept = held().lock().unwrap_or_else(PoisonError::into_inner);
    if instrument.is_empty() {
        kept.remove(&(device, at));
        return Ok(());
    }
    drop(kept);
    let layout = layout.layout();
    if !layout.is_sound() {
        return Err("that layout cannot be rendered".to_owned());
    }
    let made = multisample::prepared(instrument, &layout)
        .ok_or_else(|| "that instrument renders no sound".to_owned())?;
    held()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert((device, at), made);
    Ok(())
}

/// ⛔⛔ **Every library multisample a project's synths play, made before the project is heard**
/// (TASK-674): each Wavelyne Wavetable's oscillators that name a library instrument rendered
/// (or found made) HERE — on the caller's worker, as a project opens — and held for that
/// device's oscillator, so the plan the opened project causes finds every one made
/// (`kinds::multisample::prepared` answers what anything still holds) and the device thread
/// renders none. ⚠ Different instruments render side by side, on up to four workers.
///
/// What was held for a device this project does not have is let go — the last project's
/// instruments are not kept for ever. A synth whose patch does not read, or an instrument the
/// library cannot render with its layout, is passed over: its device plays it as it would have.
///
/// Answers how many oscillators' instruments are held.
pub fn prepare_project(project: &Project) -> usize {
    prepare_instruments(instruments_of(project))
}

/// ⛔ **What a project's synths ask of the library** — read under the session's lock, cheaply
/// (each synth's patch decoded, nothing rendered), for [`prepare_instruments`] to render outside
/// it.
#[derive(Clone, Debug, Default)]
pub struct Instruments {
    /// Each instrument wanted: the device's oscillator, the instrument and its layout.
    wanted: Vec<((DeviceId, usize), String, Layout)>,
    /// Every device the project has, so what was held for others is let go.
    devices: Vec<DeviceId>,
}

/// ⛔ The library instruments `project`'s synths play ([`Instruments`]).
#[must_use]
pub fn instruments_of(project: &Project) -> Instruments {
    let mut found = Instruments::default();
    for track in project.tracks() {
        for device in &track.chain.devices {
            found.devices.push(device.id);
            if !crate::plugins::is_stock(device, super::TYPE_ID) || device.state.is_empty() {
                continue;
            }
            let Ok(patch) = PatchState::decode(&device.state) else {
                continue;
            };
            for (at, osc) in patch.samples.oscillators.iter().enumerate() {
                if !osc.instrument.is_empty() && osc.layout.is_sound() {
                    found
                        .wanted
                        .push(((device.id, at), osc.instrument.clone(), osc.layout));
                }
            }
        }
    }
    found
}

/// ⛔⛔ **The instruments [`instruments_of`] found, rendered (or found made) and held** — on the
/// caller's worker, OUTSIDE the session's lock ([`prepare_project`]'s whole story).
///
/// Answers how many oscillators' instruments are held.
pub fn prepare_instruments(found: Instruments) -> usize {
    let Instruments { wanted, devices } = found;
    // ⚠ Each distinct instrument and layout rendered once, outside the lock, side by side.
    let mut distinct: Vec<(String, Layout)> = Vec::new();
    for (_, id, layout) in &wanted {
        if !distinct
            .iter()
            .any(|(known, held)| known == id && held == layout)
        {
            distinct.push((id.clone(), *layout));
        }
    }
    let workers = distinct.len().clamp(1, 4);
    let made: Vec<(String, Layout, Arc<Multisample>)> = std::thread::scope(|scope| {
        let chunks: Vec<_> = distinct
            .chunks(distinct.len().div_ceil(workers).max(1))
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .filter_map(|(id, layout)| {
                            multisample::prepared(id, layout)
                                .map(|made| (id.clone(), *layout, made))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        chunks
            .into_iter()
            .filter_map(|worker| worker.join().ok())
            .flatten()
            .collect()
    });
    let mut kept = held().lock().unwrap_or_else(PoisonError::into_inner);
    kept.retain(|(device, _), _| devices.contains(device));
    let mut count = 0;
    for (key, id, layout) in wanted {
        if let Some((_, _, multisample)) = made
            .iter()
            .find(|(known, held, _)| *known == id && *held == layout)
        {
            kept.insert(key, Arc::clone(multisample));
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_dsp::devices::wavetable::engine::modulation::Matrix;
    use wavelyne_dsp::devices::wavetable::engine::params::filter;

    fn assign(patch: &mut PatchState, source: u16, destination: usize, amount: f32) {
        apply(
            patch,
            &PatchEdit::Assign {
                source,
                destination: u16::try_from(destination).expect("small"),
                amount,
            },
        )
        .expect("assigned");
    }

    /// ⛔ A source dropped on a control is a slot; dropped again it moves that slot's amount;
    /// a control the matrix cannot move is refused and the patch is as it was.
    #[test]
    fn a_drop_is_a_slot_and_a_second_drop_its_amount() {
        let mut patch = PatchState::default();
        let cutoff = filter::index(0, filter::CUTOFF);
        assign(&mut patch, SourceId::LFO1.0, cutoff, 0.5);
        assign(&mut patch, SourceId::LFO1.0, cutoff, -0.25);
        let view = view_of(&patch);
        assert_eq!(view.matrix.len(), 1);
        assert!((view.matrix[0].amount + 0.25).abs() < f32::EPSILON);
        let fixed = wavelyne_dsp::devices::wavetable::engine::params::PARAMS
            .iter()
            .position(|param| !param.modulatable)
            .expect("a fixed control");
        let before = patch.clone();
        assert!(apply(
            &mut patch,
            &PatchEdit::Assign {
                source: SourceId::LFO1.0,
                destination: u16::try_from(fixed).expect("small"),
                amount: 1.0
            }
        )
        .is_err());
        assert_eq!(patch, before);
    }

    /// ⛔ A module added, moved, switched and turned, then taken out — the rack's own data.
    #[test]
    fn a_rack_takes_its_modules() {
        let mut patch = PatchState::default();
        for kind in [units::SHIFTER, "chorus"] {
            apply(
                &mut patch,
                &PatchEdit::AddModule {
                    rack: 0,
                    kind: kind.to_owned(),
                    band: None,
                },
            )
            .expect("added");
        }
        let at = ModulePath {
            rack: 0,
            module: 1,
            band: None,
        };
        apply(&mut patch, &PatchEdit::MoveModule { at, to: 0 }).expect("moved");
        let view = view_of(&patch);
        assert_eq!(view.racks[0][0].kind, "chorus");
        assert!(!view.racks[0][0].unit);
        assert_eq!(view.racks[0][1].kind, units::SHIFTER);
        let first = ModulePath { module: 0, ..at };
        apply(
            &mut patch,
            &PatchEdit::ModuleOn {
                at: first,
                on: false,
            },
        )
        .expect("off");
        apply(
            &mut patch,
            &PatchEdit::ModuleControl {
                at: ModulePath { module: 1, ..at },
                control: 0,
                value: 1e9,
            },
        )
        .expect("turned");
        let view = view_of(&patch);
        assert!(!view.racks[0][0].on);
        let shift = &view.racks[0][1].controls[0];
        assert!((shift.value - shift.max).abs() < 1e-9, "held to its range");
        assert!(apply(
            &mut patch,
            &PatchEdit::AddModule {
                rack: 0,
                kind: "no_such_device".to_owned(),
                band: None
            }
        )
        .is_err());
        apply(&mut patch, &PatchEdit::RemoveModule { at: first }).expect("taken out");
        assert_eq!(view_of(&patch).racks[0].len(), 1);
    }

    /// ⛔ A splitter's bands hold modules of their own, never another splitter.
    #[test]
    fn a_splitters_bands_hold_their_own() {
        let mut patch = PatchState::default();
        let add = |kind: &str, band: Option<(u16, u8)>| PatchEdit::AddModule {
            rack: 1,
            kind: kind.to_owned(),
            band,
        };
        apply(&mut patch, &add(units::SPLIT, None)).expect("a splitter");
        apply(&mut patch, &add("chorus", Some((0, 2)))).expect("into band 3");
        assert!(apply(&mut patch, &add(units::SPLIT, Some((0, 0)))).is_err());
        let view = view_of(&patch);
        assert_eq!(view.racks[1][0].bands.len(), 3);
        assert_eq!(view.racks[1][0].bands[2][0].kind, "chorus");
    }

    /// ⛔ A pattern's step is held to its lane's range; a clip's notes are the engine's checks'.
    #[test]
    fn patterns_and_clips_are_held_to_their_rules() {
        let mut patch = PatchState::default();
        apply(
            &mut patch,
            &PatchEdit::PatternStep {
                pattern: 2,
                lane: 1,
                step: 0,
                value: 500,
            },
        )
        .expect("a step");
        assert_eq!(view_of(&patch).patterns[2].lanes[1][0], 127);
        apply(
            &mut patch,
            &PatchEdit::PatternLength {
                pattern: 2,
                lane: 0,
                length: 8,
            },
        )
        .expect("a length");
        assert_eq!(view_of(&patch).patterns[2].lanes[0].len(), 8);
        let note = ClipNoteView {
            start: 0,
            length: 96,
            pitch: 60,
            velocity: 100,
        };
        apply(
            &mut patch,
            &PatchEdit::SetClip {
                clip: 0,
                length: 384,
                notes: vec![note],
            },
        )
        .expect("a clip");
        apply(
            &mut patch,
            &PatchEdit::TransposeClip {
                clip: 0,
                semitones: 7,
            },
        )
        .expect("moved");
        assert_eq!(view_of(&patch).clips[0].notes[0].pitch, 67);
        let late = ClipNoteView { start: 400, ..note };
        assert!(apply(
            &mut patch,
            &PatchEdit::SetClip {
                clip: 0,
                length: 384,
                notes: vec![late]
            }
        )
        .is_err());
    }

    /// ⛔ Every edit's patch is one the device reads whole.
    #[test]
    fn what_is_written_reads_back() {
        let mut patch = PatchState::default();
        assign(
            &mut patch,
            SourceId::MACRO1.0,
            filter::index(1, filter::CUTOFF),
            1.0,
        );
        apply(
            &mut patch,
            &PatchEdit::DrawLfo {
                lfo: 3,
                points: vec![
                    ShapePointView {
                        t: 0.0,
                        y: -1.0,
                        curve: 0.0,
                        step: false,
                    },
                    ShapePointView {
                        t: 0.5,
                        y: 1.0,
                        curve: 0.4,
                        step: true,
                    },
                ],
            },
        )
        .expect("drawn");
        apply(
            &mut patch,
            &PatchEdit::LayerNames {
                first: "Pad".to_owned(),
                second: "Pluck".to_owned(),
            },
        )
        .expect("named");
        let read = PatchState::decode(&patch.encode()).expect("whole");
        assert_eq!(read, patch);
        let view = view_of(&read);
        assert_eq!(view.drawn[3].len(), 2);
        assert_eq!(view.layers, vec!["Pad".to_owned(), "Pluck".to_owned()]);
    }

    /// ⛔ The catalogue offers every source but none, the rack's units first, and pitched
    /// instruments only.
    #[test]
    fn the_catalogue_offers_what_can_be_chosen() {
        let catalogue = catalogue();
        assert_eq!(catalogue.sources.len(), SOURCE_NAMES.len() - 1);
        assert!(catalogue.units[0].unit && catalogue.units[0].kind == units::SPLIT);
        assert!(catalogue.units.iter().any(|unit| unit.kind == "chorus"));
        assert!(!catalogue.instruments.is_empty());
        assert!(!catalogue.formulas.is_empty());
    }

    /// ⛔⛔ **A library multisample is made before its edit lands, and held**: what the device's
    /// `load_state` then asks for (`multisample::prepared`) is the very one made here — so the
    /// device thread renders nothing. Taking the instrument off lets it go; any other edit
    /// prepares nothing.
    #[test]
    fn an_instrument_is_made_before_its_edit_and_found_made() {
        let device = DeviceId::new();
        prepare(device, &PatchEdit::ClearImage).expect("nothing to prepare");
        let instrument = catalogue().instruments[0].id.clone();
        let layout = LayoutView {
            step: 12,
            low: 60,
            high: 60,
            layers: 1,
            takes: 1,
            hold: 0.25,
        };
        let edit = PatchEdit::Instrument {
            oscillator: 1,
            instrument: instrument.clone(),
            layout,
        };
        prepare(device, &edit).expect("rendered");
        let made = held()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(device, 1))
            .cloned()
            .expect("held for the device's oscillator");
        let found = multisample::prepared(&instrument, &layout.layout()).expect("found");
        assert!(
            Arc::ptr_eq(&made, &found),
            "the device finds the one made here"
        );
        let off = PatchEdit::Instrument {
            oscillator: 1,
            instrument: String::new(),
            layout,
        };
        prepare(device, &off).expect("taken off");
        assert!(!held()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&(device, 1)));
        let past = PatchEdit::Instrument {
            oscillator: 7,
            instrument,
            layout,
        };
        assert!(prepare(device, &past).is_err());
    }

    /// ⛔ TASK-674: a multi-segment envelope is drawn by its nodes and loop, read back as drawn,
    /// set back to the default shape by none; a drawing the engine refuses (a loop past its
    /// last segment, a kind it has not) leaves the patch as it was.
    #[test]
    fn a_multi_segment_envelope_is_drawn_and_set_back() {
        let mut patch = PatchState::default();
        let node = |duration: f32, level: f32, kind: u8| MsegNodeView {
            duration,
            level,
            kind,
            curve: 0.25,
            setting: 0.5,
        };
        let drawing = MsegDrawing {
            start: -0.5,
            nodes: vec![node(0.1, 1.0, 0), node(0.5, -1.0, 4), node(0.25, 0.0, 9)],
            loop_start: 1,
            loop_end: 2,
        };
        apply(
            &mut patch,
            &PatchEdit::DrawMseg {
                mseg: 2,
                envelope: Some(drawing.clone()),
            },
        )
        .expect("drawn");
        let view = view_of(&PatchState::decode(&patch.encode()).expect("whole"));
        assert!(view.msegs[2].drawn);
        assert_eq!(view.msegs[2].drawing, drawing);
        assert!(!view.msegs[0].drawn);
        assert_eq!(view.msegs[0].drawing.nodes.len(), 4, "the default shape's");
        let before = patch.clone();
        for bad in [
            MsegDrawing {
                loop_end: 3,
                ..drawing.clone()
            },
            MsegDrawing {
                nodes: vec![node(0.1, 1.0, 10)],
                loop_start: 0,
                loop_end: 0,
                ..drawing.clone()
            },
        ] {
            assert!(apply(
                &mut patch,
                &PatchEdit::DrawMseg {
                    mseg: 2,
                    envelope: Some(bad)
                }
            )
            .is_err());
            assert_eq!(patch, before);
        }
        apply(
            &mut patch,
            &PatchEdit::DrawMseg {
                mseg: 2,
                envelope: None,
            },
        )
        .expect("set back");
        assert!(!view_of(&patch).msegs[2].drawn);
        assert!(apply(
            &mut patch,
            &PatchEdit::DrawMseg {
                mseg: 4,
                envelope: None
            }
        )
        .is_err());
    }

    /// ⛔ TASK-674: a tracker's curve, the voice table and a warp slot's Curve Map are drawn,
    /// read back whole, and taken off; the voice table is held to its range and its size.
    #[test]
    fn trackers_the_voice_table_and_a_curve_map_are_drawn() {
        let mut patch = PatchState::default();
        let points = vec![
            ShapePointView {
                t: 0.0,
                y: 1.0,
                curve: 0.0,
                step: false,
            },
            ShapePointView {
                t: 1.0,
                y: -1.0,
                curve: -0.5,
                step: false,
            },
        ];
        apply(
            &mut patch,
            &PatchEdit::DrawTracker {
                tracker: 3,
                points: points.clone(),
            },
        )
        .expect("a tracker");
        apply(
            &mut patch,
            &PatchEdit::DrawWarpCurve {
                oscillator: 2,
                slot: 1,
                points: points.clone(),
            },
        )
        .expect("a curve map");
        apply(
            &mut patch,
            &PatchEdit::VoiceTable {
                rows: vec![
                    VoiceRowView { a: 2.0, b: -0.5 },
                    VoiceRowView { a: 0.0, b: 0.25 },
                ],
            },
        )
        .expect("a voice table");
        let view = view_of(&PatchState::decode(&patch.encode()).expect("whole"));
        assert_eq!(view.trackers[3], points);
        assert_eq!(view.warp_curves.len(), 6);
        assert_eq!(view.warp_curves[5], points);
        assert!(view.warp_curves[4].is_empty());
        assert_eq!(
            view.voice_table,
            vec![
                VoiceRowView { a: 1.0, b: -0.5 },
                VoiceRowView { a: 0.0, b: 0.25 }
            ]
        );
        assert!(apply(
            &mut patch,
            &PatchEdit::VoiceTable {
                rows: vec![VoiceRowView { a: 0.0, b: 0.0 }; 33]
            }
        )
        .is_err());
        assert!(apply(
            &mut patch,
            &PatchEdit::DrawWarpCurve {
                oscillator: 0,
                slot: 2,
                points: points.clone()
            }
        )
        .is_err());
        apply(
            &mut patch,
            &PatchEdit::DrawWarpCurve {
                oscillator: 2,
                slot: 1,
                points: Vec::new(),
            },
        )
        .expect("taken off");
        apply(&mut patch, &PatchEdit::VoiceTable { rows: Vec::new() }).expect("taken off");
        let view = view_of(&patch);
        assert!(view.warp_curves[5].is_empty());
        assert!(view.voice_table.is_empty());
    }

    /// ⛔ TASK-674: slices are kept in order, once each, inside the sample — a start that is no
    /// number, or too many, refused.
    #[test]
    fn slices_are_kept_in_order_once_each() {
        let mut patch = PatchState::default();
        apply(
            &mut patch,
            &PatchEdit::SetSlices {
                oscillator: 1,
                slices: vec![0.5, 0.0, 0.25, 0.25, 2.0],
            },
        )
        .expect("sliced");
        let view = view_of(&PatchState::decode(&patch.encode()).expect("whole"));
        assert_eq!(view.samples[1].slice_starts, vec![0.0, 0.25, 0.5, 1.0]);
        assert_eq!(view.samples[1].slices, 4);
        assert!(slices_of(&[f32::NAN]).is_err());
        assert!(slices_of(&vec![0.5; 257]).is_err());
        assert!(apply(
            &mut patch,
            &PatchEdit::SetSlices {
                oscillator: 3,
                slices: Vec::new()
            }
        )
        .is_err());
    }

    /// ⛔⛔ **A project's library multisamples are made as it opens** (TASK-674): every synth's
    /// oscillator that names an instrument is held, made, for its device — the very one the
    /// device's `load_state` then finds, so the device thread renders nothing; a project that
    /// no longer has the device lets it go.
    #[test]
    fn a_projects_instruments_are_made_as_it_opens() {
        use wavelyne_project::ops;
        use wavelyne_project::track::{Track, TrackKind};
        use wavelyne_project::AuthorId;
        let instrument = catalogue().instruments[0].id.clone();
        let layout = LayoutView {
            step: 12,
            low: 48,
            high: 48,
            layers: 1,
            takes: 1,
            hold: 0.25,
        };
        let mut patch = PatchState::default();
        apply(
            &mut patch,
            &PatchEdit::Instrument {
                oscillator: 2,
                instrument: instrument.clone(),
                layout,
            },
        )
        .expect("an instrument");
        let mut device = crate::plugins::stock_device(super::super::TYPE_ID).expect("the synth");
        device.state = patch.encode();
        let id = device.id;
        let mut project = Project::new(AuthorId::new(), "Open", 0);
        let mut track = Track::new(TrackKind::Midi, "Keys");
        track.chain.devices.push(device);
        project.commit(ops::add_track(track), 0).expect("a track");
        assert_eq!(prepare_project(&project), 1);
        let made = held()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(id, 2))
            .cloned()
            .expect("held for the device's oscillator");
        let found = multisample::prepared(&instrument, &layout.layout()).expect("found");
        assert!(
            Arc::ptr_eq(&made, &found),
            "the device finds the one made here"
        );
        let empty = Project::new(AuthorId::new(), "Empty", 0);
        assert_eq!(prepare_project(&empty), 0);
        assert!(!held()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&(id, 2)));
    }

    /// ⛔ Matrix slot views carry a slot through and back unchanged.
    #[test]
    fn a_slot_view_round_trips() {
        let slot = Slot::new(SourceId::ENV1, 12, 0.3);
        let shape = Shaping {
            quantize: 4,
            locked: true,
            ..Shaping::default()
        };
        let (back, shaped) = MatrixSlotView::of(&slot, &shape).parts();
        assert_eq!(back, slot);
        assert_eq!(shaped, shape);
        let _ = Matrix::new(vec![back]).expect("sound");
    }

    // ── How much a patch holds (the gates of M12–M14, 2026-11-16) ───────────

    /// The roster's device with the most controls a rack may host: the heaviest module there is.
    fn heaviest_hosted() -> &'static str {
        units::hostable_devices()
            .max_by_key(|spec| spec.params.len())
            .expect("a rack hosts something")
            .type_id
    }

    /// Sixteen routes on the module at `at`, each on a control of its own.
    fn sixteen_routes(patch: &mut PatchState, at: ModulePath) {
        let routes = (0..MAX_ROUTES)
            .map(|n| RouteView {
                control: u16::try_from(n).expect("small"),
                source: u8::try_from(n % SOURCES.len()).expect("small"),
                amount: 0.5,
            })
            .collect();
        apply(patch, &PatchEdit::ModuleRoutes { at, routes }).expect("sixteen routes");
    }

    /// ⛔⛔ **ALL THREE RACKS FULL OF THE HEAVIEST DEVICE FIT BESIDE EVERYTHING THE SYNTH DRAWS.**
    ///
    /// ▶ The other half of `wavelyne-wavetable`'s
    /// `every_editor_of_its_own_at_its_fullest_fits_with_the_racks_room_left`: that one holds the
    /// synth's own sections under `OWN_BYTES`, this one holds the racks' sixteen slots, every
    /// one the roster's widest device with sixteen routes, inside what `OWN_BYTES` leaves. So a
    /// patch with every editor full AND every rack slot taken is one the synth reads.
    ///
    /// ⚠ **Not a splitter's bands.** A splitter holds three bands of eight, and sixteen
    /// splitters a rack: 1,200 devices in one synth is nothing a blob should promise. Past the
    /// cap a patch says it is full (`a_patch_that_is_full_says_so_and_one_that_fits_is_written`).
    #[test]
    fn three_racks_of_sixteen_of_the_heaviest_device_fit_in_what_is_left() {
        use wavelyne_dsp::devices::wavetable::engine::state::rack::RACKS;
        use wavelyne_dsp::devices::wavetable::engine::state::OWN_BYTES;
        let kind = heaviest_hosted();
        let mut patch = PatchState::default();
        for rack in 0..u8::try_from(RACKS).expect("small") {
            for module in 0..u16::try_from(MAX_MODULES).expect("small") {
                apply(
                    &mut patch,
                    &PatchEdit::AddModule {
                        rack,
                        kind: kind.to_owned(),
                        band: None,
                    },
                )
                .expect("a module");
                sixteen_routes(
                    &mut patch,
                    ModulePath {
                        rack,
                        module,
                        band: None,
                    },
                );
            }
        }
        let racks = patch.rack.encode().len();
        let room = MAX_BYTES.saturating_sub(OWN_BYTES);
        assert!(
            racks <= room,
            "three racks of sixteen {kind} are {racks} bytes; the synth's own leaves {room}"
        );
        let blob = patch.encode();
        assert_eq!(PatchState::decode(&blob).as_ref(), Ok(&patch));
        // ⚠ And the synth itself takes it: forty-eight hosted devices built and installed.
        let mut synth = registry::build(super::super::TYPE_ID, 48_000.0, 512).expect("the synth");
        assert!(synth.load_state(&blob), "the synth reads the patch");
    }

    /// ⛔⛔ **A PATCH THAT IS FULL SAYS SO, AND NOTHING IS WRITTEN; ONE THAT FITS IS WRITTEN AND
    /// READS BACK.** Splitters' bands are filled with the heaviest device until the next one
    /// would pass the cap: that next one is refused in the synth's own words, through the door
    /// the page uses, and a small edit to the same patch still lands.
    #[test]
    fn a_patch_that_is_full_says_so_and_one_that_fits_is_written() {
        use wavelyne_project::ops;
        use wavelyne_project::track::{Track, TrackKind};
        use wavelyne_project::AuthorId;
        let kind = heaviest_hosted();
        let mut patch = PatchState::default();
        let mut one_too_many = None;
        'filling: for splitter in 0..u16::try_from(MAX_MODULES).expect("small") {
            apply(
                &mut patch,
                &PatchEdit::AddModule {
                    rack: 0,
                    kind: units::SPLIT.to_owned(),
                    band: None,
                },
            )
            .expect("a splitter");
            for band in 0..3_u8 {
                for _ in 0..8 {
                    let edit = PatchEdit::AddModule {
                        rack: 0,
                        kind: kind.to_owned(),
                        band: Some((splitter, band)),
                    };
                    let mut next = patch.clone();
                    apply(&mut next, &edit).expect("the rack's own rules allow it");
                    if next.encode().len() > MAX_BYTES {
                        one_too_many = Some(edit);
                        break 'filling;
                    }
                    patch = next;
                }
            }
        }
        let one_too_many = one_too_many.expect("splitters' bands can hold more than a blob does");
        let mut device = crate::plugins::stock_device(super::super::TYPE_ID).expect("the synth");
        device.state = patch.encode();
        let id = device.id;
        let mut project = Project::new(AuthorId::new(), "Full", 0);
        let mut track = Track::new(TrackKind::Midi, "Keys");
        let track_id = track.id;
        track.chain.devices.push(device);
        project.commit(ops::add_track(track), 0).expect("a track");

        let refused = gesture(&project, track_id, id, &one_too_many);
        assert_eq!(
            refused.err().as_deref(),
            Some("the synth's patch data is full")
        );

        let fits = PatchEdit::ModuleOn {
            at: ModulePath {
                rack: 0,
                module: 0,
                band: None,
            },
            on: false,
        };
        let landed = gesture(&project, track_id, id, &fits).expect("it fits");
        project.commit(landed, 1).expect("the edit lands");
        let (_, held) = found(&project, track_id, id).expect("the synth");
        assert!(held.state.len() <= MAX_BYTES);
        let read = patch_of(held).expect("what was written reads back");
        assert!(!read.rack.chains[0].modules[0].on);
    }

    /// ⛔⛔ **ONE DOOR WRITES A PATCH** (*never two of the same*).
    ///
    /// ▶ The table editor's save (`editor::save_gesture`) wrote the patch through the project's
    /// door itself, held only to the project's bound for any device's data, which was eight
    /// times the synth's own: a kept table on a patch near its cap wrote a blob the synth's
    /// reader then refused whole, and every edit after it answered that the patch was
    /// unreadable. `write` holds the synth's cap and reads the blob back once; nothing else in
    /// this module may name the project's door.
    #[test]
    fn a_patch_is_written_through_one_door() {
        const DOOR: &str = "set_device_state(";
        for (file, source) in [
            ("editor.rs", include_str!("editor.rs")),
            ("live.rs", include_str!("live.rs")),
            ("mod.rs", include_str!("mod.rs")),
            ("sample.rs", include_str!("sample.rs")),
            ("view.rs", include_str!("view.rs")),
        ] {
            assert!(
                !source.contains(DOOR),
                "{file} writes a patch itself: it goes through `patch::write`"
            );
        }
        let code = include_str!("patch.rs")
            .split("#[cfg(test)]")
            .next()
            .expect("the code before the tests");
        assert_eq!(code.matches(DOOR).count(), 1, "`write` is the one door");
    }
}
