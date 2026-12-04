//! ⛔⛔ **WAVELYNE SUB'S FACE, LIVE** — Phase M11, TASK-607 and TASK-611 (PRD FR-195).
//!
//! What the face draws that the panel's controls cannot say: the **low-end analyser**, 10–320 Hz,
//! the input against the output, and the device's own readings — the pitch Sub 1 hears (hertz or
//! a note, the face's choice), whether it hears one, each sub's level, where Sub 2 lands,
//! Steady's cut and the meters (`StockDevice::readings`, copied by the audio thread after each
//! block of a shown face).
//!
//! ⛔ **Resolution is the picture's, never the sound's**: it is how long a stretch of the face
//! bank's copy is transformed here, off the audio thread — 4 096, 8 192 or 16 384 samples. More
//! is finer and dearer; the device never reads it (`the_analysers_resolution_never_changes_the_sound`).

use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use ts_rs::TS;

use wavelyne_audio::faces::FaceBank;
use wavelyne_audio::rack::DeviceKey;
use wavelyne_dsp::fft::{Analyser, Window, SIZES};
use wavelyne_project::id::DeviceId;

/// The analyser's range, Hz.
pub const LOW_HZ: f64 = 10.0;
/// See [`LOW_HZ`].
pub const HIGH_HZ: f64 = 320.0;
/// How many points the analyser draws across its range.
pub const POINTS: usize = 96;
/// The transform's length at each resolution: Low, Medium, High.
const LENGTHS: [usize; 3] = [4_096, 8_192, 16_384];

/// ⛔ The device's own readings, as the face reads them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SubReadings {
    /// The pitch Sub 1 plays, Hz.
    pub pitch_hz: f32,
    /// Whether a pitch is heard.
    pub voiced: bool,
    /// Sub 1's level, dBFS.
    pub sub1_db: f32,
    /// Sub 2's level, dBFS.
    pub sub2_db: f32,
    /// Where Sub 2 lands, Hz.
    pub sub2_hz: f32,
    /// Steady's deepest cut, dB (0 or less).
    pub steady_db: f32,
    /// The input's peak, dBFS.
    pub input_db: f32,
    /// The output's peak, dBFS.
    pub output_db: f32,
}

/// ⛔ **What Sub's face draws now.**
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct SubView {
    /// The device's readings, once it has played a block.
    pub readings: Option<SubReadings>,
    /// The input's level at each of [`POINTS`] log-spaced frequencies, 10–320 Hz, dBFS.
    pub input_db: Vec<f32>,
    /// The output's, the same points.
    pub output_db: Vec<f32>,
}

/// The readings as the face reads them, from the eight the audio thread copied.
fn readings_of(values: [f32; wavelyne_dsp::device::READINGS]) -> SubReadings {
    use wavelyne_dsp::devices::sub_reading as at;
    SubReadings {
        pitch_hz: values[at::PITCH_HZ],
        voiced: values[at::VOICED] >= 0.5,
        sub1_db: values[at::SUB1_DB],
        sub2_db: values[at::SUB2_DB],
        sub2_hz: values[at::SUB2_HZ],
        steady_db: values[at::STEADY_DB],
        input_db: values[at::INPUT_DB],
        output_db: values[at::OUTPUT_DB],
    }
}

/// The frequency of point `at` of [`POINTS`], log-spaced across the range.
#[must_use]
pub fn point_hz(at: usize) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let share = at as f64 / (POINTS - 1) as f64;
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(share)
}

/// ⛔ **The analysers, one for each length (and the rate it was built at), kept between polls** —
/// built once, so a 100 ms poll neither evaluates a window (a cosine a sample) nor allocates a
/// transform's buffers. ⚠ Two faces polling at once take turns; one transform is short.
static ANALYSERS: Mutex<Vec<(u64, Analyser)>> = Mutex::new(Vec::new());

/// ⛔ **The poll's copies of the face's signal — its output, its side and its input** — kept
/// between polls for the same reason. ⚠ The side is never drawn here: the bank hands the three
/// aligned and fills only as many of each as the shortest holds (`FaceSlot::signal`).
static SIGNAL: Mutex<[Vec<f32>; 3]> = Mutex::new([Vec::new(), Vec::new(), Vec::new()]);

/// ⛔ **`signal`'s level at each point**, dBFS — calibrated so a sine reads its own level wherever
/// it falls between two bins. ⚠ Through the product's one analyser (`wavelyne_dsp::fft`), its RAW
/// power — never the ballistic dB a panel draws, which would make one reading depend on the last
/// — summed across the main lobe of a Hann window (two bins either side of the bin nearest the
/// point) and calibrated by the analyser: never one bin's magnitude, as a sine between two bins
/// reads up to 1.4 dB low in either, and at the Low resolution the bins are 11.7 Hz apart
/// (`a_sine_reads_its_own_level_at_its_own_frequency`, red first: −14.8 dB for −12). The length
/// analysed is the largest power of two the signal holds, within the analyser's sizes.
#[must_use]
pub fn analyse(signal: &[f32], rate: f64) -> Vec<f32> {
    let points: Vec<f64> = (0..POINTS).map(point_hz).collect();
    analyse_at(signal, rate, &points)
}

/// ⛔ **`signal`'s level at each of `points`**, dBFS — [`analyse`]'s measurement at any
/// frequencies, calibrated the same way: the main lobe nearest each point.
#[must_use]
pub fn analyse_at(signal: &[f32], rate: f64, points: &[f64]) -> Vec<f32> {
    with_power(signal, rate, |power, calibration, hz_per_bin, half| {
        let last = power.len() - 1;
        points
            .iter()
            .map(|hz| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let nearest =
                    ((hz / hz_per_bin).round() as usize).clamp(1, last.saturating_sub(1).max(1));
                lobe_db(power, nearest, half, calibration)
            })
            .collect()
    })
}

/// ⛔ **`signal`'s loudest level in each of `points`' regions**, dBFS — TASK-635, the flagship
/// faces' analysers across 20 Hz–20 kHz. Each point owns the bins from halfway (on the log axis)
/// to the point below it to halfway to the one above, and reads the loudest main lobe among them,
/// calibrated as [`analyse`]'s: so a sine reads its own level wherever it falls, and a narrow
/// peak between two widely spaced high points is never stepped over (a resonance an EQ's grab
/// must find). ⚠ `points` rise.
#[must_use]
pub fn analyse_peaks(signal: &[f32], rate: f64, points: &[f64]) -> Vec<f32> {
    with_power(signal, rate, |power, calibration, hz_per_bin, half| {
        let last = power.len() - 1;
        let bin = |hz: f64| -> usize {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let at = (hz / hz_per_bin).round().max(0.0) as usize;
            at.clamp(1, last.saturating_sub(1).max(1))
        };
        (0..points.len())
            .map(|at| {
                let hz = points[at];
                let below = at
                    .checked_sub(1)
                    .and_then(|before| points.get(before))
                    .map_or(hz, |before| (before * hz).sqrt());
                let above = points.get(at + 1).map_or(hz, |after| (after * hz).sqrt());
                let (from, to) = (bin(below), bin(above));
                (from..=to.max(from))
                    .map(|nearest| lobe_db(power, nearest, half, calibration))
                    .fold(f32::NEG_INFINITY, f32::max)
            })
            .collect()
    })
}

/// The main lobe about bin `nearest`, summed and calibrated, dBFS.
fn lobe_db(power: &[f64], nearest: usize, half: usize, calibration: f64) -> f32 {
    let last = power.len() - 1;
    let lobe: f64 = power[nearest.saturating_sub(half)..=(nearest + half).min(last)]
        .iter()
        .sum();
    #[allow(clippy::cast_possible_truncation)]
    let db = (10.0 * (lobe * calibration).max(1e-12).log10()) as f32;
    db
}

/// ⚠ The transform of `signal`'s newest power-of-two stretch, handed to `read` as its raw power,
/// the analyser's calibration, the hertz a bin and the window's lobe half-width — through the
/// analysers kept between polls ([`ANALYSERS`]).
fn with_power<R>(signal: &[f32], rate: f64, read: impl FnOnce(&[f64], f64, f64, usize) -> R) -> R {
    let size = if signal.len() < 2 {
        2
    } else {
        1usize << (usize::BITS - 1 - signal.len().leading_zeros())
    }
    .clamp(SIZES[0], SIZES[SIZES.len() - 1]);
    let mut analysers = ANALYSERS.lock().unwrap_or_else(PoisonError::into_inner);
    let found = analysers
        .iter()
        .position(|(built_at, held)| held.size() == size && *built_at == rate.to_bits());
    let at = found.unwrap_or_else(|| {
        let mut fresh = Analyser::new(size, rate);
        fresh.set_window(Window::Hann);
        // ⚠ A rate moved replaces its length's analyser rather than adding one beside it.
        match analysers.iter().position(|(_, held)| held.size() == size) {
            Some(old) => {
                analysers[old] = (rate.to_bits(), fresh);
                old
            }
            None => {
                analysers.push((rate.to_bits(), fresh));
                analysers.len() - 1
            }
        }
    });
    let analyser = &mut analysers[at].1;
    analyser.push_window(&signal[signal.len().saturating_sub(size)..]);
    let calibration = analyser.calibration();
    let hz_per_bin = analyser.bin_frequency(1);
    let power = analyser.bins_power();
    read(
        power,
        calibration,
        hz_per_bin,
        Window::Hann.lobe_half_width(),
    )
}

/// ⛔⛔ **Wavelyne Sub's face, now** — `None` while the face is not being shown (the bank keeps
/// a device's signal only for a face on screen).
#[must_use]
pub fn view(device: DeviceId, resolution: usize) -> Option<SubView> {
    let bank = FaceBank::global();
    let face = bank.face(DeviceKey::Device(device.to_bytes()))?;
    let length = LENGTHS[resolution.min(LENGTHS.len() - 1)];
    let rate = f64::from(face.sample_rate()).max(1.0);
    let mut signal = SIGNAL.lock().unwrap_or_else(PoisonError::into_inner);
    let [output, side, input] = &mut *signal;
    for buffer in [&mut *output, &mut *side, &mut *input] {
        buffer.resize(length, 0.0);
    }
    let filled = face.signal(output, side, input);
    let (input_db, output_db) = if filled == 0 {
        (vec![-120.0; POINTS], vec![-120.0; POINTS])
    } else {
        (
            analyse(&input[..filled], rate),
            analyse(&output[..filled], rate),
        )
    };
    drop(signal);
    Some(SubView {
        readings: face.readings().map(readings_of),
        input_db,
        output_db,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_points_run_from_10_to_320_hz_on_one_ratio() {
        assert!((point_hz(0) - 10.0).abs() < 1e-9);
        assert!((point_hz(POINTS - 1) - 320.0).abs() < 1e-9);
    }

    /// ⛔ A −12 dBFS sine at 55 Hz reads −12 dB at 55 Hz, at every resolution, and the analyser's
    /// far end reads far under it.
    #[test]
    fn a_sine_reads_its_own_level_at_its_own_frequency() {
        for length in LENGTHS {
            #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
            let sine: Vec<f32> = (0..length)
                .map(|i| {
                    (0.25 * (core::f64::consts::TAU * 55.0 * i as f64 / 48_000.0).sin()) as f32
                })
                .collect();
            let levels = analyse(&sine, 48_000.0);
            let nearest = (0..POINTS)
                .min_by(|a, b| {
                    (point_hz(*a) - 55.0)
                        .abs()
                        .total_cmp(&(point_hz(*b) - 55.0).abs())
                })
                .expect("a point");
            assert!(
                (levels[nearest] + 12.04).abs() < 1.0,
                "{length}: 55 Hz read {} dB",
                levels[nearest]
            );
            assert!(
                levels[POINTS - 1] < -40.0,
                "{length}: 320 Hz read {} dB",
                levels[POINTS - 1]
            );
        }
    }
}
