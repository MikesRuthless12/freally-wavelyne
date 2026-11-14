//! ⛔⛔ **THE FLAGSHIP FACES' LIVE VIEWS AND GESTURES** — Phase M12, TASK-635: Wavelyne EQ,
//! Wavelyne Resonance, Wavelyne Compressor, Wavelyne Bus Compressor and Wavelyne Limiter.
//!
//! What their faces draw that the panel's controls cannot say, read off the audio thread from
//! the face bank (`wavelyne_audio::faces`) while a face is shown, and the face gestures that
//! need the DSP's own helpers:
//!
//! - **the analysers**: what went in, what came out and the side-chain key a keyed device heard,
//!   each at [`POINTS`] log-spaced points across 20 Hz–20 kHz (the panel's drawn axis), every
//!   point the loudest main lobe in its region (`subview::analyse_peaks`);
//! - **the readings** each device hands its face (`StockDevice::readings`), named here, and the
//!   Limiter's per-band reduction (`StockDevice::band_readings`);
//! - **Wavelyne EQ**: each band's movement, the instance list (every EQ in the project drawn
//!   from its stored controls, `devices::eq_curve`), another instance's spectrum and the
//!   collision marks against it (`eqfit::collisions`, D1: two level curves compared and nothing
//!   else), and sketch, match, grab, resonances and a band placed by hand — each one undo step,
//!   written into the bands that are free;
//! - **Wavelyne Compressor**: its transfer curve at the threshold in force (the Auto
//!   Threshold's offset read live) and its side-chain EQ's curve;
//! - **Wavelyne Resonance**: the sensitivity curve, read from and written to the device's own
//!   block, and drawn by the DSP's own shapes.
//!
//! ⛔ **Every picture is a measurement**: a view is `None` while its face is not shown, and a
//! spectrum is `None` before its device has played a block — never a resting picture.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use wavelyne_audio::faces::{FaceBank, FaceSlot};
use wavelyne_audio::rack::DeviceKey;
use wavelyne_dsp::device::READINGS;
use wavelyne_dsp::devices::resonance::curve::{Curve, Listen, Node, NodeShape, MAX_NODES};
use wavelyne_dsp::devices::{
    bus_compressor_reading, compressor_face, eq_curve, eq_movement, limiter_reading,
};
use wavelyne_dsp::eqdesign::Shape;
use wavelyne_dsp::eqfit::{self, FittedBand};
use wavelyne_dsp::registry;
use wavelyne_project::chain;
use wavelyne_project::id::DeviceId;
use wavelyne_project::ops::Gesture;
use wavelyne_project::project::Project;
use wavelyne_project::track::{Device, Track};

use crate::plugins::{is_stock, stock_device_in};

/// The analysers' range, Hz — the panel's drawn axis (`wavelyne_dsp::fft::AXIS_LOW_HZ`).
pub const LOW_HZ: f64 = 20.0;
/// See [`LOW_HZ`].
pub const HIGH_HZ: f64 = 20_000.0;
/// ⛔ How many points every analyser and curve here draws across its range.
pub const POINTS: usize = 256;
/// How long a stretch of the face bank's copy is transformed: 16 384 samples, 2.9 Hz a bin at
/// 48 kHz — fine enough for a resonance a grab must find.
const LENGTH: usize = 16_384;
/// The rate a stored curve is drawn at where no device runs (the instance list).
const DRAWN_RATE: f64 = 48_000.0;
/// The number of bands `Wavelyne EQ` has.
pub const EQ_BANDS: usize = 24;
/// ⛔ D1's two numbers: a collision is where both spectra stand above this floor, dBFS …
pub const COLLISION_FLOOR_DB: f32 = -60.0;
/// … and within this many decibels of each other.
pub const COLLISION_WITHIN_DB: f32 = 6.0;

/// The frequency of point `at` of [`POINTS`], log-spaced across the range.
#[must_use]
pub fn point_hz(at: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let share = at as f64 / (POINTS - 1) as f64;
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(share)
}

/// Every point's frequency.
#[must_use]
pub fn points() -> Vec<f64> {
    (0..POINTS).map(point_hz).collect()
}

/// ⛔ **What a shown device heard and played**, each at [`POINTS`], dBFS.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Spectra {
    /// What went in (its mid).
    pub input_db: Vec<f32>,
    /// What came out (its mid).
    pub output_db: Vec<f32>,
    /// ⛔ The side-chain key it heard, or `None` — a device with no key, or one whose key has
    /// stopped.
    pub key_db: Option<Vec<f32>>,
}

/// ⛔ **A shown face's spectra**, or `None` before its device has run a block.
fn spectra_of(face: &FaceSlot) -> Option<Spectra> {
    let rate = f64::from(face.sample_rate()).max(1.0);
    let mut output = vec![0.0_f32; LENGTH];
    let mut side = vec![0.0_f32; LENGTH];
    let mut input = vec![0.0_f32; LENGTH];
    let filled = face.signal(&mut output, &mut side, &mut input);
    if filled == 0 {
        return None;
    }
    let at = points();
    let mut key = vec![0.0_f32; LENGTH];
    let heard = face.key_signal(&mut key);
    Some(Spectra {
        input_db: crate::subview::analyse_peaks(&input[..filled], rate, &at),
        output_db: crate::subview::analyse_peaks(&output[..filled], rate, &at),
        key_db: (heard > 0).then(|| crate::subview::analyse_peaks(&key[..heard], rate, &at)),
    })
}

/// The face bank's slot for `device`, while its face is shown.
fn face_of(device: DeviceId) -> Option<&'static FaceSlot> {
    FaceBank::global().face(DeviceKey::Device(device.to_bytes()))
}

// ── Wavelyne Compressor ───────────────────────────────────────────────────────────────────

/// ⛔ Wavelyne Compressor's live readings, named.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CompressorReadings {
    /// The level the gain computer last heard, dB.
    pub detector_db: f32,
    /// The threshold in force, dB.
    pub threshold_db: f32,
    /// The ratio in force; the device's ∞ reading past its largest ratio (the face says so).
    pub ratio: f32,
    /// The knee in force, dB.
    pub knee_db: f32,
    /// The make-up in force, dB.
    pub makeup_db: f32,
    /// The trigger's loudest in the block, dBFS.
    pub key_db: f32,
    /// The highest gain in the block, dB.
    pub gain_max_db: f32,
    /// Whether the Clip Guard is shaving.
    pub clipping: bool,
}

/// One point of a transfer curve.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct TransferDb {
    /// The steady level going in, dBFS.
    pub input_db: f32,
    /// What comes out, dBFS.
    pub output_db: f32,
}

/// ⛔ **What Wavelyne Compressor's face draws now.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct CompressorView {
    /// Its readings, once it has played a block.
    pub readings: Option<CompressorReadings>,
    /// ⛔ The transfer curve at the threshold in force, −60 … 0 dBFS in 1 dB steps — the
    /// device's own (`compressor_face::transfer_db`), never one drawn from the knobs here.
    pub transfer: Vec<TransferDb>,
    /// The side-chain EQ's curve at [`POINTS`], dB.
    pub key_curve_db: Vec<f32>,
    /// What it heard, played and keyed on, or `None` before it has played.
    pub spectra: Option<Spectra>,
}

/// The readings, named.
fn compressor_readings(values: &[f32; READINGS]) -> CompressorReadings {
    use compressor_face::reading as at;
    CompressorReadings {
        detector_db: values[at::DETECTOR_DB],
        threshold_db: values[at::THRESHOLD_DB],
        ratio: values[at::RATIO],
        knee_db: values[at::KNEE_DB],
        makeup_db: values[at::MAKEUP_DB],
        key_db: values[at::KEY_DB],
        gain_max_db: values[at::GAIN_MAX_DB],
        clipping: values[at::CLIP] >= 0.5,
    }
}

/// ⛔ **Wavelyne Compressor's curves for its controls `held`** at the Auto Threshold's offset
/// `offset_db`, with `readings` and `spectra` as the bank gave them.
#[must_use]
pub fn compressor_curves(
    held: &[f64],
    offset_db: f64,
    sample_rate: f64,
) -> (Vec<TransferDb>, Vec<f32>) {
    #[allow(clippy::cast_possible_truncation)]
    let transfer = (-60..=0)
        .map(|level| {
            let input = f64::from(level);
            TransferDb {
                input_db: input as f32,
                output_db: compressor_face::transfer_db(held, offset_db, input) as f32,
            }
        })
        .collect();
    #[allow(clippy::cast_possible_truncation)]
    let key = points()
        .into_iter()
        .map(|hz| compressor_face::key_curve_db(held, hz, sample_rate) as f32)
        .collect();
    (transfer, key)
}

/// ⛔ **Wavelyne Compressor's face, now**, for its controls `held` (the panel's values). Its
/// curves are drawn whether or not the face is shown; its readings and spectra only while it is.
#[must_use]
pub fn compressor_view(device: DeviceId, held: &[f64]) -> CompressorView {
    let face = face_of(device);
    let readings = face
        .and_then(FaceSlot::readings)
        .map(|values| compressor_readings(&values));
    // ⚠ The Auto Threshold's offset: the threshold in force less the one the controls plan.
    let offset = readings.map_or(0.0, |read| {
        f64::from(read.threshold_db) - compressor_face::planned_threshold_db(held)
    });
    let rate = face.map_or(DRAWN_RATE, |face| f64::from(face.sample_rate()).max(1.0));
    let (transfer, key_curve_db) = compressor_curves(held, offset, rate);
    CompressorView {
        readings,
        transfer,
        key_curve_db,
        spectra: face.and_then(spectra_of),
    }
}

// ── Wavelyne Bus Compressor ───────────────────────────────────────────────────────────────

/// ⛔ Wavelyne Bus Compressor's live readings, named.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct BusCompressorReadings {
    /// The level the gain computer last heard, dB.
    pub detector_db: f32,
    /// The release in force, seconds.
    pub release_s: f32,
    /// The peak path's gain, dB.
    pub peak_gain_db: f32,
    /// The RMS path's gain, dB.
    pub rms_gain_db: f32,
    /// The fade's gain, dB.
    pub fade_db: f32,
    /// The programme: 0 transient … 1 dense.
    pub programme: f32,
    /// The ratio in force.
    pub ratio: f32,
    /// The gain applied last, dB.
    pub gain_db: f32,
}

/// ⛔ **Wavelyne Bus Compressor's readings now**, or `None` (not shown, or not yet played).
#[must_use]
pub fn bus_compressor_view(device: DeviceId) -> Option<BusCompressorReadings> {
    use bus_compressor_reading as at;
    let values = face_of(device)?.readings()?;
    Some(BusCompressorReadings {
        detector_db: values[at::DETECTOR_DB],
        release_s: values[at::RELEASE_S],
        peak_gain_db: values[at::PEAK_GAIN_DB],
        rms_gain_db: values[at::RMS_GAIN_DB],
        fade_db: values[at::FADE_DB],
        programme: values[at::PROGRAMME],
        ratio: values[at::RATIO],
        gain_db: values[at::GAIN_DB],
    })
}

// ── Wavelyne Limiter ──────────────────────────────────────────────────────────────────────

/// ⛔ Wavelyne Limiter's live readings, named: loudness in LUFS, range and PLR in LU, true
/// peak in dBTP; −120 where nothing is measurable yet.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct LimiterView {
    /// The last 400 ms.
    pub momentary: f32,
    /// The last 3 s.
    pub short_term: f32,
    /// Gated, since the meter's reset.
    pub integrated: f32,
    /// The loudness range.
    pub range: f32,
    /// The highest true peak since the reset.
    pub true_peak: f32,
    /// The true peak less the integrated.
    pub plr: f32,
    /// The loudest 400 ms since the reset.
    pub loudest_momentary: f32,
    /// The loudest 3 s since the reset.
    pub loudest_short_term: f32,
    /// ⛔ Each band's reduction in the last block, dB, low band first — `None` while the
    /// multiband mode is off.
    pub band_reduction_db: Option<Vec<f32>>,
}

/// The multiband mode's band count.
const LIMITER_BANDS: usize = 5;

/// ⛔ **Wavelyne Limiter's readings now**, or `None` (not shown, or not yet played).
#[must_use]
pub fn limiter_view(device: DeviceId) -> Option<LimiterView> {
    use limiter_reading as at;
    let face = face_of(device)?;
    let values = face.readings()?;
    Some(LimiterView {
        momentary: values[at::MOMENTARY],
        short_term: values[at::SHORT_TERM],
        integrated: values[at::INTEGRATED],
        range: values[at::RANGE],
        true_peak: values[at::TRUE_PEAK],
        plr: values[at::PLR],
        loudest_momentary: values[at::LOUDEST_MOMENTARY],
        loudest_short_term: values[at::LOUDEST_SHORT_TERM],
        band_reduction_db: face
            .band_readings()
            .map(|bands| bands[..LIMITER_BANDS].to_vec()),
    })
}

// ── Wavelyne Resonance ────────────────────────────────────────────────────────────────────

/// ⛔ Wavelyne Resonance's live readings, named.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ResonanceReadings {
    /// The deepest cut now, dB (0 or less).
    pub cut_db: f32,
    /// Where it sits, Hz.
    pub cut_hz: f32,
    /// Balance: the largest raise now, dB.
    pub raise_db: f32,
    /// Balance: −1 … +1, how much more of the spectrum is raised than lowered.
    pub coverage: f32,
    /// How far the output's brightness moved from the input's, Bark.
    pub brightness: f32,
    /// The key's peak, dBFS.
    pub key_db: f32,
    /// The input's peak, dBFS.
    pub input_db: f32,
    /// The output's peak, dBFS.
    pub output_db: f32,
}

/// ⛔ **What Wavelyne Resonance's face draws now.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct ResonanceView {
    /// Its readings, once it has played.
    pub readings: Option<ResonanceReadings>,
    /// What it heard, played and keyed on — the reduction is the output less the input.
    pub spectra: Option<Spectra>,
}

/// ⛔ **Wavelyne Resonance's face, now**, or `None` while it is not shown.
#[must_use]
pub fn resonance_view(device: DeviceId) -> Option<ResonanceView> {
    use wavelyne_dsp::devices::resonance::reading as at;
    let face = face_of(device)?;
    Some(ResonanceView {
        readings: face.readings().map(|values| ResonanceReadings {
            cut_db: values[at::CUT_DB],
            cut_hz: values[at::CUT_HZ],
            raise_db: values[at::RAISE_DB],
            coverage: values[at::COVERAGE],
            brightness: values[at::BRIGHTNESS],
            key_db: values[at::KEY_DB],
            input_db: values[at::INPUT_DB],
            output_db: values[at::OUTPUT_DB],
        }),
        spectra: spectra_of(face),
    })
}

/// ⛔ **One node of Resonance's sensitivity curve**, as its face edits it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SensitivityNode {
    /// Whether it draws anything.
    pub on: bool,
    /// Its shape's word: `low_cut`, `low_shelf`, `high_shelf`, `high_cut`, `bell`, `band_pass`,
    /// `band_reject` or `tilt`.
    pub shape: String,
    /// Where, Hz.
    pub hz: f64,
    /// How much, dB.
    pub db: f64,
    /// How wide.
    pub q: f64,
    /// A cut's slope, dB per octave: 12, 24, 36 or 48.
    pub slope: u32,
    /// Its stereo lean, −1 … +1.
    pub focus: f64,
    /// What its listen plays: `off`, `removed` or `dry`.
    pub listen: String,
}

/// ⛔ **Resonance's sensitivity curve**: its nodes, and the curve they draw at [`POINTS`], dB
/// (the first channel's; a node's lean is said in its own row).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Sensitivity {
    /// Up to [`MAX_NODES`] nodes.
    pub nodes: Vec<SensitivityNode>,
    /// The curve, dB at each point.
    pub curve_db: Vec<f32>,
}

/// The curve as its face reads it.
fn sensitivity_of(curve: &Curve) -> Sensitivity {
    #[allow(clippy::cast_possible_truncation)]
    let curve_db = points()
        .into_iter()
        .map(|hz| curve.db_at(hz, DRAWN_RATE, 0) as f32)
        .collect();
    Sensitivity {
        nodes: curve
            .nodes()
            .map(|node| SensitivityNode {
                on: node.on,
                shape: node.shape.word().to_owned(),
                hz: node.hz,
                db: node.db,
                q: node.q,
                slope: node.slope,
                focus: node.focus,
                listen: node.listen.word().to_owned(),
            })
            .collect(),
        curve_db,
    }
}

/// ⛔ **The sensitivity curve `device` on `track` holds** — flat for an empty block.
///
/// # Errors
/// When the device is not an Wavelyne Resonance on the track, or its block is unreadable.
pub fn resonance_curve(track: &Track, device: DeviceId) -> Result<Sensitivity, String> {
    let held = stock_device_in(
        track,
        device,
        "resonance",
        "that device is not an Wavelyne Resonance",
    )?;
    let curve = Curve::read(&held.state).ok_or("its sensitivity curve could not be read")?;
    Ok(sensitivity_of(&curve))
}

/// ⛔ **The curve `nodes` draw, without writing it** — what a node being dragged draws.
///
/// # Errors
/// A node the curve cannot hold (an unknown shape or listen, too many nodes).
pub fn resonance_preview(nodes: &[SensitivityNode]) -> Result<Sensitivity, String> {
    Ok(sensitivity_of(&curve_from(nodes)?))
}

/// The curve `nodes` describe — whole or refused, as the device reads it.
fn curve_from(nodes: &[SensitivityNode]) -> Result<Curve, String> {
    if nodes.len() > MAX_NODES {
        return Err(format!("the curve holds {MAX_NODES} nodes at most"));
    }
    let read: Option<Vec<Node>> = nodes
        .iter()
        .map(|node| {
            Some(Node {
                on: node.on,
                shape: NodeShape::from_word(&node.shape)?,
                hz: node.hz,
                db: node.db,
                q: node.q,
                slope: node.slope,
                focus: node.focus,
                listen: Listen::from_word(&node.listen)?,
            })
        })
        .collect();
    let built = Curve::of(&read.ok_or("a node of that shape cannot be drawn")?);
    // ⚠ Round-tripped through the device's own reader, so what is written is what it reads.
    Curve::read(&built.encode()).ok_or_else(|| "that curve could not be written".to_owned())
}

/// ⛔⛔ **The sensitivity curve written** — one undo step, the device's own block.
///
/// # Errors
/// When the device is not an Wavelyne Resonance on the track, or the curve cannot be held.
pub fn resonance_set_curve(
    track: &Track,
    device: DeviceId,
    nodes: &[SensitivityNode],
) -> Result<Gesture, String> {
    stock_device_in(
        track,
        device,
        "resonance",
        "that device is not an Wavelyne Resonance",
    )?;
    let curve = curve_from(nodes)?;
    let edit = chain::set_device_state(track, device, curve.encode())
        .ok_or("that curve is too large to keep")?;
    Ok((wavelyne_project::op::OpKind::EditDeviceParam, vec![edit]))
}

// ── Wavelyne EQ ───────────────────────────────────────────────────────────────────────────

/// ⛔ **What Wavelyne EQ's face draws now.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EqView {
    /// ⛔ Each band's movement now (a dynamic band's gain, a spectral band's deepest bin), dB —
    /// [`EQ_BANDS`] of them, or `None` before it has played.
    pub movement_db: Option<Vec<f32>>,
    /// What it heard, played and keyed on.
    pub spectra: Option<Spectra>,
    /// ⛔ The other instance's output, for the collisions — `None` with none chosen, or while
    /// it is not shown or has not played.
    pub other_db: Option<Vec<f32>>,
    /// ⛔ D1: where this EQ's output and the other's both stand over [`COLLISION_FLOOR_DB`]
    /// within [`COLLISION_WITHIN_DB`] of each other, point by point. Empty with no other.
    pub collisions: Vec<bool>,
}

/// ⛔ **Wavelyne EQ's face, now**, or `None` while it is not shown — beside the other instance
/// `other` (shown by the face too) for the collisions.
#[must_use]
pub fn eq_view(device: DeviceId, other: Option<DeviceId>) -> Option<EqView> {
    let face = face_of(device)?;
    let spectra = spectra_of(face);
    let other_db = other
        .and_then(face_of)
        .and_then(spectra_of)
        .map(|other| other.output_db);
    let collisions = match (&spectra, &other_db) {
        (Some(mine), Some(theirs)) => {
            let mut marks = vec![false; POINTS];
            eqfit::collisions(
                &mine.output_db,
                theirs,
                COLLISION_FLOOR_DB,
                COLLISION_WITHIN_DB,
                &mut marks,
            );
            marks
        }
        _ => Vec::new(),
    };
    #[allow(clippy::cast_possible_truncation)]
    let movement_db = face.readings().map(|values| {
        (0..EQ_BANDS)
            .map(|band| eq_movement(&values, band) as f32)
            .collect()
    });
    Some(EqView {
        movement_db,
        spectra,
        other_db,
        collisions,
    })
}

/// ⛔ **One Wavelyne EQ in the project**, as the instance list draws it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct EqInstance {
    /// Its track, as the page addresses one.
    pub track: String,
    /// The track's name.
    pub track_name: String,
    /// The device.
    pub device: String,
    /// Whether it is switched on.
    pub enabled: bool,
    /// How many of its bands are on.
    pub bands_on: u32,
    /// ⛔ Its curve from its stored controls at [`POINTS`], dB — `devices::eq_curve`.
    pub curve_db: Vec<f32>,
}

/// ⛔⛔ **Every Wavelyne EQ in the project**, in track order.
#[must_use]
pub fn eq_instances(project: &Project) -> Vec<EqInstance> {
    let at = points();
    project
        .tracks()
        .into_iter()
        .flat_map(|track| {
            let at = &at;
            track
                .chain
                .devices
                .iter()
                .filter(|device| is_stock(device, "eq"))
                .map(move |device| {
                    #[allow(clippy::cast_possible_truncation)]
                    let curve_db = eq_curve(&device.params, at, DRAWN_RATE)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|db| db as f32)
                        .collect();
                    #[allow(clippy::cast_possible_truncation)]
                    let bands_on = (1..=EQ_BANDS)
                        .filter(|band| value_of(device, &format!("on{band}")) >= 0.5)
                        .count() as u32;
                    EqInstance {
                        track: track.id.to_string(),
                        track_name: track.name.clone(),
                        device: device.id.to_string(),
                        enabled: device.enabled,
                        bands_on,
                        curve_db,
                    }
                })
        })
        .collect()
}

/// The index of `Wavelyne EQ`'s control `id`.
fn eq_index(id: &str) -> Option<usize> {
    registry::find("eq")?
        .params
        .iter()
        .position(|param| param.id == id)
}

/// A stored control's value by id — its default where an older project lacks it.
fn value_of(device: &Device, id: &str) -> f64 {
    let Some(spec) = registry::find("eq") else {
        return 0.0;
    };
    let Some(index) = spec.params.iter().position(|param| param.id == id) else {
        return 0.0;
    };
    device
        .params
        .get(index)
        .copied()
        .unwrap_or(spec.params[index].default)
}

/// ⛔ **Whether band `band` (1-based) is free for a fitted band**: off, or on and doing nothing
/// (a shape with a gain at 0 dB, with no dynamics).
fn band_is_free(values: &[f64], band: usize) -> bool {
    let read = |id: String| eq_index(&id).and_then(|at| values.get(at).copied());
    let on = read(format!("on{band}")).unwrap_or(0.0) >= 0.5;
    if !on {
        return true;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let shape = Shape::from_index(read(format!("shape{band}")).unwrap_or(2.0).round() as usize);
    let flat = read(format!("gain{band}")).unwrap_or(0.0).abs() < 0.01;
    let dynamics = read(format!("dynamics{band}")).unwrap_or(0.0) >= 0.5;
    shape.has_gain() && flat && !dynamics
}

/// ⛔⛔ **Fitted bands written into the free bands of `device` on `track`** — one undo step.
/// Each takes the first free band (lowest number first): on, its shape, frequency, gain and Q,
/// 12 dB/oct, no brickwall, on both channels, no dynamics.
///
/// # Errors
/// When the device is not an Wavelyne EQ on the track, there is nothing to write, or too few
/// bands are free (said with how many are).
pub fn place_bands(
    track: &Track,
    device: DeviceId,
    bands: &[FittedBand],
) -> Result<Gesture, String> {
    let held = stock_device_in(track, device, "eq", "that device is not an Wavelyne EQ")?;
    if bands.is_empty() {
        return Err("there was nothing to fit a band to".to_owned());
    }
    let spec = registry::find("eq").ok_or("Wavelyne EQ is not on the roster")?;
    let mut values = spec.completed(&held.params);
    let free: Vec<usize> = (1..=EQ_BANDS)
        .filter(|band| band_is_free(&values, *band))
        .collect();
    if free.len() < bands.len() {
        return Err(format!(
            "that needs {} bands and {} are free",
            bands.len(),
            free.len()
        ));
    }
    for (fitted, band) in bands.iter().zip(free) {
        let mut put = |id: String, value: f64| {
            if let Some(at) = eq_index(&id) {
                values[at] = value;
            }
        };
        #[allow(clippy::cast_precision_loss)]
        let shape = fitted.shape as usize as f64;
        put(format!("on{band}"), 1.0);
        put(format!("shape{band}"), shape);
        put(format!("freq{band}"), fitted.freq_hz.clamp(LOW_HZ, HIGH_HZ));
        put(format!("gain{band}"), fitted.gain_db.clamp(-24.0, 24.0));
        put(format!("q{band}"), fitted.q.clamp(0.1, 18.0));
        put(format!("slope{band}"), 12.0);
        put(format!("brickwall{band}"), 0.0);
        put(format!("place{band}"), 0.0);
        put(format!("dynamics{band}"), 0.0);
    }
    chain::set_params(track, device, values)
        .ok_or_else(|| "that device is not on this track".to_owned())
}

/// ⛔ **A band placed by hand** — a press on the curve where no band is: `shape` (the Shape
/// control's index) at `freq_hz` and `gain_db`, Q `q`, in the first free band.
///
/// # Errors
/// As [`place_bands`].
pub fn eq_add_band(
    track: &Track,
    device: DeviceId,
    shape: usize,
    freq_hz: f64,
    gain_db: f64,
    q: f64,
) -> Result<Gesture, String> {
    place_bands(
        track,
        device,
        &[FittedBand {
            shape: Shape::from_index(shape),
            freq_hz,
            gain_db,
            q,
        }],
    )
}

/// ⛔ **Sketch**: a curve the producer drew, `(hz, dB)` rising, fitted with ordinary bands
/// (`eqfit::sketch`, D2) into the free bands.
///
/// # Errors
/// As [`place_bands`].
pub fn eq_sketch(track: &Track, device: DeviceId, drawn: &[(f64, f64)]) -> Result<Gesture, String> {
    let free = free_bands(track, device)?;
    let bands = eqfit::sketch(drawn, DRAWN_RATE, free);
    place_bands(track, device, &bands)
}

/// How many of `device`'s bands are free.
fn free_bands(track: &Track, device: DeviceId) -> Result<usize, String> {
    let held = stock_device_in(track, device, "eq", "that device is not an Wavelyne EQ")?;
    let spec = registry::find("eq").ok_or("Wavelyne EQ is not on the roster")?;
    let values = spec.completed(&held.params);
    Ok((1..=EQ_BANDS)
        .filter(|band| band_is_free(&values, *band))
        .count())
}

/// A spectrum at [`POINTS`] as `(hz, dB)` pairs.
fn paired(levels: &[f32]) -> Vec<(f64, f64)> {
    points()
        .into_iter()
        .zip(levels)
        .map(|(hz, db)| (hz, f64::from(*db)))
        .collect()
}

/// What this device heard, or the sentence that says it has heard nothing.
fn heard(device: DeviceId) -> Result<Spectra, String> {
    face_of(device)
        .and_then(spectra_of)
        .ok_or_else(|| "play something through it first, with its face open".to_owned())
}

/// ⛔ **Match**: bands that bring what this EQ hears toward what `reference` plays (another
/// instance, shown by the face too) — `eqfit::match_bands` at `detail` (0 … 1), into the free
/// bands.
///
/// # Errors
/// When either has heard nothing, or as [`place_bands`].
pub fn eq_match(
    track: &Track,
    device: DeviceId,
    reference: DeviceId,
    detail: f64,
) -> Result<Gesture, String> {
    let mine = heard(device)?;
    let theirs = face_of(reference)
        .and_then(spectra_of)
        .ok_or("play the reference too, so both can be heard")?;
    let free = free_bands(track, device)?;
    let mut bands = eqfit::match_bands(
        &paired(&theirs.output_db),
        &paired(&mine.input_db),
        detail,
        DRAWN_RATE,
    );
    bands.truncate(free);
    place_bands(track, device, &bands)
}

/// ⛔ **Grab**: the peak nearest `at_hz` (within half an octave) in what the EQ hears, made a
/// band that cuts it by its prominence, at most 12 dB.
///
/// # Errors
/// When nothing has been heard, no peak stands there, or as [`place_bands`].
pub fn eq_grab(track: &Track, device: DeviceId, at_hz: f64) -> Result<Gesture, String> {
    let spectrum = paired(&heard(device)?.input_db);
    let peak = eqfit::grab(&spectrum, at_hz, 0.5).ok_or("there is no peak there to grab")?;
    place_bands(
        track,
        device,
        &[FittedBand {
            shape: Shape::Bell,
            freq_hz: peak.freq_hz,
            gain_db: -peak.prominence_db.clamp(1.0, 12.0),
            q: peak.q,
        }],
    )
}

/// ⛔ **Resonances**: the peaks standing at least `prominence_db` out of what the EQ hears,
/// each cut by `amount` (0 … 1) of its prominence (`eqfit::find_resonances`), into the free
/// bands — the most prominent first.
///
/// # Errors
/// When nothing has been heard, none stands out, or as [`place_bands`].
pub fn eq_resonances(
    track: &Track,
    device: DeviceId,
    prominence_db: f64,
    amount: f64,
) -> Result<Gesture, String> {
    let spectrum = paired(&heard(device)?.input_db);
    let free = free_bands(track, device)?;
    let found = eqfit::find_resonances(&spectrum, prominence_db, amount, free);
    if found.is_empty() {
        return Err("nothing stands out that far".to_owned());
    }
    place_bands(track, device, &found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::stock_device;
    use wavelyne_project::track::TrackKind;

    fn track_with(type_id: &str) -> (Track, DeviceId) {
        let mut track = Track::new(TrackKind::Audio, "Vocal");
        let device = stock_device(type_id).expect("on the roster");
        let id = device.id;
        track.chain.devices.push(device);
        (track, id)
    }

    fn written(gesture: &Gesture) -> Vec<f64> {
        let (_, edits) = gesture;
        assert_eq!(edits.len(), 1, "one undo step, one write");
        match &edits[0].after {
            wavelyne_project::op::Value::Params(values) => values.clone(),
            // ⚠ `chain::set_params` writes the device's whole track.
            wavelyne_project::op::Value::Track(track) => track.chain.devices[0].params.clone(),
            _ => panic!("a write of the device's controls"),
        }
    }

    #[test]
    fn the_points_run_the_drawn_axis_on_one_ratio() {
        assert!((point_hz(0) - 20.0).abs() < 1e-9);
        assert!((point_hz(POINTS - 1) - 20_000.0).abs() < 1e-6);
        let ratio = point_hz(1) / point_hz(0);
        assert!((point_hz(101) / point_hz(100) - ratio).abs() < 1e-9);
    }

    /// ⛔ A fitted band lands in the first free band — bands 1–4 are on and flat at their
    /// defaults, so they count as free — and a band that is doing something is left alone.
    #[test]
    fn a_placed_band_takes_the_first_free_band_and_leaves_a_working_one() {
        let (mut track, id) = track_with("eq");
        let gain1 = eq_index("gain1").expect("band 1's gain");
        track.chain.devices[0].params = registry::find("eq").expect("eq").defaults();
        track.chain.devices[0].params[gain1] = 4.0;
        let gesture = eq_add_band(&track, id, 2, 3_150.0, -6.0, 4.0).expect("a band placed");
        let values = written(&gesture);
        let at = |id: &str| values[eq_index(id).expect("a control")];
        assert!(
            (at("gain1") - 4.0).abs() < 1e-12,
            "band 1 works and keeps its gain"
        );
        assert!(
            (at("freq2") - 3_150.0).abs() < 1e-9,
            "band 2 was free and took it"
        );
        assert!((at("gain2") + 6.0).abs() < 1e-12);
        assert!((at("q2") - 4.0).abs() < 1e-12);
        assert!(at("on2") >= 0.5);
        assert!((at("shape2") - 2.0).abs() < 1e-12, "a bell");
    }

    /// ⛔ When every band works, the refusal says how many are free.
    #[test]
    fn a_full_eq_refuses_in_words() {
        let (mut track, id) = track_with("eq");
        let mut values = registry::find("eq").expect("eq").defaults();
        for band in 1..=EQ_BANDS {
            values[eq_index(&format!("on{band}")).expect("on")] = 1.0;
            values[eq_index(&format!("gain{band}")).expect("gain")] = 3.0;
        }
        track.chain.devices[0].params = values;
        assert_eq!(
            eq_add_band(&track, id, 2, 1_000.0, 3.0, 1.0)
                .err()
                .as_deref(),
            Some("that needs 1 bands and 0 are free")
        );
    }

    /// ⛔ D2's sketch through the face's door: a drawn 6 dB bell is fitted with ordinary bands,
    /// and the EQ those bands make draws the sketch within its tolerance.
    #[test]
    fn a_sketch_is_written_as_bands_that_draw_it() {
        let (track, id) = track_with("eq");
        let at = points();
        let target = eqfit::bands_db(
            &[FittedBand {
                shape: Shape::Bell,
                freq_hz: 1_000.0,
                gain_db: 6.0,
                q: 1.0,
            }],
            &at,
            DRAWN_RATE,
        );
        let drawn: Vec<(f64, f64)> = at.iter().copied().zip(target.iter().copied()).collect();
        let values = written(&eq_sketch(&track, id, &drawn).expect("a sketch"));
        let curve = eq_curve(&values, &at, DRAWN_RATE).expect("an EQ");
        let worst = curve
            .iter()
            .zip(&target)
            .map(|(have, want)| (have - want).abs())
            .fold(0.0, f64::max);
        assert!(worst <= 0.6, "the sketch is drawn within {worst:.3} dB");
    }

    /// ⛔ Every EQ in the project is listed with its curve from its stored controls; other
    /// devices are not.
    #[test]
    fn the_instance_list_finds_every_eq_and_draws_each() {
        let mut project = Project::new(wavelyne_project::id::AuthorId::nil(), "Song", 0);
        let (mut vocal, _) = track_with("eq");
        let gain1 = eq_index("gain1").expect("band 1's gain");
        let freq1 = eq_index("freq1").expect("band 1's frequency");
        let shape1 = eq_index("shape1").expect("band 1's shape");
        let mut values = registry::find("eq").expect("eq").defaults();
        values[shape1] = 2.0;
        values[freq1] = 1_000.0;
        values[gain1] = 9.0;
        vocal.chain.devices[0].params = values;
        let (drums, _) = track_with("compressor");
        for track in [vocal, drums] {
            assert!(matches!(
                project.commit(wavelyne_project::ops::add_track(track), 1),
                Ok(Some(_))
            ));
        }
        let listed = eq_instances(&project);
        assert_eq!(listed.len(), 1, "one EQ, and the compressor is not one");
        assert_eq!(listed[0].track_name, "Vocal");
        assert_eq!(listed[0].curve_db.len(), POINTS);
        let loudest = listed[0]
            .curve_db
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (loudest - 9.0).abs() < 0.2,
            "its bell peaks at {loudest:.2} dB"
        );
    }

    /// ⛔ The sensitivity curve is written to the device's own block and read back whole; a
    /// shape the device does not know is refused, and so is a ninth node.
    #[test]
    fn the_sensitivity_curve_round_trips_and_refuses_what_it_cannot_hold() {
        let (mut track, id) = track_with("resonance");
        let node = SensitivityNode {
            on: true,
            shape: "bell".to_owned(),
            hz: 3_150.0,
            db: 6.0,
            q: 1.0,
            slope: 24,
            focus: 0.0,
            listen: "off".to_owned(),
        };
        let (_, edits) =
            resonance_set_curve(&track, id, std::slice::from_ref(&node)).expect("a curve written");
        let wavelyne_project::op::Value::State(block) = &edits[0].after else {
            panic!("a state write");
        };
        track.chain.devices[0].state.clone_from(block);
        let read = resonance_curve(&track, id).expect("read back");
        assert_eq!(read.nodes, vec![node.clone()]);
        let loudest = read
            .curve_db
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (loudest - 6.0).abs() < 0.3,
            "the bell draws {loudest:.2} dB"
        );
        let unknown = SensitivityNode {
            shape: "spiral".to_owned(),
            ..node.clone()
        };
        assert!(resonance_set_curve(&track, id, &[unknown]).is_err());
        let nine = vec![node; MAX_NODES + 1];
        assert!(resonance_set_curve(&track, id, &nine).is_err());
        let flat = resonance_curve(&track_with("resonance").0, track_with("resonance").1);
        assert!(flat.is_err(), "another track's device is not on this one");
    }

    /// ⛔ The compressor's curves are its own: at its defaults the transfer is the device's
    /// `transfer_db`, and its side-chain EQ is flat.
    #[test]
    fn the_compressor_draws_its_own_transfer_and_key_curve() {
        let held = registry::find("compressor").expect("compressor").defaults();
        let (transfer, key) = compressor_curves(&held, 0.0, 48_000.0);
        assert_eq!(transfer.len(), 61);
        for point in &transfer {
            let want = compressor_face::transfer_db(&held, 0.0, f64::from(point.input_db));
            assert!((f64::from(point.output_db) - want).abs() < 1e-4);
        }
        assert_eq!(key.len(), POINTS);
        assert!(key.iter().all(|db| db.abs() < 1e-6), "no key band is on");
        // ⚠ Not shown: the curves, and no readings or spectra.
        let view = compressor_view(DeviceId::new(), &held);
        assert!(view.readings.is_none() && view.spectra.is_none());
        assert_eq!(view.transfer, transfer);
    }

    /// The faces' test fixture: each flagship device's panel controls at their defaults, as the
    /// page receives them (`src/components/devices/flagship/panels.fixture.json`).
    fn fixture_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../src/components/devices/flagship/panels.fixture.json")
    }

    /// The five devices the flagship faces draw.
    const FACED: [&str; 5] = ["eq", "resonance", "compressor", "bus_compressor", "limiter"];

    /// ⚠ Writes the fixture. Run by hand when a device's controls change:
    /// `cargo test -p wavelyne-app --lib write_the_faces_fixture -- --ignored`.
    #[test]
    #[ignore = "writes the faces' fixture"]
    fn write_the_faces_fixture() {
        let mut out = serde_json::Map::new();
        for type_id in FACED {
            let device = stock_device(type_id).expect("on the roster");
            let panel = crate::panel::device_panel(&device, 48_000).expect("a panel");
            out.insert(
                type_id.to_owned(),
                serde_json::to_value(&panel.params).expect("serialised"),
            );
        }
        let text = serde_json::to_string(&serde_json::Value::Object(out)).expect("serialised");
        std::fs::write(
            fixture_path(),
            format!(
                "{text}
"
            ),
        )
        .expect("written");
    }

    /// ⛔ The faces' fixture is the roster's: each device's control ids and choices, in order —
    /// so the faces' tests that every control is reachable test the controls the device has.
    #[test]
    fn the_faces_fixture_is_the_rosters() {
        let text = std::fs::read_to_string(fixture_path()).expect("the fixture");
        let fixture: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        for type_id in FACED {
            let spec = registry::find(type_id).expect("on the roster");
            let held = fixture[type_id].as_array().expect("its controls");
            let ids: Vec<&str> = held
                .iter()
                .filter_map(|param| param["id"].as_str())
                .collect();
            let want: Vec<&str> = spec.params.iter().map(|param| param.id).collect();
            assert_eq!(
                ids, want,
                "{type_id}'s controls moved: write the fixture again"
            );
            for (param, spec) in held.iter().zip(spec.params) {
                let choices: Vec<&str> = param["choices"]
                    .as_array()
                    .expect("choices")
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .collect();
                assert_eq!(choices, spec.choices, "{type_id}.{} choices moved", spec.id);
            }
        }
    }

    /// ⛔ A face that is not shown has nothing live to draw.
    #[test]
    fn a_face_not_shown_draws_nothing_live() {
        let device = DeviceId::new();
        assert!(eq_view(device, None).is_none());
        assert!(limiter_view(device).is_none());
        assert!(bus_compressor_view(device).is_none());
        assert!(resonance_view(device).is_none());
        let (track, id) = track_with("eq");
        assert_eq!(
            eq_grab(&track, id, 1_000.0).err().as_deref(),
            Some("play something through it first, with its face open")
        );
    }
}
