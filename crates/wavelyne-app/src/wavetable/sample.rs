//! ⛔⛔ **An oscillator's sample and its spectrum, as the face draws and cuts them** (TASK-674).
//!
//! - **The waveform** ([`sample_view`]): the file on an oscillator's sample slot as its Sample
//!   and Granular kinds play it — the patch's edits applied by the device's own
//!   `kinds::source::apply` — as each column's lowest and highest sample. The face draws the
//!   region, the loop and the slices over it, every one a share of what plays.
//! - **The slices found** ([`detect_slices`]): the device's own onset finder
//!   (`kinds::source::detect_slices`) run on what plays.
//! - **The spectrum under a drawn mask** ([`spectrum`]): what a Spectral oscillator resynthesises,
//!   measured across the mask's ten octaves around its cutoff — its own sample's spectrum,
//!   averaged across the file, or its table's frame (at the *Position* knob) played at middle C.
//!   A source whose spectrum moves as it plays (a picture, the harmonics) has none to draw.
//!
//! ⛔ Every picture is the sample's own samples, measured; nothing is drawn for a slot with no
//! file.

use std::sync::Arc;

use serde::Serialize;
use ts_rs::TS;

use wavelyne_dsp::devices::wavetable::engine::state::PatchState;
use wavelyne_dsp::devices::wavetable::engine::OSCILLATORS;
use wavelyne_dsp::devices::wavetable::kinds::source;
use wavelyne_dsp::devices::wavetable::spectral::shape::MASK_OCTAVES;
use wavelyne_dsp::devices::wavetable::SAMPLE_SLOTS;
use wavelyne_dsp::fft::Analyser;
use wavelyne_dsp::sample::SampleData;
use wavelyne_project::id::{DeviceId, TrackId};
use wavelyne_project::project::Project;
use wavelyne_project::track::Device;

use super::{controls_of, found, view};

/// The most columns a waveform is drawn with.
pub const MOST_COLUMNS: usize = 2_048;
/// How many points the spectrum under a mask is measured at.
pub const SPECTRUM_POINTS: usize = 128;
/// The floor a spectrum is drawn down to, dB.
pub const FLOOR_DB: f64 = -96.0;
/// Middle C, where a table's frame is measured played.
const MIDDLE_C: f64 = 261.625_565_300_598_6;
/// The analysis's size, samples.
const WINDOW: usize = 4_096;
/// The most windows a file's spectrum averages.
const MOST_WINDOWS: usize = 48;
/// The rate a table's frame is measured at.
const TABLE_RATE: f64 = 48_000.0;

/// ⛔ **An oscillator's sample, as its face draws it.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SampleView {
    /// The file's name, as the project calls it; empty for none.
    pub file: String,
    /// How long it plays, seconds (its edits applied); 0 for none.
    pub seconds: f64,
    /// How many columns it is drawn with.
    pub columns: u32,
    /// Each column's lowest and highest sample, `-1 ..= 1`, column after column (empty for
    /// none).
    pub peaks: Vec<f32>,
    /// ⛔ **Each column's loudness**, its RMS, `0 ..= 1`, one a column (TASK-679I; the owner,
    /// 2026-11-16: *"the waveforms need to look ultra-realistic too though not just filled in
    /// lines"*): the bright body the fleet's pen draws inside the band. Within the column's own
    /// extremes; empty for none.
    pub rms: Vec<f32>,
}

/// ⛔ **What a Spectral oscillator resynthesises, measured under its mask.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SpectrumView {
    /// What was measured: `sample` (its own file), `table` (its table's frame at middle C), or
    /// `none` (a source whose spectrum moves as it plays, or nothing on its slot).
    pub source: String,
    /// The spectral filter's cutoff, Hz — the mask's middle.
    pub cutoff: f64,
    /// How many octaves the mask spans, centred on the cutoff.
    pub octaves: f64,
    /// dB at each point, evenly along the span (a log axis), down to [`FLOOR_DB`].
    pub db: Vec<f32>,
}

/// A slot's place by its id.
fn slot_of(id: &str) -> Option<usize> {
    SAMPLE_SLOTS.iter().position(|slot| slot.id == id)
}

/// A control of `device`, by its id.
fn control(device: &Device, id: &str) -> Option<f64> {
    let spec = wavelyne_dsp::registry::find(super::TYPE_ID)?;
    let at = spec.index_of(id)?;
    controls_of(device).get(at).copied()
}

/// An oscillator's place, checked.
fn checked(oscillator: usize) -> Result<usize, String> {
    if oscillator < OSCILLATORS {
        Ok(oscillator)
    } else {
        Err("Wavelyne Wavetable has three oscillators".to_owned())
    }
}

/// ⛔ The sample `oscillator`'s Sample and Granular kinds play — the file on its slot, the
/// patch's edits applied as the device applies them — and the file's name.
fn played(
    project: &Project,
    device: &Device,
    oscillator: usize,
) -> Option<(String, Arc<SampleData>)> {
    let slot = slot_of(&format!("osc{}_sample", oscillator + 1))?;
    let file = crate::samples::decoded_slots(project, device)
        .get(slot)
        .cloned()
        .flatten()?;
    let name = crate::samples::file_on(project, device, slot).unwrap_or_default();
    let patch = PatchState::decode(&device.state).unwrap_or_default();
    let operations = &patch.samples.oscillators[oscillator].operations;
    let data = if operations.is_none() {
        file
    } else {
        Arc::new(source::apply(&file, operations))
    };
    Some((name, data))
}

/// ⛔ **Each of `columns` columns' lowest and highest sample** (the two channels' mean), across
/// the whole of `data`. ⚠ A long column is read at most 2,048 times, evenly.
#[must_use]
pub fn peaks(data: &SampleData, columns: usize) -> Vec<f32> {
    measured(data, columns).0
}

/// ⛔ **Each of `columns` columns' extremes and loudness**, in one walk: `peaks`'s list, and
/// each column's RMS of the same samples (`0 ..= 1`, never past the column's own extremes).
#[must_use]
pub fn measured(data: &SampleData, columns: usize) -> (Vec<f32>, Vec<f32>) {
    let frames = data.frames();
    if frames == 0 || columns == 0 {
        return (Vec::new(), Vec::new());
    }
    let (left, right) = (data.lane(0), data.lane(1));
    let mut out = Vec::with_capacity(columns * 2);
    let mut rms = Vec::with_capacity(columns);
    for column in 0..columns {
        let from = (column * frames / columns).min(frames - 1);
        let to = ((column + 1) * frames / columns).clamp(from + 1, frames);
        let stride = ((to - from) / 2_048).max(1);
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        let (mut power, mut read) = (0.0_f64, 0_u32);
        for n in (from..to).step_by(stride) {
            let value = 0.5 * (left[n] + right[n]);
            if value.is_finite() {
                low = low.min(value);
                high = high.max(value);
                power += f64::from(value) * f64::from(value);
                read += 1;
            }
        }
        if low > high {
            (low, high) = (0.0, 0.0);
        }
        let (low, high) = (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0));
        out.push(low);
        out.push(high);
        #[allow(clippy::cast_possible_truncation)]
        let loud = (power / f64::from(read.max(1))).sqrt() as f32;
        rms.push(loud.min(high.max(-low)).clamp(0.0, 1.0));
    }
    (out, rms)
}

/// ⛔⛔ **Oscillator `oscillator`'s sample as its face draws it**, `columns` wide.
///
/// # Errors
/// No such track or device, or an oscillator past the third.
pub fn sample_view(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator: usize,
    columns: usize,
) -> Result<SampleView, String> {
    let oscillator = checked(oscillator)?;
    let (_, held) = found(project, track, device)?;
    let columns = columns.clamp(16, MOST_COLUMNS);
    let Some((file, data)) = played(project, held, oscillator) else {
        return Ok(SampleView {
            file: String::new(),
            seconds: 0.0,
            columns: u32::try_from(columns).unwrap_or(0),
            peaks: Vec::new(),
            rms: Vec::new(),
        });
    };
    #[allow(clippy::cast_precision_loss)]
    let seconds = data.frames() as f64 / data.source_rate().max(1.0);
    let (peaks, rms) = measured(&data, columns);
    Ok(SampleView {
        file,
        seconds,
        columns: u32::try_from(columns).unwrap_or(0),
        peaks,
        rms,
    })
}

/// ⛔⛔ **Slices found in oscillator `oscillator`'s sample** by the device's own onset finder,
/// `threshold` (`0 ..= 1`) its sensitivity, none closer than `gap` seconds — shares of what
/// plays, the first at its start.
///
/// # Errors
/// No such track or device, an oscillator past the third, or no sample on its slot.
pub fn detect_slices(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator: usize,
    threshold: f64,
    gap: f64,
) -> Result<Vec<f32>, String> {
    let oscillator = checked(oscillator)?;
    let (_, held) = found(project, track, device)?;
    let (_, data) = played(project, held, oscillator)
        .ok_or_else(|| "that oscillator has no sample to slice".to_owned())?;
    let threshold = if threshold.is_finite() {
        threshold
    } else {
        0.5
    };
    let gap = if gap.is_finite() {
        gap.clamp(0.0, 10.0)
    } else {
        0.05
    };
    #[allow(clippy::cast_possible_truncation)]
    Ok(source::detect_slices(&data, threshold.clamp(0.0, 1.0), gap)
        .into_iter()
        .map(|start| start as f32)
        .collect())
}

/// The frequencies a mask's points stand at: `points` evenly along `octaves` around `cutoff`.
#[must_use]
pub fn mask_freqs(cutoff: f64, octaves: f64, points: usize) -> Vec<f64> {
    (0..points)
        .map(|at| {
            #[allow(clippy::cast_precision_loss)]
            let share = at as f64 / (points.max(2) - 1) as f64;
            cutoff * ((share - 0.5) * octaves).exp2()
        })
        .collect()
}

/// ⛔ **The average spectrum of `mono` at `rate`**, dB at each of `freqs` — up to
/// [`MOST_WINDOWS`] windows spread evenly across it, their powers averaged, read between bins.
#[must_use]
pub fn average_db(mono: &[f32], rate: f64, freqs: &[f64]) -> Vec<f32> {
    let mut analyser = Analyser::new(WINDOW, rate);
    let size = analyser.size();
    let windows = if mono.len() <= size {
        1
    } else {
        ((mono.len() - size) / size + 1).min(MOST_WINDOWS)
    };
    let mut power = vec![0.0_f64; size / 2 + 1];
    let mut window = vec![0.0_f32; size];
    for k in 0..windows {
        let start = if windows > 1 {
            k * (mono.len() - size) / (windows - 1)
        } else {
            0
        };
        for (n, slot) in window.iter_mut().enumerate() {
            *slot = mono.get(start + n).copied().unwrap_or(0.0);
        }
        analyser.push_window(&window);
        for (sum, now) in power.iter_mut().zip(analyser.bins_power()) {
            *sum += now;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let count = windows as f64;
    let calibration = analyser.calibration();
    #[allow(clippy::cast_precision_loss)]
    let bin_hz = rate / size as f64;
    freqs
        .iter()
        .map(|hz| {
            let at = hz / bin_hz;
            #[allow(clippy::cast_precision_loss)]
            let last = (power.len() - 1) as f64;
            let db = if !(at.is_finite() && at > 0.0 && at <= last) {
                FLOOR_DB
            } else {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let first = (at as usize).min(power.len() - 2);
                #[allow(clippy::cast_precision_loss)]
                let mix = at - first as f64;
                let p = (power[first + 1] - power[first]) * mix + power[first];
                wavelyne_dsp::level::to_db((p / count * calibration).max(0.0).sqrt()).max(FLOOR_DB)
            };
            #[allow(clippy::cast_possible_truncation)]
            let narrow = db as f32;
            narrow
        })
        .collect()
}

/// ⛔ A table's frame played at `hz`, `frames` long at `rate` — read between its samples.
#[must_use]
pub fn tiled(frame: &[f32], hz: f64, rate: f64, frames: usize) -> Vec<f32> {
    if frame.is_empty() {
        return vec![0.0; frames];
    }
    #[allow(clippy::cast_precision_loss)]
    let length = frame.len() as f64;
    let step = hz / rate * length;
    let mut at = 0.0_f64;
    (0..frames)
        .map(|_| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let first = (at as usize) % frame.len();
            let second = (first + 1) % frame.len();
            #[allow(clippy::cast_precision_loss)]
            let mix = (at - at.trunc()) as f32;
            let value = (frame[second] - frame[first]) * mix + frame[first];
            at += step;
            if at >= length {
                at -= length;
            }
            value
        })
        .collect()
}

/// ⛔⛔ **What oscillator `oscillator`'s Spectral kind resynthesises, measured under its mask.**
///
/// # Errors
/// No such track or device, or an oscillator past the third.
pub fn spectrum(
    project: &Project,
    track: TrackId,
    device: DeviceId,
    oscillator: usize,
) -> Result<SpectrumView, String> {
    let oscillator = checked(oscillator)?;
    let (_, held) = found(project, track, device)?;
    let n = oscillator + 1;
    let cutoff = control(held, &format!("osc{n}_spectral_cutoff")).unwrap_or(1_000.0);
    let freqs = mask_freqs(cutoff, MASK_OCTAVES, SPECTRUM_POINTS);
    let none = || SpectrumView {
        source: "none".to_owned(),
        cutoff,
        octaves: MASK_OCTAVES,
        db: Vec::new(),
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let which = control(held, &format!("osc{n}_spectral_source"))
        .unwrap_or(0.0)
        .round()
        .max(0.0) as usize;
    match which {
        // Its own sample.
        0 => {
            let Some(slot) = slot_of(&format!("osc{n}_spectral")) else {
                return Ok(none());
            };
            let Some(file) = crate::samples::decoded_slots(project, held)
                .get(slot)
                .cloned()
                .flatten()
            else {
                return Ok(none());
            };
            let mono: Vec<f32> = file
                .lane(0)
                .iter()
                .zip(file.lane(1))
                .map(|(l, r)| 0.5 * (l + r))
                .collect();
            Ok(SpectrumView {
                source: "sample".to_owned(),
                cutoff,
                octaves: MASK_OCTAVES,
                db: average_db(&mono, file.source_rate(), &freqs),
            })
        }
        // Its table, at the frame its Position knob reads.
        2 => {
            let (_, _, table) = view::table_of(project, held, oscillator);
            let Some(table) = table else {
                return Ok(none());
            };
            let Some(level) = table.level(0) else {
                return Ok(none());
            };
            let position = control(held, &format!("osc{n}_position")).unwrap_or(0.0) / 100.0;
            #[allow(clippy::cast_precision_loss)]
            let last = table.frames().saturating_sub(1) as f64;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let frame = (position.clamp(0.0, 1.0) * last).round() as usize;
            let mono = tiled(level.frame(frame), MIDDLE_C, TABLE_RATE, WINDOW * 8);
            Ok(SpectrumView {
                source: "table".to_owned(),
                cutoff,
                octaves: MASK_OCTAVES,
                db: average_db(&mono, TABLE_RATE, &freqs),
            })
        }
        _ => Ok(none()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ A waveform is its samples: silence draws flat, a full-scale square draws ±1, column by
    /// column across the whole file.
    #[test]
    fn a_waveform_is_its_samples() {
        let mut left = vec![0.0_f32; 4_000];
        for (n, value) in left.iter_mut().enumerate().skip(2_000) {
            *value = if n % 2 == 0 { 1.0 } else { -1.0 };
        }
        let data = SampleData::from_lanes(left.clone(), left, 48_000.0);
        let drawn = peaks(&data, 8);
        assert_eq!(drawn.len(), 16);
        assert_eq!(&drawn[..8], &[0.0; 8]);
        assert_eq!(&drawn[8..], &[-1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0]);
        assert!(peaks(&SampleData::from_lanes(Vec::new(), Vec::new(), 48_000.0), 8).is_empty());
    }

    /// ⛔ TASK-679I: each column's loudness beside its extremes: none in silence, a full-scale
    /// square's 1, a sine's peak over √2; never past the column's own extremes.
    #[test]
    fn a_waveform_carries_each_columns_loudness() {
        let mut left = vec![0.0_f32; 6_000];
        for (n, value) in left.iter_mut().enumerate().skip(2_000).take(2_000) {
            *value = if n % 2 == 0 { 1.0 } else { -1.0 };
        }
        for (n, value) in left.iter_mut().enumerate().skip(4_000) {
            #[allow(clippy::cast_precision_loss)]
            let phase = n as f32 / 50.0 * std::f32::consts::TAU;
            *value = 0.5 * phase.sin();
        }
        let data = SampleData::from_lanes(left.clone(), left, 48_000.0);
        let (drawn, rms) = measured(&data, 6);
        assert_eq!(rms.len(), 6, "one loudness a column");
        assert_eq!(&rms[..2], &[0.0, 0.0]);
        assert!(
            rms[2..4].iter().all(|loud| (loud - 1.0).abs() < 1e-6),
            "{rms:?}"
        );
        assert!(
            rms[4..]
                .iter()
                .all(|loud| (loud - 0.5 / 2.0_f32.sqrt()).abs() < 0.01),
            "{rms:?}"
        );
        for (column, loud) in rms.iter().enumerate() {
            assert!(*loud <= drawn[column * 2 + 1].max(-drawn[column * 2]) + 1e-6);
        }
        assert_eq!(drawn, peaks(&data, 6), "the same extremes `peaks` answers");
    }

    /// ⛔ A spectrum is the sound's: a 1 kHz sine measured under a mask centred on 1 kHz peaks in
    /// the middle and falls far below it an octave away.
    #[test]
    fn a_spectrum_is_the_sounds() {
        let rate = 48_000.0;
        let sine: Vec<f32> = (0..rate as usize)
            .map(|n| (core::f64::consts::TAU * 1_000.0 * n as f64 / rate).sin() as f32)
            .collect();
        let freqs = mask_freqs(1_000.0, 10.0, 129);
        assert!((freqs[64] - 1_000.0).abs() < 1e-6);
        assert!((freqs[0] - 1_000.0 / 32.0).abs() < 1e-6);
        let db = average_db(&sine, rate, &freqs);
        let top = db
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(at, _)| at)
            .expect("points");
        assert!((63..=65).contains(&top), "the peak at {top}");
        assert!(db[64] > -10.0, "{}", db[64]);
        assert!(db[64 + 13] < db[64] - 40.0, "an octave up: {}", db[64 + 13]);
    }

    /// ⛔ A frame played at a pitch repeats at that pitch: one cycle every `rate / hz` samples.
    #[test]
    fn a_tiled_frame_repeats_at_its_pitch() {
        let frame: Vec<f32> = (0..64).map(|n| n as f32 / 64.0).collect();
        let played = tiled(&frame, 1_000.0, 64_000.0, 256);
        assert!((played[0] - played[64]).abs() < 1e-5);
        assert!((played[32] - 0.5).abs() < 1e-5);
    }
}
