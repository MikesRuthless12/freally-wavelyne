//! ⛔⛔ **WAVELYNE SHAPER'S FACE — ITS HALF HERE** (TASK-654).
//!
//! The shaper keeps its chain order, every drawn curve and its curve bank in its own block
//! (`wavelyne_dsp::devices::shaper::state`, read by `StockDevice::load_state`). This is the face's
//! half, the siren's way (`siren`):
//!
//! - [`view_of`]: the block as the shaper reads it, and what every lane of every band of every
//!   shaper PLAYS (its own curve, the band below's, or the kind's default) — so the face edits the
//!   curve that is sounding, never a guess at it;
//! - [`set_block_over`]: a whole new block, **one edit, one undo step**, built and checked by the
//!   device's own reader ([`Curve::from_points`], [`state::decode`]) and written only over the
//!   block the face built its change on, else a quiet "moved";
//! - [`trace`]: a curve as the audio thread reads it — sampled from the device's own [`Table`],
//!   so the line the face draws is the line the engine plays, jumps and all (one curve law);
//! - [`edit`]: the editor's tools (`Curve`'s own edits): flipped, repeated, nudged, quantised,
//!   scaled, normalised, eased, randomised, thinned, the three pens, a selection moved, scaled or
//!   skewed, and every abrupt change softened;
//! - [`from_recording`]: a curve read off a recording, the file's length one cycle;
//! - [`automation`]: a curve written out as an automation lane, one undo step.

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_dsp::devices::shaper::controls::{HAS_LANE_B, KINDS, KIND_IDS};
use wavelyne_dsp::devices::shaper::curve::{Curve, Pen, Point, Segment, Table, Transform};
use wavelyne_dsp::devices::shaper::state::{
    self, BankSlot, ShaperState, BANDS, BANK_SLOTS, LANES,
};
use wavelyne_project::automation::{AutomationPoint, AutomationTarget};
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::op::OpKind;
use wavelyne_project::ops::Gesture;
use wavelyne_project::track::{Device, Track};
use wavelyne_project::Project;

use crate::plugins::{device_in, is_stock};

/// Wavelyne Shaper's `type_id`.
pub const SHAPER: &str = "shaper";

/// The most cells a trace is sampled at — a table's own cells and its end.
pub const MAX_TRACE: usize = wavelyne_dsp::devices::shaper::curve::TABLE_SIZE + 1;

/// The longest stretch of a recording read into a curve, in seconds.
const LONGEST_RECORDING_S: f64 = 120.0;

/// The most cycles one automation write lays down.
pub const MAX_CYCLES: u32 = 256;

/// ⛔ **How a segment runs** — the device's nine ([`Segment`]), as the face names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ShaperSegment {
    /// A bow by the tension.
    Curve,
    /// Eased at both ends.
    SCurve,
    /// Held, then a jump at its own point.
    Hold,
    /// A power law.
    Power,
    /// Even steps.
    Stairs,
    /// Steps, each eased in.
    SmoothStairs,
    /// A train of square pulses.
    Pulse,
    /// Cosine swells.
    Wave,
    /// The line plus a half-sine arc.
    HalfSine,
}

impl From<Segment> for ShaperSegment {
    fn from(segment: Segment) -> Self {
        match segment {
            Segment::Curve => Self::Curve,
            Segment::SCurve => Self::SCurve,
            Segment::Hold => Self::Hold,
            Segment::Power => Self::Power,
            Segment::Stairs => Self::Stairs,
            Segment::SmoothStairs => Self::SmoothStairs,
            Segment::Pulse => Self::Pulse,
            Segment::Wave => Self::Wave,
            Segment::HalfSine => Self::HalfSine,
        }
    }
}

impl From<ShaperSegment> for Segment {
    fn from(segment: ShaperSegment) -> Self {
        match segment {
            ShaperSegment::Curve => Self::Curve,
            ShaperSegment::SCurve => Self::SCurve,
            ShaperSegment::Hold => Self::Hold,
            ShaperSegment::Power => Self::Power,
            ShaperSegment::Stairs => Self::Stairs,
            ShaperSegment::SmoothStairs => Self::SmoothStairs,
            ShaperSegment::Pulse => Self::Pulse,
            ShaperSegment::Wave => Self::Wave,
            ShaperSegment::HalfSine => Self::HalfSine,
        }
    }
}

/// ⛔ **One point of a curve** — where in the cycle, how high, and how the segment ending here runs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperPoint {
    /// Across the cycle, 0 → 1.
    pub x: f32,
    /// Up the graph, 0 → 1.
    pub y: f32,
    /// −1 → 1: the bend, or the count, of the segment ending here.
    pub tension: f32,
    /// The segment ending here.
    pub segment: ShaperSegment,
}

impl From<Point> for ShaperPoint {
    fn from(point: Point) -> Self {
        Self {
            x: point.x,
            y: point.y,
            tension: point.tension,
            segment: point.segment.into(),
        }
    }
}

impl From<ShaperPoint> for Point {
    fn from(point: ShaperPoint) -> Self {
        Self::shaped(point.x, point.y, point.segment.into(), point.tension)
    }
}

/// The sentence for points the shaper would refuse.
const UNSOUND: &str = "that curve is not one the shaper can play";

/// ⛔ **The device's own reading of `points`** — whole, or the sentence that says why not.
fn curve_of(points: &[ShaperPoint]) -> Result<Curve, String> {
    let points: Vec<Point> = points.iter().copied().map(Point::from).collect();
    Curve::from_points(&points).ok_or_else(|| UNSOUND.to_owned())
}

/// A curve's points as the face holds them.
fn points_of(curve: &Curve) -> Vec<ShaperPoint> {
    curve
        .points()
        .iter()
        .copied()
        .map(ShaperPoint::from)
        .collect()
}

/// ⛔ **One kind's drawn curves**: each band's own, or `None` (it plays the band below's, else the
/// kind's default). Lane B is drawn only by a kind with a second curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperLanes {
    /// Lane A, [`BANDS`] long.
    pub a: Vec<Option<Vec<ShaperPoint>>>,
    /// Lane B, [`BANDS`] long.
    pub b: Vec<Option<Vec<ShaperPoint>>>,
}

/// ⛔ **One slot of the curve bank**: a curve, and the shaper, lane and band it loads into.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperSlot {
    /// Which shaper, by its id.
    pub kind: String,
    /// Which lane (0 is A).
    pub lane: u8,
    /// Which band, or `None` for every band.
    pub band: Option<u8>,
    /// The curve.
    pub points: Vec<ShaperPoint>,
}

/// ⛔⛔ **The block, as the face edits it** — the chain's order, every drawn curve and the bank.
/// ⚠ The base of every write too: a write names the block it was built on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperBlock {
    /// The chain, first to last, as the kinds' ids — all eleven.
    pub order: Vec<String>,
    /// Each kind's drawn curves, in the kinds' own order.
    pub curves: Vec<ShaperLanes>,
    /// The bank, [`BANK_SLOTS`] long.
    pub bank: Vec<Option<ShaperSlot>>,
}

/// ⛔ One kind, as the face lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperKindInfo {
    /// Its id — its controls' prefix, and the word its curves are kept under.
    pub id: String,
    /// Whether it draws a second curve (lane B).
    pub has_lane_b: bool,
}

/// ⛔⛔ **What Wavelyne Shaper's face reads.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperView {
    /// The eleven kinds, in their own order.
    pub kinds: Vec<ShaperKindInfo>,
    /// The block the shaper holds — what the next write is built on.
    pub block: ShaperBlock,
    /// ⛔ **What each lane of each band plays**, `[kind][lane][band]`: its own curve, the band
    /// below's, or the kind's default — the curve the face shows and edits.
    pub playing: Vec<Vec<Vec<Vec<ShaperPoint>>>>,
    /// The most points one curve holds.
    pub max_points: u32,
}

/// ⛔ The kinds as the face lists them.
fn kinds() -> Vec<ShaperKindInfo> {
    KIND_IDS
        .iter()
        .zip(HAS_LANE_B)
        .map(|(id, has_lane_b)| ShaperKindInfo {
            id: (*id).to_owned(),
            has_lane_b,
        })
        .collect()
}

/// The kind an id names.
fn kind_of(id: &str) -> Result<usize, String> {
    KIND_IDS
        .iter()
        .position(|known| *known == id)
        .ok_or_else(|| format!("the shaper has no `{id}`"))
}

/// ⛔ **The block of `state`**, as the face edits it.
#[must_use]
pub fn block_of(state: &ShaperState) -> ShaperBlock {
    let lane = |bands: &[Option<Curve>; BANDS]| -> Vec<Option<Vec<ShaperPoint>>> {
        bands
            .iter()
            .map(|held| held.as_ref().map(points_of))
            .collect()
    };
    ShaperBlock {
        order: state
            .order
            .iter()
            .map(|kind| KIND_IDS[*kind].to_owned())
            .collect(),
        curves: state
            .curves
            .iter()
            .map(|lanes| ShaperLanes {
                a: lane(&lanes[0]),
                b: lane(&lanes[1]),
            })
            .collect(),
        bank: state
            .bank
            .iter()
            .map(|held| {
                held.as_ref().map(|slot| ShaperSlot {
                    kind: KIND_IDS[slot.kind].to_owned(),
                    #[allow(clippy::cast_possible_truncation)]
                    lane: slot.lane as u8,
                    #[allow(clippy::cast_possible_truncation)]
                    band: slot.band.map(|band| band as u8),
                    points: points_of(&slot.curve),
                })
            })
            .collect(),
    }
}

/// ⛔⛔ **The state `block` describes — whole, or the sentence that says why not.** Every curve is
/// read by the device's own reader ([`Curve::from_points`]); the order must name all eleven kinds
/// once each; the lanes and the bank must be the lengths the shaper keeps.
///
/// # Errors
/// A sentence the face can show.
pub fn state_of_block(block: &ShaperBlock) -> Result<Box<ShaperState>, String> {
    // ⚠ Boxed: every curve is a fixed array, so a whole state is tens of kilobytes.
    let mut out = Box::<ShaperState>::default();
    if block.order.len() != KINDS {
        return Err("the chain must name every shaper once".to_owned());
    }
    let mut seen = [false; KINDS];
    for (at, id) in block.order.iter().enumerate() {
        let kind = kind_of(id)?;
        if seen[kind] {
            return Err("the chain must name every shaper once".to_owned());
        }
        seen[kind] = true;
        out.order[at] = kind;
    }
    if block.curves.len() != KINDS {
        return Err("every shaper's curves must be sent".to_owned());
    }
    for (kind, lanes) in block.curves.iter().enumerate() {
        for (lane, bands) in [&lanes.a, &lanes.b].into_iter().enumerate() {
            if bands.len() > BANDS {
                return Err(UNSOUND.to_owned());
            }
            for (band, held) in bands.iter().enumerate() {
                out.curves[kind][lane][band] = held.as_deref().map(curve_of).transpose()?;
            }
        }
    }
    if block.bank.len() > BANK_SLOTS {
        return Err("the bank has eleven slots".to_owned());
    }
    for (at, held) in block.bank.iter().enumerate() {
        if let Some(slot) = held {
            let lane = usize::from(slot.lane);
            let band = slot.band.map(usize::from);
            if lane >= LANES || band.is_some_and(|band| band >= BANDS) {
                return Err("that bank slot names no lane or band the shaper has".to_owned());
            }
            out.bank[at] = Some(BankSlot {
                kind: kind_of(&slot.kind)?,
                lane,
                band,
                curve: curve_of(&slot.points)?,
            });
        }
    }
    Ok(out)
}

/// ⛔ **The state a shaper holds** — a block it cannot read is the defaults, as it plays one.
fn held_state(device: &Device) -> Box<ShaperState> {
    state::decode(&device.state).unwrap_or_default()
}

/// ⛔⛔ **What the face reads** — `None` for a device that is not Wavelyne Shaper.
#[must_use]
pub fn view_of(device: &Device) -> Option<ShaperView> {
    if !is_stock(device, SHAPER) {
        return None;
    }
    let held = held_state(device);
    let playing = (0..KINDS)
        .map(|kind| {
            (0..LANES)
                .map(|lane| {
                    (0..BANDS)
                        .map(|band| points_of(&held.curve(kind, lane, band)))
                        .collect()
                })
                .collect()
        })
        .collect();
    Some(ShaperView {
        kinds: kinds(),
        block: block_of(&held),
        playing,
        #[allow(clippy::cast_possible_truncation)]
        max_points: wavelyne_dsp::devices::shaper::curve::MAX_POINTS as u32,
    })
}

/// The sentence for a device that is not a shaper.
const NOT_A_SHAPER: &str = "that device is not Wavelyne Shaper";

/// ⛔ **What a block write built on a block plans** ([`set_block_over`]).
#[derive(Debug)]
pub enum BlockPlan {
    /// The new block, one undo step.
    Edit(Gesture),
    /// ⛔ The shaper's block is no longer the one the write was built on.
    Moved,
}

/// ⛔⛔ **A NEW BLOCK — ONE UNDO STEP, AND ONLY OVER THE BLOCK IT WAS BUILT ON**: a compare-and-set
/// (F4-1's rule). ▶ The face writes every edit as the WHOLE block; built on the block from before
/// an undo (or a peer's edit) it would put the undone change back, so it names `built_on`, and when
/// the shaper holds another the answer is [`BlockPlan::Moved`] — quiet: the face reads again.
///
/// ⚠ **Checked by the device's own reader** before it is written: the block is encoded as the
/// shaper writes it ([`state::encode`]) and must read back whole ([`state::decode`]) — a block the
/// rack would drop is refused here, in words.
///
/// # Errors
/// A sentence the face can show.
pub fn set_block_over(
    track: &Track,
    device: DeviceId,
    built_on: &ShaperBlock,
    block: &ShaperBlock,
) -> Result<BlockPlan, String> {
    let found = device_in(track, device)?;
    if !is_stock(found, SHAPER) {
        return Err(NOT_A_SHAPER.to_owned());
    }
    let based = state_of_block(built_on)?;
    if held_state(found) != based {
        return Ok(BlockPlan::Moved);
    }
    let next = state_of_block(block)?;
    let bytes = state::encode(&next);
    if state::decode(&bytes) != Some(next) {
        return Err(UNSOUND.to_owned());
    }
    let edit = wavelyne_project::chain::set_device_state(track, device, bytes)
        .ok_or_else(|| "the curves are too large to keep: thin some out".to_owned())?;
    Ok(BlockPlan::Edit((OpKind::EditDeviceParam, vec![edit])))
}

/// ⛔ The quiet answer of a write built on a block the shaper no longer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperMoved {
    /// Always `true` — the marker the page tells this answer apart by.
    #[ts(type = "true")]
    moved: bool,
}

impl ShaperMoved {
    /// The one value there is.
    pub const NOW: Self = Self { moved: true };
}

/// ⛔ **What `shaper_state_set` answers**: the panel as the write left it, or [`ShaperMoved`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(untagged)]
pub enum ShaperAnswer {
    /// It landed.
    Written(Box<crate::ParamChanged>),
    /// It was built on a block the shaper no longer holds.
    Moved(ShaperMoved),
}

/// ⛔⛔ **A curve as the audio thread reads it** — `cells` levels (2 → [`MAX_TRACE`]) evenly across
/// the cycle, from the device's own [`Table`], so the face draws the line the engine plays.
///
/// # Errors
/// The sentence for points the shaper would refuse.
pub fn trace(points: &[ShaperPoint], cells: usize) -> Result<Vec<f32>, String> {
    let curve = curve_of(points)?;
    let table = Table::of(&curve);
    let cells = cells.clamp(2, MAX_TRACE);
    #[allow(clippy::cast_precision_loss)]
    let last = (cells - 1) as f64;
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let levels = (0..cells)
        .map(|at| table.read(at as f64 / last) as f32)
        .collect();
    Ok(levels)
}

/// ⛔ **The three pens.**
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ShaperPen {
    /// Straight.
    Line,
    /// A bow.
    Arc,
    /// Eased at both ends.
    SCurve,
}

/// ⛔ **How a selection is moved.**
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "how")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ShaperTransform {
    /// Along the cycle and up the graph.
    Move {
        /// Along the cycle.
        dx: f32,
        /// Up the graph.
        dy: f32,
    },
    /// Scaled about a time and a level.
    Scale {
        /// In time.
        sx: f32,
        /// In level.
        sy: f32,
        /// About this time …
        about_x: f32,
        /// … and this level.
        about_y: f32,
    },
    /// Skewed: the far edge lifted by `dy`, `about_x` kept.
    Skew {
        /// How far the far edge moves.
        dy: f32,
        /// The time kept where it is.
        about_x: f32,
    },
}

/// ⛔⛔ **The editor's tools** — each one of `Curve`'s own edits.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "tool"
)]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ShaperEdit {
    /// Upside down.
    FlipLevel,
    /// Backwards in time.
    FlipTime,
    /// Squeezed into `1/times` of the cycle and played `times` over.
    Repeat {
        /// Two, three, or more.
        times: u32,
    },
    /// Nudged along the cycle, wrapping round.
    Shift {
        /// How far, −1 → 1 of the cycle.
        dx: f64,
    },
    /// Every point to the nearest of `grid` lines.
    Quantise {
        /// How many lines across the cycle.
        grid: u32,
    },
    /// The levels scaled about a level.
    Scale {
        /// By how much.
        factor: f32,
        /// About which level.
        about: f32,
    },
    /// Stretched to fill the graph.
    Normalise,
    /// Every segment eased.
    Smooth,
    /// Randomised from a seed.
    Randomise {
        /// The seed: the same seed moves the same points the same way.
        seed: u32,
        /// How far, 0 → 1.
        amount: f32,
        /// Only the levels, not the bows.
        heights_only: bool,
    },
    /// Fewer points, where the curve barely moves without them.
    Thin {
        /// How far the curve may move, 0 → 1.
        tolerance: f64,
    },
    /// A pen's shape drawn across a stretch.
    Pen {
        /// Which pen.
        pen: ShaperPen,
        /// From …
        from: f64,
        /// … to, across the cycle.
        to: f64,
        /// The level it starts at …
        start: f32,
        /// … and ends at.
        end: f32,
        /// How many times along the stretch.
        repeats: u32,
    },
    /// The points from `from` to `to` moved, scaled or skewed.
    Select {
        /// From …
        from: f64,
        /// … to, across the cycle.
        to: f64,
        /// How.
        transform: ShaperTransform,
    },
    /// Every abrupt change softened.
    Soften {
        /// Over how much of the cycle, 0 → 1.
        width: f64,
    },
}

/// The sentence for an edit that would need too many points.
const TOO_MANY: &str = "that would need more points than a curve holds";

/// ⛔⛔ **One of the editor's tools on `points`** — the new curve's points, or why not.
///
/// # Errors
/// A sentence the face can show.
pub fn edit(points: &[ShaperPoint], tool: &ShaperEdit) -> Result<Vec<ShaperPoint>, String> {
    let curve = curve_of(points)?;
    let edited = match *tool {
        ShaperEdit::FlipLevel => Some(curve.flipped_level()),
        ShaperEdit::FlipTime => Some(curve.flipped_time()),
        ShaperEdit::Repeat { times } => curve.repeated(times as usize),
        ShaperEdit::Shift { dx } => curve.shifted(dx),
        ShaperEdit::Quantise { grid } => curve.quantised(grid as usize),
        ShaperEdit::Scale { factor, about } => Some(curve.scaled(factor, about)),
        ShaperEdit::Normalise => Some(curve.normalised()),
        ShaperEdit::Smooth => Some(curve.smoothed()),
        ShaperEdit::Randomise {
            seed,
            amount,
            heights_only,
        } => Some(curve.randomised(u64::from(seed), amount, heights_only)),
        ShaperEdit::Thin { tolerance } => Some(curve.decimated(tolerance)),
        ShaperEdit::Pen {
            pen,
            from,
            to,
            start,
            end,
            repeats,
        } => {
            let pen = match pen {
                ShaperPen::Line => Pen::Line,
                ShaperPen::Arc => Pen::Arc,
                ShaperPen::SCurve => Pen::SCurve,
            };
            curve.drawn_with(pen, from, to, start, end, repeats as usize)
        }
        ShaperEdit::Select {
            from,
            to,
            transform,
        } => {
            let transform = match transform {
                ShaperTransform::Move { dx, dy } => Transform::Move { dx, dy },
                ShaperTransform::Scale {
                    sx,
                    sy,
                    about_x,
                    about_y,
                } => Transform::Scale {
                    sx,
                    sy,
                    about_x,
                    about_y,
                },
                ShaperTransform::Skew { dy, about_x } => Transform::Skew { dy, about_x },
            };
            curve.transformed(from, to, transform)
        }
        ShaperEdit::Soften { width } => curve.softened(width),
    };
    edited
        .map(|curve| points_of(&curve))
        .ok_or_else(|| TOO_MANY.to_owned())
}

/// ⛔⛔ **A curve read off a recording** — its first [`LONGEST_RECORDING_S`] seconds, mixed to one
/// lane and cut into `slices` (2 → 64), each slice's level a point, the loudest at the top: the
/// recording's length is one cycle. ⚠ The path is the caller's to have checked (`Roots::knows`).
///
/// # Errors
/// The reader's words, or the sentence for silence.
pub fn from_recording(path: &Path, slices: usize) -> Result<Vec<ShaperPoint>, String> {
    let mut source =
        wavelyne_explorer::stream::Source::open_at(path, 0).map_err(|error| error.to_string())?;
    let rate = source.sample_rate();
    let channels = usize::from(source.channels().max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let longest = (LONGEST_RECORDING_S * f64::from(rate)) as u64;
    let frames = usize::try_from(source.frames_out().min(longest)).unwrap_or(0);
    let mut interleaved = vec![0.0_f32; frames * channels];
    let read = source
        .read_at(0, &mut interleaved)
        .map_err(|error| error.to_string())?;
    #[allow(clippy::cast_precision_loss)]
    let mono: Vec<f32> = (0..read.min(frames))
        .map(|frame| {
            let at = frame * channels;
            interleaved[at..at + channels].iter().sum::<f32>() / channels as f32
        })
        .collect();
    Curve::from_audio(&mono, slices)
        .map(|curve| points_of(&curve))
        .ok_or_else(|| "that recording is silent, or too short to read".to_owned())
}

/// ⛔ **Where a curve written as automation lands, and how often it repeats.**
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ShaperAutomationSpan {
    /// The beat it starts on (quarter notes from the song's start).
    pub start_beat: f64,
    /// How long one cycle is, in beats.
    pub cycle_beats: f64,
    /// How many cycles.
    pub cycles: u32,
}

/// ⛔⛔ **A curve written out as an automation lane, one undo step** — every point, both sides of
/// every jump, and the bows followed (`Curve::automation`), onto `target` on `track`, replacing
/// the lane's points over the span it covers and keeping the rest.
///
/// # Errors
/// A sentence the face can show.
pub fn automation(
    project: &Project,
    track: TrackId,
    target: AutomationTarget,
    points: &[ShaperPoint],
    span: ShaperAutomationSpan,
) -> Result<Gesture, String> {
    let curve = curve_of(points)?;
    if !(span.cycle_beats.is_finite() && span.cycle_beats > 0.0)
        || !(span.start_beat.is_finite() && span.start_beat >= 0.0)
        || span.cycles == 0
        || span.cycles > MAX_CYCLES
    {
        return Err("that span cannot be written".to_owned());
    }
    let found = project
        .track(track)
        .ok_or_else(|| "that track is gone".to_owned())?;
    if let AutomationTarget::Device { device, .. } = target {
        device_in(found, device)?;
    }
    let ppq = f64::from(wavelyne_project::project::PPQ);
    let tick = |beat: f64| -> u64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = (beat * ppq).round().max(0.0) as u64;
        at
    };
    let end_beat = span
        .cycle_beats
        .mul_add(f64::from(span.cycles), span.start_beat);
    let (first, last) = (tick(span.start_beat), tick(end_beat));
    // ⚠ A sixty-fourth of a cycle between breakpoints follows a bow closely enough to hear.
    let written = curve.automation(
        span.start_beat,
        span.cycle_beats,
        span.cycles as usize,
        1.0 / 64.0,
    );
    let kept = found
        .automation
        .iter()
        .find(|lane| lane.target == target)
        .map(|lane| lane.points.clone())
        .unwrap_or_default();
    let mut points: Vec<AutomationPoint> = kept
        .into_iter()
        .filter(|point| point.tick < first || point.tick > last)
        .collect();
    #[allow(clippy::cast_possible_truncation)]
    points.extend(written.into_iter().map(|(beat, level)| AutomationPoint {
        tick: tick(beat),
        value: level as f32,
        curve: 0.0,
    }));
    Ok(wavelyne_project::ops::set_automation(
        project, track, target, points,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wavelyne_project::track::{DeviceChain, TrackKind};

    /// A track holding one stock device of `type_id`.
    fn on_a_track(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Shaped");
        let device =
            crate::plugins::device_from(crate::plugins::stock_descriptor(type_id).expect(type_id));
        let id = device.id;
        track.chain = DeviceChain {
            devices: vec![device],
        };
        (track, id)
    }

    fn point(x: f32, y: f32) -> ShaperPoint {
        ShaperPoint {
            x,
            y,
            tension: 0.0,
            segment: ShaperSegment::Curve,
        }
    }

    /// ⛔ The defaults' block reads back as the defaults, and names every kind once.
    #[test]
    fn the_default_block_round_trips() {
        let block = block_of(&ShaperState::default());
        assert_eq!(block.order.len(), KINDS);
        assert_eq!(block.curves.len(), KINDS);
        assert_eq!(block.bank.len(), BANK_SLOTS);
        assert_eq!(
            *state_of_block(&block).expect("the defaults"),
            ShaperState::default()
        );
    }

    /// ⛔ A drawn curve and a bank slot survive the trip through the face's block and the
    /// device's own encoder and reader.
    #[test]
    fn a_drawn_block_round_trips_through_the_devices_reader() {
        let mut block = block_of(&ShaperState::default());
        block.curves[3].a[1] = Some(vec![point(0.0, 0.2), point(0.5, 1.0), point(1.0, 0.0)]);
        block.order.swap(0, 10);
        block.bank[4] = Some(ShaperSlot {
            kind: "pan".to_owned(),
            lane: 0,
            band: Some(2),
            points: vec![point(0.0, 0.0), point(1.0, 1.0)],
        });
        let held = state_of_block(&block).expect("sound");
        let bytes = state::encode(&held);
        let read = state::decode(&bytes).expect("the device reads it");
        assert_eq!(read, held);
        assert_eq!(block_of(&read), block);
    }

    /// ⛔ The device's own rules refuse a curve whose time runs backwards, a level off the graph,
    /// a kind named twice in the chain, and a bank slot with no such band — each in words.
    #[test]
    fn an_unsound_block_is_refused_in_words() {
        let base = block_of(&ShaperState::default());
        let mut backwards = base.clone();
        backwards.curves[0].a[0] = Some(vec![point(0.6, 0.0), point(0.2, 1.0)]);
        assert!(state_of_block(&backwards).is_err());
        let mut high = base.clone();
        high.curves[0].a[0] = Some(vec![point(0.0, 1.5)]);
        assert!(state_of_block(&high).is_err());
        let mut twice = base.clone();
        twice.order[1] = twice.order[0].clone();
        assert!(state_of_block(&twice).is_err());
        let mut slot = base;
        slot.bank[0] = Some(ShaperSlot {
            kind: "volume".to_owned(),
            lane: 0,
            band: Some(3),
            points: vec![point(0.0, 0.0)],
        });
        assert!(state_of_block(&slot).is_err());
    }

    /// ⛔ The trace is the table the audio thread reads: a hold's jump lands where its point is,
    /// and the ends are the curve's ends.
    #[test]
    fn the_trace_is_the_engines_table() {
        let hold = vec![
            point(0.0, 0.0),
            ShaperPoint {
                x: 0.5,
                y: 1.0,
                tension: 0.0,
                segment: ShaperSegment::Hold,
            },
            point(1.0, 1.0),
        ];
        let levels = trace(&hold, 101).expect("sound");
        assert_eq!(levels.len(), 101);
        assert!(levels[49].abs() < 1e-6, "held low before the jump");
        assert!((levels[51] - 1.0).abs() < 1e-6, "high after it");
        assert!((levels[100] - 1.0).abs() < 1e-6);
        assert!(trace(&[point(0.5, 0.5), point(0.2, 0.5)], 64).is_err());
    }

    /// ⛔ Each tool is the curve's own edit: flipped in level, doubled, and a pen drawn.
    #[test]
    fn the_tools_are_the_curves_own_edits() {
        let ramp = vec![point(0.0, 0.0), point(1.0, 1.0)];
        let flipped = edit(&ramp, &ShaperEdit::FlipLevel).expect("flipped");
        assert_eq!(flipped[0].y, 1.0);
        assert_eq!(flipped[1].y, 0.0);
        let doubled = edit(&ramp, &ShaperEdit::Repeat { times: 2 }).expect("doubled");
        assert_eq!(doubled.len(), 4);
        assert!((doubled[1].x - 0.5).abs() < 1e-6);
        let pen = edit(
            &ramp,
            &ShaperEdit::Pen {
                pen: ShaperPen::Line,
                from: 0.25,
                to: 0.75,
                start: 1.0,
                end: 0.0,
                repeats: 2,
            },
        )
        .expect("drawn");
        assert!(pen.iter().any(|p| (p.x - 0.5).abs() < 1e-6 && p.y == 1.0));
        #[allow(clippy::cast_precision_loss)]
        let too_many: Vec<ShaperPoint> = (0..40).map(|at| point(at as f32 / 39.0, 0.5)).collect();
        assert_eq!(
            edit(&too_many, &ShaperEdit::Repeat { times: 2 }).expect_err("too many"),
            TOO_MANY
        );
    }

    /// ⛔ The view lists eleven kinds, five with a second lane, and plays each kind's default
    /// until it is drawn.
    #[test]
    fn the_view_plays_the_defaults_until_drawn() {
        let held = Box::<ShaperState>::default();
        let lanes_b = kinds().iter().filter(|kind| kind.has_lane_b).count();
        assert_eq!(kinds().len(), KINDS);
        assert_eq!(lanes_b, 5);
        let mid = points_of(&held.curve(0, 0, 1));
        let low = points_of(&held.curve(0, 0, 0));
        assert_eq!(mid, low, "an undrawn band plays the band below's");
    }

    /// ⛔ A write lands as one edit over the block it was built on, is quiet ("moved") over any
    /// other, and is refused in words on a device that is not a shaper.
    #[test]
    fn a_write_lands_only_over_the_block_it_was_built_on() {
        let (mut track, id) = on_a_track(SHAPER);
        let defaults = block_of(&ShaperState::default());
        let mut drawn = defaults.clone();
        drawn.curves[0].a[0] = Some(vec![point(0.0, 1.0), point(1.0, 0.0)]);
        match set_block_over(&track, id, &defaults, &drawn) {
            Ok(BlockPlan::Edit((kind, edits))) => {
                assert_eq!(kind, OpKind::EditDeviceParam);
                assert_eq!(edits.len(), 1, "one edit, one undo step");
            }
            other => panic!("expected an edit, got {other:?}"),
        }
        // The shaper now holds the drawn block: a write built on the defaults has moved.
        track.chain.devices[0].state = state::encode(&state_of_block(&drawn).expect("sound"));
        assert!(matches!(
            set_block_over(&track, id, &defaults, &drawn),
            Ok(BlockPlan::Moved)
        ));
        assert_eq!(
            view_of(&track.chain.devices[0]).expect("a shaper").block,
            drawn
        );
        let (other, other_id) = on_a_track("siren");
        assert_eq!(
            set_block_over(&other, other_id, &defaults, &drawn).expect_err("not a shaper"),
            NOT_A_SHAPER
        );
        assert!(view_of(&other.chain.devices[0]).is_none());
    }

    /// ⛔ A curve written as automation lays every point down cycle after cycle, both sides of a
    /// jump on one tick, and keeps the lane's points outside the span it covers.
    #[test]
    fn a_curve_written_as_automation_repeats_its_cycle() {
        let (track, id) = on_a_track(SHAPER);
        let mut project = Project::new(wavelyne_project::AuthorId::nil(), "Shaped", 0);
        let track_id = track.id;
        project
            .commit(wavelyne_project::ops::add_track(track), 1)
            .expect("committed")
            .expect("a track");
        let hold = vec![
            point(0.0, 0.0),
            ShaperPoint {
                x: 0.5,
                y: 1.0,
                tension: 0.0,
                segment: ShaperSegment::Hold,
            },
            point(1.0, 1.0),
        ];
        let target = AutomationTarget::Device {
            device: id,
            parameter: 0,
        };
        let span = ShaperAutomationSpan {
            start_beat: 0.0,
            cycle_beats: 4.0,
            cycles: 2,
        };
        let (_, edits) = automation(&project, track_id, target, &hold, span).expect("written");
        assert_eq!(edits.len(), 1, "one lane, one undo step");
        let ppq = u64::from(wavelyne_project::project::PPQ);
        let points = match &edits[0].after {
            wavelyne_project::Value::Automation(lane) => lane.points.clone(),
            other => panic!("expected a lane, got {other:?}"),
        };
        for cycle in 0..2 {
            let jump = (cycle * 4 + 2) * ppq;
            let at: Vec<f32> = points
                .iter()
                .filter(|point| point.tick == jump)
                .map(|point| point.value)
                .collect();
            assert_eq!(at, vec![0.0, 1.0], "cycle {cycle}: both sides of the jump");
        }
        assert!(points.windows(2).all(|pair| pair[0].tick <= pair[1].tick));
        let none = ShaperAutomationSpan { cycles: 0, ..span };
        assert!(automation(&project, track_id, target, &hold, none).is_err());
    }
}
