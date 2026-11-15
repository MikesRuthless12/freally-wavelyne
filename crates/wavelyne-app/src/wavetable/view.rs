//! ⛔⛔ **What Wavelyne Wavetable's face draws of its tables and its shapes** (TASK-674).
//!
//! - **A table** ([`table`]): the one an oscillator plays — a factory table, or its own file's,
//!   built by the device's own builder (`tables::from_file`, the slot's path) — as up to a face's
//!   number of frames of a face's number of points, read from the table's fullest mip level.
//!   ⛔ Never a table drawn from its name: the samples are the table's.
//! - **The shapes** ([`curves`]): each envelope as the engine's envelope runs it, each LFO's cycle
//!   as the engine reads it with the patch's drawings, each filter's curve from its model's own
//!   response (`wavelyne_wavetable::face`).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::wavetable::engine::modulation::ModData;
use wavelyne_dsp::devices::wavetable::engine::params::{modulation as mp, osc};
use wavelyne_dsp::devices::wavetable::engine::state::PatchState;
use wavelyne_dsp::devices::wavetable::engine::table::{factory, Wavetable};
use wavelyne_dsp::devices::wavetable::engine::{face, Engine, OSCILLATORS};
use wavelyne_dsp::devices::wavetable::{tables, SAMPLE_SLOTS};
use wavelyne_dsp::sample::SampleData;
use wavelyne_project::id::{AudioSourceId, DeviceId, TrackId};
use wavelyne_project::project::Project;
use wavelyne_project::track::Device;

use super::{controls_of, found};

/// The most frames a face asks for.
pub const MOST_FRAMES: usize = 256;
/// The most points a frame is drawn with.
pub const MOST_POINTS: usize = 2_048;
/// The rate the curves are drawn at.
const RATE: f64 = 48_000.0;
/// How many points an envelope's line has.
const ENVELOPE_POINTS: usize = 192;
/// How many points an LFO's cycle has.
const LFO_POINTS: usize = 128;
/// How many frequencies a filter's curve is drawn at.
const FILTER_POINTS: usize = 128;
/// How long an envelope's line holds the key, after its attack, hold and decay, seconds.
const HELD: f64 = 0.4;
/// How many points a multi-segment envelope's line has.
const MSEG_POINTS: usize = 256;
/// How many points a tracker's or a Curve Map's line has.
const CURVE_POINTS: usize = 96;

/// ⛔ **One oscillator's table, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TableView {
    /// Which oscillator, `0 ..= 2`.
    pub oscillator: u8,
    /// ⛔ Where the table comes from: `factory` (its name is the selector's), `file` (the
    /// oscillator's own file, named by the project), or `none` (*From File* with no file on the
    /// slot, or one not yet read) — then nothing is drawn.
    pub source: String,
    /// The factory table's name, or the file's; empty for `none`.
    pub name: String,
    /// How many frames the table has.
    pub frames: u32,
    /// Which frames are drawn, in order.
    pub shown: Vec<u16>,
    /// Points a drawn frame has.
    pub points: u32,
    /// Every drawn frame's points, frame after frame, `-1 ..= 1`.
    pub samples: Vec<f32>,
}

/// One envelope's line.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EnvelopeLine {
    /// Its levels across the whole line, `0 ..= 1`.
    pub points: Vec<f32>,
    /// How long the line is, seconds.
    pub seconds: f64,
    /// Where the key comes up, as a share of the line.
    pub release: f64,
}

/// One filter's curve.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct FilterLine {
    /// Its type's response, dB at each of the view's frequencies — `None` for a type whose
    /// response is no fixed line (a hold, a ring, a shifter).
    pub main: Option<Vec<f32>>,
    /// The morph type's, while the morph is above zero.
    pub morph: Option<Vec<f32>>,
    /// How far into the morph type, `0 ..= 1`.
    pub morph_amount: f64,
}

/// ⛔ **The synth's shapes**, each drawn by the engine's own code.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CurvesView {
    /// Envelopes 1–4.
    pub envelopes: Vec<EnvelopeLine>,
    /// LFOs 1–10, each one cycle, `-1 ..= 1`.
    pub lfos: Vec<Vec<f32>>,
    /// The frequencies the filters are drawn at, Hz, log-spaced 20 Hz–20 kHz.
    pub freqs: Vec<f32>,
    /// Filters 1 and 2.
    pub filters: Vec<FilterLine>,
    /// ⛔ The four multi-segment envelopes, each once through as the engine plays it.
    pub msegs: Vec<MsegLine>,
    /// The four trackers' responses, each across its input `0 ..= 1`.
    pub trackers: Vec<Vec<f32>>,
    /// ⛔ Each oscillator's two warp slots as Curve Maps (`2·o + s`), each across `-1 ..= 1` in
    /// — the drawn curve's table, or the fixed S-curve.
    pub warp_curves: Vec<Vec<f32>>,
}

/// One multi-segment envelope's line.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct MsegLine {
    /// Its levels from its start to the end of its last segment, `-1 ..= 1`.
    pub points: Vec<f32>,
    /// How long that is, seconds (or beats), its speed not applied.
    pub length: f64,
}

/// The tables built from files, kept by their source while a face draws them — a 256-frame file
/// builds ten mip levels of every frame, which a poll must not do twice.
static BUILT: Mutex<VecDeque<(AudioSourceId, Arc<Wavetable>)>> = Mutex::new(VecDeque::new());
/// How many file tables are kept.
const KEPT: usize = 6;

/// ⛔ The table a file plays as (the slot's own build), kept a while by its source.
fn file_table(source: AudioSourceId, sample: &SampleData) -> Option<Arc<Wavetable>> {
    {
        let held = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, table)) = held.iter().find(|(id, _)| *id == source) {
            return Some(Arc::clone(table));
        }
    }
    // ⚠ Built outside the lock: another face's poll must not wait on it.
    let table = Arc::new(tables::from_file(sample)?);
    let mut held = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
    held.push_front((source, Arc::clone(&table)));
    held.truncate(KEPT);
    Some(table)
}

/// A selector's index from its value.
fn choice(value: f64) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = value.round().max(0.0) as usize;
    index
}

/// ⛔ The frames drawn of a table of `frames`: every one up to `most`, else `most` spread evenly,
/// the first and the last always among them.
#[must_use]
pub fn frames_shown(frames: usize, most: usize) -> Vec<u16> {
    let most = most.clamp(1, MOST_FRAMES);
    if frames <= most {
        return (0..frames)
            .map(|frame| u16::try_from(frame).unwrap_or(u16::MAX))
            .collect();
    }
    if most == 1 {
        return vec![0];
    }
    (0..most)
        .map(|at| {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let frame = (at as f64 * (frames - 1) as f64 / (most - 1) as f64).round() as usize;
            u16::try_from(frame).unwrap_or(u16::MAX)
        })
        .collect()
}

/// ⛔ `points` of frame `frame` of `table`, from its fullest level.
fn frame_points(table: &Wavetable, frame: usize, points: usize) -> Vec<f32> {
    let Some(level) = table.level(0) else {
        return vec![0.0; points];
    };
    let samples = level.frame(frame);
    if samples.is_empty() {
        return vec![0.0; points];
    }
    (0..points)
        .map(|at| {
            let index = at * samples.len() / points;
            samples[index.min(samples.len() - 1)].clamp(-1.0, 1.0)
        })
        .collect()
}

/// The table slot's index of `oscillator`.
pub(super) fn table_slot(oscillator: usize) -> Option<usize> {
    let id = format!("osc{}_table", oscillator + 1);
    SAMPLE_SLOTS.iter().position(|slot| slot.id == id)
}

/// ⛔ The table `oscillator` plays, where it comes from and what it is called — the view's and
/// the editor's one reading of it.
pub(super) fn table_of(
    project: &Project,
    device: &Device,
    oscillator: usize,
) -> (String, String, Option<Arc<Wavetable>>) {
    let params = controls_of(device);
    let selector = choice(
        params
            .get(osc::index(oscillator, osc::TABLE))
            .copied()
            .unwrap_or(1.0),
    );
    if selector == 0 {
        let Some(slot) = table_slot(oscillator) else {
            return ("none".to_owned(), String::new(), None);
        };
        let name = crate::samples::file_on(project, device, slot).unwrap_or_default();
        let source = device.samples.get(slot).copied().flatten();
        let decoded = crate::samples::decoded_slots(project, device);
        let table = match (source, decoded.get(slot).cloned().flatten()) {
            (Some(source), Some(sample)) => file_table(source, &sample),
            _ => None,
        };
        let kind = if table.is_some() { "file" } else { "none" };
        return (kind.to_owned(), name, table);
    }
    let name = factory::NAMES
        .get(selector - 1)
        .map_or_else(String::new, |name| (*name).to_owned());
    let table = tables::factory().tables.get(selector - 1).cloned();
    let kind = if table.is_some() { "factory" } else { "none" };
    (kind.to_owned(), name, table)
}

/// ⛔⛔ **Oscillator `oscillator`'s table as its face draws it**: up to `most` frames of `points`
/// points.
///
/// # Errors
/// No such track or device, or an oscillator past the third.
pub fn table(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator: usize,
    most: usize,
    points: usize,
) -> Result<TableView, String> {
    if oscillator >= OSCILLATORS {
        return Err("Wavelyne Wavetable has three oscillators".to_owned());
    }
    let (_, held) = found(project, track, device)?;
    let points = points.clamp(8, MOST_POINTS);
    let (source, name, built) = table_of(project, held, oscillator);
    let oscillator = u8::try_from(oscillator).unwrap_or(0);
    let Some(built) = built else {
        return Ok(TableView {
            oscillator,
            source,
            name,
            frames: 0,
            shown: Vec::new(),
            points: u32::try_from(points).unwrap_or(0),
            samples: Vec::new(),
        });
    };
    let shown = frames_shown(built.frames(), most);
    let samples = shown
        .iter()
        .flat_map(|frame| frame_points(&built, usize::from(*frame), points))
        .collect();
    Ok(TableView {
        oscillator,
        source,
        name,
        frames: u32::try_from(built.frames()).unwrap_or(u32::MAX),
        shown,
        points: u32::try_from(points).unwrap_or(0),
        samples,
    })
}

/// ⛔ The engine the filter curves are asked of — its models, the device's own installed — built
/// once.
fn curve_engine() -> &'static Mutex<Engine> {
    static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut engine = Engine::new();
        wavelyne_dsp::devices::wavetable::filters::install(&mut engine);
        Mutex::new(engine)
    })
}

/// The frequencies a filter is drawn at.
#[must_use]
pub fn curve_freqs() -> Vec<f64> {
    (0..FILTER_POINTS)
        .map(|at| {
            #[allow(clippy::cast_precision_loss)]
            let share = at as f64 / (FILTER_POINTS - 1) as f64;
            20.0 * 1_000.0_f64.powf(share)
        })
        .collect()
}

/// Numbers as the face reads them.
fn narrow(values: &[f64]) -> Vec<f32> {
    #[allow(clippy::cast_possible_truncation)]
    values.iter().map(|value| *value as f32).collect()
}

/// ⛔⛔ **The synth's shapes as its face draws them**, from its controls and its patch.
///
/// # Errors
/// No such track or device.
pub fn curves(project: &Project, track: TrackId, device: DeviceId) -> Result<CurvesView, String> {
    let (_, held) = found(project, track, device)?;
    let params = controls_of(held);
    let patch = PatchState::decode(&held.state).unwrap_or_default();
    let data = ModData::from_state(&patch.lfos, &patch.envelopes);
    let envelopes = (0..mp::ENVELOPE_COUNT)
        .map(|n| {
            let (points, seconds, release) = face::envelope_line(&params, n, HELD, ENVELOPE_POINTS);
            EnvelopeLine {
                points: narrow(&points),
                seconds,
                release,
            }
        })
        .collect();
    let lfos = (0..mp::LFO_COUNT)
        .map(|n| narrow(&face::lfo_cycle(&params, &data, n, LFO_POINTS)))
        .collect();
    let freqs = curve_freqs();
    let engine = curve_engine()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let filters = (0..2)
        .map(|unit| {
            let curve = face::filter_curve(&engine, &params, unit, &freqs, RATE);
            FilterLine {
                main: curve.main.as_deref().map(narrow),
                morph: curve.morph.as_deref().map(narrow),
                morph_amount: curve.morph_amount,
            }
        })
        .collect();
    drop(engine);
    let msegs = (0..mp::UNITS)
        .map(|n| {
            let (points, length) = face::mseg_line(&data, n, MSEG_POINTS);
            MsegLine {
                points: narrow(&points),
                length,
            }
        })
        .collect();
    let trackers = (0..mp::UNITS)
        .map(|n| narrow(&face::tracker_line(&data, n, CURVE_POINTS)))
        .collect();
    let warp_curves = (0..OSCILLATORS)
        .flat_map(|oscillator| {
            let data = &data;
            (0..2).map(move |slot| {
                narrow(&face::warp_curve_line(
                    data,
                    oscillator,
                    slot,
                    CURVE_POINTS,
                ))
            })
        })
        .collect();
    Ok(CurvesView {
        envelopes,
        lfos,
        freqs: narrow(&freqs),
        filters,
        msegs,
        trackers,
        warp_curves,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frames_shown_reach_both_ends() {
        assert_eq!(frames_shown(3, 64), vec![0, 1, 2]);
        let shown = frames_shown(256, 5);
        assert_eq!(shown, vec![0, 64, 128, 191, 255]);
        assert_eq!(frames_shown(256, 1), vec![0]);
    }

    /// ⛔ A factory table is drawn from its own samples: the Saw's first frame falls across its
    /// cycle, its points the table's own.
    #[test]
    fn a_factory_frame_is_its_samples() {
        let saw = &tables::factory().tables[0];
        let points = frame_points(saw, 0, 64);
        assert_eq!(points.len(), 64);
        let level = saw.level(0).expect("a level").frame(0);
        assert!((points[16] - level[16 * level.len() / 64]).abs() < f32::EPSILON);
        assert!(points.iter().any(|v| *v > 0.5) && points.iter().any(|v| *v < -0.5));
    }

    #[test]
    fn the_curve_frequencies_span_the_audible_band() {
        let freqs = curve_freqs();
        assert!((freqs[0] - 20.0).abs() < 1e-9);
        assert!((freqs[FILTER_POINTS - 1] - 20_000.0).abs() < 1e-6);
    }
}
